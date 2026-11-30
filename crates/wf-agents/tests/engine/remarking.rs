//! The architect's remark on a question, through the programs as they run: the command reaches the engine's act, and
//! what the engine refuses is said and fails the command. A script asks no question, so a remark that is kept is tested
//! over the interface's routes (crate `web`, the tests `routes`).

use crate::{Engine, Place, SCRIPT};

// Reference: the command's own help (`wf-agents help remark`) and the interface's refusals, taken through the running
// programs: what the remark says comes from the words given or from a file, and a remark the engine does not take is
// said on the error stream in the engine's words. Fails where the command is not wired to the act of the work, where
// the file's words are not what is sent, or where a refusal is said with a success.
#[test]
fn a_remark_the_engine_does_not_take_is_refused_and_says_why() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.says(&[
        "add",
        "--title",
        "Greet the user",
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        "request=Please.",
    ]);
    let words = engine.refuses(&["remark", "1", "which", "1", "--text", "Take 1."]);
    assert!(words.contains("The work has no question which."), "{words}");
    let words = engine.refuses(&["remark", "9", "which", "1", "--text", "Take 1."]);
    assert!(words.contains("There is no work W9."), "{words}");
    let file = place.dir.path().join("remark.md");
    let path = file.to_str().unwrap();
    let words = engine.refuses(&["remark", "1", "which", "1", "--file", path]);
    assert!(words.contains("remark.md: "), "{words}");
    std::fs::write(&file, " \n").unwrap();
    let words = engine.refuses(&["remark", "1", "which", "1", "--file", path]);
    assert!(words.contains("A remark says something: give it words."), "{words}");
    std::fs::write(&file, "建议选 1。\n").unwrap();
    let words = engine.refuses(&["remark", "1", "which", "1", "--file", path]);
    assert!(words.contains("The work has no question which."), "{words}");
    let words = engine.refuses(&["remark", "1", "which", "1"]);
    assert!(words.contains("--text") || words.contains("--file"), "{words}");
    // Nothing of it stands: no question of the work is there to wait for one.
    let said = engine.says(&["wait", "--for", "0"]);
    assert!(!said.contains("no remark"), "{said}");
}
