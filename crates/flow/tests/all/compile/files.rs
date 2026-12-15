//! The files: what cannot be read, and the order that names the cells' files.

use flow::{FLOW_FILE, FaultKind::*};

use crate::support::{at, edit, faults, set, unknown_key, unreadable, valid};

#[test]
fn a_file_that_is_not_toml_cannot_be_read() {
    let source = set(valid(), "cells/judge.toml", "title = ");
    unreadable(&source, "cells/judge.toml");
}

#[test]
fn a_file_without_a_field_it_must_have_or_with_a_value_of_the_wrong_kind_cannot_be_read() {
    let source = edit(valid(), "cells/judge.toml", "title = \"Judge the plan\"\n", "");
    let message = unreadable(&source, "cells/judge.toml");
    assert!(message.contains("title"), "{message}");
    let source = edit(valid(), "cells/judge.toml", "kind = \"agent\"", "kind = \"robot\"");
    unreadable(&source, "cells/judge.toml");
    let source = edit(valid(), FLOW_FILE, "[limits]\nruns = 3\n", "[limits]\n");
    unreadable(&source, FLOW_FILE);
    let source = edit(valid(), FLOW_FILE, "\nleaves = 3", "");
    let message = unreadable(&source, FLOW_FILE);
    assert!(message.contains("leaves"), "{message}");
    let source = edit(valid(), "blocks/comments.toml", "from = \"owner\"", "from = 1");
    unreadable(&source, "blocks/comments.toml");
}

#[test]
fn a_field_no_file_knows_is_a_fault() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "title = \"Plan\"",
        "title = \"Plan\"\ncolour = \"red\"",
    );
    unknown_key(&source, "cells/plan.toml", "colour");
    let source = edit(valid(), FLOW_FILE, "calls = 40", "calls = 40\nhours = 8");
    unknown_key(&source, FLOW_FILE, "hours");
    let fields: Vec<String> = faults(&source).into_iter().map(|fault| fault.field).collect();
    assert_eq!(fields, ["limits.hours"]);
    let source = set(valid(), "blocks/plan.toml", "look = \"prose\"");
    unknown_key(&source, "blocks/plan.toml", "look");
    let source = set(valid(), "lines/engineer.toml", "model = \"big\"");
    unknown_key(&source, "lines/engineer.toml", "model");
    let source = edit(valid(), "cells/answer.toml", "task = ", "colour = \"red\"\ntask = ");
    unknown_key(&source, "cells/answer.toml", "colour");
}

#[test]
fn every_file_that_cannot_be_read_is_reported_in_the_order_of_the_walk_when_flow_toml_gives_one() {
    let source = set(valid(), "cells/plan.toml", "title = ");
    let source = set(source, "cells/merge.toml", "kind = 1");
    let files = |source| -> Vec<String> { faults(&source).into_iter().map(|f| f.file).collect() };
    assert_eq!(files(source.clone()), ["cells/plan.toml", "cells/merge.toml"]);
    let source = edit(source, FLOW_FILE, "name = \"small\"", "name = 1");
    assert_eq!(files(source), [FLOW_FILE, "cells/merge.toml", "cells/plan.toml"]);
}

#[test]
fn every_cell_of_the_order_has_a_file() {
    let source = edit(valid(), FLOW_FILE, "\"merge\"]", "\"merge\", \"ghost\"]");
    let what = NoCellFile {
        cell: "ghost".to_string(),
    };
    assert_eq!(faults(&source), [at(FLOW_FILE, "order[6]", what)]);
}

#[test]
fn every_cell_file_is_in_the_order() {
    let source = set(
        valid(),
        "cells/extra.toml",
        "title = \"Extra\"\nkind = \"engine\"\nact = \"check\"\n",
    );
    let what = NotInOrder {
        cell: "extra".to_string(),
    };
    assert_eq!(faults(&source), [at("cells/extra.toml", "", what)]);
}

#[test]
fn no_cell_is_in_the_order_twice() {
    let source = edit(valid(), FLOW_FILE, "\"merge\"]", "\"merge\", \"plan\"]");
    let what = Twice {
        name: "plan".to_string(),
    };
    assert_eq!(faults(&source), [at(FLOW_FILE, "order[6]", what)]);
}

#[test]
fn an_empty_order_is_a_fault_and_leaves_every_cell_out_of_it_and_every_test_and_block_without_its_cells() {
    let order = "order = [\"plan\", \"judge\", \"design\", \"answer\", \"check\", \"merge\"]";
    let source = edit(valid(), FLOW_FILE, order, "order = []");
    let unwritten = |file: &str, name: &str| {
        let block = name.to_string();
        at(file, "", NoWriter { block })
    };
    let unread = |file: &str, name: &str| {
        let block = name.to_string();
        at(file, "", NoReader { block })
    };
    // The engine's own data the flow names are read or not where the flow names them.
    let unread_datum = |i: usize, name: &str| {
        let block = name.to_string();
        at(FLOW_FILE, &format!("data[{i}]"), NoReader { block })
    };
    let unused_test = |test: &str| {
        let what = UnusedTest { test: test.to_string() };
        at(&format!("tests/{test}.toml"), "", what)
    };
    let out = |cell: &str| {
        let what = NotInOrder { cell: cell.to_string() };
        at(&format!("cells/{cell}.toml"), "", what)
    };
    assert_eq!(
        faults(&source),
        [
            at(FLOW_FILE, "order", OrderEmpty),
            unread_datum(1, "main"),
            unread_datum(0, "request"),
            // A test no cell uses reads nothing: ci and the choices people write for tests are unread too.
            unwritten("blocks/check/ci.toml", "ci"),
            unread("blocks/check/ci.toml", "ci"),
            unread("blocks/comments.toml", "comments"),
            unwritten("blocks/design.toml", "design"),
            unread("blocks/design.toml", "design"),
            unwritten("blocks/judging/needs_design.toml", "needs_design"),
            unread("blocks/judging/needs_design.toml", "needs_design"),
            unread("blocks/judging/opinions.toml", "opinions"),
            unread("blocks/owner/commented.toml", "commented"),
            unread("blocks/owner/confirmed.toml", "confirmed"),
            unwritten("blocks/plan.toml", "plan"),
            unread("blocks/plan.toml", "plan"),
            unwritten("blocks/reply.toml", "reply"),
            out("answer"),
            out("check"),
            out("design"),
            out("judge"),
            out("merge"),
            out("plan"),
            unused_test("has_comment"),
            unused_test("may_merge"),
            unused_test("plan_confirmed"),
        ]
    );
}
