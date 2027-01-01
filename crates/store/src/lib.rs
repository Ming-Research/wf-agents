//! Storage: what makes the items and the works of the engine outlive the process.
//!
//! The engine holds no state: everything kept of a work is its [`Work`], defined in the crate `work` beneath both the
//! engine's loop and storage, so that storage does not depend on the loop (principle `dependencies-one-way`). The loop
//! only adds to a work. After each thing that happens to a work, whatever drives the engine [saves](Storage::save) the
//! work, and on starting it [loads](Storage::load) every work. The store also keeps the items, the things to be done:
//! an item is [added](Storage::add) together with the work done for it and what is kept of that work from its start,
//! all of it or none.
//!
//! Whatever drives the engine reaches the store through [`Storage`] (principle `outside-behind-interfaces`):
//! [`Store`] is the real one, kept in SQLite, and a test gives its own to make the store fail at a step it chooses.
//!
//! Each write keeps all it writes or none, in a transaction of its own. Several writes are kept together, all of them or
//! none, in a scope ([`Storage::open_scope`], [`in_scope`]): while one is open, each write joins the scope's one
//! transaction at a savepoint of its own, so that a write that fails leaves the scope as it was before it, and the
//! scope's writes are then kept, or rolled back, as one. A connection of its own to the file cannot join a scope, and
//! waits for the scope's lock, so what writes in a scope adds and changes observations through the store's own
//! connection ([`Storage::add_observation`], [`Storage::change_observations`]).
//!
//! Records are only inserted (decision `tables-only-added-to`): a work is saved by inserting the entries it has
//! that the store does not hold yet, after checking that what the store holds is where the work begins. A work changed
//! where it may only be added to is a fault of the engine, and is refused rather than written over what was kept
//! (principle `nothing-passes-for-normal`). The schema is [`SCHEMA`], kept in SQLite. A database made before a
//! migration that the program has is brought to it as it is opened, by the migrations of `db/migrations/` that it
//! lacks, each in the order of its name and all of them in one transaction with the opening, so that a database is
//! either opened current or left as it was (decision `migrations-are-found-by-name-and-the-store-records-which-were-done`).
//! Before that it is copied whole, so that a migration that goes wrong loses nothing ([`before_migration`]). A
//! migration that gives the rows kept before a value makes the table anew and carries each row across whole, with the
//! value, in SQL.
//! The current observation index is rebuilt from these records and kept by the schema's triggers as records are added.
//! It is private to the store. Only its two tables have rows changed or removed.
//!
//! The store also keeps what is the installation's and no work's: the batches of pauses (a press of Pause all, or the
//! engine's pause of the works going on as it started, each pause of which is a work's own); the pause of everything
//! that was kept before the batches, as what was; whether the sessions of works that wait are kept warm; the accounts the agents' program may run under, each added, removed and taken by the owner, by its name,
//! whose token is kept outside the store; what the engine read of the projects' nightly workflows on main, each time a
//! reading differed from the one before; and each version of a flow a work runs on.
//!
//! - `items`: the items and the works done for them.
//! - `mains`: the main dependency of each item some item depends on, which the store keeps in every write that can
//!   change it.
//! - `flows`: the versions of the flows works run on, each kept once as its files and its outline.
//! - `tables`: a work's entries, table by table.
//! - `backups`: the copies of the database that were taken and uploaded, and what failed in keeping them. They belong
//!   to no work, and the backup's own task keeps them through a connection of its own ([`Backups`]).
//! - `nightly_starts`: the starts of nightly workflows the engine asked GitHub for, each kept before it is sent and again
//!   when it is answered. They belong to no work, and the watch of the nightly workflows keeps them through a connection
//!   of its own ([`NightlyStarts`]).
//! - `observations`: what agents came across beyond their works, the observations each run kept as it finished, which
//!   are kept with the rest of the work and numbered as the installation's, and those an architect adds; each one's
//!   title, tags and later changes. They are read for the page, added to and changed through a connection of their own
//!   ([`Observations`]).
//! - `talks`: the talk between the owner and the architect in each item, a message at a time, with who said it and how
//!   far into the talk they had read, each message an entry of the item's work that is kept with the rest of it; read
//!   through a connection of their own ([`Talks`]).

#[cfg(test)]
#[macro_use]
extern crate test_support;

mod account_ceilings;
mod account_readings;
mod backups;
pub mod before_migration;
mod checkpoints;
mod declarations;
mod flows;
mod guarded;
mod items;
mod launches;
mod main_readings;
mod mains;
mod measurement_recovery;
mod migrate;
mod nightly;
mod nightly_lists;
mod nightly_starts;
mod observations;
mod overseer_messages;
mod samples;
pub mod standing;
mod tables;
mod talks;
mod texts;

#[cfg(test)]
mod tests;

// The build script's own code, which the tests of the crate hold to what it should do: it is not part of the crate.
#[cfg(test)]
#[path = "tests/migrations_build.rs"]
mod migrations_build;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use decide::{BlockId, HaltId, RunId, Seq};
use rusqlite::config::DbConfig;
use rusqlite::{CachedStatement, Connection, OptionalExtension, Params, TransactionBehavior};
use serde::{Deserialize, Serialize};
use work::{Actor, LaunchId, Text, TextKey, Time, Work};

use crate::texts::TextsAt;

pub use account_readings::AccountReading;
pub use backups::{Backups, Failure, Kept, Records, Unmended};
pub use checkpoints::Checkpoints;
pub use declarations::{DeclarationReading, DeclarationRow};
pub use flows::{KeptFlow, KeptOutline};
pub use items::{
    Change, Continues, Dependents, First, Item, ItemChange, ItemNumber, Pin, Place, TAG_CHARS, WorkHead, WorkNumber,
    awaits_words, put_first_at, tag_is_bad,
};
pub use launches::{AppliedRecord, EndHow, LaunchEnd, LaunchRecord};
pub use main_readings::{MainReadings, OfProject};
pub use mains::{Detour, Mains, detours, settled};
pub use measurement_recovery::{Recovery, RecoveryTarget};
pub use migrate::{Migration, bring, known, names as migration_names};
pub use nightly::{
    NightlyFound, NightlyJob, NightlyRead, NightlyRun, NightlyState, NightlyTest, NightlyTests, NightlyUnbuilt,
};
pub use nightly_lists::{Listed, ListedOutcome, NightlyList};
pub use nightly_starts::{NightlyStart, NightlyStarts, StartAnswer};
pub use observations::{
    FastRequestKept, FastRequestKey, FastRequestSaid, FastValue, FromRound, LayerKind, Listing, MachineFaultKey,
    NewObservation, NotMade, Observation, ObservationChange, ObservationStatus, Observations, Refusal, RunnerLayer,
    Selection, SlowStep, SlowStepSaid, TagCount,
};
pub use overseer_messages::{
    OverseerMessage, OverseerMessages, OverseerPage, OverseerSide, OverseerStanding, PastLatest,
};
pub use samples::{
    KindSample, MachineMinutes, MachineSample, Minutes, RouteSample, Sample, Sampled, SampledDay, SampledRoute, Samples,
};
pub use talks::{Answered, Message, Talk, TalkListed, TalkStanding, Talks, Unanswered, Who};
pub use talks::{MessageAddress, MessageCursor, MessageFilter, MessagePage};

/// How a measurement's turn on a machine ended, as the table `machine_holds` says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldEnd {
    /// Its run was read and every job of it passed.
    Finished,
    /// Its run was read and a job of it did not pass.
    JobFailed,
    /// Its run was cancelled, not by the engine as it ran.
    Cancelled,
    /// The engine cancelled its run for taking longer than the declaration lets it.
    OverLimit,
    /// The engine cancelled its run, and GitHub had not ended it a time the run may take after.
    Unended,
    /// The engine was told to stop while it waited for the turn or its run went on.
    Stopped,
    /// The measurement left the queue on pause, before dispatch.
    Paused,
    /// The host or its clock failed while it waited for the turn or its run went on, or the request was dropped before
    /// it said how it ended.
    Failed,
}

impl HoldEnd {
    /// Every way, in the order the schema lists them.
    pub const ALL: [HoldEnd; 8] = [
        HoldEnd::Finished,
        HoldEnd::JobFailed,
        HoldEnd::Cancelled,
        HoldEnd::OverLimit,
        HoldEnd::Unended,
        HoldEnd::Stopped,
        HoldEnd::Paused,
        HoldEnd::Failed,
    ];

    /// The name the store keeps it by.
    pub fn as_str(self) -> &'static str {
        match self {
            HoldEnd::Finished => "finished",
            HoldEnd::JobFailed => "job_failed",
            HoldEnd::Cancelled => "cancelled",
            HoldEnd::OverLimit => "over_limit",
            HoldEnd::Unended => "unended",
            HoldEnd::Stopped => "stopped",
            HoldEnd::Paused => "paused",
            HoldEnd::Failed => "failed",
        }
    }

    /// What a name the store keeps names; none for any other.
    pub fn named(name: &str) -> Option<HoldEnd> {
        HoldEnd::ALL.into_iter().find(|how| how.as_str() == name)
    }
}

/// A turn on a machine that one slice of a measurement at a time runs on, which a slice of a measurement of a work
/// asked for, and what came of it as the engine saw it; the table `machine_holds` says what each field is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineHold {
    pub work: WorkNumber,
    pub asking: String,
    pub measure: String,
    pub again: u32,
    /// The slice this wait was for, absent in legacy records.
    pub slice: Option<u32>,
    /// The visit to the queue within that slice.
    pub visit: u32,
    pub machine: String,
    pub asked: Time,
    pub began: Option<Time>,
    pub ended: Time,
    pub cores: Option<u32>,
    pub how: HoldEnd,
    pub unseen: bool,
    /// Whether the engine saw, while the measurement was under way on a machine the installation names engine-only, a
    /// runner busy with a job that is none of the measurement's run.
    pub disturbed: bool,
    /// How many checks of the machine's runners the engine made, while it held the turn on an engine-only machine, that
    /// were complete: none for a turn kept before it was kept and for any other machine.
    pub runner_checks_complete: Option<u32>,
}

/// A turn on a machine that a slice of a measurement took, kept as it was taken so that the engine's stop does not lose
/// it; the table `turns_taken` says what each field is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnTaken {
    pub work: WorkNumber,
    pub asking: String,
    pub measure: String,
    pub again: u32,
    pub slice: Option<u32>,
    pub visit: u32,
    pub machine: String,
    pub asked: Time,
    pub began: Time,
    pub cores: Option<u32>,
}

/// The measurement visits already kept for one call.
#[derive(Clone, Debug, Default)]
pub struct MeasurementTurns {
    pub ended: Vec<MachineHold>,
    pub unfinished: Vec<TurnTaken>,
}

/// The latest project notice event. A revision with no text withdraws the notice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectNotice {
    pub revision: u64,
    pub text: Option<String>,
}

/// What came of a batch of the tool `act` the engine answered, kept under the call that asked for it (the tables
/// `act_batches` and `act_adds`): whether it was made, and the number each add of it gave its item, in the order of the
/// adds, none of a batch refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchOutcome {
    pub made: bool,
    pub adds: Vec<ItemNumber>,
}

/// A batch of the tool `act` that asked to close pull requests of its project's repository, kept with the batch in its
/// scope; the tables `pull_closings` and `pull_closes` say what each field is. Its call waits for the project's host to
/// say what came of each close, and is answered with what the batch made and that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullClosing {
    /// The work whose call asked for the batch: the project's architect.
    pub work: WorkNumber,
    pub call: HaltId,
    /// The project whose repository holds the pull requests.
    pub project: String,
    /// What the call's result says of the batch, before what came of each close.
    pub made: String,
    /// Dispositions verified when the batch committed, to be counted with its result.
    pub progress: Vec<decide::records::WaitDisposition>,
    /// Each pull request to close, in the order asked.
    pub closes: Vec<PullClose>,
    /// When the batch was made.
    pub at: Time,
}

/// A pull request a batch of the tool `act` asked to close: its number on the project's host, and the words said on it
/// as it is closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullClose {
    pub pull: u64,
    pub said: String,
}

/// The name of the store's file in the data directory.
pub const FILE: &str = "store.sqlite";

/// The schema of the store, as SQL.
pub const SCHEMA: &str = include_str!("../../../db/schema.sql");

/// A switch of the installation, which the store keeps as the rows of one table, each switch standing as its latest
/// row says. A switch added here is also added to the name check of the table `switches`, by a migration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// Whether the sessions of works that wait are kept warm.
    KeepWarm,
    /// Whether the engine may move to another account at the usage limit of the one in use.
    MovingOn,
    /// Whether the architects answer the questions put to the owner, as their rules say.
    ArchitectAnswers,
}

/// The name the table `switches` keeps the retired switch under, whether every work is paused: the rows of it stay as
/// what was, and a row is written only to turn it off.
const RETIRED_PAUSE: &str = "everything_paused";

impl Switch {
    /// Every switch.
    pub const ALL: [Switch; 3] = [Switch::KeepWarm, Switch::MovingOn, Switch::ArchitectAnswers];

    /// The name the table `switches` keeps the switch under.
    pub fn name(self) -> &'static str {
        match self {
            Switch::KeepWarm => "keep_warm",
            Switch::MovingOn => "moving_on",
            Switch::ArchitectAnswers => "architect_answers",
        }
    }

    /// How the switch stands where the store holds no row of it, as in a store that never kept one.
    fn default(self) -> bool {
        match self {
            Switch::KeepWarm => true,
            Switch::MovingOn | Switch::ArchitectAnswers => false,
        }
    }
}

/// Who turned a switch: the owner, or the engine itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnedBy {
    Owner,
    Engine,
}

/// A switch as it was turned on or off, by this one at this time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchChange {
    pub on: bool,
    pub by: TurnedBy,
    pub at: Time,
}

/// A pause of everything, which the installation kept before Pause all became a batch of pauses of the works, set or
/// lifted at this time by this one: what the store keeps of it, every one in order. Nothing sets it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetiredPause {
    pub paused: bool,
    pub by: TurnedBy,
    pub at: Time,
}

/// An account the agents' program may run under, added, removed, taken as the one the agents run under, or marked open
/// or closed to moves, by the name the owner gave it, at this time: what the store keeps of it, every one in order. Its
/// credential is kept outside the store: a token in the keychain, or a login directory in the data directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountRecord {
    pub name: String,
    pub what: AccountAct,
    /// What the account's credential is, of a record that adds the account; none of any other record.
    pub kind: Option<AccountKind>,
    /// The agents' program the account was added for, by its name, of a record that adds the account; none of any other
    /// record. A record of any other act belongs to the program of the latest record that added the name before it.
    pub program: Option<String>,
    pub at: Time,
    /// Who did it: the owner, or the engine, which only takes an account, at a usage limit.
    pub taker: AccountTaker,
    /// For an account the engine took, when the usage limit of the account it left resets, where that was said; none
    /// otherwise.
    pub left_resets: Option<Time>,
    /// The owner's ceiling that prompted an automatic move, when applicable.
    pub left_ceiling: Option<CeilingReason>,
}

/// The owner-set ceiling that held an account when it was left.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CeilingReason {
    pub window: String,
    pub percent: String,
}

/// A saved ceiling and the measurement that the installation can still use after reopening.
#[derive(Clone, Debug, PartialEq)]
pub struct AccountCeiling {
    pub account: String,
    pub window: String,
    pub percent: f64,
    pub reading: Option<CeilingReading>,
}

/// The account addition that owns a ceiling or a provider limit retained after a clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeilingAccountId(i64);

/// A valid measurement and the deadline established for its cycle.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CeilingReading {
    pub at: Time,
    pub used: f64,
    pub resets: Time,
    pub deadline: Time,
    pub length: Option<u64>,
    pub lapses: bool,
    pub allowed: bool,
    pub refused: bool,
    /// A later word on access can change it without measuring usage again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<WindowAccess>,
    /// The account-wide access reported with this window or its later confirmed recovery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole_account: Option<WholeAccountAccess>,
    /// Reports that let calls through, each with the windows it covered together.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permitted: Vec<UsageCoverage>,
    /// When the latest successful short request began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub served: Option<Time>,
}

impl CeilingReading {
    pub fn provider_access(&self) -> WindowAccess {
        // default: without a separate word on access, the measurement itself said how the window was served.
        self.access.unwrap_or(WindowAccess {
            at: self.at,
            resets: Some(self.resets),
            allowed: self.allowed,
            refused: self.refused,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WindowAccess {
    pub at: Time,
    pub resets: Option<Time>,
    pub allowed: bool,
    pub refused: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WholeAccountAccess {
    pub at: Time,
    pub windows: Vec<String>,
    pub state: WholeAccountState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WholeAccountState {
    Refused { resets: Option<Time> },
    RequestRefused { resets: Option<Time> },
    Allowed,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UsageCoverage {
    pub at: Time,
    pub windows: Vec<String>,
}

/// The provider limits already holding dispatch when the owner cleared the last ceiling.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderRefusals {
    pub windows: BTreeMap<String, WindowAccess>,
    pub whole_account: Option<WholeAccountAccess>,
}

impl ProviderRefusals {
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty() && self.whole_account.is_none()
    }

    pub fn contains(&self, window: Option<&str>) -> bool {
        match window {
            Some(window) => self.windows.contains_key(window),
            None => self.whole_account.is_some(),
        }
    }
}

pub struct RetainedProviderLimits {
    pub name: String,
    pub addition: CeilingAccountId,
    pub refusals: ProviderRefusals,
}

/// Who took an account as the one the agents run under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AccountTaker {
    Owner,
    Engine,
}

/// What an account's credential is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AccountKind {
    /// A token or an API key the owner pasted, kept in the macOS login keychain.
    Token,
    /// A login directory the engine made in the data directory, in which the owner signed the program in.
    Login,
}

/// What was done to an account.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AccountAct {
    Added,
    Removed,
    /// Taken as the one the agents run under.
    Taken,
    /// Marked open to moves: the engine may take the account at a usage limit, as it may every account added.
    OpenedToMoves,
    /// Marked closed to moves: the engine takes the account at no usage limit; the owner may still take it.
    ClosedToMoves,
}

/// The engine asked to stop, or started again after a stop, at this time: what the store keeps of it, every one in
/// order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopRecord {
    pub what: StopAct,
    pub at: Time,
    /// What the owner chose for the works going on when the engine starts again.
    pub works: OnRestart,
}

/// The slots of a project were set to this number at this time: what the store keeps of it, every one in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotsRecord {
    /// The project whose slots they are; none for a record kept while every project shared one number of slots, which
    /// is then the number of every project together.
    pub project: Option<String>,
    pub slots: usize,
    pub at: Time,
}

/// An item was opened, so that it and every item of its project it depends on, directly or through running items, run;
/// or closed, so that they no longer run unless another open item brings them: what the store keeps of a change of the running scope, every one in order.
/// A record with no item closes every item, as the engine does as it starts after a stop the owner did not choose to go
/// on from. `by` is who changed it; none for the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeRecord {
    pub item: Option<ItemNumber>,
    pub open: bool,
    pub at: Time,
    pub by: Option<Actor>,
}

/// The items open in the running scope, as these records, in order, leave them: each opened since the last record that
/// closes everything and not closed since.
pub fn open_items(records: &[ScopeRecord]) -> BTreeSet<ItemNumber> {
    let mut open = BTreeSet::new();
    for record in records {
        match (record.item, record.open) {
            (None, _) => open.clear(),
            (Some(item), true) => {
                open.insert(item);
            }
            (Some(item), false) => {
                open.remove(&item);
            }
        }
    }
    open
}

/// What the owner chose for the works going on when the engine starts again after a stop: that the running scope is
/// closed, so that nothing runs until the owner opens it again, or that it stays as it stood.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OnRestart {
    /// The running scope closed as the engine starts: the choice of every stop that is not asked for with another.
    Held,
    /// The running scope left as it stood.
    GoOn,
}

/// What a stop of the engine came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StopAct {
    /// Asked to stop once what is under way has ended: from then no new agent round begins.
    Asked,
    /// Asked to stop at once, cutting off what is under way.
    Now,
    /// Started again after a stop, which no longer stands.
    Over,
}

/// The items and the works, kept in one SQLite database.
pub struct Store {
    /// Where the long texts of the works it reads are left ([`texts`]), and none where each work holds its own.
    texts: Option<TextsAt>,
    /// Closes the connection the texts are read over as the store is dropped. Before the store's own, so that it closes
    /// first.
    closes: Option<texts::Closes>,
    /// The texts written, or read held, in the scopes open, each left to its row once the outermost has committed.
    pending: RefCell<Vec<(TextKey, Text)>>,
    /// How many of those there were as each scope opened.
    marks: Vec<usize>,
    db: Connection,
    /// How many scopes of writes are open, one within another ([`Storage::open_scope`]): none while each write makes a
    /// transaction of its own.
    scopes: usize,
    /// The tools whose results the store does not keep the text of, by name ([`Store::not_keeping_results_of`]).
    not_kept: BTreeSet<String>,
}

/// The name of the copy of a database that [`Store::read_without_changing`] migrates in the directory it is given.
const MIGRATED_COPY: &str = "store-to-migrate.sqlite";

/// Keeps whether the batch a work's call asked for was made.
const BATCH_KEPT: &str = "INSERT INTO act_batches (work, call, made) VALUES (?1, ?2, ?3)";

/// Keeps the item the nth add of the batch a work's call asked for gave.
const ADD_KEPT: &str = "INSERT INTO act_adds (work, call, n, item) VALUES (?1, ?2, ?3, ?4)";

/// Whether the batch a work's call asked for was made, where the store kept it.
const BATCH_MADE: &str = "SELECT made FROM act_batches WHERE work = ?1 AND call = ?2";

/// The items the adds of the batch a work's call asked for gave, in the order of the adds.
const BATCH_ADDS: &str = "SELECT item FROM act_adds WHERE work = ?1 AND call = ?2 ORDER BY n";

/// Why the store did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The database failed, in its own words.
    Database(String),
    /// The database holds the names of migrations the program does not have: another program made it.
    UnknownMigrations(Vec<String>),
    /// The database lacks the names of migrations the program has, and was not opened by the store to be migrated.
    MigrationsNotDone(Vec<String>),
    /// The database has tables and no record of the migrations done to them.
    NoMigrationRecord,
    /// The store has no work of this number.
    NoSuchWork(WorkNumber),
    /// An item was to depend on one the store does not have: an item is added depending only on items added before it.
    NoSuchDependency(ItemNumber),
    /// The store has no item of this number.
    NoSuchItem(ItemNumber),
    /// The work given to be saved is not what the store holds with more added: at this entry of this table it holds
    /// something else, or lacks what the store holds. Nothing was saved.
    Diverged {
        table: &'static str,
        entry: Entry,
        how: Divergence,
    },
    /// A value of this table could not be written as JSON, or what the table holds could not be read back as one;
    /// in the words of the reader or the writer.
    Value { table: &'static str, message: String },
    /// A scope of writes ([`Storage::open_scope`]) could not do what it was asked.
    Scope(Scoping),
}

/// Why a scope of writes ([`Storage::open_scope`]) could not do what it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scoping {
    /// It was to be committed or rolled back, and no scope was open.
    NoneOpen,
    /// The database ended the scope's transaction by itself, as it does on some faults, and kept none of the writes
    /// made in it: nothing more is written in it, which would be kept alone, outside the scope.
    Lost,
}

/// An entry of a work, as a table keys it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// An entry of the records, or a moment, by its place in the order of what happened to the work.
    At(Seq),
    /// The content of a version of a block, the version named by the place of the entry that wrote it.
    Version { block: BlockId, at: Seq },
    /// What a round of a run was given, came back from it or it took, or an observation kept of what came back, the
    /// first round being one.
    Round { run: RunId, round: usize },
    /// What a call is, or its result.
    Halt(HaltId),
}

/// How a work given to be saved differs from what the store holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divergence {
    /// The work holds something else at the entry.
    Changed,
    /// The work lacks the entry.
    Missing,
}

/// Why the store failed, as a clause.
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Database(words) => write!(f, "the database failed: {words}"),
            Fault::UnknownMigrations(names) => write!(
                f,
                "the database holds migrations this program does not have, so another program made it: {}",
                names.join(", ")
            ),
            Fault::MigrationsNotDone(names) => write!(
                f,
                "the database lacks migrations this program has, and has not been opened to be migrated: {}",
                names.join(", ")
            ),
            Fault::NoMigrationRecord => write!(
                f,
                "the database has tables and no record of the migrations done to them, and has not been opened to be migrated"
            ),
            Fault::NoSuchWork(work) => write!(f, "it has no work {work}"),
            Fault::NoSuchDependency(item) => write!(f, "an item was to depend on {item}, which it does not have"),
            Fault::NoSuchItem(item) => write!(f, "it has no item {item}"),
            Fault::Diverged { table, entry, how } => {
                let how = match how {
                    Divergence::Changed => "holds something else",
                    Divergence::Missing => "lacks",
                };
                let entry = match entry {
                    Entry::At(at) => format!("place {}", at.0),
                    Entry::Version { block, at } => format!("the version of {block} at place {}", at.0),
                    Entry::Round { run, round } => format!("round {round} of run {}", run.0),
                    Entry::Halt(halt) => format!("halt {}", halt.0),
                };
                write!(
                    f,
                    "the work given to be saved {how} {entry} in the table {table}, and nothing was saved"
                )
            }
            Fault::Value { table, message } => {
                write!(
                    f,
                    "a value of the table {table} could not be read or written: {message}"
                )
            }
            Fault::Scope(Scoping::NoneOpen) => write!(
                f,
                "a scope of writes was to be committed or rolled back, and none was open"
            ),
            Fault::Scope(Scoping::Lost) => write!(
                f,
                "the database ended the transaction of the scope of writes by itself, and kept none of the writes made \
                 in it"
            ),
        }
    }
}

impl From<rusqlite::Error> for Fault {
    fn from(e: rusqlite::Error) -> Self {
        Fault::Database(e.to_string())
    }
}

/// A move of a checkout to a new commit that the engine left unfinished: the checkout, the commit it was putting in, none
/// where the record of the move cannot be read, and what was said of the stop and of what it left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnfinishedUpdate {
    pub checkout: String,
    pub commit: Option<String>,
    pub why: String,
}

/// A checkout whose local main a look at main could not move: the checkout, the main branch's name, the commit the local
/// main stayed at, how many commits of the fetched main's first-parent line it is behind, none where that could not be
/// counted, and why it was left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BehindCheckout {
    pub checkout: String,
    pub main: String,
    pub head: String,
    pub behind: Option<u64>,
    pub why: String,
}

/// What a look at main found that it could not do to the checkout that holds the local main.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckoutLeft {
    /// A move stopped where the engine cannot tell what it did.
    Unfinished(UnfinishedUpdate),
    /// The local main was left where it was.
    Behind(BehindCheckout),
}

/// The store, as whatever drives the engine reaches it.
pub trait Storage {
    /// Adds an item as it is to be added, at its level, of its project, depending on items which must all be in the
    /// store already, of any project, and carrying its tags, together with the work done for it on the flow of this
    /// name and what is kept of that work from its start, and gives their numbers. The item, the work and what is kept
    /// of it are added in one transaction: all of them or none, with the main dependency of each item it depends on
    /// as the item leaves it ([`Storage::mains`]). Which version of the flow the work runs on is the work's first
    /// entry, a version the store keeps already. Each of the items of `dependents`, which must be in the store, comes
    /// to depend on the item added, as a change of it made at the same time, in the same transaction, for the reason
    /// and by the maker `dependents` says, as the changes of items are kept with theirs ([`Storage::change`]).
    fn add(
        &mut self,
        item: &First,
        flow: &str,
        at: Time,
        first: &Work,
        dependents: Dependents<'_>,
    ) -> Result<(ItemNumber, WorkNumber), Fault>;

    /// Keeps a version of a flow where it is not kept already, and each of its files where no version holds it.
    fn keep_flow(&mut self, kept: &KeptFlow) -> Result<(), Fault>;

    /// Every version of a flow kept, with its outline, in the order of their digests.
    fn outlines(&self) -> Result<Vec<KeptOutline>, Fault>;

    /// One file of a kept flow version, if both the version and the path were recorded.
    fn flow_file(&self, version: &str, path: &str) -> Result<Option<String>, Fault>;

    /// The file of a kept flow version that declares the block: the one by its name among the flow's blocks or the
    /// data beside the flows.
    fn flow_block(&self, version: &str, block: &str) -> Result<Option<String>, Fault>;

    /// Keeps changes of items made together, at one time and for one reason, each after its item's earlier changes and
    /// in the order given, with what each of these works has that the store does not hold yet, in one transaction: all
    /// of it or none, with the main dependencies as they leave them ([`Storage::mains`]), each main one chosen among
    /// them taking the place of the one before in the order given. Each change is kept with who made it, `by`; none for
    /// one whose maker is not known. Each item, and any item one comes to depend on, must be in the store, and each
    /// work saved as [`Storage::save`] saves it. Whether the changes may be made is not the store's to judge.
    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
        by: Option<&Actor>,
    ) -> Result<(), Fault>;

    /// Every item, in the order of their numbers, each as it stands after its changes.
    fn items(&self) -> Result<Vec<Item>, Fault>;

    /// The main dependency of each item that some item depends on, which the store keeps in every write that can change
    /// it (module `mains`): exactly one of each such item, and none of any other. Refused where what it keeps breaks
    /// that.
    fn mains(&self) -> Result<Mains, Fault>;

    /// Every work, in the order of their numbers.
    fn works(&self) -> Result<Vec<WorkHead>, Fault>;

    /// Everything kept of the work.
    fn load(&self, work: WorkNumber) -> Result<Work, Fault>;

    /// What is kept of the work at the places from `from` up to `to`, not including it: for whoever holds only a part of
    /// a work, to read what lies before it. Each entry of every list at those places, with what belongs to it: the
    /// content of each version written there, the result of each call answered there, the writes of each run that
    /// finished there and the observations it kept, the basis of each run that started there, and the moments and the
    /// messages of the item's talk there; and what each call made there is. What the work keeps by a run and a round,
    /// what each round was given, came back with and took, comes whole for each run with a round that began or ended
    /// there. Parts read one after another so make up the work read whole, in its order, but that a run whose rounds lie
    /// in several comes with each, and that those maps of a part, which come a run at a time, are not in the order the
    /// work kept their keys where runs went on side by side. What is read grows with the rows at the places asked for,
    /// and with the rounds of each run that has one there, not with the work.
    fn part(&self, work: WorkNumber, from: Seq, to: Seq) -> Result<Work, Fault>;

    /// Keeps what the work has that the store does not hold yet, in one transaction: each observation its runs kept is
    /// numbered then, as the installation's, and where it was cancelled or reopened, the main dependencies as that
    /// leaves them. The given work only adds to what the store holds of it: what comes after where each of its tables
    /// ends in the store is kept, and nothing before is read, so that a save costs the same however long the work's
    /// history. Where the work lacks the entry a table ends with, or holds it otherwise, nothing is kept and the fault
    /// says where. Saving a work the store holds whole keeps nothing.
    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), Fault>;

    /// The tools whose results the store keeps no text of, by name ([`Store::not_keeping_results_of`]), but of a call
    /// whose result brought in what the records hold nowhere else (`work::Work::brought`): whoever holds a work in
    /// memory holds the text of such a result alone.
    fn results_not_kept(&self) -> &BTreeSet<String>;

    /// Opens a scope of writes: every write of the store from now until the scope is committed or rolled back joins one
    /// transaction, which takes the file's lock for writing as the scope opens, instead of making one of its own. Each
    /// write is still whole in it: one that fails leaves the scope as it was before the write. The store's own reads in
    /// the meantime see what the scope wrote, and another connection to the file sees none of it until the scope is
    /// committed. A scope opened while one is open is within it: committing it keeps its writes in the scope around it,
    /// and rolling it back undoes its writes alone. [`in_scope`] opens one and closes it.
    fn open_scope(&mut self) -> Result<(), Fault>;

    /// Commits the scope opened last: all its writes are kept, in the scope around it where it is within one, and in
    /// the file otherwise. Refused where no scope is open, and where the database ended the scope's transaction by
    /// itself, which kept none of its writes; the scope is closed in every case.
    fn commit_scope(&mut self) -> Result<(), Fault>;

    /// Rolls back the scope opened last: none of its writes is kept. Refused where no scope is open, and, for a scope
    /// within another, where the database ended the transaction by itself, which lost the writes of the scopes around
    /// it too; the scope is closed in every case.
    fn roll_back_scope(&mut self) -> Result<(), Fault>;

    /// Every pause of everything the store kept before the batches, set or lifted, in the order they were kept; none in
    /// a store that never kept one.
    fn retired_pauses(&self) -> Result<Vec<RetiredPause>, Fault>;

    /// Whether the sessions of works that wait are kept warm, as it was last switched; they are where it was never
    /// switched, as in a store that never kept it.
    fn keeping_warm(&self) -> Result<bool, Fault>;

    /// Keeps that the sessions of works that wait are kept warm from this time, or are not.
    fn keep_warm(&mut self, warm: bool, at: Time) -> Result<(), Fault>;

    /// Whether the engine may move to another account at the usage limit of the one in use, as it was last switched;
    /// it may not where it was never switched, as in a store that never kept it.
    fn moving_on(&self) -> Result<bool, Fault>;

    /// Keeps that the engine may move to another account at a usage limit from this time, or may not.
    fn set_moving_on(&mut self, moving: bool, at: Time) -> Result<(), Fault>;

    /// The latest switchings of whether the engine may move to another account, the newest first, at most `limit`.
    fn moving_on_changes(&self, limit: usize) -> Result<Vec<SwitchChange>, Fault>;

    /// Whether the architects answer the questions put to the owner, as it was last switched; they do not where it was
    /// never switched, as in a store that never kept it.
    fn architect_answers(&self) -> Result<bool, Fault>;

    /// Keeps that the architects answer the questions put to the owner from this time, or do not.
    fn set_architect_answers(&mut self, answering: bool, at: Time) -> Result<(), Fault>;

    /// Every account added, removed or taken, in the order they were kept; none in a store that never kept one.
    fn accounts(&self) -> Result<Vec<AccountRecord>, Fault>;

    /// Keeps that an account was added, removed or taken. Whether it may be is not the store's to judge.
    fn keep_account(&mut self, record: &AccountRecord) -> Result<(), Fault>;

    fn account_ceilings(&self) -> Result<Vec<(CeilingAccountId, AccountCeiling)>, Fault>;

    fn keep_account_ceiling(&mut self, ceiling: &AccountCeiling) -> Result<CeilingAccountId, Fault>;

    fn keep_ceiling_reading(
        &mut self,
        account: CeilingAccountId,
        window: &str,
        reading: &CeilingReading,
    ) -> Result<(), Fault>;

    fn clear_account_ceiling(&mut self, account: &str, window: &str) -> Result<(), Fault>;

    fn retained_provider_limits(&self) -> Result<Vec<RetainedProviderLimits>, Fault>;

    fn keep_retained_provider_limits(
        &mut self,
        account: CeilingAccountId,
        refusals: Option<&ProviderRefusals>,
    ) -> Result<(), Fault>;

    /// Keeps these readings of windows of accounts, each only where it differs from the latest kept of its window.
    fn keep_account_readings(&mut self, readings: &[AccountReading]) -> Result<(), Fault>;

    /// The readings of windows of accounts taken from this time on, in the order of their times.
    fn account_readings(&self, from: work::Time) -> Result<Vec<AccountReading>, Fault>;

    /// Every stop of the engine asked for, and every start after one, in the order they were kept; none in a store
    /// that never kept one.
    fn stops(&self) -> Result<Vec<StopRecord>, Fault>;

    /// Keeps that the engine was asked to stop, or started again after a stop.
    fn keep_stop(&mut self, record: &StopRecord) -> Result<(), Fault>;

    /// Whether the engine already kept these words for this work, even if the owner closed the observation.
    fn has_work_observation(&self, work: WorkNumber, text: &str) -> Result<bool, Fault>;

    /// Adds an observation the engine makes, as [`Observations::add`] adds one, and gives its number.
    fn add_observation(&mut self, new: &NewObservation, at: Time) -> Result<u64, Fault>;

    /// Makes changes of observations as [`Observations::change`] makes them, on the store's own connection, so that
    /// they join a scope that is open, where a connection of their own would wait for the scope's lock.
    fn change_observations(
        &mut self,
        why: &str,
        changes: &[(u64, ObservationChange)],
        at: Time,
    ) -> Result<Result<Vec<bool>, Vec<NotMade>>, Fault>;

    /// Adds an observation that says a step became slower, and keeps that it was said, in one transaction, and gives its
    /// number.
    fn add_slow_step_observation(&mut self, new: &NewObservation, at: Time, said: &SlowStep) -> Result<u64, Fault>;

    /// Adds an observation that says a move of a checkout was left unfinished, and keeps that it was said, in one
    /// transaction, and gives its number; none, and nothing added, where one was said of this checkout and commit.
    fn add_unfinished_update_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        unfinished: &UnfinishedUpdate,
    ) -> Result<Option<u64>, Fault>;

    /// Adds an observation that says a checkout's local main stays behind, and keeps that it was said, in one
    /// transaction, and gives its number; none, and nothing added, where one was said of this checkout and head.
    fn add_behind_checkout_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        behind: &BehindCheckout,
    ) -> Result<Option<u64>, Fault>;

    /// Every step the engine said became slower, with the observation that said it.
    fn slow_steps_said(&self) -> Result<BTreeMap<SlowStep, SlowStepSaid>, Fault>;

    /// Adds an observation that says the work's line looped in its session of this number, and keeps that it was said,
    /// in one transaction, and gives its number; none, and nothing added, where that session was said already or the
    /// latest observation kept for this work and line is not handled yet.
    fn add_loop_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        work: WorkNumber,
        line: &str,
        session: u32,
    ) -> Result<Option<u64>, Fault>;

    /// Adds an observation that says the load of a machine went past the line of its own history, of this kind (`queue`
    /// or `hold`), and keeps that it was said, in one transaction, and gives its number; none, and nothing added, where
    /// the latest observation kept for this machine and kind is not handled yet.
    fn add_load_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        machine: &str,
        kind: &str,
    ) -> Result<Option<u64>, Fault>;

    /// Adds an observation of a project's fast requests, and keeps what it said, in one transaction, and gives its
    /// number, whatever was said before.
    fn add_fast_request_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        key: &FastRequestKey,
        kept: &FastRequestKept,
    ) -> Result<u64, Fault>;

    /// The latest thing said of fast requests under this key; none where nothing was.
    fn fast_request_said(&self, key: &FastRequestKey) -> Result<Option<FastRequestSaid>, Fault>;

    /// Adds an observation that says a step of a job failed on a machine for several works, and keeps that it was said, in
    /// one transaction, and gives its number; none, and nothing added, where the latest observation kept for the key is
    /// not handled yet, or is handled and no failure of the step newer than it is known: `failed_at` is when the newest
    /// failed job was created, in milliseconds since 1970.
    fn add_machine_fault_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        key: &MachineFaultKey,
        failed_at: u64,
    ) -> Result<Option<u64>, Fault>;

    /// Adds an observation that says lists of a machine's runners could not be read, and keeps which lists, in one
    /// transaction, and gives its number; none, and nothing added, where the latest observation kept for this machine is
    /// not handled yet, or is handled and every list in `layers` is among those it named.
    fn add_unreadable_runners_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        machine: &str,
        layers: &[RunnerLayer],
    ) -> Result<Option<u64>, Fault>;

    /// Each machine, workflow, job and step the engine said a fault of whose latest observation is not handled, with
    /// that observation's number.
    fn unhandled_machine_faults(&self) -> Result<Vec<(MachineFaultKey, u64)>, Fault>;

    /// Each machine, workflow, job and step of which a fault said was handled, with when the latest of them was, in
    /// milliseconds since 1970: a failure created at or before then is one the fault was taken in with.
    fn handled_machine_faults(&self) -> Result<Vec<(MachineFaultKey, u64)>, Fault>;

    /// Every turn on a machine that a measurement asked for and the engine saw end, the earliest asked first.
    fn machine_holds(&self) -> Result<Vec<MachineHold>, Fault>;

    /// The ended turns and waits for one asking, by work and asking, in the order they began.
    fn machine_holds_for(&self, work: WorkNumber, asking: &str) -> Result<Vec<MachineHold>, Fault>;

    /// Keeps a turn on a machine that a measurement asked for, which ended; one kept before for the same work, asking,
    /// measurement, entry and time asked is kept as it was.
    fn keep_machine_hold(&mut self, hold: &MachineHold) -> Result<(), Fault>;

    /// Keeps a turn on a machine that a slice of a measurement took, as it took it; one kept before for the same work,
    /// asking, measurement, entry and time asked is kept as it was, and one that began before it was asked is refused.
    fn keep_turn_taken(&mut self, turn: &TurnTaken) -> Result<(), Fault>;

    /// The turns that were taken for one asking of the work and have no turn kept as ended for them (no `machine_holds`
    /// row of the same work, asking, measurement, entry and time asked): those under way, or lost at a stop; the earliest
    /// asked first. Only that asking's rows are read, by the key of the table, however many turns the work has kept.
    fn turns_without_end(&self, work: WorkNumber, asking: &str) -> Result<Vec<TurnTaken>, Fault>;

    /// Startup checks that still need evidence from the host.
    fn measurement_recoveries(&self) -> Result<Vec<Recovery>, Fault> {
        Ok(Vec::new())
    }

    /// Keeps a new startup check, a wider search, or the clearance of an outstanding check.
    fn keep_measurement_recoveries(&mut self, _recoveries: &[Recovery], _cleared: bool) -> Result<(), Fault> {
        Ok(())
    }

    /// Every observation the engine added, as [`Observations::all`] gives them: those not deleted, the newest first.
    /// Nothing but those is read.
    fn engine_observations(&self) -> Result<Vec<Observation>, Fault>;
    /// Those of [`Store::engine_observations`] that are not handled, which a store may read without the handled ones.
    fn open_engine_observations(&self) -> Result<Vec<Observation>, Fault> {
        let observations = self.engine_observations()?.into_iter();
        Ok(observations.filter(|observation| !observation.handled).collect())
    }

    /// How far the observations and their changes have come, the writes of other connections with them: rows are only
    /// added, so what is read of the observations is the same while these two places are.
    fn observations_place(&self) -> Result<(u64, u64), Fault>;

    /// The observations a selection gives, as [`Observations::list`] gives them, read on the store's own connection: what
    /// the engine's loop reads of them for a view an agent asks for, which sees what a scope of the store that is open
    /// wrote, where a connection of its own would not.
    fn observations(&self, selection: &Selection) -> Result<Listing, Fault>;

    /// The number and the text of each message of the item's talk, in their order: what a search of the talks reads of
    /// a work whose records are not held.
    fn talk_texts(&self, item: ItemNumber) -> Result<Vec<(u64, String)>, Fault>;

    /// A bounded part of the project's recorded message addresses, including ended items.
    fn message_page(&self, project: &str, start: MessageCursor, filter: &MessageFilter) -> Result<MessagePage, Fault>;

    /// Every number the slots of a project were set to, in the order they were kept, those kept while every project
    /// shared one number with no project; none in a store that never kept one.
    fn slots_set(&self) -> Result<Vec<SlotsRecord>, Fault>;

    /// Keeps that the slots of the record's project were set to this number at this time.
    fn keep_slots(&mut self, record: &SlotsRecord) -> Result<(), Fault>;

    /// Every change of the running scope since the latest that closed everything, that one first, in the order they
    /// were kept: what [`open_items`] reads the open items from. None in a store that kept none.
    fn scope_since_cleared(&self) -> Result<Vec<ScopeRecord>, Fault>;

    /// Keeps a change of the running scope.
    fn keep_scope(&mut self, record: &ScopeRecord) -> Result<(), Fault>;

    /// Keeps that the engine runs on the store from this time, with the program, the settings text and the flow versions
    /// it runs with, in one transaction, and gives the launch its number, counting from one in the order they were kept.
    fn keep_launch(&mut self, record: &LaunchRecord) -> Result<LaunchId, Fault>;

    /// Keeps that the engine put these settings in force while it ran, with their text where no launch or application
    /// kept it before, in one transaction, and gives the application its number, counting from one in the order they
    /// were kept: what the moments of the works taken after it name as `applied`.
    fn keep_settings_applied(&mut self, record: &AppliedRecord) -> Result<u64, Fault>;

    /// Keeps how a launch ended. A launch whose end is kept already keeps the first, and a store that was not told of an
    /// end has none for it: the launch ended without the engine saying how.
    fn keep_launch_end(&mut self, end: &LaunchEnd) -> Result<(), Fault>;

    /// Keeps the engine and builder loads, loop times and route counts for one stretch in one transaction.
    /// Refuses a second sample at the same time or a sample for an unknown launch.
    fn keep_sample(&mut self, sample: &Sample) -> Result<(), Fault>;

    /// Every reading of a nightly workflow of a project that was kept, in the order they were kept; none in a store that
    /// never kept one.
    fn nightly_reads(&self) -> Result<Vec<NightlyRead>, Fault>;

    /// Keeps a reading of a project's declaration for this launch, as [`DeclarationReading`] says, with, in the same
    /// transaction, the observation `new` where the reading is unusable and not the start's, which is then refused
    /// where it is given none. Gives the observation's number where one was added.
    fn keep_declaration_reading(
        &mut self,
        read: &DeclarationReading,
        launch: LaunchId,
        at: Time,
        new: Option<&NewObservation>,
    ) -> Result<Option<u64>, Fault>;

    /// The readings kept of a project's declaration, in the order they were kept.
    fn declaration_readings(&self, project: &str) -> Result<Vec<DeclarationRow>, Fault>;

    /// Keeps a reading of a nightly workflow of a project. Whether it differs from the one before it is not the store's
    /// to judge ([`NightlyRead::same_as`]).
    fn keep_nightly(&mut self, read: &NightlyRead) -> Result<(), Fault>;

    /// Keeps the readings of main of a run of a nightly workflow that are not kept already, in one transaction, and
    /// gives those it kept: the steps measured at each commit of main, which no work asked for. A reading that is not
    /// one of main is refused.
    fn keep_main_readings(&mut self, run: &MainReadings) -> Result<Vec<work::timed::Reading>, Fault>;

    /// The readings of main of each project's newest `commits` commits, in the order they were kept, each with its
    /// project; none in a store that never kept one.
    fn main_readings(&self, commits: usize) -> Result<Vec<OfProject>, Fault>;

    /// Keeps the list of the tests a whole run of a nightly workflow ran, with its tests, in one transaction, unless the
    /// run's list is kept already; gives whether it was kept now.
    fn keep_nightly_list(&mut self, list: &NightlyList) -> Result<bool, Fault>;

    /// Keeps a batch of the tool `act` that asked to close pull requests, with its closes, in one transaction, which
    /// joins a scope that is open: kept with the batch, so that its closes are carried out once the batch is kept and
    /// never where it is not. One kept already for the same call is refused.
    fn keep_pull_closing(&mut self, closing: &PullClosing) -> Result<(), Fault>;

    /// The batches of the tool `act` that asked to close pull requests and whose calls have no result yet, the
    /// earliest first, each with its closes in the order asked; none in a store that never kept one.
    fn pull_closings(&self) -> Result<Vec<PullClosing>, Fault>;

    /// Keeps what came of a batch of the tool `act` the engine answered, under the call `call` of the work `work` that
    /// asked for it, in one transaction, which joins a scope that is open: kept with the batch made, or with the
    /// answer of one refused, so that what it did is known by its call. The same call kept already is refused.
    fn keep_batch_outcome(&mut self, work: WorkNumber, call: HaltId, outcome: &BatchOutcome) -> Result<(), Fault>;

    /// What came of each batch the work's calls `calls` asked for, by the call, read in one read of the store, each by
    /// the primary keys; a call whose batch was answered before the store kept these, or was not answered, has none.
    fn batch_outcomes(&self, work: WorkNumber, calls: &[HaltId]) -> Result<BTreeMap<HaltId, BatchOutcome>, Fault>;

    /// Keeps a request the architect of a project, `by`, makes of the overseer, these words, at `at`, as the project's
    /// next message between the overseer and its architect (module `overseer_messages`), in one transaction, which
    /// joins a scope that is open: kept with the batch of `act` that makes it, so that a batch keeps it or not as it
    /// keeps the rest. A request of anyone but a project's architect is refused.
    fn project_notice(&self, project: &str) -> Result<Option<ProjectNotice>, Fault>;
    fn keep_project_notice(&mut self, by: &Actor, why: &str, at: Time, notice: &ProjectNotice) -> Result<(), Fault>;

    fn keep_overseer_request(&mut self, by: &Actor, words: &str, at: Time) -> Result<(), Fault>;

    /// Keeps the overseer's words to the architect of the project, said by whom `said` names with the project, at `at`,
    /// as having read the project's messages with the overseer up to the one numbered `after`, as the project's next
    /// message, in one transaction, which joins a scope that is open: kept with the entry of what is said to the
    /// architect that carries the words to it, so that both are kept or neither. Gives the message's number; refused,
    /// nothing being kept, where `after` is past the project's latest message.
    fn keep_overseer_words(
        &mut self,
        said: (&str, &Actor),
        after: u64,
        words: &str,
        at: Time,
    ) -> Result<Result<u64, PastLatest>, Fault>;
}

/// How long a connection of the store's waits for another that holds the file before it gives up.
pub(crate) const WAIT: Duration = Duration::from_secs(10);

/// How many KiB of pages the store's own connection keeps in memory: a full run of the tests touches some 38 MiB of the
/// index by test (data: `research/engine-loop-stalls-measured.md`).
const CACHE_KIB: i64 = 64 * 1024;

/// How large the log may grow, in pages, before a commit of the store's own connection checkpoints it: 256 MiB of pages
/// of 4 KiB.
const AUTOCHECKPOINT_PAGES: i64 = 65_536;

/// How many statements a connection of the store's keeps prepared ([`cached`]): several times the statements the store
/// has, which are fixed text. Past it the one used longest ago is dropped and compiled again when next run.
const KEPT: usize = 512;

/// Sets up a connection to the store's file as the store's every connection is: foreign keys checked; the statements
/// [`cached`] gives kept, up to [`KEPT`]; and the query planner holding one plan for a statement whatever values are
/// bound to it. SQLite, built with STAT4, otherwise compiles a statement again at its first run after a bound value
/// changes where the value is compared with an indexed column, which is every load of another work; the store runs no
/// `ANALYZE`, so the planner has no samples of values that a plan could take from them.
pub(crate) fn set_up(db: &Connection) -> rusqlite::Result<()> {
    db.pragma_update(None, "foreign_keys", "ON")?;
    db.set_prepared_statement_cache_capacity(KEPT);
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, true)?;
    Ok(())
}

/// A connection of its own to the store's file, set up as every connection of the store's is ([`set_up`]), which waits
/// for one that holds the file ([`WAIT`]).
pub(crate) fn connect(path: &Path) -> Result<Connection, Fault> {
    let db = Connection::open(path)?;
    db.busy_timeout(WAIT)?;
    set_up(&db)?;
    Ok(db)
}

/// A statement of the store's own, prepared once in the connection and kept there for the next call, so that SQLite does
/// not compile it again. It is for the fixed text of a statement: one made at run time, which differs from call to
/// call, would only push the others out. A statement kept across a change of the schema is compiled again by SQLite at
/// its next run.
pub(crate) fn cached<'c>(db: &'c Connection, sql: &str) -> rusqlite::Result<CachedStatement<'c>> {
    let statement = db.prepare_cached(sql)?;
    // How often SQLite compiled the statement again at a run since it was last taken out, the steps its runs took since
    // then where it reads, and the statement, which the tests read.
    #[cfg(test)]
    {
        tests::RECOMPILED
            .with(|count| count.set(count.get() + statement.reset_status(rusqlite::StatementStatus::RePrepare)));
        let steps = statement.reset_status(rusqlite::StatementStatus::VmStep);
        if sql.starts_with("SELECT") {
            tests::READ_STEPS.with(|count| count.set(count.get() + i64::from(steps)));
        }
        tests::TAKEN.with(|taken| taken.borrow_mut().push(sql.to_string()));
    }
    Ok(statement)
}

/// Runs a statement of the store's own, kept prepared as [`cached`] keeps it.
pub(crate) fn execute(db: &Connection, sql: &str, params: impl Params) -> rusqlite::Result<usize> {
    cached(db, sql)?.execute(params)
}

/// Makes the writes in a transaction of their own on the connection, which takes the file's lock for writing as it
/// begins: all of them are kept, or none.
pub(crate) fn alone<T>(db: &mut Connection, writes: impl FnOnce(&Connection) -> Result<T, Fault>) -> Result<T, Fault> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let made = writes(&tx)?;
    tx.commit()?;
    Ok(made)
}

/// Makes the writes in one scope of the store ([`Storage::open_scope`]): all of them are kept, or none. Where the
/// writes fail, the scope is rolled back and their fault is given; where the rollback fails too, its fault is given
/// instead, as the store is then not known to be as it was before the scope.
pub fn in_scope<S, T>(store: &mut S, writes: impl FnOnce(&mut S) -> Result<T, Fault>) -> Result<T, Fault>
where
    S: Storage + ?Sized,
{
    store.open_scope()?;
    match writes(store) {
        Ok(made) => {
            store.commit_scope()?;
            Ok(made)
        }
        Err(fault) => {
            store.roll_back_scope()?;
            Err(fault)
        }
    }
}

impl Store {
    /// The runs of each workflow of each project, by GitHub's number of the run, that the readings of main kept are
    /// of: which runs of a project's nightly workflows are read already, as the engine starts.
    pub fn main_runs_kept(
        &self,
    ) -> Result<std::collections::BTreeMap<(String, String), std::collections::BTreeSet<u64>>, Fault> {
        main_readings::kept_runs(&self.db)
    }

    /// The runs of each workflow of each project, by GitHub's number of the run, whose lists of tests are kept: which
    /// runs of a project's nightly workflows that list its tests are read already, as the engine starts.
    pub fn nightly_runs_listed(
        &self,
    ) -> Result<std::collections::BTreeMap<(String, String), std::collections::BTreeSet<u64>>, Fault> {
        nightly_lists::kept_runs(&self.db)
    }

    /// The latest row of a switch: whether it is on, who turned it so and when; none where it has no row.
    fn latest(&self, switch: Switch) -> Result<Option<(bool, TurnedBy, Time)>, Fault> {
        let latest = cached(
            &self.db,
            "SELECT is_on, by, time FROM switches WHERE switch = ?1 ORDER BY n DESC LIMIT 1",
        )?
        .query_row([switch.name()], |row| {
            Ok((row.get::<_, bool>(0)?, row.get::<_, String>(1)?, row.get::<_, u64>(2)?))
        })
        .optional()?;
        latest
            .map(|(on, by, time)| Ok((on, tables::from_name("switches", by)?, Time(time))))
            .transpose()
    }

    /// Keeps a switch as turned on or off by this one at this time.
    fn keep_switch(&mut self, switch: Switch, on: bool, by: TurnedBy, at: Time) -> Result<(), Fault> {
        self.write(|db| {
            execute(
                db,
                "INSERT INTO switches (switch, is_on, by, time) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![switch.name(), on, tables::name("switches", &by)?, at.0],
            )?;
            Ok(())
        })
    }

    /// Makes one write of the store whole: in a transaction of its own ([`alone`]) where no scope is open, and where one
    /// is, at a savepoint of the scope's transaction, so that the write joins the scope and one that fails leaves the
    /// scope as it was before it.
    fn write<T>(&mut self, writes: impl FnOnce(&Connection) -> Result<T, Fault>) -> Result<T, Fault> {
        if self.scopes == 0 {
            return alone(&mut self.db, writes);
        }
        self.held()?;
        let mut point = self.db.savepoint()?;
        let written = writes(&point);
        match written {
            Ok(made) => {
                point.commit()?;
                Ok(made)
            }
            Err(fault) => {
                // What the write did is undone, unless the database ended the scope's whole transaction by itself, as
                // it does on some faults: the scope's next step then says it is lost.
                if !point.is_autocommit() {
                    point.rollback()?;
                    point.commit()?;
                }
                Err(fault)
            }
        }
    }

    /// Leaves to their rows the texts written by a write that went through: at once where no scope is open, and else
    /// once the outermost has committed.
    fn leave(&mut self, wrote: Vec<(TextKey, Text)>) {
        self.pending.get_mut().extend(wrote);
        if self.scopes == 0 {
            self.left();
        }
    }

    /// Puts each pending text out of memory, its row being committed.
    fn left(&mut self) {
        let pending = std::mem::take(self.pending.get_mut());
        if let Some(texts) = &self.texts {
            for (key, text) in pending {
                text.stow(key, texts.clone());
            }
        }
    }

    /// Where a read or a comparison may leave a text in its row: nowhere inside a scope, whose rows the texts' own
    /// connection does not see yet.
    fn leaving(&self) -> Option<&TextsAt> {
        self.texts.as_ref().filter(|_| self.scopes == 0)
    }

    /// Refuses where a scope is open and the database ended its transaction by itself: what was written in the scope is
    /// lost, and a write made now would be kept alone, outside it.
    fn held(&self) -> Result<(), Fault> {
        if self.scopes > 0 && self.db.is_autocommit() {
            return Err(Fault::Scope(Scoping::Lost));
        }
        Ok(())
    }

    /// Opens the database at this path, making it with the schema where it is new or empty, and migrating it where it
    /// lacks migrations the program has; refuses one that holds a migration the program does not have, and one with
    /// tables and no record of any. One that is to be migrated is copied whole first ([`before_migration`]), and is
    /// refused where the copy cannot be taken.
    pub fn open(path: impl AsRef<Path>) -> Result<Store, Fault> {
        let path = path.as_ref();
        let db = Connection::open(path)?;
        // Closing a refused file must leave any pending writes in its log instead of checkpointing them into the file.
        db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
        let known = known();
        // Check the record without creating a log for a file that will be refused. Read through SQLite's resolved path
        // where available, so a URI and a plain path are checked the same way.
        let done = match db.path() {
            Some("") => None,
            Some(path) => guarded::migrations(Path::new(path), &db, &known)?,
            // SQLite's path accessor omits paths with non-UTF-8 bytes.
            None => guarded::migrations(path, &db, &known)?,
        };
        let store = Store::start(db, &known, done)?;
        // Once the store opens, use a write-ahead log and let SQLite checkpoint it normally on close.
        (store.db).pragma_update_and_check(None, "journal_mode", "wal", |row| row.get::<_, String>(0))?;
        store
            .db
            .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, false)?;
        // A database with no file of its own has none another connection could read.
        let mut store = store;
        // default: a database with no file of its own leaves each work its texts.
        if let Some(at) = store.db.path().filter(|at| !at.is_empty()).map(str::to_string) {
            store.read_over(Path::new(&at));
        }
        // A negative size is in KiB.
        store.db.pragma_update(None, "cache_size", -CACHE_KIB)?;
        // The engine checkpoints the log beside its loop ([`Checkpoints`]), so that a commit of the loop's does not
        // stop to do it. A commit still does where the log reaches this many pages, so that the log stays bounded where
        // the other falls behind; a command that opens the store on its own checkpoints as it closes.
        store
            .db
            .pragma_update(None, "wal_autocheckpoint", AUTOCHECKPOINT_PAGES)?;
        Ok(store)
    }

    /// The accounts the store at this path keeps, in the order they were kept, read without changing the store: the file
    /// is opened for reading alone, so that it is neither made nor migrated. A store that lacks migrations the program
    /// has is read as the program's opening would leave it: it is copied whole into `scratch`, the lacking migrations
    /// are done to the copy as the opening does them, the accounts are read from the copy, and the copy is removed. A
    /// store that holds a migration the program does not have, or none of the record of them, is refused, as the
    /// store's other readers of the file refuse it, because the table of accounts of another schema may not be this
    /// one's. No file is made beside the store where no process has it open.
    pub fn read_accounts(path: impl AsRef<Path>, scratch: &Path) -> Result<Vec<AccountRecord>, Fault> {
        Store::read_without_changing(path.as_ref(), scratch, |store| store.accounts())
    }

    /// The works the store at this path keeps, in the order of their numbers, each with the flow it runs on, read as
    /// [`Store::read_accounts`] reads the accounts: without changing the store, and refused as it refuses.
    pub fn read_works(path: impl AsRef<Path>, scratch: &Path) -> Result<Vec<WorkHead>, Fault> {
        Store::read_without_changing(path.as_ref(), scratch, |store| items::works(&store.db))
    }

    /// Reads the settings of a moment in the current store for the engine. The text can contain private paths.
    pub fn read_launch_settings(path: &Path, launch: LaunchId, applied: Option<u64>) -> Result<Option<String>, Fault> {
        let snapshot = guarded::snapshot(path)?;
        let db = &snapshot.db;
        let text = match applied {
            Some(applied) => db.query_row(
                "SELECT text FROM settings_applied JOIN settings_texts ON digest = settings
                 WHERE launch = ?1 AND n = ?2",
                rusqlite::params![launch.0, applied],
                |row| row.get(0),
            ),
            None => db.query_row(
                "SELECT text FROM launches JOIN settings_texts ON digest = settings WHERE n = ?1",
                [launch.0],
                |row| row.get(0),
            ),
        };
        Ok(text.optional()?)
    }

    /// What `read` gives of the store at this path, which is opened for reading alone, or of the copy of it brought to
    /// the schema in `scratch` where it lacks migrations the program has.
    fn read_without_changing<T>(
        path: &Path,
        scratch: &Path,
        read: impl FnOnce(&Store) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let snapshot = guarded::snapshot(path)?;
        if migrate::to_do(&snapshot.record, &known())?.is_none() {
            migrate::check_current(&snapshot.db)?;
            let guarded::Snapshot { db, image, .. } = snapshot;
            let result = read(&Store {
                texts: None,
                closes: None,
                pending: RefCell::default(),
                marks: Vec::new(),
                db,
                scopes: 0,
                not_kept: BTreeSet::new(),
            });
            drop(image);
            return result;
        }
        let area = tempfile::tempdir_in(scratch).map_err(|e| Fault::Database(format!("{}: {e}", scratch.display())))?;
        let copy = area.path().join(MIGRATED_COPY);
        #[cfg(test)]
        tests::observe_store_backup();
        let result = Store::migrated_copy(&snapshot.db, &copy).and_then(|migrated| read(&migrated));
        drop(snapshot);
        let removed = area.close();
        let read = result?;
        removed.map_err(|e| Fault::Database(format!("{}: {e}", copy.display())))?;
        Ok(read)
    }

    /// A copy of the database as one snapshot at this path, which must not exist, brought to the schema by the
    /// migrations it lacks, in one transaction as the opening does it.
    fn migrated_copy(db: &Connection, copy: &Path) -> Result<Store, Fault> {
        let mut migrated = connect(copy)?;
        {
            let backup = rusqlite::backup::Backup::new(db, &mut migrated)?;
            let step = backup.step(-1)?;
            if !matches!(step, rusqlite::backup::StepResult::Done) {
                return Err(Fault::Database(format!("copying the store did not finish ({step:?})")));
            }
        }
        let tx = migrated.transaction_with_behavior(TransactionBehavior::Immediate)?;
        bring(&tx, &known(), None)?;
        tx.commit()?;
        Ok(Store {
            texts: None,
            closes: None,
            pending: RefCell::default(),
            marks: Vec::new(),
            db: migrated,
            scopes: 0,
            not_kept: BTreeSet::new(),
        })
    }

    /// A store kept in memory alone, for tests.
    pub fn in_memory() -> Result<Store, Fault> {
        // Named, with a cache the connections of the name share, so that the texts' own connection reads the same
        // database, also while this one writes: SQLite's memory file system would keep that read waiting out any write.
        static NAMED: AtomicU64 = AtomicU64::new(0);
        let at = format!(
            "file:wf-store-{}-{}?mode=memory&cache=shared",
            std::process::id(),
            NAMED.fetch_add(1, Ordering::Relaxed)
        );
        let db = Connection::open(&at)?;
        db.busy_timeout(WAIT)?;
        let mut store = Store::start(db, &known(), None)?;
        store.read_over(Path::new(&at));
        Ok(store)
    }

    /// Has the store leave the long texts to their rows, read over a connection to the database at this path.
    fn read_over(&mut self, at: &Path) {
        let (texts, closes) = texts::source(at);
        self.texts = Some(texts);
        self.closes = Some(closes);
    }

    fn start(mut db: Connection, known: &[Migration], done: Option<usize>) -> Result<Store, Fault> {
        set_up(&db)?;
        // A database that is to be changed by the opening is copied whole before it is. SQLite takes no such copy
        // inside a transaction, so it is taken ahead of the one that migrates, which reads what was done again.
        if let Some(done) = done {
            before_migration::copy(&db, done)?;
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        bring(&tx, known, None)?;
        account_ceilings::read(&tx)?;
        account_ceilings::retained(&tx)?;
        tx.commit()?;
        Ok(Store {
            texts: None,
            closes: None,
            pending: RefCell::default(),
            marks: Vec::new(),
            db,
            scopes: 0,
            not_kept: BTreeSet::new(),
        })
    }

    /// The same store, keeping no text of a result of a call of a tool of these names, whose files say their results
    /// are not kept (`kept = false`): the records keep that each such call was answered, and when, and the work holds
    /// what it came to in memory alone (crate `work`, module `made_again`). A store not told keeps the text of every
    /// result. What it kept before is kept as it was.
    pub fn not_keeping_results_of(mut self, tools: BTreeSet<String>) -> Store {
        self.not_kept = tools;
        self
    }

    /// Has the texts this store leaves to their rows read through what `through` makes of its source, so that a test
    /// counts the reads or fails them. It reaches the works loaded or saved after it.
    #[doc(hidden)]
    pub fn read_texts_through(
        &mut self,
        through: impl FnOnce(std::sync::Arc<dyn work::TextSource>) -> std::sync::Arc<dyn work::TextSource>,
    ) {
        self.texts = self.texts.take().map(through);
    }
}

fn read_machine_holds(
    query: &mut rusqlite::Statement<'_>,
    params: impl rusqlite::Params,
) -> Result<Vec<MachineHold>, Fault> {
    let rows = query.query_map(params, |row| {
        Ok((
            WorkNumber(row.get(0)?),
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, u32>(3)?,
            row.get::<_, String>(4)?,
            Time(row.get(5)?),
            row.get::<_, Option<u64>>(6)?.map(Time),
            Time(row.get(7)?),
            row.get::<_, Option<u32>>(8)?,
            row.get::<_, String>(9)?,
            row.get::<_, bool>(10)?,
            row.get::<_, bool>(11)?,
            row.get::<_, Option<u32>>(12)?,
            row.get::<_, u32>(13)?,
            row.get::<_, Option<u32>>(14)?,
        ))
    })?;
    let mut holds = Vec::new();
    for row in rows {
        let (
            work,
            asking,
            measure,
            again,
            machine,
            asked,
            began,
            ended,
            cores,
            how,
            unseen,
            disturbed,
            slice,
            visit,
            runner_checks_complete,
        ) = row?;
        let how = HoldEnd::named(&how).ok_or_else(|| Fault::Value {
            table: "machine_holds",
            message: format!("{how:?} is no way a turn on a machine ends"),
        })?;
        holds.push(MachineHold {
            work,
            asking,
            measure,
            again,
            slice,
            visit,
            machine,
            asked,
            began,
            ended,
            cores,
            how,
            unseen,
            disturbed,
            runner_checks_complete,
        });
    }
    Ok(holds)
}

impl Storage for Store {
    fn measurement_recoveries(&self) -> Result<Vec<Recovery>, Fault> {
        measurement_recovery::outstanding(&self.db)
    }

    fn keep_measurement_recoveries(&mut self, recoveries: &[Recovery], cleared: bool) -> Result<(), Fault> {
        self.write(|db| measurement_recovery::keep(db, recoveries, cleared))
    }

    fn add(
        &mut self,
        item: &First,
        flow: &str,
        at: Time,
        first: &Work,
        dependents: Dependents<'_>,
    ) -> Result<(ItemNumber, WorkNumber), Fault> {
        let not_kept = self.not_kept.clone();
        let texts = self.leaving().cloned();
        let mut wrote = Vec::new();
        let added = self.write(|db| {
            let item = items::add_item(db, item, at)?;
            let depends: Vec<(ItemNumber, ItemChange)> = (dependents.items.iter())
                .map(|on| (*on, ItemChange::DependsOn(item)))
                .collect();
            items::change(db, at, dependents.why, dependents.by, &depends)?;
            let work = items::add_work(db, item, flow, at)?;
            tables::save(db, work, first, &not_kept, texts.as_ref(), &mut wrote)?;
            mains::settle(db, Some(at), &[])?;
            Ok((item, work))
        })?;
        self.leave(wrote);
        Ok(added)
    }

    fn keep_flow(&mut self, kept: &KeptFlow) -> Result<(), Fault> {
        self.write(|db| flows::keep(db, kept))
    }

    fn outlines(&self) -> Result<Vec<KeptOutline>, Fault> {
        flows::outlines(&self.db)
    }

    fn flow_file(&self, version: &str, path: &str) -> Result<Option<String>, Fault> {
        flows::file(&self.db, version, path)
    }

    fn flow_block(&self, version: &str, block: &str) -> Result<Option<String>, Fault> {
        flows::block(&self.db, version, block)
    }

    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
        by: Option<&Actor>,
    ) -> Result<(), Fault> {
        let not_kept = self.not_kept.clone();
        let texts = self.leaving().cloned();
        let mut wrote = Vec::new();
        self.write(|db| {
            items::change(db, at, why, by, changes)?;
            for (work, given) in works {
                items::known(db, *work)?;
                tables::save(db, *work, given, &not_kept, texts.as_ref(), &mut wrote)?;
            }
            // Each main dependency chosen, by the item it is on and in the order given.
            let chosen: Vec<(ItemNumber, ItemNumber)> = (changes.iter())
                .filter_map(|(item, change)| match change {
                    ItemChange::Main(on) => Some((*on, *item)),
                    _ => None,
                })
                .collect();
            mains::settle(db, Some(at), &chosen)
        })?;
        self.leave(wrote);
        Ok(())
    }

    fn items(&self) -> Result<Vec<Item>, Fault> {
        items::items(&self.db)
    }

    fn mains(&self) -> Result<Mains, Fault> {
        mains::mains(&self.db)
    }

    fn works(&self) -> Result<Vec<WorkHead>, Fault> {
        items::works(&self.db)
    }

    fn load(&self, work: WorkNumber) -> Result<Work, Fault> {
        items::known(&self.db, work)?;
        let loaded = tables::load(&self.db, work, self.leaving())?;
        if self.scopes > 0 {
            self.pending.borrow_mut().extend(texts::of_work(work.0, &loaded));
        }
        Ok(loaded)
    }

    fn part(&self, work: WorkNumber, from: Seq, to: Seq) -> Result<Work, Fault> {
        items::known(&self.db, work)?;
        tables::part(&self.db, work, from, to)
    }

    fn results_not_kept(&self) -> &BTreeSet<String> {
        &self.not_kept
    }

    /// Each call reads of what the store holds of the work only where each of its tables ends (`tables::save`).
    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), Fault> {
        let not_kept = self.not_kept.clone();
        let texts = self.leaving().cloned();
        let mut wrote = Vec::new();
        self.write(|db| {
            items::known(db, work)?;
            // A cancel or a reopen may move a main dependency, at the time of the last thing that happened to the work;
            // nothing else a work keeps does.
            if tables::save(db, work, given, &not_kept, texts.as_ref(), &mut wrote)? {
                mains::settle(db, given.time_of(given.tick()), &[])?;
            }
            Ok(())
        })?;
        self.leave(wrote);
        Ok(())
    }

    fn open_scope(&mut self) -> Result<(), Fault> {
        self.held()?;
        if self.scopes == 0 {
            self.db.execute_batch("BEGIN IMMEDIATE")?;
        } else {
            self.db.execute_batch(&format!("SAVEPOINT scope_{}", self.scopes))?;
        }
        self.scopes += 1;
        self.marks.push(self.pending.get_mut().len());
        Ok(())
    }

    fn commit_scope(&mut self) -> Result<(), Fault> {
        let Some(around) = self.scopes.checked_sub(1) else {
            return Err(Fault::Scope(Scoping::NoneOpen));
        };
        let held = self.held();
        self.scopes = around;
        self.marks.pop();
        if held.is_err() {
            self.pending.get_mut().clear();
        }
        held?;
        if around > 0 {
            self.db.execute_batch(&format!("RELEASE scope_{around}"))?;
            return Ok(());
        }
        if let Err(fault) = self.db.execute_batch("COMMIT") {
            // A commit that failed may leave the transaction open: it is rolled back, so that the store's next write
            // makes a transaction of its own.
            if !self.db.is_autocommit() {
                self.db.execute_batch("ROLLBACK")?;
            }
            self.pending.get_mut().clear();
            return Err(fault.into());
        }
        self.left();
        Ok(())
    }

    fn roll_back_scope(&mut self) -> Result<(), Fault> {
        let Some(around) = self.scopes.checked_sub(1) else {
            return Err(Fault::Scope(Scoping::NoneOpen));
        };
        self.scopes = around;
        // What the scope wrote or read may be in no row once it is rolled back, and stays held.
        if let Some(mark) = self.marks.pop() {
            self.pending.get_mut().truncate(mark);
        }
        if self.db.is_autocommit() {
            // The database ended the transaction by itself and kept none of it, which is what a rollback asks; but a
            // scope within another lost the writes of the scopes around it with it.
            if around > 0 {
                return Err(Fault::Scope(Scoping::Lost));
            }
            return Ok(());
        }
        if around == 0 {
            self.db.execute_batch("ROLLBACK")?;
        } else {
            self.db
                .execute_batch(&format!("ROLLBACK TO scope_{around}; RELEASE scope_{around}"))?;
        }
        Ok(())
    }

    fn keeping_warm(&self) -> Result<bool, Fault> {
        Ok(self
            .latest(Switch::KeepWarm)?
            // default: a switch that was never switched stands at its documented default.
            .map_or(Switch::KeepWarm.default(), |(on, ..)| on))
    }

    fn keep_warm(&mut self, warm: bool, at: Time) -> Result<(), Fault> {
        self.keep_switch(Switch::KeepWarm, warm, TurnedBy::Owner, at)
    }

    fn moving_on(&self) -> Result<bool, Fault> {
        Ok(self
            .latest(Switch::MovingOn)?
            // default: a switch that was never switched stands at its documented default.
            .map_or(Switch::MovingOn.default(), |(on, ..)| on))
    }

    fn set_moving_on(&mut self, moving: bool, at: Time) -> Result<(), Fault> {
        self.keep_switch(Switch::MovingOn, moving, TurnedBy::Owner, at)
    }

    fn moving_on_changes(&self, limit: usize) -> Result<Vec<SwitchChange>, Fault> {
        let mut query = cached(
            &self.db,
            "SELECT is_on, by, time FROM switches WHERE switch = ?1 ORDER BY n DESC LIMIT ?2",
        )?;
        let rows = query.query_map(rusqlite::params![Switch::MovingOn.name(), limit as i64], |row| {
            Ok((row.get::<_, bool>(0)?, row.get::<_, String>(1)?, row.get::<_, u64>(2)?))
        })?;
        let mut changes = Vec::new();
        for row in rows {
            let (on, by, time) = row?;
            changes.push(SwitchChange {
                on,
                by: tables::from_name("switches", by)?,
                at: Time(time),
            });
        }
        Ok(changes)
    }

    fn architect_answers(&self) -> Result<bool, Fault> {
        Ok(self
            .latest(Switch::ArchitectAnswers)?
            // default: a switch that was never switched stands at its documented default.
            .map_or(Switch::ArchitectAnswers.default(), |(on, ..)| on))
    }

    fn set_architect_answers(&mut self, answering: bool, at: Time) -> Result<(), Fault> {
        self.keep_switch(Switch::ArchitectAnswers, answering, TurnedBy::Owner, at)
    }

    fn accounts(&self) -> Result<Vec<AccountRecord>, Fault> {
        let mut query = cached(
            &self.db,
            "SELECT name, what, time, taker, left_resets, kind, program, left_ceiling FROM accounts ORDER BY n",
        )?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<u64>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
            ))
        })?;
        let mut records = Vec::new();
        for row in rows {
            let (name, what, time, taker, left_resets, kind, program, left_ceiling) = row?;
            records.push(AccountRecord {
                name,
                what: tables::from_name("accounts", what)?,
                kind: kind.map(|kind| tables::from_name("accounts", kind)).transpose()?,
                program,
                at: Time(time),
                taker: tables::from_name("accounts", taker)?,
                left_resets: left_resets.map(Time),
                left_ceiling: left_ceiling
                    .as_deref()
                    .map(|text| tables::parse("accounts", text))
                    .transpose()?,
            });
        }
        Ok(records)
    }

    fn keep_account(&mut self, record: &AccountRecord) -> Result<(), Fault> {
        let what = tables::name("accounts", &record.what)?;
        let taker = tables::name("accounts", &record.taker)?;
        let kind = record
            .kind
            .as_ref()
            .map(|kind| tables::name("accounts", kind))
            .transpose()?;
        let left_ceiling = record
            .left_ceiling
            .as_ref()
            .map(|why| tables::json("accounts", why))
            .transpose()?;
        self.write(|db| {
            execute(
                db,
                "INSERT INTO accounts (name, what, time, taker, left_resets, kind, program, left_ceiling) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    record.name,
                    what,
                    record.at.0,
                    taker,
                    record.left_resets.map(|t| t.0),
                    kind,
                    record.program,
                    left_ceiling
                ],
            )?;
            if record.what == AccountAct::Removed {
                account_ceilings::removed(db, &record.name)?;
            }
            Ok(())
        })
    }

    fn account_ceilings(&self) -> Result<Vec<(CeilingAccountId, AccountCeiling)>, Fault> {
        account_ceilings::read(&self.db)
    }

    fn keep_account_ceiling(&mut self, ceiling: &AccountCeiling) -> Result<CeilingAccountId, Fault> {
        self.write(|db| account_ceilings::set(db, ceiling))
    }

    fn keep_ceiling_reading(
        &mut self,
        account: CeilingAccountId,
        window: &str,
        reading: &CeilingReading,
    ) -> Result<(), Fault> {
        self.write(|db| account_ceilings::remember(db, account, window, reading))
    }

    fn clear_account_ceiling(&mut self, account: &str, window: &str) -> Result<(), Fault> {
        self.write(|db| account_ceilings::clear(db, account, window))
    }

    fn retained_provider_limits(&self) -> Result<Vec<RetainedProviderLimits>, Fault> {
        account_ceilings::retained(&self.db)
    }

    fn keep_retained_provider_limits(
        &mut self,
        account: CeilingAccountId,
        refusals: Option<&ProviderRefusals>,
    ) -> Result<(), Fault> {
        self.write(|db| account_ceilings::keep_retained(db, account, refusals))
    }

    fn keep_account_readings(&mut self, readings: &[AccountReading]) -> Result<(), Fault> {
        self.write(|db| {
            readings
                .iter()
                .try_for_each(|reading| account_readings::keep(db, reading))
        })
    }

    fn account_readings(&self, from: work::Time) -> Result<Vec<AccountReading>, Fault> {
        account_readings::read(&self.db, from)
    }

    fn stops(&self) -> Result<Vec<StopRecord>, Fault> {
        let mut query = cached(&self.db, "SELECT what, time, works FROM stops ORDER BY n")?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u64>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut records = Vec::new();
        for row in rows {
            let (what, time, works) = row?;
            records.push(StopRecord {
                what: tables::from_name("stops", what)?,
                at: Time(time),
                works: tables::from_name("stops", works)?,
            });
        }
        Ok(records)
    }

    fn keep_stop(&mut self, record: &StopRecord) -> Result<(), Fault> {
        let what = tables::name("stops", &record.what)?;
        let works = tables::name("stops", &record.works)?;
        self.write(|db| {
            execute(
                db,
                "INSERT INTO stops (what, time, works) VALUES (?1, ?2, ?3)",
                rusqlite::params![what, record.at.0, works],
            )?;
            Ok(())
        })
    }

    fn has_work_observation(&self, work: WorkNumber, text: &str) -> Result<bool, Fault> {
        Ok(self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM observations WHERE engine_work = ?1 AND text = ?2)",
            rusqlite::params![work.0, text],
            |row| row.get(0),
        )?)
    }

    fn add_observation(&mut self, new: &NewObservation, at: Time) -> Result<u64, Fault> {
        self.write(|db| Observations::insert(db, new, at))
    }

    fn change_observations(
        &mut self,
        why: &str,
        changes: &[(u64, ObservationChange)],
        at: Time,
    ) -> Result<Result<Vec<bool>, Vec<NotMade>>, Fault> {
        self.write(|db| Observations::alter(db, why, changes, at))
    }

    fn add_slow_step_observation(&mut self, new: &NewObservation, at: Time, said: &SlowStep) -> Result<u64, Fault> {
        self.write(|db| Observations::insert_saying(db, new, at, said))
    }

    fn add_unfinished_update_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        unfinished: &UnfinishedUpdate,
    ) -> Result<Option<u64>, Fault> {
        self.write(|db| Observations::insert_unfinished(db, new, at, unfinished))
    }

    fn add_behind_checkout_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        behind: &BehindCheckout,
    ) -> Result<Option<u64>, Fault> {
        self.write(|db| Observations::insert_behind(db, new, at, behind))
    }

    fn slow_steps_said(&self) -> Result<BTreeMap<SlowStep, SlowStepSaid>, Fault> {
        Observations::said_slow(&self.db)
    }

    fn add_loop_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        work: WorkNumber,
        line: &str,
        session: u32,
    ) -> Result<Option<u64>, Fault> {
        self.write(|db| Observations::insert_looping(db, new, at, work, (line, session)))
    }

    fn add_load_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        machine: &str,
        kind: &str,
    ) -> Result<Option<u64>, Fault> {
        self.write(|db| Observations::insert_loading(db, new, at, machine, kind))
    }

    fn add_fast_request_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        key: &FastRequestKey,
        kept: &FastRequestKept,
    ) -> Result<u64, Fault> {
        self.write(|db| Observations::insert_fast_requests(db, new, at, key, kept))
    }

    fn fast_request_said(&self, key: &FastRequestKey) -> Result<Option<FastRequestSaid>, Fault> {
        Observations::said_of_fast(&self.db, key)
    }

    fn add_machine_fault_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        key: &MachineFaultKey,
        failed_at: u64,
    ) -> Result<Option<u64>, Fault> {
        self.write(|db| Observations::insert_machine_fault(db, new, at, key, failed_at))
    }

    fn add_unreadable_runners_observation(
        &mut self,
        new: &NewObservation,
        at: Time,
        machine: &str,
        layers: &[RunnerLayer],
    ) -> Result<Option<u64>, Fault> {
        self.write(|db| Observations::insert_unread_runners(db, new, at, machine, layers))
    }

    fn unhandled_machine_faults(&self) -> Result<Vec<(MachineFaultKey, u64)>, Fault> {
        Observations::unhandled_machine_faults(&self.db)
    }

    fn handled_machine_faults(&self) -> Result<Vec<(MachineFaultKey, u64)>, Fault> {
        Observations::handled_machine_faults(&self.db)
    }

    fn machine_holds(&self) -> Result<Vec<MachineHold>, Fault> {
        let mut query = cached(
            &self.db,
            "SELECT work, asking, measure, again, machine, asked, began, ended, cores, how, unseen, disturbed, \
                    NULLIF(slice, -1), visit, runner_checks_complete FROM machine_holds \
             ORDER BY asked, machine, work, asking, measure, again, slice, visit",
        )?;
        read_machine_holds(&mut query, [])
    }

    fn machine_holds_for(&self, work: WorkNumber, asking: &str) -> Result<Vec<MachineHold>, Fault> {
        let mut query = cached(
            &self.db,
            "SELECT work, asking, measure, again, machine, asked, began, ended, cores, how, unseen, disturbed, \
                    NULLIF(slice, -1), visit, runner_checks_complete FROM machine_holds \
             WHERE work = ?1 AND asking = ?2 \
             ORDER BY asked, machine, measure, again, slice, visit",
        )?;
        read_machine_holds(&mut query, rusqlite::params![work.0, asking])
    }

    fn keep_machine_hold(&mut self, hold: &MachineHold) -> Result<(), Fault> {
        self.write(|db| {
            execute(
                db,
                "INSERT INTO machine_holds \
                 (work, asking, measure, again, machine, asked, began, ended, cores, how, unseen, disturbed, slice, visit, \
                  runner_checks_complete) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, COALESCE(?13, -1), ?14, ?15) ON CONFLICT DO NOTHING",
                rusqlite::params![
                    hold.work.0,
                    hold.asking,
                    hold.measure,
                    hold.again,
                    hold.machine,
                    hold.asked.0,
                    hold.began.map(|began| began.0),
                    hold.ended.0,
                    hold.cores,
                    hold.how.as_str(),
                    hold.unseen,
                    hold.disturbed,
                    hold.slice,
                    hold.visit,
                    hold.runner_checks_complete
                ],
            )?;
            Ok(())
        })
    }

    fn keep_turn_taken(&mut self, turn: &TurnTaken) -> Result<(), Fault> {
        self.write(|db| {
            execute(
                db,
                "INSERT INTO turns_taken (work, asking, measure, again, machine, asked, began, cores, slice, visit) \
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, COALESCE(?9, -1), ?10 WHERE NOT EXISTS ( \
                    SELECT 1 FROM turns_taken t WHERE t.work = ?1 AND t.asking = ?2 AND t.measure = ?3 \
                    AND t.again = ?4 AND t.asked = ?6 AND t.slice = COALESCE(?9, -1) AND t.visit = ?10)",
                rusqlite::params![
                    turn.work.0,
                    turn.asking,
                    turn.measure,
                    turn.again,
                    turn.machine,
                    turn.asked.0,
                    turn.began.0,
                    turn.cores,
                    turn.slice,
                    turn.visit
                ],
            )?;
            Ok(())
        })
    }

    fn turns_without_end(&self, work: WorkNumber, asking: &str) -> Result<Vec<TurnTaken>, Fault> {
        let mut query = cached(
            &self.db,
            "SELECT t.measure, t.again, t.machine, t.asked, t.began, t.cores, NULLIF(t.slice, -1), t.visit FROM turns_taken t \
             WHERE t.work = ?1 AND t.asking = ?2 AND NOT EXISTS (SELECT 1 FROM machine_holds h WHERE h.work = t.work \
             AND h.asking = t.asking AND h.measure = t.measure AND h.again = t.again AND h.asked = t.asked \
             AND h.slice = t.slice AND h.visit = t.visit) ORDER BY t.asked, t.measure, t.again, t.slice, t.visit",
        )?;
        let rows = query.query_map(rusqlite::params![work.0, asking], |row| {
            Ok(TurnTaken {
                work,
                asking: asking.to_string(),
                measure: row.get(0)?,
                again: row.get(1)?,
                machine: row.get(2)?,
                asked: Time(row.get(3)?),
                began: Time(row.get(4)?),
                cores: row.get(5)?,
                slice: row.get(6)?,
                visit: row.get(7)?,
            })
        })?;
        let mut turns = Vec::new();
        for row in rows {
            turns.push(row?);
        }
        Ok(turns)
    }

    fn keep_pull_closing(&mut self, closing: &PullClosing) -> Result<(), Fault> {
        self.write(|db| {
            let progress = (!closing.progress.is_empty())
                .then(|| serde_json::to_string(&closing.progress))
                .transpose()
                .map_err(|err| Fault::Value {
                    table: "pull_closings",
                    message: err.to_string(),
                })?;
            execute(
                db,
                "INSERT INTO pull_closings (work, call, project, made, at, progress) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    closing.work.0,
                    closing.call.0,
                    closing.project,
                    closing.made,
                    closing.at.0,
                    progress
                ],
            )?;
            for (n, close) in (1u64..).zip(&closing.closes) {
                execute(
                    db,
                    "INSERT INTO pull_closes (work, call, n, pull, said) VALUES (?1, ?2, ?3, ?4, ?5)",
                    rusqlite::params![closing.work.0, closing.call.0, n, close.pull, close.said],
                )?;
            }
            Ok(())
        })
    }

    fn keep_batch_outcome(&mut self, work: WorkNumber, call: HaltId, outcome: &BatchOutcome) -> Result<(), Fault> {
        self.write(|db| {
            execute(
                db,
                BATCH_KEPT,
                rusqlite::params![work.0, call.0, i64::from(outcome.made)],
            )?;
            for (n, item) in (1u64..).zip(&outcome.adds) {
                execute(db, ADD_KEPT, rusqlite::params![work.0, call.0, n, item.0])?;
            }
            Ok(())
        })
    }

    fn batch_outcomes(&self, work: WorkNumber, calls: &[HaltId]) -> Result<BTreeMap<HaltId, BatchOutcome>, Fault> {
        let mut outcomes = BTreeMap::new();
        for call in calls {
            let made: Option<i64> = cached(&self.db, BATCH_MADE)?
                .query_row(rusqlite::params![work.0, call.0], |row| row.get(0))
                .optional()?;
            let Some(made) = made else {
                continue;
            };
            let mut query = cached(&self.db, BATCH_ADDS)?;
            let rows = query.query_map(rusqlite::params![work.0, call.0], |row| Ok(ItemNumber(row.get(0)?)))?;
            let adds = rows.collect::<Result<Vec<_>, _>>()?;
            outcomes.insert(*call, BatchOutcome { made: made == 1, adds });
        }
        Ok(outcomes)
    }

    fn project_notice(&self, project: &str) -> Result<Option<ProjectNotice>, Fault> {
        let notice = cached(
            &self.db,
            "SELECT revision, text FROM project_notices WHERE project = ?1 ORDER BY revision DESC LIMIT 1",
        )?
        .query_row([project], |row| {
            Ok(ProjectNotice {
                revision: row.get(0)?,
                text: row.get(1)?,
            })
        })
        .optional()?;
        Ok(notice)
    }

    fn keep_project_notice(&mut self, by: &Actor, why: &str, at: Time, notice: &ProjectNotice) -> Result<(), Fault> {
        let Actor::Architect { project, .. } = by else {
            return Err(Fault::Value {
                table: "project_notices",
                message: "only a project's architect can change its notice".to_string(),
            });
        };
        self.write(|db| {
            execute(
                db,
                "INSERT INTO project_notices (project, revision, text, at, actor, why) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    project,
                    notice.revision,
                    notice.text,
                    at.0,
                    tables::json("project_notices", by)?,
                    why
                ],
            )?;
            Ok(())
        })
    }

    fn keep_overseer_request(&mut self, by: &Actor, words: &str, at: Time) -> Result<(), Fault> {
        self.write(|db| overseer_messages::keep_request(db, by, words, at))
    }

    fn keep_overseer_words(
        &mut self,
        said: (&str, &Actor),
        after: u64,
        words: &str,
        at: Time,
    ) -> Result<Result<u64, PastLatest>, Fault> {
        self.write(|db| overseer_messages::keep_words(db, said, after, words, at))
    }

    fn pull_closings(&self) -> Result<Vec<PullClosing>, Fault> {
        let mut closings = {
            let mut query = cached(
                &self.db,
                "SELECT c.work, c.call, c.project, c.made, c.at, c.progress FROM pull_closings c \
                 WHERE NOT EXISTS (SELECT 1 FROM done d WHERE d.work = c.work AND d.halt = c.call) \
                 ORDER BY c.at, c.work, c.call",
            )?;
            let rows = query.query_map([], |row| {
                Ok((
                    PullClosing {
                        work: WorkNumber(row.get(0)?),
                        call: HaltId(row.get(1)?),
                        project: row.get(2)?,
                        made: row.get(3)?,
                        closes: Vec::new(),
                        at: Time(row.get(4)?),
                        progress: Vec::new(),
                    },
                    row.get::<_, Option<String>>(5)?,
                ))
            })?;
            let mut closings = Vec::new();
            for row in rows {
                let (mut closing, progress) = row?;
                if let Some(progress) = progress {
                    closing.progress = serde_json::from_str(&progress).map_err(|err| Fault::Value {
                        table: "pull_closings",
                        message: err.to_string(),
                    })?;
                }
                closings.push(closing);
            }
            closings
        };
        for closing in &mut closings {
            let mut query = cached(
                &self.db,
                "SELECT pull, said FROM pull_closes WHERE work = ?1 AND call = ?2 ORDER BY n",
            )?;
            let rows = query.query_map(rusqlite::params![closing.work.0, closing.call.0], |row| {
                Ok(PullClose {
                    pull: row.get(0)?,
                    said: row.get(1)?,
                })
            })?;
            closing.closes = rows.collect::<Result<Vec<_>, _>>()?;
        }
        Ok(closings)
    }

    fn engine_observations(&self) -> Result<Vec<Observation>, Fault> {
        Observations::read_kept(&self.db, true, &crate::Selection::everything()).map(|listing| listing.shown)
    }

    fn open_engine_observations(&self) -> Result<Vec<Observation>, Fault> {
        // A selection left as it is made gives the open ones.
        Observations::read_kept(&self.db, true, &Selection::default()).map(|listing| listing.shown)
    }

    fn observations_place(&self) -> Result<(u64, u64), Fault> {
        const PLACE: &str = "SELECT (SELECT coalesce(max(rowid), 0) FROM observations), \
                             (SELECT coalesce(max(rowid), 0) FROM observation_changes)";
        let mut statement = self.db.prepare_cached(PLACE)?;
        Ok(statement.query_row([], |row| Ok((row.get(0)?, row.get(1)?)))?)
    }

    fn observations(&self, selection: &Selection) -> Result<Listing, Fault> {
        Observations::read_kept(&self.db, false, selection)
    }

    fn talk_texts(&self, item: ItemNumber) -> Result<Vec<(u64, String)>, Fault> {
        let mut query = cached(&self.db, "SELECT n, text FROM item_talk WHERE item = ?1 ORDER BY n")?;
        let rows = query.query_map([item.0], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn message_page(&self, project: &str, start: MessageCursor, filter: &MessageFilter) -> Result<MessagePage, Fault> {
        talks::message_page(&self.db, project, start, filter)
    }

    fn slots_set(&self) -> Result<Vec<SlotsRecord>, Fault> {
        let mut query = cached(&self.db, "SELECT project, slots, time FROM slots_set ORDER BY n")?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, usize>(1)?,
                row.get::<_, u64>(2)?,
            ))
        })?;
        let mut records = Vec::new();
        for row in rows {
            let (project, slots, time) = row?;
            records.push(SlotsRecord {
                project,
                slots,
                at: Time(time),
            });
        }
        Ok(records)
    }

    fn keep_slots(&mut self, record: &SlotsRecord) -> Result<(), Fault> {
        self.write(|db| {
            execute(
                db,
                "INSERT INTO slots_set (project, slots, time) VALUES (?1, ?2, ?3)",
                rusqlite::params![record.project, record.slots, record.at.0],
            )?;
            Ok(())
        })
    }

    fn scope_since_cleared(&self) -> Result<Vec<ScopeRecord>, Fault> {
        let mut query = cached(
            &self.db,
            "SELECT item, open, time, by FROM run_scope \
             WHERE n >= coalesce((SELECT max(n) FROM run_scope WHERE item IS NULL), 0) ORDER BY n",
        )?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, Option<u64>>(0)?,
                row.get::<_, bool>(1)?,
                row.get::<_, u64>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        let mut records = Vec::new();
        for row in rows {
            let (item, open, time, by) = row?;
            let by = by
                .map(|by| {
                    serde_json::from_str(&by).map_err(|e| Fault::Value {
                        table: "run_scope",
                        message: e.to_string(),
                    })
                })
                .transpose()?;
            records.push(ScopeRecord {
                item: item.map(ItemNumber),
                open,
                at: Time(time),
                by,
            });
        }
        Ok(records)
    }

    fn keep_scope(&mut self, record: &ScopeRecord) -> Result<(), Fault> {
        let by = record
            .by
            .as_ref()
            .map(|by| {
                serde_json::to_string(by).map_err(|e| Fault::Value {
                    table: "run_scope",
                    message: e.to_string(),
                })
            })
            .transpose()?;
        self.write(|db| {
            execute(
                db,
                "INSERT INTO run_scope (time, item, open, by) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![record.at.0, record.item.map(|item| item.0), record.open, by],
            )?;
            Ok(())
        })
    }

    fn keep_launch(&mut self, record: &LaunchRecord) -> Result<LaunchId, Fault> {
        self.write(|db| launches::keep(db, record))
    }

    fn keep_settings_applied(&mut self, record: &AppliedRecord) -> Result<u64, Fault> {
        self.write(|db| launches::keep_applied(db, record))
    }

    fn keep_launch_end(&mut self, end: &LaunchEnd) -> Result<(), Fault> {
        self.write(|db| launches::keep_end(db, end))
    }

    fn keep_sample(&mut self, sample: &Sample) -> Result<(), Fault> {
        self.write(|db| samples::keep(db, sample))
    }

    fn nightly_reads(&self) -> Result<Vec<NightlyRead>, Fault> {
        nightly::all(&self.db)
    }

    fn keep_declaration_reading(
        &mut self,
        read: &DeclarationReading,
        launch: LaunchId,
        at: Time,
        new: Option<&NewObservation>,
    ) -> Result<Option<u64>, Fault> {
        self.write(|db| declarations::keep(db, read, launch, at, new))
    }

    fn declaration_readings(&self, project: &str) -> Result<Vec<DeclarationRow>, Fault> {
        declarations::of_project(&self.db, project)
    }

    fn keep_nightly(&mut self, read: &NightlyRead) -> Result<(), Fault> {
        self.write(|db| nightly::keep(db, read))
    }

    fn keep_main_readings(&mut self, run: &MainReadings) -> Result<Vec<work::timed::Reading>, Fault> {
        self.write(|db| main_readings::keep(db, run))
    }

    fn main_readings(&self, commits: usize) -> Result<Vec<OfProject>, Fault> {
        main_readings::newest(&self.db, commits)
    }

    fn keep_nightly_list(&mut self, list: &NightlyList) -> Result<bool, Fault> {
        self.write(|db| nightly_lists::keep(db, list))
    }

    fn retired_pauses(&self) -> Result<Vec<RetiredPause>, Fault> {
        let mut query = cached(
            &self.db,
            "SELECT is_on, by, time FROM switches WHERE switch = ?1 ORDER BY n",
        )?;
        let rows = query.query_map([RETIRED_PAUSE], |row| {
            Ok((row.get::<_, bool>(0)?, row.get::<_, String>(1)?, row.get::<_, u64>(2)?))
        })?;
        let mut pauses = Vec::new();
        for row in rows {
            let (paused, pauser, time) = row?;
            pauses.push(RetiredPause {
                paused,
                by: tables::from_name("switches", pauser)?,
                at: Time(time),
            });
        }
        Ok(pauses)
    }
}
