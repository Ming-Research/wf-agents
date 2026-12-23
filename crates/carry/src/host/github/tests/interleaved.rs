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
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use service::{Clock, MeasurementStatus, MeasurementWatch};
use store::{HoldEnd, MachineHold, RecoveryTarget, WorkNumber};
use tokio::sync::{oneshot, watch};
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
        slice: 0,
        visit: 0,
        cores: Some(1),
        too_long: Duration::from_secs(60),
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

/// A slice of a work that waits for its turn on `nuc` in a task of its own. It notes the work in `took` when it is given
/// the turn, holds the turn until it is let go, and then ends its request and says what was kept of it.
struct Waiting {
    status: watch::Sender<MeasurementStatus>,
    release: oneshot::Sender<()>,
    ended: tokio::task::JoinHandle<MachineHold>,
}

/// Asks for the turn of a slice of the work, and returns once the request stands in the queue.
async fn waiting_slice(machines: &Arc<Machines>, took: &Arc<Mutex<Vec<u64>>>, work: u64, repairs: bool) -> Waiting {
    let (status, receiver) = watch::channel(MeasurementStatus::default());
    status.send_modify(|status| status.repairs_main = repairs);
    let (asked, queued) = oneshot::channel();
    let (release, released) = oneshot::channel::<()>();
    let (machines, took) = (machines.clone(), took.clone());
    let ended = tokio::spawn(async move {
        let mut live = MeasurementWatch::fixed(false);
        live.receiver = receiver;
        let stop = Stop::never().measurements(Some(live), false);
        let mut hold = machines.hold(&stop, of(work)).expect("asked");
        asked.send(()).expect("the test waits for the request");
        let turn = machines
            .turn_held(&mut hold, POLL)
            .await
            .expect("the wait went on")
            .expect("a turn is given");
        took.lock().expect("the order is kept").push(work);
        released.await.expect("the test lets the turn go");
        drop(turn);
        hold.end(HoldEnd::Finished).expect("the turn ended")
    });
    queued.await.expect("the request was made");
    Waiting { status, release, ended }
}

/// Lets the tasks that can go on go on, as far as they can, on the stopped clock.
async fn settle() {
    tokio::time::sleep(Duration::from_millis(100)).await;
}

fn took_in_order(took: &Arc<Mutex<Vec<u64>>>) -> Vec<u64> {
    took.lock().expect("the order is kept").clone()
}

// Three slices wait behind the turn one holds, and the work of the first of them is paused: the next in line is given the
// turn when it is let go, not the paused one, and the paused slice, its work let on again, is asked for anew at the end of
// the line, behind the one that waited, taking its turn last on a second visit. Reference: the plan's rule that a pause
// removes an unsubmitted slice from the queue and a resume adds it again at the tail; the module's own words, `A pause
// withdraws a request from the queue until the work resumes`. Fails where a paused slice keeps its place in the line, is
// given the turn while paused, or comes back ahead of those that waited.
#[tokio::test(start_paused = true)]
async fn a_slice_passed_over_while_its_work_is_paused_asks_again_behind_the_slices_that_waited() {
    let (machines, _quiet) = engine_only_nuc();
    let held = (machines.turn("nuc", WorkNumber(1), POLL, &Stop::never()).await)
        .expect("the wait went on")
        .expect("the first turn");
    let took = Arc::new(Mutex::new(Vec::new()));
    let a = waiting_slice(&machines, &took, 2, false).await;
    let b = waiting_slice(&machines, &took, 3, false).await;
    let c = waiting_slice(&machines, &took, 4, false).await;
    a.status.send_modify(|status| status.pause_at(Time(8)));
    settle().await;
    assert!(took_in_order(&took).is_empty(), "the turn is held");
    assert!(
        machines.place(&nuc_only(), None, &|_| Idle::Unlimited).is_err(),
        "the two slices not paused still close the machine"
    );
    drop(held);
    settle().await;
    assert_eq!(took_in_order(&took), [3], "the slice of the paused work is passed over");
    a.status.send_modify(|status| status.paused = false);
    settle().await;
    assert_eq!(
        took_in_order(&took),
        [3],
        "the turn in hand is not taken from its holder"
    );
    b.release.send(()).expect("the slice waits");
    settle().await;
    assert_eq!(
        took_in_order(&took),
        [3, 4],
        "the slice that asked again stands behind the one that waited"
    );
    c.release.send(()).expect("the slice waits");
    settle().await;
    assert_eq!(took_in_order(&took), [3, 4, 2]);
    a.release.send(()).expect("the slice waits");
    let visits = [
        a.ended.await.unwrap().visit,
        b.ended.await.unwrap().visit,
        c.ended.await.unwrap().visit,
    ];
    assert_eq!(visits, [1, 0, 0], "only the slice that was paused made a second visit");
}

// A repair is first in the line, ahead of an ordinary slice that asked before it. Its work is paused and let on again
// while the turn is held: asked for anew, it is still a repair, so it is given the turn before the ordinary slice, and
// the ordinary one follows. Fails where the priority is lost with the place in the line, or where a repair that
// comes back stands behind those of its own kind only by the time it asked, after the ordinary slice.
#[tokio::test(start_paused = true)]
async fn a_repair_whose_work_was_paused_and_let_on_again_is_still_ahead_of_an_ordinary_slice() {
    let (machines, _quiet) = engine_only_nuc();
    let held = (machines.turn("nuc", WorkNumber(1), POLL, &Stop::never()).await)
        .expect("the wait went on")
        .expect("the first turn");
    let took = Arc::new(Mutex::new(Vec::new()));
    let ordinary = waiting_slice(&machines, &took, 2, false).await;
    let repair = waiting_slice(&machines, &took, 3, true).await;
    repair.status.send_modify(|status| status.pause_at(Time(8)));
    settle().await;
    repair.status.send_modify(|status| status.paused = false);
    settle().await;
    drop(held);
    settle().await;
    assert_eq!(took_in_order(&took), [3], "the repair is given the turn first");
    repair.release.send(()).expect("the slice waits");
    settle().await;
    assert_eq!(took_in_order(&took), [3, 2]);
    ordinary.release.send(()).expect("the slice waits");
    assert_eq!(repair.ended.await.unwrap().visit, 1);
    assert_eq!(ordinary.ended.await.unwrap().visit, 0);
}

/// A project whose look at what is going on the machine pauses the work of a slice, once, as it looks.
struct Pausing {
    status: watch::Sender<MeasurementStatus>,
    done: AtomicBool,
}

impl Busy for Pausing {
    fn going<'a>(
        &'a self,
        _machine: &'a str,
        _engine_only: bool,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
        if !self.done.swap(true, Ordering::SeqCst) {
            self.status.send_modify(|status| status.pause_at(Time(8)));
        }
        Box::pin(async { Ok(Vec::new()) })
    }

    fn busy_runners<'a>(
        &'a self,
        _machine: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

// The work of the slice at the head of the line is paused while the engine looks at what is on the machine, after which
// nothing is left in the way: the turn is not given, the machine is open to the runs of ordinary CI, and the slice, its work
// let on again, is asked for anew and takes the turn on its second visit. Reference: the plan's rule that eligibility is
// kept through the authorization and a pause removes the slice. Fails where the turn is authorized by the look that began
// before the pause, or where the machine stays closed to the paused slice.
#[tokio::test(start_paused = true)]
async fn a_pause_while_the_machine_is_looked_at_gives_no_turn_and_leaves_the_machine_open() {
    let machines = Arc::new(Machines::new(Arc::new(Still)).engine_only(["nuc".to_string()]));
    let (status, receiver) = watch::channel(MeasurementStatus::default());
    let pausing = Arc::new(Pausing {
        status: status.clone(),
        done: AtomicBool::new(false),
    });
    machines.share("nuc", Arc::downgrade(&pausing) as Weak<dyn Busy>);
    let mut live = MeasurementWatch::fixed(false);
    live.receiver = receiver;
    let stop = Stop::never().measurements(Some(live), false);
    let mut hold = machines.hold(&stop, of(5)).expect("asked");
    let mut waiting = Box::pin(machines.turn_held(&mut hold, POLL));
    tokio::select! {
        biased;
        _ = &mut waiting => panic!("a turn was given to a slice whose work was paused as the machine was looked at"),
        () = settle() => {}
    }
    assert!(
        machines.place(&nuc_only(), None, &|_| Idle::Unlimited).is_ok(),
        "the machine is open while the only slice is paused"
    );
    assert_eq!(machines.placed("nuc"), 0, "the placed run ended with the check");
    status.send_modify(|status| status.paused = false);
    let turn = waiting
        .await
        .expect("the wait went on")
        .expect("the resumed slice takes the turn");
    assert!(
        machines.place(&nuc_only(), None, &|_| Idle::Unlimited).is_err(),
        "the turn closes the machine"
    );
    drop(turn);
    assert_eq!(hold.end(HoldEnd::Finished).expect("ended").visit, 1);
}

// A machine whose startup check failed is passed over for another the measurement may use, even where the other is closed
// by a turn; a request asked of the faulted machine alone is refused with the words of the fault; where every machine it
// names has failed, it is the first's words that are given. Reference: the plan's rule that the machine stays unavailable,
// other eligible machines are tried, and the specific fault is returned to requests limited to it. Fails where the pick
// takes the faulted machine because the other is closed, or the faulted machine gives a turn.
#[tokio::test(start_paused = true)]
async fn a_machine_whose_startup_check_failed_is_passed_over_for_another_and_refuses_a_request_limited_to_it() {
    let machines = Machines::new(Arc::new(Still)).engine_only(["a".to_string(), "b".to_string()]);
    let target = |machine: &str| RecoveryTarget {
        project: "project".to_string(),
        branch: "main".to_string(),
        workflow: "measure.yml".to_string(),
        machine: machine.to_string(),
    };
    machines.register_recovery(&target("a"));
    assert_eq!(
        machines
            .fail_recovery(&target("a"), |_| "a cannot be read".to_string())
            .as_deref(),
        Some("a cannot be read")
    );
    let declared = ["a".to_string(), "b".to_string()];
    assert_eq!(machines.measurement_machine(&declared), "b");
    let held = (machines.turn("b", WorkNumber(1), POLL, &Stop::never()).await)
        .expect("the wait went on")
        .expect("the turn of b");
    assert_eq!(
        machines.measurement_machine(&declared),
        "b",
        "a machine closed by a turn is preferred to one kept from by a fault"
    );
    assert_eq!(machines.recovery_fault(&declared), None, "b has no fault");
    assert_eq!(
        machines.recovery_fault(&["a".to_string()]).as_deref(),
        Some("a cannot be read")
    );
    let refused = (machines.turn("a", WorkNumber(2), POLL, &Stop::never()).await)
        .err()
        .expect("the faulted machine gives no turn");
    assert!(refused.to_string().contains("a cannot be read"), "{refused}");
    drop(held);
    machines.register_recovery(&target("b"));
    assert!(
        machines
            .fail_recovery(&target("b"), |_| "b cannot be read".to_string())
            .is_some()
    );
    assert_eq!(machines.measurement_machine(&declared), "a");
    assert_eq!(machines.recovery_fault(&declared).as_deref(), Some("a cannot be read"));
}
