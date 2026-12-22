//! What a cell's rounds run on: how far above its item's level its line runs, and no reasoning effort of the cell's own.

use flow::FaultKind;

use crate::support::{compiled, edit, faults, set, valid};

/// The cell of the compiled definition.
fn spec<'a>(flow: &'a flow::Compiled, id: &str) -> &'a flow::CellSpec {
    flow.cells
        .iter()
        .find(|c| c.id.as_str() == id)
        .expect("the cell is compiled")
}

// How hard a round thinks is its level's, set beside the level's model, and a cell that names an effort is refused: it
// would be in force nowhere. Fails where a cell's file may hold one.
#[test]
fn a_cell_that_names_a_reasoning_effort_is_refused() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "outputs = [\"plan\"]",
        "outputs = [\"plan\"]\neffort = \"high\"",
    );
    match &faults(&source)[..] {
        [fault] => {
            assert_eq!(fault.file, "cells/plan.toml");
            assert!(matches!(fault.what, FaultKind::Unreadable { .. }), "{fault:?}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_cell_runs_as_many_levels_above_its_item_s_as_its_line_says() {
    let source = set(valid(), "lines/review.toml", "levels_above = 1");
    let flow = compiled(&source);
    assert_eq!(
        spec(&flow, "judge").levels_above,
        1,
        "the judge is on the line that runs above"
    );
    assert_eq!(
        spec(&flow, "plan").levels_above,
        0,
        "a line runs at its item's level unless it says so"
    );
    assert_eq!(spec(&flow, "check").levels_above, 0, "an engine cell is on no line");
}
