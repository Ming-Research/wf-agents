//! `POST /api/v1/settings` over the engine's loop, for the slots of each project: a change of a project's slots made on
//! the page is written into the file and taken by the engine at once, for that project alone. Slots added go to the
//! project's works that wait for one; with fewer, no round under way is stopped, and the engine says more are taken
//! than the project has; whoever listens is told, and the page shows the slots beside the project as the file gives
//! them, with none beside them.

use std::sync::Arc;

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};
use service::{Changed, Handle, Scripted, Service, TokioClock};
use store::Store;
use web::Flows;
use web::settings::Install;

use crate::routes::engine::add_let_on;
use crate::routes::{
    START, deliver_flow, get_json, home_flow, levels, post, projects, trial_dir, trial_flow, trial_has, trial_script,
};

/// The route of the settings.
const PATH: &str = "/api/v1/settings";

/// The settings' file as the engine starts on it: one slot of each of the two projects of the tests' items.
const FILE: &str = "[agents]\ncommand = \"claude\"\n\n\
                    [projects.trial]\nrepo = \"/repos/trial\"\nmain = \"main\"\nslots = 1\n\n\
                    [projects.other]\nrepo = \"/repos/other\"\nmain = \"main\"\nslots = 1\n";

/// The stand-in for the engine's reading of the settings: the file's tables as they are, refused where a project gives
/// no slot.
fn read(text: &str) -> Result<Value, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let json = serde_json::to_value(&table).map_err(|e| e.to_string())?;
    for (project, table) in json["projects"].as_object().ok_or("projects: no table")? {
        if !table["slots"].as_u64().is_some_and(|slots| slots > 0) {
            return Err(format!("projects.{project}.slots: missing or 0"));
        }
    }
    Ok(json)
}

/// The interface over the engine's loop on the trial flow, started with the one slot of each project [`FILE`] gives, and
/// the routes of the settings over that file; with the way to the loop and the directory the store and the file are in.
fn serving() -> (Router, Handle, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    script.slots = Some(1);
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let clock = Arc::new(TokioClock::new(work::Time(START)));
    let carriers = Scripted::new(script).carriers(&projects());
    let (service, inbox) = Service::open(
        Box::new(store),
        vec![flow, home_flow(), deliver_flow()],
        carriers,
        clock,
        driver::Launch::new("test", "claude"),
    )
    .unwrap();
    let handle = service.handle();
    tokio::spawn(service.run(inbox));
    let file = dir.path().join("install.toml");
    std::fs::write(&file, FILE).unwrap();
    let install = Install {
        file,
        read: Box::new(read),
        running: read(FILE).unwrap(),
        declarations: Box::new(Default::default),
        git: Box::new(|_, _| Err("git is not used here".to_string())),
        programs: Vec::new(),
    };
    let flows = Flows::dirs(trial_dir().join("flow"), Box::new(trial_has));
    let router = web::with_works(
        flows,
        handle.clone(),
        levels(),
        projects(),
        crate::routes::times(),
        (
            web::talks::Talks::none(),
            web::overseer_messages::OverseerMessages::none(),
        ),
    )
    .merge(web::settings::router(install, handle.clone()));
    (router, handle, dir)
}

/// The owner sets the slots of the project on the page, against the file as the page reads it now; gives the answer.
async fn set_slots(router: &Router, project: &str, slots: u64) -> (StatusCode, Value) {
    let base = get_json(router, PATH).await["base"].clone();
    let key = format!("projects.{project}.slots");
    let change = json!({ "base": base, "set": [{ "key": key, "value": slots }] });
    post(router, PATH, &change).await
}

/// The slots of the project as the page shows them beside the project: as the file writes them, and what the engine
/// runs with beside them.
async fn shown(router: &Router, project: &str) -> (Value, Value) {
    let page = get_json(router, PATH).await;
    let own = (page["projects"].as_array().expect("the projects"))
        .iter()
        .find(|shown| shown["name"] == project)
        .expect("the project")
        .clone();
    let table = (own["tables"].as_array().expect("its tables"))
        .iter()
        .find(|table| table["name"] == format!("projects.{project}"))
        .expect("the project's own table")
        .clone();
    let slots = (table["keys"].as_array().expect("its keys"))
        .iter()
        .find(|key| key["key"] == "slots")
        .expect("the slots")
        .clone();
    (slots["written"].clone(), slots["running"].clone())
}

/// What the engine says of the project's slots: how many it has, and how many are taken.
async fn engine(router: &Router, project: &str) -> (Value, Value) {
    let engine = get_json(router, "/api/v1/engine").await;
    let slots = (engine["slots"].as_array().expect("the slots of each project"))
        .iter()
        .find(|slots| slots["project"] == project)
        .expect("the project's slots")
        .clone();
    (slots["slots"].clone(), slots["taken"].clone())
}

/// What each of these works does now, by its kind.
async fn now(router: &Router, works: &[u64]) -> Vec<Value> {
    let mut kinds = Vec::new();
    for work in works {
        kinds.push(get_json(router, &format!("/api/v1/works/{work}")).await["summary"]["now"]["kind"].clone());
    }
    kinds
}

#[tokio::test(start_paused = true)]
async fn the_slots_set_on_the_page_are_written_and_taken_by_the_engine_at_once() {
    let (router, handle, dir) = serving();
    let router = &router;
    // Each item stands under a home of its own, which is the work before it: the items are the works 2, 4 and 6.
    for (title, work) in [("First", 2), ("Second", 4), ("Third", 6)] {
        add_let_on(router, title, work).await;
    }
    assert_eq!(engine(router, "trial").await, (json!(1), json!(1)));
    assert_eq!(now(router, &[2, 4, 6]).await, ["round", "waits", "waits"]);
    // Three slots of the project: the file holds them, and the two works that waited for one go on at once; the other
    // project's slots stay as they were.
    assert_eq!(
        set_slots(router, "trial", 3).await,
        (
            StatusCode::OK,
            json!({ "said": "projects.trial.slots = 3 instead of 1", "committed": false })
        )
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("install.toml")).unwrap(),
        FILE.replacen("slots = 1", "slots = 3", 1)
    );
    assert_eq!(engine(router, "trial").await, (json!(3), json!(3)));
    assert_eq!(engine(router, "other").await, (json!(1), json!(0)));
    assert_eq!(now(router, &[2, 4, 6]).await, ["round", "round", "round"]);
    assert_eq!(shown(router, "trial").await, (json!("3"), Value::Null));
    // One slot: no round under way is stopped, the engine says three are taken of one, and whoever listens is told,
    // though no work changed.
    let mut changes = handle.changes();
    assert_eq!(set_slots(router, "trial", 1).await.0, StatusCode::OK);
    assert_eq!(engine(router, "trial").await, (json!(1), json!(3)));
    assert_eq!(now(router, &[2, 4, 6]).await, ["round", "round", "round"]);
    let notices: Vec<Changed> = std::iter::from_fn(|| changes.try_recv().ok()).collect();
    let nothing = Changed {
        works: Vec::new(),
        items: false,
        copies: false,
        accounts: false,
        observations: false,
        going: false,
        nightly: false,
        main: false,
    };
    assert_eq!(notices, [nothing]);
    assert_eq!(shown(router, "trial").await, (json!("1"), Value::Null));
}

// A change of one project's slots on the page gives that project's works the slots, and no other project's: with the
// tests' project's one slot taken and its second work waiting, slots added to the other project leave the work waiting,
// and a slot added to its own project lets it on at once. Fails where the slots set of one project are taken as every
// project's, or as another's.
#[tokio::test(start_paused = true)]
async fn the_slots_set_of_one_project_on_the_page_are_that_projects_alone() {
    let (router, _handle, _dir) = serving();
    let router = &router;
    add_let_on(router, "First", 2).await;
    add_let_on(router, "Second", 4).await;
    assert_eq!(now(router, &[2, 4]).await, ["round", "waits"]);
    assert_eq!(set_slots(router, "other", 3).await.0, StatusCode::OK);
    assert_eq!(engine(router, "other").await, (json!(3), json!(0)));
    assert_eq!(engine(router, "trial").await, (json!(1), json!(1)));
    assert_eq!(now(router, &[2, 4]).await, ["round", "waits"]);
    assert_eq!(set_slots(router, "trial", 2).await.0, StatusCode::OK);
    assert_eq!(engine(router, "trial").await, (json!(2), json!(2)));
    assert_eq!(now(router, &[2, 4]).await, ["round", "round"]);
    assert_eq!(shown(router, "other").await, (json!("3"), Value::Null));
}

// The slots the owner sets on the page are the slots the System view counts the works against: over a span the most
// slots there were in it, of every project together, over a span that begins after the last change the number then,
// and the engine's record of them reaches back to when it started, so that neither says they were kept in part.
// Reference: the setting sequence below (one of each project at the start, three of `trial` a second after, one again a
// minute after), read as "the most the slots were set to while the span lasted" (the span's own definition in the
// owner's page: slots there were, most of them), the slots of every project added up at each time.
#[tokio::test(start_paused = true)]
async fn the_slots_set_on_the_page_are_the_slots_the_system_view_counts_the_works_against() {
    let (router, _handle, _dir) = serving();
    let router = &router;
    add_let_on(router, "First", 2).await;
    add_let_on(router, "Second", 4).await;
    crate::routes::pass(1_000).await;
    assert_eq!(set_slots(router, "trial", 3).await.0, StatusCode::OK);
    crate::routes::pass(60_000).await;
    assert_eq!(set_slots(router, "trial", 1).await.0, StatusCode::OK);
    crate::routes::pass(60_000).await;
    let over_all = get_json(router, "/api/v1/system").await;
    let occupancy = &over_all["waited"]["occupancy"];
    assert_eq!(
        occupancy["slots"], 4,
        "the most the slots were over the span: {occupancy}"
    );
    assert_eq!(
        occupancy["recorded"], true,
        "the engine kept the slots from its start: {occupancy}"
    );
    let after = START + 90_000;
    let later = get_json(router, &format!("/api/v1/system?weeks={after}")).await;
    let occupancy = &later["waited"]["occupancy"];
    assert_eq!(
        occupancy["slots"], 2,
        "a span that begins after the last change has the slots then: {occupancy}"
    );
    assert_eq!(occupancy["recorded"], true, "{occupancy}");
    let before = START - 1_000;
    let earlier = get_json(router, &format!("/api/v1/system?weeks={before}")).await;
    assert_eq!(
        earlier["waited"]["occupancy"]["recorded"], false,
        "a span that begins before the engine kept any says it did not keep them all through it: {earlier}"
    );
    assert_eq!(earlier["waited"]["occupancy"]["slots"], 4, "{earlier}");
}
