//! `GET /api/v1/works/{work}/usage`: what a work used, worked out by the engine from its records, with a page of its
//! sessions, the latest first.

use axum::http::StatusCode;
use serde_json::{Value, json};
use service::Scripted;
use store::Store;

use crate::routes::{
    START, add_item, get_json, greeted, pass, post, projects, refused, running, running_flow, trial_flow, trial_script,
};

const DAY: u64 = 24 * 60 * 60 * 1000;

// The greeted work's usage: its plan's three rounds of a second and a half, two of them sent back, from its letting on
// to its limit, all of them a model's time in the engineer's first session, which recorded no context; what it spent
// is what its summary says; and its one session is the latest page, none before it. A page of none or of more than a
// hundred, a query that cannot be read, or a work there is none of, is refused. Fails where the route counts other
// rounds than the work's page, or what it spent differs from the summary's.
#[tokio::test(start_paused = true)]
async fn a_works_usage_is_worked_out_by_the_engine_with_a_page_of_its_sessions() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let usage = get_json(router, "/api/v1/works/2/usage").await;
    let (from, to) = (START + 1000, START + 5500);
    assert_eq!(usage["spent"], page["summary"]["spent"]);
    assert_eq!(usage["sentBack"], page["summary"]["sentBack"]);
    let counts = [
        "rounds",
        "agentRounds",
        "sentBack",
        "compactions",
        "start",
        "end",
        "underWay",
    ]
    .map(|key| &usage[key]);
    assert_eq!(
        counts,
        [
            &json!(3),
            &json!(3),
            &json!(2),
            &json!(0),
            &json!(from),
            &json!(to),
            &json!(4500)
        ]
    );
    assert_eq!(
        usage["recent"]["time"],
        json!({ "model": 4500, "tool": 0, "engine": 0, "notRunning": 0 })
    );
    assert_eq!(
        (
            &usage["recent"]["start"],
            &usage["recent"]["end"],
            &usage["recent"]["since"]
        ),
        (&json!(from), &json!(to), &Value::Null)
    );
    let kinds: Vec<&Value> = (usage["recent"]["stretches"].as_array().unwrap().iter())
        .map(|stretch| &stretch["kind"])
        .collect();
    assert_eq!(kinds, [&json!("model"); 3]);
    assert_eq!(usage["recent"]["context"], json!([]));
    assert_eq!(
        usage["cells"],
        json!([{ "cell": "plan", "rounds": 3, "usdMicros": 63000 }])
    );
    assert_eq!(usage["tools"], json!([]));
    let session = &usage["sessions"][0];
    assert_eq!(
        (
            &session["line"],
            &session["number"],
            &session["why"],
            &session["spent"]["rounds"]
        ),
        (&json!("engineer"), &json!(0), &Value::Null, &json!(3))
    );
    assert_eq!((&usage["sessionCount"], &usage["earlier"]), (&json!(1), &json!(0)));
    // The page before the first session holds none, and still counts them all.
    let before = get_json(router, "/api/v1/works/2/usage?before=0&count=5").await;
    assert_eq!((&before["sessions"], &before["sessionCount"]), (&json!([]), &json!(1)));
    for (path, status) in [
        ("/api/v1/works/2/usage?count=0", StatusCode::BAD_REQUEST),
        ("/api/v1/works/2/usage?count=101", StatusCode::BAD_REQUEST),
        ("/api/v1/works/2/usage?after=1", StatusCode::BAD_REQUEST),
        ("/api/v1/works/9/usage", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(refused(router, path).await.0, status, "{path}");
    }
}

// Of a work whose flow never ends, the time and the context are drawn over its latest seven days to now, and its totals
// over its whole life: the trial flow's merge made an act that ends no work, the work's three rounds ran on its first
// day, and eight days later its line of time is the seven days to now, all of them not running, with no round in them,
// while what it spent and its rounds are those of its whole life. Fails where a work that never ends draws its whole
// life, or its span does not reach now.
#[tokio::test(start_paused = true)]
async fn a_works_usage_draws_a_work_that_never_ends_over_its_latest_days() {
    let mut flow = trial_flow();
    let merge = flow::act_file("merge");
    let act = (flow.files.get(&merge).expect("the trial flow's merge act")).replacen(
        "ends_work = true",
        "ends_work = false",
        1,
    );
    flow.files.insert(merge, act);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let carriers = Scripted::new(trial_script()).carriers(&projects());
    let running = running_flow(Box::new(store), dir, carriers, &flow);
    let router = &running.router;
    let item = json!({
        "title": "Endless",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Go on.", "value": null }],
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    pass(60_000).await;
    pass(8 * DAY).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let usage = get_json(router, "/api/v1/works/2/usage").await;
    assert_eq!(usage["spent"], page["summary"]["spent"]);
    assert_eq!(usage["rounds"], json!(3));
    let recent = &usage["recent"];
    let (since, end) = (recent["since"].as_u64().unwrap(), recent["end"].as_u64().unwrap());
    assert!(end >= START + 8 * DAY, "the span reaches now: {recent}");
    assert_eq!((end - since, &recent["start"]), (7 * DAY, &json!(since)));
    assert_eq!(
        recent["time"],
        json!({ "model": 0, "tool": 0, "engine": 0, "notRunning": 7 * DAY })
    );
    assert_eq!((&recent["rounds"], &recent["context"]), (&json!(0), &json!([])));
}
