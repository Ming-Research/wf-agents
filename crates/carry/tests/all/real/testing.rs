//! A line that changes only the project's tests: its system prompt says so with the paths of the tests, a round whose
//! run changed a file that is none of them is sent back naming it, whether its return does the cell's work or asks for
//! calls, and once the run's change is all tests the work goes on. A round whose branch cannot be read as it ends
//! fails, and its work waits.

use decide::RunId;
use decide::run::{Failure, Unmet};
use service::Act;
use work::{Back, Given};

use crate::real::{FORMED_FILE, Fake, On, Real, ended, git_in};

/// The file the fake's build commits beside the project's tests, as the send-back names it.
fn beside() -> Unmet {
    Unmet::NotATest {
        path: "built.txt".to_string(),
    }
}

#[tokio::test]
async fn a_build_on_a_line_of_tests_that_commits_beside_them_is_sent_back_until_its_run_changes_only_tests() {
    let fake = Fake {
        build_beside_tests: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Testing, fake, None, "true");
    let work = real.add().await;
    real.act(work, Act::Resume);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    // The build's first return left its file beside the tests: it was sent back for it, naming the file.
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![beside()])));
    assert_eq!(
        kept.given.get(&(build, 3)),
        None,
        "the run's second round changed only tests"
    );
    let calls = real.calls();
    let builds: Vec<_> = calls.iter().filter(|call| call.of("Build")).collect();
    assert_eq!(builds.len(), 2);
    let sent_back = "- `built.txt` is not one of the project's tests, which are the only files your line changes: take \
                     back what this run changed in it.";
    assert!(builds[1].stdin.contains(sent_back), "{}", builds[1].stdin);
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
    real.act(work, Act::Resume);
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
    assert_eq!(kept.given.get(&(asked, 2)), Some(&Given::SentBack(vec![beside()])));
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
    real.act(work, Act::Resume);
    real.until(|real| !real.work(work).records.called.is_empty()).await;
    let dir = real.place(work).dir;
    std::fs::write(dir.join("other.txt"), "Another cell's file.\n").expect("the file is written");
    git_in(&dir, &["add", "other.txt"]);
    let by = [
        "-c",
        "user.name=Other",
        "-c",
        "user.email=other@example.com",
        "commit",
        "-q",
        "-m",
    ];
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
    assert_eq!(kept.given.get(&(asked, 2)), Some(&Given::SentBack(vec![beside()])));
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
    real.act(work, Act::Resume);
    let sent_back = |real: &Real| {
        let kept = real.work(work);
        (kept.records.started.iter())
            .filter(|started| started.cell.as_str() == "build")
            .any(|started| kept.given.contains_key(&(started.run, 2)))
    };
    real.until(sent_back).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let not_tests = [
        Unmet::NotATest {
            path: "built.txt".to_string(),
        },
        Unmet::NotATest {
            path: FORMED_FILE.to_string(),
        },
    ];
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(not_tests.to_vec())));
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
    real.act(work, Act::Resume);
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let Some(Back::Failed { why, failure, .. }) = kept.back.get(&(build, 1)) else {
        panic!("the build's round did not fail: {:?}", kept.back);
    };
    assert_eq!(*failure, Failure::Other);
    assert!(why.contains("the work's branch could not be read: "), "{why}");
    assert!(decide::pause(&kept.records).is_some(), "the work waits");
}
