use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::inputs::{read_attributes, resolved};
use super::scratch::{APPLICATION, Application, Kind};
use super::*;
use crate::git::tests::{
    Repo, WHOSE, WORK, appears, checkout_state, commit, run, sparse_repo, tester, tried, write_ignored,
};
use crate::process::Dialogue;

/// The merge of the work's head `work` made in the owner's checkout's private repository, as the act makes it, and not
/// yet put in the checkout.
async fn prepared(repo: &Repo, place: &Place, work: &str) -> Prepared {
    let mut inputs = Inputs::new(&repo.project.main, &repo.project.repo);
    let main = guarded_main_checkout(&repo.project, place, Some(&mut inputs))
        .await
        .expect("the checkout is fit");
    let lent = inputs.lent().expect("the settings can be lent");
    prepare(&repo.project, place, &main, work, "A prepared merge", lent)
        .await
        .expect("the merge is prepared")
}

// A prepared merge is put in only while main is at the head it was made on: main moved to the work's head, the second
// parent of the merge, is refused, with nothing of the checkout changed and nothing left held. Fails where the update
// checks the head by a read before git's own update, which the work's head passes as the head or as the second parent.
#[tokio::test]
async fn a_prepared_local_merge_refuses_a_main_that_moved_to_its_second_parent() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    let dir = &repo.project.repo;
    crate::git::start(&repo.project, &place, "main", "main", ())
        .await
        .unwrap();
    let work = commit(&place.dir, "addition", "From the work.\n");
    let prepared = prepared(&repo, &place, &work).await;
    run(dir, &["merge", "--ff-only", &work]);
    let index = run(dir, &["ls-files", "--stage"]);

    let refused = landing::land(&repo.project, &prepared).await;

    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal for moved main");
    };
    assert!(why.why.contains("moved") && why.why.contains(&work), "{}", why.why);
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), work);
    assert_eq!(run(dir, &["ls-files", "--stage"]), index);
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert!(!dir.join(".git/index.lock").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("addition")).unwrap(),
        "From the work.\n"
    );
}

// The attributes file Git opens is read through directory handles that follow no link: a file there is read whole, a
// link, a directory or no file is none, and a path through a link is an error. Fails where a link is followed, as a
// path-based read would, or a missing directory is taken for a failure.
#[test]
fn local_attributes_are_read_through_no_link() {
    let source = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let (source, other) = (source.path(), other.path());
    let root = std::fs::File::open(source).unwrap();
    assert_eq!(read_attributes(&root, Path::new("")).unwrap(), None);
    assert_eq!(read_attributes(&root, Path::new("absent")).unwrap(), None);

    std::fs::write(source.join(".gitattributes"), "* merge=union\n").unwrap();
    assert_eq!(
        read_attributes(&root, Path::new("")).unwrap().as_deref(),
        Some(b"* merge=union\n".as_slice())
    );

    std::fs::remove_file(source.join(".gitattributes")).unwrap();
    std::fs::write(other.join("elsewhere"), "Not the rules.\n").unwrap();
    std::os::unix::fs::symlink(other.join("elsewhere"), source.join(".gitattributes")).unwrap();
    assert_eq!(read_attributes(&root, Path::new("")).unwrap(), None);

    std::fs::remove_file(source.join(".gitattributes")).unwrap();
    std::fs::create_dir(source.join(".gitattributes")).unwrap();
    assert_eq!(read_attributes(&root, Path::new("")).unwrap(), None);

    std::fs::write(other.join(".gitattributes"), "Do not read.\n").unwrap();
    std::os::unix::fs::symlink(other, source.join("linked")).unwrap();
    read_attributes(&root, Path::new("linked")).expect_err("a directory that is a link is not opened");
}

/// The update of a prepared merge, as it names itself where it holds and records what it does.
fn application_of(prepared: &Prepared, place: &Place) -> Application {
    Application {
        kind: Kind::Merge,
        work: place.branch.clone(),
        branch: prepared.branch.clone(),
        base: prepared.base.clone(),
        candidate: prepared.candidate.clone(),
        checkout: prepared.checkout.clone(),
        index: prepared.paths.index.clone(),
    }
}

/// A work whose commit and main's commit change different files, so that they merge, and the merge made.
async fn mergeable() -> (Repo, Place, String, String) {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    crate::git::start(&repo.project, &place, "main", "main", ())
        .await
        .unwrap();
    let work = commit(&place.dir, "addition", "From the work.\n");
    let main = commit(&repo.project.repo, "main.txt", "Only on main.\n");
    (repo, place, main, work)
}

// Once the index is reserved and the change of the branch is held, nothing else writes what the update depends on: a
// switch to another branch, a write of `HEAD`'s symbolic reference, a write of main and a commit each fail on a lock,
// and the branch, the head and the files stay. The held change then commits, and sets the recovery reference. Fails
// where the update only reads the head before it writes, as another branch at the same head then takes the write.
#[tokio::test]
async fn a_held_change_of_the_branch_keeps_the_branch_the_head_and_the_index_against_other_writes() {
    let (repo, place, main, work) = mergeable().await;
    let dir = &repo.project.repo;
    let prepared = prepared(&repo, &place, &work).await;
    let application = application_of(&prepared, &place);
    let record = application.to_bytes();
    landing::reserve(&application.lock(), &record).expect("the index is reserved");
    let talk = landing::transact(&prepared).await.expect("the change is prepared");

    let competing: [Vec<&str>; 4] = [
        vec!["switch", "-c", "other"],
        vec!["symbolic-ref", "HEAD", "refs/heads/other"],
        vec!["update-ref", "refs/heads/main", work.as_str()],
        vec!["commit", "--allow-empty", "-q", "-m", "Competing"],
    ];
    for args in &competing {
        // Git retries a lock on a reference for 100 ms by default, and the held lock does not go.
        let mut command = vec!["-c", "core.filesRefLockTimeout=0"];
        command.extend(args);
        let (passed, said) = tried(dir, &command);
        assert!(!passed, "{args:?} passed while the change was held");
        assert!(said.contains("lock"), "{args:?}: {said}");
    }
    assert_eq!(run(dir, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    assert_eq!(run(dir, &["rev-parse", "main"]), main);

    landing::commit(talk).await.expect("the change is committed");

    assert_eq!(run(dir, &["rev-parse", "main"]), prepared.candidate);
    assert_eq!(run(dir, &["rev-parse", "ORIG_HEAD"]), main);
    assert!(landing::landed(&repo.project, &prepared).await.unwrap());
    landing::release(&application.lock(), &record).expect("the reservation is let go of");
    assert!(!application.lock().exists());
}

// A prepared change is held only for the branch the merge was made on: the checkout switched to another branch at the
// same head is refused, though git would take the write, with that branch, main and the recovery reference as they
// were. Fails where only the head is compared, which another branch at the same commit passes.
#[tokio::test]
async fn a_prepared_local_merge_refuses_a_checkout_switched_to_another_branch_at_the_same_head() {
    let (repo, place, main, work) = mergeable().await;
    let dir = &repo.project.repo;
    let prepared = prepared(&repo, &place, &work).await;
    run(dir, &["switch", "-c", "other"]);
    let index = run(dir, &["ls-files", "--stage"]);

    let refused = landing::land(&repo.project, &prepared).await;

    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal for the other branch");
    };
    assert!(why.why.contains("other"), "{}", why.why);
    assert_eq!(run(dir, &["rev-parse", "other"]), main);
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    assert_eq!(run(dir, &["symbolic-ref", "HEAD"]), "refs/heads/other");
    assert!(!tried(dir, &["rev-parse", "--verify", "--quiet", "ORIG_HEAD"]).0);
    assert_eq!(run(dir, &["ls-files", "--stage"]), index);
    assert!(!dir.join("addition").exists());
    assert!(!dir.join(".git/index.lock").exists());
}

/// A work and main whose edits of the greeting conflict, and a second change in the work.
async fn conflicting() -> (Repo, Place, String, String) {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    crate::git::start(&repo.project, &place, "main", "main", ())
        .await
        .unwrap();
    commit(&place.dir, "greeting.txt", "From the work.\n");
    let work = commit(&place.dir, "addition.txt", "An addition.\n");
    let main = commit(&repo.project.repo, "greeting.txt", "From main.\n");
    (repo, place, main, work)
}

/// What a refusal of the update says, and the checkout shown to be as it was: the branch's head, the index, the greeting
/// and the tracked status, with nothing held.
async fn refused_with_nothing_changed(repo: &Repo, prepared: &Prepared, main: &str) -> String {
    let dir = &repo.project.repo;
    let index = run(dir, &["ls-files", "--stage"]);
    let refused = landing::land(&repo.project, prepared).await;
    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal");
    };
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), main);
    assert_eq!(run(dir, &["ls-files", "--stage"]), index);
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(dir.join("greeting.txt")).unwrap(),
        "From main.\n"
    );
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!dir.join(".git/index.wf-agents-pending").exists());
    why.why
}

/// A merge made afresh in the checkout, which reports the conflict of the greeting.
async fn conflicts_afresh(repo: &Repo, place: &Place) {
    let fresh = merge_branch(&repo.project, place, "Greet the user", WHOSE).await;
    let Err(NotMerged::Failed(conflict)) = fresh else {
        panic!("expected the conflict, got {fresh:?}");
    };
    assert!(
        conflict.why.contains("CONFLICT") && conflict.why.contains("greeting.txt"),
        "{}",
        conflict.why
    );
}

// The default merge driver changed after the merge was made, with both tips as they were: the update is refused before
// it writes anything, naming the setting and not its value, and a merge made afresh takes the new setting and reports
// the conflict a union had hidden. Fails where the update goes on with the merge it holds, which lands the union.
#[tokio::test]
async fn a_default_merge_driver_changed_after_the_merge_was_made_refuses_the_update() {
    let (repo, place, main, work) = conflicting().await;
    let dir = &repo.project.repo;
    run(dir, &["config", "merge.default", "union"]);
    let prepared = prepared(&repo, &place, &work).await;
    run(dir, &["config", "merge.default", "text"]);

    let why = refused_with_nothing_changed(&repo, &prepared, &main).await;

    assert!(why.contains("merge.default"), "{why}");
    assert!(!why.contains("union"), "{why}");
    conflicts_afresh(&repo, &place).await;
}

// A local attributes file edited after the merge was made, keeping its path and its length, is refused the same way.
// Fails where the files are compared by name or by size, which this edit passes.
#[tokio::test]
async fn a_local_attributes_file_edited_after_the_merge_was_made_refuses_the_update() {
    let (repo, place, main, work) = conflicting().await;
    let dir = &repo.project.repo;
    write_ignored(dir, ".gitattributes", "greeting.txt merge=union\n");
    let prepared = prepared(&repo, &place, &work).await;
    std::fs::write(dir.join(".gitattributes"), "greeting.txt merge=unite\n").unwrap();

    let why = refused_with_nothing_changed(&repo, &prepared, &main).await;

    assert!(why.contains("the attributes file .gitattributes"), "{why}");
    assert!(!why.contains("merge=unite"), "{why}");
    conflicts_afresh(&repo, &place).await;
}

// The selection of a sparse checkout changed after the merge was made is refused before a file or the index is written,
// though tracked status is clean. Fails where the selection is not compared.
#[tokio::test]
async fn a_sparse_selection_changed_after_the_merge_was_made_refuses_the_update() {
    let (repo, place) = sparse_repo("cone").await;
    let dir = &repo.project.repo;
    let work = run(&place.dir, &["rev-parse", "HEAD"]);
    let prepared = prepared(&repo, &place, &work).await;
    let index = run(dir, &["ls-files", "-t", "--stage"]);
    std::fs::write(dir.join(".git/info/sparse-checkout"), "/*\n!/*/\n/hide/\n").unwrap();

    let refused = landing::land(&repo.project, &prepared).await;

    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal for the selection");
    };
    assert!(why.why.contains("the sparse checkout selection"), "{}", why.why);
    assert_eq!(run(dir, &["ls-files", "-t", "--stage"]), index);
    assert!(!dir.join("show/new.txt").exists());
    assert!(!dir.join("hide").exists());
    assert!(!dir.join(".git/index.lock").exists());
}

// The update that was running when the engine stopped, in the middle of writing the files, is reported by the retry with
// what it left, and is not undone, finished or made again: main stays, the reservation stays, and nothing new is made.
// The write is held by a filter that waits, run only in the owner's checkout. Fails where a retry ignores what is left
// and merges.
#[tokio::test]
async fn an_update_stopped_during_the_write_is_reported_and_neither_undone_finished_nor_repeated() {
    let repo = Repo::new("true");
    repo.project.allowed.set(vec!["filter.*".to_string()]);
    let dir = repo.project.repo.clone();
    let place = repo.place(WORK);
    crate::git::start(&repo.project, &place, "main", "main", ())
        .await
        .unwrap();
    commit(&place.dir, "incoming.slow", "From the work.\n");
    let main = commit(&dir, "main.txt", "Only on main.\n");
    std::fs::write(dir.join(".git/info/attributes"), "*.slow filter=slow\n").unwrap();
    let started = repo.data.join("started");
    let wait = format!(
        "case \"$PWD\" in */repository) cat;; *) touch '{}'; sleep 30; cat;; esac",
        started.display()
    );
    run(&dir, &["config", "filter.slow.smudge", &wait]);
    {
        let merge = merge_branch(&repo.project, &place, "Greet the user", WHOSE);
        tokio::pin!(merge);
        tokio::select! {
            done = &mut merge => panic!("the merge ended before its write began: {done:?}"),
            () = appears(&started) => {}
        }
    }

    assert_eq!(run(&dir, &["rev-parse", "main"]), main);
    let lock = dir.join(".git/index.lock");
    let held = std::fs::read_to_string(&lock).expect("the reservation is held");
    assert!(held.contains(&format!("work: {}", place.branch)), "{held}");
    let retried = merge_branch(&repo.project, &place, "Greet the user", WHOSE).await;
    let Err(NotMerged::Failed(stopped)) = retried else {
        panic!("expected the stopped update to be reported, got {retried:?}");
    };
    assert!(
        stopped.why.contains("stopped before it was known to be done"),
        "{}",
        stopped.why
    );
    assert!(stopped.why.contains(&lock.display().to_string()), "{}", stopped.why);
    assert!(lock.exists());
    assert_eq!(run(&dir, &["rev-parse", "main"]), main);
    assert!(crate::git::checking(&place).exists());
    // The checkout that was stopped while it wrote left the lock of the index it was writing.
    let pending_lock = dir.join(".git/index.wf-agents-pending.lock");
    assert!(pending_lock.exists());
}

// Once the owner has taken the reservation of an update that stopped away, the retry takes away the index that update was
// writing and its lock and the record of the update, and makes the merge afresh, which lands. The left files are those a
// stop in the middle of the write leaves, as the test of that stop shows.
#[tokio::test]
async fn a_merge_is_made_afresh_once_the_owner_has_taken_the_reservation_of_a_stopped_update_away() {
    let (repo, place, main, work) = mergeable().await;
    let dir = &repo.project.repo;
    let application = Application {
        kind: Kind::Merge,
        work: place.branch.clone(),
        branch: "main".to_string(),
        base: main.clone(),
        candidate: work.clone(),
        checkout: dir.clone(),
        index: dir.join(".git/index"),
    };
    let scratch = crate::git::checking(&place);
    scratch::make(&repo.project, &scratch).unwrap();
    std::fs::write(scratch.join(APPLICATION), application.to_bytes()).unwrap();
    std::fs::write(application.pending(), "an index").unwrap();
    std::fs::write(application.pending_lock(), "").unwrap();

    let merged = merge_branch(&repo.project, &place, "Greet the user", WHOSE)
        .await
        .expect("the merge is made afresh once the owner has settled what the update left");

    assert_eq!(
        run(dir, &["rev-list", "--parents", "-1", "main"]),
        format!("{merged} {main} {work}")
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("addition")).unwrap(),
        "From the work.\n"
    );
    assert!(!application.lock().exists());
    assert!(!application.pending().exists());
    assert!(!application.pending_lock().exists());
    assert!(!crate::git::checking(&place).exists());
}

/// A work that adds `incoming.slow` and a main that adds a file, so that they merge, in a repository whose filter for
/// `*.slow` files runs the shell command `during` only in the owner's checkout, as the update writes the files there: the
/// point where it holds the index and the change of the branch. Gives the merge made as the engine makes it.
async fn merged_while(
    during: impl FnOnce(&Place) -> String,
) -> (Repo, Place, String, String, Result<String, NotMerged>) {
    let repo = Repo::new("true");
    repo.project.allowed.set(vec!["filter.*".to_string()]);
    let dir = repo.project.repo.clone();
    let place = repo.place(WORK);
    crate::git::start(&repo.project, &place, "main", "main", ())
        .await
        .unwrap();
    let work = commit(&place.dir, "incoming.slow", "From the work.\n");
    let main = commit(&dir, "main.txt", "Only on main.\n");
    std::fs::write(dir.join(".git/info/attributes"), "*.slow filter=slow\n").unwrap();
    let smudge = format!("case \"$PWD\" in */repository) cat;; *) {}; cat;; esac", during(&place));
    run(&dir, &["config", "filter.slow.smudge", &smudge]);
    let merged = merge_branch(&repo.project, &place, "Greet the user", WHOSE).await;
    (repo, place, main, work, merged)
}

// Git fails to commit the change of the branch, which the lock of main's file being gone makes it do, after the files were
// written and the index installed, and main is not at the merge: the update says it cannot tell what it did, how far it
// was confirmed done and what it holds, and keeps the reservation, the index and the repository; main stays, and a retry
// reports the stopped update and makes no merge. Fails where a commit that failed is taken for a landed merge, or its
// failure is dropped.
#[tokio::test]
async fn a_commit_that_fails_with_main_not_moved_is_uncertain_keeps_what_it_holds_and_is_not_repeated() {
    let (repo, place, main, _, merged) = merged_while(|_| "rm -f .git/refs/heads/main.lock".to_string()).await;
    let dir = &repo.project.repo;
    let Err(NotMerged::Failed(stopped)) = merged else {
        panic!("expected the update to be uncertain, got {merged:?}");
    };
    let lock = dir.join(".git/index.lock");
    assert!(stopped.why.contains("the new index was installed"), "{}", stopped.why);
    assert!(
        stopped.why.contains("The branch was not confirmed moved"),
        "{}",
        stopped.why
    );
    assert!(stopped.why.contains(&lock.display().to_string()), "{}", stopped.why);
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    let held = std::fs::read_to_string(&lock).expect("the reservation is held");
    assert!(held.contains(&format!("work: {}", place.branch)), "{held}");
    assert!(run(dir, &["ls-files", "--stage", "incoming.slow"]).contains("incoming.slow"));
    assert_eq!(
        std::fs::read_to_string(dir.join("incoming.slow")).unwrap(),
        "From the work.\n"
    );
    assert!(!dir.join(".git/index.wf-agents-pending").exists());
    assert!(crate::git::checking(&place).exists());

    let retried = merge_branch(&repo.project, &place, "Greet the user", WHOSE).await;

    let Err(NotMerged::Failed(again)) = retried else {
        panic!("expected the stopped update to be reported, got {retried:?}");
    };
    assert!(
        again.why.contains("stopped before it was known to be done"),
        "{}",
        again.why
    );
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    assert!(lock.exists());
}

// Git fails to say it committed the change of the branch, and main is at the merge: the merge landed, whatever Git said,
// and is given as it is, with the reservation let go of, the repository taken away, and no other merge made by a retry.
// Fails where the failure to acknowledge is taken for a merge that did not land.
#[tokio::test]
async fn a_commit_git_failed_to_acknowledge_is_a_landed_merge_where_main_is_at_the_merge() {
    let moved = "cand=$(sed -n 's/^candidate: //p' .git/index.lock); rm -f .git/refs/heads/main.lock; \
                 printf '%s\\n' \"$cand\" > .git/refs/heads/main";
    let (repo, place, main, work, merged) = merged_while(|_| moved.to_string()).await;
    let dir = &repo.project.repo;
    let merged = merged.expect("main is at the merge, whatever git said");
    assert_eq!(
        run(dir, &["rev-list", "--parents", "-1", "main"]),
        format!("{merged} {main} {work}")
    );
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!dir.join(".git/index.wf-agents-pending").exists());
    assert!(!crate::git::checking(&place).exists());
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(dir.join("incoming.slow")).unwrap(),
        "From the work.\n"
    );

    let retried = merge_branch(&repo.project, &place, "Greet the user", WHOSE).await;

    assert_eq!(retried, Ok(merged.clone()));
    assert_eq!(run(dir, &["rev-parse", "main"]), merged);
}

// The merge landed, and neither what the update held nor the repository it was made in can be let go of: the reservation's
// content is another's and the directory's parent cannot be written. The merge is given as landed, the reservation that is
// not the update's is left as it is, and nothing is reported as a failure of the merge. Fails where either cleanup's
// failure is made the merge's.
#[tokio::test]
async fn a_merge_that_landed_stays_landed_where_what_it_held_cannot_be_let_go_of() {
    use std::os::unix::fs::PermissionsExt;

    let during = |place: &Place| {
        let parent = crate::git::checking(place).parent().unwrap().display().to_string();
        format!("printf 'somebody else' > .git/index.lock; chmod 555 '{parent}'")
    };
    let (repo, place, main, work, merged) = merged_while(during).await;
    let parent = crate::git::checking(&place).parent().unwrap().to_path_buf();
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();
    let dir = &repo.project.repo;
    let merged = merged.expect("the merge landed, whatever could not be let go of");
    assert_eq!(
        run(dir, &["rev-list", "--parents", "-1", "main"]),
        format!("{merged} {main} {work}")
    );
    assert_eq!(
        std::fs::read_to_string(dir.join(".git/index.lock")).unwrap(),
        "somebody else"
    );
    assert!(crate::git::checking(&place).exists());
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
}

// A tracked file that differs from the merge once the files are written, as it does where something else writes it while
// the update runs, is not taken for a merge that landed: the update says it cannot tell what it did, that the files were
// written and not confirmed to be the merge's, and keeps the reservation, the index it wrote and the repository; main stays.
// Fails where the files are not compared with the merge, or are said to have been checked where the check failed.
#[tokio::test]
async fn a_tracked_file_that_differs_from_the_merge_after_the_write_is_uncertain_and_what_it_holds_is_kept() {
    let (repo, place, main, _, merged) = merged_while(|_| "echo changed >> main.txt".to_string()).await;
    let dir = &repo.project.repo;
    let Err(NotMerged::Failed(stopped)) = merged else {
        panic!("expected the update to be uncertain, got {merged:?}");
    };
    assert!(
        stopped.why.contains("the files differ from the commit after the write"),
        "{}",
        stopped.why
    );
    assert!(stopped.why.contains("M main.txt"), "{}", stopped.why);
    assert!(
        stopped.why.contains("Whether they are the commit's was not confirmed"),
        "{}",
        stopped.why
    );
    assert!(!stopped.why.contains("checked against the commit"), "{}", stopped.why);
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    assert!(dir.join(".git/index.lock").exists());
    assert!(dir.join(".git/index.wf-agents-pending").exists());
    assert!(crate::git::checking(&place).exists());
}

/// Merges the work's head into main in the owner's checkout, as a merge that landed before a retry, and gives the merge.
fn landed_directly(dir: &Path, work: &str) -> String {
    run(dir, &["merge", "--no-ff", "-q", "-m", "Merged earlier", work]);
    run(dir, &["rev-parse", "HEAD"])
}

// A merge that landed and whose reservation was left, as a stop between the commit and the release leaves it, is found
// landed by a retry, which lets go of the reservation, the index the update wrote and its record, because the
// reservation's content is the update's own and the merge is on main; and it gives the merge that landed, not another.
#[tokio::test]
async fn a_landed_merge_whose_reservation_was_left_is_found_and_the_reservation_let_go_of() {
    let (repo, place, main, work) = mergeable().await;
    let dir = &repo.project.repo;
    let merged = landed_directly(dir, &work);
    let application = Application {
        kind: Kind::Merge,
        work: place.branch.clone(),
        branch: "main".to_string(),
        base: main,
        candidate: merged.clone(),
        checkout: dir.clone(),
        index: dir.join(".git/index"),
    };
    let record = application.to_bytes();
    let scratch = crate::git::checking(&place);
    scratch::make(&repo.project, &scratch).unwrap();
    std::fs::write(scratch.join(APPLICATION), &record).unwrap();
    std::fs::write(application.lock(), &record).unwrap();
    std::fs::write(application.pending(), "an index").unwrap();

    let again = merge_branch(&repo.project, &place, "Greet the user", WHOSE).await;

    assert_eq!(again, Ok(merged));
    assert!(!application.lock().exists());
    assert!(!application.pending().exists());
    assert!(!scratch.join(APPLICATION).exists());
}

// A merge that landed is found by a retry after main moved on from it: the merge is given, main's later commit stays
// its head and the work's checkout is not touched. Fails where the retry gives main's head in place of the merge.
#[tokio::test]
async fn a_landed_merge_is_found_after_main_moved_on_from_it() {
    let (repo, place, _, work) = mergeable().await;
    let dir = &repo.project.repo;
    let merged = landed_directly(dir, &work);
    let later = commit(dir, "later.txt", "Later.\n");

    let again = merge_branch(&repo.project, &place, "Greet the user", WHOSE).await;

    assert_eq!(again, Ok(merged));
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), later);
    assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), work);
}

// A reservation whose content is not the update's own is never taken away, whatever the record says: another git
// command's lock is not the engine's to let go of. Fails where a lock is removed by its name.
#[tokio::test]
async fn a_reservation_that_is_not_the_updates_own_is_never_let_go_of() {
    let (repo, place, main, work) = mergeable().await;
    let dir = &repo.project.repo;
    let merged = landed_directly(dir, &work);
    let application = Application {
        kind: Kind::Merge,
        work: place.branch.clone(),
        branch: "main".to_string(),
        base: main,
        candidate: merged.clone(),
        checkout: dir.clone(),
        index: dir.join(".git/index"),
    };
    let scratch = crate::git::checking(&place);
    scratch::make(&repo.project, &scratch).unwrap();
    std::fs::write(scratch.join(APPLICATION), application.to_bytes()).unwrap();
    std::fs::write(application.lock(), "another command's").unwrap();

    let again = merge_branch(&repo.project, &place, "Greet the user", WHOSE).await;

    assert_eq!(again, Ok(merged));
    assert_eq!(
        std::fs::read_to_string(application.lock()).unwrap(),
        "another command's"
    );
    assert!(!scratch.join(APPLICATION).exists());
}

// A registration of a checkout whose directory is gone is found by its whole path, a line break in it included, and
// taken away, with the registration confirmed gone. Fails where the listing is read by lines, which finds a part of the
// path and leaves the registration.
#[tokio::test]
async fn a_registration_of_a_checkout_that_is_gone_is_found_by_its_whole_path_and_taken_away() {
    let repo = Repo::new("true");
    let dir = repo.data.join("worktrees").join("odd\nname.check");
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    run(
        &repo.project.repo,
        &["worktree", "add", "--detach", dir.to_str().unwrap(), "main"],
    );
    std::fs::remove_dir_all(&dir).unwrap();
    let named = |listed: &[std::path::PathBuf]| {
        listed.iter().any(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy() == "odd\nname.check")
        })
    };
    assert!(named(&crate::git::registered(&repo.project.repo).await.unwrap()));

    scratch::vacate(&repo.project, &dir)
        .await
        .expect("the place is cleared");

    assert!(!named(&crate::git::registered(&repo.project.repo).await.unwrap()));
    assert!(!dir.exists());
}

// What stands where the merge is made and is not the engine's, a directory with a file of someone's or a link, is left
// as it is, and said, by the merge and by the work's end alike. Fails where a directory is taken away by its name.
#[tokio::test]
async fn what_the_engine_did_not_make_stands_in_the_way_and_is_left_as_it_is() {
    let (repo, place, _, _) = mergeable().await;
    let scratch = crate::git::checking(&place);
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::write(scratch.join("mine.txt"), "Not the engine's.\n").unwrap();

    let why = scratch::vacate(&repo.project, &scratch)
        .await
        .expect_err("the directory is not the engine's");
    assert!(why.contains("is there already"), "{why}");
    crate::git::remove(&repo.project, &place).await.unwrap();
    assert!(scratch.join("mine.txt").is_file());

    std::fs::remove_dir_all(&scratch).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("other.txt"), "Another's.\n").unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), &scratch).unwrap();
    scratch::vacate(&repo.project, &scratch)
        .await
        .expect_err("a link is not the engine's");
    assert!(elsewhere.path().join("other.txt").is_file());
    assert!(std::fs::symlink_metadata(&scratch).unwrap().file_type().is_symlink());
}

// The work's end takes away the repository a merge was made in, which the marker shows to be the engine's, and keeps
// one whose update stopped partway, with why, until its reservation is gone. Fails where the end takes away what an
// update left.
#[tokio::test]
async fn the_works_end_takes_away_the_merge_repository_and_keeps_what_an_update_left() {
    let (repo, place, main, work) = mergeable().await;
    let dir = &repo.project.repo;
    let scratch = crate::git::checking(&place);
    scratch::make(&repo.project, &scratch).unwrap();
    std::fs::create_dir(scratch.join(scratch::REPOSITORY)).unwrap();
    std::fs::write(scratch.join(scratch::REPOSITORY).join("file"), "Disposable.\n").unwrap();
    let application = Application {
        kind: Kind::Merge,
        work: place.branch.clone(),
        branch: "main".to_string(),
        base: main,
        candidate: work,
        checkout: dir.clone(),
        index: dir.join(".git/index"),
    };
    let record = application.to_bytes();
    std::fs::write(scratch.join(APPLICATION), &record).unwrap();
    std::fs::write(application.lock(), &record).unwrap();

    let why = crate::git::remove(&repo.project, &place)
        .await
        .expect_err("the update stopped partway");

    assert!(why.contains("stopped before it was known to be done"), "{why}");
    assert!(scratch.join(scratch::REPOSITORY).join("file").is_file());
    assert!(application.lock().is_file());

    std::fs::remove_file(application.lock()).unwrap();
    crate::git::remove(&repo.project, &place)
        .await
        .expect("nothing is held");
    assert!(!scratch.exists());
    assert!(!place.dir.exists());
}

// A repository the merge was made in that cannot be taken away is said by the clearing, which confirms the directory is
// gone, and the words are added to the refusal they follow, not put in its place. Fails where the removal's error is
// dropped, which has the clearing succeed with the directory there, or where the refusal is replaced.
#[tokio::test]
async fn a_repository_that_cannot_be_taken_away_is_said_and_added_to_the_refusal_it_follows() {
    use std::os::unix::fs::PermissionsExt;

    let repo = Repo::new("true");
    let place = repo.place(WORK);
    let scratch = crate::git::checking(&place);
    let parent = scratch.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&parent).unwrap();
    scratch::make(&repo.project, &scratch).unwrap();
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555)).unwrap();

    let cleared = scratch::clear(&repo.project, &scratch).await;

    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();
    let why = cleared.expect_err("the directory cannot be taken out of a directory that cannot be written");
    assert!(why.contains(&scratch.display().to_string()), "{why}");
    assert!(scratch.exists());
    let NotMerged::Failed(together) = also(
        NotMerged::refused("The merge was refused.".to_string()),
        &format!("The repository used to prepare the merge could not be taken away: {why}"),
    ) else {
        panic!("expected a failure");
    };
    assert!(together.why.starts_with("The merge was refused.\n"), "{}", together.why);
    assert!(together.why.ends_with(&why), "{}", together.why);
}

// A `core.attributesFile` value is resolved as Git resolves it where the engine can say it: `~/` in the home the engine
// gives Git, a relative path from the checkout, an absolute path as it is; `~user` and an installation prefix are Git's
// alone to expand and give no path. Fails where `~/` is taken for a name in the checkout, which reads no file.
#[test]
fn an_attributes_file_value_is_resolved_as_git_resolves_it_where_the_engine_can_say_it() {
    let home = std::env::var_os("HOME").expect("a home is set");
    let checkout = Path::new("/checkout");
    let resolving = |value: &str| resolved(OsStr::new(value), checkout);

    assert_eq!(resolving("~/rules"), Some(Path::new(&home).join("rules")));
    assert_eq!(resolving("~"), Some(PathBuf::from(&home)));
    assert_eq!(resolving("rules"), Some(PathBuf::from("/checkout/rules")));
    assert_eq!(resolving("/etc/rules"), Some(PathBuf::from("/etc/rules")));
    assert_eq!(resolving("~someone/rules"), None);
    assert_eq!(resolving("%(prefix)/rules"), None);
}

// The objects a merge made go to the project's repository from a pack file written in the private repository, and they
// are the merge's own: the commit and the tree it made, and none that either parent reaches. Fails where the pack holds
// more, as one of every object does, where it is not a file, or where the project does not get the commit.
#[tokio::test]
async fn only_the_objects_the_merge_made_go_to_the_project_from_a_pack_file() {
    let (repo, place, _, work) = mergeable().await;
    let dir = &repo.project.repo;
    let prepared = prepared(&repo, &place, &work).await;
    let git_dir = &prepared.private.git_dir;
    let indexes: Vec<PathBuf> = std::fs::read_dir(git_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with("wf-agents-pack-") && name.ends_with(".idx")
            })
        })
        .collect();
    assert_eq!(indexes.len(), 1, "{indexes:?}");

    let listing = run(git_dir, &["verify-pack", "-v", indexes[0].to_str().unwrap()]);
    let mut held: Vec<&str> = listing
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(' ');
            let (id, kind) = (fields.next()?, fields.next()?);
            ["commit", "tree", "blob", "tag"].contains(&kind).then_some(id)
        })
        .collect();
    held.sort_unstable();
    let tree = run(dir, &["rev-parse", &format!("{}^{{tree}}", prepared.candidate)]);
    let mut made = vec![prepared.candidate.as_str(), tree.as_str()];
    made.sort_unstable();
    assert_eq!(held, made, "{listing}");
    for id in made {
        assert!(tried(dir, &["cat-file", "-e", id]).0, "{id} did not reach the project");
    }
}

// How the global attributes file of the home is found: Git reads `$XDG_CONFIG_HOME/git/attributes` first where that
// variable is set and not empty, and the file in `$HOME/.config/git` otherwise. `read_rules` reads the second, which is
// the one Git is given to read as long as the engine gives Git `HOME` and no `XDG_CONFIG_HOME` (`cli::KEPT`). Fails where
// that variable is among those Git is given, which this reading would then not follow.
#[test]
fn git_is_given_no_xdg_directory_so_the_attributes_file_of_the_home_is_the_one_it_reads() {
    assert!(crate::cli::KEPT.contains(&"HOME"));
    assert!(!crate::cli::KEPT.contains(&"XDG_CONFIG_HOME"));
}

// A zero exit from git that does not acknowledge the commit is no commit: the dialogue says the program ended where an
// answer was waited for. Fails where an end with status 0 is taken for the acknowledgement.
#[tokio::test]
async fn a_commit_git_ends_without_acknowledging_is_no_commit() {
    let mut command = tokio::process::Command::new("sh");
    command.args(["-c", "read line; exit 0"]);
    let talk = Dialogue::begin(command, Duration::from_secs(20)).expect("the shell starts");

    let why = landing::commit(talk).await.expect_err("nothing was acknowledged");

    assert!(why.contains("ended where its answer was waited for"), "{why}");
}

/// What the private repository lists as its configuration: what `git init` writes, the engine's safe settings, and the
/// entries given.
fn private_listing(extra: &[(&str, &str, Option<&str>)]) -> Vec<u8> {
    let safe: Vec<(String, String)> = crate::git::SAFE
        .windows(2)
        .filter(|pair| pair[0] == "-c")
        .filter_map(|pair| pair[1].split_once('='))
        .map(|(key, value)| (key.to_ascii_lowercase(), value.to_string()))
        .collect();
    let mut entries: Vec<(&str, &str, Option<&str>)> = vec![
        ("local", "core.repositoryformatversion", Some("0")),
        ("local", "core.bare", Some("false")),
    ];
    entries.extend(
        safe.iter()
            .map(|(key, value)| ("command", key.as_str(), Some(value.as_str()))),
    );
    entries.extend_from_slice(extra);
    let mut listed = Vec::new();
    for (scope, key, value) in entries {
        listed.extend_from_slice(scope.as_bytes());
        listed.push(0);
        listed.extend_from_slice(key.as_bytes());
        if let Some(value) = value {
            listed.push(b'\n');
            listed.extend_from_slice(value.as_bytes());
        }
        listed.push(0);
    }
    listed
}

// Only what a merge reads is lent to the private repository: the main branch's options under the name Git reads them by
// for a detached head, the merge and rename settings, and the drivers and filters the repository names; not another
// branch's options, a credential helper, a pager, a signature check or a name. Fails where a setting is lent that a
// merge does not read, or one is dropped.
#[test]
fn only_what_a_merge_reads_is_lent() {
    let mut inputs = Inputs::new("main", Path::new("/owner"));
    for (key, value) in [
        ("branch.main.mergeoptions", "-X ours"),
        ("branch.other.mergeoptions", "-s ours"),
        ("merge.default", "union"),
        ("merge.verifysignatures", "true"),
        ("credential.helper", "store"),
        ("core.pager", "less"),
        ("user.name", "Someone"),
        ("filter.lfs.smudge", "git-lfs smudge"),
        ("merge.mine.driver", "mine %A"),
        ("core.sparsecheckout", "true"),
    ] {
        inputs.read(key, Some(value.as_bytes()));
    }
    let lent = inputs.lent().unwrap();
    let with = lent.with(&tester());
    let keys: Vec<&str> = with.config.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "branch.HEAD.mergeoptions",
            "merge.default",
            "filter.lfs.smudge",
            "merge.mine.driver",
            "core.sparsecheckout"
        ]
    );
    assert!(lent.sparse());
}

// A key given with a value and without one, or a key with no value whose name git cannot be given on its command line,
// cannot be lent as the checkout has it: refused, saying the key and never a value.
#[test]
fn a_setting_git_cannot_be_given_as_the_checkout_has_it_is_refused_without_its_value() {
    let mut mixed = Inputs::new("main", Path::new("/owner"));
    mixed.read("merge.renormalize", None);
    mixed.read("merge.renormalize", Some(b"secret value"));
    let why = mixed.lent().expect_err("the two forms cannot be given in their order");
    assert!(why.contains("merge.renormalize") && !why.contains("secret"), "{why}");

    let mut odd = Inputs::new("main", Path::new("/owner"));
    odd.read("filter.a=b.required", None);
    let why = odd.lent().expect_err("the key cannot be given on a command line");
    assert!(why.contains("filter.a=b.required"), "{why}");
}

// The private repository's configuration is checked against what was lent before a file is written there: it passes with
// what `git init` writes, the engine's safe settings and what was lent; and any other scope, a setting not lent, a setting
// lent and missing, or a key of its own that `git init` does not write is refused, naming the key and never the value.
#[test]
fn the_private_configuration_is_what_was_lent_and_nothing_else() {
    let mut inputs = Inputs::new("main", Path::new("/owner"));
    inputs.read("merge.default", Some(b"union"));
    let lent = inputs.lent().unwrap();
    let union = ("command", "merge.default", Some("union"));
    lent.verified(&private_listing(&[union]))
        .expect("what was lent is there");
    for (what, extra, key) in [
        (
            "a global setting",
            vec![("global", "merge.default", Some("hidden")), union],
            "global",
        ),
        (
            "a setting not lent",
            vec![union, ("command", "core.pager", Some("hidden"))],
            "core.pager",
        ),
        ("a setting that is missing", vec![], "merge.default"),
        (
            "a local key",
            vec![union, ("local", "user.name", Some("hidden"))],
            "user.name",
        ),
        (
            "a worktree key",
            vec![union, ("worktree", "core.bare", Some("hidden"))],
            "worktree",
        ),
    ] {
        let why = lent.verified(&private_listing(&extra)).expect_err(what);
        assert!(why.contains(key), "{what}: {why}");
        assert!(!why.contains("hidden"), "{what}: {why}");
    }
}

/// A repository whose main is at `from`, and a commit `to` on another branch that holds `from` and adds a file.
fn aheadable() -> (Repo, String, String) {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let from = run(dir, &["rev-parse", "main"]);
    run(dir, &["switch", "-q", "-c", "ahead"]);
    let to = commit(dir, "addition", "From ahead.\n");
    run(dir, &["switch", "-q", "main"]);
    (repo, from, to)
}

// A move of main prepared is made only for the branch it was prepared on: the checkout switched to another branch at the
// same head is refused, though a fast-forward by `git merge` would take the write there, with that branch, main, the
// index and the files as they were. Git's own `merge --ff-only` run in the checkout after such a switch exits 0, moves
// the other branch and leaves main (`research/ignored-files-on-local-main.md`), so this has no run before the change:
// the prepared and the put-in update are one command there. Fails where only the head is compared, which another branch
// at the same commit passes.
#[tokio::test]
async fn a_prepared_advance_refuses_a_checkout_switched_to_another_branch_at_the_same_head() {
    let (repo, from, to) = aheadable();
    let dir = &repo.project.repo;
    let prepared = prepare_advance(&repo.project, dir, &Moving::main(&repo.project), &from, &to, &mut None)
        .await
        .expect("the move is prepared");
    run(dir, &["switch", "-q", "-c", "other"]);
    let index = run(dir, &["ls-files", "--stage"]);

    let refused = landing::land(&repo.project, &prepared).await;

    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal for the other branch, got {refused:?}");
    };
    assert!(why.why.contains("other"), "{}", why.why);
    assert_eq!(run(dir, &["rev-parse", "other"]), from);
    assert_eq!(run(dir, &["rev-parse", "main"]), from);
    assert_eq!(run(dir, &["symbolic-ref", "HEAD"]), "refs/heads/other");
    assert_eq!(run(dir, &["ls-files", "--stage"]), index);
    assert!(!dir.join("addition").exists());
    assert!(!dir.join(".git/index.lock").exists());
}

// Main is moved only from the commit it was prepared at to a commit that holds it: main moved on since, or a target that
// does not hold main's head, is refused with the checkout as it was and nothing held. Fails where either is moved to.
#[tokio::test]
async fn an_advance_is_refused_where_main_moved_or_the_target_does_not_hold_it() {
    let (repo, from, to) = aheadable();
    let dir = &repo.project.repo;
    let later = commit(dir, "later", "Later.\n");

    let moved = advance(&repo.project, dir, &Moving::main(&repo.project), &from, &to, &mut None).await;
    let Err(Stopped::Refused(NotMerged::Failed(why))) = moved else {
        panic!("expected a refusal for the moved main, got {moved:?}");
    };
    assert!(why.why.contains(&later) && why.why.contains(&from), "{}", why.why);

    let apart = advance(&repo.project, dir, &Moving::main(&repo.project), &later, &to, &mut None).await;
    let Err(Stopped::Refused(NotMerged::Failed(why))) = apart else {
        panic!("expected a refusal for a target that does not hold main, got {apart:?}");
    };
    assert!(why.why.contains("does not hold"), "{}", why.why);
    assert_eq!(run(dir, &["rev-parse", "main"]), later);
    assert!(!dir.join("addition").exists());
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!dir.join(".git").join(ADVANCING).exists(), "nothing is left prepared");
}

// A move that is under way when the engine stops, in the middle of writing the files, is reported by the retry with what it
// left, and is not undone, finished or made again, as a merge's is. The write is held by a filter that waits, which the
// private repository the move is prepared in never runs, since it writes no file. Fails where a retry ignores what is left
// and moves main.
#[tokio::test]
async fn an_advance_stopped_during_the_write_is_reported_and_neither_undone_finished_nor_repeated() {
    let repo = Repo::new("true");
    repo.project.allowed.set(vec!["filter.*".into()]);
    let dir = repo.project.repo.clone();
    let from = run(&dir, &["rev-parse", "main"]);
    run(&dir, &["switch", "-q", "-c", "ahead"]);
    let to = commit(&dir, "incoming.slow", "From ahead.\n");
    run(&dir, &["switch", "-q", "main"]);
    std::fs::write(dir.join(".git/info/attributes"), "*.slow filter=slow\n").unwrap();
    let started = repo.data.join("started");
    let wait = format!("touch '{}'; sleep 30; cat", started.display());
    run(&dir, &["config", "filter.slow.smudge", &wait]);
    {
        let main = Moving::main(&repo.project);
        let mut prepared_in = None;
        let moving = advance(&repo.project, &dir, &main, &from, &to, &mut prepared_in);
        tokio::pin!(moving);
        tokio::select! {
            done = &mut moving => panic!("the move ended before its write began: {done:?}"),
            () = appears(&started) => {}
        }
    }

    assert_eq!(run(&dir, &["rev-parse", "main"]), from);
    let lock = dir.join(".git/index.lock");
    let held = std::fs::read_to_string(&lock).expect("the reservation is held");
    assert!(
        held.contains("kind: advance") && held.contains(&format!("candidate: {to}")),
        "{held}"
    );
    let retried = advance(&repo.project, &dir, &Moving::main(&repo.project), &from, &to, &mut None).await;
    let Err(Stopped::Refused(NotMerged::Failed(stopped))) = retried else {
        panic!("expected the stopped update to be reported, got {retried:?}");
    };
    assert!(
        stopped.why.contains("stopped before it was known to be done"),
        "{}",
        stopped.why
    );
    assert!(stopped.why.contains(&lock.display().to_string()), "{}", stopped.why);
    assert!(lock.exists());
    assert_eq!(run(&dir, &["rev-parse", "main"]), from);
    assert!(dir.join(".git").join(ADVANCING).exists());
}

/// A move of main prepared as [`aheadable`] has it, then what `change` does to the checkout, then the move put in, which
/// must be refused with these words, and with the checkout as `change` left it: every file, reference and index entry,
/// the reservation of the index where `change` made one, and no index of the update's own. Gives the repository.
async fn an_advance_refused_after(setup: impl FnOnce(&Path), change: impl FnOnce(&Path), needle: &str) -> Repo {
    let (repo, from, to) = aheadable();
    let dir = &repo.project.repo;
    setup(dir);
    let prepared = prepare_advance(&repo.project, dir, &Moving::main(&repo.project), &from, &to, &mut None)
        .await
        .expect("the move is prepared");
    change(dir);
    let state = checkout_state(dir);
    let reserved = dir.join(".git/index.lock").exists();

    let refused = landing::land(&repo.project, &prepared).await;

    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal that names {needle}, got {refused:?}");
    };
    assert!(why.why.contains(needle), "{}", why.why);
    assert_eq!(checkout_state(dir), state);
    assert_eq!(dir.join(".git/index.lock").exists(), reserved);
    assert!(!dir.join(".git/index.wf-agents-pending").exists());
    repo
}

// A prepared move is put in only where what it was prepared on is what the checkout still is: each change of the
// checkout between the two, the ones Git's own fast-forward would read or be stopped by, is refused with nothing written.
// Each fails where the update writes the files over what has changed.
#[tokio::test]
async fn a_prepared_advance_keeps_an_ignored_file_that_appears_in_the_way_after_it_was_prepared() {
    let repo = an_advance_refused_after(|_| (), |dir| write_ignored(dir, "addition", "Mine.\n"), "addition").await;
    assert_eq!(
        std::fs::read_to_string(repo.project.repo.join("addition")).unwrap(),
        "Mine.\n"
    );
}

#[tokio::test]
async fn a_prepared_advance_refuses_a_change_staged_after_it_was_prepared() {
    an_advance_refused_after(
        |_| (),
        |dir| {
            std::fs::write(dir.join("greeting.txt"), "Staged.\n").unwrap();
            run(dir, &["add", "greeting.txt"]);
        },
        "not committed",
    )
    .await;
}

#[tokio::test]
async fn a_prepared_advance_refuses_a_tracked_file_edited_after_it_was_prepared() {
    an_advance_refused_after(
        |_| (),
        |dir| std::fs::write(dir.join("greeting.txt"), "Edited.\n").unwrap(),
        "not committed",
    )
    .await;
}

#[tokio::test]
async fn a_prepared_advance_refuses_an_attributes_file_of_the_git_directory_edited_after_it_was_prepared() {
    an_advance_refused_after(
        |dir| std::fs::write(dir.join(".git/info/attributes"), "*.zzz text\n").unwrap(),
        |dir| std::fs::write(dir.join(".git/info/attributes"), "*.zzy text\n").unwrap(),
        "info/attributes",
    )
    .await;
}

#[tokio::test]
async fn a_prepared_advance_refuses_a_setting_that_decides_the_files_changed_after_it_was_prepared() {
    an_advance_refused_after(
        |_| (),
        |dir| {
            run(dir, &["config", "core.autocrlf", "true"]);
        },
        "core.autocrlf",
    )
    .await;
}

#[tokio::test]
async fn a_prepared_advance_refuses_a_main_that_moved_after_it_was_prepared() {
    let (repo, from, to) = aheadable();
    let dir = &repo.project.repo;
    let prepared = prepare_advance(&repo.project, dir, &Moving::main(&repo.project), &from, &to, &mut None)
        .await
        .expect("the move is prepared");
    let later = commit(dir, "later", "Later.\n");
    let state = checkout_state(dir);

    let refused = landing::land(&repo.project, &prepared).await;

    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal for the moved main, got {refused:?}");
    };
    assert!(why.why.contains("moved") && why.why.contains(&later), "{}", why.why);
    assert_eq!(checkout_state(dir), state);
    assert_eq!(run(dir, &["rev-parse", "main"]), later);
    assert!(!dir.join("addition").exists());
    assert!(!dir.join(".git/index.lock").exists());
}

// A reservation of the index that is there after the move was prepared is another git command's, or one that stopped:
// the move is refused naming it, and the reservation is not touched. Fails where the reservation is taken away.
#[tokio::test]
async fn a_prepared_advance_leaves_an_index_reservation_that_appeared_after_it_was_prepared() {
    let repo = an_advance_refused_after(
        |_| (),
        |dir| std::fs::write(dir.join(".git/index.lock"), "Another command's.\n").unwrap(),
        "index.lock",
    )
    .await;
    assert_eq!(
        std::fs::read_to_string(repo.project.repo.join(".git/index.lock")).unwrap(),
        "Another command's.\n"
    );
}

// The rules that convert the files are read where the files are written, as Git's merge reads them: an attributes file the
// checkout gets after the move was prepared still converts what the move writes. Fails where the move is written by the
// rules it was prepared with.
#[tokio::test]
async fn a_prepared_advance_writes_by_the_attributes_the_checkout_has_when_it_writes() {
    let (repo, from, to) = aheadable();
    let dir = &repo.project.repo;
    let prepared = prepare_advance(&repo.project, dir, &Moving::main(&repo.project), &from, &to, &mut None)
        .await
        .expect("the move is prepared");
    write_ignored(dir, ".gitattributes", "addition text eol=crlf\n");

    landing::land(&repo.project, &prepared)
        .await
        .expect("the move is put in");

    assert_eq!(run(dir, &["rev-parse", "main"]), to);
    assert_eq!(
        std::fs::read(dir.join("addition")).unwrap(),
        b"From ahead.\r\n".to_vec()
    );
    assert!(!dir.join(".git/index.lock").exists());
}

/// A work whose branch is at `from` in its own worktree, and `to`, a commit on `from` that adds a file, made in a checkout
/// of its own, as the commit of a work's lock files is, so that the branch holds it nowhere.
async fn workable(work: store::WorkNumber) -> (Repo, Place, String, String) {
    let repo = Repo::new("true");
    let (place, from, to) = work_in(&repo, work).await;
    (repo, place, from, to)
}

/// The same, in this repository.
async fn work_in(repo: &Repo, work: store::WorkNumber) -> (Place, String, String) {
    let place = repo.place(work);
    crate::git::start(&repo.project, &place, "main", "main", ())
        .await
        .unwrap();
    let from = run(&place.dir, &["rev-parse", "HEAD"]);
    let side = repo.data.join(format!("side-{}", work.0));
    run(
        &repo.project.repo,
        &["worktree", "add", "-q", "--detach", &side.display().to_string(), &from],
    );
    let to = commit(&side, "addition", "From the lock files.\n");
    run(
        &repo.project.repo,
        &["worktree", "remove", "--force", &side.display().to_string()],
    );
    (place, from, to)
}

// A work's branch is moved forward in the work's own worktree to a commit made already, which becomes its head with no
// merge made, and nothing else moves: main, the owner's checkout and the repository's git directory are as they were,
// and the place the update was prepared in is taken away. Fails where the branch is not moved, where main moves, or where
// the place is left.
#[tokio::test]
async fn a_works_branch_is_moved_forward_in_its_worktree_and_only_it() {
    let (repo, place, from, to) = workable(WORK).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let scratch = crate::git::checking(&place);

    advance(
        &repo.project,
        &place.dir,
        &Moving::work(&place.branch, &scratch),
        &from,
        &to,
        &mut None,
    )
    .await
    .expect("the branch is moved");

    assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), to);
    assert_eq!(run(&place.dir, &["rev-parse", &place.reference()]), to);
    assert_eq!(
        std::fs::read_to_string(place.dir.join("addition")).unwrap(),
        "From the lock files.\n"
    );
    assert!(run(&place.dir, &["status", "--porcelain"]).is_empty());
    assert_eq!(run(&repo.project.repo, &["rev-parse", "main"]), main);
    assert!(!repo.project.repo.join("addition").exists());
    assert!(!scratch.exists(), "the place the update was prepared in is taken away");
    assert!(!repo.project.repo.join(".git").join(ADVANCING).exists());
}

// A file the work's worktree ignores that the commit writes is kept, and the move is refused with the branch, the index
// and the file as they were; the place it was prepared in is taken away. Fails where the file is overwritten.
#[tokio::test]
async fn an_ignored_file_of_the_worktree_in_the_way_of_the_move_of_its_branch_is_kept() {
    let (repo, place, from, to) = workable(WORK).await;
    // The rule is the worktree's alone, and ignores itself.
    std::fs::write(place.dir.join(".gitignore"), ".gitignore\naddition\n").unwrap();
    std::fs::write(place.dir.join("addition"), "Mine.\n").unwrap();
    let index = run(&place.dir, &["ls-files", "--stage"]);
    let scratch = crate::git::checking(&place);

    let refused = advance(
        &repo.project,
        &place.dir,
        &Moving::work(&place.branch, &scratch),
        &from,
        &to,
        &mut None,
    )
    .await;

    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal for the ignored file, got {refused:?}");
    };
    assert!(why.why.contains("addition"), "{}", why.why);
    assert_eq!(std::fs::read_to_string(place.dir.join("addition")).unwrap(), "Mine.\n");
    assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), from);
    assert_eq!(run(&place.dir, &["rev-parse", &place.reference()]), from);
    assert_eq!(run(&place.dir, &["ls-files", "--stage"]), index);
    assert!(!scratch.exists());
}

// A worktree on another branch than the work's is refused, as a checkout of main on another branch is, naming the branch
// it should be on. Fails where the worktree's own branch is not looked at, which moves the other branch.
#[tokio::test]
async fn a_worktree_on_another_branch_is_refused_the_move_of_the_works_branch() {
    let (repo, place, from, to) = workable(WORK).await;
    run(&place.dir, &["switch", "-q", "-c", "other"]);
    let scratch = crate::git::checking(&place);

    let refused = advance(
        &repo.project,
        &place.dir,
        &Moving::work(&place.branch, &scratch),
        &from,
        &to,
        &mut None,
    )
    .await;

    let Err(Stopped::Refused(NotMerged::Failed(why))) = refused else {
        panic!("expected a refusal for the other branch, got {refused:?}");
    };
    assert!(
        why.why.contains("other") && why.why.contains(&place.branch),
        "{}",
        why.why
    );
    assert_eq!(run(&place.dir, &["rev-parse", "other"]), from);
    assert_eq!(run(&place.dir, &["rev-parse", &place.reference()]), from);
    assert!(!place.dir.join("addition").exists());
}

// The moves of the branches of two works, each prepared in its own work's place, wait for none of them, and each moves
// only its own branch. Fails where the two share a place, which one of them finds held.
#[tokio::test]
async fn the_moves_of_two_works_branches_are_prepared_in_places_of_their_own() {
    let repo = Repo::new("true");
    let (one, one_from, one_to) = work_in(&repo, store::WorkNumber(1)).await;
    let (two, two_from, two_to) = work_in(&repo, store::WorkNumber(2)).await;
    let (one_scratch, two_scratch) = (crate::git::checking(&one), crate::git::checking(&two));
    let (one_moving, two_moving) = (
        Moving::work(&one.branch, &one_scratch),
        Moving::work(&two.branch, &two_scratch),
    );

    let (mut one_prepared, mut two_prepared) = (None, None);
    let (first, second) = tokio::join!(
        advance(
            &repo.project,
            &one.dir,
            &one_moving,
            &one_from,
            &one_to,
            &mut one_prepared
        ),
        advance(
            &repo.project,
            &two.dir,
            &two_moving,
            &two_from,
            &two_to,
            &mut two_prepared
        ),
    );

    first.expect("the first work's branch is moved");
    second.expect("the second work's branch is moved");
    assert_eq!(run(&one.dir, &["rev-parse", "HEAD"]), one_to);
    assert_eq!(run(&two.dir, &["rev-parse", "HEAD"]), two_to);
    assert!(!one_scratch.exists() && !two_scratch.exists());
}

/// The state a stop where the update cannot tell what it did leaves for a work's branch: the place it was prepared in,
/// with the record of the update, and the reservation of the worktree's own index, which is in the worktree's part of the
/// repository's git directory, holding the same record.
fn stopped_in_worktree(repo: &Repo, place: &Place, from: &str, to: &str) -> Application {
    let scratch = crate::git::checking(place);
    scratch::make(&repo.project, &scratch).unwrap();
    let index = run(
        &place.dir,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    );
    let application = Application {
        kind: Kind::Advance,
        work: String::new(),
        branch: place.branch.clone(),
        base: from.to_string(),
        candidate: to.to_string(),
        checkout: place.dir.clone(),
        index: PathBuf::from(index),
    };
    let record = application.to_bytes();
    std::fs::write(scratch.join(APPLICATION), &record).unwrap();
    std::fs::write(application.lock(), &record).unwrap();
    application
}

// An update of a work's branch that stopped where it cannot tell what it did is said by the work's worktree and branch,
// not by the owner's checkout, and is kept, with the place it was prepared in, until the work's agent has taken the
// reservation of the index away: the checkout the next request for its lock files makes in the place is refused with
// the words, and made once the reservation is gone. Fails where the words name the owner's checkout or main, where the
// place is taken away with the reservation held, or where the checkout is made while it is.
#[tokio::test]
async fn a_stopped_update_of_a_works_branch_is_said_by_its_worktree_and_kept_until_it_is_settled() {
    let (repo, place, from, to) = workable(WORK).await;
    let scratch = crate::git::checking(&place);
    let application = stopped_in_worktree(&repo, &place, &from, &to);

    // The request for the lock files makes its checkout in the place first, and is refused there with the words.
    let why = crate::git::check_out(&repo.project, &place, crate::git::checking(&place), &from)
        .await
        .expect_err("the update stopped partway");

    assert!(why.contains("stopped before it was known to be done"), "{why}");
    // The checkout it names is the work's worktree, not the repository's own, whose git directory still holds the
    // reservation of the worktree's index.
    assert!(
        why.contains(&format!("in {} stopped before", place.dir.display())),
        "{why}"
    );
    assert!(why.contains(&format!("{} is at ", place.branch)), "{why}");
    assert!(
        !why.contains(&format!("in {} stopped", repo.project.repo.display())),
        "{why}"
    );
    assert!(scratch.join(APPLICATION).is_file());
    assert!(application.lock().is_file());

    std::fs::remove_file(application.lock()).unwrap();
    let checkout = crate::git::check_out(&repo.project, &place, crate::git::checking(&place), &from)
        .await
        .expect("the checkout is made once the reservation is gone");
    crate::git::take_away_check(&repo.project, &checkout).await.unwrap();
    assert!(!scratch.exists());
}

// The work's end takes the worktree away first, and with it the reservation of its index, which is in the worktree's own
// part of the git directory: the place the update was prepared in is then settled and taken away, so that the work ends
// with nothing left that needs looking at. Fails where the place is taken away first, which finds the reservation held and
// keeps the work from ending.
#[tokio::test]
async fn the_works_end_takes_away_a_stopped_update_of_its_own_branch_with_its_worktree() {
    let (repo, place, from, to) = workable(WORK).await;
    let application = stopped_in_worktree(&repo, &place, &from, &to);
    assert!(application.lock().is_file());

    crate::git::remove(&repo.project, &place)
        .await
        .expect("the worktree goes with the reservation, and the work ends");

    assert!(!place.dir.exists());
    assert!(!crate::git::checking(&place).exists());
}

// The record of an update names the branch it moves and the checkout it writes, and reads back whole, a path with a line
// break and bytes that are no text included. Fails where the record keeps no branch, or where a path is read by its
// lines.
#[test]
fn the_record_of_an_update_reads_back_with_its_branch_and_its_checkout() {
    use std::os::unix::ffi::OsStringExt;

    let application = Application {
        kind: Kind::Advance,
        work: String::new(),
        branch: "work-7-0123abcd".to_string(),
        base: "a".repeat(40),
        candidate: "b".repeat(40),
        checkout: PathBuf::from(std::ffi::OsString::from_vec(b"/data/a\nindex: b\xff".to_vec())),
        index: PathBuf::from("/data/.git/worktrees/a/index"),
    };

    let read = Application::parse(&application.to_bytes()).expect("the record is read");

    assert!(read.kind == Kind::Advance);
    assert_eq!(read.branch, application.branch);
    assert_eq!(read.base, application.base);
    assert_eq!(read.candidate, application.candidate);
    assert_eq!(read.checkout, application.checkout);
    assert_eq!(read.index, application.index);
}
