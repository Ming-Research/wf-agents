//! What a wait for a run says of the machine it waits for, which the engine judges the machine's load by: a beat at each
//! look while a run waits for a runner or a measurement runs on the machine, the machine's runners as GitHub's list
//! says them at each window, and the turn a measurement holds, said when it is taken and when it is given back however
//! the measurement ends. The reports ask GitHub for nothing: the requests of a wait that says them are those of the same
//! wait that does not. A test that goes through a window stops the clock once the run is asked for
//! ([`stopped_once_asked`]), so that the requests of one wait are the same in each run of it.

use driver::load::{RunnersSeen, Seen, Unread};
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
                unread: Vec::new()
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
    let unread = Unread {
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
                unread: vec![unread.clone()]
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
    let place = hub.place();
    let branch = branch(&place);
    let repository = Mutex::new(());
    let asked = measured(&["compare"]);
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

// How the measurement's turn ended is told by what became of its run: the engine cancelled it for taking longer than its
// declaration lets it, or someone else cancelled it. Each is said as the way its turn ended, and in the result. The wait
// passes on the stopped clock; the one test of the turns of a run cut short.
#[tokio::test]
async fn a_measurement_cancelled_by_the_engine_or_by_a_person_says_its_turn_ended_so() {
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.too_long = "1m".to_string();
        ci.measure.get_mut("compare").expect("declared").too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![check("bench", Outcome::Pending)],
        Some(("measurement", timings())),
    );
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let (text, ()) = tokio::join!(asks_for_compare(&hub, call, &mut stop), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let text = text.expect("said").expect("run");
    assert!(
        text.contains(
            "It stopped because the run of slice 1 was cancelled by the engine for taking longer than what was left \
             of the time its slices may take together."
        ),
        "{text}"
    );
    let turns = turns_said(&mut heard);
    assert_eq!(
        turns.iter().map(|turn| turn.how).collect::<Vec<_>>(),
        [HoldEnd::OverLimit]
    );
    // A person cancels the run of the next request while it goes on.
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let (text, ()) = tokio::join!(asks_for_compare(&hub, call, &mut stop), async {
        until("the run of the next request", || hub.dispatched().len() >= 2).await;
        hub.github().cancel_runs();
    });
    let text = text.expect("said").expect("run");
    assert!(
        text.contains("It stopped because the run of slice 1 was cancelled by someone else."),
        "{text}"
    );
    let turns = turns_said(&mut heard);
    assert_eq!(
        turns.iter().map(|turn| turn.how).collect::<Vec<_>>(),
        [HoldEnd::Cancelled]
    );
}

// Where the engine cancels a measurement's run and the cancel never takes effect, its turn is said to have ended as one
// whose run GitHub had not ended, and the result says so. The waits pass on the stopped clock. Fails where it is said as
// one cancelled for taking too long, as one cancelled by someone else, or as finished.
#[tokio::test]
async fn a_measurement_whose_cancel_never_takes_effect_says_its_turn_ended_with_a_run_github_had_not_ended() {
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
    let (text, ()) = tokio::join!(asks_for_compare(&hub, call, &mut stop), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let text = text.expect("said").expect("run");
    assert!(
        text.contains(
            "It stopped because the run of slice 1 was cancelled by the engine for taking longer than what was left \
             of the time its slices may take together, and GitHub had not ended it a time the run may take after."
        ),
        "{text}"
    );
    let turns = turns_said(&mut heard);
    assert_eq!(
        turns.iter().map(|turn| turn.how).collect::<Vec<_>>(),
        [HoldEnd::Unended]
    );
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

/// A request for the measurement `compare`, whose run is under way with a job taken by the runner `nuc-1` for a second
/// of the clock that the test stops; the machine's two runners are idle until the run is asked for, and then listed as
/// `later` says. The installation names the machine engine-only where `engine_only` is true. The test lets a second pass
/// and then waits for the host to look at the runs once more, and ends the run; where `ends_at_a_look` the request ends
/// at the first look after the listing changes, so that no look follows and the second is only let pass. What the
/// request ended with, what the host said of the machine to the work's loop, and how many times the runners were listed.
async fn measures_while_listed(
    engine_only: bool,
    later: (Layer, Option<Layer>),
    ends_at_a_look: bool,
) -> (Result<Option<String>, Failed>, Vec<Seen>, usize) {
    let hub = on_14900k(Hub::new().with(measuring)).with(move |config| {
        config.slow_poll = Duration::from_millis(100);
        if engine_only {
            let machines = Machines::new(Arc::new(service::SystemClock)).engine_only(["14900k".to_string()]);
            config.machines = Arc::new(machines);
        }
    });
    let head = hub.committed().await;
    let own = Check {
        runner: Some("nuc-1".to_string()),
        ..passed("bench")
    };
    hub.github()
        .of_workflow("measure.yml", &head, vec![own], Some(("measurement", timings())));
    hub.github().runs_go_on();
    let (repository, organisation) = listing([false, false]);
    hub.github().lists_runners(repository, organisation);
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(7), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let branch = branch(&place);
    let asked = measured(&["compare"]);
    let repository = Mutex::new(());
    let run = hub.host.run_tests(&branch, &asked, hub.call(), &repository, &mut stop);
    let (ended, ()) = tokio::join!(run, async {
        stopped_once_asked(&hub, 1).await;
        let (repository, organisation) = later;
        hub.github().lists_runners(repository, organisation);
        match ends_at_a_look {
            true => tokio::time::sleep(Duration::from_secs(1)).await,
            false => passed_and_looked_again(&hub, Duration::from_secs(1)).await,
        }
        hub.github().finish_runs();
    });
    tokio::time::resume();
    // The workflow is told to take the gate where the machine is not engine-only, and nothing where it is.
    assert_eq!(
        gates_dispatched(&hub),
        [if engine_only { "" } else { "yes" }],
        "the input the engine fills with the gate"
    );
    (ended, reports(&mut heard), hub.github().runners_asked())
}

/// [`measures_while_listed`] with the machine's two runners busy as `busy` says, once the run is asked for.
async fn measures_while_runners_are(engine_only: bool, busy: [bool; 2]) -> Beside {
    let (ended, mut said, runners_asked) = measures_while_listed(engine_only, listing(busy), false).await;
    let turns = turns_of(&mut said);
    Beside {
        said,
        turns,
        result: ended.expect("measured").expect("a result"),
        runners_asked,
    }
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
    let beside: Vec<&Seen> = ran.said.iter().filter(|seen| matches!(seen, Seen::Beside(_))).collect();
    assert_eq!(beside, [&Seen::Beside(vec!["nuc-2".to_string()])], "{:?}", ran.said);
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

// A measurement of two slices on a machine the installation names engine-only, with a runner busy with a job of no run of
// the measurement's only while the second slice's run is under way: the result names the second slice alone and the
// machine, the second slice's turn is kept disturbed and the first's clear. Fails where the slice said is not the one
// that was timed beside a job (the first, or every one), or where one slice's mark is kept for another's turn. The second
// slice goes on until the test lets it end, with the clock stopped.
#[tokio::test]
async fn a_runner_busy_beside_the_second_of_two_slices_is_said_of_that_slice_alone_and_disturbs_its_turn_only() {
    let hub = on_14900k(Hub::new().with(for_an_hour)).with(|config| {
        config.slow_poll = Duration::from_millis(100);
        let machines = Machines::new(Arc::new(service::SystemClock)).engine_only([MACHINE.to_string()]);
        config.machines = Arc::new(machines);
    });
    let head = hub.committed().await;
    let own = Check {
        runner: Some("nuc-1".to_string()),
        ..passed("bench")
    };
    in_two_slices(&hub, &head, vec![own]);
    hub.github().runs_go_on_after(1);
    let (repository, organisation) = listing([false, false]);
    hub.github().lists_runners(repository, organisation);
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
        let (repository, organisation) = listing([true, true]);
        hub.github().lists_runners(repository, organisation);
        passed_and_looked_again(&hub, Duration::from_secs(1)).await;
        hub.github().finish_runs();
    });
    tokio::time::resume();
    let result = ended.expect("measured").expect("a result");
    let mut said = reports(&mut heard);
    let turns = turns_of(&mut said);
    let disturbed: Vec<bool> = turns.iter().map(|turn| turn.disturbed).collect();
    assert_eq!(
        disturbed,
        [false, true],
        "the first slice's turn is clear and the second's disturbed: {turns:?}"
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
        !ran.said.iter().any(|seen| matches!(seen, Seen::Beside(_))),
        "{:?}",
        ran.said
    );
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert!(!turn.disturbed, "{turn:?}");
    assert!(!ran.result.contains("none of their runs"), "{}", ran.result);
}

// On a machine the installation does not name engine-only, a busy runner may be one held at the gate or a job of a pull
// request, which the engine did not dispatch and does not look for: nothing is said, the turn is kept clear, and the
// runners are not listed. Fails where a busy runner is reported there, or where the runners are listed.
#[tokio::test]
async fn a_busy_runner_on_a_machine_not_named_engine_only_is_not_reported_as_a_job_beside_a_measurement() {
    let ran = measures_while_runners_are(false, [true, true]).await;
    assert!(
        !ran.said.iter().any(|seen| matches!(seen, Seen::Beside(_))),
        "{:?}",
        ran.said
    );
    let [turn] = &ran.turns[..] else {
        panic!("one turn is said: {:?}", ran.turns)
    };
    assert!(!turn.disturbed, "{turn:?}");
    assert!(!ran.result.contains("none of their runs"), "{}", ran.result);
    assert_eq!(ran.runners_asked, 0, "the runners were not listed");
}

// Where GitHub cannot say which runners of an engine-only machine are busy, the look for a job beside a measurement is
// not made as if none were: the request fails saying that the runners were not listed, and nothing is said to be beside
// or not beside the measurement. Fails where an unread list is taken for no runner busy, and the request ends as if
// nothing had happened.
#[tokio::test]
async fn a_look_beside_a_measurement_that_cannot_read_the_runners_fails_the_request_and_says_no_job_is_beside() {
    let refused_list = (Err("the token may not read the runners".to_string()), None);
    let (ended, said, _) = measures_while_listed(true, refused_list, true).await;
    let failed = ended.expect_err("the request does not end as if nothing were beside the measurement");
    assert!(
        failed.why.contains("did not list the runners of the machine 14900k")
            && failed.why.contains("the token may not read the runners"),
        "{}",
        failed.why
    );
    assert!(!said.iter().any(|seen| matches!(seen, Seen::Beside(_))), "{said:?}");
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
    let unread = told(
        said([Some(false), Some(false)]),
        Some(Err("no organisation".to_string())),
    )
    .await
    .expect_err("a layer is unread");
    assert!(unread.why.contains("no organisation"), "{}", unread.why);
    let refused = told(Err("refused".to_string()), None)
        .await
        .expect_err("the repository's layer is unread");
    assert!(refused.why.contains("refused"), "{}", refused.why);
}
