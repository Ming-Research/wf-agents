//! `GET /api/v1/engine` and `POST /api/v1/engine/acts`: the slots of each project, the works paused together, by the owner's
//! Pause all or by the engine as it starts with works going on, which Start all lets on, and whether the sessions of
//! works that wait are kept warm, which the owner switches; and a work that waits for a slot says so.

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

/// Adds an item of the trial flow under a home, its work being this by number, and has the owner let its work on.
pub(crate) async fn add_let_on(router: &axum::Router, title: &str, work: u64) {
    assert_eq!(add_item(router, &item(title)).await.0, StatusCode::OK);
    assert_eq!(
        post(
            router,
            &format!("/api/v1/works/{work}/acts"),
            &json!({ "kind": "resume" })
        )
        .await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
}

// The engine says the slots of each project, each with how many are taken: a work let on takes one of its own project's,
// and none of another's. Fails where the slots are said as one number for every project, or a work's round is counted
// against a project not its own.
#[tokio::test(start_paused = true)]
async fn the_engine_says_the_slots_of_each_project_and_how_many_works_go_on_and_stand_paused_together() {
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
            "slots": slots(0),
            "going": 0,
            "pausedTogether": { "byOwner": 0, "byEngine": 0, "since": null },
            "keepWarm": true,
            "architectAnswers": false,
            "stopping": null,
        })
    );
    assert_eq!(add_item(router, &item("First")).await.0, StatusCode::OK);
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["slots"], slots(0), "a work added paused takes no slot: {engine}");
    assert_eq!(engine["going"], 0, "a work added paused is not going on: {engine}");
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(
        engine["slots"],
        slots(1),
        "a work let on goes on, in a slot of its project: {engine}"
    );
    assert_eq!(engine["going"], 1, "{engine}");
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"]["kind"],
        "round"
    );
}

#[tokio::test(start_paused = true)]
async fn pause_all_pauses_each_work_going_on_and_holds_no_work_added_after_it_and_start_all_lets_them_on() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "pause" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["going"], 0, "{engine}");
    assert_eq!(engine["pausedTogether"]["byOwner"], 1, "{engine}");
    assert_eq!(engine["pausedTogether"]["byEngine"], 0, "{engine}");
    assert!(engine["pausedTogether"]["since"].as_u64() >= Some(START), "{engine}");
    let summary = get_json(router, "/api/v1/works/2").await["summary"].clone();
    assert_eq!(summary["paused"], "owner", "{summary}");
    assert_eq!(summary["batch"], 1, "{summary}");
    // The round under way ends, sent back, and the next is held by the work's own pause.
    pass(2000).await;
    let now = get_json(router, "/api/v1/works/2").await["summary"]["now"].clone();
    assert_eq!(now["kind"], "paused", "{now}");
    assert_eq!(now["by"], "owner", "{now}");
    assert!(now["why"].as_str().is_some_and(|why| why.contains("batch 1")), "{now}");
    // The owner's own pause is the owner's to lift, and no wait of the installation's: it waits on the owner for nothing.
    assert_eq!(get_json(router, "/api/v1/items").await["waits"], json!([]));
    // A work added after it is no work paused together: let on, it goes on.
    add_let_on(router, "Second", 4).await;
    assert_eq!(
        get_json(router, "/api/v1/works/4").await["summary"]["now"]["kind"],
        "round"
    );
    assert_eq!(get_json(router, "/api/v1/engine").await["going"], 1);
    pass(1000).await;
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let engine = get_json(router, "/api/v1/engine").await;
    assert_eq!(engine["pausedTogether"]["byOwner"], 0, "{engine}");
    assert_eq!(engine["pausedTogether"]["since"], Value::Null, "{engine}");
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"]["kind"],
        "round"
    );
}

// A work paused together with the others by Pause all is no item to let on for whoever plans: it stands among the works
// that go on, as it did while one pause held them all, and one added paused is the only candidate. Fails where a pause
// in a batch reads as the owner's pause of the work.
#[tokio::test(start_paused = true)]
async fn the_works_paused_together_are_no_candidates_to_let_on_and_a_work_added_paused_is() {
    let running = running();
    let router = &running.router;
    add_let_on(router, "First", 2).await;
    assert_eq!(add_item(router, &item("Second")).await.0, StatusCode::OK);
    let candidates = |answer: &Value| -> Vec<Value> {
        (answer["rows"].as_array().unwrap().iter())
            .map(|row| row["row"]["item"].clone())
            .collect()
    };
    assert_eq!(
        candidates(&get_json(router, "/api/v1/plan/candidates").await),
        vec![json!(4)]
    );
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "pause" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(get_json(router, "/api/v1/engine").await["pausedTogether"]["byOwner"], 1);
    assert_eq!(
        candidates(&get_json(router, "/api/v1/plan/candidates").await),
        vec![json!(4)],
        "the work paused together is no candidate"
    );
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

#[tokio::test(start_paused = true)]
async fn started_on_a_work_going_on_the_engine_pauses_it_and_says_so_until_the_owner_lets_it_on() {
    // A store with a work let on, its round under way when the engine before stopped.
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
            why: None,
            waits_for: Vec::new(),
            follow: false,
            under: Vec::new(),
            root: false,
            waits_on_owner: false,
        };
        let (_, work, _, _) = add_under_home(&mut driver, work::Time(START), new).unwrap();
        driver
            .happened(work::Time(START), work, engine::Event::Resumed)
            .unwrap();
    }
    let running = crate::routes::running_on(Box::new(store::Store::open(&path).unwrap()), dir);
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/engine").await["pausedTogether"],
        json!({ "byOwner": 0, "byEngine": 1, "since": START })
    );
    let attention = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        attention["lines"][0],
        json!({ "kind": "together", "since": START, "byOwner": 0, "byEngine": 1 }),
        "{attention}"
    );
    // The round handed out again ends, sent back, and the next is held.
    pass(2000).await;
    // Held by its own pause alone, the work says so in what it does now and waits on the owner for nothing: the batch
    // is one thing, counted and lifted where it is set and not work by work.
    let work = &get_json(router, "/api/v1/items").await["items"][1]["work"];
    assert_eq!(work["now"]["kind"], "paused", "{work}");
    assert_eq!(work["now"]["by"], "engine", "{work}");
    assert_eq!(work["now"]["ran"], true, "{work}");
    assert_eq!(work["batch"], 1, "{work}");
    // What the pause holds back is the round the engine sent back, which the cell says as one to be given again.
    assert_eq!(work["cells"][0]["state"], "failed", "{work}");
    assert_eq!(work["waits"], json!([]), "{work}");
    // The installation waits for the owner for it, once however many works it holds, and says so beside the works' own
    // waits, since when, and what ends it.
    let items = get_json(router, "/api/v1/items").await;
    let installation = items["waits"].as_array().unwrap();
    assert_eq!(installation.len(), 1, "{items}");
    assert_eq!(installation[0]["key"], "batch", "{items}");
    assert_eq!(installation[0]["since"], json!(START), "{items}");
    assert_eq!(installation[0]["ends"], json!({ "kind": "resume" }), "{items}");
    assert!(
        installation[0]["why"].as_str().is_some_and(|why| !why.is_empty()),
        "{items}"
    );
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(
        get_json(router, "/api/v1/engine").await["pausedTogether"]["byEngine"],
        0
    );
    // Let on, nothing of it is left to wait for.
    assert_eq!(get_json(router, "/api/v1/items").await["waits"], json!([]));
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
