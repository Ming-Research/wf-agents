//! What the engine measured of its own load, a sample for each minute it ran: the processor its process used, how long
//! its loop was busy, in all and on each kind of thing it took, and, for each route of the owner's pages, how many requests were answered, failed or given up and
//! how long they took. A sample is the installation's and no work's. The rows are only added to; a minute the engine did
//! not run has none, and is not recorded rather than zero.
//!
//! The samples are written by the engine's loop with its store ([`crate::Storage::keep_sample`]) and read, summed by day
//! and by route, through a connection of their own beside the loop ([`Samples`]), as the talks are, so that a read of
//! many rows does not hold the loop. A sample keeps, beside the rows of its routes, the sum of what they hold, because
//! summing the rows of eight weeks for each day took 191 ms where summing the samples took 25 ms (data:
//! `research/engine-load-read-measured.md`).

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};
use work::{LaunchId, Time};

use crate::{Fault, cached, execute};

/// How long a day is, in milliseconds.
const DAY: u64 = 86_400_000;

/// What the pages asked of one route in the stretch of a sample ([`Sample::routes`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteSample {
    /// The HTTP method, as its name is written.
    pub method: String,
    /// The route as the router's table gives it, with the names of its parameters in braces.
    pub route: String,
    /// How many requests were answered.
    pub requests: u64,
    /// How many of them were answered with a fault of the engine's (5xx).
    pub failures: u64,
    /// How many were given up before any answer was given; they are in no other count.
    pub aborted: u64,
    /// How long the answered ones took in all, in milliseconds.
    pub total_ms: u64,
    /// How long the longest answered one took, in milliseconds.
    pub max_ms: u64,
}

/// What the engine's loop took the things of one kind in the stretch of a sample ([`Sample::kinds`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KindSample {
    /// The kind of thing, in words the engine's code fixes.
    pub kind: String,
    /// How many things of it the loop took.
    pub things: u64,
    /// How long they took in all, in milliseconds.
    pub total_ms: u64,
    /// How long the longest of them took, in milliseconds.
    pub max_ms: u64,
}

/// What the engine measured of its load over one stretch of about a minute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    /// When the stretch ended, by the engine's loop.
    pub time: Time,
    /// The launch of the engine that measured it.
    pub launch: LaunchId,
    /// How long the stretch was, by a clock that does not jump.
    pub span_ms: u64,
    /// The processor time the engine's own process used in the stretch.
    pub cpu_ms: u64,
    /// How long the engine's loop took what came to it in the stretch.
    pub loop_busy_ms: u64,
    /// The longest the loop took one thing.
    pub loop_longest_ms: u64,
    /// What each route that was asked of in the stretch had asked of it.
    pub routes: Vec<RouteSample>,
    /// What the loop took each kind of thing it took in the stretch.
    pub kinds: Vec<KindSample>,
}

/// Keeps a sample, the route rows and the kind rows it names, in one transaction the caller holds.
pub(crate) fn keep(db: &Connection, sample: &Sample) -> Result<(), Fault> {
    let summed = |of: fn(&RouteSample) -> u64| -> u64 { sample.routes.iter().map(of).sum() };
    execute(
        db,
        "INSERT INTO load_samples (time, launch, span_ms, cpu_ms, loop_busy_ms, loop_longest_ms, requests, failures, \
         aborted, total_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            sample.time.0,
            sample.launch.0,
            sample.span_ms,
            sample.cpu_ms,
            sample.loop_busy_ms,
            sample.loop_longest_ms,
            summed(|route| route.requests),
            summed(|route| route.failures),
            summed(|route| route.aborted),
            summed(|route| route.total_ms)
        ],
    )?;
    for route in &sample.routes {
        execute(
            db,
            "INSERT INTO request_routes (method, route) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            params![route.method, route.route],
        )?;
        let id: u64 = cached(db, "SELECT id FROM request_routes WHERE method = ?1 AND route = ?2")?
            .query_row(params![route.method, route.route], |row| row.get(0))?;
        execute(
            db,
            "INSERT INTO request_samples (time, route, requests, failures, aborted, total_ms, max_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                sample.time.0,
                id,
                route.requests,
                route.failures,
                route.aborted,
                route.total_ms,
                route.max_ms
            ],
        )?;
    }
    for kind in &sample.kinds {
        execute(
            db,
            "INSERT INTO loop_kinds (kind) VALUES (?1) ON CONFLICT DO NOTHING",
            params![kind.kind],
        )?;
        let id: u64 =
            cached(db, "SELECT id FROM loop_kinds WHERE kind = ?1")?.query_row(params![kind.kind], |row| row.get(0))?;
        execute(
            db,
            "INSERT INTO loop_samples (time, kind, things, total_ms, max_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![sample.time.0, id, kind.things, kind.total_ms, kind.max_ms],
        )?;
    }
    Ok(())
}

/// What was measured on one day, summed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SampledDay {
    /// When the day begins.
    pub day: u64,
    /// How many samples the day has.
    pub minutes: u64,
    /// How long the samples cover in all, in milliseconds.
    pub span_ms: u64,
    pub requests: u64,
    pub failures: u64,
    pub aborted: u64,
    pub total_ms: u64,
    pub cpu_ms: u64,
    /// The processor of the busiest sample, in thousandths of a core: its processor time over its span.
    pub busiest_cpu_milli: u64,
    pub loop_busy_ms: u64,
    pub loop_longest_ms: u64,
}

/// What the pages asked of one route over a span, summed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampledRoute {
    pub method: String,
    pub route: String,
    pub requests: u64,
    pub failures: u64,
    pub aborted: u64,
    pub total_ms: u64,
    pub max_ms: u64,
}

/// What was measured over a span: day by day and route by route.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sampled {
    /// The days that have a sample, the earliest first.
    pub days: Vec<SampledDay>,
    /// The routes that were asked of, in the order of their method and route.
    pub routes: Vec<SampledRoute>,
}

/// The samples of the installation, read through connections of their own to the store's file.
#[derive(Clone, Debug)]
pub struct Samples {
    path: PathBuf,
}

/// The SQL of the day a `time` falls in: counted in whole days from the latest of these week starts that is at or
/// before it, or from the start of 1970 where there is none, as the page cuts its days.
fn day_of(weeks: &[u64]) -> String {
    let mut starts = weeks.to_vec();
    starts.sort_unstable();
    starts.dedup();
    if starts.is_empty() {
        return format!("time / {DAY} * {DAY}");
    }
    let mut sql = String::from("CASE");
    for start in starts.iter().rev() {
        sql.push_str(&format!(
            " WHEN time >= {start} THEN {start} + (time - {start}) / {DAY} * {DAY}"
        ));
    }
    sql.push_str(&format!(" ELSE time / {DAY} * {DAY} END"));
    sql
}

impl Samples {
    /// Minute points for the System charts, in time order. The HTTP reader bounds each page.
    /// Each row holds time, span, CPU, loop busy and longest times, requests, failures and aborts.
    pub fn minutes(&self, from: u64, until: u64) -> Result<Vec<[u64; 8]>, Fault> {
        let db = self.connect()?;
        let mut query = db.prepare(
            "SELECT time, span_ms, cpu_ms, loop_busy_ms, loop_longest_ms, \
            requests, failures, aborted FROM load_samples WHERE time >= ?1 AND time < ?2 ORDER BY time",
        )?;
        let rows = query.query_map([from, until], |r| {
            Ok([
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ])
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Opens the store's file for the samples. The file is the store's: one whose migrations done are not the program's
    /// is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<Samples, Fault> {
        let samples = Samples {
            path: path.as_ref().to_path_buf(),
        };
        crate::migrate::check_current(&samples.connect()?)?;
        Ok(samples)
    }

    /// A connection of its own to the file ([`crate::connect`]).
    fn connect(&self) -> Result<Connection, Fault> {
        crate::connect(&self.path)
    }

    /// What was measured from the first of these weeks on, or all that was where none is given: each day counted from the
    /// latest week that begins at or before it, and each route.
    pub fn read(&self, weeks: &[u64]) -> Result<Sampled, Fault> {
        let db = self.connect()?;
        // default: with no week given the span is all time, which begins with the year 1970.
        let from = weeks.iter().copied().min().unwrap_or(0);
        let day = day_of(weeks);
        let mut loads = db.prepare(&format!(
            "SELECT day, count(*), sum(span_ms), sum(cpu_ms), max(cpu_ms * 1000 / span_ms), sum(loop_busy_ms), \
             max(loop_longest_ms), sum(requests), sum(failures), sum(aborted), sum(total_ms) FROM (SELECT {day} AS day, \
             span_ms, cpu_ms, loop_busy_ms, loop_longest_ms, requests, failures, aborted, total_ms \
             FROM load_samples WHERE time >= ?1) GROUP BY day ORDER BY day"
        ))?;
        let days = loads
            .query_map([from], |row| {
                Ok(SampledDay {
                    day: row.get(0)?,
                    minutes: row.get(1)?,
                    span_ms: row.get(2)?,
                    cpu_ms: row.get(3)?,
                    busiest_cpu_milli: row.get(4)?,
                    loop_busy_ms: row.get(5)?,
                    loop_longest_ms: row.get(6)?,
                    requests: row.get(7)?,
                    failures: row.get(8)?,
                    aborted: row.get(9)?,
                    total_ms: row.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut routes = db.prepare(
            "SELECT r.method, r.route, s.requests, s.failures, s.aborted, s.total_ms, s.max_ms FROM \
             (SELECT route, sum(requests) AS requests, sum(failures) AS failures, sum(aborted) AS aborted, \
             sum(total_ms) AS total_ms, max(max_ms) AS max_ms FROM request_samples WHERE time >= ?1 GROUP BY route) s \
             JOIN request_routes r ON r.id = s.route ORDER BY r.method, r.route",
        )?;
        let routes = routes
            .query_map([from], |row| {
                Ok(SampledRoute {
                    method: row.get(0)?,
                    route: row.get(1)?,
                    requests: row.get(2)?,
                    failures: row.get(3)?,
                    aborted: row.get(4)?,
                    total_ms: row.get(5)?,
                    max_ms: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Sampled { days, routes })
    }
}
