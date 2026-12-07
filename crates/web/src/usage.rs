//! What a work used, worked out by the engine from its runs, by the rules the Usage tab drew by: over the work's whole
//! life, what it spent and on what (its models at the level and effort its rounds recorded, its cells, its tools); over
//! the recent span ([`works::recent_span`]), where its time went, the line of its time and each round's context; and
//! its sessions, newest first, a page at a time. A round under way counts to `now`. The runs are read as the work's
//! summary reads them ([`works::runs`]), and what they leave out, each round's session and what its last try ran on,
//! in one pass over the records each ([`Placed`]), so that a read is linear in the work's rounds and calls.

use std::collections::BTreeMap;

use decide::{CellId, RunId};
use driver::{Driver, Kept};
use serde::{Deserialize, Serialize};
use store::WorkNumber;
use work::Time;

use crate::works::{self, Beside, Broken, Given, Halt, RanOn, RoundSession, Run, SessionWhy, Spent};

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
    ran: Option<&'s RanOn>,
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
        let runs = works::runs(kept, tally)?;
        let beside = works::spent_beside_rounds(kept.work, &|_| true)?;
        let placed = Placed::of(kept);
        Ok(Some(UsagePage::from_runs(
            kept, &runs, &placed, beside, now.0, before, count,
        )))
    }

    /// What a work used, from every run of it, what its rounds ran on and in, and what it spent beside its rounds.
    fn from_runs(
        kept: Kept<'_>,
        runs: &[Run],
        placed: &Placed,
        beside: Beside,
        now: u64,
        before: Option<usize>,
        count: usize,
    ) -> UsagePage {
        let outline = kept.on.outline();
        let mut rounds: Vec<RoundOf<'_>> = Vec::new();
        let mut calls: Vec<CallOf<'_>> = Vec::new();
        for run in runs {
            // Whether its cell is an agent's, by the version of the flow the work runs on; a cell the version does not
            // have, or a version not kept, is taken for one where a try of its rounds was recorded.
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
                    ran,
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
