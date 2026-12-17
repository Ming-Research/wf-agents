//! The talk between the owner and the architect in each item, as the commands `wf-agents talks`, `wf-agents talk` and
//! `wf-agents talk-say` ask for it, and as the owner's page will:
//!
//! - `GET /api/v1/talks`: each item the owner follows that has a talk, with its title, project and how its talk
//!   stands, the items whose owner's words the architect has not answered first, the one that waited longest first,
//!   then the others, the newest talk first; with `?project=`, those of that project ([`TalksPage`]). An item that is
//!   not followed is left out of it, though it has a talk.
//! - `GET /api/v1/items/{item}/talk[?before=N][&count=K]`: a page of one item's talk ([`TalkPage`]): its latest
//!   messages numbered below `before` (the latest where none is given), at most `count` of them ([`PAGE`] where none is
//!   given, and refused past [`MOST`]), with how many the talk holds and how far each side's messages are answered; 404
//!   where there is no such item. The talk of a project's root grows for as long as the project runs, so it is read a
//!   page at a time and never whole.
//! - `POST /api/v1/items/{item}/talk`: the owner or the architect says something in the item's talk, as having read it
//!   up to a message ([`NewTalkMessage`]): answers with the message's number ([`TalkAdded`]); 404 where there is no
//!   such item, and 422 where the message says nothing or says it read more than the talk holds.
//!
//! The talk is the owner's and the architect's alone: it is in no cell's input and no run's return, and the agents'
//! queries do not read its table. It needs no work that goes on: an item has a talk whether or not its work runs.
//!
//! A message is said through the engine's loop, as an act on the item's work, and is an entry of that work at a place of
//! its own (crate `work`, module `talk`): the loop keeps it, follows the item where the owner said it, and tells whoever
//! listens to the engine's changes that the work changed, as it tells of every entry. So the page learns of it as it
//! learns of any change of an item, and what is new in the item counts the architect's messages ([`driver::news`]);
//! the engine's `wait` learns of it from the same notice. What stands of each talk is worked out of the store's file
//! each time it is asked for ([`store::Talks`]), through connections of its own, beside the engine's loop, as the
//! observations are read.

use std::collections::BTreeMap;

use axum::Router;
use axum::body::Bytes;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::middleware::from_fn;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use service::{Act, Actor, Handle};
use store::{ItemNumber, TalkListed, TalkStanding, Who};

use crate::fail;
use crate::interface::refused;

/// The talks of the store's file: one is made for the engine as it runs, and every holder of a clone reads the same.
#[derive(Clone)]
pub struct Talks {
    /// The store's file for the talks; none where the engine runs with none to keep them in.
    kept: Option<store::Talks>,
}

impl Talks {
    /// The talks of the store's file at this path. A file that is not the store's, with the migrations it has done the
    /// program's, is refused.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Talks, store::Fault> {
        Ok(Talks {
            kept: Some(store::Talks::open(path)?),
        })
    }

    /// Talks with no file to read them from: none stands, and none can be said.
    pub fn none() -> Talks {
        Talks { kept: None }
    }

    /// How each item's talk stands now, for the items that have one, worked out of the file off the loop's thread; in
    /// words, why not where it cannot be read.
    pub async fn standing(&self) -> Result<Vec<TalkStanding>, String> {
        let Some(kept) = self.kept.clone() else {
            return Ok(Vec::new());
        };
        match tokio::task::spawn_blocking(move || kept.standing()).await {
            Ok(read) => read.map_err(|fault| service::store_fault_words(&fault)),
            Err(e) => Err(e.to_string()),
        }
    }

    /// What each of these messages says, by its item and its number in the item's talk, read off the loop's thread in
    /// one read; a message the talk does not hold is left out. Why not where they cannot be read, the engine keeping no
    /// talks among them, which holds no message: asked of none, it reads none.
    pub async fn messages(&self, asked: Vec<(ItemNumber, u64)>) -> Result<BTreeMap<(ItemNumber, u64), String>, String> {
        if asked.is_empty() {
            return Ok(BTreeMap::new());
        }
        let kept = self.file()?.clone();
        match tokio::task::spawn_blocking(move || kept.messages(&asked)).await {
            Ok(read) => read.map_err(|fault| service::store_fault_words(&fault)),
            Err(e) => Err(e.to_string()),
        }
    }

    /// The talks' file, where the engine has one.
    fn file(&self) -> Result<&store::Talks, String> {
        self.kept
            .as_ref()
            .ok_or_else(|| "the engine keeps no talks".to_string())
    }
}

/// Which side a message belongs to for replies and read marks.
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

    /// The side of the talk a person who says something is on: the owner's own, or, for a session and for the architect
    /// of a project, the architect's.
    fn of_actor(actor: &Actor) -> Side {
        match actor {
            Actor::Owner => Side::Owner,
            Actor::Session(_) | Actor::Architect { .. } => Side::Architect,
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

/// Each item the owner follows that has a talk, in the order the architect reads them: the items whose owner's words are
/// unanswered first, the one that waited longest first, then the others, the newest talk first.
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
    /// The actor who said the last message, where kept.
    pub last_actor: Option<Actor>,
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
            last_actor,
        } = listed;
        TalkRow {
            item: standing.item.0,
            title: title.clone(),
            project: project.clone(),
            messages: standing.messages,
            last: Side::of(standing.last_who),
            last_actor: last_actor.clone(),
            last_at: standing.last_at.0,
            owner: Pending::of(standing.owner),
            architect: Pending::of(standing.architect),
        }
    }
}

/// How many messages of a talk a page holds where none is asked for: four exchanges of the owner's and the architect's.
pub const PAGE: u64 = 8;

/// The most messages of a talk one page holds, so that no read of a talk grows with it.
pub const MOST: u64 = 100;

/// A page of an item's talk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TalkPage {
    pub item: u64,
    pub title: String,
    pub project: Option<String>,
    /// The number of the talk's latest message, which is how many it holds, the messages being numbered from one with
    /// no gap; none, 0.
    pub latest: u64,
    /// How far each side's messages are answered, by number: what a page read earlier is marked by.
    pub answered: Answered,
    /// The messages of the page, in the order they were said.
    pub messages: Vec<TalkMessage>,
}

/// How far each side's messages in a talk are answered: those numbered this or lower, as the other side had read the
/// talk at the furthest; none, 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answered {
    pub owner: u64,
    pub architect: u64,
}

/// The page of a talk asked for: the messages numbered below `before`, at most `count` of them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paged {
    pub before: Option<u64>,
    pub count: Option<u64>,
}

/// A message of a talk, with whether the other side has answered it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TalkMessage {
    pub n: u64,
    pub at: u64,
    pub from: Side,
    pub actor: Option<Actor>,
    /// How far into the talk the one who said it had read: the other's messages up to this number it answers.
    pub after: u64,
    pub text: String,
    pub answered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<TalkQuestion>,
}

/// The question this message asks and the owner's answer to that version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkQuestion {
    #[serde(flatten)]
    pub asked: work::talk::ItemQuestion,
    pub answer: Option<u64>,
}

/// What is said in an item's talk, as having read the talk up to the message of this number (none, 0), and what. By
/// whom is who makes the request: the owner says it on the owner's side, a session on the architect's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewTalkMessage {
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

/// The routes of the talks, over the engine's loop, which keeps each message and says which items are followed, and
/// these talks, which the engine's `wait` reads too.
pub fn router(handle: Handle, talks: Talks) -> Router {
    Router::new()
        .route("/api/v1/talks", get(all))
        .route(
            "/api/v1/items/{item}/talk",
            get(one).merge(post(say).layer(from_fn(crate::guard::actor))),
        )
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
    // The items followed, as their works' records say, read before the talks: an item followed between the two reads is
    // listed at the next.
    let project = asked.project.clone();
    let followed = inner.handle.read(move |driver| {
        (driver.works())
            .filter(|kept| kept.work.records.followed() && (project.is_none() || kept.item.project == project))
            .map(|kept| (kept.head.item, kept.head.number))
            .collect::<BTreeMap<_, _>>()
    });
    let followed = match followed.await {
        Ok(followed) => followed,
        Err(refusal) => return refused(&refusal),
    };
    let listed = on_file(&inner, move |talks| {
        talks
            .file()?
            .listed(&followed)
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
    named.parse::<u64>().map(ItemNumber).map_err(|_| {
        // A number past what is written in a u64 is no item's number, so it is not written as one.
        Box::new(fail(StatusCode::NOT_FOUND, format!("No item is numbered {named}.")))
    })
}

async fn one(
    State(inner): State<Inner>,
    path: Result<Path<String>, PathRejection>,
    asked: Result<Query<Paged>, QueryRejection>,
) -> Response {
    let item = match named(path) {
        Ok(item) => item,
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
            format!("A page of a talk holds at most {MOST} messages, and {count} were asked for."),
        );
    }
    let before = asked.before;
    // The page is read from the store's file alone, the item's work found in the same read, so that it waits for no turn
    // of the engine's loop.
    let page = on_file(&inner, move |talks| {
        talks
            .file()?
            .part(item, before, count)
            .map_err(|fault| service::store_fault_words(&fault))
    })
    .await;
    match page {
        Ok(Some(talk)) => Json(TalkPage {
            item: item.0,
            title: talk.title,
            project: talk.project,
            latest: talk.latest,
            answered: Answered {
                owner: talk.answered.owner,
                architect: talk.answered.architect,
            },
            messages: (talk.messages.into_iter())
                .map(|m| TalkMessage {
                    n: m.n,
                    at: m.at.0,
                    from: Side::of(m.who),
                    actor: m.actor,
                    after: m.after,
                    text: m.text,
                    answered: m.answered,
                    question: m.question.map(|asked| TalkQuestion {
                        asked,
                        answer: m.option,
                    }),
                })
                .collect(),
        })
        .into_response(),
        Ok(None) => fail(StatusCode::NOT_FOUND, format!("There is no item {item}.")),
        Err(words) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The talk of item {item} cannot be shown: {words}."),
        ),
    }
}

async fn say(
    State(inner): State<Inner>,
    Extension(by): Extension<Actor>,
    path: Result<Path<String>, PathRejection>,
    body: Bytes,
) -> Response {
    let item = match named(path) {
        Ok(item) => item,
        Err(response) => return *response,
    };
    let new: NewTalkMessage = match serde_json::from_slice(&body) {
        Ok(new) => new,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The message cannot be read: {e}.")),
    };
    // An engine with no file to read the talks from takes no message: nothing could read it back.
    if let Err(words) = inner.talks.file() {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The message cannot be kept: {words}."),
        );
    }
    // The item's one work, whose entry the message is.
    let work = inner.handle.read(move |driver| {
        (driver.works())
            .find(|kept| kept.head.item == item)
            .map(|kept| kept.head.number)
    });
    let work = match work.await {
        Ok(Some(work)) => work,
        Ok(None) => return fail(StatusCode::NOT_FOUND, format!("There is no item {item}.")),
        Err(refusal) => return refused(&refusal),
    };
    let act = Act::Talk {
        who: Side::of_actor(&by).taken(),
        after: new.after,
        text: new.text,
    };
    match inner.handle.act(work, act, by).await {
        Ok(service::Acted { said: Some(n), .. }) => Json(TalkAdded { n }).into_response(),
        Ok(_) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The engine took the message and gave it no number in the talk of item {item}."),
        ),
        Err(refusal) => refused(&refusal),
    }
}
