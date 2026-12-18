//! What a cell is run with: its line, its task or its act, and its limits.

use flow::{FLOW_FILE, FaultKind::*, Has, Source};

use crate::support::{at, compiled, edit, faults, faults_with, has, set, valid};

#[test]
fn an_agent_cell_runs_in_a_declared_line() {
    let source = edit(valid(), "cells/plan.toml", "line = \"engineer\"\n", "");
    assert_eq!(faults(&source), [at("cells/plan.toml", "line", NoLine)]);

    let source = edit(valid(), "cells/plan.toml", "line = \"engineer\"", "line = \"designer\"");
    let what = NoSuchLine {
        line: "designer".to_string(),
    };
    assert_eq!(faults(&source), [at("cells/plan.toml", "line", what)]);
}

#[test]
fn a_cell_on_a_line_that_only_reads_only_reads_and_the_others_write() {
    let source = set(valid(), "lines/review.toml", "reads_only = true");
    let flow = compiled(&source);
    let reads_only = |id: &str| {
        let spec = flow.cells.iter().find(|c| c.id.as_str() == id);
        spec.expect("the cell is compiled").reads_only
    };
    assert!(reads_only("judge"), "the judge is on the line that only reads");
    assert!(!reads_only("plan"), "the plan's line writes");
    assert!(!reads_only("check"), "an engine cell is on no line");
    assert!(
        !compiled(&valid()).cells.iter().any(|c| c.reads_only),
        "a line writes unless it says so"
    );
}

// Whether a line's agents change only the project's tests is the line's to say, and each cell of it is held to it; a
// line that says nothing, and an engine cell, are not.
#[test]
fn a_cell_on_a_line_that_changes_only_the_tests_changes_only_them_and_the_others_write_what_they_will() {
    let source = set(valid(), "lines/engineer.toml", "tests_only = true");
    let flow = compiled(&source);
    let tests_only = |id: &str| {
        let spec = flow.cells.iter().find(|c| c.id.as_str() == id);
        spec.expect("the cell is compiled").tests_only
    };
    assert!(
        tests_only("plan"),
        "the plan is on the line that changes only the tests"
    );
    assert!(!tests_only("judge"), "the judge's line says nothing of it");
    assert!(!tests_only("check"), "an engine cell is on no line");
    assert!(flow.lines["engineer"].tests_only && !flow.lines["review"].tests_only);
    assert!(
        !compiled(&valid()).cells.iter().any(|c| c.tests_only),
        "a line writes what it will unless it says so"
    );
}

// Whether a line's work follows main, with no branch of its own, is the line's to say, and each cell of it carries it to
// what its agents are told; the work of a line that says nothing has a branch, and an engine cell, on no line, does not
// follow main.
#[test]
fn a_cell_on_a_line_that_follows_main_follows_it_and_the_others_have_a_branch() {
    let source = set(valid(), "lines/review.toml", "reads_only = true\nfollows_main = true");
    let flow = compiled(&source);
    let follows_main = |id: &str| {
        let spec = flow.cells.iter().find(|c| c.id.as_str() == id);
        spec.expect("the cell is compiled").follows_main
    };
    assert!(follows_main("judge"), "the judge is on the line that follows main");
    assert!(!follows_main("plan"), "the plan's line says nothing of it");
    assert!(!follows_main("check"), "an engine cell is on no line");
    assert!(flow.lines["review"].follows_main && !flow.lines["engineer"].follows_main);
    assert!(
        !compiled(&valid()).cells.iter().any(|c| c.follows_main),
        "a line's work has a branch unless it says so"
    );
}

// Whether a line's session is not compacted, the engine beginning a new one at the installation's number, is the line's
// to say, and the compiled line and the outline kept with the version carry it, so that a ping or a fork of a work on
// that version gives the program what its rounds gave; a line that says nothing of it is compacted. Fails where the key
// is refused, or is not carried to the line or the outline.
#[test]
fn a_line_that_says_it_is_not_compacted_is_compiled_and_outlined_so_and_the_others_are_compacted() {
    let source = set(valid(), "lines/review.toml", "anew_at_limit = true");
    let flow = compiled(&source);
    assert!(flow.lines["review"].anew_at_limit && !flow.lines["engineer"].anew_at_limit);
    let outline = flow::Outline::of(&flow);
    let outlined = |name: &str| (outline.lines.iter()).any(|l| l.name == name && l.anew_at_limit);
    assert!(outlined("review") && !outlined("engineer"));
    assert!(
        !compiled(&valid()).lines.values().any(|l| l.anew_at_limit),
        "a line is compacted unless it says so"
    );
}

// A line whose agents only read changes no file, so it cannot say they change only the tests: the line's file is at
// fault where it says so.
#[test]
fn a_line_that_only_reads_and_changes_only_the_tests_is_refused() {
    let source = set(valid(), "lines/review.toml", "reads_only = true\ntests_only = true");
    assert_eq!(
        faults(&source),
        [at("lines/review.toml", "tests_only", ReadsOnlyAndTestsOnly)]
    );
}

#[test]
fn an_engine_cell_runs_in_no_line() {
    let source = edit(
        valid(),
        "cells/check.toml",
        "kind = \"engine\"",
        "kind = \"engine\"\nline = \"engineer\"",
    );
    let what = EngineHasLine {
        line: "engineer".to_string(),
    };
    assert_eq!(faults(&source), [at("cells/check.toml", "line", what)]);
}

#[test]
fn an_agent_cell_has_a_task() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "task = \"Write the plan from the request.\"\n",
        "",
    );
    assert_eq!(faults(&source), [at("cells/plan.toml", "task", NoTask)]);
}

#[test]
fn a_task_of_white_space_alone_is_no_task() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "task = \"Write the plan from the request.\"",
        "task = \" \\n\\t \"",
    );
    assert_eq!(faults(&source), [at("cells/plan.toml", "task", NoTask)]);
}

#[test]
fn an_engine_cell_has_no_task() {
    let source = edit(
        valid(),
        "cells/check.toml",
        "act = \"check\"",
        "act = \"check\"\ntask = \"Check the work.\"",
    );
    assert_eq!(faults(&source), [at("cells/check.toml", "task", EngineHasTask)]);

    // A task of white space alone is still one that no agent reads.
    let source = edit(
        valid(),
        "cells/check.toml",
        "act = \"check\"",
        "act = \"check\"\ntask = \" \"",
    );
    assert_eq!(faults(&source), [at("cells/check.toml", "task", EngineHasTask)]);
}

#[test]
fn an_engine_cell_with_a_task_and_an_act_the_engine_lacks_has_both_faults_the_task_first() {
    let source = edit(
        valid(),
        "cells/check.toml",
        "act = \"check\"",
        "act = \"deploy\"\ntask = \"Check the work.\"",
    );
    let what = UnknownAct {
        act: "deploy".to_string(),
    };
    assert_eq!(
        faults(&source),
        [
            at("cells/check.toml", "task", EngineHasTask),
            at("cells/check.toml", "act", what)
        ]
    );
}

#[test]
fn an_engine_cell_names_an_act() {
    let source = edit(valid(), "cells/check.toml", "act = \"check\"\n", "");
    assert_eq!(faults(&source), [at("cells/check.toml", "act", NoAct)]);
}

#[test]
fn an_agent_cell_names_no_act() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "line = \"engineer\"",
        "line = \"engineer\"\nact = \"check\"",
    );
    let what = AgentHasAct {
        act: "check".to_string(),
    };
    assert_eq!(faults(&source), [at("cells/plan.toml", "act", what)]);
}

#[test]
fn an_engine_cell_names_an_act_the_engine_has() {
    let source = edit(valid(), "cells/check.toml", "act = \"check\"", "act = \"deploy\"");
    let what = UnknownAct {
        act: "deploy".to_string(),
    };
    assert_eq!(faults(&source), [at("cells/check.toml", "act", what)]);

    // An empty name is a name the engine has no act of, not a cell that names none.
    let source = edit(valid(), "cells/check.toml", "act = \"check\"", "act = \"\"");
    let what = UnknownAct { act: String::new() };
    assert_eq!(faults(&source), [at("cells/check.toml", "act", what)]);

    let no_acts = Has {
        acts: Default::default(),
        ..has()
    };
    let unknown = |act: &str| UnknownAct { act: act.to_string() };
    assert_eq!(
        faults_with(&valid(), &no_acts),
        [
            at("cells/check.toml", "act", unknown("check")),
            at("cells/merge.toml", "act", unknown("merge")),
        ]
    );
}

#[test]
fn every_limit_is_a_positive_count() {
    let limits = "runs = 3\nreturns = 2\ncalls = 40";
    let source = edit(valid(), FLOW_FILE, limits, "runs = 0\nreturns = -1\ncalls = 4294967296");
    let source = edit(source, FLOW_FILE, "leaves = 3", "leaves = 0");
    let source = edit(source, "cells/answer.toml", "limit = 5", "limit = 0");
    let out = |value| LimitOutOfRange { value };
    assert_eq!(
        faults(&source),
        [
            at(FLOW_FILE, "limits.runs", out(0)),
            at(FLOW_FILE, "limits.returns", out(-1)),
            at(FLOW_FILE, "limits.calls", out(4_294_967_296)),
            at(FLOW_FILE, "limits.leaves", out(0)),
            at("cells/answer.toml", "limit", out(0)),
        ]
    );
}

/// The small flow, with the plan's task written in a file of the flow named so, which holds this text where it is
/// there.
fn plan_task_in(file: &str, text: Option<&str>) -> Source {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "task = \"Write the plan from the request.\"",
        &format!("task = {{ file = \"{file}\" }}"),
    );
    match text {
        Some(text) => set(source, "tasks/plan.md", text),
        None => source,
    }
}

#[test]
fn a_task_may_be_written_in_a_file_of_the_flow_and_is_read_as_if_written_in_place() {
    let text = "Write the plan from the request.\nSay what it rests on.\n";
    for file in ["tasks/plan.md", "./tasks/plan.md"] {
        let compiled = compiled(&plan_task_in(file, Some(text)));
        let plan = &compiled.cells[0];
        assert_eq!(plan.task.as_deref(), Some(text), "{file}");
        assert_eq!(plan.task_file.as_deref(), Some(file));
    }
    // A task written in place names no file.
    assert_eq!(compiled(&valid()).cells[0].task_file, None);
}

#[test]
fn a_task_s_file_is_one_of_the_flow_s_that_holds_words() {
    let file = |f: &str| f.to_string();
    let missing = NoTaskFile {
        file: file("tasks/plan.md"),
    };
    assert_eq!(
        faults(&plan_task_in("tasks/plan.md", None)),
        [at("cells/plan.toml", "task.file", missing)]
    );
    let empty = TaskFileEmpty {
        file: file("tasks/plan.md"),
    };
    assert_eq!(
        faults(&plan_task_in("tasks/plan.md", Some(" \n"))),
        [at("cells/plan.toml", "task.file", empty)]
    );
    let outside = TaskFileOutside {
        file: file("../tasks/plan.md"),
    };
    assert_eq!(
        faults(&plan_task_in("../tasks/plan.md", Some("Plan."))),
        [at("cells/plan.toml", "task.file", outside)]
    );
}

#[test]
fn a_message_task_cannot_take_main_or_do_regular_work() {
    for extra in ["", "takes_main = true\n"] {
        let source = edit(
            valid(),
            "cells/plan.toml",
            "line = \"engineer\"",
            &format!("line = \"engineer\"\nmessages_only = true\n{extra}"),
        );
        let found = faults(&source);
        assert!(
            found.iter().any(|f| f.file == "cells/plan.toml"
                && f.field == "messages_only"
                && matches!(f.what, InvalidMessagesTask)),
            "{found:?}"
        );
    }
}
