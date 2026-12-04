//! One measurement, run once and removed in the change that records its numbers: what a read of eight weeks of the
//! samples takes in a store that holds a year of them.

use std::time::Instant;

use store::{LaunchRecord, Samples};

use super::*;

const DAY: u64 = 86_400_000;

#[test]
fn measure_the_read_of_eight_weeks_in_a_year_of_samples() {
    let db = Db::new();
    let mut store = db.open();
    let record = LaunchRecord {
        at: Time(START),
        program: "0.1.0".to_string(),
        settings: None,
        flows: Vec::new(),
    };
    store.keep_launch(&record).expect("the launch is kept");
    drop(store);
    let built = Instant::now();
    let conn = Connection::open(&db.path).expect("the database opens");
    conn.execute_batch(
        "INSERT INTO request_routes (method, route) VALUES ('GET','/a'),('GET','/b'),('GET','/c'),('GET','/d'),('GET','/e'),\
         ('GET','/f'),('GET','/g'),('GET','/h'),('POST','/a'),('POST','/b');",
    )
    .expect("the routes are kept");
    conn.execute_batch(&format!(
        "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 525599) \
         INSERT INTO load_samples (time, launch, span_ms, cpu_ms, loop_busy_ms, loop_longest_ms, requests, failures, \
         aborted, total_ms) SELECT {START} + i * 60000, 1, 60000, 20000, 10000, 500, 50, 0, 0, 5000 FROM n;"
    ))
    .expect("the samples are kept");
    conn.execute_batch(
        "INSERT INTO request_samples (time, route, requests, failures, aborted, total_ms, max_ms) \
         SELECT l.time, r.id, 5, 0, 0, 500, 300 FROM load_samples l, request_routes r;",
    )
    .expect("the requests are kept");
    drop(conn);
    let building = built.elapsed();
    let weeks: Vec<u64> = (0..8).map(|k| START + (309 + 7 * k) * DAY).collect();
    let samples = Samples::open(&db.path).expect("the samples open");
    let mut took = Vec::new();
    for _ in 0..3 {
        let began = Instant::now();
        let read = samples.read(&weeks).expect("the samples are read");
        took.push((began.elapsed().as_millis(), read.days.len(), read.routes.len()));
    }
    panic!("measured (ms, days, routes) of three reads: {took:?}; building the rows took {building:?}");
}
