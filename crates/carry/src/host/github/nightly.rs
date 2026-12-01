//! The nightly workflows of a project (`[ci.nightly]` of its declaration): workflows its schedule runs on main, such as a
//! full run of the checks that are not worth running before every merge. The engine only reads them. Every
//! [`NIGHTLY_EVERY`], and once as it starts, it asks GitHub for the latest runs of each workflow on main (one request
//! each, which GitHub answers as unchanged, at no cost against its limit, where no run began or ended since), and says
//! what they come to ([`NightlyRead`]): never anything of main's other CI, and never a run of its own.
//!
//! What the runs come to ([`classify`]) is judged by the runs' own history, with no threshold of the engine's:
//!
//! - The latest run that judged anything decides: one that failed, timed out or could not start makes the workflow
//!   failed, whatever ran after it and judged nothing (a cancelled or skipped run); one that passed makes it passed, but
//!   where a run after it ended without judging, nothing is known of the code now, which is said as the workflow not
//!   having run as it usually does.
//! - A workflow that passed is passed only while its latest run began no longer ago than the longest gap between its
//!   recent runs; later than that it has not run as it usually does. With one run there is no gap to compare, and its
//!   pace is not known. A workflow that never ran, or whose runs have none ended yet, has not run as it usually does.
//! - A request GitHub did not answer says why, and whether the cause passes by itself.
//!
//! Of a run that failed the engine reads once what failed: the jobs that failed, the end of what the step that failed a
//! job with no failed test of its own printed, and the tests that failed, from the JUnit files the run uploaded in the
//! artifact the declaration names, which the workflow reports as the fast and the full workflows do. Where the run
//! uploaded none the engine reads, that is said, never taken for a run with no failed test.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use flow::agents::CiNightly;
use service::Clock;
use store::{
    NightlyFound, NightlyJob, NightlyRead, NightlyRun, NightlyState, NightlyTest, NightlyTests, NightlyUnbuilt,
};
use work::Time;

use super::api::{Api, Latest, Outcome, Past};
use super::fast::{StepEnd, unexplained};
use super::{GitHub, results};
use crate::acts::failing::told;

/// How often the latest runs of a nightly workflow are read. A run of a workflow every night is known within an hour of
/// its end, so that a red night is known the day it happens, and a day costs GitHub's limit at most 24 requests for each
/// workflow, as few where GitHub answers that nothing changed.
pub const NIGHTLY_EVERY: Duration = Duration::from_secs(3600);

/// The most jobs and tests of a failed run whose names are kept: the rest are counted, not named.
const KEPT: usize = 200;

/// The most characters of why a request failed that are kept.
const WHY_KEPT: usize = 300;

/// A run of a workflow, by the verdict its conclusion gives.
enum Judgment {
    /// It passed.
    Passed,
    /// It failed, timed out or could not start: the code or the workflow is wrong.
    Failed,
    /// It judged nothing, with GitHub's word for how it ended: it was cancelled or skipped, say.
    Nothing(String),
}

fn judgment(run: &Past) -> Judgment {
    match run.conclusion.as_deref() {
        Some("success") => Judgment::Passed,
        Some("failure" | "timed_out" | "startup_failure") => Judgment::Failed,
        Some(other) => Judgment::Nothing(other.to_string()),
        None => Judgment::Nothing("without a conclusion".to_string()),
    }
}

/// What the latest runs of a workflow come to.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Verdict {
    pub(super) state: NightlyState,
    /// The run it rests on: the run that failed, the run that passed, or for a workflow that has not run as it usually
    /// does the latest run of any kind; none where it never ran.
    pub(super) run: Option<Past>,
    pub(super) why: Option<String>,
}

fn not_run(newest: Option<&Past>, why: String) -> Verdict {
    Verdict {
        state: NightlyState::NotRun,
        run: newest.cloned(),
        why: Some(why),
    }
}

/// What the runs of a workflow on a branch, as GitHub lists them, come to at the time `now`, in milliseconds since 1970.
/// Pure: it knows nothing but the runs and the time.
pub(super) fn classify(runs: &[Past], now: u64, branch: &str) -> Verdict {
    let mut runs: Vec<&Past> = runs.iter().collect();
    runs.sort_by_key(|run| std::cmp::Reverse(run.id));
    let Some(&newest) = runs.first() else {
        return not_run(None, format!("it has no run on {branch}"));
    };
    let mut nothing: Vec<String> = Vec::new();
    for run in runs.iter().copied().filter(|run| run.completed) {
        match judgment(run) {
            Judgment::Failed => {
                return Verdict {
                    state: NightlyState::Failed,
                    run: Some(run.clone()),
                    why: None,
                };
            }
            Judgment::Passed if nothing.is_empty() => return pace(&runs, run, now),
            Judgment::Passed => {
                return not_run(
                    Some(newest),
                    format!(
                        "its latest runs on {branch} did not judge the code ({}), and the run before them passed",
                        nothing.join(", ")
                    ),
                );
            }
            Judgment::Nothing(how) if !nothing.contains(&how) => nothing.push(how),
            Judgment::Nothing(_) => {}
        }
    }
    let why = if nothing.is_empty() {
        format!("none of its runs on {branch} has ended yet")
    } else {
        format!(
            "its latest runs on {branch} did not judge the code ({})",
            nothing.join(", ")
        )
    };
    not_run(Some(newest), why)
}

/// Whether a workflow whose latest run that judged anything passed has run as it usually does: its latest run, of any
/// kind, began no longer ago than the longest gap between the starts of its runs. With no such gap, its pace is not
/// known.
fn pace(runs: &[&Past], passed: &Past, now: u64) -> Verdict {
    let mut starts: Vec<u64> = runs.iter().map(|run| run.started).collect();
    starts.sort_unstable_by(|a, b| b.cmp(a));
    // Two runs that began in the same second say nothing of a pace.
    let longest = (starts.windows(2))
        .map(|pair| pair[0] - pair[1])
        .filter(|gap| *gap > 0)
        .max();
    let (Some(&latest), Some(longest)) = (starts.first(), longest) else {
        return Verdict {
            state: NightlyState::CadenceUnknown,
            run: Some(passed.clone()),
            why: None,
        };
    };
    if now.saturating_sub(latest) > longest {
        return not_run(
            runs.first().copied(),
            format!(
                "its latest run began longer ago than the longest gap between its recent runs, {}",
                gap(longest)
            ),
        );
    }
    Verdict {
        state: NightlyState::Passed,
        run: Some(passed.clone()),
        why: None,
    }
}

/// A time of this many milliseconds in days, hours and minutes, as `1d 1h`.
fn gap(millis: u64) -> String {
    let minutes = millis / 60_000;
    let parts = [(minutes / 1440, "d"), (minutes % 1440 / 60, "h"), (minutes % 60, "m")];
    let said: Vec<String> = (parts.iter())
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n}{unit}"))
        .collect();
    if said.is_empty() {
        "under a minute".to_string()
    } else {
        said.join(" ")
    }
}

/// The words on one line, cut at [`WHY_KEPT`] characters.
fn one_line(words: &str) -> String {
    let line: Vec<&str> = words.split_whitespace().collect();
    let line = line.join(" ");
    match line.char_indices().nth(WHY_KEPT) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

fn run_of(run: &Past, at: u64) -> NightlyRun {
    NightlyRun {
        id: run.id,
        url: run.url.clone(),
        commit: run.commit.clone(),
        at: Time(at),
    }
}

/// What the engine keeps between its readings of one workflow.
#[derive(Default)]
struct Seen {
    /// The runs the last answer gave, and the entity tag it gave, which the next request sends.
    runs: Vec<Past>,
    tag: Option<String>,
    /// What was read of why a run failed, by the run's number, and whether all of it was: a read that GitHub's limit,
    /// its own fault or the network cut short is read again at the next reading.
    detail: Option<(u64, NightlyFound, bool)>,
}

/// The watch of a project's nightly workflows: it reads each of them as it starts and every [`NIGHTLY_EVERY`], saying
/// each reading as it makes it, for the loop to keep where it differs from the one before.
pub struct Nightly {
    /// The workflows the project's declaration names.
    pub workflows: Vec<String>,
    run: Box<dyn FnOnce(Say) -> Watching + Send>,
}

/// What the watch says what it read to.
type Say = Box<dyn Fn(NightlyRead) + Send + Sync>;

/// The watch under way.
type Watching = Pin<Box<dyn Future<Output = ()> + Send>>;

impl Nightly {
    /// Reads until the process ends, saying each reading to `say`.
    pub async fn run(self, say: impl Fn(NightlyRead) + Send + Sync + 'static) {
        (self.run)(Box::new(say)).await;
    }
}

impl<A: Api> GitHub<A> {
    /// The watch of the nightly workflows of this project, named `project`, reading every `every` by the time `clock`
    /// tells; none where its declaration names none.
    pub fn nightly(host: &Arc<GitHub<A>>, project: &str, clock: Arc<dyn Clock>, every: Duration) -> Option<Nightly> {
        let declared = host.config.ci.as_ref()?.nightly.clone()?;
        let workflows = declared.workflows.clone();
        let (host, project) = (host.clone(), project.to_string());
        Some(Nightly {
            workflows,
            run: Box::new(move |say| {
                Box::pin(async move { host.watch_nightly(&project, &declared, clock, every, say).await })
            }),
        })
    }

    async fn watch_nightly(
        &self,
        project: &str,
        nightly: &CiNightly,
        clock: Arc<dyn Clock>,
        every: Duration,
        say: Say,
    ) {
        let mut seen: BTreeMap<String, Seen> = BTreeMap::new();
        let mut failing: Option<String> = None;
        loop {
            match clock.now() {
                Ok(now) => {
                    failing = None;
                    for workflow in &nightly.workflows {
                        let seen = seen.entry(workflow.clone()).or_default();
                        say(self.read_nightly(project, workflow, nightly, seen, now).await);
                    }
                }
                Err(why) if failing.as_ref() != Some(&why) => {
                    eprintln!("The nightly workflows of {project} could not be read: {why}");
                    failing = Some(why);
                }
                // default: a failure of the clock the same as the one said last is said once, and not again each hour.
                Err(_) => {}
            }
            tokio::time::sleep(every).await;
        }
    }

    /// One reading of the nightly workflow of the project at the time `now`.
    async fn read_nightly(
        &self,
        project: &str,
        workflow: &str,
        nightly: &CiNightly,
        seen: &mut Seen,
        now: Time,
    ) -> NightlyRead {
        let branch = &self.project.main;
        match self.api.latest_runs(workflow, branch, seen.tag.as_deref()).await {
            Ok(Latest::Runs { runs, tag }) => {
                seen.runs = runs;
                seen.tag = tag;
            }
            Ok(Latest::Unchanged) => {}
            Err(failed) => {
                let failed = told(failed);
                // What passes by itself: GitHub's limit, its own fault, the network. A refusal does not.
                let held = failed.hindrance.is_some() || matches!(failed.kind, Some(decide::run::Failure::Passing));
                return NightlyRead {
                    project: project.to_string(),
                    workflow: workflow.to_string(),
                    read_at: now,
                    state: NightlyState::Unreadable,
                    run: None,
                    why: Some(one_line(&failed.why)),
                    held,
                    found: None,
                };
            }
        }
        let verdict = classify(&seen.runs, now.0, branch);
        let found = match (verdict.state, &verdict.run) {
            (NightlyState::Failed, Some(run)) => match &seen.detail {
                Some((id, found, true)) if *id == run.id => Some(found.clone()),
                _ => {
                    let (found, whole) = self.failure_of(run, &nightly.results).await;
                    seen.detail = Some((run.id, found.clone(), whole));
                    Some(found)
                }
            },
            _ => None,
        };
        let at = |run: &Past| match verdict.state {
            // default: a run that has not ended has no end, and is dated by when it began, as the table's `at` says.
            NightlyState::Failed => run.ended.unwrap_or(run.started),
            _ => run.started,
        };
        NightlyRead {
            project: project.to_string(),
            workflow: workflow.to_string(),
            read_at: now,
            state: verdict.state,
            run: verdict.run.as_ref().map(|run| run_of(run, at(run))),
            why: verdict.why,
            held: false,
            found,
        }
    }

    /// Why a run of a nightly workflow failed, as far as it can be read: the jobs that failed, the end of what the step
    /// that failed each of them with no failed test of its own printed, and the tests, as the JUnit files in the
    /// artifact `results` say; and whether all of it was read, which it is not where GitHub's limit, its own fault or
    /// the network kept some of it from being read for now.
    async fn failure_of(&self, run: &Past, results_name: &str) -> (NightlyFound, bool) {
        let mut whole = true;
        let jobs = self
            .looks
            .jobs((&self.api, &*self.config.clock), run.id, Duration::ZERO)
            .await;
        self.looks.forget(run.id);
        let (jobs, jobs_unread) = match jobs {
            Ok(jobs) => (jobs, None),
            Err(failed) => {
                let failed = told(failed);
                whole &= failed.hindrance.is_none();
                (Vec::new(), Some(one_line(&failed.why)))
            }
        };
        let read = match self.api.artifact(run.id, results_name).await {
            Ok(Some(files)) => results::read(&files).map_err(|why| format!("the artifact {results_name}: {why}")),
            Ok(None) => Err(format!("the run uploaded no artifact {results_name}")),
            Err(failed) => {
                let failed = told(failed);
                whole &= failed.hindrance.is_none();
                Err(format!(
                    "the artifact {results_name} could not be fetched: {}",
                    one_line(&failed.why)
                ))
            }
        };
        let without_a_test: Vec<u64> = unexplained(&jobs, &read).map(|job| job.id).collect();
        let ends = match self.step_ends(&jobs, &without_a_test).await {
            Ok(ends) => ends,
            Err(failed) => {
                // GitHub's limit, its own fault or the network keeps the logs from being read for now: each job says so
                // until the next reading reads them.
                whole = false;
                let why = told(failed).why;
                (without_a_test.iter())
                    .map(|&job| StepEnd {
                        job,
                        said: Err(why.clone()),
                    })
                    .collect()
            }
        };
        let failed_jobs: Vec<NightlyJob> = (jobs.iter())
            .filter(|job| matches!(job.outcome, Outcome::Failed(_)))
            .take(KEPT)
            .map(|job| NightlyJob {
                name: job.name.clone(),
                url: job.url.clone(),
                tail: (ends.iter().find(|end| end.job == job.id)).map(|end| match &end.said {
                    Ok(said) => said.clone(),
                    Err(why) => format!("its log could not be read: {}", one_line(why)),
                }),
            })
            .collect();
        let tests = match &read {
            Ok(read) => {
                let failed: Vec<&results::Case> = (read.cases.iter())
                    .filter(|case| case.outcome == results::Outcome::Failed)
                    .collect();
                let over = failed.len().saturating_sub(KEPT) + read.unbuilt.len().saturating_sub(KEPT);
                NightlyTests::Read {
                    failed: (failed.iter())
                        .take(KEPT)
                        .map(|case| NightlyTest {
                            unit: case.test.unit.clone(),
                            name: case.test.name.clone(),
                        })
                        .collect(),
                    unbuilt: (read.unbuilt.iter())
                        .take(KEPT)
                        .map(|unit| NightlyUnbuilt {
                            unit: unit.unit.clone(),
                            why: unit.why.clone(),
                        })
                        .collect(),
                    more: over as u64,
                }
            }
            Err(why) => NightlyTests::Unread(one_line(why)),
        };
        (
            NightlyFound {
                jobs: failed_jobs,
                jobs_unread,
                tests,
            },
            whole,
        )
    }
}
