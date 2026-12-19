//! The read-only check for measurements that may still take a machine after the engine starts again.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use service::{RecoveryCall, RecoveryRead};
use store::{Recovery, RecoveryTarget};

use super::fast::{HOSTED, RUN_CLOCK_MARGIN};
use super::{Api, GitHub, Named};
use crate::host::Failed;

impl<A: Api> GitHub<A> {
    pub(super) fn recovery_targets(&self, call: &RecoveryCall<'_>, named: &Named) -> Vec<Recovery> {
        let given = self.given();
        let Some(ci) = &given.ci else { return Vec::new() };
        let mut targets = BTreeSet::new();
        for asked in &named.measure {
            let Some(measure) = ci.measure.get(&asked.name) else {
                continue;
            };
            let saved = call
                .turns
                .iter()
                .filter(|turn| turn.measure == asked.name)
                .map(|turn| &turn.machine);
            for machine in measure.runners.iter().chain(saved) {
                if self.config.machines.is_engine_only(machine) {
                    targets.insert(RecoveryTarget {
                        project: call.project.to_string(),
                        workflow: measure.workflow.clone(),
                        branch: self.project.main.clone(),
                        machine: machine.clone(),
                    });
                }
            }
        }
        targets
            .into_iter()
            .map(|target| Recovery {
                target,
                work: call.work,
                halt: call.halt,
                since: call.since,
            })
            .collect()
    }

    pub(super) async fn recover_workflow(&self, recoveries: &[Recovery]) -> Result<RecoveryRead, Failed> {
        let Some(first) = recoveries.first() else {
            return Ok(RecoveryRead {
                runs: BTreeMap::new(),
                incomplete: None,
            });
        };
        let (workflow, branch) = (&first.target.workflow, &first.target.branch);
        let from = recoveries
            .iter()
            .map(|scope| scope.since)
            .min()
            .flatten()
            // default: a scope with no time its call began is bounded by none, so the read goes back to the start of
            // the history, which asks for more of it and never for less.
            .map_or(0, |began| began.0.saturating_sub(RUN_CLOCK_MARGIN.as_millis() as u64));
        let latest = self.looks.runs(&self.api, workflow, branch, Duration::ZERO).await?;
        let mut complete = latest.all || latest.runs.iter().any(|run| run.created <= from);
        let mut runs: BTreeMap<_, _> = latest.runs.into_iter().map(|run| (run.id, run)).collect();
        if !complete {
            let window = self.api.runs_since(workflow, branch, from).await?;
            complete = window.complete;
            runs.extend(window.runs.into_iter().map(|run| (run.id, run)));
        }
        let incomplete = if complete {
            None
        } else {
            // These reads find older live runs even when their call cannot look far enough back. A run can move
            // between states during the reads, so neither an empty nor a partial set proves absence.
            let live = self.api.nonterminal_runs(workflow, branch).await?;
            runs.extend(live.runs.into_iter().map(|run| (run.id, run)));
            Some(if live.complete {
                format!(
                    "GitHub's dispatch history for {workflow} on {branch} does not cover all possibly submitted runs"
                )
            } else {
                format!("GitHub's dispatch history and nonterminal lists for {workflow} on {branch} are incomplete")
            })
        };
        let runners = self.tuned().runners.clone();
        let mut active = BTreeMap::<_, BTreeSet<_>>::new();
        for run in runs.values().filter(|run| !run.completed) {
            let runner = run.title.rsplit_once(" on ").map(|(_, runner)| runner);
            let known = runner.is_some_and(|name| name == HOSTED || runners.iter().any(|r| r == name));
            for scope in recoveries {
                if !known || runner == Some(scope.target.machine.as_str()) {
                    active.entry(scope.target.machine.clone()).or_default().insert(run.id);
                }
            }
        }
        self.looks
            .remember_recovery(workflow, branch, runs.into_values().collect());
        Ok(RecoveryRead {
            runs: active,
            incomplete,
        })
    }

    pub(super) async fn recover_run(&self, id: u64) -> Result<(), Failed> {
        loop {
            let run = self.looks.run(&self.api, id, self.config.fast_poll).await?;
            if run.completed {
                return Ok(());
            }
            tokio::time::sleep(self.config.fast_poll).await;
        }
    }
}
