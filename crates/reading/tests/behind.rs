//! Whether every version new to a cell was written by a cell after it (`Reading::behind`), where the flow the records
//! are read against is not the flow they were made on: a cell a changed flow has taken out, which the records still
//! name as a writer. What each expects is taken from the design tree (decision every-way-round-has-a-limit), never from
//! the deciding code.

#[macro_use]
extern crate test_support;

// The tests use only part of the helper the tests of the deciding code share.
#[allow(dead_code)]
#[path = "../../decide/tests/support/mod.rs"]
mod support;

use reading::Reading;
use support::{Says::Matters, World, cell, gate};

// A version written by a cell after the one asked about is behind it, and one written by a cell the flow read against
// no longer has is not: where a cell stands in the flow cannot be said of one the flow lacks, so it is not taken as after,
// which a run would be stopped for as a way round. Fails where such a writer counts as after, or where the test's
// flow with the cell does not say behind.
#[test]
fn a_version_written_by_a_cell_a_changed_flow_has_taken_out_is_not_taken_as_written_after() {
    let design = || cell("design", &["plan"], &["plan"]);
    let mut w = World::with_gate(vec![design(), cell("revise", &["plan"], &["plan"])]);
    w.person_writes("plan");
    w.run("design", &[("plan", Matters)]);
    w.run("revise", &[("plan", Matters)]);
    let at = w.tick();
    let behind = |w: &World| Reading::new(&w.flow, &w.records).behind(&w.flow, 0, &"plan".into(), at);
    assert!(behind(&w), "the revision, after the design, wrote what is new to it");
    w.install(vec![design(), gate()]);
    assert!(!behind(&w), "the flow no longer has the cell that wrote it");
}
