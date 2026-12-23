//! What a wait for a run says of the machine it waits for, which the engine judges the machine's load by: a beat at each
//! look while a run waits for a runner or a measurement runs on the machine, the machine's runners as GitHub's list
//! says them at each window, and the turn a measurement holds, said when it is taken and when it is given back however
//! the measurement ends. The reports ask GitHub for nothing: the requests of a wait that says them are those of the same
//! wait that does not. A test that goes through a window stops the clock once the run is asked for
//! ([`stopped_once_asked`]), so that the requests of one wait are the same in each run of it.

use driver::load::{RunnersSeen, Seen, UnreadableLayer};
use store::{HoldEnd, LayerKind, MachineHold, RunnerLayer, TurnTaken};

use super::super::api::{Check, Layer, Runner};
use super::super::fake::REPOSITORY;
use super::fast::{clippy_log, gates_dispatched, hosted, job, junit_green, measured, measuring, named, timings};
use super::queued::{on_14900k, online, refused};
use super::sliced::{for_an_hour, in_two_slices};
use super::*;

const MACHINE: &str = "14900k";

/// A runner GitHub lists, with the label of the machine or another.
pub(super) fn runner(name: &str, online: bool, busy: Option<bool>, label: &str) -> Runner {
    Runner {
        name: name.to_string(),
        online,
        busy,
        labels: vec!["self-hosted".to_string(), label.to_string()],
    }
}

/// What the host sent to GitHub, what it said of the machine to the work's loop, in order, and how many times it asked
/// for the runners.
struct Waited {
    calls: Vec<&'static str>,
    said: Vec<Seen>,
    runners_asked: usize,
}

/// The kinds of request a wait made, in order, with a look repeated one after the other said once, a look being a request
/// of the runs, or of the runs and then their jobs: how many times the host looks at a run before the test lets it start
/// varies by one with the timing of the machine the test runs on, and what a report would add is a request of another
/// kind or one more question of the runners, which each test counts.
fn kinds(calls: &[&'static str]) -> Vec<&'static str> {
    let mut kinds: Vec<&'static str> = Vec::new();
    for call in calls {
        kinds.push(call);
        for size in 1..=2 {
            let end = kinds.len();
            if end >= 2 * size && kinds[end - size..] == kinds[end - 2 * size..end - size] {
                kinds.truncate(end - size);
                break;
            }
        }
    }
    kinds
}

// A look repeated is said once, whether it is one request or two, and a request of another kind between looks is said
// each time. Fails where `kinds` of the same looks repeated a time more differ, or where a request that a report would
// add disappears into the looks.
#[test]
fn a_look_that_repeats_is_said_once_and_a_request_between_looks_is_said_each_time() {
    let looks = ["runs", "jobs", "runs", "jobs", "runs", "jobs"];
    assert_eq!(kinds(&looks), ["runs", "jobs"]);
    assert_eq!(kinds(&looks[..4]), kinds(&looks));
    assert_eq!(kinds(&["runs", "runs", "runs"]), ["runs"]);
    let asked = ["runs", "jobs", "runners", "runs", "jobs", "runs", "jobs"];
    assert_eq!(kinds(&asked), ["runs", "jobs", "runners", "runs", "jobs"]);
    let more = ["runs", "jobs", "runners", "runners", "runs", "jobs"];
    assert_eq!(
        kinds(&more),
        ["runs", "jobs", "runners", "runs", "jobs"],
        "two questions of the runners one after the other are one, as before"
    );
    let reported = ["runs", "jobs", "runners", "runs", "jobs", "runners"];
    assert_ne!(
        kinds(&reported),
        kinds(&asked),
        "a question of the runners more is seen"
    );
}

/// The reports of a machine among what was said through the channel, as they were said; each of the work and the
/// machine of these tests.
pub(super) fn reports(heard: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<Seen> {
    let mut said = Vec::new();
    while let Ok(message) = heard.try_recv() {
        if let service::Message::Machine { work, machine, seen } = message {
            assert_eq!((work, machine.as_str()), (WORK, MACHINE));
            said.push(seen);
        }
    }
    said
}

/// A request of the fast workflow for a test, whose run no runner takes until the runners were asked after twice, as
/// GitHub lists them; the host tells the work's loop where `told` is true, and says nothing where it is not.
async fn waits_for_a_runner(runners: (Layer, Option<Layer>), told: bool) -> Waited {
    let hub = on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().lists_runners(runners.0, runners.1);
    hub.github().queue_runs();
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = match told {
        true => Stop::never().hosting(reply.hosting()),
        false => Stop::never(),
    };
    let place = hub.place();
    let branch = branch(&place);
    let asked = named(&["tools::tests::a"], &[]);
    let repository = Mutex::new(());
    let starting = async {
        stopped_once_asked(&hub, 1).await;
        until("the runners asked after twice", || hub.github().runners_asked() >= 2).await;
        hub.github().start_runs();
    };
    let (said, ()) = tokio::join!(
        hub.host.run_tests(&branch, &asked, hub.call(), &repository, &mut stop),
        starting
    );
    tokio::time::resume();
    said.expect("asked").expect("nothing stopped it");
    Waited {
        calls: hub.github().calls(),
        said: reports(&mut heard),
        runners_asked: hub.github().runners_asked(),
    }
}

// A run that waits for a runner says the machine at each look and its runners at each window it asks for them, as
// GitHub's lists give them: the online ones that carry the machine's label, whatever its case, each counted once
// though both lists have it, and those among them that are busy. It asks GitHub for nothing more than the same wait
// that tells no one. Fails where the beat is not said, where an offline runner or one of another label is counted,
// where a runner both layers list is counted twice, where a window reads the list and says nothing of it, or where the
// reports are made by a request of their own.
#[tokio::test]
async fn a_run_that_waits_for_a_runner_says_the_machine_and_its_runners_and_asks_github_for_nothing_more() {
    let listed = || {
        let repository = vec![
            runner("one", true, Some(true), "14900K"),
            runner("two", true, Some(false), "14900k"),
            runner("three", false, Some(true), "14900k"),
            runner("four", true, Some(true), "ubuntu"),
        ];
        let organisation = vec![runner("one", true, Some(true), "14900K")];
        (Ok(repository), Some(Ok(organisation)))
    };
    let told = waits_for_a_runner(listed(), true).await;
    let silent = waits_for_a_runner(listed(), false).await;
    assert_eq!(silent.said, [], "a wait that is told to no one says nothing");
    assert_eq!(
        kinds(&told.calls),
        kinds(&silent.calls),
        "the reports are no request of GitHub's: the same requests were made"
    );
    let beats = told.said.iter().filter(|seen| **seen == Seen::Beat).count();
    assert!(beats >= 2, "said at each look: {:?}", told.said);
    let runners: Vec<&Seen> = told
        .said
        .iter()
        .filter(|seen| matches!(seen, Seen::Runners(_)))
        .collect();
    assert_eq!(
        runners.len(),
        told.runners_asked,
        "each reading of the list said what it gave, and none was read for the report: {:?}",
        told.said
    );
    assert!(
        runners.iter().all(|seen| **seen
            == Seen::Runners(RunnersSeen {
                source: REPOSITORY.to_string(),
                online: 2,
                busy: 1,
                unreadable: Vec::new()
            })),
        "{runners:?}"
    );
    assert_eq!(
        beats + runners.len(),
        told.said.len(),
        "nothing else is said: {:?}",
        told.said
    );
}

// A list that could not be read is said with the count of the lists that were read, and with whose list it was and
// GitHub's words for why, so that the count is taken for no more than at least that many: the repository's list is
// refused here and the organisation's lists one runner that is idle. Fails where a partial list is not said, where it is
// said with no list named or with other words than GitHub's, or where the list read is not counted.
#[tokio::test]
async fn a_list_that_could_not_be_read_is_said_with_the_count_of_the_lists_that_were_and_whose_it_was() {
    let told = waits_for_a_runner((refused(), Some(online())), true).await;
    assert!(told.runners_asked >= 2, "{:?}", told.said);
    let runners: Vec<&Seen> = told
        .said
        .iter()
        .filter(|seen| matches!(seen, Seen::Runners(_)))
        .collect();
    assert_eq!(runners.len(), told.runners_asked, "{:?}", told.said);
    let unreadable = UnreadableLayer {
        layer: RunnerLayer {
            kind: LayerKind::Repository,
            name: REPOSITORY.to_string(),
        },
        why: refused().expect_err("refused"),
    };
    for seen in runners {
        assert_eq!(
            *seen,
            Seen::Runners(RunnersSeen {
                source: REPOSITORY.to_string(),
                online: 1,
                busy: 0,
                unreadable: vec![unreadable.clone()]
            })
        );
    }
}

// A list that does not say whether a runner online is busy gives no count of the machine: it is said no more than the
// beat, and not as a machine of idle runners. The run waits on all the same. Fails where a count with a runner in it
// that may be busy is said as the machine's.
#[tokio::test]
async fn runners_that_do_not_say_whether_they_are_busy_are_not_counted_and_the_wait_goes_on() {
    let unknown = runner("one", true, None, "14900k");
    let told = waits_for_a_runner((Ok(vec![unknown]), None), true).await;
    assert!(told.runners_asked >= 2, "{:?}", told.said);
    assert!(told.said.contains(&Seen::Beat), "{:?}", told.said);
    assert!(told.said.iter().all(|seen| *seen == Seen::Beat), "{:?}", told.said);
}

// A run on GitHub's own machines is of no machine of ours: it says nothing of one, queued or not. Fails where its wait
// says a beat for the runner `github`.
#[tokio::test]
async fn a_run_on_githubs_own_machines_says_nothing_of_a_machine() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().queue_runs();
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let branch = branch(&place);
    let asked = named(&["tools::tests::a"], &[]);
    let repository = Mutex::new(());
    let starting = async {
        stopped_once_asked(&hub, 1).await;
        until("the runs looked at twice", || hub.github().looked().len() >= 2).await;
        hub.github().start_runs();
    };
    let (said, ()) = tokio::join!(
        hub.host.run_tests(&branch, &asked, hub.call(), &repository, &mut stop),
        starting
    );
    tokio::time::resume();
    said.expect("asked").expect("nothing stopped it");
    let mut heard_all = Vec::new();
    while let Ok(message) = heard.try_recv() {
        if let service::Message::Machine { machine, seen, .. } = message {
            heard_all.push((machine, seen));
        }
    }
    assert_eq!(heard_all, []);
}

/// A request of the fast workflow for a test on the machine, whose run has passed when the host looks at it, and what it
/// said of the machine to the work's loop and sent to GitHub: where a measurement of another work holds the turn on the
/// machine, or where none does.
async fn runs_while(a_measurement_holds_the_machine: bool) -> (Vec<Seen>, Vec<&'static str>) {
    let hub = on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let turn = match a_measurement_holds_the_machine {
        true => {
            let poll = Duration::from_millis(10);
            let turn = hub
                .host
                .config
                .machines
                .turn(MACHINE, WorkNumber(7), poll, &Stop::never())
                .await;
            Some(turn.expect("asked").expect("a turn"))
        }
        false => None,
    };
    let place = hub.place();
    let branch = branch(&place);
    let asked = named(&["tools::tests::a"], &[]);
    let repository = Mutex::new(());
    let said = hub
        .host
        .run_tests(&branch, &asked, hub.call(), &repository, &mut stop)
        .await;
    said.expect("asked").expect("nothing stopped it");
    drop(turn);
    (reports(&mut heard), hub.github().calls())
}

// A run that waits in the machine's gate behind a measurement says so when it begins and that it no longer does when its
// wait ends, which the engine lists the runs a stretch of measurements holds back by; where no measurement holds the
// machine it says nothing, and what it asks GitHub for is the same. Fails where a run is said behind a measurement that
// does not hold the machine, where it is not said so, where the wait ends and does not say it no longer is, or where the
// report is made by a request of its own.
#[tokio::test]
async fn a_run_in_the_gate_behind_a_measurement_says_so_and_that_it_no_longer_does_when_its_wait_ends() {
    let (behind, calls) = runs_while(true).await;
    assert_eq!(behind, [Seen::Behind(true), Seen::Behind(false)]);
    let (clear, clear_calls) = runs_while(false).await;
    assert_eq!(clear, []);
    assert_eq!(kinds(&calls), kinds(&clear_calls), "the same requests were made");
}

/// The turns the host said ended among what it said of the machine, which they are taken out of, as it said them.
pub(super) fn turns_of(said: &mut Vec<Seen>) -> Vec<MachineHold> {
    let (turns, rest): (Vec<Seen>, Vec<Seen>) = said.drain(..).partition(|seen| matches!(seen, Seen::Held(_)));
    *said = rest;
    (turns.into_iter())
        .filter_map(|seen| match seen {
            Seen::Held(hold) => Some(hold),
            _ => None,
        })
        .collect()
}

/// The turns said as taken among what the host said, taken out of it, in the order said.
pub(super) fn taken_of(said: &mut Vec<Seen>) -> Vec<TurnTaken> {
    let (taken, rest): (Vec<Seen>, Vec<Seen>) = said.drain(..).partition(|seen| matches!(seen, Seen::Taken(_)));
    *said = rest;
    (taken.into_iter())
        .filter_map(|seen| match seen {
            Seen::Taken(turn) => Some(turn),
            _ => None,
        })
        .collect()
}

/// A request for the measurement `compare` on the machine, whose run GitHub lists as `runners` say, and what it said of
/// the machine to the work's loop, with why it failed where it did, and the turns it said ended.
async fn measures(
    runners: Option<(Layer, Option<Layer>)>,
) -> (Result<Option<String>, String>, Vec<Seen>, Vec<MachineHold>) {
    let hub = on_14900k(Hub::new().with(measuring));
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(7), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let branch = branch(&place);
    let asked = measured(&["compare"]);
    let repository = Mutex::new(());
    let run = hub.host.run_tests(&branch, &asked, hub.call(), &repository, &mut stop);
    let ended = match runners {
        None => run.await,
        // No runner takes the run, and none of its kind is online: the measurement is given up as never started.
        Some((repository, organisation)) => {
            hub.github().lists_runners(repository, organisation);
            hub.github().queue_runs();
            let ended = tokio::join!(run, stopped_once_asked(&hub, 1)).0;
            tokio::time::resume();
            ended
        }
    };
    let mut said = reports(&mut heard);
    let turns = turns_of(&mut said);
    (ended.map_err(|failed| failed.why), said, turns)
}

// A measurement says the turn it holds on the machine when it takes it, the machine at each look of its run, and that
// the turn is given back when its run has been read; and it says the turn as it was taken, with the times it asked and
// took it, before it says it ended, which keeps it from being lost where the engine stops. Fails where the turn is not
// said as taken, or not as given back, or is said as taken with other times or cores than the ended turn has, or after
// it has ended.
#[tokio::test]
async fn a_measurement_says_the_turn_it_holds_when_it_takes_it_and_when_it_gives_it_back() {
    let (ended, said, turns) = measures(None).await;
    let mut said = said;
    let taken = taken_of(&mut said);
    let text = ended.expect("measured").expect("a result");
    assert!(
        text.contains("timed on 1 core(s). It stopped because every piece ended."),
        "{text}"
    );
    assert!(text.contains("It held the machine 14900k in 1 turn(s), "), "{text}");
    // Its turn is said once, as it ended, by the measurement's name and the call that asked for it.
    let [turn] = &turns[..] else {
        panic!("one turn is said: {turns:?}")
    };
    assert_eq!(
        (turn.work, turn.asking.as_str(), turn.measure.as_str(), turn.again),
        (WORK, "call/1", "compare", 0)
    );
    assert_eq!(
        (turn.machine.as_str(), turn.cores, turn.how),
        (MACHINE, Some(1), HoldEnd::Finished)
    );
    assert!(!turn.unseen, "{turn:?}");
    let began = turn.began.expect("it took the turn");
    assert!(turn.asked <= began && began <= turn.ended, "{turn:?}");
    assert_eq!(
        taken,
        [TurnTaken {
            work: turn.work,
            asking: turn.asking.clone(),
            measure: turn.measure.clone(),
            again: turn.again,
            slice: turn.slice,
            visit: turn.visit,
            machine: turn.machine.clone(),
            asked: turn.asked,
            began,
            cores: turn.cores,
        }],
        "the turn is said as taken with the times and cores it ended with"
    );
    assert_eq!(
        said.first(),
        Some(&Seen::Holds(Some("compare".to_string()))),
        "{said:?}"
    );
    assert_eq!(said.last(), Some(&Seen::Holds(None)), "{said:?}");
    let between = &said[1..said.len() - 1];
    assert!(
        !between.is_empty() && between.iter().all(|seen| *seen == Seen::Beat),
        "the machine is said at each look while the turn is held: {said:?}"
    );
}

// The turn is given back, and said so, where the measurement ends without a result: a run no runner took and no runner
// of its kind could. Fails where the turn is said as taken and never as given back, which would keep a stretch of
// holding under way for ever.
#[tokio::test]
async fn a_measurement_that_fails_says_the_turn_is_given_back() {
    let (ended, mut said, turns) = measures(Some((Ok(Vec::new()), Some(Ok(Vec::new()))))).await;
    // The turn was taken before the run was asked for, so it is said as taken though its run never ran.
    assert_eq!(taken_of(&mut said).len(), 1, "{said:?}");
    let why = ended.expect_err("no runner of its kind is online");
    assert!(why.starts_with("RUN-NO-RUNNER"), "{why}");
    // Its turn is said as ended all the same, as one that failed, which took the turn.
    let [turn] = &turns[..] else {
        panic!("one turn is said: {turns:?}")
    };
    assert_eq!(turn.how, HoldEnd::Failed);
    assert!(turn.began.is_some(), "{turn:?}");
    assert_eq!(
        said.first(),
        Some(&Seen::Holds(Some("compare".to_string()))),
        "{said:?}"
    );
    assert_eq!(said.last(), Some(&Seen::Holds(None)), "{said:?}");
}

/// The call `call` for the measurement `compare`, asked with this stop.
async fn asks_for_compare(hub: &Hub, call: Asking, stop: &mut Stop) -> Result<Option<String>, String> {
    asks_for_measurements(hub, call, stop, &["compare"]).await
}

async fn asks_for_measurements(
    hub: &Hub,
    call: Asking,
    stop: &mut Stop,
    names: &[&str],
) -> Result<Option<String>, String> {
    let place = hub.place();
    let branch = branch(&place);
    let repository = Mutex::new(());
    let asked = measured(names);
    (hub.host.run_tests(&branch, &asked, call, &repository, stop).await).map_err(|failed| failed.why)
}

/// The turns, among what the host said through the channel, that it said ended, as it said them.
fn turns_said(heard: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<MachineHold> {
    let mut said = reports(heard);
    turns_of(&mut said)
}

// A measurement's run is read into a reading of the run, with its jobs and neither a test nor a step, which says the
// measurement it is of and the commit of main it was measured against; a request that names a measurement twice has a
// reading for each, told apart by the number of the entry before it of the same name, and a turn for each. Fails where
// no reading is said, where it is said as the source of another kind of run, where it says no commit of main or the
// entries say two, where the second entry's reading is the first's, or where a turn is not said for each.
#[tokio::test]
async fn a_measurement_leaves_a_reading_of_its_run_with_its_jobs_and_a_turn_for_each_entry_of_the_request() {
    let hub = on_14900k(Hub::new().with(measuring));
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let place = hub.place();
    let branch = branch(&place);
    let asked = measured(&["compare", "compare"]);
    let repository = Mutex::new(());
    (hub.host.run_tests(&branch, &asked, call, &repository, &mut stop).await)
        .expect("asked")
        .expect("nothing stopped it");
    let mut messages = Vec::new();
    while let Ok(message) = heard.try_recv() {
        messages.push(message);
    }
    let readings: Vec<work::Reading> = (messages.iter())
        .filter_map(|message| match message {
            service::Message::Happened {
                event: engine::Event::Timed { reading },
                ..
            } => Some(reading.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(readings.len(), 2, "{readings:?}");
    for (n, reading) in readings.iter().enumerate() {
        assert_eq!(reading.source, work::Source::Measure);
        assert_eq!(
            (
                reading.asking.as_str(),
                reading.workflow.as_str(),
                reading.measure.as_str()
            ),
            ("call/1", "measure.yml", "compare")
        );
        assert_eq!(reading.again, n as u32);
        assert_eq!(reading.commit, head);
        assert!(reading.tests.is_empty() && reading.steps.is_empty());
        assert_eq!(
            reading.base, readings[0].base,
            "every entry is measured against the same commit of main"
        );
        assert!(
            reading.base.is_some(),
            "the commit of main it was measured against is kept"
        );
        let names: Vec<&str> = reading.jobs.iter().map(|job| job.name.as_str()).collect();
        assert_eq!(names, ["bench"]);
        assert_eq!(reading.jobs[0].passed, Some(true));
    }
    assert!(!readings[0].same_run(&readings[1]), "the entries are runs of their own");
    let mut said: Vec<Seen> = (messages.into_iter())
        .filter_map(|message| match message {
            service::Message::Machine { seen, .. } => Some(seen),
            _ => None,
        })
        .collect();
    let turns = turns_of(&mut said);
    assert_eq!(turns.iter().map(|turn| turn.again).collect::<Vec<_>>(), [0, 1]);
    assert!(
        turns
            .iter()
            .all(|turn| turn.how == HoldEnd::Finished && turn.asking == "call/1")
    );
}

// A measurement on a machine of GitHub's own has a machine to itself: it takes no turn, says none ended, and tells the
// agent it held none. Fails where a turn is said for it, or where the result says it held a machine.
#[tokio::test]
async fn a_measurement_on_githubs_own_machine_takes_no_turn_and_says_it_held_none() {
    let hub = Hub::new().with(|config| {
        measuring(config);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("declared").runners = vec!["github".to_string()];
    });
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let text = asks_for_compare(&hub, call, &mut stop)
        .await
        .expect("asked")
        .expect("nothing stopped it");
    assert!(
        text.contains(
            "It ran on machines of GitHub's own, which no other measurement shares, so it held none. It stopped \
             because every piece ended."
        ),
        "{text}"
    );
    assert_eq!(reports(&mut heard), []);
}

/// Wait for the host to look again after asking to cancel this run. The fake leaves the run open.
async fn read_after_cancel(hub: &Hub, run: u64) -> tokio::time::Instant {
    let mut cancelled = None;
    until("a run listing after the cancellation request", || {
        let requests = hub.github().cancels_at();
        let Some((_, at)) = requests.last().filter(|(asked, _)| *asked == run) else {
            return false;
        };
        let calls = hub.github().calls();
        let after = calls
            .rsplit(|call| *call == "cancel")
            .next()
            .expect("calls after cancel");
        if after.contains(&"runs") {
            cancelled = Some(*at);
        }
        cancelled.is_some()
    })
    .await;
    cancelled.expect("cancellation time")
}

fn assert_measurement_still_holds(hub: &Hub, said: &[Seen]) {
    assert!(
        hub.host.config.machines.held(MACHINE),
        "the scheduler released the machine"
    );
    assert!(
        !said
            .iter()
            .any(|seen| matches!(seen, Seen::Held(_) | Seen::Holds(None))),
        "the host reported a release: {said:?}"
    );
}

// The scheduler keeps the turn through an accepted cancellation while GitHub still reports the run open. The
// actual conclusion can be a timeout cancellation, an external cancellation or success with usable readings.
// The two entries in the second request share the git setup. Timeout waits pass on the stopped clock.
#[tokio::test]
async fn a_measurement_cancelled_by_the_engine_or_by_a_person_says_its_turn_ended_so() {
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.too_long = "1m".to_string();
        ci.measure.get_mut("compare").expect("declared").too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().hold_cancels();
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![check("bench", Outcome::Pending)],
        Some(("measurement", timings())),
    );
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    hub.github().stops_clock_once_asked(1);
    let text = {
        let asking = asks_for_compare(&hub, call, &mut stop);
        tokio::pin!(asking);
        tokio::select! {
            biased;
            _ = &mut asking => panic!("the measurement ended before GitHub confirmed the cancellation"),
            _ = read_after_cancel(&hub, 1000) => {}
        }
        assert_measurement_still_holds(&hub, &reports(&mut heard));
        hub.github().cancel_runs();
        asking.await
    };
    tokio::time::resume();
    let text = text.expect("said").expect("run");
    assert!(
        text.contains(
            "It stopped because the run of slice 1 was cancelled by the engine for running longer than the 1 second \
             it was allowed."
        ),
        "{text}"
    );
    let mut said = reports(&mut heard);
    assert_eq!(
        turns_of(&mut said).iter().map(|turn| turn.how).collect::<Vec<_>>(),
        [HoldEnd::OverLimit]
    );
    assert!(!hub.host.config.machines.held(MACHINE));
    assert!(said.contains(&Seen::Holds(None)), "{said:?}");

    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    hub.github().stops_clock_once_asked(2);
    let text = {
        let asking = asks_for_measurements(&hub, call, &mut stop, &["compare", "compare"]);
        tokio::pin!(asking);
        tokio::select! {
            biased;
            _ = &mut asking => panic!("the next request ended before the external cancellation"),
            () = until("the run to cancel externally", || hub.dispatched().len() == 2) => {}
        }
        hub.github().cancel_runs();
        tokio::time::resume();
        hub.github().stops_clock_once_asked(3);
        tokio::select! {
            biased;
            _ = &mut asking => panic!("the second entry ended before its accepted cancellation took effect"),
            _ = read_after_cancel(&hub, 1002) => {}
        }
        let mut said = reports(&mut heard);
        let cancelled = turns_of(&mut said);
        let [turn] = cancelled.as_slice() else {
            panic!("expected only the external cancellation to have ended: {cancelled:?}");
        };
        assert_eq!((turn.again, turn.how), (0, HoldEnd::Cancelled));
        let released = said
            .iter()
            .position(|seen| matches!(seen, Seen::Holds(None)))
            .expect("first entry released");
        let taken = said
            .iter()
            .position(|seen| matches!(seen, Seen::Taken(turn) if turn.again == 1))
            .expect("second entry took its own turn");
        assert!(
            released < taken,
            "the first entry gave up the turn before the second took it: {said:?}"
        );
        let holds = said
            .iter()
            .filter(|seen| matches!(seen, Seen::Holds(_)))
            .collect::<Vec<_>>();
        let holding = Seen::Holds(Some("compare".to_string()));
        assert_eq!(holds, [&holding, &Seen::Holds(None), &holding]);
        assert_measurement_still_holds(&hub, &said[released + 1..]);

        hub.github().of_workflow(
            "measure.yml",
            &head,
            vec![passed("bench")],
            Some(("measurement", timings())),
        );
        hub.github().finish_runs();
        asking.await
    };
    tokio::time::resume();
    let text = text.expect("said").expect("run");
    assert!(
        text.contains("It stopped because the run of slice 1 was cancelled, and who cancelled it is not known."),
        "{text}"
    );
    assert!(
        text.contains("- set, `rps`, head over base, 6 rounds: medians 161000.5 over 150000 requests/s;"),
        "the run passed before cancellation took effect: {text}"
    );
    let mut said = reports(&mut heard);
    let finished = turns_of(&mut said);
    let [turn] = finished.as_slice() else {
        panic!("expected one late successful turn: {finished:?}");
    };
    assert_eq!((turn.again, turn.how), (1, HoldEnd::Finished));
    assert!(!hub.host.config.machines.held(MACHINE));
    assert!(said.contains(&Seen::Holds(None)), "{said:?}");
    let cancels = hub.github().cancels_at();
    assert!(matches!(cancels.as_slice(), [(1000, _), (1002, _)]), "{cancels:?}");
}

// When cancellation leaves the second slice running, the extra wait uses what the first slice left of the allowance.
// The machine is held through that wait and the result retains the first slice's readings. The clock stops at dispatch
// of the second slice.
#[tokio::test]
async fn a_measurement_whose_cancel_never_takes_effect_says_its_turn_ended_with_a_run_github_had_not_ended() {
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("declared").too_long = "7s".to_string();
    });
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![check("bench", Outcome::Pending)]);
    hub.github().runs_go_on_after(1);
    hub.github().hold_cancels();
    hub.github().stops_clock_once_asked(2);
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let asking = asks_for_compare(&hub, call, &mut stop);
    tokio::pin!(asking);
    let cancelled = tokio::select! {
        biased;
        _ = &mut asking => panic!("the later slice ended before GitHub was seen leaving its cancellation pending"),
        cancelled = read_after_cancel(&hub, 1001) => cancelled,
    };
    let mut said = reports(&mut heard);
    let turns = turns_of(&mut said);
    let [first] = turns.as_slice() else {
        panic!("only the first slice has ended at cancellation: {turns:?}");
    };
    assert_eq!((first.slice, first.how), (Some(0), HoldEnd::Finished));
    let released = said
        .iter()
        .position(|seen| matches!(seen, Seen::Holds(None)))
        .expect("first slice released");
    assert_measurement_still_holds(&hub, &said[released + 1..]);

    let deadline = cancelled + Duration::from_secs(3);
    let latest = deadline + Duration::from_millis(10);
    let machines = &hub.host.config.machines;
    let mut changes = machines.changes();
    // The scheduler wakes this observer when the active claim is removed, independently of the request's return.
    let release = async {
        changes
            .wait_for(|_| !machines.held(MACHINE))
            .await
            .expect("scheduler account updates");
        tokio::time::Instant::now()
    };
    let result = async {
        let text = asking.await;
        (text, tokio::time::Instant::now())
    };
    let ((text, returned), released) = tokio::time::timeout_at(latest, async { tokio::join!(result, release) })
        .await
        .expect("the scheduler releases the turn and the request returns within the polling tolerance");
    assert!(
        (deadline..=latest).contains(&released),
        "the scheduler released the machine at {:?} after cancellation (request returned at {:?})",
        released - cancelled,
        returned - cancelled
    );
    assert!(
        (deadline..=latest).contains(&returned),
        "the request returned at {:?} after cancellation",
        returned - cancelled
    );
    tokio::time::resume();
    let text = text.expect("said").expect("run");
    assert!(
        text.contains(
            "It stopped because the run of slice 2 was cancelled by the engine for running longer than the 3 seconds \
             it was allowed, and GitHub had not ended it a time the run may take after."
        ),
        "{text}"
    );
    assert!(
        text.contains("- set, `rps`, head over base, 6 rounds: medians 161000.5 over 150000 requests/s;"),
        "the finished comparison survives: {text}"
    );
    assert!(
        text.contains("- get, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -3.00 to +3.00; not yet told apart when the measurement stopped"),
        "the unresolved comparison retains only its earlier readings: {text}"
    );
    assert!(text.contains("in 2 slice(s), 6 rounds run and 6 judged"), "{text}");
    let mut said = reports(&mut heard);
    let turns = turns_of(&mut said);
    let [last] = turns.as_slice() else {
        panic!("only the unended slice is reported after the extra wait: {turns:?}");
    };
    assert_eq!((last.slice, last.how), (Some(1), HoldEnd::Unended));
    assert!(!hub.host.config.machines.held(MACHINE));
    assert!(said.contains(&Seen::Holds(None)), "{said:?}");
    assert_eq!(hub.dispatched().len(), 2);
    let cancels = hub.github().cancels_at();
    assert!(matches!(cancels.as_slice(), [(1001, _)]), "{cancels:?}");
}

// Where the project's declaration does not say how many cores the measurement times on, the result says that, and keeps
// no cores with the turn. Fails where a number of cores is said, or the turn is kept with one.
#[tokio::test]
async fn a_measurement_whose_declaration_names_no_cores_says_so_and_keeps_the_turn_with_none() {
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("declared").cores = None;
    });
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let text = asks_for_compare(&hub, call, &mut stop)
        .await
        .expect("asked")
        .expect("run");
    assert!(
        text.contains("and timed on a number of cores the project does not say."),
        "{text}"
    );
    assert!(!text.contains("core(s)"), "{text}");
    let turns = turns_said(&mut heard);
    assert_eq!(turns.iter().map(|turn| turn.cores).collect::<Vec<_>>(), [None]);
}

// A measurement whose job did not pass says its turn ended as one whose run was read and a job failed. Fails where it is
// said finished.
#[tokio::test]
async fn a_measurement_with_a_failed_job_says_its_turn_ended_with_a_job_that_failed() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![job("bench", Outcome::Failed("failure".to_string()), 7)],
        Some(("measurement", timings())),
    );
    hub.github().logged(7, &clippy_log());
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let text = asks_for_compare(&hub, call, &mut stop)
        .await
        .expect("asked")
        .expect("run");
    assert!(
        text.contains("It stopped because the run of slice 1 finished and a job of it did not pass."),
        "{text}"
    );
    let turns = turns_said(&mut heard);
    assert_eq!(
        turns.iter().map(|turn| turn.how).collect::<Vec<_>>(),
        [HoldEnd::JobFailed]
    );
}

// A measurement told to stop while it waits for the turn leaves the line, and says its turn ended as stopped, asked at
// the time it was and never taken: the machine's history has the time it waited. Fails where nothing is said of a wait
// that was cut short, or where a turn that was never taken says when it was.
#[tokio::test]
async fn a_measurement_told_to_stop_while_it_waits_for_its_turn_says_its_turn_ended_stopped_and_never_taken() {
    let hub = on_14900k(Hub::new().with(measuring));
    hub.committed().await;
    let machines = hub.host.config.machines.clone();
    let holder = machines
        .turn(MACHINE, WorkNumber(7), Duration::from_millis(10), &Stop::never())
        .await
        .expect("asked")
        .expect("a turn");
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(1), to);
    let (saying, hosting) = (reply.saying(), reply.hosting());
    let held: crate::held::Held<u8, service::CallReply> = crate::held::Held::new();
    let mut stop = held.hold(1, reply).expect("held").saying(saying).hosting(hosting);
    let call = hub.call();
    let mut messages = Vec::new();
    let (text, ()) = tokio::join!(asks_for_compare(&hub, call, &mut stop), async {
        until("it waits for its turn", || {
            while let Ok(message) = heard.try_recv() {
                messages.push(message);
            }
            messages.iter().any(|m| matches!(m, service::Message::Along { .. }))
        })
        .await;
        let (to, _) = tokio::sync::mpsc::unbounded_channel();
        held.stop(1, service::CallReply::new(WORK, HaltId(1), to));
    });
    assert_eq!(text, Ok(None), "told to stop, it gives no result");
    while let Ok(message) = heard.try_recv() {
        messages.push(message);
    }
    let turns: Vec<MachineHold> = (messages.into_iter())
        .filter_map(|message| match message {
            service::Message::Machine {
                seen: Seen::Held(turn), ..
            } => Some(turn),
            _ => None,
        })
        .collect();
    let [turn] = &turns[..] else {
        panic!("one turn is said: {turns:?}")
    };
    assert_eq!((turn.how, turn.began, turn.unseen), (HoldEnd::Stopped, None, false));
    assert!(turn.asked <= turn.ended, "{turn:?}");
    assert!(machines.held(MACHINE), "the turn of the other was never taken from it");
    drop(holder);
}

/// What a measurement on the machine said and was given while a job of its own ran there and the machine's two runners
/// were listed as it says.
struct Beside {
    said: Vec<Seen>,
    turns: Vec<MachineHold>,
    result: String,
    runners_asked: usize,
}

/// The two layers of runners GitHub lists, as the machine's two runners, `nuc-1` and `nuc-2`, are busy as `busy` says.
fn listing(busy: [bool; 2]) -> (Layer, Option<Layer>) {
    let runners = [("nuc-1", busy[0]), ("nuc-2", busy[1])]
        .map(|(name, busy)| runner(name, true, Some(busy), MACHINE))
        .to_vec();
    (Ok(runners), None)
}

fn beside_hub(engine_only: bool) -> Hub {
    on_14900k(Hub::new().with(measuring)).with(move |config| {
        config.slow_poll = Duration::from_millis(100);
        if engine_only {
            let machines = Machines::new(Arc::new(service::SystemClock)).engine_only([MACHINE.to_string()]);
            config.machines = Arc::new(machines);
        }
    })
}

fn bench_on(name: &str) -> Check {
    Check {
        runner: Some(name.to_string()),
        ..passed("bench")
    }
}

fn bench_running_on(name: &str) -> Check {
    Check {
        runner: Some(name.to_string()),
        ..check("bench", Outcome::Pending)
    }
}

/// Runs one measurement with the machine idle at admission. Once it dispatches, stops the clock and lets the test
/// control what GitHub says before the workflow ends.
async fn measure_with_jobs(
    hub: &Hub,
    first: Vec<Check>,
    finished: Vec<Check>,
    during: impl AsyncFnOnce(&Hub, &str),
) -> Beside {
    let head = hub.committed().await;
    hub.github()
        .of_workflow("measure.yml", &head, first, Some(("measurement", timings())));
    hub.github().runs_go_on();
    list(hub, listing([false, false]));
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(7), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let branch = branch(&place);
    let asked = measured(&["compare"]);
    let repository = Mutex::new(());
    let run = hub.host.run_tests(&branch, &asked, hub.call(), &repository, &mut stop);
    let (ended, ()) = tokio::join!(run, async {
        stopped_once_asked(hub, 1).await;
        during(hub, &head).await;
        hub.github()
            .of_workflow("measure.yml", &head, finished, Some(("measurement", timings())));
        hub.github().finish_runs();
    });
    tokio::time::resume();
    assert_eq!(
        gates_dispatched(hub),
        [if hub.host.config.machines.is_engine_only(MACHINE) {
            ""
        } else {
            "yes"
        }]
    );
    let mut said = reports(&mut heard);
    let turns = turns_of(&mut said);
    Beside {
        said,
        turns,
        result: ended.expect("measured").expect("a result"),
        runners_asked: hub.github().runners_asked(),
    }
}

fn list(hub: &Hub, (repository, organisation): (Layer, Option<Layer>)) {
    hub.github().lists_runners(repository, organisation);
}

async fn measure_with_bench(hub: &Hub, during: impl AsyncFnOnce(&Hub, &str)) -> Beside {
    measure_with_jobs(hub, vec![bench_running_on("nuc-1")], vec![bench_on("nuc-1")], during).await
}

async fn measures_while_runners_are(engine_only: bool, busy: [bool; 2]) -> Beside {
    let hub = beside_hub(engine_only);
    measure_with_bench(&hub, async |hub, _| {
        list(hub, listing(busy));
        passed_and_looked_again(hub, Duration::from_secs(1)).await;
    })
    .await
}

async fn measures_while_assignments_arrive(first: Vec<Check>, mut later: Vec<Check>, busy: [bool; 2]) -> Beside {
    let hub = beside_hub(true);
    let finished = later.clone();
    later[0] = bench_running_on("nuc-1");
    measure_with_jobs(&hub, first, finished, async |hub, head| {
        list(hub, listing(busy));
        passed_and_looked_again(hub, Duration::from_secs(1)).await;
        hub.github()
            .of_workflow("measure.yml", head, later, Some(("measurement", timings())));
        passed_and_looked_again(hub, Duration::from_secs(1)).await;
    })
    .await
}

fn assert_no_disturbance(ran: &Beside) {
    assert_no_disturbance_in(ran, 1);
}

fn assert_no_disturbance_in(ran: &Beside, slices: usize) {
    assert!(
        !ran.said.iter().any(|seen| matches!(seen, Seen::Beside { .. })),
        "{:?}",
        ran.said
    );
    assert_eq!(ran.turns.len(), slices, "{:?}", ran.turns);
    assert!(ran.turns.iter().all(|turn| !turn.disturbed), "{:?}", ran.turns);
    assert!(!ran.result.contains("none of their runs"), "{}", ran.result);
}

// On a machine the installation names engine-only, where the engine dispatches every job and holds the machine for the
// measurement alone, a runner busy with a job that is none of the measurement's run is a job that began beside it: the
// host says it once with the runner's name, keeps the turn as disturbed, tells the agent its readings may be disturbed,
// and lists the runners no oftener than the slow poll (100 ms here, in a second of the stopped clock). The runner that
// took the measurement's own job is not beside it. Fails where nothing is said, where it is said again for the same
// runner, where the turn is kept clear or the result says nothing, where the runner of the run's own job is named, or
// where the runners are listed at every look (a thousand times in the second).
#[tokio::test]
async fn a_runner_busy_with_a_job_that_is_none_of_a_measurements_is_said_and_the_turn_kept_disturbed() {
    let ran = measures_while_runners_are(true, [true, true]).await;
    let beside: Vec<&Seen> = ran
        .said
        .iter()
        .filter(|seen| matches!(seen, Seen::Beside { .. }))
        .collect();
    assert!(
        matches!(beside.as_slice(), [Seen::Beside { runners, listed }]
            if runners == &["nuc-2"] && (listed.online, listed.busy) == (2, 2)),
        "{:?}",
        ran.said
    );
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert!(turn.disturbed, "{turn:?}");
    assert!(
        ran.result.contains(
            "While slice(s) 1 timed, a runner of the machine 14900k was busy with a job that is none of their runs"
        ),
        "{}",
        ran.result
    );
    assert!(
        (2..=12).contains(&ran.runners_asked),
        "the runners are listed once in a slow poll: {} times in a second of 100 ms polls",
        ran.runners_asked
    );
}

async fn measure_on_second_slice(during: impl AsyncFnOnce(&Hub)) -> Beside {
    let hub = on_14900k(Hub::new().with(for_an_hour)).with(|config| {
        config.slow_poll = Duration::from_millis(100);
        let machines = Machines::new(Arc::new(service::SystemClock)).engine_only([MACHINE.to_string()]);
        config.machines = Arc::new(machines);
    });
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![bench_running_on("nuc-1")]);
    hub.github().runs_go_on_after(1);
    list(&hub, listing([false, false]));
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(7), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let branch = branch(&place);
    let asked = measured(&["compare"]);
    let repository = Mutex::new(());
    let run = hub.host.run_tests(&branch, &asked, hub.call(), &repository, &mut stop);
    let (ended, ()) = tokio::join!(run, async {
        stopped_once_asked(&hub, 2).await;
        during(&hub).await;
        in_two_slices(&hub, &head, vec![bench_on("nuc-1")]);
        hub.github().finish_runs();
    });
    tokio::time::resume();
    let mut said = reports(&mut heard);
    let turns = turns_of(&mut said);
    Beside {
        said,
        turns,
        result: ended.expect("measured").expect("a result"),
        runners_asked: hub.github().runners_asked(),
    }
}

// Only the second slice times beside a foreign job. Its turn and the result identify that slice alone.
#[tokio::test]
async fn a_runner_busy_beside_the_second_of_two_slices_is_said_of_that_slice_alone_and_disturbs_its_turn_only() {
    let ran = measure_on_second_slice(async |hub| {
        list(hub, listing([true, true]));
        passed_and_looked_again(hub, Duration::from_secs(1)).await;
    })
    .await;
    let disturbed: Vec<bool> = ran.turns.iter().map(|turn| turn.disturbed).collect();
    let result = ran.result;
    assert_eq!(
        disturbed,
        [false, true],
        "the first slice's turn is clear and the second's disturbed: {:?}",
        ran.turns
    );
    assert!(
        result.contains("in 2 slice(s)")
            && result.contains(
                "While slice(s) 2 timed, a runner of the machine 14900k was busy with a job that is none of their runs"
            ),
        "{result}"
    );
    assert!(!result.contains("slice(s) 1 timed"), "{result}");
}

// Where only the runner that took the measurement's own job is busy, nothing is beside the measurement: nothing is said,
// the turn is kept clear and the result says nothing of a disturbance. Fails where the measurement's own runner is
// taken for a job beside it.
#[tokio::test]
async fn the_runner_of_a_measurements_own_job_is_no_job_beside_it() {
    let ran = measures_while_runners_are(true, [true, false]).await;
    assert!(
        !ran.said.iter().any(|seen| matches!(seen, Seen::Beside { .. })),
        "{:?}",
        ran.said
    );
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert!(!turn.disturbed, "{turn:?}");
    assert!(!ran.result.contains("none of their runs"), "{}", ran.result);
}

// GitHub can list the measurement's runner as busy before it names that runner on the work it took. The same
// run later names the runner. Fails if the earlier look reports a foreign job or marks the turn disturbed.
#[tokio::test]
async fn a_measurements_runner_reported_busy_before_its_assignment_is_not_foreign() {
    let own = bench_on("nuc-1");
    let queued = Check {
        outcome: Outcome::Queued,
        runner: None,
        ..own.clone()
    };
    let ran = measures_while_assignments_arrive(vec![queued], vec![own], [true, false]).await;
    assert_no_disturbance(&ran);
}

// A run may start before GitHub lists its jobs. The first busy sample gives no basis to name its runner as foreign.
#[tokio::test]
async fn a_measurement_whose_jobs_are_not_listed_yet_cannot_report_a_foreign_job() {
    let ran = measures_while_assignments_arrive(Vec::new(), vec![bench_on("nuc-1")], [true, false]).await;
    assert_no_disturbance(&ran);
}

// A runner of a finished job may still show as busy. Learning the finished job's runner leaves the earlier interval
// uncertain because the finished job was not active on both sides of the sample.
#[tokio::test]
async fn an_unassigned_completed_job_can_account_for_a_busy_runner_beside_an_active_job() {
    let active = Check {
        outcome: Outcome::Pending,
        ..bench_on("nuc-1")
    };
    let finished = Check {
        id: active.id + 1,
        name: "prepare".to_string(),
        ..bench_on("nuc-2")
    };
    let first = vec![
        active.clone(),
        Check {
            runner: None,
            ..finished.clone()
        },
    ];
    let final_jobs = vec![bench_on("nuc-1"), finished];
    let ran = measures_while_assignments_arrive(first, final_jobs, [true, true]).await;
    assert_no_disturbance(&ran);
    assert_unknown_check(
        &ran,
        "job runner assignments while it listed these runners as busy (nuc-2)",
    );
}

#[tokio::test]
async fn a_new_measurement_job_does_not_explain_an_earlier_busy_runner_sample() {
    let finished = Check {
        runner: Some("nuc-2".to_string()),
        ..passed("prepare")
    };
    let first = vec![bench_running_on("nuc-1"), check("prepare", Outcome::Queued)];
    let later = vec![
        bench_running_on("nuc-1"),
        Check {
            runner: finished.runner.clone(),
            ..check("prepare", Outcome::Pending)
        },
    ];
    let ran = measure_with_jobs(
        &beside_hub(true),
        first,
        vec![bench_on("nuc-1"), finished],
        async |hub, head| {
            read_listing(hub, listing([true, true])).await;
            read_listing(hub, listing([true, false])).await;
            hub.github()
                .of_workflow("measure.yml", head, later, Some(("measurement", timings())));
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_no_disturbance(&ran);
    assert_unknown_check(
        &ran,
        "job runner assignments while it listed these runners as busy (nuc-2)",
    );
}

#[tokio::test]
async fn a_late_runner_assignment_explains_a_job_seen_active_across_the_sample() {
    let first = vec![bench_running_on("nuc-1"), check("prepare", Outcome::Pending)];
    let finished = vec![
        bench_on("nuc-1"),
        Check {
            runner: Some("nuc-2".to_string()),
            ..passed("prepare")
        },
    ];
    let ran = measure_with_jobs(&beside_hub(true), first, finished, async |hub, _| {
        read_listing(hub, listing([true, true])).await;
    })
    .await;
    assert_no_disturbance(&ran);
    assert_eq!(
        ran.said
            .iter()
            .filter(|seen| matches!(seen, Seen::Runners(listed) if listed.busy == 2))
            .count(),
        1
    );
    assert!(
        !ran.result.contains("A check for other jobs in slice"),
        "{}",
        ran.result
    );
}

// The installation guide says a later assignment explains only samples that the assigned job spanned. The two busy
// samples name the same runner. An assignment to either job must leave the sample spanned by the other job unexplained.
#[tokio::test]
async fn a_late_assignment_leaves_the_other_busy_sample_of_the_same_runner_unexplained() {
    for assigned in ["prepare", "collect"] {
        let first = vec![bench_running_on("nuc-1"), check("prepare", Outcome::Pending)];
        let next = vec![
            bench_running_on("nuc-1"),
            passed("prepare"),
            check("collect", Outcome::Pending),
        ];
        let mut identified = next.clone();
        identified.iter_mut().find(|job| job.name == assigned).unwrap().runner = Some("nuc-2".to_string());
        let mut finished = identified.clone();
        for job in &mut finished {
            job.outcome = Outcome::Passed;
        }
        let ran = measure_with_jobs(&beside_hub(true), first, finished, async |hub, head| {
            let sample_window = 2 * hub.host.config.slow_poll;
            list(hub, listing([true, true]));
            passed_and_looked_again(hub, sample_window).await;
            list(hub, listing([true, false]));
            hub.github()
                .of_workflow("measure.yml", head, next, Some(("measurement", timings())));
            passed_and_looked_again(hub, sample_window).await;
            list(hub, listing([true, true]));
            passed_and_looked_again(hub, sample_window).await;
            hub.github()
                .of_workflow("measure.yml", head, identified, Some(("measurement", timings())));
            passed_and_looked_again(hub, sample_window).await;
        })
        .await;
        assert_no_disturbance(&ran);
        assert_unknown_check(
            &ran,
            "job runner assignments while it listed these runners as busy (nuc-2)",
        );
        let mut counts: Vec<_> = ran
            .said
            .iter()
            .filter_map(|seen| match seen {
                Seen::Runners(listed) => Some(listed.busy),
                _ => None,
            })
            .collect();
        counts.dedup();
        assert!(
            counts.windows(3).any(|samples| samples == [2, 1, 2]),
            "{assigned}: {counts:?}"
        );
    }
}

// The installation guide requires a busy runner that none of the slice's jobs accounts for to be reported. Having
// seen the runner idle after its measurement job ended, a later busy state cannot be left over from that job.
#[tokio::test]
async fn a_finished_measurement_job_does_not_explain_a_runner_busy_again_after_being_idle() {
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..passed("prepare")
    };
    let jobs = vec![bench_running_on("nuc-1"), prepare.clone()];
    let ran = measure_with_jobs(
        &beside_hub(true),
        jobs,
        vec![bench_on("nuc-1"), prepare],
        async |hub, _| {
            read_listing(hub, listing([true, false])).await;
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_nuc_2_beside(&ran);
}

fn assert_nuc_2_beside(ran: &Beside) {
    let beside: Vec<_> = ran
        .said
        .iter()
        .filter(|seen| matches!(seen, Seen::Beside { .. }))
        .collect();
    assert!(
        matches!(beside.as_slice(), [Seen::Beside { runners, listed }]
            if runners == &["nuc-2"] && (listed.online, listed.busy) == (2, 2)),
        "{:?}",
        ran.said
    );
    assert!(ran.turns[0].disturbed, "{:?}", ran.turns);
    assert!(ran.result.contains("none of their runs"), "{}", ran.result);
}

// The installation guide orders completion before the idle read. The jobs response after that read can identify
// the runner that the already-finished job used.
#[tokio::test]
async fn a_late_runner_assignment_can_explain_which_finished_job_released_a_runner() {
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..passed("prepare")
    };
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1"), passed("prepare")],
        vec![bench_on("nuc-1"), prepare.clone()],
        async |hub, head| {
            let before = hub.github().runners_asked();
            list(hub, listing([true, false]));
            hub.github().hold_runners();
            until("an idle sample after prepare finished", || {
                hub.github().runners_asked() > before
            })
            .await;
            hub.github().of_workflow(
                "measure.yml",
                head,
                vec![bench_running_on("nuc-1"), prepare],
                Some(("measurement", timings())),
            );
            let jobs_before = hub.github().jobs_looked().len();
            hub.github().release_runners();
            until("the jobs response that names prepare's runner", || {
                hub.github().jobs_looked().len() > jobs_before
            })
            .await;
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_nuc_2_beside(&ran);
}

// The installation guide requires confirmation that a job ended before an idle read rules it out. An unknown
// job state with a runner assignment does not give that confirmation.
#[tokio::test]
async fn an_unknown_job_status_before_an_idle_read_does_not_establish_runner_reuse() {
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..check("prepare", Outcome::Unknown(Some("future".to_string())))
    };
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1"), prepare],
        vec![bench_on("nuc-1"), passed("prepare")],
        async |hub, _| {
            read_listing(hub, listing([true, false])).await;
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_no_disturbance(&ran);
}

// The installation guide permits a foreign-job report only when none of the slice's jobs accounts for the runner.
// A job seen on a runner before the sample can still account for it if GitHub leaves that job out of the next list.
#[tokio::test]
async fn an_assigned_measurement_job_missing_from_a_later_list_can_still_explain_its_busy_runner() {
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..check("prepare", Outcome::Pending)
    };
    let finished = Check {
        runner: prepare.runner.clone(),
        ..passed("prepare")
    };
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1"), prepare],
        vec![bench_on("nuc-1"), finished],
        async |hub, head| {
            let before = hub.github().runners_asked();
            list(hub, listing([true, true]));
            hub.github().hold_runners();
            until("a runner sample after both jobs were assigned", || {
                hub.github().runners_asked() > before
            })
            .await;
            hub.github().of_workflow(
                "measure.yml",
                head,
                vec![bench_running_on("nuc-1")],
                Some(("measurement", timings())),
            );
            hub.github().release_runners();
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_no_disturbance(&ran);
    assert_eq!(
        ran.said.iter().filter(|seen| matches!(seen, Seen::Runners(_))).count(),
        2,
        "both interference checks ran while prepare was missing"
    );
}

#[tokio::test]
async fn a_missing_measurement_job_cannot_explain_its_runners_busy_state_after_release() {
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..passed("prepare")
    };
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1"), prepare.clone()],
        vec![bench_on("nuc-1"), prepare],
        async |hub, head| {
            read_listing(hub, listing([true, false])).await;
            hub.github().of_workflow(
                "measure.yml",
                head,
                vec![bench_running_on("nuc-1")],
                Some(("measurement", timings())),
            );
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_nuc_2_beside(&ran);
}

// The run queues between jobs. Its queue check sees the first job's runner idle before the next job starts.
#[tokio::test]
async fn the_queue_check_between_measurement_jobs_can_establish_runner_reuse() {
    let hub = beside_hub(true).with(|config| config.start = config.slow_poll);
    hub.github().requeue_runs();
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..passed("prepare")
    };
    let ran = measure_with_jobs(
        &hub,
        vec![check("bench", Outcome::Queued), prepare.clone()],
        vec![bench_on("nuc-1"), prepare.clone()],
        async |hub, head| {
            let before = hub.github().runners_asked();
            read_listing(hub, listing([false, false])).await;
            assert_eq!(hub.github().runners_asked() - before, 1, "the queue check");
            hub.github().of_workflow(
                "measure.yml",
                head,
                vec![bench_running_on("nuc-1"), prepare],
                Some(("measurement", timings())),
            );
            hub.github().start_runs();
            read_listing(hub, listing([true, true])).await;
            assert_eq!(
                hub.github().runners_asked() - before,
                2,
                "the queue and interference checks"
            );
        },
    )
    .await;
    assert_nuc_2_beside(&ran);
}

// The first jobs response took long enough for its cache entry to expire before the queue check. Only the
// revalidation in that check sees the completed job before reading its runner idle.
#[tokio::test]
async fn the_queue_check_uses_jobs_revalidated_before_the_runner_read() {
    let hub = beside_hub(true).with(|config| config.start = config.slow_poll);
    hub.github().requeue_runs();
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..passed("prepare")
    };
    let queued = check("bench", Outcome::Queued);
    let ran = measure_with_jobs(
        &hub,
        vec![queued.clone(), check("prepare", Outcome::Queued)],
        vec![bench_on("nuc-1"), prepare.clone()],
        async |hub, head| {
            let github = hub.github();
            until("the measurement is seen queued", || !github.jobs_looked().is_empty()).await;
            let before = github.jobs_looked().len();
            github.delay_next_jobs(hub.host.tuned().start * 2);
            until("the old jobs response is ready", || github.jobs_looked().len() > before).await;
            let from = github.calls().len();
            let runners = github.runners_asked();
            github.hold_runners();
            github.of_workflow(
                "measure.yml",
                head,
                vec![queued, prepare.clone()],
                Some(("measurement", timings())),
            );
            until("the queue's runner read", || github.runners_asked() > runners).await;
            assert_eq!(&github.calls()[from..], ["jobs", "runners"]);
            assert!(
                github.jobs_looked()[before + 1].counted,
                "the revalidation saw prepare finish"
            );
            github.release_runners();
            until("the idle listing has been read", || {
                github.jobs_looked().len() > before + 2
            })
            .await;
            github.of_workflow(
                "measure.yml",
                head,
                vec![bench_running_on("nuc-1"), prepare],
                Some(("measurement", timings())),
            );
            github.start_runs();
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_nuc_2_beside(&ran);
}

// Only the second jobs read at a queue check names the runner of a job that spanned an earlier busy sample.
#[tokio::test]
async fn the_queue_check_can_resolve_an_earlier_busy_sample() {
    let hub = beside_hub(true).with(|config| config.start = config.slow_poll / 2);
    hub.github().requeue_runs();
    let prepare = check("prepare", Outcome::Pending);
    let ran = measure_with_jobs(
        &hub,
        vec![bench_running_on("nuc-1"), prepare.clone()],
        vec![bench_on("nuc-1")],
        async |hub, head| {
            let github = hub.github();
            read_listing(hub, listing([true, true])).await;
            let before = github.jobs_looked().len();
            github.delay_next_jobs(hub.host.tuned().start);
            until("the unassigned jobs read before the queue check", || {
                github.jobs_looked().len() > before
            })
            .await;
            let from = github.calls().len();
            let runners = github.runners_asked();
            github.hold_runners();
            list(hub, listing([true, false]));
            let assigned = Check {
                runner: Some("nuc-2".to_string()),
                ..prepare
            };
            github.of_workflow(
                "measure.yml",
                head,
                vec![bench_running_on("nuc-1"), assigned],
                Some(("measurement", timings())),
            );
            until("the queue's runner read", || github.runners_asked() > runners).await;
            assert_eq!(&github.calls()[from..], ["jobs", "runners"]);
            assert!(
                github.jobs_looked()[before + 1].counted,
                "the revalidation saw the assignment"
            );
            github.release_runners();
        },
    )
    .await;
    assert_no_disturbance(&ran);
    assert!(
        ran.said
            .iter()
            .any(|seen| matches!(seen, Seen::Runners(listed) if listed.busy == 2))
    );
    assert!(
        !ran.result.contains("A check for other jobs in slice"),
        "{}",
        ran.result
    );
}

// An incomplete listing can still report that a particular runner is idle. It cannot confirm interference.
#[tokio::test]
async fn a_partial_runner_listing_can_establish_runner_reuse_on_a_later_check() {
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..passed("prepare")
    };
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1"), prepare.clone()],
        vec![bench_on("nuc-1"), prepare],
        async |hub, _| {
            let partial = vec![
                runner("nuc-1", true, None, MACHINE),
                runner("nuc-2", true, Some(false), MACHINE),
                runner("nuc-3", true, Some(true), MACHINE),
            ];
            read_listing(hub, (Ok(partial), None)).await;
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_unknown_check(&ran, "did not say whether the runner nuc-1");
    assert_nuc_2_beside(&ran);
}

// GitHub says the first job completed with a cancelled conclusion. Its old assignment cannot explain reuse.
#[tokio::test]
async fn a_cancelled_completed_job_cannot_explain_runner_reuse() {
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..check("prepare", Outcome::Broken("cancelled".to_string()))
    };
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1"), prepare.clone()],
        vec![bench_on("nuc-1"), prepare],
        async |hub, _| {
            read_listing(hub, listing([true, false])).await;
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_nuc_2_beside(&ran);
}

// The job can finish between the runner listing and the fresh jobs response. That listing cannot establish that
// the runner went idle after the job ended.
#[tokio::test]
async fn an_idle_runner_read_before_a_job_is_seen_finished_does_not_explain_its_later_busy_state() {
    let prepare = Check {
        runner: Some("nuc-2".to_string()),
        ..passed("prepare")
    };
    let first = vec![bench_running_on("nuc-1"), check("prepare", Outcome::Queued)];
    let ran = measure_with_jobs(
        &beside_hub(true),
        first,
        vec![bench_on("nuc-1"), prepare.clone()],
        async |hub, head| {
            let before = hub.github().runners_asked();
            list(hub, listing([true, false]));
            hub.github().hold_runners();
            until("a runner listing while prepare is queued", || {
                hub.github().runners_asked() > before
            })
            .await;
            hub.github().of_workflow(
                "measure.yml",
                head,
                vec![bench_running_on("nuc-1"), prepare],
                Some(("measurement", timings())),
            );
            let jobs_before = hub.github().jobs_looked().len();
            hub.github().release_runners();
            until("a jobs read after the idle listing", || {
                hub.github().jobs_looked().len() > jobs_before
            })
            .await;
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    assert_no_disturbance(&ran);
    let counts: Vec<_> = ran
        .said
        .iter()
        .filter_map(|seen| match seen {
            Seen::Runners(listed) => Some(listed.busy),
            _ => None,
        })
        .collect();
    assert_eq!(counts, [1, 2]);
}

async fn measure_beside_an_unassigned_job(outcome: Outcome, ended: Outcome) -> Beside {
    let first = vec![bench_running_on("nuc-1"), check("prepare", outcome)];
    let finished = vec![bench_on("nuc-1"), check("prepare", ended)];
    measure_with_jobs(&beside_hub(true), first, finished, async |hub, _| {
        read_listing(hub, listing([true, true])).await;
        // A later sample of the measurement's own runner cannot tell which job used the other runner earlier.
        read_listing(hub, listing([true, false])).await;
    })
    .await
}

#[tokio::test]
async fn an_unassigned_queued_job_leaves_a_busy_runner_unattributed_beside_an_active_job() {
    let ran = measure_beside_an_unassigned_job(Outcome::Queued, Outcome::Passed).await;
    assert_no_disturbance(&ran);
    assert!(
        ran.said
            .iter()
            .any(|seen| matches!(seen, Seen::Runners(listed) if listed.busy == 2))
    );
    assert_unknown_check(
        &ran,
        "GitHub did not give all its job runner assignments while it listed these runners as busy (nuc-2)",
    );
}

#[tokio::test]
async fn a_skipped_job_does_not_hide_a_foreign_runner_beside_an_active_job() {
    let ran = measure_beside_an_unassigned_job(Outcome::Skipped, Outcome::Skipped).await;
    assert!(
        ran.said
            .iter()
            .any(|seen| matches!(seen, Seen::Beside { runners, .. } if runners == &["nuc-2"])),
        "{:?}",
        ran.said
    );
    assert!(ran.turns[0].disturbed, "{:?}", ran.turns);
    assert!(ran.result.contains("none of their runs"), "{}", ran.result);
    assert!(
        !ran.result.contains("A check for other jobs in slice"),
        "{}",
        ran.result
    );
}

// The run completes between scheduled looks. A busy runner after that cannot have interfered with the measurement.
#[tokio::test]
async fn a_completed_measurement_does_not_report_a_busy_runner() {
    let hub = beside_hub(true).with(|config| config.fast_poll = config.slow_poll);
    let ran = measure_with_bench(&hub, async |hub, _| {
        list(hub, listing([true, false]));
        until("the active measurement's runner listing", || {
            hub.github().runners_asked() >= 2
        })
        .await;
        hub.github().finish_runs();
        list(hub, listing([false, true]));
    })
    .await;
    assert_no_disturbance(&ran);
}

async fn assert_short_measurement_reports_interference(hub: &Hub, start_job: impl FnOnce(&Hub)) {
    hub.github().queue_runs();
    let ran = measure_with_bench(hub, async |hub, _| {
        until("the first jobs read while queued", || {
            !hub.github().jobs_looked().is_empty()
        })
        .await;
        let before = hub.github().jobs_looked().len();
        list(hub, listing([true, true]));
        start_job(hub);
        until("the first jobs read after starting", || {
            hub.github().jobs_looked().len() > before
        })
        .await;
        tokio::time::sleep(hub.host.config.slow_poll / 2).await;
    })
    .await;
    assert!(
        ran.said
            .iter()
            .any(|seen| matches!(seen, Seen::Beside { runners, .. } if runners == &["nuc-2"])),
        "{:?}",
        ran.said
    );
    assert!(ran.turns[0].disturbed, "{:?}", ran.turns);
    assert!(ran.result.contains("none of their runs"), "{}", ran.result);
}

// After leaving the queue, the slice stays active for less than a slow poll after its first active jobs read.
#[tokio::test]
async fn a_short_measurement_reports_a_foreign_job_after_leaving_the_queue() {
    assert_short_measurement_reports_interference(&beside_hub(true), |hub| hub.github().start_runs()).await;
}

// The workflow's usual duration would schedule another slow poll, which this slice ends before.
#[tokio::test]
async fn a_short_measurement_checks_for_interference_before_its_next_slow_poll() {
    let hub = beside_hub(true);
    hub.github()
        .ran_before("measure.yml", &hub.host.project.main, &[120; 5]);
    assert_short_measurement_reports_interference(&hub, |hub| hub.github().start_runs()).await;
}

// The jobs list sees the measurement start before the list of runs does.
#[tokio::test]
async fn an_active_measurement_job_triggers_a_runner_check_while_the_run_still_says_queued() {
    let hub = beside_hub(true);
    hub.github()
        .ran_before("measure.yml", &hub.host.project.main, &[120; 5]);
    assert_short_measurement_reports_interference(&hub, |hub| hub.github().requeue_runs()).await;
}

// The first active jobs read comes a slow poll into the queue wait. The interference check's fast poll crosses the
// queue deadline while the status still says queued. The run's cached jobs have not expired at that poll.
#[tokio::test]
async fn due_queue_and_interference_checks_share_one_runner_list_and_one_job_revalidation() {
    let hub = beside_hub(true).with(|config| {
        config.fast_poll = config.slow_poll / 2;
        config.start = config.slow_poll + config.fast_poll / 2;
    });
    hub.github()
        .ran_before("measure.yml", &hub.host.project.main, &[120; 5]);
    hub.github().queue_runs();
    let ran = measure_with_bench(&hub, async |hub, _| {
        until("the queued jobs read", || !hub.github().jobs_looked().is_empty()).await;
        let queued_at = hub.github().jobs_looked()[0].at;
        let before = hub.github().runners_asked();
        list(hub, listing([true, true]));
        hub.github().requeue_runs();
        until("the first active jobs read", || hub.github().jobs_looked().len() >= 2).await;
        let pending_at = hub.github().jobs_looked()[1].at;
        assert!(
            pending_at - queued_at < hub.host.tuned().start,
            "the queue check is not yet due"
        );
        assert_eq!(hub.github().runners_asked(), before);
        let from = hub.github().calls().len();
        until("the interference sample", || hub.github().runners_asked() > before).await;
        let during_sample = hub.github().calls();
        assert_eq!(&during_sample[from..], ["runners", "jobs"]);
        let reads = hub.github().jobs_looked();
        assert_eq!(reads.len(), 3);
        assert!(
            reads[2].at - queued_at >= hub.host.tuned().start,
            "the queue check is now due"
        );
        assert!(
            reads[2].at - pending_at < hub.host.config.slow_poll,
            "the cached jobs have not expired"
        );
        assert!(
            !reads[2].counted,
            "the sample revalidated the same run's jobs with its entity tag"
        );
    })
    .await;
    assert!(
        ran.said
            .iter()
            .any(|seen| matches!(seen, Seen::Beside { runners, .. } if runners == &["nuc-2"]))
    );
}

// The run was active when GitHub was asked for the runners but had ended before the listing was read.
#[tokio::test]
async fn a_measurement_that_ends_during_the_runner_read_does_not_report_interference() {
    let hub = beside_hub(true);
    let own = bench_on("nuc-1");
    let pending = Check {
        outcome: Outcome::Pending,
        ..own.clone()
    };
    let ran = measure_with_jobs(&hub, vec![pending], vec![own.clone()], async |hub, head| {
        list(hub, listing([true, false]));
        let before = hub.github().runners_asked();
        hub.github().hold_runners();
        until("a runner read from the active run", || {
            hub.github().runners_asked() > before
        })
        .await;
        hub.github()
            .of_workflow("measure.yml", head, vec![own], Some(("measurement", timings())));
        hub.github().finish_runs();
        list(hub, listing([false, true]));
        hub.github().release_runners();
    })
    .await;
    assert_no_disturbance(&ran);
}

// One job ended before the runner listing and another started after it. Their statuses do not establish overlap.
#[tokio::test]
async fn a_change_of_jobs_across_the_runner_read_does_not_establish_interference() {
    let hub = beside_hub(true);
    let first = bench_on("nuc-1");
    let next = Check {
        runner: Some("nuc-1".to_string()),
        ..passed("next")
    };
    let finished = vec![first.clone(), next.clone()];
    let ran = measure_with_jobs(&hub, vec![bench_running_on("nuc-1")], finished, async |hub, head| {
        list(hub, listing([true, false]));
        passed_and_looked_again(hub, Duration::from_secs(1)).await;
        let before = hub.github().runners_asked();
        hub.github().hold_runners();
        until("the runner read between jobs", || hub.github().runners_asked() > before).await;
        list(hub, listing([false, true]));
        let jobs_read = hub.github().jobs_looked().len();
        hub.github().of_workflow(
            "measure.yml",
            head,
            vec![
                first,
                Check {
                    outcome: Outcome::Pending,
                    ..next
                },
            ],
            Some(("measurement", timings())),
        );
        hub.github().release_runners();
        until("the jobs read after the runner listing", || {
            hub.github().jobs_looked().len() > jobs_read
        })
        .await;
    })
    .await;
    assert_no_disturbance(&ran);
}

// On a machine the installation does not name engine-only, a busy runner may be one held at the gate or a job of a pull
// request, which the engine did not dispatch and does not look for: nothing is said, the turn is kept clear and keeps no
// count of checks, and the runners are not listed. Fails where a busy runner is reported there, where the turn keeps a
// count, or where the runners are listed.
#[tokio::test]
async fn a_busy_runner_on_a_machine_not_named_engine_only_is_not_reported_as_a_job_beside_a_measurement() {
    let ran = measures_while_runners_are(false, [true, true]).await;
    assert!(
        !ran.said.iter().any(|seen| matches!(seen, Seen::Beside { .. })),
        "{:?}",
        ran.said
    );
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert!(!turn.disturbed, "{turn:?}");
    assert_eq!(turn.runner_checks_complete, None, "{turn:?}");
    assert!(!ran.result.contains("none of their runs"), "{}", ran.result);
    assert_eq!(ran.runners_asked, 0, "the runners were not listed");
}

fn refused_listing() -> (Layer, Option<Layer>) {
    (Err("the token may not read the runners".to_string()), None)
}

async fn read_listing(hub: &Hub, runners: (Layer, Option<Layer>)) {
    let before = hub.github().runners_asked();
    list(hub, runners);
    until("a runner listing during the measurement", || {
        hub.github().runners_asked() > before
    })
    .await;
    tokio::time::sleep(Duration::from_millis(1)).await;
}

fn assert_unknown_check(ran: &Beside, why: &str) {
    assert_unknown_check_in(ran, 1, why);
}

fn assert_unknown_check_in(ran: &Beside, slice: usize, why: &str) {
    assert!(ran.result.contains("What the slices wrote to"), "{}", ran.result);
    assert_eq!(
        ran.result.matches("A check for other jobs in slice ").count(),
        1,
        "{}",
        ran.result
    );
    let warning = format!("A check for other jobs in slice {slice} on {MACHINE} could not be made because ");
    let Some((_, reason)) = ran.result.split_once(&warning) else {
        panic!("the warning belongs to slice {slice}: {}", ran.result);
    };
    assert!(reason.contains(why), "{}", ran.result);
}

// An unread runner list after dispatch does not make the engine release the machine early or report interference.
#[tokio::test]
async fn an_unread_runner_list_leaves_the_active_measurement_holding_its_machine() {
    let hub = beside_hub(true);
    let ran = measure_with_bench(&hub, async |hub, _| {
        read_listing(hub, refused_listing()).await;
        assert!(hub.host.config.machines.held(MACHINE), "the workflow has not finished");
    })
    .await;
    assert_no_disturbance(&ran);
    assert_unknown_check(&ran, "the token may not read the runners");
    assert!(ran.said.iter().any(|seen| matches!(
        seen, Seen::Runners(listed) if !listed.unreadable.is_empty()
    )));
}

async fn measure_after_a_queued_runner_check(runners: (Layer, Option<Layer>)) -> Beside {
    let hub = beside_hub(true).with(|config| config.start = Duration::from_millis(100));
    hub.github().queue_runs();
    measure_with_bench(&hub, async |hub, _| {
        read_listing(hub, runners).await;
        assert!(
            hub.github().cancels_at().is_empty(),
            "an incomplete listing does not cancel a queued measurement"
        );
        assert!(
            hub.host.config.machines.held(MACHINE),
            "the queued workflow still owns the machine"
        );
        list(hub, listing([true, false]));
        hub.github().start_runs();
        passed_and_looked_again(hub, Duration::from_secs(1)).await;
    })
    .await
}

// The admission list was readable. A later unread list while the dispatched run queues cannot cancel it early.
#[tokio::test]
async fn an_unread_runner_list_leaves_a_dispatched_measurement_queued() {
    let ran = measure_after_a_queued_runner_check(refused_listing()).await;
    assert_no_disturbance(&ran);
    assert_unknown_check(&ran, "the token may not read the runners");
}

#[tokio::test]
async fn a_queued_measurement_reports_an_unread_organisation_even_with_an_online_runner() {
    let (repository, _) = listing([true, false]);
    let ran = measure_after_a_queued_runner_check((repository, Some(Err("no organisation runners".to_string())))).await;
    assert_no_disturbance(&ran);
    assert_unknown_check(&ran, "no organisation runners");
}

#[tokio::test]
async fn a_queued_measurement_reports_an_online_runner_with_no_busy_status() {
    let ran = measure_after_a_queued_runner_check((Ok(vec![runner("nuc-1", true, None, MACHINE)]), None)).await;
    assert_no_disturbance(&ran);
    assert_unknown_check(&ran, "did not say whether the runner nuc-1");
}

// Two incomplete reads while the second slice runs leave its hold in place and report its first gap once.
#[tokio::test]
async fn a_missing_busy_status_leaves_the_measurements_interference_check_unknown() {
    let ran = measure_on_second_slice(async |hub| {
        for name in ["nuc-1", "nuc-2"] {
            read_listing(hub, (Ok(vec![runner(name, true, None, MACHINE)]), None)).await;
            assert!(
                hub.host.config.machines.held(MACHINE),
                "the second slice has not finished"
            );
        }
    })
    .await;
    assert_no_disturbance_in(&ran, 2);
    assert_unknown_check_in(&ran, 2, "GitHub did not say whether the runner nuc-1");
}

// GitHub can say a runner is busy without naming it. Such an entry cannot establish the job's ownership.
#[tokio::test]
async fn an_unnamed_busy_runner_leaves_the_measurements_interference_check_unknown() {
    let hub = beside_hub(true);
    let ran = measure_with_bench(&hub, async |hub, _| {
        read_listing(hub, (Ok(vec![runner("", true, Some(true), MACHINE)]), None)).await;
    })
    .await;
    assert_no_disturbance(&ran);
    assert_unknown_check(&ran, "did not name a busy runner");
}

// Subsequent samples still run after an unread listing and can establish interference in the same slice.
#[tokio::test]
async fn a_measurement_can_report_a_foreign_job_after_an_unread_runner_list() {
    let hub = beside_hub(true);
    let ran = measure_with_bench(&hub, async |hub, _| {
        read_listing(hub, refused_listing()).await;
        read_listing(hub, listing([true, true])).await;
    })
    .await;
    assert_unknown_check(&ran, "the token may not read the runners");
    assert!(
        ran.said.iter().any(|seen| matches!(seen, Seen::Beside { .. })),
        "{:?}",
        ran.said
    );
    assert!(ran.turns[0].disturbed, "{:?}", ran.turns);
    assert!(ran.result.contains("none of their runs"), "{}", ran.result);
}

// The names of the busy runners of a machine are told only where GitHub says which are busy: where a layer of the
// runners cannot be read, or a runner of the machine does not say whether it is busy, why GitHub could not say is given
// and no list of busy runners, since an empty one would say the machine is free. A runner with another label, or one that
// is offline, is not the machine's. Fails where an unread layer or a runner that does not say is taken for one not busy.
#[tokio::test]
async fn the_busy_runners_of_a_machine_are_told_only_where_github_says_which_are_busy() {
    let hub = on_14900k(Hub::new());
    let told = |repository: Layer, organisation: Option<Layer>| {
        hub.github().lists_runners(repository, organisation);
        hub.host.busy_on(MACHINE)
    };
    let said = |busy: [Option<bool>; 2]| {
        Ok(vec![
            runner("a", true, busy[0], MACHINE),
            runner("b", true, busy[1], MACHINE),
            runner("c", true, Some(true), "other"),
            runner("d", false, Some(true), MACHINE),
        ])
    };
    assert_eq!(
        told(said([Some(true), Some(false)]), None).await.unwrap(),
        ["a".to_string()],
        "the busy ones of the machine"
    );
    assert_eq!(
        told(said([Some(false), Some(false)]), None).await.unwrap(),
        Vec::<String>::new()
    );
    let unsaid = told(said([Some(false), None]), None)
        .await
        .expect_err("a runner does not say");
    assert!(
        unsaid.why.contains("did not say whether the runner b"),
        "{}",
        unsaid.why
    );
    let unreadable = told(
        said([Some(false), Some(false)]),
        Some(Err("no organisation".to_string())),
    )
    .await
    .expect_err("a layer is unread");
    assert!(unreadable.why.contains("no organisation"), "{}", unreadable.why);
    let refused = told(Err("refused".to_string()), None)
        .await
        .expect_err("the repository's layer is unread");
    assert!(refused.why.contains("refused"), "{}", refused.why);
}

fn bench_failed_on(name: &str) -> Check {
    Check {
        runner: Some(name.to_string()),
        ..check("bench", Outcome::Failed("failure".to_string()))
    }
}

/// How many complete checks of the runners the result says slice `slice` had.
fn checks_said(result: &str, slice: usize) -> Option<u32> {
    let (_, rest) = result.split_once(&format!("Slice {slice}: "))?;
    rest.split_once(' ')?.0.parse().ok()
}

// A measurement whose job failed, with the runners read and none busy beside its run, says how many checks of the runners
// were complete and that none found a job beside the run, and keeps the same count on its turn, so that a turn not marked
// disturbed can be told from one never looked at. Fails where the result says nothing of the checks, where the count it
// says is not the turn's, or where it claims a job beside the run.
#[tokio::test]
async fn a_failed_measurement_says_how_many_complete_checks_of_the_runners_saw_no_job_beside_it() {
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1")],
        vec![bench_failed_on("nuc-1")],
        async |hub, _| {
            read_listing(hub, listing([false, false])).await;
            read_listing(hub, listing([false, false])).await;
            read_listing(hub, listing([false, false])).await;
        },
    )
    .await;
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert_eq!((turn.how, turn.disturbed), (HoldEnd::JobFailed, false), "{turn:?}");
    let said = checks_said(&ran.result, 1).unwrap_or_else(|| panic!("the checks are said: {}", ran.result));
    assert!(said >= 1, "{}", ran.result);
    assert_eq!(turn.runner_checks_complete, Some(said), "{turn:?}");
    assert!(
        ran.result.contains(&format!(
            "Slice 1: {said} complete check(s) of the runners of {MACHINE}, 0 seconds or more apart, none beside the \
             run; a job shorter than 0 seconds may be missed."
        )),
        "{}",
        ran.result
    );
    assert!(
        !ran.result.contains("A check for other jobs in slice"),
        "{}",
        ran.result
    );
}

// A measurement whose job failed while no check of the runners could be read says no complete check, with the reason in
// a sentence of its own, and its turn has a count of none. Fails where the count is left out, where 0 is said as a check
// that saw nothing, or where the reason is left out.
#[tokio::test]
async fn a_failed_measurement_with_no_complete_check_says_so_and_why() {
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1")],
        vec![bench_failed_on("nuc-1")],
        async |hub, _| {
            read_listing(hub, refused_listing()).await;
        },
    )
    .await;
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert_eq!(turn.runner_checks_complete, Some(0), "{turn:?}");
    assert!(
        ran.result.contains(&format!(
            "Slice 1: 0 complete check(s) of the runners of {MACHINE}, 0 seconds or more apart; a job shorter than 0 \
             seconds may be missed."
        )),
        "{}",
        ran.result
    );
    assert_unknown_check(&ran, "the token may not read the runners");
}

// Complete checks first and a read that failed after them: the result says the count of the complete ones, never that
// there was none, and says the failure in its own sentence. Fails where the failure drops the count, says no complete
// check beside a count above 0, or leaves the failure out.
#[tokio::test]
async fn a_failed_measurement_whose_runner_list_was_read_and_then_refused_says_both() {
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1")],
        vec![bench_failed_on("nuc-1")],
        async |hub, _| {
            read_listing(hub, listing([false, false])).await;
            read_listing(hub, listing([false, false])).await;
            read_listing(hub, listing([false, false])).await;
            read_listing(hub, refused_listing()).await;
        },
    )
    .await;
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    let said = checks_said(&ran.result, 1).unwrap_or_else(|| panic!("the checks are said: {}", ran.result));
    assert!(said >= 1, "{}", ran.result);
    assert_eq!(turn.runner_checks_complete, Some(said), "{turn:?}");
    assert_unknown_check(&ran, "the token may not read the runners");
}

// One complete check, then a busy runner that could not be told from the measurement's own and stays so to the end: the
// result says the count is 1, as the turn keeps it, and says the problem in its own sentence. The runners are read once
// for each listing given, and the last listing given is the one that cannot be placed, so a read the host makes again
// before the run ends counts nothing: the count is exact. Fails where a check that could not place a runner is counted
// as complete (the count is 2 or more), where the count is not the turn's, or where the problem is left out.
#[tokio::test]
async fn a_failed_measurement_with_an_unplaced_busy_runner_says_the_count_and_the_problem() {
    let first = vec![bench_running_on("nuc-1"), check("prepare", Outcome::Queued)];
    let finished = vec![bench_failed_on("nuc-1"), check("prepare", Outcome::Passed)];
    let ran = measure_with_jobs(&beside_hub(true), first, finished, async |hub, _| {
        read_listing(hub, listing([true, false])).await;
        read_listing(hub, listing([true, true])).await;
    })
    .await;
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert_eq!(turn.runner_checks_complete, Some(1), "{turn:?}");
    assert!(
        ran.result.contains(&format!(
            "Slice 1: 1 complete check(s) of the runners of {MACHINE}, 0 seconds or more apart, none beside the run; a \
             job shorter than 0 seconds may be missed."
        )),
        "{}",
        ran.result
    );
    assert_unknown_check(
        &ran,
        "GitHub did not give all its job runner assignments while it listed these runners as busy (nuc-2)",
    );
}

// A complete check that saw nothing, then one that saw a runner busy with a job that is none of the measurement's: the
// result says both checks were complete and that the readings may be disturbed, because the engine lists no other runs and
// cannot name the job, and does not say that none was beside the run. Fails where "none beside the run" is said of a turn
// that was disturbed, where the count is not 2 or not the turn's, or where the disturbance is said without that the engine
// lists no other runs.
#[tokio::test]
async fn a_failed_measurement_that_saw_a_runner_busy_beside_it_says_the_count_and_not_that_none_was_beside_the_run() {
    let ran = measure_with_jobs(
        &beside_hub(true),
        vec![bench_running_on("nuc-1")],
        vec![bench_failed_on("nuc-1")],
        async |hub, _| {
            read_listing(hub, listing([false, false])).await;
            read_listing(hub, listing([true, true])).await;
        },
    )
    .await;
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert_eq!((turn.how, turn.disturbed), (HoldEnd::JobFailed, true), "{turn:?}");
    assert_eq!(turn.runner_checks_complete, Some(2), "{turn:?}");
    assert!(
        ran.result.contains(&format!(
            "Slice 1: 2 complete check(s) of the runners of {MACHINE}, 0 seconds or more apart; a job shorter than 0 \
             seconds may be missed."
        )),
        "{}",
        ran.result
    );
    assert!(!ran.result.contains("none beside the run"), "{}", ran.result);
    assert!(
        ran.result.contains(
            "was busy with a job that is none of their runs, which the engine cannot name as it lists no other runs, so \
             what they measured may be disturbed."
        ),
        "{}",
        ran.result
    );
    assert!(
        !ran.result.contains("A check for other jobs in slice"),
        "{}",
        ran.result
    );
}

// A measurement that finished says nothing of the count, though its turn keeps it. Fails where a finished slice says the
// count, or where the turn keeps none.
#[tokio::test]
async fn a_finished_measurement_keeps_its_count_of_complete_checks_and_does_not_say_it() {
    let ran = measures_while_runners_are(true, [false, false]).await;
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert!(turn.runner_checks_complete.is_some_and(|n| n >= 1), "{turn:?}");
    assert!(!ran.result.contains("complete check(s)"), "{}", ran.result);
}
