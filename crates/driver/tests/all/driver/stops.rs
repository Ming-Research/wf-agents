//! A stop changes nothing but that the driver, opened again on works going on, pauses everything until the owner lifts
//! it (property a-stop-changes-nothing; principle state-from-records): one history of seven items, some depending on
//! others, is played to its end with no stop; then again, for each `n` up to the most calls a step of it makes of the
//! store, once with the store failing at the `n`th call of every step that makes that many, and once with the process
//! stopping right after it. So every call of every step is cut once in each way, and a play cuts many steps, each after
//! the cuts of the steps before it. Each time the driver is opened anew on the same file, giving nothing that was not
//! pending and beginning nothing; the owner lifts at once the pause it made, what it said was not kept is told again,
//! what it gives is answered, and the history goes on. Each ends with the same works, each entry added at the same
//! time, the same decisions, and the same rounds and calls given and answered, each once, as the history with no stop;
//! and the driver says it kept what it was told exactly when the store holds it.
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

/// The work of the nth item of the history, each added under a home of its own, added before it.
fn w(n: u64) -> WorkNumber {
    WorkNumber(2 * n)
}

/// What is done at step `s`, or none once the history has ended.
fn act(h: &H, s: usize) -> Option<Act> {
    let item = |n: u64| ItemNumber(2 * n);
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
            let call = (r.called.iter())
                .find(|c| !r.done.iter().any(|d| d.call == c.call))
                .expect("the call waits")
                .call;
            Act::On(
                w(6),
                Event::Done {
                    call,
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
        Effect::Call { call, .. } => Event::Done {
            call,
            result: format!("the result of {}", call.0),
        },
        Effect::Withdraw { call } => Event::Done {
            call,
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
    let of_the_two = |k: &driver::Kept<'_>| k.head.flow != "deliver";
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

/// Plays the history, the store cut short as `cut` says at its `n`th call of each step, counted from the step's first.
fn play(cut: Option<(Cut, usize)>) -> Played {
    let mut h = H::with(numbered_flows());
    h.checking = cut.is_none();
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

/// The history with no stop, and how many calls of the store each of its steps made.
fn straight() -> (Ending, Vec<usize>) {
    let Played { ending, calls, .. } = play(None);
    assert!(
        ending.standing.stayed > 0 && ending.standing.put_on > 0,
        "the move found no work ended or no work to put on the later version: {:?}",
        ending.standing
    );
    let ends: Vec<Decision> = (ending.works.iter())
        .filter(|(head, _, _)| head.flow != "deliver")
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
    for kind in ["Stop", "Withdraw", "SentBack", "Results", "Call"] {
        let mut given = ending.ever.iter().chain(&ending.undone);
        assert!(given.any(|k| k.contains(kind)), "nothing of the kind {kind} was given");
    }
    (ending, calls)
}

/// Plays the history cut short in each of these ways at each call of each step, and checks that each play ends as the
/// history with no stop and cuts exactly the steps that make that many calls; gives the stops of all the plays.
fn cut_at_every_call(cuts: &[Cut]) -> Stops {
    let (expected, calls) = straight();
    let most = calls.iter().copied().max().unwrap_or_default();
    assert!(most > 1, "no step makes more than one call of the store: {calls:?}");
    let mut seen = Stops::default();
    for n in 1..=most {
        let making: BTreeSet<usize> = (calls.iter().enumerate())
            .filter(|(_, made)| **made >= n)
            .map(|(s, _)| s)
            .collect();
        for cut in cuts {
            let played = play(Some((*cut, n)));
            assert_eq!(
                played.cut, making,
                "cut as {cut:?} at the call {n} of each step, other steps were cut than make that many calls"
            );
            assert_eq!(
                played.ending, expected,
                "the history cut as {cut:?} at the call {n} of each step ended otherwise"
            );
            seen.kept += played.stops.kept;
            seen.not_kept += played.stops.not_kept;
            seen.deaths += played.stops.deaths;
        }
    }
    seen
}

#[test]
fn a_history_stopped_at_any_call_of_the_store_ends_as_it_does_with_no_stop() {
    let seen = cut_at_every_call(&[Cut::Fails, Cut::Dies]);
    assert!(
        seen.kept > 0 && seen.not_kept > 0 && seen.deaths > 0,
        "a kind of stop never occurred: {seen:?}"
    );
}
