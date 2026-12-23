//! The nightly workflows the engine starts itself on main (`start_every` of a project's declaration): when a start is due,
//! by the runs and the starts kept alone; and the watch that starts a workflow where one is due, keeps each start before
//! it is sent and again once it is answered, makes none twice, starts none the declaration does not name, and says what it
//! could not start.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use service::{Clock, TokioClock};
use store::{NightlyRead, NightlyStart, NightlyState, StartAnswer};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use work::Time;

use super::super::api::Past;
use super::super::nightly::{Keeping, Starts, classify, start_due};
use super::fast::{clippy_log, job, junit_green};
use super::*;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;
const NIGHT: u64 = 1_795_000_000_000;

/// A run of a workflow: its number, how it ended (`None` for one still going) and when it began, in milliseconds since
/// 1970; it ended an hour after.
fn run(id: u64, conclusion: Option<&str>, started: u64) -> Past {
    Past {
        id,
        url: format!("https://github.example/actions/runs/{id}"),
        commit: format!("commit-{id}"),
        completed: conclusion.is_some(),
        conclusion: conclusion.map(str::to_string),
        started,
        ended: conclusion.map(|_| started + HOUR),
    }
}

/// A run that ended `how`, which began this long before `NIGHT`.
fn before(id: u64, how: &str, ago: u64) -> Past {
    run(id, Some(how), NIGHT - ago)
}

/// The starts the watch keeps, in memory, in the order it kept them; where it is told to, none is kept.
#[derive(Default)]
pub(super) struct MemoryStarts {
    rows: Mutex<Vec<NightlyStart>>,
    refuses: Mutex<Option<String>>,
}

impl MemoryStarts {
    /// Starts kept before: what a store holds as the engine starts.
    fn holding(rows: Vec<NightlyStart>) -> MemoryStarts {
        MemoryStarts {
            rows: Mutex::new(rows),
            refuses: Mutex::new(None),
        }
    }

    fn rows(&self) -> Vec<NightlyStart> {
        self.rows.lock().expect("the rows are not held by a panic").clone()
    }

    /// The answers kept, in order, of the workflow.
    fn answers(&self, workflow: &str) -> Vec<StartAnswer> {
        (self.rows().iter())
            .filter(|row| row.workflow == workflow)
            .map(|row| row.answer)
            .collect()
    }

    /// Refuses to keep a row, with these words.
    fn refuse(&self, why: &str) {
        *self.refuses.lock().expect("the words are not held by a panic") = Some(why.to_string());
    }
}

impl Starts for MemoryStarts {
    fn of_project(&self, project: &str) -> Result<Vec<NightlyStart>, String> {
        Ok((self.rows().into_iter()).filter(|row| row.project == project).collect())
    }

    fn keep(&self, row: &NightlyStart) -> Result<(), String> {
        if let Some(why) = self.refuses.lock().expect("the words are not held by a panic").clone() {
            return Err(why);
        }
        self.rows
            .lock()
            .expect("the rows are not held by a panic")
            .push(row.clone());
        Ok(())
    }
}

/// A row as the watch of the project `wf` keeps it for the workflow, after the run of this number.
fn row(workflow: &str, after_run: u64, answer: StartAnswer) -> NightlyStart {
    NightlyStart {
        project: "wf".to_string(),
        workflow: workflow.to_string(),
        after_run,
        at: Time(NIGHT),
        answer,
        why: match answer {
            StartAnswer::Failed => Some("HTTP 422".to_string()),
            _ => None,
        },
    }
}

// Reference: the decision the engine starts a nightly workflow that declares a period when its latest run is that old: a
// start is due after the latest run of any kind, by the run's number (0 for none) the starts are kept under, when none
// is under way and the latest run began the period ago or longer; where one is under way, or the latest began less long
// ago, none is due. Fails where a start is due while a run goes, a day early, or for the wrong run.
#[test]
fn a_start_is_due_when_the_latest_run_began_the_period_ago_and_none_goes() {
    let none: &[Past] = &[];
    assert_eq!(
        start_due(none, "nightly.yml", WEEK, NIGHT, &[], false),
        Some(0),
        "a workflow that never ran is started"
    );
    let runs = [before(1, "success", 9 * DAY), before(2, "success", WEEK)];
    assert_eq!(
        start_due(&runs, "nightly.yml", WEEK, NIGHT, &[], false),
        Some(2),
        "the week to the millisecond, after the latest run"
    );
    assert_eq!(
        start_due(&runs, "nightly.yml", WEEK, NIGHT - 1, &[], false),
        None,
        "a millisecond short of it"
    );
    let going = [before(1, "success", 9 * DAY), run(2, None, NIGHT - 8 * DAY)];
    assert_eq!(
        start_due(&going, "nightly.yml", WEEK, NIGHT, &[], false),
        None,
        "a run that is under way is not started again, however long ago it began"
    );
    let manual = [before(3, "success", 2 * DAY), before(2, "success", 8 * DAY)];
    assert_eq!(
        start_due(&manual, "nightly.yml", WEEK, NIGHT, &[], false),
        None,
        "a run of any kind, as the one of the highest number, is the latest, however the runs are listed"
    );
}

// Reference: the decision a-merge-request-is-kept-before-it-is-sent's kind of record: a start kept under the number of the
// run it is due after is not made again whether GitHub took it, the answer was not kept, or the request is lost with the
// engine; only one kept as not succeeded is made again, and only for the same run: the rows of another run or another
// workflow hold nothing back. Fails where a start in doubt is made again, a start that did not succeed is not, or a row
// of another run or workflow holds it back.
#[test]
fn a_start_kept_for_a_run_is_not_made_again_unless_it_did_not_succeed() {
    let runs = [before(2, "success", 8 * DAY)];
    let due = |kept: &[NightlyStart]| start_due(&runs, "nightly.yml", WEEK, NIGHT, kept, false);
    assert_eq!(due(&[]), Some(2));
    assert_eq!(
        due(&[row("nightly.yml", 2, StartAnswer::Asked)]),
        None,
        "asked, with no answer"
    );
    assert_eq!(
        due(&[
            row("nightly.yml", 2, StartAnswer::Asked),
            row("nightly.yml", 2, StartAnswer::Accepted)
        ]),
        None,
        "taken"
    );
    assert_eq!(
        due(&[
            row("nightly.yml", 2, StartAnswer::Asked),
            row("nightly.yml", 2, StartAnswer::Failed)
        ]),
        Some(2),
        "asked and not succeeded"
    );
    assert_eq!(
        due(&[
            row("nightly.yml", 2, StartAnswer::Asked),
            row("nightly.yml", 2, StartAnswer::Failed),
            row("nightly.yml", 2, StartAnswer::Asked),
        ]),
        None,
        "asked again, with no answer"
    );
    assert_eq!(
        due(&[row("nightly.yml", 1, StartAnswer::Accepted)]),
        Some(2),
        "a start for an earlier run"
    );
    assert_eq!(
        due(&[row("soak.yml", 2, StartAnswer::Accepted)]),
        Some(2),
        "a start of another workflow"
    );
}

// Reference: the owner's answer to the question start-again-after-an-unexplained-red: where the latest run failed with
// no failed test or unbuilt unit to say why, and the run before it did not fail, the workflow is started again at once,
// before its period; a second failure in a row, a failure with something to name, and a latest run that did not fail are
// not. Fails where a failure the first time is left red until the period, where a second in a row is started again, or
// where a failure with a test to name, or a pass, is.
#[test]
fn a_run_that_failed_with_nothing_to_name_is_started_again_once() {
    let after_pass = [before(1, "success", 2 * DAY), before(2, "failure", DAY)];
    let due = |runs: &[Past], unnamed: bool| start_due(runs, "nightly.yml", WEEK, NIGHT, &[], unnamed);
    assert_eq!(
        due(&after_pass, true),
        Some(2),
        "the first failure, with nothing to name, in a day"
    );
    assert_eq!(
        due(&after_pass, false),
        None,
        "a failure with something to name waits for its period"
    );
    let twice = [
        before(1, "success", 3 * DAY),
        before(2, "failure", 2 * DAY),
        before(3, "failure", DAY),
    ];
    assert_eq!(due(&twice, true), None, "the second failure in a row is red");
    let only = [before(1, "timed_out", DAY)];
    assert_eq!(
        due(&only, true),
        Some(1),
        "a first run that failed has no run before it that did"
    );
    let passed = [before(1, "failure", 3 * DAY), before(2, "success", DAY)];
    assert_eq!(due(&passed, true), None, "the latest run did not fail");
    let cancelled = [
        before(1, "success", 3 * DAY),
        before(2, "failure", 2 * DAY),
        before(3, "cancelled", DAY),
    ];
    assert_eq!(
        due(&cancelled, true),
        None,
        "the latest run, which judged nothing, did not fail"
    );
    let kept = [
        row("nightly.yml", 2, StartAnswer::Asked),
        row("nightly.yml", 2, StartAnswer::Accepted),
    ];
    assert_eq!(
        start_due(&after_pass, "nightly.yml", WEEK, NIGHT, &kept, true),
        None,
        "the start for this failed run is made already"
    );
}

// Reference: the engine starts the workflow, so it knows its pace: a workflow with one run that passed is passed while the
// run is within the time its declaration gives, and has not run as usual after it, where one the schedule runs has no
// pace to judge by. Fails where a start is judged by a gap it has not got.
#[test]
fn a_workflow_the_engine_starts_has_the_pace_its_declaration_gives_from_its_first_run() {
    let once = [before(1, "success", 3 * DAY)];
    assert_eq!(classify(&once, NIGHT, "main", Some(WEEK)).state, NightlyState::Passed);
    assert_eq!(classify(&once, NIGHT, "main", None).state, NightlyState::CadenceUnknown);
    let late = classify(&once, NIGHT + 5 * DAY, "main", Some(WEEK));
    assert_eq!(late.state, NightlyState::NotRun);
    assert_eq!(
        late.why.as_deref(),
        Some("its latest run began longer ago than the 7d the engine starts it after")
    );
    let longer = [
        before(1, "success", 20 * DAY),
        before(2, "success", 10 * DAY),
        before(3, "success", 0),
    ];
    let within = classify(&longer, NIGHT + 9 * DAY, "main", Some(WEEK));
    assert_eq!(
        within.state,
        NightlyState::Passed,
        "its own longest gap, 10d, where that is longer than the 7d, and 9d is within it"
    );
    let past = classify(&longer, NIGHT + 11 * DAY, "main", Some(WEEK));
    assert_eq!(past.state, NightlyState::NotRun);
    assert_eq!(
        past.why.as_deref(),
        Some("its latest run began longer ago than the longest gap between its recent runs, 10d")
    );
}

/// A host whose declaration names these workflows, those of `every` among them started by the engine, each with its time
/// in seconds, and which uploads their results in `test-results`.
fn declaring(workflows: &[&str], every: &[(&str, u64)]) -> impl FnOnce(&mut Config) {
    let workflows: Vec<String> = workflows.iter().map(|w| w.to_string()).collect();
    let every: BTreeMap<String, String> = every
        .iter()
        .map(|(workflow, seconds)| (workflow.to_string(), format!("{seconds}s")))
        .collect();
    move |config| {
        config.ci.as_mut().expect("the tests' project has CI").nightly = Some(flow::agents::CiNightly {
            workflows,
            results: "test-results".to_string(),
            step_seconds: Vec::new(),
            tests: Vec::new(),
            start_every: every,
        });
    }
}

/// What the watch of the project `wf` says and keeps, reading from `NIGHT` by a clock the runtime's paused clock moves.
struct Watched {
    running: tokio::task::JoinHandle<()>,
    reads: UnboundedReceiver<NightlyRead>,
    starts: Arc<MemoryStarts>,
}

/// The watch of the project `wf` that keeps its starts in `starts`.
fn watching(hub: &Hub, starts: Arc<MemoryStarts>) -> Watched {
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    let nightly = GitHub::nightly(&hub.host, "wf", clock, NIGHTLY_EVERY);
    let (said, reads) = unbounded_channel();
    let kept = starts.clone();
    on_main_without_schedule(hub);
    let running = tokio::spawn(holding_the_clock(nightly.run_reading(
        move |read| {
            let _ = said.send(read);
        },
        Keeping::new(BTreeMap::new(), |_| {}),
        Keeping::new(BTreeMap::new(), |_| {}),
        kept,
    )));
    Watched { running, reads, starts }
}

const WEEKLY: u64 = 7 * 86_400;

/// Lets the watch, which a clock that is stopped keeps from going on by itself, finish what it does without waiting.
async fn idle() {
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
}

// Reference: decision the-engine-starts-a-nightly-workflow-that-declares-a-period-when-its-latest-run-is-that-old, and
// the principle that every effect is recorded before it is done: a workflow of `start_every` that never ran is started on
// main with no inputs, once, the request kept as asked before it is sent and as accepted after, no reading said while the
// start goes through, and the run it made read at the next reading without a second start. Fails where nothing is started,
// where the row is kept after the request or not at all, where the start is made twice, or where a reading that does not
// know the run says the workflow has not run.
#[tokio::test(start_paused = true)]
async fn a_workflow_the_engine_starts_that_never_ran_is_started_once_with_the_start_kept_before_it_is_sent() {
    let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
    let starts = Arc::new(MemoryStarts::default());
    let kept_when_sent = Arc::new(Mutex::new(None));
    let (seen, ledger) = (kept_when_sent.clone(), starts.clone());
    hub.github().on_dispatch(move || {
        *seen.lock().expect("not held by a panic") = Some(ledger.answers("nightly.yml"));
    });
    hub.github().starting("nightly.yml", run(1, None, NIGHT));
    let mut watched = watching(&hub, starts);
    idle().await;
    assert_eq!(
        hub.github().started(),
        [("nightly.yml".to_string(), "main".to_string())]
    );
    assert_eq!(
        *kept_when_sent.lock().expect("not held by a panic"),
        Some(vec![StartAnswer::Asked]),
        "the start was kept as asked when the request was sent"
    );
    assert_eq!(
        watched.starts.answers("nightly.yml"),
        [StartAnswer::Asked, StartAnswer::Accepted]
    );
    assert!(
        watched.reads.try_recv().is_err(),
        "a start that went through says nothing: what it made is read at the next reading"
    );
    assert_eq!(watched.starts.rows()[0].after_run, 0, "it was due after no run");
    tokio::time::advance(NIGHTLY_EVERY).await;
    let read = watched.reads.recv().await.expect("it reads at the next reading");
    assert_eq!(read.run.as_ref().map(|run| run.id), Some(1), "the run the start made");
    assert_eq!(read.state, NightlyState::NotRun);
    assert_eq!(read.why.as_deref(), Some("none of its runs on main has ended yet"));
    assert_eq!(
        hub.github().started().len(),
        1,
        "no second start for the run that is under way"
    );
    watched.running.abort();
}

// Reference: the principle that an engine may stop at any step and goes on from its records: an engine that stopped after
// keeping a start as asked, with the run not listed, and one that stopped after the start was accepted, each make no
// second start when the watch begins again with the rows the first kept, and the workflow, whose latest run is a week old
// and whose start is kept, reads as not having run as usual. Fails where the watch makes the same start again.
#[tokio::test(start_paused = true)]
async fn a_watch_that_begins_with_the_starts_a_stopped_engine_kept_makes_none_of_them_again() {
    for kept in [
        vec![row("nightly.yml", 4, StartAnswer::Asked)],
        vec![
            row("nightly.yml", 4, StartAnswer::Asked),
            row("nightly.yml", 4, StartAnswer::Accepted),
        ],
    ] {
        let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
        hub.github()
            .scheduled("nightly.yml", "main", before(4, "success", 8 * DAY), Vec::new(), None);
        hub.github().starting("nightly.yml", run(5, None, NIGHT));
        let mut watched = watching(&hub, Arc::new(MemoryStarts::holding(kept.clone())));
        let read = watched.reads.recv().await.expect("it reads as it starts");
        idle().await;
        assert_eq!(hub.github().started(), [], "{kept:?}: nothing is started again");
        assert_eq!(read.state, NightlyState::NotRun, "{kept:?}");
        assert_eq!(
            read.why.as_deref(),
            Some("its latest run began longer ago than the 7d the engine starts it after"),
            "{kept:?}: a start that is in doubt is told by the workflow's not having run"
        );
        assert_eq!(watched.starts.rows(), kept, "{kept:?}: nothing is kept either");
        watched.running.abort();
    }
}

// Reference: acceptance of the plan: a workflow of `start_every` whose latest run began less than its time ago is not
// started and reads as passed; one whose latest run began more than that is started, with the start kept under that run's
// number. Fails where either is wrong.
#[tokio::test(start_paused = true)]
async fn a_workflow_is_started_only_once_its_latest_run_is_as_old_as_the_time_the_declaration_gives() {
    let hub = Hub::new().with(declaring(
        &["nightly.yml", "soak.yml"],
        &[("nightly.yml", WEEKLY), ("soak.yml", WEEKLY)],
    ));
    hub.github()
        .scheduled("nightly.yml", "main", before(4, "success", 3 * DAY), Vec::new(), None);
    hub.github()
        .scheduled("soak.yml", "main", before(9, "success", 8 * DAY), Vec::new(), None);
    hub.github().starting("soak.yml", run(10, None, NIGHT));
    let mut watched = watching(&hub, Arc::new(MemoryStarts::default()));
    let read = watched
        .reads
        .recv()
        .await
        .expect("the workflow that is not due is read");
    assert_eq!(
        (read.workflow.as_str(), read.state),
        ("nightly.yml", NightlyState::Passed)
    );
    idle().await;
    assert_eq!(hub.github().started(), [("soak.yml".to_string(), "main".to_string())]);
    let rows = watched.starts.rows();
    assert_eq!(rows.iter().map(|row| row.after_run).collect::<Vec<_>>(), [9, 9]);
    assert!(
        rows.iter()
            .all(|row| row.workflow == "soak.yml" && row.project == "wf" && row.at == Time(NIGHT))
    );
    watched.running.abort();
}

// Reference: the declaration's own words: only the workflows `start_every` names are started by the engine. A workflow the
// schedule runs, however old its runs, is never started; nor is one where the watch is given no place to keep starts.
// Fails where a workflow that names no time is started.
#[tokio::test(start_paused = true)]
async fn a_workflow_the_declaration_does_not_say_the_engine_starts_is_never_started() {
    let hub = Hub::new().with(declaring(&["nightly.yml", "soak.yml"], &[("soak.yml", WEEKLY)]));
    for (id, ago) in [(3, 40), (4, 30)] {
        hub.github().scheduled(
            "nightly.yml",
            "main",
            before(id, "success", ago * DAY),
            Vec::new(),
            None,
        );
    }
    hub.github()
        .scheduled("soak.yml", "main", before(9, "success", DAY), Vec::new(), None);
    hub.github().starting("nightly.yml", run(5, None, NIGHT));
    let mut watched = watching(&hub, Arc::new(MemoryStarts::default()));
    let mut reads = vec![watched.reads.recv().await.expect("a reading")];
    reads.push(watched.reads.recv().await.expect("a reading"));
    idle().await;
    assert_eq!(hub.github().started(), [], "nothing is started");
    assert!(watched.starts.rows().is_empty());
    assert!(
        reads
            .iter()
            .any(|read| read.workflow == "nightly.yml" && read.state == NightlyState::NotRun)
    );
    watched.running.abort();
    // A watch given no place to keep starts starts none, though the declaration names a time.
    let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
    for (id, ago) in [(3, 40), (4, 30)] {
        hub.github().scheduled(
            "nightly.yml",
            "main",
            before(id, "success", ago * DAY),
            Vec::new(),
            None,
        );
    }
    hub.github().starting("nightly.yml", run(5, None, NIGHT));
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    let (said, mut reads) = unbounded_channel();
    let running = tokio::spawn(GitHub::nightly(&hub.host, "wf", clock, NIGHTLY_EVERY).run(move |read| {
        let _ = said.send(read);
    }));
    let read = reads.recv().await.expect("a reading");
    assert_eq!(read.state, NightlyState::NotRun);
    assert_eq!(hub.github().started(), []);
    running.abort();
}

// Reference: the state GitHub gives a workflow: one turned off by hand is not started, whatever its runs, and reads as off;
// nothing is kept of a start that was not asked for; the state is asked once. Fails where a workflow that is off is
// dispatched, or its state is asked twice for the one reading.
#[tokio::test(start_paused = true)]
async fn a_workflow_that_is_turned_off_is_not_started_and_reads_as_off() {
    let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
    hub.github()
        .scheduled("nightly.yml", "main", before(4, "success", 8 * DAY), Vec::new(), None);
    hub.github().set_state("nightly.yml", "disabled_manually");
    let mut watched = watching(&hub, Arc::new(MemoryStarts::default()));
    let read = watched.reads.recv().await.expect("a reading");
    idle().await;
    assert_eq!(read.state, NightlyState::Off);
    assert_eq!(hub.github().started(), []);
    assert!(watched.starts.rows().is_empty(), "no start was asked for");
    let states = (hub.github().asked().iter())
        .filter(|asked| matches!(asked, Asked::State { .. }))
        .count();
    assert_eq!(
        states, 1,
        "the state asked for the start is the state the reading goes by"
    );
    watched.running.abort();
}

// Reference: a request GitHub refuses for a cause that does not pass (HTTP 422, for a file with no `workflow_dispatch`) is
// kept as asked and as failed with the words, reads as not having run with the refusal in its why, and is asked again at
// the next reading, never leaving an older pass standing; a refusal that passes by itself (HTTP 502) reads as unreadable,
// held, with the refusal in its why, and is kept as failed too. Fails where the refusal is not kept, the reading is
// missing or says another thing, or the next reading does not ask again.
#[tokio::test(start_paused = true)]
async fn a_start_github_refuses_is_kept_as_failed_said_with_why_and_asked_again() {
    for (refusal, state, held) in [
        (
            "HTTP 422: Workflow does not have 'workflow_dispatch' trigger",
            NightlyState::NotRun,
            false,
        ),
        ("HTTP 502: Bad Gateway", NightlyState::Unreadable, true),
    ] {
        let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
        hub.github()
            .scheduled("nightly.yml", "main", before(4, "success", 8 * DAY), Vec::new(), None);
        hub.github().refuse_dispatch_of("nightly.yml", refusal);
        let mut watched = watching(&hub, Arc::new(MemoryStarts::default()));
        let read = watched.reads.recv().await.expect("a reading");
        assert_eq!((read.state, read.held), (state, held), "{refusal}");
        let why = read.why.clone().expect("a reading of a start that failed says why");
        assert!(why.starts_with("the engine could not start it: "), "{why}");
        assert!(why.contains(refusal.split(": ").next().expect("a status")), "{why}");
        assert_eq!(
            watched.starts.answers("nightly.yml"),
            [StartAnswer::Asked, StartAnswer::Failed],
            "{refusal}"
        );
        assert_eq!(
            watched.starts.rows()[1].why.as_deref(),
            Some(why.as_str()),
            "{refusal}: the row says why"
        );
        tokio::time::advance(NIGHTLY_EVERY).await;
        let again = watched.reads.recv().await.expect("a reading at the next reading");
        assert_eq!(again.state, state, "{refusal}: it is not read as passed");
        assert_eq!(hub.github().started().len(), 2, "{refusal}: it was asked for again");
        assert_eq!(
            watched.starts.answers("nightly.yml"),
            [
                StartAnswer::Asked,
                StartAnswer::Failed,
                StartAnswer::Asked,
                StartAnswer::Failed
            ]
        );
        watched.running.abort();
    }
}

// Reference: the principle that an effect is recorded before it is done: where the start cannot be kept, nothing is
// dispatched, and the reading says so, not held. Fails where a request is sent with no row kept.
#[tokio::test(start_paused = true)]
async fn a_start_that_cannot_be_kept_is_not_sent() {
    let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
    hub.github()
        .scheduled("nightly.yml", "main", before(4, "success", 8 * DAY), Vec::new(), None);
    hub.github().starting("nightly.yml", run(5, None, NIGHT));
    let starts = Arc::new(MemoryStarts::default());
    starts.refuse("the database is locked");
    let mut watched = watching(&hub, starts);
    let read = watched.reads.recv().await.expect("a reading");
    assert_eq!((read.state, read.held), (NightlyState::Unreadable, false));
    assert_eq!(
        read.why.as_deref(),
        Some("the engine could not keep the start it was to ask for: the database is locked")
    );
    assert_eq!(hub.github().started(), [], "no request was sent");
    watched.running.abort();
}

/// The jobs of a failed run that nothing of its results explains: a lint that failed with its step's log, and a test job
/// that passed.
fn failed_with_nothing_to_name() -> Vec<Check> {
    vec![
        job("test", Outcome::Passed, 11),
        job("lint", Outcome::Failed("failure".into()), 12),
    ]
}

// Reference: the owner's answer to the question start-again-after-an-unexplained-red, read from GitHub: a run that failed in
// a lint with no failed test, after one that passed, is read, and the workflow started again at once, its start kept under
// the failed run; when that run fails the same way, the workflow is red and not started a third time, the reading says it
// failed, and no start is made until its period. Fails where the first failure waits for its period, where a failure the
// second time is started again, or where the failure is not red as it was.
#[tokio::test(start_paused = true)]
async fn a_run_that_failed_with_nothing_to_name_is_started_again_once_and_a_second_failure_is_red() {
    let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
    hub.github().logged(12, &clippy_log());
    hub.github()
        .scheduled("nightly.yml", "main", before(1, "success", 2 * DAY), Vec::new(), None);
    hub.github().scheduled(
        "nightly.yml",
        "main",
        before(2, "failure", DAY),
        failed_with_nothing_to_name(),
        Some(("test-results", junit_green())),
    );
    // The run the start makes ends in a failure as well.
    let again = Past {
        ended: Some(NIGHT + HOUR),
        ..run(3, Some("failure"), NIGHT)
    };
    hub.github().starting("nightly.yml", again);
    let mut watched = watching(&hub, Arc::new(MemoryStarts::default()));
    idle().await;
    assert_eq!(
        hub.github().started(),
        [("nightly.yml".to_string(), "main".to_string())],
        "the failure with nothing to name is started again at once"
    );
    assert_eq!(
        watched.starts.answers("nightly.yml"),
        [StartAnswer::Asked, StartAnswer::Accepted]
    );
    assert_eq!(
        watched.starts.rows()[0].after_run,
        2,
        "the start is for the run that failed"
    );
    // The run it made failed too: the workflow is red, and no third start is made.
    tokio::time::advance(NIGHTLY_EVERY).await;
    let read = watched.reads.recv().await.expect("a reading of the workflow");
    assert_eq!(read.state, NightlyState::Failed);
    assert_eq!(read.run.as_ref().map(|run| run.id), Some(3));
    tokio::time::advance(NIGHTLY_EVERY).await;
    let read = watched.reads.recv().await.expect("a reading again");
    assert_eq!(read.state, NightlyState::Failed);
    idle().await;
    assert_eq!(
        hub.github().started().len(),
        1,
        "a second failure in a row is not started again"
    );
    watched.running.abort();
}

// Reference: a failure with a test to name (the JUnit says which test failed) is red until its period, not started again.
// Fails where it is.
#[tokio::test(start_paused = true)]
async fn a_run_that_failed_with_a_test_to_name_is_not_started_again() {
    let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
    hub.github()
        .scheduled("nightly.yml", "main", before(1, "success", 2 * DAY), Vec::new(), None);
    hub.github().scheduled(
        "nightly.yml",
        "main",
        before(2, "failure", DAY),
        vec![job("test", Outcome::Failed("failure".into()), 11)],
        Some(("test-results", super::fast::junit())),
    );
    let mut watched = watching(&hub, Arc::new(MemoryStarts::default()));
    let read = watched.reads.recv().await.expect("a reading");
    idle().await;
    assert_eq!(read.state, NightlyState::Failed);
    assert_eq!(hub.github().started(), []);
    assert!(watched.starts.rows().is_empty());
    watched.running.abort();
}

// Reference: the owner's answer to the question start-again-after-an-unexplained-red asks for a failure with nothing to
// name: what was read of the failure must be whole to say so. Where the log of the job that failed could not be read yet
// (GitHub answered 502), the failure is not known to be unexplained and is not started again; once its log is read, the
// same failure is, once. Fails where a failure whose reading was cut short is started again on what was read of it.
#[tokio::test(start_paused = true)]
async fn a_failure_whose_log_could_not_be_read_is_started_again_only_once_it_is_read() {
    let hub = Hub::new().with(declaring(&["nightly.yml"], &[("nightly.yml", WEEKLY)]));
    hub.github().logged(12, &clippy_log());
    hub.github().refuse_log(Some("HTTP 502: Bad Gateway"));
    hub.github()
        .scheduled("nightly.yml", "main", before(1, "success", 2 * DAY), Vec::new(), None);
    hub.github().scheduled(
        "nightly.yml",
        "main",
        before(2, "failure", DAY),
        failed_with_nothing_to_name(),
        Some(("test-results", junit_green())),
    );
    hub.github().starting("nightly.yml", run(3, None, NIGHT));
    let mut watched = watching(&hub, Arc::new(MemoryStarts::default()));
    let read = watched.reads.recv().await.expect("a reading");
    idle().await;
    assert_eq!(read.state, NightlyState::Failed);
    assert_eq!(
        hub.github().started(),
        [],
        "the failure is not started again on a cut reading"
    );
    assert!(watched.starts.rows().is_empty());
    hub.github().refuse_log(None);
    tokio::time::advance(NIGHTLY_EVERY).await;
    idle().await;
    assert_eq!(
        hub.github().started().len(),
        1,
        "the failure read whole is started again once"
    );
    assert_eq!(watched.starts.rows()[0].after_run, 2);
    watched.running.abort();
}

// A start is seen to have made its run at the next reading, so no declaration may ask for starts closer together than the
// readings are: the least time a declaration gives is the time between two readings.
#[test]
fn the_least_time_a_declaration_gives_for_a_start_is_the_time_between_two_readings() {
    assert_eq!(flow::agents::START_EVERY_LEAST, super::super::nightly::NIGHTLY_EVERY);
}
