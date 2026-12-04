//! Who a command that changes an item or a work is run by: a session names itself in `WF_AGENTS_SESSION`, the engine
//! keeps it with what the command did, and `show` and `changes` say it; a command run with no name is refused.

use crate::engine::{Engine, Place, SCRIPT};

// A command that acts on an item or a work carries the name of its session, and the engine refuses one that has none,
// saying how to give it; what a session did is said by `show`, with the reason it gave, and by `changes`, which also
// lists a text it rewrote. Fails where a command with no session is taken, where a text is written with no reason, or
// where `show` or `changes` leave out who did a thing or give another.
#[test]
fn a_command_is_kept_with_the_session_that_ran_it_and_is_refused_with_none_and_show_and_changes_say_who() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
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

    // With no session named, an act on an item or a work is refused with how to name one, and nothing is done.
    let out = engine.command_in(None, &["pause", "2"]);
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
    // What only looks needs no name.
    assert!(engine.command_in(None, &["show", "2"]).status.success());

    // A session lets the work on and another pauses it: the work says by whom, each at its own time.
    assert!(engine.command_in(Some("assistant"), &["resume", "2"]).status.success());
    assert!(
        engine
            .command_in(Some("architect"), &["pause", "2", "--why", "Wait for the review."])
            .status
            .success()
    );
    let shown = engine.says(&["show", "2"]);
    assert!(shown.contains("Paused: by the session architect."), "{shown}");
    let history = engine.says(&["show", "2", "history"]);
    assert!(history.contains(": let on, by the session assistant\n"), "{history}");
    assert!(
        history.contains(": paused, by the session architect, because \"Wait for the review.\"\n"),
        "{history}"
    );
    // What the add wrote, before a session was told apart from the owner, is the architect's session here.
    assert!(history.contains(", by the session architect"), "{history}");

    // A text is written with its reason, which `changes` lists with who wrote it; one with none is refused.
    let refused = engine.refuses(&["write", "2", "opinions", "--text", "Keep it short."]);
    assert!(refused.contains("says why it is written"), "{refused}");
    engine.says(&[
        "write",
        "2",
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
    let history = engine.says(&["show", "2", "history"]);
    assert!(
        history.contains(": wrote opinions, by the session architect, because \"The writer wants it short.\"\n"),
        "{history}"
    );
}
