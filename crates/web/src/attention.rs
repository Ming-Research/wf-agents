//! `GET /api/v1/attention`: what needs whoever plans the work, for the command `wf-agents wait`, as one answer to one
//! request.
//!
//! What it gives is everything the owner's page shows as needing someone, read from the same items the page counts
//! from ([`ItemsCache`]), so that the two never disagree: each thing a work waits on the owner for, as the page counts
//! them in red, and each question of a work that has not ended the owner may answer ahead, as the page counts them in
//! orange; a work at fault, stalled, or whose state cannot be worked out, which the page marks stuck; and, from the
//! records of every work ([`driver::attention`]), the works paused together, the wait every work shares, a project's red
//! main (its tests, or a nightly workflow that failed), a nightly workflow that has not run on main as it usually does,
//! and a pause of the owner's whose items have all ended. Beside them, what holds work back without anyone being
//! asked: a project's turn to check and merge, held by a work whose round or call has been under way longer than
//! [`Times::turn`] while other works wait for it; a round or call that has waited for a runner longer than
//! [`Times::queued`]; a measurement that has waited for its turn on its machine longer than [`Times::machine`], read
//! from the same summary the page draws the wait from, so that it is never one the page counts as waiting on the owner;
//! slots of a project free while items of the project could be let on, as `wf-agents candidates` counts them, a line for
//! each such project; the items that stand at a root, with no parent of their own project and on no flow whose items
//! stand at one ([`driver::parentless`]), those that ended among them, in one line that holds at most [`ROOTS`] of them
//! and says how many more there are; and a work the owner paused without
//! saying why; and what the owner waits on the architect for: from the talks between the two ([`Talks`]), an item whose
//! owner's words the architect has not answered, and, of a work that has not ended, the questions the owner may answer
//! whose latest version has no remark of the architect's. Neither is the owner's to end, and the page counts neither. Two things are said once, as they come, and never again: a work that ended, and a work
//! that came to wait for items none of which is going on.
//! Beside them, what a project's architect asked the overseer and the overseer has not answered, from the overseer's
//! messages ([`OverseerMessages`]): a line for each such project, which stands until the overseer answers or the
//! architect's work ends.
//!
//! Everything else stands until it is handled. Each thing is given at once where it came to stand since the read the
//! mark was given at, and everything that stands is given whole, most pressing first, at the first request and again
//! each time [`Times::again`] has passed since it was last given whole, until it is gone. Each line says since when it
//! has stood: a thing that stands once some time has passed, as a turn held too long, came to stand when that time had
//! passed, and says since when what it is about began.
//!
//! `since` is the mark the last answer gave; with none, what stands is given whole, the works that ended being taken as
//! read. `wait` is how many seconds at most the request is held open while there is nothing: it is answered as soon as
//! there is something, which may be what stands coming due again, or with no line and the mark to give next time once
//! that time has passed; with none, it is answered at once. While it is held, what the engine holds is read again each
//! time something happens, and at each time something comes to stand by time alone.
//!
//! An answer holds at most [`LINES`] lines: where more are due, it says how many it left out, and the next answer, to
//! its mark, gives them at once.
//!
//! A mark that cannot be read, or one later than the engine's clock, is refused with 400; a driver that stopped, and an
//! engine whose loop has ended, answer 503; what cannot be shown, which the engine never makes, 500.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use decide::questions::Standing;
use driver::Driver;
use driver::attention::{self as of, Heed};
use serde::{Deserialize, Serialize};
use service::{Changed, Handle};
use store::WorkNumber;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;
use work::Time;

use crate::interface::{fail, refused};
use crate::items_cache::ItemsCache;
use crate::overseer_messages::OverseerMessages;
use crate::system::{NightlyReason, NightlyRed, RedCheck, RedTest};
use crate::talks::Talks;
use crate::works::{Broken, Halt, Item, Now, Outage, Outages, QuestionPage, Wait, Waited};

/// The most lines an answer holds; how many more there are is said, and they come at the next request.
pub const LINES: usize = 20;

/// The most items the line of those that stand at a root holds whole.
pub const ROOTS: usize = 20;

/// The most items the line of those that stand at a root names by their numbers alone, after the [`ROOTS`] it holds
/// whole.
pub const ROOT_NUMBERS: usize = 100;

/// The times `wait` goes by, in milliseconds, as the installation's settings give them (`wait` in `install.toml`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Times {
    /// How long after what stands was last given whole it is given whole again.
    pub again: u64,
    /// How long a work's round or call may be under way while the work holds its project's turn to check and merge and
    /// others wait for it, before that is something to handle.
    pub turn: u64,
    /// How long a round or call may wait for a runner before that is something to handle.
    pub queued: u64,
    /// How long a measurement may wait for its turn on its machine before that is something to handle.
    pub machine: u64,
}

/// What needs the planner: what came since the mark, or what stands, given whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attention {
    /// Whether the answer gives what stands whole, as it does with no mark and each time [`Times::again`] has passed,
    /// besides what came since the mark.
    pub whole: bool,
    /// At most [`LINES`] of them: what stands, most pressing first, then the works that ended and those that came to
    /// wait for items none of which is going on, oldest first.
    pub lines: Vec<Line>,
    /// How many more there are, which come at the next request with `mark`.
    pub left_out: usize,
    /// The mark to give next time.
    pub mark: String,
    /// How long after it was given whole what stands is given whole again, in milliseconds.
    pub again: u64,
}

/// Something for the planner, and since when it stands, in milliseconds since the start of 1970.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Line {
    /// Works stand paused in a batch, the earliest pressed at this time, by the owner's Pause all or by the engine as it
    /// started with works going on, so many of each: none begins a round but to answer a person's words to its cell,
    /// until the owner lets it on, which Start all does for them all. It is about no work.
    Together { since: u64, by_owner: u64, by_engine: u64 },
    /// No agent's round of any work begins: a round failed for a cause every work shares. It is about no work. Where
    /// the cause is the agents' command line, which cannot run until the owner mends it, what the owner does, in the
    /// words beside the flow of the work whose round met it (`owner.mend`), said here alone.
    Agents {
        since: u64,
        outage: Outage,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mend: Option<String>,
    },
    /// The main branch of the project is red on these tests, which the check before a merge found failing on its head,
    /// since the time its red began; these works wait for it to pass. It is about no work.
    MainRed {
        since: u64,
        project: String,
        tests: Vec<RedTest>,
        /// The checks the project's fast workflow runs by name that the check found failing on its head as well.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        checks: Vec<RedCheck>,
        works: Vec<Of>,
        /// The nightly workflows of the project that failed on main, which no work waits for; what a job's failed step
        /// printed is left out, which only the System view carries.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        nightly: Vec<NightlyRed>,
    },
    /// A nightly workflow of the project has not run on main as it usually does, or GitHub refused what the engine asked
    /// of it, which no wait mends. It is about no work.
    NightlyUnknown {
        since: u64,
        project: String,
        workflow: String,
        reason: NightlyReason,
    },
    /// The engine added this observation, at this time, and it stands until an item takes it in or it is deleted: for
    /// the work, which had ended and could not take what happened to it, so that the engine could not pause it, or to
    /// say that a step became slower or that a CI machine's load went past the line of its own history. A step that
    /// became slower from a commit no work merged is of no work, and a machine's load is no work's.
    Observed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of: Option<Of>,
        since: u64,
        observation: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    /// The work's records cannot be those of a work.
    Fault { of: Of, since: u64, now: Now },
    /// The engine cannot work out what the work does now ([`Now::Broken`]), since the last thing that happened to it.
    Broken { of: Of, since: u64, now: Now },
    /// The work is stalled: no cell will write what it waits for, and nothing pauses it.
    Stalled { of: Of, since: u64, now: Now },
    /// The work waits on the owner, for each of these, as the page counts them: since it came to as its records read
    /// it, else since the wait every work shares began where it waits in that, else since the last thing that happened
    /// to it.
    ForAPerson {
        of: Of,
        since: u64,
        now: Now,
        waits: Vec<Wait>,
    },
    /// The project's turn to check and merge is held by this work, whose round or call has been under way since this
    /// time, as it does now, while these works wait for the turn.
    Turn {
        since: u64,
        project: Option<String>,
        holder: Of,
        now: Now,
        waiting: Vec<Of>,
    },
    /// A round or call of the work has waited for this runner since this time, as what carries it out has said since
    /// the engine started.
    Queued {
        of: Of,
        since: u64,
        runner: String,
        now: Now,
    },
    /// A measurement the work's call asked for has waited since this time for its turn on this machine, on which one
    /// measurement runs at a time: behind this work's measurement, where the engine's turns know the one that has the
    /// turn, and else behind a run on the machine they do not know, as one asked for before the engine started again.
    Machine {
        of: Of,
        since: u64,
        machine: String,
        behind: Option<Of>,
        now: Now,
    },
    /// The owner may answer these questions of the work ahead, as the page counts them, since the oldest was asked.
    Ahead { of: Of, since: u64, questions: Vec<Asked> },
    /// The owner's pause of the work waited for these items to merge or be cancelled, and each has: the work is paused
    /// still, and only the owner lets it on. `now` is the pause, which has the reason it was made for.
    PauseOver {
        of: Of,
        since: u64,
        items: Vec<u64>,
        now: Now,
    },
    /// The owner paused the work, at this time, and said no reason.
    Unexplained { of: Of, since: u64, now: Now },
    /// Of so many slots of the project, so many are free, while so many items of the project could be let on, the first
    /// of them since this time.
    Slots {
        since: u64,
        project: String,
        slots: u64,
        free: u64,
        items: usize,
    },
    /// These items stand at a root, with no parent of their own project, and are on no flow whose items stand at one
    /// ([`driver::parentless`]): of an item that has not ended, no item of its project that depends on it has not
    /// ended. The line is as new as the newest of them, and holds at
    /// most [`ROOTS`] of them whole, those that have not ended first, and then the newest to stand there; `more` are
    /// left out of those, and `others` names the first of these by their numbers, at most [`ROOT_NUMBERS`]: the rest
    /// come as these are given a parent.
    Roots {
        since: u64,
        items: Vec<Rooted>,
        more: u64,
        others: Vec<u64>,
    },
    /// The work waits for these items, none of which is going on.
    ItemsNotGoingOn {
        of: Of,
        since: u64,
        now: Now,
        items: Vec<NotGoingOn>,
    },
    /// The owner said something in the item's talk that the architect has not answered, since this time: so many
    /// messages, the oldest said then. The talk is no work's: the item's work may be going on, paused or ended.
    Talk { of: Of, since: u64, messages: u64 },
    /// The architect of the project, the work and item `of`, asked the overseer so many things it has not answered,
    /// since this time, when the oldest was asked: the requests among the overseer's messages
    /// ([`crate::overseer_messages`]).
    Requests {
        of: Of,
        since: u64,
        project: String,
        requests: u64,
    },
    /// These questions of the work the owner may answer, now or ahead, have no remark of the architect's on their
    /// latest version, since the oldest of those versions was asked.
    Unremarked {
        of: Of,
        since: u64,
        questions: Vec<Unremarked>,
    },
    /// The work ended, merged or cancelled.
    Ended { of: Of, since: u64, now: Now },
}

/// The work a line is of, with its item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Of {
    pub work: u64,
    pub item: u64,
    pub title: String,
}

/// An item that stands at a root: whether its work has ended, and since when it has stood there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rooted {
    pub of: Of,
    pub ended: bool,
    pub since: u64,
}

/// A question the owner may answer ahead: its name, and when its latest version was asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    pub name: String,
    pub since: u64,
}

/// A question whose latest version has no remark of the architect's: its name, that version, by its number among the
/// versions of its cell's questions, and when it was asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unremarked {
    pub name: String,
    pub version: u64,
    pub since: u64,
}

/// An item waited for that is not going on, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotGoingOn {
    pub item: u64,
    pub why: Stuck,
}

/// Why an item waited for is not going on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stuck {
    /// The owner paused its work, or it was added paused and not let on.
    Paused,
    /// Its work waits on the owner.
    ForAPerson,
    /// Its work is stalled.
    Stalled,
    /// Its work waits in turn for items none of which is going on.
    ItemsNotGoingOn,
    /// Its work's records cannot be those of a work.
    Fault,
}

impl Stuck {
    fn of(why: of::Stuck) -> Stuck {
        match why {
            of::Stuck::Paused => Stuck::Paused,
            of::Stuck::ForAPerson => Stuck::ForAPerson,
            of::Stuck::Stalled => Stuck::Stalled,
            of::Stuck::ItemsNotGoingOn => Stuck::ItemsNotGoingOn,
            of::Stuck::Fault => Stuck::Fault,
        }
    }
}

/// A place in what was given: the time of the read an answer was made from, what came to stand after which is new to
/// the next answer; when what stands is next given whole; where an answer giving what stands whole was cut, how many of
/// it, from the most pressing, were given, so that the next gives the rest, else nought; where an answer was cut before
/// a work that ended or came to wait for items none of which is going on, that one, by when it did and its number, else
/// none, the next giving those after the read; and the things given that came to stand in the very millisecond of the
/// read, by their keys ([`Line::key`]), which are not new to the next answer though what comes in that millisecond
/// after the read is.
/// Written as those numbers joined by dots, the two of the work only where there is one, then each key as eight hex
/// digits after a dash: `1800000000000.1800000300000.0`, `1800000000000.1800000000000.20.1799999000000.7-0f3a29c1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    read: Time,
    due: Time,
    from: usize,
    told: Option<(Time, u64)>,
    seen: Vec<u32>,
}

/// Why a text is no mark, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable(pub String);

impl Mark {
    /// Reads a mark as [`Mark`]'s text writes it.
    pub fn read(text: &str) -> Result<Mark, Unreadable> {
        let unreadable = || {
            Unreadable(format!(
                "{text:?} is not a mark: a mark is three or five numbers joined by dots, then any keys of eight hex \
                 digits each after a dash, such as 1800000000000.1800000300000.0"
            ))
        };
        let mut pieces = text.trim().split('-');
        // default: `Mark::read` takes the first piece of a split, which always exists, and an empty or odd piece is
        // refused as `Unreadable` (the `_` arm refuses too).
        let numbers = pieces.next().unwrap_or_default();
        let seen = pieces
            .map(
                |key| match key.len() == 8 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
                    true => u32::from_str_radix(key, 16).map_err(|_| unreadable()),
                    false => Err(unreadable()),
                },
            )
            .collect::<Result<Vec<u32>, Unreadable>>()?;
        let parts = (numbers.split('.'))
            .map(|part| {
                if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(unreadable());
                }
                part.parse::<u64>().map_err(|_| unreadable())
            })
            .collect::<Result<Vec<u64>, Unreadable>>()?;
        let from = |n: u64| usize::try_from(n).map_err(|_| unreadable());
        match parts[..] {
            [read, due, n] => Ok(Mark {
                read: Time(read),
                due: Time(due),
                from: from(n)?,
                told: None,
                seen,
            }),
            [read, due, n, at, work] => Ok(Mark {
                read: Time(read),
                due: Time(due),
                from: from(n)?,
                told: Some((Time(at), work)),
                seen,
            }),
            _ => Err(unreadable()),
        }
    }

    /// Whether the thing is new to the answer to this mark: it came to stand after the read, or in its very millisecond
    /// and was not given then.
    fn gives_new(&self, thing: &Thing) -> bool {
        thing.came > self.read || (thing.came == self.read && !self.seen.contains(&thing.line.key()))
    }

    /// Whether the work that ended or came to wait for items none of which is going on is new to the answer to this
    /// mark: from where an answer was cut before such works, where one was, else as any thing is.
    fn gives_told(&self, thing: &Thing) -> bool {
        match self.told {
            Some(from) => (thing.came, thing.work) >= from,
            None => self.gives_new(thing),
        }
    }
}

impl std::fmt::Display for Mark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.read.0, self.due.0, self.from)?;
        if let Some((at, work)) = self.told {
            write!(f, ".{}.{work}", at.0)?;
        }
        for key in &self.seen {
            write!(f, "-{key:08x}")?;
        }
        Ok(())
    }
}

/// One thing for the planner, as an answer chooses among them: its line; how pressing it is, the least the most; when
/// it came to stand, which says whether it is new to a mark; whether it is told once as it comes, and given whole with
/// nothing else; and the work it is of, which orders things alike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Thing {
    pub(crate) line: Line,
    pub(crate) rank: u8,
    pub(crate) came: Time,
    pub(crate) once: bool,
    pub(crate) work: u64,
}

impl Line {
    /// What tells this thing from every other that stands at once: its kind, its work, and the project or runner where
    /// it names one, as 32 bits of their FNV-1a hash. A mark names by it what it gave in the millisecond of its read.
    pub fn key(&self) -> u32 {
        let joined: String;
        let (kind, work, name): (u8, u64, &str) = match self {
            Line::Together { .. } => (0, 0, ""),
            Line::Agents { outage, .. } => (1, outage.work, ""),
            Line::MainRed { project, .. } => (2, 0, project.as_str()),
            Line::NightlyUnknown { project, workflow, .. } => {
                joined = format!("{project}\n{workflow}");
                (20, 0, joined.as_str())
            }
            Line::Fault { of, .. } => (3, of.work, ""),
            Line::Broken { of, .. } => (4, of.work, ""),
            Line::Stalled { of, .. } => (5, of.work, ""),
            Line::ForAPerson { of, .. } => (6, of.work, ""),
            // default: `Line::Turn` has an optional project, and a turn with none hashes with an empty name.
            Line::Turn { holder, project, .. } => (7, holder.work, project.as_deref().unwrap_or_default()),
            Line::Queued { of, runner, .. } => (8, of.work, runner.as_str()),
            Line::Ahead { of, .. } => (9, of.work, ""),
            Line::PauseOver { of, .. } => (10, of.work, ""),
            Line::Unexplained { of, .. } => (11, of.work, ""),
            Line::Slots { project, .. } => (12, 0, project.as_str()),
            Line::Roots { .. } => (13, 0, ""),
            Line::ItemsNotGoingOn { of, .. } => (14, of.work, ""),
            Line::Ended { of, .. } => (15, of.work, ""),
            Line::Machine { of, machine, .. } => (16, of.work, machine.as_str()),
            Line::Talk { of, .. } => (17, of.work, ""),
            Line::Unremarked { of, .. } => (18, of.work, ""),
            // An observation is told from the work's others by its number, which the hash takes as the work's.
            Line::Observed { observation, .. } => (19, *observation, ""),
            Line::Requests { of, project, .. } => (21, of.work, project.as_str()),
        };
        let bytes = std::iter::once(kind).chain(work.to_le_bytes()).chain(name.bytes());
        let hash = bytes.fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        (hash ^ (hash >> 32)) as u32
    }

    /// Since when it stands.
    pub fn since(&self) -> u64 {
        match self {
            Line::Together { since, .. }
            | Line::Agents { since, .. }
            | Line::MainRed { since, .. }
            | Line::NightlyUnknown { since, .. }
            | Line::Observed { since, .. }
            | Line::Fault { since, .. }
            | Line::Broken { since, .. }
            | Line::Stalled { since, .. }
            | Line::ForAPerson { since, .. }
            | Line::Turn { since, .. }
            | Line::Queued { since, .. }
            | Line::Machine { since, .. }
            | Line::Ahead { since, .. }
            | Line::PauseOver { since, .. }
            | Line::Unexplained { since, .. }
            | Line::Slots { since, .. }
            | Line::Roots { since, .. }
            | Line::ItemsNotGoingOn { since, .. }
            | Line::Talk { since, .. }
            | Line::Requests { since, .. }
            | Line::Unremarked { since, .. }
            | Line::Ended { since, .. } => *since,
        }
    }
}

/// What an answer gives, and the mark to give next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Given {
    pub(crate) whole: bool,
    pub(crate) lines: Vec<Line>,
    pub(crate) left_out: usize,
    pub(crate) mark: Mark,
}

/// What of these things the answer to the mark gives at this time, what stands being given whole again this long after
/// it was last given whole. With no mark, what stands, whole, and nothing that is told once: the works that ended are
/// taken as read. With one, what is new to it, and what stands, whole, where it is due or an answer before was cut while
/// giving it.
pub(crate) fn answer(things: Vec<Thing>, mark: Option<&Mark>, now: Time, again: u64) -> Given {
    let (mut stands, mut once): (Vec<Thing>, Vec<Thing>) = things.into_iter().partition(|thing| !thing.once);
    stands.sort_by_key(|thing| (thing.rank, thing.line.since(), thing.work));
    once.sort_by_key(|thing| (thing.came, thing.work));
    let whole = mark.is_none_or(|mark| mark.from > 0 || now >= mark.due);
    // default: no mark means "from the start", and a mark with no `told` pair is the pre-`told` mark format, so the
    // defaults are the mark's meaning.
    let from = mark.map_or(0, |mark| mark.from);
    let due: Vec<(usize, &Thing)> = (stands.iter().enumerate())
        .filter(|(at, thing)| (whole && *at >= from) || mark.is_some_and(|mark| mark.gives_new(thing)))
        .collect();
    let told: Vec<&Thing> = match mark {
        None => Vec::new(),
        Some(mark) => once.iter().filter(|thing| mark.gives_told(thing)).collect(),
    };
    let given = due.len().min(LINES);
    let room = LINES - given;
    let told_given = told.len().min(room);
    let (left, told_left) = (due.len() - given, told.len() - told_given);
    let (due_next, from_next) = match (whole, left > 0) {
        // The rest of what stands comes at once, from after the last given.
        (true, true) => (now, due[given - 1].0.max(from) + 1),
        (true, false) => (Time(now.0.saturating_add(again)), 0),
        // What came is more than an answer holds: what stands comes whole at once, which holds it.
        (false, true) => (now, 0),
        // default: no mark means "from the start", and a mark with no `told` pair is the pre-`told` mark format, so the
        // defaults are the mark's meaning.
        (false, false) => (mark.map_or(now, |mark| mark.due), 0),
    };
    let told_next = (told_left > 0).then(|| match told_given {
        // default: no mark means "from the start", and a mark with no `told` pair is the pre-`told` mark format, so the
        // defaults are the mark's meaning.
        0 => mark.map_or((now, 0), |mark| mark.told.unwrap_or((mark.read, 0))),
        n => (told[n - 1].came, told[n - 1].work + 1),
    });
    let given: Vec<&Thing> = (due.iter().take(given).map(|(_, thing)| *thing))
        .chain(told.iter().take(told_given).copied())
        .collect();
    let mut seen: Vec<u32> = (given.iter())
        .filter(|thing| thing.came == now)
        .map(|thing| thing.line.key())
        .collect();
    seen.sort_unstable();
    seen.dedup();
    let lines = given.iter().map(|thing| thing.line.clone()).collect();
    Given {
        whole,
        lines,
        left_out: left + told_left,
        mark: Mark {
            read: now,
            due: due_next,
            from: from_next,
            told: told_next,
            seen,
        },
    }
}

/// Every thing for the planner, as the items the page counts from and the driver's records say them at this time, and
/// the first time after it at which one comes to stand by time alone, where one will.
pub(crate) struct Gathered {
    pub(crate) things: Vec<Thing>,
    pub(crate) next: Option<Time>,
}

/// Why no answer could be given.
pub(crate) enum Failed {
    /// The mark is later than the engine's clock: no answer of this engine gave it.
    Later,
    /// The driver stopped, by this fault.
    Stopped(driver::Fault),
    /// What the records name the driver does not hold.
    Broken(Broken),
}

/// Gathers every thing for the planner from the items as the page reads them, checked against the driver first, and
/// from the driver's own lines and records, and from how the items' talks and the overseer's messages stand, at this
/// time, going by these times.
pub(crate) fn gather(
    cache: &Arc<ItemsCache>,
    driver: &Driver,
    now: Time,
    times: &Times,
    (talks, overseer): (&[store::TalkStanding], &[store::OverseerStanding]),
) -> Result<Gathered, Failed> {
    let heeds = driver.attention().map_err(Failed::Stopped)?;
    cache.check(driver, now).map_err(Failed::Broken)?;
    let items = cache.items();
    let by_work: BTreeMap<u64, &Item> = items.iter().map(|item| (item.work.number, item)).collect();
    let by_item: BTreeMap<u64, &Item> = items.iter().map(|item| (item.number, item)).collect();
    let at_once = driver.at_once();
    let outages = Outages::of(&at_once);
    let mut things = Vec::new();
    // Since when each work has waited on the owner, and when each work that ended did, as the records read them.
    let mut owner_since: BTreeMap<u64, Time> = BTreeMap::new();
    let mut ended: BTreeMap<u64, Time> = BTreeMap::new();
    let thing = |line: Line, rank: u8, came: Time, work: u64| Thing {
        line,
        rank,
        came,
        once: false,
        work,
    };
    for heeded in heeds {
        let since = heeded.since;
        match heeded.heed {
            Heed::Together { by_owner, by_engine } => things.push(thing(
                Line::Together {
                    since: since.0,
                    by_owner: by_owner as u64,
                    by_engine: by_engine as u64,
                },
                0,
                since,
                0,
            )),
            Heed::Agents { outage } => {
                let mend = (outage.down().0 == decide::run::Failure::CannotRun)
                    .then(|| driver.work(outage.work))
                    .flatten()
                    .map(|kept| kept.flow.waits.owner.mend.clone());
                things.push(thing(
                    Line::Agents {
                        since: since.0,
                        outage: Outage::of(&outage, at_once.gate().holds_agents()),
                        mend,
                    },
                    0,
                    since,
                    outage.work.0,
                ));
            }
            Heed::MainRed {
                project,
                tests,
                checks,
                works,
                nightly,
                came,
            } => {
                let works = (works.iter())
                    .map(|work| item_of(&by_work, work.0).map(of_item))
                    .collect::<Result<_, _>>()?;
                things.push(thing(
                    Line::MainRed {
                        since: since.0,
                        project,
                        tests: tests.iter().map(RedTest::of).collect(),
                        checks: checks.iter().map(RedCheck::of).collect(),
                        works,
                        nightly: (nightly.iter())
                            .map(|failure| NightlyRed::of(failure).without_tails())
                            .collect(),
                    },
                    0,
                    // A nightly run ends before the engine reads it, and a nightly failure may join a red that stood:
                    // what is new to a request held open is when the red last came to be news, not since when it is red.
                    came,
                    0,
                ));
            }
            Heed::NightlyUnknown {
                project,
                workflow,
                reason,
            } => {
                things.push(thing(
                    Line::NightlyUnknown {
                        since: since.0,
                        project,
                        workflow,
                        reason: NightlyReason::of(&reason),
                    },
                    0,
                    since,
                    0,
                ));
            }
            Heed::Observed {
                observation,
                title,
                work,
            } => {
                let of = match work {
                    Some(work) => Some(of_item(item_of(&by_work, work.0)?)),
                    None => None,
                };
                let line = Line::Observed {
                    of,
                    since: since.0,
                    observation,
                    title,
                };
                // default: an observation of no work has no work number to order by, and comes before those of a work that
                // came at the same time.
                things.push(thing(line, 2, since, work.map_or(0, |work| work.0)));
            }
            Heed::Fault { work } => {
                let item = item_of(&by_work, work.0)?;
                let line = Line::Fault {
                    of: of_item(item),
                    since: since.0,
                    now: item.work.now.clone(),
                };
                things.push(thing(line, 1, since, work.0));
            }
            Heed::Stalled { work } => {
                let item = item_of(&by_work, work.0)?;
                let line = Line::Stalled {
                    of: of_item(item),
                    since: since.0,
                    now: item.work.now.clone(),
                };
                things.push(thing(line, 1, since, work.0));
            }
            Heed::ForAPerson { work } => {
                owner_since.insert(work.0, since);
            }
            Heed::PauseOver { work, items } => {
                let item = item_of(&by_work, work.0)?;
                let line = Line::PauseOver {
                    of: of_item(item),
                    since: since.0,
                    items: items.iter().map(|item| item.0).collect(),
                    now: item.work.now.clone(),
                };
                things.push(thing(line, 5, since, work.0));
            }
            Heed::ItemsNotGoingOn { work, items } => {
                let item = item_of(&by_work, work.0)?;
                let line = Line::ItemsNotGoingOn {
                    of: of_item(item),
                    since: since.0,
                    now: item.work.now.clone(),
                    items: (items.iter())
                        .map(|on| NotGoingOn {
                            item: on.item.0,
                            why: Stuck::of(on.why),
                        })
                        .collect(),
                };
                things.push(Thing {
                    once: true,
                    ..thing(line, 8, since, work.0)
                });
            }
            Heed::Ended { work, .. } => {
                ended.insert(work.0, since);
                let item = item_of(&by_work, work.0)?;
                let line = Line::Ended {
                    of: of_item(item),
                    since: since.0,
                    now: item.work.now.clone(),
                };
                things.push(Thing {
                    once: true,
                    ..thing(line, 8, since, work.0)
                });
            }
        }
    }
    let shared_since = outages.agents.as_ref().map(|outage| Time(outage.since));
    let mut next: Option<Time> = None;
    // default: no wake time yet means the first time given is the earliest.
    let mut wake = |at: Time| next = Some(next.map_or(at, |next: Time| next.min(at)));
    // Who waits for each work's turn to check and merge, with since when each has wanted it.
    let mut turns: BTreeMap<u64, Vec<(Of, Time)>> = BTreeMap::new();
    for item in &items {
        let s = &item.work;
        let work = s.number;
        let going = !matches!(s.now, Now::Merged { .. } | Now::Cancelled { .. });
        // default: a work with no activity yet was last active when it was added.
        let last = Time(s.last.unwrap_or(s.added));
        if !s.waits.is_empty() {
            let since = (owner_since.get(&work).copied())
                .or_else(|| shared_since.filter(|_| s.waits.iter().any(|wait| wait.key == driver::owner::AGENTS)))
                // default: a work waiting for nothing in particular has waited since its last activity.
                .unwrap_or(last);
            let line = Line::ForAPerson {
                of: of_item(item),
                since: since.0,
                now: s.now.clone(),
                waits: s.waits.clone(),
            };
            things.push(thing(line, 2, since, work));
        }
        if matches!(s.now, Now::Broken { .. }) {
            let line = Line::Broken {
                of: of_item(item),
                since: last.0,
                now: s.now.clone(),
            };
            things.push(thing(line, 1, last, work));
        }
        if !going {
            continue;
        }
        if s.ahead > 0 {
            let questions = ahead(driver, item)?;
            if let (Some(oldest), Some(newest)) = (
                questions.iter().map(|q| q.since).min(),
                questions.iter().map(|q| q.since).max(),
            ) {
                let line = Line::Ahead {
                    of: of_item(item),
                    since: oldest,
                    questions,
                };
                things.push(thing(line, 4, Time(newest), work));
            }
        }
        // A work at fault takes no remark and no answer, and one whose state cannot be worked out has questions that
        // cannot be read: each has its own line.
        if !matches!(s.now, Now::Fault { .. } | Now::Broken { .. }) {
            let questions = unremarked(driver, item)?;
            if let (Some(oldest), Some(newest)) = (
                questions.iter().map(|q| q.since).min(),
                questions.iter().map(|q| q.since).max(),
            ) {
                let line = Line::Unremarked {
                    of: of_item(item),
                    since: oldest,
                    questions,
                };
                things.push(thing(line, 2, Time(newest), work));
            }
        }
        if let Some(since) = unexplained(driver, work) {
            let line = Line::Unexplained {
                of: of_item(item),
                since: since.0,
                now: s.now.clone(),
            };
            things.push(thing(line, 5, since, work));
        }
        if let Now::Waits { on, .. } = &s.now {
            for waited in on {
                if let Waited::Turn { holder, since } = waited {
                    turns.entry(*holder).or_default().push((of_item(item), Time(*since)));
                }
            }
        }
        for (_, runner, since) in driver.queued_of(WorkNumber(work)) {
            let came = Time(since.0.saturating_add(times.queued));
            if came > now {
                wake(came);
                continue;
            }
            let line = Line::Queued {
                of: of_item(item),
                since: since.0,
                runner: runner.to_string(),
                now: s.now.clone(),
            };
            things.push(thing(line, 3, came, work));
        }
        // A measurement's wait for its machine, as the page's own summary of the work has it.
        let calls = match &s.now {
            Now::Waits { on, .. } => on.as_slice(),
            _ => &[],
        };
        for waited in calls {
            let Waited::Halt {
                machine: Some(wait), ..
            } = waited
            else {
                continue;
            };
            let came = Time(wait.since.saturating_add(times.machine));
            if came > now {
                wake(came);
                continue;
            }
            let behind = match wait.behind {
                Some(holder) => Some(of_item(item_of(&by_work, holder)?)),
                None => None,
            };
            let line = Line::Machine {
                of: of_item(item),
                since: wait.since,
                machine: wait.machine.clone(),
                behind,
                now: s.now.clone(),
            };
            things.push(thing(line, 3, came, work));
        }
    }
    // The items that stand at a root with no parent of their own project, in one line: an item on a flow whose items
    // stand at a root, as a project's root is, stands there rightly and is none of them.
    let nodes: Vec<driver::Node<'_, u64, Option<&str>>> = (items.iter())
        .map(|item| {
            let ended = matches!(item.work.now, Now::Merged { .. } | Now::Cancelled { .. });
            (
                item.number,
                item.project.as_deref(),
                item.depends_on.as_slice(),
                ended,
                item.work.root,
            )
        })
        .collect();
    let parentless = driver::parentless(&nodes);
    let ends = (items.iter()).filter_map(|other| {
        let at = *ended.get(&other.work.number)?;
        Some((other.depends_on.as_slice(), other.project.as_deref(), at))
    });
    // Since when each item has stood at a root, read of one entry of the ends of the items that depend on it and one of
    // what the driver keeps of the changes that stopped items depending on it.
    let under = ended_under(ends);
    let roots: Vec<Rooted> = (items.iter())
        .filter(|item| parentless.contains(&item.number))
        .map(|item| {
            let project = item.project.as_deref();
            let released = driver.released_since(store::ItemNumber(item.number), project);
            Rooted {
                of: of_item(item),
                ended: matches!(item.work.now, Now::Merged { .. } | Now::Cancelled { .. }),
                since: root_since((item.number, project, Time(item.added)), &under, released).0,
            }
        })
        .collect();
    if let Some((since, line)) = roots_line(roots) {
        things.push(thing(line, 7, since, 0));
    }
    // What the owner said in an item's talk that the architect has not answered: it came when the newest of it was said,
    // so that a message said while others stand unanswered is new to a mark that has seen them.
    for talk in talks {
        let Some(owner) = talk.owner else {
            continue;
        };
        let item = by_item.get(&talk.item.0).ok_or_else(|| {
            Failed::Broken(Broken(format!(
                "item {number} has a talk and the engine has no such item",
                number = talk.item
            )))
        })?;
        let line = Line::Talk {
            of: of_item(item),
            since: owner.first.0,
            messages: owner.count,
        };
        things.push(thing(line, 2, owner.last, item.work.number));
    }
    things.extend(requests(overseer, |work| {
        let item = item_of(&by_work, work)?;
        let ended = matches!(item.work.now, Now::Merged { .. } | Now::Cancelled { .. });
        Ok((of_item(item), ended))
    })?);
    for (holder, waiting) in turns {
        let held = item_of(&by_work, holder)?;
        let Some(under_way) = under_way(&held.work.now) else {
            continue;
        };
        // default: no one waiting for the turn means it is wanted from when the work came under way.
        let wanted = waiting.iter().map(|(_, since)| *since).min().unwrap_or(under_way);
        let came = Time(under_way.0.saturating_add(times.turn)).max(wanted);
        if came > now {
            wake(came);
            continue;
        }
        let line = Line::Turn {
            since: under_way.0,
            project: held.project.clone(),
            holder: of_item(held),
            now: held.work.now.clone(),
            waiting: waiting.into_iter().map(|(of, _)| of).collect(),
        };
        things.push(thing(line, 3, came, holder));
    }
    // Each project's free slots against the items of that project that could be let on: a slot of one project is no
    // room for another's items.
    let candidates = crate::plan::could_be_let_on(driver);
    for slots in crate::works::ProjectSlots::of(driver) {
        let free = slots.free();
        let ours: Vec<u64> = (candidates.iter())
            .filter(|(_, project)| project.as_deref() == Some(slots.project.as_str()))
            .map(|(item, _)| *item)
            .collect();
        if free == 0 || ours.is_empty() {
            continue;
        }
        let ready = (ours.iter())
            .map(|item| ready_since(driver, *item, &by_item, &ended))
            .collect::<Result<Vec<Time>, Failed>>()?;
        if let (Some(first), Some(last)) = (ready.iter().min(), ready.iter().max()) {
            let line = Line::Slots {
                since: first.0,
                project: slots.project.clone(),
                slots: slots.slots,
                free,
                items: ours.len(),
            };
            things.push(thing(line, 6, *last, 0));
        }
    }
    Ok(Gathered { things, next })
}

/// The item whose work is of this number.
fn item_of<'a>(by_work: &BTreeMap<u64, &'a Item>, work: u64) -> Result<&'a Item, Failed> {
    (by_work.get(&work).copied()).ok_or_else(|| {
        let work = WorkNumber(work);
        Failed::Broken(Broken(format!("there is no item of work {work}")))
    })
}

/// The lines of the requests the overseer has not answered, one for each project whose architect made one, as the
/// overseer's messages stand: each of the work that made the newest of them, as `asking` gives it with whether it has
/// ended, standing in the rank of what the owner said in a talk, since the oldest was made, and new to a mark as the
/// newest was made, so that a request made while others stand unanswered is new to a mark that has seen them. A
/// project whose asking work has ended has none: no architect is there to be answered.
pub(crate) fn requests(
    overseer: &[store::OverseerStanding],
    asking: impl Fn(u64) -> Result<(Of, bool), Failed>,
) -> Result<Vec<Thing>, Failed> {
    let mut things = Vec::new();
    for standing in overseer {
        let (Some(requests), Some(work)) = (standing.requests, standing.asking) else {
            continue;
        };
        let (of, ended) = asking(work.0)?;
        if ended {
            continue;
        }
        things.push(Thing {
            line: Line::Requests {
                of,
                since: requests.first.0,
                project: standing.project.clone(),
                requests: requests.count,
            },
            rank: 2,
            came: requests.last,
            once: false,
            work: work.0,
        });
    }
    Ok(things)
}

/// The work of an item, as a line names it.
fn of_item(item: &Item) -> Of {
    Of {
        work: item.work.number,
        item: item.number,
        title: item.title.clone(),
    }
}

/// The questions of the item's work, as the page has them, each with when its latest version was asked.
fn questions(driver: &Driver, item: &Item) -> Result<Vec<(QuestionPage, u64)>, Failed> {
    let kept = kept_of(driver, item)?;
    let standing = decide::questions::questions(&kept.work.records);
    (QuestionPage::all(&kept).map_err(Failed::Broken)?.into_iter())
        .map(|q| -> Result<(QuestionPage, u64), Failed> {
            let asked = (standing.get(q.name.as_str())).and_then(|standing| kept.work.time_of(standing.latest.at));
            match asked {
                Some(at) => Ok((q, at.0)),
                None => {
                    let (work, name) = (kept.head.number, &q.name);
                    Err(Failed::Broken(Broken(format!(
                        "{work} has no time its question {name} was asked at"
                    ))))
                }
            }
        })
        .collect()
}

/// The item's work, as the driver holds it.
fn kept_of<'a>(driver: &'a Driver, item: &Item) -> Result<driver::Kept<'a>, Failed> {
    let work = WorkNumber(item.work.number);
    (driver.work(work)).ok_or_else(|| Failed::Broken(Broken(format!("there is no work {work}"))))
}

/// The questions of the item's work the owner may answer ahead, as the page counts them ([`QuestionPage::ahead`]),
/// each with when its latest version was asked.
fn ahead(driver: &Driver, item: &Item) -> Result<Vec<Asked>, Failed> {
    Ok((questions(driver, item)?.into_iter())
        .filter(|(q, _)| q.is_ahead(&item.work.waits))
        .map(|(q, since)| Asked { name: q.name, since })
        .collect())
}

/// The questions of the item's work the owner may answer, now or ahead, whose latest version has no remark of the
/// architect's.
fn unremarked(driver: &Driver, item: &Item) -> Result<Vec<Unremarked>, Failed> {
    // The records say whether there can be one, and most works have none: the page of a work's questions is worked out
    // of the whole work, and is not, for every work at every read, where there can be none.
    let kept = kept_of(driver, item)?;
    let lacks = |q: &Standing<'_>| q.unanswered() && work::remark::on_version(kept.work, q.latest.at).is_none();
    if !decide::questions::questions(&kept.work.records).values().any(lacks) {
        return Ok(Vec::new());
    }
    Ok((questions(driver, item)?.into_iter())
        .filter(|(q, _)| q.open() && !q.remarked())
        .filter_map(|(q, since)| {
            Some(Unremarked {
                version: q.version?,
                name: q.name,
                since,
            })
        })
        .collect())
}

/// When the owner paused the work and said no reason, where that is its pause.
fn unexplained(driver: &Driver, work: u64) -> Option<Time> {
    let kept = driver.work(WorkNumber(work))?;
    let pause = decide::pause(&kept.work.records)?;
    let said = pause.why.as_deref().is_some_and(|why| !why.trim().is_empty());
    (pause.by == decide::Pauser::Person && !said)
        .then(|| kept.work.time_of(pause.at))
        .flatten()
}

/// Since when what the work does now has been under way, where it is a round, or the calls of tools the engine carries
/// out that it waits for, from the first made.
fn under_way(now: &Now) -> Option<Time> {
    match now {
        Now::Round { since, .. } => Some(Time(*since)),
        Now::Waits { on, .. } => (on.iter())
            .filter_map(|waited| match waited {
                Waited::Halt {
                    who: None,
                    what: Halt::Tool { .. },
                    made,
                    ..
                } if *made > 0 => Some(Time(*made)),
                _ => None,
            })
            .min(),
        _ => None,
    }
}

/// The line of the items that stand at a root, with the time it is as new as, or none where no item stands at one: the
/// first [`ROOTS`] of them whole, those that have not ended first and then the newest to stand there (the lowest number
/// first among those that came together), how many more there are, and the numbers of the first [`ROOT_NUMBERS`] of
/// these, in that order.
fn roots_line(mut roots: Vec<Rooted>) -> Option<(Time, Line)> {
    if roots.is_empty() {
        return None;
    }
    let since = roots.iter().fold(0, |latest, root| latest.max(root.since));
    roots.sort_by_key(|root| (root.ended, std::cmp::Reverse(root.since), root.of.item));
    let more = roots.len().saturating_sub(ROOTS) as u64;
    let others = (roots.iter().skip(ROOTS).take(ROOT_NUMBERS))
        .map(|root| root.of.item)
        .collect();
    roots.truncate(ROOTS);
    let line = Line::Roots {
        since,
        items: roots,
        more,
        others,
    };
    Some((Time(since), line))
}

/// Of each item and each project, the latest time an item of that project that depends on the item ended, by the item
/// depended on and the project: worked out once a read, in one pass over the items that ended, each given by what it
/// depends on, its project and when it ended.
type EndedUnder<'i> = BTreeMap<(u64, Option<&'i str>), Time>;

/// What says since when each item has stood at a root, of the items that ended ([`EndedUnder`]).
fn ended_under<'i>(ends: impl Iterator<Item = (&'i [u64], Option<&'i str>, Time)>) -> EndedUnder<'i> {
    let mut under = EndedUnder::new();
    for (depends_on, project, at) in ends {
        for on in depends_on {
            let latest = under.entry((*on, project)).or_insert(at);
            *latest = (*latest).max(at);
        }
    }
    under
}

#[cfg(test)]
thread_local! {
    /// How many entries a reading of since when an item has stood at a root read on this thread ([`root_since`]): what
    /// the test of that reading counts.
    static ROOT_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts entries a reading of since when an item has stood at a root read ([`ROOT_READ`]).
#[cfg(test)]
fn count_root_read(entries: usize) {
    ROOT_READ.with(|read| read.set(read.get() + entries));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_root_read(_: usize) {}

/// Since when the item of this number and project, added at this time, has stood at a root: since it was added, or
/// since the last item of its own project that depended on it ended (`ended_under`) or stopped depending on it
/// (`released`, as the driver keeps it, [`Driver::released_since`]), those of other projects being no parent of it.
/// One entry of each is read, however many items and changes there are.
fn root_since<'p>(
    (item, project, added): (u64, Option<&'p str>, Time),
    ended_under: &EndedUnder<'p>,
    released: Option<Time>,
) -> Time {
    count_root_read(1);
    let ended = ended_under.get(&(item, project)).copied();
    [ended, released].into_iter().flatten().fold(added, Time::max)
}

/// Since when the item could be let on: the latest of when its work came to be paused, as it is now, and when each item
/// it depends on, and each its pause waits for, ended.
fn ready_since(
    driver: &Driver,
    item: u64,
    by_item: &BTreeMap<u64, &Item>,
    ended: &BTreeMap<u64, Time>,
) -> Result<Time, Failed> {
    let of = (by_item.get(&item)).ok_or_else(|| {
        let item = store::ItemNumber(item);
        Failed::Broken(Broken(format!("there is no item {item}")))
    })?;
    let kept = driver.work(WorkNumber(of.work.number));
    let pause = kept.as_ref().and_then(|kept| decide::pause(&kept.work.records));
    let paused = (kept.as_ref()).and_then(|kept| paused_since(&kept.work.records).and_then(|at| kept.work.time_of(at)));
    // default: a work that is not paused waits for none.
    let waits_for = pause.map(|pause| pause.waits_for.clone()).unwrap_or_default();
    Ok((of.depends_on.iter().chain(waits_for.iter()))
        .filter_map(|on| by_item.get(on))
        .filter_map(|on| ended.get(&on.work.number))
        .copied()
        .chain(paused)
        .fold(Time(of.added), Time::max))
}

/// Where the work came to be paused, as it is now, without a break: its first pause after it was last let on.
pub(crate) fn paused_since(records: &decide::Records) -> Option<decide::Seq> {
    let let_on = (records.pauses.iter()).filter(|p| !p.paused).map(|p| p.at).max();
    (records.pauses.iter())
        .filter(|p| p.paused && let_on.is_none_or(|on| p.at > on))
        .map(|p| p.at)
        .min()
}

/// What the request asks.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wanted {
    pub since: Option<String>,
    /// How many seconds at most the request is held open while there is nothing.
    pub wait: Option<u64>,
}

/// What needs the planner since the mark, held open as the request asks while there is nothing.
pub(crate) async fn attention(
    State(handle): State<Handle>,
    cache: Arc<ItemsCache>,
    times: Times,
    (talks, overseer): (Talks, OverseerMessages),
    asked: Result<Query<Wanted>, QueryRejection>,
) -> Response {
    let asked = match asked {
        Ok(Query(asked)) => asked,
        Err(rejection) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The request cannot be read: {}.", rejection.body_text()),
            );
        }
    };
    let mut mark = match asked.since.as_deref().map(Mark::read).transpose() {
        Ok(mark) => mark,
        Err(unreadable) => return fail(StatusCode::BAD_REQUEST, format!("{}.", unreadable.0)),
    };
    let until = match asked
        .wait
        .map(|seconds| Instant::now().checked_add(Duration::from_secs(seconds)))
    {
        None => None,
        Some(Some(until)) => Some(until),
        Some(None) => {
            return fail(
                StatusCode::BAD_REQUEST,
                "The time to wait is longer than this machine's clock can count.".to_string(),
            );
        }
    };
    // Listened to before the works, the talks and the overseer's messages are read, so that nothing that happens
    // between is missed: a message said in a talk is an entry of its item's work, so its notice is the work's, and a
    // request of the overseer is kept with the batch of the work that asks, whose notice it is.
    let mut changes = handle.changes();
    loop {
        let standing = match talks.standing().await {
            Ok(standing) => standing,
            Err(words) => {
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("The talks cannot be read: {words}."),
                );
            }
        };
        let messages = match overseer.standing().await {
            Ok(standing) => standing,
            Err(words) => {
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("The overseer's messages cannot be read: {words}."),
                );
            }
        };
        let (cache, since) = (cache.clone(), mark.clone());
        let read = handle.read_at(move |driver, now| -> Result<(Given, Option<Time>, Time), Failed> {
            if let Some(since) = &since
                && since.read > now
            {
                return Err(Failed::Later);
            }
            let gathered = gather(&cache, driver, now, &times, (&standing, &messages))?;
            Ok((
                answer(gathered.things, since.as_ref(), now, times.again),
                gathered.next,
                now,
            ))
        });
        let (given, next, now) = match read.await {
            Ok(Ok(read)) => read,
            Ok(Err(Failed::Later)) => {
                return fail(
                    StatusCode::BAD_REQUEST,
                    "The mark is later than the engine's clock: it is no mark this engine gave.".to_string(),
                );
            }
            Ok(Err(Failed::Stopped(fault))) => {
                return fail(
                    StatusCode::SERVICE_UNAVAILABLE,
                    format!("The engine stopped: {}.", service::Fault::Driver(fault)),
                );
            }
            Ok(Err(Failed::Broken(broken))) => {
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("It cannot be shown: {}.", broken.0),
                );
            }
            Err(refusal) => return refused(&refusal),
        };
        let attention = Attention {
            whole: given.whole,
            lines: given.lines,
            left_out: given.left_out,
            mark: given.mark.to_string(),
            again: times.again,
        };
        let Some(until) = until.filter(|_| attention.lines.is_empty()) else {
            return Json(attention).into_response();
        };
        // Nothing yet: read again from this answer's mark as something happens, as what stands comes due again, or as
        // something comes to stand by time alone, until the time asked for.
        let after = |at: Time| Instant::now() + Duration::from_millis(at.0.saturating_sub(now.0));
        let wake = [Some(given.mark.due), next]
            .into_iter()
            .flatten()
            .map(after)
            .fold(until, Instant::min);
        mark = Some(given.mark);
        match woken(&mut changes, wake).await {
            Woken::TimedOut if wake >= until => return Json(attention).into_response(),
            Woken::TimedOut | Woken::Changed => {}
            Woken::Gone => return refused(&service::Refusal::Gone),
        }
    }
}

/// How the wait of a held request ended.
#[derive(Debug, PartialEq, Eq)]
enum Woken {
    /// The time waited for passed.
    TimedOut,
    /// Something that the works are read again for happened, a message said in a talk among it, or more than the
    /// listener keeps.
    Changed,
    /// The engine's loop ended.
    Gone,
}

/// Waits until `until` for a change the works are read again for, a message said in a talk among them. What the rounds
/// under way have come to is no such change: it comes at every call of every round, and nothing a request is answered
/// with depends on it, so each such notice would make the engine's loop read every work for nothing.
async fn woken(changes: &mut broadcast::Receiver<Changed>, until: Instant) -> Woken {
    loop {
        match tokio::time::timeout_at(until, changes.recv()).await {
            // default: the `Err(_)` of `timeout_at` is exactly the time having run out, which is `Woken::TimedOut`.
            Err(_) => return Woken::TimedOut,
            Ok(Ok(changed)) if changed.only_going() => {}
            Ok(Ok(_) | Err(RecvError::Lagged(_))) => return Woken::Changed,
            Ok(Err(RecvError::Closed)) => return Woken::Gone,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(going: bool, works: Vec<WorkNumber>, items: bool) -> Changed {
        Changed {
            works,
            items,
            copies: false,
            accounts: false,
            observations: false,
            going,
            nightly: false,
            main: false,
        }
    }

    /// A thing that stands, of this rank, of this work, since and come at this time: a line of its work's own, one the
    /// owner may answer questions of ahead, so that each work's line has a key of its own.
    fn stands(rank: u8, work: u64, since: u64) -> Thing {
        Thing {
            line: Line::Ahead {
                of: Of {
                    work,
                    item: work,
                    title: format!("item {work}"),
                },
                since,
                questions: Vec::new(),
            },
            rank,
            came: Time(since),
            once: false,
            work,
        }
    }

    /// A work that ended at this time.
    fn ended(work: u64, since: u64) -> Thing {
        Thing {
            line: Line::Ended {
                of: Of {
                    work,
                    item: work,
                    title: format!("item {work}"),
                },
                since,
                now: Now::Merged { time: Some(9) },
            },
            rank: 8,
            came: Time(since),
            once: true,
            work,
        }
    }

    /// The works the lines are of, in their order.
    fn works(given: &Given) -> Vec<u64> {
        (given.lines.iter())
            .map(|line| match line {
                Line::Ahead { of, .. } | Line::Ended { of, .. } => of.work,
                other => panic!("no such line was made: {other:?}"),
            })
            .collect()
    }

    const AGAIN: u64 = 300_000;

    /// How a project's messages with the overseer stand: so many requests unanswered, made by this work, the oldest and
    /// the newest at these times; none unanswered where the count is nought.
    fn asked(project: &str, work: u64, count: u64, (first, last): (u64, u64)) -> store::OverseerStanding {
        store::OverseerStanding {
            project: project.to_string(),
            messages: count + 1,
            requests: (count > 0).then_some(store::Unanswered {
                count,
                first: Time(first),
                last: Time(last),
            }),
            asking: (count > 0).then_some(WorkNumber(work)),
        }
    }

    // A line of requests stands for each project whose architect asked the overseer things it has not answered: of the
    // work that asked, in the rank of the owner's words in a talk, since the oldest request and new to a mark as the
    // newest was made. A project with none unanswered has none, and so has one whose asking work has ended. Fails where
    // a project with requests has no line, one with none or with its work ended has one, or a line says the wrong
    // work, count, project or times.
    #[test]
    fn a_line_stands_for_each_project_whose_requests_the_overseer_has_not_answered() {
        let standing = [
            asked("alpha", 3, 2, (100, 200)),
            asked("beta", 5, 0, (0, 0)),
            asked("gamma", 7, 1, (50, 50)),
        ];
        let of = |work: u64| Of {
            work,
            item: work + 1,
            title: format!("root {work}"),
        };
        let Ok(things) = requests(&standing, |work| Ok((of(work), work == 7))) else {
            panic!("the lines are not made");
        };
        assert_eq!(
            things.len(),
            1,
            "a line for beta, with none unanswered, or for gamma, whose work ended"
        );
        let thing = &things[0];
        assert_eq!(
            thing.line,
            Line::Requests {
                of: of(3),
                since: 100,
                project: "alpha".to_string(),
                requests: 2,
            }
        );
        assert_eq!(
            (thing.rank, thing.came, thing.once, thing.work),
            (2, Time(200), false, 3)
        );
    }

    // What stands is given whole with no mark, the works that ended being taken as read; from that answer's mark, it is
    // given again only once the time set for it has passed, and not a millisecond before; what came to stand since the
    // mark is given at once, and what ended is given once. Fails where what stands is given again before its time, not
    // at it, or with what came; or where a work that ended is given twice. Milliseconds.
    #[test]
    fn what_stands_is_given_again_once_the_time_set_for_it_has_passed_and_not_before() {
        const FIRST: u64 = 1_000;
        let standing = vec![stands(2, 5, 100), stands(7, 3, 50), ended(9, 90)];
        let first = answer(standing.clone(), None, Time(FIRST), AGAIN);
        assert!(first.whole);
        assert_eq!(works(&first), [5, 3], "the more pressing first, and no work that ended");
        assert_eq!(first.mark.due, Time(FIRST + AGAIN));
        let early = answer(standing.clone(), Some(&first.mark), Time(FIRST + AGAIN - 3), AGAIN);
        assert!(!early.whole);
        assert_eq!(works(&early), Vec::<u64>::new(), "given again before its time");
        let mut came = standing.clone();
        came.push(stands(4, 6, FIRST + AGAIN - 2));
        came.push(ended(7, FIRST + AGAIN - 2));
        let new = answer(came.clone(), Some(&early.mark), Time(FIRST + AGAIN - 1), AGAIN);
        assert!(!new.whole);
        assert_eq!(works(&new), [6, 7], "what came, at once, and nothing that stood");
        let due = answer(came.clone(), Some(&new.mark), Time(FIRST + AGAIN), AGAIN);
        assert!(due.whole);
        assert_eq!(
            works(&due),
            [5, 6, 3],
            "what stands, whole, at its time; what ended, not again"
        );
        assert_eq!(due.mark.due, Time(FIRST + 2 * AGAIN));
        let after = answer(came, Some(&due.mark), Time(FIRST + AGAIN + 1), AGAIN);
        assert_eq!(works(&after), Vec::<u64>::new());
    }

    // An answer holds at most `LINES` lines: where what stands is more, the next answer, at once, gives the rest, and
    // then what stands comes due again only after the time set; where works that ended are more than the room left, the
    // next answer gives those left out, each once, though they ended at the same time. Fails where a line is given
    // twice or not at all across the answers. Milliseconds; `LINES` + 5 things are the least that cut both kinds.
    #[test]
    fn what_an_answer_cannot_hold_comes_in_the_next_each_once() {
        let mut things: Vec<Thing> = (1..=(LINES as u64 + 5)).map(|work| stands(5, work, 10)).collect();
        let first = answer(things.clone(), None, Time(1_000), AGAIN);
        assert_eq!(first.lines.len(), LINES);
        assert_eq!(first.left_out, 5);
        let rest = answer(things.clone(), Some(&first.mark), Time(1_001), AGAIN);
        assert!(rest.whole);
        assert_eq!(works(&rest), (LINES as u64 + 1..=LINES as u64 + 5).collect::<Vec<_>>());
        assert_eq!(rest.mark.due, Time(1_001 + AGAIN));
        assert_eq!(
            works(&answer(things.clone(), Some(&rest.mark), Time(1_002), AGAIN)),
            Vec::<u64>::new()
        );
        // Works that ended at one time, more than the room what stands leaves as it is given whole again.
        things.truncate(LINES - 2);
        let marked = answer(things.clone(), None, Time(2_000), AGAIN).mark;
        things.extend((100..105).map(|work| ended(work, 2_500)));
        let at = 2_000 + AGAIN;
        let cut = answer(things.clone(), Some(&marked), Time(at), AGAIN);
        assert!(cut.whole);
        assert_eq!(works(&cut)[LINES - 2..], [100, 101]);
        assert_eq!(cut.left_out, 3);
        let read = Mark::read(&cut.mark.to_string()).expect("the mark reads back");
        assert_eq!(read, cut.mark);
        let next = answer(things.clone(), Some(&read), Time(at + 1), AGAIN);
        assert_eq!(works(&next), [102, 103, 104]);
        assert_eq!(
            works(&answer(things, Some(&next.mark), Time(at + 2), AGAIN)),
            Vec::<u64>::new()
        );
    }

    // A mark is written as three or five numbers joined by dots, then keys after dashes, and read back as it was
    // written; any other text is no mark.
    #[test]
    fn a_mark_is_written_and_read_back_and_other_text_is_refused() {
        for text in [
            "1.2.0",
            "1800000000000.1800000300000.20.1799999000000.7",
            "1.2.0-0000002a-ffffffff",
        ] {
            assert_eq!(Mark::read(text).expect("it reads").to_string(), text);
        }
        for text in [
            "",
            "7",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1..2",
            "-1.2.0",
            "1.2.0.4.5.6",
            "1,2,0",
            "1.2.0-2a",
            "1.2.0-0000002g",
            "1.2.0-",
        ] {
            assert!(Mark::read(text).is_err(), "{text:?} was read as a mark");
        }
    }

    // What came to stand in the very millisecond of a read and was given then is not new to the next answer, and what
    // came in that millisecond after the read is: neither is given twice, and nothing is lost. Fails where a thing is
    // given again for having come at the time of the read, or one that came after it in the same millisecond is not.
    #[test]
    fn what_came_in_the_millisecond_of_a_read_is_given_once_and_nothing_after_it_is_lost() {
        let first = answer(vec![stands(5, 1, 1_000)], None, Time(1_000), AGAIN);
        assert_eq!(works(&first), [1]);
        assert_eq!(first.mark.seen, [first.lines[0].key()]);
        let later = vec![stands(5, 1, 1_000), stands(5, 2, 1_000), ended(3, 1_000)];
        let next = answer(later.clone(), Some(&first.mark), Time(1_001), AGAIN);
        assert_eq!(works(&next), [2, 3], "what came after the read in its millisecond");
        assert_eq!(
            works(&answer(later, Some(&next.mark), Time(1_002), AGAIN)),
            Vec::<u64>::new()
        );
    }

    // A red main is a line of its own kind, about no work, which names the tests and checks, the head and the works that wait, and
    // is read back as it was said. Milliseconds; the one test of this line's wire shape.
    #[test]
    fn a_red_main_is_a_line_of_its_own_kind_that_is_read_back_as_it_was_said() {
        let line = Line::MainRed {
            since: 1_700_000_000_000,
            project: "Firn-wf".to_string(),
            tests: vec![RedTest {
                unit: "carry".to_string(),
                name: "tools::tests::b".to_string(),
                head: "9f8e7d6c".to_string(),
            }],
            checks: vec![RedCheck {
                name: "lint".to_string(),
                head: "9f8e7d6c".to_string(),
            }],
            works: vec![Of {
                work: 184,
                item: 90,
                title: "Greet".to_string(),
            }],
            nightly: Vec::new(),
        };
        let said = serde_json::to_value(&line).expect("it is said");
        assert_eq!(
            said,
            serde_json::json!({
                "kind": "mainRed",
                "since": 1_700_000_000_000u64,
                "project": "Firn-wf",
                "tests": [{ "unit": "carry", "name": "tools::tests::b", "head": "9f8e7d6c" }],
                "checks": [{ "name": "lint", "head": "9f8e7d6c" }],
                "works": [{ "work": 184, "item": 90, "title": "Greet" }],
            })
        );
        assert_eq!(serde_json::from_value::<Line>(said).expect("it is read"), line);
    }

    // A nightly workflow that has not run or that GitHub refused is a line of its own kind, about no work, which names
    // the project and the workflow and is read back as it was said; two workflows of one project are two things, each with
    // a key of its own, and neither has the key of the project's red main. Milliseconds; the one test of this line's wire
    // shape.
    #[test]
    fn a_nightly_workflow_not_known_is_a_line_of_its_own_kind_with_a_key_of_its_own() {
        let line = |workflow: &str| Line::NightlyUnknown {
            since: 1_700_000_000_000,
            project: "Firn-wf".to_string(),
            workflow: workflow.to_string(),
            reason: NightlyReason::NotRun {
                why: "it has no run on main".to_string(),
                last: None,
            },
        };
        let said = serde_json::to_value(line("nightly.yml")).expect("it is said");
        assert_eq!(
            said,
            serde_json::json!({
                "kind": "nightlyUnknown",
                "since": 1_700_000_000_000u64,
                "project": "Firn-wf",
                "workflow": "nightly.yml",
                "reason": { "kind": "notRun", "why": "it has no run on main" },
            })
        );
        assert_eq!(
            serde_json::from_value::<Line>(said).expect("it is read"),
            line("nightly.yml")
        );
        assert_eq!(line("nightly.yml").since(), 1_700_000_000_000);
        let red = Line::MainRed {
            since: 1_700_000_000_000,
            project: "Firn-wf".to_string(),
            tests: Vec::new(),
            checks: Vec::new(),
            works: Vec::new(),
            nightly: Vec::new(),
        };
        let keys = [line("nightly.yml").key(), line("soak.yml").key(), red.key()];
        assert!(
            keys[0] != keys[1] && keys[0] != keys[2] && keys[1] != keys[2],
            "{keys:?}"
        );
    }

    // An observation the engine added is a line of its own kind, about the work it was added for, which names the
    // observation and its title and is read back as it was said; two observations of one work are two lines, told apart
    // by their numbers in the keys a mark names what it gave by. Milliseconds; the one test of this line's wire shape.
    #[test]
    fn an_observation_the_engine_added_is_a_line_of_its_own_kind_told_apart_by_its_number() {
        let of = Of {
            work: 184,
            item: 90,
            title: "Greet".to_string(),
        };
        let line = |observation, title: Option<&str>| Line::Observed {
            of: Some(of.clone()),
            since: 1_700_000_000_000,
            observation,
            title: title.map(str::to_string),
        };
        let said = serde_json::to_value(line(7, Some("A refusal for a work that had ended"))).expect("it is said");
        assert_eq!(
            said,
            serde_json::json!({
                "kind": "observed",
                "of": { "work": 184, "item": 90, "title": "Greet" },
                "since": 1_700_000_000_000u64,
                "observation": 7,
                "title": "A refusal for a work that had ended",
            })
        );
        assert_eq!(
            serde_json::from_value::<Line>(said).expect("it is read"),
            line(7, Some("A refusal for a work that had ended"))
        );
        // A title it has none of is not said.
        let bare = serde_json::to_value(line(7, None)).expect("it is said");
        assert!(bare.get("title").is_none(), "{bare}");
        assert_ne!(line(7, None).key(), line(8, None).key());
        assert_eq!(line(7, None).since(), 1_700_000_000_000);
    }

    /// An observation the engine added for this work, kept at this time, as a thing that stands.
    fn observed(observation: u64, work: u64, since: u64) -> Thing {
        Thing {
            line: Line::Observed {
                of: Some(Of {
                    work,
                    item: work,
                    title: format!("item {work}"),
                }),
                since,
                observation,
                title: None,
            },
            rank: 2,
            came: Time(since),
            once: false,
            work,
        }
    }

    /// The numbers of the observations the lines are of, in their order.
    fn observations(given: &Given) -> Vec<u64> {
        (given.lines.iter())
            .map(|line| match line {
                Line::Observed { observation, .. } => *observation,
                other => panic!("no such line was made: {other:?}"),
            })
            .collect()
    }

    // The observations the engine added stand as any thing does, until one handles them, and a mark gives what is new to
    // it: with none, all of them; with one read before they were kept, all; with one read after, none, until it is due;
    // and two kept for one work in the very millisecond of a read, one of which that answer gave, are told apart by
    // their numbers, so that the next answer gives the other. Fails where the key of the line names the work and not the
    // observation, so that one given hides the other. Milliseconds.
    #[test]
    fn observations_the_engine_added_are_given_by_a_mark_each_by_its_own_number() {
        const AT: u64 = 1_000;
        let both = || vec![observed(7, 3, AT), observed(8, 3, AT)];
        assert_eq!(observations(&answer(both(), None, Time(AT + 10), AGAIN)), [7, 8]);
        let early = answer(Vec::new(), None, Time(500), AGAIN).mark;
        assert_eq!(
            observations(&answer(both(), Some(&early), Time(AT + 10), AGAIN)),
            [7, 8]
        );
        let late = answer(Vec::new(), None, Time(2_000), AGAIN).mark;
        assert_eq!(
            observations(&answer(both(), Some(&late), Time(2_010), AGAIN)),
            Vec::<u64>::new()
        );
        // A read in the millisecond they were kept in, that gave the first of them alone, is followed by the second.
        let first = answer(vec![observed(7, 3, AT)], None, Time(AT), AGAIN);
        assert_eq!(observations(&first), [7]);
        let next = answer(both(), Some(&first.mark), Time(AT + 1), AGAIN);
        assert_eq!(observations(&next), [8]);
        // And none is given twice after it.
        assert_eq!(
            observations(&answer(both(), Some(&next.mark), Time(AT + 2), AGAIN)),
            Vec::<u64>::new()
        );
    }

    // More observations of the engine's than an answer holds are cut like any other thing that stands: the next answer,
    // at once, gives those left out, each once.
    #[test]
    fn observations_the_engine_added_that_an_answer_cannot_hold_come_in_the_next_each_once() {
        let things: Vec<Thing> = (1..=(LINES as u64 + 3)).map(|n| observed(n, 3, 10)).collect();
        let first = answer(things.clone(), None, Time(1_000), AGAIN);
        assert_eq!(observations(&first), (1..=LINES as u64).collect::<Vec<_>>());
        assert_eq!(first.left_out, 3);
        let rest = answer(things.clone(), Some(&first.mark), Time(1_001), AGAIN);
        assert_eq!(
            observations(&rest),
            (LINES as u64 + 1..=LINES as u64 + 3).collect::<Vec<_>>()
        );
        assert_eq!(
            observations(&answer(things, Some(&rest.mark), Time(1_002), AGAIN)),
            Vec::<u64>::new()
        );
    }

    // A held request is woken by a change that names a work or sets another flag, also where `going` is set with it,
    // and by none that says only what the rounds under way have come to, which comes at every call. Fails where such a
    // notice wakes the wait, which reads every work in the engine's loop for nothing. A paused clock, nothing run.
    #[tokio::test(start_paused = true)]
    async fn a_notice_of_only_what_the_rounds_under_way_have_come_to_wakes_no_held_request() {
        let wait = |seconds| Instant::now() + Duration::from_secs(seconds);

        let (send, mut changes) = broadcast::channel(16);
        for _ in 0..3 {
            send.send(said(true, Vec::new(), false)).unwrap();
        }
        assert_eq!(woken(&mut changes, wait(5)).await, Woken::TimedOut);

        // What comes after the notices of figures still wakes it, whatever it names.
        for (after, what) in [
            (said(false, vec![WorkNumber(1)], false), "a work"),
            (said(true, vec![WorkNumber(1)], false), "a work, with figures"),
            (said(false, Vec::new(), true), "an item"),
            (said(true, Vec::new(), true), "an item, with figures"),
        ] {
            send.send(said(true, Vec::new(), false)).unwrap();
            send.send(after).unwrap();
            assert_eq!(woken(&mut changes, wait(600)).await, Woken::Changed, "{what}");
        }

        drop(send);
        assert_eq!(woken(&mut changes, wait(600)).await, Woken::Gone);
    }

    // Since when an item has stood at a root is read from one entry of what the ends of the items depending on it leave
    // and one of what the driver keeps of the changes that stopped items depending on it, not from every item and
    // change: on projects where items depend on a root, end, and stop depending on it, of the item's own project and of
    // another, it is the time a pass over every item and change gives, and it reads as many entries with 2,000 items as
    // with 20. Fails where an end or a change of another project counts, or the reading passes over the items.
    #[test]
    fn since_when_an_item_has_stood_at_a_root_reads_one_entry_of_each_whatever_the_number_of_items() {
        // An item: its project, what it depends on, when its work ended, and its changes that stopped it depending on
        // an item, each with that item and its time.
        struct Other {
            project: &'static str,
            depends_on: Vec<u64>,
            ended: Option<Time>,
            released: Vec<(u64, Time)>,
        }
        let made = |count: u64| -> Vec<Other> {
            (3..count + 3)
                .map(|n| Other {
                    project: if n % 3 == 0 { "w" } else { "f" },
                    depends_on: vec![n % 2 + 1],
                    ended: (n % 4 == 0).then_some(Time(1_000 + n * 7 % 50)),
                    released: match n % 5 {
                        0 => vec![(1, Time(900 + n % 37)), (2, Time(1_100 + n % 41))],
                        _ => Vec::new(),
                    },
                })
                .collect()
        };
        // Today's pass over every item and change of the root's project.
        let every = |others: &[Other], root: u64, project: &str, added: Time| -> Time {
            let mut since = added;
            for other in others.iter().filter(|other| other.project == project) {
                if let (true, Some(at)) = (other.depends_on.contains(&root), other.ended) {
                    since = since.max(at);
                }
                for &(on, at) in &other.released {
                    if on == root {
                        since = since.max(at);
                    }
                }
            }
            since
        };
        let read = |count: u64| -> usize {
            let others = made(count);
            let ends = (others.iter()).filter_map(|o| Some((o.depends_on.as_slice(), Some(o.project), o.ended?)));
            let under = ended_under(ends);
            // What the driver keeps of the changes, by its rule: the latest of each item and project.
            let mut released: BTreeMap<(u64, &str), Time> = BTreeMap::new();
            for other in &others {
                for &(on, at) in &other.released {
                    let latest = released.entry((on, other.project)).or_insert(at);
                    *latest = (*latest).max(at);
                }
            }
            let before = ROOT_READ.with(std::cell::Cell::get);
            for (root, project) in [(1, "f"), (2, "f"), (1, "w"), (2, "w")] {
                let added = Time(950);
                let kept = released.get(&(root, project)).copied();
                let since = root_since((root, Some(project), added), &under, kept);
                assert_eq!(
                    since,
                    every(&others, root, project, added),
                    "{root} of {project} with {count} items"
                );
            }
            ROOT_READ.with(std::cell::Cell::get) - before
        };
        assert_eq!(read(20), read(2_000));
        assert_eq!(read(20), 4, "one reading for each root");
    }

    /// An item that stands at a root since this time, its work having ended or not.
    fn rooted(item: u64, over: bool, since: u64) -> Rooted {
        Rooted {
            of: Of {
                work: item,
                item,
                title: format!("item {item}"),
            },
            ended: over,
            since,
        }
    }

    /// What the line of the items at a root holds: when it is as new as, the numbers of the items it holds whole, how
    /// many more there are, and the numbers it names of those.
    fn roots_given(roots: Vec<Rooted>) -> (Time, Vec<u64>, u64, Vec<u64>) {
        match roots_line(roots) {
            Some((
                time,
                Line::Roots {
                    since,
                    items,
                    more,
                    others,
                },
            )) => {
                assert_eq!(time, Time(since), "the line is as new as it says");
                (time, items.iter().map(|root| root.of.item).collect(), more, others)
            }
            other => panic!("no line of the items at a root was made: {other:?}"),
        }
    }

    // Past the items the line holds whole it names at most `ROOT_NUMBERS` more by number, in the order of the items, and
    // says how many it leaves out, all of them; the items come in the opposite order of their numbers, which they
    // stand in together. Fails where the line names more than it may, says too few are left out, or skips one.
    #[test]
    fn the_line_of_the_items_at_a_root_names_at_most_the_numbers_it_may_and_counts_all_that_it_leaves_out() {
        let items = ROOTS + ROOT_NUMBERS + 5;
        let roots = (1..=items as u64).rev().map(|n| rooted(n, false, 7)).collect();
        let (since, whole, more, others) = roots_given(roots);
        assert_eq!(since, Time(7));
        assert_eq!(whole, (1..=ROOTS as u64).collect::<Vec<_>>());
        assert_eq!(more, (ROOT_NUMBERS + 5) as u64);
        let first_left_out = ROOTS as u64 + 1;
        assert_eq!(
            others,
            (first_left_out..first_left_out + ROOT_NUMBERS as u64).collect::<Vec<_>>()
        );
    }

    // The line holds whole those that have not ended before those that have, and of each the newest to stand at the
    // root first, so that those it leaves out are those that ended, and names them by number; it is as new as the
    // newest of all of them, those it leaves out too. Fails where an item that ended is held whole before one that has
    // not, or an older one before a newer one, or where the line is not as new as those it leaves out.
    #[test]
    fn the_line_of_the_items_at_a_root_holds_those_that_have_not_ended_first_and_the_newest_first() {
        let mut roots: Vec<Rooted> = (4..=ROOTS as u64 + 3).map(|n| rooted(n, false, n)).collect();
        roots.extend([rooted(1, true, 100), rooted(2, true, 100), rooted(3, true, 90)]);
        let (since, whole, more, others) = roots_given(roots);
        assert_eq!(since, Time(100), "as new as the newest, which the line leaves out");
        assert_eq!(whole, (4..=ROOTS as u64 + 3).rev().collect::<Vec<_>>());
        assert_eq!((more, others), (3, vec![1, 2, 3]));
    }
}
