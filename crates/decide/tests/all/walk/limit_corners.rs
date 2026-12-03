//! Corners of the limit of ways round beside `limit`: what counts as one send back, and what a row of sends back does
//! not depend on. The count's definition is the design tree's decision `every-way-round-has-a-limit` and the item's
//! background: a cell sends another back by a run that wrote a version of a block that runs it, changing the block's
//! meaning, and the cell's runs in a row each do so. Each run below is the one the walk decides on at that point.

use super::*;

fn waits_for(by: &str, runs: u32) -> Decision {
    wait("implement", vec![Waited::Limit { runs, by: by.into() }])
}

fn runs_implement(decision: &Decision) -> bool {
    matches!(decision, Decision::Run { cell, .. } if cell.as_str() == "implement")
}

#[test]
fn a_run_that_wrote_two_blocks_that_run_the_cell_is_one_send_back_not_two() {
    let two_blocks = || {
        let cells = vec![
            with_limit(2, cell("implement", &["plan", "opinions", "notes"], &["code"])),
            cell("review", &["code"], &["opinions", "notes"]),
        ];
        let mut w = World::with_gate(cells);
        w.person_writes("plan");
        w.run("implement", &[("code", Matters)]);
        w.run("review", &[("opinions", Matters), ("notes", Matters)]);
        w
    };
    // After the first run alone the row is one, under the limit of two.
    let mut w = two_blocks();
    let next = w.decide();
    assert!(
        runs_implement(&next),
        "one run that wrote two blocks is one send back: {next:?}"
    );
    // Two runs, each a send back that wrote two blocks: the row is two, not four.
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters), ("notes", Matters)]);
    assert_eq!(w.decide(), waits_for("review", 2));
}

#[test]
fn a_limit_of_one_stops_the_work_at_the_first_send_back() {
    let cells = vec![
        with_limit(1, cell("implement", &["plan", "opinions"], &["code"])),
        cell("review", &["code"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(w.decide(), waits_for("review", 1));
}

/// An implementation and two judges, the audit before the review in the flow; the implementation ran once.
fn two_judges(limit: u32) -> World {
    let cells = vec![
        with_limit(limit, cell("implement", &["plan", "opinions", "notes"], &["code"])),
        cell("audit", &["code"], &["notes"]),
        cell("review", &["code"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w
}

#[test]
fn another_judges_send_back_between_a_judges_two_does_not_end_the_judges_row() {
    let mut w = two_judges(2);
    // The review says no; the audit, which comes first, says no to the answer before the review has run again; the
    // review, run again, says no: its two runs follow one another, whatever the audit said between them.
    w.run("audit", &[]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("audit", &[("notes", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("audit", &[]);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(w.decide(), waits_for("review", 2));
}

#[test]
fn a_write_that_does_not_matter_is_a_pass_and_ends_the_judges_row() {
    // A judge after the review in the flow, so that the review runs twice before the work goes round again.
    let cells = vec![
        with_limit(2, cell("implement", &["plan", "opinions", "tail"], &["code"])),
        cell("audit", &["code"], &["notes"]),
        cell("review", &["code"], &["opinions"]),
        cell("late", &["code"], &["tail"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("audit", &[]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("audit", &[]);
    // The review's second run writes its opinions as changing nothing in meaning: a pass. The late judge says no.
    w.run("review", &[("opinions", DoesNotMatter)]);
    w.run("late", &[("tail", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("audit", &[]);
    w.run("review", &[("opinions", Matters)]);
    // The review's runs, newest first, are a no and a pass: its row is one, under the limit of two.
    let next = w.decide();
    assert!(
        runs_implement(&next),
        "the review's row is one since its pass: {next:?}"
    );
}
