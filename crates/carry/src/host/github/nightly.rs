//! The nightly workflows of a project (`[ci.nightly]` of its declaration): workflows a clock runs on main, such as a full
//! run of the checks that are not worth running before every merge. The project's schedule runs them, but for those its
//! declaration names in `start_every`, which the engine starts itself (below). Every [`NIGHTLY_EVERY`], and once as it
//! starts, it asks GitHub for the latest runs of each workflow on main (one request each, which GitHub answers as
//! unchanged, at no cost against its limit, where no run began or ended since), and says what they come to
//! ([`NightlyRead`]): never anything of main's other CI. Of a workflow that has not run as usual it also asks GitHub for
//! the state, and reads when its schedule first makes a run due, from the schedule main had since it last added the file,
//! each version of it counted from the time main took it.
//!
//! What the runs come to ([`classify`]) is judged by the runs' own history, with no threshold of the engine's:
//!
//! - The latest run that judged anything decides: one that failed, timed out or could not start makes the workflow
//!   failed, whatever ran after it and judged nothing (a cancelled or skipped run); one that passed makes it passed, but
//!   where a run after it ended without judging, nothing is known of the code now, which is said as the workflow not
//!   having run as it usually does.
//! - A workflow that passed, that the engine does not start and whose file on main names cron lines, has not run as it
//!   usually does once the second time they name after its latest run began, or after main took those lines where that
//!   is later, has passed ([`classify_scheduled`]): one scheduled run GitHub makes late or drops is waited for.
//! - Any other workflow that passed is passed only while its latest run began no longer ago than the longest gap between
//!   its recent runs, or than the time the declaration says the engine starts it after; later than that it has not run as
//!   it usually does. With one run there is no gap to compare, and its pace is not known, unless the engine starts it. A
//!   workflow that has not run as usual by these rules is asked its state on GitHub: one turned off by hand is off; an
//!   active one with no run whose first scheduled run is not yet due is not due; any other has not run as it usually
//!   does, with its state named where it is not active (`settle`).
//! - A request GitHub did not answer says why, and whether the cause passes by itself.
//!
//! Of a run that failed the engine reads once what failed: the jobs that failed, the end of what the step that failed a
//! job with no failed test of its own printed, and the tests that failed, from the JUnit files the run uploaded in the
//! artifact the declaration names, which the workflow reports as the fast and the full workflows do. Where the run
//! uploaded none the engine reads, that is said, never taken for a run with no failed test.
//!
//! Of a workflow the declaration says lists the project's tests (`tests`), the engine also reads, once for each run that
//! ended, the tests the run ran, from the same artifact, and keeps them as the run's list ([`NightlyList`]) where the
//! list is whole: no unit left unbuilt and no job that failed with no test to say why. A run that is not whole is red,
//! and its failure says what is missing; a run whose artifact cannot be read is said as a run whose steps cannot be.
//!
//! Of a workflow the declaration says the engine starts (`start_every`), the engine also starts it on main, with no
//! input, where it is due ([`start_due`]): its latest run, of any kind, began that long ago and none is under way, or the
//! latest run failed with no failed test or unbuilt unit to say why and the run before it did not fail, which the run's
//! failure, read as above, tells. A start is kept in the store before it is sent ([`Starts`]) under the number of the run
//! it was due after, and kept again once answered: a start so kept is not made again, whether the engine stopped
//! before the answer or not, and a request that did not succeed is tried again at the next reading. Its run is a run of
//! the workflow like any other, which the reading goes on to judge.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use flow::agents::{CiNightly, RunWords, fill};
use service::Clock;
use store::{
    Listed, ListedOutcome, MainReadings, NightlyFound, NightlyJob, NightlyList, NightlyRead, NightlyRun, NightlyStart,
    NightlyState, NightlyTest, NightlyTests, NightlyUnbuilt, StartAnswer,
};
use work::Time;
use work::timed::{Base, Reading, Source, Step};

use super::api::{Api, Artifact, Check, Latest, Outcome, Past};
use super::fast::{StepEnd, job_passed, machine_of, unexplained, work_line};
use super::schedule::{first_at_or_after, utc_minute};
use super::workflow::schedules;
use super::{GitHub, results};
use crate::acts::failing::{told, told_by_its_words};
use crate::git;
use crate::host::{Failed, Host};
use crate::programs::Git;

/// How often the latest runs of a nightly workflow are read, and a workflow the engine starts is looked at for whether
/// its start is due. A run of a workflow every night is known within an hour of its end, so that a red night is known
/// the day it happens, and a day costs GitHub's limit at most 24 requests for each workflow, as few where GitHub answers
/// that nothing changed. The least time a declaration may name for the engine to start a workflow after
/// ([`flow::agents::START_EVERY_LEAST`]) is this.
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
/// `usual` is, for a workflow the engine starts, the time its declaration says it starts it after, in milliseconds: the
/// least gap between its runs that it is late after, and the pace of a workflow that ran once. Pure: it knows nothing but
/// the runs, the time and the declaration's time.
pub(super) fn classify(runs: &[Past], now: u64, branch: &str, usual: Option<u64>) -> Verdict {
    match judged(runs, branch) {
        Ok((runs, passed)) => pace(&runs, passed, now, usual),
        Err(verdict) => *verdict,
    }
}

/// The cron lines of a workflow's schedule on main, and the time main took them, in milliseconds since 1970.
pub(super) struct Schedule {
    pub(super) since: u64,
    pub(super) crons: Vec<String>,
}

/// What [`classify`] gives for a workflow the engine does not start whose file on main has the schedule `schedule`: a
/// workflow that passed has not run as it usually does only once the second time the schedule names after its latest run
/// began, or after main took the lines where that is later, is past. One run on record is enough to tell, and a gap its
/// history holds allows nothing. Pure.
pub(super) fn classify_scheduled(runs: &[Past], now: u64, branch: &str, schedule: &Schedule) -> Verdict {
    let (runs, passed) = match judged(runs, branch) {
        Ok(judged) => judged,
        Err(verdict) => return *verdict,
    };
    // default: `judged` gives a run that passed only where there are runs, so the latest start is that of one of them.
    let latest = runs.iter().map(|run| run.started).max().unwrap_or(passed.started);
    let next = |after: u64| first_at_or_after(&schedule.crons, after + 1);
    let due = next(latest.max(schedule.since)).and_then(|first| match first {
        Some(first) => Ok(next(first)?.map(|second| (first, second))),
        None => Ok(None),
    });
    match due {
        Ok(Some((first, second))) if second < now => not_run(
            runs.first().copied(),
            format!(
                "no run has begun since its schedule made one due at {} and again at {}",
                utc_minute(first),
                utc_minute(second)
            ),
        ),
        Ok(_) => Verdict {
            state: NightlyState::Passed,
            run: Some(passed.clone()),
            why: None,
        },
        Err(why) => Verdict {
            state: NightlyState::Unreadable,
            run: None,
            why: Some(unreadable_schedule(&why)),
        },
    }
}

/// The verdict of a workflow whose runs decide it without its pace; where the latest run that judged anything passed
/// and no later one ended without judging, the runs, latest first, and that run, for the pace to be told of.
fn judged<'a>(runs: &'a [Past], branch: &str) -> Result<(Vec<&'a Past>, &'a Past), Box<Verdict>> {
    let mut runs: Vec<&Past> = runs.iter().collect();
    runs.sort_by_key(|run| std::cmp::Reverse(run.id));
    let Some(&newest) = runs.first() else {
        return Err(Box::new(not_run(None, format!("it has no run on {branch}"))));
    };
    let mut nothing: Vec<String> = Vec::new();
    for run in runs.iter().copied().filter(|run| run.completed) {
        match judgment(run) {
            Judgment::Failed => {
                return Err(Box::new(Verdict {
                    state: NightlyState::Failed,
                    run: Some(run.clone()),
                    why: None,
                }));
            }
            Judgment::Passed if nothing.is_empty() => return Ok((runs, run)),
            Judgment::Passed => {
                return Err(Box::new(not_run(
                    Some(newest),
                    format!(
                        "its latest runs on {branch} did not judge the code ({}), and the run before them passed",
                        nothing.join(", ")
                    ),
                )));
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
    Err(Box::new(not_run(Some(newest), why)))
}

/// Whether a workflow whose latest run that judged anything passed has run as it usually does: its latest run, of any
/// kind, began no longer ago than the longest gap between the starts of its runs, or than `usual` where that is longer.
/// With no such gap and no `usual`, its pace is not known.
fn pace(runs: &[&Past], passed: &Past, now: u64, usual: Option<u64>) -> Verdict {
    let mut starts: Vec<u64> = runs.iter().map(|run| run.started).collect();
    starts.sort_unstable_by(|a, b| b.cmp(a));
    // Two runs that began in the same second say nothing of a pace.
    let longest = (starts.windows(2))
        .map(|pair| pair[0] - pair[1])
        .filter(|gap| *gap > 0)
        .max();
    // Where the engine starts the workflow, it is late after its time, or after the longest gap its runs had where that
    // is longer, as a run a person asked for beside it may have made one.
    // default: no gap between runs yet means the declaration's time is the one that counts.
    let by_declaration = usual.is_some_and(|usual| usual >= longest.unwrap_or(0));
    let longest = match (longest, usual) {
        (Some(longest), Some(usual)) => Some(longest.max(usual)),
        (longest, usual) => longest.or(usual),
    };
    let (Some(&latest), Some(longest)) = (starts.first(), longest) else {
        return Verdict {
            state: NightlyState::CadenceUnknown,
            run: Some(passed.clone()),
            why: None,
        };
    };
    if now.saturating_sub(latest) > longest {
        let why = match by_declaration {
            true => format!(
                "its latest run began longer ago than the {} the engine starts it after",
                gap(longest)
            ),
            false => format!(
                "its latest run began longer ago than the longest gap between its recent runs, {}",
                gap(longest)
            ),
        };
        return not_run(runs.first().copied(), why);
    }
    Verdict {
        state: NightlyState::Passed,
        run: Some(passed.clone()),
        why: None,
    }
}

/// Whether the run failed: it failed, timed out or could not start, as [`classify`] reads a run.
fn failed(run: &Past) -> bool {
    matches!(judgment(run), Judgment::Failed)
}

/// Whether what was read of a run that failed leaves it with no failure to name: it failed in jobs none of which has a
/// failed test of its own to say why, none of its units was left unbuilt, and what it left was read whole. A job that the
/// run's log alone tells of, as one whose results could not be read, is no such failure either: its tests are not known.
fn failed_with_nothing_to_name(found: &NightlyFound) -> bool {
    found.jobs_unreadable.is_none()
        && !found.jobs.is_empty()
        && found.jobs.iter().all(|job| job.tail.is_some())
        && matches!(
            &found.tests,
            NightlyTests::Read { failed, unbuilt, more } if failed.is_empty() && unbuilt.is_empty() && *more == 0
        )
}

/// Whether a start of the workflow is kept for the run it is due after: the engine asked for it and what it kept of the
/// answer is that GitHub took it, or none. A request kept as one that did not succeed is not, and is made again.
fn start_kept(kept: &[NightlyStart], workflow: &str, after_run: u64) -> bool {
    let mut holds = false;
    for row in kept
        .iter()
        .filter(|row| row.workflow == workflow && row.after_run == after_run)
    {
        holds = !matches!(row.answer, StartAnswer::Failed);
    }
    holds
}

/// The number of the run a start of the workflow is due after, where one is due at the time `now`, in milliseconds since
/// 1970, and none where it is not: the number of its latest run of any kind, and 0 where it has none. It is due where no
/// run is under way, none is kept for that run already (`kept`, the rows the store holds of the workflow), and either
/// the latest run began `every` milliseconds ago or longer, or it failed with nothing to name (`failed_unnamed`, as
/// [`failed_with_nothing_to_name`] says of what was read of it) and the run before it did not fail. A run the engine
/// starts for a failure is the latest run, so a failed run is started again once. Pure: it knows nothing but the runs,
/// the rows and the time.
pub(super) fn start_due(
    runs: &[Past],
    workflow: &str,
    every: u64,
    now: u64,
    kept: &[NightlyStart],
    failed_unnamed: bool,
) -> Option<u64> {
    let mut runs: Vec<&Past> = runs.iter().collect();
    runs.sort_by_key(|run| std::cmp::Reverse(run.id));
    if runs.iter().any(|run| !run.completed) {
        return None;
    }
    // default: a workflow with no run is started after no run, which the number 0 says.
    let after_run = runs.first().map_or(0, |run| run.id);
    if start_kept(kept, workflow, after_run) {
        return None;
    }
    let Some(&latest) = runs.first() else {
        return Some(after_run);
    };
    let by_time = now.saturating_sub(latest.started) >= every;
    let by_failure = failed_unnamed && failed(latest) && !runs.get(1).is_some_and(|before| failed(before));
    (by_time || by_failure).then_some(after_run)
}

/// What the watch keeps of the starts it asks GitHub for, which it must have stored before it sends a request, so that
/// the engine, stopping at any step, does not make a start again. The engine's own implementation is the store's
/// ([`store::NightlyStarts`]); the tests' is in memory.
pub trait Starts: Send + Sync {
    /// Every row kept of the project, in the order they were kept.
    fn of_project(&self, project: &str) -> Result<Vec<NightlyStart>, String>;
    /// Keeps a row, and gives only when it is stored.
    fn keep(&self, row: &NightlyStart) -> Result<(), String>;
}

impl Starts for store::NightlyStarts {
    fn of_project(&self, project: &str) -> Result<Vec<NightlyStart>, String> {
        store::NightlyStarts::of_project(self, project).map_err(|fault| service::store_fault_words(&fault))
    }

    fn keep(&self, row: &NightlyStart) -> Result<(), String> {
        store::NightlyStarts::keep(self, row).map_err(|fault| service::store_fault_words(&fault))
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

/// When a workflow with no run yet is due to run first, as its file on main and its schedule say.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Due {
    /// Not asked: the workflow has a run, or GitHub says it is not active.
    Unneeded,
    /// The file on main names no schedule.
    NoSchedule,
    /// A run is due at this time, in milliseconds since 1970: the first run, or, when it is not after now, a run of an
    /// earlier schedule that did not happen.
    At(u64),
    /// It cannot be told when the workflow is due, and why.
    Unreadable(String),
}

/// What a reading of a workflow that has not run as usual comes to: `state` is what GitHub says the workflow is, and
/// `due` tells when a workflow with no run yet is first due. Turned off by hand is [`NightlyState::Off`]; active, with no
/// run yet and not yet due, is [`NightlyState::NotDue`]; active with no run yet whose due time cannot be told is
/// unreadable; any other state is not run, with the state said.
pub(super) fn settle(verdict: Verdict, state: &str, due: Due, now: u64) -> Verdict {
    let no_run = verdict.run.is_none();
    match (state, due) {
        ("disabled_manually", _) => Verdict {
            state: NightlyState::Off,
            run: verdict.run,
            why: None,
        },
        ("active", Due::At(at)) if no_run && at > now => Verdict {
            state: NightlyState::NotDue,
            run: None,
            why: Some(format!("its first scheduled run is due at {}", utc_minute(at))),
        },
        ("active", Due::Unreadable(why)) if no_run => Verdict {
            state: NightlyState::Unreadable,
            run: None,
            why: Some(why),
        },
        ("active", _) => verdict,
        (other, _) => {
            let said = format!("GitHub says the workflow is {other}");
            let why = match verdict.why {
                Some(why) => format!("{why}; {said}"),
                None => said,
            };
            Verdict {
                why: Some(why),
                ..verdict
            }
        }
    }
}

/// One version of a workflow file's schedule on main: the time main took the file to it, and the cron lines it holds,
/// or why they cannot be read.
struct ScheduleVersion {
    since: u64,
    crons: Result<Vec<String>, String>,
}

/// When a workflow with no run yet is first due, from the versions of its schedule since main last added its file,
/// oldest first. Each version is in force from its time until the next one's. A run one of them made due in that time,
/// and that has passed, did not happen: the workflow is not run as usual, and that run is returned, not later than
/// `now`. Otherwise the first run is due at the first time the current version makes due after its time.
fn due_from(versions: &[ScheduleVersion], now: u64) -> Due {
    for (index, version) in versions.iter().enumerate() {
        let Some(next) = versions.get(index + 1) else {
            break;
        };
        let crons = match &version.crons {
            Ok(crons) => crons,
            Err(why) => return Due::Unreadable(unreadable_schedule(why)),
        };
        if crons.is_empty() {
            continue;
        }
        match first_at_or_after(crons, version.since) {
            Ok(Some(at)) if at < next.since && at <= now => return Due::At(at),
            Ok(_) => {}
            Err(why) => return Due::Unreadable(unreadable_schedule(&why)),
        }
    }
    let Some(current) = versions.last() else {
        return Due::NoSchedule;
    };
    let crons = match &current.crons {
        Ok(crons) => crons,
        Err(why) => return Due::Unreadable(unreadable_schedule(why)),
    };
    if crons.is_empty() {
        return Due::NoSchedule;
    }
    match first_at_or_after(crons, current.since) {
        Ok(Some(at)) => Due::At(at),
        Ok(None) => Due::Unreadable(format!(
            "its schedule names no time in the five years after {}",
            utc_minute(current.since)
        )),
        Err(why) => Due::Unreadable(unreadable_schedule(&why)),
    }
}

/// Why a schedule whose lines cannot be read is unreadable, as the reading says it.
fn unreadable_schedule(why: &str) -> String {
    format!("its schedule cannot be read: {}", one_line(why))
}

/// The schedule in force by the versions of a workflow file since main last added it, oldest first: the cron lines of
/// the last, held since the first of the versions that run up to it with those lines. None where it names no cron line.
fn in_force(versions: &[ScheduleVersion]) -> Result<Option<Schedule>, String> {
    let Some(current) = versions.last() else {
        return Ok(None);
    };
    let crons = current.crons.as_ref().map_err(|why| unreadable_schedule(why))?;
    if crons.is_empty() {
        return Ok(None);
    }
    let since = (versions.iter().rev())
        .take_while(|version| version.crons.as_ref() == Ok(crons))
        .last()
        // default: the last version itself has its own lines, so there is one.
        .map_or(current.since, |version| version.since);
    Ok(Some(Schedule {
        since,
        crons: crons.clone(),
    }))
}

/// The commits and their committer times, in seconds since 1970, that `git log --format=%H %ct` wrote, one to a line,
/// in the order git wrote them. Why, where a line is not one, with what git said of the file `path`.
fn commits_and_times(out: &str, path: &str) -> Result<Vec<(String, u64)>, String> {
    out.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let line = line.trim();
            let Some((commit, time)) = line.split_once(' ') else {
                return Err(format!("git said {line:?} for the commits of {path}"));
            };
            let seconds = time
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("git said {:?} as the time of {commit}", time.trim()))?;
            Ok((commit.to_string(), seconds))
        })
        .collect()
}

/// A reading that could not be made, with why, and whether the cause passes by itself, which the engine waits out.
fn unreadable_read(project: &str, workflow: &str, now: Time, why: String, held: bool) -> NightlyRead {
    NightlyRead {
        project: project.to_string(),
        workflow: workflow.to_string(),
        read_at: now,
        state: NightlyState::Unreadable,
        run: None,
        why: Some(why),
        held,
        found: None,
    }
}

/// A time in milliseconds, saturating at what a number holds.
fn millis_of(time: Duration) -> u64 {
    // default: a time of more milliseconds than a number holds is one that is never reached, so it is the greatest.
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// The reading of a workflow that its verdict gives, with what was found of why its run failed where it did.
fn reading(project: &str, workflow: &str, now: Time, verdict: Verdict, found: Option<NightlyFound>) -> NightlyRead {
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

/// What looking at a workflow the engine starts came to.
enum Started {
    /// A start went through: GitHub took the request, and the run it makes is read at the next reading.
    Went,
    /// None was due, or none could be made; the reading of the runs follows. GitHub's state of the workflow where it was
    /// asked and said it is not active.
    Not(Option<String>),
    /// The reading that says why a start could not be made or kept.
    Said(Box<NightlyRead>),
}

/// Why the history of a workflow's file on main cannot be read, as the reading says it. What git or the clone said of it
/// goes to the engine's log; the why names only what the engine cannot read, on the project's main branch.
fn unreadable_history(main: &str, path: &str, detail: &str) -> String {
    engine_log::say!("the history of {path} on {main} cannot be read: {detail}");
    format!("the engine cannot read the history of {path} on {main}")
}

/// The failure of a fetch of main that the schedule of a workflow needs, as the reading gives it. Whether the cause passes
/// by itself is told from what the fetch said, which goes to the engine's log; the why says what the engine could not do.
fn main_unfetched(main: &str, path: &str, words: String) -> Failed {
    engine_log::say!("main could not be fetched to read {path}: {words}");
    let failed = told_by_its_words(words);
    Failed {
        why: format!("the engine cannot get {main} from GitHub to read {path}"),
        ..failed
    }
}

/// Whether a failure passes by itself: GitHub's limit, its own fault, the network, or an answer cut short.
fn passes_by_itself(failed: &Failed) -> bool {
    failed.hindrance.is_some() || matches!(failed.kind, Some(decide::run::Failure::Passing))
}

/// The machine the job `job` ran on, for a test or a step it reported: where it ran on a self-hosted runner, the runner of
/// the declaration among the labels it asked for; where it ran on a machine of GitHub's, what its results file says of it
/// (`said`). None where it ran on neither.
fn machine_in(job: Option<&Check>, said: Option<&String>, runners: &[String]) -> Option<String> {
    (runners.iter())
        .find_map(|runner| machine_of(job, runner, said))
        // default: a job on a machine of GitHub's says its machine in its results, where there are any.
        .or_else(|| machine_of(job, "", said))
}

/// The machine each job that reported a row ran on: where it ran on a self-hosted runner, the runner of the declaration
/// among the labels it asked for; where it ran on a machine of GitHub's, what its results file says of it. Why not, for
/// the first job that ran on neither, or that the jobs of the run do not hold.
fn machines_of(
    rows: &[results::Seconds],
    jobs: &[Check],
    files: &[(String, Vec<u8>)],
    runners: &[String],
) -> Result<BTreeMap<String, String>, String> {
    // default: results that cannot be read as JUnit say no machine, and a job on a runner of its own has its label.
    let run = results::read(files).ok();
    let mut machines = BTreeMap::new();
    for row in rows {
        if machines.contains_key(&row.job) {
            continue;
        }
        let job = jobs.iter().find(|job| job.is_job(&row.job));
        let said = (run.as_ref())
            .and_then(|run| run.cases.iter().find(|case| case.job == row.job))
            .and_then(|case| case.machine.as_ref());
        match machine_in(job, said, runners) {
            Some(machine) => {
                machines.insert(row.job.clone(), machine);
            }
            None => {
                return Err(format!(
                    "the job {} that reported steps ran on no runner the declaration names, and its results say no \
                     machine",
                    row.job
                ));
            }
        }
    }
    Ok(machines)
}

/// What the readings of a run's steps or tests change in the reading of its workflow: where the reading says the workflow
/// passed and the run it rests on is one whose seconds or tests cannot be read (`faults`, by the run's number), it says
/// the workflow could not be read, for the cause the run has, and where they could not be read now, that the cause passes
/// by itself.
fn mend(read: &mut NightlyRead, faults: &BTreeMap<u64, String>, hindered: Option<(u64, String)>) {
    if !matches!(read.state, NightlyState::Passed | NightlyState::CadenceUnknown) {
        return;
    }
    let Some(run) = read.run.as_ref().map(|run| run.id) else {
        return;
    };
    let (why, held) = match (faults.get(&run), hindered) {
        (Some(why), _) => (why.clone(), false),
        (None, Some((id, why))) if id == run => (why, true),
        _ => return,
    };
    read.state = NightlyState::Unreadable;
    read.run = None;
    read.why = Some(one_line(&format!("run {run}: {why}")));
    read.held = held;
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
pub(super) struct Seen {
    /// The runs the last answer gave, and the entity tag it gave, which the next request sends.
    runs: Vec<Past>,
    tag: Option<String>,
    /// What was read of why a run failed, by the run's number, and whether all of it was: a read that GitHub's limit,
    /// its own fault or the network cut short is read again at the next reading.
    detail: Option<(u64, NightlyFound, bool)>,
    /// What was read of the steps the runs measured, where the workflow reports them.
    steps: StepsSeen,
    /// What was read of the tests the runs ran, where the workflow lists the project's tests.
    lists: ListsSeen,
}

/// What the engine keeps of reading the steps a nightly workflow's runs measured at commits of main.
#[derive(Default)]
struct StepsSeen {
    /// The runs whose readings the store held as the engine started, by number: they are not read.
    kept: BTreeSet<u64>,
    /// The runs read in this process, by number: each is read once.
    read: BTreeSet<u64>,
    /// The runs whose seconds cannot be read, by number, and why: what no wait mends, kept so that the reading of the
    /// workflow says it while such a run is the one its verdict rests on.
    faults: BTreeMap<u64, String>,
}

/// What the engine keeps of reading the tests a nightly workflow's runs ran.
#[derive(Default)]
struct ListsSeen {
    /// The runs whose lists the store held as the engine started, by number: they are not read.
    kept: BTreeSet<u64>,
    /// The runs read in this process, by number: each is read once.
    read: BTreeSet<u64>,
    /// The runs whose tests cannot be read, by number, and why: what no wait mends, kept so that the reading of the
    /// workflow says it while such a run is the one its verdict rests on.
    faults: BTreeMap<u64, String>,
}

/// What the watch is given to read what the runs of the workflows that need it left: the runs of each whose readings the
/// store holds, and where to say what it read. Of the steps the runs measured, `T` is [`MainReadings`]; of the tests they
/// ran, [`NightlyList`].
pub struct Keeping<T> {
    kept: BTreeMap<String, BTreeSet<u64>>,
    say: Box<dyn Fn(T) + Send + Sync>,
}

impl<T> Keeping<T> {
    pub fn new(kept: BTreeMap<String, BTreeSet<u64>>, say: impl Fn(T) + Send + Sync + 'static) -> Self {
        Keeping {
            kept,
            say: Box::new(say),
        }
    }
}

/// What reading the tests one run ran came to.
enum Listing {
    /// The tests of a whole run.
    Whole(NightlyList),
    /// A run that is not whole, which its red says already: nothing to keep.
    Nothing,
    /// A run whose tests cannot be read, for a cause no wait mends.
    Fault(String),
    /// A run whose tests could not be read now: GitHub's limit, its own fault or the network.
    Hindered(String),
}

/// What reading the steps one run measured came to.
enum Measured {
    /// The steps it measured, a reading for each commit of main; none where it measured none.
    Readings(Vec<Reading>),
    /// A run that failed and uploaded no file of seconds, which its failure says already: nothing to read.
    Nothing,
    /// A run whose seconds cannot be read, for a cause no wait mends.
    Fault(String),
    /// A run whose seconds could not be read now: GitHub's limit, its own fault or the network.
    Hindered(String),
}

/// The watch of a project's nightly workflows: it reads each of them as it starts and every [`NIGHTLY_EVERY`], saying
/// each reading as it makes it, for the loop to keep where it differs from the one before. A workflow the declaration
/// says the engine starts is also started by it where it is due, once the watch is given where to keep the starts.
pub struct Nightly {
    /// The workflows the project's declaration names.
    pub workflows: Vec<String>,
    /// The workflows among them whose runs report the steps they measured at commits of main.
    pub step_seconds: Vec<String>,
    run: Start,
}

/// What the watch keeps besides what it says: what it is to keep of the steps and of the tests of the runs, and where it
/// keeps the starts it asks for. Where `starts` is none the watch starts no workflow.
#[derive(Default)]
struct Keepers {
    steps: Option<Keeping<MainReadings>>,
    lists: Option<Keeping<NightlyList>>,
    starts: Option<Arc<dyn Starts>>,
}

/// What starts the watch, given where to say what it read and what it keeps.
type Start = Box<dyn FnOnce(Say, Keepers) -> Watching + Send>;

/// What the watch says what it read to.
type Say = Box<dyn Fn(NightlyRead) + Send + Sync>;

/// The watch under way.
type Watching = Pin<Box<dyn Future<Output = ()> + Send>>;

impl Nightly {
    /// Reads until the process ends, saying each reading to `say`. Neither the steps the runs measured nor the tests
    /// they ran are read, and no workflow is started.
    pub async fn run(self, say: impl Fn(NightlyRead) + Send + Sync + 'static) {
        (self.run)(Box::new(say), Keepers::default()).await;
    }

    /// Reads until the process ends, saying each reading to `say`, and the steps the runs of the workflows that report
    /// them measured at commits of main to `steps`, each run once: those `kept` does not give for the workflow, the
    /// runs whose steps the store holds.
    pub async fn run_reading_steps(
        self,
        kept: BTreeMap<String, BTreeSet<u64>>,
        say: impl Fn(NightlyRead) + Send + Sync + 'static,
        steps: impl Fn(MainReadings) + Send + Sync + 'static,
    ) {
        let keepers = Keepers {
            steps: Some(Keeping::new(kept, steps)),
            ..Keepers::default()
        };
        (self.run)(Box::new(say), keepers).await;
    }

    /// Reads until the process ends, saying each reading to `say`, the steps the runs of the workflows that report them
    /// measured to `steps`, and the tests the runs of the workflows that list the project's tests ran to `lists`, each
    /// run once: those the `kept` of each does not give for the workflow, the runs the store holds readings of. The
    /// workflows the declaration says the engine starts are started where they are due, the starts kept in `starts`.
    pub async fn run_reading(
        self,
        say: impl Fn(NightlyRead) + Send + Sync + 'static,
        steps: Keeping<MainReadings>,
        lists: Keeping<NightlyList>,
        starts: Arc<dyn Starts>,
    ) {
        let keepers = Keepers {
            steps: Some(steps),
            lists: Some(lists),
            starts: Some(starts),
        };
        (self.run)(Box::new(say), keepers).await;
    }
}

impl<A: Api> GitHub<A> {
    /// The watch of the nightly workflows of this project, named `project`, reading every `every` by the time `clock`
    /// tells the workflows its declaration names at each reading, none where it names none; `workflows` and
    /// `step_seconds` are those it names as the watch is made.
    pub fn nightly(host: &Arc<GitHub<A>>, project: &str, clock: Arc<dyn Clock>, every: Duration) -> Nightly {
        let declared = host.given().ci.as_ref().and_then(|ci| ci.nightly.clone());
        let workflows = declared
            .as_ref()
            // default: a declaration with no `[ci.nightly]` names no nightly workflow.
            .map_or_else(Vec::new, |declared| declared.workflows.clone());
        let step_seconds = declared
            .as_ref()
            // default: a declaration with no `[ci.nightly]` names no workflow that reports the seconds of its steps.
            .map_or_else(Vec::new, |declared| declared.step_seconds.clone());
        let (host, project) = (host.clone(), project.to_string());
        Nightly {
            workflows,
            step_seconds,
            run: Box::new(move |say, keepers| {
                Box::pin(async move { host.watch_nightly(&project, clock, every, say, keepers).await })
            }),
        }
    }

    async fn watch_nightly(&self, project: &str, clock: Arc<dyn Clock>, every: Duration, say: Say, keepers: Keepers) {
        let Keepers { steps, lists, starts } = keepers;
        let mut seen: BTreeMap<String, Seen> = BTreeMap::new();
        let mut failing: Option<String> = None;
        loop {
            // The workflows the declaration names now: a refresh of the declaration may have changed them.
            let nightly = self.given().ci.as_ref().and_then(|ci| ci.nightly.clone());
            match (clock.now(), nightly) {
                (Ok(now), Some(nightly)) => {
                    failing = None;
                    for workflow in &nightly.workflows {
                        let seen = seen.entry(workflow.clone()).or_insert_with(|| {
                            let mut first = Seen::default();
                            if let Some(steps) = &steps
                                && nightly.step_seconds.contains(workflow)
                            {
                                // default: the store holds no readings of a workflow it has kept none of, so no run of
                                // it is held back.
                                first.steps.kept = steps.kept.get(workflow).cloned().unwrap_or_default();
                            }
                            if let Some(lists) = &lists
                                && nightly.tests.contains(workflow)
                            {
                                // default: the store holds no lists of a workflow it has kept none of, so no run of it
                                // is held back.
                                first.lists.kept = lists.kept.get(workflow).cloned().unwrap_or_default();
                            }
                            first
                        });
                        // A workflow the engine starts is started where it is due; its start goes through with no reading
                        // this time, the run it makes being read at the next.
                        let read = match &starts {
                            Some(starts) => {
                                self.read_or_start_nightly(project, workflow, &nightly, seen, now, starts.as_ref())
                                    .await
                            }
                            None => Some(self.read_nightly(project, workflow, &nightly, seen, now).await),
                        };
                        let Some(mut read) = read else {
                            continue;
                        };
                        if let Some(steps) = &steps
                            && nightly.step_seconds.contains(workflow)
                            && read.state != NightlyState::Unreadable
                        {
                            let hindered = self
                                .read_steps(project, workflow, &nightly, seen, steps.say.as_ref())
                                .await;
                            mend(&mut read, &seen.steps.faults, hindered);
                        }
                        if let Some(lists) = &lists
                            && nightly.tests.contains(workflow)
                            && read.state != NightlyState::Unreadable
                        {
                            let hindered = self
                                .read_list(project, workflow, &nightly, seen, lists.say.as_ref())
                                .await;
                            mend(&mut read, &seen.lists.faults, hindered);
                        }
                        say(read);
                    }
                }
                (Err(why), Some(_)) if failing.as_ref() != Some(&why) => {
                    engine_log::say!("The nightly workflows of {project} could not be read: {why}");
                    failing = Some(why);
                }
                // default: a failure of the clock the same as the one said last is said once, and not again each hour,
                // and a project that names no nightly workflow is read of nothing.
                (Err(_), Some(_)) | (_, None) => {}
            }
            tokio::time::sleep(every).await;
        }
    }

    /// One reading of the nightly workflow of the project at the time `now`. It starts nothing: a workflow the engine
    /// starts is read as any other here, and started by [`GitHub::read_or_start_nightly`] alone.
    pub(super) async fn read_nightly(
        &self,
        project: &str,
        workflow: &str,
        nightly: &CiNightly,
        seen: &mut Seen,
        now: Time,
    ) -> NightlyRead {
        match self.list_nightly(project, workflow, seen, now).await {
            Err(read) => *read,
            Ok(()) => self.judge_nightly(project, workflow, nightly, seen, now, None).await,
        }
    }

    /// Takes the latest runs of the workflow on main into `seen`, as GitHub lists them; the reading that says why it
    /// could not, where it could not.
    async fn list_nightly(
        &self,
        project: &str,
        workflow: &str,
        seen: &mut Seen,
        now: Time,
    ) -> Result<(), Box<NightlyRead>> {
        match self
            .api
            .latest_runs(workflow, &self.project.main, seen.tag.as_deref())
            .await
        {
            Ok(Latest::Runs { runs, tag }) => {
                seen.runs = runs;
                seen.tag = tag;
            }
            Ok(Latest::Unchanged) => {}
            Err(failed) => {
                let failed = told(failed);
                return Err(Box::new(unreadable_read(
                    project,
                    workflow,
                    now,
                    one_line(&failed.why),
                    passes_by_itself(&failed),
                )));
            }
        }
        Ok(())
    }

    /// What the runs taken into `seen` come to, and, for a workflow that has not run as usual, what GitHub says of it:
    /// its state where the caller asked it already (`known`).
    async fn judge_nightly(
        &self,
        project: &str,
        workflow: &str,
        nightly: &CiNightly,
        seen: &mut Seen,
        now: Time,
        known: Option<String>,
    ) -> NightlyRead {
        let branch = &self.project.main;
        let usual = nightly.start_every_of(workflow).map(millis_of);
        // The schedule is read only where the pace of a workflow the engine does not start is to be told.
        let scheduled = usual.is_none() && judged(&seen.runs, branch).is_ok();
        let judge = |schedule: Option<Schedule>| match schedule {
            Some(schedule) => classify_scheduled(&seen.runs, now.0, branch, &schedule),
            None => classify(&seen.runs, now.0, branch, usual),
        };
        let unread = |failed: Failed| {
            let failed = told(failed);
            let held = passes_by_itself(&failed);
            unreadable_read(project, workflow, now, one_line(&failed.why), held)
        };
        let schedule = match scheduled {
            true => match self.schedule_in_force(workflow).await {
                Ok(Ok(schedule)) => schedule,
                Ok(Err(why)) => return unreadable_read(project, workflow, now, why, false),
                Err(failed) => return unread(failed),
            },
            false => None,
        };
        let mut verdict = judge(schedule);
        // The clone's main may hold lines that main has since changed: before a scheduled workflow is said to be late,
        // main is fetched and the lines are read again. It costs one fetch at each reading of a late workflow.
        if scheduled && verdict.state == NightlyState::NotRun {
            verdict = match self.schedule_after_fetch(workflow).await {
                Ok(Ok(schedule)) => judge(schedule),
                Ok(Err(why)) => return unreadable_read(project, workflow, now, why, false),
                Err(failed) => return unread(failed),
            };
        }
        // A workflow that has not run as usual is asked what GitHub says it is, and when it is first due.
        let verdict = if verdict.state == NightlyState::NotRun {
            match self.settled(workflow, verdict, now.0, known).await {
                Ok(verdict) => verdict,
                Err((why, held)) => return unreadable_read(project, workflow, now, why, held),
            }
        } else {
            verdict
        };
        let found = match (verdict.state, &verdict.run) {
            (NightlyState::Failed, Some(run)) => Some(self.detail_of(run, nightly, seen).await.0),
            _ => None,
        };
        reading(project, workflow, now, verdict, found)
    }

    /// What is said of the artifact `name` of a run, in the sentence of `run_tests`' words that `of` picks, as a fast
    /// run says it; the words say why they cannot be had where they cannot.
    fn of_artifact(&self, of: fn(&RunWords) -> &String, name: &str, why: &str) -> String {
        match self.run_words() {
            Ok(said) => fill(of(said), &[("name", name), ("why", why)]),
            Err(none) => none,
        }
    }

    /// Why the run failed, as far as it can be read, and whether all of it was: what was read of it before is not read
    /// again, unless GitHub's limit, its own fault or the network cut it short.
    async fn detail_of(&self, run: &Past, nightly: &CiNightly, seen: &mut Seen) -> (NightlyFound, bool) {
        match &seen.detail {
            Some((id, found, true)) if *id == run.id => (found.clone(), true),
            _ => {
                let (found, whole) = self.failure_of(run, &nightly.results).await;
                seen.detail = Some((run.id, found.clone(), whole));
                (found, whole)
            }
        }
    }

    /// One reading of a nightly workflow at the time `now`, where the engine may start it: its latest runs are taken,
    /// and where the declaration says the engine starts it and a start is due, the start is made, and no reading is
    /// given, the run it makes being read at the next; where none is due, or where it could not be made, the reading
    /// that says what the runs, or why it could not, come to.
    async fn read_or_start_nightly(
        &self,
        project: &str,
        workflow: &str,
        nightly: &CiNightly,
        seen: &mut Seen,
        now: Time,
        starts: &dyn Starts,
    ) -> Option<NightlyRead> {
        if let Err(read) = self.list_nightly(project, workflow, seen, now).await {
            return Some(*read);
        }
        match self.start_nightly(project, workflow, nightly, seen, now, starts).await {
            Started::Went => None,
            Started::Said(read) => Some(*read),
            Started::Not(known) => Some(self.judge_nightly(project, workflow, nightly, seen, now, known).await),
        }
    }

    /// Starts the workflow on main where the declaration says the engine starts it and its start is due
    /// ([`start_due`]): the state of the workflow is asked first, and a workflow that is not active is not started; the
    /// start is kept as asked before the request is sent, and as accepted or failed once it is answered.
    async fn start_nightly(
        &self,
        project: &str,
        workflow: &str,
        nightly: &CiNightly,
        seen: &mut Seen,
        now: Time,
        starts: &dyn Starts,
    ) -> Started {
        let Some(every) = nightly.start_every_of(workflow).map(millis_of) else {
            // default: a workflow the declaration does not say the engine starts is read and never started.
            return Started::Not(None);
        };
        // A failure is started again only where nothing of it is named: what was read of why the latest run failed says.
        let verdict = classify(&seen.runs, now.0, &self.project.main, Some(every));
        let latest = seen.runs.iter().max_by_key(|run| run.id).cloned();
        let failed_unnamed = match (&verdict.run, &latest) {
            (Some(judged), Some(latest)) if verdict.state == NightlyState::Failed && judged.id == latest.id => {
                let (found, whole) = self.detail_of(judged, nightly, seen).await;
                whole && failed_with_nothing_to_name(&found)
            }
            _ => false,
        };
        // The rows the store holds are read only where a start would be due without them.
        if start_due(&seen.runs, workflow, every, now.0, &[], failed_unnamed).is_none() {
            return Started::Not(None);
        }
        let said =
            |why: String, held: bool| Started::Said(Box::new(unreadable_read(project, workflow, now, why, held)));
        let kept = match starts.of_project(project) {
            Ok(kept) => kept,
            Err(why) => return said(format!("the engine could not read the starts it kept: {why}"), false),
        };
        let Some(after_run) = start_due(&seen.runs, workflow, every, now.0, &kept, failed_unnamed) else {
            return Started::Not(None);
        };
        let state = match self.api.state(workflow).await {
            Ok(state) => state,
            Err(failed) => {
                let failed = told(failed);
                return said(one_line(&failed.why), passes_by_itself(&failed));
            }
        };
        if state != "active" {
            return Started::Not(Some(state));
        }
        let row = |answer: StartAnswer, why: Option<String>| NightlyStart {
            project: project.to_string(),
            workflow: workflow.to_string(),
            after_run,
            at: now,
            answer,
            why,
        };
        if let Err(why) = starts.keep(&row(StartAnswer::Asked, None)) {
            return said(
                format!("the engine could not keep the start it was to ask for: {why}"),
                false,
            );
        }
        match self.api.dispatch(workflow, &self.project.main, &[]).await {
            Ok(()) => {
                if let Err(why) = starts.keep(&row(StartAnswer::Accepted, None)) {
                    engine_log::say!("The start of {workflow} of {project} that GitHub took could not be kept: {why}");
                }
                Started::Went
            }
            Err(failed) => {
                let failed = told(failed);
                let why = format!("the engine could not start it: {}", one_line(&failed.why));
                if let Err(kept) = starts.keep(&row(StartAnswer::Failed, Some(why.clone()))) {
                    engine_log::say!("The failure of the start of {workflow} of {project} could not be kept: {kept}");
                }
                match passes_by_itself(&failed) {
                    true => said(why, true),
                    false => Started::Said(Box::new(reading(
                        project,
                        workflow,
                        now,
                        not_run(latest.as_ref(), why),
                        None,
                    ))),
                }
            }
        }
    }

    /// What the workflow comes to once GitHub has said its state, for a workflow that has not run as usual: an error
    /// where GitHub or the clone cannot say, as why and whether it passes by itself. The state is the one given as
    /// `known` where the caller asked it already.
    async fn settled(
        &self,
        workflow: &str,
        verdict: Verdict,
        now: u64,
        known: Option<String>,
    ) -> Result<Verdict, (String, bool)> {
        let state = match known {
            Some(state) => state,
            None => match self.api.state(workflow).await {
                Ok(state) => state,
                Err(failed) => {
                    let failed = told(failed);
                    return Err((one_line(&failed.why), passes_by_itself(&failed)));
                }
            },
        };
        let due = if state == "active" && verdict.run.is_none() {
            match self.first_due(workflow, now).await {
                Ok(due) => due,
                Err(failed) => {
                    let failed = told(failed);
                    return Err((one_line(&failed.why), passes_by_itself(&failed)));
                }
            }
        } else {
            Due::Unneeded
        };
        Ok(settle(verdict, &state, due, now))
    }

    /// When the workflow is due to run first, from its file on main: the cron lines of its schedule, and the time the
    /// file was last added to main.
    async fn first_due(&self, workflow: &str, now: u64) -> Result<Due, Failed> {
        Ok(match self.schedule_versions(workflow).await? {
            Ok(versions) => due_from(&versions, now),
            Err(why) => Due::Unreadable(why),
        })
    }

    /// The schedule of the workflow's file on main ([`in_force`]), or why it cannot be read.
    async fn schedule_in_force(&self, workflow: &str) -> Result<Result<Option<Schedule>, String>, Failed> {
        let versions = self.schedule_versions(workflow).await?;
        Ok(versions.and_then(|versions| in_force(&versions)))
    }

    /// [`GitHub::schedule_in_force`] as main is on GitHub now.
    async fn schedule_after_fetch(&self, workflow: &str) -> Result<Result<Option<Schedule>, String>, Failed> {
        let path = format!(".github/workflows/{workflow}");
        Host::main(self)
            .await
            .map_err(|words| main_unfetched(&self.project.main, &path, words))?;
        self.schedule_in_force(workflow).await
    }

    /// The versions of the workflow's file on main ([`GitHub::file_history`]), or why main does not give them. The clone
    /// is read first, and main is fetched only where the clone cannot answer. After a fetch, a file or a schedule that
    /// main does not give is not held: a fetch would not change it.
    async fn schedule_versions(&self, workflow: &str) -> Result<Result<Vec<ScheduleVersion>, String>, Failed> {
        let reference = super::kept_main(&self.tuned().remote, &self.project.main);
        let path = format!(".github/workflows/{workflow}");
        match self.file_history(&reference, &path).await {
            Ok(versions) => Ok(Ok(versions)),
            // default: a history read that fails is no answer, so main is fetched and the read is made again; the first
            // failure's why is not kept, since the fetch is the next step, and a second failure is said as it is.
            Err(_) => {
                Host::main(self)
                    .await
                    .map_err(|words| main_unfetched(&self.project.main, &path, words))?;
                Ok(self.file_history(&reference, &path).await)
            }
        }
    }

    /// The versions of the schedule of the file at `path` in the history `reference` names, oldest first, since main
    /// last added the file: the add, then each commit after it that changed the file. Each version is in force from its
    /// commit's time until the next one's. Git is started three times, whatever the number of changes: for the latest
    /// commit on main's first-parent line that adds the file, for the commits after it that change the file, and for the
    /// texts of the file at `reference` and at each of those commits. A file main deletes and adds again counts from its
    /// later add. `Err` says why the history does not give the versions, and is a fault that a fetch of main may mend; a
    /// git that cannot be started is a read that failed, as one that exits with an error is.
    async fn file_history(&self, reference: &str, path: &str) -> Result<Vec<ScheduleVersion>, String> {
        let dir = &self.project.repo;
        let adds = git::said(
            Git::Read,
            dir,
            &[
                "log",
                "--first-parent",
                "--diff-filter=A",
                "-1",
                "--format=%H %ct",
                reference,
                "--",
                path,
            ],
        )
        .await;
        let main = &self.project.main;
        let adds = match adds {
            Ok(adds) => adds,
            Err(why) => return Err(unreadable_history(main, path, &why)),
        };
        if !adds.ok {
            return Err(unreadable_history(main, path, &adds.err));
        }
        let added = match commits_and_times(&adds.out, path) {
            Ok(added) => added,
            Err(why) => return Err(unreadable_history(main, path, &why)),
        };
        let Some((add, added)) = added.into_iter().next() else {
            return Err(format!("no commit of {main} has {path}"));
        };
        let edits = git::said(
            Git::Read,
            dir,
            &[
                "log",
                "--first-parent",
                "--format=%H %ct",
                &format!("{add}..{reference}"),
                "--",
                path,
            ],
        )
        .await;
        let edits = match edits {
            Ok(edits) => edits,
            Err(why) => return Err(unreadable_history(main, path, &why)),
        };
        if !edits.ok {
            return Err(unreadable_history(main, path, &edits.err));
        }
        let mut changes = match commits_and_times(&edits.out, path) {
            Ok(changes) => changes,
            Err(why) => return Err(unreadable_history(main, path, &why)),
        };
        // Git lists the commits newest first.
        changes.reverse();
        let made: Vec<(String, u64)> = std::iter::once((add, added)).chain(changes).collect();
        let mut names = vec![format!("{reference}:{path}")];
        names.extend(made.iter().map(|(commit, _)| format!("{commit}:{path}")));
        let texts = match git::contents(dir, &names).await {
            Ok(texts) => texts,
            Err(why) => return Err(unreadable_history(main, path, &why)),
        };
        if texts[0].is_none() {
            return Err(format!("{path} cannot be read from {main}"));
        }
        let mut versions = Vec::with_capacity(made.len());
        for ((commit, seconds), text) in made.iter().zip(&texts[1..]) {
            let Some(text) = text else {
                return Err(unreadable_history(main, path, &format!("{commit} has no text of it")));
            };
            let crons = match std::str::from_utf8(text) {
                Ok(text) => schedules(text),
                Err(_) => {
                    engine_log::say!("{path} at {commit} is not UTF-8");
                    Err(format!("{path} on {main} is not UTF-8"))
                }
            };
            versions.push(ScheduleVersion {
                since: seconds * 1000,
                crons,
            });
        }
        Ok(versions)
    }

    /// Reads, for each run of the workflow that ended in success or failure, that the store holds no readings of and
    /// that was not read before in this process, the steps it measured at commits of main, and says what it read
    /// of each, oldest run first. A run read is read once; one that could not be read now is read again at the next
    /// reading, and one whose seconds cannot be read is kept as a fault ([`StepsSeen::faults`]). Gives the run that was
    /// last kept from being read now, with why, where one was.
    async fn read_steps(
        &self,
        project: &str,
        workflow: &str,
        nightly: &CiNightly,
        seen: &mut Seen,
        say: &(dyn Fn(MainReadings) + Send + Sync),
    ) -> Option<(u64, String)> {
        let mut runs: Vec<Past> = (seen.runs.iter())
            .filter(|run| {
                run.completed
                    && matches!(run.conclusion.as_deref(), Some("success" | "failure"))
                    && !seen.steps.kept.contains(&run.id)
                    && !seen.steps.read.contains(&run.id)
            })
            .cloned()
            .collect();
        runs.sort_by_key(|run| run.id);
        let mut hindered = None;
        for run in runs {
            match self.measured_in(workflow, nightly, &run).await {
                Measured::Readings(readings) => {
                    seen.steps.read.insert(run.id);
                    if !readings.is_empty() {
                        say(MainReadings {
                            project: project.to_string(),
                            workflow: workflow.to_string(),
                            run: run.id,
                            readings,
                        });
                    }
                }
                Measured::Nothing => {
                    seen.steps.read.insert(run.id);
                }
                Measured::Fault(why) => {
                    seen.steps.read.insert(run.id);
                    seen.steps.faults.insert(run.id, why);
                }
                Measured::Hindered(why) => hindered = Some((run.id, why)),
            }
        }
        hindered
    }

    /// The steps one run of a workflow that reports them measured, as the files of seconds in its artifact say, each row
    /// of a commit of main: a reading for each commit, with when the commit was made and the work whose merge made it as
    /// git says, and the machine each step ran on as the job that reported it says.
    async fn measured_in(&self, workflow: &str, nightly: &CiNightly, run: &Past) -> Measured {
        // A run that failed has said so already: where it has no file of seconds, its prepare failed or its measuring did
        // not end, and its red says which commits were not measured.
        let ended_well = run.conclusion.as_deref() == Some("success");
        let files = match self.api.artifact(run.id, &nightly.results).await {
            Ok(Some(artifacts)) => Artifact::into_files(artifacts),
            Ok(None) if !ended_well => return Measured::Nothing,
            Ok(None) => return Measured::Fault(self.of_artifact(|said| &said.artifact_missing, &nightly.results, "")),
            Err(failed) => {
                let failed = told(failed);
                let why = self.of_artifact(
                    |said| &said.artifact_not_fetched,
                    &nightly.results,
                    &one_line(&failed.why),
                );
                return match (failed.hindrance.is_some(), ended_well) {
                    (true, _) => Measured::Hindered(why),
                    (false, true) => Measured::Fault(why),
                    (false, false) => Measured::Nothing,
                };
            }
        };
        if !files.iter().any(|(path, _)| path.ends_with(results::SECONDS_FILES)) {
            return match ended_well {
                true => Measured::Fault(format!(
                    "its artifact {} holds no file of seconds ({})",
                    nightly.results,
                    results::SECONDS_FILES
                )),
                false => Measured::Nothing,
            };
        }
        let rows = match results::seconds_of_commits(&files) {
            Ok(rows) => rows,
            Err(why) if ended_well => return Measured::Fault(one_line(&why)),
            // default: a run that failed has said so already, and its red names the commits it did not measure: a file it
            // left that cannot be read is passed over, as a failed run with no file is.
            Err(_) => return Measured::Nothing,
        };
        if rows.is_empty() {
            return Measured::Readings(Vec::new());
        }
        let jobs = self.looks.jobs(&self.api, run.id, Duration::ZERO).await;
        self.looks.forget(run.id);
        let jobs = match jobs {
            Ok(jobs) => jobs,
            Err(failed) => {
                let failed = told(failed);
                let why = format!("its jobs could not be read: {}", one_line(&failed.why));
                return match failed.hindrance.is_some() {
                    true => Measured::Hindered(why),
                    false => Measured::Fault(why),
                };
            }
        };
        let machines = match machines_of(&rows, &jobs, &files, &self.declared_machines()) {
            Ok(machines) => machines,
            Err(why) => return Measured::Fault(why),
        };
        let mut commits: Vec<&str> = Vec::new();
        for row in &rows {
            // `commit` is the file's, which a workflow writes and a commit may change: only a commit's whole name is given
            // to git, and never a word that is an option.
            // default: a row with no commit gets the empty name, which is no commit's whole name and is refused just below.
            let commit = row.commit.as_deref().unwrap_or_default();
            let whole = matches!(commit.len(), 40 | 64) && commit.bytes().all(|b| b.is_ascii_hexdigit());
            if !whole {
                return Measured::Fault(format!("{commit:?} is no commit's whole name"));
            }
            if !commits.contains(&commit) {
                commits.push(commit);
            }
        }
        let made = match self.made(&commits).await {
            Ok(made) => made,
            // Main not fetched for a hindrance of the network or of GitHub's keeps the run from being read for now.
            Err(failed) if failed.hindrance.is_some() => return Measured::Hindered(one_line(&failed.why)),
            Err(failed) => return Measured::Fault(failed.why),
        };
        let readings = commits
            .iter()
            .map(|commit| {
                let (time, work) = made[*commit];
                let steps = (rows.iter())
                    .filter(|row| row.commit.as_deref() == Some(*commit))
                    .map(|row| Step {
                        command: row.command.clone(),
                        step: row.step.clone(),
                        unit: row.unit.clone(),
                        machine: machines.get(&row.job).cloned(),
                        millis: row.millis,
                        job: Some(row.job.clone()),
                        job_passed: job_passed(&jobs, &row.job),
                        status: row.status,
                    })
                    .collect();
                Reading {
                    asking: format!("nightly/{}", run.id),
                    source: Source::Nightly,
                    commit: commit.to_string(),
                    workflow: workflow.to_string(),
                    again: 0,
                    slice: 0,
                    measure: String::new(),
                    jobs: Vec::new(),
                    tests: Vec::new(),
                    base: Some(Base {
                        commit: commit.to_string(),
                        time,
                        work,
                    }),
                    steps,
                    run: None,
                    picked: None,
                    measured_slice: None,
                }
                .normalised()
            })
            .collect();
        Measured::Readings(readings)
    }

    /// Reads the tests the newest run of the workflow that ended in success or failure ran, where the store holds no list
    /// of that run and it was not read before in this process, and says the list where the run's is whole. Older runs are
    /// not read: the list that tells which tests main has is the newest's. A run read is read once; one that could not
    /// be read now is read again at the next reading, and one whose tests cannot be read is kept as a fault
    /// ([`ListsSeen::faults`]). Gives the run that was kept from being read now, with why, where one was.
    async fn read_list(
        &self,
        project: &str,
        workflow: &str,
        nightly: &CiNightly,
        seen: &mut Seen,
        say: &(dyn Fn(NightlyList) + Send + Sync),
    ) -> Option<(u64, String)> {
        let newest = (seen.runs.iter())
            .filter(|run| run.completed && matches!(run.conclusion.as_deref(), Some("success" | "failure")))
            .max_by_key(|run| run.id)
            .cloned()?;
        if seen.lists.kept.contains(&newest.id) || seen.lists.read.contains(&newest.id) {
            return None;
        }
        match self.listed_in(project, workflow, nightly, &newest).await {
            Listing::Whole(list) => {
                seen.lists.read.insert(newest.id);
                say(list);
                None
            }
            Listing::Nothing => {
                seen.lists.read.insert(newest.id);
                None
            }
            Listing::Fault(why) => {
                seen.lists.read.insert(newest.id);
                seen.lists.faults.insert(newest.id, why);
                None
            }
            Listing::Hindered(why) => Some((newest.id, why)),
        }
    }

    /// The tests one run of a workflow that lists the project's tests ran, as the JUnit files in its artifact say, each
    /// with what it came to, how long it took and the machine it ran on, as the fast and the full workflows' are read.
    /// The list is whole where no unit was left unbuilt, no job failed with no test of its own to say why and no job of a
    /// failed run was cut short with no results: a run that failed otherwise is red already, and says what it lacks.
    async fn listed_in(&self, project: &str, workflow: &str, nightly: &CiNightly, run: &Past) -> Listing {
        let ended_well = run.conclusion.as_deref() == Some("success");
        let files = match self.api.artifact(run.id, &nightly.results).await {
            Ok(Some(artifacts)) => Artifact::into_files(artifacts),
            Ok(None) if !ended_well => return Listing::Nothing,
            Ok(None) => return Listing::Fault(self.of_artifact(|said| &said.artifact_missing, &nightly.results, "")),
            Err(failed) => {
                let failed = told(failed);
                let why = self.of_artifact(
                    |said| &said.artifact_not_fetched,
                    &nightly.results,
                    &one_line(&failed.why),
                );
                return match (failed.hindrance.is_some(), ended_well) {
                    (true, _) => Listing::Hindered(why),
                    (false, true) => Listing::Fault(why),
                    (false, false) => Listing::Nothing,
                };
            }
        };
        let read = results::read(&files);
        if let Err(why) = &read {
            // A run that failed has said so already; results of it that cannot be read are passed over as a failed run
            // with no artifact is.
            return match ended_well {
                true => Listing::Fault(one_line(why)),
                false => Listing::Nothing,
            };
        }
        if read.as_ref().is_ok_and(|read| !read.unbuilt.is_empty()) {
            return match ended_well {
                true => Listing::Fault("its results name a unit it did not build".to_string()),
                false => Listing::Nothing,
            };
        }
        let jobs = self.looks.jobs(&self.api, run.id, Duration::ZERO).await;
        self.looks.forget(run.id);
        let jobs = match jobs {
            Ok(jobs) => jobs,
            Err(failed) => {
                let failed = told(failed);
                let why = format!("its jobs could not be read: {}", one_line(&failed.why));
                return match (failed.hindrance.is_some(), ended_well) {
                    (true, _) => Listing::Hindered(why),
                    (false, true) => Listing::Fault(why),
                    (false, false) => Listing::Nothing,
                };
            }
        };
        if unexplained(&jobs, &read).next().is_some() {
            return match ended_well {
                true => Listing::Fault("a job of it failed with no test of its own to say why".to_string()),
                false => Listing::Nothing,
            };
        }
        let read = match read {
            Ok(read) => read,
            Err(why) => return Listing::Fault(one_line(&why)),
        };
        // A job of a failed run that was cancelled and left no results ran no one knows which tests: the run's list
        // would lack them.
        let cut_short = |job: &Check| {
            matches!(job.outcome, Outcome::Broken(_)) && !read.reported.iter().any(|name| job.is_job(name))
        };
        if !ended_well && jobs.iter().any(cut_short) {
            return Listing::Nothing;
        }
        let runners = self.declared_machines();
        let tests = (read.cases.iter())
            .map(|case| Listed {
                unit: case.test.unit.clone(),
                name: case.test.name.clone(),
                outcome: match case.outcome {
                    results::Outcome::Passed => ListedOutcome::Passed,
                    results::Outcome::Failed | results::Outcome::Stopped => ListedOutcome::Failed,
                    results::Outcome::Skipped | results::Outcome::NotStarted => ListedOutcome::Skipped,
                },
                millis: case.millis,
                machine: machine_in(
                    jobs.iter().find(|job| job.is_job(&case.job)),
                    case.machine.as_ref(),
                    &runners,
                ),
            })
            .collect();
        Listing::Whole(NightlyList {
            project: project.to_string(),
            workflow: workflow.to_string(),
            run: run.id,
            head: run.commit.clone(),
            run_at: Some(run.started),
            tests,
        })
    }

    /// When each of these commits was made, in milliseconds since 1970, and the work whose merge made it, from the work
    /// line of its message, as git in the project's clone says. A commit the clone lacks is looked for once more after
    /// main is fetched, since the commits main took since it was last fetched are what a run measures. Where the fetch
    /// fails as the network's or GitHub's own failure does, which passes by itself, the failure says it only keeps the
    /// commits from being read for now; a commit git does not know after a fetch that succeeded is a fault of the run.
    async fn made(&self, commits: &[&str]) -> Result<BTreeMap<String, (u64, Option<u64>)>, Failed> {
        let mut args = vec!["log", "--no-walk=unsorted", "--format=%H%x1f%ct%x1f%B%x1e"];
        args.extend(commits);
        let mut said = git::said(Git::Read, &self.project.repo, &args).await?;
        if !said.ok {
            Host::main(self).await.map_err(told_by_its_words)?;
            said = git::said(Git::Read, &self.project.repo, &args).await?;
        }
        if !said.ok {
            return Err(Failed::from(format!(
                "git does not know a commit the run measured, though main was fetched: {}",
                one_line(&said.err)
            )));
        }
        let mut made = BTreeMap::new();
        for record in said
            .out
            .split('\x1e')
            .map(str::trim_start)
            .filter(|record| !record.is_empty())
        {
            let mut parts = record.splitn(3, '\x1f');
            let (Some(commit), Some(time), Some(message)) = (parts.next(), parts.next(), parts.next()) else {
                return Err(Failed::from(format!(
                    "git said a commit in a form that is not read: {}",
                    one_line(record)
                )));
            };
            let time: u64 = (time.trim().parse())
                .map_err(|_| Failed::from(format!("git said {time:?} as the time of the commit {commit}")))?;
            made.insert(commit.to_string(), (time * 1000, work_line(message)));
        }
        match commits.iter().find(|commit| !made.contains_key(**commit)) {
            None => Ok(made),
            Some(commit) => Err(Failed::from(format!(
                "git did not say the commit {commit} the run measured"
            ))),
        }
    }

    /// Why a run of a nightly workflow failed, as far as it can be read: the jobs that failed, the end of what the step
    /// that failed each of them with no failed test of its own printed, and the tests, as the JUnit files in the
    /// artifact `results` say; and whether all of it was read, which it is not where GitHub's limit, its own fault or
    /// the network kept some of it from being read for now.
    async fn failure_of(&self, run: &Past, results_name: &str) -> (NightlyFound, bool) {
        let mut whole = true;
        let jobs = self.looks.jobs(&self.api, run.id, Duration::ZERO).await;
        self.looks.forget(run.id);
        let (jobs, jobs_unreadable) = match jobs {
            Ok(jobs) => (jobs, None),
            Err(failed) => {
                let failed = told(failed);
                whole &= failed.hindrance.is_none();
                (Vec::new(), Some(one_line(&failed.why)))
            }
        };
        let read = match self.api.artifact(run.id, results_name).await {
            Ok(Some(artifacts)) => results::read(&Artifact::into_files(artifacts))
                .map_err(|why| self.of_artifact(|said| &said.artifact_unreadable, results_name, &why)),
            Ok(None) => Err(self.of_artifact(|said| &said.artifact_missing, results_name, "")),
            Err(failed) => {
                let failed = told(failed);
                whole &= failed.hindrance.is_none();
                Err(self.of_artifact(|said| &said.artifact_not_fetched, results_name, &one_line(&failed.why)))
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
                    // The reading is kept for as long as the history is, so it holds the end of the step, not the
                    // whole of it, which a round is given by the result of a request.
                    Ok(said) => crate::process::tail(said.as_bytes()),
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
            Err(why) => NightlyTests::Unreadable(one_line(why)),
        };
        (
            NightlyFound {
                jobs: failed_jobs,
                jobs_unreadable,
                tests,
            },
            whole,
        )
    }
}
