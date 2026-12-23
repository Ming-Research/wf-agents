//! What the check of the settings reads of GitHub for a project, before the engine that would read it is installed: the
//! reads the engine makes, made by the code the engine makes them with, and none that changes anything. The runs of the
//! workflows it runs by hand, and the jobs of the newest; the latest runs of the nightly workflows, judged as the watch
//! of them judges them; the open pull requests and those whose head is main; whether the fast and full checks have
//! runners online, and how many are busy; and how many requests the App may still make. A read that cannot be made
//! is said with GitHub's words, and the others are made all the same.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use store::NightlyState;
use work::Time;

use super::GitHub;
use super::api::{Api, RateLimit, Run, WINDOW};
use super::fast::{HOSTED, Online, unreadable_said};
use super::gh::PAGE;
use super::nightly::Seen;

/// One read of GitHub, and what it came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    /// What was read, in words.
    pub what: String,
    /// What was found, or GitHub's words for why it could not be read.
    pub said: Result<String, String>,
}

impl Looked {
    fn found(what: impl Into<String>, said: impl Into<String>) -> Looked {
        Looked {
            what: what.into(),
            said: Ok(said.into()),
        }
    }

    fn unreadable(what: impl Into<String>, why: impl Into<String>) -> Looked {
        Looked {
            what: what.into(),
            said: Err(why.into()),
        }
    }
}

/// How many requests a number of them is, said as the engine's words say it.
fn plural(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

impl<A: Api> GitHub<A> {
    /// Every read of GitHub the engine makes of this project, made once, as of the time `now`.
    pub async fn look(&self, now: Time) -> Vec<Looked> {
        let main = self.project.main.as_str();
        let given = self.given();
        let ci = given.ci.as_ref();
        let mut looked = Vec::new();
        // The workflows the engine runs by hand on main.
        let mut by_hand: Vec<&str> = Vec::new();
        if let Some(ci) = ci {
            by_hand.push(&ci.fast.workflow);
            by_hand.extend(ci.full.workflows.iter().map(String::as_str));
            by_hand.extend(ci.measure.values().map(|measurement| measurement.workflow.as_str()));
        }
        by_hand.sort_unstable();
        by_hand.dedup();
        for workflow in by_hand {
            let what = format!("the runs of {workflow} on {main}");
            match self.looks.runs(&self.api, workflow, main, Duration::ZERO).await {
                Err(failed) => looked.push(Looked::unreadable(what, failed.why)),
                Ok(found) => {
                    // GitHub says whether the runs it listed are every run there is; the engine reads the runs made
                    // since a time only where they are not, and a list that is cut is what 100 runs may not be all of.
                    let runs = plural(found.runs.len(), "run", "runs");
                    let said = match found.all {
                        true => format!("{runs}, all there are"),
                        false => format!("{runs}, the latest of more"),
                    };
                    looked.push(Looked::found(what, said));
                    if !found.all {
                        looked.push(self.runs_made_since(workflow, &found.runs).await);
                    }
                    if let Some(newest) = found.runs.first() {
                        let what = format!("the newest run of {workflow} by its number, {}", newest.url);
                        looked.push(match self.looks.run(&self.api, newest.id, Duration::ZERO).await {
                            Ok(run) => {
                                let state = match (run.completed, run.started) {
                                    (true, _) => "it has completed",
                                    (false, true) => "it is under way",
                                    (false, false) => "it has not started",
                                };
                                Looked::found(what, format!("run {}, {state}", run.id))
                            }
                            Err(failed) => Looked::unreadable(what, failed.why),
                        });
                        let what = format!("the jobs of the newest run of {workflow}, {}", newest.url);
                        looked.push(match self.looks.jobs(&self.api, newest.id, Duration::ZERO).await {
                            Ok(jobs) => Looked::found(what, plural(jobs.len(), "job", "jobs")),
                            Err(failed) => Looked::unreadable(what, failed.why),
                        });
                        self.looks.forget(newest.id);
                    }
                }
            }
        }
        if let Some(nightly) = ci.and_then(|ci| ci.nightly.as_ref()) {
            for workflow in &nightly.workflows {
                let what = format!("the latest run of {workflow} on {main}");
                let read = self
                    .read_nightly("", workflow, nightly, &mut Seen::default(), now)
                    .await;
                let run = match &read.run {
                    Some(run) => format!(" ({})", run.url),
                    None => String::new(),
                };
                let said = match (read.state, read.why) {
                    (NightlyState::Unreadable, Some(why)) => Err(why),
                    (NightlyState::Unreadable, None) => Err("it could not be read".to_string()),
                    (NightlyState::Passed, _) => Ok(format!("it passed{run}")),
                    (NightlyState::Failed, _) => Ok(format!("it failed{run}")),
                    (NightlyState::NotRun, Some(why)) => Ok(format!("{why}{run}")),
                    (NightlyState::NotRun, None) => Ok(format!("it has not run as it usually does{run}")),
                    (NightlyState::CadenceUnknown, _) => Ok(format!(
                        "it passed, and its recent runs do not tell how often it runs{run}"
                    )),
                    (NightlyState::Off, _) => Ok(format!("it is turned off on GitHub{run}")),
                    (NightlyState::NotDue, why) => {
                        // default: a NotDue reading the engine makes always has its why, since settle sets it; one kept
                        // with none says so in the driver's words for the same gap, not with an empty reason.
                        let why = why.unwrap_or_else(|| driver::nightly::NO_REASON.to_string());
                        Ok(format!("{why}{run}"))
                    }
                };
                looked.push(Looked { what, said });
            }
        }
        looked.push(match self.api.open_pulls().await {
            Ok(pulls) => Looked::found(
                "the open pull requests",
                plural(pulls.len(), "pull request", "pull requests"),
            ),
            Err(failed) => Looked::unreadable("the open pull requests", failed.why),
        });
        let what = format!("the pull requests whose head is {main}");
        looked.push(match self.api.pulls(main).await {
            Ok(pulls) => Looked::found(what, plural(pulls.len(), "pull request", "pull requests")),
            Err(failed) => Looked::unreadable(what, failed.why),
        });
        // A machine used only for measurements can be off until a measurement needs it. Still check its
        // workflow above, and check the machine here if ordinary checks also run on it.
        let mut checks: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for ci in ci.into_iter() {
            for (workflow, runners) in [("ci.fast", &ci.fast.runners), ("ci.full", &ci.full.runners)] {
                for runner in runners.iter().map(String::as_str).filter(|runner| *runner != HOSTED) {
                    checks.entry(runner).or_default().insert(workflow);
                }
            }
        }
        for (runner, workflows) in checks {
            let needed = workflows.into_iter().collect::<Vec<_>>().join(" and ");
            let what = format!("whether a runner labelled {runner} is online");
            let (online, seen) = self.online_seen(runner).await;
            looked.push(match online {
                // The count is what the engine says of the machine's runners where it judges the machine's load: where a
                // list was not read, it is of the lists read, so that it says at least that many.
                Online::Yes => match seen {
                    Some(seen) if seen.unreadable.is_empty() => {
                        Looked::found(what, format!("{} online, {} busy", seen.online, seen.busy))
                    }
                    Some(seen) => Looked::found(
                        what,
                        format!(
                            "at least {} online, at least {} busy; not read: {}",
                            seen.online,
                            seen.busy,
                            unreadable_said(&seen.unreadable)
                        ),
                    ),
                    None => Looked::found(what, "one is online; how many are busy cannot be told"),
                },
                Online::No => Looked::unreadable(what, format!("no runner of that label is online; used by {needed}")),
                Online::Unknown(why) => Looked::unreadable(what, format!("it cannot be told: {why}")),
            });
        }
        looked
    }

    /// The runs by hand of the workflow made since the oldest of its latest runs, which are not every run there is: read
    /// as the engine reads them where the latest runs do not hold the run it looks for, page after page, which is the read
    /// that failed on 2026-11-30. Said with how many it read, over how many pages, and whether that is every run made
    /// since or the most GitHub gives.
    async fn runs_made_since(&self, workflow: &str, latest: &[Run]) -> Looked {
        let main = self.project.main.as_str();
        let what = format!("the runs of {workflow} on {main} made since the oldest of the latest");
        let Some(since) = latest.iter().map(|run| run.created).min() else {
            return Looked::unreadable(what, "there are no latest runs to count back from");
        };
        match self.api.runs_since(workflow, main, since).await {
            Err(failed) => Looked::unreadable(what, failed.why),
            Ok(window) => {
                let pages = match window.complete {
                    true => window.runs.len() / PAGE + 1,
                    false => WINDOW / PAGE,
                };
                let runs = plural(window.runs.len(), "run", "runs");
                let pages = plural(pages, "page", "pages");
                Looked::found(
                    what,
                    match window.complete {
                        true => format!("{runs}, every one made since, read in {pages}"),
                        false => format!("{runs}, the most GitHub gives and not every one made since, read in {pages}"),
                    },
                )
            }
        }
    }

    /// How many requests the App may still make, as of the time `now`: every project the App serves shares them, so
    /// that one project's host says them for all.
    pub async fn rate(&self, now: Time) -> Looked {
        match self.api.rate_limit().await {
            Ok(rate) => limit(rate, now),
            Err(failed) => Looked::unreadable(LIMIT, failed.why),
        }
    }
}

/// The reads of each of these hosts, made together, each host's own in the order [`GitHub::look`] makes them, and how
/// many requests the App may still make, read with them and said once, by the first host: every host's project is
/// served by the same App, so its requests are the same for all of them. None is said where there is no host.
pub async fn look_together<'a, A: Api + 'a>(
    hosts: impl IntoIterator<Item = &'a GitHub<A>>,
    now: Time,
) -> (Vec<Vec<Looked>>, Option<Looked>) {
    let hosts: Vec<&GitHub<A>> = hosts.into_iter().collect();
    let reads = futures_util::future::join_all(hosts.iter().map(|host| host.look(now)));
    let rate = futures_util::future::OptionFuture::from(hosts.first().map(|host| host.rate(now)));
    tokio::join!(reads, rate)
}

/// What is read when the App's requests are counted.
const LIMIT: &str = "the requests GitHub lets the App make";

/// What GitHub says of the requests the App may still make: said, and a fault where none is left.
fn limit(rate: RateLimit, now: Time) -> Looked {
    let minutes = rate.resets.saturating_sub(now.0).div_ceil(60_000);
    let again = plural(minutes as usize, "minute", "minutes");
    match rate.remaining {
        0 => Looked::unreadable(LIMIT, format!("none is left: it starts again in {again}")),
        left => Looked::found(
            LIMIT,
            format!(
                "{left} of {} are left, and the count starts again in {again}",
                rate.limit
            ),
        ),
    }
}
