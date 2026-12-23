//! The routes of the observations: the observations of the returns the engine took, the newest first; those an
//! architect adds, with their projects, titles and tags; the changes made to them, all or none, each with its reason;
//! and the count of each tag.

use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use store::Store;
use tower::ServiceExt;

use crate::routes::{Running, START, add_item, get_json, next, pass, post, running_scripted};

/// The trial flow's script with the plan's first round handing in its plan and saying two observations.
const SCRIPT: &str = r#"
[[flows.trial.rounds]]
cell = "plan"
hands_in = [{ block = "plan" }]
observations = ["The greeting has no test.", "The request names no language."]
"#;

/// The engine's loop over the trial flow with that script, and the trial item added and let on at a second: by 1.2
/// seconds its plan's return has been taken.
async fn planned() -> Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let running = running_scripted(Box::new(store), dir, service::Script::read(SCRIPT).unwrap());
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    assert_eq!(add_item(&running.router, &item).await.0, StatusCode::OK);
    pass(1000).await;
    let resumed = post(
        &running.router,
        "/api/v1/engine/acts",
        &json!({ "kind": "open", "item": 2 }),
    )
    .await;
    assert_eq!(resumed.0, StatusCode::OK, "{}", resumed.1);
    pass(2000).await;
    running
}

/// An observation of the plan's first round, as the route gives it: of and reported by the project of its item.
fn of_the_plan(number: u64, text: &str) -> Value {
    json!({
        "number": number,
        "text": text,
        "title": null,
        "tags": [],
        "project": "trial",
        "reportedBy": "trial",
        "round": {
            "work": 2,
            "item": 2,
            "itemTitle": "Greet the user",
            "cell": "plan",
            "run": 1,
            "round": 1,
        },
        "engineWork": null,
        "kept": START + 1200,
        "takenInBy": null,
        "handled": false,
    })
}

/// An observation an architect adds, of this project and reported by that one.
fn architects(project: &str, reported_by: &str) -> Value {
    json!({
        "text": "The merge cell names no tests.",
        "title": "Name the tests of the merge cell",
        "tags": ["flow", "tests"],
        "project": project,
        "reportedBy": reported_by,
    })
}

/// The answer to a POST of changes of observations for this reason.
async fn changing(running: &Running, why: &str, changes: Value) -> (StatusCode, Value) {
    post(
        &running.router,
        "/api/v1/observations/changes",
        &json!({ "why": why, "changes": changes }),
    )
    .await
}

/// What the list gives for this query: the numbers of the observations, the newest first, the counts of those kept,
/// of those that match, and of those from the number asked for down, and the number of the first a limit left out.
async fn listed(router: &Router, query: &str) -> (Vec<u64>, [u64; 3], Option<u64>) {
    let page = get_json(router, &format!("/api/v1/observations?{query}")).await;
    let numbers = (page["observations"].as_array().unwrap().iter())
        .map(|o| o["number"].as_u64().unwrap())
        .collect();
    let counts = ["kept", "matching", "down"].map(|count| page[count].as_u64().unwrap());
    (numbers, counts, page["next"].as_u64())
}

/// The numbers of the observations the route lists, the newest first.
async fn numbers(running: &Running) -> Vec<u64> {
    let page = get_json(&running.router, "/api/v1/observations").await;
    (page["observations"].as_array().unwrap().iter())
        .map(|o| o["number"].as_u64().unwrap())
        .collect()
}

#[tokio::test(start_paused = true)]
async fn the_observations_of_a_return_taken_are_listed_newest_first_and_say_nothing_of_being_read() {
    let running = planned().await;
    let listed = get_json(&running.router, "/api/v1/observations").await;
    assert_eq!(
        listed,
        json!({ "observations": [
            of_the_plan(2, "The request names no language."),
            of_the_plan(1, "The greeting has no test."),
        ], "kept": 2, "matching": 2, "down": 2, "next": null })
    );
}

// The list is given as it is asked for, with the counts that say what each step left out, so that the command line says
// what it left out without reading the rest: those carrying a tag, those numbered from a number down, and the first of
// them that a limit gives, and the number of the first it left out. A query that cannot be read, in a value or a key, is
// answered with 400 and the reason, and nothing is listed.
#[tokio::test(start_paused = true)]
async fn the_list_is_given_as_asked_for_with_the_counts_of_what_each_step_left_out() {
    let running = planned().await;
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/observations", &architects("trial", "other"))
            .await
            .0,
        StatusCode::OK
    );
    let asked = |query: &'static str| listed(router, query);
    assert_eq!(asked("limit=1").await, (vec![3], [3, 3, 3], Some(2)));
    assert_eq!(asked("from=2&limit=1").await, (vec![2], [3, 3, 2], Some(1)));
    assert_eq!(asked("tag=tests&unhandled=true").await, (vec![3], [3, 1, 1], None));
    assert_eq!(asked("tag=nothing").await, (vec![], [3, 0, 0], None));
    assert_eq!(asked("limit=0").await, (vec![], [3, 3, 3], Some(3)));
    for bad in ["limit=abc", "from=-1", "unhandled=maybe", "nothing=1"] {
        let (status, _, body) =
            crate::routes::ask(router, axum::http::Method::GET, &format!("/api/v1/observations?{bad}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
        let said = String::from_utf8_lossy(&body);
        assert!(said.contains("The request cannot be read: "), "{bad}: {said}");
    }
}

// The list asked for by a project, or without what an item took in, gives what that asks for and counts what each left
// out, so that the query values reach the selection the store makes: with none asked the handled are in the list, and
// the counts take them in; `unhandled=true` leaves them out and counts one less that matches; a project is that of the
// observation, those the plan's return kept being of the project of their item. Four are kept: two of the plan's
// return, one an architect added of the project `trial` and one of the project `other`; the first is taken in by an
// item that is not cancelled.
#[tokio::test(start_paused = true)]
async fn a_list_asked_for_by_project_or_without_the_handled_gives_what_that_asks_and_counts_what_each_left_out() {
    let running = planned().await;
    let router = &running.router;
    for (project, reported_by) in [("trial", "other"), ("other", "trial")] {
        let added = post(router, "/api/v1/observations", &architects(project, reported_by)).await;
        assert_eq!(added.0, StatusCode::OK);
    }
    let taken = changing(
        &running,
        "Taking in.",
        json!([{ "kind": "takenIn", "observation": 1, "item": 2 }]),
    )
    .await;
    assert_eq!(taken, (StatusCode::OK, json!({ "changed": [true] })));
    // Asked for nothing, the page is given every observation, the handled one too.
    assert_eq!(listed(router, "").await, (vec![4, 3, 2, 1], [4, 4, 4], None));
    // Without the handled, one is left out of what matches, and the count of those kept is the same.
    assert_eq!(listed(router, "unhandled=true").await, (vec![4, 3, 2], [4, 3, 3], None));
    assert_eq!(listed(router, "project=trial").await, (vec![3, 2, 1], [4, 3, 3], None));
    assert_eq!(listed(router, "project=other").await, (vec![4], [4, 1, 1], None));
    assert_eq!(listed(router, "project=nowhere").await, (vec![], [4, 0, 0], None));
    assert_eq!(
        listed(router, "project=trial&unhandled=true").await,
        (vec![3, 2], [4, 2, 2], None)
    );
    assert_eq!(
        listed(router, "project=trial&unhandled=true&limit=1").await,
        (vec![3], [4, 2, 2], Some(2))
    );
}

#[tokio::test(start_paused = true)]
async fn the_observation_page_applies_tags_and_handled_before_the_page_cut() {
    let running = planned().await;
    let router = &running.router;
    for tags in [
        &["tests"][..],
        &["flow", "x&y"],
        &["docs", "tests", "a+b"],
        &["other"],
        &["flow", "tests"],
    ] {
        let mut observation = architects("trial", "other");
        observation["tags"] = json!(tags);
        assert_eq!(
            post(router, "/api/v1/observations", &observation).await.0,
            StatusCode::OK
        );
    }
    assert_eq!(
        changing(
            &running,
            "Taking in.",
            json!([
                { "kind": "takenIn", "observation": 3, "item": 2 },
                { "kind": "takenIn", "observation": 6, "item": 2 },
            ]),
        )
        .await,
        (StatusCode::OK, json!({ "changed": [true, true] }))
    );

    let first = "tags=flow%2Ctests&handled=false&limit=1";
    assert_eq!(listed(router, first).await, (vec![7], [7, 3, 3], Some(5)));
    assert_eq!(
        listed(router, &format!("{first}&from=5")).await,
        (vec![5], [7, 3, 2], Some(4))
    );
    assert_eq!(
        listed(router, &format!("{first}&from=4")).await,
        (vec![4], [7, 3, 1], None)
    );
    assert_eq!(
        listed(router, "tags=flow%2Ctests").await,
        (vec![7, 5, 4, 3], [7, 4, 4], None)
    );
    assert_eq!(
        listed(router, "tags=flow%2Ctests&handled=true").await,
        (vec![3], [7, 1, 1], None)
    );
    assert_eq!(
        listed(router, "handled=true&limit=1").await,
        (vec![6], [7, 2, 2], Some(3))
    );
    assert_eq!(
        listed(router, "tags=a%2Bb%2Cx%26y").await,
        (vec![5, 4], [7, 2, 2], None)
    );
    let catalogue = get_json(router, "/api/v1/observations/tags").await;
    assert!(
        catalogue["tags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tag| tag["tag"] == "docs")
    );
}

#[tokio::test(start_paused = true)]
async fn the_observation_list_refuses_alternative_query_parameters_used_together() {
    let running = planned().await;
    let statuses = "`handled` and `unhandled` cannot be used together";
    let tags = "`tags` must be a comma-separated list of tag names";
    for (query, message) in [
        ("tag=flow&tags=tests", "`tag` and `tags` cannot be used together"),
        ("handled=true&unhandled=true", statuses),
        ("handled=false&unhandled=false", statuses),
        ("handled=true&unhandled=false", statuses),
        ("handled=false&unhandled=true", statuses),
        ("tags=flow,,tests", tags),
        ("tags=flow,needs%20tests", tags),
    ] {
        let (status, _, body) = crate::routes::ask(
            &running.router,
            axum::http::Method::GET,
            &format!("/api/v1/observations?{query}"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        let reason = String::from_utf8_lossy(&body);
        assert!(reason.contains(message), "{query}: {reason}");
    }
}

// No route marks an observation read: the page has no such mark.
#[tokio::test(start_paused = true)]
async fn no_route_marks_an_observation_read() {
    let running = planned().await;
    for number in ["1", "3", "O1", "18446744073709551616"] {
        let (status, _) = post(
            &running.router,
            &format!("/api/v1/observations/{number}/read"),
            &json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{number}");
    }
    let listed = get_json(&running.router, "/api/v1/observations").await;
    for observation in listed["observations"].as_array().unwrap() {
        assert!(observation.get("read").is_none(), "{observation}");
    }
}

#[tokio::test(start_paused = true)]
async fn adding_an_observation_checks_both_projects_and_the_title_length() {
    let running = planned().await;
    let router = &running.router;
    // One of the project `trial`, reported by `other`, is kept after the two the plan's return kept, with no round.
    assert_eq!(
        post(router, "/api/v1/observations", &architects("trial", "other")).await,
        (StatusCode::OK, json!({ "number": 3 }))
    );
    let listed = get_json(router, "/api/v1/observations").await;
    assert_eq!(
        listed["observations"][0],
        json!({
            "number": 3,
            "text": "The merge cell names no tests.",
            "title": "Name the tests of the merge cell",
            "tags": ["flow", "tests"],
            "project": "trial",
            "reportedBy": "other",
            "round": null,
            "engineWork": null,
            "kept": START + 3000,
            "takenInBy": null,
            "handled": false,
        })
    );
    // Each of these is refused for its own reason, and nothing is kept.
    let mut untitled = architects("trial", "trial");
    untitled["title"] = json!("a b c d e f g h i j k l m n o p q r s t u");
    let mut blank = architects("trial", "trial");
    blank["text"] = json!("  ");
    let mut tagged = architects("trial", "trial");
    tagged["tags"] = json!(["two words"]);
    let refused = [
        (architects("nowhere", "trial"), "nowhere"),
        (architects("trial", "nowhere"), "nowhere"),
        (untitled, "21 words"),
        (blank, "says nothing"),
        (tagged, "two words"),
    ];
    for (asked, said) in refused {
        let (status, body) = post(router, "/api/v1/observations", &asked).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{asked}");
        let error = body["error"].as_str().expect("an error");
        assert!(error.contains(said), "{error:?} lacks {said:?}");
    }
    let (status, _) = post(router, "/api/v1/observations", &json!({ "text": "No project." })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(numbers(&running).await, [3, 2, 1]);
}

#[tokio::test(start_paused = true)]
async fn changes_are_refused_whole_with_every_reason() {
    let running = planned().await;
    // An item of the other project, which takes in an observation of the first as any item does.
    let other = json!({
        "title": "Another project's item",
        "dependsOn": [],
        "project": "other",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    });
    assert_eq!(add_item(&running.router, &other).await.0, StatusCode::OK);
    let refused = changing(
        &running,
        "Tidying.",
        json!([
            { "kind": "title", "observation": 1, "title": "A good title" },
            { "kind": "tag", "observation": 99, "tag": "flow" },
            { "kind": "tag", "observation": 2, "tag": "two words" },
            { "kind": "takenIn", "observation": 1, "item": 7 },
            { "kind": "takenIn", "observation": 1, "item": 4 },
        ]),
    )
    .await;
    assert_eq!(refused.0, StatusCode::UNPROCESSABLE_ENTITY);
    let error = refused.1["error"].as_str().expect("an error");
    for said in [
        "Change 2 (O99): there is no such observation",
        "change 3 (O2): \"two words\" is no tag",
        "change 4 (O1): there is no item #7",
        "none of the changes was made",
    ] {
        assert!(error.contains(said), "{error:?} lacks {said:?}");
    }
    assert!(!error.contains("change 1"), "{error:?} refuses the good change");
    assert!(!error.contains("change 5"), "{error:?} refuses another project's item");
    // The first, which was good, was not made.
    let listed = get_json(&running.router, "/api/v1/observations").await;
    assert_eq!(listed["observations"][1]["title"], Value::Null);
    // A change that leaves an observation as it is changes nothing, and is not refused.
    let made = changing(
        &running,
        "Titling.",
        json!([
            { "kind": "title", "observation": 1, "title": "A good title" },
            { "kind": "title", "observation": 1, "title": "A good title" },
        ]),
    )
    .await;
    assert_eq!(made, (StatusCode::OK, json!({ "changed": [true, false] })));
    // Without a reason, with no change, or with an unreadable one, nothing is asked.
    for body in [
        json!({ "why": " ", "changes": [{ "kind": "delete", "observation": 1 }] }),
        json!({ "why": "Why.", "changes": [] }),
    ] {
        let (status, _) = post(&running.router, "/api/v1/observations/changes", &body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    let (status, _) = post(
        &running.router,
        "/api/v1/observations/changes",
        &json!({ "why": "Why.", "changes": [{ "kind": "merge", "observation": 1 }] }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test(start_paused = true)]
async fn the_list_gives_title_tags_projects_round_and_handled_and_leaves_out_a_deleted_one() {
    let running = planned().await;
    let router = &running.router;
    let made = changing(
        &running,
        "Sorting what the plan found.",
        json!([
            { "kind": "title", "observation": 1, "title": "Test the greeting" },
            { "kind": "tag", "observation": 1, "tag": "tests" },
            { "kind": "takenIn", "observation": 1, "item": 2 },
            { "kind": "delete", "observation": 2 },
        ]),
    )
    .await;
    assert_eq!(made, (StatusCode::OK, json!({ "changed": [true, true, true, true] })));
    // The item that takes it in has merged by now: an item takes an observation in whatever it is doing.
    let mut expected = of_the_plan(1, "The greeting has no test.");
    expected["title"] = json!("Test the greeting");
    expected["tags"] = json!(["tests"]);
    expected["takenInBy"] = json!(2);
    expected["handled"] = json!(true);
    assert_eq!(
        get_json(router, "/api/v1/observations").await,
        json!({ "observations": [expected], "kept": 1, "matching": 1, "down": 1, "next": null })
    );
    // A deleted observation takes no change.
    let again = changing(
        &running,
        "Again.",
        json!([{ "kind": "tag", "observation": 2, "tag": "flow" }]),
    )
    .await;
    assert_eq!(again.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(again.1["error"].as_str().unwrap().contains("deleted"), "{again:?}");
}

#[tokio::test(start_paused = true)]
async fn the_tags_route_counts_observations() {
    let running = planned().await;
    let router = &running.router;
    assert_eq!(
        get_json(router, "/api/v1/observations/tags").await,
        json!({ "tags": [] })
    );
    assert_eq!(
        post(router, "/api/v1/observations", &architects("trial", "trial"))
            .await
            .0,
        StatusCode::OK
    );
    let made = changing(
        &running,
        "Sorting.",
        json!([
            { "kind": "tag", "observation": 1, "tag": "tests" },
            { "kind": "takenIn", "observation": 1, "item": 2 },
        ]),
    )
    .await;
    assert_eq!(made.0, StatusCode::OK, "{made:?}");
    // `tests` is carried by O1, which is handled, and by O3, which is not; `flow` only by O3.
    assert_eq!(
        get_json(router, "/api/v1/observations/tags").await,
        json!({ "tags": [
            { "tag": "flow", "carrying": 1, "unhandled": 1 },
            { "tag": "tests", "carrying": 2, "unhandled": 1 },
        ] })
    );
}

#[tokio::test(start_paused = true)]
async fn the_tag_catalogue_gives_one_page_and_reaches_tags_carried_by_earlier_observations() {
    let running = planned().await;
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/observations", &architects("trial", "trial"))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        changing(
            &running,
            "Classifying the earlier observations.",
            json!([
                { "kind": "tag", "observation": 1, "tag": "x&y" },
                { "kind": "tag", "observation": 1, "tag": "tests" },
                { "kind": "tag", "observation": 2, "tag": "retired" },
            ]),
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        changing(
            &running,
            "No longer useful.",
            json!([{ "kind": "delete", "observation": 2 }])
        )
        .await
        .0,
        StatusCode::OK
    );

    // The catalogue pages names, so the two observations carrying `tests` take one place.
    let first = get_json(router, "/api/v1/observations/tags?limit=2").await;
    assert_eq!(
        first,
        json!({ "tags": [{ "tag": "flow" }, { "tag": "tests" }], "next": "tests" })
    );
    let later = get_json(router, "/api/v1/observations/tags?limit=2&after=tests").await;
    assert_eq!(later, json!({ "tags": [{ "tag": "x&y" }], "next": null }));
    assert_eq!(
        get_json(router, "/api/v1/observations/tags?limit=2&after=retired").await,
        json!({ "tags": [{ "tag": "tests" }, { "tag": "x&y" }], "next": null })
    );
    assert_eq!(
        get_json(router, "/api/v1/observations/tags?limit=2&after=x%26y").await,
        json!({ "tags": [], "next": null })
    );
    assert_eq!(listed(router, "tags=x%26y&limit=1").await, (vec![1], [2, 1, 1], None));
}

#[tokio::test(start_paused = true)]
async fn the_tag_catalogue_refuses_a_bad_page_bound_or_cursor() {
    let running = planned().await;
    for (query, reason) in [
        ("limit=0", "`limit` must be between 1 and 50"),
        ("limit=51", "`limit` must be between 1 and 50"),
        ("after=flow", "`after` requires `limit`"),
        ("limit=1&after=", "`after` must be a tag name"),
        ("limit=1&after=two%20words", "`after` must be a tag name"),
    ] {
        let (status, _, body) = crate::routes::ask(
            &running.router,
            axum::http::Method::GET,
            &format!("/api/v1/observations/tags?{query}"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        let body = String::from_utf8_lossy(&body);
        assert!(body.contains(reason), "{query}: {body}");
    }
}

// The tests below are the testing's own. Their references: the tag rule the owner chose for observations (the item
// tags' rule: 1 to 40 characters, no whitespace, no comma), the title limit of the trial settings (20 words), and the
// route's own contract in the module's header: a request that cannot be read or is refused makes nothing.
#[tokio::test(start_paused = true)]
async fn a_tag_added_with_an_observation_is_one_of_forty_characters_with_no_space_or_comma() {
    let running = planned().await;
    let router = &running.router;
    let tagged = |tag: &str| {
        let mut asked = architects("trial", "trial");
        asked["tags"] = json!([tag]);
        asked
    };
    let bad: [String; 6] = [
        String::new(),
        "x".repeat(41),
        "标".repeat(41),
        "a,b".to_string(),
        "a b".to_string(),
        "a\tb".to_string(),
    ];
    for bad in &bad {
        let (status, body) = post(router, "/api/v1/observations", &tagged(bad)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad:?}: {body}");
    }
    assert_eq!(numbers(&running).await, [2, 1], "a refused observation was kept");
    for good in ["x".repeat(40), "标".repeat(40)] {
        let (status, body) = post(router, "/api/v1/observations", &tagged(&good)).await;
        assert_eq!(status, StatusCode::OK, "{good:?}: {body}");
    }
    let listed = get_json(router, "/api/v1/observations").await;
    assert_eq!(listed["observations"][0]["tags"], json!(["标".repeat(40)]));
    assert_eq!(listed["observations"][1]["tags"], json!(["x".repeat(40)]));
}

#[tokio::test(start_paused = true)]
async fn a_batch_of_changes_that_cannot_be_read_or_fit_makes_nothing() {
    let running = planned().await;
    let router = &running.router;
    assert_eq!(
        post(router, "/api/v1/observations", &architects("trial", "trial")).await,
        (StatusCode::OK, json!({ "number": 3 }))
    );
    let made = changing(
        &running,
        "Naming.",
        json!([
            { "kind": "title", "observation": 3, "title": "Renamed" },
            { "kind": "untag", "observation": 3, "tag": "flow" },
        ]),
    )
    .await;
    assert_eq!(made, (StatusCode::OK, json!({ "changed": [true, true] })));
    let listed = get_json(router, "/api/v1/observations").await;
    assert_eq!(listed["observations"][0]["title"], json!("Renamed"));
    assert_eq!(listed["observations"][0]["tags"], json!(["tests"]));
    // None of these makes anything. Three cannot be read (400): the first is a title change with no title, the second
    // names an observation by a number below zero, the third has a field the route does not know. Two are refused
    // (422): the fourth has a title past the words the settings allow, the fifth a title of no words, which the store
    // refuses after the route has read it.
    let good = json!({ "kind": "tag", "observation": 3, "tag": "late" });
    let long = "a b c d e f g h i j k l m n o p q r s t u";
    let asked = [
        (
            json!([good, { "kind": "title", "observation": 3 }]),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!([good, { "kind": "delete", "observation": -1 }]),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!([good, { "kind": "delete", "observation": 3, "extra": 1 }]),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!([good, { "kind": "title", "observation": 3, "title": long }]),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!([good, { "kind": "title", "observation": 3, "title": "  " }]),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ];
    for (changes, expected) in asked {
        let (status, body) = changing(&running, "Together.", changes.clone()).await;
        assert_eq!(status, expected, "{changes}: {body}");
    }
    let listed = get_json(router, "/api/v1/observations").await;
    assert_eq!(
        listed["observations"][0]["tags"],
        json!(["tests"]),
        "a change of a refused batch was made"
    );
}

/// The next event of the stream that says the observations changed, past those the loop says of its works.
async fn observed(body: &mut Body) -> String {
    loop {
        let event = next(body).await;
        if event.contains("\"observations\":true") {
            return event;
        }
    }
}

/// The next event that says the observations changed: one that does not come within ten seconds of the paused clock
/// fails the test at once, as a stream that is silent would otherwise be read for ever.
async fn told(body: &mut Body) -> String {
    (tokio::time::timeout(Duration::from_secs(10), observed(body)).await)
        .expect("the stream says that the observations changed")
}

/// What the stream says when the observations changed and nothing else did.
const OBSERVATIONS_CHANGED: &str = "data: {\"works\":[],\"items\":false,\"copies\":false,\"accounts\":false,\"observations\":true,\"going\":false}\n\n";

#[tokio::test(start_paused = true)]
async fn the_stream_says_that_the_observations_changed_after_one_is_added_or_changed_and_not_after_a_refusal_or_no_change()
 {
    let running = planned().await;
    let router = &running.router;
    let request = Request::builder().uri("/api/v1/changes").body(Body::empty()).unwrap();
    let mut body = router.clone().oneshot(request).await.unwrap().into_body();
    // As it opens it says that everything may have changed, the observations too.
    told(&mut body).await;

    let title = |title: &str| json!([{ "kind": "title", "observation": 1, "title": title }]);
    assert_eq!(
        post(router, "/api/v1/observations", &architects("trial", "trial"))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(told(&mut body).await, OBSERVATIONS_CHANGED);
    assert_eq!(
        changing(&running, "Titling.", title("A good title")).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    assert_eq!(told(&mut body).await, OBSERVATIONS_CHANGED);

    // The same title again changes nothing, and what is refused is not made: the stream says nothing of any of them.
    assert_eq!(
        changing(&running, "Again.", title("A good title")).await,
        (StatusCode::OK, json!({ "changed": [false] }))
    );
    let missing = json!([{ "kind": "tag", "observation": 99, "tag": "flow" }]);
    assert_eq!(
        changing(&running, "Missing.", missing).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        post(router, "/api/v1/observations", &architects("nowhere", "trial"))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let quiet = tokio::time::timeout(Duration::from_secs(10), observed(&mut body)).await;
    assert!(quiet.is_err(), "the stream said {quiet:?}");

    // The stream is still open: a change that changes something says so.
    assert_eq!(
        changing(&running, "Retitling.", title("Another title")).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    assert_eq!(told(&mut body).await, OBSERVATIONS_CHANGED);
}

// An observation the engine added for a work that had ended says which work it was added for, which no other says, and
// is a line of `wf-agents wait` until an item of the project takes it in. The engine adds it in its own loop; here it is
// kept in the file the loop reads, as the loop keeps it.
#[tokio::test(start_paused = true)]
async fn an_observation_the_engine_added_says_its_work_and_is_a_line_of_wait_until_an_item_takes_it_in() {
    use store::{NewObservation, ObservationChange, Observations};
    use work::Time;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let store = Store::open(&path).unwrap();
    let running = running_scripted(Box::new(store), dir, service::Script::read(SCRIPT).unwrap());
    let router = &running.router;
    let item = |title: &str| {
        json!({
            "title": title,
            "dependsOn": [],
            "project": "trial",
            "flow": "trial",
            "writes": [{ "block": "request", "content": "Please.", "value": null }],
        })
    };
    assert_eq!(add_item(router, &item("Greet the user")).await.0, StatusCode::OK);
    assert_eq!(add_item(router, &item("Mend the engine")).await.0, StatusCode::OK);
    let cancelled = post(router, "/api/v1/works/2/acts", &json!({ "kind": "cancel" })).await;
    assert_eq!(cancelled.0, StatusCode::NO_CONTENT, "{cancelled:?}");
    let observations = Observations::open(&path).unwrap();
    let added = NewObservation {
        text: "The work W2 had ended, so nothing was paused.".to_string(),
        title: Some("A refusal for a work that had ended".to_string()),
        tags: Vec::new(),
        project: "trial".to_string(),
        reported_by: "trial".to_string(),
        engine_work: Some(store::WorkNumber(2)),
    };
    assert_eq!(observations.add(&added, Time(START + 3000)).unwrap(), 1);
    let listed = get_json(router, "/api/v1/observations").await;
    assert_eq!(listed["observations"][0]["engineWork"], json!(2), "{listed}");
    assert_eq!(listed["observations"][0]["round"], Value::Null, "{listed}");
    let line = |answer: &Value| {
        (answer["lines"].as_array().unwrap().iter())
            .find(|line| line["kind"] == "observed")
            .cloned()
    };
    let wait = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        line(&wait),
        Some(json!({
            "kind": "observed",
            "of": { "work": 2, "item": 2, "title": "Greet the user" },
            "since": START + 3000,
            "observation": 1,
            "title": "A refusal for a work that had ended",
        })),
        "{wait}"
    );
    // The item that takes it in, whose work is going on, handles it: the line is no more.
    let change = [(1, ObservationChange::TakenIn(store::ItemNumber(4)))];
    observations
        .change("Mended by the item.", &change, Time(START + 4000))
        .unwrap()
        .unwrap();
    let after = get_json(router, "/api/v1/attention").await;
    assert_eq!(line(&after), None, "{after}");
}
