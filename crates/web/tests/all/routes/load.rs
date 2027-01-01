//! The engine's measure of its own load as the pages have it: the requests counted for each route as they are answered,
//! and what the samples say, read by day and by route in the answer of the system with the slots and the works
//! worked out of the works' records.

use axum::routing::get;
use serde_json::json;
use service::sampling::{Cpu, Stretch};
use store::RouteSample;
use web::load::Requests;

use super::*;

/// A day in milliseconds.
const DAY: u64 = 86_400_000;

/// A small router of the routes the tests ask: one with a parameter, one that fails, one that is slow, one that never
/// answers, and a fallback that serves a file of the page, all counted.
fn counted(requests: &Requests) -> Router {
    let router = Router::new()
        .route("/api/v1/works/{work}", get(|| async { "ok" }))
        .route(
            "/broken",
            get(|| async { (StatusCode::INTERNAL_SERVER_ERROR, "it failed") }),
        )
        .route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(250)).await;
                "late"
            }),
        )
        .route("/never", get(std::future::pending::<&'static str>))
        .fallback(|| async { "a file of the page" });
    web::load::counting(router, requests.clone())
}

/// What a route was counted as, without its time: requests, failures, given up.
fn counts(sample: &RouteSample) -> (&str, &str, u64, u64, u64) {
    (
        sample.method.as_str(),
        sample.route.as_str(),
        sample.requests,
        sample.failures,
        sample.aborted,
    )
}

// A request is counted by the route it matched, not by the address: two works are one line. A 5xx is a failure and an
// answered request, and its time is from the engine taking it to its answer. A request for a file of the page matches
// no route and is not counted. What is taken is gone: the next take gives nothing. Fails where the addresses are counted
// apart, a failure is counted as no failure or as no request, a file of the page is counted, or the count is not
// started over.
#[tokio::test(start_paused = true)]
async fn requests_are_counted_by_the_route_they_matched_with_their_failures_and_times() {
    let requests = Requests::default();
    let router = counted(&requests);
    for path in ["/api/v1/works/3", "/api/v1/works/4", "/broken", "/slow", "/index.html"] {
        ask(&router, Method::GET, path).await;
    }
    let taken = requests.take();
    assert_eq!(
        taken.iter().map(counts).collect::<Vec<_>>(),
        [
            ("GET", "/api/v1/works/{work}", 2, 0, 0),
            ("GET", "/broken", 1, 1, 0),
            ("GET", "/slow", 1, 0, 0)
        ]
    );
    let slow = &taken[2];
    assert_eq!(
        (slow.total_ms, slow.max_ms),
        (250, 250),
        "paused time moves by what the handler waits"
    );
    assert_eq!(taken[0].total_ms, 0);
    assert_eq!(requests.take(), Vec::new(), "what is taken starts over");
}

// A request whose answer is never given, as one the page closed the connection of, is counted as given up and in no
// other count, and has no time. Fails where it is counted as answered or as a failure, or where it is not counted.
#[tokio::test(start_paused = true)]
async fn a_request_given_up_before_its_answer_is_counted_apart() {
    let requests = Requests::default();
    let router = counted(&requests);
    let waited = tokio::time::timeout(Duration::from_secs(1), ask(&router, Method::GET, "/never")).await;
    assert!(waited.is_err(), "the request is given no answer");
    let taken = requests.take();
    assert_eq!(
        taken.iter().map(counts).collect::<Vec<_>>(),
        [("GET", "/never", 0, 0, 1)]
    );
    assert_eq!((taken[0].total_ms, taken[0].max_ms), (0, 0));
}

/// The loop with its store's file, the interface over it, and how the samples of the file are read.
async fn sampled_on() -> (Router, Running, service::Handle, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("store.sqlite");
    let store = Store::open(&file).unwrap();
    let (running, _, handle) = running_kept(
        Box::new(store),
        dir,
        Scripted::new(trial_script()).carriers(&crate::routes::projects()),
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = web::load::reading(running.router.clone(), store::Samples::open(&file).unwrap());
    (router, running, handle, file)
}

/// A stretch of a minute that used this much of the processor and was asked these routes.
fn stretch(cpu_ms: u64, routes: Vec<RouteSample>) -> Stretch {
    Stretch {
        span_ms: 60_000,
        cpu_ms,
        routes,
    }
}

// The answer of the system has the load of each day of the weeks given, up to now, the latest first, each with what the
// samples of the day say or none, and each route asked of; the slots and works come from the works' records. A day
// with no sample says none, which is not zero. Fails where a day is cut from the wrong week, where a day without a
// sample says zero, or where what the samples say is put in the wrong day.
#[tokio::test(start_paused = true)]
async fn the_system_gives_the_load_of_each_day_with_what_the_samples_say_and_none_where_it_has_none() {
    let (router, _running, handle, _file) = sampled_on().await;
    tokio::time::advance(Duration::from_millis(2 * DAY + 600_000)).await;
    handle.sampled(stretch(
        900,
        vec![RouteSample {
            method: "GET".to_string(),
            route: "/api/v1/items".to_string(),
            requests: 3,
            failures: 1,
            aborted: 1,
            total_ms: 4_500,
            max_ms: 4_000,
        }],
    ));
    // The loop has taken the sample when it has answered a read that came after it.
    handle.now().await.expect("the loop answers");
    let system = get_json(&router, &format!("/api/v1/system?weeks={START}")).await;
    let load = &system["load"];
    assert_eq!(load["unreadable"], Value::Null, "{load}");
    let days: Vec<u64> = (load["days"].as_array().expect("the days"))
        .iter()
        .map(|day| day["day"].as_u64().expect("a day"))
        .collect();
    assert_eq!(days, [START + 2 * DAY, START + DAY, START]);
    assert_eq!(
        load["days"][1]["recorded"],
        Value::Null,
        "a day with no sample says none: {load}"
    );
    assert_eq!(load["days"][2]["recorded"], Value::Null);
    let recorded = &load["days"][0]["recorded"];
    assert_eq!(
        recorded,
        &json!({
            "minutes": 1, "spanMs": 60_000, "requests": 3, "failures": 1, "aborted": 1, "totalMs": 4_500,
            "cpuMs": 900, "busiestCpuMilli": 15, "loopBusyMs": recorded["loopBusyMs"], "loopLongestMs": recorded["loopLongestMs"]
        })
    );
    assert_eq!(
        load["routes"],
        json!([{
            "method": "GET", "route": "/api/v1/items", "requests": 3, "failures": 1, "aborted": 1,
            "totalMs": 4_500, "maxMs": 4_000
        }])
    );
    assert_eq!(
        load["days"][0]["occupancy"]["takingPeak"], 0,
        "no work held a slot: {load}"
    );
}

// Without a file of samples the answer says so, and the rest of it is whole, the days of the weeks included. Fails where
// the answer fails, or says the load is none.
#[tokio::test(start_paused = true)]
async fn without_samples_the_system_says_it_keeps_none_and_is_whole() {
    let running = running();
    let system = get_json(&running.router, &format!("/api/v1/system?weeks={START}")).await;
    assert_eq!(system["load"]["unreadable"], "the engine keeps no samples of its load");
    assert_eq!(system["load"]["days"][0]["day"], START);
    assert_eq!(system["load"]["days"][0]["recorded"], Value::Null);
    assert_eq!(system["load"]["routes"], json!([]));
    assert_eq!(
        system["spent"]["rounds"], 0,
        "the rest of the answer is whole: {system}"
    );
}

// A file of samples that cannot be read is said beside a whole answer, with why. Fails where the answer fails with it.
#[tokio::test(start_paused = true)]
async fn samples_that_cannot_be_read_are_said_and_the_rest_of_the_system_is_whole() {
    let (router, _running, _handle, file) = sampled_on().await;
    // A file made anew at the path has none of the tables.
    std::fs::remove_file(&file).unwrap();
    let system = get_json(&router, &format!("/api/v1/system?weeks={START}")).await;
    assert!(system["load"]["unreadable"].is_string(), "{system}");
    assert_eq!(system["load"]["routes"], json!([]));
    assert_eq!(system["spent"]["rounds"], 0);
}

/// A processor that has used 500 ms more at each reading.
struct Rising(u64);

impl Cpu for Rising {
    fn used_ms(&mut self) -> Result<u64, String> {
        self.0 += 500;
        Ok(self.0)
    }
}

// What the engine puts on its router to measure its load counts the requests the pages make and, once for each stretch,
// keeps a sample of them with the processor the process used, which the system then gives: a request is counted for
// its route, the first stretch ends a minute after the sampling began, and what the system says of the day holds
// the request and the 500 ms of processor. Fails where the counting is left off the router (no route), where the
// sampling is not started (no sample), or where the samples are not given to the system.
#[tokio::test(start_paused = true)]
async fn the_engine_counts_what_the_pages_ask_and_keeps_a_sample_of_it_each_stretch() {
    let (_, running, handle, file) = sampled_on().await;
    let router = web::load::measuring(
        running.router.clone(),
        store::Samples::open(&file).unwrap(),
        handle.clone(),
        Box::new(Rising(0)),
        Duration::from_secs(60),
    );
    get_json(&router, "/api/v1/engine").await;
    pass(61_000).await;
    handle.now().await.expect("the loop answers");
    let system = get_json(&router, &format!("/api/v1/system?weeks={START}")).await;
    let load = &system["load"];
    assert_eq!(load["unreadable"], Value::Null, "{load}");
    assert_eq!(load["days"][0]["recorded"]["minutes"], 1, "{load}");
    assert_eq!(load["days"][0]["recorded"]["cpuMs"], 500, "{load}");
    assert_eq!(load["days"][0]["recorded"]["requests"], 1, "{load}");
    assert_eq!(
        load["routes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["route"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["/api/v1/engine"],
        "{load}"
    );
}

#[tokio::test(start_paused = true)]
async fn chart_pages_give_only_machine_minutes_in_the_half_open_window() {
    let (router, _running, handle, _) = sampled_on().await;
    handle.builders.configure(&["builder".to_string()].into());
    let mut times = Vec::new();
    for cpu in [1200, 3400, 5600] {
        tokio::time::advance(Duration::from_secs(60)).await;
        handle.builders.sample(
            "builder",
            service::machine::Sample {
                cpu,
                threads: 8,
                load: 120,
                used: 10,
                total: 20,
                stalled: false,
                wait: 4,
                read: 5,
                written: 6,
                free: 7,
            },
        );
        assert!(handle.sampled(stretch(1, vec![])));
        times.push(handle.now().await.unwrap().0);
    }
    let _running_check = handle.builders.running(
        "builder",
        service::machine::Kind::Whole,
        store::WorkNumber(9),
        times[0],
        100,
    );
    let page = get_json(
        &router,
        &format!("/api/v1/system/charts?from={}&before={}", times[1], times[2]),
    )
    .await;
    let machine = &page["machines"]["builder"];
    assert_eq!(machine["since"], times[0] - 60_000);
    assert_eq!(
        machine["minutes"],
        json!([[times[1], 3400, 3400, 120, 8, 10, 20, 0, 4, 4, 5, 6, 7, 1]])
    );
    assert_eq!(machine["checks"][0]["work"], 9);
    assert_eq!(machine["checks"][0]["ran"], Value::Null);
}
