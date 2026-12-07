//! What the view shows agrees with what the walk decides on the same records.

use super::*;

/// The work after a row of changes, taken at each step.
fn steps() -> Vec<World> {
    let mut out = Vec::new();
    let mut w = planned();
    out.push(planned());
    w.person_writes("background");
    w.run("research", &[("plan", Matters)]);
    w.start("implement");
    w.returns("implement");
    w.person_writes("background");
    let mut snapshot = planned();
    snapshot.records = w.records.clone();
    out.push(snapshot);
    out.push(w);
    out
}

#[test]
fn the_views_decision_is_what_the_walk_decides() {
    for w in steps() {
        assert_eq!(seen(&w).decision, w.decide());
    }
}

// The context manager reads the versions each datum is told by from the view, in place of reading them again: they are
// the versions as the walk reads them by the flow, with each point the owner ruled on marked.
#[test]
fn the_views_versions_are_those_as_the_walk_reads_them_by_the_flow() {
    for w in steps() {
        assert_eq!(seen(&w).blocks, decide::ruled_versions(&w.flow, &w.records));
    }
}

/// A review that judges the implementation in the dialogue `opinions`, whose two points the owner ruled on by setting
/// the verdict, the implementation having answered the first in a run whose code does not matter; then a note of the
/// owner's in the dialogue.
fn ruled() -> World {
    let mut review = cell("review", &["code", "opinions"], &["verdict", "opinions"]);
    review.verdicts = std::collections::BTreeMap::from([(
        "verdict".into(),
        decide::Verdict {
            fails: "no".to_string(),
            dialogue: "opinions".into(),
        },
    )]);
    let cells = vec![cell("implement", &["plan", "opinions"], &["code", "opinions"]), review];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    w.run("implement", &[("code", DoesNotMatter), ("opinions", Matters)]);
    w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    w.person_sets("verdict", "yes");
    w.person_writes("opinions");
    w
}

// A page that shows some of a work's blocks reads their versions alone, and they are what the reading of every block
// gives of them, by the flow, each point the owner ruled on marked, and with no flow alike: of each block alone, of all
// at once, and of a block with no version none. Fails where reading some blocks gives another version, meaning or
// ruling than reading them all, as a reading that marked no point ruled would.
#[test]
fn the_versions_of_some_blocks_are_what_the_reading_of_every_block_gives_of_them() {
    for w in steps().into_iter().chain([ruled()]) {
        let every = decide::ruled_versions(&w.flow, &w.records);
        let blocks: Vec<BlockId> = every.keys().cloned().collect();
        for block in &blocks {
            let alone = decide::ruled_versions_of_blocks(&w.flow, &w.records, std::slice::from_ref(block));
            assert_eq!(alone.get(block), every.get(block), "{block:?}");
        }
        assert_eq!(decide::ruled_versions_of_blocks(&w.flow, &w.records, &blocks), every);
        assert_eq!(
            decide::versions_of_blocks(&w.records, &blocks),
            decide::versions(&w.records)
        );
        let none = BlockId::from("no_such_block");
        assert!(decide::ruled_versions_of_blocks(&w.flow, &w.records, std::slice::from_ref(&none)).is_empty());
    }
    let w = ruled();
    let opinions = BlockId::from("opinions");
    let read = decide::ruled_versions_of_blocks(&w.flow, &w.records, std::slice::from_ref(&opinions));
    assert!(
        read[&opinions].iter().any(|v| v.ruled),
        "a point the owner ruled on: {read:?}"
    );
}

#[test]
fn what_a_cell_needs_is_the_reasons_the_walk_gives_when_it_runs_that_cell() {
    let mut w = planned();
    let background = w.person_writes("background");
    w.run("research", &[("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.person_writes("background");
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("the walk runs nothing: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "research");
    assert_eq!(cell_of(&w, "research").needs, because);
    assert_eq!(
        because,
        vec![Cause::Changed {
            block: "background".into(),
            was: Some(background),
            worked: Some(background),
            behind: false,
        }]
    );
}
