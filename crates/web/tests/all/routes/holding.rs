//! `POST /api/v1/items/changes` of holds: an item put on hold stops its work once the round under way ends, and so does
//! every item that only items on hold wait for, each saying so in what it does now; the hold lifted, they run again.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::routes::engine::{item, open};
use crate::routes::{add_item, get_json, pass, post, running};

const CHANGES: &str = "/api/v1/items/changes";

/// What the work does now, as its summary says.
async fn now(router: &axum::Router, work: u64) -> Value {
    get_json(router, &format!("/api/v1/works/{work}")).await["summary"]["now"].clone()
}

// An item put on hold stops the work of the item only it waits for once its round under way ends, the hold being that
// item's by inheritance; the hold lifted, the work runs again. The base is #2, under the root of the project, #1, and the
// part #3, under the base alone. Fails where a hold stops nothing, stops a round under way, or outlives its unhold.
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
    assert_eq!(
        now(router, 3).await,
        json!({ "kind": "onHold", "at": "plan", "ran": true })
    );
    let unhold = json!({ "why": "The design is settled.", "changes": [{ "kind": "unhold", "item": 2 }] });
    assert_eq!(post(router, CHANGES, &unhold).await.0, StatusCode::OK);
    assert_eq!(now(router, 3).await["kind"], "round");
}
