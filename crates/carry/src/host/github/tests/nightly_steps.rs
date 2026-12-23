//! The steps the runs of a nightly workflow measured at commits of main, which the watch reads from each run's artifact:
//! a reading for each commit, with when the commit was made, the work whose merge made it, and the machine each step ran
//! on; each run read once; and what cannot be read said by the reading of the workflow, as a fault or as a hindrance.

use std::collections::{BTreeMap, BTreeSet};
use std::process::{Command, Stdio};
use std::sync::Arc;

use service::{Clock, TokioClock};
use store::{MainReadings, NightlyRead, NightlyState, NightlyTest, NightlyTests};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use work::Time;
use work::timed::{Base, Reading, Source, Step};

use super::super::api::Past;
use super::fast::{job, measuring};
use super::*;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;
const NIGHT: u64 = 1_795_000_000_000;
const WORKFLOW: &str = "whole-rebuild.yml";
/// How often the watch reads in these tests, which run git and so cannot run on a paused clock: git's time limit would
/// pass as soon as the runtime waited for it.
const EVERY: Duration = Duration::from_millis(20);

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

/// A host whose project declares the workflows named, the first of which reports the steps it measured, and the runner
/// `14900k` its measurements run on.
fn declaring(workflows: &'static [&'static str]) -> impl FnOnce(&mut Config) {
    move |config| {
        measuring(config);
        config.ci.as_mut().expect("the tests' project has CI").nightly = Some(flow::agents::CiNightly {
            workflows: workflows.iter().map(|w| w.to_string()).collect(),
            results: "test-results".to_string(),
            step_seconds: vec![workflows[0].to_string()],
            tests: Vec::new(),
            start_every: std::collections::BTreeMap::new(),
        });
    }
}

/// The job that measured, on the runner of the project's own.
fn measuring_job(id: u64) -> Check {
    Check {
        labels: vec!["self-hosted".to_string(), "14900k".to_string()],
        ..job("whole-rebuild", Outcome::Passed, id)
    }
}

/// Commits on main on GitHub, one for each message, that the project's own clone does not hold yet: made in a clone of
/// the bare repository of their own and pushed, as other works merge. Each is given with the time git says it was made.
fn merged(hub: &Hub, messages: &[&str]) -> Vec<(String, u64)> {
    let other = hub.repo.data.join("other");
    if !other.exists() {
        run(
            &hub.repo.data,
            &["clone", "-q", &hub.github().bare.display().to_string(), "other"],
        );
        run(&other, &["config", "user.name", "Someone"]);
        run(&other, &["config", "user.email", "someone@example.com"]);
    }
    let mut made = Vec::new();
    for message in messages {
        let file = format!("merge-{}.txt", run(&other, &["rev-list", "--count", "HEAD"]));
        std::fs::write(other.join(&file), "x\n").expect("the file is written");
        run(&other, &["add", &file]);
        run(&other, &["commit", "-q", "-m", message]);
        let commit = run(&other, &["rev-parse", "HEAD"]);
        let time: u64 = run(&other, &["log", "-1", "--format=%ct"]).parse().expect("the time");
        made.push((commit, time));
    }
    run(&other, &["push", "-q", "origin", "main"]);
    made
}

/// Whether the project's own clone holds the commit.
fn holds(hub: &Hub, commit: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(&hub.repo.project.repo)
        .args(["cat-file", "-e", &format!("{commit}^{{commit}}")])
        .stderr(Stdio::null())
        .status()
        .expect("git runs")
        .success()
}

/// The files of an artifact, each by its path.
type Files = Vec<(String, Vec<u8>)>;

/// The next reading of the watch that is not of a workflow that cannot be read.
async fn first_readable(reads: &mut UnboundedReceiver<NightlyRead>) -> NightlyRead {
    loop {
        let read = reads.recv().await.expect("the watch goes on reading");
        if read.state != NightlyState::Unreadable {
            return read;
        }
    }
}

/// The file of seconds a run uploads, with this header and these rows, in the directory of its job, beside its JUnit.
fn artifact(seconds: &str) -> Files {
    let xml =
        r#"<testsuites><testsuite name="whole-rebuild"><testcase name="measure" time="1.0"/></testsuite></testsuites>"#;
    vec![
        ("whole-rebuild/whole-rebuild.xml".to_string(), xml.as_bytes().to_vec()),
        (
            "whole-rebuild/whole-rebuild.seconds.csv".to_string(),
            seconds.as_bytes().to_vec(),
        ),
    ]
}

/// The rows of a file of seconds: the steps `compile` and `link` of each commit, the compile taking `base` seconds and
/// another unit `1`.
fn rows(commits: &[&str], base: f64) -> String {
    let mut text = String::from("commit,command,step,unit,seconds\n");
    for commit in commits {
        text.push_str(&format!("{commit},whole-rebuild,compile,carry,{base:.4}\n"));
        text.push_str(&format!("{commit},whole-rebuild,link,,1.0000\n"));
    }
    text
}

/// What the watch of the project said: the readings of the workflows, and the steps its runs measured.
struct Watched {
    running: tokio::task::JoinHandle<()>,
    reads: UnboundedReceiver<NightlyRead>,
    steps: UnboundedReceiver<MainReadings>,
}

/// A hub whose project declares these nightly workflows, their files on main and in the engine's clone before any commit
/// a test makes on GitHub, which the clone is then to fetch.
fn hub_of(workflows: &'static [&'static str]) -> Hub {
    let hub = Hub::new().with(declaring(workflows));
    on_main_without_schedule(&hub);
    hub
}

/// The watch of the project `wf`, started by the time `NIGHT`, told each run whose steps are kept, with its workflow.
fn watching(hub: &Hub, kept: &[(&str, u64)]) -> Watched {
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    let nightly = GitHub::nightly(&hub.host, "wf", clock, EVERY);
    let (said, reads) = unbounded_channel();
    let (steps_said, steps) = unbounded_channel();
    let mut held: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for (workflow, run) in kept {
        held.entry(workflow.to_string()).or_default().insert(*run);
    }
    let running = tokio::spawn(nightly.run_reading_steps(
        held,
        move |read| {
            let _ = said.send(read);
        },
        move |run| {
            let _ = steps_said.send(run);
        },
    ));
    Watched { running, reads, steps }
}

fn step(name: &str, unit: &str, millis: u64) -> Step {
    Step {
        command: "whole-rebuild".to_string(),
        step: name.to_string(),
        unit: unit.to_string(),
        machine: Some("14900k".to_string()),
        millis,
        job: Some("whole-rebuild".to_string()),
        job_passed: Some(true),
        status: None,
    }
}

// A run that passed and measured two commits is read once, for each commit: when the commit was made and the work whose
// merge made it as git says (a commit with no work line is of no work), each step with the machine the job that reported
// it ran on. The commits are on GitHub and not yet in the project's clone, so that the reader fetches main to know them.
// The same run at the next reading is not read again. Fails where a commit, a time, a work, a machine or a step is lost
// or made up, where the commits are not found after the fetch, or where the run is read twice. Milliseconds: a
// repository on disk, GitHub in memory.
#[tokio::test]
async fn the_steps_a_run_measured_are_read_once_for_each_commit_with_its_time_its_work_and_its_machine() {
    let hub = hub_of(&[WORKFLOW]);
    let made = merged(&hub, &["Add the first\n\nWork: W11", "Add the second"]);
    let (first, second) = (&made[0], &made[1]);
    assert!(
        !holds(&hub, &first.0) && !holds(&hub, &second.0),
        "the clone does not hold them yet"
    );
    hub.github().scheduled(
        WORKFLOW,
        "main",
        run_of(5, "success", 0),
        vec![measuring_job(41)],
        Some(("test-results", artifact(&rows(&[&first.0, &second.0], 4.5)))),
    );
    let mut watched = watching(&hub, &[]);
    let read = watched.reads.recv().await.unwrap();
    assert_eq!(
        read.state,
        NightlyState::CadenceUnknown,
        "a workflow with one run has no cadence yet"
    );
    let said = watched.steps.recv().await.expect("the steps of the run were said");
    let reading = |(commit, time): &(String, u64), work: Option<u64>| {
        Reading {
            asking: "nightly/5".to_string(),
            source: Source::Nightly,
            commit: commit.clone(),
            workflow: WORKFLOW.to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            jobs: Vec::new(),
            tests: Vec::new(),
            base: Some(Base {
                commit: commit.clone(),
                time: time * 1000,
                work,
            }),
            steps: vec![step("compile", "carry", 4_500), step("link", "", 1_000)],
            run: None,
            picked: None,
            measured_slice: None,
        }
        .normalised()
    };
    assert_eq!(
        said,
        MainReadings {
            project: "wf".to_string(),
            workflow: WORKFLOW.to_string(),
            run: 5,
            readings: vec![reading(first, Some(11)), reading(second, None)],
        }
    );
    assert!(holds(&hub, &first.0) && holds(&hub, &second.0), "main was fetched");
    let jobs_before = (hub.github().calls().iter()).filter(|call| **call == "jobs").count();
    // The run at the next reading, and the next, is not read again.
    for _ in 0..2 {
        let again = watched.reads.recv().await.unwrap();
        assert!(again.same_as(&read), "the reading says the same");
        assert!(watched.steps.try_recv().is_err(), "the run is read once");
    }
    let calls = hub.github().calls();
    assert_eq!(
        calls.iter().filter(|call| **call == "artifact").count(),
        1,
        "the artifact of the run was fetched once: {calls:?}"
    );
    assert_eq!((calls.iter()).filter(|call| **call == "jobs").count(), jobs_before);
    watched.running.abort();
}

// A run the store holds the steps of is not read; one it does not hold is, though an older run it holds the steps of is
// there, and a run that has not ended is not read until it has. Fails where the runs the store holds are read again
// after the engine starts, where a run it holds nothing of is passed over because a newer one is held, or where a run
// that is still going is read. Milliseconds.
#[tokio::test]
async fn the_runs_the_store_holds_are_not_read_again_and_a_run_that_has_not_ended_waits() {
    let hub = hub_of(&[WORKFLOW]);
    let made = merged(&hub, &["Add the first", "Add the second"]);
    for (id, days, commit) in [(4, 2, &made[0].0), (5, 1, &made[0].0), (6, 0, &made[1].0)] {
        hub.github().scheduled(
            WORKFLOW,
            "main",
            run_of(id, "success", days),
            vec![measuring_job(40 + id)],
            Some(("test-results", artifact(&rows(&[commit], 4.0)))),
        );
    }
    let mut going = run_of(7, "success", 0);
    going.completed = false;
    going.conclusion = None;
    going.ended = None;
    hub.github().scheduled(WORKFLOW, "main", going, Vec::new(), None);
    let mut watched = watching(&hub, &[(WORKFLOW, 4), (WORKFLOW, 5)]);
    let _ = watched.reads.recv().await.unwrap();
    let said = watched.steps.recv().await.expect("the steps of run 6 were said");
    assert_eq!(
        said.run, 6,
        "the runs 4 and 5 are in the store already, and run 7 has not ended"
    );
    assert!(watched.steps.try_recv().is_err());
    watched.running.abort();

    // The store holds the newer run 6 and not the older run 5, which an earlier reading could not read before the engine
    // stopped: run 5 is read, where the runs the store holds are told by their numbers and not by the newest of them.
    let mut watched = watching(&hub, &[(WORKFLOW, 4), (WORKFLOW, 6)]);
    let _ = watched.reads.recv().await.unwrap();
    let said = watched.steps.recv().await.expect("the steps of run 5 were said");
    assert_eq!(said.run, 5, "run 5 is older than run 6 and is not in the store");
    assert!(
        watched.steps.try_recv().is_err(),
        "runs 4 and 6 are in the store, run 7 has not ended"
    );
    watched.running.abort();
}

// A run that failed after it measured some commits uploaded the rows it had, and they are kept, since a commit measured
// is measured whatever the run's red says of the ones that were not; a run that failed and uploaded no file of seconds is
// passed over, since its red says why; the next run is read. The steps kept say that their job failed. Fails where the rows
// of a failed run are dropped, where the steps do not say their job failed, or where a failed run with no file of seconds
// is taken for a fault of the reading. Milliseconds.
#[tokio::test]
async fn the_rows_a_run_that_failed_uploaded_are_kept_and_a_failed_run_with_none_is_passed_over() {
    let hub = hub_of(&[WORKFLOW]);
    let made = merged(&hub, &["Add the first\n\nWork: W3", "Add the second\n\nWork: W4"]);
    let failing = Check {
        outcome: Outcome::Failed("failure".into()),
        ..measuring_job(41)
    };
    // What the script writes where it measured one commit and could not another.
    let failed_xml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/whole-rebuild-failed.xml"
    ));
    let mut files = artifact(&rows(&[&made[0].0], 4.0));
    files[0].1 = failed_xml.as_bytes().to_vec();
    hub.github().scheduled(
        WORKFLOW,
        "main",
        run_of(5, "failure", 1),
        vec![failing.clone()],
        Some(("test-results", files)),
    );
    let only_xml = vec![(
        "whole-rebuild/whole-rebuild.xml".to_string(),
        failed_xml.as_bytes().to_vec(),
    )];
    hub.github().scheduled(
        WORKFLOW,
        "main",
        run_of(6, "failure", 0),
        vec![failing],
        Some(("test-results", only_xml)),
    );
    let mut watched = watching(&hub, &[]);
    let read = watched.reads.recv().await.unwrap();
    assert_eq!(
        read.state,
        NightlyState::Failed,
        "the workflow is red whatever was read of its steps"
    );
    // Its red names the commit that was not measured, as the failed case of its file does.
    let found = read.found.as_ref().expect("why it failed was read");
    assert_eq!(
        found.tests,
        NightlyTests::Read {
            failed: vec![NightlyTest {
                unit: "whole-rebuild".to_string(),
                name: "whole rebuild of 001fb04967aabffd432f11ca4d1c8cc8141b5390".to_string(),
            }],
            unbuilt: Vec::new(),
            more: 0,
        }
    );
    let said = watched
        .steps
        .recv()
        .await
        .expect("the rows of the failed run were said");
    assert_eq!((said.run, said.readings.len()), (5, 1));
    assert_eq!(said.readings[0].commit, made[0].0);
    assert_eq!(said.readings[0].base.as_ref().and_then(|base| base.work), Some(3));
    // A reading of main has no jobs, so each of its steps keeps the job that reported it and the result of that job, which
    // failed here.
    let steps = &said.readings[0].steps;
    assert!(!steps.is_empty());
    assert!(
        steps
            .iter()
            .all(|step| step.job.as_deref() == Some("whole-rebuild") && step.job_passed == Some(false)),
        "{steps:?}"
    );
    assert!(
        watched.steps.try_recv().is_err(),
        "the run that failed with no file of seconds said none"
    );
    assert_eq!(
        read.run.as_ref().map(|run| run.id),
        Some(6),
        "the reading rests on the newest run that failed"
    );
    watched.running.abort();
}

// What of a run that passed cannot be read is said by the reading of the workflow, as one that cannot be read and does
// not pass by itself: the artifact missing, a file of seconds missing, a file that is not as the header says, a row that
// names no whole commit, a commit git does not know even after main is fetched, and a job that ran on no machine the
// declaration names. The reading names the run and the cause, and the run is not read again. Fails where such a run is
// taken for one that measured nothing, where the cause is not said, or where the same run is read each hour.
// Milliseconds.
#[tokio::test]
async fn what_a_run_that_passed_uploaded_and_cannot_be_read_is_said_as_a_fault_of_its_reading_and_read_once() {
    let unknown = "0123456789abcdef0123456789abcdef01234567";
    let hosted = Check {
        labels: vec!["ubuntu-latest".to_string()],
        ..job("whole-rebuild", Outcome::Passed, 41)
    };
    let cases: Vec<(&str, Option<Files>, Check, &str)> = vec![
        ("no artifact", None, measuring_job(41), "RUN-ARTIFACT-MISSING"),
        (
            "no file of seconds",
            Some(artifact("")[..1].to_vec()),
            measuring_job(41),
            "holds no file of seconds",
        ),
        (
            "a header that is another's",
            Some(artifact("command,step,unit,seconds\nwhole-rebuild,compile,carry,4.0\n")),
            measuring_job(41),
            "its header is",
        ),
        (
            "a commit that is no whole name",
            Some(artifact(&rows(&["--all"], 4.0))),
            measuring_job(41),
            "is no commit's whole name",
        ),
        (
            "a commit git does not know",
            Some(artifact(&rows(&[unknown], 4.0))),
            measuring_job(41),
            "git does not know a commit the run measured",
        ),
        (
            "a job on no machine named",
            Some(artifact(&rows(&[unknown], 4.0))),
            hosted,
            "ran on no runner the declaration names",
        ),
    ];
    for (what, files, job, why) in cases {
        let hub = hub_of(&[WORKFLOW]);
        hub.github().scheduled(
            WORKFLOW,
            "main",
            run_of(5, "success", 0),
            vec![job],
            files.map(|files| ("test-results", files)),
        );
        let mut watched = watching(&hub, &[]);
        let read = watched.reads.recv().await.unwrap();
        assert_eq!(read.state, NightlyState::Unreadable, "{what}");
        assert!(!read.held, "{what}: no wait mends it");
        assert_eq!(read.run, None, "{what}");
        let said = read.why.as_deref().unwrap_or_default();
        assert!(said.starts_with("run 5: ") && said.contains(why), "{what}: {said}");
        assert!(
            watched.steps.try_recv().is_err(),
            "{what}: nothing was said of its steps"
        );
        let again = watched.reads.recv().await.unwrap();
        assert!(again.same_as(&read), "{what}: it says the same at the next reading");
        let fetched = (hub.github().calls().iter())
            .filter(|call| **call == "artifact")
            .count();
        assert!(fetched <= 1, "{what}: the run is read once, not each hour ({fetched})");
        watched.running.abort();
    }
}

// What GitHub's limit, its own fault or the network kept from being read of a run that passed is read again at the next
// reading: the workflow is said unreadable and held for now, and read as it is once GitHub gives the artifact, with the
// steps said then. Fails where a hindrance is kept as the run's own fault, or where the run is never read again.
// Milliseconds.
#[tokio::test]
async fn what_a_fault_of_github_kept_from_being_read_of_a_run_is_read_again_at_the_next_reading() {
    let hub = hub_of(&[WORKFLOW]);
    let made = merged(&hub, &["Add the first"]);
    hub.github().refuse_artifact(Some("HTTP 502: Bad Gateway"));
    hub.github().scheduled(
        WORKFLOW,
        "main",
        run_of(5, "success", 0),
        vec![measuring_job(41)],
        Some(("test-results", artifact(&rows(&[&made[0].0], 4.0)))),
    );
    let mut watched = watching(&hub, &[]);
    let kept_back = watched.reads.recv().await.unwrap();
    assert_eq!(kept_back.state, NightlyState::Unreadable);
    assert!(kept_back.held, "a fault of GitHub's passes by itself");
    let said = kept_back.why.as_deref().unwrap_or_default();
    assert!(said.starts_with("run 5: ") && said.contains("502"), "{said}");
    assert!(watched.steps.try_recv().is_err());
    hub.github().refuse_artifact(None);
    let read = first_readable(&mut watched.reads).await;
    assert_eq!(
        read.state,
        NightlyState::CadenceUnknown,
        "it is read as it is once GitHub gives the artifact"
    );
    let steps = watched
        .steps
        .recv()
        .await
        .expect("the steps are said once the run is read");
    assert_eq!((steps.run, steps.readings.len()), (5, 1));
    watched.running.abort();
}

// Main is fetched where git lacks a commit a run measured, and a fetch that fails as the network does, which passes by
// itself, only keeps the run from being read for now: the workflow is said unreadable and held, and the run is read again
// at the next reading. A fetch that fails for another cause, here a repository that is not there, is a fault of the
// reading that no wait mends: it is said once and the run is not read again. Fails where a failed fetch of either kind is
// taken for the other, or where the run read again is never fetched again. Milliseconds.
#[tokio::test]
async fn a_run_whose_commits_could_not_be_fetched_is_read_again_where_the_failure_passes_by_itself_and_not_otherwise() {
    let cases = [
        ("a connection refused", "http://127.0.0.1:1/repository.git", true),
        ("a repository that is not there", "/no/such/repository.git", false),
    ];
    for (what, url, passes) in cases {
        let hub = hub_of(&[WORKFLOW]).with(move |config| config.url = url.to_string());
        let made = merged(&hub, &["Add the first"]);
        hub.github().scheduled(
            WORKFLOW,
            "main",
            run_of(5, "success", 0),
            vec![measuring_job(41)],
            Some(("test-results", artifact(&rows(&[&made[0].0], 4.0)))),
        );
        let mut watched = watching(&hub, &[]);
        let read = watched.reads.recv().await.unwrap();
        assert_eq!(read.state, NightlyState::Unreadable, "{what}");
        assert_eq!(read.held, passes, "{what}");
        let said = read.why.as_deref().unwrap_or_default();
        assert!(
            said.starts_with("run 5: ") && said.contains("could not be fetched"),
            "{what}: {said}"
        );
        assert!(
            watched.steps.try_recv().is_err(),
            "{what}: nothing was said of its steps"
        );
        watched.reads.recv().await.unwrap();
        let fetched = (hub.github().calls().iter())
            .filter(|call| **call == "artifact")
            .count();
        match passes {
            true => assert!(fetched >= 2, "{what}: the run is read again ({fetched})"),
            false => assert_eq!(fetched, 1, "{what}: the run is read once ({fetched})"),
        }
        watched.running.abort();
    }
}

// A workflow that does not report its steps is not read for them, though its runs hold a file of seconds, and a watch
// started with no place to say them reads none of any workflow: the declaration says which workflows report. Fails where
// every nightly workflow is read for steps, or where a watch that has nowhere to say them still fetches the artifacts.
// Milliseconds.
#[tokio::test]
async fn only_the_workflows_that_report_steps_are_read_for_them() {
    let hub = hub_of(&["other.yml", WORKFLOW]);
    let made = merged(&hub, &["Add the first"]);
    // The steps of `other.yml` are reported (the declaration names the first); those of the second are not.
    for workflow in ["other.yml", WORKFLOW] {
        hub.github().scheduled(
            workflow,
            "main",
            run_of(if workflow == "other.yml" { 5 } else { 6 }, "success", 0),
            vec![measuring_job(41)],
            Some(("test-results", artifact(&rows(&[&made[0].0], 4.0)))),
        );
    }
    let mut watched = watching(&hub, &[]);
    let (first, second) = (watched.reads.recv().await.unwrap(), watched.reads.recv().await.unwrap());
    assert_eq!(
        (first.workflow.as_str(), second.workflow.as_str()),
        ("other.yml", WORKFLOW)
    );
    let said = watched
        .steps
        .recv()
        .await
        .expect("the workflow that reports steps said them");
    assert_eq!((said.workflow.as_str(), said.run), ("other.yml", 5));
    assert!(
        watched.steps.try_recv().is_err(),
        "the workflow that does not report steps said none"
    );
    watched.running.abort();
    // A watch that is given nowhere to say the steps does not fetch an artifact for them.
    let hub = hub_of(&[WORKFLOW]);
    hub.github().scheduled(
        WORKFLOW,
        "main",
        run_of(5, "success", 0),
        vec![measuring_job(41)],
        Some(("test-results", artifact(&rows(&[&made[0].0], 4.0)))),
    );
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    let nightly = GitHub::nightly(&hub.host, "wf", clock, EVERY);
    let (said, mut reads) = unbounded_channel();
    let running = tokio::spawn(nightly.run(move |read| {
        let _ = said.send(read);
    }));
    let read = reads.recv().await.unwrap();
    assert_eq!(read.state, NightlyState::CadenceUnknown);
    assert!(!hub.github().calls().contains(&"artifact"), "no artifact was fetched");
    running.abort();
}

// A time in a file of seconds that the store cannot keep (the store's integers are signed 64-bit, SQLite's own: a step
// of more than 9.2e15 seconds is none a clock measured) is a fault of the run's file, said by the reading of the
// workflow as the other faults of a file are, and never passed on to the store, where keeping it would fail and stop
// the engine. Reference: SQLite's INTEGER is a signed 64-bit integer (sqlite.org/datatype3.html); the engine keeps a
// step's time in milliseconds. Fails where such a row is read as steps. Milliseconds.
#[tokio::test]
async fn a_time_the_store_cannot_keep_is_a_fault_of_the_file_and_no_steps_are_said() {
    let unknown = "0123456789abcdef0123456789abcdef01234567";
    for (what, seconds) in [("1e16 seconds", "1e16"), ("1e300 seconds", "1e300")] {
        let hub = hub_of(&[WORKFLOW]);
        let file = format!("commit,command,step,unit,seconds\n{unknown},whole-rebuild,total,,{seconds}\n");
        hub.github().scheduled(
            WORKFLOW,
            "main",
            run_of(5, "success", 0),
            vec![measuring_job(41)],
            Some(("test-results", artifact(&file))),
        );
        let mut watched = watching(&hub, &[]);
        let read = watched.reads.recv().await.unwrap();
        assert_eq!(read.state, NightlyState::Unreadable, "{what}");
        assert!(!read.held, "{what}: no wait mends it");
        let said = read.why.as_deref().unwrap_or_default();
        assert!(
            said.starts_with("run 5: ") && said.contains("seconds"),
            "{what}: {said}"
        );
        assert!(
            watched.steps.try_recv().is_err(),
            "{what}: nothing was said of its steps"
        );
        watched.running.abort();
    }
}
