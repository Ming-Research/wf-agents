//! `GET /api/v1/engine` and `POST /api/v1/engine/acts`: the engine's slots, the pause of everything, the owner's or
//! the engine's own as it starts with works going on, which holds every work back and is lifted for all at once, and
//! whether the sessions of works that wait are kept warm, which the owner switches; and a work that waits for a slot
//! says so.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::{START, get_json, pass, post, post_text, running, running_scripted, trial_script};

/// An item of the trial flow.
fn item(title: &str) -> Value {
    json!({
        "title": title,
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    })
}

/// Adds an item of the trial flow, its work being the next by number, and has the owner let its work on.
pub(crate) async fn add_let_on(router: &axum::Router, title: &str, work: u64) {
    assert_eq!(post(router, "/api/v1/items", &item(title)).await.0, StatusCode::OK);
    assert_eq!(
        post(
            router,
            &format!("/api/v1/works/{work}/acts"),
            &json!({ "kind": "resume" })
        )
        .await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
}

#[tokio::test(start_paused = true)]
async fn the_engine_says_its_slots_and_whether_everything_is_paused() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/engine").await,
        json!({ "slots": 2, "taken": 0, "paused": null, "keepWarm": true, "stopping": null })
    );
    assert_eq!(post(router, "/api/v1/items", &item("First")).await.0, StatusCode::OK);
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["taken"], 0, "a work added paused takes no slot: {engine}");
    assert_eq!(
        post(router, "/api/v1/works/1/acts", &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["taken"], 1, "a work let on goes on: {engine}");
    assert_eq!(
        get_json(router, "/api/v1/works/1").await["summary"]["now"]["kind"],
        "round"
    );
}

#[tokio::test(start_paused = true)]
async fn the_pause_of_everything_holds_back_a_work_added_and_lifted_lets_it_on() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "pause" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let paused = get_json(router, "/api/v1/engine").await["paused"].clone();
    assert!(paused["since"].as_u64() >= Some(START), "{paused}");
    assert_eq!(paused["by"], "owner");
    add_let_on(router, "First", 1).await;
    assert_eq!(
        get_json(router, "/api/v1/works/1").await["summary"]["now"],
        json!({ "kind": "everything", "at": "plan", "by": "owner", "ran": false })
    );
    // The owner's own pause is the owner's to lift, and no wait of the installation's: it waits on the owner for nothing.
    assert_eq!(get_json(router, "/api/v1/items").await["waits"], json!([]));
    pass(1000).await;
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(get_json(router, "/api/v1/engine").await["paused"], Value::Null);
    assert_eq!(
        get_json(router, "/api/v1/works/1").await["summary"]["now"]["kind"],
        "round"
    );
}

/// The kind of what the item's work does now, as the list of items says it.
async fn now_of(router: &axum::Router, item: u64) -> Value {
    let items = get_json(router, "/api/v1/items").await;
    let found = (items["items"].as_array().unwrap())
        .iter()
        .find(|found| found["number"] == item)
        .unwrap_or_else(|| panic!("the list has no item {item}: {items}"))
        .clone();
    found["work"]["now"]["kind"].clone()
}

// The owner lets a work through the pause of everything by an act on the engine: the work goes on and every other work
// stays held, in the work's own page and in the list of items; the engine lists the work with its item's title; a
// pause set again, or lifted, lists none and holds every work. Refused with words where no pause holds and where there
// is no such work. Fails where the act is not taken, where the list of items keeps saying the work is held, or where
// the pause set again keeps the work let through.
#[tokio::test(start_paused = true)]
async fn a_work_let_through_the_pause_of_everything_goes_on_and_the_engine_lists_it_with_its_title() {
    let running = running();
    let router = &running.router;
    let act = |work: u64| json!({ "kind": "letThrough", "work": work });
    let acts = "/api/v1/engine/acts";
    // Two works, added paused and not let on: no pause of everything holds yet, and none is let through.
    for title in ["First", "Second"] {
        assert_eq!(post(router, "/api/v1/items", &item(title)).await.0, StatusCode::OK);
    }
    let (status, refused) = post(router, acts, &act(1)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        refused["error"].as_str().unwrap().contains("does not hold"),
        "{refused}"
    );
    assert_eq!(
        post(router, acts, &json!({ "kind": "pause" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    for work in [1, 2] {
        assert_eq!(
            post(
                router,
                &format!("/api/v1/works/{work}/acts"),
                &json!({ "kind": "resume" })
            )
            .await,
            (StatusCode::NO_CONTENT, Value::Null)
        );
    }
    assert_eq!(now_of(router, 1).await, "everything");
    assert_eq!(now_of(router, 2).await, "everything");
    assert_eq!(post(router, acts, &act(99)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(post(router, acts, &act(2)).await, (StatusCode::NO_CONTENT, Value::Null));
    let paused = get_json(router, "/api/v1/engine").await["paused"].clone();
    assert_eq!(paused["by"], "owner");
    assert_eq!(
        paused["letThrough"],
        json!([{ "work": 2, "title": "Second" }]),
        "{paused}"
    );
    assert_eq!(now_of(router, 2).await, "round");
    assert_eq!(now_of(router, 1).await, "everything");
    assert_eq!(
        get_json(router, "/api/v1/works/1").await["summary"]["now"]["kind"],
        "everything"
    );
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"]["kind"],
        "round"
    );
    // Pressed again, the pause holds every work and lists none.
    assert_eq!(
        post(router, acts, &json!({ "kind": "pause" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(
        get_json(router, "/api/v1/engine").await["paused"]["letThrough"],
        json!([])
    );
    assert_eq!(post(router, acts, &act(2)).await, (StatusCode::NO_CONTENT, Value::Null));
    assert_eq!(
        post(router, acts, &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(get_json(router, "/api/v1/engine").await["paused"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn a_work_that_waits_for_a_slot_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let store = store::Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    script.slots = Some(1);
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    add_let_on(router, "First", 1).await;
    add_let_on(router, "Second", 2).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"],
        json!({ "kind": "waits", "at": "plan", "on": [{ "kind": "slot" }] })
    );
}

/// Switches whether the sessions of works that wait are kept warm, and gives what the engine says of it after.
async fn switch(router: &axum::Router, on: bool) -> Value {
    let act = json!({ "kind": "keepWarm", "on": on });
    assert_eq!(
        post(router, "/api/v1/engine/acts", &act).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    get_json(router, "/api/v1/engine").await["keepWarm"].clone()
}

#[tokio::test(start_paused = true)]
async fn the_sessions_of_works_that_wait_are_kept_warm_until_the_owner_switches_it_off() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/engine").await["keepWarm"],
        json!(true),
        "kept warm until the owner switches it off"
    );
    assert_eq!(switch(router, false).await, json!(false));
    // Switched as it stands, it stands; switched on again, the engine keeps them warm again.
    assert_eq!(switch(router, false).await, json!(false));
    assert_eq!(switch(router, true).await, json!(true));
}

#[tokio::test(start_paused = true)]
async fn an_act_on_the_engine_that_cannot_be_read_is_refused() {
    let running = running();
    let (status, json) = post_text(&running.router, "/api/v1/engine/acts", r#"{ "kind": "stop" }"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        json["error"].as_str().unwrap().starts_with("The act cannot be read: "),
        "{json}"
    );
}

#[tokio::test(start_paused = true)]
async fn started_on_a_work_going_on_the_engine_says_it_holds_everything_until_the_owner_lifts_it() {
    // A store with a work let on, its round under way when the engine before stopped.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    {
        let flow = flow::compile(
            &flow::read(&crate::trial_dir().join("flow")).unwrap(),
            &crate::trial_has(&flow::Source::default()),
        )
        .unwrap();
        let store = store::Store::open(&path).unwrap();
        let (mut driver, _) =
            driver::Driver::open(Box::new(store), vec![flow], 2, None, None, work::Time(START)).unwrap();
        let new = driver::NewItem {
            title: "First".to_string(),
            level: "2".to_string(),
            project: "trial".to_string(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
            flow: "trial".to_string(),
            writes: vec![driver::FirstWrite {
                block: decide::BlockId("request".to_string()),
                content: "Please.".to_string(),
                value: None,
            }],
            why: None,
            waits_for: Vec::new(),
            follow: false,
        };
        let (_, work, _, _) = driver.add(work::Time(START), new).unwrap();
        driver
            .happened(work::Time(START), work, engine::Event::Resumed)
            .unwrap();
    }
    let running = crate::running_on(Box::new(store::Store::open(&path).unwrap()), dir);
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/engine").await["paused"],
        json!({ "since": START, "by": "engine", "letThrough": [] })
    );
    let attention = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        attention["lines"][0],
        json!({ "kind": "everything", "since": START, "by": "engine" }),
        "{attention}"
    );
    // The round handed out again ends, sent back, and the next is held.
    pass(2000).await;
    // Held by the pause of everything alone, the work says so in what it does now and waits on the owner for nothing:
    // the pause is one thing, counted and lifted where it is set and not work by work.
    let work = &get_json(router, "/api/v1/items").await["items"][0]["work"];
    assert_eq!(
        work["now"],
        json!({ "kind": "everything", "at": "plan", "by": "engine", "ran": true }),
        "{work}"
    );
    // What the pause holds back is the round the engine sent back, which the cell says as one to be given again.
    assert_eq!(work["cells"][0]["state"], "failed", "{work}");
    assert_eq!(work["waits"], json!([]), "{work}");
    // The installation waits for the owner for it, once however many works it holds, and says so beside the works' own
    // waits, since when, and what ends it.
    let items = get_json(router, "/api/v1/items").await;
    let installation = items["waits"].as_array().unwrap();
    assert_eq!(installation.len(), 1, "{items}");
    assert_eq!(installation[0]["key"], "everything", "{items}");
    assert_eq!(installation[0]["since"], json!(START), "{items}");
    assert_eq!(installation[0]["ends"], json!({ "kind": "resume" }), "{items}");
    assert!(
        installation[0]["why"].as_str().is_some_and(|why| !why.is_empty()),
        "{items}"
    );
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(get_json(router, "/api/v1/engine").await["paused"], Value::Null);
    // Lifted, nothing of it is left to wait for.
    assert_eq!(get_json(router, "/api/v1/items").await["waits"], json!([]));
}
