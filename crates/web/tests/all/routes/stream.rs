//! `GET /api/v1/changes`: the stream of changes, as server-sent events.

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use serde_json::json;
use tower::ServiceExt;

use crate::routes::copies::serving_with_handle;
use crate::routes::{add_item, home, next, post, running};

#[tokio::test(start_paused = true)]
async fn the_stream_says_as_it_opens_that_everything_may_have_changed_and_then_each_change() {
    let running = running();
    let router = &running.router;
    let item = |title: &str| {
        json!({
            "title": title,
            "dependsOn": [],
            "project": "trial",
            "flow": "trial",
            "writes": [{ "block": "request", "content": "Please.", "value": null }],
        })
    };
    // The first item is #2, under its home, #1; the second will be #4, under the home added now, #3, so that the stream
    // opened below says nothing of a home being added.
    assert_eq!(add_item(router, &item("First")).await.0, StatusCode::OK);
    let second_home = home(router, "trial").await;

    let request = Request::builder().uri("/api/v1/changes").body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "text/event-stream");
    let mut body = response.into_body();
    // As it opens it says that everything may have changed, the copies of the database too.
    assert_eq!(
        next(&mut body).await,
        "data: {\"works\":[1,2,3],\"items\":true,\"copies\":true,\"accounts\":true,\"observations\":true,\"going\":true}\n\n"
    );

    // A pause of a work added paused is one more pause, and so changes it.
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &json!({ "kind": "pause" }))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        next(&mut body).await,
        "data: {\"works\":[2],\"items\":false,\"copies\":false,\"accounts\":false,\"observations\":false,\"going\":false}\n\n"
    );
    // The item is added under the second home, which then depends on it: the notice names both works.
    let mut second = item("Second");
    second["under"] = json!([second_home]);
    assert_eq!(post(router, "/api/v1/items", &second).await.0, StatusCode::OK);
    assert_eq!(
        next(&mut body).await,
        "data: {\"works\":[3,4],\"items\":true,\"copies\":false,\"accounts\":false,\"observations\":false,\"going\":false}\n\n"
    );
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &json!({ "kind": "resume" }))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        next(&mut body).await,
        "data: {\"works\":[2],\"items\":false,\"copies\":false,\"accounts\":false,\"observations\":false,\"going\":false}\n\n"
    );
    // The plan's round begins when the work is let on, and ends a second and a half later.
    assert_eq!(
        next(&mut body).await,
        "data: {\"works\":[2],\"items\":false,\"copies\":false,\"accounts\":false,\"observations\":false,\"going\":false}\n\n"
    );
}

// A step of keeping the copies ends beside the loop, so it is not the loop that says so: the stream says it with a
// change that holds no work and no item, and the page reads the copies again on it.
#[tokio::test(start_paused = true)]
async fn the_stream_says_that_the_copies_changed_when_a_step_of_keeping_them_ended() {
    let (router, _records, _dir, handle) = serving_with_handle(true, 7);
    let request = Request::builder().uri("/api/v1/changes").body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let mut body = response.into_body();
    assert!(
        next(&mut body).await.contains("\"copies\":true"),
        "everything may have changed"
    );
    handle.copies_changed();
    assert_eq!(
        next(&mut body).await,
        "data: {\"works\":[],\"items\":false,\"copies\":true,\"accounts\":false,\"observations\":false,\"going\":false}\n\n"
    );
}

// An observation is added or changed beside the loop, so it is not the loop that says so: the stream says it with a
// change that holds no work and no item, and the page reads the observations again on it.
#[tokio::test(start_paused = true)]
async fn the_stream_says_that_the_observations_changed_when_one_was_added_or_changed() {
    let (router, _records, _dir, handle) = serving_with_handle(true, 7);
    let request = Request::builder().uri("/api/v1/changes").body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let mut body = response.into_body();
    assert!(
        next(&mut body).await.contains("\"observations\":true"),
        "everything may have changed"
    );
    handle.observations_changed();
    assert_eq!(
        next(&mut body).await,
        "data: {\"works\":[],\"items\":false,\"copies\":false,\"accounts\":false,\"observations\":true,\"going\":false}\n\n"
    );
}
