//! The System charts read one interval at a time. The tables have a limit on their rows,
//! so they cannot tell the page how many events fell in each interval. Here the page
//! gets the instants, counts and references, never the input or output of a round.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::rejection::{ExtensionRejection, QueryRejection};
use axum::extract::{Extension, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use decide::RunId;
use driver::Driver;
use driver::requests::covered;
use serde::{Deserialize, Serialize};
use service::Handle;
use work::{Time, Work};

use super::WaitReason;
use super::part::{Cause, Ended, Of, Part, Parts};
use super::taken::{BesideKind, Reading, Taken};
use crate::interface::{fail, refused};
use crate::works::{Broken, Failure, Spent};

const DAY: u64 = 86_400_000;

#[derive(Deserialize)]
pub(crate) struct Window {
    before: Option<u64>,
    from: Option<u64>,
}

#[derive(Serialize, Default)]
struct Page {
    first: u64,
    from: u64,
    until: u64,
    works: Vec<Series>,
    load: Vec<[u64; 8]>,
    load_error: Option<String>,
}

// Repeated rows use fixed columns. The browser names them in the chart reader.
// A charge is time, millionths of a dollar, fresh input, compactions, rounds, unpriced calls, output tokens, calls
// whose tokens are not all known.
type Charge = (u64, u64, u64, u32, usize, usize, u64, usize);
// A round is end, program, cache reads, fresh input, added context, compactions,
// reason for a new session, whether the line is known and whether the round's tokens are all counted.
type Round = (
    u64,
    String,
    u64,
    u64,
    Option<u64>,
    u32,
    Option<&'static str>,
    bool,
    bool,
);
// A failed or returned round is time, run, round, cell, cost, failure and send-back reasons.
type Issue = (u64, u64, usize, String, Option<u64>, Option<Failure>, Vec<String>);
// A check is the reading time, whether full, and the failed steps and workflow run, if any.
type Check = (u64, bool, Vec<String>, Option<u64>);

#[derive(Default, Serialize)]
struct Series {
    work: u64,
    item: u64,
    project: Option<String>,
    pull_url: Option<String>,
    charges: Vec<Charge>,
    agents: Vec<Round>,
    issues: Vec<Issue>,
    checks: Vec<Check>,
    running: Vec<(u64, u64)>,
    waits: Vec<(u64, u64, Option<WaitReason>)>,
    merged: Option<Merge>,
}

#[derive(Serialize)]
struct Merge {
    at: u64,
    pull: Option<u64>,
    queue: Option<u64>,
    fast: Vec<u64>,
    full: Option<u64>,
    spent: Spent,
    elapsed: Option<u64>,
    delivery: Option<u64>,
    agent: Option<u64>,
    programs: BTreeSet<String>,
    compactions: u64,
}

pub(crate) async fn read(
    State(handle): State<Handle>,
    parts: Arc<Mutex<Parts>>,
    query: Result<Query<Window>, QueryRejection>,
    samples: Result<Extension<store::Samples>, ExtensionRejection>,
) -> Response {
    // default: refuse an invalid window before reading any records.
    let Ok(Query(window)) = query else {
        return fail(
            StatusCode::BAD_REQUEST,
            "The chart dates must be milliseconds since 1970.".to_string(),
        );
    };
    if matches!((window.from,window.before),(Some(a),Some(b)) if a>=b) {
        return fail(
            StatusCode::BAD_REQUEST,
            "The chart must end after it starts.".to_string(),
        );
    }
    let read = move |driver: &Driver, now: Time| {
        // default: recover the same revision-checked parts after a poisoned lock.
        let mut parts = parts.lock().unwrap_or_else(PoisonError::into_inner);
        page(driver, &mut parts, now, window)
    };
    let mut result = match handle.read_at(read).await {
        Ok(Ok(result)) => result,
        Ok(Err(broken)) => return fail(StatusCode::INTERNAL_SERVER_ERROR, broken.0),
        Err(refusal) => return refused(&refusal),
    };
    let (from, until) = (result.from, result.until);
    match samples {
        Ok(Extension(samples)) => match tokio::task::spawn_blocking(move || samples.minutes(from, until)).await {
            Ok(Ok(rows)) => result.load = rows,
            Ok(Err(e)) => result.load_error = Some(e.to_string()),
            Err(e) => result.load_error = Some(e.to_string()),
        },
        // default: a server without the sample store can still give all the other charts.
        Err(_) => result.load_error = Some("The engine keeps no load samples.".to_string()),
    }
    Json(result).into_response()
}

fn page(driver: &Driver, parts: &mut Parts, now: Time, window: Window) -> Result<Page, Broken> {
    parts.bring_up(driver, now)?;
    // default: a first read ends now. An earlier page ends just before the next one starts.
    let until = window.before.map_or(now.0, |t| t.min(now.0));
    // default: the first view shows the last day. A request for more history reads at most a week.
    let from = window.from.map_or_else(
        || until.saturating_sub(DAY),
        |t| t.max(until.saturating_sub(7 * DAY)).min(until),
    );
    // default: an empty installation has no earlier page.
    let first = parts.kept.values().map(|(_, _, p)| p.work_added).min().unwrap_or(until);
    let mut page = Page {
        first,
        from,
        until,
        ..Page::default()
    };
    for id in parts.reaching(Some(from)) {
        let part = parts.part(id);
        if part.work_added >= until {
            continue;
        }
        let Some(taken) = Taken::read(driver, id, part, from)? else {
            continue;
        };
        let series = series(part, &taken, from, until);
        if series.merged.is_some()
            || !series.charges.is_empty()
            || !series.agents.is_empty()
            || !series.issues.is_empty()
            || !series.checks.is_empty()
            || !series.running.is_empty()
            || !series.waits.is_empty()
        {
            page.works.push(series)
        }
    }
    Ok(page)
}

fn fresh(s: &Spent) -> u64 {
    s.input_tokens + s.cache_written_tokens + s.unsplit_tokens
}

pub(super) fn why(reason: &work::Why) -> Option<&'static str> {
    use work::Why;
    Some(match reason {
        Why::Limit { .. } => "Limit",
        Why::Program { .. } => "Program",
        Why::Model { .. } => "Model",
        Why::Changed { .. } => "Changed",
        Why::Account { .. } => "Account",
        Why::Owner => "Owner",
        Why::Batch => "New batch",
        Why::Architect => "Architect",
        Why::Flagged => "Flagged",
        Why::Guarded => "Guarded",
        Why::TooLong => "TooLong",
        Why::Lost => "Lost",
        Why::Compacted => return None,
    })
}

fn series(part: &Part, taken: &Taken, from: u64, until: u64) -> Series {
    let mut data = Series {
        work: part.work,
        item: part.item,
        project: part.project.clone(),
        pull_url: taken.pull_url.clone(),
        ..Series::default()
    };
    let within = |at| from <= at && at < until;
    let span = part.in_span(Some(from));
    let mut pings = BTreeMap::<u64, u32>::new();
    for ping in taken.beside_from(from) {
        if within(ping.at) && matches!(ping.kind, BesideKind::Ping { .. }) {
            *pings.entry(ping.at).or_default() += ping.compactions
        }
    }
    for &(at, kind, spent) in span.beside {
        if within(at) {
            // Forks cannot compact. Count all pings at a shared instant together.
            let k = if kind == work::BesideKind::Ping {
                // default: the first ping at this instant already counted all its compactions.
                pings.remove(&at).unwrap_or(0)
            } else {
                0
            };
            data.charges.push((
                at,
                spent.usd_micros,
                fresh(&spent),
                k,
                0,
                spent.unpriced,
                spent.output_tokens,
                spent.uncounted,
            ))
        }
    }
    for &(start, end) in part.running_from(Some(from)) {
        // default: a stretch still open runs to the end of this page.
        let end = end.unwrap_or(until).min(until);
        if start.max(from) < end {
            data.running.push((start.max(from), end))
        }
    }
    for stop in part.stops_from(Some(from)) {
        let a = stop.from.max(from);
        let b = if stop.open { until } else { stop.until.min(until) };
        if a < b {
            let cause = match stop.cause {
                Cause::Wait(c) => Some(c),
                Cause::Unseparated => None,
            };
            data.waits.push((a, b, cause))
        }
    }
    for (i, entry) in span.runs {
        let Of::Round(index) = entry else { continue };
        let run = &part.runs[i];
        let r = &run.rounds[index];
        let cost = r.spent.filter(|s| s.unpriced == 0).map(|s| s.usd_micros);
        if within(r.began)
            && let Some(reasons) = &r.sent_back
        {
            data.issues.push((
                r.began,
                run.run,
                r.number,
                run.cell.clone(),
                cost,
                None,
                reasons.iter().map(|u| u.key.clone()).collect(),
            ))
        }
        let (Some(at), Some(s)) = (r.ended, r.spent) else {
            continue;
        };
        if !within(at) {
            continue;
        }
        if let Some((_, failure)) = &r.failed {
            data.issues.push((
                at,
                run.run,
                r.number,
                run.cell.clone(),
                cost,
                Some(*failure),
                Vec::new(),
            ))
        }
        let took = taken.round(i, index);
        // default: a round of which nothing was kept used no program session.
        let k = took.map_or(0, |took| took.compactions);
        data.charges.push((
            at,
            s.usd_micros,
            fresh(&s),
            k,
            1,
            s.unpriced,
            s.output_tokens,
            s.uncounted,
        ));
        // A round of the engine's own has no try, and is no agent's.
        let Some((took, on)) = took.and_then(|took| Some((took, took.on.as_ref()?))) else {
            continue;
        };
        data.agents.push((
            at,
            on.program.clone(),
            s.cached_tokens,
            fresh(&s),
            took.added,
            k,
            took.change,
            took.line,
            s.uncounted == 0,
        ));
    }
    let merged = match &part.ending {
        Some(Ended::Merged { at, spent, .. }) if within(*at) => {
            taken.merged.as_ref().map(|merged| (*at, *spent, merged))
        }
        _ => None,
    };
    let since = if merged.is_some() { 0 } else { from };
    let times = checks(taken.readings_from(since), until, from, &mut data.checks);
    if let Some((at, spent, merged)) = merged {
        data.merged = Some(Merge {
            at,
            // The pull request that brought it to main, which is not its own where it was merged outside the engine.
            pull: part.merged_outside.as_ref().map(|(pull, ..)| *pull).or(part.pull),
            queue: merged.queue,
            fast: times.fast,
            full: times.full.and_then(|(_, d)| d),
            spent,
            elapsed: merged.elapsed,
            delivery: merged.delivery,
            agent: merged.agent,
            programs: merged.programs.clone(),
            compactions: merged.compactions,
        })
    }
    data
}

#[derive(Default)]
struct Durations {
    fast: Vec<u64>,
    full: Option<(u64, Option<u64>)>,
}

/// What the readings of the runs of one request of checks say together.
#[derive(Clone, Default)]
pub(super) struct Request {
    pub(super) at: u64,
    first: Option<u64>,
    last: Option<u64>,
    incomplete: bool,
    failed: BTreeSet<String>,
    run: Option<u64>,
    /// Each timed job's run as (created, created + its time), so that a wait for a runner is not in it.
    runs: Vec<(u64, u64)>,
}

impl Request {
    /// What one reading says.
    pub(super) fn of(at: u64, r: &work::Reading) -> Request {
        let mut request = Request {
            at,
            incomplete: r.jobs.is_empty(),
            ..Request::default()
        };
        request.jobs(r);
        request
    }

    /// With what a later reading of the same request says.
    fn include(&mut self, other: &Request) {
        // default: the first timed job of the readings sets the start of the request, and the last its end.
        self.first = self.first.into_iter().chain(other.first).min();
        self.last = self.last.max(other.last);
        self.at = self.at.max(other.at);
        self.incomplete |= other.incomplete;
        self.failed.extend(other.failed.iter().cloned());
        self.run = self.run.or(other.run);
        self.runs.extend_from_slice(&other.runs);
    }

    fn jobs(&mut self, r: &work::Reading) {
        for job in &r.jobs {
            if job.passed == Some(false) {
                self.failed
                    // default: a failed job still has a name when the workflow gives no step.
                    .insert(job.failed_step.as_ref().map_or_else(|| job.name.clone(), Clone::clone));
                if self.run.is_none() {
                    self.run = r.run
                }
            }
            // A cut-off job's time is no length of a finished one, so the run has no length.
            self.incomplete |= job.cut_off;
            if let (Some(start), Some(queue), Some(elapsed)) = (job.created_at, job.queued_millis, job.millis) {
                // default: the first timed job sets the start of the run.
                self.first = Some(self.first.map_or(start, |t| t.min(start)));
                let end = start.saturating_add(queue).saturating_add(elapsed);
                // default: the first timed job sets the end until a later job finishes.
                self.last = Some(self.last.map_or(end, |t| t.max(end)));
                self.runs.push((start, start.saturating_add(elapsed)));
            } else {
                self.incomplete = true
            }
        }
    }

    /// The wall time of a full check: from the first job's creation to the last job's end, the wait for a runner included.
    fn wall(&self) -> Option<u64> {
        if self.incomplete {
            return None;
        }
        self.last?.checked_sub(self.first?)
    }

    /// The run time of a fast request: how long its jobs ran, each counted from when it was created, so the wait for a
    /// runner is not in it. The same measure as the driver's requests, which the page shares.
    fn duration(&self) -> Option<u64> {
        if self.incomplete || self.runs.is_empty() {
            return None;
        }
        Some(covered(self.runs.clone()))
    }
}

/// One full check can have parallel workflows. Count it at its last reading and span their jobs.
fn checks(readings: &[Reading], until: u64, from: u64, out: &mut Vec<Check>) -> Durations {
    let mut requests: BTreeMap<usize, (bool, Request)> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for reading in readings {
        if reading.says.at >= until || reading.run.is_some_and(|run| !seen.insert(run)) {
            continue;
        }
        let request = requests.entry(reading.request);
        (request.or_insert_with(|| (reading.full, Request::default())).1).include(&reading.says)
    }
    let mut times = Durations::default();
    for (full, request) in requests.into_values() {
        if full {
            if times.full.is_none_or(|(at, _)| request.at >= at) {
                times.full = Some((request.at, request.wall()))
            }
        } else if let Some(t) = request.duration() {
            times.fast.push(t)
        }
        if request.at >= from {
            out.push((request.at, full, request.failed.into_iter().collect(), request.run))
        }
    }
    times
}

/// What the merge of a work took, as its records tell it.
#[derive(Clone)]
pub(super) struct Merged {
    queue: Option<u64>,
    elapsed: Option<u64>,
    delivery: Option<u64>,
    agent: Option<u64>,
    programs: BTreeSet<String>,
    compactions: u64,
}

impl Merged {
    /// Of the work merged at `at`, whose first round began at `start`.
    pub(super) fn of(part: &Part, work: &Work, at: u64, start: Option<u64>) -> Result<Merged, Broken> {
        let mut programs = BTreeSet::new();
        let mut active = Vec::new();
        let mut incomplete = false;
        let ends: BTreeMap<_, _> = work
            .measured
            .iter()
            .map(|m| ((m.run, m.round, m.attempt), m.at))
            .collect();
        for ran in &work.ran {
            let Some(a) = work.time_of(ran.at) else {
                incomplete = true;
                continue;
            };
            if a.0 > at {
                continue;
            }
            programs.insert(ran.on.program.clone());
            let Some(b) = ends
                .get(&(ran.run, ran.round, ran.attempt))
                .and_then(|end| work.time_of(*end))
            else {
                incomplete = true;
                continue;
            };
            if b < a {
                incomplete = true;
                continue;
            }
            // default: with no recorded first round there is no lower boundary to clip to.
            active.push((start.map_or(a.0, |s| a.0.max(s)), b.0.min(at)))
        }
        let elapsed = start.and_then(|t| at.checked_sub(t));
        let agent = (!incomplete && !active.is_empty() && elapsed.is_some()).then(|| covered(active.clone()));
        let spans = |cause| {
            part.stops
                .iter()
                .flatten()
                .filter(move |s| s.cause == Cause::Wait(cause))
                // default: a wait keeps its own start when the first round is unknown.
                .map(|s| (start.map_or(s.from, |a| a.max(s.from)), s.until.min(at)))
                .collect::<Vec<_>>()
        };
        let queue = part.stops.as_ref().map(|_| covered(spans(WaitReason::Turn)));
        let delivery = elapsed.and_then(|ms| {
            part.stops.as_ref()?;
            let paused = spans(WaitReason::Paused);
            if paused.is_empty() {
                return Some(ms);
            }
            if incomplete {
                return None;
            }
            let running = covered(active.clone());
            active.extend(paused);
            ms.checked_sub(covered(active) - running)
        });
        let mut compactions = 0;
        for run in &part.runs {
            for round in &run.rounds {
                if round.ended.is_some_and(|end| end <= at)
                    && let Some(s) = work.spent.get(&(RunId(run.run), round.number))
                {
                    compactions += u64::from(s.compactions)
                }
            }
        }
        for ping in work.pinged.iter() {
            let when = work
                .time_of(ping.at)
                .ok_or_else(|| Broken(format!("{} has a ping without a time", store::WorkNumber(part.work))))?;
            if when.0 <= at {
                compactions += u64::from(ping.spent.compactions)
            }
        }
        Ok(Merged {
            queue,
            elapsed,
            delivery,
            agent,
            programs,
            compactions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_intervals_count_overlaps_once() {
        assert_eq!(
            covered(vec![(30, 40), (10, 25), (12, 14), (20, 32), (49, 49), (57, 60)]),
            33
        );
        assert_eq!(covered(Vec::new()), 0);
    }

    // A work with a pull request of its own, merged outside the engine by another one that joined several works, is a merge
    // in the chart by the one that brought it to main. Fails where the chart names the work's own, which never merged.
    #[test]
    fn a_merge_outside_the_engine_is_charted_by_the_pull_request_that_merged_it() {
        let mut part = crate::system::fixtures::part(None, None, None);
        part.pull = Some(5);
        part.ending = Some(Ended::Merged {
            at: 100,
            from: Some(10),
            reviewed: None,
            spent: Spent::default(),
        });
        let merged = Merged::of(&part, &Work::default(), 100, Some(10)).expect("an empty work is read");
        let mut taken = Taken::default();
        taken.merged = Some(merged);
        let pull = |part: &Part| {
            series(part, &taken, 0, 200)
                .merged
                .expect("the merge is in the span")
                .pull
        };
        assert_eq!(pull(&part), Some(5));
        part.merged_outside = Some((559, 100, None));
        assert_eq!(pull(&part), Some(559));
    }

    #[test]
    fn missing_job_times_leave_a_gap() {
        let mut request = Request {
            first: Some(10),
            last: Some(48),
            runs: vec![(10, 48)],
            ..Request::default()
        };
        assert_eq!(request.wall(), Some(38));
        assert_eq!(request.duration(), Some(38));
        request.incomplete = true;
        assert_eq!(request.wall(), None);
        assert_eq!(request.duration(), None)
    }

    #[test]
    fn a_request_with_no_timed_job_has_no_run_time() {
        assert_eq!(Request::default().duration(), None);
    }

    /// A job of this name, created at this time, that waited and ran this long.
    fn timed_job(name: &str, created: u64, queued: u64, millis: u64) -> work::timed::Job {
        work::timed::Job {
            name: name.to_string(),
            millis: Some(millis),
            queued_millis: Some(queued),
            passed: Some(true),
            named_check: false,
            machine: None,
            runner: None,
            created_at: Some(created),
            failed_step: None,
            cut_off: false,
            stopped_step: None,
        }
    }

    /// The two jobs of a fast run that the record gives: `tests` created at 0 that waited 2,000 and ran 197,000, and
    /// `results` created at 199,000, when `tests` ended, that waited 346,000 and ran 6,000.
    fn two_jobs() -> work::Reading {
        work::Reading {
            asking: "call/76".to_string(),
            source: work::Source::Fast,
            commit: String::new(),
            workflow: "fast.yml".to_string(),
            again: 0,
            measure: String::new(),
            slice: 0,
            jobs: vec![
                timed_job("tests", 0, 2_000, 197_000),
                timed_job("results", 199_000, 346_000, 6_000),
            ],
            tests: Vec::new(),
            base: None,
            steps: Vec::new(),
            picked: None,
            run: None,
            measured_slice: None,
        }
    }

    // The two jobs of the record, read as checks() reads them. A fast request takes 203,000 ms, each job counted from when
    // it was created, so the wait for a runner is not in it. A full check takes 551,000 ms, from the first job's creation
    // to the last job's end, the wait included. Fails where checks() takes the two measures the other way round, or where
    // either measure is wrong.
    #[test]
    fn checks_takes_the_run_time_of_a_fast_request_and_the_wall_time_of_a_full_check() {
        let readings = vec![
            Reading {
                full: false,
                request: 0,
                run: None,
                says: Request::of(0, &two_jobs()),
            },
            Reading {
                full: true,
                request: 1,
                run: None,
                says: Request::of(0, &two_jobs()),
            },
        ];
        let mut out = Vec::new();
        let times = checks(&readings, u64::MAX, 0, &mut out);
        assert_eq!(times.fast, vec![203_000]);
        assert_eq!(times.full, Some((0, Some(551_000))));
    }

    // The same two jobs with one cut off before it judged the code: neither a fast request's run time nor a full check's
    // time is known. Fails where the time the cut-off job was held is read as how long the run took.
    #[test]
    fn a_run_with_a_job_cut_off_has_no_run_time() {
        let mut reading = two_jobs();
        reading.jobs[1].cut_off = true;
        reading.jobs[1].passed = None;
        let readings = [false, true].map(|full| Reading {
            full,
            request: usize::from(full),
            run: None,
            says: Request::of(0, &reading),
        });
        let mut out = Vec::new();
        let times = checks(&readings, u64::MAX, 0, &mut out);
        assert_eq!(times.fast, Vec::<u64>::new());
        assert_eq!(times.full, Some((0, None)));
    }

    // Two jobs created together that run 100,000 ms each count that time once. The second waited 50,000 ms for a runner,
    // and its run is still counted from its creation. Fails where the runs are added up, or where a run is counted
    // from when its runner was got.
    #[test]
    fn jobs_created_together_count_the_time_they_ran_once() {
        let reading = work::Reading {
            jobs: vec![timed_job("tests", 0, 0, 100_000), timed_job("lint", 0, 50_000, 100_000)],
            ..two_jobs()
        };
        let mut request = Request::default();
        request.include(&Request::of(0, &reading));
        assert_eq!(request.duration(), Some(100_000));
    }
}
