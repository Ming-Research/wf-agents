//! The engine's account of an engine-only machine under interleavings the single-order tests of `machines.rs` do not
//! make: runs placed and measurements asked for on several threads at once, a measurement stopped while it waits, two
//! measurements for one machine, a run found again after a restart on a machine a measurement holds, and the pick
//! over every combination of what it is given.
//!
//! The reference is the rule the work's plan and the decision `the-engine-places-each-run-on-a-machine-its-workflow-may-run-on`
//! give: a run is never placed on an engine-only machine from the moment a measurement asks for it to the end of that
//! request, and a measurement's turn is given only when no run the engine placed there is left; the pick takes the
//! work's build where it is open and has an idle runner, else the first open with one, else queues on the build or the
//! first open.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use service::Clock;
use store::WorkNumber;
use work::Time;

use super::super::machines::{Busy, Candidate, HoldOf, Idle, Machines, Why, choose};
use crate::held::Stop;
use crate::host::Failed;

/// A clock that always reads the same time.
struct Still;

impl Clock for Still {
    fn now(&self) -> Result<Time, String> {
        Ok(Time(7))
    }
}

/// A project that lists nothing on the machine: no run, no busy runner.
struct Quiet;

impl Busy for Quiet {
    fn going<'a>(
        &'a self,
        _machine: &'a str,
        _engine_only: bool,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn busy_runners<'a>(
        &'a self,
        _machine: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

const POLL: Duration = Duration::from_millis(2);

/// A project that lists nothing on the machine and counts how often it is asked.
#[derive(Default)]
struct Counting(AtomicUsize);

impl Busy for Counting {
    fn going<'a>(
        &'a self,
        _machine: &'a str,
        _engine_only: bool,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(Vec::new()) })
    }

    fn busy_runners<'a>(
        &'a self,
        _machine: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

// A project that says again that it measures on a machine, as its declaration is read again, is listed there once: the
// turn there asks it once, and another project is asked beside it. Fails where each reading adds the project again, so
// that the turn asks it as many times as it was said. Milliseconds alone; the one test of what a later reading of a
// declaration does to the list of projects that share a machine.
#[tokio::test]
async fn a_project_that_says_again_it_measures_on_a_machine_is_asked_once_beside_the_others() {
    let machines = Machines::new(Arc::new(Still));
    let (once, other) = (Arc::new(Counting::default()), Arc::new(Counting::default()));
    for _ in 0..3 {
        machines.share("nuc", Arc::downgrade(&once) as Weak<dyn Busy>);
    }
    machines.share("nuc", Arc::downgrade(&other) as Weak<dyn Busy>);
    let turn = machines
        .turn("nuc", WorkNumber(1), POLL, &Stop::never())
        .await
        .expect("the machine is looked at");
    assert!(turn.is_some());
    assert_eq!((once.0.load(Ordering::SeqCst), other.0.load(Ordering::SeqCst)), (1, 1));
}

/// Machines whose `nuc` is engine-only, and a project that lists nothing there.
fn engine_only_nuc() -> (Arc<Machines>, Arc<Quiet>) {
    let machines = Arc::new(Machines::new(Arc::new(Still)).engine_only(["nuc".to_string()]));
    let quiet = Arc::new(Quiet);
    machines.share("nuc", Arc::downgrade(&quiet) as Weak<dyn Busy>);
    (machines, quiet)
}

/// The request of a measurement of a work for the machine `nuc`.
fn of(work: u64) -> HoldOf<'static> {
    HoldOf {
        machine: "nuc",
        work: WorkNumber(work),
        asking: format!("call/{work}"),
        measure: "rust-build",
        again: 0,
        cores: Some(1),
    }
}

fn nuc_only() -> [String; 1] {
    ["nuc".to_string()]
}

// Runs are placed on three threads, as fast and full requests are, while measurements ask for the same machine one after
// another on a fourth: a run is never placed while a measurement holds the turn, and the turn is never given while a run
// is placed there. Fails where a placement slips in after the close, or the turn is given beside a placed run. Runs on
// real threads and real time, a few dozen turns of a few milliseconds; the one test of the account under true
// interleaving, which the tests that call the two in a fixed order cannot show.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn runs_placed_on_several_threads_never_overlap_a_turn_a_measurement_holds_on_an_engine_only_machine() {
    let (machines, quiet) = engine_only_nuc();
    let holding = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let placements = Arc::new(AtomicUsize::new(0));
    let refusals = Arc::new(AtomicUsize::new(0));
    let mut placers = Vec::new();
    for _ in 0..3 {
        let (machines, holding, done) = (machines.clone(), holding.clone(), done.clone());
        let (placements, refusals) = (placements.clone(), refusals.clone());
        placers.push(tokio::spawn(async move {
            while !done.load(Ordering::SeqCst) {
                match machines.place(&nuc_only(), None, &|_| Idle::Unlimited) {
                    Ok(placed) => {
                        placements.fetch_add(1, Ordering::SeqCst);
                        assert!(
                            !holding.load(Ordering::SeqCst),
                            "a run was placed on the machine while a measurement holds the turn"
                        );
                        tokio::task::yield_now().await;
                        assert!(
                            !holding.load(Ordering::SeqCst),
                            "a measurement was given the turn while a run was placed on the machine"
                        );
                        drop(placed);
                    }
                    Err(_) => {
                        refusals.fetch_add(1, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_micros(200)).await;
                    }
                }
            }
        }));
    }
    let measurer = {
        let (machines, holding, done) = (machines.clone(), holding.clone(), done.clone());
        tokio::spawn(async move {
            let stop = Stop::never();
            for n in 0..40 {
                let mut hold = machines.hold(&stop, of(n)).expect("asked");
                let turn = machines
                    .turn_held(&mut hold, POLL)
                    .await
                    .expect("the turn is waited for")
                    .expect("not told to stop");
                holding.store(true, Ordering::SeqCst);
                assert_eq!(machines.placed("nuc"), 0, "the turn was given beside a placed run");
                tokio::task::yield_now().await;
                assert!(
                    machines.place(&nuc_only(), None, &|_| Idle::Unlimited).is_err(),
                    "closed to the end"
                );
                holding.store(false, Ordering::SeqCst);
                drop(turn);
                drop(hold);
                tokio::task::yield_now().await;
            }
            done.store(true, Ordering::SeqCst);
        })
    };
    tokio::time::timeout(Duration::from_secs(60), async {
        measurer.await.expect("the measurements ran");
        for placer in placers {
            placer.await.expect("the placements ran");
        }
    })
    .await
    .expect("the measurements took their turns");
    assert!(
        placements.load(Ordering::SeqCst) > 0,
        "runs were placed between the turns"
    );
    assert!(refusals.load(Ordering::SeqCst) > 0, "the close was met by a placement");
    assert_eq!(machines.placed("nuc"), 0);
    drop(quiet);
}

// A run found again after the engine started again is on the machine already, so it is placed there whether or not a
// measurement has asked for the machine since; the measurement's turn still waits for it. Fails where the turn is given
// while such a run is placed on the machine. Its waits pass on the stopped clock.
#[tokio::test(start_paused = true)]
async fn a_run_found_again_on_a_machine_a_measurement_holds_is_waited_for_by_its_turn() {
    let (machines, _quiet) = engine_only_nuc();
    let stop = Stop::never();
    let mut hold = machines.hold(&stop, of(3)).expect("asked");
    let found = machines.place_found("nuc");
    assert_eq!((found.machine(), found.why()), ("nuc", Why::Found));
    assert_eq!(machines.placed("nuc"), 1);
    let waiting = machines.turn_held(&mut hold, POLL);
    tokio::pin!(waiting);
    tokio::select! {
        _ = &mut waiting => panic!("the turn is given while the run found again is on the machine"),
        () = tokio::time::sleep(Duration::from_millis(30)) => {}
    }
    drop(found);
    assert!(waiting.await.expect("waited").is_some());
    assert_eq!(machines.placed("nuc"), 0);
}

// Two measurements ask for one engine-only machine: it is closed while either is under way, so the first one's end does
// not open it under the second, and the second is given its turn at once when the first lets go of it. Fails where the
// machine opens at the first's end, or the second is not given its turn.
#[tokio::test(start_paused = true)]
async fn a_machine_two_measurements_ask_for_stays_closed_until_the_second_ends() {
    let (machines, _quiet) = engine_only_nuc();
    let stop = Stop::never();
    let mut first = machines.hold(&stop, of(1)).expect("asked");
    let mut second = machines.hold(&stop, of(2)).expect("asked");
    assert!(
        machines.place(&nuc_only(), None, &|_| Idle::Unlimited).is_err(),
        "closed by both"
    );
    let turn = machines
        .turn_held(&mut first, POLL)
        .await
        .expect("waited")
        .expect("not told to stop");
    let turn = {
        let waiting = machines.turn_held(&mut second, POLL);
        tokio::pin!(waiting);
        tokio::select! {
            _ = &mut waiting => panic!("the second is given the turn while the first holds it"),
            () = tokio::time::sleep(Duration::from_millis(30)) => {}
        }
        drop(turn);
        drop(first);
        assert!(
            machines.place(&nuc_only(), None, &|_| Idle::Unlimited).is_err(),
            "still closed: the second's request is under way"
        );
        waiting.await.expect("waited").expect("the turn passes to the second")
    };
    assert!(machines.place(&nuc_only(), None, &|_| Idle::Unlimited).is_err());
    drop(turn);
    drop(second);
    machines
        .place(&nuc_only(), None, &|_| Idle::Unlimited)
        .expect("open once both have ended");
}

// A measurement told to stop while it waits for the runs placed on the machine gives no turn, and the machine opens
// again when its request is dropped: a run asked for after waits no longer. Fails where the stopped request leaves the
// machine closed.
#[tokio::test(start_paused = true)]
async fn a_measurement_told_to_stop_while_it_waits_for_a_placed_run_opens_the_machine_again() {
    let (machines, _quiet) = engine_only_nuc();
    let (stop_it, told) = tokio::sync::watch::channel(false);
    let stop = Stop::told_by(told);
    let placed = machines.place(&nuc_only(), None, &|_| Idle::Unlimited).expect("placed");
    let mut hold = machines.hold(&stop, of(5)).expect("asked");
    let turn = {
        let waiting = machines.turn_held(&mut hold, POLL);
        tokio::pin!(waiting);
        tokio::select! {
            _ = &mut waiting => panic!("the turn is given while a run is placed"),
            () = tokio::time::sleep(Duration::from_millis(30)) => {}
        }
        stop_it.send(true).expect("told");
        waiting.await.expect("ends")
    };
    assert!(turn.is_none(), "told to stop, it has no turn");
    assert!(
        machines.place(&nuc_only(), None, &|_| Idle::Unlimited).is_err(),
        "closed while its request lives"
    );
    drop(hold);
    let again = machines
        .place(&nuc_only(), None, &|_| Idle::Unlimited)
        .expect("open once the request is dropped");
    assert_eq!(machines.placed("nuc"), 2);
    drop((placed, again));
    assert_eq!(machines.placed("nuc"), 0);
}

// A run that says it started, said twice, and then ends takes off the count of runs not started only itself: the other
// runs placed there still take their idle runners from the count GitHub's list gives. Fails where a second saying or the
// end of a started run takes another run's place from the count, which sends a run to a machine with no runner idle.
#[test]
fn a_run_said_started_twice_and_then_ended_takes_off_the_unstarted_count_only_itself() {
    let machines = Machines::new(Arc::new(Still));
    let declared = ["nuc".to_string(), "14900k".to_string()];
    let two = |_: &str| Idle::Known(2);
    let a = machines.place(&declared, None, &two).expect("placed");
    let b = machines.place(&declared, None, &two).expect("placed");
    assert_eq!((a.machine(), b.machine()), ("nuc", "nuc"));
    let c = machines.place(&declared, None, &two).expect("placed");
    assert_eq!(
        c.machine(),
        "14900k",
        "both idle runners of the first are taken by the runs not started"
    );
    a.started();
    a.started();
    drop(a);
    // `b` has not started: it still holds one of the two idle runners.
    let d = machines.place(&declared, None, &two).expect("placed");
    assert_eq!(d.machine(), "nuc");
    let e = machines.place(&declared, None, &two).expect("placed");
    assert_eq!(e.machine(), "14900k", "b and d take the two idle runners of nuc");
    assert_eq!((machines.placed("nuc"), machines.placed("14900k")), (2, 2));
    drop((b, c, d, e));
    assert_eq!((machines.placed("nuc"), machines.placed("14900k")), (0, 0));
}

// The pick over every combination of up to three machines declared, each open or closed and with no limit, no idle
// runner known or two, and the work's build nowhere, on each machine or on a machine not declared, against the rule as the
// plan states it: the machines open are taken in order with the work's build first; the first of them that has an idle
// runner (or no limit) is the place, `BuildHere` where it is the work's build, `First` otherwise; where none has one the
// run queues on the first of that order; a lone machine is `Only`; none where all are closed. Fails where any
// combination gives another place or reason.
#[test]
fn the_pick_gives_the_place_and_reason_the_rule_gives_for_every_combination_of_up_to_three_machines() {
    let names = ["a", "b", "c"];
    let idles = [Idle::Unlimited, Idle::Known(0), Idle::Known(2)];
    let mut checked = 0;
    for count in 1..=3usize {
        for state in 0..(6usize.pow(count as u32)) {
            // Each machine is one of six states: open or closed, with one of three idle counts; one digit each.
            let mut candidates = Vec::new();
            let mut rest = state;
            for machine in names.iter().take(count) {
                let digit = rest % 6;
                rest /= 6;
                candidates.push(Candidate {
                    machine,
                    closed: digit >= 3,
                    idle: idles[digit % 3],
                });
            }
            for built in [None, Some("a"), Some("b"), Some("c"), Some("elsewhere")] {
                checked += 1;
                let expected = {
                    let open: Vec<usize> = (0..count).filter(|&n| !candidates[n].closed).collect();
                    if open.is_empty() {
                        None
                    } else if count == 1 {
                        Some((0, Why::Only))
                    } else {
                        let mut order = open.clone();
                        if let Some(at) = order.iter().position(|&n| Some(names[n]) == built) {
                            let build = order.remove(at);
                            order.insert(0, build);
                        }
                        let has_one = |n: &usize| match candidates[*n].idle {
                            Idle::Unlimited => true,
                            Idle::Known(idle) => idle > 0,
                        };
                        match order.iter().copied().find(has_one) {
                            Some(n) if Some(names[n]) == built => Some((n, Why::BuildHere)),
                            Some(n) => Some((n, Why::First)),
                            None => Some((order[0], Why::Queued)),
                        }
                    }
                };
                assert_eq!(
                    choose(&candidates, built),
                    expected,
                    "{candidates:?} built on {built:?}"
                );
            }
        }
    }
    assert!(checked > 1000, "every combination was tried: {checked}");
}
