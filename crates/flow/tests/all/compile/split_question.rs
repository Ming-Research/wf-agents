//! The question in which a cell asks how its work is to be split, named by the cell's file (`split_question`): one of
//! the questions of an agent's cell's own, compiled into what the engine needs of the cell, so that the engine's code
//! names no question (principle engine-knows-no-cell).

use flow::FaultKind::*;

use super::watching::{answer_asks, compiled_all, has_all};
use crate::support::{at, edit, faults, faults_with, valid};

/// The question the tests name.
const SPLIT: &str = "split_question = \"split\"";

/// The fault of a cell that names the question `split` and cannot ask it.
fn cannot_ask(file: &str) -> flow::Fault {
    let what = CannotAskHowToSplit {
        question: "split".to_string(),
    };
    at(file, "split_question", what)
}

// An agent's cell that writes questions of its own names the question it asks how its work is to be split in, and the
// cell's spec holds the name; a cell that names none holds none. Fails where the name is not compiled into the spec, or
// is given to a cell that names none.
#[test]
fn the_question_an_agent_s_cell_asks_how_its_work_is_split_in_is_compiled_into_its_spec() {
    let source = edit(
        answer_asks(),
        "cells/answer.toml",
        "limit = 5",
        &format!("limit = 5\n{SPLIT}"),
    );
    let compiled = compiled_all(&source);
    let split = |id: &str| {
        let cell = (compiled.cells.iter()).find(|c| c.id.as_str() == id).expect("the cell");
        cell.split_question.clone()
    };
    assert_eq!(split("answer"), Some("split".to_string()));
    assert_eq!(split("plan"), None);
}

// Only an agent's cell that writes questions of its own can ask how its work is to be split: an engine's cell asks
// nothing, and an agent's cell with no questions of its own has none to ask in. Each is refused at the key. Fails where
// either compiles, or is refused elsewhere than at `split_question`.
#[test]
fn only_an_agent_s_cell_that_writes_questions_of_its_own_names_a_question_it_asks_how_its_work_is_split_in() {
    let engine = edit(
        answer_asks(),
        "cells/check.toml",
        "act = \"check\"",
        &format!("act = \"check\"\n{SPLIT}"),
    );
    assert_eq!(faults_with(&engine, &has_all()), [cannot_ask("cells/check.toml")]);
    let no_questions = edit(
        valid(),
        "cells/plan.toml",
        "outputs = [\"plan\"]",
        &format!("outputs = [\"plan\"]\n{SPLIT}"),
    );
    assert_eq!(faults(&no_questions), [cannot_ask("cells/plan.toml")]);
}
