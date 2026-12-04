//! The load of a CI machine, said to the architect in an observation of the engine's own project where runs wait for a
//! runner longer than the machine's jobs usually do, or measurements hold the machine longer than its earlier
//! stretches. The expectations come from the rule the decision states (a line drawn from the history of the machine
//! itself: past the largest value left once the top one in twenty is set aside, by as much as that is past the median;
//! 19 values at least) and from the definition of each term, never from the code's own output.

use driver::load::{RunnersSeen, Seen};
use driver::{Along, Under};
use store::{MachineHold, ObservationChange, Observations, Storage};
use work::timed::{Job, Reading};

use super::test_times::{ENGINE, observed_works, reading, timed};
use super::*;

const MACHINE: &str = "14900k";

/// A minute, in milliseconds.
const MINUTE: u64 = 60_000;

/// A job of this name that ran on the machine, which waited this many milliseconds for a runner; none of the machine
/// where it is given none. The jobs of one run have names of their own: a reading keeps one job of each name.
fn job(name: String, machine: Option<&str>, queued_millis: u64) -> Job {
    Job {
        name,
        millis: Some(1_000),
        queued_millis: Some(queued_millis),
        passed: Some(true),
        named_check: true,
        machine: machine.map(str::to_string),
        runner: None,
        created_at: None,
    }
}

/// A run of the fast workflow whose jobs ran on the machine and waited these milliseconds, and `others` jobs of
/// another machine that waited for far longer.
fn run_of(asking: &str, waits: &[u64], others: usize) -> Reading {
    let jobs = (waits.iter().enumerate())
        .map(|(n, wait)| job(format!("check-{n}"), Some(MACHINE), *wait))
        .chain((0..others).map(|n| job(format!("other-{n}"), Some("github"), 1_000_000)))
        .collect();
    Reading {
        jobs,
        ..reading(asking)
    }
}

/// Two works of the flow that reads times, let on, each with its writer's first round under way.
fn two_works() -> (H, WorkNumber, WorkNumber) {
    let mut h = H::with(vec![timed()]);
    let (_, a) = h.add_let_on(new_item("A", &[], "timed"));
    let (_, b) = h.add_let_on(new_item("B", &[], "timed"));
    (h, a, b)
}

/// The place of the work's writer's round under way.
fn under(h: &H, work: WorkNumber) -> Under {
    let (run, _, round, _) = h.round(work);
    Under::Round { run, round }
}

/// The work's run waits for a runner of the machine, as what carries it out said it at this time.
fn waits_for_runner(h: &mut H, work: WorkNumber, at: Time) {
    let under = under(h, work);
    h.dm().along(
        at,
        work,
        under,
        Some(Along::Runs {
            at: "link".to_string(),
            queued_for: Some(MACHINE.to_string()),
        }),
    );
}

/// What the engine said of the machines, as `wait` lists it: the texts, in the order they were added.
fn said(h: &H) -> Vec<(String, String)> {
    (h.reader
        .engine_observations()
        .expect("the observations are read")
        .into_iter())
    .map(|o| (o.title.unwrap_or_default(), o.text))
    .collect()
}

/// The observation of this number is handled: the architect deleted it.
fn handle(h: &mut H, number: u64) {
    let at = h.now();
    let observations = Observations::open(&h.db.path).expect("the observations open");
    let made = observations
        .change("The architect handled it.", &[(number, ObservationChange::Deleted)], at)
        .expect("the store answers")
        .expect("the change is made");
    assert_eq!(made, vec![true]);
}

// A run that waits for a runner of a machine longer than the machine's jobs waited is said, once, in an observation of
// the engine's own project that `wait` lists, and not said again while it stands unhandled; once handled, a run still
// waiting is said again. The line is drawn from 20 waits of 1 s, 2 s, .. 20 s: the 19 s is the largest left once the
// top one is set aside, the median is 10.5 s, and the line stands at 2 x 19 - 10.5 = 27.5 s. Jobs of another machine,
// which waited 1000 s, do not move it. Fails where a wait under the line is said, where the machine is judged by
// every machine's jobs, where the same wait is said twice, where each work's run is said in an observation of its own,
// or where a handled observation is never followed by another.
#[test]
fn a_run_that_waits_past_the_line_of_its_machines_waits_is_said_once_until_it_is_handled() {
    let (mut h, a, b) = two_works();
    let waits: Vec<u64> = (1..=20).map(|n| n * 1_000).collect();
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/1", &waits, 20),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, began);
    // The run of another work waits for the same machine from 10 s later: both are said in the one observation.
    waits_for_runner(&mut h, b, Time(began.0 + 10_000));
    // 27 s is under the line: nothing is said.
    let early = Time(began.0 + 27_000);
    assert_eq!(h.dm().machine_seen(early, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
    // 13 s later the machine was judged half a minute before: it is not judged again, past the line or not.
    let soon = Time(early.0 + 13_000);
    assert_eq!(h.dm().machine_seen(soon, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    // 60 s is past the line, and the engine has listed the runners: all 8 online are busy.
    let past = Time(began.0 + 60_000);
    let runners = RunnersSeen { online: 8, busy: 8 };
    assert_eq!(
        h.dm().machine_seen(past, ENGINE, a, MACHINE, Seen::Runners(runners)),
        Ok(1)
    );
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].project.as_deref(), Some(ENGINE));
    assert_eq!(kept[0].engine_work, None);
    assert!(kept[0].title.as_deref().is_some_and(|t| t.contains(MACHINE)));
    let text = &kept[0].text;
    for part in [
        MACHINE,
        "2 run(s)",
        &a.to_string(),
        &b.to_string(),
        "60 s",
        "27 s",
        "8 of the 8 online ones were busy",
    ] {
        assert!(text.contains(part), "{part} is not in {text}");
    }
    assert_eq!(
        observed_works(&h),
        [None],
        "`wait` lists it, with no work of its own to name"
    );
    // The same wait, longer, is not said again while the observation stands.
    let later = Time(began.0 + 120_000);
    assert_eq!(h.dm().machine_seen(later, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h).len(), 1);
    // Handled (here deleted, which the list no longer holds), the run that still waits is said again, now for the 180 s
    // it has waited.
    handle(&mut h, kept[0].number);
    assert_eq!(said(&h), []);
    let handled = Time(began.0 + 180_000);
    assert_eq!(h.dm().machine_seen(handled, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let said = said(&h);
    assert_eq!(said.len(), 1);
    assert!(said[0].1.contains("3 min"), "{}", said[0].1);
}

// A machine whose jobs the engine kept fewer than 19 waits of is not judged, however long a run waits for it: the
// line of too few values stands on too little. The jobs of another machine, many more than 19, are no history of this
// one. Fails where fewer values are judged, or where another machine's jobs count.
#[test]
fn a_run_is_not_said_to_wait_too_long_where_the_machines_jobs_are_too_few_to_draw_a_line() {
    let (mut h, a, _) = two_works();
    let waits: Vec<u64> = (1..=18).map(|n| n * 1_000).collect();
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/1", &waits, 30),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, began);
    let past = Time(began.0 + 600_000);
    assert_eq!(h.dm().machine_seen(past, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
    // A 19th wait gives the line, of 19 values: 18 s left, median 10 s, so 26 s; the run that waited 10 min is past it.
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/2", &[19_000], 0),
        },
    );
    let again = Time(past.0 + 40_000);
    assert_eq!(h.dm().machine_seen(again, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    assert!(said(&h)[0].1.contains("26 s"), "{}", said(&h)[0].1);
}

// A run that no longer waits (its round has ended) is not said, whatever it waited before.
#[test]
fn a_run_whose_round_has_ended_is_not_said_to_wait() {
    let (mut h, a, _) = two_works();
    let waits: Vec<u64> = (1..=20).map(|n| n * 1_000).collect();
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/1", &waits, 0),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, began);
    h.hands_in(a, &[("text", None)]);
    let past = Time(began.0 + 600_000);
    assert_eq!(h.dm().machine_seen(past, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
}

/// The work takes the turn on the machine at this time for the measurement `name`.
fn takes_the_turn(h: &mut H, work: WorkNumber, at: Time, name: &str) -> usize {
    h.dm()
        .machine_seen(at, ENGINE, work, MACHINE, Seen::Holds(Some(name.to_string())))
        .expect("the driver answers")
}

/// The work gives the turn back at this time.
fn gives_the_turn_back(h: &mut H, work: WorkNumber, at: Time) -> usize {
    h.dm()
        .machine_seen(at, ENGINE, work, MACHINE, Seen::Holds(None))
        .expect("the driver answers")
}

/// Gives the machine 19 stretches of measurements, the `n`th `n` minutes long, twenty minutes apart from the time
/// `from`; gives the time after the last.
fn nineteen_stretches(h: &mut H, work: WorkNumber, from: u64) -> Time {
    let mut at = from;
    for n in 1..=19u64 {
        assert_eq!(takes_the_turn(h, work, Time(at), "measure"), 0);
        assert_eq!(gives_the_turn_back(h, work, Time(at + n * MINUTE)), 0);
        at += 20 * MINUTE;
    }
    Time(at)
}

// Where a measurement takes the turn on a machine and gives it back, the stretch is kept, as the time the engine saw
// it begin and end; a stretch longer than the line of 19 earlier ones is said once, with who holds the turn and who
// waits for it. The stretches are 1 min .. 19 min: the largest left is 18 min after the top one is set aside, the
// median 10 min, the line 26 min. A stretch of 25 min is not past it, and one of 27 min is. A stretch lasts while a
// measurement holds the turn or another waits for it. The history is read from the store again where the engine starts
// again. Fails where a stretch under the line is said, where the history is lost by a restart, where the stretch is
// said without who holds the turn, who waits for it and whose run waits in the machine's gate behind it, where a stretch
// is said twice, or where a stretch ends while a measurement still waits for the turn.
#[test]
fn a_stretch_of_measurements_longer_than_the_earlier_ones_is_kept_and_said_once_with_who_holds_and_waits() {
    let (mut h, a, b) = two_works();
    let (_, c) = h.add_let_on(new_item("C", &[], "timed"));
    let from = h.now();
    let next = nineteen_stretches(&mut h, a, from.0);
    let kept = h.reader.machine_holds().expect("the stretches are read");
    assert_eq!(kept.len(), 19);
    let stretch = |began: u64, length: u64| MachineHold {
        machine: MACHINE.to_string(),
        began: Time(began),
        ended: Time(began + length),
    };
    assert_eq!(kept[0], stretch(from.0, MINUTE));
    assert_eq!(kept[18], stretch(from.0 + 18 * 20 * MINUTE, 19 * MINUTE));
    // The engine starts again; the stretches are read from the store.
    h.restart();
    let b_under = under(&h, b);
    // A measurement of `a` takes the turn at `next`; the work `b` waits behind it.
    assert_eq!(takes_the_turn(&mut h, a, next, "rebuild"), 0);
    h.dm().along(
        next,
        b,
        b_under,
        Some(Along::WaitsForMachine {
            machine: MACHINE.to_string(),
            since: next.0 + 2_000,
            behind: Some(a),
        }),
    );
    // A run of `c` waits in the machine's gate behind the measurement.
    let behind = Time(next.0 + 3_000);
    assert_eq!(
        h.dm().machine_seen(behind, ENGINE, c, MACHINE, Seen::Behind(true)),
        Ok(0)
    );
    let early = Time(next.0 + 25 * MINUTE);
    assert_eq!(h.dm().machine_seen(early, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
    let past = Time(next.0 + 27 * MINUTE);
    assert_eq!(h.dm().machine_seen(past, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let said = said(&h);
    assert_eq!(said.len(), 1);
    for part in [
        MACHINE,
        "27 min",
        "26 min",
        "the measurement rebuild of",
        &a.to_string(),
        &b.to_string(),
        "has not listed its runners yet",
    ] {
        assert!(said[0].1.contains(part), "{part} is not in {}", said[0].1);
    }
    let held_back = format!("behind them: {c}.");
    assert!(said[0].1.contains(&held_back), "{held_back} is not in {}", said[0].1);
    // Said once while it stands.
    let still = Time(next.0 + 31 * MINUTE);
    assert_eq!(h.dm().machine_seen(still, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    // The measurement gives the turn back, and `b` still waits for it: the stretch goes on.
    assert_eq!(gives_the_turn_back(&mut h, a, Time(next.0 + 32 * MINUTE)), 0);
    assert_eq!(h.reader.machine_holds().expect("read").len(), 19);
    // `b` waits no more: the stretch ended, and is kept as the engine saw it.
    h.dm().along(Time(next.0 + 33 * MINUTE), b, b_under, None);
    let ended = Time(next.0 + 34 * MINUTE);
    assert_eq!(h.dm().machine_seen(ended, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    let kept = h.reader.machine_holds().expect("read");
    assert_eq!(kept.len(), 20);
    assert_eq!(kept[19], stretch(next.0, 34 * MINUTE));
}

// A stretch in which a measurement found a run on the machine that the engine's turns do not know did not begin where
// the engine saw it: it is neither kept nor judged, since its length is not known. Fails where it is kept as a stretch
// that began when the engine first saw it hold, or where its length is said.
#[test]
fn a_stretch_that_did_not_begin_with_the_engines_own_turns_is_neither_kept_nor_said() {
    let (mut h, a, _) = two_works();
    let from = h.now();
    let next = nineteen_stretches(&mut h, a, from.0);
    assert_eq!(takes_the_turn(&mut h, a, next, "rebuild"), 0);
    let foreign = Time(next.0 + 1_000);
    assert_eq!(h.dm().machine_seen(foreign, ENGINE, a, MACHINE, Seen::Foreign), Ok(0));
    let long = Time(next.0 + 60 * MINUTE);
    assert_eq!(h.dm().machine_seen(long, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
    assert_eq!(gives_the_turn_back(&mut h, a, Time(long.0 + 1_000)), 0);
    assert_eq!(
        h.reader.machine_holds().expect("read").len(),
        19,
        "the stretch with a run the engine did not know is not kept"
    );
}
