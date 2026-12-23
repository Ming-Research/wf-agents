//! The tests the runs of a nightly workflow that lists the project's tests ran, which the watch reads from the run's
//! artifact: the list of a whole run, with each test's seconds and machine; each run read once and only the newest ended
//! one; a run that is not whole left out; and what cannot be read said by the reading of the workflow.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use service::{Clock, TokioClock};
use store::{Listed, ListedOutcome, NightlyList, NightlyRead, NightlyState};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use work::Time;

use super::super::api::Past;
use super::super::nightly::Keeping;
use super::fast::{job, measuring};
use super::nightly_starts::MemoryStarts;
use super::*;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;
const NIGHT: u64 = 1_795_000_000_000;

/// A run of the workflow that ended `how` an hour after it began, on the night this many days before `NIGHT`.
fn run_of(id: u64, how: &str, days_before: u64) -> Past {
    let started = NIGHT - days_before * DAY;
    Past {
        id,
        url: format!("https://github.example/actions/runs/{id}"),
        commit: format!("commit-{id}"),
        completed: true,
        conclusion: Some(how.to_string()),
        started,
        ended: Some(started + HOUR),
    }
}

/// A host whose project declares the workflows named, the first of which lists the project's tests, and the runner
/// `14900k`.
fn declaring(workflows: &'static [&'static str]) -> impl FnOnce(&mut Config) {
    move |config| {
        measuring(config);
        config.ci.as_mut().expect("the tests' project has CI").nightly = Some(flow::agents::CiNightly {
            workflows: workflows.iter().map(|w| w.to_string()).collect(),
            results: "test-results".to_string(),
            step_seconds: Vec::new(),
            tests: vec![workflows[0].to_string()],
            start_every: std::collections::BTreeMap::new(),
        });
    }
}

/// The job that ran the tests, on the runner of the project's own.
fn testing_job(id: u64, outcome: Outcome) -> Check {
    Check {
        labels: vec!["self-hosted".to_string(), "14900k".to_string()],
        ..job("test", outcome, id)
    }
}

/// The files of an artifact: the JUnit of the job `test`.
fn results(xml: &str) -> Vec<(String, Vec<u8>)> {
    vec![("test.xml".to_string(), xml.as_bytes().to_vec())]
}

const WHOLE: &str = r#"<testsuites><testsuite name="carry::all"><testcase name="a" time="0.5"/><testcase name="b" time="1.25"/><testcase name="c"><skipped/></testcase></testsuite></testsuites>"#;

/// What the watch of the project said: the readings of the workflows and the lists of tests of their runs.
struct Watched {
    running: tokio::task::JoinHandle<()>,
    reads: UnboundedReceiver<NightlyRead>,
    lists: UnboundedReceiver<NightlyList>,
}

/// The watch of the project `wf`, told each run whose list is kept, with its workflow.
fn watching(hub: &Hub, kept: &[(&str, u64)]) -> Watched {
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    let nightly = GitHub::nightly(&hub.host, "wf", clock, NIGHTLY_EVERY);
    let (said, reads) = unbounded_channel();
    let (lists_said, lists) = unbounded_channel();
    let mut held: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for (workflow, run) in kept {
        held.entry(workflow.to_string()).or_default().insert(*run);
    }
    on_main_without_schedule(hub);
    let running = tokio::spawn(holding_the_clock(nightly.run_reading(
        move |read| {
            let _ = said.send(read);
        },
        Keeping::new(BTreeMap::new(), |_| {}),
        Keeping::new(held, move |list| {
            let _ = lists_said.send(list);
        }),
        Arc::new(MemoryStarts::default()),
    )));
    Watched { running, reads, lists }
}

fn listed(name: &str, outcome: ListedOutcome, millis: Option<u64>) -> Listed {
    Listed {
        unit: "carry::all".to_string(),
        name: name.to_string(),
        outcome,
        millis,
        machine: Some("14900k".to_string()),
    }
}

// The run that passed, with two tests that ran and a third that was skipped (a test main has all the same), is read once:
// the list says the project, the workflow, the run, the commit it ran on, when it began, and for each test what it came
// to, its seconds and the machine of the job that ran it. At the next readings the run is not read again. Fails where a
// test, a time, a machine or the run's own words are lost or made up, the skipped test is left out, or the run is read
// twice. Milliseconds.
#[tokio::test(start_paused = true)]
async fn the_tests_a_whole_run_ran_are_listed_once_with_their_seconds_and_machines() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github().scheduled(
        "nightly.yml",
        "main",
        run_of(7, "success", 0),
        vec![testing_job(31, Outcome::Passed)],
        Some(("test-results", results(WHOLE))),
    );
    let mut watched = watching(&hub, &[]);
    watched.reads.recv().await.unwrap();
    let list = watched.lists.recv().await.expect("the list of the run was said");
    assert_eq!(
        list,
        NightlyList {
            project: "wf".to_string(),
            workflow: "nightly.yml".to_string(),
            run: 7,
            head: "commit-7".to_string(),
            run_at: Some(NIGHT),
            tests: vec![
                listed("a", ListedOutcome::Passed, Some(500)),
                listed("b", ListedOutcome::Passed, Some(1_250)),
                listed("c", ListedOutcome::Skipped, None),
            ],
        }
    );
    for _ in 0..2 {
        tokio::time::advance(NIGHTLY_EVERY).await;
        watched.reads.recv().await.unwrap();
        assert!(watched.lists.try_recv().is_err(), "the run is read once");
    }
    let artifacts = (hub.github().calls().iter())
        .filter(|call| **call == "artifact")
        .count();
    assert_eq!(artifacts, 1, "the artifact of the run was fetched once");
    watched.running.abort();
}

// A run that failed on tests alone is whole: its failed tests are listed as not passed. Fails where such a run is left out
// or its failed test is listed as passed.
#[tokio::test(start_paused = true)]
async fn a_run_that_failed_on_tests_alone_is_listed_with_its_failed_tests_not_passed() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    let xml = r#"<testsuites><testsuite name="carry::all"><testcase name="a" time="0.5"/><testcase name="b" time="2"><failure message="no"/></testcase></testsuite></testsuites>"#;
    hub.github().scheduled(
        "nightly.yml",
        "main",
        run_of(8, "failure", 0),
        vec![testing_job(31, Outcome::Failed("failure".into()))],
        Some(("test-results", results(xml))),
    );
    let mut watched = watching(&hub, &[]);
    watched.reads.recv().await.unwrap();
    let list = watched.lists.recv().await.expect("the list of the run was said");
    assert_eq!(
        list.tests,
        [
            listed("a", ListedOutcome::Passed, Some(500)),
            listed("b", ListedOutcome::Failed, Some(2_000))
        ]
    );
    watched.running.abort();
}

// A run that failed with a unit not built, with a job red that no test of its own explains, or with a job cancelled
// before it left results, is not a whole list: its tests are not those of main. Nothing of it is kept, and it is not read
// again at the next reading. Fails where any of these runs gives a list.
#[tokio::test(start_paused = true)]
async fn a_run_that_failed_with_a_unit_not_built_or_a_job_no_test_explains_is_not_listed() {
    let unbuilt = r#"<testsuites><testsuite name="soak"><error message="could not compile">error[E0432]: unresolved import</error></testsuite><testsuite name="io"><testcase name="t"/></testsuite></testsuites>"#;
    let unexplained = r#"<testsuites><testsuite name="io"><testcase name="t"/></testsuite></testsuites>"#;
    let failing = r#"<testsuites><testsuite name="io"><testcase name="t"><failure message="no"/></testcase></testsuite></testsuites>"#;
    for (xml, jobs) in [
        (
            failing,
            vec![
                testing_job(31, Outcome::Failed("failure".into())),
                job("soak", Outcome::Broken("cancelled".into()), 32),
            ],
        ),
        (unbuilt, vec![testing_job(31, Outcome::Failed("failure".into()))]),
        (
            unexplained,
            vec![
                testing_job(31, Outcome::Passed),
                job("lint", Outcome::Failed("failure".into()), 32),
            ],
        ),
    ] {
        let hub = Hub::new().with(declaring(&["nightly.yml"]));
        hub.github().scheduled(
            "nightly.yml",
            "main",
            run_of(9, "failure", 0),
            jobs,
            Some(("test-results", results(xml))),
        );
        let mut watched = watching(&hub, &[]);
        watched.reads.recv().await.unwrap();
        assert!(watched.lists.try_recv().is_err(), "no list of a run that is not whole");
        tokio::time::advance(NIGHTLY_EVERY).await;
        watched.reads.recv().await.unwrap();
        let artifacts = (hub.github().calls().iter())
            .filter(|call| **call == "artifact")
            .count();
        assert!(artifacts <= 2, "the run is not read at every reading: {artifacts}");
        watched.running.abort();
    }
}

// A workflow the declaration does not say lists the project's tests, such as one that times a build and reports each
// measure as a test case, has none of its runs listed; the one it does say is. Fails where the measuring workflow's cases
// are listed as tests.
#[tokio::test(start_paused = true)]
async fn only_the_workflows_the_declaration_says_list_the_projects_tests_have_their_runs_listed() {
    let hub = Hub::new().with(declaring(&["nightly.yml", "whole-rebuild.yml"]));
    hub.github().scheduled(
        "whole-rebuild.yml",
        "main",
        run_of(3, "success", 0),
        vec![testing_job(41, Outcome::Passed)],
        Some((
            "test-results",
            results(r#"<testsuites><testsuite name="whole-rebuild"><testcase name="whole rebuild of abc"/></testsuite></testsuites>"#),
        )),
    );
    hub.github().scheduled(
        "nightly.yml",
        "main",
        run_of(7, "success", 0),
        vec![testing_job(31, Outcome::Passed)],
        Some(("test-results", results(WHOLE))),
    );
    let mut watched = watching(&hub, &[]);
    watched.reads.recv().await.unwrap();
    watched.reads.recv().await.unwrap();
    let list = watched.lists.recv().await.expect("the list of the run was said");
    assert_eq!((list.workflow.as_str(), list.run), ("nightly.yml", 7));
    assert!(
        watched.lists.try_recv().is_err(),
        "the whole rebuild's cases are no tests"
    );
    watched.running.abort();
}

// Of the runs that ended only the newest is read, and a run whose list the store holds is not: the list that tells which
// tests main has is the newest's. Fails where an older run's list is said, or where a run the store holds is fetched.
#[tokio::test(start_paused = true)]
async fn only_the_newest_ended_run_is_read_and_one_the_store_holds_the_list_of_is_not() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    for (id, days) in [(5, 2), (6, 1), (7, 0)] {
        hub.github().scheduled(
            "nightly.yml",
            "main",
            run_of(id, "success", days),
            vec![testing_job(30 + id, Outcome::Passed)],
            Some(("test-results", results(WHOLE))),
        );
    }
    let mut watched = watching(&hub, &[]);
    watched.reads.recv().await.unwrap();
    let list = watched.lists.recv().await.expect("the list of the newest run was said");
    assert_eq!(list.run, 7);
    assert!(watched.lists.try_recv().is_err(), "the older runs are not read");
    watched.running.abort();

    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github().scheduled(
        "nightly.yml",
        "main",
        run_of(7, "success", 0),
        vec![testing_job(37, Outcome::Passed)],
        Some(("test-results", results(WHOLE))),
    );
    let mut watched = watching(&hub, &[("nightly.yml", 7)]);
    watched.reads.recv().await.unwrap();
    assert!(watched.lists.try_recv().is_err(), "the store holds the run's list");
    assert_eq!(
        (hub.github().calls().iter())
            .filter(|call| **call == "artifact")
            .count(),
        0
    );
    watched.running.abort();
}

// A run that passed whose artifact is not there, or holds no JUnit the engine reads, is said by the reading of the
// workflow as one that cannot be read, with why; it is not a list of no tests. Fails where the reading says the workflow
// passed, or a list is said.
#[tokio::test(start_paused = true)]
async fn a_passed_run_whose_tests_cannot_be_read_makes_the_reading_say_so_and_gives_no_list() {
    for (artifact, why) in [
        (None, "RUN-ARTIFACT-MISSING test-results"),
        (
            Some(("test-results", vec![("notes.txt".to_string(), b"x".to_vec())])),
            "it holds no JUnit file",
        ),
    ] {
        let hub = Hub::new().with(declaring(&["nightly.yml"]));
        hub.github().scheduled(
            "nightly.yml",
            "main",
            run_of(7, "success", 0),
            vec![testing_job(31, Outcome::Passed)],
            artifact,
        );
        let mut watched = watching(&hub, &[]);
        let read = watched.reads.recv().await.unwrap();
        assert_eq!(read.state, NightlyState::Unreadable);
        assert!(
            read.why.as_deref().is_some_and(|said| said.contains(why)),
            "{:?} should say {why}",
            read.why
        );
        assert!(watched.lists.try_recv().is_err());
        watched.running.abort();
    }
}

// A job of a failed run that was cancelled after it left its results says which tests it ran, so the list of the run is
// whole all the same. Reference: the acceptance of the item, "a cancelled job that left no results".
#[tokio::test(start_paused = true)]
async fn a_failed_run_whose_cancelled_job_left_results_is_listed() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    let xml = r#"<testsuites><testsuite name="carry::all"><testcase name="a" time="0.5"><failure message="no"/></testcase></testsuite></testsuites>"#;
    hub.github().scheduled(
        "nightly.yml",
        "main",
        run_of(8, "failure", 0),
        vec![testing_job(31, Outcome::Broken("cancelled".into()))],
        Some(("test-results", results(xml))),
    );
    let mut watched = watching(&hub, &[]);
    watched.reads.recv().await.unwrap();
    let list = watched.lists.recv().await.expect("the list of the run was said");
    assert_eq!(list.tests, [listed("a", ListedOutcome::Failed, Some(500))]);
    watched.running.abort();
}
