//! The carriers as the settings make them, and as settings put in force while the engine runs make them again.
//!
//! [`Carrying::start`] makes the carriers of the settings the engine begins with. [`Carrying::prepare`] makes of
//! another settings what a change of them needs, without changing anything the engine runs on: the declaration of a
//! project the settings now name, or whose repository they change, read from its main and judged, and the hosts, the
//! acts and the tools made of it; the checks of the outside; and what each project that goes on is judged by again, so
//! that settings with which a project's declaration cannot be used are found before any is put in force. Nothing in
//! the engine, the data directory or a repository has changed when it gives a fault. [`Prepared::commit`] puts it in
//! force and cannot fail: each carrier takes what it is given from its next use on, and the uses under way go on with
//! what they took as they began. The cells they are put in are the carriers' own, so that what holds state, as a host's
//! lock of its repository and the rounds under way, is not made again.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use flow::Compiled;
use service::{AccountProgram, Carriers, Clock, Levels, Network, Rounds, Settled, Swap, Tokens, Tools as ToolsTrait};
use uuid::Uuid;

use crate::acts::Words;
use crate::agents::{self, Agents, Of};
use crate::host::github::{App, AppNamed, Gh, Machines, Tune};
use crate::host::{self, GitHub};
use crate::keychain::Keychain;
use crate::outside;
use crate::projects::{self, ByProject, DeclarationText, Declared, ProjectTools, Table};
use crate::refresh::{self, Refresh, Shown};
use crate::settings::{Programs, Project, Settings, Shared};
use crate::tools::{self, Querying};
use crate::{Carried, ProjectWatch, account, session};

/// What one carried project is made of that settings put in force replace in place.
struct Live {
    /// The project as its carriers hold it: its cells are theirs.
    project: Project,
    host: LiveHost,
    refresh: Arc<Refresh>,
}

/// The project's host, with what it takes of the settings.
enum LiveHost {
    /// The local repository: the variables of the engine's environment its check command is given.
    Local(Arc<Swap<Vec<String>>>),
    /// GitHub.
    GitHub(Arc<GitHub<Gh>>),
}

/// What the carriers hold that settings put in force replace, apart from what is the same for every use.
struct State {
    /// The settings in force.
    settings: Settings,
    /// The engine's GitHub App, once a project on GitHub has made it, which every project on GitHub shares.
    github_app: Option<Arc<App>>,
    /// The look at the network to GitHub, one for every project on it.
    host_look: Option<Arc<dyn Network>>,
    /// Each project the carriers carry, by its name: those held for their declaration are not among them.
    projects: BTreeMap<String, Live>,
}

/// What the carriers are made with and are the same however the settings change.
struct Fixed {
    programs: Programs,
    data: PathBuf,
    installation: Uuid,
    tokens: Arc<dyn Tokens>,
    /// The login keychain where it keeps the accounts' tokens, which a program the settings come to give a table of is
    /// given the login directories of; none where the tokens are kept by what a test gives.
    keychain: Option<Arc<Keychain>>,
    clock: Arc<dyn Clock>,
    /// What is written beside the flows, as it is for every project.
    beside: flow::agents::Agents,
    words: Words,
    flows: Vec<Compiled>,
    tag: String,
    query: Querying,
    machines: Arc<Machines>,
    shown: Arc<Shown>,
    agents: Arc<Agents>,
    acts: Arc<Swap<Table<dyn Rounds>>>,
    tools: Arc<Swap<Table<dyn ToolsTrait>>>,
    outside: Arc<outside::Checks>,
    account_programs: Arc<Swap<Vec<AccountProgram>>>,
}

/// The carriers, which settings put in force while the engine runs replace what they take in place.
pub struct Carrying {
    fixed: Fixed,
    state: Mutex<State>,
}

/// A project made of a declaration, to be put in force.
struct Built {
    name: String,
    rounds: Arc<dyn Rounds>,
    answers: Arc<dyn ToolsTrait>,
    of: Of,
    watch: ProjectWatch,
    live: Live,
    text: DeclarationText,
    /// What is done once the project is carried: the machines its workflows may run on are told it runs there.
    activate: Box<dyn FnOnce() + Send>,
}

/// A project that goes on, with what it takes of the settings now.
struct Kept {
    name: String,
    project: Project,
    tune: Option<Tune>,
}

/// What settings put in force change in the carriers, made and not yet put in force ([`Carrying::prepare`]).
pub struct Prepared {
    settings: Settings,
    app: Option<(Arc<App>, Option<AppNamed>)>,
    host_look: Option<Arc<dyn Network>>,
    engine_only: Vec<String>,
    built: Vec<Built>,
    held: Vec<(String, String)>,
    kept: Vec<Kept>,
    removed: BTreeSet<String>,
    checks: BTreeMap<String, outside::Check>,
    account_programs: Vec<AccountProgram>,
    readings: Vec<store::DeclarationReading>,
    levels: Levels,
}

/// What putting settings in force changed among the projects: what the engine runs a watch for.
pub struct Changed {
    /// The projects the carriers now carry that they did not, with the watches of each.
    pub added: Vec<ProjectWatch>,
    /// The projects the carriers no longer carry, whose watches are to end.
    pub removed: Vec<String>,
    /// What the engine read of the declarations it began to care for, for the loop to keep.
    pub readings: Vec<store::DeclarationReading>,
}

impl Carrying {
    /// The carriers of these settings and what they are to be given to watch, as [`crate::carry`] says.
    pub(crate) fn start(
        settings: Settings,
        registered: program::Registry,
        data: &std::path::Path,
        beside: flow::agents::Agents,
        flows: &[Compiled],
        tokens: Option<Arc<dyn Tokens>>,
    ) -> Result<Carried, String> {
        let programs = Programs::new(registered);
        let words = beside.acts.clone();
        // The worktrees are given to git by their path, which git would read against the repository's directory were it
        // relative.
        let data = std::path::absolute(data).map_err(|e| format!("{}: {e}", data.display()))?;
        let installation = session::installation(&data)?;
        // No tokens given means the login keychain, which the doc says.
        let (tokens, keychain) = match tokens {
            Some(tokens) => (tokens, None),
            None => {
                let keychain = crate::login_keychain(
                    &installation,
                    &data,
                    &crate::named_programs(&settings, programs.registered()),
                );
                let tokens: Arc<dyn Tokens> = keychain.clone();
                (tokens, Some(keychain))
            }
        };
        let profile = account::profile(&data);
        std::fs::create_dir_all(&profile).map_err(|e| format!("{}: {e}", profile.display()))?;
        // The home the program is given in place of the owner's, empty (decision agents-have-a-home-of-their-own).
        let home = account::home(&data);
        std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
        // The hook that ends the agents' commits with the item and the work, which each round's git is given.
        crate::commit_lines::install(&data)?;
        // The program reads its own settings there with every command: one that gives it a credential of no account's, or
        // names a permission mode it would ignore, keeps the engine from starting (decision
        // the-programs-directory-is-the-engines).
        let faults = crate::directory_faults(&settings, programs.registered(), &profile);
        if !faults.is_empty() {
            return Err(faults.join("; "));
        }
        // Before any program runs, what a program's own record would put into a session is taken out of it. What cannot
        // be taken out is said and stops nothing: it is no reason to hold every work.
        for program in settings.programs(programs.registered()) {
            if let Err(why) = program.prepare_directory(&profile) {
                engine_log::say!(
                    "what the agents' program {} puts into its sessions by itself stays: {why}",
                    program.name()
                );
            }
        }
        let clock: Arc<dyn Clock> = Arc::new(service::SystemClock);
        // The machines the projects' measurements run on, whose turns every project's host on GitHub shares.
        let machines = Arc::new(Machines::new(clock.clone()).engine_only(settings.machines.engine_only.clone()));
        let (declared, faults, readings) =
            projects::declared_with_readings(&settings, programs.registered(), &beside, flows);
        if !faults.is_empty() {
            return Err(faults.join("; "));
        }
        // What the page shows of each project's declaration, which a refresh of a project's declaration replaces.
        let shown = Shown::of(projects::Declarations::new());
        // Made with no project: each is put in force with the projects below, as a change of the settings puts them in.
        let agents = Arc::new(Agents::new(
            settings.clone(),
            programs.clone(),
            data.clone(),
            installation,
            BTreeMap::new(),
            tokens.clone(),
        ));
        let fixed = Fixed {
            tag: crate::git::tag(&installation),
            query: crate::querying(&beside, &data),
            words,
            flows: flows.to_vec(),
            outside: Arc::new(outside::Checks::new(&beside.cost.check.no_account, BTreeMap::new())),
            beside,
            programs,
            data,
            installation,
            tokens,
            keychain,
            clock,
            machines,
            shown: shown.clone(),
            agents,
            acts: Swap::new(BTreeMap::new()),
            tools: Swap::new(BTreeMap::new()),
            account_programs: Swap::new(Vec::new()),
        };
        let mut state = State {
            settings: settings.clone(),
            github_app: None,
            host_look: None,
            projects: BTreeMap::new(),
        };
        let (mut acts, mut tools, mut watches, mut of) =
            (BTreeMap::new(), BTreeMap::new(), Vec::new(), BTreeMap::new());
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
            let built = build(
                &fixed,
                &settings,
                (&mut state.github_app, &mut state.host_look),
                &name,
                declared,
            )?;
            (built.activate)();
            shown.show(&name, Ok(built.text));
            acts.insert(name.clone(), Ok(built.rounds));
            tools.insert(name.clone(), Ok(built.answers));
            of.insert(name.clone(), Ok(built.of));
            watches.push(built.watch);
            state.projects.insert(name, built.live);
        }
        // A check of the outside is the check of the program an account was added for: one for each program the settings
        // name a table of.
        fixed.outside.replace(checks_of(&settings, &fixed)?);
        fixed
            .account_programs
            .set(account_programs_of(&settings, &fixed.programs, &fixed.data));
        fixed.agents.put_in_force(settings.clone(), of, &BTreeSet::new());
        fixed.acts.set(acts);
        fixed.tools.set(tools);
        let slots = settings.slots();
        let children = Some(settings.items.children());
        let root_level = Some(settings.items.root_level.clone());
        let engine_project = settings.engine.project.clone();
        let run_pages = settings.run_pages();
        let carriers = Carriers {
            slots,
            engine_project,
            children,
            root_level,
            run_pages,
            agents: fixed.agents.clone(),
            acts: Arc::new(ByProject {
                of: fixed.acts.clone(),
                said: fixed.beside.installation.no_project.clone(),
                withdrawn: fixed.beside.halts.withdrawn.clone(),
            }),
            tools: Arc::new(ProjectTools {
                projects: ByProject {
                    of: fixed.tools.clone(),
                    said: fixed.beside.installation.no_project.clone(),
                    withdrawn: fixed.beside.halts.withdrawn.clone(),
                },
                machines: fixed.machines.clone(),
            }),
            outside: fixed.outside.clone(),
            host: state.host_look.clone(),
            tokens: fixed.tokens.clone(),
            account_programs: fixed.account_programs.clone(),
            halts: fixed.beside.halts.clone(),
            fork_tool: fixed.beside.tools.get(driver::timed::FORK).cloned(),
            conversation_tool: fixed.beside.tools.get(driver::entries::CONVERSATION).cloned(),
            item_text_tool: fixed.beside.tools.get(service::item_text::NAME).cloned(),
            views: None,
            acting: None,
        };
        Ok(Carried {
            carriers,
            watches,
            shown,
            readings,
            carrying: Arc::new(Carrying {
                fixed,
                state: Mutex::new(state),
            }),
        })
    }

    /// Only a running engine starts the samplers. Preparing settings starts none.
    pub fn monitor_builders(&self) -> Arc<service::machine::Monitor> {
        let machines = &self.fixed.machines;
        machines
            .sampling
            .get_or_init(Default::default)
            .configure(&self.state().settings, &machines.monitor);
        machines.monitor.clone()
    }

    /// The settings the carriers go on with.
    pub fn settings(&self) -> Settings {
        self.state().settings.clone()
    }

    /// The project as the rounds of its works take it now, which putting settings in force replaces; none where it is not
    /// carried. A window for the tests of what putting settings in force reaches, which other crates make.
    #[doc(hidden)]
    pub fn project_of_rounds(&self, name: &str) -> Option<Arc<Project>> {
        self.fixed.agents.project_of_rounds(name)
    }

    /// The variables of the engine's environment that the check command of a project in its local repository is given
    /// beside those always given; none where the project is not carried or is on GitHub. A window for the same tests.
    #[doc(hidden)]
    pub fn local_environment_of(&self, name: &str) -> Option<Vec<String>> {
        match &self.state().projects.get(name)?.host {
            LiveHost::Local(env) => Some(env.get().to_vec()),
            LiveHost::GitHub(_) => None,
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        // default: a lock poisoned by a panicking thread holds whole settings, as they are replaced in one step.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Why the declaration of each project the carriers go on with, as it stands now, cannot be used with these settings,
    /// each said with the project's key; and what is wrong with the flows' texts with them. Nothing is read from a
    /// repository and no program is started: the declarations are those the carriers hold, judged by the new settings
    /// alone ([`projects::judge_by_settings`]).
    pub fn unusable_under(&self, new: &Settings) -> Vec<String> {
        let state = self.state();
        self.unusable_in(&state, new)
    }

    fn unusable_in(&self, state: &State, new: &Settings) -> Vec<String> {
        let fixed = &self.fixed;
        let shown = fixed.shown.now();
        let mut found = Vec::new();
        let mut of_flow: Vec<String> = Vec::new();
        for (name, project) in &new.projects {
            let same = (state.settings.projects.get(name)).is_some_and(|running| same_repository(running, project));
            if !same || !state.projects.contains_key(name) {
                continue;
            }
            // default: a declaration that is not the one read is said in `found`, which refuses the settings, and the
            // projects after it are judged all the same.
            let Some(Ok(text)) = shown.get(name) else {
                found.push(format!(
                    "projects.{name}: its declaration is not the one the engine goes on with"
                ));
                continue;
            };
            let judged = projects::judge_by_settings(
                new,
                fixed.programs.registered(),
                &fixed.beside,
                &fixed.flows,
                project,
                &text.text,
                &text.at,
            );
            for fault in judged.of_flow {
                if !of_flow.contains(&fault) {
                    of_flow.push(fault);
                }
            }
            if let Err(why) = judged.result {
                found.push(format!(
                    "projects.{name}: the declaration the engine goes on with, {}, cannot be used with these settings: \
                     {why}",
                    text.at
                ));
            }
        }
        found.extend(of_flow);
        found
    }

    /// Makes what these settings need of the carriers, changing nothing the engine runs on; or why they cannot be put in
    /// force, in words: the settings as a whole, the App's key, the declaration of a project that goes on found unusable
    /// with them, or a host that cannot be made. A project the settings now name, and one whose repository, main branch
    /// or repository on GitHub they change, has its declaration read from its main, once, and its host and its acts made
    /// ([`projects::declared_one`]); the other projects are read no more. One whose declaration cannot be used is held,
    /// as at the start.
    pub fn prepare(&self, new: Settings) -> Result<Prepared, String> {
        let fixed = &self.fixed;
        let state = self.state();
        let registered = fixed.programs.registered();
        let levels = new.levels()?;
        let mut faults = projects::shared_repositories(&new);
        faults.extend(crate::unmade(&new, registered, &fixed.data));
        if !faults.is_empty() {
            return Err(faults.join("; "));
        }
        // The App: the one the engine made, named again; or one made, where no project of the settings it began with was
        // on GitHub.
        let app_named = (new.github_app.as_ref()).map(App::named).transpose()?;
        let mut github_app = state.github_app.clone();
        if github_app.is_none()
            && let Some(named) = &new.github_app
            && (new.projects.values().any(|project| project.github.is_some()) || new.backup.is_some())
        {
            github_app = Some(Arc::new(App::new(named, fixed.clock.clone())?));
        }
        let unusable = self.unusable_in(&state, &new);
        if !unusable.is_empty() {
            return Err(unusable.join("; "));
        }
        let mut host_look = state.host_look.clone();
        let mut built = Vec::new();
        let mut held = Vec::new();
        let mut kept = Vec::new();
        let mut readings = Vec::new();
        let mut of_flow: Vec<String> = Vec::new();
        let mut removed: BTreeSet<String> = (state.settings.projects.keys())
            .filter(|name| !new.projects.contains_key(*name))
            .cloned()
            .collect();
        for (name, project) in &new.projects {
            let running = state.settings.projects.get(name);
            let carried = state.projects.get(name);
            let same = running.is_some_and(|running| same_repository(running, project));
            // A project the engine holds for its declaration stays held until the engine starts again.
            // A change of its repository, main branch or GitHub repository makes another project, read
            // from its own main. Nothing else reads its declaration again as the settings change.
            if same && carried.is_none() {
                continue;
            }
            if same && let Some(live) = carried {
                let tune = match (&project.github, &live.host) {
                    (Some(github), LiveHost::GitHub(_)) => {
                        let app = match (&github_app, &new.github_app) {
                            (Some(app), Some(named)) => Some((app.clone(), named.app_id)),
                            _ => None,
                        };
                        Some(Tune::of(github, app).map_err(|why| format!("projects.{name}: {why}"))?)
                    }
                    _ => None,
                };
                kept.push(Kept {
                    name: name.clone(),
                    project: project.clone(),
                    tune,
                });
                continue;
            }
            // A project the settings name that the carriers do not carry, or whose repository, main branch or repository on
            // GitHub is another: it is begun to be cared for, which is to read its declaration from its main.
            if running.is_some() {
                removed.insert(name.clone());
            }
            let one = projects::declared_one(&new, registered, &fixed.beside, &fixed.flows, name, project);
            for fault in one.of_flow {
                if !of_flow.contains(&fault) {
                    of_flow.push(fault);
                }
            }
            readings.push(one.reading);
            match one.result {
                Err(why) => held.push((name.clone(), why)),
                Ok(declared) => {
                    let shared = (&mut github_app, &mut host_look);
                    built.push(build(fixed, &new, shared, name, declared)?);
                }
            }
        }
        if !of_flow.is_empty() {
            return Err(of_flow.join("; "));
        }
        let checks = checks_of(&new, fixed)?;
        Ok(Prepared {
            app: github_app.map(|app| (app, app_named)),
            host_look,
            engine_only: new.machines.engine_only.clone(),
            account_programs: account_programs_of(&new, &fixed.programs, &fixed.data),
            settings: new,
            built,
            held,
            kept,
            removed,
            checks,
            readings,
            levels,
        })
    }

    /// Puts what was prepared in force, as the loop's step does, and says what the loop holds of the settings and what
    /// changed among the projects.
    pub fn commit(&self, prepared: Prepared) -> (Settled, Changed) {
        let fixed = &self.fixed;
        let mut state = self.state();
        let Prepared {
            settings,
            app,
            host_look,
            engine_only,
            built,
            held,
            kept,
            removed,
            checks,
            account_programs,
            readings,
            levels,
        } = prepared;
        if let Some((app, named)) = &app {
            if let Some(named) = named {
                app.name(named.clone());
            }
            state.github_app = Some(app.clone());
        }
        state.host_look = host_look;
        fixed.machines.set_engine_only(engine_only);
        if let Some(sampling) = fixed.machines.sampling.get() {
            sampling.configure(&settings, &fixed.machines.monitor);
        }
        // What each project that goes on takes of the settings.
        for keeping in kept {
            let Some(live) = state.projects.get_mut(&keeping.name) else {
                continue;
            };
            live.project.identity.set(settings.commits.clone());
            live.project.allowed.set(keeping.project.allowed_config.clone());
            match &live.host {
                LiveHost::Local(env) => env.set(settings.agents.env.clone()),
                LiveHost::GitHub(host) => {
                    if let Some(tune) = keeping.tune {
                        host.tune(tune);
                    }
                }
            }
            live.refresh.settle(&settings, &keeping.project);
        }
        for name in &removed {
            state.projects.remove(name);
            fixed.shown.forget(name);
        }
        let mut acts = (*fixed.acts.get()).clone();
        let mut tools = (*fixed.tools.get()).clone();
        let mut of = BTreeMap::new();
        for name in &removed {
            acts.remove(name);
            tools.remove(name);
        }
        let mut added = Vec::new();
        for one in built {
            (one.activate)();
            fixed.shown.show(&one.name, Ok(one.text));
            acts.insert(one.name.clone(), Ok(one.rounds));
            tools.insert(one.name.clone(), Ok(one.answers));
            of.insert(one.name.clone(), Ok(one.of));
            added.push(one.watch);
            state.projects.insert(one.name, one.live);
        }
        for (name, why) in held {
            fixed.shown.show(&name, Err(why.clone()));
            acts.insert(name.clone(), Err(why.clone()));
            tools.insert(name.clone(), Err(why.clone()));
            of.insert(name, Err(why));
        }
        fixed.agents.put_in_force(settings.clone(), of, &removed);
        fixed.acts.set(acts);
        fixed.tools.set(tools);
        fixed.outside.replace(checks);
        if let Some(keychain) = &fixed.keychain {
            let named = crate::named_programs(&settings, fixed.programs.registered());
            crate::add_logins(keychain, &fixed.data, &named);
        }
        fixed.account_programs.set(account_programs);
        let settled = Settled {
            policy: fixed.agents.policy(),
            slots: settings.slots(),
            children: Some(settings.items.children()),
            root_level: Some(settings.items.root_level.clone()),
            run_pages: settings.run_pages(),
            engine_project: settings.engine.project.clone(),
            host: state.host_look.clone(),
            levels,
        };
        state.settings = settings;
        (
            settled,
            Changed {
                added,
                removed: removed.into_iter().collect(),
                readings,
            },
        )
    }
}

impl Prepared {
    /// The settings that were prepared.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The projects that were made and the projects held, by their names, for a test of what a change of the settings
    /// does among them.
    pub fn projects(&self) -> (Vec<String>, Vec<String>) {
        (
            self.built.iter().map(|one| one.name.clone()).collect(),
            self.held.iter().map(|(name, _)| name.clone()).collect(),
        )
    }
}

/// Whether the two give a project the same repository, main branch and repository on GitHub: what the host of a project
/// is made for, which none of the projects' acts and tools is made again for. The clone's name for the repository on
/// GitHub is not one of them: the host takes it in place ([`Tune`]).
fn same_repository(a: &Project, b: &Project) -> bool {
    let github = |project: &Project| (project.github.as_ref()).map(|github| github.repository.clone());
    a.repo == b.repo && a.main == b.main && github(a) == github(b)
}

/// The check of the outside of each program the settings name a table of.
fn checks_of(settings: &Settings, fixed: &Fixed) -> Result<BTreeMap<String, outside::Check>, String> {
    let mut checks = BTreeMap::new();
    for named in settings.programs(fixed.programs.registered()) {
        checks.insert(
            named.name().to_string(),
            outside::Check::of(
                settings,
                &fixed.beside,
                fixed.tokens.clone(),
                &fixed.data,
                named.clone(),
            )?,
        );
    }
    Ok(checks)
}

/// What each program an account may be added for says of its accounts.
fn account_programs_of(settings: &Settings, programs: &Programs, data: &std::path::Path) -> Vec<AccountProgram> {
    crate::account_programs(data, &crate::named_programs(settings, programs.registered()))
}

/// The carriers of one project that carries its own, made of its declaration. Nothing outside it is changed but what a
/// project on GitHub shares: the App and the look at the network are made where none is yet, and are handed back.
fn build(
    fixed: &Fixed,
    settings: &Settings,
    (github_app, host_look): (&mut Option<Arc<App>>, &mut Option<Arc<dyn Network>>),
    name: &str,
    declared: Declared,
) -> Result<Built, String> {
    let text = declared.text.clone();
    let declaration = declared.declaration;
    let mut project = declared.settings;
    project.commits = fixed.beside.commits.clone();
    project.identity = Shared::new(settings.commits.clone());
    project.allowed = Shared::new(project.allowed_config.clone());
    let beside = declared.beside;
    let tool = beside.tools.get(tools::RUN_TESTS).cloned();
    let said = tools::Said::of(&beside).map_err(|why| format!("projects.{name}: {why}"))?;
    // What the carriers of the project take of its declaration, each in a cell a refresh of the declaration replaces.
    // The check before the merge holds a change to what the project protects until the owner lets it merge.
    let of_cell = Swap::new(agents::OfDeclaration::of(settings, &beside, declaration.clone()));
    let protecting = Swap::new(crate::acts::Protecting {
        paths: declaration.protected.paths.clone(),
        temporary: declaration.protected.temporary.clone(),
        texts: crate::sent_texts::Texts::of(&declaration.protected, &beside.asks),
        words: Some(beside.asks.protected.clone()),
        hold: Some(beside.asks.hold.clone()),
        completion_hold: beside.asks.completion_hold.clone(),
        tree: declaration.tree.clone(),
        judging: None,
        expected: declaration.expected().to_vec(),
        tests: crate::tests_only::paths(&declaration).to_vec(),
    });
    let lock = Swap::new(tools::Locking::of(&declaration, &beside, settings));
    // Kept by every later reading of the declaration, so that the carrier and the lock step share them.
    let turns = lock.get().turns.clone();
    let clock = fixed.clock.clone();
    let words = fixed.words.clone();
    let query = fixed.query.clone();
    let data = &fixed.data;
    let project_cell = Swap::new(project.clone());
    let (rounds, answers, watch, main, repository, nightly, host_cells, swapped, live_host, activate) =
        match &project.github {
            None => {
                let check = (declaration.local.as_ref())
                    .map(|local| local.check.clone())
                    .ok_or_else(|| format!("projects.{name}: {} has no [local] check", flow::agents::DECLARATION))?;
                let check = Swap::new(check);
                let env = Swap::new(settings.agents.env.clone());
                let host = host::Local::new(project.clone(), check.get().to_string())
                    .checking(check.clone())
                    .giving(env.clone())
                    .saying(tool.as_ref());
                let (rounds, answers, watch, main, repository) = crate::on(
                    host,
                    &project,
                    data,
                    &fixed.tag,
                    (words.clone(), protecting.clone(), None),
                    (query, said, lock.clone()),
                    clock.clone(),
                );
                let swapped: Box<dyn Fn() + Send + Sync> = Box::new(|| {});
                let activate: Box<dyn FnOnce() + Send> = Box::new(|| {});
                (
                    rounds,
                    answers,
                    watch,
                    main,
                    repository,
                    None,
                    refresh::HostCells::Local(check),
                    swapped,
                    LiveHost::Local(env),
                    activate,
                )
            }
            Some(github) => {
                let gh_dir = data.join("gh");
                let ids = (fixed.installation, fixed.machines.clone());
                let app = crate::shared_app(github_app, settings.github_app.as_ref(), &clock)
                    .map_err(|why| format!("projects.{name}: {why}"))?;
                let at = (&project, &declaration, &beside);
                let host = crate::github_host(name, (github, app), at, &words.check, (data, &gh_dir), ids)?;
                // The reading the host goes on with, which a refusal that comes of the declaration says.
                let given = host.given_cell();
                let mut first = (*given.get()).clone();
                first.read = Some(host::github::Read {
                    commit: text.commit.clone(),
                    at: (clock.now())
                        .map(|time| engine_log::utc(time.0))
                        // default: a clock that cannot tell the time at the start says so in the reading's words.
                        .unwrap_or_else(|why| format!("a time the clock could not tell ({why})")),
                    behind: None,
                });
                given.set(first);
                let host = Arc::new(host);
                // The machines a new declaration names are told of this project as it is read.
                let swapped = GitHub::resharing(&host);
                let look = (host_look
                    .get_or_insert_with(|| Arc::new(crate::failure::LookAt(host::github::LOOK.to_string()))))
                .clone();
                let nightly = GitHub::nightly(&host, name, clock.clone(), host::github::NIGHTLY_EVERY);
                let (rounds, answers, watch, main, repository) = crate::on(
                    host.clone(),
                    &project,
                    data,
                    &fixed.tag,
                    (words.clone(), protecting.clone(), Some(look)),
                    (query, said, lock.clone()),
                    clock.clone(),
                );
                let shared = host.clone();
                let activate: Box<dyn FnOnce() + Send> = Box::new(move || GitHub::activate(&shared));
                (
                    rounds,
                    answers,
                    watch,
                    main,
                    repository,
                    Some(nightly),
                    refresh::HostCells::GitHub(given),
                    swapped,
                    LiveHost::GitHub(host),
                    activate,
                )
            }
        };
    let cells = refresh::Cells {
        of: of_cell.clone(),
        project: project_cell.clone(),
        protecting,
        locking: lock,
        host: host_cells,
    };
    let refreshing = Refresh::new(
        name,
        (settings, fixed.programs.registered(), &fixed.beside, &fixed.flows),
        &settings.projects[name],
        cells,
        (fixed.shown.clone(), clock),
        swapped,
        (&text.commit, Some(text.text.clone()), true),
    );
    let (watch, line) = watch;
    Ok(Built {
        name: name.to_string(),
        rounds,
        answers,
        of: Of::following(project_cell, beside, of_cell, main, repository).taking_turns(turns),
        watch: ProjectWatch {
            project: name.to_string(),
            main: project.main.clone(),
            watch,
            line,
            nightly,
            refresh: refreshing.clone(),
        },
        live: Live {
            project,
            host: live_host,
            refresh: refreshing,
        },
        text,
        activate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The host of a project is made again only where its repository, main branch or repository on GitHub is another; the
    // clone's name for the repository on GitHub, and every other key of its table, is taken in place. Fails where a
    // rename of the clone's remote makes a new host, or where another repository on GitHub does not.
    #[test]
    fn a_host_is_made_again_only_for_another_repository_main_branch_or_repository_on_github() {
        let programs = program::Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program");
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        let mut project = (settings.projects.values().next().expect("a project")).clone();
        project.github = Some(crate::settings::GitHub {
            repository: "owner/name".to_string(),
            remote: "origin".to_string(),
            direct: None,
            start_minutes: 10,
            gh: "gh".to_string(),
            runners: vec!["github".to_string()],
        });
        assert!(same_repository(&project, &project.clone()));
        let mut changed = project.clone();
        changed.slots = changed.slots.map(|slots| slots + 1);
        assert!(same_repository(&project, &changed), "slots are taken in place");
        let mut renamed = project.clone();
        renamed.github.as_mut().expect("github").remote = "upstream".to_string();
        assert!(
            same_repository(&project, &renamed),
            "the clone's name is taken in place"
        );
        let mut elsewhere = project.clone();
        elsewhere.github.as_mut().expect("github").repository = "owner/other".to_string();
        assert!(!same_repository(&project, &elsewhere));
        let mut moved = project.clone();
        moved.main = "another".to_string();
        assert!(!same_repository(&project, &moved));
        let mut local = project.clone();
        local.github = None;
        assert!(!same_repository(&project, &local));
    }
}
