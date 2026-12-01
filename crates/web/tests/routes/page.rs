//! The page itself, served from the files the program gives, or refused by a program that gives none.

use axum::Router;
use axum::http::{Method, StatusCode};

use crate::{PAGE, Shared, ask, serve, tiny};

/// The flow's routes, with this page at every other path.
fn serve_with(page: Option<web::page::Files>) -> Router {
    web::page::with_page(serve(&Shared::new(Ok(tiny()))), page)
}

#[tokio::test]
async fn the_root_and_any_other_path_of_the_page_are_its_index() {
    let router = serve_with(Some(PAGE));
    for path in ["/", "/cells/plan"] {
        let (status, content_type, body) = ask(&router, Method::GET, path).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(content_type, "text/html; charset=utf-8", "{path}");
        assert!(String::from_utf8_lossy(&body).contains("<div id=\"root\">"), "{path}");
    }
}

#[tokio::test]
async fn a_file_of_the_page_is_served_as_it_is() {
    let router = serve_with(Some(PAGE));
    let (status, content_type, body) = ask(&router, Method::GET, "/assets/app-1.js").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type, "text/javascript; charset=utf-8");
    assert_eq!(body, b"one");
}

#[tokio::test]
async fn a_missing_asset_a_path_of_the_interface_that_is_none_and_a_write_are_refused() {
    let router = serve_with(Some(PAGE));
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

// A program built without the page says so at every path of the page, the entry page and its assets alike, and never
// answers as if it had one; its interface answers as ever.
#[tokio::test]
async fn a_program_with_no_page_says_so_at_every_path_of_the_page() {
    let router = serve_with(None);
    for path in ["/", "/index.html", "/cells/plan", "/assets/app-1.js"] {
        let (status, content_type, body) = ask(&router, Method::GET, path).await;
        assert_eq!(status, StatusCode::NOT_IMPLEMENTED, "{path}");
        assert_eq!(content_type, "application/json", "{path}");
        assert!(
            String::from_utf8_lossy(&body).contains("built without the owner's page"),
            "{path}"
        );
    }
    let (status, ..) = ask(&router, Method::GET, "/api/v1/flows").await;
    assert_eq!(status, StatusCode::OK);
}
