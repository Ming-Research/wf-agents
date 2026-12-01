//! The page itself: the files the program carries, served as they are. The program gives them, so that this crate and
//! its tests compile without the page's build; a program that carries none says so wherever the page is asked for.

use axum::Router;
use axum::http::{HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

use crate::fail;

/// The files of a page: the path of each under the page's root, and its bytes.
pub type Files = &'static [(&'static str, &'static [u8])];

/// The routes given, and at every other path the page of these files; where there are none, what is said of a program
/// that carries no page.
pub fn with_page(router: Router, page: Option<Files>) -> Router {
    router.fallback(move |method: Method, uri: Uri| async move {
        match page {
            Some(files) => file_of(files, &method, &uri),
            None => fail(
                StatusCode::NOT_IMPLEMENTED,
                "this wf-agents was built without the owner's page: build it without WF_BUILD_PAGE=none to have it"
                    .to_string(),
            ),
        }
    })
}

/// The page's answer. A path that is no file of the page is a view of the page's own, which `index.html` draws; a
/// missing asset is not.
fn file_of(files: Files, method: &Method, uri: &Uri) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return fail(StatusCode::METHOD_NOT_ALLOWED, "the page is only read".to_string());
    }
    let path = uri.path().trim_start_matches('/');
    let find = |p: &str| files.iter().find(|(name, _)| *name == p).copied();
    let found = match find(path) {
        Some(file) => Some(file),
        None if path.starts_with("assets/") => None,
        None => find("index.html"),
    };
    let Some((name, bytes)) = found else {
        return fail(StatusCode::NOT_FOUND, format!("no such file: {path}"));
    };
    // Assets are named by their content, so they never change; the rest is checked each time.
    let cache = if name.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(content_type(name))),
            (header::CACHE_CONTROL, HeaderValue::from_static(cache)),
        ],
        bytes,
    )
        .into_response()
}

fn content_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
