//! The installation's settings: the owner, the projects the works are done in, each by its name with its repository
//! and where it is hosted, and how the agents are run. They are read from a TOML file, `install.toml` in the data
//! directory unless another is named; `install.sample.toml` beside the manifest of the crate `carry` says what each
//! key is. A key the file does not know is refused, as the flow's files refuse one, so that a misspelt key is not
//! silently left at nothing.
//!
//! A text the agents are given names a setting by its key between backticks, as `` `owner.language` ``, and is given
//! with the setting's value written beside the name: `agents/installation.toml` beside the flows names the
//! installation's settings the texts may name, and the installation holds each one's value ([`Settings::value`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod keys;
mod taking;

pub use taking::{Taken, Unfinished, refusal as taken_words, takes_away};

pub use keys::{Default as KeyDefault, Key, Kind, Listed, keys, page_keys};

use driver::{Budget, Policy, Warm};
use flow::CellSpec;
use flow::strict::Unknown;
use program::{Effort, Registry};
use serde::{Deserialize, Serialize};
use service::{Levels, LevelsFault};
use work::RanOn;

/// The settings as their file is written.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Settings {
    /// The owner, for whom the agents write what the owner reads.
    pub owner: Owner,
    /// The engine, which adds observations of its own. Left out, it names no project, which is refused with words.
    #[serde(default)]
    pub engine: Engine,
    /// Who every commit of the works is by, as author and as committer: the agents' commits and the engine's own, and
    /// the commit each work's merge lands on main. Left out, it names no one, which is refused with words.
    #[serde(default)]
    pub commits: Identity,
    /// The projects the works are done in, by the name the installation gives each: an item belongs to one of them,
    /// and its works run in that project's repository. Left out, there is none, which is refused with words.
    #[serde(default)]
    pub projects: BTreeMap<String, Project>,
    pub agents: Agents,
    pub items: Items,
    /// Where the copies of the database are kept off the machine, and how many are kept; with none, the copies stay
    /// on the machine alone, which shares the disk they are kept against losing.
    pub backup: Option<Backup>,
    /// The GitHub App the engine acts as on GitHub, which settings that put a project's repository or the copies there
    /// name; with none, nothing is done on GitHub.
    pub github_app: Option<GitHubApp>,
    /// How long work may be held up before `wf-agents wait` gives that as something to handle.
    #[serde(default)]
    pub wait: Wait,
    /// What is true of the installation's machines, which belongs to no project: a machine is one fact for every project
    /// that lists it.
    #[serde(default)]
    pub machines: Machines,
    /// How `wf-agents install` puts a new build in place on this machine.
    #[serde(default)]
    pub install: Install,
}

/// `[install]` of the settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Install {
    /// The code signing identity of the keychain that `codesign` signs each build with before it is put in place, so
    /// that macOS keeps the permissions it gave the program (docs/installing.md). Left out, the build is installed
    /// unsigned.
    pub signing_identity: Option<String>,
}

/// What `wf-agents install` reads of the settings to find the build: where the engine's own project is on GitHub, and
/// the App the engine acts as there. Every other key is the new program's to check (`settings check`, step 3 of the
/// install), so that a change of the settings' format by the new program does not keep the installed program from
/// installing it (decision a-new-build-is-installed-by-one-command).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct InstallNeeds {
    /// The project whose build is installed.
    #[serde(default)]
    pub engine: Engine,
    /// The projects, of which only the engine's own is read.
    #[serde(default)]
    pub projects: BTreeMap<String, InstallProject>,
    /// The GitHub App the engine reads GitHub as.
    pub github_app: Option<GitHubApp>,
    /// How the program is put in place.
    #[serde(default)]
    pub install: Install,
}

/// A project as the install reads it: its main branch and where it is on GitHub.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct InstallProject {
    pub main: String,
    pub github: Option<InstallGitHub>,
}

/// The project's repository on GitHub, as the install reads it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct InstallGitHub {
    pub repository: String,
    #[serde(default = "gh")]
    pub gh: String,
}

impl InstallNeeds {
    /// What the install needs, from the settings' file, however the rest of the file reads: why not, with the file's
    /// path, where the file cannot be read, is no TOML or lacks one of the keys the install needs.
    pub fn load(path: &Path) -> Result<InstallNeeds, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let read = flow::strict::text::<InstallNeeds>(&text);
        // The keys of the file that are not the install's are no fault of it.
        read.value.ok_or_else(|| {
            // default: a reading that gives no value always has the error that says why, and an empty one says nothing
            // of it.
            format!("{}: {}", path.display(), read.error.unwrap_or_default())
        })
    }
}

/// `[machines]` of the settings: what the owner says of the machines that the projects' `github.runners` list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Machines {
    /// The self-hosted runners' labels of the machines on which every job is dispatched by the engine, none by a push,
    /// a schedule, a pull request or a hand. On such a machine a measurement closes the machine from its request, waits
    /// for the engine's runs there to end and its workflow is told to take no gate; on any other self-hosted machine
    /// its workflow is told to take the machine's gate. Each is a label some project's `github.runners` lists, and none
    /// is `github`.
    #[serde(default)]
    pub engine_only: Vec<String>,
}

/// The owner of the installation.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Owner {
    /// The language the agents write in what the owner reads.
    pub language: String,
}

/// The engine's own part of the installation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Engine {
    /// The project of the observations the engine adds of itself, as for a work that ended and refused what happened
    /// to it. It names one of `projects`; there is no default, so that an installation does not put its own anomalies
    /// in a project by chance (decision the-engines-own-project-is-a-required-setting). Left out, it is empty, which
    /// is refused.
    #[serde(default)]
    pub project: String,
}

/// Who a commit is by, as git writes its author and its committer: a name and an email address. The installation's
/// `[commits]` names the one every commit of the works is by (decision every-commit-is-by-the-installations-identity);
/// there is no default, so that no commit is made as someone the owner did not name. Left out, both are empty, which is
/// refused.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Identity {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub email: String,
}

impl Identity {
    /// The identity as git writes it in a commit and in its log: `Name <email>`.
    pub fn written(&self) -> String {
        format!("{} <{}>", self.name, self.email)
    }

    /// What is wrong with it as the installation's `[commits]`, each in words with its key: a name or an address that
    /// is missing, or that git would not write as it is, so that no commit would ever be by it: one that begins or ends
    /// with a character git drops there ([`dropped_at_an_end`]), or that holds an angle bracket or a control character,
    /// which git drops or no one means.
    fn wrong(&self) -> Vec<String> {
        let mut wrong = Vec::new();
        for (key, value) in [("name", &self.name), ("email", &self.email)] {
            if value.trim().is_empty() {
                wrong.push(format!(
                    "commits.{key}: missing. Every commit of the works is by the installation's [commits], its name and \
                     its email, as author and as committer: write both, as install.sample.toml shows."
                ));
            } else if value.starts_with(dropped_at_an_end)
                || value.ends_with(dropped_at_an_end)
                || value.contains(['<', '>'])
                || value.chars().any(char::is_control)
            {
                wrong.push(format!(
                    "commits.{key}: {value:?} is not what git would write as a commit's author: git drops a space, a \
                     control character and any of , : ; \" ' \\ at either end, and an angle bracket or a line's end \
                     anywhere"
                ));
            }
        }
        wrong
    }
}

/// Whether git drops the character where it stands at either end of a name or an address it writes as a commit's
/// author or committer: a space or any character below it, and `,` `:` `;` `<` `>` `"` `'` and a backslash (`crud` in
/// git's `ident.c`).
fn dropped_at_an_end(c: char) -> bool {
    c <= ' ' || matches!(c, ',' | ':' | ';' | '<' | '>' | '"' | '\'' | '\\')
}

/// The copies of the database kept off the machine: in a private repository on GitHub, as assets of a release.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Backup {
    /// The private repository on github.com, as `owner/name`, which the engine reaches as its GitHub App
    /// (`github_app`). It is not the project's repository nor the data directory's remote: the database holds
    /// everything said to every agent.
    pub repository: String,
    /// How many copies are kept, the newest, on the machine and off it.
    #[serde(default = "backup_keep")]
    pub keep: usize,
    /// The `gh` command line, or a path to it.
    #[serde(default = "gh")]
    pub gh: String,
}

/// How many copies are kept where the settings do not say.
pub const KEEP: usize = 7;

fn backup_keep() -> usize {
    KEEP
}

impl Backup {
    /// What is wrong with these settings, each in words with its key.
    fn wrong(&self) -> Vec<String> {
        let mut wrong = Vec::new();
        let parts: Vec<&str> = self.repository.split('/').collect();
        if !(parts.len() == 2 && parts.iter().all(|p| !p.is_empty())) {
            wrong.push(format!(
                "backup.repository: a repository is named as owner/name, not {:?}",
                self.repository
            ));
        }
        if self.keep == 0 {
            wrong.push("backup.keep: at least one copy is kept".to_string());
        }
        wrong
    }
}

/// The GitHub App the engine acts as on GitHub: every call it makes there, through `gh` and through git over HTTPS,
/// is given a token of the App's installation, which the engine gets with the App's private key.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct GitHubApp {
    /// The App's id, as GitHub shows it on the App's page (App ID).
    pub app_id: u64,
    /// The id of the App's installation on the account that holds the repositories the engine reaches.
    pub installation_id: u64,
    /// The App's private key, the file GitHub made for it, by its absolute path on this machine.
    pub private_key: PathBuf,
}

impl GitHubApp {
    /// Why the App's private key cannot be read, in words with its key; none where it is a file that opens. The engine
    /// refuses to start with a key that cannot be, and says so as the settings are checked, and as it starts.
    pub fn key_fault(&self) -> Option<String> {
        let key = &self.private_key;
        let unreadable = |why: String| {
            Some(format!(
                "github_app.private_key: the private key of the engine's GitHub App cannot be read at {}: {why}",
                key.display()
            ))
        };
        match std::fs::metadata(key) {
            Err(e) => return unreadable(e.to_string()),
            Ok(found) if !found.is_file() => return unreadable("it is no file".to_string()),
            Ok(_) => {}
        }
        match std::fs::File::open(key) {
            Err(e) => unreadable(e.to_string()),
            Ok(_) => None,
        }
    }

    /// What is wrong with these settings, each in words with its key.
    fn wrong(&self) -> Vec<String> {
        let mut wrong = Vec::new();
        if self.app_id == 0 {
            wrong.push("github_app.app_id: an App's id is a number above 0".to_string());
        }
        if self.installation_id == 0 {
            wrong.push("github_app.installation_id: an installation's id is a number above 0".to_string());
        }
        if !self.private_key.is_absolute() {
            wrong.push(format!(
                "github_app.private_key: the key is named by its absolute path, not {:?}",
                self.private_key
            ));
        }
        wrong
    }
}

/// A minute, in milliseconds.
const MINUTE: u64 = 60_000;

/// What `wf-agents wait` goes by, in minutes: how long a work may hold its project's turn to check and merge, its round
/// or call under way, while other works wait for the turn, before that is something to handle; how long a round or call
/// may wait for a runner before that is something to handle; and how long a measurement may wait for its turn on its
/// machine before that is something to handle.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Wait {
    #[serde(default = "turn_minutes")]
    pub turn_minutes: u64,
    #[serde(default = "queued_minutes")]
    pub queued_minutes: u64,
    #[serde(default = "machine_minutes")]
    pub machine_minutes: u64,
}

impl Default for Wait {
    fn default() -> Self {
        Wait {
            turn_minutes: turn_minutes(),
            queued_minutes: queued_minutes(),
            machine_minutes: machine_minutes(),
        }
    }
}

fn turn_minutes() -> u64 {
    30
}

fn queued_minutes() -> u64 {
    15
}

fn machine_minutes() -> u64 {
    60
}

impl Wait {
    /// How long a turn may be held so, how long a round may wait for a runner, and how long a measurement may wait for
    /// its machine, in milliseconds.
    pub fn ms(&self) -> (u64, u64, u64) {
        let ms = |minutes: u64| minutes.saturating_mul(MINUTE);
        (ms(self.turn_minutes), ms(self.queued_minutes), ms(self.machine_minutes))
    }
}

/// A project whose works are done, as this machine has it: a local git repository, its main branch, and where it is
/// hosted. What is the project's own, such as the command that checks it, is in its declaration.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Project {
    /// The repository's own checkout: works branch from its main branch, and are merged into it here.
    pub repo: PathBuf,
    /// The name of the main branch.
    pub main: String,
    /// How many agents' rounds of the project's works run at once: a work takes a slot of its own project, and a slot
    /// of the project that comes free goes to the project's works that wait for one, so that no project's works wait
    /// for another's. It may be 0: then no round that takes a slot runs, and of the project's agents only its architect
    /// does, whose rounds take none. There is no default: left out, it is none, which is refused with words that name
    /// the project.
    #[serde(default)]
    pub slots: Option<usize>,
    /// The keys of the repository's own configuration that could make git run a program and that the acts are to let
    /// be, each a whole key or a beginning followed by `*`: `filter.lfs.*` for a repository that needs Git LFS.
    #[serde(default)]
    pub allowed_config: Vec<String>,
    /// Where the repository is on GitHub, which then carries out the acts of the project's works; with none, the local
    /// repository does.
    pub github: Option<GitHub>,
    /// The words of each of the engine's commits: not in the settings, but in `agents/commits.toml` beside the flows,
    /// put here as the carriers are made (`carry::carry`).
    #[serde(skip)]
    pub commits: flow::agents::Commits,
    /// Who every commit of the works is by: not in the project's table, but the installation's `[commits]`, put here
    /// as the carriers are made (`carry::carry`). The carriers read it at each use, and a change of the settings
    /// replaces it in place.
    #[serde(skip)]
    pub identity: Shared<Identity>,
    /// `allowed_config` as the carriers read it at each use: a change of the settings replaces it in place. Made of
    /// `allowed_config` as the settings are read.
    #[serde(skip)]
    pub allowed: Shared<Vec<String>>,
}

/// A value the carriers of a project read each time they use it, that a change of the settings, put in force while the
/// engine runs, replaces in place: every clone of a project shares the one cell, so that a use reads one value and a
/// replacement is seen by the uses that begin after it.
pub struct Shared<T>(Arc<service::Swap<T>>);

impl<T> Shared<T> {
    /// A cell that holds this value.
    pub fn new(value: T) -> Shared<T> {
        Shared(service::Swap::new(value))
    }

    /// The value the cell holds now, which a use takes once and keeps to its end.
    pub fn get(&self) -> Arc<T> {
        self.0.get()
    }

    /// Holds this value in place of the one held, in every clone.
    pub fn set(&self, value: T) {
        self.0.set(value);
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(self.0.clone())
    }
}

impl<T: Default> Default for Shared<T> {
    fn default() -> Self {
        Shared::new(T::default())
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.get().fmt(f)
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        *self.get() == *other.get()
    }
}

impl<T: Eq> Eq for Shared<T> {}

/// The project's repository on GitHub: the works' branches are pushed there, checked by its CI, which the engine runs
/// by hand on the commit to merge, and merged by GitHub through a pull request each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct GitHub {
    /// The repository on github.com, as `owner/name`; the project's `repo` is a clone of it.
    pub repository: String,
    /// The clone's name for the repository on GitHub: main's head is fetched to `refs/remotes/<remote>/<main>`.
    #[serde(default = "origin")]
    pub remote: String,
    /// How many minutes a run of a workflow may be unlisted, or wait for a runner (the run not taken, or the jobs of a
    /// started run not taken), before the engine asks whether a runner of the workflow's kind is online; it asks again
    /// after each further such time while one is. A run unlisted so long is taken never to have started. A run that
    /// waits where none is online, or where that cannot be told, is cancelled where no job of it has started, and the
    /// check fails its round in passing, or the agents' tool says so; one a job of which has started is not, and its
    /// wait counts in the time it may take until one is online. GitHub's own machines count as online.
    #[serde(default = "start_minutes")]
    pub start_minutes: u64,
    /// The `gh` command line, or a path to it.
    #[serde(default = "gh")]
    pub gh: String,
    /// The runners the repository has, by the name a workflow's `runner` in the project's declaration gives them:
    /// `github` for GitHub's own machines, and the label of each self-hosted runner registered for it. A workflow that
    /// runs on another is not run.
    #[serde(default = "runners")]
    pub runners: Vec<String>,
    /// Where this installation can run the project's named tests and checks directly.
    pub direct: Option<Direct>,
}

/// Projects that use the same ssh name share its slots.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Direct {
    pub ssh: String,
    pub slots: usize,
    #[serde(default = "reach_slots")]
    pub reach_slots: usize,
}

fn reach_slots() -> usize {
    2
}

fn runners() -> Vec<String> {
    vec!["github".to_string()]
}

fn origin() -> String {
    "origin".to_string()
}

fn start_minutes() -> u64 {
    10
}

fn gh() -> String {
    "gh".to_string()
}

/// How the agents are run.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Agents {
    /// What is the installation's of each agents' program it may run its rounds with, by the program's name: a round
    /// runs with the program of the account it runs under (decision `the-program-follows-the-account-in-use`), and an
    /// account can be added for a program that has a table here.
    pub programs: BTreeMap<String, Program>,
    /// The levels of work, by name: an item's level chooses the model and the reasoning effort its agents' rounds are run
    /// with, which each program names for itself ([`Program::models`], [`Program::efforts`]).
    pub levels: BTreeMap<String, Level>,
    /// The highest level one round may run at, by its name among the levels: a round of a line that runs above its
    /// item's level goes no higher. It is no lower than `items.highest_level`, so that a round of an item at its
    /// highest level can run at it; with none, the top level.
    pub highest_level: Option<String>,
    /// The names of the variables of the engine's environment the program is given beside those it is always given
    /// (`PATH`, `USER`, `LANG` and `LC_*`, `TMPDIR`, `TERM`, `SHELL`; its `HOME` is the engine's own, empty, and a work's
    /// start is given the work's own `TMPDIR`). The
    /// carrier's own variables, `HOME` and the ones `gh` takes a login from among them, are refused, and so is a
    /// credential a program takes above an account's token, an API key among them: the program runs under no
    /// credential but the owner's accounts. Each is checked against every program the settings name, so that another
    /// program can be taken into use without the variables changing.
    #[serde(default)]
    pub env: Vec<String>,
    /// The subagents an agent may start within its round; given where a text names `agents.subagents.most`.
    #[serde(default)]
    pub subagents: Subagents,
    /// What a work's rounds may spend in all, in dollars, before the work waits for the owner; with none, no limit.
    pub work_budget_usd: Option<f64>,
    /// What each letting-on of a work the engine paused for its budget allows it beyond what it had spent by then, in
    /// dollars, so that a work let on has room to go on and does not wait for the owner again at its next round.
    #[serde(default = "let_on_allowance")]
    pub let_on_allowance_usd: f64,
}

/// What a letting-on allows a work beyond what it had spent where the settings name no number, in dollars.
fn let_on_allowance() -> f64 {
    20.0
}

/// The subagents an agent may start within its round for chores, such as reading documents or searching code, which
/// the agent is told.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Subagents {
    /// How many at most in one round; 3 where none is given.
    #[serde(default = "most_subagents")]
    pub most: u32,
}

impl Default for Subagents {
    fn default() -> Subagents {
        Subagents { most: most_subagents() }
    }
}

fn most_subagents() -> u32 {
    3
}

impl Agents {
    /// What is wrong with these settings of the agents, each in words with its key, as the programs registered say:
    /// a table of a program that is none of them; and, of each program the settings name, what is wrong with its own
    /// table ([`Program::wrong`]) and a variable of the program's environment that is the carrier's own or a credential
    /// the program takes above an account's token.
    fn wrong(&self, programs: &Registry) -> Vec<String> {
        let mut wrong = Vec::new();
        let names = programs.names().collect::<Vec<_>>().join(", ");
        for (name, settings) in &self.programs {
            let Some(program) = programs.get(name) else {
                wrong.push(format!(
                    "agents.programs.{name}: there is no agents' program named so; the engine runs its rounds with one \
                     of {names}"
                ));
                continue;
            };
            wrong.extend(settings.wrong(name, program.as_ref(), &self.levels));
        }
        // The carrier's own variables are given by the carrier alone, and a credential a program takes above the token
        // by none (decision no-default-credential): of every program the settings name, so that taking another into
        // use changes nothing here.
        let named: Vec<&Arc<dyn program::Program>> =
            (self.programs.keys()).filter_map(|name| programs.get(name)).collect();
        let own = |variable: &str| {
            (named.iter()).any(|program| {
                variable == program.token()
                    || program.directory() == Some(variable)
                    || program.variables().iter().any(|(own, _)| own == variable)
            }) || variable == crate::cli::HOME
                || crate::cli::COMMIT_IDENTITY.contains(&variable)
        };
        for variable in self.env.iter().filter(|variable| own(variable)) {
            wrong.push(format!(
                "agents.env: {variable} is the carrier's own, which it gives the program itself"
            ));
        }
        for variable in (self.env.iter()).filter(|variable| named.iter().any(|program| program.credential(variable))) {
            wrong.push(format!(
                "agents.env: {variable} gives the agents' program a credential it takes above an account's token, and \
                 it runs under no credential but the owner's accounts: take it out, and add the account on the \
                 Settings view"
            ));
        }
        // The owner's login of `gh` is under his home, which the program is not given, and a variable that names it or
        // carries a token would give it back (decision agents-have-a-home-of-their-own).
        for variable in self
            .env
            .iter()
            .filter(|variable| crate::cli::GITHUB_LOGIN.contains(&variable.as_str()))
        {
            wrong.push(format!(
                "agents.env: {variable} gives the agents' program a GitHub login, or where to find one, and the \
                 agents act on GitHub through the engine alone: take it out"
            ));
        }
        // What every agent is refused, and the heavy commands of each project's declaration, are checked as the
        // engine starts, beside the flows and the declarations it reads (`permissions::faults`,
        // `permissions::heavy_faults`), and the heavy commands again for each declaration it reads after main moves.
        wrong
    }
}

/// What is the installation's of an agents' program, as a table `[agents.programs.<name>]` names it: the command that
/// starts it, the model, reasoning effort and compaction override of each level, when a session that waits
/// is kept warm, and, for a program that reports no cost, what each model's tokens cost. Each is checked against what
/// the program itself takes ([`program::Program`]), so that one program's numbers never stand for another's.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Program {
    /// The command that starts the program: its name, or a path to it.
    pub command: String,
    /// The model of each level, by the level's name, as the program takes a model's name.
    pub models: BTreeMap<String, String>,
    /// The reasoning effort of each level, by the level's name: every round at the level runs at it. It is set beside the
    /// model because an effort of one name is not the same thinking on another model.
    pub efforts: BTreeMap<String, Effort>,
    /// Overrides for ordinary sessions. A missing level uses the model's own compaction policy.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub compact_at: BTreeMap<String, u64>,
    /// How long after a session's last call a line that waits has it sent a keep-warm ping, in minutes: before the
    /// program's prompt cache lets it go, time for the ping and a few tries again a minute apart. How many keep-warm
    /// pings a wait is worth is not set here: it follows from the prices of the session's model, as the work's own
    /// reports of its calls tell them. Of a program that keeps no cache, no session is kept warm.
    #[serde(default = "warm_minutes")]
    pub warm_minutes: u64,
    /// What each model's tokens cost, by the model's name as the program takes it, for a program that reports no cost
    /// of its rounds ([`program::Program::reports_cost`]): every level's model has its prices, and a round's cost is
    /// its calls' tokens at them. A program that reports its cost is given none: its own reports price its calls
    /// (decision `a-cost-not-reported-is-priced-from-reports-or-not-known`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prices: BTreeMap<String, ModelPrices>,
}

/// What a model's tokens cost, in dollars a million tokens: one sent fresh, one read from the prompt cache, and one
/// that comes back, as the service's page of prices gives them.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct ModelPrices {
    pub input: f64,
    pub cached: f64,
    pub output: f64,
}

impl ModelPrices {
    /// The prices as a call is priced at them: dollars a million tokens are millionths of a dollar a token.
    pub fn prices(&self) -> driver::prices::Prices {
        driver::prices::Prices {
            input: self.input,
            read: self.cached,
            output: Some(self.output),
        }
    }
}

fn warm_minutes() -> u64 {
    55
}

impl Program {
    /// What is wrong with the table of the program `name`, `program`, each in words with its key: a command that names
    /// nothing; a level with no model or no effort, either for no level, or a model the program does not take; a context the program
    /// does not compact at; and a ping no earlier than the program's prompt cache lets a session go.
    fn wrong(&self, name: &str, program: &dyn program::Program, levels: &BTreeMap<String, Level>) -> Vec<String> {
        let key = format!("agents.programs.{name}");
        let mut wrong = Vec::new();
        if self.command.trim().is_empty() {
            wrong.push(format!("{key}.command: names the command that starts the program"));
        }
        for level in levels.keys().filter(|level| !self.models.contains_key(*level)) {
            wrong.push(format!("{key}.models: level {level:?} has no model"));
        }
        for (level, model) in &self.models {
            if !levels.contains_key(level) {
                wrong.push(format!("{key}.models.{level}: there is no level {level:?}"));
            } else if !program.knows_model(model) {
                wrong.push(format!("{key}.models.{level}: {name} takes no model named {model:?}"));
            }
        }
        for level in levels.keys().filter(|level| !self.efforts.contains_key(*level)) {
            wrong.push(format!("{key}.efforts: level {level:?} has no reasoning effort"));
        }
        for level in self.efforts.keys().filter(|level| !levels.contains_key(*level)) {
            wrong.push(format!("{key}.efforts.{level}: there is no level {level:?}"));
        }
        let (least, most) = program.compact_range();
        for (level, settings) in levels {
            if let Some(at) = settings.new_session_at
                && !(least..=most).contains(&at)
            {
                wrong.push(format!(
                    "agents.levels.{level}.new_session_at: {name} takes between {least} and {most} tokens"
                ));
            }
        }
        for (level, at) in &self.compact_at {
            if !levels.contains_key(level) {
                wrong.push(format!("{key}.compact_at.{level}: there is no level {level:?}"));
            } else if !(least..=most).contains(at) {
                wrong.push(format!(
                    "{key}.compact_at.{level}: {name} compacts a session within {least} and {most} tokens"
                ));
            }
        }
        if program.reports_cost() {
            if !self.prices.is_empty() {
                wrong.push(format!(
                    "{key}.prices: {name} reports what its rounds cost, which prices its calls: take the prices out"
                ));
            }
        } else {
            // Each model once, whichever levels name it.
            let unpriced: std::collections::BTreeSet<&String> = (self.models.values())
                .filter(|model| !self.prices.contains_key(*model))
                .collect();
            for model in unpriced {
                wrong.push(format!(
                    "{key}.prices: {name} reports no cost, and the model {model:?} has no prices: write its input, \
                     cached and output prices, in dollars a million tokens, as [{key}.prices.\"{model}\"]"
                ));
            }
            for (model, prices) in &self.prices {
                let all = [prices.input, prices.cached, prices.output];
                if !all.iter().all(|p| p.is_finite() && *p >= 0.0) {
                    wrong.push(format!(
                        "{key}.prices.{model:?}: a price is a number of dollars a million tokens, none below nothing"
                    ));
                }
            }
        }
        if let Some(cache) = program.cache_ms()
            && self.warm_minutes.saturating_mul(MINUTE) >= cache
        {
            wrong.push(format!(
                "{key}.warm_minutes: a session is pinged before the cache lets it go, which {name} does {} minutes \
                 after its last call",
                cache / MINUTE
            ));
        }
        wrong
    }
}

/// A level of work: what work it is for. The model its rounds are run with is each program's
/// ([`Program::models`]).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Level {
    /// What work the level is for, in words for whoever gives an item its level.
    pub desc: String,
    /// One limit for all programs. Lines marked `anew_at_limit` keep the session when this is unset.
    pub new_session_at: Option<u64>,
}

/// How items are given their level.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Items {
    /// The level an item is added at where it is given none, by its name among the levels.
    pub default_level: String,
    /// The level of an item on a flow whose items stand at a root (`root = true`): a project's root, whose work is its
    /// architect. It is added at this level where it is given none and is refused at another, by its name among the
    /// levels, at most the highest an item may be at. There is no default: the installation names it.
    pub root_level: String,
    /// The highest level an item may be at, by its name among the levels: an item above it is refused as it is added;
    /// with none, the top level. A round's own highest is `agents.highest_level`.
    pub highest_level: Option<String>,
    /// The most words an item's title may have, as `service::word_count` counts them: a Chinese character counts as a
    /// word. A title is held to it when it is made or changed; a title already there is not counted again. There is no
    /// default: the installation names the number.
    pub title_max: u32,
    /// How many open children an item may have before an act that gives it more is warned of: an item's children are
    /// the items whose main dependency is on it, which the page draws under it, and a child is open while its work has
    /// neither merged nor been cancelled. An act that leaves an item with more than this, and more than it had, is done,
    /// and its reply says so. There is no default: the installation names the number.
    pub children_warn: u32,
    /// The most open children an act may leave an item with: an act that leaves one with more, and more than it had, is
    /// refused. There is no default: the installation names the number.
    pub children_max: u32,
}

impl Items {
    /// How many open children an act may leave an item with, as these settings say.
    pub fn children(&self) -> service::Children {
        service::Children {
            warn: self.children_warn as usize,
            most: self.children_max as usize,
        }
    }
}

/// What the settings are told where they name `github.runs_on_before_branches`, which the engine no longer reads.
const BEFORE_BRANCHES: &str = "github.runs_on_before_branches: this setting was removed, as the engine no longer pushes \
     the code before a change to branches of its own; delete the line";

/// What the settings are told where they name `github.fast`, which the project declares now.
const FAST_MOVED: &str = "github.fast: the fast workflow is the project's, not the installation's: it is declared in the \
     project's wf-agents.toml as [ci.fast] (workflow, runners, the inputs, results, and `checks` for named_checks), \
     and its separators are gone, for a test's name is the one its results give it; delete the table, and name in \
     github.runners the runners this installation has";

/// What the settings are told where they name `wait.again_minutes`, which the engine no longer reads.
const AGAIN_GONE: &str = "wait.again_minutes: this setting was removed, as `wf-agents wait` gives each thing when the mark \
     it is asked with has not seen it, and never again for the time that passes; delete the line";

/// What the settings are told where they name `github.log`, which the engine no longer reads.
const LOG_GONE: &str = "github.log: the engine reads no log by a project's patterns: a test's result and what it said \
     come from the JUnit its workflow uploads, and a job that failed with no test of its own to say why is given the end \
     of its failed step, read in the same way for every project; delete the table";

/// What the settings are told where they name `github.checks`, which the project's full workflows are now.
const CHECKS_MOVED: &str = "github.checks: the checks that count are the jobs of the project's full workflows, declared in \
     the project's wf-agents.toml as [ci.full] (workflows, runner, too_long), which the check before a merge runs \
     on the commit to merge; delete the line";

/// What the settings are told where a project's table for GitHub or the copies' table names `token_env`, the variable
/// that once held the engine's token for GitHub, `{key}` the table.
const TOKEN_GONE: &str = "{key}.token_env: the engine acts on GitHub as its GitHub App, with the tokens it gets for the \
     App's installation, and reads no token from its environment: delete the line, and name the App in a table \
     [github_app] with app_id, installation_id and private_key, as install.sample.toml shows";

/// What the settings are told where they name no App and a project's repository or the copies are on GitHub, `{key}`
/// the table that puts them there.
const NO_APP: &str = "github_app: [{key}] is on GitHub, where the engine acts as its GitHub App, and the settings name \
     none: add a table [github_app] with app_id, installation_id and private_key, as install.sample.toml shows";

/// What the settings are told where they hold `[project]` or `[github]`, the tables of the one project an installation
/// once had, `{key}` the one they hold.
const ONE_PROJECT: &str = "{key}: an installation names each of its projects now, and [{key}] is a project's: write \
     [project] as [projects.<name>] and [github] as [projects.<name>.github], <name> the name the project is known \
     by; install.sample.toml shows them.";

/// What the settings are told where they name `agents.model`, the one model every round once ran on.
const ONE_MODEL: &str = "agents.model: rounds no longer run on one model: each item has a level, and each agents' \
     program names its model for each level. Take out agents.model; add a table [agents.levels.<name>] with desc for \
     each level, a model and a reasoning effort for each level in [agents.programs.<program>.models] and \
     [agents.programs.<program>.efforts], and a table [items] with \
     default_level, the level an item is added at where it is given none, root_level, the level of a project's \
     root item, and, if you like, highest_level. \
     install.sample.toml shows them.";

/// What the settings are told where they name a key that is an agents' program's own, which each program's table
/// holds now: `agents.command` and the model of a level, `{key}` and `{place}` the key they hold and where it goes.
const PROGRAMS_OWN: &str = "{key}: this is the agents' program's own, and each program the installation may run its \
     rounds with has a table of its own now: write it as {place} in [agents.programs.<program>], <program> the name of \
     the program. install.sample.toml shows them.";

/// What the settings are told where they name `agents.program`, the one program every round once ran with.
const PROGRAM_FOLLOWS_ACCOUNT: &str = "agents.program: a round runs with the program of the account it runs under, so \
     no setting names a program for every round: take agents.program out of [agents], and to run the rounds with \
     another program, take an account added for it as the one in use (Use, in the Settings view), which needs a table \
     [agents.programs.<program>] here. install.sample.toml shows the tables.";

/// The model a try of the program of this name ran on, by the name the program gives the model whatever it writes
/// beside it ([`program::Program::model_of`]); by the name the try recorded where no program of the name is
/// registered.
pub fn model_id(programs: &Registry, program: &str, model: &str) -> String {
    match programs.get(program) {
        Some(program) => program.model_of(model).to_string(),
        None => model.to_string(),
    }
}

/// The agents' programs the rounds are run with: every one the engine's binary registers, by which each try is read
/// with the program it ran with. A round, fork and ping runs with the program of the account it runs under.
#[derive(Clone)]
pub struct Programs {
    registered: Registry,
}

impl Programs {
    /// The programs the engine's binary registers.
    pub fn new(registered: Registry) -> Programs {
        Programs { registered }
    }

    /// Every program the engine's binary registers.
    pub fn registered(&self) -> &Registry {
        &self.registered
    }
}

/// How the service a program calls prices a model's tokens, as the driver judges the work's reports by.
pub fn shape(shape: program::PriceShape) -> driver::prices::Shape {
    driver::prices::Shape {
        written: shape.written_long,
        output: shape.output,
        read_most: shape.read_most,
    }
}

/// What the settings are told where they name `sessions.cache_minutes`, how long the agents' program keeps a session
/// in its prompt cache, which the program itself says now.
const CACHE_GONE: &str = "sessions.cache_minutes: how long the agents' program keeps a session in its prompt cache is \
     the program's to say, not a setting: take the key out of [sessions].";

/// What the settings are told where they name `sessions.keep_warm` or `sessions.warm_while_paused`, the keys that once
/// said whether the sessions of works that wait are kept warm, `{key}` the one they hold.
const KEEPING_WARM: &str = "sessions.{key}: whether the sessions of works that wait are kept warm is the engine's own \
     state now, which the owner switches on their page and which takes effect at once, not a setting read as the \
     engine starts: take the key out of [sessions].";

/// What the settings are told where they name `sessions.context_limit`, where the context at which a session is
/// compacted once was.
const CONTEXT_LIMIT: &str = "sessions.context_limit: the number is the context at which the agents' program compacts a \
     line's session, and nothing is limited by it: write it as compact_at.<level> in [agents.programs.<program>], for each \
     level.";

/// What the settings are told where a program's table gives one context to compact every session at, which each level
/// gives now, `{name}` the program's.
const COMPACT_AT_BY_LEVEL: &str = "agents.programs.{name}.compact_at: each level's model has a context window of its \
     own, so the context at which a session is compacted is given for each level: write a table \
     [agents.programs.{name}.compact_at] with each level's number, by the level's name, as install.sample.toml shows.";

/// What the settings are told where they name `agents.slots`, the one number of slots every project once shared.
const ONE_SLOTS: &str = "agents.slots: the slots are no longer shared by every project: each project has its own, \
     so that no project's works wait for another's. Take agents.slots out of [agents], and write slots in each table \
     [projects.<name>], as install.sample.toml shows.";

/// What the settings are told where they name `agents.owner_language`, where the owner's language once was.
const OWNER_LANGUAGE: &str = "agents.owner_language: the owner's language is the owner's, not the agents': take it \
     out of [agents] and write it as language in a table [owner], as install.sample.toml shows.";

/// What the settings are told where they name `agents.config_dir`, where the program's directory of settings and
/// sessions once was named.
const CONFIG_DIR_MOVED: &str = "agents.config_dir: the engine keeps the agents' program's directory of settings and \
     sessions itself, at profile/ in the data directory, and gives it as {variable}: move the directory there, \
     so that the works' sessions go on, and take agents.config_dir out of [agents].";

/// The settings file's name in the data directory.
pub const FILE: &str = "install.toml";

/// What reading the text of the settings gave: the settings where the text fits their shape, and every fault of it, in
/// words, the settings' own values' faults beside the faults of the file's keys.
#[derive(Debug)]
pub struct Reading {
    /// The settings; none where the text is no TOML or does not fit their shape.
    pub settings: Option<Settings>,
    /// Every fault, each in words with its key; none where the settings are right.
    pub faults: Vec<String>,
    /// The text that was read, as it was; none where a file could not be read.
    pub text: Option<String>,
}

/// The keys of the file that the settings do not have and that no notice tells of, within this key that they do not have:
/// the key itself where no notice covers it or a key within it, none where one covers it, and where a notice covers
/// only keys within it, as a table of retired keys, each key within it that no notice covers, by its place.
fn untold(table: Option<&toml::Table>, unknown: &Unknown, covered: &[String]) -> Vec<Unknown> {
    fn within(path: &str, covered: &[String]) -> bool {
        let inside = format!("{path}.");
        covered.iter().any(|key| key.starts_with(&inside))
    }
    fn walk(table: &toml::Table, at: &str, covered: &[String], into: &mut Vec<Unknown>) {
        for (key, value) in table {
            let path = format!("{at}.{key}");
            if covered.contains(&path) {
                continue;
            }
            match value.as_table() {
                Some(inner) if within(&path, covered) => walk(inner, &path, covered, into),
                _ => into.push(Unknown { path, key: key.clone() }),
            }
        }
    }
    let path = unknown.path.as_str();
    if covered
        .iter()
        .any(|key| key == path || path.starts_with(&format!("{key}.")))
    {
        return Vec::new();
    }
    // The table the key names, found by its keys joined by `.`; none where it is no table, as where a key holds a dot.
    let mut inner = table;
    for key in path.split('.') {
        inner = inner.and_then(|table| table.get(key)).and_then(toml::Value::as_table);
    }
    match inner {
        Some(inner) if within(path, covered) => {
            let mut said = Vec::new();
            walk(inner, path, covered, &mut said);
            said
        }
        _ => vec![unknown.clone()],
    }
}

/// What the settings are told of the keys an older installation wrote that they no longer have, each key present said
/// once, in the order the checks go; and the path of each, so that it is not said again as a key the settings do not
/// have.
fn retired(table: Option<&toml::Table>, programs: &Registry) -> (Vec<String>, Vec<String>) {
    fn has(table: Option<&toml::Table>, key: &str) -> bool {
        table.is_some_and(|table| table.contains_key(key))
    }
    #[derive(Default)]
    struct Told {
        said: Vec<String>,
        covered: Vec<String>,
    }
    impl Told {
        fn of(&mut self, path: impl Into<String>, words: impl Into<String>) {
            self.covered.push(path.into());
            self.said.push(words.into());
        }
    }
    let agents = table.and_then(|t| t.get("agents")).and_then(|a| a.as_table());
    let sessions = table.and_then(|t| t.get("sessions")).and_then(|s| s.as_table());
    let mut told = Told::default();
    // Settings written when every round ran on one model would be refused for that key, then for each table they lack:
    // what replaces it is said at once.
    if has(agents, "model") {
        told.of("agents.model", ONE_MODEL);
    }
    if has(agents, "owner_language") {
        told.of("agents.owner_language", OWNER_LANGUAGE);
    }
    if has(agents, "slots") {
        told.of("agents.slots", ONE_SLOTS);
    }
    if has(agents, "program") {
        told.of("agents.program", PROGRAM_FOLLOWS_ACCOUNT);
    }
    if has(agents, "config_dir") {
        // The directory was the program's that ran every round then, as no other program was.
        // default: the empty variable name only words a message.
        let variable = programs.earlier().directory().unwrap_or_default();
        told.of("agents.config_dir", CONFIG_DIR_MOVED.replace("{variable}", variable));
    }
    for key in ["keep_warm", "warm_while_paused"] {
        if has(sessions, key) {
            told.of(format!("sessions.{key}"), KEEPING_WARM.replace("{key}", key));
        }
    }
    if has(sessions, "context_limit") {
        told.of("sessions.context_limit", CONTEXT_LIMIT);
    }
    if has(sessions, "cache_minutes") {
        told.of("sessions.cache_minutes", CACHE_GONE);
    }
    // A program's own keys, where settings written before each program had a table hold them.
    let own = |told: &mut Told, key: String, place: &str| {
        told.of(
            key.clone(),
            PROGRAMS_OWN.replace("{key}", &key).replace("{place}", place),
        );
    };
    if has(agents, "command") {
        own(&mut told, "agents.command".to_string(), "command");
    }
    let levels = agents.and_then(|a| a.get("levels")).and_then(|l| l.as_table());
    for (name, level) in levels.into_iter().flatten() {
        if level.as_table().is_some_and(|level| level.contains_key("model")) {
            own(&mut told, format!("agents.levels.{name}.model"), "models.<level>");
        }
    }
    if has(sessions, "compact_at") {
        own(&mut told, "sessions.compact_at".to_string(), "compact_at.<level>");
    }
    if has(sessions, "warm_minutes") {
        own(&mut told, "sessions.warm_minutes".to_string(), "warm_minutes");
    }
    // A program's one context to compact at, where settings written before each level had its own hold it.
    let tables = agents.and_then(|a| a.get("programs")).and_then(|p| p.as_table());
    for (name, program) in tables.into_iter().flatten() {
        if program.get("new_session_at").is_some() {
            let path = format!("agents.programs.{name}.new_session_at");
            told.of(path.clone(), format!(
                "{path}: remove this table. To start fresh, set new_session_at in [agents.levels.<level>] for all programs. Leave it out to continue after compaction."
            ));
        }
        if program.get("compact_at").is_some_and(|at| at.is_integer()) {
            told.of(
                format!("agents.programs.{name}.compact_at"),
                COMPACT_AT_BY_LEVEL.replace("{name}", name),
            );
        }
    }
    // Settings of the one project an installation once had are told where its tables went.
    for key in ["project", "github"] {
        if has(table, key) {
            told.of(key, ONE_PROJECT.replace("{key}", key));
        }
    }
    let projects = table.and_then(|t| t.get("projects")).and_then(|p| p.as_table());
    for (name, project) in projects.into_iter().flatten() {
        let github = project.get("github").and_then(|g| g.as_table());
        for (key, words) in [
            ("runs_on_before_branches", BEFORE_BRANCHES),
            ("fast", FAST_MOVED),
            ("log", LOG_GONE),
            ("checks", CHECKS_MOVED),
        ] {
            if has(github, key) {
                told.of(
                    format!("projects.{name}.github.{key}"),
                    format!("projects.{name}.{words}"),
                );
            }
        }
        if has(github, "token_env") {
            told.of(
                format!("projects.{name}.github.token_env"),
                TOKEN_GONE.replace("{key}", &format!("projects.{name}.github")),
            );
        }
    }
    let wait = table.and_then(|t| t.get("wait")).and_then(|w| w.as_table());
    if has(wait, "again_minutes") {
        told.of("wait.again_minutes", AGAIN_GONE);
    }
    let backup = table.and_then(|t| t.get("backup")).and_then(|b| b.as_table());
    if has(backup, "token_env") {
        told.of("backup.token_env", TOKEN_GONE.replace("{key}", "backup"));
    }
    (told.said, told.covered)
}

impl GitHub {
    /// What is wrong with these settings of the project of this name, each in words with its key.
    fn wrong(&self, project: &str) -> Vec<String> {
        let mut wrong = Vec::new();
        let parts: Vec<&str> = self.repository.split('/').collect();
        if !(parts.len() == 2 && parts.iter().all(|p| !p.is_empty())) {
            wrong.push(format!(
                "projects.{project}.github.repository: a repository is named as owner/name, not {:?}",
                self.repository
            ));
        }
        if let Some(direct) = &self.direct {
            let key = format!("projects.{project}.github.direct");
            // Git reads the destination as host:path. Neither part may name an option or leave its directory.
            let safe = |s: &str| {
                !matches!(s, "" | "." | "..")
                    && !s.starts_with('-')
                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            };
            if !safe(&direct.ssh) {
                wrong.push(format!(
                    "{key}.ssh: give an ssh host name or alias made of letters, digits, dots, _ and -"
                ));
            }
            if !parts.iter().all(|part| safe(part)) {
                wrong.push(format!(
                    "projects.{project}.github.repository: direct checks need a plain owner/name"
                ));
            }
            if direct.reach_slots == 0 {
                wrong.push(format!("{key}.reach_slots: give at least one place for reach checks"));
            }
            if direct.slots == 0 {
                wrong.push(format!("{key}.slots: the machine must answer at least one request"));
            }
        }
        if self.start_minutes == 0 {
            wrong.push(format!(
                "projects.{project}.github.start_minutes: the CI is given at least a minute to start"
            ));
        }
        if self.runners.iter().any(|r| r.trim().is_empty()) {
            wrong.push(format!("projects.{project}.github.runners: each runner is named"));
        }
        wrong
    }

    /// The repository's address, which git pushes to and fetches from.
    pub fn url(&self) -> String {
        format!("https://github.com/{}.git", self.repository)
    }

    /// What the address of a run of the repository's CI begins with, where a person sees it: the run's number follows.
    pub fn runs_at(&self) -> String {
        format!("https://github.com/{}/actions/runs/", self.repository)
    }

    /// The address where a person sees the repository's pull request of this number.
    pub fn pull_at(&self, number: u64) -> String {
        format!("https://github.com/{}/pull/{number}", self.repository)
    }
}

impl Settings {
    /// Reads the settings from the text of their file, or says everything wrong with it, the agents' programs as the
    /// engine's binary registers them.
    pub fn read(text: &str, programs: &Registry) -> Result<Settings, String> {
        let reading = Settings::reading(text, programs);
        match reading.settings {
            Some(settings) if reading.faults.is_empty() => Ok(settings),
            _ => Err(reading.faults.join("\n")),
        }
    }

    /// Reads the settings from the text of their file, every fault of it said at once, in the order of the checks: what
    /// the settings are told of a key they no longer have, each such key; each key the file has that the settings do
    /// not; why the file does not fit the settings, where it does not; and, where it does, what is wrong with its
    /// values. The settings are there whenever the file fits their shape, whatever else is wrong with it.
    pub fn reading(text: &str, programs: &Registry) -> Reading {
        // default: the `.ok()` of the first parse only feeds the checks for keys of older settings; the full parse that
        // follows says why the text is no TOML.
        let table: Option<toml::Table> = toml::from_str(text).ok();
        let (mut faults, covered) = retired(table.as_ref(), programs);
        let read = flow::strict::text::<Settings>(text);
        // A key the settings are told of is not said again as one they do not have, nor a table of them that holds only
        // such keys, as `[sessions]` of old settings, which the settings no longer have a table for. A table that holds
        // such keys and others says the others, each with its place.
        let strays = read
            .unknown
            .iter()
            .flat_map(|unknown| untold(table.as_ref(), unknown, &covered));
        faults.extend(strays.map(|unknown| format!("{}: {}", unknown.path, unknown.said())));
        faults.extend(read.error);
        if let Some(settings) = &read.value {
            faults.extend(settings.wrong(programs));
        }
        let mut value = read.value;
        for project in value.iter_mut().flat_map(|settings| settings.projects.values_mut()) {
            project.allowed = Shared::new(project.allowed_config.clone());
        }
        Reading {
            settings: value,
            faults,
            text: Some(text.to_string()),
        }
    }

    /// What is wrong with these settings' values, each in words with its key, the agents' programs as the engine's binary
    /// registers them.
    fn wrong(&self, programs: &Registry) -> Vec<String> {
        let mut wrong = Vec::new();
        wrong.extend(self.agents.wrong(programs));
        if self
            .agents
            .work_budget_usd
            .is_some_and(|usd| !(usd.is_finite() && usd >= 0.0))
        {
            wrong.push("agents.work_budget_usd: a budget is a number of dollars, none below nothing".to_string());
        }
        let allowance = self.agents.let_on_allowance_usd;
        if !(allowance.is_finite() && allowance >= 0.0) {
            wrong.push(
                "agents.let_on_allowance_usd: what a letting-on allows is a number of dollars, none below nothing"
                    .to_string(),
            );
        }
        if self.projects.is_empty() {
            wrong.push(
                "projects: the installation names at least one project, as a table [projects.<name>]".to_string(),
            );
        }
        let mut slots = BTreeMap::new();
        for (name, project) in &self.projects {
            if name.trim() != name || name.is_empty() || name.chars().any(char::is_control) {
                wrong.push(format!(
                    "projects.{name:?}: a project's name is some text, with no space around it and no control \
                     character"
                ));
            }
            if name == work::OVERSEER {
                wrong.push(format!(
                    "projects.{name}: `{name}` is the overseer's name, which a project's architect tells the overseer \
                     something by: give the project another name"
                ));
            }
            if project.main.is_empty() {
                wrong.push(format!("projects.{name}.main: the main branch has a name"));
            }
            if project.slots.is_none() {
                wrong.push(format!(
                    "projects.{name}.slots: missing. Each project has its own slots, how many agents' rounds of its \
                     works run at once, 0 where only its architect is to run: write slots in [projects.{name}], as \
                     install.sample.toml shows."
                ));
            }
            if let Some(github) = &project.github {
                wrong.extend(github.wrong(name));
                if let Some(direct) = &github.direct
                    && let Some(other) = slots.insert(&direct.ssh, direct)
                {
                    for (key, same) in [
                        ("slots", other.slots == direct.slots),
                        ("reach_slots", other.reach_slots == direct.reach_slots),
                    ] {
                        if !same {
                            wrong.push(format!(
                                "projects.{name}.github.direct.{key}: projects sharing an ssh name must give the same count"
                            ));
                        }
                    }
                }
                if self.github_app.is_none() {
                    wrong.push(NO_APP.replace("{key}", &format!("projects.{name}.github")));
                }
            }
        }
        if self.owner.language.trim().is_empty() {
            wrong.push("owner.language: the owner's language has a name".to_string());
        }
        for (n, label) in self.machines.engine_only.iter().enumerate() {
            let listed = (self.projects.values())
                .filter_map(|project| project.github.as_ref())
                .any(|github| github.runners.iter().any(|runner| runner == label));
            if label == "github" {
                wrong.push(
                    "machines.engine_only: `github` is GitHub's own machines, where each run has a machine of its own"
                        .to_string(),
                );
            } else if !listed {
                wrong.push(format!(
                    "machines.engine_only: {label:?} is no runner that a project lists in projects.<name>.github.runners"
                ));
            } else if self.machines.engine_only[..n].contains(label) {
                wrong.push(format!("machines.engine_only: {label:?} is named twice"));
            }
        }
        wrong.extend(self.commits.wrong());
        if self.engine.project.is_empty() {
            wrong.push(
                "engine.project: missing. The engine adds observations of its own, and names the project they are of: \
                 write it in a table [engine] as project, one of the names in [projects.<name>], as install.sample.toml \
                 shows."
                    .to_string(),
            );
        } else if !self.projects.contains_key(&self.engine.project) {
            wrong.push(format!(
                "engine.project: {:?} is no project of the installation: it is one of the names in [projects.<name>]",
                self.engine.project
            ));
        }
        if let Err(why) = self.levels() {
            wrong.push(why);
        }
        if self.items.children_warn > self.items.children_max {
            wrong.push(
                "items.children_warn: an act is warned of before it is refused: the number is no more than \
                 items.children_max"
                    .to_string(),
            );
        }
        if let Some(backup) = &self.backup {
            wrong.extend(backup.wrong());
            if self.github_app.is_none() {
                wrong.push(NO_APP.replace("{key}", "backup"));
            }
        }
        if let Some(app) = &self.github_app {
            wrong.extend(app.wrong());
        }
        wrong
    }

    /// As [`Settings::reading`], from the settings' file: each fault is said with the file's path, and a file that
    /// cannot be read is one fault.
    pub fn load_reading(path: &Path, programs: &Registry) -> Reading {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut reading = Settings::reading(&text, programs);
                for fault in &mut reading.faults {
                    *fault = format!("{}: {fault}", path.display());
                }
                reading
            }
            Err(e) => Reading {
                settings: None,
                faults: vec![format!("{}: {e}", path.display())],
                text: None,
            },
        }
    }

    /// Reads the settings from their file, the agents' programs as the engine's binary registers them.
    pub fn load(path: &Path, programs: &Registry) -> Result<Settings, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Settings::read(&text, programs).map_err(|why| format!("{}: {why}", path.display()))
    }

    /// The table of the agents' program of this name, which an account added for it runs a round under; none where the
    /// settings give the program no table.
    pub fn program_named(&self, name: &str) -> Option<&Program> {
        self.agents.programs.get(name)
    }

    /// Each agents' program these settings name a table of that the engine's binary registers, in the order of their
    /// names.
    pub fn programs(&self, registered: &Registry) -> Vec<Arc<dyn program::Program>> {
        (self.agents.programs.keys())
            .filter_map(|name| registered.get(name).cloned())
            .collect()
    }

    /// The levels items are given, as these settings name them; or what is wrong with them, in words with their keys.
    pub fn levels(&self) -> Result<Levels, String> {
        let items = &self.items;
        let levels = (self.agents.levels.iter()).map(|(name, level)| service::Level {
            name: name.clone(),
            desc: level.desc.clone(),
        });
        let made = Levels::new(
            levels,
            &items.default_level,
            items.highest_level.as_deref(),
            self.agents.highest_level.as_deref(),
        );
        made.and_then(|levels| levels.with_root(&items.root_level))
            .map(|levels| levels.with_title_max(items.title_max as usize))
            .map_err(|fault| match fault {
                LevelsFault::None => "agents.levels: there is at least one level".to_string(),
                LevelsFault::NoSuchDefault(name) => format!("items.default_level: there is no level {name:?}"),
                LevelsFault::NoSuchItemsHighest(name) => format!("items.highest_level: there is no level {name:?}"),
                LevelsFault::NoSuchRoundsHighest(name) => format!("agents.highest_level: there is no level {name:?}"),
                LevelsFault::DefaultAboveItemsHighest { default, highest } => {
                    format!(
                        "items.default_level: {default:?} is above {highest:?}, the highest level an item may be at"
                    )
                }
                LevelsFault::NoSuchRoot(name) => format!("items.root_level: there is no level {name:?}"),
                LevelsFault::RootAboveItemsHighest { root, highest } => {
                    format!("items.root_level: {root:?} is above {highest:?}, the highest level an item may be at")
                }
                LevelsFault::ItemsHighestAboveRounds { items, rounds } => format!(
                    "items.highest_level: {items:?} is above {rounds:?}, the highest level one round may run at \
                     (agents.highest_level): an item at it could not run at its own level"
                ),
            })
    }

    /// What a round of this cell, for an item at this level, runs on, under the account it was handed out with: the
    /// agents' program of this name (the program of the account the round runs under, the program in use where it runs
    /// under none pinned), the level of its item, or above it as far as the cell's line says, with that level's model and effort,
    /// the program's directory of settings and sessions, `profile`, the engine's, and the account by its name (a round
    /// under an account of a login directory is run in that one, which the round then records); or why
    /// it cannot run, in words. An item added before items had levels is at the default.
    pub fn ran_on(
        &self,
        program: &str,
        item_level: Option<&str>,
        cell: &CellSpec,
        profile: &Path,
        account: Option<&str>,
    ) -> Result<RanOn, String> {
        let (level, model) = self.model_of(program, item_level, cell)?;
        let effort = (self.program_named(program))
            .and_then(|table| table.efforts.get(&level))
            .ok_or_else(|| format!("agents.programs.{program}.efforts: level {level:?} has no reasoning effort"))?;
        Ok(RanOn {
            program: program.to_string(),
            level,
            model,
            effort: Some(effort.name().to_string()),
            directory: Some(profile.to_string_lossy().into_owned()),
            account: account.map(str::to_string),
        })
    }

    /// The optional override for ordinary rounds of a known program and level.
    pub fn compact_at(&self, program: &str, level: &str) -> Result<Option<u64>, String> {
        let table = self
            .program_named(program)
            .filter(|p| p.models.contains_key(level))
            .ok_or_else(|| format!("agents.programs.{program}.models: no model for level {level:?}"))?;
        Ok(table.compact_at.get(level).copied())
    }

    /// The limit the driver checks between runs of a line that starts fresh.
    fn new_session_at_of(&self, program: &str, item_level: Option<&str>, cell: &CellSpec) -> Option<u64> {
        // default: an invalid level stops the round with its own error. It cannot trigger a fresh session.
        let (level, _) = self.model_of(program, item_level, cell).ok()?;
        self.agents.levels.get(&level)?.new_session_at
    }

    /// The level a round of this cell, for an item at this level, runs at, and the model of that level of the program
    /// of this name; or why it cannot run, in words.
    fn model_of(&self, program: &str, item_level: Option<&str>, cell: &CellSpec) -> Result<(String, String), String> {
        let level = self.levels()?.of_round(item_level, cell.levels_above)?.level;
        let model = (self.program_named(program))
            .and_then(|table| table.models.get(&level))
            .cloned()
            .ok_or_else(|| format!("agents.programs.{program}.models: level {level:?} has no model"))?;
        Ok((level, model))
    }

    /// The driver asks for the model and optional session limit of the program each item runs
    /// with, and the prices of keeping sessions warm. It chooses the program from the item's
    /// account. The carrier checks whether the session's system prompt or return form changed.
    pub fn policy(&self, programs: &Programs) -> Policy {
        let settings = self.clone();
        let numbers = self.clone();
        // Each registered program that keeps a prompt cache and has a table in the settings is kept warm by its own
        // life, time and prices: an item pinned to an account of another program is pinged as that program says.
        let warm = (programs.registered().programs())
            .filter_map(|program| {
                let life_ms = program.cache_ms()?;
                let after_ms = self.program_named(program.name())?.warm_minutes.saturating_mul(MINUTE);
                let shape = shape(program.price_shape());
                let warm = Warm {
                    life_ms,
                    after_ms,
                    unmeasured_pings: shape.unmeasured_pings(),
                    shape,
                    budget: self.budget(),
                };
                Some((program.name().to_string(), warm))
            })
            .collect();
        let registered = programs.registered().clone();
        Policy {
            samples: driver::HISTORY_SAMPLES,
            program: None,
            model_of: Box::new(move |program, model| model_id(&registered, program, model)),
            model: Box::new(move |program, item, cell| {
                settings
                    .model_of(program, item.level.as_deref(), cell)
                    // default: the model of a cell that cannot run is none, as the field's doc says, and the driver
                    // handles none by not running it.
                    .ok()
                    .map(|(_, model)| model)
            }),
            new_session_at: Box::new(move |program, item, cell| {
                numbers.new_session_at_of(program, item.level.as_deref(), cell)
            }),
            changed: None,
            warm,
        }
    }

    /// The value of the setting this key names, its parts joined by dots, as an agent is given it beside the key: a
    /// text as it is, any other value as JSON writes it; none where these settings have none, as a key they do not
    /// have, a value left out or a table left out. `owner.language` gives `Chinese`; `github.checks`, `["check"]`.
    pub fn value(&self, key: &str) -> Option<String> {
        // default: none is the answer for a key the settings do not have, and serializing the plain settings cannot
        // fail.
        let all = serde_json::to_value(self).ok()?;
        let mut value = &all;
        for part in key.split('.') {
            value = value.get(part)?;
        }
        match value {
            serde_json::Value::Null => None,
            serde_json::Value::String(text) => Some(text.clone()),
            other => Some(other.to_string()),
        }
    }

    /// The project of this name, where these settings name one so.
    pub fn project(&self, name: &str) -> Option<&Project> {
        self.projects.get(name)
    }

    /// The slots of each project, by the project's name: how many agents' rounds of its works run at once, 0 where of
    /// its agents only its architect runs. Settings that read give every project its slots ([`Settings::read`] refuses
    /// a project that writes none), so a project is left out here only of settings with faults, which never run.
    pub fn slots(&self) -> BTreeMap<String, usize> {
        (self.projects.iter())
            .filter_map(|(name, project)| Some((name.clone(), project.slots?)))
            .collect()
    }

    /// What the address of a run of CI begins with, of each project whose host has a page for its runs
    /// ([`GitHub::runs_at`]).
    pub fn run_pages(&self) -> BTreeMap<String, String> {
        (self.projects.iter())
            .filter_map(|(name, project)| Some((name.clone(), project.github.as_ref()?.runs_at())))
            .collect()
    }

    /// The most a work may spend, where the installation gives a work a budget: that budget and what each letting-on
    /// of a work the engine paused for it allows beyond it, in millionths of a dollar ([`Budget::bar`]).
    pub fn budget(&self) -> Option<Budget> {
        // Each was checked to be a finite number of no less than nothing; a larger one than a u64 holds is none.
        let micros = |usd: f64| (usd * 1_000_000.0).round() as u64;
        let work = (self.agents.work_budget_usd).map(micros)?;
        Some(Budget {
            work,
            let_on: micros(self.agents.let_on_allowance_usd),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../carry/install.sample.toml");

    /// A line of the sample's `[agents]`: a key of `[agents]` is written after it.
    const AGENTS_KEY: &str = "highest_level = \"4\"";

    /// The table of Claude's command line in these settings.
    fn claude(settings: &Settings) -> &Program {
        settings.program_named("claude").expect("claude's table")
    }

    /// The programs the engine's binary registers: Claude's command line.
    fn programs() -> Registry {
        Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program")
    }

    /// An agents' program that keeps no prompt cache and reports no cost, as Claude's command line would be without
    /// either.
    struct Uncached;

    impl program::Program for Uncached {
        fn name(&self) -> &str {
            "uncached"
        }
        fn naming(&self) -> program::Naming {
            claude::Claude.naming()
        }
        fn forks_at_earlier_round(&self) -> bool {
            claude::Claude.forks_at_earlier_round()
        }
        fn fork_messages(&self) -> usize {
            claude::Claude.fork_messages()
        }
        fn round(&self, round: &program::RoundStart) -> program::Start {
            claude::Claude.round(round)
        }
        fn fork(
            &self,
            round: &program::RoundStart,
            begins: Option<&str>,
            first: Option<&str>,
            question: &str,
        ) -> program::Start {
            claude::Claude.fork(round, begins, first, question)
        }
        fn ping(&self, round: &program::RoundStart) -> program::Start {
            claude::Claude.ping(round)
        }
        fn check(&self, check: &program::CheckStart) -> program::Start {
            claude::Claude.check(check)
        }
        fn reader(&self) -> Box<dyn program::Reader> {
            claude::Claude.reader()
        }
        fn last_message(&self, stream: &[u8]) -> Result<Option<String>, String> {
            claude::Claude.last_message(stream)
        }
        fn ending(&self, line: &[u8]) -> program::Ending {
            claude::Claude.ending(line)
        }
        fn shown(&self, result: &[u8]) -> Result<program::Shown, String> {
            claude::Claude.shown(result)
        }
        fn done(&self, line: &[u8]) -> Vec<program::Done> {
            claude::Claude.done(line)
        }
        fn refuses(&self, begin: program::Begin, said: &str) -> bool {
            claude::Claude.refuses(begin, said)
        }
        fn words(&self, report: &str) -> Option<program::Failure> {
            claude::Claude.words(report)
        }
        fn gave_up(&self, report: &str, fields: &program::Fields) -> bool {
            claude::Claude.gave_up(report, fields)
        }
        fn resets_at(&self, report: &str, now: u64, offset: &dyn Fn(Option<&str>) -> Option<i64>) -> Option<u64> {
            claude::Claude.resets_at(report, now, offset)
        }
        fn words_given(&self, context: &str) -> String {
            claude::Claude.words_given(context)
        }
        fn words_of(&self, given: &str) -> Option<String> {
            claude::Claude.words_of(given)
        }
        fn variables(&self) -> Vec<(String, String)> {
            claude::Claude.variables()
        }
        fn directory(&self) -> Option<&str> {
            claude::Claude.directory()
        }
        fn token(&self) -> &str {
            "UNCACHED_TOKEN"
        }
        fn owns(&self, variable: &str) -> bool {
            claude::Claude.owns(variable)
        }
        fn credential(&self, variable: &str) -> bool {
            claude::Claude.credential(variable)
        }
        fn directory_faults(&self, directory: &Path) -> Vec<String> {
            claude::Claude.directory_faults(directory)
        }
        fn adding(&self, command: &str) -> String {
            claude::Claude.adding(command)
        }
        fn token_life_ms(&self) -> Option<u64> {
            None
        }
        fn service(&self, env: &dyn Fn(&str) -> Option<String>) -> String {
            claude::Claude.service(env)
        }
        fn models_start(&self) -> program::Start {
            claude::Claude.models_start()
        }
        fn models_answered(&self, line: &[u8]) -> bool {
            claude::Claude.models_answered(line)
        }
        fn models_read(&self, output: &[u8]) -> Result<Vec<program::Model>, String> {
            claude::Claude.models_read(output)
        }
        fn knows_model(&self, model: &str) -> bool {
            claude::Claude.knows_model(model)
        }
        fn model_of<'a>(&self, name: &'a str) -> &'a str {
            name
        }
        fn cache_ms(&self) -> Option<u64> {
            None
        }
        fn compact_range(&self) -> (u64, u64) {
            (1, 10)
        }
        fn price_shape(&self) -> program::PriceShape {
            program::PriceShape {
                output: None,
                ..claude::Claude.price_shape()
            }
        }
        fn reports_cost(&self) -> bool {
            false
        }
    }

    #[test]
    fn the_sample_reads() {
        let settings = Settings::read(SAMPLE, &programs()).expect("the sample reads");
        assert_eq!(settings.projects.keys().collect::<Vec<_>>(), ["example"]);
        assert_eq!(settings.projects["example"].main, "main");
        assert_eq!(claude(&settings).command, "claude");
        assert_eq!(settings.slots(), BTreeMap::from([("example".to_string(), 2)]));
        let budget = settings.budget().expect("a budget");
        assert_eq!((budget.work, budget.let_on), (5_000_000, 2_000_000));
        assert!(settings.agents.env.is_empty());
        assert_eq!(
            claude(&settings).warm_minutes,
            warm_minutes(),
            "the sample sets it at its default"
        );
        let levels = ["1", "2", "3", "4"].map(|level| (level.to_string(), 500_000));
        assert_eq!(claude(&settings).compact_at, BTreeMap::from(levels));
        assert!(claude(&settings).prices.is_empty(), "claude reports its cost");
        assert_eq!(
            settings.policy(&Programs::new(programs())).samples,
            19,
            "the history needs 19 values, whatever the file says"
        );
    }

    // Whatever model a level names, a wait of its session is kept warm as often as the work's own reports of the model
    // make worth (crate `driver`, module `prices`), and before they tell it as often as the dearest read makes worth,
    // never not at all. Fails where the pings a wait is worth come from a table of models by their names, as when
    // Fable 5.2, which the table did not name, was never pinged.
    #[test]
    fn a_session_is_kept_warm_from_55_minutes_after_its_last_call_to_the_hour_as_often_as_its_models_prices_make_worth()
    {
        let without = SAMPLE.replace("warm_minutes = 55\n", "");
        assert_ne!(without, SAMPLE, "the sample sets it");
        let settings = Settings::read(&without, &programs()).expect("it reads without");
        let warm = (settings.policy(&Programs::new(programs())).warm)
            .remove("claude")
            .expect("kept warm");
        let budget = Budget {
            work: 5_000_000,
            let_on: 2_000_000,
        };
        assert_eq!(
            (warm.life_ms, warm.after_ms, warm.budget),
            (3_600_000, 3_300_000, Some(budget))
        );
        assert_eq!(
            warm.unmeasured_pings, 19,
            "an hour's write over a tenth of a token sent fresh, less one"
        );
        assert_ne!(
            warm.unmeasured_pings, 0,
            "a session on a model not yet reported is kept warm"
        );
        let late = SAMPLE.replace("warm_minutes = 55", "warm_minutes = 60");
        assert!(
            Settings::read(&late, &programs())
                .expect_err("refused")
                .contains("agents.programs.claude.warm_minutes")
        );
    }

    // What `wf-agents wait` goes by is read from its table, each time left out at its default; the time after which what
    // stands was given again, which the command no longer repeats, is told as removed, in one line, and not as a key the
    // table does not know. Fails where a default is not the one the sample says, a key is not read, the removed key is
    // read or said twice, or a key the table does not know is read.
    #[test]
    fn what_wait_goes_by_is_read_each_left_out_at_its_default_and_the_removed_time_between_givings_is_told() {
        let settings = Settings::read(SAMPLE, &programs()).expect("the sample reads");
        assert_eq!(settings.wait.ms(), (30 * MINUTE, 15 * MINUTE, 60 * MINUTE));
        let without = (SAMPLE.replace("turn_minutes = 30\n", ""))
            .replace("queued_minutes = 15\n", "")
            .replace("machine_minutes = 60\n", "");
        assert_ne!(without, SAMPLE, "the sample sets them");
        assert_eq!(
            Settings::read(&without, &programs()).expect("it reads without").wait,
            Wait::default()
        );
        assert_eq!(Wait::default(), settings.wait, "the sample sets each at its default");
        let set = (SAMPLE.replace("queued_minutes = 15", "queued_minutes = 40"))
            .replace("machine_minutes = 60", "machine_minutes = 90");
        let read = Settings::read(&set, &programs()).expect("it reads");
        assert_eq!(read.wait.ms(), (30 * MINUTE, 40 * MINUTE, 90 * MINUTE));
        let old = SAMPLE.replace("[wait]\n", "[wait]\nagain_minutes = 5\n");
        assert_ne!(old, SAMPLE, "the sample has the table");
        let told = Settings::read(&old, &programs()).expect_err("refused");
        assert!(
            told.starts_with("wait.again_minutes: this setting was removed") && told.ends_with("delete the line"),
            "{told}"
        );
        assert_eq!(told.lines().count(), 1, "said once, and not as an unknown key: {told}");
        let unknown = SAMPLE.replace("[wait]\n", "[wait]\nagain_seconds = 30\n");
        assert!(
            Settings::read(&unknown, &programs()).is_err(),
            "a key the table does not know is read"
        );
    }

    #[test]
    fn a_compaction_override_alone_never_starts_a_new_session() {
        let read = Settings::read(SAMPLE, &programs()).expect("compaction alone");
        assert!(read.agents.levels.values().all(|level| level.new_session_at.is_none()));
        assert_eq!(read.compact_at("claude", "2"), Ok(Some(500_000)));
    }

    #[test]
    fn a_session_limit_belongs_to_the_level_and_the_old_key_names_its_replacement() {
        let at = |count| {
            SAMPLE.replace(
                "[agents.levels.2]",
                &format!("[agents.levels.2]\nnew_session_at = {count}"),
            )
        };
        let mut settings = Settings::read(&at(350_000), &programs()).expect("shared limit");
        let mut other = claude(&settings).clone();
        other.compact_at.clear();
        settings.agents.programs.insert("other".to_string(), other);
        for program in ["claude", "other"] {
            assert_eq!(settings.new_session_at_of(program, Some("2"), &cell(0)), Some(350_000));
            assert_eq!(settings.new_session_at_of(program, Some("1"), &cell(0)), None);
        }
        for bad in [0, 99_999, 1_000_001] {
            let why = Settings::read(&at(bad), &programs()).expect_err("invalid session limit");
            assert!(why.contains("agents.levels.2.new_session_at"), "{why}");
        }
        let old = format!("{SAMPLE}\n[agents.programs.claude.new_session_at]\n2 = 500000\n");
        let why = Settings::read(&old, &programs()).expect_err("program-specific limit");
        assert!(
            why.contains("agents.programs.claude.new_session_at") && why.contains("[agents.levels.<level>]"),
            "{why}"
        );
    }

    #[test]
    fn each_level_has_its_own_context_to_compact_at_and_one_number_for_all_is_refused() {
        let of = |at: &str| SAMPLE.replace("2 = 500000", &format!("2 = {at}"));
        assert_ne!(of("1"), SAMPLE, "the sample sets level 2's");
        // The program compacts within 100,000 and 1,000,000 tokens: outside that it is refused, by its key.
        for (at, read) in [
            ("99999", false),
            ("100000", true),
            ("1000000", true),
            ("1000001", false),
            ("0", false),
        ] {
            match Settings::read(&of(at), &programs()) {
                Ok(settings) if read => {
                    assert_eq!(
                        settings
                            .compact_at("claude", "2")
                            .map(|n| n.expect("explicit limit").to_string()),
                        Ok(at.to_string())
                    );
                    assert_eq!(
                        settings.compact_at("claude", "1"),
                        Ok(Some(500_000)),
                        "each level its own"
                    );
                }
                Ok(_) => panic!("{at} is no context the program compacts at"),
                Err(why) if read => panic!("{at}: {why}"),
                Err(why) => assert!(why.contains("agents.programs.claude.compact_at.2: "), "{at}: {why}"),
            }
        }
        let without = SAMPLE.replace("2 = 500000\n", "");
        let native = Settings::read(&without, &programs()).expect("a model may compact on its own");
        assert_eq!(native.compact_at("claude", "2"), Ok(None));
        assert_eq!(native.agents.levels["2"].new_session_at, None);
        let extra = SAMPLE.replace("4 = 500000", "4 = 500000\n5 = 500000");
        assert_eq!(
            Settings::read(&extra, &programs()).expect_err("refused"),
            "agents.programs.claude.compact_at.5: there is no level \"5\""
        );
        let table = "[agents.programs.claude.compact_at]\n1 = 500000\n2 = 500000\n3 = 500000\n4 = 500000\n";
        assert!(SAMPLE.contains(table), "the sample's table");
        let single = (SAMPLE.replace(table, ""))
            .replace("command = \"claude\"\n", "command = \"claude\"\ncompact_at = 500000\n");
        let refused = Settings::read(&single, &programs()).expect_err("refused");
        assert!(refused.starts_with("agents.programs.claude.compact_at: "), "{refused}");
        assert!(refused.contains("[agents.programs.claude.compact_at]"), "{refused}");
    }

    // A program that reports no cost is given each level's model's prices, and a round's calls are priced at them; one
    // that reports its cost is given none, its reports pricing its calls. Fails where a level's model of a program that
    // reports no cost may go without prices, as its rounds would then cost what is not known and pause every work, or
    // where prices given a program that reports its cost are taken. Microseconds each.
    #[test]
    fn a_program_that_reports_no_cost_has_each_models_prices_and_one_that_reports_has_none() {
        let both = Registry::new(vec![Arc::new(claude::Claude), Arc::new(Uncached)], "claude").expect("two programs");
        let in_use = SAMPLE.to_string();
        let models = "models = { 1 = \"claude-sonnet-5-5\", 2 = \"claude-haiku-5-5\", 3 = \"claude-sonnet-5-5\", \
                      4 = \"claude-opus-5-5\" }\nefforts = { 1 = \"low\", 2 = \"medium\", 3 = \"high\", 4 = \"xhigh\" }\ncompact_at = { 1 = 5, 2 = 5, 3 = 5, 4 = 5 }";
        let priced =
            |prices: &str| format!("{in_use}\n[agents.programs.uncached]\ncommand = \"uncached\"\n{models}\n{prices}");
        let haiku = "[agents.programs.uncached.prices.\"claude-haiku-5-5\"]\ninput = 1.0\ncached = 0.1\noutput = 5.0\n";
        let sonnet =
            "[agents.programs.uncached.prices.\"claude-sonnet-5-5\"]\ninput = 3.0\ncached = 0.3\noutput = 15.0\n";
        let opus = "[agents.programs.uncached.prices.\"claude-opus-5-5\"]\ninput = 5.0\ncached = 0.5\noutput = 25.0\n";
        let read = Settings::read(&priced(&format!("{haiku}{sonnet}{opus}")), &both).expect("every model priced");
        assert_eq!(
            read.program_named("uncached").expect("its table").prices["claude-sonnet-5-5"].prices(),
            driver::prices::Prices {
                input: 3.0,
                read: 0.3,
                output: Some(15.0)
            }
        );
        // A model two levels name is said once, with another model with no prices named by a level between them.
        let refused = Settings::read(&priced(opus), &both).expect_err("refused");
        for model in ["claude-sonnet-5-5", "claude-haiku-5-5"] {
            let said = format!("the model \"{model}\" has no prices");
            assert_eq!(refused.matches(&said).count(), 1, "{refused}");
        }
        let refused = Settings::read(&priced(&format!("{haiku}{opus}")), &both).expect_err("refused");
        assert_eq!(
            refused,
            "agents.programs.uncached.prices: uncached reports no cost, and the model \"claude-sonnet-5-5\" has no \
             prices: write its input, cached and output prices, in dollars a million tokens, as \
             [agents.programs.uncached.prices.\"claude-sonnet-5-5\"]"
        );
        let below = opus.replace("cached = 0.5", "cached = -0.5");
        let refused = Settings::read(&priced(&format!("{haiku}{sonnet}{below}")), &both).expect_err("refused");
        assert!(
            refused.starts_with("agents.programs.uncached.prices.\"claude-opus-5-5\": "),
            "{refused}"
        );
        let missing = opus.replace("output = 25.0\n", "");
        assert!(
            Settings::read(&priced(&format!("{haiku}{sonnet}{missing}")), &both).is_err(),
            "a price left out"
        );
        // Claude's command line reports its cost.
        let claude = SAMPLE.replace(
            "[agents.programs.claude.compact_at]",
            "[agents.programs.claude.prices.\"claude-opus-5-5\"]\ninput = 5.0\ncached = 0.5\noutput = 25.0\n\n\
             [agents.programs.claude.compact_at]",
        );
        assert_eq!(
            Settings::read(&claude, &programs()).expect_err("refused"),
            "agents.programs.claude.prices: claude reports what its rounds cost, which prices its calls: take the \
             prices out"
        );
    }

    #[test]
    fn the_fast_ci_of_the_installation_is_refused_in_words_that_say_where_it_went_and_the_runners_are_read() {
        let (sample, github) = (
            format!("{SAMPLE}{}", app()),
            "\n[projects.example.github]\nrepository = \"owner/name\"\n",
        );
        let settings = Settings::read(&format!("{sample}{github}"), &programs()).expect("it reads");
        let of = |settings: Settings| settings.projects["example"].github.clone().expect("github");
        assert_eq!(of(settings).runners, ["github"]);
        let runners = format!("{sample}{github}runners = [\"github\", \"14900K\"]\n");
        let both = of(Settings::read(&runners, &programs()).expect("it reads")).runners;
        assert_eq!(both, ["github", "14900K"]);
        let checks = format!("{sample}{github}checks = [\"check\"]\n");
        let refused = Settings::read(&checks, &programs()).expect_err("refused");
        assert!(
            refused.starts_with("projects.example.github.checks: the checks that count are the jobs of the project's"),
            "{refused}"
        );
        assert!(
            refused.contains("[ci.full]") && refused.ends_with("delete the line"),
            "{refused}"
        );
        let fast = format!("{sample}{github}[projects.example.github.fast]\nworkflow = \"fast.yml\"\n");
        let refused = Settings::read(&fast, &programs()).expect_err("refused");
        assert!(
            refused.starts_with("projects.example.github.fast: the fast workflow is the project's"),
            "{refused}"
        );
        assert!(
            refused.contains("[ci.fast]") && refused.contains("github.runners"),
            "{refused}"
        );
    }

    // The machines that only the engine dispatches to are written once, in a table of the installation that belongs to no
    // project; each is a self-hosted runner some project lists, never `github`, and none is named twice. Fails where the
    // table is unknown, takes a name no project lists, or takes `github` or a repeated name.
    #[test]
    fn the_machines_only_the_engine_dispatches_to_are_written_once_and_each_is_a_runner_a_project_lists() {
        let sample = format!("{SAMPLE}{}", app());
        let github =
            "\n[projects.example.github]\nrepository = \"owner/name\"\nrunners = [\"github\", \"14900k\", \"nuc\"]\n";
        let settings = Settings::read(&format!("{sample}{github}"), &programs()).expect("it reads");
        assert!(settings.machines.engine_only.is_empty(), "none by default");
        let only = format!("{sample}{github}\n[machines]\nengine_only = [\"nuc\"]\n");
        let settings = Settings::read(&only, &programs()).expect("it reads");
        assert_eq!(settings.machines.engine_only, ["nuc"]);
        for (named, said) in [
            (
                "[\"other\"]",
                "machines.engine_only: \"other\" is no runner that a project lists",
            ),
            (
                "[\"github\"]",
                "machines.engine_only: `github` is GitHub's own machines",
            ),
            ("[\"nuc\", \"nuc\"]", "machines.engine_only: \"nuc\" is named twice"),
        ] {
            let text = format!("{sample}{github}\n[machines]\nengine_only = {named}\n");
            let refused = Settings::read(&text, &programs()).expect_err("refused");
            assert!(refused.contains(said), "{named}: {refused}");
        }
    }

    #[test]
    fn a_table_for_the_log_a_failed_job_was_read_by_is_refused_in_words_that_say_what_is_read_now() {
        let github = "\n[projects.example.github]\nrepository = \"owner/name\"\n";
        // The App is named, so that the notice of the retired table is the one thing the file is refused for: a file read
        // in one pass says every fault, and a project on GitHub with no App is one.
        let app = "\n[github_app]\napp_id = 1\ninstallation_id = 2\nprivate_key = \"/the/app.pem\"\n";
        let log = format!("{SAMPLE}{github}[projects.example.github.log]\n{app}");
        let refused = Settings::read(&log, &programs()).expect_err("refused");
        assert!(
            refused.starts_with("projects.example.github.log: the engine reads no log by a project's patterns"),
            "{refused}"
        );
        assert!(
            refused.contains("the end of its failed step") && refused.ends_with("delete the table"),
            "{refused}"
        );
    }

    #[test]
    fn what_a_letting_on_allows_is_20_dollars_where_none_is_named_and_a_number_of_dollars_none_below_nothing() {
        let without = SAMPLE.replace("let_on_allowance_usd = 2.0\n", "");
        assert_ne!(without, SAMPLE, "the sample sets it");
        let budget = Settings::read(&without, &programs())
            .expect("it reads without")
            .budget();
        assert_eq!(budget.expect("a budget").let_on, 20_000_000);
        for bad in ["-1.0", "nan", "inf"] {
            let text = SAMPLE.replace("let_on_allowance_usd = 2.0", &format!("let_on_allowance_usd = {bad}"));
            let refused = Settings::read(&text, &programs()).expect_err(bad);
            assert!(refused.contains("agents.let_on_allowance_usd"), "{bad}: {refused}");
        }
    }

    #[test]
    fn the_samples_levels_read_with_their_default_and_highest() {
        let settings = Settings::read(SAMPLE, &programs()).expect("the sample reads");
        let levels = settings.levels().expect("its levels are made");
        let names: Vec<&str> = levels.levels().iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["1", "2", "3", "4"]);
        assert_eq!(
            levels.levels()[0].desc,
            "Easy work: small and clear, with little to work out"
        );
        assert_eq!(levels.of_item(None).unwrap(), "2");
        assert!(
            levels.of_item(Some("4")).is_err(),
            "4 is above the highest an item may be at"
        );
        assert_eq!(claude(&settings).models["1"], "claude-haiku-5-5");
    }

    /// A cell of the sample flow's kind, on a line that runs this many levels above its item's.
    fn cell(levels_above: u32) -> CellSpec {
        CellSpec {
            id: "D1".into(),
            title: "Deep research".to_string(),
            kind: flow::Kind::Agent,
            line: Some("deep_research".to_string()),
            reads_only: false,
            tests_only: false,
            follows_main: false,
            task: Some("Research.".to_string()),
            task_file: None,
            act: None,
            must_write: Vec::new(),
            describes: Vec::new(),
            named_by: None,
            reads: Vec::new(),
            given: Vec::new(),
            tools: Vec::new(),
            system: Vec::new(),
            returns: 3,
            calls: 40,
            leaves: 3,
            levels_above,
            takes_main: false,
            takes_turn: false,
            split_question: None,
            watches: Vec::new(),
            gathers_for: None,
        }
    }

    #[test]
    fn a_round_runs_on_the_model_of_its_item_s_level_and_at_its_effort_raised_as_its_line_says() {
        let settings = Settings::read(SAMPLE, &programs()).unwrap();
        let profile = Path::new("/data/profile");
        let ran = |item: Option<&str>, cell: &CellSpec| settings.ran_on("claude", item, cell, profile, None).unwrap();
        let at = ran(Some("1"), &cell(0));
        assert_eq!(
            (at.level.as_str(), at.model.as_str(), at.effort),
            ("1", "claude-haiku-5-5", Some("xhigh".to_string()))
        );
        let raised = ran(Some("1"), &cell(1));
        assert_eq!(raised.level, "2");
        assert_eq!(raised.model, "claude-sonnet-5-5");
        assert_eq!(
            raised.effort.as_deref(),
            Some("medium"),
            "the effort of the level it runs at"
        );
        // No line runs above the highest level one round may run at, which the sample leaves above the highest an item
        // may be at, and an item of no level is at the default.
        assert_eq!(ran(Some("3"), &cell(1)).model, "claude-fable-5-1");
        assert_eq!(ran(None, &cell(0)).level, "2");
        let gone = settings
            .ran_on("claude", Some("7"), &cell(0), profile, None)
            .expect_err("there is no level 7");
        assert!(gone.contains("7 is no level"), "{gone}");
    }

    // A round runs on the model of the item's level in the table of the program it runs with, which the account it runs
    // under chooses, and a session is compacted at that table's number. Fails where a round is given the model or the
    // number of another program's table.
    #[test]
    fn a_round_runs_on_the_model_and_the_compaction_of_the_program_it_runs_with_and_not_the_one_in_use() {
        let both = Registry::new(vec![Arc::new(claude::Claude), Arc::new(Uncached)], "claude").expect("two programs");
        let models = "models = { 1 = \"claude-sonnet-5-5\", 2 = \"claude-haiku-5-5\", 3 = \"claude-sonnet-5-5\", \
                      4 = \"claude-opus-5-5\" }\nefforts = { 1 = \"low\", 2 = \"medium\", 3 = \"high\", 4 = \"xhigh\" }\ncompact_at = { 1 = 5, 2 = 5, 3 = 5, 4 = 5 }";
        let prices = "[agents.programs.uncached.prices.\"claude-haiku-5-5\"]\ninput = 1.0\ncached = 0.1\noutput = 5.0\n\
                      [agents.programs.uncached.prices.\"claude-sonnet-5-5\"]\ninput = 3.0\ncached = 0.3\noutput = 15.0\n\
                      [agents.programs.uncached.prices.\"claude-opus-5-5\"]\ninput = 5.0\ncached = 0.5\noutput = 25.0\n";
        let text = format!("{SAMPLE}\n[agents.programs.uncached]\ncommand = \"uncached\"\n{models}\n{prices}");
        let settings = Settings::read(&text, &both).expect("both programs have a table");
        let profile = Path::new("/data/profile");
        let on = |program: &str| {
            settings
                .ran_on(program, Some("1"), &cell(0), profile, None)
                .expect("the level has a model")
        };
        let (in_use, other) = (on("claude"), on("uncached"));
        assert_eq!(
            (in_use.program.as_str(), in_use.model.as_str()),
            ("claude", "claude-haiku-5-5")
        );
        assert_eq!(
            (other.program.as_str(), other.model.as_str()),
            ("uncached", "claude-sonnet-5-5")
        );
        assert_eq!(
            (in_use.effort.as_deref(), other.effort.as_deref()),
            (Some("xhigh"), Some("low")),
            "each program's own effort of the level"
        );
        assert_eq!(settings.compact_at("uncached", "1"), Ok(Some(5)));
        assert_ne!(settings.compact_at("claude", "1"), Ok(Some(5)));
        assert_eq!(
            settings.program_named("uncached").map(|table| table.command.as_str()),
            Some("uncached")
        );
        assert!(settings.program_named("nobody").is_none());
    }

    #[test]
    fn a_line_above_its_item_s_level_runs_up_to_the_highest_level_a_round_may_run_at() {
        let profile = Path::new("/data/profile");
        let ran = |text: &str, item: &str| {
            let settings = Settings::read(text, &programs()).unwrap();
            settings
                .ran_on("claude", Some(item), &cell(1), profile, None)
                .unwrap()
                .level
        };
        // The sample: items at most at 3, rounds at most at 4: an item at 3 has a line one above run at 4.
        assert_eq!(ran(SAMPLE, "3"), "4");
        // The highest for rounds left out is the top level, as the sample says.
        let open = SAMPLE.replace("highest_level = \"4\"\n", "");
        assert_eq!(Settings::read(&open, &programs()).unwrap().agents.highest_level, None);
        assert_eq!(ran(&open, "3"), "4");
        // Held at 3, the line of an item at 3 runs at 3, and an item below it still has its line one above.
        let held = SAMPLE.replace("highest_level = \"4\"", "highest_level = \"3\"");
        assert_eq!(ran(&held, "3"), "3");
        assert_eq!(ran(&held, "2"), "3");
    }

    #[test]
    fn a_highest_level_for_items_above_the_one_for_rounds_is_refused_naming_both_keys() {
        let below = SAMPLE.replace("highest_level = \"4\"", "highest_level = \"2\"");
        let refused = Settings::read(&below, &programs())
            .and_then(|s| s.levels().map(|_| ()))
            .expect_err("refused");
        assert!(
            refused.contains("items.highest_level") && refused.contains("agents.highest_level"),
            "{refused}"
        );
        let none = SAMPLE.replace("highest_level = \"4\"", "highest_level = \"9\"");
        let refused = Settings::read(&none, &programs())
            .and_then(|s| s.levels().map(|_| ()))
            .expect_err("refused");
        assert_eq!(refused, "agents.highest_level: there is no level \"9\"");
    }

    #[test]
    fn a_round_records_the_engines_directory_it_ran_with_and_the_account_it_was_handed_out_with_apart() {
        let settings = Settings::read(SAMPLE, &programs()).unwrap();
        let under = (settings.ran_on("claude", None, &cell(0), Path::new("/data/profile"), Some("work"))).unwrap();
        assert_eq!(
            (under.directory.as_deref(), under.account.as_deref()),
            (Some("/data/profile"), Some("work"))
        );
    }

    // Microseconds, the sample read: an installation that names another credential for the agents does not start.
    #[test]
    fn the_carriers_own_variables_and_a_credential_above_the_token_named_in_agents_env_are_refused() {
        let named = |names: &str| SAMPLE.replace("# env = [\"HTTPS_PROXY\"]", &format!("env = [{names}]"));
        let refused = Settings::read(
            &named("\"CLAUDE_CODE_OAUTH_TOKEN\", \"CLAUDE_CONFIG_DIR\", \"CLAUDE_CODE_SUBPROCESS_ENV_SCRUB\""),
            &programs(),
        )
        .expect_err("refused");
        for name in [
            "CLAUDE_CODE_OAUTH_TOKEN",
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_CODE_SUBPROCESS_ENV_SCRUB",
        ] {
            assert!(
                refused.contains(&format!("agents.env: {name} is the carrier's own")),
                "{refused}"
            );
        }
        // An installation that names a credential the program takes above the token does not start.
        let refused = Settings::read(&named("\"ANTHROPIC_API_KEY\", \"ANTHROPIC_AUTH_TOKEN\""), &programs())
            .expect_err("refused");
        assert_eq!(
            refused,
            "agents.env: ANTHROPIC_API_KEY gives the agents' program a credential it takes above an account's token, \
             and it runs under no credential but the owner's accounts: take it out, and add the account on the \
             Settings view\n\
             agents.env: ANTHROPIC_AUTH_TOKEN gives the agents' program a credential it takes above an account's \
             token, and it runs under no credential but the owner's accounts: take it out, and add the account on the \
             Settings view"
        );
        assert!(Settings::read(&named("\"LANGUAGE\""), &programs()).is_ok());
    }

    // Microseconds, the sample read: the program's home is the engine's own, and a variable that gives back the owner's
    // login of `gh`, or the place it is kept, is refused beside it. Each is named alone, so that a name left off the list
    // is the one that fails.
    #[test]
    fn the_home_and_what_gives_back_the_owners_github_login_named_in_agents_env_are_refused() {
        let named = |name: &str| SAMPLE.replace("# env = [\"HTTPS_PROXY\"]", &format!("env = [\"{name}\"]"));
        let refused = Settings::read(&named("HOME"), &programs()).expect_err("refused");
        assert_eq!(
            refused,
            "agents.env: HOME is the carrier's own, which it gives the program itself"
        );
        for name in [
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "GH_ENTERPRISE_TOKEN",
            "GITHUB_ENTERPRISE_TOKEN",
            "GH_CONFIG_DIR",
            "XDG_CONFIG_HOME",
        ] {
            let refused = Settings::read(&named(name), &programs()).expect_err("refused");
            assert_eq!(
                refused,
                format!(
                    "agents.env: {name} gives the agents' program a GitHub login, or where to find one, and the \
                     agents act on GitHub through the engine alone: take it out"
                ),
                "{name}"
            );
        }
    }

    // Microseconds, the sample read: the owner is told where the directory went, in the words the engine stops with.
    #[test]
    fn the_directory_of_the_programs_settings_is_refused_with_where_it_went() {
        let named = SAMPLE.replace("[agents]\n", "[agents]\nconfig_dir = \"/data/agents/claude\"\n");
        assert_ne!(named, SAMPLE);
        assert_eq!(
            Settings::read(&named, &programs()).expect_err("refused"),
            "agents.config_dir: the engine keeps the agents' program's directory of settings and sessions itself, at \
             profile/ in the data directory, and gives it as CLAUDE_CONFIG_DIR: move the directory there, so that the \
             works' sessions go on, and take agents.config_dir out of [agents]."
        );
    }

    #[test]
    fn the_words_of_a_title_are_the_settings_and_have_no_default() {
        let levels = Settings::read(SAMPLE, &programs()).unwrap().levels().unwrap();
        assert_eq!(levels.title_fits("word ".repeat(20).trim()), Ok(()));
        assert_eq!(levels.title_fits(&"\u{4e2d}".repeat(20)), Ok(()));
        let why = levels.title_fits(&"\u{4e2d}".repeat(21)).unwrap_err();
        assert!(
            why.starts_with("the title has 21 words and a title has 20 at most"),
            "{why}"
        );
        let without = SAMPLE.replace("title_max = 20\n", "");
        let refused = Settings::read(&without, &programs()).expect_err("refused");
        assert!(refused.contains("title_max"), "{refused}");
    }

    #[test]
    fn the_open_children_of_an_item_are_held_to_the_settings_numbers_which_have_no_default() {
        let settings = Settings::read(SAMPLE, &programs()).unwrap();
        assert_eq!(settings.items.children(), service::Children { warn: 10, most: 15 });
        for key in ["children_warn = 10\n", "children_max = 15\n"] {
            let without = SAMPLE.replace(key, "");
            assert_ne!(without, SAMPLE);
            let refused = Settings::read(&without, &programs()).expect_err("refused");
            assert!(refused.contains(key.split(' ').next().unwrap()), "{refused}");
        }
        let even = SAMPLE.replace("children_warn = 10\n", "children_warn = 15\n");
        assert!(
            Settings::read(&even, &programs()).is_ok(),
            "a warning at the most warns of nothing, and is no fault"
        );
        let above = SAMPLE.replace("children_warn = 10\n", "children_warn = 16\n");
        assert_eq!(
            Settings::read(&above, &programs()).expect_err("refused"),
            "items.children_warn: an act is warned of before it is refused: the number is no more than \
             items.children_max"
        );
    }

    #[test]
    fn levels_that_cannot_be_and_models_the_command_line_does_not_take_are_refused_all_at_once() {
        let text = (SAMPLE.replace("1 = \"claude-haiku-5-5\"", "1 = \"gpt-5\""))
            .replace("default_level = \"2\"", "default_level = \"5\"");
        let refused = Settings::read(&text, &programs()).expect_err("refused");
        assert_eq!(refused.lines().count(), 2, "{refused}");
        assert!(
            refused.contains("items.default_level: there is no level \"5\""),
            "{refused}"
        );
        assert!(refused.contains("agents.programs.claude.models.1"), "{refused}");
        let above = SAMPLE.replace("default_level = \"2\"", "default_level = \"4\"");
        let refused = Settings::read(&above, &programs()).expect_err("refused");
        assert!(refused.contains("is above \"3\""), "{refused}");
        // The one model of every round, as settings had it before levels, is refused with what replaces it.
        let before = SAMPLE.replace(AGENTS_KEY, &format!("{AGENTS_KEY}\nmodel = \"claude-haiku-5-5\""));
        let refused = Settings::read(&before, &programs()).expect_err("refused");
        assert!(refused.starts_with("agents.model: "), "{refused}");
        for key in ["[agents.levels.<name>]", "[items]", "default_level"] {
            assert!(refused.contains(key), "{refused}");
        }
    }

    #[test]
    fn the_removed_setting_of_the_branches_before_a_change_is_refused_in_words_that_say_it_can_go() {
        let text = format!(
            "{SAMPLE}\n[projects.example.github]\nrepository = \"o/n\"\nruns_on_before_branches = true\n{}",
            app()
        );
        let refused = Settings::read(&text, &programs()).expect_err("refused");
        assert!(
            refused.starts_with("projects.example.github.runs_on_before_branches: this setting was removed")
                && refused.ends_with("delete the line"),
            "{refused}"
        );
    }

    // Every key the file has that the settings do not is said in one reading, each with its path, and the faults of the
    // values beside them: a new build that no longer knows several keys of an old file says them all, not one at a time.
    // Fails where the reader stops at the first unknown key, or where the values are checked only of a file with none.
    #[test]
    fn every_unknown_key_of_the_file_is_said_at_once_with_the_faults_of_its_values() {
        let text = format!(
            "stray = 1\n{}",
            (SAMPLE.replace(AGENTS_KEY, &format!("{AGENTS_KEY}\nbogus = 3"))).replace("slots = 2\n", "")
        );
        let reading = Settings::reading(&text, &programs());
        assert_eq!(
            reading.faults,
            [
                "stray: unknown field `stray`",
                "agents.bogus: unknown field `bogus`",
                "projects.example.slots: missing. Each project has its own slots, how many agents' rounds of its works \
                 run at once, 0 where only its architect is to run: write slots in [projects.example], as \
                 install.sample.toml shows."
            ]
        );
        assert!(reading.settings.is_some(), "the settings are read beside their faults");
        let refused = Settings::read(&text, &programs()).expect_err("refused");
        assert_eq!(refused.lines().count(), 3, "{refused}");
    }

    // Every retired key is told where it went, in one reading, each by its own key, and none is said again as a key the
    // settings do not have, nor is the table of such keys that the settings no longer have. Fails where the reading stops
    // at the first of them, or says one twice.
    #[test]
    fn every_retired_key_is_told_at_once_and_none_is_said_twice() {
        let old = format!(
            "{}\n[sessions]\ncache_minutes = 60\nkeep_warm = true\nwarm_while_paused = true\n",
            SAMPLE.replace(
                AGENTS_KEY,
                &format!("{AGENTS_KEY}\nmodel = \"claude-haiku-5-5\"\nowner_language = \"Chinese\"")
            )
        );
        let reading = Settings::reading(&old, &programs());
        let keys = [
            "agents.model: ",
            "agents.owner_language: ",
            "sessions.keep_warm: ",
            "sessions.warm_while_paused: ",
            "sessions.cache_minutes: ",
        ];
        assert_eq!(reading.faults.len(), keys.len(), "{:?}", reading.faults);
        for (fault, key) in reading.faults.iter().zip(keys) {
            assert!(fault.starts_with(key), "{key}: {:?}", reading.faults);
        }
        assert!(reading.settings.is_some());
    }

    // A retired key and a table the settings lack are both said: the notice is no reason to leave the structure's fault
    // unsaid. Fails where either is dropped.
    #[test]
    fn a_retired_key_and_a_missing_table_are_both_said() {
        let text = (SAMPLE.replace(AGENTS_KEY, &format!("{AGENTS_KEY}\nmodel = \"claude-haiku-5-5\"")))
            .replace("[items]", "[itemz]");
        let reading = Settings::reading(&text, &programs());
        assert!(reading.settings.is_none());
        assert!(reading.faults[0].starts_with("agents.model: "), "{:?}", reading.faults);
        assert!(
            reading
                .faults
                .iter()
                .any(|fault| fault == "itemz: unknown field `itemz`"),
            "{:?}",
            reading.faults
        );
        assert!(
            reading
                .faults
                .last()
                .is_some_and(|fault| fault.contains("missing field `items`")),
            "{:?}",
            reading.faults
        );
    }

    // The settings' file is read with its path said on each fault, and one that cannot be read is one fault. The text
    // the engine keeps of a launch is the file's, byte for byte, even where the file has faults; a file not there has
    // none.
    #[test]
    fn a_settings_file_says_its_path_on_each_fault_and_one_that_is_not_there_is_one_fault() {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("install.toml");
        let written = format!("stray = 1\n{}", SAMPLE.replace("slots = 2\n", ""));
        std::fs::write(&file, &written).unwrap();
        let reading = Settings::load_reading(&file, &programs());
        assert_eq!(reading.faults.len(), 2, "{:?}", reading.faults);
        for fault in &reading.faults {
            assert!(fault.starts_with(&format!("{}: ", file.display())), "{fault}");
        }
        assert_eq!(reading.text.as_deref(), Some(written.as_str()));
        let missing = Settings::load_reading(&dir.path().join("none.toml"), &programs());
        assert!(missing.settings.is_none());
        assert_eq!(missing.faults.len(), 1, "{:?}", missing.faults);
        assert_eq!(missing.text, None);
    }

    // The App's private key is read as the engine starts: a key that is no file, or one that does not open, is said with
    // its key and where it is; one that opens is none. Fails where a missing key or a directory passes.
    #[test]
    fn a_private_key_that_is_no_file_that_opens_is_said_and_one_that_does_is_not() {
        let dir = tempfile::tempdir().expect("a directory");
        let app = |key: PathBuf| GitHubApp {
            app_id: 1,
            installation_id: 2,
            private_key: key,
        };
        let missing = app(dir.path().join("none.pem")).key_fault().expect("a missing key");
        assert!(missing.starts_with("github_app.private_key: "), "{missing}");
        assert!(missing.contains("none.pem"), "{missing}");
        let directory = app(dir.path().to_path_buf()).key_fault().expect("a directory");
        assert!(directory.contains("it is no file"), "{directory}");
        let key = dir.path().join("app.pem");
        std::fs::write(&key, "key").unwrap();
        assert_eq!(app(key).key_fault(), None);
    }

    #[test]
    fn an_unknown_key_is_refused() {
        let text = SAMPLE.replace(AGENTS_KEY, &format!("{AGENTS_KEY}\nslot = 3"));
        let refused = Settings::read(&text, &programs()).expect_err("an unknown key is refused");
        assert!(refused.contains("slot"), "{refused}");
    }

    // What is a project's own is in its declaration, not in the installation's settings: each key the settings once held
    // of it is refused, by its name, as any key the settings do not know is.
    #[test]
    fn what_is_a_projects_own_is_refused_in_the_installation_by_its_name() {
        let on_github = on_github();
        let at = |text: &str, from: &str, line: &str| text.replacen(from, &format!("{from}\n{line}"), 1);
        for (key, text) in [
            ("check", at(SAMPLE, "main = \"main\"", "check = \"./test.sh\"")),
            (
                "permissions",
                at(SAMPLE, "slots = 2", "permissions = { locks = [\"uv lock\"] }"),
            ),
            (
                "merge_method",
                at(&on_github, "repository = \"owner/name\"", "merge_method = \"squash\""),
            ),
            (
                "delete_branch",
                at(&on_github, "repository = \"owner/name\"", "delete_branch = false"),
            ),
            (
                "timeout_minutes",
                at(&on_github, "repository = \"owner/name\"", "timeout_minutes = 120"),
            ),
        ] {
            let refused = Settings::read(&text, &programs()).expect_err(key);
            assert!(refused.contains(&format!("unknown field `{key}`")), "{key}: {refused}");
        }
    }

    // What wf-agents gives every installation the same is no setting: the arguments the program is given, the settings
    // files it reads, the number of values a history needs, and whether `query` is open and its bounds. A file that names
    // one is refused by its key, as a key the settings do not know is, rather than taken to be in force. Milliseconds.
    #[test]
    fn what_wf_agents_gives_is_not_a_setting() {
        let at = |from: &str, line: &str| SAMPLE.replacen(from, &format!("{from}\n{line}"), 1);
        for (key, text) in [
            ("args", at(AGENTS_KEY, "args = [\"--strict-mcp-config\"]")),
            ("setting_sources", at(AGENTS_KEY, "setting_sources = \"user\"")),
            ("permissions", at(AGENTS_KEY, "permissions = { locks = [\"uv lock\"] }")),
            ("history", format!("{SAMPLE}\n[history]\nsamples = 19\n")),
            ("query", format!("{SAMPLE}\n[query]\nopen = true\n")),
        ] {
            let refused = Settings::read(&text, &programs()).expect_err(key);
            assert!(refused.contains(&format!("unknown field `{key}`")), "{key}: {refused}");
        }
    }

    /// The sample's table under this header, written in: its lines from the header to the first that is not a comment,
    /// each taken out of its comment.
    fn written_in(header: &str) -> String {
        let table = (SAMPLE.lines())
            .skip_while(|line| *line != header)
            .take_while(|line| line.starts_with('#'))
            .map(|line| line.strip_prefix("# ").unwrap_or(line))
            .collect::<Vec<_>>()
            .join("\n");
        format!("\n{table}\n")
    }

    /// The sample's table for the engine's GitHub App, written in.
    fn app() -> String {
        written_in("# [github_app]")
    }

    /// The sample with its tables for GitHub and for the engine's GitHub App written in.
    fn on_github() -> String {
        format!("{SAMPLE}{}{}", written_in("# [projects.example.github]"), app())
    }

    #[test]
    fn the_local_repository_is_the_host_where_no_github_is_given() {
        assert_eq!(
            Settings::read(SAMPLE, &programs()).unwrap().projects["example"].github,
            None
        );
    }

    #[test]
    fn the_samples_table_for_github_reads() {
        let github = (Settings::read(&on_github(), &programs()).expect("it reads").projects["example"]
            .github
            .clone())
        .expect("GitHub is the host");
        assert_eq!(github.repository, "owner/name");
        assert_eq!(github.url(), "https://github.com/owner/name.git");
        assert_eq!(github.remote, "origin");
        assert_eq!(github.start_minutes, 10);
        assert_eq!(github.gh, "gh");
        assert_eq!(
            Settings::read(&on_github(), &programs()).expect("it reads").github_app,
            Some(GitHubApp {
                app_id: 123456,
                installation_id: 12345678,
                private_key: PathBuf::from("/path/to/the/app.private-key.pem"),
            })
        );
    }

    #[test]
    fn a_work_s_pull_request_is_at_github_by_the_repository_and_its_number() {
        let github = Settings::read(&on_github(), &programs()).expect("it reads").projects["example"]
            .github
            .clone()
            .expect("GitHub is the host");
        assert_eq!(github.pull_at(12), "https://github.com/owner/name/pull/12");
        assert_eq!(github.runs_at(), "https://github.com/owner/name/actions/runs/");
    }

    #[test]
    fn what_github_cannot_be_given_is_refused_all_at_once() {
        let text = (on_github().replace("repository = \"owner/name\"", "repository = \"name\""))
            .replace("start_minutes = 10", "start_minutes = 0");
        let refused = Settings::read(&text, &programs()).expect_err("refused");
        assert_eq!(refused.lines().count(), 2, "{refused}");
        assert!(refused.contains("projects.example.github.repository"), "{refused}");
        assert!(refused.contains("projects.example.github.start_minutes"), "{refused}");
        let unknown = on_github().replace("remote = \"origin\"", "remotes = \"origin\"");
        assert!(
            Settings::read(&unknown, &programs())
                .expect_err("refused")
                .contains("remotes")
        );
    }

    /// The sample with its tables for the copies and for the engine's GitHub App written in.
    fn with_backup() -> String {
        format!("{SAMPLE}{}{}", written_in("# [backup]"), app())
    }

    #[test]
    fn the_copies_stay_on_the_machine_where_no_backup_is_given() {
        assert_eq!(Settings::read(SAMPLE, &programs()).unwrap().backup, None);
    }

    #[test]
    fn the_samples_table_for_the_copies_reads_with_its_defaults() {
        let backup = Settings::read(&with_backup(), &programs())
            .expect("it reads")
            .backup
            .expect("the copies go off the machine");
        assert_eq!(backup.repository, "owner/name");
        assert_eq!(backup.keep, 7);
        assert_eq!(backup.gh, "gh");
        // Only the repository is needed.
        let short = format!("{SAMPLE}{}\n[backup]\nrepository = \"owner/name\"\n", app());
        let backup = Settings::read(&short, &programs()).unwrap().backup.unwrap();
        assert_eq!((backup.keep, backup.gh.as_str()), (7, "gh"));
    }

    #[test]
    fn what_the_copies_cannot_be_given_is_refused_all_at_once() {
        let text = (with_backup().replace("repository = \"owner/name\"", "repository = \"name\""))
            .replace("keep = 7", "keep = 0");
        let refused = Settings::read(&text, &programs()).expect_err("refused");
        assert_eq!(refused.lines().count(), 2, "{refused}");
        assert!(refused.contains("backup.repository"), "{refused}");
        assert!(refused.contains("backup.keep"), "{refused}");
        let unknown = with_backup().replace("keep = 7", "kept = 7");
        assert!(
            Settings::read(&unknown, &programs())
                .expect_err("refused")
                .contains("kept")
        );
    }

    // Whatever the engine reaches on GitHub, a project's repository or the copies, it reaches as the GitHub App the
    // settings name, and as nothing else: settings that put either there and name no App are refused, saying what to
    // add; a token's variable, which once named the engine's token in its environment, is refused, saying what took its
    // place; and the App's table is held to ids above 0 and a key by its absolute path, all said at once.
    #[test]
    fn whatever_is_on_github_is_reached_as_the_app_the_settings_name_and_as_nothing_else() {
        let github = format!("{SAMPLE}{}", written_in("# [projects.example.github]"));
        let refused = Settings::read(&github, &programs()).expect_err("no App");
        assert_eq!(
            refused,
            "github_app: [projects.example.github] is on GitHub, where the engine acts as its GitHub App, and the \
             settings name none: add a table [github_app] with app_id, installation_id and private_key, as \
             install.sample.toml shows"
        );
        let backup = format!("{SAMPLE}{}", written_in("# [backup]"));
        let refused = Settings::read(&backup, &programs()).expect_err("no App");
        assert!(refused.starts_with("github_app: [backup] is on GitHub"), "{refused}");
        for (table, text) in [
            (
                "projects.example.github",
                on_github().replace("remote = \"origin\"", "token_env = \"WF_GITHUB_TOKEN\""),
            ),
            (
                "backup",
                with_backup().replace("keep = 7", "token_env = \"WF_BACKUP_TOKEN\""),
            ),
        ] {
            let refused = Settings::read(&text, &programs()).expect_err(table);
            assert!(
                refused.starts_with(&format!(
                    "{table}.token_env: the engine acts on GitHub as its GitHub App, with the tokens it gets for the \
                     App's installation, and reads no token from its environment: delete the line"
                )),
                "{refused}"
            );
        }
        let wrong = (on_github().replace("app_id = 123456", "app_id = 0"))
            .replace("installation_id = 12345678", "installation_id = 0")
            .replace("\"/path/to/the/app.private-key.pem\"", "\"app.private-key.pem\"");
        let refused = Settings::read(&wrong, &programs()).expect_err("refused");
        assert_eq!(
            refused.lines().collect::<Vec<_>>(),
            [
                "github_app.app_id: an App's id is a number above 0",
                "github_app.installation_id: an installation's id is a number above 0",
                "github_app.private_key: the key is named by its absolute path, not \"app.private-key.pem\"",
            ]
        );
        let unknown = on_github().replace("app_id = 123456", "id = 123456");
        assert!(
            Settings::read(&unknown, &programs())
                .expect_err("refused")
                .contains("unknown field `id`")
        );
        // An App named where nothing is on GitHub is read, and does nothing.
        let local = format!("{SAMPLE}{}", app());
        assert!(
            Settings::read(&local, &programs())
                .expect("it reads")
                .github_app
                .is_some()
        );
    }

    #[test]
    fn slots_left_out_and_a_budget_below_nothing_are_refused() {
        let text = (SAMPLE.replace("slots = 2\n", "")).replace("work_budget_usd = 5.0", "work_budget_usd = -1.0");
        let refused = Settings::read(&text, &programs()).expect_err("both are refused");
        assert_eq!(refused.lines().count(), 2, "{refused}");
    }

    // The one number of slots every project once shared, `agents.slots`, is refused by its key, with words that say to
    // set the slots of each project instead; it is never read as each project's number. Fails where the old key is
    // taken, or refused only as a key the settings do not know. Microseconds.
    #[test]
    fn the_slots_every_project_once_shared_are_refused_with_words_that_say_to_set_each_projects() {
        let old = SAMPLE.replace(AGENTS_KEY, &format!("{AGENTS_KEY}\nslots = 4"));
        let refused = Settings::read(&old, &programs()).expect_err("refused");
        assert_eq!(refused.lines().count(), 1, "{refused}");
        assert!(
            refused.starts_with("agents.slots: the slots are no longer shared by every project"),
            "{refused}"
        );
        assert!(
            refused.contains("write slots in each table [projects.<name>]"),
            "{refused}"
        );
        assert!(!refused.contains("unknown field"), "{refused}");
    }

    // Each project has its own slots, as its table writes them; a project whose table writes none is refused with words
    // that name it, every such project at once, and its slots are never taken to be a number of another's. Fails where
    // a project's missing slots are read as a default, or one project's fault hides another's. Microseconds.
    #[test]
    fn each_project_has_its_own_slots_and_one_with_none_is_refused_by_its_name() {
        let settings = Settings::read(&two_projects(), &programs()).expect("it reads");
        assert_eq!(
            settings.slots(),
            BTreeMap::from([("example".to_string(), 2), ("other".to_string(), 1)])
        );
        let none = (two_projects().replace("slots = 1\n", "")).replace("slots = 2\n", "");
        let refused = Settings::read(&none, &programs()).expect_err("refused");
        assert_eq!(refused.lines().count(), 2, "{refused}");
        for name in ["example", "other"] {
            assert!(
                refused.contains(&format!(
                    "projects.{name}.slots: missing. Each project has its own slots"
                )),
                "{name}: {refused}"
            );
            assert!(
                refused.contains(&format!(
                    "write slots in [projects.{name}], as install.sample.toml shows"
                )),
                "{name}: {refused}"
            );
        }
    }

    // A project's slots may be 0, so that of its agents only its architect runs, whose rounds take no slot: the
    // settings read, and the project's slots are 0, beside another project's own. Fails where 0 is refused, or read as
    // slots left out. Microseconds.
    #[test]
    fn a_project_may_have_no_slots_and_its_slots_are_then_0() {
        let text = two_projects().replace("slots = 2\n", "slots = 0\n");
        let settings = Settings::read(&text, &programs()).expect("a project of 0 slots reads");
        assert_eq!(
            settings.slots(),
            BTreeMap::from([("example".to_string(), 0), ("other".to_string(), 1)])
        );
        assert_eq!(settings.value("projects.example.slots").as_deref(), Some("0"));
    }

    // A setting's value is what an agent is given beside its key: a text as it is, any other value as JSON writes it;
    // a key the settings do not have, a value left out and a table left out have none.
    #[test]
    fn a_settings_value_is_given_as_an_agent_is_told_it() {
        let settings = Settings::read(SAMPLE, &programs()).unwrap();
        assert_eq!(settings.value("owner.language").as_deref(), Some("Chinese"));
        assert_eq!(settings.value("projects.example.slots").as_deref(), Some("2"));
        assert_eq!(
            settings.value("agents.programs.claude.models.2").as_deref(),
            Some("claude-sonnet-5-5")
        );
        for none in [
            "github.checks",
            "github.repository",
            "agents.config_dir",
            "owner.voice",
            "agents.slots",
            "projects.example.slots.more",
        ] {
            assert_eq!(settings.value(none), None, "{none}");
        }
        let listed = Settings::read(&on_github(), &programs()).unwrap();
        assert_eq!(
            listed.value("projects.example.github.runners").as_deref(),
            Some("[\"github\"]")
        );
    }

    /// The sample with a second project, `other`, in a repository of its own on GitHub.
    fn two_projects() -> String {
        let other = "[projects.other]\nrepo = \"/path/to/the/other\"\nmain = \"trunk\"\nslots = 1\n\n\
                     [projects.other.github]\nrepository = \"owner/other\"\nrunners = [\"github\", \"14900k\"]\n";
        format!("{SAMPLE}{}\n{other}", app())
    }

    // An installation names its projects, each with its own repository, main branch, check and host.
    #[test]
    fn an_installation_names_several_projects_each_with_its_repository_and_host() {
        let settings = Settings::read(&two_projects(), &programs()).expect("it reads");
        assert_eq!(settings.projects.keys().collect::<Vec<_>>(), ["example", "other"]);
        let (example, other) = (&settings.projects["example"], &settings.projects["other"]);
        assert_eq!(example.repo, Path::new("/path/to/the/repository"));
        assert_eq!(example.github, None, "the local repository is its host");
        assert_eq!(
            (other.repo.as_path(), other.main.as_str()),
            (Path::new("/path/to/the/other"), "trunk")
        );
        let github = other.github.as_ref().expect("GitHub is its host");
        assert_eq!(github.repository, "owner/other");
        assert_eq!(github.runners, ["github", "14900k"]);
        assert_eq!(settings.project("other"), Some(other));
        assert_eq!(settings.project("elsewhere"), None);
    }

    // What is wrong with a project's settings is said with the project's key, every project's at once; an installation
    // with no project is refused.
    #[test]
    fn what_a_project_cannot_be_given_is_said_with_its_name() {
        let text = (two_projects().replace("main = \"trunk\"", "main = \"\""))
            .replace("repository = \"owner/other\"", "repository = \"other\"")
            .replace("main = \"main\"", "main = \"\"");
        let refused = Settings::read(&text, &programs()).expect_err("refused");
        assert_eq!(refused.lines().count(), 3, "{refused}");
        assert!(
            refused.contains("projects.example.main: the main branch has a name"),
            "{refused}"
        );
        assert!(
            refused.contains("projects.other.main: the main branch has a name"),
            "{refused}"
        );
        assert!(refused.contains("projects.other.github.repository"), "{refused}");
        let start = SAMPLE.find("[projects.example]").unwrap();
        let end = SAMPLE.find("[agents]").unwrap();
        let none = format!("{}{}", &SAMPLE[..start], &SAMPLE[end..]);
        let refused = Settings::read(&none, &programs()).expect_err("refused");
        assert!(
            refused.starts_with("projects: the installation names at least one project"),
            "{refused}"
        );
        let spaced = SAMPLE.replace("[projects.example]", "[projects.\" example\"]");
        assert!(
            Settings::read(&spaced, &programs())
                .expect_err("refused")
                .contains("a project's name is some text")
        );
    }

    // No project is named as the overseer is, since an architect's `tell` names the overseer by that name in place of a
    // project's: the settings refuse it, saying why. Fails where such a project is taken.
    #[test]
    fn a_project_named_as_the_overseer_is_refused() {
        let named = (SAMPLE.replace("[projects.example]", &format!("[projects.{}]", work::OVERSEER)))
            .replace("project = \"example\"", &format!("project = \"{}\"", work::OVERSEER));
        let refused = Settings::read(&named, &programs()).expect_err("refused");
        assert!(
            refused.contains("projects.overseer: `overseer` is the overseer's name"),
            "{refused}"
        );
    }

    // Settings written when an installation had one project, in [project] and [github], are told where each went,
    // both at once: the one edit an installation of one project needs.
    #[test]
    fn the_tables_of_the_one_project_are_told_where_they_went() {
        let one = SAMPLE.replace("[projects.example]", "[project]");
        let refused = Settings::read(&one, &programs()).expect_err("refused");
        assert!(
            refused.starts_with("project: an installation names each of its projects now"),
            "{refused}"
        );
        assert!(refused.contains("write [project] as [projects.<name>]"), "{refused}");
        let both = format!("{one}\n[github]\nrepository = \"owner/name\"\n");
        // Both are told, the first two lines, before the faults of what the settings lack without them.
        let refused = Settings::read(&both, &programs()).expect_err("refused");
        assert!(
            refused.lines().next().is_some_and(|l| l.starts_with("project: ")),
            "{refused}"
        );
        assert!(
            refused.lines().nth(1).is_some_and(|l| l.starts_with("github: ")),
            "{refused}"
        );
        assert!(!refused.contains("unknown field"), "{refused}");
        // Moved as it says, it reads, with the App it is reached as.
        let moved = both
            .replace("[project]", "[projects.example]")
            .replace("[github]", "[projects.example.github]");
        let moved = format!("{moved}{}", app());
        assert!(
            Settings::read(&moved, &programs()).expect("it reads").projects["example"]
                .github
                .is_some()
        );
    }

    // The subagents an agent may start are three where the settings give none, or as they say.
    #[test]
    fn the_subagents_are_three_where_the_settings_give_none() {
        let settings = Settings::read(SAMPLE, &programs()).unwrap();
        assert_eq!(settings.value("agents.subagents.most").as_deref(), Some("3"));
        let given = SAMPLE.replace(
            "work_budget_usd = 5.0",
            "work_budget_usd = 5.0\nsubagents = { most = 1 }",
        );
        assert_eq!(Settings::read(&given, &programs()).unwrap().agents.subagents.most, 1);
    }

    // Keeping sessions warm was a key of these settings, under two names: settings that still name either are told
    // that it is the engine's own state now, which the owner switches on their page.
    #[test]
    fn the_keys_that_once_said_whether_sessions_are_kept_warm_are_told_where_it_went() {
        for key in ["keep_warm", "warm_while_paused"] {
            let old = format!("{SAMPLE}\n[sessions]\n{key} = true\n");
            let refused = Settings::read(&old, &programs()).expect_err("refused");
            assert!(refused.contains(&format!("sessions.{key}")), "{refused}");
            assert!(refused.contains("page"), "{refused}");
        }
    }

    // The context at which the agents' program compacts a session was `context_limit`, which said "limit" of a number
    // that ends no session: settings that still name it are told where it went.
    #[test]
    fn the_context_a_session_is_compacted_at_where_it_once_was_is_told_where_it_moved() {
        let old = format!("{SAMPLE}\n[sessions]\ncontext_limit = 500000\n");
        let refused = Settings::read(&old, &programs()).expect_err("refused");
        assert!(refused.contains("sessions.context_limit"), "{refused}");
        assert!(
            refused.contains("compact_at.<level> in [agents.programs.<program>]"),
            "{refused}"
        );
    }

    // The owner's language was once a setting of the agents: settings that still say it there are told where it went.
    #[test]
    fn the_owners_language_where_it_once_was_is_told_where_it_moved() {
        let old = SAMPLE.replace(
            "work_budget_usd = 5.0",
            "work_budget_usd = 5.0\nowner_language = \"Chinese\"",
        );
        let refused = Settings::read(&old, &programs()).expect_err("refused");
        assert!(refused.contains("agents.owner_language"), "{refused}");
        assert!(refused.contains("[owner]"), "{refused}");
    }

    // The project the engine's own observations are of is named by the installation, with no default: the sample
    // names one, and settings that leave it out, leave it empty or name no project are refused with words that say
    // which setting is wrong, and nothing else is.
    #[test]
    fn the_project_of_the_engines_observations_is_named_and_has_no_default() {
        assert_eq!(
            Settings::read(SAMPLE, &programs()).expect("it reads").engine.project,
            "example"
        );
        let named = "[engine]\n";
        let project = "project = \"example\"\n";
        let at = SAMPLE.find(named).unwrap();
        let end = at + SAMPLE[at..].find(project).unwrap() + project.len();
        let without = format!("{}{}", &SAMPLE[..at], &SAMPLE[end..]);
        assert_ne!(without, SAMPLE, "the sample names it");
        let left_out = Settings::read(&without, &programs()).expect_err("refused");
        assert_eq!(left_out.lines().count(), 1, "{left_out}");
        assert!(left_out.starts_with("engine.project: missing."), "{left_out}");
        let empty = Settings::read(&SAMPLE.replace(project, "project = \"\"\n"), &programs()).expect_err("refused");
        assert!(empty.starts_with("engine.project: missing."), "{empty}");
        let other =
            Settings::read(&SAMPLE.replace(project, "project = \"elsewhere\"\n"), &programs()).expect_err("refused");
        assert_eq!(other.lines().count(), 1, "{other}");
        assert!(
            other.starts_with("engine.project: \"elsewhere\" is no project"),
            "{other}"
        );
        // The project is any of the installation's: a second one is named as well.
        let two = format!("{SAMPLE}\n[projects.other]\nrepo = \"/path/to/the/other\"\nmain = \"main\"\nslots = 1\n");
        let both = two.replace(project, "project = \"other\"\n");
        assert_ne!(both, two, "the sample names it");
        assert_eq!(
            Settings::read(&both, &programs()).expect("it reads").engine.project,
            "other"
        );
    }

    // Each key that was the agents' program's own before each program had a table is refused by its key, with where it
    // went; `sessions.cache_minutes`, which the program says now, with that it is gone. Fails where an old key is taken,
    // or refused as a key the settings do not know with nothing said of where it went. Microseconds each.
    #[test]
    fn a_key_that_is_the_programs_own_where_it_once_was_is_told_where_it_went() {
        let at = |from: &str, line: &str| SAMPLE.replacen(from, &format!("{from}\n{line}"), 1);
        let easy = "desc = \"Easy work: small and clear, with little to work out\"";
        for (key, text, place) in [
            ("agents.command", at(AGENTS_KEY, "command = \"claude\""), "command in"),
            (
                "agents.levels.1.model",
                at(easy, "model = \"claude-haiku-5-5\""),
                "models.<level> in",
            ),
            (
                "sessions.compact_at",
                format!("{SAMPLE}\n[sessions]\ncompact_at = 500000\n"),
                "compact_at.<level> in",
            ),
            (
                "sessions.warm_minutes",
                format!("{SAMPLE}\n[sessions]\nwarm_minutes = 55\n"),
                "warm_minutes in",
            ),
        ] {
            let refused = Settings::read(&text, &programs()).expect_err(key);
            assert!(refused.starts_with(&format!("{key}: ")), "{key}: {refused}");
            assert!(
                refused.contains(&format!("{place} [agents.programs.<program>]")),
                "{key}: {refused}"
            );
        }
        let cached = format!("{SAMPLE}\n[sessions]\ncache_minutes = 60\n");
        let refused = Settings::read(&cached, &programs()).expect_err("refused");
        assert!(refused.starts_with("sessions.cache_minutes: "), "{refused}");
        assert!(refused.contains("the program's to say"), "{refused}");
    }

    // Each table is of a program the engine's binary registers, and each names a model for each level and for no other.
    // Fails where a name the binary does not know is taken, as a round would then have no program to run, or a level is
    // left with no model. Microseconds each.
    #[test]
    fn a_program_the_engine_does_not_know_or_a_level_with_no_model_is_refused() {
        let table = format!(
            "{SAMPLE}\n[agents.programs.other]\ncommand = \"other\"\nmodels = {{}}\nefforts = {{}}\ncompact_at = {{}}\n"
        );
        let refused = Settings::read(&table, &programs()).expect_err("refused");
        assert_eq!(
            refused,
            "agents.programs.other: there is no agents' program named so; the engine runs its rounds with one of claude"
        );
        let without = SAMPLE.replace("2 = \"claude-sonnet-5-5\"\n", "");
        assert_ne!(without, SAMPLE, "the sample names the model of level 2");
        let refused = Settings::read(&without, &programs()).expect_err("refused");
        assert_eq!(refused, "agents.programs.claude.models: level \"2\" has no model");
        let extra = SAMPLE.replace(
            "4 = \"claude-fable-5-1\"",
            "4 = \"claude-fable-5-1\"\n5 = \"claude-opus-5-5\"",
        );
        let refused = Settings::read(&extra, &programs()).expect_err("refused");
        assert_eq!(refused, "agents.programs.claude.models.5: there is no level \"5\"");
    }

    // Each program's table gives a reasoning effort for each level and for no other, one of those a command line takes.
    // Fails where a level may go without one, as its rounds would then run at whatever the program takes by itself,
    // unsaid; or where one for no level, or a word that is no effort, is taken. Microseconds each.
    #[test]
    fn a_level_with_no_effort_an_effort_at_no_level_and_a_word_that_is_none_are_refused() {
        let table = "[agents.programs.claude.efforts]\n1 = \"xhigh\"\n2 = \"medium\"\n";
        assert!(SAMPLE.contains(table), "the sample gives the efforts");
        let with = |lines: &str| {
            let text = SAMPLE.replace(table, &format!("[agents.programs.claude.efforts]\n{lines}"));
            Settings::read(&text, &programs()).expect_err("refused")
        };
        assert_eq!(
            with("1 = \"xhigh\"\n"),
            "agents.programs.claude.efforts: level \"2\" has no reasoning effort"
        );
        assert_eq!(
            with("1 = \"xhigh\"\n2 = \"medium\"\n9 = \"low\"\n"),
            "agents.programs.claude.efforts.9: there is no level \"9\""
        );
        let word = with("1 = \"xhigh\"\n2 = \"highest\"\n");
        assert!(word.contains("highest"), "{word}");
    }

    // A settings file that still names `agents.program` is refused by the words that say the program follows the account
    // in use and what to do, and its key is not said again as one the settings do not have. Fails where the key is
    // taken, or said only as an unknown key. Microseconds.
    #[test]
    fn agents_program_is_refused_with_the_words_that_say_the_program_follows_the_account_in_use() {
        let old = SAMPLE.replace(AGENTS_KEY, &format!("{AGENTS_KEY}\nprogram = \"claude\""));
        assert_ne!(old, SAMPLE);
        let refused = Settings::read(&old, &programs()).expect_err("refused");
        assert!(
            refused.starts_with("agents.program: a round runs with the program of the account it runs under"),
            "{refused}"
        );
        assert!(refused.contains("take agents.program out of [agents]"), "{refused}");
        assert!(!refused.contains("unknown field"), "said once, as told: {refused}");
        assert_eq!(refused.lines().count(), 1, "{refused}");
    }

    // Each program's numbers are held to what that program takes, and to no other's: the context Claude's command line
    // compacts at is refused for a program that compacts within 1 and 10 tokens, beside Claude's table that holds it.
    // Fails where one range or one cache holds for every program, so that taking another program into use is refused
    // for numbers that are right for it. Microseconds each.
    #[test]
    fn each_programs_numbers_are_held_to_what_that_program_takes() {
        let both = Registry::new(vec![Arc::new(claude::Claude), Arc::new(Uncached)], "claude").expect("two programs");
        let in_use = SAMPLE.to_string();
        let models = "models = { 1 = \"claude-haiku-5-5\", 2 = \"claude-sonnet-5-5\", 3 = \"claude-opus-5-5\", \
                      4 = \"claude-fable-5-1\" }\nefforts = { 1 = \"low\", 2 = \"medium\", 3 = \"high\", 4 = \"xhigh\" }";
        let prices = [
            "claude-haiku-5-5",
            "claude-sonnet-5-5",
            "claude-opus-5-5",
            "claude-fable-5-1",
        ]
        .map(|model| format!("prices.\"{model}\" = {{ input = 1.0, cached = 0.1, output = 5.0 }}\n"))
        .concat();
        let table = |compact: u64| {
            format!(
                "{in_use}\n[agents.programs.uncached]\ncommand = \"uncached\"\n\
                 compact_at = {{ 1 = {compact}, 2 = 5, 3 = 5, 4 = 5 }}\nwarm_minutes = 600\n{models}\n{prices}"
            )
        };
        assert_eq!(
            Settings::read(&table(500_000), &both).expect_err("refused"),
            "agents.programs.uncached.compact_at.1: uncached compacts a session within 1 and 10 tokens"
        );
        let read = Settings::read(&table(5), &both).expect("a program that keeps no cache pings at no time");
        assert_eq!(read.compact_at("uncached", "1"), Ok(Some(5)));
        let warm = read.policy(&Programs::new(both)).warm;
        assert!(warm.contains_key("claude"), "Claude's own cache");
        assert!(!warm.contains_key("uncached"), "a program that keeps no cache");
        assert_eq!(
            read.agents.programs["claude"].compact_at["1"], 500_000,
            "Claude's own number"
        );
    }
}
