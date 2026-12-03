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
