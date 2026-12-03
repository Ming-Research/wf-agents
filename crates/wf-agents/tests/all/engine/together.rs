//! Pause all and Start all from the command line: pressed, said with the slots by `list`; a work going on is paused with
//! the others in the batch and goes on again once `resume --all` lets it on. And the stop of the engine, which is asked
//! for on the command line alone.

use crate::engine::{Engine, Place, SCRIPT, plain};

#[test]
fn pause_all_pauses_the_work_going_on_and_resume_all_lets_it_on_again_from_the_command_line() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    // No work is going on, so nothing is paused and nothing stands paused together to start.
    assert_eq!(
        engine.says(&["pause", "--all"]),
        "No work was going on, so none was paused.\n"
    );
    assert_eq!(
        engine.says(&["resume", "--all"]),
        "No work stood paused together, so none was started.\n"
    );
    engine.add(&[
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
    assert_eq!(engine.says(&["resume", "2"]), "Work W2 goes on.\n");
    let paused = "1 paused together by you; each is let on by `wf-agents resume --all` or by itself; ";
    let said = engine.says(&["pause", "--all"]);
    assert!(
        said.starts_with(&format!("Paused 1 work together.\n{paused}")),
        "{said}"
    );
    assert!(plain(&engine.says(&["list"])).starts_with(paused));
    let said = engine.says(&["resume", "--all"]);
    assert!(said.starts_with("Started 1 work.\nWorks go on; "), "{said}");
    engine.until(&["list"], |line| {
        line.starts_with("#2 (project script) \"Greet the user\" at level 1, W2 on trial: waits at plan")
    });
}

#[test]
fn pause_and_resume_take_a_work_or_all_and_not_both() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    assert!(!engine.refuses(&["pause"]).is_empty());
    assert!(!engine.refuses(&["resume", "2", "--all"]).is_empty());
}

// A stop at once is not done without --yes, which it says, the engine still answering after it; a stop with nothing
// under way ends the engine at once, with status 0; and the engine started again stands as before, the stop over.
// Fails where a stop at once is sent without its yes, or where a stop leaves the engine running or ends it as a fault.
// About a second alone, most of it two starts of the engine; the one test of the stop through the program itself.
#[test]
fn a_stop_at_once_waits_for_its_yes_and_a_stop_with_nothing_under_way_ends_the_engine() {
    let place = Place::new(SCRIPT);
    let mut engine = Engine::start(&place);
    assert!(
        !engine.refuses(&["stop", "--yes"]).is_empty(),
        "--yes is for a stop at once"
    );
    assert_eq!(
        engine.says(&["stop", "--now"]),
        "Nothing is stopped: no round is under way, and `wf-agents stop --now --yes` stops the engine at once.\n"
    );
    assert!(
        plain(&engine.says(&["list"])).starts_with("Works go on; "),
        "the engine still answers"
    );
    assert_eq!(engine.says(&["stop"]), "The engine stopped; no round was under way.\n");
    assert!(engine.ended().success(), "a stop ends the engine with status 0");
    let again = Engine::start(&place);
    assert!(plain(&again.says(&["list"])).starts_with("Works go on; "));
}
