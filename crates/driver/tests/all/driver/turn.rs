//! The turn of a project to check and merge, as the driver gives it to the works: of the works of a project due at a
//! cell that takes the turn only one begins, the one whose walk came to want it first (the lower number where at the
//! same moment), and it keeps the turn through the cells that take it and the engine's own acts, the waits the engine
//! makes for its run among them, until its walk stands elsewhere or its own pause lets it go; a work that let go takes
//! the turn back only once it is given to it again; the others wait, a paused one passed over and keeping its place;
//! and the turn is the same after a restart, being worked out from the works' records alone.

use std::collections::BTreeSet;

use decide::run::Failure;
use decide::{Holder, TurnWait};
use engine::spoken::To;
use flow::{Compiled, Has, Source, compile};

use super::*;

/// A check of what main says, which takes the turn, and the merge, which takes it too and is the last cell.
fn turning() -> Compiled {
    turning_of(false, "Check main.")
}

/// The same, with a writer before the check, which takes no turn, where `written` says so, and the check told to do
/// this task.
fn turning_of(written: bool, task: &str) -> Compiled {
    turning_with(written, task, false)
}

/// The same, where `spoken` says so with the owner's messages to the check's line.
fn turning_with(written: bool, task: &str, spoken: bool) -> Compiled {
    turning_built(written, task, spoken, false)
}

/// The same, where `prepared` says so with the writer an act of the engine, which takes no slot and ends nothing, in
/// the place of an agent's round. The merge is the engine's act `merge`, which ends the work, as its file beside the
/// repository's flows says. The work's item runs as the block of the running scope says, as in every flow of the
/// repository, so that a hold and the running scope reach the queue.
fn turning_built(written: bool, task: &str, spoken: bool, prepared: bool) -> Compiled {
    let flow = format!(
        r#"
        name = "turning"
        order = [{order}]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#,
        order = if written {
            r#""write", "check", "land""#
        } else {
            r#""check", "land""#
        },
    );
    let mut parts = vec![
        ("lines/main.toml", ""),
        ("blocks/main.toml", "from = \"main\"\n"),
        ("blocks/verdict.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    if written {
        parts.push(("blocks/text.toml", ""));
    }
    if spoken {
        parts.push((
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
        ));
    }
    let write = if prepared {
        r#"
        title = "Write"
        kind = "engine"
        act = "check"
        watches = ["main"]
        outputs = ["text"]
    "#
    } else {
        r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text."
        watches = ["main"]
        outputs = ["text"]

        [kinds]
        main = "last_and_latest"
    "#
    };
    let watched = if written { "text" } else { "main" };
    let check = format!(
        r#"
        title = "Check"
        kind = "agent"
        line = "main"
        task = "{task}"
        takes_turn = true
        watches = [{watches}]
        outputs = ["verdict"]

        [kinds]
        {watched} = "last_and_latest"
        {words_kind}
    "#,
        watches = if spoken {
            format!(r#""{watched}", "main_owner_messages""#)
        } else {
            format!(r#""{watched}""#)
        },
        words_kind = if spoken {
            "main_owner_messages = { new_entries = 3 }"
        } else {
            ""
        }
    );
    let land = r#"
        title = "Land"
        kind = "engine"
        act = "merge"
        takes_turn = true
        watches = ["verdict"]
        outputs = ["merged"]
    "#;
    let mut cells = vec![("check", check.as_str()), ("land", land)];
    if written {
        cells.insert(0, ("write", write));
    }
    let source = Source {
        flow,
        cells: (cells.iter())
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: support::beside_with(&parts),
    };
    let has = Has {
        sources: [
            "dependencies".to_string(),
            driver::RUNNING.to_string(),
            "main".to_string(),
            flow::CONVERSATION.to_string(),
        ]
        .into(),
        acts: ["check".to_string(), "merge".to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has).expect("the flow compiles")
}

/// The work waits at its check for the turn, which this work has, the waiting work having wanted it since this time.
fn waits_for_the_turn(at: &str, holder: WorkNumber, since: Time) -> Decision {
    Decision::Wait {
        at: at.into(),
        on: vec![Waited::Turn(TurnWait {
            holder: holder.0,
            since: since.0,
        })],
    }
}

/// The work that has the turn the work's next round waits for, where the engine holds that round back for it.
fn kept_from(h: &H, work: WorkNumber) -> Option<WorkNumber> {
    match h.d().held(work) {
        Some(Holder::Turn(turn)) => Some(WorkNumber(turn.holder)),
        _ => None,
    }
}

/// A driver with these works let on, each of the flow, with main said to have moved, which makes each due to check at
/// once. Gives the driver, the works and what moving main gave.
fn due(works: usize) -> (H, Vec<WorkNumber>, Vec<Todo>) {
    let mut h = H::with_slots(vec![turning()], 8);
    h.checking_held = true;
    let numbers: Vec<WorkNumber> = (0..works)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "turning")).1)
        .collect();
    let todos = h.outside("main", "Main is at 1.");
    (h, numbers, todos)
}

/// The rounds among what is to be done, each by its work, its cell and its number: the engine's release of a work that
/// merged is no round.
fn begun(todos: &[Todo]) -> Vec<(WorkNumber, String, usize)> {
    (todos.iter())
        .filter_map(|todo| match &todo.effect {
            Effect::Round { cell, number, .. } => Some((todo.work, cell.to_string(), *number)),
            _ => None,
        })
        .collect()
}

/// The work's round under way hands in this block, which its cell wrote.
fn finishes(h: &mut H, work: WorkNumber, block: &str) -> Vec<(WorkNumber, String, usize)> {
    begun(&h.hands_in(work, &[(block, None)]))
}

/// The one call the engine made among what is to be done.
fn call_made(todos: &[Todo]) -> HaltId {
    let calls: Vec<HaltId> = (todos.iter())
        .filter_map(|todo| match &todo.effect {
            Effect::Halt { halt: call, .. } => Some(*call),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 1, "one call is made: {todos:?}");
    calls[0]
}

/// The work's own pause, by the engine, as a round of it failed: the only pause that holds a work, which the owner
/// lifts by letting it on.
fn pauses(h: &mut H, work: WorkNumber) {
    h.on(work, engine_pause("A round of it failed."));
}

#[test]
fn of_two_works_due_to_check_at_once_the_lower_number_begins_and_the_other_waits_for_the_turn() {
    let (mut h, works, todos) = due(2);
    let (a, b) = (works[0], works[1]);
    assert_eq!(begun(&todos), [(a, "check".to_string(), 1)]);
    let wanted = Time(h.clock);
    assert_eq!(h.d().held(a), None);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
    // The first keeps the turn through its merge: the check that passed is followed by the merge in the same step, the
    // second still waiting.
    assert_eq!(finishes(&mut h, a, "verdict"), [(a, "land".to_string(), 1)]);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
    // The second begins in the step in which the first has merged.
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
    assert_eq!(h.d().held(b), None);
}

// What the page says of a work that waits for the turn is what the walk decides of it: whose turn it is, which is none
// for the holder itself, and since when the work has wanted it, which is when its walk came to the check and goes on
// through the holder's merge. Fails where the time is the holder's, or the turn is named to the work that holds it.
#[test]
fn the_walk_says_whose_turn_a_waiting_work_waits_for_and_since_when_it_has_wanted_it() {
    let (mut h, works, _) = due(3);
    let (a, b, c) = (works[0], works[1], works[2]);
    let wanted = Time(h.clock);
    assert!(matches!(h.decision(a), Decision::Busy { .. }));
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
    assert_eq!(h.decision(c), waits_for_the_turn("check", a, wanted));
    // The turn passes to the next, and the one after waits for it from the same time.
    finishes(&mut h, a, "verdict");
    finishes(&mut h, a, "merged");
    assert!(matches!(h.decision(b), Decision::Busy { .. }));
    assert_eq!(h.decision(c), waits_for_the_turn("check", b, wanted));
}

// Of the works of a project due at a cell that takes the turn, the one that came to want it first has the turn though it
// has begun no round, as it waits for the project's one slot, which a work of the project at a cell that takes no turn
// holds: the others wait for its turn and not for a slot, which the walk says and the one reading of whose turn it is
// gives each. Fails where the others are told the turn is free, or that they wait for a slot.
#[test]
fn a_work_waits_for_the_turn_of_the_work_first_to_want_it_that_has_begun_no_round_as_it_waits_for_a_slot() {
    let mut h = H::with_slots(vec![turning(), plain()], 1);
    h.checking_held = true;
    let (_, c) = h.add_let_on(new_item("c", &[], "plain"));
    let (_, a) = h.add_let_on(new_item("a", &[], "turning"));
    let (_, b) = h.add_let_on(new_item("b", &[], "turning"));
    // The writer of a plain work, which takes no turn, holds the one slot.
    assert_eq!(h.round(c).1, "write");
    assert_eq!(begun(&h.outside("main", "Main is at 1.")), []);
    let wanted = Time(h.clock);
    assert_eq!(
        h.decision(a),
        Decision::Wait {
            at: "check".into(),
            on: vec![Waited::Slot]
        }
    );
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
    // The plain work keeps its slot through its merge; the slot comes free as it ends, and the first begins its check.
    assert_eq!(finishes(&mut h, c, "text"), [(c, "merge".to_string(), 1)]);
    assert_eq!(finishes(&mut h, c, "merged"), [(a, "check".to_string(), 1)]);
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
}

// A work that comes to the check after another that has wanted the turn longer, and has begun no round as it waits for
// a slot, waits for that work's turn and not for a slot, and its bar draws it so, the walk and the bar reading whose
// turn it is alike. Here the writer is an act of the engine, which takes no slot, and the project's one slot is taken by
// the writer of a plain work of the project, which takes no turn. Fails where the bar draws the wait for a slot, as it
// did when it read only the turns that were held.
#[test]
fn a_work_that_comes_to_the_check_after_one_that_waits_for_a_slot_draws_its_wait_as_one_for_the_turn_of_that_work() {
    let mut h = H::with_slots(vec![turning_built(true, "Check main.", false, true), plain()], 1);
    h.checking_held = true;
    let (_, c) = h.add_let_on(new_item("c", &[], "plain"));
    let (_, a) = h.add_let_on(new_item("a", &[], "turning"));
    let (_, b) = h.add_let_on(new_item("b", &[], "turning"));
    // The plain work's writer takes the slot.
    assert_eq!(h.round(c).1, "write");
    assert_eq!(
        begun(&h.outside("main", "Main is at 1.")),
        [(a, "write".to_string(), 1), (b, "write".to_string(), 1)]
    );
    // The first work comes to the check and waits for a slot, wanting the turn; the second comes after it, and waits for
    // the turn of the first.
    assert_eq!(finishes(&mut h, a, "text"), []);
    assert_eq!(finishes(&mut h, b, "text"), []);
    let b_came = Time(h.clock);
    assert_eq!(
        h.decision(a),
        Decision::Wait {
            at: "check".into(),
            on: vec![Waited::Slot]
        }
    );
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, b_came));
    // And the bar of the second draws that wait as the wait for the turn from the time it came to want it.
    let now = Time(h.clock + 1000);
    let driver = h.d();
    let kept = driver.work(b).expect("the work is there");
    let turns: Vec<(WorkNumber, Vec<work::TurnSpan>)> = (driver.turn_spans().into_iter())
        .filter(|(project, _, _)| *project == kept.item.project)
        .map(|(_, work, spans)| (work, spans))
        .collect();
    let stretches = driver::time::stretches_to(
        &kept,
        driver.retired_spans(),
        driver.stop_spans(),
        &driver.outside_spans(),
        driver::time::lent(&turns),
        now,
        Some(now),
        &mut driver::time::Decided::default(),
    );
    let waited: Vec<(Time, Time, work::Went)> = (stretches.iter())
        .filter(|s| s.from >= b_came && !matches!(s.went, work::Went::Model | work::Went::Tools))
        .map(|s| (s.from, s.until, s.went))
        .collect();
    assert_eq!(waited, [(b_came, now, work::Went::Turn)]);
}

// A work the engine paused, to whose cell that takes the turn and has run the owner speaks, still waits for the turn: a
// pause does not hold back a run for the owner's words. The walk says whose turn it is and since when the work has
// wanted it (the time its pause did not break), which the page reads; the bar draws the wait on the owner, who lets on
// what the engine paused, the whole time. Fails where the driver, which read only the stretch the work wanted the turn
// and was not paused, says of it neither.
#[test]
fn a_paused_work_the_owners_words_run_waits_for_the_turn_since_it_came_to_want_it() {
    let mut h = H::with_slots(vec![turning_with(false, "Check main.", true)], 8);
    h.checking_held = true;
    let (_, a) = h.add_let_on(new_item("a", &[], "turning"));
    let (_, b) = h.add_let_on(new_item("b", &[], "turning"));
    h.outside("main", "Main is at 1.");
    // The first is paused as its check is under way, and lets go of the turn as the check ends; the second begins its
    // own, and the first, paused, wants the turn from then.
    pauses(&mut h, a);
    assert_eq!(finishes(&mut h, a, "verdict"), [(b, "check".to_string(), 1)]);
    let wanted = Time(h.clock);
    assert!(matches!(h.decision(a), Decision::Paused { .. }));
    h.on(
        a,
        Event::Said {
            to: To::Line("main".into()),
            words: "Look at it again.".to_string(),
        },
    );
    let spoken_at = Time(h.clock);
    // A pause does not hold back a run for the owner's words: the work waits for the turn, which the second holds,
    // since the time it came to want it and not since the message.
    assert_eq!(h.decision(a), waits_for_the_turn("check", b, wanted));
    // Its own pause does not break its stretch of wanting, which keeps the time it began and says the pause held it.
    let driver = h.d();
    let stored = (driver.turn_spans().into_iter())
        .find(|(_, work, _)| *work == a)
        .map(|(_, _, spans)| spans)
        .expect("the work has stretches");
    let [.., held, wanting] = stored.as_slice() else {
        panic!("the work stood two ways: {stored:?}");
    };
    assert_eq!((held.stand, held.until), (work::Stand::Holds, Some(wanted)));
    assert_eq!(
        (wanting.stand, wanting.from, wanting.until),
        (
            work::Stand::Wants {
                since: wanted,
                passed_over: true
            },
            wanted,
            None
        )
    );
    // And the bar draws the engine's pause as a wait on the owner, before the owner's words ran the cell and after.
    let now = Time(h.clock + 1000);
    let kept = driver.work(a).expect("the work is there");
    let turns: Vec<(WorkNumber, Vec<work::TurnSpan>)> = (driver.turn_spans().into_iter())
        .map(|(_, work, spans)| (work, spans))
        .collect();
    let stretches = driver::time::stretches_to(
        &kept,
        driver.retired_spans(),
        driver.stop_spans(),
        &driver.outside_spans(),
        driver::time::lent(&turns),
        now,
        Some(now),
        &mut driver::time::Decided::default(),
    );
    let waited: Vec<(Time, Time, work::Went)> = (stretches.iter())
        .filter(|s| s.from >= wanted && !matches!(s.went, work::Went::Model | work::Went::Tools))
        .map(|s| (s.from, s.until, s.went))
        .collect();
    assert!(
        spoken_at > wanted,
        "the message came after the work came to want the turn"
    );
    assert_eq!(waited, [(wanted, now, work::Went::Owner)]);
}

// The clock may be set back between two moments of a work. The stretches each work held or wanted the turn stay in
// order and do not overlap whatever the times of its moments, as the bars find the stretch a time falls in by halving
// them. Here the clock is set back an hour as the first work's check ends, its merge is done and the second begins its
// check, all at times before the first began. Fails where a stretch ends before it began, or begins before the one before
// it ended.
#[test]
fn a_clock_set_back_leaves_the_stretches_of_the_works_in_order() {
    let (mut h, works, _) = due(2);
    let (a, b) = (works[0], works[1]);
    h.clock -= 3_600_000;
    finishes(&mut h, a, "verdict");
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
    let driver = h.d();
    let stretches = driver.turn_spans();
    assert!(stretches.iter().any(|(_, work, spans)| *work == b && !spans.is_empty()));
    for (_, work, spans) in stretches {
        for span in &spans {
            assert!(
                span.until.is_none_or(|until| span.from <= until),
                "W{}: {span:?} ends before it began",
                work.0
            );
        }
        for pair in spans.windows(2) {
            assert!(
                pair[0].until.is_some_and(|until| until <= pair[1].from),
                "W{}: {pair:?} overlap",
                work.0
            );
        }
    }
}

// A check that fails in passing is tried again after a wait, which the engine makes as a call of the check's run: the
// work keeps the turn through that wait, so that the other work does not begin its check, and the check tried again is
// in the same hold. Fails where the wait lets go of the turn: the other work begins its check, and the first takes the
// turn back as its wait ends, both checking at once.
#[test]
fn a_check_that_failed_in_passing_keeps_the_turn_while_it_waits_to_be_tried_again() {
    let (mut h, works, _) = due(2);
    let (a, b) = (works[0], works[1]);
    let wanted = Time(h.clock);
    let todos = super::outage::fails(&mut h, a, Failure::Passing, None);
    let wait = call_made(&todos);
    assert_eq!(begun(&todos), [], "the other work does not begin its check");
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(begun(&h.answer(a, wait)), [(a, "check".to_string(), 2)]);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
    finishes(&mut h, a, "verdict");
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
}

// A work that let go of the turn holds it again only from its next round of a cell that takes it, which begins once the
// turn is given to it: its walk coming back to such a cell does not take the turn back. Here the check's run waits for
// the owner's word at its limit of returns, which lets go of the turn, and the other work begins its check; the word
// comes while that check is under way. Fails where the first takes the turn back as the word comes: two works hold the
// turn, the driver gives it to the first as the one whose round began first, which then begins no round, nothing
// looking at a work that holds the turn; and once the other's round ends, the driver says of it neither whose turn it
// waits for nor since when, which the page cannot show.
#[test]
fn a_work_that_let_go_of_the_turn_waits_for_it_once_its_walk_comes_back_to_the_check() {
    let (mut h, works, _) = due(2);
    let (a, b) = (works[0], works[1]);
    let word = h.at_limit_writing(a, "verdict");
    assert_eq!(
        h.round(b).1,
        "check",
        "the other work began its check once the first let go"
    );
    assert_eq!(begun(&h.answer(a, word)), [], "the first waits for the turn");
    let came_back = Time(h.clock);
    assert_eq!(
        h.d().held(a),
        Some(Holder::Turn(TurnWait {
            holder: b.0,
            since: came_back.0,
        }))
    );
    assert_eq!(h.d().at_once().lot_of(Some(PROJECT)), Some(&[b][..]));
    // The other keeps the turn through its merge, and the first checks once the other has merged.
    assert_eq!(finishes(&mut h, b, "verdict"), [(b, "land".to_string(), 1)]);
    let after: Vec<(WorkNumber, String)> = (finishes(&mut h, b, "merged").into_iter())
        .map(|(work, cell, _)| (work, cell))
        .collect();
    assert_eq!(after, [(a, "check".to_string())]);
}

#[test]
fn three_works_take_the_turn_one_after_another_in_the_order_of_their_numbers_where_they_began_to_want_it_together() {
    let (mut h, works, todos) = due(3);
    let (a, b, c) = (works[0], works[1], works[2]);
    assert_eq!(begun(&todos), [(a, "check".to_string(), 1)]);
    finishes(&mut h, a, "verdict");
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
    assert_eq!(kept_from(&h, c), Some(b));
    finishes(&mut h, b, "verdict");
    assert_eq!(finishes(&mut h, b, "merged"), [(c, "check".to_string(), 1)]);
}

#[test]
fn a_work_of_another_project_is_not_held_by_the_turn_of_this_one() {
    let mut h = H::with_slots(vec![turning()], 8);
    h.checking_held = true;
    let (_, a) = h.add_let_on(new_item("a", &[], "turning"));
    let (_, b) = h.add_let_on(driver::NewItem {
        project: "two".to_string(),
        ..new_item("b", &[], "turning")
    });
    let todos = h.outside("main", "Main is at 1.");
    assert_eq!(begun(&todos), [(a, "check".to_string(), 1)]);
    let todos = h.outside_of("two", "main", "Main is at 1.");
    assert_eq!(begun(&todos), [(b, "check".to_string(), 1)]);
    assert_eq!(h.d().held(b), None);
}

// Every item closed, the works in the project's queue to check and merge finish there: the one that holds the turn
// merges, and the one that waits for it begins its check once the first has merged, though nothing is open. Reference:
// the owner's answer to the plan's question `stop-in-merge-queue` (a work in the queue checks and merges as it would).
// Fails where the closing holds back the check of the work that waits in the queue.
#[test]
fn closing_every_item_lets_the_works_in_the_queue_check_and_merge() {
    let (mut h, works, _) = due(2);
    let (a, b) = (works[0], works[1]);
    h.close_all();
    assert_eq!(finishes(&mut h, a, "verdict"), [(a, "land".to_string(), 1)]);
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
    assert_eq!(h.d().held(b), None);
    assert_eq!(finishes(&mut h, b, "verdict"), [(b, "land".to_string(), 1)]);
}

// A work in its project's queue keeps its slot as its item is closed, as it would while its item runs: with the
// project's two slots held by the work that checks and by the one that waits for the turn, closing the one that waits
// gives no slot to the work that waits for one, though that work comes before it in the project's order; and once the
// first has merged, the closed work checks in the slot it kept. The work waiting for a slot is added before the closed
// one, so that a slot given back would go to it: a work given back its slot that comes first in the order takes it
// again at once (run 50256908964). Reference: decision `slots-in-the-scheduler` (a work in its merge queue keeps its
// slot as its item is put on hold or leaves the running scope) and the owner's answer to the plan's question
// `stop-in-merge-queue`. Fails where a closed work in the queue gives its slot back, which the work waiting for one
// then takes.
#[test]
fn a_work_in_the_queue_keeps_its_slot_as_its_item_is_closed() {
    let mut h = H::with_slots(vec![turning_of(true, "Check main.")], 2);
    let (_, first) = h.add_let_on(new_item("first", &[], "turning"));
    let (waiting_item, waiting) = h.add(new_item("waiting", &[], "turning"));
    let (item, second) = h.add_let_on(new_item("second", &[], "turning"));
    assert_eq!(
        begun(&h.outside("main", "Main is at 1.")),
        [(first, "write".to_string(), 1), (second, "write".to_string(), 1)]
    );
    assert_eq!(finishes(&mut h, first, "text"), [(first, "check".to_string(), 1)]);
    assert_eq!(finishes(&mut h, second, "text"), [], "the second waits for the turn");
    assert_eq!(begun(&h.open(waiting_item)), [], "the slots are full");
    assert_eq!(h.d().held(waiting), Some(Holder::Slot));
    assert_eq!(begun(&h.close(item)), [], "the work that waits for a slot still waits");
    assert_eq!(h.d().held(waiting), Some(Holder::Slot));
    assert_eq!(finishes(&mut h, first, "verdict"), [(first, "land".to_string(), 1)]);
    let after_the_merge = finishes(&mut h, first, "merged");
    assert!(
        after_the_merge.contains(&(second, "check".to_string(), 1)),
        "the closed work checks once the first has merged: {after_the_merge:?}"
    );
}

// A work comes into its project's queue to check and merge only while its item runs: one whose item is closed as its
// writer runs stops at its check once the writer has handed in, though it stands at a cell that takes the turn, gives
// its slot back, and checks once its item is opened again. Reference: the owner's answer to the plan's question
// `stop-in-merge-queue` (a work already in the queue as it is put on hold or leaves the running scope checks and merges
// as it would; a hold otherwise stops it once its round has ended). Fails where every work that stands at a cell of the
// turn goes on while its item does not run.
#[test]
fn a_work_whose_item_is_closed_before_it_comes_to_its_check_does_not_begin_it() {
    let mut h = H::with_slots(vec![turning_of(true, "Check main.")], 1);
    let (item, work) = h.add_let_on(new_item("work", &[], "turning"));
    assert_eq!(
        begun(&h.outside("main", "Main is at 1.")),
        [(work, "write".to_string(), 1)]
    );
    assert_eq!(begun(&h.close(item)), []);
    assert_eq!(finishes(&mut h, work, "text"), [], "its check does not begin");
    assert!(
        matches!(h.decision(work), Decision::Stopped { ref cell, .. } if cell.0 == "check"),
        "it stops at its check: {:?}",
        h.decision(work)
    );
    assert_eq!(h.d().slots()[PROJECT], driver::Slots { slots: 1, taken: 0 });
    assert_eq!(begun(&h.open(item)), [(work, "check".to_string(), 1)]);
}

// A work reopened comes into its project's queue only as a work added does: one closed as it waited in the queue, then
// cancelled and reopened with its item still closed, stops at its check, as the place it held before its cancel is not
// its own any more. Reference: the comment of the engine's reopen in `crates/engine/src/handle.rs` (reopened, the work
// runs again as its item stands in the running scope, as a work added does) and the owner's answer to the plan's
// question `stop-in-merge-queue`. Fails where the queue the work stood in before its cancel lets it go on after the
// reopen.
#[test]
fn a_work_closed_in_the_queue_then_cancelled_and_reopened_stops_at_its_check() {
    let (mut h, works, _) = due(2);
    let (a, b) = (works[0], works[1]);
    let item = h.d().work(b).expect("the work is there").item.number;
    assert_eq!(begun(&h.close(item)), []);
    assert_eq!(
        kept_from(&h, b),
        Some(a),
        "closed in the queue, it still waits for the turn"
    );
    let (_, todos) = h
        .changes(vec![(item, driver::Asked::Cancel)])
        .expect("the work is cancelled");
    h.released(todos);
    let (changed, todos) = h
        .changes(vec![(item, driver::Asked::Reopen)])
        .expect("the work is reopened");
    assert_eq!(changed, [true]);
    assert_eq!(begun(&todos), []);
    assert!(
        matches!(h.decision(b), Decision::Stopped { ref cell, .. } if cell.0 == "check"),
        "it stops at its check: {:?}",
        h.decision(b)
    );
}

// Main moves while a check runs, and the act of the engine's own before the check (the look at whether the work merges)
// is to run again before the merge. The work that has the turn keeps it through the act, though another work has
// wanted it since before, and merges. Fails where the hold ends as the walk stands at the act: the other work then
// begins its check, and the check that passed is done again after its merge.
#[test]
fn a_work_whose_check_passed_keeps_the_turn_through_the_act_that_main_moving_calls_for_before_its_merge() {
    let mut h = H::with_slots(vec![turning_built(true, "Check main.", false, true)], 8);
    h.checking_held = true;
    let (_, a) = h.add_let_on(new_item("a", &[], "turning"));
    let (_, b) = h.add_let_on(new_item("b", &[], "turning"));
    assert_eq!(
        begun(&h.outside("main", "Main is at 1.")),
        [(a, "write".to_string(), 1), (b, "write".to_string(), 1)]
    );
    assert_eq!(finishes(&mut h, a, "text"), [(a, "check".to_string(), 1)]);
    assert_eq!(finishes(&mut h, b, "text"), [], "the second work waits for the turn");
    // Main moves as the first work's check runs: the act of each work is to run again, and the second work, which
    // waits at the check, runs it at once and goes back to wait.
    assert_eq!(
        begun(&h.outside("main", "Main is at 2.")),
        [(b, "write".to_string(), 1)]
    );
    assert_eq!(begun(&h.hands_in(b, &[])), []);
    let wanted = h.decision(b);
    assert!(
        matches!(wanted, Decision::Wait { ref on, .. } if matches!(on[..], [Waited::Turn(_)])),
        "{wanted:?}"
    );
    // The check passes. The act is to run before the merge, and the turn stays with the work that checked.
    assert_eq!(finishes(&mut h, a, "verdict"), [(a, "write".to_string(), 1)]);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(h.decision(b), wanted, "the second work still waits for the same turn");
    // The act finds nothing, and the merge follows in the same hold.
    assert_eq!(begun(&h.hands_in(a, &[])), [(a, "land".to_string(), 1)]);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
}

/// An act of the engine's own that looks at whether the work merges as main moves (it takes no slot and no turn), a
/// review by an agent that its text runs, the check that the review runs, which takes the turn, and the merge, which
/// takes it too and is the last cell: a work that waits for the turn at its check has an agent's round as its latest.
fn turning_reviewed() -> Compiled {
    let flow = r#"
        name = "turning"
        order = ["look", "review", "check", "land"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let look = r#"
        title = "Look"
        kind = "engine"
        act = "merge"
        watches = ["main"]
        outputs = ["text"]
    "#;
    let agent = |title: &str, watches: &str, kind: &str, outputs: &str, turn: bool| {
        format!(
            r#"
        title = "{title}"
        kind = "agent"
        line = "main"
        task = "Do it."
        takes_turn = {turn}
        watches = ["{watches}"]
        outputs = ["{outputs}"]

        [kinds]
        {watches} = "{kind}"
    "#
        )
    };
    let review = agent("Review", "text", "last_and_latest", "opinion", false);
    let check = agent("Check", "opinion", "last_and_latest", "verdict", true);
    let land = agent("Land", "verdict", "last_and_latest", "merged", true);
    let source = Source {
        flow: flow.to_string(),
        cells: [
            ("look", look),
            ("review", review.as_str()),
            ("check", check.as_str()),
            ("land", land.as_str()),
        ]
        .iter()
        .map(|(id, text)| (id.to_string(), text.to_string()))
        .collect(),
        files: test_support::texts(&[
            ("lines/main.toml", ""),
            ("blocks/main.toml", "from = \"main\"\n"),
            ("blocks/text.toml", ""),
            ("blocks/opinion.toml", ""),
            ("blocks/verdict.toml", ""),
            ("blocks/merged.toml", "shown = true\n"),
        ]),
    };
    let has = Has {
        sources: ["dependencies".to_string(), "main".to_string()].into(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has).expect("the flow compiles")
}

/// A driver with three works of the flow that has a look and a review, the first at its check, which holds the turn, and
/// the other two waiting for it in this order, each with its latest round the review's. Gives the driver and the works.
fn waiting_behind_a_check() -> (H, [WorkNumber; 3]) {
    let mut h = H::with_slots(vec![turning_reviewed()], 8);
    let works = ["a", "b", "c"].map(|title| h.add_let_on(new_item(title, &[], "turning")).1);
    let looks = begun(&h.outside("main", "Main is at 1."));
    assert_eq!(looks.len(), 3, "each work looks first: {looks:?}");
    for work in works {
        assert_eq!(finishes(&mut h, work, "text").len(), 1, "its review begins");
    }
    assert_eq!(
        finishes(&mut h, works[0], "opinion"),
        [(works[0], "check".to_string(), 1)]
    );
    assert_eq!(finishes(&mut h, works[1], "opinion"), []);
    assert_eq!(finishes(&mut h, works[2], "opinion"), []);
    (h, works)
}

/// The works and cells of rounds, without their numbers.
fn cells(rounds: &[(WorkNumber, String, usize)]) -> Vec<(WorkNumber, &str)> {
    rounds.iter().map(|(work, cell, _)| (*work, cell.as_str())).collect()
}

// A work that waits for the turn keeps the time it has wanted it, and so its place among the others that wait, as main
// moves and the engine looks again at whether the work merges: the look is an act of the engine's own that calls for no
// round of an agent, and it gives up no wait. Here the look of the work that came to want the turn last ends first. A
// work that the look sends back to the agent's review gives the wait up, and wants the turn again from the time it
// comes back to the check, behind the one that waited. Fails where the look breaks the wait (each work then waits since
// its look ended, and the one that came to want it last would check first), or where a work sent back keeps the time it
// first wanted the turn.
#[test]
fn a_work_that_waits_for_the_turn_keeps_its_place_through_the_engines_look_and_gives_it_up_where_the_look_sends_it_back()
 {
    let (mut h, [a, b, c]) = waiting_behind_a_check();
    let (since_b, since_c) = (h.decision(b), h.decision(c));
    assert!(
        matches!(since_b, Decision::Wait { ref on, .. } if matches!(on[..], [Waited::Turn(TurnWait { holder, .. })] if holder == a.0))
    );
    assert_eq!(kept_from(&h, c), Some(a));
    // Main moves: the works that wait look again, the check being under way, and the look of the later work ends first.
    let looks = begun(&h.outside("main", "Main is at 2."));
    assert_eq!(looks.len(), 2, "the works that wait look again: {looks:?}");
    assert_eq!(begun(&h.hands_in(c, &[])), []);
    assert_eq!(begun(&h.hands_in(b, &[])), []);
    assert_eq!(h.decision(b), since_b, "its wait goes on from when it began");
    assert_eq!(h.decision(c), since_c);
    // Main moves again, and the look of the work that came to want the turn first writes a new text: its review is to
    // run again, which is the walk standing at a cell of an agent's.
    h.outside("main", "Main is at 3.");
    assert_eq!(begun(&h.hands_in(c, &[])), []);
    assert_eq!(begun(&h.hands_in(b, &[("text", None)])), [(b, "review".to_string(), 1)]);
    assert!(
        !matches!(h.decision(b), Decision::Wait { ref on, .. } if matches!(on[..], [Waited::Turn(_)])),
        "its walk is at the review"
    );
    assert_eq!(
        h.decision(c),
        since_c,
        "the work that did not give up its wait waits as it did"
    );
    assert_eq!(finishes(&mut h, b, "opinion"), []);
    assert_ne!(h.decision(b), since_b, "it waits since it came back to the check");
    assert_eq!(kept_from(&h, b), Some(a));
    // The check passes, the look main's move calls for runs again before the merge, and the work that did not give up
    // its wait begins its check once the first has merged.
    assert_eq!(cells(&finishes(&mut h, a, "verdict")), [(a, "look")]);
    assert_eq!(cells(&begun(&h.hands_in(a, &[]))), [(a, "land")]);
    assert_eq!(cells(&finishes(&mut h, a, "merged")), [(c, "check")]);
}

// The engine started again closes every item, and the turn it reads again from the records still holds the queue to
// check and merge: the check under way as it started goes on to its merge, and the work that waits for the turn checks
// after it. Fails where the start's closing holds the merge back or hands the turn to the work that waits for it.
#[test]
fn a_check_that_finished_after_a_start_goes_on_to_its_merge_before_the_next_work_checks() {
    let (mut h, works, _) = due(2);
    let (a, b) = (works[0], works[1]);
    h.reopen();
    assert!(h.d().scope().is_empty());
    assert_eq!(finishes(&mut h, a, "verdict"), [(a, "land".to_string(), 1)]);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
}

#[test]
fn a_paused_work_that_waits_for_the_turn_is_passed_over_and_keeps_its_place() {
    let (mut h, works, _) = due(3);
    let (a, b, c) = (works[0], works[1], works[2]);
    pauses(&mut h, b);
    finishes(&mut h, a, "verdict");
    // The turn goes to the work after the paused one.
    assert_eq!(finishes(&mut h, a, "merged"), [(c, "check".to_string(), 1)]);
    // Let on again, the paused one waits for the work that has the turn, as one that came to want it before.
    assert_eq!(begun(&h.let_on(b)), []);
    assert_eq!(kept_from(&h, b), Some(c));
    finishes(&mut h, c, "verdict");
    assert_eq!(finishes(&mut h, c, "merged"), [(b, "check".to_string(), 1)]);
}

#[test]
fn a_work_paused_before_its_check_ended_lets_the_next_begin_and_waits_behind_those_that_wanted_it_before_its_pause() {
    let (mut h, works, _) = due(3);
    let (a, b, c) = (works[0], works[1], works[2]);
    // Its round under way goes on, and what it hands in is taken; its own pause then lets go of the turn.
    pauses(&mut h, a);
    assert_eq!(finishes(&mut h, a, "verdict"), [(b, "check".to_string(), 1)]);
    // Let on, it waits behind the work that began, and the one that wanted the turn before its pause comes before it.
    assert_eq!(begun(&h.let_on(a)), []);
    assert_eq!(kept_from(&h, a), Some(b));
    finishes(&mut h, b, "verdict");
    assert_eq!(finishes(&mut h, b, "merged"), [(c, "check".to_string(), 1)]);
    finishes(&mut h, c, "verdict");
    assert_eq!(finishes(&mut h, c, "merged"), [(a, "land".to_string(), 1)]);
}

#[test]
fn a_driver_opened_on_the_store_again_gives_the_same_work_the_turn() {
    let (mut h, works, _) = due(3);
    let (a, b, c) = (works[0], works[1], works[2]);
    let wanted = Time(h.clock);
    let todos = h.restart();
    // Nothing of the works that wait is begun, and the holder's round under way is given again.
    assert!(
        (todos.iter()).all(|todo| todo.work == a),
        "only the holder's round is given: {todos:?}"
    );
    assert_eq!(h.d().held(a), None);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(kept_from(&h, c), Some(a));
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
    finishes(&mut h, a, "verdict");
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
    // And again between the two that are left.
    h.restart();
    assert_eq!(kept_from(&h, c), Some(b));
    assert_eq!(h.d().held(b), None);
}

// The stretches a work held the turn are kept as it ends, so that a work that waited behind it still draws that wait
// where the flow the holder ended on is no longer installed and its turn can no longer be worked out. Here the second
// work waited, after its writer ran, for the first to merge; another version of the flow is installed after.
#[test]
fn a_work_that_waited_for_a_work_that_ended_still_draws_the_wait_once_another_version_is_installed() {
    let mut h = H::with_slots(vec![turning_of(true, "Check main.")], 8);
    h.checking_held = true;
    let (_, a) = h.add_let_on(new_item("a", &[], "turning"));
    let (_, b) = h.add_let_on(new_item("b", &[], "turning"));
    let todos = h.outside("main", "Main is at 1.");
    assert_eq!(
        begun(&todos),
        [(a, "write".to_string(), 1), (b, "write".to_string(), 1)]
    );
    assert_eq!(finishes(&mut h, a, "text"), [(a, "check".to_string(), 1)]);
    let a_began = Time(h.clock);
    assert_eq!(finishes(&mut h, b, "text"), []);
    assert_eq!(kept_from(&h, b), Some(a));
    let b_waited = Time(h.clock);
    finishes(&mut h, a, "verdict");
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
    let a_ended = Time(h.clock);
    let held = work::TurnSpan {
        from: a_began,
        until: Some(a_ended),
        stand: work::Stand::Holds,
        first: false,
        leads_since: None,
    };
    let kept = h.d().work(a).expect("the work is there").work.kept_time.clone();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].turn, Some(vec![held]));
    // The bar of the work that waited: from the end of its writer's round to the end of the other's merge.
    let waited = |h: &H| -> Vec<(Time, Time)> {
        let driver = h.d();
        let kept = driver.work(b).expect("the work is there");
        let turns: Vec<(WorkNumber, Vec<work::TurnSpan>)> = (driver.turn_spans().into_iter())
            .map(|(_, work, spans)| (work, spans))
            .collect();
        let stretches = driver::time::stretches(
            &kept,
            driver.retired_spans(),
            driver.stop_spans(),
            &driver.outside_spans(),
            driver::time::lent(&turns),
            Time(h.clock),
        );
        (stretches.iter())
            .filter(|s| s.went == work::Went::Turn)
            .map(|s| (s.from, s.until))
            .collect()
    };
    assert_eq!(waited(&h), [(b_waited, a_ended)]);
    // Another version is installed: the work that held the turn stays on the one it ended on, which is no longer
    // installed, and what it kept still says that it held the turn.
    h.install(vec![turning_of(true, "Check main again.")]);
    assert!(!h.d().work(a).expect("the work is there").on.installed());
    assert!(h.d().work(b).expect("the work is there").on.installed());
    assert_eq!(
        h.d().work(a).expect("the work is there").work.kept_time[0].turn,
        Some(vec![held])
    );
    assert_eq!(waited(&h), [(b_waited, a_ended)]);
}

/// The stretches of the work's bar from this time on in which no round ran, each by when it began and ended and what it
/// went to, drawn as the work's driver reads the stretches of its project's works: as a work that ended keeps its time
/// (`live` not said) or as a work going on is drawn up to now (`live`).
fn waits_from(h: &H, number: WorkNumber, from: Time, live: bool) -> Vec<(Time, Time, work::Went)> {
    let driver = h.d();
    let kept = driver.work(number).expect("the work is there");
    let turns: Vec<(WorkNumber, Vec<work::TurnSpan>)> = (driver.turn_spans().into_iter())
        .filter(|(project, _, _)| *project == kept.item.project)
        .map(|(_, work, spans)| (work, spans))
        .collect();
    let now = Time(h.clock + 1000);
    let stretches = if live {
        driver::time::stretches_to(
            &kept,
            driver.retired_spans(),
            driver.stop_spans(),
            &driver.outside_spans(),
            driver::time::lent(&turns),
            now,
            Some(now),
            &mut driver::time::Decided::default(),
        )
    } else {
        driver::time::stretches(
            &kept,
            driver.retired_spans(),
            driver.stop_spans(),
            &driver.outside_spans(),
            driver::time::lent(&turns),
            now,
        )
    };
    (stretches.iter())
        .filter(|s| s.from >= from && !matches!(s.went, work::Went::Model | work::Went::Tools))
        .map(|s| (s.from, s.until, s.went))
        .collect()
}

/// Each stretch the work held or wanted the turn, as the driver gives them to the bars of the project's works.
fn turn_spans_of(h: &H, number: WorkNumber) -> Vec<work::TurnSpan> {
    (h.d().turn_spans().into_iter())
        .find(|(_, work, _)| *work == number)
        .map(|(_, _, spans)| spans)
        .expect("the work has stretches")
}

// A work's own pause, set by the engine and lifted by the owner while it waits for the turn, does not break the time it
// has wanted it: the walk says the same holder and the same time before the pause and after it and after the driver is
// opened again, the bar draws the wait for the turn, the wait on the owner the engine's pause is, and the wait for the
// turn again, and the work, the first to want it of those waiting, begins once the holder has merged. Reference: the
// document of `turn.rs` of the driver and decision `a-project-checks-and-merges-a-lot-at-a-time`, which say a pause
// passes a work over and does not take its place. Fails where the pause breaks the stretch and the work waits since it
// was let on again, or the bar draws either end of the pause as anything but the wait for the turn.
#[test]
fn a_work_whose_own_pause_is_set_and_lifted_while_it_waits_for_the_turn_keeps_since_when_it_wanted_it() {
    let (mut h, works, _) = due(3);
    let (a, b, c) = (works[0], works[1], works[2]);
    let wanted = Time(h.clock);
    pauses(&mut h, b);
    let paused_at = Time(h.clock);
    assert!(matches!(h.decision(b), Decision::Paused { .. }));
    // The work that came to want the turn together with it, and has the higher number, does not have it: the holder's.
    assert_eq!(h.decision(c), waits_for_the_turn("check", a, wanted));
    h.let_on(b);
    let let_on_at = Time(h.clock);
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
    h.restart();
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, wanted));
    finishes(&mut h, a, "verdict");
    assert_eq!(finishes(&mut h, a, "merged"), [(b, "check".to_string(), 1)]);
    let began = Time(h.clock);
    for live in [false, true] {
        assert_eq!(
            waits_from(&h, b, wanted, live),
            [
                (wanted, paused_at, work::Went::Turn),
                (paused_at, let_on_at, work::Went::Owner),
                (let_on_at, began, work::Went::Turn),
            ],
            "live: {live}"
        );
    }
    // The stretch of wanting the turn is in three pieces, the pause in the middle one, each from the same time.
    let wants = |from, until, passed_over| work::TurnSpan {
        from,
        until,
        stand: work::Stand::Wants {
            since: wanted,
            passed_over,
        },
        first: false,
        leads_since: None,
    };
    assert_eq!(
        turn_spans_of(&h, b).into_iter().take(3).collect::<Vec<_>>(),
        [
            wants(wanted, Some(paused_at), false),
            wants(paused_at, Some(let_on_at), true),
            wants(let_on_at, Some(began), false),
        ]
    );
}

// A work that let go of the turn because its own pause held it as its check ended wants it from that time, and the
// pause set and lifted does not move it: let on again, it waits at the merge for the work that began its check since the
// time its own check ended. Reference: the document of `turn.rs` of the driver (a pause passes a work over and keeps the
// place it has wanted the turn from). Fails where the time is that of the pause lifted, which is later.
#[test]
fn a_work_that_let_go_of_the_turn_as_its_pause_held_it_waits_for_it_since_it_let_go() {
    let (mut h, works, _) = due(3);
    let (a, b, c) = (works[0], works[1], works[2]);
    pauses(&mut h, a);
    assert_eq!(finishes(&mut h, a, "verdict"), [(b, "check".to_string(), 1)]);
    let let_go = Time(h.clock);
    h.let_on(a);
    assert_eq!(h.decision(a), waits_for_the_turn("land", b, let_go));
    // The work that came to want the turn before it let go is before it, and the first waits for the turn of the second.
    assert_eq!(kept_from(&h, c), Some(b));
    h.restart();
    assert_eq!(h.decision(a), waits_for_the_turn("land", b, let_go));
}

// A work cancelled while it waits for the turn, or while it holds it, stands at it no more: none of its stretches is left
// open, which the bars of the project's other works read as a work that wants or holds it for ever, and the next to want
// it begins. Reference: decision `a-project-checks-and-merges-a-lot-at-a-time` (a work holds the turn while its walk
// stays at the cells that take it, and the next is the one that came to want it first). Fails where a stretch of an
// ended work is left open.
#[test]
fn a_work_cancelled_while_it_wants_or_holds_the_turn_leaves_no_stretch_of_it_open() {
    let (mut h, works, _) = due(3);
    let (a, b, c) = (works[0], works[1], works[2]);
    let wanted = Time(h.clock);
    // The work next in line is cancelled: the third waits for the holder from the same time.
    h.on(b, Event::Cancelled { why: None });
    let b_ended = Time(h.clock);
    let spans = turn_spans_of(&h, b);
    assert!(!spans.is_empty());
    assert_eq!(spans.last().map(|span| span.until), Some(Some(b_ended)), "{spans:?}");
    assert_eq!(h.decision(c), waits_for_the_turn("check", a, wanted));
    // The holder is cancelled with its round under way: the third begins its check, as the one next to want the turn.
    let todos = h.on(a, Event::Cancelled { why: None });
    let a_ended = Time(h.clock);
    assert_eq!(begun(&todos), [(c, "check".to_string(), 1)]);
    let spans = turn_spans_of(&h, a);
    assert!(
        spans.iter().all(|span| span.until.is_some()),
        "a stretch of the work that ended is left open: {spans:?}"
    );
    assert_eq!(spans.last().map(|span| span.until), Some(Some(a_ended)), "{spans:?}");
    assert_eq!(h.d().held(c), None);
    // And once the driver is opened again, the same.
    h.restart();
    assert!(
        turn_spans_of(&h, a)
            .iter()
            .chain(&turn_spans_of(&h, b))
            .all(|span| span.until.is_some())
    );
    assert_eq!(h.d().held(c), None);
}

// The work that has the turn though it has begun no round, as it waits for a slot, is not drawn as one that waits for the
// turn: its own bar says the slot, and its wait is not the wait for its own turn. And a work that waits so, and is
// paused, passes the turn to the one that came to want it next, which waits for the slot, and takes it back once it is
// let on, the one that came to want it after waiting for its turn since it came to want it. Reference: decision
// `slots-in-the-scheduler` (the walk says a wait for a slot) and the document of `turn.rs` of the driver. Fails where
// the bar of the first to want the turn draws it as a wait for the turn, or the work that comes after it does not give
// way and take its place again.
#[test]
fn the_work_that_has_the_turn_and_waits_for_a_slot_draws_the_slot_and_passes_the_turn_on_while_it_is_paused() {
    // The writer is an act of the engine, which takes no slot: both come to the check with a round of it run, and the
    // project's one slot is taken by the writer of a plain work of the project, which takes no turn, so that a bar can
    // be drawn for each.
    let mut h = H::with_slots(vec![turning_built(true, "Check main.", false, true), plain()], 1);
    h.checking_held = true;
    let (_, c) = h.add_let_on(new_item("c", &[], "plain"));
    let (_, a) = h.add_let_on(new_item("a", &[], "turning"));
    let (_, b) = h.add_let_on(new_item("b", &[], "turning"));
    assert_eq!(h.round(c).1, "write");
    begun(&h.outside("main", "Main is at 1."));
    assert_eq!(finishes(&mut h, a, "text"), []);
    let a_came = Time(h.clock);
    assert_eq!(finishes(&mut h, b, "text"), []);
    let b_came = Time(h.clock);
    let waits_for_a_slot = Decision::Wait {
        at: "check".into(),
        on: vec![Waited::Slot],
    };
    assert_eq!(h.decision(a), waits_for_a_slot);
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, b_came));
    let now = Time(h.clock + 1000);
    assert_eq!(waits_from(&h, a, a_came, true), [(a_came, now, work::Went::Slot)]);
    assert_eq!(waits_from(&h, b, b_came, true), [(b_came, now, work::Went::Turn)]);
    // The first is paused: the second has the turn, and waits for a slot.
    pauses(&mut h, a);
    assert!(matches!(h.decision(a), Decision::Paused { .. }));
    assert_eq!(h.decision(b), waits_for_a_slot);
    // Let on, the first has it again, as the one that wanted it first, and the second waits for its turn since it came to
    // want it, which the first's pause did not change.
    h.let_on(a);
    assert_eq!(h.decision(a), waits_for_a_slot);
    assert_eq!(h.decision(b), waits_for_the_turn("check", a, b_came));
}

/// What [`turns_taken`] gives: each work as it ended, the rounds and calls given, answered and undone, what the stops
/// came to, how many calls of the store each step made where nothing cut it, and the steps whose store was cut.
type TurnsTaken = (
    Vec<(String, Decision)>,
    [BTreeSet<String>; 3],
    Stops,
    Vec<usize>,
    BTreeSet<usize>,
);

/// How two works of the flow that takes the turn ended, both let on and due to check at once, the first checking and
/// merging while the second waits for the turn, then the second, the store cut short as `cut` says at its `n`th call of
/// each step once both are due: each work with all that is kept of it, each entry with the time it was added
/// ([`as_kept_by_time`]), the turn's stretches among it, and what it does next; every round and call given and
/// answered; what the stops came to; how many calls of the store each step made where nothing cut it; and the steps
/// whose store was cut. Each step answers the first of what is given to be done. The harness checks after every call
/// where nothing cuts the store, and otherwise only as a driver is opened anew and at the end.
fn turns_taken(cut: Option<(Cut, usize)>) -> TurnsTaken {
    let mut h = H::with_slots(vec![turning()], 8);
    h.checking_held = true;
    h.checking = cut.is_none();
    let works: Vec<WorkNumber> = (0..2)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "turning")).1)
        .collect();
    h.outside("main", "Main is at 1.");
    let mut stops = Stops::default();
    let (mut calls, mut steps_cut) = (Vec::new(), BTreeSet::new());
    for s in 0.. {
        let Some(todo) = sorted(&h.outstanding).into_iter().next() else {
            break;
        };
        assert!(s < 20, "the two works do not merge");
        let event = match todo.effect {
            Effect::Round { run, cell, .. } => {
                let flow = h.d().work(todo.work).expect("the work is there").flow;
                Event::Returned {
                    run,
                    came: proper(flow, cell.as_str()),
                    spent: spent(s),
                }
            }
            Effect::Release { .. } => Event::Released,
            other => panic!("nothing else is given here: {other:?}"),
        };
        let at = Time(START + 1_000_000 + s * 1000);
        match perform_cut(&mut h, at, &Act::On(todo.work, event), &mut stops, cut) {
            Some(made) => calls.push(made),
            None => {
                steps_cut.insert(s as usize);
            }
        }
    }
    h.check();
    let ended = (works.iter())
        .map(|work| {
            let kept = h.d().work(*work).expect("the work is there");
            (as_kept_by_time(kept.work), h.decision(*work))
        })
        .collect();
    let given = [h.ever.clone(), h.answered.clone(), h.undone.clone()];
    (ended, given, stops, calls, steps_cut)
}

// The engine may stop at any step and goes on from the records (principle effects-known-as-done), and a stop gives the
// turn to no other work (the document of `keeps_turn` in the deciding code: a restart pauses the works going on in a
// batch, which holds no other work up). Two works take the turn one after the other with no stop; then again, for each
// `n` up to the most calls of the store a step makes, once with the store failing at the `n`th call of every step that
// makes that many, and once with the process stopping right after it; each time the driver is opened anew and the owner
// lets on at once the works it paused. Each ends as the one with no stop: the same records, each entry at the same
// time, the same stretches of the turn, both merged, and the same rounds given and answered, each once. Fails where a
// stop lets the holder go and the other work checks first, or splits a stretch of the turn.
#[test]
fn two_works_take_the_turn_alike_whichever_call_of_the_store_stops_the_driver() {
    let (expected, given, _, calls, _) = turns_taken(None);
    let merged = Decision::Ended(End::Merged);
    assert_eq!(
        expected
            .iter()
            .map(|(_, decision)| decision.clone())
            .collect::<Vec<_>>(),
        [merged.clone(), merged]
    );
    let most = calls.iter().copied().max().unwrap_or_default();
    assert!(most > 1, "no step makes more than one call of the store: {calls:?}");
    let mut seen = Stops::default();
    for n in 1..=most {
        let making: BTreeSet<usize> = (calls.iter().enumerate())
            .filter(|(_, made)| **made >= n)
            .map(|(s, _)| s)
            .collect();
        for cut in [Cut::Fails, Cut::Dies] {
            let (ended, again, stops, _, steps_cut) = turns_taken(Some((cut, n)));
            assert_eq!(
                steps_cut, making,
                "cut as {cut:?} at the call {n} of each step, other steps were cut than make that many calls"
            );
            assert_eq!(
                ended, expected,
                "the works cut as {cut:?} at the call {n} of each step ended otherwise"
            );
            assert_eq!(
                again, given,
                "cut as {cut:?} at the call {n} of each step, other rounds were given"
            );
            seen.kept += stops.kept;
            seen.not_kept += stops.not_kept;
            seen.deaths += stops.deaths;
        }
    }
    assert!(
        seen.kept > 0 && seen.not_kept > 0 && seen.deaths > 0,
        "a kind of stop never occurred: {seen:?}"
    );
}
