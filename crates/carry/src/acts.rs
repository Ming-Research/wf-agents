//! The engine's own acts, as the rounds of the cells they carry out (`CellSpec.act`): `start` makes the work's branch
//! and worktree, `place` makes the directory of a work that follows main, at main's head on no branch
//! (`crate::follows`), `check` checks the work before its merge, `mergeable` looks, as the work's branch or main moves,
//! at what the check before the merge would find of the branch against main that needs no workflow of the host, `merge`
//! merges the commit the check passed, `deliver` says that a deliverable item, made of the items it depends on, is
//! delivered, `conclude` says that a study is concluded, and `adopt` writes the version of the block its cell watches
//! that the owner answered the work is to follow as its cell's output. An act hands in the cell's outputs with what it
//! did, and only the check and `precheck` write a choice ([`faults`] says what a flow needs for them, [`main_faults`] what the watch
//! of main needs, [`word_faults`] what the merge needs of the check's words); where git or the host fails, or the act
//! cannot be done, the round fails and hands in nothing; `mergeable` hands in nothing too where it finds nothing. A
//! stopped act ends its round with nothing handed in. An act takes no cost and no tokens. The first of an act's
//! requests that the host answers without an error tells its round that the host answered it ([`Answering`]).
//!
//! What is done in the project's local repository is done the same whatever the host; the host gives the head of
//! main, the verdict on the work's commit and the merge ([`Host`]).
//!
//! One act at a time works in the project's repository: two at once would race over its worktrees and its main branch.
//! The host's verdict is waited for beside what other acts do. `deliver` does nothing outside the engine: the items it
//! is made of were each merged by their own works, and what it writes is said from its item; `conclude`, `complete` and
//! `adopt` do nothing outside the engine either. `place` makes no branch: a work that follows main has none, and lets go of
//! nothing it holds on the host.
//!
//! Once a work has ended and nothing of it is under way, the acts let go of what they made for it: its worktree is
//! taken away, and the host closes what it holds open for a work that did not merge, its pull request; the branch
//! stays, with the work's commits. What fails is tried again, waiting longer each time, until it is done.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use decide::{BlockId, CellId, End, Finished, RunId};
use engine::Came;
use flow::Compiled;
use service::{
    Changes, Diff, OfWork, OpenPull, Pull, PullMergedSaid, Release, ReleaseReply, Round, RoundReply, Rounds, Seen,
    Teller,
};
use store::{ItemNumber, WorkNumber};
use tokio::sync::{Mutex, MutexGuard, Notify, watch};
use work::{Handed, Question, Said, Spent, Work};

mod adopt;
mod ahead;
#[cfg(test)]
#[path = "acts/tests/ahead.rs"]
mod ahead_tests;
pub(crate) mod answering;
mod batches;
mod completion;
#[cfg(test)]
#[path = "acts/tests/ends.rs"]
pub(crate) mod ends;
pub(crate) mod failing;
mod line;
pub(crate) mod lot;
#[cfg(test)]
#[path = "acts/tests/lots.rs"]
pub(crate) mod lots;
mod precheck;
#[cfg(test)]
#[path = "acts/tests/precheck.rs"]
pub(crate) mod precheck_tests;
mod recovery;

pub use line::{Line, LineWatch, RECENT};

use answering::Answering;

use crate::branch::{self, Looking};
use crate::changed;
use crate::file_changes;
use crate::git::{self, Started};
use crate::held::{Failing, Held, Stop};
use crate::host::{
    Asking, Branch, Completion, Ended, Failed, Found, Host, LotEntry, Manifest, NotMerged, Readied, Verdict,
    lot_verdict,
};
use crate::programs::Git;
use crate::protected;
use crate::reasons;
use crate::settings::Project;
use service::Swap;

use flow::agents::{AskCompletionHold, AskHold, AskProtected, Piece, fill};

/// The acts' words, and those of the check, as `flow::agents` reads them.
pub use flow::agents::{Acts as Words, Check as CheckWords, CheckValues, Deliver};

/// What the engine writes as the flows of this repository say it, for the tests: read once in a test's process, as no
/// test changes those files.
#[cfg(test)]
pub(crate) fn writes() -> flow::agents::Writes {
    static READ: std::sync::OnceLock<flow::agents::Writes> = std::sync::OnceLock::new();
    let read = READ.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
        flow::agents::writes(&root).expect("what the engine writes is read")
    });
    read.clone()
}

/// The directory that holds the flows of this repository, for the tests.
#[cfg(test)]
pub(crate) fn flows() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

/// The questions the engine asks the owner, as the flows of this repository write them, for the tests: only their file
/// is read, as the engine reads it.
#[cfg(test)]
pub(crate) fn asks() -> flow::agents::Asks {
    flow::agents::asks(&flows()).expect("the questions the engine asks are read")
}

/// What the engine says of the agents' program and of its rounds' cost, as the flows of this repository write it, for
/// the tests: only its file is read, as the engine reads it.
#[cfg(test)]
pub(crate) fn cost() -> flow::agents::Cost {
    flow::agents::cost(&flows()).expect("what the engine says of the program's cost is read")
}

/// What the engine writes on a work's pull request, as the flows of this repository write it, for the tests: only its
/// file is read, as the engine reads it.
#[cfg(test)]
pub(crate) fn pull_request() -> flow::agents::PullRequest {
    flow::agents::pull_request(&flows()).expect("what the engine writes on a pull request is read")
}

/// The acts' words as the flows of this repository write them, for the tests.
#[cfg(test)]
pub(crate) fn words() -> Words {
    writes().acts
}

/// What the check before the merge found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// The commit checked: the one a merge of the work would land, which the check made ([`Checked::made`]); where what
    /// failed was found before it was made, the head of the work's branch.
    pub commit: String,
    /// The head of the main branch it was checked against.
    pub main: String,
    /// What failed, with what it printed, whole; none where everything passed, or where what failed holds it.
    pub failed: Option<String>,
    /// What failed and fails on the head of main as well, which holds the work without failing it: the work's change
    /// is not what fails it, and it waits for main to pass it ([`crate::host::Verdict::held`]).
    pub held: Option<String>,
    /// What judged it, where the host says.
    pub by: Option<String>,
    /// Whether the commit checked is the one the check made for a merge to land, which is on no branch of the work's.
    pub made: bool,
    /// What the host says of the checks beside its verdict.
    pub notes: Vec<String>,
    /// What the host found beyond the work, each worth an item of its own, which the check hands in as observations.
    pub observations: Vec<String>,
    /// What the engine asks the owner of the work's change under the paths the project protects, where it asks
    /// anything ([`crate::protected`]).
    pub asks: Option<Question>,
    /// The same of its files that wait for the owner's own yes ([`crate::sent_texts`]).
    pub asks_owner: Option<Question>,
    /// What the check's return keeps of the protected files it asks about with no reason
    /// (`work::Back::Returned::protected_reasons`).
    pub reasons: BTreeMap<String, work::Reasoned>,
    /// The question the engine asks of the work whose item holds before its merge, where the check asks it: the check
    /// goes no further, and hands in nothing but this ([`crate::hold`]).
    pub hold: Option<Question>,
    /// What the check says of the lot the work was checked in, where the lot holds more than the work.
    pub lot: Option<Lotted>,
    /// Whether main already holds [`Checked::commit`], which a merge request with no answer asked for: nothing was
    /// judged, and the merge settles the request.
    pub landed: bool,
}

impl Checked {
    /// Whether the work's commit passed the whole check as one that lands.
    fn passes(&self) -> bool {
        self.made
            && self.failed.is_none()
            && self.held.is_none()
            && (self.lot.as_ref()).is_none_or(|lot| lot.red.is_none() && lot.left.is_none())
    }

    /// What the check says where the run of the check before the work's turn that it followed failed, before the whole
    /// check found a failure of its own: nothing it would have landed was judged.
    fn followed_failed(ask: &driver::precheck::Ask, failed: String, lot: Option<Lotted>) -> Checked {
        Checked {
            commit: ask.head.clone(),
            main: ask.main.clone(),
            failed: Some(failed),
            held: None,
            by: None,
            made: false,
            notes: Vec::new(),
            observations: Vec::new(),
            asks: None,
            asks_owner: None,
            reasons: Default::default(),
            lot,
            hold: None,
            landed: false,
        }
    }
}

/// What a head of main just read says of the work's merge requests.
#[derive(Debug, Default)]
pub(crate) struct Answered {
    /// The commit of a request with no answer that main's line of first parents holds, which the merge settles.
    pub(crate) landed: Option<String>,
    /// Whether a request is still in doubt, or landed.
    pub(crate) doubt: bool,
}

/// Answers each of the work's merge requests that has none from `main`, a head of main just read: one whose commit
/// main's line of first parents holds landed, which the merge settles; one where neither main's head nor the commit
/// is an ancestor of the other can no longer land, the push being never forced and main only moving forward, and is
/// told as not landed; any other stays, as one git cannot read. Starts git only for a request with no answer, since
/// nothing cheaper knows ancestry.
pub(crate) async fn answered_from_main(repo: &Path, main: &str, work: &Work, stop: &Stop) -> Result<Answered, String> {
    let mut answered = Answered::default();
    let records = &work.records;
    for sent in records.merge_sent.iter() {
        match records.merge_settled.iter().find(|s| s.sent == sent.at) {
            Some(settled) => answered.doubt |= settled.landed,
            None => {
                let checked = sent.checked.as_str();
                let held = git::said(Git::Read, repo, &["merge-base", "--is-ancestor", checked, main]).await?;
                if held.ok {
                    if git::standing(repo, main, checked).await? == git::Standing::Landed {
                        answered.landed = Some(checked.to_string());
                    }
                    answered.doubt = true;
                } else if held.code == Some(1)
                    && git::said(Git::Read, repo, &["merge-base", "--is-ancestor", main, checked])
                        .await?
                        .code
                        == Some(1)
                {
                    stop.merge_settled(sent.pull, checked, false);
                } else {
                    answered.doubt = true;
                }
            }
        }
    }
    Ok(answered)
}

/// What the check says of a work checked in a lot of more than one, the works checked and merged together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lotted {
    /// The lot's works in order, as the engine writes their numbers, joined as the check's words join them.
    pub works: String,
    /// The lot's last commit, the one the host judged in full; none where the work's own was not made.
    pub last: Option<String>,
    /// Where the work's commit is the first of the lot that fails: the commit before it, which passed, or main's head
    /// where it is the first, and how many commits were judged to find it.
    pub red: Option<(String, u32)>,
    /// Where the work's branch merges into main but not onto the commit of the works before it in the lot: that
    /// commit, and what keeps it from merging there, in the words of the check's `lot`. The work waits for a list of its
    /// own, and nothing was asked of the host.
    pub left: Option<(String, String)>,
}

/// What the project's declaration gives the acts: the paths the project protects, the words of the question the engine
/// asks of a change to them, and the directory of its design tree; and, beside them, the words of the question the
/// engine asks of a work whose item holds before its merge ([`crate::hold`]). None protected where the acts were not
/// told of any.
#[derive(Clone, Debug, Default)]
pub struct Protecting {
    pub paths: Vec<String>,
    /// The patterns of the files under them that never merge (`[protected] temporary`).
    pub temporary: Vec<String>,
    /// The texts of the project its agents are sent, with their ceilings.
    pub texts: crate::sent_texts::Texts,
    pub words: Option<AskProtected>,
    pub hold: Option<AskHold>,
    pub completion_hold: Option<AskCompletionHold>,
    pub tree: String,
    /// What says whether the engine can use the declaration a work's change leaves; none where the acts were not told.
    pub judging: Option<crate::refresh::Judging>,
    /// The project's expected values (`[tests] expected` of its declaration).
    pub expected: Vec<String>,
    /// The paths of the project's tests (`[tests] paths` of its declaration), which say what an owed restore of a
    /// testing round takes back where its files could not be looked for.
    pub tests: Vec<String>,
}

impl Protecting {
    /// The paths whose changes are listed with their reasons ([`crate::reasons`]).
    fn listed(&self) -> reasons::Paths {
        reasons::Paths {
            expected: self.expected.clone(),
            protected: self.paths.clone(),
            temporary: self.temporary.clone(),
            texts: self.texts.clone(),
            ask: self.words.clone(),
        }
    }
}

/// The acts, done in the project's repository with the works' worktrees in the data directory, on this host.
pub struct Acts<H> {
    inner: Arc<Inner<H>>,
}

struct Inner<H> {
    host: Arc<H>,
    project: Project,
    /// What the acts write, as `agents/acts/` beside the flows says.
    words: Words,
    data: PathBuf,
    /// The installation's part of the names of the works' branches, worktrees and temporary directories.
    tag: String,
    /// The temporary directory in which each work has its own ([`crate::tools::work_dir`]): the machine's, or a
    /// test's own.
    temp: PathBuf,
    /// Held while an act, the watch of main or a call of the tool `run_tests` works in the repository; the tools and the
    /// forks of the agents are given it ([`Acts::repository`]).
    repository: Arc<Mutex<()>>,
    held: Held<(WorkNumber, RunId, usize), RoundReply>,
    /// Told after each merge, so that the watch of main looks at once.
    merged: Notify,
    /// Told after each merge, so that the watch of main's first-parent commits looks at once.
    lined: Notify,
    /// What the watch of main's first-parent commits keeps between its looks.
    line: line::Kept,
    /// What the declaration gives the acts, which a refresh of the declaration replaces.
    protecting: Arc<Swap<Protecting>>,
    /// The turns of the works' steps, which the carrier and the lock step of the project take too.
    turns: Arc<crate::tools::Turns>,
    /// What the rounds of the lots under way share.
    lots: lot::Lots,
    /// Each round of an engine's cell under way whose stop depends on what the work says as it is told ([`Watched`]).
    watched: std::sync::Mutex<BTreeMap<(WorkNumber, RunId, usize), Watched>>,
    /// The look at the network to the host; none where no network reaches it.
    look: Option<Arc<dyn service::Network>>,
    /// What was worked out of what the works changed, by their heads.
    known: changed::Known,
}

/// What a round's stop looks at, as it is told, in what the work says then.
struct Watched {
    /// The list of the lot the work was in as the round began.
    list: Option<decide::Seq>,
    /// The round's stop's word for whether the runs of a check before a turn are kept ([`Stop::keeper`]).
    keeps: Arc<AtomicBool>,
    /// Whether a stop reached the carrier before it handed in.
    stopping: bool,
    /// Whether a stop replaced this check's lot.
    relisted: bool,
}

/// Whether the run of the check before the work's turn is to be followed by the work's check.
fn follows(round: &Round) -> bool {
    let open = driver::precheck::open_follow(&round.flow, &round.kept);
    // default: records that cannot be read ask for nothing to be kept.
    open.ok().flatten().is_some()
}

/// The version of the list under which the lot checks together.
fn lot_version(round: &Round) -> Option<decide::Seq> {
    let (block, _) = driver::lot::block_of(&round.flow)?;
    decide::latest_version(&round.kept.records, block, None)
}

fn check_was_relisted(round: &Round) -> bool {
    let records = &round.kept.records;
    let Some((block, _)) = driver::lot::block_of(&round.flow) else {
        return false;
    };
    let Some(began) = records.rounds.iter().rev().find(|began| began.run == round.run) else {
        return false;
    };
    decide::latest_version(records, block, Some(began.at)) != lot_version(round)
}

/// What came of an act: what it hands in, with what the engine asks the owner beside it, what it observed beyond the
/// work and, of a check that holds the work, the block of main what it wrote waits for.
enum Done {
    HandsIn(Box<Came>),
    Stopped,
}

impl<H: Host> Acts<H> {
    /// The acts on this host, which they may share, in this project, with this data directory, which is an absolute
    /// path, and the installation's tag.
    pub fn new(host: Arc<H>, project: Project, data: PathBuf, tag: String, words: Words) -> Self {
        Acts {
            inner: Arc::new(Inner {
                host,
                project,
                words,
                data,
                tag,
                temp: std::env::temp_dir(),
                repository: Arc::new(Mutex::new(())),
                held: Held::new(),
                watched: Default::default(),
                merged: Notify::new(),
                lined: Notify::new(),
                line: line::Kept::default(),
                protecting: Swap::new(Protecting::default()),
                turns: Arc::default(),
                lots: lot::Lots::default(),
                look: None,
                known: changed::Known::default(),
            }),
        }
    }

    /// The lock the acts hold while they work in the project's repository, which the tools take as they make and take
    /// away a checkout there, and a fork of an ended work as it names and takes away what stands in for the work's
    /// worktree, so that only one of them works there at a time.
    pub fn repository(&self) -> Arc<Mutex<()>> {
        self.inner.repository.clone()
    }

    /// The same acts, holding what they find under the protected paths to what the cell gives, which a refresh of the
    /// project's declaration replaces.
    pub fn declared_by(self, protecting: Arc<Swap<Protecting>>) -> Self {
        let mut inner = Arc::into_inner(self.inner).expect("the acts are not shared yet");
        inner.protecting = protecting;
        Acts { inner: Arc::new(inner) }
    }

    /// The same acts, taking these turns of the works' steps.
    pub(crate) fn taking_turns(self, turns: Arc<crate::tools::Turns>) -> Self {
        let mut inner = Arc::into_inner(self.inner).expect("the acts are not shared yet");
        inner.turns = turns;
        Acts { inner: Arc::new(inner) }
    }

    /// The same acts, looking at the network to the host with `look` where an act fails for it; acts with no look
    /// reach their host with no network.
    pub fn looking(self, look: Arc<dyn service::Network>) -> Self {
        let mut inner = Arc::into_inner(self.inner).expect("the acts are not shared yet");
        inner.look = Some(look);
        Acts { inner: Arc::new(inner) }
    }
}

/// The source outside the works whose block the watch of main writes.
pub const MAIN: &str = driver::MAIN;

/// How often the watch of main looks at its head: within a minute of another work's merge, the works whose check had
/// passed are checked again before they merge, and a look costs one fetch.
pub const WATCH: Duration = Duration::from_secs(60);

/// The watch of main: it looks at the head of main on the host, every so often and right after each merge of the
/// acts', and says what it found, for the loop to write into the block of main of each work ([`MAIN`]). A head that
/// could not be read is said too, with why, at each look until it can be: the loop keeps it for the owner's page, and
/// main's block keeps the last head that was read.
pub struct Watch(Box<dyn FnOnce(Say, Left, crate::host::Observe) -> Watching + Send>);

/// What one look of the watch found: main's head, or why it could not be read.
pub type Head = Result<String, String>;

/// What the watch says what it found to.
type Say = Box<dyn Fn(Head) + Send + Sync>;

/// What the watch says what an update of main's checkout left to.
type Left = Box<dyn Fn(store::CheckoutLeft) + Send + Sync>;

/// How many watch intervals the looks of the watch fail at one head of the local main before the checkout is said as
/// behind: a lock another command holds for a moment is gone by the next look.
const STUCK_INTERVALS: u32 = 5;

/// The checkout and head of the local main the looks of the watch have failed at, and when the first of them was.
#[derive(Default)]
struct Stuck(Option<(String, String, tokio::time::Instant)>);

impl Stuck {
    /// Takes what the look at `now` left, and gives what is to be said: an unfinished update at once, and a checkout
    /// left behind once the looks have failed at its head for `after` with no look between that did not.
    fn look(
        &mut self,
        left: Option<store::CheckoutLeft>,
        now: tokio::time::Instant,
        after: Duration,
    ) -> Option<store::CheckoutLeft> {
        let Some(store::CheckoutLeft::Behind(behind)) = left else {
            self.0 = None;
            return left;
        };
        let since = match &self.0 {
            Some((checkout, head, since)) if *checkout == behind.checkout && *head == behind.head => *since,
            _ => now,
        };
        self.0 = Some((behind.checkout.clone(), behind.head.clone(), since));
        (now.duration_since(since) >= after).then_some(store::CheckoutLeft::Behind(behind))
    }
}

/// The watch under way.
type Watching = Pin<Box<dyn Future<Output = ()> + Send>>;

impl Watch {
    /// Watches until the process ends, saying what each look found to `say`, and to `left` each update of main's
    /// checkout a look found left unfinished, and each checkout whose updates have failed for [`STUCK_INTERVALS`].
    pub async fn run(
        self,
        say: impl Fn(Head) + Send + Sync + 'static,
        left: impl Fn(store::CheckoutLeft) + Send + Sync + 'static,
        observe: impl Fn(WorkNumber, String, String) -> tokio::sync::oneshot::Receiver<()> + Send + Sync + 'static,
    ) {
        (self.0)(Box::new(say), Box::new(left), Box::new(observe)).await;
    }
}

impl<H: Host> Acts<H> {
    /// The watch of main of these acts, looking this often.
    pub fn watch(&self, every: Duration) -> Watch {
        let inner = self.inner.clone();
        Watch(Box::new(move |say, left, observe| {
            Box::pin(async move {
                tokio::select! {
                    () = inner.watch(every, say, left) => {},
                    () = inner.host.send_builds(observe) => {},
                }
            })
        }))
    }

    /// Has the watch of main look at once, as a merge does, so that a test need not wait for the interval.
    #[cfg(test)]
    pub(crate) fn look_now(&self) {
        self.inner.merged.notify_one();
    }
}

/// When the round began, as the work's records say it: the time of the entry that recorded it, the round being the
/// run's `number`th. None where the records do not hold it, or have no time for its entry.
fn began(round: &Round) -> Option<work::Time> {
    work::sessions::began_at(&round.kept, round.run, round.number).and_then(|at| round.kept.time_of(at))
}

/// When the round's run began, as the work's records say it: the time of the entry that recorded its first round. None
/// where the records do not hold it, or have no time for its entry.
fn run_began(round: &Round) -> Option<work::Time> {
    work::sessions::began_at(&round.kept, round.run, 1).and_then(|at| round.kept.time_of(at))
}

/// How long a round of an act may run before it is stopped, given the line of what the rounds of its cell took before,
/// in milliseconds, and how many rounds of its run failed in passing in a row before it: the line, and one more line for
/// each of those. A cell that really got slower is stopped at its line on every try, and a stopped round is no history,
/// so the line never rises; each try is let run longer than the one before, so that a round that takes so long
/// succeeds, and enters the history with the time it took.
fn limit_of(line_ms: f64, before: u32) -> Duration {
    Duration::from_millis((line_ms.ceil() as u64).saturating_mul(1 + u64::from(before)))
}

/// How long the round's act may run before it is stopped ([`limit_of`]), with how many rounds of its run failed in
/// passing in a row before it, as the engine counts them to wait and to pause ([`engine::passing_before`]). None where
/// the cell has too short a history for a line ([`driver::history::Lines::act_time`]), and for the check and `precheck`,
/// which wait for the project's CI: the tests of a run have a line of their own, and stopping the check would have the
/// run dispatched again.
fn act_limit(round: &Round) -> Option<(Duration, u32)> {
    if matches!(
        round.cell.act.as_deref(),
        Some("check" | "precheck" | "whole" | "reach")
    ) {
        return None;
    }
    let line = round.lines.act_time.filter(|ms| ms.is_finite() && *ms > 0.0)?;
    // default: no line is set where the history cannot be read, and the act fails on what it reads.
    let before = engine::passing_before(&round.flow, &round.kept, round.run, round.number).ok()?;
    Some((limit_of(line, before), before))
}

/// Runs the act until it ends, or until its own time passes the `limit` ([`act_limit`]), `before` being how many tries
/// failed in passing before it: then it fails in passing, naming the act. Its own time is what the `clock` read: a wait
/// for the other works of its lot or for the project's repository ([`working_in`]) does not count, so that a round is
/// not stopped for what others do.
async fn within(
    acting: impl Future<Output = Result<Done, Failed>>,
    clock: &crate::held::Clock,
    (limit, before): (Duration, u32),
    act: &str,
) -> Result<Done, Failed> {
    tokio::pin!(acting);
    loop {
        let left = limit.saturating_sub(clock.run());
        if left.is_zero() {
            let why = format!(
                "the {act} did not end within {} on its try number {}, the line of what the rounds of its cell took \
                 before, widened by one line for each try before it, and was stopped",
                limit_said(limit),
                before + 1
            );
            return Err(Failed {
                stopped_after: Some(limit),
                ..Failed::passing(why)
            });
        }
        tokio::select! {
            done = &mut acting => return done,
            () = tokio::time::sleep(left) => {}
        }
    }
}

/// A limit as the stop of a round says it: in milliseconds where it is under ten seconds, so that a line of a few
/// milliseconds reads as what it is, and in whole seconds from there.
fn limit_said(limit: Duration) -> String {
    if limit < Duration::from_secs(10) {
        format!("{} milliseconds", limit.as_millis())
    } else {
        format!("{} seconds", limit.as_secs())
    }
}

/// Holds the project's repository for a round of an act, once those that asked for it before have let it go, the round's
/// clock not running while it waits ([`Stop::waiting`]): as main moves, each open work looks at it at once, and the last
/// of them would be stopped at its line for the time the others took. The wait ends, as every holder lets go: it runs only
/// programs that are each stopped at a limit ([`git::LIMIT`] for git), and a round of an act that has a line is stopped
/// at it besides.
async fn working_in<'r>(repository: &'r Mutex<()>, stop: &Stop) -> MutexGuard<'r, ()> {
    stop.waiting(repository.lock()).await
}

/// Recovers the deadline of a dispatch kept before the check recorded its discovery limit.
pub(crate) async fn restore_dispatch_limits(
    data: &Path,
    project: Option<&str>,
    run: RunId,
    kept: &Work,
    stop: &Stop,
) -> Result<usize, Failed> {
    let legacy: BTreeMap<_, _> = kept
        .check_recovery
        .without_limit(run)
        .filter_map(|place| {
            let entry = kept.check_ci.get(&(place.run, place.at))?;
            let work::CheckCiOperation::Dispatch { workflow, call, .. } = &entry.operation else {
                return None;
            };
            let asking = crate::host::EarlyRun {
                workflow: workflow.clone(),
                call: call.clone(),
            };
            stop.unlisted_dispatch(&asking)
                .filter(|dispatch| dispatch.limit.is_none())?;
            let source = kept
                .launch_of(entry.at)
                .map(|launch| (launch, kept.applied_of(entry.at)));
            Some((asking, source))
        })
        .collect();
    let Some(project) = project.filter(|_| legacy.values().any(Option::is_some)) else {
        return Ok(legacy.len());
    };
    let project = project.to_owned();
    let path = data.join(store::FILE);
    let limits = tokio::task::spawn_blocking(move || {
        #[derive(serde::Deserialize)]
        struct Settings {
            projects: BTreeMap<String, Project>,
        }
        #[derive(serde::Deserialize)]
        struct Project {
            github: Option<crate::settings::GitHub>,
        }
        let mut cache = BTreeMap::new();
        let mut limits = Vec::new();
        for (asking, source) in legacy {
            let limit = if let Some((launch, applied)) = source {
                match cache.entry((launch, applied)) {
                    std::collections::btree_map::Entry::Occupied(entry) => *entry.get(),
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        let text = store::Store::read_launch_settings(&path, launch, applied)
                            .map_err(|why| Failed::passing(format!("Could not read the dispatch's settings: {why}")))?;
                        let limit = if let Some(text) = text {
                            let settings: Settings = toml::from_str(&text).map_err(|_| {
                                Failed::refused("Could not interpret the GitHub settings kept for the merge dispatch.")
                            })?;
                            settings
                                .projects
                                .get(&project)
                                .and_then(|project| project.github.as_ref())
                                .map(|github| Duration::from_secs(60u64.saturating_mul(github.start_minutes)))
                        } else {
                            None
                        };
                        *entry.insert(limit)
                    }
                }
            } else {
                None
            };
            limits.push((asking, limit));
        }
        Ok::<_, Failed>(limits)
    })
    .await
    .map_err(|why| Failed::passing(format!("Could not restore merge dispatch settings: {why}")))??;
    let mut unavailable = 0;
    for (asking, limit) in limits {
        if let Some(limit) = limit {
            stop.restore_dispatch_limit(&asking, limit);
        } else {
            unavailable += 1;
        }
    }
    Ok(unavailable)
}

/// Forgets the rounds of the work the loop has taken the end of, as its records show them.
pub(crate) fn prune(held: &Held<(WorkNumber, RunId, usize), RoundReply>, round: &Round) {
    let records = &round.kept.records;
    held.prune(|(work, run, number)| *work == round.work && records.rounds_of(*run).1 >= *number);
}

impl<H: Host> Rounds for Acts<H> {
    fn give(&self, round: Round, reply: RoundReply) {
        prune(&self.inner.held, &round);
        let key = (round.work, round.run, round.number);
        let teller = reply.teller();
        let saying = reply.saying(round.number);
        let hosting = reply.hosting();
        let Some(stop) = self.inner.held.hold(key, reply) else {
            return;
        };
        let mut stop = (stop.saying(saying).hosting(hosting))
            .test_time(round.lines.test_time)
            .known_tests(round.known_tests.clone())
            .suites(round.lines.suites.clone())
            .workflow_times(round.lines.workflow_times.clone())
            .known_on_main(round.lines.on_main.clone())
            .built_on_machine(round.lines.built_on.clone())
            .began(began(&round));
        if matches!(round.cell.act.as_deref(), Some("check" | "whole" | "reach")) {
            stop = if self.inner.host.recovers_check_dispatches() {
                stop.indexed_check_ci(round.run, round.number, round.cell.id.clone(), round.kept.clone())
            } else {
                stop.check_ci(round.run, round.number, &round.kept)
            };
        }
        let watched = Watched {
            list: lot_version(&round),
            keeps: stop.keeper(),
            stopping: false,
            relisted: false,
        };
        self.inner.watched().insert(key, watched);
        let inner = self.inner.clone();
        // A cell with no act is an agent's and has no such line; the act goes with its limit, for the words of a stop.
        let limit = act_limit(&round).zip(round.cell.act.clone());
        let clock = stop.clock();
        tokio::spawn(async move {
            // The host's checks can hold many requests. Keep their future off the
            // worker stack, including while setting up a time limit.
            let task = Box::pin(inner.act(&round, &teller, &mut stop));
            let done = match limit {
                Some((limit, act)) => within(task, &clock, limit, &act).await,
                None => task.await,
            };
            match done {
                Ok(Done::HandsIn(mut came)) => {
                    // The time the round waited for the other works of its lot and for the repository is kept with its
                    // end, so that the history of its cell takes the round's time without it.
                    let waited = clock.waited_ms();
                    came.waited = (waited > 0).then_some(waited);
                    inner
                        .finish_round(&round, &teller, &stop, || {
                            if let Some(reply) = inner.held.take(key) {
                                reply.ended(*came, Spent::NOTHING);
                            }
                        })
                        .await;
                }
                Ok(Done::Stopped) => {
                    inner
                        .finish_round(&round, &teller, &stop, || {
                            if let Some(reply) = inner.held.take(key) {
                                reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
                            }
                        })
                        .await;
                }
                Err(failed) => {
                    // The network to the act's own host is looked at, off the loop.
                    let host = inner.look.clone();
                    // A look that panicked is not taken for a host out of reach: it is said with the failure.
                    let broke = std::sync::Mutex::new(None::<String>);
                    let look = async || {
                        let host = host?;
                        match looked_at(host).await {
                            Ok(reached) => Some(reached),
                            Err(e) => {
                                // default: a lock poisoned by a panic still holds the whole `Option` it held, which is
                                // all that is read from it.
                                *broke.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(e);
                                Some(false)
                            }
                        }
                    };
                    let (kind, hindrance) = failing::kind(&failed, look).await;
                    // default: a lock poisoned by a panic still holds the whole `Option` it held, which is all that is
                    // read from it.
                    let broke = broke.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
                    let failed = match broke {
                        Some(e) => Failed {
                            why: format!("{}\n(the look at the host failed: {e})", failed.why),
                            ..failed
                        },
                        None => failed,
                    };
                    inner
                        .finish_round(&round, &teller, &stop, || match inner.held.fail(key) {
                            // An act of the engine's takes no cost and no tokens, failed or not.
                            Some(Failing::Fail(reply)) => {
                                let stopped = (failed.stopped_after).map(|limit| limit.as_millis() as u64);
                                reply.act_failed(kind, hindrance, stopped, failed.why)
                            }
                            Some(Failing::End(reply)) => reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING),
                            None => {}
                        })
                        .await;
                }
            }
        });
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        prune(&self.inner.held, &round);
        let key = (round.work, round.run, round.number);
        let mut watching = self.inner.watched();
        if let Some(watched) = watching.get_mut(&key) {
            watched.keeps.store(follows(&round), Ordering::SeqCst);
            watched.relisted |= round.cell.act.as_deref() == Some("check") && lot_version(&round) != watched.list;
            if watched.stopping {
                return;
            }
            watched.stopping = true;
        }
        if let Some((reply, was_given)) = self.inner.held.stopped(key, reply) {
            if !was_given && round.cell.act.as_deref() == Some("check") && check_was_relisted(&round) {
                let inner = self.inner.clone();
                let teller = reply.teller();
                let stop = Stop::never().hosting(reply.hosting());
                let stop = if inner.host.recovers_check_dispatches() {
                    stop.indexed_check_ci(round.run, round.number, round.cell.id.clone(), round.kept.clone())
                } else {
                    stop.check_ci(round.run, round.number, &round.kept)
                };
                tokio::spawn(async move {
                    inner.cancel_whole(inner.host.as_ref(), &round, &stop).await;
                    Inner::<H>::observe_cancellation(&round, &teller, &stop);
                    reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
                });
            } else {
                reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
            }
        }
    }

    fn release(&self, release: Release, reply: ReleaseReply) {
        let inner = self.inner.clone();
        tokio::spawn(async move {
            match inner.release(&release).await {
                Ok(()) => reply.released(),
                // Said to the owner as the engine's pause of the ended work; letting it on tries again.
                Err(why) => reply.failed(why),
            }
        });
    }

    fn seen(&self, of: OfWork) -> Pin<Box<dyn Future<Output = Result<Seen, String>> + Send + '_>> {
        Box::pin(self.inner.seen(of))
    }

    // The acts keep one project's repository, whatever name the loop asks by.
    fn open_pulls(&self, _: &str) -> Pin<Box<dyn Future<Output = Result<Option<Vec<OpenPull>>, String>> + Send + '_>> {
        Box::pin(async move {
            let pulls = self.inner.host.open_pulls().await?;
            Ok(self.inner.assign_pull_branches(pulls))
        })
    }

    fn work_pulls(&self, _: &str, work: WorkNumber) -> Pin<Box<dyn Future<Output = service::PullsSaid> + Send + '_>> {
        Box::pin(async move {
            let branch = git::branch_name(work, &self.inner.tag);
            let pulls = self.inner.host.open_branch_pulls(&branch).await?;
            Ok(self.inner.assign_pull_branches(pulls))
        })
    }

    // The acts keep one project's repository, whatever name the loop asks by.
    fn close_pull(
        &self,
        _: &str,
        number: u64,
        said: String,
    ) -> Pin<Box<dyn Future<Output = service::PullClosedSaid> + Send + '_>> {
        Box::pin(async move { self.inner.host.close_pull(number, &said).await })
    }

    // The acts keep one project's repository, whatever name the loop asks by; a branch named as this installation names
    // a work's is that work's.
    fn branches(&self, _: &str) -> Pin<Box<dyn Future<Output = service::BranchesSaid> + Send + '_>> {
        Box::pin(async move {
            let tag = &self.inner.tag;
            let listed = self.inner.host.branches().await;
            listed.map(|listed| {
                listed.map(|listed| {
                    (listed.into_iter())
                        .map(|(name, commit)| service::HostBranch {
                            work: git::work_of(&name, tag),
                            name,
                            commit,
                        })
                        .collect::<Vec<_>>()
                })
            })
        })
    }

    // What the host says is as the acts keep one project's repository: a failure it only gave for now says so, as the acts
    // wait it out, and the words of a command that gave no answer are read for the network's.
    fn pull_merged(&self, _: &str, number: u64) -> Pin<Box<dyn Future<Output = PullMergedSaid> + Send + '_>> {
        Box::pin(async move {
            (self.inner.host.pull_merged(number).await).map_err(|failed| failing::unasked(failing::told(failed)))
        })
    }

    fn changes(&self, of: OfWork) -> Pin<Box<dyn Future<Output = Result<Option<Changes>, String>> + Send + '_>> {
        Box::pin(async move {
            let inner = &self.inner;
            let place = git::place(&inner.data, &inner.tag, of.work);
            (inner.known)
                .changed(&inner.project, &inner.host.kept_main(), of.work, &place)
                .await
        })
    }

    fn diff(
        &self,
        of: OfWork,
        path: String,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Diff>, String>> + Send + '_>> {
        Box::pin(async move {
            let inner = &self.inner;
            let place = git::place(&inner.data, &inner.tag, of.work);
            let main = inner.host.kept_main();
            (inner.known)
                .diff(&inner.project, &main, (of.work, &place), &path)
                .await
        })
    }
}

impl<H: Host> Inner<H> {
    fn watched(&self) -> std::sync::MutexGuard<'_, BTreeMap<(WorkNumber, RunId, usize), Watched>> {
        // default: a lock poisoned by a panic still holds whole entries, as each change is one insert or remove.
        self.watched.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Cancels the runs the round asked for of the whole check of its lot, those it follows not among them.
    async fn cancel_whole(&self, host: &impl Host, round: &Round, stop: &Stop) {
        if let Err(why) = crate::host::cancel_tracked(host, stop).await {
            engine_log::say!(
                "the runs of the lot {} was in were not cancelled: {}",
                round.work,
                why.why
            );
        }
        let refs: std::collections::BTreeSet<_> = stop
            .prefix_history()
            .into_iter()
            .filter_map(|lot| {
                let place = lot.works.iter().position(|work| *work == round.work.0)?;
                let tail = git::branch_name(WorkNumber(lot.tail_work), &self.tag);
                Some(crate::host::github::search_branch(
                    &tail,
                    Asking::Round(lot.tail_run, 1),
                    place,
                ))
            })
            .collect();
        for reference in refs {
            host.drop_prefix_branch(&reference).await;
        }
    }

    /// Hands in while holding the same lock that records a stop. A replacement recorded before the reply keeps
    /// the round under way until cleanup finishes, so the replacement check cannot begin while it is still cleaning up.
    async fn finish_round(&self, round: &Round, teller: &Teller, stop: &Stop, hand_in: impl FnOnce()) {
        let key = (round.work, round.run, round.number);
        {
            let mut watched = self.watched();
            if !watched.get(&key).is_some_and(|watched| watched.relisted) {
                watched.remove(&key);
                Self::observe_cancellation(round, teller, stop);
                hand_in();
                return;
            }
        }
        self.cancel_whole(self.host.as_ref(), round, stop).await;
        Self::observe_cancellation(round, teller, stop);
        let mut watched = self.watched();
        watched.remove(&key);
        if let Some(reply) = self.held.take(key) {
            reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
        }
    }

    fn observe_cancellation(round: &Round, teller: &Teller, stop: &Stop) {
        let problems = stop.cancellation_problems();
        if !problems.is_empty() {
            teller.work_observation(
                format!("Could not cancel all workflows for {}", round.work),
                format!(
                    "Merge check run {}, round {}.\n{}",
                    round.run.0,
                    round.number,
                    problems.join("\n")
                ),
            );
        }
    }

    /// Does the cell's act, and gives what it hands in; or why it could not, with the kind of its cause where the act
    /// knows it.
    async fn act(&self, round: &Round, teller: &Teller, stop: &mut Stop) -> Result<Done, Failed> {
        // default: a cell with no act gives an empty name, which the `other` arm refuses as "the engine has no act
        // named".
        let act = round.cell.act.as_deref().unwrap_or_default();
        let outputs = outputs(&round.flow, round);
        // The declaration as it is as the act begins: what it gives is read once for the whole act.
        let protecting = self.protecting.get();
        let project = &self.project;
        let words = &self.words;
        let place = git::place(&self.data, &self.tag, round.work);
        let about = about(&round.flow, &round.kept)?;
        let name = name(&round.flow, &round.kept, round.work, &project.commits)?;
        let branch = Branch {
            work: round.work,
            item: round.item.number,
            title: &name,
            about: &about,
            place: &place,
            continues: round.item.continues.as_ref(),
            batch: round.flow.root == Some(flow::Root::Batch),
        };
        // What an act reads of the work's branch is no round's commit: it is written from outside.
        let read_with = branch::Reading {
            tree: protecting.tree.clone(),
            main: self.host.kept_main(),
            paths: protecting.listed(),
            identity: self.project.identity.clone(),
        };
        let looking = || Looking::of(&round.flow, &round.kept, read_with.clone(), Some(round.run));
        // What a testing round of the work changed outside the tests and the engine has not taken back is taken back
        // before the act starts: no act reads or merges a branch that holds it.
        if !work::restores::owed(&round.kept).is_empty() {
            let of_work = self.turns.of(round.work);
            let _turn = tokio::select! {
                held = of_work.lock_owned() => held,
                () = stop.told() => return Ok(Done::Stopped),
            };
            let main = self.host.kept_main();
            let restoring = crate::restoring::Restoring {
                project,
                place: &place,
                main: &main,
                tests: &protecting.tests,
                whose: crate::commit_lines::Whose {
                    item: round.item.number,
                    work: round.work,
                },
                teller,
            };
            let made = restoring.owed(&round.kept).await;
            // The files named are what the lock step says it waits for, none once each is made.
            self.turns
                .owes(round.work, made.as_ref().err().map(|unmade| unmade.files.clone()));
            made.map_err(|unmade| Failed::from(unmade.said(&round.flow.waits.paused)))?;
        }
        // The round is told once the host has answered a request of the act.
        let host = Answering::new(self.host.clone(), teller.clone());
        if matches!(act, "whole" | "check" | "enter") {
            let unavailable =
                restore_dispatch_limits(&self.data, round.item.project.as_deref(), round.run, &round.kept, stop)
                    .await?;
            if unavailable > 0 {
                teller.work_observation(
                        format!("Original merge dispatch settings unavailable for {}", round.work),
                        format!(
                            "Merge check run {}, round {} could not recover the original settings of {unavailable} \
                             unresolved dispatches. If the regular listing misses one, the current limit gives the deadline \
                             for its dated lookup.",
                            round.run.0, round.number,
                        ),
                    );
            }
        }
        match act {
            "prepare_completion" | "check_completion" | "complete_unchanged" => {
                let words = words.completion.as_ref().ok_or("the completion words are missing")?;
                match act {
                    "prepare_completion" => completion::prepare(round, project, &outputs, words),
                    "check_completion" => {
                        self.check_completion(round, &place, &outputs, words, teller, stop)
                            .await
                    }
                    _ => {
                        self.complete_unchanged(round, &place, &outputs, words, teller, stop)
                            .await
                    }
                }
            }
            "land" => Box::pin(self.land(round, &branch, teller, stop)).await,
            "gather" => Box::pin(self.gather(round, &host, &branch, stop)).await,
            "whole" => Box::pin(self.whole(round, &host, &branch, teller, stop)).await,
            "ahead" => self.run_ahead(round, &host, &branch, &outputs, stop).await,
            "precheck" => self.run_precheck(round, &host, &branch, &outputs, stop).await,
            "start" => {
                let started = start(project, &host, &branch, &self.repository, stop).await?;
                looking().tell(&started.place, teller, false).await?;
                let (reference, worktree) = (started.place.reference(), started.place.dir.display().to_string());
                let mut parts = vec![
                    ("branch", reference.as_str()),
                    ("worktree", worktree.as_str()),
                    ("from", started.from.as_str()),
                    ("main", project.main.as_str()),
                ];
                let continues = branch.continues.map(store::Continues::said);
                let text = match &continues {
                    Some(continues) => {
                        parts.push(("continues", continues.as_str()));
                        &words.start.continued
                    }
                    None => &words.start.text,
                };
                let content = fill(text, &parts);
                Ok(Done::HandsIn(Box::new(Came::hands_in(prose(&outputs, &content)))))
            }
            "place" => {
                let placed = make_place(project, &host, &place, &self.repository, stop).await?;
                // The design tree is read from the directory as the work's branch is read after `start`.
                looking().tell(&placed.place, teller, false).await?;
                let content = placed_in(&placed, &project.main, &words.place);
                Ok(Done::HandsIn(Box::new(Came::hands_in(prose(&outputs, &content)))))
            }
            "check" | "enter" => {
                // The check reads the branch for its round, and holds the work's head to what the judges that take it
                // dealt with, as the flow's graph finds them.
                let mut looking = looking();
                let reviewed = branch::reviewed(&round.flow, &round.kept, &round.cell.id)?;
                let wrote = |block: BlockId, content: String| teller.outside_wrote_for_round(block, content);
                let mut gate = Gate {
                    branch: &mut looking,
                    wrote: &wrote,
                    reviewed: reviewed.as_deref(),
                    judged: Some((&round.flow, &round.cell.id)),
                    protecting: &protecting,
                    work: &round.kept,
                    holds: round.item.holds_before_merge,
                    tree: &words.tree,
                };
                let asking = Asking::Round(round.run, round.number);
                // The commit the check makes is dated by when its run began, so that each round of the run makes the
                // same one.
                let Some(at) = run_began(round) else {
                    return Err(Failed::refused(format!(
                        "the work's records hold no time for the first round of the check's run {}, which the commit it \
                         makes to be landed is dated by",
                        round.run.0
                    )));
                };
                // The round reads main at the head the check is made against, which it is told of, so that main's
                // block at that head runs the check no more. Whether the records the round was given already say it is
                // what a conflict with it is judged by.
                let main_at = main_at(&round.flow, &project.main);
                let reads = |head: &str, fresh: bool| {
                    let Some((block, said)) = main_at(head) else {
                        return false;
                    };
                    let latest = decide::latest_version(&round.kept.records, &block, None);
                    // default: a version that cannot be read is not known to say this, so it is written.
                    let kept = latest.and_then(|at| round.kept.content(&block, at).ok().flatten());
                    let new = kept.is_none_or(|kept| *kept != *said);
                    teller.adopted_main(
                        round.number,
                        block,
                        said,
                        round.item.project.as_deref().filter(|_| fresh),
                    );
                    new
                };
                stop.set_early(ahead::kept(round, words.ahead.as_ref())?);
                // A work listed in a lot of more than one takes its step in it; one alone is checked by itself.
                let listed = if act == "enter" {
                    None
                } else {
                    lot::list_of(&round.flow, &round.kept)?
                };
                let list = listed.as_ref().map(|(_, list)| list.as_slice());
                let in_lot = self.lots.place(lot::Act::Check, list, round.work);
                let failed_whole = lot::failed_whole(in_lot.as_ref(), stop);
                let mut landing = None;
                let checked = if act == "enter" {
                    Box::pin(check_lot(
                        project,
                        &host,
                        &branch,
                        &self.repository,
                        (asking, at, stop, &reads),
                        &words.check,
                        &mut gate,
                        None,
                        Some(&mut landing),
                    ))
                    .await
                } else {
                    match precheck::followed(round)? {
                        None => {
                            check(
                                project,
                                &host,
                                &branch,
                                &self.repository,
                                (asking, at, stop, &reads),
                                &words.check,
                                &mut gate,
                                in_lot.as_ref(),
                            )
                            .await
                        }
                        Some(followed) => {
                            self.check_following(
                                (round, &followed, &failed_whole),
                                &host,
                                &branch,
                                (asking, at, stop, &reads),
                                &mut gate,
                                in_lot.as_ref(),
                            )
                            .await
                        }
                    }
                };
                match checked {
                    Ok(Some(checked)) => {
                        // The read of the work's head works out merges, which runs the merge drivers the configuration
                        // names, and the host's verdict may have taken long: the configuration is refused again first.
                        git::configuration(project, &place).await?;
                        looking.tell(&place, teller, false).await?;
                        // The question of the hold is all a check that asks it hands in: nothing it found of the
                        // work, and no cell of an agent to deal with it.
                        if let Some(hold) = checked.hold {
                            return Ok(Done::HandsIn(Box::new(Came {
                                engine: vec![hold],
                                ..Came::hands_in(Vec::new())
                            })));
                        }
                        let mut handed = checked_in(&outputs, &checked, &project.main, &words.check)?;
                        if act == "enter" && checked.failed.is_none() {
                            let landing = landing.ok_or_else(|| Failed::refused("The entry has no landing"))?;
                            handed[0].content = driver::mq::encode(&driver::mq::Admission {
                                member: driver::mq::Member {
                                    work: round.work.0,
                                    item: branch.item.0,
                                    head: checked.commit.clone(),
                                    entry: handed[0].block.to_string(),
                                },
                                // default: the host's words always have a first line, and a name left empty shows.
                                name: landing.message.lines().next().unwrap_or("").into(),
                            });
                        }
                        // A check that holds the work waits for main to move: the work waits for main, not the owner. One
                        // that left its lot waits for a list of its own.
                        let left = (checked.lot.as_ref()).is_some_and(|lot| lot.left.is_some());
                        let waits_for = match listed {
                            Some((block, _)) if left => Some(block),
                            _ => checked.held.as_ref().and_then(|_| main_block(&round.flow)),
                        };
                        Ok(Done::HandsIn(Box::new(Came {
                            engine: checked.asks.into_iter().chain(checked.asks_owner).collect(),
                            protected_reasons: checked.reasons,
                            said: Box::new(Said {
                                observations: checked.observations.into_iter().map(Into::into).collect(),
                                ..Said::default()
                            }),
                            waits_for,
                            ..Came::hands_in(handed)
                        })))
                    }
                    Ok(None) => Ok(Done::Stopped),
                    Err(why) => Err(why),
                }
            }
            "reach" => {
                // Use the versions the walk chose, even if main or the branch moved during the run.
                let started = round.kept.records.started_of(round.run).ok_or("missing reach run")?;
                let input = |source: &str| -> Result<_, Failed> {
                    let (id, _) = round
                        .flow
                        .blocks
                        .iter()
                        .find(|(_, b)| b.writers.outside.as_deref() == Some(source))
                        .ok_or_else(|| format!("missing reach input {source}"))?;
                    let at = started
                        .basis
                        .get(id)
                        .copied()
                        .flatten()
                        .ok_or_else(|| format!("missing version of {id}"))?;
                    round
                        .kept
                        .content(id, at)
                        .map_err(|e| e.to_string())?
                        .ok_or_else(|| Failed::refused(format!("missing {id}")))
                };
                let head = input(crate::head::HEAD)?;
                if !git::is_an_id(&head) {
                    return Err(Failed::refused("invalid reach head"));
                }
                let workflows: Vec<String> =
                    serde_json::from_str(&input("reach_declaration")?).map_err(|e| e.to_string())?;
                let asking = Asking::Round(round.run, round.number);
                // Keep the hosted workflow's future off the stack of every other act.
                let Some(verdict) = Box::pin(host.reach(&branch, &head, &workflows, asking, stop)).await? else {
                    return Ok(Done::Stopped);
                };
                Ok(Done::HandsIn(Box::new(Came::hands_in(found_in(
                    &outputs,
                    verdict.failed,
                )))))
            }
            "mergeable" => {
                let kept = self.host.kept_main();
                let tree = (&words.tree, protecting.tree.as_str());
                let main_at = main_at(&round.flow, &project.main);
                let reads = |head: &str| {
                    if let Some((block, said)) = main_at(head) {
                        teller.outside_wrote_for_round(block, said);
                    }
                };
                let found = mergeable(
                    project,
                    &place,
                    (&kept, &reads),
                    &self.repository,
                    stop,
                    &words.check,
                    tree,
                )
                .await?;
                Ok(Done::HandsIn(Box::new(Came::hands_in(found_in(&outputs, found)))))
            }
            "landable" => {
                let kept = self.host.kept_main();
                let checked = passed(&round.flow, &round.kept, &words.check)?;
                // A work's commit in a lot is made on the commits of the works before it, the first on main.
                let listed = lot::list_of(&round.flow, &round.kept)?;
                let beneath = lot::beneath(listed.as_ref().map(|(_, list)| list.as_slice()), round.work);
                let checked = checked.as_deref().map(|checked| (checked, beneath));
                let main_at = main_at(&round.flow, &project.main);
                let reads = |head: &str| {
                    if let Some((block, said)) = main_at(head) {
                        teller.outside_wrote_for_round(block, said);
                    }
                };
                let found = landable(
                    project,
                    checked,
                    (&kept, &reads),
                    &self.repository,
                    stop,
                    &words.landable,
                )
                .await?;
                Ok(Done::HandsIn(Box::new(Came::hands_in(found_in(&outputs, found)))))
            }
            "merge" => {
                // A commit made since the check passed moves the work's head: no round made it, and it is written from
                // outside, so that the review and the check run on it before the merge is tried again. A read that
                // fails fails the round, as the check's does: nothing merges past a head that could not be read.
                let mut looking = looking();
                // The read of the work's head works out merges, which runs the merge drivers the configuration names:
                // the configuration is refused first.
                git::configuration(project, &place).await?;
                let new = looking.read(&place).await?;
                let moved = looking.head_in(&new).map(str::to_string);
                for (block, content) in new {
                    teller.outside_wrote(block, content);
                }
                if let Some(head) = moved {
                    return Err(Failed::passing(fill(&words.merge.unreviewed, &[("head", &head)])));
                }
                let check = round.flow.cells.iter().find(|c| c.act.as_deref() == Some("check"));
                if check.is_some_and(|c| looking.unreviewed_lists(&round.flow, &round.kept, &c.id)) {
                    return Err(Failed::passing(words.merge.unreviewed_reasons.clone()));
                }
                let checked = passed(&round.flow, &round.kept, &words.check)?;
                // A work listed in a lot of more than one lands with the others, by one push: with those the verdict
                // its check passed names, which are fewer than the list's where a later work of the lot failed it.
                let listed = lot::list_of(&round.flow, &round.kept)?;
                let list = listed.as_ref().map(|(_, list)| list.as_slice());
                let verdict = (checked.as_deref()).and_then(|checked| {
                    (round.kept.records.lot_checks.iter()).rfind(|kept| kept.check.commit == checked)
                });
                let together: Option<Vec<WorkNumber>> =
                    verdict.map(|kept| kept.check.works.iter().map(|work| WorkNumber(*work)).collect());
                // default: a check kept before its verdict was kept checked the works its list names.
                let in_lot = self
                    .lots
                    .place(lot::Act::Merge, together.as_deref().or(list), round.work);
                // The rounds of the lot's check are told once the merge is known to be on main, before anything that
                // can still fail: the work may end by what is kept of the merge alone.
                let landed = self.lots.landing_of(list, round.work);
                let merged = match (&in_lot, checked.as_deref()) {
                    (Some(lot), Some(checked)) => {
                        let lot = (lot, &words.merge.lot);
                        merge_in_lot(&host, &branch, checked, &self.repository, lot, &landed, stop).await
                    }
                    _ => merge(&host, &branch, checked.as_deref(), &self.repository, &landed, stop)
                        .await
                        .map(Some),
                };
                // Merged or refused for a moved main, the watches look at main at once.
                self.merged.notify_one();
                self.lined.notify_one();
                let merged = match merged {
                    Ok(Some(merged)) => Ok(merged),
                    // Stopped while it waited for the other works of its lot, as the list changed: it kept no request.
                    Ok(None) => return Ok(Done::Stopped),
                    Err(not) => Err(not),
                };
                let merged = merged_or_failed(merged, &project.main, &words.merge)?;
                // What the check found of the commit it judged holds of the commit the merge landed where the two have
                // the same tree: the merge is kept with both, so that main's new head has what the check found. Where
                // they have not, or cannot be told to have, nothing is kept, and the round says so.
                let mut said = Said::default();
                if let Some(checked) = checked.as_deref() {
                    let slots = [
                        ("main", project.main.as_str()),
                        ("checked", checked),
                        ("commit", merged.as_str()),
                    ];
                    match same_tree(&project.repo, checked, &merged).await {
                        Ok(true) => stop.merged(checked, &merged),
                        Ok(false) => said.observations.push(fill(&words.merge.different_tree, &slots).into()),
                        Err(why) => {
                            let slots = [slots[0], slots[1], slots[2], ("why", why.as_str())];
                            said.observations
                                .push(fill(&words.merge.trees_unreadable, &slots).into());
                        }
                    }
                }
                let content = fill(
                    &words.merge.text,
                    &[
                        ("branch", &place.reference()),
                        ("main", &project.main),
                        ("head", &merged),
                    ],
                );
                Ok(Done::HandsIn(Box::new(Came {
                    said: Box::new(said),
                    ..Came::hands_in(prose(&outputs, &content))
                })))
            }
            "deliver" => {
                let content = delivered(&round.item.depends_on, &words.deliver);
                Ok(Done::HandsIn(Box::new(Came::hands_in(prose(&outputs, &content)))))
            }
            "conclude" => {
                let content = words.conclude.text.clone();
                Ok(Done::HandsIn(Box::new(Came::hands_in(prose(&outputs, &content)))))
            }
            "complete" => {
                let content = words.complete.text.clone();
                Ok(Done::HandsIn(Box::new(Came::hands_in(prose(&outputs, &content)))))
            }
            "adopt" => {
                let handed = adopt::adopted(&round.flow, &round.kept, round.run, &words.adopt)?;
                Ok(Done::HandsIn(Box::new(Came::hands_in(handed))))
            }
            other => Err(format!("the engine has no act named {other}").into()),
        }
    }
}

impl<H: Host> Inner<H> {
    /// What the project's repository says of the work beside its records: what it changed, and, of a work that merged
    /// with no pull request kept, the pull request the commit its merge made names at the end of its title, as GitHub
    /// titles the commit of a merge, at the address the host gives it.
    async fn seen(&self, of: OfWork) -> Result<Seen, String> {
        let (repo, main) = (&self.project.repo, self.host.kept_main());
        let place = git::place(&self.data, &self.tag, of.work);
        let changed = self.known.stat(&self.project, &main, (of.work, &place)).await?;
        let merged = (of.merged.as_deref()).and_then(|said| changed::merged_commit(said, &self.words.merge.text));
        // Where the item was ended as merged outside the engine, its pull request is the one it was ended by.
        let named = match (of.outside, merged) {
            (Some(number), _) => Some(number),
            (None, Some(commit)) => self.known.pull_named(repo, &commit).await?,
            (None, None) => None,
        };
        let pull = named.and_then(|number| {
            Some(Pull {
                number,
                url: self.host.pull_at(number)?,
            })
        });
        Ok(Seen { changed, pull })
    }

    /// Lets go of what the acts made for the work, which has ended, holding the repository: the host lets go of what it
    /// holds for it, and its worktrees and temporary directory are taken away. Tried once: what fails is said, and is not tried again unseen.
    async fn release(&self, release: &Release) -> Result<(), String> {
        let place = git::place(&self.data, &self.tag, release.work);
        let name = name(&release.flow, &release.kept, release.work, &self.project.commits)?;
        let branch = Branch {
            work: release.work,
            item: release.item.number,
            title: &name,
            about: "",
            place: &place,
            continues: None,
            batch: release.flow.root == Some(flow::Root::Batch),
        };
        let _held = self.repository.lock().await;
        if release.end == End::Completed {
            git::configuration(&self.project, &place).await?;
            self.check_completion_release(release, &place).await?;
        }
        let ended = match release.end {
            // A work ends as merged too where it only delivers or concludes: it was checked through no pull request.
            End::Merged if release.kept.pulls.is_empty() => Ended::NoPull,
            End::Merged => Ended::Merged(release.kept.merges.last().map(|merged| merged.commit.clone())),
            _ => Ended::Unmerged,
        };
        let removed = async {
            self.host.end(&branch, ended).await?;
            git::remove(&self.project, &place).await
        }
        .await;
        drop(_held);
        self.host.remove_builds(release.work).await;
        removed?;
        crate::tools::remove_work_dir(&crate::tools::work_dir(&self.temp, &self.tag, release.work)).await
    }
}

/// What came of a merge, as the act gives it: main's new head; or, where main moved since the check, a failure in
/// passing, in the words `agents/acts/merge.toml` gives, for the check to run again on main's new head before the merge
/// is tried again; or the failure the host gave.
fn merged_or_failed(
    merged: Result<String, NotMerged>,
    main: &str,
    words: &flow::agents::Merge,
) -> Result<String, Failed> {
    match merged {
        Ok(merged) => Ok(merged),
        Err(NotMerged::Moved { main: head, checked }) => {
            let slots = [("main", main), ("head", head.as_str()), ("checked", checked.as_str())];
            Err(Failed::passing(fill(&words.moved, &slots)))
        }
        Err(NotMerged::Failed(why)) => Err(why),
    }
}

impl<H: Host> Inner<H> {
    /// Looks at main's head every so often and after each merge, saying what each look finds as it finds it, the
    /// repository held: a check tells its round of the head it reads the same way, so that the two are said in the
    /// order they were read, and main's block never goes back to an older head. A look that cannot read the head says
    /// why: it is not taken for a head, nor left unsaid.
    ///
    /// A checkout whose local main an update left behind is said only once the looks have failed at that head for
    /// [`STUCK_INTERVALS`] of the watch with no success between: a time and not a count of looks, as a merge wakes the
    /// watch between its timed looks.
    async fn watch(&self, every: Duration, say: Say, left: Left) {
        let mut stuck = Stuck::default();
        loop {
            {
                let _held = self.repository.lock().await;
                let head = match git::repository_configuration(&self.project).await {
                    Ok(()) => self.host.main().await,
                    Err(why) => Err(why),
                };
                // A look that read no head says nothing of the checkout.
                let read = head.is_ok();
                say(head);
                if read
                    && let Some(due) = stuck.look(
                        self.host.checkout_left(),
                        tokio::time::Instant::now(),
                        every * STUCK_INTERVALS,
                    )
                {
                    left(due);
                }
            }
            tokio::select! {
                () = tokio::time::sleep(every) => {}
                () = self.merged.notified() => {}
            }
        }
    }
}

/// Whether two commits of the repository have the same tree; why where that cannot be told.
async fn same_tree(repo: &std::path::Path, one: &str, other: &str) -> Result<bool, String> {
    let (one, other) = (format!("{one}^{{tree}}"), format!("{other}^{{tree}}"));
    let said = git::said(Git::Read, repo, &["rev-parse", &one, &other]).await?;
    if !said.ok {
        let why = if said.err.trim().is_empty() {
            &said.out
        } else {
            &said.err
        };
        return Err(why.trim().to_string());
    }
    let trees: Vec<&str> = said.out.lines().map(str::trim).collect();
    match trees.as_slice() {
        [first, second] => Ok(first == second),
        _ => Err(format!("git gave {} trees for two commits", trees.len())),
    }
}

/// Merges the work's branch on the host, holding the repository: the host finds a merge made already, and refuses the
/// commit the check passed where main's head is not its first parent ([`Host::merge`]). Before it gives the merge, it
/// reads the head of main, which the merge moved, so that the work that merged ends only once the reference that holds
/// main's head has the merge: a work that waited for it and goes on at once takes main in from that reference. A read that fails fails
/// the merge, which is found made already when it is tried again.
pub(crate) async fn merge(
    host: &impl Host,
    branch: &Branch<'_>,
    checked: Option<&str>,
    repository: &Mutex<()>,
    landed: &(dyn Fn() + Sync),
    stop: &mut Stop,
) -> Result<String, NotMerged> {
    let _held = working_in(repository, stop).await;
    let commit = host.merge(branch, checked, stop).await?;
    landed();
    main_read(host).await?;
    Ok(commit)
}

/// Reads the head of main after a merge, the repository held, so that the reference that holds it has the merge.
async fn main_read(host: &impl Host) -> Result<(), NotMerged> {
    host.main().await.map_err(|why| {
        NotMerged::Failed(Failed::passing(format!(
            "the head of main could not be read after the merge: {why}"
        )))
    })?;
    Ok(())
}

/// Merges the work's branch as one of a lot of more than one, `checked` being the commit the check made and passed on
/// the commits of the works before it in the lot ([`check`]): the lot lands by one push, never forced, which the round
/// of the lot's last work makes ([`Host::land`]). Each round makes its own merge ready, holding the repository
/// ([`Host::ready`]), and waits for every other's, its clock not running ([`Stop::waiting`]); then it keeps its request,
/// and once every request is kept the push is made, and each round settles its own request by what the push answered
/// ([`Host::settle`]). Where one request is not kept, as where its round was stopped or failed before it, no push is
/// made, and each request kept is settled as not landed ([`lot::Landed::Unkept`]). A merge found landed already, as one
/// whose push landed before the engine stopped, is given as merged. A round that waits for the others ends held where
/// the host held another's merge, and gives none where it is stopped first, having kept no request. `words` are the
/// merge's words of a lot.
pub(crate) async fn merge_in_lot(
    host: &impl Host,
    branch: &Branch<'_>,
    checked: &str,
    repository: &Mutex<()>,
    (lot, words): (&lot::InLot, &flow::agents::MergeLot),
    landed: &(dyn Fn() + Sync),
    stop: &mut Stop,
) -> Result<Option<String>, NotMerged> {
    let (gather, at, size) = (&lot.gather, lot.at, lot.list.len());
    // default: each place said is one of the lot's, which a round of the lot took; no other is named.
    let other = |place: usize| lot.list.get(place).map(WorkNumber::to_string).unwrap_or_default();
    let unkept = |by: usize| NotMerged::Failed(Failed::passing(fill(&words.unkept, &[("work", &other(by))])));
    // A hold of this work's merge is taken away as its round is tried again.
    lot.unhold();
    let readied = {
        let _held = working_in(repository, stop).await;
        host.ready(branch, checked, at, stop).await
    };
    let ready = match readied {
        Ok(Readied::Ready(ready)) => ready,
        Ok(Readied::Landed(commit)) => {
            landed();
            let _held = working_in(repository, stop).await;
            main_read(host).await?;
            return Ok(Some(commit));
        }
        // Held by the host, the work's merge holds the others' too, which wait for it: each ends held as it did.
        Err(NotMerged::Failed(failed)) if failed.kind == Some(decide::run::Failure::Held) => {
            lot.hold(&failed);
            return Err(NotMerged::Failed(failed));
        }
        // Main moved since the lot was checked: no work of it lands, and each is checked again, so that a round that
        // waits for this work's merge, which is not tried again before its check, ends as moved too.
        Err(NotMerged::Moved { main, checked }) => {
            gather.moved(&main);
            return Err(NotMerged::Moved { main, checked });
        }
        Err(not) => return Err(not),
    };
    let moved = |main: &str| NotMerged::Moved {
        main: main.to_string(),
        checked: checked.to_string(),
    };
    let mut joined = lot::Joined::of(gather, at, ready.clone());
    lot.take_holds();
    let landing = joined.landing;
    // Every other work's merge is waited for, the clock not running: the round's limit judges its own steps.
    let all_ready = stop.waiting(gather.when(stop, |shared| {
        if let Some((by, failed)) = shared.held.as_ref().filter(|(by, _)| *by != at) {
            return Some(Err(Err((*by, failed.clone()))));
        }
        let landing = &shared.landings[landing];
        match &landing.ended {
            Some(lot::Landed::Unkept(by)) => return Some(Err(Ok(Ok(*by)))),
            Some(lot::Landed::Moved(main)) => return Some(Err(Ok(Err(main.clone())))),
            _ => {}
        }
        (landing.ready.len() == size).then(|| Ok(landing.ready.values().cloned().collect::<Vec<_>>()))
    }));
    let lot_ready = match all_ready.await {
        // Stopped, as the list changed: no request was kept, and the landing ends without a push.
        None => return Ok(None),
        Some(Err(Ok(Ok(by)))) => return Err(unkept(by)),
        Some(Err(Ok(Err(main)))) => return Err(moved(&main)),
        Some(Err(Err((by, failed)))) => {
            let held = failed.said(|why| fill(&words.held, &[("work", &other(by)), ("why", &why)]));
            return Err(NotMerged::Failed(held));
        }
        Some(Ok(lot_ready)) => lot_ready,
    };
    // The request is kept before the push: one the engine did not keep is not sent, so that a request in flight is
    // always known to be.
    if let Some((number, url)) = &ready.pull
        && !stop.merge_sent(*number, checked).await
    {
        return Err(NotMerged::Failed(Failed::passing(format!(
            "the engine did not keep the request to merge the pull request {url}, so it was not sent"
        ))));
    }
    joined.kept();
    // Every other request is waited for, the clock not running; no round leaves the landing before it says whether it
    // kept its request ([`lot::Joined`]), so that the wait ends.
    let every_kept = gather.until(|shared| {
        let landing = &shared.landings[landing];
        if let Some(ended) = &landing.ended {
            return Some(Some(ended.clone()));
        }
        (landing.kept.len() == size && landing.kept.values().all(|kept| *kept)).then_some(None)
    });
    let ended = match stop.waiting(every_kept).await {
        Some(ended) => ended,
        None if lot.last() => {
            joined.pushing();
            let pushed = {
                let _held = working_in(repository, stop).await;
                joined.sending();
                host.land(&lot_ready).await
            };
            joined.pushed(pushed)
        }
        // The push is waited for as the round's own once it is made: a push that does not end stops every round of the
        // lot at its line. The last round's wait for the repository before it is no round's own time.
        None => {
            let made = |shared: &lot::State| {
                let landing = &shared.landings[landing];
                (landing.sent || landing.ended.is_some()).then_some(())
            };
            stop.waiting(gather.until(made)).await;
            gather.until(|shared| shared.landings[landing].ended.clone()).await
        }
    };
    match ended {
        lot::Landed::Unkept(by) => {
            if let Some((number, _)) = &ready.pull {
                stop.merge_settled(*number, checked, false);
            }
            Err(unkept(by))
        }
        // A landing ends moved only before every work's merge is ready, so no request of it was kept.
        lot::Landed::Moved(main) => Err(moved(&main)),
        // A push whose answer was lost, or that the host failed of its own, says nothing of whether it landed: the next
        // round reads main.
        lot::Landed::Pushed(Err(failed)) => Err(NotMerged::Failed(failed)),
        lot::Landed::Pushed(Ok(pushed)) => {
            let _held = working_in(repository, stop).await;
            let commit = host.settle(branch, &ready, at, &pushed, stop).await?;
            landed();
            main_read(host).await?;
            Ok(Some(commit))
        }
    }
}

/// Makes the work's branch, and its worktree, holding the repository until git names the worktree and not while its
/// files are written ([`git::start`]): from the head of main the host gives, or, where
/// the work's item continues a branch or a pull request and the branch is not made yet, from the head of that
/// ([`Host::continued`]), which is asked of the host only then, so that a start given again finds the branch it made
/// whatever became of what it continued. Where the branch was there already, as a work's that was cancelled and
/// reopened, what the host held for it that the cancel let go is taken up again ([`Host::reopen`]), after the files are
/// written and without the repository, which it does not touch, on every start,
/// worktree or not: a start that failed after the branch was made, or a cancel whose letting go failed after the pull
/// request was closed, leaves it to the next. A worktree there already whose checkout was cut is taken away and made
/// again ([`git::start`]).
pub(crate) async fn start(
    project: &Project,
    host: &impl Host,
    branch: &Branch<'_>,
    repository: &Mutex<()>,
    stop: &Stop,
) -> Result<Started, Failed> {
    let held = working_in(repository, stop).await;
    let place = branch.place;
    // The configuration is refused before the host's reads, a fetch on GitHub, and again by the start itself, just
    // before the worktree is made: making it runs the filters the configuration names, which another work's agent may
    // have written while the host was read.
    git::configuration(project, place).await?;
    let main = host.main().await?;
    let at = match branch.continues {
        Some(continues) if !git::branch_made(project, place).await? => host.continued(continues).await?,
        _ => main.clone(),
    };
    let started = git::start(project, place, &at, &main, held).await?;
    if started.kept {
        host.reopen(branch).await?;
    }
    Ok(started)
}

/// Makes the directory of a work that follows main, holding the repository as [`start`] does: at the head of main the
/// host gives, on no
/// branch ([`git::place_on_main`]); a finished directory there already, as one a `place` that stopped before it said so
/// leaves, is taken as it is, at the commit it holds, and no second is made, and one whose checkout was cut is taken
/// away and made again. The configuration is refused before the host's
/// read, a fetch on GitHub, and again just before the directory is made, as for [`start`]. The commit the directory
/// holds is kept beside it ([`crate::follows::keep`]), so that the first run of the work starts no program to move it
/// where main has not moved since.
pub(crate) async fn make_place(
    project: &Project,
    host: &impl Host,
    place: &git::Place,
    repository: &Mutex<()>,
    stop: &Stop,
) -> Result<git::OnMain, Failed> {
    let held = working_in(repository, stop).await;
    git::configuration(project, place).await?;
    let main = host.main().await?;
    let placed = git::place_on_main(project, place, &main, held).await?;
    crate::follows::keep(&placed.place, &placed.at).await?;
    Ok(placed)
}

/// What `place` writes, in the words of `agents/acts/place.toml`: where the work's directory is, and the commit of main
/// it was made at, `main` being the main branch's name.
fn placed_in(placed: &git::OnMain, main: &str, words: &flow::agents::Place) -> String {
    let worktree = placed.place.dir.display().to_string();
    let slots = [
        ("worktree", worktree.as_str()),
        ("commit", placed.at.as_str()),
        ("main", main),
    ];
    fill(&words.text, &slots)
}

/// What the check tells the head of main it is checked against, as it reads it: whether the records the round was given
/// say another head, or none.
pub(crate) type ReadsMain<'a> = &'a (dyn Fn(&str, bool) -> bool + Sync);

/// What a look tells the head of main it judges against, as it reads it.
pub(crate) type TellsMain<'a> = &'a (dyn Fn(&str) + Sync);

/// What the check tells what it reads of the work's branch, as the outside's word for its round.
pub(crate) type Wrote<'a> = &'a (dyn Fn(BlockId, String) + Sync);

/// What the check holds a work to: the work's head, read of its branch for the check's round, each datum of the branch
/// told to `wrote` as it now stands, against what each cell that judges the work by its head dealt with last
/// ([`branch::reviewed`]), none where the flow has no head; for its change under the protected paths, the paths, the
/// question's words, and the work as it is kept, which says what the owner answered of that change; and the tree's rules
/// the check holds the design tree to.
pub(crate) struct Gate<'a> {
    pub(crate) branch: &'a mut Looking,
    pub(crate) wrote: Wrote<'a>,
    pub(crate) reviewed: Option<&'a [Option<String>]>,
    /// The flow and the check's cell, by which the judges of the lists of changed files are found; none where the check
    /// holds the work to no list.
    pub(crate) judged: Option<(&'a Compiled, &'a CellId)>,
    pub(crate) protecting: &'a Protecting,
    pub(crate) work: &'a Work,
    /// Whether the work's item holds before its merge, which the check waits for an answer for ([`crate::hold`]).
    pub(crate) holds: bool,
    /// The tree's rules, which the files of the design tree are held to.
    pub(crate) tree: &'a flow::agents::Tree,
}

/// Reads the work's branch for the check's round and tells the round each datum of it as it now stands, a new version
/// where none says it: the round consumes the head it judged, so that a version written since its run began runs the
/// check no more. Gives what the read found new.
async fn tell_branch(gate: &mut Gate<'_>, place: &git::Place) -> Result<Vec<(BlockId, String)>, String> {
    let new = gate.branch.read(place).await?;
    for (block, content) in gate.branch.latest() {
        (gate.wrote)(block, content);
    }
    Ok(new)
}

/// The work's head, where the check holds it to what the judges dealt with and one of them dealt last with another
/// head, or with none: the head of a work whose flow has a head, as the gate's last read of the branch left it.
fn unreviewed<'g>(gate: &'g Gate<'_>) -> Option<&'g str> {
    let head = gate.branch.head()?;
    let reviewed = gate.reviewed?;
    reviewed
        .iter()
        .any(|seen| seen.as_deref() != Some(head))
        .then_some(head)
}

/// Checks the work before its merge. What is judged is the commit a merge of the work would land, which the check makes
/// outside the work's branch: neither the branch nor its worktree is changed, and what the worktree holds besides the
/// commits is no part of what is judged. First, holding the repository: the work's head, read of the branch for the
/// round, merges into the head of main the host gives with no conflict ([`merged_tree`], worked out without changing
/// anything). A conflict where main's head or the work's is one the records the round was given do not say is no verdict
/// on the work: both are told to the round, which fails in passing with the conflict, so that the look at whether the
/// work merges ([`mergeable`]) sends it on, counted apart from the check's own failures; where the records say both, the
/// look has had that pair and the conflict stands, so the check fails with it, and counts. Then the work's head is the
/// one each judge that takes it dealt with last ([`Gate`]), which fails the round in passing
/// otherwise, so that the judge runs first on the new head and the check is taken again after it; the merge changes
/// something against main, there being nothing to merge otherwise; and, where the work's change changes the design tree,
/// the tree the merge makes holds the tree's files in their forms ([`tree_faults`]), so that a fault only main and the
/// work together make is found. Then that the owner let merge each file of the merge's change against main under the
/// paths the project protects, which fails the check otherwise, with what the engine asks of the others, and fails it
/// too where the change cannot be looked at ([`crate::protected`]). Then the commit is made, of that tree, as the host
/// says ([`Host::landing`], [`git::land`]), dated `at`, the time the check's run began, so that each round of the run
/// makes the same; and the host's verdict on it, waited for without the repository, as the round of the check that asks
/// finds it, which may hold the work where what failed fails on main as well, and may observe what it found beyond the
/// work. The head of main it is checked against is told to `reads` as it is read, the repository held, so that what the
/// round read is said before any look at main after it. Says why where it could not check, and gives none where it was
/// stopped; what failed is what was found, not a reason to fail.
///
/// A work `lot` lists among others is checked against the head of main the first of the lot's rounds to come read, and,
/// once its gates pass, its commit is made on the commit of the work before it in the lot, where its branch merges onto
/// that commit with no conflict and leaves the design tree in its forms; where it does not, nothing is asked of the
/// host, and the work waits for a list of its own ([`Lotted::left`]). The lot's last work asks the host for the lot's
/// verdict ([`crate::host::lot_verdict`]), and each work takes its share of it ([`lot::Share`]): a work whose commit is
/// not the first that fails, in a lot that fails, gives nothing until it is stopped, as the list changes. The rounds of
/// a lot's check are under way together, as the driver gives them (crate `driver`, `Driver::keeping_check`), so that
/// what one waits for another gives.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn check(
    project: &Project,
    host: &impl Host,
    branch: &Branch<'_>,
    repository: &Mutex<()>,
    (asking, at, stop, reads): (Asking, work::Time, &mut Stop, ReadsMain<'_>),
    words: &CheckWords,
    gate: &mut Gate<'_>,
    lot: Option<&lot::InLot>,
) -> Result<Option<Checked>, Failed> {
    let Some(in_lot) = lot.filter(|lot| lot.list.len() >= 3) else {
        return Box::pin(check_lot(
            project,
            host,
            branch,
            repository,
            (asking, at, stop, reads),
            words,
            gate,
            lot,
            None,
        ))
        .await;
    };
    let prefixes = &in_lot.gather.prefixes;
    prefixes.remember(in_lot.at, stop.prefix_history());
    stop.watch_prefixes(prefixes.clone(), in_lot.last());
    if in_lot.last() {
        let _close = crate::host::prefix::Close(prefixes);
        return Box::pin(check_lot(
            project,
            host,
            branch,
            repository,
            (asking, at, stop, reads),
            words,
            gate,
            lot,
            None,
        ))
        .await;
    }

    let (finished, finishing) = watch::channel(false);
    let side = stop.prefix_sender(finishing);
    let (mut checked, mut notes) = tokio::join!(
        async {
            let checked = Box::pin(check_lot(
                project,
                host,
                branch,
                repository,
                (asking, at, stop, reads),
                words,
                gate,
                lot,
                None,
            ))
            .await;
            finished.send_replace(true);
            checked
        },
        Box::pin(start_prefix_completion(host, branch, asking, in_lot, &side)),
    );
    if matches!(checked, Ok(Some(_))) && !stop.was_told() {
        let unused: Vec<_> = stop
            .prefix_calls()
            .into_iter()
            .filter(|(call, dispatch)| !dispatch.adopted && stop.dispatch_commit(call).is_some())
            .map(|(call, _)| call)
            .collect();
        if !unused.is_empty()
            && let Err(why) = host.cancel_ahead(&unused, false, &stop.cleanup()).await
        {
            notes.push(why.why);
        }
        if let Some(branch) = prefixes.reserved_branch(in_lot.at) {
            host.drop_prefix_branch(&branch).await;
        }
    }
    match &mut checked {
        Ok(Some(checked)) => checked.notes.extend(notes),
        // default: the formal outcome is returned intact, and start failures still go to the log.
        _ => {
            for note in notes {
                engine_log::say!("An early completion check for {} could not start: {note}", branch.work);
            }
        }
    }
    checked
}

async fn start_prefix_completion(
    host: &impl Host,
    branch: &Branch<'_>,
    asking: Asking,
    lot: &lot::InLot,
    stop: &Stop,
) -> Vec<String> {
    let chosen = tokio::select! {
        biased;
        () = stop.told() => None,
        chosen = lot.gather.prefixes.selected(lot.at) => chosen,
    };
    let Some(chosen) = chosen else {
        return Vec::new();
    };
    let (main, entries) = lot.gather.read(|state| {
        (
            state.main.clone(),
            state.entries.values().take(lot.at + 1).cloned().collect::<Vec<_>>(),
        )
    });
    let Some(main) = main else {
        return Vec::new();
    };
    match Manifest::new(&main, &entries) {
        Ok(manifest) => {
            host.start_prefix_completion(branch, manifest, asking, &chosen, stop)
                .await
        }
        Err(why) => vec![why.why],
    }
}

/// `entry` takes the landing of a work that enters the queue of batches. Such a work is judged alone on its own base,
/// so it is not merged with main here: a conflict is the batch's.
#[allow(clippy::too_many_arguments)]
async fn check_lot(
    project: &Project,
    host: &impl Host,
    branch: &Branch<'_>,
    repository: &Mutex<()>,
    (asking, at, stop, reads): (Asking, work::Time, &mut Stop, ReadsMain<'_>),
    words: &CheckWords,
    gate: &mut Gate<'_>,
    lot: Option<&lot::InLot>,
    entry: Option<&mut Option<crate::host::Landing>>,
) -> Result<Option<Checked>, Failed> {
    let place = branch.place;
    // The branch is read in the worktree, where the reads of the design tree and of the protected paths run too.
    git::worktree(place)?;
    let (head, main, tree, base) = {
        let _held = repository.lock().await;
        git::configuration(project, place).await?;
        // A work of a lot is checked against the head of main its lot's rounds share, which the first of them to come
        // reads.
        let (main, fresh) = match lot {
            Some(lot) => match lot.gather.read(|shared| shared.main.clone()) {
                Some(main) => (main, false),
                None => {
                    let read = host.main().await?;
                    (lot.gather.set(|shared| shared.main.get_or_insert(read).clone()), true)
                }
            },
            None => (host.main().await?, true),
        };
        let main_new = reads(&main, fresh);
        // The configuration is refused again after the host's read, a fetch on GitHub: what follows works out a merge,
        // which runs the merge drivers the configuration names, and another work's agent may have written it while the
        // host was read.
        git::configuration(project, place).await?;
        if let Some(commit) = answered_from_main(&project.repo, &main, gate.work, stop).await?.landed {
            gate.branch.read(place).await?;
            for (block, content) in gate.branch.latest() {
                (gate.wrote)(block, content);
            }
            return Ok(Some(Checked {
                commit,
                main,
                failed: None,
                held: None,
                by: None,
                made: false,
                notes: Vec::new(),
                observations: Vec::new(),
                asks: None,
                asks_owner: None,
                reasons: Default::default(),
                lot: None,
                hold: None,
                landed: true,
            }));
        }
        let head = git::git(Git::Read, &project.repo, &["rev-parse", &place.reference()]).await?;
        let found = |failed: String| Checked {
            commit: head.clone(),
            main: main.clone(),
            failed: Some(failed),
            held: None,
            by: None,
            made: false,
            notes: Vec::new(),
            observations: Vec::new(),
            asks: None,
            asks_owner: None,
            reasons: Default::default(),
            lot: None,
            hold: None,
            landed: false,
        };
        let (tree, base) = if entry.is_some() {
            let base = git::git(Git::Read, &project.repo, &["merge-base", &main, &head]).await?;
            (head.clone(), base)
        } else {
            match merged_tree(project, &main, &head, words).await? {
                Ok(tree) => (tree, main.clone()),
                Err(conflict) => {
                    let new = tell_branch(gate, place).await?;
                    if main_new || gate.branch.head_in(&new).is_some() {
                        return Err(Failed::passing(conflict));
                    }
                    return Ok(Some(found(conflict)));
                }
            }
        };
        tell_branch(gate, place).await?;
        if let Some(head) = unreviewed(gate) {
            return Err(Failed::passing(fill(&words.found.unreviewed, &[("head", head)])));
        }
        if let Some((flow, cell)) = gate.judged
            && gate.branch.unreviewed_lists(flow, gate.work, cell)
        {
            return Err(Failed::passing(words.found.unreviewed_reasons.clone()));
        }
        if same_tree(&project.repo, &tree, &base).await? {
            let empty = fill(&words.found.empty, &[("main", &project.main), ("head", &main)]);
            return Ok(Some(found(empty)));
        }
        let design = (gate.tree, gate.protecting.tree.as_str());
        if let Some(faults) = tree_faults(project, place, (&main, &head, &tree), design, words).await? {
            return Ok(Some(found(faults)));
        }
        (head, main, tree, base)
    };
    let mut checked = Checked {
        commit: head.clone(),
        main,
        failed: None,
        held: None,
        by: None,
        made: false,
        notes: Vec::new(),
        observations: Vec::new(),
        asks: None,
        asks_owner: None,
        reasons: Default::default(),
        lot: lot.map(|lot| Lotted {
            works: lot.works(&words.lot.between),
            ..Lotted::default()
        }),
        hold: None,
        landed: false,
    };
    if stop.formal_check().is_some() {
        stop.set_check_source(&checked.main);
    }
    // The change the merge makes against main under the protected paths waits for the owner's yes: the host is not
    // asked while it does, nor where it cannot be looked at.
    if let Some(ask) = &gate.protecting.words {
        let (paths, texts) = (&gate.protecting.paths, &gate.protecting.texts);
        let change = {
            let _held = repository.lock().await;
            match file_changes::change(place, &base, &tree, paths).await {
                Ok(mut change) => {
                    let commits = (checked.main.as_str(), base.as_str(), tree.as_str());
                    let words = protected::Asked::of(ask, texts);
                    protected::prepare(place, gate.work, words, commits, &mut change)
                        .await
                        .map(|()| change)
                }
                Err(why) => Err(why),
            }
        };
        let mut change = match change {
            Ok(change) => change,
            Err(why) => {
                checked.failed = Some(fill(&words.found.protected_unreadable, &[("why", &why)]));
                return Ok(Some(checked));
            }
        };
        // A temporary file the work holds is asked about by nobody: the check fails while it is there.
        let temporary = &gate.protecting.temporary;
        let (never, rest) = (change.files.into_iter()).partition(|file| protected::never_merges(temporary, file));
        let never: Vec<file_changes::File> = never;
        change.files = rest;
        let lines = |files: &[&file_changes::File]| {
            let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
            paths.join("\n")
        };
        let mut failed = Vec::new();
        // The check has no return to say why: it asks with what the question that stands says of each file as it is.
        let parts = protected::parted(gate.work, protected::Asked::of(ask, texts), change, &Default::default());
        for (ask, change, asks) in [
            (Some(ask), &parts.answered, &mut checked.asks),
            (texts.question(), &parts.owners, &mut checked.asks_owner),
        ] {
            let Some(ask) = ask else { continue };
            let held = protected::held(gate.work, ask, change);
            // The declaration is judged as the tree the merge makes holds it.
            let notes = protected::notes(gate.protecting.judging.as_ref(), ask, &held, &tree).await;
            *asks = protected::asking(gate.work, ask, change, &Default::default(), &notes);
            if let Some(Question::Asked { reasons, .. }) = &*asks {
                let bare: Vec<&file_changes::File> = (held.iter().copied())
                    .filter(|file| !reasons.contains_key(&file.path))
                    .collect();
                let kept = protected::entries(gate.work, &[ask], &bare, &[], &Default::default(), true)?;
                checked.reasons.extend(kept);
            }
            if !held.is_empty() {
                let places = [("question", ask.name.as_str()), ("files", &lines(&held))];
                failed.push(fill(&words.found.protected, &places));
            }
        }
        if !never.is_empty() {
            let files = lines(&never.iter().collect::<Vec<_>>());
            failed.push(fill(&words.found.temporary, &[("files", &files)]));
        }
        if !failed.is_empty() {
            checked.failed = Some(failed.join("\n\n"));
            return Ok(Some(checked));
        }
    }
    // A work whose item holds before its merge waits for an answer that lets it go on before the host is asked.
    if let Some(words) = &gate.protecting.hold {
        checked.hold = crate::hold::asking(gate.work, words, gate.holds);
        if checked.hold.is_some() {
            return Ok(Some(checked));
        }
    }
    if entry.is_some() {
        // What is asked of the work alone is asked now, as its commits land as they are.
        let identity = project.identity.get();
        if let Err(NotMerged::Failed(failed)) = git::refuses_not_by(&project.repo, &base, &head, &identity).await {
            return Err(failed);
        }
    }
    let landing = host.landing(branch, &checked.main, &head, stop).await?;
    if let Some(entry) = entry {
        *entry = Some(landing);
        return Ok(Some(checked));
    }
    let (main, live_head, live_tree, landing_inputs) = (checked.main.as_str(), head.as_str(), &tree, &landing);
    let design = (gate.tree, gate.protecting.tree.as_str());
    let rebuilt = recovery::rebuild(lot, stop, branch.work, main, live_head, |before, date| async move {
        let candidate_tree = if before == main {
            live_tree.clone()
        } else {
            match onto(project, place, repository, (&before, live_head), design, words).await? {
                Ok(tree) => tree,
                // The ordinary construction reports the conflict in the new lot.
                // default: a conflict cannot reconstruct the original candidate.
                Err(_) => return Ok(None),
            }
        };
        let _held = repository.lock().await;
        Ok(Some(
            git::commit_tree(project, (&before, live_head, &candidate_tree), landing_inputs, date).await?,
        ))
    })
    .await?;
    let Some(rebuilt) = rebuilt else { return Ok(None) };
    let (commit, before) = if let Some(rebuilt) = &rebuilt {
        let _held = repository.lock().await;
        git::keep_landing_commit(project, place, &rebuilt.commit).await?;
        (rebuilt.commit.clone(), rebuilt.parent.clone())
    } else {
        // The commit is made on the preceding work's commit, or on main for the first work.
        let before = match lot {
            Some(lot) if lot.at > 0 => {
                let at_before = lot.at - 1;
                let Some(before) = lot
                    .gather
                    .when(stop, |shared| {
                        shared.entries.get(&at_before).map(|entry| entry.commit.clone())
                    })
                    .await
                else {
                    return Ok(None);
                };
                Some(before)
            }
            _ => None,
        };
        let (before, tree) = match before {
            Some(before) => {
                let design = (gate.tree, gate.protecting.tree.as_str());
                match onto(project, place, repository, (&before, &head), design, words).await? {
                    Ok(tree) => (before, tree),
                    Err(left) => {
                        if let Some(lotted) = &mut checked.lot {
                            lotted.left = Some((before, left));
                        }
                        return Ok(Some(checked));
                    }
                }
            }
            None => (checked.main.clone(), tree),
        };
        let _held = repository.lock().await;
        (
            git::land(project, place, (&before, &head, &tree), &landing, at).await?,
            before,
        )
    };
    checked.commit = commit;
    checked.made = true;
    let entry = LotEntry::new(branch, head, checked.commit.clone());
    // Each work of a lot brings its own early run before its commit, so that the last reads all of them.
    let early = stop.early().map(|early| (*early).clone());
    if let (Some(lot), Some(early)) = (lot, &early) {
        lot.gather.set(|shared| shared.early.insert(lot.at, early.clone()));
    }
    // The verdict and the commit the host judged in full.
    let judged = match lot {
        None => {
            let early: Vec<_> = early.into_iter().collect();
            let commits = std::slice::from_ref(&entry);
            recovery::keep(None, stop, &checked.main, commits, rebuilt.as_ref()).await?;
            ahead::follow(
                host,
                project,
                (repository, place),
                (commits, &checked.main),
                &early,
                stop,
            )
            .await?;
            let judged = lot_verdict(
                host,
                branch,
                std::slice::from_ref(&entry),
                &checked.main,
                (asking, repository),
                stop,
            )
            .await?;
            judged.map(|judged| (judged, checked.commit.clone()))
        }
        Some(lot) => {
            lot.gather.set(|shared| shared.entries.insert(lot.at, entry));
            if lot.last() {
                let entries: Vec<_> = lot.gather.read(|shared| shared.entries.values().cloned().collect());
                let early: Vec<_> = lot.gather.read(|shared| shared.early.values().cloned().collect());
                recovery::keep(Some(lot), stop, &checked.main, &entries, rebuilt.as_ref()).await?;
                ahead::follow(
                    host,
                    project,
                    (repository, place),
                    (&entries, &checked.main),
                    &early,
                    stop,
                )
                .await?;
                if let Asking::Round(tail_run, _) = asking {
                    lot.gather.prefixes.open(work::PrefixCompletion {
                        tail_work: branch.work.0,
                        tail_run,
                        works: lot.list.iter().map(|work| work.0).collect(),
                    });
                }
                let judged = lot_verdict(host, branch, &entries, &checked.main, (asking, repository), stop).await?;
                if let Some(judged) = &judged {
                    lot.gather.set(|shared| {
                        shared.judged = Some(judged.clone());
                        shared.searched = Some((branch.work, asking));
                    });
                }
                judged.map(|judged| (judged, checked.commit.clone()))
            } else {
                lot.gather
                    .when(stop, |shared| {
                        let judged = shared.judged.as_ref()?;
                        let (_, tail) = shared.entries.last_key_value()?;
                        Some((judged.clone(), tail.commit.clone()))
                    })
                    .await
            }
        }
    };
    let Some((judged, last_commit)) = judged else {
        return Ok(None);
    };
    // Where another work's commit is the first that fails, the works before it land without being checked again where
    // the whole check passes their last commit, which the round of that work asks the host to judge.
    let red = judged.red.as_ref().map(|(at, _)| *at);
    // Each round keeps its share of the verdict with its work: which works it was checked with, and how the lot came
    // out. `together` counts the works before a failing one that the whole check passed alone.
    let report = |stop: &Stop, judged_commit: &str, together: Option<usize>| {
        if let Asking::Round(run, _) = asking {
            let mut works: Vec<u64> = match lot {
                Some(lot) => lot.list.iter().map(|work| work.0).collect(),
                None => vec![branch.work.0],
            };
            // default: where no works before a failing one land, the lot's works are all those the verdict is of.
            works.truncate(together.unwrap_or(works.len()));
            let outcome = match together {
                Some(_) => work::LotOutcome::Passed,
                None => judged.outcome(&works),
            };
            stop.lot_checked(work::LotCheck {
                run,
                outcome,
                works,
                commit: checked.commit.clone(),
                judged: judged_commit.to_string(),
                steps: judged.steps,
            });
        }
    };
    let mut completed = None;
    if let (Some(lot), Some(red @ 1..)) = (lot, red)
        && lot.at <= red
    {
        if lot.at + 1 == red {
            let completing = lot::Completing(&lot.gather);
            let (entries, searched) = lot.gather.read(|shared| {
                let entries: Vec<LotEntry> = shared.entries.values().take(red).cloned().collect();
                (entries, shared.searched)
            });
            let judged_red = if let (Some(before), Some(searched)) = (&judged.before, searched) {
                let manifest = Manifest::new(&checked.main, &entries)?;
                let found = Found {
                    last: &judged.last,
                    before,
                    searched,
                };
                let settings = host.check_settings();
                match host
                    .complete(branch, manifest, &settings, found, asking, repository, stop)
                    .await?
                {
                    Completion::Judged(verdict) => Some(*verdict),
                    Completion::Unrun => None,
                    Completion::Stopped => return Ok(None),
                }
            } else {
                None
            };
            completing.0.set(|shared| shared.completed = Some(judged_red));
        }
        // The failing work's share does not wait for that: its round stays open while the works before it land, and
        // the share says that its check has its verdict, so that a message to it no longer stops the round.
        if lot.at == red {
            report(stop, &last_commit, None);
        }
        let Some(said) = stop
            .waiting(lot.gather.when(stop, |shared| shared.completed.clone()))
            .await
        else {
            return Ok(None);
        };
        completed = said;
    }
    // Whether the works before the first failing one land: the whole check passed their last commit.
    let landing = (completed.as_ref()).filter(|verdict| verdict.failed.is_none() && verdict.held.is_none());
    let lands = lot.zip(red).filter(|(lot, red)| lot.at < *red && landing.is_some());
    // The commit judged in full that the work's verdict is of, and the works checked and landed with it.
    let (judged_commit, together) = match (lot, lands) {
        (Some(lot), Some((_, red))) => {
            let before_red = lot
                .gather
                .read(|shared| shared.entries.get(&(red - 1)).map(|e| e.commit.clone()));
            // default: each place before the first failing one made its commit before the lot was judged.
            (before_red.unwrap_or_default(), Some(red))
        }
        _ => (last_commit.clone(), None),
    };
    let red_reported = lot.zip(red).is_some_and(|(lot, red)| lot.at == red && red > 0);
    if !red_reported {
        report(stop, &judged_commit, together);
    }
    let last = lot.is_none_or(lot::InLot::last);
    // default: a work checked alone is the first and last of a lot of one.
    let place = lot.map_or(0, |lot| lot.at);
    let share = match landing.filter(|_| together.is_some()) {
        Some(verdict) => lot::Share::Passed(verdict.clone()),
        None => judged.share(place),
    };
    let verdict = match share {
        lot::Share::Passed(verdict) | lot::Share::Held(verdict) => verdict,
        lot::Share::Failed(verdict) => {
            if let Some(lotted) = &mut checked.lot {
                lotted.red = Some((before, judged.steps));
            }
            // The list is to change as this round hands in, which would stop the merges of the works before it.
            if let Some(lot) = lot.filter(|_| landing.is_some()) {
                let merged = lot.gather.when(stop, |shared| {
                    (0..lot.at).all(|at| shared.merged.contains(&at)).then_some(())
                });
                if stop.waiting(merged).await.is_none() {
                    return Ok(None);
                }
            }
            verdict
        }
        // Another work's commit is the first that fails: the list is to change, which stops this round.
        lot::Share::Waits => {
            stop.told().await;
            return Ok(None);
        }
    };
    if let Some(lotted) = &mut checked.lot {
        if let Some((lot, red)) = lands {
            lotted.works = lot.first_works(red, &words.lot.between);
        }
        lotted.last = Some(judged_commit);
    }
    checked.failed = verdict.failed.clone();
    checked.held = verdict.held.clone();
    checked.by = verdict.by.clone();
    checked.notes = verdict.notes.clone();
    // What the host found beyond the work is told once by each run it is of: the run on the lot's last commit, told by
    // the lot's last work or, where another is the first that fails, by that one, which waits for nothing else; and the
    // run on the last commit of the works before it, told by their last work, or by the first that fails where they do
    // not land.
    // Each with the commit its run judged and, where the run judged more than one work, those works.
    let mut found: Vec<(&Verdict, String, Option<String>)> = Vec::new();
    let several = |count: usize| {
        lot.filter(|_| count > 1)
            .map(|lot| lot.first_works(count, &words.lot.between))
    };
    // default: a work checked alone is a lot of one work.
    let whole = several(lot.map_or(1, |lot| lot.list.len()));
    match (red, lands) {
        (_, Some((lot, red))) => {
            if lot.at + 1 == red {
                found.push((&verdict, checked.commit.clone(), several(red)));
            }
        }
        (Some(red), None) if red == place => {
            found.push((&judged.last, last_commit, whole));
            // Where the works before it land, the last of them tells what their own check found.
            if let (Some(completed), Some(lot)) = (completed.as_ref().filter(|_| landing.is_none()), lot) {
                let before_red = lot
                    .gather
                    .read(|shared| shared.entries.get(&(red - 1)).map(|e| e.commit.clone()));
                // default: each place before the first failing one made its commit before the lot was judged.
                found.push((completed, before_red.unwrap_or_default(), several(red)));
            }
        }
        _ if last => found.push((&verdict, checked.commit.clone(), whole)),
        _ => {}
    }
    for (verdict, commit, works) in found {
        let budgets = budget_observations(words, &commit, &verdict.budgets, works.as_deref());
        for observed in verdict.observations.iter().cloned().chain(budgets) {
            if !checked.observations.contains(&observed) {
                checked.observations.push(observed);
            }
        }
    }
    Ok(Some(checked))
}

/// What the check hands in of the budgets the project gives the steps its commands took, each as an observation: the
/// steps that took longer than their budget, with the lot's works, `lot_works`, where the run judged more than one work,
/// since it ran on the lot's last commit and cannot say which of them made it; and the budgets that match no step of a
/// run that came whole.
fn budget_observations(
    words: &CheckWords,
    commit: &str,
    budgets: &crate::host::Budgets,
    lot_works: Option<&str>,
) -> Vec<String> {
    let mut said = Vec::new();
    if !budgets.over.is_empty() {
        let steps = budgets.over.join("\n");
        let mut text = fill(&words.over_budget, &[("commit", commit), ("steps", &steps)]);
        if let Some(works) = lot_works {
            let lot = fill(&words.over_budget_lot, &[("works", works)]);
            text = format!("{text}\n{lot}");
        }
        said.push(text);
    }
    if !budgets.unmatched.is_empty() {
        let rows = budgets.unmatched.join("\n");
        said.push(fill(&words.budget_unmatched, &[("rows", &rows)]));
    }
    said
}

/// The tree of the merge of the work's head at `head` with `before`, the commit of the works before it in its lot,
/// the work's side first ([`git::merge_of`]); or,
/// where it conflicts there, what keeps it from it, in the words of the check's `lot`, or, where it leaves the design
/// tree's files out of their forms, as [`tree_faults`] says it. Worked out holding the repository, with nothing changed.
async fn onto(
    project: &Project,
    place: &git::Place,
    repository: &Mutex<()>,
    (before, head): (&str, &str),
    design: (&flow::agents::Tree, &str),
    words: &CheckWords,
) -> Result<Result<String, String>, String> {
    let _held = repository.lock().await;
    let tree = match git::merge_of(project, before, head).await? {
        git::Merged::Clean(tree) => tree,
        git::Merged::Conflict(conflict) => {
            let slots = [("files", conflict.files.as_str()), ("kinds", conflict.kinds.as_str())];
            return Ok(Err(fill(&words.lot.conflict, &slots)));
        }
    };
    if let Some(faults) = tree_faults(project, place, (before, head, &tree), design, words).await? {
        return Ok(Err(faults));
    }
    Ok(Ok(tree))
}

/// The tree of the merge of the work's head at `head` with main's head at `main`, the work's side first, worked out
/// with main's attributes and nothing changed ([`git::merge_of`]); or, where they conflict, the conflict, in the words of the check's `found`. The
/// check before the merge and the look at whether the work merges both find it so.
async fn merged_tree(
    project: &Project,
    main: &str,
    head: &str,
    words: &CheckWords,
) -> Result<Result<String, String>, String> {
    Ok(match git::merge_of(project, main, head).await? {
        git::Merged::Clean(tree) => Ok(tree),
        git::Merged::Conflict(conflict) => Err(fill(
            &words.found.conflict,
            &[
                ("main", &project.main),
                ("head", main),
                ("files", &conflict.files),
                ("kinds", &conflict.kinds),
            ],
        )),
    })
}

/// Where the work's change changes the design tree, the faults in the forms of its files in `tree`, the tree the work's
/// head at `head` merged into main's head at `main` makes ([`crate::tree::unformed`]), in the words of the check's
/// `found`; none where it has none, or where the work leaves the tree alone. The work's change is taken from where main
/// and the head last met, so that main's own change to the tree since is not taken for the work's; a name that main and
/// the work each added, or an entry main took out that the work names, is a fault of neither alone, and is found in the
/// tree of the merge. `design` is the tree's rules and its directory. The check before the merge and the look at
/// whether the work merges both find them so.
async fn tree_faults(
    project: &Project,
    place: &git::Place,
    (main, head, tree): (&str, &str, &str),
    (rules, dir): (&flow::agents::Tree, &str),
    words: &CheckWords,
) -> Result<Option<String>, String> {
    let base = crate::head::held(&place.dir, main, head, &project.identity.get()).await?;
    let unformed = crate::tree::unformed(place, &base, dir, rules, tree).await?;
    Ok((!unformed.is_empty()).then(|| {
        let faults = unformed.join("\n");
        fill(
            &words.found.tree_form,
            &[("main", project.main.as_str()), ("faults", faults.as_str())],
        )
    }))
}

/// Looks at the work's branch against main as the host last gave it, as the branch or main moves: what the check before
/// the merge finds of it without the host's workflows, the repository held. Whether the branch merges into main with
/// no conflict ([`merged_tree`]), and, where it merges, whether the tree that merge makes has the design tree's files in
/// their forms ([`tree_faults`]), each found as the check finds it. What it finds is said in the words of the check's
/// `found`; none where the branch merges and the design tree is as it should be. It changes neither the branch, nor the
/// worktree, nor main, and takes no turn of the project's: what is judged is the branch's head, whatever the worktree
/// holds besides it, so that a merge begun and not committed there is no reason to refuse. `kept_main` is the reference
/// that holds main's head as the host last gave it, which the watch of main and the check bring up to date.
pub(crate) async fn mergeable(
    project: &Project,
    place: &git::Place,
    (kept_main, reads): (&str, TellsMain<'_>),
    repository: &Mutex<()>,
    stop: &Stop,
    words: &CheckWords,
    design: (&flow::agents::Tree, &str),
) -> Result<Option<String>, Failed> {
    let _held = working_in(repository, stop).await;
    git::configuration(project, place).await?;
    // Main's head and the branch's, read in one start of git.
    let kept = format!("{kept_main}^{{commit}}");
    let (main, head) = git::two(&project.repo, &kept, &place.reference()).await?;
    reads(&main);
    let tree = match merged_tree(project, &main, &head, words).await? {
        Ok(tree) => tree,
        Err(conflict) => return Ok(Some(conflict)),
    };
    Ok(tree_faults(project, place, (&main, &head, &tree), design, words).await?)
}

/// Looks at whether the commit the check passed lands on main as it is, as main moves or the check passes, the
/// repository held: it does when main's head is its first parent, or, of a commit made on `beneath` commits of the works
/// before it in its lot, the first parent of the first of them; and main holding it already is no fault of it. What
/// it finds, where it does not, is said in the words of the act's `text`; none where it lands or main holds it, or
/// where the flow has no check, so that nothing is checked to land. It changes nothing and reads no remote:
/// `kept_main` is the reference that holds main's head as the host last gave it, which the watch of main and the check
/// bring up to date, so that what is found is what the walk's `main` says. The merge refuses the same commit where main
/// moves after this look; the check then runs again on main's new head, as it does where main moves with no look.
async fn landable(
    project: &Project,
    checked: Option<(&str, usize)>,
    (kept_main, reads): (&str, TellsMain<'_>),
    repository: &Mutex<()>,
    stop: &Stop,
    words: &flow::agents::Landable,
) -> Result<Option<String>, Failed> {
    let Some((checked, beneath)) = checked else {
        return Ok(None);
    };
    let _held = working_in(repository, stop).await;
    let kept = format!("{kept_main}^{{commit}}");
    let main = git::git(Git::Read, &project.repo, &["rev-parse", "--verify", &kept]).await?;
    reads(&main);
    Ok(match git::standing_on(&project.repo, &main, checked, beneath).await? {
        git::Standing::Apart => Some(fill(
            &words.text,
            &[("main", &project.main), ("head", &main), ("checked", checked)],
        )),
        git::Standing::Landed | git::Standing::Next => None,
    })
}

/// What the look at whether the work merges hands in: what it found, in the cell's block; nothing where it found
/// nothing. An empty text over a version that has content is a clearing, which is new to the cell that mended what that
/// version said, and would run it again for nothing (decision meaning-told-by-the-writer).
fn found_in(outputs: &[(BlockId, Option<Vec<String>>)], found: Option<String>) -> Vec<Handed> {
    match found {
        Some(found) => prose(outputs, &found),
        None => Vec::new(),
    }
}

/// The block of the flow the watch of main writes ([`MAIN`]); none where the flow has none.
fn main_block(flow: &Compiled) -> Option<BlockId> {
    let block = (flow.blocks.iter()).find(|(_, block)| block.writers.outside.as_deref() == Some(MAIN));
    block.map(|(id, _)| id.clone())
}

/// What the block of main of the flow says of main's head, as the watch writes it ([`MAIN`]): the block, and its
/// content at each head; none where the flow has no block of main. The compiler refuses a block of main that gives no
/// words for it ([`driver::texts`]).
fn main_at<'a>(flow: &'a Compiled, main: &'a str) -> impl Fn(&str) -> Option<(BlockId, String)> + 'a {
    let block = (flow.blocks.iter()).find(|(_, block)| block.writers.outside.as_deref() == Some(MAIN));
    let says = block.map(|(id, block)| (id, block.writes.must(driver::TEXT)));
    move |head| says.map(|(id, text)| (id.clone(), fill(text, &[("main", main), ("head", head)])))
}

/// What is wrong with the flow for the watch of main, each in words with the file that says what is written there: the
/// text of the block of [`MAIN`] holds the head (`{head}`), which is how the driver tells whether a run of the tests was
/// on the head main has now ([`driver::red_main`]). That the block gives the text is checked as the flow is compiled
/// ([`driver::texts`]). A flow with any of these is not run, whatever carries its works out.
pub fn main_faults(flow: &Compiled) -> Vec<String> {
    let mut faults = Vec::new();
    for (name, block) in (flow.blocks.iter()).filter(|(_, block)| block.writers.outside.as_deref() == Some(MAIN)) {
        if !block.writes.must(driver::TEXT).contains("{head}") {
            faults.push(format!(
                "the flow {}, {}: the block {name} (from {MAIN}): its text must say the head of main, as {{head}}",
                flow.name, block.file
            ));
        }
    }
    faults
}

/// What is wrong with the flow for the acts, each in words with the cell: the cell of `check` has one choice among its
/// outputs, and it offers the values the check writes; so does the cell of `precheck`, with its own values; the cells of `start`, `mergeable`, `merge`, `deliver`,
/// `conclude`, `complete` and `adopt` have no choice among their outputs, since they have no outcome to choose; and
/// the cell of `adopt` watches one block, writes one, and has as its condition one test of an answer that reads the block it
/// watches (module `adopt`); and a flow whose work follows main has what the directory that follows main needs, and
/// nothing that needs a branch (`crate::follows::faults`). A flow with any of these is not run with the real
/// carriers.
pub fn faults(flow: &Compiled, values: &CheckValues) -> Vec<String> {
    let (passed, failed) = (&values.passed, &values.failed);
    let mut faults = Vec::new();
    for cell in &flow.cells {
        let Some(act) = cell.act.as_deref() else {
            continue;
        };
        let outputs = flow
            .flow
            .place(&cell.id)
            // default: every cell of a compiled flow has a place and its outputs name blocks the compiler checked, a
            // block with no values is legally not a choice, and the `_` arms report a fault or mean no choice and no
            // fault.
            .map_or(&[][..], |p| &flow.flow.cells()[p].outputs);
        let choices: Vec<(&BlockId, &Vec<String>)> = (outputs.iter())
            .filter_map(|block| Some((block, flow.blocks.get(block)?.values.as_ref()?)))
            .collect();
        let at = format!("the flow {}, cell {} (act {act})", flow.name, cell.id);
        match act {
            "check" | "enter" | "check_completion" => match choices.as_slice() {
                [(block, values)] if !(values.iter().any(|v| v == passed) && values.iter().any(|v| v == failed)) => {
                    faults.push(format!("{at}: its choice {block} must offer {passed} and {failed}"));
                }
                [_] => {}
                _ => faults.push(format!(
                    "{at}: it must have one choice among its outputs, offering {passed} and {failed}, and has {}",
                    choices.len()
                )),
            },
            "precheck" => match choices.as_slice() {
                [(_, values)] if precheck::VALUES.iter().all(|value| values.iter().any(|v| v == value)) => {}
                _ => faults.push(format!(
                    "{at}: it must have one choice among its outputs, offering {}",
                    precheck::VALUES.join(", ")
                )),
            },
            "gather" | "whole" | "land" => {}
            _ if !choices.is_empty() => {
                let names: Vec<String> = choices.iter().map(|(b, _)| b.to_string()).collect();
                faults.push(format!(
                    "{at}: it writes no choice, and has {} among its outputs",
                    names.join(", ")
                ));
            }
            _ => {}
        }
        if act == "adopt"
            && let Some(walked) = flow.flow.place(&cell.id).map(|p| &flow.flow.cells()[p])
        {
            faults.extend(
                adopt::faults(flow, walked)
                    .into_iter()
                    .map(|fault| format!("{at}: {fault}")),
            );
        }
    }
    faults.extend(crate::follows::faults(flow));
    faults
}

/// What `deliver` writes: that the item is delivered, and the items it was made of, by their numbers in order.
fn delivered(made_of: &[ItemNumber], words: &Deliver) -> String {
    let numbers: Vec<String> = made_of.iter().map(ToString::to_string).collect();
    match numbers.as_slice() {
        [] => words.none.clone(),
        [one] => fill(&words.one, &[("item", one)]),
        [first @ .., last] => fill(&words.many, &[("items", &first.join(&words.between)), ("last", last)]),
    }
}

/// The cell's outputs, each with its values where it is a choice.
fn outputs(flow: &Compiled, round: &Round) -> Vec<(BlockId, Option<Vec<String>>)> {
    let place = flow.flow.place(&round.cell.id);
    // default: a cell of a compiled flow always has a place, and a block with no values is legally not a choice.
    let outputs = place.map_or(&[][..], |place| &flow.flow.cells()[place].outputs);
    (outputs.iter())
        .map(|block| {
            let values = flow.blocks.get(block).and_then(|b| b.values.clone());
            (block.clone(), values)
        })
        .collect()
}

/// Each output that is not a choice, handed in with this content.
fn prose(outputs: &[(BlockId, Option<Vec<String>>)], content: &str) -> Vec<Handed> {
    (outputs.iter())
        .filter(|(_, values)| values.is_none())
        .map(|(block, _)| Handed {
            block: block.clone(),
            content: content.to_string(),
            matters: true,
            value: None,
        })
        .collect()
}

/// What the check hands in, in the words `agents/acts/check.toml` gives: its choice, passed or failed, with the commit
/// it checked on the first line and against what; and, where it failed, each other output with what failed. Where what
/// failed holds the work, failing on main as well, the choice says so, and nothing else is written: no cell is told of
/// a failure that is not the work's.
fn checked_in(
    outputs: &[(BlockId, Option<Vec<String>>)],
    checked: &Checked,
    main: &str,
    words: &CheckWords,
) -> Result<Vec<Handed>, String> {
    let Some(choice) = outputs.iter().find_map(|(b, v)| v.as_ref().map(|_| b)) else {
        return Err("the check's cell has no choice to hand in whether the work passed".to_string());
    };
    let slots = [
        ("commit", checked.commit.as_str()),
        ("main", main),
        ("head", checked.main.as_str()),
    ];
    // default: a check run by no one names no `by`, so the words for it are legally empty.
    let by = (checked.by.as_ref()).map_or(String::new(), |by| fill(&words.by, &[("by", by)]));
    let said = fill(&words.checked, &[slots.as_slice(), &[("by", by.as_str())]].concat());
    let first = fill(&words.first, &slots);
    let mut after = Vec::new();
    if checked.made {
        after.push(fill(&words.landing, &slots));
    }
    if !checked.notes.is_empty() {
        let notes: String = (checked.notes.iter())
            .map(|note| fill(&words.note, &[("note", note)]))
            .collect();
        after.push(fill(&words.notes, &[("notes", &notes)]));
    }
    let lotted = checked.lot.as_ref();
    // default: a work checked alone names no lot, and no words of a lot are said of it.
    let works = lotted.map_or("", |lotted| lotted.works.as_str());
    // A work that left its lot writes its choice alone, saying why: no cell is told of what is not the work's to mend.
    if let Some((before, why)) = lotted.and_then(|lotted| lotted.left.as_ref()) {
        let slots = [
            slots.as_slice(),
            &[("before", before.as_str()), ("works", works), ("why", why.as_str())],
        ]
        .concat();
        return Ok(vec![Handed {
            block: choice.clone(),
            content: [first, fill(&words.lot.left, &slots)].join("\n\n"),
            matters: true,
            value: Some(words.values.failed.clone()),
        }]);
    }
    if let Some(last) = lotted.and_then(|lotted| lotted.last.as_deref()) {
        after.insert(0, fill(&words.lot.together, &[("works", works), ("last", last)]));
    }
    if checked.landed {
        let landed = fill(&words.landed, &slots);
        return Ok(vec![Handed {
            block: choice.clone(),
            content: [first, landed].join("\n\n"),
            matters: true,
            value: Some(words.values.passed.clone()),
        }]);
    }
    let content = |line: String| [vec![first.clone(), line], after.clone()].concat().join("\n\n");
    let (value, line) = match (&checked.failed, &checked.held) {
        (None, None) => (&words.values.passed, fill(&words.passed, &[("checked", &said)])),
        (None, Some(held)) => {
            let slots = [slots.as_slice(), &[("checked", said.as_str()), ("why", held.as_str())]].concat();
            (&words.values.failed, fill(&words.held, &slots))
        }
        (Some(_), _) => (&words.values.failed, fill(&words.failed, &[("checked", &said)])),
    };
    let mut handed = vec![Handed {
        block: choice.clone(),
        content: content(line),
        matters: true,
        value: Some(value.clone()),
    }];
    if let Some(why) = &checked.failed {
        // The work whose commit is the first of its lot that fails is told so, with the commit before it, which passed.
        let red = lotted.and_then(|lotted| Some((lotted.red.as_ref()?, lotted.last.as_deref()?)));
        let why = match red {
            Some(((before, steps), last)) => fill(
                &words.lot.red,
                &[
                    ("works", works),
                    ("last", last),
                    ("commit", checked.commit.as_str()),
                    ("before", before.as_str()),
                    ("steps", &steps.to_string()),
                    ("why", why.as_str()),
                ],
            ),
            None => why.clone(),
        };
        let why = &why;
        let others = outputs
            .iter()
            .filter(|(block, values)| block != choice && values.is_none());
        handed.extend(others.map(|(block, _)| Handed {
            block: block.clone(),
            content: content(fill(&words.why, &[("checked", &said), ("why", why)])),
            matters: true,
            value: None,
        }));
    }
    Ok(handed)
}

/// The latest finished run of the flow's check, where it has one and it ran.
fn latest_check<'a>(flow: &Compiled, work: &'a Work) -> Option<&'a Finished> {
    let records = &work.records;
    (records.finished.iter())
        .filter(|f| {
            let started = records.started.iter().find(|s| s.run == f.run);
            started.is_some_and(|s| {
                flow.cells
                    .iter()
                    .any(|c| c.id == s.cell && c.act.as_deref() == Some("check"))
            })
        })
        .max_by_key(|f| f.at)
}

/// The commit the latest check wrote in its choice, where it wrote this value there.
fn checked_with(work: &Work, check: &Finished, words: &CheckWords) -> Result<Option<String>, String> {
    let value = words.values.passed.as_str();
    let Some(write) = check.writes.iter().find(|w| w.value.as_deref() == Some(value)) else {
        return Ok(None);
    };
    let content = work.content(&write.block, check.at)?;
    Ok(content.and_then(|content| commit_in(&content, words)))
}

/// The commit a content the check wrote says on its first line, read back after what `first` writes before `{commit}`.
/// The engine's words are read back so only where [`word_faults`] found nothing wrong with them.
fn commit_in(content: &str, words: &CheckWords) -> Option<String> {
    let line = content.lines().next()?;
    let (before, _) = words.first.split_once("{commit}")?;
    line.strip_prefix(before).map(|commit| commit.trim().to_string())
}

/// What is wrong with the check's words: for the merge, which reads back from the first line of the check's choice the
/// commit it is to merge, `first`, filled as the check fills it, must give that commit back whole; and for the record
/// of the runs a check judged a commit by, which the check writes on GitHub, the name of its check run must be a text
/// with no place, and each other text only the places the check fills it with. The engine is not run with words that
/// do not.
pub fn word_faults(words: &CheckWords) -> Vec<String> {
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let file = format!("{}/{}/check.toml", flow::agents::AGENTS_DIR, flow::agents::ACTS_DIR);
    let first = fill(
        &words.first,
        &[("commit", commit), ("main", "main"), ("head", "fedcba9876543210")],
    );
    let mut faults = Vec::new();
    if commit_in(&first, words).as_deref() != Some(commit) {
        faults.push(format!(
            "{file}: its first must hold {{commit}} on its first line with nothing after it, so that the merge reads back \
             the commit the check passed: it gives `{first}` for the commit {commit}"
        ));
    }
    let record = &words.record;
    if record.name.trim().is_empty()
        || flow::agents::pieces(&record.name)
            .iter()
            .any(|p| matches!(p, Piece::Place(_)))
    {
        faults.push(format!(
            "{file}: [record] name must be a text with no place, by which a reader finds the check run"
        ));
    }
    for (key, text, places) in [
        ("title", &record.title, &[][..]),
        ("summary", &record.summary, &["runs"][..]),
        ("run_line", &record.run_line, &["workflow", "run", "attempt", "url"][..]),
        ("published", &record.published, &["commit", "url"][..]),
        (
            "no_attempt",
            &record.no_attempt,
            &["workflow", "run", "url", "commit"][..],
        ),
        ("no_manifest", &record.no_manifest, &[][..]),
        ("refused", &record.refused, &["commit", "why"][..]),
    ] {
        for piece in flow::agents::pieces(text) {
            if let Piece::Place(place) = piece
                && !places.contains(&place)
            {
                faults.push(format!(
                    "{file}: [record] {key} has the place {{{place}}}, which the check does not fill it with"
                ));
            }
        }
    }
    faults
}

/// What the work says of itself where the host shows it: what it wrote in the blocks the flow's check names to
/// describe it ([`described`]). The acts and the tools work it out alike.
pub(crate) fn about(flow: &Compiled, work: &Work) -> Result<String, String> {
    let named: Vec<BlockId> = (flow.cells.iter())
        .filter(|cell| cell.act.as_deref() == Some("check"))
        .flat_map(|cell| cell.describes.iter().cloned())
        .collect();
    described(&named, work)
}

/// The name of the work's merge, which the host gives its pull request and the commit its merge makes: the first line
/// of the latest version of the block the flow's merge is named by, which the work writes in the repository's
/// language; where the work wrote nothing there, the words of the engine's commits for a work with no name, by its
/// number. The acts and the tools work it out alike.
pub(crate) fn name(
    flow: &Compiled,
    work: &Work,
    number: WorkNumber,
    commits: &flow::agents::Commits,
) -> Result<String, String> {
    let named: Vec<BlockId> = (flow.cells.iter())
        .filter(|cell| cell.act.as_deref() == Some("merge"))
        .filter_map(|cell| cell.named_by.clone())
        .collect();
    let written = described(&named, work)?;
    let line = written.lines().map(str::trim).find(|line| !line.is_empty());
    // default: a work that wrote no name takes the engine's words for an unnamed work, as the doc says.
    Ok(line.map_or_else(
        || fill(&commits.unnamed, &[("work", &number.to_string())]),
        str::to_string,
    ))
}

/// What the work wrote of itself in these blocks, which a cell names to describe it, each at its current version, in
/// the order named; the blocks not written yet are left out.
fn described(describes: &[BlockId], work: &Work) -> Result<String, String> {
    let mut written = Vec::new();
    for block in describes {
        let Some(at) = decide::latest_version(&work.records, block, None) else {
            continue;
        };
        let content = work.content(block, at)?;
        let said = content.as_deref().map(str::trim).filter(|said| !said.is_empty());
        written.extend(said.map(str::to_string));
    }
    Ok(written.join("\n\n"))
}

/// The commit the work's latest check passed, read from what it wrote in its choice; none where the flow has no
/// check, so that what the branch holds is merged. Where the flow has one and no check passed, the work cannot merge.
fn passed(flow: &Compiled, work: &Work, words: &CheckWords) -> Result<Option<String>, String> {
    if !flow.cells.iter().any(|cell| cell.act.as_deref() == Some("check")) {
        return Ok(None);
    }
    let commit = match latest_check(flow, work) {
        Some(check) => checked_with(work, check, words)?,
        None => None,
    };
    match commit {
        Some(commit) => Ok(Some(commit)),
        None => Err(
            "the work's latest check did not pass, or said no commit: there is nothing checked to merge".to_string(),
        ),
    }
}

/// Whether the host the acts run on is reached, the look made off the loop; why, where the look itself panicked or was
/// cancelled, which is not a host out of reach.
async fn looked_at(host: Arc<dyn service::Network>) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || host.reached())
        .await
        .map_err(|e| e.to_string())
}

impl<H> Inner<H> {
    fn assign_pull_branches(&self, pulls: Option<Vec<OpenPull>>) -> Option<Vec<OpenPull>> {
        let mut pulls = pulls?;
        for pull in &mut pulls {
            if pull.own_main {
                pull.branch_work = git::work_of(&pull.branch, &self.tag);
            }
        }
        Some(pulls)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::git::Place;
    use crate::git::tests::{Repo, appears, commit, marking, run, started_and_listed};
    use crate::host::fake::{Asked, Fake};
    use crate::host::{Local, Named, Verdict};

    fn outputs() -> Vec<(BlockId, Option<Vec<String>>)> {
        vec![
            // The values in an order other than passing first: they are written by name.
            ("passed".into(), Some(vec!["no".to_string(), "yes".to_string()])),
            ("opinions".into(), None),
        ]
    }

    fn checked(failed: Option<&str>) -> Checked {
        Checked {
            commit: "c0ffee".to_string(),
            main: "beef".to_string(),
            failed: failed.map(str::to_string),
            held: None,
            by: None,
            made: false,
            notes: Vec::new(),
            observations: Vec::new(),
            asks: None,
            asks_owner: None,
            reasons: Default::default(),
            lot: None,
            hold: None,
            landed: false,
        }
    }

    /// A host whose look panics.
    struct Panics;

    impl service::Network for Panics {
        fn reached(&self) -> bool {
            panic!("the look at the host broke");
        }
    }

    /// A host that is not reached.
    struct Out;

    impl service::Network for Out {
        fn reached(&self) -> bool {
            false
        }
    }

    // A look at the acts' host that panics is why, and a host that is not reached is no why: the first is said with the
    // act's failure, the second is a host out of reach. Fails where a panic of the look reads as `false`, a host out of
    // reach. A few milliseconds, one thread of the blocking pool; no other test holds the look.
    #[tokio::test]
    async fn a_look_at_the_acts_host_that_panics_is_why_and_not_a_host_out_of_reach() {
        let said = looked_at(Arc::new(Panics)).await.expect_err("the look panicked");
        assert!(said.contains("panicked"), "{said}");
        assert_eq!(looked_at(Arc::new(Out)).await, Ok(false));
    }

    #[test]
    fn the_merge_reads_back_the_commit_the_check_wrote_in_the_repository_s_words() {
        assert_eq!(word_faults(&words().check), Vec::<String>::new());
        let handed = checked_in(&outputs(), &checked(None), "main", &words().check).unwrap();
        assert_eq!(commit_in(&handed[0].content, &words().check).as_deref(), Some("c0ffee"));
    }

    #[test]
    fn words_the_merge_cannot_read_the_commit_back_from_are_a_fault_of_their_file() {
        for first in [
            "Checked commit {commit} on main",
            "Checked {main} at commit {commit}",
            "Checked the work",
        ] {
            let mut check = words().check;
            check.first = first.to_string();
            let faults = word_faults(&check);
            assert_eq!(faults.len(), 1, "{first}: {faults:?}");
            assert!(faults[0].starts_with("agents/acts/check.toml: "), "{}", faults[0]);
        }
    }

    // The words of the record a check writes on GitHub: the repository's own have no fault, a name with a place or no name
    // cannot be found by a reader, and a place no one fills would be written as it stands on GitHub. Fails where the
    // repository's words are faulted, or where one of those is not.
    #[test]
    fn the_words_of_the_record_of_the_runs_have_a_name_with_no_place_and_only_the_places_the_check_fills() {
        assert_eq!(word_faults(&words().check), Vec::<String>::new());
        for (key, wrong) in [
            ("name", "wf-agents {commit}"),
            ("name", " "),
            ("title", "{commit}"),
            ("summary", "{commit}"),
            ("run_line", "{runs}"),
            ("published", "{why}"),
            ("no_attempt", "{why}"),
            ("no_manifest", "{commit}"),
            ("refused", "{url}"),
        ] {
            let mut check = words().check;
            match key {
                "name" => check.record.name = wrong.to_string(),
                "title" => check.record.title = wrong.to_string(),
                "summary" => check.record.summary = wrong.to_string(),
                "run_line" => check.record.run_line = wrong.to_string(),
                "published" => check.record.published = wrong.to_string(),
                "no_attempt" => check.record.no_attempt = wrong.to_string(),
                "no_manifest" => check.record.no_manifest = wrong.to_string(),
                _ => check.record.refused = wrong.to_string(),
            }
            let faults = word_faults(&check);
            assert_eq!(faults.len(), 1, "{key} {wrong:?}: {faults:?}");
            assert!(
                faults[0].starts_with("agents/acts/check.toml: [record] ") && faults[0].contains(key),
                "{}",
                faults[0]
            );
        }
    }

    /// A flow that watches main, its block of main given as the TOML after the `from` line of its file, compiled
    /// against what the engine has, or why it is refused.
    fn compiling(main: &str) -> Result<Compiled, Vec<flow::Fault>> {
        let source = flow::Source {
            flow: "name = \"watched\"\norder = [\"merge\"]\n[limits]\nruns = 1\nreturns = 1\ncalls = 1\nleaves = 3\n"
                .to_string(),
            cells: [(
                "merge".to_string(),
                "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"main\"]\noutputs = [\"merged\"]\n"
                    .to_string(),
            )]
            .into(),
            files: [
                ("blocks/main.toml".to_string(), format!("from = \"main\"\n{main}")),
                ("blocks/merged.toml".to_string(), "shown = true\n".to_string()),
            ]
            .into(),
        };
        let has = flow::Has {
            sources: ["main".to_string()].into(),
            texts: driver::texts(),
            acts: ["merge".to_string()].into(),
            ..Default::default()
        };
        flow::compile(&source, &has)
    }

    fn watched(main: &str) -> Compiled {
        compiling(main).expect("the flow compiles")
    }

    // The block of main gives the words the watch fills as the flow is compiled, so that none is written empty; the
    // words must say the head, which is how the driver tells which head a run of the tests was on.
    #[test]
    fn a_block_of_main_that_gives_no_words_for_the_watch_is_refused_and_words_without_the_head_are_a_fault_of_its_file()
    {
        let given = watched("writes = { text = \"Main is at {head}.\" }\n");
        assert_eq!(main_faults(&given), Vec::<String>::new());
        let refused = compiling("").expect_err("a block of main with no words is refused");
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert_eq!(
            refused[0].what,
            flow::FaultKind::MissingText {
                block: "main".to_string(),
                source: "main".to_string(),
                keys: vec!["text".to_string()],
            }
        );
        // Words that do not say the head leave the driver unable to tell which head a run of the tests was on.
        let faults = main_faults(&watched("writes = { text = \"Main moved.\" }\n"));
        assert_eq!(
            faults,
            [
                "the flow watched, blocks/main.toml: the block main (from main): its text must say the head of main, as {head}"
            ]
        );
    }

    // The head the host reads, whole, is the one the block of main says in the words the flow's data give: the engine
    // tells a run of the tests on main's head from another by whether the block holds the run's commit, so a head
    // shortened or left out of the words would leave every red main unseen.
    #[tokio::test]
    async fn the_block_of_main_says_the_head_the_host_reads_whole_in_the_words_the_flow_gives() {
        let repo = Repo::new("true");
        let host = repo.local();
        let head = host.main().await.expect("main is read");
        assert!(
            head.len() == 40 && head.bytes().all(|b| b.is_ascii_hexdigit()),
            "{head}"
        );
        let data: toml::Value = toml::from_str(include_str!("../../../flow/data/main.toml")).expect("the data read");
        let words = data["writes"]["text"].as_str().expect("the words are text");
        let flow = watched(&format!(
            "writes = {{ text = {} }}\n",
            toml::Value::String(words.to_string())
        ));
        assert_eq!(main_faults(&flow), Vec::<String>::new());
        let (_, said) = main_at(&flow, &repo.project.main)(&head).expect("the flow says it");
        assert!(said.contains(&head), "{said}");
    }

    // The commit the check made to be landed is said to be it, after what the check found, in each block it writes,
    // and only where one was made: a check that failed before it made one judged the work's head, which is no commit
    // the merge would land. Fails where the words are left out, or said of the head.
    #[test]
    fn the_commit_made_to_be_landed_is_said_and_only_where_one_was_made() {
        let mut made = checked(Some("The check failed."));
        made.made = true;
        let handed = checked_in(&outputs(), &made, "main", &words().check).unwrap();
        let said = "\n\nThe commit c0ffee is the one the merge would land: main at beef with the work's branch merged \
                    into it. It is not on the work's branch.";
        assert_eq!(handed.len(), 2, "{handed:?}");
        assert!(handed.iter().all(|h| h.content.ends_with(said)), "{handed:?}");
        let head = checked_in(&outputs(), &checked(Some("The check failed.")), "main", &words().check).unwrap();
        assert!(head.iter().all(|h| !h.content.contains("would land")), "{head:?}");
    }

    #[test]
    fn what_judged_the_work_is_said_with_what_it_was_checked_against() {
        let mut by = checked(None);
        by.by = Some("the CI of the pull request https://example.com/pull/7".to_string());
        let handed = checked_in(&outputs(), &by, "main", &words().check).unwrap();
        assert_eq!(
            handed[0].content,
            "Checked commit c0ffee\n\nThe work's branch was checked against main at beef by the CI of the pull \
             request https://example.com/pull/7: it passed."
        );
    }

    #[test]
    fn a_work_that_passes_hands_in_yes_alone_with_the_commit_it_checked() {
        let handed = checked_in(&outputs(), &checked(None), "main", &words().check).unwrap();
        assert_eq!(
            handed,
            [Handed {
                block: "passed".into(),
                content: "Checked commit c0ffee\n\nThe work's branch was checked against main at beef: it passed."
                    .to_string(),
                matters: true,
                value: Some("yes".to_string()),
            }]
        );
    }

    #[test]
    fn a_work_that_fails_hands_in_no_and_what_failed() {
        let handed = checked_in(&outputs(), &checked(Some("The check failed.")), "main", &words().check).unwrap();
        assert_eq!(handed.len(), 2);
        assert_eq!(handed[0].value.as_deref(), Some("no"));
        assert_eq!(handed[1].block, BlockId::from("opinions"));
        assert!(
            handed[1].content.ends_with("The check failed."),
            "{}",
            handed[1].content
        );
    }

    /// The flow of the end-to-end tests, which has every act.
    fn acts_flow() -> Compiled {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real/flow");
        let source = flow::read(&dir).unwrap();
        let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        let has = flow::Has {
            sources: names(&["tree", "main", "running"]),
            acts: names(&["start", "check", "merge"]),
            ..Default::default()
        };
        flow::compile(&source, &has).unwrap()
    }

    #[test]
    fn a_flow_whose_acts_have_what_they_need_has_no_fault() {
        assert_eq!(faults(&acts_flow(), &words().check.values), Vec::<String>::new());
    }

    #[test]
    fn a_check_whose_choice_does_not_offer_yes_and_no_is_a_fault() {
        let mut flow = acts_flow();
        flow.blocks.get_mut(&BlockId::from("passed")).unwrap().values = Some(vec!["pass".into(), "fail".into()]);
        let faults = faults(&flow, &words().check.values);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(
            faults[0].contains("cell check (act check)") && faults[0].contains("offer yes and no"),
            "{faults:?}"
        );
    }

    #[test]
    fn a_check_with_no_choice_or_two_and_a_merge_with_one_are_faults() {
        let mut flow = acts_flow();
        flow.blocks.get_mut(&BlockId::from("failures")).unwrap().values = Some(vec!["yes".into(), "no".into()]);
        flow.blocks.get_mut(&BlockId::from("merged")).unwrap().values = Some(vec!["done".into()]);
        let faults = faults(&flow, &words().check.values);
        assert_eq!(faults.len(), 2, "{faults:?}");
        assert!(faults[0].contains("has 2"), "{faults:?}");
        assert!(
            faults[1].contains("cell merge (act merge)") && faults[1].contains("merged"),
            "{faults:?}"
        );
        let mut none = acts_flow();
        none.blocks.get_mut(&BlockId::from("passed")).unwrap().values = None;
        assert!(self::faults(&none, &words().check.values)[0].contains("has 0"));
    }

    #[test]
    fn a_deliverable_says_the_items_it_was_made_of_in_order() {
        let items = |numbers: &[u64]| numbers.iter().copied().map(ItemNumber).collect::<Vec<_>>();
        assert_eq!(
            delivered(&items(&[]), &words().deliver),
            "Delivered, made of no other item."
        );
        assert_eq!(
            delivered(&items(&[4]), &words().deliver),
            "Delivered, made of the item #4."
        );
        assert_eq!(
            delivered(&items(&[2, 4]), &words().deliver),
            "Delivered, made of the items #2 and #4."
        );
        assert_eq!(
            delivered(&items(&[2, 4, 7]), &words().deliver),
            "Delivered, made of the items #2, #4 and #7."
        );
    }

    #[test]
    fn a_check_with_no_choice_fails() {
        let none = vec![("opinions".into(), None)];
        assert!(checked_in(&none, &checked(None), "main", &words().check).is_err());
    }

    const WORK: WorkNumber = WorkNumber(1);

    /// The round of the check that asks for its verdict.
    const ROUND: Asking = Asking::Round(RunId(1), 1);

    /// When the run of the check began, which the commit it makes to be landed is dated by.
    const AT: work::Time = work::Time(1_765_000_000_000);

    /// The parents of the commit in the repository, in order.
    fn parents(repo: &Repo, commit: &str) -> Vec<String> {
        let line = run(&repo.project.repo, &["rev-list", "--parents", "-n", "1", commit]);
        line.split(' ').skip(1).map(str::to_string).collect()
    }

    /// The work's branch in the repository, as a host is given it.
    fn branch(place: &git::Place) -> Branch<'_> {
        Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place,
            continues: None,
            batch: false,
        }
    }

    /// Checks the work in the repository with the host, its flow holding the work's head to nothing.
    async fn check_with(repo: &Repo, host: &impl Host, stop: &mut Stop) -> Result<Option<Checked>, String> {
        check_failing(repo, host, stop).await.map_err(String::from)
    }

    /// As [`check_with`], with the kind of the failure the check fails with.
    async fn check_failing(repo: &Repo, host: &impl Host, stop: &mut Stop) -> Result<Option<Checked>, Failed> {
        let place = repo.place(WORK);
        let (protecting, work) = (unprotected(), Work::default());
        let tree = words().tree;
        let mut looking = Looking::nothing();
        let mut gate = Gate {
            branch: &mut looking,
            wrote: &|_, _| {},
            reviewed: None,
            judged: None,
            protecting: &protecting,
            work: &work,
            holds: false,
            tree: &tree,
        };
        check(
            &repo.project,
            host,
            &branch(&place),
            &Mutex::new(()),
            (ROUND, AT, stop, &|_, _| false),
            &words().check,
            &mut gate,
            None,
        )
        .await
    }

    #[tokio::test]
    async fn a_work_in_conflict_with_main_enters_the_queue_as_it_stands_with_no_whole_check() {
        let repo = Repo::new("false");
        let host = repo.local();
        let started = start_with(&repo, &host).await.unwrap();
        let place = &started.place;
        let head = commit(&place.dir, "shared", "ours");
        commit(&repo.project.repo, "shared", "theirs");
        let protecting = unprotected();
        let work = Work::default();
        let tree = words().tree;
        let mut looking = Looking::nothing();
        let mut gate = Gate {
            branch: &mut looking,
            wrote: &|_, _| {},
            reviewed: None,
            judged: None,
            protecting: &protecting,
            work: &work,
            holds: false,
            tree: &tree,
        };
        let mut landing = None;
        let result = check_lot(
            &repo.project,
            &host,
            &branch(place),
            &Mutex::new(()),
            (ROUND, AT, &mut Stop::never(), &|_, _| false),
            &words().check,
            &mut gate,
            None,
            Some(&mut landing),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(result.commit, head);
        assert_eq!(result.failed, None);
        assert!(landing.is_some());
    }

    /// Checks the work in the repository with the host, holding its head, whose latest version says `last`, to what the
    /// judges that take it dealt with last, `reviewed`: what came of it, and what it told of the head as the outside's
    /// word for its round.
    async fn check_reviewed(
        repo: &Repo,
        host: &impl Host,
        last: Option<&str>,
        reviewed: &[Option<String>],
    ) -> (Result<Option<Checked>, Failed>, Vec<(BlockId, String)>) {
        let place = repo.place(WORK);
        let (lock, mut stop, words, branch) = (Mutex::new(()), Stop::never(), words(), branch(&place));
        let (protecting, work) = (unprotected(), Work::default());
        let reading = branch::Reading {
            tree: "design/".to_string(),
            main: crate::host::kept_main(&repo.project),
            paths: Default::default(),
            identity: repo.project.identity.clone(),
        };
        let mut looking = Looking::head_only(reading, last);
        let told = std::sync::Mutex::new(Vec::new());
        let wrote = |block: BlockId, content: String| told.lock().unwrap().push((block, content));
        let mut gate = Gate {
            branch: &mut looking,
            wrote: &wrote,
            reviewed: Some(reviewed),
            judged: None,
            protecting: &protecting,
            work: &work,
            holds: false,
            tree: &words.tree,
        };
        let checked = check(
            &repo.project,
            host,
            &branch,
            &lock,
            (ROUND, AT, &mut stop, &|_, _| false),
            &words.check,
            &mut gate,
            None,
        )
        .await;
        (checked, told.into_inner().unwrap())
    }

    // A merge refused for a main that moved since the check fails in passing, in the words of the merge's file, so
    // that the check runs again on main's new head before the merge is tried again; any other refusal is the host's.
    #[test]
    fn a_merge_refused_for_a_moved_main_fails_in_passing_in_the_merges_words() {
        let words = words().merge;
        let moved = NotMerged::Moved {
            main: "fedcba".to_string(),
            checked: "abcdef".to_string(),
        };
        let failed = merged_or_failed(Err(moved), "main", &words).expect_err("not merged");
        let said = fill(
            &words.moved,
            &[("main", "main"), ("head", "fedcba"), ("checked", "abcdef")],
        );
        assert_eq!(failed, Failed::passing(said));
        assert!(failed.why.contains("fedcba"), "{failed:?}");
        let refused = merged_or_failed(Err(NotMerged::Failed("no".into())), "main", &words);
        assert_eq!(refused, Err(Failed::from("no".to_string())));
        assert_eq!(
            merged_or_failed(Ok("head".to_string()), "main", &words),
            Ok("head".to_string())
        );
    }

    // What is checked and merged is what the review saw: the work's head, read of its branch for the check's round, is
    // the one each judge that takes it dealt with last. A commit no round handed in, as a person's, is read by the check
    // and told to its round as the outside's word, and fails the check in passing with nothing judged, so that the
    // review runs on it first; so does a head a judge dealt with no version of, or with another one. In W9 the check
    // passed, by the commit an answer to the check named, a change of a decision no review had seen.
    #[tokio::test]
    async fn the_check_passes_only_the_head_the_review_saw_and_reads_a_commit_made_outside_any_round_from_outside() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&main)).await.unwrap();
        let built = commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let seen = [Some(built.clone())];
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let (checked, told) = check_reviewed(&repo, &host, Some(&built), &seen).await;
        let checked = checked.expect("the work is checked").expect("nothing stopped it");
        let landing = |head: &str| vec![main.clone(), head.to_string()];
        assert_eq!(
            (parents(&repo, &checked.commit), checked.failed),
            (landing(&built), None)
        );
        let head = |at: &str| vec![(BlockId::from("head"), at.to_string())];
        assert_eq!(told, head(&built), "the round is told the head it judged");
        // A commit made outside any round, which no version says yet.
        let after = commit(&started.place.dir, "weather.txt", "Sunny.\n");
        let host = Fake::new(&main);
        let (checked, told) = check_reviewed(&repo, &host, Some(&built), &seen).await;
        let failed = checked.expect_err("the check fails in passing");
        assert_eq!(failed.kind, Some(decide::run::Failure::Passing), "{failed:?}");
        let said = format!("The work's head is {after}, which the review has not seen");
        assert!(failed.why.starts_with(&said), "{failed:?}");
        assert_eq!(told, head(&after), "the commit is told to the round, as the outside's");
        assert_eq!(host.asked(), [Asked::Main], "no verdict is asked for");
        // Once a version says it, a judge that dealt with another, or with none, fails the check all the same.
        for seen in [
            vec![Some(built.clone())],
            vec![None],
            vec![Some(after.clone()), Some(built.clone())],
        ] {
            let (checked, told) = check_reviewed(&repo, &Fake::new(&main), Some(&after), &seen).await;
            assert!(checked.is_err(), "{seen:?}");
            assert_eq!(told, head(&after), "{seen:?}");
        }
        // Every judge saw it, or no judge takes the head: the check goes on.
        for seen in [vec![Some(after.clone())], Vec::new()] {
            let host = Fake::new(&main).judges(Ok(Some(passes())));
            let (checked, _) = check_reviewed(&repo, &host, Some(&after), &seen).await;
            let checked = checked.expect("the work is checked").expect("nothing stopped it");
            let judged = (parents(&repo, &checked.commit), checked.failed);
            assert_eq!(judged, (landing(&after), None), "{seen:?}");
        }
    }

    /// What the declaration gives the acts of the tests' project where it protects nothing: its design tree is `design/`.
    fn unprotected() -> Protecting {
        Protecting {
            tree: "design/".to_string(),
            ..Protecting::default()
        }
    }

    /// Checks the work in the repository with the local host, which must give a verdict.
    async fn checked_locally(repo: &Repo) -> Checked {
        let host = repo.local();
        check_with(repo, &host, &mut Stop::never())
            .await
            .expect("the work is checked")
            .expect("nothing stopped it")
    }

    /// The paths the tests' project protects, and the question the engine asks of a change to them, as this
    /// repository's flows write it.
    fn protecting(paths: &[&str]) -> Protecting {
        let asks = super::asks();
        Protecting {
            paths: paths.iter().map(|p| p.to_string()).collect(),
            temporary: Vec::new(),
            texts: Default::default(),
            words: Some(asks.protected),
            hold: Some(asks.hold),
            completion_hold: asks.completion_hold,
            tree: "design/".to_string(),
            judging: None,
            expected: Vec::new(),
            tests: Vec::new(),
        }
    }

    /// Checks the work with the host, which must give a verdict where it is asked, holding a change to the protected
    /// paths to what the owner answered in the work, and its head to nothing.
    async fn check_held(repo: &Repo, host: &impl Host, protecting: &Protecting, work: &Work) -> Checked {
        check_holding(repo, host, protecting, (work, false)).await
    }

    /// As [`check_held`], for a work whose item holds before its merge where `holds` says so.
    async fn check_holding(
        repo: &Repo,
        host: &impl Host,
        protecting: &Protecting,
        (work, holds): (&Work, bool),
    ) -> Checked {
        let place = repo.place(WORK);
        let tree = words().tree;
        let mut looking = Looking::nothing();
        let mut gate = Gate {
            branch: &mut looking,
            wrote: &|_, _| {},
            reviewed: None,
            judged: None,
            protecting,
            work,
            holds,
            tree: &tree,
        };
        let (repository, mut stop) = (Mutex::new(()), Stop::never());
        check(
            &repo.project,
            host,
            &branch(&place),
            &repository,
            (ROUND, AT, &mut stop, &|_, _| false),
            &words().check,
            &mut gate,
            None,
        )
        .await
        .expect("the work is checked")
        .expect("nothing stopped it")
    }

    /// A verdict that passes.
    fn passes() -> Verdict {
        Verdict {
            failed: None,
            held: None,
            names: Vec::new(),
            by: None,
            notes: Vec::new(),
            observations: Vec::new(),
            budgets: Default::default(),
            part: None,
            took: Default::default(),
            ran_at_least: Default::default(),
        }
    }

    /// A work started in the repository whose branch changes `AGENTS.md`, which the tests' project protects, and
    /// another file; and main's head it started from.
    async fn changing_a_protected_file(repo: &Repo) -> (Place, String) {
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(repo, &Fake::new(&main)).await.unwrap();
        commit(&started.place.dir, "AGENTS.md", "Rules.\n");
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        (started.place, main)
    }

    #[tokio::test]
    async fn a_change_to_a_protected_path_fails_the_check_and_is_asked_before_the_host_is() {
        let repo = Repo::new("true");
        let (_, main) = changing_a_protected_file(&repo).await;
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let protecting = protecting(&["AGENTS.md", "flow/"]);
        let checked = check_held(&repo, &host, &protecting, &Work::default()).await;
        let failed = checked.failed.as_deref().unwrap_or_default();
        assert!(
            failed.contains("protects") && failed.contains("AGENTS.md"),
            "{checked:?}"
        );
        assert!(!failed.contains("farewell.txt"), "{failed}");
        assert!(
            matches!(&checked.asks, Some(Question::Asked { name, waits: true, .. }) if name == "protected_files"),
            "{checked:?}"
        );
        // No round said why: the question says so of the file, above its change.
        let no_reason = protecting
            .words
            .as_ref()
            .map(|w| w.no_reason.clone())
            .unwrap_or_default();
        assert!(
            matches!(&checked.asks, Some(Question::Asked { ask, .. })
                if ask.contains(&format!("`AGENTS.md` (+1 −0 words): {no_reason}\n\n```diff\n"))),
            "{checked:?}"
        );
        assert_eq!(host.asked(), [Asked::Main], "the host is not asked for a verdict");
    }

    // A change to the project's declaration that the engine that is running cannot use is asked of the owner with why, in
    // the check before the merge, beside the file; one it can use, and a change that leaves the declaration alone, are
    // asked with no such note. Fails where the check does not pass the judge the declaration's cell gives to the question.
    #[tokio::test]
    async fn the_check_asks_the_owner_of_a_declaration_it_cannot_use_with_why_and_asks_nothing_of_one_not_changed() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&main)).await.unwrap();
        commit(
            &started.place.dir,
            flow::agents::DECLARATION,
            "tree = \"design/\"\n[nonsense]\nkey = 1\n",
        );
        let mut protecting = protecting(&[flow::agents::DECLARATION]);
        let said = |checked: &Checked| match &checked.asks {
            Some(Question::Asked { ask, .. }) => ask.clone(),
            other => panic!("the owner is not asked: {other:?}"),
        };
        let note = "cannot use the declaration as this change leaves it";
        protecting.judging = Some(crate::refresh::judging_for(&repo.project));
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let ask = said(&check_held(&repo, &host, &protecting, &Work::default()).await);
        assert!(ask.contains(note) && ask.contains("nonsense"), "{ask}");
        // The acts given no judge ask as they did.
        protecting.judging = None;
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let ask = said(&check_held(&repo, &host, &protecting, &Work::default()).await);
        assert!(!ask.contains(note), "{ask}");
    }

    // Main changing an approved file elsewhere keeps the check passing; the same lines then moved in the file are held.
    #[tokio::test]
    async fn the_check_keeps_a_yes_while_main_changes_the_file_elsewhere_and_holds_the_lines_moved() {
        let repo = Repo::new("true");
        let lines = |added: usize, last: &str| -> String {
            (1..=12)
                .map(|n| match n {
                    12 => format!("{last}\n"),
                    n if n == added => format!("{n}\nlimit = 5\n"),
                    n => format!("{n}\n"),
                })
                .collect()
        };
        commit(&repo.project.repo, "AGENTS.md", &lines(0, "12"));
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&main)).await.unwrap();
        commit(&started.place.dir, "AGENTS.md", &lines(3, "12"));
        let protecting = protecting(&["AGENTS.md"]);
        let words = protecting.words.clone().unwrap();
        let first = check_held(&repo, &Fake::new(&main), &protecting, &Work::default()).await;
        let work = crate::protected::tests::asked_with(first.asks.clone().unwrap(), Some(words.merges));
        commit(&repo.project.repo, "AGENTS.md", &lines(0, "twelve"));
        let moved = run(&repo.project.repo, &["rev-parse", "main"]);
        let host = Fake::new(&moved).judges(Ok(Some(passes())));
        let kept = check_held(&repo, &host, &protecting, &work).await;
        assert_eq!((kept.failed, kept.asks), (None, None));
        commit(&started.place.dir, "AGENTS.md", &lines(9, "12"));
        let host = Fake::new(&moved).judges(Ok(Some(passes())));
        let held = check_held(&repo, &host, &protecting, &work).await;
        assert!(held.failed.is_some() && held.asks.is_some(), "{held:?}");
    }

    #[tokio::test]
    async fn a_change_the_owner_said_to_take_back_never_passes_the_check_while_it_is_there() {
        let repo = Repo::new("true");
        let (place, main) = changing_a_protected_file(&repo).await;
        let protecting = protecting(&["AGENTS.md"]);
        let words = protecting.words.clone().unwrap();
        let first = check_held(&repo, &Fake::new(&main), &protecting, &Work::default()).await;
        let take_back = (1..=words.options.len() as u64).find(|o| *o != words.merges).unwrap();
        let work = crate::protected::tests::asked_with(first.asks.clone().unwrap(), Some(take_back));
        // The owner's answer is no yes: the check fails again and asks anew of the same change.
        let again = check_held(&repo, &Fake::new(&main), &protecting, &work).await;
        assert!(again.failed.is_some(), "{again:?}");
        assert!(matches!(&again.asks, Some(Question::Asked { .. })), "{again:?}");
        // Nor once main moves on, nor once the work commits elsewhere.
        commit(&repo.project.repo, "greeting.txt", "Hello from main.\n");
        let moved = run(&repo.project.repo, &["rev-parse", "main"]);
        commit(&place.dir, "farewell.txt", "Goodbye.\n");
        let host = Fake::new(&moved).judges(Ok(Some(passes())));
        let later = check_held(&repo, &host, &protecting, &work).await;
        assert!(!later.made, "no commit is made to be landed");
        assert!(later.failed.is_some(), "{later:?}");
        assert_eq!(host.asked(), [Asked::Main], "the host is not asked for a verdict");
    }

    #[tokio::test]
    async fn the_owners_yes_lets_that_very_change_pass_to_the_host_and_no_other() {
        let repo = Repo::new("true");
        let (place, main) = changing_a_protected_file(&repo).await;
        let protecting = protecting(&["AGENTS.md", "farewell.md"]);
        let words = protecting.words.clone().unwrap();
        let first = check_held(&repo, &Fake::new(&main), &protecting, &Work::default()).await;
        let work = crate::protected::tests::asked_with(first.asks.clone().unwrap(), Some(words.merges));
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_held(&repo, &host, &protecting, &work).await;
        assert_eq!(
            (checked.failed.as_deref(), checked.asks.as_ref()),
            (None, None),
            "{checked:?}"
        );
        let head = run(&repo.project.repo, &["rev-parse", &place.reference()]);
        let asked = [
            Asked::Main,
            Asked::Landing(head),
            Asked::Verdict(checked.commit.clone()),
        ];
        assert_eq!(host.asked(), asked);
        // Another protected file holds the check, which names it alone: the one let merge stays let merge.
        commit(&place.dir, "farewell.md", "Bye.\n");
        let beside = check_held(&repo, &Fake::new(&main), &protecting, &work).await;
        let failed = beside.failed.as_deref().unwrap_or_default();
        assert!(
            failed.contains("farewell.md") && !failed.contains("AGENTS.md"),
            "{beside:?}"
        );
        assert!(
            matches!(&beside.asks, Some(Question::Asked { ask, .. })
                if ask.contains("farewell.md") && !ask.contains("AGENTS.md")),
            "{beside:?}"
        );
        // The change changed after the yes: asked anew, and it fails.
        commit(&place.dir, "AGENTS.md", "Other rules.\n");
        let changed = check_held(&repo, &Fake::new(&main), &protecting, &work).await;
        assert!(changed.failed.is_some(), "{changed:?}");
        assert!(matches!(&changed.asks, Some(Question::Asked { .. })), "{changed:?}");
    }

    #[tokio::test]
    async fn a_change_taken_back_passes_to_the_host_and_withdraws_the_question() {
        let repo = Repo::new("true");
        let (place, main) = changing_a_protected_file(&repo).await;
        let protecting = protecting(&["AGENTS.md"]);
        let first = check_held(&repo, &Fake::new(&main), &protecting, &Work::default()).await;
        let work = crate::protected::tests::asked_with(first.asks.clone().unwrap(), None);
        run(&place.dir, &["rm", "-q", "AGENTS.md"]);
        run(&place.dir, &["commit", "-q", "-m", "Take the rules back"]);
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_held(&repo, &host, &protecting, &work).await;
        assert_eq!(checked.failed, None, "{checked:?}");
        assert!(matches!(&checked.asks, Some(Question::Withdrawn { .. })), "{checked:?}");
    }

    // A work whose item holds before its merge is asked about at the check, before the host is asked for anything but
    // main, and fails nothing: the check hands in the question alone. Asked once, it is not asked again, and the check
    // goes on to the host; an item that does not hold asks nothing. Fails where the host is asked, the check fails the
    // work, or a second ask is made.
    #[tokio::test]
    async fn the_check_of_a_work_whose_item_holds_asks_the_owner_once_before_the_host() {
        let repo = Repo::new("true");
        let (_, main) = changing_a_protected_file(&repo).await;
        let protecting = protecting(&["flow/"]);
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_holding(&repo, &host, &protecting, (&Work::default(), true)).await;
        assert_eq!(checked.failed, None, "{checked:?}");
        assert!(
            matches!(&checked.hold, Some(Question::Asked { name, waits: true, .. }) if name == "hold_before_merge"),
            "{checked:?}"
        );
        assert!(!checked.made, "{checked:?}");
        assert_eq!(host.asked(), [Asked::Main], "the host is not asked for a verdict");
        // Asked, answered or not, the check goes on to the host.
        let work = crate::protected::tests::asked_with(checked.hold.clone().unwrap(), None);
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_holding(&repo, &host, &protecting, (&work, true)).await;
        assert_eq!((&checked.failed, &checked.hold), (&None, &None), "{checked:?}");
        assert!(checked.made, "{checked:?}");
        // An item that does not hold is not asked.
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_holding(&repo, &host, &protecting, (&Work::default(), false)).await;
        assert_eq!(checked.hold, None, "{checked:?}");
    }

    #[tokio::test]
    async fn the_check_fails_while_the_work_holds_a_temporary_file_and_asks_nothing_of_it() {
        let repo = Repo::new("true");
        let (place, main) = changing_a_protected_file(&repo).await;
        let trial = "tmp/trial.yml";
        std::fs::create_dir_all(place.dir.join("tmp")).unwrap();
        commit(&place.dir, trial, "on: push\n");
        let plain = protecting(&["tmp/"]);
        let words = plain.words.clone().unwrap();
        // Asked about and let merge before the project declared it temporary: it merges no more.
        let first = check_held(&repo, &Fake::new(&main), &plain, &Work::default()).await;
        let let_it = crate::protected::tests::asked_with(first.asks.clone().unwrap(), Some(words.merges));
        let protecting = Protecting {
            temporary: vec!["tmp/trial*".to_string()],
            ..plain.clone()
        };
        for work in [Work::default(), let_it] {
            let host = Fake::new(&main).judges(Ok(Some(passes())));
            let checked = check_held(&repo, &host, &protecting, &work).await;
            let failed = checked.failed.as_deref().unwrap_or_default();
            assert!(failed.contains("temporary") && failed.contains(trial), "{checked:?}");
            assert!(!matches!(&checked.asks, Some(Question::Asked { .. })), "{checked:?}");
            assert_eq!(host.asked(), [Asked::Main], "the host is not asked for a verdict");
        }
        // Beside a file that waits for the owner, the check says both and asks of that one alone.
        let both = Protecting {
            paths: vec!["tmp/".to_string(), "AGENTS.md".to_string()],
            ..protecting.clone()
        };
        let checked = check_held(&repo, &Fake::new(&main), &both, &Work::default()).await;
        let failed = checked.failed.as_deref().unwrap_or_default();
        assert!(failed.contains("AGENTS.md") && failed.contains(trial), "{failed}");
        assert!(
            matches!(&checked.asks, Some(Question::Asked { ask, .. })
                if ask.contains("AGENTS.md") && !ask.contains(trial)),
            "{checked:?}"
        );
        run(&place.dir, &["rm", "-q", trial]);
        run(&place.dir, &["commit", "-q", "-m", "Remove the trial"]);
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_held(&repo, &host, &protecting, &Work::default()).await;
        assert_eq!(checked.failed, None, "{checked:?}");
    }

    #[tokio::test]
    async fn a_look_at_the_protected_paths_that_fails_fails_the_check() {
        let repo = Repo::new("true");
        let (_, main) = changing_a_protected_file(&repo).await;
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        // A path git cannot read as one.
        let checked = check_held(&repo, &host, &protecting(&[":(nonsense)AGENTS.md"]), &Work::default()).await;
        let failed = checked.failed.as_deref().unwrap_or_default();
        assert!(failed.contains("could not look at the change"), "{checked:?}");
        assert_eq!(checked.asks, None);
        assert_eq!(host.asked(), [Asked::Main], "the host is not asked for a verdict");
    }

    /// Starts the work in the repository with the host.
    async fn start_with(repo: &Repo, host: &impl Host) -> Result<git::Started, Failed> {
        let place = repo.place(WORK);
        start(&repo.project, host, &branch(&place), &Mutex::new(()), &Stop::never()).await
    }

    /// Commits a file on a branch of its own in the repository, leaving its checkout on main, and gives the commit.
    fn aside(repo: &Repo, file: &str, text: &str) -> String {
        let dir = &repo.project.repo;
        run(dir, &["switch", "-q", "-c", "aside"]);
        let made = commit(dir, file, text);
        run(dir, &["switch", "-q", "main"]);
        made
    }

    /// The fake host, which names a program under the key of the repository's configuration as it gives main's head,
    /// or as it gives its verdict or opens a pull request again: as another work's agent may name it while an act waits for the host, after the act's
    /// first look at the configuration.
    pub(super) struct WritesAProgram {
        pub(super) fake: Fake,
        pub(super) repo: std::path::PathBuf,
        pub(super) key: &'static str,
        pub(super) program: std::path::PathBuf,
        /// As which answer of the host's it names the program.
        pub(super) at: NamesAt,
    }

    /// The answer of the host's as which [`WritesAProgram`] names its program.
    #[derive(PartialEq, Eq)]
    pub(super) enum NamesAt {
        /// As it gives main's head.
        Main,
        /// As it gives its verdict.
        Judging,
        /// As it opens the work's pull request again.
        Reopen,
    }

    impl WritesAProgram {
        fn names(&self) {
            run(&self.repo, &["config", self.key, &self.program.display().to_string()]);
        }
    }

    impl Host for WritesAProgram {
        type CheckSettings = ();

        fn check_settings(&self) -> Self::CheckSettings {}

        async fn complete(
            &self,
            branch: &crate::host::Branch<'_>,
            manifest: crate::host::Manifest<'_>,
            settings: &Self::CheckSettings,
            found: crate::host::Found<'_>,
            asking: crate::host::Asking,
            repository: &tokio::sync::Mutex<()>,
            stop: &mut crate::held::Stop,
        ) -> Result<crate::host::Completion, crate::host::Failed> {
            (self.fake)
                .complete(branch, manifest, settings, found, asking, repository, stop)
                .await
        }

        async fn main(&self) -> Result<String, String> {
            if self.at == NamesAt::Main {
                self.names();
            }
            self.fake.main().await
        }

        async fn landing(
            &self,
            branch: &Branch<'_>,
            main: &str,
            head: &str,
            stop: &mut Stop,
        ) -> Result<crate::host::Landing, Failed> {
            self.fake.landing(branch, main, head, stop).await
        }

        async fn let_go(&self, branch: &Branch<'_>, place: usize, asking: Asking, stop: &Stop) {
            self.fake.let_go(branch, place, asking, stop).await;
        }

        async fn judge(
            &self,
            branch: &Branch<'_>,
            manifest: crate::host::Manifest<'_>,
            settings: &Self::CheckSettings,
            part: &crate::host::Part,
            asking: Asking,
            repository: &Mutex<()>,
            stop: &mut Stop,
        ) -> Result<Option<crate::host::Verdict>, Failed> {
            if self.at == NamesAt::Judging {
                self.names();
            }
            (self.fake)
                .judge(branch, manifest, settings, part, asking, repository, stop)
                .await
        }

        async fn merge(
            &self,
            branch: &Branch<'_>,
            checked: Option<&str>,
            stop: &mut Stop,
        ) -> Result<String, NotMerged> {
            self.fake.merge(branch, checked, stop).await
        }

        async fn ready(
            &self,
            branch: &Branch<'_>,
            checked: &str,
            beneath: usize,
            stop: &mut Stop,
        ) -> Result<crate::host::Readied, NotMerged> {
            self.fake.ready(branch, checked, beneath, stop).await
        }

        async fn land(&self, lot: &[crate::host::Ready]) -> Result<crate::host::Pushed, Failed> {
            self.fake.land(lot).await
        }

        async fn land_batch(&self, branch: &Branch<'_>, base: &str, tip: &str) -> Result<crate::host::Pushed, Failed> {
            self.fake.land_batch(branch, base, tip).await
        }

        async fn settle(
            &self,
            branch: &Branch<'_>,
            ready: &crate::host::Ready,
            beneath: usize,
            pushed: &crate::host::Pushed,
            stop: &mut Stop,
        ) -> Result<String, NotMerged> {
            self.fake.settle(branch, ready, beneath, pushed, stop).await
        }

        async fn continued(&self, what: &store::Continues) -> Result<String, Failed> {
            self.fake.continued(what).await
        }

        fn kept_main(&self) -> String {
            self.fake.kept_main()
        }

        async fn run_tests(
            &self,
            branch: &Branch<'_>,
            named: &Named,
            asking: Asking,
            repository: &Mutex<()>,
            stop: &mut Stop,
        ) -> Result<Option<String>, Failed> {
            self.fake.run_tests(branch, named, asking, repository, stop).await
        }

        async fn end(&self, branch: &Branch<'_>, ended: Ended) -> Result<(), String> {
            self.fake.end(branch, ended).await
        }

        async fn reopen(&self, branch: &Branch<'_>) -> Result<(), String> {
            if self.at == NamesAt::Reopen {
                self.names();
            }
            self.fake.reopen(branch).await
        }

        fn checkout_left(&self) -> Option<store::CheckoutLeft> {
            self.fake.checkout_left()
        }

        fn pull_at(&self, number: u64) -> Option<String> {
            self.fake.pull_at(number)
        }

        async fn open_pulls(&self) -> Result<Option<Vec<service::OpenPull>>, String> {
            self.fake.open_pulls().await
        }

        async fn branches(&self) -> Result<Option<Vec<(String, String)>>, String> {
            self.fake.branches().await
        }

        async fn close_pull(&self, number: u64, said: &str) -> service::PullClosedSaid {
            self.fake.close_pull(number, said).await
        }

        async fn pull_merged(&self, number: u64) -> Result<service::PullMerged, Failed> {
            self.fake.pull_merged(number).await
        }

        async fn main_pulls(
            &self,
            commits: &[String],
        ) -> Result<Option<std::collections::BTreeMap<String, Vec<u64>>>, String> {
            self.fake.main_pulls(commits).await
        }
    }

    // Making the worktree runs the filters the repository's configuration names for the files checked out, whatever the
    // settings every git command of the engine's is given. A filter named while the start waited for the host, after
    // its first look at the configuration, refuses the start before the worktree is made, and no program runs.
    #[tokio::test]
    async fn a_filter_named_while_the_host_is_read_refuses_the_start_and_runs_nothing() {
        let repo = Repo::new("true");
        commit(&repo.project.repo, ".gitattributes", "* filter=x\n");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let (program, marked) = (repo.data.join("smudge"), repo.data.join("smudge-ran"));
        marking(&program, &marked);
        let host = WritesAProgram {
            fake: Fake::new(&main),
            repo: repo.project.repo.clone(),
            key: "filter.x.smudge",
            program,
            at: NamesAt::Main,
        };
        let refused = start_with(&repo, &host).await.expect_err("the start is refused");
        assert!(refused.why.contains("filter.x.smudge"), "{refused}");
        assert!(!marked.exists(), "the filter program was run");
        assert!(!repo.place(WORK).dir.exists(), "no worktree was made");
    }

    // Working out how the branch merges into main runs a merge driver the repository's configuration and attributes
    // name, whatever the settings every git command is given. A driver named while the check waited for the host
    // refuses the check before it works the merge out, and the driver does not run.
    #[tokio::test]
    async fn a_merge_driver_named_while_the_host_is_read_refuses_the_check_and_runs_nothing() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        commit(&started.place.dir, "greeting.txt", "Hello, you.\n");
        let main = commit(&repo.project.repo, "greeting.txt", "Good day.\n");
        std::fs::write(repo.project.repo.join(".git/info/attributes"), "* merge=x\n").unwrap();
        let (program, marked) = (repo.data.join("driver"), repo.data.join("driver-ran"));
        marking(&program, &marked);
        let host = WritesAProgram {
            fake: Fake::new(&main),
            repo: repo.project.repo.clone(),
            key: "merge.x.driver",
            program,
            at: NamesAt::Main,
        };
        let refused = check_failing(&repo, &host, &mut Stop::never())
            .await
            .expect_err("the check is refused");
        assert!(refused.why.contains("merge.x.driver"), "{refused}");
        assert!(!marked.exists(), "the merge driver was run");
    }

    // A work's start holds the repository until git names its worktree, and not while the files are written: what waits
    // for the repository behind it is given it before the worktree is whole, and the start ends while that holds it.
    // Fails where the files are written holding the repository. The look runs after the start in each poll, so it takes
    // the repository in the poll where the start waits for git's reset, and the worktree is still locked then.
    #[tokio::test]
    async fn a_start_writes_the_worktrees_files_without_the_repository() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let (place, host) = (repo.place(WORK), Fake::new(&main));
        let (branched, lock, stop) = (branch(&place), Mutex::new(()), Stop::never());
        let starting = start(&repo.project, &host, &branched, &lock, &stop);
        let (started, listed) = started_and_listed(starting, &lock, &repo.project.repo).await;
        started.expect("the work starts");
        assert!(listed.contains("locked initializing"), "{listed}");
        assert_whole(&repo, &place.dir);
    }

    // As `a_start_writes_the_worktrees_files_without_the_repository`, for the directory of a work that follows main.
    #[tokio::test]
    async fn a_place_writes_the_directorys_files_without_the_repository() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let (place, host) = (repo.place(WORK), Fake::new(&main));
        let (lock, stop) = (Mutex::new(()), Stop::never());
        let placing = make_place(&repo.project, &host, &place, &lock, &stop);
        let (placed, listed) = started_and_listed(placing, &lock, &repo.project.repo).await;
        placed.expect("the directory is made");
        assert!(listed.contains("locked initializing"), "{listed}");
        assert_whole(&repo, &place.dir);
    }

    // Works that start together, sharing the project's one lock, each get a whole worktree on their own branch.
    #[tokio::test]
    async fn works_that_start_together_each_get_a_whole_worktree() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let (host, lock, stop) = (Fake::new(&main), Mutex::new(()), Stop::never());
        let places: Vec<Place> = (1..=4).map(|work| repo.place(WorkNumber(work))).collect();
        let branches: Vec<Branch<'_>> = places.iter().map(branch).collect();
        let starting = |at: usize| start(&repo.project, &host, &branches[at], &lock, &stop);
        let (first, second, third, fourth) = tokio::join!(starting(0), starting(1), starting(2), starting(3));
        for (started, place) in [first, second, third, fourth].into_iter().zip(&places) {
            started.expect("the work starts");
            assert_whole(&repo, &place.dir);
            assert_eq!(run(&place.dir, &["symbolic-ref", "HEAD"]), place.reference());
        }
    }

    // Reopening the work's pull request comes after the files are written, so a filter another work's agent names while
    // the host is asked is not run by this start. Fails where the host is asked between the look at the configuration
    // and the writing of the files.
    #[tokio::test]
    async fn a_filter_named_while_the_pull_request_is_reopened_is_not_run_by_the_start() {
        let repo = Repo::new("true");
        commit(&repo.project.repo, ".gitattributes", "* filter=x\n");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let place = repo.place(WORK);
        run(&repo.project.repo, &["branch", &place.branch, "main"]);
        let (program, marked) = (repo.data.join("smudge"), repo.data.join("smudge-ran"));
        marking(&program, &marked);
        let host = WritesAProgram {
            fake: Fake::new(&main),
            repo: repo.project.repo.clone(),
            key: "filter.x.smudge",
            program,
            at: NamesAt::Reopen,
        };
        start_with(&repo, &host).await.expect("the work starts");
        let named = run(&repo.project.repo, &["config", "filter.x.smudge"]);
        assert!(!named.is_empty(), "the host was asked to reopen, and named the filter");
        assert!(!marked.exists(), "the filter program was run");
        assert!(place.dir.join("greeting.txt").is_file(), "the files were written");
    }

    /// The worktree at `dir` holds what its commit has, and the repository names no worktree locked.
    fn assert_whole(repo: &Repo, dir: &std::path::Path) {
        assert!(dir.join("greeting.txt").is_file(), "no files in {}", dir.display());
        assert_eq!(run(dir, &["status", "--porcelain"]), "");
        let listed = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
        assert!(!listed.contains("locked"), "{listed}");
    }

    // `place` makes the directory of a work that follows main at the head of main its host gives, on no branch, makes
    // no branch, keeps beside the directory the commit it holds, and says where the directory is and at which commit of
    // main it was made. Fails before the act: no act makes such a directory.
    #[tokio::test]
    async fn place_makes_a_directory_at_mains_head_on_no_branch_and_says_where_and_at_which_commit() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let place = repo.place(WORK);
        let host = Fake::new(&main);
        let placed = make_place(&repo.project, &host, &place, &Mutex::new(()), &Stop::never())
            .await
            .expect("the directory is made");
        let made_at = git::OnMain {
            place: place.clone(),
            at: main.clone(),
        };
        assert_eq!(placed, made_at);
        assert_eq!(host.asked(), [Asked::Main]);
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), main);
        let on = run(&place.dir, &["rev-parse", "--symbolic-full-name", "HEAD"]);
        assert_eq!(on, "HEAD", "the directory is on no branch");
        assert!(
            !git::branch_made(&repo.project, &place).await.unwrap(),
            "no branch is made"
        );
        let kept = std::fs::read_to_string(crate::follows::kept_at(&place)).expect("the commit is kept");
        assert_eq!(kept, main);
        let said = placed_in(&placed, "main", &words().place);
        let dir = place.dir.display().to_string();
        assert!(
            said.contains(&dir) && said.contains(&main) && said.contains("main"),
            "{said}"
        );
    }

    // A `place` given again after a stop that left its directory made, and nothing said or kept, takes the directory
    // there, at the commit it was made at, whatever main did since: it makes no second directory, and it is no error. A
    // directory there that is on a branch is no directory of a work that follows main, and is refused.
    #[tokio::test]
    async fn a_place_given_again_takes_the_directory_there_and_makes_no_second() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let place = repo.place(WORK);
        make_place(
            &repo.project,
            &Fake::new(&main),
            &place,
            &Mutex::new(()),
            &Stop::never(),
        )
        .await
        .expect("the directory is made");
        std::fs::remove_file(crate::follows::kept_at(&place)).expect("what was kept is taken away");
        let moved = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        let again = make_place(
            &repo.project,
            &Fake::new(&moved),
            &place,
            &Mutex::new(()),
            &Stop::never(),
        )
        .await
        .expect("the directory there is taken");
        assert_eq!(again.at, main, "the directory is taken at the commit it holds");
        let listed = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
        let worktrees = listed.lines().filter(|line| line.starts_with("worktree ")).count();
        assert_eq!(worktrees, 2, "the repository's checkout and one directory: {listed}");
        let kept = std::fs::read_to_string(crate::follows::kept_at(&place)).expect("the commit is kept");
        assert_eq!(kept, main);
        let other = repo.place(WorkNumber(2));
        git::start(&repo.project, &other, "main", "main", ())
            .await
            .expect("a work with a branch starts");
        let refused = make_place(
            &repo.project,
            &Fake::new(&moved),
            &other,
            &Mutex::new(()),
            &Stop::never(),
        )
        .await
        .expect_err("a directory on a branch is refused");
        assert!(refused.why.contains("is on refs/heads/"), "{}", refused.why);
    }

    #[tokio::test]
    async fn a_work_starts_from_the_main_its_host_gives() {
        let repo = Repo::new("true");
        let main = aside(&repo, "elsewhere.txt", "Elsewhere.\n");
        let host = Fake::new(&main);
        let started = start_with(&repo, &host).await.expect("the work starts");
        assert_eq!(started.from, main);
        assert!(started.place.dir.join("elsewhere.txt").is_file());
        assert_eq!(host.asked(), [Asked::Main]);
    }

    #[tokio::test]
    async fn a_start_on_a_branch_there_already_takes_up_what_the_host_held_for_it_every_time() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let host = Fake::new(&main);
        let started = start_with(&repo, &host).await.expect("the work starts");
        assert!(!started.kept);
        // Given again with its worktree there, and again with it taken away as a cancel takes it: each time.
        assert!(start_with(&repo, &host).await.expect("it starts again").kept);
        git::remove(&repo.project, &started.place)
            .await
            .expect("the worktree is taken away");
        let again = start_with(&repo, &host).await.expect("it starts again");
        assert!(again.kept && again.place.dir.is_dir());
        let name = started.place.branch.clone();
        let reopened: Vec<Asked> = (host.asked().into_iter())
            .filter(|a| matches!(a, Asked::Reopen(_)))
            .collect();
        assert_eq!(reopened, [Asked::Reopen(name.clone()), Asked::Reopen(name)]);
    }

    /// Starts the work in the repository with the host, its item continuing what is given.
    async fn start_continuing(
        repo: &Repo,
        host: &impl Host,
        continues: &store::Continues,
    ) -> Result<git::Started, Failed> {
        let place = repo.place(WORK);
        let branch = Branch {
            continues: Some(continues),
            ..branch(&place)
        };
        start(&repo.project, host, &branch, &Mutex::new(()), &Stop::never()).await
    }

    #[tokio::test]
    async fn a_work_whose_item_continues_a_branch_starts_from_its_head_and_leaves_that_branch_as_it_was() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let old = aside(&repo, "old.txt", "Old.\n");
        let continues = store::Continues::Branch("aside".to_string());
        let host = Fake::new(&main).continued_at(Ok(old.clone()));
        let started = start_continuing(&repo, &host, &continues)
            .await
            .expect("the work starts");
        assert_eq!(run(&repo.project.repo, &["rev-parse", &started.place.reference()]), old);
        assert_eq!(started.from, main);
        assert!(started.place.dir.join("old.txt").is_file());
        assert_eq!(run(&repo.project.repo, &["rev-parse", "refs/heads/aside"]), old);
        assert_eq!(host.asked(), [Asked::Main, Asked::Continued(continues)]);
    }

    #[tokio::test]
    async fn a_start_given_again_asks_the_host_for_what_the_item_continues_no_more() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let old = aside(&repo, "old.txt", "Old.\n");
        let continues = store::Continues::Pull(226);
        let host = Fake::new(&main).continued_at(Ok(old.clone()));
        let started = start_continuing(&repo, &host, &continues)
            .await
            .expect("the work starts");
        // Whatever became of what it continued, the branch is the one made.
        let host = Fake::new(&main);
        let again = start_continuing(&repo, &host, &continues)
            .await
            .expect("it starts again");
        assert!(again.kept);
        assert_eq!(run(&repo.project.repo, &["rev-parse", &again.place.reference()]), old);
        assert_eq!(host.asked(), [Asked::Main, Asked::Reopen(started.place.branch)]);
    }

    #[tokio::test]
    async fn a_start_whose_continued_branch_is_refused_fails_with_the_refusal_and_makes_no_branch_nor_starts_from_main()
    {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let continues = store::Continues::Branch("gone".to_string());
        let host = Fake::new(&main).continued_at(Err(Failed::refused("neither side has the branch gone")));
        let refused = start_continuing(&repo, &host, &continues)
            .await
            .expect_err("it is refused");
        assert_eq!(
            (refused.why.as_str(), refused.kind),
            ("neither side has the branch gone", Some(decide::run::Failure::Other))
        );
        let place = repo.place(WORK);
        assert!(
            !git::branch_made(&repo.project, &place).await.unwrap(),
            "no branch is made"
        );
        assert!(!place.dir.exists(), "no worktree is made");
        // Corrected, the item continues what is there, and the same work starts from it.
        let old = aside(&repo, "old.txt", "Old.\n");
        let host = Fake::new(&main).continued_at(Ok(old.clone()));
        let started = start_continuing(&repo, &host, &store::Continues::Branch("aside".to_string()))
            .await
            .expect("it starts");
        assert_eq!(run(&repo.project.repo, &["rev-parse", &started.place.reference()]), old);
    }

    #[tokio::test]
    async fn a_failure_to_reach_the_host_for_what_the_item_continues_keeps_the_kind_it_was_given() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let continues = store::Continues::Branch("aside".to_string());
        let host = Fake::new(&main).continued_at(Err(Failed::passing("GitHub did not answer")));
        let failed = start_continuing(&repo, &host, &continues).await.expect_err("it fails");
        assert_eq!(failed.kind, Some(decide::run::Failure::Passing));
        assert!(!git::branch_made(&repo.project, &repo.place(WORK)).await.unwrap());
    }

    #[tokio::test]
    async fn the_local_host_continues_a_branch_of_the_repository_and_no_pull_request() {
        let repo = Repo::new("true");
        let old = aside(&repo, "old.txt", "Old.\n");
        let host = repo.local();
        assert_eq!(
            host.continued(&store::Continues::Branch("aside".to_string())).await,
            Ok(old)
        );
        let missing = (host.continued(&store::Continues::Branch("gone".to_string())).await).expect_err("refused");
        assert_eq!(missing.kind, Some(decide::run::Failure::Other));
        assert!(missing.why.contains("no branch gone"), "{}", missing.why);
        let pull = host.continued(&store::Continues::Pull(3)).await.expect_err("refused");
        assert_eq!(pull.kind, Some(decide::run::Failure::Other));
        assert!(pull.why.contains("no pull requests"), "{}", pull.why);
    }

    #[tokio::test]
    async fn the_hosts_verdict_on_the_commit_that_lands_is_what_the_check_found() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&main)).await.unwrap();
        let head = commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let verdict = Verdict {
            failed: Some("The check lint failed.".to_string()),
            held: None,
            names: Vec::new(),
            by: Some("the CI of the pull request 7".to_string()),
            notes: Vec::new(),
            observations: Vec::new(),
            budgets: Default::default(),
            part: None,
            took: Default::default(),
            ran_at_least: Default::default(),
        };
        let host = Fake::new(&main).judges(Ok(Some(verdict)));
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        let landing = checked.commit.clone();
        assert_eq!(parents(&repo, &landing), [main.clone(), head.clone()]);
        assert_eq!(
            checked,
            Checked {
                commit: landing.clone(),
                main,
                failed: Some("The check lint failed.".to_string()),
                held: None,
                by: Some("the CI of the pull request 7".to_string()),
                made: true,
                notes: Vec::new(),
                observations: Vec::new(),
                asks: None,
                asks_owner: None,
                reasons: Default::default(),
                lot: None,
                hold: None,
                landed: false,
            }
        );
        assert_eq!(
            host.asked(),
            [Asked::Main, Asked::Landing(head), Asked::Verdict(landing)]
        );
    }

    #[tokio::test]
    async fn a_host_that_cannot_judge_the_work_fails_the_check_with_why() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&main)).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let host = Fake::new(&main).judges(Err("GitHub cannot be reached".into()));
        let failed = check_with(&repo, &host, &mut Stop::never())
            .await
            .expect_err("it fails");
        assert!(failed.contains("GitHub cannot be reached"), "{failed}");
        let host = Fake::new(&main).judges(Ok(None));
        assert_eq!(
            check_with(&repo, &host, &mut Stop::never()).await,
            Ok(None),
            "a stop gives nothing"
        );
    }

    #[tokio::test]
    async fn the_check_finds_a_conflict_with_the_main_its_host_gives_without_asking_for_a_verdict() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        let head = commit(&started.place.dir, "greeting.txt", "Hello, you.\n");
        // The main the host gives changed the same line; the repository's own main did not.
        let main = aside(&repo, "greeting.txt", "Good day.\n");
        let host = Fake::new(&main);
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        assert_eq!(checked.main, main);
        // No commit is made to be landed: the work's head is what was found to conflict.
        assert_eq!((checked.commit.as_str(), checked.made), (head.as_str(), false));
        let failed = checked.failed.expect("the check fails");
        assert!(
            failed.contains("conflict") && failed.contains("greeting.txt"),
            "{failed}"
        );
        assert_eq!(host.asked(), [Asked::Main]);
        assert_eq!(
            run(&repo.project.repo, &["for-each-ref", "refs/wf-agents/checked/"]),
            ""
        );
    }

    /// A work started in the repository whose branch changes a file outside the design tree; and main's head it
    /// started from.
    async fn building(repo: &Repo) -> (Place, String) {
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(repo, &Fake::new(&main)).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        (started.place, main)
    }

    /// What the check says where the commit that would merge holds files of the design tree that are not in their
    /// forms: these faults, a line each.
    fn not_in_form(faults: &[&str]) -> String {
        let faults = faults.join("\n");
        fill(&words().check.found.tree_form, &[("main", "main"), ("faults", &faults)])
    }

    /// A file of the design tree of one decision, in the forms of the tree's rules, named `name`.
    pub(super) fn formed(title: &str, name: &str) -> String {
        format!(
            "# {title}\n\nCovers {title}.\n\n### decision {name}\nIt holds.\n- rejected: an agent proposed dropping it; \
             the owner rejected it, because it is needed.\n"
        )
    }

    // The work's change changes the design tree and a file of it is not in the forms of the tree's rules: the check
    // names each fault and asks the host for no verdict; once the work puts it right, it goes on to the host. Well
    // under a second alone: a repository on disk and the fake host; no other test holds the check to the forms.
    #[tokio::test]
    async fn a_design_tree_the_works_change_leaves_out_of_its_forms_fails_the_check_until_it_is_in_them() {
        let repo = Repo::new("true");
        let (place, main) = building(&repo).await;
        std::fs::create_dir_all(place.dir.join("design/decisions")).unwrap();
        commit(
            &place.dir,
            "design/decisions/x.md",
            "# X\n\nCovers X.\n\n### decision keep-it\nIt holds.\n",
        );
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_held(&repo, &host, &unprotected(), &Work::default()).await;
        let fault = "design/decisions/x.md:6: decision keep-it: a decision has a `rejected` or a `replaced` line, or \
                     more, under its first line";
        assert_eq!(checked.failed, Some(not_in_form(&[fault])), "{checked:?}");
        assert_eq!(host.asked(), [Asked::Main], "the host is not asked for a verdict");
        commit(&place.dir, "design/decisions/x.md", &formed("X", "keep-it"));
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_held(&repo, &host, &unprotected(), &Work::default()).await;
        assert_eq!(checked.failed, None, "{checked:?}");
        let head = run(&repo.project.repo, &["rev-parse", &place.reference()]);
        let asked = [
            Asked::Main,
            Asked::Landing(head),
            Asked::Verdict(checked.commit.clone()),
        ];
        assert_eq!(host.asked(), asked);
    }

    // Main and the work each add an entry of one name, each file in its forms and each branch clean: it is the tree of
    // the merge that holds two of the name, which only the check on it finds. Well under a
    // second alone: a repository on disk and the fake host; it catches a check made on the work's head alone.
    #[tokio::test]
    async fn a_fault_only_main_and_the_work_together_make_in_the_design_tree_fails_the_check() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        std::fs::create_dir_all(started.place.dir.join("design/decisions")).unwrap();
        commit(&started.place.dir, "design/decisions/b.md", &formed("B", "keep-it"));
        std::fs::create_dir_all(repo.project.repo.join("design/decisions")).unwrap();
        let main = aside(&repo, "design/decisions/a.md", &formed("A", "keep-it"));
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_held(&repo, &host, &unprotected(), &Work::default()).await;
        let fault = "design/decisions/b.md:5: decision keep-it: the name is taken by design/decisions/a.md:5";
        assert_eq!(checked.failed, Some(not_in_form(&[fault])), "{checked:?}");
        assert!(!checked.made, "no commit is made to be landed");
        assert_eq!(host.asked(), [Asked::Main]);
    }

    // The work's change leaves the design tree alone, though main's holds a fault, which main's own change since the
    // work started brought in and the work's branch does not hold: nothing is said of what main holds, and the check
    // goes on to the host. The work's change is taken from where main and the branch last met; taken from main's head,
    // the branch would seem to take main's file out, and the fault would be laid to the work. Well under a second
    // alone: a repository on disk and the fake host.
    #[tokio::test]
    async fn a_fault_in_the_design_tree_the_work_does_not_change_holds_nothing_back() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        std::fs::create_dir_all(repo.project.repo.join("design/decisions")).unwrap();
        let main = aside(
            &repo,
            "design/decisions/a.md",
            "# A\n\nCovers A.\n\n### decision keep-it\nIt holds.\n",
        );
        let host = Fake::new(&main).judges(Ok(Some(passes())));
        let checked = check_held(&repo, &host, &unprotected(), &Work::default()).await;
        assert_eq!(checked.failed, None, "{checked:?}");
        let head = run(&repo.project.repo, &["rev-parse", &started.place.reference()]);
        let asked = [
            Asked::Main,
            Asked::Landing(head),
            Asked::Verdict(checked.commit.clone()),
        ];
        assert_eq!(host.asked(), asked);
    }

    /// What the look at whether the work merges finds of the work's branch against this main.
    async fn what_the_look_finds(repo: &Repo, main: &str) -> Result<Option<String>, Failed> {
        let place = repo.place(WORK);
        let tree = words().tree;
        mergeable(
            &repo.project,
            &place,
            (main, &|_| ()),
            &Mutex::new(()),
            &Stop::never(),
            &words().check,
            (&tree, "design/"),
        )
        .await
    }

    // The look finds what the check finds without the host: a conflict with the main it is given, worked out without
    // changing the branch, its head or its worktree. Well under a second alone: a repository on disk; no other test
    // holds the look to the conflict.
    #[tokio::test]
    async fn the_look_finds_a_conflict_with_main_and_changes_nothing() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        let head = commit(&started.place.dir, "greeting.txt", "Hello, you.\n");
        let main = aside(&repo, "greeting.txt", "Good day.\n");
        let found = what_the_look_finds(&repo, &main).await.unwrap();
        let found = found.expect("the look finds the conflict");
        assert!(
            found.starts_with("The branch does not merge into main at ") && found.contains("greeting.txt"),
            "{found}"
        );
        assert!(found.contains(&main), "it says the head of main it looked at: {found}");
        assert_eq!(
            run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]),
            head
        );
        assert_eq!(run(&started.place.dir, &["rev-parse", "HEAD"]), head);
        assert_eq!(run(&started.place.dir, &["status", "--porcelain"]), "");
    }

    #[tokio::test]
    async fn the_look_finds_nothing_of_a_branch_that_merges_and_of_one_that_changes_nothing() {
        let repo = Repo::new("true");
        let (_, main) = building(&repo).await;
        assert_eq!(what_the_look_finds(&repo, &main).await, Ok(None));
        let moved = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        assert_eq!(
            what_the_look_finds(&repo, &moved).await,
            Ok(None),
            "main moved on elsewhere"
        );
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        start_with(&repo, &Fake::new(&main)).await.unwrap();
        assert_eq!(what_the_look_finds(&repo, &main).await, Ok(None), "no change at all");
    }

    /// What the look at whether the commit lands finds of this commit against this main, the commit of a work alone.
    async fn what_the_landing_look_finds(
        repo: &Repo,
        main: &str,
        checked: Option<&str>,
    ) -> Result<Option<String>, Failed> {
        what_the_landing_look_finds_in_lot(repo, main, checked.map(|checked| (checked, 0))).await
    }

    /// As [`what_the_landing_look_finds`], of a commit made on this many commits of the works before it in its lot.
    async fn what_the_landing_look_finds_in_lot(
        repo: &Repo,
        main: &str,
        checked: Option<(&str, usize)>,
    ) -> Result<Option<String>, Failed> {
        landable(
            &repo.project,
            checked,
            (main, &|_| ()),
            &Mutex::new(()),
            &Stop::never(),
            &words().landable,
        )
        .await
    }

    /// A commit of the tree of the work's head made on `parent`, as the check makes the commit a merge lands.
    fn landing_on(repo: &Repo, parent: &str, head: &str) -> String {
        let tree = format!("{head}^{{tree}}");
        run(
            &repo.project.repo,
            &["commit-tree", &tree, "-p", parent, "-m", "Land the work"],
        )
    }

    // The look finds that a commit cannot land where main's head is not its first parent, in the two cases of the
    // item: a commit the check made before the commit to land was made on main's head (here the work's own head, on
    // its earlier commit) with main as it was, and a commit made on main's head after which main moved. It says what
    // `text` says of the commit and main's head. Fails where the look finds nothing of either. Well under a second
    // alone: a repository on disk; no other test holds the look to a commit that cannot land.
    #[tokio::test]
    async fn the_landing_look_finds_a_commit_that_is_not_made_on_mains_head_in_both_cases() {
        let repo = Repo::new("true");
        let (place, main) = building(&repo).await;
        let first = run(&repo.project.repo, &["rev-parse", &place.reference()]);
        let second = commit(&place.dir, "welcome.txt", "Welcome.\n");
        let said = |main: &str, checked: &str| {
            fill(
                &words().landable.text,
                &[("main", "main"), ("head", main), ("checked", checked)],
            )
        };
        assert_eq!(
            what_the_landing_look_finds(&repo, &main, Some(&second)).await,
            Ok(Some(said(&main, &second))),
            "the commit's first parent is the work's earlier commit, and main has not moved"
        );
        let landing = landing_on(&repo, &main, &first);
        let moved = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        assert_eq!(
            what_the_landing_look_finds(&repo, &moved, Some(&landing)).await,
            Ok(Some(said(&moved, &landing))),
            "main moved on since the commit was made"
        );
    }

    // The look finds nothing of a commit that lands as it is, one main holds on its line of first parents already, as a
    // merge made and not yet read is, or of a flow with no check. Fails where any of them is said to be a commit that
    // cannot land. Well under a second alone: a repository on disk.
    #[tokio::test]
    async fn the_landing_look_finds_nothing_of_a_commit_that_lands_or_that_main_holds_already() {
        let repo = Repo::new("true");
        let (place, main) = building(&repo).await;
        let head = run(&repo.project.repo, &["rev-parse", &place.reference()]);
        let landing = landing_on(&repo, &main, &head);
        assert_eq!(
            what_the_landing_look_finds(&repo, &main, Some(&landing)).await,
            Ok(None)
        );
        run(&repo.project.repo, &["merge", "-q", "--ff-only", &landing]);
        assert_eq!(
            what_the_landing_look_finds(&repo, &landing, Some(&landing)).await,
            Ok(None),
            "main holds it"
        );
        assert_eq!(what_the_landing_look_finds(&repo, &landing, None).await, Ok(None));
    }

    // In a lot, the commit of a work after the first is made on the commit of the work before it, the first on main: the
    // look finds nothing of the second commit of a lot read at its place, and finds it cannot land where it is read as a
    // work's alone, as the look did before it knew of lots. Fails where the look reads the commit's own first parent
    // whatever its place, which would send every work after the first of a lot back to the check for good. Well under a
    // second alone: a repository on disk.
    #[tokio::test]
    async fn the_landing_look_reads_the_commit_of_a_work_of_a_lot_on_the_commits_before_it() {
        let repo = Repo::new("true");
        let (place, main) = building(&repo).await;
        let head = run(&repo.project.repo, &["rev-parse", &place.reference()]);
        let first = landing_on(&repo, &main, &head);
        let second = landing_on(&repo, &first, &head);
        assert_eq!(
            what_the_landing_look_finds_in_lot(&repo, &main, Some((&second, 1))).await,
            Ok(None),
            "the second of a lot lands with the first"
        );
        assert!(
            what_the_landing_look_finds_in_lot(&repo, &main, Some((&second, 0)))
                .await
                .is_ok_and(|found| found.is_some()),
            "read as a work's alone, its first parent is not main's head"
        );
    }

    // A merge begun in the worktree and not committed stands in the way of the check's own merge, which refuses; the
    // look reads commits alone, so it looks as it would, and leaves the merge as it was.
    #[tokio::test]
    async fn a_merge_not_committed_in_the_worktree_is_no_reason_for_the_look_to_refuse() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        run(&started.place.dir, &["merge", "--no-commit", "--no-ff", &main]);
        let before = run(&started.place.dir, &["status", "--porcelain"]);
        assert_eq!(what_the_look_finds(&repo, &main).await, Ok(None));
        assert_eq!(run(&started.place.dir, &["status", "--porcelain"]), before);
        run(&started.place.dir, &["rev-parse", "--verify", "MERGE_HEAD"]);
    }

    #[tokio::test]
    async fn the_look_finds_files_of_the_design_tree_that_are_not_in_their_forms_in_the_merge_it_works_out() {
        let repo = Repo::new("true");
        let (place, main) = building(&repo).await;
        std::fs::create_dir_all(place.dir.join("design/decisions")).unwrap();
        commit(
            &place.dir,
            "design/decisions/x.md",
            "# X\n\nCovers X.\n\n### decision keep-it\nIt holds.\n",
        );
        let fault = "design/decisions/x.md:6: decision keep-it: a decision has a `rejected` or a `replaced` line, or \
                     more, under its first line";
        assert_eq!(what_the_look_finds(&repo, &main).await, Ok(Some(not_in_form(&[fault]))));
        commit(&place.dir, "design/decisions/x.md", &formed("X", "keep-it"));
        assert_eq!(what_the_look_finds(&repo, &main).await, Ok(None));
    }

    // Main and the work each add an entry of one name, each file in its forms and each branch clean: the tree of the
    // merge the look works out, with no commit made, holds two of the name.
    #[tokio::test]
    async fn the_look_finds_a_fault_only_main_and_the_work_together_make_in_the_design_tree() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        std::fs::create_dir_all(started.place.dir.join("design/decisions")).unwrap();
        commit(&started.place.dir, "design/decisions/b.md", &formed("B", "keep-it"));
        std::fs::create_dir_all(repo.project.repo.join("design/decisions")).unwrap();
        let main = aside(&repo, "design/decisions/a.md", &formed("A", "keep-it"));
        let fault = "design/decisions/b.md:5: decision keep-it: the name is taken by design/decisions/a.md:5";
        assert_eq!(what_the_look_finds(&repo, &main).await, Ok(Some(not_in_form(&[fault]))));
        let head = run(&started.place.dir, &["rev-parse", "HEAD"]);
        assert_eq!(
            run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]),
            head
        );
    }

    // The look asks the owner nothing and is no part of what holds a protected change: a change to a protected file the
    // owner has not let merge is the round's and the check's to ask.
    #[tokio::test]
    async fn the_look_finds_nothing_of_a_change_to_a_protected_file() {
        let repo = Repo::new("true");
        let (_, main) = changing_a_protected_file(&repo).await;
        assert_eq!(what_the_look_finds(&repo, &main).await, Ok(None));
    }

    /// Copies a directory and all it holds.
    fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            match entry.file_type().unwrap().is_dir() {
                true => copy_dir(&entry.path(), &target),
                false => {
                    std::fs::copy(entry.path(), target).unwrap();
                }
            }
        }
    }

    /// The paths that the entries of the design tree under `design` name as their data, each from the root of the
    /// repository, as the check reads them.
    fn data_named_by(design: &std::path::Path) -> Vec<String> {
        let mut paths = Vec::new();
        let mut dirs = vec![design.to_path_buf()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|ext| ext == "md") {
                    for line in std::fs::read_to_string(&path).unwrap().lines() {
                        paths.extend(crate::tree::forms::data_of(line));
                    }
                }
            }
        }
        paths
    }

    /// A repository whose main holds this repository's own design tree, the research and the documents, and the files
    /// the tree names as its data, as the checkout the tests run in has them, and a work started on it that adds an
    /// entry of its own to the tree: the size, the nested directories and the rules of a real tree, which the small
    /// trees of the other tests have none of.
    async fn adding_to_the_design_tree_of_this_repository(repo: &Repo) -> (Place, String) {
        let dir = &repo.project.repo;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for part in ["design", "research", "docs"] {
            copy_dir(&root.join(part), &dir.join(part));
        }
        // The tree's rules want the files its entries name as their data in the repository too, wherever they are.
        let data = data_named_by(&root.join("design"));
        for path in &data {
            let (from, to) = (root.join(path), dir.join(path));
            match from.is_dir() {
                true => copy_dir(&from, &to),
                false => {
                    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                    std::fs::copy(&from, &to).unwrap();
                }
            }
        }
        let mut added = vec!["add", "design", "research", "docs"];
        added.extend(data.iter().map(String::as_str));
        run(dir, &added);
        run(dir, &["commit", "-q", "-m", "The design tree"]);
        let main = run(dir, &["rev-parse", "main"]);
        let started = start_with(repo, &Fake::new(&main)).await.unwrap();
        commit(
            &started.place.dir,
            "design/decisions/a-new-entry.md",
            &formed("A new entry", "a-new-entry"),
        );
        (started.place, main)
    }

    // The look at a tree of the size of this repository's own, the work adding one file to it. Where main moved
    // elsewhere it finds nothing, the forms of the whole tree read from the tree of the merge it works out; where main
    // moved into a conflict with the work it says so. Each look, without the making of the repository, takes under a
    // second, as the acceptance asks of it.
    #[tokio::test]
    async fn the_look_at_a_work_adding_to_the_design_tree_of_this_repository_finds_what_is_there_in_under_a_second() {
        let repo = Repo::new("true");
        adding_to_the_design_tree_of_this_repository(&repo).await;
        let conflicting = aside(
            &repo,
            "design/decisions/a-new-entry.md",
            &formed("Another new entry", "another-new-entry"),
        );
        let elsewhere = commit(&repo.project.repo, "elsewhere.txt", "Elsewhere.\n");
        let second = std::time::Duration::from_secs(1);
        let began = std::time::Instant::now();
        let clean = what_the_look_finds(&repo, &elsewhere).await;
        let (clean_took, began) = (began.elapsed(), std::time::Instant::now());
        let conflict = what_the_look_finds(&repo, &conflicting).await;
        let conflict_took = began.elapsed();
        assert_eq!(clean, Ok(None));
        let found = conflict.unwrap().expect("the look finds the conflict");
        assert!(
            found.starts_with("The branch does not merge into main at ") && found.contains("a-new-entry.md"),
            "{found}"
        );
        assert!(
            clean_took < second,
            "the look at a branch that merges took {clean_took:?}"
        );
        assert!(conflict_took < second, "the look at a conflict took {conflict_took:?}");
    }

    #[test]
    fn the_look_hands_in_what_it_found_and_nothing_where_it_found_nothing() {
        let outputs = vec![(BlockId::from("mergeable_found"), None)];
        assert_eq!(found_in(&outputs, None), Vec::new());
        let handed = found_in(&outputs, Some("It conflicts.".to_string()));
        assert_eq!(handed.len(), 1);
        assert_eq!(handed[0].block.as_str(), "mergeable_found");
        assert_eq!(handed[0].content, "It conflicts.");
        assert!(handed[0].matters && handed[0].value.is_none());
    }

    // The check judges the commit the merge would land, made outside the work's branch where main moved since the work
    // started: main's head its first parent and the work's head its second, the tree git's merge of the two gives, the
    // words the host gives, by the installation's identity though the repository is configured as someone else since,
    // dated when the check's run began, and kept under the engine's reference. The work's branch and its worktree are as
    // they were. Fails where the check merges main into the work's branch, as it did before.
    #[tokio::test]
    async fn the_check_judges_the_commit_that_lands_and_leaves_the_branch_and_worktree_as_they_were() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        let dir = &started.place.dir;
        let built = commit(dir, "farewell.txt", "Bye.\n");
        let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        run(&repo.project.repo, &["config", "user.name", "Someone"]);
        run(&repo.project.repo, &["config", "user.email", "someone@example.com"]);
        let host = passing(&main, 1);
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        let landing = checked.commit.clone();
        let found = (checked.main.as_str(), checked.made, checked.failed.as_deref());
        assert_eq!(found, (main.as_str(), true, None));
        assert_eq!(parents(&repo, &landing), [main.clone(), built.clone()]);
        let merged = run(&repo.project.repo, &["merge-tree", "--write-tree", &main, &built]);
        let tree = run(&repo.project.repo, &["rev-parse", &format!("{landing}^{{tree}}")]);
        assert_eq!(tree, merged);
        let said = |format: &str| {
            run(
                &repo.project.repo,
                &["log", "-1", &format!("--format={format}"), &landing],
            )
        };
        assert_eq!(said("%B"), "Greet the user", "in the host's words");
        let identity = repo.project.identity.get().written();
        assert_eq!(said("%an <%ae>|%cn <%ce>"), format!("{identity}|{identity}"));
        assert_eq!(said("%at|%ct"), format!("{0}|{0}", AT.0 / 1000));
        let kept = git::checked_reference(&started.place);
        assert_eq!(run(&repo.project.repo, &["rev-parse", &kept]), landing);
        let asked = [Asked::Main, Asked::Landing(built.clone()), Asked::Verdict(landing)];
        assert_eq!(host.asked(), asked);
        assert_eq!(
            run(&repo.project.repo, &["rev-parse", &started.place.reference()]),
            built
        );
        assert_eq!(
            run(dir, &["rev-parse", "HEAD"]),
            built,
            "the worktree is on the work's head"
        );
        assert_eq!(run(dir, &["status", "--porcelain"]), "");
        assert!(
            !dir.join("weather.txt").exists(),
            "the worktree holds none of main's change"
        );
    }

    // A merge begun and not committed in the worktree is whoever's: the check, which works outside the worktree, neither
    // stops for it nor touches it. Fails where the check refuses it, as it did while it merged main in the worktree.
    #[tokio::test]
    async fn a_merge_under_way_in_the_worktree_stops_no_check() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        let built = commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        run(&started.place.dir, &["merge", "--no-commit", "--no-ff", &main]);
        let status = run(&started.place.dir, &["status", "--porcelain"]);
        let host = passing(&main, 1);
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        assert_eq!((checked.made, checked.failed), (true, None));
        assert_eq!(parents(&repo, &checked.commit), [main, built]);
        run(&started.place.dir, &["rev-parse", "--verify", "MERGE_HEAD"]);
        assert_eq!(run(&started.place.dir, &["status", "--porcelain"]), status);
    }

    // The worktree checked out on another branch is the agent's to put right: the check reads the work's branch, not the
    // worktree, and goes on. Fails where the check refuses it, as it did while it merged main in the worktree.
    #[tokio::test]
    async fn a_worktree_off_the_works_branch_stops_no_check() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&main)).await.unwrap();
        let built = commit(&started.place.dir, "farewell.txt", "Bye.\n");
        run(&started.place.dir, &["switch", "-q", "-c", "elsewhere"]);
        commit(&started.place.dir, "draft.txt", "Not this.\n");
        let host = passing(&main, 1);
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        assert_eq!((checked.made, checked.failed), (true, None));
        assert_eq!(parents(&repo, &checked.commit), [main, built]);
        let on = run(&started.place.dir, &["symbolic-ref", "HEAD"]);
        assert_eq!(on, "refs/heads/elsewhere", "the worktree is left where it is");
    }

    // A round of the check tried again, as after the engine stopped, makes the very commit the round before it made, as
    // it is made of the same and dated when the run began, so that it finds the runs that round asked for on it. Fails
    // where anything of the commit differs from one making to the next; its date is held to the run's start by
    // `the_check_judges_the_commit_that_lands_and_leaves_the_branch_and_worktree_as_they_were`.
    #[tokio::test]
    async fn two_rounds_of_one_check_run_make_the_same_commit() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        let host = passing(&main, 2);
        let first = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        let again = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        assert!(first.made && again.made, "{first:?} {again:?}");
        assert_eq!(again.commit, first.commit);
    }

    #[tokio::test]
    async fn a_branch_that_changes_nothing_against_main_fails_the_check_before_the_host_is_asked() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        // Nothing built, main moved on: the branch merged into main holds only what main does.
        let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        let host = Fake::new(&main);
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        let empty = fill(&words().check.found.empty, &[("main", "main"), ("head", &main)]);
        assert_eq!(checked.failed.as_deref(), Some(empty.as_str()));
        assert_eq!(host.asked(), [Asked::Main], "the host is not asked for a verdict");
        assert!(!checked.made, "no commit is made to be landed");
        // A file added and taken back again changes nothing either.
        commit(&started.place.dir, "draft.txt", "Soon.\n");
        run(&started.place.dir, &["rm", "-q", "draft.txt"]);
        run(&started.place.dir, &["commit", "-q", "-m", "Take the draft back"]);
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        assert_eq!(checked.failed.as_deref(), Some(empty.as_str()));
    }

    // A branch that holds main's head is landed all the same by a commit of its own, main's head its first parent, with
    // the tree of the work's head: what lands is a commit on main's line, whatever the branch holds.
    #[tokio::test]
    async fn a_branch_that_holds_main_is_landed_by_a_commit_whose_first_parent_is_mains_head() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&main)).await.unwrap();
        let built = commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let host = passing(&main, 1);
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        assert_eq!(parents(&repo, &checked.commit), [main, built.clone()]);
        let tree = |commit: &str| run(&repo.project.repo, &["rev-parse", &format!("{commit}^{{tree}}")]);
        assert_eq!(tree(&checked.commit), tree(&built));
    }

    /// A host whose head of main is `main` and that passes the `n` commits it is asked a verdict on.
    fn passing(main: &str, n: usize) -> Fake {
        (0..n).fold(Fake::new(main), |host, _| host.judges(Ok(Some(passes()))))
    }

    // What the check judges is the commit: a file git does not track is in no commit, whoever left it, and neither
    // holds the check back nor is touched by it, where main has not moved and where it has.
    #[tokio::test]
    async fn a_file_git_does_not_track_stops_nothing_and_is_left_where_it_is() {
        for moved in [false, true] {
            let repo = Repo::new("true");
            let local = run(&repo.project.repo, &["rev-parse", "main"]);
            let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
            let built = commit(&started.place.dir, "farewell.txt", "Bye.\n");
            let main = match moved {
                true => commit(&repo.project.repo, "weather.txt", "Sunny.\n"),
                false => local,
            };
            std::fs::write(started.place.dir.join("draft.txt"), "Not yet.\n").unwrap();
            let host = passing(&main, 1);
            let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
            assert_eq!(checked.failed, None, "main moved: {moved}");
            assert_eq!(
                parents(&repo, &checked.commit),
                [main, built.clone()],
                "main moved: {moved}"
            );
            let asked = [Asked::Main, Asked::Landing(built), Asked::Verdict(checked.commit)];
            assert_eq!(host.asked(), asked, "main moved: {moved}");
            let draft = std::fs::read_to_string(started.place.dir.join("draft.txt"));
            assert_eq!(draft.as_deref().ok(), Some("Not yet.\n"), "main moved: {moved}");
        }
    }

    // The same of a change to a file git tracks that is not committed, staged or not, where main changed no file it
    // touches and where it changed that very file: it is no part of the commit judged, and the check leaves it in the
    // worktree. Fails where the check stops for it, as it did where its merge of main in the worktree was refused.
    #[tokio::test]
    async fn a_change_to_a_tracked_file_that_is_not_committed_is_no_part_of_what_is_judged() {
        let cases = [
            (false, false, "farewell.txt"),
            (true, false, "farewell.txt"),
            (false, true, "farewell.txt"),
            (true, true, "farewell.txt"),
            (true, false, "greeting.txt"),
        ];
        for (moved, staged, file) in cases {
            let repo = Repo::new("true");
            let local = run(&repo.project.repo, &["rev-parse", "main"]);
            let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
            let dir = &started.place.dir;
            let built = commit(dir, "farewell.txt", "Bye.\n");
            let main = match (moved, file) {
                (false, _) => local,
                (true, "greeting.txt") => commit(&repo.project.repo, "greeting.txt", "Good day.\n"),
                (true, _) => commit(&repo.project.repo, "weather.txt", "Sunny.\n"),
            };
            std::fs::write(dir.join(file), "Mine.\n").unwrap();
            if staged {
                run(dir, &["add", file]);
            }
            let status = run(dir, &["status", "--porcelain"]);
            let host = passing(&main, 1);
            let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
            let case = format!("main moved: {moved}, staged: {staged}, {file}");
            assert_eq!(checked.failed, None, "{case}");
            assert_eq!(parents(&repo, &checked.commit), [main, built.clone()], "{case}");
            let asked = [Asked::Main, Asked::Landing(built), Asked::Verdict(checked.commit)];
            assert_eq!(host.asked(), asked, "{case}");
            assert_eq!(run(dir, &["status", "--porcelain"]), status, "left as it was: {case}");
            let said = std::fs::read_to_string(dir.join(file));
            assert_eq!(said.as_deref().ok(), Some("Mine.\n"), "{case}");
        }
    }

    // A file git does not track at a path main adds is no commit's, and the check leaves it where it is, sets nothing
    // aside, and goes on to the host. Fails where the check moves it out of the worktree, as its merge of main did.
    #[tokio::test]
    async fn an_untracked_file_at_a_path_main_adds_is_left_where_it_is_and_the_check_goes_on() {
        let repo = Repo::new("true");
        let local = run(&repo.project.repo, &["rev-parse", "main"]);
        let started = start_with(&repo, &Fake::new(&local)).await.unwrap();
        let dir = &started.place.dir;
        let built = commit(dir, "farewell.txt", "Bye.\n");
        let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        std::fs::write(dir.join("weather.txt"), "Mine.\n").unwrap();
        let host = passing(&main, 1);
        let checked = check_with(&repo, &host, &mut Stop::never()).await.unwrap().unwrap();
        assert_eq!((checked.made, checked.failed), (true, None));
        assert_eq!(parents(&repo, &checked.commit), [main.clone(), built]);
        let said = std::fs::read_to_string(dir.join("weather.txt"));
        assert_eq!(said.as_deref().ok(), Some("Mine.\n"), "the file is left as it was");
        let aside = git::set_aside_for(dir, &main).expect("the aside directory is read");
        assert!(aside.is_empty(), "{aside:?}");
    }

    #[tokio::test]
    async fn a_work_with_no_worktree_is_not_checked() {
        let repo = Repo::new("true");
        let host = repo.local();
        assert!(check_with(&repo, &host, &mut Stop::never()).await.is_err());
    }

    #[tokio::test]
    async fn the_local_check_passes_a_committed_work_that_merges_and_passes_the_command() {
        let repo = Repo::new("test -f greeting.txt");
        let started = start_with(&repo, &repo.local()).await.unwrap();
        let head = commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let checked = checked_locally(&repo).await;
        assert_eq!(checked.failed, None);
        assert_eq!(checked.by, None);
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        assert_eq!(parents(&repo, &checked.commit), [main.clone(), head]);
        assert_eq!(checked.main, main);
        let said = run(&repo.project.repo, &["log", "-1", "--format=%B", &checked.commit]);
        assert_eq!(
            said, "Greet the user\n\nItem: 36\nWork: W1",
            "in the words of the local merge"
        );
    }

    // The command judges the commit, which is what a merge would land: a file left in the worktree and committed in no
    // commit is not in the checkout it runs on, and the checkout is taken away as the command ends.
    #[tokio::test]
    async fn the_local_check_runs_on_a_checkout_of_the_commit_alone_and_takes_it_away() {
        let repo = Repo::new("test -f new.txt");
        let started = start_with(&repo, &repo.local()).await.unwrap();
        let dir = &started.place.dir;
        commit(dir, "farewell.txt", "Bye.\n");
        std::fs::write(dir.join("new.txt"), "Forgotten.\n").unwrap();
        let failed = checked_locally(&repo)
            .await
            .failed
            .expect("a file in no commit is not there");
        assert!(failed.contains("test -f new.txt"), "{failed}");
        assert!(!git::checking(&started.place).exists(), "the checkout is taken away");
        let worktrees = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
        assert_eq!(
            worktrees.lines().filter(|l| l.starts_with("worktree ")).count(),
            2,
            "{worktrees}"
        );
        // Committed, the file is in what is judged.
        run(dir, &["add", "new.txt"]);
        run(dir, &["commit", "-q", "-m", "Add new.txt"]);
        assert_eq!(checked_locally(&repo).await.failed, None);
        assert!(!git::checking(&started.place).exists(), "the checkout is taken away");
    }

    /// A work with one commit in a repository whose check command writes `started` in its data directory, waits for
    /// `release` there, looking every millisecond, and writes `ended`, so that a test can act while the command runs;
    /// with the host that runs it, the commit, and the three files.
    async fn waiting_check() -> (Repo, Local, Place, String, [PathBuf; 3]) {
        let mut repo = Repo::new("true");
        let files = ["started", "release", "ended"].map(|name| repo.data.join(name));
        let [started, release, ended] = &files;
        repo.check = format!(
            "touch '{}'; while [ ! -f '{}' ]; do sleep 0.001; done; touch '{}'",
            started.display(),
            release.display(),
            ended.display()
        );
        let host = repo.local();
        let work = start_with(&repo, &host).await.unwrap();
        let commit = commit(&work.place.dir, "farewell.txt", "Bye.\n");
        (repo, host, work.place, commit, files)
    }

    // What the project's check leaves running as it ends is stopped, and said through the way of saying what the host
    // found of what ran it, before its verdict or its result is given: for the act's round that ran it as the check
    // before the merge, and for the call of `run_tests` that ran it on a checkout of its commit. Nobody reads what it
    // does once the check has ended. Under a second alone, most of it the two leftovers ending on TERM; no other test
    // holds a check of the local host that leaves something running.
    #[tokio::test]
    async fn what_the_local_check_leaves_running_is_stopped_and_said_for_its_round_or_call() {
        let mut repo = Repo::new("true");
        let left = repo.data.join("left");
        repo.check = format!("sleep 30 >/dev/null 2>&1 & echo $! > '{}'", left.display());
        let host = repo.local();
        let work = start_with(&repo, &host).await.unwrap();
        let commit = commit(&work.place.dir, "farewell.txt", "Bye.\n");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(WorkNumber(1), decide::HaltId(1), to);
        let stopped = || {
            let process = std::fs::read_to_string(&left).expect("the check wrote what it left");
            let running = std::process::Command::new("kill")
                .args(["-0", process.trim()])
                .stderr(std::process::Stdio::null())
                .status()
                .expect("kill runs")
                .success();
            let _ = std::process::Command::new("kill")
                .args(["-s", "KILL", process.trim()])
                .status();
            !running
        };
        let mut heard = || {
            let mut events = Vec::new();
            while let Ok(message) = said.try_recv() {
                if let service::Message::Happened { event, .. } = message {
                    events.push(event);
                }
            }
            events
        };

        let mut stop = Stop::never().hosting(reply.hosting());
        let lock = Mutex::new(());
        let verdict = host
            .verdict_at(&branch(&work.place), &commit, &main, ROUND, &lock, &mut stop)
            .await;
        assert_eq!(verdict.unwrap().expect("judged").failed, None);
        assert!(stopped(), "what the check left runs on after its verdict was given");
        let of = work::Left::Act {
            run: RunId(1),
            round: 1,
        };
        assert_eq!(heard(), [engine::Event::LeftBehind { of, processes: 1 }]);

        let call = decide::HaltId(4);
        let mut stop = Stop::never().hosting(reply.hosting());
        let ran = host
            .run_tests(
                &branch(&work.place),
                &Named::default(),
                Asking::Call(call),
                &lock,
                &mut stop,
            )
            .await;
        assert!(ran.expect("it ran").is_some(), "nothing stopped it");
        assert!(stopped(), "what the check left runs on after its result was given");
        let of = work::Left::Call { call };
        // The local host reads no JUnit, so it says the run of its command, on the commit it ran, with no job and no test
        // before it ends.
        let reading = work::Reading {
            asking: Asking::Call(call).name(),
            source: work::Source::Command,
            commit,
            workflow: String::new(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs: Vec::new(),
            tests: Vec::new(),
            measured_slice: None,
        };
        assert_eq!(
            heard(),
            [
                engine::Event::Timed { reading },
                engine::Event::LeftBehind { of, processes: 1 }
            ]
        );
    }

    // The checkout registers a worktree in the repository, as the acts' own worktrees are, so it is made holding the
    // repository: nothing of it begins while another act holds the lock, until the check waits for the lock.
    #[tokio::test]
    async fn the_local_check_makes_its_checkout_holding_the_repository() {
        let (repo, host, place, commit, [started, release, _]) = waiting_check().await;
        let lock = Mutex::new(());
        let held = lock.lock().await;
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let (branched, mut stop) = (branch(&place), Stop::never());
        let verdict = host.verdict_at(&branched, &commit, &main, ROUND, &lock, &mut stop);
        let driver = async {
            crate::git::tests::held_until_waited_for(&lock, held, || {
                assert!(
                    !git::checking(&place).exists(),
                    "the checkout was made while the repository was held"
                );
                assert!(!started.exists(), "the command ran while the repository was held");
            })
            .await;
            std::fs::write(release, "").unwrap();
        };
        let (verdict, ()) = tokio::join!(verdict, driver);
        assert_eq!(verdict.unwrap().expect("judged").failed, None);
    }

    // The command takes as long as the project's check takes: it runs without the repository, which the acts of other
    // works need meanwhile.
    #[tokio::test]
    async fn the_local_check_runs_its_command_without_the_repository() {
        let (repo, host, place, commit, [started, release, _]) = waiting_check().await;
        let lock = Mutex::new(());
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let (branched, mut stop) = (branch(&place), Stop::never());
        let verdict = host.verdict_at(&branched, &commit, &main, ROUND, &lock, &mut stop);
        let driver = async {
            appears(&started).await;
            assert!(lock.try_lock().is_ok(), "the repository was held while the command ran");
            std::fs::write(release, "").unwrap();
        };
        let (verdict, ()) = tokio::join!(verdict, driver);
        assert_eq!(verdict.unwrap().expect("judged").failed, None);
    }

    // The checkout is dropped from the repository's worktrees holding it too: it is not taken away while another act
    // holds the repository, until the check waits for the lock.
    #[tokio::test]
    async fn the_local_check_takes_its_checkout_away_holding_the_repository() {
        let (repo, host, place, commit, [started, release, ended]) = waiting_check().await;
        let lock = Mutex::new(());
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let (branched, mut stop) = (branch(&place), Stop::never());
        let verdict = host.verdict_at(&branched, &commit, &main, ROUND, &lock, &mut stop);
        let driver = async {
            appears(&started).await;
            let held = lock.lock().await;
            std::fs::write(release, "").unwrap();
            appears(&ended).await;
            crate::git::tests::held_until_waited_for(&lock, held, || {
                assert!(
                    git::checking(&place).exists(),
                    "the checkout was taken away while the repository was held"
                );
            })
            .await;
        };
        let (verdict, ()) = tokio::join!(verdict, driver);
        assert_eq!(verdict.unwrap().expect("judged").failed, None);
        assert!(
            !git::checking(&place).exists(),
            "the checkout is taken away once the repository is free"
        );
    }

    // A run of the check that was stopped with the engine may leave its checkout, which the next run of the work's
    // check takes away first, and the work's end takes away with its worktree.
    #[tokio::test]
    async fn a_checkout_a_stopped_engine_left_is_taken_away_before_the_next_is_made_and_with_the_work() {
        let repo = Repo::new("test -f farewell.txt");
        let started = start_with(&repo, &repo.local()).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let left = git::checking(&started.place);
        run(
            &repo.project.repo,
            &["worktree", "add", "--detach", &left.display().to_string(), "main"],
        );
        assert!(!left.join("farewell.txt").exists(), "what was left is main's");
        assert_eq!(checked_locally(&repo).await.failed, None, "the check ran on the commit");
        assert!(!left.exists(), "the checkout is taken away");
        // One left again is taken away with the work's own worktree.
        run(
            &repo.project.repo,
            &["worktree", "add", "--detach", &left.display().to_string(), "main"],
        );
        git::remove(&repo.project, &started.place).await.unwrap();
        assert!(!left.exists() && !started.place.dir.exists());
        let worktrees = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
        assert_eq!(
            worktrees.lines().filter(|l| l.starts_with("worktree ")).count(),
            1,
            "{worktrees}"
        );
    }

    #[tokio::test]
    async fn the_local_check_fails_a_failing_command_with_what_it_said() {
        let repo = Repo::new("echo the greeting is wrong >&2; exit 3");
        let started = start_with(&repo, &repo.local()).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let failed = checked_locally(&repo).await.failed.expect("the check fails");
        assert!(failed.contains("the greeting is wrong"), "{failed}");
    }

    #[tokio::test]
    async fn the_local_check_fails_a_conflict_with_main_and_merges_nothing() {
        let repo = Repo::new("true");
        let started = start_with(&repo, &repo.local()).await.unwrap();
        commit(&started.place.dir, "greeting.txt", "Hello, you.\n");
        commit(&repo.project.repo, "greeting.txt", "Good day.\n");
        let failed = checked_locally(&repo).await.failed.expect("the check fails");
        assert!(failed.contains("conflict"), "{failed}");
        assert_eq!(
            std::fs::read_to_string(repo.project.repo.join("greeting.txt")).unwrap(),
            "Good day.\n"
        );
    }

    #[tokio::test]
    async fn a_stopped_local_check_gives_nothing() {
        let mut repo = Repo::new("true");
        // The check is stopped once its command runs, which the command says by a file.
        let runs = repo.data.join("runs");
        repo.check = format!("touch '{}'; exec sleep 30", runs.display());
        let host = repo.local();
        let started = start_with(&repo, &host).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let held: Held<u8, ()> = Held::new();
        let mut stop = held.hold(1, ()).expect("held");
        let stopping = async {
            appears(&runs).await;
            held.stop(1, ());
        };
        let (checked, ()) = tokio::join!(check_with(&repo, &host, &mut stop), stopping);
        assert_eq!(checked, Ok(None));
        assert!(!git::checking(&started.place).exists(), "the checkout is taken away");
    }

    #[tokio::test]
    async fn the_check_runs_no_file_system_monitor_of_the_repository() {
        let repo = Repo::new("true");
        // Allowed, so that the check goes on to run its commands, none of which runs it.
        repo.project.allowed.set(vec!["core.fsmonitor".to_string()]);
        let started = start_with(&repo, &repo.local()).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let marked = repo.data.join("monitor-ran");
        let monitor = repo.data.join("monitor");
        marking(&monitor, &marked);
        run(
            &repo.project.repo,
            &["config", "core.fsmonitor", &monitor.display().to_string()],
        );
        checked_locally(&repo).await;
        assert!(!marked.exists(), "the repository's file-system monitor was run");
    }

    #[tokio::test]
    async fn the_check_refuses_what_the_works_own_worktree_configuration_names() {
        let repo = Repo::new("true");
        start_with(&repo, &repo.local()).await.unwrap();
        run(&repo.project.repo, &["config", "extensions.worktreeConfig", "true"]);
        run(&repo.place(WORK).dir, &["config", "--worktree", "core.editor", "vim"]);
        repo.project.allowed.set(vec!["extensions.worktreeconfig".to_string()]);
        let host = repo.local();
        let refused = check_with(&repo, &host, &mut Stop::never()).await.expect_err("refused");
        assert!(refused.contains("core.editor (worktree)"), "{refused}");
        assert!(!refused.contains("extensions"), "an allowed key is let be: {refused}");
    }

    #[tokio::test]
    async fn the_merge_refuses_a_main_that_moved_since_the_check() {
        let repo = Repo::new("true");
        let host = repo.local();
        let started = start_with(&repo, &host).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let checked = checked_locally(&repo).await.commit;
        let moved = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
        let place = repo.place(WORK);
        let refused = merge(
            &host,
            &branch(&place),
            Some(&checked),
            &Mutex::new(()),
            &|| {},
            &mut Stop::never(),
        )
        .await
        .expect_err("refused");
        assert_eq!(
            refused,
            NotMerged::Moved {
                main: moved.clone(),
                checked
            }
        );
        assert_eq!(
            run(&repo.project.repo, &["rev-parse", "main"]),
            moved,
            "nothing was merged"
        );
    }

    #[tokio::test]
    async fn the_merge_reads_main_again_before_it_gives_the_merge() {
        let repo = Repo::new("true");
        let host = Fake::new("0a1b2c3d");
        let place = repo.place(WORK);
        let merged = merge(
            &host,
            &branch(&place),
            Some("abc"),
            &Mutex::new(()),
            &|| {},
            &mut Stop::never(),
        )
        .await;
        assert_eq!(merged, Ok("0a1b2c3d".to_string()));
        assert_eq!(host.asked(), [Asked::Merge(Some("abc".to_string())), Asked::Main]);
    }

    #[tokio::test]
    async fn a_merge_whose_main_could_not_be_read_fails_and_gives_the_merge_when_given_again() {
        let repo = Repo::new("true");
        let host = Fake::new("0a1b2c3d");
        host.unreadable(Some("the network is down"));
        let place = repo.place(WORK);
        let failed = merge(
            &host,
            &branch(&place),
            Some("abc"),
            &Mutex::new(()),
            &|| {},
            &mut Stop::never(),
        )
        .await
        .expect_err("a merge main of which is not read is not given");
        let NotMerged::Failed(failed) = failed else {
            panic!("{failed:?}");
        };
        assert!(failed.why.contains("the network is down"), "{}", failed.why);
        assert_eq!(failed.kind, Some(decide::run::Failure::Passing), "it is tried again");
        host.unreadable(None);
        let merged = merge(
            &host,
            &branch(&place),
            Some("abc"),
            &Mutex::new(()),
            &|| {},
            &mut Stop::never(),
        )
        .await;
        assert_eq!(merged, Ok("0a1b2c3d".to_string()));
    }

    #[tokio::test]
    async fn a_merge_given_again_after_it_was_made_finds_it_made() {
        let repo = Repo::new("true");
        let host = repo.local();
        let started = start_with(&repo, &host).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let checked = checked_locally(&repo).await.commit;
        let place = repo.place(WORK);
        let lock = Mutex::new(());
        let merged = merge(
            &host,
            &branch(&place),
            Some(&checked),
            &lock,
            &|| {},
            &mut Stop::never(),
        )
        .await
        .expect("it merges");
        assert_eq!(merged, checked);
        // Main is at that very commit: it is found landed.
        let again = merge(
            &host,
            &branch(&place),
            Some(&checked),
            &lock,
            &|| {},
            &mut Stop::never(),
        )
        .await;
        assert_eq!(again, Ok(merged));
    }

    // The acts say the branches the host keeps apart from the local repository, each with the work it is the branch of
    // where its name is the one this installation gives that work's branch; and none where the host keeps none, as the
    // local repository. Fails where another installation's work's branch is taken for this one's work.
    #[tokio::test]
    async fn the_acts_say_the_hosts_branches_each_with_the_work_this_installation_names_it_for() {
        let repo = Repo::new("true");
        let host = Arc::new(Fake::new("main"));
        let acts = Acts::new(
            host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        assert_eq!(acts.branches("any").await, Ok(None), "the host keeps none");
        host.branches_are(&[
            ("a-feature", "c1"),
            ("work-12-0a1b2c3d", "c2"),
            ("work-12-ffffffff", "c3"),
        ]);
        let said = (acts.branches("any").await)
            .expect("the host says")
            .expect("it keeps branches");
        let works: Vec<(&str, &str, Option<WorkNumber>)> = (said.iter())
            .map(|branch| (branch.name.as_str(), branch.commit.as_str(), branch.work))
            .collect();
        assert_eq!(
            works,
            [
                ("a-feature", "c1", None),
                ("work-12-0a1b2c3d", "c2", Some(WorkNumber(12))),
                ("work-12-ffffffff", "c3", None),
            ]
        );
    }

    // The acts close a pull request of their project's repository through its host, with the words the loop gives, and
    // give what the host said of it: closed, or why it could not say. Fails where the acts say something the host did
    // not, or close what the loop did not ask.
    #[tokio::test]
    async fn the_acts_close_a_pull_request_through_the_host_and_give_what_it_said() {
        let repo = Repo::new("true");
        let host = Arc::new(Fake::new("main"));
        let acts = Acts::new(
            host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        let said = "Closed by the architect: replaced.".to_string();
        assert_eq!(
            acts.close_pull("any", 12, said.clone()).await,
            Ok(service::PullClosed::NoPulls),
            "a host that keeps no pull requests says so"
        );
        host.closes_saying(Ok(service::PullClosed::Closed));
        assert_eq!(
            acts.close_pull("any", 12, said.clone()).await,
            Ok(service::PullClosed::Closed)
        );
        host.closes_saying(Err("GitHub cannot be reached".to_string()));
        assert_eq!(
            acts.close_pull("any", 13, said.clone()).await,
            Err("GitHub cannot be reached".to_string())
        );
        let asked: Vec<Asked> = (host.asked().into_iter())
            .filter(|asked| matches!(asked, Asked::ClosePull(..)))
            .collect();
        assert_eq!(
            asked,
            [
                Asked::ClosePull(12, said.clone()),
                Asked::ClosePull(12, said.clone()),
                Asked::ClosePull(13, said)
            ]
        );
    }

    #[tokio::test]
    async fn the_watch_says_why_it_reads_nothing_of_a_repository_whose_configuration_is_refused() {
        let repo = Repo::new("true");
        run(&repo.project.repo, &["config", "core.pager", "less"]);
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let acts = Acts::new(
            Arc::new(Fake::new(&main)),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        let (said, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let watching = tokio::spawn(acts.watch(Duration::from_secs(3600)).run(
            move |head| {
                let _ = said.send(head);
            },
            |_| {},
            |_, _, _| unreachable!(),
        ));
        let waited = tokio::time::timeout(Duration::from_secs(10), heard.recv())
            .await
            .expect("the look says something");
        let why = waited.expect("the watch says").expect_err("no head is read");
        assert!(why.contains("core.pager"), "{why}");
        assert_eq!(acts.inner.host.asked(), [], "the host was not asked");
        watching.abort();
    }

    // A head the host cannot give is said with why, at each look, and a head it gives after is said as it is: the loop
    // is told both, so that main's block keeps the last head read and the owner is told what is not read.
    #[tokio::test]
    async fn the_watch_says_why_mains_head_cannot_be_read_at_each_look_and_the_head_once_it_can() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let host = Arc::new(Fake::new(&main));
        host.unreadable(Some("GitHub is not reached"));
        let acts = Acts::new(
            host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        let (said, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let watching = tokio::spawn(acts.watch(Duration::from_secs(3600)).run(
            move |head| {
                let _ = said.send(head);
            },
            |_| {},
            |_, _, _| unreachable!(),
        ));
        let within = Duration::from_secs(10);
        for look in 0..2 {
            let found = tokio::time::timeout(within, heard.recv()).await.expect("said at once");
            assert_eq!(found, Some(Err("GitHub is not reached".to_string())), "look {look}");
            if look == 0 {
                acts.inner.merged.notify_one();
            }
        }
        host.unreadable(None);
        acts.inner.merged.notify_one();
        let found = tokio::time::timeout(within, heard.recv()).await.expect("said after");
        assert_eq!(found, Some(Ok(main)));
        watching.abort();
    }

    fn behind(head: &str, count: u64) -> store::CheckoutLeft {
        store::CheckoutLeft::Behind(store::BehindCheckout {
            checkout: "/checkouts/main".to_string(),
            main: "main".to_string(),
            head: head.to_string(),
            behind: Some(count),
            why: "it is not clean".to_string(),
        })
    }

    // A checkout left behind is said once the looks have failed at its head for the time given, however few commits
    // behind; not before, not after a look that succeeded or found the local main elsewhere until that time passes
    // again. An unfinished update is said at once.
    #[test]
    fn a_checkout_behind_is_said_only_after_its_looks_have_failed_for_the_time() {
        let start = tokio::time::Instant::now();
        let after = Duration::from_secs(300);
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut stuck = Stuck::default();
        assert_eq!(stuck.look(Some(behind("a", 1)), at(0), after), None);
        assert_eq!(stuck.look(Some(behind("a", 1)), at(299), after), None);
        assert_eq!(stuck.look(Some(behind("a", 1)), at(300), after), Some(behind("a", 1)));
        // A look that succeeds starts the time again.
        assert_eq!(stuck.look(None, at(360), after), None);
        assert_eq!(stuck.look(Some(behind("a", 4)), at(420), after), None);
        assert_eq!(stuck.look(Some(behind("a", 4)), at(719), after), None);
        // As does another head of the local main.
        assert_eq!(stuck.look(Some(behind("b", 4)), at(720), after), None);
        assert_eq!(stuck.look(Some(behind("b", 4)), at(1020), after), Some(behind("b", 4)));
        let unfinished = store::CheckoutLeft::Unfinished(store::UnfinishedUpdate {
            checkout: "/checkouts/main".to_string(),
            commit: None,
            why: "it stopped".to_string(),
        });
        assert_eq!(stuck.look(Some(unfinished.clone()), at(1080), after), Some(unfinished));
    }

    // The watch hands on what its looks left once they have failed for five intervals, though merges wake it all the
    // time: the first hand-over is no sooner than that, where a count of looks would be reached far sooner. Intervals of
    // 20 ms make it a tenth of a second.
    #[tokio::test]
    async fn the_watch_hands_on_a_checkout_left_behind_no_sooner_than_five_intervals() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let host = Arc::new(Fake::new(&main));
        host.leaving(Some(behind("a", 1)));
        let acts = Acts::new(
            host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        let every = Duration::from_millis(20);
        let (said, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let began = tokio::time::Instant::now();
        let watching = tokio::spawn(acts.watch(every).run(
            |_| {},
            move |left| {
                let _ = said.send((left, tokio::time::Instant::now()));
            },
            |_, _, _| unreachable!(),
        ));
        let woken = async {
            loop {
                acts.inner.merged.notify_one();
                tokio::select! {
                    heard = heard.recv() => break heard,
                    () = tokio::time::sleep(Duration::from_millis(1)) => {}
                }
            }
        };
        let (left, when) = tokio::time::timeout(Duration::from_secs(10), woken)
            .await
            .expect("it is handed on")
            .expect("the watch runs");
        assert_eq!(left, behind("a", 1));
        assert!(
            when.duration_since(began) >= every * 5,
            "{:?}",
            when.duration_since(began)
        );
        watching.abort();
    }

    /// The item of a work whose pull request is asked.
    fn greeting() -> store::Item {
        let first = store::First {
            title: "Greet the user".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        store::Item::new(store::ItemNumber(36), work::Time(0), first, Vec::new())
    }

    /// What the repository says of a work whose merge wrote this and whose item was ended so outside the engine, if it
    /// was, as the acts of this host say it.
    async fn seen_by<H: Host>(acts: &Acts<H>, merged: Option<&str>, outside: Option<u64>) -> Option<(u64, String)> {
        let of = OfWork {
            work: WorkNumber(1),
            item: greeting(),
            merged: merged.map(str::to_string),
            outside,
        };
        let seen = acts.inner.seen(of).await.expect("the repository says");
        assert_eq!(seen.changed, None, "no branch of the work was made");
        seen.pull.map(|pull| (pull.number, pull.url))
    }

    // The pull request of a work that merged is the one the commit its merge made names at the end of its title, as
    // GitHub titles the commit of a merge, at the address its host gives; of a work whose item was ended as merged
    // outside the engine, the one that ended it, whatever its merge wrote; none where the commit names none, where the
    // merge's words cannot be read back, where nothing merged, or where the host has no address for one (the local
    // repository). Fails where the number is read from another commit, the outside number is not preferred, or an
    // address is made up. Runs git a few times in a repository made for the test, in tens of milliseconds.
    #[tokio::test]
    async fn the_pull_request_of_a_work_is_the_one_its_merge_s_commit_names_or_the_one_that_ended_its_item_outside() {
        let repo = Repo::new("true");
        let r = &repo.project.repo;
        run(r, &["commit", "-q", "--allow-empty", "-m", "Greet the user (#41)"]);
        let named = run(r, &["rev-parse", "HEAD"]);
        run(r, &["commit", "-q", "--allow-empty", "-m", "Greet the user"]);
        let unnamed = run(r, &["rev-parse", "HEAD"]);
        let acts = Acts::new(
            Arc::new(Fake::new(&unnamed)),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        let text = words().merge.text;
        let wrote = |commit: &str| {
            let slots = [("branch", "refs/heads/work-1-x"), ("main", "main"), ("head", commit)];
            flow::agents::fill(&text, &slots)
        };
        let at = |number: u64| Some((number, format!("https://host.example/pull/{number}")));
        assert_eq!(seen_by(&acts, Some(&wrote(&named)), None).await, at(41));
        assert_eq!(seen_by(&acts, Some(&wrote(&unnamed)), None).await, None);
        assert_eq!(seen_by(&acts, Some(&wrote(&named)), Some(7)).await, at(7));
        assert_eq!(seen_by(&acts, None, Some(7)).await, at(7));
        assert_eq!(seen_by(&acts, None, None).await, None);
        assert_eq!(seen_by(&acts, Some("Something else."), None).await, None);
        let local = Acts::new(
            Arc::new(repo.local()),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        assert_eq!(seen_by(&local, Some(&wrote(&named)), None).await, None);
        assert_eq!(seen_by(&local, None, Some(7)).await, None);
    }

    #[tokio::test]
    async fn the_watch_says_mains_head_at_once_and_again_after_a_merge() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let acts = Acts::new(
            Arc::new(Fake::new(&main)),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        let (said, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let watching = tokio::spawn(acts.watch(Duration::from_secs(3600)).run(
            move |head| {
                let _ = said.send(head);
            },
            |_| {},
            |_, _, _| unreachable!(),
        ));
        let within = Duration::from_secs(10);
        let first = tokio::time::timeout(within, heard.recv()).await.expect("said at once");
        assert_eq!(first, Some(Ok(main.clone())));
        acts.inner.merged.notify_one();
        let again = tokio::time::timeout(within, heard.recv())
            .await
            .expect("said after the merge");
        assert_eq!(again, first);
        watching.abort();
    }

    /// Commits the file in the repository at the time, a stretch of seconds since 1970: its author and its committer.
    fn commit_at(dir: &std::path::Path, file: &str, seconds: u64) -> String {
        std::fs::write(dir.join(file), file).expect("the file is written");
        run(dir, &["add", file]);
        let date = format!("{seconds} +0000");
        let committed = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["commit", "-q", "-m", &format!("Write {file}")])
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .output()
            .expect("git runs");
        assert!(
            committed.status.success(),
            "{}",
            String::from_utf8_lossy(&committed.stderr)
        );
        run(dir, &["rev-parse", "HEAD"])
    }

    /// A clock that reads the same time at every look, or fails to read.
    struct Still(Result<u64, String>);

    impl service::Clock for Still {
        fn now(&self) -> Result<work::Time, String> {
            self.0.clone().map(work::Time)
        }
    }

    /// The seconds since 1970 that the still clock of the line watch's tests reads.
    const NOW_SECONDS: u64 = 2_000_000_000;

    fn still() -> Arc<dyn service::Clock> {
        Arc::new(Still(Ok(NOW_SECONDS * 1000)))
    }

    /// The acts of the repository on this host, and the first look of the watch of its first-parent commits, by this
    /// clock.
    async fn first_look(
        repo: &Repo,
        host: &Arc<Fake>,
        clock: Arc<dyn service::Clock>,
    ) -> (
        Acts<Fake>,
        tokio::task::JoinHandle<()>,
        tokio::sync::mpsc::UnboundedReceiver<Line>,
        Line,
    ) {
        let acts = Acts::new(
            host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        let (said, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let watching = tokio::spawn(acts.line_watch(Duration::from_secs(3600), clock).run(move |line| {
            let _ = said.send(line);
        }));
        let first = next_line(&mut heard).await;
        (acts, watching, heard, first)
    }

    /// What the watch says next, within ten seconds of real time.
    async fn next_line(heard: &mut tokio::sync::mpsc::UnboundedReceiver<Line>) -> Line {
        tokio::time::timeout(Duration::from_secs(10), heard.recv())
            .await
            .expect("the watch says something")
            .expect("the watch is going")
    }

    /// The commits the fake host was asked the pull requests of, one list for each time it was asked.
    fn pull_asks(host: &Fake) -> Vec<Vec<String>> {
        (host.asked().into_iter())
            .filter_map(|asked| match asked {
                Asked::MainPulls(commits) => Some(commits),
                _ => None,
            })
            .collect()
    }

    // The watch of main's first-parent commits says each commit of the kept head of main, the earliest first, with its
    // author and its first line, and the pull requests the host says it came in by: none for a commit it says none of.
    // A few hundred milliseconds: a repository on disk and the fake host.
    #[tokio::test]
    async fn the_line_watch_says_the_first_parent_commits_with_the_pull_requests_the_host_says() {
        let repo = Repo::new("true");
        let base = run(&repo.project.repo, &["rev-parse", "main"]);
        let next = commit(&repo.project.repo, "next.txt", "Next.\n");
        let host = Arc::new(Fake::new(&next));
        host.pulled(std::collections::BTreeMap::from([(next.clone(), vec![7, 9])]));
        let (_, watching, _, first) = first_look(&repo, &host, still()).await;
        let Ok(Some(read)) = first else {
            panic!("the commits are said: {first:?}");
        };
        let commits = read.commits;
        assert_eq!(
            commits.iter().map(|c| c.sha.as_str()).collect::<Vec<_>>(),
            [base.as_str(), next.as_str()]
        );
        assert_eq!(commits[1].pulls, [7, 9]);
        assert_eq!(commits[0].pulls, Vec::<u64>::new());
        assert_eq!(commits[1].subject, "Write next.txt");
        assert_eq!(commits[1].author, "Tester");
        assert_eq!(read.not_by, Vec::new(), "every commit is by the identity");
        watching.abort();
    }

    // A commit by another that a merge brought into main by its second parent is said with who wrote and who committed
    // it, and so is the merge, committed by another; the commits by the identity are not, and the line is main's first
    // parents alone. Fails where the look reads only the first-parent line, which leaves out the commit a merge brought
    // in.
    #[tokio::test]
    async fn the_line_watch_says_each_commit_main_holds_by_another_whatever_parent_brought_it() {
        let repo = Repo::new("true");
        let dir = &repo.project.repo;
        let base = run(dir, &["rev-parse", "main"]);
        run(dir, &["switch", "-q", "-c", "side"]);
        let as_other = ["-c", "user.name=Other", "-c", "user.email=other@example.com"];
        run(
            dir,
            &[&as_other[..], &["commit", "-q", "--allow-empty", "-m", "Other's"]].concat(),
        );
        let side = run(dir, &["rev-parse", "HEAD"]);
        run(dir, &["switch", "-q", "main"]);
        let ours = commit(dir, "ours.txt", "Ours.\n");
        let as_github = ["-c", "user.name=GitHub", "-c", "user.email=noreply@github.com"];
        run(
            dir,
            &[&as_github[..], &["merge", "-q", "--no-ff", "--no-edit", "side"]].concat(),
        );
        let merged = run(dir, &["rev-parse", "HEAD"]);
        let host = Arc::new(Fake::new(&merged));
        host.pulled(std::collections::BTreeMap::new());
        let (_, watching, _, first) = first_look(&repo, &host, still()).await;
        let Ok(Some(read)) = first else {
            panic!("the commits are said: {first:?}");
        };
        let on_line: Vec<&str> = read.commits.iter().map(|c| c.sha.as_str()).collect();
        assert_eq!(on_line, [base.as_str(), ours.as_str(), merged.as_str()]);
        let named: Vec<(&str, &str, &str)> = (read.not_by.iter())
            .map(|c| (c.sha.as_str(), c.author.as_str(), c.committer.as_str()))
            .collect();
        let (other, github) = ("Other <other@example.com>", "GitHub <noreply@github.com>");
        assert_eq!(
            named,
            [(side.as_str(), other, other), (merged.as_str(), github, github)]
        );
        watching.abort();
    }

    // One look of the line watch at a head it has not read starts git three times, as when it read the first-parent line
    // alone: the repository's configuration, main's head, and one log of main's commits, from which both the line and the
    // commits by another come. Fails where the commits by another are read by a start of their own.
    #[tokio::test]
    async fn a_look_of_the_line_watch_starts_git_three_times() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let host = Arc::new(Fake::new(&main));
        host.pulled(std::collections::BTreeMap::new());
        let look = first_look(&repo, &host, still());
        let ((_, watching, _, first), starts) = crate::git::tests::starts::counted(&repo, look).await;
        assert!(matches!(first, Ok(Some(_))), "{first:?}");
        crate::git::tests::starts::made(&starts, &[("git read", 3)]);
        watching.abort();
    }

    // A commit the host answered a pull request for is asked of it once, and one it answered none for is asked again at the
    // next look while its time is within the bound before the look, to the second, and not once it is a second past it:
    // the host may not have tied a young commit to its pull request yet, an old one it has. The clock reads one time, so
    // that the bound is tried at its edge. Fails where every commit is asked at each look, where none is asked again, or
    // where the bound is off by a second.
    #[tokio::test]
    async fn the_line_watch_asks_again_only_of_a_young_commit_the_host_said_no_pull_request_of() {
        let repo = Repo::new("true");
        let bound = RECENT.as_secs();
        let old = commit_at(&repo.project.repo, "old.txt", 1_000_000_000);
        let past = commit_at(&repo.project.repo, "past.txt", NOW_SECONDS - bound - 1);
        let edge = commit_at(&repo.project.repo, "edge.txt", NOW_SECONDS - bound);
        let answered = commit_at(&repo.project.repo, "answered.txt", NOW_SECONDS);
        let host = Arc::new(Fake::new(&answered));
        host.pulled(std::collections::BTreeMap::from([(answered.clone(), vec![3])]));
        let (acts, watching, mut heard, first) = first_look(&repo, &host, still()).await;
        assert!(matches!(first, Ok(Some(_))), "{first:?}");
        acts.inner.lined.notify_one();
        let second = next_line(&mut heard).await;
        assert!(matches!(second, Ok(Some(_))), "{second:?}");
        let asks = pull_asks(&host);
        assert_eq!(asks.len(), 2, "each look asks: {asks:?}");
        for sha in [&old, &past, &edge, &answered] {
            assert!(asks[0].contains(sha), "the first look asks of {sha}");
        }
        assert!(
            asks[1].contains(&edge),
            "a commit with no pull request, as young as the bound, is asked again"
        );
        assert!(!asks[1].contains(&past), "one a second older is not");
        assert!(!asks[1].contains(&old), "an old one is not");
        assert!(!asks[1].contains(&answered), "one with a pull request is not");
        watching.abort();
    }

    // A clock that cannot be read is said with why at each look, never read as the start of 1970, which would take every
    // commit for a young one; once it reads, the commits are said.
    #[tokio::test]
    async fn the_line_watch_says_why_a_look_cannot_tell_the_time() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let host = Arc::new(Fake::new(&main));
        host.pulled(std::collections::BTreeMap::new());
        let broken: Arc<dyn service::Clock> = Arc::new(Still(Err("the clock is set before 1970".to_string())));
        let (_, watching, _, first) = first_look(&repo, &host, broken).await;
        assert_eq!(first, Err("the clock is set before 1970".to_string()));
        assert!(
            pull_asks(&host).is_empty(),
            "no commit is asked of while the time is not known"
        );
        watching.abort();
    }

    // A host that leaves a commit it was asked of out of its answer has not said that the commit came in by no pull
    // request: the look says so, with the commit, and does not give the commit as one with none. Fails where a commit
    // the host said nothing of is given with no pull request.
    #[tokio::test]
    async fn the_line_watch_says_it_when_the_host_leaves_a_commit_out_of_its_answer() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let host = Arc::new(Fake::new(&main));
        host.pulled(std::collections::BTreeMap::new());
        host.pulls_leaving_out(&main);
        let (_, watching, _, first) = first_look(&repo, &host, still()).await;
        let Err(why) = first else {
            panic!("a commit the host said nothing of is not given: {first:?}");
        };
        assert!(why.contains(&main), "{why}");
        watching.abort();
    }

    // A host that has no pull requests is said so, not as commits that came in by none; one that cannot say is said with
    // why at each look, and once it can, the commits.
    #[tokio::test]
    async fn the_line_watch_says_a_host_with_no_pull_requests_and_why_a_host_cannot_say() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let host = Arc::new(Fake::new(&main));
        let (acts, watching, mut heard, first) = first_look(&repo, &host, still()).await;
        assert_eq!(first, Ok(None));
        host.pulls_unsaid("GitHub is not reached");
        acts.inner.lined.notify_one();
        assert_eq!(next_line(&mut heard).await, Err("GitHub is not reached".to_string()));
        host.pulled(std::collections::BTreeMap::new());
        acts.inner.lined.notify_one();
        assert!(matches!(next_line(&mut heard).await, Ok(Some(_))));
        watching.abort();
    }

    // The watch asks the host with the repository let go, so that a host slow to answer holds no act and no tool of the
    // repository. Fails where the lock is held while the host is asked.
    #[tokio::test]
    async fn the_line_watch_does_not_hold_the_repository_while_the_host_answers() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let until = Arc::new(Notify::new());
        let host = Arc::new(Fake::new(&main).holding_pulls(until.clone()));
        host.pulled(std::collections::BTreeMap::new());
        let acts = Acts::new(
            host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            "0a1b2c3d".to_string(),
            words(),
        );
        let (said, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let watching = tokio::spawn(acts.line_watch(Duration::from_secs(3600), still()).run(move |line| {
            let _ = said.send(line);
        }));
        let began = std::time::Instant::now();
        while pull_asks(&host).is_empty() {
            assert!(began.elapsed() < Duration::from_secs(10), "the host is asked");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let free = acts.repository();
        assert!(
            free.try_lock().is_ok(),
            "the repository is free while the host is asked"
        );
        until.notify_one();
        assert!(matches!(next_line(&mut heard).await, Ok(Some(_))));
        watching.abort();
    }

    #[tokio::test]
    async fn the_local_host_gives_the_repositorys_main_and_merges_there() {
        let repo = Repo::new("true");
        let host = repo.local();
        assert_eq!(host.main().await, Ok(run(&repo.project.repo, &["rev-parse", "main"])));
        let started = start_with(&repo, &host).await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let checked = checked_locally(&repo).await.commit;
        let place = repo.place(WORK);
        let merged = (host.merge(&branch(&place), Some(&checked), &mut Stop::never()).await).expect("it merges");
        assert_eq!(merged, checked);
        assert_eq!(merged, run(&repo.project.repo, &["rev-parse", "main"]));
        assert!(repo.project.repo.join("farewell.txt").is_file());
        let subject = run(&repo.project.repo, &["log", "-1", "--format=%s", "main"]);
        assert_eq!(subject, "Greet the user", "the merge is named as the branch says");
    }

    // The local host refuses to land a commit that brings one not on main by another than the installation's identity,
    // saying it and leaving main as it was; the branch made again by the identity lands by the identity, whatever the
    // repository is configured with by then. Fails where the other's commit is merged, or where the commit that lands
    // is by the identity git is configured with.
    #[tokio::test]
    async fn the_local_host_merges_by_the_installations_identity_and_refuses_a_commit_by_another() {
        let repo = Repo::new("true");
        let host = repo.local();
        let started = start_with(&repo, &host).await.unwrap();
        let dir = &started.place.dir;
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let by_other = ["-c", "user.name=Other", "-c", "user.email=other@example.com"];
        run(
            dir,
            &[&by_other[..], &["commit", "-q", "--allow-empty", "-m", "Other's"]].concat(),
        );
        let other = run(dir, &["rev-parse", "HEAD"]);
        commit(dir, "farewell.txt", "Bye.\n");
        let checked = checked_locally(&repo).await.commit;
        let place = repo.place(WORK);
        let refused = host.merge(&branch(&place), Some(&checked), &mut Stop::never()).await;
        let Err(NotMerged::Failed(failed)) = refused else {
            panic!("{refused:?}");
        };
        assert!(
            failed.why.contains(&format!(
                "{other} by Other <other@example.com>, committed by Other <other@example.com>"
            )),
            "{failed:?}"
        );
        assert_eq!(run(&repo.project.repo, &["rev-parse", "main"]), main, "it merged");
        run(dir, &["reset", "-q", "--hard", &main]);
        commit(dir, "farewell.txt", "Bye.\n");
        run(&repo.project.repo, &["config", "user.name", "Someone"]);
        run(&repo.project.repo, &["config", "user.email", "someone@example.com"]);
        let checked = checked_locally(&repo).await.commit;
        let merged = (host.merge(&branch(&place), Some(&checked), &mut Stop::never()).await).expect("it merges");
        assert_eq!(merged, checked);
        let identity = repo.project.identity.get().written();
        let by = run(
            &repo.project.repo,
            &["log", "-1", "--format=%an <%ae>|%cn <%ce>", &merged],
        );
        assert_eq!(by, format!("{identity}|{identity}"));
    }
}
