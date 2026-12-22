//! A changed flow walked on the same records.

use super::*;

#[test]
fn a_cell_new_to_the_flow_has_consumed_nothing_and_runs_for_what_has_a_version_when_the_walk_reaches_it() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &["p"]), cell("b", &["brief"], &[])]);
    w.person_writes("brief");
    let p = w.run("a", &[("p", Matters)]);
    w.run("b", &[]);
    w.install(vec![
        cell("a", &["brief"], &["p"]),
        cell("new", &["p"], &[]),
        cell("b", &["brief"], &[]),
        gate(),
    ]);
    assert_eq!(w.decide(), runs("new", first(&["p"]), &[("p", Some(p))]));
}

#[test]
fn what_a_cell_taken_out_of_the_flow_wrote_stays_current() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &["p"]), cell("b", &["p"], &[])]);
    w.person_writes("brief");
    let p = w.run("a", &[("p", Matters)]);
    w.run("b", &[]);
    w.install(vec![cell("b", &["p"], &[]), cell("c", &["p"], &[]), gate()]);
    assert_eq!(w.decide(), runs("c", first(&["p"]), &[("p", Some(p))]));
}

// A datum taken out of the flow with the only cell that watched it: its versions and the run's `dealt_with` that names
// it stay in the records, and the walk of the changed flow neither fails on them nor runs a cell for them.
#[test]
fn a_datum_taken_out_of_the_flow_leaves_its_versions_in_the_records_and_runs_no_cell() {
    let mut w = World::with_gate(vec![cell("a", &["old"], &[]), cell("b", &["brief"], &[])]);
    w.person_writes("old");
    w.person_writes("brief");
    w.run("a", &[]);
    w.run("b", &[]);
    assert_eq!(w.decide(), resting());
    w.install(vec![cell("b", &["brief"], &[]), gate()]);
    assert_eq!(w.decide(), resting());
}

#[test]
fn a_run_at_rest_of_a_cell_taken_out_of_the_flow_is_abandoned() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[]), cell("b", &["brief"], &[])]);
    w.person_writes("brief");
    w.run("a", &[]);
    let b = w.start("b");
    w.returns("b");
    w.install(vec![cell("a", &["brief"], &[]), gate()]);
    assert_eq!(w.decide(), abandon("b", b, Abandoning::NoLongerApplies));
    w.abandon();
    assert_eq!(w.decide(), resting());
}

#[test]
fn a_changed_specification_runs_its_cell_when_the_owner_says_it_matters_and_not_otherwise() {
    let mut w = World::with_gate(vec![cell("design", &["design's specification"], &[])]);
    let s1 = w.outside_writes("design's specification");
    w.run("design", &[]);
    w.outside_writes_not_mattering("design's specification");
    assert_eq!(w.decide(), resting());
    let s3 = w.outside_writes("design's specification");
    assert_eq!(
        w.decide(),
        runs(
            "design",
            vec![changed("design's specification", Some(s1), false)],
            &[("design's specification", Some(s3))]
        )
    );
}

#[test]
fn a_hurry_recorded_before_a_move_reads_by_the_name_the_move_gave_its_block_and_one_after_it_as_recorded() {
    let mut records = decide::Records::default();
    for at in [3, 9] {
        records.push_hurried(decide::Hurried {
            run: RunId(1),
            block: "old".into(),
            version: Seq(2),
            at: Seq(at),
        });
    }
    let reading = decide::Reading {
        cells: BTreeMap::new(),
        blocks: BTreeMap::from([(BlockId::from("old"), BlockId::from("new"))]),
    };
    reading.read(&mut records, Seq(5));
    assert_eq!(records.hurried[0].block, BlockId::from("new"));
    assert_eq!(records.hurried[1].block, BlockId::from("old"));
}

// A cell of an earlier flow watched only `brief`; the later one watches `note` as well.
fn watches_note_too() -> (World, Seq) {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    let note = w.person_writes("note");
    w.run("a", &[]);
    w.install(vec![cell("a", &["brief", "note"], &[]), gate()]);
    (w, note)
}

#[test]
fn a_new_watch_runs_no_cell_for_a_version_written_before_its_last_finished_run() {
    let (w, _) = watches_note_too();
    assert_eq!(w.decide(), resting());
}

#[test]
fn a_new_watch_runs_its_cell_for_a_version_written_after_its_last_finished_run() {
    let (mut w, _) = watches_note_too();
    let later = w.person_writes("note");
    let Decision::Run { cell, basis, .. } = w.decide() else {
        panic!("{:?}", w.decide());
    };
    assert_eq!((cell.as_str(), basis[&BlockId::from("note")]), ("a", Some(later)));
}

#[test]
fn a_run_abandoned_before_a_new_watch_covers_nothing() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    let note = w.person_writes("note");
    w.start("a");
    w.returns("a");
    w.install(vec![cell("b", &["brief"], &[]), gate()]);
    w.abandon();
    w.install(vec![cell("a", &["brief", "note"], &[]), gate()]);
    let Decision::Run { cell, basis, .. } = w.decide() else {
        panic!("{:?}", w.decide());
    };
    assert_eq!((cell.as_str(), basis[&BlockId::from("note")]), ("a", Some(note)));
}

// Each entry of a dialogue is dealt with on its own: one nobody has dealt with is not covered by a run that did not
// watch the block.
#[test]
fn a_new_watch_leaves_an_entry_of_a_dialogue_to_be_dealt_with() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.dialogue("talk");
    w.person_writes("brief");
    let entry = w.person_writes("talk");
    w.run("a", &[]);
    w.install(vec![cell("a", &["brief", "talk"], &[]), gate()]);
    let Decision::Run { cell, basis, .. } = w.decide() else {
        panic!("{:?}", w.decide());
    };
    assert_eq!((cell.as_str(), basis[&BlockId::from("talk")]), ("a", Some(entry)));
}
