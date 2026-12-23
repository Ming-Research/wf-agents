//! Who a command that changes an item or a work is run by: a session names itself in `WF_AGENTS_SESSION`, the engine
//! keeps it with what the command did, and `show` and `changes` say it; a command run with no name is refused.

use crate::engine::{Engine, Place, SCRIPT};

/// Adds the item of the work these tests act on, as the architect's session, and gives the number of its home.
fn added(engine: &Engine) -> String {
    let home = engine.home();
    engine.says(&[
        "add",
        "--title",
        "Greet the user",
        "--flow",
        "trial",
        "--project",
        "script",
        "--under",
        &home,
        "--write",
        "request=Greet the user, please.",
    ]);
    home
}

// A command that acts on an item or a work and carries no session name is refused, saying how to give one, and does
// nothing; what only looks needs no name. Fails where a command with no session is taken.
#[test]
fn a_command_that_acts_with_no_session_is_refused_saying_how_to_name_one_and_looking_needs_none() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let home = added(&engine);
    let out = engine.command_in(None, &["close", "3"]);
    assert!(!out.status.success());
    let said = String::from_utf8(out.stderr).expect("the refusal is text");
    assert!(
        said.contains("names nobody") && said.contains("WF_AGENTS_SESSION"),
        "{said}"
    );
    let out = engine.command_in(
        None,
        &[
            "add",
            "--title",
            "Nameless",
            "--flow",
            "trial",
            "--project",
            "script",
            "--under",
            &home,
        ],
    );
    assert!(!out.status.success());
    let said = String::from_utf8(out.stderr).expect("the refusal is text");
    assert!(said.contains("names nobody"), "{said}");
    assert!(engine.command_in(None, &["show", "3"]).status.success());
}

// What a session did to a work is said by `show` with who did it, each at its own time, and the add of its item with
// who added it; a cancel and a reopen with the reason given for each. Fails where `show` leaves out who or gives
// another, for the cancel, the reopen or the add, or where the history leaves out a reason.
#[test]
fn show_says_who_added_the_item_and_who_cancelled_and_reopened_it_with_the_reason() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    added(&engine);
    let cancelled = engine.command_in(Some("assistant"), &["cancel", "3", "--why", "Not wanted now."]);
    assert!(
        cancelled.status.success(),
        "{}",
        String::from_utf8_lossy(&cancelled.stderr)
    );
    let reopened = engine.command_in(Some("architect"), &["reopen", "3", "--why", "Wanted after all."]);
    assert!(
        reopened.status.success(),
        "{}",
        String::from_utf8_lossy(&reopened.stderr)
    );
    let shown = engine.says(&["show", "3"]);
    assert!(
        shown.contains("was added as \"Greet the user\" at level 1, by the session architect"),
        "{shown}"
    );
    let history = engine.says(&["show", "3", "history"]);
    assert!(
        history.contains(": cancelled, by the session assistant, because \"Not wanted now.\"\n"),
        "{history}"
    );
    assert!(
        history.contains(": reopened, by the session architect, because \"Wanted after all.\"\n"),
        "{history}"
    );
}

// A text is written with its reason, which `changes` lists with who wrote it and `show` history says; one with no
// reason is refused. Fails where a text is written with none, or `changes` or `show` leave out who or why.
#[test]
fn a_text_is_written_with_its_reason_and_changes_and_show_say_who_wrote_it_and_why() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    added(&engine);
    let refused = engine.refuses(&["write", "3", "opinions", "--text", "Keep it short."]);
    assert!(refused.contains("says why it is written"), "{refused}");
    engine.says(&[
        "write",
        "3",
        "opinions",
        "--text",
        "Keep it short.",
        "--why",
        "The writer wants it short.",
    ]);
    let changes = engine.says(&["changes"]);
    assert!(
        changes
            .contains("had its opinions rewritten, by the session architect, because \"The writer wants it short.\"."),
        "{changes}"
    );
    let history = engine.says(&["show", "3", "history"]);
    assert!(
        history.contains(": wrote opinions, by the session architect, because \"The writer wants it short.\"\n"),
        "{history}"
    );
}

// A command line run with the variable the engine gives agents' programs refuses what reaches the engine, a command
// that only looks as well as one that acts, and keeps what reads only its files; run without it, both are taken. Fails
// where an agent can list or change the works by the command line.
#[test]
fn a_command_that_reaches_the_engine_is_refused_to_an_agents_program() {
    let beside = include_str!("../../../../../flow/agents/refused.toml");
    assert!(
        beside.contains("WF_AGENTS_AGENT = \"1\""),
        "the engine gives agents the marker"
    );
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let home = added(&engine);
    let agent = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
            .args(args)
            .env("WF_AGENTS_AGENT", "1")
            .env("WF_AGENTS_SESSION", "architect")
            .output()
            .expect("the command runs")
    };
    let port = engine.port.to_string();
    for args in [&["list"][..], &["show", "3"], &["close", &home]] {
        let out = agent(&[args, &["--port", &port]].concat());
        assert!(!out.status.success(), "{args:?}");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains("an agent may not run this command"), "{args:?}: {said}");
    }
    assert!(agent(&["help", "list"]).status.success());
    assert!(engine.command(&["list"]).status.success());
}
