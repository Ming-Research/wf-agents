//! What the store keeps of the engine's own load: a sample for each minute with what each route was asked, read back by
//! day and by route through a connection of its own, across an opening.

use store::{LaunchRecord, RouteSample, Sample, Samples};
use work::LaunchId;

use super::*;

/// A day in milliseconds.
const DAY: u64 = 86_400_000;

/// The first of two weeks, and the second a week after it.
const WEEK_1: u64 = START;
const WEEK_2: u64 = START + 7 * DAY;

/// A launch that runs on the store, which a sample is of.
fn launched(store: &mut Store) {
    let record = LaunchRecord {
        at: Time(START),
        program: "0.1.0".to_string(),
        settings: None,
        flows: Vec::new(),
    };
    assert_eq!(store.keep_launch(&record), Ok(LaunchId(1)));
}

/// What a route was asked in a sample: requests, failures, given up, milliseconds in all and the longest.
fn route(method: &str, route: &str, counts: [u64; 5]) -> RouteSample {
    let [requests, failures, aborted, total_ms, max_ms] = counts;
    RouteSample {
        method: method.to_string(),
        route: route.to_string(),
        requests,
        failures,
        aborted,
        total_ms,
        max_ms,
    }
}

/// A sample ending at this time of a minute of the first launch that used this much processor and kept the loop busy
/// this long, longest this long, with these routes.
fn sample(time: u64, cpu_ms: u64, busy: [u64; 2], routes: Vec<RouteSample>) -> Sample {
    Sample {
        time: Time(time),
        launch: LaunchId(1),
        span_ms: 60_000,
        cpu_ms,
        loop_busy_ms: busy[0],
        loop_longest_ms: busy[1],
        routes,
    }
}

/// The rows of a query of the file, each as the text of its values.
fn rows(path: &Path, sql: &str) -> Vec<Vec<String>> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db.prepare(sql).expect("the query is made");
    let columns = query.column_count();
    let read = query.query_map([], |row| {
        (0..columns)
            .map(|i| row.get::<_, Value>(i).map(|v| format!("{v:?}")))
            .collect::<Result<Vec<_>, _>>()
    });
    read.expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

/// Four samples: two on the first day of the first week, one on the next, one in the second week.
fn four(store: &mut Store) {
    launched(store);
    let kept = [
        sample(
            WEEK_1 + 3_600_000,
            600,
            [20, 7],
            vec![
                route("GET", "/api/v1/items", [4, 1, 0, 400, 200]),
                route("POST", "/api/v1/items", [1, 0, 0, 30, 30]),
            ],
        ),
        sample(
            WEEK_1 + 7_200_000,
            1_200,
            [50, 30],
            vec![
                route("GET", "/api/v1/items", [2, 0, 1, 100, 70]),
                route("GET", "/api/v1/works/{work}", [3, 0, 0, 90, 50]),
            ],
        ),
        sample(WEEK_1 + DAY + 300_000, 300, [5, 5], vec![]),
        sample(
            WEEK_2 + 600_000,
            6_000,
            [900, 400],
            vec![route("GET", "/api/v1/items", [5, 2, 0, 5_000, 4_000])],
        ),
    ];
    for one in &kept {
        store.keep_sample(one).expect("the sample is kept");
    }
}

// Samples are summed by the day the page cuts, counted from the latest week given that begins at or before them, and
// by route; a sample before the first week is left out; and with no week the days are cut at midnight UTC. A route that
// was asked of is summed over the days and a day with no request has none. Nothing is summed twice. Fails where a day
// is cut from the wrong week, a sum is lost or counted twice, or the span's first week does not bound what is read.
#[test]
fn samples_are_read_back_summed_by_the_day_the_page_cuts_and_by_route_across_an_opening() {
    let db = Db::new();
    four(&mut db.open());
    let samples = Samples::open(&db.path).expect("the samples open");
    let both = samples.read(&[WEEK_1, WEEK_2]).expect("the samples are read");
    let days: Vec<(u64, u64, u64, u64, u64, u64, u64)> = (both.days.iter())
        .map(|d| {
            (
                d.day,
                d.minutes,
                d.requests,
                d.failures,
                d.aborted,
                d.cpu_ms,
                d.busiest_cpu_milli,
            )
        })
        .collect();
    assert_eq!(
        days,
        [
            (WEEK_1, 2, 10, 1, 1, 1_800, 20),
            (WEEK_1 + DAY, 1, 0, 0, 0, 300, 5),
            (WEEK_2, 1, 5, 2, 0, 6_000, 100),
        ]
    );
    let day = &both.days[0];
    assert_eq!(
        (day.span_ms, day.total_ms, day.loop_busy_ms, day.loop_longest_ms),
        (120_000, 620, 70, 30)
    );
    let routes: Vec<(&str, &str, u64, u64, u64, u64, u64)> = (both.routes.iter())
        .map(|r| {
            (
                r.method.as_str(),
                r.route.as_str(),
                r.requests,
                r.failures,
                r.aborted,
                r.total_ms,
                r.max_ms,
            )
        })
        .collect();
    assert_eq!(
        routes,
        [
            ("GET", "/api/v1/items", 11, 3, 1, 5_500, 4_000),
            ("GET", "/api/v1/works/{work}", 3, 0, 0, 90, 50),
            ("POST", "/api/v1/items", 1, 0, 0, 30, 30),
        ]
    );
    // Only the second week: what came before it is not read.
    let late = samples.read(&[WEEK_2]).expect("the samples are read");
    assert_eq!(late.days.iter().map(|d| d.day).collect::<Vec<_>>(), [WEEK_2]);
    assert_eq!(late.routes.len(), 1, "{:?}", late.routes);
    // With no week the days are cut at midnight UTC, which START is not on.
    let all = samples.read(&[]).expect("the samples are read");
    let cut = |at: u64| at / DAY * DAY;
    let first = cut(WEEK_1 + 3_600_000);
    assert_ne!(first, WEEK_1, "the test's start is not at midnight");
    assert!(
        all.days.iter().any(|d| d.day == first && d.minutes == 2),
        "{:?}",
        all.days
    );
}

// A sample keeps beside its routes' rows the sum of what they hold, and a minute asked of nothing keeps zeros, because the
// engine ran and counted none. The days' request figures are read from these sums. Fails where a sum is of one route
// only, is not kept, or is left out of a minute with no route.
#[test]
fn a_sample_keeps_the_sum_of_what_its_routes_hold() {
    let db = Db::new();
    four(&mut db.open());
    let text = |counts: [u64; 5]| counts.map(|n| format!("Integer({n})")).to_vec();
    assert_eq!(
        rows(
            &db.path,
            "SELECT time, requests, failures, aborted, total_ms FROM load_samples ORDER BY time"
        ),
        [
            text([WEEK_1 + 3_600_000, 5, 1, 0, 430]),
            text([WEEK_1 + 7_200_000, 5, 0, 1, 190]),
            text([WEEK_1 + DAY + 300_000, 0, 0, 0, 0]),
            text([WEEK_2 + 600_000, 5, 2, 0, 5_000]),
        ]
    );
}

// A route is kept once however many samples name it, and a sample at a time that has one is refused with none of its
// routes kept, so that nothing is counted twice. Fails where a route is made again for each sample, or where a refused
// sample leaves its routes behind.
#[test]
fn a_route_is_kept_once_and_a_sample_at_a_time_that_has_one_is_refused_whole() {
    let db = Db::new();
    let mut store = db.open();
    four(&mut store);
    assert_eq!(
        rows(&db.path, "SELECT method, route FROM request_routes ORDER BY id"),
        [
            ["Text(\"GET\")", "Text(\"/api/v1/items\")"],
            ["Text(\"POST\")", "Text(\"/api/v1/items\")"],
            ["Text(\"GET\")", "Text(\"/api/v1/works/{work}\")"],
        ]
    );
    let again = sample(
        WEEK_1 + 3_600_000,
        1,
        [1, 1],
        vec![route("GET", "/api/v1/new", [1, 0, 0, 1, 1])],
    );
    assert!(
        store.keep_sample(&again).is_err(),
        "a second sample at the time is refused"
    );
    assert_eq!(
        rows(&db.path, "SELECT count(*) FROM request_routes"),
        [["Integer(3)"]],
        "a refused sample leaves no route"
    );
    assert_eq!(rows(&db.path, "SELECT count(*) FROM load_samples"), [["Integer(4)"]]);
}

// A sample names a launch the store keeps, and a route cannot have failed more than it was answered. Fails where either
// is kept.
#[test]
fn a_sample_of_a_launch_not_kept_or_with_more_failures_than_requests_is_refused() {
    let db = Db::new();
    let mut store = db.open();
    assert!(
        store.keep_sample(&sample(START, 1, [0, 0], vec![])).is_err(),
        "no launch is kept"
    );
    launched(&mut store);
    let wrong = sample(START, 1, [0, 0], vec![route("GET", "/api/v1/items", [1, 2, 0, 5, 5])]);
    assert!(store.keep_sample(&wrong).is_err(), "more failures than requests");
    assert_eq!(rows(&db.path, "SELECT count(*) FROM load_samples"), [["Integer(0)"]]);
    let mut empty = sample(START, 1, [0, 0], vec![]);
    empty.span_ms = 0;
    assert!(store.keep_sample(&empty).is_err(), "a stretch of no time");
}
