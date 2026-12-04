//! What the GitHub host asks of GitHub, apart from what `git` pushes and fetches: the pull requests of a branch and
//! their text, the merge and the closing of a pull request, and a workflow run by hand with its runs (the latest of
//! them, those created since a time, and one by its number), their jobs, what they uploaded and the log of a job, and
//! the runners the repository's workflows may run on. [`Gh`](super::gh::Gh) asks GitHub with the `gh` command line;
//! the tests ask a fake.

use std::collections::BTreeMap;
use std::future::Future;

use crate::host::Failed;

/// A pull request, as far as the host reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pull {
    pub number: u64,
    /// Where a person sees it.
    pub url: String,
    pub state: State,
    /// The commit at the head of its branch.
    pub head: String,
    /// The branch it would be merged into.
    pub base: String,
    /// The commit its merge made, once it is merged.
    pub merge_commit: Option<String>,
    pub title: String,
    /// What it says of itself below its title; empty where it says nothing.
    pub body: String,
    /// Whether it is a draft, which is not yet for anyone to review or merge.
    pub draft: bool,
    /// GitHub's id of it among all its objects, by which a draft is made ready.
    pub node: String,
    /// When GitHub last updated it, in milliseconds since 1970.
    pub updated: u64,
    /// The branch its head is on.
    pub branch: String,
    /// Whether its head is on a branch of another repository, a fork, or of none that GitHub still has.
    pub from_fork: bool,
}

/// What GitHub says of a request to merge a pull request in the background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Merging {
    /// The request was taken: a new one, to run in the background, which `uuid` names (the answer 202 of GitHub's request
    /// to merge).
    Accepted { uuid: String },
    /// A request is pending: the one `uuid` names, which asked to merge the pull request at `head`. It is what GitHub
    /// answers a request to merge while another of the pull request has not ended (409), and what it says of a request
    /// it was asked about that has not ended.
    Pending { uuid: String, head: String },
    /// The pull request is merged, and `commit` is its merge commit: the pull request was merged before this request
    /// (the answer 200 of GitHub's request to merge), or the request asked about merged it.
    Merged { commit: String },
    /// The request ended without merging, for the reason GitHub gives.
    Failed { why: String },
    /// The pull request is in a merge queue, which will merge it or not: not a merge of the engine's.
    Enqueued,
}

/// The most open pull requests of a repository [`Api::open_pulls`] reads.
pub const OPEN_PULLS: usize = 1000;

/// The most commits [`Api::commit_pulls`] is asked about at once: GitHub's GraphQL answers a hundred aliased lookups in one
/// request.
pub const COMMITS: usize = 100;

/// The most runs GitHub gives of a list of a workflow's runs that is cut by a branch, an event or a time.
pub const WINDOW: usize = 1000;

/// Whether a pull request is open, or was closed with or without its merge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    Closed,
    Merged,
}

/// One job of a run of a workflow, by its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// GitHub's id of the job, by which its log is read.
    pub id: u64,
    pub name: String,
    pub outcome: Outcome,
    /// Where a person sees it, where it says.
    pub url: Option<String>,
    /// How long it took, in whole seconds, from its start to its end as GitHub records them; only for a job that ran to
    /// a conclusion of passed or failed, and none where GitHub gives no usable start or end.
    pub took: Option<u64>,
    /// How long it waited for a runner, in whole seconds, from when GitHub created it to when it started, as GitHub
    /// records them; only for a job that started, and none where GitHub gives no usable time of either.
    pub queued: Option<u64>,
    /// The labels of the runner the job asked for (`runs-on`), as GitHub gives them: `self-hosted` and the labels of a
    /// runner of the owner's own, or the name of a machine of GitHub's.
    pub labels: Vec<String>,
    /// The name of the runner that took it, as GitHub gives it; none where no runner has taken it, and where GitHub gives
    /// none.
    pub runner: Option<String>,
    /// When GitHub created it, in milliseconds since 1970, to the second; none where GitHub gives no usable time.
    pub created: Option<u64>,
    /// How long the job has been listed as not ended after the run it is of was listed as completed, where the host
    /// waited the time the run may take for it and gave the jobs as they stood with this one still pending or queued;
    /// none for every other job.
    pub unsettled: Option<std::time::Duration>,
}

/// What came of a check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It is under way: a runner has taken it, and it is not complete.
    Pending,
    /// It has not started: no runner has taken it yet.
    Queued,
    /// It did not run: its condition was false, or a job it needs did not succeed.
    Skipped,
    /// It passed.
    Passed,
    /// It judged the code and found it wanting, with GitHub's word for how.
    Failed(String),
    /// It ended without judging the code, with GitHub's word for how: it was cancelled, say.
    Broken(String),
}

impl Outcome {
    /// Whether a runner took the check: it is under way, or it ran to a verdict. One skipped never ran, and one that
    /// ended without judging, as one cancelled, may have ended before any runner took it.
    pub fn started(&self) -> bool {
        matches!(self, Outcome::Pending | Outcome::Passed | Outcome::Failed(_))
    }
}

/// A run of a workflow, as far as the host reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Its number.
    pub id: u64,
    /// Its name, as the workflow's `run-name` made it.
    pub title: String,
    /// Whether GitHub says it is under way or complete. One it says is queued may still have started: once a job has
    /// run and the next waits for a runner, GitHub says the run is queued again, and only its jobs tell the two apart
    /// ([`Outcome::started`]). A run that has started may have jobs that wait for a runner still (`Outcome::Queued`).
    pub started: bool,
    /// Whether it has completed.
    pub completed: bool,
    /// Whether it completed cancelled, having judged nothing.
    pub cancelled: bool,
    /// Where a person sees it.
    pub url: String,
    /// How long it took, in whole seconds, from its start to its last change as GitHub records them (`run_started_at`
    /// and `updated_at`): only for a run that completed and was not cancelled, and none where GitHub gives no usable
    /// times.
    pub took: Option<u64>,
    /// When GitHub made it, in milliseconds since 1970, to the second.
    pub created: u64,
}

/// What GitHub answered to a look at the runs of a workflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listed {
    /// The latest runs, newest first, and the entity tag GitHub gave this answer, which a later look sends back; none
    /// where it gave none. `all` says whether they are every run there is: GitHub says its list holds no more than it
    /// gave.
    Runs {
        runs: Vec<Run>,
        all: bool,
        tag: Option<String>,
    },
    /// The runs are as the answer whose entity tag the look sent gave them: GitHub answered 304, which costs nothing
    /// against its limit on requests.
    Unchanged,
}

/// What GitHub answered to a look at one run, by its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum One {
    /// The run, and the entity tag GitHub gave this answer, which a later look sends back; none where it gave none.
    Run { run: Run, tag: Option<String> },
    /// The run is as the answer whose entity tag the look sent gave it: GitHub answered 304, which costs nothing
    /// against its limit on requests.
    Unchanged,
}

/// The runs by hand of a workflow created since a time, as far as GitHub gives them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    /// The runs read, each once, newest first as GitHub lists them.
    pub runs: Vec<Run>,
    /// Whether every run created since the time is among them. It is not where GitHub gave the most it gives of such a
    /// list, [`WINDOW`], since it says nothing of whether it holds more.
    pub complete: bool,
}

/// A run of a workflow on a branch, whatever started it (a schedule, a push, a person), as the reading of a nightly
/// workflow reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    /// Its number.
    pub id: u64,
    /// Where a person sees it.
    pub url: String,
    /// The commit it ran on.
    pub commit: String,
    /// Whether it has completed.
    pub completed: bool,
    /// How GitHub says it ended, where it has completed: `success`, `failure`, `timed_out`, `cancelled`, `skipped`,
    /// `neutral`, `startup_failure`, `action_required` or `stale`; none where it has not.
    pub conclusion: Option<String>,
    /// When it began, in milliseconds since 1970; for a run not yet begun, when it was made.
    pub started: u64,
    /// When it ended (its last change, as GitHub records it), in milliseconds since 1970, where it has completed; none
    /// where it has not.
    pub ended: Option<u64>,
}

/// What GitHub answered to a look at the latest runs of a workflow on a branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Latest {
    /// The runs, newest first as GitHub lists them, and the entity tag GitHub gave this answer, which a later look sends
    /// back; none where it gave none.
    Runs { runs: Vec<Past>, tag: Option<String> },
    /// The runs are as the answer whose entity tag the look sent gave them: GitHub answered 304, which costs nothing
    /// against its limit on requests.
    Unchanged,
}

/// What GitHub answered to a look at the jobs of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Jobs {
    /// The jobs, and the entity tag GitHub gave this answer, which a later look sends back; none where it gave none.
    Listed { jobs: Vec<Check>, tag: Option<String> },
    /// The jobs are as the answer whose entity tag the look sent gave them: GitHub answered 304.
    Unchanged,
}

/// A self-hosted runner, as far as the host reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runner {
    /// The name GitHub gives it, which a job it took names it by.
    pub name: String,
    /// Whether it is connected to GitHub, busy or not.
    pub online: bool,
    /// Whether it is running a job; none where GitHub does not say, which is neither busy nor idle.
    pub busy: Option<bool>,
    /// The labels a workflow's `runs-on` names it by.
    pub labels: Vec<String>,
}

/// The runners one layer lists, the repository's or its organisation's, or GitHub's words for why it could not be read:
/// a token that may not read them is refused.
pub type Layer = Result<Vec<Runner>, String>;

/// The runners a repository's workflows may run on, as each layer they are registered at lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runners {
    /// The runners registered for the repository itself.
    pub repository: Layer,
    /// The runners registered for the organisation that owns the repository; none where its owner is no organisation.
    pub organisation: Option<Layer>,
}

/// How many requests the engine's GitHub App may still make to GitHub's REST API, and when the count starts again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateLimit {
    /// How many requests it may make in the window.
    pub limit: u64,
    /// How many of them it has left.
    pub remaining: u64,
    /// When the window ends and the count starts again, in milliseconds since 1970.
    pub resets: u64,
}

/// A file a run uploaded: its path in the artifact, with `/` between its parts, and its bytes.
pub type File = (String, Vec<u8>);

/// What the GitHub host asks of GitHub, in the repository it is given. An `Err` is GitHub's refusal or failure, in
/// words that say which, of the kind the status of GitHub's answer tells: a fault of GitHub's or its limit on requests
/// passes, any other refusal does not; none where GitHub gave no answer.
pub trait Api: Send + Sync + 'static {
    /// The pull requests whose head is this branch of the repository, open or not.
    fn pulls(&self, branch: &str) -> impl Future<Output = Result<Vec<Pull>, Failed>> + Send;

    /// Every pull request open in the repository, whatever its branch, each page of GitHub's list read; it is an `Err`
    /// where the repository holds more than [`OPEN_PULLS`] of them, which a list cut short would hide.
    fn open_pulls(&self) -> impl Future<Output = Result<Vec<Pull>, Failed>> + Send;
    /// The pull request of this number; none where the repository has none so numbered.
    fn pull(&self, number: u64) -> impl Future<Output = Result<Option<Pull>, Failed>> + Send;

    /// For each of these commits, at most [`COMMITS`] of them, the numbers of the pull requests merged into the branch
    /// `base` that GitHub says the commit is part of, the smallest first; none for a commit with none. A commit GitHub
    /// does not have, or that is no commit, is a refusal, as is a list of pull requests longer than GitHub gave.
    fn commit_pulls(
        &self,
        base: &str,
        commits: &[String],
    ) -> impl Future<Output = Result<BTreeMap<String, Vec<u64>>, Failed>> + Send;

    /// Opens a pull request of the branch into the base, with this title and body, as a draft.
    fn open(
        &self,
        branch: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> impl Future<Output = Result<Pull, Failed>> + Send;

    /// Asks GitHub to merge the pull request in the background, directly and not through a merge queue, by the method
    /// (`squash`, `merge` or `rebase`), provided its head is the commit, the commit the merge makes titled so and with
    /// this message under its title. GitHub says it took the request ([`Merging::Accepted`]), that another request of the
    /// pull request is pending ([`Merging::Pending`]), that the pull request is merged already, or is in a merge queue;
    /// it refuses a pull request it cannot merge, as a closed one or a draft.
    fn merge(
        &self,
        number: u64,
        head: &str,
        method: &str,
        title: &str,
        message: &str,
    ) -> impl Future<Output = Result<Merging, Failed>> + Send;

    /// What became of the merge request of the pull request that GitHub named by this id: pending, merged, in a queue or
    /// failed. GitHub keeps what it says of a request for a day after the request's last change.
    fn merge_result(&self, number: u64, uuid: &str) -> impl Future<Output = Result<Merging, Failed>> + Send;

    /// Deletes the branch of the repository; a branch that is not there is no fault.
    fn delete(&self, branch: &str) -> impl Future<Output = Result<(), Failed>> + Send;

    /// The commit the branch of the repository is at on GitHub.
    fn branch_head(&self, branch: &str) -> impl Future<Output = Result<String, Failed>> + Send;

    /// The latest runs by hand of the workflow asked for on the branch, a hundred of them at most, and whether they are
    /// every run there is. Given the entity tag of an earlier answer, it is [`Listed::Unchanged`] where they are as
    /// that answer gave them; given none, it is never that.
    fn runs(
        &self,
        workflow: &str,
        branch: &str,
        tag: Option<&str>,
    ) -> impl Future<Output = Result<Listed, Failed>> + Send;

    /// The runs by hand of the workflow on the branch that GitHub made at or after the time, in milliseconds since 1970
    /// (it is taken to the second), whichever were made since, page after page: a run made while the pages are read
    /// moves the later pages, and is read once.
    fn runs_since(
        &self,
        workflow: &str,
        branch: &str,
        since: u64,
    ) -> impl Future<Output = Result<Window, Failed>> + Send;

    /// The run of this number. Given the entity tag of an earlier answer, it is [`One::Unchanged`] where it is as that
    /// answer gave it; given none, it is never that. A run GitHub does not have is a refusal.
    fn one_run(&self, id: u64, tag: Option<&str>) -> impl Future<Output = Result<One, Failed>> + Send;

    /// The latest runs of the workflow on the branch, whatever started them, but for those of pull requests. Given the
    /// entity tag of an earlier answer, it is [`Latest::Unchanged`] where they are as that answer gave them; given none,
    /// it is never that.
    fn latest_runs(
        &self,
        workflow: &str,
        branch: &str,
        tag: Option<&str>,
    ) -> impl Future<Output = Result<Latest, Failed>> + Send;

    /// Runs the workflow by hand on the branch, with these inputs.
    fn dispatch(
        &self,
        workflow: &str,
        branch: &str,
        inputs: &[(String, String)],
    ) -> impl Future<Output = Result<(), Failed>> + Send;

    /// Cancels the run, where it is not complete; one complete already is left as it is.
    fn cancel(&self, run: u64) -> impl Future<Output = Result<(), Failed>> + Send;

    /// The jobs of the run, each as a check. Given the entity tag of an earlier answer, it is [`Jobs::Unchanged`] where
    /// they are as that answer gave them; given none, it is never that.
    fn jobs(&self, run: u64, tag: Option<&str>) -> impl Future<Output = Result<Jobs, Failed>> + Send;

    /// The runners the repository's workflows may run on, as the repository and, where an organisation owns it, the
    /// organisation list them; a layer that cannot be read says why, and does not fail the other.
    fn runners(&self) -> impl Future<Output = Runners> + Send;

    /// How many requests the App may still make, as GitHub counts them; asking is no request that counts.
    fn rate_limit(&self) -> impl Future<Output = Result<RateLimit, Failed>> + Send;

    /// The files of the artifact of this name that the run uploaded; none where it uploaded none so named.
    fn artifact(&self, run: u64, name: &str) -> impl Future<Output = Result<Option<Vec<File>>, Failed>> + Send;

    /// The log of the job of this id, as GitHub keeps it: plain text, each line after the time it was written.
    fn log(&self, job: u64) -> impl Future<Output = Result<String, Failed>> + Send;

    /// Gives the pull request this title and body.
    fn edit(&self, number: u64, title: &str, body: &str) -> impl Future<Output = Result<(), Failed>> + Send;

    /// Makes the draft pull request of this id ready to be reviewed and merged.
    fn ready(&self, node: &str) -> impl Future<Output = Result<(), Failed>> + Send;

    /// Closes the pull request, saying this on it first.
    fn close(&self, number: u64, comment: &str) -> impl Future<Output = Result<(), Failed>> + Send;

    /// Opens the closed pull request again.
    fn reopen(&self, number: u64) -> impl Future<Output = Result<(), Failed>> + Send;
}
