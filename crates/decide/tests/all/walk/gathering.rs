//! A cell that gathers what runs it (decision a-cell-may-gather-what-runs-it): while every block new to it is one it
//! gathers, fewer of their versions are new than its count and the engine has not found the earliest waited long
//! enough, the work waits at it; a version that brings the count up, the engine's finding that the earliest waited long
//! enough, or anything else new to the cell runs it, given all that is new.

use std::num::NonZeroU32;

use decide::Gathers;

use super::*;

/// A cell `keep` that what the sources `happened` and `others` write and the owner's words `talks` run, gathering the
/// first two until so many of their versions are new; no cell of the work ends it, as none of the architect's does.
fn gathering(versions: u32) -> World {
    let mut keep = cell("keep", &["happened", "others", "talks"], &["notes"]);
    keep.gathers = Some(Gathers {
        blocks: vec!["happened".into(), "others".into()],
        versions: NonZeroU32::new(versions).expect("a count of one at least"),
    });
    let mut w = World::unending(vec![keep]);
    w.written_outside("happened", "happened");
    w.written_outside("others", "others");
    w.dialogue("talks");
    w
}

/// The work waits at `keep` while it gathers, the earliest version gathered at `since`, so many of them.
fn gathers(since: Seq, gathered: u32) -> Decision {
    wait("keep", vec![Waited::Gathering { since, gathered }])
}

/// Why `keep` runs and the versions its run starts from; a fault of the test where the decision runs nothing else.
fn runs_keep(w: &World) -> (Vec<Cause>, BTreeMap<BlockId, Option<Seq>>) {
    let Decision::Run { cell, because, basis } = w.decide() else {
        panic!("keep does not run: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "keep");
    (because, basis)
}

// One version of a block the cell gathers: the work waits, gathering it. Fails where it runs the cell at once, as every
// new version did before cells gathered.
#[test]
fn one_version_of_what_a_cell_gathers_makes_the_work_wait_at_it() {
    let mut w = gathering(3);
    let first = w.outside_writes("happened");
    assert_eq!(w.decide(), gathers(first, 1));
}

// The version that brings the count up runs the cell at once, from the latest of each block. Fails where the walk
// waits past the count, or the run starts from the earliest version gathered.
#[test]
fn the_version_that_brings_the_count_up_runs_the_cell_from_the_latest_of_each_block() {
    let mut w = gathering(3);
    let first = w.outside_writes("happened");
    let other = w.outside_writes("others");
    assert_eq!(w.decide(), gathers(first, 2));
    let last = w.outside_writes("happened");
    let (because, basis) = runs_keep(&w);
    assert_eq!(
        because,
        vec![changed("happened", None, false), changed("others", None, false)]
    );
    assert_eq!(basis[&BlockId::from("happened")], Some(last));
    assert_eq!(basis[&BlockId::from("others")], Some(other));
}

// The earliest version gathered is the earliest of every block gathered, and the count counts them all together. Fails
// where it reads one block alone.
#[test]
fn the_earliest_and_the_count_are_of_every_block_gathered_together() {
    let mut w = gathering(5);
    let first = w.outside_writes("others");
    w.outside_writes("happened");
    w.outside_writes("others");
    assert_eq!(w.decide(), gathers(first, 3));
}

// Something new to the cell that it does not gather runs it at once, with what it gathered among its reasons. Fails
// where the owner's words wait behind the gathering.
#[test]
fn something_new_the_cell_does_not_gather_runs_it_at_once_with_what_it_gathered() {
    let mut w = gathering(3);
    w.outside_writes("happened");
    let words = w.person_writes("talks");
    let (because, basis) = runs_keep(&w);
    assert_eq!(
        because,
        vec![changed("happened", None, false), changed("talks", None, false)]
    );
    assert_eq!(basis[&BlockId::from("talks")], Some(words));
}

// The engine's finding that the gathering is long enough, after the earliest version gathered, runs the cell; one from
// an earlier gathering, before the earliest version now new, does not. Fails where the finding is not read, or where
// any finding of the cell's runs it.
#[test]
fn a_finding_after_the_earliest_version_gathered_runs_the_cell_and_an_earlier_one_does_not() {
    let mut w = gathering(3);
    w.outside_writes("happened");
    w.gathered("keep");
    let (because, _) = runs_keep(&w);
    assert_eq!(because, vec![changed("happened", None, false)]);
    w.run("keep", &[("notes", Matters)]);
    let next = w.outside_writes("others");
    assert_eq!(w.decide(), gathers(next, 1));
}

// A paused work waits as paused, not as gathering: the pause holds the run whatever comes. The owner's words to the
// cell still run it, with what it gathered. Fails where a gathering hides the pause, or holds back the owner's words.
#[test]
fn a_paused_work_with_only_what_a_cell_gathers_new_is_paused_and_still_answers_the_owner() {
    let mut w = gathering(3);
    w.person_writes("talks");
    w.run("keep", &[("notes", Matters)]);
    w.outside_writes("happened");
    w.pause();
    assert_eq!(w.decide(), Decision::Paused { cell: "keep".into() });
    w.person_writes("talks");
    let (because, _) = runs_keep(&w);
    assert_eq!(because.len(), 2);
}

// A cell that takes what it gathers as a queue (design document `data-and-context`, 8) and whose gathering the engine
// found long enough is told the earliest new version alone; the versions it was not told stay new, and, having waited
// as long as the finding showed, run it again at once rather than gathering anew (item 6: once the finding is recorded,
// the cell runs for all that is new to it). Fails where the versions left by the queue's bound wait for a second
// finding, or where the run is told past the bound.
#[test]
fn what_a_queue_cell_was_not_told_after_its_gathering_was_long_enough_runs_it_again_at_once() {
    let mut keep = cell("keep", &["happened", "talks"], &["notes"]);
    keep.gathers = Some(Gathers {
        blocks: vec!["happened".into()],
        versions: NonZeroU32::new(5).expect("five"),
    });
    keep.told_at_most = [("happened".into(), NonZeroU32::new(1).expect("one"))].into();
    let mut w = World::unending(vec![keep]);
    w.written_outside("happened", "happened");
    w.dialogue("talks");
    let first = w.outside_writes("happened");
    let second = w.outside_writes("happened");
    let third = w.outside_writes("happened");
    assert_eq!(w.decide(), gathers(first, 3));
    w.gathered("keep");
    let (_, basis) = runs_keep(&w);
    assert_eq!(basis[&BlockId::from("happened")], Some(first));
    w.run("keep", &[("notes", Matters)]);
    let (_, basis) = runs_keep(&w);
    assert_eq!(basis[&BlockId::from("happened")], Some(second));
    w.run("keep", &[("notes", Matters)]);
    let (_, basis) = runs_keep(&w);
    assert_eq!(basis[&BlockId::from("happened")], Some(third));
}

// The engine's finding is of one cell's gathering (the table `gathered` in `db/schema.sql`: "the engine found a cell's
// gathering long enough"): a finding of another cell, made after the earliest version this cell gathers, does not run
// it. Fails where a finding of any cell is read as this cell's.
#[test]
fn a_finding_of_another_cells_gathering_does_not_run_a_cell_that_gathers() {
    let mut keep = cell("keep", &["happened"], &["notes"]);
    keep.gathers = Some(Gathers {
        blocks: vec!["happened".into()],
        versions: NonZeroU32::new(3).expect("three"),
    });
    let mut other = cell("other", &["elsewhere"], &["drafts"]);
    other.gathers = Some(Gathers {
        blocks: vec!["elsewhere".into()],
        versions: NonZeroU32::new(3).expect("three"),
    });
    let mut w = World::unending(vec![keep, other]);
    w.written_outside("happened", "happened");
    w.written_outside("elsewhere", "elsewhere");
    let first = w.outside_writes("happened");
    w.gathered("other");
    assert_eq!(w.decide(), gathers(first, 1));
}

// A version its writer says does not matter changes no meaning, so it runs no cell (decision meaning-told-by-the-writer)
// and is not counted among what the cell gathers, nor taken as the earliest gathered. Fails where the count or the
// earliest place reads every version written.
#[test]
fn versions_that_change_no_meaning_are_not_counted_among_what_a_cell_gathers() {
    let mut w = gathering(3);
    let first = w.outside_writes("happened");
    w.outside_writes_not_mattering("happened");
    w.outside_writes_not_mattering("happened");
    assert_eq!(w.decide(), gathers(first, 1));
    w.outside_writes("others");
    assert_eq!(w.decide(), gathers(first, 2));
}
