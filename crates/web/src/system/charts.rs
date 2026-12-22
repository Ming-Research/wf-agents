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
use driver::{Driver, history::Tally};
use serde::{Deserialize, Serialize};
use service::Handle;
use work::{Time, Work};

use super::WaitReason;
use super::part::{Cause, Ended, Of, Part, Parts};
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
        let part = &parts.kept[&id].2;
        if part.work_added >= until {
            continue;
        }
        let kept = driver.work(id).ok_or_else(|| Broken(format!("{id} has no records")))?;
        let tally = driver.tally(id).ok_or_else(|| Broken(format!("{id} has no tally")))?;
        let series = series(part, kept.work, tally, from, until)?;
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

fn why(reason: &work::Why) -> Option<&'static str> {
    use work::Why;
    Some(match reason {
        Why::Limit { .. } => "Limit",
        Why::Program { .. } => "Program",
        Why::Model { .. } => "Model",
        Why::Changed { .. } => "Changed",
        Why::Account { .. } => "Account",
        Why::Owner => "Owner",
        Why::Architect => "Architect",
        Why::Flagged => "Flagged",
        Why::Guarded => "Guarded",
        Why::TooLong => "TooLong",
        Why::Lost => "Lost",
        Why::Compacted => return None,
    })
}

fn series(part: &Part, work: &Work, tally: &Tally, from: u64, until: u64) -> Result<Series, Broken> {
    let mut data = Series {
        work: part.work,
        item: part.item,
        project: part.project.clone(),
        pull_url: work.pulls.last().map(|p| p.url.clone()),
        ..Series::default()
    };
    let within = |at| from <= at && at < until;
    let span = part.in_span(Some(from));
    let time = |place| {
        work.time_of(place)
            .map(|t| t.0)
            .ok_or_else(|| Broken(format!("{} has an entry without a time", store::WorkNumber(part.work))))
    };
    let mut pings = BTreeMap::<u64, u32>::new();
    for ping in &work.pinged[work
        .pinged
        .partition_point(|r| work.time_of(r.at).is_some_and(|t| t.0 < from))..]
    {
        let at = time(ping.at)?;
        if within(at) {
            *pings.entry(at).or_default() += ping.spent.compactions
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
        let key = (RunId(run.run), r.number);
        // default: an engine round did not use a program session.
        let k = work.spent.get(&key).map_or(0, |s| s.compactions);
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
        let Some(tries) = tally.detail().tries.get(&key) else {
            continue;
        };
        let Some(&last) = tries.last() else { continue };
        let program = &work.ran[last].on.program;
        let first = (
            r.began,
            *tally
                .detail()
                .started
                .get(&key.0)
                .ok_or_else(|| Broken(format!("{} has a round without a run", store::WorkNumber(part.work))))?,
            r.number,
        );
        let sessions = &tally.used().sessions;
        let change = sessions
            .get(sessions.partition_point(|session| session.first < first))
            .filter(|session| session.first == first)
            .and_then(|session| session.why.as_ref())
            .and_then(why);
        let added = tally.measures(work, key.0, key.1).map(|m| m.added);
        data.agents.push((
            at,
            program.clone(),
            s.cached_tokens,
            fresh(&s),
            added,
            k,
            change,
            tally.line_of_round(key.0, key.1).is_some(),
            s.uncounted == 0,
        ));
    }
    let merged = match &part.ending {
        Some(Ended::Merged { at, from, spent }) if within(*at) => Some((*at, *from, *spent)),
        _ => None,
    };
    let times = checks(
        work,
        if merged.is_some() { 0 } else { from },
        until,
        from,
        &mut data.checks,
    )?;
    if let Some((at, start, spent)) = merged {
        data.merged = Some(merge(part, work, at, start, spent, times)?)
    }
    Ok(data)
}

#[derive(Default)]
struct Durations {
    fast: Vec<u64>,
    full: Option<(u64, Option<u64>)>,
}

#[derive(Default)]
struct Request {
    at: u64,
    first: Option<u64>,
    last: Option<u64>,
    incomplete: bool,
    failed: BTreeSet<String>,
    run: Option<u64>,
}

impl Request {
    fn include(&mut self, at: u64, r: &work::Reading) {
        self.at = self.at.max(at);
        self.incomplete |= r.jobs.is_empty();
        for job in &r.jobs {
            if job.passed == Some(false) {
                self.failed
                    // default: a failed job still has a name when the workflow gives no step.
                    .insert(job.failed_step.as_ref().map_or_else(|| job.name.clone(), Clone::clone));
                if self.run.is_none() {
                    self.run = r.run
                }
            }
            if let (Some(start), Some(queue), Some(elapsed)) = (job.created_at, job.queued_millis, job.millis) {
                // default: the first timed job sets the start of the run.
                self.first = Some(self.first.map_or(start, |t| t.min(start)));
                let end = start.saturating_add(queue).saturating_add(elapsed);
                // default: the first timed job sets the end until a later job finishes.
                self.last = Some(self.last.map_or(end, |t| t.max(end)));
            } else {
                self.incomplete = true
            }
        }
    }

    fn duration(&self) -> Option<u64> {
        if self.incomplete {
            return None;
        }
        self.last?.checked_sub(self.first?)
    }
}

/// One full check can have parallel workflows. Count it at its last reading and span their jobs.
fn checks(work: &Work, since: u64, until: u64, from: u64, out: &mut Vec<Check>) -> Result<Durations, Broken> {
    let mut requests = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let begin = work
        .timed
        .partition_point(|e| work.time_of(e.at).is_some_and(|t| t.0 < since));
    for timed in &work.timed[begin..] {
        let r = &timed.reading;
        let full = match r.source {
            work::Source::Fast => false,
            work::Source::Full => true,
            _ => continue,
        };
        let at = work
            .time_of(timed.at)
            .ok_or_else(|| Broken("A CI reading has no time".to_string()))?
            .0;
        if at >= until || r.run.is_some_and(|run| !seen.insert(run)) {
            continue;
        }
        let key = (full, &r.asking, &r.commit, r.again, (!full).then_some(&r.workflow));
        requests.entry(key).or_insert_with(Request::default).include(at, r)
    }
    let mut times = Durations::default();
    for ((full, ..), request) in requests {
        if full {
            if times.full.is_none_or(|(at, _)| request.at >= at) {
                times.full = Some((request.at, request.duration()))
            }
        } else if let Some(t) = request.duration() {
            times.fast.push(t)
        }
        if request.at >= from {
            out.push((request.at, full, request.failed.into_iter().collect(), request.run))
        }
    }
    Ok(times)
}

/// Concurrency within a work counts once.
fn length(mut intervals: Vec<(u64, u64)>) -> u64 {
    intervals.sort_unstable();
    let mut end = 0;
    let mut total = 0;
    for (a, b) in intervals {
        total += b.saturating_sub(a.max(end));
        end = end.max(b)
    }
    total
}

fn merge(
    part: &Part,
    work: &Work,
    at: u64,
    start: Option<u64>,
    spent: Spent,
    times: Durations,
) -> Result<Merge, Broken> {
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
    let agent = (!incomplete && !active.is_empty() && elapsed.is_some()).then(|| length(active.clone()));
    let spans = |cause| {
        part.stops
            .iter()
            .flatten()
            .filter(move |s| s.cause == Cause::Wait(cause))
            // default: a wait keeps its own start when the first round is unknown.
            .map(|s| (start.map_or(s.from, |a| a.max(s.from)), s.until.min(at)))
            .collect::<Vec<_>>()
    };
    let queue = part.stops.as_ref().map(|_| length(spans(WaitReason::Turn)));
    let delivery = elapsed.and_then(|ms| {
        part.stops.as_ref()?;
        let paused = spans(WaitReason::Paused);
        if paused.is_empty() {
            return Some(ms);
        }
        if incomplete {
            return None;
        }
        let running = length(active.clone());
        active.extend(paused);
        ms.checked_sub(length(active) - running)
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
    Ok(Merge {
        at,
        pull: part.pull,
        queue,
        fast: times.fast,
        full: times.full.and_then(|(_, d)| d),
        spent,
        elapsed,
        delivery,
        agent,
        programs,
        compactions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_intervals_count_overlaps_once() {
        assert_eq!(
            length(vec![(30, 40), (10, 25), (12, 14), (20, 32), (49, 49), (57, 60)]),
            33
        );
        assert_eq!(length(Vec::new()), 0);
    }

    #[test]
    fn missing_job_times_leave_a_gap() {
        let mut request = Request {
            first: Some(10),
            last: Some(48),
            ..Request::default()
        };
        assert_eq!(request.duration(), Some(38));
        request.incomplete = true;
        assert_eq!(request.duration(), None)
    }
}
