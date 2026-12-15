//! Pause all and Start all from the command line: pressed, said with the slots by `list`; a work going on is paused with
//! the others in the batch and goes on again once `resume --all` lets it on. And the stop of the engine, which is asked
//! for on the command line alone.

use crate::engine::{Engine, Place, SCRIPT, launches, plain, unstamped};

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
    assert_eq!(engine.says(&["resume", "3"]), "Work W3 goes on.\n");
    let paused = "1 paused together by the owner, a session or an architect of a project; each is let on by \
                  `wf-agents resume --all` or by itself; ";
    let said = engine.says(&["pause", "--all"]);
    assert!(
        said.starts_with(&format!("Paused 1 work together.\n{paused}")),
        "{said}"
    );
    assert!(plain(&engine.says(&["list"])).starts_with(paused));
    let said = engine.says(&["resume", "--all"]);
    assert!(said.starts_with("Started 1 work.\nWorks go on; "), "{said}");
    engine.until(&["list"], |line| {
        line.starts_with("#3 (project script) \"Greet the user\" at level 1, W3 on trial: waits at plan")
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
    assert_eq!(
        engine.says(&["stop"]),
        "Stop requested. No round was under way. Queued works can still merge.\n"
    );
    assert!(engine.ended().success(), "a stop ends the engine with status 0");
    // The stop the owner asked for is how the first launch ended.
    let first = launches(&place.data());
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(first[0].1.as_deref(), Some("Stopped"), "{first:?}");
    let again = Engine::start(&place);
    assert!(plain(&again.says(&["list"])).starts_with("Works go on; "));
}

// A signal that would end the program ends the engine in order instead, with status 0, and the launch's end is kept as
// that signal, saying which; the log says the signal when it is taken and that the engine stopped on it, not that it was
// asked to stop. Fails where the signal kills the program, which then has no exit code, where the launch is left with no
// end or with another, or where the log says the stop as the owner's.
#[test]
fn a_signal_that_would_end_the_program_ends_the_engine_in_order_and_keeps_its_launch_as_ended_by_it() {
    let place = Place::new(SCRIPT);
    let mut engine = Engine::start(&place);
    engine.signal(rustix::process::Signal::TERM);
    let status = engine.ended();
    assert_eq!(status.code(), Some(0), "the signal ended the program: {status:?}");
    let mut log = Vec::new();
    loop {
        let line = engine.log_line();
        if line.is_empty() {
            break;
        }
        log.extend_from_slice(line.as_bytes());
    }
    let log = unstamped(&log);
    assert!(
        log.contains("The program was sent TERM: the engine stops.\n"),
        "{log:?}"
    );
    assert!(
        log.contains("The engine stopped, on the signal it was sent."),
        "{log:?}"
    );
    assert!(!log.contains("as it was asked to"), "{log:?}");
    assert_eq!(
        launches(&place.data()),
        [(
            1,
            Some("Signal".to_string()),
            Some("the program was sent TERM".to_string())
        )]
    );
}
