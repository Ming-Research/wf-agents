//! `GET /api/v1/works/{work}/record`: the record of a work's item read a page at a time, the latest first: its adding,
//! each change made to it and each thing a person did to its work.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::routes::{add_item, get_json, pass, post, refused, running};

const CHANGES: &str = "/api/v1/items/changes";

/// What a page of the record holds, each entry by what names it: the adding, a change by its number, a step by its place.
fn entries(page: &Value) -> Vec<String> {
    let mut held: Vec<String> = page["added"]
        .as_u64()
        .map(|_| "added".to_string())
        .into_iter()
        .collect();
    held.extend((page["changes"].as_array().unwrap().iter()).map(|change| format!("change {}", change["number"])));
    held.extend((page["steps"].as_array().unwrap().iter()).map(|step| format!("step {}", step["at"])));
    held
}

// An item's record is read a page at a time, the latest ten entries first: the item added held, with its request, then
// three changes made together, then nineteen made one at a time. Walked back by the time each page says, the pages give
// every entry once; the page whose oldest entry is one of the three made together holds the other two as well, twelve
// entries, so that no entry falls between two pages; the oldest page holds the adding, the add's pause and its request;
// and the work's page counts the record whole. A page of none or of more than a
// hundred, a query that cannot be read, or a work there is none of, is refused. Fails where a page grows with the
// record, an entry is lost or read twice, or entries made at one time are split between two pages.
#[tokio::test(start_paused = true)]
async fn an_items_record_is_read_a_page_at_a_time_the_latest_first() {
    let running = running();
    let router = &running.router;
    let item = json!({
        "title": "First",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    });
    add_item(router, &item).await;
    pass(1000).await;
    let together = json!({
        "why": "Named and tagged at once",
        "changes": [
            { "kind": "title", "item": 2, "title": "First, named" },
            { "kind": "tag", "item": 2, "tag": "parser" },
            { "kind": "tag", "item": 2, "tag": "page" },
        ],
    });
    assert_eq!(post(router, CHANGES, &together).await.0, StatusCode::OK);
    for n in 1..=19 {
        pass(1000).await;
        let retitled = json!({ "why": "Named again", "changes": [{ "kind": "title", "item": 2, "title": format!("First, {n}") }] });
        assert_eq!(post(router, CHANGES, &retitled).await.0, StatusCode::OK);
    }
    assert_eq!(get_json(router, "/api/v1/works/2").await["record"], json!(25));
    let latest = get_json(router, "/api/v1/works/2/record").await;
    assert_eq!(latest["entries"], json!(25));
    assert_eq!(
        entries(&latest),
        (13..=22).map(|n| format!("change {n}")).collect::<Vec<_>>()
    );
    assert_eq!(latest["earlier"]["entries"], json!(15));
    assert_eq!(latest["first"]["title"], json!("First"));
    let mut read = entries(&latest);
    let mut sizes = vec![read.len()];
    let mut before = latest["earlier"]["before"].as_u64();
    let mut oldest = Value::Null;
    while let Some(time) = before {
        let page = get_json(router, &format!("/api/v1/works/2/record?before={time}")).await;
        let held = entries(&page);
        sizes.push(held.len());
        read.splice(0..0, held);
        before = page["earlier"]["before"].as_u64();
        oldest = page;
    }
    assert_eq!(sizes, [10, 12, 3]);
    assert_eq!(read.len(), 25);
    let mut once = read.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), 25, "{read:?}");
    // The oldest page reaches the adding, with what the add did for the owner: its pause and its request.
    assert!(oldest["added"].is_u64(), "{oldest}");
    assert_eq!(oldest["earlier"], Value::Null);
    let kinds: Vec<&Value> = oldest["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| &step["kind"])
        .collect();
    assert_eq!(kinds, [&json!("paused"), &json!("wrote")]);
    // A page of as many as asked for, up to a hundred.
    let two = get_json(router, "/api/v1/works/2/record?count=2").await;
    assert_eq!(entries(&two), ["change 21", "change 22"]);
    assert_eq!(
        entries(&get_json(router, "/api/v1/works/2/record?count=100").await).len(),
        25
    );
    for (path, status) in [
        ("/api/v1/works/2/record?count=0", StatusCode::BAD_REQUEST),
        ("/api/v1/works/2/record?count=101", StatusCode::BAD_REQUEST),
        ("/api/v1/works/2/record?after=1", StatusCode::BAD_REQUEST),
        ("/api/v1/works/9/record", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(refused(router, path).await.0, status, "{path}");
    }
}
