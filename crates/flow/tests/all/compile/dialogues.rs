//! The dialogues of the engineer's flow (design document `data-and-context`, 36 to 38): each between a cell that makes
//! and one that judges or doubts it, the maker answering by what its judge watches; two cells that make the same thing
//! hold none with each other; and a judge's verdict pairs with the one dialogue it judges in.

use std::path::{Path, PathBuf};

use decide::BlockId;
use flow::FaultKind::*;
use flow::{Compiled, Has, Source};

use crate::support::{at, edit, faults_with, names};

/// The directory of the engineer's flow.
fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer")
}

/// What the engine has for the engineer's flow, as `wf-agents` gives it.
pub(super) fn has() -> Has {
    Has {
        sources: names(&[
            "completion_hold",
            "reach_declaration",
            "answer",
            "asked",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "running",
            "head",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "batch_return",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
            "conversation",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        ..Default::default()
    }
}

pub(super) fn engineer() -> Source {
    flow::read(&dir()).expect("the engineer's flow is read")
}

pub(super) fn compiled(source: &Source) -> Compiled {
    flow::compile(source, &has())
        .unwrap_or_else(|faults| panic!("the engineer's flow should compile: {}", test_support::short(&faults)))
}

/// What the other side watches, of each dialogue the cell holds as the maker, in order.
fn dialogues(compiled: &Compiled, id: &str) -> Vec<(String, Vec<String>)> {
    let i = compiled.flow.place(&id.into()).expect("the cell");
    (compiled.flow.cells()[i].dialogues.iter())
        .map(|(d, watched)| (d.to_string(), watched.iter().map(BlockId::to_string).collect()))
        .collect()
}

// A cell's own questions are a datum the cell writes: the engine fills a text for each kind of version of them
// (`Has::cell_texts`), so each cell's datum of the source that lacks one is refused, at its file's `writes`.
#[test]
fn a_cells_own_datum_that_lacks_a_text_the_engine_fills_for_the_cells_that_write_it_is_refused() {
    let needs = Has {
        cell_texts: [("answer".to_string(), vec!["asked".to_string(), "nonesuch".to_string()])].into(),
        ..has()
    };
    let faults = faults_with(&engineer(), &needs);
    let blocks: Vec<&str> = faults
        .iter()
        .map(|fault| match &fault.what {
            MissingText { block, keys, .. } => {
                assert_eq!(keys, &["nonesuch".to_string()], "{block}");
                block.as_str()
            }
            other => panic!("a fault of another kind: {other:?}"),
        })
        .collect();
    assert_eq!(
        blocks,
        [
            "d1_questions",
            "i1_questions",
            "q1_questions",
            "q2_questions",
            "r1_questions"
        ],
        "{faults:#?}"
    );
}

// The research and the deep research both make the plan: each watches something else the other writes, and neither
// judges the other. They hold no dialogue with each other, and each answers the better-way cells, the plan's review,
// the tree's review and the implementation's doubts by what the judge watches of the plan. The implementation
// also watches the driver's recall, an outside write independent of either maker.
#[test]
fn two_cells_that_make_the_plan_hold_no_dialogue_with_each_other() {
    let compiled = compiled(&engineer());
    let plan: Vec<String> = ["plan_owner", "plan_agent", "acceptance"].map(String::from).to_vec();
    for maker in ["R1", "D1"] {
        assert_eq!(
            dialogues(&compiled, maker),
            [
                ("better_found".to_string(), plan.clone()),
                (
                    "plan_doubts".to_string(),
                    [plan.clone(), vec!["batch_return".into()]].concat()
                ),
                ("plan_review".to_string(), plan.clone()),
                ("tree_review".to_string(), plan.clone()),
            ],
            "{maker}"
        );
    }
}

/// The dialogues the cell judges in, by what it judges there, in order.
fn judges(compiled: &Compiled, id: &str) -> Vec<(String, Vec<String>)> {
    let i = compiled.flow.place(&id.into()).expect("the cell");
    (compiled.flow.cells()[i].judges.iter())
        .map(|(d, judged)| (d.to_string(), judged.iter().map(BlockId::to_string).collect()))
        .collect()
}

// The adversarial testing hands in a verdict and watches only what asks for it and its dialogue, nothing the
// implementation writes. The implementation is still the maker in `testing`, which owes its answer there, and judges in
// no dialogue it makes, while the testing judges there and makes none.
#[test]
fn the_implementation_makes_what_the_adversarial_testing_judges_though_the_testing_watches_nothing_it_writes() {
    let compiled = compiled(&engineer());
    let made: Vec<String> = dialogues(&compiled, "I1").into_iter().map(|(d, _)| d).collect();
    for dialogue in ["review", "test_review", "design_review", "testing"] {
        assert!(made.iter().any(|m| m == dialogue), "I1 makes `{dialogue}`: {made:?}");
    }
    let testing = dialogues(&compiled, "I1").into_iter().find(|(d, _)| d == "testing");
    assert_eq!(
        testing,
        Some(("testing".to_string(), Vec::new())),
        "the testing watches nothing the implementation can change"
    );
    let judged: Vec<String> = judges(&compiled, "I1").into_iter().map(|(d, _)| d).collect();
    assert_eq!(
        judged,
        ["plan_doubts"],
        "the implementation doubts the plan and judges nothing it makes"
    );
    assert_eq!(dialogues(&compiled, "T4"), []);
    let testing_judged: Vec<String> = judges(&compiled, "T4").into_iter().map(|(d, _)| d).collect();
    assert_eq!(testing_judged, ["testing"]);
    let i = compiled.flow.place(&"T4".into()).expect("the cell");
    let verdicts: Vec<String> = compiled.flow.cells()[i]
        .verdicts
        .keys()
        .map(BlockId::to_string)
        .collect();
    assert_eq!(verdicts, ["testing_ok"]);
}

/// The dialogues each cell of the engineer's flow makes and judges in, as `cell makes [(dialogue, what the other side
/// watches that the cell can change)] judges [(dialogue, what it judges)]`, a line for each cell that holds any.
fn table(compiled: &Compiled) -> String {
    let mut table = String::new();
    for cell in compiled.flow.cells() {
        let id = cell.id.to_string();
        let (made, judged) = (dialogues(compiled, &id), judges(compiled, &id));
        if !made.is_empty() || !judged.is_empty() {
            table += &format!("{id} makes {made:?} judges {judged:?}\n");
        }
    }
    table
}

// The makers and judges of every cell of the engineer's flow: the plan's makers, the reviews of the plan and the better
// way cells as they were before the testing's dialogue changed, and the implementation as the maker of `testing` as well.
// The lines of the cells other than the implementation were read off the flow compiled before that change.
#[test]
fn each_cell_of_the_engineers_flow_makes_and_judges_in_the_dialogues_it_did_and_the_implementation_makes_testing_too() {
    let plan = r#"["plan_owner", "plan_agent", "acceptance"]"#;
    // The implementation writes every block of the `change` group but `tests` and `completion_submission`; each review
    // judges the whole group.
    let change = r#"["code", "title", "evidence", "head", "work_result"]"#;
    let judged_change = r#"["code", "title", "evidence", "tests", "head", "work_result", "completion_submission"]"#;
    // The code review judges the reasons of the protected files too, the test review those of the expected values.
    let (reviewed, tested) = (
        change.replace(']', r#", "protected_reasons"]"#),
        change.replace(']', r#", "expected_files"]"#),
    );
    let judged_review = judged_change.replace(']', r#", "protected_reasons"]"#);
    let judged_test = judged_change.replace(']', r#", "expected_files"]"#);
    let doubted = plan.replace(']', r#", "batch_return"]"#);
    let makes_plan = format!(
        r#"[("better_found", {plan}), ("plan_doubts", {doubted}), ("plan_review", {plan}), ("tree_review", {plan})]"#
    );
    let expected = format!(
        "R1 makes {makes_plan} judges []\n\
         R2 makes [] judges [(\"better_found\", {plan})]\n\
         D1 makes {makes_plan} judges []\n\
         D2 makes [] judges [(\"better_found\", {plan})]\n\
         P1 makes [] judges [(\"plan_review\", {plan})]\n\
         P2 makes [] judges [(\"tree_review\", {plan})]\n\
         I1 makes [(\"design_review\", {change}), (\"review\", {reviewed}), (\"test_review\", {tested}), \
         (\"testing\", [])] judges [(\"plan_doubts\", [\"plan_owner\", \"plan_agent\", \"acceptance\", \"review\", \
         \"test_review\", \"design_review\", \"testing\", \"check\", \"batch_return\", \"reach_failed\", \"mergeable_found\", \"i1_questions\"])]\n\
         T1 makes [] judges [(\"review\", {judged_review})]\n\
         T2 makes [] judges [(\"test_review\", {judged_test})]\n\
         T3 makes [] judges [(\"design_review\", {judged_change})]\n\
         T4 makes [] judges [(\"testing\", [\"needs_testing\", \"acceptance\"])]\n"
    );
    assert_eq!(table(&compiled(&engineer())), expected);
}

// Where one side hands in a verdict, it judges and the other makes, whatever either watches: with the implementation
// also watching what the testing writes besides their dialogue, the testing still judges in `testing` and the
// implementation makes it, so that the two hold it alike and neither alone.
#[test]
fn the_side_that_hands_in_no_verdict_makes_the_dialogue_though_it_watches_what_the_other_writes() {
    let source = edit(
        engineer(),
        "cells/I1.toml",
        "  \"mergeable_found\",\n  \"i1_questions\",",
        "  \"mergeable_found\",\n  \"tests\",\n  \"i1_questions\",",
    );
    let source = edit(
        source,
        "cells/I1.toml",
        "mergeable_found = \"latest\"",
        "mergeable_found = \"latest\"\ntests = \"latest\"",
    );
    let compiled = compiled(&source);
    let made: Vec<String> = dialogues(&compiled, "I1").into_iter().map(|(d, _)| d).collect();
    assert!(made.iter().any(|d| d == "testing"), "I1 makes `testing`: {made:?}");
    let judged_by_i1: Vec<String> = judges(&compiled, "I1").into_iter().map(|(d, _)| d).collect();
    assert_eq!(judged_by_i1, ["plan_doubts"], "I1 does not judge in `testing`");
    assert_eq!(dialogues(&compiled, "T4"), []);
    let judged: Vec<String> = judges(&compiled, "T4").into_iter().map(|(d, _)| d).collect();
    assert_eq!(judged, ["testing"]);
}

// A cell is the maker of a dialogue by the other side's verdict only where the other side hands one in. With the testing's
// verdict taken out of what the settled test reads, neither side watches what the other writes and neither hands in a
// verdict: neither makes the dialogue, and both list it among those they judge in, as every such pair did before. A rule
// that looked only at whether the cell itself hands in a verdict would make the implementation the maker here as well.
#[test]
fn where_neither_side_hands_in_a_verdict_and_neither_watches_what_the_other_writes_neither_makes_the_dialogue() {
    let source = edit(
        engineer(),
        "tests/settled.toml",
        "\"design_ok\", \"testing_ok\"]",
        "\"design_ok\"]",
    );
    let compiled = compiled(&source);
    for cell in ["I1", "T4"] {
        assert!(
            dialogues(&compiled, cell).iter().all(|(d, _)| d != "testing"),
            "{cell} makes no `testing`"
        );
        assert!(
            judges(&compiled, cell).iter().any(|(d, _)| d == "testing"),
            "{cell} judges in `testing`, as before"
        );
    }
}

// The two cells that look for a better way both speak to the plan's writer in `better_found`: each judges there the plan
// the writer makes, and makes nothing a dialogue answers.
#[test]
fn the_cells_that_look_for_a_better_way_judge_the_plan_in_their_dialogue_with_its_writer() {
    let compiled = compiled(&engineer());
    let plan: Vec<String> = ["plan_owner", "plan_agent", "acceptance"].map(String::from).to_vec();
    for looker in ["R2", "D2"] {
        let i = compiled.flow.place(&looker.into()).expect("the cell");
        let cell = &compiled.flow.cells()[i];
        let judges: Vec<(String, Vec<String>)> = (cell.judges.iter())
            .map(|(d, judged)| (d.to_string(), judged.iter().map(BlockId::to_string).collect()))
            .collect();
        assert_eq!(judges, [("better_found".to_string(), plan.clone())], "{looker}");
        assert_eq!(dialogues(&compiled, looker), [], "{looker}");
    }
}

// The cells that ask the owner of the plan's choices write the plan too, which they watch as one group, as its reviews
// do: they bring it to the option the owner took, hold no dialogue with whoever else writes or judges it, and judge
// nothing.
#[test]
fn the_cells_that_ask_of_the_plan_s_choices_hold_no_dialogue_and_judge_nothing() {
    let compiled = compiled(&engineer());
    for asker in ["Q1", "Q2"] {
        let i = compiled.flow.place(&asker.into()).expect("the cell");
        let cell = &compiled.flow.cells()[i];
        assert_eq!(dialogues(&compiled, asker), [], "{asker}");
        assert!(cell.judges.is_empty() && cell.verdicts.is_empty(), "{asker}");
    }
}

// A judge that judges in two dialogues, the review of the code writing the plan's review as well, hands in a verdict
// whose points could go in either: refused, where it would pair with none.
#[test]
fn a_verdict_whose_judge_judges_in_more_than_one_dialogue_is_refused() {
    let source = edit(
        engineer(),
        "cells/T1.toml",
        "watches = [\"change\", \"review\",",
        "watches = [\"change\", \"review\", \"plan_review\",",
    );
    let source = edit(
        source,
        "cells/T1.toml",
        "outputs = [\"review\", \"review_ok\"]",
        "outputs = [\"review\", \"review_ok\", \"plan_review\"]",
    );
    let source = edit(
        source,
        "cells/T1.toml",
        "review = \"all\"",
        "review = \"all\"\nplan_review = \"all\"",
    );
    let what = VerdictOfDialogues {
        verdict: "review_ok".to_string(),
        dialogues: vec!["review".to_string(), "plan_review".to_string()],
    };
    assert_eq!(faults_with(&source, &has()), [at("cells/T1.toml", "outputs[1]", what)]);
}

// A judge that holds no dialogue, the review of the code reading its points in place of watching them, hands in a
// verdict whose points go nowhere a maker answers: refused (36, each that judges has a dialogue with the maker).
#[test]
fn a_verdict_whose_judge_holds_no_dialogue_is_refused() {
    let source = edit(
        engineer(),
        "cells/T1.toml",
        "watches = [\"change\", \"review\",",
        "watches = [\"change\",",
    );
    let source = edit(
        source,
        "cells/T1.toml",
        "reads = [\"plan\", \"background\", \"tree\", \"tree_entries\", \"code_reviewer_fyi_messages\"]",
        "reads = [\"plan\", \"background\", \"tree\", \"tree_entries\", \"code_reviewer_fyi_messages\", \"review\"]",
    );
    let source = edit(
        source,
        "cells/T1.toml",
        "\nreview = \"\"\"Look at what changed: accept each answer in `review` or say why not, and raise nothing new that \
         the fix did not bring up.\"\"\"",
        "",
    );
    let what = VerdictWithoutDialogue {
        verdict: "review_ok".to_string(),
    };
    assert_eq!(faults_with(&source, &has()), [at("cells/T1.toml", "outputs[1]", what)]);
}
