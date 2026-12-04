//! The refusal of what could come from a page of another site, which every request passes through before any route.
//!
//! The engine serves its owner on the loopback address with no sign-in, so a request that reaches it acts as the owner:
//! it can let a work on, write a verdict that merges it, or add items that spend money. A page of any site the owner
//! opens can make the owner's browser send one: a form or a fetch posted to the loopback address is sent, only its
//! answer is kept from the page; and a name of that site resolved to the loopback address once its page has loaded
//! reaches the engine as that site's own. So a request is refused when its Host is not the engine's own address with
//! its port, when it has an Origin that is not the engine's own, when it asks the interface and the browser says
//! another site made it, and when it is a POST that is not JSON: a page of another site cannot send JSON without the
//! browser first asking the engine's leave, which the engine never gives.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;

use crate::fail;

/// The engine's own address on the port it listens on, as a Host and as an Origin, by both of its names.
pub(crate) struct Own {
    hosts: [String; 2],
    origins: [String; 2],
}

impl Own {
    pub(crate) fn at(port: u16) -> Arc<Own> {
        let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
        let origins = hosts.clone().map(|host| format!("http://{host}"));
        Arc::new(Own { hosts, origins })
    }
}

/// Lets through only what the engine's own page, the page's development server and the engine's command line send.
pub(crate) async fn guard(State(own): State<Arc<Own>>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let one_of = |value: Option<&str>, allowed: &[String]| {
        value.is_some_and(|v| allowed.iter().any(|a| a.eq_ignore_ascii_case(v)))
    };
    if !one_of(value(headers, header::HOST), &own.hosts) {
        return fail(
            StatusCode::FORBIDDEN,
            "The Host is not this engine's address.".to_string(),
        );
    }
    if headers.contains_key(header::ORIGIN) && !one_of(value(headers, header::ORIGIN), &own.origins) {
        return fail(
            StatusCode::FORBIDDEN,
            "The request comes from another site.".to_string(),
        );
    }
    // Only the interface: a link on another site may open the page, which does nothing by being read.
    let interface = request.uri().path().starts_with("/api/");
    let made_by = value(headers, "sec-fetch-site");
    if interface && made_by.is_some_and(|site| !matches!(site, "same-origin" | "none")) {
        return fail(
            StatusCode::FORBIDDEN,
            "The request comes from another site.".to_string(),
        );
    }
    // Every POST, even one with no body: a form of another site posts with no leave asked.
    let json = value(headers, header::CONTENT_TYPE)
        .and_then(|kind| kind.split(';').next())
        .is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/json"));
    if request.method() == Method::POST && !json {
        return fail(StatusCode::UNSUPPORTED_MEDIA_TYPE, "A POST carries JSON.".to_string());
    }
    next.run(request).await
}

fn value(headers: &HeaderMap, name: impl header::AsHeaderName) -> Option<&str> {
    // default: a header that is not text is taken as absent, which the Host, Origin and Content-Type checks refuse, and
    // for Sec-Fetch-Site means a caller that is no browser.
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// The header that names who makes a request that changes an item or a work: `owner` for the owner's page, or
/// `session:NAME` for a session, such as the architect's, which gives itself the name.
pub const ACTOR: &str = "x-wf-actor";

/// The words that refuse a request that names nobody, said how to name one.
pub(crate) fn names_nobody() -> String {
    format!(
        "Who makes this request is not said: the request names nobody: it carries no `{ACTOR}` header, which says `owner` \
         or `session:NAME`; the command line takes the name from the environment variable `WF_AGENTS_SESSION`."
    )
}

/// Reads who makes the request from [`ACTOR`] and hands it to the route as an extension; refuses a request that names
/// nobody, or names an actor that cannot be: a thing a person does to an item or a work is kept with who did it, and
/// one that names no one would be kept as the owner's or as no one's.
pub(crate) async fn actor(request: Request, next: Next) -> Response {
    named(request, next, true).await
}

/// As [`actor`], for a route some of whose acts keep no one, such as the engine's switches: a request that names
/// nobody goes on with no actor, and the route refuses it for the acts that keep who made them; one that names an
/// actor that cannot be, or whose header is not plain ASCII text, is refused all the same.
pub(crate) async fn actor_where_asked(request: Request, next: Next) -> Response {
    named(request, next, false).await
}

async fn named(mut request: Request, next: Next, required: bool) -> Response {
    // A header that is there but is not plain ASCII text names an actor that cannot be, so it is told apart from no
    // header at all: where no name is asked for, the second goes on with no actor and the first is refused.
    let named = match request.headers().get(ACTOR).map(|given| given.to_str()) {
        Some(Ok(text)) => work::Actor::named(text.trim()).map(Some),
        Some(Err(_)) => Err(format!(
            "its `{ACTOR}` header is not plain ASCII text; it says `owner` or `session:NAME`, the name in ASCII"
        )),
        None if required => return fail(StatusCode::BAD_REQUEST, names_nobody()),
        None => Ok(None),
    };
    match named {
        Ok(actor) => {
            if let Some(actor) = actor {
                request.extensions_mut().insert(actor);
            }
            next.run(request).await
        }
        Err(why) => fail(
            StatusCode::BAD_REQUEST,
            format!("Who makes this request is not said: {why}."),
        ),
    }
}
