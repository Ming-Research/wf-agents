//! A line that changes only the project's tests (`tests_only` in its file) is held to the paths of the project's tests
//! (`[tests] paths` of its declaration), which git takes as pathspecs: what one of its rounds changed outside them, the
//! engine takes back as the round ends ([`crate::restoring`]), and the round's return is sent back naming it.
//!
//! What the round changed is what the work itself changed from the head of the work the round began on, as the records
//! keep it (`work::began_on`), to the work's head as the round ended: the files of the diff a round is given between two
//! versions of the head, which leaves main's code out ([`head::base`]). The head a round began on is read from the
//! branch as the round begins, once it holds its work's turn, and kept before its program is started, never taken from
//! the latest version of the head the records hold: while a cell that may change the work waits for results, what
//! another cell commits is written as no version, and the latest one would be older than the branch. A head that is none
//! is a branch holding no change of its own as the round began: it begins where the branch left main.
//!
//! Where the head the round began on conflicts with the later main the round took in, each path is judged by itself. Of
//! a path that did not conflict, what the merge gives is known, and the file is compared with that and put back to it.
//! Of a path in conflict no one content is known to be right, nor of any path where the two heads cannot be compared
//! without main's code at all. Of these the round changed the ones that differ both from main and between the two heads.
//!
//! The look holds the line to its tests where nothing after it does, so a look that cannot be made fails the round,
//! saying why, rather than take its change as tests. Git is run as the look at the protected paths runs it: the
//! configuration that could make it run a program is refused first, and no external diff or conversion is run. Each
//! path git gives is taken as it is, never as a pattern.

use std::collections::BTreeSet;
use std::path::Path;

use crate::git::{self, Place};
use crate::head::{self, Base};
use crate::programs::Git;
use crate::settings::Project;

/// The paths of the project's tests its declaration names; none where it declares no `[tests]`.
pub(crate) fn paths(declared: &flow::agents::Declaration) -> &[String] {
    match &declared.tests {
        Some(tests) => &tests.paths,
        None => &[],
    }
}

/// A file the run changed that is none of the project's tests, and the commit or tree whose content of it clears it;
/// none where no one version is known to clear it and keep what others committed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Outside {
    pub(crate) path: String,
    pub(crate) from: Option<String>,
}

/// Each file the run changed that none of the paths of the project's `tests` takes in, those with a content that clears
/// them first; or why it cannot be said. The run changed what the work itself changed from the head of the work it
/// `began` on, none where the branch held no change of its own, to its head `now` as the round ended, none where the
/// branch holds no change of its own; main being where the reference `main` holds it. A project that names no tests keeps the engine from
/// starting ([`crate::system::faults`]), and is a look that cannot be made here.
pub(crate) async fn outside(
    project: &Project,
    place: &Place,
    main: &str,
    began: Option<&str>,
    now: Option<&str>,
    tests: &[String],
) -> Result<Vec<Outside>, String> {
    if tests.is_empty() {
        return Err("wf-agents.toml names no paths of the project's tests in [tests]".to_string());
    }
    let Some(now) = now else {
        return Ok(Vec::new());
    };
    git::configuration(project, place).await?;
    let dir = &place.dir;
    let began = match began {
        Some(began) => began.to_string(),
        None => git::git(Git::Read, dir, &["merge-base", main, now]).await?,
    };
    let base = head::base(dir, main, &began, now).await?;
    // The tree that holds what clears a file, and the paths it does not hold that of: all where there is no such tree.
    let (tree, unknown): (Option<&String>, Option<&[String]>) = match &base {
        Base::Work(from) => (Some(from), Some(&[])),
        Base::Conflicted { tree, paths, .. } => (Some(tree), Some(paths.as_slice())),
        Base::Main(_) => (None, None),
    };
    let is_unknown = |path: &String| unknown.is_none_or(|unknown| unknown.contains(path));
    let mut found = Vec::new();
    if let Some(tree) = tree {
        let changed = not_tests(dir, tree, now, tests).await?;
        found.extend(
            changed
                .into_iter()
                .filter(|path| !is_unknown(path))
                .map(|path| Outside {
                    path,
                    from: Some(tree.clone()),
                }),
        );
    }
    // Only a round that met a conflict, or whose heads cannot be compared, costs these further looks.
    if unknown.is_none_or(|unknown| !unknown.is_empty()) {
        let changed = not_tests(dir, base.taken_from(), now, tests).await?;
        let ran = names(dir, &began, now, &[]).await?;
        let of_the_run = |path: &String| is_unknown(path) && ran.contains(path);
        found.extend(
            changed
                .into_iter()
                .filter(of_the_run)
                .map(|path| Outside { path, from: None }),
        );
    }
    Ok(found)
}

/// The path of each file that differs between the two, as [`names`] gives them, that none of `tests` takes in.
async fn not_tests(dir: &Path, from: &str, to: &str, tests: &[String]) -> Result<BTreeSet<String>, String> {
    let mut changed = names(dir, from, to, &[]).await?;
    if !changed.is_empty() {
        let within = names(dir, from, to, tests).await?;
        changed.retain(|path| !within.contains(path));
    }
    Ok(changed)
}

/// The path of each file that differs between the two, a commit or a tree first and a commit second, of those the
/// pathspecs take in, all where none is given; a file moved is both of its paths.
async fn names(dir: &Path, from: &str, to: &str, pathspecs: &[String]) -> Result<BTreeSet<String>, String> {
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--name-only",
        "-z",
        from,
        to,
        "--",
    ];
    args.extend(pathspecs.iter().map(String::as_str));
    let listed = git::git(Git::Read, dir, &args).await?;
    Ok((listed.split('\0'))
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
mod tests {
    //! Against a work's branch in a repository made for each test, as the agents' rounds read it. Each test makes a
    //! repository of a few commits and runs a few dozen git commands, in well under a second.

    use store::WorkNumber;

    use super::*;
    use crate::git::tests::{Repo, run};

    const WORK: WorkNumber = WorkNumber(1);

    /// The paths of the tests' project's tests.
    fn tests() -> Vec<String> {
        vec![
            ":(glob)crates/**/tests/**".to_string(),
            ":(glob)**/*.test.ts".to_string(),
        ]
    }

    /// A started work, its place.
    async fn started() -> (Repo, Place) {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        (repo, started.place)
    }

    /// Writes the file in the directory, its own directory made where it has none, and commits it.
    fn commits(dir: &Path, file: &str, text: &str) {
        if let Some(parent) = dir.join(file).parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        crate::git::tests::commit(dir, file, text);
    }

    /// Removes the file in the directory and commits that.
    fn removes(dir: &Path, file: &str) {
        run(dir, &["rm", "-q", file]);
        run(dir, &["commit", "-q", "-m", &format!("Remove {file}")]);
    }

    /// The work's head as the branch has it now, as its records would keep it: none where it holds no change of its
    /// own.
    async fn work_head(place: &Place) -> Option<String> {
        let branch = run(&place.dir, &["rev-parse", &place.reference()]);
        head::read(&place.dir, branch, "main", None).await.unwrap()
    }

    /// What the run changed outside the tests, as a round of it ends, from the work's head it began on.
    async fn found(repo: &Repo, place: &Place, began: Option<&str>) -> Result<Vec<String>, String> {
        let now = work_head(place).await;
        paths_of(outside(&repo.project, place, "main", began, now.as_deref(), &tests()).await)
    }

    /// The paths of the files found, where the look was made.
    fn paths_of(found: Result<Vec<Outside>, String>) -> Result<Vec<String>, String> {
        found.map(|found| found.into_iter().map(|file| file.path).collect())
    }

    // A work with no change of its own begins where its branch left main.
    #[tokio::test]
    async fn a_run_that_changes_only_tests_changes_nothing_outside_them() {
        let (repo, place) = started().await;
        let began = work_head(&place).await;
        assert_eq!(began, None, "the branch holds no change of its own");
        assert_eq!(found(&repo, &place, None).await, Ok(Vec::new()));
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        commits(&place.dir, "client/src/greeting.test.ts", "it('greets', () => {});\n");
        assert_eq!(found(&repo, &place, None).await, Ok(Vec::new()));
        // A project that names no tests has no file to tell from the tests, and the look says so.
        let unnamed = outside(
            &repo.project,
            &place,
            "main",
            None,
            work_head(&place).await.as_deref(),
            &[],
        )
        .await;
        assert!(unnamed.is_err(), "{unnamed:?}");
    }

    #[tokio::test]
    async fn each_file_the_run_changed_outside_the_tests_is_named_added_changed_or_deleted() {
        let (repo, place) = started().await;
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        let began = work_head(&place).await;
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        commits(&place.dir, "Cargo.lock", "# A lock.\n");
        commits(&place.dir, "src/lib.rs", "pub fn greet() { todo!() }\n");
        removes(&place.dir, "greeting.txt");
        let (now, tests) = (work_head(&place).await, tests());
        let look = outside(&repo.project, &place, "main", began.as_deref(), now.as_deref(), &tests);
        let (named, starts) = crate::git::tests::starts::counted(&repo, look).await;
        let mut named = paths_of(named).unwrap();
        named.sort();
        assert_eq!(named, ["Cargo.lock", "greeting.txt", "src/lib.rs"]);
        // As a round of the line ends, as `crate::git::tests::starts` counts an operation's starts: the configuration of
        // the repository and of the worktree, the main each head holds, and the files changed, then those of the tests.
        crate::git::tests::starts::made(&starts, &[("git read", 6)]);
    }

    // What another line committed before the run is not the run's, and a file the run changed and put back as it was
    // is no change of it.
    #[tokio::test]
    async fn what_was_committed_before_the_run_or_taken_back_in_it_is_not_its_change() {
        let (repo, place) = started().await;
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        let began = work_head(&place).await;
        commits(&place.dir, "notes.md", "A note.\n");
        removes(&place.dir, "notes.md");
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        assert_eq!(found(&repo, &place, began.as_deref()).await, Ok(Vec::new()));
    }

    // A file the run puts back as main has it changes what another line made of it: a file of main's that line changed,
    // and one that line added and the run deletes.
    #[tokio::test]
    async fn a_file_the_run_puts_back_as_main_has_it_is_its_change() {
        let (repo, place) = started().await;
        commits(&place.dir, "greeting.txt", "Hello, you.\n");
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        let began = work_head(&place).await;
        commits(&place.dir, "greeting.txt", "Hello.\n");
        removes(&place.dir, "src/lib.rs");
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        let mut named = found(&repo, &place, began.as_deref()).await.unwrap();
        named.sort();
        assert_eq!(named, ["greeting.txt", "src/lib.rs"]);
    }

    // What the run's merge of main brings in is main's, a file both main and another line changed included; a file the
    // run changes after the merge is the run's.
    #[tokio::test]
    async fn what_main_brings_in_is_not_the_runs_change() {
        let (repo, place) = started().await;
        let story = "One.\nTwo.\nThree.\nFour.\nFive.\n";
        commits(&repo.project.repo, "story.txt", story);
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        commits(&place.dir, "story.txt", &story.replace("One.", "One, the work's."));
        let began = work_head(&place).await;
        let both = story.replace("Five.", "Five, main's.");
        commits(&repo.project.repo, "story.txt", &both);
        commits(&repo.project.repo, "README.md", "Read me.\n");
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        assert_eq!(found(&repo, &place, began.as_deref()).await, Ok(Vec::new()));
        commits(&place.dir, "README.md", "Read me first.\n");
        assert_eq!(
            found(&repo, &place, began.as_deref()).await,
            Ok(vec!["README.md".to_string()])
        );
    }

    /// Starts a merge of main in the work's worktree, which stops at a conflict.
    fn conflicts(place: &Place) {
        let merging = std::process::Command::new("git")
            .arg("-C")
            .arg(&place.dir)
            .args(["merge", "-q", "--no-edit", "main"])
            .output()
            .expect("git runs");
        assert!(!merging.status.success(), "the two conflict");
    }

    // Where the head the run began on conflicts with the main the run took in, a file in conflict outside the tests is
    // the run's, with no one content known that clears it and keeps what main and others brought. What another line
    // committed before the run, and what main brought in elsewhere, is not the run's.
    #[tokio::test]
    async fn a_file_in_conflict_outside_the_tests_is_named_with_no_content() {
        let (repo, place) = started().await;
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        commits(&place.dir, "greeting.txt", "Hello, the work.\n");
        let began = work_head(&place).await;
        commits(&repo.project.repo, "greeting.txt", "Hello, main.\n");
        commits(&repo.project.repo, "README.md", "Read me.\n");
        conflicts(&place);
        std::fs::write(place.dir.join("greeting.txt"), "Hello, both.\n").unwrap();
        run(&place.dir, &["commit", "-q", "-a", "--no-edit"]);
        let (now, tests) = (work_head(&place).await, tests());
        let look = outside(&repo.project, &place, "main", began.as_deref(), now.as_deref(), &tests).await;
        let named = Outside {
            path: "greeting.txt".to_string(),
            from: None,
        };
        assert_eq!(look, Ok(vec![named]));
    }

    /// What the look finds of a run that merged main where the two conflict in a test alone and each changed another
    /// line of `story.txt`, which the run's merge holds as `story`; with the repository and the work's place. Each
    /// commit takes both files in one start of git, as a test's starts are most of its time.
    async fn after_a_conflict_in_a_test(story: &str) -> (Repo, Place, Vec<Outside>) {
        let repo = Repo::new("true");
        let main = repo.project.repo.clone();
        let write = |dir: &Path, test: &str, story: &str| {
            std::fs::write(dir.join("names.test.ts"), test).unwrap();
            std::fs::write(dir.join("story.txt"), story).unwrap();
        };
        write(&main, "// None.\n", "One.\nTwo.\nThree.\nFour.\nFive.\n");
        run(&main, &["add", "names.test.ts", "story.txt"]);
        run(&main, &["commit", "-q", "-m", "Both"]);
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ()).await;
        let place = started.unwrap().place;
        write(
            &place.dir,
            "// The work's.\n",
            "The work's.\nTwo.\nThree.\nFour.\nFive.\n",
        );
        run(&place.dir, &["commit", "-q", "-a", "-m", "The work's"]);
        write(&main, "// Main's.\n", "One.\nTwo.\nThree.\nFour.\nMain's.\n");
        run(&main, &["commit", "-q", "-a", "-m", "Main's"]);
        conflicts(&place);
        write(&place.dir, "// Both.\n", story);
        run(&place.dir, &["commit", "-q", "-a", "--no-edit"]);
        let heads = run(&place.dir, &["rev-parse", "HEAD^1", "HEAD"]);
        let (began, now) = heads.split_once('\n').expect("two heads");
        let look = outside(&repo.project, &place, "main", Some(began), Some(now), &tests()).await;
        (repo, place, look.expect("the look is made"))
    }

    /// What git makes of `story.txt` in the merge of [`after_a_conflict_in_a_test`].
    const MERGED: &str = "The work's.\nTwo.\nThree.\nFour.\nMain's.\n";

    // Where the only conflict is in a test, the merge gives the content of every other file, and a file both main and
    // the work changed is not the run's. Fails where one conflict takes the known content from every file.
    #[tokio::test]
    async fn a_run_that_only_resolves_a_conflict_in_a_test_changes_nothing_outside() {
        let (_repo, _place, found) = after_a_conflict_in_a_test(MERGED).await;
        assert_eq!(found, []);
    }

    // The same run that also changed a file outside the tests has it named with a tree that holds what the merge gives.
    #[tokio::test]
    async fn a_file_changed_beside_a_conflict_in_a_test_is_named_with_the_merges_content() {
        let (_repo, place, found) = after_a_conflict_in_a_test("The run's.\n").await;
        let [file] = found.as_slice() else {
            panic!("one file is named: {found:?}");
        };
        assert_eq!(file.path, "story.txt");
        let from = file.from.as_deref().expect("a content that clears it");
        let known = git::blob(&place.dir, &format!("{from}:story.txt")).await;
        assert_eq!(known.as_deref(), Ok(MERGED));
    }

    /// Restores a file the run changed beside the tests from the object the look names, after a later main was taken in
    /// where `main_moves`, and looks again.
    async fn restores_from_the_named_object(main_moves: bool) {
        let (repo, place) = started().await;
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        let began = work_head(&place).await;
        commits(&place.dir, "src/lib.rs", "pub fn greet() { todo!() }\n");
        if main_moves {
            commits(&repo.project.repo, "README.md", "Read me.\n");
            run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        }
        let now = work_head(&place).await;
        let tests = tests();
        let named = outside(&repo.project, &place, "main", began.as_deref(), now.as_deref(), &tests);
        let named = named.await.unwrap();
        assert_eq!(named.len(), 1, "{named:?}");
        let from = named[0].from.as_deref().expect("a content to restore from");
        run(&place.dir, &["checkout", from, "--", &named[0].path]);
        run(&place.dir, &["commit", "-q", "-m", "Restore"]);
        assert_eq!(found(&repo, &place, began.as_deref()).await, Ok(Vec::new()));
    }

    // What is named to restore from clears the path when the file is given its content of it. Fails where the object
    // named is not what the look counts from.
    #[tokio::test]
    async fn giving_a_file_the_content_of_the_named_object_clears_it() {
        restores_from_the_named_object(false).await;
    }

    // The same with a later main taken in between.
    #[tokio::test]
    async fn giving_a_file_the_content_of_the_named_object_clears_it_past_a_later_main() {
        restores_from_the_named_object(true).await;
    }

    // A file is named by its path as it is, whatever it holds, never quoted or escaped as git quotes a path it prints
    // a line for; and a directory of tests whose name reads as a pattern is still the tests' directory.
    #[tokio::test]
    async fn a_file_is_named_by_its_path_as_it_is() {
        let (repo, place) = started().await;
        commits(&place.dir, "crates/a*/tests/x.rs", "#[test] fn x() {}\n");
        commits(&place.dir, "notes/a \"large\" note*.md", "Large.\n");
        assert_eq!(
            found(&repo, &place, None).await,
            Ok(vec!["notes/a \"large\" note*.md".to_string()])
        );
    }
}
