//! A step of a job that fails on a machine for several works, worked out from the works' readings of measurements and
//! stored nowhere else (principle `state-from-records`), and what the engine says of it.
//!
//! A measurement's job runs on a machine, and a step of it fails; the engine does not know what the step does, and no
//! reading says why it failed. What the records do say is where: the machine, the workflow, the job and the step. Where
//! two different works failed at one such place, with no job of the same measurement passing on the machine between a
//! failure and the newest one there, the step fails for more than one work, which one work's own change does not do
//! ([`judge`]). A pass between shows that the machine did the step in the meantime, so a failure that a pass came after is
//! no part of a fault that came later: a work's own failure after the machine was mended is not joined with the failures
//! before. The engine says a fault once, in an observation, and refuses to place a measurement that failed there on that
//! machine again while the observation is not handled (decision
//! `a-step-failing-for-several-works-on-a-machine-is-said-once-and-refused`).
//!
//! The place is told as one: the same step of the same job of the same workflow on the same machine, whichever
//! measurement of the workflow ran, since all of them go through the job's steps. What is refused is told by the
//! measurement's name: those whose latest job on the machine failed there. A pass after the newest failure lets its name
//! go and leaves the failures the fault is made of; where every name is let go, there is no fault. Two works are the least
//! that tells a fault of the place from one
//! work's own, and are no line drawn from a history: a stop on a failure's repeats is no health check (principle
//! `judged-by-own-history`). Two commits of two works that each fail to build at the same step look the same, so what is
//! said lists each failed job's work, commit and run, for whoever reads it to tell.

use std::collections::{BTreeMap, BTreeSet};

use flow::agents::{ObservedWords, fill};
use store::{MachineFaultKey, WorkNumber};
use work::Work;
use work::timed::Source;

/// How many characters of a commit are said.
const COMMIT_SAID: usize = 10;

/// A job of a measurement that failed at the step of a fault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub work: WorkNumber,
    /// The commit the measurement ran on, whole.
    pub commit: String,
    /// GitHub's number of the run, where the reading has it.
    pub run: Option<u64>,
    /// The measurement's name.
    pub measure: String,
    /// When the job was created, in milliseconds since 1970.
    pub created: u64,
}

/// A step of a job that fails on a machine for several works.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineFault {
    pub key: MachineFaultKey,
    /// Each job that failed there, up to the newest, that no job of the same measurement passed after on the machine, the
    /// earliest created first.
    pub failures: Vec<Failure>,
    /// The measurements the fault stands for: each that failed there and whose latest job on the machine failed there.
    pub measures: BTreeSet<String>,
}

impl MachineFault {
    /// When the newest failed job there was created, in milliseconds since 1970.
    pub fn newest(&self) -> u64 {
        self.failures
            .iter()
            .map(|failure| failure.created)
            .max()
            // default: a fault is made only of its failures, so it has one; the earliest time stands for none.
            .unwrap_or_default()
    }
}

/// A measurement that is not placed on a machine, as a request of `run_tests` is told: the measurement by its name, the
/// machine, the job and the step it failed at, and the observation that said it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NotPlaced {
    pub workflow: String,
    pub measure: String,
    pub machine: String,
    pub job: String,
    pub step: String,
    pub observation: u64,
}

/// What a job of a measurement came to on the machine, where it ran to a conclusion.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Came {
    Passed,
    /// Failed, at this job's step; none where the reading names no step.
    Failed(Option<(String, String)>),
}

/// Judges the faults that stand in the readings of measurements of the works of `project`, in the order of their
/// machine, workflow, job and step. A failed job whose reading names no machine, no time or no step says where it failed
/// nowhere, and is no part of any fault; neither is one created at or before the time `handled` says its place's fault
/// was last handled, which whoever handled it has taken in.
pub fn judge<'a>(
    project: &str,
    works: impl Iterator<Item = (WorkNumber, &'a Work)>,
    handled: &[(MachineFaultKey, u64)],
) -> Vec<MachineFault> {
    // What each measurement of a workflow came to on a machine, by when its job was created.
    let mut came: BTreeMap<(String, String, String), Vec<(u64, Came)>> = BTreeMap::new();
    let mut failures: BTreeMap<MachineFaultKey, Vec<Failure>> = BTreeMap::new();
    for (number, work) in works {
        for timed in &work.timed {
            let reading = &timed.reading;
            if reading.source != Source::Measure {
                continue;
            }
            for job in &reading.jobs {
                let (Some(passed), Some(machine), Some(created)) = (job.passed, job.machine.as_ref(), job.created_at)
                else {
                    continue;
                };
                let place = (reading.workflow.clone(), machine.clone(), reading.measure.clone());
                if passed {
                    came.entry(place).or_default().push((created, Came::Passed));
                    continue;
                }
                let step = job.failed_step.as_ref().map(|step| (job.name.clone(), step.clone()));
                came.entry(place)
                    .or_default()
                    .push((created, Came::Failed(step.clone())));
                let Some((job_name, step)) = step else {
                    continue;
                };
                let key = MachineFaultKey {
                    project: project.to_string(),
                    machine: machine.clone(),
                    workflow: reading.workflow.clone(),
                    job: job_name,
                    step,
                };
                failures.entry(key).or_default().push(Failure {
                    work: number,
                    commit: reading.commit.clone(),
                    run: reading.run,
                    measure: reading.measure.clone(),
                    created,
                });
            }
        }
    }
    let mut faults = Vec::new();
    for (key, mut failed) in failures {
        let newest = failed.iter().fold(0, |newest, failure| newest.max(failure.created));
        // A handled fault's failures were taken in by whoever handled it.
        if let Some((_, at)) = handled.iter().find(|(handled, _)| *handled == key) {
            failed.retain(|failure| failure.created > *at);
        }
        // A job of the same measurement that passed on the machine after a failure, up to the newest one there, shows the
        // step worked in between: that failure is of the time before the machine was mended.
        failed.retain(|failure| {
            let place = (key.workflow.clone(), key.machine.clone(), failure.measure.clone());
            !(came.get(&place).into_iter().flatten())
                .any(|(created, came)| *came == Came::Passed && failure.created < *created && *created <= newest)
        });
        failed.sort_by(|a, b| {
            (a.created, a.work, &a.measure, a.run, &a.commit).cmp(&(b.created, b.work, &b.measure, b.run, &b.commit))
        });
        let works: BTreeSet<WorkNumber> = failed.iter().map(|failure| failure.work).collect();
        if works.len() < 2 {
            continue;
        }
        let at_this_step = Some((key.job.clone(), key.step.clone()));
        let measures: BTreeSet<String> = (failed.iter())
            .map(|failure| failure.measure.clone())
            .filter(|measure| {
                let place = (key.workflow.clone(), key.machine.clone(), measure.clone());
                // The latest job of the name on the machine, a failure ordered after a pass of the same second, and of
                // two failures of the same second the one of the later step, so that the order of the readings does not
                // choose.
                let latest = (came.get(&place).into_iter().flatten())
                    .map(|(created, came)| (*created, came))
                    .max();
                latest.is_some_and(|(_, came)| *came == Came::Failed(at_this_step.clone()))
            })
            .collect();
        if measures.is_empty() {
            continue;
        }
        faults.push(MachineFault {
            key,
            failures: failed,
            measures,
        });
    }
    faults
}

/// The measurements the faults that stand keep from a machine, those whose latest observation (`unhandled`, with its
/// number) is not handled.
pub fn not_placed(faults: &[MachineFault], unhandled: &[(MachineFaultKey, u64)]) -> Vec<NotPlaced> {
    let mut refused = Vec::new();
    for fault in faults {
        let Some((_, observation)) = unhandled.iter().find(|(key, _)| *key == fault.key) else {
            continue;
        };
        for measure in &fault.measures {
            refused.push(NotPlaced {
                workflow: fault.key.workflow.clone(),
                measure: measure.clone(),
                machine: fault.key.machine.clone(),
                job: fault.key.job.clone(),
                step: fault.key.step.clone(),
                observation: *observation,
            });
        }
    }
    refused
}

/// What the engine says to the architect of a fault, as the title and the text of an observation, in the words of the
/// flow. `run_said` names a run of GitHub's number as the text does.
pub fn say(words: &ObservedWords, fault: &MachineFault, run_said: &dyn Fn(u64) -> String) -> (String, String) {
    let failed = (fault.failures.iter())
        .map(|failure| {
            let run = match failure.run {
                Some(run) => run_said(run),
                None => "not known".to_string(),
            };
            let commit: String = failure.commit.chars().take(COMMIT_SAID).collect();
            fill(
                &words.fault_failure,
                &[
                    ("work", &failure.work.to_string()),
                    ("measure", failure.measure.as_str()),
                    ("commit", commit.as_str()),
                    ("run", run.as_str()),
                ],
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let measures = fault.measures.iter().cloned().collect::<Vec<_>>().join(", ");
    let works = (fault.failures.iter())
        .map(|failure| failure.work)
        .collect::<BTreeSet<_>>()
        .len()
        .to_string();
    let slots = [
        ("machine", fault.key.machine.as_str()),
        ("workflow", fault.key.workflow.as_str()),
        ("job", fault.key.job.as_str()),
        ("step", fault.key.step.as_str()),
        ("works", works.as_str()),
        ("failed", failed.as_str()),
        ("measures", measures.as_str()),
    ];
    (fill(&words.fault_title, &slots), fill(&words.fault_text, &slots))
}
