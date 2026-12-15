//! Corners of the limit of leaves beside `leaves`: what the row of returns that left a version is read against. The
//! rule is the one of the item's plan: a cell is held at an entering for nothing but versions of blocks that run it
//! when each of its last `leaves` returns that asked for no call was woken for each of those blocks and was told the
//! version the entering starts from; a version that changes nothing in meaning is no new data.

use std::num::NonZeroU32;

use super::*;

fn pair() -> World {
    let mut w = World::unending(vec![cell("keep", &["a", "b"], &[])]);
    w.person_writes("a");
    w.person_writes("b");
    w
}

/// The cell's round is under way for what is new to it, and its return deals with nothing.
fn deals_with_nothing(w: &mut World) {
    w.start("keep");
    w.finish_dealing("keep", &[], &[]);
}

fn runs(w: &World) -> bool {
    matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "keep")
}

fn left(blocks: &[&str], runs: u32) -> Decision {
    wait(
        "keep",
        vec![Waited::Left {
            blocks: blocks.iter().map(|b| (*b).into()).collect(),
            runs,
        }],
    )
}

#[test]
fn a_cell_entered_for_two_blocks_is_held_for_both_when_its_last_returns_each_left_both() {
    let mut w = pair();
    for _ in 0..3 {
        assert!(runs(&w));
        deals_with_nothing(&mut w);
    }
    assert_eq!(w.decide(), left(&["a", "b"], 3));
}

#[test]
fn a_return_that_was_not_woken_for_one_of_the_blocks_ends_the_row_for_both() {
    // The first run is woken for `b` alone; `a` is written after it, so the next two runs are woken for both.
    let mut w = World::unending(vec![cell("keep", &["a", "b"], &[])]);
    w.person_writes("b");
    deals_with_nothing(&mut w);
    w.person_writes("a");
    deals_with_nothing(&mut w);
    deals_with_nothing(&mut w);
    assert!(
        runs(&w),
        "only two returns were woken for `a` and `b` together; the first was not woken for `a`"
    );
    deals_with_nothing(&mut w);
    assert_eq!(w.decide(), left(&["a", "b"], 3));
}

#[test]
fn a_cell_with_a_limit_of_one_is_held_after_its_first_return_that_left_the_version() {
    let mut keep = cell("keep", &["waits"], &[]);
    keep.leaves = 1;
    let mut w = World::unending(vec![keep]);
    w.person_writes("waits");
    assert!(runs(&w));
    deals_with_nothing(&mut w);
    assert_eq!(w.decide(), left(&["waits"], 1));
}

#[test]
fn a_cells_own_limit_of_leaves_is_the_count_not_a_fixed_three() {
    let mut keep = cell("keep", &["waits"], &[]);
    keep.leaves = 5;
    let mut w = World::unending(vec![keep]);
    w.person_writes("waits");
    for _ in 0..4 {
        assert!(runs(&w));
        deals_with_nothing(&mut w);
    }
    assert!(runs(&w), "four returns left the version, the limit is five");
    deals_with_nothing(&mut w);
    assert_eq!(w.decide(), left(&["waits"], 5));
}

#[test]
fn a_queue_cell_told_a_next_version_each_time_is_not_held_but_one_told_the_same_version_is() {
    let queue = || {
        let mut keep = cell("keep", &["waits"], &[]);
        keep.told_at_most
            .insert("waits".into(), NonZeroU32::new(1).expect("one"));
        let mut w = World::unending(vec![keep]);
        for _ in 0..6 {
            w.person_writes("waits");
        }
        w
    };
    // Each run deals with the version it was told: the next return is told the next version, which is new data.
    let mut w = queue();
    for _ in 0..5 {
        assert!(runs(&w));
        w.start("keep");
        w.finish_dealing("keep", &["waits"], &[]);
    }
    assert!(runs(&w), "each return was told another version of the queue");
    // Each run leaves the version it was told: the same version, the first of the queue, three times.
    let mut w = queue();
    for _ in 0..3 {
        assert!(runs(&w));
        deals_with_nothing(&mut w);
    }
    assert_eq!(w.decide(), left(&["waits"], 3));
}

#[test]
fn a_cell_held_holds_the_work_at_it_though_a_later_cell_has_something_new() {
    let mut w = World::unending(vec![cell("keep", &["waits"], &[]), cell("later", &["happened"], &[])]);
    w.person_writes("waits");
    for _ in 0..3 {
        deals_with_nothing(&mut w);
    }
    w.person_writes("happened");
    assert_eq!(w.decide(), left(&["waits"], 3));
}

#[test]
fn a_paused_work_whose_cell_is_held_for_leaving_says_the_wait_not_the_pause() {
    let mut w = World::unending(vec![cell("keep", &["waits"], &[])]);
    w.person_writes("waits");
    for _ in 0..3 {
        deals_with_nothing(&mut w);
    }
    w.pause();
    assert_eq!(w.decide(), left(&["waits"], 3));
}

// A person's version, and a version from outside the work, always change the meaning of a block, whatever their entry
// says: they are new data (the walk's tests of inputs). Only a run can hand in a version as changing nothing.
#[test]
fn a_version_a_run_hands_in_as_changing_nothing_is_no_new_data_and_the_hold_stands() {
    let mut w = World::unending(vec![cell("other", &["go"], &["waits"]), cell("keep", &["waits"], &[])]);
    w.person_writes("waits");
    for _ in 0..3 {
        deals_with_nothing(&mut w);
    }
    assert_eq!(w.decide(), left(&["waits"], 3));
    w.person_writes("go");
    w.run("other", &[("waits", DoesNotMatter)]);
    assert_eq!(
        w.decide(),
        left(&["waits"], 3),
        "a version that changes nothing in meaning is not new to the cell, so the entering is for what it left"
    );
    w.person_writes("waits");
    assert!(runs(&w), "a person's version of what it left is new data");
}
