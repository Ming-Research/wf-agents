//! The projects of the installation, as the carriers carry their works out. An item belongs to one project, whose
//! repository its works run in: each project has its own settings, its own host, and its own declaration,
//! `wf-agents.toml` at the root of its repository, on its main as its host last gave it ([`flow::agents::DECLARATION`]):
//! its design tree, its files, its settings, its tests, its workflows, its heavy commands, the command that
//! checks it where its repository is the host, and how its pull requests are merged where GitHub is. What is beside the
//! flows is the same for every project, and read once, what every agent is refused whatever its project
//! (`agents/refused.toml`) among it.
//!
//! The acts and the tools of each project are its own, on its host; what the loop gives them reaches the project of the
//! work's item ([`ByProject`]). A project whose declaration cannot be used is held, and says why: nothing of its works
//! is carried out, each round of them fails with the reason, which pauses the work with it, and the other projects go
//! on. The declaration is read as the engine starts, so that a held project is carried again by a start after it is
//! mended. A running project is read again as the project's main moves ([`crate::refresh`]): a newer one the engine
//! cannot use holds nothing, and the project goes on with the last it could use. A work whose item has no project these
//! settings name has its round fail, saying so, and its call answered in the words beside the flows: nothing of it is
//! carried out in a repository that is not its own. A work whose item has no project at all, as one added before items
//! had projects, made nothing in any repository the engine knows of now, and is let go of as it ends.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use flow::Compiled;
use flow::agents::{Declaration, NoProject, fill};
use futures_util::future::{join_all, try_join_all};
use service::{
    CallReply, Changes, Diff, MeasureCancel, OfWork, OpenPull, PullMergedSaid, PullUnasked, RecoveryCall,
    RecoveryReply, Release, ReleaseReply, Round, RoundReply, Rounds, Seen, Swap, ToolCall, Tools,
};
use store::{Item, Recovery, RecoveryTarget, WorkNumber};
use work::Spent;

use crate::host::github::Machines;
use crate::programs::Git;
use crate::settings::{Project, Settings};
use crate::tools;

/// A project as the carriers carry its works out.
#[derive(Clone, Debug)]
pub struct Declared {
    /// Its settings.
    pub settings: Project,
    /// What it declares.
    pub declaration: Declaration,
    /// Its declaration as it was read, which the owner's page shows.
    pub text: DeclarationText,
    /// What is written beside the flows, with, where its host is its local repository, the words of `run_tests` for
    /// that host.
    pub beside: flow::agents::Agents,
}

/// A project's declaration as the engine read it: where, as `<main>:wf-agents.toml`, the commit of main that is whole, and
/// its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationText {
    pub at: String,
    pub commit: String,
    pub text: String,
}

/// What the engine holds of each project's declaration, by the project's name: the declaration as it read it, or why
/// the project is held.
pub type Declarations = BTreeMap<String, Result<DeclarationText, String>>;

/// Each project the settings name, by its name, with its declaration, or with why it is held; and every fault that
/// keeps the engine from starting, each said with the projects' keys: two projects that name one repository, whose
/// main, branches and merges they would share, and what is wrong with the flows' texts whoever's declaration they are
/// read with.
///
/// A project is held, with every reason at once, where its own declaration is the cause: one that cannot be read from
/// its project's main (a time limit of its workflows that is no time among it), or lacks what its host needs
/// ([`needs_of_its_host`]), or does not protect itself, a heavy command of it that names nothing or holds a `*`
/// or a parenthesis ([`crate::permissions::heavy_faults`]), a variable it names for the agents' command line that the
/// engine, the installation or any program the settings name, of those registered (`programs`), owns
/// ([`crate::cli::environment_faults`]), a fast workflow that is given less
/// time than the CI is given to start, a setting the flows' texts name that it lacks, no paths of its tests where a
/// line changes only them, and a file it names that main does not hold ([`crate::system::project_files`]).
pub fn declared(
    settings: &Settings,
    programs: &program::Registry,
    beside: &flow::agents::Agents,
    flows: &[Compiled],
) -> (BTreeMap<String, Result<Declared, String>>, Vec<String>) {
    let (declared, faults, _) = declared_with_readings(settings, programs, beside, flows);
    (declared, faults)
}

/// Each project the settings name, by its name, with its declaration, or with why it is held.
type Projects = BTreeMap<String, Result<Declared, String>>;

/// What [`declared`] gives, with the reading the engine makes of each project's declaration as it starts, in the order
/// of the project's names, which the loop keeps.
pub(crate) fn declared_with_readings(
    settings: &Settings,
    programs: &program::Registry,
    beside: &flow::agents::Agents,
    flows: &[Compiled],
) -> (Projects, Vec<String>, Vec<store::DeclarationReading>) {
    let mut faults = shared_repositories(settings);
    let mut readings = Vec::new();
    let mut declared = BTreeMap::new();
    let mut of_flow: Vec<String> = Vec::new();
    for (name, project) in &settings.projects {
        let one = declared_one(settings, programs, beside, flows, name, project);
        for fault in one.of_flow {
            if !of_flow.contains(&fault) {
                of_flow.push(fault);
            }
        }
        readings.push(one.reading);
        declared.insert(name.clone(), one.result);
    }
    faults.extend(of_flow);
    (declared, faults, readings)
}

/// What names one repository twice, each said with the projects' keys: two projects that name one repository, whose main,
/// branches and merges they would share.
pub(crate) fn shared_repositories(settings: &Settings) -> Vec<String> {
    let mut faults = Vec::new();
    let mut by_repository: BTreeMap<PathBuf, Vec<&str>> = BTreeMap::new();
    for (name, project) in &settings.projects {
        // default: a repository path that cannot be made canonical is compared as written for the check of two projects
        // naming one repository, and a missing repository fails when its declaration is read.
        let repository = std::fs::canonicalize(&project.repo).unwrap_or_else(|_| project.repo.clone());
        by_repository.entry(repository).or_default().push(name);
    }
    for (repository, names) in by_repository.iter().filter(|(_, names)| names.len() > 1) {
        let keys: Vec<String> = names.iter().map(|name| format!("projects.{name}")).collect();
        faults.push(format!(
            "{}: name one repository, {}, which is one project's",
            keys.join(", "),
            repository.display()
        ));
    }
    faults
}

/// One project's declaration read from its main and judged, with the reading the engine keeps of it and what is wrong
/// with the flows' texts whoever's declaration they are read with.
pub(crate) struct DeclaredOne {
    pub(crate) result: Result<Declared, String>,
    pub(crate) reading: store::DeclarationReading,
    pub(crate) of_flow: Vec<String>,
}

/// The declaration of the project of this name, read from its main and judged as the engine does as it begins to care
/// for the project, at its start or when the settings first name it.
pub(crate) fn declared_one(
    settings: &Settings,
    programs: &program::Registry,
    beside: &flow::agents::Agents,
    flows: &[Compiled],
    name: &str,
    project: &Project,
) -> DeclaredOne {
    let mut of_flow = Vec::new();
    let (read, result) = match declaration_text(project) {
        Ok(read) => {
            let judged = judge(settings, programs, beside, flows, project, &read.text, &read.at);
            of_flow = judged.of_flow;
            let result = judged.result.map(|(declaration, beside)| Declared {
                settings: project.clone(),
                declaration,
                text: read.clone(),
                beside,
            });
            (Some(read), result)
        }
        Err(why) => (None, Err(why)),
    };
    // A declaration that could not be read has no text, and the reference to main that was asked of stands for the
    // commit it was read at.
    let (commit, text) = match &read {
        Some(read) => (read.commit.clone(), Some(read.text.clone())),
        None => (crate::host::kept_main(project), None),
    };
    let reading = store::DeclarationReading {
        project: name.to_string(),
        commit,
        text,
        unusable: result.as_ref().err().cloned(),
        start: true,
    };
    DeclaredOne {
        result,
        reading,
        of_flow,
    }
}

/// What [`judge`] makes of a project's declaration text: the declaration with what the project's host makes of the words
/// beside the flows, or why the project cannot be carried out with it, and what is wrong with the flows' texts whoever's
/// declaration they are read with, which is none where the text could not be read.
pub(crate) struct Judged {
    pub(crate) result: Result<(Declaration, flow::agents::Agents), String>,
    pub(crate) of_flow: Vec<String>,
}

/// Reads a project's declaration text, `at` where it was read from, and judges it with every reason at once, as
/// [`declared`] says: the engine does it as it starts and again as main moves.
pub(crate) fn judge(
    settings: &Settings,
    programs: &program::Registry,
    beside: &flow::agents::Agents,
    flows: &[Compiled],
    project: &Project,
    text: &str,
    at: &str,
) -> Judged {
    match weigh(settings, programs, beside, flows, project, text, at) {
        Err(why) => judged_unreadable(why),
        Ok(mut weighed) => {
            weighed.why.extend(crate::system::project_files(
                project,
                &weighed.beside,
                &weighed.declaration,
            ));
            weighed.judged()
        }
    }
}

/// What [`judge`] gives, but for the files of the project that main must hold ([`crate::system::project_files`]), which
/// it does not look for, so that it starts no program: the judgment of a declaration already read from main by new
/// settings, where only the settings are new. The files are those of the same declaration on the same main, which
/// settings that keep the project's repository, main and repository on GitHub leave as they were.
pub(crate) fn judge_by_settings(
    settings: &Settings,
    programs: &program::Registry,
    beside: &flow::agents::Agents,
    flows: &[Compiled],
    project: &Project,
    text: &str,
    at: &str,
) -> Judged {
    match weigh(settings, programs, beside, flows, project, text, at) {
        Err(why) => judged_unreadable(why),
        Ok(weighed) => weighed.judged(),
    }
}

/// A declaration read, with every reason found so far that it cannot be used: all but the project's files on main.
struct Weighed {
    declaration: Declaration,
    beside: flow::agents::Agents,
    why: Vec<String>,
    of_flow: Vec<String>,
}

impl Weighed {
    fn judged(self) -> Judged {
        let result = match self.why.is_empty() {
            true => Ok((self.declaration, self.beside)),
            false => Err(self.why.join("; ")),
        };
        Judged {
            result,
            of_flow: self.of_flow,
        }
    }
}

/// The judgment of a declaration text that cannot be read, with why.
fn judged_unreadable(why: String) -> Judged {
    Judged {
        result: Err(why),
        of_flow: Vec::new(),
    }
}

/// Reads the declaration text and weighs it by the settings, the programs, the flows and the project's host, as
/// [`judge`] does before it looks for the files; why it cannot be read where it cannot.
fn weigh(
    settings: &Settings,
    programs: &program::Registry,
    beside: &flow::agents::Agents,
    flows: &[Compiled],
    project: &Project,
    text: &str,
    at: &str,
) -> Result<Weighed, String> {
    let declaration = Declaration::read(text, at, beside)?;
    // What the project's host makes of the words beside the flows, as its agents are sent them.
    let mut beside = beside.clone();
    if project.github.is_none() {
        local_words(&mut beside);
    }
    let mut why = needs_of_its_host(project, &declaration);
    why.extend(protects_itself(&declaration));
    why.extend(crate::permissions::heavy_faults(&declaration));
    why.extend(crate::cli::environment_faults(
        &declaration.environment,
        &settings.agents.env,
        &beside.refused.environment,
        &settings.programs(programs),
    ));
    let mut of_flow: Vec<String> = Vec::new();
    for flow in flows {
        let texts = crate::system::faults(settings, &beside, &declaration, flow);
        why.extend(texts.of_project);
        for fault in texts.of_flow {
            if !of_flow.contains(&fault) {
                of_flow.push(fault);
            }
        }
    }
    Ok(Weighed {
        declaration,
        beside,
        why,
        of_flow,
    })
}

/// The text of the project's declaration, read from its main as its host last gave it, where works branch from, and
/// never from its checkout's files, which the engine does not move for a project hosted elsewhere, with where it was
/// read and the commit of main that is; or why it cannot be read.
///
/// One start of git gives both the file and the commit: the commit is the file's name resolved as `git cat-file --batch`
/// does it, in the same run, once for each project as the engine starts.
fn declaration_text(project: &Project) -> Result<DeclarationText, String> {
    let main = crate::host::kept_main(project);
    let at = format!("{main}:{}", flow::agents::DECLARATION);
    let commit_name = format!("{main}^{{commit}}");
    let read = crate::git::blocking_found(Git::Read, &project.repo, &[&at, &commit_name])
        .map_err(|e| format!("git could not be run to read {at}: {e}"))?;
    let cannot =
        |why: &str| format!("{at}, the project's declaration on main where works branch from, cannot be read: {why}");
    let [file, commit] = <[_; 2]>::try_from(read).map_err(|_| cannot("git gave another number of objects"))?;
    let file = match file {
        Some(file) if file.kind == "blob" => file,
        Some(file) => return Err(cannot(&format!("it is a {}, not a file", file.kind))),
        None => return Err(cannot("main holds no such file")),
    };
    let text = String::from_utf8(file.content).map_err(|_| format!("{at}: the declaration is not UTF-8"))?;
    let commit = match commit {
        Some(commit) if commit.kind == "commit" => commit.id,
        _ => {
            return Err(format!(
                "{main}, main where works branch from, cannot be read: it names no commit"
            ));
        }
    };
    Ok(DeclarationText { at, commit, text })
}

/// What the project's host needs of its declaration and does not find: the command that checks it where its own
/// repository is the host, and how its pull requests are merged where GitHub is, and a fast workflow given at least as
/// long as the CI is given to start; and what its host cannot take of it, nightly workflows where it is its own
/// repository, which has no schedule to read. Each is said with where it is written.
fn needs_of_its_host(project: &Project, declaration: &Declaration) -> Vec<String> {
    let at = flow::agents::DECLARATION;
    let mut wrong = Vec::new();
    match &project.github {
        None if declaration.local.is_none() => wrong.push(format!(
            "{at} has no [local] with the `check` command, which the project's host, its own repository, runs"
        )),
        Some(_) if declaration.pull_request.is_none() => wrong.push(format!(
            "{at} has no [pull_request] with how a pull request is merged, which the project's host, GitHub, needs"
        )),
        Some(github) => {
            // default: a `too_long` that is no time was already refused when the declaration was read
            // (`Declaration::read` faults `ci.fast.too_long`), so the `.ok()` never drops one.
            let limit = (declaration.ci.as_ref()).and_then(|ci| flow::agents::span(&ci.fast.too_long).ok());
            if limit.is_some_and(|limit| limit.as_secs() < github.start_minutes * 60) {
                wrong.push(format!(
                    "{at} [ci.fast] too_long is less than the {} minutes the settings give the CI to start \
                     (github.start_minutes)",
                    github.start_minutes
                ));
            }
        }
        None if declaration.ci.as_ref().is_some_and(|ci| ci.nightly.is_some()) => wrong.push(format!(
            "{at} [ci.nightly] names workflows GitHub runs, and the project's host is its own repository"
        )),
        None => {}
    }
    wrong
}

/// Why the declaration does not protect itself: it names the commands the engine runs for the project, so a work's
/// change to it is the owner's to let merge (principle protected-files-are-the-owners), and `[protected]` must hold it.
fn protects_itself(declaration: &Declaration) -> Option<String> {
    let file = flow::agents::DECLARATION;
    let covered = (declaration.protected.paths.iter())
        .any(|path| path == file || (path.ends_with('/') && file.starts_with(path.as_str())));
    (!covered)
        .then(|| format!("{file}: [protected] paths must hold {file} itself, which names commands the engine runs"))
}

/// What `run_tests` is told to do where the host is the local repository: its own words for it, in place of those for
/// GitHub.
pub(crate) fn local_words(beside: &mut flow::agents::Agents) {
    if let Some(tool) = beside.tools.get_mut(tools::RUN_TESTS)
        && let Some(local) = tool.words_local.take()
    {
        tool.words = local;
    }
}

/// What of these, by the name of a project, is the item's project's; or why the item has none of them, in words for the
/// owner, who reads them where the work is paused: a project is held, and says why its declaration cannot be used.
pub(crate) fn of<T: Clone>(of: &BTreeMap<String, Result<T, String>>, item: &Item) -> Result<T, String> {
    let number = item.number;
    match &item.project {
        Some(name) => match of.get(name) {
            Some(Ok(carried)) => Ok(carried.clone()),
            Some(Err(why)) => Err(format!(
                "the item {number} belongs to the project {name}, which is held: {why}"
            )),
            None => Err(format!(
                "the item {number} belongs to the project {name}, which the installation's settings do not name"
            )),
        },
        None => Err(format!(
            "the item {number} belongs to no project: it was added before items had projects, and its work is carried \
             out in no repository"
        )),
    }
}

/// Why the item's project is held, where it is; none where it is carried, not named, or the item has none.
fn held<T: Clone>(of: &BTreeMap<String, Result<T, String>>, item: &Item) -> Option<String> {
    let name = item.project.as_ref()?;
    of.get(name)?.as_ref().err()?;
    crate::projects::of(of, item).err()
}

/// What each project of the table carries, by the project's name: the carriers of its works, or why it is held.
pub type Table<T> = BTreeMap<String, Result<Arc<T>, String>>;

/// The configured GitHub repository and usable round carrier for each project, from one settings change.
pub type QueueProjects = BTreeMap<String, (String, Option<Arc<dyn Rounds>>)>;

pub fn queue_projects(settings: &crate::settings::Settings, rounds: &Table<dyn Rounds>) -> QueueProjects {
    settings
        .projects
        .iter()
        .filter_map(|(name, project)| {
            let repository = project.github.as_ref()?.repository.clone();
            let carrier = match rounds.get(name) {
                Some(Ok(carrier)) => Some(carrier.clone()),
                // default: a held or missing carrier stays in scope and is reported as a gap.
                _ => None,
            };
            Some((name.clone(), (repository, carrier)))
        })
        .collect()
}

/// What each project carries out, by the project's name: the rounds or the tools of each, given what the loop gives
/// them for the works of that project's items; or why the project is held.
pub struct ByProject<T: ?Sized> {
    /// The table the loop's requests are carried out by, which a change of the settings put in force while the engine
    /// runs replaces whole: a project added is put in, one taken away is taken out. A request takes it as it begins.
    pub of: Arc<Swap<Table<T>>>,
    pub queue_projects: Option<Arc<Swap<QueueProjects>>>,
    /// What a tool's result says where the work's item belongs to no project of these, as the files beside the flows
    /// word it.
    pub said: NoProject,
    /// The result of a call withdrawn, as the files beside the flows word it.
    pub withdrawn: String,
}

impl<T: ?Sized> ByProject<T> {
    /// The table of the projects as it stands now.
    pub fn table(&self) -> Arc<Table<T>> {
        self.of.get()
    }
}

impl Rounds for ByProject<dyn Rounds> {
    fn give(&self, round: Round, reply: RoundReply) {
        match of(&self.table(), &round.item) {
            Ok(rounds) => rounds.give(round, reply),
            Err(why) => reply.failed(why, Spent::NOTHING),
        }
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        match of(&self.table(), &round.item) {
            Ok(rounds) => rounds.stop(round, reply),
            // Nothing was carried out for it: the round ends with nothing.
            // default: the project is lost, so nothing was carried out for the round, as the comment above says.
            Err(_) => reply.ended(engine::Came::hands_in(Vec::new()), Spent::NOTHING),
        }
    }

    fn release(&self, release: Release, reply: ReleaseReply) {
        match of(&self.table(), &release.item) {
            Ok(rounds) => rounds.release(release, reply),
            // An item of no project had its work carried out in no repository: there is nothing to let go of.
            // default: an item of no project had its work carried out in no repository, so there is nothing to let go
            // of.
            Err(_) if release.item.project.is_none() => reply.released(),
            Err(why) => reply.failed(why),
        }
    }

    // A work whose item belongs to no project these settings name was carried out in no repository they name: there
    // is nothing of it to tell. A work of a held project may have a worktree and changes that cannot be read while the
    // project is held: that is said, never shown as nothing.
    fn seen(&self, asked: OfWork) -> Pin<Box<dyn Future<Output = Result<Seen, String>> + Send + '_>> {
        match of(&self.table(), &asked.item) {
            Ok(rounds) => Box::pin(async move { rounds.seen(asked).await }),
            // default: where no rounds are carried out for the item's project, the reason it is held is given, as
            // `held` says.
            Err(_) => match held(&self.table(), &asked.item) {
                Some(why) => Box::pin(async move { Err::<Seen, String>(why) }),
                None => Box::pin(async { Ok(Seen::default()) }),
            },
        }
    }

    fn changes(&self, asked: OfWork) -> Pin<Box<dyn Future<Output = Result<Option<Changes>, String>> + Send + '_>> {
        match of(&self.table(), &asked.item) {
            Ok(rounds) => Box::pin(async move { rounds.changes(asked).await }),
            // default: where no rounds are carried out for the item's project, the reason it is held is given, as
            // `held` says.
            Err(_) => match held(&self.table(), &asked.item) {
                Some(why) => Box::pin(async move { Err::<Option<Changes>, String>(why) }),
                None => Box::pin(async { Ok(None) }),
            },
        }
    }

    fn diff(
        &self,
        asked: OfWork,
        path: String,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Diff>, String>> + Send + '_>> {
        match of(&self.table(), &asked.item) {
            Ok(rounds) => Box::pin(async move { rounds.diff(asked, path).await }),
            // default: where no rounds are carried out for the item's project, the reason it is held is given, as
            // `held` says.
            Err(_) => match held(&self.table(), &asked.item) {
                Some(why) => Box::pin(async move { Err::<Option<Diff>, String>(why) }),
                None => Box::pin(async { Ok(None) }),
            },
        }
    }

    fn queue(
        &self,
        project: &str,
    ) -> Pin<Box<dyn Future<Output = Result<service::QueueReading, service::QueueIssue>> + Send + '_>> {
        use service::{Clock, QueueCounts, QueueIssue, QueueReading, SystemClock};

        let projects = self.queue_projects.as_ref().map(|projects| projects.get());
        let project = project.to_string();
        Box::pin(async move {
            let projects = projects.ok_or(QueueIssue::ReaderUnavailable)?;
            let owner = projects
                .get(&project)
                .and_then(|(repository, _)| repository.split_once('/'))
                .map(|(owner, _)| owner)
                .ok_or(QueueIssue::NoGitHub)?;
            let mut scope = BTreeMap::new();
            for (repository, rounds) in projects.values() {
                if let Some((candidate, _)) = repository.split_once('/')
                    && candidate.eq_ignore_ascii_case(owner)
                {
                    let member = scope
                        .entry(repository.to_ascii_lowercase())
                        .or_insert_with(|| (repository, rounds.as_ref()));
                    if member.1.is_none() {
                        member.1 = rounds.as_ref();
                    }
                }
            }
            let began = SystemClock.now().map_err(|_| QueueIssue::Clock)?;
            let mut repositories = Vec::new();
            // One read at a time shares the App's request allowance with regular checks.
            let mut remaining = 128;
            for (_, (repository, rounds)) in scope {
                let counts = match rounds {
                    Some(rounds) => rounds.queue_repository(&mut remaining).await,
                    None => QueueCounts {
                        gaps: vec![service::QueueGap::repository(service::QueueIssue::HostUnavailable)],
                        ..QueueCounts::default()
                    },
                };
                repositories.push((repository.clone(), counts));
            }
            Ok(QueueReading {
                began,
                ended: SystemClock.now().map_err(|_| QueueIssue::Clock)?,
                repositories,
            })
        })
    }

    // A project the settings do not name, or one held for its declaration, has no host to ask, which is not a host with
    // no pull requests.
    fn open_pulls(
        &self,
        project: &str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Vec<OpenPull>>, String>> + Send + '_>> {
        match self.table().get(project).cloned() {
            Some(Ok(rounds)) => {
                let project = project.to_string();
                Box::pin(async move { rounds.open_pulls(&project).await })
            }
            Some(Err(why)) => {
                let why = format!("the project {project} is held: {why}");
                Box::pin(async move { Err(why) })
            }
            None => {
                let why = format!("the installation's settings do not name the project {project}");
                Box::pin(async move { Err(why) })
            }
        }
    }

    fn work_pulls(
        &self,
        project: &str,
        work: WorkNumber,
    ) -> Pin<Box<dyn Future<Output = service::PullsSaid> + Send + '_>> {
        match self.table().get(project).cloned() {
            Some(Ok(rounds)) => {
                let project = project.to_string();
                Box::pin(async move { rounds.work_pulls(&project, work).await })
            }
            Some(Err(why)) => Box::pin(std::future::ready(Err(format!("the project {project} is held: {why}")))),
            None => Box::pin(std::future::ready(Err(format!(
                "the installation's settings do not name the project {project}"
            )))),
        }
    }

    // A project the settings do not name, or one held for its declaration, has no host to ask, which is not a host with
    // no pull requests: nothing is closed.
    fn close_pull(
        &self,
        project: &str,
        number: u64,
        said: String,
    ) -> Pin<Box<dyn Future<Output = service::PullClosedSaid> + Send + '_>> {
        match self.table().get(project).cloned() {
            Some(Ok(rounds)) => {
                let project = project.to_string();
                Box::pin(async move { rounds.close_pull(&project, number, said).await })
            }
            Some(Err(why)) => {
                let why = format!("the project {project} is held: {why}");
                Box::pin(async move { Err(why) })
            }
            None => {
                let why = format!("the installation's settings do not name the project {project}");
                Box::pin(async move { Err(why) })
            }
        }
    }

    // A project the settings do not name, or one held for its declaration, has no host to ask, which is not a host that
    // keeps no branches.
    fn branches(&self, project: &str) -> Pin<Box<dyn Future<Output = service::BranchesSaid> + Send + '_>> {
        match self.table().get(project).cloned() {
            Some(Ok(rounds)) => {
                let project = project.to_string();
                Box::pin(async move { rounds.branches(&project).await })
            }
            Some(Err(why)) => {
                let why = format!("the project {project} is held: {why}");
                Box::pin(async move { Err(why) })
            }
            None => {
                let why = format!("the installation's settings do not name the project {project}");
                Box::pin(async move { Err(why) })
            }
        }
    }

    // A project the settings do not name, or one held for its declaration, has no host to ask, and no wait mends that.
    fn pull_merged(&self, project: &str, number: u64) -> Pin<Box<dyn Future<Output = PullMergedSaid> + Send + '_>> {
        match self.table().get(project).cloned() {
            Some(Ok(rounds)) => {
                let project = project.to_string();
                Box::pin(async move { rounds.pull_merged(&project, number).await })
            }
            Some(Err(why)) => {
                let why = format!("the project {project} is held: {why}");
                Box::pin(async move { Err(PullUnasked { why, hindrance: None }) })
            }
            None => {
                let why = format!("the installation's settings do not name the project {project}");
                Box::pin(async move { Err(PullUnasked { why, hindrance: None }) })
            }
        }
    }
}

impl Tools for ByProject<dyn Tools> {
    fn call(&self, call: ToolCall, reply: CallReply) {
        match of(&self.table(), &call.item) {
            Ok(tools) => tools.call(call, reply),
            // No round of such a work is carried out, so a call of it was asked before its item's project was lost.
            // default: no round of such a work is carried out, so a call of it was asked before its item's project was
            // lost.
            Err(_) => reply.done(match (held(&self.table(), &call.item), &call.item.project) {
                (Some(why), _) => why,
                (None, Some(project)) => fill(&self.said.unnamed, &[("project", project.as_str())]),
                (None, None) => self.said.none.clone(),
            }),
        }
    }

    fn cancel_measure(&self, cancel: &MeasureCancel<'_>) -> bool {
        // default: a work whose project is lost has no tools carrying its call out, so there is nothing to refuse.
        of(&self.table(), cancel.item).map_or(true, |tools| tools.cancel_measure(cancel))
    }

    fn withdraw(&self, call: ToolCall, reply: CallReply) {
        match of(&self.table(), &call.item) {
            Ok(tools) => tools.withdraw(call, reply),
            // default: a work whose project is lost has no tools to withdraw the call from, so it is answered as
            // withdrawn.
            Err(_) => reply.done(self.withdrawn.clone()),
        }
    }
}

/// The tools of each project, with the installation's shared measurement admission at startup.
pub(crate) struct ProjectTools {
    pub(crate) projects: ByProject<dyn Tools>,
    pub(crate) machines: Arc<Machines>,
}

impl Tools for ProjectTools {
    fn call(&self, call: ToolCall, reply: CallReply) {
        self.projects.call(call, reply);
    }

    fn withdraw(&self, call: ToolCall, reply: CallReply) {
        self.projects.withdraw(call, reply);
    }

    fn cancel_measure(&self, cancel: &MeasureCancel<'_>) -> bool {
        self.projects.cancel_measure(cancel)
    }

    fn measurement_recovery(&self, call: &RecoveryCall<'_>) -> Vec<Recovery> {
        match self.projects.table().get(call.project) {
            Some(Ok(tools)) => tools.measurement_recovery(call),
            // default: a project that is lost or whose tools did not open names no machine its call could have
            // measured on, and each call of its works is answered with that fault, which the owner reads there.
            _ => Vec::new(),
        }
    }

    fn recover_measurements(&self, recoveries: Vec<Recovery>, reply: RecoveryReply) {
        let mut workflows = BTreeMap::<_, Vec<_>>::new();
        for recovery in recoveries {
            let target = &recovery.target;
            self.machines.register_recovery(target);
            workflows
                .entry((target.project.clone(), target.branch.clone(), target.workflow.clone()))
                .or_default()
                .push(recovery);
        }
        for ((project, _, _), recoveries) in workflows {
            let tools = self.projects.table().get(&project).cloned();
            let machines = self.machines.clone();
            let reply = reply.clone();
            tokio::spawn(async move {
                recover_workflow(&machines, tools.as_ref(), recoveries, &reply).await;
            });
        }
    }
}

async fn recover_workflow(
    machines: &Machines,
    tools: Option<&Result<Arc<dyn Tools>, String>>,
    recoveries: Vec<Recovery>,
    reply: &RecoveryReply,
) {
    let labels: Vec<_> = recoveries.iter().map(|scope| scope.target.machine.clone()).collect();
    let reading = async {
        match tools {
            Some(Ok(tools)) => tools.read_measurement_recovery(&recoveries).await,
            Some(Err(why)) => Err(why.clone()),
            None => Err("The project is missing from the engine's settings".to_string()),
        }
    };
    let read = tokio::select! {
        biased;
        () = machines.recovery_stopped(&labels) => return,
        read = reading => read,
    };
    let (mut runs, incomplete) = match read {
        Ok(read) => (read.runs, read.incomplete),
        Err(why) => (BTreeMap::new(), Some(why)),
    };
    join_all(recoveries.into_iter().map(|scope| {
        // default: a read that found no run on this machine has none to follow, and a read that could not tell is
        // refused below by `incomplete`.
        let ids = runs.remove(&scope.target.machine).unwrap_or_default();
        let incomplete = &incomplete;
        async move {
            let target = &scope.target;
            let labels = std::slice::from_ref(&target.machine);
            let following = async {
                // default: where the project is lost or its tools did not open, the read above failed with that fault,
                // so `incomplete` below refuses the check and there is no run to follow.
                if let Some(Ok(tools)) = tools {
                    try_join_all(ids.into_iter().map(|run| tools.follow_measurement_recovery(run))).await?;
                }
                match incomplete {
                    Some(why) => Err(why.clone()),
                    None => Ok(()),
                }
            };
            let result = tokio::select! {
                biased;
                () = machines.recovery_stopped(labels) => return,
                result = following => result,
            };
            match result {
                Ok(()) => {
                    machines.clear_recovery(target);
                    reply.checked(vec![scope]);
                }
                Err(why) => {
                    let said = |unconfirmed: &BTreeSet<RecoveryTarget>| {
                        let workflows: Vec<_> = unconfirmed
                            .iter()
                            .map(|left| format!("{}/{} on {}", left.project, left.workflow, left.branch))
                            .collect();
                        format!(
                            "Measurement recovery on {} could not check {}/{} on {}. {why}. Not confirmed yet on this \
                             machine: {}. Restore access or verify that the dispatch history of each can be read, then \
                             restart the engine to check this machine again.",
                            target.machine,
                            target.project,
                            target.workflow,
                            target.branch,
                            workflows.join(", "),
                        )
                    };
                    if let Some(report) = machines.fail_recovery(target, said) {
                        reply.failed(scope, report);
                    }
                }
            }
        }
    }))
    .await;
}

#[cfg(test)]
mod tests;
