//! The talk between the owner and the architect at its edges: what the architect says alone is no wait of the owner's and
//! wakes no one with nothing; what the owner said is given as the talk goes on and for an item whose work has ended;
//! numbers the store cannot hold are no item; a text is kept as it was said; messages said at once are each kept.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::{START, get_json, pass, post, post_text, refused, running};

/// An item of the trial flow, of this project, added held: no work of it is going on.
fn item(title: &str) -> Value {
    json!({
        "title": title,
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    })
}

/// Says this in the item's talk, from this side, as having read up to this message; the answer.
async fn says(router: &axum::Router, item: u64, from: &str, after: u64, text: &str) -> (StatusCode, Value) {
    let body = json!({ "from": from, "after": after, "text": text });
    post(router, &format!("/api/v1/items/{item}/talk"), &body).await
}

/// The lines of an answer of `wait` that are about a talk.
fn talk_lines(answer: &Value) -> Vec<Value> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == json!("talk"))
        .cloned()
        .collect()
}

/// What the item's summary says of what its work waits on the owner for, which the page counts in red, and of what is
/// new in it, which the page counts in blue.
async fn counted(router: &axum::Router) -> (Value, Value, Value) {
    let items = get_json(router, "/api/v1/items").await;
    let work = &items["items"][0]["work"];
    (work["waits"].clone(), work["ahead"].clone(), work["news"].clone())
}

// Reference: decision an-architects-unanswered-words-are-not-counted-as-waiting-on-the-owner (design/decisions/architect/
// talk.md) and the owner's background, item 3: what the architect says to the owner and the owner has not answered is no
// wait of the owner's, so `wait` gives no line for it and the item's summary does not count it among what waits on the
// owner; of an item the owner does not follow, nothing is new for it either. Fails where the architect's words make a
// `talk` line, change what an item says it waits for, or are new in an item that is not followed.
#[tokio::test(start_paused = true)]
async fn what_the_architect_said_alone_is_given_to_no_one_and_is_counted_as_no_wait() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/items", &item("Greet the user")).await.0,
        StatusCode::OK
    );
    pass(1000).await;
    let before = counted(router).await;
    assert_eq!(before.2, json!([]), "an item the owner does not follow has news");
    let wait_before = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        says(router, 1, "architect", 0, "Which of the two should go first?").await,
        (StatusCode::OK, json!({ "n": 1 }))
    );
    assert_eq!(
        says(router, 1, "architect", 0, "And one more question.").await,
        (StatusCode::OK, json!({ "n": 2 }))
    );
    assert_eq!(counted(router).await, before);
    let after = get_json(router, "/api/v1/attention").await;
    assert_eq!(talk_lines(&after), Vec::<Value>::new(), "{after}");
    assert_eq!(after["lines"], wait_before["lines"], "{after}");
}

// Reference: the contract of `wait` (decision nothing-is-pushed-to-the-planner): it returns when something needs whoever
// plans the work. A message of the architect's own needs no one, so a request held open that its message wakes goes on
// waiting rather than answering with nothing; the owner's words after it do answer. Fails where the architect's message
// answers a held request, or where the owner's words said after it are not given.
#[tokio::test(start_paused = true)]
async fn a_request_held_open_goes_on_waiting_through_what_the_architect_says_and_is_answered_by_the_owner() {
    let running = running();
    let router = running.router.clone();
    assert_eq!(
        post(&router, "/api/v1/items", &item("Greet the user")).await.0,
        StatusCode::OK
    );
    pass(1000).await;
    let marked = get_json(&router, "/api/v1/attention").await["mark"]
        .as_str()
        .unwrap()
        .to_string();
    let asking = router.clone();
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=600")).await });
    pass(500).await;
    assert_eq!(
        says(&router, 1, "architect", 0, "A question for you.").await.0,
        StatusCode::OK
    );
    pass(500).await;
    assert!(
        !held.is_finished(),
        "the architect's own message answered a held request"
    );
    assert_eq!(says(&router, 1, "owner", 1, "The first one.").await.0, StatusCode::OK);
    pass(100).await;
    assert!(
        held.is_finished(),
        "what the owner said did not answer the held request"
    );
    let answer = held.await.unwrap();
    assert_eq!(
        (talk_lines(&answer).len(), &answer["lines"][0]["messages"]),
        (1, &json!(1)),
        "{answer}"
    );
}

// Reference: the same documented reading of a talk as the store's (a message answers the other's messages numbered up to
// its `after`), taken through `wait`: of what the owner said, only what the architect has not read stands, counted from
// the oldest of it. The owner says one, the architect answers it as having read it and says something of its own, and
// the owner says another without having read that: one message stands, said when the second was, not two since the first.
// Fails where a line counts the answered message or says it stands since the first.
#[tokio::test(start_paused = true)]
async fn the_line_of_a_talk_counts_only_what_the_owner_said_after_the_architect_last_read() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/items", &item("Greet the user")).await.0,
        StatusCode::OK
    );
    pass(1000).await;
    says(router, 1, "owner", 0, "First.").await;
    pass(1000).await;
    says(router, 1, "architect", 1, "Answer to the first.").await;
    pass(1000).await;
    says(router, 1, "owner", 0, "Second, said without reading the answer.").await;
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        talk_lines(&answer),
        [json!({
            "kind": "talk",
            "of": { "work": 1, "item": 1, "title": "Greet the user" },
            "since": START + 3000,
            "messages": 1,
        })],
        "{answer}"
    );
}

// Reference: the talk "needs no work that goes on" (decision an-items-talk-is-the-owners-and-the-architects-alone): an
// item whose work was cancelled still has a talk, it can be said in, and what the owner says there is given by `wait`.
// Fails where a talk of an item whose work has ended is refused or is left out of what is given.
#[tokio::test(start_paused = true)]
async fn the_talk_of_an_item_whose_work_was_cancelled_is_said_in_and_given() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/items", &item("Greet the user")).await.0,
        StatusCode::OK
    );
    pass(1000).await;
    let cancelled = post(router, "/api/v1/works/1/acts", &json!({ "kind": "cancel" })).await;
    assert_eq!(cancelled.0, StatusCode::NO_CONTENT, "{:?}", cancelled.1);
    pass(1000).await;
    assert_eq!(
        get_json(router, "/api/v1/works/1").await["summary"]["now"],
        json!({ "kind": "cancelled" })
    );
    assert_eq!(
        says(router, 1, "owner", 0, "Why was it cancelled?").await,
        (StatusCode::OK, json!({ "n": 1 }))
    );
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(talk_lines(&answer).len(), 1, "{answer}");
    let list = get_json(router, "/api/v1/talks").await;
    assert_eq!(list["talks"][0]["item"], json!(1), "{list}");
}

// Reference: the route's own documented answers (crates/web/src/talks.rs: 404 where there is no such item, 422 where the
// message says it read more than the talk holds, 400 for what cannot be read) and HTTP's meaning of them: a number of an
// item that no store could hold is an item there is none of, not a fault of the engine; a number of messages read that is
// more than the talk holds, however large, is refused as that; one that is not a number of messages is unreadable. Fails
// where one of them is answered with a 500 or kept.
#[tokio::test(start_paused = true)]
async fn numbers_past_what_the_store_holds_are_no_item_and_no_message_read() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/items", &item("Greet the user")).await.0,
        StatusCode::OK
    );
    for huge in [
        "9223372036854775807",
        "9223372036854775808",
        "18446744073709551615",
        "18446744073709551616",
    ] {
        let (status, words) = refused(router, &format!("/api/v1/items/{huge}/talk")).await;
        // A number the engine can write as an item's is written as one; a number past that is no item's number.
        let said = if huge.parse::<u64>().is_ok() {
            format!("There is no item #{huge}.")
        } else {
            format!("No item is numbered {huge}.")
        };
        assert_eq!((status, words.as_str()), (StatusCode::NOT_FOUND, said.as_str()));
        let body = json!({ "from": "owner", "after": 0, "text": "Hello." }).to_string();
        let (status, answer) = post_text(router, &format!("/api/v1/items/{huge}/talk"), &body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{huge}: {answer}");
    }
    for after in ["9223372036854775808", "18446744073709551615"] {
        let body = format!(r#"{{"from":"owner","after":{after},"text":"Hello."}}"#);
        let (status, answer) = post_text(router, "/api/v1/items/1/talk", &body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "after {after}: {answer}");
    }
    for after in ["-1", "1.5", "\"1\"", "null"] {
        let body = format!(r#"{{"from":"owner","after":{after},"text":"Hello."}}"#);
        let (status, answer) = post_text(router, "/api/v1/items/1/talk", &body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "after {after}: {answer}");
    }
    assert_eq!(get_json(router, "/api/v1/items/1/talk").await["messages"], json!([]));
    assert_eq!(get_json(router, "/api/v1/talks").await, json!({ "talks": [] }));
}

// Reference: a text said is a text read back, byte for byte, whatever it holds (JSON's and UTF-8's own meaning): the
// owner writes Chinese, so words of it, marks outside the first plane, a line break of either kind, spaces at either end
// and a character that is nothing at all are kept as said, and read back as said. A text of only the whitespace of that
// language says nothing and is refused. Fails where a text is cut, changed or its edges taken off, or where words made of
// the wide space alone are kept.
#[tokio::test(start_paused = true)]
async fn a_text_is_kept_as_it_was_said_and_one_of_only_spaces_of_any_width_is_refused() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/items", &item("Greet the user")).await.0,
        StatusCode::OK
    );
    let long = "长".repeat(100_000);
    let texts = [
        "  主人问：这件为什么暂停？\r\n第二行 😀\n\n  ",
        "a\u{0}b",
        "\"quoted\" \\ back\tslash <b>not markup</b> {{name}}",
        long.as_str(),
    ];
    for (n, text) in texts.iter().enumerate() {
        assert_eq!(
            says(router, 1, "owner", 0, text).await,
            (StatusCode::OK, json!({ "n": n + 1 })),
            "text {n}"
        );
    }
    let talk = get_json(router, "/api/v1/items/1/talk").await;
    let kept: Vec<&str> = talk["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["text"].as_str().unwrap())
        .collect();
    assert_eq!(kept, texts);
    for blank in ["\u{3000}", " \u{3000}\n\t\u{a0}", "\u{2003}"] {
        let (status, answer) = says(router, 1, "owner", 0, blank).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{blank:?}: {answer}");
    }
    assert_eq!(
        get_json(router, "/api/v1/talks").await["talks"][0]["messages"],
        json!(4)
    );
}

// Reference: the store's numbering (messages of one talk are numbered from one with no number twice and none missing),
// taken through the routes: messages said at once by both sides over the router are each kept and numbered so, and a read
// of the list and of the talk while they are said gives answers. Fails where two requests take one number, one is refused
// as busy, or a read made while they are said fails.
#[tokio::test(start_paused = true)]
async fn messages_said_at_once_through_the_routes_are_each_kept_and_numbered_without_a_repeat() {
    let running = running();
    let router = running.router.clone();
    assert_eq!(
        post(&router, "/api/v1/items", &item("Greet the user")).await.0,
        StatusCode::OK
    );
    let said: Vec<_> = (0..4u64)
        .map(|n| {
            let router = router.clone();
            tokio::spawn(async move {
                let from = if n.is_multiple_of(2) { "owner" } else { "architect" };
                says(&router, 1, from, 0, &format!("message {n}")).await
            })
        })
        .collect();
    let reads = {
        let router = router.clone();
        tokio::spawn(async move {
            for _ in 0..2 {
                get_json(&router, "/api/v1/talks").await;
                get_json(&router, "/api/v1/items/1/talk").await;
            }
        })
    };
    let mut numbers = Vec::new();
    for said in said {
        let (status, body) = said.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
        numbers.push(body["n"].as_u64().unwrap());
    }
    reads.await.unwrap();
    numbers.sort();
    assert_eq!(numbers, (1..=4).collect::<Vec<u64>>());
    let talk = get_json(&router, "/api/v1/items/1/talk").await;
    assert_eq!(talk["messages"].as_array().unwrap().len(), 4);
}

// Reference: the route's documented answers: what a list is asked for that it does not know is a request that cannot be
// read (400), as the others of the interface refuse a parameter they do not have. Fails where an unknown parameter of the
// list is taken and ignored.
#[tokio::test(start_paused = true)]
async fn the_list_of_talks_refuses_a_parameter_it_does_not_have() {
    let running = running();
    let router = &running.router;
    let (status, words) = refused(router, "/api/v1/talks?projekt=trial").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{words}");
}
