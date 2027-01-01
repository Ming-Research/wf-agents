//! The host of the project's repository: where the head of its main branch is, what the commit a work's merge lands is
//! made with, what gives the verdict on that commit, how it lands, how the agents' tool `run_tests` runs the tests of
//! their work, and what it lets go of once a work has ended. The rest of the acts (a work's branch and worktree, the
//! repository's configuration, a conflict with main, the commit a merge lands) is done in the project's local
//! repository whatever the host, and the installation's settings say which host it is.
//!
//! - [`Local`]: the local repository is the host: its own main branch, the project's check command, and main moved on to
//!   the commit the check passed, in its checkout; an agent's check runs the command on a checkout of the commit it
//!   names, or else of the last commit of its work's branch.
//! - [`GitHub`]: the repository on GitHub is the host: its main branch, the full workflows the engine runs by hand on
//!   the commit the work's merge lands, which it pushes to a branch of its own for the check, and the push of that
//!   commit to main. An agent's `run_tests` runs named tests and checks on the commit it names or the last commit
//!   of its branch. The engine pushes it to the direct machine where set up, otherwise to GitHub for the fast workflow.
//! - `fake`: a host for the tests, which gives what it is told to.
//!
//! Each operation can be asked again after the engine starts again. A direct command may get the same call twice.

mod continuing;
pub mod github;
mod local;
pub(crate) mod output;
pub(crate) mod prefix;

#[cfg(test)]
#[path = "host/tests/fake.rs"]
pub(crate) mod fake;

#[cfg(test)]
#[path = "host/tests/lots.rs"]
mod lots;

use std::future::Future;
use std::sync::Arc;

use decide::run::Failure;
use decide::{HaltId, Hindrance, Obstacle, Retry, RunId};
use futures_util::stream::FuturesUnordered;
use futures_util::{FutureExt, StreamExt};
use service::{OpenPull, PullMerged};
use store::{Continues, ItemNumber, WorkNumber};

use tokio::sync::{Mutex, watch};

use crate::commit_lines::Whose;
use crate::git::Place;
use crate::held::Stop;
use crate::programs::Git;

pub use github::GitHub;
pub use local::Local;

/// Report an effect that could not finish after its work went on.
pub type Observe = Box<dyn Fn(WorkNumber, String, String) -> tokio::sync::oneshot::Receiver<()> + Send + Sync>;

/// The work's branch, as a host is given it: with the work, the number of its item, which the commits the host makes
/// name, the name of its merge and what the work says of itself, which a host may show where it shows the branch and
/// says under the title of the merge. A host is given nothing else of the work's item.
#[derive(Clone, Copy, Debug)]
pub struct Branch<'a> {
    pub work: WorkNumber,
    /// The item the work is done for, which its commits name beside the work.
    pub item: ItemNumber,
    /// The name of the work's merge, which its pull request and the commit its merge makes take
    /// ([`crate::acts::name`]).
    pub title: &'a str,
    /// What the work wrote of itself where the flow's check names it, in the flow's order, which the pull request's body
    /// and the message under the merge's title say; empty where it names nothing or nothing is written yet.
    pub about: &'a str,
    pub place: &'a Place,
    /// What the work's item continues, where it continues something: the host closes the pull request that was open
    /// on it, once the work's own is open, saying the address of its own (`superseded` of `agents/pull_request.toml`).
    pub continues: Option<&'a Continues>,
    /// Whether the work is its project's batch item, whose checks alone a machine reached over ssh answers.
    pub batch: bool,
}

impl Branch<'_> {
    /// The item and the work the commits of the branch name.
    pub fn whose(&self) -> Whose {
        Whose {
            item: self.item,
            work: self.work,
        }
    }
}

/// What asks a host to run the project's checks, as the work's records name it: a call of `run_tests`, or a round of
/// the check before the merge. Given again after the engine started again it is the same, and a host that runs the
/// checks elsewhere finds by it what it began for it there rather than beginning it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asking {
    /// A call of `run_tests`.
    Call(HaltId),
    /// A round of the run of the check, by its run and which round of it it is, the first being one.
    Round(RunId, usize),
}

impl Asking {
    /// Its name among what the work asks: `call/<call>`, or `run/<run>/round/<round>`.
    pub fn name(&self) -> String {
        match self {
            Asking::Call(call) => format!("call/{}", call.0),
            Asking::Round(run, round) => format!("run/{}/round/{round}", run.0),
        }
    }

    /// What names the runs it asks the host for, so that the host finds them again: `call/<call>`, or `run/<run>`. A run
    /// of the check asks once on a commit however many rounds it takes, so each round of it gives the host this same name,
    /// and a round tried again finds the runs the round before it asked for.
    pub fn call_name(&self) -> String {
        match self {
            Asking::Call(call) => format!("call/{}", call.0),
            Asking::Round(run, _) => format!("run/{}", run.0),
        }
    }
}

/// Which kind of run of a full workflow a dispatch is for, sent in the input `ci.full.kind_input` names, so that the
/// workflow can tell its runs apart: a formal check, a run on a work waiting for its turn, or a run started before a
/// lot's turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunKind {
    /// A formal check: a round of the check before a merge, a reading of main, or a search step of a failed lot.
    Check,
    /// A full workflow run on a work waiting for its turn, before its lot's turn.
    Precheck,
    /// A full workflow run started for the lot after the one that has the turn, before its turn.
    Ahead,
}

impl RunKind {
    /// The value the input takes: `check`, `precheck` or `ahead`.
    pub fn wire(self) -> &'static str {
        match self {
            RunKind::Check => "check",
            RunKind::Precheck => "precheck",
            RunKind::Ahead => "ahead",
        }
    }
}

/// Why the host did not do what it was asked, with the kind of its cause where the host's answer, or what the host
/// found, tells it: a fault of the host that passes by itself, a hindrance that only keeps it from doing what it was
/// asked for now ([`Failure::Held`]), or a refusal no wait mends. Where nothing tells it, as where a command gave no
/// answer, the act's words are read for the network's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub why: String,
    pub kind: Option<Failure>,
    pub(crate) http: Option<HttpFailure>,
    /// Where the failure only keeps the host from doing what it was asked for now ([`Failure::Held`]), what keeps it
    /// and when it may be asked again where the host says: a call that asks for it is held, and asked again, instead of
    /// being answered with the failure, and a round of an act is waited out.
    pub hindrance: Option<Hindrance>,
    /// The time limit at which the engine stopped what failed, where it did.
    pub stopped_after: Option<std::time::Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HttpFailure {
    pub status: u16,
    pub request: HttpRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HttpRequest {
    Read,
    CreateCheckRun,
    Other,
}

impl From<&str> for HttpRequest {
    fn from(method: &str) -> Self {
        if method == "GET" { Self::Read } else { Self::Other }
    }
}

impl Failed {
    /// A failure that passes by itself: what failed is tried again after a wait.
    pub fn passing(why: impl Into<String>) -> Failed {
        Failed {
            why: why.into(),
            kind: Some(Failure::Passing),
            http: None,
            hindrance: None,
            stopped_after: None,
        }
    }

    /// A failure that passes by itself and only keeps the host from doing what it was asked for now: a call that asked
    /// for it is held, and a round of an act is waited out, each asked for again after a wait, counted as no failure.
    pub fn held(why: impl Into<String>, obstacle: Obstacle, retry: Option<Retry>) -> Failed {
        Failed {
            why: why.into(),
            kind: Some(Failure::Held),
            http: None,
            hindrance: Some(Hindrance { obstacle, retry }),
            stopped_after: None,
        }
    }

    /// A refusal that no wait mends, as a person's doing or what the configuration says: the work waits, with why, for
    /// the owner.
    pub fn refused(why: impl Into<String>) -> Failed {
        Failed {
            why: why.into(),
            kind: Some(Failure::Other),
            http: None,
            hindrance: None,
            stopped_after: None,
        }
    }

    pub(crate) fn with_http(mut self, status: u16, request: impl Into<HttpRequest>) -> Self {
        self.http = Some(HttpFailure {
            status,
            request: request.into(),
        });
        self
    }

    /// A read of a resource whose existence the caller has established can fail briefly with a 404.
    pub(crate) fn retry_known_read(mut self, known: bool) -> Self {
        if known && self.kind == Some(Failure::Other) && self.is_missing_read() {
            self.kind = Some(Failure::Passing);
        }
        self
    }

    fn is_missing_read(&self) -> bool {
        self.http
            == Some(HttpFailure {
                status: 404,
                request: HttpRequest::Read,
            })
    }

    pub(crate) fn is_known_read_retry(&self) -> bool {
        self.kind == Some(Failure::Passing) && self.is_missing_read()
    }

    /// The same failure, of the same kind, in the words these make of its own.
    pub fn said(self, words: impl FnOnce(String) -> String) -> Failed {
        Failed {
            why: words(self.why),
            ..self
        }
    }
}

impl From<String> for Failed {
    fn from(why: String) -> Self {
        Failed {
            why,
            kind: None,
            http: None,
            hindrance: None,
            stopped_after: None,
        }
    }
}

impl From<&str> for Failed {
    fn from(why: &str) -> Self {
        why.to_string().into()
    }
}

impl From<Failed> for String {
    fn from(failed: Failed) -> Self {
        failed.why
    }
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

/// What a host says of the commit a merge of the work lands, which the check makes before it is judged: the words it
/// is made with, its title on the first line, and whether the work's head is its second parent, beside main's head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landing {
    pub message: String,
    pub merges: bool,
}

/// Why a work's branch was not merged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotMerged {
    /// Main's head is not the first parent of the commit the check passed, `checked`, and does not hold it: main moved
    /// to this head since the check made it, or it is no commit made to be landed. Landed, it would put on main what
    /// nothing checked. The check is to be taken again on main's new head.
    Moved { main: String, checked: String },
    /// Anything else, as git or the host said it.
    Failed(Failed),
}

impl NotMerged {
    /// Not merged for a refusal no wait mends ([`Failed::refused`]).
    pub fn refused(why: String) -> NotMerged {
        NotMerged::Failed(Failed::refused(why))
    }
}

impl From<String> for NotMerged {
    fn from(why: String) -> Self {
        NotMerged::Failed(why.into())
    }
}

impl From<Failed> for NotMerged {
    fn from(failed: Failed) -> Self {
        NotMerged::Failed(failed)
    }
}

/// A work's merge in a lot, made ready to land with the others ([`Host::ready`]): what the one push of the lot pushes
/// for it, and what its round settles once the push has answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// The commit the check made and passed, which lands.
    pub checked: String,
    /// The work's head, which the check judged merged in it.
    pub head: String,
    /// The reference of the work's branch.
    pub reference: String,
    /// The work's pull request, by its number and address, where the host merges through one.
    pub pull: Option<(u64, String)>,
}

/// What the one push that lands a lot answered ([`Host::land`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pushed {
    /// It took every reference: the lot landed.
    Landed,
    /// It refused, in these words, and took no reference: the push is atomic.
    Refused(String),
}

/// What a work's merge in a lot found as it was made ready ([`Host::ready`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readied {
    /// It is ready to land with the others.
    Ready(Ready),
    /// Main holds the work's merge already, as one whose push landed before the engine stopped: this commit.
    Landed(String),
}

/// How a work that has ended came out, as [`Host::end`] lets go of what the host holds for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Nothing of it merged through the host's pull request.
    Unmerged,
    /// It merged through the host's pull request: the commit its merge landed on main, where the work keeps one.
    Merged(Option<String>),
    /// It ended as merged and was never checked through a pull request, as a work that only delivers or concludes: the
    /// host holds no pull request and no branch of it.
    NoPull,
}

/// What a host found of a commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    /// What failed, in words the work's implementing agent can act on; none where everything passed, or where what
    /// failed fails on the head of main as well ([`Verdict::held`]).
    pub failed: Option<String>,
    /// What failed on the commit and fails on the head of main it was checked against as well, in words: the commit
    /// neither passes nor fails by its own change, and waits for main to pass it. None where nothing does.
    pub held: Option<String>,
    /// The tests, checks and workflows that failed or are held, by name, where the host names them. A batch gives its
    /// mender these.
    pub names: Vec<String>,
    /// What judged the commit, as words that follow "checked by", where the host says it; with none, the check is told
    /// by what it was checked against alone.
    pub by: Option<String>,
    /// What the host says of the checks beside the verdict, each in words and with no judgment of its own: a check run
    /// more than once on the commit, with each run's result; and the jobs of the runs that are not said as what failed,
    /// each with how it ended and its wall time.
    pub notes: Vec<String>,
    /// What the host found beyond the work, each a text worth an item of its own: a test that failed on the commit and
    /// passed when it was run on it again.
    pub observations: Vec<String>,
    /// What the host found of the budgets the project gives the steps of its commands: none where it found nothing.
    pub budgets: Budgets,
    /// The part of the check that failed the commit by its own change, which a search of a lot judges alone on the
    /// commits before it ([`lot_verdict`]); none where the commit passed or is held.
    pub part: Option<Part>,
    /// How long each full workflow the verdict was judged by took, in milliseconds from its first job created to its
    /// last job ended, by the workflow's file; none for a workflow no run of which says it.
    pub took: std::collections::BTreeMap<String, u64>,
    /// How long a run of each full workflow with no time in `took` had run on the commit, in milliseconds, the longest of
    /// them, those cancelled included; none for a workflow no run of which is listed.
    pub ran_at_least: std::collections::BTreeMap<String, u64>,
}

/// What the verdict on a lot whose last commit failed says to the judging of the works before the first that fails
/// ([`Host::complete`]).
#[derive(Clone, Copy, Debug)]
pub struct Found<'a> {
    /// The verdict on the lot's last commit.
    pub last: &'a Verdict,
    /// The verdict of the search on the commit of the work before the first that fails, which passed.
    pub before: &'a Verdict,
    /// The work and the asking the search's runs were asked for by.
    pub searched: (WorkNumber, Asking),
}

/// [`Host::complete`] of a host whose whole check is the check command, which each step of the search ran whole: the
/// step's verdict is the one asked for.
pub(crate) fn completed_by_the_step(found: Found<'_>) -> Completion {
    match found.last.part {
        None | Some(Part::Whole) => Completion::Judged(Box::new(found.before.clone())),
        Some(_) => Completion::Unrun,
    }
}

/// What came of judging the works before the first that fails ([`Host::complete`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Completion {
    /// The whole check's verdict on their last commit.
    Judged(Box<Verdict>),
    /// Their last commit was not judged by the whole check, as where that would take as long as checking them again.
    Unrun,
    /// The host was told to stop.
    Stopped,
}

/// What a host found of the budgets the project gives the steps its commands took, each as a line in the words of the
/// check. Neither fails or holds a commit: the check hands them in, with the lot's works where the run judged more than
/// one, as observations of the last work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Budgets {
    /// Each step that took longer than its budget.
    pub over: Vec<String>,
    /// Each budget that no step of a run that came whole matches.
    pub unmatched: Vec<String>,
}

/// What of the check a verdict judges ([`Host::judge`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// The whole check: on GitHub the full workflows, beside the checks the project runs first; on the local host the
    /// check command.
    Whole,
    /// Tests and checks the fast workflow runs by name, each of which failed a commit by its own change: the tests that
    /// failed, the checks that failed, and the tests new to the project that took longer than the limit for one test.
    Named {
        tests: Vec<String>,
        checks: Vec<String>,
        new_tests: Vec<NewTest>,
    },
    /// Full workflows that failed a commit by its own change: each that failed it, but one that failed only by a job
    /// nothing of its own explains and fails on main's head as well.
    Workflows(Vec<String>),
    /// The workflows the project runs on a waiting work (`ci.full.precheck`), judged as the whole check of a lot of one judges them: run
    /// again where their rules say, and compared with main's head; with no checks run first. Their runs are kept as the
    /// runs of no check, so that they read neither as main nor as what the check before the merge judged.
    BeforeTurn,
}

/// A test new to the project that took longer than the project's limit for one test on a lot's last commit: its unit and
/// name, its times there in milliseconds, and the limit. A search finds the first commit of the lot that has it, as the one
/// whose work added it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTest {
    pub unit: String,
    pub name: String,
    pub millis: Vec<u64>,
    pub limit: u64,
}

/// The whole check, as [`Host::verdict`] asks for it.
static WHOLE: Part = Part::Whole;

/// A workflow's run started before the turn of the works it is of: the workflow's file and the value in the run's name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EarlyRun {
    pub(crate) workflow: String,
    pub(crate) call: String,
}

/// What a host started of the workflows a project runs ahead: the runs it asked for, among them one whose request got
/// no answer, which may be going on, and why each start that failed did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EarlyStart {
    pub runs: Vec<EarlyRun>,
    pub failed: Vec<String>,
}

/// What a host did of asking for runs on a lot's earlier commits: whether it began to push those commits to the
/// branches of the search's steps, which are to be deleted where no search judges them, and why each thing that could
/// not be started did not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EarlierStart {
    pub pushed: bool,
    pub failed: Vec<String>,
}

/// The runs started early and what they are of: the tree the lot that had the turn would leave on main, and the works
/// after it, each with the head its branch had, in the order their commits were made on that tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Early {
    pub(crate) base: String,
    pub(crate) works: Vec<(WorkNumber, String)>,
    pub(crate) runs: Vec<EarlyRun>,
}

/// One work of a check, with the branch tip used to make its synthetic commit.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct LotEntry {
    pub(crate) work: u64,
    pub(crate) item: u64,
    pub(crate) head: String,
    pub(crate) commit: String,
}

impl LotEntry {
    pub(crate) fn new(branch: &Branch<'_>, head: String, commit: String) -> Self {
        Self {
            work: branch.work.0,
            item: branch.item.0,
            head,
            commit,
        }
    }
}

/// The ordered works through the commit being judged. The first stands on base, each later one on the commit before it.
#[derive(Clone, Copy, Debug)]
pub struct Manifest<'a> {
    base: &'a str,
    works: &'a [LotEntry],
    tail: &'a str,
    // Batch checks keep the host's record for publication after reservation.
    pub(crate) publication: Option<&'a std::sync::OnceLock<String>>,
}

impl<'a> Manifest<'a> {
    pub(crate) fn new(base: &'a str, works: &'a [LotEntry]) -> Result<Self, Failed> {
        let Some(last) = works.last() else {
            return Err(Failed::refused("a lot of no commit has nothing to judge"));
        };
        Ok(Self {
            base,
            works,
            tail: &last.commit,
            publication: None,
        })
    }

    pub fn tail(self) -> &'a str {
        self.tail
    }
}

/// What a host found of the commits of a lot, each made on the one before it in the lot's order, the first on main
/// ([`lot_verdict`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LotVerdict {
    /// The verdict on the lot's last commit, the one judged in full; or, where a commit before it was judged held, the
    /// verdict on that commit, which holds the lot.
    pub last: Verdict,
    /// Where the last commit failed by the lot's own change: the place in the lot of the first commit that fails, the
    /// first being 0, with the verdict on it. None where the last passed or is held.
    pub red: Option<(usize, Verdict)>,
    /// How many commits before the last were judged to find the first that fails.
    pub steps: u32,
    /// Where the first commit that fails is not the first of the lot: the search's verdict on the commit before it,
    /// which passed.
    pub before: Option<Verdict>,
}

/// The search for the first of a lot's commits that fails, knowing that the last fails, among the commits before the
/// last: each round of it judges one of those it may still be among, or all of them ([`Search::next`]). As each commit
/// holds the change of the one before it, the commits after the first that fails all fail; where the judgments say
/// otherwise, as one a flaky test fails or one whose fault a later commit mends, a commit that passes clears those before
/// it. No commit is judged twice, and the last never.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Search {
    /// The first place the first commit that fails may be at.
    from: usize,
    /// The last place it may be at, a commit known to fail.
    to: usize,
    steps: u32,
}

/// What a commit of a lot before its last came to when it was judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Came {
    Passed,
    Failed,
    Held,
}

impl Search {
    /// The search over a lot of `n` commits, the last of which fails.
    pub(crate) fn of(n: usize) -> Search {
        Search {
            from: 0,
            to: n.saturating_sub(1),
            steps: 0,
        }
    }

    /// The places of the commits to judge next: every one the first that fails may be at where they are judged
    /// `together`, so that one round finds it, and else the one in their middle, so that it is found in as many rounds as
    /// the number of commits halves to one, rounded up. None once it is found.
    pub(crate) fn next(&self, together: bool) -> Vec<usize> {
        if self.from >= self.to {
            Vec::new()
        } else if together {
            (self.from..self.to).collect()
        } else {
            vec![self.from + (self.to - self.from) / 2]
        }
    }

    /// The commits [`Search::next`] gave were judged, each given with its place, in order. The place of the held commit
    /// that holds the lot, if one does: the first held after the last commit that passes and before the first that fails
    /// after that.
    pub(crate) fn judged(&mut self, came: &[(usize, Came)]) -> Option<usize> {
        // default: no more commits are judged than a lot holds, far fewer than 32 bits count.
        self.steps = (self.steps).saturating_add(u32::try_from(came.len()).unwrap_or(u32::MAX));
        for &(at, came) in came {
            if came == Came::Passed {
                self.from = self.from.max(at + 1);
            }
        }
        let first = |wanted| {
            (came.iter())
                .find(|(at, came)| *at >= self.from && *came == wanted)
                .map(|(at, _)| *at)
        };
        if let Some(failed) = first(Came::Failed) {
            self.to = failed;
        }
        first(Came::Held).filter(|held| *held < self.to)
    }

    /// Whether the judgments of a round that have arrived, `came`, each given with its place, in order, settle what the
    /// round is for: the commits the first that fails may still be among are all judged, or, where one of them is held,
    /// those before it are.
    pub(crate) fn settled(&self, came: &[(usize, Came)]) -> bool {
        self.needed(came).all(|at| came.iter().any(|&(judged, _)| judged == at))
    }

    /// The places whose verdicts can still affect the search after the judgments already read.
    fn needed(&self, came: &[(usize, Came)]) -> std::ops::Range<usize> {
        let mut search = *self;
        // default: with no held verdict, only places before the known failure can change the outcome.
        let end = search.judged(came).unwrap_or(search.to);
        search.from..end
    }

    /// The place of the first commit that fails, as the search stands.
    pub(crate) fn found(&self) -> usize {
        self.to
    }

    /// More commits were judged, after the search was settled without them.
    pub(crate) fn judged_late(&mut self, more: u32) {
        self.steps = (self.steps).saturating_add(more);
    }

    /// How many commits were judged.
    pub(crate) fn steps(&self) -> u32 {
        self.steps
    }
}

/// The verdict on the commits of a lot, in its order, each made on the one before it, the first on the head of main
/// `main`: the host's verdict on the last, the one a merge of the lot lands, judged whole; and, where it fails by the
/// lot's own change, the host's verdict on the commits before it until the first that fails is found ([`Search`]): all of
/// them at the same time where the host judges so ([`Host::judges_together`]), and else one at a time, by halving. Of
/// judgments that go on together, the search goes on as soon as those that have arrived settle it ([`Search::settled`]),
/// telling the others to stop and waiting for them to end; a failure of the host fails the round only where the search
/// cannot be settled without the judgment that failed. Each
/// commit before the last is judged on the part of the check that failed the last ([`Verdict::part`]): only what failed
/// there is run again, the host judging the whole check where that part cannot be judged on the commit. Each is judged as
/// the work whose branch is `branch` asks, the lot's last, by the same `asking`, so that every run a search asks for is
/// that work's and is found again by a round tried again; a commit judged held can hold the lot. None where the host was
/// told to stop.
pub(crate) async fn lot_verdict(
    host: &impl Host,
    branch: &Branch<'_>,
    works: &[LotEntry],
    main: &str,
    (asking, repository): (Asking, &Mutex<()>),
    stop: &mut Stop,
) -> Result<Option<LotVerdict>, Failed> {
    let manifest = Manifest::new(main, works)?;
    let settings = host.check_settings();
    let earlier = (1..works.len())
        .map(|end| Manifest::new(main, &works[..end]))
        .collect::<Result<Vec<_>, Failed>>()?;
    // The runs asked for on the earlier commits go out while the last commit is judged, and no more once it has been.
    let (judged_last, told) = watch::channel(false);
    let beside = stop.beside(told);
    // Both futures are written where they are joined, and the second boxed: named first, each would be held twice, and
    // a round's future is large for the stack it is polled on.
    let (last, started) = tokio::join!(
        async {
            let last = host
                .verdict(branch, manifest, &settings, asking, repository, stop)
                .await;
            if let Some(prefixes) = stop.prefixes() {
                prefixes.close();
            }
            judged_last.send_replace(true);
            last
        },
        Box::pin(host.run_earlier(branch, &earlier, &settings, asking, &beside)),
    );
    // A dispatch can reply after the tail's verdict and after the round was told to stop. Those runs still belong
    // to the stopped check, even if GitHub has not listed them yet.
    stop.take_ran(&beside);
    if stop.was_told() {
        return Ok(None);
    }
    let mut last = match last {
        Ok(Some(last)) => last,
        none => return none.map(|_| None),
    };
    // A step of the search asks for the runs of the workflows that failed the last commit, where only those did.
    let red = match (&last.failed, &last.part) {
        (Some(_), Some(Part::Workflows(red))) => red.clone(),
        _ => Vec::new(),
    };
    let (wanted, unwanted): (Vec<_>, Vec<_>) = (beside.ran().into_iter()).partition(|run| red.contains(&run.workflow));
    cancel_earlier(host, branch, &unwanted, stop, last.failed.is_some()).await;
    if stop.was_told() {
        return Ok(None);
    }
    if last.failed.is_none() && started.pushed {
        // No search judges these commits, so nothing else deletes the branches they were pushed to.
        for place in 0..earlier.len() {
            if !stop
                .prefixes()
                .is_some_and(|prefixes| prefixes.reserved_branch(place).is_some())
            {
                host.let_go(branch, place, asking, &Stop::never()).await;
            }
        }
    }
    last.notes.extend(started.failed);
    // What is judged after the lot's last commit, each step of the search, waits for no early run.
    stop.set_follows(Vec::new());
    if last.failed.is_some() {
        stop.note_failed_whole();
    }
    if last.failed.is_none() {
        return Ok((!stop.was_told()).then_some(LotVerdict {
            last,
            red: None,
            steps: 0,
            before: None,
        }));
    }
    // default: a host that names no part of what failed is judged whole on the commits before, which runs everything that
    // could have failed.
    let part = last.part.clone().unwrap_or(Part::Whole);
    let mut search = Search::of(works.len());
    let mut failing = std::collections::BTreeMap::from([(works.len() - 1, last.clone())]);
    let mut passing = std::collections::BTreeMap::new();
    loop {
        let places = search.next(host.judges_together());
        if places.is_empty() {
            break;
        }
        let prefixes = (places.iter())
            .map(|&at| Ok((at, Manifest::new(main, &works[..=at])?)))
            .collect::<Result<Vec<_>, Failed>>()?;
        let round = stop.round_told();
        // Judgments that go on together each have a stop of their own ([`Stop::probe`]); one alone is judged by this one.
        let (settle, settled) = watch::channel(false);
        let (retry_search, retrying_search) = watch::channel(false);
        let mut probes: Vec<Stop> = if places.len() > 1 {
            places
                .iter()
                .map(|&at| stop.probe(at, settled.clone()).retry_search_on(retrying_search.clone()))
                .collect()
        } else {
            Vec::new()
        };
        let stops: Vec<&mut Stop> = if probes.is_empty() {
            vec![&mut *stop]
        } else {
            probes.iter_mut().collect()
        };
        let (part, settings) = (&part, &settings);
        let mut judgments: FuturesUnordered<_> = (prefixes.into_iter().zip(stops))
            .map(|((at, prefix), stop)| async move {
                let judged = host
                    .judge(branch, prefix, settings, part, asking, repository, stop)
                    .await;
                if stop.search_settled() {
                    stop.say_no_more();
                }
                (at, judged)
            })
            .collect();
        // The places of the steps that ended with a failure of the host, which may have left runs going on.
        let mut failed_at = Vec::new();
        // The verdicts that arrived before the search was settled, by place, each with what it came to.
        let mut arrived = std::collections::BTreeMap::new();
        let mut failures = std::collections::BTreeMap::new();
        let mut retry = None;
        let (mut stopped, mut late) = (false, 0);
        // Every judgment is waited for, one the search has no need of too, so that what it leaves behind is let go.
        while let Some(one) = judgments.next().await {
            // Every judgment that has arrived is read before it is asked whether they settle the search.
            let more = std::iter::from_fn(|| judgments.next().now_or_never().flatten());
            let batch: Vec<_> = std::iter::once(one).chain(more).collect();
            if *settle.borrow() {
                for (at, judged) in batch {
                    match judged {
                        // default: no more commits are judged than a lot holds, far fewer than 32 bits count.
                        Ok(Some(_)) => late += 1,
                        Ok(None) => {}
                        Err(why) => {
                            failed_at.push(at);
                            engine_log::say!("a step of a lot's search that it had no need of failed: {why}");
                        }
                    }
                }
                continue;
            }
            for (at, judged) in batch {
                match judged {
                    Ok(Some(judged)) => {
                        let came = if judged.failed.is_some() {
                            Came::Failed
                        } else if judged.held.is_some() {
                            Came::Held
                        } else {
                            Came::Passed
                        };
                        arrived.insert(at, (came, judged));
                    }
                    Ok(None) => stopped = true,
                    Err(why) => {
                        failed_at.push(at);
                        failures.insert(at, why);
                    }
                }
            }
            let so_far: Vec<(usize, Came)> = arrived.iter().map(|(&at, &(came, _))| (at, came)).collect();
            // A round told to stop settles no search, so that no step is told it is not needed: what the steps asked for
            // is left for the round given again to read.
            if retry.is_none() && !*round.borrow() {
                let needed = search.needed(&so_far);
                if !stopped && search.settled(&so_far) {
                    settle.send_replace(true);
                } else if let Some(failed) = failures.iter().find_map(|(&at, failed)| {
                    (failed.is_known_read_retry() && needed.contains(&at)).then(|| failed.clone())
                }) {
                    // The available verdicts still need the blocked step. End sibling waits, leaving their runs for
                    // the next round. Settling the search instead would cancel those runs.
                    retry = Some(failed);
                    retry_search.send_replace(true);
                }
            }
        }
        drop(judgments);
        // What the steps asked for is the round's: one told to stop for a new list of its lot cancels them all.
        if *round.borrow() || retry.is_some() {
            for probe in &probes {
                stop.take_ran(probe);
            }
        }
        if let Some(retry) = retry {
            return Err(retry);
        }
        if *settle.borrow() {
            // What a step that ended with a failure left is read by nothing, as what a step told to stop left.
            for (&at, probe) in places.iter().zip(&probes) {
                if failed_at.contains(&at) {
                    host.let_go(branch, at, asking, probe).await;
                }
            }
            for why in failures.into_values() {
                engine_log::say!("a step of a lot's search that it had no need of failed: {why}");
            }
        } else if let Some((_, why)) = failures.pop_first() {
            return Err(why);
        } else if stopped {
            return Ok(None);
        }
        let mut came = Vec::new();
        let mut held = std::collections::BTreeMap::new();
        for (at, (came_to, judged)) in arrived {
            came.push((at, came_to));
            match came_to {
                Came::Failed => failing.insert(at, judged),
                Came::Held => held.insert(at, judged),
                Came::Passed => passing.insert(at, judged),
            };
        }
        search.judged_late(late);
        if let Some(judged) = search.judged(&came).and_then(|at| held.remove(&at)) {
            cancel_earlier(host, branch, &wanted, stop, false).await;
            return Ok((!stop.was_told()).then_some(LotVerdict {
                last: judged,
                red: None,
                steps: search.steps(),
                before: None,
            }));
        }
    }
    // A step the search stopped before it found its run leaves that run to be cancelled here.
    cancel_earlier(host, branch, &wanted, stop, false).await;
    let at = search.found();
    // default: the place found is the last, or one judged failing, each of which `failing` holds.
    let red = failing.remove(&at).unwrap_or_default();
    Ok((!stop.was_told()).then_some(LotVerdict {
        last,
        red: Some((at, red)),
        steps: search.steps(),
        before: at.checked_sub(1).and_then(|before| passing.remove(&before)),
    }))
}

/// Cancels listed runs of a lot's earlier commits without waiting for their jobs to end. Before searching a failed
/// lot, let the next lookup start while the previous cancellation is awaiting its reply.
async fn cancel_earlier(host: &impl Host, branch: &Branch<'_>, runs: &[EarlyRun], stop: &Stop, before_search: bool) {
    if runs.is_empty() {
        return;
    }
    let failed = if before_search && runs.len() > 1 {
        let cancellations = runs
            .iter()
            .map(|run| host.cancel_ahead(std::slice::from_ref(run), false, stop));
        futures_util::future::join_all(cancellations)
            .await
            .into_iter()
            .find_map(Result::err)
    } else {
        host.cancel_ahead(runs, false, stop).await.err()
    };
    if let Some(why) = failed {
        engine_log::say!(
            "a run on an earlier commit of {}'s lot was not cancelled: {}",
            branch.work,
            why.why
        );
    }
}

/// Cancels the workflows the stop tracked. Look once for those GitHub already listed, before waiting for late ones.
pub(crate) async fn cancel_tracked(host: &impl Host, stop: &Stop) -> Result<(), Failed> {
    let live = stop.ran();
    let (awaited, listed): (Vec<_>, Vec<_>) = live.iter().cloned().partition(|run| stop.awaits_listing(run));
    let seen = live.into_iter().collect();
    let mut failed = None;
    let cleanup = stop.cleanup();
    for (mut page, just_asked) in [(listed, false), (awaited, true)] {
        let mut after = decide::Seq(0);
        loop {
            for chunk in page.chunks(32) {
                let runs: Vec<_> = chunk.iter().filter(|run| stop.needs_cleanup(run)).cloned().collect();
                if !runs.is_empty()
                    && let Err(why) = host.cancel_ahead(&runs, just_asked, &cleanup).await
                {
                    failed.get_or_insert(why);
                }
            }
            let Some(next) = stop.restore_cleanup_page(just_asked, &mut after, 32, &seen) else {
                break;
            };
            page = next;
        }
    }
    // default: no failed cancellation request means every request was accepted or unnecessary.
    failed.map_or(Ok(()), Err)
}

/// Where the project's repository is hosted. A failure of the host itself (it cannot be reached, it refuses, it does
/// not answer in time) is an `Err` with its reason, which fails the act's round: it says nothing of the work's code.
pub trait Host: Send + Sync + 'static {
    /// A view of the host's settings shared by the tail and every search step of a lot.
    type CheckSettings: Send + Sync;

    fn check_settings(&self) -> Self::CheckSettings;

    /// Whether the host can reread workflow runs from a preceding formal check.
    fn recovers_check_dispatches(&self) -> bool {
        false
    }

    /// The head of the main branch, brought into the local repository where it is kept elsewhere: what a work starts
    /// from and is checked against.
    fn main(&self) -> impl Future<Output = Result<String, String>> + Send;

    /// What the commit a merge of the work lands is made with ([`Landing`]), the work's head being `head` and main's
    /// `main`, as the round of the check that asks finds them: the check makes that commit, outside the work's branch,
    /// and asks for its verdict. A host whose merge goes through a pull request makes sure the work's has it first, as
    /// the merge's words name it, and tells the `stop` of it.
    fn landing(
        &self,
        branch: &Branch<'_>,
        main: &str,
        head: &str,
        stop: &mut Stop,
    ) -> impl Future<Output = Result<Landing, Failed>> + Send;

    /// The verdict on the last commit in `manifest`, the one a merge would land ([`Host::landing`]). The manifest starts
    /// at main's head as the check found it. The host judges the `part` of the check named: the
    /// whole check, or only what failed another commit of its lot, the host judging the whole check where that part
    /// cannot be judged on this commit; none where it was told to stop. The work's branch is not changed. A failure
    /// fails it, whatever else passes, but where the host runs tests by name and only tests failed: those are run on the
    /// commit again, a test that passes there no longer failing it and being observed, and what fails again is run on
    /// the manifest's base, a commit whose every such test fails there too being held ([`Verdict::held`]); and where a full workflow
    /// failed only by a job nothing of its own explains, it is run on the base as well, a commit each of whose such
    /// workflows fails there, and nothing else, being held. A verdict that failed says the part that failed it
    /// ([`Verdict::part`]). Checks that could not be run fail the round, with the kind of the cause where the host tells
    /// it ([`Failed`]). `repository` is the lock the acts hold while they work in the project's repository: a host whose
    /// verdict works there holds it for that work alone, never while it waits for the verdict.
    #[allow(clippy::too_many_arguments)]
    fn judge(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        part: &Part,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> impl Future<Output = Result<Option<Verdict>, Failed>> + Send;

    /// Lets go of what the step of a lot's search on the commit at `place` left behind, the search having its answer
    /// without it and the step having ended with a failure: the runs it asked for, told by its `stop`, and what holds its
    /// commit. A step the search stops lets go of its own. Nothing to do for a host that leaves nothing behind.
    fn let_go(&self, branch: &Branch<'_>, place: usize, asking: Asking, stop: &Stop)
    -> impl Future<Output = ()> + Send;

    /// The whole check's verdict on the last commit of `manifest`, the works of a failed lot before the first that
    /// fails, which `branch`, the last of them, asks for by `asking`: where it passes, they land without being checked
    /// again. A host that judged the whole check on each step of the search has that verdict already.
    #[allow(clippy::too_many_arguments)]
    fn complete(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        found: Found<'_>,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> impl Future<Output = Result<Completion, Failed>> + Send;

    /// Whether a commit a merge of a work lands has the work's head as a parent beside main's, as the project's merge
    /// method says.
    fn merges_head(&self) -> Result<bool, Failed> {
        Ok(false)
    }

    /// Starts the workflows the project's declaration names to run ahead on the last of these commits of a lot that
    /// has not the turn yet, each made on the one before it and the first on `base`, and gives the runs without waiting
    /// for them: none where it declares none. A request given again finds the run it asked for. A workflow that fails to
    /// start stops no other.
    fn run_ahead(
        &self,
        _branch: &Branch<'_>,
        _manifest: Manifest<'_>,
        _settings: &Self::CheckSettings,
        _stop: &Stop,
    ) -> impl Future<Output = Result<EarlyStart, Failed>> + Send {
        async { Ok(EarlyStart::default()) }
    }

    /// Asks, as the check of a lot begins, for a run of each workflow the project's declaration names for a lot's earlier
    /// commits (`ci.full.earlier_commits`) on each of `commits`, the lot's before its last, each the one a step of the
    /// search of the round `asking` would ask for, and waits for none: a run listed already is not asked for again. Each
    /// run it asks for, or finds, it notes on `stop`; once `stop` is told it asks for no more. Gives what it did
    /// ([`EarlierStart`]); what it could not start fails nothing. A host that runs nothing asks for nothing.
    fn run_earlier(
        &self,
        _branch: &Branch<'_>,
        _commits: &[Manifest<'_>],
        _settings: &Self::CheckSettings,
        _asking: Asking,
        _stop: &Stop,
    ) -> impl Future<Output = EarlierStart> + Send {
        async { EarlierStart::default() }
    }

    /// Starts the remaining checks on a selected earlier commit, leaving judgment to formal completion.
    fn start_prefix_completion(
        &self,
        _branch: &Branch<'_>,
        _manifest: Manifest<'_>,
        _asking: Asking,
        _lot: &work::PrefixCompletion,
        _stop: &Stop,
    ) -> impl Future<Output = Vec<String>> + Send {
        async { Vec::new() }
    }

    fn drop_prefix_branch(&self, _branch: &str) -> impl Future<Output = ()> + Send {
        async {}
    }

    /// Cancels each of these runs that has not ended. Those `just_asked` for may not be listed yet, and are waited for.
    fn cancel_ahead(
        &self,
        _runs: &[EarlyRun],
        _just_asked: bool,
        _stop: &Stop,
    ) -> impl Future<Output = Result<(), Failed>> + Send {
        async { Ok(()) }
    }

    /// Whether the host judges the commits of a lot's search at the same time ([`lot_verdict`]): where it does not, it
    /// is asked for one at a time.
    fn judges_together(&self) -> bool {
        false
    }

    /// Whether a verdict asked for by the name of an earlier one reads the runs that one asked for, so that the check of
    /// a work can follow its check before its turn: where it does not, following would run the whole of it again.
    fn follows_runs(&self) -> bool {
        false
    }

    /// The verdict on the commit by the whole check ([`Host::judge`]).
    fn verdict(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> impl Future<Output = Result<Option<Verdict>, Failed>> + Send {
        self.judge(branch, manifest, settings, &WHOLE, asking, repository, stop)
    }

    /// Asks the ordinary verdict with a single entry for a test of the host.
    #[cfg(test)]
    async fn verdict_at(
        &self,
        branch: &Branch<'_>,
        commit: &str,
        main: &str,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        let entry = LotEntry::new(branch, commit.to_string(), commit.to_string());
        let manifest = Manifest::new(main, std::slice::from_ref(&entry))?;
        self.verdict(branch, manifest, &self.check_settings(), asking, repository, stop)
            .await
    }

    /// Merges the work into main, and gives the commit the merge made main's head with. Where `checked` names the commit
    /// the check passed, which it made to be landed, that very commit lands, and only where its first parent is main's
    /// head ([`NotMerged::Moved`]); a merge made already, before the engine stopped, is found first and gives it. With
    /// none, the flow has no check, and what the branch holds is merged by a commit named by the branch's title. The
    /// request to merge is kept by the `stop` before it is sent, and what comes of it is said to the `stop` as it is
    /// known for certain ([`Stop::merge_sent`], [`Stop::merge_settled`]): a request the engine did not keep is not sent.
    fn merge(
        &self,
        branch: &Branch<'_>,
        checked: Option<&str>,
        stop: &mut Stop,
    ) -> impl Future<Output = Result<String, NotMerged>> + Send;

    /// Makes the merge of a work of a lot of more than one ready to land with the others, `checked` being the commit
    /// the check passed, made on `beneath` commits of the works before it in the lot, the first on main: what
    /// [`Host::merge`] does before the request is kept, and no more. Where main's head is no longer the one the lot's
    /// first commit was made on ([`NotMerged::Moved`]), or main holds the commit already ([`Readied::Landed`]), it says
    /// so, as [`Host::merge`] does.
    fn ready(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        beneath: usize,
        stop: &mut Stop,
    ) -> impl Future<Output = Result<Readied, NotMerged>> + Send;

    /// Lands a lot's merges, each made ready and each request kept, by one push, never forced: main to the last of
    /// them, and, where the host shows a merge by its pull request's branch, each such branch to its own commit. All or
    /// none: gives what the push answered, and a failure where it did not say.
    fn land(&self, lot: &[Ready]) -> impl Future<Output = Result<Pushed, Failed>> + Send;

    /// Carry promoted builds beside the watch of main, including after a restart.
    fn send_builds(&self, _observe: Observe) -> impl Future<Output = ()> + Send {
        std::future::pending()
    }

    fn promote_batch(
        &self,
        _work: store::WorkNumber,
        _tip: &str,
        _publication: &str,
    ) -> impl Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }

    fn publish_batch(&self, _tip: &str, record: &str) -> impl Future<Output = Result<(), Failed>> + Send {
        std::future::ready(if record.is_empty() {
            Ok(())
        } else {
            Err(Failed::refused("The host cannot publish this check record."))
        })
    }

    /// Moves main from `base` to `tip`, the last commit of a batch that holds it, or says why main did not move.
    fn land_batch(
        &self,
        branch: &Branch<'_>,
        base: &str,
        tip: &str,
    ) -> impl Future<Output = Result<Pushed, Failed>> + Send;

    /// Settles the merge of a work of a lot once the push of the lot answered ([`Host::land`]), telling the `stop` what
    /// came of the request as [`Host::merge`] does: gives the commit landed, or why not.
    fn settle(
        &self,
        branch: &Branch<'_>,
        ready: &Ready,
        beneath: usize,
        pushed: &Pushed,
        stop: &mut Stop,
    ) -> impl Future<Output = Result<String, NotMerged>> + Send;

    /// The head of the branch, or of the pull request, that an item continues, as a work that continues it starts from
    /// it: what the local repository and the host hold of it, the newer where one holds the other, and a refusal
    /// ([`Failed::refused`]) where there is none to start from or where the two have gone different ways.
    fn continued(&self, what: &Continues) -> impl Future<Output = Result<String, Failed>> + Send;

    /// The reference of the local repository that holds the head of main as the host last gave it, read without asking
    /// the host again: where a work's change begins is worked out from it.
    fn kept_main(&self) -> String;

    fn measurement_recovery(&self, _call: &service::RecoveryCall<'_>, _named: &Named) -> Vec<store::Recovery> {
        Vec::new()
    }

    fn read_measurement_recovery(
        &self,
        _recoveries: &[store::Recovery],
    ) -> impl Future<Output = Result<service::RecoveryRead, Failed>> + Send {
        async { Err(Failed::refused("This project's host cannot read GitHub workflow runs")) }
    }

    fn follow_measurement_recovery(&self, _run: u64) -> impl Future<Output = Result<(), Failed>> + Send {
        async {
            Err(Failed::refused(
                "This project's host cannot follow GitHub workflow runs",
            ))
        }
    }

    /// The engine alone asks for this check of a work on its own base, by the full workflows its run was given.
    fn reach(
        &self,
        _branch: &Branch<'_>,
        _commit: &str,
        _workflows: &[String],
        _asking: Asking,
        _stop: &Stop,
    ) -> impl Future<Output = Result<Option<Verdict>, Failed>> + Send {
        std::future::ready(Err(Failed::refused("Reach checks need a GitHub host.")))
    }

    /// What the agents' tool `run_tests` finds of the tests, checks, measurements and workflows named, on the commit
    /// named or else the work's last commit. It gives the result whole, or none where told to stop. A request that
    /// names none of them is run as nothing, and said so. An `Err` is why it could not run them, for the agent
    /// too, except where it is [held](Failed::held): GitHub's limit, a fault of GitHub's, no machine taking the run and
    /// a fault of the network keep it from running them for now, and the call is asked again after a wait. What failed
    /// is said as [`Host::verdict`] says it. `repository` is the lock of [`Host::verdict`]: a host whose tool works in
    /// the project's repository holds it for that work alone, never while the tests run.
    fn run_tests(
        &self,
        branch: &Branch<'_>,
        named: &Named,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> impl Future<Output = Result<Option<String>, Failed>> + Send;

    /// Whether the host refuses the request before it can run anything, including a lock command.
    fn refuse_tests(&self, _named: &Named) -> Result<Option<String>, String> {
        Ok(None)
    }

    /// Remote builds do not need the repository lock.
    fn remove_builds(&self, _work: WorkNumber) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }

    /// Lets go of what the host holds for the work, which has ended with nothing of it under way. Of a work that did
    /// not merge, its pull request is closed with a word that its work ended, and its branch stays. Of a work that
    /// merged, a pull request that still reads open is closed saying the commit that landed, and then the work's branch
    /// is deleted where the project says so. The words are those beside the flows (`agents/pull_request.toml`). However
    /// it ended, the branches that calls of [`Host::run_tests`] and runs of the check ([`Host::verdict`]) left
    /// (`wf-try/<the work's branch>/…`, `wf-check/<the work's branch>/…`) are deleted after, whether or not the rest
    /// went well. What is gone, closed or merged already is left as it is.
    fn end(&self, branch: &Branch<'_>, ended: Ended) -> impl Future<Output = Result<(), String>> + Send;

    /// Takes up again what the host held for a work that was cancelled and reopened, as the work makes its place
    /// again on the branch it kept: its pull request into main, which its cancel closed, is opened again, where it has
    /// one closed and not merged and none open.
    fn reopen(&self, branch: &Branch<'_>) -> impl Future<Output = Result<(), String>> + Send;

    /// The address of the pull request of this number on the host, worked out without asking it; none where the host
    /// has no pull requests, as the local repository.
    fn pull_at(&self, number: u64) -> Option<String>;

    /// What the last look at main could not do to the checkout of the local main, where it could not do something; a
    /// host that follows none does none.
    fn checkout_left(&self) -> Option<store::CheckoutLeft>;

    /// The pull requests open on the host, whatever their branch; none where the host has no pull requests, as the
    /// local repository. An `Err` is why the host could not say, which says nothing of there being none.
    fn open_pulls(&self) -> impl Future<Output = Result<Option<Vec<OpenPull>>, String>> + Send;

    fn open_branch_pulls(&self, _branch: &str) -> impl Future<Output = Result<Option<Vec<OpenPull>>, String>> + Send {
        async { Ok(None) }
    }

    /// The branches on the host but main and those the engine pushes a call's commit to for a while, each by its name
    /// with the whole name of the commit it is at, in the order of their names; none where the host keeps no branches
    /// apart from the local repository, as the local repository. An `Err` is why the host could not say, which says
    /// nothing of there being none.
    fn branches(&self) -> impl Future<Output = Result<Option<Vec<(String, String)>>, String>> + Send;

    /// Closes the pull request of this number, whatever its branch, saying `said` on it first, as the architect of the
    /// project asks: a pull request closed already is left as it is and said closed, so that a close asked again after
    /// a stop says nothing twice; one that merged, and one the host has none of, are said so and left. An `Err` is why
    /// the host could not say, which says nothing of the pull request being closed or not.
    fn close_pull(&self, number: u64, said: &str) -> impl Future<Output = service::PullClosedSaid> + Send;

    /// Whether the pull request of this number, in the project's repository, is merged into the project's main, with the
    /// reason in words where it is not: the host has none of that number, it is open, it was closed without a merge, or it
    /// merged into another branch; a host with no pull requests says so. An `Err` is why the host could not say, which
    /// says nothing of the pull request, and is [held](Failed::held) where the host only could not answer for now.
    fn pull_merged(&self, number: u64) -> impl Future<Output = Result<PullMerged, Failed>> + Send;

    /// For each of these commits of main, the numbers of the pull requests merged into main that it is part of, as the
    /// host says them: none for a commit that was not merged by one (pushed to main alone). None where the host has no
    /// pull requests, as the local repository. An `Err` is why the host could not say, which says nothing of a commit
    /// being in none; a commit the host does not know is one it could not say of. A commit named is answered, whatever
    /// the number of commits.
    fn main_pulls(
        &self,
        commits: &[String],
    ) -> impl Future<Output = Result<Option<std::collections::BTreeMap<String, Vec<u64>>>, String>> + Send;
}

/// The commit a call of `run_tests` runs, and what the worktree holds that is not in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ToRun {
    pub(crate) commit: String,
    /// The files and directories git does not track, one to a line, which are in no commit and so not in the run; none
    /// where a commit was named, whatever the worktree holds then.
    pub(crate) untracked: String,
}

/// Why a call of `run_tests` has no commit to run, with what the worktree holds that shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A merge is under way in the worktree and is not committed: these are its changes.
    MergeUnderWay(String),
    /// The worktree has these changes to tracked files that are not committed.
    Uncommitted(String),
    /// The commit named is none git finds in the worktree, for this reason.
    CommitUnknown(String),
}

impl Refusal {
    /// What the agent is told, in the words of the tool's file.
    pub(crate) fn said(&self, words: &flow::agents::CommitWords) -> String {
        use flow::agents::fill;
        match self {
            Refusal::MergeUnderWay(changes) => fill(&words.merge_under_way, &[("changes", changes)]),
            Refusal::Uncommitted(changes) => fill(&words.uncommitted, &[("changes", changes)]),
            Refusal::CommitUnknown(why) => fill(&words.commit_unknown, &[("why", why)]),
        }
    }
}

/// The commit a call of `run_tests` runs, whichever host runs it: the commit named, as git names one in the work's
/// worktree, whatever the worktree holds; or else the last commit of the work's branch, where no merge is under way and
/// no tracked file has a change that is not committed, and with the files git does not track named, which are in no
/// commit. A refusal is the agent's to answer; an `Err` is why git could not say.
pub(crate) async fn commit_to_run(
    project: &crate::settings::Project,
    place: &Place,
    name: Option<&str>,
) -> Result<Result<ToRun, Refusal>, String> {
    use crate::git;
    let dir = git::worktree(place)?;
    let Some(name) = name else {
        if git::merging(&dir).await? {
            return Ok(Err(Refusal::MergeUnderWay(git::uncommitted(&dir).await?)));
        }
        let changes = git::uncommitted(&dir).await?;
        if !changes.is_empty() {
            return Ok(Err(Refusal::Uncommitted(changes)));
        }
        let untracked = git::untracked(&dir).await?;
        let commit = git::git(Git::Read, &project.repo, &["rev-parse", &place.reference()]).await?;
        return Ok(Ok(ToRun { commit, untracked }));
    };
    // A name that begins with a dash would be read as an option by git, whatever follows it.
    if name.starts_with('-') {
        return Ok(Err(Refusal::CommitUnknown(format!(
            "{name}: a name does not begin with a dash"
        ))));
    }
    let spec = format!("{name}^{{commit}}");
    let found = git::said(
        Git::Read,
        &dir,
        &["rev-parse", "--verify", "--quiet", "--end-of-options", &spec],
    )
    .await?;
    if found.ok && !found.out.is_empty() {
        return Ok(Ok(ToRun {
            commit: found.out,
            untracked: String::new(),
        }));
    }
    let why = if found.err.is_empty() {
        format!("{name} is no commit")
    } else {
        found.err
    };
    Ok(Err(Refusal::CommitUnknown(why)))
}

/// The tests, the checks and the measurements an agent names to `run_tests`, each as it wrote it, the commit it names
/// to run them on, and whether it asks for the lock files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub tests: Vec<String>,
    pub checks: Vec<String>,
    /// The measurements the project declares to run on the commit, in the order named.
    pub measure: Vec<Measure>,
    /// The file names of the workflows of the commit that the push of the call's branch starts and whose runs the agent
    /// asks to be told of, in the order named.
    pub workflows: Vec<String>,
    /// The jobs of the request's fast run whose steps and printed text the agent asks to be given, passed or not, in the
    /// order named. It asks for nothing to be run.
    pub log: Vec<String>,
    /// The commit to run on, as git names one in the agent's worktree; none for the last commit of the work's branch.
    pub commit: Option<String>,
    /// The commit selected by the lock step of this call, kept apart from the revision the agent names.
    pub(crate) lock_commit: Option<String>,
    /// What the lock step said, also needed when the host saves a direct answer for replay.
    pub(crate) lock_said: Option<String>,
    /// Whether the project's lock files are to be brought up to date first, which the tool does before it asks the host
    /// for anything: a host reads nothing of it.
    pub lock: bool,
}

/// The fast workflow takes one test name per line. These are the line breaks its readers split on.
pub(crate) fn test_names_on_one_line(names: &[String]) -> Result<(), String> {
    let line_breaks = [
        '\n', '\r', '\x0b', '\x0c', '\x1c', '\x1d', '\x1e', '\u{85}', '\u{2028}', '\u{2029}',
    ];
    let invalid: Vec<String> = names
        .iter()
        .filter(|name| name.contains(line_breaks))
        .map(|name| format!("- {name:?}"))
        .collect();
    if invalid.is_empty() {
        return Ok(());
    }
    Err(format!(
        "test names must fit on one line. These names contain a line break.\n{}",
        invalid.join("\n")
    ))
}

/// A measurement an agent names: the name the project's declaration gives it, the inputs of its workflow the agent
/// sets, each by its name with its value, and the resolution of each metric the agent sets in place of the
/// declaration's, as a part of the reference's value: finer or coarser than the declaration's, or given to a metric the
/// declaration only reports. The host refuses one of no metric of the measurement, or that is no part above 0 and
/// under 1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Measure {
    pub name: String,
    pub inputs: std::collections::BTreeMap<String, String>,
    pub resolution: std::collections::BTreeMap<String, flow::agents::Resolution>,
}

impl Named {
    pub(crate) fn with_lock(&self, result: String) -> String {
        match &self.lock_said {
            Some(said) => format!("{said}\n\n{result}"),
            None => result,
        }
    }

    pub(crate) fn revision(&self) -> Option<&str> {
        self.lock_commit.as_deref().or(self.commit.as_deref())
    }

    /// Whether neither a test, a check, a measurement nor a workflow is asked for, which a commit alone
    /// does not make a request to run anything.
    pub fn is_empty(&self) -> bool {
        self.tests.is_empty() && self.checks.is_empty() && self.measure.is_empty() && self.workflows.is_empty()
    }

    /// Whether the lock files are asked for and nothing else is: there is nothing to ask the host to run.
    pub fn asks_only_lock(&self) -> bool {
        self.lock && self.is_empty()
    }
}

/// The reference that holds main's head as the host the settings say last gave it, where works branch from: as the
/// host's own [`Host::kept_main`] gives it.
pub(crate) fn kept_main(project: &crate::settings::Project) -> String {
    let main = &project.main;
    match &project.github {
        None => local::kept_main(main),
        Some(github) => github::kept_main(&github.remote, main),
    }
}

/// A host shared, as the acts and the tools share it.
impl<H: Host> Host for Arc<H> {
    type CheckSettings = H::CheckSettings;

    fn check_settings(&self) -> Self::CheckSettings {
        (**self).check_settings()
    }

    fn recovers_check_dispatches(&self) -> bool {
        (**self).recovers_check_dispatches()
    }

    async fn main(&self) -> Result<String, String> {
        (**self).main().await
    }

    async fn landing(&self, branch: &Branch<'_>, main: &str, head: &str, stop: &mut Stop) -> Result<Landing, Failed> {
        (**self).landing(branch, main, head, stop).await
    }

    async fn judge(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        part: &Part,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        (**self)
            .judge(branch, manifest, settings, part, asking, repository, stop)
            .await
    }

    fn merges_head(&self) -> Result<bool, Failed> {
        (**self).merges_head()
    }

    async fn run_ahead(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        stop: &Stop,
    ) -> Result<EarlyStart, Failed> {
        (**self).run_ahead(branch, manifest, settings, stop).await
    }

    async fn run_earlier(
        &self,
        branch: &Branch<'_>,
        commits: &[Manifest<'_>],
        settings: &Self::CheckSettings,
        asking: Asking,
        stop: &Stop,
    ) -> EarlierStart {
        (**self).run_earlier(branch, commits, settings, asking, stop).await
    }

    async fn start_prefix_completion(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        asking: Asking,
        lot: &work::PrefixCompletion,
        stop: &Stop,
    ) -> Vec<String> {
        (**self)
            .start_prefix_completion(branch, manifest, asking, lot, stop)
            .await
    }

    async fn drop_prefix_branch(&self, branch: &str) {
        (**self).drop_prefix_branch(branch).await
    }

    async fn cancel_ahead(&self, runs: &[EarlyRun], just_asked: bool, stop: &Stop) -> Result<(), Failed> {
        (**self).cancel_ahead(runs, just_asked, stop).await
    }

    fn judges_together(&self) -> bool {
        (**self).judges_together()
    }

    fn follows_runs(&self) -> bool {
        (**self).follows_runs()
    }

    async fn let_go(&self, branch: &Branch<'_>, place: usize, asking: Asking, stop: &Stop) {
        (**self).let_go(branch, place, asking, stop).await;
    }

    async fn complete(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        found: Found<'_>,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Completion, Failed> {
        (**self)
            .complete(branch, manifest, settings, found, asking, repository, stop)
            .await
    }

    async fn verdict(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        (**self)
            .verdict(branch, manifest, settings, asking, repository, stop)
            .await
    }

    async fn merge(&self, branch: &Branch<'_>, checked: Option<&str>, stop: &mut Stop) -> Result<String, NotMerged> {
        (**self).merge(branch, checked, stop).await
    }

    async fn ready(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        beneath: usize,
        stop: &mut Stop,
    ) -> Result<Readied, NotMerged> {
        (**self).ready(branch, checked, beneath, stop).await
    }

    async fn send_builds(&self, observe: Observe) {
        (**self).send_builds(observe).await;
    }

    async fn promote_batch(&self, work: store::WorkNumber, tip: &str, publication: &str) -> Result<(), String> {
        (**self).promote_batch(work, tip, publication).await
    }

    async fn publish_batch(&self, tip: &str, record: &str) -> Result<(), Failed> {
        (**self).publish_batch(tip, record).await
    }
    async fn land_batch(&self, branch: &Branch<'_>, base: &str, tip: &str) -> Result<Pushed, Failed> {
        (**self).land_batch(branch, base, tip).await
    }
    async fn land(&self, lot: &[Ready]) -> Result<Pushed, Failed> {
        (**self).land(lot).await
    }

    async fn settle(
        &self,
        branch: &Branch<'_>,
        ready: &Ready,
        beneath: usize,
        pushed: &Pushed,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        (**self).settle(branch, ready, beneath, pushed, stop).await
    }

    async fn continued(&self, what: &Continues) -> Result<String, Failed> {
        (**self).continued(what).await
    }

    fn kept_main(&self) -> String {
        (**self).kept_main()
    }

    fn measurement_recovery(&self, call: &service::RecoveryCall<'_>, named: &Named) -> Vec<store::Recovery> {
        (**self).measurement_recovery(call, named)
    }

    async fn read_measurement_recovery(&self, recoveries: &[store::Recovery]) -> Result<service::RecoveryRead, Failed> {
        (**self).read_measurement_recovery(recoveries).await
    }

    async fn follow_measurement_recovery(&self, run: u64) -> Result<(), Failed> {
        (**self).follow_measurement_recovery(run).await
    }

    async fn reach(
        &self,
        branch: &Branch<'_>,
        commit: &str,
        workflows: &[String],
        asking: Asking,
        stop: &Stop,
    ) -> Result<Option<Verdict>, Failed> {
        (**self).reach(branch, commit, workflows, asking, stop).await
    }

    async fn run_tests(
        &self,
        branch: &Branch<'_>,
        named: &Named,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<String>, Failed> {
        (**self).run_tests(branch, named, asking, repository, stop).await
    }

    fn refuse_tests(&self, named: &Named) -> Result<Option<String>, String> {
        (**self).refuse_tests(named)
    }

    async fn remove_builds(&self, work: WorkNumber) {
        (**self).remove_builds(work).await;
    }

    async fn end(&self, branch: &Branch<'_>, ended: Ended) -> Result<(), String> {
        (**self).end(branch, ended).await
    }

    async fn reopen(&self, branch: &Branch<'_>) -> Result<(), String> {
        (**self).reopen(branch).await
    }

    fn pull_at(&self, number: u64) -> Option<String> {
        (**self).pull_at(number)
    }

    fn checkout_left(&self) -> Option<store::CheckoutLeft> {
        (**self).checkout_left()
    }

    async fn open_pulls(&self) -> Result<Option<Vec<OpenPull>>, String> {
        (**self).open_pulls().await
    }

    async fn open_branch_pulls(&self, branch: &str) -> Result<Option<Vec<OpenPull>>, String> {
        (**self).open_branch_pulls(branch).await
    }

    async fn branches(&self) -> Result<Option<Vec<(String, String)>>, String> {
        (**self).branches().await
    }

    async fn close_pull(&self, number: u64, said: &str) -> service::PullClosedSaid {
        (**self).close_pull(number, said).await
    }

    async fn pull_merged(&self, number: u64) -> Result<PullMerged, Failed> {
        (**self).pull_merged(number).await
    }

    async fn main_pulls(
        &self,
        commits: &[String],
    ) -> Result<Option<std::collections::BTreeMap<String, Vec<u64>>>, String> {
        (**self).main_pulls(commits).await
    }
}
