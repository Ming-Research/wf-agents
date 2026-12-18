//! The real carriers of what the engine gives to be done: the engine's own acts with plain `git` in the project's
//! repository and its host, the agents' rounds with the agents' program of their account in each work's
//! worktree, reached through its interface (crate `program`), and the tools agents ask for. They are what
//! `wf-agents run` carries the works out with where no script is given, as the installation's settings say.
//!
//! The modules of the carriers that, with their tests, use nothing of the carriers outside them are the crate
//! `carry_base` beneath this one, and its public modules are named again here as this crate's own: [`settings`],
//! [`returns`], [`cli`], [`permissions`], [`failure`], [`session`], [`account`], [`guard`], [`programs`] and
//! [`comparing`].
//!
//! - [`settings`]: the installation's settings, read from `install.toml`, and the settings a text names given with
//!   their values.
//! - [`projects`]: the projects the settings name, each with its declaration from its repository, and what the loop
//!   gives the acts and the tools reaching the project of the work's item.
//! - [`system`]: the system prompt of a line's session, made as the session begins from the files beside the flows
//!   (`flow::system`) and kept with it, and what is checked of it as the engine starts.
//! - [`git`]: a work's branch and worktree, what the check before its merge finds there, and the merge into the
//!   repository's own main branch.
//! - `host`: where the project's repository is hosted: the head of main, the verdict on a work's commit, the merge.
//! - `acts`: the engine's acts, as the rounds of the cells they carry out on the host.
//! - `changed`: what a work changed, worked out with git for its page.
//! - [`returns`]: what came back, read in the form of return of its flow against the cell it was entered for.
//! - [`cli`]: the command line of a round, the same for every program: its environment, its session, the files its
//!   hooks read and write, and its stream, read by the program's reader, made into what came back and what it took.
//! - [`permissions`]: what the agents of a line may run, and what they are told of it.
//! - [`failure`]: the kind of cause of a round that failed, told apart by the fields the program's stream names the
//!   service's errors in and by the words of what it reported, and the looks at the network.
//! - [`outside`]: the check of the outside the agents' rounds need, which the engine takes by itself while they wait
//!   for it, and as the owner looks at the accounts' usage: an account in use, the network and a short request.
//! - `agents`: the agents' rounds, run with the program, a few at a time.
//! - [`catch_up`]: the work's branch taking main in as a run of a cell that changes the code starts.
//! - `follows`: the directory of a work that follows main, which has no branch, moved to main's head as a run of a cell
//!   on a line that follows main starts.
//! - `kept`: what each round of an agent was told and returned, where it is kept and how it is read back.
//! - `tools`: the tools, `query` and `run_tests`.
//! - `branch`: what the engine reads of a work's branch as data of the work, in one step: [`tree`], the design tree on
//!   it, and [`head`], the work's head, each the data of a source outside the work.
//! - [`session`]: the sessions of each line of each work, worked out from the installation's id.
//! - `held` and `process`: what a carrier holds while it carries something out, and the programs it runs to do so.
//! - [`account`]: the account the agents' program makes its calls under: the variables it is given of it, the token
//!   or the login directory of the account in use, the program's directory, and the usage its stream says.
//! - [`keychain`]: the tokens of the accounts, kept in the login keychain through `security`, which it runs in a thread
//!   by [`output_blocking`], as everything that runs a short program there does.

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

mod acts;
mod agents;
mod branch;
pub mod catch_up;
mod changed;
pub mod commit_lines;
mod expected;
mod file_changes;
mod follows;
pub mod git;
pub mod head;
mod held;
mod hold;
mod host;
mod kept;
pub mod keychain;
pub mod live;
pub mod look;
pub mod outside;
mod process;
pub mod projects;
mod protected;
pub mod refresh;
pub mod system;
mod tests_only;
mod tools;
pub mod tree;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use acts::Acts;
pub use carry_base::{account, cli, comparing, failure, guard, permissions, programs, returns, session, settings};
use host::Host;
use live::Swap;
pub use program::Registry;
use projects::ByProject;
use service::{Carriers, Rounds, Tools as ToolsTrait};
use settings::Project;
use tools::Tools;

pub use acts::{Head, Line, LineWatch, MAIN, RECENT, WATCH, Watch, Words, faults, main_faults, word_faults};
pub use agents::{Agents, Of, ROUNDS};
pub use branch::compared;
pub use host::github::{GhOffsite, Keeping, NIGHTLY_EVERY, Nightly, Starts, UPLOAD_RATE, building};
pub use process::{STOP_WAIT, TAIL, Unrun, output_blocking};
pub use settings::{InstallNeeds, Programs, Settings, Wait};
pub use tools::{Cancel, Limits, QUERY, Querying, RUN_TESTS};

/// The carriers of these settings, keeping what they keep in the data directory: the installation's id, the works'
/// worktrees, and what each round was told and returned. The agents' rounds are told, and given the form of return,
/// as what is written beside the flows says, and their system prompts are made from it with the declaration of the
/// project of the work's item ([`system`]). A project whose declaration cannot be used is held, and its works are
/// carried out in no way but a failed round that says why ([`projects::declared`]).
///
/// Each project's acts and tools are carried out on the host its settings say: GitHub where they have a table for it,
/// as the engine's GitHub App the settings name, and its local repository where they have none. The tokens of the
/// accounts the agents run under are kept in the login keychain ([`keychain`]). The agents run with the program the
/// settings name, of those the engine's binary registers, `programs`.
pub fn carriers(
    settings: Settings,
    programs: Registry,
    data: &Path,
    beside: flow::agents::Agents,
    flows: &[flow::Compiled],
) -> Result<Carriers, String> {
    carry(settings, programs, data, beside, flows).map(|carried| carried.carriers)
}

/// The carriers [`carriers`] gives, the tokens of the accounts kept by what is given here in place of the login
/// keychain, as a test keeps them.
pub fn carriers_keeping(
    settings: Settings,
    programs: Registry,
    data: &Path,
    beside: flow::agents::Agents,
    flows: &[flow::Compiled],
    tokens: Arc<dyn service::Tokens>,
) -> Result<Carriers, String> {
    carry_keeping(settings, programs, data, beside, flows, Some(tokens)).map(|carried| carried.carriers)
}

/// The watches of a project's acts: of main's head, and of main's first-parent commits.
type Watches = (Watch, LineWatch);

/// The watch of main of a project's acts, with the project's name and the name of its main branch, the watch of its
/// first-parent commits, and the watch of the nightly workflows its declaration names, where it names any.
pub struct ProjectWatch {
    pub project: String,
    pub main: String,
    pub watch: Watch,
    /// The watch of main's first-parent commits, with the pull requests the host says each came in by.
    pub line: LineWatch,
    pub nightly: Option<Nightly>,
    /// The refresh of the project's declaration, which the watch of main asks for a reading at each head it finds.
    pub refresh: Arc<refresh::Refresh>,
}

/// What [`carry`] gives beside the carriers.
pub struct Carried {
    pub carriers: Carriers,
    pub watches: Vec<ProjectWatch>,
    /// Each project's declaration as the carriers go on with it, or why the project is held, which the owner's page
    /// shows: a refresh replaces what a project's entry says.
    pub shown: Arc<refresh::Shown>,
    /// The reading of each project's declaration the engine made as it started, for the loop to keep.
    pub readings: Vec<store::DeclarationReading>,
}

/// The carriers of these settings, as [`carriers`] gives them; the watch of main of each project's acts, which
/// whoever runs the loop runs beside it, saying what it finds to the loop as the source [`MAIN`] of that project; and
/// each project's declaration as the carriers read it, or why the project is held, which the owner's page shows. The
/// acts and the commits the engine makes say what is written beside the flows says, as the agents' rounds do.
pub fn carry(
    settings: Settings,
    programs: Registry,
    data: &Path,
    beside: flow::agents::Agents,
    flows: &[flow::Compiled],
) -> Result<Carried, String> {
    carry_keeping(settings, programs, data, beside, flows, None)
}

/// What keeps the carriers from being made that is in files outside the flows and the declarations, which the settings
/// name, found without making anything in the data directory: the GitHub App's private key, where a project or the
/// copies are on GitHub, which is no file that opens; and the agents' program's directory, `profile` in the data
/// directory, whose settings files the program in use finds a fault with. The carriers say the same of both as they are
/// made, and the engine does not start for them; this says them before, with the rest of what is wrong with the
/// settings.
pub fn unmade(settings: &Settings, programs: &Registry, data: &Path) -> Vec<String> {
    let mut faults = Vec::new();
    let on_github = settings.projects.values().any(|project| project.github.is_some()) || settings.backup.is_some();
    if on_github && let Some(fault) = settings.github_app.as_ref().and_then(settings::GitHubApp::key_fault) {
        faults.push(fault);
    }
    faults.extend(directory_faults(settings, programs, &account::profile(data)));
    faults
}

/// What is wrong with the agents' programs' own settings in their directory, `profile` in the data directory, for each
/// program the settings give a table of that the binary registers: a round runs with the program of the account it runs
/// under, whichever that is.
fn directory_faults(settings: &Settings, programs: &Registry, profile: &Path) -> Vec<String> {
    (settings.programs(programs).into_iter())
        .flat_map(|program| program.directory_faults(profile))
        .collect()
}

/// The engine's GitHub App the settings name, for a project on GitHub: the one made for the first such project, which
/// every other shares, so that the installation's token, the same for each, is got once with `openssl` and `curl`, not
/// once for each project; none where the settings name none. Why, where its private key cannot be read.
fn shared_app(
    made: &mut Option<Arc<host::github::App>>,
    named: Option<&settings::GitHubApp>,
    clock: &Arc<dyn service::Clock>,
) -> Result<Option<Arc<host::github::App>>, String> {
    if let Some(app) = made {
        return Ok(Some(app.clone()));
    }
    let Some(named) = named else {
        return Ok(None);
    };
    let app = Arc::new(host::github::App::new(named, clock.clone())?);
    *made = Some(app.clone());
    Ok(Some(app))
}

/// Each agents' program the settings name a table of that the binary registers, with the command that starts it: the
/// programs an account may have been added for, whichever is in use.
pub(crate) fn named_programs(settings: &Settings, registered: &Registry) -> Vec<(Arc<dyn program::Program>, String)> {
    (settings.programs(registered).into_iter())
        .filter_map(|program| {
            let command = settings.program_named(program.name())?.command.clone();
            Some((program, command))
        })
        .collect()
}

/// The login keychain of the installation of this id, which keeps the tokens of the accounts, and the login directories
/// of the accounts whose credential is one, in the data directory `data`, for each program of `named`, which an account
/// may be added for and run with whichever program the engine runs. The carriers and the check of the settings
/// ([`look`]) make it the one way.
fn login_keychain(
    installation: &uuid::Uuid,
    data: &Path,
    named: &[(Arc<dyn program::Program>, String)],
) -> Arc<dyn service::Tokens> {
    let mut keychain = keychain::Keychain::new(Path::new(keychain::SECURITY), installation);
    for (program, command) in named {
        keychain = keychain.with_logins_of(program.name(), account::Logins::new(data, program, command));
    }
    Arc::new(keychain)
}

/// What each program of `named` says of the accounts added for it, in the order given: how a token is got, how long it
/// lasts, how a login is made and whether the program says an account's usage. The programs an account may be added for.
fn account_programs(data: &Path, named: &[(Arc<dyn program::Program>, String)]) -> Vec<service::AccountProgram> {
    (named.iter())
        .map(|(program, command)| service::AccountProgram {
            name: program.name().to_string(),
            adding: program.adding(command),
            life_ms: program.token_life_ms(),
            login_command: account::Logins::new(data, program, command).map(|logins| logins.command()),
            usage_by_token: program.reports_usage(program::Sign::Token),
            usage_by_login: program.reports_usage(program::Sign::Login),
        })
        .collect()
}

/// The carriers, the watches and the declarations [`carry`] gives, the tokens of the accounts kept by what is given,
/// or, with none, in the login keychain under the installation's id; the agents' program's directory, `profile` in the
/// data directory, made where it is missing, whose settings files there the program in use finds no fault with.
fn carry_keeping(
    settings: Settings,
    programs: Registry,
    data: &Path,
    beside: flow::agents::Agents,
    flows: &[flow::Compiled],
    tokens: Option<Arc<dyn service::Tokens>>,
) -> Result<Carried, String> {
    let programs = Programs::new(programs);
    let words = beside.acts.clone();
    // The worktrees are given to git by their path, which git would read against the repository's directory were it
    // relative.
    let data = std::path::absolute(data).map_err(|e| format!("{}: {e}", data.display()))?;
    let installation = session::installation(&data)?;
    // No tokens given means the login keychain, which the doc says.
    let tokens: Arc<dyn service::Tokens> = match tokens {
        Some(tokens) => tokens,
        None => login_keychain(&installation, &data, &named_programs(&settings, programs.registered())),
    };
    let profile = account::profile(&data);
    std::fs::create_dir_all(&profile).map_err(|e| format!("{}: {e}", profile.display()))?;
    // The home the program is given in place of the owner's, empty (decision agents-have-a-home-of-their-own).
    let home = account::home(&data);
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    // The hook that ends the agents' commits with the item and the work, which each round's git is given.
    commit_lines::install(&data)?;
    // The program reads its own settings there with every command: one that gives it a credential of no account's, or
    // names a permission mode it would ignore, keeps the engine from starting (decision
    // the-programs-directory-is-the-engines).
    let faults = directory_faults(&settings, programs.registered(), &profile);
    if !faults.is_empty() {
        return Err(faults.join("; "));
    }
    let tag = git::tag(&installation);
    let query = querying(&beside, &data);
    let (mut acts, mut tools, mut watches, mut of) = (BTreeMap::new(), BTreeMap::new(), Vec::new(), BTreeMap::new());
    // What the page shows of each project's declaration, which a refresh of a project's declaration replaces.
    let shown = refresh::Shown::of(projects::Declarations::new());
    // The files beside the flows as they are for every project, which each refresh judges its project's declaration by.
    let installed = beside.clone();
    // The network reaches a project's host on GitHub, one look for every such project, and no network a local one.
    let mut host_look: Option<Arc<dyn service::Network>> = None;
    // The clock the hosts on GitHub read: the machines' turns, and when a token of the engine's GitHub App expires; and
    // the watch of main's commits, to tell how young a commit is.
    let clock: Arc<dyn service::Clock> = Arc::new(service::SystemClock);
    // The machines the projects' measurements run on, whose turns every project's host on GitHub shares.
    let machines =
        Arc::new(host::github::Machines::new(clock.clone()).engine_only(settings.machines.engine_only.clone()));
    // The engine's GitHub App, once a project on GitHub has made it, which every project on GitHub shares.
    let mut github_app: Option<Arc<host::github::App>> = None;
    // The reading the engine makes of each project's declaration as it starts, which the loop keeps.
    let (declared, faults, readings) =
        projects::declared_with_readings(&settings, programs.registered(), &beside, flows);
    if !faults.is_empty() {
        return Err(faults.join("; "));
    }
    for (name, declared) in declared {
        // A project held for its declaration carries nothing out: its works fail with why, each round.
        let declared = match declared {
            Ok(declared) => declared,
            Err(why) => {
                acts.insert(name.clone(), Err(why.clone()));
                tools.insert(name.clone(), Err(why.clone()));
                shown.show(&name, Err(why.clone()));
                of.insert(name, Err(why));
                continue;
            }
        };
        let started = declared.text.clone();
        shown.show(&name, Ok(declared.text));
        let declaration = declared.declaration;
        let mut project = declared.settings;
        project.commits = beside.commits.clone();
        project.identity = settings.commits.clone();
        let beside = declared.beside;
        let tool = beside.tools.get(tools::RUN_TESTS).cloned();
        let said = tools::Said::of(&beside).map_err(|why| format!("projects.{name}: {why}"))?;
        // What the carriers of the project take of its declaration, each in a cell a refresh of the declaration
        // replaces. The check before the merge holds a change to what the project protects until the owner lets it
        // merge.
        let of_cell = Swap::new(agents::OfDeclaration::of(&settings, &beside, declaration.clone()));
        let protecting = Swap::new(acts::Protecting {
            paths: declaration.protected.paths.clone(),
            words: Some(beside.asks.protected.clone()),
            hold: Some(beside.asks.hold.clone()),
            tree: declaration.tree.clone(),
            judging: None,
        });
        let lock = Swap::new(tools::Locking::of(&declaration, &beside, &settings));
        let (rounds, answers, watch, main, nightly, host_cells, swapped) = match &project.github {
            None => {
                let check = (declaration.local.as_ref())
                    .map(|local| local.check.clone())
                    .ok_or_else(|| format!("projects.{name}: {} has no [local] check", flow::agents::DECLARATION))?;
                let check = Swap::new(check);
                let host = host::Local::new(project.clone(), check.get().to_string())
                    .checking(check.clone())
                    .giving(settings.agents.env.clone())
                    .saying(tool.as_ref());
                let (rounds, answers, watch, main) = on(
                    host,
                    &project,
                    &data,
                    &tag,
                    (words.clone(), protecting.clone(), None),
                    (query.clone(), said, lock.clone()),
                    clock.clone(),
                );
                let swapped: Box<dyn Fn() + Send + Sync> = Box::new(|| {});
                (
                    rounds,
                    answers,
                    watch,
                    main,
                    None,
                    refresh::HostCells::Local(check),
                    swapped,
                )
            }
            Some(github) => {
                let gh_dir = data.join("gh");
                let ids = (installation, machines.clone());
                let at = (&project, &declaration, &beside);
                let app = (shared_app(&mut github_app, settings.github_app.as_ref(), &clock))
                    .map_err(|why| format!("projects.{name}: {why}"))?;
                let host = github_host(&name, (github, app), at, &words.check, (&data, &gh_dir), ids)?;
                // The reading the host goes on with, which a refusal that comes of the declaration says.
                let given = host.given_cell();
                let mut first = (*given.get()).clone();
                first.read = Some(host::github::Read {
                    commit: started.commit.clone(),
                    at: (clock.now())
                        .map(|time| engine_log::utc(time.0))
                        // default: a clock that cannot tell the time at the start says so in the reading's words.
                        .unwrap_or_else(|why| format!("a time the clock could not tell ({why})")),
                    behind: None,
                });
                given.set(first);
                let host = Arc::new(host);
                host::GitHub::share_machines(&host);
                // The machines a new declaration names are told of this project as it is read.
                let swapped = host::GitHub::resharing(&host);
                let look = (host_look.get_or_insert_with(|| Arc::new(failure::LookAt(host::github::LOOK.to_string()))))
                    .clone();
                let nightly = host::GitHub::nightly(&host, &name, clock.clone(), host::github::NIGHTLY_EVERY);
                let (rounds, answers, watch, main) = on(
                    host,
                    &project,
                    &data,
                    &tag,
                    (words.clone(), protecting.clone(), Some(look)),
                    (query.clone(), said, lock.clone()),
                    clock.clone(),
                );
                (
                    rounds,
                    answers,
                    watch,
                    main,
                    Some(nightly),
                    refresh::HostCells::GitHub(given),
                    swapped,
                )
            }
        };
        let cells = refresh::Cells {
            of: of_cell.clone(),
            protecting,
            locking: lock,
            host: host_cells,
        };
        let refreshing = refresh::Refresh::new(
            &name,
            (&settings, programs.registered(), &installed, flows),
            &settings.projects[&name],
            cells,
            (shown.clone(), clock.clone()),
            swapped,
            (&started.commit, Some(started.text.clone()), true),
        );
        acts.insert(name.clone(), Ok(rounds));
        tools.insert(name.clone(), Ok(answers));
        let (watch, line) = watch;
        watches.push(ProjectWatch {
            project: name.clone(),
            main: project.main.clone(),
            watch,
            line,
            nightly,
            refresh: refreshing,
        });
        of.insert(name, Ok(agents::Of::sharing(project, beside, of_cell, main)));
    }
    let slots = settings.slots();
    let children = Some(settings.items.children());
    let root_level = Some(settings.items.root_level.clone());
    let engine_project = settings.engine.project.clone();
    // A check of the outside is the check of the program an account was added for: one for each program the settings
    // name a table of.
    let mut checks = BTreeMap::new();
    for named in settings.programs(programs.registered()) {
        checks.insert(
            named.name().to_string(),
            outside::Check::of(&settings, &beside, tokens.clone(), &data, named.clone())?,
        );
    }
    let outside = outside::Checks::new(&beside.cost.check.no_account, checks);
    let account_programs = account_programs(&data, &named_programs(&settings, programs.registered()));
    let carriers = Carriers {
        slots,
        engine_project,
        children,
        root_level,
        agents: Arc::new(Agents::new(
            settings,
            programs,
            data.clone(),
            installation,
            of,
            tokens.clone(),
        )),
        acts: Arc::new(ByProject {
            of: acts,
            said: beside.installation.no_project.clone(),
            withdrawn: beside.halts.withdrawn.clone(),
        }),
        tools: Arc::new(projects::ProjectTools {
            projects: ByProject {
                of: tools,
                said: beside.installation.no_project.clone(),
                withdrawn: beside.halts.withdrawn.clone(),
            },
            machines,
        }),
        outside: Arc::new(outside),
        host: host_look,
        tokens,
        account_programs,
        halts: beside.halts.clone(),
        tests_tool: beside.tools.get(tools::RUN_TESTS).cloned(),
        fork_tool: beside.tools.get(driver::timed::FORK).cloned(),
        conversation_tool: beside.tools.get(driver::entries::CONVERSATION).cloned(),
        views: None,
        acting: None,
    };
    Ok(Carried {
        carriers,
        watches,
        shown,
        readings,
    })
}

/// The host on GitHub of the project of this name, as the settings (`github`, and the App they name) and the project's
/// declaration and the words beside the flows say, reached with `gh` as the App, whose configuration is kept in
/// `gh_dir`, which is made where it is not there. The carriers and the check of the settings ([`look`]) make it the one
/// way.
fn github_host(
    name: &str,
    (github, app): (&settings::GitHub, Option<Arc<host::github::App>>),
    (project, declaration, beside): (&Project, &flow::agents::Declaration, &flow::agents::Agents),
    check: &flow::agents::Check,
    (data, gh_dir): (&Path, &Path),
    ids: (uuid::Uuid, Arc<host::github::Machines>),
) -> Result<host::GitHub<host::github::Gh>, String> {
    // default: an unset `HOME` means there is no home directory to withhold from the agents' view.
    let env = |name: &str| std::env::var(name).ok();
    let merging = (declaration.pull_request.as_ref())
        .ok_or_else(|| format!("projects.{name}: {} has no [pull_request]", flow::agents::DECLARATION))?;
    let tool = beside.tools.get(tools::RUN_TESTS).cloned();
    let hosting = (tool, Some(check.clone()), beside.pull_request.clone());
    let ci = declaration.ci.clone();
    host::GitHub::from_settings((github, app), project, (data, gh_dir), ids, env, (ci, merging), hosting)
        .map_err(|why| format!("projects.{name}: {why}"))
}

/// The tool `query` as the files beside the flows say, on the store in `data`: always open, held to the bounds every
/// installation has ([`tools::Limits::FIXED`]).
fn querying(beside: &flow::agents::Agents, data: &Path) -> Querying {
    Querying::new(tools::Limits::FIXED, beside.tools.get(QUERY), data, store::SCHEMA)
}

/// What fills `{store}` in the words of the tool `query`, which the line's system prompt holds: the schema's opening and
/// each table of the store with its columns' names, as the comments of its schema give them. It is made outside the
/// tools, which the loop holds as one trait object, so that the prompt, made from the same files, can be given it.
pub fn store(beside: &flow::agents::Agents) -> String {
    querying(beside, Path::new("")).store()
}

/// The acts, with their words and what their check holds to the owner's yes, the tools and the watch of main, on one
/// host they share, and the reference that holds main's head as the host last gave it.
fn on<H: Host>(
    host: H,
    project: &Project,
    data: &Path,
    tag: &str,
    given: (Words, Arc<Swap<acts::Protecting>>, Option<Arc<dyn service::Network>>),
    with: (Querying, tools::Said, Arc<Swap<tools::Locking>>),
    clock: Arc<dyn service::Clock>,
) -> (Arc<dyn Rounds>, Arc<dyn ToolsTrait>, Watches, String) {
    let (acts, tools, watch, main) = parts(host, project, data, tag, given, with, clock);
    (Arc::new(acts), Arc::new(tools), watch, main)
}

/// What [`on`] makes, as the types they are: the tools are given the lock of the project's repository that the acts
/// hold, so that a call of a tool that works there and an act never do at once.
fn parts<H: Host>(
    host: H,
    project: &Project,
    data: &Path,
    tag: &str,
    (words, protecting, look): (Words, Arc<Swap<acts::Protecting>>, Option<Arc<dyn service::Network>>),
    (query, said, lock): (Querying, tools::Said, Arc<Swap<tools::Locking>>),
    clock: Arc<dyn service::Clock>,
) -> (Acts<H>, Tools<Arc<H>>, Watches, String) {
    let main = host.kept_main();
    let host = Arc::new(host);
    let acts = Acts::new(
        host.clone(),
        project.clone(),
        data.to_path_buf(),
        tag.to_string(),
        words,
    )
    .declared_by(protecting);
    let acts = match look {
        Some(look) => acts.looking(look),
        None => acts,
    };
    let watch = (acts.watch(WATCH), acts.line_watch(WATCH, clock));
    // The commands of a request for the lock files are replaced as the declaration is read again; the lock of the
    // repository the acts hold, which they take as they make a checkout, stays.
    lock.set(tools::Locking {
        repository: acts.repository(),
        ..(*lock.get()).clone()
    });
    let tools = Tools::new(
        host,
        project.clone(),
        data.to_path_buf(),
        tag.to_string(),
        acts.repository(),
        query,
        said,
    )
    .declared_by(lock);
    (acts, tools, watch, main)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    // Every project on GitHub is given the one App made for the first, so that its installation's token is got once
    // for all of them and not once for each with `openssl` and `curl`: the second project's App is the first's, made
    // from no key, as the key is taken away between the two. Settings that name no App give none. A few microseconds.
    #[test]
    fn every_project_on_github_shares_the_one_app_the_first_made() {
        let dir = tempfile::tempdir().unwrap();
        let key = dir.path().join("app.pem");
        std::fs::write(&key, "a key").unwrap();
        let named = super::settings::GitHubApp {
            app_id: 1,
            installation_id: 2,
            private_key: key.clone(),
        };
        let clock: Arc<dyn service::Clock> = Arc::new(service::SystemClock);
        let mut made = None;
        let first = super::shared_app(&mut made, Some(&named), &clock)
            .unwrap()
            .expect("an App");
        std::fs::remove_file(&key).unwrap();
        let second = super::shared_app(&mut made, Some(&named), &clock)
            .unwrap()
            .expect("an App");
        assert!(
            Arc::ptr_eq(&first, &second),
            "the second project made an App of its own"
        );
        let mut none = None;
        assert!(super::shared_app(&mut none, None, &clock).unwrap().is_none());
        let refused = super::shared_app(&mut none, Some(&named), &clock).expect_err("no key");
        assert!(refused.starts_with("github_app.private_key: "), "{refused}");
    }

    // The accounts that may be added for each program are told by that program how a token is got, how long it lasts,
    // whether it has logins and whether it says the usage of an account, whichever program the engine runs: Claude's
    // tokens last a year and its usage is said; Codex has logins, no token that ends and a usage said only of a login.
    // Fails where the page would show an end date for a login, a usage the program does not say, or the words of the
    // program in use for another's.
    #[test]
    fn the_programs_an_account_may_be_added_for_say_how_a_token_lasts_whether_it_has_logins_and_whether_usage_is_said()
    {
        let data = tempfile::tempdir().unwrap();
        let claude: Arc<dyn program::Program> = Arc::new(claude::Claude);
        let codex: Arc<dyn program::Program> = Arc::new(codex::Codex);
        let named = [
            (claude.clone(), "claude".to_string()),
            (codex.clone(), "codex".to_string()),
        ];
        let programs = super::account_programs(data.path(), &named);
        let names: Vec<&str> = programs.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["claude", "codex"]);
        assert_eq!(programs[0].life_ms, Some(claude::account::LIFE_MS));
        assert!(programs[0].usage_by_token && programs[0].usage_by_login);
        assert_eq!(programs[0].login_command, None);
        assert_eq!(programs[0].adding, claude.adding("claude"));
        assert_eq!(programs[1].life_ms, None);
        // Codex's usage windows are a ChatGPT plan's, which only an account of a login has; an API key has none.
        assert!(!programs[1].usage_by_token && programs[1].usage_by_login);
        assert!(programs[1].login_command.is_some());
        assert_eq!(programs[1].adding, codex.adding("codex"));
        // The keychain makes the login directories of Codex's accounts whichever program the list names first.
        let keychain = super::login_keychain(&uuid::Uuid::nil(), data.path(), &named);
        keychain.prepare_login("plan", "codex").expect("codex has logins");
        assert!(keychain.prepare_login("plan", "claude").is_err(), "claude has none");
    }

    use crate::{account, settings};

    // What keeps the carriers from being made that is in files outside the flows is said without making anything: the
    // App's key only where a project or the copies are on GitHub, and the program's directory where it is there. Fails
    // where the key of an installation with no project on GitHub is asked for, where a missing key or a settings file
    // that gives the program a credential is not said, or where the data directory gains a file.
    #[test]
    fn the_files_outside_the_flows_that_keep_the_carriers_from_being_made_are_said_and_nothing_is_made() {
        let dir = tempfile::tempdir().expect("a directory");
        let programs = crate::Registry::new(vec![std::sync::Arc::new(claude::Claude)], "claude").expect("one program");
        let mut settings =
            crate::Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        let key = dir.path().join("app.pem");
        settings.github_app = Some(settings::GitHubApp {
            app_id: 1,
            installation_id: 2,
            private_key: key.clone(),
        });
        // No project is on GitHub: the key is not asked for.
        assert_eq!(super::unmade(&settings, &programs, dir.path()), Vec::<String>::new());
        let project = settings.projects.get_mut("example").expect("the sample's project");
        project.github = Some(settings::GitHub {
            repository: "owner/name".to_string(),
            remote: "origin".to_string(),
            start_minutes: 5,
            gh: "gh".to_string(),
            runners: vec!["github".to_string()],
        });
        let said = super::unmade(&settings, &programs, dir.path());
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("github_app.private_key: ") && said[0].contains("app.pem"),
            "{said:?}"
        );
        std::fs::write(&key, "key").unwrap();
        assert_eq!(super::unmade(&settings, &programs, dir.path()), Vec::<String>::new());
        // A settings file of the program's that gives it a key to run a command for is the program's fault to say.
        let profile = account::profile(dir.path());
        std::fs::create_dir(&profile).unwrap();
        std::fs::write(profile.join("settings.json"), r#"{"apiKeyHelper": "echo key"}"#).unwrap();
        let said = super::unmade(&settings, &programs, dir.path());
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("settings.json"), "{said:?}");
        let mut files: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        assert_eq!(files, ["app.pem", "profile"], "nothing was made in the directory");
    }

    #[test]
    fn what_a_request_that_cannot_be_read_is_told_is_what_the_repositorys_file_of_the_tool_says() {
        let beside = repo_flows::beside();
        let told = super::tools::Said::of(&beside)
            .expect("the file of run_tests says what it tells")
            .unreadable
            .expect("the file of run_tests says it");
        assert!(
            told.starts_with("Nothing was run: ") && told.contains("{error}"),
            "{told}"
        );
    }

    #[test]
    fn the_project_declares_its_two_workflows_how_it_merges_and_where_its_tests_are() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let beside = repo_flows::beside();
        let text = std::fs::read_to_string(root.join(flow::agents::DECLARATION)).expect("the declaration is read");
        let project = flow::agents::Declaration::read(&text, flow::agents::DECLARATION, &beside)
            .expect("the repository's own declaration is one");
        let ci = project.ci.expect("it declares its workflows");
        assert_eq!(
            (ci.fast.workflow.as_str(), ci.fast.too_long.as_str()),
            ("fast.yml", "25m")
        );
        let full = ci.full;
        assert_eq!(
            (full.workflows.as_slice(), full.too_long.as_str()),
            (&["ci.yml".to_string()][..], "2h")
        );
        let pull = project
            .pull_request
            .expect("it declares how its pull requests are merged");
        assert_eq!((pull.merge_method.as_str(), pull.delete_branch), ("squash", true));
        let tests = project.tests.expect("it declares its tests");
        assert!(!tests.paths.is_empty() && !tests.expected.is_empty());
    }

    // The test paths take in the Python tests of the CI scripts, the docs and the nightly groups, and the flow tests,
    // and no script beside them. Git is started because the matching must be git's pathspec semantics, the same the
    // engine's look at a tester's change uses (`tests_only::outside`): a matcher written here would drift from it.
    #[test]
    fn the_declared_test_paths_take_in_the_python_and_flow_tests_and_no_ci_script() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let beside = repo_flows::beside();
        let text = std::fs::read_to_string(root.join(flow::agents::DECLARATION)).expect("the declaration is read");
        let project = flow::agents::Declaration::read(&text, flow::agents::DECLARATION, &beside)
            .expect("the repository's own declaration is one");
        let paths = project.tests.expect("it declares its tests").paths;
        let names = |out: &[u8]| -> Vec<String> {
            out.split(|b| *b == 0)
                .filter(|name| !name.is_empty())
                .map(|name| String::from_utf8_lossy(name).into_owned())
                .collect()
        };
        let listed = |args: &[&str]| -> Vec<String> {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["ls-files", "-z", "--"])
                .args(args)
                .output()
                .expect("git lists the files");
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            names(&out.stdout)
        };
        let specs: Vec<&str> = paths.iter().map(String::as_str).collect();
        let taken = listed(&specs);
        let tracked = listed(&[]);
        let missed: Vec<&String> = tracked
            .iter()
            .filter(|file| file.ends_with("_test.py") || (file.starts_with("flow/") && file.contains("/tests/")))
            .filter(|file| !taken.contains(*file))
            .collect();
        assert!(missed.is_empty(), "the test paths leave out these tests: {missed:?}");
        let scripts: Vec<&String> = tracked
            .iter()
            .filter(|file| {
                file.ends_with(".py")
                    && (file.starts_with("ci/") || file.starts_with(".config/") || file.starts_with("docs/"))
                    && !file.ends_with("_test.py")
            })
            .filter(|file| taken.contains(*file))
            .collect();
        assert!(
            scripts.is_empty(),
            "the test paths take in these scripts, which are not tests: {scripts:?}"
        );
    }

    // The lock commands of a project are run as its own declaration, the files beside the flows and the installation's
    // settings give them: the declaration's `[environment]` and what every agent's program is given (`refused.toml`) are
    // in their environment, the names of the engine's variables the installation keeps for the agents are theirs to
    // keep, and the tools `on` makes for the project's host have them. The command here is the tools' own, asked as the
    // loop asks it, on the repository's own declaration with its commands put in place of its two.
    #[tokio::test]
    async fn the_lock_commands_run_with_the_variables_the_declaration_and_the_files_beside_the_flows_give() {
        use crate::git::tests::{Repo, TAG};
        use crate::host::fake::Fake;
        let work = store::WorkNumber(1);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let beside = repo_flows::beside();
        let text = std::fs::read_to_string(root.join(flow::agents::DECLARATION)).expect("the declaration is read");
        let mut declaration = flow::agents::Declaration::read(&text, flow::agents::DECLARATION, &beside)
            .expect("the repository's own declaration is one");
        declaration.lock = vec![flow::agents::Lock {
            command: "printenv RUSTUP_AUTO_INSTALL GIT_ALLOW_PROTOCOL > a.lock".to_string(),
            files: vec!["a.lock".to_string()],
        }];
        let programs = crate::Registry::new(vec![std::sync::Arc::new(claude::Claude)], "claude").expect("one program");
        let mut settings =
            crate::Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        settings.agents.env = vec!["WF_LOCK_TEST_KEPT".to_string()];
        let lock = crate::tools::Locking::of(&declaration, &beside, &settings);
        assert_eq!(lock.named, ["WF_LOCK_TEST_KEPT"]);
        let repo = Repo::new("true");
        crate::git::start(&repo.project, &repo.place(work), "main", "main")
            .await
            .unwrap();
        let protecting = crate::live::Swap::new(crate::acts::Protecting::default());
        let (_, answering, _, _) = super::on(
            Fake::new("main"),
            &repo.project,
            &repo.data,
            TAG,
            (beside.acts.clone(), protecting, None),
            (
                super::querying(&beside, &repo.data),
                crate::tools::Said::of(&beside).expect("the files say what the tools tell"),
                crate::live::Swap::new(lock),
            ),
            Arc::new(service::SystemClock),
        );
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let call = crate::tools::tests::lock_call(r#"{"lock": true}"#, false, false);
        answering.call(call, service::CallReply::new(work, decide::HaltId(2), to));
        let Some(service::Message::Happened {
            event: engine::Event::Done { result, .. },
            ..
        }) = came.recv().await
        else {
            panic!("the call is answered");
        };
        assert!(
            result.starts_with("The lock files are as the project's lock commands leave them"),
            "{result}"
        );
        let written =
            std::fs::read_to_string(repo.place(work).dir.join("a.lock")).expect("the commit reached the worktree");
        assert_eq!(
            written, "0\nnone\n",
            "the declaration's variable, then the one every agent has"
        );
    }

    #[test]
    fn the_local_host_is_told_its_own_words_for_run_tests_and_github_the_others() {
        let mut beside = repo_flows::beside();
        let github = beside.tools["run_tests"].words.clone();
        assert!(github.contains("the last commit of the work's branch"), "{github}");
        crate::projects::local_words(&mut beside);
        let local = &beside.tools["run_tests"].words;
        assert!(
            local.contains("on a checkout of `commit`") && local.contains("anything not committed is not run"),
            "{local}"
        );
        assert_ne!(local, &github);
    }
}
