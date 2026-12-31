//! A host for the tests of the acts: it gives the head of main it is set to, the branch's title as the words of the
//! commit a merge lands, with the work's head as its second parent, and the verdicts it is given, in order,
//! each once it is let go where it is told to hold them; merges by saying main is where it is; and keeps what it was
//! asked, the title of each branch it was given, what asked for each verdict and each run of the tests, what the
//! stop it was given told it of the head of main, and when each began. It runs no test for the agents' tool, and keeps
//! what it was asked to run, giving the words it is set to. Its pull requests are at addresses of its own, and it says
//! of each it is asked to close what it is set to say.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use driver::red_main::{Known, RedCheck, RedTest};
use service::OpenPull;
use store::Continues;
use tokio::sync::{Barrier, Notify};

use super::{
    Asking, Branch, Completion, EarlyRun, EarlyStart, Ended, Failed, Found, Host, Landing, LotEntry, Manifest, Named,
    NotMerged, Part, Pushed, Readied, Ready, Verdict,
};
use crate::held::Stop;

/// What the fake host says of the pull requests commits of main came in by: by commit, or why it cannot say.
type Pulling = Result<BTreeMap<String, Vec<u64>>, String>;

/// The host's answers, and what it was asked.
pub(crate) struct Fake {
    pub(crate) recover_dispatch: bool,
    pub(crate) lose_push_reply: bool,
    pub(crate) removing: Option<Box<dyn Fn() + Send + Sync>>,
    /// What each look at main says it left of the checkout.
    left: Mutex<Option<store::CheckoutLeft>>,
    main: Mutex<String>,
    verdicts: Mutex<VecDeque<Result<Option<Verdict>, Failed>>>,
    /// The verdicts it gives, in order, on the last commit of the works before a lot's first failing one; with none, it
    /// gives the step's verdict where the whole check judged it, as a host that runs the whole check at each step.
    completions: Mutex<VecDeque<Result<Verdict, Failed>>>,
    /// The verdicts it gives each of these commits, whenever asked, before those it gives in order.
    of_commit: Mutex<BTreeMap<String, Result<Option<Verdict>, Failed>>>,
    /// Whether it judges the commits of a lot's search at the same time.
    pub(crate) together: bool,
    /// Whether no verdict of it reads the runs of another, as the local host's.
    pub(crate) follows_none: bool,
    /// Whether each verdict notes a run of its commit in the stop it is given, as a host that asks for runs does.
    noting_runs: bool,
    /// What each verdict on a commit before a lot's last waits at, until as many are asked as it holds: the commit of
    /// the lot's last, which does not wait, beside it.
    meeting: Option<(String, Arc<Barrier>)>,
    /// The commits whose verdicts wait until they are let go.
    held_of: Option<(Vec<String>, Arc<Notify>)>,
    /// What each verdict on the works before a lot's first failing one waits at, until it is let go.
    completion_held: Option<Arc<Notify>>,
    /// How long the verdict on each of these commits takes, unless it is told to stop before.
    taking: BTreeMap<String, Duration>,
    /// How long each verdict by the whole check takes, unless it is told to stop before.
    taking_whole: Option<Duration>,
    /// As `taking_whole`, of each verdict before a work's turn.
    taking_before_turn: Option<Duration>,
    /// The verdict it gives whenever it is asked for one before a work's turn.
    before_turn: Option<Result<Option<Verdict>, Failed>>,
    /// How long a verdict before a turn that is told to stop takes to say so, as one that cancels its runs does.
    cancelling: Duration,
    /// Whether each verdict told to stop before it was given cancels its runs, as its stop says then.
    told_cancels: std::sync::Mutex<Vec<bool>>,
    /// The commits whose verdict was told to stop while it was being taken, by [`Fake::taking`].
    stopped: Mutex<Vec<String>>,
    /// The commits whose step the search had stopped, its answer found without it, as the verdict was given.
    let_be: Mutex<Vec<String>>,
    manifests: Mutex<Vec<(String, Vec<LotEntry>)>>,
    squashes: bool,
    /// The base and works of each early run it was asked to start.
    aheads: Mutex<Vec<(String, Vec<LotEntry>)>>,
    /// The calls of the runs started early it was asked to cancel, one list for each request.
    cancelled_ahead: Mutex<Vec<Vec<String>>>,
    /// Why it cannot confirm cancellation of a workflow, where it cannot.
    cancellation_unconfirmed: Option<String>,
    /// Why it refuses to start an early run, where it does.
    refusing_ahead: Option<String>,
    unstarted: Option<String>,
    stopping_ahead: Option<tokio::sync::watch::Sender<bool>>,
    /// The call of the early run of `proof.yml` each verdict was told to wait for, in order.
    followed: Mutex<Vec<Option<String>>>,
    /// What lets each verdict go, where it is held until then.
    holding: Option<Arc<Notify>>,
    /// Whether a read of the head of main and a merge never end once asked for.
    stuck: bool,
    /// Why letting go fails, where it does.
    ending: Mutex<Option<String>>,
    /// Why reading the head of main fails, where it does.
    unreadable: Mutex<Option<String>>,
    asked: Mutex<Vec<Asked>>,
    /// What it says of the tests it is asked to run; its reason for running none where there are none.
    tests: Mutex<Option<String>>,
    /// The failures it gives, in order, each to one request to run tests, before it says what it says of them.
    failing: Mutex<VecDeque<Failed>>,
    /// The title of each branch it was given, in order.
    titles: Mutex<Vec<String>>,
    /// What asked for each verdict and each run of the tests, in order.
    askings: Mutex<Vec<Asking>>,
    /// When each of them began, as its stop said it, in the same order.
    began: Mutex<Vec<Option<work::Time>>>,
    /// What it gives of what an item continues; a refusal where it is given none.
    continuing: Mutex<Option<Result<String, Failed>>>,
    /// What the stop of each verdict and each run of the tests told it of main, in order.
    told: Mutex<Vec<Told>>,
    /// The pull requests it says a commit of main came in by, where it is given any; a commit not in it has none. With
    /// none given it has no pull requests, as the local repository.
    pulling: Mutex<Option<Pulling>>,
    /// What lets each answer of the pull requests commits came in by go, where it is held until then.
    pulls_held: Option<Arc<Notify>>,
    /// The commits it leaves out of its answer of the pull requests commits came in by, as a host that does not say
    /// each commit it is asked of.
    pulls_left_out: Mutex<Vec<String>>,
    /// The failures it gives, in order, each to one merge of a lot it is asked to make ready, before it makes one ready.
    unready: Mutex<VecDeque<NotMerged>>,
    /// What it answers, in order, each to one push of a lot, before it lands each it is asked to.
    pushes: Mutex<VecDeque<Result<Pushed, Failed>>>,
    /// The branches it keeps apart from the local repository, each by its name with its commit, where it is given any;
    /// with none given it keeps none, as the local repository.
    branches: Mutex<Option<Vec<(String, String)>>>,
    /// What it says of closing a pull request; with none set, that it keeps no pull requests, as the local repository.
    closing: Mutex<Option<service::PullClosedSaid>>,
    /// How many times it was asked for the verdict by the whole check through [`Host::verdict`], which a host that makes
    /// a record of the whole check overrides: every such request is judged as `judge` judges the whole check.
    whole_verdicts: Mutex<usize>,
}

/// What the stop a host was given told it of the head of main.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Told {
    /// What the readings on the head of main the verdict was asked on said; none for a run of the tests, which is asked
    /// on no head.
    pub(crate) known: Option<Known>,
    /// The tests that were red on main.
    pub(crate) red_tests: Vec<RedTest>,
    /// The named checks that were red on main.
    pub(crate) red_checks: Vec<RedCheck>,
    /// The machine of the work's build, which the check is placed by.
    pub(crate) built_on: Option<String>,
    /// How long each workflow of the project usually takes, which a cancelled one is estimated by.
    pub(crate) workflow_times: BTreeMap<String, u64>,
    /// The turns that measurements of the call took and no end was kept for, which the host takes the turn of a slice
    /// whose run it finds on a machine already from.
    pub(crate) turns_without_end: Vec<store::TurnTaken>,
}

impl Told {
    fn of(stop: &Stop, known: Option<&Known>) -> Told {
        Told {
            known: known.cloned(),
            red_tests: stop.red_tests().to_vec(),
            red_checks: stop.red_checks().to_vec(),
            built_on: stop.built_on().map(str::to_string),
            workflow_times: stop.usual_workflow_times().clone(),
            turns_without_end: stop.turns_given().to_vec(),
        }
    }
}

/// What the host was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// The head of main.
    Main,
    /// What the commit a merge lands is made with, the work's head being this commit.
    Landing(String),
    /// The verdict on this commit by the whole check.
    Verdict(String),
    /// The verdict on this commit by this part of the check alone.
    Part(String, Part),
    /// The whole check's verdict on this commit, the last of the works before a lot's first failing one, asked for by
    /// this work and asking.
    Complete(String, u64, Asking),
    /// To delete the branch retained for a prefix that will no longer be checked.
    DropPrefix(String),
    /// The agents' request to run these tests and checks, as they named them.
    RunTests(Named),
    /// To merge, the check having passed this commit.
    Merge(Option<String>),
    /// To make ready the merge in a lot of this commit, which the check passed.
    Ready(String),
    /// To land these commits of a lot, by one push.
    Land(Vec<String>),
    Published(String, String),
    Promoted(String),
    /// To settle the merge in a lot of this commit, as the push answered.
    Settle(String, Pushed),
    /// To let go of what it holds for the branch, the work having merged or not.
    End(String, Ended),
    /// To take up again what it held for the branch, the work having been reopened.
    Reopen(String),
    /// The head of what an item continues.
    Continued(Continues),
    /// The pull requests these commits of main came in by.
    MainPulls(Vec<String>),
    /// To close the pull request of this number, saying this on it.
    ClosePull(u64, String),
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Fake {
    /// A host whose main is at this commit, with no verdict to give.
    pub(crate) fn new(main: &str) -> Fake {
        Fake {
            recover_dispatch: false,
            lose_push_reply: false,
            removing: None,
            left: Mutex::new(None),
            main: Mutex::new(main.to_string()),
            verdicts: Mutex::new(VecDeque::new()),
            completions: Mutex::new(VecDeque::new()),
            manifests: Mutex::new(Vec::new()),
            of_commit: Mutex::new(BTreeMap::new()),
            together: false,
            follows_none: false,
            noting_runs: false,
            meeting: None,
            held_of: None,
            completion_held: None,
            taking: BTreeMap::new(),
            taking_whole: None,
            taking_before_turn: None,
            before_turn: None,
            cancelling: Duration::ZERO,
            told_cancels: Default::default(),
            stopped: Mutex::default(),
            let_be: Mutex::default(),
            squashes: false,
            aheads: Mutex::new(Vec::new()),
            cancelled_ahead: Mutex::new(Vec::new()),
            cancellation_unconfirmed: None,
            refusing_ahead: None,
            unstarted: None,
            stopping_ahead: None,
            followed: Mutex::new(Vec::new()),
            holding: None,
            stuck: false,
            ending: Mutex::new(None),
            unreadable: Mutex::new(None),
            asked: Mutex::new(Vec::new()),
            tests: Mutex::new(None),
            failing: Mutex::new(VecDeque::new()),
            titles: Mutex::new(Vec::new()),
            askings: Mutex::new(Vec::new()),
            began: Mutex::new(Vec::new()),
            continuing: Mutex::new(None),
            told: Mutex::new(Vec::new()),
            pulling: Mutex::new(None),
            pulls_held: None,
            pulls_left_out: Mutex::new(Vec::new()),
            unready: Mutex::new(VecDeque::new()),
            pushes: Mutex::new(VecDeque::new()),
            branches: Mutex::new(None),
            closing: Mutex::new(None),
            whole_verdicts: Mutex::new(0),
        }
    }

    /// How many times it was asked for the verdict by the whole check through [`Host::verdict`].
    pub(crate) fn whole_verdicts(&self) -> usize {
        *lock(&self.whole_verdicts)
    }

    pub(crate) fn squashing(mut self) -> Self {
        self.squashes = true;
        self
    }

    /// Refuses to start an early run, for this reason.
    pub(crate) fn refusing_ahead(mut self, why: &str) -> Self {
        self.refusing_ahead = Some(why.to_string());
        self
    }

    /// Starts an early run of one workflow and says of another, `gate.yml`, that its start got no answer, for this
    /// reason.
    pub(crate) fn unanswered_ahead(mut self, why: &str) -> Self {
        self.unstarted = Some(why.to_string());
        self
    }

    /// Tells whoever listens on this to stop as an early run is started.
    pub(crate) fn stopping_ahead(mut self, told: tokio::sync::watch::Sender<bool>) -> Self {
        self.stopping_ahead = Some(told);
        self
    }

    pub(crate) fn followed(&self) -> Vec<Option<String>> {
        lock(&self.followed).clone()
    }

    pub(crate) fn aheads(&self) -> Vec<(String, Vec<LotEntry>)> {
        lock(&self.aheads).clone()
    }

    pub(crate) fn cancelled_ahead(&self) -> Vec<Vec<String>> {
        lock(&self.cancelled_ahead).clone()
    }

    pub(crate) fn manifests(&self) -> Vec<(String, Vec<LotEntry>)> {
        lock(&self.manifests).clone()
    }

    /// Refuses the next merge of a lot it is asked to make ready with this, before it makes one ready.
    pub(crate) fn unready(&self, not: NotMerged) {
        lock(&self.unready).push_back(not);
    }

    /// Answers the next push of a lot with this, before it lands each it is asked to.
    pub(crate) fn pushes(self, answer: Result<Pushed, Failed>) -> Fake {
        lock(&self.pushes).push_back(answer);
        self
    }

    /// Main moves to this commit, as another's merge moves it.
    pub(crate) fn moves(&self, to: &str) {
        *lock(&self.main) = to.to_string();
    }

    /// Says this of each pull request it is asked to close from now on.
    pub(crate) fn closes_saying(&self, said: service::PullClosedSaid) {
        *lock(&self.closing) = Some(said);
    }

    /// Keeps these branches apart from the local repository, each by its name with its commit.
    pub(crate) fn branches_are(&self, branches: &[(&str, &str)]) {
        let branches = (branches.iter()).map(|(name, commit)| (name.to_string(), commit.to_string()));
        *lock(&self.branches) = Some(branches.collect());
    }

    /// Holds each answer of the pull requests commits of main came in by until `until` lets it go, as a host that is slow.
    pub(crate) fn holding_pulls(mut self, until: Arc<Notify>) -> Fake {
        self.pulls_held = Some(until);
        self
    }

    /// Says that these commits of main came in by these pull requests, and any other by none, until it is told otherwise.
    pub(crate) fn pulled(&self, by: BTreeMap<String, Vec<u64>>) {
        *lock(&self.pulling) = Some(Ok(by));
    }

    /// Leaves this commit out of its answers of the pull requests commits of main came in by, saying nothing of it.
    pub(crate) fn pulls_leaving_out(&self, commit: &str) {
        lock(&self.pulls_left_out).push(commit.to_string());
    }

    /// Fails to say which pull requests the commits of main came in by, with these words, until it is told otherwise.
    pub(crate) fn pulls_unsaid(&self, why: &str) {
        *lock(&self.pulling) = Some(Err(why.to_string()));
    }

    /// Gives this when it is asked for the head of what an item continues.
    pub(crate) fn continued_at(self, answer: Result<String, Failed>) -> Fake {
        *lock(&self.continuing) = Some(answer);
        self
    }

    /// Fails to let go, with these words, until it is told otherwise.
    pub(crate) fn ending(&self, refused: Option<&str>) {
        *lock(&self.ending) = refused.map(str::to_string);
    }

    /// Fails to give the head of main, with these words, until it is told otherwise.
    pub(crate) fn leaving(&self, left: Option<store::CheckoutLeft>) {
        *lock(&self.left) = left;
    }

    pub(crate) fn unreadable(&self, why: Option<&str>) {
        *lock(&self.unreadable) = why.map(str::to_string);
    }

    /// Gives this verdict when it is next asked for one.
    pub(crate) fn judges(self, verdict: Result<Option<Verdict>, Failed>) -> Fake {
        lock(&self.verdicts).push_back(verdict);
        self
    }

    /// Gives this verdict on the last commit of the works before a lot's first failing one, when it is next asked to
    /// judge them.
    pub(crate) fn completes(self, verdict: Verdict) -> Fake {
        lock(&self.completions).push_back(Ok(verdict));
        self
    }

    /// Judges the works before a lot's first failing one only once `until` lets it go.
    pub(crate) fn holding_completion(mut self, until: Arc<Notify>) -> Fake {
        self.completion_held = Some(until);
        self
    }

    /// Fails as this when it is next asked to judge the works before a lot's first failing one.
    pub(crate) fn completion_fails(self, failed: Failed) -> Fake {
        lock(&self.completions).push_back(Err(failed));
        self
    }

    /// Gives this verdict whenever it is asked for one on this commit.
    pub(crate) fn judges_commit(self, commit: &str, verdict: Result<Option<Verdict>, Failed>) -> Fake {
        lock(&self.of_commit).insert(commit.to_string(), verdict);
        self
    }

    /// Judges the commits of a lot's search at the same time.
    pub(crate) fn together(mut self) -> Fake {
        self.together = true;
        self
    }

    /// Notes a run of each commit judged.
    pub(crate) fn noting_runs(mut self) -> Fake {
        self.noting_runs = true;
        self
    }

    /// Records an unresolved lookup when cleanup tries to cancel a workflow.
    pub(crate) fn cancellation_unconfirmed(mut self, why: &str) -> Fake {
        self.cancellation_unconfirmed = Some(why.to_string());
        self
    }

    /// Answers no verdict on a commit other than `tail` until `steps` of them have been asked for.
    pub(crate) fn meeting(mut self, tail: &str, steps: usize) -> Fake {
        self.meeting = Some((tail.to_string(), Arc::new(Barrier::new(steps))));
        self
    }

    /// Holds each verdict on one of these commits until `until` lets it go.
    pub(crate) fn holding_of(mut self, commits: &[&str], until: Arc<Notify>) -> Fake {
        self.held_of = Some((commits.iter().map(|c| c.to_string()).collect(), until));
        self
    }

    /// Gives the verdict on this commit after `millis`, or none where it is told to stop before.
    pub(crate) fn taking(mut self, commit: &str, millis: u64) -> Fake {
        self.taking.insert(commit.to_string(), Duration::from_millis(millis));
        self
    }

    /// Gives each verdict before a work's turn after `millis`, or none where it is told to stop before.
    pub(crate) fn taking_before_turn(mut self, millis: u64) -> Fake {
        self.taking_before_turn = Some(Duration::from_millis(millis));
        self
    }

    /// Whether each verdict told to stop before it was given was to cancel its runs, in order.
    pub(crate) fn told_cancels(&self) -> Vec<bool> {
        lock(&self.told_cancels).clone()
    }

    /// Takes `millis` to stop a verdict before a turn that is told to.
    pub(crate) fn cancelling(mut self, millis: u64) -> Fake {
        self.cancelling = Duration::from_millis(millis);
        self
    }

    /// Gives this verdict whenever it is asked for one before a work's turn.
    pub(crate) fn judges_before_turn(mut self, verdict: Result<Option<Verdict>, Failed>) -> Fake {
        self.before_turn = Some(verdict);
        self
    }

    /// Gives each verdict by the whole check after `millis`, or none where it is told to stop before.
    pub(crate) fn taking_whole(mut self, millis: u64) -> Fake {
        self.taking_whole = Some(Duration::from_millis(millis));
        self
    }

    /// The commits whose verdict was told to stop while it was being taken, by name.
    pub(crate) fn stopped(&self) -> Vec<String> {
        let mut stopped = lock(&self.stopped).clone();
        stopped.sort();
        stopped
    }

    /// The commits whose step the search had stopped as its verdict was given, by name.
    pub(crate) fn settled_without(&self) -> Vec<String> {
        lock(&self.let_be).clone()
    }

    /// Holds each verdict it is asked for until `until` lets it go, as a host whose checks run long.
    pub(crate) fn holding(mut self, until: Arc<Notify>) -> Fake {
        self.holding = Some(until);
        self
    }

    /// Never ends a read of the head of main nor a merge, as a host whose program does not end.
    pub(crate) fn stuck(mut self) -> Fake {
        self.stuck = true;
        self
    }

    /// Says these words of the tests it is asked to run.
    pub(crate) fn runs(self, said: &str) -> Fake {
        *lock(&self.tests) = Some(said.to_string());
        self
    }

    /// Fails the next request to run tests with this, before it says what it says of them.
    pub(crate) fn fails(self, failed: Failed) -> Fake {
        lock(&self.failing).push_back(failed);
        self
    }

    /// What it was asked, in order.
    pub(crate) fn asked(&self) -> Vec<Asked> {
        lock(&self.asked).clone()
    }

    /// The title of each branch it was given, in order.
    pub(crate) fn titles(&self) -> Vec<String> {
        lock(&self.titles).clone()
    }

    /// What asked for each verdict and each run of the tests, in order.
    pub(crate) fn askings(&self) -> Vec<Asking> {
        lock(&self.askings).clone()
    }

    /// What the stop of each verdict and each run of the tests told it of main, in order.
    pub(crate) fn told(&self) -> Vec<Told> {
        lock(&self.told).clone()
    }

    /// When what asked for each verdict and each run of the tests began, in order, as its stop said it.
    pub(crate) fn began(&self) -> Vec<Option<work::Time>> {
        lock(&self.began).clone()
    }

    /// Keeps the title of the branch it is given.
    fn given(&self, branch: &Branch<'_>) {
        lock(&self.titles).push(branch.title.to_string());
    }
}

impl Fake {
    /// Main moves to the last commit, unless it was told to answer otherwise.
    fn move_main(&self, commits: Vec<String>) -> Result<Pushed, Failed> {
        lock(&self.asked).push(Asked::Land(commits.clone()));
        if let Some(answer) = lock(&self.pushes).pop_front() {
            return answer;
        }
        if let Some(last) = commits.last() {
            *lock(&self.main) = last.clone();
            if self.lose_push_reply {
                return Err(Failed::passing("Lost the push reply."));
            }
        }
        Ok(Pushed::Landed)
    }
}

impl Host for Fake {
    fn recovers_check_dispatches(&self) -> bool {
        self.recover_dispatch
    }
    type CheckSettings = ();

    fn check_settings(&self) -> Self::CheckSettings {}

    fn merges_head(&self) -> Result<bool, Failed> {
        Ok(!self.squashes)
    }

    async fn run_ahead(
        &self,
        _branch: &Branch<'_>,
        manifest: Manifest<'_>,
        _settings: &(),
        _stop: &Stop,
    ) -> Result<EarlyStart, Failed> {
        if let Some(why) = &self.refusing_ahead {
            return Err(why.clone().into());
        }
        lock(&self.aheads).push((manifest.base.to_string(), manifest.works.to_vec()));
        if let Some(told) = &self.stopping_ahead {
            told.send_replace(true);
        }
        let run = |workflow: &str| EarlyRun {
            workflow: workflow.to_string(),
            call: format!("call-{}", manifest.tail()),
        };
        let mut started = EarlyStart {
            runs: vec![run("proof.yml")],
            failed: Vec::new(),
        };
        if let Some(why) = &self.unstarted {
            started.runs.push(run("gate.yml"));
            started.failed.push(format!("gate.yml: {why}"));
        }
        Ok(started)
    }

    async fn cancel_ahead(&self, runs: &[EarlyRun], _just_asked: bool, stop: &Stop) -> Result<(), Failed> {
        lock(&self.cancelled_ahead).push(runs.iter().map(|run| run.call.clone()).collect());
        if let Some(why) = &self.cancellation_unconfirmed {
            for run in runs {
                stop.note_cancel_lookup_failed(run, why);
            }
            return Err(Failed::passing(why.clone()));
        }
        Ok(())
    }

    async fn drop_prefix_branch(&self, branch: &str) {
        lock(&self.asked).push(Asked::DropPrefix(branch.to_owned()));
    }

    async fn main(&self) -> Result<String, String> {
        lock(&self.asked).push(Asked::Main);
        if self.stuck {
            std::future::pending::<()>().await;
        }
        match lock(&self.unreadable).clone() {
            Some(why) => Err(why),
            None => Ok(lock(&self.main).clone()),
        }
    }

    /// The commit a merge lands is titled by the branch's title alone, and has the work's head as its second parent.
    async fn landing(&self, branch: &Branch<'_>, _: &str, head: &str, _: &mut Stop) -> Result<Landing, Failed> {
        self.given(branch);
        lock(&self.asked).push(Asked::Landing(head.to_string()));
        Ok(Landing {
            message: branch.title.to_string(),
            merges: !self.squashes,
        })
    }

    async fn let_go(&self, _: &Branch<'_>, _: usize, _: Asking, _: &Stop) {}

    async fn judge(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        _: &Self::CheckSettings,
        part: &Part,
        asking: Asking,
        _: &tokio::sync::Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        self.given(branch);
        let commit = manifest.tail();
        if self.recover_dispatch {
            let main = lock(&self.main).clone();
            assert_eq!(
                stop.check_source(),
                Some(main.as_str()),
                "the workflows run as main has them"
            );
            let (owner, _, records) = stop.formal_check().expect("indexed dispatch recovery");
            let workflow = "proof.yml".to_string();
            let call = "dispatch".to_string();
            let run = work::CheckCiRun {
                repository: "o/r".into(),
                id: 42,
            };
            let dispatch = records.check_recovery.dispatches(owner).next();
            if let Some(place) = dispatch {
                stop.restore_check_dispatch(owner, place, records);
                assert_eq!(stop.dispatch_run(&EarlyRun { workflow, call }), Some(run));
            } else {
                stop.keep_check_ci(work::CheckCiOperation::Dispatch {
                    workflow: workflow.clone(),
                    call: call.clone(),
                    commit: Some(commit.into()),
                    discovery_ms: Some(1000),
                    runner: Some("linux".into()),
                    prefix_completion: None,
                    evidence: Some(work::CheckCiDispatch {
                        repository: run.repository.clone(),
                        reference: "main".into(),
                        input_digest: "inputs".into(),
                        request: Some(work::CheckCiRequest {
                            source: main,
                            call: call.clone(),
                            role: work::timed::Source::Full,
                            again: 0,
                            inputs_without_call: None,
                        }),
                    }),
                })
                .await?;
                stop.keep_check_ci(work::CheckCiOperation::DispatchReceipt { workflow, call, run })
                    .await?;
            }
        }
        if self.noting_runs {
            stop.note_run("proof.yml", commit);
        }
        lock(&self.manifests).push((manifest.base.to_string(), manifest.works.to_vec()));
        lock(&self.told).push(Told::of(stop, stop.known_on(manifest.base)));
        lock(&self.followed).push(stop.follows("proof.yml").map(|run| run.call));
        lock(&self.askings).push(asking);
        lock(&self.began).push(stop.began_at());
        lock(&self.asked).push(match part {
            Part::Whole => Asked::Verdict(commit.to_string()),
            part => Asked::Part(commit.to_string(), part.clone()),
        });
        if let Some(until) = &self.holding {
            until.notified().await;
        }
        if let Some((tail, met)) = &self.meeting
            && tail != commit
        {
            met.wait().await;
        }
        if let Some((commits, until)) = &self.held_of
            && commits.iter().any(|held| held == commit)
        {
            until.notified().await;
        }
        let of_part = match part {
            Part::Whole => self.taking_whole,
            Part::BeforeTurn => self.taking_before_turn,
            _ => None,
        };
        if let Some(takes) = self.taking.get(commit).copied().or(of_part) {
            tokio::select! {
                () = tokio::time::sleep(takes) => {}
                () = stop.told() => {
                    if *part == Part::BeforeTurn {
                        tokio::time::sleep(self.cancelling).await;
                    }
                    lock(&self.stopped).push(commit.to_string());
                    lock(&self.told_cancels).push(stop.cancels_runs());
                    return Ok(None);
                }
            }
        }
        if stop.search_settled() {
            lock(&self.let_be).push(commit.to_string());
        }
        let before_turn = self.before_turn.clone().filter(|_| *part == Part::BeforeTurn);
        let given = before_turn.or_else(|| lock(&self.of_commit).get(commit).cloned());
        let next = given.or_else(|| lock(&self.verdicts).pop_front());
        next.unwrap_or_else(|| Err("the fake host has no verdict to give".into()))
    }

    fn judges_together(&self) -> bool {
        self.together
    }

    fn follows_runs(&self) -> bool {
        !self.follows_none
    }

    async fn complete(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        _: &Self::CheckSettings,
        found: Found<'_>,
        asking: Asking,
        _: &tokio::sync::Mutex<()>,
        _: &mut Stop,
    ) -> Result<Completion, Failed> {
        let asked = Asked::Complete(manifest.tail().to_string(), branch.work.0, asking);
        lock(&self.asked).push(asked);
        if let Some(until) = &self.completion_held {
            until.notified().await;
        }
        let whole = matches!(found.last.part, None | Some(Part::Whole));
        Ok(match lock(&self.completions).pop_front() {
            Some(verdict) => Completion::Judged(Box::new(verdict?)),
            None if whole => Completion::Judged(Box::new(found.before.clone())),
            None => Completion::Unrun,
        })
    }

    async fn verdict(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        asking: Asking,
        repository: &tokio::sync::Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        *lock(&self.whole_verdicts) += 1;
        self.judge(branch, manifest, settings, &Part::Whole, asking, repository, stop)
            .await
    }

    async fn merge(&self, branch: &Branch<'_>, checked: Option<&str>, _: &mut Stop) -> Result<String, NotMerged> {
        self.given(branch);
        lock(&self.asked).push(Asked::Merge(checked.map(str::to_string)));
        if self.stuck {
            std::future::pending::<()>().await;
        }
        Ok(lock(&self.main).clone())
    }

    /// A commit main is at has landed; any other is ready, with the pull request of the work's number.
    async fn ready(&self, branch: &Branch<'_>, checked: &str, _: usize, _: &mut Stop) -> Result<Readied, NotMerged> {
        self.given(branch);
        lock(&self.asked).push(Asked::Ready(checked.to_string()));
        if let Some(not) = lock(&self.unready).pop_front() {
            return Err(not);
        }
        if *lock(&self.main) == checked {
            return Ok(Readied::Landed(checked.to_string()));
        }
        let number = branch.work.0;
        Ok(Readied::Ready(Ready {
            checked: checked.to_string(),
            head: format!("head of {}", branch.place.branch),
            reference: branch.place.reference(),
            pull: Some((number, format!("https://example.test/pull/{number}"))),
        }))
    }

    async fn promote_batch(&self, _work: store::WorkNumber, tip: &str, _publication: &str) -> Result<(), String> {
        lock(&self.asked).push(Asked::Promoted(tip.into()));
        Err("Promotion failed.".into())
    }

    async fn publish_batch(&self, tip: &str, record: &str) -> Result<(), Failed> {
        lock(&self.asked).push(Asked::Published(tip.into(), record.into()));
        Ok(())
    }

    /// Main moves to the last commit, unless it was told to answer otherwise.
    async fn land(&self, lot: &[Ready]) -> Result<Pushed, Failed> {
        let commits: Vec<String> = lot.iter().map(|ready| ready.checked.clone()).collect();
        self.move_main(commits)
    }

    async fn land_batch(&self, _: &Branch<'_>, _: &str, tip: &str) -> Result<Pushed, Failed> {
        self.move_main(vec![tip.to_owned()])
    }

    /// The request is settled as the push answered, as GitHub's merge settles it.
    async fn settle(
        &self,
        branch: &Branch<'_>,
        ready: &Ready,
        _: usize,
        pushed: &Pushed,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        self.given(branch);
        lock(&self.asked).push(Asked::Settle(ready.checked.clone(), pushed.clone()));
        if let Some((number, _)) = &ready.pull {
            stop.merge_settled(*number, &ready.checked, *pushed == Pushed::Landed);
        }
        match pushed {
            Pushed::Landed => Ok(ready.checked.clone()),
            Pushed::Refused(words) => Err(NotMerged::refused(words.clone())),
        }
    }

    async fn continued(&self, what: &Continues) -> Result<String, Failed> {
        lock(&self.asked).push(Asked::Continued(what.clone()));
        let answer = lock(&self.continuing).clone();
        answer.unwrap_or_else(|| Err(Failed::refused("the fake host has nothing an item continues to give")))
    }

    fn kept_main(&self) -> String {
        "refs/heads/main".to_string()
    }

    async fn run_tests(
        &self,
        branch: &Branch<'_>,
        named: &Named,
        asking: Asking,
        _: &tokio::sync::Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<String>, Failed> {
        self.given(branch);
        lock(&self.told).push(Told::of(stop, None));
        lock(&self.askings).push(asking);
        lock(&self.began).push(stop.began_at());
        lock(&self.asked).push(Asked::RunTests(named.clone()));
        if let Some(failed) = lock(&self.failing).pop_front() {
            return Err(failed);
        }
        let said = lock(&self.tests).clone();
        said.map(Some).ok_or_else(|| Failed::from(NO_TOOLS))
    }

    async fn remove_builds(&self, _: store::WorkNumber) {
        if let Some(removing) = &self.removing {
            removing();
        }
    }

    async fn end(&self, branch: &Branch<'_>, ended: Ended) -> Result<(), String> {
        self.given(branch);
        let refused = lock(&self.ending).clone();
        lock(&self.asked).push(Asked::End(branch.place.branch.clone(), ended));
        refused.map_or(Ok(()), Err)
    }

    async fn reopen(&self, branch: &Branch<'_>) -> Result<(), String> {
        self.given(branch);
        lock(&self.asked).push(Asked::Reopen(branch.place.branch.clone()));
        Ok(())
    }

    fn checkout_left(&self) -> Option<store::CheckoutLeft> {
        lock(&self.left).clone()
    }

    fn pull_at(&self, number: u64) -> Option<String> {
        Some(format!("https://host.example/pull/{number}"))
    }

    async fn open_pulls(&self) -> Result<Option<Vec<OpenPull>>, String> {
        Ok(None)
    }

    async fn branches(&self) -> Result<Option<Vec<(String, String)>>, String> {
        Ok(lock(&self.branches).clone())
    }

    async fn close_pull(&self, number: u64, said: &str) -> service::PullClosedSaid {
        lock(&self.asked).push(Asked::ClosePull(number, said.to_string()));
        // default: a fake host told nothing of closing keeps no pull requests, as the local repository.
        lock(&self.closing).clone().unwrap_or(Ok(service::PullClosed::NoPulls))
    }

    async fn pull_merged(&self, number: u64) -> Result<service::PullMerged, Failed> {
        Ok(service::PullMerged::NotMerged(format!(
            "the fake host has no pull request {number}"
        )))
    }

    async fn main_pulls(&self, commits: &[String]) -> Result<Option<BTreeMap<String, Vec<u64>>>, String> {
        lock(&self.asked).push(Asked::MainPulls(commits.to_vec()));
        if let Some(until) = &self.pulls_held {
            until.notified().await;
        }
        match lock(&self.pulling).clone() {
            None => Ok(None),
            Some(Err(why)) => Err(why),
            Some(Ok(by)) => Ok(Some(
                commits
                    .iter()
                    .filter(|commit| !lock(&self.pulls_left_out).contains(commit))
                    .map(|commit| (commit.clone(), by.get(commit).cloned().unwrap_or_default()))
                    .collect(),
            )),
        }
    }
}

/// What the fake host says where the agents' tool asks it to run tests and it is set to say nothing.
pub(crate) const NO_TOOLS: &str = "the fake host runs no test for the agents' tool";
