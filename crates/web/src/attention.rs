//! `GET /api/v1/attention`: what needs whoever plans the work, for the command `wf-agents wait`, as one answer to one
//! request.
//!
//! What it gives is everything the owner's page shows as needing someone, read from the same items the page counts from
//! ([`ItemsCache`]), so that the two never disagree: each thing a work waits on the owner for, as the page counts them
//! in red, and each question of a work that has not ended the owner may answer ahead, as the page counts them in
//! orange; a work at fault, stalled, or whose state cannot be worked out, which the page marks stuck; and, from the
//! records of every work ([`driver::attention`]), the wait every work shares, a project's red main (its tests, or a
//! nightly workflow that failed), and a nightly workflow that has not run on main as it usually does. Beside them, what
//! holds work back without anyone being asked: a project's turn to check and merge, held by a work whose round or call
//! has been under way longer than [`Times::turn`] while other works wait for it; a round or call that has waited for a
//! runner, or whose run no machine takes, longer than [`Times::queued`]; a measurement that has waited for its turn on its machine longer than
//! [`Times::machine`], read from the same summary the page draws the wait from, so that it is never one the page counts
//! as waiting on the owner; the items that stand at a root, with no parent of their own project and on no flow whose
//! items stand at one ([`driver::parentless`]), those that ended among them, in one line that holds at most [`ROOTS`]
//! of them and says how many more there are; and what the owner waits on the architect for: from the talks between the
//! two ([`Talks`]), an item whose owner's words the architect has not answered, and, of a work that has not ended, the
//! questions the owner may answer whose latest version has no remark of the architect's. Neither is the owner's to end,
//! and the page counts neither. Two things are said once, as they come, and never again: a work that ended, and a work
//! that came to wait for items none of which is going on.
//! Beside them, what a project's architect asked the overseer and the overseer has not answered, from the overseer's
//! messages ([`OverseerMessages`]): a line for each such project, which stands until the overseer answers or the
//! architect's work ends.
//!
//! Beside them, the copies kept off the machine where they go on failing, two hourly steps or more in a row, read from
//! the records of the copies ([`store::Backups::unmended`]): a line for the overseer, which stands until a step fails in
//! nothing, and is given again only where the other part, the database's copies or the works' branches, comes to have
//! failed twice too.
//!
//! Everything else stands until it is handled. A thing is given when the mark does not hold its fingerprint: a hash of
//! what the architect acts on in it ([`Line::fingerprint`]), so that a thing is given once as it comes, again where
//! what it says changed, and again where it went away, an answer was made without it, and it came back; and never again
//! for the passing of time or for the engine's own progress in it, a round of its work or a start of the engine among
//! that. A question put to the owner is the same thing while it asks the same in the same words and with the same
//! options, asked again in a new version or a new message of the talk or not, and says since it was first asked so. The
//! mark holds the fingerprint of each thing that stood at the read it was given at. With no mark, everything that
//! stands is given, most pressing first. Each line says since when it has stood: a thing that stands once some time has
//! passed, as a turn held too long, came to stand when that time had passed, and says since when what it is about
//! began.
//!
//! `since` is the mark the last answer gave; with none, what stands is given, the works that ended being taken as
//! read. `wait` is how many seconds at most the request is held open while there is nothing: it is answered as soon as
//! there is something, or, with no line and the mark to give next time, once that time has passed; with none, it is
//! answered at once. While it is held, what the engine holds is read again each time something happens, and at each
//! time something comes to stand by time alone.
//!
//! A question the architect left to the owner has a line of its own, one for each question, whether or not it holds the
//! work, and is not in the line of those the owner may answer ahead: it is given as it is left, and again only where it
//! is asked in a new version and left again.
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
use service::{Changed, Handle, Swap};
use store::WorkNumber;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;
use work::Time;

use crate::ended::{Shown, reservations};
use crate::interface::{fail, refused};
use crate::items_cache::ItemsCache;
use crate::overseer_messages::OverseerMessages;
use crate::system::{NightlyReason, NightlyRed, RedCheck, RedTest, RedWorkflow};
use crate::talks::Talks;
use crate::works::{Broken, Ends, Failure, Halt, HeldTurn, Item, Now, Outage, Outages, QuestionPage, Wait, Waited};

/// The most lines an answer holds; how many more there are is said, and they come at the next request.
pub const LINES: usize = 20;

/// The most items the line of those that stand at a root holds whole.
pub const ROOTS: usize = 20;

/// The most items the line of those that stand at a root names by their numbers alone, after the [`ROOTS`] it holds
/// whole.
pub const ROOT_NUMBERS: usize = 100;

pub use service::Times;

/// What needs the planner: what the mark has not seen, or, with no mark, what stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attention {
    /// Whether the request had no mark, so that the answer gives everything that stands.
    pub whole: bool,
    /// At most [`LINES`] of them: what stands, most pressing first, then the works that ended and those that came to
    /// wait for items none of which is going on, oldest first.
    pub lines: Vec<Line>,
    /// How many more there are, which come at the next request with `mark`.
    pub left_out: usize,
    /// The mark to give next time.
    pub mark: String,
}

/// Something for the planner, and since when it stands, in milliseconds since the start of 1970.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Line {
    /// A work came to lead the merge queue of its project at this time, in the words of its flow. Told once, as it
    /// comes.
    Leads { of: Of, since: u64, words: String },
    /// Keeping the copies has failed in two or more steps in a row, since the first of them: each part of the latest
    /// step that failed, and which parts have failed twice or more. It is about no work.
    Backup {
        since: u64,
        failures: Vec<backup::Cause>,
        copies: bool,
        works: bool,
    },
    /// Work is waiting because this account reached an owner's usage ceiling.
    UsageCeiling {
        account: String,
        since: u64,
        until: u64,
        ceiling: store::CeilingReason,
    },
    /// Work is waiting for this account's usage limit, which its provider reported or a round of the account's own
    /// wait met: the windows the service refuses calls in, where the engine has read them, and the items whose works
    /// wait for it, which are no part of what the line is as it stands.
    ProviderLimit {
        account: String,
        since: u64,
        until: Option<u64>,
        #[serde(default)]
        windows: Vec<String>,
        #[serde(default)]
        items: Vec<u64>,
    },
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
        /// The full workflows the check found failing on its head as well.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        workflows: Vec<RedWorkflow>,
        works: Vec<Of>,
        /// The nightly workflows of the project that failed on main, which no work waits for; what a job's failed step
        /// printed is left out, which only the System view carries.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        nightly: Vec<NightlyRed>,
        /// The runs of CI that found what fails so, by address where the host has one, else by number.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        runs: Vec<String>,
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
    /// The engine moved the agents from one account to another, at this time, because the usage limit of the account it
    /// left was reached, which resets at `left_resets` where that was said. Told once, as it comes, and never again.
    /// It is about no work.
    Moved {
        since: u64,
        /// The account it left; none where none was in use.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
        to: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        left_resets: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        left_ceiling: Option<store::CeilingReason>,
    },
    /// A fault stopped the work.
    Fault { of: Of, since: u64, now: Now },
    /// The engine cannot work out what the work does now ([`Now::Broken`]), since the last thing that happened to it.
    Broken { of: Of, since: u64, now: Now },
    /// The work is stalled: no cell will write what it waits for, and nothing pauses it.
    Stalled { of: Of, since: u64, now: Now },
    /// The work waits for the overseer, a session outside the engine, to write these blocks, whatever else it waits
    /// for: the step it stands for is the overseer's to do. `behind` are the items it depends on that have not ended,
    /// each with how its work stands, none once the step is the overseer's alone.
    ForTheOverseer {
        of: Of,
        since: u64,
        blocks: Vec<String>,
        behind: Vec<Behind>,
    },
    /// The work waits on the owner, for each of these, as the page counts them, since the earliest of them began
    /// (`began`).
    ForAPerson {
        of: Of,
        since: u64,
        now: Now,
        waits: Vec<Wait>,
        /// When each of the waits began, by its key: a question, of a cell or in the item's talk, when it was first
        /// asked as it is asked now ([`work::Work::asked_alike_since`], [`work::talk::asked_alike_since`]); any other
        /// since the work came to wait on the owner as its records read it, else since the wait every work shares
        /// began where it waits in that, else since the last thing that happened to it. It tells the waits apart in
        /// the line's fingerprint, and is not sent: the line says since the earliest.
        #[serde(skip)]
        began: Vec<Began>,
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
    /// the engine started; or, with no runner named, no machine has taken its run at any try since then.
    Queued {
        of: Of,
        since: u64,
        runner: Option<String>,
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
        /// That measurement, where the turns know it.
        turn: Option<HeldTurn>,
        now: Now,
    },
    /// The owner may answer these questions of the work ahead, as the page counts them, since the oldest was first
    /// asked as it is asked now.
    Ahead { of: Of, since: u64, questions: Vec<Asked> },
    /// The architect left this question of the work, in this version, to the owner, who has not answered it; since it
    /// was first asked as it is asked now. Whether the work waits for the answer: `holds`, none where the work's state
    /// cannot be worked out and nothing says it does.
    Left {
        of: Of,
        since: u64,
        question: String,
        version: u64,
        holds: Option<bool>,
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
    /// The work ended: merged, completed without changes or cancelled.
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

/// An item a work waits for, with how its work stands as the page says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Behind {
    pub of: Of,
    pub now: Now,
}

/// An item that stands at a root: whether its work has ended, and since when it has stood there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rooted {
    pub of: Of,
    pub ended: bool,
    pub since: u64,
}

/// A question the owner may answer ahead: its name, and when it was first asked as it is asked now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    pub name: String,
    pub since: u64,
}

/// When a wait on the owner began, by its key among the work's waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Began {
    pub key: String,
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
    /// The engine paused its work, as after a round that failed, and a person lets it on.
    Paused,
    /// It is on hold, by its own hold or by the holds of every item of its project that depends on it.
    OnHold,
    /// Its work waits on the owner.
    ForAPerson,
    /// Its work is stalled.
    Stalled,
    /// Its work waits in turn for items none of which is going on.
    ItemsNotGoingOn,
    /// It is outside the running scope, which the item that waits for it is in.
    OutOfScope,
    /// A fault stopped its work.
    Fault,
}

impl Stuck {
    fn of(why: of::Stuck) -> Stuck {
        match why {
            of::Stuck::Paused => Stuck::Paused,
            of::Stuck::OnHold => Stuck::OnHold,
            of::Stuck::ForAPerson => Stuck::ForAPerson,
            of::Stuck::Stalled => Stuck::Stalled,
            of::Stuck::ItemsNotGoingOn => Stuck::ItemsNotGoingOn,
            of::Stuck::OutOfScope => Stuck::OutOfScope,
            of::Stuck::Fault => Stuck::Fault,
        }
    }
}

/// A place in what was given: the time of the read an answer was made from, what came to be told once after which is
/// new to the next answer; where an answer was cut before a work that ended or came to wait for items none of which is
/// going on, that one, by when it did and its number, else none, the next giving those after the read; and the
/// fingerprints ([`Line::fingerprint`]) of what stood at the read and was given then or before, which the next answer
/// does not give again, and of the works that ended given in the very millisecond of the read, which are not new to the
/// next answer though what comes in that millisecond after the read is.
/// Written as the letter m and the time of the read, the two numbers of the work only where there is one, joined by
/// dots, then each fingerprint as eight hex digits after a dash: `m1800000000000`,
/// `m1800000000000.1799999000000.7-0f3a29c1-7c01b2e4`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    read: Time,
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
                "{text:?} is not a mark: a mark is the letter m, then one number or three numbers joined by dots, then \
                 any keys of eight hex digits each after a dash, such as m1800000000000-0f3a29c1"
            ))
        };
        let mut pieces = text.trim().split('-');
        // default: `Mark::read` takes the first piece of a split, which always exists, and an empty or odd piece is
        // refused as `Unreadable` (the `_` arm refuses too).
        let numbers = pieces.next().unwrap_or_default();
        let numbers = numbers.strip_prefix('m').ok_or_else(unreadable)?;
        let mut seen = pieces
            .map(
                |key| match key.len() == 8 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
                    true => u32::from_str_radix(key, 16).map_err(|_| unreadable()),
                    false => Err(unreadable()),
                },
            )
            .collect::<Result<Vec<u32>, Unreadable>>()?;
        seen.sort_unstable();
        seen.dedup();
        let parts = (numbers.split('.'))
            .map(|part| {
                if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(unreadable());
                }
                part.parse::<u64>().map_err(|_| unreadable())
            })
            .collect::<Result<Vec<u64>, Unreadable>>()?;
        match parts[..] {
            [read] => Ok(Mark {
                read: Time(read),
                told: None,
                seen,
            }),
            [read, at, work] => Ok(Mark {
                read: Time(read),
                told: Some((Time(at), work)),
                seen,
            }),
            _ => Err(unreadable()),
        }
    }

    /// The time from which what is told once is new to this mark: what was made before it is never given to it, so it
    /// is not read. The same bound as [`Mark::gives_told`] holds: the cut's cursor where there is one, else the read.
    fn moved_from(&self) -> Time {
        match self.told {
            Some((at, _)) => at,
            None => self.read,
        }
    }

    /// Whether the mark holds the fingerprint of a thing that stands.
    fn has(&self, print: u32) -> bool {
        self.seen.binary_search(&print).is_ok()
    }

    /// Whether the work that ended or came to wait for items none of which is going on is new to the answer to this
    /// mark: from where an answer was cut before such works, where one was, else as it came to be told after the read;
    /// in the millisecond of the read, or of the cut, only where the mark does not hold that it was given then.
    fn gives_told(&self, thing: &Told) -> bool {
        match self.told {
            Some(from) => {
                (thing.came, thing.work) >= from && !(thing.came == from.0 && self.has(thing.line.fingerprint()))
            }
            None => thing.came > self.read || (thing.came == self.read && !self.has(thing.line.fingerprint())),
        }
    }
}

impl std::fmt::Display for Mark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "m{}", self.read.0)?;
        if let Some((at, work)) = self.told {
            write!(f, ".{}.{work}", at.0)?;
        }
        for key in &self.seen {
            write!(f, "-{key:08x}")?;
        }
        Ok(())
    }
}

/// One thing that stands for the planner, as an answer chooses among them: its line; how pressing it is, the least the
/// most; and the work it is of, which orders things alike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Thing {
    pub(crate) line: Line,
    pub(crate) rank: u8,
    pub(crate) work: u64,
}

/// One thing told once, as it comes: its line, when it came to be told, and the work it is of. It is given with
/// nothing else of the same kind, and never again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Told {
    pub(crate) line: Line,
    pub(crate) came: Time,
    pub(crate) work: u64,
}

/// The FNV-1a hash of what is written to it, as 32 bits: of a line's identity ([`Line::key`]) and of what the architect
/// acts on in it ([`Line::fingerprint`]).
struct Hash(u64);

impl Hash {
    fn new() -> Hash {
        Hash(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, bytes: impl IntoIterator<Item = u8>) -> &mut Hash {
        self.0 = bytes.into_iter().fold(self.0, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        self
    }

    fn num(&mut self, number: u64) -> &mut Hash {
        self.bytes(number.to_le_bytes())
    }

    /// A text, by its length and its bytes, so that two texts written one after the other are not one text.
    fn text(&mut self, text: &str) -> &mut Hash {
        self.num(text.len() as u64).bytes(text.bytes())
    }

    /// A text, or the lack of it.
    fn option(&mut self, text: Option<&str>) -> &mut Hash {
        match text {
            Some(text) => self.num(1).text(text),
            None => self.num(0),
        }
    }

    /// A number, or the lack of it.
    fn option_num(&mut self, number: Option<u64>) -> &mut Hash {
        match number {
            Some(number) => self.num(1).num(number),
            None => self.num(0),
        }
    }

    /// A value of a type that says what it is in its `Debug` text: a few words that name a kind and what tells it from
    /// the others of its kind, as the type's definition holds them.
    fn kind(&mut self, value: &impl std::fmt::Debug) -> &mut Hash {
        self.text(&format!("{value:?}"))
    }

    fn finish(&self) -> u32 {
        (self.0 ^ (self.0 >> 32)) as u32
    }
}

impl Line {
    /// What tells this thing from every other that stands at once: its kind, its work, and the project or runner where
    /// it names one, as 32 bits of their FNV-1a hash.
    pub fn key(&self) -> u32 {
        let joined: String;
        let (kind, work, name): (u8, u64, &str) = match self {
            Line::UsageCeiling { account, .. } | Line::ProviderLimit { account, .. } => (24, 0, account.as_str()),
            Line::Agents { outage, .. } => (1, outage.work, ""),
            Line::Backup { .. } => (26, 0, ""),
            Line::MainRed { project, .. } => (2, 0, project.as_str()),
            Line::NightlyUnknown { project, workflow, .. } => {
                joined = format!("{project}\n{workflow}");
                (20, 0, joined.as_str())
            }
            Line::Fault { of, .. } => (3, of.work, ""),
            Line::Broken { of, .. } => (4, of.work, ""),
            Line::Stalled { of, .. } => (5, of.work, ""),
            Line::ForAPerson { of, .. } => (6, of.work, ""),
            Line::ForTheOverseer { of, .. } => (23, of.work, ""),
            // default: `Line::Turn` has an optional project, and a turn with none hashes with an empty name.
            Line::Turn { holder, project, .. } => (7, holder.work, project.as_deref().unwrap_or_default()),
            // default: a wait for any machine names none, which no runner's name is.
            Line::Queued { of, runner, .. } => (8, of.work, runner.as_deref().unwrap_or_default()),
            Line::Ahead { of, .. } => (9, of.work, ""),
            Line::Roots { .. } => (13, 0, ""),
            Line::ItemsNotGoingOn { of, .. } => (14, of.work, ""),
            Line::Ended { of, .. } => (15, of.work, ""),
            Line::Machine { of, machine, .. } => (16, of.work, machine.as_str()),
            Line::Talk { of, .. } => (17, of.work, ""),
            Line::Unremarked { of, .. } => (18, of.work, ""),
            // An observation is told from the work's others by its number, which the hash takes as the work's.
            Line::Observed { observation, .. } => (19, *observation, ""),
            Line::Moved { from, to, .. } => {
                // No account in use before the move leaves the first name empty, which no account's name is.
                joined = match from {
                    Some(from) => format!("{from}\n{to}"),
                    None => format!("\n{to}"),
                };
                (21, 0, joined.as_str())
            }
            Line::Requests { of, project, .. } => (22, of.work, project.as_str()),
            Line::Leads { of, .. } => (25, of.work, ""),
            Line::Left { of, question, .. } => (27, of.work, question.as_str()),
        };
        Hash::new().bytes([kind]).num(work).bytes(name.bytes()).finish()
    }

    /// What tells this thing as it stands now from what it was: its identity ([`Line::key`]), since when it stands, and
    /// what the architect acts on in it. What the engine's own progress changes while the thing stays what it is is
    /// left out: how many checks of an outage were taken, when the next one is due and why a round failed, a work's
    /// state and its words, a title, an address, the works that wait for a thing that stands, which come and go
    /// while it stands as it was, and the version or message a question stands in, which an asking again in the same
    /// words moves. A new kind of line must say here what it takes.
    pub fn fingerprint(&self) -> u32 {
        let since = match self {
            // A work whose state cannot be worked out says since the last thing that happened to it, which every step
            // of the engine moves, a start of the engine among them: what is to be done about it is the work alone.
            Line::Broken { .. } => 0,
            // A question left to the owner is the same thing while it stands in the same version, since whenever it
            // was first asked so: a new version is judged anew.
            Line::Left { .. } => 0,
            _ => self.since(),
        };
        let mut hash = Hash::new();
        let hash = hash.num(u64::from(self.key())).num(since);
        match self {
            // Another part failing too is another thing to mend; why it fails, and at which step, move as it stands.
            Line::Backup { copies, works, .. } => {
                hash.num(u64::from(*copies)).num(u64::from(*works));
            }
            Line::Agents { outage, .. } => {
                hash.kind(&outage.service).kind(&outage.failure).num(outage.work);
            }
            Line::MainRed {
                project,
                tests,
                checks,
                nightly,
                ..
            } => {
                hash.text(project).num(tests.len() as u64);
                for test in tests {
                    hash.text(&test.unit).text(&test.name);
                }
                hash.num(checks.len() as u64);
                for check in checks {
                    hash.text(&check.name);
                }
                hash.num(nightly.len() as u64);
                for red in nightly {
                    hash.text(&red.workflow).text(&red.commit);
                }
            }
            Line::NightlyUnknown {
                project,
                workflow,
                reason,
                ..
            } => {
                hash.text(project).text(workflow);
                match reason {
                    NightlyReason::NotRun { .. } => hash.num(0),
                    NightlyReason::CadenceUnknown => hash.num(1),
                    NightlyReason::Unreadable { held, .. } => hash.num(2).num(u64::from(*held)),
                };
            }
            Line::Observed { observation, .. } => {
                hash.num(*observation);
            }
            Line::UsageCeiling { ceiling, until, .. } => {
                hash.text(&ceiling.window).text(&ceiling.percent).num(*until);
            }
            Line::ProviderLimit { until, windows, .. } => {
                hash.option_num(*until);
                for window in windows {
                    hash.text(window);
                }
            }
            // A move is told from another between the same accounts by the time it was made, which `since` holds.
            Line::Moved {
                from,
                to,
                left_resets,
                left_ceiling,
                ..
            } => {
                hash.option(from.as_deref()).text(to).option_num(*left_resets);
                if let Some(ceiling) = left_ceiling {
                    hash.text(&ceiling.window).text(&ceiling.percent);
                }
            }
            Line::Fault { .. } | Line::Broken { .. } | Line::Stalled { .. } | Line::Ended { .. } => {}
            // Whether the step is the overseer's alone is what the overseer acts on: how the items it waits for stand, and
            // which of them have merged short of the last, is the engine's own progress.
            Line::ForTheOverseer { blocks, behind, .. } => {
                hash.num(blocks.len() as u64);
                for block in blocks {
                    hash.text(block);
                }
                hash.num(u64::from(behind.is_empty()));
            }
            // Each wait by what the owner is to do and since it began: a question by what it asks, since it was first
            // asked so, and not by its version or the message it stands in; any other by its key and what ends it.
            // Waits alike, as a question asked again in the same words while the first stands, are one.
            Line::ForAPerson { waits, began, .. } => {
                let mut each: Vec<u32> = (waits.iter())
                    .map(|wait| {
                        let since = began
                            .iter()
                            .find(|began| began.key == wait.key)
                            .map(|began| began.since);
                        let mut one = Hash::new();
                        match &wait.ends {
                            Ends::Answer { question, .. } => one.num(0).text(question).text(&wait.why),
                            Ends::ItemAnswer { .. } => one.num(1).text(&wait.why),
                            ends => one.num(2).text(&wait.key).kind(ends),
                        };
                        one.option_num(since).option(wait.architect.as_deref()).finish()
                    })
                    .collect();
                each.sort_unstable();
                each.dedup();
                hash.num(each.len() as u64);
                for one in each {
                    hash.num(u64::from(one));
                }
            }
            Line::Turn { project, holder, .. } => {
                hash.option(project.as_deref()).num(holder.work);
            }
            Line::Queued { runner, .. } => {
                hash.option(runner.as_deref());
            }
            Line::Machine { machine, behind, .. } => {
                hash.text(machine);
                match behind {
                    Some(of) => hash.num(1).num(of.work),
                    None => hash.num(0),
                };
            }
            Line::Ahead { questions, .. } => {
                hash.num(questions.len() as u64);
                for asked in questions {
                    hash.text(&asked.name).num(asked.since);
                }
            }
            Line::Roots {
                items, more, others, ..
            } => {
                hash.num(items.len() as u64);
                for root in items {
                    hash.num(root.of.item).num(u64::from(root.ended)).num(root.since);
                }
                hash.num(*more).num(others.len() as u64);
                for item in others {
                    hash.num(*item);
                }
            }
            Line::ItemsNotGoingOn { items, .. } => {
                hash.num(items.len() as u64);
                for waited in items {
                    hash.num(waited.item).kind(&waited.why);
                }
            }
            // One is told from another by the time it was written.
            Line::Leads { words, .. } => {
                hash.text(words);
            }
            // A request made or answered changes how many stand, which is what the overseer acts on.
            Line::Requests { project, requests, .. } => {
                hash.text(project).num(*requests);
            }
            Line::Talk { messages, .. } => {
                hash.num(*messages);
            }
            // Whether it holds the work is said beside it and no more: the wait on the owner is what says it anew.
            Line::Left { version, .. } => {
                hash.num(*version);
            }
            Line::Unremarked { questions, .. } => {
                hash.num(questions.len() as u64);
                for asked in questions {
                    hash.text(&asked.name).num(asked.version).num(asked.since);
                }
            }
        }
        hash.finish()
    }

    /// Since when it stands.
    pub fn since(&self) -> u64 {
        match self {
            Line::UsageCeiling { since, .. }
            | Line::ProviderLimit { since, .. }
            | Line::Agents { since, .. }
            | Line::Backup { since, .. }
            | Line::MainRed { since, .. }
            | Line::NightlyUnknown { since, .. }
            | Line::Observed { since, .. }
            | Line::Moved { since, .. }
            | Line::Leads { since, .. }
            | Line::Fault { since, .. }
            | Line::Broken { since, .. }
            | Line::Stalled { since, .. }
            | Line::ForAPerson { since, .. }
            | Line::ForTheOverseer { since, .. }
            | Line::Turn { since, .. }
            | Line::Queued { since, .. }
            | Line::Machine { since, .. }
            | Line::Ahead { since, .. }
            | Line::Roots { since, .. }
            | Line::ItemsNotGoingOn { since, .. }
            | Line::Talk { since, .. }
            | Line::Requests { since, .. }
            | Line::Unremarked { since, .. }
            | Line::Left { since, .. }
            | Line::Ended { since, .. } => *since,
        }
    }
}

/// What an answer gives, and the mark to give next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Given {
    pub(crate) lines: Vec<Line>,
    pub(crate) left_out: usize,
    pub(crate) mark: Mark,
}

/// What of these things the answer to the mark gives at this time. With no mark, what stands, whole, and nothing that
/// is told once: the works that ended are taken as read. With one, what stands and the mark does not hold the
/// fingerprint of, and what is told once and came after it. The mark of the answer holds the fingerprint of each thing
/// that stands, but those left out of a cut answer, which the next answer gives, and of each work told once that was
/// given in the millisecond it came, while the cursor of a cut stands at that millisecond.
pub(crate) fn answer(mut things: Vec<Thing>, mut all_told: Vec<Told>, mark: Option<&Mark>, now: Time) -> Given {
    things.sort_by_key(|thing| (thing.rank, thing.line.since(), thing.work));
    all_told.sort_by_key(|thing| (thing.came, thing.work));
    let prints: Vec<u32> = things.iter().map(|thing| thing.line.fingerprint()).collect();
    let seen = |print: u32| mark.is_some_and(|mark| mark.has(print));
    let due: Vec<usize> = (0..things.len()).filter(|at| !seen(prints[*at])).collect();
    let told: Vec<&Told> = match mark {
        None => Vec::new(),
        Some(mark) => all_told.iter().filter(|thing| mark.gives_told(thing)).collect(),
    };
    let given = due.len().min(LINES);
    let room = LINES - given;
    let told_given = told.len().min(room);
    let (left, told_left) = (due.len() - given, told.len() - told_given);
    let told_next = (told_left > 0).then(|| match told_given {
        // default: no mark means "from the start", and a mark with no `told` pair is the pre-`told` mark format, so the
        // defaults are the mark's meaning.
        0 => mark.map_or((now, 0), |mark| mark.told.unwrap_or((mark.read, 0))),
        n => (told[n - 1].came, told[n - 1].work + 1),
    });
    let mut keep: Vec<u32> = (0..things.len())
        .filter(|at| seen(prints[*at]) || due[..given].contains(at))
        .map(|at| prints[at])
        .collect();
    keep.extend(
        (told.iter().take(told_given))
            .filter(|thing| thing.came == now)
            .map(|thing| thing.line.fingerprint()),
    );
    // The cursor of a cut stands where it was or after the works given; a work given in the millisecond of the cursor,
    // which the cursor does not order before it, is held by the mark so that no later answer gives it again.
    if let (Some((at, _)), Some(mark)) = (told_next, mark) {
        keep.extend(
            (all_told.iter())
                .filter(|thing| thing.came == at && mark.has(thing.line.fingerprint()))
                .map(|thing| thing.line.fingerprint()),
        );
    }
    keep.sort_unstable();
    keep.dedup();
    let lines = (due.iter().take(given).map(|at| things[*at].line.clone()))
        .chain(told.iter().take(told_given).map(|thing| thing.line.clone()))
        .collect();
    Given {
        lines,
        left_out: left + told_left,
        mark: Mark {
            read: now,
            told: told_next,
            seen: keep,
        },
    }
}

/// Every thing for the planner, as the items the page counts from and the driver's records say them at this time, and
/// the first time after it at which one comes to stand by time alone, where one will.
#[derive(Clone)]
pub(crate) struct Gathered {
    pub(crate) things: Vec<Thing>,
    pub(crate) told: Vec<Told>,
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

/// What works wait for of an account's usage limit: the items of those works and, where a round of the account's own wait
/// met the limit, since when that wait stands and until when it says.
#[derive(Default)]
struct HeldAccount {
    items: Vec<u64>,
    own: Option<(u64, Option<u64>)>,
}

/// The accounts whose usage limit or ceiling works wait for, each with the items of those works and, where a round of
/// the account's own wait met the limit, since when and until when that wait says. Of each work: its item and what it
/// does now.
fn held_accounts<'a>(works: impl Iterator<Item = (u64, &'a Now)>) -> BTreeMap<&'a str, HeldAccount> {
    let mut held_accounts: BTreeMap<&str, HeldAccount> = BTreeMap::new();
    for (item, now) in works {
        let Now::Waits { on, .. } = now else {
            continue;
        };
        for waited in on {
            let (account, own) = match waited {
                Waited::UsageCeiling { account, .. } | Waited::ProviderLimit { account, .. } => {
                    (account.as_str(), None)
                }
                Waited::Agents { outage } => match outage.down_account() {
                    Some(account) if outage.own && outage.down().0 == Failure::UsageLimit => {
                        (account, Some((outage.since, outage.resets)))
                    }
                    _ => continue,
                },
                _ => continue,
            };
            let held = held_accounts.entry(account).or_default();
            held.own = held.own.or(own);
            held.items.push(item);
        }
    }
    for held in held_accounts.values_mut() {
        held.items.sort_unstable();
        held.items.dedup();
    }
    held_accounts
}

/// The line of what works wait for of an account's usage limit, where one stands: as its provider reported it (since
/// when and until when), else as a round of the account's own wait met it. None where neither stands, which leaves
/// the account's ceiling, if it holds one, to be said.
fn limit_line(
    account: &str,
    held: HeldAccount,
    reported: Option<(u64, Option<u64>)>,
    windows: Vec<String>,
) -> Option<Line> {
    let (since, until) = reported.or(held.own)?;
    Some(Line::ProviderLimit {
        account: account.to_string(),
        since,
        until,
        windows,
        items: held.items,
    })
}

/// What the things for every planner were made from: what the driver had taken and the pages had been given when they
/// were gathered, how far the observations had come, and how the talks and the overseer's messages stood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stamp {
    taken: u64,
    rev: u64,
    observations: (u64, u64),
    talks: Vec<store::TalkStanding>,
    overseer: Vec<store::OverseerStanding>,
}

/// Gathers every thing for the planner, checking the items as the page reads them against the driver first: what stands
/// for every planner is gathered once for each change and kept, and what a mark alone is told, the moves of the agents
/// to another account and the settled works that ended, is read from where the mark has told up to
/// ([`Mark::moved_from`]), and none of it where there is no mark.
pub(crate) fn gather(
    cache: &Arc<ItemsCache>,
    driver: &Driver,
    now: Time,
    mark: Option<&Mark>,
    times: &Times,
    (talks, overseer): (&[store::TalkStanding], &[store::OverseerStanding]),
) -> Result<Gathered, Failed> {
    if let Some(fault) = driver.fault() {
        return Err(Failed::Stopped(fault.clone()));
    }
    cache.check(driver, now, None).map_err(Failed::Broken)?;
    let stamp = Stamp {
        taken: driver.taken(),
        rev: cache.revision_of_items(),
        observations: driver.observations_place().map_err(Failed::Stopped)?,
        talks: talks.to_vec(),
        overseer: overseer.to_vec(),
    };
    let mut gathered = cache.gathered(stamp, now, || every(cache, driver, now, times, (talks, overseer)))?;
    let Some(from) = mark.map(Mark::moved_from) else {
        return Ok(gathered);
    };
    // The engine's moves alone are told: an account the owner took is the owner's own act, and no news to the owner.
    let moves = driver.moves_since(from);
    for moved in moves
        .into_iter()
        .filter(|moved| moved.by == store::AccountTaker::Engine)
    {
        gathered.told.push(Told {
            line: Line::Moved {
                since: moved.at.0,
                from: moved.from,
                to: moved.to,
                left_resets: moved.left_resets.map(|at| at.0),
                left_ceiling: moved.left_ceiling,
            },
            came: moved.at,
            work: 0,
        });
    }
    for said in driver.merge_first_said_since(from) {
        let item = item_of_work(cache, driver, said.work.0)?;
        gathered.told.push(Told {
            line: Line::Leads {
                of: of_item(&item),
                since: said.at.0,
                words: said.words,
            },
            came: said.at,
            work: said.work.0,
        });
    }
    for (work, since) in driver.settled_ended_since(from) {
        let item = item_of_work(cache, driver, work.0)?;
        let line = Line::Ended {
            of: of_item(&item),
            since: since.0,
            now: item.work.now.clone(),
        };
        gathered.told.push(Told {
            line,
            came: since,
            work: work.0,
        });
    }
    Ok(gathered)
}

/// The item of the work of this number, as the pages are given it.
pub(crate) fn item_of_work(cache: &ItemsCache, driver: &Driver, work: u64) -> Result<Arc<Item>, Failed> {
    (driver.work_listed(WorkNumber(work)))
        .and_then(|listed| cache.item(listed.item.number.0))
        .ok_or_else(|| {
            let work = WorkNumber(work);
            Failed::Broken(Broken(format!("there is no item of work {work}")))
        })
}

/// Every thing for any planner, from the items as the page reads them, the driver's own lines and records, and how the
/// items' talks and the overseer's messages stand, at this time, going by these times.
fn every(
    cache: &Arc<ItemsCache>,
    driver: &Driver,
    now: Time,
    times: &Times,
    (talks, overseer): (&[store::TalkStanding], &[store::OverseerStanding]),
) -> Result<Gathered, Failed> {
    let heeds = driver.attention_since(None).map_err(Failed::Stopped)?;
    // Only the works not settled are read, and the settled ones that stand otherwise than ended: what ended and is
    // settled says nothing to an answer but its own line, which is told by the mark, and is read by its number where
    // another names it.
    let item_of_work = |work: u64| item_of_work(cache, driver, work);
    let mut items: Vec<std::sync::Arc<Item>> = (driver.listening_works().into_iter())
        .map(|work| item_of_work(work.0))
        .collect::<Result<_, _>>()?;
    items.sort_by_key(|item| item.number);
    let at_once = driver.at_once();
    let outages = Outages::of(&at_once);
    let mut things = Vec::new();
    let mut told = Vec::new();
    // Since when each work has waited on the owner, and when each work that ended did, as the records read them.
    let mut owner_since: BTreeMap<u64, Time> = BTreeMap::new();
    let mut ended: BTreeMap<u64, Time> = BTreeMap::new();
    let thing = |line: Line, rank: u8, work: u64| Thing { line, rank, work };
    let held_accounts = held_accounts(items.iter().map(|item| (item.number, &item.work.now)));
    for (account, held) in held_accounts {
        // default: an account the engine has read no refused window of has none to say, which the line leaves out.
        let windows = at_once.refused.get(account).cloned().unwrap_or_default();
        let reported = at_once
            .reported_limits
            .get(account)
            .map(|(since, limit)| (since.0, limit.resets.map(|at| at.0)));
        if let Some(line) = limit_line(account, held, reported, windows) {
            things.push(thing(line, 0, 0));
        } else if let Some(hold) = at_once.ceilings.get(account) {
            things.push(thing(
                Line::UsageCeiling {
                    account: account.to_string(),
                    since: hold.since.0,
                    until: hold.until.0,
                    ceiling: hold.reason.clone(),
                },
                0,
                0,
            ));
        }
    }
    for heeded in heeds {
        let since = heeded.since;
        match heeded.heed {
            Heed::Agents { outage } => {
                let mend = (outage.down().0 == decide::run::Failure::CannotRun)
                    .then(|| driver.work_listed(outage.work))
                    .flatten()
                    .map(|kept| kept.flow.waits.owner.mend.clone());
                things.push(thing(
                    Line::Agents {
                        since: since.0,
                        outage: Outage::of(&outage, at_once.gate().holds_agents()).with_windows(&at_once.refused),
                        mend,
                    },
                    0,
                    outage.work.0,
                ));
            }
            Heed::MainRed {
                project,
                tests,
                checks,
                workflows,
                works,
                nightly,
                runs,
            } => {
                let works = (works.iter())
                    .map(|work| item_of_work(work.0).map(|item| of_item(&item)))
                    .collect::<Result<_, _>>()?;
                things.push(thing(
                    Line::MainRed {
                        since: since.0,
                        project,
                        tests: tests.iter().map(RedTest::of).collect(),
                        checks: checks.iter().map(RedCheck::of).collect(),
                        workflows: workflows.iter().map(RedWorkflow::of).collect(),
                        works,
                        nightly: (nightly.iter())
                            .map(|failure| NightlyRed::of(failure).without_tails())
                            .collect(),
                        runs,
                    },
                    0,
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
                    0,
                ));
            }
            Heed::Observed {
                observation,
                title,
                work,
            } => {
                let of = match work {
                    Some(work) => Some(of_item(&*item_of_work(work.0)?)),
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
                things.push(thing(line, 2, work.map_or(0, |work| work.0)));
            }
            Heed::Fault { work } => {
                let item = item_of_work(work.0)?;
                let line = Line::Fault {
                    of: of_item(&item),
                    since: since.0,
                    now: item.work.now.clone(),
                };
                things.push(thing(line, 1, work.0));
            }
            Heed::Stalled { work } => {
                let item = item_of_work(work.0)?;
                let line = Line::Stalled {
                    of: of_item(&item),
                    since: since.0,
                    now: item.work.now.clone(),
                };
                things.push(thing(line, 1, work.0));
            }
            Heed::ForAPerson { work } => {
                owner_since.insert(work.0, since);
            }
            Heed::ForTheOverseer { work, blocks, items } => {
                let item = item_of_work(work.0)?;
                let behind = (items.iter())
                    .map(|on| {
                        let waited = cache.item(on.0).ok_or_else(|| {
                            Failed::Broken(Broken(format!(
                                "there is no item {on}, which item {waiting} waits for",
                                waiting = store::ItemNumber(item.number)
                            )))
                        })?;
                        Ok(Behind {
                            of: of_item(&waited),
                            now: waited.work.now.clone(),
                        })
                    })
                    .collect::<Result<_, Failed>>()?;
                let line = Line::ForTheOverseer {
                    of: of_item(&item),
                    since: since.0,
                    blocks,
                    behind,
                };
                things.push(thing(line, 2, work.0));
            }
            Heed::ItemsNotGoingOn { work, items } => {
                let item = item_of_work(work.0)?;
                let line = Line::ItemsNotGoingOn {
                    of: of_item(&item),
                    since: since.0,
                    now: item.work.now.clone(),
                    items: (items.iter())
                        .map(|on| NotGoingOn {
                            item: on.item.0,
                            why: Stuck::of(on.why),
                        })
                        .collect(),
                };
                told.push(Told {
                    line,
                    came: since,
                    work: work.0,
                });
            }
            Heed::Ended { work, .. } => {
                ended.insert(work.0, since);
                let item = item_of_work(work.0)?;
                let line = Line::Ended {
                    of: of_item(&item),
                    since: since.0,
                    now: item.work.now.clone(),
                };
                told.push(Told {
                    line,
                    came: since,
                    work: work.0,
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
        let going = !matches!(
            s.now,
            Now::Merged { .. } | Now::Cancelled { .. } | Now::Completed { .. }
        );
        // default: a work with no activity yet was last active when it was added.
        let last = Time(s.last.unwrap_or(s.added));
        if !s.waits.is_empty() {
            let waited = (owner_since.get(&work).copied())
                .or_else(|| shared_since.filter(|_| s.waits.iter().any(|wait| wait.key == driver::owner::AGENTS)))
                // default: a work waiting for nothing in particular has waited since its last activity.
                .unwrap_or(last);
            // A question, of a cell or in the item's talk, began as it was first asked as it is asked now, which no
            // round of the work moves; any other wait as the work came to wait on the owner.
            let first: Vec<Result<Option<u64>, Broken>> = match Shown::number(driver, WorkNumber(work)) {
                Some(Shown::Whole(kept)) => s.waits.iter().map(|wait| first_asked(&kept, wait)).collect(),
                Some(Shown::Ended(_, ended)) => ended.first_asked.clone(),
                None => return Err(no_work(WorkNumber(work))),
            };
            let began = (s.waits.iter().zip(first))
                .map(|(wait, first)| {
                    Ok(Began {
                        key: wait.key.clone(),
                        // default: a wait that is no question began as the work came to wait on the owner.
                        since: first.map_err(Failed::Broken)?.unwrap_or(waited.0),
                    })
                })
                .collect::<Result<Vec<Began>, Failed>>()?;
            let line = Line::ForAPerson {
                of: of_item(item),
                // default: a work with waits has a time each began at; the least of none is when it came to wait.
                since: began.iter().map(|began| began.since).min().unwrap_or(waited.0),
                now: s.now.clone(),
                waits: s.waits.clone(),
                began,
            };
            things.push(thing(line, 2, work));
        }
        if matches!(s.now, Now::Broken { .. }) {
            let line = Line::Broken {
                of: of_item(item),
                since: last.0,
                now: s.now.clone(),
            };
            things.push(thing(line, 1, work));
        }
        if !going {
            continue;
        }
        // A question the architect left to the owner has a line of its own, so that it is given as it is left, whether
        // or not it holds the work; a work at fault and one whose state cannot be worked out keep it, so that it is not
        // lost, nor given again once the work is mended.
        let left = left(driver, item)?;
        for question in &left {
            let line = Line::Left {
                of: of_item(item),
                since: question.since,
                question: question.name.clone(),
                version: question.version,
                holds: question.holds,
            };
            things.push(thing(line, 2, work));
        }
        if s.ahead > 0 {
            let mut questions = ahead(driver, item)?;
            questions.retain(|asked| !left.iter().any(|left| left.name == asked.name));
            if let Some(oldest) = questions.iter().map(|q| q.since).min() {
                let line = Line::Ahead {
                    of: of_item(item),
                    since: oldest,
                    questions,
                };
                things.push(thing(line, 4, work));
            }
        }
        // A work at fault takes no remark and no answer, and one whose state cannot be worked out has questions that
        // cannot be read: each has its own line.
        if !matches!(s.now, Now::Fault { .. } | Now::Broken { .. }) {
            let questions = unremarked(driver, item)?;
            if let Some(oldest) = questions.iter().map(|q| q.since).min() {
                let line = Line::Unremarked {
                    of: of_item(item),
                    since: oldest,
                    questions,
                };
                things.push(thing(line, 2, work));
            }
        }
        if let Now::Waits { on, .. } = &s.now {
            for waited in on {
                if let Waited::Turn { holder, since, .. } = waited {
                    turns.entry(*holder).or_default().push((of_item(item), Time(*since)));
                }
            }
        }
        let queued = driver.queued_of(WorkNumber(work)).into_iter();
        let queued = queued.map(|(_, runner, since)| (Some(runner.to_string()), since));
        let untaken = driver
            .work(WorkNumber(work))
            .and_then(|kept| driver::time::no_machine_since(kept.work));
        for (runner, since) in queued.chain(untaken.map(|since| (None, since))) {
            let came = Time(since.0.saturating_add(times.queued));
            if came > now {
                wake(came);
                continue;
            }
            let line = Line::Queued {
                of: of_item(item),
                since: since.0,
                runner,
                now: s.now.clone(),
            };
            things.push(thing(line, 3, work));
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
                Some(holder) => Some(of_item(&*item_of_work(holder)?)),
                None => None,
            };
            let line = Line::Machine {
                of: of_item(item),
                since: wait.since,
                machine: wait.machine.clone(),
                behind,
                turn: wait.turn.clone(),
                now: s.now.clone(),
            };
            things.push(thing(line, 3, work));
        }
    }
    // The items that stand at a root with no parent of their own project, in one line: an item on a flow whose items
    // stand at a root, as a project's root is, stands there rightly and is none of them.
    let parentless = driver.parentless_items();
    let dependents: Vec<(std::sync::Arc<Item>, Time)> = (parentless.iter())
        .flat_map(|(_, dependents)| dependents)
        .filter_map(|work| {
            let at = (ended.get(&work.0).copied()).or_else(|| driver.settled_ended_at(*work))?;
            Some(item_of_work(work.0).map(|item| (item, at)))
        })
        .collect::<Result<_, _>>()?;
    let ends = (dependents.iter()).map(|(other, at)| (other.depends_on.as_slice(), other.project.as_deref(), *at));
    // Since when each item has stood at a root, read of one entry of the ends of the items that depend on it and one of
    // what the driver keeps of the changes that stopped items depending on it.
    let under = ended_under(ends);
    let alone: Vec<std::sync::Arc<Item>> = (parentless.iter())
        .map(|(item, _)| {
            cache
                .item(item.0)
                .ok_or_else(|| Failed::Broken(Broken(format!("there is no item {item}, which stands at a root"))))
        })
        .collect::<Result<_, _>>()?;
    let roots: Vec<Rooted> = (alone.iter())
        .map(|item| {
            let project = item.project.as_deref();
            let released = driver.released_since(store::ItemNumber(item.number), project);
            Rooted {
                of: of_item(item),
                ended: matches!(
                    item.work.now,
                    Now::Merged { .. } | Now::Cancelled { .. } | Now::Completed { .. }
                ),
                since: root_since((item.number, project, Time(item.added)), &under, released).0,
            }
        })
        .collect();
    if let Some(line) = roots_line(roots) {
        things.push(thing(line, 7, 0));
    }
    // What the owner said in an item's talk that the architect has not answered: a message said while others stand
    // unanswered changes the count, so that the line is new to a mark that has seen them.
    for talk in talks {
        let Some(owner) = talk.owner else {
            continue;
        };
        let item = cache.item(talk.item.0).ok_or_else(|| {
            Failed::Broken(Broken(format!(
                "item {number} has a talk and the engine has no such item",
                number = talk.item
            )))
        })?;
        let line = Line::Talk {
            of: of_item(&item),
            since: owner.first.0,
            messages: owner.count,
        };
        things.push(thing(line, 2, item.work.number));
    }
    things.extend(requests(overseer, |work| {
        let item = item_of_work(work)?;
        let ended = matches!(
            item.work.now,
            Now::Merged { .. } | Now::Cancelled { .. } | Now::Completed { .. }
        );
        Ok((of_item(&item), ended))
    })?);
    for (holder, waiting) in turns {
        let held = item_of_work(holder)?;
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
            holder: of_item(&held),
            now: held.work.now.clone(),
            waiting: waiting.into_iter().map(|(of, _)| of).collect(),
        };
        things.push(thing(line, 3, holder));
    }
    Ok(Gathered { things, told, next })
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
    (driver.work(work)).ok_or_else(|| no_work(work))
}

fn no_work(work: WorkNumber) -> Failed {
    Failed::Broken(Broken(format!("there is no work {work}")))
}

/// The questions of the item's work the owner may answer ahead, as the page counts them ([`QuestionPage::ahead`]),
/// each with when it was first asked as it is asked now ([`work::Work::asked_alike_since`]), else when its latest
/// version was.
fn ahead(driver: &Driver, item: &Item) -> Result<Vec<Asked>, Failed> {
    let kept = kept_of(driver, item)?;
    let first = |name: &str| {
        let version = kept.work.asked_alike_since(name)?;
        kept.work.time_of(version.at).map(|at| at.0)
    };
    Ok((questions(driver, item)?.into_iter())
        .filter(|(q, _)| q.is_ahead(&item.work.waits))
        .map(|(q, latest)| Asked {
            // default: a question whose versions the records do not place in time is said since its latest version.
            since: first(&q.name).unwrap_or(latest),
            name: q.name,
        })
        .collect())
}

/// A question of a work the architect left to the owner, which the owner has not answered.
pub(crate) struct LeftQuestion {
    pub(crate) name: String,
    pub(crate) version: u64,
    /// When it was first asked as it is asked now.
    pub(crate) since: u64,
    /// Whether the work waits for its answer; none where it cannot be told.
    pub(crate) holds: Option<bool>,
    /// What the architect said in leaving it to the owner.
    pub(crate) said: String,
}

/// The questions of the item's work that the architect left to the owner, as [`reservations`] reads them.
pub(crate) fn left(driver: &Driver, item: &Item) -> Result<Vec<LeftQuestion>, Failed> {
    let kept = kept_of(driver, item)?;
    let reserved = reservations(&kept);
    if reserved.is_empty() {
        return Ok(Vec::new());
    }
    let standing = decide::questions::questions(&kept.work.records);
    (reserved.into_iter())
        .map(|reservation| {
            let name = reservation.question;
            let first = kept.work.asked_alike_since(&name).map(|version| version.at);
            let latest = || standing.get(name.as_str()).map(|standing| standing.latest.at);
            let since = first
                .or_else(latest)
                .and_then(|at| kept.work.time_of(at))
                .ok_or_else(|| {
                    let work = kept.head.number;
                    Failed::Broken(Broken(format!("{work} has no time its question {name} was asked at")))
                })?;
            let key = format!("answer-{name}");
            let waited = item.work.waits.iter().any(|wait| wait.key == key);
            // Of a work whose state cannot be worked out, the waits may be short of some: only one that is there tells.
            let unread = matches!(item.work.now, Now::Broken { .. });
            Ok(LeftQuestion {
                version: reservation.version,
                since: since.0,
                holds: (waited || !unread).then_some(waited),
                said: reservation.said,
                name,
            })
        })
        .collect()
}

/// When the question a wait on the owner waits for an answer to was first asked as it is asked now: of a cell's
/// question, at the version from which it has asked so ([`work::Work::asked_alike_since`]); of one in the item's talk,
/// at the message ([`work::talk::asked_alike_since`]). None of a wait that is no question; a question the records do
/// not place in time cannot be shown.
pub(crate) fn first_asked(kept: &driver::Kept<'_>, wait: &Wait) -> Result<Option<u64>, Broken> {
    let number = kept.head.number;
    let at = match &wait.ends {
        Ends::Answer { question, .. } => kept.work.asked_alike_since(question).map(|version| version.at),
        Ends::ItemAnswer { message, .. } => work::talk::asked_alike_since(kept.work, *message).map(|talked| talked.at),
        Ends::GoOn { .. }
        | Ends::LetGo { .. }
        | Ends::ReleaseExchange { .. }
        | Ends::Write { .. }
        | Ends::Resume { .. }
        | Ends::Outside { .. } => return Ok(None),
    };
    match at.and_then(|at| kept.work.time_of(at)) {
        Some(at) => Ok(Some(at.0)),
        None => Err(Broken(match &wait.ends {
            Ends::ItemAnswer { message, .. } => {
                format!("{number} has no time its question {message} in the talk was asked at")
            }
            _ => format!("{number} has no time its question {} was asked at", wait.key),
        })),
    }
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

/// The line of the items that stand at a root, as new as the newest of them, or none where no item stands at one: the
/// first [`ROOTS`] of them whole, those that have not ended first and then the newest to stand there (the lowest number
/// first among those that came together), how many more there are, and the numbers of the first [`ROOT_NUMBERS`] of
/// these, in that order.
fn roots_line(mut roots: Vec<Rooted>) -> Option<Line> {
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
    Some(Line::Roots {
        since,
        items: roots,
        more,
        others,
    })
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

/// What the request asks.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wanted {
    pub since: Option<String>,
    /// How many seconds at most the request is held open while there is nothing.
    pub wait: Option<u64>,
}

/// The thing to be handled of the copies kept at this store, where they go on failing; read off the loop's thread. Why
/// not, in words, where their records cannot be read.
async fn failing_copies(copies: Option<&Arc<Swap<crate::Copies>>>) -> Result<Option<Thing>, String> {
    let Some(copies) = copies.map(|copies| copies.get()) else {
        return Ok(None);
    };
    let read = tokio::task::spawn_blocking(move || {
        store::Backups::open(&copies.store)
            .and_then(|backups| backups.unmended())
            .map_err(|fault| service::store_fault_words(&fault))
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok((read.as_ref().and_then(backup::failing)).map(|failing| Thing {
        line: Line::Backup {
            since: failing.since.0,
            failures: failing.latest,
            copies: failing.copies,
            works: failing.works,
        },
        rank: 1,
        work: 0,
    }))
}

/// What needs the planner since the mark, held open as the request asks while there is nothing.
pub(crate) async fn attention(
    State(handle): State<Handle>,
    cache: Arc<ItemsCache>,
    times: Times,
    (talks, overseer): (Talks, OverseerMessages),
    copies: Option<Arc<Swap<crate::Copies>>>,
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
    // Whether it asks with no mark, so that what it is answered with, however long it is held, is all that stands.
    let whole = mark.is_none();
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
        let backup = match failing_copies(copies.as_ref()).await {
            Ok(backup) => backup,
            Err(words) => {
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("The records of the copies cannot be read: {words}."),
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
            let mut gathered = gather(&cache, driver, now, since.as_ref(), &times, (&standing, &messages))?;
            gathered.things.extend(backup);
            Ok((
                answer(gathered.things, gathered.told, since.as_ref(), now),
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
            whole,
            lines: given.lines,
            left_out: given.left_out,
            mark: given.mark.to_string(),
        };
        let Some(until) = until.filter(|_| attention.lines.is_empty()) else {
            return Json(attention).into_response();
        };
        // Nothing yet: read again from this answer's mark as something happens, or as something comes to stand by time
        // alone, until the time asked for.
        let after = |at: Time| Instant::now() + Duration::from_millis(at.0.saturating_sub(now.0));
        let wake = next.into_iter().map(after).fold(until, Instant::min);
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
    use crate::works::{Checked, Failure, Found, Service, Until};

    #[test]
    fn the_start_of_a_standing_pause_reads_only_the_indexed_boundary() {
        let mut records = decide::Records::default();
        for at in 1..=67 {
            records.push_pauses(decide::Pause {
                paused: at > 64 || at % 2 != 0,
                at: decide::Seq(at),
                by: decide::Pauser::Engine,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            });
        }
        let check = |records: &decide::Records| {
            assert_eq!(records.resumed_at(), Some(decide::Seq(64)));
            let read = decide::entries_read();
            assert_eq!(records.paused_since(), Some(decide::Seq(65)));
            assert!(
                decide::entries_read() - read <= 8,
                "the standing pause is found by halving"
            );
        };
        check(&records);
        records.change_in_place(|lists| lists.pauses.reverse());
        check(&records);
    }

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

    /// A thing that stands, of this rank, of this work and since this time: a line of its work's own, one the owner may
    /// answer questions of ahead, so that each work's line has a key of its own.
    fn stands(rank: u8, work: u64, since: u64) -> Thing {
        Thing {
            line: ahead(work, since, &[]),
            rank,
            work,
        }
    }

    /// The line of the questions of this work the owner may answer ahead, by name, each asked at this time.
    fn ahead(work: u64, since: u64, names: &[&str]) -> Line {
        Line::Ahead {
            of: Of {
                work,
                item: work,
                title: format!("item {work}"),
            },
            since,
            questions: (names.iter())
                .map(|name| Asked {
                    name: name.to_string(),
                    since,
                })
                .collect(),
        }
    }

    #[test]
    fn a_left_question_is_the_same_thing_while_its_version_is_whether_or_not_it_holds_its_work() {
        let left = |version: u64, holds: bool, since: u64| {
            let Line::Ahead { of, .. } = ahead(1, since, &[]) else {
                unreachable!("made as such a line");
            };
            let question = "scope".to_string();
            Line::Left {
                of,
                since,
                question,
                version,
                holds: Some(holds),
            }
            .fingerprint()
        };
        assert_eq!(left(1, true, 5), left(1, false, 7));
        assert_ne!(left(1, false, 5), left(2, false, 5));
    }

    /// A work that ended at this time.
    fn ended(work: u64, since: u64) -> Told {
        Told {
            line: Line::Ended {
                of: Of {
                    work,
                    item: work,
                    title: format!("item {work}"),
                },
                since,
                now: Now::Merged { time: Some(9) },
            },
            came: Time(since),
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
    // work that asked, in the rank of the owner's words in a talk, since the oldest request, and given again as a
    // request is made or answered. A project with none unanswered has none, and so has one whose asking work has
    // ended. Fails where a project with requests has no line, one with none or with its work ended has one, a line says
    // the wrong work, count, project or time, or one more request leaves its fingerprint as it was.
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
        assert_eq!((thing.rank, thing.work), (2, 3));
        let Ok(more) = requests(&[asked("alpha", 3, 3, (100, 300))], |work| Ok((of(work), false))) else {
            panic!("the lines are not made");
        };
        assert_ne!(
            more[0].line.fingerprint(),
            thing.line.fingerprint(),
            "a request made while the others stand is new to a mark that has seen them"
        );
    }

    // What stands is given with no mark, the works that ended being taken as read; from that answer's mark, nothing that
    // stood is given again, however long after, and what came to stand since the mark is given at once, and what ended
    // once. Fails where what stood is given again for the time that has passed, or where a work that ended is given
    // twice. Milliseconds.
    #[test]
    fn what_stands_is_given_once_and_not_again_for_the_passing_of_time() {
        const FIRST: u64 = 1_000;
        let standing = vec![stands(2, 5, 100), stands(7, 3, 50)];
        let first = answer(standing.clone(), vec![ended(9, 90)], None, Time(FIRST));
        assert_eq!(works(&first), [5, 3], "the more pressing first, and no work that ended");
        let later = Time(FIRST + 7 * 24 * 3_600_000);
        let none = answer(standing.clone(), vec![ended(9, 90)], Some(&first.mark), later);
        assert_eq!(
            works(&none),
            Vec::<u64>::new(),
            "what stood is given again, or a work that ended"
        );
        let mut came = standing.clone();
        came.push(stands(4, 6, later.0 + 2));
        let told = vec![ended(9, 90), ended(7, later.0 + 2)];
        let new = answer(came.clone(), told.clone(), Some(&none.mark), Time(later.0 + 3));
        assert_eq!(works(&new), [6, 7], "what came, at once, and nothing that stood");
        let after = answer(came, told, Some(&new.mark), Time(later.0 + 4));
        assert_eq!(works(&after), Vec::<u64>::new());
    }

    /// The engine moved the agents from the first account to the second at this time.
    fn moved(from: &str, to: &str, since: u64) -> Told {
        Told {
            line: Line::Moved {
                since,
                from: Some(from.to_string()),
                to: to.to_string(),
                left_resets: Some(since + 3_600_000),
                left_ceiling: None,
            },
            came: Time(since),
            work: 0,
        }
    }

    // A move of the agents from one account to another is told once, as it comes, to a mark that has not seen it: not
    // to a call with no mark, which gives what stands, not again to the mark of the answer that told it, and, a second
    // move between the same two accounts being another event, again when it comes. Fails where a move stands until
    // someone takes an account, is told again for the time that passes, or is lost to a mark taken before it.
    // Milliseconds.
    #[test]
    fn a_move_of_the_agents_to_another_account_is_told_once_as_it_comes() {
        let first = answer(Vec::new(), vec![moved("a", "b", 500)], None, Time(1_000));
        assert!(
            first.lines.is_empty(),
            "a call with no mark is given what stands, and no move"
        );
        let told = vec![moved("a", "b", 1_500)];
        let new = answer(Vec::new(), told.clone(), Some(&first.mark), Time(2_000));
        assert_eq!(new.lines, [told[0].line.clone()]);
        let week = 7 * 24 * 3_600_000;
        let again = answer(Vec::new(), told.clone(), Some(&new.mark), Time(2_000 + week));
        assert!(again.lines.is_empty(), "told, and never again");
        let back = vec![
            moved("a", "b", 1_500),
            moved("b", "a", 3_000 + week),
            moved("a", "b", 4_000 + week),
        ];
        let more = answer(Vec::new(), back.clone(), Some(&again.mark), Time(5_000 + week));
        assert_eq!(
            more.lines,
            [back[1].line.clone(), back[2].line.clone()],
            "a second move between the same two accounts is another"
        );
        let none = answer(Vec::new(), back, Some(&more.mark), Time(6_000 + week));
        assert!(none.lines.is_empty());
    }

    // What a mark is given of what is told once is nothing made before the time the engine reads the moves from: the
    // cut's cursor where the mark has one, else its read. Fails where a move made before that time is given to a mark,
    // which reading the moves from that time on would then leave out.
    #[test]
    fn no_move_made_before_the_time_a_mark_reads_the_moves_from_is_given_to_it() {
        let plain = Mark::read("m1000").expect("a mark");
        let cut = Mark::read("m1000.400.7").expect("a mark of a cut");
        assert_eq!((plain.moved_from(), cut.moved_from()), (Time(1_000), Time(400)));
        for mark in [&plain, &cut] {
            for at in [0, 399, 400, 999, 1_000, 1_001, 2_000] {
                let given = mark.gives_told(&moved("a", "b", at));
                assert!(
                    Time(at) >= mark.moved_from() || !given,
                    "a move at {at} is given to the mark {mark} that reads from {:?}",
                    mark.moved_from()
                );
            }
        }
        assert!(
            plain.gives_told(&moved("a", "b", 1_000)),
            "one made at the read is new to it"
        );
        assert!(
            cut.gives_told(&moved("a", "b", 401)),
            "one after the cut's cursor is new to it"
        );
    }

    // A thing that changed in what the architect acts on is given again, though it has stood since the same time, and
    // one that went away, with an answer made while it was gone, and came back is given again; one that went away and
    // came back with no answer between is not, since the mark never saw it gone. Fails where only the time a thing came
    // to stand makes it new. Milliseconds.
    #[test]
    fn a_thing_that_changed_or_went_away_and_came_back_is_given_again() {
        let line = |things: Vec<Thing>, mark: Option<&Mark>, at: u64| answer(things, Vec::new(), mark, Time(at));
        let one = |names: &[&str]| Thing {
            line: ahead(5, 100, names),
            rank: 4,
            work: 5,
        };
        let first = line(vec![one(&["a"])], None, 1_000);
        assert_eq!(first.lines.len(), 1);
        let same = line(vec![one(&["a"])], Some(&first.mark), 2_000);
        assert!(same.lines.is_empty());
        let changed = line(vec![one(&["a", "b"])], Some(&same.mark), 3_000);
        assert_eq!(works(&changed), [5], "a question came to stand beside the one given");
        let gone = line(Vec::new(), Some(&changed.mark), 4_000);
        assert!(gone.lines.is_empty());
        let back = line(vec![one(&["a", "b"])], Some(&gone.mark), 5_000);
        assert_eq!(
            works(&back),
            [5],
            "it went away, an answer was made without it, and it came back"
        );
        let unseen = line(vec![one(&["a", "b"])], Some(&changed.mark), 6_000);
        assert!(unseen.lines.is_empty(), "no answer was made without it");
    }

    // An answer holds at most `LINES` lines: where what stands is more, the next answer, at once, gives the rest and no
    // more; where works that ended are more than the room left, the next answer gives those left out, each once, though
    // they ended at the same time. Fails where a line is given twice or not at all across the answers. Milliseconds;
    // `LINES` + 5 things are the least that cut both kinds.
    #[test]
    fn what_an_answer_cannot_hold_comes_in_the_next_each_once() {
        let mut things: Vec<Thing> = (1..=(LINES as u64 + 5)).map(|work| stands(5, work, 10)).collect();
        let first = answer(things.clone(), Vec::new(), None, Time(1_000));
        assert_eq!(first.lines.len(), LINES);
        assert_eq!(first.left_out, 5);
        let rest = answer(things.clone(), Vec::new(), Some(&first.mark), Time(1_001));
        assert_eq!(works(&rest), (LINES as u64 + 1..=LINES as u64 + 5).collect::<Vec<_>>());
        assert_eq!(rest.left_out, 0);
        assert_eq!(
            works(&answer(things.clone(), Vec::new(), Some(&rest.mark), Time(1_002))),
            Vec::<u64>::new()
        );
        // Works that ended at one time, more than the room what stands leaves.
        things.truncate(LINES - 2);
        let marked = answer(Vec::new(), Vec::new(), None, Time(2_000)).mark;
        let told: Vec<Told> = (100..105).map(|work| ended(work, 2_500)).collect();
        let cut = answer(things.clone(), told.clone(), Some(&marked), Time(3_000));
        assert_eq!(works(&cut)[LINES - 2..], [100, 101]);
        assert_eq!(cut.left_out, 3);
        let read = Mark::read(&cut.mark.to_string()).expect("the mark reads back");
        assert_eq!(read, cut.mark);
        let next = answer(things.clone(), told.clone(), Some(&read), Time(3_001));
        assert_eq!(works(&next), [102, 103, 104]);
        assert_eq!(
            works(&answer(things, told, Some(&next.mark), Time(3_002))),
            Vec::<u64>::new()
        );
    }

    // A mark is written as the letter m and the time of the read, or that and the two numbers of a cut, then keys after
    // dashes, and read back as it was written; a mark of the form before the letter, and any other text, is no mark.
    #[test]
    fn a_mark_is_written_and_read_back_and_other_text_is_refused() {
        for text in [
            "m1",
            "m1800000000000",
            "m1800000000000.1799999000000.7",
            "m1-0000002a-ffffffff",
            "m1.2.3-0000002a",
        ] {
            assert_eq!(Mark::read(text).expect("it reads").to_string(), text);
        }
        for text in [
            "",
            "m",
            "7",
            "1.2.0",
            "1800000000000.1800000300000.20.1799999000000.7",
            "1.2.0-0000002a-ffffffff",
            "m1.2",
            "m1.2.3.4",
            "m1.2.x",
            "m1..2",
            "m-0000002a",
            "m1.2.3.4.5",
            "m1,2,3",
            "m1-2a",
            "m1-0000002g",
            "m1-",
        ] {
            assert!(Mark::read(text).is_err(), "{text:?} was read as a mark");
        }
        assert_eq!(
            Mark::read("m1-ffffffff-0000002a-0000002a")
                .expect("it reads")
                .to_string(),
            "m1-0000002a-ffffffff",
            "the keys are a set, in order"
        );
    }

    // What came to be told in the very millisecond of a read and was given then is not new to the next answer, and what
    // came in that millisecond after the read is: neither is given twice, and nothing is lost. Fails where a thing is
    // given again for having come at the time of the read, or one that came after it in the same millisecond is not.
    #[test]
    fn what_came_in_the_millisecond_of_a_read_is_given_once_and_nothing_after_it_is_lost() {
        let first = answer(vec![stands(5, 1, 1_000)], vec![ended(3, 1_000)], None, Time(1_000));
        assert_eq!(works(&first), [1]);
        let first = answer(
            vec![stands(5, 1, 1_000)],
            vec![ended(3, 1_000)],
            Some(&first.mark),
            Time(1_000),
        );
        assert_eq!(
            works(&first),
            [3],
            "a work that ended in the millisecond of a read that gave what stands"
        );
        let later = vec![ended(3, 1_000), ended(4, 1_000)];
        let next = answer(vec![stands(5, 1, 1_000)], later.clone(), Some(&first.mark), Time(1_001));
        assert_eq!(works(&next), [4], "what came after the read in its millisecond");
        assert_eq!(
            works(&answer(vec![stands(5, 1, 1_000)], later, Some(&next.mark), Time(1_002))),
            Vec::<u64>::new()
        );
    }

    // A work that ended in the millisecond of a read and was given then stays given through the answers that cut before
    // the works that ended, though the cursor of such a cut stands at that millisecond: where the cut gives none of the
    // works that ended after the read, and where it gives some of them. Fails where that work is given a second time.
    // Milliseconds; `LINES` + 5 things and two works that ended are the least that cut with none given, and `LINES` - 1
    // things and three the least that cut with one.
    #[test]
    fn a_work_given_in_the_millisecond_of_a_read_is_not_given_again_through_a_cut_at_that_millisecond() {
        let stand = |count: u64| -> Vec<Thing> { (1..=count).map(|work| stands(5, work, 10)).collect() };
        let empty = answer(Vec::new(), Vec::new(), None, Time(500)).mark;
        let read = answer(Vec::new(), vec![ended(100, 1_000)], Some(&empty), Time(1_000));
        assert_eq!(works(&read), [100], "it ended after the read before, and is given");

        // What stands fills the answer, so that the cut gives none of the works that ended after the read.
        let many = stand(LINES as u64 + 5);
        let told = vec![ended(100, 1_000), ended(101, 1_001)];
        let full = answer(many.clone(), told.clone(), Some(&read.mark), Time(1_002));
        assert_eq!((full.lines.len(), full.left_out), (LINES, 6));
        let next = answer(many.clone(), told.clone(), Some(&full.mark), Time(1_003));
        assert_eq!(
            works(&next),
            [21, 22, 23, 24, 25, 101],
            "the work given at the read is not given again"
        );
        assert_eq!(
            works(&answer(many, told.clone(), Some(&next.mark), Time(1_004))),
            Vec::<u64>::new()
        );

        // The cut gives one of two works that ended in that millisecond after the read, and leaves the other.
        let few = stand(LINES as u64 - 1);
        let told = vec![ended(99, 1_000), ended(100, 1_000), ended(101, 1_000)];
        let first = answer(few.clone(), told.clone(), Some(&read.mark), Time(1_002));
        assert_eq!(works(&first)[LINES - 1..], [99]);
        assert_eq!(first.left_out, 1);
        let next = answer(few.clone(), told.clone(), Some(&first.mark), Time(1_003));
        assert_eq!(works(&next), [101], "the work given at the read is not given again");
        assert_eq!(
            works(&answer(few, told, Some(&next.mark), Time(1_004))),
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
                over_limit: None,
            }],
            checks: vec![RedCheck {
                name: "lint".to_string(),
                head: "9f8e7d6c".to_string(),
            }],
            workflows: Vec::new(),
            works: vec![Of {
                work: 184,
                item: 90,
                title: "Greet".to_string(),
            }],
            nightly: Vec::new(),
            runs: Vec::new(),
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
            workflows: Vec::new(),
            works: Vec::new(),
            nightly: Vec::new(),
            runs: Vec::new(),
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

    // The observations the engine added stand as any thing does, until one handles them, and a mark gives what it has
    // not seen: with none, all of them; with one that holds neither, all, whatever time it was read at; with one that
    // holds the first, the second alone, though both were kept in one millisecond; and none twice. Fails where the line
    // of one observation is taken for the other's, so that one given hides the other. Milliseconds.
    #[test]
    fn observations_the_engine_added_are_given_by_a_mark_each_by_its_own_number() {
        const AT: u64 = 1_000;
        let both = || vec![observed(7, 3, AT), observed(8, 3, AT)];
        assert_eq!(observations(&answer(both(), Vec::new(), None, Time(AT + 10))), [7, 8]);
        for read in [500, 2_000] {
            let held = answer(Vec::new(), Vec::new(), None, Time(read)).mark;
            assert_eq!(
                observations(&answer(both(), Vec::new(), Some(&held), Time(AT + 10))),
                [7, 8],
                "a mark read at {read} holds neither"
            );
        }
        let first = answer(vec![observed(7, 3, AT)], Vec::new(), None, Time(AT));
        assert_eq!(observations(&first), [7]);
        let next = answer(both(), Vec::new(), Some(&first.mark), Time(AT + 1));
        assert_eq!(observations(&next), [8]);
        assert_eq!(
            observations(&answer(both(), Vec::new(), Some(&next.mark), Time(AT + 2))),
            Vec::<u64>::new()
        );
    }

    // More observations of the engine's than an answer holds are cut like any other thing that stands: the next answer,
    // at once, gives those left out, each once.
    #[test]
    fn observations_the_engine_added_that_an_answer_cannot_hold_come_in_the_next_each_once() {
        let things: Vec<Thing> = (1..=(LINES as u64 + 3)).map(|n| observed(n, 3, 10)).collect();
        let first = answer(things.clone(), Vec::new(), None, Time(1_000));
        assert_eq!(observations(&first), (1..=LINES as u64).collect::<Vec<_>>());
        assert_eq!(first.left_out, 3);
        let rest = answer(things.clone(), Vec::new(), Some(&first.mark), Time(1_001));
        assert_eq!(
            observations(&rest),
            (LINES as u64 + 1..=LINES as u64 + 3).collect::<Vec<_>>()
        );
        assert_eq!(
            observations(&answer(things, Vec::new(), Some(&rest.mark), Time(1_002))),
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
            Some(Line::Roots {
                since,
                items,
                more,
                others,
            }) => (
                Time(since),
                items.iter().map(|root| root.of.item).collect(),
                more,
                others,
            ),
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
    fn of(work: u64, title: &str) -> Of {
        Of {
            work,
            item: work,
            title: title.to_string(),
        }
    }

    fn merged(time: u64) -> Now {
        Now::Merged { time: Some(time) }
    }

    fn behind(item: u64, title: &str, now: Now) -> Behind {
        Behind {
            of: of(item, title),
            now,
        }
    }

    fn outage(taken: u32, why: &str, until: Until, failure: Failure) -> Outage {
        Outage {
            service: Service::Agents,
            failure,
            why: why.to_string(),
            work: 3,
            run: 1,
            round: 1,
            since: 100,
            checked: Some(Checked {
                at: 200 + u64::from(taken),
                account: None,
                taken,
                found: Found::Well,
            }),
            until,
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
            account: Some("home".to_string()),
            own: false,
            resets: None,
            windows: Vec::new(),
        }
    }

    fn red(url: &str, ended: u64, commit: &str) -> NightlyRed {
        NightlyRed {
            workflow: "nightly.yml".to_string(),
            url: url.to_string(),
            commit: commit.to_string(),
            ended,
            jobs: Vec::new(),
            jobs_unreadable: None,
            failed: Vec::new(),
            unbuilt: Vec::new(),
            more: 0,
            tests_unreadable: None,
        }
    }

    fn red_main(head: &str, works: &[u64], tests: &[&str], nightly: Vec<NightlyRed>) -> Line {
        Line::MainRed {
            since: 100,
            project: "p".to_string(),
            tests: (tests.iter())
                .map(|name| RedTest {
                    unit: "u".to_string(),
                    name: name.to_string(),
                    head: head.to_string(),
                    over_limit: None,
                })
                .collect(),
            checks: vec![RedCheck {
                name: "lint".to_string(),
                head: head.to_string(),
            }],
            workflows: Vec::new(),
            works: works.iter().map(|work| of(*work, "Greet")).collect(),
            nightly,
            runs: Vec::new(),
        }
    }

    fn waiting(why: &str, ends: Ends, title: &str, now: Now) -> Line {
        Line::ForAPerson {
            of: of(3, title),
            since: 100,
            now,
            waits: vec![wait("question", why, ends)],
            began: vec![began("question", 100)],
        }
    }

    /// A wait on the owner of this key, for this reason, which this ends.
    fn wait(key: &str, why: &str, ends: Ends) -> Wait {
        Wait {
            key: key.to_string(),
            why: why.to_string(),
            ends,
            architect: None,
        }
    }

    /// When the wait of this key began.
    fn began(key: &str, since: u64) -> Began {
        Began {
            key: key.to_string(),
            since,
        }
    }

    /// The line of a work that waits on the owner for these, each since the time given.
    fn waits_for(waits: &[(Wait, u64)]) -> Line {
        Line::ForAPerson {
            of: of(3, "Greet"),
            since: waits.iter().map(|(_, since)| *since).min().unwrap_or(0),
            now: merged(1),
            waits: waits.iter().map(|(wait, _)| wait.clone()).collect(),
            began: waits.iter().map(|(wait, since)| began(&wait.key, *since)).collect(),
        }
    }

    /// A question in the item's talk, at this message, place and whether it starts the item.
    fn in_talk(message: u64, starts: bool) -> Ends {
        Ends::ItemAnswer {
            message,
            starts,
            place: Some(message * 10),
        }
    }

    fn rooted_at(title: &str, ended: bool) -> Rooted {
        Rooted {
            of: of(4, title),
            ended,
            since: 100,
        }
    }

    /// Each kind of line, as it stands, as it is where only what the architect does not act on differs (none where
    /// every field of the kind is acted on), and as it is where what the architect acts on differs.
    fn each_kind() -> Vec<(&'static str, Line, Option<Line>, Line)> {
        let answer_to = |name: &str, version: u64| Ends::Answer {
            question: name.to_string(),
            version: Some(version),
        };
        vec![
            (
                "agents",
                Line::Agents {
                    since: 100,
                    outage: outage(1, "a", Until::Checked { at: 300 }, Failure::UsageLimit),
                    mend: None,
                },
                Some(Line::Agents {
                    since: 100,
                    outage: outage(2, "b", Until::Well { at: 400 }, Failure::UsageLimit),
                    mend: Some("mend it".to_string()),
                }),
                Line::Agents {
                    since: 100,
                    outage: outage(1, "a", Until::Checked { at: 300 }, Failure::Offline),
                    mend: None,
                },
            ),
            (
                "main red",
                red_main("h1", &[3], &["t1"], vec![red("u1", 5, "c1")]),
                Some(red_main("h2", &[3, 4], &["t1"], vec![red("u2", 6, "c1")])),
                red_main("h1", &[3], &["t1", "t2"], vec![red("u1", 5, "c1")]),
            ),
            (
                "main red by a nightly run",
                red_main("h1", &[3], &["t1"], vec![red("u1", 5, "c1")]),
                None,
                red_main("h1", &[3], &["t1"], vec![red("u1", 5, "c2")]),
            ),
            (
                "nightly unknown",
                Line::NightlyUnknown {
                    since: 100,
                    project: "p".to_string(),
                    workflow: "nightly.yml".to_string(),
                    reason: NightlyReason::NotRun {
                        why: "a".to_string(),
                        last: None,
                    },
                },
                Some(Line::NightlyUnknown {
                    since: 100,
                    project: "p".to_string(),
                    workflow: "nightly.yml".to_string(),
                    reason: NightlyReason::NotRun {
                        why: "b".to_string(),
                        last: Some(5),
                    },
                }),
                Line::NightlyUnknown {
                    since: 100,
                    project: "p".to_string(),
                    workflow: "nightly.yml".to_string(),
                    reason: NightlyReason::CadenceUnknown,
                },
            ),
            (
                "observed",
                Line::Observed {
                    of: Some(of(3, "Greet")),
                    since: 100,
                    observation: 7,
                    title: Some("a".to_string()),
                },
                Some(Line::Observed {
                    of: Some(of(3, "Greeted")),
                    since: 100,
                    observation: 7,
                    title: Some("b".to_string()),
                }),
                Line::Observed {
                    of: Some(of(3, "Greet")),
                    since: 100,
                    observation: 8,
                    title: Some("a".to_string()),
                },
            ),
            (
                "fault",
                Line::Fault {
                    of: of(3, "Greet"),
                    since: 100,
                    now: Now::Fault { words: "a".to_string() },
                },
                Some(Line::Fault {
                    of: of(3, "Greeted"),
                    since: 100,
                    now: Now::Fault { words: "b".to_string() },
                }),
                Line::Fault {
                    of: of(3, "Greet"),
                    since: 101,
                    now: Now::Fault { words: "a".to_string() },
                },
            ),
            (
                "broken",
                Line::Broken {
                    of: of(3, "Greet"),
                    since: 100,
                    now: Now::Broken { words: "a".to_string() },
                },
                // Its time is that of the last thing that happened to the work, which a start of the engine moves.
                Some(Line::Broken {
                    of: of(3, "Greeted"),
                    since: 101,
                    now: Now::Broken { words: "b".to_string() },
                }),
                Line::Broken {
                    of: of(4, "Greet"),
                    since: 100,
                    now: Now::Broken { words: "a".to_string() },
                },
            ),
            (
                "stalled",
                Line::Stalled {
                    of: of(3, "Greet"),
                    since: 100,
                    now: merged(1),
                },
                Some(Line::Stalled {
                    of: of(3, "Greeted"),
                    since: 100,
                    now: merged(2),
                }),
                Line::Stalled {
                    of: of(3, "Greet"),
                    since: 101,
                    now: merged(1),
                },
            ),
            (
                "for a person",
                waiting("a", answer_to("q", 1), "Greet", merged(1)),
                Some(waiting("a", answer_to("q", 2), "Greeted", merged(2))),
                waiting("b", answer_to("q", 1), "Greet", merged(1)),
            ),
            (
                "turn",
                Line::Turn {
                    since: 100,
                    project: Some("p".to_string()),
                    holder: of(3, "Greet"),
                    now: merged(1),
                    waiting: vec![of(4, "Wait")],
                },
                Some(Line::Turn {
                    since: 100,
                    project: Some("p".to_string()),
                    holder: of(3, "Greeted"),
                    now: merged(2),
                    waiting: vec![of(4, "Waited"), of(5, "Wait too")],
                }),
                Line::Turn {
                    since: 100,
                    project: Some("p".to_string()),
                    holder: of(6, "Greet"),
                    now: merged(1),
                    waiting: vec![of(4, "Wait")],
                },
            ),
            (
                "queued",
                Line::Queued {
                    of: of(3, "Greet"),
                    since: 100,
                    runner: Some("r1".to_string()),
                    now: merged(1),
                },
                Some(Line::Queued {
                    of: of(3, "Greeted"),
                    since: 100,
                    runner: Some("r1".to_string()),
                    now: merged(2),
                }),
                Line::Queued {
                    of: of(3, "Greet"),
                    since: 100,
                    runner: Some("r2".to_string()),
                    now: merged(1),
                },
            ),
            (
                "machine",
                Line::Machine {
                    of: of(3, "Greet"),
                    since: 100,
                    machine: "m".to_string(),
                    behind: Some(of(4, "Ahead")),
                    turn: None,
                    now: merged(1),
                },
                Some(Line::Machine {
                    of: of(3, "Greeted"),
                    since: 100,
                    machine: "m".to_string(),
                    behind: Some(of(4, "Ahead of it")),
                    turn: None,
                    now: merged(2),
                }),
                Line::Machine {
                    of: of(3, "Greet"),
                    since: 100,
                    machine: "m".to_string(),
                    behind: Some(of(5, "Ahead")),
                    turn: None,
                    now: merged(1),
                },
            ),
            ("ahead", ahead(3, 100, &["a"]), None, ahead(3, 100, &["a", "b"])),
            (
                "roots",
                Line::Roots {
                    since: 100,
                    items: vec![rooted_at("Root", false)],
                    more: 0,
                    others: Vec::new(),
                },
                Some(Line::Roots {
                    since: 100,
                    items: vec![rooted_at("Rooted", false)],
                    more: 0,
                    others: Vec::new(),
                }),
                Line::Roots {
                    since: 100,
                    items: vec![rooted_at("Root", true)],
                    more: 0,
                    others: Vec::new(),
                },
            ),
            (
                "items not going on",
                Line::ItemsNotGoingOn {
                    of: of(3, "Greet"),
                    since: 100,
                    now: merged(1),
                    items: vec![NotGoingOn {
                        item: 4,
                        why: Stuck::Paused,
                    }],
                },
                Some(Line::ItemsNotGoingOn {
                    of: of(3, "Greeted"),
                    since: 100,
                    now: merged(2),
                    items: vec![NotGoingOn {
                        item: 4,
                        why: Stuck::Paused,
                    }],
                }),
                Line::ItemsNotGoingOn {
                    of: of(3, "Greet"),
                    since: 100,
                    now: merged(1),
                    items: vec![NotGoingOn {
                        item: 4,
                        why: Stuck::Fault,
                    }],
                },
            ),
            (
                "requests",
                Line::Requests {
                    of: of(3, "Root"),
                    since: 100,
                    project: "alpha".to_string(),
                    requests: 2,
                },
                Some(Line::Requests {
                    of: of(3, "Root of alpha"),
                    since: 100,
                    project: "alpha".to_string(),
                    requests: 2,
                }),
                Line::Requests {
                    of: of(3, "Root"),
                    since: 100,
                    project: "alpha".to_string(),
                    requests: 3,
                },
            ),
            (
                "talk",
                Line::Talk {
                    of: of(3, "Greet"),
                    since: 100,
                    messages: 1,
                },
                Some(Line::Talk {
                    of: of(3, "Greeted"),
                    since: 100,
                    messages: 1,
                }),
                Line::Talk {
                    of: of(3, "Greet"),
                    since: 100,
                    messages: 2,
                },
            ),
            (
                "unremarked",
                Line::Unremarked {
                    of: of(3, "Greet"),
                    since: 100,
                    questions: vec![Unremarked {
                        name: "q".to_string(),
                        version: 1,
                        since: 100,
                    }],
                },
                Some(Line::Unremarked {
                    of: of(3, "Greeted"),
                    since: 100,
                    questions: vec![Unremarked {
                        name: "q".to_string(),
                        version: 1,
                        since: 100,
                    }],
                }),
                Line::Unremarked {
                    of: of(3, "Greet"),
                    since: 100,
                    questions: vec![Unremarked {
                        name: "q".to_string(),
                        version: 2,
                        since: 100,
                    }],
                },
            ),
            (
                "ended",
                Line::Ended {
                    of: of(3, "Greet"),
                    since: 100,
                    now: merged(1),
                },
                Some(Line::Ended {
                    of: of(3, "Greeted"),
                    since: 100,
                    now: merged(2),
                }),
                Line::Ended {
                    of: of(3, "Greet"),
                    since: 101,
                    now: merged(1),
                },
            ),
            (
                "for the overseer",
                Line::ForTheOverseer {
                    of: of(3, "Make the group"),
                    since: 100,
                    blocks: vec!["outside_step".to_string()],
                    behind: vec![behind(2, "Build it", merged(2))],
                },
                Some(Line::ForTheOverseer {
                    of: of(3, "Made the group"),
                    since: 100,
                    blocks: vec!["outside_step".to_string()],
                    behind: vec![behind(2, "Built it", merged(3))],
                }),
                Line::ForTheOverseer {
                    of: of(3, "Make the group"),
                    since: 100,
                    blocks: vec!["outside_step".to_string(), "other_step".to_string()],
                    behind: vec![behind(2, "Build it", merged(2))],
                },
            ),
        ]
    }

    // The fingerprint of a line is what a mark holds of a thing that stands, so it must stay as the thing is while the
    // engine goes on in it, and change when the architect has something else to do: of each kind of line, a change in
    // what the architect does not act on (a title, the words of a reason, a work's state, an address, the engine's
    // count of its own checks) leaves it as it was, and a change in what the architect acts on changes it. Fails where a
    // line is hashed whole, which gives the architect a new thing at each check of an outage, and where a field the
    // architect acts on is left out, which hides the change. The kinds are all of `Line`'s: a new one must be added.
    #[test]
    fn the_fingerprint_of_a_line_keeps_while_the_engine_goes_on_in_it_and_changes_where_the_architect_has_more_to_do() {
        let kinds = each_kind();
        assert_eq!(
            kinds.len(),
            20,
            "a kind of line was added or taken away: say here what it takes"
        );
        for (name, line, ignored, acted) in kinds {
            if let Some(ignored) = ignored {
                assert_ne!(line, ignored, "{name}: the test changes nothing");
                assert_eq!(
                    line.fingerprint(),
                    ignored.fingerprint(),
                    "{name}: what is not acted on"
                );
            }
            assert_ne!(line.fingerprint(), acted.fingerprint(), "{name}: what is acted on");
        }
    }

    // A step for the overseer that waits behind several items is the same thing to the architect while one of them merges,
    // and a new one when the last has, which is when the overseer has the step to do. Fails where the fingerprint hashes
    // the items waited for, which gives the overseer the step again at each merge, and where it leaves out whether any
    // is left, which hides the moment the step is the overseer's alone.
    #[test]
    fn the_fingerprint_of_a_step_for_the_overseer_changes_when_the_last_item_it_waits_behind_has_merged_and_not_before()
    {
        let step = |behind: Vec<Behind>| Line::ForTheOverseer {
            of: of(3, "Make the group"),
            since: 100,
            blocks: vec!["outside_step".to_string()],
            behind,
        };
        let two = step(vec![behind(1, "One", merged(1)), behind(2, "Two", merged(2))]);
        let one = step(vec![behind(2, "Two", merged(2))]);
        let none = step(Vec::new());
        assert_eq!(two.fingerprint(), one.fingerprint(), "one of two merged");
        assert_ne!(one.fingerprint(), none.fingerprint(), "the last merged");
    }

    // A question put to the owner is what the owner is to answer, whatever version or message of the talk it stands in:
    // asked again in the same words while the first stands, in a new message beside it or as a new version of its
    // cell's question, it is the same thing, and since it was first asked; asked in other words, or since a later time,
    // which an asking with other options or after an answer gives it, it is new. Fails where the version, the message
    // or its place is what tells it, which gives the overseer the same question at every asking, and where its words or
    // its time are left out, which hides a question asked anew.
    #[test]
    fn a_question_asked_again_in_the_same_words_is_the_same_thing_and_one_asked_otherwise_is_new() {
        let ask = "Which case should we study?";
        let talk = waits_for(&[(wait("item-question-1", ask, in_talk(1, false)), 100)]);
        let again = waits_for(&[
            (wait("item-question-1", ask, in_talk(1, false)), 100),
            (wait("item-question-2", ask, in_talk(2, false)), 100),
        ]);
        assert_eq!(talk.fingerprint(), again.fingerprint(), "asked again in the same words");
        let reworded = waits_for(&[
            (wait("item-question-1", ask, in_talk(1, false)), 100),
            (wait("item-question-2", "Which case first?", in_talk(2, false)), 200),
        ]);
        assert_ne!(talk.fingerprint(), reworded.fingerprint(), "asked in other words");
        let later = waits_for(&[(wait("item-question-2", ask, in_talk(2, false)), 200)]);
        assert_ne!(talk.fingerprint(), later.fingerprint(), "asked since a later time");
        let cell = |version: u64, since: u64| {
            let ends = Ends::Answer {
                question: "scope".to_string(),
                version: Some(version),
            };
            waits_for(&[(wait("answer-scope", ask, ends), since)])
        };
        assert_eq!(
            cell(1, 100).fingerprint(),
            cell(3, 100).fingerprint(),
            "a new version alike"
        );
        assert_ne!(
            cell(1, 100).fingerprint(),
            cell(3, 300).fingerprint(),
            "a version asked anew"
        );
        assert_ne!(
            cell(1, 100).fingerprint(),
            talk.fingerprint(),
            "a cell's question and the talk's"
        );
    }

    // A wait on the owner that is no question, as a cell at its limit, is told by its key, what ends it and since it
    // began, and not by the words of why, which carry counts the engine moves; beside a question that has stood longer,
    // it is new where it began again. Fails where the earliest time of the line is all that tells its waits apart.
    #[test]
    fn a_wait_that_is_no_question_is_told_by_its_key_and_since_it_began() {
        let limit = |why: &str| {
            let ends = Ends::LetGo {
                cell: "plan".to_string(),
            };
            wait("limit", why, ends)
        };
        let question = wait("item-question-1", "Which case?", in_talk(1, true));
        let one = waits_for(&[(question.clone(), 100), (limit("3 runs"), 300)]);
        let counted = waits_for(&[(question.clone(), 100), (limit("4 runs"), 300)]);
        assert_eq!(one.fingerprint(), counted.fingerprint(), "the words of why");
        let anew = waits_for(&[(question, 100), (limit("3 runs"), 400)]);
        assert_ne!(one.fingerprint(), anew.fingerprint(), "the limit came again");
    }

    // An outage that stands while the engine takes one more check of the outside, which moves the time of the check,
    // how many were taken and the time the rounds may begin again, is the same thing to the architect: a held request
    // is not answered for it. Fails against a hash of the whole line.
    #[test]
    fn an_outage_with_one_more_check_taken_is_not_new_to_a_mark_that_saw_it() {
        let line = |taken: u32, at: u64| Thing {
            line: Line::Agents {
                since: 100,
                outage: outage(taken, "the usage limit", Until::Checked { at }, Failure::UsageLimit),
                mend: None,
            },
            rank: 0,
            work: 3,
        };
        let first = answer(vec![line(1, 300)], Vec::new(), None, Time(1_000));
        assert_eq!(first.lines.len(), 1);
        let again = answer(vec![line(2, 360)], Vec::new(), Some(&first.mark), Time(2_000));
        assert!(again.lines.is_empty(), "{:?}", again.lines);
    }

    /// What a work does now when it waits for the wait of this account, which is `own` where it is the account's own.
    fn waiting_on(account: &str, own: bool, failure: Failure) -> Now {
        Now::Waits {
            at: "write".to_string(),
            on: vec![Waited::Agents {
                outage: Outage {
                    account: Some(account.to_string()),
                    own,
                    since: 100,
                    resets: Some(900),
                    ..outage(1, "limit", Until::Checked { at: 300 }, failure)
                },
            }],
        }
    }

    // The works that wait for a pinned account's own usage limit make one line of the account, naming their items and the
    // time of the wait; the wait of the account in use, which is no account's own, and another cause of an account's own
    // wait add none. Fails where a pinned account's wait has no line, the account in use has a second one, an account
    // is given a line for a cause that is not its usage limit, or the items are not named once each in order.
    #[test]
    fn the_works_that_wait_for_a_pinned_accounts_limit_make_one_line_of_the_account_naming_their_items() {
        let (a, b, c, d) = (
            waiting_on("codex", true, Failure::UsageLimit),
            waiting_on("codex", true, Failure::UsageLimit),
            waiting_on("home", false, Failure::UsageLimit),
            waiting_on("other", true, Failure::Offline),
        );
        let mut held = held_accounts([(7, &a), (5, &b), (7, &a), (9, &c), (11, &d)].into_iter());
        assert_eq!(held.keys().copied().collect::<Vec<_>>(), ["codex"]);
        let line = limit_line(
            "codex",
            held.remove("codex").unwrap(),
            None,
            vec!["seven_day".to_string()],
        );
        assert_eq!(
            line,
            Some(Line::ProviderLimit {
                account: "codex".to_string(),
                since: 100,
                until: Some(900),
                windows: vec!["seven_day".to_string()],
                items: vec![5, 7],
            })
        );
    }

    // A pinned account's wait whose round met the usage limit, and which a later check found down by another cause, is no
    // usage limit of the account: no line of the account stands for it. Fails where the round's own kind of cause is
    // taken for the cause that stands.
    #[test]
    fn a_pinned_accounts_wait_that_a_check_found_down_by_another_cause_makes_no_line_of_its_limit() {
        let mut overtaken = waiting_on("codex", true, Failure::UsageLimit);
        let Now::Waits { on, .. } = &mut overtaken else {
            unreachable!("waiting_on makes a wait");
        };
        let Waited::Agents { outage } = &mut on[0] else {
            unreachable!("waiting_on makes the agents' wait");
        };
        outage.checked = Some(Checked {
            at: 400,
            account: None,
            taken: 2,
            found: Found::Down {
                failure: Failure::Offline,
                why: "no network".to_string(),
            },
        });
        assert!(held_accounts([(7, &overtaken)].into_iter()).is_empty());
        let standing = waiting_on("codex", true, Failure::UsageLimit);
        assert_eq!(held_accounts([(7, &standing)].into_iter()).len(), 1);
    }

    // No work waiting for an account's limit makes no line of it: where no work is held, where the works have gone on to
    // a round or have ended, and where a work waits for no limit of an account. Fails where an account is kept in the
    // count by a work that no longer waits for it.
    #[test]
    fn no_work_waiting_for_a_pinned_accounts_limit_makes_no_line_of_it() {
        assert!(held_accounts(std::iter::empty()).is_empty());
        let round = Now::Round {
            cell: "write".to_string(),
            run: 1,
            round: 1,
            since: 100,
            at: None,
            queued_for: None,
        };
        let merged = Now::Merged { time: Some(100) };
        let waits_for_nothing = Now::Waits {
            at: "write".to_string(),
            on: vec![Waited::Slot {}],
        };
        let waiting = waiting_on("codex", true, Failure::UsageLimit);
        let held = held_accounts([(3, &round), (4, &merged), (5, &waits_for_nothing)].into_iter());
        assert!(held.is_empty(), "{:?}", held.keys().collect::<Vec<_>>());
        let held = held_accounts([(3, &round), (5, &waiting), (4, &merged)].into_iter());
        assert_eq!(held["codex"].items, [5], "only the work that waits is named");
    }

    // The line of an account's usage limit is the account's whichever way the limit is known, and what the architect acts
    // on in it is when the limit resets and which windows are refused, never which works wait for it: a work that comes to
    // wait for the account, or stops waiting, is no news to a mark that saw the line. Fails where the key differs by the
    // source of the limit, or the fingerprint moves with the items.
    #[test]
    fn the_line_of_an_accounts_limit_has_the_accounts_key_and_a_fingerprint_that_the_items_do_not_move() {
        let held = |items: &[u64], own| HeldAccount {
            items: items.to_vec(),
            own,
        };
        let own = |items: &[u64], windows: &[&str]| {
            let windows = windows.iter().map(|w| w.to_string()).collect();
            limit_line("codex", held(items, Some((100, Some(900)))), None, windows).expect("a line stands")
        };
        let reported = limit_line("codex", held(&[5], None), Some((40, Some(900))), Vec::new()).expect("a line stands");
        assert_eq!(
            own(&[5], &[]).key(),
            reported.key(),
            "the account's key whichever way the limit is known"
        );
        assert_eq!(
            own(&[5], &["seven_day"]).fingerprint(),
            own(&[5, 7, 9], &["seven_day"]).fingerprint()
        );
        assert_ne!(
            own(&[5], &["seven_day"]).fingerprint(),
            own(&[5], &["five_hour"]).fingerprint()
        );
        assert_ne!(
            own(&[5], &[]).key(),
            limit_line("home", held(&[5], None), Some((40, None)), Vec::new())
                .unwrap()
                .key()
        );
    }
}
