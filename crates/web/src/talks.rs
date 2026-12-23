//! The talk between participants in each item, as the commands `wf-agents talks`, `wf-agents talk` and
//! `wf-agents talk-say` ask for it, and as the owner's page reads it:
//!
//! - `GET /api/v1/talks`: each item the owner follows that has a talk, with its title, project and how its talk
//!   stands, the items whose owner's words the architect has not answered first, the one that waited longest first,
//!   then the others, the newest talk first; with `?project=`, those of that project ([`TalksPage`]). An item that is
//!   not followed is left out of it, though it has a talk.
//! - `GET /api/v1/items/{item}/conversation` pages all roles and older cell dialogues by work place.
//!   The same read returns each recipient the owner may choose, with why it cannot take a message now where it
//!   cannot, and answer coverage for pages the owner already holds.
//! - `GET /api/v1/items/{item}/talk[?before=N][&count=K]`: a page of one item's talk ([`TalkPage`]): its latest
//!   messages numbered below `before` (the latest where none is given), at most `count` of them ([`PAGE`] where none is
//!   given, and refused past [`MOST`]), with how many the talk holds and how far each side's messages are answered; 404
//!   where there is no such item. The talk of a project's root grows for as long as the project runs, so it is read a
//!   page at a time and never whole.
//! - `POST /api/v1/items/{item}/talk`: the owner or the architect says something in the item's talk, as having read it
//!   up to a message ([`NewTalkMessage`]): answers with the message's number ([`TalkAdded`]); 404 where there is no
//!   such item, and 422 where the message says nothing or says it read more than the talk holds.
//!
//! A request supplies one recipient. The caller determines the sender. The agents' general queries cannot read
//! the table. The owner and architect can still correspond before the work begins and after it ends.
//!
//! A message is said through the engine's loop, as an act on the item's work, and is an entry of that work at a place of
//! its own (crate `work`, module `talk`): the loop keeps it, follows the item where the owner said it, and tells whoever
//! listens to the engine's changes that the work changed, as it tells of every entry. So the page learns of it as it
//! learns of any change of an item, and what is new in the item counts messages to the owner ([`driver::news`]);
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

/// An address in the item, independent of the actor who submitted the request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Owner,
    Architect,
    #[serde(untagged)]
    Line(String),
}

impl Side {
    fn of(who: Who) -> Side {
        match who {
            Who::Owner => Side::Owner,
            Who::Architect => Side::Architect,
            Who::Line(line) => Side::Line(line),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Side::Owner => "owner",
            Side::Architect => "architect",
            Side::Line(line) => line,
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
            last: Side::of(standing.last_who.clone()),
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
    pub to: Side,
    pub actor: Option<Actor>,
    /// How far into the talk the one who said it had read: the other's messages up to this number it answers.
    pub after: u64,
    pub text: String,
    pub answered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<TalkQuestion>,
}

/// The question this message asks, the owner's answer to that version, and why the architect took it back where it
/// did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkQuestion {
    #[serde(flatten)]
    pub asked: work::talk::ItemQuestion,
    pub answer: Option<u64>,
    /// Who chose that option, and why where they said.
    #[serde(default, rename = "answeredBy", skip_serializing_if = "Option::is_none")]
    pub answered_by: Option<work::Actor>,
    #[serde(default, rename = "answeredWhy", skip_serializing_if = "Option::is_none")]
    pub answered_why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<String>,
}

/// What is said in an item's talk, as having read the talk up to the message of this number (none, 0), and what. By
/// whom is who makes the request: the owner says it on the owner's side, a session on the architect's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewTalkMessage {
    pub to: String,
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
        .route("/api/v1/items/{item}/conversation", get(conversation))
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

/// The item window uses work places for its cursor. The numbered talk
/// and older cell dialogues retain their own identities for marking.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Conversation {
    item: u64,
    title: String,
    project: Option<String>,
    latest: u64,
    seen: u64,
    total: u64,
    before: Option<u64>,
    earlier: usize,
    root: bool,
    recipients: Vec<Recipient>,
    answered: Coverage,
    messages: Vec<Entry>,
}

/// A role the owner may write to on the item, in the order the owner's page offers it, and why it cannot take a
/// message now, in words, where it cannot ([`driver::conversation::offered_to_owner`]).
#[derive(Serialize)]
struct Recipient {
    role: Side,
    refused: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Coverage {
    by_role: BTreeMap<String, u64>,
    owner_messages: BTreeMap<String, u64>,
}

#[derive(Serialize)]
struct Entry {
    place: u64,
    at: u64,
    actor: Option<Actor>,
    from: Side,
    to: Side,
    text: String,
    answered: bool,
    #[serde(flatten)]
    source: Identity,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Identity {
    Talk {
        n: u64,
        after: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        question: Option<TalkQuestion>,
    },
    Words {
        words: Earlier,
    },
}

#[derive(Serialize)]
struct Earlier {
    block: String,
    original: String,
    cell: String,
    version: u64,
    carried: Option<(String, u64)>,
}

fn history(
    kept: driver::Kept<'_>,
    words: &driver::news::Words,
    before: Option<u64>,
    count: usize,
) -> Result<Conversation, String> {
    let work = kept.work;
    let entries = driver::conversation::page(kept, words, before.map(decide::Seq), count)?;
    let mut messages = Vec::with_capacity(entries.len());
    let first = entries.first().map(|e| e.at).or(before.map(decide::Seq));
    let earlier =
        words.earlier_messages(first) + work.talked.partition_point_held(|m| first.is_none_or(|end| m.at < end));
    for entry in entries {
        let place = entry.at;
        let (source, covered) = match entry.source {
            driver::conversation::Source::Message { n, after } => (
                Identity::Talk {
                    n,
                    after,
                    question: (work::talk::question(work, n).cloned()).map(|asked| {
                        let answer = work::talk::answer(work, n, asked.version);
                        let acted = answer.and_then(|answer| work.acted_for(answer.at));
                        TalkQuestion {
                            answer: answer.map(|answer| answer.option),
                            answered_by: acted.map(|acted| acted.by.clone()),
                            answered_why: acted.and_then(|acted| acted.why.clone()),
                            withdrawn: work::talk::withdrawn(work, n).map(str::to_owned),
                            asked,
                        }
                    }),
                },
                words
                    .answered_by
                    .get(entry.to.name())
                    .is_some_and(|through| *through >= n),
            ),
            driver::conversation::Source::Words { block, original, cell } => {
                let version = work
                    .records
                    .number(&block, place)
                    .ok_or_else(|| format!("missing {block} at {}", place.0))?;
                (
                    Identity::Words {
                        words: Earlier {
                            block: block.to_string(),
                            original: original.to_string(),
                            cell: cell.to_string(),
                            version,
                            carried: words.carried(place).map(|(queue, at)| (queue.to_string(), at.0)),
                        },
                    },
                    words.answered_words(&block, place),
                )
            }
        };
        messages.push(Entry {
            place: place.0,
            at: work
                .time_of(place)
                .ok_or_else(|| format!("no moment at {}", place.0))?
                .0,
            actor: work.acted_for(place).map(|act| act.by.clone()),
            answered: entry.from == Who::Owner && covered,
            from: Side::of(entry.from),
            to: Side::of(entry.to),
            text: entry.text.to_string(),
            source,
        });
    }
    let latest = work::talk::latest(work);
    Ok(Conversation {
        item: kept.item.number.0,
        title: kept.item.title.clone(),
        project: kept.item.project.clone(),
        latest,
        seen: work.tick().0.saturating_sub(1),
        total: latest + words.earlier_messages(None) as u64,
        before,
        earlier,
        messages,
        root: kept.on.stands_at_root(),
        recipients: driver::conversation::offered_to_owner(kept)
            .into_iter()
            .map(|(role, why)| Recipient {
                role: Side::of(role),
                refused: why.map(|why| driver::no_one_clause(&kept.flow.waits, &why)),
            })
            .collect(),
        answered: Coverage {
            by_role: words.answered_by.clone(),
            owner_messages: words
                .answered_owner_messages
                .iter()
                .map(|(block, at)| (block.to_string(), at.0))
                .collect(),
        },
    })
}

async fn conversation(
    State(inner): State<Inner>,
    path: Result<Path<String>, PathRejection>,
    Query(asked): Query<Paged>,
) -> Response {
    let item = match named(path) {
        Ok(item) => item,
        Err(response) => return *response,
    };
    // default: callers that omit the count receive the same page size as the numbered talk.
    let count = asked.count.unwrap_or(PAGE);
    if count > MOST {
        return fail(
            StatusCode::BAD_REQUEST,
            format!("A page holds at most {MOST} messages."),
        );
    }
    let result = inner
        .handle
        .read(move |driver| {
            let kept = driver.work(driver.work_of_item(item)?)?;
            Some(match driver.words(kept.head.number) {
                Some(words) => history(kept, words, asked.before, count as usize),
                None => Err(format!("the driver holds no words for {item}")),
            })
        })
        .await;
    match result {
        Ok(Some(Ok(page))) => Json(page).into_response(),
        Ok(Some(Err(why))) => fail(StatusCode::INTERNAL_SERVER_ERROR, why),
        Ok(None) => fail(StatusCode::NOT_FOUND, format!("There is no item {item}.")),
        Err(refusal) => refused(&refusal),
    }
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
                    to: Side::of(m.to),
                    actor: m.actor,
                    after: m.after,
                    text: m.text,
                    answered: m.answered,
                    question: m.question.map(|asked| TalkQuestion {
                        asked,
                        answer: m.option,
                        answered_by: m.answered_by,
                        answered_why: m.answered_why,
                        withdrawn: m.withdrawn,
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
    let Some(to) = Who::named(&new.to) else {
        return fail(
            StatusCode::BAD_REQUEST,
            "Choose one recipient for this message.".to_string(),
        );
    };
    let act = Act::Talk {
        to,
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
