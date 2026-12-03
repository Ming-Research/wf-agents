//! Corners of the limit of ways round beside `limit`: what counts as one send back, and what a row of sends back does
//! not depend on. The count's definition is the design tree's decision `every-way-round-has-a-limit` and the item's
//! background: a cell sends another back by a run that wrote a version of a block that runs it, changing the block's
//! meaning, and the cell's runs in a row each do so.

use super::*;

#[test]
fn a_run_that_wrote_two_blocks_that_run_the_cell_is_one_send_back_not_two() {
    let cells = vec![
        with_limit(2, cell("implement", &["plan", "opinions", "notes"], &["code"])),
        cell("review", &["code"], &["opinions", "notes"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters), ("notes", Matters)]);
    w.run("implement", &[("code", Matters)]);
    // Two runs, each a send back that wrote two blocks: the row is two, not four.
    w.run("review", &[("opinions", Matters), ("notes", Matters)]);
    assert_eq!(
        w.decide(),
        wait(
            "implement",
            vec![Waited::Limit {
                runs: 2,
                by: "review".into()
            }]
        )
    );
    // After the first run alone the row is one, under the limit of two.
    let mut early = World::with_gate(vec![
        with_limit(2, cell("implement", &["plan", "opinions", "notes"], &["code"])),
        cell("review", &["code"], &["opinions", "notes"]),
    ]);
    early.person_writes("plan");
    early.run("implement", &[("code", Matters)]);
    early.run("review", &[("opinions", Matters), ("notes", Matters)]);
    let next = early.decide();
    assert!(
        matches!(&next, decide::Decision::Run { cell, .. } if cell.as_str() == "implement"),
        "one run that wrote two blocks is one send back: {next:?}"
    );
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
    assert_eq!(
        w.decide(),
        wait(
            "implement",
            vec![Waited::Limit {
                runs: 1,
                by: "review".into()
            }]
        )
    );
}

/// An implementation and two judges, the audit before the review in the flow.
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
    // The review says no; the audit says no while the review has not run again; the review, run again, says no: its
    // two runs follow one another, whatever the audit said between them.
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("audit", &[("notes", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("audit", &[]);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(
        w.decide(),
        wait(
            "implement",
            vec![Waited::Limit {
                runs: 2,
                by: "review".into()
            }]
        )
    );
}

#[test]
fn a_write_that_does_not_matter_is_a_pass_and_ends_the_judges_row() {
    let mut w = two_judges(2);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    // The review's second run writes its opinions as changing nothing in meaning: a pass.
    w.run("review", &[("opinions", DoesNotMatter)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    let next = w.decide();
    assert!(
        matches!(&next, decide::Decision::Run { cell, .. } if cell.as_str() == "implement"),
        "the review's row is one since its pass: {next:?}"
    );
}

#[test]
fn a_judge_that_has_not_sent_the_cell_back_now_is_not_named_for_its_old_row() {
    // The review sent the implementation back twice, under the limit of three, then passed; the audit says no once: the
    // audit's row is one, and the review, which is not what runs the implementation now, is not counted.
    let mut w = two_judges(3);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[]);
    w.run("audit", &[("notes", Matters)]);
    let next = w.decide();
    assert!(
        matches!(&next, decide::Decision::Run { cell, .. } if cell.as_str() == "implement"),
        "the implementation runs: {next:?}"
    );
}
