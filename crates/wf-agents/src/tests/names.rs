//! The engine's part of the guard of names. What the engine itself declares (its sources, acts, tools, texts and
//! values) is the program's own and is not a name of a flow, so the guard, which is the code of the crate
//! `repo_rules`, is given it here.

use super::has_of;

#[test]
fn no_source_names_a_cell_line_group_or_block_of_a_flow() {
    let found = repo_rules::names::findings(&has_of);
    assert!(
        found.is_empty(),
        "these sources name a cell, a line, a group or a block of a flow, which the code reads from the flow's \
         definition instead, or mark a word of an external format that they do not need:\n{}",
        found.join("\n")
    );
}
