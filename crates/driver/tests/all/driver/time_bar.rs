//! The time bar's reading of a long wait by looking at the two ends of a run of times (decision
//! `the-time-bar-looks-at-the-ends-of-a-run`) is what the exact reading, which decides each time on its own
//! (`Waits::at`, the reading the bar had before), gives, wherever no wait came and went between two times looked at.
//!
//! The reference is the exact reading itself: the decision says looking gives it up only for such a wait, so each test
//! here builds a work whose records change no wait inside a stretch of times that nothing else changes. What differs
//! between the cases are the things that are read at every time and cut a run: a pause of everything, a stop of the
//! engine, a cause every work shares that held the rounds of a service, a hold of the engine for the host, and another
//! work holding the turn, each set at random times, and the times given, all of them or only those that wait.

use std::collections::{BTreeSet, VecDeque};

use decide::run::Failure;
use driver::time::Waits;
use driver::{Kept, On, OutsideFailure, OutsideSpan, Service, Span, StopSpan};
use engine::{Effect, Event, Gate};
use flow::{Compiled, Has, Source, compile};
use store::{First, Item, ItemNumber, WorkHead, WorkNumber};
use work::{Spent, Stand, Stretch, Time, TurnSpan, Went, Work};

use crate::support;

/// The kinds of failure that held the rounds of a service, each a different wait.
const CAUSES: [Failure; 4] = [
    Failure::UsageLimit,
    Failure::CannotRun,
    Failure::Offline,
    Failure::Unavailable,
];

/// A writer the owner's request runs, which takes the turn, and the merge.
fn flow() -> Compiled {
    let text = r#"
        name = "small"
        order = ["write", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                 takes_turn = true\nwatches = [\"request\"]\noutputs = [\"text\"]\n\
                 [kinds]\nrequest = \"last_and_latest\"\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
    let source = Source {
        flow: text.to_string(),
        cells: [("write", write), ("merge", merge)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: support::beside_with(&[
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/text.toml", ""),
            ("blocks/merged.toml", "shown = true\n"),
        ]),
    };
    let has = Has {
        acts: ["merge".to_string()].into(),
        ..Has::default()
    };
    compile(&source, &has).expect("the definition compiles")
}

/// A work whose first round, begun at 0, failed at 1000; the owner let it on at 3000 while the agents' wait held its
/// round back, it began its round at 6000 and failed again at 7000; the request is written again at each of `writes`,
/// in order, which are records in a round, in a wait or after the last round, none of which changes what the work waits
/// for.
fn work_writing(flow: &Compiled, writes: &[u64]) -> Work {
    work_paused_writing(flow, writes, None)
}

/// The same work, the engine pausing it and the owner letting it on again at the two times `paused` gives, between
/// 3000 and 6000, while the agents' wait holds its round back.
fn work_paused_writing(flow: &Compiled, writes: &[u64], paused: Option<(u64, u64)>) -> Work {
    let mut work = Work::default();
    let wrote = |content: String| Event::Wrote {
        block: "request".into(),
        by: decide::Outsider::Person,
        content,
        matters: true,
        value: None,
    };
    let effects =
        engine::handle(flow, &mut work, Time(0).into(), wrote("Greet.".to_string())).expect("the request is taken");
    let run = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Round { run, .. } => Some(*run),
            _ => None,
        })
        .expect("the writer's round begins");
    let failed = || Event::Failed {
        run,
        why: "it broke".to_string(),
        failure: Failure::Other,
        resets: None,
        hindrance: None,
        spent: Spent::NOTHING,
        stopped_after_ms: None,
    };
    let held = |work: &mut Work, at: u64, event: Event, gate: Gate| {
        engine::handle_held(flow, work, Time(at).into(), event, decide::Room::FREE, gate).expect("it is taken")
    };
    let mut writes: VecDeque<u64> = writes.iter().copied().collect();
    let mut write_before = |work: &mut Work, until: u64| {
        while let Some(at) = writes.front().copied().filter(|at| *at < until) {
            writes.pop_front();
            let gate = match at {
                3000..6000 => Gate::Agents,
                _ => Gate::Open,
            };
            held(work, at, wrote(format!("Greet at {at}.")), gate);
        }
    };
    write_before(&mut work, 1000);
    engine::handle(flow, &mut work, Time(1000).into(), failed()).expect("the round fails");
    write_before(&mut work, 3000);
    held(&mut work, 3000, Event::Resumed, Gate::Agents);
    if let Some((pause, let_on)) = paused {
        write_before(&mut work, pause);
        let by_engine = Event::Paused {
            by: decide::Pauser::Engine,
            why: Some("A round of another work failed.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        };
        held(&mut work, pause, by_engine, Gate::Agents);
        write_before(&mut work, let_on);
        held(&mut work, let_on, Event::Resumed, Gate::Agents);
    }
    write_before(&mut work, 6000);
    held(&mut work, 6000, Event::Look, Gate::Open);
    write_before(&mut work, 7000);
    engine::handle(flow, &mut work, Time(7000).into(), failed()).expect("the round fails again");
    write_before(&mut work, u64::MAX);
    work
}

/// What reads the work on the flow, held on the version it is.
fn with_kept<T>(flow: &Compiled, work: &Work, read: impl FnOnce(&Kept<'_>) -> T) -> T {
    let head = WorkHead {
        number: WorkNumber(1),
        item: ItemNumber(1),
        flow: "small".to_string(),
        added: Time(0),
    };
    let first = First {
        title: "Greet".to_string(),
        level: None,
        project: None,
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    };
    let item = Item::new(ItemNumber(1), Time(0), first, Vec::new());
    let on = On::installed_flow(flow);
    let kept = Kept {
        head: &head,
        item: &item,
        flow,
        on: &on,
        accounts: None,
        passed: &[],
        work,
    };
    read(&kept)
}

/// A generator of numbers that is the same on every run, so that a failing case can be read again.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }

    fn chance(&mut self, in_n: u64) -> bool {
        self.below(in_n) == 0
    }

    /// A stretch inside the long wait and a little beyond it, which may have no end.
    fn stretch(&mut self) -> (u64, Option<u64>) {
        let from = 2000 + self.below(5000);
        let until = if self.chance(4) {
            None
        } else {
            Some(from + 100 + self.below(2500))
        };
        (from, until)
    }
}

/// Everything that holds the work and is read at every time, as a case sets it.
struct Case {
    spans: Vec<Span>,
    stops: Vec<StopSpan>,
    outside: Vec<OutsideSpan>,
    held: Vec<(Time, Time, Went)>,
    turns: Vec<(WorkNumber, Vec<TurnSpan>)>,
}

impl Case {
    /// Nothing holds the work.
    fn bare() -> Case {
        Case {
            spans: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            held: Vec::new(),
            turns: Vec::new(),
        }
    }

    fn random(rng: &mut Rng) -> Case {
        let mut case = Case::bare();
        // The turn the work wants from 3000 to 6000 hides a pause and a stop inside it, so it is there in half the cases.
        if rng.chance(2) {
            let wants = TurnSpan {
                from: Time(3000),
                until: Some(Time(6000)),
                stand: Stand::Wants {
                    since: Time(3000),
                    passed_over: false,
                },
                first: false,
                leads_since: None,
            };
            case.turns.push((WorkNumber(1), vec![wants]));
        }
        if rng.chance(2) {
            let (from, until) = rng.stretch();
            case.spans.push(Span {
                from: Time(from),
                until: until.map(Time),
            });
        }
        if rng.chance(2) {
            let (from, until) = rng.stretch();
            case.stops.push(StopSpan {
                from: Time(from),
                until: until.map(Time),
            });
        }
        for service in [Service::Agents, Service::Host] {
            if rng.chance(2) {
                let (from, until) = rng.stretch();
                let cause = CAUSES[rng.below(4) as usize];
                let mut failures = vec![OutsideFailure {
                    time: Time(from),
                    failure: cause,
                    why: "why it said".to_string(),
                    tried: Time(from),
                }];
                if rng.chance(2) {
                    let later = from + 50 + rng.below(1500);
                    let cause = CAUSES[rng.below(4) as usize];
                    failures.push(OutsideFailure {
                        time: Time(later),
                        failure: cause,
                        why: "why it said then".to_string(),
                        tried: Time(later),
                    });
                }
                case.outside.push(OutsideSpan {
                    service,
                    account: None,
                    from: Time(from),
                    until: until.map(Time),
                    failures,
                });
            }
        }
        if rng.chance(2) {
            let (from, until) = rng.stretch();
            case.held
                .push((Time(from), Time(until.unwrap_or(from + 700)), Went::HostLimit));
        }
        if rng.chance(2) {
            let (from, until) = rng.stretch();
            let holds = TurnSpan {
                from: Time(from),
                until: until.map(Time),
                stand: Stand::Holds,
                first: false,
                leads_since: None,
            };
            case.turns.push((WorkNumber(2), vec![holds]));
        }
        case
    }

    /// The waits of the work with this case's holds, read as of the time the bar goes on to.
    fn waits<'a>(&'a self, kept: Kept<'a>) -> Waits<'a> {
        let now = Time(20_000);
        let mut waits = Waits::new(
            kept,
            &self.spans,
            &self.stops,
            &self.outside,
            driver::time::lent(&self.turns),
            now,
        );
        waits.until = waits.until.map(|until| until.max(now));
        waits.held = self.held.clone();
        waits
    }
}

/// The writes of the case: a record every 130 milliseconds, but at the times something else happens.
fn writes() -> Vec<u64> {
    (1..70)
        .map(|i| i * 130)
        .filter(|at| ![1000, 3000, 6000, 7000].contains(at))
        .collect()
}

// Looking at the two ends of a run gives what deciding each time gives, whatever holds the work inside a long wait:
// a stop alone, and each of twelve cases of a pause, a stop, causes on the outside, a hold for the host and another
// work's turn at random times, read at every hundredth millisecond and again at only those times that wait (the way a
// bar is given them).
// Fails where a factor that is read at every time is read at the ends of a run only, where a run is not cut where one
// changes, or where a time is put in the wrong place.
#[test]
fn what_holds_a_work_inside_a_long_wait_is_what_deciding_each_time_gives_whatever_it_is_and_wherever_it_stands() {
    let flow = flow();
    let work = work_writing(&flow, &writes());
    let mut rng = Rng(7);
    let mut kinds = BTreeSet::new();
    // A stop of the engine alone in the wait for a slot, then twelve cases at random times.
    let stop = StopSpan {
        from: Time(3500),
        until: Some(Time(4500)),
    };
    let mut cases = vec![Case {
        stops: vec![stop],
        ..Case::bare()
    }];
    cases.extend((0..12).map(|_| Case::random(&mut rng)));
    for (case_number, case) in cases.iter().enumerate() {
        with_kept(&flow, &work, |kept| {
            let (mut exact, mut looking) = (case.waits(*kept), case.waits(*kept));
            let every: Vec<Time> = (0..120u64).map(|i| Time(i * 100)).collect();
            let by_time: Vec<Option<Went>> = every.iter().map(|at| exact.at(*at)).collect();
            assert_eq!(looking.wents(&every), by_time, "case {case_number}, every time");
            kinds.extend(by_time.iter().flatten().copied());
            // Only the times that wait.
            let waiting: Vec<Time> = every.iter().copied().filter(|at| exact.at(*at).is_some()).collect();
            let by_waiting: Vec<Option<Went>> = waiting.iter().map(|at| exact.at(*at)).collect();
            let mut again = case.waits(*kept);
            assert_eq!(
                again.wents(&waiting),
                by_waiting,
                "case {case_number}, the times that wait"
            );
        });
    }
    // The cases hold the work in many ways, not one.
    assert!(kinds.len() >= 4, "the cases made the work wait for {kinds:?}");
    assert!(
        kinds.contains(&Went::Stopping),
        "no case made the work wait for a stop: {kinds:?}"
    );
}

// What the engine held back for the host inside a long wait of many records is what it held, from the time it began up
// to the time it ended, and the wait on both sides of it is what it was: the work here, whose round the agents' wait holds
// from 3000 to 6000, has the host's hold from 4000 to 4500, a record every 130 milliseconds, read at every 10th.
// Fails where the hold is taken for part of a run, so that the time before and the time after it are looked at as one.
#[test]
fn a_hold_for_the_host_inside_a_long_wait_is_seen_from_its_begin_to_its_end() {
    let flow = flow();
    let work = work_writing(&flow, &writes());
    let case = Case {
        held: vec![(Time(4000), Time(4500), Went::HostLimit)],
        ..Case::bare()
    };
    with_kept(&flow, &work, |kept| {
        let (mut exact, mut looking) = (case.waits(*kept), case.waits(*kept));
        let times: Vec<Time> = (0..1200u64).map(|i| Time(i * 10)).collect();
        let by_time: Vec<Option<Went>> = times.iter().map(|at| exact.at(*at)).collect();
        let looked = looking.wents(&times);
        assert_eq!(looked, by_time);
        assert_eq!(looked[399], Some(Went::Slot), "a wait for a slot before it");
        assert_eq!(looked[400], Some(Went::HostLimit));
        assert_eq!(looked[449], Some(Went::HostLimit));
        assert_eq!(looked[450], Some(Went::Slot), "a wait for a slot after it");
    });
}

/// The times the work's waits may change at, from the first of its time to the last, as a reading of every time lists
/// them: its moments, the two ends, and the edges of all the case holds the work by, each once, in order.
fn every_time(waits: &Waits<'_>, work: &Work, case: &Case) -> Vec<Time> {
    let (from, until) = (waits.from.expect("a time"), waits.until.expect("a time"));
    let edges = |from: Time, until: Option<Time>| [Some(from), until].into_iter().flatten();
    let mut times = vec![from, until];
    times.extend(work.moments.iter().map(|m| m.at));
    times.extend(case.spans.iter().flat_map(|s| edges(s.from, s.until)));
    times.extend(case.stops.iter().flat_map(|s| edges(s.from, s.until)));
    for span in &case.outside {
        times.extend(edges(span.from, span.until));
        times.extend(span.failures.iter().map(|failed| failed.time));
    }
    times.extend(case.held.iter().flat_map(|(a, b, _)| [*a, *b]));
    times.extend((case.turns.iter()).flat_map(|(_, spans)| spans.iter().flat_map(|s| edges(s.from, s.until))));
    times.retain(|at| (from..=until).contains(at));
    times.sort();
    times.dedup();
    times
}

/// The stretches the waits at these times make: each from its time to the next, two that touch and wait for the same
/// being one.
fn joined(times: &[Time], wents: &[Option<Went>]) -> Vec<Stretch> {
    let mut out: Vec<Stretch> = Vec::new();
    for (pair, went) in times.windows(2).zip(wents) {
        let Some(went) = *went else { continue };
        match out.last_mut() {
            Some(last) if last.until == pair[0] && last.went == went => last.until = pair[1],
            _ => out.push(Stretch {
                from: pair[0],
                until: pair[1],
                went,
            }),
        }
    }
    out
}

// The stretches of what a work waited for, read by runs between what breaks them, are what reading every time its waits
// may change at gives: with nothing holding it, with a stop and the pause of everything whose edges fall at times of
// records, and in twelve cases of a pause, a stop, causes on the outside, a hold for the host and another work's turn
// at random times; the work writing a record every 130 milliseconds, two of them at one millisecond.
// Fails where a run is broken where nothing breaks it, or not where something does, or where a time is put at the
// wrong position among the times.
#[test]
fn the_stretches_read_by_runs_are_what_reading_every_time_gives_whatever_holds_the_work() {
    let flow = flow();
    let mut writes = writes();
    writes.push(2600);
    writes.sort();
    let work = work_writing(&flow, &writes);
    assert!(
        work.moments.windows(2).any(|pair| pair[0].at == pair[1].at),
        "two moments at one millisecond"
    );
    let distinct = driver::time::distinct_times(&work.moments);
    let mut rng = Rng(11);
    let at_records = Case {
        spans: vec![Span {
            from: Time(4550),
            until: Some(Time(5850)),
        }],
        stops: vec![StopSpan {
            from: Time(3900),
            until: Some(Time(5200)),
        }],
        ..Case::bare()
    };
    let mut cases = vec![Case::bare(), at_records];
    cases.extend((0..12).map(|_| Case::random(&mut rng)));
    for (case_number, case) in cases.iter().enumerate() {
        with_kept(&flow, &work, |kept| {
            let mut every = case.waits(*kept);
            let times = every_time(&every, &work, case);
            let wents = every.wents(&times);
            let mut by_runs = case.waits(*kept);
            assert_eq!(
                by_runs.wait_stretches(&distinct),
                joined(&times, &wents),
                "case {case_number}"
            );
        });
    }
}

// The engine's pause and the owner's letting on inside a wait for a slot, nothing of the work running between, cut the
// wait: the work waits for a slot, is paused from 4000 to 4500, and waits for a slot again. Read at every time, the
// waits are a slot, the owner, who lets on what the engine paused, and a slot; read by runs, the pause and the letting
// on break the run, though the same wait stands on both sides. Fails where the work's own pauses break no run, so that
// the wait is one run whose two ends are alike, filled as a wait for a slot.
#[test]
fn the_engines_pause_inside_a_wait_for_a_slot_breaks_the_run_read_by_runs() {
    let flow = flow();
    let work = work_paused_writing(&flow, &writes(), Some((4000, 4500)));
    let case = Case::bare();
    with_kept(&flow, &work, |kept| {
        let mut every = case.waits(*kept);
        let times = every_time(&every, &work, &case);
        let wents = every.wents(&times);
        let expected = joined(&times, &wents);
        let went_at = |at: u64| {
            (expected.iter())
                .find(|s| s.from <= Time(at) && Time(at) < s.until)
                .map(|s| s.went)
        };
        assert_eq!(
            [went_at(3900), went_at(4200), went_at(4600)],
            [Some(Went::Slot), Some(Went::Owner), Some(Went::Slot)],
            "{expected:?}"
        );
        let mut by_runs = case.waits(*kept);
        assert_eq!(
            by_runs.wait_stretches(&driver::time::distinct_times(&work.moments)),
            expected
        );
    });
}
