//! A stop changes nothing but that the driver, opened again on works going on, pauses everything until the owner lifts
//! it (property a-stop-changes-nothing; principle state-from-records): one history of seven items, some depending on
//! others, is played to its end with no stop; then again, for each `n` up to the most calls a step of it makes of the
//! store, once with the store failing at the `n`th call of every step that makes that many, and once with the process
//! stopping right after it. So every call of every step is cut once in each way. Where many steps make that many
//! calls, a play cuts only some of them, every few-th, so that each play cuts steps after the cuts of earlier steps
//! and none takes long; the plays are dealt out to the tests of the module
//! `a_history_stopped_at_any_call_of_the_store_ends_as_it_does_with_no_stop` ([`cases`], [`share`]). Each time the
//! driver is opened anew on the same file, giving nothing that was not pending and beginning nothing; the owner lifts
//! at once the pause it made, what it said was not kept is told again, what it gives is answered, and the history goes
//! on. Each ends with the same works, each entry added at the same time, the same decisions, and the same rounds and
//! calls given and answered, each once, as the history with no stop; and the driver says it kept what it was told
//! exactly when the store holds it.
//!
//! A store that fails from a call on stops the driver at that call, as one that fails there alone does, and is called
//! no more (test `a_store_that_fails_from_some_call_on_stops_the_driver_at_the_first` of the module `stopped`); the
//! driver is then opened anew on a store that works, so such a store needs no play of its own.
//!
//! The history: seven items are added (one with a first write), six let on and one later; the work of one is cancelled
//! with its round under way; one asks the owner a question, a person writes what ran it while it waits, and the owner
//! answers; another asks the owner a question and is cancelled while it waits, its question withdrawn; a person writes
//! an opinion for a writer while its round is under way. Every other step answers one of the things given to be done,
//! chosen by the step's number among them in a fixed order: a round hands in what its cell may write, or, in its first
//! round of a run given its task at some steps, asks for a tool, or in a first round hands in what it may not write; a
//! call has its result; a call withdrawn is said to be; a round stopped ends.
//!
//! The history is played on flows whose cells have ids a table of earlier ids may renumber, and at one step, before
//! the step's act, the engine is stopped and started again on a later version of them that renumbers the judge and the
//! draft ([`MOVE_AT`]): the works that have ended stay on the version they ended on, and the others are put on the
//! later one, what they recorded read through the renumbering (decisions `a-work-that-ended-stays-on-its-version` and
//! `a-move-is-read-through-the-renumberings`). The move is made the same way in the play with no stop and in each play
//! that cuts the store, and each cut play goes on from it on the later version, every start after it included, so that
//! every call of every step after it is cut on works that are moved or ended on the earlier version.

use std::collections::BTreeSet;

use driver::NewItem;
use store::WorkHead;

use super::*;

/// The step before whose act the engine is stopped and started again on the renumbered flows: after the steps that add
/// the items, let some on, cancel a work with its round under way and ask the owner, so that works have ended, are
/// going on at a round under way, wait for the owner and stand not begun.
const MOVE_AT: usize = 24;

/// The time of a step: a second after the one before, the same however often the step is told.
fn time(s: usize) -> Time {
    Time(START + 1_000_000 + s as u64 * 1000)
}

/// The work of the nth item of the history, each added under a home of its own, added before it, after the root of the
/// project, which is the first item.
fn w(n: u64) -> WorkNumber {
    WorkNumber(2 * n + 1)
}

/// What is done at step `s`, or none once the history has ended.
fn act(h: &H, s: usize) -> Option<Act> {
    let item = |n: u64| ItemNumber(2 * n + 1);
    let scripted = match s {
        0 => Act::Add(NewItem {
            writes: vec![first_write("request", None)],
            ..new_item("a", &[], "judged")
        }),
        1 => Act::Add(new_item("b", &[item(1)], "short")),
        2 => Act::Add(new_item("c", &[], "judged")),
        3 => Act::Add(new_item("d", &[item(2), item(3)], "judged")),
        4 => Act::Add(new_item("e", &[], "short")),
        5 => Act::Add(new_item("f", &[], "judged")),
        6 => Act::On(w(1), Event::Resumed),
        7 => Act::On(w(2), Event::Resumed),
        8 => Act::On(w(4), Event::Resumed),
        9 => Act::On(w(5), Event::Resumed),
        10 => Act::On(w(5), Event::Cancelled { why: None }),
        11 => Act::On(w(6), Event::Resumed),
        12 => {
            let (run, ..) = h.round(w(6));
            let came = Came::asks(vec![tool("search")]);
            Act::On(
                w(6),
                Event::Returned {
                    run,
                    came,
                    spent: spent(s as u64),
                },
            )
        }
        13 => Act::On(w(6), wrote("request", Outsider::Person, None)),
        14 => Act::On(w(1), wrote("opinions", Outsider::Person, None)),
        // The sixth's tool gives its result: its writer is entered again, for the result and the new request.
        15 => {
            let kept = h.d().work(w(6)).expect("the work is there");
            let r = &kept.work.records;
            let call = (r.halted.iter())
                .find(|c| !r.done.iter().any(|d| d.halt == c.halt))
                .expect("the call waits")
                .halt;
            Act::On(
                w(6),
                Event::Done {
                    halt: call,
                    result: "By name.".to_string(),
                },
            )
        }
        // The seventh asks for a tool and is cancelled while it waits: the call is withdrawn.
        16 => Act::Add(new_item("g", &[], "short")),
        17 => Act::On(w(7), Event::Resumed),
        18 => {
            let (run, ..) = h.round(w(7));
            let came = Came::asks(vec![tool("search")]);
            Act::On(
                w(7),
                Event::Returned {
                    run,
                    came,
                    spent: spent(s as u64),
                },
            )
        }
        19 => Act::On(w(7), Event::Cancelled { why: None }),
        20 => Act::On(w(3), Event::Resumed),
        _ => return answer(h, s),
    };
    Some(scripted)
}

/// One of the things given to be done and not yet answered, answered.
fn answer(h: &H, s: usize) -> Option<Act> {
    let outstanding = sorted(&h.outstanding);
    if outstanding.is_empty() {
        return (s < 20).then(|| Act::On(w(1), Event::Look));
    }
    let todo = outstanding[(s * 7) % outstanding.len()].clone();
    let event = match todo.effect {
        Effect::Round {
            run,
            cell,
            number,
            given,
        } => {
            let kept = h.d().work(todo.work).expect("the work is there");
            let came = if engine_cell(kept.flow, cell.as_str()) || matches!(given, Given::SentBack(_)) {
                proper(kept.flow, cell.as_str())
            } else if number == 1 && given == Given::Task && s % 5 == 1 {
                Came::asks(vec![tool("search")])
            } else if number == 1 && s % 7 == 3 {
                hands_in(&[("request", None)])
            } else {
                proper(kept.flow, cell.as_str())
            };
            Event::Returned {
                run,
                came,
                spent: spent(s as u64),
            }
        }
        Effect::Halt { halt: call, .. } => Event::Done {
            halt: call,
            result: format!("the result of {}", call.0),
        },
        Effect::Withdraw { halt: call } => Event::Done {
            halt: call,
            result: "withdrawn".to_string(),
        },
        Effect::Stop { run } => Event::Returned {
            run,
            came: Came::asks(vec![]),
            spent: spent(s as u64),
        },
        Effect::Release { .. } => Event::Released,
        Effect::Ping { .. } => unreachable!("no policy here keeps sessions warm"),
        Effect::Tell { .. } => unreachable!("no words are said"),
    };
    Some(Act::On(todo.work, event))
}

/// How a history ended: every work with its head and all that is kept of it, each entry with the time it was added
/// ([`as_kept_by_time`]), what each does next, and every round and call given and answered.
#[derive(Debug, PartialEq)]
struct Ending {
    works: Vec<(WorkHead, String, Decision)>,
    ever: BTreeSet<String>,
    undone: BTreeSet<String>,
    answered: BTreeSet<String>,
    standing: Standing,
}

/// How the works stood as the engine was started again on the renumbered flows: those on the version they ended on, and
/// those put on the later one, which the flows of the judge and the draft make with a move of their own. A work of the
/// flow that is the same in both versions, which every other stands under, is in neither.
#[derive(Debug, PartialEq)]
struct Standing {
    stayed: usize,
    put_on: usize,
}

/// Stops the engine and starts it again on the renumbered flows, at this time, and lets the works it paused go on.
fn move_the_works(h: &mut H, at: Time) -> Standing {
    h.clock = at.0;
    h.arm(Plan::Never);
    let given = h.install(renumbered_flows());
    h.given_again(&given);
    h.lift_the_starts_pause();
    if h.checking {
        h.check();
    }
    let of_the_two = |k: &driver::Kept<'_>| !matches!(k.head.flow.as_str(), support::HOME | "deliver");
    Standing {
        stayed: h.d().works().filter(|k| of_the_two(k) && !k.on.installed()).count(),
        put_on: (h.d().works())
            .filter(|k| of_the_two(k) && k.on.installed() && k.work.flows.len() > 1)
            .count(),
    }
}

/// What a play came to: how it ended, the stops, how many calls of the store each step made where nothing cut it, and
/// the steps whose store was cut.
struct Played {
    ending: Ending,
    stops: Stops,
    calls: Vec<usize>,
    cut: BTreeSet<usize>,
}

/// Plays the history, the store cut short as `cuts` says, and the harness checking after every call where `checking`.
fn play(cuts: Option<&Case>, checking: bool) -> Played {
    let mut h = H::with(numbered_flows());
    h.checking = checking;
    let mut seen = Stops::default();
    let (mut calls, mut steps_cut) = (Vec::new(), BTreeSet::new());
    let mut moved = None;
    let mut s = 0;
    loop {
        if s == MOVE_AT {
            moved = Some(move_the_works(&mut h, time(s)));
        }
        let Some(act) = act(&h, s) else {
            break;
        };
        let cut = cuts
            .filter(|case| case.steps.contains(&s))
            .map(|case| (case.cut, case.n));
        match perform_cut(&mut h, time(s), &act, &mut seen, cut) {
            Some(made) => calls.push(made),
            None => {
                steps_cut.insert(s);
            }
        }
        s += 1;
        assert!(s < 500, "the history does not end");
    }
    h.check();
    let works = (h.d().works())
        .map(|k| (k.head.clone(), as_kept_by_time(k.work), h.decision(k.head.number)))
        .collect();
    let ending = Ending {
        works,
        ever: h.ever.clone(),
        undone: h.undone.clone(),
        answered: h.answered.clone(),
        standing: moved.expect("the history ends after the step that moves its works"),
    };
    Played {
        ending,
        stops: seen,
        calls,
        cut: steps_cut,
    }
}

/// The history with no stop, the harness checking after every call, and how many calls of the store each of its steps
/// made.
fn straight() -> (Ending, Vec<usize>) {
    let Played { ending, calls, .. } = play(None, true);
    assert!(
        ending.standing.stayed > 0 && ending.standing.put_on > 0,
        "the move found no work ended or no work to put on the later version: {:?}",
        ending.standing
    );
    let ends: Vec<Decision> = (ending.works.iter())
        .filter(|(head, _, _)| !matches!(head.flow.as_str(), support::HOME | "deliver"))
        .map(|(_, _, d)| d.clone())
        .collect();
    let merged = Decision::Ended(End::Merged);
    let cancelled = Decision::Ended(End::Cancelled);
    assert_eq!(
        ends,
        [
            merged.clone(),
            merged.clone(),
            merged.clone(),
            merged.clone(),
            cancelled.clone(),
            merged,
            cancelled
        ],
        "the history did not end as it was written to"
    );
    for kind in ["Stop", "Withdraw", "SentBack", "Results", "Halt"] {
        let mut given = ending.ever.iter().chain(&ending.undone);
        assert!(given.any(|k| k.contains(kind)), "nothing of the kind {kind} was given");
    }
    (ending, calls)
}

/// One play of the history in which the store is cut short, in this way, at its `n`th call of each of these steps.
struct Case {
    cut: Cut,
    n: usize,
    steps: BTreeSet<usize>,
}

/// The most steps one case cuts. A play replays the whole history and then restarts the driver and checks all that the
/// store holds after each step it cuts, so the steps that make `n` calls are cut by several cases where there are
/// more, each taking every few-th of them, and a play of the history still cuts steps after the cuts of earlier steps.
const STEPS_A_CASE: usize = 17;

/// What a case costs, in steps cut: replaying the history with no cut costs about as much as this many.
const REPLAY: usize = 4;

/// Every case that cuts each call of each step in each way, given how many calls of the store each step makes: for
/// every `n` up to the most calls a step makes, the steps that make at least `n` of them, and both ways.
fn cases(calls: &[usize]) -> Vec<Case> {
    let most = calls.iter().copied().max().unwrap_or_default();
    assert!(most > 1, "no step makes more than one call of the store: {calls:?}");
    let mut cases = Vec::new();
    for n in 1..=most {
        let making: Vec<usize> = (calls.iter().enumerate())
            .filter(|(_, made)| **made >= n)
            .map(|(s, _)| s)
            .collect();
        let parts = making.len().div_ceil(STEPS_A_CASE);
        for part in 0..parts {
            let steps: BTreeSet<usize> = making.iter().skip(part).step_by(parts).copied().collect();
            for cut in [Cut::Fails, Cut::Dies] {
                cases.push(Case {
                    cut,
                    n,
                    steps: steps.clone(),
                });
            }
        }
    }
    cases
}

/// The cases that the `i`th of `shares` tests runs: the cases dealt out, the dearest first, each to the share that has
/// the least so far, so that the same call of the same history gives every test the same shares.
fn share(cases: Vec<Case>, shares: usize, i: usize) -> Vec<Case> {
    let mut by_cost: Vec<usize> = (0..cases.len()).collect();
    by_cost.sort_by_key(|c| std::cmp::Reverse(cases[*c].steps.len()));
    let mut load = vec![0; shares];
    let mut mine = BTreeSet::new();
    for c in by_cost {
        let to = (0..shares).min_by_key(|k| load[*k]).expect("there is a share");
        load[to] += cases[c].steps.len() + REPLAY;
        if to == i {
            mine.insert(c);
        }
    }
    (cases.into_iter().enumerate())
        .filter(|(c, _)| mine.contains(c))
        .map(|(_, case)| case)
        .collect()
}

/// Plays the cases of the `i`th of `shares` tests, each ending as the history with no stop does, and cutting exactly the
/// steps it is to.
fn cut_share(shares: usize, i: usize) {
    let Played {
        ending: expected,
        calls,
        ..
    } = play(None, false);
    for case in share(cases(&calls), shares, i) {
        let played = play(Some(&case), false);
        assert_eq!(
            played.cut, case.steps,
            "cut as {:?} at the call {} of each of its steps, other steps were cut",
            case.cut, case.n
        );
        let stopped = match case.cut {
            Cut::Fails => played.stops.kept + played.stops.not_kept,
            Cut::Dies => played.stops.deaths,
        };
        assert_eq!(
            stopped,
            case.steps.len(),
            "cut as {:?} at the call {} of its steps, the store stopped the driver other than once at each",
            case.cut,
            case.n
        );
        assert_eq!(
            played.ending, expected,
            "the history cut as {:?} at the call {} of its steps {:?} ended otherwise",
            case.cut, case.n, case.steps
        );
    }
}

/// How many tests share the cases ([`cases`]), each a function of the module below that gives [`cut_share`] its own
/// number; `every_share_of_the_cases_of_a_stopped_history_has_a_test` holds that none is missing.
const SHARES: usize = 10;

/// A history stopped at any call of the store ends as it does with no stop: each case of it, in a share of its own.
mod a_history_stopped_at_any_call_of_the_store_ends_as_it_does_with_no_stop {
    use super::*;

    #[test]
    fn share_00() {
        cut_share(SHARES, 0);
    }

    #[test]
    fn share_01() {
        cut_share(SHARES, 1);
    }

    #[test]
    fn share_02() {
        cut_share(SHARES, 2);
    }

    #[test]
    fn share_03() {
        cut_share(SHARES, 3);
    }

    #[test]
    fn share_04() {
        cut_share(SHARES, 4);
    }

    #[test]
    fn share_05() {
        cut_share(SHARES, 5);
    }

    #[test]
    fn share_06() {
        cut_share(SHARES, 6);
    }

    #[test]
    fn share_07() {
        cut_share(SHARES, 7);
    }

    #[test]
    fn share_08() {
        cut_share(SHARES, 8);
    }

    #[test]
    fn share_09() {
        cut_share(SHARES, 9);
    }
}

#[test]
fn every_share_of_the_cases_of_a_stopped_history_has_a_test() {
    let source = include_str!("stops.rs");
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    for i in 0..SHARES {
        let call = format!("cut_share(SHARES, {i});");
        assert_eq!(
            lines.iter().filter(|line| **line == call).count(),
            1,
            "the share {i} is not given to one test"
        );
    }
    let given = lines
        .iter()
        .filter(|line| line.starts_with("cut_share(SHARES, "))
        .count();
    assert_eq!(given, SHARES, "a test plays a share that is not of the {SHARES}");
}

#[test]
fn the_history_with_no_stop_ends_the_same_checked_after_every_call_or_not() {
    let (checked, calls) = straight();
    let Played {
        ending, calls: made, ..
    } = play(None, false);
    assert_eq!(ending, checked, "the history ended otherwise with no checks");
    assert_eq!(made, calls, "the steps made other calls with no checks");
}

#[test]
fn a_store_failing_at_the_second_call_of_steps_is_both_kept_and_not_kept_by_the_driver() {
    let Played { calls, .. } = play(None, false);
    let case = (cases(&calls).into_iter())
        .find(|case| matches!(case.cut, Cut::Fails) && case.n == 2)
        .expect("a step makes two calls");
    let Played { stops, .. } = play(Some(&case), false);
    assert!(
        stops.kept > 0 && stops.not_kept > 0,
        "a kind of stop never occurred: {stops:?}"
    );
}
