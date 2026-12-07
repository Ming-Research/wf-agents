//! `GET /api/v1/works/{work}/usage`: what a work used, worked out by the engine from its records, with a page of its
//! sessions, the latest first.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::routes::{START, get_json, greeted, refused, running};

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
