//! What a work used, worked out by the engine from its history in one pass over its rounds and calls, by the rules the
//! Usage tab drew by: over the work's whole life, what it spent and on what (its models at the level and effort its
//! rounds recorded, its cells, its tools); over the recent span, the work's whole time or, of a work whose flow never
//! ends, its latest [`RECENT_MS`] to now, where its time went, the line of its time and each round's context; and its
//! sessions, newest first, a page at a time. A round under way counts to `now`.

use std::collections::BTreeMap;

use driver::{Driver, Kept};
use serde::{Deserialize, Serialize};
use store::WorkNumber;
use work::Time;

use crate::works::{
    self, Beside, Broken, Cut, Given, Halt, RECENT_MS, RanOn, RoundSession, SessionWhy, Spent, Step, StepsPart,
};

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
        let blocks = (driver.versions_of(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no versions of it")))?;
        let judged = driver::judged::Judged::default();
        let StepsPart { steps, .. } = works::history(kept, &blocks, Cut::Whole, &|_| Vec::new(), &judged)?;
        let beside = works::spent_beside_rounds(kept.work, &|_| true)?;
        Ok(Some(UsagePage::from_steps(kept, &steps, beside, now.0, before, count)))
    }

    /// What a work used, from every step of its history and what it spent beside its rounds.
    fn from_steps(
        kept: Kept<'_>,
        steps: &[Step],
        beside: Beside,
        now: u64,
        before: Option<usize>,
        count: usize,
    ) -> UsagePage {
        let outline = kept.on.outline();
        // Whether a cell is an agent's, by the version of the flow the work runs on; a cell the version does not have,
        // or a version not kept, is taken for one where a try of its rounds was recorded.
        let agent = |cell: &str, tried: bool| {
            let found = outline.and_then(|outline| outline.cells.iter().find(|c| c.id.as_str() == cell));
            // default: a cell no outline names is an agent's where a try of its rounds was recorded.
            found.map_or(tried, |c| c.agent)
        };
        let mut rounds: Vec<RoundOf<'_>> = Vec::new();
        let mut calls: Vec<CallOf<'_>> = Vec::new();
        for step in steps {
            let Step::Run(run) = step else { continue };
            for round in &run.rounds {
                rounds.push(RoundOf {
                    cell: &run.cell,
                    agent: agent(&run.cell, !round.tries.is_empty()),
                    began: round.began,
                    // default: a round with no end yet ends now.
                    ended: round.ended.unwrap_or(now).max(round.began),
                    spent: round.spent,
                    context: round.context,
                    compactions: round.compactions,
                    session: round.session.as_ref(),
                    ran: round.tries.last().map(|try_| &try_.ran),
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
        let sessions = sessions(steps, &rounds);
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

/// Where the time went over the recent span: the work's whole time, or, of a work whose flow never ends, its latest
/// [`RECENT_MS`] to now, where it began earlier.
fn recent(kept: Kept<'_>, rounds: &[RoundOf<'_>], calls: &[CallOf<'_>], start: u64, end: u64, now: u64) -> Recent {
    let never = kept.flow.flow.never_ends() && !rounds.is_empty();
    let until = if never { end.max(now) } else { end };
    let since = never
        .then(|| until.saturating_sub(RECENT_MS))
        .filter(|since| *since > start);
    // default: a work that ends, or one whose time is shorter than the recent days, shows its whole time.
    let from = since.unwrap_or(start);
    let (time, stretches) = split(rounds, calls, from, until);
    let within: Vec<&RoundOf<'_>> = rounds.iter().filter(|round| round.ended >= from).collect();
    let mut context: Vec<ContextLine> = Vec::new();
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
        match (context.iter_mut()).find(|line| line.line == session.line && line.number == session.number) {
            Some(line) => line.points.push(point),
            None => context.push(ContextLine {
                line: session.line.clone(),
                number: session.number,
                points: vec![point],
            }),
        }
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
/// first are its new sessions of an id of their own, in order; a session lost and begun again, or compacted, goes on as
/// the one it was.
fn sessions(steps: &[Step], rounds: &[RoundOf<'_>]) -> Vec<SessionRow> {
    let whys = |line: &str| -> Vec<&SessionWhy> {
        (steps.iter())
            .filter_map(|step| match step {
                Step::Session { line: of, why, .. }
                    if of == line && !matches!(why, SessionWhy::Lost | SessionWhy::Compacted) =>
                {
                    Some(why)
                }
                _ => None,
            })
            .collect()
    };
    let mut rows: Vec<SessionRow> = Vec::new();
    for round in rounds {
        let Some(session) = round.session else { continue };
        let at = match rows
            .iter()
            .position(|row| row.line == session.line && row.number == session.number)
        {
            Some(at) => at,
            None => {
                // The line's first session began with the line; a later one whose reason the steps do not hold says none.
                let why = (session.number.checked_sub(1))
                    .and_then(|earlier| whys(&session.line).get(earlier as usize).copied().cloned());
                rows.push(SessionRow {
                    line: session.line.clone(),
                    number: session.number,
                    why,
                    spent: Spent::default(),
                    context: None,
                    compactions: 0,
                });
                rows.len() - 1
            }
        };
        let row = &mut rows[at];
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
