//! The installation's settings on the page: its file shown as it writes them, table by table, each key with its value,
//! beside what the engine runs with where that differs; and what the owner changes there written back into the file.
//! Each project's tables of the file are shown with the project, with whether its checkout is a git checkout that has its
//! main branch, and, where the engine holds the project because its declaration (`wf-agents.toml` on its main) cannot be
//! used, why: the page shows what the engine runs with.
//!
//! - `GET /api/v1/settings`: the file, and each project's checkout and why the engine holds it, if it does ([`SettingsPage`]).
//! - `POST /api/v1/settings`: the owner's change of keys ([`SettingsChange`]), written into the file and put in force in
//!   the engine at once, answered with what was changed in words and the projects the engine holds as it goes on with
//!   what was written ([`Saved`]); or, where it was written and the engine could not take it, saying so and why.
//! - `POST /api/v1/settings/models`: the owner has one agents' program asked which models it runs ([`ModelsAsked`]),
//!   answered with what it said ([`ProgramModels`]). The latest list of each program is kept in memory while the
//!   engine runs, and the page is given it with the file.
//! - `POST /api/v1/settings/restart`: the owner's restart ([`Restart`]): the engine stops as an install stops it, once
//!   the rounds under way have ended, for the system to start it again, with the owner's choice for the works going on
//!   kept with the stop; refused, and the engine not stopped, where the file as it stands would not start or would take
//!   away what works that have not ended use.
//! - `GET /api/v1/settings/accounts`: the accounts of every agents' program, each with the program it was added for,
//!   whether it is at its usage limit now and until when, and what the service last said of its usage; the one in use,
//!   every account taken in the last seven days, and, for each program an account may be added for, how a token to add
//!   is got or a login to add is made ([`AccountsPage`]). Reading spends nothing.
//! - `POST /api/v1/settings/accounts`: the owner adds, for the agents' program they name (with a token, or with a login
//!   directory signed in), takes or removes an account, marks one open to moves (the engine may take it at a usage
//!   limit) or closed to them, or lets the engine move to another account at a usage limit or does not
//!   ([`AccountAsked`]), through the engine's loop, answered with what came of it
//!   ([`AccountDone`]).
//! - `POST /api/v1/settings/accounts/look`: the owner opens the accounts: the engine looks under each whose usage it last
//!   heard of long enough ago, off the loop, and answers at once with the names it looks under ([`Looking`]); the
//!   accounts are said changed as each look ends (crate `driver`, module `usage`). The engine also looks under every
//!   account as it starts, with no look asked, since a reading kept may be old and says nothing of the time it was
//!   stopped.
//!
//! The owner changes on the page each key the engine's table of them names (`carry_base::settings::page_keys`, handed in as
//! [`Install::keys`], which the page holds no copy of): its shape and what the engine takes where the file leaves it
//! out. Each key of the table is listed, a key of a table the file leaves out as well, so
//! that the owner may give it, and a key may be left out of the file again. No key of the file names the program the
//! rounds run with: a round runs with the program of the account it runs under, so a program's table is written in the
//! file, from the sample, before an account is added for it. A project is added by writing its tables in one change.
//! What the file holds beyond the table's keys, as which levels and programs it names, and the keys the table names as the
//! file's alone, only the file changes. The
//! accounts the agents' programs run under are no key of the file: they are the engine's own state, which takes a
//! change at once, and taking one as the one in use changes the program the rounds run with. A value is checked here
//! only for its kind; what the engine refuses of it, the engine's own reading of the file refuses, and the page runs
//! that check, as the engine runs it as it starts ([`Install::start`]), on the file a change would make: one the engine
//! would not start with is not written, nor is one that would take away what works that have not ended use, or that a
//! project it goes on with cannot be used with. A change is written into the file with its comments and its layout
//! kept, only where the file it makes reads as settings, holds each value as asked, and has not changed since the page
//! read it; where the directory the file is in keeps it in git, the change is committed there, saying what changed, and
//! nothing is written onto a file whose changes are not committed. Once written, the settings are put in force in the
//! running engine ([`Install::apply`]): each use of them that begins from then on takes them, and what is under way
//! goes on with what it began with. Each key the engine runs at another value than the file gives, as the engine reads
//! the file, is shown with that value beside it: after a change that could not be put in force, and after the file was
//! edited by hand.
//!
//! The settings hold no secret: a token is given to the engine in a variable of its environment, which the file names.
//! An account's token is taken in once, as it is added, and kept outside the engine; no answer of these routes holds
//! it, nor do the words of a refusal, a body that cannot be read among them.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use service::Swap;
pub use service::{InUse, Judging};
use toml_edit::{DocumentMut, Item, Table as TomlTable, TableLike, Value};

use crate::interface::{fail, refused};

/// Reads a text as the installation's settings: every key's value, those the text leaves out at what the engine takes
/// for them, as JSON writes it; or why the text does not read, in words with the keys.
pub type ReadSettings = Box<dyn Fn(&str) -> Result<JsonValue, String> + Send + Sync>;

/// Runs git in a directory with the arguments given and gives what it printed and how it ended, or why it cannot be
/// started: how the engine runs git, which this crate does not hold.
pub type RunGit = Box<dyn Fn(&Path, &[&str]) -> std::io::Result<std::process::Output> + Send + Sync>;

/// Asks an agents' program, by its name and the command that starts it, which models it runs: when it answered, in
/// milliseconds since 1970, and the models; or why it did not say.
pub type AskModels = Box<
    dyn Fn(String, String) -> Pin<Box<dyn Future<Output = Result<(u64, Vec<program::Model>), String>> + Send>>
        + Send
        + Sync,
>;

/// What the route is told of the installation's settings.
pub struct Install {
    /// The settings' file.
    pub file: PathBuf,
    /// How a text is read as settings, as the engine reads it.
    pub read: ReadSettings,
    /// The settings the engine runs with, as JSON: replaced whole as settings are put in force while the engine runs.
    pub running: Arc<Swap<JsonValue>>,
    /// Why the engine holds each project it holds, by the project's name, as the engine has it now: it reads a
    /// declaration as it starts and again as main moves, and holds a project whose declaration it cannot use.
    pub declarations: ShownDeclarations,
    /// How git is run, as the engine runs its own, so that nothing the repository's configuration names is run.
    pub git: RunGit,
    /// The agents' programs the engine's binary registers, in the order of their names.
    pub programs: Vec<Registered>,
    /// The lines of the flows the engine runs whose rounds run above their item's level.
    pub raised: Vec<RaisedLine>,
    /// What the engine knows of each key of the file that the page may change.
    pub keys: Vec<KeyFacts>,
    /// What the engine would find wrong as it starts with a text as its settings, which projects it would hold, and
    /// what keeps it from putting them in force as it runs.
    pub start: StartCheck,
    /// Puts the settings of a text in force in the running engine: why not, in words, where it cannot.
    pub apply: Apply,
    /// Asks an agents' program which models it runs.
    pub ask_models: AskModels,
}

/// What the engine would find wrong as it starts on a text as its settings: its own check of them, the flows and the
/// declarations as the running engine holds them, judged with what the running engine has under way ([`Judging`]).
pub type StartCheck = Box<dyn Fn(&str, &Judging) -> StartReading + Send + Sync>;

/// Puts the settings of a text in force in the running engine, through its loop, off the threads that serve the pages.
pub type Apply = Box<dyn Fn(String) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send + Sync>;

/// What the engine finds as it starts on settings, and as it puts them in force: what it would refuse, the projects it
/// would hold, each with why, and what keeps it from taking them while it runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartReading {
    /// What would keep the engine from starting.
    pub faults: Vec<String>,
    /// The projects the engine would hold as it starts, each with why.
    pub held: Vec<String>,
    /// What the settings take away from works that have not ended, in words, with those works; none where they take
    /// nothing from any. The engine that starts on them does not refuse for it, and the engine that is running does.
    pub taken: Option<String>,
    /// Why a project the running engine goes on with cannot be used with the settings, each said with the project's key.
    pub unusable: Vec<String>,
}

/// What the engine knows of a key the page may change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyFacts {
    /// Its tables and itself, `_` for a name the file gives (a project's, a program's, a level's, a model's).
    pub path: Vec<String>,
    pub change: Change,
    pub default: Fallback,
    /// The least a count may be; none where it has no least of the engine's.
    pub least: Option<u64>,
    /// The key whose value this key's is no more than; none where it has no such key.
    pub at_most: Option<String>,
    /// For each `_` of the path, in order, where its names also come from besides those the file gives; none for a `_`
    /// that stands for the file's names alone.
    pub listed: Vec<Option<Listed>>,
}

/// Where the names a `_` of a key's path stands for come from besides those the file gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    /// The agents' programs the engine's binary registers, whether or not the file has a table of them.
    Programs,
    /// The levels the file names.
    Levels,
}

/// What the engine takes for a key the file leaves out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Fallback {
    /// This value, as TOML writes it.
    Value { value: String },
    /// None: leaving the key out is a state of its own, such as no budget or the top level.
    Unset,
    /// The engine refuses the file where the key is left out.
    Required,
}

impl Fallback {
    /// The value the engine takes, as JSON writes it, written as TOML writes it.
    pub fn of(value: &JsonValue) -> Fallback {
        match toml_text(value) {
            Some(value) => Fallback::Value { value },
            None => Fallback::Unset,
        }
    }
}

/// What the engine's binary says of an agents' program it registers, which the page asks of it and holds no copy of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registered {
    pub name: String,
    /// Whether the program reports no cost of its rounds, so that the file gives the prices of each of its levels'
    /// models.
    pub priced: bool,
    /// The least and the most tokens the program takes as the context at which it compacts a session.
    pub compact_range: (u64, u64),
    /// Whether the program has accounts that are a login, besides those that are a token.
    pub logins: bool,
    /// How many minutes the program's service keeps a session in its prompt cache; none for a program that keeps none.
    /// A session is kept warm for fewer minutes than this.
    pub cache_minutes: Option<u64>,
}

/// A line of a flow whose rounds run above their item's level.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaisedLine {
    /// The line's name, as the flow's files write it.
    pub line: String,
    /// How many levels above its item's its rounds run at, as the line's file writes it (`levels_above`). Holding it
    /// down to the highest level rounds may run at is the page's, from the settings it shows.
    pub above: u32,
}

/// Why the engine holds each project whose declaration it cannot use, by the project's name, as it has it when the page
/// asks: a project it goes on with has none.
pub type ShownDeclarations = Box<dyn Fn() -> BTreeMap<String, String> + Send + Sync>;

/// The file as it writes the settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPage {
    /// The settings' file.
    pub file: String,
    /// The file's text as it was read, by a digest of it: a change is made against it.
    pub base: String,
    /// Why the file as it is now does not read as settings; none where it does.
    pub unreadable: Option<String>,
    /// The file's tables in the order it writes them, the keys of its own first where it has any; then the tables it
    /// leaves out of which the engine runs with values. A project's tables are its own ([`ProjectSettings`]).
    pub tables: Vec<SettingsTable>,
    /// The names of the levels the file gives, lowest first as the engine orders its levels, for the highest level an
    /// item may be at and the highest one round may run at.
    pub levels: Vec<String>,
    /// The lines of the flows whose rounds run above their item's level, each with how many levels above, the lines in
    /// the order the flows list them.
    #[serde(default)]
    pub raised_lines: Vec<RaisedLine>,
    /// The agents' programs the engine's binary registers, each with what the page says of the keys of its table: the
    /// context its sessions may be compacted at, and whether it reports no cost of its rounds.
    pub programs: Vec<Registered>,
    /// The reasoning efforts a round may run at, the least first.
    pub efforts: Vec<String>,
    /// What each agents' program asked since the engine started said of the models it runs.
    pub models: Vec<ProgramModels>,
    /// How the directory the file is in keeps it in git; none where it does not.
    pub git: Option<Kept>,
    /// The projects, in the order of their first tables among the file's: those the file names, then those the engine
    /// runs that it leaves out.
    pub projects: Vec<ProjectSettings>,
}

/// The owner's asking of an agents' program which models it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelsAsked {
    /// The program, by its name.
    pub program: String,
}

/// The models an agents' program said it runs, as it was last asked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramModels {
    /// The program, by its name.
    pub program: String,
    /// The models of its latest answer, in its own order; none where it has not answered.
    pub models: Vec<program::Model>,
    /// When it gave them, in milliseconds since 1970; none where it has not answered.
    pub said_at: Option<u64>,
    /// Why the latest asking gave no list, where it gave none: `models` are then those of the answer before it.
    pub failed: Option<String>,
}

/// A project's settings: what the installation's file holds of it, and what the engine says of its checkout and of its
/// declaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSettings {
    /// Its name, as the file names its table.
    pub name: String,
    /// Its tables of the file, `[projects.<name>]` and those under it, as the file's others are shown.
    pub tables: Vec<SettingsTable>,
    /// Whether the checkout the file gives is a git checkout that has the main branch it gives; none where the file
    /// gives no checkout or no main branch of the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkout: Option<Checkout>,
    /// Why the engine holds the project, whose works pause, in the engine's words; none where it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
}

/// What git says of a project's checkout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkout {
    /// Whether the directory is a git checkout that has the main branch.
    pub found: bool,
    /// Where it is not found, why, in git's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// A table of the settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsTable {
    /// Its name as its header writes it; empty for the keys before the first header.
    pub name: String,
    /// Whether the file leaves it out.
    pub left_out: bool,
    pub keys: Vec<SettingsKey>,
}

/// A key of a table, as the file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsKey {
    /// The key within its table.
    pub key: String,
    /// Its value as the file writes it; none where the file leaves it out.
    pub written: Option<String>,
    /// The value the engine runs with, where it is not the one written: the engine read the file as it started, and
    /// takes a value of its own for a key left out. None where it is the one written.
    pub running: Option<String>,
    /// What the page may change it to; none where only the file changes it.
    pub change: Option<Change>,
    /// What the engine takes where the file leaves it out; none where it refuses a file that leaves it out, or where
    /// the page does not change it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Fallback>,
    /// The least a count may be, as the engine's reading of the file takes it; none where the engine names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub least: Option<u64>,
    /// The key whose value this key's may not pass, by its path as the page names it; none where the engine names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_most: Option<String>,
}

/// What the page may change a key to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Change {
    /// A name, on one line.
    Name,
    /// A whole number.
    Count,
    /// One of the levels.
    Level,
    /// A number of dollars a million tokens, none below nothing.
    Price,
    /// A number of dollars, none below nothing.
    Dollars,
    /// One of the projects the file names.
    Project,
    /// A list of names, each on one line.
    Names,
    /// One of the reasoning efforts a round may run at.
    Effort,
}

/// How git keeps the file: whether its changes are all committed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub committed: bool,
}

/// The owner's change: each key, its tables and itself joined by dots, with its new value, against the file as it was
/// read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsChange {
    pub base: String,
    pub set: Vec<SetKey>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetKey {
    pub key: String,
    pub value: JsonValue,
}

/// What was changed, in words, and whether it was committed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub said: String,
    pub committed: bool,
    /// The projects the engine would hold, as it starts on what was written, each with why; none where it would hold
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<String>,
    /// Why the engine could not put what was written in force, where it could not: the file is written all the same, and
    /// the page shows what the engine still runs with beside it. None where the engine runs with what the file gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_in_force: Option<String>,
}

/// What the owner asks of a restart: what the works going on do when the engine starts again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Restart {
    pub works: store::OnRestart,
}

/// The accounts of every agents' program, as the engine holds them, with what the page says beside them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountsPage {
    /// The time now, by the engine's clock.
    pub now: u64,
    /// The accounts added and not removed, of every program, in the order they were added.
    pub accounts: Vec<Account>,
    /// The account the agents run under, by its name; none where none is in use, and no agent's round runs. Its program
    /// is the one the rounds run with.
    pub in_use: Option<String>,
    /// Whether the owner has let the engine move to another account at the usage limit of the one in use.
    pub moving_on: bool,
    /// The latest switchings of that, the newest first, at most [`SWITCHINGS`].
    #[serde(default)]
    pub moving_on_changes: Vec<Switching>,
    /// Whether it was switched before the oldest of those too.
    #[serde(default)]
    pub moving_on_older: bool,
    /// Every account taken in the last [`MOVES_SPAN_MS`], by the owner or by the engine at a usage limit, newest first.
    pub moves: Vec<AccountMove>,
    /// The agents' programs an account may be added for, in the order of their names, each with what it says of its
    /// accounts.
    pub programs: Vec<AccountProgramPage>,
    /// Why no account can be added now, as where what keeps the tokens is missing; none where one can.
    pub closed: Option<String>,
}

/// What an agents' program says of the accounts added for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountProgramPage {
    pub name: String,
    /// How the owner gets a token to add, as the program says it, each command in it between backticks.
    pub adding: String,
    /// The command that signs the program in in the login directory of an account, with `{name}` where the account's
    /// name goes; none where it has no accounts of that kind.
    pub login: Option<String>,
    /// Whether the program says the usage of an account added with a token: the page says so, and not that none is
    /// seen, where it never does.
    pub usage_by_token: bool,
    /// Whether the program says the usage of an account added with a login directory.
    pub usage_by_login: bool,
}

/// How far back the accounts show the accounts taken: seven days, the span the owner reads the agents' week by (judgment).
pub const MOVES_SPAN_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Who took an account as the one the agents run under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountMoveBy {
    Owner,
    Engine,
}

/// A change of the account the agents run under: at this time the account `to` was taken, which the agents ran under in
/// place of the account `from` (none where none was in use), by the owner or by the engine at a usage limit; where the
/// engine took it, `left_resets` is when the usage limit of the account it left resets, where it was said and was still
/// to come.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountMove {
    pub at: u64,
    pub from: Option<String>,
    pub to: String,
    pub by: AccountMoveBy,
    pub left_resets: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_ceiling: Option<store::CeilingReason>,
}

/// The most switchings of a switch given.
const SWITCHINGS: usize = 5;

/// A switch turned on or off, by the owner or by the engine, at this time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Switching {
    pub on: bool,
    pub by: AccountMoveBy,
    pub at: u64,
}

/// An account added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub name: String,
    /// The agents' program the owner added it for, by its name.
    pub program: String,
    /// When it was added.
    pub added: u64,
    /// Whether its credential is a login directory, which the program renews the sign-in of itself, and not a token.
    pub login: bool,
    /// Whether the account is open to moves: the engine may take it at a usage limit, which the owner may take away
    /// from it and give it again. An account added is open.
    pub open_to_moves: bool,
    /// Until when its token lasts: the life the agents' program gives a token, from when it was added; none where a
    /// token has no end, and for an account of a login directory.
    pub lasts: Option<u64>,
    /// Whether the account is at its usage limit now, by what the service last said of it and the limit the engine's
    /// rounds met, and until when; none where it is not ([`driver::usage::limited`]).
    pub limited: Option<AccountLimited>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ceilings: Vec<AccountCeiling>,
    /// What the agents' service last said of its usage.
    pub usage: AccountUsage,
}

/// What the agents' service last said of an account's usage: each window it named, and when the engine took that
/// reading; whether a look under it is under way, and when the latest look under it ended; and why the latest look under
/// it failed, where it did, and whether that was the program that could not run under the account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountUsage {
    pub windows: Vec<UsageWindow>,
    /// When the engine took the reading the windows are of, in milliseconds since 1970: none where it named no window,
    /// as where nothing was said or the account was refused with none named. It is the time the engine took it, not the
    /// time the service said it, and a report of the same usage again moves it, within the spacing the pages are told in
    /// ([`driver::LOOK_AFTER_MS`]).
    pub read_at: Option<u64>,
    pub looking: bool,
    /// When the latest look under the account ended, whatever it found, in milliseconds since 1970; none where none has
    /// ended since the engine started. The page says by it why an account it has no reading of has none: the look heard
    /// nothing of its usage, or none has ended.
    pub looked_at: Option<u64>,
    pub failed: Option<String>,
    /// Why the program's own read of the account's usage in the latest look could not be made or read, where the look
    /// made it and it failed.
    pub not_read: Option<String>,
    /// Whether the latest look failed because the agents' program could not run under the account: the failure a new
    /// sign-in of a login mends, and no other (a network that is down or a service that is busy mends itself).
    pub cannot_run: bool,
}

/// That an account is at its usage limit now, until when: the latest reset still to come, where one was said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountLimited {
    pub resets: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<store::CeilingReason>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountCeiling {
    pub window: String,
    pub percent: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading_valid_until: Option<u64>,
}

/// A window of an account's usage, by the name the service gives it: how much of it is used, from 0 to 1, and when it
/// resets, where the service says; whether the service lets the account's calls through in it without a warning, and
/// whether it refuses them (a window neither allowed nor refused lets them through with a warning); and whether it is
/// the window an unused quota is lost at, the week the accounts are compared by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    pub name: String,
    /// When the engine took this window's reading, in milliseconds since 1970: each window keeps what it was last said
    /// as, so the windows of one account are of different times.
    #[serde(default)]
    pub read_at: Option<u64>,
    pub utilization: Option<f64>,
    pub resets: Option<u64>,
    pub allowed: bool,
    pub refused: bool,
    pub lapses: bool,
}

/// What the owner's opening of the accounts looks under: the accounts whose usage the engine looks at now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Looking {
    pub looking: Vec<String>,
}

/// What the owner does to an account: adds one under a name, for the agents' program they name, with its token, or one
/// whose login directory the owner has signed the program in in, takes one as the one the agents run under, or removes
/// one; marks one open to moves, which is that the engine may take it at a usage limit, or closed to them; or lets the
/// engine move to another account at a usage limit, or does not.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum AccountAsked {
    Add {
        program: String,
        name: String,
        token: String,
    },
    AddLogin {
        program: String,
        name: String,
    },
    Take {
        name: String,
    },
    Remove {
        name: String,
    },
    /// Marks the account open to moves, or closed to them.
    SetOpenToMoves {
        name: String,
        open: bool,
    },
    /// Sets or clears the owner's ceiling for one window.
    SetUsageCeiling {
        name: String,
        window: String,
        #[serde(deserialize_with = "ceiling_percent")]
        percent: Option<f64>,
    },
    /// Lets the engine move to another account at a usage limit, or does not.
    SetMovingOn {
        on: bool,
    },
}

fn ceiling_percent<'de, D: serde::Deserializer<'de>>(value: D) -> Result<Option<f64>, D::Error> {
    Option::<f64>::deserialize(value)
}

/// What came of an act on an account: of one added, whether its token met its usage limit as it was checked, and when
/// that resets; of one removed, why its token could not be let go of, where it could not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDone {
    pub at_limit: bool,
    pub resets: Option<u64>,
    pub not_let_go: Option<String>,
}

/// What the engine knows of the key at this path, by the table of the keys it gives the page; none where only the file
/// changes the key.
fn facts_of<'a>(keys: &'a [KeyFacts], path: &[String]) -> Option<&'a KeyFacts> {
    keys.iter().find(|facts| {
        facts.path.len() == path.len() && facts.path.iter().zip(path).all(|(own, part)| own == "_" || own == part)
    })
}

/// The names of the levels the file gives, in the order the engine keeps its levels in.
fn levels_of(doc: &DocumentMut) -> Vec<String> {
    service::ordered_levels(named_under(doc, "levels"))
}

/// The names of the tables the file gives under `[agents.<table>]`, in the order it writes them.
fn named_under(doc: &DocumentMut, table: &str) -> Vec<String> {
    (doc.get("agents").and_then(|agents| agents.get(table)))
        .and_then(Item::as_table_like)
        .map(|tables| tables.iter().map(|(name, _)| name.to_string()).collect())
        // default: a file with no `[agents.<table>]` names no levels or programs, which is an empty list.
        .unwrap_or_default()
}

/// One writer of the file at a time: two changes at once would each be made on the text the other replaces.
static WRITING: Mutex<()> = Mutex::new(());

/// What the routes of the file reach: the file, and the engine's loop, which the settings are put in force through.
#[derive(Clone)]
struct Installed {
    install: Arc<Install>,
    handle: service::Handle,
    /// One change at a time, from the file's write to the engine taking the settings it gives, so that the engine runs
    /// with the settings of the file written last.
    saving: Arc<tokio::sync::Mutex<()>>,
    /// What each agents' program asked since the engine started said of its models, by the program's name.
    models: Arc<Mutex<BTreeMap<String, ProgramModels>>>,
}

impl Installed {
    /// What a text as the settings is judged by: the account in use and the works that have not ended, as the engine's
    /// loop holds them now.
    async fn judging(&self) -> Result<Judging, service::Refusal> {
        self.handle.read(|driver| driver.judging()).await
    }
}

/// What the routes of the accounts reach: the engine's loop.
#[derive(Clone)]
struct Accounted {
    handle: service::Handle,
}

/// The routes of the settings, and of the accounts, through the engine's loop.
pub fn router(install: Install, handle: service::Handle) -> Router {
    let installed = Installed {
        install: Arc::new(install),
        handle: handle.clone(),
        saving: Arc::default(),
        models: Arc::default(),
    };
    let accounts = Router::new()
        .route("/api/v1/settings/accounts", get(accounts).post(account))
        .route("/api/v1/settings/accounts/look", post(look))
        .with_state(Accounted { handle });
    Router::new()
        .route("/api/v1/settings", get(page).post(save))
        .route("/api/v1/settings/models", post(models))
        .route("/api/v1/settings/restart", post(restart))
        .with_state(installed)
        .merge(accounts)
}

/// The file as it writes the settings, beside what the engine runs with, and what git says of each project's checkout.
async fn page(State(at): State<Installed>) -> Response {
    let asked = on_a_thread(move || {
        let mut page = shown(&at.install)?;
        checked(&at.install, &mut page.projects);
        page.models = kept_models(&at.models).values().cloned().collect();
        Ok(page)
    })
    .await;
    match asked {
        Ok(page) => Json(page).into_response(),
        Err(Refused(status, why)) => fail(status, why),
    }
}

/// What the programs asked said of their models, held for one read or one write.
fn kept_models(
    models: &Mutex<BTreeMap<String, ProgramModels>>,
) -> std::sync::MutexGuard<'_, BTreeMap<String, ProgramModels>> {
    // default: a poisoned lock is recovered, as the map is only ever changed by one insertion.
    models.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Asks an agents' program which models it runs, by the command the engine runs it with, or by its name where the
/// engine runs with no table of it, and keeps what it said. Where it said no list, the one before stands, with why.
async fn models(State(at): State<Installed>, body: Bytes) -> Response {
    let asked: ModelsAsked = match serde_json::from_slice(&body) {
        Ok(asked) => asked,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The request cannot be read: {e}.")),
    };
    let program = asked.program;
    if !at.install.programs.iter().any(|known| known.name == program) {
        return fail(
            StatusCode::BAD_REQUEST,
            format!("The engine knows no agents' program {program}."),
        );
    }
    let command = at.install.running.get()["agents"]["programs"][&program]["command"]
        .as_str()
        // default: a program the settings give no table is asked by its own name, which is the command's.
        .unwrap_or(&program)
        .to_string();
    let answered = (at.install.ask_models)(program.clone(), command).await;
    let mut kept = kept_models(&at.models);
    let said = kept.entry(program.clone()).or_default();
    said.program = program;
    match answered {
        Ok((when, models)) => {
            said.models = models;
            said.said_at = Some(when);
            said.failed = None;
        }
        Err(why) => said.failed = Some(why),
    }
    Json(said.clone()).into_response()
}

/// Writes the owner's change into the file and puts the settings the file then gives in force in the running engine,
/// where they are not what it runs with. Where the file was written and the engine could not take the settings, the file
/// stays as written, and the answer says why they are not in force (`notInForce`).
async fn save(State(at): State<Installed>, body: Bytes) -> Response {
    let change: SettingsChange = match serde_json::from_slice(&body) {
        Ok(change) => change,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The change cannot be read: {e}.")),
    };
    let _one = at.saving.lock().await;
    let judging = match at.judging().await {
        Ok(judging) => judging,
        Err(refusal) => return refused(&refusal),
    };
    let install = at.install.clone();
    let (saved, text) = match on_a_thread(move || changed(&install, &change, &judging)).await {
        Ok(made) => made,
        Err(Refused(status, why)) => return fail(status, why),
    };
    // What the file gives that the engine already runs with is nothing to put in force.
    let install = at.install.clone();
    let differs = {
        let text = text.clone();
        on_a_thread(move || Ok((install.read)(&text).map(|read| read != *install.running.get()))).await
    };
    match differs {
        Ok(Ok(false)) => return Json(saved).into_response(),
        Ok(Ok(true)) => {}
        Ok(Err(why)) => {
            return fail(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("The settings would not read: {why}"),
            );
        }
        Err(Refused(status, why)) => return fail(status, why),
    }
    match (at.install.apply)(text).await {
        Ok(()) => Json(saved).into_response(),
        Err(why) => Json(Saved {
            not_in_force: Some(why),
            ..saved
        })
        .into_response(),
    }
}

/// Stops the engine once what is under way has ended, as an install does, for the system to start it again, with the
/// choice the owner made for the works going on. The file as it stands is read as the engine reads it as it starts, and
/// the engine is not stopped where that finds a fault: it would not start again; nor where the file would take away what
/// works that have not ended use, which the engine that starts on it would leave to fail each round.
async fn restart(State(at): State<Installed>, body: Bytes) -> Response {
    let asked: Restart = match serde_json::from_slice(&body) {
        Ok(asked) => asked,
        Err(e) => return fail(StatusCode::BAD_REQUEST, format!("The restart cannot be read: {e}.")),
    };
    let _one = at.saving.lock().await;
    let judging = match at.judging().await {
        Ok(judging) => judging,
        Err(refusal) => return refused(&refusal),
    };
    let install = at.install.clone();
    let reading = on_a_thread(move || {
        let text = text_of(&install.file)?;
        Ok((install.start)(&text, &judging))
    })
    .await;
    match reading {
        Ok(reading) if !reading.faults.is_empty() => {
            return fail(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!(
                    "The engine would not start again with the settings as they are, so it is not stopped: {}",
                    reading.faults.join("; ")
                ),
            );
        }
        Ok(StartReading { taken: Some(taken), .. }) => {
            return fail(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!(
                    "The settings as they are would take away what works that have not ended use, so the engine is not \
                     stopped: {taken}"
                ),
            );
        }
        Ok(_) => {}
        Err(Refused(status, why)) => return fail(status, why),
    }
    match at.handle.stop(false, asked.works).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// The accounts of every program as the engine holds them, each with the program it was added for, when its token lasts
/// until, whether it is at its usage limit now and until when, and what the service last said of its usage; and every
/// account taken in the last [`MOVES_SPAN_MS`]. Reading spends nothing: a look is taken as the engine starts and as the
/// owner opens the accounts ([`look`]).
async fn accounts(State(at): State<Accounted>) -> Response {
    let read = at.handle.read_at(|driver, now| {
        let since = work::Time(now.0.saturating_sub(MOVES_SPAN_MS));
        let moves: Vec<AccountMove> = driver
            .moves_since(since)
            .map(|moved| AccountMove {
                at: moved.at.0,
                from: moved.from,
                to: moved.to,
                by: match moved.by {
                    store::AccountTaker::Owner => AccountMoveBy::Owner,
                    store::AccountTaker::Engine => AccountMoveBy::Engine,
                },
                left_resets: moved.left_resets.map(|at| at.0),
                left_ceiling: moved.left_ceiling,
            })
            .collect();
        (
            now,
            accounts_of(driver, now),
            driver.accounts().in_use().map(str::to_string),
            driver.moving_on(),
            // One past the most given, to tell whether there are older ones.
            driver.moving_on_changes(SWITCHINGS + 1),
            moves,
        )
    });
    let (now, mut accounts, in_use, moving_on, switchings, moves) = match read.await {
        Ok(read) => read,
        Err(refusal) => return refused(&refusal),
    };
    let (moving_on_changes, moving_on_older) = match switchings {
        Ok(changes) => {
            let older = changes.len() > SWITCHINGS;
            let shown = (changes.into_iter().take(SWITCHINGS))
                .map(|change| Switching {
                    on: change.on,
                    by: match change.by {
                        store::TurnedBy::Owner => AccountMoveBy::Owner,
                        store::TurnedBy::Engine => AccountMoveBy::Engine,
                    },
                    at: change.at.0,
                })
                .collect();
            (shown, older)
        }
        Err(fault) => {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("The switchings cannot be read: {fault}."),
            );
        }
    };
    let programs: Vec<AccountProgramPage> = (at.handle.account_programs().iter())
        .map(|program| AccountProgramPage {
            name: program.name.clone(),
            adding: program.adding.clone(),
            login: program.login_command.clone(),
            usage_by_token: program.usage_by_token,
            usage_by_login: program.usage_by_login,
        })
        .collect();
    let closed = at.handle.tokens().closed();
    for account in &mut accounts {
        // default: an account of a program the carriers no longer offer (the settings dropped its table) has no token
        // life to say, as one that never ends.
        let life = (at.handle.account_programs().iter())
            .find(|program| program.name == account.program)
            .and_then(|program| program.life_ms);
        account.lasts = life
            .filter(|_| !account.login)
            .map(|life| account.added.saturating_add(life));
    }
    Json(AccountsPage {
        now: now.0,
        accounts,
        in_use,
        moving_on,
        moving_on_changes,
        moving_on_older,
        moves,
        programs,
        closed,
    })
    .into_response()
}

/// The accounts the engine holds, added and not removed, of every program, in the order they were added, as the engine
/// knows them at `now`: each with whether it is open to moves, whether it is at its usage limit and until when, and what
/// the service last said of its usage. The Settings page and the tool `look` read the accounts through this one
/// function. The time its token lasts until is the program's to say, which the caller sets: it is none here.
pub fn accounts_of(driver: &driver::Driver, now: work::Time) -> Vec<Account> {
    let usage = driver.usage();
    (driver.accounts().live().into_iter())
        .map(|live| {
            let used = usage.of(&live.name);
            let provider = driver::usage::limited(driver.latest_limit(&live.name), used, now);
            let ceiling = driver.ceiling_hold(&live.name).filter(|hold| hold.until > now);
            let limited = provider
                .map(|limited| AccountLimited {
                    resets: limited.resets.map(|at| at.0),
                    ceiling: None,
                })
                .or_else(|| {
                    ceiling.map(|hold| AccountLimited {
                        resets: Some(hold.until.0),
                        ceiling: Some(hold.reason),
                    })
                });
            let mut seen = usage_of(used, now);
            for reported in &mut seen.windows {
                if let Some(access) = used.and_then(|usage| usage.window_access(&reported.name)) {
                    reported.allowed = access.allowed;
                    reported.refused = access.refused;
                }
            }
            let ceilings = driver
                .account_ceilings(&live.name)
                .map(|(window, percent, reading)| {
                    let reading = reading.filter(|reading| reading.deadline > now);
                    if let Some(reported) = seen.windows.iter_mut().find(|reported| reported.name == window) {
                        reported.utilization = reading.map(|reading| reading.used);
                        reported.resets = reading.map(|reading| reading.resets.0);
                    } else if let Some(reading) = reading {
                        // A reading kept across a restart is shown with the time it was taken, where no report named
                        // the window since.
                        seen.read_at.get_or_insert(reading.at.0);
                        let access = reading.provider_access();
                        seen.windows.push(UsageWindow {
                            name: window.to_string(),
                            read_at: Some(reading.at.0),
                            utilization: Some(reading.used),
                            resets: Some(reading.resets.0),
                            allowed: access.allowed,
                            refused: access.refused,
                            lapses: reading.lapses,
                        });
                    }
                    AccountCeiling {
                        window: window.to_string(),
                        percent,
                        reading_valid_until: reading.map(|reading| reading.deadline.0),
                    }
                })
                .collect();
            Account {
                limited,
                ceilings,
                added: live.added.0,
                login: live.kind == store::AccountKind::Login,
                open_to_moves: live.open_to_moves,
                lasts: None,
                usage: seen,
                program: live.program,
                name: live.name,
            }
        })
        .collect()
}

/// What the service last said of an account's usage, as the page is given it at `now`: each window it named as it was
/// last said, but for those whose cycle has ended; nothing where nothing is known.
fn usage_of(usage: Option<&driver::Usage>, now: work::Time) -> AccountUsage {
    // default: an account the service has said nothing of is given with no windows, which the page reads as nothing
    // known.
    let usage = usage.cloned().unwrap_or_default();
    // default: an account the service refused with no window named, or said none of, has none to say, so no reading to
    // date; `limited` says it is at its limit.
    let kept: Vec<(work::Time, &driver::Window)> = usage.kept_windows(now).collect();
    // The reading the account is dated by is the week's, which the page draws; where it has none, the latest.
    let read_at = kept
        .iter()
        .filter(|(_, window)| window.lapses)
        .map(|(at, _)| at.0)
        .max()
        .or_else(|| kept.iter().map(|(at, _)| at.0).max());
    AccountUsage {
        read_at,
        windows: kept
            .iter()
            .map(|(at, window)| UsageWindow {
                name: window.name.clone(),
                read_at: Some(at.0),
                utilization: window.utilization,
                resets: window.resets.map(|at| at.0),
                allowed: window.allowed,
                refused: window.refused,
                lapses: window.lapses,
            })
            .collect(),
        looking: usage.looking,
        looked_at: usage.looked.map(|at| at.0),
        failed: usage.failed,
        not_read: usage.not_read,
        cannot_run: usage.failure == Some(decide::run::Failure::CannotRun),
    }
}

/// The owner opens the accounts: the engine looks under each whose usage it last heard of long enough ago, and answers
/// at once with the names it looks under.
async fn look(State(at): State<Accounted>) -> Response {
    match at.handle.look().await {
        Ok(looking) => Json(Looking { looking }).into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// Adds, takes or removes an account through the engine's loop. A body that cannot be read is refused in words of
/// the route's own, which hold nothing of the body: it may hold a token.
async fn account(State(at): State<Accounted>, body: Bytes) -> Response {
    // default: a body that cannot be read is answered 400 and not taken as one that asks for nothing.
    let Ok(asked) = serde_json::from_slice::<AccountAsked>(&body) else {
        return fail(
            StatusCode::BAD_REQUEST,
            "The act cannot be read: it is no adding, taking or removing of an account.".to_string(),
        );
    };
    let done = match asked {
        AccountAsked::Add { program, name, token } => {
            let added = at.handle.add_account(program, name, service::Token::new(token)).await;
            added.map(|added| AccountDone {
                at_limit: added.at_limit,
                resets: added.resets.map(|at| at.0),
                not_let_go: None,
            })
        }
        AccountAsked::AddLogin { program, name } => {
            let added = at.handle.add_login_account(program, name).await;
            added.map(|added| AccountDone {
                at_limit: added.at_limit,
                resets: added.resets.map(|at| at.0),
                not_let_go: None,
            })
        }
        AccountAsked::Take { name } => (at.handle.take_account(name).await).map(|()| AccountDone::default()),
        AccountAsked::SetOpenToMoves { name, open } => {
            (at.handle.set_account_open_to_moves(name, open).await).map(|()| AccountDone::default())
        }
        AccountAsked::SetUsageCeiling { name, window, percent } => at
            .handle
            .set_usage_ceiling(name, window, percent)
            .await
            .map(|()| AccountDone::default()),
        AccountAsked::SetMovingOn { on } => (at.handle.set_moving_on(on).await).map(|()| AccountDone::default()),
        AccountAsked::Remove { name } => (at.handle.remove_account(name).await).map(|left| AccountDone {
            not_let_go: left,
            ..AccountDone::default()
        }),
    };
    match done {
        Ok(done) => Json(done).into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// What a request was refused for: its status and why.
struct Refused(StatusCode, String);

/// Reads and writes the disk on a thread of its own, off the threads that serve requests: what it made, or why it was
/// refused.
async fn on_a_thread<T, F>(f: F) -> Result<T, Refused>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, Refused> + Send + 'static,
{
    tokio::task::spawn_blocking(f).await.unwrap_or_else(|e| {
        Err(Refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The settings cannot be read: {e}."),
        ))
    })
}

/// The file's text, or why it cannot be read.
fn text_of(file: &Path) -> Result<String, Refused> {
    std::fs::read_to_string(file).map_err(|e| {
        Refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("{} cannot be read: {e}.", file.display()),
        )
    })
}

/// A digest of a text, which changes whenever the text does.
fn digest(text: &str) -> String {
    use std::hash::{Hash, Hasher};
    // Two digests of the standard hasher, of the text and of its length, so that a change is not missed by chance.
    let mut first = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut first);
    let mut second = std::collections::hash_map::DefaultHasher::new();
    (text.len(), text).hash(&mut second);
    format!("{:016x}{:016x}", first.finish(), second.finish())
}

/// The file as it writes the settings, and what the engine runs with beside it; or why it cannot be shown.
pub fn page_of(install: &Install) -> Result<SettingsPage, String> {
    shown(install).map_err(|Refused(_, why)| why)
}

/// The file as it writes the settings, and what the engine runs with beside it.
fn shown(install: &Install) -> Result<SettingsPage, Refused> {
    let text = text_of(&install.file)?;
    let doc: DocumentMut = text.parse().map_err(|e| {
        Refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("{} is not TOML: {e}", install.file.display()),
        )
    })?;
    let read = (install.read)(&text);
    let running = (*install.running.get()).clone();
    // The names the file gives, which the keys of the engine's table are listed over: as the engine reads the file, or
    // as it runs where the file does not read.
    let shape = match &read {
        Ok(read) => read.clone(),
        // default: where the engine cannot read the file, the names it runs with stand in, and the page says the file is
        // unreadable.
        Err(_) => running.clone(),
    };
    let mut tables = written(&doc);
    let registered: Vec<String> = install.programs.iter().map(|program| program.name.clone()).collect();
    // Each value written beside the engine's, where they differ as the engine reads them: `5` and `5.0` are one value
    // to it, and a table written in part is filled with what the engine takes for the rest. Where the file does not
    // read, its values are taken as TOML writes them.
    for table in &mut tables {
        let base = path_of(&table.name);
        for key in &mut table.keys {
            let path: Vec<String> = base.iter().cloned().chain(path_of(&key.key)).collect();
            let running = at(&running, &path);
            let written = match &read {
                Ok(read) => at(read, &path).cloned(),
                // default: where the engine cannot read the file the values written are taken as TOML writes them, and
                // the page says the file is unreadable.
                Err(_) => key.written.as_deref().and_then(json_of),
            };
            if running != written.as_ref() {
                // default: a value the engine runs with none of is shown as `none`.
                key.running = Some(running.and_then(toml_text).unwrap_or_else(|| "none".to_string()));
            }
        }
    }
    left_out(&running, &mut Vec::new(), &doc, &install.keys, &mut tables);
    absent(
        &install.keys,
        &shape,
        &Names {
            registered,
            levels: levels_of(&doc),
        },
        &doc,
        &mut tables,
    );
    for table in &mut tables {
        let base = path_of(&table.name);
        for key in &mut table.keys {
            let path: Vec<String> = base.iter().cloned().chain(path_of(&key.key)).collect();
            marked(&install.keys, &path, key);
        }
    }
    let projects = projects_of(&mut tables, &(install.declarations)());
    Ok(SettingsPage {
        file: install.file.display().to_string(),
        base: digest(&text),
        unreadable: read.err(),
        tables,
        levels: levels_of(&doc),
        raised_lines: install.raised.clone(),
        programs: install.programs.clone(),
        efforts: efforts().map(String::from).to_vec(),
        models: Vec::new(),
        git: kept(install).map_err(|why| Refused(StatusCode::INTERNAL_SERVER_ERROR, why))?,
        projects,
    })
}

/// The table of the file that names the projects, each by a table of its own under it.
const PROJECTS: &str = "projects";

/// The projects, their tables taken out of the file's: each in the order of its first table, with its tables and why the
/// engine holds it, if it does; then each the engine holds that no table names.
fn projects_of(tables: &mut Vec<SettingsTable>, held: &BTreeMap<String, String>) -> Vec<ProjectSettings> {
    let mut named: Vec<(String, Vec<SettingsTable>)> = Vec::new();
    let mut rest = Vec::new();
    for table in tables.drain(..) {
        match path_of(&table.name).as_slice() {
            [projects, name, ..] if projects == PROJECTS => match named.iter_mut().find(|(n, _)| n == name) {
                Some((_, own)) => own.push(table),
                None => named.push((name.clone(), vec![table])),
            },
            _ => rest.push(table),
        }
    }
    *tables = rest;
    for name in held.keys() {
        if !named.iter().any(|(n, _)| n == name) {
            named.push((name.clone(), Vec::new()));
        }
    }
    (named.into_iter())
        .map(|(name, tables)| ProjectSettings {
            held: held.get(&name).cloned(),
            name,
            tables,
            checkout: None,
        })
        .collect()
}

/// Whether each project's checkout is a git checkout that has its main branch, as the file gives them: git is asked once
/// for each project, with `rev-parse --verify` of the branch in the checkout, which finds a branch however the checkout
/// keeps its references, and, in the same call, whether the directory is in a work tree and where in it, since git finds
/// the branch from any directory inside a checkout and from its git directory. A project the file gives no checkout or
/// main branch of is not asked.
fn checked(install: &Install, projects: &mut [ProjectSettings]) {
    for project in projects {
        let (Some(repo), Some(main)) = (written_text(project, "repo"), written_text(project, "main")) else {
            continue;
        };
        let branch = format!("refs/heads/{main}^{{commit}}");
        let found = git_ended(
            install,
            Path::new(&repo),
            &[
                "rev-parse",
                "--is-inside-work-tree",
                "--show-prefix",
                "--verify",
                "--quiet",
                &branch,
            ],
        );
        project.checkout = Some(match found {
            Ok(said) => rooted(&repo, &said),
            // `--verify --quiet` of a branch git does not find ends with code 1 and says nothing: git's own answer for a
            // missing branch. Any other end, a directory that is no repository (code 128) included, says what git said.
            Err(Failed {
                code: Some(1), said, ..
            }) if said.is_empty() => Checkout {
                found: false,
                why: Some(format!("{repo} has no branch {main}")),
            },
            Err(failed) => Checkout {
                found: false,
                why: Some(failed.words),
            },
        });
    }
}

/// The text of a key of the project's own table in the file: none where the file does not write it, or writes no text.
fn written_text(project: &ProjectSettings, key: &str) -> Option<String> {
    let own = project.tables.iter().find(
        |t| matches!(path_of(&t.name).as_slice(), [projects, name] if projects == PROJECTS && name == &project.name),
    )?;
    let written = own.keys.iter().find(|k| k.key == key)?.written.as_deref()?;
    json_of(written)?.as_str().map(str::to_string)
}

/// A key's parts as written: the parts the TOML parser reads of the dotted key, a quoted part with its escapes read
/// (the page quotes a part as JSON quotes a string, which is a TOML basic string). A key the parser does not read has
/// no parts, and so is no key the page may change.
fn path_of(written: &str) -> Vec<String> {
    if written.is_empty() {
        return Vec::new();
    }
    // default: a key the parser does not read has no parts, which `facts_of` finds no key for.
    let keys = toml_edit::Key::parse(written).unwrap_or_default();
    keys.iter().map(|key| key.get().to_string()).collect()
}

/// A key as TOML writes it: bare where it may be, else quoted.
fn key_text(key: &str) -> String {
    if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        key.to_string()
    } else {
        Value::from(key).to_string().trim().to_string()
    }
}

/// The file's tables, in the order it writes them, each with the keys it writes in it.
fn written(doc: &DocumentMut) -> Vec<SettingsTable> {
    let mut found: Vec<(isize, SettingsTable)> = Vec::new();
    gather(doc.as_table(), &mut Vec::new(), &mut found);
    found.sort_by_key(|(position, _)| *position);
    found.into_iter().map(|(_, table)| table).collect()
}

/// Gathers a table of the file with its keys, and each table under it with its own; a table with no header of its
/// own, as one only named by the headers under it, is gathered only where it holds keys itself.
fn gather(table: &TomlTable, path: &mut Vec<String>, found: &mut Vec<(isize, SettingsTable)>) {
    let mut keys = Vec::new();
    values(table, &mut Vec::new(), &mut keys);
    if !keys.is_empty() || (!table.is_implicit() && !path.is_empty()) {
        found.push((
            table
                .position()
                // default: a table with no position in the file is placed last, which only orders the page.
                .unwrap_or(if path.is_empty() { -1 } else { isize::MAX }),
            SettingsTable {
                name: path.iter().map(|part| key_text(part)).collect::<Vec<_>>().join("."),
                left_out: false,
                keys,
            },
        ));
    }
    for (name, item) in table.iter() {
        if let Some(inner) = item.as_table()
            && !inner.is_dotted()
        {
            path.push(name.to_string());
            gather(inner, path, found);
            path.pop();
        }
    }
}

/// The values a table writes, those written under a dotted key with the key's parts before them.
fn values(table: &dyn TableLike, prefix: &mut Vec<String>, keys: &mut Vec<SettingsKey>) {
    for (name, item) in table.iter() {
        match item {
            // A table written inline holds its keys as a table with a header does: each is a key of its own.
            Item::Value(Value::InlineTable(inner)) => {
                prefix.push(name.to_string());
                values(inner, prefix, keys);
                prefix.pop();
            }
            Item::Value(value) => {
                let mut bare = value.clone();
                bare.decor_mut().clear();
                let key: Vec<String> = prefix.iter().cloned().chain([name.to_string()]).collect();
                keys.push(SettingsKey {
                    key: key.iter().map(|part| key_text(part)).collect::<Vec<_>>().join("."),
                    written: Some(bare.to_string().trim().to_string()),
                    running: None,
                    change: None,
                    default: None,
                    least: None,
                    at_most: None,
                });
            }
            Item::Table(inner) if inner.is_dotted() => {
                prefix.push(name.to_string());
                values(inner, prefix, keys);
                prefix.pop();
            }
            _ => {}
        }
    }
}

/// The value of a key, its text as TOML writes it, as JSON writes it.
fn json_of(text: &str) -> Option<JsonValue> {
    // default: none is "the text is no value", which `shown` only meets where the file is already said unreadable and
    // `write` meets never, as it parses what it wrote.
    let table: toml::Table = toml::from_str(&format!("v = {text}")).ok()?;
    // default: none is "the text is no value", which `shown` only meets where the file is already said unreadable and
    // `write` meets never, as it parses what it wrote.
    serde_json::to_value(table.get("v")?).ok()
}

/// The value at this path of a value as JSON writes it; none where there is none, or it is null.
fn at<'a>(value: &'a JsonValue, path: &[String]) -> Option<&'a JsonValue> {
    let mut value = value;
    for part in path {
        value = value.get(part)?;
    }
    (!value.is_null()).then_some(value)
}

/// A value as JSON writes it, as TOML writes it; none for null.
fn toml_text(value: &JsonValue) -> Option<String> {
    Some(match value {
        JsonValue::Null => return None,
        JsonValue::Bool(b) => b.to_string(),
        JsonValue::Number(n) => n.to_string(),
        JsonValue::String(s) => Value::from(s.as_str()).to_string().trim().to_string(),
        JsonValue::Array(items) => format!(
            "[{}]",
            items.iter().filter_map(toml_text).collect::<Vec<_>>().join(", ")
        ),
        JsonValue::Object(keys) => {
            let keys: Vec<String> = (keys.iter())
                .filter_map(|(key, value)| toml_text(value).map(|text| format!("{} = {text}", key_text(key))))
                .collect();
            if keys.is_empty() {
                "{}".to_string()
            } else {
                format!("{{ {} }}", keys.join(", "))
            }
        }
    })
}

/// Adds the keys the engine runs with a value for that the file leaves out, each to the table of its path, which is
/// added after the file's own where the file leaves it out too.
fn left_out(
    running: &JsonValue,
    path: &mut Vec<String>,
    doc: &DocumentMut,
    keys: &[KeyFacts],
    tables: &mut Vec<SettingsTable>,
) {
    let JsonValue::Object(members) = running else {
        return;
    };
    for (name, value) in members {
        path.push(name.clone());
        // A key the engine runs with none of, and the page changes, is listed all the same, so that the owner can give
        // it one: the engine's top level for a highest level left out.
        if value.is_null() && facts_of(keys, path).is_none() {
            path.pop();
            continue;
        }
        let written = written_at(doc, path);
        match (written, value) {
            // Written as a value, whole: compared with it already.
            (Some(Written::Value), _) => {}
            // A table the file writes or leaves out: its keys one by one.
            (Some(Written::Table) | None, JsonValue::Object(_)) => left_out(value, path, doc, keys, tables),
            (None, _) => {
                let (key, table) = path.split_last().expect("the path holds the key");
                let name = table.iter().map(|part| key_text(part)).collect::<Vec<_>>().join(".");
                let row = SettingsKey {
                    key: key_text(key),
                    written: None,
                    running: toml_text(value),
                    change: None,
                    default: None,
                    least: None,
                    at_most: None,
                };
                match tables.iter_mut().find(|t| t.name == name) {
                    Some(t) => t.keys.push(row),
                    None => tables.push(SettingsTable {
                        name,
                        left_out: true,
                        keys: vec![row],
                    }),
                }
            }
            (Some(Written::Table), _) => {}
        }
        path.pop();
    }
}

/// The names a key of the engine's table may be listed over besides those the file gives ([`Listed`]).
struct Names {
    /// The agents' programs the engine's binary registers.
    registered: Vec<String>,
    /// The levels the file gives, in the order the engine keeps them in.
    levels: Vec<String>,
}

impl Names {
    fn of(&self, listed: Listed) -> &[String] {
        match listed {
            Listed::Programs => &self.registered,
            Listed::Levels => &self.levels,
        }
    }
}

/// Adds a row for each key of the engine's table that the file does not write and that has no row yet, over the names
/// the file gives and those the key lists besides, so that the page lists every key it may change, those of a table the
/// file leaves out as well, and those a registered program's table or a level the file names lacks.
fn absent(keys: &[KeyFacts], shape: &JsonValue, names: &Names, doc: &DocumentMut, tables: &mut Vec<SettingsTable>) {
    let mut present: BTreeSet<Vec<String>> = BTreeSet::new();
    for table in tables.iter() {
        let base = path_of(&table.name);
        for key in &table.keys {
            present.insert(base.iter().cloned().chain(path_of(&key.key)).collect());
        }
    }
    for facts in keys {
        for path in expanded(&facts.path, &facts.listed, shape, names) {
            let Some((last, parents)) = path.split_last() else {
                continue;
            };
            if !present.insert(path.clone()) {
                continue;
            }
            let name = parents.iter().map(|part| key_text(part)).collect::<Vec<_>>().join(".");
            let row = SettingsKey {
                key: key_text(last),
                written: written_value(doc, &path),
                running: None,
                change: None,
                default: None,
                least: None,
                at_most: None,
            };
            match tables.iter_mut().find(|t| t.name == name) {
                Some(table) => table.keys.push(row),
                None => tables.push(SettingsTable {
                    name,
                    left_out: true,
                    keys: vec![row],
                }),
            }
        }
    }
}

/// The paths a pattern of the engine's table stands for, each `_` over the names the settings give at that place and
/// those its key lists besides (`listed`, one for each `_` in order), each name once.
fn expanded(pattern: &[String], listed: &[Option<Listed>], shape: &JsonValue, known: &Names) -> Vec<Vec<String>> {
    let mut paths: Vec<Vec<String>> = vec![Vec::new()];
    let mut blanks = 0;
    for part in pattern {
        let also: &[String] = if part == "_" {
            blanks += 1;
            // default: a `_` the key lists nothing for stands for the file's names alone.
            (listed.get(blanks - 1).copied().flatten()).map_or(&[], |from| known.of(from))
        } else {
            &[]
        };
        let mut next: Vec<Vec<String>> = Vec::new();
        for prefix in &paths {
            let names: Vec<String> = if part == "_" {
                // Where the settings have no table to give names, `_` stands for those listed alone.
                let mut names: Vec<String> = (at(shape, prefix).and_then(JsonValue::as_object))
                    .map(|members| members.keys().cloned().collect())
                    .unwrap_or_default(); // default: a place with no table has no names of the file's, only those listed
                let missing: Vec<String> = also.iter().filter(|name| !names.contains(name)).cloned().collect();
                names.extend(missing);
                names
            } else {
                vec![part.clone()]
            };
            for name in names {
                next.push(prefix.iter().cloned().chain([name]).collect());
            }
        }
        paths = next;
    }
    paths
}

/// What the engine knows of the key at this path, put on its row: what the page may change it to, and what the engine takes
/// where the file leaves it out.
fn marked(keys: &[KeyFacts], path: &[String], key: &mut SettingsKey) {
    let Some(facts) = facts_of(keys, path) else {
        return;
    };
    key.change = Some(facts.change);
    key.default = match &facts.default {
        Fallback::Required => None,
        other => Some(other.clone()),
    };
    key.least = facts.least;
    key.at_most = facts.at_most.clone();
}

enum Written {
    Value,
    Table,
}

/// What the file writes at a path: a value, a table, or nothing.
fn written_at(doc: &DocumentMut, path: &[String]) -> Option<Written> {
    let mut item = doc.as_item();
    for part in path {
        item = item.as_table_like()?.get(part)?;
    }
    Some(match item {
        Item::Table(_) => Written::Table,
        _ => Written::Value,
    })
}

/// How a run of git failed: the code it ended with, none where it did not start or a signal ended it; what it said on
/// its error output, without the space round it; and the sentence that tells the owner of it.
struct Failed {
    code: Option<i32>,
    said: String,
    words: String,
}

/// Runs git in the directory as the engine runs it; gives what it printed, or how it failed.
fn git_ended(install: &Install, dir: &Path, args: &[&str]) -> Result<String, Failed> {
    let out = (install.git)(dir, args).map_err(|e| Failed {
        code: None,
        said: String::new(),
        words: format!("git cannot be run: {e}"),
    })?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let words = match out.status.code() {
        Some(_) => format!("git {}: {said}", args.join(" ")),
        None => format!("git {} was ended by a signal", args.join(" ")),
    };
    Err(Failed {
        code: out.status.code(),
        said,
        words,
    })
}

/// Runs git in the directory as the engine runs it; gives what it printed, or why it failed.
fn git(install: &Install, dir: &Path, args: &[&str]) -> Result<String, String> {
    git_ended(install, dir, args).map_err(|failed| failed.words)
}

/// The directory the file is in, and its name there.
fn place(install: &Install) -> Result<(PathBuf, String), String> {
    let dir = (install.file.parent())
        .map(|dir| {
            if dir.as_os_str().is_empty() {
                Path::new(".")
            } else {
                dir
            }
        })
        .ok_or_else(|| format!("{} is in no directory", install.file.display()))?;
    let name = (install.file.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| format!("{} names no file", install.file.display()))?;
    Ok((dir.to_path_buf(), name))
}

/// What git's answer to `rev-parse --is-inside-work-tree --show-prefix --verify <branch>` says of a directory that has the
/// branch: its first line says whether the directory is in a work tree, its second where in the work tree it is (nothing at
/// the root), its third the branch's commit. Only a work tree's root is a checkout.
fn rooted(repo: &str, said: &str) -> Checkout {
    let mut lines = said.lines().map(str::trim);
    let why = match (lines.next(), lines.next()) {
        (Some("true"), Some("")) => None,
        (Some("true"), Some(prefix)) => Some(format!(
            "{repo} is inside a git checkout, not its root: it is {prefix} of it"
        )),
        (Some("false"), Some(_)) => Some(format!("{repo} is a git directory with no work tree, not a checkout")),
        // A missing line or another word is no answer git gives for a branch, and is no checkout found.
        _ => Some(format!("git said of {repo} what it does not say of a branch: {said:?}")),
    };
    Checkout {
        found: why.is_none(),
        why,
    }
}

/// How git keeps the file; none where the directory it is in is no work tree of git, or does not keep it.
fn kept(install: &Install) -> Result<Option<Kept>, String> {
    let (dir, name) = place(install)?;
    if git(install, &dir, &["rev-parse", "--is-inside-work-tree"]).is_err()
        || git(install, &dir, &["ls-files", "--error-unmatch", "--", &name]).is_err()
    {
        return Ok(None);
    }
    let status = git(install, &dir, &["status", "--porcelain", "--", &name])?;
    Ok(Some(Kept {
        committed: status.trim().is_empty(),
    }))
}

/// What `Saved::said` says where no key was changed.
const NOTHING_CHANGED: &str = "nothing changed";

/// Writes the owner's change into the file and commits it, saying what changed, and gives with it the text the file then
/// holds, which is to be put in force. Or says why it is refused.
fn changed(install: &Install, change: &SettingsChange, judging: &Judging) -> Result<(Saved, String), Refused> {
    let refused = |why: String| Refused(StatusCode::UNPROCESSABLE_ENTITY, why);
    // default: a poisoned lock over `()` only orders the writers, so it is taken over.
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let text = text_of(&install.file)?;
    let mut doc: DocumentMut = text
        .parse()
        .map_err(|e| refused(format!("the file is not TOML: {e}")))?;
    let levels = levels_of(&doc);
    let mut sets = Vec::new();
    for set in &change.set {
        let path = path_of(&set.key);
        let Some(facts) = facts_of(&install.keys, &path) else {
            return Err(refused(format!("{} is changed only in the file", set.key)));
        };
        // Null leaves the key out of the file, where the engine takes what it takes for a key left out.
        let value = match (&set.value, &facts.default) {
            (JsonValue::Null, Fallback::Required) => {
                return Err(refused(format!(
                    "{} cannot be left out: the engine refuses a file that does",
                    set.key
                )));
            }
            (JsonValue::Null, _) => None,
            (value, _) => Some(valued(&set.key, &facts.change, value, &levels).map_err(refused)?),
        };
        sets.push((path, value));
    }
    write(
        install,
        &text,
        &mut doc,
        &change.base,
        &sets,
        ("The owner changed the settings on the page", judging),
    )
}

/// Why the engine cannot put settings in force, as what [`Install::start`] found says it; none where it can.
fn unfit(started: &StartReading) -> Option<String> {
    if !started.faults.is_empty() {
        return Some(format!(
            "the engine would not start with the settings as they would be: {}",
            started.faults.join("; ")
        ));
    }
    if let Some(taken) = &started.taken {
        return Some(format!(
            "the settings as they would be take away what works that have not ended use: {taken}"
        ));
    }
    if !started.unusable.is_empty() {
        return Some(format!(
            "a project the engine goes on with cannot be used with the settings as they would be: {}",
            started.unusable.join("; ")
        ));
    }
    None
}

/// The reasoning efforts a round may run at, by name, the least first.
fn efforts() -> [&'static str; program::Effort::ALL.len()] {
    program::Effort::ALL.map(program::Effort::name)
}

/// The value asked for a key, checked against what the key may be, of the levels the file names; or why it may not be
/// that.
fn valued(key: &str, kind: &Change, value: &JsonValue, levels: &[String]) -> Result<Value, String> {
    match (kind, value) {
        (Change::Name, JsonValue::String(name)) if !name.trim().is_empty() && !name.contains(['\n', '\r']) => {
            Ok(Value::from(name.as_str()))
        }
        (Change::Name, _) => Err(format!("{key} is a name on one line")),
        (Change::Count, JsonValue::Number(n)) if n.as_i64().is_some_and(|n| n >= 0) => {
            // default: the value is known to be a count that is not negative from the arm's own test, so the default is
            // never taken.
            Ok(Value::from(n.as_i64().unwrap_or_default()))
        }
        (Change::Count, _) => Err(format!("{key} is a whole number")),
        (Change::Level, JsonValue::String(level)) if levels.contains(level) => Ok(Value::from(level.as_str())),
        (Change::Level, _) => Err(format!("{key} is one of the levels: {}", levels.join(", "))),
        (Change::Price, JsonValue::Number(n)) if n.as_f64().is_some_and(|n| n.is_finite() && n >= 0.0) => {
            // default: the value is known to be a finite number that is not negative from the arm's own test, so the
            // default is never taken.
            Ok(Value::from(n.as_f64().unwrap_or_default()))
        }
        (Change::Price, _) => Err(format!(
            "{key} is a number of dollars a million tokens, none below nothing"
        )),
        (Change::Dollars, JsonValue::Number(n)) if n.as_f64().is_some_and(|n| n.is_finite() && n >= 0.0) => {
            // default: the value is known to be a finite number that is not negative from the arm's own test, so the
            // default is never taken.
            Ok(Value::from(n.as_f64().unwrap_or_default()))
        }
        (Change::Dollars, _) => Err(format!("{key} is a number of dollars, none below nothing")),
        (Change::Project, JsonValue::String(name)) if !name.trim().is_empty() && !name.contains(['\n', '\r']) => {
            Ok(Value::from(name.as_str()))
        }
        (Change::Project, _) => Err(format!("{key} is the name of one of the projects")),
        (Change::Effort, JsonValue::String(effort)) if efforts().contains(&effort.as_str()) => {
            Ok(Value::from(effort.as_str()))
        }
        (Change::Effort, _) => Err(format!("{key} is one of the efforts: {}", efforts().join(", "))),
        (Change::Names, JsonValue::Array(items)) => {
            let mut names = toml_edit::Array::new();
            for item in items {
                match item {
                    JsonValue::String(name) if !name.trim().is_empty() && !name.contains(['\n', '\r']) => {
                        names.push(name.as_str());
                    }
                    _ => return Err(format!("{key} is a list of names, each on one line")),
                }
            }
            Ok(Value::Array(names))
        }
        (Change::Names, _) => Err(format!("{key} is a list of names, each on one line")),
    }
}

/// Sets each key to its value in the document, its comments and its layout kept, and writes it as the file where the
/// file has not changed since `base`, it then reads as settings with each value as set, and its directory's git has
/// no change of it not committed; commits it there, saying what was set, and gives the text the file then holds. Where
/// nothing was set, the file as it is is judged all the same, if the engine runs with other settings than it gives, for
/// it is what is put in force. A commit that fails puts the file back.
fn write(
    install: &Install,
    text: &str,
    doc: &mut DocumentMut,
    base: &str,
    sets: &[(Vec<String>, Option<Value>)],
    (saying, judging): (&str, &Judging),
) -> Result<(Saved, String), Refused> {
    let conflict = |why: String| Refused(StatusCode::CONFLICT, why);
    let refused = |why: String| Refused(StatusCode::UNPROCESSABLE_ENTITY, why);
    if digest(text) != base {
        return Err(conflict(format!(
            "{} changed since the page read it: read it again, and change it then",
            install.file.display()
        )));
    }
    let git_kept = kept(install).map_err(refused)?;
    if git_kept.is_some_and(|kept| !kept.committed) {
        return Err(conflict(format!(
            "{} has changes not committed in its directory: commit them or drop them first",
            install.file.display()
        )));
    }
    let mut said = Vec::new();
    for (path, value) in sets {
        let was = written_value(doc, path);
        let now = value.as_ref().map(|value| value.to_string().trim().to_string());
        if was == now {
            continue;
        }
        match value {
            Some(value) => set(doc, path, value.clone()).map_err(refused)?,
            None => unset(doc, path),
        }
        let key = path.iter().map(|part| key_text(part)).collect::<Vec<_>>().join(".");
        said.push(match (was, now) {
            (Some(was), Some(now)) => format!("{key} = {now} instead of {was}"),
            (None, Some(now)) => format!("{key} = {now}"),
            (Some(was), None) => format!("{key} left out instead of {was}"),
            // Nothing written and nothing asked is no change, which is passed over above.
            (None, None) => continue,
        });
    }
    if said.is_empty() {
        let mut held = Vec::new();
        if (install.read)(text).is_ok_and(|read| read != *install.running.get()) {
            let started = (install.start)(text, judging);
            if let Some(why) = unfit(&started) {
                return Err(refused(why));
            }
            held = started.held;
        }
        let saved = Saved {
            said: NOTHING_CHANGED.to_string(),
            committed: false,
            held,
            not_in_force: None,
        };
        return Ok((saved, text.to_string()));
    }
    let new = doc.to_string();
    let read = (install.read)(&new).map_err(|why| refused(format!("the settings would not read: {why}")))?;
    let started = (install.start)(&new, judging);
    if let Some(why) = unfit(&started) {
        return Err(refused(why));
    }
    for (path, value) in sets {
        // A key left out reads as what the engine takes for it, or as none.
        let asked = match (value, facts_of(&install.keys, path).map(|facts| &facts.default)) {
            (Some(value), _) => json_of(value.to_string().trim()),
            (None, Some(Fallback::Value { value })) => json_of(value),
            (None, _) => None,
        };
        if at(&read, path) != asked.as_ref() {
            return Err(refused(format!(
                "{} would not be as asked",
                path.iter().map(|part| key_text(part)).collect::<Vec<_>>().join(".")
            )));
        }
    }
    replace(&install.file, &new).map_err(|why| Refused(StatusCode::INTERNAL_SERVER_ERROR, why))?;
    let said = said.join("; ");
    let committed = match git_kept {
        None => false,
        Some(_) => {
            let (dir, name) = place(install).map_err(refused)?;
            let message = format!("{saying}: {said}");
            let commit = git(install, &dir, &["add", "--", &name])
                .and_then(|_| git(install, &dir, &["commit", "-q", "-m", &message, "--", &name]));
            if let Err(why) = commit {
                // Nothing half done is left: the file goes back to what it was, in the index too; what could not be
                // put back is said, and the file is not said to be as it was.
                let put_back = [
                    replace(&install.file, text).err().map(|e| format!("the file: {e}")),
                    (git(install, &dir, &["reset", "-q", "--", &name]).err()).map(|e| format!("the index: {e}")),
                ];
                let put_back: Vec<String> = put_back.into_iter().flatten().collect();
                return Err(Refused(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    not_committed(&why, &put_back),
                ));
            }
            true
        }
    };
    Ok((
        Saved {
            said,
            committed,
            held: started.held,
            not_in_force: None,
        },
        new,
    ))
}

/// What the owner is told of a change that could not be committed: that the file is as it was only where it could be put
/// back, in the file and in the index; else what could not be, and that it may not be.
fn not_committed(why: &str, put_back: &[String]) -> String {
    match put_back {
        [] => format!("the change could not be committed, and the file is as it was: {why}"),
        failed => format!(
            "the change could not be committed: {why}; and it could not be taken back, so the file may not be as it was: {}",
            failed.join("; ")
        ),
    }
}

/// The value written at a path, as TOML writes it; none where nothing is.
fn written_value(doc: &DocumentMut, path: &[String]) -> Option<String> {
    let mut item = doc.as_item();
    for part in path {
        item = item.as_table_like()?.get(part)?;
    }
    let mut value = item.as_value()?.clone();
    value.decor_mut().clear();
    Some(value.to_string().trim().to_string())
}

/// Sets the value at a path, keeping what is written round the value there; a table on the path the file leaves out
/// is added with a header of its own.
fn set(doc: &mut DocumentMut, path: &[String], value: Value) -> Result<(), String> {
    let (key, tables) = path.split_last().ok_or("no key is named")?;
    let mut table: &mut dyn TableLike = doc.as_table_mut();
    for part in tables {
        let item = table.entry(part).or_insert(toml_edit::table());
        table = item
            .as_table_like_mut()
            .ok_or_else(|| format!("{part} is written as a value, not a table"))?;
    }
    match table.get_mut(key) {
        Some(Item::Value(old)) => {
            let decor = old.decor().clone();
            *old = value;
            *old.decor_mut() = decor;
        }
        Some(_) => return Err(format!("{key} is written as a table, not a value")),
        None => {
            table.insert(key, Item::Value(value));
        }
    }
    Ok(())
}

/// Takes the key at a path out of the document, and each table that holds nothing then, outward from the key, so that no
/// header is left with no key under it.
fn unset(doc: &mut DocumentMut, path: &[String]) {
    let Some((key, tables)) = path.split_last() else {
        return;
    };
    let mut table: &mut dyn TableLike = doc.as_table_mut();
    for part in tables {
        match table.get_mut(part).and_then(Item::as_table_like_mut) {
            Some(inner) => table = inner,
            // No table on the path holds the key, so there is nothing to take out.
            None => return,
        }
    }
    table.remove(key);
    for depth in (1..=tables.len()).rev() {
        let mut parent: &mut dyn TableLike = doc.as_table_mut();
        for part in &tables[..depth - 1] {
            match parent.get_mut(part).and_then(Item::as_table_like_mut) {
                Some(inner) => parent = inner,
                None => return,
            }
        }
        let name = &tables[depth - 1];
        let empty = parent
            .get(name)
            .and_then(Item::as_table_like)
            .is_some_and(|inner| inner.is_empty());
        if empty {
            parent.remove(name);
        } else {
            return;
        }
    }
}

/// Writes the text as the file: into a file beside it first, which then takes its place, so that the file is never
/// half written.
fn replace(file: &Path, text: &str) -> Result<(), String> {
    let beside = file.with_extension("toml.writing");
    std::fs::write(&beside, text).map_err(|e| format!("{}: {e}", beside.display()))?;
    std::fs::rename(&beside, file).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(test)]
mod tests;
