//! `wf-agents fork`, through the running engine: what cannot be forked is said so, as the engine says it.

use crate::engine::{Engine, Place, SCRIPT};

#[test]
fn a_fork_of_a_round_that_did_not_run_or_of_no_work_is_refused_with_why() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let question = place.data().join("question.md");
    std::fs::write(&question, "Which words can be read two ways?").expect("written");
    let question = question.to_string_lossy().to_string();
    let added = engine.add(&[
        "add",
        "--title",
        "Greet the user",
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        "request=Greet the user, please.",
    ]);
    assert!(added.starts_with("Added item #3 with its work W3"), "{added}");
    // A scripted round runs on no agents' program, so no round of the work ran on one.
    let said = engine.refuses(&["fork", "3", "1", "--question", &question, "--into", "found"]);
    assert_eq!(said.trim_end(), "W3 has no round of run 1 that ran.");
    let said = engine.refuses(&[
        "fork",
        "3",
        "1",
        "--round",
        "2",
        "--question",
        &question,
        "--into",
        "found",
    ]);
    assert_eq!(said.trim_end(), "W3 has no round 2 of run 1 that ran.");
    let said = engine.refuses(&["fork", "9", "1", "--question", &question, "--into", "found"]);
    assert_eq!(said.trim_end(), "There is no work W9.");
    let empty = place.data().join("empty.md");
    std::fs::write(&empty, " \n").expect("written");
    let said = engine.refuses(&[
        "fork",
        "3",
        "1",
        "--question",
        &empty.to_string_lossy(),
        "--into",
        "found",
    ]);
    assert_eq!(said.trim_end(), "The question says nothing.");
    let blank = engine.refuses(&["fork", "3", "1", "--question", &question, "--into", " "]);
    assert_eq!(blank.trim_end(), "The block the answer is written in is not named.");
    // Where the answer is written is part of the request: a fork asked with none is refused by the command line.
    let said = engine.refuses(&["fork", "3", "1", "--question", &question]);
    assert!(said.contains("--into"), "{said}");
}
