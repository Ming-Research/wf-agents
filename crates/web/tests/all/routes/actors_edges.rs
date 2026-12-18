//! Edges of who makes a request: a header that is no text, an act the engine refuses, a name of odd characters, a cancel
//! and a reopen by sessions, and Pause all beside a work paused by itself. The reference of each is the contract the
//! guard's own words give (a request that names an actor that cannot be is refused, and a refused act changes nothing),
//! and the HTTP rule that a header value may carry bytes that are no text (RFC 9110, section 5.5).

use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderValue, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use store::{Storage, Store, WorkNumber};
use tower::ServiceExt;
use work::Actor;

use crate::routes::engine::{add_let_on, item};
use crate::routes::{Running, add_item, get_json, home, post, post_as, running, running_on};

const ENGINE_ACTS: &str = "/api/v1/engine/acts";
const CHANGES: &str = "/api/v1/items/changes";

/// The status of a POST of this JSON whose `x-wf-actor` header holds these bytes, which need not be text, and the
/// words of its refusal: none where it was taken.
async fn post_with_actor_bytes(router: &Router, path: &str, body: &Value, actor: &[u8]) -> (StatusCode, String) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        .header(
            "x-wf-actor",
            HeaderValue::from_bytes(actor).expect("the bytes are a header value"),
        )
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let words = if body.is_empty() {
        String::new()
    } else {
        let json: Value = serde_json::from_slice(&body).unwrap();
        json["error"].as_str().unwrap().to_string()
    };
    (status, words)
}

/// The steps of a work's page of this kind, each with its `actor`.
async fn actors_of(router: &Router, work: u64, kind: &str) -> Vec<Value> {
    let page = get_json(router, &format!("/api/v1/works/{work}")).await;
    (page["steps"].as_array().unwrap().iter())
        .filter(|step| step["kind"] == kind)
        .map(|step| step["actor"].clone())
        .collect()
}

async fn paused_by(router: &Router, work: u64) -> Value {
    get_json(router, &format!("/api/v1/works/{work}")).await["summary"]["pausedBy"].clone()
}

/// Who the state of the work names as its pause: the `actor` of its `now`, where the state is paused.
async fn state_pauser(router: &Router, work: u64) -> Value {
    get_json(router, &format!("/api/v1/works/{work}")).await["summary"]["now"]["actor"].clone()
}

/// A running engine over a store at a path of its own, so that a test can read the file again once the acts are done.
fn running_over_a_file() -> (Running, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let store = Store::open(&path).expect("the store opens");
    (running_on(Box::new(store), dir), path)
}

/// Who made each thing a person did to work 2, as the store's file holds it, in the order of the things.
fn kept_makers(path: &Path) -> Vec<Actor> {
    let work = (Store::open(path).expect("the store opens again"))
        .load(WorkNumber(2))
        .expect("the work loads");
    work.acted.values().map(|acted| acted.by.clone()).collect()
}

// A header whose bytes are no text names no actor that can be, so a request that carries one is refused wherever the
// guard is laid: the route of an item or a work, and the engine's switches alike, and the words say the header is not
// text rather than that nobody is named. Fails where the switch takes it, and where it says nobody is named.
#[tokio::test(start_paused = true)]
async fn a_header_that_is_no_text_is_refused_on_the_engines_switches_as_on_every_acting_route() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let no_text: &[u8] = b"session:caf\xe9";
    let asked = [
        ("/api/v1/works/2/acts", json!({ "kind": "pause" }), "a work's act"),
        (
            ENGINE_ACTS,
            json!({ "kind": "keepWarm", "on": false }),
            "a switch of the engine",
        ),
        (ENGINE_ACTS, json!({ "kind": "pause" }), "Pause all"),
    ];
    for (path, body, what) in asked {
        let (status, words) = post_with_actor_bytes(router, path, &body, no_text).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{what}: {words}");
        assert!(
            words.contains("not plain ASCII text") && !words.contains("names nobody"),
            "{what}: {words}"
        );
    }
    assert_eq!(paused_by(router, 2).await, Value::Null);
}

// An act the engine refuses changes nothing, and so not who made the thing it would have changed: a letting on of a
// work going on is refused and adds no step, and the pause before it stays the assistant's.
// Fails where a refused act is kept with its session.
#[tokio::test(start_paused = true)]
async fn an_act_the_engine_refuses_leaves_who_made_the_thing_it_would_have_changed() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let acts = "/api/v1/works/2/acts";
    let done = (StatusCode::NO_CONTENT, Value::Null);
    assert_eq!(
        post_as(router, acts, &json!({ "kind": "pause" }), Some("session:assistant")).await,
        done
    );
    assert_eq!(paused_by(router, 2).await, json!({ "Session": "assistant" }));
    assert_eq!(
        post_as(router, acts, &json!({ "kind": "resume" }), Some("session:architect")).await,
        done
    );
    let (status, _) = post_as(router, acts, &json!({ "kind": "resume" }), Some("session:late")).await;
    assert!(
        status.is_client_error(),
        "a letting on of a work going on is refused: {status}"
    );
    assert_eq!(
        actors_of(router, 2, "resumed").await,
        [json!("Owner"), json!({ "Session": "architect" })]
    );
    assert_eq!(
        actors_of(router, 2, "paused").await.len(),
        2,
        "no pause was added by the refused one"
    );
}

// A session's name is kept as it was given, whatever its characters: quotes, a backslash and brackets in a name, and
// a name that holds a colon, are taken, come back as the same name on the work's page, and are read back from the
// store's file as the same name, the quote not ending the JSON the engine keeps it in. Fails where such a name is
// refused, changed, or kept so that the file cannot give it back.
#[tokio::test(start_paused = true)]
async fn a_session_name_of_odd_characters_is_kept_as_it_was_given() {
    let (running, path) = running_over_a_file();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let name = r#"a"b\c{}[]'%:2"#;
    assert_eq!(
        post_as(
            router,
            "/api/v1/works/2/acts",
            &json!({ "kind": "pause" }),
            Some(&format!("session:{name}"))
        )
        .await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(paused_by(router, 2).await, json!({ "Session": name }));
    assert_eq!(kept_makers(&path).last(), Some(&Actor::Session(name.to_string())));
}

// A cancel and a reopen by sessions are kept with them, each its own, and the pause that comes with the reopen is the
// reopen's maker's. Fails where either is read as the owner's, as no one's, or as the other session's.
#[tokio::test(start_paused = true)]
async fn a_cancel_and_a_reopen_by_sessions_are_kept_with_who_made_each() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    assert_eq!(
        post_as(
            router,
            "/api/v1/works/2/acts",
            &json!({ "kind": "cancel", "why": "Joined into another." }),
            Some("session:architect")
        )
        .await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let reopen = json!({ "why": "Wanted after all.", "changes": [{ "kind": "reopen", "item": 2 }] });
    assert_eq!(
        post_as(router, CHANGES, &reopen, Some("session:assistant")).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    assert_eq!(
        actors_of(router, 2, "cancelled").await,
        [json!({ "Session": "architect" })]
    );
    assert_eq!(
        actors_of(router, 2, "reopened").await,
        [json!({ "Session": "assistant" })]
    );
    assert_eq!(
        actors_of(router, 2, "paused").await.last().cloned(),
        Some(json!({ "Session": "assistant" })),
        "the pause that comes with the reopen"
    );
}

// Pause all pauses the works going on and Start all lets on those it paused: a work its owner paused by itself is
// neither paused again by the batch nor let on by it, and stays the owner's. Fails where the batch takes it, or where it
// puts a session's name on it.
#[tokio::test(start_paused = true)]
async fn a_batch_of_sessions_leaves_a_work_the_owner_paused_by_itself_as_the_owners() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    add_let_on(router, "Second", 4).await;
    assert_eq!(
        post(router, "/api/v1/works/4/acts", &json!({ "kind": "pause" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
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
    assert_eq!(paused_by(router, 2).await, json!({ "Session": "assistant" }));
    assert_eq!(paused_by(router, 4).await, json!("Owner"));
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
    assert_eq!(
        actors_of(router, 2, "resumed").await.last().cloned(),
        Some(json!({ "Session": "architect" }))
    );
    assert_eq!(
        paused_by(router, 4).await,
        json!("Owner"),
        "Start all does not let on a work paused by itself"
    );
    assert_eq!(actors_of(router, 4, "resumed").await, [json!("Owner")]);
}

// The state of a paused work names who paused it as its summary does: a work a session adds paused is paused by that
// session, and one the owner adds paused by the owner, each read from the same record. A round under way has no pause
// in its state, so the works here are added paused and nothing is let on. Fails where the state names no one, or names
// another than the summary.
#[tokio::test(start_paused = true)]
async fn a_paused_work_states_who_paused_it_as_its_summary_does() {
    let running = running();
    let router = &running.router;
    let mut placed = item("First");
    placed["under"] = json!([home(router, "trial").await]);
    assert_eq!(
        post_as(router, "/api/v1/items", &placed, Some("session:assistant"))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(state_pauser(router, 2).await, json!({ "Session": "assistant" }));
    assert_eq!(state_pauser(router, 2).await, paused_by(router, 2).await);
    assert_eq!(add_item(router, &item("Second")).await.0, StatusCode::OK);
    assert_eq!(state_pauser(router, 4).await, json!("Owner"));
    assert_eq!(state_pauser(router, 4).await, paused_by(router, 4).await);
}

// A follow, a word in the item's talk, a mark of the message read, a clear and an unfollow are each kept with the
// session that made them, read back from the store's file: the owner's page made the add and the let-on, and the five
// that follow are the five sessions', in the order they were made. Fails where one of the five keeps no one, keeps the
// owner, or keeps another session.
#[tokio::test(start_paused = true)]
async fn a_follow_a_word_in_the_talk_a_mark_a_clear_and_an_unfollow_are_kept_with_the_session_that_made_each() {
    let (running, path) = running_over_a_file();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(
        page["summary"]["followed"], false,
        "the item is not followed as it is added"
    );
    let acts = "/api/v1/works/2/acts";
    let done = (StatusCode::NO_CONTENT, Value::Null);
    let as_session = |name: &str| Some(format!("session:{name}"));
    assert_eq!(
        post_as(
            router,
            acts,
            &json!({ "kind": "follow", "why": "For the owner." }),
            as_session("s_follow").as_deref()
        )
        .await,
        done
    );
    let (status, answer) = post_as(
        router,
        "/api/v1/items/2/talk",
        &json!({ "to": "owner", "after": 0, "text": "Hello." }),
        as_session("s_talk").as_deref(),
    )
    .await;
    assert!(status.is_success(), "{status}: {answer}");
    let mark = json!({ "kind": "mark", "of": { "kind": "talk", "n": 1 }, "read": true });
    assert_eq!(
        post_as(router, acts, &mark, as_session("s_mark").as_deref()).await,
        done
    );
    let seen = get_json(router, "/api/v1/works/2").await["summary"]["seen"].clone();
    assert_eq!(
        post_as(
            router,
            acts,
            &json!({ "kind": "clear", "upto": seen }),
            as_session("s_clear").as_deref()
        )
        .await,
        done
    );
    assert_eq!(
        post_as(
            router,
            acts,
            &json!({ "kind": "unfollow", "why": "Not for the owner." }),
            as_session("s_unfollow").as_deref()
        )
        .await,
        done
    );
    let sessions: Vec<String> = (kept_makers(&path).into_iter())
        .filter_map(|by| match by {
            Actor::Session(name) => Some(name),
            Actor::Owner | Actor::Architect { .. } | Actor::Line { .. } => None,
        })
        .collect();
    assert_eq!(sessions, ["s_follow", "s_talk", "s_mark", "s_clear", "s_unfollow"]);
}
