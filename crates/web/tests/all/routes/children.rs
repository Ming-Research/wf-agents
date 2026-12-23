//! How many open children an act leaves an item with, as the interface answers it: an add, changes asked together and
//! a cancel each answer, where they left an item past the warning, with what they say of it, and are refused past the
//! most, naming the item and the count; where nothing is past the warning they answer as they always do.

use axum::http::StatusCode;
use serde_json::{Value, json};
use service::Scripted;
use store::Store;

use crate::routes::{add_item, post, running_carried, trial_script};

/// An item of the trial flow, held, depending on these. Added with `add_item` it stands under a home, which has the number
/// before it.
fn item(title: &str, on: Value) -> Value {
    json!({
        "title": title,
        "dependsOn": on,
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    })
}

/// An item of the trial flow, held, added under this item: the item it stands under comes to depend on it, and it has
/// that item for its main dependency, as the first item that depends on it. The page adds it so, as an item that has no
/// home of its own: a project has one root.
fn below(title: &str, under: u64) -> Value {
    let mut below = item(title, json!([]));
    below["under"] = json!([under]);
    below
}

/// Changes asked together, for a reason.
fn changes(changes: Value) -> Value {
    json!({ "why": "The plan moved", "changes": changes })
}

/// What is said of an item left with this many open children, past one.
fn warning(item: u64, children: usize) -> String {
    format!(
        "#{item} has {children} open children now, more than 1 (items.children_warn): group some of them under a \
         deliver item."
    )
}

/// What a refusal says of an item, or of the new one, that would have this many open children, past two.
fn refusal(item: &str, children: usize) -> (StatusCode, Value) {
    let error = format!(
        "{item} would have {children} open children, more than 2 (items.children_max): group some of them under a \
         deliver item first; so nothing was changed."
    );
    (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": error }))
}

#[tokio::test(start_paused = true)]
async fn an_add_a_change_and_a_cancel_answer_with_their_warnings_and_are_refused_past_the_most() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    carriers.children = Some(service::Children { warn: 1, most: 2 });
    let running = running_carried(Box::new(store), dir, carriers);
    let router = &running.router;
    // p, #2 under the root of the project, #1, has a1 under it, its first open child, then a2, its second: warned of.
    assert_eq!(
        add_item(router, &item("p", json!([]))).await,
        (StatusCode::OK, json!({ "item": 2, "work": 2 }))
    );
    assert_eq!(
        post(router, "/api/v1/items", &below("a1", 2)).await,
        (StatusCode::OK, json!({ "item": 3, "work": 3 }))
    );
    assert_eq!(
        post(router, "/api/v1/items", &below("a2", 2)).await,
        (
            StatusCode::OK,
            json!({ "item": 4, "work": 4, "warnings": [warning(2, 2)] })
        )
    );
    // A third would be more than two: refused, and nothing added.
    assert_eq!(post(router, "/api/v1/items", &below("a3", 2)).await, refusal("#2", 3));
    // q, #6 under its home, #5, has b1 under it, its one open child.
    assert_eq!(
        add_item(router, &item("q", json!([]))).await,
        (StatusCode::OK, json!({ "item": 6, "work": 6 }))
    );
    assert_eq!(
        post(router, "/api/v1/items", &below("b1", 6)).await,
        (StatusCode::OK, json!({ "item": 7, "work": 7 }))
    );
    // q comes to depend on a1 and on a2, which stay under p, the main dependency of each, so that q has no child more.
    let depends = |item: u64, on: u64| changes(json!([{ "kind": "dependsOn", "item": item, "on": on }]));
    for on in [3, 4] {
        assert_eq!(
            post(router, "/api/v1/items/changes", &depends(6, on)).await,
            (StatusCode::OK, json!({ "changed": [true] }))
        );
    }
    // Made the main dependency of a1, q has b1 and a1: warned of. Made that of a2 too, it would have three: refused.
    let main = |item: u64, on: u64| changes(json!([{ "kind": "main", "item": item, "on": on }]));
    assert_eq!(
        post(router, "/api/v1/items/changes", &main(6, 3)).await,
        (
            StatusCode::OK,
            json!({ "changed": [true], "warnings": [warning(6, 2), "#3 is now drawn under #6, not under #2."] })
        )
    );
    assert_eq!(
        post(router, "/api/v1/items/changes", &main(6, 4)).await,
        refusal("#6", 3)
    );
    // Cancelled, p would leave a2 to q, its third: refused.
    let cancel = json!({ "kind": "cancel", "why": "Joined into q" });
    assert_eq!(post(router, "/api/v1/works/2/acts", &cancel).await, refusal("#6", 3));
    // With one child fewer, b1 cancelled, q takes a2 as its second, and the cancel answers with the warning.
    let leave = changes(json!([{ "kind": "cancel", "item": 7 }]));
    assert_eq!(
        post(router, "/api/v1/items/changes", &leave).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &cancel).await,
        (
            StatusCode::OK,
            json!({ "warnings": [warning(6, 2), "#4 is now drawn under #6, not under #2."] })
        )
    );
}
