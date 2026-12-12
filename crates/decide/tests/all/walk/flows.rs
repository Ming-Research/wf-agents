//! Cells that make no flow.

use decide::CellId;

use super::*;

/// The flow of these cells with no named tests, and no writer of a block but the cells.
fn flow(cells: Vec<Cell>) -> Result<Flow, FlowFault> {
    Flow::new(cells, BTreeMap::new(), BTreeMap::new())
}

#[test]
fn a_flow_of_no_cells_is_refused() {
    assert_eq!(flow(vec![]), Err(FlowFault::Empty));
}

#[test]
fn two_cells_of_one_name_are_refused() {
    let cells = vec![cell("a", &[], &[]), cell("a", &[], &[]), gate()];
    assert_eq!(flow(cells), Err(FlowFault::Twice("a".into())));
}

#[test]
fn a_condition_on_a_block_the_cell_itself_writes_is_refused_where_another_cell_writes_it_too() {
    let cells = vec![
        when("more", "yes", cell("a", &[], &["more"])),
        cell("b", &[], &["more"]),
        gate(),
    ];
    assert_eq!(flow(cells), Err(FlowFault::ConditionOnOwnOutput("a".into())));
}

#[test]
fn a_condition_on_a_block_the_cell_alone_writes_is_allowed() {
    let cells = vec![when("more", "yes", cell("a", &[], &["more"])), Cell::new("merge")];
    assert!(flow(cells).is_ok());
}

/// The merge, a cell that ends the work.
fn merge() -> Cell {
    let mut merge = Cell::new("merge");
    merge.ends = true;
    merge
}

#[test]
fn a_merge_with_a_condition_on_a_value_is_refused() {
    let cells = vec![cell("a", &[], &["more"]), when("more", "yes", merge())];
    assert_eq!(flow(cells), Err(FlowFault::EndHasCondition("merge".into())));
}

#[test]
fn a_merge_with_a_condition_on_a_named_test_is_refused() {
    let cells = vec![cell("a", &[], &[]), on_test("t", merge())];
    assert_eq!(flow(cells), Err(FlowFault::EndHasCondition("merge".into())));
}

// A work ends only as a cell that ends it finishes, so the last such cell always runs where the walk comes to it,
// wherever it stands: it takes no condition, and a cell after it that ends nothing may be passed like any other and holds
// the end of nothing. A cell that ends the work before the last one may take a condition, as the walk passes it where it
// does not hold and comes to the last. Fails where the last cell that ends the work and stands before another cell takes
// a condition, or where a cell that ends nothing is held to the rule for its place alone.
#[test]
fn the_last_cell_that_ends_the_work_has_no_condition_wherever_it_stands_and_a_last_cell_that_ends_nothing_may() {
    let cells = vec![
        cell("a", &[], &["more"]),
        when("more", "yes", merge()),
        cell("b", &[], &[]),
    ];
    assert_eq!(flow(cells), Err(FlowFault::EndHasCondition("merge".into())));
    let cells = vec![cell("a", &[], &["more"]), when("more", "yes", Cell::new("keep"))];
    let flow = flow(cells).expect("a last cell that ends nothing may have a condition");
    assert!(flow.ending().is_empty());
    let ends = Flow::new(vec![cell("a", &[], &[]), merge()], BTreeMap::new(), BTreeMap::new()).expect("a flow");
    assert_eq!(ends.ending(), [CellId::from("merge")]);
}

// Fails where a cell that ends the work and has a later cell that ends it takes no condition, or where the flow whose
// last cell that ends the work takes one is taken.
#[test]
fn a_cell_that_ends_the_work_may_take_a_condition_where_a_later_one_that_ends_it_takes_none() {
    let cells = vec![cell("a", &[], &["more"]), when("more", "yes", merge()), second_merge()];
    let made = flow(cells).expect("an earlier cell that ends the work may have a condition");
    assert_eq!(made.ending(), [CellId::from("merge"), CellId::from("again")]);
    let cells = vec![cell("a", &[], &["more"]), merge(), when("more", "yes", second_merge())];
    assert_eq!(flow(cells), Err(FlowFault::EndHasCondition("again".into())));
}

/// A second cell that ends the work, after the first.
fn second_merge() -> Cell {
    let mut again = Cell::new("again");
    again.ends = true;
    again
}
