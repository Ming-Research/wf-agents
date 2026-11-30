//! Which blocks of the engineer's flow its cells hold as written in a dialogue: the check of a return sends back a
//! return that hands such a block in as changing nothing in meaning (decision `unchanged-is-refused-where-it-cannot-hold`)
//! by the compiled flow's `dialogues` and `judges` alone, so that a block the flow's files make a dialogue and the
//! compiled cell does not hold as one is handed in unchecked.
//!
//! The reference is the definition in the design document `data-and-context`, 36, read from the flow's files and not
//! from the compiler: a dialogue is a datum two cells write and both watch by its name, not as one of a group.

use std::collections::BTreeMap;

use decide::BlockId;

use super::engineer;

#[test]
fn every_cell_that_writes_and_watches_a_block_with_another_holds_it_as_a_dialogue() {
    let flow = engineer();
    let cells = flow.flow.cells();
    // Each block that cells write and watch, with those cells.
    let mut shared: BTreeMap<&BlockId, Vec<usize>> = BTreeMap::new();
    for (i, cell) in cells.iter().enumerate() {
        // What a cell watches as one of a group, such as the plan its makers bring up to date, is no datum it watches by
        // its name, and so no dialogue.
        let by_name = |b: &&BlockId| cell.runs_on.contains(b) && !cell.groups.values().any(|g| g.contains(b));
        for block in cell.outputs.iter().filter(by_name) {
            shared.entry(block).or_default().push(i);
        }
    }
    let mut unheld = Vec::new();
    let mut seen = String::new();
    for (block, by) in shared.iter().filter(|(_, by)| by.len() >= 2) {
        for &i in by {
            let cell = &cells[i];
            let held = match (cell.dialogues.contains_key(block), cell.judges.contains_key(block)) {
                (true, true) => "both",
                (true, false) => "maker",
                (false, true) => "judge",
                (false, false) => "none",
            };
            seen.push_str(&format!("{block}: {} {held}\n", cell.id));
            if held == "none" {
                unheld.push(format!(
                    "{} writes and watches {block} with {} more and holds it as none",
                    cell.id,
                    by.len() - 1
                ));
            }
        }
    }
    eprintln!("{seen}");
    assert!(unheld.is_empty(), "{unheld:#?}\n{seen}");
}
