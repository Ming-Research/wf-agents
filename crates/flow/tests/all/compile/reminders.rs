//! Reminders: a block an agent cell writes and is not given, that is no verdict it hands in, is told to the flow's
//! writer, and stops nothing: a cell is given what it wrote only where its file reads or watches it (design document
//! `data-and-context`, 21).

use flow::Compiled;

use super::dialogues::{compiled as engineers, engineer};
use crate::support::{compiled, edit, valid};

/// Each reminder as the cell and the block it names, in order.
fn named(compiled: &Compiled) -> Vec<(String, String)> {
    (compiled.reminders.iter())
        .map(|r| (r.cell.to_string(), r.block.to_string()))
        .collect()
}

fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter().map(|(c, b)| (c.to_string(), b.to_string())).collect()
}

// The small flow's agent cells each write a block that none reads or watches; the judge's `needs_design` is a choice, but
// no verdict, which no test of what stands reads. The engine's cells write for the engine and are told nothing.
#[test]
fn an_agent_cell_is_reminded_of_each_block_it_writes_that_it_is_not_given() {
    let c = compiled(&valid());
    assert_eq!(
        named(&c),
        pairs(&[
            ("plan", "plan"),
            ("judge", "needs_design"),
            ("judge", "opinions"),
            ("design", "design"),
            ("answer", "reply")
        ])
    );
    let judge = &c.reminders[2];
    assert_eq!(judge.file, "cells/judge.toml");
    assert_eq!(judge.field, "outputs[1]");
}

// The engineer's flow reminds of nothing: each cell that brings up what it wrote last reads it, and the six verdicts the
// judges hand in, which a test of what stands reads, are judged anew each round.
#[test]
fn the_engineers_flow_reminds_of_nothing() {
    assert_eq!(named(&engineers(&engineer())), []);
}

// A choice that is no verdict is reminded of, where its cell does not read it: R1's `deep_needed` and T2's
// `needs_testing`, the choice T2 keeps once it said yes.
#[test]
fn a_choice_that_is_no_verdict_is_reminded_of_where_its_cell_does_not_read_it() {
    let source = edit(
        engineer(),
        "cells/R1.toml",
        "reads = [\"tree\", \"tree_entries\", \"plan\", \"found\", \"deep_needed\", \"dependencies\", \"engineer_fyi_messages\"]",
        "reads = [\"tree\", \"tree_entries\", \"plan\", \"found\", \"dependencies\", \"engineer_fyi_messages\"]",
    );
    let source = edit(source, "cells/R1.toml", "\ndeep_needed = \"latest\"", "");
    assert_eq!(named(&engineers(&source)), pairs(&[("R1", "deep_needed")]));

    let source = edit(engineer(), "cells/T2.toml", "  \"needs_testing\",\n]", "]");
    let source = edit(source, "cells/T2.toml", "\nneeds_testing = \"latest\"", "");
    assert_eq!(named(&engineers(&source)), pairs(&[("T2", "needs_testing")]));
}

// What exempts the six is the test of what stands that reads them, not their being choices: where the test is of
// another kind they are verdicts no longer, and each judge is reminded of its own.
#[test]
fn the_verdicts_are_left_out_because_a_test_of_what_stands_reads_them() {
    let source = edit(
        engineer(),
        "tests/settled.toml",
        "kind = \"none_standing\"",
        "kind = \"none\"",
    );
    assert_eq!(
        named(&engineers(&source)),
        pairs(&[
            ("P1", "plan_ok"),
            ("P2", "tree_ok"),
            ("T1", "review_ok"),
            ("T2", "test_ok"),
            ("T3", "design_ok"),
            ("T4", "testing_ok")
        ])
    );
}

// The cell that reads what it writes is not reminded of it, and reading says nothing of the others.
#[test]
fn a_cell_that_reads_what_it_writes_is_not_reminded_of_it() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "outputs = [\"plan\"]\n\n[kinds]\n",
        "reads = [\"plan\"]\noutputs = [\"plan\"]\n\n[kinds]\nplan = \"latest\"\n",
    );
    assert_eq!(
        named(&compiled(&source)),
        pairs(&[
            ("judge", "needs_design"),
            ("judge", "opinions"),
            ("design", "design"),
            ("answer", "reply")
        ])
    );
}

// A cell that watches what it writes is given it, and so is not reminded either.
#[test]
fn a_cell_that_watches_what_it_writes_is_not_reminded_of_it() {
    let source = edit(
        valid(),
        "cells/design.toml",
        "watches = [\"plan\"]",
        "watches = [\"plan\", \"design\"]",
    );
    let source = edit(
        source,
        "cells/design.toml",
        "plan = \"last_and_latest\"",
        "plan = \"last_and_latest\"\ndesign = \"latest\"",
    );
    assert_eq!(
        named(&compiled(&source)),
        pairs(&[
            ("plan", "plan"),
            ("judge", "needs_design"),
            ("judge", "opinions"),
            ("answer", "reply")
        ])
    );
}

// What is read through a group is given block by block, so the blocks of the group are not reminded of.
#[test]
fn a_cell_that_reads_what_it_writes_through_a_group_is_not_reminded_of_it() {
    let mut source = edit(
        valid(),
        "cells/design.toml",
        "outputs = [\"design\"]\n\n[kinds]\n",
        "reads = [\"made\"]\noutputs = [\"design\"]\n\n[kinds]\ndesign = \"latest\"\n",
    );
    source.flow.push_str("\n[groups]\nmade = [\"design\"]\n");
    assert_eq!(
        named(&compiled(&source)),
        pairs(&[
            ("plan", "plan"),
            ("judge", "needs_design"),
            ("judge", "opinions"),
            ("answer", "reply")
        ])
    );
}
