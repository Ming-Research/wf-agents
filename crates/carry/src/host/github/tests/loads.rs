//! What a wait for a run says of the machine it waits for, which the engine judges the machine's load by: a beat at each
//! look while a run waits for a runner or a measurement runs on the machine, the machine's runners as GitHub's list
//! says them at each window, and the turn a measurement holds, said when it is taken and when it is given back however
//! the measurement ends. The reports ask GitHub for nothing: the requests of a wait that says them are those of the same
//! wait that does not. A test that goes through a window stops the clock once the run is asked for
//! ([`stopped_once_asked`]), so that the requests of one wait are the same in each run of it.

use driver::load::{RunnersSeen, Seen};

use super::super::api::{Layer, Runner};
use super::fast::{junit_green, measured, measuring, named, timings};
use super::queued::{on_14900k, online, refused};
use super::*;

const MACHINE: &str = "14900k";

/// A runner GitHub lists, with the label of the machine or another.
fn runner(name: &str, online: bool, busy: Option<bool>, label: &str) -> Runner {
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
fn reports(heard: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<Seen> {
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
        runners
            .iter()
            .all(|seen| **seen == Seen::Runners(RunnersSeen { online: 2, busy: 1 })),
        "{runners:?}"
    );
    assert_eq!(
        beats + runners.len(),
        told.said.len(),
        "nothing else is said: {:?}",
        told.said
    );
}

// A list that could not be read whole, or that does not say whether a runner online is busy, gives no count of the
// machine: it is said no more than the beat, and not as a machine of idle runners. The run waits on all the same. Fails
// where a count of what part of the lists said is said as the machine's.
#[tokio::test]
async fn runners_that_could_not_be_counted_are_not_said_and_the_wait_goes_on() {
    let unknown = runner("one", true, None, "14900k");
    for listed in [(refused(), Some(online())), (Ok(vec![unknown]), None)] {
        let told = waits_for_a_runner(listed.clone(), true).await;
        assert!(told.runners_asked >= 2, "{listed:?}");
        assert!(told.said.contains(&Seen::Beat), "{:?}", told.said);
        assert!(
            told.said.iter().all(|seen| *seen == Seen::Beat),
            "{listed:?}: {:?}",
            told.said
        );
    }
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

/// A request for the measurement `compare` on the machine, whose run GitHub lists as `runners` say, and what it said of
/// the machine to the work's loop, with why it failed where it did.
async fn measures(runners: Option<(Layer, Option<Layer>)>) -> (Result<Option<String>, String>, Vec<Seen>) {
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
    (ended.map_err(|failed| failed.why), reports(&mut heard))
}

// A measurement says the turn it holds on the machine when it takes it, the machine at each look of its run, and that
// the turn is given back when its run has been read. Fails where the turn is not said as taken, or not as given back.
#[tokio::test]
async fn a_measurement_says_the_turn_it_holds_when_it_takes_it_and_when_it_gives_it_back() {
    let (ended, said) = measures(None).await;
    assert!(ended.expect("measured").is_some());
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
    let (ended, said) = measures(Some((Ok(Vec::new()), Some(Ok(Vec::new()))))).await;
    let why = ended.expect_err("no runner of its kind is online");
    assert!(why.starts_with("RUN-NO-RUNNER"), "{why}");
    assert_eq!(
        said.first(),
        Some(&Seen::Holds(Some("compare".to_string()))),
        "{said:?}"
    );
    assert_eq!(said.last(), Some(&Seen::Holds(None)), "{said:?}");
}
