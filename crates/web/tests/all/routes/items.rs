//! `GET /api/v1/items` and `POST /api/v1/items`: the items with their works, and adding one.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use service::Scripted;
use store::Store;

use crate::routes::{
    START, add_item, ask, edit, get_json, greeted, not_homes, pass, post, post_text, rooted, running,
    running_flow_on_levels, trial_flow, trial_script,
};

#[tokio::test(start_paused = true)]
async fn the_items_are_given_each_with_its_work_in_brief() {
    let running = running();
    greeted(&running.router).await;
    let summary = get_json(&running.router, "/api/v1/works/2").await["summary"].clone();
    assert_eq!(summary["now"]["kind"], "waits");
    let read = get_json(&running.router, "/api/v1/items").await;
    // Read with no cursor, it gives every item, says so, and says when the page is to read again.
    assert_eq!(read["full"], json!(true));
    assert_eq!(read["againAfterMs"], json!(web::items_cache::BOUND_MS));
    assert!(
        read["cursor"].as_str().is_some_and(|cursor| cursor.contains('.')),
        "{read}"
    );
    // The item, #2, stands under its home, #1, which is the only item that depends on it: its main dependent.
    assert_eq!(read["outage"], Value::Null);
    assert_eq!(read["items"].as_array().unwrap().len(), 2);
    assert_eq!(read["items"][0]["title"], "Home");
    assert_eq!(read["items"][0]["dependsOn"], json!([2]));
    assert_eq!(
        read["items"][1],
        json!({
            "number": 2,
            "title": "Greet the user",
            "level": "2",
            "project": "trial",
            "added": START,
            "dependsOn": [],
            "mainDependent": 1,
            "tags": [],
            // What it was as it was added and each change made to it are its record's, which its work's own route
            // reads a page at a time: the list of items does not carry them.
            "work": summary,
        })
    );
}

#[tokio::test(start_paused = true)]
async fn an_item_is_added_out_of_the_running_scope_with_what_it_depends_on() {
    let running = running();
    let router = &running.router;
    let item = |title: &str, on: Value| {
        json!({
            "title": title,
            "dependsOn": on,
            "project": "trial",
            "flow": "trial",
            "writes": [{ "block": "request", "content": "Please.", "value": null }],
        })
    };
    // The root of the project is #1, the first item #3 under its home, #2, and the second #5 under #4.
    rooted(router, "trial").await;
    assert_eq!(
        add_item(router, &item("First", json!([]))).await,
        (StatusCode::OK, json!({ "item": 3, "work": 3 }))
    );
    assert_eq!(
        add_item(router, &item("Second", json!([3]))).await,
        (StatusCode::OK, json!({ "item": 5, "work": 5 }))
    );
    let items = get_json(router, "/api/v1/items").await;
    let (first, second) = (&items["items"][2], &items["items"][4]);
    assert_eq!(second["dependsOn"], json!([3]));
    // The first dependency on an item is its main one: the first's is its home's, made before the second's. An item
    // nothing but its home depends on has that home for its main one.
    assert_eq!(first["mainDependent"], json!(2));
    assert_eq!(second["mainDependent"], json!(4));
    // An item is added with no pause: it runs as the running scope and the holds over it let it, and none lets it.
    assert_eq!(second["work"]["paused"], Value::Null);
    // A precondition only the items it depends on make hold holds the work before its cell whether or not it runs,
    // and says which of them have not merged.
    assert_eq!(
        second["work"]["now"],
        json!({
            "kind": "waits",
            "at": "plan",
            "on": [{ "kind": "items", "items": [3] }],
        })
    );
    assert_eq!(
        first["work"]["now"],
        json!({ "kind": "outOfScope", "at": "plan", "ran": false })
    );
}

#[tokio::test(start_paused = true)]
async fn an_item_is_added_at_the_level_it_asks_for_or_at_the_default_and_never_above_the_highest() {
    let running = running();
    let router = &running.router;
    let item = |level: Value| json!({ "title": "Greet", "level": level, "dependsOn": [], "project": "trial", "flow": "trial", "writes": [] });
    assert_eq!(add_item(router, &item(json!("1"))).await.0, StatusCode::OK);
    assert_eq!(add_item(router, &item(Value::Null)).await.0, StatusCode::OK);
    let unprocessable = StatusCode::UNPROCESSABLE_ENTITY;
    let error = |words: &str| json!({ "error": words });
    assert_eq!(
        add_item(router, &item(json!("3"))).await,
        (
            unprocessable,
            error("The item's level: 3 is above 2, the highest level an item may be at (items.highest_level).")
        )
    );
    assert_eq!(
        add_item(router, &item(json!("9"))).await,
        (
            unprocessable,
            error("The item's level: 9 is no level: the levels are 1, 2, 3 (agents.levels).")
        )
    );
    let items = get_json(router, "/api/v1/items").await;
    let levels: Vec<&Value> = not_homes(&items).into_iter().map(|i| &i["level"]).collect();
    assert_eq!(levels, [&json!("1"), &json!("2")]);
    // The second was added with a home, #3, before it: it is #4, and so is its work.
    assert_eq!(get_json(router, "/api/v1/works/4").await["level"], json!("2"));
}

// The levels route was deleted with nothing reading it: the server that has the items answers it as it answers any path
// it has none of, and the page's probe is the projects route, which it does answer.
#[tokio::test(start_paused = true)]
async fn the_server_that_has_the_items_has_no_levels_route() {
    let running = running();
    let router = &running.router;
    for method in [Method::HEAD, Method::GET] {
        let (status, _, _) = ask(router, method.clone(), "/api/v1/levels").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method}");
        let (status, _, _) = ask(router, method.clone(), "/api/v1/projects").await;
        assert_eq!(status, StatusCode::OK, "{method}");
    }
}

// An item is added to one of the projects the installation names, which the page reads, and keeps it; it may depend on
// an item of another project. One added to a project the installation does not name is refused, and one that names no
// project cannot be read.
#[tokio::test(start_paused = true)]
async fn an_item_is_added_to_a_project_the_installation_names_and_may_depend_on_one_of_another() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/projects").await,
        json!({ "names": ["other", "trial"] })
    );
    // The page tells the server that has the items from one of the flows alone by a head request for them.
    let (status, _, body) = ask(router, Method::HEAD, "/api/v1/projects").await;
    assert_eq!((status, body.len()), (StatusCode::OK, 0));
    let item = |project: &str, on: Value| json!({ "title": "Greet", "dependsOn": on, "project": project, "flow": "trial", "writes": [] });
    assert_eq!(add_item(router, &item("other", json!([]))).await.0, StatusCode::OK);
    assert_eq!(add_item(router, &item("trial", json!([2]))).await.0, StatusCode::OK);
    assert_eq!(
        add_item(router, &item("elsewhere", json!([]))).await,
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({
                "error": "The item's project: projects: the installation names no project \"elsewhere\"; it names other, \
                          trial."
            })
        )
    );
    let items = get_json(router, "/api/v1/items").await;
    let projects: Vec<&Value> = not_homes(&items).into_iter().map(|i| &i["project"]).collect();
    assert_eq!(projects, [&json!("other"), &json!("trial")]);
    assert_eq!(not_homes(&items)[1]["dependsOn"], json!([2]));
    assert_eq!(get_json(router, "/api/v1/works/4").await["project"], json!("trial"));
    let unnamed = json!({ "title": "Greet", "dependsOn": [], "flow": "trial", "writes": [] });
    assert_eq!(add_item(router, &unnamed).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test(start_paused = true)]
async fn an_item_is_put_at_another_level_and_refused_as_an_added_one_is() {
    let running = running();
    let router = &running.router;
    let item = json!({ "title": "Greet", "dependsOn": [], "project": "trial", "flow": "trial", "writes": [] });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    let set = |item: u64, level: &str| json!({ "why": "It is easier than it looked.", "changes": [{ "kind": "level", "item": item, "level": level }] });
    let changes = "/api/v1/items/changes";
    assert_eq!(
        post(router, changes, &set(2, "1")).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    assert_eq!(
        post(router, changes, &set(2, "1")).await,
        (StatusCode::OK, json!({ "changed": [false] }))
    );
    let unprocessable = StatusCode::UNPROCESSABLE_ENTITY;
    assert_eq!(
        post(router, changes, &set(2, "3")).await,
        (
            unprocessable,
            json!({ "error": "The item's level: 3 is above 2, the highest level an item may be at (items.highest_level)." })
        )
    );
    assert_eq!(
        post(router, changes, &set(7, "1")).await,
        (unprocessable, json!({ "error": "There is no item #7." }))
    );
    assert_eq!(get_json(router, "/api/v1/items").await["items"][1]["level"], json!("1"));
}

#[test]
fn what_an_item_continues_is_written_as_its_kind_and_the_name_or_number_and_read_back() {
    let branch = web::works::Continues::Branch {
        name: "old".to_string(),
    };
    let pull = web::works::Continues::Pull { number: 3 };
    assert_eq!(
        serde_json::to_value(&branch).unwrap(),
        json!({ "kind": "branch", "name": "old" })
    );
    assert_eq!(
        serde_json::to_value(&pull).unwrap(),
        json!({ "kind": "pull", "number": 3 })
    );
    let read: web::works::Continues = serde_json::from_value(json!({ "kind": "pull", "number": 3 })).unwrap();
    assert_eq!(read, pull);
    assert_eq!(branch.kept(), store::Continues::Branch("old".to_string()));
    assert_eq!(web::works::Continues::of(&store::Continues::Pull(3)), pull);
}

#[tokio::test(start_paused = true)]
async fn an_item_is_refused_continuing_what_no_branch_is_called_or_on_a_flow_that_starts_no_work() {
    let running = running();
    let router = &running.router;
    let item = |continues: Value| {
        json!({
            "title": "Greet the user",
            "dependsOn": [],
            "project": "trial",
            "flow": "trial",
            "continues": continues,
            "writes": [{ "block": "request", "content": "Please.", "value": null }],
        })
    };
    let (status, body) = add_item(router, &item(json!({ "kind": "branch", "name": "-x" }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("is no branch an item may continue"),
        "{body}"
    );
    // The trial flow has no cell that starts a work: nothing would read what the item continues.
    let (status, body) = add_item(router, &item(json!({ "kind": "pull", "number": 7 }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("has no cell that starts a work"),
        "{body}"
    );
    let read = get_json(router, "/api/v1/items").await;
    assert_eq!(read["outage"], Value::Null);
    assert!(not_homes(&read).is_empty(), "{read}");
    // Continuing nothing, said so, is an item as any other, standing under the third home.
    assert_eq!(
        add_item(router, &item(Value::Null)).await,
        (StatusCode::OK, json!({ "item": 4, "work": 4 }))
    );
}

#[tokio::test(start_paused = true)]
async fn an_item_that_cannot_be_added_is_refused_with_why() {
    let running = running();
    let router = &running.router;
    let item = |flow: &str, on: Value, block: &str| {
        json!({
            "title": "Greet the user",
            "dependsOn": on,
            "project": "trial",
            "flow": flow,
            "writes": [{ "block": block, "content": "Please.", "value": null }],
        })
    };
    let unprocessable = StatusCode::UNPROCESSABLE_ENTITY;
    let error = |words: &str| json!({ "error": words });
    assert_eq!(
        add_item(router, &item("other", json!([]), "request")).await,
        (unprocessable, error("There is no flow named other."))
    );
    assert_eq!(
        add_item(router, &item("trial", json!([5]), "request")).await,
        (unprocessable, error("There is no item #5."))
    );
    assert_eq!(
        add_item(router, &item("trial", json!([]), "plan")).await,
        (unprocessable, error("People do not write the block `plan`."))
    );
    for body in [
        "not json",
        r#"{ "title": "Greet the user", "flow": "trial", "dependsOn": [], "writes": [], "paused": true }"#,
    ] {
        let (status, json) = post_text(router, "/api/v1/items", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(
            json["error"].as_str().unwrap().starts_with("The item cannot be read: "),
            "{json}"
        );
    }
    let read = get_json(router, "/api/v1/items").await;
    assert_eq!(read["outage"], Value::Null);
    assert!(not_homes(&read).is_empty(), "{read}");
}

/// The summary of the first item's work, #2, in the list of items once this holds of it, the paused clock let on a
/// quarter of a second at a time; it fails where it does not hold within a minute.
async fn listed_until(router: &axum::Router, holds: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..240 {
        let summary = get_json(router, "/api/v1/items").await["items"][1]["work"].clone();
        if holds(&summary) {
            return summary;
        }
        pass(250).await;
    }
    panic!("the work did not come to it within a minute");
}

/// The trial flow with the reviewer's line one level up, its merge's act taking four seconds so that a work is seen
/// standing at it, an item at this level added and let on, a round held to the highest level of the page's levels.
async fn raised_at(level: &str) -> crate::routes::Running {
    raised_at_on(level, crate::routes::levels()).await
}

/// [`raised_at`], on these levels.
async fn raised_at_on(level: &str, levels: service::Levels) -> crate::routes::Running {
    let source = edit(
        trial_flow(),
        "lines/reviewer.toml",
        "reads_only = true",
        "reads_only = true\nlevels_above = 1",
    );
    let mut script = trial_script();
    let rounds = &mut script.flows.get_mut("trial").unwrap().rounds;
    rounds.iter_mut().find(|r| r.cell == "merge").unwrap().took.ms = Some(4000);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let running = running_flow_on_levels(
        Box::new(store),
        dir,
        Scripted::new(script).carriers(&crate::routes::projects()),
        &source,
        levels,
    );
    let router = &running.router;
    let item = json!({
        "title": "Greet the user",
        "level": level,
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    let resumed = post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    assert_eq!(resumed, (StatusCode::NO_CONTENT, Value::Null));
    running
}

/// A summary's level, the level of the cell it stands at, how far that cell really runs above it, and what held it
/// below what its line asks.
fn levels(s: &Value) -> (Value, Value, Value, Value) {
    (
        s["level"].clone(),
        s["cellLevel"].clone(),
        s["raise"].clone(),
        s["held"].clone(),
    )
}

/// Whether the summary stands at the cell.
fn at(s: &Value, cell: &str) -> bool {
    s["now"]["cell"] == cell || s["now"]["at"] == cell
}

/// The plan's run at its limit, which waits for the owner at the plan, let go on.
async fn answered(router: &axum::Router) -> Value {
    let asked = listed_until(router, |s| s["waits"].as_array().is_some_and(|w| !w.is_empty())).await;
    assert!(at(&asked, "plan"), "{asked}");
    let answer = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &answer).await.0,
        StatusCode::NO_CONTENT
    );
    asked
}

// A work's summary gives the level its rounds run at, its item's, the level of the cell it stands at, which its line
// raises above the item's, by the engine's one rule, and how far it really runs above it: here a reviewer's line one
// level up, an item at level 1. An engine cell's act runs on no level, and a work that ended stands at no cell.
#[tokio::test(start_paused = true)]
async fn a_works_summary_gives_its_level_and_that_of_the_cell_it_stands_at() {
    let running = raised_at("1").await;
    let router = &running.router;
    // The plan's line runs at the item's level.
    let asked = answered(router).await;
    assert_eq!(levels(&asked), (json!("1"), json!("1"), json!(0), Value::Null));
    let reviewed = listed_until(router, |s| at(s, "review")).await;
    assert_eq!(
        levels(&reviewed),
        (json!("1"), json!("2"), json!(1), Value::Null),
        "{reviewed}"
    );
    let merging = listed_until(router, |s| at(s, "merge")).await;
    assert_eq!(
        levels(&merging),
        (json!("1"), Value::Null, Value::Null, Value::Null),
        "{merging}"
    );
    let merged = listed_until(router, |s| s["now"]["kind"] == "merged").await;
    assert_eq!(levels(&merged), (json!("1"), Value::Null, Value::Null, Value::Null));
    // A work's page gives the same summary.
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(
        levels(&page["summary"]),
        (json!("1"), Value::Null, Value::Null, Value::Null)
    );
}

// A cell its line raises above the highest level one round may run at runs at that level, and its summary says it ran
// no higher than that and what held it: an item at level 2, the highest a round may run at here, stands at the review
// at level 2, raised none, its line asking one, held by the setting of the highest level a round may run at.
#[tokio::test(start_paused = true)]
async fn a_cell_held_at_the_highest_level_a_round_may_run_at_is_said_to_be_held_by_it() {
    let running = raised_at("2").await;
    let router = &running.router;
    let asked = answered(router).await;
    assert_eq!(levels(&asked), (json!("2"), json!("2"), json!(0), Value::Null));
    let reviewed = listed_until(router, |s| at(s, "review")).await;
    assert_eq!(
        levels(&reviewed),
        (
            json!("2"),
            json!("2"),
            json!(0),
            json!({ "asks": 1, "by": "agents.highest_level" })
        ),
        "{reviewed}"
    );
}

// The highest level an item may be at holds no round: an item at level 2, the highest an item may be at here, has its
// review at level 3 where a round may run at 3, raised one and held by nothing.
#[tokio::test(start_paused = true)]
async fn a_cell_goes_above_the_highest_level_an_item_may_be_at_up_to_the_highest_a_round_may_run_at() {
    let running = raised_at_on("2", crate::routes::levels_with_rounds_highest("3")).await;
    let router = &running.router;
    answered(router).await;
    let reviewed = listed_until(router, |s| at(s, "review")).await;
    assert_eq!(
        levels(&reviewed),
        (json!("2"), json!("3"), json!(1), Value::Null),
        "{reviewed}"
    );
}
