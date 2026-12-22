//! A line that changes only the project's tests (`tests_only` in its file), as each round of it ends with a return of
//! either kind: what its run changed of the work is held to the paths of the project's tests (`[tests] paths` of
//! its declaration), which git takes as pathspecs.
//!
//! What the run changed is what the work itself changed from the head of the work the round began on, as the records
//! keep it (`work::began_on`), to the work's head as the round ended: the files of the diff a round is given between two
//! versions of the head, which leaves main's code out ([`head::base`]). The head a round began on is read from the
//! branch as the round begins and kept before its program is started, never taken from the latest version of the head
//! the records hold: while a cell that may change the work waits for results, what another cell commits is written as no
//! version, and the latest one would be older than the branch. A run that began before heads were kept has its first
//! round after they were for the start of the run: what the rounds before it were counted from, the latest version of
//! the head, took other cells' commits as the run's, so what they sent the run back for is none of what it is held to.
//! A head that is none is a branch holding no change of its own as the round began: it begins where the branch left
//! main. Where that diff is the whole change against main, the two heads not being comparable without main's code, the
//! run changed only those of its files the two heads differ in. A round that follows a round of the same run with none
//! of another run between them begins on what that round began on, so that a file a round that was sent back left
//! changed is seen again as the next round ends, a file put back as main has it is a change, and what other lines
//! committed before the run is not the run's.
//! After a round of another run, what that run committed is not the run's: the round begins on the branch as it then
//! stands, and the files the run was sent back for stay its own until they are as the run began ([`outside_in_run`]).
//! A round that failed after its program started has no return to send back: the files its run then had changed
//! outside the tests are kept with the failure, and the run's later rounds are held to them as to files sent back for.
//! Not covered: a run abandoned after such a failure, and a failed round whose branch or look could not be read: it
//! keeps no file, and its failure says that they could not be looked for, and why.
//! A return that asks for calls is held to it as well: taken, it ends its run, and the run entered for the results
//! begins on the branch as it stands.
//!
//! The look holds the line to its tests where nothing after it does, so a look that cannot be made fails the round,
//! saying why, rather than take its change as tests. Git is run as the look at the protected paths runs it: the
//! configuration that could make it run a program is refused first, and no external diff or conversion is run. Each
//! path git gives is taken as it is, never as a pattern.

use std::collections::BTreeSet;
use std::path::Path;

use decide::RunId;
use work::Work;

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

/// Each file the run changed that none of the paths of the project's `tests` takes in, in the order git
/// gives them; or why it cannot be said. The run changed what the work itself changed from the head of the work it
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
    let changed = names(dir, base.taken_from(), now, &[]).await?;
    if changed.is_empty() {
        return Ok(Vec::new());
    }
    let within: BTreeSet<String> = names(dir, base.taken_from(), now, tests).await?.into_iter().collect();
    // Of the whole change against main, the run's are those the two heads differ in.
    let ran: Option<BTreeSet<String>> = match base {
        Base::Work(_) => None,
        Base::Main(_) => Some(names(dir, &began, now, &[]).await?.into_iter().collect()),
    };
    // Where the diff is the whole change against main, what clears a file is what it was as the round began, not main.
    let from = match &base {
        Base::Work(from) => from.clone(),
        Base::Main(_) => began.clone(),
    };
    Ok((changed.into_iter())
        .filter(|path| !within.contains(path) && ran.as_ref().is_none_or(|ran| ran.contains(path)))
        .map(|path| Outside {
            path,
            from: Some(from.clone()),
        })
        .collect())
}

/// What a round of a line that changes only the project's tests is counted from: the heads of the work it and its run
/// began on, none being a branch that held no change of its own, and the files the run's earlier rounds were sent back
/// for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counted {
    /// The head of the work the round began on.
    pub(crate) round: Option<String>,
    /// The head of the work the run's first round began on.
    pub(crate) run: Option<String>,
    /// The path of each file the run's earlier rounds were sent back for, or left outside the tests as they failed
    /// ([`work::began_on::sent_back_for`]).
    pub(crate) sent_back: Vec<String>,
}

impl Counted {
    /// What the round of this number of the run is counted from, given the head of the work the round began on (`round`:
    /// none for a branch with no change of its own), as the work keeps it: the head the run's first round with an entry
    /// began on, and what the returns of the rounds from there said.
    pub(crate) fn of(kept: &Work, (run, number): (RunId, usize), round: Option<String>) -> Counted {
        // default: a round that has no run with an entry before it, as a run's first, goes on from where it began.
        let from = work::began_on::run_began_on(kept, run).unwrap_or_else(|| round.clone());
        Counted {
            round,
            run: from,
            sent_back: work::began_on::sent_back_for(kept, run, number),
        }
    }
}

/// The path of each file the round's run changed that none of the paths of the project's `tests` takes in, as
/// [`outside`] finds them from the head the round began on, and, where another run's round came between the run's
/// rounds, so that the round began on a head later than the run's, held to this besides: a file the run's earlier rounds
/// were sent back for stays named while it is not as the run began (`outside` from the run's own start), and is named no
/// longer once it is, and what the round itself changed is named as it is found. A file that the run was sent back for
/// and another cell changed too is named however the run answers: the run began on a head from which only its own
/// start tells the two apart; no content is named for it then, since that start's would take back the other's commits.
pub(crate) async fn outside_in_run(
    project: &Project,
    place: &Place,
    main: &str,
    counted: &Counted,
    now: Option<&str>,
    tests: &[String],
) -> Result<Vec<Outside>, String> {
    let found = outside(project, place, main, counted.round.as_deref(), now, tests).await?;
    if counted.round == counted.run || counted.sent_back.is_empty() {
        return Ok(found);
    }
    let still = outside(project, place, main, counted.run.as_deref(), now, tests).await?;
    let mut named: Vec<Outside> = (found.into_iter())
        .filter(|file| !counted.sent_back.contains(&file.path))
        .collect();
    for mut file in still {
        if counted.sent_back.contains(&file.path) && !named.iter().any(|n| n.path == file.path) {
            // Held to the run's start, an earlier content than others may have committed since.
            if let (Some(since), Some(now)) = (counted.run.as_deref(), now)
                && changed_more_than_once(&place.dir, since, now, &file.path).await?
            {
                file.from = None;
            }
            named.push(file);
        }
    }
    Ok(named)
}

/// Whether more than one commit from `since` to `now` changed the file. The run changed it, since it was sent back for
/// it, so where one commit did, the content before is the run's to restore; where more did, some may be another cell's,
/// which that content would take back. A merge commit changes the file where it holds it as neither parent does, as a
/// conflict resolved in it, and not where it takes a parent's, whose commit is counted. One start of git for each file
/// the run is still held to after another run's round, which the diff of the two ends does not tell.
async fn changed_more_than_once(dir: &Path, since: &str, now: &str, path: &str) -> Result<bool, String> {
    let range = format!("{since}..{now}");
    let path = format!(":(literal){path}");
    let args = [
        "log",
        "--full-history",
        "--diff-merges=combined",
        "--no-show-signature",
        "--no-renames",
        "--name-only",
        "--format=",
        &range,
        "--",
        &path,
    ];
    let listed = git::git(Git::Read, dir, &args).await?;
    // The path once for each commit that changed it.
    Ok(listed.lines().filter(|line| !line.is_empty()).count() != 1)
}

/// The path of each file that differs between the two, a commit or a tree first and a commit second, of those the
/// pathspecs take in, all where none is given; a file moved is both of its paths.
async fn names(dir: &Path, from: &str, to: &str, pathspecs: &[String]) -> Result<Vec<String>, String> {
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
    use crate::git::tests::{Repo, marking, run};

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

    // Where the head the run began on does not merge with the main the run took in without a conflict, the diff is the
    // whole change against main, and of it only what the two heads differ in is the run's: its resolution of the
    // conflict, and not what another line committed before the run, nor what main brought in elsewhere.
    #[tokio::test]
    async fn of_the_whole_change_against_main_only_what_the_two_heads_differ_in_is_the_runs() {
        let (repo, place) = started().await;
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        commits(&place.dir, "greeting.txt", "Hello, the work.\n");
        let began = work_head(&place).await;
        commits(&repo.project.repo, "greeting.txt", "Hello, main.\n");
        commits(&repo.project.repo, "README.md", "Read me.\n");
        let merging = std::process::Command::new("git")
            .arg("-C")
            .arg(&place.dir)
            .args(["merge", "-q", "--no-edit", "main"])
            .output()
            .expect("git runs");
        assert!(!merging.status.success(), "the two conflict");
        std::fs::write(place.dir.join("greeting.txt"), "Hello, both.\n").unwrap();
        run(&place.dir, &["add", "greeting.txt"]);
        run(&place.dir, &["commit", "-q", "--no-edit"]);
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        let now = work_head(&place).await.expect("the work has a head");
        let base = head::base(&place.dir, "main", began.as_deref().unwrap(), &now).await;
        assert!(matches!(base, Ok(Base::Main(_))), "{base:?}");
        assert_eq!(
            found(&repo, &place, began.as_deref()).await,
            Ok(vec!["greeting.txt".to_string()])
        );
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

    /// What the round of a run is counted from, where the run's first round began on `run`, this round on `round`, and
    /// the run's earlier rounds were sent back for these files.
    fn counted(round: &Option<String>, run: &Option<String>, sent_back: &[&str]) -> Counted {
        Counted {
            round: round.clone(),
            run: run.clone(),
            sent_back: sent_back.iter().map(|path| path.to_string()).collect(),
        }
    }

    /// A return that sent the run back for each of these files, as outside the project's tests.
    fn returned(paths: &[&str]) -> work::Back {
        work::Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: (paths.iter())
                .map(|path| decide::run::Unmet::NotATest {
                    path: path.to_string(),
                    from: None,
                })
                .collect(),
            said: Box::default(),
            engine: Vec::new(),
            waits_for: None,
            read: Vec::new(),
            seen: Vec::new(),
            expected: std::collections::BTreeMap::new(),
            protected_reasons: Default::default(),
        }
    }

    /// The head the round began on, as an entry of the work.
    fn began(at: u64, run: u64, round: usize, head: Option<&str>) -> work::BeganOn {
        work::BeganOn {
            at: decide::Seq(at),
            run: RunId(run),
            round,
            head: head.map(str::to_string),
        }
    }

    // What a round is counted from is made of what the work keeps: the head the round began on, the head its run's
    // first round with an entry began on (not the round before it), and the files the run's returns from there were
    // sent back for. A branch that held no change of its own as a round began is a head too, not a missing record. Fails
    // where the two heads are taken the one for the other, the run's head is the previous round's, or a send-back is left
    // out. Microseconds, nothing run; the other tests of this module make `Counted` by hand, so none reaches this.
    #[test]
    fn what_a_round_is_counted_from_is_what_the_work_keeps_of_where_it_and_its_run_began_and_of_its_send_backs() {
        let mut kept = Work {
            began_on: vec![
                began(3, 7, 1, Some("aaa")),
                began(8, 7, 2, Some("bbb")),
                began(9, 7, 3, Some("ccc")),
                began(4, 8, 1, None),
            ]
            .into(),
            ..Work::default()
        };
        kept.back.insert((RunId(7), 1), returned(&["x.rs"]).into());
        kept.back.insert((RunId(7), 2), returned(&["y.rs"]).into());
        kept.back.insert((RunId(9), 1), returned(&["other.rs"]).into());
        let of = |run: u64, number: usize, head: Option<&str>| {
            Counted::of(&kept, (RunId(run), number), head.map(str::to_string))
        };
        let some = |head: &str| Some(head.to_string());
        // The third round: the head it began on, the run's first round's, and what the returns before it said.
        assert_eq!(
            of(7, 3, Some("ccc")),
            counted(&some("ccc"), &some("aaa"), &["x.rs", "y.rs"])
        );
        // The first round began where its run did, and nothing was sent back before it.
        assert_eq!(of(7, 1, Some("aaa")), counted(&some("aaa"), &some("aaa"), &[]));
        // A branch that held no change of its own as the run began is a head that is none, which is not no record.
        assert_eq!(of(8, 1, None), counted(&None, &None, &[]));
    }

    // A run that began before heads were kept, as the first run of a work with twenty rounds did, is counted from the
    // first round of it that has an entry: the round that follows begins on the branch as it stands, which holds what
    // other cells committed, and the files the earlier rounds were sent back for, that were theirs, are held to the run
    // no longer, whatever the branch holds of them since. Fails where the run's head is the latest the records hold or
    // the round's own, or where the earlier returns' files are held to the run. Microseconds, nothing run.
    #[test]
    fn a_run_that_began_before_heads_were_kept_is_counted_from_its_first_round_that_has_one() {
        let mut kept = Work::default();
        for round in 1..=20 {
            kept.back
                .insert((RunId(7), round), returned(&["Cargo.toml", "clippy.toml"]).into());
        }
        let some = |head: &str| Some(head.to_string());
        // The round after the twenty has no entry before it and none for the run: it is its own start.
        assert_eq!(
            Counted::of(&kept, (RunId(7), 21), some("h21")),
            counted(&some("h21"), &some("h21"), &[])
        );
        // The round after that begins on the head after another run came between, and holds the run to what it was sent
        // back for since its start only.
        kept.began_on.push(began(40, 7, 21, Some("h21")));
        kept.back.insert((RunId(7), 21), returned(&["own.rs"]).into());
        assert_eq!(
            Counted::of(&kept, (RunId(7), 22), some("h22")),
            counted(&some("h22"), &some("h21"), &["own.rs"])
        );
    }

    /// What the round changed outside the tests as it ends, counted from `counted`.
    async fn found_in_run(repo: &Repo, place: &Place, counted: &Counted) -> Result<Vec<String>, String> {
        let now = work_head(place).await;
        paths_of(outside_in_run(&repo.project, place, "main", counted, now.as_deref(), &tests()).await)
    }

    // The case of a run that began before heads were kept and was sent back, round after round, for what other cells
    // committed: the round that follows begins on the branch as it stands, is counted as its work says, and names the
    // files it changes itself and none of what the earlier rounds were sent back for. Git's own list of the files that
    // differ from the head the round began on is the oracle. Fails where the round begins on an older head, or the files
    // the earlier rounds were sent back for are named.
    #[tokio::test]
    async fn the_round_after_the_rounds_of_a_run_that_began_before_heads_were_kept_is_not_sent_back_for_other_cells_files()
     {
        let (repo, place) = started().await;
        let mut kept = Work::default();
        for round in 1..=3u64 {
            kept.records.push_rounds(decide::records::Round {
                run: RunId(7),
                at: decide::Seq(round),
            });
            kept.back.insert(
                (RunId(7), round as usize),
                returned(&["Cargo.toml", "clippy.toml"]).into(),
            );
        }
        commits(&place.dir, "Cargo.toml", "# Another cell's.\n");
        commits(&place.dir, "clippy.toml", "# Another cell's.\n");
        assert_eq!(work::began_on::start(&kept, RunId(7), 4), work::began_on::Start::Read);
        let head = work_head(&place).await;
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        let counted = Counted::of(&kept, (RunId(7), 4), head.clone());
        assert_eq!(found_in_run(&repo, &place, &counted).await, Ok(Vec::new()));
        // A file the round itself changes beside the tests is named, as git lists it among those that differ.
        commits(&place.dir, "Cargo.lock", "# A lock.\n");
        let differing = run(
            &place.dir,
            &[
                "diff",
                "--name-only",
                head.as_deref().expect("a head"),
                &place.reference(),
            ],
        );
        assert_eq!(differing, "Cargo.lock\ncrates/greeting/tests/names.rs");
        assert_eq!(
            found_in_run(&repo, &place, &counted).await,
            Ok(vec!["Cargo.lock".to_string()])
        );
    }

    // A round after a round of another run begins on the branch as it then stands: what that run committed is none of
    // this round's, and the file the run's first round was sent back for is still named. Counted from where the run
    // began, the other run's file would be named too.
    #[tokio::test]
    async fn what_another_run_committed_between_two_rounds_is_not_the_runs_and_what_it_was_sent_back_for_is() {
        let (repo, place) = started().await;
        let run = work_head(&place).await;
        commits(&place.dir, "notes.md", "A note.\n");
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        let round = work_head(&place).await;
        commits(
            &place.dir,
            "crates/greeting/tests/more.rs",
            "#[test] fn greets_more() {}\n",
        );
        let counted = counted(&round, &run, &["notes.md"]);
        assert_eq!(
            found_in_run(&repo, &place, &counted).await,
            Ok(vec!["notes.md".to_string()])
        );
        let mut from_the_run = found(&repo, &place, run.as_deref()).await.unwrap();
        from_the_run.sort();
        assert_eq!(
            from_the_run,
            ["notes.md", "src/lib.rs"],
            "counted from where the run began"
        );
    }

    // The file the run was sent back for is named no longer once it is as the run began, and the other run's file is
    // none of the run's however the round touches the files.
    #[tokio::test]
    async fn a_file_the_run_was_sent_back_for_is_named_no_longer_once_it_is_as_the_run_began() {
        let (repo, place) = started().await;
        let run = work_head(&place).await;
        commits(&place.dir, "notes.md", "A note.\n");
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        let round = work_head(&place).await;
        removes(&place.dir, "notes.md");
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        let counted = counted(&round, &run, &["notes.md"]);
        assert_eq!(found_in_run(&repo, &place, &counted).await, Ok(Vec::new()));
        // A file the round itself changes beside the tests is named, with the one it was sent back for.
        commits(&place.dir, "Cargo.lock", "# A lock.\n");
        commits(&place.dir, "notes.md", "A note again.\n");
        assert_eq!(
            found_in_run(&repo, &place, &counted).await,
            Ok(vec!["Cargo.lock".to_string(), "notes.md".to_string()])
        );
    }

    // A round that begins where its run did, or whose run was sent back for nothing, is counted from where it began and
    // looks once.
    #[tokio::test]
    async fn a_round_of_a_run_with_no_other_run_between_is_counted_from_where_it_began() {
        let (repo, place) = started().await;
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        let run = work_head(&place).await;
        commits(&place.dir, "notes.md", "A note.\n");
        let mid = work_head(&place).await;
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        let now = work_head(&place).await;
        let tests = tests();
        let same = counted(&run, &run, &["notes.md"]);
        let look = outside_in_run(&repo.project, &place, "main", &same, now.as_deref(), &tests);
        let (named, starts) = crate::git::tests::starts::counted(&repo, look).await;
        assert_eq!(paths_of(named), Ok(vec!["notes.md".to_string()]));
        crate::git::tests::starts::made(&starts, &[("git read", 6)]);
        // Where another run came between but the run was sent back for nothing, one look is made as well.
        let none = counted(&mid, &run, &[]);
        let look = outside_in_run(&repo.project, &place, "main", &none, now.as_deref(), &tests);
        let (named, starts) = crate::git::tests::starts::counted(&repo, look).await;
        assert_eq!(paths_of(named), Ok(Vec::new()));
        crate::git::tests::starts::made(&starts, &[("git read", 6)]);
    }

    #[tokio::test]
    async fn a_project_that_names_no_tests_is_no_look_that_can_be_made() {
        let (repo, place) = started().await;
        commits(&place.dir, "crates/greeting/tests/names.rs", "#[test] fn greets() {}\n");
        let now = work_head(&place).await;
        let none = outside(&repo.project, &place, "main", None, now.as_deref(), &[]).await;
        assert!(matches!(&none, Err(why) if why.contains("[tests]")), "{none:?}");
    }

    #[tokio::test]
    async fn a_configuration_that_names_a_program_is_refused_before_the_look() {
        let (repo, place) = started().await;
        commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
        let (program, marked) = (repo.data.join("external"), repo.data.join("external-ran"));
        marking(&program, &marked);
        let program = program.display().to_string();
        run(&repo.project.repo, &["config", "diff.external", &program]);
        let refused = found(&repo, &place, None).await;
        assert!(
            matches!(&refused, Err(why) if why.contains("diff.external")),
            "{refused:?}"
        );
        assert!(!marked.exists(), "the external diff was run");
    }
}
