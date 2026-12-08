//! What a work used, worked out by the engine from its runs, by the rules the Usage tab drew by: over the work's whole
//! life, what it spent and on what (its models at the level and effort its rounds recorded, its cells, its tools); over
//! the recent span ([`works::recent_span`]), where its time went, the line of its time and each round's context; and
//! its sessions, newest first, a page at a time. A round under way counts to `now`. What covers the work's life, and its
//! sessions, are read as the driver keeps them as the work's rounds and calls come ([`driver::history::Used`]); the
//! recent span from the runs of the rounds and calls that reach into it alone, through what the driver keeps of the
//! work, each round's session its line on the version the work was on as it began ([`Placed`]): so that a read does not
//! grow with the work's life. A work whose flow ends, whose recent span is its whole time, is read from every run.

use std::collections::{BTreeMap, BTreeSet};

use decide::{CellId, RunId};
use driver::history::{Tally, TookInAll, Tried, Used};
use driver::{Driver, Kept};
use serde::{Deserialize, Serialize};
use store::WorkNumber;
use work::Time;

use crate::works::{self, Broken, Halt, RanOn, RoundSession, Run, SessionWhy, Spent, WholeLife};
#[cfg(test)]
use crate::works::{Beside, Given};

/// How many sessions a page of a work's usage holds where no other number is asked for, as the window's other lists do.
pub const SESSIONS: usize = 10;

/// The most sessions a page of a work's usage may be asked to hold.
pub const MOST: usize = 100;

/// What a work used: over its whole life, what it spent, its keep-warm pings and its forks apart, which count in what
/// it spent as its rounds do; its rounds, those of agents' cells, those sent back and its compactions; its first
/// round's begin and its last round's end, and how long its rounds and calls were under way; each model at the level
/// and effort its rounds recorded, the cost by cell and each tool's time. Over the recent span, where its time went.
/// And a page of its sessions, newest first, with how many it has and how many come before the page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsagePage {
    pub spent: Spent,
    pub pinged: Spent,
    pub forked: Spent,
    pub rounds: usize,
    pub agent_rounds: usize,
    pub sent_back: usize,
    pub compactions: u64,
    pub start: u64,
    pub end: u64,
    /// How long models, the tools and the engine's acts ran over the work's life, those that ran together each counted.
    pub under_way: u64,
    pub models: Vec<ModelRow>,
    pub cells: Vec<CellRow>,
    pub tools: Vec<ToolRow>,
    pub recent: Recent,
    pub sessions: Vec<SessionRow>,
    pub session_count: usize,
    /// How many sessions come before the page, which is where the page before is asked below.
    pub earlier: usize,
}

/// Where the work's time went over the recent span: from `start` to `end`, `since` where that is not the work's whole
/// time; how long models, the tools and the engine's acts ran in it, and how long nothing did; its stretches in order,
/// each gap between two that ran a stretch of its own, as is the time from the last to now of a work that never ends;
/// and the context each round in it ended with, by session, each round by its place among the span's `rounds`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recent {
    pub start: u64,
    pub end: u64,
    pub since: Option<u64>,
    pub time: TimeSplit,
    pub stretches: Vec<UsedStretch>,
    pub rounds: usize,
    pub context: Vec<ContextLine>,
}

/// How long models ran, the tools, the engine's acts, and how long nothing did, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSplit {
    pub model: u64,
    pub tool: u64,
    pub engine: u64,
    pub not_running: u64,
}

/// What a stretch of the work's time was: a model at work, the tools or the engine's acts, or nothing running.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StretchKind {
    Model,
    Tool,
    Gap,
}

/// A stretch of the work's time: the round it is, for a model's or an engine act's, or the call, for a tool's; neither
/// for a gap.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsedStretch {
    pub kind: StretchKind,
    pub start: u64,
    pub end: u64,
    pub round: Option<UsedRound>,
    pub call: Option<UsedCall>,
}

/// A round, as the line of time and the chart say it on pointing at it: its cell, what it cost where it ended, and how
/// many times its session was compacted in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsedRound {
    pub cell: String,
    pub usd_micros: Option<u64>,
    pub compactions: u32,
}

/// A call of a tool, as the line of time says it on pointing at it: its halt and the tool's name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsedCall {
    pub halt: u64,
    pub tool: String,
}

/// A session's context after each of its rounds in the recent span that knew it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextLine {
    pub line: String,
    pub number: u32,
    pub points: Vec<ContextPoint>,
}

/// The context a round ended with, by its place among the span's rounds, and whether the session was compacted in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPoint {
    pub at: usize,
    pub context: u64,
    pub compacted: bool,
    pub round: UsedRound,
}

/// The rounds that ran on one model at one level and effort, as the rounds recorded them, and what they took together;
/// `ran` none for the rounds that recorded none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRow {
    pub ran: Option<RanOn>,
    pub spent: Spent,
}

/// What a cell's rounds cost, and how many there were.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellRow {
    pub cell: String,
    pub rounds: usize,
    pub usd_micros: u64,
}

/// How long a tool's calls ran, and how many there were.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolRow {
    pub name: String,
    pub calls: usize,
    pub ms: u64,
}

/// A session of a line: why it began (none for the line's first), what its rounds took together, the context its last
/// round that knew it ended with, and its compactions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub line: String,
    pub number: u32,
    pub why: Option<SessionWhy>,
    pub spent: Spent,
    pub context: Option<u64>,
    pub compactions: u64,
}

/// A round of the work, with what the usage reads of it.
struct RoundOf<'s> {
    cell: &'s str,
    /// Whether its cell is an agent's, whose rounds are a model's time; an engine's act's are the tools'.
    agent: bool,
    began: u64,
    /// When it ended; `now` while it is under way.
    ended: u64,
    spent: Option<Spent>,
    context: Option<u64>,
    compactions: u32,
    session: Option<&'s RoundSession>,
    /// What its last try ran on, and whether it was given what the round before handed in, sent back: what the whole
    /// reading the tests hold the kept one to reads.
    #[cfg(test)]
    ran: Option<&'s RanOn>,
    #[cfg(test)]
    sent_back: bool,
}

/// What [`works::runs`] leaves out of each round that the usage reads, by the round's run and number: the session of its
/// line it ran in, as the records count them ([`work::sessions::of_round`]), the line being its cell's on the version of
/// the flow the work was on as the round began, and what its last try ran on.
#[derive(Debug, Default)]
struct Placed {
    sessions: BTreeMap<(u64, usize), RoundSession>,
    ran: BTreeMap<(u64, usize), RanOn>,
}

impl Placed {
    /// Each round's session and what its last try ran on, each worked out in one pass over the records: the rounds and
    /// the new sessions in the order of their places, a round counting the sessions with an id of their own its line
    /// recorded before it began; and the tries in the order recorded, the last of a round's standing. A round's line is
    /// its cell's as the version of the flow the work was on as the round began puts it (principle the-past-as-it-ran),
    /// so that a version that moves a cell to another line moves none of the rounds that ran before it, and the sessions
    /// already shown keep their numbers.
    fn of(kept: Kept<'_>) -> Placed {
        let work = kept.work;
        let records = &work.records;
        let was_on = kept.was_on();
        // The cell of each run, as the records name it.
        let cells: BTreeMap<RunId, &CellId> = (records.started.iter())
            .map(|started| (started.run, &started.cell))
            .collect();
        let mut own: BTreeMap<&str, u32> = BTreeMap::new();
        let mut numbered: BTreeMap<RunId, usize> = BTreeMap::new();
        let mut recorded = work.sessions.iter().peekable();
        let mut sessions = BTreeMap::new();
        for round in &records.rounds {
            while let Some(session) = recorded.next_if(|session| session.at < round.at) {
                if session.why.own_id() {
                    *own.entry(session.line.as_str()).or_default() += 1;
                }
            }
            let number = numbered.entry(round.run).or_default();
            *number += 1;
            // The line of the round's cell, where the version the work was on as it began puts it on one.
            let line = (cells.get(&round.run)).and_then(|cell| was_on.cell(cell, round.at)?.line.as_deref());
            if let Some(line) = line {
                let session = RoundSession {
                    line: line.to_string(),
                    // default: a line that recorded no session with an id of its own before the round is in its first.
                    number: own.get(line).copied().unwrap_or(0),
                };
                sessions.insert((round.run.0, *number), session);
            }
        }
        let mut ran = BTreeMap::new();
        for tried in &work.ran {
            let on = RanOn {
                level: tried.on.level.clone(),
                model: tried.on.model.clone(),
                effort: tried.on.effort.clone(),
            };
            ran.insert((tried.run.0, tried.round), on);
        }
        Placed { sessions, ran }
    }

    /// Each round's session and what its last try ran on, of these runs alone, through what the driver keeps of the work
    /// ([`Tally`]): a round's line as the version the work was on as the round began puts its cell, its session's number
    /// as the sessions with an id of their own its line recorded before it count it, and its last try as the tally keeps
    /// the tries of each round.
    fn of_runs(kept: Kept<'_>, tally: &Tally, runs: &[Run]) -> Placed {
        let (work, was_on) = (kept.work, kept.was_on());
        let mut placed = Placed::default();
        for run in runs {
            let (id, cell) = (RunId(run.run), CellId::from(run.cell.as_str()));
            for round in &run.rounds {
                let key = (run.run, round.number);
                if let Some(began) = tally.began_at(id, round.number)
                    && let Some(line) = was_on.cell(&cell, began).and_then(|cell| cell.line.as_deref())
                {
                    let session = RoundSession {
                        line: line.to_string(),
                        number: tally.number_at(line, began),
                    };
                    placed.sessions.insert(key, session);
                }
                if let Some(tried) = tally.last_try(work, id, round.number) {
                    let on = RanOn {
                        level: tried.on.level.clone(),
                        model: tried.on.model.clone(),
                        effort: tried.on.effort.clone(),
                    };
                    placed.ran.insert(key, on);
                }
            }
        }
        placed
    }
}

impl RoundOf<'_> {
    fn used(&self) -> UsedRound {
        UsedRound {
            cell: self.cell.to_string(),
            usd_micros: self.spent.map(|spent| spent.usd_micros),
            compactions: self.compactions,
        }
    }
}

/// A call of a tool: its halt, the tool, and when it was made and done, one not done counted to `now`.
struct CallOf<'s> {
    halt: u64,
    tool: &'s str,
    made: u64,
    done: u64,
}

impl UsagePage {
    /// What the work of this number used, as the driver holds it now, with the page of its sessions before the place
    /// asked for, or the latest, `count` of them; none where the driver has no such work.
    pub fn of(
        driver: &Driver,
        number: WorkNumber,
        now: Time,
        before: Option<usize>,
        count: usize,
    ) -> Result<Option<UsagePage>, Broken> {
        let Some(kept) = driver.work(number) else {
            return Ok(None);
        };
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        UsagePage::kept(kept, tally, now.0, before, count).map(Some)
    }

    /// What the work kept used, from what the driver keeps of it as its records grow ([`driver::history::Used`]): its
    /// totals and rows over its life as kept, with what is under way counted to `now`; its time and context over the
    /// recent span from the rounds and calls that reach into it alone, or from every run where its flow ends or its
    /// records cannot be read from a time; and the page of its sessions asked for. Refused, in the words the work's page
    /// refuses its runs with, where the tally found an entry the page cannot read them by.
    fn kept(kept: Kept<'_>, tally: &Tally, now: u64, before: Option<usize>, count: usize) -> Result<UsagePage, Broken> {
        let work = kept.work;
        let whole = WholeLife::of(tally, work)?;
        let (_, working_ms) = tally.took().map_err(|fault| Broken(fault.to_string()))?;
        let used = tally.used();
        let outline = kept.on.outline();
        // Whether a cell is an agent's, by the version of the flow the work runs on; none where the version does not
        // have it, or is not kept, which takes a round of it for one where a try of it was recorded.
        let agent_of = |cell: &CellId| {
            outline
                .and_then(|outline| outline.cells.iter().find(|c| c.id == *cell))
                .map(|c| c.agent)
        };
        // The rounds under way, each with its cell, when it began and whether a try of it was recorded; and the calls of
        // tools with no result yet, each with its tool and when it was made.
        let mut open_rounds: Vec<(CellId, u64, bool)> = Vec::new();
        for (run, number) in tally.rounds_under_way() {
            let (Some(cell), Some(began)) = (tally.cell(run), tally.began_at(run, number)) else {
                // default: a round of a run that never started is no round of the usage, which reads the runs that
                // started.
                continue;
            };
            let tried = tally.last_try(work, run, number).is_some();
            open_rounds.push((cell.clone(), works::time(work, began)?, tried));
        }
        let mut open_calls: Vec<(&str, u64)> = Vec::new();
        for call in tally.calls_open() {
            let (Some(work::Halt::Asked(work::Ask::Tool { name, .. })), Some((_, made))) =
                (work.halts.get(&call), tally.made(call))
            else {
                continue;
            };
            open_calls.push((name, works::time(work, made)?));
        }
        // default: a work with no round has no time, from 0 to 0.
        let start = used.first_began.unwrap_or(0);
        let under_way_end = (open_rounds.iter()).map(|(_, began, _)| now.max(*began)).max();
        // default: a work with no round has no time, from 0 to 0.
        let end = used.latest_end.max(under_way_end).unwrap_or(0);
        // How long the calls of tools ran over the work's life, from its first round to its last, as the whole reading
        // cuts them: those that had their result after the last round ended are cut there.
        let mut calls_ms = used.calls_ms;
        let past = used.calls.partition_point(|(done, _)| *done <= end);
        for &(done, made) in &used.calls[past..] {
            calls_ms -= (done - made) - end.saturating_sub(made);
        }
        for (_, made) in &open_calls {
            calls_ms += now.min(end).saturating_sub(*made);
        }
        let open_ms: u64 = (open_rounds.iter()).map(|(_, began, _)| now.max(*began) - began).sum();
        let models = models_kept(used, &agent_of);
        let cells = cells_kept(used);
        let tools = tools_kept(used, &open_calls, now);
        // default: a cell the version names says whether it is an agent's; else its rounds that recorded a try are.
        let agent_rounds = (used.cells.iter())
            .map(|(cell, row)| match agent_of(cell) {
                Some(agent) => usize::from(agent) * row.rounds,
                None => {
                    let open = (open_rounds.iter())
                        .filter(|(of, _, tried)| of == cell && *tried)
                        .count();
                    row.tried + open
                }
            })
            .sum();
        let recent = recent_kept(kept, tally, start, end, now)?;
        let sessions = &used.sessions;
        // default: no place asked for is the latest page.
        let below = before.unwrap_or(sessions.len()).min(sessions.len());
        let from = below.saturating_sub(count);
        Ok(UsagePage {
            spent: whole.spent,
            pinged: whole.pinged,
            forked: whole.forked,
            rounds: used.rounds,
            agent_rounds,
            sent_back: tally.sent_back(),
            compactions: used.compactions,
            start,
            end,
            under_way: working_ms + open_ms + calls_ms,
            models,
            cells,
            tools,
            recent,
            session_count: sessions.len(),
            sessions: (sessions[from..below].iter().rev())
                .map(|session| SessionRow {
                    line: session.line.clone(),
                    number: session.number,
                    why: session.why.as_ref().map(SessionWhy::of),
                    spent: Spent::in_all(&session.took, session.ms),
                    context: session.context,
                    compactions: session.compactions,
                })
                .collect(),
            earlier: from,
        })
    }

    /// What a work used, from every run of it, what its rounds ran on and in, and what it spent beside its rounds: the
    /// whole reading the kept one is held to.
    #[cfg(test)]
    fn from_runs(
        kept: Kept<'_>,
        runs: &[Run],
        placed: &Placed,
        beside: Beside,
        now: u64,
        before: Option<usize>,
        count: usize,
    ) -> UsagePage {
        let (rounds, calls) = rounds_and_calls(kept, runs, placed, now);
        // default: a work with no round has no time, from 0 to 0.
        let start = rounds.iter().map(|round| round.began).min().unwrap_or(0);
        // default: a work with no round has no time, from 0 to 0.
        let end = rounds.iter().map(|round| round.ended).max().unwrap_or(0);
        let (life, _) = split(&rounds, &calls, start, end);
        let recent = recent(kept, &rounds, &calls, start, end, now);
        let of_rounds = (rounds.iter())
            .filter_map(|round| round.spent)
            .fold(Spent::default(), Spent::with);
        let sessions = sessions(kept.work, &rounds);
        // default: no place asked for is the latest page.
        let below = before.unwrap_or(sessions.len()).min(sessions.len());
        let from = below.saturating_sub(count);
        UsagePage {
            // The pings and the forks count in what it spent, as the work's summary counts them, and not among its rounds.
            spent: of_rounds.with(beside.all().as_no_round()),
            pinged: beside.pinged,
            forked: beside.forked,
            rounds: rounds.len(),
            agent_rounds: rounds.iter().filter(|round| round.agent).count(),
            sent_back: rounds.iter().filter(|round| round.sent_back).count(),
            compactions: rounds.iter().map(|round| u64::from(round.compactions)).sum(),
            start,
            end,
            under_way: life.model + life.tool + life.engine,
            models: models(&rounds),
            cells: cells(&rounds),
            tools: tools(&calls),
            recent,
            session_count: sessions.len(),
            sessions: sessions[from..below].iter().rev().cloned().collect(),
            earlier: from,
        }
    }
}

/// The rounds and the calls of tools of these runs, each round with what it ran on and in (`placed`), sorted by when they
/// began: what a reading of the work's time reads, a round under way counted to `now`.
fn rounds_and_calls<'s>(
    kept: Kept<'_>,
    runs: &'s [Run],
    placed: &'s Placed,
    now: u64,
) -> (Vec<RoundOf<'s>>, Vec<CallOf<'s>>) {
    let outline = kept.on.outline();
    let mut rounds: Vec<RoundOf<'_>> = Vec::new();
    let mut calls: Vec<CallOf<'_>> = Vec::new();
    for run in runs {
        // Whether its cell is an agent's, by the version of the flow the work runs on; a cell the version does not have,
        // or a version not kept, is taken for one where a try of its rounds was recorded.
        let cell = outline.and_then(|outline| outline.cells.iter().find(|c| c.id.as_str() == run.cell));
        for round in &run.rounds {
            let key = (run.run, round.number);
            let ran = placed.ran.get(&key);
            rounds.push(RoundOf {
                cell: &run.cell,
                // default: a cell no outline names is an agent's where a try of its rounds was recorded.
                agent: cell.map_or(ran.is_some(), |cell| cell.agent),
                began: round.began,
                // default: a round with no end yet ends now.
                ended: round.ended.unwrap_or(now).max(round.began),
                spent: round.spent,
                context: round.context,
                compactions: round.compactions,
                session: placed.sessions.get(&key),
                #[cfg(test)]
                ran,
                #[cfg(test)]
                sent_back: matches!(round.given, Given::SentBack { .. }),
            });
        }
        for halt in &run.halts {
            if let Halt::Tool { name, .. } = &halt.what {
                calls.push(CallOf {
                    halt: halt.halt,
                    tool: name,
                    made: halt.made,
                    // default: a call not done yet runs until now.
                    done: halt.done.unwrap_or(now).max(halt.made),
                });
            }
        }
    }
    rounds.sort_by_key(|round| round.began);
    (rounds, calls)
}

/// Where the work kept's time went over the recent span ([`recent`]): of a work whose flow never ends, read from the
/// runs of the rounds and calls that reach into the span alone ([`driver::time::reaching`]), each round's session its
/// line on the version the work was on as it began; else, or where the records cannot be read from a time, from every
/// run.
fn recent_kept(kept: Kept<'_>, tally: &Tally, start: u64, end: u64, now: u64) -> Result<Recent, Broken> {
    let work = kept.work;
    let (since, _) = works::recent_span(kept, start, end, now);
    let reaching = since.and_then(|since| driver::time::reaching(work, tally, Time(since)));
    let (runs, placed) = match reaching {
        Some((rounds, calls)) => {
            let names: BTreeSet<RunId> = (rounds.iter().map(|(run, _)| *run))
                .chain(calls.iter().filter_map(|call| tally.made(*call).map(|(run, _)| run)))
                .collect();
            let runs = works::runs_in(kept, tally, &names)?;
            let placed = Placed::of_runs(kept, tally, &runs);
            (runs, placed)
        }
        None => (works::runs(kept, tally)?, Placed::of(kept)),
    };
    let (rounds, calls) = rounds_and_calls(kept, &runs, &placed, now);
    Ok(recent(kept, &rounds, &calls, start, end, now))
}

/// Each model at the level and effort its agents' rounds that came back recorded, as the work's usage kept them, the
/// costliest first, those that cost alike in the order their first rounds began.
fn models_kept(used: &Used, agent_of: &dyn Fn(&CellId) -> Option<bool>) -> Vec<ModelRow> {
    let mut rows: BTreeMap<Option<&Tried>, (driver::history::RoundKey, TookInAll, u64)> = BTreeMap::new();
    for ((cell, tried), row) in &used.ran {
        // default: a cell the version does not name is an agent's where its rounds recorded a try.
        if !agent_of(cell).unwrap_or(tried.is_some()) {
            continue;
        }
        let merged = rows
            .entry(tried.as_ref())
            .or_insert((row.first, TookInAll::default(), 0));
        merged.0 = merged.0.min(row.first);
        merged.1 = merged.1.with(row.took);
        merged.2 += row.ms;
    }
    let mut rows: Vec<(driver::history::RoundKey, ModelRow)> = (rows.into_iter())
        .map(|(tried, (first, took, ms))| {
            let ran = tried.map(|tried| RanOn {
                level: tried.level.clone(),
                model: tried.model.clone(),
                effort: tried.effort.clone(),
            });
            let spent = Spent::in_all(&took, ms);
            (first, ModelRow { ran, spent })
        })
        .collect();
    rows.sort_by_key(|(first, row)| (std::cmp::Reverse(row.spent.usd_micros), *first));
    rows.into_iter().map(|(_, row)| row).collect()
}

/// What each cell's rounds cost, and how many began, as the work's usage kept them, the costliest first, those that cost
/// alike in the order their first rounds began.
fn cells_kept(used: &Used) -> Vec<CellRow> {
    let mut rows: Vec<(driver::history::RoundKey, CellRow)> = (used.cells.iter())
        .map(|(cell, row)| {
            let cost = CellRow {
                cell: cell.to_string(),
                rounds: row.rounds,
                usd_micros: row.took.usd_micros,
            };
            (row.first, cost)
        })
        .collect();
    rows.sort_by_key(|(first, row)| (std::cmp::Reverse(row.usd_micros), *first));
    rows.into_iter().map(|(_, row)| row).collect()
}

/// How long each tool's calls ran, the calls with no result yet counted to `now`, as the work's usage kept them, the
/// longest first, those that ran alike in the order of their first calls.
fn tools_kept(used: &Used, open: &[(&str, u64)], now: u64) -> Vec<ToolRow> {
    let mut rows: Vec<((usize, usize), ToolRow)> = (used.tools.iter())
        .map(|(name, row)| {
            let under_way: u64 = (open.iter())
                .filter(|(tool, _)| *tool == name.as_str())
                .map(|(_, made)| now.max(*made) - made)
                .sum();
            let ran = ToolRow {
                name: name.clone(),
                calls: row.calls,
                ms: row.ms + under_way,
            };
            (row.first, ran)
        })
        .collect();
    rows.sort_by_key(|(first, row)| (std::cmp::Reverse(row.ms), *first));
    rows.into_iter().map(|(_, row)| row).collect()
}

/// Where the time went over the recent span ([`works::recent_span`]).
fn recent(kept: Kept<'_>, rounds: &[RoundOf<'_>], calls: &[CallOf<'_>], start: u64, end: u64, now: u64) -> Recent {
    // A work with no round has no time to draw, and no span reaches now.
    let (since, until) = if rounds.is_empty() {
        (None, end)
    } else {
        works::recent_span(kept, start, end, now)
    };
    // default: a work that ends, or one whose time is shorter than the recent days, shows its whole time.
    let from = since.unwrap_or(start);
    let (time, stretches) = split(rounds, calls, from, until);
    let within: Vec<&RoundOf<'_>> = rounds.iter().filter(|round| round.ended >= from).collect();
    let mut context: Vec<ContextLine> = Vec::new();
    let mut lines: BTreeMap<(&str, u32), usize> = BTreeMap::new();
    for (at, round) in within.iter().enumerate() {
        let (Some(session), Some(ended_with)) = (round.session, round.context) else {
            continue;
        };
        let point = ContextPoint {
            at,
            context: ended_with,
            compacted: round.compactions > 0,
            round: round.used(),
        };
        let line = *lines.entry((session.line.as_str(), session.number)).or_insert_with(|| {
            context.push(ContextLine {
                line: session.line.clone(),
                number: session.number,
                points: Vec::new(),
            });
            context.len() - 1
        });
        context[line].points.push(point);
    }
    Recent {
        start: from,
        end: until,
        since,
        time,
        stretches,
        rounds: within.len(),
        context,
    }
}

/// How long models, the tools, the engine's acts and nothing ran from `from` to `until`, and the stretches of that time
/// in order: a block for each round and each tool's call, cut to the span, and one for each stretch in which nothing
/// ran, up to `until`.
fn split(rounds: &[RoundOf<'_>], calls: &[CallOf<'_>], from: u64, until: u64) -> (TimeSplit, Vec<UsedStretch>) {
    let within = |start: u64, end: u64| (end >= from && start <= until).then(|| (start.max(from), end.min(until)));
    let mut ran: Vec<UsedStretch> = Vec::new();
    let mut time = TimeSplit::default();
    for round in rounds {
        let Some((start, end)) = within(round.began, round.ended) else {
            continue;
        };
        if round.agent {
            time.model += end - start;
        } else {
            time.engine += end - start;
        }
        ran.push(UsedStretch {
            kind: if round.agent {
                StretchKind::Model
            } else {
                StretchKind::Tool
            },
            start,
            end,
            round: Some(round.used()),
            call: None,
        });
    }
    for call in calls {
        let Some((start, end)) = within(call.made, call.done) else {
            continue;
        };
        time.tool += end - start;
        ran.push(UsedStretch {
            kind: StretchKind::Tool,
            start,
            end,
            round: None,
            call: Some(UsedCall {
                halt: call.halt,
                tool: call.tool.to_string(),
            }),
        });
    }
    if rounds.is_empty() {
        return (time, Vec::new());
    }
    ran.sort_by_key(|stretch| (stretch.start, stretch.end));
    let mut stretches = Vec::with_capacity(ran.len());
    let mut reached = from;
    for stretch in ran {
        if stretch.start > reached {
            time.not_running += stretch.start - reached;
            stretches.push(UsedStretch {
                kind: StretchKind::Gap,
                start: reached,
                end: stretch.start,
                round: None,
                call: None,
            });
        }
        reached = reached.max(stretch.end);
        stretches.push(stretch);
    }
    // Of a work that never ends, its span reaches now, and the time since its last round is time nothing ran in.
    if until > reached {
        time.not_running += until - reached;
        stretches.push(UsedStretch {
            kind: StretchKind::Gap,
            start: reached,
            end: until,
            round: None,
            call: None,
        });
    }
    (time, stretches)
}

/// Each model at the level and effort its agents' rounds that ended recorded, the costliest first.
#[cfg(test)]
fn models(rounds: &[RoundOf<'_>]) -> Vec<ModelRow> {
    let mut rows: Vec<ModelRow> = Vec::new();
    for round in rounds.iter().filter(|round| round.agent) {
        let Some(spent) = round.spent else { continue };
        let ran = round.ran.cloned();
        match rows.iter_mut().find(|row| row.ran == ran) {
            Some(row) => row.spent = row.spent.with(spent),
            None => rows.push(ModelRow { ran, spent }),
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.spent.usd_micros));
    rows
}

/// What each cell's rounds cost, the costliest first.
#[cfg(test)]
fn cells(rounds: &[RoundOf<'_>]) -> Vec<CellRow> {
    let mut rows: Vec<CellRow> = Vec::new();
    for round in rounds {
        // default: a round under way has spent nothing the records know yet.
        let usd = round.spent.map_or(0, |spent| spent.usd_micros);
        match rows.iter_mut().find(|row| row.cell == round.cell) {
            Some(row) => {
                row.rounds += 1;
                row.usd_micros += usd;
            }
            None => rows.push(CellRow {
                cell: round.cell.to_string(),
                rounds: 1,
                usd_micros: usd,
            }),
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.usd_micros));
    rows
}

/// How long each tool's calls ran, the longest first.
#[cfg(test)]
fn tools(calls: &[CallOf<'_>]) -> Vec<ToolRow> {
    let mut rows: BTreeMap<&str, ToolRow> = BTreeMap::new();
    let mut order: Vec<&str> = Vec::new();
    for call in calls {
        let row = rows.entry(call.tool).or_insert_with(|| {
            order.push(call.tool);
            ToolRow {
                name: call.tool.to_string(),
                calls: 0,
                ms: 0,
            }
        });
        row.calls += 1;
        row.ms += call.done - call.made;
    }
    let mut rows: Vec<ToolRow> = order.into_iter().filter_map(|name| rows.remove(name)).collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.ms));
    rows
}

/// Each session of a line, in the order their first rounds began, with why it began: the line's sessions after its
/// first are its new sessions of an id of their own, in the order recorded; a session lost and begun again, or
/// compacted, goes on as the one it was.
#[cfg(test)]
fn sessions(work: &work::Work, rounds: &[RoundOf<'_>]) -> Vec<SessionRow> {
    let mut whys: BTreeMap<&str, Vec<&work::Why>> = BTreeMap::new();
    for session in work.sessions.iter().filter(|session| session.why.own_id()) {
        whys.entry(session.line.as_str()).or_default().push(&session.why);
    }
    let mut rows: Vec<SessionRow> = Vec::new();
    let mut at: BTreeMap<(&str, u32), usize> = BTreeMap::new();
    for round in rounds {
        let Some(session) = round.session else { continue };
        let row = *at.entry((session.line.as_str(), session.number)).or_insert_with(|| {
            // The line's first session began with the line; a later one whose reason the records do not hold says none.
            let why = (session.number.checked_sub(1))
                .and_then(|earlier| whys.get(session.line.as_str())?.get(earlier as usize))
                .copied()
                .map(SessionWhy::of);
            rows.push(SessionRow {
                line: session.line.clone(),
                number: session.number,
                why,
                spent: Spent::default(),
                context: None,
                compactions: 0,
            });
            rows.len() - 1
        });
        let row = &mut rows[row];
        if let Some(spent) = round.spent {
            row.spent = row.spent.with(spent);
        }
        row.compactions += u64::from(round.compactions);
        if round.context.is_some() {
            row.context = round.context;
        }
    }
    rows
}

#[cfg(test)]
mod tests;
