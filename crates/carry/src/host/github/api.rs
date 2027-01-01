//! What the GitHub host asks of GitHub, apart from what `git` pushes and fetches: the pull requests of a branch and
//! their text, the closing of a pull request, and a workflow run by hand with its runs (the latest of
//! them, those created since a time, and one by its number), their jobs, what they uploaded and the log of a job, and
//! the runners the repository's workflows may run on. [`Gh`](super::gh::Gh) asks GitHub with the `gh` command line;
//! the tests ask a fake.

use std::collections::BTreeMap;
use std::future::Future;

use sha2::{Digest, Sha256};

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
    /// How long a job that a runner took and that ended without judging ([`Outcome::Broken`]) held it, in whole seconds,
    /// from its start to its end; none for every other job.
    pub cut_after: Option<u64>,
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
    /// The name of the first step of the job whose conclusion is a failure, as GitHub lists the job's steps; none for a
    /// job that did not fail, and where GitHub lists no step that failed.
    pub failed_step: Option<String>,
    /// How long the job has been listed as not ended after the run it is of was listed as completed, where the host
    /// waited the time the run may take for it and gave the jobs as they stood with this one still pending or queued;
    /// none for every other job.
    pub unsettled: Option<std::time::Duration>,
    /// The steps of the job, in the order GitHub lists them, each as it ended; none where GitHub lists none.
    pub steps: Vec<Step>,
}

/// One step of a job, as far as the host reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Its name, as the workflow gives it, or as GitHub makes it of the command or the action it runs.
    pub name: String,
    /// What became of it, by the words GitHub gives a job: a step has the same statuses and conclusions.
    pub outcome: Outcome,
    /// How long it took, in whole seconds, from its start to its end as GitHub records them; only for a step that ran
    /// to a conclusion of passed or failed, and none where GitHub gives no usable start or end.
    pub took: Option<u64>,
    /// The step's reported start and finish, in UTC seconds since 1970, when both are known.
    pub reported_time: Option<std::ops::RangeInclusive<i64>>,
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
    /// GitHub did not give a usable status, with the unrecognised status if it gave one.
    Unknown(Option<String>),
}

impl Check {
    /// Whether this is the job of the name a file of results or of seconds gives: GitHub lists a job of a workflow another
    /// workflow calls as `<calling job> / <job>`, and such a job's files name it `<job>`.
    pub fn is_job(&self, name: &str) -> bool {
        self.name == name || self.name.rsplit_once(" / ").is_some_and(|(_, own)| own == name)
    }
}

impl Outcome {
    /// Whether a runner took the check: it is under way, or it ran to a verdict. One skipped never ran, and one that
    /// ended without judging, as one cancelled, may have ended before any runner took it.
    pub fn started(&self) -> bool {
        matches!(self, Outcome::Pending | Outcome::Passed | Outcome::Failed(_))
    }

    /// Whether GitHub confirmed that the job ended, even when it gave no verdict.
    pub(super) fn ended(&self) -> bool {
        matches!(
            self,
            Outcome::Skipped | Outcome::Passed | Outcome::Failed(_) | Outcome::Broken(_)
        )
    }
}

/// A run by number, with its particular attempt where one is named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RunAt {
    pub id: u64,
    pub attempt: Option<u64>,
}

impl From<u64> for RunAt {
    fn from(id: u64) -> Self {
        Self { id, attempt: None }
    }
}

/// The answer GitHub gave to a cancellation request.
pub enum CancelReply {
    Accepted,
    Conflict,
    Refused(Failed),
    Limited { failed: Failed, retry: decide::Retry },
    TimedOut(Failed),
}

impl CancelReply {
    /// Gives the answer a declared check needs when it asks GitHub to cancel a run.
    pub(super) fn require(self) -> Result<(), Failed> {
        match self {
            Self::Accepted | Self::Conflict => Ok(()),
            Self::Refused(failed) | Self::Limited { failed, .. } | Self::TimedOut(failed) => Err(failed),
        }
    }
}

/// A run of a workflow, as far as the host reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Its number.
    pub id: u64,
    /// The revision of the workflow's ref, which can differ from the commit passed as an input.
    pub source: Option<String>,
    /// Its name, as the workflow's `run-name` made it.
    pub title: String,
    /// Whether GitHub says it is under way or complete. One it says is queued may still have started: once a job has
    /// run and the next waits for a runner, GitHub says the run is queued again, and only its jobs tell the two apart
    /// ([`Outcome::started`]). A run that has started may have jobs that wait for a runner still (`Outcome::Queued`).
    pub started: bool,
    /// Whether it has completed.
    pub completed: bool,
    /// The conclusion GitHub gives for a completed run, if it gave one.
    pub conclusion: Option<String>,
    /// Where a person sees it.
    pub url: String,
    /// How long it took, in whole seconds, from its start to its last change as GitHub records them (`run_started_at`
    /// and `updated_at`): only for a run that completed and was not cancelled, and none where GitHub gives no usable
    /// times.
    pub took: Option<u64>,
    /// How long it had run when it ended cancelled, in whole seconds, from `run_started_at` to `updated_at`: only for a
    /// run that ended so, and none where GitHub gives no usable times.
    pub cancelled_after: Option<u64>,
    /// When GitHub made it, in milliseconds since 1970, to the second.
    pub created: u64,
    /// Which attempt of the run GitHub says this is (`run_attempt`): 1 for the first, and each rerun of the same run is
    /// the next; none where GitHub gives none.
    pub attempt: Option<u64>,
}

impl Run {
    pub fn cancelled(&self) -> bool {
        self.completed && self.conclusion.as_deref() == Some("cancelled")
    }
}

/// The details available after GitHub accepted a workflow dispatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchReceipt {
    Run(u64),
    NoDetails,
    InvalidDetails,
}

/// The input map the host sends with a workflow dispatch, ordered by key for the recorded digest.
pub struct DispatchInputs<'a> {
    pub map: BTreeMap<&'a str, &'a str>,
    #[cfg(test)]
    pub supplied: &'a [(String, String)],
}

impl<'a> DispatchInputs<'a> {
    pub fn new(inputs: &'a [(String, String)]) -> Self {
        Self {
            map: inputs
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect(),
            #[cfg(test)]
            supplied: inputs,
        }
    }

    pub fn digest(&self) -> Result<String, Failed> {
        let encoded = serde_json::to_vec(&self.map)
            .map_err(|_| Failed::refused("Could not encode the workflow dispatch inputs."))?;
        Ok(format!("sha256:v1:{:x}", Sha256::digest(encoded)))
    }

    /// Compares dispatches with different call values while retaining the name of the correlation field.
    pub(super) fn comparison_digest(mut self, call_input: &str) -> Result<String, Failed> {
        if let Some(value) = self.map.get_mut(call_input) {
            *value = "";
        }
        let encoded = serde_json::to_vec(&(call_input, self.map))
            .map_err(|_| Failed::refused("Could not encode the comparable workflow dispatch inputs."))?;
        Ok(format!("sha256:workflow-inputs:v2:{:x}", Sha256::digest(encoded)))
    }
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
    /// How many pages GitHub was asked for, including an empty page at the end.
    pub pages: usize,
    /// Whether the reader reached the page limit before GitHub returned a short page.
    pub page_limit: bool,
    /// Whether every run created since the time is among them. It is not where GitHub gave the most it gives of such a
    /// list, [`WINDOW`], or the distinct runs read do not account for the total GitHub reported.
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

/// A run that the push of a commit started, with the file of its workflow and the branch it ran on, as far as the host
/// reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pushed {
    /// The workflow's file, as GitHub gives it in `path` of the run, with any `@ref` it ends in taken off:
    /// `.github/workflows/<name>`.
    pub path: String,
    /// The branch the push was to.
    pub branch: String,
    /// The run.
    pub run: Run,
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
    /// The full name of the repository, `owner/name`, which the repository's layer is of and whose owner is the
    /// organisation's name.
    pub named: String,
    /// The runners registered for the repository itself.
    pub repository: Layer,
    /// The runners registered for the organisation that owns the repository; none where its owner is no organisation.
    pub organisation: Option<Layer>,
}

/// A check run of a commit, as GitHub gives it: the result a GitHub App records on the commit's page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckRun {
    /// Its name.
    pub name: String,
    /// The id of the GitHub App that made it, as GitHub records it; none where GitHub gives none.
    pub app: Option<u64>,
    /// Where a person sees it.
    pub url: String,
    /// The long text it holds (`output.text`); empty where it holds none.
    pub text: String,
}

/// A check run the host asks GitHub to record on a commit, with the conclusion `success`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NewCheckRun {
    pub name: String,
    pub commit: String,
    pub title: String,
    pub summary: String,
    pub text: String,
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

/// One downloaded artifact, the files under its root, and which of the artifacts of its name it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub name: String,
    pub files: Vec<File>,
    pub taken: Taken,
}

/// Which artifact of a name was taken: the run's number of it, when GitHub made it, and how many artifacts of the name,
/// expired ones apart, the run held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub id: u64,
    pub created: String,
    pub copies: usize,
}

impl Artifact {
    /// Readers that use only paths within artifacts take the files together, in download order.
    pub(super) fn into_files(artifacts: Vec<Self>) -> Vec<File> {
        artifacts.into_iter().flat_map(|artifact| artifact.files).collect()
    }
}

/// What the GitHub host asks of GitHub, in the repository it is given. An `Err` is GitHub's refusal or failure, in
/// words that say which, of the kind the status of GitHub's answer tells: a fault of GitHub's or its limit on requests
/// passes, any other refusal does not; none where GitHub gave no answer.
pub trait Api: Send + Sync + 'static {
    /// The configured repository as owner/name.
    fn repository(&self) -> &str;

    /// Cache names visible on this branch, newest first.
    fn cache_keys(&self, branch: &str) -> impl Future<Output = Result<Vec<String>, Failed>> + Send;
    /// Recover a lost creation reply only for this App and transfer.
    fn find_build(&self, tag: &str, commit: &str, app: u64)
    -> impl Future<Output = Result<Option<u64>, Failed>> + Send;
    fn uploaded_parts(&self, tag: &str, release: u64) -> impl Future<Output = Result<Vec<String>, Failed>> + Send;
    fn clear_build(&self, tag: &str, release: u64) -> impl Future<Output = Result<(), Failed>> + Send;
    fn draft_build(&self, tag: &str, commit: &str) -> impl Future<Output = Result<u64, Failed>> + Send;
    fn upload_build(&self, tag: &str, part: &std::path::Path) -> impl Future<Output = Result<(), Failed>> + Send;

    /// The pull requests whose head is this branch of the repository, open or not.
    fn pulls(&self, branch: &str) -> impl Future<Output = Result<Vec<Pull>, Failed>> + Send;

    /// Every pull request open in the repository, whatever its branch, each page of GitHub's list read; it is an `Err`
    /// where the repository holds more than [`OPEN_PULLS`] of them, which a list cut short would hide.
    fn open_pulls(&self) -> impl Future<Output = Result<Vec<Pull>, Failed>> + Send;

    fn open_branch_pulls(&self, branch: &str, base: &str) -> impl Future<Output = Result<Vec<Pull>, Failed>> + Send {
        async move {
            Ok(self
                .pulls(branch)
                .await?
                .into_iter()
                .filter(|pull| pull.state == State::Open && pull.base == base && !pull.from_fork)
                .collect())
        }
    }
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

    /// Bounded lists of runs in the nonterminal states. A run can change states between lists.
    fn nonterminal_runs(&self, workflow: &str, branch: &str) -> impl Future<Output = Result<Window, Failed>> + Send;

    /// The run of this number. Given the entity tag of an earlier answer, it is [`One::Unchanged`] where it is as that
    /// answer gave it; given none, it is never that. A run GitHub does not have is a refusal.
    fn one_run(&self, id: RunAt, tag: Option<&str>) -> impl Future<Output = Result<One, Failed>> + Send;

    /// The latest runs of the workflow on the branch, whatever started them, but for those of pull requests. Given the
    /// entity tag of an earlier answer, it is [`Latest::Unchanged`] where they are as that answer gave them; given none,
    /// it is never that.
    fn latest_runs(
        &self,
        workflow: &str,
        branch: &str,
        tag: Option<&str>,
    ) -> impl Future<Output = Result<Latest, Failed>> + Send;

    /// The runs a push of this commit to the branch started, up to a hundred, and whether the list is complete.
    fn commit_runs(
        &self,
        commit: &str,
        branch: &str,
    ) -> impl Future<Output = Result<(Vec<Pushed>, bool), Failed>> + Send;

    /// The state GitHub gives the workflow named by its file name: `active`, `disabled_manually`, `disabled_inactivity`,
    /// `disabled_fork` or `deleted`, as its answer words it.
    fn state(&self, workflow: &str) -> impl Future<Output = Result<String, Failed>> + Send;

    /// Runs the workflow by hand on the branch, with these inputs.
    fn dispatch(
        &self,
        workflow: &str,
        branch: &str,
        inputs: &[(String, String)],
    ) -> impl Future<Output = Result<(), Failed>> + Send {
        async move {
            self.dispatch_request(workflow, branch, DispatchInputs::new(inputs), false)
                .await
                .map(|_| ())
        }
    }

    /// Asks GitHub to include the run ID in the response when the check can keep it.
    fn dispatch_request(
        &self,
        workflow: &str,
        branch: &str,
        inputs: DispatchInputs<'_>,
        return_details: bool,
    ) -> impl Future<Output = Result<DispatchReceipt, Failed>> + Send;

    /// Cancels the run, where it is not complete; one complete already is left as it is.
    fn cancel(&self, run: u64) -> impl Future<Output = Result<CancelReply, Failed>> + Send;

    /// Runs the job of this id again in its own run, once the run is complete: the run goes on as its next attempt,
    /// with the jobs that need that job run again after it, and keeps the results of the jobs that passed. GitHub
    /// refuses a job of a run that is not complete.
    fn rerun_job(&self, job: u64) -> impl Future<Output = Result<(), Failed>> + Send;

    /// The jobs of the run, each as a check. Given the entity tag of an earlier answer, it is [`Jobs::Unchanged`] where
    /// they are as that answer gave them; given none, it is never that.
    fn jobs(&self, run: RunAt, tag: Option<&str>) -> impl Future<Output = Result<Jobs, Failed>> + Send;

    /// The runners the repository's workflows may run on, as the repository and, where an organisation owns it, the
    /// organisation list them; a layer that cannot be read says why, and does not fail the other.
    fn runners(&self) -> impl Future<Output = Runners> + Send;

    /// How many requests the App may still make, as GitHub counts them; asking is no request that counts.
    fn rate_limit(&self) -> impl Future<Output = Result<RateLimit, Failed>> + Send;

    /// The artifacts of this name or named for jobs under it, each with its own files; none where none have files.
    fn artifact(&self, run: u64, name: &str) -> impl Future<Output = Result<Option<Vec<Artifact>>, Failed>> + Send;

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

    /// The check runs of this name on the commit that the GitHub App of this id made, each, whatever became of it
    /// (`filter=all`): a check run of another App, or of another name, is none of them.
    fn check_runs(
        &self,
        commit: &str,
        name: &str,
        app: u64,
    ) -> impl Future<Output = Result<Vec<CheckRun>, Failed>> + Send;

    /// Records a check run on the commit, completed with the conclusion `success`, as the App the host acts as; gives it
    /// as GitHub made it. GitHub refuses it where the App has no write access to checks (403).
    fn create_check_run(&self, made: &NewCheckRun) -> impl Future<Output = Result<CheckRun, Failed>> + Send;
}
