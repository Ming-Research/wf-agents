//! The nightly workflows of a project, read from GitHub: what the latest runs of a workflow on main come to, judged by
//! the runs alone; and the watch that reads each workflow as it starts and every hour, reads why a run that failed
//! failed once, says what it could not read, and runs nothing.

use std::sync::Arc;

use service::{Clock, TokioClock};
use store::{NightlyFound, NightlyRead, NightlyState, NightlyTest, NightlyTests, NightlyUnbuilt};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use work::Time;

use super::super::api::Past;
use super::super::nightly::{Verdict, classify};
use super::fast::{CLIPPY_STEP, clippy_log, job, junit};
use super::*;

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
    classify(runs, NIGHT + days_after * DAY, "main")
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
    let on_time = classify(&daily, NIGHT + DAY, "main");
    assert_eq!(
        on_time.state,
        NightlyState::Passed,
        "a day after the latest run, as the gaps are"
    );
    let late = classify(&daily, NIGHT + DAY + HOUR, "main");
    assert_eq!(late.state, NightlyState::NotRun);
    assert_eq!(late.run.as_ref().map(|run| run.id), Some(5), "the latest run");
    let later = classify(&daily, NIGHT + 3 * DAY, "main");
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
        });
    }
}

/// The watch of the project `wf`, reading by a clock that tells the time the runtime's paused clock makes pass, from
/// `NIGHT`; and what it says, as it says it.
fn watching(hub: &Hub) -> (tokio::task::JoinHandle<()>, UnboundedReceiver<NightlyRead>) {
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    let nightly = GitHub::nightly(&hub.host, "wf", clock, NIGHTLY_EVERY);
    let (said, readings) = unbounded_channel();
    let running = tokio::spawn(nightly.run(move |read| {
        let _ = said.send(read);
    }));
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
    tokio::time::sleep(NIGHTLY_EVERY / 2).await;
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
    });
    hub.host.given_cell().set(given);
    // The clock is stopped, so the wait for the next reading costs no time; a watch that does not read what the
    // declaration names now fails the test at the end of it and does not leave it waiting.
    let read = tokio::time::timeout(NIGHTLY_EVERY * 3, readings.recv())
        .await
        .expect("the workflow the declaration names now is read at the next reading")
        .expect("the watch is running");
    assert_eq!((read.project.as_str(), read.workflow.as_str()), ("wf", "nightly.yml"));
    running.abort();
}

// The watch reads each workflow once as it starts and then once an hour, never sooner: one request each reading, of
// which GitHub counts only those that find the runs changed, and none of them runs a workflow.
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
        asked.iter().all(|asked| matches!(asked, Asked::Latest { workflow, branch, .. } if workflow == "nightly.yml" && branch == "main")),
        "it asked for nothing but the latest runs of the workflow on main, and ran nothing: {asked:?}"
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
        NightlyTests::Unreadable("the run uploaded no artifact test-results".to_string())
    );
    assert_eq!(found.jobs.len(), 1);
    let log = found.jobs[0].tail.as_deref().expect("its log was asked for, and said");
    assert!(log.starts_with("its log could not be read: HTTP 404"), "{log}");
    let other = readings.recv().await.unwrap();
    let NightlyTests::Unreadable(why) = other.found.expect("it was read").tests else {
        panic!("the artifact holds no JUnit file");
    };
    assert!(why.starts_with("the artifact test-results: "), "{why}");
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
    assert!(why.contains("could not be fetched") && why.contains("502"), "{why}");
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
