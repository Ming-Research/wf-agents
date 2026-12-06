//! Where a work ends: as a cell that ends it finishes (decision `a-work-ends-only-by-a-cell-that-ends-it`), as the
//! merge, the conclusion of a study and the delivery of an item do, and never by its last cell alone. A work no cell of
//! which ends it, as the keeping of a project's items, goes on for good: once its last cell has dealt with what ran it,
//! the work waits there for a new version of what runs that cell, and the next one runs it again.

use super::*;

/// A learning cell that a new session runs, and a keeping cell after it that what happens in the project runs, both
/// written from outside the work: as the architect's, no cell of it ends the work.
fn keeping() -> World {
    let mut w = World::unending(vec![
        cell("learn", &["session"], &["notes"]),
        cell("keep", &["happened"], &["notes"]),
    ]);
    w.written_outside("session", "session");
    w.written_outside("happened", "happened");
    w
}

// A work whose last cell ends nothing has not ended once that cell has finished: it waits at the cell for a new version
// of what runs it, from the source that writes it, and the next one runs the cell again, given what it consumed before.
// Fails where the last cell's finish ends the work, as it did while every work ended at its last cell.
#[test]
fn a_work_whose_last_cell_ends_nothing_does_not_end_as_that_cell_finishes_and_its_next_new_datum_runs_it_again() {
    let mut w = keeping();
    w.outside_writes("session");
    w.run("learn", &[("notes", Matters)]);
    let first = w.outside_writes("happened");
    w.run("keep", &[("notes", Matters)]);
    assert_eq!(decide::ended(w.flow.ending(), &w.records), None);
    let waits = wait(
        "keep",
        vec![Waited::New {
            block: "happened".into(),
            by: vec![Maker::Outside {
                source: "happened".to_string(),
            }],
        }],
    );
    assert_eq!(w.decide(), waits);
    let second = w.outside_writes("happened");
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "keep");
    assert_eq!(because, vec![changed("happened", Some(first), false)]);
    w.run("keep", &[("notes", Matters)]);
    assert_eq!(
        w.decide(),
        waits,
        "the version {second:?} is dealt with, and the work waits again"
    );
    // A cancel still ends it, as it ends any work.
    w.cancel();
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
}

// A work ends as soon as a cell that ends it has a run that finished, whatever came before it, and the walk reads the
// end from those cells alone: the same records on a flow whose cells end nothing leave the work going on. Fails where
// the end is read from the last cell's finish, or a cell that ends the work is not read as ending it.
#[test]
fn a_work_ends_as_a_cell_that_ends_it_finishes_and_only_then() {
    let mut w = World::with_gate(vec![cell("write", &["request"], &["text"])]);
    w.person_writes("request");
    w.run("write", &[("text", Matters)]);
    assert_eq!(w.decide(), resting());
    w.says(support::GATE, true);
    w.run("merge", &[]);
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
    assert_eq!(
        decide::ended(&[], &w.records),
        None,
        "with no cell that ends it, the merge's finish ends nothing"
    );
}
