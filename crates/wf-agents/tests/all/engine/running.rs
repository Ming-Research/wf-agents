//! Whether the engine runs, from the command line: the running scope opened and closed, each said with the slots as
//! `list` says it first, and a work that begins its rounds only while its item is open. And the stop of the engine,
//! which is asked for on the command line alone.

use crate::engine::{Engine, Place, SCRIPT, STOPPED, launches, plain, plain_line, unstamped};

// Fails where an open or a close leaves another scope than it says, or where a work runs outside the running scope.
#[test]
fn open_and_close_set_what_runs_and_say_how_the_engine_stands_after_them() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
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
    // Opened whole, the project runs: the greeting runs its plan until the plan reaches its limit of returns.
    let said = engine.says(&["open", "--all"]);
    assert!(
        said.starts_with(
            "script: 3 more items run now, 2 of them waiting for items.\nRunning: every project is open; slots held: script "
        ),
        "{said}"
    );
    assert!(plain(&engine.says(&["list"])).starts_with("Running: every project is open; "));
    engine.until(&["show", "3"], |line| line.starts_with("  limit: "));
    // Closed whole, nothing runs, and the work waiting for the owner gives back its slot.
    assert_eq!(engine.says(&["close", "--all"]), format!("{STOPPED}\n"));
    engine.says(&["let-go", "3", "--halt", "2"]);
    engine.until(&["list"], |line| {
        plain_line(line).ends_with("W3 on trial: out of scope at plan")
    });
    // Opened alone, the greeting goes on to its end.
    let said = engine.says(&["open", "3"]);
    assert!(
        said.starts_with(
            "script: 1 more item runs now, 0 of them waiting for items.\nRunning in part: open are #3 and what they depend on; "
        ),
        "{said}"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#3 (project script) \"Greet the user\" at level 1, W3 on trial: merged"
    });
}

#[test]
fn open_and_close_take_an_item_or_all_and_not_both() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    assert!(!engine.refuses(&["open"]).is_empty());
    assert!(!engine.refuses(&["close", "2", "--all"]).is_empty());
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
        plain(&engine.says(&["list"])).starts_with(STOPPED),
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
    assert!(plain(&again.says(&["list"])).starts_with(STOPPED));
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
