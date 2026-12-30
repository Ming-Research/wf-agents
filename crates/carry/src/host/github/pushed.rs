//! The runs that the push of a call's branch started, of the workflows a request of `run_tests` names: the engine finds
//! each by the commit pushed, the file of its workflow and the branch, and follows its first attempt by run number.
//! It gives that attempt's jobs and steps and what each step printed.
//!
//! GitHub gives no program the summary of a job, so what a workflow means to say is what it prints to its log.
//!
//! The fast workflow's time limit includes queue time. At the limit the engine can cancel a first attempt that is
//! still current. It keeps the intent before sending the request so a retry can finish reading the same attempt.

use std::collections::BTreeMap;
use std::time::Duration;

use decide::{Obstacle, Retry};
use flow::agents::{CiFast, PushedWords, ResultWords, fill};
use futures_util::{StreamExt, pin_mut, stream};
use service::Along;
use tokio::time::Instant;
use work::{Time, WorkflowCancelKey, WorkflowCancelState};

use super::api::{Api, CancelReply, Check, One, Outcome, Run, RunAt};
use super::fast::{job_line, steps_said};
use super::{GitHub, TRIALS, log, span};
use crate::held::Stop;
use crate::host::{Failed, output};

/// What the runs of the workflows a request names are followed by: the commit pushed, the branch it was pushed to, the
/// workflows named, and the project's fast workflow, whose time a run may take.
pub(super) struct Pushing<'a> {
    pub(super) commit: &'a str,
    pub(super) branch: &'a str,
    pub(super) workflows: &'a [String],
    pub(super) fast: &'a CiFast,
}

/// Whether and how the engine cut a run short.
enum Ended {
    /// It did not: the run ended as it did by itself, or as someone else made it.
    Never,
    /// It cancelled the run for taking longer than it may, and the run ended cancelled.
    OverLimit,
    /// It cancelled the run for taking longer than it may, and GitHub had not ended it a time the run may take after.
    Unended,
    /// An intent was saved, and GitHub's answer is unknown.
    Unknown,
    /// GitHub answered that the run could not be cancelled.
    Conflict,
    /// GitHub refused the cancellation, with the reason it gave.
    Refused(String),
    /// GitHub did not identify attempt 1 as the current attempt.
    AttemptUnknown,
    /// GitHub identified a newer attempt, which the engine leaves alone.
    NewAttempt,
}

/// What a job's log said of each step of the workflow, or why the log could not be read.
pub(super) type Printed = Result<Vec<(log::SectionKind<String>, String)>, String>;

/// A run, followed to its end: its jobs, how it ended, and what each job's log said.
struct Followed {
    workflow: String,
    run: Run,
    jobs: Vec<Check>,
    ended: Ended,
    limit: Duration,
    /// The labels the jobs asked for that still waited for a runner as the engine cancelled the run; none where no job
    /// did, and where the engine did not cancel it.
    queued: Option<Vec<String>>,
    printed: Vec<(u64, Printed)>,
}

impl<A: Api> GitHub<A> {
    /// A restart can read a saved limit before the call's wait was handed to the engine.
    pub(super) fn pushed_limit(&self, stop: &Stop) -> Result<(), Failed> {
        if let Some((until, why)) = stop.workflow_cancel_limit(&self.api.repository().to_ascii_lowercase())
            && self.config.machines.now()?.0 < until.0
        {
            return Err(Failed::held(
                why,
                Obstacle::Limit,
                Some(Retry::At(until.0.div_ceil(1000))),
            ));
        }
        Ok(())
    }

    /// What GitHub lists of the run of each workflow the request names that the push of the commit started, said as
    /// `[pushed]` of the tool's file says it, the workflows followed together: a run that ended, or was cut short for
    /// taking longer than the fast workflow may. None where it was told to stop.
    pub(super) async fn push_started(&self, pushing: &Pushing<'_>, stop: &Stop) -> Result<Option<String>, Failed> {
        let limit = flow::agents::span(&pushing.fast.too_long).map_err(|why| format!("ci.fast.too_long: {why}"))?;
        let tool = self.tool()?;
        let words = tool.pushed.as_ref().ok_or("the words of run_tests have no [pushed]")?;
        let result = tool.result.as_ref().ok_or("the words of run_tests have no [result]")?;
        let (poll, start) = (self.config.fast_poll, self.tuned().start);
        let listing = tokio::time::Instant::now();
        let mut missing: BTreeMap<String, usize> = pushing
            .workflows
            .iter()
            .enumerate()
            .map(|(index, workflow)| (format!(".github/workflows/{workflow}"), index))
            .collect();
        let lists = stream::unfold(false, |again| async move {
            if again {
                tokio::time::sleep(poll).await;
            }
            Some((self.api.commit_runs(pushing.commit, pushing.branch).await, true))
        });
        pin_mut!(lists);
        let mut following = stream::FuturesUnordered::new();
        let mut said = vec![String::new(); pushing.workflows.len()];
        while !missing.is_empty() || !following.is_empty() {
            tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                Some((index, followed)) = following.next(), if !following.is_empty() => {
                    let Some(followed) = followed? else { return Ok(None) };
                    stop.part_ended(Some(index));
                    said[index] = self::said(words, result, pushing.commit, &followed);
                }
                Some(listed) = lists.next(), if !missing.is_empty() => {
                    let (mut listed, all) = listed?;
                    listed.sort_unstable_by_key(|pushed| pushed.run.id);
                    for pushed in listed {
                        if pushed.branch == pushing.branch && let Some(index) = missing.remove(&pushed.path) {
                            stop.say_part(index, Along::Runs { at: pushed.run.url.clone(), queued_for: None });
                            let workflow = &pushing.workflows[index];
                            following.push(async move {
                                let attempt = RunAt { id: pushed.run.id, attempt: Some(1) };
                                let _forget = self.looks.forget_on_drop(attempt);
                                let result = self.follow_run(workflow, attempt, pushed.run, limit, stop).await;
                                (index, result)
                            });
                        }
                    }
                    if listing.elapsed() >= start {
                        for index in std::mem::take(&mut missing).into_values() {
                            said[index] = missing_run(words, pushing, &pushing.workflows[index], start, all);
                        }
                    }
                }
            }
        }
        Ok(Some(said.join("\n\n")))
    }

    /// Follow the attempt created by the push, even if GitHub's list shows a later attempt.
    async fn follow_run(
        &self,
        workflow: &str,
        attempt: RunAt,
        listed: Run,
        limit: Duration,
        stop: &Stop,
    ) -> Result<Option<Followed>, Failed> {
        let poll = self.config.fast_poll;
        let kept = stop.workflow_cancellations(&self.api.repository().to_ascii_lowercase(), attempt.id);
        let key = kept.as_ref().map(|(key, _)| key);
        let mut cancellation = match kept.as_ref() {
            Some((key, work)) => Cancellation::recover(work, key, || self.config.machines.now())?,
            None => None,
        };
        let mut run = if listed.attempt == attempt.attempt && cancellation.is_none() {
            listed
        } else {
            let Some(run) = self.original_run(attempt, stop).await? else {
                return Ok(None);
            };
            run
        };
        let mut deadline = match &cancellation {
            Some(saved) => saved.deadline,
            None => remaining_deadline(self.config.machines.now()?, run.created, limit),
        };
        let mut skipped = None;
        while !run.completed {
            if Instant::now() >= deadline {
                if cancellation.is_some() {
                    break;
                }
                let Some(waiting) = self
                    .jobs_of(attempt, Duration::ZERO, stop)
                    .await
                    .map_err(original_failure)?
                else {
                    return Ok(None);
                };
                // The cancel endpoint names only a run number. Read its current attempt without a cached answer.
                let current = tokio::select! {
                    biased;
                    () = stop.told() => return Ok(None),
                    current = self.api.one_run(attempt.id.into(), None) => current?,
                };
                let One::Run { run: current, .. } = current else {
                    return Err(format!("GitHub did not identify the current attempt of run {}", attempt.id).into());
                };
                if current.id != attempt.id || current.attempt != attempt.attempt {
                    skipped = Some(match current.attempt {
                        Some(n) if current.id == attempt.id && n > 1 => Ended::NewAttempt,
                        _ => Ended::AttemptUnknown,
                    });
                    let Some(next) = self.original_run(attempt, stop).await? else {
                        return Ok(None);
                    };
                    run = next;
                    break;
                }
                if current.completed {
                    run = current;
                    break;
                }
                let Some(sent) = self.cancel_original(attempt, key, limit, &waiting, stop).await? else {
                    return Ok(None);
                };
                deadline = sent.deadline;
                cancellation = Some(sent);
                let Some(next) = self.original_run(attempt, stop).await? else {
                    return Ok(None);
                };
                run = next;
                continue;
            }
            tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                () = tokio::time::sleep(poll.min(deadline.saturating_duration_since(Instant::now()))) => {}
            }
            let Some(next) = self.original_run(attempt, stop).await? else {
                return Ok(None);
            };
            run = next;
        }

        let (ended, queued, limit) = match cancellation {
            Some(saved) => (saved.ended(&run), saved.queued, saved.limit),
            None => match skipped {
                Some(reason) => (reason, None, limit),
                None => (Ended::Never, None, limit),
            },
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        let jobs = if run.completed && !remaining.is_zero() {
            self.ended_jobs(attempt, remaining, poll, stop).await
        } else {
            self.jobs_of(attempt, Duration::ZERO, stop).await
        }
        .map_err(original_failure)?;
        let Some(jobs) = jobs else {
            return Ok(None);
        };
        let mut printed = Vec::new();
        for job in jobs.iter().filter(|job| ran(&job.outcome)) {
            let read = tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                read = self.printed_by(job) => read?,
            };
            printed.push((job.id, read));
        }
        Ok(Some(Followed {
            workflow: workflow.to_string(),
            run,
            jobs,
            ended,
            limit,
            queued,
            printed,
        }))
    }

    /// What each step of the job's log printed; why where the log cannot be read, and an error where it cannot only for
    /// now, so that the call is tried again.
    pub(super) async fn printed_by(&self, job: &Check) -> Result<Printed, Failed> {
        Ok(match self.api.log(job.id).await {
            Ok(text) => Ok(log::run_steps(&text, &job.steps)),
            // GitHub's limit, its own fault or the network keeps the log from being read for now: the call is tried
            // again.
            Err(failed) => match crate::acts::failing::told(failed) {
                failed if failed.hindrance.is_some() => return Err(failed),
                failed => Err(failed.why),
            },
        })
    }

    async fn original_run(&self, attempt: RunAt, stop: &Stop) -> Result<Option<Run>, Failed> {
        let run = tokio::select! {
            biased;
            () = stop.told() => return Ok(None),
            run = self.looks.run(&self.api, attempt, Duration::ZERO) => run.map_err(original_failure)?,
        };
        if run.id != attempt.id || run.attempt.is_some_and(|n| Some(n) != attempt.attempt) {
            return Err(format!(
                "GitHub returned another run or attempt when asked for attempt 1 of run {}",
                attempt.id
            )
            .into());
        }
        Ok(Some(run))
    }

    async fn cancel_original(
        &self,
        attempt: RunAt,
        key: Option<&WorkflowCancelKey>,
        limit: Duration,
        jobs: &[Check],
        stop: &Stop,
    ) -> Result<Option<Cancellation>, Failed> {
        let queued = {
            let mut waiting = jobs.iter().filter(|job| job.outcome == Outcome::Queued).peekable();
            waiting.peek().is_some().then(|| {
                let mut labels: Vec<_> = waiting.flat_map(|job| job.labels.clone()).collect();
                labels.sort();
                labels.dedup();
                labels
            })
        };
        let time = self.config.machines.now()?;
        let limit_ms = u64::try_from(limit.as_millis()).map_err(|why| format!("pushed workflow time limit: {why}"))?;
        let kept = stop.keep_workflow_cancel(
            key,
            WorkflowCancelState::Intent {
                time,
                limit_ms,
                queued: queued.clone(),
            },
        );
        let kept = tokio::select! {
            biased;
            () = stop.told() => return Ok(None),
            kept = kept => kept,
        };
        if !kept {
            return Err(Failed::passing(
                "The engine could not keep the intent to cancel the pushed workflow",
            ));
        }
        let reply = tokio::select! {
            biased;
            () = stop.told() => return Ok(None),
            reply = self.api.cancel(attempt.id) => reply?,
        };
        let answered = Instant::now();
        let answer = match &reply {
            CancelReply::Accepted => WorkflowCancelState::Accepted {
                time: self.config.machines.now()?,
            },
            CancelReply::Conflict => WorkflowCancelState::Conflict,
            CancelReply::Refused(failed) => WorkflowCancelState::Refused {
                why: failed.why.clone(),
                retry_at: None,
            },
            CancelReply::Limited { failed, retry } => {
                let since = self.config.machines.now()?;
                let until = match retry {
                    Retry::In(seconds) => since.0.saturating_add(seconds.saturating_mul(1000)),
                    Retry::At(seconds) => seconds.saturating_mul(1000),
                };
                WorkflowCancelState::Refused {
                    why: failed.why.clone(),
                    retry_at: Some(Time(until)),
                }
            }
            CancelReply::TimedOut(failed) => {
                let retry = failed.hindrance.and_then(|held| held.retry);
                return Err(Failed {
                    http: failed.http,
                    ..Failed::held(&failed.why, Obstacle::Network, retry)
                });
            }
        };
        if !stop.keep_workflow_cancel(key, answer).await {
            return Err(Failed::passing(
                "The engine could not keep GitHub's answer to the cancellation",
            ));
        }
        if let CancelReply::Limited { failed, .. } = reply {
            return Err(failed);
        }
        let deadline = if matches!(reply, CancelReply::Accepted) {
            answered + limit
        } else {
            answered
        };
        Ok(Some(Cancellation {
            deadline,
            limit,
            queued,
            reply: Some(reply),
        }))
    }
}

/// Subtracts time already spent, including queue time, then waits on the clock that cannot jump.
fn remaining_deadline(now: Time, since: u64, limit: Duration) -> Instant {
    let elapsed = Duration::from_millis(now.0.saturating_sub(since));
    Instant::now() + limit.saturating_sub(elapsed)
}

/// The saved intent bounds recovery even if no reply was kept. An acceptance starts the wait for GitHub to end it.
struct Cancellation {
    deadline: Instant,
    limit: Duration,
    queued: Option<Vec<String>>,
    reply: Option<CancelReply>,
}

impl Cancellation {
    fn recover(
        work: &work::Work,
        key: &WorkflowCancelKey,
        now: impl FnOnce() -> Result<Time, String>,
    ) -> Result<Option<Self>, String> {
        let Some(WorkflowCancelState::Intent { time, limit_ms, queued }) = work
            .workflow_cancellations
            .get(&(key.clone(), false))
            .map(|entry| &entry.state)
        else {
            return Ok(None);
        };
        let (from, reply) = match work
            .workflow_cancellations
            .get(&(key.clone(), true))
            .map(|entry| &entry.state)
        {
            Some(WorkflowCancelState::Accepted { time }) => (*time, Some(CancelReply::Accepted)),
            Some(WorkflowCancelState::Conflict) => (*time, Some(CancelReply::Conflict)),
            Some(WorkflowCancelState::Refused { why, .. }) => (*time, Some(CancelReply::Refused(Failed::refused(why)))),
            // The intent could have been saved before sending or before the answer was lost.
            None => (*time, None),
            Some(WorkflowCancelState::Intent { .. }) => {
                return Err("a cancellation intent is stored as its answer".to_string());
            }
        };
        let limit = Duration::from_millis(*limit_ms);
        let deadline = match &reply {
            Some(CancelReply::Conflict | CancelReply::Refused(_)) => Instant::now(),
            _ => remaining_deadline(now()?, from.0, limit),
        };
        Ok(Some(Self {
            deadline,
            limit,
            queued: queued.clone(),
            reply,
        }))
    }

    fn ended(&self, run: &Run) -> Ended {
        match &self.reply {
            Some(CancelReply::Accepted) if !run.completed => Ended::Unended,
            Some(CancelReply::Accepted) if run.cancelled() => Ended::OverLimit,
            Some(CancelReply::Accepted) => Ended::Never,
            Some(CancelReply::Conflict) => Ended::Conflict,
            Some(CancelReply::Refused(failed)) => Ended::Refused(failed.why.clone()),
            Some(CancelReply::Limited { .. } | CancelReply::TimedOut(_)) => {
                unreachable!("the wait must be handed to the engine before reading the run again")
            }
            None => Ended::Unknown,
        }
    }
}

fn original_failure(failed: Failed) -> Failed {
    failed.said(|why| format!("could not read the first attempt of the pushed workflow: {why}"))
}

/// What a complete or partial list tells about a workflow that GitHub did not list in time.
fn missing_run(words: &PushedWords, pushing: &Pushing<'_>, workflow: &str, start: Duration, all: bool) -> String {
    if !all {
        return fill(&words.list_cut, &[("workflow", workflow), ("commit", pushing.commit)]);
    }
    fill(
        &words.no_run,
        &[
            ("workflow", workflow),
            ("branch", pushing.branch),
            ("commit", pushing.commit),
            ("waited", &span(start)),
            ("pattern", &format!("`{TRIALS}**`")),
        ],
    )
}

/// What each step of a job's log printed, as `[pushed]` says it and as a failed test's output is, or why the log could
/// not be read.
pub(super) fn printed_said(
    words: &PushedWords,
    result: &ResultWords,
    printed: &Printed,
    pushed_job: Option<&Check>,
) -> Vec<String> {
    let steps = match printed {
        Ok(steps) => steps,
        Err(why) => {
            let why: Vec<&str> = why.split_whitespace().collect();
            return vec![fill(&result.log_unreadable, &[("why", &why.join(" "))])];
        }
    };
    let mut lines = Vec::new();
    for (kind, printed) in steps {
        lines.push(match kind {
            log::SectionKind::Header(name) => match (pushed_job, &words.step_header) {
                (Some(_), Some(header)) => fill(header, &[("command", name)]),
                _ => words.unassigned.clone(),
            },
            log::SectionKind::Output { name, position } => {
                let checkout = name
                    .strip_prefix("Run actions/checkout@")
                    .is_some_and(|reference| !reference.is_empty());
                let step = position.and_then(|at| pushed_job.and_then(|job| job.steps.get(at)));
                let heading = match (checkout, step.map(|step| &step.outcome)) {
                    (true, Some(Outcome::Passed)) => words.checkout_passed.as_ref(),
                    (true, Some(Outcome::Failed(_))) => words.checkout_failed.as_ref(),
                    _ => None,
                };
                // default: only a confirmed checkout in a named workflow has a separate output heading.
                fill(heading.unwrap_or(&words.printed), &[("command", name)])
            }
            log::SectionKind::Unassigned => words.unassigned.clone(),
        });
        lines.push(output::said(&result.output, printed));
    }
    lines
}

/// Whether a job started: it has a log.
pub(super) fn ran(outcome: &Outcome) -> bool {
    !matches!(outcome, Outcome::Queued | Outcome::Skipped)
}

/// What a followed run says: how it came, each job as a result says a job, beneath it its steps as GitHub lists them,
/// and what each step of its log printed, said as a failed test's output is.
fn said(words: &PushedWords, result: &ResultWords, commit: &str, followed: &Followed) -> String {
    let conclusion = || match followed.run.conclusion.as_deref() {
        Some(outcome) => fill(&words.came_concluded, &[("outcome", outcome)]),
        None if followed.run.completed => words.came_unknown.clone(),
        None => words.still_running.clone(),
    };
    let came = match &followed.ended {
        Ended::OverLimit | Ended::Unended => {
            let unended = match &followed.ended {
                Ended::Unended => result.over_limit_unended.as_str(),
                _ => "",
            };
            fill(
                &result.over_limit,
                &[("limit", &span(followed.limit)), ("unended", unended)],
            )
        }
        Ended::Never if followed.run.cancelled() => words.came_cancelled.clone(),
        Ended::Never => conclusion(),
        Ended::Refused(why) => fill(
            &words.cancel_refused,
            &[
                ("limit", &span(followed.limit)),
                ("why", why),
                ("status", &conclusion()),
            ],
        ),
        ended => {
            let reason = match ended {
                Ended::Unknown => &words.cancel_unknown,
                Ended::Conflict => &words.cancel_conflict,
                Ended::AttemptUnknown => &words.cancel_attempt_unknown,
                Ended::NewAttempt => &words.cancel_new_attempt,
                Ended::Never | Ended::OverLimit | Ended::Unended | Ended::Refused(_) => unreachable!(),
            };
            fill(reason, &[("limit", &span(followed.limit)), ("status", &conclusion())])
        }
    };
    let mut lines = vec![fill(
        &words.head,
        &[
            ("workflow", &followed.workflow),
            ("commit", commit),
            ("url", &followed.run.url),
            ("came", &came),
        ],
    )];
    for job in &followed.jobs {
        lines.push(job_line(result, job));
        lines.extend(steps_said(result, job));
        if let Some((_, printed)) = followed.printed.iter().find(|(id, _)| *id == job.id) {
            lines.extend(printed_said(words, result, printed, Some(job)));
        }
    }
    if matches!(followed.ended, Ended::Unended | Ended::OverLimit)
        && let Some(labels) = &followed.queued
    {
        let labels = match labels.is_empty() {
            true => words.labels_none.clone(),
            false => labels.join(", "),
        };
        lines.push(fill(&words.queued, &[("labels", &labels)]));
    }
    lines.join("\n")
}
