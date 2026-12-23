//! Settings put in force while the engine runs: what the page's Save asks of the engine once it wrote the file
//! (decision a-save-puts-the-settings-in-force-at-once), and the tasks that follow each project's main and keep the
//! database's copies, which start and end as the settings add and take away projects and change where the copies go.
//!
//! One step of the loop puts the settings in force in everything that holds them, so that the loop gives no round and
//! takes no step on half of them: the carriers prepare what the settings need (a new project's declaration is read, a
//! host made) with nothing changed ([`carry::Carrying::prepare`]); the loop then checks that the settings take nothing
//! away from works that have not ended, puts them in every carrier and every page's cell, and hands the driver the new
//! policy and slots, as one step of its turn ([`service::Handle::apply_settings`]). Each cell is replaced in its turn
//! inside the step: a request or a task on another thread that reads two cells as the step runs can read one of the
//! old settings and one of the new, and a use that reads a cell takes it once, as it begins. An agents' round takes the
//! settings once, as the loop gives it, and keeps them to its end; the loop notes the application with the round as it
//! gives it ([`driver::Driver::round_given`]), so that what the round's carrier reports of it is kept under it. Only
//! after the step are the tasks of the projects added and taken away.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use service::{Application, Standing, Swap, Times};
use tokio::task::AbortHandle;

/// The runs of the nightly workflows that a kind of reading is kept of, by the project and the workflow.
type Runs = BTreeMap<(String, String), BTreeSet<u64>>;

/// What the carriers' watches of a project's main say to the loop, and what is kept of the nightly workflows' runs.
pub struct Watching {
    handle: service::Handle,
    /// What the block of main says as a watch reads its head, in the words its definition gives.
    main_says: Option<String>,
    /// The runs of each nightly workflow whose steps the store holds readings of, by the project and the workflow: the
    /// watch reads the others.
    kept_runs: Runs,
    /// The runs of each nightly workflow whose lists of tests the store holds.
    listed_runs: Runs,
    /// Where the starts of the nightly workflows the engine asks GitHub for are kept.
    starts: Arc<dyn carry::Starts>,
    /// The tasks of each project that is watched, by its name.
    tasks: Mutex<BTreeMap<String, Vec<AbortHandle>>>,
}

impl Watching {
    pub fn new(
        handle: service::Handle,
        main_says: Option<String>,
        (kept_runs, listed_runs): (Runs, Runs),
        starts: Arc<dyn carry::Starts>,
    ) -> Watching {
        Watching {
            handle,
            main_says,
            kept_runs,
            listed_runs,
            starts,
            tasks: Mutex::new(BTreeMap::new()),
        }
    }

    /// Starts the tasks that follow a project's main for the loop. The watch of each project's main writes, through the
    /// loop, the block of main of each work of its items: the check before a merge then runs again when main has moved
    /// since it passed. A head it cannot read is said to the loop as well, which keeps it for the owner's page. A project
    /// of the same name that was watched is no longer.
    pub fn watch(&self, watched: carry::ProjectWatch) {
        let carry::ProjectWatch {
            project,
            main,
            watch,
            line,
            nightly,
            refresh,
        } = watched;
        let handle = self.handle.clone();
        let mut tasks = Vec::new();
        // The nightly workflows the project's declaration names are read beside main, and the loop is told which they are,
        // so that what it kept of a workflow the declaration no longer names is not shown.
        if let Some(nightly) = nightly {
            handle.nightly_declared(&project, nightly.workflows.clone());
            let (says, steps, lists) = (handle.clone(), handle.clone(), handle.clone());
            // The steps the runs of the workflows that reported them measured are kept and judged where there are such.
            let of_project = |runs: &BTreeMap<(String, String), BTreeSet<u64>>| -> BTreeMap<String, BTreeSet<u64>> {
                (runs.iter())
                    .filter(|((of, _), _)| *of == project)
                    .map(|((_, workflow), runs)| (workflow.clone(), runs.clone()))
                    .collect()
            };
            let (kept, listed) = (of_project(&self.kept_runs), of_project(&self.listed_runs));
            let reading = nightly.run_reading(
                move |read| says.nightly(read),
                carry::Keeping::new(kept, move |run| steps.main_readings(run)),
                carry::Keeping::new(listed, move |list| lists.nightly_list(list)),
                self.starts.clone(),
            );
            tasks.push(tokio::spawn(reading).abort_handle());
        }
        // The first-parent commits of main, with the pull requests each came in by, and the commits of main not by the
        // installation's identity, are kept in memory for the owner's page: what the engine merged is told from what it
        // did not by them.
        let (lines, named) = (handle.clone(), project.clone());
        tasks.push(tokio::spawn(line.run(move |read| lines.main_line(&named, read))).abort_handle());
        // The project's declaration at each head is read again where it changed, in the order the heads come, and the
        // carriers go on with it where the engine can use it; the loop keeps what was read.
        tasks.push(carry::refresh::watching(
            (&project, &main, self.main_says.clone()),
            (watch, &refresh),
            Arc::new(handle),
        ));
        if let Some(before) = self.tasks().insert(project, tasks) {
            before.into_iter().for_each(|task| task.abort());
        }
    }

    /// Ends the tasks of a project the engine no longer carries.
    pub fn stop(&self, project: &str) {
        if let Some(tasks) = self.tasks().remove(project) {
            tasks.into_iter().for_each(|task| task.abort());
        }
    }

    /// The tasks of each project that is watched, by its name, for a test of what puts settings in force.
    #[cfg(test)]
    pub(crate) fn watched(&self) -> BTreeMap<String, Vec<AbortHandle>> {
        self.tasks().clone()
    }

    fn tasks(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Vec<AbortHandle>>> {
        // default: a poisoned lock holds a whole map, as each change of it is one insert or one remove.
        self.tasks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the pages read of the settings in force, which putting settings in force replaces.
pub struct Cells {
    /// The settings as JSON, which the page shows beside the file.
    pub running: Arc<Swap<serde_json::Value>>,
    /// The levels, the projects and the times the pages read.
    pub standing: Arc<Swap<Standing>>,
    /// How the copies of the database are kept, which the route of the copies tells.
    pub copies: Option<Arc<Swap<web::Copies>>>,
}

impl Cells {
    /// What the pages read of these settings, as they are put in force.
    pub fn of(settings: &carry::Settings, levels: service::Levels) -> Result<(serde_json::Value, Standing), String> {
        let running = serde_json::to_value(settings).map_err(|e| format!("the settings cannot be shown: {e}"))?;
        let (turn, queued, machine) = settings.wait.ms();
        let standing = Standing {
            levels: Arc::new(levels),
            projects: Arc::new(service::Projects::new(settings.projects.keys().cloned())),
            times: Times { turn, queued, machine },
        };
        Ok((running, standing))
    }
}

/// What puts settings in force in the engine that runs.
pub struct Applying {
    carrying: Arc<carry::Carrying>,
    handle: service::Handle,
    watching: Arc<Watching>,
    cells: Cells,
    data: PathBuf,
    /// The task that keeps the copies of the database.
    keeping: Mutex<Option<AbortHandle>>,
}

impl Applying {
    pub fn new(
        carrying: Arc<carry::Carrying>,
        handle: service::Handle,
        watching: Arc<Watching>,
        cells: Cells,
        data: PathBuf,
    ) -> Applying {
        Applying {
            carrying,
            handle,
            watching,
            cells,
            data,
            keeping: Mutex::new(None),
        }
    }

    /// What the carriers are put in force through.
    pub fn carrying(&self) -> &Arc<carry::Carrying> {
        &self.carrying
    }

    /// The data directory.
    pub fn data(&self) -> &std::path::Path {
        &self.data
    }

    /// The task that keeps the copies now, for a test of what puts settings in force.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> Option<AbortHandle> {
        // default: as in `keep`, a poisoned lock holds an optional handle.
        self.keeping.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Starts the task that keeps the copies, in place of the one that did.
    pub fn keep(&self, keeping: crate::running::Keeping) {
        let about = keeping.about();
        let task = keeping.run(self.handle.clone());
        if let Some(copies) = &self.cells.copies {
            copies.set(about);
        }
        // default: a poisoned lock holds an optional handle, which one assignment replaces.
        let mut held = self.keeping.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(before) = held.replace(task) {
            before.abort();
        }
    }

    /// Puts the settings of this text in force: why not, in words, where they cannot be. Nothing is changed where they
    /// cannot: what is prepared is dropped, and the loop's check refuses before anything is put in force.
    pub async fn apply(&self, text: String) -> Result<(), String> {
        let new = carry::Settings::read(&text, &crate::programs())?;
        let running = self.carrying.settings();
        // What keeps the copies is made before anything is put in force, so that a place the copies cannot go to is
        // found first; it is made again only where it changed.
        let works = crate::running::kept_works(&new.projects);
        let keeping = match new.backup != running.backup
            || new.github_app != running.github_app
            || works != crate::running::kept_works(&running.projects)
        {
            true => Some(crate::running::keeping(
                &self.data,
                new.backup.as_ref(),
                new.github_app.as_ref(),
                works,
            )?),
            false => None,
        };
        let carrying = self.carrying.clone();
        let for_prepare = new.clone();
        let prepared = tokio::task::spawn_blocking(move || carrying.prepare(for_prepare))
            .await
            .map_err(|e| format!("the settings could not be prepared: {e}"))??;
        let levels = new.levels()?;
        let (json, standing) = Cells::of(&new, levels)?;
        // What changed among the projects, which the commit leaves for the tasks to follow.
        let changed: Arc<Mutex<Option<carry::Changed>>> = Arc::default();
        let commit = {
            let (carrying, changed, running, standing_cell) = (
                self.carrying.clone(),
                changed.clone(),
                self.cells.running.clone(),
                self.cells.standing.clone(),
            );
            Box::new(move || {
                let (settled, made) = carrying.commit(prepared);
                running.set(json);
                standing_cell.set(standing);
                // default: a poisoned lock over what was left for the caller is taken over; it holds one value.
                *changed.lock().unwrap_or_else(PoisonError::into_inner) = Some(made);
                settled
            })
        };
        let check = {
            let carrying = self.carrying.clone();
            let new = new.clone();
            Box::new(move |judging: &service::Judging| {
                let kept = crate::running::kept_by(&carrying.settings(), &new, judging);
                let why: Vec<String> = kept.no_table.into_iter().chain(kept.taken).collect();
                match why.is_empty() {
                    true => Ok(()),
                    false => Err(why.join("; ")),
                }
            })
        };
        let application = Application { text, check, commit };
        self.handle
            .apply_settings(application)
            .await
            .map_err(|refusal| refusal.to_string())?;
        // default: as where it was put in, a poisoned lock over one value is taken over.
        let made = changed.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(made) = made {
            for project in &made.removed {
                self.watching.stop(project);
            }
            // What the engine read of the declarations it began to care for is kept by the loop, as what it reads after.
            for reading in made.readings {
                self.handle.declaration_read(reading);
            }
            for watched in made.added {
                self.watching.watch(watched);
            }
        }
        if let Some(keeping) = keeping {
            self.keep(keeping);
        }
        Ok(())
    }
}
