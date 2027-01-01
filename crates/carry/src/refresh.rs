//! A project's declaration read again as its main moves. The engine reads `wf-agents.toml` from the project's main as it
//! starts, and again each time the watch of main finds another head, so that what the carriers do for the project is
//! what main's declaration says now.
//!
//! A reading that the engine can use replaces what the carriers of the project take of the declaration, each in its own
//! cell ([`Cells`]), whole: a round, a call or an act takes what its cell holds as it begins and keeps it to its end. A
//! reading that it cannot use, such as one with a key this program does not know, leaves the cells as they are and is
//! said, so that the project goes on with the last declaration it could use and is not held for a declaration main has
//! gained after the engine started.

use std::sync::{Arc, Mutex as Plain, PoisonError};

use flow::Compiled;
use flow::agents::{Agents, DECLARATION};
use service::{Clock, ToTheLoop};
use tokio::sync::Mutex;

use crate::acts::{Protecting, Watch};
use crate::agents::OfDeclaration;
use crate::host::github::{Behind, Given, Read};
use crate::projects::{DeclarationText, Declarations};
use crate::settings::{Project, Settings};
use crate::tools::Locking;
use service::Swap;

/// What the host of a project takes of its declaration.
#[derive(Clone)]
pub enum HostCells {
    /// A project on GitHub: its workflows and how its pull requests are merged.
    GitHub(Arc<Swap<Given>>),
    /// A project in its own repository: the command that checks it.
    Local(Arc<Swap<String>>),
}

/// What each carrier of a project takes of its declaration, each in a cell a refresh replaces.
#[derive(Clone)]
pub struct Cells {
    /// What the rounds of its works take.
    pub of: Arc<Swap<OfDeclaration>>,
    /// The project's settings as the rounds of its works take them, which the settings put in force replace.
    pub project: Arc<Swap<Project>>,
    /// What the acts take: the paths it protects and the directory of its design tree.
    pub protecting: Arc<Swap<Protecting>>,
    /// What a request for the lock files takes.
    pub locking: Arc<Swap<Locking>>,
    /// What its host takes.
    pub host: HostCells,
}

/// The declarations the engine goes on with, by the project's name, as the owner's page shows them: where a project's
/// refresh replaces its own.
#[derive(Default)]
pub struct Shown(Plain<Declarations>);

impl Shown {
    /// Shows these declarations.
    pub fn of(declarations: Declarations) -> Arc<Shown> {
        Arc::new(Shown(Plain::new(declarations)))
    }

    /// Shows what the project goes on with, or why it is held.
    pub fn show(&self, project: &str, declaration: Result<DeclarationText, String>) {
        // default: a poisoned lock holds a whole map, as an entry is put in in one step.
        (self.0.lock().unwrap_or_else(PoisonError::into_inner)).insert(project.to_string(), declaration);
    }

    /// Shows no more of a project the settings no longer name.
    pub fn forget(&self, project: &str) {
        // default: as in `show`.
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(project);
    }

    /// What is shown now.
    pub fn now(&self) -> Declarations {
        // default: as in `show`.
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// What the carriers need to judge a declaration as the engine judges one as it starts.
#[derive(Clone)]
struct Inputs {
    settings: Settings,
    programs: program::Registry,
    beside: Agents,
    flows: Vec<Compiled>,
    project: Project,
}

/// What says, of a declaration a work's change leaves in the project's repository, whether the engine that is running can
/// use it, as it judges one it reads from main: the check before a merge asks the owner of the change with it.
#[derive(Clone)]
pub struct Judging(Arc<Swap<Inputs>>);

impl std::fmt::Debug for Judging {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Judging")
    }
}

impl Judging {
    /// Why the engine that is running cannot use the declaration as this commit holds it; none where it can.
    pub(crate) async fn unusable_at(&self, commit: &str) -> Option<String> {
        let spec = format!("{commit}:{DECLARATION}");
        let text = match crate::git::blob(&self.0.get().project.repo, &spec).await {
            Ok(text) => text,
            Err(why) => return Some(why),
        };
        let inputs = self.0.get();
        let judged = tokio::task::spawn_blocking(move || {
            crate::projects::judge(
                &inputs.settings,
                &inputs.programs,
                &inputs.beside,
                &inputs.flows,
                &inputs.project,
                &text,
                &spec,
            )
            .result
            .err()
        })
        .await;
        // default: a judge that could not finish cannot say the declaration is usable, so it is said unusable, with why.
        judged.unwrap_or_else(|e| Some(format!("the declaration could not be judged: {e}")))
    }
}

/// What the refresh of a project last found, to tell what is new.
struct State {
    /// The head of main it looked at last.
    tried: Option<String>,
    /// The text it last read, and whether it could be used.
    text: Option<String>,
    usable: bool,
}

/// Starts what follows a project's main for the loop: the project's declaration is read again at each head the watch of
/// main reads, in the order the heads come, and what is read is told to the loop; and main is said to the loop as the
/// watch reads it, in the words of `main_says` filled with `main` and the head where the flows have any, or else as the
/// head alone. A head the watch cannot read is said to the loop as it is, which holds back no work and keeps it for the
/// owner's page. Gives the handle that ends the watch, which ends the task that follows its heads with it.
pub fn watching(
    (project, main, main_says): (&str, &str, Option<String>),
    (watch, refresh): (Watch, &Arc<Refresh>),
    to: Arc<dyn ToTheLoop>,
) -> tokio::task::AbortHandle {
    let heads = refresh.following(project, to.clone());
    let (project, main) = (project.to_string(), main.to_string());
    let (stuck, of) = (to.clone(), project.clone());
    let observations = to.clone();
    tokio::spawn(watch.run(
        move |read| main_read((&project, &main, main_says.as_deref()), &heads, to.as_ref(), read),
        move |left| stuck.checkout_left(&of, left),
        move |work, title, text| observations.work_observation(work, title, text),
    ))
    .abort_handle()
}

/// What the watch does with each look at main: the head goes to the task that follows it for the project's declaration
/// (`heads`) and is said to the loop; one that could not be read is said to the loop with why.
fn main_read(
    (project, main, main_says): (&str, &str, Option<&str>),
    heads: &tokio::sync::mpsc::UnboundedSender<String>,
    to: &dyn ToTheLoop,
    read: Result<String, String>,
) {
    match read {
        Ok(head) => {
            // default: the task that follows the heads ends only with the engine, so a head sent to it is not lost.
            let _ = heads.send(head.clone());
            let says = match main_says {
                Some(text) => flow::agents::fill(text, &[("main", main), ("head", &head)]),
                None => head,
            };
            to.main_said(project, &says);
        }
        Err(why) => to.main_unreadable(project, &why),
    }
}

/// A reading a refresh made that the loop is to keep.
pub struct Refreshed {
    pub reading: store::DeclarationReading,
    /// The nightly workflows the declaration names now, where the reading replaced it and they changed.
    pub nightly: Option<Vec<String>>,
}

/// The refresh of one project's declaration.
pub struct Refresh {
    name: String,
    /// What a declaration is judged by, which a change of the settings put in force while the engine runs replaces
    /// ([`Refresh::settle`]); a judgment takes it as it begins.
    inputs: Arc<Swap<Inputs>>,
    cells: Cells,
    shown: Arc<Shown>,
    clock: Arc<dyn Clock>,
    /// What is done once the cells hold a new declaration, such as telling the machines it may run on.
    swapped: Box<dyn Fn() + Send + Sync>,
    state: Mutex<State>,
    /// Held while a declaration is put in the cells, and while settings put in force replace the inputs and the cells
    /// beside them, so that a declaration is put in under the inputs it was judged by.
    together: Plain<()>,
    /// What a test does once a declaration is judged, before it is put in the cells.
    #[cfg(test)]
    after_judging: Plain<Option<Box<dyn FnOnce() + Send>>>,
}

impl Refresh {
    /// The refresh of the project of this name, which began with `text`, usable or not as `usable` says, read at the
    /// engine's start from the commit `read_at`, which the refresh does not read again; the settings, programs, files
    /// beside the flows and flows it is judged by being those the engine started with.
    #[allow(
        clippy::too_many_arguments,
        reason = "each is a different part of what the declaration is judged by"
    )]
    pub fn new(
        name: &str,
        (settings, programs, beside, flows): (&Settings, &program::Registry, &Agents, &[Compiled]),
        project: &Project,
        cells: Cells,
        (shown, clock): (Arc<Shown>, Arc<dyn Clock>),
        swapped: Box<dyn Fn() + Send + Sync>,
        (read_at, text, usable): (&str, Option<String>, bool),
    ) -> Arc<Refresh> {
        let inputs = Swap::new(Inputs {
            settings: settings.clone(),
            programs: programs.clone(),
            beside: beside.clone(),
            flows: flows.to_vec(),
            project: project.clone(),
        });
        // The acts judge a work's change to the declaration as the refresh judges a reading of it.
        let protecting = (*cells.protecting.get()).clone();
        cells.protecting.set(Protecting {
            judging: Some(Judging(inputs.clone())),
            ..protecting
        });
        let of = cells.of.get();
        cells.of.set(OfDeclaration {
            declaration: of.declaration.clone(),
            filling: crate::system::filling(settings, &inputs.get().beside, &of.declaration),
            judging: Some(Judging(inputs.clone())),
        });
        Arc::new(Refresh {
            name: name.to_string(),
            inputs,
            cells,
            shown,
            clock,
            swapped,
            state: Mutex::new(State {
                tried: Some(read_at.to_string()),
                text,
                usable,
            }),
            together: Plain::new(()),
            #[cfg(test)]
            after_judging: Plain::new(None),
        })
    }

    /// Starts the task that looks at each head of main the watch says, in the order they come ([`Refresh::follow`]), and
    /// tells the loop what it reads of the project's declaration and the nightly workflows the reading names; gives
    /// where the watch sends each head.
    fn following(
        self: &Arc<Self>,
        project: &str,
        to: Arc<dyn ToTheLoop>,
    ) -> tokio::sync::mpsc::UnboundedSender<String> {
        let (heads, moved) = tokio::sync::mpsc::unbounded_channel();
        let (refresh, project) = (self.clone(), project.to_string());
        tokio::spawn(async move {
            let said = |refreshed: Refreshed| {
                if let Some(workflows) = refreshed.nightly {
                    to.nightly_declared(&project, workflows);
                }
                to.declaration_read(refreshed.reading);
            };
            refresh.follow(moved, said).await;
        });
        heads
    }

    /// Looks at each head of main the watch says, in the order they come, one after another, and says each reading to
    /// `say`; until the sender of `heads` is dropped. One look ends before the next begins, so that the last head the
    /// watch saw is the last the cells take, and a look at an older head never replaces what a newer one gave.
    pub async fn follow(&self, mut heads: tokio::sync::mpsc::UnboundedReceiver<String>, say: impl Fn(Refreshed)) {
        while let Some(head) = heads.recv().await {
            if let Some(refreshed) = self.on_head(&head).await {
                say(refreshed);
            }
        }
    }

    /// Looks at the project's declaration at this head of main, which the watch of main read: nothing where the head is
    /// the one looked at last, or the declaration is the text it went on with and was usable; else the reading, made
    /// and applied. The text is read once for each head that moves, which no record of the engine holds; a head is not
    /// looked at while another is ([`Refresh::follow`] sees to the order).
    pub async fn on_head(&self, head: &str) -> Option<Refreshed> {
        let mut state = self.state.lock().await;
        if state.tried.as_deref() == Some(head) {
            return None;
        }
        state.tried = Some(head.to_string());
        let spec = format!("{head}:{DECLARATION}");
        let read = crate::git::blob(&self.inputs.get().project.repo, &spec).await;
        // A reading that failed is not the text kept: it goes on to be told as the failure it is.
        let unchanged = (read.as_ref()).is_ok_and(|text| state.usable && state.text.as_deref() == Some(text.as_str()));
        if unchanged {
            return None;
        }
        loop {
            let inputs = self.inputs.get();
            let (text, judged) = match &read {
                Err(why) => (None, Err(why.clone())),
                Ok(text) => {
                    let (inputs, held, at) = (inputs.clone(), text.clone(), spec.clone());
                    let judged = tokio::task::spawn_blocking(move || {
                        crate::projects::judge(
                            &inputs.settings,
                            &inputs.programs,
                            &inputs.beside,
                            &inputs.flows,
                            &inputs.project,
                            &held,
                            &at,
                        )
                        .result
                    })
                    .await
                    // default: a judge that could not finish cannot say the declaration is usable, so it is said unusable,
                    // with why.
                    .unwrap_or_else(|e| Err(format!("the declaration could not be judged: {e}")));
                    (Some(text.clone()), judged)
                }
            };
            #[cfg(test)]
            self.after_the_judgment();
            // default: a poisoned lock holds nothing, as it guards the order of two steps.
            let together = self.together.lock().unwrap_or_else(PoisonError::into_inner);
            // Settings put in force while it was judged are not the ones it was judged by: it is judged again by them.
            if !Arc::ptr_eq(&inputs, &self.inputs.get()) {
                continue;
            }
            let refreshed = self.keep_reading(&mut state, head, &inputs, (text, judged));
            drop(together);
            return refreshed;
        }
    }

    /// Does what a test says it does once a declaration is judged.
    #[cfg(test)]
    fn after_the_judgment(&self) {
        // default: as in `on_head`.
        let hook = self.after_judging.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(hook) = hook {
            hook();
        }
    }

    /// What follows the judgment of the declaration of this head by these inputs, which are those in force: nothing where
    /// it says no more than the reading before; else the cells take the declaration where it is usable, and the loop
    /// is told the reading.
    fn keep_reading(
        &self,
        state: &mut State,
        head: &str,
        inputs: &Inputs,
        (text, judged): (Option<String>, Result<(flow::agents::Declaration, Agents), String>),
    ) -> Option<Refreshed> {
        // A reading of the same text, or of no file again, that is as usable as the last was, is no news: the reason it
        // cannot be used names the commit, so it is not compared.
        if text == state.text && judged.is_ok() == state.usable {
            return None;
        }
        let at = match self.clock.now() {
            Ok(time) => engine_log::utc(time.0),
            Err(why) => format!("a time the clock could not tell ({why})"),
        };
        let mut nightly = None;
        let unusable = match judged {
            Ok((declaration, beside)) => {
                nightly = self.apply(&declaration, &beside, head, &at);
                if let Some(text) = &text {
                    self.shown.show(
                        &self.name,
                        Ok(DeclarationText {
                            at: format!("{}:{DECLARATION}", crate::host::kept_main(&inputs.project)),
                            commit: head.to_string(),
                            text: text.clone(),
                        }),
                    );
                }
                None
            }
            Err(why) => {
                self.behind(head, &why);
                Some(why)
            }
        };
        state.usable = unusable.is_none();
        state.text.clone_from(&text);
        Some(Refreshed {
            reading: store::DeclarationReading {
                project: self.name.clone(),
                commit: head.to_string(),
                text,
                unusable,
                start: false,
            },
            nightly,
        })
    }

    /// Replaces what each carrier takes of the declaration with what this one gives. Gives the nightly workflows it names
    /// where they differ from those the host went on with.
    fn apply(
        &self,
        declaration: &flow::agents::Declaration,
        beside: &Agents,
        commit: &str,
        at: &str,
    ) -> Option<Vec<String>> {
        let cells = &self.cells;
        let inputs = self.inputs.get();
        let settings = &inputs.settings;
        cells.of.set(OfDeclaration {
            judging: Some(Judging(self.inputs.clone())),
            ..OfDeclaration::of(settings, beside, declaration.clone())
        });
        cells.protecting.set(Protecting {
            paths: declaration.protected.paths.clone(),
            temporary: declaration.protected.temporary.clone(),
            texts: crate::sent_texts::Texts::of(&declaration.protected, &beside.asks),
            words: Some(beside.asks.protected.clone()),
            hold: Some(beside.asks.hold.clone()),
            completion_hold: beside.asks.completion_hold.clone(),
            tree: declaration.tree.clone(),
            judging: Some(Judging(self.inputs.clone())),
            expected: declaration.expected().to_vec(),
            tests: crate::tests_only::paths(declaration).to_vec(),
        });
        // The turns of the works' steps are the project's, and stay.
        let old = cells.locking.get();
        let made = Locking::of(declaration, beside, settings);
        cells.locking.set(Locking {
            turns: old.turns.clone(),
            ..made
        });
        let mut nightly = None;
        match &cells.host {
            HostCells::GitHub(cell) => {
                let before = cell.get();
                let named = |ci: &Option<flow::agents::Ci>| {
                    ci.as_ref()
                        .and_then(|ci| ci.nightly.as_ref())
                        // default: a declaration with no `[ci.nightly]` names no nightly workflow.
                        .map_or_else(Vec::new, |nightly| nightly.workflows.clone())
                };
                let now = named(&declaration.ci);
                if now != named(&before.ci) {
                    nightly = Some(now);
                }
                let (merge_method, delete_branch) = (declaration.pull_request.as_ref())
                    // default: a declaration the host takes holds `[pull_request]`, as it was refused where it did not,
                    // so the method the host went on with stays only where a test gives none.
                    .map_or((before.merge_method.clone(), before.delete_branch), |merging| {
                        (merging.merge_method.clone(), merging.delete_branch)
                    });
                cell.set(Given {
                    ci: declaration.ci.clone(),
                    merge_method,
                    delete_branch,
                    read: Some(Read {
                        commit: commit.to_string(),
                        at: at.to_string(),
                        behind: None,
                    }),
                });
            }
            HostCells::Local(cell) => {
                if let Some(local) = &declaration.local {
                    cell.set(local.check.clone());
                }
            }
        }
        (self.swapped)();
        nightly
    }

    /// Makes what each carrier takes of the declaration those of these settings: the declaration the project goes on with
    /// is the one its cells hold now, and the files beside the flows are those of the project's host. The rounds, the
    /// lock files and every later judgment take the new settings from the next use. The settings were judged against
    /// this declaration already ([`crate::carrying::Carrying::prepare`]).
    pub fn settle(&self, settings: &Settings, project: &Project) {
        // default: as in `on_head`.
        let _together = self.together.lock().unwrap_or_else(PoisonError::into_inner);
        let before = self.inputs.get();
        let mut beside = before.beside.clone();
        if project.github.is_none() {
            crate::projects::local_words(&mut beside);
        }
        self.inputs.set(Inputs {
            settings: settings.clone(),
            project: project.clone(),
            ..(*before).clone()
        });
        let cells = &self.cells;
        // The project as the settings give it, with the words, the identity and the allowed configuration that the
        // carriers of the project already share: the settings read give a project none of them.
        let held = cells.project.get();
        cells.project.set(Project {
            commits: held.commits.clone(),
            identity: held.identity.clone(),
            allowed: held.allowed.clone(),
            ..project.clone()
        });
        let declaration = cells.of.get().declaration.clone();
        cells.of.set(OfDeclaration {
            judging: Some(Judging(self.inputs.clone())),
            ..OfDeclaration::of(settings, &beside, declaration.clone())
        });
        let old = cells.locking.get();
        let made = Locking::of(&declaration, &beside, settings);
        cells.locking.set(Locking {
            turns: old.turns.clone(),
            ..made
        });
    }

    /// Says on the host that main holds a declaration at this commit that the engine cannot use, and why, which what it
    /// refuses of a request for the declaration's sake says.
    fn behind(&self, commit: &str, why: &str) {
        if let HostCells::GitHub(cell) = &self.cells.host {
            let mut given = (*cell.get()).clone();
            // A host made with no reading, as in a test, has none to be behind and says nothing of one.
            if let Some(read) = given.read.as_mut() {
                read.behind = Some(Behind {
                    commit: commit.to_string(),
                    why: why.to_string(),
                });
            }
            cell.set(given);
        }
    }
}

/// A judge of the declarations of this project as the engine judges them, for the tests of what asks the owner with it.
#[cfg(test)]
pub(crate) fn judging_for(project: &Project) -> Judging {
    let programs = crate::Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program");
    let settings = Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
    let beside = repo_flows::beside();
    Judging(Swap::new(Inputs {
        settings,
        programs,
        beside,
        flows: Vec::new(),
        project: project.clone(),
    }))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::settings::GitHub;

    fn git(repo: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// Commits this declaration text (none: no declaration file) to the repository's main, and says where main is, as
    /// the project's host last gave it; gives the commit.
    fn commit(repo: &Path, declaration: Option<&str>) -> String {
        match declaration {
            Some(text) => std::fs::write(repo.join("wf-agents.toml"), text).unwrap(),
            None => {
                let _ = std::fs::remove_file(repo.join("wf-agents.toml"));
            }
        }
        git(repo, &["add", "-A"]);
        git(repo, &["commit", "-q", "--allow-empty", "-m", "A declaration"]);
        let head = git(repo, &["rev-parse", "HEAD"]);
        git(repo, &["update-ref", "refs/remotes/origin/main", &head]);
        head
    }

    /// The repository's own declaration, which a project on GitHub reads, less the tables of `without`.
    fn declaration(without: &[&str]) -> String {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wf-agents.toml"))
            .expect("the declaration is read");
        test_support::without_tables(&text, without)
    }

    /// The repository's own declaration without every table of a measurement it declares and without the tables
    /// `without` names: what a project that declares no measurement has, which its main then gains.
    fn declaration_without_measurements(without: &[&str]) -> String {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wf-agents.toml"))
            .expect("the declaration is read");
        let mut left_out: Vec<&str> = (text.lines())
            .map(str::trim_end)
            .filter(|line| line.starts_with("[ci.measure."))
            .collect();
        assert!(
            !left_out.is_empty(),
            "the repository's declaration declares no measurement"
        );
        left_out.extend(without);
        test_support::without_tables(&text, &left_out)
    }

    /// A project on GitHub whose repository is a git repository holding the files its declaration names.
    struct Started {
        _dir: tempfile::TempDir,
        repo: std::path::PathBuf,
        /// The commit of main the engine started on.
        start: String,
        refresh: Arc<Refresh>,
        cells: Cells,
        given: Arc<Swap<Given>>,
        shown: Arc<Shown>,
        swapped: Arc<AtomicUsize>,
        /// The commit of the reading the host held each time the machines were told, in order.
        told_at: Arc<Plain<Vec<Option<String>>>>,
        inputs: Arc<Swap<Inputs>>,
    }

    /// A git repository holding the files a declaration names and this declaration on its main: where it is kept, the
    /// repository, and the commit of main.
    fn repository_on(declaration: &str) -> (tempfile::TempDir, std::path::PathBuf, String) {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join("design")).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        for (key, value) in [
            ("user.name", "Tester"),
            ("user.email", "tester@example.com"),
            ("commit.gpgsign", "false"),
        ] {
            git(&repo, &["config", key, value]);
        }
        for path in ["AGENTS.md", "design/constitution.md"] {
            std::fs::write(repo.join(path), "Some text.\n").unwrap();
        }
        let start = commit(&repo, Some(declaration));
        (dir, repo, start)
    }

    /// What a project of the repository is judged by, hosted on GitHub or, with none, in its local repository, and what
    /// its declaration on main gives.
    fn judged(
        repo: &Path,
        on_github: bool,
    ) -> (Settings, program::Registry, Agents, Project, crate::projects::Declared) {
        let programs = crate::Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program");
        let mut settings =
            crate::Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        let mut project = settings.projects["example"].clone();
        project.repo = repo.to_path_buf();
        project.main = "main".to_string();
        project.github = on_github.then(|| GitHub {
            repository: "owner/name".to_string(),
            remote: "origin".to_string(),
            direct: None,
            start_minutes: 10,
            gh: "gh".to_string(),
            runners: vec!["github".to_string(), "nuc".to_string(), "14900k".to_string()],
        });
        settings.projects.clear();
        settings.projects.insert("example".to_string(), project.clone());
        let beside = repo_flows::beside();
        let (mut declared, faults) = crate::projects::declared(&settings, &programs, &beside, &[]);
        assert_eq!(faults, Vec::<String>::new());
        let declared = declared.remove("example").unwrap().expect("the declaration is usable");
        (settings, programs, beside, project, declared)
    }

    /// A project whose engine started on `declaration`, committed to its main.
    fn started_on(declaration: &str) -> Started {
        let (dir, repo, start) = repository_on(declaration);
        let (settings, programs, beside, project, declared) = judged(&repo, true);
        let merging = declared.declaration.pull_request.clone().expect("a pull request");
        let given = Swap::new(Given {
            ci: declared.declaration.ci.clone(),
            merge_method: merging.merge_method,
            delete_branch: merging.delete_branch,
            // The reading the host goes on with as the engine starts, as `carry()` gives it.
            read: Some(Read {
                commit: start.clone(),
                at: "the start".to_string(),
                behind: None,
            }),
        });
        let cells = Cells {
            project: Swap::new(project.clone()),
            of: Swap::new(OfDeclaration::of(
                &settings,
                &declared.beside,
                declared.declaration.clone(),
            )),
            // What the carriers hold before a reading, which no declaration of the tests names.
            protecting: Swap::new(Protecting {
                paths: vec!["old/".to_string()],
                temporary: Vec::new(),
                texts: Default::default(),
                words: None,
                hold: None,
                completion_hold: None,
                tree: "old-tree/".to_string(),
                judging: None,
                expected: Vec::new(),
                tests: Vec::new(),
            }),
            locking: Swap::new(Locking::none()),
            host: HostCells::GitHub(given.clone()),
        };
        let shown = Shown::of(Declarations::new());
        let swapped = Arc::new(AtomicUsize::new(0));
        let counted = swapped.clone();
        let told_at: Arc<Plain<Vec<Option<String>>>> = Arc::default();
        let (noted, held) = (told_at.clone(), given.clone());
        let refresh = Refresh::new(
            "example",
            (&settings, &programs, &beside, &[]),
            &project,
            cells.clone(),
            (shown.clone(), Arc::new(service::SystemClock)),
            Box::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
                let commit = held.get().read.as_ref().map(|read| read.commit.clone());
                noted.lock().unwrap_or_else(PoisonError::into_inner).push(commit);
            }),
            (&start, Some(declaration.to_string()), true),
        );
        let inputs = refresh.inputs.clone();
        Started {
            _dir: dir,
            repo,
            start,
            refresh,
            cells,
            given,
            shown,
            swapped,
            told_at,
            inputs,
        }
    }

    // A declaration main gains after the engine started is gone on with: the measurement and the nightly workflows it
    // adds are what the host holds from the next look, the commit it was read at is what the host and the page say, and
    // each carrier's cell holds it. A look at a head that moved with the same text, or at the same head again, changes
    // and says nothing. Two git repositories' starts of git per look at a moved head: about 0.2 s alone.
    #[tokio::test]
    async fn a_declaration_main_gains_after_the_start_is_gone_on_with_and_the_same_text_is_no_news() {
        let started = declaration_without_measurements(&["[ci.nightly]"]);
        let project = started_on(&started);
        assert!(project.given.get().ci.as_ref().expect("workflows").measure.is_empty());
        let head = commit(&project.repo, Some(&declaration(&[])));
        let refreshed = project.refresh.on_head(&head).await.expect("the declaration changed");
        assert_eq!(refreshed.reading.unusable, None);
        assert_eq!(refreshed.reading.commit, head);
        assert!(!refreshed.reading.start);
        assert!(
            refreshed
                .nightly
                .as_ref()
                .is_some_and(|workflows| !workflows.is_empty())
        );
        let given = project.given.get();
        let ci = given.ci.as_ref().expect("workflows");
        assert!(ci.measure.contains_key("rust-build"), "the measurement is declared now");
        assert_eq!(
            given.read.as_ref().map(|read| read.commit.as_str()),
            Some(head.as_str())
        );
        assert_eq!(given.read.as_ref().and_then(|read| read.behind.clone()), None);
        assert!(
            project
                .cells
                .of
                .get()
                .declaration
                .ci
                .as_ref()
                .is_some_and(|ci| ci.measure.contains_key("rust-build"))
        );
        assert_eq!(project.swapped.load(Ordering::SeqCst), 1);
        let shown = project.shown.now();
        assert_eq!(shown["example"].as_ref().expect("shown").commit, head);
        // The same head again, and a head that moved with the same text, are no news.
        assert!(project.refresh.on_head(&head).await.is_none());
        let moved = commit(&project.repo, None);
        assert_ne!(moved, head);
        let again = commit(&project.repo, Some(&declaration(&[])));
        assert!(project.refresh.on_head(&again).await.is_none());
        assert_eq!(project.swapped.load(Ordering::SeqCst), 1);
    }

    // The reading the engine makes of a project's declaration as it starts holds the commit of main it read, with its
    // text; where main holds no file there, no text, why, and main's reference in the place of the commit.
    #[test]
    fn the_reading_made_as_the_engine_starts_holds_the_commit_it_read_and_main_s_reference_where_it_read_none() {
        let good = declaration(&[]);
        let (_dir, repo, start) = repository_on(&good);
        let (settings, programs, beside, project, _) = judged(&repo, true);
        let (declared, faults, readings) = crate::projects::declared_with_readings(&settings, &programs, &beside, &[]);
        assert_eq!(faults, Vec::<String>::new());
        assert!(declared["example"].is_ok());
        assert_eq!(
            readings,
            [store::DeclarationReading {
                project: "example".to_string(),
                commit: start,
                text: Some(good),
                unusable: None,
                start: true,
            }]
        );
        commit(&repo, None);
        let (declared, _, readings) = crate::projects::declared_with_readings(&settings, &programs, &beside, &[]);
        assert!(declared["example"].is_err());
        let [lost] = &readings[..] else {
            panic!("one reading for the one project: {readings:?}");
        };
        assert_eq!(
            (lost.commit.as_str(), lost.text.as_deref()),
            (crate::host::kept_main(&project).as_str(), None)
        );
        assert!(
            lost.unusable.as_ref().is_some_and(|why| why.contains("wf-agents.toml")),
            "{lost:?}"
        );
        assert!(lost.start);
    }

    // A declaration the engine cannot use, one with a table it does not know, is no hold of the project: the host, the
    // rounds and the acts go on with the last declaration they could use, the host says which commit that was and which
    // newer one it cannot use and why, and one mended is gone on with again. A file main no longer holds is the same.
    #[tokio::test]
    async fn a_declaration_the_engine_cannot_use_leaves_what_it_goes_on_with_and_says_why_until_one_is_mended() {
        let good = declaration(&[]);
        let project = started_on(&good);
        let first = project.given.get();
        let broken = format!("{good}\n[nonsense]\nkey = 1\n");
        let head = commit(&project.repo, Some(&broken));
        let refreshed = project.refresh.on_head(&head).await.expect("the declaration changed");
        let why = refreshed.reading.unusable.clone().expect("it cannot be used");
        assert!(why.contains("nonsense"), "{why}");
        assert_eq!(refreshed.reading.text.as_deref(), Some(broken.as_str()));
        assert_eq!(refreshed.nightly, None);
        let given = project.given.get();
        assert_eq!(
            given.ci.as_ref().map(|ci| ci.measure.len()),
            first.ci.as_ref().map(|ci| ci.measure.len())
        );
        let read = given.read.clone().expect("a reading");
        assert_eq!(
            read.behind,
            Some(Behind {
                commit: head.clone(),
                why
            })
        );
        assert_eq!(project.swapped.load(Ordering::SeqCst), 0);
        // The page goes on showing what the engine goes on with.
        assert!(project.shown.now().is_empty());
        // The same unusable text on another head is no news.
        let next = commit(&project.repo, Some(&broken));
        assert!(project.refresh.on_head(&next).await.is_none());
        // Mended, it is gone on with and the engine is behind no more.
        let mended = commit(&project.repo, Some(&good));
        let again = project.refresh.on_head(&mended).await.expect("mended");
        assert_eq!(again.reading.unusable, None);
        assert_eq!(
            project.given.get().read.as_ref().and_then(|read| read.behind.clone()),
            None
        );
        assert_eq!(project.swapped.load(Ordering::SeqCst), 1);
        // A file main no longer holds is a reading that cannot be used, with no text.
        let gone = commit(&project.repo, None);
        let lost = project.refresh.on_head(&gone).await.expect("the file is gone");
        assert_eq!(lost.reading.text, None);
        assert!(lost.reading.unusable.is_some_and(|why| why.contains("wf-agents.toml")));
    }

    // Settings put in force while a declaration is judged: the declaration the settings before them found usable is not
    // put in the cells as though the new settings had found it so; it is judged again by them, which find a variable it
    // names kept by `agents.env`, so that the engine goes on with the declaration it had and says why the new one is
    // not gone on with. Fails where a declaration judged by the inputs before is put in the cells beside the new ones.
    #[tokio::test]
    async fn a_declaration_judged_while_settings_are_put_in_force_is_judged_again_by_them() {
        let good = declaration(&[]);
        let project = started_on(&good);
        let named = "SOME_VARIABLE_OF_THE_PROJECT";
        let gained = good.replacen(
            "RUSTUP_AUTO_INSTALL = \"0\"",
            &format!("RUSTUP_AUTO_INSTALL = \"0\"\n{named} = \"1\""),
            1,
        );
        assert_ne!(gained, good, "the declaration gains a variable");
        let head = commit(&project.repo, Some(&gained));
        let held = project.inputs.get();
        let mut changed = held.settings.clone();
        changed.agents.env.push(named.to_string());
        let (settling, given) = (project.refresh.clone(), held.project.clone());
        *project.refresh.after_judging.lock().expect("the hook's lock") =
            Some(Box::new(move || settling.settle(&changed, &given)));
        let refreshed = project.refresh.on_head(&head).await.expect("the declaration changed");
        let why = refreshed
            .reading
            .unusable
            .expect("the settings put in force cannot use it");
        assert!(why.contains(named), "{why}");
        assert_eq!(
            project.swapped.load(Ordering::SeqCst),
            0,
            "nothing was put in the cells"
        );
        assert!(project.shown.now().is_empty());
        let read = project.given.get().read.clone().expect("a reading");
        assert_eq!(
            read.commit, project.start,
            "the host goes on with the declaration it had"
        );
        assert_eq!(read.behind.map(|behind| behind.commit), Some(head));
    }

    // The declaration is read once for each head of main that moves, by one start of git, and not at all for a head already
    // looked at, the commit the engine started on included: the first look of the watch at main, which is that commit
    // while no one has merged since, reads nothing. Fails where the same head is read again or a head takes more than the
    // one read. The reading that changes the declaration also looks at the project's files to fill its words, which is
    // another count.
    #[tokio::test]
    async fn a_head_that_moves_is_read_by_one_start_of_git_and_one_looked_at_before_by_none() {
        use crate::git::tests::starts::{counted_under, made};
        let same = declaration(&[]);
        let project = started_on(&same);
        let root = project._dir.path().to_path_buf();
        let (read, starts) = counted_under(&root, project.refresh.on_head(&project.start)).await;
        assert!(read.is_none(), "the commit the engine started on is no news");
        made(&starts, &[]);
        for _ in 0..2 {
            let moved = commit(&project.repo, Some(&same));
            let (read, starts) = counted_under(&root, project.refresh.on_head(&moved)).await;
            assert!(read.is_none(), "the text is the one gone on with");
            made(&starts, &[("git read", 1)]);
            let (read, starts) = counted_under(&root, project.refresh.on_head(&moved)).await;
            assert!(read.is_none());
            made(&starts, &[]);
        }
    }

    // The heads the watch says are looked at one after another in the order they came, and each reading is said in that
    // order: a declaration usable, then one that cannot be used, then the first again, are three readings, the last
    // being what the project goes on with. Fails where a later head is looked at before an earlier one.
    #[tokio::test]
    async fn the_heads_the_watch_says_are_looked_at_in_the_order_they_came_and_the_last_has_the_last_say() {
        let good = declaration(&[]);
        let project = started_on(&declaration_without_measurements(&[]));
        let broken = format!("{good}\n[nonsense]\nkey = 1\n");
        let heads = [
            commit(&project.repo, Some(&good)),
            commit(&project.repo, Some(&broken)),
            commit(&project.repo, Some(&good)),
        ];
        let (to, moved) = tokio::sync::mpsc::unbounded_channel();
        for head in &heads {
            to.send(head.clone()).expect("the heads are listened to");
        }
        drop(to);
        let said = Plain::new(Vec::new());
        project
            .refresh
            .follow(moved, |refreshed| {
                said.lock()
                    .unwrap()
                    .push((refreshed.reading.commit, refreshed.reading.unusable.is_none()));
            })
            .await;
        let said = said.into_inner().unwrap();
        assert_eq!(
            said,
            [
                (heads[0].clone(), true),
                (heads[1].clone(), false),
                (heads[2].clone(), true)
            ]
        );
        let given = project.given.get();
        assert!(given.ci.as_ref().expect("workflows").measure.contains_key("rust-build"));
        assert_eq!(given.read.as_ref().and_then(|read| read.behind.clone()), None);
    }

    // The note the owner is given beside a change to the declaration says why the engine that is running cannot use it
    // as the change leaves it, and is none where it can, where the change holds no declaration, or where the host
    // judges none. Milliseconds alone; the one test of the note's making.
    #[tokio::test]
    async fn the_note_beside_a_change_to_the_declaration_is_why_it_cannot_be_used_and_none_where_it_can() {
        use crate::file_changes::File;
        let good = declaration(&[]);
        let project = started_on(&good);
        // The judge is the one the acts and the rounds are given, as the refresh made it.
        let judging = project
            .cells
            .protecting
            .get()
            .judging
            .clone()
            .expect("the acts have a judge");
        assert!(project.cells.of.get().judging.is_some(), "the rounds have a judge");
        let words = crate::acts::asks().protected;
        let diff = b"@@ -1 +1 @@\n-old\n+new\n";
        let file = |path: &str| File::of(path, ("a", "b"), diff).expect("a change");
        let (declared, other) = (file(DECLARATION), file("AGENTS.md"));
        let usable = commit(&project.repo, Some(&good));
        let broken = commit(&project.repo, Some(&format!("{good}\n[nonsense]\nkey = 1\n")));
        let notes = crate::protected::notes(Some(&judging), &words, &[&declared, &other], &broken).await;
        assert_eq!(notes.keys().collect::<Vec<_>>(), [DECLARATION]);
        let note = &notes[DECLARATION];
        assert!(note.contains("nonsense"), "{note}");
        let said = crate::protected::notes(Some(&judging), &words, &[&declared], &usable).await;
        assert!(said.is_empty(), "{said:?}");
        let said = crate::protected::notes(Some(&judging), &words, &[&other], &broken).await;
        assert!(said.is_empty(), "no declaration is changed: {said:?}");
        let said = crate::protected::notes(None, &words, &[&declared], &broken).await;
        assert!(said.is_empty(), "no judge is given: {said:?}");
    }

    // What a work's change leaves of the declaration is judged as main's is: the commit that holds a table the engine
    // does not know gives why, one that holds a usable declaration gives none.
    #[tokio::test]
    async fn the_declaration_a_commit_holds_is_judged_as_main_s_is() {
        let good = declaration(&[]);
        let project = started_on(&good);
        let judging = Judging(project.inputs.clone());
        let usable = commit(&project.repo, Some(&good));
        assert_eq!(judging.unusable_at(&usable).await, None);
        let broken = commit(&project.repo, Some(&format!("{good}\n[nonsense]\nkey = 1\n")));
        let why = judging.unusable_at(&broken).await.expect("it cannot be used");
        assert!(why.contains("nonsense"), "{why}");
    }

    /// What the loop was told, each as it was told.
    #[derive(Debug, PartialEq)]
    enum Told {
        Read(store::DeclarationReading),
        Nightly(String, Vec<String>),
        Said(String, String),
        Unreadable(String, String),
    }

    /// The loop, as a test hears it.
    struct Recording(tokio::sync::mpsc::UnboundedSender<Told>);

    impl ToTheLoop for Recording {
        fn declaration_read(&self, read: store::DeclarationReading) {
            let _ = self.0.send(Told::Read(read));
        }

        fn nightly_declared(&self, project: &str, workflows: Vec<String>) {
            let _ = self.0.send(Told::Nightly(project.to_string(), workflows));
        }

        fn main_said(&self, project: &str, content: &str) {
            let _ = self.0.send(Told::Said(project.to_string(), content.to_string()));
        }

        fn main_unreadable(&self, project: &str, why: &str) {
            let _ = self.0.send(Told::Unreadable(project.to_string(), why.to_string()));
        }

        fn checkout_left(&self, _: &str, _: store::CheckoutLeft) {}
        fn work_observation(&self, _: store::WorkNumber, _: String, _: String) -> tokio::sync::oneshot::Receiver<()> {
            unreachable!()
        }
    }

    /// Takes what the loop is told into `seen`, up to and with the first that `last` holds of. Fails, saying what was
    /// told, where none is told within the time a start of git takes many times over, which is less than the stop the
    /// fast workflow gives a test, so that the failure says what was missing.
    async fn until(
        told: &mut tokio::sync::mpsc::UnboundedReceiver<Told>,
        seen: &mut Vec<Told>,
        last: impl Fn(&Told) -> bool,
    ) {
        let waited = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                let one = told.recv().await.expect("the loop is told");
                let done = last(&one);
                seen.push(one);
                if done {
                    break;
                }
            }
        })
        .await;
        assert!(waited.is_ok(), "what the loop waits for is not told: {seen:?}");
    }

    // A head the watch of main reads goes the whole way a project's wiring takes it: main is said to the loop in the
    // words the flows give, the declaration the head holds is read, and the nightly workflows it names and the reading
    // are told in that order; a declaration that cannot be used is told with why and names no workflows; and a head the
    // watch cannot read is told with why. The watch is the acts' own, over the project's repository, whose looks the
    // test asks for. Fails where a head is not given to the refresh, a reading or the workflows are not told, or main
    // is not said as the words say.
    #[tokio::test]
    async fn a_head_the_watch_reads_is_said_as_main_and_what_is_read_of_its_declaration_is_told_in_order() {
        let started = declaration_without_measurements(&["[ci.nightly]"]);
        let project = started_on(&started);
        let place = project.inputs.get().project.clone();
        let acts = crate::acts::Acts::new(
            Arc::new(crate::host::Local::new(place.clone(), "true".to_string())),
            place,
            project._dir.path().join("data"),
            "0a1b2c3d".to_string(),
            crate::acts::words(),
        );
        let (hears, mut told) = tokio::sync::mpsc::unbounded_channel();
        watching(
            ("example", "main", Some("{main} is at {head}".to_string())),
            (acts.watch(std::time::Duration::from_secs(3600)), &project.refresh),
            Arc::new(Recording(hears)),
        );
        let said = |head: &str| Told::Said("example".to_string(), format!("main is at {head}"));
        let mut seen = Vec::new();
        // The commit the engine started on is said and read for nothing.
        until(&mut told, &mut seen, |one| *one == said(&project.start)).await;
        assert_eq!(seen, [said(&project.start)]);
        // A declaration the engine can use, which names nightly workflows: they and the reading are told, in that order.
        let good = commit(&project.repo, Some(&declaration(&[])));
        acts.look_now();
        let mut seen = Vec::new();
        until(&mut told, &mut seen, |one| matches!(one, Told::Read(_))).await;
        let Some(Told::Read(read)) = seen.pop() else {
            panic!("a reading is told: {seen:?}");
        };
        assert_eq!(
            (read.project.as_str(), read.commit.as_str()),
            ("example", good.as_str())
        );
        assert_eq!((read.unusable, read.start), (None, false));
        let others: Vec<&Told> = seen.iter().filter(|one| !matches!(one, Told::Said(..))).collect();
        assert!(
            matches!(others.as_slice(), [Told::Nightly(project, workflows)] if project == "example" && !workflows.is_empty()),
            "the workflows come before the reading: {seen:?}"
        );
        assert!(
            seen.iter()
                .all(|one| *one == said(&project.start) || *one == said(&good) || matches!(one, Told::Nightly(..)))
        );
        // One that cannot be used is told with why, and names no workflows.
        let broken = commit(
            &project.repo,
            Some(&format!("{}\n[nonsense]\nkey = 1\n", declaration(&[]))),
        );
        acts.look_now();
        let mut seen = Vec::new();
        until(&mut told, &mut seen, |one| matches!(one, Told::Read(_))).await;
        let Some(Told::Read(read)) = seen.pop() else {
            panic!("a reading is told: {seen:?}");
        };
        assert_eq!(read.commit, broken);
        assert!(read.unusable.is_some_and(|why| why.contains("nonsense")));
        assert!(!seen.iter().any(|one| matches!(one, Told::Nightly(..))), "{seen:?}");
        // A head the watch cannot read is told with why.
        git(&project.repo, &["config", "core.pager", "less"]);
        acts.look_now();
        let mut seen = Vec::new();
        until(&mut told, &mut seen, |one| matches!(one, Told::Unreadable(..))).await;
        let Some(Told::Unreadable(of, why)) = seen.pop() else {
            panic!("the unread head is told: {seen:?}");
        };
        assert_eq!(of, "example");
        assert!(why.contains("core.pager"), "{why}");
    }

    // A reading of a declaration main gains, which the engine can use, replaces what each carrier takes of it: the paths
    // the project protects and its design tree with the words of the question about a change to them, the commands that
    // bring its lock files up to date, and the judge of the declarations a change leaves; the lock of the repository and
    // the turns of the works' steps are the project's own and stay the same ones; and what is done once the host holds
    // the declaration is done after it. Fails where a carrier keeps what it had, the project's locks are replaced, or
    // what follows is done before the host holds the new reading.
    #[tokio::test]
    async fn a_declaration_main_gains_replaces_what_each_carrier_takes_of_it_and_leaves_the_projects_own_locks() {
        let project = started_on(&declaration_without_measurements(&[]));
        let (protecting, locking) = (project.cells.protecting.get(), project.cells.locking.get());
        assert_eq!(protecting.paths, ["old/"]);
        assert!(protecting.words.is_none());
        assert!(locking.entries.is_empty());
        let base = declaration(&[]);
        let gained = format!(
            "{}\n[[lock]]\ncommand = \"cargo metadata --format-version 1 > /dev/null\"\nfiles = [\"extra/Cargo.lock\"]\n",
            base.replace("[protected]\npaths = [", "[protected]\npaths = [\"extra/\", ")
        );
        assert_ne!(
            gained, base,
            "the declaration has the protected paths the test adds one to"
        );
        let head = commit(&project.repo, Some(&gained));
        let refreshed = project.refresh.on_head(&head).await.expect("the declaration changed");
        assert_eq!(refreshed.reading.unusable, None);
        let protecting = project.cells.protecting.get();
        assert_eq!(
            protecting.paths.first().map(String::as_str),
            Some("extra/"),
            "{:?}",
            protecting.paths
        );
        assert!(
            protecting.paths.iter().any(|path| path == "flow/"),
            "{:?}",
            protecting.paths
        );
        assert!(!protecting.paths.iter().any(|path| path == "old/"));
        assert_eq!(protecting.tree, "design/");
        assert!(
            protecting.words.is_some(),
            "the question is asked in the declaration's words"
        );
        assert!(protecting.judging.is_some(), "a change to the declaration is judged");
        let after = project.cells.locking.get();
        assert_eq!(
            after.entries.last().map(|lock| lock.files.clone()),
            Some(vec!["extra/Cargo.lock".to_string()])
        );
        assert!(
            Arc::ptr_eq(&after.turns, &locking.turns),
            "the turns of the works' steps stay"
        );
        // The host holds the new reading when the machines are told, which reads what the host holds.
        assert_eq!(project.swapped.load(Ordering::SeqCst), 1);
        let told_at = project.told_at.lock().unwrap_or_else(PoisonError::into_inner).clone();
        assert_eq!(
            told_at,
            [Some(head)],
            "the machines are told once the host holds the reading"
        );
    }

    /// The repository's own declaration, which a project in its local repository cannot have a table of nightly workflows
    /// in, with the command that checks such a project.
    fn local_declaration(check: &str) -> String {
        format!("{}\n[local]\ncheck = \"{check}\"\n", declaration(&["[ci.nightly]"]))
    }

    // Settings put in force replace the project the rounds take with the project as they give it, and what the carriers of
    // the project share (the words of its commits, who they are by, the configuration its works may set) stays the one
    // they share: a change of the identity after it is seen through the project the rounds take. Fails where the project
    // the settings give, which holds none of them, replaces it whole.
    #[test]
    fn settings_put_in_force_replace_the_project_the_rounds_take_and_keep_what_the_carriers_share() {
        let first = local_declaration("true");
        let (_dir, repo, start) = repository_on(&first);
        let (settings, programs, beside, project, declared) = judged(&repo, false);
        let check = Swap::new(
            declared
                .declaration
                .local
                .as_ref()
                .expect("a [local] check")
                .check
                .clone(),
        );
        let mut live = project.clone();
        live.commits = beside.commits.clone();
        live.identity = crate::settings::Shared::new(settings.commits.clone());
        live.allowed = crate::settings::Shared::new(vec!["core.editor".to_string()]);
        let cells = Cells {
            project: Swap::new(live.clone()),
            of: Swap::new(OfDeclaration::of(
                &settings,
                &declared.beside,
                declared.declaration.clone(),
            )),
            protecting: Swap::new(Protecting::default()),
            locking: Swap::new(Locking::none()),
            host: HostCells::Local(check),
        };
        let refresh = Refresh::new(
            "example",
            (&settings, &programs, &beside, &[]),
            &project,
            cells.clone(),
            (Shown::of(Declarations::new()), Arc::new(service::SystemClock)),
            Box::new(|| {}),
            (&start, Some(first.clone()), true),
        );
        let mut given = project.clone();
        given.slots = given.slots.map(|slots| slots + 1);
        let mut changed = settings.clone();
        changed.agents.subagents.most += 1;
        changed.owner.language = "Another language".to_string();
        let named_before = cells.of.get().filling.named.clone();
        refresh.settle(&changed, &given);
        let filled = crate::system::filling(&changed, &beside, &declared.declaration);
        assert_eq!(
            cells.of.get().filling.named,
            filled.named,
            "what the texts name is of the new settings"
        );
        assert_ne!(
            cells.of.get().filling.named,
            named_before,
            "the language and the subagents are named"
        );
        let taken = cells.project.get();
        assert_eq!(
            taken.slots,
            project.slots.map(|slots| slots + 1),
            "the project the settings give"
        );
        assert_eq!(format!("{:?}", taken.commits), format!("{:?}", beside.commits));
        assert_eq!(*taken.identity.get(), settings.commits);
        assert_eq!(*taken.allowed.get(), ["core.editor".to_string()]);
        let identity = crate::settings::Identity {
            name: "Someone Else".to_string(),
            email: "else@example.com".to_string(),
        };
        live.identity.set(identity.clone());
        live.allowed.set(Vec::new());
        assert_eq!(
            *taken.identity.get(),
            identity,
            "the identity is the one the carriers share"
        );
        assert!(taken.allowed.get().is_empty(), "so is the allowed configuration");
    }

    // Settings put in force read a declaration, which starts git, only for a project they add: the keys of the
    // installation and of a project that go on are taken in place with no start of git in the repository of any project
    // that goes on, and a project added starts it in its own repository. The declaration a project that goes on has is
    // judged by the settings from the text the carriers hold, with no start of git either, and settings that leave it
    // unusable are refused saying the project and why, by `prepare` and by `unusable_under`, which the page's check
    // calls. Fails where a change taken in place reads the declaration of a project that goes on again (or looks for the
    // files main must hold), where a project added reads none, or where settings that leave a held declaration
    // unusable are put in force.
    #[tokio::test]
    async fn settings_put_in_force_judge_held_declarations_by_their_text_and_start_git_only_for_a_project_they_add() {
        use crate::git::tests::starts::{counted_under, made};
        let declared = local_declaration("true");
        let (dir, repo, _) = repository_on(&declared);
        let (mut settings, programs, beside, project, _) = judged(&repo, false);
        (settings.backup, settings.github_app) = (None, None);
        let data = dir.path().join("data");
        std::fs::create_dir(&data).expect("a data directory");
        let flows = vec![repo_flows::home(), repo_flows::deliver()];
        let tokens: Arc<dyn service::Tokens> = Arc::new(service::KeptTokens::new());
        let carried = crate::carrying::Carrying::start(settings.clone(), programs, &data, beside, &flows, Some(tokens))
            .expect("the carriers are made");
        let carrying = carried.carrying;
        let mut tuned = settings.clone();
        tuned.owner.language = "Another language".to_string();
        tuned.agents.env.push("ANOTHER_VARIABLE".to_string());
        let own = tuned.projects.get_mut("example").expect("the project");
        own.slots = own.slots.map(|slots| slots + 1);
        let (prepared, starts) = counted_under(&repo, async { carrying.prepare(tuned) }).await;
        prepared.expect("the settings can be put in force");
        made(&starts, &[]);
        // The declaration names a variable for the agents' command line, which the installation may own: settings that
        // give it to the installation leave the declaration unusable.
        let mut owned = settings.clone();
        owned.agents.env.push("RUSTUP_AUTO_INSTALL".to_string());
        let ((found, refused), starts) = counted_under(&repo, async {
            (carrying.unusable_under(&owned), carrying.prepare(owned.clone()).err())
        })
        .await;
        made(&starts, &[]);
        let said = |why: &str| why.contains("projects.example") && why.contains("RUSTUP_AUTO_INSTALL");
        assert!(found.iter().any(|why| said(why)), "{found:?}");
        let refused = refused.expect("settings that leave a declaration unusable cannot be put in force");
        assert!(said(&refused), "{refused}");
        let (other_dir, other, _) = repository_on(&declared);
        let mut added = settings.clone();
        let mut second = project.clone();
        second.repo = other.clone();
        added.projects.insert("second".to_string(), second);
        let ((prepared, in_the_first), in_the_second) = counted_under(&other, async {
            counted_under(&repo, async { carrying.prepare(added) }).await
        })
        .await;
        prepared.expect("the settings with a project added can be put in force");
        made(&in_the_first, &[]);
        assert!(
            !in_the_second.is_empty(),
            "the declaration of the project added is read from its main"
        );
        drop(other_dir);
    }

    // The command that checks a project in its local repository is the one its declaration gives, as main gains a new
    // one, and a declaration that cannot be used leaves it. Fails where the check is not replaced, or is by a declaration
    // that cannot be used.
    #[tokio::test]
    async fn a_declaration_main_gains_changes_the_command_that_checks_a_project_in_its_local_repository() {
        let first = local_declaration("true");
        let (_dir, repo, start) = repository_on(&first);
        let (settings, programs, beside, project, declared) = judged(&repo, false);
        let check = Swap::new(
            declared
                .declaration
                .local
                .as_ref()
                .expect("a [local] check")
                .check
                .clone(),
        );
        let cells = Cells {
            project: Swap::new(project.clone()),
            of: Swap::new(OfDeclaration::of(
                &settings,
                &declared.beside,
                declared.declaration.clone(),
            )),
            protecting: Swap::new(Protecting::default()),
            locking: Swap::new(Locking::none()),
            host: HostCells::Local(check.clone()),
        };
        let refresh = Refresh::new(
            "example",
            (&settings, &programs, &beside, &[]),
            &project,
            cells,
            (Shown::of(Declarations::new()), Arc::new(service::SystemClock)),
            Box::new(|| {}),
            (&start, Some(first.clone()), true),
        );
        assert_eq!(*check.get(), "true");
        let head = commit(&repo, Some(&local_declaration("cargo test")));
        let refreshed = refresh.on_head(&head).await.expect("the declaration changed");
        assert_eq!((refreshed.reading.unusable, refreshed.nightly), (None, None));
        assert_eq!(*check.get(), "cargo test");
        let broken = commit(
            &repo,
            Some(&format!("{}\n[nonsense]\nkey = 1\n", local_declaration("false"))),
        );
        let refused = refresh.on_head(&broken).await.expect("the declaration changed");
        assert!(refused.reading.unusable.is_some());
        assert_eq!(
            *check.get(),
            "cargo test",
            "a declaration that cannot be used changes nothing"
        );
    }
}
