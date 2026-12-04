//! One measurement, run once and removed in the change that records its numbers: what each part of a read of eight weeks
//! of the samples takes in a store that holds a year of them, and what a change of the tables or of the SQL would take
//! off it. Each test builds its own rows, so that none is near the time one test is given.

use std::time::Instant;

use store::LaunchRecord;

use super::*;

const DAY: u64 = 86_400_000;
/// The minutes of the year before the eight weeks that are read: the weeks are the last 56 days of the year.
const BEFORE: u64 = 309 * 1440;
const YEAR: u64 = 365 * 1440;

/// The SQL of the day a `time` falls in, as the store cuts it from these week starts.
fn day_of(weeks: &[u64]) -> String {
    let mut sql = String::from("CASE");
    for start in weeks.iter().rev() {
        sql.push_str(&format!(
            " WHEN time >= {start} THEN {start} + (time - {start}) / {DAY} * {DAY}"
        ));
    }
    sql.push_str(&format!(" ELSE time / {DAY} * {DAY} END"));
    sql
}

/// The week starts of the eight weeks that are read.
fn weeks() -> Vec<u64> {
    (0..8).map(|k| START + (309 + 7 * k) * DAY).collect()
}

/// A store with a launch, ten routes, and a sample of each minute from `first` to the end of the year, each with a row
/// of requests for every route.
fn built(db: &Db, first: u64) -> (Connection, String) {
    let mut store = db.open();
    let record = LaunchRecord {
        at: Time(START),
        program: "0.1.0".to_string(),
        settings: None,
        flows: Vec::new(),
    };
    store.keep_launch(&record).expect("the launch is kept");
    drop(store);
    let began = Instant::now();
    let conn = Connection::open(&db.path).expect("the database opens");
    conn.execute_batch(
        "INSERT INTO request_routes (method, route) VALUES ('GET','/a'),('GET','/b'),('GET','/c'),('GET','/d'),('GET','/e'),\
         ('GET','/f'),('GET','/g'),('GET','/h'),('POST','/a'),('POST','/b');",
    )
    .expect("the routes are kept");
    conn.execute_batch(&format!(
        "WITH RECURSIVE n(i) AS (SELECT {first} UNION ALL SELECT i + 1 FROM n WHERE i < {}) \
         INSERT INTO load_samples (time, launch, span_ms, cpu_ms, loop_busy_ms, loop_longest_ms) \
         SELECT {START} + i * 60000, 1, 60000, 20000, 10000, 500 FROM n;",
        YEAR - 1
    ))
    .expect("the samples are kept");
    conn.execute_batch(
        "INSERT INTO request_samples (time, route, requests, failures, aborted, total_ms, max_ms) \
         SELECT l.time, r.id, 5, 0, 0, 500, 300 FROM load_samples l, request_routes r;",
    )
    .expect("the requests are kept");
    (conn, format!("building the rows took {:?}", began.elapsed()))
}

/// Runs a query three times and gives how long each took and how many rows it gave.
fn timed(db: &Connection, sql: &str) -> Vec<(u128, usize)> {
    let from = weeks()[0];
    (0..3)
        .map(|_| {
            let began = Instant::now();
            let mut statement = db.prepare(sql).expect("the query is prepared");
            let rows = statement
                .query_map([from], |row| row.get::<_, i64>(0))
                .expect("the query runs")
                .count();
            (began.elapsed().as_millis(), rows)
        })
        .collect()
}

fn load_per_day(day: &str) -> String {
    format!(
        "SELECT day, count(*), sum(span_ms), sum(cpu_ms), max(cpu_ms * 1000 / span_ms), sum(loop_busy_ms), \
         max(loop_longest_ms) FROM (SELECT {day} AS day, span_ms, cpu_ms, loop_busy_ms, loop_longest_ms \
         FROM load_samples WHERE time >= ?1) GROUP BY day"
    )
}

fn requests_per_day(day: &str, table: &str) -> String {
    format!(
        "SELECT day, sum(requests), sum(failures), sum(aborted), sum(total_ms) FROM (SELECT {day} AS day, \
         requests, failures, aborted, total_ms FROM {table} WHERE time >= ?1) GROUP BY day"
    )
}

fn routes_joined(table: &str) -> String {
    format!(
        "SELECT r.method, r.route, sum(s.requests), sum(s.failures), sum(s.aborted), sum(s.total_ms), \
         max(s.max_ms) FROM {table} s JOIN request_routes r ON r.id = s.route WHERE s.time >= ?1 \
         GROUP BY s.route ORDER BY r.method, r.route"
    )
}

fn routes_grouped_then_joined(table: &str) -> String {
    format!(
        "SELECT r.method, r.route, s.requests, s.failures, s.aborted, s.total_ms, s.max_ms FROM \
         (SELECT route, sum(requests) AS requests, sum(failures) AS failures, sum(aborted) AS aborted, \
         sum(total_ms) AS total_ms, max(max_ms) AS max_ms FROM {table} WHERE time >= ?1 GROUP BY route) s \
         JOIN request_routes r ON r.id = s.route ORDER BY r.method, r.route"
    )
}

#[test]
fn measure_the_days_of_eight_weeks_in_a_year_of_samples() {
    let db = Db::new();
    let (conn, building) = built(&db, 0);
    let day = day_of(&weeks());
    let said = [
        ("load per day (now)", timed(&conn, &load_per_day(&day))),
        (
            "requests per day (now)",
            timed(&conn, &requests_per_day(&day, "request_samples")),
        ),
    ];
    panic!("(ms, rows) of three runs each: {said:?}; {building}");
}

#[test]
fn measure_the_routes_of_eight_weeks_in_a_year_of_samples() {
    let db = Db::new();
    let (conn, building) = built(&db, 0);
    let said = [
        ("routes joined (now)", timed(&conn, &routes_joined("request_samples"))),
        (
            "routes grouped then joined (now)",
            timed(&conn, &routes_grouped_then_joined("request_samples")),
        ),
    ];
    panic!("(ms, rows) of three runs each: {said:?}; {building}");
}

#[test]
fn measure_the_fixes_on_the_eight_weeks_alone() {
    let db = Db::new();
    let (conn, building) = built(&db, BEFORE);
    let copying = Instant::now();
    conn.execute_batch(
        "CREATE TABLE rs2 (time INTEGER NOT NULL, route INTEGER NOT NULL, requests INTEGER NOT NULL, \
         failures INTEGER NOT NULL, aborted INTEGER NOT NULL, total_ms INTEGER NOT NULL, max_ms INTEGER NOT NULL, \
         PRIMARY KEY (time, route)) WITHOUT ROWID; \
         INSERT INTO rs2 SELECT * FROM request_samples ORDER BY time, route; \
         CREATE TABLE ls2 (time INTEGER PRIMARY KEY, span_ms INTEGER NOT NULL, cpu_ms INTEGER NOT NULL, \
         loop_busy_ms INTEGER NOT NULL, loop_longest_ms INTEGER NOT NULL, requests INTEGER NOT NULL, \
         failures INTEGER NOT NULL, aborted INTEGER NOT NULL, total_ms INTEGER NOT NULL); \
         INSERT INTO ls2 SELECT l.time, l.span_ms, l.cpu_ms, l.loop_busy_ms, l.loop_longest_ms, sum(r.requests), \
         sum(r.failures), sum(r.aborted), sum(r.total_ms) FROM load_samples l JOIN request_samples r ON r.time = l.time \
         GROUP BY l.time ORDER BY l.time;",
    )
    .expect("the variants are kept");
    let copied = copying.elapsed();
    let day = day_of(&weeks());
    let said = [
        (
            "requests per day (now)",
            timed(&conn, &requests_per_day(&day, "request_samples")),
        ),
        (
            "requests per day (clustered)",
            timed(&conn, &requests_per_day(&day, "rs2")),
        ),
        (
            "load and requests per day (summed beside)",
            timed(
                &conn,
                &format!(
                    "SELECT day, count(*), sum(span_ms), sum(cpu_ms), max(cpu_ms * 1000 / span_ms), \
                     sum(loop_busy_ms), max(loop_longest_ms), sum(requests), sum(failures), sum(aborted), sum(total_ms) \
                     FROM (SELECT {day} AS day, span_ms, cpu_ms, loop_busy_ms, loop_longest_ms, requests, failures, \
                     aborted, total_ms FROM ls2 WHERE time >= ?1) GROUP BY day"
                ),
            ),
        ),
        ("routes joined (now)", timed(&conn, &routes_joined("request_samples"))),
        ("routes joined (clustered)", timed(&conn, &routes_joined("rs2"))),
        (
            "routes grouped then joined (now)",
            timed(&conn, &routes_grouped_then_joined("request_samples")),
        ),
        (
            "routes grouped then joined (clustered)",
            timed(&conn, &routes_grouped_then_joined("rs2")),
        ),
    ];
    panic!("(ms, rows) of three runs each: {said:?}; {building}; making the variants took {copied:?}");
}
