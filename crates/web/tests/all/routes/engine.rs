//! `GET /api/v1/engine` and `POST /api/v1/engine/acts`: the slots of each project, the running scope, which the owner
//! opens and closes, whether the sessions of works that wait are kept warm, which the owner switches; and a work that
//! waits for a slot says so.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::routes::{
    START, add_item, add_under_home, get_json, pass, post, post_text, running, running_scripted, trial_script,
};

/// An item of the trial flow.
pub(crate) fn item(title: &str) -> Value {
    json!({
        "title": title,
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    })
}

/// The owner opens the item in the running scope, or every project's root where none is named.
pub(crate) async fn open(router: &axum::Router, item: Option<u64>) {
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": item })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
}

/// Adds an item of the trial flow under a home, its item and its work being this by number, and has the owner open it
/// in the running scope.
pub(crate) async fn add_let_on(router: &axum::Router, title: &str, work: u64) {
    assert_eq!(add_item(router, &item(title)).await.0, StatusCode::OK);
    open(router, Some(work)).await;
}

// The engine says the slots of each project, each with how many are taken, and the running scope: a work added stands
// outside it and takes no slot; its item opened, it takes one of its own project's, and none of another's. Fails where
// the slots are said as one number for every project, a work's round is counted against a project not its own, or the
// scope is not said as it stands.
#[tokio::test(start_paused = true)]
async fn the_engine_says_the_slots_of_each_project_and_the_items_open_in_the_running_scope() {
    let running = running();
    let router = &running.router;
    let slots = |trial: u64| {
        json!([
            { "project": "other", "slots": 2, "taken": 0 },
            { "project": "trial", "slots": 2, "taken": trial },
        ])
    };
    assert_eq!(
        get_json(router, "/api/v1/engine").await,
        json!({
            "running": { "program": "test", "since": START },
            "itemsInFlight": 0,
            "slots": slots(0),
            "scope": { "open": [], "whole": false },
            "keepWarm": true,
            "architectAnswers": false,
            "stopping": null,
        })
    );
    assert_eq!(add_item(router, &item("First")).await.0, StatusCode::OK);
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(
        engine["slots"],
        slots(0),
        "a work outside the scope takes no slot: {engine}"
    );
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"],
        json!({ "kind": "outOfScope", "at": "plan", "ran": false })
    );
    open(router, Some(2)).await;
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["itemsInFlight"], 1);
    assert_eq!(
        engine["slots"],
        slots(1),
        "a work whose item is opened goes on, in a slot of its project: {engine}"
    );
    assert_eq!(engine["scope"], json!({ "open": [2], "whole": false }), "{engine}");
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"]["kind"],
        "round"
    );
}

// Opened as a whole, the scope holds the root of every project, and everything runs; closed as a whole, the round under
// way ends and the next is held, the cell to be given it again, and the work gives back its slot; opened again, the cell
// runs. Fails where closing every item leaves one open, a work closed out begins another round, or its cell is shown as
// anything but one whose round is to be given again.
#[tokio::test(start_paused = true)]
async fn the_owner_opens_every_project_and_closes_every_item_and_the_works_stop_after_their_round() {
    let running = running();
    let router = &running.router;
    assert_eq!(add_item(router, &item("First")).await.0, StatusCode::OK);
    open(router, None).await;
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["scope"], json!({ "open": [1], "whole": true }), "{engine}");
    assert_eq!(engine["itemsInFlight"], 1);
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"]["kind"],
        "round"
    );
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "close" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["scope"], json!({ "open": [], "whole": false }), "{engine}");
    assert_eq!(engine["itemsInFlight"], 1, "the last round is still running");
    // The round under way ends, sent back, and the next is held while the item is out of the scope.
    pass(2000).await;
    let now = get_json(router, "/api/v1/works/2").await["summary"]["now"].clone();
    assert_eq!(now, json!({ "kind": "outOfScope", "at": "plan", "ran": true }), "{now}");
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["itemsInFlight"], 0, "the last round ended");
    let taken = &engine["slots"][1]["taken"];
    assert_eq!(taken, 0, "the work stopped gives back its slot");
    // The cell whose round the close holds back is one whose round is given again, as one whose round failed is; opened
    // again, it is given the round, and runs.
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(
        page["summary"]["cells"][0],
        json!({ "cell": "plan", "state": "failed", "finished": 0, "record": null, "open": 1 })
    );
    open(router, None).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(page["summary"]["cells"][0]["state"], "running");
}

#[tokio::test(start_paused = true)]
async fn a_work_that_waits_for_a_slot_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let store = store::Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    script.slots = Some(1);
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    add_let_on(router, "Second", 4).await;
    assert_eq!(
        get_json(router, "/api/v1/works/4").await["summary"]["now"],
        json!({ "kind": "waits", "at": "plan", "on": [{ "kind": "slot" }] })
    );
}

/// Switches whether the sessions of works that wait are kept warm, and gives what the engine says of it after.
async fn switch(router: &axum::Router, on: bool) -> Value {
    let act = json!({ "kind": "keepWarm", "on": on });
    assert_eq!(
        post(router, "/api/v1/engine/acts", &act).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    get_json(router, "/api/v1/engine").await["keepWarm"].clone()
}

#[tokio::test(start_paused = true)]
async fn the_sessions_of_works_that_wait_are_kept_warm_until_the_owner_switches_it_off() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/engine").await["keepWarm"],
        json!(true),
        "kept warm until the owner switches it off"
    );
    assert_eq!(switch(router, false).await, json!(false));
    // Switched as it stands, it stands; switched on again, the engine keeps them warm again.
    assert_eq!(switch(router, false).await, json!(false));
    assert_eq!(switch(router, true).await, json!(true));
}

/// Switches whether the architects answer the questions put to the owner, and gives what the engine says of it after.
async fn answering(router: &axum::Router, on: bool) -> Value {
    let act = json!({ "kind": "architectAnswers", "on": on });
    assert_eq!(
        post(router, "/api/v1/engine/acts", &act).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    get_json(router, "/api/v1/engine").await["architectAnswers"].clone()
}

// The architects answer the questions put to the owner only once the owner switches it on, and the engine says how the
// switch stands. Fails where it stands on before it is switched, or a switch is not taken or read back.
#[tokio::test(start_paused = true)]
async fn the_architects_answer_no_questions_until_the_owner_switches_it_on() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/engine").await["architectAnswers"],
        json!(false),
        "off until the owner switches it on"
    );
    assert_eq!(answering(router, true).await, json!(true));
    assert_eq!(
        answering(router, true).await,
        json!(true),
        "switched as it stands, it stands"
    );
    assert_eq!(answering(router, false).await, json!(false));
}

#[tokio::test(start_paused = true)]
async fn an_act_on_the_engine_that_cannot_be_read_is_refused() {
    let running = running();
    let (status, json) = post_text(&running.router, "/api/v1/engine/acts", r#"{ "kind": "stop" }"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        json["error"].as_str().unwrap().starts_with("The act cannot be read: "),
        "{json}"
    );
}

// Started on a work going on, the engine closes the running scope it had: the engine says so, and the work, once the
// round it handed out again ends, stands outside the scope and says so in what it does now; the owner opens its item
// again and it goes on. Fails where the start keeps the scope, or the work begins a round before its item is opened.
#[tokio::test(start_paused = true)]
async fn started_on_a_work_going_on_the_engine_closes_the_scope_and_the_work_waits_until_the_owner_opens_it() {
    // A store with a work whose item is open, its round under way when the engine before stopped.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    {
        let flow = flow::compile(
            &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
            &crate::routes::trial_has(&flow::Source::default()),
        )
        .unwrap();
        let store = store::Store::open(&path).unwrap();
        let (mut driver, _) = driver::Driver::open(
            Box::new(store),
            vec![flow, repo_flows::home(), repo_flows::deliver()],
            crate::routes::project_slots(2),
            None,
            driver::ToolWords::default(),
            work::Time(START),
            driver::Launch::new("test", &["claude"]),
        )
        .unwrap();
        let new = driver::NewItem {
            title: "First".to_string(),
            level: Some("2".to_string()),
            default_level: "2".to_string(),
            project: "trial".to_string(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
            flow: "trial".to_string(),
            writes: vec![driver::FirstWrite {
                block: decide::BlockId("request".to_string()),
                content: "Please.".to_string(),
                value: None,
            }],
            follow: false,
            under: Vec::new(),
            root: false,
        };
        let (item, _, _, _) = add_under_home(&mut driver, work::Time(START), new).unwrap();
        (driver.open_item(work::Time(START), item, &work::Actor::Owner)).unwrap();
    }
    let running = crate::routes::running_on(Box::new(store::Store::open(&path).unwrap()), dir);
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/engine").await["scope"],
        json!({ "open": [], "whole": false })
    );
    // The round handed out again ends, sent back, and the next is held.
    pass(2000).await;
    let work = &get_json(router, "/api/v1/items").await["items"][1]["work"];
    assert_eq!(
        work["now"],
        json!({ "kind": "outOfScope", "at": "plan", "ran": true }),
        "{work}"
    );
    open(router, Some(2)).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"]["kind"],
        "round"
    );
}

// The engine says which program it runs and since when, as the launch it kept says them, which `wf-agents list` reads
// and says. Fails where the engine leaves the program out, or says the time of another event than the launch.
#[tokio::test(start_paused = true)]
async fn the_engine_says_the_program_it_runs_and_since_when() {
    let running = running();
    let engine = get_json(&running.router, "/api/v1/engine").await;
    assert_eq!(
        engine["running"],
        json!({ "program": "test", "since": START }),
        "{engine}"
    );
    // Later time does not move it: it is the start of the launch, not the time of the answer.
    tokio::time::advance(std::time::Duration::from_secs(90)).await;
    let engine = get_json(&running.router, "/api/v1/engine").await;
    assert_eq!(engine["running"]["since"], START, "{engine}");
}

// The program says the commit it was built from on a route of its own, beside the interface that has a catch-all for
// every other path under `/api/`: installing a new build reads it to see that the engine that answers is the program it
// installed. Fails where the catch-all hides the route, or the commit is not the one the binary gave.
#[tokio::test(start_paused = true)]
async fn the_engine_says_the_commit_its_program_was_built_from() {
    let running = running();
    let router = running.router.clone().merge(web::build::router("0123abc"));
    assert_eq!(
        get_json(&router, "/api/v1/engine/build").await,
        json!({ "commit": "0123abc" })
    );
    let (status, _, _) = crate::routes::ask(&running.router, axum::http::Method::GET, "/api/v1/engine/build").await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "an engine that serves no such route says so"
    );
}
