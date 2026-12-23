//! The interface's routes, each asked as the page asks it: the flow's over small definitions written here, and the
//! works' over the engine's loop running the trial flow with its script (the service crate's `tests/trial`), the
//! runtime's time paused so that each round ends when the script says. The tests are kept in modules by subject, so
//! that a new test goes into the module of what it tests.

mod accounts;
mod actors;
mod actors_edges;
mod acts;
mod attention;
mod broken;
mod calls;
mod changed;
mod changing;
mod children;
mod copies;
mod declarations;
mod definition;
mod did;
mod directories;
mod ended;
mod engine;
mod failing;
mod given;
mod holding;
mod items;
mod kept;
mod listing;
mod load;
mod look;
mod look_accounts;
mod look_lists;
mod merge_first;
mod merging_outside;
mod nightly;
mod observations;
mod other_sites;
mod overseer_messages;
mod page;
mod planning;
mod pulls;
mod record;
mod remarks;
mod slots;
mod stopped;
mod stream;
mod system;
mod talk_edges;
mod talks;
mod told;
mod usage;
mod versions;
mod works;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use flow::Source;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use service::{Scripted, Service, TokioClock};
use store::Store;
use tower::ServiceExt;
use web::{Flows, Offered};

/// A small flow: a plan that people ask for and a review can send back, the review, which must say each time whether it
/// is content, and the merge, which waits for the owner's word.
pub const FLOW: &str = r#"
name = "tiny"
order = ["plan", "review", "merge"]

[limits]
runs = 3
returns = 2
calls = 40
leaves = 3

"#;

/// The small flow's lines, blocks and named tests, each in a file of its own.
pub const FILES: [(&str, &str); 7] = [
    ("lines/engineer.toml", ""),
    ("blocks/request.toml", "from = \"owner\"\n"),
    ("blocks/plan.toml", ""),
    ("blocks/opinions.toml", "from = \"owner\"\n"),
    ("blocks/content.toml", "values = [\"yes\", \"no\"]\n"),
    ("blocks/go.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
    (
        "tests/may_merge.toml",
        "says = \"The owner let the work merge\"\nkind = \"all\"\nreads = [\"go\"]\nis = \"yes\"\n",
    ),
];

pub const PLAN: &str = r#"
title = "Plan"
kind = "agent"
line = "engineer"
task = "Write the plan from the request."
watches = ["request", "opinions"]
outputs = ["plan"]

[kinds]
request = "last_and_latest"
opinions = "last_and_latest"
"#;

pub const REVIEW: &str = r#"
title = "Review"
kind = "agent"
line = "engineer"
task = """
Review the plan.
Say whether it is content."""
limit = 5
watches = ["plan"]
outputs = ["opinions", "content"]
must_write = ["content"]

[kinds]
plan = "last_and_latest"
"#;

pub const MERGE: &str = r#"
title = "Merge"
kind = "engine"
act = "merge"
requires = { test = "may_merge" }
watches = ["content"]
"#;

/// The small flow's files.
pub fn tiny() -> Source {
    let mut source = Source {
        flow: FLOW.to_string(),
        files: test_support::texts(&FILES),
        ..Source::default()
    };
    for (id, text) in [("plan", PLAN), ("review", REVIEW), ("merge", MERGE)] {
        source.cells.insert(id.to_string(), text.to_string());
    }
    source
}

/// The flow with `from` replaced by `to` in one of its files, by its path from the flow's directory: `flow.toml`, a
/// cell's file `cells/<id>.toml`, or any other file it has.
pub fn edit(source: Source, file: &str, from: &str, to: &str) -> Source {
    let mut source = source;
    let cell = file.strip_prefix("cells/").and_then(|name| name.strip_suffix(".toml"));
    let text = match cell {
        _ if file == flow::FLOW_FILE => &mut source.flow,
        Some(id) => source.cells.get_mut(id).expect("the flow has the cell"),
        None => source.files.get_mut(file).expect("the flow has the file"),
    };
    assert!(text.contains(from), "{file} has no {from:?}");
    *text = text.replacen(from, to, 1);
    source
}

/// The flow with this file's text set, by its path from the flow's directory; the file is added if it was not there.
pub fn set(source: Source, file: &str, to: &str) -> Source {
    let mut source = source;
    match file.strip_prefix("cells/").and_then(|name| name.strip_suffix(".toml")) {
        _ if file == flow::FLOW_FILE => source.flow = to.to_string(),
        Some(id) => {
            source.cells.insert(id.to_string(), to.to_string());
        }
        None => {
            source.files.insert(file.to_string(), to.to_string());
        }
    }
    source
}

/// A definition that is read as it stands when a request comes, so that a test can change it between requests.
#[derive(Clone)]
pub struct Shared(Arc<Mutex<Result<Source, String>>>);

impl Shared {
    pub fn new(source: Result<Source, String>) -> Self {
        Shared(Arc::new(Mutex::new(source)))
    }

    pub fn set(&self, source: Result<Source, String>) {
        *self.0.lock().unwrap() = source;
    }

    pub fn read(&self) -> web::Read {
        let shared = self.clone();
        Box::new(move || shared.0.lock().unwrap().clone())
    }
}

/// What the engine is taken to have for the small flows: one source outside a work, `main`, and two acts, `check` and
/// `merge`.
pub fn has(_: &Source) -> flow::Has {
    flow::Has {
        sources: BTreeSet::from(["main".to_string()]),
        acts: BTreeSet::from(["check".to_string(), "merge".to_string()]),
        ..Default::default()
    }
}

/// The name the flow [`serve`] offers is found by.
pub const SHOWN: &str = "shown";

/// The interface over a definition shown, named [`SHOWN`], compiled against [`has`].
pub fn serve(shown: &Shared) -> Router {
    web::router(Flows(vec![Offered {
        name: SHOWN.to_string(),
        shown: shown.read(),
        has: Box::new(has),
        alike: web::given::Alike::default(),
        installed: None,
    }]))
}

/// A page as the page's build leaves one: the entry page, and an asset named by its content.
pub const PAGE: web::page::Files = &[
    ("assets/app-1.js", b"one"),
    ("index.html", b"<!doctype html><div id=\"root\"></div>"),
];

/// The answer to a request: its status, its content type, and its body.
pub async fn ask(router: &Router, method: Method, path: &str) -> (StatusCode, String, Vec<u8>) {
    let request = Request::builder().method(method).uri(path).body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    let body = response.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, content_type, body)
}

/// The JSON a GET of the interface answers with, which must succeed.
pub async fn get_json(router: &Router, path: &str) -> serde_json::Value {
    let (status, content_type, body) = ask(router, Method::GET, path).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert_eq!(content_type, "application/json");
    serde_json::from_slice(&body).unwrap()
}

/// When the clock of the engine's loop starts: 2026-11-10, at midnight.
pub const START: u64 = 1_794_268_800_000;

/// The directory of the trial flow, `flow`, and its script, `script.toml`.
pub fn trial_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../service/tests/trial")
}

/// What the trial flow is compiled against: the driver's sources outside a work, the engine's as the owner answers,
/// and the acts `merge` and `start`.
pub(crate) fn trial_has(_: &Source) -> flow::Has {
    flow::Has {
        sources: BTreeSet::from([
            driver::DEPENDENCIES.to_string(),
            driver::START.to_string(),
            driver::RUNNING.to_string(),
            flow::ANSWER.to_string(),
        ]),
        acts: BTreeSet::from(["merge".to_string(), "start".to_string()]),
        ..Default::default()
    }
}

/// [`trial_has`], with the engine's source of the item's conversation too, by which the owner speaks to a line.
pub(crate) fn trial_has_with_messages(source: &Source) -> flow::Has {
    let mut has = trial_has(source);
    has.sources.insert(flow::CONVERSATION.to_string());
    has
}

/// A flow whose first cell is the act that starts a work, and whose second merges it: the files of the flow `placing`.
pub fn placing_flow() -> Source {
    let flow = r#"
        name = "placing"
        order = ["place", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let merge_act = flow::act_file("merge");
    let parts = [
        (merge_act.as_str(), "ends_work = true\n"),
        ("lines/main.toml", ""),
        ("blocks/place.toml", "shown = true\n"),
        ("blocks/merged.toml", "shown = true\n"),
        (
            "blocks/start.toml",
            "from = \"start\"\nwrites = { text = \"The owner started the work.\" }\n",
        ),
    ];
    let place = r#"
        title = "Place"
        kind = "engine"
        act = "start"
        watches = ["start"]
        outputs = ["place"]
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["place"]
        outputs = ["merged"]
    "#;
    let mut source = Source {
        flow: flow.to_string(),
        files: test_support::texts(&parts),
        ..Source::default()
    };
    for (id, text) in [("place", place), ("merge", merge)] {
        source.cells.insert(id.to_string(), text.to_string());
    }
    source
}

/// The interface over the engine's loop on the flow `placing`, with a store in a directory of its own.
pub fn running_placing() -> Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    running_flow(
        Box::new(store),
        dir,
        Scripted::new(trial_script()).carriers(&projects()),
        &placing_flow(),
    )
}

/// The interface over the engine's loop on the trial flow, with a store in a directory of its own.
pub struct Running {
    pub router: Router,
    _dir: tempfile::TempDir,
}

/// Starts the engine's loop on the trial flow with its script, and serves the interface over it.
pub fn running() -> Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    running_on(Box::new(store), dir)
}

/// Starts the engine's loop on the trial flow with its script over this store, kept in this directory, and serves
/// the interface over it. A loop that stops shows in the answers of the interface.
pub fn running_on(store: Box<dyn store::Storage + Send>, dir: tempfile::TempDir) -> Running {
    running_scripted(store, dir, trial_script())
}

/// The trial flow's script.
pub fn trial_script() -> service::Script {
    service::Script::read(&std::fs::read_to_string(trial_dir().join("script.toml")).unwrap()).unwrap()
}

/// Starts the engine's loop on the trial flow with this script over this store, kept in this directory, and serves
/// the interface over it.
pub fn running_scripted(
    store: Box<dyn store::Storage + Send>,
    dir: tempfile::TempDir,
    script: service::Script,
) -> Running {
    running_carried(store, dir, Scripted::new(script).carriers(&projects()))
}

/// Starts the engine's loop on the trial flow with these carriers over this store, kept in this directory, and serves
/// the interface over it.
pub fn running_carried(
    store: Box<dyn store::Storage + Send>,
    dir: tempfile::TempDir,
    carriers: service::Carriers,
) -> Running {
    running_flow(store, dir, carriers, &trial_flow())
}

/// A round of the trial script as the script says nothing of it: it hands in what its cell hands in by default, asking
/// for nothing and naming nothing as dealt with, so that an entry of the script that has the plan deal with nothing, and
/// be sent back, is none.
pub fn unscripted(round: &mut service::script::RoundScript) {
    round.asks = None;
    round.hands_in = None;
    round.dealt_with = None;
}

/// The trial flow's files.
pub fn trial_flow() -> Source {
    flow::read(&trial_dir().join("flow")).unwrap()
}

/// Starts the engine's loop on these files of the trial flow, as a test changed them, with these carriers over this
/// store, kept in this directory, and serves the interface over it.
pub fn running_flow(
    store: Box<dyn store::Storage + Send>,
    dir: tempfile::TempDir,
    carriers: service::Carriers,
    source: &Source,
) -> Running {
    running_flow_on_levels(store, dir, carriers, source, levels())
}

/// [`running_flow`], with these levels in place of [`levels`].
pub fn running_flow_on_levels(
    store: Box<dyn store::Storage + Send>,
    dir: tempfile::TempDir,
    carriers: service::Carriers,
    source: &Source,
    levels: service::Levels,
) -> Running {
    running_kept(store, dir, carriers, source, levels, web::items_cache::BOUND_MS).0
}

/// [`running_flow_on_levels`], with the items kept for this many milliseconds where something is under way, and with the
/// cache they are kept in, to see what it has worked out, and the loop's handle, to read the items through a cache of
/// another's.
pub fn running_kept(
    store: Box<dyn store::Storage + Send>,
    dir: tempfile::TempDir,
    carriers: service::Carriers,
    source: &Source,
    levels: service::Levels,
    bound: u64,
) -> (Running, Arc<web::items_cache::ItemsCache>, service::Handle) {
    let flow = flow::compile(source, &trial_has(&Source::default())).unwrap();
    running_compiled(store, dir, carriers, flow, levels, bound)
}

/// [`running_kept`], of a flow already compiled, which a test may have changed after its files were compiled.
pub fn running_compiled(
    store: Box<dyn store::Storage + Send>,
    dir: tempfile::TempDir,
    carriers: service::Carriers,
    flow: flow::Compiled,
    levels: service::Levels,
    bound: u64,
) -> (Running, Arc<web::items_cache::ItemsCache>, service::Handle) {
    running_compiled_flows(store, dir, carriers, vec![flow], levels, bound)
}

/// [`running_compiled`], of several flows already compiled, beside the flows `home` and `deliver`.
pub fn running_compiled_flows(
    store: Box<dyn store::Storage + Send>,
    dir: tempfile::TempDir,
    carriers: service::Carriers,
    flows: Vec<flow::Compiled>,
    levels: service::Levels,
    bound: u64,
) -> (Running, Arc<web::items_cache::ItemsCache>, service::Handle) {
    running_with_pages(store, dir, carriers, flows, (levels, bound), Some(web::pages()))
}

/// [`running_compiled_flows`], the engine keeping of each work that ended what `pages` works out of it for the pages:
/// with none, every read of the pages works it out of the work's records.
pub fn running_with_pages(
    store: Box<dyn store::Storage + Send>,
    dir: tempfile::TempDir,
    carriers: service::Carriers,
    flows: Vec<flow::Compiled>,
    (levels, bound): (service::Levels, u64),
    pages: Option<driver::PageOf>,
) -> (Running, Arc<web::items_cache::ItemsCache>, service::Handle) {
    let clock = Arc::new(TokioClock::new(work::Time(START)));
    let (service, inbox) = Service::open_with(
        store,
        flows
            .into_iter()
            .chain([repo_flows::home(), repo_flows::deliver()])
            .collect(),
        carriers,
        clock,
        driver::Launch::new("test", &["claude"]),
        pages,
    )
    .unwrap();
    let handle = service.handle();
    tokio::spawn(service.run(inbox));
    let flows = Flows::dirs(trial_dir().join("flow"), Box::new(trial_has));
    // The observations are read from the store's file, as the engine's program serves them.
    let standing = service::Standing::cell(levels.clone(), projects(), times());
    let observations = web::observations::router(handle.clone(), dir.path().join("store.sqlite"), standing);
    let cache = Arc::new(web::items_cache::ItemsCache::bounded(
        handle.clone(),
        levels.clone(),
        bound,
    ));
    // The talks and the overseer's messages are read from the store's file too, where the store has one.
    let file = dir.path().join("store.sqlite");
    let read = match file.exists() {
        true => (
            web::talks::Talks::open(&file).expect("the talks open"),
            web::overseer_messages::OverseerMessages::open(&file).expect("the overseer's messages open"),
        ),
        false => (
            web::talks::Talks::none(),
            web::overseer_messages::OverseerMessages::none(),
        ),
    };
    let running = Running {
        router: web::with_works_over(flows, cache.clone(), handle.clone(), levels, projects(), times(), read)
            .merge(observations),
        _dir: dir,
    };
    (running, cache, handle)
}

/// The levels an item is added at: `1` and `2`, the default, and `3`, above the highest an item may be at and the
/// highest one round may run at; and a title has 20 words at most.
pub fn levels() -> service::Levels {
    levels_with_rounds_highest("2")
}

/// [`levels`], with the highest level one round may run at at this level.
pub fn levels_with_rounds_highest(rounds_highest: &str) -> service::Levels {
    let levels = [("1", "Easy work"), ("2", "Ordinary work"), ("3", "Hard work")].map(|(name, desc)| service::Level {
        name: name.to_string(),
        desc: desc.to_string(),
    });
    service::Levels::new(levels, "2", Some("2"), Some(rounds_highest))
        .expect("the levels are made")
        .with_title_max(20)
}

/// What `wf-agents wait` goes by: a turn held 30 minutes, a wait of 15 minutes for a runner, and a measurement's wait of
/// an hour for its machine.
pub fn times() -> web::attention::Times {
    web::attention::Times {
        turn: 1_800_000,
        queued: 900_000,
        machine: 3_600_000,
    }
}

/// The projects an item is added to: `trial`, and `other`.
pub fn projects() -> service::Projects {
    service::Projects::new(["trial".to_string(), "other".to_string()])
}

/// The store with an account added for this program and taken, as the owner does: a driver of the tests that is opened
/// with a policy is opened on this where its rounds are to run with a program, the account in use being the one source
/// of the program of a round.
pub fn with_account_in_use(mut store: Store, program: &str) -> Store {
    use store::{AccountAct, AccountKind, AccountRecord, AccountTaker, Storage};
    let record = |what, kind, program: Option<&str>| AccountRecord {
        name: "in-use".to_string(),
        what,
        kind,
        program: program.map(str::to_string),
        at: work::Time(0),
        taker: AccountTaker::Owner,
        left_resets: None,
        left_ceiling: None,
    };
    for kept in [
        record(AccountAct::Added, Some(AccountKind::Token), Some(program)),
        record(AccountAct::Taken, None, None),
    ] {
        store.keep_account(&kept).expect("the account is kept");
    }
    store
}

/// This many slots of each of the projects an item is added to ([`projects`]), as a driver of the tests is opened with.
pub fn project_slots(slots: usize) -> std::collections::BTreeMap<String, usize> {
    (projects().names().iter())
        .map(|project| (project.clone(), slots))
        .collect()
}

/// The answer to a POST of this JSON, made as the owner's page makes it: its status, and its body as JSON, or null where it
/// has none.
pub async fn post(router: &Router, path: &str, body: &Value) -> (StatusCode, Value) {
    post_text(router, path, &body.to_string()).await
}

/// The answer to a POST of this JSON that names this actor ([`post_text_as`]).
pub async fn post_as(router: &Router, path: &str, body: &Value, actor: Option<&str>) -> (StatusCode, Value) {
    post_text_as(router, path, &body.to_string(), actor).await
}

/// The root of this project, as the owner's page lists the items: the item of the project nothing of the project depends
/// on, which is the item of the flow whose items stand at a root; none where the project has none.
async fn root_of(router: &Router, project: &str) -> Option<u64> {
    let items = get_json(router, "/api/v1/items").await;
    (items["items"].as_array().expect("the items are given").iter())
        .find(|item| item["project"] == project && item["mainDependent"].is_null())
        .map(|item| item["number"].as_u64().expect("the root has a number"))
}

/// Adds the root of this project, an item of the flow whose items stand at a root, and gives its number.
async fn add_root(router: &Router, project: &str) -> u64 {
    let root = json!({
        "title": "Home",
        "dependsOn": [],
        "project": project,
        "flow": "home",
        "writes": [],
        "root": true,
    });
    let (status, answer) = post(router, "/api/v1/items", &root).await;
    assert_eq!(status, StatusCode::OK, "the root of the project is added: {answer}");
    answer["item"].as_u64().expect("the root has a number")
}

/// The root of this project, added where the project has none: a test whose items depend on one another calls it first,
/// so that the first item added stands under a home of its own, as each after it does (see [`home`]), and no item stands
/// over the first one beside its own home: the root of a project that depended on the first item itself would come to
/// reach it through the items that depend on it, which the engine refuses.
pub async fn rooted(router: &Router, project: &str) -> u64 {
    match root_of(router, project).await {
        Some(root) => root,
        None => add_root(router, project).await,
    }
}

/// A home for items to stand under, added as the page adds it, of this project: its number. A project has one root, an
/// item of the flow whose items stand at a root, and the first home of a project is that root unless the test has
/// added it ([`rooted`]): it stands over the first item added, which is #2. Each later home is an item of its own, on
/// the flow that only delivers, under the root, so that the items of a test, which depend on one another, are no children
/// of one home.
pub async fn home(router: &Router, project: &str) -> u64 {
    let Some(root) = root_of(router, project).await else {
        return add_root(router, project).await;
    };
    let home = json!({
        "title": "Home",
        "dependsOn": [],
        "project": project,
        "flow": "deliver",
        "writes": [],
        "under": [root],
    });
    let (status, answer) = post(router, "/api/v1/items", &home).await;
    assert_eq!(status, StatusCode::OK, "the home of the item is added: {answer}");
    answer["item"].as_u64().expect("the home has a number")
}

/// The answer to the add of this item, as the page asks it. The item stands under a home ([`home`]) added first, so that
/// an item has the number of its home and one, and so has its work: the first item added is #2, its home being the root
/// of the project, #1, the second #4. A home is added whatever the answer to the item is, so that a refused item leaves
/// its home.
pub async fn add_item(router: &Router, item: &Value) -> (StatusCode, Value) {
    let project = match item.get("project").and_then(Value::as_str) {
        Some("other") => "other",
        _ => "trial",
    };
    let home = home(router, project).await;
    let mut placed = item.clone();
    placed["under"] = json!([home]);
    post(router, "/api/v1/items", &placed).await
}

/// Adds this item through a driver as the owner's page does, under a home added first as [`home`] adds it, the flow whose
/// items stand at a root (`repo_flows::home`) being one the driver must hold: the item has the number of its home and one, and
/// so has its work.
pub fn add_under_home(
    driver: &mut driver::Driver,
    at: work::Time,
    new: driver::NewItem,
) -> Result<
    (
        store::ItemNumber,
        store::WorkNumber,
        Vec<driver::Todo>,
        Vec<driver::Crowded>,
    ),
    driver::Failed,
> {
    let home = match driver.root_of(&new.project) {
        Some(root) => {
            let home = driver::NewItem {
                title: "Home".to_string(),
                level: new.level.clone(),
                default_level: new.default_level.clone(),
                project: new.project.clone(),
                flow: "deliver".to_string(),
                under: vec![root],
                ..driver::NewItem::default()
            };
            driver.add(at, home, &work::Actor::Owner)?.0
        }
        None => {
            let root = driver::NewItem {
                title: "Home".to_string(),
                level: new.level.clone(),
                default_level: new.default_level.clone(),
                project: new.project.clone(),
                flow: "home".to_string(),
                root: true,
                ..driver::NewItem::default()
            };
            driver.add(at, root, &work::Actor::Owner)?.0
        }
    };
    driver.add(
        at,
        driver::NewItem {
            under: vec![home],
            ..new
        },
        &work::Actor::Owner,
    )
}

/// The owner opens the work's item in the running scope through the driver at this time, as the page's opening does:
/// what is to be done then.
pub fn open_work(driver: &mut driver::Driver, at: work::Time, work: store::WorkNumber) -> Vec<driver::Todo> {
    let item = driver.work(work).expect("the driver has the work").head.item;
    driver
        .open_item(at, item, &work::Actor::Owner)
        .expect("the item is opened")
}

/// The items of a read of them that are no home: each item a test adds with [`add_item`] stands under a home of its own.
pub fn not_homes(read: &Value) -> Vec<&Value> {
    let items = read["items"].as_array().expect("the items are given");
    items.iter().filter(|item| item["title"] != "Home").collect()
}

/// The answer to a POST of this text: its status, and its body as JSON, or null where it has none.
pub async fn post_text(router: &Router, path: &str, body: &str) -> (StatusCode, Value) {
    post_text_as(router, path, body, Some("owner")).await
}

/// The answer to a POST of this JSON text that names this actor, as the page names `owner` and the command line names
/// `session:NAME`; none, a request that names nobody.
pub async fn post_text_as(router: &Router, path: &str, body: &str, actor: Option<&str>) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(actor) = actor {
        request = request.header("x-wf-actor", actor);
    }
    let request = request.body(Body::from(body.to_string())).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body).unwrap()
    };
    (status, json)
}

/// The answer to a GET that must be refused: its status and its words.
pub async fn refused(router: &Router, path: &str) -> (StatusCode, String) {
    let (status, content_type, body) = ask(router, Method::GET, path).await;
    assert_eq!(content_type, "application/json");
    let json: Value = serde_json::from_slice(&body).unwrap();
    (status, json["error"].as_str().unwrap().to_string())
}

/// Lets this many milliseconds of the paused clock pass, the loop and the carriers doing what falls in them.
pub async fn pass(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

/// The next event of a stream of server-sent events, past the comments that keep it open.
pub async fn next(body: &mut Body) -> String {
    loop {
        let frame = body.frame().await.unwrap().unwrap();
        let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
        if !text.starts_with(':') {
            return text;
        }
    }
}

/// The trial item, standing under its home, added at the start and opened a second later: by 5.5 seconds its plan's
/// run has had three returns sent back, each a second and a half, and reached its limit of returns, and the work waits
/// for the owner to let it go on (call 2). It is #2 under the root of the project, #1, as the first item of a test is, and
/// #3 where the test added the root first ([`rooted`]).
pub async fn greeted(router: &Router) {
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    let (status, answer) = add_item(router, &item).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let work = answer["work"].as_u64().expect("the item has a work");
    assert_eq!(answer["item"], answer["work"]);
    pass(1000).await;
    let (status, body) = post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": work })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    pass(5000).await;
}
