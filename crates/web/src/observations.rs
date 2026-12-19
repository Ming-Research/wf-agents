//! The observations of the installation, as the page's Observations view reads them, and what the commands and the
//! owner do with them, as `client/src/observations-api.ts` and the commands `wf-agents observations`,
//! `wf-agents add-observation`, `wf-agents change-observations` and `wf-agents tags` ask for them:
//!
//! - `GET /api/v1/observations`: every observation not deleted, the newest first ([`ObservationsPage`]); with
//!   `handled=` selects handled or open observations and `tags=` selects those carrying any of the comma-separated
//!   tags. The command's `unhandled=true` and `tag=` select open observations and a single tag respectively. Use only
//!   one argument from each pair. `project=` selects the project, `from=` includes that number and lower ones, and
//!   `limit=` gives only the first that many. Only their texts are read. An invalid query is answered with 400.
//! - `POST /api/v1/observations`: an architect adds one ([`NewObservation`]): answers with its number
//!   ([`ObservationAdded`]); 422 where the project it is of or the one that reported it is none the settings name,
//!   where its text has no words, or where its title or a tag is none that may be given.
//! - `POST /api/v1/observations/changes`: changes of observations, made together for one reason
//!   ([`ObservationChanges`]): answers whether each changed its observation ([`ObservationsChanged`]), or, with 422,
//!   every change refused, each named by its place among them, none having been made.
//! - `GET /api/v1/observations/tags`: each tag an observation carries, with how many carry it ([`TagsPage`]).
//!   With `limit=` (1 to 50), gives a page of names in order, after `after=` where supplied.
//!
//! They are read, added to and changed through connections of their own to the store's file, beside the engine's loop;
//! the time of each is the one the loop's clock gives, since the loop alone reads the clock. What is added or changed
//! is told to whoever listens to the stream of changes, so that the page reads again.

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use flow::agents::capital;
use serde::{Deserialize, Serialize};
use service::{Handle, Standing, Swap};
use store::{ItemNumber, ObservationChange, ObservationStatus, Observations, Refusal, Selection, tag_is_bad};

use crate::fail;

#[derive(Clone)]
struct Inner {
    handle: Handle,
    /// The store's file.
    store: Arc<PathBuf>,
    /// The levels and the projects, which a request takes as it begins.
    standing: Arc<Swap<Standing>>,
}

/// The routes of the observations, over the store's file and the engine's loop, which gives the time; the title of an
/// observation is within the words the levels in the cell allow, and the projects are among those in it; the cell is
/// replaced as settings are put in force while the engine runs, and a request takes it as it begins.
pub fn router(handle: Handle, store: PathBuf, standing: Arc<Swap<Standing>>) -> Router {
    Router::new()
        .route("/api/v1/observations", get(all).post(add))
        .route("/api/v1/observations/changes", post(change))
        .route("/api/v1/observations/tags", get(tags))
        .with_state(Inner {
            handle,
            store: Arc::new(store),
            standing,
        })
}

/// The observations asked for, the newest first, with what each step of the asking left out: how many are kept and not
/// deleted, how many match the tags, project and status, how many of those are numbered `from` or lower, and the
/// number of the first that `limit` left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationsPage {
    pub observations: Vec<Observation>,
    pub kept: usize,
    pub matching: usize,
    pub down: usize,
    pub next: Option<u64>,
}

/// Which observations the list gives: all of them where none of this is asked.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    pub unhandled: Option<bool>,
    pub handled: Option<bool>,
    pub tag: Option<String>,
    pub tags: Option<String>,
    pub project: Option<String>,
    pub from: Option<u64>,
    pub limit: Option<usize>,
}

impl Asked {
    fn selection(self) -> Result<Selection, &'static str> {
        if self.handled.is_some() && self.unhandled.is_some() {
            return Err("`handled` and `unhandled` cannot be used together");
        }
        let status = match (self.handled, self.unhandled) {
            (Some(true), _) => ObservationStatus::Handled,
            (Some(false), _) | (None, Some(true)) => ObservationStatus::Open,
            (None, _) => ObservationStatus::Any,
        };
        let tags = match (self.tag, self.tags) {
            (Some(_), Some(_)) => return Err("`tag` and `tags` cannot be used together"),
            (None, Some(names)) => {
                let tags: Vec<_> = names.split(',').map(str::to_string).collect();
                if tags.iter().any(|tag| tag_is_bad(tag)) {
                    return Err("`tags` must be a comma-separated list of tag names");
                }
                tags
            }
            (tag, None) => tag.into_iter().collect(),
        };
        Ok(Selection {
            status,
            tags,
            project: self.project,
            from: self.from,
            limit: self.limit,
            oldest: false,
            after: None,
        })
    }
}

/// An observation: its number, what it says, its title and tags, the projects it is of and was reported by, where a
/// run kept it where one did, the work the engine added it for where it did, when it was kept, the item that took it in
/// and whether it is handled. Each time is in milliseconds since the start of 1970.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    pub number: u64,
    pub text: String,
    /// The latest title it was given or was added with; none while it has none.
    pub title: Option<String>,
    pub tags: Vec<String>,
    /// The project it is of; none for one a run kept for an item kept before items had projects.
    pub project: Option<String>,
    /// The project that reported it; for one a run kept, the project of its work's item.
    pub reported_by: Option<String>,
    /// Where a run kept it; none for one an architect added.
    pub round: Option<Round>,
    /// The work the engine added it for, where the engine added it: of a work that had ended or whose records it could
    /// not read as it started, or that could not take what happened to it, which has no pause to say it. None for one a
    /// run kept or an architect added.
    pub engine_work: Option<u64>,
    /// When it was kept: as its run finished, or as it was added.
    pub kept: u64,
    /// The item that took it in, the latest to have.
    pub taken_in_by: Option<u64>,
    /// Whether an item whose work is not cancelled has taken it in.
    pub handled: bool,
}

/// Where a run kept an observation: the work whose run's return carried it, the work's item with its title as it
/// stands, and the cell, the run and the round whose return carried it, the first round being one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Round {
    pub work: u64,
    pub item: u64,
    pub item_title: String,
    pub cell: String,
    pub run: u64,
    pub round: usize,
}

impl Observation {
    fn of(o: &store::Observation) -> Observation {
        Observation {
            number: o.number,
            text: o.text.clone(),
            title: o.title.clone(),
            tags: o.tags.clone(),
            project: o.project.clone(),
            reported_by: o.reported_by.clone(),
            round: (o.round.as_ref()).map(|r| Round {
                work: r.work.0,
                item: r.item.0,
                item_title: r.item_title.clone(),
                cell: r.cell.clone(),
                run: r.run.0,
                round: r.round,
            }),
            engine_work: o.engine_work.map(|work| work.0),
            kept: o.kept.0,
            taken_in_by: o.taken_in_by.map(|item| item.0),
            handled: o.handled,
        }
    }
}

/// An observation an architect adds: what it says, its title if it has one, its tags, the project it is of and the
/// project that reported it, both among those the settings name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewObservation {
    pub text: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub project: String,
    pub reported_by: String,
}

/// The number of the observation that was added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationAdded {
    pub number: u64,
}

/// Changes of observations asked together, for one reason: made in the order given, each judged against what those
/// before it make, all of them or none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObservationChanges {
    /// Why they are made, in a sentence: kept with each.
    pub why: String,
    pub changes: Vec<ObservationChangeAsked>,
}

/// A change of an observation, as an architect asks for it. Each kind is a struct, as an item's change is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ObservationChangeAsked {
    /// The observation is given this title, in the owner's language.
    Title { observation: u64, title: String },
    /// The observation comes to carry this tag.
    Tag { observation: u64, tag: String },
    /// The observation no longer carries this tag.
    Untag { observation: u64, tag: String },
    /// This item takes the observation in: its work is not cancelled.
    TakenIn { observation: u64, item: u64 },
    /// The observation is deleted: it is listed no more, and its text and why stay in the records.
    Delete { observation: u64 },
}

impl ObservationChangeAsked {
    /// The observation it changes.
    pub fn observation(&self) -> u64 {
        match self {
            ObservationChangeAsked::Title { observation, .. }
            | ObservationChangeAsked::Tag { observation, .. }
            | ObservationChangeAsked::Untag { observation, .. }
            | ObservationChangeAsked::TakenIn { observation, .. }
            | ObservationChangeAsked::Delete { observation } => *observation,
        }
    }

    /// What the store is asked to make of it.
    fn taken(&self) -> ObservationChange {
        match self {
            ObservationChangeAsked::Title { title, .. } => ObservationChange::Titled(title.clone()),
            ObservationChangeAsked::Tag { tag, .. } => ObservationChange::Tagged(tag.clone()),
            ObservationChangeAsked::Untag { tag, .. } => ObservationChange::Untagged(tag.clone()),
            ObservationChangeAsked::TakenIn { item, .. } => ObservationChange::TakenIn(ItemNumber(*item)),
            ObservationChangeAsked::Delete { .. } => ObservationChange::Deleted,
        }
    }
}

/// Whether each change of those asked together changed its observation, in the order asked: it was so already where
/// not, as when the observation had that title already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservationsChanged {
    pub changed: Vec<bool>,
}

/// Each tag an observation not deleted carries, in the order of the names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagsPage {
    pub tags: Vec<TagCount>,
}

/// A tag, how many observations carry it and how many of those are not handled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagCount {
    pub tag: String,
    pub carrying: usize,
    pub unhandled: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TagsAsked {
    limit: Option<usize>,
    after: Option<String>,
}

impl TagsAsked {
    fn checked(self) -> Result<Self, &'static str> {
        if self.limit.is_some_and(|limit| !(1..=50).contains(&limit)) {
            return Err("`limit` must be between 1 and 50");
        }
        if let Some(after) = &self.after {
            if self.limit.is_none() {
                return Err("`after` requires `limit`");
            }
            if tag_is_bad(after) {
                return Err("`after` must be a tag name");
            }
        }
        Ok(self)
    }
}

#[derive(Serialize)]
struct TagNamesPage {
    tags: Vec<TagName>,
    next: Option<String>,
}

#[derive(Serialize)]
struct TagName {
    tag: String,
}

/// What came of work on the store's file off the loop's thread: what it gave, or why it failed, in words.
async fn on_store<T: Send + 'static>(
    inner: &Inner,
    work: impl FnOnce(Observations) -> Result<T, store::Fault> + Send + 'static,
) -> Result<T, String> {
    let store = inner.store.clone();
    let done = tokio::task::spawn_blocking(move || {
        (Observations::open(store.as_path()))
            .and_then(work)
            .map_err(|fault| service::store_fault_words(&fault))
    })
    .await;
    match done {
        Ok(done) => done,
        Err(e) => Err(e.to_string()),
    }
}

async fn all(State(inner): State<Inner>, asked: Result<Query<Asked>, QueryRejection>) -> Response {
    let selection = match asked
        .map_err(|rejection| rejection.body_text())
        .and_then(|Query(asked)| asked.selection().map_err(str::to_owned))
    {
        Ok(selection) => selection,
        Err(why) => {
            return fail(StatusCode::BAD_REQUEST, format!("The request cannot be read: {why}."));
        }
    };
    match on_store(&inner, move |observations| observations.list(&selection)).await {
        Ok(listing) => Json(ObservationsPage {
            observations: listing.shown.iter().map(Observation::of).collect(),
            kept: listing.kept,
            matching: listing.matching,
            down: listing.down,
            next: listing.next,
        })
        .into_response(),
        Err(words) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The observations cannot be shown: {words}."),
        ),
    }
}

async fn tags(State(inner): State<Inner>, asked: Result<Query<TagsAsked>, QueryRejection>) -> Response {
    let TagsAsked { limit, after } = match asked
        .map_err(|rejection| rejection.body_text())
        .and_then(|Query(asked)| asked.checked().map_err(str::to_owned))
    {
        Ok(asked) => asked,
        Err(why) => return fail(StatusCode::BAD_REQUEST, format!("The request cannot be read: {why}.")),
    };
    let page = if let Some(limit) = limit {
        on_store(&inner, move |observations| {
            observations.tag_names(after.as_deref(), limit)
        })
        .await
        .map(|(names, next)| {
            Json(TagNamesPage {
                tags: names.into_iter().map(|tag| TagName { tag }).collect(),
                next,
            })
            .into_response()
        })
    } else {
        on_store(&inner, |observations| observations.tags()).await.map(|tags| {
            Json(TagsPage {
                tags: tags
                    .into_iter()
                    .map(|tag| TagCount {
                        tag: tag.tag,
                        carrying: tag.carrying,
                        unhandled: tag.unhandled,
                    })
                    .collect(),
            })
            .into_response()
        })
    };
    match page {
        Ok(page) => page,
        Err(words) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The tags of the observations cannot be shown: {words}."),
        ),
    }
}

/// Why a change was refused, as a clause.
fn refusal_words(why: &Refusal) -> String {
    match why {
        Refusal::NoSuchObservation => "there is no such observation".to_string(),
        Refusal::Deleted => "it is deleted, and takes no change".to_string(),
        Refusal::NoSuchItem(item) => format!("there is no item {item}"),
        Refusal::ItemCancelled(item) => {
            format!("{item} is cancelled, and an observation it took in would be lost with it")
        }
        Refusal::ItemOfAnotherProject(item) => format!(
            "{item} is of another project than the observation, and only an item of the project an observation is of \
             takes it in"
        ),
        Refusal::BadTag(tag) => format!(
            "{tag:?} is no tag: a tag is a name of 1 to {} characters with no space and no comma",
            store::TAG_CHARS
        ),
        Refusal::BlankTitle => "a title of no words says nothing: give it words".to_string(),
    }
}

/// An observation is added: its text has words, its title is within the words the settings allow, its tags are names
/// a tag may be, and both projects are among the settings'. The time is the loop's.
async fn add(State(inner): State<Inner>, body: Bytes) -> Response {
    let new: NewObservation = match serde_json::from_slice(&body) {
        Ok(new) => new,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The observation cannot be read: {e}.")),
    };
    let refused = |why: String| fail(StatusCode::UNPROCESSABLE_ENTITY, format!("{why}."));
    if new.text.trim().is_empty() {
        return refused("An observation says what was come across, and this one says nothing: give it words".into());
    }
    if let Some(title) = &new.title {
        if title.trim().is_empty() {
            return refused("The observation's title has no words: give it words or none".into());
        }
        if let Err(why) = inner.standing.get().levels.title_fits(title) {
            return refused(format!("The observation's title: {why}"));
        }
    }
    if let Some(tag) = new.tags.iter().find(|tag| tag_is_bad(tag)) {
        return refused(refusal_words(&Refusal::BadTag(tag.clone())));
    }
    let project = match inner.standing.get().projects.of_item(&new.project) {
        Ok(project) => project,
        Err(why) => return refused(format!("The observation's project: {why}")),
    };
    let reported_by = match inner.standing.get().projects.of_item(&new.reported_by) {
        Ok(project) => project,
        Err(why) => return refused(format!("The project that reported the observation: {why}")),
    };
    // default: a stopped engine is answered 503 and not taken as one that did the work.
    let Ok(now) = inner.handle.now().await else {
        return fail(StatusCode::SERVICE_UNAVAILABLE, "The engine has stopped.".to_string());
    };
    let added = store::NewObservation {
        text: new.text,
        title: new.title,
        tags: new.tags,
        project,
        reported_by,
        engine_work: None,
    };
    match on_store(&inner, move |observations| observations.add(&added, now)).await {
        Ok(number) => {
            inner.handle.observations_changed();
            Json(ObservationAdded { number }).into_response()
        }
        Err(words) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The observation cannot be kept: {words}."),
        ),
    }
}

/// Observations are changed, for the one reason given, all of the changes or none. Answers whether each changed its
/// observation, or why they were refused, each change refused named by its place among them.
async fn change(State(inner): State<Inner>, body: Bytes) -> Response {
    let asked: ObservationChanges = match serde_json::from_slice(&body) {
        Ok(asked) => asked,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The changes cannot be read: {e}.")),
    };
    let refused = |why: String| fail(StatusCode::UNPROCESSABLE_ENTITY, why);
    if asked.why.trim().is_empty() {
        return refused(
            "A change says why it is made, and this one says nothing: give a reason in a sentence.".to_string(),
        );
    }
    if asked.changes.is_empty() {
        return refused("No change is asked for.".to_string());
    }
    let mut unfit = Vec::new();
    for (at, change) in asked.changes.iter().enumerate() {
        if let ObservationChangeAsked::Title { title, .. } = change
            && let Err(why) = inner.standing.get().levels.title_fits(title)
        {
            unfit.push(format!("change {}: the observation's title: {why}", at + 1));
        }
    }
    if !unfit.is_empty() {
        return refused(capital(&format!(
            "{}; so none of the changes was made.",
            unfit.join("; ")
        )));
    }
    let changes: Vec<(u64, ObservationChange)> = (asked.changes.iter())
        .map(|change| (change.observation(), change.taken()))
        .collect();
    // default: a stopped engine is answered 503 and not taken as one that did the work.
    let Ok(now) = inner.handle.now().await else {
        return fail(StatusCode::SERVICE_UNAVAILABLE, "The engine has stopped.".to_string());
    };
    let why = asked.why;
    match on_store(&inner, move |observations| observations.change(&why, &changes, now)).await {
        Ok(Ok(changed)) => {
            if changed.contains(&true) {
                inner.handle.observations_changed();
            }
            Json(ObservationsChanged { changed }).into_response()
        }
        Ok(Err(not_made)) => {
            let said: Vec<String> = (not_made.iter())
                .map(|n| format!("change {} (O{}): {}", n.at + 1, n.observation, refusal_words(&n.why)))
                .collect();
            refused(capital(&format!(
                "{}; so none of the changes was made.",
                said.join("; ")
            )))
        }
        Err(words) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The changes cannot be kept: {words}."),
        ),
    }
}
