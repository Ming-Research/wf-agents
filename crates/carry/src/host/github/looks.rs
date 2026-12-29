//! The looks at the runs of the project's workflows, at one run by its number, and at the jobs of a run, which every
//! wait for a run of a workflow shares: one look at a workflow's latest runs, at a run, or at a run's jobs, at a time,
//! each sent with the entity tag of the last answer, so that GitHub answers 304, which costs nothing against its limit
//! on requests, where nothing changed since; and an answer younger than a wait asks for is given to it as it is. What
//! waiting costs GitHub's limit grows with how often the runs of the workflows waited on, and their jobs, change, and
//! not with how many waits there are or how long they last.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use super::api::{Api, Check, Jobs, Listed, One, Run, RunAt};
use crate::host::Failed;

/// The last answer to a look at the runs of each workflow on each branch.
#[derive(Default)]
pub(super) struct Looks {
    of: Mutex<HashMap<(String, String), Shared>>,
    one: Mutex<HashMap<RunAt, SharedOne>>,
    jobs: Mutex<HashMap<RunAt, SharedJobs>>,
    recovered: Mutex<HashMap<(String, String), Vec<Run>>>,
}

/// A wait's status and jobs are released even if the wait is cut short.
pub(super) struct ForgetRun<'a> {
    looks: &'a Looks,
    run: RunAt,
}

impl Drop for ForgetRun<'_> {
    fn drop(&mut self) {
        self.looks.forget(self.run);
    }
}

/// What the last look at the runs of a workflow on a branch found, locked while a wait looks at them, so that one look
/// at a time is under way.
type Shared = Arc<tokio::sync::Mutex<Seen>>;

/// What the last look at the runs of a workflow on a branch found.
#[derive(Default)]
struct Seen {
    runs: Vec<Run>,
    /// Whether the runs are every run there is.
    all: bool,
    /// The entity tag of the answer that gave the runs, which the next look sends.
    tag: Option<String>,
    /// When the last look was sent; none before the first.
    at: Option<Instant>,
}

/// What the last look at a run by its number found, locked while a wait looks at it.
type SharedOne = Arc<tokio::sync::Mutex<SeenOne>>;

/// What the last look at a run by its number found.
#[derive(Default)]
struct SeenOne {
    run: Option<Run>,
    /// The entity tag of the answer that gave the run, which the next look sends.
    tag: Option<String>,
    /// When the last look was sent; none before the first.
    at: Option<Instant>,
}

/// What the last look at the jobs of a run found, locked while a wait looks at them.
type SharedJobs = Arc<tokio::sync::Mutex<SeenJobs>>;

/// What the last look at the jobs of a run found.
#[derive(Default)]
struct SeenJobs {
    jobs: Vec<Check>,
    /// The entity tag of the answer that gave the jobs, which the next look sends.
    tag: Option<String>,
    /// When the last look was sent; none before the first.
    at: Option<Instant>,
}

/// The runs of a workflow as a look found them, and when that look was sent.
pub(super) struct Found {
    pub(super) runs: Vec<Run>,
    /// Whether they are every run there is.
    pub(super) all: bool,
    pub(super) at: Instant,
}

impl Looks {
    pub(super) fn remember_recovery(&self, workflow: &str, branch: &str, runs: Vec<Run>) {
        self.recovered
            .lock()
            // default: a poisoned lock is taken over because each match it holds is whole once it is inserted.
            .unwrap_or_else(PoisonError::into_inner)
            .insert((workflow.to_string(), branch.to_string()), runs);
    }

    /// Reuses a positive startup match once. An absent or cancelled match still takes the ordinary lookup path.
    pub(super) fn recovered(&self, workflow: &str, branch: &str, call: &str) -> Option<Vec<Run>> {
        // default: a poisoned lock is taken over because each match it holds is whole once it is inserted.
        let mut recovered = self.recovered.lock().unwrap_or_else(PoisonError::into_inner);
        if recovered.is_empty() {
            return None;
        }
        let key = (workflow.to_string(), branch.to_string());
        let runs = recovered.get_mut(&key)?;
        let (mine, rest) = std::mem::take(runs)
            .into_iter()
            .partition::<Vec<_>, _>(|run| run.title.contains(call));
        if rest.is_empty() {
            recovered.remove(&key);
        } else {
            *runs = rest;
        }
        mine.iter().any(|run| !run.cancelled()).then_some(mine)
    }

    /// The latest runs by hand of the workflow on the branch: as the last look found them, where it was sent less than
    /// `within` ago, so that a zero `within` asks for a look sent now; or else as a look sent now finds them. A wait
    /// that comes while another's look is under way is given that look's answer once it comes, where it is young
    /// enough.
    pub(super) async fn runs(
        &self,
        api: &impl Api,
        workflow: &str,
        branch: &str,
        within: Duration,
    ) -> Result<Found, Failed> {
        self.runs_counting_wait(api, workflow, branch, within, None).await
    }

    /// Adds time spent waiting for another listing of this workflow and branch to `waited`.
    pub(super) async fn runs_counting_wait(
        &self,
        api: &impl Api,
        workflow: &str,
        branch: &str,
        within: Duration,
        waited: Option<&mut Duration>,
    ) -> Result<Found, Failed> {
        let seen = {
            // default: a poisoned lock is taken over because the map of looks it guards is still sound, and a panic is
            // said elsewhere.
            let mut of = self.of.lock().unwrap_or_else(PoisonError::into_inner);
            let key = (workflow.to_string(), branch.to_string());
            of.entry(key).or_default().clone()
        };
        let queued = waited.as_ref().map(|_| Instant::now());
        let mut seen = seen.lock().await;
        if let Some((waited, queued)) = waited.zip(queued) {
            *waited += queued.elapsed();
        }
        if let Some(at) = seen.at
            && at.elapsed() < within
        {
            return Ok(Found {
                runs: seen.runs.clone(),
                all: seen.all,
                at,
            });
        }
        let sent = Instant::now();
        match api.runs(workflow, branch, seen.tag.as_deref()).await? {
            Listed::Runs { runs, all, tag } => {
                seen.runs = runs;
                seen.all = all;
                seen.tag = tag;
            }
            Listed::Unchanged => {}
        }
        seen.at = Some(sent);
        Ok(Found {
            runs: seen.runs.clone(),
            all: seen.all,
            at: sent,
        })
    }

    /// The run of this number: as the last look found it, where it was sent less than `within` ago, so that a zero
    /// `within` asks for a look sent now; or else as a look sent now finds it.
    pub(super) async fn run(&self, api: &impl Api, id: impl Into<RunAt>, within: Duration) -> Result<Run, Failed> {
        let id = id.into();
        let seen = {
            // default: a poisoned lock is taken over because the map of looks it guards is still sound.
            let mut one = self.one.lock().unwrap_or_else(PoisonError::into_inner);
            one.entry(id).or_default().clone()
        };
        let mut seen = seen.lock().await;
        if let Some(at) = seen.at
            && let Some(run) = &seen.run
            && at.elapsed() < within
        {
            return Ok(run.clone());
        }
        let sent = Instant::now();
        match api.one_run(id, seen.tag.as_deref()).await? {
            One::Run { run, tag } => {
                if run.id != id.id {
                    return Err(Failed::passing(format!(
                        "GitHub returned run {} when asked for run {}.",
                        run.id, id.id
                    )));
                }
                seen.run = Some(run);
                seen.tag = tag;
            }
            One::Unchanged => {}
        }
        seen.at = Some(sent);
        // An answer that the run is unchanged is given to a look that sent the tag of an answer that gave it.
        seen.run.clone().ok_or_else(|| {
            Failed::from(format!(
                "GitHub answered the look at run {id:?} as unchanged, with no run to give"
            ))
        })
    }

    /// The jobs of the run: as the last look found them, where it was sent less than `within` ago, so that a zero
    /// `within` asks for a look sent now; or else as a look sent now finds them.
    pub(super) async fn jobs(
        &self,
        api: &impl Api,
        run: impl Into<RunAt>,
        within: Duration,
    ) -> Result<Vec<Check>, Failed> {
        let run = run.into();
        let seen = {
            // default: a poisoned lock is taken over because the map of looks it guards is still sound.
            let mut of = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
            of.entry(run).or_default().clone()
        };
        let mut seen = seen.lock().await;
        if let Some(at) = seen.at
            && at.elapsed() < within
        {
            return Ok(seen.jobs.clone());
        }
        let sent = Instant::now();
        match api.jobs(run, seen.tag.as_deref()).await? {
            Jobs::Listed { jobs, tag } => {
                seen.jobs = jobs;
                seen.tag = tag;
            }
            Jobs::Unchanged => {}
        }
        seen.at = Some(sent);
        Ok(seen.jobs.clone())
    }

    /// Releases the run's status and jobs when the wait ends or is dropped.
    pub(super) fn forget_on_drop(&self, run: RunAt) -> ForgetRun<'_> {
        ForgetRun { looks: self, run }
    }

    /// Lets the looks at the run and at its jobs go, once nothing waits for them any more.
    pub(super) fn forget(&self, run: impl Into<RunAt>) {
        let run = run.into();
        // default: a poisoned lock is taken over to let a look go from a sound map.
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner).remove(&run);
        // default: a poisoned lock is taken over to let a look go from a sound map.
        self.one.lock().unwrap_or_else(PoisonError::into_inner).remove(&run);
    }
}
