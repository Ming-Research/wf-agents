//! An item on the outside flow as the repository defines it (`flow/outside`): one step that no work of the engine can do,
//! which the overseer does and writes down, or hands to the owner, who writes that it is done. Its two cells end the
//! work. The driver knows no flow by its name: what holds the work and who is waited for is read from the flow's files.

use decide::Maker;
use driver::attention::Heed;
use driver::owner::{Ends, Waiting};
use driver::{DEPENDENCIES, READY};
use engine::Refused;
use store::ItemChange;

use super::*;

fn harness() -> H {
    let mut flows = flows();
    flows.push(outside());
    H::with(flows)
}

/// The key the second cell waits on: the overseer wrote that the step is done.
fn step_done() -> decide::Condition {
    decide::Condition::Is {
        block: "outside_step".into(),
        value: "done".to_string(),
    }
}

fn overseer() -> Maker {
    Maker::Outside {
        source: "overseer".to_string(),
    }
}

/// What the work waits for at its cell: the cell and each thing, in the order of the keys.
fn waited(h: &H, work: WorkNumber) -> (String, Vec<Waited>) {
    match h.decision(work) {
        Decision::Wait { at, on } => (at.to_string(), on),
        other => panic!("the work does not wait: {other:?}"),
    }
}

/// What the work waits on the owner for.
fn owner_waits(h: &H, work: WorkNumber) -> Vec<Waiting> {
    let at_once = h.d().at_once();
    let view = h.d().view(work).expect("the work is shown");
    let held = h.d().held(work);
    h.d().waits_on_owner_at(work, &view, held, &at_once)
}

/// What the planner is given of the work.
fn heeds(h: &H, work: WorkNumber) -> Vec<Heed> {
    let lines = h.d().attention().expect("the driver answers");
    (lines.into_iter())
        .map(|line| line.heed)
        .filter(|heed| match heed {
            Heed::ForTheOverseer { work: of, .. }
            | Heed::ItemsNotGoingOn { work: of, .. }
            | Heed::ForAPerson { work: of } => *of == work,
            _ => false,
        })
        .collect()
}

fn write(h: &mut H, work: WorkNumber, block: &str, value: &str) -> Vec<Todo> {
    h.on(work, wrote(block, Outsider::Person, Some(value)))
}

/// The step ends once its dependencies have merged and the overseer wrote that it is done, and not before either.
// Fails where the work ends with the dependency unmerged, where it does not end once both hold, or where the overseer's
// write is refused for the block's source not being people.
#[test]
fn a_step_ends_once_its_dependencies_have_merged_and_the_overseer_wrote_that_it_is_done() {
    let mut h = harness();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, w) = h.add(new_item("step", &[a], "outside"));
    h.let_on(wa);
    h.let_on(w);
    // While the item it depends on has not merged the work waits for it and for the overseer, and is a line for the
    // overseer that names the item.
    let (at, on) = waited(&h, w);
    assert_eq!(at, "D2");
    assert!(on.contains(&Waited::Precondition {
        on: decide::Condition::Is {
            block: DEPENDENCIES.into(),
            value: READY.to_string()
        },
        by: vec![dependencies()],
    }));
    assert!(on.contains(&Waited::Precondition {
        on: step_done(),
        by: vec![overseer()],
    }));
    assert_eq!(owner_waits(&h, w), vec![]);
    assert_eq!(
        heeds(&h, w),
        vec![Heed::ForTheOverseer {
            work: w,
            blocks: vec!["outside_step".to_string()],
            items: vec![a],
        }]
    );
    // The overseer writes it before the item has merged: the work still waits, for the item alone.
    write(&mut h, w, "outside_step", "done");
    let (_, on) = waited(&h, w);
    assert_eq!(
        on,
        vec![Waited::Precondition {
            on: decide::Condition::Is {
                block: DEPENDENCIES.into(),
                value: READY.to_string()
            },
            by: vec![dependencies()],
        }]
    );
    // The item merges: the cell runs, and the work has ended once it hands in what it writes.
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(w, "D2".to_string(), 1)]);
    h.hands_in(w, &[("step_done", None)]);
    assert_eq!(h.decision(w), Decision::Ended(End::Merged));
}

/// What the overseer is told, and what the owner is not: the step with the items it still waits for, and with none once
/// they have merged.
// Fails where a work that waits for the overseer alone is the owner's to answer, where the overseer is told of a step
// that still waits for an item with no line, or with the item left out, or where it is not told of one that waits for
// it alone.
#[test]
fn a_step_that_waits_for_the_overseer_is_the_overseers_with_the_items_it_still_waits_for_and_never_the_owners() {
    let mut h = harness();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, w) = h.add(new_item("step", &[a], "outside"));
    h.let_on(wa);
    h.let_on(w);
    assert_eq!(
        heeds(&h, w),
        vec![Heed::ForTheOverseer {
            work: w,
            blocks: vec!["outside_step".to_string()],
            items: vec![a],
        }],
        "it waits for the item as well"
    );
    h.through(wa);
    let (at, on) = waited(&h, w);
    assert_eq!(
        (at.as_str(), on),
        (
            "D2",
            vec![Waited::Precondition {
                on: step_done(),
                by: vec![overseer()],
            }]
        )
    );
    assert_eq!(owner_waits(&h, w), vec![]);
    assert_eq!(
        heeds(&h, w),
        vec![Heed::ForTheOverseer {
            work: w,
            blocks: vec!["outside_step".to_string()],
            items: vec![],
        }]
    );
}

// Fails where a step whose item is outside the running scope, as every item is once the owner stops everything, is left
// out of what the overseer is told: a stopped work waits on no person, and the step still does.
#[test]
fn a_step_behind_an_item_outside_the_running_scope_is_told_to_the_overseer_with_it() {
    let mut h = harness();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, w) = h.add(new_item("step", &[a], "outside"));
    h.let_on(wa);
    h.let_on(w);
    h.close_all();
    assert_eq!(
        heeds(&h, w),
        vec![Heed::ForTheOverseer {
            work: w,
            blocks: vec!["outside_step".to_string()],
            items: vec![a],
        }]
    );
}

// A step whose item is on hold, by its own hold or by the holds of every item of its project that depends on it, is no
// step for the overseer to do while the hold stands, whatever else it waits for, and is told again once the hold is lifted. Fails
// where the overseer is told of a held step, which it would do against the hold.
#[test]
fn a_step_on_hold_is_no_line_for_the_overseer_until_its_hold_is_lifted() {
    let mut h = harness();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (step, w) = h.add(new_item("step", &[a], "outside"));
    h.let_on(wa);
    h.let_on(w);
    let told = vec![Heed::ForTheOverseer {
        work: w,
        blocks: vec!["outside_step".to_string()],
        items: vec![a],
    }];
    assert_eq!(heeds(&h, w), told);
    assert!(h.change(step, ItemChange::Hold(Some("Not yet.".to_string()))).0);
    assert_eq!(heeds(&h, w), vec![], "the step is held");
    assert!(h.change(step, ItemChange::Hold(None)).0);
    assert_eq!(heeds(&h, w), told, "the hold is lifted");
}

// The rule that gives the overseer a step is the page's reading of what the work waits for, taken of the whole list: any
// precondition with the overseer among its makers, and none the owner makes. The walk gives a slot or a turn only where
// the work waits for nothing else, so no work waits for the overseer and for them at once, and the lists here are those
// a flow can make: a block the overseer or a cell writes, one the owner writes too, and the items alone. Fails where a
// precondition made by the overseer among other makers is left to the owner or to the items, where one the owner
// also makes is given to the overseer first, or where items alone are the overseer's.
#[test]
fn the_whole_wait_list_is_the_overseers_where_any_precondition_is_its_to_make_and_none_the_owners() {
    let step = |by: Vec<Maker>| Waited::Precondition { on: step_done(), by };
    let cell = Maker::Cell { cell: "D1".into() };
    assert!(driver::attention::waits_for_the_overseer(&[step(vec![overseer()])]));
    assert!(
        driver::attention::waits_for_the_overseer(&[step(vec![cell, overseer()])]),
        "the overseer is one of the makers"
    );
    assert!(
        !driver::attention::waits_for_the_overseer(&[step(vec![overseer(), Maker::Owner])]),
        "the owner's wait comes first"
    );
    let items = Waited::Precondition {
        on: decide::Condition::Is {
            block: "dependencies".into(),
            value: "merged".to_string(),
        },
        by: vec![Maker::Outside {
            source: DEPENDENCIES.to_string(),
        }],
    };
    assert!(
        !driver::attention::waits_for_the_overseer(std::slice::from_ref(&items)),
        "items alone are not the overseer's"
    );
    assert!(driver::attention::waits_for_the_overseer(&[
        items,
        step(vec![overseer()])
    ]));
}

/// What the overseer cannot do is handed to the owner, who ends it.
// Fails where the owner's wait is not there once the overseer wrote `owner`, where it is there before, where it is not
// ended by the owner writing `owner_done`, or where the overseer is still told of the work.
#[test]
fn a_step_the_overseer_hands_to_the_owner_waits_on_the_owner_until_they_write_that_it_is_done() {
    let mut h = harness();
    let (_, w) = h.add(new_item("step", &[], "outside"));
    h.let_on(w);
    assert_eq!(owner_waits(&h, w), vec![]);
    write(&mut h, w, "outside_step", "owner");
    let (at, _) = waited(&h, w);
    assert_eq!(at, "D1");
    let waits = owner_waits(&h, w);
    assert_eq!(waits.len(), 1, "{waits:?}");
    assert_eq!(
        waits[0].ends,
        Ends::Write {
            block: "owner_done".into(),
            value: Some("done".to_string()),
        }
    );
    assert_eq!(heeds(&h, w), vec![Heed::ForAPerson { work: w }]);
    let todos = write(&mut h, w, "owner_done", "done");
    assert_eq!(rounds(&todos), [(w, "D1".to_string(), 1)]);
    h.hands_in(w, &[("step_done", None)]);
    assert_eq!(h.decision(w), Decision::Ended(End::Merged));
    assert_eq!(owner_waits(&h, w), vec![]);
}

// Fails where writing `done` after `owner` leaves the work at the cell that waits for the owner.
#[test]
fn a_step_handed_to_the_owner_is_done_all_the_same_where_the_overseer_writes_done_after_all() {
    let mut h = harness();
    let (_, w) = h.add(new_item("step", &[], "outside"));
    h.let_on(w);
    write(&mut h, w, "outside_step", "owner");
    assert_eq!(owner_waits(&h, w).len(), 1);
    let todos = write(&mut h, w, "outside_step", "done");
    assert_eq!(rounds(&todos), [(w, "D2".to_string(), 1)]);
    assert_eq!(owner_waits(&h, w), vec![]);
    h.hands_in(w, &[("step_done", None)]);
    assert_eq!(h.decision(w), Decision::Ended(End::Merged));
}

/// What is refused.
// Fails where the block is written after the work merged, with a value it does not have, or where a person may write
// another block a source outside the work writes.
#[test]
fn a_person_writes_the_overseers_block_but_not_after_the_work_merged_nor_with_another_value() {
    let mut h = harness();
    let (_, w) = h.add(new_item("step", &[], "outside"));
    h.let_on(w);
    let why = h.refused(|d, now| {
        d.happened(now, w, wrote("outside_step", Outsider::Person, Some("maybe")))
            .map(|_| ())
    });
    assert!(
        matches!(
            why,
            Failed::Refused {
                refused: Refused::NotAValue { .. },
                ..
            }
        ),
        "{why:?}"
    );
    let why = h.refused(|d, now| {
        d.happened(now, w, wrote("dependencies", Outsider::Person, Some(READY)))
            .map(|_| ())
    });
    assert!(
        matches!(
            why,
            Failed::Refused {
                refused: Refused::NotTheirs { .. },
                ..
            }
        ),
        "{why:?}"
    );
    write(&mut h, w, "outside_step", "done");
    h.hands_in(w, &[("step_done", None)]);
    let why = h.refused(|d, now| {
        d.happened(now, w, wrote("outside_step", Outsider::Person, Some("done")))
            .map(|_| ())
    });
    assert!(
        matches!(
            why,
            Failed::Refused {
                refused: Refused::HasEnded(End::Merged),
                ..
            }
        ),
        "{why:?}"
    );
}

// Fails where a step waiting for an item that is not going on, and for the overseer, is told as waiting for the item
// alone, so that the overseer is left to guess it is theirs, or is told twice.
#[test]
fn a_step_that_waits_for_an_item_not_going_on_is_the_overseers_and_told_once() {
    let mut h = harness();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (_, w) = h.add(new_item("step", &[a], "outside"));
    h.let_on(w);
    assert_eq!(
        heeds(&h, w),
        vec![Heed::ForTheOverseer {
            work: w,
            blocks: vec!["outside_step".to_string()],
            items: vec![a],
        }]
    );
}

// Fails where an item that waits for a step that waits for the overseer is told as waiting for items none of which is
// going on, the overseer being told of it by a line of its own.
#[test]
fn an_item_waiting_for_a_step_that_waits_for_the_overseer_is_not_told_as_waiting_for_a_stuck_item() {
    let mut h = harness();
    let (step, ws) = h.add(new_item("step", &[], "outside"));
    let (_, wb) = h.add(new_item("b", &[step], "short"));
    h.let_on(ws);
    h.let_on(wb);
    assert_eq!(
        heeds(&h, ws),
        vec![Heed::ForTheOverseer {
            work: ws,
            blocks: vec!["outside_step".to_string()],
            items: vec![],
        }]
    );
    assert_eq!(heeds(&h, wb), vec![]);
}
