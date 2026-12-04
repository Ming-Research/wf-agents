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
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::api::{
    Api, Check, File, Jobs, Latest, Layer, Listed, One, Past, Pull, RateLimit, Run, Runners, State, WINDOW, Window,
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
    /// Why the deletion of a branch is refused, where it is.
    refuses_delete: Option<String>,
    /// Why the list of every open pull request is refused, where it is.
    refuses_listing: Option<String>,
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
                },
                taken: true,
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
        for asked in (self.kept().runs.iter_mut()).filter(|d| !d.run.completed) {
            asked.run.completed = true;
            asked.run.cancelled = true;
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
    fn hooked(&self, name: &str, script: &str) {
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
        Some(_) => Failed::refused(why),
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
