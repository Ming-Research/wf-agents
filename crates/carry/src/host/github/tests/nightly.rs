//! The nightly workflows of a project, read from GitHub: what the latest runs of a workflow on main come to, judged by
//! the runs alone; and the watch that reads each workflow as it starts and every hour, reads why a run that failed
//! failed once, says what it could not read, and runs nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use service::{Clock, TokioClock};
use store::{NightlyFound, NightlyRead, NightlyState, NightlyTest, NightlyTests, NightlyUnbuilt};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use work::Time;

use super::super::api::Past;
use super::super::nightly::{Due, Seen, Verdict, classify, settle};
use super::super::schedule::utc_minute;
use super::fast::{CLIPPY_STEP, clippy_log, job, junit, long_step_log};
use super::*;
use crate::git::tests::history;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

/// The time the tests' runs are counted from, in milliseconds since 1970: some night in 2026.
const NIGHT: u64 = 1_795_000_000_000;

/// A run of a workflow: its number, how it ended (`None` for one still going), when it began, and, where it ended,
/// when.
fn past(id: u64, conclusion: Option<&str>, started: u64, ended: Option<u64>) -> Past {
    Past {
        id,
        url: format!("https://github.example/actions/runs/{id}"),
        commit: format!("commit-{id}"),
        completed: conclusion.is_some(),
        conclusion: conclusion.map(str::to_string),
        started,
        ended,
    }
}

/// A run that ended `how` an hour after it began, on the night this many days before `NIGHT`.
fn nightly_run(id: u64, how: &str, days_before: u64) -> Past {
    let started = NIGHT - days_before * DAY;
    past(id, Some(how), started, Some(started + HOUR))
}

fn state(runs: &[Past], days_after: u64) -> Verdict {
    classify(runs, NIGHT + days_after * DAY, "main", None)
}

// A workflow that never ran on main is not a workflow that passed: nothing is known of it, said as it has not run, with
// no run to point to.
#[test]
fn a_workflow_with_no_run_on_main_has_not_run_and_is_not_taken_for_passed() {
    let said = state(&[], 0);
    assert_eq!(said.state, NightlyState::NotRun);
    assert_eq!(said.run, None);
    assert_eq!(said.why.as_deref(), Some("it has no run on main"));
}

// The first run is still going: it has judged nothing, so the workflow is not known to pass, and is said so until the
// run ends; a workflow with an earlier run that passed is passed while its next run goes.
#[test]
fn a_workflow_whose_runs_have_none_ended_has_not_run_but_one_that_passed_before_stays_passed_while_the_next_goes() {
    let going = past(3, None, NIGHT, None);
    let said = state(std::slice::from_ref(&going), 0);
    assert_eq!(said.state, NightlyState::NotRun);
    assert_eq!(said.run, Some(going.clone()));
    assert_eq!(said.why.as_deref(), Some("none of its runs on main has ended yet"));
    let earlier = [nightly_run(1, "success", 2), nightly_run(2, "success", 1), going];
    let said = state(&earlier, 0);
    assert_eq!(said.state, NightlyState::Passed);
    assert_eq!(said.run.map(|run| run.id), Some(2), "it rests on the run that passed");
}

// What a run that failed, timed out or could not start says is a failure: red, whatever ran after it and judged nothing,
// since a cancelled run does not say that what failed was mended.
#[test]
fn a_run_that_failed_makes_the_workflow_failed_even_where_runs_after_it_judged_nothing() {
    for how in ["failure", "timed_out", "startup_failure"] {
        let runs = [
            nightly_run(1, "success", 3),
            nightly_run(2, how, 2),
            nightly_run(3, "cancelled", 1),
            nightly_run(4, "skipped", 0),
        ];
        let said = state(&runs, 0);
        assert_eq!(said.state, NightlyState::Failed, "{how}");
        assert_eq!(said.run.map(|run| run.id), Some(2), "{how}: the run that failed");
        assert_eq!(said.why, None, "{how}");
    }
}

// A run that passed does not make the workflow pass where the runs after it were cancelled, skipped or neutral: nothing
// of the code now is known, and the workflow is not taken for green; each way the runs ended is said once.
#[test]
fn a_pass_followed_by_runs_that_judged_nothing_is_not_passed_and_says_how_they_ended() {
    let runs = [
        nightly_run(1, "success", 3),
        nightly_run(2, "cancelled", 2),
        nightly_run(3, "cancelled", 1),
        nightly_run(4, "neutral", 0),
    ];
    let said = state(&runs, 0);
    assert_eq!(said.state, NightlyState::NotRun);
    assert_eq!(said.run.map(|run| run.id), Some(4), "the latest run, of any kind");
    assert_eq!(
        said.why.as_deref(),
        Some("its latest runs on main did not judge the code (neutral, cancelled), and the run before them passed"),
        "each way they ended is said once, the latest first"
    );
    let only_those = [nightly_run(5, "cancelled", 1), nightly_run(6, "skipped", 0)];
    let said = state(&only_those, 0);
    assert_eq!(said.state, NightlyState::NotRun);
    assert_eq!(
        said.why.as_deref(),
        Some("its latest runs on main did not judge the code (skipped, cancelled)")
    );
}

// A workflow that has run every day is late when its latest run began longer ago than the longest gap between its
// recent runs, by its own history and no fixed time; the same history is on time at the gap's end, and says no more than
// the gap whatever the hour, so that the words do not change from one reading to the next.
#[test]
fn a_workflow_is_late_when_its_latest_run_began_longer_ago_than_the_longest_gap_between_its_recent_runs() {
    let daily = [
        nightly_run(1, "success", 4),
        nightly_run(2, "success", 3),
        nightly_run(3, "success", 2),
        nightly_run(4, "success", 1),
        nightly_run(5, "success", 0),
    ];
    assert_eq!(state(&daily, 0).state, NightlyState::Passed);
    let on_time = classify(&daily, NIGHT + DAY, "main", None);
    assert_eq!(
        on_time.state,
        NightlyState::Passed,
        "a day after the latest run, as the gaps are"
    );
    let late = classify(&daily, NIGHT + DAY + HOUR, "main", None);
    assert_eq!(late.state, NightlyState::NotRun);
    assert_eq!(late.run.as_ref().map(|run| run.id), Some(5), "the latest run");
    let later = classify(&daily, NIGHT + 3 * DAY, "main", None);
    assert_eq!(later.why, late.why, "the words do not change as the hours pass");
    assert_eq!(
        late.why.as_deref(),
        Some("its latest run began longer ago than the longest gap between its recent runs, 1d")
    );
}

// A workflow that does not run at the weekend has a gap of three days in its history, which it is allowed: two days
// after a Friday's run is not late, four are.
#[test]
fn a_gap_the_history_holds_is_allowed_again() {
    let week = [
        nightly_run(1, "success", 7),
        nightly_run(2, "success", 6),
        nightly_run(3, "success", 5),
        nightly_run(4, "success", 2),
        nightly_run(5, "success", 1),
        nightly_run(6, "success", 0),
    ];
    assert_eq!(state(&week, 2).state, NightlyState::Passed);
    assert_eq!(state(&week, 3).state, NightlyState::Passed);
    assert_eq!(state(&week, 4).state, NightlyState::NotRun);
}

// With one run there is no gap to tell by: a workflow that ran once and passed has a pace nobody knows, which is neither
// passed nor late; one that ran once and failed is failed. Two runs that began in the same second say nothing of a
// pace either.
#[test]
fn a_workflow_that_ran_once_has_no_pace_to_judge_by_and_one_that_failed_once_is_failed() {
    let once = [nightly_run(1, "success", 0)];
    let said = state(&once, 30);
    assert_eq!(said.state, NightlyState::CadenceUnknown);
    assert_eq!(said.run.map(|run| run.id), Some(1));
    assert_eq!(state(&[nightly_run(1, "failure", 0)], 30).state, NightlyState::Failed);
    let together = [nightly_run(1, "success", 0), nightly_run(2, "success", 0)];
    assert_eq!(state(&together, 30).state, NightlyState::CadenceUnknown);
}

// A run that ended with a conclusion GitHub does not give, or none, judged nothing; it never passes.
#[test]
fn a_run_that_ended_without_a_conclusion_or_with_one_not_known_judged_nothing() {
    let mut unsaid = nightly_run(1, "success", 0);
    unsaid.conclusion = None;
    let said = state(&[unsaid], 0);
    assert_eq!(said.state, NightlyState::NotRun);
    let said = state(&[nightly_run(2, "something_new", 0)], 0);
    assert_eq!(said.state, NightlyState::NotRun);
    assert!(said.why.unwrap().contains("something_new"));
}

// How the runs are listed is no matter: the run of the highest number is the latest.
#[test]
fn the_latest_run_is_the_one_of_the_highest_number_in_whatever_order_github_lists_them() {
    let runs = [
        nightly_run(2, "failure", 1),
        nightly_run(3, "success", 0),
        nightly_run(1, "success", 2),
    ];
    let said = state(&runs, 0);
    assert_eq!(said.state, NightlyState::Passed);
    assert_eq!(said.run.map(|run| run.id), Some(3));
}

/// A host that declares these nightly workflows, which uploads their results in `test-results`.
fn declaring(workflows: &[&str]) -> impl FnOnce(&mut Config) {
    let workflows: Vec<String> = workflows.iter().map(|w| w.to_string()).collect();
    move |config| {
        config.ci.as_mut().expect("the tests' project has CI").nightly = Some(flow::agents::CiNightly {
            workflows,
            results: "test-results".to_string(),
            step_seconds: Vec::new(),
            tests: Vec::new(),
            start_every: std::collections::BTreeMap::new(),
        });
    }
}

/// The watch of the project `wf`, reading by a clock that tells the time the runtime's paused clock makes pass, from
/// `NIGHT`; and what it says, as it says it.
fn watching(hub: &Hub) -> (tokio::task::JoinHandle<()>, UnboundedReceiver<NightlyRead>) {
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    let nightly = GitHub::nightly(&hub.host, "wf", clock, NIGHTLY_EVERY);
    let (said, readings) = unbounded_channel();
    on_main_without_schedule(hub);
    let running = tokio::spawn(holding_the_clock(nightly.run(move |read| {
        let _ = said.send(read);
    })));
    (running, readings)
}

/// How many requests the host made to GitHub, by what they were for: of the latest runs, of a log, of the runners, and
/// anything else.
fn latest_asked(hub: &Hub) -> usize {
    (hub.github().asked().iter())
        .filter(|asked| matches!(asked, Asked::Latest { .. }))
        .count()
}

// A project that declares no nightly workflow is watched for none; one that declares them is watched on the workflows
// it names, and the watch gives the names for the loop to show.
#[tokio::test]
async fn a_project_that_declares_no_nightly_workflow_is_watched_for_none() {
    let hub = Hub::new();
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    assert!(
        GitHub::nightly(&hub.host, "wf", clock.clone(), NIGHTLY_EVERY)
            .workflows
            .is_empty()
    );
    let hub = Hub::new().with(declaring(&["nightly.yml", "soak.yml"]));
    let nightly = GitHub::nightly(&hub.host, "wf", clock, NIGHTLY_EVERY);
    assert_eq!(nightly.workflows, ["nightly.yml", "soak.yml"]);
}

// A project whose declaration names no nightly workflow as the engine starts, and names one after main's declaration is
// read again, is watched from the next reading on: the watch reads the workflows the declaration names at each reading,
// and none before.
#[tokio::test(start_paused = true)]
async fn a_nightly_workflow_a_later_declaration_names_is_read_from_the_next_reading() {
    let hub = Hub::new();
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 2), Vec::new(), None);
    let (running, mut readings) = watching(&hub);
    tokio::time::advance(NIGHTLY_EVERY / 2).await;
    assert!(
        readings.try_recv().is_err(),
        "a project that names none is read of nothing"
    );
    assert_eq!(latest_asked(&hub), 0);
    let mut given = (*hub.host.given_cell().get()).clone();
    given.ci.as_mut().expect("a declaration").nightly = Some(flow::agents::CiNightly {
        workflows: vec!["nightly.yml".to_string()],
        results: "test-results".to_string(),
        step_seconds: Vec::new(),
        tests: Vec::new(),
        start_every: std::collections::BTreeMap::new(),
    });
    hub.host.given_cell().set(given);
    on_main_without_schedule(&hub);
    // The clock is stopped, so the wait for the next reading costs no time.
    tokio::time::advance(NIGHTLY_EVERY).await;
    let read = readings.recv().await.expect("the watch is running");
    assert_eq!((read.project.as_str(), read.workflow.as_str()), ("wf", "nightly.yml"));
    running.abort();
}

// The watch reads each workflow once as it starts and then once an hour, never sooner: one request for the runs each
// reading, of which GitHub counts only those that find the runs changed. A reading that finds the workflow late also asks
// its state, and none of the requests runs a workflow.
#[tokio::test(start_paused = true)]
async fn the_watch_reads_as_it_starts_and_once_an_hour_and_never_runs_a_workflow() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 2), Vec::new(), None);
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(2, "success", 1), Vec::new(), None);
    let (running, mut readings) = watching(&hub);
    let first = readings.recv().await.expect("it reads as it starts");
    assert_eq!((first.project.as_str(), first.workflow.as_str()), ("wf", "nightly.yml"));
    assert_eq!(first.state, NightlyState::Passed);
    assert_eq!(first.run.as_ref().map(|run| run.id), Some(2));
    assert_eq!(first.read_at, Time(NIGHT));
    assert_eq!(latest_asked(&hub), 1);
    tokio::time::advance(Duration::from_secs(59 * 60)).await;
    tokio::task::yield_now().await;
    assert!(readings.try_recv().is_err(), "no reading before the hour is over");
    assert_eq!(latest_asked(&hub), 1);
    tokio::time::advance(Duration::from_secs(60)).await;
    let second = readings.recv().await.expect("it reads again after an hour");
    assert_eq!(second.read_at, Time(NIGHT + HOUR));
    assert_eq!(second.state, NightlyState::NotRun, "{:?}", second.why);
    assert_eq!(latest_asked(&hub), 2);
    let looks = hub.github().latest_looked();
    assert_eq!(
        looks.iter().map(|look| look.counted).collect::<Vec<_>>(),
        [true, false],
        "the second look found nothing changed, which GitHub does not count"
    );
    // A run that began changes the answer, which is counted.
    hub.github().scheduled(
        "nightly.yml",
        "main",
        past(3, None, NIGHT + HOUR, None),
        Vec::new(),
        None,
    );
    tokio::time::advance(Duration::from_secs(3600)).await;
    let third = readings.recv().await.expect("it reads a third time");
    assert_eq!(
        third.state,
        NightlyState::Passed,
        "the run that passed, while the next goes"
    );
    assert_eq!(
        hub.github().latest_looked().iter().filter(|look| look.counted).count(),
        2
    );
    let asked = hub.github().asked();
    assert!(
        asked.iter().all(|asked| matches!(asked, Asked::Latest { workflow, branch, .. } if workflow == "nightly.yml" && branch == "main")
            || matches!(asked, Asked::State { workflow } if workflow == "nightly.yml")),
        "it asked for nothing but the latest runs of the workflow on main and its state, and ran nothing: {asked:?}"
    );
    assert_eq!(
        asked
            .iter()
            .filter(|asked| matches!(asked, Asked::State { .. }))
            .count(),
        1,
        "only the second reading is late, and a late reading asks the state once: {asked:?}"
    );
    running.abort();
}

// A late workflow is found by the time passing alone: GitHub answers that nothing changed, and the reading is of the
// same runs at a later time.
#[tokio::test(start_paused = true)]
async fn a_workflow_whose_runs_do_not_change_is_found_late_as_the_hours_pass() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    for (id, days) in [(1, 3), (2, 2), (3, 1), (4, 0)] {
        hub.github().scheduled(
            "nightly.yml",
            "main",
            nightly_run(id, "success", days),
            Vec::new(),
            None,
        );
    }
    let (running, mut readings) = watching(&hub);
    let on_time = readings.recv().await.unwrap();
    assert_eq!(on_time.state, NightlyState::Passed);
    tokio::time::advance(Duration::from_secs(25 * 3600)).await;
    let late = readings.recv().await.unwrap();
    assert_eq!(
        late.state,
        NightlyState::NotRun,
        "a day and an hour after the latest run began"
    );
    assert!(late.why.is_some());
    assert_eq!(late.run.as_ref().map(|run| run.id), Some(4));
    running.abort();
}

/// The jobs of a failed nightly run: a job of tests that failed one, and a lint with no test of its own.
fn failed_jobs() -> Vec<Check> {
    vec![
        job("test", Outcome::Failed("failure".into()), 11),
        job("lint", Outcome::Failed("failure".into()), 12),
        job("docs", Outcome::Passed, 13),
        job("deploy", Outcome::Broken("cancelled".into()), 14),
    ]
}

// GitHub lists a job of a workflow that another calls as `<calling job> / <job>`, while its results name it `<job>`: a
// failed test of its own says why it failed, so its log is not read. Fails where the two names are taken for two jobs.
#[tokio::test(start_paused = true)]
async fn the_log_of_a_called_workflows_job_with_a_failed_test_of_its_own_is_not_read() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github().scheduled(
        "nightly.yml",
        "main",
        nightly_run(2, "failure", 1),
        vec![job("ci / test", Outcome::Failed("failure".into()), 11)],
        Some(("test-results", junit())),
    );
    let (_running, mut readings) = watching(&hub);
    let read = readings.recv().await.unwrap();
    let found = read.found.as_ref().expect("why it failed was read");
    assert_eq!(found.jobs[0].tail, None);
    assert_eq!(hub.github().logs_asked(), Vec::<u64>::new());
}

// A run that failed is read once for why: the jobs that failed, the tests its JUnit says failed, and the end of what the
// step printed that failed a job with no failed test of its own to say why; a job that passed, or that was cancelled,
// is not among the failed. The same run is not read again at the next reading, and the next run that fails is.
#[tokio::test(start_paused = true)]
async fn a_run_that_failed_is_read_once_for_its_failed_jobs_tests_and_the_step_that_failed_a_job_with_no_test() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github().logged(12, &clippy_log());
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 2), Vec::new(), None);
    hub.github().scheduled(
        "nightly.yml",
        "main",
        nightly_run(2, "failure", 1),
        failed_jobs(),
        Some(("test-results", junit())),
    );
    let (running, mut readings) = watching(&hub);
    let read = readings.recv().await.unwrap();
    assert_eq!(read.state, NightlyState::Failed);
    let run = read.run.as_ref().expect("it rests on the run that failed");
    assert_eq!((run.id, run.commit.as_str()), (2, "commit-2"));
    assert_eq!(run.at, Time(NIGHT - DAY + HOUR), "the failed run is dated by its end");
    let found = read.found.as_ref().expect("why it failed was read");
    let names: Vec<&str> = found.jobs.iter().map(|job| job.name.as_str()).collect();
    assert_eq!(
        names,
        ["test", "lint"],
        "the jobs that failed, and none that passed or were cancelled"
    );
    assert_eq!(
        found.jobs[0].tail, None,
        "a job with a failed test of its own is said by its test"
    );
    assert_eq!(found.jobs[1].tail.as_deref(), Some(CLIPPY_STEP));
    assert_eq!(found.jobs[1].url.as_deref(), Some("https://github.example/checks/lint"));
    assert_eq!(found.jobs_unreadable, None);
    assert_eq!(
        found.tests,
        NightlyTests::Read {
            failed: vec![NightlyTest {
                unit: "carry".to_string(),
                name: "tools::tests::b".to_string(),
            }],
            unbuilt: Vec::new(),
            more: 0,
        }
    );
    assert_eq!(hub.github().jobs_looked().len(), 1);
    assert_eq!(
        hub.github().logs_asked(),
        [12],
        "the log of the one job with no test of its own"
    );
    // The same run at the next reading: nothing of it is read again, and the reading says the same.
    tokio::time::advance(Duration::from_secs(3600)).await;
    let again = readings.recv().await.unwrap();
    assert!(again.same_as(&read), "the same run, read again, says the same");
    assert_eq!(
        hub.github().jobs_looked().len(),
        1,
        "the jobs of the run were read once"
    );
    assert_eq!(hub.github().logs_asked(), [12]);
    // The next night fails too: that run is read.
    hub.github().scheduled(
        "nightly.yml",
        "main",
        nightly_run(3, "failure", 0),
        vec![job("test", Outcome::Failed("failure".into()), 21)],
        Some(("test-results", junit())),
    );
    tokio::time::advance(Duration::from_secs(3600)).await;
    let next = readings.recv().await.unwrap();
    assert_eq!(next.run.as_ref().map(|run| run.id), Some(3));
    assert_eq!(hub.github().jobs_looked().len(), 2);
    running.abort();
}

// The JUnit of a nightly run says the unit that was not built, and the tests that failed past what is kept are counted,
// not named: neither is taken for a run with no failed test.
#[tokio::test(start_paused = true)]
async fn a_unit_not_built_is_read_with_why_and_the_tests_beyond_what_is_kept_are_counted() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    let mut xml = String::from(
        r#"<testsuites><testsuite name="soak"><error message="could not compile">error[E0432]: unresolved import</error></testsuite><testsuite name="io">"#,
    );
    for n in 0..205 {
        xml.push_str(&format!(r#"<testcase name="t{n}"><failure message="no"/></testcase>"#));
    }
    xml.push_str("</testsuite></testsuites>");
    hub.github().scheduled(
        "nightly.yml",
        "main",
        nightly_run(1, "failure", 0),
        vec![job("test", Outcome::Failed("failure".into()), 11)],
        Some(("test-results", vec![("test.xml".to_string(), xml.into_bytes())])),
    );
    let (running, mut readings) = watching(&hub);
    let read = readings.recv().await.unwrap();
    let NightlyFound { tests, .. } = read.found.expect("why it failed was read");
    let NightlyTests::Read { failed, unbuilt, more } = tests else {
        panic!("the results were read: {tests:?}");
    };
    assert_eq!(failed.len(), 200);
    assert_eq!(more, 5);
    assert_eq!(
        unbuilt,
        [NightlyUnbuilt {
            unit: "soak".to_string(),
            why: "error[E0432]: unresolved import".to_string(),
        }]
    );
    running.abort();
}

// A run that failed and uploaded no JUnit the engine reads is a failed run whose tests are not known, and says so with
// why; it is not a run with no failed test. A job whose log cannot be read says so beneath it.
#[tokio::test(start_paused = true)]
async fn a_failed_run_with_no_junit_to_read_is_failed_with_its_tests_said_unknown_and_why() {
    let hub = Hub::new().with(declaring(&["nightly.yml", "other.yml"]));
    hub.github().scheduled(
        "nightly.yml",
        "main",
        nightly_run(1, "failure", 0),
        vec![job("lint", Outcome::Failed("failure".into()), 12)],
        None,
    );
    hub.github().scheduled(
        "other.yml",
        "main",
        nightly_run(2, "failure", 0),
        vec![job("test", Outcome::Failed("failure".into()), 31)],
        Some((
            "test-results",
            vec![("notes.txt".to_string(), b"no results here".to_vec())],
        )),
    );
    let (running, mut readings) = watching(&hub);
    let nightly = readings.recv().await.unwrap();
    assert_eq!(
        nightly.state,
        NightlyState::Failed,
        "the run failed whether or not its tests are known"
    );
    let found = nightly.found.expect("it was read");
    assert_eq!(
        found.tests,
        NightlyTests::Unreadable("RUN-ARTIFACT-MISSING test-results".to_string())
    );
    assert_eq!(found.jobs.len(), 1);
    let log = found.jobs[0].tail.as_deref().expect("its log was asked for, and said");
    assert!(log.starts_with("its log could not be read: HTTP 404"), "{log}");
    let other = readings.recv().await.unwrap();
    let NightlyTests::Unreadable(why) = other.found.expect("it was read").tests else {
        panic!("the artifact holds no JUnit file");
    };
    assert!(why.starts_with("RUN-ARTIFACT-UNREADABLE test-results: "), "{why}");
    running.abort();
}

// What GitHub's limit, its own fault or the network kept from being read is read again at the next reading, not kept as
// what the run said: the tests were unknown for a while, and are known once GitHub gives them.
#[tokio::test(start_paused = true)]
async fn what_a_limit_or_a_fault_kept_from_being_read_of_a_failed_run_is_read_again_at_the_next_reading() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github().refuse_artifact(Some("HTTP 502: Bad Gateway"));
    hub.github().scheduled(
        "nightly.yml",
        "main",
        nightly_run(1, "failure", 0),
        vec![job("test", Outcome::Failed("failure".into()), 11)],
        Some(("test-results", junit())),
    );
    let (running, mut readings) = watching(&hub);
    let kept_back = readings.recv().await.unwrap();
    assert_eq!(kept_back.state, NightlyState::Failed);
    let NightlyTests::Unreadable(why) = kept_back.found.as_ref().unwrap().tests.clone() else {
        panic!("the artifact was refused");
    };
    assert!(
        why.starts_with("RUN-ARTIFACT-NOT-FETCHED test-results: ") && why.contains("502"),
        "{why}"
    );
    hub.github().refuse_artifact(None);
    tokio::time::advance(Duration::from_secs(3600)).await;
    let read = readings.recv().await.unwrap();
    assert!(!read.same_as(&kept_back));
    assert!(matches!(
        read.found.as_ref().unwrap().tests,
        NightlyTests::Read { ref failed, .. } if failed.len() == 1
    ));
    running.abort();
}

// What GitHub's limit, its own fault or the network kept from being read of the log of a job that failed with no test of
// its own is said by that job, and not left out as if the job had no failed step to say; it is read again at the next
// reading, and the job then says the end of its failed step.
#[tokio::test(start_paused = true)]
async fn the_log_of_a_failed_job_that_a_fault_kept_from_being_read_is_said_so_and_read_again_at_the_next_reading() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github().logged(12, &clippy_log());
    hub.github().refuse_log(Some("HTTP 502: Bad Gateway"));
    hub.github().scheduled(
        "nightly.yml",
        "main",
        nightly_run(2, "failure", 1),
        failed_jobs(),
        Some(("test-results", junit())),
    );
    let (running, mut readings) = watching(&hub);
    let kept_back = readings.recv().await.unwrap();
    assert_eq!(kept_back.state, NightlyState::Failed);
    let lint = (kept_back.found.as_ref().unwrap().jobs.iter())
        .find(|job| job.name == "lint")
        .expect("the job that failed");
    let tail = lint.tail.as_deref().expect("it says its log could not be read");
    assert!(
        tail.starts_with("its log could not be read: ") && tail.contains("502"),
        "{tail}"
    );
    hub.github().refuse_log(None);
    tokio::time::advance(Duration::from_secs(3600)).await;
    let read = readings.recv().await.unwrap();
    assert!(!read.same_as(&kept_back));
    let lint = (read.found.as_ref().unwrap().jobs.iter())
        .find(|job| job.name == "lint")
        .expect("the job that failed");
    assert_eq!(lint.tail.as_deref(), Some(CLIPPY_STEP));
    running.abort();
}

// The step a failed job printed is given whole by a request, but the reading is kept for as long as the history is: it
// holds the last `process::TAIL` bytes of the step, the error that ended it last, and not the whole.
#[tokio::test(start_paused = true)]
async fn the_reading_of_a_failed_job_keeps_only_the_end_of_its_long_step() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github().logged(12, &long_step_log(1_000));
    hub.github().scheduled(
        "nightly.yml",
        "main",
        nightly_run(2, "failure", 1),
        failed_jobs(),
        Some(("test-results", junit())),
    );
    let (running, mut readings) = watching(&hub);
    let read = readings.recv().await.unwrap();
    let lint = (read.found.as_ref().unwrap().jobs.iter())
        .find(|job| job.name == "lint")
        .expect("the job that failed");
    let tail = lint.tail.as_deref().expect("its log was read");
    assert!(tail.len() <= crate::process::TAIL, "{}", tail.len());
    assert!(
        tail.ends_with("Building stage 00999\n##[error]Process completed with exit code 1."),
        "{tail}"
    );
    assert!(!tail.contains("##[group]Run ./prove.sh"), "{tail}");
    running.abort();
}

// A workflow GitHub does not give is not green and not empty: it is unreadable, with why; and whether the cause passes
// by itself, as GitHub's limit, a fault of its own or the network, or is a refusal no wait mends, as a workflow file
// that does not exist. It reads again at the next reading, and goes once GitHub gives the runs.
#[tokio::test(start_paused = true)]
async fn a_workflow_github_does_not_give_is_unreadable_with_why_and_whether_it_passes_by_itself() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 0), Vec::new(), None);
    let (running, mut readings) = watching(&hub);
    assert_eq!(readings.recv().await.unwrap().state, NightlyState::CadenceUnknown);
    let mut hours = 0;
    for (said, held) in [
        ("HTTP 404: Not Found", false),
        ("HTTP 502: Bad Gateway", true),
        ("HTTP 429: too many requests", true),
        ("could not resolve host: api.github.com", true),
        ("HTTP 403: Resource not accessible by integration", false),
    ] {
        hub.github().refuse_latest(Some(said));
        hours += 1;
        tokio::time::advance(Duration::from_secs(3600)).await;
        let read = readings.recv().await.unwrap();
        assert_eq!(read.state, NightlyState::Unreadable, "{said}");
        assert_eq!(read.held, held, "{said}");
        assert_eq!(read.run, None, "{said}");
        assert_eq!(read.why.as_deref(), Some(said), "it says why, in GitHub's words");
        assert_eq!(read.read_at, Time(NIGHT + hours * HOUR));
    }
    hub.github().refuse_latest(None);
    tokio::time::advance(Duration::from_secs(3600)).await;
    let mended = readings.recv().await.unwrap();
    assert_eq!(
        mended.state,
        NightlyState::CadenceUnknown,
        "it goes once GitHub gives the runs"
    );
    running.abort();
}

// A workflow the owner turned off by hand is Off, whatever its verdict said it had not done, and keeps the run its
// verdict rests on; a workflow with no run that is active and due later is NotDue, said with the time it is due.
#[test]
fn a_workflow_turned_off_by_hand_is_off_and_one_not_yet_due_is_not_due_until_its_first_run_is() {
    let none = state(&[], 0);
    let off = settle(none.clone(), "disabled_manually", Due::NoSchedule, NIGHT);
    assert_eq!(off.state, NightlyState::Off);
    assert_eq!(off.run, None);
    assert_eq!(off.why, None);
    let due = 1_796_402_460_000;
    let later = settle(none.clone(), "active", Due::At(due), due - 1);
    assert_eq!(later.state, NightlyState::NotDue);
    assert_eq!(
        later.why.as_deref(),
        Some("its first scheduled run is due at 2026-12-04 16:41 UTC")
    );
    assert_eq!(utc_minute(due), "2026-12-04 16:41 UTC");
    // At the time it is due, with no run, it has not run: the reading says so.
    let at_due = settle(none.clone(), "active", Due::At(due), due);
    assert_eq!(at_due.state, NightlyState::NotRun);
    assert_eq!(at_due.why.as_deref(), Some("it has no run on main"));
}

// A workflow with no run whose file names no schedule has not run, as it did before; one whose due time cannot be told is
// unreadable and not held; one GitHub says is disabled for inactivity or deleted has not run, and says the state.
#[test]
fn a_workflow_whose_due_time_cannot_be_told_is_unreadable_and_one_github_says_is_disabled_has_not_run_and_says_so() {
    let none = state(&[], 0);
    let no_schedule = settle(none.clone(), "active", Due::NoSchedule, NIGHT);
    assert_eq!(no_schedule.state, NightlyState::NotRun);
    assert_eq!(no_schedule.why.as_deref(), Some("it has no run on main"));
    let unreadable = settle(
        none.clone(),
        "active",
        Due::Unreadable("its schedule cannot be read".into()),
        NIGHT,
    );
    assert_eq!(unreadable.state, NightlyState::Unreadable);
    assert_eq!(unreadable.why.as_deref(), Some("its schedule cannot be read"));
    for state_said in ["disabled_inactivity", "deleted"] {
        let said = settle(none.clone(), state_said, Due::Unneeded, NIGHT);
        assert_eq!(said.state, NightlyState::NotRun, "{state_said}");
        assert_eq!(
            said.why.as_deref(),
            Some(format!("it has no run on main; GitHub says the workflow is {state_said}").as_str())
        );
    }
    // With runs, a workflow GitHub says is disabled for inactivity has not run as usual, with the state said beside why.
    let late = state(&[nightly_run(1, "success", 3), nightly_run(2, "success", 2)], 4);
    assert_eq!(late.state, NightlyState::NotRun);
    let said = settle(late.clone(), "disabled_inactivity", Due::Unneeded, NIGHT + 4 * DAY);
    assert_eq!(said.state, NightlyState::NotRun);
    assert!(
        said.why
            .as_deref()
            .unwrap()
            .ends_with("; GitHub says the workflow is disabled_inactivity")
    );
    // A workflow that is active with runs whose pace is late stays not run, with no state said beside why.
    let active = settle(late.clone(), "active", Due::Unneeded, NIGHT + 4 * DAY);
    assert_eq!(active, late);
}

// The reading of one workflow, `nightly.yml` of the project `wf`, at the time `now` in milliseconds.
async fn read_once(hub: &Hub, now: u64) -> NightlyRead {
    let nightly = flow::agents::CiNightly {
        workflows: vec!["nightly.yml".to_string()],
        results: "test-results".to_string(),
        step_seconds: Vec::new(),
        tests: Vec::new(),
        start_every: std::collections::BTreeMap::new(),
    };
    hub.host
        .read_nightly("wf", "nightly.yml", &nightly, &mut Seen::default(), Time(now))
        .await
}

/// The `Asked::State` requests the host made, by the workflow each asks for.
fn state_asked(hub: &Hub) -> usize {
    (hub.github().asked().iter())
        .filter(|asked| matches!(asked, Asked::State { .. }))
        .count()
}

// A workflow with no run, which the owner turned off on GitHub, is read Off, with no why and no run, and GitHub is asked
// its state once.
#[tokio::test]
async fn a_workflow_with_no_run_that_github_says_is_turned_off_is_read_off_and_asked_its_state_once() {
    let hub = Hub::new();
    hub.github().set_state("nightly.yml", "disabled_manually");
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Off);
    assert_eq!(read.run, None);
    assert_eq!(read.why, None);
    assert_eq!(state_asked(&hub), 1);
}

// A workflow with a run that passed, that failed, or that ran once with no pace to judge by, is not asked its state: only a
// workflow that has not run as usual is.
#[tokio::test]
async fn a_workflow_that_passed_failed_or_ran_once_is_not_asked_its_state() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    on_main_without_schedule(&hub);
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 2), Vec::new(), None);
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(2, "success", 1), Vec::new(), None);
    assert_eq!(read_once(&hub, NIGHT).await.state, NightlyState::Passed);
    assert_eq!(state_asked(&hub), 0, "a workflow that passed is not asked its state");
    let hub = Hub::new();
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "failure", 1), Vec::new(), None);
    assert_eq!(read_once(&hub, NIGHT).await.state, NightlyState::Failed);
    assert_eq!(state_asked(&hub), 0, "a workflow that failed is not asked its state");
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    on_main_without_schedule(&hub);
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 2), Vec::new(), None);
    assert_eq!(read_once(&hub, NIGHT).await.state, NightlyState::CadenceUnknown);
    assert_eq!(state_asked(&hub), 0, "a workflow that ran once is not asked its state");
}

// A workflow with runs whose pace is late is not run as usual, and is Off where the owner turned it off by hand, whatever
// the late gap says; an active one stays not run, and is asked its state once.
#[tokio::test]
async fn a_late_workflow_is_asked_its_state_and_is_off_where_turned_off_by_hand() {
    let hub = Hub::new().with(declaring(&["nightly.yml"]));
    on_main_without_schedule(&hub);
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 3), Vec::new(), None);
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(2, "success", 2), Vec::new(), None);
    let late = NIGHT + 2 * DAY;
    let active = read_once(&hub, late).await;
    assert_eq!(active.state, NightlyState::NotRun);
    assert!(
        active
            .why
            .as_deref()
            .unwrap()
            .starts_with("its latest run began longer ago")
    );
    assert_eq!(state_asked(&hub), 1);
    hub.github().set_state("nightly.yml", "disabled_manually");
    let off = read_once(&hub, late).await;
    assert_eq!(off.state, NightlyState::Off);
    assert_eq!(
        off.run.map(|run| run.id),
        Some(2),
        "it keeps the run its verdict rests on"
    );
    assert_eq!(state_asked(&hub), 2);
}

// Where GitHub refuses to say the state of a workflow that has not run as usual, the reading is unreadable, held where
// the refusal passes by itself.
#[tokio::test]
async fn a_refused_state_makes_a_workflow_that_has_not_run_unreadable_and_held_where_the_refusal_passes() {
    let hub = Hub::new();
    hub.github().refuse_state(Some("HTTP 502: Bad Gateway"));
    let held = read_once(&hub, NIGHT).await;
    assert_eq!(held.state, NightlyState::Unreadable);
    assert!(held.held, "a fault of GitHub's passes by itself");
    assert_eq!(held.why.as_deref(), Some("HTTP 502: Bad Gateway"));
    hub.github()
        .refuse_state(Some("HTTP 403: Resource not accessible by integration"));
    let refused = read_once(&hub, NIGHT).await;
    assert_eq!(refused.state, NightlyState::Unreadable);
    assert!(!refused.held, "a refusal does not pass by itself");
}

/// The engine's own clone of the project's repository, with `origin` the bare repository on GitHub, as a clone has it: a
/// push to `origin` then moves the clone's tracking ref of main, as a push does.
fn github_clone(hub: &Hub) -> PathBuf {
    let dir = hub.repo.project.repo.clone();
    let bare = hub.repo.data.join("github.git");
    git_at(&dir, 0, &["config", "remote.origin.url", bare.to_str().unwrap()]);
    git_at(
        &dir,
        0,
        &["config", "remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"],
    );
    dir
}

/// Runs git in the directory with its author and committer dates set to `seconds` since 1970, which the times of the
/// history are taken from, and gives its output. The identity is the one the tests' commits are by.
fn git_at(dir: &Path, seconds: u64, args: &[&str]) -> String {
    let at = format!("@{seconds} +0000");
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_COMMITTER_DATE", &at)
        .env("GIT_AUTHOR_DATE", &at)
        .env("GIT_AUTHOR_NAME", "Tester")
        .env("GIT_AUTHOR_EMAIL", "tester@example.com")
        .env("GIT_COMMITTER_NAME", "Tester")
        .env("GIT_COMMITTER_EMAIL", "tester@example.com")
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim_end().to_string()
}

/// Writes the workflow file `workflow` in the directory, as the project keeps it, and commits it at `seconds`.
fn commit_workflow(dir: &Path, workflow: &str, text: &str, seconds: u64) {
    let file = dir.join(".github/workflows").join(workflow);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, text).unwrap();
    git_at(dir, seconds, &["add", "."]);
    git_at(dir, seconds, &["commit", "-q", "-m", &format!("Write {workflow}")]);
}

/// A workflow file with one cron line, as the whole rebuild's is.
fn scheduled_file(cron: &str) -> String {
    format!("name: nightly\non:\n  schedule:\n    - cron: '{cron}'\njobs:\n  check:\n    runs-on: x\n")
}

// A workflow with no run yet whose file on main names a daily time later that day is NotDue, said with the time of its
// first run; at the time it is due it has not run. The time of the first run is found from the file's first commit on
// main, here at 06:18:12 UTC on 4 December 2026, so that 16:41 that day is the first run.
#[tokio::test]
async fn a_workflow_due_later_than_the_reading_is_not_due_and_its_first_run_is_found_from_main() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_365_092);
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_380_000_000).await;
    assert_eq!(read.state, NightlyState::NotDue);
    assert_eq!(
        read.why.as_deref(),
        Some("its first scheduled run is due at 2026-12-04 16:41 UTC")
    );
    let at_due = read_once(&hub, 1_796_402_460_000).await;
    assert_eq!(
        at_due.state,
        NightlyState::NotRun,
        "at the time it is due, with no run, it has not run"
    );
}

// The first run is found from the merge that brought the file to main, the first commit on main's first parents that
// adds it, not from the branch's commit that first added it: here the branch added it at 04:46:53 UTC and the merge
// brought it at 06:18:12 UTC, and a daily 05:30 run is therefore first due at 05:30 on the next day.
#[tokio::test]
async fn the_first_run_is_found_from_the_merge_that_brought_the_file_to_main_not_its_branch_commit() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    git_at(&dir, 1_796_359_613, &["checkout", "-q", "-b", "feat"]);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("30 5 * * *"), 1_796_359_613);
    git_at(&dir, 1_796_359_613, &["checkout", "-q", "main"]);
    git_at(
        &dir,
        1_796_365_092,
        &["merge", "-q", "--no-ff", "-m", "Merge feat", "feat"],
    );
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_366_000_000).await;
    assert_eq!(read.state, NightlyState::NotDue, "{:?}", read.why);
    assert_eq!(
        read.why.as_deref(),
        Some("its first scheduled run is due at 2026-12-05 05:30 UTC")
    );
}

// The clone holds the file, and the remote is then made unreachable: the reading is made from the clone with no fetch, so
// it still says when the workflow is due.
#[tokio::test]
async fn a_clone_that_holds_the_file_is_read_without_a_fetch() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_365_092);
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let bare = hub.repo.data.join("github.git");
    let away = hub.repo.data.join("github.away");
    std::fs::rename(&bare, &away).unwrap();
    let read = read_once(&hub, 1_796_380_000_000).await;
    std::fs::rename(&away, &bare).unwrap();
    assert_eq!(read.state, NightlyState::NotDue, "{:?}", read.why);
}

// The clone is behind main: the file reached main on the remote after the clone's last fetch. The reading fetches main
// once, finds the file, and says when it is due.
#[tokio::test]
async fn a_clone_behind_main_is_fetched_once_and_finds_the_file() {
    let hub = Hub::new();
    let bare = hub.repo.data.join("github.git");
    let other = hub.repo.data.join("other");
    git_at(
        &hub.repo.data,
        1_796_365_092,
        &["clone", "-q", bare.to_str().unwrap(), other.to_str().unwrap()],
    );
    commit_workflow(&other, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_365_092);
    git_at(&other, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_380_000_000).await;
    assert_eq!(read.state, NightlyState::NotDue, "{:?}", read.why);
}

// After the fetch, no commit of main has the workflow file, so the file cannot be read; it is not held, since a later
// fetch would not change that. The why says which file and names main as the project does, not git's name for the
// reference ("refs/remotes/..."), which the owner never sees: the read looks for the commit that adds the file, and
// finds none.
#[tokio::test]
async fn a_file_main_does_not_give_after_a_fetch_is_unreadable_and_not_held() {
    let hub = Hub::new();
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Unreadable);
    assert!(!read.held);
    let why = read.why.as_deref().unwrap();
    assert!(
        why.contains("no commit of main has .github/workflows/nightly.yml"),
        "{why}"
    );
    assert!(!why.contains("refs/"), "{why}");
}

// A file with no schedule on main has not run, as it did before the file's schedule was read.
#[tokio::test]
async fn a_file_with_no_schedule_has_not_run() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(
        &dir,
        "nightly.yml",
        "name: n\non: push\njobs:\n  a:\n    runs-on: x\n",
        1_796_365_092,
    );
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_380_000_000).await;
    assert_eq!(read.state, NightlyState::NotRun);
    assert_eq!(read.why.as_deref(), Some("it has no run on main"));
}

// A schedule that cannot be read is unreadable, not held, and says why.
#[tokio::test]
async fn a_schedule_that_cannot_be_read_is_unreadable_and_not_held() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("61 16 * * *"), 1_796_365_092);
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_380_000_000).await;
    assert_eq!(read.state, NightlyState::Unreadable);
    assert!(!read.held);
    let why = read.why.as_deref().unwrap();
    assert!(why.starts_with("its schedule cannot be read: "), "{why}");
    assert!(why.contains("is not read: 61 is out of 0-59"), "{why}");
}

// The clone's main holds a daily line that main on GitHub has since made a weekly one: main is fetched before the
// workflow is said to be late, and by the weekly line it is not.
#[tokio::test]
async fn a_workflow_late_by_the_clones_older_lines_is_judged_by_the_lines_on_github() {
    let hub = Hub::new();
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 3), Vec::new(), None);
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_794_000_000);
    git_at(&dir, 1_794_000_000, &["push", "-q", "origin", "main"]);
    let bare = hub.repo.data.join("github.git");
    let other = hub.repo.data.join("other");
    let clone = ["clone", "-q", bare.to_str().unwrap(), other.to_str().unwrap()];
    git_at(&hub.repo.data, 1_794_000_100, &clone);
    commit_workflow(&other, "nightly.yml", &scheduled_file("41 16 * * 1"), 1_794_000_200);
    git_at(&other, 1_794_000_200, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Passed, "{:?}", read.why);
}

// A workflow late by the clone's lines, where main cannot be fetched to read them again, is not said to be late: the
// reading is unreadable, and held for the network.
#[tokio::test]
async fn a_late_workflow_whose_lines_cannot_be_fetched_again_is_unreadable_and_held() {
    let hub = Hub::new().with(|config| config.url = "http://127.0.0.1:1/github.git".to_string());
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 3), Vec::new(), None);
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_794_000_000);
    git_at(&dir, 1_794_000_000, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Unreadable, "{:?}", read.why);
    assert!(read.held, "{:?}", read.why);
}

// The same where the latest run passed: its time cannot be judged, so it is not said to have passed.
#[tokio::test]
async fn a_passed_workflow_whose_schedule_cannot_be_read_is_unreadable() {
    let hub = Hub::new();
    hub.github()
        .scheduled("nightly.yml", "main", nightly_run(1, "success", 1), Vec::new(), None);
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("61 16 * * *"), 1_796_365_092);
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Unreadable, "{:?}", read.why);
    assert!(!read.held);
}

// A schedule written in a form the reader does not take (here a flow list) is unreadable, not held, and says why: it is
// not read as no schedule, which would say the workflow has not run as usual.
#[tokio::test]
async fn a_schedule_written_in_a_form_the_reader_does_not_take_is_unreadable_and_not_held() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    let file = "name: nightly\non:\n  schedule: [{cron: '41 16 * * *'}]\njobs:\n  check:\n    runs-on: x\n";
    commit_workflow(&dir, "nightly.yml", file, 1_796_365_092);
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_380_000_000).await;
    assert_eq!(read.state, NightlyState::Unreadable, "{:?}", read.why);
    assert!(!read.held);
    let why = read.why.as_deref().unwrap();
    assert!(why.starts_with("its schedule cannot be read: line 3: "), "{why}");
}

// A fetch of main that cannot reach GitHub fails for the network, which passes by itself: the reading is unreadable, and
// held. The clone holds no file here, so the fetch is the only way to read the schedule. The address is a local port that
// refuses the connection, so no request leaves the machine.
#[tokio::test]
async fn a_fetch_that_cannot_reach_github_is_unreadable_and_held() {
    let hub = Hub::new().with(|config| config.url = "http://127.0.0.1:1/github.git".to_string());
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Unreadable);
    assert!(read.held, "{:?}", read.why);
    let why = read.why.as_deref().unwrap();
    assert!(
        why.starts_with("the engine cannot get main from GitHub to read .github/workflows/nightly.yml"),
        "{why}"
    );
}

// A fetch of main that fails for another cause, here a repository that is not there, does not pass by itself: the reading
// is unreadable, and not held.
#[tokio::test]
async fn a_fetch_that_fails_for_another_cause_is_unreadable_and_not_held() {
    let hub = Hub::new().with(|config| config.url = "/no/such/repository".to_string());
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Unreadable);
    assert!(!read.held, "{:?}", read.why);
    let why = read.why.as_deref().unwrap();
    assert!(
        why.starts_with("the engine cannot get main from GitHub to read .github/workflows/nightly.yml"),
        "{why}"
    );
}

// A git that cannot be started in the clone is a read that failed, as one that exits with an error is: the reading
// fetches main, and the fetch cannot be started either, so the why is the engine's words for the fetch, not git's
// program error. The clone's directory holds a NUL byte, which no program's argument can hold, so every git of the
// reading fails to start; the clone itself is not touched.
#[tokio::test]
async fn a_git_that_cannot_be_started_in_the_clone_is_a_failed_read_and_says_the_fetch_failed() {
    let mut hub = Hub::new();
    let host = Arc::get_mut(&mut hub.host).expect("the host is changed before its machines know of it");
    host.project.repo = PathBuf::from("/nowhere/clone\0");
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Unreadable);
    assert!(!read.held, "{:?}", read.why);
    let why = read.why.as_deref().unwrap();
    assert!(
        why.starts_with("the engine cannot get main from GitHub to read .github/workflows/nightly.yml"),
        "{why}"
    );
}

// A git that starts in the clone and exits with an error, as it does when its directory is gone: the reading fetches
// main, and the fetch fails the same way, so the why is the engine's words for the fetch. The clone is moved away first;
// this test's copy of the clone is its own.
#[tokio::test]
async fn a_git_that_exits_with_an_error_in_the_clone_is_a_failed_read_and_says_the_fetch_failed() {
    let hub = Hub::new();
    let clone = hub.repo.project.repo.clone();
    std::fs::rename(&clone, clone.with_extension("moved")).expect("the clone is moved");
    let read = read_once(&hub, NIGHT).await;
    assert_eq!(read.state, NightlyState::Unreadable);
    assert!(!read.held, "{:?}", read.why);
    let why = read.why.as_deref().unwrap();
    assert!(
        why.starts_with("the engine cannot get main from GitHub to read .github/workflows/nightly.yml"),
        "{why}"
    );
}

// A file that main adds and then deletes is not on main to read the schedule from: after the fetch, the reading is
// unreadable, not held, and says which file.
#[tokio::test]
async fn a_file_main_deletes_after_it_adds_is_unreadable_and_not_held() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_300_000);
    git_at(&dir, 1_796_330_000, &["rm", "-q", ".github/workflows/nightly.yml"]);
    git_at(&dir, 1_796_330_000, &["commit", "-q", "-m", "Remove nightly.yml"]);
    git_at(&dir, 1_796_330_000, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_380_000_000).await;
    assert_eq!(read.state, NightlyState::Unreadable);
    assert!(!read.held, "{:?}", read.why);
    // The why names the file and the project's main branch, and no git reference: the owner reads it on the main state.
    assert_eq!(
        read.why.as_deref(),
        Some(".github/workflows/nightly.yml cannot be read from main")
    );
}

// A file main deletes and later adds again is scheduled from the add that brought it back, since GitHub runs it from then:
// the base is the latest commit on main that adds the file, not the first one. Where the first add is taken, the first run
// lies before the reading and the workflow reads as not run. Reference: the plan's acceptance 4d.
#[tokio::test]
async fn the_base_is_the_latest_add_when_main_deletes_the_file_and_adds_it_again() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_300_000);
    git_at(&dir, 1_796_330_000, &["rm", "-q", ".github/workflows/nightly.yml"]);
    git_at(&dir, 1_796_330_000, &["commit", "-q", "-m", "Remove nightly.yml"]);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_365_092);
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_380_000_000).await;
    assert_eq!(read.state, NightlyState::NotDue, "{:?}", read.why);
    assert_eq!(
        read.why.as_deref(),
        Some("its first scheduled run is due at 2026-12-04 16:41 UTC")
    );
}

// A cron line edited on main after the file was added is due from the edit, not from the add. The file was added on 4
// December 2026 at 06:18:12 UTC with a cron line that has no run in the days after (1 January), and its cron line was
// edited on 5 December at 06:18:12 UTC to a daily 16:41 run. At 5 December 07:00 UTC no run is due yet, so the reading is
// not due, and the first run is 16:41 that day. Reading from the add would find 4 December 16:41, a run the workflow was
// never scheduled to make. Reference: GitHub runs a scheduled workflow by the cron line of the default branch's latest
// commit (GitHub Docs, the `schedule` event).
#[tokio::test]
async fn a_cron_line_edited_on_main_after_the_file_was_added_is_due_from_the_edit() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("0 0 1 1 *"), 1_796_365_092);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_451_492);
    git_at(&dir, 1_796_451_492, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_454_000_000).await;
    assert_eq!(read.state, NightlyState::NotDue, "{:?}", read.why);
    assert_eq!(
        read.why.as_deref(),
        Some("its first scheduled run is due at 2026-12-05 16:41 UTC")
    );
}

// A run at the minute a cron line is edited belongs to the new line, not to the one it replaces. The file was added on 5
// December 2026 at 06:00 UTC with a daily 16:41 run, and its cron line was edited at 16:41 UTC that day to a yearly run on
// 1 January. The first line's run at 16:41 is the minute of the edit, so no run of the first line is due in its window,
// and the first run is 1 January 2027. At 17:00 UTC the reading is not due. Counting the minute for the first line would
// find a run at 16:41, past at 17:00 with no run, and say the workflow has not run. The edit tests above do not reach it:
// their edits are not at a due minute.
#[tokio::test]
async fn a_run_at_the_minute_a_cron_line_is_edited_belongs_to_the_new_line() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_450_400);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("0 0 1 1 *"), 1_796_488_860);
    git_at(&dir, 1_796_488_860, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_490_000_000).await;
    assert_eq!(read.state, NightlyState::NotDue, "{:?}", read.why);
    assert_eq!(
        read.why.as_deref(),
        Some("its first scheduled run is due at 2027-01-01 00:00 UTC")
    );
}

// A run that an earlier cron line made due, before the line was edited, and that did not happen, is a run missed: the
// file was added on 4 December 2026 at 06:18:12 UTC with a daily 16:41 run, and its cron line was edited on 5 December
// at 06:18:12 UTC to a daily 03:00 run. At 5 December 07:00 UTC the 16:41 run of 4 December is past with no run, so the
// workflow has not run as usual and is not due: a reading from the edit alone would hide that run.
#[tokio::test]
async fn a_run_due_before_a_cron_line_was_edited_and_not_made_is_a_run_missed() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("41 16 * * *"), 1_796_365_092);
    commit_workflow(&dir, "nightly.yml", &scheduled_file("0 3 * * *"), 1_796_451_492);
    git_at(&dir, 1_796_451_492, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_454_000_000).await;
    assert_eq!(read.state, NightlyState::NotRun, "{:?}", read.why);
    assert_eq!(read.why.as_deref(), Some("it has no run on main"));
}

// The first run is found from the cron line the file holds now, after its add and its edits, and each edit counts. The file
// was added on 4 December 2026 at 06:18:12 UTC with a yearly cron line. On 5 December it was edited a hundred times: ninety-
// nine edits from 06:00:10 UTC every ten seconds, each changing only a comment line, and a last one at 06:16:40 UTC that
// sets a daily 16:41 run. At 07:00 UTC that day the first run is 16:41 that day. A reading that took the cron line of the
// version before the last would give 1 January 2027; one that took the add with the current line would give 16:41 on 4
// December, which is past with no run, so the workflow would read as not run.
#[tokio::test]
async fn a_cron_line_edited_a_hundred_times_on_main_is_due_from_its_last_edit() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    let path = ".github/workflows/nightly.yml";
    let yearly = scheduled_file("0 0 1 1 *");
    let mut edits: Vec<String> = (0..99).map(|edit| format!("# edit {edit}\n{yearly}")).collect();
    edits.push(scheduled_file("41 16 * * *"));
    let mut commits = vec![(1_796_365_092, path, Some(yearly.as_str()))];
    commits.extend(
        edits
            .iter()
            .enumerate()
            .map(|(edit, text)| (1_796_450_410 + 10 * edit as u64, path, Some(text.as_str()))),
    );
    history(&dir, &commits);
    git_at(&dir, 1_796_451_400, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_454_000_000).await;
    assert_eq!(read.state, NightlyState::NotDue, "{:?}", read.why);
    assert_eq!(
        read.why.as_deref(),
        Some("its first scheduled run is due at 2026-12-05 16:41 UTC")
    );
}

// A file with no schedule under `on:` whose run script names one has not run. The words in a script are no key: YAML 1.2.2
// reads a plain scalar's text as text, not as a mapping key, so the file has no schedule, and it reads NotRun, not
// Unreadable (the plan's acceptance 8).
#[tokio::test]
async fn a_file_with_no_schedule_that_names_one_in_a_run_script_has_not_run() {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    let file =
        "name: n\non: push\njobs:\n  a:\n    runs-on: x\n    steps:\n      - run: echo \"schedule: none today\"\n";
    commit_workflow(&dir, "nightly.yml", file, 1_796_365_092);
    git_at(&dir, 1_796_365_092, &["push", "-q", "origin", "main"]);
    let read = read_once(&hub, 1_796_380_000_000).await;
    assert_eq!(read.state, NightlyState::NotRun, "{:?}", read.why);
    assert_eq!(read.why.as_deref(), Some("it has no run on main"));
}

/// The midnight, UTC, of the day of `NIGHT`, which the tests of a schedule count their days from.
const MIDNIGHT: u64 = NIGHT - NIGHT % DAY;

/// The time `hours` after midnight of the day `day` days after that of `NIGHT`.
fn at(day: i64, hours: u64) -> u64 {
    MIDNIGHT.checked_add_signed(day * DAY as i64).expect("a time") + hours * HOUR
}

/// Puts `nightly.yml` on main with the text `text`, as main took it at the time `since`.
fn on_main(dir: &Path, text: &str, since: u64) {
    commit_workflow(dir, "nightly.yml", text, since / 1000);
    git_at(dir, since / 1000, &["push", "-q", "origin", "main"]);
}

/// A host whose `nightly.yml`, on main since ten days before `NIGHT` with a run due at 03:00 each day, has these runs,
/// each of which passed and began ten minutes after the hour given.
fn daily_at_three(began: &[(i64, u64)]) -> (Hub, PathBuf) {
    let hub = Hub::new();
    let dir = github_clone(&hub);
    on_main(&dir, &scheduled_file("0 3 * * *"), at(-10, 0));
    for (id, (day, hours)) in (1..).zip(began) {
        let started = at(*day, *hours) + HOUR / 6;
        let run = past(id, Some("success"), started, Some(started + HOUR));
        hub.github().scheduled("nightly.yml", "main", run, Vec::new(), None);
    }
    (hub, dir)
}

// One scheduled run that GitHub makes late or drops is waited for, and the second that passes with no run is not: with
// one run on record, the workflow passed until the second time its schedule named, and then has not run, said with both.
#[tokio::test]
async fn a_scheduled_workflow_has_not_run_once_two_times_its_schedule_names_have_passed() {
    let (hub, _) = daily_at_three(&[(0, 3)]);
    assert_eq!(read_once(&hub, at(1, 4)).await.state, NightlyState::Passed);
    assert_eq!(read_once(&hub, at(2, 2)).await.state, NightlyState::Passed);
    let late = read_once(&hub, at(2, 4)).await;
    assert_eq!(late.state, NightlyState::NotRun);
    assert_eq!(late.run.map(|run| run.id), Some(1));
    let said = format!(
        "no run has begun since its schedule made one due at {} and again at {}",
        utc_minute(at(1, 3)),
        utc_minute(at(2, 3))
    );
    assert_eq!(late.why, Some(said));
}

// A gap of three days the history holds allows a scheduled workflow nothing: two daily times with no run are not run.
#[tokio::test]
async fn a_longer_gap_in_the_history_of_a_scheduled_workflow_allows_it_nothing() {
    let (hub, _) = daily_at_three(&[(-5, 3), (-4, 3), (-1, 3), (0, 3)]);
    assert_eq!(read_once(&hub, at(2, 4)).await.state, NightlyState::NotRun);
}

// A run a person asks for an hour after the scheduled one does not make the workflow late an hour later, and a run a few
// minutes later than a day after the last is not late.
#[tokio::test]
async fn a_run_beside_the_schedule_does_not_shorten_what_a_scheduled_workflow_is_allowed() {
    let (hub, _) = daily_at_three(&[(0, 3), (0, 4)]);
    assert_eq!(read_once(&hub, at(1, 4)).await.state, NightlyState::Passed);
    let (hub, _) = daily_at_three(&[(-1, 3), (0, 3)]);
    assert_eq!(read_once(&hub, at(1, 3) + HOUR / 4).await.state, NightlyState::Passed);
}

// The times are counted from when main took the cron lines, where that is after the latest run; a later change to the
// file that keeps the lines does not move it.
#[tokio::test]
async fn the_times_of_a_changed_schedule_are_counted_from_when_main_took_its_lines() {
    let (hub, dir) = daily_at_three(&[(-5, 3)]);
    on_main(&dir, &scheduled_file("0 5 * * *"), at(0, 0));
    let kept_lines = scheduled_file("0 5 * * *").replace("name: nightly", "name: night");
    on_main(&dir, &kept_lines, at(0, 12));
    assert_eq!(read_once(&hub, at(1, 4)).await.state, NightlyState::Passed);
    assert_eq!(read_once(&hub, at(1, 6)).await.state, NightlyState::NotRun);
}

// The schedule decides only for a workflow the engine does not start: one the declaration gives a period (`start_every`)
// is judged by that period, though its file also names daily cron lines two of whose times have passed. Reference: the
// acceptance of the item, "a scheduled workflow with a cron that the engine does not start".
#[tokio::test]
async fn a_workflow_the_engine_starts_is_judged_by_its_period_and_not_by_its_cron_lines() {
    let (hub, _) = daily_at_three(&[(0, 3)]);
    let nightly = flow::agents::CiNightly {
        workflows: vec!["nightly.yml".to_string()],
        results: "test-results".to_string(),
        step_seconds: Vec::new(),
        tests: Vec::new(),
        start_every: std::collections::BTreeMap::from([("nightly.yml".to_string(), "7d".to_string())]),
    };
    let read = (hub.host)
        .read_nightly("wf", "nightly.yml", &nightly, &mut Seen::default(), Time(at(2, 4)))
        .await;
    assert_eq!(read.state, NightlyState::Passed, "{:?}", read.why);
}
