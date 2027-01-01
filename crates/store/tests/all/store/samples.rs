//! What the store keeps of the engine's own load: a sample for each minute with what each route was asked, read back by
//! day and by route through a connection of its own, across an opening.

use store::{KindSample, LaunchRecord, RouteSample, Sample, Samples};
use work::LaunchId;

use super::opening::{bring_in_one_transaction, first_schema_in, migrate_before};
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
        kinds: vec![],
        machines: vec![],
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

/// What the loop took one kind of thing in a sample.
fn took(kind: &str, things: u64, total_ms: u64, max_ms: u64) -> KindSample {
    KindSample {
        kind: kind.to_string(),
        things,
        total_ms,
        max_ms,
    }
}

// The rows by kind are kept with their sample or not at all, and a kind is kept once however many samples name it.
// Fails where the rows are lost, a kind is made again for each sample, or a refused sample leaves a kind or a row.
#[test]
fn the_kinds_of_a_sample_are_kept_with_it_or_not_at_all_and_a_kind_once() {
    let db = Db::new();
    let mut store = db.open();
    launched(&mut store);
    let mut first = sample(START, 1, [7, 5], vec![]);
    first.kinds = vec![took("Read a", 2, 6, 5), took("Done run_tests", 1, 1, 1)];
    store.keep_sample(&first).expect("the sample is kept");
    let mut second = sample(START + 60_000, 1, [2, 2], vec![]);
    second.kinds = vec![took("Read a", 1, 2, 2)];
    store.keep_sample(&second).expect("the sample is kept");
    let mut again = sample(START, 1, [1, 1], vec![]);
    again.kinds = vec![took("Read b", 1, 1, 1)];
    assert!(
        store.keep_sample(&again).is_err(),
        "a second sample at the time is refused"
    );
    // A row the table refuses, its longest over its sum, refuses the sample with it.
    let mut wrong = sample(START + 120_000, 1, [1, 1], vec![]);
    wrong.kinds = vec![took("Read a", 1, 1, 1), took("Read b", 1, 1, 2)];
    assert!(store.keep_sample(&wrong).is_err(), "a longest over the sum");
    assert_eq!(
        rows(
            &db.path,
            "SELECT s.time, k.kind, s.things, s.total_ms, s.max_ms FROM loop_samples s \
             JOIN loop_kinds k ON k.id = s.kind ORDER BY s.time, k.kind"
        ),
        [
            (START, "Done run_tests", [1, 1, 1]),
            (START, "Read a", [2, 6, 5]),
            (START + 60_000, "Read a", [1, 2, 2]),
        ]
        .map(|(time, kind, [things, total, longest])| vec![
            format!("Integer({time})"),
            format!("Text({kind:?})"),
            format!("Integer({things})"),
            format!("Integer({total})"),
            format!("Integer({longest})"),
        ])
    );
    assert_eq!(rows(&db.path, "SELECT count(*) FROM loop_kinds"), [["Integer(2)"]]);
    assert_eq!(rows(&db.path, "SELECT count(*) FROM load_samples"), [["Integer(2)"]]);
}

// A store made before the rows by kind opens with its samples, and they have no row by kind: what their time went to is
// not recorded. Fails where the migration loses a sample, makes rows for it, or does not make the tables.
#[test]
fn a_store_made_before_the_kinds_keeps_its_samples_with_no_rows_by_kind() {
    let file = Connection::open_in_memory().expect("the database opens");
    first_schema_in(&file);
    migrate_before(&file, "202612221300");
    file.execute_batch(
        "INSERT INTO launches (n, time, program) VALUES (1, 1, '0.1.0');
         INSERT INTO load_samples (time, launch, span_ms, cpu_ms, loop_busy_ms, loop_longest_ms, requests, failures, \
         aborted, total_ms) VALUES (2, 1, 60000, 1, 7, 5, 0, 0, 0, 0);",
    )
    .expect("the sample is kept");
    bring_in_one_transaction(&file, None);
    let count = |sql: &str| -> u64 { file.query_row(sql, [], |row| row.get(0)).expect("a count") };
    assert_eq!(count("SELECT count(*) FROM load_samples WHERE loop_busy_ms = 7"), 1);
    assert_eq!(count("SELECT count(*) FROM loop_samples"), 0);
    assert_eq!(count("SELECT count(*) FROM loop_kinds"), 0);
    assert_eq!(count("SELECT count(*) FROM machine_samples"), 0);
}

#[test]
fn machine_minutes_share_the_engine_sample_and_skip_a_silent_minute() {
    let db = Db::new();
    let mut store = db.open();
    launched(&mut store);
    let mut minute = sample(START, 1, [0, 0], vec![]);
    minute.machines.push(store::MachineSample {
        name: "builder".into(),
        cpu: 11,
        peak_cpu: 22,
        load: 33,
        threads: 4,
        used: 5,
        total: 6,
        stalled: true,
        wait: 7,
        peak_wait: 8,
        read: 9,
        written: 10,
        free: 11,
        readings: 12,
    });
    store.keep_sample(&minute).unwrap();
    store.keep_sample(&sample(START + 60_000, 1, [0, 0], vec![])).unwrap();
    drop(store);
    let samples = Samples::open(&db.path).unwrap();
    let (load, machines) = samples.minutes(START, START + DAY).unwrap();
    assert_eq!(load.len(), 2);
    assert_eq!(machines[0].name, "builder");
    assert_eq!(machines[0].since, START.saturating_sub(60_000));
    assert_eq!(machines[0].rows, [[START, 11, 22, 33, 4, 5, 6, 1, 7, 8, 9, 10, 11, 12]]);
}
