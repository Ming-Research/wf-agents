//! Which cells take a slot of their work's project for each round: an agent's cell, unless its file says
//! `takes_slot = false`; an engine's cell's act never does. Whether a cell is an agent's is told apart from its slot.

use crate::support::{compiled, edit, valid};

/// Whether the cell of the compiled flow takes a slot, and whether an agent carries it out, as the walk reads them.
fn slot_and_agent(flow: &flow::Compiled, id: &str) -> (bool, bool) {
    let cell = &flow.flow.cells()[flow.flow.place(&id.into()).expect("the cell")];
    (cell.slot, cell.agent)
}

// An agent's cell takes a slot unless it says it takes none, and stays an agent's cell either way; an engine's cell
// takes none and is no agent's, whatever it says. Fails where an agent's cell that says nothing takes no slot, one that
// says `takes_slot = false` takes one, or where taking no slot makes a cell read as the engine's.
#[test]
fn an_agent_s_cell_takes_a_slot_unless_it_says_it_takes_none_and_an_engine_s_takes_none() {
    let flow = compiled(&valid());
    assert_eq!(slot_and_agent(&flow, "plan"), (true, true));
    assert_eq!(slot_and_agent(&flow, "check"), (false, false));
    let source = edit(
        valid(),
        "cells/plan.toml",
        "effort = \"high\"",
        "effort = \"high\"\ntakes_slot = false",
    );
    assert_eq!(slot_and_agent(&compiled(&source), "plan"), (false, true));
    let source = edit(
        valid(),
        "cells/check.toml",
        "act = \"check\"",
        "act = \"check\"\ntakes_slot = true",
    );
    assert_eq!(slot_and_agent(&compiled(&source), "check"), (false, false));
}
