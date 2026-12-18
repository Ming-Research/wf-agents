//! What a valid flow compiles to.

use std::collections::BTreeMap;

use decide::{BlockId, Cell, Condition, TestName};
use flow::{
    Block, BlockPage, CellSpec, Effort, FLOW_FILE, FaultKind::*, Given, InputKind, Kind, Limits, Listed, Readers, Test,
    TestKind, Texts, Watched, Writers,
};

use crate::support::{at, compiled, edit, faults, valid};

fn blocks(names: &[&str]) -> Vec<BlockId> {
    names.iter().map(|&n| n.into()).collect()
}

#[test]
fn a_valid_flow_compiles_to_its_cells_in_order_with_the_blocks_that_run_each_and_that_each_writes() {
    let compiled = compiled(&valid());
    let mut plan = Cell::new("plan");
    plan.runs_on = blocks(&["request", "opinions"]);
    plan.outputs = blocks(&["plan"]);
    let mut judge = Cell::new("judge");
    judge.runs_on = blocks(&["plan"]);
    judge.outputs = blocks(&["needs_design", "opinions"]);
    let mut design = Cell::new("design");
    design.applies = vec![Condition::Is {
        block: "needs_design".into(),
        value: "yes".to_string(),
    }];
    design.runs_on = blocks(&["plan"]);
    design.outputs = blocks(&["design"]);
    let mut answer = Cell::new("answer");
    answer.applies = vec![Condition::Test("has_comment".into())];
    answer.requires = vec![Condition::Test(TestName::from("plan_confirmed"))];
    answer.runs_on = blocks(&["comments", "plan"]);
    answer.outputs = blocks(&["reply"]);
    answer.limit = 5;
    let mut check = Cell::new("check");
    check.runs_on = blocks(&["main", "design"]);
    check.outputs = blocks(&["ci"]);
    let mut merge = Cell::new("merge");
    merge.requires = vec![Condition::Test(TestName::from("may_merge"))];
    merge.runs_on = blocks(&["ci"]);
    let expected = [plan, judge, design, answer, check, merge];

    let cells = compiled.flow.cells();
    assert_eq!(cells.len(), expected.len());
    for (cell, expected) in cells.iter().zip(&expected) {
        assert_eq!(cell.id, expected.id);
        assert_eq!(cell.applies, expected.applies, "{}", cell.id);
        assert_eq!(cell.requires, expected.requires, "{}", cell.id);
        assert_eq!(cell.runs_on, expected.runs_on, "{}", cell.id);
        assert_eq!(cell.outputs, expected.outputs, "{}", cell.id);
        assert_eq!(cell.limit, expected.limit, "{}", cell.id);
        assert_eq!(cell.calls, 40, "{}", cell.id);
        assert_eq!(cell.leaves, 3, "{}", cell.id);
    }
}

#[test]
fn a_valid_flow_compiles_to_what_the_engine_needs_of_its_cells_blocks_tests_and_limits() {
    let compiled = compiled(&valid());
    assert_eq!(compiled.name, "small");
    let limits = Limits {
        runs: 3,
        returns: 2,
        calls: 40,
        leaves: 3,
    };
    assert_eq!(compiled.limits, limits);

    let spec = |id: &str, title: &str, kind, line: Option<&str>| CellSpec {
        id: id.into(),
        title: title.to_string(),
        kind,
        line: line.map(str::to_string),
        reads_only: false,
        tests_only: false,
        follows_main: false,
        task: None,
        task_file: None,
        act: None,
        must_write: Vec::new(),
        describes: Vec::new(),
        named_by: None,
        reads: Vec::new(),
        given: Vec::new(),
        tools: Vec::new(),
        system: Vec::new(),
        returns: 2,
        calls: 40,
        leaves: 3,
        effort: None,
        levels_above: 0,
        takes_main: false,
        takes_turn: false,
        split_question: None,
        watches: Vec::new(),
        gathers_for: None,
    };
    // Each datum a cell watches runs it on itself.
    let watches = |blocks: &[&str]| {
        (blocks.iter())
            .map(|&b| Watched {
                name: b.to_string(),
                blocks: vec![b.into()],
                does: None,
                list: Listed::Watches,
            })
            .collect()
    };
    // Each datum an agent cell watches it is given, as its kind says: the version it last worked from and the latest.
    let agent = |id: &str, title: &str, line: &str, task: &str, inputs: &[&str]| CellSpec {
        task: Some(task.to_string()),
        effort: Some(Effort::High),
        given: (inputs.iter())
            .map(|&b| Given {
                block: b.into(),
                kind: InputKind::LastAndLatest,
                list: Listed::Watches,
            })
            .collect(),
        watches: watches(inputs),
        ..spec(id, title, Kind::Agent, Some(line))
    };
    let engine = |id: &str, title: &str, act: &str, inputs: &[&str]| CellSpec {
        act: Some(act.to_string()),
        watches: watches(inputs),
        ..spec(id, title, Kind::Engine, None)
    };
    assert_eq!(
        compiled.cells,
        [
            agent(
                "plan",
                "Plan",
                "engineer",
                "Write the plan from the request.",
                &["request", "opinions"],
            ),
            agent(
                "judge",
                "Judge the plan",
                "review",
                "Judge the plan, and say whether it needs a design.",
                &["plan"],
            ),
            agent(
                "design",
                "Design",
                "engineer",
                "Design what the plan asks for.",
                &["plan"]
            ),
            // A task of several lines keeps its line breaks.
            agent(
                "answer",
                "Answer comments",
                "engineer",
                "Answer the comments on the plan.\nSay what you changed for each.\n",
                &["comments", "plan"],
            ),
            engine("check", "Check with the latest main", "check", &["main", "design"]),
            engine("merge", "Merge", "merge", &["ci"]),
        ]
    );

    let ids = |cells: &[&str]| cells.iter().map(|&c| c.into()).collect();
    let block = |file: &str,
                 values: Option<&[&str]>,
                 writers: &[&str],
                 who: (bool, Option<&str>),
                 readers: &[&str],
                 conditions: &[&str]| {
        Block {
            file: file.to_string(),
            values: values.map(|v| v.iter().map(|s| s.to_string()).collect()),
            default: None,
            what: None,
            words: None,
            words_if_marked: None,
            shape: None,
            writes: Texts::default(),
            with_nothing_but: BTreeMap::new(),
            names_tree_entries: false,
            holds_test_results: false,
            verifies_dispositions: false,
            names_item: false,
            most_lines: None,
            page: BlockPage::default(),
            writers: Writers {
                cells: ids(writers),
                people: who.0,
                note: false,
                outside: who.1.map(str::to_string),
                changed_by: None,
            },
            readers: Readers {
                cells: ids(readers),
                conditions: ids(conditions),
                tests: Vec::new(),
                shown: false,
            },
            of_cell: None,
        }
    };
    let none = (false, None);
    let people = (true, None);
    let yes_no: Option<&[&str]> = Some(&["yes", "no"]);
    let mut reply = block("blocks/reply.toml", None, &["answer"], none, &[], &[]);
    reply.readers.shown = true;
    let tested = |mut block: Block, test: &str| {
        block.readers.tests = vec![test.into()];
        block
    };
    let expected: BTreeMap<BlockId, Block> = [
        (
            "request",
            block("../data/request.toml", None, &[], people, &["plan"], &[]),
        ),
        (
            "plan",
            block(
                "blocks/plan.toml",
                None,
                &["plan"],
                none,
                &["judge", "design", "answer"],
                &[],
            ),
        ),
        (
            "opinions",
            block("blocks/judging/opinions.toml", None, &["judge"], people, &["plan"], &[]),
        ),
        (
            "needs_design",
            block(
                "blocks/judging/needs_design.toml",
                Some(&["yes", "no"]),
                &["judge"],
                none,
                &[],
                &["design"],
            ),
        ),
        (
            "design",
            block("blocks/design.toml", None, &["design"], none, &["check"], &[]),
        ),
        (
            "comments",
            block("blocks/comments.toml", None, &[], people, &["answer"], &[]),
        ),
        ("reply", reply),
        (
            "main",
            Block {
                writes: Texts(vec![(
                    "text".to_string(),
                    "The main branch {main} is at {head}.".to_string(),
                )]),
                ..block("../data/main.toml", None, &[], (false, Some("main")), &["check"], &[])
            },
        ),
        (
            "ci",
            tested(
                block(
                    "blocks/check/ci.toml",
                    Some(&["green", "red"]),
                    &["check"],
                    none,
                    &["merge"],
                    &[],
                ),
                "may_merge",
            ),
        ),
        (
            "commented",
            tested(
                block("blocks/owner/commented.toml", yes_no, &[], people, &[], &[]),
                "has_comment",
            ),
        ),
        (
            "confirmed",
            tested(
                block("blocks/owner/confirmed.toml", yes_no, &[], people, &[], &[]),
                "plan_confirmed",
            ),
        ),
    ]
    .into_iter()
    .map(|(name, b)| (name.into(), b))
    .collect();
    assert_eq!(compiled.blocks, expected);

    let words: Vec<(&str, &str)> = compiled.tests.iter().map(|(t, w)| (t.as_str(), w.as_str())).collect();
    assert_eq!(
        words,
        [
            ("has_comment", "The item has a comment"),
            ("may_merge", "The work may merge"),
            ("plan_confirmed", "The owner confirmed the plan"),
        ]
    );
    let test = |kind, reads: &str, is: &str| Test {
        kind,
        reads: vec![reads.into()],
        is: Some(is.to_string()),
        answer: None,
    };
    let expected: BTreeMap<TestName, Test> = [
        ("has_comment", test(TestKind::Any, "commented", "yes")),
        ("may_merge", test(TestKind::None, "ci", "red")),
        ("plan_confirmed", test(TestKind::All, "confirmed", "yes")),
    ]
    .into_iter()
    .map(|(name, t)| (name.into(), t))
    .collect();
    assert_eq!(*compiled.flow.tests(), expected);
}

#[test]
fn faults_in_several_files_are_all_reported_flow_toml_first_then_the_cells_in_the_order_of_the_walk() {
    let source = edit(
        valid(),
        "cells/check.toml",
        "kind = \"engine\"",
        "kind = \"engine\"\nline = \"engineer\"",
    );
    let source = edit(source, "cells/plan.toml", "line = \"engineer\"", "line = \"designer\"");
    let source = edit(source, FLOW_FILE, "calls = 40", "calls = 0");
    let no_line = NoSuchLine {
        line: "designer".to_string(),
    };
    let engine = EngineHasLine {
        line: "engineer".to_string(),
    };
    assert_eq!(
        faults(&source),
        [
            at(FLOW_FILE, "limits.calls", LimitOutOfRange { value: 0 }),
            at("cells/plan.toml", "line", no_line),
            at("cells/check.toml", "line", engine),
        ]
    );
}

// The hours between the reviews of the items on hold that `flow.toml` says (`holds_review_hours`) are compiled with the
// flow, a flow that says none has none, and hours below one are a fault at the key. Fails where the hours are lost, a
// flow that says none is given some, or a review every zero hours compiles.
#[test]
fn the_hours_between_reviews_of_the_holds_are_compiled_and_none_below_one_is_taken() {
    assert_eq!(compiled(&valid()).holds_review_hours, None, "the flow says none");
    let every = |hours: &str| {
        edit(
            valid(),
            FLOW_FILE,
            "name = \"small\"",
            &format!("name = \"small\"\nholds_review_hours = {hours}"),
        )
    };
    assert_eq!(compiled(&every("4")).holds_review_hours, Some(4));
    assert_eq!(
        faults(&every("0")),
        [at(FLOW_FILE, "holds_review_hours", LimitOutOfRange { value: 0 })]
    );
}
