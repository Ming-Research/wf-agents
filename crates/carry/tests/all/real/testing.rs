//! A line that changes only the project's tests: its system prompt says so with the paths of the tests, a round whose
//! run changed a file that is none of them is sent back naming it, whether its return does the cell's work or asks for
//! calls, and once the run's change is all tests the work goes on. A round whose branch cannot be read as it ends
//! fails, and its work waits.

use std::time::Duration;

use decide::RunId;
use decide::run::{Failure, Unmet};
use engine::Event;
use service::Message;
use work::{Back, Given};

use crate::real::{FORMED_FILE, Fake, On, Real, ended, git_in};

/// The files outside the project's tests that the round was sent back for, each send-back naming the commit that holds
/// the run's version of a file the engine took back; none where the round was not sent back for only such files.
fn not_tests(given: Option<&Given>) -> Option<Vec<&str>> {
    let Some(Given::SentBack(found)) = given else {
        return None;
    };
    (found.iter())
        .map(|unmet| match unmet {
            Unmet::NotATest {
                path, agents: Some(_), ..
            } => Some(path.as_str()),
            _ => None,
        })
        .collect()
}

/// The file the fake's build commits beside the project's tests.
fn beside() -> Option<Vec<&'static str>> {
    Some(vec!["built.txt"])
}

#[tokio::test]
async fn a_build_on_a_line_of_tests_that_commits_beside_them_is_sent_back_until_its_run_changes_only_tests() {
    let fake = Fake {
        build_beside_tests: true,
        build_changes_guide: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    // The build's first return left its file beside the tests, and a protected one: it was sent back for both, as files
    // that are no tests only, so no reason was asked for the protected one.
    let guide = crate::real::PROJECT_FILES[0].0;
    assert_eq!(not_tests(kept.given.get(&(build, 2))), Some(vec![guide, "built.txt"]));
    assert_eq!(
        kept.given.get(&(build, 3)),
        None,
        "the run's second round changed only tests"
    );
    let calls = real.calls();
    let builds: Vec<_> = calls.iter().filter(|call| call.of("Build")).collect();
    assert_eq!(builds.len(), 2);
    let sent_back = "- `built.txt` is not one of the project's tests, which are the only files your line changes: the \
                     engine took back what this run changed in it. Your version is in commit `";
    assert!(builds[1].stdin.contains(sent_back), "{}", builds[1].stdin);
    // The file is taken back in a commit of the engine's with the lines of the item and the work, and the version the
    // run made of it is in the commit the send-back names (git's own reads of the branch are the oracle).
    let dir = real.place(work).dir;
    assert_eq!(git_in(&dir, &["ls-files", "built.txt"]), "");
    assert_eq!(git_in(&dir, &["diff", "--name-only", "main", "HEAD", "--", guide]), "");
    let taken_back = git_in(
        &dir,
        &["log", "-1", "--format=%B", "--grep=^Take back", "--", "built.txt"],
    );
    assert!(
        taken_back.contains("Item: ") && taken_back.contains("Work: "),
        "{taken_back}"
    );
    let agents = builds[1].stdin.split(sent_back).nth(1).expect("the commit is named");
    let agents = agents.split('`').next().expect("the commit is closed");
    assert!(!git_in(&dir, &["show", &format!("{agents}:built.txt")]).is_empty());
    // The line's agents are told the paths of the tests in their system prompt, and no lock command.
    let told = |text: &str| builds[0].args.iter().any(|arg| arg.contains(text));
    assert!(told(
        "Change only the project's tests, the files that `:(glob)crates/**/tests/**`, "
    ));
    assert!(!told("To update a lock file"));
}

// A return that asks for calls ends its run once taken, and the run entered for the results begins on the head it left:
// it is held to the tests as well, so that what it committed beside them is sent back before the call is made.
#[tokio::test]
async fn a_build_that_commits_beside_the_tests_and_then_asks_for_a_call_is_sent_back_before_the_call() {
    let fake = Fake {
        build_beside_tests: true,
        build_then_asks: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let runs: Vec<RunId> = (kept.records.started.iter())
        .filter(|started| started.cell.as_str() == "build")
        .map(|started| started.run)
        .collect();
    let [asked, results] = runs[..] else {
        panic!("the build ran twice: {runs:?}");
    };
    // The run that asked was sent back for the file, and its next round, which took it back, had its call made.
    assert_eq!(not_tests(kept.given.get(&(asked, 2))), beside());
    assert_eq!(kept.given.get(&(asked, 3)), None, "the round changed only tests");
    assert!(
        matches!(kept.given.get(&(results, 1)), Some(Given::Results(_))),
        "{:?}",
        kept.given.get(&(results, 1))
    );
    assert_eq!(
        kept.given.get(&(results, 2)),
        None,
        "the run entered for the results changed nothing"
    );
}

// While a run of the line of tests waits for the results of its call, another cell may commit to the work's branch,
// which no version of the head records: what it commits is none of the run entered for the results, which changed only
// tests. The call is made and its result not yet taken as the other cell's file is committed.
#[tokio::test]
async fn what_another_cell_commits_while_the_build_waits_for_its_call_is_none_of_the_runs_change() {
    let fake = Fake {
        build_beside_tests: true,
        build_then_asks: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let dir = real.place(work).dir;
    std::fs::write(dir.join("other.txt"), "Another cell's file.\n").expect("the file is written");
    git_in(&dir, &["add", "other.txt"]);
    let by = ["commit", "-q", "-m"];
    git_in(&dir, &[&by[..], &["Another cell's file"]].concat());
    // Until the work ends, or the run entered for the results is sent back, which is what the test looks for.
    let builds = |real: &Real| -> Vec<RunId> {
        (real.work(work).records.started.iter())
            .filter(|started| started.cell.as_str() == "build")
            .map(|started| started.run)
            .collect()
    };
    let sent_back = |real: &Real| {
        let kept = real.work(work);
        builds(real)
            .get(1)
            .is_some_and(|run| kept.given.contains_key(&(*run, 2)))
    };
    real.until(|real| ended(&real.decision(work)) || sent_back(real)).await;
    let kept = real.work(work);
    let runs = builds(&real);
    let [asked, results] = runs[..] else {
        panic!("the build ran twice: {runs:?}");
    };
    assert_eq!(not_tests(kept.given.get(&(asked, 2))), beside());
    assert_eq!(
        kept.given.get(&(asked, 3)),
        None,
        "the run that asked took its file back"
    );
    assert!(matches!(kept.given.get(&(results, 1)), Some(Given::Results(_))));
    assert_eq!(
        kept.given.get(&(results, 2)),
        None,
        "the run entered for the results changed nothing, and was not sent back for the other cell's file"
    );
    assert_eq!(
        kept.began_on.iter().filter(|b| b.run == results).count(),
        1,
        "kept once"
    );
}

// What a round of a line of tests changed is counted from the head of the work it began on, which the work keeps before
// the round's program is started: the carrier asks the loop to keep it and waits for the answer. While the loop has not
// answered, no program has been started; once it has taken the head, the program runs, and the run's second round
// reads the branch anew once the first one's file is taken back. Fails where the program is started before
// the carrier has the answer, or the head is not kept for each round. A moment is waited, nothing taken, for what must
// not happen; no other test holds the order of the two.
#[tokio::test]
async fn the_build_of_a_line_of_tests_is_not_started_before_the_work_has_kept_the_head_it_begins_on() {
    let fake = Fake {
        build_beside_tests: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    let asked = real.until_asked_to_keep_the_head_a_round_began_on().await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    // A call is there once the program has written its arguments, as it does first; its message only once it is whole.
    let started = |real: &Real| !real.calls().is_empty();
    assert!(!started(&real), "the program was started before the head was kept");
    assert!(
        real.work(work).began_on.is_empty(),
        "the head was kept without the loop taking it"
    );
    real.take(asked);
    real.until(|real| ended(&real.decision(work))).await;
    assert!(started(&real));
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let rounds: Vec<(usize, Option<String>)> = (kept.began_on.iter())
        .filter(|began| began.run == build)
        .map(|began| (began.round, began.head.clone()))
        .collect();
    assert_eq!(rounds.len(), 2, "{rounds:?}");
    assert_eq!(rounds.iter().map(|(round, _)| *round).collect::<Vec<_>>(), [1, 2]);
    // The second round begins on the branch as it stands once what the first committed beside the tests was taken back.
    let dir = real.place(work).dir;
    let taken_back = git_in(&dir, &["log", "-1", "--format=%H", "--grep=^Take back"]);
    assert_eq!(rounds[1].1, Some(taken_back));
}

// A round of a line of tests whose head the loop does not keep fails before its program is started, saying why, and its
// work waits: the round took nothing, and nothing it commits could be told from what was there. Fails where the refusal
// is passed over and the program is started, or the work goes on.
#[tokio::test]
async fn a_round_of_a_line_of_tests_whose_head_the_work_does_not_keep_fails_before_its_program_is_started() {
    let mut real = Real::open(On::Testing, Fake::default(), None, "true");
    let work = real.add().await;
    real.let_on(work);
    let Message::HappenedAndKept {
        event: Event::BeganOn { run, round, .. },
        kept: answer,
        ..
    } = real.until_asked_to_keep_the_head_a_round_began_on().await
    else {
        panic!("the head was not asked of the loop");
    };
    answer.send(false).expect("the carrier waits for the answer");
    let started = |real: &Real| !real.calls().is_empty();
    real.until(|real| real.failures == 1 || started(real)).await;
    assert!(!started(&real), "its program was started");
    let kept = real.work(work);
    let Some(Back::Failed { why, failure, .. }) = kept.back.get(&(run, round)).map(|b| &**b) else {
        panic!("the round did not fail: {:?}\n{}", kept.back, real.standing());
    };
    assert_eq!(*failure, Failure::Other);
    assert!(
        why.contains("the head of the work the round begins on could not be kept: "),
        "{why}"
    );
    assert!(kept.began_on.is_empty());
    assert!(decide::pause(&kept.records).is_some(), "the work waits");
}

// The design tree is no test of the project's, so a line that changes only the tests cannot put its forms right: a build
// that commits a decision out of its forms beside the tests is sent back for the files that are no tests, and for no
// fault of the tree's forms, which it could not mend. Well under a second alone, on the fake agent; it catches a look at
// the tree's forms made on a line of tests, which sends the build back for what only another line can do.
#[tokio::test]
async fn a_build_on_a_line_of_tests_that_commits_a_tree_out_of_its_forms_is_sent_back_for_no_fault_of_the_tree() {
    let fake = Fake {
        ill_formed_tree: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    let sent_back = |real: &Real| {
        let kept = real.work(work);
        (kept.records.started.iter())
            .filter(|started| started.cell.as_str() == "build")
            .any(|started| kept.given.contains_key(&(started.run, 2)))
    };
    real.until(sent_back).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    assert_eq!(
        not_tests(kept.given.get(&(build, 2))),
        Some(vec!["built.txt", FORMED_FILE])
    );
}

// Nothing after the round holds the line to its tests: a round whose branch cannot be read as it ends fails as a cause
// no other kind holds, saying why, and pauses its work, rather than its change being taken for tests.
#[tokio::test]
async fn a_round_of_a_line_of_tests_whose_branch_cannot_be_read_as_it_ends_fails_and_its_work_waits() {
    let fake = Fake {
        build_loses_its_branch: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let Some(Back::Failed { why, failure, .. }) = kept.back.get(&(build, 1)).map(|b| &**b) else {
        panic!("the build's round did not fail: {:?}", kept.back);
    };
    assert_eq!(*failure, Failure::Other);
    assert!(why.contains("the work's branch could not be read: "), "{why}");
    assert!(decide::pause(&kept.records).is_some(), "the work waits");
}

// What a failed round of the line committed beside the tests is taken back as it fails, and the next rounds are told. A
// file another cell then commits at the same path is that cell's: the run's next round, which commits only a test, is
// not sent back for it, and it stays as that cell made it (git's own reads of the branch are the oracle). Fails where
// the failed round's file is left, or the run is held to it after another cell committed it.
#[tokio::test]
async fn what_a_failed_round_of_a_line_of_tests_committed_is_taken_back_and_another_cells_later_file_is_not_the_runs() {
    let fake = Fake {
        build_fails_once_committed: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.failures == 1).await;
    let dir = real.place(work).dir;
    assert_eq!(git_in(&dir, &["ls-files", "built.txt"]), "");
    let other = commit_as_another_cell(&dir, "built.txt");
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    assert_eq!(kept.given.get(&(build, 3)), None, "{:?}", kept.given);
    assert_eq!(
        git_in(&dir, &["diff", "--name-only", &other, "HEAD", "--", "built.txt"]),
        ""
    );
    let calls = real.calls();
    let builds: Vec<_> = calls.iter().filter(|call| call.of("Build")).collect();
    assert!(
        builds[1]
            .stdin
            .contains("the engine took back what this run changed in it"),
        "{}",
        builds[1].stdin
    );
}

/// The commit the build's second call is told holds its version of `built.txt`, which the engine took back.
fn told_version(real: &Real) -> Option<String> {
    let calls = real.calls();
    let second = calls.iter().filter(|call| call.of("Build")).nth(1)?;
    let told = "`built.txt` is not one of the project's tests, which are the only files your line changes: the engine \
                took back what this run changed in it. Your version is in commit `";
    let after = second.stdin.split(told).nth(1)?;
    after.split('`').next().map(str::to_string)
}

// A restore that could not be made as a failed round ended, a merge being under way, is made before the next round of
// the line, with an edit of the file the round left uncommitted. The commit that round is told holds its version is to
// hold that edit (git's `show` of the file in that commit is the oracle). Fails where the round is told the commit kept
// as the restore was first owed, which does not hold the edit.
#[tokio::test]
async fn a_restore_made_late_tells_the_next_round_the_commit_that_holds_the_uncommitted_edit() {
    let fake = Fake {
        build_fails_once_committed: true,
        build_leaves_a_merge: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.failures == 1).await;
    let dir = real.place(work).dir;
    assert_eq!(taken_back(&real.work(work)), [(vec!["built.txt".to_string()], false)]);
    git_in(&dir, &["merge", "--abort"]);
    std::fs::write(dir.join("built.txt"), "An edit the round left uncommitted.\n").expect("the file is written");
    real.let_on(work);
    real.until(|real| told_version(real).is_some()).await;
    let version = told_version(&real).expect("the round is told");
    assert_eq!(
        git_in(&dir, &["show", &format!("{version}:built.txt")]),
        "An edit the round left uncommitted."
    );
}

// What a failed round changed cannot be looked for while the repository's configuration names a program git could run.
// Once a person has taken that out, the file is taken back before the line's next round, which is to be told so and
// where its version is, as after any failed round. Fails where the round is told nothing of the file taken back.
#[tokio::test]
async fn the_next_round_is_told_of_a_file_taken_back_once_it_could_be_looked_for() {
    let fake = Fake {
        build_fails_once_committed: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    // The plan's round, then the build's, whose repository is changed once its head is kept and before it ends.
    let asked = real.until_asked_to_keep_the_head_a_round_began_on().await;
    real.take(asked);
    let asked = real.until_asked_to_keep_the_head_a_round_began_on().await;
    git_in(&real.repo, &["config", "merge.fake.driver", "true"]);
    real.take(asked);
    real.until(|real| real.failures == 1).await;
    assert_eq!(
        taken_back(&real.work(work)),
        [(Vec::new(), false)],
        "{}",
        real.standing()
    );
    git_in(&real.repo, &["config", "--unset", "merge.fake.driver"]);
    real.let_on(work);
    real.until(|real| real.calls().iter().filter(|call| call.of("Build")).count() == 2)
        .await;
    let dir = real.place(work).dir;
    assert_eq!(git_in(&dir, &["ls-files", "built.txt"]), "");
    assert!(
        told_version(&real).is_some(),
        "{}",
        real.calls().last().expect("a call").stdin
    );
}

/// The files the engine was to take back for the work, each with whether it did.
fn taken_back(kept: &work::Work) -> Vec<(Vec<String>, bool)> {
    (kept.restores.iter())
        .map(|restore| {
            let files = restore.files.iter().map(|file| file.path.clone()).collect();
            let made = work::restores::outcome(kept, restore.at) == Some(&work::restores::Outcome::Made);
            (files, made)
        })
        .collect()
}

// A round that errs once its program has ended, before its branch is read, takes back what it committed beside the tests
// too: here the marks of its compactions cannot be read (git's own list of the worktree's files is the oracle). Fails
// where only a failure told once the branch was read takes anything back.
#[tokio::test]
async fn what_a_round_of_a_line_of_tests_committed_before_it_errs_with_its_branch_unread_is_taken_back() {
    let fake = Fake {
        build_fails_once_committed: true,
        build_breaks_once_committed: true,
        build_leaves_an_edit: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    let failed = |real: &Real| {
        (real.work(work).back.values()).find_map(|back| match &**back {
            Back::Failed { why, .. } => Some(why.clone()),
            _ => None,
        })
    };
    real.until(|real| failed(real).is_some()).await;
    let why = failed(&real).expect("the round failed");
    assert!(why.contains(".compacted"), "the round erred elsewhere: {why}");
    assert_eq!(taken_back(&real.work(work)), [(vec!["built.txt".to_string()], true)]);
    let dir = real.place(work).dir;
    assert_eq!(git_in(&dir, &["ls-files", "built.txt"]), "");
    // The edit of another file the round left uncommitted is kept as it was.
    assert_eq!(git_in(&dir, &["diff", "--name-only", "HEAD"]), "greeting.txt");
}

// A failed round's branch is not read in a repository whose configuration could run a program: finding the head of a
// branch that ends on a merge of main works the merge out, which runs its merge driver (git's own behaviour), so the
// driver leaving no file says that nothing did. The restore is kept as owed with no file, and the work waits, saying
// that the files could not be looked for. Fails where the look reads the branch before it refuses the configuration, or
// where nothing says that the look was not made.
#[tokio::test]
async fn a_failed_round_in_a_repository_that_could_run_a_program_runs_none() {
    let fake = Fake {
        build_fails_once_committed: true,
        build_configures_once_committed: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::TestingWords, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| decide::pause(&real.work(work).records).is_some())
        .await;
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    assert_eq!(taken_back(&kept), [(Vec::new(), false)]);
    let why = decide::pause(&kept.records).and_then(|pause| pause.why.clone());
    assert!(
        why.as_deref()
            .is_some_and(|why| why.contains("could not be looked for")),
        "{why:?}"
    );
    assert!(!real.repo.join(".git/driver-ran").exists(), "the merge driver ran");
    // Let on while the restore is owed, the work runs no program and waits again.
    let started = real.calls().len();
    real.let_on(work);
    real.until(|real| real.failures == 2).await;
    assert_eq!(real.calls().len(), started, "no program runs while a restore is owed");
    let waits = decide::pause(&real.work(work).records).and_then(|pause| pause.why.clone());
    assert!(
        (waits.as_deref()).is_some_and(|why| why.contains("could not be looked for") && !why.contains("did not keep")),
        "{waits:?}"
    );
    // An owner's message is still answered: with the restore owed and unmakeable, a merge being under way, the
    // reply-only round starts its program.
    git_in(&real.repo, &["config", "--unset", "merge.fake.driver"]);
    std::fs::remove_file(real.repo.join(".git/info/attributes")).expect("the attributes are removed");
    commit_as_another_cell(&real.repo, "story.txt");
    git_in(
        &real.place(work).dir,
        &["merge", "-q", "--no-commit", "--no-ff", "main"],
    );
    let say = service::Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Is the work waiting?".to_string(),
    };
    real.act(work, say);
    real.until(|real| real.calls().len() > started || real.failures > 2)
        .await;
    assert!(real.calls().len() > started, "{}", real.standing());
}

/// The `build` runs of the work, in the order they began.
fn build_runs(real: &Real, work: store::WorkNumber) -> Vec<RunId> {
    (real.work(work).records.started.iter())
        .filter(|started| started.cell.as_str() == "build")
        .map(|started| started.run)
        .collect()
}

/// Commits `file` in the worktree as a cell other than the line of tests does, and gives the commit's id as git says it.
fn commit_as_another_cell(dir: &std::path::Path, file: &str) -> String {
    std::fs::write(dir.join(file), "Another cell's file.\n").expect("the file is written");
    git_in(dir, &["add", file]);
    let by = ["commit", "-q", "-m"];
    git_in(dir, &[&by[..], &["Another cell's file"]].concat());
    git_in(dir, &["rev-parse", "HEAD"])
}

// The run entered for the results of a call that commits a file of its own beside the tests is sent back for that file
// and for no other: not for the file another cell committed while the call was awaited, which was already there as the
// run began (git's own list of the commit's files is the oracle: `results.txt` is the only file of the run's commit).
// The head the work keeps as that run began on is the commit the other cell made, as git's `rev-parse` of the worktree
// says as the commit is made: no version of the head the records hold names it, and it is not the branch's as the run
// ended, the run's own file being committed after it. Fails where the count begins on the records' latest head (the
// other cell's file is named as well), where it begins after the run's own file (that is missed), and where the head
// kept is any other.
#[tokio::test]
async fn the_run_entered_for_the_results_is_sent_back_for_its_own_file_and_not_for_one_another_cell_committed() {
    let fake = Fake {
        build_beside_tests: true,
        build_then_asks: true,
        results_beside_tests: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let dir = real.place(work).dir;
    let other = commit_as_another_cell(&dir, "other.txt");
    let sent_back = |real: &Real| {
        let kept = real.work(work);
        build_runs(real, work)
            .get(1)
            .is_some_and(|run| kept.given.contains_key(&(*run, 2)))
    };
    real.until(|real| sent_back(real) || ended(&real.decision(work))).await;
    let kept = real.work(work);
    let runs = build_runs(&real, work);
    let [asked, results] = runs[..] else {
        panic!("the build ran twice: {runs:?}");
    };
    assert!(matches!(kept.given.get(&(results, 1)), Some(Given::Results(_))));
    assert_eq!(not_tests(kept.given.get(&(results, 2))), Some(vec!["results.txt"]));
    let began = |run: RunId| -> Vec<(usize, Option<String>)> {
        (kept.began_on.iter())
            .filter(|b| b.run == run)
            .map(|b| (b.round, b.head.clone()))
            .collect()
    };
    assert_eq!(began(results).first(), Some(&(1, Some(other.clone()))));
    // The run that asked began before the other cell's commit was made, on none of its rounds.
    let first = began(asked);
    assert!(!first.is_empty());
    assert!(
        first.iter().all(|(_, head)| head.as_deref() != Some(other.as_str())),
        "{first:?}"
    );
}

// A work cancelled while a round of the line runs keeps what the round committed: nothing is taken back and nothing is
// kept of it (git's own list of the branch's files is the oracle). Fails where the stop takes the cancelled work's
// files back.
#[tokio::test]
async fn a_round_of_a_line_of_tests_stopped_by_a_cancel_is_left_as_it_is() {
    let fake = Fake {
        build_sleeps_once_committed: 30,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    let branch = |real: &Real| real.place(work).reference();
    let committed = |real: &Real| {
        let said = std::process::Command::new("git")
            .arg("-C")
            .arg(&real.repo)
            .args(["ls-tree", "-r", "--name-only", &branch(real), "design/built.md"])
            .output()
            .expect("git runs");
        said.stdout == b"design/built.md\n"
    };
    // The plan's round and then the build's each begin once the work has kept the head it begins on.
    for _ in 0..2 {
        let asked = real.until_asked_to_keep_the_head_a_round_began_on().await;
        real.take(asked);
    }
    real.wait(committed).await;
    let build = real.run_of(work, "build");
    real.act(work, service::Act::Cancel { why: None });
    real.until(|real| real.ended_rounds(work, build)).await;
    assert!(real.work(work).restores.is_empty());
    assert!(committed(&real), "the cancelled round's file was taken back");
}

// Let on while a restore is owed, with a new request making a cell before the build due first, the work starts no
// program for that cell either. Fails where only the cell whose round owes the restore is held.
#[tokio::test]
async fn no_cell_due_first_runs_a_program_while_a_restore_is_owed() {
    let fake = Fake {
        build_fails_once_committed: true,
        build_configures_once_committed: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.failures == 1).await;
    let started = real.calls().len();
    let request = service::Act::Write {
        block: "request".into(),
        content: "Greet the user again, please.".to_string(),
        value: None,
        why: None,
    };
    real.act(work, request);
    real.let_on(work);
    real.until(|real| real.failures == 2).await;
    let kept = real.work(work);
    let last = (kept.records.started.iter()).last().map(|s| s.cell.as_str());
    assert_eq!(last, Some("plan"));
    assert_eq!(real.calls().len(), started, "no program runs while a restore is owed");
}
