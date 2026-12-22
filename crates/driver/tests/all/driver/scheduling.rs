//! The driver as the scheduler: a work goes on once an open item of the running scope reaches it; no more rounds of
//! agents of a project's works go on at once than the project has slots, a work taking a slot of its own project and no
//! project's works waiting for another's, a work whose round ends keeping its slot for its next round, and a slot of a
//! project that comes free going first to the project's works that have begun and then to those that wait for one, in
//! the engine's order, which a move among the items an item depends on changes; a work that has begun keeping its slot
//! while it waits for a tool, its review, the owner's answer or its merge, or while the engine's pause holds it, until
//! it ends, its item stops running or it waits for items, the slots held being read back as the driver opens, and the
//! engine's pause lifted by a let-on alone, never by an open of the scope; a deliver item takes none, and a project of
//! no slots runs only the cells that take none; the slots the owner sets of a project take effect at once, those added
//! given away as they are and none begun while more are under way than the project's slots allow; a close of the scope
//! or a hold, which let the round under way end and then take the work's slot back, each writing whether the item runs
//! into the works it changes alone, the architect changing the scope never, and an answer to a work held back running
//! no cell; and the time a work keeps, which has its hold and its time outside the scope as kinds of its own.

use std::collections::BTreeMap;

use decide::Holder;
use driver::{Asked, NewItem, Slots};
use store::Storage;
use store::standing::{Hold, ItemStanding};
use store::{ItemChange, Place};

use super::happened::{asking, question};
use super::*;

/// A second project, beside the tests' own ([`PROJECT`]).
const OTHER: &str = "other";

/// The slots of the tests' project, as the driver says them.
fn slots(h: &H) -> Slots {
    h.d().slots()[PROJECT]
}

/// The item, of this project.
fn of_project(project: &str, item: NewItem) -> NewItem {
    NewItem {
        project: project.to_string(),
        ..item
    }
}

/// A work waits at the writer for a slot.
fn waits_for_a_slot() -> Decision {
    Decision::Wait {
        at: "write".into(),
        on: vec![Waited::Slot],
    }
}

/// The writer's round of the work asks for a tool; gives the call.
fn asks_a_tool(h: &mut H, work: WorkNumber) -> HaltId {
    let todos = h.returns(work, Came::asks(vec![tool("ci")]));
    (todos.iter())
        .find_map(|todo| match &todo.effect {
            Effect::Halt { halt: call, .. } if todo.work == work => Some(*call),
            _ => None,
        })
        .expect("the tool is called")
}

// Stop can leave several calls of a work in progress after it gives its slot back. Between measurement slices
// an open call can instead be waiting for Start. Only the former would lose work if the engine exited.
#[test]
fn the_last_running_call_counts_once_even_after_close() {
    use driver::{Along, Under};
    let mut h = H::with_slots(flows(), 1);
    let (_, work) = h.add(new_item("tests", &[], "plain"));
    h.let_on(work);
    let todos = h.returns(work, Came::asks(vec![tool("ci"), tool("ci")]));
    let calls: Vec<_> = todos
        .iter()
        .filter_map(|todo| match &todo.effect {
            Effect::Halt { halt, .. } => Some(Under::Call(*halt)),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(h.d().items_in_flight(), 1);
    h.close_all();
    assert_eq!(slots(&h).taken, 0);
    assert_eq!(h.d().items_in_flight(), 1);
    h.dm().along(work, calls[0], Some(Along::WaitingForResume));
    assert_eq!(h.d().items_in_flight(), 1);
    h.dm().along(work, calls[1], Some(Along::WaitingForResume));
    assert_eq!(h.d().items_in_flight(), 0);
    h.dm().along(work, calls[1], None);
    assert_eq!(h.d().items_in_flight(), 1);
}

// A fork can run while the item's own work is stopped. A result from before starts were recorded ends no fork.
#[test]
fn an_open_fork_counts_even_with_the_scope_closed() {
    let mut h = H::with_slots(vec![plain(), asking()], 1);
    let (_, work) = h.add_let_on(new_item("test", &[], "asking"));
    let (run, _, round, _) = h.round(work);
    asks_the_owner(&mut h, work);
    h.close_all();
    let end = || Event::Forked {
        run,
        round,
        took: work::Took::NOTHING,
    };
    h.on(work, end());
    assert_eq!(h.d().items_in_flight(), 0);
    h.on(
        work,
        Event::ForkBegan {
            run,
            round,
            n: 2,
            reading: None,
        },
    );
    assert_eq!(h.d().items_in_flight(), 1);
    h.on(work, end());
    assert_eq!(h.d().items_in_flight(), 0);
}

#[test]
fn a_work_is_added_paused_and_begins_once_the_owner_lets_it_on() {
    let mut h = H::with_slots(flows(), 2);
    let (_, going) = h.add(new_item("going", &[], "plain"));
    assert_eq!(rounds(&h.d().pending()), []);
    // Nothing runs its first cell until the owner starts it, as the owner's letting it on does: no round is held back.
    assert_eq!(h.d().held(going), None);
    assert_eq!(rounds(&h.let_on(going)), [(going, "write".to_string(), 1)]);
    assert_eq!(rounds(&h.d().pending()), [(going, "write".to_string(), 1)]);
    let (_, held) = h.add(new_item("held", &[], "plain"));
    // Not started by the owner, it has nothing new to run its first cell.
    assert!(
        matches!(h.decision(held), Decision::Stalled { .. }),
        "{:?}",
        h.decision(held)
    );
    assert_eq!(h.d().held(held), None);
    assert_eq!(rounds(&h.let_on(held)), [(held, "write".to_string(), 1)]);
}

#[test]
fn a_work_let_on_still_waits_for_the_items_its_item_depends_on() {
    let mut h = H::with_slots(flows(), 2);
    let (a, first) = h.add(new_item("a", &[], "short"));
    let (_, b) = h.add_let_on(new_item("b", &[a], "short"));
    assert_eq!(h.decision(b), waits_for_dependencies("draft"));
    // The item it depends on, which opening it brought into the running scope, begins.
    assert_eq!(rounds(&h.d().pending()), [(first, "draft".to_string(), 1)]);
}

#[test]
fn no_more_rounds_of_agents_go_on_than_there_are_slots_and_the_others_wait_for_one() {
    let mut h = H::with_slots(flows(), 2);
    let works: Vec<WorkNumber> = (0..3)
        .map(|i| h.add_let_on(new_item(&format!("{i}"), &[], "plain")).1)
        .collect();
    assert_eq!(
        rounds(&h.d().pending()),
        [(works[0], "write".to_string(), 1), (works[1], "write".to_string(), 1)]
    );
    assert_eq!(h.decision(works[2]), waits_for_a_slot());
    assert_eq!(h.d().held(works[2]), Some(Holder::Slot));
    assert_eq!(slots(&h), Slots { slots: 2, taken: 2 });
    // The first writer's round rests at a call: the work keeps its slot as its tool runs, and the third still waits.
    let call = asks_a_tool(&mut h, works[0]);
    assert_eq!(h.decision(works[2]), waits_for_a_slot());
    assert_eq!(slots(&h).taken, 2);
    // Its tool done, it hands in and merges, holding its slot to its end, which gives the slot to the third.
    h.answer(works[0], call);
    h.hands_in(works[0], &[("text", None)]);
    assert_eq!(h.decision(works[2]), waits_for_a_slot(), "the merge holds the slot");
    let todos = h.hands_in(works[0], &[("merged", None)]);
    assert_eq!(rounds(&h.released(todos)), [(works[2], "write".to_string(), 1)]);
    assert_eq!(slots(&h).taken, 2);
}

#[test]
fn a_work_whose_round_ends_keeps_its_slot_for_the_round_it_begins_next() {
    let mut h = H::with_slots(flows(), 1);
    let (_, first) = h.add_let_on(new_item("first", &[], "plain"));
    let (_, second) = h.add_let_on(new_item("second", &[], "plain"));
    // The first work's round rests at a call: it keeps its slot, and the second waits; its tool done, it goes on.
    let call = asks_a_tool(&mut h, first);
    assert_eq!(h.decision(second), waits_for_a_slot());
    h.answer(first, call);
    assert_eq!(h.round(first).1, "write");
    // What it hands in is sent back, and its next round begins at once in the slot it held, while the second waits.
    let todos = h.returns(first, hands_in(&[("merged", None)]));
    assert_eq!(rounds(&todos), [(first, "write".to_string(), 2)]);
    assert_eq!(h.d().held(second), Some(Holder::Slot));
}

/// With one slot, three works of the tests' project, by the order of their items: the first holds the slot with its
/// round under way; the second has not begun and waits for a slot; the third has begun, gave its slot back while its
/// item was closed, and waits for one again. The slot was the second of two until the third gave it back, then the
/// project's slots were made one. Gives the three works.
fn one_begun_and_one_not_waiting_for_a_slot(h: &mut H) -> (WorkNumber, WorkNumber, WorkNumber) {
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let (_, two) = h.add(new_item("two", &[], "plain"));
    let (third, three) = h.add_let_on(new_item("three", &[], "plain"));
    assert_eq!(h.round(three).1, "write");
    // The third's round rests at a call; closed, it gives back its slot, which is then taken away.
    let call = asks_a_tool(h, three);
    h.close(third);
    assert_eq!(slots(h), Slots { slots: 2, taken: 1 });
    h.set_slots(1);
    h.answer(three, call);
    // Opened again, it waits for a slot; and the second, let on, waits for one too.
    h.open(third);
    h.let_on(two);
    assert_eq!(h.d().held(three), Some(Holder::Slot));
    assert_eq!(h.decision(two), waits_for_a_slot());
    assert_eq!(slots(h), Slots { slots: 1, taken: 1 });
    (one, two, three)
}

#[test]
fn a_slot_that_comes_free_goes_to_a_work_that_has_begun_before_one_that_has_not() {
    let mut h = H::with_slots(flows(), 2);
    let (one, two, three) = one_begun_and_one_not_waiting_for_a_slot(&mut h);
    // The first work hands in and merges, holding its slot to its end.
    assert_eq!(
        rounds(&h.hands_in(one, &[("text", None)])),
        [(one, "merge".to_string(), 1)]
    );
    assert_eq!(h.d().held(three), Some(Holder::Slot));
    // The slot it frees goes to the third, which has begun, before the second, which has not, though it comes first.
    let todos = h.hands_in(one, &[("merged", None)]);
    assert_eq!(rounds(&h.released(todos)), [(three, "write".to_string(), 1)]);
    assert_eq!(h.decision(two), waits_for_a_slot());
}

#[test]
fn slots_added_go_at_once_to_the_works_that_wait_for_one_in_the_engines_order() {
    let mut h = H::with_slots(flows(), 2);
    // The second work has not begun; the third has; both wait for a slot, the first holding the one there is.
    let (_, two, three) = one_begun_and_one_not_waiting_for_a_slot(&mut h);
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    // A second slot goes at once to the third, which has begun, before the second; a third slot to the second.
    assert_eq!(rounds(&h.set_slots(2)), [(three, "write".to_string(), 1)]);
    assert_eq!(h.decision(two), waits_for_a_slot());
    assert_eq!(rounds(&h.set_slots(3)), [(two, "write".to_string(), 1)]);
    assert_eq!(slots(&h), Slots { slots: 3, taken: 3 });
    // Set as they stand, they change nothing, and the store is not asked.
    h.arm(Plan::Never);
    assert_eq!(h.set_slots(3), []);
    assert_eq!(h.ops(), []);
}

// The slots of each project are kept as the driver is opened with them and each time the owner sets them, and again as
// they stand no more than the engine's own store is asked: what the rounds taken are read against, and what no step
// reads. A driver opened with the slots the store last kept of a project keeps none more of it; one opened with others,
// as the owner changed them while it was stopped, keeps those. Fails where the slots are kept more than once as they
// stand, not at all where they are set, or not at an opening.
#[test]
fn the_slots_are_kept_as_the_driver_opens_with_them_and_each_time_they_are_set_and_not_again_as_they_stand() {
    let mut h = H::with_slots(flows(), 2);
    let kept = |h: &H| -> Vec<(usize, u64)> {
        (h.d().slots_history().iter())
            .inspect(|record| assert_eq!(record.project.as_deref(), Some(PROJECT)))
            .map(|record| (record.slots, record.at.0))
            .collect()
    };
    let begun = kept(&h);
    assert_eq!(
        begun.iter().map(|k| k.0).collect::<Vec<_>>(),
        [2],
        "the slots it opened with"
    );
    // Set as they stand, nothing is kept again; set to others, they are kept at the time they were set.
    h.set_slots(2);
    assert_eq!(kept(&h), begun);
    h.set_slots(5);
    let set = kept(&h);
    assert_eq!(set.iter().map(|k| k.0).collect::<Vec<_>>(), [2, 5]);
    assert!(set[1].1 > set[0].1, "kept at the time they were set: {set:?}");
    assert_eq!(
        h.reader.slots_set().expect("the slots are read").len(),
        2,
        "the store holds what the driver says"
    );
    // Opened again with the slots last kept, it keeps none more; with others, it keeps them.
    h.restart();
    assert_eq!(kept(&h), set);
    h.slots.insert(PROJECT.to_string(), 3);
    h.restart();
    assert_eq!(
        kept(&h).iter().map(|k| k.0).collect::<Vec<_>>(),
        [2, 5, 3],
        "the slots the owner changed while the engine was stopped"
    );
}

// The invariant the time a work waited for a slot is read by: no work waits for a slot while one is free (module
// `driver`). A work is let on while the one slot is taken, and from then until the first work ends the walk, asked in a
// room with every slot free, says it would begin a round (`Decision::Run`), which the driver has not begun; once the
// slot is free the round begins at once. Fails where a free slot is left to a work that waits for one.
#[test]
fn no_work_waits_for_a_slot_while_one_is_free_which_is_what_a_wait_for_a_slot_is_read_by() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    // The one slot is taken by the first work's round: the second would run its writer, and does not.
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    let kept = h.d().work(two).expect("the work is there");
    let would = decide::decide_in(&kept.flow.flow, &kept.work.records, decide::Room::FREE);
    assert!(matches!(would, Decision::Run { .. }), "{would:?}");
    // The first work hands in and merges, holding its slot to its end, and the slot goes to the second at once.
    h.returns(one, hands_in(&[("text", None)]));
    assert_eq!(h.d().held(two), Some(Holder::Slot), "the merge holds the slot");
    let todos = h.hands_in(one, &[("merged", None)]);
    let todos = h.released(todos);
    assert!(
        rounds(&todos).contains(&(two, "write".to_string(), 1)),
        "the freed slot goes to the work that waited for it: {todos:?}"
    );
    assert_eq!(h.d().held(two), None);
}

// What a work's time went to, read as it stands: from when the work was let on, with the one slot held by the other
// work, its tool's time and its merge among it, to when its first round began, the work waited for a slot. Fails where
// the wait for a slot is read as anything else, or the other work's tool or merge is read as a wait of this one's.
#[test]
fn the_time_a_work_waited_for_a_slot_is_what_its_time_went_to_as_a_wait_for_one() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    let waited = Time(h.clock);
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    let call = asks_a_tool(&mut h, one);
    h.answer(one, call);
    h.hands_in(one, &[("text", None)]);
    h.hands_in(one, &[("merged", None)]);
    let began = Time(h.clock);
    assert_eq!(
        h.round(two).1,
        "write",
        "the slot the other work freed as it ended goes to the second"
    );
    let d = h.d();
    let kept = d.work(two).expect("the work is there");
    let stretches = driver::time::stretches(
        &kept,
        d.retired_spans(),
        d.stop_spans(),
        &d.outside_spans(),
        Vec::new(),
        Time(h.clock),
    );
    let of = |went: work::Went| -> Vec<(Time, Time)> {
        (stretches.iter())
            .filter(|s| s.went == went)
            .map(|s| (s.from, s.until))
            .collect()
    };
    assert_eq!(of(work::Went::Slot), [(waited, began)]);
}

// A pause of everything that stood as the installation kept one before the pauses of works were kept alone ends as the
// driver opens, and the stretch it held ends in the driver's memory as in the store: the work that waited for a slot is
// drawn paused from when the old pause was set until the driver opens and the owner opens what the start closed, and
// waiting for the slot from then. Fails where the stretch stays open in memory, which draws the wait for the slot after
// the opening as a pause, and where the stretch the old pause held is not read, which draws the time before the opening
// as a wait for the slot.
#[test]
fn a_work_waiting_for_a_slot_as_a_standing_pause_of_everything_ends_at_the_opening_is_drawn_paused_only_until_then() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let call = asks_a_tool(&mut h, one);
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    let waited = Time(h.clock);
    assert_eq!(
        h.d().held(two),
        Some(Holder::Slot),
        "the first work keeps its slot as its tool runs"
    );
    // The installation kept a pause of everything, set now, which stands as the engine starts again.
    let set = h.now();
    h.keep_retired_pause(true, Pauser::Person, set.0);
    h.now();
    h.reopen();
    h.open_what_the_start_closed();
    let let_on = Time(h.clock);
    assert_eq!(
        h.d().held(two),
        Some(Holder::Slot),
        "the first work, which has begun, takes the slot first"
    );
    h.now();
    h.answer(one, call);
    h.hands_in(one, &[("text", None)]);
    h.hands_in(one, &[("merged", None)]);
    let began = Time(h.clock);
    assert_eq!(
        h.round(two).1,
        "write",
        "the slot the other work freed as it ended goes to the second"
    );
    let d = h.d();
    let kept = d.work(two).expect("the work is there");
    let stretches = driver::time::stretches(
        &kept,
        d.retired_spans(),
        d.stop_spans(),
        &d.outside_spans(),
        Vec::new(),
        Time(h.clock),
    );
    // What the work went to, in order, where one thing follows the other without a break counted as one stretch.
    let of = |went: work::Went| -> Vec<(Time, Time)> {
        let mut found: Vec<(Time, Time)> = Vec::new();
        for s in stretches.iter().filter(|s| s.went == went) {
            match found.last_mut() {
                Some(last) if last.1 == s.from => last.1 = s.until,
                _ => found.push((s.from, s.until)),
            }
        }
        found
    };
    assert_eq!(of(work::Went::Slot), [(waited, set), (let_on, began)]);
    assert_eq!(of(work::Went::Paused), [(set, let_on)]);
}

#[test]
fn with_fewer_slots_no_round_under_way_is_stopped_and_none_begins_until_fewer_are_under_way() {
    let mut h = H::with_slots(flows(), 3);
    let works: Vec<WorkNumber> = (0..4)
        .map(|i| h.add_let_on(new_item(&format!("{i}"), &[], "plain")).1)
        .collect();
    let &[a, b, c, d] = works.as_slice() else {
        panic!("four works were added: {works:?}")
    };
    assert_eq!(h.decision(d), waits_for_a_slot());
    // Three rounds go on under one slot: none is stopped, each work keeps its slot, and the driver says three are taken
    // of one.
    assert_eq!(h.set_slots(1), []);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 3 });
    assert_eq!(rounds(&h.d().pending()).len(), 3);
    // One rests at a call and keeps its slot: nothing begins.
    let call = asks_a_tool(&mut h, a);
    assert_eq!(slots(&h).taken, 3);
    assert_eq!(h.decision(d), waits_for_a_slot());
    // What another hands in is sent back, and its next round begins at once in the slot it keeps.
    assert_eq!(
        rounds(&h.returns(b, hands_in(&[("merged", None)]))),
        [(b, "write".to_string(), 2)]
    );
    // Two of them end, and nothing begins while as many works hold a slot as the project has.
    for work in [b, c] {
        h.hands_in(work, &[("text", None)]);
        h.hands_in(work, &[("merged", None)]);
        assert_eq!(h.decision(d), waits_for_a_slot());
    }
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    // The last ends, and the one slot goes to the work that waits.
    h.answer(a, call);
    h.hands_in(a, &[("text", None)]);
    let todos = h.hands_in(a, &[("merged", None)]);
    assert_eq!(rounds(&h.released(todos)), [(d, "write".to_string(), 1)]);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
}

// Reference: the design `the-architect-in-the-flow`, "Slots", and decision slots-in-the-scheduler: each project has its
// own number of slots, and the projects do not compete. A work takes a slot of its own project: with the tests' project's
// one slot taken, its next work waits for one, and a work of another project takes a slot of its own at once. Fails
// where the projects share one count of slots, or a work takes a slot of a project not its own.
#[test]
fn a_work_takes_a_slot_of_its_own_project_and_one_projects_works_full_does_not_hold_anothers() {
    let mut h = H::with_slots_of(
        flows(),
        BTreeMap::from([(PROJECT.to_string(), 1), (OTHER.to_string(), 1)]),
    );
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    assert_eq!(h.round(one).1, "write");
    assert_eq!(h.decision(two), waits_for_a_slot());
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    // The tests' project's one slot is taken: a work of the other project takes the other's, at once.
    let (_, other) = h.add_let_on(of_project(OTHER, new_item("other", &[], "plain")));
    assert_eq!(h.round(other).1, "write");
    assert_eq!(h.d().held(other), None);
    assert_eq!(
        h.d().slots(),
        BTreeMap::from([
            (OTHER.to_string(), Slots { slots: 1, taken: 1 }),
            (PROJECT.to_string(), Slots { slots: 1, taken: 1 }),
        ])
    );
    assert_eq!(h.decision(two), waits_for_a_slot());
}

// A slot of a project that comes free goes to the project's own work that waits for one, though a work of another
// project, which waits for a slot of its own project, comes before it in the engine's order; and slots the owner adds
// to a project go to that project's waiting work alone. Fails where a freed slot goes to the first waiting work of any
// project, or slots added to one project let another's work begin.
#[test]
fn a_slot_of_a_project_that_comes_free_goes_to_its_own_waiting_work_and_none_of_anothers() {
    let mut h = H::with_slots_of(
        flows(),
        BTreeMap::from([(PROJECT.to_string(), 1), (OTHER.to_string(), 1)]),
    );
    // The calls that add the items and let them on are checked after each by other tests, in two projects too, as at a
    // work taking a slot of its own project; here the tool's call and the slots changed are.
    h.checking = false;
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let (_, other) = h.add_let_on(of_project(OTHER, new_item("other", &[], "plain")));
    let (_, other_waits) = h.add_let_on(of_project(OTHER, new_item("other waits", &[], "plain")));
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    h.checking = true;
    assert_eq!(h.round(other).1, "write");
    assert!(
        other_waits < two,
        "the other project's waiting work comes first by number"
    );
    assert_eq!(h.d().held(other_waits), Some(Holder::Slot));
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    // The tests' project's work ends: its slot goes to the project's own waiting work.
    h.hands_in(one, &[("text", None)]);
    h.hands_in(one, &[("merged", None)]);
    assert_eq!(h.round(two).1, "write");
    assert_eq!(h.d().held(other_waits), Some(Holder::Slot));
    // A slot added to the other project goes to its waiting work at once, and to none of the tests' project's.
    h.checking = false;
    let (_, three) = h.add_let_on(new_item("three", &[], "plain"));
    h.checking = true;
    assert_eq!(h.d().held(three), Some(Holder::Slot));
    assert_eq!(
        rounds(&h.set_slots_of(OTHER, 2)),
        [(other_waits, "write".to_string(), 1)]
    );
    assert_eq!(h.d().held(three), Some(Holder::Slot));
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
}

// Reference: the design `the-architect-in-the-flow`, "Slots": a deliver item takes no slot. With the project's one slot
// taken, a deliver item made of no item is delivered as soon as it is let on, its one cell an act of the engine's, and
// the slots taken stay as they were. Fails where the deliver item waits for a slot, or is counted as taking one.
#[test]
fn a_deliver_item_takes_no_slot_of_its_project() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    assert_eq!(h.round(one).1, "write");
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    let (_, delivered) = h.add(new_item("delivered", &[], "deliver"));
    assert_eq!(rounds(&h.let_on(delivered)), [(delivered, "V1".to_string(), 1)]);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
}

/// A flow of one agent's cell that takes no slot (`takes_slot = false`) and ends nothing, as the keeping of a project's
/// items: the owner's start runs it, and so does each request people write after.
fn keeping() -> flow::Compiled {
    let flow = r#"
        name = "keeping"
        order = ["keep"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/notes.toml", "shown = true\n"),
        START_BLOCK,
    ];
    let keep = r#"
        title = "Keep"
        kind = "agent"
        line = "main"
        task = "Keep the notes for what is new."
        takes_slot = false
        watches = ["start", "request"]
        outputs = ["notes"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#;
    compiled(flow, &parts, &[("keep", keep)])
}

// Reference: the design `the-architect-in-the-flow`, the cells L1, P1 and K1, which take no slot, and decision
// `slots-in-the-scheduler`. With the project's one slot taken and a work waiting for it, an agent's cell that says it
// takes no slot begins its round at once, and the slots taken stay as they were; a cell that says nothing waits for
// the slot. Its round finished, its work, whose flow has no cell that ends it, has not ended: it waits at its last
// cell for what runs it, and the next request runs it again, still with no slot free. Fails where the cell waits for a
// slot or is counted as taking one, or where the last cell's finish ends the work.
#[test]
fn an_agents_cell_that_takes_no_slot_runs_with_none_free_and_its_work_goes_on_past_its_last_cells_finish() {
    let mut h = H::with_slots(vec![keeping(), plain()], 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    assert_eq!(h.round(one).1, "write");
    let (_, other) = h.add_let_on(new_item("other", &[], "plain"));
    assert_eq!(h.decision(other), waits_for_a_slot());
    let (_, kept) = h.add_let_on(new_item("kept", &[], "keeping"));
    assert_eq!(h.round(kept).1, "keep");
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    assert_eq!(h.decision(other), waits_for_a_slot());
    h.hands_in(kept, &[("notes", None)]);
    assert!(
        matches!(h.decision(kept), Decision::Wait { ref at, .. } if at.as_str() == "keep"),
        "{:?}",
        h.decision(kept)
    );
    assert_eq!(
        rounds(&h.on(kept, wrote("request", Outsider::Person, None))),
        [(kept, "keep".to_string(), 1)]
    );
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
}

// Reference: decision a-project-may-have-no-slots. A project of 0 slots begins no round of a cell that takes one: its
// work waits for a slot, and is held back by it, while a cell that says it takes none, as the architect's cells do,
// begins its round at once, and no slot is taken. A slot the owner adds then goes to the waiting work. Fails where 0
// slots is read as no bound, or holds back a cell that takes none.
#[test]
fn a_project_of_no_slots_runs_only_the_cells_that_take_none() {
    let mut h = H::with_slots(vec![keeping(), plain()], 0);
    let (_, work) = h.add_let_on(new_item("work", &[], "plain"));
    assert_eq!(h.decision(work), waits_for_a_slot());
    assert_eq!(h.d().held(work), Some(Holder::Slot));
    let (_, kept) = h.add_let_on(new_item("kept", &[], "keeping"));
    assert_eq!(h.round(kept).1, "keep");
    assert_eq!(slots(&h), Slots { slots: 0, taken: 0 });
    assert_eq!(h.decision(work), waits_for_a_slot());
    assert_eq!(rounds(&h.set_slots(1)), [(work, "write".to_string(), 1)]);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
}

/// A flow whose first cell is the engine's own act, which takes no slot: it makes the place the writer, an agent,
/// writes in, once the items the work's item depends on have merged; then the merge.
fn started() -> flow::Compiled {
    let flow = r#"
        name = "started"
        order = ["start", "write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/place.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        DEPENDENCIES_BLOCK,
        RUNNING_BLOCK,
        START_BLOCK,
        READY_TEST,
    ];
    let start = r#"
        title = "Start"
        kind = "engine"
        act = "start"
        watches = ["start"]
        requires = { test = "ready" }
        outputs = ["place"]
    "#;
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["place", "request"]
        outputs = ["text"]

        [kinds]
        place = "last_and_latest"
        request = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["text"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("start", start), ("write", write), ("merge", merge)])
}

/// The work's act that makes its place hands it in.
fn started_place(h: &mut H, work: WorkNumber) {
    assert_eq!(h.round(work).1, "start");
    h.hands_in(work, &[("place", None)]);
}

#[test]
fn what_the_driver_writes_as_the_owner_starts_a_work_is_the_flow_s_words() {
    let mut h = H::with_slots(vec![started()], 1);
    let (_, work) = h.add_let_on(new_item("one", &[], "started"));
    let kept = h.d().work(work).expect("the work is there").work;
    let versions = decide::versions(&kept.records);
    let start = decide::BlockId::from("start");
    let at = (versions.get(&start).and_then(|v| v.last()))
        .expect("the start is written")
        .at;
    assert_eq!(
        kept.contents.get(&(start, at)).map(|c| &**c),
        Some("The owner started the work.")
    );
}

#[test]
fn a_work_that_only_ran_the_engines_own_act_has_not_begun_and_waits_behind_one_whose_agent_did() {
    let mut h = H::with_slots(vec![started()], 1);
    let (_, one) = h.add(new_item("one", &[], "started"));
    let (second, two) = h.add_let_on(new_item("two", &[], "started"));
    started_place(&mut h, two);
    let (_, three) = h.add_let_on(new_item("three", &[], "started"));
    started_place(&mut h, three);
    assert_eq!(h.d().held(three), Some(Holder::Slot));
    // The second's round rests at a call, and closed it gives back its slot, which the third takes.
    let call = asks_a_tool(&mut h, two);
    h.close(second);
    assert_eq!(h.round(three).1, "write");
    // The first work is let on midway: its act runs at once, and it waits for a slot, as the second does, opened again
    // with its tool done.
    h.let_on(one);
    started_place(&mut h, one);
    h.answer(two, call);
    h.open(second);
    assert_eq!(h.d().held(one), Some(Holder::Slot));
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    // The slot the third frees as it ends goes to the second, whose agent began, before the first, which ran only the
    // act and comes first.
    h.hands_in(three, &[("text", None)]);
    let todos = h.hands_in(three, &[("merged", None)]);
    assert_eq!(rounds(&h.released(todos)), [(two, "write".to_string(), 1)]);
    assert_eq!(h.d().held(one), Some(Holder::Slot));
}

#[test]
fn a_work_let_on_begins_on_what_people_wrote_for_it_as_it_was_added() {
    let mut h = H::with_slots(flows(), 2);
    let mut item = new_item("work", &[], "short");
    item.writes = vec![first_write("request", None)];
    let (_, work) = h.add_let_on(item);
    let kept = h.d().work(work).expect("the work is there").work;
    assert_eq!(
        kept.records.abandoned,
        [],
        "a run was begun before the first writes were in"
    );
    assert_eq!(kept.records.started.len(), 1);
    let request = kept
        .records
        .written
        .iter()
        .find(|w| w.block.as_str() == "request")
        .expect("the request");
    assert_eq!(kept.records.started[0].basis[&block("request")], Some(request.at));
    assert_eq!(rounds(&h.d().pending()), [(work, "draft".to_string(), 1)]);
}

// A work that waits for a slot and is paused by the engine meanwhile waited for the slot until the pause and again from
// the end of the pause, and for the owner, who lets on what the engine paused, in between, though a slot may be free
// then: what the work waited for is read from the records of the pause and of the owner's letting it on, and the pause
// comes before the slot (acceptance: the stretch is a wait for a slot only where nothing else holds the work). Here the
// pause begins and ends while the other work still holds the one slot. Reference: the definition of the wait kinds in
// `driver/src/time.rs` (module comment: a pause holds a work that would run, whatever the slots are).
#[test]
fn a_pause_in_the_middle_of_a_wait_for_a_slot_splits_it_into_the_slot_the_pause_and_the_slot_again() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    let answered = Time(h.clock);
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    h.on(
        two,
        Event::Paused {
            by: Pauser::Engine,
            why: Some("A round of it failed.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    );
    let paused = Time(h.clock);
    h.let_on(two);
    let resumed = Time(h.clock);
    assert_eq!(
        h.d().held(two),
        Some(Holder::Slot),
        "the other work still holds the slot"
    );
    h.hands_in(one, &[("text", None)]);
    h.hands_in(one, &[("merged", None)]);
    let began = Time(h.clock);
    assert_eq!(h.round(two).1, "write");
    let d = h.d();
    let kept = d.work(two).expect("the work is there");
    let stretches = driver::time::stretches(
        &kept,
        d.retired_spans(),
        d.stop_spans(),
        &d.outside_spans(),
        Vec::new(),
        Time(h.clock),
    );
    let of = |went: work::Went| -> Vec<(Time, Time)> {
        let mut joined: Vec<(Time, Time)> = Vec::new();
        for s in stretches.iter().filter(|s| s.went == went) {
            match joined.last_mut() {
                Some(last) if last.1 == s.from => last.1 = s.until,
                _ => joined.push((s.from, s.until)),
            }
        }
        joined
    };
    assert_eq!(of(work::Went::Slot), [(answered, paused), (resumed, began)]);
    assert_eq!(of(work::Went::Owner), [(paused, resumed)]);
}

// A close of the running scope lets the round under way end; the work then begins no round and gives back its slot,
// which goes to a work that waits for one; opened again, it waits for a slot as any work that has begun. Fails where a
// close stops a round under way, or a work outside the scope keeps a slot.
#[test]
fn a_close_lets_the_round_under_way_end_and_then_the_work_gives_back_its_slot() {
    let mut h = H::with_slots(flows(), 1);
    let (item, first) = h.add_let_on(new_item("first", &[], "plain"));
    let (_, second) = h.add_let_on(new_item("second", &[], "plain"));
    assert_eq!(h.round(first).1, "write");
    assert_eq!(h.decision(second), waits_for_a_slot());
    assert_eq!(rounds(&h.close(item)), []);
    assert_eq!(h.round(first).1, "write", "the round under way goes on");
    assert_eq!(slots(&h).taken, 1);
    // Its return sent back, no round of it begins, and its slot goes to the second.
    let todos = h.returns(first, hands_in(&[("merged", None)]));
    assert_eq!(rounds(&todos), [(second, "write".to_string(), 1)]);
    assert_eq!(h.d().held(first), Some(Holder::Stopped));
    assert_eq!(slots(&h).taken, 1);
    h.open(item);
    assert_eq!(h.d().held(first), Some(Holder::Slot));
}

// A hold stops its item's work and, as every item that depends on it is on hold, the item it depends on: the round
// under way ends, no round begins after it and no slot is held, and once the hold is lifted the work goes on. Fails
// where a hold is not handed down to an item only held items wait for, or stops a round under way.
#[test]
fn a_hold_stops_the_items_only_held_items_wait_for_until_it_is_lifted() {
    let mut h = H::with_slots(flows(), 2);
    // The item the top depends on is added under it, so that no other item depends on it.
    let (top, above) = h.add(new_item("top", &[], "plain"));
    let (base, below) = h.add(NewItem {
        under: vec![top],
        ..new_item("base", &[], "plain")
    });
    let sorted = |mut rounds: Vec<(WorkNumber, String, usize)>| {
        rounds.sort();
        rounds
    };
    assert_eq!(
        sorted(rounds(&h.open(top))),
        sorted(vec![(below, "write".to_string(), 1), (above, "write".to_string(), 1)])
    );
    let (made, _) = h.change(top, ItemChange::Hold(Some("Not yet.".to_string())));
    assert!(made);
    assert_eq!(
        h.d().standing_of(base),
        Some(ItemStanding::OnHold(Hold {
            from: top,
            reason: "Not yet.".to_string()
        }))
    );
    assert_eq!(h.round(below).1, "write", "the round under way goes on");
    for work in [below, above] {
        let todos = h.returns(work, hands_in(&[("merged", None)]));
        assert_eq!(rounds(&todos), []);
        assert_eq!(h.d().held(work), Some(Holder::Stopped));
    }
    assert_eq!(slots(&h).taken, 0);
    let (made, todos) = h.change(top, ItemChange::Hold(None));
    assert!(made);
    assert_eq!(
        sorted(rounds(&todos)),
        sorted(vec![(below, "write".to_string(), 2), (above, "write".to_string(), 2)])
    );
}

/// The writer of the asking flow hands in its text with a question to the owner that it waits for: the work has begun
/// and, its round ended, waits for the owner's answer.
fn asks_the_owner(h: &mut H, work: WorkNumber) {
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true)];
    h.returns(work, came);
    assert!(
        matches!(h.decision(work), Decision::Wait { on, .. }
            if on.iter().any(|wait| matches!(wait, Waited::Answer { question } if question == "scope"))),
        "{:?}",
        h.decision(work)
    );
}

/// Each give of a slot to the work and each take back, in their order: true for a give.
fn slot_holds(h: &H, work: WorkNumber) -> Vec<bool> {
    let kept = h.d().work(work).expect("the work is there");
    (kept.work.records.slot_holds.iter()).map(|hold| hold.holds).collect()
}

/// The work of the plain flow ends: its writer hands in its text, and its merge merges it. Gives the rounds that begin
/// as its slot comes free.
fn ends(h: &mut H, work: WorkNumber) -> Vec<(WorkNumber, String, usize)> {
    assert_eq!(
        rounds(&h.hands_in(work, &[("text", None)])),
        [(work, "merge".to_string(), 1)]
    );
    let todos = h.hands_in(work, &[("merged", None)]);
    rounds(&h.released(todos))
}

// A work that has begun keeps its slot while it waits for the owner's answer, as it does while it waits for a tool, its
// review or its merge. Put on hold, it gives the slot back, which goes to the work that waits for one; taken off hold,
// it waits for a slot again, and the next that comes free goes to it before a work that has not begun, though that one
// comes first in the project's order. Fails where a work waiting for an answer gives back its slot, where a hold keeps
// it, or where a free slot goes by the order alone.
#[test]
fn a_work_waiting_for_the_owners_answer_keeps_its_slot_and_after_a_hold_takes_one_before_a_work_not_begun() {
    let mut h = H::with_slots(vec![plain(), asking()], 1);
    // Added first, the work that has not begun comes first in the project's order.
    let (_, unbegun) = h.add(new_item("not begun", &[], "plain"));
    let (asked, asks) = h.add_let_on(new_item("asks", &[], "asking"));
    asks_the_owner(&mut h, asks);
    let (_, other) = h.add_let_on(new_item("other", &[], "plain"));
    assert_eq!(h.decision(other), waits_for_a_slot());
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    assert_eq!(h.d().items_in_flight(), 0, "waiting for an answer or a slot");
    // On hold, it gives its slot back to the work that waits for one.
    let (made, todos) = h.change(asked, ItemChange::Hold(Some("Later.".to_string())));
    assert!(made);
    assert_eq!(rounds(&todos), [(other, "write".to_string(), 1)]);
    assert!(h.let_on(unbegun).is_empty());
    assert_eq!(h.decision(unbegun), waits_for_a_slot());
    // Off hold, it has no slot until one comes free, and then it takes it, though it begins no round.
    let (made, todos) = h.change(asked, ItemChange::Hold(None));
    assert!(made);
    assert_eq!(rounds(&todos), []);
    assert_eq!(ends(&mut h, other), []);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    assert_eq!(h.decision(unbegun), waits_for_a_slot());
    assert_eq!(slot_holds(&h, asks), [true, false, true]);
}

// The engine's pause of a work, as after a round of it that failed, stops the work and keeps its slot, which the store
// keeps and the driver reads back as it opens again: the work that waits for a slot goes on waiting, and once the owner
// lets the paused work on, its round begins again in the slot it kept. Fails where the pause gives the slot back, or
// where the slots held are not read back as the driver opens, which leaves the paused work's slot free for the other.
#[test]
fn a_work_the_engine_paused_keeps_its_slot_through_a_restart_until_it_is_let_on() {
    let mut h = H::with_slots(flows(), 1);
    let (_, first) = h.add_let_on(new_item("first", &[], "plain"));
    let (_, second) = h.add_let_on(new_item("second", &[], "plain"));
    fails(&mut h, first);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    assert_eq!(h.decision(second), waits_for_a_slot());
    let now = h.now();
    (h.dm().ask_to_stop(now, false, store::OnRestart::GoOn)).expect("the next start lets works go on");
    assert_eq!(rounds(&h.reopen_with_the_works_going_on()), []);
    assert_eq!(h.d().held(first), Some(Holder::Pause));
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    assert_eq!(h.decision(second), waits_for_a_slot());
    let begun: Vec<(WorkNumber, String)> = (rounds(&h.let_on(first)).into_iter())
        .map(|(work, cell, _)| (work, cell))
        .collect();
    assert_eq!(begun, [(first, "write".to_string())]);
    assert_eq!(h.decision(second), waits_for_a_slot());
    assert_eq!(slot_holds(&h, first), [true]);
}

// A work cancelled as it holds a slot holds none once it has ended, and reopened it holds none until one is given to it:
// while the project's one slot is held by the work that took it at the cancel, the reopened work begins no round and
// the slots held stay within the project's. Reference: decision `slots-in-the-scheduler` (a work holds a slot until it
// ends) and the comment of the table `slot_holds` in `db/schema.sql` (a work that has ended holds none; one given its
// slot back is given a free slot again), with the project's slots bounding the works that hold one. Fails where the
// reopened work holds again the slot it held as it was cancelled, which puts more works on the slots than there are.
#[test]
fn a_work_cancelled_as_it_holds_a_slot_and_reopened_holds_none_until_one_is_given_to_it() {
    let mut h = H::with_slots(vec![plain(), asking()], 1);
    let (asked, asks) = h.add_let_on(new_item("asks", &[], "asking"));
    asks_the_owner(&mut h, asks);
    let (_, other) = h.add_let_on(new_item("other", &[], "plain"));
    assert_eq!(h.decision(other), waits_for_a_slot());
    let (_, todos) = h.changes(vec![(asked, Asked::Cancel)]).expect("the work is cancelled");
    h.released(todos);
    assert_eq!(
        h.round(other).1,
        "write",
        "the slot of the work cancelled goes to the other"
    );
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    let (changed, todos) = h.changes(vec![(asked, Asked::Reopen)]).expect("the work is reopened");
    assert_eq!(changed, [true]);
    assert_eq!(rounds(&todos), [], "the one slot is the other's");
    assert_eq!(
        slots(&h),
        Slots { slots: 1, taken: 1 },
        "the work reopened holds no slot beside the other's"
    );
    assert_eq!(h.round(other).1, "write");
}

// A work that has begun and comes to wait for an item it depends on gives its slot back as its round ends, and the item
// added under it takes that slot; once that item has merged, the work takes a slot again. Reference: decision
// `slots-in-the-scheduler` (a work holds its slot until it ends, is put on hold, leaves the running scope or waits for an
// item it depends on). Fails where a work waiting for items keeps its slot, which in a project of one slot holds it
// against the very item the work waits for, so that neither goes on.
#[test]
fn a_work_that_comes_to_wait_for_an_item_it_depends_on_gives_its_slot_to_that_item() {
    let mut h = H::with_slots(flows(), 1);
    let (judged_item, judged) = h.add_let_on(new_item("judged", &[], "judged"));
    assert_eq!(
        rounds(&h.hands_in(judged, &[("text", None)])),
        [(judged, "judge".to_string(), 1)]
    );
    let (_, under) = h.add(NewItem {
        under: vec![judged_item],
        ..new_item("under", &[], "short")
    });
    assert_eq!(h.decision(under), waits_for_a_slot_at("draft"));
    // The judge sends the text back: the writer waits for the item added, and the slot goes to it.
    let todos = h.hands_in(judged, &[("opinions", None), ("verdict", Some("no"))]);
    assert_eq!(rounds(&todos), [(under, "draft".to_string(), 1)]);
    assert_eq!(h.decision(judged), waits_for_dependencies("write"));
    assert_eq!(slot_holds(&h, judged), [true, false]);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    // The item merged, the work takes the slot again and writes anew, in the first round of a new run.
    assert_eq!(
        rounds(&h.hands_in(under, &[("plan", None)])),
        [(under, "merge".to_string(), 1)]
    );
    let todos = h.hands_in(under, &[("merged", None)]);
    assert_eq!(rounds(&h.released(todos)), [(judged, "write".to_string(), 1)]);
    assert_eq!(slot_holds(&h, judged), [true, false, true]);
}

/// A work waits at this cell for a slot.
fn waits_for_a_slot_at(cell: &str) -> Decision {
    Decision::Wait {
        at: cell.into(),
        on: vec![Waited::Slot],
    }
}

/// The writer's round under way of the work fails, as when the agent's program stops: the engine pauses the work.
fn fails(h: &mut H, work: WorkNumber) {
    let (run, ..) = h.round(work);
    let spent = h.spent();
    let failed = Event::Failed {
        run,
        why: "the agent's program stopped".to_string(),
        failure: decide::run::Failure::Other,
        resets: None,
        hindrance: None,
        spent,
        stopped_after_ms: None,
    };
    assert_eq!(rounds(&h.on(work, failed)), []);
    assert_eq!(h.d().held(work), Some(Holder::Pause));
}

// Opening every item, as the owner's Start does, lifts no pause of the engine's: a work the engine paused after a round
// of it failed stays paused through a close and an open of the whole running scope, and only the owner's letting it on
// lifts the pause. Fails where an open of the scope lets on a work the engine paused.
#[test]
fn opening_every_item_lifts_no_pause_of_the_engines() {
    let mut h = H::with_slots(flows(), 1);
    let (_, work) = h.add_let_on(new_item("work", &[], "plain"));
    fails(&mut h, work);
    assert_eq!(rounds(&h.close_all()), []);
    assert_eq!(rounds(&h.open_all()), []);
    assert_eq!(h.d().held(work), Some(Holder::Pause));
    let begun: Vec<(WorkNumber, String)> = (rounds(&h.let_on(work)).into_iter())
        .map(|(work, cell, _)| (work, cell))
        .collect();
    assert_eq!(begun, [(work, "write".to_string())]);
}

// The order of the items an item depends on is the order in which free slots go to their works: an item moved first,
// last or before another takes its turn from there, and a move stops no work that holds a slot, whose next round begins
// in it. Fails where a slot goes by the items' numbers, or where a move takes a slot from a work that holds one.
#[test]
fn a_move_among_the_items_an_item_depends_on_changes_which_takes_the_next_slot_and_stops_no_work() {
    let mut h = H::with_slots(flows(), 1);
    let (top, _) = h.add(new_item("top", &[], "deliver"));
    let (items, works): (Vec<ItemNumber>, Vec<WorkNumber>) = (1..=5)
        .map(|i| {
            h.add(NewItem {
                under: vec![top],
                ..new_item(&format!("{i}"), &[], "plain")
            })
        })
        .unzip();
    assert_eq!(rounds(&h.open(top)), [(works[0], "write".to_string(), 1)]);
    let moved = |h: &mut H, item: ItemNumber, to: Place| {
        let (made, todos) = h.change(top, ItemChange::Order { item, to });
        assert!(made);
        assert_eq!(rounds(&todos), [], "a move begins no round");
    };
    moved(&mut h, items[2], Place::First);
    assert_eq!(h.round(works[0]).1, "write", "the round under way goes on");
    assert_eq!(slots(&h).taken, 1);
    assert_eq!(ends(&mut h, works[0]), [(works[2], "write".to_string(), 1)]);
    moved(&mut h, items[1], Place::Last);
    assert_eq!(ends(&mut h, works[2]), [(works[3], "write".to_string(), 1)]);
    moved(&mut h, items[1], Place::Before(items[4]));
    assert_eq!(ends(&mut h, works[3]), [(works[1], "write".to_string(), 1)]);
}

/// How many times whether its item runs was written into each of the works, and its latest value.
fn running_writes(h: &H, works: &[WorkNumber]) -> Vec<(usize, Option<String>)> {
    let running: decide::BlockId = "running".into();
    (works.iter())
        .map(|work| {
            let kept = h.d().work(*work).expect("the work is there");
            let values: Vec<Option<String>> = (kept.work.records.written.iter())
                .filter(|written| written.block == running)
                .map(|written| written.value.clone())
                .collect();
            (values.len(), values.last().cloned().flatten())
        })
        .collect()
}

// Each hold, lift of a hold, open and close writes whether its item runs into each work whose item it changes, and into
// no other: a hold reaches the item that only the held item depends on, and no item apart from them. Fails where a
// change of the scope or a hold writes into a work whose item stands as it stood, or leaves one it changed unwritten.
#[test]
fn a_hold_and_a_change_of_the_scope_write_whether_the_item_runs_into_the_works_they_change_alone() {
    let mut h = H::with_slots(flows(), 3);
    let (top, above) = h.add(new_item("top", &[], "plain"));
    let (_, below) = h.add(NewItem {
        under: vec![top],
        ..new_item("base", &[], "plain")
    });
    let (apart, other) = h.add(new_item("apart", &[], "plain"));
    h.open(top);
    h.open(apart);
    let works = [above, below, other];
    let mut was = running_writes(&h, &works);
    let mut wrote = |h: &H, values: [Option<&str>; 3]| {
        let expected: Vec<(usize, Option<String>)> = (was.iter().zip(values))
            .map(|((count, latest), value)| match value {
                Some(value) => (count + 1, Some(value.to_string())),
                None => (*count, latest.clone()),
            })
            .collect();
        assert_eq!(running_writes(h, &works), expected);
        was = expected;
    };
    h.change(top, ItemChange::Hold(Some("Not yet.".to_string())));
    wrote(&h, [Some("on_hold"), Some("on_hold"), None]);
    h.change(top, ItemChange::Hold(None));
    wrote(&h, [Some("running"), Some("running"), None]);
    h.close(apart);
    wrote(&h, [None, None, Some("out")]);
    h.open(apart);
    wrote(&h, [None, None, Some("running")]);
    h.close(top);
    wrote(&h, [Some("out"), Some("out"), None]);
    h.open(top);
    wrote(&h, [Some("running"), Some("running"), None]);
}

// What a work's time went to, kept as it ends, has the stretches in which its item was on hold and outside the running
// scope as kinds of their own: on hold from the end of the round under way as it was held to the lift of the hold, and
// outside the scope from the end of the round under way as it was closed to its open again; its time begins as it first
// comes to run, so the time before its first open is none of it; and nothing of it is a pause or anything else. Fails
// where either is kept as a pause or as anything else.
#[test]
fn the_time_a_work_keeps_has_its_hold_and_its_time_outside_the_scope_as_kinds_of_their_own() {
    let mut h = H::with_slots(flows(), 1);
    let (item, work) = h.add_let_on(new_item("work", &[], "plain"));
    h.change(item, ItemChange::Hold(Some("Not yet.".to_string())));
    assert_eq!(rounds(&h.returns(work, hands_in(&[("merged", None)]))), []);
    let held = Time(h.clock);
    h.change(item, ItemChange::Hold(None));
    let lifted = Time(h.clock);
    h.close(item);
    assert_eq!(rounds(&h.returns(work, hands_in(&[("merged", None)]))), []);
    let closed = Time(h.clock);
    h.open(item);
    let opened_again = Time(h.clock);
    assert_eq!(ends(&mut h, work), []);
    let kept = h.d().work(work).expect("the work is there").work.kept_time.clone();
    assert_eq!(kept.len(), 1);
    let of = |went: work::Went| -> Vec<(Time, Time)> {
        let mut joined: Vec<(Time, Time)> = Vec::new();
        for s in kept[0].stretches.iter().filter(|s| s.went == went) {
            match joined.last_mut() {
                Some(last) if last.1 == s.from => last.1 = s.until,
                _ => joined.push((s.from, s.until)),
            }
        }
        joined
    };
    assert_eq!(of(work::Went::OnHold), [(held, lifted)]);
    assert_eq!(of(work::Went::OutOfScope), [(closed, opened_again)]);
    for went in [work::Went::Paused, work::Went::Other] {
        assert_eq!(of(went), [], "{went:?}");
    }
}

// The running scope is the owner's to change: an open or a close the architect asks is refused, and leaves the driver
// and the store as they were, while a session's is taken. Fails where the architect's change of the scope is taken.
#[test]
fn the_architects_open_and_close_of_the_running_scope_are_refused_and_a_sessions_are_taken() {
    let mut h = H::with_slots(flows(), 1);
    let (item, _) = h.add(new_item("a", &[], "plain"));
    let architect = work::Actor::Architect {
        project: PROJECT.to_string(),
        work: 1,
        run: RunId(1),
        call: HaltId(1),
    };
    let refused = |h: &mut H, open: bool, one: bool| {
        h.refused(|driver, now| {
            let changed = match (open, one) {
                (true, true) => driver.open_item(now, item, &architect),
                (true, false) => driver.open_all(now, &architect),
                (false, true) => driver.close_item(now, item, &architect),
                (false, false) => driver.close_all(now, &architect),
            };
            changed.map(drop)
        })
    };
    assert_eq!(refused(&mut h, true, true), Failed::ScopeIsTheOwners);
    assert_eq!(refused(&mut h, true, false), Failed::ScopeIsTheOwners);
    assert_eq!(h.d().standing_of(item), Some(ItemStanding::Out));
    let session = work::Actor::Session("planner".to_string());
    let now = h.now();
    let todos = (h.dm().open_item(now, item, &session)).expect("a session's open is taken");
    h.given(&todos);
    h.check();
    assert_eq!(h.d().standing_of(item), Some(ItemStanding::Running));
    assert_eq!(refused(&mut h, false, true), Failed::ScopeIsTheOwners);
    assert_eq!(refused(&mut h, false, false), Failed::ScopeIsTheOwners);
    assert_eq!(h.d().standing_of(item), Some(ItemStanding::Running));
}

// The owner's answer to a question of a work its item's hold holds back runs no cell: it is kept, and the cell that
// asked runs for it once the hold is lifted. Fails where an answer passes the hold.
#[test]
fn an_answer_to_a_work_on_hold_runs_no_cell_until_the_hold_is_lifted() {
    let mut h = H::with_slots(vec![plain(), asking()], 1);
    let (asked, asks) = h.add_let_on(new_item("asks", &[], "asking"));
    asks_the_owner(&mut h, asks);
    let version = (super::happened::waits_on_owner(&h, asks).into_iter())
        .find_map(|wait| match wait.ends {
            driver::owner::Ends::Answer {
                question,
                version: Some(version),
            } if question == "scope" => Some(version),
            _ => None,
        })
        .expect("the scope question waits");
    assert!(h.change(asked, ItemChange::Hold(Some("Later.".to_string()))).0);
    let answer = Event::Answer {
        question: "scope".to_string(),
        version,
        option: 1,
        why: None,
    };
    assert_eq!(rounds(&h.on(asks, answer)), []);
    let (made, todos) = h.change(asked, ItemChange::Hold(None));
    assert!(made);
    assert_eq!(rounds(&todos), [(asks, "write".to_string(), 1)]);
}

/// What the settings put in force while the engine runs give the driver of the tests' project: these slots and no
/// policy.
fn applied_slots(slots: usize) -> driver::Applied {
    driver::Applied {
        text: "settings".to_string(),
        policy: None,
        slots: BTreeMap::from([(PROJECT.to_string(), slots)]),
        children: None,
        root_level: None,
        run_pages: Default::default(),
    }
}

/// The rounds among what the driver gives to be done, in order.
fn given_rounds(todos: &[Todo]) -> Vec<(WorkNumber, String, usize)> {
    let only: Vec<Todo> = (todos.iter())
        .filter(|todo| matches!(todo.effect, Effect::Round { .. }))
        .cloned()
        .collect();
    rounds(&only)
}

// Slots put in force with the settings that the engine runs are set as the owner's setting of them sets them: a slot
// added goes at once to the work that has begun before the one that has not, a slot taken away stops no round under way
// and begins none, and the same slots put in force again change nothing of what the driver keeps of the slots.
// Reference: the test of slots added just above, whose rounds and counts these must equal. Fails where an application
// leaves the slots as they stood, where the works that wait are not given their rounds, or where the slots are kept
// again as they stand.
#[test]
fn slots_put_in_force_with_the_settings_are_set_as_the_owner_s_setting_of_them_sets_them() {
    let mut h = H::with_slots(flows(), 2);
    let (_, two, three) = one_begun_and_one_not_waiting_for_a_slot(&mut h);
    let apply = |h: &mut H, slots: usize| {
        let now = h.now();
        h.slots.insert(PROJECT.to_string(), slots);
        let todos = h
            .dm()
            .apply_settings(now, applied_slots(slots))
            .expect("the settings are put in force");
        h.given(&todos);
        if h.checking {
            h.check();
        }
        todos
    };
    assert_eq!(given_rounds(&apply(&mut h, 2)), [(three, "write".to_string(), 1)]);
    assert_eq!(h.decision(two), waits_for_a_slot());
    assert_eq!(given_rounds(&apply(&mut h, 3)), [(two, "write".to_string(), 1)]);
    assert_eq!(slots(&h), Slots { slots: 3, taken: 3 });
    let kept = h.d().slots_history().len();
    assert_eq!(given_rounds(&apply(&mut h, 3)), []);
    assert_eq!(
        h.d().slots_history().len(),
        kept,
        "the slots as they stand are kept no more"
    );
    // Fewer slots than are under way end no round and begin none.
    assert_eq!(given_rounds(&apply(&mut h, 1)), []);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 3 });
    assert_eq!(h.d().slots_history().len(), kept + 1, "the fewer slots are kept once");
}
