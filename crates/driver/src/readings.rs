//! What the readings of runs that every work's records hold come to, where a reader of it goes over the readings of many
//! works: kept as the works add readings, each taken in once, so that no reader needs the records of a work that
//! ended. A work's readings are only added to, so what was taken of a work is told by how many it held then.
//!
//! Of each project it keeps its newest fast requests ([`requests::Request`]), the times its fast runs gave each test
//! ([`timed::fast_medians`]), the steps of its runs on the newest commits of main ([`timed::steps_slower`]) and the
//! jobs of its measurements ([`crate::machine_fault`]); of each machine, the worst wait for a runner in each hour
//! ([`crate::load::queue_worst_waits`]) and what the jobs of the checks before merges took of it in each hour
//! ([`requests::cause`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use store::WorkNumber;
use work::timed::{Reading, Source};
use work::{Time, Work};

use crate::load::HOUR;
use crate::requests::{self, Request};
use crate::timed::{self, StepNames, StepsOf};

/// What the readings of every work come to.
#[derive(Default)]
pub(crate) struct Readings {
    /// The place in the works' changes up to which their readings have been taken in.
    pub(crate) seen: u64,
    /// How many readings of each work were taken in, and how many of its calls short of time.
    taken: BTreeMap<WorkNumber, (usize, usize)>,
    projects: BTreeMap<Option<String>, OfProject>,
    machines: BTreeMap<String, OfMachine>,
    names: StepNames,
    /// The runs taken in, by their numbers: what is counted of runs counts each once, however many readings of however
    /// many works read it, as the works before a failed lot's first failing one read the runs its search asked for.
    runs: HashSet<u64>,
}

/// What the readings of the works of a project come to.
#[derive(Default)]
pub(crate) struct OfProject {
    /// The newest fast requests, the oldest first.
    pub(crate) requests: Arc<Vec<Request>>,
    /// What the fast runs gave each test, by its name.
    pub(crate) times: BTreeMap<&'static str, Vec<u64>>,
    /// What is read of the steps of each run on the newest commits of main.
    pub(crate) steps: Vec<StepsOf>,
    /// The jobs of each reading of a measurement, with the work it is of.
    pub(crate) measured: Vec<(WorkNumber, Reading)>,
}

/// What the jobs of the works' runs took of a machine and waited for it, by the hour each job was created in.
#[derive(Default)]
struct OfMachine {
    /// The longest wait for a runner.
    waits: BTreeMap<u64, u64>,
    /// How long the jobs of the checks' own runs took.
    checks: BTreeMap<u64, u64>,
}

impl Readings {
    /// Takes in what the work's records hold beyond what was taken of it before.
    pub(crate) fn take(&mut self, number: WorkNumber, project: Option<&str>, work: &Work) {
        let taken = self.taken.entry(number).or_default();
        let from = *taken;
        let now = (work.timed.len(), work.short_of_time.len());
        if from == now {
            return;
        }
        *taken = now;
        let of = self.projects.entry(project.map(str::to_string)).or_default();
        timed::fast_times(work, from, &mut of.times);
        let mut new = Vec::new();
        for timed in work.timed.iter().skip(from.0) {
            let reading = &timed.reading;
            for job in &reading.jobs {
                if let (Some(machine), Some(created), Some(queued)) = (&job.machine, job.created_at, job.queued_millis)
                {
                    let of = self.machines.entry(machine.clone()).or_default();
                    let longest = of.waits.entry(created / HOUR).or_insert(queued);
                    *longest = (*longest).max(queued);
                }
            }
            if reading.source == Source::Measure {
                of.measured.push((number, jobs_alone(reading)));
            }
            if !reading.run.is_none_or(|run| self.runs.insert(run)) {
                continue;
            }
            if requests::is_request(reading) {
                let asked = requests::asked_of(work, &reading.asking);
                new.extend(Request::of(number, reading, asked));
            }
            of.steps.extend(StepsOf::of(reading, &mut self.names));
            // The check's own runs: the full workflows and the run of the checks the project runs first beside them, the
            // runs of the steps of a lot's search, and the full workflows it runs on main's head.
            if matches!(
                reading.source,
                Source::Full | Source::First | Source::Search | Source::MainFull | Source::Precheck
            ) {
                for job in &reading.jobs {
                    if let (Some(machine), Some(created), Some(millis)) = (&job.machine, job.created_at, job.millis) {
                        let of = self.machines.entry(machine.clone()).or_default();
                        *of.checks.entry(created / HOUR).or_default() += millis;
                    }
                }
            }
        }
        if !new.is_empty() {
            let kept = Arc::make_mut(&mut of.requests);
            kept.extend(new);
            requests::in_order(kept);
        }
        of.let_go();
    }

    /// What the readings of the works of the project come to; none where they hold none.
    pub(crate) fn of(&self, project: Option<&str>) -> Option<&OfProject> {
        self.projects.get(&project.map(str::to_string))
    }

    /// What is read of the steps of each run of every project, with the project.
    pub(crate) fn steps(&self) -> impl Iterator<Item = (Option<&str>, &StepsOf)> {
        (self.projects.iter()).flat_map(|(project, of)| of.steps.iter().map(|run| (project.as_deref(), run)))
    }

    /// The machines a job that waited for a runner ran on.
    pub(crate) fn machines(&self) -> impl Iterator<Item = &str> {
        self.machines.keys().map(String::as_str)
    }

    /// The worst wait for a runner that the machine's jobs had in each hour ([`crate::load::queue_worst_waits`]).
    pub(crate) fn worst_waits(&self, machine: &str) -> Vec<(Time, f64)> {
        (self.machines.get(machine).into_iter())
            .flat_map(|of| of.waits.iter())
            .map(|(hour, queued)| (Time(hour * HOUR), *queued as f64))
            .collect()
    }

    /// How long the jobs of the checks' own runs took of the machine in each hour, in milliseconds.
    pub(crate) fn of_checks(&self, machine: &str) -> BTreeMap<u64, u64> {
        self.machines
            .get(machine)
            .map(|of| of.checks.clone())
            // default: a machine no job of a check ran on was taken for no time by one.
            .unwrap_or_default()
    }
}

impl OfProject {
    /// Lets go of the steps of the runs on commits of main older than the newest [`timed::STEP_HISTORY`], over which no
    /// step is judged.
    fn let_go(&mut self) {
        let commits: BTreeSet<(u64, &str)> = self.steps.iter().map(StepsOf::stood).collect();
        let oldest =
            (commits.into_iter().rev().nth(timed::STEP_HISTORY - 1)).map(|(time, commit)| (time, commit.to_string()));
        if let Some((time, commit)) = oldest {
            self.steps.retain(|run| run.stood() >= (time, commit.as_str()));
        }
    }
}

/// The reading of a measurement with what its jobs came to alone.
fn jobs_alone(reading: &Reading) -> Reading {
    Reading {
        tests: Vec::new(),
        steps: Vec::new(),
        picked: None,
        measured_slice: None,
        base: None,
        ..reading.clone()
    }
}

#[cfg(test)]
mod tests {
    use decide::Seq;
    use work::Work;
    use work::timed::{Job, Reading, Source, Timed};

    use super::*;

    // A run two works read, as a run of a lot's search that the works before the failing one read again, took its
    // machine once. Fails where each work's readings count it.
    #[test]
    fn a_run_two_works_read_takes_its_machine_once() {
        let work_reading = |source| {
            let job = Job {
                name: "proof".to_string(),
                millis: Some(1_000),
                queued_millis: None,
                passed: Some(true),
                named_check: false,
                machine: Some("nuc".to_string()),
                runner: None,
                created_at: Some(0),
                failed_step: None,
                cut_off: false,
                stopped_step: None,
            };
            let mut work = Work::default();
            work.timed.push(Timed {
                at: Seq(1),
                reading: Reading {
                    asking: "run/1/round/1".to_string(),
                    source,
                    commit: "c".to_string(),
                    workflow: "proof.yml".to_string(),
                    again: 0,
                    slice: 0,
                    measure: String::new(),
                    base: None,
                    steps: Vec::new(),
                    run: Some(7),
                    picked: None,
                    jobs: vec![job],
                    tests: Vec::new(),
                    measured_slice: None,
                },
            });
            work
        };
        let mut readings = Readings::default();
        readings.take(WorkNumber(1), None, &work_reading(Source::Search));
        readings.take(WorkNumber(2), None, &work_reading(Source::Full));
        assert_eq!(readings.of_checks("nuc"), BTreeMap::from([(0, 1_000)]));
    }
}
