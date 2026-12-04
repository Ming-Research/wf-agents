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
fn has() -> Has {
    Has {
        sources: names(&[
            "answer",
            "asked",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "head",
            "test_times",
            "expected_files",
            "fork_runs",
            "test_runs",
            "tree",
            "words",
        ]),
        acts: names(&["start", "check", "mergeable", "merge"]),
        tools: names(&["fork", "query", "run_tests", "version"]),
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

// A cell's own words and questions are datums the cells write: the engine fills a text for each kind of version of
// them (`Has::cell_texts`), so each cell's datum of the source that lacks one is refused, at its file's `writes`.
#[test]
fn a_cells_own_datum_that_lacks_a_text_the_engine_fills_for_the_cells_that_write_it_is_refused() {
    let needs = Has {
        cell_texts: [("words".to_string(), vec!["owner".to_string(), "nonesuch".to_string()])].into(),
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
        ["d1_words", "i1_words", "q1_words", "q2_words", "r1_words"],
        "{faults:#?}"
    );
}

// The research and the deep research both make the plan: each watches something else the other writes, and neither
// judges the other. They hold no dialogue with each other, and each answers the better-way cells, the plan's review,
// the tree's review and the implementation's doubts by what that one watches of what it writes, the plan, and by
// nothing the other watches.
#[test]
fn two_cells_that_make_the_plan_hold_no_dialogue_with_each_other() {
    let compiled = compiled(&engineer());
    let plan: Vec<String> = ["plan_owner", "plan_agent", "acceptance"].map(String::from).to_vec();
    for maker in ["R1", "D1"] {
        assert_eq!(
            dialogues(&compiled, maker),
            [
                ("better_found".to_string(), plan.clone()),
                ("plan_doubts".to_string(), plan.clone()),
                ("plan_review".to_string(), plan.clone()),
                ("tree_review".to_string(), plan.clone()),
            ],
            "{maker}"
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
        "watches = [\"change\", \"review\"]",
        "watches = [\"change\", \"review\", \"plan_review\"]",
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
        "watches = [\"change\", \"review\"]",
        "watches = [\"change\"]",
    );
    let source = edit(
        source,
        "cells/T1.toml",
        "reads = [\"plan\", \"background\", \"tree\", \"tree_entries\"]",
        "reads = [\"plan\", \"background\", \"tree\", \"tree_entries\", \"review\"]",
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
