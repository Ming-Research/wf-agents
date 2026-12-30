//! When a line of a work begins a new session, as the driver works it out of the work's records after each thing that
//! happened and before the walk: so that a new session is recorded, and the datum that tells the line's cells of it is
//! written, before the line's next round is given.
//!
//! With the installation's [`Policy`], a line begins a new session at its next round when the agents' program its
//! session's rounds ran on, as the work's records say, is not the one the rounds run with now, which keeps nothing of a
//! session another program made; when the model its session's rounds ran on is not the one its rounds run on now; or
//! when what a new session of it would begin with now, its system prompt or its form of return, as the carriers make it
//! from the flow and the work's worktree, is not what its session began with, or cannot be made ([`Policy::changed`]):
//! a session keeps what it began with, so a flow installed since, main taken in or the work's own change of the
//! project's files reaches the line only in a new session. No line begins one for the account its rounds run under: the
//! session lives in the one directory of the program's, and the service takes a session made under another account, so
//! the line goes on in it, its next round writing its context to that account's cache. Nor for the context its session
//! holds, where the line's file says nothing of it. Compaction stays in the same session. A line that
//! sets `anew_at_limit` starts fresh only where the level sets a [`Policy::new_session_at`] limit and the last context
//! reaches it. That limit waits while a run of the line has not ended, as one rewriting a return that was
//! sent back, or a cell of the line waits for the results of the calls its run asked for: the run goes on in the
//! session that holds what it did. Nor does the limit end a session whose last round was of a cell given the datum
//! [`SESSION`]: that cell reads what a new session begins with, and a new session for the size its own reading reached
//! would run it again without end. A new session that is due is recorded at once, as the next thing that happens to the
//! work is taken; a round of the line under way then goes on in the session it began in, which its carrier decided from
//! the work as kept as the round began, and the line's next round begins the new one, told what its run was doing where
//! the run ran in the session before.
//!
//! An overlong prompt and a provider's safety refusal each give the line a new session as the round that failed so is
//! recorded: what the round was given stays in the session that holds it, and the round is given again in the new one
//! once the work goes on. So does a round the run guard stopped, which only records from before its removal hold.
//!
//! As the driver begins a new session of a line one of whose cells is given a block of [`SESSION`], for any of the
//! reasons above, it writes the block with why, in the same step: the cell that watches it runs in the new session
//! before the line goes on, as the walk goes from the first cell. A line's first session, which begins with its first
//! round, writes none: the cell runs then for what begins the work. Nor does a session the agents' program began again
//! under its id, or compacted, within a round: the round that found its session lost is given everything from the top,
//! and a compacted session holds a summary of what it read. An architect's request is recorded at once. Its notice
//! waits until the current round returns so that the write cannot interrupt that round.
//!
//! Nothing follows for a work that has ended, and without a policy only the new sessions after failed rounds do. A new
//! session runs no cell of itself, only through the block of [`SESSION`] where the flow has one: the next round in it
//! is filled with all its cell's data, the entries of the design tree that the work was worked from among them (design
//! document `data-and-context`, 15, 25).

use std::collections::BTreeMap;

#[cfg(test)]
use decide::run::Failure;
use decide::{Cause, CellId, Decision, Outsider, RunId, decide};
use engine::Event;
use flow::agents::fill;
use flow::{CellSpec, Compiled, Texts};
use store::{Item, WorkNumber};
#[cfg(test)]
use work::Back;
#[cfg(test)]
use work::sessions::{of_line, start};
use work::{Why, Work};

use crate::budget::Budget;
use crate::history::Tally;

/// When a line begins a new session, and how its sessions are kept, as the installation sets it.
pub struct Policy {
    /// How many values of a history a line is worked out from at least ([`crate::history`]).
    pub samples: usize,
    /// The agents' program the rounds of an item pinned to no account run with now, by its name: the program of the
    /// account in use, which the driver sets as it opens, whatever this names, and as accounts are taken and removed;
    /// none where no account is in use (decision `the-program-follows-the-account-in-use`). What a caller writes here
    /// is for the functions of this module that are given a policy alone, never for the driver.
    pub program: Option<String>,
    /// The model a try ran on, by its program's name and the program's name of the model: the name of the model
    /// whatever the program writes beside it for how it runs it, by which the history, the prices and the judgments
    /// tell the model. The program says it; the driver names none.
    #[allow(clippy::type_complexity)]
    pub model_of: Box<dyn Fn(&str, &str) -> String + Send>,
    /// The model a round of the cell, for the item, runs on now with the agents' program of this name; none where it
    /// cannot run.
    #[allow(clippy::type_complexity)]
    pub model: Box<dyn Fn(&str, &Item, &CellSpec) -> Option<String> + Send>,
    /// The context at which a line marked `anew_at_limit` starts a fresh session, in tokens.
    #[allow(clippy::type_complexity)]
    pub new_session_at: Box<dyn Fn(&str, &Item, &CellSpec) -> Option<u64> + Send>,
    /// Whether a new session of the cell's line, in the work, for the item, would begin with another system prompt or
    /// form of return now than the line's session of this number began with, as the carriers kept them, or with one
    /// that cannot be made: no where the session began with none kept. None where the carriers keep no sessions.
    #[allow(clippy::type_complexity)]
    pub changed: Option<Box<dyn Fn(&Compiled, WorkNumber, &Item, &CellSpec, u32) -> bool + Send>>,
    /// How the sessions of lines that wait are kept warm, by the name of the agents' program they ran with; a program
    /// that keeps no prompt cache has none.
    pub warm: BTreeMap<String, Warm>,
}

impl Policy {
    /// The agents' program the rounds of the work of this item run with: the program of the account the item is pinned
    /// to, else the program of the account in use; none where it is pinned to none and no account is in use.
    pub fn program_of<'a>(&'a self, item: &'a Item) -> Option<&'a str> {
        match &item.account {
            Some(pin) => Some(pin.program.as_str()),
            None => self.program.as_deref(),
        }
    }

    /// The model a round of the cell runs on now, for the item, with the program its rounds run with; none where it
    /// cannot run or no program is known.
    pub fn model_for(&self, item: &Item, cell: &CellSpec) -> Option<String> {
        (self.model)(self.program_of(item)?, item, cell)
    }

    /// The threshold for starting a new session for this item and cell. None where it cannot
    /// run or no program is known.
    pub fn new_session_at_for(&self, item: &Item, cell: &CellSpec) -> Option<u64> {
        (self.new_session_at)(self.program_of(item)?, item, cell)
    }

    /// How the sessions of the work of this item are kept warm: as the program its rounds run with says; none where
    /// that program keeps no prompt cache.
    pub fn warm_of(&self, item: &Item) -> Option<&Warm> {
        self.warm.get(self.program_of(item)?)
    }
}

/// How the sessions of lines that wait for their next round are kept warm ([`crate::warm`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Warm {
    /// How long the agents' program's prompt cache keeps a session after its last call, in milliseconds.
    pub life_ms: u64,
    /// How long after a session's last call it is sent a keep-warm ping, in milliseconds: less than the life.
    pub after_ms: u64,
    /// How many pings one wait of a session is worth where the work's own reports do not yet tell its model's prices,
    /// which tell it otherwise ([`crate::prices`]): as many as the program's shape makes at the dearest read
    /// ([`crate::prices::Shape::unmeasured_pings`]), the fewest any model is worth.
    pub unmeasured_pings: u32,
    /// How the service the program in use calls prices a model's tokens, by which the work's reports tell its prices.
    pub shape: crate::prices::Shape,
    /// The most a work may spend, as the installation says ([`crate::budget`]); none where it sets no budget. A work
    /// the engine paused past the bar its budget sets is pinged no more, a ping counting in its spend.
    pub budget: Option<Budget>,
}

/// The source of the datum the driver writes as a line one of whose cells is given it begins a new session, saying
/// why: the cell that watches it runs in the new session before the line goes on.
pub const SESSION: &str = "session";

/// The additional text a flow with the architect's session control needs in its session datum.
pub const ARCHITECT_SESSION_WORD: &str = "architect";

/// The words the datum [`SESSION`]'s definition gives in its `writes`, each a text the driver fills: `text`, with
/// `{why}` the words of why the session began, which are the rest, one for each reason the driver begins a new session
/// for ([`said`]).
pub const SESSION_WORDS: [&str; 8] = [
    "text", "limit", "program", "model", "changed", "guarded", "too_long", "flagged",
];

/// What follows, from outside the work of this number, from the work as it now is: each new session a line begins,
/// after a round that failed so that it is tried again in another session ([`Tally::tried_anew`]), or as the policy
/// says; and the write of each block of [`SESSION`] those sessions call for ([`told`]). The work's sessions and rounds
/// are read through its tally, caught up with the work as it now is, so that what is read does not grow with the
/// work's history.
pub fn follow(
    flow: &Compiled,
    number: WorkNumber,
    work: &Work,
    tally: &Tally,
    item: &Item,
    policy: Option<&Policy>,
) -> Vec<Event> {
    // Nothing more is written to a work that has ended, whose sessions will run no round.
    if matches!(decide(&flow.flow, &work.records), Decision::Ended(_)) {
        return Vec::new();
    }
    let closed = crate::mq::output(flow, "land").and_then(|b| crate::mq::latest(work, &b));
    let mut events: Vec<Event> = lines(flow)
        .filter_map(|line| match tally.tried_anew(line) {
            Some(why) => Some(Event::Anew {
                line: line.to_string(),
                why,
            }),
            None if closed.is_some_and(|at| {
                work.sessions
                    .iter()
                    .rev()
                    .take_while(|s| s.at > at)
                    .all(|s| s.line != line)
            }) =>
            {
                Some(Event::Anew {
                    line: line.into(),
                    why: Why::Batch,
                })
            }
            None => policy.and_then(|policy| due(flow, number, work, tally, item, line, policy)),
        })
        .collect();
    let writes = told(flow, work, tally, &events);
    events.extend(writes);
    events
}

/// The write of each block of [`SESSION`] that one of these new sessions, about to be recorded, calls for: a session of
/// a line one of whose cells is given the block, for a reason the block has words for ([`said`]); where sessions of
/// several such lines begin at once, the block says the last. It is taken in the same step as the sessions and kept
/// with them, and the sessions, once recorded, are due no more, so that the block is written once for each, however the
/// engine stops (principle `effects-known-as-done`).
fn told(flow: &Compiled, work: &Work, tally: &Tally, coming: &[Event]) -> Vec<Event> {
    let mut writes = Vec::new();
    for (block, declared) in (flow.blocks.iter()).filter(|(_, b)| b.writers.outside.as_deref() == Some(SESSION)) {
        let given_on =
            |line: &str| (declared.readers.cells.iter()).any(|cell| line_of_cell(flow, cell.as_str()) == Some(line));
        let automatic = (coming.iter().rev()).find_map(|event| match event {
            Event::Anew { line, why } if given_on(line.as_str()) => said(why, &declared.writes),
            _ => None,
        });
        let content = automatic.or_else(|| {
            // The request is already recorded, but its write must not interrupt a round. The position of the latest
            // version also tells a reopened driver whether it has already told the line.
            if work.records.any_round_unended() || declared.writes.get(ARCHITECT_SESSION_WORD).is_none() {
                return None;
            }
            let request = declared
                .readers
                .cells
                .iter()
                .filter_map(|cell| {
                    let line = line_of_cell(flow, cell.as_str())?;
                    let at = *tally.own_of(line).last()?;
                    let first = work.sessions.partition_point_held(|session| session.at < at);
                    let session = work.sessions.get(first)?;
                    (session.at == at && session.line == line && session.why == Why::Architect).then_some(at)
                })
                .max()?;
            if decide::latest_version(&work.records, block, None).is_some_and(|written| written >= request) {
                return None;
            }
            said(&Why::Architect, &declared.writes)
        });
        if let Some(content) = content {
            writes.push(Event::Wrote {
                block: block.clone(),
                by: Outsider::Outside,
                content,
                matters: true,
                value: None,
            });
        }
    }
    writes
}

/// What a block of [`SESSION`] says of a new session begun for this reason, in the words its definition gives
/// (`writes`): `text`, with `{why}` the words of the reason, which fill the places they name. The compiler refuses a
/// block of the source that lacks one of [`SESSION_WORDS`]. None for a reason the driver begins no session for: the
/// agents' program's own, within a round, under the session's id, and those no session is begun for any longer.
fn said(why: &Why, writes: &Texts) -> Option<String> {
    let (words, places): (&str, Vec<(&str, String)>) = match why {
        Why::Limit { context, limit } => (
            "limit",
            vec![("context", context.to_string()), ("limit", limit.to_string())],
        ),
        Why::Program { was } => ("program", vec![("was", was.clone())]),
        Why::Model { was } => ("model", vec![("was", was.clone())]),
        // The context the session left is the owner's to read, in the record: the agents of the new session are not
        // told it.
        Why::Changed { .. } => ("changed", Vec::new()),
        Why::Batch => return None,
        Why::Architect => (ARCHITECT_SESSION_WORD, Vec::new()),
        Why::Guarded => ("guarded", Vec::new()),
        Why::TooLong => ("too_long", Vec::new()),
        Why::Flagged => ("flagged", Vec::new()),
        Why::Lost | Why::Compacted | Why::Account { .. } | Why::Owner => return None,
    };
    let places: Vec<(&str, &str)> = (places.iter()).map(|(name, value)| (*name, value.as_str())).collect();
    let why = fill(writes.get(words)?, &places);
    Some(fill(writes.must("text"), &[("why", &why)]))
}

/// The lines of the flow's cells, each once, in the order of the walk.
fn lines(flow: &Compiled) -> impl Iterator<Item = &str> {
    let mut seen = Vec::new();
    for line in flow.cells.iter().filter_map(|cell| cell.line.as_deref()) {
        if !seen.contains(&line) {
            seen.push(line);
        }
    }
    seen.into_iter()
}

fn line_of_cell<'a>(flow: &'a Compiled, cell: &str) -> Option<&'a str> {
    (flow.cells.iter().find(|spec| spec.id.as_str() == cell)).and_then(|spec| spec.line.as_deref())
}

/// The line of the run's cell, as the work's tally finds its cell.
fn line_of_run<'a>(flow: &'a Compiled, tally: &Tally, run: RunId) -> Option<&'a str> {
    line_of_cell(flow, tally.cell_of(run)?.as_str())
}

/// The new session the line of the work of this number begins at its next round, as the policy says: where its
/// session's rounds ran on another agents' program than the one the rounds run with now (the program of the account the
/// item is pinned to, else of the account in use), which can go on in no session another program made; where they ran on another model than the line's rounds run on now; or where a new
/// session of it would begin
/// with another system prompt or form of return than its session began with, or with one that cannot be made, the
/// record holding the context of the session it leaves where one was told; or, of a line whose file says
/// `anew_at_limit`, where its session reached the installation's number ([`at_limit`]). One whose rounds ran under
/// another account goes on. Ordinary lines continue after compaction
/// (decision `a-session-is-compacted-at-the-installations-number`). The work's sessions are
/// read through its tally, caught up with it.
pub fn due(
    flow: &Compiled,
    number: WorkNumber,
    work: &Work,
    tally: &Tally,
    item: &Item,
    line: &str,
    policy: &Policy,
) -> Option<Event> {
    let session = tally.number_at(line, work.tick());
    let began = tally.began_on(work, line, session);
    if let (Some(began), Some(program)) = (began, policy.program_of(item))
        && began.program != program
    {
        return Some(Event::Anew {
            line: line.to_string(),
            why: Why::Program {
                was: began.program.clone(),
            },
        });
    }
    // What a round of the line runs on now, as the policy says for a cell of the line; none where it cannot run, which
    // its round says when it fails. Any cell of the line will do: the levels above the item's that a round runs at are
    // the line's, so a line's model does not depend on which cell runs.
    let cell = flow.cells.iter().find(|cell| cell.line.as_deref() == Some(line));
    let now = cell.and_then(|cell| policy.model_for(item, cell));
    if let (Some(began), Some(now)) = (began, &now)
        && began.model != *now
    {
        return Some(Event::Anew {
            line: line.to_string(),
            why: Why::Model {
                was: began.model.clone(),
            },
        });
    }
    // The system prompt and the form are the same for every cell of the line, so any cell of it stands for the line
    // here too.
    if let (Some(changed), Some(cell)) = (&policy.changed, cell)
        && changed(flow, number, item, cell, session)
    {
        let context = tally.context_before(line, session, work.tick());
        return Some(Event::Anew {
            line: line.to_string(),
            why: Why::Changed { context },
        });
    }
    let why = cell.and_then(|cell| at_limit(flow, (work, tally), item, line, session, cell, policy))?;
    Some(Event::Anew {
        line: line.to_string(),
        why,
    })
}

/// Why the line begins a new session at the limit, where its file says `anew_at_limit`: the context its session of
/// this number last told, as its latest round or keep-warm ping that told one ended, reached the installation's number
/// for the level a round of the cell, one of the line's, runs at. It waits while a run of the line has not ended, as
/// one rewriting a return that was sent back, and while a cell of the line is owed the results of the calls its run
/// asked for: the run goes on in the session that holds what it did. A session whose last round was of a cell given a
/// block of [`SESSION`] is not left: that cell reads what a new session begins with, and a new session for the size
/// its own reading reached would run it again without end. None otherwise.
fn at_limit(
    flow: &Compiled,
    (work, tally): (&Work, &Tally),
    item: &Item,
    line: &str,
    session: u32,
    cell: &CellSpec,
    policy: &Policy,
) -> Option<Why> {
    if !flow.lines.get(line).is_some_and(|l| l.anew_at_limit) {
        return None;
    }
    let limit = policy.new_session_at_for(item, cell)?;
    let context = tally.context_before(line, session, work.tick())?;
    if context < limit {
        return None;
    }
    let r = &work.records;
    // The runs open, as the index kept of the records finds them.
    let open = (r.open_runs().into_iter()).any(|run| line_of_run(flow, tally, run) == Some(line));
    let waiting = (decide::owed(&flow.flow, r).keys()).any(|cell| line_of_cell(flow, cell.as_str()) == Some(line));
    if open || waiting {
        return None;
    }
    let (last, _) = tally.last_return(line)?;
    let last = tally.cell_of(last)?;
    (!loads(flow, last)).then_some(Why::Limit { context, limit })
}

/// A session of a line whose file says `anew_at_limit` that was begun anew because the session before it reached the
/// line's limit, and that reached the limit too after at most one turn of work after its load: what the line begins
/// each session with leaves no room for its work, and the line goes round, beginning session after session. A turn of
/// work is a run of a cell of the line that is not its load (a cell given a block of [`SESSION`], as [`at_limit`] finds
/// it), with all its rounds, those tried again or sent back among them; a run started for the results of the calls an
/// earlier run asked for goes on with that run's turn, unless it takes in a version of a block later than the one that
/// run was told of ([`goes_on`]). A fault of the line, which needs no threshold. `session` is the looped session's
/// number, `turns` its turns of work after its load, `loaded` the context it held once its load ended, as the latest
/// try of the load's latest round told it (the first call of a later try already holds the earlier tries' turns), none
/// where it did not tell one, and `limit` the line's limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looped {
    pub line: String,
    pub session: u32,
    pub turns: usize,
    pub loaded: Option<u64>,
    pub limit: u64,
}

/// Whether the cell is given a block of [`SESSION`]: it loads what a new session begins with.
fn loads(flow: &Compiled, cell: &CellId) -> bool {
    (flow.blocks.values())
        .filter(|b| b.writers.outside.as_deref() == Some(SESSION))
        .any(|b| b.readers.cells.contains(cell))
}

/// Whether the run goes on with the turn of the run of its cell that asked for calls: it was started for their results,
/// and no block that runs its cell, of those it was started for, had a version later than the one the run that asked
/// was told of. What started the run that asked is new to the cell until a run of it finishes dealing with it, so the
/// walk starts the run given the results for that as well, beside the results; a version written since, such as a new
/// entry of what happened, is new work, and the run that takes it in begins a turn of its own. Of several runs that
/// asked for the calls, the last to ask is the one compared.
fn goes_on(work: &Work, run: RunId) -> bool {
    let r = &work.records;
    let Some(started) = r.started_of(run) else {
        return false;
    };
    let Some(halts) = (started.because.iter()).find_map(|cause| match cause {
        Cause::Results { halts } => Some(halts),
        _ => None,
    }) else {
        return false;
    };
    // The calls were made before the run started, and the halts are in the order of their places: the one asked last
    // is found first from there back.
    let made = r.halted.partition_point(|halted| halted.at < started.at);
    let Some(asked) = (r.halted[..made].iter().rev()).find(|halted| halts.contains(&halted.halt)) else {
        return false;
    };
    (started.because.iter()).all(|cause| match cause {
        Cause::Changed { block, .. } => {
            // default: a block the run's start names no version of was told of none.
            let from = started.basis.get(block).copied().flatten();
            from <= r.run_told(asked.run, block)
        }
        Cause::NoRecord | Cause::Results { .. } => true,
    })
}

/// The looped session ([`Looped`]) that each line's latest session with an id of its own ended, where it ended one:
/// the latest session was begun anew at the limit, and so was the session before it, which held at most one turn of
/// work after its load. Finds the rounds of the looped session by their places, and reads them from the end only until
/// a second turn of work.
pub fn looped(flow: &Compiled, work: &Work, tally: &Tally) -> Vec<Looped> {
    let mut found = Vec::new();
    for line in lines(flow).filter(|line| flow.lines.get(*line).is_some_and(|l| l.anew_at_limit)) {
        let mut own = (work.sessions.iter().rev()).filter(|s| s.line == line && s.why.own_id());
        let (Some(latest), Some(ended)) = (own.next(), own.next()) else {
            continue;
        };
        let (Why::Limit { limit, .. }, Why::Limit { .. }) = (&latest.why, &ended.why) else {
            continue;
        };
        // The rounds that began in the looped session, all rounds being in the order of their places.
        let rounds = &work.records.rounds;
        let from = rounds.partition_point(|round| round.at <= ended.at);
        let to = from + rounds[from..].partition_point(|round| round.at < latest.at);
        let (mut turns, mut load) = (Vec::new(), None);
        for round in rounds[from..to].iter().rev() {
            let Some(cell) = tally.cell_of(round.run) else {
                continue;
            };
            if line_of_cell(flow, cell.as_str()) != Some(line) {
                continue;
            }
            if loads(flow, cell) {
                load.get_or_insert((round.run, round.at));
            } else if !turns.contains(&round.run) && !goes_on(work, round.run) {
                turns.push(round.run);
                if turns.len() > 1 {
                    break;
                }
            }
        }
        if turns.len() > 1 {
            continue;
        }
        // What the session held once its load ended: the last call's prompt of the latest try of the load's round.
        let loaded = load.and_then(|(run, at)| {
            let measures = tally.measures(work, run, tally.number_began_at(run, at)?)?;
            Some(measures.first_context? + measures.added)
        });
        found.push(Looped {
            line: line.to_string(),
            session: tally.number_at(line, latest.at),
            turns: turns.len(),
            loaded,
            limit: *limit,
        });
    }
    found
}

/// Whether a session of the line with an id of its own was recorded after the round of this number of the run took its
/// session: the session the round ran in has ended already.
#[cfg(test)]
fn begun_since(work: &Work, line: &str, run: RunId, number: usize) -> bool {
    let took = start(work, run, number);
    of_line(work, line).any(|s| s.why.own_id() && s.at > took)
}

/// The reference for `Tally::tried_anew`, reading the work's whole history for a run guard stop or a prompt
/// too long for the model that has no recorded session boundary after it.
#[cfg(test)]
pub(crate) fn tried_anew_read(line_of: &dyn Fn(&CellId) -> Option<String>, work: &Work, line: &str) -> Option<Why> {
    (work.back.iter()).find_map(|(&(run, number), back)| {
        let why = match &**back {
            Back::Failed {
                failure: Failure::Guarded,
                ..
            } => Why::Guarded,
            Back::Failed {
                failure: Failure::PromptTooLong,
                ..
            } => Why::TooLong,
            Back::Failed { failure, why, .. } if decide::run::refused_for_safety(*failure, why) => Why::Flagged,
            _ => return None,
        };
        let started = work.records.started.iter().find(|s| s.run == run)?;
        (line_of(&started.cell).as_deref() == Some(line) && !begun_since(work, line, run, number)).then_some(why)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each reason the driver begins a new session for is told in its own words of the datum, which fill the places they
    // name, inside the datum's `text`; a session the agents' program began again or compacted under its id, and one of
    // a reason no session is begun for any longer, is told nothing. Fails where a reason is told in another's words,
    // where one the driver begins is told nothing, or where the program's own sessions are told. Microseconds.
    #[test]
    fn each_reason_the_driver_begins_a_session_for_is_told_in_its_own_words() {
        let writes = Texts(
            (SESSION_WORDS.iter())
                .map(|word| match *word {
                    "text" => (word.to_string(), "new: {why}".to_string()),
                    _ => (word.to_string(), format!("{word} {{context}} {{limit}} {{was}}")),
                })
                .collect(),
        );
        let told = |why: Why| said(&why, &writes);
        let was = |was: &str| was.to_string();
        assert_eq!(
            told(Why::Limit { context: 9, limit: 5 }).as_deref(),
            Some("new: limit 9 5 {was}")
        );
        assert_eq!(
            told(Why::Program { was: was("codex") }).as_deref(),
            Some("new: program {context} {limit} codex")
        );
        assert_eq!(
            told(Why::Model { was: was("opus") }).as_deref(),
            Some("new: model {context} {limit} opus")
        );
        for (why, words) in [
            (Why::Changed { context: Some(3) }, "changed"),
            (Why::Guarded, "guarded"),
            (Why::TooLong, "too_long"),
            (Why::Flagged, "flagged"),
        ] {
            let expected = format!("new: {words} {{context}} {{limit}} {{was}}");
            assert_eq!(told(why).as_deref(), Some(expected.as_str()));
        }
        for why in [Why::Lost, Why::Compacted, Why::Account { was: None }, Why::Owner] {
            assert_eq!(told(why.clone()), None, "{why:?}");
        }
    }
}
