//! `POST /api/v1/items/changes` of holds: an item put on hold stops its work once the round under way ends, and so does
//! every item of its project that only items on hold wait for, each saying so in what it does now, the hold first and
//! with the item it was put on, before whatever else the work waits for; the hold lifted, they run again.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::routes::engine::{item, open};
use crate::routes::{Running, add_item, get_json, pass, post, running, running_scripted};
use store::Store;

const CHANGES: &str = "/api/v1/items/changes";

/// What the work does now, as its summary says.
async fn now(router: &axum::Router, work: u64) -> Value {
    get_json(router, &format!("/api/v1/works/{work}")).await["summary"]["now"].clone()
}

/// What the work does now, as its summary says, with when its hold was put on taken out of it, which the clock of the
/// test makes; refused where it says a hold with no time.
async fn now_but_when(router: &axum::Router, work: u64) -> Value {
    let mut now = now(router, work).await;
    if let Some(hold) = now.get_mut("hold") {
        assert!(hold["time"].is_u64(), "{now}");
        hold.as_object_mut().unwrap().remove("time");
    }
    now
}

/// The item, as the list of the items gives it.
async fn item_of(router: &axum::Router, number: u64) -> Value {
    let items = get_json(router, "/api/v1/items").await;
    let found = (items["items"].as_array().unwrap().iter()).find(|item| item["number"] == json!(number));
    found.unwrap_or_else(|| panic!("no item {number}: {items}")).clone()
}

// An item put on hold stops the work of the item only it waits for once its round under way ends, the hold being that
// item's by inheritance; the hold lifted, the work runs again. The base is #2, under the root of the project, #1, and the
// part #3, under the base alone. The base's own work, which waits for the part, says its own hold first and the part
// after it; the part's says the base's hold, with nothing else. Fails where a hold stops nothing, stops a round under
// way, outlives its unhold, is said after what else the work waits for or not at all, or names the wrong item.
#[tokio::test(start_paused = true)]
async fn a_hold_stops_the_items_only_its_item_waits_for_until_it_is_lifted() {
    let running = running();
    let router = &running.router;
    assert_eq!(add_item(router, &item("Base")).await.0, StatusCode::OK);
    let mut part = item("Part");
    part["under"] = json!([2]);
    let (status, answer) = post(router, "/api/v1/items", &part).await;
    assert_eq!((status, &answer["item"]), (StatusCode::OK, &json!(3)), "{answer}");
    // Opened, the base reaches the part it depends on, which runs first.
    open(router, Some(2)).await;
    assert_eq!(now(router, 3).await["kind"], "round");
    let hold = json!({
        "why": "The owner looks at the base first.",
        "changes": [{ "kind": "hold", "item": 2, "why": "The design is not settled." }],
    });
    assert_eq!(post(router, CHANGES, &hold).await.0, StatusCode::OK);
    assert_eq!(now(router, 3).await["kind"], "round", "the round under way goes on");
    pass(2000).await;
    let held = json!({ "from": 2, "reason": "The design is not settled.", "by": "Owner" });
    assert_eq!(
        now_but_when(router, 3).await,
        json!({ "kind": "onHold", "at": "plan", "ran": true, "hold": held, "on": [] })
    );
    let base = now_but_when(router, 2).await;
    assert_eq!(base["kind"], "onHold", "{base}");
    assert_eq!(base["hold"], held, "{base}");
    assert_eq!(base["on"], json!([{ "kind": "items", "items": [3] }]), "{base}");
    // The item gives the same hold, who put it on and when as well.
    let part = item_of(router, 3).await;
    assert_eq!(part["hold"]["from"], json!(2), "{part}");
    assert_eq!(part["hold"]["time"], part["work"]["now"]["hold"]["time"], "{part}");
    let unhold = json!({ "why": "The design is settled.", "changes": [{ "kind": "unhold", "item": 2 }] });
    assert_eq!(post(router, CHANGES, &unhold).await.0, StatusCode::OK);
    assert_eq!(now(router, 3).await["kind"], "round");
}

/// A base item, #2, and the part it depends on, #3, run on this script until the part is paused, the base then put on
/// hold.
async fn paused_then_held(script: &str) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let script = service::Script::read(script).unwrap();
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    assert_eq!(add_item(router, &item("Base")).await.0, StatusCode::OK);
    let mut part = item("Part");
    part["under"] = json!([2]);
    let (status, answer) = post(router, "/api/v1/items", &part).await;
    assert_eq!((status, &answer["item"]), (StatusCode::OK, &json!(3)), "{answer}");
    open(router, Some(2)).await;
    pass(20_000).await;
    let hold = json!({
        "why": "The owner looks at the base first.",
        "changes": [{ "kind": "hold", "item": 2, "why": "The design is not settled." }],
    });
    assert_eq!(post(router, CHANGES, &hold).await.0, StatusCode::OK);
    running
}

/// The kind, cell and hold of the paused part, with whether the hold does not keep it.
async fn paused_part(router: &axum::Router) -> (Value, Value, Value, Value) {
    let now = now_but_when(router, 3).await;
    let at = |key: &str| now.get(key).cloned().unwrap_or(Value::Null);
    let held = now["hold"]["from"].clone();
    (at("kind"), at("at"), held, at("goesDespiteHold"))
}

/// Resumes the part's work.
async fn resume_part(router: &axum::Router) {
    let resumed = post(router, "/api/v1/works/3/acts", &json!({ "kind": "resume" })).await;
    assert_eq!(resumed.0, StatusCode::NO_CONTENT, "{}", resumed.1);
}

// A work paused at its merge, its item held by the hold of the item above it, says the hold and that the hold does not
// keep it, as a merge of a work that has begun goes on; resumed, it merges. Fails where the paused work leaves out the
// hold or names another cell, says the hold keeps it, or stays on hold once resumed.
#[tokio::test(start_paused = true)]
async fn a_work_paused_at_its_merge_says_the_hold_above_it_does_not_keep_it() {
    let running = paused_then_held(
        "[[flows.trial.rounds]]\ncell = \"review\"\nhands_in = [{ block = \"verdict\", value = \"yes\" }]\n\n\
         [[flows.trial.rounds]]\ncell = \"merge\"\nfails = \"The merge could not be made.\"\n",
    )
    .await;
    let router = &running.router;
    assert_eq!(
        paused_part(router).await,
        (json!("paused"), json!("merge"), json!(2), json!(true))
    );
    resume_part(router).await;
    let after = now(router, 3).await;
    assert_eq!(
        (&after["kind"], &after["cell"]),
        (&json!("round"), &json!("merge")),
        "{after}"
    );
}

// A work paused before a round of an agent, its item held by the hold of the item above it, says the hold keeps it, and
// resumed it is on hold there. Fails where the hold is left out, said not to keep it, or the work goes on.
#[tokio::test(start_paused = true)]
async fn a_work_paused_before_an_agents_round_says_the_hold_above_it_keeps_it() {
    let running = paused_then_held(
        "[[flows.trial.rounds]]\ncell = \"build\"\nfails = \"The agent's program could not start.\"\n",
    )
    .await;
    let router = &running.router;
    assert_eq!(
        paused_part(router).await,
        (json!("paused"), json!("build"), json!(2), Value::Null)
    );
    resume_part(router).await;
    let held = json!({ "from": 2, "reason": "The design is not settled.", "by": "Owner" });
    assert_eq!(
        now_but_when(router, 3).await,
        json!({ "kind": "onHold", "at": "build", "ran": true, "hold": held, "on": [] })
    );
}
