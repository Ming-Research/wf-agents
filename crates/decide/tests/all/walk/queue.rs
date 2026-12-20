//! A block a cell takes as a queue, its new entries up to a bound (design document `data-and-context`, 8 and 17): a run
//! is told of the earliest new versions up to the bound alone, starts from the last of them, and so consumes only those
//! when it deals with the block; the later ones stay new and run the cell again. A run that consumes nothing, as one
//! abandoned, leaves every one new, and what comes while a run is under way is not told to it.

use std::num::NonZeroU32;

use super::*;

/// A cell that what happens in a project runs, taking it as a queue of so many, written from outside the work: as the
/// architect's, no cell of the work ends it.
fn keeping(most: u32) -> World {
    let mut keep = cell("keep", &["happened"], &["notes"]);
    keep.told_at_most = [(
        "happened".into(),
        NonZeroU32::new(most).expect("a bound of one at least"),
    )]
    .into();
    let mut w = World::unending(vec![keep]);
    w.written_outside("happened", "happened");
    w
}

/// The entries the source writes, one after another, each a version of `happened`.
fn entries(w: &mut World, count: usize) -> Vec<Seq> {
    (0..count).map(|_| w.outside_writes("happened")).collect()
}

/// The version of `happened` the decision runs `keep` from, which is the version its run is told of; a fault of the test
/// where the decision runs nothing.
fn told(w: &World) -> Option<Seq> {
    let Decision::Run { cell, basis, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "keep");
    basis[&BlockId::from("happened")]
}

/// What the work decides once `keep` has dealt with every entry: it waits there for the next one.
fn waits() -> Decision {
    wait(
        "keep",
        vec![Waited::New {
            block: "happened".into(),
            by: vec![Maker::Outside {
                source: "happened".to_string(),
            }],
        }],
    )
}

// A backlog of ten with a bound of eight: the first run is told of the first eight, and dealing with them consumes those
// alone; the next run, consuming from the eighth, is told of the last two; then each new one as it comes. Fails where a
// run is told of the latest, which would consume every entry of the backlog unread, or where the two left stay old.
#[test]
fn a_run_is_told_of_the_earliest_new_entries_up_to_its_bound_and_the_later_ones_run_the_cell_again() {
    let mut w = keeping(8);
    let written = entries(&mut w, 10);
    assert_eq!(told(&w), Some(written[7]));
    w.run("keep", &[("notes", Matters)]);
    let Decision::Run { because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(because, vec![changed("happened", Some(written[7]), false)]);
    assert_eq!(told(&w), Some(written[9]));
    w.run("keep", &[("notes", Matters)]);
    assert_eq!(w.decide(), waits());
    let next = w.outside_writes("happened");
    assert_eq!(told(&w), Some(next));
}

// Fewer new entries than the bound: the run is told of the latest, as of any block. Fails where the bound holds back a
// run that has room for every new entry.
#[test]
fn a_run_with_room_for_every_new_entry_is_told_of_the_latest() {
    let mut w = keeping(8);
    let written = entries(&mut w, 3);
    assert_eq!(told(&w), Some(written[2]));
    let mut w = keeping(3);
    let written = entries(&mut w, 3);
    assert_eq!(told(&w), Some(written[2]));
}

// A run told of the first eight that is abandoned consumes nothing: the next run is told of the same eight. Fails where
// an abandoned run counts what it was told of as dealt with.
#[test]
fn a_run_abandoned_after_being_told_of_the_earliest_entries_consumes_none_and_the_next_is_told_of_them_again() {
    let mut w = keeping(8);
    let written = entries(&mut w, 10);
    let run = w.start("keep");
    assert_eq!(
        w.records.started.last().map(|s| s.basis[&BlockId::from("happened")]),
        Some(Some(written[7]))
    );
    w.stopped(run);
    let at = w.tick();
    w.records.push_abandoned(Abandoned {
        run,
        at,
        guarded: false,
        why: None,
    });
    assert_eq!(told(&w), Some(written[7]));
    let Decision::Run { because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(because, vec![changed("happened", None, false)]);
}

// Entries written while a run is under way are not told to it, whatever its bound leaves room for: dealing with the
// block consumes what it was told of, and the entries that came meanwhile run the cell again. Fails where they are
// consumed unseen.
#[test]
fn entries_written_while_a_run_is_under_way_are_not_consumed_by_it() {
    let mut w = keeping(8);
    let written = entries(&mut w, 2);
    w.start("keep");
    let meanwhile = entries(&mut w, 2);
    w.finish("keep", &[("notes", Matters)]);
    let Decision::Run { because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(because, vec![changed("happened", Some(written[1]), false)]);
    assert_eq!(told(&w), Some(meanwhile[1]));
}
