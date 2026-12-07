//! The page itself, served from the files the program gives.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use tower::ServiceExt;

use crate::routes::{PAGE, Shared, ask, serve, tiny};

/// The flow's routes, with the page at every other path.
fn served() -> Router {
    web::page::with_page(serve(&Shared::new(Ok(tiny()))), PAGE)
}

#[tokio::test]
async fn the_root_and_any_other_path_of_the_page_are_its_index() {
    let router = served();
    for path in ["/", "/cells/plan"] {
        let (status, content_type, body) = ask(&router, Method::GET, path).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(content_type, "text/html; charset=utf-8", "{path}");
        assert!(String::from_utf8_lossy(&body).contains("<div id=\"root\">"), "{path}");
    }
}

#[tokio::test]
async fn a_missing_asset_a_path_of_the_interface_that_is_none_and_a_write_are_refused() {
    let router = served();
    let (status, ..) = ask(&router, Method::GET, "/assets/none.js").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, content_type, _) = ask(&router, Method::GET, "/api/v1/nothing").await;
    assert_eq!(
        (status, content_type.as_str()),
        (StatusCode::NOT_FOUND, "application/json")
    );
    let (status, ..) = ask(&router, Method::POST, "/").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

/// How the answer to a GET of this path may be kept by the browser: its `Cache-Control`.
async fn kept_as(router: &Router, path: &str) -> String {
    let request = Request::builder().uri(path).body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let cache = response
        .headers()
        .get(header::CACHE_CONTROL)
        .expect("the answer says how it may be kept");
    cache.to_str().unwrap().to_string()
}

// The page's index is checked with the engine each time it is read, and its assets, named by their content, are kept
// for good: so the module the index names changes exactly when the page's code does, and a page left open across an
// install sees another one served (decision a-page-left-open-across-an-install-reloads-itself). Fails where the index
// may be kept unchecked, which would serve an old page after an install, or an asset is checked each time.
#[tokio::test]
async fn the_index_is_checked_each_time_it_is_read_and_the_assets_are_kept_for_good() {
    let router = served();
    for path in ["/", "/cells/plan"] {
        assert_eq!(kept_as(&router, path).await, "no-cache", "{path}");
    }
    assert_eq!(
        kept_as(&router, "/assets/app-1.js").await,
        "public, max-age=31536000, immutable"
    );
}
