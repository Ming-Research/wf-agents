//! The local host's merge and `run_tests` against repositories made for the tests. A test command runs on a checkout
//! of its own beside the work's worktree, which is taken away however the call ends.

use std::time::Duration;

use decide::HaltId;
use tokio::sync::Mutex;

use super::{
    Repo, WORK, checkout_state, commit, commit_command, commit_with, fast_import, file_command, files_on_disk, landing,
    other_branches, run, sparse_repo, tried, write_ignored,
};
use crate::git::{self, Place};
use crate::held::{Held, Stop};
use crate::host::{Asking, Branch, Host, Local, Named, NotMerged, Pushed, Readied};

fn branch(place: &Place) -> Branch<'_> {
    Branch {
        work: WORK,
        item: store::ItemNumber(36),
        title: "Greet the user",
        about: "",
        place,
        continues: None,
        batch: false,
    }
}

async fn merge_unchecked(repo: &Repo, place: &Place) -> Result<String, NotMerged> {
    crate::acts::merge(
        &repo.local(),
        &branch(place),
        None,
        &Mutex::new(()),
        &|| {},
        &mut Stop::never(),
    )
    .await
}

/// A merge that would write over an ignored file of the owner's, refused with the file, main and the checkout as they
/// were. The file is ignored by the repository's own exclude list, or, where `by_tracked_rule`, by a `.gitignore` that
/// main tracks, which the repository the merge is made in reads from the owner's files.
async fn refuses_ignored_path(incoming: &str, ignored: &str, by_tracked_rule: bool) {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    commit(&place.dir, "greeting.txt", "The work changed the greeting.\n");
    std::fs::create_dir_all(place.dir.join(incoming).parent().unwrap()).unwrap();
    let work = commit(&place.dir, incoming, "From the work.\n");
    let dir = &repo.project.repo;
    let mut main = commit(dir, "main.txt", "Only on main.\n");
    let file = dir.join(ignored);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let original = "The owner's file.\n";
    if by_tracked_rule {
        main = commit(dir, ".gitignore", &format!("/{ignored}\n"));
        std::fs::write(&file, original).unwrap();
    } else {
        write_ignored(dir, ignored, original);
    }
    assert_eq!(run(dir, &["check-ignore", "--", ignored]), ignored);
    let index = run(dir, &["ls-files", "--stage"]);
    run(dir, &["update-ref", "ORIG_HEAD", &work]);

    let result = merge_unchecked(&repo, &place).await;

    assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), Some(original));
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    // A refusal leaves the recovery reference as it was: a merge sets it only as it lands.
    assert_eq!(run(dir, &["rev-parse", "ORIG_HEAD"]), work);
    assert!(!dir.join(".git/index.lock").exists());
    assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), work);
    assert_eq!(run(dir, &["ls-files", "--stage"]), index);
    assert_eq!(std::fs::read_to_string(dir.join("greeting.txt")).unwrap(), "Hello.\n");
    assert_eq!(
        std::fs::read_to_string(dir.join("main.txt")).unwrap(),
        "Only on main.\n"
    );
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert!(!git::merging(dir).await.unwrap());
    assert_eq!(worktrees(&repo), 2);
    assert!(!git::checking(&place).exists());
    let why = super::failed(result.expect_err("the merge would overwrite an ignored file"));
    assert!(why.contains("notes"), "{why}");
}

#[tokio::test]
async fn an_unchecked_merge_preserves_an_ignored_file_at_the_same_path() {
    refuses_ignored_path("notes", "notes", false).await;
}

#[tokio::test]
async fn an_unchecked_merge_preserves_an_ignored_file_in_the_way_of_a_directory() {
    refuses_ignored_path("notes/entry", "notes", false).await;
}

#[tokio::test]
async fn an_unchecked_merge_preserves_an_ignored_file_inside_a_directory_in_the_way() {
    refuses_ignored_path("notes", "notes/entry", false).await;
}

// The rule that ignores the file is a `.gitignore` main tracks, which the repository the merge is made in reads from the
// owner's files, and so sees the file as ignored, which Git overwrites unless it is told not to. Fails where the
// checkout is not told to keep ignored files.
#[tokio::test]
async fn an_unchecked_merge_preserves_a_file_a_tracked_gitignore_ignores_at_the_same_path() {
    refuses_ignored_path("notes", "notes", true).await;
}

#[tokio::test]
async fn an_unchecked_merge_preserves_a_file_a_tracked_gitignore_ignores_inside_a_directory_in_the_way() {
    refuses_ignored_path("notes", "notes/entry", true).await;
}

#[tokio::test]
async fn a_conflicting_unchecked_merge_preserves_an_ignored_file_and_cleans_up() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    commit(&place.dir, "greeting.txt", "From the work.\n");
    let work = commit(&place.dir, "notes", "From the work.\n");
    let dir = &repo.project.repo;
    let main = commit(dir, "greeting.txt", "From main.\n");
    write_ignored(dir, "notes", "The owner's file.\n");
    let index = run(dir, &["ls-files", "--stage"]);

    let why = super::failed(
        merge_unchecked(&repo, &place)
            .await
            .expect_err("the greeting conflicts"),
    );

    assert!(why.contains("CONFLICT") && why.contains("greeting.txt"), "{why}");
    // The files are named, with none of git's listing of their modes and object ids.
    assert!(!why.contains("100644"), "{why}");
    assert_eq!(
        std::fs::read_to_string(dir.join("notes")).ok().as_deref(),
        Some("The owner's file.\n")
    );
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), work);
    assert_eq!(run(dir, &["ls-files", "--stage"]), index);
    assert_eq!(
        std::fs::read_to_string(dir.join("greeting.txt")).unwrap(),
        "From main.\n"
    );
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert!(!git::merging(dir).await.unwrap());
    assert_eq!(worktrees(&repo), 2);
    assert!(!git::checking(&place).exists());
}

// The merge of a local project with no check puts the sides as the check's merge does: of a file merged by `union`, the
// work's line stands above main's, and main is still the commit's first parent. Fails where main is the first side of
// the merge.
#[tokio::test]
async fn an_unchecked_merge_puts_the_works_line_above_mains_in_a_union_merged_file() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let place = repo.place(WORK);
    commit(dir, ".gitattributes", "log.md merge=union\n");
    commit(dir, "log.md", "Old.\n");
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "log.md", "Work.\nOld.\n");
    let main = commit(dir, "log.md", "Main.\nOld.\n");

    let merged = merge_unchecked(&repo, &place).await.expect("the lines are no conflict");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(
        std::fs::read_to_string(dir.join("log.md")).unwrap(),
        "Work.\nMain.\nOld.\n"
    );
}

/// A work that added a file, and main that added another since: they merge with no conflict.
async fn clean_work() -> (Repo, Place, String, String) {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "addition.txt", "An addition.\n");
    let main = commit(&repo.project.repo, "main.txt", "Only on main.\n");
    (repo, place, main, work)
}

async fn conflicting_greeting() -> (Repo, Place, String, String) {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    commit(&place.dir, "greeting.txt", "From the work.\n");
    let work = commit(&place.dir, "addition.txt", "An addition.\n");
    let main = commit(&repo.project.repo, "greeting.txt", "From main.\n");
    (repo, place, main, work)
}

fn include_on_main(repo: &mut Repo, contents: &str) {
    let rules = repo.data.join("main.config");
    std::fs::write(&rules, contents).unwrap();
    repo.project.allowed.set(vec!["includeif.*".to_string()]);
    run(
        &repo.project.repo,
        &["config", "includeIf.onbranch:main.path", rules.to_str().unwrap()],
    );
}

/// What Git's own merge of main into the work gives, which is the side order the engine merges in. It is made in a copy
/// of the repository, which has its own objects, index and files, so that nothing it writes is in the repository the
/// engine's merge is made in.
struct Direct {
    _copy: tempfile::TempDir,
    dir: std::path::PathBuf,
    passed: bool,
    said: String,
    work: String,
}

fn direct_merge(repo: &Repo, work: &str) -> Direct {
    merge_in_a_copy(repo, work, false)
}

/// As [`direct_merge`], with main's tracked attribute files read and not the work's, for a work that changes them.
fn direct_merge_by_mains_attributes(repo: &Repo, work: &str) -> Direct {
    merge_in_a_copy(repo, work, true)
}

fn merge_in_a_copy(repo: &Repo, work: &str, by_mains_attributes: bool) -> Direct {
    let copy = tempfile::tempdir_in(&repo.data).expect("a directory for the copy");
    let dir = copy.path().join("repository");
    copy_tree(&repo.project.repo, &dir);
    let main = run(&dir, &["rev-parse", "HEAD"]);
    // The work's content, on a branch of main's name, so that the settings a repository gives by that name apply.
    run(&dir, &["checkout", "-q", "-B", "main", work]);
    let mut command = std::process::Command::new("git");
    command.arg("-C").arg(&dir);
    if by_mains_attributes {
        command.arg(format!("--attr-source={main}"));
    }
    let output = command
        .args(["merge", "--no-ff", "-m", "Reference merge", &main])
        .output()
        .expect("git runs");
    Direct {
        _copy: copy,
        dir,
        passed: output.status.success(),
        said: String::from_utf8_lossy(&output.stdout).into_owned(),
        work: work.to_string(),
    }
}

impl Direct {
    /// The tree of the merge, where Git made one.
    fn tree(&self) -> String {
        assert!(self.passed, "Git's own merge left conflicts: {}", self.said);
        run(&self.dir, &["rev-parse", "HEAD^{tree}"])
    }

    /// The index of the merge, where Git made one.
    fn stage(&self) -> String {
        assert!(self.passed, "Git's own merge left conflicts: {}", self.said);
        run(&self.dir, &["ls-files", "--stage"])
    }
}

/// What a merge refused for a conflict names, as Git's own merge names it: each `CONFLICT` line, which gives the kind of
/// conflict the stages of the entry show, and each path whose entries Git's merge left unmerged in its index. Git's
/// merge names the work's side `HEAD`, where the engine's names the work's commit.
fn assert_conflicts_as_direct(why: &str, direct: &Direct) {
    assert!(!direct.passed, "Git's own merge made no conflict: {}", direct.said);
    let conflicts = |text: &str| -> Vec<String> {
        let named = |line: &str| line.find("CONFLICT").map(|at| line[at..].to_string());
        text.lines().filter_map(named).collect()
    };
    let wanted = conflicts(&direct.said);
    assert!(!wanted.is_empty(), "{}", direct.said);
    assert_eq!(conflicts(&why.replace(&direct.work, "HEAD")), wanted, "{why}");
    let unmerged = run(&direct.dir, &["ls-files", "--unmerged"]);
    assert!(!unmerged.is_empty(), "Git's merge left no entry unmerged");
    for entry in unmerged.lines() {
        let path = entry.split_once('\t').expect("an entry has a path").1;
        assert!(
            why.contains(path),
            "{path} is unmerged in Git's merge and not in: {why}"
        );
    }
}

fn direct_merge_tree(repo: &Repo, work: &str) -> String {
    direct_merge(repo, work).tree()
}

/// The merge is main's commit with exactly main and the work as its parents, and the repository holds every object it
/// reaches: the merge was made away from it, and what it needs is only what was given to it.
fn assert_merge_parents(dir: &std::path::Path, merged: &str, main: &str, work: &str) {
    assert_eq!(
        run(dir, &["rev-list", "--parents", "-1", "main"]),
        format!("{merged} {main} {work}")
    );
    run(dir, &["fsck", "--connectivity-only", "--no-dangling"]);
}

#[tokio::test]
async fn an_unchecked_merge_is_by_the_installations_identity_in_the_projects_words() {
    let (repo, place, main, work) = clean_work().await;
    let dir = &repo.project.repo;
    let tree = direct_merge_tree(&repo, &work);
    write_ignored(dir, "notes", "Keep these.\n");
    run(dir, &["config", "user.name", "Someone Else"]);

    let merged = merge_unchecked(&repo, &place).await.expect("the work merges");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), tree);
    assert_eq!(
        run(dir, &["log", "-1", "--format=%B"]),
        "Greet the user\n\nItem: 36\nWork: W1"
    );
    let who = repo.project.identity.get().written();
    assert_eq!(
        run(dir, &["log", "-1", "--format=%an <%ae>|%cn <%ce>"]),
        format!("{who}|{who}")
    );
    assert_eq!(std::fs::read_to_string(dir.join("notes")).unwrap(), "Keep these.\n");
    assert_eq!(worktrees(&repo), 2);
}

#[tokio::test]
async fn an_unchecked_merge_uses_the_main_rename_setting_to_report_a_conflict() {
    let mut repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "greeting.txt", "From the work.\n");
    let dir = &repo.project.repo;
    run(dir, &["mv", "greeting.txt", "renamed.txt"]);
    run(dir, &["commit", "-qm", "Rename greeting"]);
    let main = run(dir, &["rev-parse", "HEAD"]);
    include_on_main(&mut repo, "[merge]\n\trenames = false\n");
    // The reference is git's own merge: an older git, such as 2.43, does not take `merge.renames` and merges by the
    // rename, and the engine does what git does.
    let direct = direct_merge(&repo, &work);
    let merged = merge_unchecked(&repo, &place).await;

    let dir = &repo.project.repo;
    if direct.passed {
        let merged = merged.expect("Git's own merge passed");
        assert_merge_parents(dir, &merged, &main, &work);
        assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), direct.tree());
    } else {
        let why = super::failed(merged.expect_err("the greeting conflicts"));
        assert!(why.contains("modify/delete") && why.contains("greeting.txt"), "{why}");
        assert_conflicts_as_direct(&why, &direct);
        assert_eq!(std::fs::read_to_string(dir.join("renamed.txt")).unwrap(), "Hello.\n");
    }
    assert_eq!(worktrees(&repo), 2);
}

#[tokio::test]
async fn an_unchecked_merge_uses_the_main_directory_rename_setting() {
    let mut repo = Repo::new("true");
    let dir = &repo.project.repo;
    std::fs::create_dir(dir.join("old")).unwrap();
    commit(dir, "old/base", "A directory to move.\n");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "old/addition", "From the work.\n");
    run(dir, &["mv", "old", "new"]);
    run(dir, &["commit", "-qm", "Move the directory"]);
    let main = run(dir, &["rev-parse", "HEAD"]);
    include_on_main(&mut repo, "[merge]\n\tdirectoryRenames = true\n");
    let tree = direct_merge_tree(&repo, &work);

    let merged = merge_unchecked(&repo, &place)
        .await
        .expect("the addition follows the directory");

    let dir = &repo.project.repo;
    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), tree);
    assert_eq!(
        std::fs::read_to_string(dir.join("new/addition")).unwrap(),
        "From the work.\n"
    );
}

#[tokio::test]
async fn an_unchecked_merge_uses_the_main_normalization_setting() {
    let mut repo = Repo::new("true");
    let dir = &repo.project.repo;
    commit(dir, "line-endings.txt", "First\r\nSecond\r\n");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "line-endings.txt", "First\r\nFrom the work\r\n");
    commit(dir, ".gitattributes", "line-endings.txt text eol=lf\n");
    let main = commit(dir, "line-endings.txt", "First\nSecond\n");
    include_on_main(&mut repo, "[merge]\n\trenormalize\n");
    let tree = direct_merge_tree(&repo, &work);

    let merged = merge_unchecked(&repo, &place)
        .await
        .expect("Git normalizes before merging");

    let dir = &repo.project.repo;
    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), tree);
    assert_eq!(
        std::fs::read_to_string(dir.join("line-endings.txt")).unwrap(),
        "First\nFrom the work\n"
    );
}

#[tokio::test]
async fn an_unchecked_merge_uses_the_main_default_merge_driver() {
    let (mut repo, place, main, work) = conflicting_greeting().await;
    include_on_main(&mut repo, "[merge]\n\tdefault = union\n");
    let tree = direct_merge_tree(&repo, &work);

    let merged = merge_unchecked(&repo, &place).await.expect("union keeps both changes");

    let dir = &repo.project.repo;
    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), tree);
    assert_eq!(
        std::fs::read_to_string(dir.join("greeting.txt")).unwrap(),
        "From the work.\nFrom main.\n"
    );
}

#[tokio::test]
async fn an_unchecked_merge_uses_the_main_default_driver_when_it_overrides_union() {
    let (mut repo, place, main, work) = conflicting_greeting().await;
    run(&repo.project.repo, &["config", "merge.default", "union"]);
    include_on_main(&mut repo, "[merge]\n\tdefault = text\n");
    let direct = direct_merge(&repo, &work);

    let why = super::failed(
        merge_unchecked(&repo, &place)
            .await
            .expect_err("text leaves a conflict"),
    );

    assert!(why.contains("CONFLICT") && why.contains("greeting.txt"), "{why}");
    assert_conflicts_as_direct(&why, &direct);
    assert_eq!(run(&repo.project.repo, &["rev-parse", "HEAD"]), main);
    assert_eq!(worktrees(&repo), 2);
}

#[tokio::test]
async fn an_unchecked_merge_reads_a_relative_attributes_file_from_main() {
    let (mut repo, place, main, work) = conflicting_greeting().await;
    include_on_main(&mut repo, "[core]\n\tattributesFile = local rules\n");
    let dir = &repo.project.repo;
    write_ignored(dir, "local rules", "greeting.txt merge=union\n");
    let tree = direct_merge_tree(&repo, &work);

    let merged = merge_unchecked(&repo, &place)
        .await
        .expect("the relative file selects union");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), tree);
    assert_eq!(
        std::fs::read_to_string(dir.join("greeting.txt")).unwrap(),
        "From the work.\nFrom main.\n"
    );
}

/// The variable that has the test binary, run again, play a merge with a home of its own.
const A_HOME: &str = "WF_AGENTS_TEST_A_HOME";

// A `core.attributesFile` that begins with `~/` names a file of the home git is given, and the merge reads it as Git's own
// merge does: both are given a home of a directory made for the test, which the test binary, run again, has as its own.
// Fails where `~/` is taken for a name in the checkout, which reads no file and leaves the conflict a union resolves.
#[tokio::test]
async fn an_unchecked_merge_reads_a_home_relative_attributes_file_as_a_direct_merge_does() {
    let home = tempfile::tempdir().unwrap();
    let test = "git::tests::local_host::the_merge_made_with_a_home_of_its_own";
    let ran = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args(["--exact", test, "--ignored", "--test-threads=1", "--nocapture"])
        .env(A_HOME, home.path())
        .env("HOME", home.path())
        .output()
        .expect("the test binary runs again");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(ran.status.success(), "{said}");
    assert!(home.path().join("played").is_file(), "the merge was not played: {said}");
}

// The merge of the test above, played in a process whose home is the directory the variable names.
#[tokio::test]
#[ignore = "run only by the test that runs it with a home of its own"]
async fn the_merge_made_with_a_home_of_its_own() {
    let Some(home) = std::env::var_os(A_HOME) else {
        return;
    };
    let home = std::path::PathBuf::from(home);
    assert_eq!(std::env::var_os("HOME").as_deref(), Some(home.as_os_str()));
    let (mut repo, place, main, work) = conflicting_greeting().await;
    std::fs::write(home.join("rules"), "greeting.txt merge=union\n").unwrap();
    include_on_main(&mut repo, "[core]\n\tattributesFile = ~/rules\n");
    let direct = direct_merge(&repo, &work);
    assert!(direct.passed, "Git's merge reads the file of the home: {}", direct.said);

    let merged = merge_unchecked(&repo, &place)
        .await
        .expect("the file of the home selects union");

    let dir = &repo.project.repo;
    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), direct.tree());
    assert_eq!(
        std::fs::read_to_string(dir.join("greeting.txt")).unwrap(),
        "From the work.\nFrom main.\n"
    );
    std::fs::write(home.join("played"), "").unwrap();
}

#[tokio::test]
async fn an_unchecked_merge_uses_ignored_root_and_nested_attributes_without_committing_them() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    // A directory outside ASCII with a space exercises the byte-delimited attribute paths.
    let nested = "sub 目录";
    let file = format!("{nested}/message.txt");
    std::fs::create_dir(dir.join(nested)).unwrap();
    commit(dir, &file, "Base.\n");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    commit(&place.dir, "greeting.txt", "From the work.\n");
    let work = commit(&place.dir, &file, "From the work.\n");
    commit(dir, "greeting.txt", "From main.\n");
    let main = commit(dir, &file, "From main.\n");
    let nested_rule = format!("{nested}/.gitattributes");
    let rules = [
        (".gitattributes", "greeting.txt merge=union\n"),
        (&nested_rule, "message.txt merge=union\n"),
    ];
    for (path, rule) in rules {
        write_ignored(dir, path, rule);
    }
    let tree = direct_merge_tree(&repo, &work);

    let merged = merge_unchecked(&repo, &place)
        .await
        .expect("the attributes resolve both conflicts");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), tree);
    for path in ["greeting.txt", &file] {
        assert_eq!(
            std::fs::read_to_string(dir.join(path)).unwrap(),
            "From the work.\nFrom main.\n"
        );
    }
    for (path, rule) in rules {
        assert_eq!(std::fs::read_to_string(dir.join(path)).unwrap(), rule);
        assert_eq!(run(dir, &["ls-tree", "HEAD", "--", path]), "");
        // The rule is in no object of the project's repository, as only what the merge made is given to it.
        let blob = run(dir, &["hash-object", path]);
        assert!(
            !tried(dir, &["cat-file", "-e", &blob]).0,
            "{path} is in the repository's objects"
        );
    }
}

#[tokio::test]
async fn an_unchecked_merge_does_not_follow_a_local_attributes_link() {
    let (repo, place, main, work) = conflicting_greeting().await;
    let dir = &repo.project.repo;
    write_ignored(dir, ".gitattributes", "");
    std::fs::remove_file(dir.join(".gitattributes")).unwrap();
    let elsewhere = repo.data.join("attributes");
    std::fs::write(&elsewhere, "* merge=union\n").unwrap();
    std::os::unix::fs::symlink(&elsewhere, dir.join(".gitattributes")).unwrap();
    let direct = direct_merge(&repo, &work);

    let why = super::failed(
        merge_unchecked(&repo, &place)
            .await
            .expect_err("the link supplies no rules"),
    );

    assert!(why.contains("CONFLICT") && why.contains("greeting.txt"), "{why}");
    assert_conflicts_as_direct(&why, &direct);
    assert_eq!(std::fs::read_link(dir.join(".gitattributes")).unwrap(), elsewhere);
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), main);
    assert_eq!(worktrees(&repo), 2);
}

#[tokio::test]
async fn an_unchecked_merge_refuses_an_ignored_attributes_collision() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    commit(&place.dir, ".gitattributes", "addition.txt text\n");
    let main = run(dir, &["rev-parse", "HEAD"]);
    write_ignored(dir, ".gitattributes", "greeting.txt merge=union\n");
    let stale = git::checking(&place);
    run(dir, &["worktree", "add", "--detach", stale.to_str().unwrap(), &main]);
    std::fs::write(stale.join("old run"), "").unwrap();

    let why = super::failed(
        merge_unchecked(&repo, &place)
            .await
            .expect_err("the attributes are in the way"),
    );

    assert!(why.contains(".gitattributes"), "{why}");
    assert_eq!(
        std::fs::read_to_string(dir.join(".gitattributes")).unwrap(),
        "greeting.txt merge=union\n"
    );
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), main);
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!stale.exists());
    assert_eq!(worktrees(&repo), 2);
}

// Once the owner has moved an ignored attributes file out of the way, the merge of a work that adds one lands as Git's
// own merge makes it, and the owner's file is where it was moved to.
#[tokio::test]
async fn an_unchecked_merge_lands_once_an_ignored_attributes_file_is_moved_away() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, ".gitattributes", "addition.txt text\n");
    let main = run(dir, &["rev-parse", "HEAD"]);
    write_ignored(dir, ".gitattributes", "greeting.txt merge=union\n");
    let saved = repo.data.join("saved attributes");
    std::fs::rename(dir.join(".gitattributes"), &saved).unwrap();
    let direct = direct_merge_by_mains_attributes(&repo, &work);

    let merged = merge_unchecked(&repo, &place).await.expect("the path is clear");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), direct.tree());
    assert_eq!(run(dir, &["ls-files", "--stage"]), direct.stage());
    assert_eq!(
        std::fs::read_to_string(dir.join(".gitattributes")).unwrap(),
        "addition.txt text\n"
    );
    assert_eq!(std::fs::read_to_string(saved).unwrap(), "greeting.txt merge=union\n");
}

#[tokio::test]
async fn an_unchecked_merge_refuses_a_locked_spare_checkout() {
    let (repo, place, main, _) = clean_work().await;
    let dir = &repo.project.repo;
    let spare = git::checking(&place);
    let spare_path = spare.to_str().unwrap();
    run(dir, &["worktree", "add", "--detach", "--lock", spare_path, &main]);

    let why = super::failed(
        merge_unchecked(&repo, &place)
            .await
            .expect_err("Git cannot take away the locked checkout"),
    );

    assert!(why.contains("locked"), "{why}");
    assert!(spare.exists());
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), main);
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
}

// A merge sets the recovery reference to the head it was made on, as `git merge` does when it lands, and the engine's
// update does it in the same change of the branch. Fails where it is left as it was, or set to another commit.
#[tokio::test]
async fn an_unchecked_merge_sets_orig_head_to_the_old_main_as_a_merge_does() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "addition.txt", "From the work.\n");
    let dir = &repo.project.repo;
    let main = commit(dir, "main.txt", "Only on main.\n");
    run(dir, &["update-ref", "ORIG_HEAD", &work]);

    let merged = merge_unchecked(&repo, &place).await.expect("the work merges");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "ORIG_HEAD"]), main);
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(dir.join("addition.txt")).unwrap(),
        "From the work.\n"
    );
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!git::checking(&place).exists());
}

// A cherry-pick under way refuses the merge even where tracked status is clean, which Git's own merge refuses too; its
// state, the index, the files, both tips and the recovery reference stay as they were, and nothing is left held.
#[tokio::test]
async fn an_unchecked_merge_refuses_while_a_cherry_pick_is_under_way_with_a_clean_index() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "addition.txt", "From the work.\n");
    let dir = &repo.project.repo;
    let main = commit(dir, "main.txt", "Only on main.\n");
    std::fs::write(dir.join(".git/CHERRY_PICK_HEAD"), format!("{work}\n")).unwrap();
    run(dir, &["update-ref", "ORIG_HEAD", &work]);
    assert_eq!(run(dir, &["status", "--porcelain", "--untracked-files=no"]), "");
    let index = run(dir, &["ls-files", "--stage"]);

    let why = super::failed(
        merge_unchecked(&repo, &place)
            .await
            .expect_err("a cherry-pick is under way"),
    );

    assert!(why.contains("CHERRY_PICK_HEAD"), "{why}");
    assert!(dir.join(".git/CHERRY_PICK_HEAD").exists());
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    assert_eq!(run(dir, &["rev-parse", "ORIG_HEAD"]), work);
    assert_eq!(run(dir, &["ls-files", "--stage"]), index);
    assert!(!dir.join("addition.txt").exists());
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!git::checking(&place).exists());
}

// A setting that only a linked checkout of the repository reads is not read by the merge, which Git's own merge in the
// owner's checkout does not read either: main has no default driver, so the two edits of the greeting conflict. Fails
// where the merge is made in a worktree of the project's repository, which reads the project's configuration under its
// own name.
#[tokio::test]
async fn an_unchecked_merge_does_not_read_a_setting_only_a_linked_checkout_reads() {
    let (repo, place, _, _) = conflicting_greeting().await;
    let dir = &repo.project.repo;
    let rules = repo.data.join("linked.config");
    std::fs::write(&rules, "[merge]\n\tdefault = union\n").unwrap();
    run(
        dir,
        &[
            "config",
            "includeIf.gitdir:**/worktrees/**.path",
            rules.to_str().unwrap(),
        ],
    );
    assert_eq!(run(&place.dir, &["config", "--get", "merge.default"]), "union");
    assert!(!tried(dir, &["config", "--get", "merge.default"]).0);
    repo.project.allowed.set(vec!["includeif.*".to_string()]);

    let why = super::failed(
        merge_unchecked(&repo, &place)
            .await
            .expect_err("main reads no default driver"),
    );

    assert!(why.contains("CONFLICT") && why.contains("greeting.txt"), "{why}");
    assert_eq!(worktrees(&repo), 2);
}

// A rule file whose name differs in case is read as Git reads it on the volume the checkout is on: on one that tells
// cases apart it is no rule, on one that does not it is. The merge gives what Git's own merge gives, a union or a
// conflict, whichever this volume gives.
#[tokio::test]
async fn an_unchecked_merge_reads_an_attributes_file_in_another_case_as_a_direct_merge_does() {
    let (repo, place, main, work) = conflicting_greeting().await;
    let dir = &repo.project.repo;
    write_ignored(dir, ".GITATTRIBUTES", "greeting.txt merge=union\n");
    let direct = direct_merge(&repo, &work);

    let merged = merge_unchecked(&repo, &place).await;

    match (direct.passed, merged) {
        (true, Ok(merged)) => {
            assert_merge_parents(dir, &merged, &main, &work);
            assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), direct.tree());
        }
        (false, Err(why)) => assert_conflicts_as_direct(&super::failed(why), &direct),
        (passed, merged) => panic!("Git's merge passed: {passed}, and the engine's gave {merged:?}"),
    }
}

/// What a merge into a sparse checkout leaves: the index with its flags, the tree, the files and the tracked status.
fn sparse_state(dir: &std::path::Path) -> (String, String, Vec<String>, String) {
    (
        run(dir, &["ls-files", "-t", "--stage"]),
        run(dir, &["rev-parse", "HEAD^{tree}"]),
        files_on_disk(dir),
        run(dir, &["status", "--porcelain"]),
    )
}

/// Copies a directory and what is in it, links included, to a new place.
pub(super) fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            copy_tree(&entry.path(), &target);
        } else if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(entry.path()).unwrap(), target).unwrap();
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A sparse checkout in this mode merged by the engine, and a copy of it merged by Git's own merge.
async fn a_sparse_checkout_merges_as_a_direct_merge_does(mode: &str) {
    let (repo, place) = sparse_repo(mode).await;
    let dir = &repo.project.repo;
    let direct = repo.data.join("direct");
    copy_tree(dir, &direct);
    run(&direct, &["merge", "--no-ff", "-m", "Reference merge", &place.branch]);

    merge_unchecked(&repo, &place).await.expect("the work merges");

    assert!(!dir.join("hide/new.txt").exists(), "{mode}");
    assert_eq!(
        std::fs::read_to_string(dir.join("show/new.txt")).unwrap(),
        "From the work.\n"
    );
    assert_eq!(sparse_state(dir), sparse_state(&direct), "{mode}");
}

// A sparse checkout keeps its selection through the merge: the file the work adds outside it is in the index, flagged
// as skipped, and not on disk, and the files, the index entries and the tree are those of Git's own merge, in cone mode
// with a full index, with a sparse index, and in non-cone mode. Each fails where the selection is not applied to the
// files written, which puts `hide/new.txt` on disk.
#[tokio::test]
async fn an_unchecked_merge_in_a_cone_sparse_checkout_gives_what_a_direct_merge_gives() {
    a_sparse_checkout_merges_as_a_direct_merge_does("cone").await;
}

#[tokio::test]
async fn an_unchecked_merge_in_a_sparse_checkout_with_a_sparse_index_gives_what_a_direct_merge_gives() {
    a_sparse_checkout_merges_as_a_direct_merge_does("sparse-index").await;
}

#[tokio::test]
async fn an_unchecked_merge_in_a_non_cone_sparse_checkout_gives_what_a_direct_merge_gives() {
    a_sparse_checkout_merges_as_a_direct_merge_does("non-cone").await;
}

/// Every shared index the repository's git directory holds, by name.
fn shared_indexes(dir: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir.join(".git"))
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("sharedindex."))
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                std::fs::read(entry.path()).unwrap(),
            )
        })
        .collect()
}

/// A repository whose index is split, of forty files, whose work changes fifteen of them and adds twenty-five, and whose
/// main adds one, so that the two merge without a conflict. Where `configured`, git splits the index of its own accord
/// and writes a new shared base at each change; where not, it is split once by hand and keeps its base.
async fn split_repo(configured: bool) -> (Repo, git::Place, String, String) {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    for number in 0..40 {
        std::fs::write(dir.join(format!("f{number}.txt")), "One.\n").unwrap();
    }
    run(dir, &["add", "-A"]);
    run(dir, &["commit", "-q", "-m", "Forty files"]);
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    for number in 0..15 {
        std::fs::write(place.dir.join(format!("f{number}.txt")), "Two.\n").unwrap();
    }
    for number in 0..25 {
        std::fs::write(place.dir.join(format!("g{number}.txt")), "New.\n").unwrap();
    }
    run(&place.dir, &["add", "-A"]);
    run(&place.dir, &["commit", "-q", "-m", "Forty changes"]);
    let work = run(&place.dir, &["rev-parse", "HEAD"]);
    let main = commit(dir, "main.txt", "Only on main.\n");
    if configured {
        run(dir, &["config", "core.splitIndex", "true"]);
        run(dir, &["config", "splitIndex.maxPercentChange", "0"]);
    }
    run(dir, &["update-index", "--split-index"]);
    run(dir, &["status", "--porcelain"]);
    assert!(
        !run(dir, &["rev-parse", "--shared-index-path"]).is_empty(),
        "the index is split"
    );
    (repo, place, main, work)
}

/// A merge into a repository whose index is split, in which the update's write is shown to leave an index the owner's
/// repository reads, split still, with every older shared base kept and the tracked status clean. What the update left
/// is read first, with commands that write no index: `git write-tree` and `git status` do write it, and where the
/// repository's setting asks for a split index they split it again, which would hide a write that did not.
async fn a_split_index_is_kept_readable_by_the_merge(configured: bool) {
    let (repo, place, main, work) = split_repo(configured).await;
    let dir = &repo.project.repo;
    let before = shared_indexes(dir);

    let merged = merge_unchecked(&repo, &place).await.expect("the work merges");

    // Without the engine's second write, a git that was given no setting for it leaves an index with no base: it names a
    // shared index of the id of all zeros, which no file is, so that the name alone does not show the index split.
    let shared = run(dir, &["rev-parse", "--shared-index-path"]);
    assert!(
        !shared.is_empty() && dir.join(&shared).is_file(),
        "the index is split on a shared index the repository holds: {shared:?}"
    );
    run(dir, &["ls-files", "--stage"]);
    let after = shared_indexes(dir);
    assert!(
        before.iter().all(|(name, bytes)| after.get(name) == Some(bytes)),
        "the older shared indexes stay"
    );
    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["write-tree"]), run(dir, &["rev-parse", "HEAD^{tree}"]));
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert_eq!(std::fs::read_to_string(dir.join("g24.txt")).unwrap(), "New.\n");
    assert_eq!(std::fs::read_to_string(dir.join("f14.txt")).unwrap(), "Two.\n");
}

// A split index stays one the owner's repository can read once the merge is in, where git splits it of its own accord
// and writes a new shared base at each change: the engine's write makes the shared base in the owner's repository and
// keeps the older ones. Fails where the index is written with the base in the private repository, which is gone by
// then: `git ls-files` ends with 128 for a shared index it does not find; or where the update leaves it not split.
#[tokio::test]
async fn an_unchecked_merge_keeps_a_split_index_git_splits_by_itself_readable_by_the_owners_repository() {
    a_split_index_is_kept_readable_by_the_merge(true).await;
}

// The same where the index was split once by hand and no setting asks for it: the update's write is made without a
// split index, and the engine splits it again because the owner's index was split, not because a setting says so.
// Fails where the index is split again only where the repository's setting asks for it.
#[tokio::test]
async fn an_unchecked_merge_keeps_a_split_index_made_by_hand_readable_by_the_owners_repository() {
    a_split_index_is_kept_readable_by_the_merge(false).await;
}

// An ignored file in the way of a file of a split index's merge leaves the index and its shared base as they were:
// the same bytes, and a repository that reads them. Fails where the refusal leaves a new index or a base behind.
#[tokio::test]
async fn an_unchecked_merge_refused_by_an_obstruction_leaves_a_split_index_as_it_was() {
    let (repo, place, main, _) = split_repo(false).await;
    let dir = &repo.project.repo;
    write_ignored(dir, "g3.txt", "Mine.\n");
    let index = std::fs::read(dir.join(".git/index")).unwrap();
    let shared = shared_indexes(dir);

    let why = super::failed(merge_unchecked(&repo, &place).await.expect_err("g3.txt is in the way"));

    assert!(why.contains("g3.txt"), "{why}");
    assert_eq!(std::fs::read(dir.join(".git/index")).unwrap(), index);
    assert_eq!(shared_indexes(dir), shared);
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), main);
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert_eq!(std::fs::read_to_string(dir.join("g3.txt")).unwrap(), "Mine.\n");
    assert!(!dir.join("g4.txt").exists());
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!git::checking(&place).exists());
}

/// A work and main, each a commit on from where they met, the work's commit adding `notes`; the work's and main's
/// commits.
async fn diverged(repo: &Repo, place: &Place) -> (String, String) {
    git::start(&repo.project, place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "notes", "From the work.\n");
    let main = commit(&repo.project.repo, "main.txt", "Only on main.\n");
    run(&repo.project.repo, &["update-ref", "ORIG_HEAD", &work]);
    (work, main)
}

/// A merge an ignored file refuses, in a repository made another way, with the file and main as they were.
async fn refuses_in(repo: Repo) {
    let place = repo.place(WORK);
    let (work, main) = diverged(&repo, &place).await;
    let dir = &repo.project.repo;
    write_ignored(dir, "notes", "The owner's file.\n");

    let why = super::failed(merge_unchecked(&repo, &place).await.expect_err("notes is in the way"));

    assert!(why.contains("notes"), "{why}");
    assert_eq!(
        std::fs::read_to_string(dir.join("notes")).unwrap(),
        "The owner's file.\n"
    );
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    assert_eq!(run(dir, &["rev-parse", "ORIG_HEAD"]), work);
    assert!(!dir.join(".git/index.lock").exists());
    assert!(!git::checking(&place).exists());
}

/// A merge that lands, in a repository made another way.
async fn lands_in(repo: Repo) {
    let place = repo.place(WORK);
    let (work, main) = diverged(&repo, &place).await;
    let dir = &repo.project.repo;

    let merged = merge_unchecked(&repo, &place).await.expect("nothing is in the way");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "ORIG_HEAD"]), main);
    assert_eq!(std::fs::read_to_string(dir.join("notes")).unwrap(), "From the work.\n");
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert!(!git::checking(&place).exists());
}

// The merge in a repository of SHA-256 objects: the zero id of the held change, the private repository's object format
// and its transfer of objects all follow the repository's. A git that cannot make one fails these tests.
#[tokio::test]
async fn an_unchecked_merge_lands_in_a_sha256_repository() {
    lands_in(Repo::initialized("true", "sha256", &["--object-format=sha256"])).await;
}

#[tokio::test]
async fn an_unchecked_merge_refuses_an_ignored_file_in_a_sha256_repository() {
    refuses_in(Repo::initialized("true", "sha256", &["--object-format=sha256"])).await;
}

// The same in a repository whose references are in reftable, which has no files for them to lock. A git that cannot make
// one fails these tests.
#[tokio::test]
async fn an_unchecked_merge_lands_in_a_reftable_repository() {
    lands_in(Repo::initialized("true", "reftable", &["--ref-format=reftable"])).await;
}

#[tokio::test]
async fn an_unchecked_merge_refuses_an_ignored_file_in_a_reftable_repository() {
    refuses_in(Repo::initialized("true", "reftable", &["--ref-format=reftable"])).await;
}

/// What the host says of call `id` that names this, with this lock of the repository.
async fn said_under(host: &Local, repo: &Repo, id: u64, named: &Named, repository: &Mutex<()>) -> String {
    let place = repo.place(WORK);
    (host.run_tests(
        &branch(&place),
        named,
        Asking::Call(HaltId(id)),
        repository,
        &mut Stop::never(),
    ))
    .await
    .expect("it runs")
    .expect("nothing stopped it")
}

async fn said(host: &Local, repo: &Repo, id: u64, named: &Named) -> String {
    said_under(host, repo, id, named, &Mutex::new(())).await
}

/// How many worktrees the repository names, its own among them, as `git worktree list` gives them.
fn worktrees(repo: &Repo) -> usize {
    run(&repo.project.repo, &["worktree", "list", "--porcelain"])
        .lines()
        .filter(|l| l.starts_with("worktree "))
        .count()
}

/// Naming a commit that is not the branch's last.
fn on(commit: &str) -> Named {
    Named {
        commit: Some(commit.to_string()),
        ..Named::default()
    }
}

// The command's own failure is the call's result, and the checkout it ran on is taken away all the same: a checkout
// left by a call whose command failed would stay in the repository as a worktree no one names. Reference:
// `git worktree list` (the repository names no worktree but its own and the work's) and the directory's absence.
// A call that names no commit first looks at what the worktree holds uncommitted, which runs the clean filter the
// configuration names on a tracked file whose time changed; here a merge is under way in the worktree, where the look
// at whether the branch merges stands aside. The configuration is refused before the look, and the filter does not run.
#[tokio::test]
async fn a_filter_refuses_the_call_before_the_worktree_is_looked_at() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    commit(&place.dir, "farewell.txt", "Bye.\n");
    commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    run(&place.dir, &["merge", "-q", "--no-commit", "--no-ff", "main"]);
    let (program, marked) = (repo.data.join("clean"), repo.data.join("clean-ran"));
    crate::git::tests::marking(&program, &marked);
    crate::git::tests::filtering(&repo.project.repo, &program, &place.dir.join("greeting.txt"));
    let host = repo.local();
    let (on, named, lock, mut stop) = (branch(&place), Named::default(), Mutex::new(()), Stop::never());
    let ran = host.run_tests(&on, &named, Asking::Call(HaltId(1)), &lock, &mut stop);
    let refused = ran.await.expect_err("the call is refused");
    assert!(refused.why.contains("filter.x.clean"), "{refused}");
    assert!(!marked.exists(), "the clean filter was run");
}

#[tokio::test]
async fn a_command_that_fails_is_said_and_its_checkout_is_taken_away() {
    let repo = Repo::new("echo said-by-the-command; exit 3");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    commit(&started.place.dir, "first.txt", "One.\n");
    let said = said(&repo.local(), &repo, 1, &Named::default()).await;
    assert!(said.contains("said-by-the-command"), "{said}");
    assert!(
        said.contains("failed") && !said.contains("passed"),
        "the result says the command failed: {said}"
    );
    assert!(!git::checking_of(&started.place, "call-1").exists());
    assert_eq!(worktrees(&repo), 2, "the repository's and the work's");
}

// A commit git does not know, and a name git would read as an option, refuse the call before anything is made: the
// command is not run, no checkout is left, and the refusal says nothing of a push, which this host has none of.
// Reference: `git rev-parse --verify` fails for a name that is no commit.
#[tokio::test]
async fn a_name_that_is_no_commit_refuses_the_call_and_runs_nothing_and_leaves_nothing() {
    let marks = tempfile::tempdir().unwrap();
    let ran = marks.path().join("ran");
    let repo = Repo::new(&format!("touch {}", ran.display()));
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    commit(&started.place.dir, "first.txt", "One.\n");
    for (call, name) in [(1, "no-such-commit"), (2, "--help"), (3, "greeting.txt")] {
        let said = said(&repo.local(), &repo, call, &on(name)).await;
        assert!(
            said.starts_with("Nothing was run: git finds no commit"),
            "{name}: {said}"
        );
        assert!(!said.contains("pushed"), "{name}: {said}");
        assert!(!ran.exists(), "{name}: the command ran");
        assert!(!git::checking_of(&started.place, &format!("call-{call}")).exists());
    }
    assert_eq!(worktrees(&repo), 2);
}

// A merge begun and not committed in the worktree refuses the call where no commit is named, as it does on GitHub: the
// worktree's last commit is not what the agent has in front of it. Where a commit is named, the worktree is of no
// concern. Reference: `git merge` leaves `MERGE_HEAD` in a conflict, which is what `git status` reports.
#[tokio::test]
async fn a_merge_not_committed_refuses_the_call_unless_a_commit_is_named() {
    let marks = tempfile::tempdir().unwrap();
    let ran = marks.path().join("ran");
    let repo = Repo::new(&format!("touch {}", ran.display()));
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let dir = &started.place.dir;
    let first = commit(dir, "clash.txt", "Work.\n");
    commit(&repo.project.repo, "clash.txt", "Main.\n");
    let merged = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["merge", "--no-edit", "main"])
        .output()
        .expect("git runs");
    assert!(!merged.status.success(), "the merge conflicts");
    let host = repo.local();
    let said_first = said(&host, &repo, 1, &Named::default()).await;
    assert!(said_first.starts_with("A merge is under way"), "{said_first}");
    assert!(said_first.contains("clash.txt"), "{said_first}");
    assert!(!ran.exists(), "the command ran under a merge");
    let named = said(&host, &repo, 2, &on(&first)).await;
    assert!(named.contains("passed"), "a named commit runs: {named}");
    assert!(ran.exists());
}

// A name outside ASCII is said as it is written in what the call tells the agent of its worktree: the file not tracked,
// and a change not committed. Reference: git's `core.quotepath`, which quotes such a name as an escape of its bytes
// unless it is turned off, and the file's own name.
#[tokio::test]
async fn names_outside_ascii_are_said_as_written_in_what_a_call_tells_of_the_worktree() {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let dir = &started.place.dir;
    commit(dir, "问好.txt", "Hello.\n");
    std::fs::write(dir.join("笔记.txt"), "Notes.\n").unwrap();
    let host = repo.local();
    let untracked = said(&host, &repo, 1, &Named::default()).await;
    assert!(
        untracked.contains("笔记.txt") && !untracked.contains("\\3"),
        "{untracked}"
    );
    std::fs::write(dir.join("问好.txt"), "Hello, there.\n").unwrap();
    let changed = said(&host, &repo, 2, &Named::default()).await;
    assert!(changed.contains("问好.txt") && !changed.contains("\\3"), "{changed}");
}

// A call withdrawn while its command runs stops the command and takes its checkout away, and gives no result.
// Reference: the checkout's directory and `git worktree list`.
#[tokio::test]
async fn a_call_withdrawn_while_its_command_runs_takes_its_checkout_away() {
    let marks = tempfile::tempdir().unwrap();
    let began = marks.path().join("began");
    let repo = Repo::new(&format!("touch {}; sleep 30", began.display()));
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    commit(&started.place.dir, "first.txt", "One.\n");
    let host = repo.local();
    let place = repo.place(WORK);
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let lock = Mutex::new(());
    let at = std::time::Instant::now();
    let (on_branch, named) = (branch(&place), Named::default());
    let running = host.run_tests(&on_branch, &named, Asking::Call(HaltId(1)), &lock, &mut stop);
    let withdrawing = async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while !began.exists() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the command began");
        assert!(held.stop(1, ()).is_none(), "what runs it is told to stop");
    };
    let (result, ()) = tokio::join!(running, withdrawing);
    assert!(result.expect("it ends").is_none(), "a withdrawn call has no result");
    assert!(at.elapsed() < Duration::from_secs(25), "the command was stopped");
    assert!(!git::checking_of(&started.place, "call-1").exists());
    assert_eq!(worktrees(&repo), 2);
    assert!(lock.try_lock().is_ok(), "the lock was let go");
}

// A checkout a stopped engine left at a call's place, with a file of its own in it, is taken away before the call asked
// again makes its own, and what was left is not seen by the command. Reference: `git worktree add` refuses a directory
// that exists, so a call that did not take it away first would fail.
#[tokio::test]
async fn a_call_asked_again_does_not_see_what_the_stopped_one_left_in_its_checkout() {
    let repo = Repo::new("ls");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let first = commit(&started.place.dir, "first.txt", "One.\n");
    let left = git::checking_of(&started.place, "call-1");
    run(
        &repo.project.repo,
        &["worktree", "add", "--detach", &left.display().to_string(), &first],
    );
    std::fs::write(left.join("stray.txt"), "left by a stopped engine\n").unwrap();
    let said = said(&repo.local(), &repo, 1, &Named::default()).await;
    assert!(said.contains("passed") && said.contains("first.txt"), "{said}");
    assert!(!said.contains("stray.txt"), "{said}");
    assert!(!left.exists());
    assert_eq!(worktrees(&repo), 2);
}

// A name that is an annotated tag is the commit it points to, as git names it: the command runs on that commit and not
// on the branch's last, and the commit the call says it ran is the commit, not the tag's own object, which `git worktree
// add` would peel by itself and so shows nothing. Reference: `git rev-parse <tag>^{commit}`, and `git rev-parse <tag>`
// for the object the tag is.
#[tokio::test]
async fn an_annotated_tag_named_runs_the_commit_it_points_to() {
    let repo = Repo::new("ls");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let dir = &started.place.dir;
    let first = commit(dir, "first.txt", "One.\n");
    run(dir, &["tag", "-a", "v1", "-m", "The first.", &first]);
    commit(dir, "second.txt", "Two.\n");
    assert_ne!(run(dir, &["rev-parse", "v1"]), first, "the tag is an object of its own");
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = repo.place(WORK);
    let (on_branch, named) = (branch(&place), on("v1"));
    let said = (repo
        .local()
        .run_tests(&on_branch, &named, Asking::Call(HaltId(1)), &Mutex::new(()), &mut stop))
    .await
    .expect("it runs")
    .expect("nothing stopped it");
    assert!(said.contains("first.txt") && !said.contains("second.txt"), "{said}");
    let mut ran = Vec::new();
    while let Ok(message) = came.try_recv() {
        if let service::Message::Happened {
            event: engine::Event::Timed { reading },
            ..
        } = message
        {
            ran.push(reading.commit);
        }
    }
    assert_eq!(ran, [first], "the commit said to have run is the one the tag points to");
}

// The work's end takes away the checkouts of calls the engine left, and only those: a directory beside the worktree
// that carries the same prefix but is no worktree of the repository, and a link, are not the engine's, and stay as they
// are, as every other act leaves what it did not make.
#[tokio::test]
async fn the_works_end_leaves_what_is_beside_the_worktree_and_is_no_checkout_of_a_call() {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let made = git::checking_of(&started.place, "call-9");
    run(
        &repo.project.repo,
        &["worktree", "add", "--detach", &made.display().to_string(), "main"],
    );
    let prefix = git::checking_of(&started.place, "");
    let plain = prefix.with_file_name(format!("{}notes", prefix.file_name().unwrap().to_string_lossy()));
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join("mine.txt"), "Not the engine's.\n").unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("other.txt"), "Another's.\n").unwrap();
    let link = prefix.with_file_name(format!("{}link", prefix.file_name().unwrap().to_string_lossy()));
    std::os::unix::fs::symlink(elsewhere.path(), &link).unwrap();
    git::remove(&repo.project, &started.place).await.unwrap();
    assert!(!made.exists() && !started.place.dir.exists());
    assert!(
        plain.join("mine.txt").is_file(),
        "a directory that is no worktree is left"
    );
    assert!(
        elsewhere.path().join("other.txt").is_file(),
        "what a link leads to is left"
    );
    assert!(link.exists(), "the link is left");
}

// A work that moves the commit a submodule is at lands as Git's own merge lands it: the index holds the new commit, and
// the submodule's own files stay at the commit they were at, which a status then reports as new commits, as it does
// after Git's merge. Fails where the check of the files written counts that report as a difference from the merge.
#[tokio::test]
async fn an_unchecked_merge_that_moves_a_submodule_commit_lands_as_a_direct_merge_does() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let origin = repo.data.join("submodule-origin");
    std::fs::create_dir(&origin).unwrap();
    run(&origin, &["init", "-q", "-b", "main"]);
    run(&origin, &["config", "user.name", "Tester"]);
    run(&origin, &["config", "user.email", "tester@example.com"]);
    let first = commit(&origin, "inside.txt", "One.\n");
    let origin_path = origin.to_str().unwrap().to_string();
    run(
        dir,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            &origin_path,
            "sub",
        ],
    );
    run(dir, &["commit", "-q", "-m", "Add the submodule"]);
    let second = commit(&origin, "inside.txt", "Two.\n");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    run(
        &place.dir,
        &["update-index", "--cacheinfo", &format!("160000,{second},sub")],
    );
    run(&place.dir, &["commit", "-q", "-m", "Move the submodule"]);
    let work = run(&place.dir, &["rev-parse", "HEAD"]);
    let main = commit(dir, "main.txt", "Only on main.\n");
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    let direct = direct_merge(&repo, &work);

    let merged = merge_unchecked(&repo, &place)
        .await
        .expect("a moved submodule commit does not stop the merge");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), direct.tree());
    assert_eq!(run(dir, &["ls-files", "--stage"]), direct.stage());
    assert_eq!(run(dir, &["rev-parse", "HEAD:sub"]), second);
    assert_eq!(run(&dir.join("sub"), &["rev-parse", "HEAD"]), first);
    let status = run(dir, &["status", "--porcelain"]);
    assert_eq!(status, run(&direct.dir, &["status", "--porcelain"]));
    assert_eq!(status, " M sub");
    assert_eq!(worktrees(&repo), 2);
}

// A project whose repository is a linked worktree keeps its index and its branch state in the directory git names for
// it, and not in the common directory. The merge lands there, and the index, the files and the branch are those of a
// merge of the same two commits by Git's own `merge-tree`.
#[tokio::test]
async fn an_unchecked_merge_lands_in_a_project_checkout_that_is_a_linked_worktree() {
    let mut repo = Repo::new("true");
    let original = repo.project.repo.clone();
    run(&original, &["checkout", "-q", "--detach"]);
    let owner = repo.data.join("owner");
    run(&original, &["worktree", "add", "-q", owner.to_str().unwrap(), "main"]);
    repo.project.repo = owner.clone();
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let work = commit(&place.dir, "addition.txt", "An addition.\n");
    let main = commit(&owner, "main.txt", "Only on main.\n");
    run(&owner, &["update-ref", "ORIG_HEAD", &work]);
    let wanted = run(&owner, &["merge-tree", "--write-tree", "--no-messages", &main, &work]);

    let merged = merge_unchecked(&repo, &place)
        .await
        .expect("the work merges in a linked worktree");

    assert_merge_parents(&owner, &merged, &main, &work);
    assert_eq!(run(&owner, &["rev-parse", "HEAD^{tree}"]), wanted);
    assert_eq!(run(&owner, &["write-tree"]), wanted);
    assert_eq!(run(&owner, &["status", "--porcelain"]), "");
    assert_eq!(run(&owner, &["rev-parse", "ORIG_HEAD"]), main);
    assert_eq!(
        std::fs::read_to_string(owner.join("addition.txt")).unwrap(),
        "An addition.\n"
    );
    assert_eq!(
        std::fs::read_to_string(owner.join("main.txt")).unwrap(),
        "Only on main.\n"
    );
    // Nothing of the update is left in the common directory or beside the worktree's own index.
    assert!(!original.join(".git/index.lock").exists());
    let own = run(&owner, &["rev-parse", "--absolute-git-dir"]);
    let own = std::path::Path::new(&own);
    assert!(own.join("index").is_file());
    assert!(!own.join("index.lock").exists());
    assert!(!git::checking(&place).exists());
    // The original checkout, which is detached, is where it was.
    assert_eq!(run(&original, &["status", "--porcelain"]), "");
}

// Files a merge removes, a link, an executable file and a file in new directories are what Git's own merge gives, and
// a file of the owner's that Git ignores, in a directory the merge empties of tracked files, is kept.
#[tokio::test]
async fn an_unchecked_merge_removes_links_and_modes_and_keeps_an_ignored_leftover_as_a_direct_merge_does() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    std::fs::create_dir(dir.join("docs")).unwrap();
    commit(dir, "docs/a.txt", "Removed by the work.\n");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    run(&place.dir, &["rm", "-q", "docs/a.txt"]);
    std::os::unix::fs::symlink("greeting.txt", place.dir.join("link")).unwrap();
    let script = place.dir.join("run.sh");
    std::fs::write(&script, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::create_dir_all(place.dir.join("tools/bin")).unwrap();
    std::fs::write(place.dir.join("tools/bin/x.txt"), "Deep.\n").unwrap();
    run(&place.dir, &["add", "-A"]);
    run(&place.dir, &["commit", "-q", "-m", "Rework the tree"]);
    let work = run(&place.dir, &["rev-parse", "HEAD"]);
    let main = commit(dir, "main.txt", "Only on main.\n");
    write_ignored(dir, "docs/cache.bin", "Cache.\n");
    let direct = direct_merge(&repo, &work);

    let merged = merge_unchecked(&repo, &place).await.expect("the work merges");

    assert_merge_parents(dir, &merged, &main, &work);
    assert_eq!(run(dir, &["rev-parse", "HEAD^{tree}"]), direct.tree());
    assert_eq!(run(dir, &["ls-files", "--stage"]), direct.stage());
    assert_eq!(files_on_disk(dir), files_on_disk(&direct.dir));
    assert_eq!(std::fs::read_to_string(dir.join("docs/cache.bin")).unwrap(), "Cache.\n");
    assert!(!dir.join("docs/a.txt").exists());
    assert_eq!(
        std::fs::read_link(dir.join("link")).unwrap(),
        std::path::Path::new("greeting.txt")
    );
    assert_ne!(
        std::fs::metadata(dir.join("run.sh")).unwrap().permissions().mode() & 0o111,
        0
    );
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
}

/// The merge of a checked work whose commit adds `farewell.txt`, where the repository's setting `config` is set and a
/// file the owner ignores is at `ignored`: the repository, main before the merge, the commit the check made to land,
/// what the merge gave and what the checkout held just before it. No branch but main is moved by it.
async fn merge_checked(
    config: Option<(&str, &str)>,
    ignored: Option<&str>,
) -> (Repo, String, String, Result<String, NotMerged>, String) {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
    commit(&place.dir, "farewell.txt", "Bye.\n");
    let dir = &repo.project.repo;
    let checked = landing(&repo).await;
    if let Some((key, value)) = config {
        run(dir, &["config", key, value]);
    }
    if let Some(file) = ignored {
        write_ignored(dir, file, "Mine.\n");
    }
    let was = run(dir, &["rev-parse", "main"]);
    let (before, others) = (checkout_state(dir), other_branches(dir));
    let merged = crate::acts::merge(
        &repo.local(),
        &branch(&place),
        Some(&checked),
        &Mutex::new(()),
        &|| {},
        &mut Stop::never(),
    )
    .await;
    assert_eq!(other_branches(dir), others, "no branch but main is moved");
    (repo, was, checked, merged, before)
}

// A submodule that stands at a commit other than the one main records does not stop the merge of a checked work: its
// files are the submodule's, and the update does not write them. The commit the check made lands as it is and the
// submodule stays where it was. Fails where `git status`'s line for the submodule is taken for a change not committed.
// The commit is made on main's head by one start of git: the merge reads it by its id and not by how it was made.
#[tokio::test]
async fn a_checked_merge_lands_with_a_submodule_off_the_recorded_commit() {
    let (repo, _, second) = Repo::with_a_submodule("true");
    let dir = &repo.project.repo;
    let place = repo.place(WORK);
    let checked = commit_with(dir, "checked", &file_command("farewell.txt", "Bye.\n"));
    let lib = dir.join("lib");
    run(&lib, &["checkout", "-q", &second]);
    assert!(run(dir, &["status", "--porcelain", "--untracked-files=no"]).contains("lib"));

    let merged = crate::acts::merge(
        &repo.local(),
        &branch(&place),
        Some(&checked),
        &Mutex::new(()),
        &|| {},
        &mut Stop::never(),
    )
    .await;

    assert_eq!(merged.as_deref().ok(), Some(checked.as_str()), "{merged:?}");
    assert_eq!(run(dir, &["rev-parse", "main"]), checked);
    assert_eq!(std::fs::read_to_string(dir.join("farewell.txt")).unwrap(), "Bye.\n");
    assert_eq!(run(&lib, &["rev-parse", "HEAD"]), second, "the submodule is as it was");
}

// The same for a lot: each work's commit is made ready, which looks at the checkout as a merge does ([`Host::ready`]),
// and the lot lands by one fast-forward of main to its last commit ([`Host::land`]), with the submodule off the
// recorded commit left where it was. Fails where the status line of the submodule is taken for a change not committed,
// which refuses the first work's commit.
#[tokio::test]
async fn the_local_host_readies_and_lands_a_lot_with_a_submodule_off_the_recorded_commit() {
    let (repo, _, second) = Repo::with_a_submodule("true");
    let dir = &repo.project.repo;
    let places = [repo.place(WORK), repo.place(store::WorkNumber(2))];
    let one = commit_with(dir, &places[0].branch, &file_command("one.txt", "One.\n"));
    let stream = commit_command(
        &places[1].branch,
        1_700_000_001,
        "Two",
        Some(one.as_str()),
        &file_command("two.txt", "Two.\n"),
    );
    fast_import(dir, &stream);
    let two = run(dir, &["rev-parse", &places[1].reference()]);
    let lib = dir.join("lib");
    run(&lib, &["checkout", "-q", &second]);
    assert!(run(dir, &["status", "--porcelain", "--untracked-files=no"]).contains("lib"));

    let host = repo.local();
    let mut lot = Vec::new();
    for (work, (place, checked)) in [(&places[0], &one), (&places[1], &two)].into_iter().enumerate() {
        let branch = Branch {
            work: store::WorkNumber(work as u64 + 1),
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place,
            continues: None,
            batch: false,
        };
        match host.ready(&branch, checked, work, &mut Stop::never()).await {
            Ok(Readied::Ready(ready)) => lot.push(ready),
            other => panic!("the commit of work {} is made ready: {other:?}", work + 1),
        }
    }
    let landed = host.land(&lot).await;

    assert!(matches!(landed, Ok(Pushed::Landed)), "{landed:?}");
    assert_eq!(run(dir, &["rev-parse", "main"]), two);
    assert_eq!(std::fs::read_to_string(dir.join("two.txt")).unwrap(), "Two.\n");
    assert_eq!(run(&lib, &["rev-parse", "HEAD"]), second, "the submodule is as it was");
}

/// The merge of a checked work where the repository's setting `key` is `value`: the commit the check made lands on main
/// as it is, with no merge made after it, which `merge --ff-only` makes under `-s subtree` or `-s ours`.
async fn checked_merge_lands_as_it_is_under(key: &str, value: &str) {
    let (repo, _, checked, merged, _) = merge_checked(Some((key, value)), None).await;
    let dir = &repo.project.repo;
    assert_eq!(
        merged.as_deref().ok(),
        Some(checked.as_str()),
        "{key}={value}: {merged:?}"
    );
    assert_eq!(run(dir, &["rev-parse", "main"]), checked, "{key}={value}");
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), checked, "{key}={value}");
    assert_eq!(std::fs::read_to_string(dir.join("farewell.txt")).unwrap(), "Bye.\n");
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert!(!dir.join(".git/index.lock").exists());
}

// Each fails where main is at another commit than the checked one.
#[tokio::test]
async fn a_checked_merge_lands_the_commit_the_check_made_under_a_subtree_option_of_the_main_branch() {
    checked_merge_lands_as_it_is_under("branch.main.mergeOptions", "-s subtree").await;
}

#[tokio::test]
async fn a_checked_merge_lands_the_commit_the_check_made_under_a_subtree_two_head_strategy() {
    checked_merge_lands_as_it_is_under("pull.twohead", "subtree").await;
}

#[tokio::test]
async fn a_checked_merge_lands_the_commit_the_check_made_under_an_ours_option_of_the_main_branch() {
    checked_merge_lands_as_it_is_under("branch.main.mergeOptions", "-s ours").await;
}

/// The merge of a checked work where the repository's setting `key` is `value` and an ignored file is in the way of the
/// commit: it stays, with main and the checkout as they were.
async fn checked_merge_keeps_an_ignored_file_under(key: &str, value: &str) {
    let (repo, was, _, merged, before) = merge_checked(Some((key, value)), Some("farewell.txt")).await;
    let dir = &repo.project.repo;
    let why = super::failed(merged.expect_err("the commit would overwrite an ignored file"));
    assert!(why.contains("farewell.txt"), "{why}");
    assert_eq!(checkout_state(dir), before, "{key}={value}");
    assert_eq!(
        std::fs::read_to_string(dir.join("farewell.txt")).unwrap(),
        "Mine.\n",
        "{key}={value}"
    );
    assert_eq!(run(dir, &["rev-parse", "main"]), was, "{key}={value}");
    assert_eq!(run(dir, &["status", "--porcelain", "--untracked-files=no"]), "");
    assert!(!dir.join(".git/index.lock").exists());
}

// An ignored file in the way of the checked commit stays whatever strategy the repository's settings name. Each fails
// where the file is overwritten, which `-s subtree` does under `merge --ff-only`.
#[tokio::test]
async fn a_checked_merge_keeps_an_ignored_file_in_its_way_under_a_subtree_option_of_the_main_branch() {
    checked_merge_keeps_an_ignored_file_under("branch.main.mergeOptions", "-s subtree").await;
}

#[tokio::test]
async fn a_checked_merge_keeps_an_ignored_file_in_its_way_under_a_subtree_two_head_strategy() {
    checked_merge_keeps_an_ignored_file_under("pull.twohead", "subtree").await;
}

// `-s ours` makes Git merge, with the tree of main, where the checked commit adds a file an ignored file is in the way
// of: main moves to that merge and the checked commit's change is lost with no file touched. Fails where main moves.
#[tokio::test]
async fn a_checked_merge_keeps_an_ignored_file_in_its_way_under_an_ours_option_of_the_main_branch() {
    checked_merge_keeps_an_ignored_file_under("branch.main.mergeOptions", "-s ours").await;
}
