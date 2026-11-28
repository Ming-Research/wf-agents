//! The talk between the owner and the architect in each item, as the commands `wf-agents talks`, `wf-agents talk` and
//! `wf-agents talk-say` ask for it, and as the owner's page will:
//!
//! - `GET /api/v1/talks`: each item that has a talk, with its title, project and how its talk stands, the items whose
//!   owner's words the architect has not answered first, the one that waited longest first, then the others, the
//!   newest talk first; with `?project=`, those of that project ([`TalksPage`]).
//! - `GET /api/v1/items/{item}/talk`: one item's talk, whole ([`TalkPage`]); 404 where there is no such item.
//! - `POST /api/v1/items/{item}/talk`: the owner or the architect says something in the item's talk, as having read it
//!   up to a message ([`NewTalkMessage`]): answers with the message's number ([`TalkAdded`]); 404 where there is no
//!   such item, and 422 where the message says nothing or says it read more than the talk holds.
//!
//! The talk is the owner's and the architect's alone: it is in no cell's input and no run's return, and the agents'
//! queries do not read its table. It needs no work that goes on: an item has a talk whether or not its work runs.
//!
//! What stands of each talk is kept in memory ([`Talks`]), read from the file once as the engine starts and made anew by
//! each message as it is kept, and nowhere else, so that the engine's `wait` reads it with no read of the file and
//! learns of a message through the notice the same place sends. Messages are kept through connections of their own to
//! the store's file, beside the engine's loop, as the observations are; the time of each is the one the loop's clock
//! gives, since the loop alone reads the clock. No notice of the engine's changes is sent for a message: nothing the
//! page draws from the items changes with it.

use std::sync::{Arc, Mutex, PoisonError, RwLock};

use axum::Router;
use axum::body::Bytes;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::get;
use serde::{Deserialize, Serialize};
use service::Handle;
use store::{ItemNumber, TalkListed, TalkRefusal, TalkStanding, Who};
use tokio::sync::watch;
use work::Time;

use crate::fail;

/// The standing of every item's talk, and the means to tell of a change of it: one is kept for the engine as it runs,
/// and every holder of a clone reads and listens to the same.
#[derive(Clone)]
pub struct Talks {
    shared: Arc<Shared>,
}

struct Shared {
    /// The store's file for the talks; none where the engine runs with none to keep them in.
    kept: Option<store::Talks>,
    /// How each item's talk stands, as it was when the last message was kept.
    standing: RwLock<Vec<TalkStanding>>,
    /// Held while a message is kept and the standing made anew from the file, so that two messages kept at once leave
    /// the standing of the later.
    writing: Mutex<()>,
    /// Counts the messages kept since the engine started; whoever waits for one listens to it.
    told: watch::Sender<u64>,
}

impl Talks {
    /// The talks of the store's file at this path, as they stand now. A file that is not the store's, at its version of
    /// the schema, is refused.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Talks, store::Fault> {
        let kept = store::Talks::open(path)?;
        let standing = kept.standing()?;
        Ok(Talks::made(Some(kept), standing))
    }

    /// Talks with no file to keep them in: none stands, and none can be said.
    pub fn none() -> Talks {
        Talks::made(None, Vec::new())
    }

    fn made(kept: Option<store::Talks>, standing: Vec<TalkStanding>) -> Talks {
        Talks {
            shared: Arc::new(Shared {
                kept,
                standing: RwLock::new(standing),
                writing: Mutex::new(()),
                told: watch::channel(0).0,
            }),
        }
    }

    /// How each item's talk stands, for the items that have one.
    pub fn standing(&self) -> Vec<TalkStanding> {
        (self.shared.standing.read())
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// A receiver that learns of each message kept from now on.
    pub fn listen(&self) -> watch::Receiver<u64> {
        self.shared.told.subscribe()
    }

    /// Keeps a message, makes the standing anew from the file, and tells whoever listens, in this order. A fault is said
    /// in words, and says whether the message was kept.
    fn say(
        &self,
        item: ItemNumber,
        who: Who,
        after: u64,
        text: &str,
        at: Time,
    ) -> Result<Result<u64, TalkRefusal>, String> {
        let Some(kept) = &self.shared.kept else {
            return Err("the engine keeps no talks".to_string());
        };
        let _writing = self.shared.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let said = kept
            .say(item, who, after, text, at)
            .map_err(|fault| service::store_fault_words(&fault))?;
        if said.is_ok() {
            let standing = kept.standing().map_err(|fault| {
                format!(
                    "the message is kept, but the talks cannot be read again: {}",
                    service::store_fault_words(&fault)
                )
            })?;
            *self.shared.standing.write().unwrap_or_else(PoisonError::into_inner) = standing;
            self.shared.told.send_modify(|told| *told += 1);
        }
        Ok(said)
    }

    /// The talks' file, where the engine has one.
    fn file(&self) -> Result<&store::Talks, String> {
        self.shared
            .kept
            .as_ref()
            .ok_or_else(|| "the engine keeps no talks".to_string())
    }
}

/// Who says something in a talk, as the interface writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Owner,
    Architect,
}

impl Side {
    fn of(who: Who) -> Side {
        match who {
            Who::Owner => Side::Owner,
            Who::Architect => Side::Architect,
        }
    }

    fn taken(self) -> Who {
        match self {
            Side::Owner => Who::Owner,
            Side::Architect => Who::Architect,
        }
    }
}

/// What one side said that the other has not answered: how many messages, and when the oldest and the newest were said,
/// in milliseconds since the start of 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub count: u64,
    pub first: u64,
    pub last: u64,
}

impl Pending {
    fn of(unanswered: Option<store::Unanswered>) -> Option<Pending> {
        unanswered.map(|u| Pending {
            count: u.count,
            first: u.first.0,
            last: u.last.0,
        })
    }
}

/// Each item that has a talk, in the order the architect reads them: the items whose owner's words are unanswered
/// first, the one that waited longest first, then the others, the newest talk first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalksPage {
    pub talks: Vec<TalkRow>,
}

/// An item with a talk: its title and project as they stand, how long the talk is, who spoke last and when, and what
/// each side said that the other has not answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TalkRow {
    pub item: u64,
    pub title: String,
    pub project: Option<String>,
    pub messages: u64,
    pub last: Side,
    pub last_at: u64,
    /// What the owner said that the architect has not answered.
    pub owner: Option<Pending>,
    /// What the architect said that the owner has not answered.
    pub architect: Option<Pending>,
}

impl TalkRow {
    fn of(listed: &TalkListed) -> TalkRow {
        let TalkListed {
            standing,
            title,
            project,
        } = listed;
        TalkRow {
            item: standing.item.0,
            title: title.clone(),
            project: project.clone(),
            messages: standing.messages,
            last: Side::of(standing.last_who),
            last_at: standing.last_at.0,
            owner: Pending::of(standing.owner),
            architect: Pending::of(standing.architect),
        }
    }
}

/// An item's talk, whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TalkPage {
    pub item: u64,
    pub title: String,
    pub project: Option<String>,
    /// In the order they were said.
    pub messages: Vec<TalkMessage>,
}

/// A message of a talk, with whether the other side has answered it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TalkMessage {
    pub n: u64,
    pub at: u64,
    pub from: Side,
    /// How far into the talk the one who said it had read: the other's messages up to this number it answers.
    pub after: u64,
    pub text: String,
    pub answered: bool,
}

/// What is said in an item's talk: by whom, as having read the talk up to the message of this number (none, 0), and
/// what.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewTalkMessage {
    pub from: Side,
    pub after: u64,
    pub text: String,
}

/// The number the message was given within its item's talk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkAdded {
    pub n: u64,
}

/// What the list may be asked to leave out.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub project: Option<String>,
}

#[derive(Clone)]
struct Inner {
    handle: Handle,
    talks: Talks,
}

/// The routes of the talks, over the engine's loop, which gives the time, and these talks, which the engine's `wait`
/// reads too.
pub fn router(handle: Handle, talks: Talks) -> Router {
    Router::new()
        .route("/api/v1/talks", get(all))
        .route("/api/v1/items/{item}/talk", get(one).post(say))
        .with_state(Inner { handle, talks })
}

/// What came of work on the store's file off the loop's thread: what it gave, or why it failed, in words.
async fn on_file<T: Send + 'static>(
    inner: &Inner,
    work: impl FnOnce(&Talks) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let talks = inner.talks.clone();
    match tokio::task::spawn_blocking(move || work(&talks)).await {
        Ok(done) => done,
        Err(e) => Err(e.to_string()),
    }
}

/// The order the architect reads the items in: the items whose owner's words are unanswered first, the one that waited
/// longest first, then the others, the newest talk first.
fn in_order(mut rows: Vec<TalkRow>) -> Vec<TalkRow> {
    rows.sort_by_key(|row| match &row.owner {
        Some(owner) => (0u8, owner.first, row.item),
        None => (1u8, u64::MAX - row.last_at, row.item),
    });
    rows
}

async fn all(State(inner): State<Inner>, asked: Result<Query<Listed>, QueryRejection>) -> Response {
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(rejection) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The request cannot be read: {}.", rejection.body_text()),
            );
        }
    };
    let listed = on_file(&inner, |talks| {
        talks
            .file()?
            .listed()
            .map_err(|fault| service::store_fault_words(&fault))
    })
    .await;
    match listed {
        Ok(listed) => {
            let rows: Vec<TalkRow> = (listed.iter())
                .map(TalkRow::of)
                .filter(|row| asked.project.is_none() || row.project == asked.project)
                .collect();
            Json(TalksPage { talks: in_order(rows) }).into_response()
        }
        Err(words) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The talks cannot be shown: {words}."),
        ),
    }
}

/// The item the path names, which is none where the number is past what the store can number; what is no number at
/// all cannot be read.
fn named(path: Result<Path<String>, PathRejection>) -> Result<ItemNumber, Box<Response>> {
    let named = match path {
        Ok(Path(named)) => named,
        Err(rejection) => {
            return Err(Box::new(fail(
                StatusCode::BAD_REQUEST,
                format!("The path cannot be read: {}.", rejection.body_text()),
            )));
        }
    };
    if named.is_empty() || !named.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Box::new(fail(
            StatusCode::BAD_REQUEST,
            format!("The path cannot be read: {named} is no number of an item."),
        )));
    }
    named
        .parse::<u64>()
        .map(ItemNumber)
        .map_err(|_| Box::new(fail(StatusCode::NOT_FOUND, format!("There is no item #{named}."))))
}

async fn one(State(inner): State<Inner>, path: Result<Path<String>, PathRejection>) -> Response {
    let item = match named(path) {
        Ok(item) => item,
        Err(response) => return *response,
    };
    let whole = on_file(&inner, move |talks| {
        talks
            .file()?
            .whole(item)
            .map_err(|fault| service::store_fault_words(&fault))
    })
    .await;
    match whole {
        Ok(Some(talk)) => Json(TalkPage {
            item: item.0,
            title: talk.title,
            project: talk.project,
            messages: (talk.messages.iter())
                .map(|m| TalkMessage {
                    n: m.n,
                    at: m.at.0,
                    from: Side::of(m.who),
                    after: m.after,
                    text: m.text.clone(),
                    answered: m.answered,
                })
                .collect(),
        })
        .into_response(),
        Ok(None) => fail(StatusCode::NOT_FOUND, format!("There is no item #{}.", item.0)),
        Err(words) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The talk of item #{} cannot be shown: {words}.", item.0),
        ),
    }
}

async fn say(State(inner): State<Inner>, path: Result<Path<String>, PathRejection>, body: Bytes) -> Response {
    let item = match named(path) {
        Ok(item) => item,
        Err(response) => return *response,
    };
    let new: NewTalkMessage = match serde_json::from_slice(&body) {
        Ok(new) => new,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The message cannot be read: {e}.")),
    };
    let Ok(now) = inner.handle.now().await else {
        return fail(StatusCode::SERVICE_UNAVAILABLE, "The engine has stopped.".to_string());
    };
    let (who, after, text) = (new.from.taken(), new.after, new.text);
    let said = on_file(&inner, move |talks| talks.say(item, who, after, &text, now)).await;
    match said {
        Ok(Ok(n)) => Json(TalkAdded { n }).into_response(),
        Ok(Err(TalkRefusal::NoSuchItem(_))) => fail(StatusCode::NOT_FOUND, format!("There is no item #{}.", item.0)),
        Ok(Err(TalkRefusal::Blank)) => fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "A message says something: give it words.".to_string(),
        ),
        Ok(Err(TalkRefusal::ReadTooFar { after, latest })) => fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!(
                "The message says it read up to message {after}, and the talk of item #{} holds {latest}.",
                item.0
            ),
        ),
        Err(words) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The message cannot be kept: {words}."),
        ),
    }
}
