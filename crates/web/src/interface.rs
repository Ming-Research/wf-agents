//! The routes of the items and the works, as `client/src/works-api.ts` reads them, and the reads of the plan that
//! whoever plans the work makes with the commands (module `plan`). Each read and each act goes to the engine's loop
//! through its [`Handle`], which takes them in order with everything else that happens; what a round was told and
//! returned, and what git says a work changed, are read off the loop, from their carriers.
//!
//! A refusal answers with a status of 4xx and [`Refusal`]: 404 for a work, version, round or halt there is none of,
//! 400 for what cannot be read, and 422 for what the engine refused. A work that cannot be shown, which the engine never
//! makes, and what was kept of a round that cannot be read answer 500, and an engine that stopped 503, each saying why.

use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::rejection::{ExtensionRejection, PathRejection, QueryRejection};
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::from_fn;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use decide::RunId;
use driver::Failed;
use serde::{Deserialize, Serialize};
use service::{Actor, Handle, Levels, Mark, Projects, Standing, Swap};
use store::WorkNumber;
use tokio::sync::broadcast::error::RecvError;

use crate::attention::{Times, Wanted};
use crate::did::{Asked, DidPart};
use crate::items_cache::{Failure, ItemsCache};
use crate::overseer_messages::OverseerMessages;
use crate::plan::{Graph, HITS, Hits, Layer, PlanChanges, PlanMark, Tags, Way};
use crate::pulls::Pulls;
use crate::record::RecordPart;
use crate::talks::Talks;
use crate::usage::UsagePage;
use crate::works::{
    Act, Added, Broken, Changed, ChangesPage, Cut, DiffPage, DoingPage, Done, Engine, EngineAct, ForkAsked,
    ForkLaterPage, ForkPage, ForkPreviewPage, HaltPage, ItemChanges, ItemsChanged, LayerOrdered, NewItem, Opened,
    PreviewAsked, ProjectsPage, Refusal, RoundPage, RunPage, Said, StepsPart, SystemPage, ToldPage, VERSIONS,
    VersionPage, VersionsPart, Warned, WorkPage, fork_later_mark, warnings,
};

/// The routes of the items and the works, over the engine's loop; an item is added at one of these levels, to one of
/// these projects, and a work's rounds run at them; `wf-agents wait` goes by these times.
pub fn router(
    handle: Handle,
    levels: Levels,
    projects: Projects,
    times: Times,
    read: (Talks, OverseerMessages),
) -> Router {
    router_live(handle, Standing::cell(levels, projects, times), read, None)
}

/// [`router`], over the levels, the projects and the times in a cell that settings put in force while the engine runs
/// replace: a request takes them as it begins. `wf-agents wait` tells of the copies the cell `copies` gives, none
/// where the engine keeps none.
pub fn router_live(
    handle: Handle,
    standing: Arc<Swap<Standing>>,
    read: (Talks, OverseerMessages),
    copies: Option<Arc<Swap<crate::Copies>>>,
) -> Router {
    let levels = standing.clone();
    let cache = Arc::new(ItemsCache::live(handle.clone(), move || levels.get().levels.clone()));
    router_over_live(cache, handle, standing, read, copies)
}

/// [`router`], reading the items through this cache, which the caller keeps to see what it has worked out.
pub fn router_over(
    cache: Arc<ItemsCache>,
    handle: Handle,
    levels: Levels,
    projects: Projects,
    times: Times,
    read: (Talks, OverseerMessages),
) -> Router {
    router_over_live(cache, handle, Standing::cell(levels, projects, times), read, None)
}

/// [`router_over`], over the cell [`router_live`] says.
pub fn router_over_live(
    cache: Arc<ItemsCache>,
    handle: Handle,
    standing: Arc<Swap<Standing>>,
    (talks, overseer): (Talks, OverseerMessages),
    copies: Option<Arc<Swap<crate::Copies>>>,
) -> Router {
    let named = {
        let standing = standing.clone();
        move || {
            let page = ProjectsPage::of(&standing.get().projects);
            async move { Json(page) }
        }
    };
    let (to_add, to_show, to_change) = (standing.clone(), standing.clone(), standing.clone());
    let items = {
        let cache = cache.clone();
        move |query: Query<ItemsQuery>| items(cache.clone(), query)
    };
    let pulls = {
        let (cache, standing) = (cache.clone(), standing.clone());
        move |handle: State<Handle>, query: Result<Query<Pulled>, QueryRejection>| {
            pulls(handle, cache.clone(), standing.get().projects.clone(), query)
        }
    };
    let overseer_messages = crate::overseer_messages::router(handle.clone(), overseer.clone(), standing.clone());
    let attention = {
        let (cache, talks, standing) = (cache.clone(), talks.clone(), standing.clone());
        move |handle: State<Handle>, asked: Result<Query<Wanted>, QueryRejection>| {
            let read = (talks.clone(), overseer.clone());
            crate::attention::attention(handle, cache.clone(), standing.get().times, read, copies.clone(), asked)
        }
    };
    let reserved = {
        let cache = cache.clone();
        move |handle: State<Handle>, asked| crate::reserved::reserved(handle, cache.clone(), asked)
    };
    let did = {
        let talks = talks.clone();
        move |handle: State<Handle>,
              path: Result<Path<u64>, PathRejection>,
              asked: Result<Query<DidAsked>, QueryRejection>| { did(handle, talks.clone(), path, asked) }
    };
    let talking = crate::talks::router(handle.clone(), talks);
    let work = move |handle: State<Handle>, path: Result<Path<u64>, PathRejection>| {
        work(handle, cache.clone(), to_show.get().levels.clone(), path)
    };
    let add = move |handle: State<Handle>, by: Extension<Actor>, body: Bytes| {
        let now = to_add.get();
        add(handle, by, now.levels.clone(), now.projects.clone(), body)
    };
    let change = move |handle: State<Handle>, by: Extension<Actor>, body: Bytes| {
        change(handle, by, to_change.get().levels.clone(), body)
    };
    let parts = std::sync::Arc::new(std::sync::Mutex::new(crate::system::Parts::default()));
    // What works spent is read from the same parts the system view keeps, so a tab that reads both brings them up once.
    let spent_from = parts.clone();
    let usage_from = parts.clone();
    let windows_from = parts.clone();
    let usage_of_span =
        move |handle: State<Handle>, asked: Result<Query<crate::system::usage::UsageAsked>, QueryRejection>| {
            crate::system::usage::usage(handle, usage_from.clone(), asked)
        };
    let windows = move |handle: State<Handle>,
                        asked: Result<Query<crate::system::usage::WindowsAsked>, QueryRejection>| {
        crate::system::usage::windows_route(handle, windows_from.clone(), asked)
    };
    let chart_parts = parts.clone();
    let charts = move |handle: State<Handle>,
                       query: Result<Query<crate::system::charts::Window>, QueryRejection>,
                       samples: Result<Extension<store::Samples>, ExtensionRejection>| {
        crate::system::charts::read(handle, chart_parts.clone(), query, samples)
    };
    let system_now = move |handle: State<Handle>,
                           span: Result<Query<crate::system::Span>, QueryRejection>,
                           samples: Result<Extension<store::Samples>, ExtensionRejection>| {
        crate::system::system(handle, parts.clone(), span, samples)
    };
    let works_spent = move |handle: State<Handle>, days: Result<Query<crate::system::Days>, QueryRejection>| {
        crate::system::works_spent(handle, spent_from.clone(), days)
    };
    Router::new()
        .route(
            "/api/v1/items",
            get(items).merge(post(add).layer(from_fn(crate::guard::actor))),
        )
        .route(
            "/api/v1/items/changes",
            post(change).layer(from_fn(crate::guard::actor)),
        )
        .route(
            "/api/v1/items/order-layer",
            post(order_layer).layer(from_fn(crate::guard::actor)),
        )
        .route("/api/v1/plan/changes", get(plan_changes))
        .route("/api/v1/plan/search", get(search))
        .route("/api/v1/plan/graph/{item}", get(graph))
        .route("/api/v1/plan/layer/{item}", get(layer))
        .route("/api/v1/plan/tags", get(tags))
        .route("/api/v1/item-texts", get(crate::item_texts::item_texts))
        .route("/api/v1/pulls", get(pulls))
        .route("/api/v1/projects", get(named))
        .route("/api/v1/works/{work}", get(work))
        .route("/api/v1/works/{work}/steps", get(steps))
        .route("/api/v1/works/{work}/did", get(did))
        .route("/api/v1/works/{work}/versions/{block}/{version}", get(version))
        .route("/api/v1/works/{work}/blocks/{block}/versions", get(versions))
        .route("/api/v1/works/{work}/runs/{run}", get(run_page))
        .route("/api/v1/works/{work}/runs/{run}/rounds/{number}", get(round))
        .route("/api/v1/works/{work}/runs/{run}/rounds/{number}/told", get(told))
        .route("/api/v1/works/{work}/runs/{run}/rounds/{number}/doing", get(doing))
        .route(
            "/api/v1/works/{work}/runs/{run}/rounds/{number}/doing/stream",
            get(following),
        )
        .route("/api/v1/works/{work}/changes", get(changes_of))
        .route("/api/v1/works/{work}/changes/diff", get(diff))
        .route("/api/v1/works/{work}/record", get(record))
        .route("/api/v1/works/{work}/usage", get(usage))
        .route(
            "/api/v1/works/{work}/lines/{line}/sessions/{session}/system",
            get(system),
        )
        .route("/api/v1/works/{work}/halts/{halt}", get(halt))
        .route(
            "/api/v1/works/{work}/acts",
            post(act).layer(from_fn(crate::guard::actor)),
        )
        .route("/api/v1/works/{work}/runs/{run}/forks", post(fork).get(fork_preview))
        .route("/api/v1/fork-later/{mark}", get(fork_later))
        .route("/api/v1/attention", get(attention))
        .route("/api/v1/reserved", get(reserved))
        .route("/api/v1/system", get(system_now))
        .route("/api/v1/system/charts", get(charts))
        .route("/api/v1/system/under-way", get(crate::system::under_way))
        .route("/api/v1/system/blocked", get(crate::system::blocked))
        .route("/api/v1/system/works-spent", get(works_spent))
        .route("/api/v1/system/usage", get(usage_of_span))
        .route("/api/v1/system/windows", get(windows))
        .route("/api/v1/engine", get(engine))
        .route(
            "/api/v1/engine/acts",
            post(engine_act).layer(from_fn(crate::guard::actor_where_asked)),
        )
        .route("/api/v1/changes", get(changes))
        .with_state(handle)
        .merge(talking)
        .merge(overseer_messages)
}

async fn engine(State(handle): State<Handle>) -> Response {
    match handle.read(Engine::of).await {
        Ok(engine) => Json(engine).into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// An act on the engine. An open and a close of the running scope keep who asked, and so need the request to say; the
/// switches and the stop keep no one, and need none.
async fn engine_act(State(handle): State<Handle>, by: Option<Extension<Actor>>, body: Bytes) -> Response {
    let act: EngineAct = match serde_json::from_slice(&body) {
        Ok(act) => act,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The act cannot be read: {e}.")),
    };
    let done = match (act, by) {
        (EngineAct::Open { item }, Some(Extension(by))) => {
            let act = match item {
                Some(item) => service::ScopeAct::Open(store::ItemNumber(item)),
                None => service::ScopeAct::OpenAll,
            };
            return match handle.scope(act, by).await {
                Ok(Some(opened)) => Json(Opened::of(opened)).into_response(),
                Ok(None) => StatusCode::NO_CONTENT.into_response(),
                Err(refusal) => refused(&refusal),
            };
        }
        (EngineAct::Close { item }, Some(Extension(by))) => {
            let act = match item {
                Some(item) => service::ScopeAct::Close(store::ItemNumber(item)),
                None => service::ScopeAct::CloseAll,
            };
            handle.scope(act, by).await.map(drop)
        }
        (EngineAct::Open { .. } | EngineAct::Close { .. }, None) => {
            return fail(StatusCode::BAD_REQUEST, crate::guard::names_nobody());
        }
        (EngineAct::KeepWarm { on }, _) => handle.keep_warm(on).await,
        (EngineAct::ArchitectAnswers { on }, _) => handle.set_architect_answers(on).await,
        (EngineAct::Stop { now }, _) => handle.stop(now, store::OnRestart::Held).await,
    };
    match done {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// The items: all of them, or, where the page names the cursor it was last given, those that changed since.
async fn items(cache: Arc<ItemsCache>, Query(query): Query<ItemsQuery>) -> Response {
    match cache.read(query.since.as_deref(), query.bar).await {
        Ok(body) => (
            [(header::CONTENT_TYPE, HeaderValue::from_static("application/json"))],
            body,
        )
            .into_response(),
        Err(failure) => failed(failure),
    }
}

#[derive(Deserialize)]
struct ItemsQuery {
    since: Option<String>,
    bar: Option<u64>,
}

/// The answer to what the items could not give.
fn failed(failure: Failure) -> Response {
    match failure {
        Failure::Refused(refusal) => refused(&refusal),
        Failure::Broken(broken) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The items cannot be shown: {}.", broken.0),
        ),
    }
}

/// The query of the open pull requests: the one project they are asked of, where one is named.
#[derive(Deserialize)]
struct Pulled {
    project: Option<String>,
}

/// The pull requests open on the host of each project's repository, or of the one project asked, as each host says
/// them off the loop, each with the work it belongs to as the records say. A project whose host could not say is said
/// by itself, with why.
async fn pulls(
    State(handle): State<Handle>,
    cache: Arc<ItemsCache>,
    projects: Arc<Projects>,
    query: Result<Query<Pulled>, QueryRejection>,
) -> Response {
    let Query(query) = match query {
        Ok(query) => query,
        Err(rejection) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The pull requests cannot be asked for: {}.", rejection.body_text()),
            );
        }
    };
    let asked = match &query.project {
        Some(project) => match projects.of_item(project) {
            Ok(project) => vec![project],
            Err(why) => return fail(StatusCode::UNPROCESSABLE_ENTITY, format!("{why}.")),
        },
        None => projects.names().to_vec(),
    };
    let items = match cache.all().await {
        Ok(items) => items,
        Err(failure) => return failed(failure),
    };
    Json(Pulls::of(&items, handle.open_pulls(asked).await)).into_response()
}

async fn add(
    State(handle): State<Handle>,
    Extension(by): Extension<Actor>,
    levels: Arc<Levels>,
    projects: Arc<Projects>,
    body: Bytes,
) -> Response {
    let item: NewItem = match serde_json::from_slice(&body) {
        Ok(item) => item,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The item cannot be read: {e}.")),
    };
    let item = match item.taken(&levels, &projects) {
        Ok(item) => item,
        Err(why) => return fail(StatusCode::UNPROCESSABLE_ENTITY, format!("{why}.")),
    };
    match handle.add(item, by).await {
        Ok((item, work, crowded)) => Json(Added {
            item: item.0,
            work: work.0,
            warnings: warnings(&crowded),
        })
        .into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// Changes items, as whoever plans the work asks, for the one reason given, all of the changes or none: a level is
/// one of the levels, at most the highest an item may be at. Answers whether each changed its item, or why they were
/// refused, each change refused named by its place among them.
async fn change(
    State(handle): State<Handle>,
    Extension(by): Extension<Actor>,
    levels: Arc<Levels>,
    body: Bytes,
) -> Response {
    let asked: ItemChanges = match serde_json::from_slice(&body) {
        Ok(asked) => asked,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The changes cannot be read: {e}.")),
    };
    if asked.why.trim().is_empty() {
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "A change says why it is made, and this one says nothing: give a reason in a sentence.".to_string(),
        );
    }
    if asked.changes.is_empty() {
        return fail(StatusCode::UNPROCESSABLE_ENTITY, "No change is asked for.".to_string());
    }
    let (mut changes, mut unlevelled) = (Vec::new(), Vec::new());
    let asked_alone = asked.changes.len() == 1;
    for (at, change) in asked.changes.into_iter().enumerate() {
        match change.taken(&levels) {
            Ok(change) => changes.push(change),
            Err(why) if asked_alone => {
                return fail(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    format!("{}{}.", why[..1].to_uppercase(), &why[1..]),
                );
            }
            Err(why) => unlevelled.push(format!("change {}: {}", at + 1, why)),
        }
    }
    if !unlevelled.is_empty() {
        let said = unlevelled.join("; ");
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!(
                "{}{}; so none of the changes was made.",
                said[..1].to_uppercase(),
                &said[1..]
            ),
        );
    }
    match handle.change(asked.why, changes, by).await {
        Ok((changed, crowded, moved)) => Json(ItemsChanged {
            changed,
            warnings: warnings(&crowded).into_iter().chain(moved).collect(),
        })
        .into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// Puts the layer of an item in an order, as whoever plans the work asks, for the one reason given: all of the moves
/// that make it or none. Answers whether each move changed the order, or why the order was refused, naming the items it
/// leaves out or names wrongly.
async fn order_layer(State(handle): State<Handle>, Extension(by): Extension<Actor>, body: Bytes) -> Response {
    let asked: LayerOrdered = match serde_json::from_slice(&body) {
        Ok(asked) => asked,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The order cannot be read: {e}.")),
    };
    if asked.why.trim().is_empty() {
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "An order says why it is made, and this one says nothing: give a reason in a sentence.".to_string(),
        );
    }
    if asked.items.is_empty() {
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "No item is named to put in order.".to_string(),
        );
    }
    let items = asked.items.into_iter().map(store::ItemNumber).collect();
    match handle
        .order_layer(asked.why, store::ItemNumber(asked.item), items, by)
        .await
    {
        Ok((changed, crowded, moved)) => Json(ItemsChanged {
            changed,
            warnings: warnings(&crowded).into_iter().chain(moved).collect(),
        })
        .into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// The query of a read of a layer: the place in the list of its items to give from, counted from 1.
#[derive(Deserialize)]
struct Placed {
    from: Option<usize>,
}

async fn layer(
    State(handle): State<Handle>,
    path: Result<Path<u64>, PathRejection>,
    Query(query): Query<Placed>,
) -> Response {
    let item = match path {
        Ok(Path(item)) => item,
        Err(rejection) => return unreadable(&rejection),
    };
    // default: the layer is read from its first item where the asker names no place.
    let from = query.from.unwrap_or(1);
    match handle.read(move |driver| Layer::of(driver, item, from)).await {
        Ok(Some(layer)) => Json(layer).into_response(),
        Ok(None) => fail(
            StatusCode::NOT_FOUND,
            format!("There is no item {item}.", item = store::ItemNumber(item)),
        ),
        Err(refusal) => refused(&refusal),
    }
}

/// The query of a read of the plan's changes: the mark the last read gave, where there was one.
#[derive(Deserialize)]
struct Since {
    since: Option<String>,
}

async fn plan_changes(State(handle): State<Handle>, Query(query): Query<Since>) -> Response {
    let since = match query.since.as_deref().map(PlanMark::read).transpose() {
        Ok(since) => since,
        Err(unreadable) => return fail(StatusCode::BAD_REQUEST, format!("{}.", unreadable.0)),
    };
    match handle.read(move |driver| PlanChanges::of(driver, since.as_ref())).await {
        Ok(Ok(changes)) => Json(changes).into_response(),
        Ok(Err(unreadable)) => fail(StatusCode::UNPROCESSABLE_ENTITY, format!("{}.", unreadable.0)),
        Err(refusal) => refused(&refusal),
    }
}

async fn tags(State(handle): State<Handle>) -> Response {
    match handle.read(Tags::of).await {
        Ok(tags) => Json(tags).into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// The query of a search: the text, and the most hits to give.
#[derive(Deserialize)]
struct Searched {
    text: String,
    limit: Option<usize>,
}

async fn search(State(handle): State<Handle>, query: Result<Query<Searched>, QueryRejection>) -> Response {
    let Query(query) = match query {
        Ok(query) => query,
        Err(rejection) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The search cannot be read: {}.", rejection.body_text()),
            );
        }
    };
    if query.text.trim().is_empty() {
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "A search looks for a text, and this one has none.".to_string(),
        );
    }
    // default: the limit is an optional query parameter, and a failure of the search itself is now said as a 500 (the
    // change is in `Hits::of`).
    let limit = query.limit.unwrap_or(HITS).max(1);
    match handle.read(move |driver| Hits::of(driver, &query.text, limit)).await {
        Ok(Ok(hits)) => Json(hits).into_response(),
        Ok(Err(why)) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The search cannot be answered: {why}."),
        ),
        Err(refusal) => refused(&refusal),
    }
}

/// The query of a walk of dependencies: which way, where only one, up to what the item depends on and down to what
/// depends on it, and how deep.
#[derive(Deserialize)]
struct Walked {
    way: Option<String>,
    depth: Option<usize>,
}

async fn graph(
    State(handle): State<Handle>,
    path: Result<Path<u64>, PathRejection>,
    Query(query): Query<Walked>,
) -> Response {
    let item = match path {
        Ok(Path(item)) => item,
        Err(rejection) => return unreadable(&rejection),
    };
    let way = match query.way.as_deref() {
        None => None,
        Some("down") => Some(Way::Down),
        Some("up") => Some(Way::Up),
        Some(other) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("A walk goes up or down, and {other:?} is neither."),
            );
        }
    };
    // default: the depth is an optional query parameter.
    let depth = query.depth.unwrap_or(3).max(1);
    match handle.read(move |driver| Graph::of(driver, item, way, depth)).await {
        Ok(Some(graph)) => Json(graph).into_response(),
        Ok(None) => fail(
            StatusCode::NOT_FOUND,
            format!("There is no item {item}.", item = store::ItemNumber(item)),
        ),
        Err(refusal) => refused(&refusal),
    }
}

async fn work(
    State(handle): State<Handle>,
    cache: Arc<ItemsCache>,
    levels: Arc<Levels>,
    path: Result<Path<u64>, PathRejection>,
) -> Response {
    let number = match path {
        Ok(Path(number)) => WorkNumber(number),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("There is no work {number}.");
    let checking = cache.clone();
    let page = handle
        .read_at(move |driver, now| {
            driver.work(number).map(|kept| {
                let item = kept.item.number.0;
                checking.check(driver, now, Some(item))?;
                WorkPage::cut_with_summary(driver, &levels, number, now, Cut::Latest, checking.base_summary(item))
            })
        })
        .await;
    let page = match page {
        // The summary is the one the items give, so that the page and the list never say two things of a work.
        Ok(Some(Ok(Some(mut page)))) => {
            if let Some(mut summary) = cache.summary(page.summary.item).await {
                summary.unreadable |= page.summary.unreadable;
                page.summary = summary;
            }
            Ok(Some(Ok(Some(page))))
        }
        Ok(Some(Ok(None))) => Ok(Some(Ok(None))),
        Ok(Some(Err(broken))) => Ok(Some(Err(broken))),
        Ok(None) => Ok(None),
        Err(refusal) => Err(refusal),
    };
    found(page, number, missing)
}

/// Which part of a work's history is asked for: the one before this place, or the latest where none is given.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    before: Option<u64>,
}

/// A part of a work's history ([`StepsPart`], [`crate::works::Cut`]): its latest runs and the steps from the oldest of
/// them on, with each run still open from before them; or the runs before the place asked for and the steps between.
async fn steps(
    State(handle): State<Handle>,
    path: Result<Path<u64>, PathRejection>,
    asked: Result<Query<Before>, QueryRejection>,
) -> Response {
    let number = match path {
        Ok(Path(number)) => WorkNumber(number),
        Err(rejection) => return unreadable(&rejection),
    };
    let before = match asked {
        Ok(Query(asked)) => asked.before,
        Err(rejection) => return unreadable_query(&rejection),
    };
    let missing = format!("There is no work {number}.");
    let part =
        handle.read_at(move |driver, now| driver.work(number).map(|_| StepsPart::of(driver, number, before, now)));
    found(part.await, number, missing)
}

/// Which page of what a work did is asked for: the first, back to the oldest run the owner has not read, where neither
/// place is given; the latest runs whose latest doing stands before `before`, or at `since` or after it; at most `count`
/// of them, as many as a page holds where none is given.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DidAsked {
    before: Option<u64>,
    since: Option<u64>,
    count: Option<usize>,
}

/// A page of what a work did ([`DidPart`]), its runs that did something newest first, each with what woke it and what
/// it did; the owner's words in a talk that woke a run read from the talks.
async fn did(
    State(handle): State<Handle>,
    talks: Talks,
    path: Result<Path<u64>, PathRejection>,
    asked: Result<Query<DidAsked>, QueryRejection>,
) -> Response {
    let number = match path {
        Ok(Path(number)) => WorkNumber(number),
        Err(rejection) => return unreadable(&rejection),
    };
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(rejection) => return unreadable_query(&rejection),
    };
    // default: a page with no count asked for holds the page's number of runs.
    let count = asked.count.unwrap_or(crate::did::PAGE);
    if count == 0 || count > crate::did::MOST {
        let most = crate::did::MOST;
        let words = format!("A page of what a work did holds from 1 to {most} runs, and {count} were asked for.");
        return fail(StatusCode::BAD_REQUEST, words);
    }
    let which = match (asked.before, asked.since) {
        (None, None) => Asked::First,
        (Some(before), None) => Asked::Before(before),
        (None, Some(since)) => Asked::Since(since),
        (Some(_), Some(_)) => {
            let words = "A page of what a work did is asked for before a place or since one, not both.".to_string();
            return fail(StatusCode::BAD_REQUEST, words);
        }
    };
    let read = handle.read(move |driver| driver.work(number).map(|_| DidPart::of(driver, number, which, count)));
    let mut part = match read.await {
        Ok(Some(Ok(Some(part)))) => part,
        other => return found(other, number, format!("There is no work {number}.")),
    };
    // The messages the talks' entries of the page name, read in one read of the talks.
    let asked: Vec<(store::ItemNumber, u64)> = (part.talks())
        .map(|(item, message, _)| (store::ItemNumber(item), message))
        .collect();
    let said = match talks.messages(asked).await {
        Ok(said) => said,
        Err(fault) => {
            let words = format!("It cannot be shown: the messages of the talks it names cannot be read: {fault}.");
            return fail(StatusCode::INTERNAL_SERVER_ERROR, words);
        }
    };
    for (item, message, text) in part.talks() {
        // A message the talk does not hold is said by its item and number alone, with no words.
        let text_said = said.get(&(store::ItemNumber(item), message));
        *text = text_said.map(|said| crate::did::Cut::of(said, crate::did::TEXT_CHARS));
    }
    Json(part).into_response()
}

/// Which page of a block's versions is asked for: the latest that hold something numbered below `before`, the latest
/// where none is given, at most `count` of them, as many as a page holds where none is given.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionsAsked {
    before: Option<u64>,
    count: Option<usize>,
}

/// A page of a block's versions that hold something ([`VersionsPart`]): those numbered below the number asked for, or
/// the latest; a page of more than a page holds, or of a block the work does not have, is refused.
async fn versions(
    State(handle): State<Handle>,
    path: Result<Path<(u64, String)>, PathRejection>,
    asked: Result<Query<VersionsAsked>, QueryRejection>,
) -> Response {
    let (number, block) = match path {
        Ok(Path((number, block))) => (WorkNumber(number), block),
        Err(rejection) => return unreadable(&rejection),
    };
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(rejection) => return unreadable_query(&rejection),
    };
    // default: a page with no count asked for holds as many versions as a page holds.
    let count = asked.count.unwrap_or(VERSIONS);
    if count > VERSIONS {
        return fail(
            StatusCode::BAD_REQUEST,
            format!("A page of a block's versions holds at most {VERSIONS}, and {count} were asked for."),
        );
    }
    let before = asked.before;
    let missing = format!("{number} has no block {block}.");
    let part = handle.read(move |driver| {
        driver
            .work(number)
            .map(|_| VersionsPart::of(driver, number, &block, before, count))
    });
    found(part.await, number, missing)
}

/// The answer to a query that cannot be read.
pub(crate) fn unreadable_query(rejection: &QueryRejection) -> Response {
    fail(
        StatusCode::BAD_REQUEST,
        format!("The request cannot be read: {}.", rejection.body_text()),
    )
}

/// The content of a version of a block, the version by its number among the block's versions.
async fn version(State(handle): State<Handle>, path: Result<Path<(u64, String, u64)>, PathRejection>) -> Response {
    let (number, block, version) = match path {
        Ok(Path((number, block, version))) => (WorkNumber(number), block, version),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("{number} has no version {version} of {block}.");
    let page = handle.read(move |driver| {
        driver
            .work(number)
            .map(|_| Ok(VersionPage::of(driver, number, &block, version)))
    });
    found(page.await, number, missing)
}

/// One run of a work in full ([`RunPage`]), whatever its age: the run with its rounds in detail, the new sessions it
/// began, and the versions it wrote.
async fn run_page(State(handle): State<Handle>, path: Result<Path<(u64, u64)>, PathRejection>) -> Response {
    let (number, run) = match path {
        Ok(Path((number, run))) => (WorkNumber(number), run),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("{number} has no run {run}.");
    let page = handle.read_at(move |driver, now| driver.work(number).map(|_| RunPage::of(driver, number, run, now)));
    found(page.await, number, missing)
}

async fn round(State(handle): State<Handle>, path: Result<Path<(u64, u64, usize)>, PathRejection>) -> Response {
    let (number, run, round) = match path {
        Ok(Path((number, run, round))) => (WorkNumber(number), run, round),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("{number} has no round {round} of run {run}.");
    let page = handle.read(move |driver| driver.work(number).map(|_| RoundPage::of(driver, number, run, round)));
    found(page.await, number, missing)
}

async fn told(State(handle): State<Handle>, path: Result<Path<(u64, u64, usize)>, PathRejection>) -> Response {
    let (number, run, round) = match path {
        Ok(Path((number, run, round))) => (WorkNumber(number), run, round),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("{number} has no round {round} of run {run}.");
    let told = handle.told(number, RunId(run), round).await;
    let page = told.map(|work| work.map(|told| told.map(|round| round.map(ToldPage::of)).map_err(Broken)));
    found(page, number, missing)
}

/// What the agent of a round did from its start, every try in order, read off the loop from its carrier as [`told`]
/// is: the whole of a round's history, as against [`following`], which sends it as it comes.
async fn doing(State(handle): State<Handle>, path: Result<Path<(u64, u64, usize)>, PathRejection>) -> Response {
    let (number, run, round) = match path {
        Ok(Path((number, run, round))) => (WorkNumber(number), run, round),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("{number} has no round {round} of run {run}.");
    let doing = handle.doing((number, RunId(run), round), Mark::default()).await;
    let page = doing.map(|work| {
        work.map(|doing| (doing.map(|round| round.map(|(doings, _)| DoingPage::of(doings.done)))).map_err(Broken))
    });
    found(page, number, missing)
}

/// How often a round followed is read again for what its agent did since: its program writes a line for each thing as
/// it does it, and a read that finds nothing new looks at the length of a file or two and asks the loop whether the
/// round has ended, which takes well under a millisecond, so a page sees each thing within half a second.
const FOLLOW: Duration = Duration::from_millis(500);

/// What the agent of a round does, as it comes, to the page that has the round open alone, as server-sent events: one
/// `done` for each thing, every try in order, from the round's start; then, once the round has ended and all it did was
/// sent, one `end`, and the stream ends. Where what was kept of the round cannot be read, one `failed` says why, and the
/// stream ends. The engine's stream of changes says nothing of it: the round's stream is followed, by a read every
/// [`FOLLOW`], only while a page has it open.
async fn following(State(handle): State<Handle>, path: Result<Path<(u64, u64, usize)>, PathRejection>) -> Response {
    let key = match path {
        Ok(Path((number, run, round))) => (WorkNumber(number), RunId(run), round),
        Err(rejection) => return unreadable(&rejection),
    };
    let (number, run, round) = key;
    let (doings, ended) = match handle.doing(key, Mark::default()).await {
        Ok(Some(Ok(Some(found)))) => found,
        Ok(None) => return fail(StatusCode::NOT_FOUND, format!("There is no work {number}.")),
        Ok(Some(Ok(None))) => {
            let missing = format!("{number} has no round {round} of run {}.", run.0);
            return fail(StatusCode::NOT_FOUND, missing);
        }
        Ok(Some(Err(why))) => {
            return fail(StatusCode::INTERNAL_SERVER_ERROR, format!("It cannot be shown: {why}."));
        }
        Err(refusal) => return refused(&refusal),
    };
    let mut first = Follow {
        handle,
        key,
        next: doings.next,
        queue: VecDeque::new(),
        over: false,
    };
    first.took(doings.done, ended);
    let stream = futures_util::stream::unfold(first, |mut follow| async move {
        loop {
            if let Some(event) = follow.queue.pop_front() {
                return Some((event, follow));
            }
            if follow.over {
                return None;
            }
            tokio::time::sleep(FOLLOW).await;
            match follow.handle.doing(follow.key, follow.next).await {
                Ok(Some(Ok(Some((doings, ended))))) => {
                    follow.next = doings.next;
                    follow.took(doings.done, ended);
                }
                Ok(Some(Err(why))) => follow.failed(why),
                Err(refusal) => follow.failed(refusal.to_string()),
                // The work and its round were there as the stream opened, and records are only added to.
                Ok(None | Some(Ok(None))) => follow.failed("the round is no longer there".to_string()),
            }
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::default()).into_response()
}

/// A round followed, as [`following`] sends it: where the next read of it goes on from, and the events read and not
/// yet sent.
struct Follow {
    handle: Handle,
    key: (WorkNumber, RunId, usize),
    next: Mark,
    queue: VecDeque<Result<Event, axum::Error>>,
    /// Whether nothing more is to be read: the round ended and all it did was read, or a read failed.
    over: bool,
}

impl Follow {
    /// Takes what a read found the agent did, and, where the round had ended before it was read, the end.
    fn took(&mut self, done: Vec<(usize, service::Doing)>, ended: bool) {
        for done in done {
            self.queue
                .push_back(Event::default().event("done").json_data(Done::of(done)));
        }
        if ended {
            self.queue
                .push_back(Event::default().event("end").json_data(serde_json::json!({})));
            self.over = true;
        }
    }

    /// Takes why a read failed, after which nothing more is read.
    fn failed(&mut self, why: String) {
        let error = serde_json::json!({ "error": why });
        self.queue.push_back(Event::default().event("failed").json_data(error));
        self.over = true;
    }
}

/// The query of a read of one file's diff: the file's path, as the work's changes give it.
#[derive(Deserialize)]
struct Of {
    path: String,
}

/// Each file a work changed, as git in its project's repository says, worked out off the loop.
async fn changes_of(State(handle): State<Handle>, path: Result<Path<u64>, PathRejection>) -> Response {
    let number = match path {
        Ok(Path(number)) => WorkNumber(number),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("{number} has no change to tell yet: its branch is not made.");
    let changes = handle.changes_of(number).await;
    let page = changes.map(|work| work.map(|changes| changes.map(|c| c.map(ChangesPage::of)).map_err(Broken)));
    found(page, number, missing)
}

/// The unified diff of one file a work changed, worked out off the loop.
async fn diff(
    State(handle): State<Handle>,
    path: Result<Path<u64>, PathRejection>,
    query: Result<Query<Of>, QueryRejection>,
) -> Response {
    let number = match path {
        Ok(Path(number)) => WorkNumber(number),
        Err(rejection) => return unreadable(&rejection),
    };
    let Query(Of { path: file }) = match query {
        Ok(query) => query,
        Err(rejection) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The file cannot be read: {}.", rejection.body_text()),
            );
        }
    };
    let missing = format!("{number} changed no file {file}.");
    let diff = handle.diff(number, file).await;
    let page = diff.map(|work| work.map(|diff| diff.map(|d| d.map(DiffPage::of)).map_err(Broken)));
    found(page, number, missing)
}

/// The system prompt the line's session of this number, the line's first being none, began with, as its carrier kept
/// it.
async fn system(State(handle): State<Handle>, path: Result<Path<(u64, String, u32)>, PathRejection>) -> Response {
    let (number, line, session) = match path {
        Ok(Path((number, line, session))) => (WorkNumber(number), line, session),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("{number} kept no system prompt of session {session} of {line}.",);
    let system = handle.system(number, line.clone(), session).await;
    let page = system.map(|work| {
        work.map(|system| {
            system
                .map(|text| text.map(|text| SystemPage { line, session, text }))
                .map_err(Broken)
        })
    });
    found(page, number, missing)
}

async fn halt(State(handle): State<Handle>, path: Result<Path<(u64, u64)>, PathRejection>) -> Response {
    let (number, halt) = match path {
        Ok(Path((number, halt))) => (WorkNumber(number), halt),
        Err(rejection) => return unreadable(&rejection),
    };
    let missing = format!("{number} has no halt {halt}.");
    let page = handle.read(move |driver| driver.work(number).map(|_| HaltPage::of(driver, number, halt)));
    found(page.await, number, missing)
}

/// Which page of an item's record is asked for: the latest entries made before the time `before`, or the latest of all
/// where none is given, `count` of them, as many as a page holds where none is given.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordAsked {
    before: Option<u64>,
    count: Option<usize>,
}

/// A page of the record of a work's item ([`RecordPart`]): its adding, the changes made to it and what a person did to
/// the work, the latest first; a page of none, or of more than a page may hold, is refused.
async fn record(
    State(handle): State<Handle>,
    path: Result<Path<u64>, PathRejection>,
    asked: Result<Query<RecordAsked>, QueryRejection>,
) -> Response {
    let number = match path {
        Ok(Path(number)) => WorkNumber(number),
        Err(rejection) => return unreadable(&rejection),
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
    // default: a page with no count asked for holds as many entries as a page holds.
    let asked_for = asked.count.unwrap_or(crate::record::PAGE);
    let Some(count) = NonZeroUsize::new(asked_for).filter(|count| count.get() <= crate::record::MOST) else {
        return fail(
            StatusCode::BAD_REQUEST,
            format!(
                "A page of an item's record holds from 1 to {} entries, and {asked_for} were asked for.",
                crate::record::MOST
            ),
        );
    };
    let before = asked.before;
    let missing = format!("There is no work {number}.");
    let page = handle.read(move |driver| {
        driver
            .work(number)
            .map(|_| RecordPart::of(driver, number, before, count))
    });
    found(page.await, number, missing)
}

/// Which page of a work's sessions its usage is asked with: the latest `count` of those before the place `before`, which
/// a page gives as the number of sessions before it, or of all where none is given; as many as a page holds where no
/// count is given.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UsageAsked {
    before: Option<usize>,
    count: Option<usize>,
}

/// What a work used ([`UsagePage`]), worked out by the engine from its records as of now, with a page of its sessions,
/// the latest first; a page of none, or of more than a page may hold, is refused.
async fn usage(
    State(handle): State<Handle>,
    path: Result<Path<u64>, PathRejection>,
    asked: Result<Query<UsageAsked>, QueryRejection>,
) -> Response {
    let number = match path {
        Ok(Path(number)) => WorkNumber(number),
        Err(rejection) => return unreadable(&rejection),
    };
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(rejection) => return unreadable_query(&rejection),
    };
    // default: a page with no count asked for holds as many sessions as a page holds.
    let count = asked.count.unwrap_or(crate::usage::SESSIONS);
    if !(1..=crate::usage::MOST).contains(&count) {
        return fail(
            StatusCode::BAD_REQUEST,
            format!(
                "A page of a work's sessions holds from 1 to {} sessions, and {count} were asked for.",
                crate::usage::MOST
            ),
        );
    }
    let before = asked.before;
    let missing = format!("There is no work {number}.");
    let page = handle.read_at(move |driver, now| {
        driver
            .work(number)
            .map(|_| UsagePage::of(driver, number, now, before, count))
    });
    found(page.await, number, missing)
}

async fn act(
    State(handle): State<Handle>,
    Extension(by): Extension<Actor>,
    path: Result<Path<u64>, PathRejection>,
    body: Bytes,
) -> Response {
    let number = match path {
        Ok(Path(number)) => WorkNumber(number),
        Err(rejection) => return unreadable(&rejection),
    };
    let act: Act = match serde_json::from_slice(&body) {
        Ok(act) => act,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The act cannot be read: {e}.")),
    };
    if let Act::Write { content, why, .. } = &act
        && !content.trim().is_empty()
        && why.as_deref().is_none_or(|why| why.trim().is_empty())
    {
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "A text written to an item says why it is written, and this one says nothing: give a reason in a sentence \
             (`wf-agents write --why`). A choice written by its value alone needs none."
                .to_string(),
        );
    }
    if let Act::Cancel { why: Some(why) } = &act
        && why.trim().is_empty()
    {
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "A cancel's reason says nothing: give one that says why, or none.".to_string(),
        );
    }
    match handle.act(number, act.taken(), by).await {
        // Words said answer with the cell the engine gave them to; a cancel that left an item with more open children
        // than the warning with what it says of each; every other act with nothing.
        Ok(service::Acted {
            reached: Some(cell),
            held_at,
            ..
        }) => Json(Said {
            reached: cell.to_string(),
            held_at: held_at.map(|at| at.to_string()),
        })
        .into_response(),
        Ok(service::Acted { crowded, moved, .. }) if !crowded.is_empty() || !moved.is_empty() => Json(Warned {
            warnings: warnings(&crowded).into_iter().chain(moved).collect(),
        })
        .into_response(),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// A fork of a round's session asked a question, which the engine's agents' carrier asks off the loop: what it
/// answered, or why it could not be asked.
async fn fork(State(handle): State<Handle>, path: Result<Path<(u64, u64)>, PathRejection>, body: Bytes) -> Response {
    let (number, run) = match path {
        Ok(Path((number, run))) => (WorkNumber(number), RunId(run)),
        Err(rejection) => return unreadable(&rejection),
    };
    let asked: ForkAsked = match serde_json::from_slice(&body) {
        Ok(asked) => asked,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The fork asked cannot be read: {e}.")),
    };
    match handle
        .fork(
            number,
            run,
            asked.round,
            (asked.question, asked.into),
            asked.paged_later_rounds,
        )
        .await
    {
        Ok(Some(Ok((forked, later)))) => Json(ForkPage::of(forked, later)).into_response(),
        Ok(Some(Err(why))) => fail(StatusCode::UNPROCESSABLE_ENTITY, why),
        Ok(None) => fail(StatusCode::NOT_FOUND, format!("There is no work {number}.")),
        Err(refusal) => refused(&refusal),
    }
}

/// What a fork of a round would find, asked before it is paid for: it starts no program and keeps nothing.
async fn fork_preview(
    State(handle): State<Handle>,
    path: Result<Path<(u64, u64)>, PathRejection>,
    asked: Result<Query<PreviewAsked>, QueryRejection>,
) -> Response {
    let (number, run) = match path {
        Ok(Path((number, run))) => (WorkNumber(number), RunId(run)),
        Err(rejection) => return unreadable(&rejection),
    };
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(rejection) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The round asked cannot be read: {rejection}."),
            );
        }
    };
    match handle.fork_preview(number, run, asked.round).await {
        Ok(Some(Ok(preview))) => Json(ForkPreviewPage::from(preview)).into_response(),
        Ok(Some(Err(failed))) => fail(StatusCode::UNPROCESSABLE_ENTITY, failed.why),
        Ok(None) => fail(StatusCode::NOT_FOUND, format!("There is no work {number}.")),
        Err(refusal) => refused(&refusal),
    }
}

async fn fork_later(State(handle): State<Handle>, Path(mark): Path<String>) -> Response {
    let Some(mark) = fork_later_mark(&mark) else {
        return fail(
            StatusCode::BAD_REQUEST,
            "The fork continuation cannot be read.".to_string(),
        );
    };
    match handle.fork_later(mark).await {
        Ok(Some(page)) => Json(ForkLaterPage::from(page)).into_response(),
        Ok(None) => fail(
            StatusCode::NOT_FOUND,
            "The fork continuation does not name an available page.".to_string(),
        ),
        Err(refusal) => refused(&refusal),
    }
}

/// The stream of changes: one event as it opens, saying that every work and the items may have changed, so that a
/// page reads everything again each time it opens it; then one each time something happened. A page that falls
/// behind is told that everything may have changed.
async fn changes(State(handle): State<Handle>) -> Response {
    // Listened to before the works are read, so that nothing that happens between is missed.
    let listener = handle.changes();
    let first = match everything(&handle).await {
        Ok(first) => first,
        Err(refusal) => return refused(&refusal),
    };
    let stream = futures_util::stream::unfold((Some(first), listener, handle), |(first, mut listener, handle)| async {
        if let Some(first) = first {
            return Some((event(&first), (None, listener, handle)));
        }
        let changed = match listener.recv().await {
            Ok(changed) => Changed::of(&changed),
            // default: when the engine's loop refuses the reread after a lag, the stream ends, which the page sees as
            // the stream closing.
            Err(RecvError::Lagged(_)) => everything(&handle).await.ok()?,
            Err(RecvError::Closed) => return None,
        };
        Some((event(&changed), (None, listener, handle)))
    });
    Sse::new(stream).keep_alive(KeepAlive::default()).into_response()
}

/// That every work, the items, the copies, the accounts and the observations may have changed.
async fn everything(handle: &Handle) -> Result<Changed, service::Refusal> {
    let works = handle
        .read(|driver| driver.works().map(|kept| kept.head.number.0).collect())
        .await?;
    Ok(Changed {
        works,
        items: true,
        copies: true,
        accounts: true,
        observations: true,
        going: true,
        nightly: false,
        main: false,
    })
}

fn event(changed: &Changed) -> Result<Event, axum::Error> {
    Event::default().json_data(changed)
}

/// The answer to a read of a work or of something of it: what was read; or that there is no such work, or no such
/// thing of it, as `missing` says; or why it cannot be shown.
fn found<T: Serialize>(
    page: Result<Option<Result<Option<T>, Broken>>, service::Refusal>,
    number: WorkNumber,
    missing: String,
) -> Response {
    match page {
        Ok(Some(Ok(Some(page)))) => Json(page).into_response(),
        Ok(None) => fail(StatusCode::NOT_FOUND, format!("There is no work {number}.")),
        Ok(Some(Ok(None))) => fail(StatusCode::NOT_FOUND, missing),
        Ok(Some(Err(broken))) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("It cannot be shown: {}.", broken.0),
        ),
        Err(refusal) => refused(&refusal),
    }
}

fn unreadable(rejection: &PathRejection) -> Response {
    fail(
        StatusCode::BAD_REQUEST,
        format!("The path cannot be read: {}.", rejection.body_text()),
    )
}

/// The answer to what the loop refused. Where the engine stopped as it was asked, the answer says whether what was
/// asked was kept.
pub(crate) fn refused(refusal: &service::Refusal) -> Response {
    let (status, kept) = match refusal {
        service::Refusal::Failed(Failed::NoSuchWork(_)) => (StatusCode::NOT_FOUND, None),
        service::Refusal::Failed(Failed::Unreadable { .. }) => (StatusCode::INTERNAL_SERVER_ERROR, None),
        service::Refusal::Failed(Failed::Stopped { kept, .. }) => (StatusCode::SERVICE_UNAVAILABLE, Some(*kept)),
        service::Refusal::Gone => (StatusCode::SERVICE_UNAVAILABLE, None),
        // A host that could not answer for now says nothing of the pull request: asked again later, it may be taken.
        service::Refusal::PullNotMerged { refused, .. }
            if (refused.iter())
                .any(|refused| matches!(refused.why, service::PullNot::Unasked { after: Some(_), .. })) =>
        {
            (StatusCode::SERVICE_UNAVAILABLE, None)
        }
        _ => (StatusCode::UNPROCESSABLE_ENTITY, None),
    };
    let error = refusal.to_string();
    (status, Json(Refusal { error, kept })).into_response()
}

pub(crate) fn fail(status: StatusCode, error: String) -> Response {
    (status, Json(Refusal { error, kept: None })).into_response()
}
