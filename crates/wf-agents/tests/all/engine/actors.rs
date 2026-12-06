//! Who a command that changes an item or a work is run by: a session names itself in `WF_AGENTS_SESSION`, the engine
//! keeps it with what the command did, and `show` and `changes` say it; a command run with no name is refused.

use crate::engine::{Engine, Place, SCRIPT};

/// Adds the item of the work these tests act on, as the architect's session, and gives the number of its root.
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
    assert!(engine.command_in(None, &["show", "2"]).status.success());
}

// What a session did to a work is said by `show` with who did it, each at its own time, and the add of its item with
// who added it; a pause and a letting on with the reason given for each, which `resume --why` gives as `pause --why`
// does. Fails where `show` leaves out who or gives another, for the pause, the letting on or the add, where `resume`
// refuses a reason or the history leaves it out, or where Start all takes a reason it would not keep.
#[test]
fn show_says_who_added_the_item_and_who_paused_and_let_on_the_work_with_the_reason() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    added(&engine);
    let resumed = engine.command_in(
        Some("assistant"),
        &["resume", "2", "--why", "The review it waited for is done."],
    );
    assert!(resumed.status.success(), "{}", String::from_utf8_lossy(&resumed.stderr));
    assert!(
        !engine
            .refuses(&["resume", "--all", "--why", "Every work may go on."])
            .is_empty()
    );
    assert!(
        engine
            .command_in(Some("architect"), &["pause", "2", "--why", "Wait for the review."])
            .status
            .success()
    );
    let shown = engine.says(&["show", "2"]);
    assert!(shown.contains("Paused: by the session architect."), "{shown}");
    assert!(
        shown.contains("was added as \"Greet the user\" at level 1, by the session architect"),
        "{shown}"
    );
    let history = engine.says(&["show", "2", "history"]);
    assert!(
        history.contains(": let on, by the session assistant, because \"The review it waited for is done.\"\n"),
        "{history}"
    );
    assert!(
        history.contains(": paused, by the session architect, because \"Wait for the review.\"\n"),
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
