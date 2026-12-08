//! `GET /api/v1/works/{work}/did`: what a work did, a page at a time.

use axum::http::StatusCode;
use serde_json::json;

use crate::routes::{add_item, get_json, pass, refused, running};

// A work that has done nothing yet gives a page of no run, none new and none before it; a page holds from one run to a
// hundred, is asked for before a place or since one and not both, and takes no other key; there is no page of a work
// that is not there. Fails where a bound is not held, or where a page of nothing is not said as one.
#[tokio::test(start_paused = true)]
async fn a_page_of_what_a_work_did_is_bounded_and_says_a_work_that_did_nothing_so() {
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
    let page = get_json(router, "/api/v1/works/2/did").await;
    assert_eq!(page, json!({ "blocks": [], "fresh": 0, "read": null, "earlier": 0 }));
    for (path, status) in [
        ("/api/v1/works/2/did?count=0", StatusCode::BAD_REQUEST),
        ("/api/v1/works/2/did?count=101", StatusCode::BAD_REQUEST),
        ("/api/v1/works/2/did?before=10&since=5", StatusCode::BAD_REQUEST),
        ("/api/v1/works/2/did?after=1", StatusCode::BAD_REQUEST),
        ("/api/v1/works/9/did", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(refused(router, path).await.0, status, "{path}");
    }
}
