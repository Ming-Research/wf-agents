//! Every command that changes a work keeps the session that ran it, read back from the file the engine keeps. The
//! reference is the schema's own account of `acted` (a row for each thing a person did, naming the owner as `"Owner"` and
//! a session as `{"Session":"name"}`, and none for what the engine did), read straight from the store's file.

use rusqlite::Connection;

use crate::engine::{Engine, Place, SCRIPT};

/// The makers kept for work 2, in the order of the things they made.
fn makers(data: &std::path::Path) -> Vec<String> {
    let db = Connection::open(data.join("store.sqlite")).expect("the store opens");
    let mut query = db
        .prepare("SELECT by FROM acted WHERE work = 2 ORDER BY place")
        .expect("the query is made");
    query
        .query_map([], |row| row.get::<_, String>(0))
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

// A name a session may not take, or one with a space, is refused and keeps nothing; then each command that changes a
// work (let on, pause, clear, unfollow, follow, a word in the talk, cancel, reopen) is run by a session of its own name,
// and the store holds one row for each, in order, none for the owner, and none for what was refused. Fails where a
// command keeps no one, keeps another session, or a refused name is kept.
#[test]
fn each_command_that_changes_a_work_keeps_the_session_that_ran_it_and_a_refused_name_keeps_nothing() {
    let place = Place::new(SCRIPT);
    let mut engine = Engine::start(&place);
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
    for name in ["owner", "Owner", "engine", "a b", "a\tb"] {
        let out = engine.command_in(Some(name), &["resume", "2"]);
        assert!(!out.status.success(), "the name {name:?} is refused");
    }
    let commands: [(&str, &[&str]); 8] = [
        ("s_resume", &["resume", "2"]),
        ("s_pause", &["pause", "2", "--why", "Hold it."]),
        ("s_clear", &["clear", "2"]),
        ("s_unfollow", &["unfollow", "2", "--why", "Not for the owner."]),
        ("s_follow", &["follow", "2", "--why", "For the owner."]),
        ("s_talk", &["talk-say", "2", "--after", "0", "--text", "Hello."]),
        ("s_cancel", &["cancel", "2", "--why", "Joined into another."]),
        ("s_reopen", &["reopen", "2", "--why", "Wanted after all."]),
    ];
    for (session, args) in commands {
        let out = engine.command_in(Some(session), args);
        assert!(
            out.status.success(),
            "{args:?} as {session}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    engine.signal(rustix::process::Signal::TERM);
    assert!(engine.ended().success());
    // The add is the architect's, as the tests name it; what follows is each session's, once, in the order run.
    let kept = makers(&place.data());
    let after_the_add: Vec<&str> = kept
        .iter()
        .map(String::as_str)
        .filter(|by| *by != r#"{"Session":"architect"}"#)
        .collect();
    let expected: Vec<String> = commands
        .iter()
        .map(|(session, _)| format!(r#"{{"Session":"{session}"}}"#))
        .collect();
    assert_eq!(after_the_add, expected, "all kept: {kept:?}");
}
