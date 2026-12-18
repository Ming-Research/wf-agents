//! The talk between the owner and the architect, through the programs as they run: the owner says something over the
//! interface, as the page will, and the architect's commands `talks`, `talk`, `talk-say` and `wait` read and answer it,
//! over a store that outlives the engine. What the unit tests of each part cannot show is that the parts are put together
//! as the program puts them: the one set of talks that the routes and `wait` share, and the store file they read.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};

use crate::engine::{Engine, Place, SCRIPT};

/// A POST of this JSON to the engine's interface, as the owner's page makes it: the status and the body.
fn post(engine: &Engine, path: &str, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, engine.port)).expect("the engine is there");
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nX-Wf-Actor: owner\r\n\
         Connection: close\r\nContent-Length: {}\r\n\r\n{body}",
        engine.port,
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("the request is sent");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("the answer is read");
    let status = answer
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .expect("a status line");
    (status, answer.split("\r\n\r\n").nth(1).unwrap_or_default().to_string())
}

/// What the owner says in an item's talk, as having read up to this message: the request names the owner, as the page's
/// does, and the side of the message follows from it.
fn owner_says(engine: &Engine, item: u64, after: u64, text: &str) -> (u16, String) {
    let body = serde_json::json!({ "to": "architect", "after": after, "text": text }).to_string();
    post(engine, &format!("/api/v1/items/{item}/talk"), &body)
}

/// Adds an item of the trial flow under a home of its own, which is held: no work of it goes on. The first item added is
/// #3, the second #5.
fn add(engine: &Engine, title: &str) {
    engine.add(&[
        "add",
        "--title",
        title,
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        "request=Please.",
    ]);
}

/// The lines of an answer of `wait` that are about an item's talk.
fn talk_lines(said: &str) -> Vec<&str> {
    said.lines().filter(|line| line.contains(" in its talk ")).collect()
}

// Reference: the commands' own help (`wf-agents help` of talks, talk and talk-say), taken through the running programs:
// the owner says something over the interface, and the architect finds it with `talks`, reads it with `talk`, is given
// it by `wait` from the mark of the one before, answers it with `talk-say`, and `talks` and `wait` then say it is
// answered; what the architect said in turn is read back as said. Words are in Chinese and come from a file. What it
// shows that the tests of the routes and of the wake do not is the program's own part: the process of `wait` reads the
// line of the talk as the engine gives it over the interface and says it in its words. Fails where any of the commands
// is not wired to the engine's talks, where `wait` does not give the message or gives it after it is answered, or where
// the text is changed on its way.
#[test]
fn what_the_owner_says_is_found_read_waited_for_and_answered_through_the_architects_commands() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    assert_eq!(engine.says(&["talks"]), "No item that the owner follows has a talk.\n");
    add(&engine, "Greet the user");
    let said = engine.says(&["wait", "--for", "0"]);
    assert!(talk_lines(&said).is_empty(), "{said}");
    let mark = said
        .trim_end()
        .rsplit_once("wf-agents wait --since ")
        .map(|(_, mark)| mark.to_string())
        .unwrap_or_else(|| panic!("no mark: {said}"));

    // The owner's message is given by the next `wait` that asks from the mark of the one before.
    assert_eq!(owner_says(&engine, 3, 0, "为什么这件还没开始？").0, 200);
    let held = engine.says(&["wait", "--since", &mark, "--for", "0"]);
    let lines = talk_lines(&held);
    assert_eq!(lines.len(), 1, "{held}");
    assert!(
        lines[0].starts_with("Item #3 \"Greet the user\", work W3: the owner said 1 message in its talk that the architect has not answered, the oldest ")
            && lines[0].ends_with("ago: `wf-agents talk 3` reads it."),
        "{held}"
    );

    let listed = engine.says(&["talks"]);
    assert!(
        listed.starts_with("1. Item #3 \"Greet the user\" of script: 1 message, the owner spoke last ")
            && listed.contains("waits for the architect: 1 message of the owner's unanswered"),
        "{listed}"
    );
    assert!(!listed.trim_start().starts_with('{'), "{listed}");
    let talk = engine.says(&["talk", "3"]);
    assert!(
        talk.contains("Message 1, the owner, ") && talk.contains("read up to 0, unanswered:\n  为什么这件还没开始？"),
        "{talk}"
    );
    assert!(
        talk.contains("`wf-agents talk-say 3 --to ROLE --after 1 --text TEXT`"),
        "{talk}"
    );

    // The answer is words from a file, with a line break at its end.
    let file = place.dir.path().join("answer.txt");
    std::fs::write(&file, "它在等 #3 合并。\n第二行。\n").unwrap();
    let said = engine.says(&[
        "talk-say",
        "3",
        "--to",
        "owner",
        "--after",
        "1",
        "--file",
        file.to_str().unwrap(),
    ]);
    assert_eq!(said, "Said as message 2 in the talk of item #3.\n");
    let listed = engine.says(&["talks"]);
    assert!(
        listed.contains("waits for the owner: 1 message of the architect's unanswered")
            && !listed.contains("waits for the architect"),
        "what the architect said is unanswered, the owner's is not: {listed}"
    );
    let talk = engine.says(&["talk", "3"]);
    assert!(
        talk.contains("Message 1, the owner, ") && talk.contains(", read up to 0, answered:"),
        "{talk}"
    );
    assert!(
        talk.contains(", read up to 1, unanswered:\n  它在等 #3 合并。\n  第二行。"),
        "{talk}"
    );
    // What the architect said to the owner is no wait of the planner's own, and what the owner said is answered.
    let after = engine.says(&["wait", "--for", "0"]);
    assert!(talk_lines(&after).is_empty(), "{after}");
}

// Reference: the interface's documented refusals (404, 422, 400), said by the commands on the error stream and failing
// them, and clap's own refusal of a missing required argument: a message that cannot be kept is not kept, and the commands
// say why in the engine's words. Fails where a refused message is kept or a refusal is said with a success.
#[test]
fn the_commands_refuse_a_message_that_cannot_be_kept_and_say_why() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    add(&engine, "Greet the user");
    let words = engine.refuses(&["talk-say", "9", "--to", "owner", "--after", "0", "--text", "Hello."]);
    assert!(words.contains("There is no item #9."), "{words}");
    let words = engine.refuses(&["talk-say", "3", "--to", "owner", "--after", "0", "--text", "   "]);
    assert!(words.contains("A message of the item's talk says nothing."), "{words}");
    let words = engine.refuses(&["talk-say", "3", "--to", "owner", "--after", "3", "--text", "Hello."]);
    assert!(
        words.contains("the talk was read up to message 3, and the talk holds 0."),
        "{words}"
    );
    let words = engine.refuses(&["talk-say", "3", "--to", "owner", "--text", "Hello."]);
    assert!(words.contains("--after"), "{words}");
    let words = engine.refuses(&["talk-say", "3", "--to", "owner", "--after", "0"]);
    assert!(words.contains("--text") || words.contains("--file"), "{words}");
    let words = engine.refuses(&[
        "talk-say", "3", "--to", "owner", "--after", "0", "--text", "a", "--file", "b",
    ]);
    assert!(words.contains("cannot be used with"), "{words}");
    let words = engine.refuses(&["talk", "9"]);
    assert!(words.contains("There is no item #9."), "{words}");
    assert_eq!(engine.says(&["talks"]), "No item that the owner follows has a talk.\n");
    assert_eq!(
        engine.says(&["talk", "3"]),
        "Item #3 \"Greet the user\" of script: no one has said anything in its talk yet.\n"
    );
}

// Reference: decision tables-only-added-to and the owner's background (the talk is kept by the engine, and a new session
// of the architect reads it again): what is said is in the store's file, so an engine started again on the same data
// directory gives it, with what the architect had answered answered. Fails where a talk is kept in memory alone or the
// file is not the one the engine reads it from at its start.
#[test]
fn a_talk_outlives_the_engine_and_what_was_answered_stays_answered() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    add(&engine, "Greet the user");
    add(&engine, "Say goodbye");
    assert_eq!(owner_says(&engine, 3, 0, "First item, first question.").0, 200);
    assert_eq!(owner_says(&engine, 5, 0, "Second item, a question.").0, 200);
    engine.says(&["talk-say", "5", "--to", "owner", "--after", "1", "--text", "Answered."]);
    drop(engine);

    let engine = Engine::start(&place);
    let listed = engine.says(&["talks"]);
    let lines: Vec<&str> = listed.lines().collect();
    assert!(
        lines[0].contains("Item #3 \"Greet the user\"") && lines[0].contains("waits for the architect"),
        "{listed}"
    );
    assert!(
        lines[1].contains("Item #5 \"Say goodbye\"") && lines[1].contains("answered"),
        "{listed}"
    );
    let said = engine.says(&["wait", "--for", "0"]);
    let waits = talk_lines(&said);
    assert_eq!(waits.len(), 1, "{said}");
    assert!(waits[0].starts_with("Item #3 "), "{said}");
    // Numbers go on from where they were.
    assert_eq!(owner_says(&engine, 3, 1, "Another.").1.trim(), "{\"n\":2}");
}

// Reference: the commands' own help: the list is bounded by `--limit` and says how to get the rest, and `talk` bounds the
// messages it gives and says how to get the earlier ones (principle a-look-brings-back-little). Taken over a running
// engine so that the bound holds where the page of the list is the engine's. Fails where a limit is not kept or the rest
// is not said.
#[test]
fn the_list_and_a_talk_are_cut_at_their_limits_and_say_how_to_get_the_rest() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    for title in ["One", "Two", "Three"] {
        add(&engine, title);
    }
    for item in [3, 5, 7] {
        assert_eq!(owner_says(&engine, item, 0, "A question.").0, 200);
    }
    let listed = engine.says(&["talks", "--limit", "2"]);
    let numbered: Vec<&str> = listed
        .lines()
        .filter(|l| l.starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    assert_eq!(numbered.len(), 2, "{listed}");
    assert!(listed.contains("And 1 more: wf-agents talks --from 3"), "{listed}");
    let rest = engine.says(&["talks", "--from", "3", "--limit", "2"]);
    assert!(rest.starts_with("3. Item #"), "{rest}");
    assert!(!rest.contains("more:"), "{rest}");
    for n in 1..=5 {
        assert_eq!(owner_says(&engine, 3, 0, &format!("again {n}")).0, 200);
    }
    let talk = engine.says(&["talk", "3", "--limit", "2"]);
    assert!(
        talk.contains("4 messages earlier, left out: wf-agents talk 3 --from 1"),
        "{talk}"
    );
    assert_eq!(talk.matches("Message ").count(), 2, "{talk}");
    let from = engine.says(&["talk", "3", "--from", "5", "--limit", "2"]);
    assert!(from.contains("Message 5,") && from.contains("Message 6,"), "{from}");
}

// Reference: #556 as the owner settled it, and #696 for what is read: taken through the running programs, `talks` lists
// only the items the owner follows; the owner's word in an item's talk follows it; the architect's message in a followed
// item is unread, as `show` says, until the owner says something after it, and `clear`, which is of the card's
// sections, does not read it. What it shows that the tests of the routes and the driver do not is that the program's own
// commands read the one definition of what is unread, the talk's messages among it. Fails where `talks` gives an item
// not followed, where the owner's word does not bring it back into the list, where `show` does not name the architect's
// message as unread, where a `clear` reads it, or where the owner's words after it leave it unread.
#[test]
fn the_list_holds_only_followed_items_and_the_architects_message_is_unread_until_the_owner_says_something_after_it() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    add(&engine, "Greet the user");
    add(&engine, "Say goodbye");
    engine.says(&["unfollow", "5", "--why", "Not mine to watch."]);
    engine.says(&[
        "talk-say",
        "5",
        "--to",
        "owner",
        "--after",
        "0",
        "--text",
        "A question about the second.",
    ]);
    assert_eq!(engine.says(&["talks"]), "No item that the owner follows has a talk.\n");
    // The owner answers in the second item's talk: it is followed again, and listed.
    assert_eq!(owner_says(&engine, 5, 1, "An answer.").0, 200);
    let listed = engine.says(&["talks"]);
    assert!(listed.starts_with("1. Item #5 \"Say goodbye\""), "{listed}");
    assert!(!listed.contains("Item #3 "), "{listed}");
    // The architect answers in the first, which `add` followed: the answer is new there until it is cleared.
    assert_eq!(owner_says(&engine, 3, 0, "A question.").0, 200);
    engine.says(&["talk-say", "3", "--to", "owner", "--after", "1", "--text", "An answer."]);
    let shown = engine.says(&["show", "3"]);
    assert!(
        shown.contains("\n  message 2 of the architect in the item's talk\n"),
        "{shown}"
    );
    // A clear is of the sections of the card: the message stays unread.
    engine.says(&["clear", "3"]);
    let shown = engine.says(&["show", "3"]);
    assert!(
        shown.contains("\n  message 2 of the architect in the item's talk\n"),
        "{shown}"
    );
    // The owner's next words in the talk read it.
    assert_eq!(owner_says(&engine, 3, 2, "Thanks.").0, 200);
    let shown = engine.says(&["show", "3"]);
    assert!(shown.contains("\nFollowed: yes, and nothing is new.\n"), "{shown}");
}
