//! What a cell's rounds run on: the reasoning effort the cell sets, and how far above its item's level its line runs.

use flow::{Effort, FaultKind};

use crate::support::{at, compiled, edit, faults, set, valid};

/// The cell of the compiled definition.
fn spec<'a>(flow: &'a flow::Compiled, id: &str) -> &'a flow::CellSpec {
    flow.cells
        .iter()
        .find(|c| c.id.as_str() == id)
        .expect("the cell is compiled")
}

#[test]
fn an_agent_cell_runs_at_the_effort_it_sets_and_one_that_sets_none_is_refused() {
    let source = edit(valid(), "cells/plan.toml", "effort = \"high\"", "effort = \"xhigh\"");
    let flow = compiled(&source);
    assert_eq!(spec(&flow, "plan").effort, Some(Effort::Xhigh));
    assert_eq!(spec(&flow, "judge").effort, Some(Effort::High));
    assert_eq!(spec(&flow, "check").effort, None, "an engine cell runs at none");
    assert_eq!(Effort::Xhigh.name(), "xhigh");
    let source = edit(valid(), "cells/plan.toml", "effort = \"high\"\n", "");
    assert_eq!(faults(&source), [at("cells/plan.toml", "effort", FaultKind::NoEffort)]);
}

#[test]
fn an_effort_the_command_line_does_not_name_is_refused_and_so_is_an_engine_cell_s() {
    let source = edit(valid(), "cells/plan.toml", "effort = \"high\"", "effort = \"highest\"");
    match &faults(&source)[..] {
        [fault] => {
            assert_eq!(fault.file, "cells/plan.toml");
            assert!(matches!(fault.what, FaultKind::Unreadable { .. }), "{fault:?}");
        }
        other => panic!("{other:?}"),
    }
    let source = edit(
        valid(),
        "cells/check.toml",
        "act = \"check\"",
        "act = \"check\"\neffort = \"high\"",
    );
    assert_eq!(
        faults(&source),
        [at("cells/check.toml", "effort", FaultKind::EngineHasEffort)]
    );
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
