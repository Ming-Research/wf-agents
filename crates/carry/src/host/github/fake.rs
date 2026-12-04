//! GitHub for the tests of the GitHub host: a bare repository on disk that the host pushes to and fetches from, and
//! in memory the pull requests, the jobs and results each commit's runs by hand are given, the logs of the jobs, the
//! merges and the closings, and the runners each layer lists. It keeps what it was asked, and each look at the runs of a
//! workflow, and at the jobs of a run, with whether GitHub would count it against its limit on requests: an answer of
//! the runs or the jobs counts, one that they are unchanged does not. Like GitHub, it lists the latest hundred runs of
//! a workflow, says whether they are all there are, and gives the runs made since a time up to a thousand, and one run
//! by its number. Its runs are made at times on a clock of its own, [`CLOCK_START`] and a second more for each run,
//! which the tests give the host's calls as the time they began.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::api::{
    Api, Check, File, Jobs, Latest, Layer, Listed, Merging, One, Past, Pull, RateLimit, Run, Runners, State, WINDOW,
    Window,
};
use crate::host::Failed;

/// GitHub, as far as the host reaches it.
pub(crate) struct Fake {
    /// The repository on GitHub.
    pub(crate) bare: PathBuf,
    state: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    /// The pull requests, each with its branch.
    pulls: Vec<(String, Pull)>,
    /// Why a merge is refused, where it is.
    refuses: Option<String>,
    /// Why the deletion of a branch is refused, where it is.
    refuses_delete: Option<String>,
    /// Whether a merge request, once asked, is never answered.
    hangs_merge: bool,
    /// How GitHub answers each merge request it is asked next, in order; it takes the request and lets it land at the
    /// first look at it where a test gave nothing.
    puts: VecDeque<Put>,
    /// The merge requests GitHub took that have not ended, at most one for each pull request.
    pending: Vec<Pending>,
    /// The pull requests whose merge landed on main and which read open until GitHub is next asked what became of a merge
    /// request, each with its merge commit, as GitHub shows a pull request merged some while after its merge.
    lagging: Vec<(u64, String)>,
    /// Whether another request is pending as soon as a pending one ends as failed, for another to find.
    rival: bool,
    /// Why a look at what became of a merge request is refused, where it is.
    refuses_result: Option<String>,
    /// How many merge requests GitHub took, which names the next.
    taken: u64,
    /// Why the list of every open pull request is refused, where it is.
    refuses_listing: Option<String>,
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
    /// Why a run by hand is refused, where every one is.
    refuses_dispatch: Option<String>,
    /// Why a run by hand of each workflow named here is refused, where it is.
    refuses_workflow: BTreeMap<String, String>,
    /// Why reading what a run uploaded is refused, where it is.
    refuses_artifact: Option<String>,
    /// Why reading the log of a job is refused, where it is.
    refuses_log: Option<String>,
    /// Whether GitHub lists none of the runs by hand, though it took them.
    hides_runs: bool,
    /// Why listing the runs by hand of a workflow is refused, where it is.
    refuses_runs: Option<String>,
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
    /// Whether a cancel takes no effect when it is asked, as GitHub's does not at once: the run goes on until a test
    /// finishes or cancels it.
    holds_cancel: bool,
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
    /// Whether each look at the jobs of a run that sends an entity tag is answered as unchanged, whatever the jobs are
    /// now, as an old answer GitHub keeps confirming is.
    confirms_jobs: bool,
    /// Whether each look at the jobs of a run is answered as unchanged, one that sends no entity tag too, as GitHub
    /// never does.
    confirms_every_look_at_jobs: bool,
    /// How long each look at the jobs of a run takes to be answered, as a request to GitHub takes time.
    jobs_delay: std::time::Duration,
    /// How many looks at the jobs of a run were sent with no entity tag.
    jobs_afresh: usize,
    /// The looks at a run by its number, in order.
    run_looked: Vec<Looked>,
    /// The runs a schedule or a person started, which the latest runs of a workflow list, in the order they began.
    scheduled: Vec<Scheduled>,
    /// Why the latest runs of a workflow are refused, where they are.
    refuses_latest: Option<String>,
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
}

/// What a merge request GitHub took comes to when GitHub is asked what became of it.
#[derive(Clone, Debug)]
pub(crate) enum Fate {
    /// It merges the pull request.
    Lands,
    /// It is pending at this many looks more, and merges the pull request at the next.
    LandsAfter(usize),
    /// It ends, and fails with these words.
    Fails(String),
    /// It ends, and fails with these words, as main moves on GitHub.
    FailsAfterMainMoved(String),
    /// It stays pending.
    Stays,
    /// It is put in a merge queue, which GitHub says of it when asked.
    Queues,
}

/// How GitHub answers a request to merge.
#[derive(Clone, Debug)]
pub(crate) enum Put {
    /// It takes the request, which comes to this when asked about, and says so.
    Takes(Fate),
    /// It takes the request, which comes to this, and the answer is cut off: the host is told of a fault of GitHub's.
    Cut(Fate),
    /// A person's merge lands the pull request between the host's read of it and this request, which GitHub answers as
    /// merged already.
    MergedMeanwhile,
    /// It refuses the request with these words, and takes nothing: a request that is lost before it reaches GitHub is
    /// refused so, with a fault of its own.
    Refuses(String),
    /// It says the pull request is merged, and the pull request reads open as before.
    MergedWhileOpen,
    /// It says the pull request is in a merge queue.
    Queued,
}

/// A merge request GitHub took and that has not ended.
struct Pending {
    uuid: String,
    number: u64,
    head: String,
    title: String,
    message: String,
    fate: Fate,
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
    /// What the run by hand gives: what its workflow on its commit is given, or else what its commit is.
    fn given(&self, run: &Dispatched) -> Option<&ByHand> {
        let key = (run.workflow.clone(), run.commit.clone());
        let turn = self
            .in_turn
            .get(&key)
            .and_then(|turns| turns.get(run.nth).or(turns.last()));
        turn.or_else(|| self.of_workflow.get(&key))
            .or_else(|| self.fast.get(&run.commit))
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
}

/// When the run of this number was made, on the clock of the fake: the runs are numbered from 1000 and made a second
/// apart.
fn created(id: u64) -> u64 {
    CLOCK_START + (id - 1000) * 1000
}

/// What the jobs of a run another request asked for come to, here: its tests cancelled.
pub(crate) const ANOTHER_CALLS: &str = "cancelled by another call";

/// How many runs a page of a list of runs holds.
const PAGE: usize = 100;

/// The time of the first run the fake makes, in milliseconds since 1970: 2026-11-30 at noon UTC. A second more for
/// each.
pub(crate) const CLOCK_START: u64 = 1_796_040_000_000;

/// What GitHub was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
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
    Merge {
        number: u64,
        head: String,
        method: String,
        title: String,
        message: String,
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
    Runners,
    Log(u64),
    Pull(u64),
    Latest {
        workflow: String,
        branch: String,
        tagged: bool,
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
    /// GitHub with a bare repository holding this repository's main branch.
    pub(crate) fn new(bare: PathBuf) -> Fake {
        Fake {
            bare,
            state: Mutex::new(Kept::default()),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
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

    /// Refuses to give what a run uploaded, with these words, until it is told otherwise.
    pub(crate) fn refuse_artifact(&self, why: Option<&str>) {
        self.kept().refuses_artifact = why.map(str::to_string);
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
                id,
                title: format!("by hand {id}"),
                started: true,
                completed: true,
                cancelled: false,
                url: format!("https://github.example/actions/runs/{id}"),
                took: None,
                created: created(id),
                ended: Some(created(id) + 1000),
            },
            taken: true,
        });
    }

    /// Refuses to list the runs by hand of any workflow, with these words, from now on.
    pub(crate) fn refuse_runs(&self, why: &str) {
        self.kept().refuses_runs = Some(why.to_string());
    }

    /// Lists none of the runs by hand from now on, though GitHub took them.
    pub(crate) fn hide_runs(&self) {
        self.kept().hides_runs = true;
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
    /// on where `runs_go_on` says, else completes.
    pub(crate) fn start_runs(&self) {
        let mut kept = self.kept();
        kept.queued = false;
        let going = kept.going;
        kept.requeued = false;
        for asked in &mut kept.runs {
            asked.run.started = true;
            asked.run.completed = !going;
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

    /// Has every run by hand asked for from now on start and go on until it is finished or cancelled.
    pub(crate) fn runs_go_on(&self) {
        self.kept().going = true;
    }

    /// Has a cancel of a run take no effect when it is asked, as GitHub's does not at once: the run is asked to be
    /// cancelled and goes on, its jobs as they stand, until [`Fake::finish_runs`] or [`Fake::cancel_runs`] ends it.
    pub(crate) fn hold_cancels(&self) {
        self.kept().holds_cancel = true;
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
                    id,
                    title: format!("before {id}"),
                    started: true,
                    completed: true,
                    cancelled: false,
                    url: format!("https://github.example/actions/runs/{id}"),
                    took: Some(*took),
                    created: created(id),
                    ended: Some(created(id) + took * 1000),
                },
                taken: true,
            });
        }
    }

    /// Completes every run by hand that is under way, as it ends with the jobs and results its commit is given.
    pub(crate) fn finish_runs(&self) {
        for asked in &mut self.kept().runs {
            // A run that ended before keeps the time it ended at: a change of it is a change of the list of runs.
            if !asked.run.completed {
                asked.run.ended = Some(created(asked.run.id) + 1000);
            }
            asked.run.started = true;
            asked.run.completed = true;
            asked.taken = true;
        }
    }

    /// Completes every run by hand of this workflow that is under way, as [`Fake::finish_runs`] does for every workflow.
    pub(crate) fn finish_workflow(&self, workflow: &str) {
        for asked in (self.kept().runs.iter_mut()).filter(|d| d.workflow == workflow) {
            // A run that ended before keeps the time it ended at: a change of it is a change of the list of runs.
            if !asked.run.completed {
                asked.run.ended = Some(created(asked.run.id) + 1000);
            }
            asked.run.started = true;
            asked.run.completed = true;
            asked.taken = true;
        }
    }

    /// Cancels every run by hand that is under way, as a person may: it completes cancelled, with nothing uploaded and
    /// its jobs cancelled.
    pub(crate) fn cancel_runs(&self) {
        for asked in (self.kept().runs.iter_mut()).filter(|d| !d.run.completed) {
            asked.run.completed = true;
            asked.run.cancelled = true;
            asked.run.ended = Some(created(asked.run.id) + 1000);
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
    pub(crate) fn refuse_listing(&self, why: &str) {
        self.kept().refuses_listing = Some(why.to_string());
    }

    /// Refuses every merge, with these words.
    pub(crate) fn refuse_merges(&self, why: &str) {
        self.kept().refuses = Some(why.to_string());
    }

    /// Refuses every deletion of a branch, with these words.
    pub(crate) fn refuse_deletes(&self, why: &str) {
        self.kept().refuses_delete = Some(why.to_string());
    }

    /// Answers the next merge request this way, after the ones given before.
    pub(crate) fn put(&self, put: Put) {
        self.kept().puts.push_back(put);
    }

    /// Refuses every look at what became of a merge request, with these words.
    pub(crate) fn refuse_results(&self, why: &str) {
        self.kept().refuses_result = Some(why.to_string());
    }

    /// Makes another request pending as soon as a pending one ends as failed.
    pub(crate) fn rivalled(&self) {
        self.kept().rival = true;
    }

    /// The request of this pull request that is pending lands now, as one whose answer was cut off may, and the pull
    /// request reads open until GitHub is next asked what became of a merge request. Its merge commit is named and not
    /// made: main is as it was.
    pub(crate) fn lands_unseen(&self, number: u64) {
        let mut kept = self.kept();
        let at = (kept.pending.iter())
            .position(|p| p.number == number)
            .expect("a pending request");
        let landed = kept.pending.remove(at);
        kept.lagging.push((number, format!("landed-{}", landed.head)));
    }

    /// Leaves every merge request unanswered, as one whose answer never comes.
    pub(crate) fn hang_merges(&self) {
        self.kept().hangs_merge = true;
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
        let mut kept = self.kept();
        let number = kept.pulls.len() as u64 + 1;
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
    pub(crate) fn jobs_looked(&self) -> Vec<Looked> {
        self.kept().jobs_looked.clone()
    }

    /// Has each look at the jobs of a run from now on that sends an entity tag be answered as unchanged, whatever the
    /// jobs are by then, as an old answer GitHub keeps confirming is; a look that sends none is answered with the jobs
    /// as they are.
    pub(crate) fn confirm_jobs_as_unchanged(&self) {
        self.kept().confirms_jobs = true;
    }

    /// Has each look at the jobs of a run from now on be answered as unchanged, one that sends no entity tag too, which
    /// GitHub never does.
    pub(crate) fn confirm_every_look_at_the_jobs_as_unchanged(&self) {
        self.kept().confirms_every_look_at_jobs = true;
    }

    /// Has each look at the jobs of a run from now on take this long to be answered.
    pub(crate) fn delay_jobs(&self, delay: std::time::Duration) {
        self.kept().jobs_delay = delay;
    }

    /// How many looks at the jobs of a run were sent with no entity tag.
    pub(crate) fn jobs_looked_afresh(&self) -> usize {
        self.kept().jobs_afresh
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

    /// Puts the branch at this commit, as far as GitHub says where a branch is.
    pub(crate) fn branch_at(&self, branch: &str, commit: &str) {
        self.kept().heads.insert(branch.to_string(), commit.to_string());
    }

    /// Refuses the latest runs of every workflow, with these words, until it is told otherwise.
    pub(crate) fn refuse_latest(&self, why: Option<&str>) {
        self.kept().refuses_latest = why.map(str::to_string);
    }

    /// The looks at the latest runs of a workflow, in order.
    pub(crate) fn latest_looked(&self) -> Vec<Looked> {
        self.kept().latest_looked.clone()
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

    /// The pull requests of the branch, each open one at the branch's head.
    fn of(&self, branch: &str) -> Vec<Pull> {
        let head = self.head(branch);
        let mut kept = self.kept();
        for (of, pull) in &mut kept.pulls {
            if of == branch
                && pull.state == State::Open
                && let Some(head) = &head
            {
                pull.head = head.clone();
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
        Some(_) => Failed::refused(why),
        None => Failed::from(why),
    }
}

/// What GitHub says of a request that has not ended.
fn still_pending(pending: &Pending) -> Merging {
    Merging::Pending {
        uuid: pending.uuid.clone(),
        head: pending.head.clone(),
    }
}

/// Moves main in the bare repository on by a commit of someone else's, which holds the tree main had.
fn move_main(bare: &std::path::Path) -> Result<String, String> {
    let git = |args: &[&str]| -> Result<String, String> {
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
    };
    let main = git(&["rev-parse", "refs/heads/main"])?;
    let moved = git(&[
        "commit-tree",
        &format!("{main}^{{tree}}"),
        "-p",
        &main,
        "-m",
        "main moves on",
    ])?;
    git(&["update-ref", "refs/heads/main", &moved])?;
    Ok(moved)
}

/// Squashes the commit onto main in the bare repository, as GitHub's squash merge does, by a commit of this title and
/// message, and gives the new head.
fn squash(bare: &std::path::Path, head: &str, title: &str, message: &str) -> Result<String, String> {
    let git = |args: &[&str]| -> Result<String, String> {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(bare)
            .args(args)
            .env("GIT_AUTHOR_NAME", "GitHub")
            .env("GIT_AUTHOR_EMAIL", "noreply@github.example")
            .env("GIT_COMMITTER_NAME", "GitHub")
            .env("GIT_COMMITTER_EMAIL", "noreply@github.example")
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    let main = git(&["rev-parse", "refs/heads/main"])?;
    let tree = format!("{head}^{{tree}}");
    let mut args = vec!["commit-tree", &tree, "-p", &main, "-m", title];
    if !message.is_empty() {
        args.extend(["-m", message]);
    }
    let squashed = git(&args)?;
    git(&["update-ref", "refs/heads/main", &squashed])?;
    Ok(squashed)
}

impl Api for Fake {
    async fn pull(&self, number: u64) -> Result<Option<Pull>, Failed> {
        self.kept().calls.push("pull");
        self.kept().asked.push(Asked::Pull(number));
        let found = (self.kept().pulls.iter())
            .find(|(_, p)| p.number == number)
            .map(|(branch, _)| branch.clone());
        Ok(found.and_then(|branch| self.of(&branch).into_iter().find(|p| p.number == number)))
    }

    async fn pulls(&self, branch: &str) -> Result<Vec<Pull>, Failed> {
        self.kept().calls.push("pulls");
        let mut kept = self.kept();
        kept.asked.push(Asked::Pulls(branch.to_string()));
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

    async fn merge(
        &self,
        number: u64,
        head: &str,
        method: &str,
        title: &str,
        message: &str,
    ) -> Result<Merging, Failed> {
        self.kept().calls.push("merge");
        let hangs = {
            let mut kept = self.kept();
            kept.asked.push(Asked::Merge {
                number,
                head: head.to_string(),
                method: method.to_string(),
                title: title.to_string(),
                message: message.to_string(),
            });
            kept.hangs_merge
        };
        if hangs {
            std::future::pending::<()>().await;
        }
        let mut kept = self.kept();
        if let Some(why) = &kept.refuses {
            return Err(answered(why));
        }
        let (_, pull) = (kept.pulls.iter())
            .find(|(_, p)| p.number == number)
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
        match pull.state {
            State::Merged => {
                let commit = pull.merge_commit.clone().unwrap_or_default();
                return Ok(Merging::Merged { commit });
            }
            State::Closed => return Err(answered("HTTP 400: Pull request is closed")),
            State::Open => {}
        }
        if pull.draft {
            return Err(answered("HTTP 400: Pull request is still a draft"));
        }
        if let Some(pending) = kept.pending.iter().find(|p| p.number == number) {
            return Ok(Merging::Pending {
                uuid: pending.uuid.clone(),
                head: pending.head.clone(),
            });
        }
        let pull_head = pull.head.clone();
        if pull_head != head {
            return Err(answered(
                "HTTP 409: Head branch was modified. Review and try the merge again.",
            ));
        }
        let put = kept.puts.pop_front().unwrap_or(Put::Takes(Fate::Lands));
        let (cut, fate) = match put {
            Put::Takes(fate) => (false, fate),
            Put::Cut(fate) => (true, fate),
            Put::Refuses(why) => return Err(answered(&why)),
            Put::MergedMeanwhile => {
                let commit = squash(&self.bare, head, title, message)?;
                for (_, pull) in &mut kept.pulls {
                    if pull.number == number {
                        pull.state = State::Merged;
                        pull.merge_commit = Some(commit.clone());
                    }
                }
                return Ok(Merging::Merged { commit });
            }
            Put::MergedWhileOpen => {
                return Ok(Merging::Merged {
                    commit: "the commit GitHub merged".to_string(),
                });
            }
            Put::Queued => return Ok(Merging::Enqueued),
        };
        kept.taken += 1;
        let uuid = format!("merge-{}", kept.taken);
        kept.pending.push(Pending {
            uuid: uuid.clone(),
            number,
            head: head.to_string(),
            title: title.to_string(),
            message: message.to_string(),
            fate,
        });
        if cut {
            return Err(answered("HTTP 502: Bad Gateway"));
        }
        Ok(Merging::Accepted { uuid })
    }

    async fn merge_result(&self, number: u64, uuid: &str) -> Result<Merging, Failed> {
        self.kept().calls.push("merge_result");
        let mut kept = self.kept();
        if let Some(why) = &kept.refuses_result {
            return Err(answered(why));
        }
        // A pull request GitHub merged some while ago is shown merged by now.
        for (lagged, commit) in std::mem::take(&mut kept.lagging) {
            for (_, pull) in &mut kept.pulls {
                if pull.number == lagged {
                    pull.state = State::Merged;
                    pull.merge_commit = Some(commit.clone());
                }
            }
        }
        let at = (kept.pending.iter())
            .position(|p| p.number == number && p.uuid == uuid)
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
        match kept.pending[at].fate.clone() {
            Fate::Stays => Ok(still_pending(&kept.pending[at])),
            Fate::Queues => Ok(Merging::Enqueued),
            Fate::LandsAfter(looks) if looks > 0 => {
                kept.pending[at].fate = Fate::LandsAfter(looks - 1);
                Ok(still_pending(&kept.pending[at]))
            }
            Fate::Fails(why) | Fate::FailsAfterMainMoved(why) => {
                let moves = matches!(kept.pending[at].fate, Fate::FailsAfterMainMoved(_));
                let ended = kept.pending.remove(at);
                if moves {
                    move_main(&self.bare)?;
                }
                if std::mem::take(&mut kept.rival) {
                    kept.taken += 1;
                    let rival = Pending {
                        uuid: format!("merge-{}", kept.taken),
                        fate: Fate::Stays,
                        ..ended
                    };
                    kept.pending.push(rival);
                }
                Ok(Merging::Failed { why })
            }
            Fate::Lands | Fate::LandsAfter(_) => {
                let Pending {
                    head, title, message, ..
                } = kept.pending.remove(at);
                let commit = squash(&self.bare, &head, &title, &message)?;
                for (_, pull) in &mut kept.pulls {
                    if pull.number == number {
                        pull.state = State::Merged;
                        pull.merge_commit = Some(commit.clone());
                    }
                }
                Ok(Merging::Merged { commit })
            }
        }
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
        dropped
            .map(|_| ())
            .map_err(|why| Failed::refused(format!("git did not run: {why}")))
    }

    async fn runs(&self, workflow: &str, branch: &str, tag: Option<&str>) -> Result<Listed, Failed> {
        self.kept().calls.push("runs");
        let mut kept = self.kept();
        if let Some(why) = &kept.refuses_runs {
            return Err(answered(why));
        }
        let hidden = kept.hides_runs;
        let listed: Vec<Run> = (kept.runs.iter().rev())
            .filter(|d| !hidden && d.workflow == workflow && d.branch == branch)
            .map(|d| d.run.clone())
            .collect();
        // As GitHub's, the page is the latest hundred, and its list says whether it holds more.
        let all = listed.len() <= PAGE;
        let runs: Vec<Run> = listed.into_iter().take(PAGE).collect();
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
        self.kept().calls.push("runs_since");
        let mut kept = self.kept();
        kept.asked.push(Asked::Since {
            workflow: workflow.to_string(),
            since,
        });
        let hidden = kept.hides_runs;
        // As GitHub's, to the second, newest first, and no more than the first thousand.
        let made: Vec<Run> = (kept.runs.iter().rev())
            .filter(|d| !hidden && d.workflow == workflow && d.branch == branch && d.run.created >= since / 1000 * 1000)
            .map(|d| d.run.clone())
            .collect();
        let complete = made.len() <= WINDOW;
        Ok(Window {
            runs: made.into_iter().take(WINDOW).collect(),
            complete,
        })
    }

    async fn one_run(&self, id: u64, tag: Option<&str>) -> Result<One, Failed> {
        self.kept().calls.push("one_run");
        let mut kept = self.kept();
        kept.asked.push(Asked::One(id));
        let run = (kept.runs.iter())
            .find(|d| d.run.id == id)
            .map(|d| d.run.clone())
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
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

    async fn dispatch(&self, workflow: &str, branch: &str, inputs: &[(String, String)]) -> Result<(), Failed> {
        self.kept().calls.push("dispatch");
        let input = |name: &str| (inputs.iter()).find(|(n, _)| n == name).map(|(_, v)| v.clone());
        let mut kept = self.kept();
        kept.asked.push(Asked::Dispatch {
            workflow: workflow.to_string(),
            branch: branch.to_string(),
            inputs: inputs.to_vec(),
        });
        if let Some(why) = kept
            .refuses_dispatch
            .as_ref()
            .or_else(|| kept.refuses_workflow.get(workflow))
        {
            return Err(answered(why));
        }
        drop(kept);
        self.head(branch)
            .ok_or_else(|| answered("HTTP 422: No ref found for the branch"))?;
        let commit = input("commit").ok_or_else(|| answered("HTTP 422: Required input 'commit' not provided"))?;
        let call = input("call").unwrap_or_default();
        let mut kept = self.kept();
        let mut made = vec![(call, false)];
        if kept.another_call {
            made.push(("another".to_string(), true));
        }
        let (ran, going, requeued) = (!kept.queued && !kept.requeued, kept.going, kept.requeued);
        for (call, another) in made {
            let id = 1000 + kept.runs.len() as u64;
            let nth = (kept.runs.iter())
                .filter(|d| !d.another && d.workflow == workflow && d.commit == commit)
                .count();
            kept.runs.push(Dispatched {
                workflow: workflow.to_string(),
                branch: branch.to_string(),
                commit: commit.clone(),
                another,
                nth,
                run: Run {
                    id,
                    title: format!("fast {call}"),
                    started: ran,
                    completed: ran && !going,
                    cancelled: false,
                    url: format!("https://github.example/actions/runs/{id}"),
                    took: None,
                    created: created(id),
                    ended: (ran && !going).then(|| created(id) + 1000),
                },
                taken: ran || requeued,
            });
        }
        Ok(())
    }

    async fn cancel(&self, run: u64) -> Result<(), Failed> {
        self.kept().calls.push("cancel");
        let mut kept = self.kept();
        kept.asked.push(Asked::Cancel(run));
        kept.cancelled_at.push((run, tokio::time::Instant::now()));
        if kept.holds_cancel {
            return Ok(());
        }
        for asked in (kept.runs.iter_mut()).filter(|d| d.run.id == run && !d.run.completed) {
            asked.run.completed = true;
            asked.run.cancelled = true;
            asked.run.ended = Some(created(asked.run.id) + 1000);
        }
        Ok(())
    }

    async fn jobs(&self, run: u64, tag: Option<&str>) -> Result<Jobs, Failed> {
        self.kept().calls.push("jobs");
        let delay = self.kept().jobs_delay;
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let mut kept = self.kept();
        let jobs = match kept.runs.iter().find(|d| d.run.id == run) {
            None => (kept.scheduled.iter().find(|s| s.past.id == run)).map_or_else(Vec::new, |s| s.jobs.clone()),
            Some(asked) if asked.another || asked.run.cancelled => {
                let how = if asked.another { ANOTHER_CALLS } else { "cancelled" };
                vec![Check {
                    id: 0,
                    name: "test".to_string(),
                    outcome: super::api::Outcome::Broken(how.to_string()),
                    url: None,
                    took: None,
                    queued: None,
                    labels: Vec::new(),
                    unsettled: None,
                }]
            }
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
        if tag.is_none() {
            kept.jobs_afresh += 1;
        }
        let counted =
            tag != Some(now.as_str()) && !(kept.confirms_jobs && tag.is_some()) && !kept.confirms_every_look_at_jobs;
        kept.jobs_looked.push(Looked {
            counted,
            at: tokio::time::Instant::now(),
        });
        Ok(match counted {
            true => Jobs::Listed { jobs, tag: Some(now) },
            false => Jobs::Unchanged,
        })
    }

    async fn runners(&self) -> Runners {
        self.kept().calls.push("runners");
        self.kept().asked.push(Asked::Runners);
        while self.kept().holds_runners {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
        self.kept().runners.clone().unwrap_or(Runners {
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

    async fn artifact(&self, run: u64, name: &str) -> Result<Option<Vec<File>>, Failed> {
        self.kept().calls.push("artifact");
        let kept = self.kept();
        if let Some(why) = &kept.refuses_artifact {
            return Err(answered(why));
        }
        let asked = (kept.runs.iter()).find(|d| d.run.id == run && !d.another && !d.run.cancelled);
        let artifact = match asked {
            Some(d) => kept.given(d).and_then(|(_, a)| a.clone()),
            None => (kept.scheduled.iter())
                .find(|s| s.past.id == run)
                .and_then(|s| s.artifact.clone()),
        };
        Ok(artifact.filter(|(n, _)| n == name).map(|(_, files)| files))
    }

    async fn log(&self, job: u64) -> Result<String, Failed> {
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
        let (_, pull) = (kept.pulls.iter_mut())
            .find(|(_, p)| p.number == number)
            .ok_or_else(|| answered("HTTP 404: Not Found"))?;
        pull.state = State::Closed;
        Ok(())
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
