//! What rounds, keep-warm pings and forks took, grouped as the command line asks, and against the cycles of each
//! account's windows: each call read from the works' records, over the parts that can reach the span.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use decide::RunId;
use driver::Driver;
use driver::history::TookInAll;
use driver::prices::Shape;
use serde::{Deserialize, Serialize};
use service::{Handle, Pricing};
use store::{AccountReading, WorkNumber};

use super::part::{Of, Parts};
use crate::interface::{fail, refused};
use crate::works::Broken;

/// How long a day is, in milliseconds.
const DAY: u64 = 86_400_000;

/// How far apart the reset times of readings of one cycle may be: a program that says when a window resets as a time
/// left says it a little differently each time.
const SAME_RESET_MS: u64 = 60_000;

/// How long before the span the readings are read, which holds the starts of the cycles that reach into it: twice the
/// longest window a program has said, a week.
const READ_BEFORE_MS: u64 = 14 * DAY;

/// What the grouped usage is asked by.
#[derive(Clone, Debug, Deserialize)]
pub struct UsageAsked {
    /// The time the span begins, in milliseconds since 1970.
    pub from: u64,
    /// The keys to group by, comma separated: `day`, `account`, `program`, `model`, `project`, `cell`, `kind`.
    pub by: String,
    /// How many rows at most.
    pub limit: usize,
}

/// What the windows are asked by.
#[derive(Clone, Debug, Deserialize)]
pub struct WindowsAsked {
    pub from: u64,
    pub account: Option<String>,
    pub limit: usize,
}

/// What calls took together. Writes to the cache are told apart by how long they are kept, and those of which that is
/// not known are apart from both.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    /// How many rounds, pings and forks it counts.
    pub count: usize,
    pub usd_micros: u64,
    /// How many of them have a cost not all known.
    pub unpriced: usize,
    pub input_tokens: u64,
    pub write_5m_tokens: u64,
    pub write_1h_tokens: u64,
    /// Written to the cache, how long kept not known.
    pub write_unknown_tokens: u64,
    /// Sent and not read from the cache, written not told from fresh.
    pub unsplit_tokens: u64,
    pub cached_tokens: u64,
    pub output_tokens: u64,
    /// How many of them have a cost and no tokens.
    pub cost_without_tokens: usize,
    /// How many of them say at least the tokens they took: not all their counts are known, or their program printed no
    /// result, and its tokens were taken from its calls alone.
    pub tokens_lower_bound: usize,
    /// What the writes kept 5 minutes cost, and those kept 1 hour, estimated from the prices the span's reports tell;
    /// both none where writes were made and no price is known for any.
    pub write_5m_usd_micros: Option<u64>,
    pub write_1h_usd_micros: Option<u64>,
    /// Whether some of the writes are of no estimate, so that the two costs are of the others alone.
    pub write_cost_partial: bool,
}

/// One group of the usage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UsageRow {
    /// The values of the keys asked for, in their order; none where the records do not say it.
    pub key: Vec<Option<String>>,
    #[serde(flatten)]
    pub stats: Stats,
}

/// What the span took, grouped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub by: Vec<String>,
    pub total: Stats,
    pub rows: Vec<UsageRow>,
    /// How many rows the limit left out.
    pub left_out: usize,
    /// How many rounds ended with no try recorded and nothing spent, which no row counts.
    pub empty_rounds: usize,
}

/// One cycle of a window of an account and what was spent under the account in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowRow {
    pub account: String,
    pub window: String,
    pub start: u64,
    /// When it ended or ends; none where the program says no reset and no cycle followed.
    pub end: Option<u64>,
    /// Whether it ended before the reset it was to have.
    pub early: bool,
    /// The most of it a reading said was used.
    pub highest: Option<f64>,
    pub rounds: usize,
    pub pings: usize,
    pub forks: usize,
    #[serde(flatten)]
    pub stats: Stats,
}

/// The cycles of the windows that reach into the span, the latest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Windows {
    pub rows: Vec<WindowRow>,
    pub left_out: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Round,
    Ping,
    Fork,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Round => "round",
            Kind::Ping => "ping",
            Kind::Fork => "fork",
        }
    }
}

/// One round, ping or fork that ended in the span.
struct Entry {
    at: u64,
    kind: Kind,
    project: Option<String>,
    cell: Option<String>,
    program: Option<String>,
    model: Option<String>,
    account: Option<String>,
    took: work::Took,
    /// Whether its tokens are at least what it took: a round its program printed no result of.
    priced: bool,
    /// Whether its cost is its program's own report, from which prices are fitted.
    report: bool,
}

/// How far a step back of the clock may put an entry's time before that of an entry kept earlier: a list is read from
/// this much before the time asked, and each entry is then taken by its own time.
const CLOCK_STEP_MS: u64 = 60 * 60 * 1000;

/// The entries of a list of the work, kept in the order of their places, from the first thing taken at or after `from`
/// on, so that a read takes of a list what its span can show (decision
/// `a-read-of-the-system-view-takes-of-each-part-what-its-span-can-show`).
fn since<'w, T>(work: &work::Work, list: &'w decide::List<T>, from: u64, at: impl Fn(&T) -> decide::Seq) -> &'w [T] {
    let from = from.saturating_sub(CLOCK_STEP_MS);
    let first = work.moments.partition_point(|moment| moment.at.0 < from);
    match work.moments.get(first) {
        Some(moment) => list.since(moment.from, at),
        None => &[],
    }
}

/// Every call that ended at or after `from`, and how many rounds ended that say nothing.
fn entries(driver: &Driver, parts: &Parts, from: u64) -> Result<(Vec<Entry>, usize), Broken> {
    let mut entries = Vec::new();
    let mut empty = 0;
    for number in parts.reaching(Some(from)) {
        let part = &parts.kept[&number].2;
        let Some(kept) = driver.work(number) else {
            continue;
        };
        let work = kept.work;
        let rounds = part.in_span(Some(from)).runs;
        // The tries and measures of a round are kept after it began, so those of the rounds of the span are read from
        // the earliest of their beginnings on.
        let began = (rounds.iter())
            .filter_map(|&(at, of)| match of {
                Of::Round(k) => Some(&part.runs[at].rounds[k]),
                Of::Call(_) => None,
            })
            .filter(|round| round.ended.is_some_and(|ended| ended >= from))
            .map(|round| round.began)
            .min();
        let mut ran: HashMap<(RunId, usize), &work::RanOn> = HashMap::new();
        let mut priced_rounds: HashMap<(RunId, usize), bool> = HashMap::new();
        if let Some(began) = began {
            for r in since(work, &work.ran, began, |r| r.at) {
                ran.insert((r.run, r.round), &r.on);
            }
            for m in since(work, &work.measured, began, |m| m.at) {
                priced_rounds.insert((m.run, m.round), m.measures.priced);
            }
        }
        let cell_of = |part: &super::part::Part, run: RunId| {
            (part.placed.get(&run.0)).map(|&at| format!("{}/{}", part.flow, part.runs[at].cell))
        };
        for (at, of) in rounds {
            let Of::Round(k) = of else {
                continue;
            };
            let run = &part.runs[at];
            let round = &run.rounds[k];
            let (Some(ended), Some(_)) = (round.ended, round.spent) else {
                continue;
            };
            if ended < from {
                continue;
            }
            let key = (RunId(run.run), round.number);
            // default: a round that keeps no spend took nothing, as `spent` above said it did.
            let took = work.spent.get(&key).map_or(work::Took::NOTHING, |spent| spent.took);
            let on = ran.get(&key);
            if on.is_none() && took == work::Took::NOTHING {
                empty += 1;
                continue;
            }
            // default: a round with no measure kept is not marked, as the footer of the command says.
            let priced = priced_rounds.get(&key).copied().unwrap_or(false);
            entries.push(Entry {
                at: ended,
                kind: Kind::Round,
                project: part.project.clone(),
                cell: Some(format!("{}/{}", part.flow, run.cell)),
                program: on.map(|on| on.program.clone()),
                model: on.map(|on| on.model.clone()),
                account: on.and_then(|on| on.account.clone()),
                took,
                priced,
                report: !priced,
            });
        }
        let beside = |at: decide::Seq, kind, cell, took, on: &Option<work::RanAs>, report| {
            let at = work.time_of(at)?.0;
            (at >= from).then(|| Entry {
                at,
                kind,
                project: part.project.clone(),
                cell,
                program: on.as_ref().map(|on| on.program.clone()),
                model: on.as_ref().map(|on| on.model.clone()),
                account: on.as_ref().and_then(|on| on.account.clone()),
                took,
                priced: false,
                report,
            })
        };
        for ping in since(work, &work.pinged, from, |ping| ping.at) {
            entries.extend(beside(
                ping.at,
                Kind::Ping,
                None,
                ping.spent.took,
                &ping.on,
                ping.failed.is_none(),
            ));
        }
        for fork in (since(work, &work.forked, from, |fork| fork.at).iter()).filter(|fork| fork.payer.is_none()) {
            let cell = cell_of(part, fork.run);
            entries.extend(beside(fork.at, Kind::Fork, cell, fork.took, &fork.on, false));
        }
        for paid in since(work, &work.paid, from, |paid| paid.at) {
            let cell = (parts.kept.get(&WorkNumber(paid.of))).and_then(|(_, _, of)| cell_of(of, paid.run));
            entries.extend(beside(paid.at, Kind::Fork, cell, paid.took, &paid.on, false));
        }
    }
    Ok((entries, empty))
}

/// What a model of a program is sent an input token for, in millionths of a dollar, as the span's reports tell it, and
/// the shape its program prices in.
type Prices = BTreeMap<(String, String), (f64, Pricing)>;

fn prices(entries: &[Entry], programs: &BTreeMap<String, Pricing>) -> Prices {
    let mut reports: BTreeMap<(String, String), Vec<&work::Took>> = BTreeMap::new();
    for entry in entries.iter().filter(|entry| entry.report) {
        if let (Some(program), Some(model)) = (&entry.program, &entry.model) {
            (reports.entry((program.clone(), model.clone())).or_default()).push(&entry.took);
        }
    }
    reports
        .into_iter()
        .filter_map(|(key, took)| {
            let pricing = *programs.get(&key.0)?;
            let shape = Shape {
                written: pricing.written_long,
                output: pricing.output,
                read_most: pricing.read_most,
            };
            let input = driver::prices::fit_input(took, &shape)?;
            Some((key, (input, pricing)))
        })
        .collect()
}

/// A group's counts as they are added up, with the writes by model, which the estimate of their cost is made of once
/// every entry is in.
#[derive(Default)]
struct Sum {
    stats: Stats,
    /// The writes of five minutes and of an hour, by the program and model that wrote them.
    writes: BTreeMap<(Option<String>, Option<String>), (u64, u64)>,
}

impl Sum {
    fn add(&mut self, entry: &Entry, programs: &BTreeMap<String, Pricing>) -> Result<(), Broken> {
        let took = &entry.took;
        let split = TookInAll::of(took).map_err(Broken)?;
        let stats = &mut self.stats;
        stats.count += 1;
        stats.usd_micros += split.usd_micros;
        stats.unpriced += split.unpriced;
        stats.input_tokens += split.fresh_tokens;
        stats.unsplit_tokens += split.unsplit_tokens;
        stats.cached_tokens += split.cached_tokens;
        stats.output_tokens += split.output_tokens;
        let written = split.cache_written_tokens;
        match took.cache_written_long_tokens {
            Some(long) => {
                let long = long.min(written);
                stats.write_1h_tokens += long;
                stats.write_5m_tokens += written - long;
                let by = (self.writes)
                    .entry((entry.program.clone(), entry.model.clone()))
                    .or_default();
                by.0 += written - long;
                by.1 += long;
            }
            None => stats.write_unknown_tokens += written,
        }
        let no_tokens = took.uncached_tokens == 0 && took.cached_tokens == 0 && took.output_tokens == 0;
        stats.cost_without_tokens += usize::from(took.usd_micros > 0 && no_tokens);
        // A take whose counts are not all known is at least what it says. So is a round priced from its calls, but only a
        // program that reports its cost leaves a round so because it was cut.
        let reports = (entry.program.as_ref())
            .and_then(|program| programs.get(program))
            .is_some_and(|pricing| pricing.reports_cost);
        stats.tokens_lower_bound += usize::from(took.uncounted || entry.priced && reports);
        Ok(())
    }

    fn finish(self, prices: &Prices) -> Stats {
        let mut stats = self.stats;
        let (mut short_estimate, mut long_estimate) = (0.0, 0.0);
        let mut estimated = false;
        let mut partial = stats.write_unknown_tokens > 0;
        for ((program, model), (short, long)) in self.writes {
            if short + long == 0 {
                continue;
            }
            let price = program.zip(model).and_then(|key| prices.get(&key));
            match price {
                Some((input, pricing)) => {
                    short_estimate += input * short as f64 * pricing.written_short;
                    long_estimate += input * long as f64 * pricing.written_long;
                    estimated = true;
                }
                None => partial = true,
            }
        }
        let known = estimated || !partial;
        stats.write_5m_usd_micros = known.then_some(short_estimate.round() as u64);
        stats.write_1h_usd_micros = known.then_some(long_estimate.round() as u64);
        stats.write_cost_partial = estimated && partial;
        stats
    }
}

/// The date of a time in UTC, as `2026-01-31`.
fn date(millis: u64) -> String {
    let (year, month, day) = engine_log::civil_date((millis / DAY) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The keys a group may be asked by.
pub const KEYS: [&str; 7] = ["day", "account", "program", "model", "project", "cell", "kind"];

fn value(entry: &Entry, key: &str) -> Option<String> {
    match key {
        "day" => Some(date(entry.at)),
        "account" => entry.account.clone(),
        "program" => entry.program.clone(),
        "model" => entry.model.clone(),
        "project" => entry.project.clone(),
        "cell" => entry.cell.clone(),
        _ => Some(entry.kind.word().to_string()),
    }
}

/// The entries grouped by these keys, the dearest first, or the latest day first where `day` is a key.
fn grouped(
    entries: &[Entry],
    empty_rounds: usize,
    by: Vec<String>,
    limit: usize,
    programs: &BTreeMap<String, Pricing>,
) -> Result<Usage, Broken> {
    let prices = prices(entries, programs);
    let mut total = Sum::default();
    let mut groups: BTreeMap<Vec<Option<String>>, Sum> = BTreeMap::new();
    for entry in entries {
        total.add(entry, programs)?;
        let key = by.iter().map(|key| value(entry, key)).collect();
        groups.entry(key).or_default().add(entry, programs)?;
    }
    let mut rows: Vec<UsageRow> = (groups.into_iter())
        .map(|(key, sum)| UsageRow {
            key,
            stats: sum.finish(&prices),
        })
        .collect();
    let day = by.iter().position(|key| key == "day");
    rows.sort_by(|a, b| {
        // default: with no key of days the rows are ordered by cost alone.
        let days = day.map_or(std::cmp::Ordering::Equal, |at| b.key[at].cmp(&a.key[at]));
        days.then(b.stats.usd_micros.cmp(&a.stats.usd_micros))
    });
    let left_out = rows.len().saturating_sub(limit);
    rows.truncate(limit);
    Ok(Usage {
        by,
        total: total.finish(&prices),
        rows,
        left_out,
        empty_rounds,
    })
}

/// One cycle of a window as its readings tell it, before the spend of it is added.
#[derive(Clone, Debug, PartialEq)]
struct Cycle {
    account: String,
    window: String,
    start: u64,
    end: Option<u64>,
    early: bool,
    highest: Option<f64>,
}

/// The readings of one cycle of one window: the reset they say, and their length, first and last times and most used.
struct Read {
    resets: Option<u64>,
    length: Option<u64>,
    first: u64,
    last: u64,
    highest: Option<f64>,
}

impl Read {
    /// Where the cycle is said to begin: its reset less its length, else when it was first read.
    fn nominal_start(&self) -> u64 {
        match (self.resets, self.length) {
            (Some(resets), Some(length)) => resets.saturating_sub(length),
            _ => self.first,
        }
    }
}

/// The cycles these readings tell, those of each window of each account in the order of their times.
fn cycles(readings: &[AccountReading]) -> Vec<Cycle> {
    let mut windows: BTreeMap<(&str, &str), Vec<&AccountReading>> = BTreeMap::new();
    for reading in readings {
        (windows.entry((&reading.account, &reading.window)).or_default()).push(reading);
    }
    let mut out = Vec::new();
    for ((account, window), mut readings) in windows {
        readings.sort_by_key(|reading| reading.time);
        let mut read: Vec<Read> = Vec::new();
        for reading in readings {
            let (time, resets) = (reading.time.0, reading.resets.map(|time| time.0));
            let same = read.last().is_some_and(|last| match (last.resets, resets) {
                (Some(a), Some(b)) => a.abs_diff(b) <= SAME_RESET_MS,
                // A reading that names no reset is of the last cycle until that one's reset has come.
                (last, None) => last.is_none_or(|resets| time < resets),
                // A cycle none of whose readings said its reset yet takes the one a later reading says.
                (None, Some(_)) => true,
            });
            match read.last_mut() {
                Some(last) if same => {
                    last.last = time;
                    last.resets = last.resets.or(resets);
                    last.length = last.length.or(reading.length);
                    last.highest = match (last.highest, reading.utilization) {
                        (Some(a), Some(b)) => Some(a.max(b)),
                        (a, b) => a.or(b),
                    };
                }
                _ => read.push(Read {
                    resets,
                    length: reading.length,
                    first: time,
                    last: time,
                    highest: reading.utilization,
                }),
            }
        }
        let mut before: Option<u64> = None;
        for (i, cycle) in read.iter().enumerate() {
            let next = read.get(i + 1).map(Read::nominal_start);
            let end = match (cycle.resets, next) {
                (Some(resets), Some(next)) => Some(resets.min(next).max(cycle.last)),
                (Some(resets), None) => Some(resets.max(cycle.last)),
                (None, next) => next.map(|next| next.max(cycle.last)),
            };
            let start = match (before, cycle.resets.zip(cycle.length)) {
                (Some(before), None) => before,
                (Some(before), Some(_)) => cycle.nominal_start().max(before),
                (None, _) => cycle.nominal_start(),
            };
            out.push(Cycle {
                account: account.to_string(),
                window: window.to_string(),
                start,
                end,
                early: cycle.resets.zip(end).is_some_and(|(resets, end)| end < resets),
                highest: cycle.highest,
            });
            before = end;
        }
    }
    out
}

/// What the calls of each cycle's account that ended within it took: a cycle ends where the next begins, so each call
/// is counted in one cycle of a window.
fn counted(
    cycles: Vec<Cycle>,
    entries: &[Entry],
    programs: &BTreeMap<String, Pricing>,
) -> Result<Vec<WindowRow>, Broken> {
    let prices = prices(entries, programs);
    let mut rows = Vec::new();
    for cycle in cycles {
        let mut sum = Sum::default();
        let (mut rounds, mut pings, mut forks) = (0, 0, 0);
        let within = entries.iter().filter(|entry| {
            entry.account.as_deref() == Some(cycle.account.as_str())
                && entry.at >= cycle.start
                && cycle.end.is_none_or(|end| entry.at < end)
        });
        for entry in within {
            sum.add(entry, programs)?;
            match entry.kind {
                Kind::Round => rounds += 1,
                Kind::Ping => pings += 1,
                Kind::Fork => forks += 1,
            }
        }
        rows.push(WindowRow {
            account: cycle.account,
            window: cycle.window,
            start: cycle.start,
            end: cycle.end,
            early: cycle.early,
            highest: cycle.highest,
            rounds,
            pings,
            forks,
            stats: sum.finish(&prices),
        });
    }
    Ok(rows)
}

/// The cycles that reach into the span, the latest first, with what was spent under the account of each while it ran.
fn windows(
    driver: &Driver,
    parts: &Parts,
    asked: &WindowsAsked,
    programs: &BTreeMap<String, Pricing>,
) -> Result<Windows, Broken> {
    let readings = driver
        .account_readings(work::Time(asked.from.saturating_sub(READ_BEFORE_MS)))
        .map_err(|fault| Broken(format!("the accounts' readings cannot be read: {fault:?}")))?;
    let mut cycles: Vec<Cycle> = cycles(&readings)
        .into_iter()
        .filter(|cycle| cycle.end.is_none_or(|end| end > asked.from))
        .filter(|cycle| asked.account.as_ref().is_none_or(|account| *account == cycle.account))
        .collect();
    cycles.sort_by(|a, b| (b.start, &a.account, &a.window).cmp(&(a.start, &b.account, &b.window)));
    let left_out = cycles.len().saturating_sub(asked.limit);
    cycles.truncate(asked.limit);
    // default: with no cycle to show, entries are read from the start of the span.
    let since = cycles.iter().map(|cycle| cycle.start).min().unwrap_or(asked.from);
    let (entries, _) = entries(driver, parts, since)?;
    let rows = counted(cycles, &entries, programs)?;
    Ok(Windows { rows, left_out })
}

/// What each program the engine may run says of the prices of its service.
fn programs(handle: &Handle) -> BTreeMap<String, Pricing> {
    (handle.account_programs().iter())
        .map(|program| (program.name.clone(), program.pricing))
        .collect()
}

async fn answer(
    handle: Handle,
    read: impl FnOnce(&Driver, work::Time) -> Result<Response, Broken> + Send + 'static,
) -> Response {
    match handle.read_at(read).await {
        Ok(Ok(response)) => response,
        Ok(Err(broken)) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The usage cannot be shown: {}.", broken.0),
        ),
        Err(refusal) => refused(&refusal),
    }
}

/// The usage as `GET /api/v1/system/usage` answers it, worked out from every work's records.
pub fn of(
    driver: &Driver,
    now: work::Time,
    asked: &UsageAsked,
    programs: &BTreeMap<String, Pricing>,
) -> Result<Usage, Broken> {
    read_usage(driver, now, &mut Parts::default(), asked, programs)
}

fn read_usage(
    driver: &Driver,
    now: work::Time,
    parts: &mut Parts,
    asked: &UsageAsked,
    programs: &BTreeMap<String, Pricing>,
) -> Result<Usage, Broken> {
    parts.bring_up(driver, now)?;
    let (entries, empty) = entries(driver, parts, asked.from)?;
    let by = asked.by.split(',').map(str::to_string).collect();
    grouped(&entries, empty, by, asked.limit, programs)
}

/// Answers `GET /api/v1/system/usage?from=&by=&limit=`.
pub(crate) async fn usage(
    State(handle): State<Handle>,
    parts: Arc<Mutex<Parts>>,
    asked: Result<Query<UsageAsked>, QueryRejection>,
) -> Response {
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(why) => return fail(StatusCode::BAD_REQUEST, format!("The usage cannot be asked so: {why}.")),
    };
    if let Some(unknown) = asked.by.split(',').find(|key| !KEYS.contains(key)) {
        return fail(
            StatusCode::BAD_REQUEST,
            format!(
                "The usage cannot be grouped by {unknown:?}: the keys are {}.",
                KEYS.join(", ")
            ),
        );
    }
    let programs = programs(&handle);
    answer(handle, move |driver, now| {
        // default: a poisoned lock over parts that each stand at their own revision is taken over.
        let mut parts = parts.lock().unwrap_or_else(PoisonError::into_inner);
        read_usage(driver, now, &mut parts, &asked, &programs).map(|usage| Json(usage).into_response())
    })
    .await
}

/// Answers `GET /api/v1/system/windows?from=&account=&limit=`.
pub(crate) async fn windows_route(
    State(handle): State<Handle>,
    parts: Arc<Mutex<Parts>>,
    asked: Result<Query<WindowsAsked>, QueryRejection>,
) -> Response {
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(why) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The windows cannot be asked so: {why}."),
            );
        }
    };
    let programs = programs(&handle);
    answer(handle, move |driver, now| {
        // A name no account ever had is refused, so that it does not read as an account with nothing to show.
        if let Some(name) = &asked.account
            && driver.accounts().kind_of(name).is_none()
        {
            return Ok(fail(
                StatusCode::NOT_FOUND,
                format!("No account of the name {name:?} was ever added."),
            ));
        }
        // default: a poisoned lock over parts that each stand at their own revision is taken over.
        let mut parts = parts.lock().unwrap_or_else(PoisonError::into_inner);
        parts.bring_up(driver, now)?;
        windows(driver, &parts, &asked, &programs).map(|windows| Json(windows).into_response())
    })
    .await
}

#[cfg(test)]
mod tests {
    use work::{Time, Took};

    use super::*;

    fn reading(time: u64, resets: u64, length: Option<u64>, utilization: f64) -> AccountReading {
        AccountReading {
            account: "work".to_string(),
            window: "weekly".to_string(),
            time: Time(time),
            utilization: Some(utilization),
            resets: Some(Time(resets)),
            length,
            refused: false,
        }
    }

    // A cycle reset early is a second cycle: the first ends where the second is said to begin, and each entry is within
    // one of them. Reference: the windows a provider reset before their time, which the owner reads here.
    #[test]
    fn a_window_reset_early_is_two_cycles_that_do_not_overlap() {
        let read = [
            reading(10_000_000, 100_000_000, Some(100_000_000), 0.5),
            reading(20_000_000, 100_000_000, Some(100_000_000), 0.9),
            // Reset at 40 000 000, before its time: the next cycle runs from there to 140 000 000.
            reading(45_000_000, 140_000_000, Some(100_000_000), 0.1),
        ];
        let cycles = cycles(&read);
        assert_eq!(
            (cycles[0].start, cycles[0].end, cycles[0].early, cycles[0].highest),
            (0, Some(40_000_000), true, Some(0.9))
        );
        assert_eq!(
            (cycles[1].start, cycles[1].end, cycles[1].early),
            (40_000_000, Some(140_000_000), false)
        );
    }

    // The reset a program says as a time left moves by seconds between readings, and they are of one cycle.
    #[test]
    fn readings_whose_resets_differ_by_seconds_are_of_one_cycle() {
        let read = [reading(1_000, 100_000, None, 0.1), reading(2_000, 130_000, None, 0.2)];
        assert_eq!(cycles(&read).len(), 1);
    }

    fn entry(at: u64, program: &str, took: Took, priced: bool) -> Entry {
        Entry {
            at,
            kind: Kind::Round,
            project: None,
            cell: None,
            program: Some(program.to_string()),
            model: Some("m".to_string()),
            account: None,
            took,
            priced,
            report: !priced,
        }
    }

    fn pricing(reports_cost: bool) -> Pricing {
        Pricing {
            written_short: 1.25,
            written_long: 2.0,
            output: Some(5.0),
            read_most: 0.1,
            reports_cost,
        }
    }

    // Writes of unknown duration are never counted as five minutes or none, and a round priced from its calls marks its
    // tokens as a lower bound only where its program reports cost.
    #[test]
    fn unknown_durations_and_lower_bounds_are_shown_apart() {
        let programs = BTreeMap::from([
            ("claude".to_string(), pricing(true)),
            ("codex".to_string(), pricing(false)),
        ]);
        let took = Took {
            usd_micros: 5,
            uncached_tokens: 30,
            cache_written_tokens: Some(10),
            ..Took::NOTHING
        };
        let entries = [entry(0, "claude", took, true), entry(0, "codex", took, true)];
        let usage = grouped(&entries, 0, vec!["program".to_string()], 9, &programs).expect("grouped");
        let of = |program: &str| {
            let row = usage
                .rows
                .iter()
                .find(|row| row.key == [Some(program.to_string())])
                .expect("a row");
            row.stats.clone()
        };
        assert_eq!(of("claude").write_unknown_tokens, 10);
        assert_eq!((of("claude").write_5m_tokens, of("claude").write_1h_tokens), (0, 0));
        assert_eq!(of("claude").write_5m_usd_micros, None);
        assert_eq!(
            (of("claude").tokens_lower_bound, of("codex").tokens_lower_bound),
            (1, 0)
        );
        // Tokens that were not all counted are a lower bound whatever the program reports.
        let uncounted = Took {
            uncounted: true,
            ..took
        };
        let usage = grouped(&[entry(0, "codex", uncounted, true)], 0, vec![], 9, &programs).expect("grouped");
        assert_eq!(usage.total.tokens_lower_bound, 1);
    }

    // A round that ends after an early reset and before the first reading of the new cycle is the new cycle's alone.
    #[test]
    fn a_round_between_an_early_reset_and_the_next_reading_counts_once_in_the_new_cycle() {
        let read = [
            reading(10_000_000, 100_000_000, Some(100_000_000), 0.5),
            reading(45_000_000, 140_000_000, Some(100_000_000), 0.1),
        ];
        let mut round = entry(42_000_000, "claude", Took::NOTHING, false);
        round.account = Some("work".to_string());
        let programs = BTreeMap::from([("claude".to_string(), pricing(true))]);
        let rows = counted(cycles(&read), &[round], &programs).expect("counted");
        assert_eq!(rows.iter().map(|row| row.rounds).collect::<Vec<_>>(), [0, 1]);
    }

    // The writes are priced at the input price the span's reports show, 4 here by two reports made at 4 a token sent
    // fresh and 1 a token read, times what each duration costs: 4 × (6 × 1.25 + 4 × 2) = 62.
    #[test]
    fn cache_writes_are_priced_from_the_spans_reports() {
        let report = |took| entry(0, "claude", took, false);
        let fresh = Took {
            usd_micros: 64,
            uncached_tokens: 16,
            cache_written_tokens: Some(0),
            ..Took::NOTHING
        };
        let read = Took {
            usd_micros: 16,
            cached_tokens: 16,
            cache_written_tokens: Some(0),
            ..Took::NOTHING
        };
        let written = Took {
            uncached_tokens: 10,
            cache_written_tokens: Some(10),
            cache_written_long_tokens: Some(4),
            ..Took::NOTHING
        };
        let entries = [report(fresh), report(read), entry(0, "claude", written, true)];
        let programs = BTreeMap::from([("claude".to_string(), pricing(true))]);
        let usage = grouped(&entries, 0, vec!["program".to_string()], 9, &programs).expect("grouped");
        assert_eq!(
            (
                usage.total.write_5m_usd_micros,
                usage.total.write_1h_usd_micros,
                usage.total.write_cost_partial
            ),
            (Some(30), Some(32), false)
        );
    }

    // A reading that names no reset, taken after the reset of the cycle before, begins a new cycle.
    #[test]
    fn a_reading_with_no_reset_after_the_reset_of_the_last_cycle_begins_another() {
        let later = AccountReading {
            resets: None,
            ..reading(200_000_000, 0, None, 0.1)
        };
        let read = [reading(10_000_000, 100_000_000, Some(100_000_000), 0.5), later];
        let cycles = cycles(&read);
        assert_eq!(
            cycles.iter().map(|cycle| (cycle.start, cycle.end)).collect::<Vec<_>>(),
            [(0, Some(100_000_000)), (100_000_000, None)]
        );
    }

    // A read of a span takes of a list only what was kept in it, however long the list: 100 pings an hour apart, read
    // from the last one's time, give it and the one the clock's allowance reaches.
    #[test]
    fn a_span_reads_of_a_list_only_what_was_kept_in_it() {
        const HOUR: u64 = 60 * 60 * 1000;
        let mut work = work::Work::default();
        for i in 0..100 {
            work.moments.push(work::Moment {
                from: decide::Seq(i + 1),
                at: Time((i + 1) * HOUR),
                launch: None,
                applied: None,
            });
            work.pinged.push(work::Pinged {
                at: decide::Seq(i + 1),
                line: "engineer".to_string(),
                session: 0,
                spent: work::Spent::NOTHING,
                failed: None,
                on: None,
            });
        }
        let read = since(&work, &work.pinged, 100 * HOUR, |ping| ping.at);
        assert_eq!(read.iter().map(|ping| ping.at.0).collect::<Vec<_>>(), [99, 100]);
    }

    // Writes of a known duration that no report prices are of unknown cost, never of none; where only one model's are
    // priced, the estimate says it is of part of them.
    #[test]
    fn writes_with_no_price_are_of_unknown_cost_and_a_part_priced_says_so() {
        let programs = BTreeMap::from([("claude".to_string(), pricing(true))]);
        let written = Took {
            uncached_tokens: 10,
            cache_written_tokens: Some(10),
            cache_written_long_tokens: Some(4),
            ..Took::NOTHING
        };
        let unpriced = entry(0, "claude", written, true);
        let usage = grouped(std::slice::from_ref(&unpriced), 0, vec![], 9, &programs).expect("grouped");
        assert_eq!(
            (
                usage.total.write_5m_usd_micros,
                usage.total.write_1h_usd_micros,
                usage.total.write_cost_partial
            ),
            (None, None, false)
        );
        let fresh = Took {
            usd_micros: 64,
            uncached_tokens: 16,
            cache_written_tokens: Some(0),
            ..Took::NOTHING
        };
        let read = Took {
            usd_micros: 16,
            cached_tokens: 16,
            cache_written_tokens: Some(0),
            ..Took::NOTHING
        };
        let other = Entry {
            model: Some("unknown".to_string()),
            ..entry(0, "claude", written, true)
        };
        let entries = [
            entry(0, "claude", fresh, false),
            entry(0, "claude", read, false),
            entry(0, "claude", written, true),
            other,
        ];
        let usage = grouped(&entries, 0, vec![], 9, &programs).expect("grouped");
        assert_eq!(
            (
                usage.total.write_5m_usd_micros,
                usage.total.write_1h_usd_micros,
                usage.total.write_cost_partial
            ),
            (Some(30), Some(32), true)
        );
    }

    #[test]
    fn a_day_is_its_date_in_utc() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_798_675_200_000), "2026-12-31");
    }
}
