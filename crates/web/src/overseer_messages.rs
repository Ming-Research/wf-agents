//! The messages between the overseer and each project's architect: a request an architect makes of the overseer with
//! the act `tell`, which the batch that asks keeps among them, and the overseer's words to the architect, said as
//! having read the project's messages up to one of them. The overseer is the session outside the engine that does for
//! the projects' architects what they cannot. `wf-agents wait` counts the requests the overseer has not answered
//! ([`crate::attention`]); the commands `wf-agents overseer-messages` and `wf-agents tell` read and say them:
//!
//! - `GET /api/v1/projects/{project}/overseer-messages[?before=N][&count=K]`: a page of the project's messages
//!   ([`OverseerMessagesPage`]): its latest numbered below `before` (the latest where none is given), at most `count`
//!   ([`PAGE`] where none is given, refused past [`MOST`]), with how many there are and up to which the overseer has
//!   read them; 404 where the installation names no such project. The messages grow for as long as the project runs,
//!   so they are read a page at a time and never whole.
//! - `POST /api/v1/projects/{project}/overseer-messages`: the overseer's words to the project's architect, as having
//!   read the project's messages up to one of them ([`NewOverseerWords`]), written to the architect as an entry of what
//!   it is told and kept among the messages in one scope of the store: answered with the number the words took
//!   ([`OverseerWordsAdded`]); 404 where the installation names no such project, and 422 where the words say nothing,
//!   are longer than one `tell` takes, say the overseer read past the latest message, or reach no architect.
//!
//! How they stand and a page of them are worked out of the store's file each time they are asked for
//! ([`store::OverseerMessages`]), through connections of its own, beside the engine's loop, as the talks are read. A
//! request is kept with its batch, and the overseer's words with their entry, through the engine's loop, which tells
//! whoever listens to the engine's changes that the architect's work changed, so the engine's `wait` learns of each
//! from that notice.

use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::middleware::from_fn;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use service::{Actor, Handle, Standing, Swap};
use store::OverseerSide;

use crate::fail;
use crate::interface::refused;

/// How many messages a page holds where none is asked for.
pub const PAGE: u64 = 20;

/// The most messages one page holds, so that no read of them grows with them.
pub const MOST: u64 = 100;

/// A page of a project's messages between the overseer and its architect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverseerMessagesPage {
    pub project: String,
    /// The number of the project's latest message, which is how many there are, the messages being numbered from one
    /// with no gap; none, 0.
    pub latest: u64,
    /// The furthest the overseer had read, by number: the requests up to it are answered; none, 0.
    pub read: u64,
    /// The messages of the page, the latest first.
    pub messages: Vec<OverseerMessage>,
}

/// Which side said a message, as the interface writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Architect,
    Overseer,
}

/// A message between the overseer and a project's architect: its number, when it was said and by which side, who made
/// it (the architect with its work, run and call, or the session that said the overseer's words), of the overseer's
/// words the latest message it had read, the words, and whether it is answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverseerMessage {
    pub n: u64,
    pub at: u64,
    pub side: Side,
    pub by: Actor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
    pub text: String,
    pub answered: bool,
}

/// The overseer's words to a project's architect, as having read the project's messages up to the one numbered
/// `after` (none, 0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewOverseerWords {
    pub after: u64,
    pub text: String,
}

/// The number the overseer's words took among the project's messages, and how many requests of the architect's it had
/// not read when it said them; none where that could not be read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverseerWordsAdded {
    pub n: u64,
    pub unread: Option<u64>,
}

/// The page asked for: the messages numbered below `before`, at most `count` of them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paged {
    pub before: Option<u64>,
    pub count: Option<u64>,
}

/// The overseer's messages of the store's file: one is made for the engine as it runs, and every holder of a clone
/// reads the same.
#[derive(Clone)]
pub struct OverseerMessages {
    /// The store's file for the messages; none where the engine runs with none to keep them in.
    kept: Option<store::OverseerMessages>,
}

impl OverseerMessages {
    /// The messages of the store's file at this path. A file that is not the store's, with the migrations it has done
    /// the program's, is refused.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<OverseerMessages, store::Fault> {
        Ok(OverseerMessages {
            kept: Some(store::OverseerMessages::open(path)?),
        })
    }

    /// Messages with no file to read them from: none stands.
    pub fn none() -> OverseerMessages {
        OverseerMessages { kept: None }
    }

    /// How each project's messages stand now, for the projects that have one, worked out of the file off the loop's
    /// thread; in words, why not where they cannot be read.
    pub async fn standing(&self) -> Result<Vec<store::OverseerStanding>, String> {
        let Some(kept) = self.kept.clone() else {
            return Ok(Vec::new());
        };
        match tokio::task::spawn_blocking(move || kept.standing()).await {
            Ok(read) => read.map_err(|fault| service::store_fault_words(&fault)),
            Err(e) => Err(e.to_string()),
        }
    }

    /// The store's file for the messages, where the engine has one.
    fn file(&self) -> Result<&store::OverseerMessages, String> {
        (self.kept.as_ref()).ok_or_else(|| "the engine keeps no messages of the overseer's".to_string())
    }
}

#[derive(Clone)]
struct Inner {
    handle: Handle,
    messages: OverseerMessages,
    /// The projects, which a request takes as it begins.
    standing: Arc<Swap<Standing>>,
}

/// The routes of the overseer's messages, over the engine's loop, which keeps each, and these messages, which the
/// engine's `wait` reads too; a project is one of those in the cell, which settings put in force while the engine runs
/// replace.
pub fn router(handle: Handle, messages: OverseerMessages, standing: Arc<Swap<Standing>>) -> Router {
    Router::new()
        .route(
            "/api/v1/projects/{project}/overseer-messages",
            get(page).merge(post(say).layer(from_fn(crate::guard::actor))),
        )
        .with_state(Inner {
            handle,
            messages,
            standing,
        })
}

/// The project the path names, where the installation names it.
fn named(inner: &Inner, path: Result<Path<String>, PathRejection>) -> Result<String, Box<Response>> {
    let project = match path {
        Ok(Path(project)) => project,
        Err(rejection) => {
            return Err(Box::new(fail(
                StatusCode::BAD_REQUEST,
                format!("The path cannot be read: {}.", rejection.body_text()),
            )));
        }
    };
    match inner.standing.get().projects.names().contains(&project) {
        true => Ok(project),
        false => Err(Box::new(fail(
            StatusCode::NOT_FOUND,
            format!("The installation names no project {project}."),
        ))),
    }
}

impl Side {
    fn of(side: OverseerSide) -> Side {
        match side {
            OverseerSide::Architect => Side::Architect,
            OverseerSide::Overseer => Side::Overseer,
        }
    }
}

async fn page(
    State(inner): State<Inner>,
    path: Result<Path<String>, PathRejection>,
    asked: Result<Query<Paged>, QueryRejection>,
) -> Response {
    let project = match named(&inner, path) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(rejection) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The request cannot be read: {}.", rejection.body_text()),
            );
        }
    };
    // default: a page with no count asked for holds the page's number of messages.
    let count = asked.count.unwrap_or(PAGE);
    if count > MOST {
        return fail(
            StatusCode::BAD_REQUEST,
            format!("A page of the overseer's messages holds at most {MOST}, and {count} were asked for."),
        );
    }
    // default: a page with nothing to be below is the latest.
    let before = asked.before.unwrap_or(u64::MAX);
    let file = match inner.messages.file() {
        Ok(file) => file.clone(),
        Err(words) => {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("The overseer's messages cannot be shown: {words}."),
            );
        }
    };
    let asked_of = project.clone();
    let read = tokio::task::spawn_blocking(move || file.page(&asked_of, before, count)).await;
    let page = match read {
        Ok(Ok(page)) => page,
        Ok(Err(fault)) => {
            let words = service::store_fault_words(&fault);
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("The overseer's messages cannot be shown: {words}."),
            );
        }
        Err(e) => {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("The overseer's messages cannot be shown: {e}."),
            );
        }
    };
    Json(OverseerMessagesPage {
        project,
        latest: page.count,
        read: page.read,
        messages: (page.messages.into_iter())
            .map(|message| OverseerMessage {
                n: message.n,
                at: message.at.0,
                side: Side::of(message.side),
                by: message.by,
                after: message.after,
                text: message.text,
                answered: message.answered,
            })
            .collect(),
    })
    .into_response()
}

async fn say(
    State(inner): State<Inner>,
    Extension(by): Extension<Actor>,
    path: Result<Path<String>, PathRejection>,
    body: Bytes,
) -> Response {
    let project = match named(&inner, path) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    let new: NewOverseerWords = match serde_json::from_slice(&body) {
        Ok(new) => new,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The words cannot be read: {e}.")),
    };
    if new.text.trim().is_empty() {
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "The words say nothing: nothing was told.".to_string(),
        );
    }
    // An engine with no file to read the messages from takes no words: nothing could read them back.
    if let Err(words) = inner.messages.file() {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The words cannot be kept: {words}."),
        );
    }
    match inner.handle.tell(project.clone(), new.after, new.text, by).await {
        Ok(Some(n)) => {
            // default: the words are kept whether or not the standing can be read; what could not be read is said as
            // none, and never as none unread.
            let unread = inner.messages.standing().await.ok().map(|projects| {
                (projects.into_iter())
                    .find(|standing| standing.project == project)
                    .and_then(|standing| standing.requests)
                    // default: a project with no standing for requests has none unread.
                    .map_or(0, |requests| requests.count)
            });
            Json(OverseerWordsAdded { n, unread }).into_response()
        }
        Ok(None) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The engine took the words and gave them no number among the messages of {project}."),
        ),
        Err(refusal) => refused(&refusal),
    }
}
