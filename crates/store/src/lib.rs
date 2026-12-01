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
//! Every table is only inserted into (decision `tables-only-added-to`): a work is saved by inserting the entries it has
//! that the store does not hold yet, after checking that what the store holds is where the work begins. A work changed
//! where it may only be added to is a fault of the engine, and is refused rather than written over what was kept
//! (principle `nothing-passes-for-normal`). The schema is [`SCHEMA`], kept in SQLite. A database made with an earlier
//! version of it is brought to this one as it is opened, by the migrations of `db/migrations/`, each in its turn and
//! all of them in one transaction with the opening, so that a database is either opened at this version or left as it
//! was. Before that it is copied whole, so that a migration that goes wrong loses nothing ([`before_migration`]). A
//! migration that gives the rows kept before a value makes the table anew and carries each row across whole, with the
//! value, in a step of the store after its SQL.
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
//! - `observations`: what agents came across beyond their works, the observations each run kept as it finished, which
//!   are kept with the rest of the work and numbered as the installation's, and those an architect adds; each one's
//!   title, tags and later changes. They are read for the page, added to and changed through a connection of their own
//!   ([`Observations`]).
//! - `talks`: the talk between the owner and the architect in each item, a message at a time, with who said it and how
//!   far into the talk they had read, each message an entry of the item's work that is kept with the rest of it; read
//!   through a connection of their own ([`Talks`]).

mod backups;
pub mod before_migration;
mod flows;
mod items;
mod mains;
mod nightly;
mod observations;
pub mod repair;
mod tables;
mod talks;

use std::path::Path;

use decide::{BlockId, CallId, Pauser, RunId, Seq};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use work::{Time, Work};

pub use backups::{Backups, Failure, Kept, Records};
pub use flows::{KeptFlow, KeptOutline};
pub use items::{Change, Continues, First, Item, ItemChange, ItemNumber, TAG_CHARS, WorkHead, WorkNumber, tag_is_bad};
pub use mains::{Detour, Mains, detours, settled};
pub use nightly::{
    NightlyFound, NightlyJob, NightlyRead, NightlyRun, NightlyState, NightlyTest, NightlyTests, NightlyUnbuilt,
};
pub use observations::{
    FromRound, NewObservation, NotMade, Observation, ObservationChange, Observations, Refusal, TagCount,
};
pub use talks::{Message, Talk, TalkListed, TalkStanding, Talks, Unanswered, Who};

/// The name of the store's file in the data directory.
pub const FILE: &str = "store.sqlite";

/// The schema of the store, as SQL.
pub const SCHEMA: &str = include_str!("../../../db/schema.sql");

/// The version of [`SCHEMA`]. A database made with an earlier one is migrated to it as it is opened; one made with
/// any other is not opened.
pub const SCHEMA_VERSION: u32 = 50;

/// A step of the store after a migration's SQL.
type Step = fn(&Connection) -> Result<(), Fault>;

/// A migration: the SQL that brings a database one version further, replacing the version's one row last, and the step
/// of the store that runs after it, where it has one.
struct Migration {
    sql: &'static str,
    then: Option<Step>,
}

impl Migration {
    const fn sql(sql: &'static str) -> Self {
        Migration { sql, then: None }
    }
}

/// The migrations, in order: the first brings a database of version 1 of the schema to version 2, and each after it
/// one version further, replacing the version's one row last. Each file is named by the minute it was written and
/// what it does.
const MIGRATIONS: &[Migration] = &[
    Migration::sql(include_str!(
        "../../../db/migrations/202611101530-say-who-paused-a-work-and-why.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611102304-give-items-a-level.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611111400-say-when-a-work-let-go-of-what-it-held.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611111401-keep-the-owners-pause-of-everything.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611111600-record-the-sessions-of-lines-and-the-context-of-rounds.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611111830-keep-each-change-of-an-item-and-why-it-was-cancelled.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611112000-say-who-paused-everything.sql"
    )),
    Migration::sql(include_str!("../../../db/migrations/202611112100-record-backups.sql")),
    Migration::sql(include_str!(
        "../../../db/migrations/202611131500-keep-what-a-return-dealt-with-what-reached-a-round-and-what-filled-it.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611141600-keep-the-observations-the-returns-taken-carry.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611141700-give-items-a-project.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611141900-keep-the-questions-put-to-the-owner-and-the-answers.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611142000-say-why-each-change-of-an-item-was-made-tag-items-and-reopen-them.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611142100-keep-what-the-calls-of-a-round-came-to-and-the-pings-of-sessions.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611142300-keep-the-cell-an-entry-of-what-is-said-is-said-to.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611151200-say-what-a-finished-run-waits-for-from-outside.sql"
    )),
    Migration {
        sql: include_str!("../../../db/migrations/202611151600-say-whether-a-version-holds-anything.sql"),
        then: Some(tables::fill_empty),
    },
    Migration::sql(include_str!(
        "../../../db/migrations/202611171900-keep-the-pull-request-of-each-work.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611182200-keep-whether-the-sessions-of-works-that-wait-are-kept-warm.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611191200-keep-the-accounts-the-agents-run-under.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611211200-keep-the-versions-of-the-flows-works-run-on.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611221200-keep-when-a-round-was-told-to-hand-in-what-it-has.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611221500-keep-what-the-forks-of-rounds-cost.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611221600-record-who-took-an-account-and-keep-the-switch-that-moves-on.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611231000-let-an-item-continue-a-branch-or-pull-request.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611231230-keep-what-the-programs-run-for-works-left-running.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611231231-keep-the-engine-s-stops.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611231400-keep-the-observations-an-architect-adds-and-what-is-done-to-each.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611231500-keep-how-long-the-tests-and-jobs-of-each-run-took.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611231513-keep-how-much-of-what-was-sent-was-written-to-the-cache.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611231600-keep-what-a-pause-of-the-owner-waits-for.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611231620-keep-when-an-ended-work-held-its-project-s-turn.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611250900-keep-the-calls-the-host-could-not-carry-out-for-now.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611261200-keep-the-calls-whose-tests-the-fast-check-s-budget-kept-from-their-end.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611261300-say-where-a-cost-is-not-known.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611261400-keep-what-the-owner-read.sql"
    )),
    Migration {
        sql: include_str!("../../../db/migrations/202611261700-keep-the-main-dependency-of-each-item.sql"),
        then: Some(mains::mark),
    },
    Migration::sql(include_str!(
        "../../../db/migrations/202611261800-keep-the-slots-and-how-long-jobs-waited-for-a-runner.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611281000-keep-the-talk-between-the-owner-and-the-architect-in-each-item.sql"
    )),
    Migration {
        sql: include_str!(
            "../../../db/migrations/202611281200-keep-what-the-owner-follows-and-clears-in-place-of-what-the-owner-read.sql"
        ),
        then: Some(tables::follow_what_has_unread_replies),
    },
    Migration::sql(include_str!(
        "../../../db/migrations/202611281400-keep-what-merged-outside-the-engine.sql"
    )),
    Migration {
        sql: include_str!(
            "../../../db/migrations/202611281510-place-each-message-of-a-talk-in-the-order-of-its-items-work.sql"
        ),
        then: Some(tables::place_the_talks_messages),
    },
    Migration::sql(include_str!(
        "../../../db/migrations/202611281952-keep-the-program-of-each-try-and-the-session-it-said.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611291200-drop-the-table-of-what-the-owner-read-of-the-observations.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611291300-keep-the-switches-of-the-installation-in-one-table.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611292000-pause-all-is-a-pause-of-each-work.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611301130-keep-the-architects-remarks-on-the-questions-put-to-the-owner.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611301200-keep-which-work-the-engine-added-an-observation-for.sql"
    )),
    Migration::sql(include_str!(
        "../../../db/migrations/202611301400-keep-what-the-engine-read-of-the-nightly-workflows.sql"
    )),
];

// The migrations bring a database of every earlier version to this one.
const _: () = assert!(MIGRATIONS.len() as u32 + 1 == SCHEMA_VERSION);

/// A switch of the installation, which the store keeps as the rows of one table, each switch standing as its latest
/// row says. A switch added here is also added to the name check of the table `switches`, by a migration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// Whether the sessions of works that wait are kept warm.
    KeepWarm,
    /// Whether the engine may move to another account at the usage limit of the one in use.
    MovingOn,
}

/// The name the table `switches` keeps the retired switch under, whether every work is paused: the rows of it stay as
/// what was, and a row is written only to turn it off.
const RETIRED_PAUSE: &str = "everything_paused";

impl Switch {
    /// Every switch.
    pub const ALL: [Switch; 2] = [Switch::KeepWarm, Switch::MovingOn];

    /// The name the table `switches` keeps the switch under.
    pub fn name(self) -> &'static str {
        match self {
            Switch::KeepWarm => "keep_warm",
            Switch::MovingOn => "moving_on",
        }
    }

    /// How the switch stands where the store holds no row of it, as in a store that never kept one.
    fn default(self) -> bool {
        match self {
            Switch::KeepWarm => true,
            Switch::MovingOn => false,
        }
    }
}

/// A batch of pauses: a press of Pause all, or the engine's pause of the works going on as it started, at this time.
/// The pauses it wrote name its number in their records ([`decide::Pause::batch`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PauseBatch {
    pub n: u64,
    pub time: Time,
}

/// A pause of everything, which the installation kept before Pause all became a batch of pauses of the works, set or
/// lifted at this time by this pauser: what the store keeps of it, every one in order. Nothing sets it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetiredPause {
    pub paused: bool,
    pub by: Pauser,
    pub at: Time,
}

/// An account the agents' program may run under, added, removed or taken as the one the agents run under, by the name
/// the owner gave it, at this time: what the store keeps of it, every one in order. Its token is kept outside the
/// store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountRecord {
    pub name: String,
    pub what: AccountAct,
    pub at: Time,
    /// Who did it: the owner, or the engine, which only takes an account, at a usage limit.
    pub taker: AccountTaker,
    /// For an account the engine took, when the usage limit of the account it left resets, where that was said; none
    /// otherwise.
    pub left_resets: Option<Time>,
}

/// Who took an account as the one the agents run under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AccountTaker {
    Owner,
    Engine,
}

/// What was done to an account.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AccountAct {
    Added,
    Removed,
    /// Taken as the one the agents run under.
    Taken,
}

/// The engine asked to stop, or started again after a stop, at this time: what the store keeps of it, every one in
/// order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopRecord {
    pub what: StopAct,
    pub at: Time,
}

/// The slots were set to this number at this time: what the store keeps of it, every one in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotsRecord {
    pub slots: usize,
    pub at: Time,
}

/// What a stop of the engine came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StopAct {
    /// Asked to stop once what is under way has ended: from then no round of any work begins.
    Asked,
    /// Asked to stop at once, cutting off what is under way.
    Now,
    /// Started again after a stop, which no longer stands.
    Over,
}

/// The items and the works, kept in one SQLite database.
pub struct Store {
    db: Connection,
}

/// The database file opened for reading alone. The last process to close a database in write-ahead mode removes its log,
/// so that a file with no log beside it is open in no process and holds everything the database does: it is opened as
/// one that cannot change, which reads it with none of the files SQLite makes beside a database it reads in this mode.
/// With a log beside it a process has the database open, or ended without closing it, and the log holds what the file
/// does not yet: it is opened as any reader of a database in use is.
fn read_only(path: &Path) -> Result<Connection, Fault> {
    let mut log = path.as_os_str().to_owned();
    log.push("-wal");
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if Path::new(&log).exists() {
        return Ok(Connection::open_with_flags(path, flags)?);
    }
    let whole = std::path::absolute(path).map_err(|e| Fault::Database(format!("{}: {e}", path.display())))?;
    let named = whole
        .to_str()
        .ok_or_else(|| Fault::Database(format!("{}: the path is not text", path.display())))?;
    // The characters a URI sets apart its parts by are written as the URI says.
    let escaped = named.replace('%', "%25").replace('?', "%3f").replace('#', "%23");
    let uri = format!("file:{escaped}?immutable=1");
    Ok(Connection::open_with_flags(
        uri,
        flags | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )?)
}

/// Why the store did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The database failed, in its own words.
    Database(String),
    /// The database was made with another version of the schema than this code's; `found` is none where it has
    /// tables but no version at all.
    Schema { found: Option<u32>, expected: u32 },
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
    Call(CallId),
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
            Fault::Schema {
                found: Some(found),
                expected,
            } => write!(
                f,
                "the database was made with version {found} of the schema, and this program keeps version {expected}"
            ),
            Fault::Schema { found: None, expected } => write!(
                f,
                "the database has tables but no version of the schema, and this program keeps version {expected}"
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
                    Entry::Call(call) => format!("call {}", call.0),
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
        }
    }
}

impl From<rusqlite::Error> for Fault {
    fn from(e: rusqlite::Error) -> Self {
        Fault::Database(e.to_string())
    }
}

/// The store, as whatever drives the engine reaches it.
pub trait Storage {
    /// Adds an item as it is to be added, at its level, of its project, depending on items which must all be in the
    /// store already, of any project, and carrying its tags, together with the work done for it on the flow of this
    /// name and what is kept of that work from its start, and gives their numbers. The item, the work and what is kept
    /// of it are added in one transaction: all of them or none, with the main dependency of each item it depends on
    /// as the item leaves it ([`Storage::mains`]). Which version of the flow the work runs on is the work's first
    /// entry, a version the store keeps already.
    fn add(&mut self, item: &First, flow: &str, at: Time, first: &Work) -> Result<(ItemNumber, WorkNumber), Fault>;

    /// Keeps a version of a flow where it is not kept already, and each of its files where no version holds it.
    fn keep_flow(&mut self, kept: &KeptFlow) -> Result<(), Fault>;

    /// Every version of a flow kept, with its outline, in the order of their digests.
    fn outlines(&self) -> Result<Vec<KeptOutline>, Fault>;

    /// Keeps changes of items made together, at one time and for one reason, each after its item's earlier changes and
    /// in the order given, with what each of these works has that the store does not hold yet, in one transaction: all
    /// of it or none, with the main dependencies as they leave them ([`Storage::mains`]), each main one chosen among
    /// them taking the place of the one before in the order given. Each item, and any item one comes to depend on, must
    /// be in the store, and each work saved as [`Storage::save`] saves it. Whether the changes may be made is not the
    /// store's to judge.
    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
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

    /// Keeps what the work has that the store does not hold yet, in one transaction: each observation its runs kept is
    /// numbered then, as the installation's, and where it was cancelled or reopened, the main dependencies as that
    /// leaves them. What the store holds of it must be where the given work begins: where it holds an entry the work
    /// lacks or holds otherwise, nothing is kept and the fault says where. Saving a work the store holds whole keeps
    /// nothing.
    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), Fault>;

    /// Keeps a new batch of pauses at this time, and gives its number, one more than the latest's.
    fn keep_pause_batch(&mut self, at: Time) -> Result<u64, Fault>;

    /// Every batch of pauses, in the order of their numbers.
    fn pause_batches(&self) -> Result<Vec<PauseBatch>, Fault>;

    /// Every pause of everything the store kept before the batches, set or lifted, in the order they were kept; none in
    /// a store that never kept one, and none that was kept since the retired pause was turned off.
    fn retired_pauses(&self) -> Result<Vec<RetiredPause>, Fault>;

    /// Keeps that the retired pause of everything is turned off at this time, by the engine, as it turns the pause that
    /// stood into a batch of pauses of the works.
    fn end_retired_pause(&mut self, at: Time) -> Result<(), Fault>;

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

    /// Every account added, removed or taken, in the order they were kept; none in a store that never kept one.
    fn accounts(&self) -> Result<Vec<AccountRecord>, Fault>;

    /// Keeps that an account was added, removed or taken. Whether it may be is not the store's to judge.
    fn keep_account(&mut self, record: &AccountRecord) -> Result<(), Fault>;

    /// Every stop of the engine asked for, and every start after one, in the order they were kept; none in a store
    /// that never kept one.
    fn stops(&self) -> Result<Vec<StopRecord>, Fault>;

    /// Keeps that the engine was asked to stop, or started again after a stop.
    fn keep_stop(&mut self, record: &StopRecord) -> Result<(), Fault>;

    /// Adds an observation the engine makes, as [`Observations::add`] adds one, and gives its number.
    fn add_observation(&mut self, new: &NewObservation, at: Time) -> Result<u64, Fault>;

    /// Every observation the engine added, as [`Observations::all`] gives them: those not deleted, the newest first.
    /// Nothing but those is read.
    fn engine_observations(&self) -> Result<Vec<Observation>, Fault>;

    /// Every number the slots were set to, in the order they were kept; none in a store that never kept one.
    fn slots_set(&self) -> Result<Vec<SlotsRecord>, Fault>;

    /// Keeps that the slots were set to this number at this time.
    fn keep_slots(&mut self, record: &SlotsRecord) -> Result<(), Fault>;

    /// Every reading of a nightly workflow of a project that was kept, in the order they were kept; none in a store that
    /// never kept one.
    fn nightly_reads(&self) -> Result<Vec<NightlyRead>, Fault>;

    /// Keeps a reading of a nightly workflow of a project. Whether it differs from the one before it is not the store's
    /// to judge ([`NightlyRead::same_as`]).
    fn keep_nightly(&mut self, read: &NightlyRead) -> Result<(), Fault>;
}

impl Store {
    /// The latest row of a switch: whether it is on, who turned it so and when; none where it has no row.
    fn latest(&self, switch: Switch) -> Result<Option<(bool, Pauser, Time)>, Fault> {
        let latest = (self.db)
            .query_row(
                "SELECT is_on, by, time FROM switches WHERE switch = ?1 ORDER BY n DESC LIMIT 1",
                [switch.name()],
                |row| Ok((row.get::<_, bool>(0)?, row.get::<_, String>(1)?, row.get::<_, u64>(2)?)),
            )
            .optional()?;
        latest
            .map(|(on, by, time)| Ok((on, tables::from_name("switches", by)?, Time(time))))
            .transpose()
    }

    /// Keeps a switch as turned on or off by this person at this time.
    fn keep_switch(&mut self, switch: Switch, on: bool, by: Pauser, at: Time) -> Result<(), Fault> {
        (self.db).execute(
            "INSERT INTO switches (switch, is_on, by, time) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![switch.name(), on, tables::name("switches", &by)?, at.0],
        )?;
        Ok(())
    }

    /// Opens the database at this path, making it with the schema where it is new or empty, and migrating it where it
    /// was made with an earlier version of the schema; refuses one made with any other version. One that is to be
    /// migrated is copied whole first ([`before_migration`]), and is refused where the copy cannot be taken.
    pub fn open(path: impl AsRef<Path>) -> Result<Store, Fault> {
        let store = Store::start(Connection::open(path)?)?;
        // A write-ahead log, so that what reads the database is not held up by what writes it. It is set once the
        // database is known to be the store's, so that a file refused is left as it was.
        (store.db).pragma_update_and_check(None, "journal_mode", "wal", |row| row.get::<_, String>(0))?;
        Ok(store)
    }

    /// The accounts the store at this path keeps, in the order they were kept, read without changing the store: the file
    /// is opened for reading alone, so that it is neither made nor migrated, and one made with another version of the
    /// schema than this code's is refused, as a store opened to be written is, because the table of accounts of
    /// another version may not be this one's. No file is made beside it where no process has it open.
    pub fn read_accounts(path: impl AsRef<Path>) -> Result<Vec<AccountRecord>, Fault> {
        let db = read_only(path.as_ref())?;
        match version(&db)? {
            Some(SCHEMA_VERSION) => Store { db }.accounts(),
            found => Err(Fault::Schema {
                found,
                expected: SCHEMA_VERSION,
            }),
        }
    }

    /// A store kept in memory alone, for tests.
    pub fn in_memory() -> Result<Store, Fault> {
        Store::start(Connection::open_in_memory()?)
    }

    fn start(mut db: Connection) -> Result<Store, Fault> {
        db.pragma_update(None, "foreign_keys", "ON")?;
        // A database made with an earlier version is copied whole before it is migrated. SQLite takes no such copy
        // inside a transaction, so it is taken ahead of the one that migrates, which reads the version again.
        if let Some(earlier @ 1..SCHEMA_VERSION) = version(&db)? {
            before_migration::copy(&db, earlier)?;
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let objects: u64 = tx.query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0))?;
        if objects == 0 {
            tx.execute_batch(SCHEMA)?;
            tx.execute("INSERT INTO schema_version (version) VALUES (?1)", [SCHEMA_VERSION])?;
        } else {
            let found = version(&tx)?;
            match found {
                Some(SCHEMA_VERSION) => {}
                // Made with an earlier version: each migration from it on is run, in this transaction, each replacing
                // the version's one row with its own.
                Some(earlier @ 1..SCHEMA_VERSION) => {
                    migrate(&tx, earlier, SCHEMA_VERSION)?;
                }
                _ => {
                    return Err(Fault::Schema {
                        found,
                        expected: SCHEMA_VERSION,
                    });
                }
            }
        }
        tx.commit()?;
        Ok(Store { db })
    }
}

/// Brings a database of version `from` of the schema to version `to`, by the migrations between, each with its step.
/// A test makes a database of an earlier version by it.
pub fn migrate(db: &Connection, from: u32, to: u32) -> Result<(), Fault> {
    let between = (from as usize)
        .checked_sub(1)
        .zip((to as usize).checked_sub(1))
        .and_then(|(start, end)| MIGRATIONS.get(start..end))
        .ok_or_else(|| Fault::Database(format!("there are no migrations from version {from} to version {to}")))?;
    for migration in between {
        db.execute_batch(migration.sql)?;
        if let Some(then) = migration.then {
            then(db)?;
        }
    }
    Ok(())
}

/// The version of the schema a database says it was made with; none where it has no table of the version, as a new
/// one, or no row in it.
fn version(db: &Connection) -> Result<Option<u32>, Fault> {
    let has_version: bool = db.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'schema_version'",
        [],
        |row| row.get(0),
    )?;
    if !has_version {
        return Ok(None);
    }
    Ok(db
        .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
        .optional()?)
}

impl Storage for Store {
    fn add(&mut self, item: &First, flow: &str, at: Time, first: &Work) -> Result<(ItemNumber, WorkNumber), Fault> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let item = items::add_item(&tx, item, at)?;
        let work = items::add_work(&tx, item, flow, at)?;
        tables::save(&tx, work, first)?;
        mains::settle(&tx, Some(at), &[])?;
        tx.commit()?;
        Ok((item, work))
    }

    fn keep_flow(&mut self, kept: &KeptFlow) -> Result<(), Fault> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        flows::keep(&tx, kept)?;
        tx.commit()?;
        Ok(())
    }

    fn outlines(&self) -> Result<Vec<KeptOutline>, Fault> {
        flows::outlines(&self.db)
    }

    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
    ) -> Result<(), Fault> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        items::change(&tx, at, why, changes)?;
        for (work, given) in works {
            items::known(&tx, *work)?;
            tables::save(&tx, *work, given)?;
        }
        // Each main dependency chosen, by the item it is on and in the order given.
        let chosen: Vec<(ItemNumber, ItemNumber)> = (changes.iter())
            .filter_map(|(item, change)| match change {
                ItemChange::Main(on) => Some((*on, *item)),
                _ => None,
            })
            .collect();
        mains::settle(&tx, Some(at), &chosen)?;
        tx.commit()?;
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
        tables::load(&self.db, work)
    }

    /// Each call reads the whole of what the store holds of the work, to compare it with the given work.
    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), Fault> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        items::known(&tx, work)?;
        let ends = mains::ends(&tx, work)?;
        tables::save(&tx, work, given)?;
        // A cancel or a reopen may move a main dependency, at the time of the last thing that happened to the work;
        // nothing else a work keeps does.
        if mains::ends(&tx, work)? != ends {
            mains::settle(&tx, given.time_of(given.tick()), &[])?;
        }
        tx.commit()?;
        Ok(())
    }

    fn keep_pause_batch(&mut self, at: Time) -> Result<u64, Fault> {
        (self.db).execute("INSERT INTO pause_batches (time) VALUES (?1)", [at.0])?;
        Ok((self.db).last_insert_rowid() as u64)
    }

    fn pause_batches(&self) -> Result<Vec<PauseBatch>, Fault> {
        let mut query = (self.db).prepare("SELECT n, time FROM pause_batches ORDER BY n")?;
        let rows = query.query_map([], |row| Ok((row.get::<_, u64>(0)?, row.get::<_, u64>(1)?)))?;
        let mut batches = Vec::new();
        for row in rows {
            let (n, time) = row?;
            batches.push(PauseBatch { n, time: Time(time) });
        }
        Ok(batches)
    }

    fn end_retired_pause(&mut self, at: Time) -> Result<(), Fault> {
        (self.db).execute(
            "INSERT INTO switches (switch, is_on, by, time) VALUES (?1, 0, ?2, ?3)",
            rusqlite::params![RETIRED_PAUSE, tables::name("switches", &Pauser::Engine)?, at.0],
        )?;
        Ok(())
    }

    fn keeping_warm(&self) -> Result<bool, Fault> {
        Ok(self
            .latest(Switch::KeepWarm)?
            // default: a switch that was never switched stands at its documented default.
            .map_or(Switch::KeepWarm.default(), |(on, ..)| on))
    }

    fn keep_warm(&mut self, warm: bool, at: Time) -> Result<(), Fault> {
        self.keep_switch(Switch::KeepWarm, warm, Pauser::Owner, at)
    }

    fn moving_on(&self) -> Result<bool, Fault> {
        Ok(self
            .latest(Switch::MovingOn)?
            // default: a switch that was never switched stands at its documented default.
            .map_or(Switch::MovingOn.default(), |(on, ..)| on))
    }

    fn set_moving_on(&mut self, moving: bool, at: Time) -> Result<(), Fault> {
        self.keep_switch(Switch::MovingOn, moving, Pauser::Owner, at)
    }

    fn accounts(&self) -> Result<Vec<AccountRecord>, Fault> {
        let mut query = (self.db).prepare("SELECT name, what, time, taker, left_resets FROM accounts ORDER BY n")?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<u64>>(4)?,
            ))
        })?;
        let mut records = Vec::new();
        for row in rows {
            let (name, what, time, taker, left_resets) = row?;
            records.push(AccountRecord {
                name,
                what: tables::from_name("accounts", what)?,
                at: Time(time),
                taker: tables::from_name("accounts", taker)?,
                left_resets: left_resets.map(Time),
            });
        }
        Ok(records)
    }

    fn keep_account(&mut self, record: &AccountRecord) -> Result<(), Fault> {
        let what = tables::name("accounts", &record.what)?;
        let taker = tables::name("accounts", &record.taker)?;
        (self.db).execute(
            "INSERT INTO accounts (name, what, time, taker, left_resets) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![record.name, what, record.at.0, taker, record.left_resets.map(|t| t.0)],
        )?;
        Ok(())
    }

    fn stops(&self) -> Result<Vec<StopRecord>, Fault> {
        let mut query = (self.db).prepare("SELECT what, time FROM stops ORDER BY n")?;
        let rows = query.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?)))?;
        let mut records = Vec::new();
        for row in rows {
            let (what, time) = row?;
            records.push(StopRecord {
                what: tables::from_name("stops", what)?,
                at: Time(time),
            });
        }
        Ok(records)
    }

    fn keep_stop(&mut self, record: &StopRecord) -> Result<(), Fault> {
        let what = tables::name("stops", &record.what)?;
        (self.db).execute(
            "INSERT INTO stops (what, time) VALUES (?1, ?2)",
            rusqlite::params![what, record.at.0],
        )?;
        Ok(())
    }

    fn add_observation(&mut self, new: &NewObservation, at: Time) -> Result<u64, Fault> {
        Observations::insert(&mut self.db, new, at)
    }

    fn engine_observations(&self) -> Result<Vec<Observation>, Fault> {
        Observations::read_kept(&self.db, true)
    }

    fn slots_set(&self) -> Result<Vec<SlotsRecord>, Fault> {
        let mut query = (self.db).prepare("SELECT slots, time FROM slots_set ORDER BY n")?;
        let rows = query.query_map([], |row| Ok((row.get::<_, usize>(0)?, row.get::<_, u64>(1)?)))?;
        let mut records = Vec::new();
        for row in rows {
            let (slots, time) = row?;
            records.push(SlotsRecord { slots, at: Time(time) });
        }
        Ok(records)
    }

    fn keep_slots(&mut self, record: &SlotsRecord) -> Result<(), Fault> {
        (self.db).execute(
            "INSERT INTO slots_set (slots, time) VALUES (?1, ?2)",
            rusqlite::params![record.slots, record.at.0],
        )?;
        Ok(())
    }

    fn nightly_reads(&self) -> Result<Vec<NightlyRead>, Fault> {
        nightly::all(&self.db)
    }

    fn keep_nightly(&mut self, read: &NightlyRead) -> Result<(), Fault> {
        nightly::keep(&self.db, read)
    }

    fn retired_pauses(&self) -> Result<Vec<RetiredPause>, Fault> {
        let mut query = (self.db).prepare("SELECT is_on, by, time FROM switches WHERE switch = ?1 ORDER BY n")?;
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
