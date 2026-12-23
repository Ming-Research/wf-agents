//! The load of a CI machine, said to the architect in an observation of the engine's own project where runs wait for a
//! runner longer than the machine's worst waits of earlier hours, or measurements hold the machine longer than its
//! earlier stretches. The expectations come from the rule the decision states (a line drawn from the history of the
//! machine itself: for a queue one value for each hour, the longest wait of the jobs created in it, for holds each
//! stretch; past the largest value left once the top one in twenty is set aside, by as much as that is past the median;
//! 19 values at least, met in 19 separate hours at least; a run's wait counted from when its oldest job that has not
//! started was created, as the history's waits are, and past the line only by more than the 1 s of GitHub's stamps) and
//! from the definition of each term, never from the code's own output.

use driver::load::{JUDGED_EVERY, RunnersSeen, Seen, UnreadableLayer};
use driver::{Along, Queued, Under};
use store::{HoldEnd, LayerKind, MachineHold, ObservationChange, Observations, RunnerLayer, Storage, TurnTaken};
use work::timed::{Job, Picked, Reading, Source};

use super::test_times::{ENGINE, observed_works, reading, timed};
use super::*;

const MACHINE: &str = "14900k";

/// A minute, in milliseconds.
const MINUTE: u64 = 60_000;

/// An hour, in milliseconds.
const HOUR: u64 = 60 * MINUTE;

/// A job of this name that ran on the machine, which waited this many milliseconds for a runner and which GitHub created
/// at this time; none of the machine where it is given none. The jobs of one run have names of their own: a reading
/// keeps one job of each name.
fn job(name: String, machine: Option<&str>, queued_millis: u64, created_at: u64) -> Job {
    Job {
        name,
        millis: Some(1_000),
        queued_millis: Some(queued_millis),
        passed: Some(true),
        named_check: true,
        machine: machine.map(str::to_string),
        runner: None,
        created_at: Some(created_at),
        failed_step: None,
        cut_off: false,
        stopped_step: None,
    }
}

/// A run of the fast workflow whose jobs ran on the machine and waited these milliseconds, the first created in hour
/// `from_hour` and each next an hour after the one before, and `others` jobs of another machine that waited for far
/// longer.
fn run_of(asking: &str, waits: &[u64], others: usize, from_hour: u64) -> Reading {
    let created = |n: u64| (from_hour + n) * HOUR;
    let jobs = (waits.iter().enumerate())
        .map(|(n, wait)| job(format!("check-{n}"), Some(MACHINE), *wait, created(n as u64)))
        .chain((0..others).map(|n| job(format!("other-{n}"), Some("github"), 1_000_000, created(n as u64))))
        .collect();
    Reading {
        jobs,
        ..reading(asking)
    }
}

/// What a project's listing of the machine's runners said: how many of the lists read were online and busy, and the lists
/// it could not read.
fn listing(source: &str, online: usize, busy: usize, unreadable: Vec<UnreadableLayer>) -> RunnersSeen {
    RunnersSeen {
        source: source.to_string(),
        online,
        busy,
        unreadable,
    }
}

/// A list of the repository's runners that GitHub refused.
fn repository_refused(name: &str) -> UnreadableLayer {
    UnreadableLayer {
        layer: RunnerLayer {
            kind: LayerKind::Repository,
            name: name.to_string(),
        },
        why: "HTTP 403: Resource not accessible by integration".to_string(),
    }
}

/// A list of the organisation's runners that GitHub refused.
fn organisation_refused(name: &str) -> UnreadableLayer {
    UnreadableLayer {
        layer: RunnerLayer {
            kind: LayerKind::Organisation,
            name: name.to_string(),
        },
        why: "HTTP 404: Not Found".to_string(),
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

/// The work's run waits for a runner of the machine, as what carries it out says it: its oldest job that has not started
/// was created at this time, where it says a time.
fn waits_for_runner(h: &mut H, work: WorkNumber, since: Option<Time>) {
    let under = under(h, work);
    h.dm().along(
        work,
        under,
        Some(Along::Runs {
            at: "link".to_string(),
            queued_for: Some(Queued {
                runner: MACHINE.to_string(),
                since: since.map(|since| since.0),
            }),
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
            reading: run_of("call/1", &waits, 20, 0),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, Some(began));
    // The run of another work waits for the same machine from 10 s later: both are said in the one observation.
    waits_for_runner(&mut h, b, Some(Time(began.0 + 10_000)));
    // 27 s is under the line: nothing is said.
    let early = Time(began.0 + 27_000);
    assert_eq!(h.dm().machine_seen(early, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
    // 13 s later the machine was judged half a minute before: it is not judged again, past the line or not.
    let soon = Time(early.0 + 13_000);
    assert_eq!(h.dm().machine_seen(soon, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    // 60 s is past the line, and the engine has listed the runners: all 8 online are busy.
    let past = Time(began.0 + 60_000);
    let runners = listing("acme/widgets", 8, 8, Vec::new());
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

// A machine whose jobs the engine kept waits of from fewer than 19 separate hours is not judged, however long a run
// waits for it: the line of too few occasions stands on too little. The jobs of another machine, many more than 19, are
// no history of this one. The 18 waits are 1 s .. 18 s, each met in an hour of its own; a 19th, in a 19th hour, gives the
// line of 19 values: 18 s left, median 10 s, so 26 s, and the run that waited 10 min is past it. Fails where fewer
// hours are judged, or where another machine's jobs count.
#[test]
fn a_run_is_not_said_to_wait_too_long_where_the_machines_waits_come_from_too_few_hours_to_draw_a_line() {
    let (mut h, a, _) = two_works();
    let waits: Vec<u64> = (1..=18).map(|n| n * 1_000).collect();
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/1", &waits, 30, 0),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, Some(began));
    let past = Time(began.0 + 600_000);
    assert_eq!(h.dm().machine_seen(past, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/2", &[19_000], 0, 18),
        },
    );
    let again = Time(past.0 + 40_000);
    assert_eq!(h.dm().machine_seen(again, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    assert!(said(&h)[0].1.contains("26 s"), "{}", said(&h)[0].1);
}

// A machine whose jobs the engine kept many waits of, but met within a few hours, is not judged: the jobs of one hour
// met one state of the machine, and are one value of the history, so that 4 hours are 4 values. The history has the
// shape of the recorded case, its waits 2 s to 6 s: 24 waits, in 4 readings an hour apart; a run that waited 15 s, and
// one that waited 10 min, are not said. Fails where the history is a value for each job (24 values, which the line of
// 9 s would be drawn from) and not for each hour.
#[test]
fn a_run_is_not_said_to_wait_too_long_where_the_machines_waits_are_many_but_come_from_a_few_hours() {
    let (mut h, a, _) = two_works();
    for k in 0..4u64 {
        let waits = [2_000, 3_000, 3_000, 3_000, 3_000, 6_000];
        let jobs = (waits.iter().enumerate())
            .map(|(n, wait)| job(format!("check-{n}"), Some(MACHINE), *wait, k * HOUR + n as u64 * 1_000))
            .collect();
        h.on(
            a,
            Event::Timed {
                reading: Reading {
                    jobs,
                    ..reading(&format!("call/{k}"))
                },
            },
        );
    }
    let began = h.now();
    waits_for_runner(&mut h, a, Some(Time(began.0 - 15_000)));
    assert_eq!(h.dm().machine_seen(began, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), [], "15 s is past the line of 9 s, which 4 hours cannot draw");
    waits_for_runner(&mut h, a, Some(Time(began.0 - 10 * MINUTE)));
    let later = Time(began.0 + JUDGED_EVERY);
    assert_eq!(h.dm().machine_seen(later, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
}

/// The jobs of the machine that GitHub created in the hours `0..worst.len()`: in each hour `others` jobs that waited 1 s
/// and one that waited the hour's worst wait, so that the history of the machine's worst waits is `worst` and the jobs'
/// own are mostly 1 s.
fn hours_of_waits(asking: &str, worst: &[u64], others: u64) -> Reading {
    let mut jobs = Vec::new();
    for (hour, worst) in worst.iter().enumerate() {
        let start = hour as u64 * HOUR;
        jobs.push(job(format!("worst-{hour}"), Some(MACHINE), *worst, start));
        for n in 0..others {
            jobs.push(job(
                format!("other-{hour}-{n}"),
                Some(MACHINE),
                1_000,
                start + 1_000 * (n + 1),
            ));
        }
    }
    Reading {
        jobs,
        ..reading(asking)
    }
}

// What a run's wait is judged by is the worst wait the machine gave in each hour, and not the wait of each job, which
// is 1 s to 2 s for almost every job, so that a line drawn from them stands at 1 s. The history is the recorded one of
// the machine `14900k`: 25 hours whose worst waits were 2 s in 14, 3 s in 3, 5 s, 8 s, 67 s twice, 86 s, 118 s, 361 s
// and 434 s, each hour with forty more jobs of 1 s, so that 11 of the 1,025 jobs waited more than 2 s. The line of those
// 25 values, worked out by hand: the median is 2 s, the top 2 are set aside, 118 s is the largest left, and
// 2 x 118 - 2 = 234 s, which is 3 min. A run that waited 9 s is not said, as the 10 runs of 2 s to 9 s that were no fault
// were not; one that waited 5 min is, once, past a line of 3 min. Fails where the line is drawn from each job's wait
// (it stands at 1 s and 9 s is said).
#[test]
fn a_run_is_said_to_wait_too_long_only_past_the_worst_waits_of_the_machines_earlier_hours() {
    let (mut h, a, _) = two_works();
    let mut worst = vec![2_000; 14];
    worst.extend([
        3_000, 3_000, 3_000, 5_000, 8_000, 67_000, 67_000, 86_000, 118_000, 361_000, 434_000,
    ]);
    h.on(
        a,
        Event::Timed {
            reading: hours_of_waits("call/1", &worst, 40),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, Some(Time(began.0 - 9_000)));
    assert_eq!(h.dm().machine_seen(began, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), [], "9 s is within what the machine's hours have met");
    let later = Time(began.0 + JUDGED_EVERY);
    waits_for_runner(&mut h, a, Some(Time(later.0 - 300_000)));
    assert_eq!(h.dm().machine_seen(later, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let said = said(&h);
    assert_eq!(said.len(), 1);
    for part in ["5 min", "past the line of 3 min"] {
        assert!(said[0].1.contains(part), "{part} is not in {}", said[0].1);
    }
}

// A wait that is no more than a stamp of GitHub's clock past the line is not past it: the history's values are whole
// seconds and the engine reads a run's wait on its own clock. The history is 19 hours whose worst wait was 2 s, with a
// job of 1 s beside it, so that the line of the worst waits is 2 s, and that of every job's wait 2.5 s. A run that waited
// 3 s is not said, one that waited 4 s is. Fails where 3 s is said.
#[test]
fn a_run_that_waited_a_stamp_more_than_the_line_of_a_quiet_machine_is_not_said() {
    let (mut h, a, _) = two_works();
    h.on(
        a,
        Event::Timed {
            reading: hours_of_waits("call/1", &[2_000; 19], 1),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, Some(Time(began.0 - 3_000)));
    assert_eq!(h.dm().machine_seen(began, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), [], "3 s is a stamp past the line of 2 s");
    let later = Time(began.0 + JUDGED_EVERY);
    waits_for_runner(&mut h, a, Some(Time(later.0 - 4_000)));
    assert_eq!(h.dm().machine_seen(later, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    assert!(said(&h)[0].1.contains("4 s"), "{}", said(&h)[0].1);
}

// A run is judged by what it has waited as its jobs are: from when GitHub created its oldest job that has not started,
// and not from when the engine first looked at it. Several jobs of a run, each waiting 3 s in turn, are 3 s at each look,
// not one wait that grows with the looks: at each of ten looks, each past the half minute after which a machine is judged
// again, the run says its oldest queued job was created 3 s before, and nothing is said where the history holds 20
// waits, each in an hour of its own, and its line is 27.5 s. Fails where the wait is counted from the first look.
#[test]
fn a_run_whose_jobs_each_wait_a_few_seconds_in_turn_is_not_said_to_wait_long_however_many_looks_there_are() {
    let (mut h, a, _) = two_works();
    let waits: Vec<u64> = (1..=20).map(|n| n * 1_000).collect();
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/1", &waits, 0, 0),
        },
    );
    let began = h.now();
    for look in 0..10u64 {
        let at = Time(began.0 + look * (JUDGED_EVERY + 4_000));
        waits_for_runner(&mut h, a, Some(Time(at.0 - 3_000)));
        assert_eq!(
            h.dm().machine_seen(at, ENGINE, a, MACHINE, Seen::Beat),
            Ok(0),
            "look {look}"
        );
    }
    assert_eq!(said(&h), []);
}

// A run that says it waits for a runner and not since when, as one with no job listed or none with a time, is not
// judged however long it has been said to wait: the engine does not know from when it has waited, and the time it was
// first said is no start. The history is long enough: a run that says its time 10 min back is said. Fails where the time
// of the first look stands for the start.
#[test]
fn a_run_that_says_no_start_of_its_wait_is_not_said_to_wait_long() {
    let (mut h, a, _) = two_works();
    let waits: Vec<u64> = (1..=20).map(|n| n * 1_000).collect();
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/1", &waits, 0, 0),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, None);
    let past = Time(began.0 + 600_000);
    assert_eq!(h.dm().machine_seen(past, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
    assert!(h.d().queued_of(a).is_empty(), "it waits since no time the engine knows");
    waits_for_runner(&mut h, a, Some(Time(past.0 - 600_000)));
    let later = Time(past.0 + JUDGED_EVERY);
    assert_eq!(h.dm().machine_seen(later, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
}

// A run that no longer waits (its round has ended) is not said, whatever it waited before.
#[test]
fn a_run_whose_round_has_ended_is_not_said_to_wait() {
    let (mut h, a, _) = two_works();
    let waits: Vec<u64> = (1..=20).map(|n| n * 1_000).collect();
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/1", &waits, 0, 0),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, Some(began));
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

/// The turn a measurement of the work asked for at `asked` and took at once, which ended at `ended`, in the form the host
/// says it in; `unseen` where the engine did not see all that was on the machine.
fn turn_of(work: WorkNumber, asked: u64, ended: u64, unseen: bool) -> MachineHold {
    MachineHold {
        work,
        asking: format!("call/{asked}"),
        measure: "measure".to_string(),
        again: 0,
        slice: None,
        visit: 0,
        machine: MACHINE.to_string(),
        asked: Time(asked),
        began: Some(Time(asked)),
        ended: Time(ended),
        cores: Some(1),
        how: HoldEnd::Finished,
        unseen,
        disturbed: false,
        runner_checks_complete: None,
    }
}

/// The host says the turn the work's measurement asked for ended: the driver keeps it.
fn says_the_turn_ended(h: &mut H, work: WorkNumber, hold: MachineHold) -> usize {
    let at = hold.ended;
    h.dm()
        .machine_seen(at, ENGINE, work, MACHINE, Seen::Held(hold))
        .expect("the driver answers")
}

// A turn the work's measurement says it took is kept as it is taken, and is its call's turn without an end, which the
// driver gives to that call, until the turn that ended with the same time asked is kept; it is read from the store again
// where the engine starts again, belongs to its work and its call alone, and adds nothing to the machine's stretches,
// which are judged by the turns that ended. Fails where a turn said as taken is not kept or not given back, is given to
// another work or another call, is lost by a restart, is given once its end is kept, or says anything of the machine.
#[test]
fn a_turn_said_as_taken_is_kept_and_given_back_until_the_turn_that_ended_is_kept_and_says_nothing_of_the_machine() {
    let (mut h, a, b) = two_works();
    let asked = h.now().0;
    let taken = TurnTaken {
        work: a,
        asking: "call/7".to_string(),
        measure: "measure".to_string(),
        again: 0,
        slice: None,
        visit: 0,
        machine: MACHINE.to_string(),
        asked: Time(asked),
        began: Time(asked + 200),
        cores: Some(1),
    };
    assert_eq!(
        h.dm()
            .machine_seen(Time(asked + 200), ENGINE, a, MACHINE, Seen::Taken(taken.clone())),
        Ok(0),
        "the turn taken says nothing of the machine's load"
    );
    assert_eq!(
        h.dm().measurement_turns(a, HaltId(7)).map(|turns| turns.unfinished),
        Ok(vec![taken.clone()])
    );
    assert_eq!(
        h.dm().measurement_turns(b, HaltId(7)).map(|turns| turns.unfinished),
        Ok(Vec::new()),
        "the turn is its work's"
    );
    assert_eq!(
        h.dm().measurement_turns(a, HaltId(8)).map(|turns| turns.unfinished),
        Ok(Vec::new()),
        "the turn is its call's"
    );
    h.restart();
    assert_eq!(
        h.dm().measurement_turns(a, HaltId(7)).map(|turns| turns.unfinished),
        Ok(vec![taken]),
        "the store still has it"
    );
    let ended = MachineHold {
        asking: "call/7".to_string(),
        ..turn_of(a, asked, asked + MINUTE, true)
    };
    assert_eq!(says_the_turn_ended(&mut h, a, ended.clone()), 0);
    assert_eq!(
        h.dm().measurement_turns(a, HaltId(7)).map(|turns| turns.unfinished),
        Ok(Vec::new()),
        "a turn whose end is kept is not without one"
    );
    assert_eq!(
        h.dm().measurement_turns(a, HaltId(7)).map(|turns| turns.ended),
        Ok(vec![ended])
    );
}

/// Gives the machine 19 stretches of measurements, the `n`th `n` minutes long, `apart` milliseconds apart from the time
/// `from`, each as a measurement takes the turn, gives it back and says its turn ended; gives the time after the last.
fn stretches_apart(h: &mut H, work: WorkNumber, from: u64, apart: u64) -> Time {
    let mut at = from;
    for n in 1..=19u64 {
        assert_eq!(takes_the_turn(h, work, Time(at), "measure"), 0);
        let ended = at + n * MINUTE;
        assert_eq!(gives_the_turn_back(h, work, Time(ended)), 0);
        assert_eq!(says_the_turn_ended(h, work, turn_of(work, at, ended, false)), 0);
        at += apart;
    }
    Time(at)
}

/// Gives the machine 19 stretches of measurements, the `n`th `n` minutes long, an hour apart from the time `from`: met
/// in 19 separate hours; gives the time after the last.
fn nineteen_stretches(h: &mut H, work: WorkNumber, from: u64) -> Time {
    stretches_apart(h, work, from, HOUR)
}

// Where a measurement takes the turn on a machine and gives it back, the turn is kept with the time it was asked for and
// ended; a stretch longer than the line of 19 earlier ones, worked out from those turns and met in 19 separate hours, is
// said once, with who holds the turn and who waits for it. The stretches are 1 min .. 19 min: the largest left is 18 min
// after the top one is set aside, the median 10 min, the line 26 min. A stretch of 25 min is not past it, and one of
// 27 min is. A stretch lasts while a measurement holds the turn or another waits for it. The history is read from the
// store again where the engine starts again. Fails where a stretch under the line is said, where the history is lost by
// a restart, where the stretch is said without who holds the turn, who waits for it and whose run waits in the
// machine's gate behind it, where a stretch is said twice, or where a turn that ended is not kept.
#[test]
fn a_stretch_of_measurements_longer_than_the_earlier_ones_is_said_once_with_who_holds_and_waits() {
    let (mut h, a, b) = two_works();
    let (_, c) = h.add_let_on(new_item("C", &[], "timed"));
    let from = h.now();
    let next = nineteen_stretches(&mut h, a, from.0);
    let kept = h.reader.machine_holds().expect("the turns are read");
    assert_eq!(kept.len(), 19);
    assert_eq!(kept[0], turn_of(a, from.0, from.0 + MINUTE, false));
    let last = from.0 + 18 * HOUR;
    assert_eq!(kept[18], turn_of(a, last, last + 19 * MINUTE, false));
    // The engine starts again; the turns are read from the store.
    h.restart();
    let b_under = under(&h, b);
    // A measurement of `a` takes the turn at `next`; the work `b` waits behind it.
    assert_eq!(takes_the_turn(&mut h, a, next, "rebuild"), 0);
    h.dm().along(
        b,
        b_under,
        Some(Along::WaitsForMachine {
            machine: MACHINE.to_string(),
            since: next.0 + 2_000,
            behind: Some(driver::TurnHeld {
                work: a,
                asking: "call/1".to_string(),
                measure: "rebuild".to_string(),
                began: None,
                too_long_ms: 60_000,
            }),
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
    // Its turn is kept as the host says it ended, and nothing is kept of the stretch, which is worked out from turns.
    assert_eq!(
        says_the_turn_ended(&mut h, a, turn_of(a, next.0, next.0 + 32 * MINUTE, false)),
        0
    );
    let kept = h.reader.machine_holds().expect("read");
    assert_eq!(kept.len(), 20);
    assert_eq!(kept[19], turn_of(a, next.0, next.0 + 32 * MINUTE, false));
    // `b` waits no more: the stretch ends, and nothing more is kept.
    h.dm().along(b, b_under, None);
    let ended = Time(next.0 + 34 * MINUTE);
    assert_eq!(h.dm().machine_seen(ended, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(h.reader.machine_holds().expect("read").len(), 20);
}

// Stretches the engine saw within a few hours are not a history to judge a stretch by: the 19 of them, each 20 minutes
// after the one before, are met in 7 separate hours, so that a stretch of an hour, past the line of 26 min that they
// draw, is not said. Fails where 19 stretches are judged though they were met in 7 hours.
#[test]
fn a_stretch_is_not_said_where_the_earlier_ones_were_met_in_too_few_hours() {
    let (mut h, a, _) = two_works();
    let from = h.now();
    let next = stretches_apart(&mut h, a, from.0, 20 * MINUTE);
    assert_eq!(h.reader.machine_holds().expect("the stretches are read").len(), 19);
    assert_eq!(takes_the_turn(&mut h, a, next, "rebuild"), 0);
    let long = Time(next.0 + 60 * MINUTE);
    assert_eq!(h.dm().machine_seen(long, ENGINE, a, MACHINE, Seen::Beat), Ok(0));
    assert_eq!(said(&h), []);
}

// A stretch in which a measurement found a run on the machine that the engine's turns do not know did not begin where
// the engine saw it: it is not judged, since its length is not known, and the turn the host says ended is kept as one the
// engine did not see all of. Fails where its length is said, or where its turn is kept as one seen whole.
#[test]
fn a_stretch_that_did_not_begin_with_the_engines_own_turns_is_not_said_and_its_turn_is_kept_unseen() {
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
    let unseen = turn_of(a, next.0, long.0 + 1_000, true);
    assert_eq!(says_the_turn_ended(&mut h, a, unseen.clone()), 0);
    let kept = h.reader.machine_holds().expect("read");
    assert_eq!(kept.len(), 20);
    assert_eq!(
        kept[19], unseen,
        "the turn is kept, as one the engine did not see all of"
    );
}

// A runner busy with a job that is none of a measurement's run, which the measurement holding an engine-only machine
// saw, is said at once, without a history to judge it by, in one observation with the machine, who holds the turn and
// the runners by their names; it is said once while it stands unhandled and again once it is handled and a runner is
// seen busy again, and a machine's other kinds are said apart from it. Fails where it is not said, where it is said
// twice for one standing observation, where it is not said again after it is handled, where the runners or who holds
// the turn are left out, or where it takes the place of the observation of a hold or a queue.
#[test]
fn a_job_seen_beside_a_measurement_is_said_at_once_and_once_until_it_is_handled() {
    let (mut h, a, _) = two_works();
    let began = h.now();
    assert_eq!(takes_the_turn(&mut h, a, began, "rebuild"), 0);
    let seen = Time(began.0 + 90_000);
    let runners = vec!["nuc-2".to_string()];
    let beside = |runners| Seen::Beside {
        runners,
        listed: RunnersSeen {
            source: "owner/measurement".to_string(),
            online: 2,
            busy: 2,
            unreadable: Vec::new(),
        },
    };
    let other = RunnersSeen {
        source: "owner/other".to_string(),
        online: 5,
        busy: 1,
        unreadable: Vec::new(),
    };
    assert_eq!(
        h.dm().machine_seen(seen, ENGINE, a, MACHINE, Seen::Runners(other)),
        Ok(0)
    );
    assert_eq!(
        h.dm().machine_seen(seen, ENGINE, a, MACHINE, beside(runners.clone())),
        Ok(1)
    );
    let said_first = said(&h);
    assert_eq!(said_first.len(), 1);
    assert!(
        said_first[0].1.contains("2 of the 2 online ones were busy"),
        "{said_first:?}"
    );
    for part in [MACHINE, "nuc-2", "the measurement rebuild of", &a.to_string(), "90 s"] {
        assert!(
            said_first[0].0.contains(part) || said_first[0].1.contains(part),
            "{part:?} in {said_first:?}"
        );
    }
    // Seen again while the first stands unhandled: nothing is added.
    let again = Time(seen.0 + 60_000);
    assert_eq!(
        h.dm().machine_seen(
            again,
            ENGINE,
            a,
            MACHINE,
            beside(vec!["nuc-1".to_string(), "nuc-2".to_string()])
        ),
        Ok(0)
    );
    assert_eq!(said(&h).len(), 1);
    // Handled, and a runner is seen busy beside the measurement once more: it is said again.
    handle(&mut h, 1);
    let later = Time(again.0 + 60_000);
    assert_eq!(h.dm().machine_seen(later, ENGINE, a, MACHINE, beside(runners)), Ok(1));
    // The handled one is no more listed: the one said now is the second observation.
    let numbers: Vec<u64> = (h.reader.engine_observations())
        .expect("the observations are read")
        .iter()
        .map(|observation| observation.number)
        .collect();
    assert_eq!(numbers, [2]);
}

// A call is given the machine of the work's build only where it is a call of `run_tests`, which places its runs by it:
// the machine of the work's latest fast run for that tool, and none for another tool or for a work with no placed run.
// Fails where another tool is given the machine, or `run_tests` is given none.
#[test]
fn a_call_of_run_tests_is_given_the_machine_of_the_works_build_and_a_call_of_another_tool_none() {
    let (mut h, a, b) = two_works();
    h.on(
        a,
        Event::Timed {
            reading: Reading {
                run: None,
                picked: Some(Picked {
                    machine: "nuc".to_string(),
                    why: "first".to_string(),
                }),
                ..reading("call/1")
            },
        },
    );
    assert_eq!(h.d().built_on_for_call(a, "run_tests"), Some("nuc".to_string()));
    for tool in ["query", "fork", "version"] {
        assert_eq!(h.d().built_on_for_call(a, tool), None, "{tool}");
    }
    assert_eq!(
        h.d().built_on_for_call(b, "run_tests"),
        None,
        "a work with no placed run"
    );
}

// The machine of a work's build is the one its latest run of the fast or the full workflow was placed on, where that
// run says where: the checkout and the build of a work are kept where its runs went. A measurement's run, which holds a
// machine of its own, and a run kept before runs were placed say nothing of it, and another work's runs are no work's
// of this. Fails where a measurement's machine is taken for the build's, where a run that says none hides the machine
// the work's earlier run says, or where the latest run does not count.
#[test]
fn the_machine_of_a_works_build_is_where_its_latest_fast_or_full_run_was_placed() {
    let (mut h, a, b) = two_works();
    assert_eq!(h.d().built_on(a), None, "no run has been placed");
    let placed = |asking: &str, source: Source, machine: Option<&str>| Reading {
        source,
        run: None,
        picked: machine.map(|machine| Picked {
            machine: machine.to_string(),
            why: "first".to_string(),
        }),
        ..reading(asking)
    };
    h.on(
        a,
        Event::Timed {
            reading: placed("call/1", Source::Fast, Some("nuc")),
        },
    );
    assert_eq!(h.d().built_on(a), Some("nuc".to_string()));
    for (asking, source, machine) in [
        ("call/2", Source::Measure, Some("14900k")),
        ("call/3", Source::Fast, None),
    ] {
        h.on(
            a,
            Event::Timed {
                reading: placed(asking, source, machine),
            },
        );
    }
    assert_eq!(
        h.d().built_on(a),
        Some("nuc".to_string()),
        "a measurement's machine, and a run that says none, leave the build where it was"
    );
    h.on(
        a,
        Event::Timed {
            reading: placed("run/1/round/1", Source::Full, Some("14900k")),
        },
    );
    assert_eq!(
        h.d().built_on(a),
        Some("14900k".to_string()),
        "the latest run says where"
    );
    // The run of the checks a project runs first is a run of the fast workflow, and builds in the work's checkout as one.
    h.on(
        a,
        Event::Timed {
            reading: placed("run/1/round/2", Source::First, Some("nuc")),
        },
    );
    assert_eq!(
        h.d().built_on(a),
        Some("nuc".to_string()),
        "the run of the first checks says where"
    );
    assert_eq!(h.d().built_on(b), None, "another work's runs are not this work's");
}

/// A job of the machine that GitHub created at this time, which waited and ran this long.
fn ran_job(name: &str, created: u64, queued: u64, millis: u64) -> Job {
    Job {
        millis: Some(millis),
        ..job(name.to_string(), Some(MACHINE), queued, created)
    }
}

/// A run of the fast workflow of one job.
fn fast_run(n: u64, created: u64, millis: u64) -> Reading {
    Reading {
        jobs: vec![ran_job("tests", created, 2_000, millis)],
        ..reading(&format!("call/{n}"))
    }
}

/// A run of the full workflows of one job.
fn full_run(n: u64, created: u64, millis: u64) -> Reading {
    Reading {
        source: Source::Full,
        workflow: "ci.yml".to_string(),
        jobs: vec![ran_job("full", created, 2_000, millis)],
        ..reading(&format!("run/{n}/round/1"))
    }
}

/// The twenty hours of fast jobs of a machine that a queue is judged against: in each a fast request of 10 s that began
/// 1 s into it, which waited 2 s for a runner.
fn twenty_fast_hours(h: &mut H, work: WorkNumber) {
    for hour in 0..20u64 {
        let reading = fast_run(hour, hour * HOUR + 1_000, 10_000);
        h.on(work, Event::Timed { reading });
    }
}

/// The twenty hours of jobs of the full workflows of a machine: in each a job of 10 s that began 2 s into it, which waited
/// 2 s for a runner.
fn twenty_full_hours(h: &mut H, work: WorkNumber) {
    for hour in 0..20u64 {
        let reading = full_run(hour, hour * HOUR + 2_000, 10_000);
        h.on(work, Event::Timed { reading });
    }
}

// A queue's observation says what the machine held in its latest hour, each figure against the machine's earlier hours of
// its own kind: here the fast jobs of the project took 50 s in five requests, against hours of one request of 10 s (the
// line of the seconds is 10 s, that of the number of requests 1, and the median run, 10 s, is within the line of 10 s); the
// jobs of the full workflows and the measurements, which held the machine 15 min, have no earlier hour of their own, so
// are not judged. The full job and the turn came after the last fast run was read, so the cause is worked out from the
// records as they stand. Fails where a figure is said against another's history, where a young history is judged, or
// where what came after the last fast run is not in it.
#[test]
fn a_queue_says_the_fast_jobs_of_its_latest_hour_against_the_hours_before_and_what_came_after_them() {
    let (mut h, a, _) = two_works();
    twenty_fast_hours(&mut h, a);
    for n in 0..5u64 {
        let reading = fast_run(20 + n, 20 * HOUR + n * MINUTE, 10_000);
        h.on(a, Event::Timed { reading });
    }
    h.on(
        a,
        Event::Timed {
            reading: full_run(20, 20 * HOUR + 5 * MINUTE, 20 * MINUTE),
        },
    );
    let ended = 20 * HOUR + 50 * MINUTE;
    assert_eq!(
        says_the_turn_ended(&mut h, a, turn_of(a, ended - 15 * MINUTE, ended, false)),
        0
    );
    let now = Time(20 * HOUR + 55 * MINUTE);
    waits_for_runner(&mut h, a, Some(Time(now.0 - 60_000)));
    assert_eq!(h.dm().machine_seen(now, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let text = said(&h)[0].1.clone();
    for part in [
        "What the machine held in its latest hour:",
        "the fast jobs of one took 50 s in 5 request(s) with a median run of 10 s",
        "the seconds are past the line of 10 s that its earlier hours draw",
        "the number of requests is past the line of 1 that its earlier hours draw",
        "the median run is within the line of its earlier hours",
        "the jobs of the checks before a merge took 20 min (not judged, as its earlier hours are too few)",
        "the measurements that held the machine took 15 min (not judged, as its earlier hours are too few)",
    ] {
        assert!(text.contains(part), "{part} is not in {text}");
    }
}

// The jobs of the full workflows are judged against the earlier hours of their own kind: a job of 20 min in an hour after
// twenty hours of jobs of 10 s is past the line of 10 s, while the one fast request of the hour has no earlier hour of its
// own and is not judged. Fails where the full jobs are judged by the fast jobs' hours, or the fast jobs by theirs.
#[test]
fn a_queue_says_the_full_jobs_of_its_latest_hour_against_their_own_earlier_hours() {
    let (mut h, a, _) = two_works();
    twenty_full_hours(&mut h, a);
    h.on(
        a,
        Event::Timed {
            reading: fast_run(20, 20 * HOUR + 1_000, 10_000),
        },
    );
    h.on(
        a,
        Event::Timed {
            reading: full_run(20, 20 * HOUR + 5 * MINUTE, 20 * MINUTE),
        },
    );
    let now = Time(20 * HOUR + 30 * MINUTE);
    waits_for_runner(&mut h, a, Some(Time(now.0 - 60_000)));
    assert_eq!(h.dm().machine_seen(now, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let text = said(&h)[0].1.clone();
    for part in [
        "the jobs of the checks before a merge took 20 min (past the line of 10 s that its earlier hours draw)",
        "the seconds are not judged, as its earlier hours are too few",
    ] {
        assert!(text.contains(part), "{part} is not in {text}");
    }
}

// In an hour like the ones before it every figure of the fast jobs is within its line, and says so; no turn of a
// measurement was kept in it, and the text names none. An hour of which the records hold no job is said so, not said
// idle. Fails where a figure within its line is said past it, a measurement is named that held nothing, or an hour with no
// job is said to hold nothing.
#[test]
fn a_queue_in_an_ordinary_hour_says_the_fast_figures_within_their_lines_and_an_empty_hour_says_so() {
    let (mut h, a, _) = two_works();
    twenty_fast_hours(&mut h, a);
    h.on(
        a,
        Event::Timed {
            reading: fast_run(20, 20 * HOUR + 1_000, 10_000),
        },
    );
    let now = Time(20 * HOUR + 30 * MINUTE);
    waits_for_runner(&mut h, a, Some(Time(now.0 - 60_000)));
    assert_eq!(h.dm().machine_seen(now, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let text = said(&h)[0].1.clone();
    assert!(
        text.contains("the seconds are within the line of its earlier hours; the number of requests is within the line of its earlier hours; the median run is within the line of its earlier hours"),
        "{text}"
    );
    assert!(
        !text.contains("measurements that held"),
        "no turn was kept in the hour: {text}"
    );
    // Ten hours later the engine's records hold no job of the machine in the hour.
    let observed = h.reader.engine_observations().expect("read")[0].number;
    handle(&mut h, observed);
    let later = Time(30 * HOUR + 10 * MINUTE);
    waits_for_runner(&mut h, a, Some(Time(later.0 - 60_000)));
    assert_eq!(h.dm().machine_seen(later, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let text = said(&h)[0].1.clone();
    assert!(
        text.contains("The engine's records hold no job of the machine in its latest hour, which is not that the machine was idle."),
        "{text}"
    );
}

// The run of the checks a project runs first is one of the check's own runs, beside its full workflows: its job of 20 min
// in an hour after twenty hours of full jobs of 10 s is counted with them, past their line, and is not counted with the
// fast requests, which have no earlier hour of their own. Fails where the run is left out of the check's jobs or counted
// as a fast request.
#[test]
fn a_queue_counts_the_run_of_the_first_checks_among_the_jobs_of_the_checks() {
    let (mut h, a, _) = two_works();
    twenty_full_hours(&mut h, a);
    let first = Reading {
        source: Source::First,
        workflow: "fast.yml".to_string(),
        ..full_run(20, 20 * HOUR + 5 * MINUTE, 20 * MINUTE)
    };
    h.on(a, Event::Timed { reading: first });
    let now = Time(20 * HOUR + 30 * MINUTE);
    waits_for_runner(&mut h, a, Some(Time(now.0 - 60_000)));
    assert_eq!(h.dm().machine_seen(now, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let text = said(&h)[0].1.clone();
    assert!(
        text.contains(
            "the jobs of the checks before a merge took 20 min (past the line of 10 s that its earlier hours draw)"
        ),
        "{text}"
    );
    assert!(!text.contains("the fast jobs of"), "{text}");
}

// In an hour like the ones before it the jobs of the full workflows are within their line, and say so. Fails where a job of
// an ordinary hour is said past its line.
#[test]
fn a_queue_in_an_ordinary_hour_says_the_full_jobs_within_their_line() {
    let (mut h, a, _) = two_works();
    twenty_full_hours(&mut h, a);
    h.on(
        a,
        Event::Timed {
            reading: full_run(20, 20 * HOUR + 2_000, 10_000),
        },
    );
    let now = Time(20 * HOUR + 30 * MINUTE);
    waits_for_runner(&mut h, a, Some(Time(now.0 - 60_000)));
    assert_eq!(h.dm().machine_seen(now, ENGINE, a, MACHINE, Seen::Beat), Ok(1));
    let text = said(&h)[0].1.clone();
    assert!(
        text.contains("the jobs of the checks before a merge took 10 s (within the line of its earlier hours)"),
        "{text}"
    );
}

// A machine whose runners a listing could not read in full is said in an observation of the engine's own project that
// `wait` lists, whether or not a run waits for it: once while it is not handled, not again once it is handled while the
// lists not read are those it named, again for a list that observation did not name (the organisation's, whose name is
// the front of the repository's full name), and not at all where every list is read. The observation names each list not
// read and holds GitHub's words, and the permission GitHub's table asks for it. Fails where a listing read in full is
// said, where the same list is said twice while it stands, where a handled observation is followed by another for the
// same list, where a new list is not said because its name is part of the one said, or where a list is said with no name
// or without GitHub's words.
#[test]
fn a_machine_whose_runners_cannot_all_be_read_is_said_once_and_again_only_for_a_list_not_said() {
    let (mut h, a, _) = two_works();
    let t0 = h.now();
    let at = |after: u64| Time(t0.0 + after * JUDGED_EVERY + 1);
    let seen = |h: &mut H, when: Time, unreadable: Vec<UnreadableLayer>| {
        let listed = listing("acme/widgets", 2, 1, unreadable);
        h.dm().machine_seen(when, ENGINE, a, MACHINE, Seen::Runners(listed))
    };
    // Every list read: nothing is said.
    assert_eq!(seen(&mut h, at(0), Vec::new()), Ok(0));
    assert_eq!(said(&h), []);
    // The repository's list refused: said, with its name, GitHub's words and the permission asked for it.
    assert_eq!(seen(&mut h, at(1), vec![repository_refused("acme/widgets")]), Ok(1));
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].project.as_deref(), Some(ENGINE));
    assert_eq!(kept[0].engine_work, None);
    assert!(
        kept[0].title.as_deref().is_some_and(|t| t.contains(MACHINE)),
        "{:?}",
        kept[0].title
    );
    for part in [
        "the repository acme/widgets",
        "HTTP 403: Resource not accessible by integration",
        "Administration",
    ] {
        assert!(kept[0].text.contains(part), "{part} is not in {}", kept[0].text);
    }
    assert_eq!(
        observed_works(&h),
        [None],
        "`wait` lists it, with no work of its own to name"
    );
    // Said again while it stands, the list is not said again.
    assert_eq!(seen(&mut h, at(2), vec![repository_refused("acme/widgets")]), Ok(0));
    assert_eq!(said(&h).len(), 1);
    // Handled, the same list is not said again: the installation may live without it.
    handle(&mut h, kept[0].number);
    assert_eq!(seen(&mut h, at(3), vec![repository_refused("acme/widgets")]), Ok(0));
    assert_eq!(said(&h), []);
    // The organisation's list is another list, though its name is the front of the repository's: it is said, with the
    // repository's list, which is not read still.
    assert_eq!(
        seen(
            &mut h,
            at(4),
            vec![repository_refused("acme/widgets"), organisation_refused("acme")]
        ),
        Ok(1)
    );
    let texts = said(&h);
    assert_eq!(texts.len(), 1);
    for part in [
        "the organisation acme",
        "HTTP 404: Not Found",
        "the repository acme/widgets",
    ] {
        assert!(texts[0].1.contains(part), "{part} is not in {}", texts[0].1);
    }
    // Every list read again: nothing more is said.
    assert_eq!(seen(&mut h, at(5), Vec::new()), Ok(0));
    assert_eq!(said(&h).len(), 1);
}

// A queue's observation says the count of the lists that were read as at least that many, with the list that was not
// read, whose it is and GitHub's words, in place of a count that says nothing of what is missing. The line is drawn from
// the 20 waits of the first test of this file. Fails where the count is said as the machine's whole, or where the list
// not read is left out of the queue's text.
#[test]
fn a_queue_says_the_count_of_the_lists_read_as_at_least_with_the_list_that_could_not_be_read() {
    let (mut h, a, _) = two_works();
    let waits: Vec<u64> = (1..=20).map(|n| n * 1_000).collect();
    h.on(
        a,
        Event::Timed {
            reading: run_of("call/1", &waits, 20, 0),
        },
    );
    let began = h.now();
    waits_for_runner(&mut h, a, Some(began));
    let past = Time(began.0 + 60_000);
    let listed = listing("acme/widgets", 3, 2, vec![repository_refused("acme/widgets")]);
    // The queue and the unread list are two observations.
    assert_eq!(
        h.dm().machine_seen(past, ENGINE, a, MACHINE, Seen::Runners(listed)),
        Ok(2)
    );
    let texts = said(&h);
    let queue = texts
        .iter()
        .find(|(title, _)| title.starts_with("Runs wait"))
        .expect("the queue is said");
    for part in [
        "at least 2 of at least 3 online ones were busy",
        "the repository acme/widgets",
        "HTTP 403: Resource not accessible by integration",
    ] {
        assert!(queue.1.contains(part), "{part} is not in {}", queue.1);
    }
    assert!(!queue.1.contains("2 of the 3 online ones were busy"), "{}", queue.1);
}
