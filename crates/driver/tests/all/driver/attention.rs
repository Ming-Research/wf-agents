//! What needs whoever plans the work (`driver::attention`): a work that ended, one that waits on the owner, one that is
//! stalled, and one that waits for items none of which is going on, each since the time it came to stand so; never a
//! work going on, nor one its item's hold or the running scope holds back but for the questions it asked; the same
//! lines, a restart between or not. The interface gives a line as new where it came to stand at or after the time it
//! last read them, as these tests read it.

use driver::attention::{Heed, Line, NotGoingOn, Stuck};
use driver::{Asked, Awaited, NewItem, OpenedProject};
use rusqlite::{Connection, params};
use store::ItemChange;

use super::*;

/// What the planner is given at a read, as the interface reads the driver's lines: with the time of a read before, each
/// line that came to stand at or after it; with none, each line that stands but the works that ended. With the time of
/// this read, after everything that happened so far and before anything to come, from which the next read gives.
#[derive(Debug)]
struct Answer {
    lines: Vec<Line>,
    mark: Time,
}

/// The heeds of the answer's lines, in their order.
fn heeds(answer: &Answer) -> Vec<Heed> {
    answer.lines.iter().map(|line| line.heed.clone()).collect()
}

/// The lines the driver gives, but those of the root and the homes that a test adds with no place: each stands over
/// an item that nobody lets on, which is not what the test reads.
fn standing(h: &H) -> Vec<Line> {
    let lines = h.d().attention().expect("the driver answers");
    (lines.into_iter())
        .filter(|line| !matches!(&line.heed, Heed::ItemsNotGoingOn { work, .. } if h.home_works.contains(work)))
        .collect()
}

/// What needs the planner since the read at the mark, of the lines the driver must give.
fn since(h: &H, mark: Option<&Time>) -> Answer {
    let lines = standing(h);
    let lines = (lines.into_iter())
        .filter(|line| match mark {
            None => !matches!(line.heed, Heed::Ended { .. }),
            Some(mark) => line.since >= *mark,
        })
        .collect();
    Answer {
        lines,
        mark: Time(h.clock + 1),
    }
}

/// The work's run reaches its limit of returns and calls the owner; gives the time it did.
fn calls_the_owner(h: &mut H, work: WorkNumber) -> Time {
    h.at_limit(work);
    Time(h.clock)
}

#[test]
fn a_call_for_the_owner_comes_once_since_it_was_made_and_a_restart_adds_only_its_batch_of_pauses() {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "plain"));
    h.let_on(w);
    let first = since(&h, None);
    assert_eq!(heeds(&first), vec![], "a work under way is something for the planner");
    let asked = calls_the_owner(&mut h, w);
    let answer = since(&h, Some(&first.mark));
    assert_eq!(
        answer.lines,
        vec![Line {
            heed: Heed::ForAPerson { work: w },
            since: asked,
        }]
    );
    let again = since(&h, Some(&answer.mark));
    assert_eq!(
        heeds(&again),
        vec![],
        "what was given is given again from the mark after it"
    );
    // Opened again, the driver closed the running scope: a work outside it is no line, and the same lines stand.
    h.reopen();
    assert_eq!(since(&h, Some(&first.mark)).lines, answer.lines);
    h.open_what_the_start_closed();
    assert_eq!(since(&h, Some(&first.mark)).lines, answer.lines);
    assert_eq!(heeds(&since(&h, Some(&answer.mark))), vec![]);
    assert_eq!(
        since(&h, None).lines,
        answer.lines,
        "with no mark, what stands now is given"
    );
}

#[test]
fn a_work_going_on_from_cell_to_cell_is_nothing_and_its_merge_is_a_line() {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "judged"));
    let mut mark = since(&h, None).mark;
    h.let_on(w);
    for _ in 0..20 {
        let answer = since(&h, Some(&mark));
        assert_eq!(heeds(&answer), vec![], "a work going on is something for the planner");
        mark = answer.mark;
        let (_, cell, ..) = h.round(w);
        let kept = h.d().work(w).expect("the work is there");
        let came = proper(kept.flow, &cell);
        h.returns(w, came);
        if h.decision(w) == Decision::Ended(End::Merged) {
            break;
        }
    }
    let merged = Time(h.clock);
    assert_eq!(
        since(&h, Some(&mark)).lines,
        vec![Line {
            heed: Heed::Ended {
                work: w,
                end: End::Merged
            },
            since: merged,
        }]
    );
    assert_eq!(
        heeds(&since(&h, None)),
        vec![],
        "with no mark, a work that ended is taken as read"
    );
}

// The engine's pause of a work holds it once its round ends, and it is a line for a person since then; a person's
// pause, which no one makes now and which records kept before may hold, stops nothing and is no line. Fails where a
// person's pause holds the work, or where the engine's is no line.
#[test]
fn the_engine_pausing_a_work_for_its_reason_is_a_line_and_a_persons_pause_stops_nothing_and_is_not() {
    let mut h = H::new();
    let (_, by_engine) = h.add(new_item("a", &[], "plain"));
    let (_, by_owner) = h.add(new_item("b", &[], "plain"));
    let mark = since(&h, None).mark;
    let mut rested = Vec::new();
    for (work, by, why) in [
        (by_engine, Pauser::Engine, Some("it spent more than it may".to_string())),
        (by_owner, Pauser::Person, None),
    ] {
        h.let_on(work);
        h.on(
            work,
            Event::Paused {
                by,
                why,
                waits_for: Vec::new(),
                batch: None,
            },
        );
        // Its round under way, the work goes on until the round ends.
        let heeds = heeds(&since(&h, Some(&mark)));
        assert!(!heeds.contains(&Heed::ForAPerson { work }), "{heeds:?}");
        h.hands_in(work, &[("text", None)]);
        if by == Pauser::Engine {
            assert!(matches!(h.decision(work), Decision::Paused { .. }));
            rested.push(Time(h.clock));
        } else {
            assert_eq!(h.round(work).1, "merge", "a person's pause holds nothing");
        }
    }
    assert_eq!(
        since(&h, Some(&mark)).lines,
        vec![Line {
            heed: Heed::ForAPerson { work: by_engine },
            since: rested[0],
        }]
    );
}

#[test]
fn a_work_that_stalls_is_a_line_until_what_runs_a_cell_moves_it_on() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    let mark = since(&h, None).mark;
    h.let_on(w);
    // The writer writes the text, and the check deals with it and says no: the merge waits for the check's yes, which
    // nothing writes. The check wrote its one output, a choice, so none of its blocks would end the stall, and its
    // return is taken. Handed in with nothing, the return would be sent back, a value of the choice ending the stall.
    h.hands_in(w, &[("text", None)]);
    h.hands_in(w, &[("checked", Some("no"))]);
    let stalled = Time(h.clock);
    let at_the_merge = Decision::Stalled {
        at: "merge".into(),
        on: vec![decide::Condition::Test("passed".into())],
        by: vec![decide::Stalling {
            cell: "check".into(),
            why: decide::Unrun::NothingNew,
        }],
    };
    assert_eq!(h.decision(w), at_the_merge);
    let kept = h.d().work(w).expect("the work is there");
    assert!(!decide::paused(&kept.work.records), "nothing pauses a stalled work");
    let answer = since(&h, Some(&mark));
    // Not the owner's to end: a line of its own, which comes with the faults.
    assert_eq!(
        answer.lines,
        vec![Line {
            heed: Heed::Stalled { work: w },
            since: stalled,
        }]
    );
    // The owner writes a request: the writer runs, and the work stands so no longer.
    h.on(w, wrote("request", Outsider::Person, None));
    assert!(matches!(h.decision(w), Decision::Busy { .. }), "{:?}", h.decision(w));
    assert_eq!(heeds(&since(&h, Some(&answer.mark))), vec![]);
}

#[test]
fn a_run_at_its_limit_is_a_line() {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "plain"));
    let mark = since(&h, None).mark;
    h.let_on(w);
    // What the cell may not write is sent back, until the run reaches its limit and waits for the owner.
    for _ in 0..5 {
        h.hands_in(w, &[("merged", None)]);
        if matches!(h.decision(w), Decision::Wait { .. }) {
            break;
        }
    }
    let Decision::Wait { on, .. } = h.decision(w) else {
        panic!("the run never reached its limit");
    };
    assert!(
        matches!(
            on[..],
            [Waited::Halt {
                on: Some(Who::Owner),
                ..
            }]
        ),
        "{on:?}"
    );
    assert_eq!(
        since(&h, Some(&mark)).lines,
        vec![Line {
            heed: Heed::ForAPerson { work: w },
            since: Time(h.clock),
        }]
    );
}

// An item depends on items added after it as well as before it: it stands under the items that wait for it as they are
// added. A work that waits for one added after its own is a line as one that waits for an item added before it is,
// which is read first. Fails where the work that waits for the later item is left out of the lines, for its item was
// read before the one it waits for.
#[test]
fn a_work_waiting_for_an_item_added_after_its_own_is_a_line_as_one_waiting_for_an_item_added_before_it_is() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, _) = h.add(new_item("b", &[], "short"));
    assert!(a < b);
    assert!(h.change(a, ItemChange::DependsOn(b)).0);
    hold(&mut h, b);
    h.let_on(wa);
    assert_eq!(h.decision(wa), waits_for_dependencies("draft"));
    assert_eq!(
        since(&h, None).lines.first().map(|line| line.heed.clone()),
        Some(Heed::ItemsNotGoingOn {
            work: wa,
            items: vec![NotGoingOn {
                item: b,
                why: Stuck::OnHold
            }],
        })
    );
}

/// The owner puts the item on hold, which the driver must take.
fn hold(h: &mut H, item: ItemNumber) {
    assert!(h.change(item, ItemChange::Hold(Some("Not yet.".to_string()))).0);
}

#[test]
fn a_work_waiting_for_an_item_on_hold_is_a_line_and_again_when_that_item_stops_again() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    hold(&mut h, a);
    // Added outside the running scope, the work waits for the item from the start: the walk reaches the precondition
    // before what holds it back.
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    let waits = Time(h.clock);
    h.let_on(wb);
    assert_eq!(h.decision(wb), waits_for_dependencies("write"));
    let first = since(&h, None);
    assert_eq!(
        first.lines,
        vec![Line {
            heed: Heed::ItemsNotGoingOn {
                work: wb,
                items: vec![NotGoingOn {
                    item: a,
                    why: Stuck::OnHold
                }],
            },
            since: waits,
        }]
    );
    assert!(h.change(a, ItemChange::Hold(None)).0);
    assert_eq!(h.round(wa).1, "draft");
    let going = since(&h, Some(&first.mark));
    assert_eq!(heeds(&going), vec![], "a work waiting for an item going on is no line");
    hold(&mut h, a);
    // Its round under way, the item goes on until the round ends, which is sent back.
    assert_eq!(heeds(&since(&h, Some(&going.mark))), vec![]);
    h.returns(wa, hands_in(&[("merged", None)]));
    let stopped = Time(h.clock);
    let again = since(&h, Some(&going.mark));
    assert_eq!(
        again.lines,
        vec![Line {
            heed: Heed::ItemsNotGoingOn {
                work: wb,
                items: vec![NotGoingOn {
                    item: a,
                    why: Stuck::OnHold
                }],
            },
            since: stopped,
        }]
    );
    assert_eq!(heeds(&since(&h, Some(&again.mark))), vec![]);
}

#[test]
fn a_started_work_waiting_where_it_stands_for_an_item_it_came_to_depend_on_is_a_line_as_one_not_begun_is() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    hold(&mut h, a);
    let (b, wb) = h.add(new_item("b", &[], "judged"));
    h.let_on(wb);
    assert_eq!(h.round(wb).1, "write");
    assert!(h.change(b, ItemChange::DependsOn(a)).0);
    // Its round ends as it would, the work waits at the cell it would run, and the item stays on hold.
    let kept = h.d().work(wb).expect("the work is there");
    let came = proper(kept.flow, "write");
    h.returns(wb, came);
    assert_eq!(h.decision(wb), waits_for_dependencies("judge"));
    assert_eq!(
        heeds(&since(&h, None)),
        vec![Heed::ItemsNotGoingOn {
            work: wb,
            items: vec![NotGoingOn {
                item: a,
                why: Stuck::OnHold
            }],
        }]
    );
    // The item goes on, and the work waiting for it is a line no more.
    assert!(h.change(a, ItemChange::Hold(None)).0);
    assert_eq!(heeds(&since(&h, None)), vec![]);
}

#[test]
fn a_work_waiting_for_an_item_that_waits_in_turn_for_one_on_hold_is_a_line_too() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    hold(&mut h, a);
    let (b, wb) = h.add(new_item("b", &[a], "short"));
    let (_, wc) = h.add(new_item("c", &[b], "judged"));
    h.let_on(wb);
    h.let_on(wc);
    let answer = since(&h, None);
    assert_eq!(
        heeds(&answer),
        vec![
            Heed::ItemsNotGoingOn {
                work: wb,
                items: vec![NotGoingOn {
                    item: a,
                    why: Stuck::OnHold
                }],
            },
            Heed::ItemsNotGoingOn {
                work: wc,
                items: vec![NotGoingOn {
                    item: b,
                    why: Stuck::ItemsNotGoingOn
                }],
            },
        ]
    );
}

// A work its item's hold holds back, by its own hold or by the holds of every item of its project that depends on it,
// that waits for the items it depends on stands as its hold means it to: it is no line, and a work that is not held and waits for it
// says that it is on hold. Here b is held, and a with it, as b alone depends on a; c, over b, is not. Fails where the
// held work waiting for a held item is given as one waiting for items none of which is going on, or where the work over
// it says it waits in turn for items rather than that it is on hold.
#[test]
fn a_work_on_hold_waiting_for_items_is_no_line_and_one_waiting_for_it_says_it_is_on_hold() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (b, wb) = h.add(new_item("b", &[a], "short"));
    let (_, wc) = h.add(new_item("c", &[b], "judged"));
    hold(&mut h, b);
    h.let_on(wb);
    h.let_on(wc);
    assert_eq!(
        h.decision(wb),
        waits_for_dependencies("draft"),
        "the walk reaches the items first"
    );
    assert_eq!(
        heeds(&since(&h, None)),
        vec![Heed::ItemsNotGoingOn {
            work: wc,
            items: vec![NotGoingOn {
                item: b,
                why: Stuck::OnHold
            }],
        }]
    );
}

#[test]
fn an_item_cancelled_lets_the_work_waiting_for_it_go_on_and_is_a_line_as_it_ends() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.let_on(wa);
    h.let_on(wb);
    let mark = since(&h, None).mark;
    let (run, ..) = h.round(wa);
    h.on(wa, Event::Cancelled { why: None });
    // The round under way is stopped, and ends.
    let spent = h.spent();
    h.on(
        wa,
        Event::Returned {
            run,
            came: hands_in(&[("plan", None)]),
            spent,
        },
    );
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
    // b waits for a cancelled item no more than for a merged one: it goes on, and is nothing for the planner.
    assert!(matches!(h.decision(wb), Decision::Busy { .. }), "{:?}", h.decision(wb));
    assert_eq!(
        heeds(&since(&h, Some(&mark))),
        vec![Heed::Ended {
            work: wa,
            end: End::Cancelled
        }]
    );
}

#[test]
fn a_work_left_waiting_for_items_not_going_on_by_the_merge_of_one_is_a_line_since_that_merge() {
    let mut h = H::new();
    // The calls that add the items and let them on are checked after each by other tests, as at the work waiting for
    // an item on hold; here what follows is.
    h.checking = false;
    let (a, wa) = h.add(new_item("a", &[], "short"));
    // On hold from before the mark, so that it stands still.
    let (b, _) = h.add(new_item("b", &[], "short"));
    hold(&mut h, b);
    let (_, ww) = h.add(new_item("w", &[a, b], "judged"));
    h.let_on(wa);
    h.let_on(ww);
    h.checking = true;
    let mark = since(&h, None).mark;
    h.through(wa);
    // The merge is the call before the last: the last let go of what the merged work held.
    let merged = Time(h.clock - 1000);
    assert_eq!(
        since(&h, Some(&mark)).lines,
        vec![
            Line {
                heed: Heed::ItemsNotGoingOn {
                    work: ww,
                    items: vec![NotGoingOn {
                        item: b,
                        why: Stuck::OnHold
                    }],
                },
                since: merged,
            },
            Line {
                heed: Heed::Ended {
                    work: wa,
                    end: End::Merged
                },
                since: merged,
            },
        ]
    );
}

#[test]
fn a_work_left_waiting_for_items_not_going_on_by_the_cancel_of_one_is_a_line_since_that_cancel() {
    let mut h = H::new();
    // The calls that add the items and let them on are checked after each by other tests, as at the work waiting for
    // an item on hold; here what follows is.
    h.checking = false;
    let (a, wa) = h.add(new_item("a", &[], "short"));
    // On hold from before the mark, so that it stands still.
    let (b, _) = h.add(new_item("b", &[], "short"));
    hold(&mut h, b);
    let (_, ww) = h.add(new_item("w", &[a, b], "judged"));
    h.let_on(wa);
    h.let_on(ww);
    h.checking = true;
    let mark = since(&h, None).mark;
    // a is cancelled with its round under way: its run is abandoned as it is cancelled, and the work has ended then,
    // though the round it stops ends after.
    let (run, ..) = h.round(wa);
    h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    let cancelled = Time(h.clock);
    let spent = h.spent();
    let came = hands_in(&[("plan", None)]);
    let todos = h.on(wa, Event::Returned { run, came, spent });
    h.released(todos);
    // Left waiting for b alone, which stands still, w is a line since a was cancelled, not since b stood still.
    let lines = since(&h, Some(&mark)).lines;
    assert_eq!(
        lines[0],
        Line {
            heed: Heed::ItemsNotGoingOn {
                work: ww,
                items: vec![NotGoingOn {
                    item: b,
                    why: Stuck::OnHold
                }],
            },
            since: cancelled,
        }
    );
    assert_eq!(
        lines[1].heed,
        Heed::Ended {
            work: wa,
            end: End::Cancelled
        }
    );
    assert_eq!(lines.len(), 2, "{lines:?}");
}

#[test]
fn what_rests_for_a_person_comes_first_the_longest_waiting_first() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    let (_, wb) = h.add(new_item("b", &[], "plain"));
    let (_, wc) = h.add(new_item("c", &[], "plain"));
    let (_, wd) = h.add(new_item("d", &[a], "short"));
    let mark = since(&h, None).mark;
    for w in [wa, wb, wc, wd] {
        h.let_on(w);
    }
    h.hands_in(wa, &[("text", None)]);
    h.hands_in(wa, &[("merged", None)]);
    calls_the_owner(&mut h, wc);
    calls_the_owner(&mut h, wb);
    assert_eq!(
        heeds(&since(&h, Some(&mark))),
        vec![
            Heed::ForAPerson { work: wc },
            Heed::ForAPerson { work: wb },
            Heed::Ended {
                work: wa,
                end: End::Merged
            },
        ]
    );
}

/// Makes the records of the work faulty behind the driver's back, an entry at the place of its first, and opens the
/// driver again on them, the owner letting on at once the works it pauses as it opens.
pub(super) fn at_fault(h: &mut H, work: WorkNumber) {
    let conn = Connection::open(&h.db.path).expect("the database opens");
    let changed = conn
        .execute(
            "INSERT INTO let_go (work, at, cell) VALUES (?1, 1, 'write')",
            params![work.0],
        )
        .expect("an entry is added behind the driver's back");
    assert_eq!(changed, 1);
    h.faulty.insert(work);
    h.restart();
    assert!(matches!(h.decision(work), Decision::Fault(_)), "{:?}", h.decision(work));
}

#[test]
fn a_work_whose_records_are_at_fault_is_a_line_first() {
    let mut h = H::new();
    let (_, wa) = h.add(new_item("a", &[], "plain"));
    let added = Time(h.clock);
    let (_, wb) = h.add(new_item("b", &[], "plain"));
    h.let_on(wb);
    calls_the_owner(&mut h, wb);
    at_fault(&mut h, wa);
    assert_eq!(
        heeds(&since(&h, None)),
        vec![Heed::Fault { work: wa }, Heed::ForAPerson { work: wb }]
    );
    assert_eq!(since(&h, None).lines[0].since, added);
}

#[test]
fn a_work_waiting_for_an_item_whose_records_are_at_fault_is_a_line() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.let_on(wb);
    at_fault(&mut h, wa);
    assert_eq!(
        heeds(&since(&h, None)),
        vec![
            Heed::Fault { work: wa },
            Heed::ItemsNotGoingOn {
                work: wb,
                items: vec![NotGoingOn {
                    item: a,
                    why: Stuck::Fault
                }],
            },
        ]
    );
}

#[test]
fn a_work_waiting_for_an_item_that_rests_for_a_person_is_a_line() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.let_on(wa);
    h.let_on(wb);
    calls_the_owner(&mut h, wa);
    assert_eq!(
        heeds(&since(&h, None)),
        vec![
            Heed::ForAPerson { work: wa },
            Heed::ItemsNotGoingOn {
                work: wb,
                items: vec![NotGoingOn {
                    item: a,
                    why: Stuck::ForAPerson
                }],
            },
        ]
    );
}

#[test]
fn a_work_waiting_for_a_precondition_the_owner_makes_hold_is_a_line() {
    let flow = r#"
        name = "gated"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/go.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/merged.toml", "shown = true\n"),
        (
            "blocks/start.toml",
            "from = \"start\"\nwrites = { text = \"The owner started the work.\" }\n",
        ),
        (
            "tests/may_merge.toml",
            "says = \"The owner let the work merge\"\nkind = \"all\"\nreads = [\"go\"]\nis = \"yes\"\n",
        ),
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["start", "request"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { test = "may_merge" }
        watches = ["text"]
        outputs = ["merged"]
    "#;
    let mut h = H::with(vec![compiled(flow, &parts, &[("write", write), ("merge", merge)])]);
    let (_, w) = h.add(new_item("a", &[], "gated"));
    h.let_on(w);
    let mark = since(&h, None).mark;
    h.hands_in(w, &[("text", None)]);
    let Decision::Wait { on, .. } = h.decision(w) else {
        panic!("the work does not wait: {:?}", h.decision(w));
    };
    assert!(
        matches!(&on[..], [Waited::Precondition { by, .. }] if by == &vec![decide::Maker::Owner]),
        "{on:?}"
    );
    assert_eq!(
        since(&h, Some(&mark)).lines,
        vec![Line {
            heed: Heed::ForAPerson { work: w },
            since: Time(h.clock),
        }]
    );
}

/// A flow whose check, a cell that reads main, writes `checked`, which the merge waits to be yes.
fn checked() -> flow::Compiled {
    checked_flow(false)
}

/// The same flow, its writer waiting for the items its item depends on to have merged where `after_items`.
fn checked_flow(after_items: bool) -> flow::Compiled {
    let flow = r#"
        name = "checked"
        order = ["write", "check", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#
    .to_string();
    let mut parts = vec![
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/checked.toml", "values = [\"yes\", \"no\"]\n"),
        ("blocks/main.toml", "from = \"main\"\n"),
        ("blocks/merged.toml", "shown = true\n"),
        (
            "blocks/start.toml",
            "from = \"start\"\nwrites = { text = \"The owner started the work.\" }\n",
        ),
        (
            "tests/passed.toml",
            "says = \"The check passed\"\nkind = \"all\"\nreads = [\"checked\"]\nis = \"yes\"\n",
        ),
    ];
    let mut write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["start", "request"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#
    .to_string();
    if after_items {
        parts.push(DEPENDENCIES_BLOCK);
        parts.push(RUNNING_BLOCK);
        parts.push(READY_TEST);
        write = write.replace(
            "task = \"Write the text the request asks for.\"\n",
            "task = \"Write the text the request asks for.\"\n        requires = { test = \"ready\" }\n",
        );
    }
    let check = r#"
        title = "Check"
        kind = "agent"
        line = "main"
        task = "Check the text against main."
        watches = ["text", "main"]
        outputs = ["checked"]

        [kinds]
        text = "last_and_latest"
        main = "latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { test = "passed" }
        watches = ["text", "checked"]
        outputs = ["merged"]
    "#;
    compiled(
        &flow,
        &parts,
        &[("write", write.as_str()), ("check", check), ("merge", merge)],
    )
}

// A work whose check says that what it wrote waits for main waits for main, no one's to answer, and is no line for
// whoever plans the work; the same check not saying so leaves the work stalled, which is. Well under a second alone, a
// store on disk; no other test holds what a wait for main is to the one who plans.
#[test]
fn a_work_waiting_for_main_to_move_is_no_line_and_one_stalled_is() {
    for waits in [true, false] {
        let mut h = H::with(vec![checked()]);
        let (_, w) = h.add(new_item("a", &[], "checked"));
        let mark = since(&h, None).mark;
        h.let_on(w);
        h.hands_in(w, &[("text", None)]);
        let held = hands_in(&[("checked", Some("no"))]);
        let came = Came {
            waits_for: waits.then(|| "main".into()),
            ..held
        };
        h.returns(w, came);
        let answer = since(&h, Some(&mark));
        if waits {
            assert!(
                matches!(&h.decision(w), Decision::Wait { on, .. } if matches!(on[..], [Waited::Outside { .. }])),
                "{:?}",
                h.decision(w)
            );
            assert_eq!(heeds(&answer), Vec::<Heed>::new(), "waiting on no one");
        } else {
            assert!(matches!(h.decision(w), Decision::Stalled { .. }), "{:?}", h.decision(w));
            assert_eq!(heeds(&answer), [Heed::Stalled { work: w }]);
        }
    }
}

/// What a run of the CI said of the test `carry`/`t`, which the check of a work asked for in its round.
fn read_test(h: &mut H, work: WorkNumber, asking: &str, source: work::Source, commit: &str, passed: bool) {
    let reading = work::timed::Reading {
        asking: asking.to_string(),
        source,
        commit: commit.to_string(),
        workflow: "ci.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: vec![work::timed::Test {
            test: work::timed::NamedTest::of("carry", "t"),
            passed,
            millis: Some(10),
            over_line: false,
            machine: None,
        }],
        measured_slice: None,
    };
    h.on(work, Event::Timed { reading });
}

/// The work, let on, writes its text, and its check begins.
fn comes_to_its_check(h: &mut H, work: WorkNumber) {
    h.let_on(work);
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.round(work).1, "check");
}

/// The check of the work, in its round asked as `asking`, finds the test failing on the commit `own`, and failing on the
/// head of main `head` where `fails_on_main`, passing there where not; the work waits for main as the check says. Gives
/// when the run on main was read.
fn checks(h: &mut H, work: WorkNumber, asking: &str, own: &str, head: &str, fails_on_main: bool) -> Time {
    read_test(h, work, asking, work::Source::Full, own, false);
    read_test(h, work, asking, work::Source::Fast, own, false);
    read_test(h, work, asking, work::Source::Fast, head, !fails_on_main);
    let read = Time(h.clock);
    let held = hands_in(&[("checked", Some("no"))]);
    h.returns(
        work,
        Came {
            waits_for: Some("main".into()),
            ..held
        },
    );
    read
}

/// The check of the work finds the test failing on the commit `own` and on the head of main `head`, so that the work
/// waits for main; gives when the failure on main was read.
fn finds_main_red(h: &mut H, work: WorkNumber, asking: &str, own: &str, head: &str) -> Time {
    checks(h, work, asking, own, head, true)
}

fn red_tests(head: &str) -> Vec<driver::red_main::RedTest> {
    vec![driver::red_main::RedTest {
        unit: "carry".to_string(),
        name: "t".to_string(),
        head: head.to_string(),
        over_limit: None,
    }]
}

// The check before a merge found a test failing on the head of main: the project's main is red, a line since it came to
// be so, at rank 0 ahead of every work, with the works that wait for it; main moving on makes it not known to be red,
// and where the check finds it red on the new head too, with no pass between, that is the red already given, since the
// same time; a pass on main ends it, and a failure after that is a new line. Under a second alone, a store on disk; no
// other test holds the line and what makes it new.
#[test]
fn a_red_main_is_a_line_once_for_each_time_it_came_to_be_and_a_pass_on_main_ends_it() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    h.outside("main", "Main is at m1.");
    comes_to_its_check(&mut h, w);
    let first = since(&h, None);
    assert_eq!(heeds(&first), vec![], "main is not red before a check reads it");
    let read = finds_main_red(&mut h, w, "run/1/round/1", "own1", "m1");
    let answer = since(&h, Some(&first.mark));
    assert_eq!(
        answer.lines,
        vec![Line {
            heed: Heed::MainRed {
                project: PROJECT.to_string(),
                tests: red_tests("m1"),
                checks: Vec::new(),
                workflows: Vec::new(),
                works: vec![w],
                nightly: Vec::new(),
                runs: Vec::new(),
            },
            since: read,
        }]
    );
    assert_eq!(heeds(&since(&h, Some(&answer.mark))), vec![], "it is new once");
    assert_eq!(
        since(&h, None).lines,
        answer.lines,
        "with no mark, what stands now is given"
    );
    // Main moves on: what it is, is not known until a check reads it, so it is not said to be red.
    h.outside("main", "Main is at m2.");
    let moved = since(&h, Some(&answer.mark));
    assert_eq!(heeds(&moved), vec![]);
    assert_eq!(since(&h, None).lines, vec![], "main is not known to be red");
    // The check reads the test failing on the new head as well: it is the red that was given, since the same time, and
    // is not new.
    assert_eq!(h.round(w).1, "check");
    finds_main_red(&mut h, w, "run/1/round/2", "own2", "m2");
    let again = since(&h, Some(&moved.mark));
    assert_eq!(heeds(&again), vec![], "no test passed between, so it is the same red");
    assert_eq!(since(&h, None).lines.first().map(|line| line.since), Some(read));
    // The test passes on the next head of main: the red is over.
    h.outside("main", "Main is at m3.");
    assert_eq!(h.round(w).1, "check");
    checks(&mut h, w, "run/1/round/3", "own3", "m3", false);
    let over = since(&h, Some(&again.mark));
    assert_eq!(heeds(&over), vec![]);
    assert_eq!(since(&h, None).lines, vec![], "nothing is red now");
    // It fails on the head after that: main is red again, which is told again, since the time it began.
    h.outside("main", "Main is at m4.");
    assert_eq!(h.round(w).1, "check");
    let began = finds_main_red(&mut h, w, "run/1/round/4", "own4", "m4");
    assert_eq!(
        since(&h, Some(&over.mark)).lines,
        vec![Line {
            heed: Heed::MainRed {
                project: PROJECT.to_string(),
                tests: red_tests("m4"),
                checks: Vec::new(),
                workflows: Vec::new(),
                works: vec![w],
                nightly: Vec::new(),
                runs: Vec::new(),
            },
            since: began,
        }]
    );
}

// A test the check read on the head of main as passed and over the project's limit for one test is red there only for
// its time: the red says what the test took there and the limit the project's declaration writes, as the driver last
// read it, so that it is not said to fail. Fails where such a test is said as one that failed, or without the limit the
// declaration writes. Well under a second alone, a store on disk.
#[test]
fn a_test_red_on_main_only_for_its_time_is_said_with_what_it_took_and_the_declared_limit() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    let text = format!(
        "{}\n[ci]\ntest_too_long = \"200ms\"\n\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n\
         [ci.full]\nworkflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n",
        include_str!("../../../../flow/tests/declaration/wf-agents.toml")
    );
    let read = store::DeclarationReading {
        project: PROJECT.to_string(),
        commit: "aaaaaaa".to_string(),
        text: Some(text),
        unusable: None,
        start: true,
    };
    let now = h.now();
    h.dm()
        .keep_declaration(now, super::test_times::ENGINE, &read)
        .expect("the reading is kept");
    h.outside("main", "Main is at m1.");
    comes_to_its_check(&mut h, w);
    read_test(&mut h, w, "run/1/round/1", work::Source::Full, "own1", true);
    let mut slow = work::timed::Reading {
        asking: "run/1/round/1".to_string(),
        source: work::Source::Fast,
        commit: "m1".to_string(),
        workflow: "fast.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: Vec::new(),
        measured_slice: None,
    };
    slow.tests.push(work::timed::Test {
        test: work::timed::NamedTest::of("carry", "t"),
        passed: true,
        millis: Some(535),
        over_line: true,
        machine: None,
    });
    h.on(w, Event::Timed { reading: slow });
    let red = h.d().red_main();
    assert_eq!(red.len(), 1, "{red:?}");
    assert_eq!(
        red[0].tests,
        [driver::red_main::RedTest {
            unit: "carry".to_string(),
            name: "t".to_string(),
            head: "m1".to_string(),
            over_limit: Some(driver::red_main::OverLimit {
                millis: 535,
                limit: Some(200)
            }),
        }]
    );
}

// A work that depends on one that waits for main is no line: the work it waits for is going on, whoever is to mend
// main, and a red main changes no work's standing. Well under a second alone; no other test holds a work that depends
// on one waiting for main.
#[test]
fn a_work_that_depends_on_one_waiting_for_main_is_no_line() {
    let mut h = H::with(vec![checked_flow(true)]);
    // The calls that add the items and take main red are checked after each by the test of a red main that is a line
    // once for each time it came to be; here the letting on of the work that depends on one waiting for main is.
    h.checking = false;
    let (a, wa) = h.add(new_item("a", &[], "checked"));
    let (_, wb) = h.add(new_item("b", &[a], "checked"));
    h.outside("main", "Main is at m1.");
    comes_to_its_check(&mut h, wa);
    finds_main_red(&mut h, wa, "run/1/round/1", "own1", "m1");
    h.checking = true;
    h.let_on(wb);
    assert!(
        matches!(h.decision(wb), Decision::Wait { .. }),
        "the work waits for the item: {:?}",
        h.decision(wb)
    );
    assert_eq!(
        heeds(&since(&h, None)),
        vec![Heed::MainRed {
            project: PROJECT.to_string(),
            tests: red_tests("m1"),
            checks: Vec::new(),
            workflows: Vec::new(),
            works: vec![wa],
            nightly: Vec::new(),
            runs: Vec::new(),
        }],
        "no line says the work {wb:?} waits for items not going on, and it does not wait for main"
    );
}

// A project's main is its own: each project whose main is red is a line of its own, naming the tests that failed on its
// head and the works of that project alone that wait for it.
#[test]
fn a_red_main_is_the_projects_own() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    let (_, other) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("b", &[], "checked")
    });
    h.outside("main", "Main is at m1.");
    h.outside_of("two", "main", "Main of two is at n1.");
    comes_to_its_check(&mut h, w);
    finds_main_red(&mut h, w, "run/1/round/1", "own1", "m1");
    assert_eq!(
        heeds(&since(&h, None)),
        vec![Heed::MainRed {
            project: PROJECT.to_string(),
            tests: red_tests("m1"),
            checks: Vec::new(),
            workflows: Vec::new(),
            works: vec![w],
            nightly: Vec::new(),
            runs: Vec::new(),
        }],
        "the other project's work has read nothing"
    );
    comes_to_its_check(&mut h, other);
    finds_main_red(&mut h, other, "run/2/round/1", "own2", "n1");
    assert_eq!(
        heeds(&since(&h, None)),
        vec![
            Heed::MainRed {
                project: PROJECT.to_string(),
                tests: red_tests("m1"),
                checks: Vec::new(),
                workflows: Vec::new(),
                works: vec![w],
                nightly: Vec::new(),
                runs: Vec::new(),
            },
            Heed::MainRed {
                project: "two".to_string(),
                tests: red_tests("n1"),
                checks: Vec::new(),
                workflows: Vec::new(),
                works: vec![other],
                nightly: Vec::new(),
                runs: Vec::new(),
            },
        ]
    );
}

#[test]
fn the_wait_every_work_shares_is_one_line_about_no_work_and_the_works_it_holds_go_on() {
    let mut h = H::new();
    let (_, a) = h.add(new_item("a", &[], "plain"));
    let (_, b) = h.add(new_item("b", &[], "plain"));
    h.let_on(a);
    h.let_on(b);
    let mark = since(&h, None).mark;
    let (run, ..) = h.round(a);
    let spent = h.spent();
    h.on(
        a,
        Event::Failed {
            run,
            why: "the account's usage limit was reached".to_string(),
            failure: decide::run::Failure::UsageLimit,
            resets: None,
            hindrance: None,
            spent,
            stopped_after_ms: None,
        },
    );
    let outage = h.d().outage().expect("the wait stands");
    let answer = since(&h, Some(&mark));
    assert_eq!(
        answer.lines,
        vec![Line {
            heed: Heed::Agents { outage },
            since: Time(h.clock),
        }]
    );
    assert_eq!(heeds(&since(&h, Some(&answer.mark))), vec![], "the wait is new once");
}

#[test]
fn a_work_that_ended_and_could_not_let_go_of_what_it_held_rests_for_a_person() {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "plain"));
    h.let_on(w);
    h.hands_in(w, &[("text", None)]);
    let mark = since(&h, None).mark;
    h.hands_in(w, &[("merged", None)]);
    assert_eq!(h.decision(w), Decision::Ended(End::Merged));
    h.on(
        w,
        Event::NotReleased {
            why: "the worktree is locked".to_string(),
        },
    );
    assert_eq!(
        since(&h, Some(&mark)).lines,
        vec![Line {
            heed: Heed::ForAPerson { work: w },
            since: Time(h.clock),
        }]
    );
    // It is read on every look, though nothing more happens to it: a person is asked about it.
    let driver = h.driver.as_ref().unwrap();
    let (_, seen) = driver.works_to_look_at(0);
    let (read, _) = driver.works_to_look_at(seen);
    assert!(read.contains(&w), "{read:?}");
}

#[test]
fn a_work_the_engine_paused_while_it_waits_for_a_tool_rests_for_a_person_from_the_pause() {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "plain"));
    h.let_on(w);
    h.returns(w, Came::asks(vec![tool("ci")]));
    let mark = since(&h, None).mark;
    h.on(
        w,
        Event::Paused {
            by: Pauser::Engine,
            why: Some("it spent more than it may".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    );
    assert!(matches!(h.decision(w), Decision::Wait { .. }), "{:?}", h.decision(w));
    assert_eq!(
        since(&h, Some(&mark)).lines,
        vec![Line {
            heed: Heed::ForAPerson { work: w },
            since: Time(h.clock),
        }]
    );
}

/// What a run of the CI said of each of these tests, `carry`/the name, for the check of a work in its round.
fn read_tests(h: &mut H, work: WorkNumber, asking: &str, source: work::Source, commit: &str, tests: &[(&str, bool)]) {
    let reading = work::timed::Reading {
        asking: asking.to_string(),
        source,
        commit: commit.to_string(),
        workflow: "ci.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: (tests.iter())
            .map(|(name, passed)| work::timed::Test {
                test: work::timed::NamedTest::of("carry", name),
                passed: *passed,
                millis: Some(10),
                over_line: false,
                machine: None,
            })
            .collect(),
        measured_slice: None,
    };
    h.on(work, Event::Timed { reading });
}

/// The check of the work, in its round `asking`, reads `own_tests` on its commit `own` and `main_tests` on the head of
/// main `head`, and the work waits for main; gives when the run on main was read.
fn checks_tests(
    h: &mut H,
    work: WorkNumber,
    asking: &str,
    own: &str,
    head: &str,
    own_tests: &[(&str, bool)],
    main_tests: &[(&str, bool)],
) -> Time {
    read_tests(h, work, asking, work::Source::Full, own, own_tests);
    read_tests(h, work, asking, work::Source::Fast, own, own_tests);
    read_tests(h, work, asking, work::Source::Fast, head, main_tests);
    let read = Time(h.clock);
    let held = hands_in(&[("checked", Some("no"))]);
    h.returns(
        work,
        Came {
            waits_for: Some("main".into()),
            ..held
        },
    );
    read
}

// What `run_tests` is told of a project's main comes from the driver as the tests red on the head of main of the project
// of the work that asks, whichever work found it and whether that work has checked or not: a work of another project is
// told nothing, and once main moved on, or a pass on main came, no test is said red. Reference: the documentation of
// `Driver::red_tests` and acceptance 12 (the sentence is said only of what is red on the main of the work's project).
// Under a second alone, a store on disk; no test of the driver holds the call `run_tests` makes of it.
#[test]
fn the_tests_run_tests_is_told_are_the_red_of_the_main_of_the_project_of_the_work_that_asks() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    let (_, same) = h.add(new_item("a2", &[], "checked"));
    let (_, other) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("b", &[], "checked")
    });
    h.outside("main", "Main is at m1.");
    h.outside_of("two", "main", "Main of two is at n1.");
    assert_eq!(h.d().red_tests(w), vec![], "nothing is red before a check reads it");
    comes_to_its_check(&mut h, w);
    finds_main_red(&mut h, w, "run/1/round/1", "own1", "m1");
    assert_eq!(h.d().red_tests(w), red_tests("m1"), "the work that found it");
    assert_eq!(
        h.d().red_tests(same),
        red_tests("m1"),
        "another work of the project that has not checked"
    );
    assert_eq!(h.d().red_tests(other), vec![], "a work of another project");
    // Main moves on: no run on the new head says whether the test is red, so none is said to be.
    h.outside("main", "Main is at m2.");
    assert_eq!(h.d().red_tests(same), vec![]);
    // A run on the new head where it passes: still none.
    assert_eq!(h.round(w).1, "check");
    checks(&mut h, w, "run/1/round/2", "own2", "m2", false);
    assert_eq!(h.d().red_tests(same), vec![]);
}

/// What a run of the CI said of the job `lint`, a check the project's fast workflow runs by name, which the check of a
/// work asked for in its round, and of no test.
fn read_lint(h: &mut H, work: WorkNumber, asking: &str, source: work::Source, commit: &str, passed: bool) {
    let reading = work::timed::Reading {
        asking: asking.to_string(),
        source,
        commit: commit.to_string(),
        workflow: "ci.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: vec![work::timed::Job {
            name: "lint".to_string(),
            millis: Some(10),
            queued_millis: None,
            passed: Some(passed),
            named_check: true,
            machine: None,
            runner: None,
            created_at: None,
            failed_step: None,
            cut_off: false,
            stopped_step: None,
        }],
        tests: Vec::new(),
        measured_slice: None,
    };
    h.on(work, Event::Timed { reading });
}

// A check the project's fast workflow runs by name that failed on the commit of a check and on the head of main is a red
// of main as a test is: the line says it, with the work that waits for it, `run_tests` is told it, and what the readings
// say of that head is known to the checks of the works. A merge of a work whose full run passed the check on the commit
// the check judged gives main's new head that pass, and the pass of the full workflow it ran in: the new head is known
// to pass both, which is what the merge decides. No line and nothing told hold without the merge too, as no reading of
// the new head says the check fails. Under a second alone, a store on disk; no other test holds the driver to a check
// red on main.
#[test]
fn a_named_check_red_on_the_head_of_main_is_a_red_of_main_which_a_merge_of_a_passing_commit_ends() {
    use driver::red_main::{Known, RedCheck};
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    let (_, fixer) = h.add(new_item("b", &[], "checked"));
    h.outside("main", "Main is at m1.");
    comes_to_its_check(&mut h, w);
    read_lint(&mut h, w, "run/1/round/1", work::Source::Full, "own1", false);
    read_lint(&mut h, w, "run/1/round/1", work::Source::Fast, "own1", false);
    read_lint(&mut h, w, "run/1/round/1", work::Source::Fast, "m1", false);
    let held = hands_in(&[("checked", Some("no"))]);
    h.returns(
        w,
        Came {
            waits_for: Some("main".into()),
            ..held
        },
    );
    let lint = |head: &str| RedCheck {
        name: "lint".to_string(),
        head: head.to_string(),
    };
    assert_eq!(h.d().red_checks(w), [lint("m1")]);
    assert_eq!(h.d().red_tests(w), vec![]);
    let red_line = |h: &H| -> Vec<(Vec<RedCheck>, Vec<driver::red_main::RedTest>, Vec<WorkNumber>)> {
        (since(h, None).lines.into_iter())
            .filter_map(|line| match line.heed {
                Heed::MainRed {
                    checks, tests, works, ..
                } => Some((checks, tests, works)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(red_line(&h), [(vec![lint("m1")], vec![], vec![w])]);
    let on_m1 = Known {
        head: "m1".to_string(),
        tests: Default::default(),
        checks: [("lint".to_string(), false)].into(),
        workflows: Default::default(),
        over_limit: Default::default(),
    };
    assert_eq!(h.d().known_on_main(w), [on_m1]);
    // Another work of the project passed the lint on the commit its check judged, and merged it as main's new head.
    comes_to_its_check(&mut h, fixer);
    read_lint(&mut h, fixer, "run/2/round/1", work::Source::Full, "fix1", true);
    h.on(
        fixer,
        Event::Merged {
            checked: "fix1".to_string(),
            commit: "m2".to_string(),
        },
    );
    h.outside("main", "Main is at m2.");
    assert_eq!(h.d().red_checks(w), vec![]);
    assert_eq!(
        red_line(&h),
        vec![],
        "no line for a head no reading of which says the check fails, merge or none"
    );
    let on_m2 = Known {
        head: "m2".to_string(),
        tests: Default::default(),
        checks: [("lint".to_string(), true)].into(),
        workflows: [("ci.yml".to_string(), true)].into(),
        over_limit: Default::default(),
    };
    assert_eq!(h.d().known_on_main(w), [on_m2]);
}

/// The policy where every agent's round runs on one model, as the lines of a round are worked out only for a cell that
/// has one.
fn a_model() -> driver::Policy {
    driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some("opus".to_string())),
        changed: None,
        warm: Default::default(),
    }
}

// What the records know of the head of main goes to the rounds of the engine's cells, whose merge reads it, and to no
// agent's: the lines of a round of the merge hold what `known_on_main` says of the work, and those of the writer's and
// the check's hold none. Fails where the lines of an engine cell hold none, or those of an agent's hold it. Well under a
// second alone, a store on disk; no other test holds the lines a round is given to the cell kind.
#[test]
fn the_lines_of_an_engine_cells_round_hold_what_the_records_know_of_the_head_of_main_and_an_agents_hold_none() {
    use driver::red_main::Known;
    let mut h = H::with_policy(vec![checked()], SLOTS, Some(a_model));
    let (_, w) = h.add(new_item("a", &[], "checked"));
    h.outside("main", "Main is at m1.");
    comes_to_its_check(&mut h, w);
    read_lint(&mut h, w, "run/1/round/1", work::Source::Full, "own1", true);
    read_lint(&mut h, w, "run/1/round/1", work::Source::Fast, "own1", true);
    read_lint(&mut h, w, "run/1/round/1", work::Source::Fast, "m1", false);
    let known = [Known {
        head: "m1".to_string(),
        tests: Default::default(),
        checks: [("lint".to_string(), false)].into(),
        workflows: Default::default(),
        over_limit: Default::default(),
    }];
    assert_eq!(h.d().known_on_main(w), known, "what the records know, the premise");
    let flow = checked();
    let on_main = |h: &H, id: &str| {
        let cell = flow
            .cells
            .iter()
            .find(|c| c.id.as_str() == id)
            .expect("the flow has the cell");
        h.d().lines(w, cell).on_main
    };
    assert_eq!(on_main(&h, "merge"), known);
    assert_eq!(on_main(&h, "check"), vec![]);
    assert_eq!(on_main(&h, "write"), vec![]);
}

// The red of a project's main stands when the work that waits for it is paused by the owner and then cancelled, while
// another work of the project has not ended: what is red on main does not depend on any work waiting for it. Reference:
// acceptance 4 (the engineer's driver test of it has no real pause or cancel). Under a second alone, a store on disk.
#[test]
fn a_red_main_stands_when_the_work_waiting_for_it_is_paused_and_then_cancelled() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    let (_, other) = h.add(new_item("b", &[], "checked"));
    h.outside("main", "Main is at m1.");
    comes_to_its_check(&mut h, w);
    finds_main_red(&mut h, w, "run/1/round/1", "own1", "m1");
    let is_red = |h: &H| -> bool {
        (since(h, None).lines.iter()).any(|line| {
            matches!(&line.heed, Heed::MainRed { project, tests, .. } if project == PROJECT && *tests == red_tests("m1"))
        })
    };
    assert!(is_red(&h));
    h.on(
        w,
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
        },
    );
    assert!(is_red(&h), "the work that waits for main is paused");
    h.on(w, Event::Cancelled { why: None });
    assert!(
        is_red(&h),
        "the work that found it is cancelled, and another of the project has not ended"
    );
    assert_eq!(h.d().red_tests(other), red_tests("m1"));
}

// While one test of a project's main stays red and another that was red passes, the project's main has been red the whole
// time: it is not a red that came to be anew, and is not given again. Reference: acceptance 3 (the same red is given
// once, and again only after a pass and a new failure) and the documentation of `Heed::MainRed` (once for each time it
// came to be so). Under a second alone, a store on disk.
#[test]
fn a_red_main_is_not_given_again_when_one_of_its_failing_tests_passes_and_another_goes_on_failing() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    h.outside("main", "Main is at m1.");
    comes_to_its_check(&mut h, w);
    let first = since(&h, None);
    // `a` fails on main's head m1: main is red since then.
    checks_tests(
        &mut h,
        w,
        "run/1/round/1",
        "own1",
        "m1",
        &[("a", false)],
        &[("a", false)],
    );
    let given = since(&h, Some(&first.mark));
    assert_eq!(given.lines.len(), 1);
    // `b` fails on the next head as well as `a`: the same red, which is no new line.
    h.outside("main", "Main is at m2.");
    checks_tests(
        &mut h,
        w,
        "run/1/round/2",
        "own2",
        "m2",
        &[("a", false), ("b", false)],
        &[("a", false), ("b", false)],
    );
    let second = since(&h, Some(&given.mark));
    assert_eq!(heeds(&second), vec![], "a second test failing is no new red");
    // `a` passes on the next head, `b` still fails: main has not been green, and the red is not told again.
    h.outside("main", "Main is at m3.");
    checks_tests(
        &mut h,
        w,
        "run/1/round/3",
        "own3",
        "m3",
        &[("a", false), ("b", false)],
        &[("a", true), ("b", false)],
    );
    let third = since(&h, Some(&second.mark));
    assert_eq!(
        heeds(&third),
        vec![],
        "main was red all along; one of its tests passing begins no new red"
    );
}

// While no work of a project has not ended, nothing says whether its main is red: a work that comes to the same head
// finds the same red, since the same time, which is not new. Reference:
// acceptance 3 (the same red is given once) and acceptance 5 (no current fact where no work has not ended). Under a
// second alone, a store on disk.
#[test]
fn a_red_main_is_not_given_again_when_its_works_end_and_another_comes_to_the_same_head() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    h.outside("main", "Main is at m1.");
    comes_to_its_check(&mut h, w);
    let first = since(&h, None);
    finds_main_red(&mut h, w, "run/1/round/1", "own1", "m1");
    let given = since(&h, Some(&first.mark));
    assert_eq!(given.lines.len(), 1);
    h.on(w, Event::Cancelled { why: None });
    let alone = since(&h, Some(&given.mark));
    let reds = |answer: &Answer| {
        (heeds(answer).into_iter())
            .filter(|heed| matches!(heed, Heed::MainRed { .. }))
            .count()
    };
    assert_eq!(reds(&alone), 0, "no work says what main is: there is no red to give");
    h.add(new_item("b", &[], "checked"));
    h.outside("main", "Main is at m1.");
    assert_eq!(
        reds(&since(&h, Some(&alone.mark))),
        0,
        "the same red, found again, is not new"
    );
}

/// A reading of the nightly workflow `nightly.yml` of the project, read at this time, of a run of this number that ended
/// at the time given.
fn nightly_read(state: store::NightlyState, read_at: u64, run: Option<(u64, u64)>) -> store::NightlyRead {
    store::NightlyRead {
        project: PROJECT.to_string(),
        workflow: "nightly.yml".to_string(),
        read_at: Time(read_at),
        state,
        run: run.map(|(id, ended)| store::NightlyRun {
            id,
            url: format!("https://github.example/runs/{id}"),
            commit: format!("{id:040x}"),
            at: Time(ended),
        }),
        why: None,
        held: false,
        found: None,
    }
}

fn nightly_declared(h: &mut H) {
    h.dm().declare_nightly(PROJECT, &["nightly.yml".to_string()]);
}

// A nightly workflow whose latest run failed makes main of the project red with no work going on: a line at rank 0, since
// the end of the failed run, naming the run and no test, which no work waits for; a reading that says it passed ends it;
// and it stands across a restart, which tells the driver what the project declares again. Reference: the plan's
// acceptance 12 and 13 (a red of its own where no work goes on; it ends with the next pass). A store on disk; under a
// second alone, no other test holds a nightly line.
#[test]
fn a_failed_nightly_run_is_a_red_main_with_no_work_going_on_which_the_next_pass_ends_and_a_restart_keeps() {
    let mut h = H::with(vec![checked()]);
    nightly_declared(&mut h);
    assert_eq!(heeds(&since(&h, None)), vec![], "nothing is read yet");
    let failed = nightly_read(store::NightlyState::Failed, 5_000, Some((7, 4_000)));
    assert_eq!(h.dm().keep_nightly(failed.clone()), Ok(true));
    let given = since(&h, None);
    assert_eq!(given.lines.len(), 1, "{given:?}");
    assert_eq!(given.lines[0].since, Time(4_000));
    let Heed::MainRed {
        project,
        tests,
        works,
        nightly,
        ..
    } = &given.lines[0].heed
    else {
        panic!("a red main: {given:?}");
    };
    assert_eq!(project, PROJECT);
    assert!(
        tests.is_empty() && works.is_empty(),
        "no test failed and no work waits for it"
    );
    assert_eq!(nightly.len(), 1);
    assert_eq!(nightly[0].run.id, 7);
    // The same reading again, as the hourly read finds the same run, keeps nothing.
    let mut again = failed.clone();
    again.read_at = Time(9_000);
    assert_eq!(h.dm().keep_nightly(again), Ok(false));
    // A restart opens with what the store kept, and nothing is shown until the project's declaration is told again.
    h.restart();
    assert_eq!(
        heeds(&since(&h, None)),
        vec![],
        "what the project declares is not known yet"
    );
    nightly_declared(&mut h);
    assert_eq!(since(&h, None).lines, given.lines);
    let passed = nightly_read(store::NightlyState::Passed, 99_000, Some((8, 98_000)));
    assert_eq!(h.dm().keep_nightly(passed), Ok(true));
    assert_eq!(heeds(&since(&h, None)), vec![]);
}

// A nightly workflow that has not run as it usually does, and one GitHub refused, are lines of their own for whoever plans
// the work, and not a red; one that ran once and one GitHub could not be read for by a fault that passes are not lines.
// The red of an earlier failed run stands beside them, and the line goes with the declaration that names the workflow.
// Reference: the plan's acceptance 12 and 14.
#[test]
fn a_nightly_workflow_that_has_not_run_or_was_refused_is_a_line_and_one_that_ran_once_or_met_a_passing_fault_is_not() {
    let mut h = H::with(vec![checked()]);
    nightly_declared(&mut h);
    let mut not_run = nightly_read(store::NightlyState::NotRun, 5_000, None);
    not_run.why = Some("it never ran on main".to_string());
    h.dm().keep_nightly(not_run).expect("it is kept");
    let heeds_now = heeds(&since(&h, None));
    assert_eq!(
        heeds_now,
        vec![Heed::NightlyUnknown {
            project: PROJECT.to_string(),
            workflow: "nightly.yml".to_string(),
            reason: driver::nightly::Reason::NotRun {
                why: "it never ran on main".to_string(),
                last: None
            },
        }]
    );
    assert_eq!(since(&h, None).lines[0].since, Time(5_000));
    let once = nightly_read(store::NightlyState::CadenceUnknown, 6_000, Some((1, 5_900)));
    h.dm().keep_nightly(once).expect("it is kept");
    assert_eq!(
        heeds(&since(&h, None)),
        vec![],
        "one run says nothing of when the next is due"
    );
    let mut passing = nightly_read(store::NightlyState::Unreadable, 7_000, None);
    passing.why = Some("HTTP 503".to_string());
    passing.held = true;
    h.dm().keep_nightly(passing).expect("it is kept");
    assert_eq!(heeds(&since(&h, None)), vec![], "GitHub's own fault goes by itself");
    let mut refused = nightly_read(store::NightlyState::Unreadable, 8_000, None);
    refused.why = Some("HTTP 404: Not Found".to_string());
    h.dm().keep_nightly(refused).expect("it is kept");
    assert_eq!(
        heeds(&since(&h, None)).len(),
        1,
        "a refusal no wait mends is for whoever plans"
    );
    h.dm().declare_nightly(PROJECT, &["other.yml".to_string()]);
    assert_eq!(
        heeds(&since(&h, None)),
        vec![],
        "the declaration no longer names the workflow"
    );
}

// A nightly workflow the owner turned off on GitHub, and one whose first scheduled run is not due yet, are no line for
// whoever plans the work: neither is a workflow that has not run as it usually does, nor one GitHub could not be read
// for. The look of main says each. Reference: the plan's acceptance 16.
#[test]
fn a_nightly_workflow_turned_off_or_not_yet_due_is_no_line_for_whoever_plans_the_work() {
    let mut h = H::with(vec![checked()]);
    nightly_declared(&mut h);
    let mut not_run = nightly_read(store::NightlyState::NotRun, 5_000, None);
    not_run.why = Some("it has no run on main".to_string());
    h.dm().keep_nightly(not_run).expect("it is kept");
    assert_eq!(
        heeds(&since(&h, None)).len(),
        1,
        "a workflow that has not run is a line"
    );
    let off = nightly_read(store::NightlyState::Off, 6_000, None);
    h.dm().keep_nightly(off).expect("it is kept");
    assert_eq!(heeds(&since(&h, None)), vec![], "turned off by hand is no line");
    let mut due = nightly_read(store::NightlyState::NotDue, 7_000, None);
    due.why = Some("its first scheduled run is due at 2026-12-04 16:41 UTC".to_string());
    h.dm().keep_nightly(due).expect("it is kept");
    assert_eq!(heeds(&since(&h, None)), vec![], "not yet due is no line");
}

// A nightly red and a test the checks found red on the head of main are one red of the project, since the earlier of
// their times, with what each found; the works that wait for main wait only for the test. Reference: the plan's
// acceptance 13.
#[test]
fn a_nightly_red_and_a_red_test_on_main_are_one_line_since_the_earlier_time() {
    let mut h = H::with(vec![checked()]);
    let (_, w) = h.add(new_item("a", &[], "checked"));
    h.outside("main", "Main is at m1.");
    nightly_declared(&mut h);
    comes_to_its_check(&mut h, w);
    let found = finds_main_red(&mut h, w, "run/1/round/1", "own1", "m1");
    // The nightly run ended before the check found the test, and the engine read it after.
    let ended = found.0 - 10;
    h.dm()
        .keep_nightly(nightly_read(
            store::NightlyState::Failed,
            found.0 + 50,
            Some((3, ended)),
        ))
        .expect("it is kept");
    let lines = since(&h, None).lines;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].since, Time(ended));
    let Heed::MainRed {
        tests, works, nightly, ..
    } = &lines[0].heed
    else {
        panic!("a red main: {lines:?}");
    };
    assert_eq!((tests, works, nightly.len()), (&red_tests("m1"), &vec![w], 1));
}

// A work that had ended and could not take what happened to it cannot be paused to say so: the engine added an observation of
// its own project, and it is a line, about the work, since it was kept, which stands until an item whose work is not
// cancelled takes it in or it is deleted. One an architect added is no line, whatever it is tagged. Under a second
// alone, a store on disk.
#[test]
fn an_observation_the_engine_added_is_a_line_until_it_is_handled_and_one_an_architect_added_never_is() {
    use driver::{Lacks, Source};
    use store::{NewObservation, ObservationChange, Observations};

    const ENGINE_PROJECT: &str = "engine";
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "plain"));
    h.let_on(w);
    h.on(w, Event::Cancelled { why: None });
    // It has ended once the round it is being stopped of has come back.
    h.stops(w);
    // Nothing stands before the engine adds one.
    assert_eq!(heeds(&since(&h, None)), vec![]);
    let now = h.now();
    let paused = h
        .dm()
        .pause_refused(
            now,
            w,
            &Source::Call { call: HaltId(4) },
            &engine::Refused::AlreadyDone(HaltId(4)),
            ENGINE_PROJECT,
        )
        .expect("the driver goes on");
    assert!(paused.observed);
    let line = Line {
        heed: Heed::Observed {
            observation: 1,
            title: Some("A refusal for a work that had ended".to_string()),
            work: Some(w),
        },
        since: now,
    };
    assert_eq!(since(&h, None).lines, vec![line.clone()]);
    // It stands, given again, until it is handled.
    let after = since(&h, Some(&Time(now.0 + 1)));
    assert_eq!(heeds(&after), vec![], "what came to stand before the read is not new");
    assert_eq!(standing(&h).len(), 2, "its work's end, and it");
    // An observation an architect added, of the same project, tagged any way, is no line.
    let observations = Observations::open(&h.db.path).expect("the observations open");
    let added = NewObservation {
        text: "An architect's.".to_string(),
        title: None,
        tags: vec!["engine".to_string()],
        project: ENGINE_PROJECT.to_string(),
        reported_by: PROJECT.to_string(),
        engine_work: None,
    };
    let architect = observations.add(&added, h.now()).expect("it is added");
    assert_eq!(architect, 2);
    assert_eq!(since(&h, None).lines, vec![line.clone()]);
    let change = |change, at: u64| {
        observations
            .change("The architect handled it.", &[(1, change)], Time(at))
            .expect("the store answers")
            .expect("the change is made")
    };
    // A tag put on the engine's own, and taken away, changes no line: it is the engine's by what it was added with, not
    // by a tag, which anyone may give or take away. Fails where the engine's is told by a tag.
    assert_eq!(
        change(ObservationChange::Tagged("fault".to_string()), h.clock + 1),
        vec![true]
    );
    assert_eq!(since(&h, None).lines, vec![line.clone()], "tagged");
    assert_eq!(
        change(ObservationChange::Untagged("fault".to_string()), h.clock + 1),
        vec![true]
    );
    assert_eq!(since(&h, None).lines, vec![line.clone()], "untagged");
    // An item of the project whose work is going on takes it in: it is handled, and no line.
    let (taker, taking) = h.add(NewItem {
        project: ENGINE_PROJECT.to_string(),
        ..new_item("e", &[], "plain")
    });
    assert_eq!(change(ObservationChange::TakenIn(taker), h.clock + 1), vec![true]);
    assert_eq!(since(&h, None).lines, vec![], "handled");
    // Its work cancelled, the item has not handled it: the line stands again, since it was kept, not since it came back.
    h.let_on(taking);
    h.on(taking, Event::Cancelled { why: None });
    assert_eq!(since(&h, None).lines, vec![line]);
    // Deleted, it is none.
    assert_eq!(change(ObservationChange::Deleted, h.clock + 1), vec![true]);
    assert_eq!(since(&h, None).lines, vec![]);
    // The same is said of what the engine handed out that its work lacks.
    let now = h.now();
    let lacks = Lacks::Halt(HaltId(4));
    let stray = Effect::Withdraw { halt: HaltId(4) };
    h.dm()
        .pause_stray(now, w, &stray, &lacks, ENGINE_PROJECT)
        .expect("the driver goes on");
    assert_eq!(since(&h, None).lines.len(), 1);
}

// The engine's move of the agents to another account at a usage limit is no line for the planner: it is a move, since the
// time it took the account, with the account it left and when its limit resets, and one for each move; an account the
// owner took is a move too, said by the owner, and none of the engine's. The interface tells the engine's once, reading
// the moves from the time it has told up to.
#[test]
fn an_account_the_engine_moved_to_is_a_move_and_no_line_and_one_the_owner_took_is_no_move_of_the_engines() {
    let (mut h, a, _) = super::outage::two();
    for name in ["first", "second"] {
        h.add_account(name);
    }
    h.take_account("first");
    h.ran_under(a, "first");
    h.set_moving_on(true);
    let resets = Time(h.clock + 3_600_000);
    super::outage::fails(&mut h, a, decide::run::Failure::UsageLimit, Some(resets));
    assert_eq!(
        h.engine_moves(),
        vec![],
        "an account the owner took is no move of the engine's"
    );
    assert_eq!(
        h.d().moves_since(Time(0)).count(),
        1,
        "it is a move, said to be the owner's"
    );
    let wake = h.d().wake().expect("a check is asked for");
    h.tick_candidate(wake.at, "second", driver::Found::Well);
    let moved = driver::Moved {
        at: wake.at,
        from: Some("first".to_string()),
        to: "second".to_string(),
        by: store::AccountTaker::Engine,
        left_resets: Some(resets),
        left_ceiling: None,
    };
    assert_eq!(h.engine_moves(), vec![moved.clone()]);
    assert_eq!(
        h.d().moves_since(Time(wake.at.0 + 1)).count(),
        0,
        "a read from a time after the move gives none"
    );
    assert_eq!(
        h.d().moves_since(wake.at).collect::<Vec<_>>(),
        vec![moved],
        "from its own time it gives it"
    );
    h.take_account("first");
    assert_eq!(
        h.engine_moves().len(),
        1,
        "the owner's take adds no move of the engine's, and takes none away"
    );
}

/// The works the lines say wait for a person, in their order.
fn for_a_person(h: &H) -> Vec<WorkNumber> {
    (standing(h).into_iter())
        .filter_map(|line| match line.heed {
            Heed::ForAPerson { work } => Some(work),
            _ => None,
        })
        .collect()
}

// A work its item's hold or the running scope holds back waits on no person and has no card for the owner: whoever
// keeps the items lets it go on. A question it asked the owner is still a wait of its own, with its card, and makes
// the work one that waits for a person. Fails where a work held back with nothing asked is a line or a card for a
// person, or where a held work's question is left out.
#[test]
fn a_work_on_hold_or_outside_the_scope_waits_on_no_person_but_for_the_questions_it_asked() {
    let mut h = H::with_slots(vec![plain(), super::happened::asking()], 2);
    let (quiet_item, quiet) = h.add_let_on(new_item("quiet", &[], "plain"));
    let (asked_item, asks) = h.add_let_on(new_item("asks", &[], "asking"));
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![super::happened::question("scope", true)];
    h.returns(asks, came);
    hold(&mut h, asked_item);
    hold(&mut h, quiet_item);
    assert_eq!(rounds(&h.returns(quiet, hands_in(&[("merged", None)]))), []);
    assert_eq!(h.d().held(quiet), Some(decide::Holder::Stopped));
    let cards = |h: &H, work: WorkNumber| -> Vec<String> {
        (super::happened::waits_on_owner(h, work).into_iter())
            .map(|wait| wait.why)
            .collect()
    };
    assert_eq!(for_a_person(&h), [asks]);
    assert_eq!(cards(&h, quiet), Vec::<String>::new());
    assert_eq!(cards(&h, asks).len(), 1, "{:?}", cards(&h, asks));
    // Off hold and then outside the running scope, the quiet work waits on no person either.
    assert!(h.change(quiet_item, ItemChange::Hold(None)).0);
    h.close(quiet_item);
    assert_eq!(rounds(&h.returns(quiet, hands_in(&[("merged", None)]))), []);
    assert_eq!(h.d().held(quiet), Some(decide::Holder::Stopped));
    assert_eq!(for_a_person(&h), [asks]);
    assert_eq!(cards(&h, quiet), Vec::<String>::new());
}

// A running item that waits only for items of another project outside the running scope is a line, which says so: the
// open of its own project does not bring them in, and nothing else would tell its planner. The same item outside the
// scope is no line. Reference: the plan of #1805, its acceptance 7. Fails where such a wait is told to no one, or where
// closing everything lists every waiting work.
#[test]
fn a_running_work_waiting_for_an_item_of_a_project_not_open_is_a_line_that_says_so() {
    let mut h = H::new();
    let (a, _) = h.add(NewItem {
        project: "other".to_string(),
        ..new_item("a", &[], "short")
    });
    let (b, wb) = h.add(new_item("b", &[a], "judged"));
    let before = h.d().running_items();
    h.let_on(wb);
    assert_eq!(h.decision(wb), waits_for_dependencies("write"));
    assert_eq!(
        heeds(&since(&h, None)),
        vec![Heed::ItemsNotGoingOn {
            work: wb,
            items: vec![NotGoingOn {
                item: a,
                why: Stuck::OutOfScope
            }],
        }]
    );
    // What the open did: one item of the project runs now and waits for one of the other, outside the scope.
    let opened = h.d().opened(&before, Some(b));
    assert_eq!(
        opened.projects,
        vec![OpenedProject {
            project: Some(PROJECT.to_string()),
            running: 1,
            waiting: 1
        }]
    );
    assert_eq!(
        opened.awaited,
        vec![Awaited {
            item: a,
            project: Some("other".to_string()),
            hold: None
        }]
    );
    assert_eq!(opened.held, None);
    // Running by its own project's open, the item awaited is not listed.
    h.open(a);
    let opened = h.d().opened(&before, Some(b));
    assert_eq!(opened.awaited, vec![]);
    h.close(a);
    h.close(b);
    assert_eq!(heeds(&since(&h, None)), vec![]);
    // Put on hold, the item awaited says by whose hold.
    h.open(b);
    hold(&mut h, a);
    assert_eq!(h.d().opened(&before, Some(b)).awaited[0].hold, Some(a));
    h.close(b);
    // Opened while on hold, the item says by whose hold, and nothing of it comes to run.
    hold(&mut h, b);
    let before = h.d().running_items();
    h.open(b);
    let opened = h.d().opened(&before, Some(b));
    assert_eq!((opened.projects, opened.held), (vec![], Some(b)));
}

// An item added under items stands by the same rules as one there, in what its work is written as it is added, which
// decides whether it begins a round: held by those of its own project alone, which an open item of another project that
// waits for it does not lift; and brought into the scope by none that is open and on hold. Reference: the plan of #1805,
// its acceptance 5. Fails where the add counts an item of another project, or an item on hold, as bringing it to run.
#[test]
fn an_item_added_under_a_held_item_of_its_project_and_one_of_another_is_held() {
    let mut h = H::new();
    let (over, _) = h.add(new_item("over", &[], "short"));
    hold(&mut h, over);
    let (elsewhere, _) = h.add(NewItem {
        project: "other".to_string(),
        ..new_item("elsewhere", &[], "short")
    });
    h.open(elsewhere);
    // What the work of an item added under these was written as, having begun nothing.
    let added = |h: &mut H, title, under: Vec<ItemNumber>| {
        let (_, work) = h.add(NewItem {
            under,
            ..new_item(title, &[], "short")
        });
        let kept = h.d().work(work).expect("the work is there");
        assert!(kept.work.records.started.is_empty(), "{title} began as it was added");
        decide::stop_value(&kept.flow.flow, &kept.work.records)
    };
    assert_eq!(
        added(&mut h, "under both", vec![over, elsewhere]).as_deref(),
        Some(driver::ON_HOLD)
    );
    let (held, _) = h.add(new_item("open and held", &[], "short"));
    hold(&mut h, held);
    h.open(held);
    let (closed, _) = h.add(new_item("closed", &[], "short"));
    assert_eq!(
        added(&mut h, "under held and closed", vec![held, closed]).as_deref(),
        Some(driver::OUT)
    );
}

// An item waited for that leaves the running scope stops going on then, though it waits for items before and after: the
// line of the running work that waits for it stands since the close, not since that item began to wait. Reference: the
// doc of `Reader::since`. Fails where the line is given as standing since before the close, which a read from a mark
// taken before the close then leaves out.
#[test]
fn a_wait_for_an_item_closed_while_it_waits_for_items_stands_since_the_close() {
    let mut h = H::new();
    let other = |title, on: &[ItemNumber], flow| NewItem {
        project: "other".to_string(),
        ..new_item(title, on, flow)
    };
    let (d, _) = h.add(other("d", &[], "short"));
    let (a, wa) = h.add(other("a", &[d], "judged"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.let_on(wb);
    h.let_on(wa);
    let before = since(&h, None);
    assert_eq!(heeds(&before), vec![]);
    h.close(a);
    assert_eq!(
        heeds(&since(&h, Some(&before.mark))),
        vec![Heed::ItemsNotGoingOn {
            work: wb,
            items: vec![NotGoingOn {
                item: a,
                why: Stuck::OutOfScope
            }],
        }]
    );
}

// An item that comes to run after the item it waits for is already outside the running scope stops then: the line stands
// since that open, though the item waited for its dependency before and after it, so that a read from a mark taken before
// the open gives it. Reference: the doc of `Answer` here and of `Reader::since`. Fails where the line is given as
// standing since the item began to wait, which the read from the mark leaves out.
#[test]
fn a_wait_that_begins_to_matter_as_the_waiting_item_comes_to_run_stands_since_then() {
    let mut h = H::new();
    let (a, _) = h.add(NewItem {
        project: "other".to_string(),
        ..new_item("a", &[], "short")
    });
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    let before = since(&h, None);
    assert_eq!(heeds(&before), vec![]);
    h.let_on(wb);
    assert_eq!(
        heeds(&since(&h, Some(&before.mark))),
        vec![Heed::ItemsNotGoingOn {
            work: wb,
            items: vec![NotGoingOn {
                item: a,
                why: Stuck::OutOfScope
            }],
        }]
    );
}

// What an open did names what any item it brought to run waits for in another project, not only what the item opened
// depends on itself: here `top` waits for `middle` of its own project, which waits for `far` of another. Reference:
// acceptance 6 of #1805. Fails where only the dependencies of the item opened are read.
#[test]
fn an_open_names_what_an_item_brought_to_run_under_it_waits_for_elsewhere() {
    let mut h = H::new();
    let (far, _) = h.add(NewItem {
        project: "other".to_string(),
        ..new_item("far", &[], "short")
    });
    let (middle, _) = h.add(new_item("middle", &[far], "judged"));
    let (top, _) = h.add(new_item("top", &[middle], "judged"));
    let before = h.d().running_items();
    h.open(top);
    let opened = h.d().opened(&before, Some(top));
    assert_eq!(
        opened.projects,
        vec![OpenedProject {
            project: Some(PROJECT.to_string()),
            running: 2,
            waiting: 2
        }]
    );
    assert_eq!(
        opened.awaited,
        vec![Awaited {
            item: far,
            project: Some("other".to_string()),
            hold: None
        }]
    );
}
