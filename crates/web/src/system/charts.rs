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
use super::checks::Batch;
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
    machines: BTreeMap<String, Machine>,
    load: Vec<[u64; 8]>,
    load_error: Option<String>,
}

#[derive(Serialize, Default)]
struct Machine {
    since: Option<u64>,
    minutes: Vec<[u64; 14]>,
    checks: Vec<service::machine::Check>,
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

// A check an agent named is when it ended, when it was asked for and how long it waited for a machine.
type Quick = (u64, u64, u64);
// The whole check of a work has the same columns, and whether it failed.
type Final = (u64, u64, u64, bool);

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
    quick: Vec<Quick>,
    finals: Vec<Final>,
    // How many works waited in the merge queue the work keeps, from each time on.
    waiting: Vec<(u64, usize)>,
    batches: Vec<Batch>,
    running: Vec<(u64, u64)>,
    waits: Vec<(u64, u64, Option<WaitReason>)>,
    merged: Option<Merge>,
}

#[derive(Serialize)]
struct Merge {
    at: u64,
    pull: Option<u64>,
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
    let builders = handle.builders.clone();
    let read = move |driver: &Driver, now: Time| {
        // default: recover the same revision-checked parts after a poisoned lock.
        let mut parts = parts.lock().unwrap_or_else(PoisonError::into_inner);
        let mut result = page(driver, &mut parts, now, window)?;
        for (name, running) in builders.current() {
            let machine = result.machines.entry(name).or_default();
            machine
                .checks
                .extend(running.into_iter().filter(|c| c.overlaps(result.from, result.until)));
        }
        Ok::<_, Broken>(result)
    };
    let mut result = match handle.read_at(read).await {
        Ok(Ok(result)) => result,
        Ok(Err(broken)) => return fail(StatusCode::INTERNAL_SERVER_ERROR, broken.0),
        Err(refusal) => return refused(&refusal),
    };
    let (from, until) = (result.from, result.until);
    match samples {
        Ok(Extension(samples)) => match tokio::task::spawn_blocking(move || samples.minutes(from, until)).await {
            Ok(Ok((load, machines))) => {
                result.load = load;
                for m in machines {
                    result.first = result.first.min(m.since);
                    let machine = result.machines.entry(m.name).or_default();
                    machine.since = Some(m.since);
                    machine.minutes = m.rows;
                }
            }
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
        // Give a bar whole on each page it crosses. A queue's own checks belong here too.
        for (name, check) in &taken.direct {
            if check.overlaps(from, until) {
                page.machines
                    .entry(name.clone())
                    .or_default()
                    .checks
                    .push(check.clone());
            }
        }
        let mut series = series(part, &taken, from, until);
        for (work, pull) in series.batches.iter_mut().flat_map(|batch| &mut batch.works) {
            let member = parts.kept.get(&store::WorkNumber(*work));
            *pull = member.and_then(|(_, _, member)| member.pull);
        }
        if series.merged.is_some()
            || !series.charges.is_empty()
            || !series.agents.is_empty()
            || !series.issues.is_empty()
            || !series.checks.is_empty()
            || !series.quick.is_empty()
            || !series.finals.is_empty()
            || !series.waiting.is_empty()
            || !series.batches.is_empty()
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
    checks(taken.readings_from(from), until, &mut data.checks);
    for check in taken.checked_from(from).iter().filter(|check| within(check.ended)) {
        match check.whole {
            Some(failed) => data.finals.push((check.ended, check.asked, check.waited, failed)),
            None => data.quick.push((check.ended, check.asked, check.waited)),
        }
    }
    if let Some(queue) = &taken.queue {
        // The queue as the span began is the last version before it.
        let first = queue.waiting.partition_point(|(at, _)| *at <= from).saturating_sub(1);
        let waiting = queue.waiting[first..].iter().filter(|(at, _)| *at < until);
        data.waiting.extend(waiting.map(|&(at, works)| (at.max(from), works)));
        let shown = |batch: &&Batch| batch.from < until && batch.until.is_none_or(|end| end >= from);
        data.batches.extend(queue.batches.iter().filter(shown).cloned());
    }
    if let Some((at, spent, merged)) = merged {
        data.merged = Some(Merge {
            at,
            // The pull request that brought it to main, which is not its own where it was merged outside the engine.
            pull: part.merged_outside.as_ref().map(|(pull, ..)| *pull).or(part.pull),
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

/// What the readings of the runs of one request of checks say together.
#[derive(Clone, Default)]
pub(super) struct Request {
    pub(super) at: u64,
    failed: BTreeSet<String>,
    run: Option<u64>,
}

impl Request {
    /// What one reading says.
    pub(super) fn of(at: u64, r: &work::Reading) -> Request {
        let mut request = Request {
            at,
            ..Request::default()
        };
        request.jobs(r);
        request
    }

    /// With what a later reading of the same request says.
    fn include(&mut self, other: &Request) {
        self.at = self.at.max(other.at);
        self.failed.extend(other.failed.iter().cloned());
        self.run = self.run.or(other.run);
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
        }
    }
}

/// One full check can have parallel workflows. Count it at its last reading.
fn checks(readings: &[Reading], until: u64, out: &mut Vec<Check>) {
    let mut requests: BTreeMap<usize, (bool, Request)> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for reading in readings {
        if reading.says.at >= until || reading.run.is_some_and(|run| !seen.insert(run)) {
            continue;
        }
        let request = requests.entry(reading.request);
        (request.or_insert_with(|| (reading.full, Request::default())).1).include(&reading.says)
    }
    for (full, request) in requests.into_values() {
        out.push((request.at, full, request.failed.into_iter().collect(), request.run))
    }
}

/// What the merge of a work took, as its records tell it.
#[derive(Clone)]
pub(super) struct Merged {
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
}
