//! The looks at the runs of the project's workflows and at the jobs of a run, which every wait for a run of a workflow
//! shares: one look at a workflow's runs, or at a run's jobs, at a time, each sent with the entity tag of the last
//! answer, so that GitHub answers 304, which costs nothing against its limit on requests, where nothing changed since;
//! and an answer younger than a wait asks for is given to it as it is. What waiting costs GitHub's limit grows with how
//! often the runs of the workflows waited on, and their jobs, change, and not with how many waits there are or how long
//! they last.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use service::Clock;
use work::Time;

use super::api::{Api, Check, Jobs, Listed, Run};
use crate::host::Failed;

/// The last answer to a look at the runs of each workflow on each branch.
#[derive(Default)]
pub(super) struct Looks {
    of: Mutex<HashMap<(String, String), Shared>>,
    jobs: Mutex<HashMap<u64, SharedJobs>>,
}

/// What the last look at the runs of a workflow on a branch found, locked while a wait looks at them, so that one look
/// at a time is under way.
type Shared = Arc<tokio::sync::Mutex<Seen>>;

/// What the last look at the runs of a workflow on a branch found.
#[derive(Default)]
struct Seen {
    runs: Vec<Run>,
    /// The entity tag of the answer that gave the runs, which the next look sends.
    tag: Option<String>,
    /// When the last look was sent; none before the first.
    at: Option<Time>,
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
    at: Option<Time>,
}

/// The runs of a workflow as a look found them, and when that look was sent.
pub(super) struct Found {
    pub(super) runs: Vec<Run>,
    pub(super) at: Time,
}

impl Looks {
    /// The runs by hand of the workflow on the branch: as the last look found them, where it was sent less than
    /// `within` ago, so that a zero `within` asks for a look sent now; or else as a look sent now finds them. A wait
    /// that comes while another's look is under way is given that look's answer once it comes, where it is young
    /// enough.
    pub(super) async fn runs(
        &self,
        (api, clock): (&impl Api, &dyn Clock),
        workflow: &str,
        branch: &str,
        within: Duration,
    ) -> Result<Found, Failed> {
        let seen = {
            // default: a poisoned lock is taken over because the map of looks it guards is still sound, and a panic is
            // said elsewhere.
            let mut of = self.of.lock().unwrap_or_else(PoisonError::into_inner);
            let key = (workflow.to_string(), branch.to_string());
            of.entry(key).or_default().clone()
        };
        let mut seen = seen.lock().await;
        if let Some(at) = seen.at
            && time(clock)?.since(at) < within
        {
            return Ok(Found {
                runs: seen.runs.clone(),
                at,
            });
        }
        let sent = time(clock)?;
        match api.runs(workflow, branch, seen.tag.as_deref()).await? {
            Listed::Runs { runs, tag } => {
                seen.runs = runs;
                seen.tag = tag;
            }
            Listed::Unchanged => {}
        }
        seen.at = Some(sent);
        Ok(Found {
            runs: seen.runs.clone(),
            at: sent,
        })
    }

    /// The jobs of the run: as the last look found them, where it was sent less than `within` ago, so that a zero
    /// `within` asks for a look sent now; or else as a look sent now finds them.
    pub(super) async fn jobs(
        &self,
        (api, clock): (&impl Api, &dyn Clock),
        run: u64,
        within: Duration,
    ) -> Result<Vec<Check>, Failed> {
        let seen = {
            // default: a poisoned lock is taken over because the map of looks it guards is still sound.
            let mut of = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
            of.entry(run).or_default().clone()
        };
        let mut seen = seen.lock().await;
        if let Some(at) = seen.at
            && time(clock)?.since(at) < within
        {
            return Ok(seen.jobs.clone());
        }
        let sent = time(clock)?;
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

    /// Lets the look at the jobs of the run go, once nothing waits for it any more.
    pub(super) fn forget(&self, run: u64) {
        // default: a poisoned lock is taken over to let a look go from a sound map.
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner).remove(&run);
    }
}

/// The time the clock reads now; a clock that cannot be read is a refusal no wait mends.
pub(super) fn time(clock: &dyn Clock) -> Result<Time, Failed> {
    clock.now().map_err(Failed::refused)
}
