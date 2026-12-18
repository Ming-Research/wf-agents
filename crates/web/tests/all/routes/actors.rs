//! Who makes a request that changes an item or a work: the page names the owner and the command line a session, in the
//! header `x-wf-actor`. A request that names nobody, or names one that cannot be, is refused with nothing kept; what a
//! person does is kept with who did it, and read back so; a text written says why.

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::routes::engine::add_let_on;
use crate::routes::{get_json, post, post_as, running};

const ACTS: &str = "/api/v1/works/2/acts";
const ENGINE_ACTS: &str = "/api/v1/engine/acts";

/// The steps of a work's page of this kind, in their order.
async fn steps(router: &Router, work: u64, kind: &str) -> Vec<Value> {
    let page = get_json(router, &format!("/api/v1/works/{work}")).await;
    (page["steps"].as_array().unwrap().iter())
        .filter(|step| step["kind"] == kind)
        .cloned()
        .collect()
}

/// Who paused the work, as its summary says.
async fn paused_by(router: &Router, work: u64) -> Value {
    get_json(router, &format!("/api/v1/works/{work}")).await["summary"]["pausedBy"].clone()
}

// Each route that changes an item or a work needs the request to say who makes it: with none, nothing is kept and the
// answer says how to name one. Fails where a request with no name is taken, as the owner's or as no one's.
#[tokio::test(start_paused = true)]
async fn a_request_that_changes_an_item_or_a_work_and_names_nobody_is_refused_with_nothing_kept() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let items = get_json(router, "/api/v1/items").await["items"]
        .as_array()
        .unwrap()
        .len();
    let new_item = json!({
        "title": "Second",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [],
        "why": "A test adds it.",
    });
    let asked = [
        (ACTS, json!({ "kind": "pause" })),
        (ENGINE_ACTS, json!({ "kind": "pause" })),
        ("/api/v1/items", new_item),
        ("/api/v1/items/changes", json!({ "why": "A test.", "changes": [] })),
        (
            "/api/v1/items/2/talk",
            json!({ "to": "architect", "after": 0, "text": "Hello." }),
        ),
    ];
    for (path, body) in asked {
        let (status, answer) = post_as(router, path, &body, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {answer}");
        let words = answer["error"].as_str().unwrap();
        assert!(
            words.contains("names nobody") && words.contains("WF_AGENTS_SESSION"),
            "{path}: {words}"
        );
    }
    assert_eq!(paused_by(router, 2).await, Value::Null);
    assert_eq!(
        get_json(router, "/api/v1/items").await["items"]
            .as_array()
            .unwrap()
            .len(),
        items
    );
    assert_eq!(get_json(router, "/api/v1/items/2/talk").await["messages"], json!([]));
    assert_eq!(get_json(router, "/api/v1/engine").await["pausedTogether"]["byOwner"], 0);
}

// A switch of the engine keeps no one, so a request for it needs no name, while one that names an actor that cannot be
// is refused all the same; Pause all keeps who pressed it and still needs one. Fails where the switch is refused for want
// of a name, where a name that cannot be is taken, or where Pause all is taken with none.
#[tokio::test(start_paused = true)]
async fn a_switch_of_the_engine_needs_no_name_as_it_keeps_no_one_and_pause_all_does() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let off = json!({ "kind": "keepWarm", "on": false });
    assert_eq!(
        post_as(router, ENGINE_ACTS, &off, None).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let (status, _) = post_as(router, ENGINE_ACTS, &off, Some("session:owner")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post_as(router, ENGINE_ACTS, &json!({ "kind": "pause" }), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// A session is named `session:NAME`, and the owner is `owner`: a name the owner's own, the engine's, empty, or with a
// space or a control character, and any other form, is refused, so that a session cannot pass for the owner by a word.
#[tokio::test(start_paused = true)]
async fn a_name_that_cannot_be_a_session_or_the_owner_is_refused() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    for actor in [
        "session:owner",
        "session:Owner",
        "session:engine",
        "session:a b",
        "session:",
        "session:x\ty",
        "Owner",
        "architect",
        "session",
    ] {
        let (status, answer) = post_as(router, ACTS, &json!({ "kind": "pause" }), Some(actor)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{actor:?}: {answer}");
        let words = answer["error"].as_str().unwrap();
        assert!(
            words.starts_with("Who makes this request is not said: "),
            "{actor:?}: {words}"
        );
    }
    assert_eq!(paused_by(router, 2).await, Value::Null);
}

// What a person does to a work is kept with who did it, the owner or the session by its name, and the work's page says
// so; what the page's own add wrote is the owner's. Fails where a session's act reads as the owner's or as no one's.
#[tokio::test(start_paused = true)]
async fn what_a_person_does_to_a_work_is_kept_with_who_did_it() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    assert_eq!(
        post_as(router, ACTS, &json!({ "kind": "pause" }), Some("session:assistant")).await,
        done
    );
    assert_eq!(paused_by(router, 2).await, json!({ "Session": "assistant" }));
    assert_eq!(
        post_as(router, ACTS, &json!({ "kind": "resume" }), Some("session:architect")).await,
        done
    );
    assert_eq!(
        post_as(router, ACTS, &json!({ "kind": "pause" }), Some("owner")).await,
        done
    );
    assert_eq!(paused_by(router, 2).await, json!("Owner"));
    let pauses: Vec<Value> = steps(router, 2, "paused")
        .await
        .iter()
        .map(|step| step["actor"].clone())
        .collect();
    // The add's own pause and the owner's let-on are the page's, the owner's; the others are the sessions'.
    assert_eq!(
        pauses,
        [json!("Owner"), json!({ "Session": "assistant" }), json!("Owner")],
        "{pauses:?}"
    );
    let resumes: Vec<Value> = steps(router, 2, "resumed")
        .await
        .iter()
        .map(|step| step["actor"].clone())
        .collect();
    assert_eq!(
        resumes,
        [json!("Owner"), json!({ "Session": "architect" })],
        "{resumes:?}"
    );
}

// Pause all and Start all pause and let on each work by its own entry, so each is kept with who pressed it.
#[tokio::test(start_paused = true)]
async fn pause_all_and_start_all_are_kept_for_each_work_with_who_pressed_them() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    add_let_on(router, "Second", 4).await;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    assert_eq!(
        post_as(
            router,
            ENGINE_ACTS,
            &json!({ "kind": "pause" }),
            Some("session:assistant")
        )
        .await,
        done
    );
    for work in [2, 4] {
        assert_eq!(
            paused_by(router, work).await,
            json!({ "Session": "assistant" }),
            "W{work}"
        );
    }
    assert_eq!(
        post_as(
            router,
            ENGINE_ACTS,
            &json!({ "kind": "resume" }),
            Some("session:architect")
        )
        .await,
        done
    );
    for work in [2, 4] {
        let resumes = steps(router, work, "resumed").await;
        let last = resumes.last().unwrap_or_else(|| panic!("W{work} was let on"));
        assert_eq!(last["actor"], json!({ "Session": "architect" }), "W{work}");
    }
}

// A text written to an item says why, and the reason is kept with who wrote it; a choice written by its value alone
// needs none.
#[tokio::test(start_paused = true)]
async fn a_text_written_to_an_item_says_why_and_a_value_alone_needs_no_reason() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let opinion = |why: Value| json!({ "kind": "write", "block": "opinions", "content": "Keep it short.", "value": null, "why": why });
    for why in [Value::Null, json!(""), json!("  ")] {
        let (status, answer) = post_as(router, ACTS, &opinion(why.clone()), Some("session:architect")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{why}: {answer}");
        assert!(
            answer["error"].as_str().unwrap().contains("says why it is written"),
            "{answer}"
        );
    }
    assert_eq!(
        steps(router, 2, "wrote").await.len(),
        1,
        "only the add's own write of the request is kept, its write of the dependencies being no step"
    );
    let done = (StatusCode::NO_CONTENT, Value::Null);
    assert_eq!(
        post_as(
            router,
            ACTS,
            &opinion(json!("The writer wants it short.")),
            Some("session:architect")
        )
        .await,
        done
    );
    let wrote = steps(router, 2, "wrote").await;
    let last = wrote.last().unwrap();
    assert_eq!(
        (&last["block"], &last["actor"], &last["why"]),
        (
            &json!("opinions"),
            &json!({ "Session": "architect" }),
            &json!("The writer wants it short.")
        ),
        "{last}"
    );
    // A value written alone is not asked for a reason: what answers is the engine's own refusal, which the trial flow's
    // `verdict`, written by no person, gives, and not the demand for one.
    let verdict = json!({ "kind": "write", "block": "verdict", "content": "", "value": "yes" });
    let (status, answer) = post_as(router, ACTS, &verdict, Some("owner")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    assert_eq!(
        answer["error"],
        json!("People do not write the block `verdict`."),
        "{answer}"
    );
}

// The side of a message in an item's talk follows from who says it: the owner's words are on the owner's side, a
// session's on the architect's.
#[tokio::test(start_paused = true)]
async fn the_side_of_a_message_in_a_talk_follows_from_who_says_it() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let talk = "/api/v1/items/2/talk";
    let said = |to: &str, after: u64, text: &str| json!({ "to": to, "after": after, "text": text });
    assert_eq!(
        post_as(router, talk, &said("architect", 0, "Why is it paused?"), Some("owner")).await,
        (StatusCode::OK, json!({ "n": 1 }))
    );
    assert_eq!(
        post_as(
            router,
            talk,
            &said("owner", 1, "It waits for the review."),
            Some("session:architect")
        )
        .await,
        (StatusCode::OK, json!({ "n": 2 }))
    );
    let sides: Vec<Value> = (get_json(router, talk).await["messages"].as_array().unwrap().iter())
        .map(|message| message["from"].clone())
        .collect();
    assert_eq!(sides, [json!("owner"), json!("architect")]);
}

// A body that still names a side is refused, as the side follows from who says it and a second statement of it could
// disagree. Fails where such a body is taken.
#[tokio::test(start_paused = true)]
async fn a_talk_message_that_names_a_side_is_refused() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let talk = "/api/v1/items/2/talk";
    let (status, _) = post(
        router,
        talk,
        &json!({ "from": "architect", "to": "architect", "after": 0, "text": "A side of my own." }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// The routes of the settings, the accounts and the observations are not about an item or a work: a request to them
// names nobody and is taken as before.
#[tokio::test(start_paused = true)]
async fn a_request_to_the_observations_needs_no_name() {
    let running = running();
    let router = &running.router;
    let observation = json!({
        "text": "A test saw this.",
        "title": null,
        "tags": [],
        "project": "trial",
        "reportedBy": "other",
    });
    let (status, answer) = post_as(router, "/api/v1/observations", &observation, None).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

// The person may name a recipient, never the sender. No part of an invalid send reaches the talk.
#[tokio::test(start_paused = true)]
async fn a_talk_requires_one_available_recipient_other_than_the_sender() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let talk = "/api/v1/items/2/talk";
    for body in [
        json!({"after": 0, "text": "No recipient."}),
        json!({"after": 0, "text": "Blank.", "to": "  "}),
        json!({"after": 0, "text": "Several.", "to": ["architect", "engineer"]}),
        json!({"after": 0, "text": "Myself.", "to": "owner"}),
        json!({"after": 0, "text": "Elsewhere.", "to": "#9/engineer"}),
        json!({"after": 0, "text": "As another.", "to": "architect", "from": "engineer"}),
    ] {
        let (status, answer) = post_as(router, talk, &body, Some("owner")).await;
        assert!(status.is_client_error(), "{body} gave {status} {answer}");
    }
    assert_eq!(get_json(router, talk).await["messages"], json!([]));
    let send = json!({"after": 0, "text": "Check.", "to": "architect"});
    assert_eq!(post_as(router, talk, &send, Some("owner")).await.0, StatusCode::OK);
    let page = get_json(router, talk).await;
    assert_eq!(page["latest"], 1);
    assert_eq!(page["messages"][0]["from"], "owner");
    assert_eq!(page["messages"][0]["to"], "architect");
}

#[tokio::test(start_paused = true)]
async fn an_exchange_release_checks_the_actor_and_the_exact_pending_input() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let act = json!({"kind":"releaseExchange","sender":"architect","recipient":"build","version":41});
    for (actor, why) in [
        (
            "session:architect",
            "Only the owner or overseer can let an exchange continue.",
        ),
        ("owner", "The work is not waiting for this exchange at that message."),
        (
            "session:overseer",
            "The work is not waiting for this exchange at that message.",
        ),
    ] {
        let (status, answer) = post_as(router, ACTS, &act, Some(actor)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{actor}: {answer}");
        assert_eq!(answer["error"], why, "{actor}: {answer}");
    }
    assert!(steps(router, 2, "releaseExchange").await.is_empty());
    assert!(steps(router, 2, "letGo").await.is_empty());
}
