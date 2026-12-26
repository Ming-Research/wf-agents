//! The local main branch following the main the host fetched ([`follow_main`]): moved forward where it can be moved
//! without losing anything, and left, with the reason, where it cannot.

use super::{Repo, checkout_state, commit, commit_with, file_command, run, write_ignored};
use crate::git::{Followed, follow_main};

/// A repository whose main is checked out, with a commit of `weather.txt` on another branch `fetched` that is main's
/// head and one commit more; gives the repository and that commit. The checkout is on `main` unless the test moves it.
fn behind() -> (Repo, String) {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    run(dir, &["switch", "-q", "-c", "fetched"]);
    let head = commit(dir, "weather.txt", "Sunny.\n");
    run(dir, &["switch", "-q", "main"]);
    (repo, head)
}

#[tokio::test]
async fn a_main_that_no_directory_holds_is_moved_to_the_fetched_head() {
    let (repo, head) = behind();
    run(&repo.project.repo, &["switch", "-q", "fetched"]);
    let followed = follow_main(&repo.project, &head).await.expect("it is read");
    assert_eq!(followed, Followed::Moved);
    assert_eq!(run(&repo.project.repo, &["rev-parse", "refs/heads/main"]), head);
}

#[tokio::test]
async fn a_main_checked_out_clean_is_moved_with_its_files() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    write_ignored(dir, "notes.txt", "Mine.\n");
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Moved));
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), head);
    assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Sunny.\n");
    assert_eq!(std::fs::read_to_string(dir.join("notes.txt")).unwrap(), "Mine.\n");
}

#[tokio::test]
async fn fetched_main_that_would_overwrite_an_ignored_file_leaves_main_and_the_file() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    write_ignored(dir, "weather.txt", "Mine.\n");

    let result = follow_main(&repo.project, &head).await;

    assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Mine.\n");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was);
    assert_eq!(run(dir, &["status", "--porcelain", "--untracked-files=no"]), "");
    let Ok(Followed::Left(left)) = result else {
        panic!("the checkout and main are left: {result:?}");
    };
    assert!(
        left.why.contains("weather.txt") && left.why.contains("untracked"),
        "{left:?}"
    );
}

#[tokio::test]
async fn a_main_checked_out_in_another_directory_is_moved_there() {
    let (repo, head) = behind();
    let (repo_dir, other) = (&repo.project.repo, repo.data.join("other"));
    run(repo_dir, &["switch", "-q", "fetched"]);
    run(
        repo_dir,
        &["worktree", "add", "-q", &other.display().to_string(), "main"],
    );
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Moved));
    assert_eq!(std::fs::read_to_string(other.join("weather.txt")).unwrap(), "Sunny.\n");
    assert_eq!(run(&other, &["rev-parse", "HEAD"]), head);
}

#[tokio::test]
async fn a_checkout_with_a_change_not_committed_keeps_its_main_its_files_and_its_change() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    std::fs::write(dir.join("greeting.txt"), "Mine.\n").unwrap();
    let Ok(Followed::Left(left)) = follow_main(&repo.project, &head).await else {
        panic!("a checkout that holds a change is left");
    };
    assert!(left.why.contains("changes that are not committed"), "{left:?}");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was);
    assert_eq!(std::fs::read_to_string(dir.join("greeting.txt")).unwrap(), "Mine.\n");
    assert!(!dir.join("weather.txt").exists());
}

#[tokio::test]
async fn a_change_not_committed_in_another_directory_that_holds_main_leaves_it_and_names_that_directory() {
    let (repo, head) = behind();
    let (dir, other) = (&repo.project.repo, repo.data.join("other"));
    run(dir, &["switch", "-q", "fetched"]);
    run(dir, &["worktree", "add", "-q", &other.display().to_string(), "main"]);
    std::fs::write(other.join("greeting.txt"), "Mine.\n").unwrap();
    let Ok(Followed::Left(left)) = follow_main(&repo.project, &head).await else {
        panic!("a directory that holds a change is left");
    };
    assert!(left.why.contains("changes that are not committed"), "{left:?}");
    assert!(left.why.contains("other"), "it says which directory: {left:?}");
}

#[tokio::test]
async fn a_main_that_holds_a_commit_the_fetched_head_does_not_is_left() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let own = commit(dir, "own.txt", "Mine.\n");
    let Ok(Followed::Left(left)) = follow_main(&repo.project, &head).await else {
        panic!("a main that diverged is left");
    };
    assert!(left.why.contains("not behind"), "{left:?}");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), own);
}

#[tokio::test]
async fn a_main_at_the_fetched_head_is_the_same_and_no_main_is_made() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let main = run(dir, &["rev-parse", "refs/heads/main"]);
    assert_eq!(follow_main(&repo.project, &main).await, Ok(Followed::Same));
    run(dir, &["switch", "-q", "fetched"]);
    run(dir, &["branch", "-q", "-D", "main"]);
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Absent));
    let made = crate::git::said(
        crate::programs::Git::Read,
        dir,
        &["rev-parse", "--verify", "--quiet", "refs/heads/main"],
    )
    .await
    .unwrap();
    assert!(!made.ok, "no main is made");
}

#[tokio::test]
async fn a_merge_under_way_in_a_clean_checkout_keeps_its_main_and_its_files() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    // A merge under way leaves the commit it merges in `MERGE_HEAD`, and no change that status lists.
    std::fs::write(dir.join(".git/MERGE_HEAD"), format!("{head}\n")).unwrap();
    assert_eq!(run(dir, &["status", "--porcelain", "--untracked-files=no"]), "");
    let Ok(Followed::Left(left)) = follow_main(&repo.project, &head).await else {
        panic!("a checkout with a merge under way is left");
    };
    assert!(left.why.contains("a merge is under way"), "{left:?}");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was);
    assert!(!dir.join("weather.txt").exists());
}

/// The follow of a fetched head in a repository whose setting `key` is `value`, which names a strategy that Git does not
/// fast-forward under (`subtree` or `ours`, which `builtin/merge.c` marks `NO_FAST_FORWARD`), for the main branch or as
/// the default of a merge of two heads: main follows to that very commit, with no merge made and no other branch moved.
async fn follows_with_no_merge_under(key: &str, value: &str) {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    run(dir, &["config", key, value]);
    let configured = run(dir, &["config", "--list", "--show-origin"]);
    let others = run(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/heads/fetched",
        ],
    );

    assert_eq!(
        follow_main(&repo.project, &head).await,
        Ok(Followed::Moved),
        "{key}={value}"
    );

    assert_eq!(run(dir, &["config", "--list", "--show-origin"]), configured);

    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), head, "{key}={value}");
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), head, "{key}={value}");
    assert_eq!(run(dir, &["status", "--porcelain"]), "", "{key}={value}");
    assert_eq!(
        run(
            dir,
            &[
                "for-each-ref",
                "--format=%(refname) %(objectname)",
                "refs/heads/fetched"
            ]
        ),
        others
    );
    assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Sunny.\n");
}

// Main follows the fetched head to that very commit whatever strategy the repository's settings name: `merge --ff-only`
// makes a merge commit of a head under `-s subtree` or `-s ours`. Each fails where main is left at a commit that is not
// the fetched head.
#[tokio::test]
async fn a_subtree_option_of_the_main_branch_makes_the_follow_no_merge() {
    follows_with_no_merge_under("branch.main.mergeOptions", "-s subtree").await;
}

#[tokio::test]
async fn a_subtree_two_head_strategy_makes_the_follow_no_merge() {
    follows_with_no_merge_under("pull.twohead", "subtree").await;
}

#[tokio::test]
async fn an_ours_option_of_the_main_branch_makes_the_follow_no_merge() {
    follows_with_no_merge_under("branch.main.mergeOptions", "-s ours").await;
}

/// The follow of a fetched head in a repository whose setting `key` is `value`, where an ignored file is in the way of
/// the head: it stays, with main and the checkout as they were.
async fn follow_keeps_an_ignored_file_under(key: &str, value: &str) {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    run(dir, &["config", key, value]);
    let configured = run(dir, &["config", "--list", "--show-origin"]);
    write_ignored(dir, "weather.txt", "Mine.\n");
    let before = checkout_state(dir);

    let result = follow_main(&repo.project, &head).await;

    assert_eq!(checkout_state(dir), before, "{key}={value}");

    assert_eq!(run(dir, &["config", "--list", "--show-origin"]), configured);

    assert_eq!(
        std::fs::read_to_string(dir.join("weather.txt")).unwrap(),
        "Mine.\n",
        "{key}={value}"
    );
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was, "{key}={value}");
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), was, "{key}={value}");
    let Ok(Followed::Left(left)) = result else {
        panic!("the checkout and main are left: {result:?}");
    };
    assert!(left.why.contains("weather.txt"), "{left:?}");
    assert!(!dir.join(".git/index.lock").exists());
}

// An ignored file in the way of the fetched head stays whatever strategy the repository's settings name: `merge --ff-only
// --no-overwrite-ignore` under `-s subtree` makes a merge that overwrites it. Each fails where the file is overwritten
// or main moves.
#[tokio::test]
async fn a_subtree_option_of_the_main_branch_keeps_an_ignored_file_in_the_way_of_the_follow() {
    follow_keeps_an_ignored_file_under("branch.main.mergeOptions", "-s subtree").await;
}

#[tokio::test]
async fn a_subtree_two_head_strategy_keeps_an_ignored_file_in_the_way_of_the_follow() {
    follow_keeps_an_ignored_file_under("pull.twohead", "subtree").await;
}

// `-s ours` makes Git merge, with the tree of main, where the fetched head holds a file an ignored file is in the way
// of: main moves to that merge and the fetched head's change is lost with no file touched. Fails where main moves.
#[tokio::test]
async fn an_ours_option_of_the_main_branch_keeps_an_ignored_file_in_the_way_of_the_follow() {
    follow_keeps_an_ignored_file_under("branch.main.mergeOptions", "-s ours").await;
}

/// A repository whose main records a submodule and whose branch `fetched` holds main and one commit more, with the
/// submodule's second commit and the fetched head. The branch `main` is checked out.
fn submodule_behind() -> (Repo, String, String) {
    let (repo, _, second) = Repo::with_a_submodule("true");
    let head = commit_with(&repo.project.repo, "fetched", &file_command("weather.txt", "Sunny.\n"));
    (repo, second, head)
}

// What the index records for a submodule differently from `HEAD` is a change the owner staged, and stops the follow with
// it left as it is, as any staged change does. Fails where only the submodule's own state is looked at, or a staged link
// is ignored with it.
#[tokio::test]
async fn a_staged_submodule_record_stops_the_follow() {
    let (repo, second, head) = submodule_behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    run(&dir.join("lib"), &["checkout", "-q", &second]);
    run(dir, &["add", "lib"]);
    assert!(run(dir, &["status", "--porcelain", "--untracked-files=no"]).starts_with('M'));

    let result = follow_main(&repo.project, &head).await;

    let Ok(Followed::Left(left)) = result else {
        panic!("a staged change is left: {result:?}");
    };
    assert!(
        left.why.contains("changes that are not committed") && left.why.contains("lib"),
        "{left:?}"
    );
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was);
    assert!(!dir.join("weather.txt").exists());
}

// Two checks of one moved main in turn leave nothing behind and the second finds main at the head: the scratch of the
// move is taken away once the move landed.
#[tokio::test]
async fn a_follow_that_landed_leaves_no_scratch_and_no_reservation() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;

    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Moved));

    assert!(!dir.join(".git/wf-agents-advance").exists());
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!dir.join(".git/index.wf-agents-pending").exists());
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Same));
}

// A follow whose write leaves a tracked file that differs from the fetched head is stopped where the engine cannot tell
// what it did: it says `Stopped`, naming the file that differs and the reservation of the checkout's index, and leaves
// main, the reservation and the checkout as the write left them, for the owner to look at. Fails where such a stop is
// taken for a refusal (`Left`, which says the checkout is as it was), or for a move (`Moved`).
#[tokio::test]
async fn a_follow_whose_write_leaves_a_file_that_differs_is_stopped_and_keeps_what_it_holds() {
    let repo = Repo::new("true");
    repo.project.allowed.set(vec!["filter.*".into()]);
    let dir = repo.project.repo.clone();
    run(&dir, &["switch", "-q", "-c", "fetched"]);
    let head = commit(&dir, "incoming.slow", "From fetched.\n");
    run(&dir, &["switch", "-q", "main"]);
    let was = run(&dir, &["rev-parse", "refs/heads/main"]);
    std::fs::write(dir.join(".git/info/attributes"), "*.slow filter=slow\n").unwrap();
    let smudge = format!("echo changed >> '{}'; cat", dir.join("greeting.txt").display());
    run(&dir, &["config", "filter.slow.smudge", &smudge]);

    let result = follow_main(&repo.project, &head).await;

    let Ok(Followed::Unfinished(update)) = result else {
        panic!("a write whose files cannot be confirmed is a stop: {result:?}");
    };
    assert_eq!(update.commit.as_deref(), Some(head.as_str()));
    assert_eq!(
        std::fs::canonicalize(&update.checkout).unwrap(),
        std::fs::canonicalize(&dir).unwrap()
    );
    let why = update.why.clone();
    let lock = dir.join(".git/index.lock");
    assert!(
        why.contains("the files differ from the commit after the write"),
        "{why}"
    );
    assert!(why.contains("M greeting.txt"), "{why}");
    assert!(why.contains(&lock.display().to_string()), "{why}");
    assert_eq!(run(&dir, &["rev-parse", "refs/heads/main"]), was);
    assert!(lock.exists(), "the reservation is left for the owner");

    // A look after the stop finds the update left unfinished, of the same checkout and commit, so that it is told as
    // one.
    let later = follow_main(&repo.project, &head).await;
    let Ok(Followed::Unfinished(again)) = later else {
        panic!("a later follow finds it left unfinished: {later:?}");
    };
    assert_eq!((again.checkout, again.commit), (update.checkout, update.commit));
}

// A reservation of the checkout's index that is there, which another git command holds or one that stopped left, is left
// as it is: the follow says it is there, moves nothing and leaves nothing of its own. Fails where the reservation is
// taken over, replaced or taken away.
#[tokio::test]
async fn an_index_reservation_that_is_there_is_named_and_left_as_it_is() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let lock = dir.join(".git/index.lock");
    std::fs::write(&lock, "Held by another git command.\n").unwrap();
    let was = checkout_state(dir);

    let result = follow_main(&repo.project, &head).await;

    let Ok(Followed::Left(left)) = result else {
        panic!("a held index is left: {result:?}");
    };
    assert!(left.why.contains(&lock.display().to_string()), "{left:?}");
    assert_eq!(
        std::fs::read_to_string(&lock).unwrap(),
        "Held by another git command.\n"
    );
    assert_eq!(checkout_state(dir), was);
    assert!(!dir.join(".git/wf-agents-advance").exists());
    assert!(!dir.join(".git/index.wf-agents-pending").exists());
}

// A directory of the name the engine prepares a move in that the engine did not make is not taken away and not used:
// the follow says it is there and moves nothing. Fails where it is taken away, which loses what the owner kept there.
#[tokio::test]
async fn a_directory_the_engine_did_not_make_where_a_move_is_prepared_is_left_and_named() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let theirs = dir.join(".git/wf-agents-advance");
    std::fs::create_dir(&theirs).unwrap();
    std::fs::write(theirs.join("mine"), "The owner's.\n").unwrap();
    let was = checkout_state(dir);

    let result = follow_main(&repo.project, &head).await;

    let Ok(Followed::Left(left)) = result else {
        panic!("a directory that is not the engine's is left: {result:?}");
    };
    assert!(left.why.contains("wf-agents-advance"), "{left:?}");
    assert_eq!(std::fs::read_to_string(theirs.join("mine")).unwrap(), "The owner's.\n");
    assert_eq!(checkout_state(dir), was);
}

// What a stopped follow left, the reservation of the index and the files its write made, is put right by the owner as the
// words it said ask, and the next follow goes on from there: it moves main to the fetched head and leaves none of the
// stopped update behind. Fails where the engine keeps refusing for what the owner has taken away, or leaves the
// directory or the unfinished index of the update it settled.
#[tokio::test]
async fn a_follow_goes_on_once_the_owner_has_put_right_what_a_stopped_follow_left() {
    let repo = Repo::new("true");
    repo.project.allowed.set(vec!["filter.*".into()]);
    let dir = repo.project.repo.clone();
    run(&dir, &["switch", "-q", "-c", "fetched"]);
    let head = commit(&dir, "incoming.slow", "From fetched.\n");
    run(&dir, &["switch", "-q", "main"]);
    let was = run(&dir, &["rev-parse", "refs/heads/main"]);
    std::fs::write(dir.join(".git/info/attributes"), "*.slow filter=slow\n").unwrap();
    let smudge = format!("echo changed >> '{}'; cat", dir.join("greeting.txt").display());
    run(&dir, &["config", "filter.slow.smudge", &smudge]);
    let stopped = follow_main(&repo.project, &head).await;
    assert!(matches!(stopped, Ok(Followed::Unfinished(_))), "{stopped:?}");
    assert_eq!(run(&dir, &["rev-parse", "refs/heads/main"]), was);

    std::fs::remove_file(dir.join(".git/index.lock")).unwrap();
    std::fs::remove_file(dir.join("incoming.slow")).unwrap();
    run(&dir, &["checkout", "-q", "--", "greeting.txt"]);
    run(&dir, &["config", "--unset", "filter.slow.smudge"]);
    std::fs::remove_file(dir.join(".git/info/attributes")).unwrap();
    assert_eq!(run(&dir, &["status", "--porcelain"]), "");

    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Moved));

    assert_eq!(run(&dir, &["rev-parse", "refs/heads/main"]), head);
    assert_eq!(run(&dir, &["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(dir.join("incoming.slow")).unwrap(),
        "From fetched.\n"
    );
    assert_eq!(std::fs::read_to_string(dir.join("greeting.txt")).unwrap(), "Hello.\n");
    for entry in std::fs::read_dir(dir.join(".git")).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(
            !name.starts_with("index.") && !name.starts_with("wf-agents"),
            "the update left {name}"
        );
    }
}

/// [`behind`] with two more commits on the fetched main, three in all; gives the repository and its head.
fn three_behind() -> (Repo, String) {
    let (repo, _) = behind();
    let dir = &repo.project.repo;
    run(dir, &["switch", "-q", "fetched"]);
    commit(dir, "second.txt", "Two.\n");
    let head = commit(dir, "third.txt", "Three.\n");
    run(dir, &["switch", "-q", "main"]);
    (repo, head)
}

// A lock of the index the engine did not make stops the follow, which says how far behind main is; the lock is left as
// it was, empty.
#[tokio::test]
async fn a_foreign_lock_of_the_index_is_left_and_the_follow_says_how_far_behind_main_is() {
    let (repo, head) = three_behind();
    let dir = &repo.project.repo;
    let lock = dir.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let result = follow_main(&repo.project, &head).await;
    let Ok(Followed::Left(left)) = result else {
        panic!("a held index is left: {result:?}");
    };
    assert_eq!((left.behind, left.main.as_str()), (Some(3), "main"), "{left:?}");
    assert!(left.why.contains(&lock.display().to_string()), "{left:?}");
    assert_eq!(std::fs::read_to_string(&lock).unwrap(), "");
}

// Where no directory holds main, a lock of its reference the engine did not make stops the move, which is said as left
// like any other, with the lock left as it was.
#[tokio::test]
async fn a_foreign_lock_of_mains_reference_is_left_and_the_follow_is_said_as_left() {
    let (repo, head) = three_behind();
    let dir = &repo.project.repo;
    run(dir, &["switch", "-q", "fetched"]);
    // Git tries a held reference again for a tenth of a second before it gives up, which the test need not wait for.
    run(dir, &["config", "core.filesRefLockTimeout", "0"]);
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    let lock = dir.join(".git/refs/heads/main.lock");
    std::fs::write(&lock, "").unwrap();
    let result = follow_main(&repo.project, &head).await;
    let Ok(Followed::Left(left)) = result else {
        panic!("a held reference is left: {result:?}");
    };
    assert_eq!((left.head.as_str(), left.behind), (was.as_str(), Some(3)), "{left:?}");
    assert_eq!(std::fs::read_to_string(&lock).unwrap(), "");
}

// The observation's remedy for changes that are not committed: stashed, the next follow moves main.
#[tokio::test]
async fn stashing_the_change_that_held_main_lets_the_next_follow_move_it() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    std::fs::write(dir.join("greeting.txt"), "Mine.\n").unwrap();
    assert!(matches!(follow_main(&repo.project, &head).await, Ok(Followed::Left(_))));
    run(dir, &["stash", "push", "-q"]);
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Moved));
}

// The observation's remedy for a local main with a commit of its own: kept on another branch and main put back on the
// remote's main, the next follow finds it up to date.
#[tokio::test]
async fn moving_the_commit_of_a_diverged_main_to_another_branch_lets_the_next_follow_go_on() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let own = commit(dir, "own.txt", "Mine.\n");
    assert!(matches!(follow_main(&repo.project, &head).await, Ok(Followed::Left(_))));
    run(dir, &["branch", "-q", "kept", "main"]);
    run(dir, &["reset", "-q", "--keep", &head]);
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Same));
    assert_eq!(run(dir, &["rev-parse", "kept"]), own);
}

// Where git cannot tell whether main is behind, here for a commit the repository does not hold, main is left and said as
// left like any other, with git's words and how far behind it is unknown, never none.
#[tokio::test]
async fn a_follow_to_a_commit_that_is_not_there_is_said_as_left_with_the_count_unknown() {
    let (repo, _) = behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    let absent = "0123456789012345678901234567890123456789";
    let result = follow_main(&repo.project, absent).await;
    let Ok(Followed::Left(left)) = result else {
        panic!("main is said as left: {result:?}");
    };
    assert_eq!((left.head.as_str(), left.behind), (was.as_str(), None), "{left:?}");
    assert!(left.why.contains("merge-base") && left.why.contains(absent), "{left:?}");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was);
}
