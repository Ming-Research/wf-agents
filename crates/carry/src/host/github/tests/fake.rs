//! GitHub for the tests of the GitHub host: a bare repository on disk that the host pushes to and fetches from, and
//! in memory the pull requests, the jobs and results each commit's runs by hand are given, the logs of the jobs, the
//! closings, and the runners each layer lists. A pull request whose head a push puts on its base reads merged, as
//! GitHub shows one, or as a test says. It keeps what it was asked, and each look at the runs of a
//! workflow, and at the jobs of a run, with whether GitHub would count it against its limit on requests: an answer of
//! the runs or the jobs counts, one that they are unchanged does not. Like GitHub, it lists the latest hundred runs of
//! a workflow, says whether they are all there are, and gives the runs made since a time up to a thousand, and one run
//! by its number. Its runs are made at times on a clock of its own, [`CLOCK_START`] and a second more for each run,
//! which the tests give the host's calls as the time they began.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::api::{
    Api, Artifact, CancelReply, Check, CheckRun, DispatchInputs, DispatchReceipt, File, Jobs, Latest, Layer, Listed,
    NewCheckRun, One, Past, Pull, Pushed, RateLimit, Run, Runners, State, Taken, WINDOW, Window,
};
use super::gh::Gh;
use crate::host::Failed;

/// GitHub, as far as the host reaches it.
pub(crate) struct Fake {
    /// The repository on GitHub.
    pub(crate) bare: PathBuf,
    state: Mutex<Kept>,
    /// Signalled by each run by hand that is asked for, after the clock was stopped where [`Fake::stops_clock_once_asked`]
    /// says.
    dispatched: tokio::sync::Notify,
}

#[derive(Default)]
struct Kept {
    drafts: BTreeMap<String, Vec<Vec<u8>>>,
    returns_dispatch_details: bool,
    first_dispatch_ids: BTreeMap<String, u64>,
    default_workflow_results: BTreeMap<String, ByHand>,
    invalid_dispatch_details: bool,
    next_run_reply: Option<Result<u64, Failed>>,
    cancel_after_listing: Option<u64>,
    rerun_during_artifact: Option<u64>,
    rerun_after_artifact: Option<u64>,
    rerun_after_current_read: Option<u64>,
    extra_attempt_after_rerun: bool,
    /// The pull requests, each with its branch.
    pulls: Vec<(String, Pull)>,
    /// Why the deletion of a branch is refused, where it is.
    refuses_delete: Option<String>,
    /// Why the close of a pull request is refused, where it is, and what the pull request reads once it was: merged
    /// where GitHub saw its head reach the base between a read of it and the close.
    refuses_close: Option<(String, State)>,
    /// Why the reads of a branch's pull requests are refused from the first refused close on, where they are.
    refuses_reads_after_close: Option<String>,
    /// Why the reads of a branch's pull requests are refused now, set by a refused close.
    refuses_reads: Option<String>,
    /// Why the list of every open pull request is refused, where it is.
    refuses_listing: Option<String>,
    /// A workflow and why one read of its runs is refused, once the next run by hand has been asked for.
    refuses_runs_next: Option<(String, String)>,
    /// The workflow and why the next read of its runs is refused.
    refuses_runs_once: Option<(String, String)>,
    refuses_run_window_once: Option<Failed>,
    short_run_window: bool,
    held_run_window: Option<(tokio::sync::oneshot::Sender<()>, tokio::sync::oneshot::Receiver<()>)>,
    /// Why the read of one pull request by its number is refused, where it is.
    refuses_pull: Option<String>,
    /// The attempt GitHub says a run by hand is, by its workflow and by how many runs of the same workflow on the same
    /// commit the host asked for before it; a run named by none is attempt 1, the first of its run.
    attempts: BTreeMap<(String, usize), Option<u64>>,
    /// The check runs recorded on commits, each with its commit, in the order they were made.
    check_runs: Vec<(String, CheckRun)>,
    /// What the host asked to have recorded, in the order it asked, whatever became of it.
    recorded: Vec<NewCheckRun>,
    /// Why recording a check run is refused, where it is.
    refuses_check_run: Option<String>,
    /// What an open pull request reads once a push puts its head on its base, as GitHub shows a pull request merged
    /// where it sees its head reach the base: merged where no test said, closed or open where a test says so.
    reaches: Option<State>,
    /// The pull requests whose head the base held already as each was opened, which no push merges.
    held_at_open: Vec<u64>,
    /// How many of the next lists of pull requests leave out those opened already, as a list read just before another
    /// opened one does.
    hidden: usize,
    /// The runs by hand, in the order they were asked for.
    runs: Vec<Dispatched>,
    /// What a run by hand on each commit gives: its jobs, and the artifact it uploads with its name.
    fast: BTreeMap<String, ByHand>,
    /// What a run by hand of a workflow on a commit gives, by the workflow and the commit, in place of what the commit's
    /// runs give.
    of_workflow: BTreeMap<(String, String), ByHand>,
    /// What the runs by hand of a workflow on a commit give, one after another in the order they were asked for, the last
    /// given to each run after them, in place of what `of_workflow` and the commit's runs give.
    in_turn: BTreeMap<(String, String), Vec<ByHand>>,
    /// What a run by hand of a workflow on a commit gives after its job has been run again in its run, one pair for
    /// each time, the last given to every rerun after them.
    after_rerun: BTreeMap<(String, String), Vec<ByHand>>,
    /// Why running a job again is refused, where it is, and whether the run goes on to its next attempt all the same, as
    /// GitHub's refusal of a job whose run is already going on again may be.
    refuses_rerun: Option<(String, bool)>,
    /// How many looks at a run, of the runs and of one by its number, GitHub takes to show the next attempt once a job
    /// was asked to run again: none shows it at once.
    rerun_shows_after: usize,
    /// Why every look at the runs of a workflow is refused from the moment a job is asked to run again, where it is.
    refuses_runs_after_rerun: Option<String>,
    /// Whether a run goes on, not complete, in the attempt a job asked to run again begins, as a run that takes minutes.
    reruns_go_on: bool,
    reruns_are_cancelled: bool,
    /// Why a run by hand is refused, where every one is.
    refuses_dispatch: Option<String>,
    /// What is done each time a run by hand is asked for, as a refresh of the project's declaration is while a request
    /// of the host runs.
    on_dispatch: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    /// The number of runs by hand asked for at which the runtime's clock is stopped, in the dispatch that makes it.
    stops_at: Option<usize>,
    /// Why a run by hand of each workflow named here is refused, where it is.
    refuses_workflow: BTreeMap<String, String>,
    /// Why reading what a run uploaded is refused, where it is.
    refuses_artifact: Option<String>,
    refuses_workflow_artifact: Option<(String, String)>,
    command_artifact: Option<(u64, Arc<Gh>)>,
    /// How many artifacts of each name a run is said to hold; none is one.
    copies: usize,
    /// Why reading the log of a job is refused, where it is.
    refuses_log: Option<String>,
    /// Whether GitHub lists none of the runs by hand, though it took them.
    hides_runs: bool,
    /// The number of the first run by hand GitHub does not list yet, where the latest are not listed.
    unlisted_from: Option<usize>,
    only_listed_by_date: Vec<u64>,
    /// The commits none of whose runs by hand is listed.
    unlisted_commits: Vec<String>,
    /// The commit whose next run by hand is refused, with these words.
    refuses_commit_once: Option<(String, String)>,
    /// The commit whose next run by hand waits to be answered until it is released.
    held_dispatch: Option<(
        String,
        tokio::sync::oneshot::Sender<()>,
        tokio::sync::oneshot::Receiver<()>,
    )>,
    /// Why listing the runs by hand of a workflow is refused, where it is.
    refuses_runs: Option<String>,
    held_run_list: Option<(
        Option<String>,
        tokio::sync::oneshot::Sender<()>,
        tokio::sync::oneshot::Receiver<()>,
    )>,
    /// Whether another request runs the workflow on the same branch and commit right after each one asked here, as
    /// another check of the same work may.
    another_call: bool,
    /// Whether the runs by hand stay queued, as with no runner online.
    queued: bool,
    /// Whether the runs by hand asked for from now on have had a job run and are queued again, the next waiting for a
    /// runner.
    requeued: bool,
    /// The runners each layer lists; none listed by the repository and no organisation, where nothing was given.
    runners: Option<Runners>,
    /// Whether the runs by hand start and go on until they are finished or cancelled, as a run that takes minutes.
    going: bool,
    /// How many runs by hand are asked for before those that go on as `going` says, where only later ones do.
    going_after: Option<usize>,
    /// Commits whose runs by hand go on until a branch whose name ends so is deleted ([`Fake::goes_on_until_deleted`]).
    until_deleted: Vec<(String, String)>,
    /// Runs by hand that go on: of the workflow on the commit, from the one asked for after this many of them.
    going_from: Vec<(String, String, usize)>,
    /// Whether a cancel takes no effect when it is asked, as GitHub's does not at once: the run goes on until a test
    /// finishes or cancels it.
    holds_cancel: bool,
    held_cancel_reply: Option<(
        tokio::sync::oneshot::Sender<u64>,
        tokio::sync::oneshot::Receiver<Option<CancelReply>>,
    )>,
    stop_on_held_cancel: Option<tokio::sync::watch::Sender<bool>>,
    /// The jobs GitHub lists of a run by hand that was cancelled, where they are given: each as the cancel left it, a job
    /// a runner took with the steps it was in. Where none are given, a cancelled run lists one job no runner took.
    cancelled_jobs: Option<Vec<Check>>,
    /// How long, in whole seconds, GitHub says each run it ends cancelled had run; none where it gives no times.
    cancelled_after: Option<u64>,
    cancel_conflict: Option<&'static str>,
    cancellation_refusal: Option<&'static str>,
    cancellation_limit: Option<decide::Retry>,
    cancel_reply_lost: bool,
    hides_current_attempt: bool,
    hides_rerun_attempt: bool,
    stale_listed_run: Option<Run>,
    held_current_run: Option<(tokio::sync::oneshot::Sender<()>, tokio::sync::oneshot::Receiver<()>)>,
    refuses_attempt_once: Option<&'static str>,
    /// Whether the answer to a question of the runners waits until a test lets it go.
    holds_runners: bool,
    /// The runs asked to be cancelled, in order, each with when it was asked.
    cancelled_at: Vec<(u64, tokio::time::Instant)>,
    /// The log of each job given one, by the job's id; GitHub has no log of any other.
    logs: BTreeMap<u64, String>,
    asked: Vec<Asked>,
    /// The looks at the runs of a workflow, in order.
    looked: Vec<Looked>,
    /// The looks at the jobs of a run, in order.
    jobs_looked: Vec<Looked>,
    jobs_requested_at: Vec<super::api::RunAt>,
    /// How long to keep the next jobs response after taking its snapshot.
    jobs_delay: Option<Duration>,
    /// Pauses the next jobs request just before taking its snapshot.
    held_jobs: Option<(tokio::sync::oneshot::Sender<()>, tokio::sync::oneshot::Receiver<()>)>,
    held_log: Option<(tokio::sync::oneshot::Sender<()>, tokio::sync::oneshot::Receiver<()>)>,
    /// The looks at a run by its number, in order.
    run_looked: Vec<Looked>,
    /// The runs a schedule or a person started, which the latest runs of a workflow list, in the order they began.
    scheduled: Vec<Scheduled>,
    /// The runs a dispatch of a workflow with no inputs makes, as a start of a nightly workflow does, by the workflow, one
    /// to each dispatch in order: each is listed among the workflow's latest runs on the branch dispatched on.
    starts: BTreeMap<String, Vec<Past>>,
    /// Why the latest runs of a workflow are refused, where they are.
    refuses_latest: Option<String>,
    /// The state GitHub gives each workflow named here, by its file name; a workflow named by none is `active`.
    states: BTreeMap<String, String>,
    /// Why reading the state of a workflow is refused, where it is.
    refuses_state: Option<String>,
    /// The commit each branch is at on GitHub, where a test gave one.
    heads: BTreeMap<String, String>,
    /// The looks at the latest runs of a workflow, in order.
    latest_looked: Vec<Looked>,
    /// What GitHub says of the requests the App may still make, or why it refuses to; none where nothing was given.
    rate: Option<Result<RateLimit, String>>,
    /// Every request of the host, by the name of what it asks, in order, whatever it was answered.
    calls: Vec<&'static str>,
    /// The pull requests into main that GitHub says each commit is part of, by commit; a commit not here has none.
    commits_pulled: BTreeMap<String, Vec<u64>>,
    /// Why saying which pull requests commits are part of is refused, where it is.
    refuses_commit_pulls: Option<String>,
    /// The runs the push of a commit started, as a test gives them.
    pushed: Vec<StartedByPush>,
    /// Whether the list of the runs a push started holds only some of them, as GitHub's does where a commit has more
    /// than a page of them.
    pushed_list_cut: bool,
    /// How many looks at the runs a push started are answered with none before they list them, as GitHub lists a run
    /// moments after it is made.
    unlisted_looks: usize,
}

/// A run the push of a commit started: the commit, the file of its workflow as GitHub gives it in `path`, the branch
/// the push was to, the run and its jobs.
struct StartedByPush {
    commit: String,
    path: String,
    branch: String,
    run: Run,
    jobs: Vec<Check>,
}

/// A run another request than the host's started, as a schedule does: of which workflow, on which branch, as GitHub
/// lists it, with the jobs it has and the artifact it uploaded, with its name, where it uploaded one.
struct Scheduled {
    workflow: String,
    branch: String,
    past: Past,
    jobs: Vec<Check>,
    artifact: Option<(String, Vec<File>)>,
}

/// A look at the runs of a workflow: whether it was answered with the runs, which GitHub counts against its limit on
/// requests, or as unchanged since the answer whose entity tag it sent, which it does not.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Looked {
    pub(crate) counted: bool,
    /// When it was made.
    pub(crate) at: tokio::time::Instant,
}

/// What a run by hand gives: its jobs, and the artifact it uploads, with its name, where it uploads one.
type ByHand = (Vec<Check>, Option<(String, Vec<File>)>);

/// What one run by hand gives, as a test says it: its jobs, and the artifact it uploads with its name, where it uploads one.
pub(crate) type Turn<'a> = (Vec<Check>, Option<(&'a str, Vec<File>)>);

impl Kept {
    fn next_dispatch_id(&self, workflow: &str) -> u64 {
        self.first_dispatch_ids
            .get(workflow)
            .copied()
            .filter(|_| self.runs.iter().all(|run| run.workflow != workflow))
            // default: only the first dispatch of a workflow in an incident fixture has a supplied run ID.
            .unwrap_or_else(|| 1000 + self.runs.len() as u64)
    }
    /// A look at the runs: each run whose next attempt GitHub was to show after so many looks shows it once they have been
    /// made.
    fn look_at_runs(&mut self) {
        let going = self.reruns_go_on;
        for asked in &mut self.runs {
            if let Some(left) = asked.shows_in {
                if left <= 1 {
                    asked.shows_in = None;
                    asked.reruns += 1;
                    asked.run.attempt = asked.run.attempt.map(|attempt| attempt + 1);
                    asked.run.completed = !going || self.reruns_are_cancelled;
                    if self.reruns_are_cancelled {
                        asked.run.conclusion = Some("cancelled".into());
                    }
                } else {
                    asked.shows_in = Some(left - 1);
                }
            }
        }
    }

    /// How many runs by hand were asked for.
    fn dispatches(&self) -> usize {
        (self.asked.iter())
            .filter(|asked| matches!(asked, Asked::Dispatch { .. }))
            .count()
    }

    /// What the run by hand gives: what its workflow on its commit is given, or else what its commit is.
    fn given(&self, run: &Dispatched) -> Option<&ByHand> {
        let key = (run.workflow.clone(), run.commit.clone());
        if run.reruns > 0
            && let Some(turns) = self.after_rerun.get(&key)
        {
            return turns.get(run.reruns - 1).or(turns.last());
        }
        let turn = self
            .in_turn
            .get(&key)
            .and_then(|turns| turns.get(run.nth).or(turns.last()));
        turn.or_else(|| self.of_workflow.get(&key))
            .or_else(|| self.fast.get(&run.commit))
            .or_else(|| self.default_workflow_results.get(&run.workflow))
    }
}

/// A run by hand: of which workflow, asked for on which branch, of which commit (its input `commit`), and whether
/// another request than the host's asked for it.
struct Dispatched {
    workflow: String,
    branch: String,
    commit: String,
    another: bool,
    /// How many runs of the same workflow on the same commit the host asked for before it.
    nth: usize,
    run: Run,
    /// Whether a runner has taken a job of it: its jobs are what its commit is given where one has, and each queued
    /// where none has, as GitHub lists the jobs of a run no runner took.
    taken: bool,
    /// How many times a job of it was run again in its run, so many attempts after the first.
    reruns: usize,
    /// How many more looks at the run it takes GitHub to show the attempt a job asked to run again begins, where one
    /// was asked and the run still shows the attempt before.
    shows_in: Option<usize>,
}

/// When the run of this number was made, on the clock of the fake: the runs are numbered from 1000 and made a second
/// apart.
fn created(id: u64) -> u64 {
    CLOCK_START + (id - 1000) * 1000
}

/// The repository the fake stands for, as the runners' listing names it.
pub(crate) const REPOSITORY: &str = "acme/widgets";

/// What the jobs of a run another request asked for come to, here: its tests cancelled.
pub(crate) const ANOTHER_CALLS: &str = "cancelled by another call";

/// How many runs a page of a list of runs holds.
const PAGE: usize = 100;

/// The time of the first run the fake makes, in milliseconds since 1970: 2026-11-30 at noon UTC. A second more for
/// each.
pub(crate) const CLOCK_START: u64 = 1_796_040_000_000;

/// The id of the GitHub App the fake's check runs are made by, which the tests' host acts as.
pub(crate) const APP: u64 = 7;

/// What GitHub was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// The check runs of this name on the commit made by the App of this id.
    CheckRuns {
        commit: String,
        name: String,
        app: u64,
    },
    /// A check run of this name recorded on the commit.
    CheckRun {
        commit: String,
        name: String,
    },
    Pulls(String),
    OpenPulls,
    /// Which pull requests into the branch these commits are part of.
    CommitPulls {
        base: String,
        commits: Vec<String>,
    },
    Open {
        branch: String,
        base: String,
        title: String,
    },
    Delete(String),
    Dispatch {
        workflow: String,
        branch: String,
        inputs: Vec<(String, String)>,
    },
    Edit {
        number: u64,
        title: String,
        body: String,
    },
    Ready(String),
    Close {
        number: u64,
        comment: String,
    },
    Reopen(u64),
    Cancel(u64),
    /// The runs the push of this commit to this branch started.
    CommitRuns {
        commit: String,
        branch: String,
    },
    /// The job of this id, asked to run again in its run.
    Rerun(u64),
    Runners,
    Log(u64),
    Pull(u64),
    Latest {
        workflow: String,
        branch: String,
        tagged: bool,
    },
    /// The state of the workflow, asked for by its file name.
    State {
        workflow: String,
    },
    /// The runs of the workflow made since the time, in milliseconds since 1970.
    Since {
        workflow: String,
        since: u64,
    },
    /// The run of this number.
    One(u64),
}

impl Fake {
    pub(crate) fn first_dispatch_ids(&self, ids: &[(&str, u64)]) {
        self.kept()
            .first_dispatch_ids
            .extend(ids.iter().map(|(workflow, id)| ((*workflow).into(), *id)));
    }

    pub(crate) fn default_workflow_results(&self, workflow: &str, (jobs, artifact): Turn<'_>) {
        let artifact = artifact.map(|(name, files)| (name.into(), files));
        self.kept()
            .default_workflow_results
            .insert(workflow.into(), (jobs, artifact));
    }
    /// GitHub with a bare repository holding this repository's main branch.
    pub(crate) fn new(bare: PathBuf) -> Fake {
        Fake {
            bare,
            state: Mutex::new(Kept::default()),
            dispatched: tokio::sync::Notify::new(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has this done each time a run by hand is asked for, after the ask is accepted and before it is answered.
    pub(crate) fn on_dispatch(&self, hook: impl Fn() + Send + Sync + 'static) {
        self.kept().on_dispatch = Some(std::sync::Arc::new(hook));
    }

    /// Stops the runtime's clock in the dispatch that makes the number of runs by hand asked for this many, before the
    /// dispatch is answered or its hook runs; at once where that many were asked for already. The test then goes on from
    /// the same step of the host on a slow machine as on a fast one.
    pub(crate) fn stops_clock_once_asked(&self, runs: usize) {
        let asked = self.kept().dispatches();
        if asked >= runs {
            tokio::time::pause();
        } else {
            self.kept().stops_at = Some(runs);
        }
    }

    /// Waits until a run by hand is asked for. A run asked for before is not lost: its signal is kept for one wait.
    pub(crate) fn dispatch_notified(&self) -> impl std::future::Future<Output = ()> + '_ {
        self.dispatched.notified()
    }

    /// Gives a run by hand on the commit these jobs, and this artifact where one is given.
    pub(crate) fn fast(&self, commit: &str, jobs: Vec<Check>, artifact: Option<(&str, Vec<File>)>) {
        let artifact = artifact.map(|(name, files)| (name.to_string(), files));
        self.kept().fast.insert(commit.to_string(), (jobs, artifact));
    }

    /// Gives a run by hand of the workflow on the commit these jobs, and this artifact where one is given, whatever the
    /// commit's other runs give.
    pub(crate) fn of_workflow(
        &self,
        workflow: &str,
        commit: &str,
        jobs: Vec<Check>,
        artifact: Option<(&str, Vec<File>)>,
    ) {
        let artifact = artifact.map(|(name, files)| (name.to_string(), files));
        let key = (workflow.to_string(), commit.to_string());
        self.kept().of_workflow.insert(key, (jobs, artifact));
    }

    /// Gives the runs by hand of the workflow on the commit, the first these jobs and this artifact, the second the second
    /// pair, and so on, the last pair to every run after them: for tests that read what a test took in each of its runs.
    pub(crate) fn of_workflow_in_turn(&self, workflow: &str, commit: &str, turns: Vec<Turn<'_>>) {
        let turns = (turns.into_iter())
            .map(|(jobs, artifact)| (jobs, artifact.map(|(name, files)| (name.to_string(), files))))
            .collect();
        let key = (workflow.to_string(), commit.to_string());
        self.kept().in_turn.insert(key, turns);
    }

    /// Makes a run the push of the commit started, of the workflow whose file is `path` (`.github/workflows/<name>`, or
    /// that with `@<ref>` after it as GitHub may give it), on the branch, with these jobs. Its number is returned.
    pub(crate) fn starts_on_push(&self, commit: &str, path: &str, branch: &str, run: Run, jobs: Vec<Check>) -> u64 {
        let id = run.id;
        self.kept().pushed.push(StartedByPush {
            commit: commit.to_string(),
            path: path.to_string(),
            branch: branch.to_string(),
            run,
            jobs,
        });
        id
    }

    pub(crate) fn end_first_attempt(&self, id: u64, conclusion: &str) {
        let mut kept = self.kept();
        let started = kept
            .pushed
            .iter_mut()
            .find(|started| started.run.id == id && started.run.attempt == Some(1))
            .expect("the first attempt");
        started.run.completed = true;
        started.run.conclusion = Some(conclusion.to_string());
        for job in &mut started.jobs {
            job.outcome = super::api::Outcome::Broken(conclusion.to_string());
        }
    }

    pub(crate) fn hide_current_attempt(&self) {
        self.kept().hides_current_attempt = true;
    }

    /// Controls whether workflow listings include the attempt number of a rerun.
    pub(crate) fn hide_rerun_attempt(&self, hide: bool) {
        self.kept().hides_rerun_attempt = hide;
    }

    /// Keeps listing this snapshot while lookups by ID see the run's current attempt.
    pub(crate) fn keep_listing_run(&self, id: u64) {
        let mut kept = self.kept();
        kept.stale_listed_run = Some(
            kept.runs
                .iter()
                .find(|asked| asked.run.id == id)
                .expect("a dispatched run")
                .run
                .clone(),
        );
    }

    pub(crate) fn hold_next_current_run(
        &self,
    ) -> (tokio::sync::oneshot::Receiver<()>, tokio::sync::oneshot::Sender<()>) {
        let (began, waiting) = tokio::sync::oneshot::channel();
        let (release, finish) = tokio::sync::oneshot::channel();
        self.kept().held_current_run = Some((began, finish));
        (waiting, release)
    }

    pub(crate) fn refuse_next_attempt_read(&self, why: &'static str) {
        self.kept().refuses_attempt_once = Some(why);
    }

    pub(crate) fn refuse_cancellation(&self, why: &'static str) {
        self.kept().cancellation_refusal = Some(why);
    }

    pub(crate) fn limit_cancellation(&self, retry: decide::Retry) {
        self.kept().cancellation_limit = Some(retry);
    }

    pub(crate) fn cancel_conflicts_after_finishing(&self, conclusion: &'static str) {
        self.kept().cancel_conflict = Some(conclusion);
    }

    pub(crate) fn lose_cancel_reply(&self) {
        self.kept().cancel_reply_lost = true;
    }

    /// Says that the list of the runs a push started holds only some of them.
    pub(crate) fn lists_only_some_pushed_runs(&self) {
        self.kept().pushed_list_cut = true;
    }

    /// Says the first `looks` looks at the runs a push started list none, whatever was started.
    pub(crate) fn lists_pushed_runs_after(&self, looks: usize) {
        self.kept().unlisted_looks = looks;
    }

    /// Gives the job of this id this log, as GitHub keeps it.
    pub(crate) fn logged(&self, job: u64, log: &str) {
        self.kept().logs.insert(job, log.to_string());
    }

    /// The jobs whose logs were asked for, in order.
    pub(crate) fn logs_asked(&self) -> Vec<u64> {
        (self.kept().asked.iter())
            .filter_map(|asked| match asked {
                Asked::Log(job) => Some(*job),
                _ => None,
            })
            .collect()
    }

    /// Refuses every run by hand, with these words.
    pub(crate) fn refuse_dispatch(&self, why: &str) {
        self.kept().refuses_dispatch = Some(why.to_string());
    }

    /// Refuses every run by hand of this workflow, with these words.
    pub(crate) fn refuse_dispatch_of(&self, workflow: &str, why: &str) {
        (self.kept().refuses_workflow).insert(workflow.to_string(), why.to_string());
    }

    /// Stops refusing the runs by hand of this workflow that [`Fake::refuse_dispatch_of`] refused.
    pub(crate) fn allow_dispatch_of(&self, workflow: &str) {
        self.kept().refuses_workflow.remove(workflow);
    }

    /// Says each run held this many artifacts of each name, as a job run again in its run leaves.
    pub(crate) fn artifact_copies(&self, copies: usize) {
        self.kept().copies = copies;
    }

    /// Refuses to give what a run uploaded, with these words, until it is told otherwise.
    pub(crate) fn refuse_artifact(&self, why: Option<&str>) {
        self.kept().refuses_artifact = why.map(str::to_string);
    }

    pub(crate) fn refuse_workflow_artifact(&self, workflow: &str, why: Option<&str>) {
        self.kept().refuses_workflow_artifact = why.map(|why| (workflow.to_owned(), why.to_owned()));
    }

    pub(crate) fn read_artifact_by_command(&self, run: u64, command: Option<Gh>) {
        self.kept().command_artifact = command.map(|command| (run, Arc::new(command)));
    }

    /// Lists a run by hand of the workflow on the branch, complete, with these jobs, as GitHub lists one a person
    /// started.
    pub(crate) fn ran(&self, workflow: &str, branch: &str, jobs: Vec<Check>) {
        let mut kept = self.kept();
        let id = 1000 + kept.runs.len() as u64;
        let commit = format!("commit-{id}");
        kept.of_workflow
            .insert((workflow.to_string(), commit.clone()), (jobs, None));
        kept.runs.push(Dispatched {
            workflow: workflow.to_string(),
            branch: branch.to_string(),
            commit,
            another: false,
            nth: 0,
            run: Run {
                source: None,
                id,
                title: format!("by hand {id}"),
                started: true,
                completed: true,
                conclusion: None,
                url: format!("https://github.example/actions/runs/{id}"),
                took: None,
                cancelled_after: None,
                created: created(id),
                attempt: Some(1),
            },
            taken: true,
            reruns: 0,
            shows_in: None,
        });
    }

    /// Makes the run by hand of this workflow, the `nth` the host asks for on one commit (the first is 0), say it is this
    /// attempt, or none, as GitHub says one that a person ran again in its own run, or gives none.
    pub(crate) fn attempt_of(&self, workflow: &str, nth: usize, attempt: Option<u64>) {
        self.kept().attempts.insert((workflow.to_string(), nth), attempt);
    }

    /// Gives the runs by hand of the workflow on the commit, once a job of one is run again in its run, these jobs and
    /// this artifact for the first time, the second pair for the second, and so on, the last pair to every rerun after
    /// them; and the run is then the next attempt.
    pub(crate) fn after_rerun(&self, workflow: &str, commit: &str, turns: Vec<Turn<'_>>) {
        let turns = (turns.into_iter())
            .map(|(jobs, artifact)| (jobs, artifact.map(|(name, files)| (name.to_string(), files))))
            .collect();
        let key = (workflow.to_string(), commit.to_string());
        self.kept().after_rerun.insert(key, turns);
    }

    /// Refuses to run a job again, with these words, until it is told otherwise; where `applied`, the run goes on to
    /// its next attempt all the same, as GitHub's refusal of a job whose run is going on again already may be.
    pub(crate) fn refuse_rerun(&self, why: &str, applied: bool) {
        self.kept().refuses_rerun = Some((why.to_string(), applied));
    }

    /// Makes a run show the attempt a job asked to run again begins only at this many looks at it after the ask, the
    /// runs and the run by its number each counting, and show the attempt before, complete, until then.
    pub(crate) fn rerun_shows_after(&self, looks: usize) {
        self.kept().rerun_shows_after = looks;
    }

    /// Refuses every look at the runs of a workflow, with these words, from the moment a job is asked to run again, as a
    /// fault of GitHub's that ends the round between the ask and the look at the run does; [`Fake::allow_runs`] ends it.
    pub(crate) fn refuse_runs_after_a_rerun(&self, why: &str) {
        self.kept().refuses_runs_after_rerun = Some(why.to_string());
    }

    /// Has the attempt a job asked to run again begins go on, not complete, until it is finished or cancelled.
    pub(crate) fn reruns_go_on(&self) {
        self.kept().reruns_go_on = true;
    }

    /// Shows the next attempt as already cancelled when it becomes visible.
    pub(crate) fn reruns_are_cancelled(&self) {
        self.kept().reruns_are_cancelled = true;
    }

    /// The jobs asked to run again, in order.
    pub(crate) fn reruns_asked(&self) -> Vec<u64> {
        (self.kept().asked.iter())
            .filter_map(|asked| match asked {
                Asked::Rerun(job) => Some(*job),
                _ => None,
            })
            .collect()
    }

    /// Every check run recorded on a commit through the host, with its commit, in the order made.
    pub(crate) fn check_runs_made(&self) -> Vec<(String, CheckRun)> {
        self.kept().check_runs.clone()
    }

    /// What the host asked to have recorded as check runs, in order.
    pub(crate) fn check_runs_asked(&self) -> Vec<NewCheckRun> {
        self.kept().recorded.clone()
    }

    /// Refuses to record a check run, with these words, from now on.
    pub(crate) fn refuse_check_run(&self, why: &str) {
        self.kept().refuses_check_run = Some(why.to_string());
    }

    /// Refuses to list the runs by hand of any workflow, with these words, from now on.
    pub(crate) fn refuse_runs(&self, why: &str) {
        self.kept().refuses_runs = Some(why.to_string());
    }

    pub(crate) fn allow_runs(&self) {
        self.kept().refuses_runs = None;
    }

    pub(crate) fn hold_next_run_list(&self) -> (tokio::sync::oneshot::Receiver<()>, tokio::sync::oneshot::Sender<()>) {
        self.hold_run_list(None)
    }

    /// Holds the next listing for this workflow until the test releases it.
    pub(crate) fn hold_run_list_for(
        &self,
        workflow: &str,
    ) -> (tokio::sync::oneshot::Receiver<()>, tokio::sync::oneshot::Sender<()>) {
        self.hold_run_list(Some(workflow.to_string()))
    }

    fn hold_run_list(
        &self,
        workflow: Option<String>,
    ) -> (tokio::sync::oneshot::Receiver<()>, tokio::sync::oneshot::Sender<()>) {
        let (began, waiting) = tokio::sync::oneshot::channel();
        let (release, finish) = tokio::sync::oneshot::channel();
        self.kept().held_run_list = Some((workflow, began, finish));
        (waiting, release)
    }

    pub(crate) fn hold_next_jobs(&self) -> (tokio::sync::oneshot::Receiver<()>, tokio::sync::oneshot::Sender<()>) {
        let (began, waiting) = tokio::sync::oneshot::channel();
        let (release, finish) = tokio::sync::oneshot::channel();
        self.kept().held_jobs = Some((began, finish));
        (waiting, release)
    }

    pub(crate) fn hold_next_log(&self) -> (tokio::sync::oneshot::Receiver<()>, tokio::sync::oneshot::Sender<()>) {
        let (began, waiting) = tokio::sync::oneshot::channel();
        let (release, finish) = tokio::sync::oneshot::channel();
        self.kept().held_log = Some((began, finish));
        (waiting, release)
    }

    /// Lists none of the runs by hand from now on, though GitHub took them.
    pub(crate) fn hide_runs(&self) {
        self.kept().hides_runs = true;
    }

    /// Lists none of the runs by hand asked for from now on, until [`Fake::lists_runs`]: GitHub lists a run moments
    /// after it takes it.
    pub(crate) fn hide_later_runs(&self) {
        let mut kept = self.kept();
        kept.unlisted_from = Some(kept.runs.len());
    }

    /// Lists currently dispatched runs only in the dated lookup.
    pub(crate) fn list_existing_runs_only_by_date(&self) {
        let mut kept = self.kept();
        kept.only_listed_by_date = kept.runs.iter().map(|run| run.run.id).collect();
    }

    pub(crate) fn refuse_run_window_once(&self, failure: Failed) {
        self.kept().refuses_run_window_once = Some(failure);
    }

    pub(crate) fn short_run_window(&self) {
        self.kept().short_run_window = true;
    }

    pub(crate) fn title_run(&self, id: u64, title: String) {
        self.kept()
            .runs
            .iter_mut()
            .find(|run| run.run.id == id)
            .expect("the run exists")
            .run
            .title = title;
    }

    pub(crate) fn run_source(&self, id: u64, source: Option<&str>) {
        self.kept()
            .runs
            .iter_mut()
            .find(|run| run.run.id == id)
            .expect("the run exists")
            .run
            .source = source.map(str::to_string);
    }

    pub(crate) fn reply_to_next_run_read(&self, reply: Result<u64, Failed>) {
        self.kept().next_run_reply = Some(reply);
    }

    pub(crate) fn hold_next_run_window(
        &self,
    ) -> (tokio::sync::oneshot::Receiver<()>, tokio::sync::oneshot::Sender<()>) {
        let (began, waiting) = tokio::sync::oneshot::channel();
        let (release, finish) = tokio::sync::oneshot::channel();
        self.kept().held_run_window = Some((began, finish));
        (waiting, release)
    }

    pub(crate) fn lists_runs(&self) {
        self.kept().unlisted_from = None;
    }

    /// Never lists a run by hand on this commit.
    pub(crate) fn hides_runs_on(&self, commit: &str) {
        self.kept().unlisted_commits.push(commit.to_string());
    }

    /// Refuses the next run by hand asked for on this commit, with these words.
    pub(crate) fn refuse_dispatch_on(&self, commit: &str, why: &str) {
        self.kept().refuses_commit_once = Some((commit.to_string(), why.to_string()));
    }

    /// Has the next run by hand asked for on this commit wait to be taken: the first end hears that it was asked for,
    /// and the second releases it.
    pub(crate) fn hold_dispatch_on(
        &self,
        commit: &str,
    ) -> (tokio::sync::oneshot::Receiver<()>, tokio::sync::oneshot::Sender<()>) {
        let (began, waiting) = tokio::sync::oneshot::channel();
        let (release, finish) = tokio::sync::oneshot::channel();
        self.kept().held_dispatch = Some((commit.to_string(), began, finish));
        (waiting, release)
    }

    /// Refuses to give the log of any job, with these words, until it is told otherwise.
    pub(crate) fn refuse_log(&self, why: Option<&str>) {
        self.kept().refuses_log = why.map(str::to_string);
    }

    /// Keeps every run by hand asked for from now on queued, never started, as with every runner busy or offline.
    pub(crate) fn queue_runs(&self) {
        self.kept().queued = true;
    }

    /// Has a runner take the runs by hand that are queued, and every one asked for from now on: each starts, and goes
    /// on where `runs_go_on` says, else completes. A run that has completed stays as it ended.
    pub(crate) fn start_runs(&self) {
        let mut kept = self.kept();
        kept.queued = false;
        let going = kept.going;
        kept.requeued = false;
        for asked in (kept.runs.iter_mut()).filter(|asked| !asked.run.completed) {
            asked.run.started = true;
            asked.run.completed = !going;
            asked.taken = true;
        }
    }

    /// Has each run by hand of this workflow that is under way list the jobs its commit is given, as GitHub lists the
    /// jobs of a run that goes on, some of them ended.
    pub(crate) fn shows_jobs(&self, workflow: &str) {
        for asked in (self.kept().runs.iter_mut()).filter(|d| d.workflow == workflow && !d.run.completed) {
            asked.run.started = true;
            asked.taken = true;
        }
    }

    /// Has the runs by hand that are not complete, and every one asked for from now on, queued again after a job of
    /// each has run, as GitHub says a run is once a job has ended and the next waits for a runner: each is not started
    /// by its status, and its jobs are what its commit is given.
    pub(crate) fn requeue_runs(&self) {
        let mut kept = self.kept();
        kept.requeued = true;
        for asked in (kept.runs.iter_mut()).filter(|d| !d.run.completed) {
            asked.run.started = false;
            asked.taken = true;
        }
    }

    /// Lists these runners at the repository and, where one is given, at its organisation; a layer is read, or refused
    /// in GitHub's words.
    pub(crate) fn lists_runners(&self, repository: Layer, organisation: Option<Layer>) {
        self.kept().runners = Some(Runners {
            named: REPOSITORY.to_string(),
            repository,
            organisation,
        });
    }

    /// Gives what GitHub says of the requests the App may still make, or the words it refuses with.
    pub(crate) fn limits(&self, rate: Result<RateLimit, &str>) {
        self.kept().rate = Some(rate.map_err(str::to_string));
    }

    /// Every request the host made, by the name of what it asks, in order.
    pub(crate) fn calls(&self) -> Vec<&'static str> {
        self.kept().calls.clone()
    }

    /// How many times the runners were asked for.
    pub(crate) fn runners_asked(&self) -> usize {
        (self.kept().asked.iter())
            .filter(|asked| matches!(asked, Asked::Runners))
            .count()
    }

    /// Includes the ID of newly dispatched runs when the request asks for it.
    pub(crate) fn return_dispatch_details(&self) {
        self.kept().returns_dispatch_details = true;
    }

    pub(crate) fn return_invalid_dispatch_details(&self) {
        self.kept().invalid_dispatch_details = true;
    }

    /// Has every run by hand asked for from now on start and go on until it is finished or cancelled.
    pub(crate) fn runs_go_on(&self) {
        self.kept().going = true;
    }

    /// As [`Fake::runs_go_on`] for the runs by hand asked for after the first `runs`, which complete as they are asked
    /// for: for a test of a measurement whose later slice goes on.
    pub(crate) fn runs_go_on_after(&self, runs: usize) {
        self.kept().going_after = Some(runs);
    }

    /// Has a run by hand that is cancelled list these jobs, whoever cancelled it: for a test of what is said of a job a
    /// runner took that the cancel cut.
    pub(crate) fn cancels_into(&self, jobs: Vec<Check>) {
        self.kept().cancelled_jobs = Some(jobs);
    }

    /// Has each run cancelled from now on say it had run this many seconds.
    pub(crate) fn cancelled_runs_had_run(&self, seconds: u64) {
        self.kept().cancelled_after = Some(seconds);
    }

    /// Has a cancel of a run take no effect when it is asked, as GitHub's does not at once: the run is asked to be
    /// cancelled and goes on, its jobs as they stand, until [`Fake::finish_runs`] or [`Fake::cancel_runs`] ends it.
    pub(crate) fn hold_cancels(&self) {
        self.kept().holds_cancel = true;
    }

    /// Reports the next cancellation request, then waits for a reply from the test or for permission to reply as usual.
    pub(crate) fn hold_next_cancel_reply(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<u64>,
        tokio::sync::oneshot::Sender<Option<CancelReply>>,
    ) {
        let (began, waiting) = tokio::sync::oneshot::channel();
        let (reply, finish) = tokio::sync::oneshot::channel();
        self.kept().held_cancel_reply = Some((began, finish));
        (waiting, reply)
    }

    /// Stops the check when a cancellation is accepted, leaving the run active until cleanup.
    pub(crate) fn stop_on_held_cancel(&self, stop: tokio::sync::watch::Sender<bool>) {
        let mut kept = self.kept();
        kept.holds_cancel = true;
        kept.stop_on_held_cancel = Some(stop);
    }

    /// Has the answer to each question of the runners wait until [`Fake::release_runners`]: the question is asked and
    /// counted, and the one who asks goes no further.
    pub(crate) fn hold_runners(&self) {
        self.kept().holds_runners = true;
    }

    /// Lets the questions of the runners be answered, those held and those to come.
    pub(crate) fn release_runners(&self) {
        self.kept().holds_runners = false;
    }

    /// Waits before returning the next jobs response, with the jobs as they were when asked for.
    pub(crate) fn delay_next_jobs(&self, delay: Duration) {
        self.kept().jobs_delay = Some(delay);
    }

    /// The runs asked to be cancelled, in order, each with when it was asked.
    pub(crate) fn cancels_at(&self) -> Vec<(u64, tokio::time::Instant)> {
        self.kept().cancelled_at.clone()
    }

    /// Lists, as runs by hand of the workflow on the branch that other requests asked for, one that completed for each
    /// of these times, in whole seconds, each made after the runs listed before it.
    pub(crate) fn ran_before(&self, workflow: &str, branch: &str, took: &[u64]) {
        let mut kept = self.kept();
        for took in took {
            let id = 1000 + kept.runs.len() as u64;
            kept.runs.push(Dispatched {
                workflow: workflow.to_string(),
                branch: branch.to_string(),
                commit: String::new(),
                another: true,
                nth: 0,
                run: Run {
                    source: None,
                    id,
                    title: format!("before {id}"),
                    started: true,
                    completed: true,
                    conclusion: None,
                    url: format!("https://github.example/actions/runs/{id}"),
                    took: Some(*took),
                    cancelled_after: None,
                    created: created(id),
                    attempt: Some(1),
                },
                taken: true,
                reruns: 0,
                shows_in: None,
            });
        }
    }

    /// Completes every run by hand that is under way, as it ends with the jobs and results its commit is given.
    pub(crate) fn finish_runs(&self) {
        for asked in &mut self.kept().runs {
            asked.run.started = true;
            asked.run.completed = true;
            asked.taken = true;
        }
    }

    /// Completes every run by hand on this commit that is under way, as [`Fake::finish_runs`] does for every commit.
    pub(crate) fn finish_commit(&self, commit: &str) {
        for asked in (self.kept().runs.iter_mut()).filter(|d| d.commit == commit) {
            asked.run.started = true;
            asked.run.completed = true;
            asked.taken = true;
        }
    }

    pub(crate) fn set_run_conclusion(&self, id: u64, conclusion: &str) {
        let mut kept = self.kept();
        let run = kept
            .runs
            .iter_mut()
            .find(|run| run.run.id == id)
            .expect("the workflow was dispatched");
        run.run.started = true;
        run.run.completed = true;
        run.run.conclusion = Some(conclusion.into());
        run.taken = true;
    }

    /// Completes one dispatched workflow with the conclusion returned in a listing.
    pub(crate) fn finish_dispatched(&self, workflow: &str, commit: &str, conclusion: &str) {
        let mut kept = self.kept();
        let mut matching = kept
            .runs
            .iter_mut()
            .filter(|run| run.workflow == workflow && run.commit == commit);
        let asked = matching.next().expect("the workflow was dispatched");
        assert!(matching.next().is_none(), "one dispatch on the commit");
        asked.run.started = true;
        asked.run.completed = true;
        asked.run.conclusion = Some(conclusion.to_owned());
        asked.taken = true;
    }

    /// Shows the run active in one listing and cancelled on the following read.
    pub(crate) fn cancel_after_listing(&self, workflow: &str, commit: &str) {
        let mut kept = self.kept();
        let asked = kept
            .runs
            .iter_mut()
            .find(|run| run.workflow == workflow && run.commit == commit)
            .expect("the workflow was dispatched");
        asked.run.completed = false;
        asked.run.conclusion = None;
        kept.cancel_after_listing = Some(asked.run.id);
    }

    /// Shows a new attempt immediately after the check's current-run validation of an artifact.
    pub(crate) fn rerun_after_artifact_read(&self, workflow: &str, commit: &str) {
        let mut kept = self.kept();
        let run = kept
            .runs
            .iter()
            .find(|run| run.workflow == workflow && run.commit == commit)
            .expect("the workflow was dispatched");
        kept.rerun_after_artifact = Some(run.run.id);
    }

    /// Advances this run while its artifact is being downloaded.
    pub(crate) fn rerun_during_artifact(&self, run: u64) {
        self.kept().rerun_during_artifact = Some(run);
    }

    /// Advances the run without an engine request.
    pub(crate) fn rerun_externally(&self, id: u64) {
        let mut kept = self.kept();
        let run = kept
            .runs
            .iter_mut()
            .find(|run| run.run.id == id)
            .expect("the run exists");
        run.shows_in = Some(1);
        kept.look_at_runs();
    }

    /// Shows another attempt after the next successful job rerun.
    pub(crate) fn extra_attempt_after_rerun(&self) {
        self.kept().extra_attempt_after_rerun = true;
    }

    /// Has the runs by hand on this commit go on until a branch whose name ends in `suffix` is deleted, so that a lot's
    /// search has the verdict of the step on that branch before it has this commit's.
    pub(crate) fn goes_on_until_deleted(&self, commit: &str, suffix: &str) {
        (self.kept().until_deleted).push((commit.to_string(), suffix.to_string()));
    }

    /// Has the runs by hand of the workflow on the commit go on until they are finished or cancelled, from the one asked
    /// for after `after` of them, whatever else is asked for before them.
    pub(crate) fn goes_on_from(&self, workflow: &str, commit: &str, after: usize) {
        (self.kept().going_from).push((workflow.to_string(), commit.to_string(), after));
    }

    /// The workflow, title and checked commit of the given run.
    pub(crate) fn dispatch_identity(&self, id: u64) -> Option<(String, String, String)> {
        self.kept()
            .runs
            .iter()
            .find(|run| run.run.id == id)
            .map(|run| (run.workflow.clone(), run.run.title.clone(), run.commit.clone()))
    }

    /// The numbers of the runs by hand on this commit that have not completed.
    pub(crate) fn going_on(&self, commit: &str) -> Vec<u64> {
        (self.kept().runs.iter())
            .filter(|d| d.commit == commit && !d.run.completed)
            .map(|d| d.run.id)
            .collect()
    }

    /// Completes every run by hand of this workflow that is under way, as [`Fake::finish_runs`] does for every workflow.
    pub(crate) fn finish_workflow(&self, workflow: &str) {
        for asked in (self.kept().runs.iter_mut()).filter(|d| d.workflow == workflow) {
            asked.run.started = true;
            asked.run.completed = true;
            asked.taken = true;
        }
    }

    /// Cancels every run by hand that is under way, as a person may: it completes cancelled, with nothing uploaded and
    /// its jobs cancelled.
    pub(crate) fn cancel_runs(&self) {
        let mut kept = self.kept();
        let lasted = kept.cancelled_after;
        for asked in (kept.runs.iter_mut()).filter(|d| !d.run.completed) {
            asked.run.completed = true;
            asked.run.conclusion = Some("cancelled".to_string());
            asked.run.cancelled_after = lasted;
        }
    }

    /// Ends every run by hand on this commit that is under way as cancelled, as a person's cancel on GitHub does.
    pub(crate) fn cancel_commit(&self, commit: &str) {
        let mut kept = self.kept();
        let lasted = kept.cancelled_after;
        for asked in (kept.runs.iter_mut()).filter(|d| d.commit == commit && !d.run.completed) {
            asked.run.completed = true;
            asked.run.conclusion = Some("cancelled".to_string());
            asked.run.cancelled_after = lasted;
        }
    }

    /// Has another request run the workflow on the same branch and commit right after each one the host asks for.
    pub(crate) fn another_call_after_each(&self) {
        self.kept().another_call = true;
    }

    /// The pull requests, in the order they were opened.
    pub(crate) fn pull_requests(&self) -> Vec<Pull> {
        self.kept().pulls.iter().map(|(_, p)| p.clone()).collect()
    }

    /// Says that these commits are part of these pull requests, and any other commit of none.
    pub(crate) fn commits_pulled(&self, by: BTreeMap<String, Vec<u64>>) {
        self.kept().commits_pulled = by;
    }

    /// Refuses to say which pull requests commits are part of, with these words.
    pub(crate) fn refuse_commit_pulls(&self, why: &str) {
        self.kept().refuses_commit_pulls = Some(why.to_string());
    }

    /// Refuses the list of every open pull request, with these words.
    pub(crate) fn refuse_runs_after_dispatch(&self, workflow: &str, why: &str) {
        self.kept().refuses_runs_next = Some((workflow.to_string(), why.to_string()));
    }

    /// Refuses the next read of the workflow's runs, with these words.
    pub(crate) fn refuse_runs_once(&self, workflow: &str, why: &str) {
        self.kept().refuses_runs_once = Some((workflow.to_string(), why.to_string()));
    }

    /// Whether no read of the runs has been refused yet for [`Fake::refuse_runs_once`].
    pub(crate) fn refusal_pending(&self) -> bool {
        self.kept().refuses_runs_once.is_some()
    }

    /// How many runs by hand there are.
    pub(crate) fn runs_made(&self) -> usize {
        self.kept().runs.len()
    }

    pub(crate) fn refuse_listing(&self, why: &str) {
        self.kept().refuses_listing = Some(why.to_string());
    }

    /// Refuses every read of one pull request by its number, with these words.
    pub(crate) fn refuse_pull(&self, why: &str) {
        self.kept().refuses_pull = Some(why.to_string());
    }

    /// Refuses every close of a pull request, with these words, the pull request reading `then` from then on.
    pub(crate) fn refuse_closes(&self, why: &str, then: State) {
        self.kept().refuses_close = Some((why.to_string(), then));
    }

    /// Refuses every read of a branch's pull requests from the first refused close on, with these words.
    pub(crate) fn refuse_reads_after_a_refused_close(&self, why: &str) {
        self.kept().refuses_reads_after_close = Some(why.to_string());
    }

    /// Refuses no close, deletion or read any more, as GitHub once it has mended.
    pub(crate) fn mends(&self) {
        let mut kept = self.kept();
        kept.refuses_close = None;
        kept.refuses_delete = None;
        kept.refuses_reads_after_close = None;
        kept.refuses_reads = None;
    }

    /// Refuses every deletion of a branch, with these words.
    pub(crate) fn refuse_deletes(&self, why: &str) {
        self.kept().refuses_delete = Some(why.to_string());
    }

    /// Has an open pull request read so once a push puts its head on its base, from now on: closed and not merged, or
    /// still open, as GitHub may show one it has not yet seen merged.
    pub(crate) fn reaches(&self, state: State) {
        self.kept().reaches = Some(state);
    }

    /// Writes a hook of the bare repository, a shell script, by which its server acts on a push as GitHub's may.
    pub(super) fn hooked(&self, name: &str, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let hook = self.bare.join("hooks").join(name);
        std::fs::create_dir_all(hook.parent().expect("the hooks' directory")).expect("the hooks' directory is made");
        std::fs::write(&hook, format!("#!/bin/sh\n{script}")).expect("the hook is written");
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).expect("the hook runs");
    }

    /// Refuses every push from now on, as a rule of the repository's or a fault of GitHub's may: GitHub says these words,
    /// or nothing where they are empty, and takes no reference.
    pub(crate) fn refuse_pushes(&self, why: &str) {
        let said = match why {
            "" => String::new(),
            why => format!("echo '{}' >&2\n", why.replace('\'', "'\\''")),
        };
        self.hooked("pre-receive", &format!("{said}exit 1\n"));
    }

    /// Cuts the next push off before GitHub answers it, as a connection lost then does: before GitHub takes any
    /// reference, or once it took them all where `landed` says so. The server's process that takes the push is the
    /// hook's parent, and once it is gone the pusher hears nothing more.
    pub(crate) fn cut_next_push(&self, landed: bool) {
        match landed {
            false => self.hooked("pre-receive", "rm -f -- \"$0\"\nkill -9 \"$PPID\"\n"),
            true => self.hooked(
                "reference-transaction",
                "[ \"$1\" = committed ] || exit 0\nrm -f -- \"$0\"\nkill -9 \"$PPID\"\n",
            ),
        }
    }

    /// Writes into the file each push GitHub takes from now on, as a line `push` and then a line for each reference it
    /// updates (its commit before, its commit after and its name), as git gives a whole push to the hook that sees it.
    pub(crate) fn log_pushes(&self, to: &std::path::Path) {
        let to = to.display().to_string().replace('\'', "'\\''");
        self.hooked("pre-receive", &format!("{{ echo push; cat; }} >> '{to}'\n"));
    }

    /// Moves main on GitHub on by a commit of someone else's, as a merge of another work does: gives main's new head.
    pub(crate) fn moves_main(&self) -> String {
        let moved = main_moved_on(&self.bare).expect("main moves");
        run_in(&self.bare, &["update-ref", "refs/heads/main", &moved]).expect("main moves");
        moved
    }

    /// Moves main on GitHub as [`Fake::moves_main`] does, as the next push comes and before GitHub takes it, after the
    /// pusher last read main: gives main's new head.
    pub(crate) fn moves_main_as_the_next_push_comes(&self) -> String {
        let moved = main_moved_on(&self.bare).expect("main's next commit is made");
        // A hook runs in the quarantine of the objects pushed, where git writes no reference: main is moved outside it.
        let outside = "env -u GIT_QUARANTINE_PATH -u GIT_OBJECT_DIRECTORY -u GIT_ALTERNATE_OBJECT_DIRECTORIES";
        let script = format!("rm -f -- \"$0\"\n{outside} git update-ref refs/heads/main {moved}\n");
        self.hooked("pre-receive", &script);
        moved
    }

    /// Leaves the pull requests opened already out of the next list of them, as one read just before another check
    /// opened its pull request would.
    pub(crate) fn hide_pulls_once(&self) {
        self.kept().hidden += 1;
    }

    /// A pull request of the branch into the base, in this state, that a person made before the work: at the branch's
    /// head where the bare repository has it, from a fork where `from_fork` says so. Gives its number.
    pub(crate) fn pull_of(&self, branch: &str, base: &str, state: State, from_fork: bool) -> u64 {
        let head = self.head(branch).unwrap_or_default();
        let held = self.head(base).is_some_and(|base_head| self.holds(&base_head, &head));
        let mut kept = self.kept();
        let number = kept.pulls.len() as u64 + 1;
        if held {
            kept.held_at_open.push(number);
        }
        let pull = Pull {
            number,
            url: format!("https://github.example/pull/{number}"),
            state,
            head,
            base: base.to_string(),
            merge_commit: None,
            title: format!("Pull request {number}"),
            body: String::new(),
            draft: false,
            node: format!("PR_{number}"),
            updated: 0,
            branch: branch.to_string(),
            from_fork,
        };
        kept.pulls.push((branch.to_string(), pull));
        number
    }

    /// What the pull requests were asked to close with, as `(number, comment)` in order.
    pub(crate) fn closed_with(&self) -> Vec<(u64, String)> {
        (self.kept().asked.iter())
            .filter_map(|asked| match asked {
                Asked::Close { number, comment } => Some((*number, comment.clone())),
                _ => None,
            })
            .collect()
    }

    /// Closes the pull request, as a person may.
    pub(crate) fn close(&self, number: u64) {
        for (_, pull) in &mut self.kept().pulls {
            if pull.number == number {
                pull.state = State::Closed;
            }
        }
    }

    /// Makes the pull request go into another branch, as a person may.
    pub(crate) fn set_base(&self, number: u64, base: &str) {
        for (_, pull) in &mut self.kept().pulls {
            if pull.number == number {
                pull.base = base.to_string();
            }
        }
    }

    /// Merges the pull request at this head, as a person may.
    pub(crate) fn merged_by_a_person(&self, number: u64, head: &str) {
        for (_, pull) in &mut self.kept().pulls {
            if pull.number == number {
                pull.state = State::Merged;
                pull.head = head.to_string();
                pull.merge_commit = Some(format!("theirs-{head}"));
            }
        }
    }

    /// What it was asked, in order.
    pub(crate) fn asked(&self) -> Vec<Asked> {
        self.kept().asked.clone()
    }

    /// The looks at the runs of a workflow, in order.
    pub(crate) fn looked(&self) -> Vec<Looked> {
        self.kept().looked.clone()
    }

    /// The looks at the jobs of a run, in order.
    pub(crate) fn jobs_requested_at(&self) -> Vec<super::api::RunAt> {
        self.kept().jobs_requested_at.clone()
    }

    pub(crate) fn jobs_looked(&self) -> Vec<Looked> {
        self.kept().jobs_looked.clone()
    }

    /// The looks at a run by its number, in order.
    pub(crate) fn run_looked(&self) -> Vec<Looked> {
        self.kept().run_looked.clone()
    }

    /// The times each read of the runs made since a time asked for, in order, in milliseconds since 1970.
    pub(crate) fn windows_read(&self) -> Vec<u64> {
        (self.kept().asked.iter())
            .filter_map(|asked| match asked {
                Asked::Since { since, .. } => Some(*since),
                _ => None,
            })
            .collect()
    }

    /// Lists this run of the workflow on the branch among the latest runs of it, as one a schedule started, with these
    /// jobs, and this artifact where it uploaded one.
    pub(crate) fn scheduled(
        &self,
        workflow: &str,
        branch: &str,
        past: Past,
        jobs: Vec<Check>,
        artifact: Option<(&str, Vec<File>)>,
    ) {
        self.kept().scheduled.push(Scheduled {
            workflow: workflow.to_string(),
            branch: branch.to_string(),
            past,
            jobs,
            artifact: artifact.map(|(name, files)| (name.to_string(), files)),
        });
    }

    /// Has a dispatch of the workflow with no inputs make this run, listed among its latest runs on the branch it was
    /// dispatched on, the first to the first dispatch and so on.
    pub(crate) fn starting(&self, workflow: &str, run: Past) {
        (self.kept().starts.entry(workflow.to_string()).or_default()).push(run);
    }

    /// The workflows dispatched with no inputs, in order, each with the branch it was dispatched on.
    pub(crate) fn started(&self) -> Vec<(String, String)> {
        (self.kept().asked.iter())
            .filter_map(|asked| match asked {
                Asked::Dispatch {
                    workflow,
                    branch,
                    inputs,
                } if inputs.is_empty() => Some((workflow.clone(), branch.clone())),
                _ => None,
            })
            .collect()
    }

    /// Puts the branch at this commit, as far as GitHub says where a branch is.
    pub(crate) fn branch_at(&self, branch: &str, commit: &str) {
        self.kept().heads.insert(branch.to_string(), commit.to_string());
    }

    /// Refuses the latest runs of every workflow, with these words, until it is told otherwise.
    pub(crate) fn refuse_latest(&self, why: Option<&str>) {
        self.kept().refuses_latest = why.map(str::to_string);
    }

    /// Sets the state GitHub gives the workflow named by its file name.
    pub(crate) fn set_state(&self, workflow: &str, state: &str) {
        self.kept().states.insert(workflow.to_string(), state.to_string());
    }

    /// Why reading the state of a workflow is refused, where it is.
    pub(crate) fn refuse_state(&self, why: Option<&str>) {
        self.kept().refuses_state = why.map(str::to_string);
    }

    /// The looks at the latest runs of a workflow, in order.
    pub(crate) fn latest_looked(&self) -> Vec<Looked> {
        self.kept().latest_looked.clone()
    }

    /// Whether the commit `holder` holds the commit `held`, in the bare repository.
    fn holds(&self, holder: &str, held: &str) -> bool {
        (std::process::Command::new("git").arg("-C").arg(&self.bare))
            .args(["merge-base", "--is-ancestor", held, holder])
            .status()
            .is_ok_and(|status| status.success())
    }

    /// The commit the branch is at in the bare repository, where it is there.
    fn head(&self, branch: &str) -> Option<String> {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&self.bare)
            .args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")])
            .output()
            .ok()?;
        let head = String::from_utf8_lossy(&output.stdout).trim().to_string();
        (output.status.success() && !head.is_empty()).then_some(head)
    }

    /// The pull requests of the branch, each open one at the branch's head. One whose head a push put on its base since
    /// it was opened reads as GitHub shows it then ([`Fake::reaches`]): merged by the base's head where no test said.
    fn of(&self, branch: &str) -> Vec<Pull> {
        let head = self.head(branch);
        let open: Vec<(u64, String)> = (self.kept().pulls.iter())
            .filter(|(of, pull)| of == branch && pull.state == State::Open)
            .map(|(_, pull)| (pull.number, pull.base.clone()))
            .collect();
        let mut reached = Vec::new();
        for (number, base) in open {
            if let (Some(head), Some(base_head)) = (&head, self.head(&base))
                && !self.kept().held_at_open.contains(&number)
                && self.holds(&base_head, head)
            {
                reached.push((number, base_head));
            }
        }
        let mut kept = self.kept();
        let reaches = kept.reaches.unwrap_or(State::Merged);
        for (of, pull) in &mut kept.pulls {
            if of == branch
                && pull.state == State::Open
                && let Some(head) = &head
            {
                pull.head = head.clone();
                if let Some((_, base_head)) = reached.iter().find(|(number, _)| *number == pull.number) {
                    pull.state = reaches;
                    if reaches == State::Merged {
                        pull.merge_commit = Some(base_head.clone());
                    }
                }
            }
        }
        (kept.pulls.iter())
            .filter(|(of, _)| of == branch)
            .map(|(_, p)| p.clone())
            .collect()
    }
}

/// What GitHub answers in these words, which begin with its status, `HTTP 422: ...`, as its refusals are said: of the
/// kind its status tells, as the host reads GitHub's own answers, a fault of GitHub's or its limit on requests passing,
/// a limit that says nothing of when for a minute. Words that begin with no status are what `gh` says where GitHub gave
/// no answer, which tell no kind.
fn answered(why: &str) -> Failed {
    let status: Option<u16> = (why.strip_prefix("HTTP "))
        .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|digits| digits.parse().ok());
    match status {
        Some(status) if status >= 500 => Failed::held(why, decide::Obstacle::Fault, None),
        Some(429) => Failed::held(why, decide::Obstacle::Limit, Some(decide::Retry::In(60))),
        Some(status) => Failed::refused(why).with_http(status, ""),
        None => Failed::from(why),
    }
}

/// Runs git in the bare repository as someone else, giving what it printed.
fn run_in(bare: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(bare)
        .args(args)
        .env("GIT_AUTHOR_NAME", "Someone")
        .env("GIT_AUTHOR_EMAIL", "someone@example.com")
        .env("GIT_COMMITTER_NAME", "Someone")
        .env("GIT_COMMITTER_EMAIL", "someone@example.com")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Makes the commit of someone else's that moves main in the bare repository on, which holds the tree main had, and
/// gives it; main stays where it is.
fn main_moved_on(bare: &std::path::Path) -> Result<String, String> {
    let main = run_in(bare, &["rev-parse", "refs/heads/main"])?;
    let tree = format!("{main}^{{tree}}");
    run_in(bare, &["commit-tree", &tree, "-p", &main, "-m", "main moves on"])
}

impl Fake {
    pub(crate) fn created_at(&self, id: u64, at: u64) {
        self.kept()
            .runs
            .iter_mut()
            .find(|d| d.run.id == id)
            .unwrap()
            .run
            .created = at;
    }

    pub(crate) fn build_parts(&self) -> Vec<Vec<u8>> {
        self.kept().drafts.values().flatten().cloned().collect()
    }
}

impl Api for Fake {
    async fn cache_keys(&self, branch: &str) -> Result<Vec<String>, Failed> {
        assert_eq!(branch, "main");
        Ok(vec!["base".into()])
    }

    async fn find_build(&self, tag: &str, _: &str, _: u64) -> Result<Option<u64>, Failed> {
        Ok(self.kept().drafts.contains_key(tag).then_some(21))
    }

    async fn uploaded_parts(&self, tag: &str, release: u64) -> Result<Vec<String>, Failed> {
        assert_eq!(release, 21);
        Ok((0..self.kept().drafts[tag].len())
            .map(|n| format!("part-{n:06}"))
            .collect())
    }

    async fn clear_build(&self, tag: &str, release: u64) -> Result<(), Failed> {
        assert_eq!(release, 21);
        self.kept().drafts.remove(tag);
        Ok(())
    }

    async fn draft_build(&self, tag: &str, commit: &str) -> Result<u64, Failed> {
        assert_eq!(self.head("main").as_deref(), Some(commit));
        assert!(self.kept().drafts.insert(tag.into(), vec![]).is_none());
        Ok(21)
    }

    async fn upload_build(&self, tag: &str, part: &std::path::Path) -> Result<(), Failed> {
        let mut kept = self.kept();
        let parts = kept.drafts.get_mut(tag).unwrap();
        assert_eq!(
            part.file_name().unwrap().to_str().unwrap(),
            format!("part-{:06}", parts.len())
        );
        parts.push(std::fs::read(part).unwrap());
        Ok(())
    }

    fn repository(&self) -> &str {
        "o/r"
    }

    async fn pull(&self, number: u64) -> Result<Option<Pull>, Failed> {
        self.kept().calls.push("pull");
        self.kept().asked.push(Asked::Pull(number));
        if let Some(why) = &self.kept().refuses_pull {
            return Err(answered(why));
        }
        let found = (self.kept().pulls.iter())
            .find(|(_, p)| p.number == number)
            .map(|(branch, _)| branch.clone());
        Ok(found.and_then(|branch| self.of(&branch).into_iter().find(|p| p.number == number)))
    }

    async fn pulls(&self, branch: &str) -> Result<Vec<Pull>, Failed> {
        self.kept().calls.push("pulls");
        let mut kept = self.kept();
        kept.asked.push(Asked::Pulls(branch.to_string()));
        if let Some(why) = &kept.refuses_reads {
            return Err(answered(why));
        }
        if kept.hidden > 0 {
            kept.hidden -= 1;
            return Ok(Vec::new());
        }
        drop(kept);
        Ok(self.of(branch))
    }

    async fn commit_pulls(&self, base: &str, commits: &[String]) -> Result<BTreeMap<String, Vec<u64>>, Failed> {
        self.kept().calls.push("commit_pulls");
        let mut kept = self.kept();
        kept.asked.push(Asked::CommitPulls {
            base: base.to_string(),
            commits: commits.to_vec(),
        });
        if let Some(why) = &kept.refuses_commit_pulls {
            return Err(answered(why));
        }
        Ok(commits
            .iter()
            .map(|commit| {
                (
                    commit.clone(),
                    kept.commits_pulled.get(commit).cloned().unwrap_or_default(),
                )
            })
            .collect())
    }

    async fn open_pulls(&self) -> Result<Vec<Pull>, Failed> {
        self.kept().calls.push("open_pulls");
        let mut kept = self.kept();
        kept.asked.push(Asked::OpenPulls);
        if let Some(why) = &kept.refuses_listing {
            return Err(answered(why));
        }
        Ok((kept.pulls.iter())
            .filter(|(_, pull)| pull.state == State::Open)
            .map(|(_, pull)| pull.clone())
            .collect())
    }

    async fn open(&self, branch: &str, base: &str, title: &str, body: &str) -> Result<Pull, Failed> {
        self.kept().calls.push("open");
        let head = self
            .head(branch)
            .ok_or_else(|| answered("HTTP 422: the head branch is not on GitHub"))?;
        let held = self.head(base).is_some_and(|base_head| self.holds(&base_head, &head));
        let mut kept = self.kept();
        // As GitHub, which opens no second pull request of a branch into the same base.
        if (kept.pulls.iter()).any(|(of, p)| of == branch && p.state == State::Open && p.base == base) {
            return Err(answered(&format!(
                "HTTP 422: Validation Failed; A pull request already exists for {branch}."
            )));
        }
        kept.asked.push(Asked::Open {
            branch: branch.to_string(),
            base: base.to_string(),
            title: title.to_string(),
        });
        let number = kept.pulls.len() as u64 + 1;
        if held {
            kept.held_at_open.push(number);
        }
        let pull = Pull {
            number,
            url: format!("https://github.example/pull/{number}"),
            state: State::Open,
            head,
            base: base.to_string(),
            merge_commit: None,
            title: title.to_string(),
            body: body.to_string(),
            draft: true,
            node: format!("PR_{number}"),
            updated: 0,
            branch: branch.to_string(),
            from_fork: false,
        };
        kept.pulls.push((branch.to_string(), pull.clone()));
        Ok(pull)
    }

    async fn delete(&self, branch: &str) -> Result<(), Failed> {
        self.kept().calls.push("delete");
        self.kept().asked.push(Asked::Delete(branch.to_string()));
        if let Some(why) = &self.kept().refuses_delete {
            return Err(answered(why));
        }
        // GitHub's deletion leaves no branch of that name, as a branch it has none of is answered as deleted.
        let reference = format!("refs/heads/{branch}");
        let dropped = std::process::Command::new("git")
            .arg("-C")
            .arg(&self.bare)
            .args(["update-ref", "-d", &reference])
            .output();
        let mut kept = self.kept();
        let (let_go, held): (Vec<_>, Vec<_>) = std::mem::take(&mut kept.until_deleted)
            .into_iter()
            .partition(|(_, suffix)| branch.ends_with(suffix.as_str()));
        kept.until_deleted = held;
        drop(kept);
        for (commit, _) in let_go {
            self.finish_commit(&commit);
        }
        dropped
            .map(|_| ())
            .map_err(|why| Failed::refused(format!("git did not run: {why}")))
    }

    async fn runs(&self, workflow: &str, branch: &str, tag: Option<&str>) -> Result<Listed, Failed> {
        let hold = {
            let mut kept = self.kept();
            kept.calls.push("runs");
            let matches = kept
                .held_run_list
                .as_ref()
                .is_some_and(|(of, ..)| of.as_deref().is_none_or(|of| of == workflow));
            matches.then(|| kept.held_run_list.take()).flatten()
        };
        if let Some((_, began, finish)) = hold {
            let _ = began.send(());
            let _ = finish.await;
        }
        let mut kept = self.kept();
        if (kept.refuses_runs_once.as_ref()).is_some_and(|(of, _)| of == workflow)
            && let Some((_, why)) = kept.refuses_runs_once.take()
        {
            return Err(answered(&why));
        }
        if let Some(why) = &kept.refuses_runs {
            return Err(answered(why));
        }
        kept.look_at_runs();
        let hidden = kept.hides_runs;
        // default: every run is listed where none is hidden.
        let shown = kept.unlisted_from.unwrap_or(kept.runs.len());
        let mut listed: Vec<Run> = (kept.runs.iter().take(shown).rev())
            .filter(|d| !hidden && d.workflow == workflow && d.branch == branch)
            .filter(|d| !kept.unlisted_commits.contains(&d.commit) && !kept.only_listed_by_date.contains(&d.run.id))
            .map(|d| d.run.clone())
            .collect();
        if let Some(stale) = &kept.stale_listed_run
            && let Some(run) = listed.iter_mut().find(|run| run.id == stale.id)
        {
            *run = stale.clone();
        }
        if kept.hides_rerun_attempt {
            for run in &mut listed {
                if run.attempt.is_some_and(|attempt| attempt > 1) {
                    run.attempt = None;
                }
            }
        }
        // As GitHub's, the page is the latest hundred, and its list says whether it holds more.
        let all = listed.len() <= PAGE;
        let runs: Vec<Run> = listed.into_iter().take(PAGE).collect();
        if let Some(id) = kept.cancel_after_listing
            && runs.iter().any(|run| run.id == id)
            && let Some(asked) = kept.runs.iter_mut().find(|asked| asked.run.id == id)
        {
            asked.run.completed = true;
            asked.run.conclusion = Some("cancelled".into());
            kept.cancel_after_listing = None;
        }
        // As GitHub's, the entity tag is the same for the same answer, and differs for any other.
        let mut hasher = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(&format!("{runs:?}"), &mut hasher);
        let now = format!("W/\"{:016x}\"", std::hash::Hasher::finish(&hasher));
        let counted = tag != Some(now.as_str());
        kept.looked.push(Looked {
            counted,
            at: tokio::time::Instant::now(),
        });
        Ok(match counted {
            true => Listed::Runs {
                runs,
                all,
                tag: Some(now),
            },
            false => Listed::Unchanged,
        })
    }

    async fn runs_since(&self, workflow: &str, branch: &str, since: u64) -> Result<Window, Failed> {
        let hold = {
            let mut kept = self.kept();
            kept.calls.push("runs_since");
            kept.asked.push(Asked::Since {
                workflow: workflow.to_string(),
                since,
            });
            kept.held_run_window.take()
        };
        if let Some((began, finish)) = hold {
            let _ = began.send(());
            let _ = finish.await;
        }
        let mut kept = self.kept();
        if let Some(failure) = kept.refuses_run_window_once.take() {
            return Err(failure);
        }
        let hidden = kept.hides_runs;
        // As GitHub's, to the second, newest first, and no more than the first thousand.
        let made: Vec<Run> = (kept.runs.iter().rev())
            .filter(|d| !hidden && d.workflow == workflow && d.branch == branch && d.run.created >= since / 1000 * 1000)
            .map(|d| d.run.clone())
            .collect();
        // Exactly the window is not known to be all, as the real host cannot tell it from more.
        let complete = made.len() < WINDOW && !kept.short_run_window;
        Ok(Window {
            pages: (made.len() / PAGE + 1).min(WINDOW / PAGE),
            page_limit: made.len() >= WINDOW,
            runs: made.into_iter().take(WINDOW).collect(),
            complete,
        })
    }

    async fn nonterminal_runs(&self, workflow: &str, branch: &str) -> Result<Window, Failed> {
        let mut kept = self.kept();
        kept.calls.push("nonterminal_runs");
        if let Some(why) = &kept.refuses_runs {
            return Err(answered(why));
        }
        Ok(Window {
            runs: kept
                .runs
                .iter()
                .filter(|d| d.workflow == workflow && d.branch == branch && !d.run.completed)
                .map(|d| d.run.clone())
                .collect(),
            pages: 5,
            page_limit: false,
            complete: true,
        })
    }

    async fn one_run(&self, at: super::api::RunAt, tag: Option<&str>) -> Result<One, Failed> {
        self.kept().calls.push("one_run");
        if at.attempt.is_none() {
            let held = self.kept().held_current_run.take();
            if let Some((began, finish)) = held {
                began.send(()).expect("the test waits for the current run read");
                finish.await.expect("the test releases the current run read");
            }
        }
        let mut kept = self.kept();
        let id = at.id;
        kept.asked.push(Asked::One(id));
        let answer = kept.next_run_reply.take().transpose()?;
        if at.attempt.is_some()
            && let Some(why) = kept.refuses_attempt_once.take()
        {
            return Err(answered(why));
        }
        kept.look_at_runs();
        let mut run = (kept.runs.iter())
            .find(|d| d.run.id == id)
            .map(|d| d.run.clone())
            .or_else(|| {
                (kept.pushed.iter())
                    .filter(|s| s.run.id == id && at.attempt.is_none_or(|n| s.run.attempt == Some(n)))
                    .max_by_key(|s| s.run.attempt)
                    .map(|s| s.run.clone())
            })
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
        if at.attempt.is_none() && kept.rerun_after_current_read == Some(id) {
            kept.rerun_after_current_read = None;
            let dispatched = kept
                .runs
                .iter_mut()
                .find(|run| run.run.id == id)
                .expect("the run exists");
            dispatched.shows_in = Some(1);
            kept.look_at_runs();
        }
        if at.attempt.is_none() && kept.hides_current_attempt {
            run.attempt = None;
        }
        if let Some(id) = answer {
            run.id = id;
        }
        // As GitHub's, the entity tag is the same for the same answer, and differs for any other.
        let mut hasher = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(&format!("{run:?}"), &mut hasher);
        let now = format!("W/\"{:016x}\"", std::hash::Hasher::finish(&hasher));
        let counted = tag != Some(now.as_str());
        kept.run_looked.push(Looked {
            counted,
            at: tokio::time::Instant::now(),
        });
        Ok(match counted {
            true => One::Run { run, tag: Some(now) },
            false => One::Unchanged,
        })
    }

    async fn branch_head(&self, branch: &str) -> Result<String, Failed> {
        self.kept().calls.push("branch_head");
        (self.kept().heads.get(branch).cloned()).ok_or_else(|| answered("HTTP 404: Not Found"))
    }

    async fn commit_runs(&self, commit: &str, branch: &str) -> Result<(Vec<Pushed>, bool), Failed> {
        let mut kept = self.kept();
        kept.calls.push("commit_runs");
        kept.asked.push(Asked::CommitRuns {
            commit: commit.to_string(),
            branch: branch.to_string(),
        });
        if kept.unlisted_looks > 0 {
            kept.unlisted_looks -= 1;
            return Ok((Vec::new(), true));
        }
        // A push starts a run only where the branch is at the commit on GitHub. Return runs on other branches as
        // well, so a test can show whether the caller rejects a row outside the requested branch.
        let bare = self.bare.clone();
        let mut listed: Vec<_> = (kept.pushed.iter())
            .filter(|started| started.commit == commit)
            .filter(|started| {
                run_in(
                    &bare,
                    &["rev-parse", "--verify", "-q", &format!("refs/heads/{}", started.branch)],
                )
                .is_ok_and(|head| head == commit)
            })
            .map(|started| Pushed {
                path: (started
                    .path
                    .split_once('@')
                    .map_or(started.path.as_str(), |(file, _)| file))
                .to_string(),
                branch: started.branch.clone(),
                run: started.run.clone(),
            })
            .collect();
        listed.sort_by_key(|pushed| (pushed.run.id, std::cmp::Reverse(pushed.run.attempt)));
        listed.dedup_by_key(|pushed| pushed.run.id);
        if kept.hides_current_attempt {
            for pushed in &mut listed {
                pushed.run.attempt = None;
            }
        }
        Ok((listed, !kept.pushed_list_cut))
    }

    async fn state(&self, workflow: &str) -> Result<String, Failed> {
        self.kept().calls.push("state");
        self.kept().asked.push(Asked::State {
            workflow: workflow.to_string(),
        });
        if let Some(why) = &self.kept().refuses_state {
            return Err(answered(why));
        }
        Ok(self
            .kept()
            .states
            .get(workflow)
            .cloned()
            .unwrap_or_else(|| "active".to_string()))
    }

    async fn latest_runs(&self, workflow: &str, branch: &str, tag: Option<&str>) -> Result<Latest, Failed> {
        self.kept().calls.push("latest_runs");
        let mut kept = self.kept();
        kept.asked.push(Asked::Latest {
            workflow: workflow.to_string(),
            branch: branch.to_string(),
            tagged: tag.is_some(),
        });
        if let Some(why) = &kept.refuses_latest {
            return Err(answered(why));
        }
        let runs: Vec<Past> = (kept.scheduled.iter().rev())
            .filter(|s| s.workflow == workflow && s.branch == branch)
            .map(|s| s.past.clone())
            .collect();
        // As GitHub's, the entity tag is the same for the same answer, and differs for any other.
        let mut hasher = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(&format!("{runs:?}"), &mut hasher);
        let now = format!("W/\"{:016x}\"", std::hash::Hasher::finish(&hasher));
        let counted = tag != Some(now.as_str());
        kept.latest_looked.push(Looked {
            counted,
            at: tokio::time::Instant::now(),
        });
        Ok(match counted {
            true => Latest::Runs { runs, tag: Some(now) },
            false => Latest::Unchanged,
        })
    }

    async fn dispatch_request(
        &self,
        workflow: &str,
        branch: &str,
        inputs: DispatchInputs<'_>,
        return_details: bool,
    ) -> Result<DispatchReceipt, Failed> {
        self.kept().calls.push("dispatch");
        let input = |name: &str| inputs.map.get(name).map(|value| (*value).to_string());
        let on = input("commit");
        let held = {
            let mut kept = self.kept();
            let here = (kept.held_dispatch.as_ref()).is_some_and(|(commit, ..)| on.as_ref() == Some(commit));
            here.then(|| kept.held_dispatch.take()).flatten()
        };
        if let Some((_, began, finish)) = held {
            let _ = began.send(());
            let _ = finish.await;
        }
        let mut kept = self.kept();
        if let Some(next) = kept.refuses_runs_next.take() {
            kept.refuses_runs_once = Some(next);
        }
        kept.asked.push(Asked::Dispatch {
            workflow: workflow.to_string(),
            branch: branch.to_string(),
            inputs: inputs.supplied.to_vec(),
        });
        let stops = kept.stops_at.filter(|runs| kept.dispatches() >= *runs);
        if stops.is_some() {
            kept.stops_at = None;
        }
        let refused_once = (kept.refuses_commit_once.as_ref()).is_some_and(|(commit, _)| on.as_ref() == Some(commit));
        let refused_once = refused_once.then(|| kept.refuses_commit_once.take()).flatten();
        drop(kept);
        if stops.is_some() {
            tokio::time::pause();
        }
        self.dispatched.notify_one();
        if let Some((_, why)) = refused_once {
            return Err(answered(&why));
        }
        let kept = self.kept();
        if let Some(why) = kept
            .refuses_dispatch
            .as_ref()
            .or_else(|| kept.refuses_workflow.get(workflow))
        {
            return Err(answered(why));
        }
        let hook = kept.on_dispatch.clone();
        drop(kept);
        if let Some(hook) = hook {
            hook();
        }
        let mut kept = self.kept();
        let made = match inputs.map.is_empty() {
            true => (kept.starts.get_mut(workflow))
                .filter(|runs| !runs.is_empty())
                .map(|runs| runs.remove(0)),
            false => None,
        };
        if let Some(past) = made {
            kept.scheduled.push(Scheduled {
                workflow: workflow.to_string(),
                branch: branch.to_string(),
                past,
                jobs: Vec::new(),
                artifact: None,
            });
            return Ok(DispatchReceipt::NoDetails);
        }
        drop(kept);
        let source = self
            .head(branch)
            .ok_or_else(|| answered("HTTP 422: No ref found for the branch"))?;
        let commit = input("commit").ok_or_else(|| answered("HTTP 422: Required input 'commit' not provided"))?;
        let call = input("call").unwrap_or_default();
        let runner = input("runner").unwrap_or_default();
        let mut kept = self.kept();
        let receipt = if return_details && kept.invalid_dispatch_details {
            DispatchReceipt::InvalidDetails
        } else if return_details && kept.returns_dispatch_details {
            DispatchReceipt::Run(kept.next_dispatch_id(workflow))
        } else {
            DispatchReceipt::NoDetails
        };
        let mut made = vec![(call, false)];
        if kept.another_call {
            made.push(("another".to_string(), true));
        }
        let after = kept.going_after.is_some_and(|runs| kept.runs.len() >= runs);
        let held = kept.until_deleted.iter().any(|(held, _)| *held == commit);
        let going = kept.going || after || held;
        let (ran, requeued) = (!kept.queued && !kept.requeued, kept.requeued);
        for (call, another) in made {
            let created = created(1000 + kept.runs.len() as u64);
            let id = kept.next_dispatch_id(workflow);
            let nth = (kept.runs.iter())
                .filter(|d| !d.another && d.workflow == workflow && d.commit == commit)
                .count();
            let going = going
                || (kept.going_from.iter()).any(|(of, on, after)| of == workflow && *on == commit && nth >= *after);
            let attempt = kept
                .attempts
                .get(&(workflow.to_string(), nth))
                .copied()
                .unwrap_or(Some(1));
            kept.runs.push(Dispatched {
                workflow: workflow.to_string(),
                branch: branch.to_string(),
                commit: commit.clone(),
                another,
                nth,
                run: Run {
                    source: Some(source.clone()),
                    id,
                    title: match input("release") {
                        Some(release) => format!("Receive {call} {release}"),
                        None => format!("fast {call} on {runner}"),
                    },
                    started: ran,
                    completed: ran && !going,
                    conclusion: None,
                    url: format!("https://github.example/actions/runs/{id}"),
                    took: None,
                    cancelled_after: None,
                    created,
                    attempt,
                },
                taken: ran || requeued,
                reruns: 0,
                shows_in: None,
            });
        }
        Ok(receipt)
    }

    async fn cancel(&self, run: u64) -> Result<super::api::CancelReply, Failed> {
        let held = {
            let mut kept = self.kept();
            kept.calls.push("cancel");
            kept.asked.push(Asked::Cancel(run));
            kept.cancelled_at.push((run, tokio::time::Instant::now()));
            kept.held_cancel_reply.take()
        };
        if let Some((began, reply)) = held {
            let _ = began.send(run);
            if let Some(reply) = reply
                .await
                .map_err(|_| Failed::refused("the test dropped the cancellation reply"))?
            {
                return Ok(reply);
            }
        }
        let mut kept = self.kept();
        if let Some(why) = kept.cancellation_refusal {
            return Ok(super::api::CancelReply::Refused(answered(why)));
        }
        if let Some(retry) = kept.cancellation_limit {
            return Ok(super::api::CancelReply::Limited {
                failed: Failed::held("HTTP 429: Rate limit", decide::Obstacle::Limit, Some(retry))
                    .with_http(429, "POST"),
                retry,
            });
        }
        if let Some(conclusion) = kept.cancel_conflict {
            let started = kept
                .pushed
                .iter_mut()
                .find(|started| started.run.id == run && started.run.attempt == Some(1))
                .expect("the first attempt");
            started.run.completed = true;
            started.run.conclusion = Some(conclusion.to_string());
            return Ok(super::api::CancelReply::Conflict);
        }
        if kept.cancel_reply_lost {
            return Err(answered("HTTP 503: Service Unavailable"));
        }
        if kept.holds_cancel {
            if let Some(stop) = kept.stop_on_held_cancel.take() {
                stop.send(true).expect("the check is still listening");
            }
            return Ok(super::api::CancelReply::Accepted);
        }
        let lasted = kept.cancelled_after;
        for asked in (kept.runs.iter_mut()).filter(|d| d.run.id == run && !d.run.completed) {
            asked.run.completed = true;
            asked.run.conclusion = Some("cancelled".to_string());
            asked.run.cancelled_after = lasted;
        }
        for started in (kept.pushed.iter_mut()).filter(|s| s.run.id == run && !s.run.completed) {
            started.run.completed = true;
            started.run.conclusion = Some("cancelled".to_string());
            for job in &mut started.jobs {
                if matches!(job.outcome, super::api::Outcome::Pending | super::api::Outcome::Queued) {
                    job.outcome = super::api::Outcome::Broken("cancelled".to_string());
                }
            }
        }
        Ok(super::api::CancelReply::Accepted)
    }

    async fn rerun_job(&self, job: u64) -> Result<(), Failed> {
        self.kept().calls.push("rerun_job");
        let mut kept = self.kept();
        kept.asked.push(Asked::Rerun(job));
        let refused = kept.refuses_rerun.clone();
        if let Some((why, false)) = &refused {
            return Err(answered(why));
        }
        let shows_in = kept.rerun_shows_after;
        let of = (kept.runs.iter())
            .position(|d| d.run.completed && kept.given(d).is_some_and(|(jobs, _)| jobs.iter().any(|j| j.id == job)))
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
        if kept.runs[of].shows_in.is_some() {
            // The run was asked to run again and still shows the attempt before: GitHub refuses a second ask, and the
            // next look shows the next attempt.
            kept.runs[of].shows_in = Some(1);
            return Err(answered("HTTP 403: the run is going on again"));
        }
        kept.runs[of].shows_in = Some(shows_in.max(1));
        if shows_in == 0 {
            kept.look_at_runs();
        }
        if std::mem::take(&mut kept.extra_attempt_after_rerun) {
            kept.runs[of].shows_in = Some(1);
            kept.look_at_runs();
        }
        if let Some(why) = kept.refuses_runs_after_rerun.take() {
            kept.refuses_runs = Some(why);
        }
        match refused {
            Some((why, true)) => Err(answered(&why)),
            _ => Ok(()),
        }
    }

    async fn jobs(&self, at: super::api::RunAt, tag: Option<&str>) -> Result<Jobs, Failed> {
        let held = self.kept().held_jobs.take();
        if let Some((began, finish)) = held {
            began.send(()).expect("the test waits for the jobs request");
            finish.await.expect("the test releases the jobs request");
        }
        let (reply, delay) = {
            let mut kept = self.kept();
            kept.calls.push("jobs");
            kept.jobs_requested_at.push(at);
            let run = at.id;
            let jobs = match kept.runs.iter().find(|d| d.run.id == run) {
                None if kept.pushed.iter().any(|s| s.run.id == run) => (kept.pushed.iter())
                    .filter(|s| s.run.id == run && at.attempt.is_none_or(|n| s.run.attempt == Some(n)))
                    .max_by_key(|s| s.run.attempt)
                    .map_or_else(Vec::new, |s| s.jobs.clone()),
                None => (kept.scheduled.iter().find(|s| s.past.id == run)).map_or_else(Vec::new, |s| s.jobs.clone()),
                Some(asked) if asked.another || asked.run.cancelled() => match (&kept.cancelled_jobs, asked.another) {
                    (Some(jobs), false) => jobs.clone(),
                    _ => {
                        let how = if asked.another { ANOTHER_CALLS } else { "cancelled" };
                        vec![Check {
                            id: 0,
                            name: "test".to_string(),
                            outcome: super::api::Outcome::Broken(how.to_string()),
                            url: None,
                            took: None,
                            queued: None,
                            labels: Vec::new(),
                            runner: None,
                            created: None,
                            failed_step: None,
                            unsettled: None,
                            steps: Vec::new(),
                            cut_after: None,
                        }]
                    }
                },
                Some(asked) => {
                    let given = (kept.given(asked)).map_or_else(Vec::new, |(jobs, _)| jobs.clone());
                    (given.into_iter())
                        .map(|job| match asked.taken {
                            true => job,
                            false => Check {
                                outcome: super::api::Outcome::Queued,
                                ..job
                            },
                        })
                        .collect()
                }
            };
            // As GitHub's, the entity tag is the same for the same answer, and differs for any other.
            let mut hasher = std::hash::DefaultHasher::new();
            std::hash::Hash::hash(&format!("{jobs:?}"), &mut hasher);
            let now = format!("W/\"{:016x}\"", std::hash::Hasher::finish(&hasher));
            let counted = tag != Some(now.as_str());
            kept.jobs_looked.push(Looked {
                counted,
                at: tokio::time::Instant::now(),
            });
            let reply = match counted {
                true => Jobs::Listed { jobs, tag: Some(now) },
                false => Jobs::Unchanged,
            };
            (reply, kept.jobs_delay.take())
        };
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        Ok(reply)
    }

    async fn runners(&self) -> Runners {
        self.kept().calls.push("runners");
        self.kept().asked.push(Asked::Runners);
        while self.kept().holds_runners {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
        self.kept().runners.clone().unwrap_or(Runners {
            named: REPOSITORY.to_string(),
            repository: Ok(Vec::new()),
            organisation: None,
        })
    }

    async fn rate_limit(&self) -> Result<RateLimit, Failed> {
        self.kept().calls.push("rate_limit");
        match self.kept().rate.clone() {
            Some(Ok(rate)) => Ok(rate),
            Some(Err(why)) => Err(answered(&why)),
            None => Err(answered("HTTP 404: Not Found")),
        }
    }

    async fn artifact(&self, run: u64, name: &str) -> Result<Option<Vec<Artifact>>, Failed> {
        self.kept().calls.push("artifact");
        let new_attempt = {
            let mut kept = self.kept();
            let advances = kept.rerun_during_artifact == Some(run);
            if advances {
                kept.rerun_during_artifact = None;
            }
            advances
        };
        if new_attempt {
            self.rerun_externally(run);
        }
        let command = self
            .kept()
            .command_artifact
            .as_ref()
            .filter(|(id, _)| *id == run)
            .map(|(_, command)| Arc::clone(command));
        if let Some(command) = command {
            return Box::pin(command.artifact(run, name)).await;
        }
        let mut kept = self.kept();
        if kept.rerun_after_artifact == Some(run) {
            kept.rerun_after_artifact = None;
            kept.rerun_after_current_read = Some(run);
        }
        let asked = (kept.runs.iter()).find(|d| d.run.id == run && !d.another && !d.run.cancelled());
        let workflow_error = kept
            .refuses_workflow_artifact
            .as_ref()
            .filter(|(workflow, _)| asked.is_some_and(|run| &run.workflow == workflow))
            .map(|(_, why)| why);
        if let Some(why) = kept.refuses_artifact.as_ref().or(workflow_error) {
            let failed = answered(why);
            return Err(match failed.http {
                Some(http) => failed.with_http(http.status, "GET"),
                None => failed,
            });
        }
        let artifact = match asked {
            Some(d) => kept.given(d).and_then(|(_, a)| a.clone()),
            None => (kept.scheduled.iter())
                .find(|s| s.past.id == run)
                .and_then(|s| s.artifact.clone()),
        };
        let copies = kept.copies.max(1);
        Ok(artifact.filter(|(n, _)| n == name).map(|(name, files)| {
            vec![Artifact {
                name,
                files,
                taken: Taken {
                    id: 700 + run,
                    created: "2026-12-16T13:28:19Z".to_string(),
                    copies,
                },
            }]
        }))
    }

    async fn log(&self, job: u64) -> Result<String, Failed> {
        let held = self.kept().held_log.take();
        if let Some((began, finish)) = held {
            let _ = began.send(());
            let _ = finish.await;
        }
        self.kept().calls.push("log");
        let mut kept = self.kept();
        kept.asked.push(Asked::Log(job));
        if let Some(why) = &kept.refuses_log {
            return Err(answered(why));
        }
        (kept.logs.get(&job).cloned()).ok_or_else(|| answered("HTTP 404: Not Found"))
    }

    async fn edit(&self, number: u64, title: &str, body: &str) -> Result<(), Failed> {
        self.kept().calls.push("edit");
        let mut kept = self.kept();
        kept.asked.push(Asked::Edit {
            number,
            title: title.to_string(),
            body: body.to_string(),
        });
        let (_, pull) = (kept.pulls.iter_mut())
            .find(|(_, p)| p.number == number)
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
        pull.title = title.to_string();
        pull.body = body.to_string();
        Ok(())
    }

    async fn ready(&self, node: &str) -> Result<(), Failed> {
        self.kept().calls.push("ready");
        let mut kept = self.kept();
        kept.asked.push(Asked::Ready(node.to_string()));
        let (_, pull) = (kept.pulls.iter_mut())
            .find(|(_, p)| p.node == node)
            .ok_or("Could not resolve to a node")?;
        pull.draft = false;
        Ok(())
    }

    async fn close(&self, number: u64, comment: &str) -> Result<(), Failed> {
        self.kept().calls.push("close");
        let mut kept = self.kept();
        kept.asked.push(Asked::Close {
            number,
            comment: comment.to_string(),
        });
        let refuses = kept.refuses_close.clone();
        let reads = kept.refuses_reads_after_close.clone();
        let (_, pull) = (kept.pulls.iter_mut())
            .find(|(_, p)| p.number == number)
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
        if let Some((why, then)) = refuses {
            pull.state = then;
            kept.refuses_reads = reads;
            return Err(answered(&why));
        }
        pull.state = State::Closed;
        Ok(())
    }

    async fn check_runs(&self, commit: &str, name: &str, app: u64) -> Result<Vec<CheckRun>, Failed> {
        let mut kept = self.kept();
        kept.calls.push("check_runs");
        kept.asked.push(Asked::CheckRuns {
            commit: commit.to_string(),
            name: name.to_string(),
            app,
        });
        Ok((kept.check_runs.iter())
            .filter(|(on, made)| on == commit && made.name == name && made.app == Some(app))
            .map(|(_, made)| made.clone())
            .collect())
    }

    async fn create_check_run(&self, made: &NewCheckRun) -> Result<CheckRun, Failed> {
        let mut kept = self.kept();
        kept.calls.push("create_check_run");
        kept.asked.push(Asked::CheckRun {
            commit: made.commit.clone(),
            name: made.name.clone(),
        });
        kept.recorded.push(made.clone());
        if let Some(why) = &kept.refuses_check_run {
            let mut failed = answered(why);
            if let Some(http) = &mut failed.http {
                http.request = crate::host::HttpRequest::CreateCheckRun;
            }
            return Err(failed);
        }
        let created = CheckRun {
            name: made.name.clone(),
            app: Some(APP),
            url: format!("https://github.example/checks/{}", kept.check_runs.len()),
            text: made.text.clone(),
        };
        kept.check_runs.push((made.commit.clone(), created.clone()));
        Ok(created)
    }

    async fn reopen(&self, number: u64) -> Result<(), Failed> {
        self.kept().calls.push("reopen");
        let mut kept = self.kept();
        kept.asked.push(Asked::Reopen(number));
        let (_, pull) = (kept.pulls.iter_mut())
            .find(|(_, p)| p.number == number)
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
        if pull.state != State::Closed {
            return Err(answered(
                "HTTP 422: Unprocessable Entity: the pull request is not closed",
            ));
        }
        pull.state = State::Open;
        Ok(())
    }
}
