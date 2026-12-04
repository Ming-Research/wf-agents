//! Reminders: a block an agent cell writes and is not given, that is no choice, is told to the flow's writer, and
//! stops nothing: a cell is given what it wrote only where its file reads or watches it (design document
//! `data-and-context`, 21).

use flow::Compiled;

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

// The small flow's agent cells each write a block that none reads or watches, but the judge's `needs_design`, a choice,
// which holds a judgment made anew each time; the engine's cells write for the engine and are told nothing.
#[test]
fn an_agent_cell_is_reminded_of_each_block_it_writes_that_it_is_not_given_but_a_choice() {
    let c = compiled(&valid());
    assert_eq!(
        named(&c),
        pairs(&[
            ("plan", "plan"),
            ("judge", "opinions"),
            ("design", "design"),
            ("answer", "reply")
        ])
    );
    let judge = &c.reminders[1];
    assert_eq!(judge.file, "cells/judge.toml");
    assert_eq!(judge.field, "outputs[1]");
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
        pairs(&[("judge", "opinions"), ("design", "design"), ("answer", "reply")])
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
        pairs(&[("plan", "plan"), ("judge", "opinions"), ("answer", "reply")])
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
        pairs(&[("plan", "plan"), ("judge", "opinions"), ("answer", "reply")])
    );
}

// What every agent cell reads is given to each of them, a cell that writes it included.
#[test]
fn a_block_every_agent_cell_reads_is_not_reminded_of_where_a_cell_writes_it() {
    let mut source = valid();
    source
        .flow
        .push_str("\n[every_agent]\nreads = [\"reply\"]\n\n[every_agent.kinds]\nreply = \"latest\"\n");
    assert_eq!(
        named(&compiled(&source)),
        pairs(&[("plan", "plan"), ("judge", "opinions"), ("design", "design")])
    );
}
