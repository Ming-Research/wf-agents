//! The driver as the scheduler: a work is added paused and goes on once the owner lets it on; no more rounds of
//! agents of a project's works go on at once than the project has slots, a work taking a slot of its own project and
//! no project's works waiting for another's, a work whose round ends keeping its slot for its next round, and a slot of
//! a project that comes free going to the project's works that wait for one in the engine's order; a deliver item
//! takes none; the slots the owner sets of a project take effect at once, those added given away as they are and none
//! begun while more are under way than the project's slots allow; and the owner's Pause all, a pause of each work going
//! on kept in the store, holds back what the work's own pause would until it is let on, Start all letting on every work
//! of a batch.

use std::collections::BTreeMap;

use decide::Holder;
use driver::{Asked, NewItem, Slots};
use store::Storage;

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
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (_, b) = h.add_let_on(new_item("b", &[a], "short"));
    assert_eq!(h.decision(b), waits_for_dependencies("draft"));
    assert_eq!(rounds(&h.d().pending()), []);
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
    // The first writer's round rests at a call: its slot goes to the third work.
    asks_a_tool(&mut h, works[0]);
    assert_eq!(h.round(works[2]).1, "write");
    assert_eq!(slots(&h).taken, 2);
}

#[test]
fn a_work_whose_round_ends_keeps_its_slot_for_the_round_it_begins_next() {
    let mut h = H::with_slots(flows(), 1);
    let (_, first) = h.add_let_on(new_item("first", &[], "plain"));
    let (_, second) = h.add_let_on(new_item("second", &[], "plain"));
    // The first work's round rests at a call, and the second takes the slot; the first's tool is done, and it waits.
    let call = asks_a_tool(&mut h, first);
    assert_eq!(h.round(second).1, "write");
    h.answer(first, call);
    assert_eq!(h.d().held(first), Some(Holder::Slot));
    // What the second hands in is sent back, and its next round begins at once in the slot it held, though a work
    // that began before it, and comes before it by number, waits for one.
    let todos = h.returns(second, hands_in(&[("merged", None)]));
    assert_eq!(rounds(&todos), [(second, "write".to_string(), 2)]);
    assert_eq!(h.d().held(first), Some(Holder::Slot));
}

#[test]
fn a_slot_that_comes_free_goes_to_a_work_that_has_begun_before_one_that_has_not() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let (_, two) = h.add(new_item("two", &[], "plain"));
    let (_, three) = h.add_let_on(new_item("three", &[], "plain"));
    let one_call = asks_a_tool(&mut h, one);
    assert_eq!(
        h.round(three).1,
        "write",
        "the slot goes to the only work that waits for one"
    );
    let three_call = asks_a_tool(&mut h, three);
    h.answer(one, one_call);
    assert_eq!(h.round(one).2, 1, "the slot goes to the first work, whose tool is done");
    // Now the second work is let on, and waits; the third's tool is done, and it waits too.
    h.let_on(two);
    assert_eq!(h.decision(two), waits_for_a_slot());
    h.answer(three, three_call);
    assert_eq!(h.d().held(three), Some(Holder::Slot));
    // The slot the first work frees goes to the third, which has begun, before the second, which has not.
    let todos = h.returns(one, hands_in(&[("text", None)]));
    assert_eq!(
        rounds(&todos),
        [(one, "merge".to_string(), 1), (three, "write".to_string(), 1)],
        "the merge, an act of the engine's own, takes no slot"
    );
    assert_eq!(h.decision(two), waits_for_a_slot());
}

#[test]
fn slots_added_go_at_once_to_the_works_that_wait_for_one_in_the_engines_order() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let (_, two) = h.add(new_item("two", &[], "plain"));
    let (_, three) = h.add_let_on(new_item("three", &[], "plain"));
    let one_call = asks_a_tool(&mut h, one);
    assert_eq!(h.round(three).1, "write");
    h.answer(one, one_call);
    let three_call = asks_a_tool(&mut h, three);
    assert_eq!(h.round(one).1, "write");
    // The second work, let on, has not begun; the third, whose tool is done, has; both wait for the one slot.
    h.let_on(two);
    h.answer(three, three_call);
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    assert_eq!(h.d().held(three), Some(Holder::Slot));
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
// `driver`). A work is let on while the one slot is taken, and from then until the first work's round ends the walk,
// asked in a room with every slot free, says it would begin a round (`Decision::Run`), which the driver has not begun;
// once the slot is free the round begins at once. Fails where a free slot is left to a work that waits for one.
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
    // The first work hands in, its next cell an act that takes no slot, and the slot goes to the second at once.
    let todos = h.returns(one, hands_in(&[("text", None)]));
    assert!(
        rounds(&todos).contains(&(two, "write".to_string(), 1)),
        "the freed slot goes to the work that waited for it: {todos:?}"
    );
    assert_eq!(h.d().held(two), None);
}

// What a work's time went to, read as it stands: the time its writer's tool took is the tools', and from when the tool
// was answered, with the one slot taken by the other work's round, to when its next round began, the work waited for a
// slot. A slot the other work's round took is no wait of the first work's before it has a round, nor of any other kind
// than the slot's. Fails where the wait for a slot is read as anything else, or the tool's time is.
#[test]
fn the_time_a_work_waited_for_a_slot_is_what_its_time_went_to_as_a_wait_for_one() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let call = asks_a_tool(&mut h, one);
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    assert_eq!(h.round(two).1, "write", "the slot the tool left goes to the other work");
    h.answer(one, call);
    let answered = Time(h.clock);
    assert_eq!(h.d().held(one), Some(Holder::Slot));
    h.returns(two, hands_in(&[("text", None)]));
    let began = Time(h.clock);
    assert_eq!(
        h.round(one).1,
        "write",
        "the slot the other work's round freed goes to the first"
    );
    let d = h.d();
    let kept = d.work(one).expect("the work is there");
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
    assert_eq!(of(work::Went::Slot), [(answered, began)]);
}

// A pause of everything that stood as the installation kept one before the batches is turned into a batch of pauses as
// the driver opens, and the stretch it held ends in the driver's memory as in the store: the work that waited for a slot
// is drawn paused from when the old pause was set until Start all lets it on, and waiting for the slot from then. Fails
// where the stretch stays open in memory, which draws the wait for the slot after the letting on as a pause, and where
// the stretch the old pause held is not read, which draws the time before the opening as a wait for the slot.
#[test]
fn a_work_let_on_in_the_run_that_turned_the_standing_pause_of_everything_into_a_batch_is_drawn_paused_only_until_then()
{
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let call = asks_a_tool(&mut h, one);
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    assert_eq!(h.round(two).1, "write", "the slot the tool left goes to the other work");
    h.answer(one, call);
    let answered = Time(h.clock);
    assert_eq!(h.d().held(one), Some(Holder::Slot));
    // The installation kept a pause of everything, set now, which stands as the engine starts again.
    let set = h.now();
    h.keep_retired_pause(true, Pauser::Person, set.0);
    h.now();
    h.reopen();
    h.now();
    h.start_all();
    let let_on = Time(h.clock);
    assert_eq!(
        h.d().held(one),
        Some(Holder::Slot),
        "the other work's round holds the slot"
    );
    h.now();
    h.returns(two, hands_in(&[("text", None)]));
    let began = Time(h.clock);
    assert_eq!(
        h.round(one).1,
        "write",
        "the slot the other work's round freed goes to the first"
    );
    let d = h.d();
    let kept = d.work(one).expect("the work is there");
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
    assert_eq!(of(work::Went::Slot), [(answered, set), (let_on, began)]);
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
    // Three rounds go on under one slot: none is stopped, and the driver says three are taken of one.
    assert_eq!(h.set_slots(1), []);
    assert_eq!(slots(&h), Slots { slots: 1, taken: 3 });
    assert_eq!(rounds(&h.d().pending()).len(), 3);
    // One rests at a call and two go on: nothing begins.
    let call = asks_a_tool(&mut h, a);
    assert_eq!(slots(&h).taken, 2);
    assert_eq!(h.decision(d), waits_for_a_slot());
    // What one of those two hands in is sent back, and its next round waits while the other goes on, as does the first
    // work's once its tool is done: a work whose round ends keeps its slot only where the others leave one free.
    assert_eq!(rounds(&h.returns(b, hands_in(&[("merged", None)]))), []);
    assert_eq!(h.d().held(b), Some(Holder::Slot));
    assert_eq!(rounds(&h.answer(a, call)), []);
    assert_eq!(h.d().held(a), Some(Holder::Slot));
    // The last round under way rests at a call: the one slot goes to the first work, in the engine's order.
    asks_a_tool(&mut h, c);
    assert_eq!(h.round(a).1, "write");
    assert_eq!(slots(&h), Slots { slots: 1, taken: 1 });
    assert_eq!(h.d().held(b), Some(Holder::Slot));
    assert_eq!(h.decision(d), waits_for_a_slot());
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
    // The tests' project's work rests at a call: its slot goes to the project's own waiting work.
    asks_a_tool(&mut h, one);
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
        effort = "high"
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
        effort = "high"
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
    let (_, two) = h.add_let_on(new_item("two", &[], "started"));
    started_place(&mut h, two);
    let (_, three) = h.add_let_on(new_item("three", &[], "started"));
    started_place(&mut h, three);
    assert_eq!(h.d().held(three), Some(Holder::Slot));
    let call = asks_a_tool(&mut h, two);
    assert_eq!(h.round(three).1, "write");
    // The first work is let on midway: its act runs at once, and it waits for a slot, with the second.
    h.let_on(one);
    started_place(&mut h, one);
    h.answer(two, call);
    assert_eq!(h.d().held(one), Some(Holder::Slot));
    assert_eq!(h.d().held(two), Some(Holder::Slot));
    // The slot the third frees goes to the second, whose agent began, before the first, which ran only the act.
    let todos = h.hands_in(three, &[("text", None)]);
    assert_eq!(
        rounds(&todos),
        [(three, "merge".to_string(), 1), (two, "write".to_string(), 1)]
    );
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

// A pause that waited for an item is not lifted by the item's end, which also meets the dependency of the work on it:
// the work begins nothing, whatever a person writes to it since, until the owner lets it on.
#[test]
fn a_work_whose_pause_waited_for_an_item_that_ended_begins_nothing_until_it_is_let_on() {
    // The base's end sets its own work free, which is no round; what is counted is the rounds the driver has to give.
    let begun = |h: &H| {
        (h.d().pending().iter())
            .filter(|todo| matches!(todo.effect, Effect::Round { .. }))
            .count()
    };
    let mut h = H::with_slots(flows(), 2);
    let (base, _) = h.add(new_item("base", &[], "short"));
    let (_, after) = h.add(NewItem {
        why: Some("Built in the session once the base is in.".to_string()),
        waits_for: vec![base],
        ..new_item("after", &[base], "short")
    });
    h.changes(vec![(base, Asked::Cancel)]).expect("the base is cancelled");
    assert_eq!(begun(&h), 0);
    h.on(after, wrote("request", Outsider::Person, None));
    assert_eq!(begun(&h), 0);
    assert!(
        matches!(h.decision(after), Decision::Paused { .. }),
        "{:?}",
        h.decision(after)
    );
    assert_eq!(rounds(&h.let_on(after)), [(after, "draft".to_string(), 1)]);
}

#[test]
fn pause_all_pauses_each_work_going_on_and_start_all_lets_on_all_but_those_let_on_or_paused_by_hand() {
    let mut h = H::with_slots(flows(), 3);
    let (_, a) = h.add_let_on(new_item("a", &[], "judged"));
    let (_, b) = h.add_let_on(new_item("b", &[], "judged"));
    let (_, never) = h.add(new_item("never let on", &[], "plain"));
    let (_, theirs) = h.add_let_on(new_item("paused by hand", &[], "judged"));
    h.on(
        theirs,
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    );
    assert_eq!(rounds(&h.hands_in(theirs, &[("text", None)])), []);
    // The rounds under way go on; each work going on, and only those, is paused, in one batch.
    assert_eq!(h.pause_all(), []);
    assert_eq!(h.d().paused_together().by_owner, 2);
    assert_eq!(h.d().held(never), None, "never started, it would begin no round");
    // What the rounds hand in is taken, and the next round of each work begins when it is let on.
    assert_eq!(rounds(&h.hands_in(a, &[("text", None)])), []);
    assert_eq!(h.d().held(a), Some(Holder::Pause));
    // A work let on by hand since is no longer one of the batch's.
    assert_eq!(h.let_on(b), []);
    assert_eq!(h.d().paused_together().by_owner, 1);
    assert_eq!(rounds(&h.hands_in(b, &[("text", None)])), [(b, "judge".to_string(), 1)]);
    let todos = h.start_all();
    assert_eq!(rounds(&todos), [(a, "judge".to_string(), 1)]);
    assert_eq!(h.d().paused_together(), driver::PausedTogether::default());
    assert!(
        matches!(h.decision(never), Decision::Stalled { .. }),
        "{:?}",
        h.decision(never)
    );
    assert!(
        matches!(h.decision(theirs), Decision::Paused { .. }),
        "{:?}",
        h.decision(theirs)
    );
}

#[test]
fn a_round_under_way_goes_on_under_pause_all_and_what_it_hands_in_is_taken() {
    let mut h = H::with_slots(flows(), 2);
    let (_, work) = h.add_let_on(new_item("work", &[], "judged"));
    assert_eq!(h.pause_all(), []);
    let todos = h.hands_in(work, &[("text", None)]);
    assert_eq!(rounds(&todos), []);
    assert!(h.d().work(work).expect("the work").work.records.finished.len() == 1);
    assert_eq!(h.d().held(work), Some(Holder::Pause));
    assert_eq!(rounds(&h.start_all()), [(work, "judge".to_string(), 1)]);
}

#[test]
fn a_batch_of_the_owner_holds_across_a_stop_and_the_store_keeps_it() {
    let mut h = H::with_slots(flows(), 2);
    let (_, work) = h.add_let_on(new_item("work", &[], "plain"));
    h.pause_all();
    let paused = h.d().paused_together();
    assert_eq!(paused.by_owner, 1);
    let pending = h.d().pending();
    assert_eq!(h.reopen(), pending);
    assert_eq!(h.d().paused_together(), paused, "the owner's batch is kept as it was");
    h.hands_in(work, &[("text", None)]);
    assert!(matches!(h.decision(work), Decision::Paused { .. }));
    let todos = h.start_all();
    assert_eq!(todos.len(), 1, "the merge is carried out once the work is let on");
    // Opened again with no work paused together, the driver pauses nothing.
    h.on(
        work,
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    );
    h.reopen();
    assert_eq!(h.d().paused_together(), driver::PausedTogether::default());
    assert!(!h.ops().contains(&Op::PauseBatch));
}

#[test]
fn start_all_gives_the_free_slots_in_the_engines_order() {
    let mut h = H::with_slots(flows(), 3);
    let works: Vec<WorkNumber> = (0..3)
        .map(|i| h.add_let_on(new_item(&format!("{i}"), &[], "judged")).1)
        .collect();
    h.pause_all();
    // Each round ends and none begins the next, so no work holds a slot; then there is one slot to give.
    for work in &works {
        assert_eq!(rounds(&h.hands_in(*work, &[("text", None)])), []);
    }
    h.set_slots(1);
    h.reopen();
    let todos = h.start_all();
    assert_eq!(rounds(&todos), [(works[0], "judge".to_string(), 1)]);
    // The others wait for the slot at the judge, the cell their writer's round was followed by.
    let at_the_judge = Decision::Wait {
        at: "judge".into(),
        on: vec![Waited::Slot],
    };
    assert_eq!(h.decision(works[1]), at_the_judge);
    assert_eq!(h.decision(works[2]), at_the_judge);
}

#[test]
fn a_pause_all_the_store_fails_to_keep_stops_the_driver_and_is_not_kept() {
    let mut h = H::with_slots(flows(), 2);
    h.add_let_on(new_item("work", &[], "plain"));
    h.arm(Plan::Fail {
        op: Some(Op::PauseBatch),
        n: 1,
        on: false,
    });
    let now = h.now();
    assert!(matches!(h.try_pause_all(now), Outcome::Stopped { kept: false }));
    h.reopen();
    let together = h.d().paused_together();
    assert_eq!(
        (together.by_owner, together.by_engine),
        (0, 1),
        "the engine paused it as it opened"
    );
}

#[test]
fn a_pause_all_the_store_fails_to_keep_whole_is_kept_as_far_as_it_got() {
    let mut h = H::with_slots(flows(), 2);
    let (_, first) = h.add_let_on(new_item("first", &[], "plain"));
    let (_, second) = h.add_let_on(new_item("second", &[], "plain"));
    // The batch and the first work's pause are kept; the second work's is not.
    h.arm(Plan::Fail {
        op: Some(Op::Save),
        n: 2,
        on: false,
    });
    let now = h.now();
    assert!(matches!(h.try_pause_all(now), Outcome::Stopped { kept: true }));
    h.reopen();
    let by_hand = |h: &H, work| {
        h.d()
            .work(work)
            .and_then(|kept| decide::pause(&kept.work.records).map(|p| (p.by, p.batch)))
    };
    assert_eq!(by_hand(&h, first), Some((Pauser::Person, Some(1))));
    assert_eq!(
        by_hand(&h, second),
        Some((Pauser::Engine, Some(2))),
        "the engine paused the rest as it opened"
    );
}

// A work that waits for a slot and is paused by the owner meanwhile waited for the slot until the pause and again from
// the end of the pause, and for the pause in between, though a slot may be free then: what the work waited for is read
// from the records of the pause and of the owner's letting it on, and the pause comes before the slot (acceptance: the
// stretch is a wait for a slot only where nothing else holds the work). Here the pause begins and ends while the other
// work's round still holds the one slot. Reference: the definition of the wait kinds in `driver/src/time.rs`
// (module comment: a pause holds a work that would run, whatever the slots are).
#[test]
fn a_pause_in_the_middle_of_a_wait_for_a_slot_splits_it_into_the_slot_the_pause_and_the_slot_again() {
    let mut h = H::with_slots(flows(), 1);
    let (_, one) = h.add_let_on(new_item("one", &[], "plain"));
    let call = asks_a_tool(&mut h, one);
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    assert_eq!(h.round(two).1, "write", "the slot the tool left goes to the other work");
    h.answer(one, call);
    let answered = Time(h.clock);
    h.on(
        one,
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    );
    let paused = Time(h.clock);
    h.let_on(one);
    let resumed = Time(h.clock);
    assert_eq!(
        h.d().held(one),
        Some(Holder::Slot),
        "the other work's round still holds the slot"
    );
    h.returns(two, hands_in(&[("text", None)]));
    let began = Time(h.clock);
    assert_eq!(h.round(one).1, "write");
    let d = h.d();
    let kept = d.work(one).expect("the work is there");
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
    assert_eq!(of(work::Went::Paused), [(paused, resumed)]);
}
