//! What carries out what the engine gives to be done, as the loop reaches it.
//!
//! A carrier is given what it needs to do its thing without reaching into the driver: the work's number, its flow,
//! the cell's specification, the run, the round and what it is given, the item the work is done for, and the work as
//! it is kept when the todo is handed out. It does the thing on its own time, and says once what came of it through
//! the reply it was handed with it, which takes that into the loop's channel. A carrier gives no answer to the loop
//! otherwise: what it does is known only by what it says came of it.
//!
//! What was to be done and is not known as done is handed out again when the process starts again, with the same
//! work, run, round and call: a carrier recognises by those what it began before the stop (principle
//! `effects-known-as-done`), and answers it once.
//!
//! A round a carrier cannot carry out it says failed, with why, and with the kind of cause where it tells one apart:
//! the engine handles the failure as the kind says, pausing the work with the reason where that is the kind's handling,
//! and the run's next round is given the same as the failed one, a new round that the carrier carries out anew. The
//! carrier keeps nothing of a failed round, and tries nothing again itself: when a round is tried again is the engine's
//! to say, as its records show, and whatever made the round fail is shown on the page.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use decide::run::Failure;
use decide::{BlockId, End, HaltId, Hindrance, Outsider, Pauser, RunId, Seq};
pub use driver::accounts::Account;
use driver::accounts::SessionAccounts;
use driver::history::Lines;
use driver::{Along, Found, Going, Instead, Policy, ProgramRead, Said, Under};
use engine::{Came, Event};
use flow::{CellSpec, Compiled, Kind};
use store::{AccountKind, Item, ItemNumber, WorkNumber};
use tokio::sync::{mpsc, oneshot, watch};
use work::{Fill, Given, Left, Measures, RanOn, Spent, Time, Took, Why, Work};

use crate::Message;

pub use engine::spoken::Telling;

/// What carries out the rounds of cells of one kind: an agent's rounds, or the engine's own acts.
///
/// These methods are called inside the loop, between two things it takes: each returns at once, and does its work
/// elsewhere, on a task or a thread of its own, so that the loop is held up by no round.
pub trait Rounds: Send + Sync {
    /// Gives the round: an agent is given it in the session of the cell's line, or the act is done. The round ends when
    /// the reply says what came back and what it took, or that it failed and why. Given again after the process started
    /// again, it is the same round, to be gone on with where what was done of it is known, and done again where it is
    /// not.
    fn give(&self, round: Round, reply: RoundReply);

    /// Stops the round, which is under way: its work was cancelled. The round ends as it always does, by a reply
    /// saying what it took; what came back is dropped. A round has one end: where the reply it was given with is
    /// still held, that one is used and this one dropped, and where the round has ended already this one is dropped.
    fn stop(&self, round: Round, reply: RoundReply);

    /// Tells the round, which is under way, what the owner said to it, to be handed to its session after its program's
    /// next use of one of its own tools; once it was, the carrier says so by its teller
    /// ([`Teller::said_to_round`]), and words that reached the round before it ended are said before its end. Rounds
    /// carried out in no session are told nothing, as by default, and their cells take the words in their next round.
    fn tell(&self, _round: Round, _told: Telling) {}

    /// What the round of this number of the run was told and what came back of it, each try in order, as far as
    /// this carrier keeps them; no try where it keeps nothing, as by default. Unlike the others, this is called off
    /// the loop, on a thread that may wait on the disk; an error says why what was kept could not be read.
    fn told(&self, _work: WorkNumber, _run: RunId, _round: usize) -> Result<Told, String> {
        Ok(Told::default())
    }

    /// The system prompt the line's session of this number, the line's first being none, began with, as this carrier
    /// kept it for the work; none where it kept none, as by default and for rounds carried out in no session. It is
    /// called off the loop, as [`Rounds::told`] is.
    fn system(&self, _work: WorkNumber, _line: &str, _session: u32) -> Result<Option<String>, String> {
        Ok(None)
    }

    /// What the agent of the round of this number of the run did from the mark on, as this carrier keeps it as it
    /// comes: each thing whole in the order done, every try in order, and the mark the next read goes on from; nothing
    /// where it keeps none, as by default. It is called off the loop, as [`Rounds::told`] is.
    fn doing(&self, _work: WorkNumber, _run: RunId, _round: usize, from: Mark) -> Result<Doings, String> {
        Ok(Doings {
            done: Vec::new(),
            next: from,
        })
    }

    /// What the repository of the work's project says of the work beside its records, as this carrier works it out
    /// with git: what the work changed, and, of a work that merged with no pull request kept, the pull request its
    /// merge names; nothing, as by default, for rounds that keep no repository. It is called off the loop, as
    /// [`Rounds::fork`] is.
    fn seen(&self, _of: OfWork) -> Pin<Box<dyn Future<Output = Result<Seen, String>> + Send + '_>> {
        Box::pin(async { Ok(Seen::default()) })
    }

    /// Each file the work changed, as [`Rounds::seen`] counts them; none, as by default, where nothing tells what it
    /// changed. It is called off the loop.
    fn changes(&self, _of: OfWork) -> Pin<Box<dyn Future<Output = Result<Option<Changes>, String>> + Send + '_>> {
        Box::pin(async { Ok(None) })
    }

    /// The unified diff of one file the work changed, between the base and the head [`Rounds::changes`] gives; none,
    /// as by default, where the work changed no file of that path. It is called off the loop.
    fn diff(
        &self,
        _of: OfWork,
        _path: String,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Diff>, String>> + Send + '_>> {
        Box::pin(async { Ok(None) })
    }

    /// The pull requests open on the host of this project's repository, as the carrier that keeps the repository asks
    /// the host; none, as by default, where the host has no pull requests, as the local repository; or why the host
    /// could not say. It is called off the loop.
    fn open_pulls(&self, _project: &str) -> Pin<Box<dyn Future<Output = PullsSaid> + Send + '_>> {
        Box::pin(async { Ok(None) })
    }

    /// Open pull requests into main from this work's branch.
    fn work_pulls(&self, _project: &str, _work: WorkNumber) -> Pin<Box<dyn Future<Output = PullsSaid> + Send + '_>> {
        Box::pin(async { Ok(None) })
    }

    /// The branches on the host of this project's repository but main and those the engine pushes a call's commit to
    /// for a while, each with the work it is the branch of, as the carrier that keeps the repository asks the host;
    /// none, as by default, where the host keeps no branches apart from the local repository; or why the host could not
    /// say. It is called off the loop.
    fn branches(&self, _project: &str) -> Pin<Box<dyn Future<Output = BranchesSaid> + Send + '_>> {
        Box::pin(async { Ok(None) })
    }

    /// Closes the pull request of this number on the host of this project's repository, saying `said` on it first,
    /// as the carrier that keeps the repository asks the host; or why the host could not. A pull request found closed
    /// already is left as it is and said closed, so that a close asked again after a stop is made once. By default no
    /// repository is kept, and none is closed. It is called off the loop.
    fn close_pull(
        &self,
        _project: &str,
        _number: u64,
        _said: String,
    ) -> Pin<Box<dyn Future<Output = PullClosedSaid> + Send + '_>> {
        Box::pin(async { Err("these rounds keep no project's repository, so no pull request is closed".to_string()) })
    }

    /// Whether the pull request of this number is merged into the main of this project's repository, as the carrier that
    /// keeps the repository asks the host; why it could not say. Rounds that keep no repository cannot say, as by
    /// default. It is called off the loop.
    fn pull_merged(&self, _project: &str, _number: u64) -> Pin<Box<dyn Future<Output = PullMergedSaid> + Send + '_>> {
        Box::pin(async {
            Err(PullUnasked {
                why: "these rounds have no host to ask".to_string(),
                hindrance: None,
            })
        })
    }

    /// When a line begins a new session, for rounds carried out in sessions: what they run on, and whether a new session
    /// of a line would begin with another system prompt or form of return than its session began with. None, as by
    /// default, for rounds carried out in no session, whose lines the loop begins no session for itself.
    fn policy(&self) -> Option<Policy> {
        None
    }

    /// Asks a fork of the session the round ran in a question (design document `testing`, 27), as the planner asks
    /// it: what the fork answered, or why it could not be asked. It is called off the loop, as [`Rounds::told`] is,
    /// and takes no slot. Rounds carried out in no session have none to fork, as by default.
    fn fork(&self, _fork: Fork) -> Pin<Box<dyn Future<Output = Result<Forked, ForkFailed>> + Send + '_>> {
        Box::pin(async {
            Err(ForkFailed::from(
                "these rounds are carried out in no session, which a fork could be asked of",
            ))
        })
    }

    /// What a fork of the round would find, asked before it is paid for: what the round's session holds, whether the
    /// cache still has it, what the fork may cost and where it may write its answer, or why the fork would be refused.
    /// Starts no program and writes nothing. `reports` are the program's price reports, as a fork is priced by. Rounds
    /// carried out in no session have none to look at, as by default.
    fn preview(
        &self,
        _fork: Fork,
        _reports: driver::prices::ForkPrices,
    ) -> Pin<Box<dyn Future<Output = Result<ForkPreview, ForkFailed>> + Send + '_>> {
        Box::pin(async {
            Err(ForkFailed::from(
                "these rounds are carried out in no session, which a fork could be asked of",
            ))
        })
    }

    /// What a fork took that began and was not recorded as ended ([`ForkLeft`]): its program was stopped with the
    /// process of the engine that ended, and what it took is what its stream says, as far as the carrier kept it; not
    /// known where that cannot be read. It is called off the loop, as [`Rounds::fork`] is, once as the engine starts for
    /// each such fork. Rounds carried out in no session have no fork, and say what they took is not known, as by default.
    fn fork_left(&self, _left: ForkLeft) -> Pin<Box<dyn Future<Output = Took> + Send + '_>> {
        Box::pin(async { Took::not_known() })
    }

    fn recover_fork(&self, left: ForkLeft) -> Pin<Box<dyn Future<Output = ForkRecovery> + Send + '_>> {
        Box::pin(async move {
            let reading = left.reading.as_deref().cloned().map(|mut reading| {
                for start in &mut reading.starts {
                    start.ended = work::fork_tree::End::Indeterminate;
                }
                reading
            });
            ForkRecovery {
                took: self.fork_left(left).await,
                reading,
                on: None,
            }
        })
    }

    fn trial_answer<'a>(
        &'a self,
        _reading: &'a work::fork_tree::Reading,
    ) -> Pin<Box<dyn Future<Output = Result<String, ForkFailed>> + Send + 'a>> {
        Box::pin(async {
            Err(ForkFailed::before_start(
                "The saved reading trial cannot be recovered.",
                ForkPreparation::TreeReadUnavailable,
            ))
        })
    }

    /// Sends the session a keep-warm ping, which only keeps its prompt cache from letting it go while its line waits:
    /// the reply says once what it took, or why it failed. Rounds carried out in no session are given none; by default
    /// a ping fails, saying so.
    fn ping(&self, _ping: Ping, reply: PingReply) {
        reply.failed(
            "these rounds are carried out in no session".to_string(),
            Spent::NOTHING,
            None,
        );
    }

    /// Lets go of what the rounds of this kind made for the work outside the engine, the work having ended and nothing
    /// of it being under way; the reply says once that it is let go. Given again after the process started again, it is
    /// the same letting go, and what was let go already is found let go. Rounds that make nothing outside the engine
    /// let go of nothing, as by default.
    fn release(&self, _release: Release, reply: ReleaseReply) {
        reply.released();
    }
}

/// A fork of a round's session. Its origin and results are taken from the work when the question is asked.
/// It also holds the round's historical read-only rule and the accounts the fork could use when asked.
#[derive(Clone, Debug)]
pub struct Fork {
    pub work: WorkNumber,
    pub reads_only: bool,
    pub item: Item,
    pub origin: Option<driver::history::ForkOrigin>,
    pub results: Vec<ForkResultFile>,
    pub tree_trial: Option<ForkTreeTrial>,
    /// The round whose message the fork is sent in place of a question, where it is sent one.
    pub resend: Option<ForkResend>,
    /// The round whose end in its session the fork begins at.
    pub run: RunId,
    pub round: usize,
    pub question: String,
    /// The block of the return of the session's form that the fork is told to write its answer in.
    pub into: String,
    pub ended: bool,
    pub accounts: SessionAccounts,
    /// The way for the fork to say to the loop that it began, which it records before the fork's program is started,
    /// and that an account's usage is due.
    pub teller: ForkTeller,
    /// Told, by being set, once whoever asked has given the fork up, or never where the way to tell it was dropped: the
    /// fork's program is stopped, and the fork ends having taken what its stream says.
    pub cut: watch::Receiver<bool>,
}

/// The message of a later round of the session, sent to a fork as it was kept, its named sections given whole at other
/// versions. The fork begins at the end of the last earlier round that reached the session, and runs with the model and
/// effort the resent round ran with.
#[derive(Clone, Debug)]
pub struct ForkResend {
    pub run: RunId,
    pub round: usize,
    /// The words the replaced sections are found and written in; none where nothing is replaced, and the message goes
    /// as it was kept.
    pub words: Option<context::resend::Words>,
    pub replacements: Vec<context::resend::Replacement>,
    pub model: String,
    pub effort: Option<String>,
}

/// What a fork of a round would find now ([`Rounds::preview`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForkPreview {
    pub round: (RunId, usize),
    /// What the session held as the round ended, in tokens, where it is known.
    pub held: Option<u64>,
    pub cache: PreviewCache,
    /// The lowest and highest the fork may cost, in millionths of a dollar, where the prices and what the session holds
    /// are known.
    pub estimate: Option<(u64, u64)>,
    /// The blocks of the session's return that hold a text, which `into` may name.
    pub blocks: Vec<String>,
}

/// Whether the cache still holds what a fork of a session would begin with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewCache {
    Alive,
    /// Let go, so many minutes ago.
    Expired(u64),
    /// Kept for the session's account, by its name, which was removed: a fork runs under another.
    Removed(String),
    /// Kept for the session's account, by its name, which is at its usage limit: a fork runs under another.
    AtLimit(String),
    /// Kept for the session's account, by its name, which the item is no longer pinned to: a fork runs under the pin.
    Pinned(String),
    Unknown,
}

/// The authority and historical candidates for a trial requested through the fork tool.
#[derive(Clone, Debug)]
pub struct ForkTreeTrial {
    pub caller: WorkNumber,
    pub call: HaltId,
    pub project: String,
    pub tries: Vec<driver::history::ForkTry>,
    pub entry_directories: Vec<String>,
    pub previous: Option<Box<work::fork_tree::Reading>>,
}

pub struct ForkRecovery {
    pub took: Took,
    pub reading: Option<work::fork_tree::Reading>,
    /// What the fork's last start was on, as the files it kept say; none where they do not.
    pub on: Option<work::RanAs>,
}

/// A tool result whose text the requested round may need to read again.
#[derive(Clone, Debug)]
pub struct ForkResultFile {
    pub call: HaltId,
    pub tool: String,
    pub text: Arc<str>,
    pub brought: bool,
}

impl ForkResultFile {
    pub fn of_round(tally: &driver::history::Tally, work: &Work, run: RunId, round: usize) -> Vec<Self> {
        (context::given_result_calls(tally.fork_result_inputs(work, run, round)).into_iter())
            .filter_map(|call| {
                let work::Halt::Asked(work::Ask::Tool { name, .. }) = work.halts.get(&call)? else {
                    return None;
                };
                Some(Self {
                    call,
                    tool: name.clone(),
                    // A file of a result that cannot be read says so.
                    text: match work.result_text(call) {
                        Ok(text) => text?,
                        Err(why) => why.to_string().into(),
                    },
                    brought: work.brought.contains_key(&call),
                })
            })
            .collect()
    }
}

/// The way for a fork to say to the loop what it does: that it began, and to wait for the loop to have recorded it
/// ([`Event::ForkBegan`]), and that a call it made under an account has the account's usage due ([`Message::UsageDue`]).
#[derive(Clone, Debug)]
pub struct ForkTeller {
    work: WorkNumber,
    /// The loop's channel; none where no loop records what a fork says, as where a carrier is tested alone.
    to: Option<mpsc::UnboundedSender<Message>>,
    fixture_prices: driver::prices::ForkPrices,
    /// The work that asked for the fork and pays for it, where that is another than the work forked.
    payer: Option<u64>,
    /// Whether the loop recorded that the fork began, which every copy of this says: a fork it recorded is ended by
    /// an entry of what it took, whatever it took ([`ForkTeller::recorded`]).
    recorded: Arc<AtomicBool>,
    reading: Arc<std::sync::OnceLock<work::fork_tree::Reading>>,
}

impl ForkTeller {
    /// The way that says it down this channel, as the loop makes it.
    pub fn new(work: WorkNumber, to: mpsc::UnboundedSender<Message>) -> Self {
        ForkTeller {
            work,
            to: Some(to),
            fixture_prices: driver::prices::ForkPrices::default(),
            payer: None,
            recorded: Arc::default(),
            reading: Arc::default(),
        }
    }

    /// The way of a fork this work asked for: where it is another than the work forked, it pays for the fork.
    pub fn asked_by(mut self, asking: WorkNumber) -> Self {
        self.payer = (asking != self.work).then_some(asking.0);
        self
    }

    pub(crate) fn payer(&self) -> Option<u64> {
        self.payer
    }

    /// The way that says it to none, which agrees to every fork at once: for whoever tests a carrier with no loop to
    /// record the forks it asks.
    pub fn to_none(work: WorkNumber, prices: driver::prices::ForkPrices) -> Self {
        ForkTeller {
            work,
            to: None,
            fixture_prices: prices,
            payer: None,
            recorded: Arc::default(),
            reading: Arc::default(),
        }
    }

    /// Says that the fork of the round of this number of the run, the fork of this number of that round, begins, and
    /// waits for the loop to record it and give the price view at that point. The loop refuses it while the engine
    /// is to stop, and a closed channel also refuses it.
    pub async fn begins(&self, run: RunId, round: usize, n: usize) -> Result<driver::prices::ForkPrices, ForkFailed> {
        self.begins_with(run, round, n, None).await
    }

    pub async fn begins_reading(
        &self,
        reading: &work::fork_tree::Reading,
    ) -> Result<driver::prices::ForkPrices, ForkFailed> {
        self.begins_with(reading.run, reading.round, reading.fork, Some(reading.clone()))
            .await
    }

    pub(crate) fn reading(&self) -> Option<&work::fork_tree::Reading> {
        self.reading.get()
    }

    async fn begins_with(
        &self,
        run: RunId,
        round: usize,
        n: usize,
        reading: Option<work::fork_tree::Reading>,
    ) -> Result<driver::prices::ForkPrices, ForkFailed> {
        let Some(to) = &self.to else {
            return Ok(self.fixture_prices.clone());
        };
        if let Some(reading) = &reading {
            self.reading.set(reading.clone()).map_err(|_| {
                ForkFailed::before_start(
                    "The isolated fork was already recorded.",
                    ForkPreparation::BeginningNotRecorded,
                )
            })?;
        }
        let (reply, answer) = oneshot::channel();
        let message = Message::ForkBegins {
            work: self.work,
            run,
            round,
            n,
            reading: reading.map(Box::new),
            payer: self.payer,
            reply,
        };
        let ended = || ForkFailed::before_start("The engine has ended: no fork begins.", ForkPreparation::EngineEnded);
        to.send(message).map_err(|_| ended())?;
        let prices = answer.await.map_err(|_| ended())??;
        self.recorded.store(true, Ordering::Relaxed);
        Ok(prices)
    }

    /// Whether the loop has recorded that the fork began.
    pub fn recorded(&self) -> bool {
        self.recorded.load(Ordering::Relaxed)
    }

    /// A call was made by the fork under the account of this name, whose program says nothing of the usage in its
    /// stream: the account's usage may have changed, and is read by the program's own start ([`Outside::read_usage`])
    /// where it was last heard of long enough ago. Said to none where no loop records what a fork says.
    pub fn usage_due(&self, account: String) {
        if let Some(to) = &self.to {
            // default: the send fails only where the loop has ended and the process is stopping, so no one is left to
            // tell.
            let _ = to.send(Message::UsageDue { account });
        }
    }
}

/// A fork that began and was not recorded as ended, which the engine's process before this one ended before it
/// recorded: which fork it was, its recorded program and the historical price reports for that program
/// ([`work::unended_forks`]).
#[derive(Clone, Debug)]
pub struct ForkLeft {
    pub work: WorkNumber,
    pub program: Option<String>,
    pub prices: driver::prices::ForkPrices,
    pub run: RunId,
    pub round: usize,
    pub n: usize,
    /// The first file of the next outstanding fork of this round, if any.
    pub next_file: Option<usize>,
    pub reading: Option<Box<work::fork_tree::Reading>>,
}

/// Why a fork could not be asked or gave no answer, what its program took where it ran, and how many processes it
/// left running in its group as it ended, which were stopped: a fork that ran spent money whether or not it answered,
/// and that is recorded with the work, as what it left is. A fork refused before its program ran cost nothing and has
/// none, and left nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct ForkFailed {
    pub why: String,
    pub diagnostic: Box<ForkDiagnostic>,
    pub took: Option<Took>,
    pub left: usize,
    /// What its program's last start was on; none where no program ran. Boxed to keep a failure small to hand back.
    pub on: Option<Box<work::RanAs>>,
}

impl ForkFailed {
    pub fn before_start(why: impl Into<String>, problem: ForkPreparation) -> Self {
        Self {
            why: why.into(),
            diagnostic: Box::new(ForkDiagnostic {
                attempt: ForkAttempt::NotStarted(problem),
                earlier: None,
                reading: None,
            }),
            took: None,
            left: 0,
            on: None,
        }
    }
}

impl From<String> for ForkFailed {
    fn from(why: String) -> Self {
        Self::before_start(why, ForkPreparation::Unknown)
    }
}

impl From<&str> for ForkFailed {
    fn from(why: &str) -> Self {
        ForkFailed::from(why.to_string())
    }
}

impl std::fmt::Display for ForkFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)?;
        match &self.took {
            Some(took) if took.unpriced => write!(
                f,
                " It cost more than ${:.4}: what some of its calls cost is not known.",
                took.usd_micros as f64 / 1e6
            ),
            Some(took) => write!(f, " It cost ${:.4}.", took.usd_micros as f64 / 1e6),
            None => Ok(()),
        }
    }
}

/// Facts the fork tool can give its caller without disclosing program output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForkDiagnostic {
    pub attempt: ForkAttempt,
    /// The first attempt, where the existing account retry ran a second.
    pub earlier: Option<ForkAttempt>,
    pub reading: Option<work::fork_tree::Reading>,
}

impl ForkDiagnostic {
    pub fn started(progress: ForkProgress) -> Self {
        Self {
            attempt: ForkAttempt::Started(progress),
            earlier: None,
            reading: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForkAttempt {
    NotStarted(ForkPreparation),
    Started(ForkProgress),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForkPreparation {
    Unknown,
    EmptyQuestion,
    MissingDestination,
    InvalidDestination {
        blocks: Vec<String>,
    },
    /// The round was flagged by the service's safety check.
    Flagged,
    /// The session was begun again after the round, the agents' program having lost it.
    SessionLost,
    /// The item is pinned to an account that was removed.
    PinnedAccountRemoved,
    /// The session was made by another program than the account's.
    OtherProgramSession,
    /// The round names no message a fork could begin at.
    NoMessage,
    RoundUnavailable,
    RoundUnderWay,
    SessionUnavailable,
    RoundSessionUnreadable,
    RoundPermissionsUnavailable,
    TreeProjectUnavailable,
    TreeProjectMismatch,
    TreeVersionUnavailable,
    TreeReadUnavailable,
    /// A round's message could not be sent to a fork again.
    Resend(ResendProblem),
    /// The rehearsal of an isolated read refused it.
    RehearsalRefused(RehearsalRefusal),
    SessionIdUnavailable,
    /// A later attempt was recorded for the session, and the program can fork only at its end.
    EarlierRoundUnsupported {
        program: String,
        run: RunId,
        round: usize,
        /// The session's last round, which alone can be forked, and why that cannot be either now.
        last: (RunId, usize),
        last_refused: Option<driver::history::LastRefusal>,
    },
    SessionBusy,
    WorktreeUnavailable,
    CredentialUnavailable,
    EngineStopping,
    EngineEnded,
    BeginningNotRecorded,
    GivenUp,
    SpawnFailed,
    /// A file the engine keeps for the fork could not be written before its program started.
    OwnFilesUnwritable(ForkIo),
}

/// Why a round's message cannot be sent to a fork again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResendProblem {
    /// The round is the first its session held.
    NoEarlierRound,
    /// The asking work and the asked one are not of the same recorded project.
    Project,
    /// The service's safety check refused the round's message.
    Flagged,
    /// The message kept of the round is missing or not whole.
    NoMessage,
    /// The flow version the round began on, or its words of a message, was not kept.
    WordsNotKept,
    /// The block has no version of this number to give.
    Version { block: String, version: u64 },
    /// The content of this version of the block cannot be read; why is in the engine's log.
    VersionUnread { block: String, version: u64 },
    /// What the round's flow version holds cannot be read; why is in the engine's log.
    FlowUnread,
    /// A message gives the block in a form made for the round or cut, so a version as kept would not be what the round
    /// would be sent.
    NotAsKept { block: String },
    /// No heading of the message shows the block at this version.
    SectionMissing { block: String, shown: u64 },
    /// More than one heading of the message shows the block at this version.
    SectionSeveral { block: String, shown: u64 },
    /// `replace` names the block at this version more than once.
    SectionTwice { block: String, shown: u64 },
}

/// What a rehearsal of an isolated read found that keeps the fork from starting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RehearsalRefusal {
    /// The recorded session could not be found, read or cut.
    Session,
    /// The rehearsal could not be set up or run.
    Setup,
    /// The program's reports or receipts failed the checks of the exchange.
    Exchange,
    /// The program ended before it had answered each message.
    Ended,
    /// A request held a file the program must not read.
    Attached,
    /// A request held a message after the one the fork begins at.
    AfterCut,
    /// A request offered another tool than the return, or could not be read.
    Tools,
    /// A request did not hold the session's history.
    History,
}

/// A file the engine keeps for a fork.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkFile {
    /// The directory the fork's files are in.
    Directory,
    /// The file of the question.
    Question,
    /// The files the program is started with.
    StartFiles,
    /// The record of the program's stream.
    Stream,
    /// The record of the calls the program's hook reports.
    Calls,
    /// The copy of the fork's answer.
    Answer,
}

/// The file of a fork that the engine could not write or read, and the kind of failure the system gave, which holds no
/// path: the whole text, with the path, is in [`ForkFailed::why`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForkIo {
    pub file: ForkFile,
    pub kind: std::io::ErrorKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForkProgress {
    pub end: ForkEnd,
    /// Whether the stream reported a call for the question itself. None means the evidence is incomplete.
    pub question_calls: Option<bool>,
    /// A recognized problem reported by the program, not a cause inferred from the retry rule.
    pub problem: Option<ForkProblem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkProblem {
    SessionUnavailable,
    AuthenticationRejected,
    Reported(Failure),
    OpeningReported(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkEnd {
    Returned,
    PlainText,
    MissingReturn,
    UnreadableReturn,
    ProgramError,
    Incomplete { ended: usize, expected: usize },
    Stopped,
    StoppedAsItBegan,
    ProcessIo,
    Isolated(work::fork_tree::Stop),
    OutputIo(ForkIo),
}

/// What a fork answered: its return, as JSON, where it wrote one, and what its program said at its end; what the fork
/// took, its cost and tokens, which are all of a round's spend that a fork keeps; what its first call read from the
/// cache and its whole prompt, whether the program compacted the session before that call, and what the session held
/// as the fork began, the context the round it begins at ended with, in tokens, where each is known; how many minutes
/// before the cache had let go what the fork begins with, where it had: the last call that read it was more than the
/// cache's life before; the round asked of, by run and number; the file the answer is kept in; the account the fork ran under, and why that is
/// the account in use and not the session's, where it is; and what the service said of the usage of that account, none
/// where it named none.
#[derive(Clone, Debug, PartialEq)]
pub struct Forked {
    /// The block of its return the fork was told to write its answer in.
    pub into: String,
    pub answer: Option<String>,
    pub text: String,
    pub diagnostic: ForkDiagnostic,
    pub took: Took,
    /// What its program's last start was on.
    pub on: Option<work::RanAs>,
    /// What the fork's first call read from the cache, and its whole prompt, in tokens, where the stream tells a call.
    pub read: Option<u64>,
    pub first_context: Option<u64>,
    /// Whether the program compacted the session before that call, so that the fork went on in a summary.
    pub compacted_first: bool,
    pub held: Option<u64>,
    pub expired: Option<u64>,
    pub round: (RunId, usize),
    pub kept: String,
    pub account: String,
    pub instead: Option<Instead>,
    pub usage: Vec<(Time, Said)>,
    pub account_addition: Option<usize>,
    /// How many processes its program left running in its group as it ended, which were stopped: kept with the work
    /// and said with the answer, as what it cost is.
    pub left: usize,
}

pub(crate) fn send_usage(
    to: &mpsc::UnboundedSender<Message>,
    account: &str,
    addition: Option<usize>,
    observations: Vec<(Time, Said)>,
) {
    if !observations.is_empty() {
        // default: the send fails only when the service loop has ended.
        let _ = to.send(Message::UsageObserved {
            account: account.to_string(),
            addition,
            observations,
        });
    }
}

/// What an agents' program says of the accounts added for it, which the owner's page shows beside the form that adds
/// one: how a token is got, how long it lasts, how a login is made, and whether the program says an account's usage. One
/// for each program the settings give a table of, so that an account may be added for any of them whichever the engine
/// runs.
#[derive(Clone, Debug, PartialEq)]
pub struct AccountProgram {
    /// The program's name.
    pub name: String,
    /// The sentence that says how the owner gets the token to paste, each command in it between backticks.
    pub adding: String,
    /// How long a token lasts from when it is added, in milliseconds; none where it has no end.
    pub life_ms: Option<u64>,
    /// The command the owner runs in a terminal to sign the program in in the login directory of an account, with
    /// `{name}` where the account's name goes; none where its accounts are tokens alone.
    pub login_command: Option<String>,
    /// Whether the program says the usage of an account added with a token, in windows.
    pub usage_by_token: bool,
    /// Whether the program says the usage of an account added with a login directory, in windows.
    pub usage_by_login: bool,
    /// How the service it calls prices its models' tokens.
    pub pricing: Pricing,
}

/// How the service a program calls prices a model's tokens, each as a number of tokens sent fresh
/// (`program::PriceShape`), and whether the program says what its rounds cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pricing {
    /// A write to the cache kept five minutes, and one kept an hour.
    pub written_short: f64,
    pub written_long: f64,
    /// A token that comes back, where that is the same share on every model.
    pub output: Option<f64>,
    /// The most a token read from the cache costs on any model.
    pub read_most: f64,
    pub reports_cost: bool,
}

/// A keep-warm ping of the session of this number of a line of the work.
#[derive(Clone, Debug)]
pub struct Ping {
    pub work: WorkNumber,
    /// The flow the work runs on.
    pub flow: Arc<Compiled>,
    pub line: String,
    /// Which of the line's sessions, counted from none.
    pub session: u32,
    /// The item the work is done for.
    pub item: Item,
    /// The work as it was kept when the ping was handed out.
    pub kept: Arc<Work>,
    /// The account the ping runs under: the one in use, which the session's last call ran under. None is handed out with
    /// none in use (decision no-default-credential); one handed out with none fails, its credential not given.
    pub account: Option<Account>,
}

/// The way to say once what came of a keep-warm ping.
#[derive(Debug)]
pub struct PingReply {
    work: WorkNumber,
    line: String,
    session: u32,
    to: mpsc::UnboundedSender<Message>,
}

impl PingReply {
    /// The reply that says what came of the ping down this channel, as the loop makes it; whoever tests a carrier
    /// makes one to read what the carrier says.
    pub fn new(work: WorkNumber, line: String, session: u32, to: mpsc::UnboundedSender<Message>) -> Self {
        PingReply {
            work,
            line,
            session,
            to,
        }
    }

    /// The ping ended, having taken this, started on `on`; none where no program was started.
    pub fn ended(self, spent: Spent, on: Option<work::RanAs>) {
        self.send(spent, None, on);
    }

    /// The ping failed, for this reason, having taken this, started on `on`; none where no program was started.
    pub fn failed(self, why: String, spent: Spent, on: Option<work::RanAs>) {
        self.send(spent, Some(why), on);
    }

    pub fn usage_observed(&self, account: &Account, observations: Vec<(Time, Said)>) {
        send_usage(&self.to, &account.name, account.addition, observations);
    }

    /// The ping's program ended by itself and left these many processes running in its group, which the carrier
    /// stopped: said before the ping's end.
    pub fn left_behind(&self, processes: usize) {
        let of = Left::Ping {
            line: self.line.clone(),
            session: self.session,
        };
        let event = Event::LeftBehind { of, processes };
        // default: where the loop has ended, the process is stopping: what the ping left is not counted.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    fn send(self, spent: Spent, failed: Option<String>, on: Option<work::RanAs>) {
        let event = Event::Pinged {
            line: self.line,
            session: self.session,
            spent,
            failed,
            on,
        };
        // default: where the loop has ended, the process is stopping: a ping still due is given again when it starts
        // again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }
}

/// A work that has ended, whose rounds' carriers let go of what they made for it outside the engine.
#[derive(Clone, Debug)]
pub struct Release {
    pub work: WorkNumber,
    /// How it ended.
    pub end: End,
    /// The proof version written with a no-change conclusion, from the recorded ending's flow.
    pub completion_proof: Option<(BlockId, Seq)>,
    /// The flow the work runs on.
    pub flow: Arc<Compiled>,
    /// The item the work is done for.
    pub item: Item,
    /// The work as it was kept when its release was handed out.
    pub kept: Arc<Work>,
}

/// The way to say once that what a work held is let go.
#[derive(Debug)]
pub struct ReleaseReply {
    work: WorkNumber,
    to: mpsc::UnboundedSender<Message>,
}

impl ReleaseReply {
    /// The reply that says what came of it down this channel, as the loop makes it; whoever tests a carrier makes one
    /// to read what the carrier says.
    pub fn new(work: WorkNumber, to: mpsc::UnboundedSender<Message>) -> Self {
        ReleaseReply { work, to }
    }

    /// What the work held could not be let go, for this reason.
    pub fn failed(self, why: String) {
        // default: where the loop has ended, the process is stopping: the release is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened {
            work: self.work,
            event: Event::NotReleased { why },
        });
    }

    /// What the work held is let go.
    pub fn released(self) {
        // default: where the loop has ended, the process is stopping: the release is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened {
            work: self.work,
            event: Event::Released,
        });
    }
}

/// What a round was told and what came back of it, as its carrier kept them: each try of it, in order. A round is
/// tried more than once where its carrier ran its program again for it. What is read of a round is bounded, and each
/// cut is said: a long message is cut, and tries past what is read of a round are left out and counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    pub tries: Vec<Try>,
    /// How many later tries were left out, those before them being as much as is read of a round.
    pub left_out: usize,
}

/// One try of a round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Try {
    /// The message it was told, as it was written, up to where it was cut.
    pub message: String,
    /// The message's whole length in bytes, where it was cut before its end.
    pub cut: Option<u64>,
    pub back: Back,
    /// What it ran on, as the work's records say its carrier chose it as the try began, or, for a try that began
    /// before tries were recorded, as its carrier kept it beside the try; none where neither says, as of a try kept
    /// before either, or of an act of the engine's own.
    pub ran: Option<RanOn>,
}

/// What came back of a try.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Back {
    /// Nothing that was kept: the try is under way, or it was stopped, never got as far as its program, or its program
    /// printed no result.
    Nothing,
    Returned(Returned),
    /// The program said the try failed, for this reason.
    Failed(String),
    /// What was kept of it could not be read, for this reason.
    Unreadable(String),
}

/// What came back of a try, as far as the page is given it: never the whole of what the program printed, which holds
/// what is not for the page, such as ids of sessions and of credentials.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Returned {
    /// The agent's closing words; none where they are the structured return itself.
    pub text: Option<String>,
    /// The structured return, as pretty-printed JSON.
    pub structured: Option<String>,
    /// What the program printed of how the try went, each by the key it printed it under, in the order it printed
    /// them, with its value: a number or a text.
    pub printed: Vec<(String, serde_json::Value)>,
}

/// A thing an agent was seen doing during its round, as its program said it as it went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doing {
    /// It used a tool by this name, on this where the tool's input names what: a command, a path, a pattern.
    Tool { name: String, on: Option<String> },
    /// It said this; the start of it where it is long.
    Said(String),
    /// Its session was being compacted.
    Compacting,
}

/// Where a read of what the agent of a round did goes on from: the try, the first being one, and how far into what
/// that try kept of its program's stream, in bytes. A round is read from its start at [`Mark::default`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub attempt: usize,
    pub at: u64,
}

impl Default for Mark {
    fn default() -> Self {
        Mark { attempt: 1, at: 0 }
    }
}

/// What the agent of a round did from a mark on: each thing with the try it was done in, the first being one, in the
/// order done; and the mark a later read goes on from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doings {
    pub done: Vec<(usize, Doing)>,
    pub next: Mark,
}

/// A work as the carrier of its project's repository is asked of it, off the loop: its number; its item, whose
/// project says which repository; and, where it merged and no pull request of it is kept, what its merge wrote, which
/// names the commit its merge made; and, where its item was ended as merged outside the engine, the pull request that
/// merged it, whose address the host gives.
#[derive(Clone, Debug)]
pub struct OfWork {
    pub work: WorkNumber,
    pub item: Item,
    pub merged: Option<String>,
    pub outside: Option<u64>,
}

impl OfWork {
    /// The work as the driver keeps it, with what its merge wrote where that is given, and the pull request that merged
    /// it outside the engine where it was.
    pub fn of(kept: &driver::Kept<'_>, merged: Option<String>) -> OfWork {
        OfWork {
            work: kept.head.number,
            item: kept.item.clone(),
            merged,
            outside: kept.work.records.merged_outside().map(|outside| outside.pull),
        }
    }
}

/// What the repository of a work's project says of the work beside its records.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// What the work changed; none where nothing of it is there to tell, as before its branch is made.
    pub changed: Option<Diffstat>,
    /// The pull request the commit its merge made names, where it was asked for one and the commit names one.
    pub pull: Option<Pull>,
}

/// What a work changed, between where its branch left main and the latest head the engine looked at: how many files, and
/// how many lines added and removed in them. What its worktree holds that is not committed is no part of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Diffstat {
    pub files: u64,
    pub added: u64,
    pub removed: u64,
}

/// A pull request on the host of a work's repository: its number, and its address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pull {
    pub number: u64,
    pub url: String,
}

/// A pull request open on the host of a project's repository, as a person lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenPull {
    pub number: u64,
    /// Whether the pull request goes from this repository into its configured main.
    pub own_main: bool,
    /// The work assigned this exact branch, when it goes into main.
    pub branch_work: Option<WorkNumber>,
    pub title: String,
    pub url: String,
    /// The branch its head is on.
    pub branch: String,
    /// Whether it is a draft, which is not yet for anyone to review or merge.
    pub draft: bool,
    /// When the host last updated it, in milliseconds since 1970.
    pub updated: u64,
}

/// What the host of a project's repository says of its open pull requests: them, none where the host has no pull
/// requests, as the local repository, or why it could not say.
pub type PullsSaid = Result<Option<Vec<OpenPull>>, String>;

/// A branch on the host of a project's repository: its name, the commit it is at, and the work it is the branch of,
/// where its name is one the installation gives a work's branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostBranch {
    pub name: String,
    /// The whole name of the commit.
    pub commit: String,
    pub work: Option<WorkNumber>,
}

/// What came of closing a pull request of a project's repository, as its host says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullClosed {
    /// It is closed: now, with the words said on it, or before, as by the same close cut off by a stop.
    Closed,
    /// It merged, and is not closed.
    Merged,
    /// The host has no pull request of that number.
    NoSuch,
    /// The host keeps no pull requests, as the local repository does not.
    NoPulls,
}

/// What the host of a project's repository says of closing a pull request: what came of it, or why it could not say.
pub type PullClosedSaid = Result<PullClosed, String>;

/// What the host of a project's repository says of its branches but main and those the engine pushes a call's commit
/// to for a while: them, in the order of their names; none where the host keeps no branches apart from the local
/// repository, as the local repository; or why it could not say.
pub type BranchesSaid = Result<Option<Vec<HostBranch>>, String>;

/// What the host of a project's repository said for the views of one call of [`LOOK`], read once off the loop before
/// they are worked out: its open pull requests and its branches. It is given to the views of that call alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRead {
    pub project: String,
    pub pulls: PullsSaid,
    pub branches: BranchesSaid,
}

/// What the host of a project's repository says of one pull request that an item's end as merged outside the engine names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PullMerged {
    /// It is merged into the project's main.
    Merged,
    /// It is not, for this reason, in words: the host has none of that number, it is open, it was closed without a
    /// merge, it merged into another branch, or the host has no pull requests.
    NotMerged(String),
}

/// Why the host of a project's repository could not say whether a pull request is merged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullUnasked {
    pub why: String,
    /// Where the host only could not answer for now (its limit, a fault of its own, the network): what keeps it and when
    /// it may be asked again where it says. None where no wait mends it: the project is not named or is held, or the host
    /// refuses.
    pub hindrance: Option<Hindrance>,
}

/// What the host of a project's repository says of a pull request: whether it is merged into the project's main, or why
/// it could not say.
pub type PullMergedSaid = Result<PullMerged, PullUnasked>;

/// Each file a work changed, as [`Diffstat`] counts them, in the order of their paths; the commit where its branch left
/// main and the head they are between.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changes {
    pub base: String,
    pub head: String,
    pub files: Vec<FileChanged>,
}

/// A file a work changed: its path, and the lines added and removed, none of a binary file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChanged {
    pub path: String,
    pub added: u64,
    pub removed: u64,
    pub binary: bool,
}

/// The unified diff of one file a work changed, up to where it was cut, with its whole length in bytes where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    pub path: String,
    pub text: String,
    pub cut: Option<u64>,
}

/// What runs the tools that agents ask for.
///
/// Both methods are called inside the loop, between two things it takes: each returns at once, and does its work
/// elsewhere, on a task or a thread of its own, so that the loop is held up by no tool.
pub trait Tools: Send + Sync {
    /// Runs the tool. The call has its result when the reply gives it.
    fn call(&self, call: ToolCall, reply: CallReply);

    /// Withdraws the call, whose run was abandoned: the tool is stopped where it runs, and the call has the result of
    /// a withdrawn halt ([`Carriers::halts`]) for its result, or the result that came before it could be stopped. A
    /// call has one result: where the reply it was made with is still held, that one is used and this one dropped,
    /// and where the call's result was sent already this one is dropped and nothing more is sent.
    fn withdraw(&self, call: ToolCall, reply: CallReply);

    /// Cancels a measurement of a call of the tool that runs the project's tests: what is left of it is not run, and
    /// the call goes on with the rest. Whether it was taken: not where that measurement already came to its end.
    fn cancel_measure(&self, _cancel: &MeasureCancel<'_>) -> bool {
        true
    }

    /// The machine and workflow pairs this open call could have dispatched a measurement to before startup.
    fn measurement_recovery(&self, _call: &RecoveryCall<'_>) -> Vec<store::Recovery> {
        Vec::new()
    }

    /// Reserve the machines before returning. Check them off the loop and report clearance or a fault.
    fn recover_measurements(&self, _recoveries: Vec<store::Recovery>, _reply: RecoveryReply) {}

    /// The host evidence for one workflow shared by one or more reserved machines.
    fn read_measurement_recovery<'a>(
        &'a self,
        _recoveries: &'a [store::Recovery],
    ) -> Pin<Box<dyn Future<Output = Result<RecoveryRead, String>> + Send + 'a>> {
        Box::pin(async { Err("This project's host cannot read GitHub workflow runs".to_string()) })
    }

    /// Follows a run found during recovery until GitHub confirms that it ended.
    fn follow_measurement_recovery(&self, _run: u64) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>> {
        Box::pin(async { Err("This project's host cannot follow GitHub workflow runs".to_string()) })
    }
}

/// A measurement that is cancelled: the call, its place among those the request names, and who cancels it and why.
pub struct MeasureCancel<'a> {
    pub work: WorkNumber,
    pub call: HaltId,
    pub item: &'a Item,
    pub place: usize,
    pub by: &'a work::Actor,
    pub why: &'a str,
}

pub struct RecoveryCall<'a> {
    pub work: WorkNumber,
    pub halt: HaltId,
    pub project: &'a str,
    pub input: &'a str,
    pub since: Option<Time>,
    pub turns: &'a [store::TurnTaken],
}

pub struct RecoveryRead {
    pub runs: BTreeMap<String, BTreeSet<u64>>,
    pub incomplete: Option<String>,
}

#[derive(Clone)]
pub struct RecoveryReply(mpsc::UnboundedSender<Message>);

impl RecoveryReply {
    pub fn new(to: mpsc::UnboundedSender<Message>) -> Self {
        Self(to)
    }

    pub fn checked(&self, recoveries: Vec<store::Recovery>) {
        // default: the send fails only where the loop has ended and the process is stopping, so no one is left to read
        // the check, and the next start makes it again.
        let _ = self.0.send(Message::MeasurementsRecovered(recoveries));
    }

    pub fn failed(&self, recovery: store::Recovery, why: String) {
        // default: the send fails only where the loop has ended and the process is stopping, so no one is left to read
        // the fault, and the next start checks again and reports it again.
        let _ = self.0.send(Message::MeasurementRecoveryFailed { recovery, why });
    }
}

/// The name of the tool by which a cell reads views of the items as the engine works them out at that moment
/// (`agents/tools/look.toml`). The loop answers a call of it itself, through [`Views`], since only the loop holds the
/// driver the views are worked out from.
pub const LOOK: &str = "look";

/// What works out the views a call of the tool [`LOOK`] asks for: the items, their works, questions and talks as the
/// owner's page works them out, from the driver as the loop holds it; and, by the same view, each item a round is given
/// after a version that names it ([`Round::named_items`]). It is given to the loop by the program that wires the
/// carriers, which has the page's code, so that `service` depends on none of it (principle `dependencies-one-way`).
///
/// It is called inside the loop, between two things it takes, and returns at once: it reads the driver, the
/// observations among it, which the driver reads on its store's own connection, and what the loop gives it, and changes
/// nothing. A view that reads the host of the project, as its open pull requests do, is worked out once the loop has
/// read the host off the loop ([`HostRead`]).
pub trait Views: Send + Sync {
    /// Whether the views `input` asks for read the host of the asking work's project: the loop then reads the host
    /// once, off the loop, and works the views out once it has.
    fn reads_host(&self, input: &str) -> bool;

    /// Placed work whose current pull requests an item-only view asks for.
    fn pull_items(&self, _driver: &driver::Driver, _project: &str, _input: &str) -> Vec<WorkNumber> {
        Vec::new()
    }

    /// The call's result: the views `input` asks for, worked out from `driver` at `now`, in the words of the tool's
    /// file, for the work that asks, `asking`, whose item is of the project `project`, none where it is of none, with
    /// what the host of that project said where the loop read it for the call. What the request asks that cannot be
    /// read is said in the result, which is all the call is given.
    fn look(
        &self,
        driver: &driver::Driver,
        now: Time,
        asking: (WorkNumber, Option<&str>),
        input: &str,
        host: Option<&HostRead>,
    ) -> String;

    /// A call's bounded view and any delivered waits it explicitly reports gone.
    fn look_call(
        &self,
        driver: &driver::Driver,
        now: Time,
        asking: (WorkNumber, Option<&str>),
        _halt: HaltId,
        input: &str,
        host: Option<&HostRead>,
    ) -> (String, Vec<decide::records::WaitDisposition>) {
        (self.look(driver, now, asking, input, host), Vec::new())
    }

    /// The bounded view given with an entry about an item, without the talk.
    /// The loop supplies addressed messages separately by their exact numbers.
    fn item(&self, driver: &driver::Driver, now: Time, asking: (WorkNumber, Option<&str>), item: ItemNumber) -> String;
}

/// What looks at the network while the rounds of a service wait for it to be reached: whether the service, the agents'
/// or the acts' host, can be reached from here, as far as a look that costs no round and writes nothing can tell.
///
/// It is called off the loop, on a thread that may wait on the network for a few seconds.
pub trait Network: Send + Sync {
    /// Whether the network reaches the service now.
    fn reached(&self) -> bool;
}

/// What checks the outside the agents' rounds need while they wait for it, by itself and with no round: an account to
/// run under, the network to their service and a short request the service answers, each in turn, so that what is down
/// is said by the first that is. It touches no work's session, and costs at most that short request, which also says
/// the account's usage.
///
/// It is called off the loop, and may take as long as the short request may.
pub trait Outside: Send + Sync {
    /// What the outside is now, under this account: the one in use, or one the owner's look at the accounts is taken
    /// under. With none, no account is in use, which is down with nothing run.
    fn check(&self, account: Option<Account>) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>>;

    /// What the outside is under this token of an account not yet kept, to be added for the agents' program of this
    /// name: the check a token is taken on before it is kept, which finds a token the service refuses as a command line
    /// that cannot run.
    fn check_token(&self, program: &str, token: Token) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>>;

    /// What the outside is under the login directory of the account of this name, to be added for the agents' program of
    /// this name, which the owner has signed the program in in: the check an account of that kind is taken on before it
    /// is added. The directory is made, and a guide the program would read from it or a missing sign-in is found as a
    /// command line that cannot run, with the words that say so. Where the program has no accounts of this kind, none
    /// can run.
    fn check_login(&self, program: &str, account: String) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        let program = program.to_string();
        Box::pin(async move {
            Heard::from(Found::Down {
                failure: Failure::CannotRun,
                why: format!("the agents' program {program} has no login accounts, so {account} cannot be one"),
                resets: None,
            })
        })
    }

    /// What the program says of the usage of this account by its own start alone, with no short request to the service
    /// beside it, so that it spends no request of the model and none of the account's usage: the usage it says, or why
    /// it could not be read; none where the program has no such read for an account that signs in as this one does,
    /// as by default. It is made once a call, of a try of a round or of a fork, was made under an account whose program
    /// says nothing of the usage in its stream, which changes as calls are made, and no more often than the usage of the
    /// account is looked at ([`driver::LOOK_AFTER_MS`]). One start of the program more, which only the program can make:
    /// its stream and hooks say nothing of the usage, and what it keeps in its own files is a format it does not give.
    fn read_usage(&self, _account: Account) -> Pin<Box<dyn Future<Output = ProgramRead> + Send + '_>> {
        Box::pin(async { None })
    }
}

/// What a check of the outside heard: what it found, in words that hold no token, and what the service said of the
/// usage of the account or of the token it was taken under, none where it said nothing; a short request that met the
/// usage limit with no word of a window says the account is at its limit.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub found: Found,
    pub usage: Option<Said>,
    /// The usage events in the check, at the times they were observed.
    pub observations: Option<Vec<(Time, Said)>>,
    /// Why the program's own read of the account's usage could not be made or read, where the check made it and it
    /// failed.
    pub not_read: Option<String>,
}

impl From<Found> for Heard {
    /// What was found, with no word of usage.
    fn from(found: Found) -> Heard {
        Heard {
            found,
            usage: None,
            observations: None,
            not_read: None,
        }
    }
}

/// The token of an account the agents' program may run under: a secret, given to the program alone, in a variable of
/// its environment, and to what keeps it outside the engine. It says nothing of itself in a debug print, and has no
/// other print and no form the store or a page could take it in.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub fn new(secret: String) -> Token {
        Token(secret)
    }

    /// The secret, for the program's environment and for what keeps it.
    pub fn secret(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(..)")
    }
}

/// The login directory of an account, which a start of the agents' program runs in, while it is held: the directory of
/// an account is not taken away while a start runs in it.
pub struct Login {
    dir: std::path::PathBuf,
    /// What counts the start, which lets the directory go when it is dropped.
    _held: Box<dyn Send + Sync>,
}

impl Login {
    /// The directory, held by `held` until this is dropped.
    pub fn new(dir: std::path::PathBuf, held: Box<dyn Send + Sync>) -> Login {
        Login { dir, _held: held }
    }

    /// The directory the program runs in.
    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }
}

impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Login({})", self.dir.display())
    }
}

/// What keeps the credentials of the accounts the agents' programs may run under, outside the engine, each under its
/// account's name: the token of an account, or the login directory of one that is a login, which is the directory of the
/// program the account was added for. Each method may wait on what keeps them, and is called off the loop.
pub trait Tokens: Send + Sync {
    /// Keeps the token under the name, in place of any kept under it before.
    fn keep(&self, name: &str, token: &Token) -> Result<(), String>;

    /// The token kept under the name; or why it cannot be given, in the words of what keeps it.
    fn token(&self, name: &str) -> Result<Token, String>;

    /// Lets go of the credential of the account of this name, added for this agents' program, as `kind` says what it is:
    /// the token kept under the name, or the login directory of the account in the program's, which is not taken away
    /// while a start runs in it; nothing where none is. Where the account is a login of a program that has none, why.
    fn let_go(&self, name: &str, kind: AccountKind, program: &str) -> Result<(), String>;

    /// Why no token can be kept or given now, in words, as where what keeps them is missing; none where one can. While
    /// it says so, no account is added or taken, and no agent runs.
    fn closed(&self) -> Option<String>;

    /// Makes the login directory of the account of this name for the agents' program of this name, where it is not made,
    /// for the owner to sign in in: gives why it cannot be made. Where the program has no accounts of that kind, none
    /// can be.
    fn prepare_login(&self, name: &str, program: &str) -> Result<(), String> {
        Err(format!(
            "the agents' program {program} has no login accounts, so {name} cannot be one"
        ))
    }

    /// The login directory of the account of this name, added for the agents' program of this name, which is a login's,
    /// ready for a start of the program to run in, held until the [`Login`] is let go of; or why the login cannot be run
    /// in: the program has no accounts of this kind, the directory is gone, or it holds what would change the rounds.
    /// Called off the loop.
    fn enter_login_of(&self, name: &str, program: &str) -> Result<Login, String> {
        Err(format!(
            "the agents' program {program} has no login accounts, so {name} cannot be one"
        ))
    }
}

/// Tokens kept in this process's memory alone, for tests and the scripted carriers.
#[derive(Default)]
pub struct KeptTokens {
    kept: Mutex<BTreeMap<String, Token>>,
    /// Why no token can be kept or given, where a test says so.
    refusing: Mutex<Option<String>>,
    /// Why no token can be let go of, where a test says so.
    holding: Mutex<Option<String>>,
    /// Why a token cannot be kept, where a test says so, though the tokens are open and give those they hold.
    failing: Mutex<Option<String>>,
    /// Each account asked to be let go of, in the order asked: its name, what its credential is and the agents' program
    /// it was added for.
    let_go_of: Mutex<Vec<(String, AccountKind, String)>>,
}

/// A year, in milliseconds: how long a token lasts, as the program that makes the most says of its tokens.
pub const YEAR_MS: u64 = 365 * 24 * 60 * 60 * 1000;

/// What a lock holds, whole whatever panicked while it was held: each change is one insert, take or set.
fn locked<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // default: a poisoned lock is taken as it stands because each change under these locks is one insert, take or set,
    // so the value is whole whatever panicked, as the doc says.
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl KeptTokens {
    /// Tokens kept in memory, none refused.
    pub fn new() -> KeptTokens {
        KeptTokens::default()
    }

    /// Tokens kept in memory, none kept or given for this reason.
    pub fn refusing(why: &str) -> KeptTokens {
        let tokens = KeptTokens::default();
        tokens.refuse(Some(why));
        tokens
    }

    /// From now on no token is kept or given, for this reason, as [`Tokens::closed`] says it; or, with none, every one
    /// is.
    pub fn refuse(&self, why: Option<&str>) {
        *locked(&self.refusing) = why.map(str::to_string);
    }

    /// From now on no token can be let go of, for this reason, or, with none, every one can.
    pub fn hold(&self, why: Option<&str>) {
        *locked(&self.holding) = why.map(str::to_string);
    }

    /// From now on no token can be kept, for this reason, or, with none, every one can; those held are given still.
    pub fn fail_keeping(&self, why: Option<&str>) {
        *locked(&self.failing) = why.map(str::to_string);
    }

    /// The names tokens are kept under.
    pub fn names(&self) -> Vec<String> {
        locked(&self.kept).keys().cloned().collect()
    }

    /// Each account asked to be let go of, in the order asked, with what its credential is and the program it was added
    /// for, whether or not it could be.
    pub fn let_go_of(&self) -> Vec<(String, AccountKind, String)> {
        locked(&self.let_go_of).clone()
    }
}

impl Tokens for KeptTokens {
    fn keep(&self, name: &str, token: &Token) -> Result<(), String> {
        if let Some(why) = locked(&self.failing).clone() {
            return Err(why);
        }
        locked(&self.kept).insert(name.to_string(), token.clone());
        Ok(())
    }

    fn token(&self, name: &str) -> Result<Token, String> {
        (locked(&self.kept).get(name).cloned()).ok_or_else(|| format!("no token is kept under the name {name}"))
    }

    fn let_go(&self, name: &str, kind: AccountKind, program: &str) -> Result<(), String> {
        locked(&self.let_go_of).push((name.to_string(), kind, program.to_string()));
        if let Some(why) = locked(&self.holding).clone() {
            return Err(why);
        }
        locked(&self.kept).remove(name);
        Ok(())
    }

    fn closed(&self) -> Option<String> {
        locked(&self.refusing).clone()
    }
}

/// What carries out each kind of todo.
#[derive(Clone)]
pub struct Carriers {
    /// The rounds of the cells an agent carries out.
    pub agents: Arc<dyn Rounds>,
    /// The rounds of the cells that are the engine's own acts.
    pub acts: Arc<dyn Rounds>,
    pub tools: Arc<dyn Tools>,
    /// How many rounds of agents of each project's works may go on at once as the engine starts, by the project's name:
    /// it gives the agents of a project's works no more than this, until the owner sets the project other slots, and the
    /// project's others wait for a slot of it in the engine's order. The engine's own acts take none.
    pub slots: BTreeMap<String, usize>,
    /// The project the observations the engine adds of its own are of, which the installation names
    /// (decision the-engines-own-project-is-a-required-setting).
    pub engine_project: String,
    /// How many open children an act may leave an item with, as the installation's settings say
    /// ([`driver::Driver::hold_children`]); none where no settings say, when no act is held to a number of them.
    pub children: Option<driver::Children>,
    /// The level of an item on a flow whose items stand at a root, as the installation's settings say
    /// ([`driver::Driver::hold_root_level`]); none where no settings say, when no such item is held to a level.
    pub root_level: Option<String>,
    /// What the address of a run of CI begins with, of each project whose host has a page for its runs.
    pub run_pages: BTreeMap<String, String>,
    /// The check of the outside the agents' rounds need, while they wait for it.
    pub outside: Arc<dyn Outside>,
    /// The look at the network to the host the acts reach; none where no network reaches it, as the local repository.
    pub host: Option<Arc<dyn Network>>,
    /// What keeps the credentials of the accounts.
    pub tokens: Arc<dyn Tokens>,
    /// What each agents' program an account may be added for says of its accounts, in the order of the programs' names:
    /// those the settings give a table of, whichever the engine runs. A program not here has no account added for it.
    pub account_programs: Arc<crate::Swap<Vec<AccountProgram>>>,
    /// The result a halt has where the engine ends it itself, in the words beside the flows: the loop gives it to a
    /// run at its limit and to the engine's wait, and the tools give it to a tool's call they stop.
    pub halts: flow::agents::Halts,
    /// The tool `fork` as the words beside the flows say it: the texts of its results. With none, a call of it is given
    /// to the tools like any other.
    pub fork_tool: Option<flow::agents::Tool>,
    /// A call of this tool stays on the loop so the send and its result commit together.
    pub conversation_tool: Option<flow::agents::Tool>,
    /// The bounded item text reader uses the records held by the loop.
    pub item_text_tool: Option<flow::agents::Tool>,
    /// What works out the views of the tool [`LOOK`], which the loop answers a call of with. With none, a call of it is
    /// given to the tools like any other, which have no such tool.
    pub views: Option<Arc<dyn Views>>,
    /// The tool `act` ([`driver::batch::ACT`]) as the words beside the flows say it, with the levels the items it adds
    /// and changes are checked against: the loop makes a call's batch with the driver it holds. With none, a call of it
    /// is given to the tools like any other, which have no such tool.
    pub acting: Option<Arc<crate::Acting>>,
}

impl Carriers {
    /// What carries out the rounds of cells of this kind.
    pub fn rounds(&self, kind: Kind) -> &Arc<dyn Rounds> {
        match kind {
            Kind::Agent => &self.agents,
            Kind::Engine => &self.acts,
        }
    }

    /// What the round was told and returned, as the carrier of its cell's kind kept them; for a cell of no kind
    /// known, one the flow no longer has, as the first carrier that kept anything of it. It waits on the disk.
    pub fn told(&self, kind: Option<Kind>, work: WorkNumber, run: RunId, round: usize) -> Result<Told, String> {
        let carriers = match kind {
            Some(kind) => vec![self.rounds(kind)],
            None => vec![&self.agents, &self.acts],
        };
        let mut told = Told::default();
        for rounds in carriers {
            told = rounds.told(work, run, round)?;
            if !told.tries.is_empty() {
                break;
            }
        }
        Ok(told)
    }

    /// The system prompt the line's session of this number, the line's first being none, began with, as the agents'
    /// carrier kept it. It waits on the disk.
    pub fn system(&self, work: WorkNumber, line: &str, session: u32) -> Result<Option<String>, String> {
        self.agents.system(work, line, session)
    }

    /// What the agent of the round did from the mark on, as the carrier of its cell's kind keeps it, or, for a cell of
    /// no kind known, as the first carrier that keeps anything of it from there. It waits on the disk.
    pub fn doing(
        &self,
        kind: Option<Kind>,
        (work, run, round): (WorkNumber, RunId, usize),
        from: Mark,
    ) -> Result<Doings, String> {
        let carriers = match kind {
            Some(kind) => vec![self.rounds(kind)],
            None => vec![&self.agents, &self.acts],
        };
        let mut doings = Doings {
            done: Vec::new(),
            next: from,
        };
        for rounds in carriers {
            doings = rounds.doing(work, run, round, from)?;
            if !doings.done.is_empty() || doings.next != from {
                break;
            }
        }
        Ok(doings)
    }

    /// What the repository of the work's project says of it beside its records, as the carrier of the engine's acts,
    /// which keeps that repository, works it out.
    pub async fn seen(&self, of: OfWork) -> Result<Seen, String> {
        self.acts.seen(of).await
    }

    /// Each file the work changed, as the carrier of the engine's acts works it out.
    pub async fn changes(&self, of: OfWork) -> Result<Option<Changes>, String> {
        self.acts.changes(of).await
    }

    /// The unified diff of one file the work changed, as the carrier of the engine's acts works it out.
    pub async fn diff(&self, of: OfWork, path: String) -> Result<Option<Diff>, String> {
        self.acts.diff(of, path).await
    }

    /// The pull requests open on the host of this project's repository, as the carrier of the engine's acts asks the
    /// host.
    pub async fn open_pulls(&self, project: &str) -> PullsSaid {
        self.acts.open_pulls(project).await
    }

    /// Whether the pull request of this number is merged into the main of this project's repository, as the carrier of
    /// the engine's acts asks the host.
    pub async fn pull_merged(&self, project: &str, number: u64) -> PullMergedSaid {
        self.acts.pull_merged(project, number).await
    }
}

/// A round of a run, to give or to stop.
#[derive(Clone, Debug)]
pub struct Round {
    pub work: WorkNumber,
    /// The flow the work runs on.
    pub flow: Arc<Compiled>,
    pub cell: CellSpec,
    pub run: RunId,
    /// Which round of the run it is, the first being one.
    pub number: usize,
    pub given: Given,
    /// The item the work is done for: its title and the items it depends on, which do not change once it is added.
    pub item: Item,
    /// The work as it was kept when the round was handed out.
    pub kept: Arc<Work>,
    /// What the round is judged by while it runs: the lines the history of its cell and its flow give, in every work
    /// on the flow (crate `driver`, module `history`).
    pub lines: Lines,
    /// For a round of an engine's own cell: the tests the merged checks of the work's project have, by unit and name,
    /// which a test of the check before the merge is new to the project without (crate `driver`, module `timed`);
    /// empty for any other round.
    pub known_tests: Arc<BTreeSet<work::timed::NamedTest>>,
    /// For a round of an engine's own cell of a work asked for an early run: the works that run names, each with its item
    /// and its records (crate `driver`, `Driver::ahead_works`); empty for any other round.
    pub ahead: BTreeMap<WorkNumber, (store::ItemNumber, Arc<Work>)>,
    /// The account the round runs under: the one in use as it was handed out, every try of it running under it. Where
    /// none was, the round fails as its credential cannot be given (decision no-default-credential).
    pub account: Option<Account>,
    /// Each newly given message, keyed by the block and place of its entry. The
    /// latest entry for each item also carries the bounded view of the work as the
    /// loop handed the round out. Empty for a stop, a telling or a cell given no
    /// such datum. The carrier adds these details with `context::with_items`.
    pub named_items: BTreeMap<(BlockId, Seq), String>,
    /// The active notice chosen when the normal agent round is offered.
    pub project_notice: Option<(u64, String)>,
}

/// Whether a work's next measurement slice can be dispatched from the machine queue.
#[derive(Clone, Debug, Default)]
pub struct MeasurementStatus {
    pub paused: bool,
    /// Changes on each pause. A slice that was waiting before it has lost its place even if the work is running again.
    pub pause: u64,
    /// The first pause that ends a visit begun in this state, even when later states have already been published.
    pub(crate) visit_end: Arc<OnceLock<Time>>,
    /// The work is repairing a current failure on main.
    pub repairs_main: bool,
}

impl MeasurementStatus {
    /// Ends the queue visit of a running work and advances its pause number.
    pub fn pause_at(&mut self, now: Time) {
        self.paused = true;
        self.pause += 1;
        let ended = std::mem::take(&mut self.visit_end);
        // default: a visit ends by the first pause, which sets this once; where states published since share the
        // end and an earlier pause has set it, that time stands.
        let _ = ended.set(now);
    }

    pub fn visit_end(&self) -> Arc<OnceLock<Time>> {
        self.visit_end.clone()
    }
}

/// A work's eligibility and the lock shared by the live states of this installation's works.
#[derive(Clone, Debug)]
pub struct MeasurementWatch {
    pub receiver: watch::Receiver<MeasurementStatus>,
    pub(crate) publication: Arc<Mutex<()>>,
}

impl MeasurementWatch {
    /// A fixed state for a call that does not receive saved changes from the service.
    pub fn fixed(paused: bool) -> Self {
        Self {
            receiver: watch::channel(MeasurementStatus {
                paused,
                ..MeasurementStatus::default()
            })
            .1,
            publication: Arc::default(),
        }
    }

    /// Keeps all queue eligibility stable while a machine chooses its next slice.
    pub fn lock_publication(&self) -> std::sync::MutexGuard<'_, ()> {
        locked(&self.publication)
    }
}

/// A call of a run that a tool answers, to make or to withdraw.
#[derive(Clone, Debug)]
pub struct ToolCall {
    pub work: WorkNumber,
    pub flow: Arc<Compiled>,
    pub run: RunId,
    pub call: HaltId,
    /// The tool.
    pub name: String,
    /// What it is run on.
    pub input: String,
    /// The item the work is done for, as a round is given it.
    pub item: Item,
    /// The work as it was kept when the call was handed out.
    pub kept: Arc<Work>,
    /// How the saved state of the work changes while a measurement can still ask for a machine.
    pub measurement: Option<MeasurementWatch>,
    /// For a call of the tool that runs the project's tests: how long one test may run before it is stopped, in
    /// milliseconds, as the history of the project's merged checks says it (crate `driver`, module `timed`).
    pub test_time: Option<f64>,
    /// For a call of the tool that runs the project's tests: the median of each test's times in the project's earlier
    /// fast runs, in milliseconds, by the name a request asks for it by (crate `driver`, module `timed`); empty for
    /// any other call.
    pub fast_medians: Arc<BTreeMap<String, f64>>,
    /// For a call of the tool that runs the project's tests: what the project's earlier fast requests usually take
    /// (crate `driver`, module `requests`); nothing for any other call.
    pub fast_usual: Arc<driver::requests::FastUsual>,
    /// For a call of the tool that runs the project's tests: for each machine, how long a run may wait for a runner
    /// before it is past the line of the machine's worst waits of earlier hours, in milliseconds (crate `driver`, module
    /// `load`); empty for any other call.
    pub queue_lines: Arc<BTreeMap<String, u64>>,
    /// For a call of the tool that runs the project's tests: the tests that are red on the main of the work's project,
    /// which a failed test of the result is said to be among (crate `driver`, module `red_main`).
    pub red_on_main: Vec<driver::red_main::RedTest>,
    /// For a call of the tool that runs the project's tests: the named checks that are red on the main of the work's
    /// project, which a failed check of the result is said to be among.
    pub red_checks_on_main: Vec<driver::red_main::RedCheck>,
    /// For a call of the tool that runs the project's tests: the machine the work's latest run of the project's CI was
    /// placed on, where the work's build is kept; none where it has had none.
    pub built_on: Option<String>,
    /// For a call of the tool that runs the project's tests: the measurements that are refused a machine, each by the
    /// step that failed there for several works and the observation that said it (crate `driver`, module
    /// `machine_fault`); empty for any other call.
    pub machine_faults: Vec<driver::machine_fault::NotPlaced>,
    /// For a call of the tool that runs the project's tests: the turns on a machine that measurements of this call took
    /// and no end was kept for, which a slice whose run is on the machine already after a stop takes its turn from;
    /// empty for any other call.
    pub turns_without_end: Vec<store::TurnTaken>,
    /// For a call of `run_tests`: the measurement waits and turns that ended, for this call only.
    pub ended_turns: Vec<store::MachineHold>,
}

/// The way to say once that a round ended, or that it failed.
#[derive(Debug)]
pub struct RoundReply {
    work: WorkNumber,
    run: RunId,
    to: mpsc::UnboundedSender<Message>,
}

/// The way to give a call its result, once.
#[derive(Debug)]
pub struct CallReply {
    work: WorkNumber,
    call: HaltId,
    to: mpsc::UnboundedSender<Message>,
}

impl RoundReply {
    /// The reply that says what came of it down this channel, as the loop makes it; whoever tests a carrier makes one
    /// to read what the carrier says.
    pub fn new(work: WorkNumber, run: RunId, to: mpsc::UnboundedSender<Message>) -> Self {
        RoundReply { work, run, to }
    }

    /// The way to say, while the round is under way, what each of its tries runs on and which session of its line it
    /// began for a reason of its own.
    pub fn teller(&self) -> Teller {
        Teller {
            work: self.work,
            run: self.run,
            to: self.to.clone(),
        }
    }

    /// The way to say where the round of this number of the run, the first being one, stands as it goes, while it is
    /// under way.
    pub fn saying(&self, round: usize) -> Saying {
        Saying {
            work: self.work,
            under: Under::Round { run: self.run, round },
            to: self.to.clone(),
        }
    }

    /// The way to say what the host found of the work while the round is under way.
    pub fn hosting(&self) -> Hosting {
        Hosting {
            work: self.work,
            to: self.to.clone(),
        }
    }

    /// The round ended: this came back, and it took this.
    pub fn ended(self, came: Came, spent: Spent) {
        let event = Event::Returned {
            run: self.run,
            came,
            spent,
        };
        // default: where the loop has ended, the process is stopping: the round is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// The round ended as [`RoundReply::ended`] says, and its work is to wait for the owner, for this reason, which
    /// the owner reads: the carrier found that the work should not go on before the owner has looked, as when it has
    /// spent more than it may. The engine's pause and then the end are sent down the loop's one channel in that order,
    /// so that the loop takes the pause while the round is still under way: what came back is taken as from any
    /// round, and no next round begins. The owner lets the work on again as from any pause.
    pub fn ended_and_paused(self, came: Came, spent: Spent, why: String) {
        let paused = Event::Paused {
            by: Pauser::Engine,
            why: Some(why),
            waits_for: Vec::new(),
            batch: None,
        };
        // default: where the loop has ended, the process is stopping: the round is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened {
            work: self.work,
            event: paused,
        });
        self.ended(came, spent);
    }

    /// The round failed, for this reason, having taken this: nothing came back, for a cause no kind tells apart. The
    /// engine pauses the work with the reason as it takes this; once the owner lets the work on, the run's next round
    /// is given what this one was.
    pub fn failed(self, why: String, spent: Spent) {
        self.failed_as(Failure::Other, None, None, why, spent);
    }

    /// The round failed as [`RoundReply::failed_as`] says, and its work is to wait for the owner, for this reason, as
    /// when the round took it over its budget: the pause is sent first, as [`RoundReply::ended_and_paused`] sends it.
    pub fn failed_and_paused(self, failure: Failure, resets: Option<Time>, why: String, spent: Spent, pause: String) {
        let paused = Event::Paused {
            by: Pauser::Engine,
            why: Some(pause),
            waits_for: Vec::new(),
            batch: None,
        };
        // default: where the loop has ended, the process is stopping: the round is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened {
            work: self.work,
            event: paused,
        });
        self.failed_as(failure, resets, None, why, spent);
    }

    /// The round failed, for this reason, having taken this, for a cause of this kind, as the carrier told it apart;
    /// `resets` says when the account's usage limit resets, where that is the cause and its report says when, and
    /// `hindrance` what kept the host from running the engine's act and when it may be asked again, where the cause is
    /// [`Failure::Held`]. The engine handles the failure as its kind says.
    pub fn failed_as(
        self,
        failure: Failure,
        resets: Option<Time>,
        hindrance: Option<Hindrance>,
        why: String,
        spent: Spent,
    ) {
        self.say_failed(failure, resets, hindrance, why, spent, None);
    }

    /// The round of an act of the engine's failed, for this reason, as [`Self::failed_as`] says, `stopped_after_ms`
    /// being the time limit of its cell at which the engine stopped it, where it did. An act takes no cost and no
    /// tokens.
    pub fn act_failed(
        self,
        failure: Failure,
        hindrance: Option<Hindrance>,
        stopped_after_ms: Option<u64>,
        why: String,
    ) {
        self.say_failed(failure, None, hindrance, why, Spent::NOTHING, stopped_after_ms);
    }

    fn say_failed(
        self,
        failure: Failure,
        resets: Option<Time>,
        hindrance: Option<Hindrance>,
        why: String,
        spent: Spent,
        stopped_after_ms: Option<u64>,
    ) {
        let event = Event::Failed {
            run: self.run,
            why,
            failure,
            resets,
            hindrance,
            spent,
            stopped_after_ms,
        };
        // default: where the loop has ended, the process is stopping: the round is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }
}

/// The way to say what happens while a round is under way, as often as it happens: each is taken while the round is
/// still under way, before its end.
#[derive(Clone, Debug)]
pub struct Teller {
    work: WorkNumber,
    run: RunId,
    to: mpsc::UnboundedSender<Message>,
}

/// The way to say where a round or a call stands as it goes, which no record holds: the engine keeps the latest while
/// it is under way, and the page shows it (crate `driver`, module `along`). Said again and again, it costs nothing
/// where nothing changed.
#[derive(Clone, Debug)]
pub struct Saying {
    work: WorkNumber,
    under: Under,
    to: mpsc::UnboundedSender<Message>,
}

/// The way to say what the host of a work's repository found of the work while a round or a call of it is carried
/// out, which is kept with the work: the pull request the work is checked through.
#[derive(Clone, Debug)]
pub struct Hosting {
    work: WorkNumber,
    to: mpsc::UnboundedSender<Message>,
}

impl Hosting {
    /// Waits for the store to keep a merge-check workflow operation.
    pub async fn keep_check_ci(&self, run: RunId, round: usize, operation: work::CheckCiOperation) -> bool {
        let (reply, kept) = oneshot::channel();
        let event = Event::CheckCi { run, round, operation };
        if self
            .to
            .send(Message::HappenedAndKept {
                work: self.work,
                event,
                kept: reply,
            })
            .is_err()
        {
            return false;
        }
        // default: a dropped reply gives no confirmation that the operation was kept.
        kept.await.unwrap_or(false)
    }

    /// The work is checked through the pull request of this number, at this address; said again at each check, it is
    /// kept once.
    pub fn pulled(&self, number: u64, url: String) {
        let event = Event::Pulled { number, url };
        // default: where the loop has ended, the process is stopping: what is given again finds the pull request again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// The engine merged the work's branch, landing `commit` on main, where `checked`, the commit the check judged, has
    /// the same tree; said again for the same merge, it is kept once.
    pub fn merged(&self, checked: String, commit: String) {
        let event = Event::Merged { checked, commit };
        // default: where the loop has ended, the process is stopping: what is given again finds the merge made already.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// A round of the check took its share of a verdict on the lot the work was checked in, as `check` says it; said
    /// again for the same verdict, it is kept once.
    pub fn lot_checked(&self, check: work::LotCheck) {
        let event = Event::LotChecked { check };
        // default: where the loop has ended, the process is stopping: the round given again judges the lot again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// The engine is about to send a merge request for the work's pull request of this number, asking to merge the
    /// commit `checked`. Gives whether the work kept the request, which is waited for: a request that is not kept is not
    /// sent, so that one sent is always known to have been (decision `a-merge-request-is-kept-before-it-is-sent`). It
    /// gives `false` where the loop has ended, and where the work did not keep it.
    pub async fn merge_sent(&self, pull: u64, checked: String) -> bool {
        let (reply, kept) = oneshot::channel();
        let event = Event::MergeSent { pull, checked };
        let message = Message::HappenedAndKept {
            work: self.work,
            event,
            kept: reply,
        };
        if self.to.send(message).is_err() {
            return false;
        }
        // default: where the loop ends before it answers, the sender is dropped and the request was not kept.
        kept.await.unwrap_or(false)
    }

    /// Waits until the engine keeps a new intent or answer for a pushed workflow's cancellation.
    pub async fn keep_workflow_cancel(&self, key: work::WorkflowCancelKey, state: work::WorkflowCancelState) -> bool {
        let (reply, kept) = oneshot::channel();
        let event = Event::WorkflowCancel { key, state };
        let message = Message::HappenedAndKept {
            work: self.work,
            event,
            kept: reply,
        };
        if self.to.send(message).is_err() {
            return false;
        }
        // default: where the loop ends before it answers, the sender is dropped and the request was not kept.
        kept.await.unwrap_or(false)
    }

    /// The engine learned for certain whether a merge request it sent for this pull request landed: the latest that has
    /// no answer and asked to merge `checked`; said where no request waits for its answer, it is kept for none.
    pub fn merge_settled(&self, pull: u64, checked: String, landed: bool) {
        let event = Event::MergeSettled { pull, checked, landed };
        // default: where the loop has ended, the process is stopping: what is given again reads the pull request again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// The engine learned for certain that no merge request it sent for this pull request landed or can: each that has
    /// no answer is answered as not landed; said where none waits, it is kept for none.
    pub fn merges_not_landed(&self, pull: u64) {
        let event = Event::MergesNotLanded { pull };
        // default: where the loop has ended, the process is stopping: what is given again reads the pull request again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// The host read a run of the project's CI, which this call or round asked for, and says how long its tests and
    /// jobs took, or that it gives no time; said again for the same run, it is kept once.
    pub fn timed(&self, reading: work::Reading) {
        let event = Event::Timed { reading };
        // default: where the loop has ended, the process is stopping: what is given again reads the run again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// The call of `run_tests`, of this budget in whole seconds, had these of its tests kept from their end by the
    /// budget: refused before anything ran, or stopped or not started by the run; said before the call's result, and
    /// kept once.
    pub fn short_of_time(&self, call: HaltId, budget: u64, tests: Vec<work::Short>) {
        let event = Event::ShortOfTime { call, budget, tests };
        // default: where the loop has ended, the process is stopping: what is given again says it again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// A wait of the work says this of the machine whose runner label this is, which the projects' CI runs on: that a run
    /// still waits for a runner of it, that its runners were listed, or that a measurement of the work holds the turn on
    /// it. Said again at every look of the wait; what it says goes to no record of the work.
    pub fn machine(&self, machine: &str, seen: driver::load::Seen) {
        // default: where the loop has ended, the process is stopping: what is given again says it again.
        let _ = self.to.send(Message::Machine {
            work: self.work,
            machine: machine.to_string(),
            seen,
        });
    }

    /// The project's check the host ran for the work, for a round of an act or a call, ended by itself and left these
    /// many processes running in its group, which the host stopped: said before the round's end or the call's result.
    pub fn left_behind(&self, of: Left, processes: usize) {
        let event = Event::LeftBehind { of, processes };
        // default: where the loop has ended, the process is stopping: what the check left is not counted.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }
}

impl Saying {
    /// Where it stands now; none where it no longer stands anywhere it says, as once the CI run it ran as has ended.
    pub fn say(&self, along: Option<Along>) {
        self.say_at_pause(along, None);
    }

    /// A wait belonging to the given visit to the measurement queue.
    pub fn measurement_wait(&self, along: Along, pause: u64) {
        self.say_at_pause(Some(along), Some(pause));
    }

    fn say_at_pause(&self, along: Option<Along>, measurement_pause: Option<u64>) {
        // default: where the loop has ended, the process is stopping: what is given again says it again.
        let _ = self.to.send(Message::Along {
            work: self.work,
            under: self.under,
            along,
            measurement_pause,
        });
    }
}

impl Teller {
    pub async fn batch_landing(&self, tip: &str, action: driver::mq::Landing) -> bool {
        let (kept, reply) = oneshot::channel();
        let message = Message::BatchLanding {
            work: self.work,
            run: self.run,
            tip: tip.to_owned(),
            action,
            kept,
        };
        // default: no acknowledgment means no permission to push.
        self.to.send(message).is_ok() && reply.await.unwrap_or(false)
    }

    /// What the calls to the model of the round of this number, the first being one, have come to so far, against the
    /// lines of their history: no record holds it, and the engine keeps the latest while the round is under way. Said
    /// again for each call of the round.
    pub fn going(&self, round: usize, going: Going) {
        // default: where the loop has ended, the process is stopping: what is given again says it again.
        let _ = self.to.send(Message::Along {
            work: self.work,
            under: Under::Round { run: self.run, round },
            along: Some(Along::Going(going)),
            measurement_pause: None,
        });
    }

    /// The try of this number of the round, the first being one, begins on this.
    pub fn ran_on(&self, attempt: usize, on: RanOn) {
        self.tell(Event::Ran {
            run: self.run,
            attempt,
            on,
        });
    }

    /// The message of the try of this number of the round, the first being one, fills this into its session: said
    /// after the try's beginning and before its message is given, so that what a session holds is in the records.
    pub fn filled(&self, attempt: usize, fills: Vec<Fill>) {
        self.tell(Event::Filled {
            run: self.run,
            attempt,
            fills,
        });
    }

    /// What the calls to the model of the try of this number of the round came to, as the carrier read them: said
    /// before the round's end, so that it is in the records with the round.
    pub fn measured(&self, attempt: usize, measures: Measures) {
        self.tell(Event::Measured {
            run: self.run,
            attempt,
            measures,
        });
    }

    /// The program of the try of this number of the round said the session it runs in by this id, its own: said before
    /// the round's end, so that the line's next round goes on in the session under it.
    pub fn said_session(&self, attempt: usize, id: String) {
        self.tell(Event::SaidSession {
            run: self.run,
            attempt,
            id,
        });
    }

    /// The program of the try of this number of the round of this number ended by itself and left these many
    /// processes running in its group, which the carrier stopped: said before the round's end, so that it is in the
    /// records with the round.
    pub fn left_behind(&self, round: usize, attempt: usize, processes: usize) {
        let of = Left::Try {
            run: self.run,
            round,
            attempt,
        };
        self.tell(Event::LeftBehind { of, processes });
    }

    /// The round of this number, of a line that changes only the project's tests, begins on this head of the work, none
    /// where the branch holds no change of its own. Gives whether the work kept it, which is waited for: the round's
    /// program is not started before it is, so that a round given again after the engine ended finds what the round
    /// began on, and a program's own commits are never counted into it. It gives `false` where the loop has ended, and
    /// where the work did not keep it.
    pub async fn began_on(&self, round: usize, head: Option<String>) -> bool {
        let (reply, kept) = oneshot::channel();
        let event = Event::BeganOn {
            run: self.run,
            round,
            head,
        };
        let message = Message::HappenedAndKept {
            work: self.work,
            event,
            kept: reply,
        };
        if self.to.send(message).is_err() {
            return false;
        }
        // default: where the loop ends before it answers, the sender is dropped and the head was not kept.
        kept.await.unwrap_or(false)
    }

    /// Main at `main` did not merge into the work's branch before the first round of this run, with these files in
    /// conflict; said again for the same run, it is kept once.
    pub fn main_conflicted(&self, main: String, files: Vec<String>) {
        self.tell(Event::MainConflicted {
            run: self.run,
            main,
            files,
        });
    }

    /// Keeps the restore of the files the round of this number changed outside the project's tests, before the branch
    /// is touched; gives whether the work kept it now, which is waited for. One owed already as given is not kept
    /// again and gives `false`, so the caller asks only for one the work does not hold yet.
    pub async fn restore_kept(
        &self,
        run: RunId,
        round: usize,
        began: Option<String>,
        agents: Option<String>,
        files: Vec<work::RestoreFile>,
    ) -> bool {
        self.kept_and_waited(Event::RestoreKept {
            run,
            round,
            began,
            agents,
            files,
        })
        .await
    }

    /// Keeps what came of the latest restore of the round; gives whether the work holds it.
    pub async fn restore_came(&self, run: RunId, round: usize, outcome: work::restores::Outcome) -> bool {
        self.kept_and_waited(Event::RestoreCame { run, round, outcome }).await
    }

    /// Says the event of the work and waits until it is kept; `false` where the work did not keep it.
    async fn kept_and_waited(&self, event: Event) -> bool {
        let (reply, kept) = oneshot::channel();
        let message = Message::HappenedAndKept {
            work: self.work,
            event,
            kept: reply,
        };
        if self.to.send(message).is_err() {
            return false;
        }
        // default: where the loop ends before it answers, the sender is dropped and nothing was kept.
        kept.await.unwrap_or(false)
    }

    /// The line's session was reopened during the round, for this reason: the agents' program had lost the one the
    /// round was to go on in, or compacted it.
    pub fn session_began(&self, line: String, why: Why) {
        self.tell(Event::Anew { line, why });
    }

    /// The source outside the work that writes the block says this of it now: the carrier read it of what the round
    /// leaves, as the design tree on the work's branch after a round that committed to it. It is written as a new
    /// version of the block, while the round is under way.
    pub fn outside_wrote(&self, block: BlockId, content: String) {
        self.outside_choice(block, content, None);
    }

    /// Report the state of a check that could not finish, before the round waits for a retry.
    pub fn outside_choice(&self, block: BlockId, content: String, value: Option<String>) {
        self.tell(Event::Wrote {
            block,
            by: Outsider::Outside,
            content,
            matters: true,
            value,
        });
    }

    /// As [`Teller::outside_wrote`], for the round: the version is put into it, so that the round is told of it and its
    /// run consumes it; where the block says it already, the version that says it is put in, and none is written. The
    /// carrier does it for what it did or read itself for the round, as taking main in.
    pub fn outside_wrote_for_round(&self, block: BlockId, content: String) {
        self.choice_for_round(block, content, None);
    }

    /// A retry may replace the verdict that its own round recorded.
    pub fn choice_for_round(&self, block: BlockId, content: String, value: Option<String>) {
        self.tell(Event::WroteForRound {
            value,
            run: self.run,
            block,
            content,
        });
    }

    /// Reports a problem the engine can finish this act without resolving.
    pub fn work_observation(&self, title: String, text: String) {
        // default: once the loop has ended, nothing can be kept.
        let _ = self.to.send(Message::WorkObservation {
            kept: None,
            work: self.work,
            title,
            text,
        });
    }

    /// A check adopted its lot's base. Publish a fresh read while the carrier still holds the repository lock, in
    /// the same order as the watch's reads. Other members report the adopted base without publishing an older read.
    pub fn adopted_main(&self, round: usize, block: BlockId, content: String, read_for: Option<&str>) {
        if let Some(project) = read_for {
            // default: a closed channel means the engine loop has ended and cannot take the read.
            let _ = self.to.send(Message::Outside {
                project: project.to_string(),
                source: driver::MAIN.to_string(),
                content: content.clone(),
            });
        }
        self.tell(Event::AdoptedMain {
            run: self.run,
            round,
            block,
            content,
        });
    }

    /// The round was given what the owner said to it, which the engine gave to be told it ([`Rounds::tell`]): these
    /// versions are put into it. Said before the round's end.
    pub fn said_to_round(&self, versions: Vec<(BlockId, decide::Seq)>) {
        self.tell(Event::SaidToRound {
            run: self.run,
            versions,
        });
    }

    pub fn usage_observed(&self, account: &Account, at: Time, said: Said) {
        send_usage(&self.to, &account.name, account.addition, vec![(at, said)]);
    }

    /// A call of the round was made under the account of this name, whose program says nothing of the usage in its stream:
    /// its usage may have changed, and is read by the program's own start ([`Outside::read_usage`]) where it was last heard
    /// of long enough ago.
    pub fn usage_due(&self, account: String) {
        // default: the send fails only where the loop has ended and the process is stopping, so no one is left to tell.
        let _ = self.to.send(Message::UsageDue { account });
    }

    /// The service the round reaches answered it: the agents' service, with a message that is no error, or the host,
    /// at a request of the act that it answered without an error. It serves the round, which a wait every work shares
    /// for it may be over by.
    pub fn answered(&self) {
        // default: the send fails only where the loop has ended and the process is stopping, so no one is left to tell.
        let _ = self.to.send(Message::Answered {
            work: self.work,
            run: self.run,
        });
    }

    fn tell(&self, event: Event) {
        // default: where the loop has ended, the process is stopping: the round is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }
}

impl CallReply {
    /// The reply that says what came of it down this channel, as the loop makes it; whoever tests a carrier makes one
    /// to read what the carrier says.
    pub fn new(work: WorkNumber, call: HaltId, to: mpsc::UnboundedSender<Message>) -> Self {
        CallReply { work, call, to }
    }

    /// The way to say where the call stands as it goes, while it has no result.
    pub fn saying(&self) -> Saying {
        Saying {
            work: self.work,
            under: Under::Call(self.call),
            to: self.to.clone(),
        }
    }

    /// The way to say what the host found of the work while the call has no result.
    pub fn hosting(&self) -> Hosting {
        Hosting {
            work: self.work,
            to: self.to.clone(),
        }
    }

    /// The host could not carry the call out for now, for this reason, and may be asked again after `retry` where it
    /// says when: the call has no result yet, and the engine holds it until a wait of its own has.
    pub fn held(self, obstacle: decide::Obstacle, retry: Option<decide::Retry>) {
        let event = Event::Held {
            halt: self.call,
            obstacle,
            retry,
        };
        // default: where the loop has ended, the process is stopping: the call is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// The call of the tool `query` has this result, which came to this.
    pub fn queried(self, result: String, outcome: work::QueryOutcome) {
        let event = Event::Queried {
            halt: self.call,
            result,
            outcome,
        };
        // default: where the loop has ended, the process is stopping: the call is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }

    /// The call has this result.
    pub fn done(self, result: String) {
        let event = Event::Done {
            halt: self.call,
            result,
        };
        // default: where the loop has ended, the process is stopping: the call is handed out again when it starts
        // again.
        let _ = self.to.send(Message::Happened { work: self.work, event });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rounds that keep, of every round, one try with this message, or nothing.
    struct Keeps(Option<&'static str>);

    impl Rounds for Keeps {
        fn give(&self, _: Round, _: RoundReply) {}

        fn stop(&self, _: Round, _: RoundReply) {}

        fn told(&self, _: WorkNumber, _: RunId, _: usize) -> Result<Told, String> {
            let tries = (self.0.iter())
                .map(|message| Try {
                    message: message.to_string(),
                    cut: None,
                    back: Back::Nothing,
                    ran: None,
                })
                .collect();
            Ok(Told { tries, left_out: 0 })
        }
    }

    struct NoTools;

    impl Tools for NoTools {
        fn call(&self, _: ToolCall, _: CallReply) {}

        fn withdraw(&self, _: ToolCall, _: CallReply) {}
    }

    struct Well;

    impl Outside for Well {
        fn check(&self, _: Option<Account>) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
            Box::pin(async { Found::Well.into() })
        }

        fn check_token(&self, _: &str, _: Token) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
            Box::pin(async { Found::Well.into() })
        }
    }

    fn carriers(agents: Option<&'static str>, acts: Option<&'static str>) -> Carriers {
        Carriers {
            agents: Arc::new(Keeps(agents)),
            acts: Arc::new(Keeps(acts)),
            tools: Arc::new(NoTools),
            slots: BTreeMap::new(),
            engine_project: crate::Scripted::ENGINE_PROJECT.to_string(),
            children: None,
            root_level: None,
            run_pages: Default::default(),
            outside: Arc::new(Well),
            host: None,
            tokens: Arc::new(KeptTokens::new()),
            account_programs: crate::Swap::new(Vec::new()),
            halts: crate::Scripted::halts(),
            fork_tool: None,
            conversation_tool: None,
            item_text_tool: None,
            views: None,
            acting: None,
        }
    }

    #[test]
    fn a_token_says_nothing_of_itself_in_a_debug_print() {
        let token = Token::new("sk-ant-oat01-secret".to_string());
        assert_eq!(format!("{token:?}"), "Token(..)");
        assert_eq!(format!("{:?}", Some(token.clone())), "Some(Token(..))");
        assert_eq!(token.secret(), "sk-ant-oat01-secret");
    }

    // An outside that says nothing of logins finds a login account a command line that cannot run, and says that the
    // program has none, naming it: no account of a program with no logins is added. Fails where a check that does not
    // know of logins finds one well. Microseconds.
    #[tokio::test]
    async fn an_outside_that_says_nothing_of_logins_finds_a_login_account_a_command_line_that_cannot_run() {
        let heard = Well.check_login("codex", "plan".to_string()).await;
        assert_eq!(
            heard,
            Heard::from(Found::Down {
                failure: Failure::CannotRun,
                why: "the agents' program codex has no login accounts, so plan cannot be one".to_string(),
                resets: None,
            })
        );
    }

    // Tokens that were told nothing of logins have no directory to run in and none that can be made, and say which
    // program has none. Fails where one is given.
    #[test]
    fn tokens_with_no_logins_have_no_directory_to_run_in_or_way_to_make_one() {
        let tokens = KeptTokens::new();
        assert!(tokens.enter_login_of("plan", "codex").is_err());
        assert_eq!(
            tokens.prepare_login("plan", "codex"),
            Err("the agents' program codex has no login accounts, so plan cannot be one".to_string())
        );
    }

    fn messages(told: Told) -> Vec<String> {
        told.tries.into_iter().map(|t| t.message).collect()
    }

    #[test]
    fn a_round_is_told_by_the_carrier_of_its_cells_kind() {
        let carriers = carriers(Some("an agent's"), Some("an act's"));
        let told = |kind| messages(carriers.told(Some(kind), WorkNumber(1), RunId(1), 1).unwrap());
        assert_eq!(told(Kind::Agent), ["an agent's"]);
        assert_eq!(told(Kind::Engine), ["an act's"]);
    }

    /// Rounds in which, of every round, an agent did these things, read from the mark on, the mark counting what was
    /// read; or where reading them fails.
    struct Did(Result<Vec<(usize, Doing)>, &'static str>);

    impl Rounds for Did {
        fn give(&self, _: Round, _: RoundReply) {}

        fn stop(&self, _: Round, _: RoundReply) {}

        fn doing(&self, _: WorkNumber, _: RunId, _: usize, from: Mark) -> Result<Doings, String> {
            let done = self.0.clone().map_err(str::to_string)?;
            let read = usize::try_from(from.at).unwrap();
            Ok(Doings {
                next: Mark {
                    attempt: 1,
                    at: done.len() as u64,
                },
                done: done[read..].to_vec(),
            })
        }
    }

    fn did(
        agents: Result<Vec<(usize, Doing)>, &'static str>,
        acts: Result<Vec<(usize, Doing)>, &'static str>,
    ) -> Carriers {
        let mut carriers = carriers(None, None);
        carriers.agents = Arc::new(Did(agents));
        carriers.acts = Arc::new(Did(acts));
        carriers
    }

    // What the agent of a round did is read from the carrier of its cell's kind; for a cell of no kind known, from the
    // first carrier that has anything of it from the mark on, the agents' carrier before the acts'; and a carrier that
    // cannot read what it kept says why, which the first carrier that has something does not hide. Fails where the kind
    // is not looked at, where a carrier with something is passed over for the next, or where one that fails is.
    #[test]
    fn what_the_agent_of_a_round_did_is_read_from_the_carrier_of_its_cells_kind_or_the_first_that_has_something() {
        let said = |text: &str| (1, Doing::Said(text.to_string()));
        let key = (WorkNumber(1), RunId(1), 1);
        let things = |carriers: &Carriers, kind| carriers.doing(kind, key, Mark::default()).map(|d| d.done);
        let both = did(Ok(vec![said("agent")]), Ok(vec![said("act")]));
        assert_eq!(things(&both, Some(Kind::Agent)), Ok(vec![said("agent")]));
        assert_eq!(things(&both, Some(Kind::Engine)), Ok(vec![said("act")]));
        assert_eq!(things(&both, None), Ok(vec![said("agent")]));
        let acts_alone = did(Ok(Vec::new()), Ok(vec![said("act")]));
        assert_eq!(things(&acts_alone, None), Ok(vec![said("act")]));
        assert_eq!(things(&acts_alone, Some(Kind::Agent)), Ok(Vec::new()));
        let none = did(Ok(Vec::new()), Ok(Vec::new()));
        assert_eq!(things(&none, None), Ok(Vec::new()));
        let broken = did(Err("rounds/1/1-1.stream.jsonl: Is a directory"), Ok(vec![said("act")]));
        assert_eq!(
            things(&broken, None),
            Err("rounds/1/1-1.stream.jsonl: Is a directory".to_string())
        );
        let after = did(Ok(vec![said("agent")]), Err("never read"));
        assert_eq!(things(&after, None), Ok(vec![said("agent")]));
    }

    #[test]
    fn a_round_of_a_cell_the_flow_no_longer_has_is_told_by_the_first_carrier_that_kept_it() {
        let told = |carriers: Carriers| messages(carriers.told(None, WorkNumber(1), RunId(1), 1).unwrap());
        assert_eq!(told(carriers(Some("an agent's"), None)), ["an agent's"]);
        assert_eq!(told(carriers(None, Some("an act's"))), ["an act's"]);
        assert!(told(carriers(None, None)).is_empty());
    }
}
