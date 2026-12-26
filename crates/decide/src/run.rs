//! What a run does next, from what it has done so far.
//!
//! A run is one entering of its cell (design document `data-and-context`, 7). It is made of rounds: the first, each one
//! after a return was sent back, and each one after a round failed. At the end of a round its agent, or the engine's
//! own act, returns, and a return is of one of two kinds (design document `data-and-context`, 30): it asks for calls
//! and for nothing else, dealing with nothing; or it does the cell's work, saying which of what ran the round it has
//! dealt with and writing its blocks. A return that does not meet what the flow requires, one that mixes the two among
//! it, is sent back: the next round is given why. One that meets it is taken, and ends the run: the calls it asks for
//! are made, or the run writes its blocks and what it dealt with is consumed. A cell whose run asked for calls is
//! entered again as a new run once their results are in, which the walk says. How often a return is sent back has a
//! limit, at which the owner lets the run go on or cancels the work.
//!
//! A round may also fail: nothing came back, as when whatever carries it out could not start or gave nothing usable.
//! Whatever carried it out tells the cause apart ([`Failure`]), and each kind is handled its own way. A failure in
//! passing is tried again, after a wait that grows each time, as a call of the run that the engine makes; so many in a
//! row and the next pauses the work ([`pausing`]). A return that could not be read is sent back, as any return that
//! does not meet what the flow requires. A round the run guard stopped, which only records from before the guard was
//! removed hold, is tried again in a new session of its line, and never pauses the work. A round that the owner or the
//! overseer ended is tried again, and its failure counts toward no pause; as with any round cut off, what carried it
//! out has the work wait for the owner where it is over its budget, what the round cost is not known, or a restore is
//! owed. A round the service's safety check flagged pauses the work at once, as one that trying again cannot mend, and
//! its line begins a new session, since the message refused stays in the one that holds it. A cause outside every work,
//! the same for all (the account's usage limit, a command line that cannot run, no network, a service that is down),
//! holds the agents' rounds of every work, which is no matter of one run's: the run only has its next round once they
//! may begin again, and so many failures of the run in a row for such a cause, each after the engine found the outside
//! well, and the next pauses the work. A round of the engine's own act that the host only kept from running for now
//! (its limit on requests, a fault of its own, no machine taking a run) is waited out, until the time the host names
//! where it names one, and counts toward no pause. Any other failure pauses the work as the round fails, so that the
//! owner sees the cause first. Once the work is let on, the run has its next round, given what the failed round was
//! given, and the failures counted in a row start anew. A round that failed, or a return that was sent back, deals with
//! nothing.
//!
//! A pause of the work holds back the rounds of a run, unless the run started for the owner's words: such a run has
//! every round it needs while the work is paused, but the round after one that failed and paused the work, which still
//! waits for the work to be let on.
//!
//! The walk says which cell runs and which run goes on; this says what going on is.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::flow::{self, BlockId};
use crate::records::{HaltId, Hindrance, Retry, Seq, Write};

/// What a run has done so far: its rounds, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Log {
    pub rounds: Vec<Round>,
    /// How many of the rounds had ended when the owner last let the run go on at a limit; none at first. The counts
    /// that have a limit start anew from there.
    pub let_go: usize,
    /// How many of the rounds had ended when the owner last let the work on after a pause; none at first. The failures
    /// counted in a row start anew from there.
    pub let_on: usize,
    /// Whether the run's cell is one of the engine's own, which an act carries out: the flow says so. Its rounds spend
    /// nothing, so that the limit on rounds that failed for a cause outside every work, which keeps a round from
    /// writing its message into a session again and again, does not count them.
    pub engine_cell: bool,
}

/// How many failures in passing in a row are tried again, and as many for a cause outside every work: the next one
/// pauses the work, running again not having helped.
pub const PASSING: u32 = 8;

/// How long the engine waits after the first failure in passing in a row before the round is tried again, in
/// milliseconds; each later one in the row waits twice as long as the one before, up to [`LONGEST_WAIT`].
pub const FIRST_WAIT: u64 = 10_000;

/// The longest the engine waits before a round that failed in passing is tried again, in milliseconds.
pub const LONGEST_WAIT: u64 = 300_000;

/// How long the engine waits after the round that failed in passing, the `failed`th in a row, before it is tried
/// again, in milliseconds.
pub fn wait(failed: u32) -> u64 {
    let doublings = failed.saturating_sub(1).min(16);
    FIRST_WAIT.saturating_mul(1 << doublings).min(LONGEST_WAIT)
}

/// How long the engine waits before a call the host could not carry out for now, the `held`th time in a row, is asked
/// for again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldWait {
    /// At least this long from the moment the host said so, in milliseconds.
    pub ms: u64,
    /// And not before this time, in milliseconds since 1970, where the host said when its limit resets.
    pub not_before: Option<u64>,
}

/// One second more than the host says, so that a request asked for at the very time it names is not refused again.
const SLACK: u64 = 1_000;

/// The wait before a call is asked for again, as the host's retry and the number of times the call was held in a row
/// give it: the longer of what the host said and the wait of a round that failed in passing ([`wait`]), and, where the
/// host named a time, not before it.
pub fn held_wait(held: u32, retry: Option<Retry>) -> HeldWait {
    let backoff = wait(held);
    match retry {
        None => HeldWait {
            ms: backoff,
            not_before: None,
        },
        Some(Retry::In(seconds)) => HeldWait {
            ms: backoff.max(seconds.saturating_mul(1000).saturating_add(SLACK)),
            not_before: None,
        },
        Some(Retry::At(seconds)) => HeldWait {
            ms: backoff,
            not_before: Some(seconds.saturating_mul(1000).saturating_add(SLACK)),
        },
    }
}

/// Why a round failed, as whatever carried it out told it apart. Each kind is handled its own way (the module's
/// documentation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// In passing, the round's own: the command line crashed after it reached the service, the service's answer to
    /// it was cut off, or the model gave what could not be taken. The round is tried again after a wait.
    Passing,
    /// What the agent returned could not be read: the command line gave up on it, or it is not of the form of a
    /// return. It is sent back. Kept before it was named so as `unread`.
    #[serde(alias = "unread")]
    Unreadable,
    /// The service's safety check flagged the round, stopping it or refusing its message. The work is paused at once,
    /// for whoever lets it on to review: its line begins a new session as the round is recorded, since the message
    /// refused stays in the session that holds it, and the round is given again in the new one once the work goes on.
    Flagged,
    /// The run guard stopped the round, its context past what its cell's history explained. Nothing stops a round so any
    /// more: only records from before the guard was removed hold it. The round is tried again in a new session of its
    /// line, as it was then.
    Guarded,
    /// The account's usage limit was reached: no agent round of any work begins until it resets.
    UsageLimit,
    /// The agents' command line cannot run at all: no account is in use, the account's token cannot be given or was
    /// refused, or the program is missing or ended before it began, having reached nothing. No agent round of any work
    /// begins until it runs.
    CannotRun,
    /// The network cannot be reached: no agent round of any work begins until it can be. A round of an engine cell
    /// that met it is waited out and counts toward no pause ([`Log::engine_cell`]).
    Offline,
    /// The agents' service did not serve the round: it failed, was overloaded, throttled the account's requests or did
    /// not answer in time. No agent round of any work begins until it serves again.
    Unavailable,
    /// The prompt is too long for the model: running it again cannot help, and the work is paused.
    PromptTooLong,
    /// The service has no model of the name the round's level gives: no round on it can run until the installation
    /// names another, so the work is paused, and so is every other work that runs a round on that model.
    NoModel,
    /// The host only kept the engine's act from running for now: its limit on requests, a fault of its own, no machine
    /// taking the run, or a fault of the network it is reached over, which the act found its host to be reached despite.
    /// It passes by itself, which no work's doing mends: the round is tried again after a wait, until the time the host
    /// names where it does, and counts toward no pause. What kept it is the round's hindrance, beside the kind.
    Held,
    /// The owner or the overseer ended the round, its agent still at work, to have the run given it again. It is tried
    /// again and counts toward no pause, though what carried it out may have the work wait for the owner; who ended it
    /// and why is in the work's records.
    Ended,
    /// A cause no other kind holds: a request the service refused, an error the command line reported of no kind its
    /// fields or its words tell, a refusal of the engine's act by its host or what only a person mends there, or a
    /// round that could not be carried out at all. Running again meets it again, and the work is paused. Rounds that
    /// failed before kinds were told apart read so, since each paused its work.
    #[default]
    Other,
}

/// The provider's safety refusal, kept as an unclassified error by earlier releases.
pub const CODEX_SAFETY_REFUSAL: &str = "This content was flagged for possible cybersecurity risk.";

/// Whether a round that failed with this kind and these words was refused by the provider's safety check: the kind says
/// so, or the round is one an earlier release kept as an unclassified error carrying [`CODEX_SAFETY_REFUSAL`].
pub fn refused_for_safety(failure: Failure, why: &str) -> bool {
    failure == Failure::Flagged || (failure == Failure::Other && why.contains(CODEX_SAFETY_REFUSAL))
}

impl Failure {
    /// Whether the cause is outside every work and the same for all, so that it holds the agents' rounds of every work
    /// rather than one run.
    pub fn shared(self) -> bool {
        matches!(
            self,
            Failure::UsageLimit | Failure::CannotRun | Failure::Offline | Failure::Unavailable
        )
    }
}

/// Why the engine pauses the work as a round of its run fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pausing {
    /// Running the round again cannot help, by its kind.
    Failed(Failure),
    /// The round failed in passing this many times in a row, and running it again has not helped.
    Passing { failed: u32 },
    /// The round failed this many times in a row for a cause outside every work, each try begun once the engine found
    /// the outside well: what the rounds meet is not what the engine's check finds.
    Outside { failed: u32 },
}

/// A round of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Round {
    /// What came back at the end of the round; `None` while the round is under way.
    pub returned: Option<Return>,
    /// What the return was sent back for, as the round after it was told: none where no round after it began, or it
    /// was not sent back. The round after it is told only what is wrong, and the rest of what was returned stands
    /// ([`together`]).
    pub sent_back: Vec<Unmet>,
}

/// What came back at the end of a round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Return {
    /// The return was read: what of what ran the round it dealt with, in the order it named them, each datum by its
    /// block or, of a group, by the group's name ([`flow::stands_on`]); the blocks it writes,
    /// and how many calls it asks for; what was found wrong with it as it was read, which only its reading could see;
    /// and whether a question it asks the owner waits for the answer.
    Came {
        dealt_with: Vec<BlockId>,
        writes: Vec<Write>,
        calls: usize,
        /// What was found wrong with the return as it was read against its cell, in the order found: what it named
        /// that is none of its cell's, and what it wrote in a shape its cell does not take ([`Unmet::NotWatched`],
        /// [`Unmet::NotATool`], [`Unmet::UnchangedNotWritten`], and others of a block the reading could not hand in).
        found: Vec<Unmet>,
        /// A question the return asks the owner waits for the answer: the work stops at the cell, and the return is
        /// held to no block its cell must write.
        waits: bool,
        /// The questions it asks, asks anew or withdraws, in the order it wrote them.
        questions: Vec<Asking>,
        /// The blocks of the work's branch the carrier read new as the round ended, as what the round committed: the
        /// run writes each as it finishes, beside the blocks it writes itself, unless the round asks for calls or its
        /// cell still waits (see [`next`]).
        read: Vec<BlockId>,
        /// The blocks of the work's branch the carrier saw hold something new as the round ended, but did not read,
        /// because another cell that may change the work waits for the results of calls and what the branch holds is
        /// that cell's to hand in: the round dealt with what an act of the engine's after its cell wrote, and the branch
        /// holds new what that act reads. The run writes none of them; they answer the act only, since the waiting
        /// cell's run hands the branch in as its round ends, which runs the act. What is seen may be the waiting cell's
        /// own commit, which does not change that. None where the carrier looked at nothing.
        seen: Vec<BlockId>,
        /// The questions it says its cell waits for, by their names; none where it left them out.
        waits_for_questions: Option<Vec<String>>,
    },
    /// The round failed: nothing came back, for this kind of cause, said so.
    Failed {
        failure: Failure,
        why: String,
        /// What kept the host from running the engine's act for now, and when it may be asked again, where the failure
        /// is [`Failure::Held`]; none otherwise.
        hindrance: Option<Hindrance>,
        /// The waits the engine made as calls after it, before it is tried again: none until the engine makes one.
        waits: Vec<Made>,
    },
}

/// A question a return writes, by its name: asked or asked anew, or withdrawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asking {
    pub name: String,
    pub withdrawn: bool,
    /// Whether the question waits for the owner's answer.
    pub waits: bool,
}

/// A question of the work as a round of a cell is told of it: whether it is the cell's own, which the cell's agent
/// asked, and so may write anew or withdraw; whether an agent of a cell on the cell's line asked it, which lets the cell
/// withdraw it; whether it stands; and whether it stands with no answer to its latest version, an answer being still to
/// come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub own: bool,
    pub of_line: bool,
    pub stands: bool,
    pub unanswered: bool,
}

/// A halt made for a round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub halt: HaltId,
    /// Whether the call has its result.
    pub done: bool,
}

/// What the run's round was told, and how the blocks its cell may write stand now, as the walk reads them from the
/// records ([`crate::told`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// The current line's owner and agent inputs. Only the former calls for an answer.
    pub owner_messages: Option<BlockId>,
    pub agent_messages: Option<BlockId>,
    /// What ran the round: each block new to the cell as the run started, in the order the cell names them, then each
    /// block put in to the round since that was not among them. Its return may name as dealt with each datum or group
    /// the cell watches that stands for one of them ([`flow::ran`]).
    pub ran_by: Vec<BlockId>,
    /// Of what ran the round, each dialogue its cell holds as the maker in which a point of the other side was new as
    /// the run began, while the dialogue was open: the maker owes the next word in it (design document
    /// `data-and-context`, 41).
    pub points: Vec<BlockId>,
    /// Of what ran the round, each dialogue its cell judges in in which it was woken as the run began, by a version of
    /// the dialogue new to it, an answer, or by a change of what it judges: the judge owes its verdict in it, a fail
    /// with its points (design document `data-and-context`, 41).
    pub woken_to_judge: Vec<BlockId>,
    /// Of each block the cell may write, the version the round was told of and the latest.
    pub outputs: BTreeMap<BlockId, Standing>,
    /// Whether the round's cell still waits for the results of calls its runs asked for, or for the answer to a question
    /// as the run began, one it asked or one it named and the run keeps waiting for: the round was entered for the
    /// owner turning to the cell meanwhile, answers and goes on waiting, and so is held to no block its cell must write
    /// (design document `data-and-context`, 36).
    pub waits: bool,
    /// Whether it is the results of calls its cell still waits for, among what `waits` says.
    pub owes: bool,
    /// Whether the round was given the telling to hand in what it has now, for the owner turning to a cell before its
    /// own, after it began: it may hand in none of what its cell must write, and nothing as dealt with (design document
    /// `data-and-context`, 35). Whatever it does hand in is judged as any return is.
    pub hurried: bool,
    /// Each question of the work that stands with no answer to its latest version, by its name, as the round's cell
    /// stands to it; another a return names is looked up by its name as the return is checked ([`Requires::asked`]).
    pub questions: BTreeMap<String, Asked>,
    /// The names of the questions that stood with no answer as the run began: a return may still name one as waited for
    /// that was answered while its round ran.
    pub unanswered_as_began: BTreeSet<String>,
    /// Whether the work is held back, by the engine's pause, the item's hold or the running scope, the run began while
    /// it was ([`crate::began_while_held_back`]), and the owner's messages to the cell's line ran it: the round replies to them and changes nothing, and does what they ask once the work goes on
    /// (decision a-held-back-work-holds-an-answer-and-answers-messages).
    pub held_back_for_messages: bool,
}

impl Told {
    /// Whether messages to the cell's line, the owner's or other agents', are all that ran the round.
    pub fn by_messages(&self) -> bool {
        let message = |b: &BlockId| Some(b) == self.owner_messages.as_ref() || Some(b) == self.agent_messages.as_ref();
        !self.ran_by.is_empty() && self.ran_by.iter().all(message)
    }
}

/// A block a cell may write: the version its run's round was told of, and the latest, with its value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// The latest version the round was told of: the one the run started from, or one put in to it since.
    pub told: Option<Seq>,
    /// The block's latest version.
    pub latest: Option<Seq>,
    /// Whether the version the round was last told of has the meaning of the latest version: the round saw what a write
    /// of it would leave unchanged. Not so where the round was told of none.
    pub saw: bool,
    /// The latest version's value, where the block is a choice.
    pub value: Option<String>,
    /// The latest version holds nothing: no value, and its content is empty or only whitespace.
    pub empty: bool,
    /// A version written of it is an entry added to a record ([`crate::Flow::adds_entries`]): it replaces no version
    /// before it, and so writes over none the round was not told of.
    pub added: bool,
}

/// The rules of which blocks a cell's return holds, as the flow defines them: the check of a return reads them
/// ([`unmet`]), and each round of the cell is told them, so that what a round is told and what its return is held to
/// are one list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReturnRules {
    /// The blocks among those the cell may write that every return that asks for no call includes, but one whose cell
    /// then waits for the owner's answer to a question, asked with `waits` or named, one of a round whose cell still
    /// waits for the results of calls ([`Told::waits`]), one of a round told to hand in what it has
    /// ([`Told::hurried`]), and one that deals with the cell's own words alone, writes nothing but its answer in them
    /// and asks nothing ([`Requires::words`]).
    pub must_write: Vec<BlockId>,
    /// Of each choice the cell may write, by a value of it, the other blocks a return that writes it with that value
    /// may hold beside it, and no more of what its cell may write: no other block, and no question it asks or
    /// withdraws, but where these name the cell's questions (`with_nothing_but` of the choice's file).
    pub nothing_but: BTreeMap<BlockId, BTreeMap<String, Vec<BlockId>>>,
    /// Of each verdict the cell hands in as a judge, the value that does not pass and its dialogue
    /// ([`crate::Cell::verdicts`]).
    pub verdicts: BTreeMap<BlockId, crate::Verdict>,
}

impl ReturnRules {
    /// Whether the cell's returns are held to none of these rules.
    pub fn is_empty(&self) -> bool {
        self.must_write.is_empty() && self.nothing_but.is_empty() && self.verdicts.is_empty()
    }
}

/// What the flow requires of what a cell's run returns.
#[derive(Clone, Copy, Debug)]
pub struct Requires<'a> {
    /// The blocks the cell may write.
    pub outputs: &'a [BlockId],
    /// The groups of blocks the cell watches, by the group's name, with the group's blocks
    /// ([`crate::Cell::groups`]).
    pub groups: &'a BTreeMap<BlockId, Vec<BlockId>>,
    /// The rules of which blocks its return holds, as each round of the cell is told them.
    pub rules: &'a ReturnRules,
    /// The values of each block that is a choice.
    pub choices: &'a BTreeMap<BlockId, Vec<String>>,
    /// The cell's own questions, where it may ask: the block a return writes the questions it asks or withdraws in.
    pub questions: Option<&'a BlockId>,
    /// Of each dialogue the cell judges or doubts in, the blocks it judges ([`crate::Cell::judges`]). With
    /// `dialogues`, it says which blocks the cell writes in a dialogue.
    pub judges: &'a BTreeMap<BlockId, Vec<BlockId>>,
    /// How often what the run returns may be sent back.
    pub returns: u32,
    /// What the round was told, and how the blocks it may write stand.
    pub told: &'a Told,
    /// Of each block that runs the cell and that an act of the engine's after it writes, what runs that act again.
    pub answered_by: &'a BTreeMap<BlockId, Answer>,
    /// Of each dialogue the cell holds as the maker, the blocks the other side watches that it writes
    /// ([`crate::Cell::dialogues`]).
    pub dialogues: &'a BTreeMap<BlockId, Vec<BlockId>>,
    /// Which blocks the cell may write that would hold nothing with a return of it taken, and a version of which that
    /// holds something would let the work go on, where the work could not go on with the return taken
    /// ([`crate::walk::stuck_blocks`]); none where the cell is not an agent's. It is given the blocks the run would
    /// finish having dealt with and the blocks it would write.
    pub stuck: Option<Stuck<'a>>,
    /// Of a question a return writes, by its name, how the round's cell stands to it, where the round was not told of
    /// it as one that stands unanswered ([`Told::questions`]): read through the index kept of the records, one question
    /// at a time. None where no question is to be looked up, as where every question the return may name is told.
    pub asked: Option<AskedOf<'a>>,
}

/// How the round's cell stands to the question of a name ([`Asked`]): none where no question has the name.
#[derive(Clone, Copy)]
pub struct AskedOf<'a>(pub &'a AskedBy<'a>);

/// The function an [`AskedOf`] holds.
pub type AskedBy<'a> = dyn Fn(&str) -> Option<Asked> + 'a;

impl std::fmt::Debug for AskedOf<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AskedOf")
    }
}

/// What a return that would otherwise be taken leaves the work unable to do: the blocks of its cell that would let the
/// work go on, given what the run would finish dealing with and writing. A function of the flow and the records alone.
#[derive(Clone, Copy)]
pub struct Stuck<'a>(pub &'a StuckBy<'a>);

/// The function a [`Stuck`] holds: given what a run would finish having dealt with and the blocks it would write, the
/// blocks of its cell that would let the work go on.
pub type StuckBy<'a> = dyn Fn(&[BlockId], &[Write], &[Asking]) -> Vec<BlockId> + 'a;

impl std::fmt::Debug for Stuck<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stuck")
    }
}

/// What a run does next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The run has its first round.
    Begin,
    /// A round of the run is under way: nothing is decided until it ends.
    UnderWay,
    /// The run would have its next round, and the pause of its work holds that round back until the work is let on.
    Held,
    /// The run rests at these halts, which have no result yet.
    Rest { halts: Vec<HaltId> },
    /// The last round failed in passing, or was kept from running by the host for now, the `failed`th time in a row of
    /// its kind: the engine waits this long from its end, in milliseconds, and where the host named a time, not before
    /// it (milliseconds since 1970), as a call of the run that it makes itself, before the round is tried again.
    Wait {
        failed: u32,
        ms: u64,
        not_before: Option<u64>,
    },
    /// The last round failed: the run has its next round, which is given what the failed round was given.
    Retry,
    /// What came back does not meet what the flow requires: it is sent back, the next round being given why.
    SendBack { unmet: Vec<Unmet> },
    /// What came back meets everything the flow requires: the calls it asks for are made, and the run finishes,
    /// having dealt with these blocks, each once, of what ran its round, and writing these blocks.
    Finish {
        dealt_with: Vec<BlockId>,
        writes: Vec<Write>,
    },
    /// The run has reached a limit: the owner lets it go on, the count starting anew, or cancels the work.
    AtLimit(Limit),
}

/// A limit a run has reached.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limit {
    /// This many returns were sent back, and what the last round returned does not meet what the flow requires
    /// either.
    Returns { sent_back: u32 },
    /// This many calls were made, and with those the last round asks for the run would have made more than it may. A
    /// run reached it before a return that asks ended its run; the walk now bounds how often a cell is entered again
    /// for the results of what it asked for.
    Calls { made: u32 },
}

/// Why what came back does not meet what the flow requires.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unmet {
    /// The round asked for calls, and for none: it neither asked for anything nor handed anything in. Returns of the
    /// form before a return said what it dealt with were sent back so.
    AsksNothing,
    /// The block is not one the cell may write.
    NotAnOutput { block: BlockId },
    /// The block was written before in the same return.
    WrittenTwice { block: BlockId },
    /// The block is a choice, and was written with no value.
    NoValue { block: BlockId },
    /// The block is a choice, and this is not one of its values.
    NotAValue { block: BlockId, value: String },
    /// The block is no choice, and was written with a value.
    NotAChoice { block: BlockId },
    /// The block is one the cell must hand in each time, and was not handed in.
    NotHandedIn { block: BlockId },
    /// The return writes the choice, `block`, with `value`, with which a return holds no other block its cell may
    /// write but those the choice's file names (`with_nothing_but`), and it holds these besides, in the order it writes
    /// them, and the cell's questions last where it asks or withdraws one.
    NothingBut {
        block: BlockId,
        value: String,
        besides: Vec<BlockId>,
    },
    /// What came back could not be read as a return, for this reason, as whatever carried the round out says.
    Unreadable { why: String },
    /// The return named the block, or the group of this name, as dealt with, and it did not run the round. Returns are
    /// no longer sent back for it: it changes nothing, and is left out of what they deal with ([`standing_names`]). Kept
    /// to read the reasons of rounds sent back before.
    NotRunBy { block: BlockId },
    /// The return named the block, or the group of this name, as dealt with twice. Returns are no longer sent back for
    /// it, as for [`Unmet::NotRunBy`].
    DealtWithTwice { block: BlockId },
    /// Something ran the round, and the return deals with none of it, asks for no call, leaves its cell waiting for no
    /// answer of the owner's and writes a version that gives its block a meaning: what it wrote would reach the cells
    /// after it while the cell is entered again at once for the same. A return that writes nothing new is taken: what
    /// ran the round stays new, and the limit of leaves holds a cell that leaves it three times.
    DealtWithNothing,
    /// The block got this version from another writer after the round was told of the one it writes over: the return
    /// would write over what the round never saw. The next round is told of the version. An entry added to a record
    /// writes over nothing.
    WrittenOver { block: BlockId, version: Seq },
    /// The block is a choice, written as changing nothing in meaning with another value than the one it has: a choice
    /// changes its meaning when its value does (decision `meaning-told-by-the-writer`).
    ChoiceChanged { block: BlockId },
    /// The block is one the cell writes in a dialogue, as the maker or as the one that judges or doubts, and the return
    /// names it as written with its meaning unchanged: what is written in a dialogue is meant for the other side, and
    /// is always new to it.
    UnchangedDialogue { block: BlockId },
    /// The block has no version before the one the return writes, and the return names it as written with its meaning
    /// unchanged: there is nothing for it to leave unchanged.
    UnchangedFirst { block: BlockId },
    /// The return asks for calls and also does the cell's work, dealing with something or writing a block, or is of
    /// both kinds whatever each holds: a return that asks for calls asks for nothing else, and deals with nothing
    /// (design document `data-and-context`, 30).
    AsksAndWorks,
    /// The round was run by a point of the other side in a dialogue the cell holds as the maker, and the return names
    /// the dialogue as dealt with and writes no version of it, none of `watched`, what the other side watches, and no
    /// question the work waits for: the next word stays owed (design document `data-and-context`, 41, 42).
    WordOwed { name: BlockId, watched: Vec<BlockId> },
    /// The same where the other side watches nothing the cell's round can change, so that only an answer in the
    /// dialogue or a question the work waits for meets it, as the adversarial testing's `testing` is met.
    WordOwedAlone { name: BlockId },
    /// The return hands in the verdict, `block`, with the value that does not pass, `value`, and no version of its
    /// dialogue, `name`: a judge's fail brings the points that still stand (design document `data-and-context`, 41,
    /// 42).
    NoPoint {
        block: BlockId,
        value: String,
        name: BlockId,
    },
    /// The return names as dealt with a name that is none of what its cell is given, as it wrote it. Kept under its
    /// earlier name too, in the reasons of rounds sent back before.
    #[serde(alias = "NotATrigger")]
    NotWatched { name: String },
    /// The return asks for a tool its cell may not ask for, as it wrote it.
    NotATool { name: String },
    /// The return asks the tool of this name `count` times, more than the `most` its file lets one return ask it
    /// (`requests`), so that what a round is given of the results of one return stays bounded.
    TooManyRequests { name: String, count: usize, most: usize },
    /// The return writes the block in `lines` lines, more than the `most` its file lets a version hold (`most_lines`):
    /// what is read again and again does not grow with the work.
    TooManyLines { block: BlockId, lines: usize, most: usize },
    /// The return names a block as written with its meaning unchanged, and that is none of the blocks its cell writes.
    /// (Named, and a block of the cell's, it changes nothing when it is not written: no return is sent back for it.)
    UnchangedNotWritten { block: BlockId },
    /// The return says its cell waits for a question of this name, and none of the work stands under it.
    NoSuchWait { name: String },
    /// The return says its cell waits for a question and leaves nothing that ran the round new to the cell: no answer
    /// would run it again.
    NothingLeftToWait,
    /// The return writes a question of this name that is not its cell's own, another cell's or one the engine asks,
    /// whether or not it has asked it yet; but for the withdrawal of one a cell of its line asked.
    QuestionTaken { name: String },
    /// The return withdraws a question of this name that is none that stands.
    NoSuchQuestion { name: String },
    /// The return withdraws a question of its line's that stands and that the owner has answered at its latest version:
    /// what the owner settled by answering is not for the cell to take back.
    QuestionAnswered { name: String },
    /// The return writes a question of this name twice.
    QuestionTwice { name: String },
    /// The question of this name recommends none of its options, or has none.
    NotAnOption { name: String },
    /// The return asks a question, of this name, of a cell that no answer runs: the answer could not reach it. Returns
    /// read before a cell could ask only where it writes the work's questions were sent back so; a question of a cell
    /// that does not write them is now a block that is not among its outputs.
    NotAnswerable { name: String },
    /// The return named the owner's words as dealt with, as its cell's own words of this name, and wrote no answer in
    /// them, or wrote one there without naming the owner's messages its run was given. Nothing finds it any more, a
    /// line answering the owner with `conversation` ([`Unmet::NotReplied`]): it stays so that a return kept as sent
    /// back for it is read as it was.
    NotAnswered { name: String },
    /// The return names the owner's messages to its line as dealt with, as `block`, a datum or a group of the cell's
    /// watches that holds them, and the message given to its run with this reference, item/message, has no reply of the
    /// line's to the owner whose run had been given it before the reply was sent (design document `data-and-context`,
    /// 35). A later return names it again only where the line has replied.
    NotReplied { block: BlockId, reference: String },
    /// The work's branch, as the round left it, changes the file of this path, which the project protects, and neither
    /// the return nor the engine's question that stands of the file as it is says why: as the engine found it, looking
    /// at the branch as the round ended.
    Unexplained { path: String },
    /// The work's branch, as the round left it, changes the file of this path, which the project protects, as it was
    /// when the change was turned down, and the return gives no new reason for it: found by the engine as the round of
    /// the cell the answer runs ended.
    Refused { path: String },
    /// The work's branch, as the round left it, changes the file of this path, which holds the project's expected
    /// values, and neither the return nor an earlier return of the work says why, for the file's change as it is: as
    /// the engine found it, looking at the branch as the round ended.
    UnexplainedExpected { path: String },
    /// The run's rounds changed the file of this path on the work's branch, as the work's own change, and it is none
    /// of the project's tests, which are all the cell's line changes: as the engine found it, looking at the branch as
    /// the round ended.
    NotATest {
        path: String,
        /// The commit or tree whose content of the file clears it, none where the file has none in it: the send-back
        /// names it. Reasons kept before it was kept have none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
        /// The commit that holds the run's version of the file, where the engine put the file back.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agents: Option<String>,
    },
    /// The work's branch, as the round left it, holds this commit, not on main, whose author or committer is not the
    /// installation's identity, `identity`, as git writes each (`Name <email>`): as the engine found it, looking at the
    /// branch as the round ended (decision every-commit-is-by-the-installations-identity).
    NotByIdentity {
        commit: String,
        author: String,
        committer: String,
        identity: String,
    },
    /// The round of a line that may change the work ended, and the worktree holds these changes that are not committed,
    /// files git neither tracks nor ignores among them, as `git status` lists them: as the engine found it, looking at
    /// the worktree as the round ended.
    Uncommitted { changes: String },
    /// The round ended so, and a merge is under way in the worktree, begun and not committed, with these changes: as the
    /// engine found it, looking at the worktree as the round ended.
    Merging { changes: String },
    /// The return wrote the change while the question of this name, marked as one whose answer goes into the design
    /// tree, had the owner's answer to its latest version, and the work's change against main changed nothing in the
    /// tree. Nothing finds it any more, the tree having no gate: it stays so that a return kept as sent back for it is
    /// read as it was, and the one after it as what completes it.
    ///
    /// `blocks` are the blocks of the return that this says are wrong. A reason kept before they were named has none.
    TreeUnchanged {
        name: String,
        #[serde(default)]
        blocks: Vec<BlockId>,
    },
    /// The return writes a block whose lines name entries of the design tree (`names_tree_entries` of its file), and
    /// this line of it is not written as the tree's format (`agents/tree.toml`) refers to an entry, or names one that
    /// the tree at the head of the work's branch does not hold: as the engine found it, looking at the branch as the
    /// round ended.
    ///
    /// `block` is the block the line is of, whose write is wrong. A reason kept before it was named has none.
    NotAnEntry {
        #[serde(default)]
        block: Option<BlockId>,
        line: String,
    },
    /// The round of a line that may change the work ended, the work's change against main changes the design tree, and the files of the tree on the branch, as the round left it, have these faults in
    /// their forms, each as a line worded by the flow: as the engine found it, looking at the branch as the round ended.
    TreeForm { lines: Vec<String> },
    /// The return deals with what an act of the engine's after its cell wrote, the block, and leaves new nothing that
    /// runs that act, neither by what it hands in, what it committed of the work's branch, what the carrier saw the
    /// branch hold new (`seen` of [`Return::Came`]), nor by a question that stands for the owner's answer, and nothing
    /// that runs it is new to it already ([`Answer`]): the act reads no words, and would never run again.
    ///
    /// `runs` are the blocks the act reads, which none of the return's writes or of what the branch holds makes new. A
    /// reason kept before they were named has none.
    Unanswered {
        block: BlockId,
        #[serde(default)]
        runs: Vec<BlockId>,
    },
    /// The return meets everything else the flow requires, and with it taken the work could not go on: nothing would
    /// run to give what a cell after the work's place needs, as the walk reads the records with the return taken
    /// ([`crate::walk::stuck_blocks`]). These blocks, which the cell may write, would hold nothing with the return taken:
    /// a version of any one of them that holds something would let the work go on, or, where none alone would, all of
    /// them are needed together.
    WouldStall { blocks: Vec<BlockId> },
    /// The work is held back, the owner's messages to the cell's line ran the round
    /// ([`Told::held_back_for_messages`]), and the return writes these blocks, each a version that gives its block a
    /// meaning: such a round replies and changes nothing.
    ChangedWhileHeldBack { blocks: Vec<BlockId> },
    /// The return names as dealt with, as `block`, a block of waits the flow says it verifies the dispositions of
    /// (`verifies_dispositions`), or a group of the cell's watches that holds it, and the wait of the entry given to the run with this reference still stands, with no
    /// act among the calls made since the cell last dealt with the block that cleared it or explained why only the owner can: as the engine found it, looking
    /// at the waits as the round ended. A later return is not held to the block's dealing with: it names it again
    /// only where it deals with it, and is looked at again. The wait is one that may be left to the owner, saying why;
    /// [`Unmet::WaitAnswerable`] is the same for a wait that may not.
    WaitStands { block: BlockId, reference: String },
    /// As [`Unmet::WaitStands`], where the wait is one the project's architect may answer itself: no remark or talk
    /// explains it, so that of the calls made since the cell last dealt with the block only an act that clears it
    /// counts.
    WaitAnswerable { block: BlockId, reference: String },
    /// The architect named the input but still owes the owner an answer on this item.
    OwnerMessage { block: BlockId, reference: String },
}

/// What a thing wrong with a return records, as a value of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recorded {
    /// A name, a path, a value or a text, as the return or the engine's look at the branch gave it.
    Text(String),
    /// The version of the block written at this place, which the work's records number among the block's versions.
    Version { block: BlockId, at: Seq },
}

impl Unmet {
    /// The key the words of this thing wrong have in `[faults]` of `agents/return/sent_back.toml`: the one place a
    /// variant is given its key, by which a round is told it and the owner's page names it.
    pub fn key(&self) -> &'static str {
        match self {
            Unmet::AsksNothing => "asks_nothing",
            Unmet::NotAnOutput { .. } => "not_an_output",
            Unmet::WrittenTwice { .. } => "written_twice",
            Unmet::NoValue { .. } => "no_value",
            Unmet::NotAValue { .. } => "not_a_value",
            Unmet::NotAChoice { .. } => "not_a_choice",
            Unmet::NotHandedIn { .. } => "not_handed_in",
            Unmet::NothingBut { .. } => "nothing_but",
            Unmet::Unreadable { .. } => "unreadable",
            Unmet::NotRunBy { .. } => "not_run_by",
            Unmet::DealtWithTwice { .. } => "dealt_with_twice",
            Unmet::DealtWithNothing => "dealt_with_nothing",
            Unmet::WrittenOver { .. } => "written_over",
            Unmet::ChoiceChanged { .. } => "choice_changed",
            Unmet::UnchangedDialogue { .. } => "unchanged_dialogue",
            Unmet::UnchangedFirst { .. } => "unchanged_first",
            Unmet::AsksAndWorks => "asks_and_works",
            Unmet::WordOwedAlone { .. } => "word_owed_alone",
            Unmet::WordOwed { .. } => "word_owed",
            Unmet::NoPoint { .. } => "no_point",
            Unmet::NotWatched { .. } => "not_watched",
            Unmet::NotATool { .. } => "not_a_tool",
            Unmet::TooManyRequests { .. } => "too_many_requests",
            Unmet::TooManyLines { .. } => "too_many_lines",
            Unmet::UnchangedNotWritten { .. } => "unchanged_not_written",
            Unmet::NoSuchWait { .. } => "no_such_wait",
            Unmet::NothingLeftToWait => "nothing_left_to_wait",
            Unmet::QuestionTaken { .. } => "question_taken",
            Unmet::NoSuchQuestion { .. } => "no_such_question",
            Unmet::QuestionAnswered { .. } => "question_answered",
            Unmet::QuestionTwice { .. } => "question_twice",
            Unmet::NotAnOption { .. } => "not_an_option",
            Unmet::NotAnswerable { .. } => "not_answerable",
            Unmet::NotAnswered { .. } => "not_answered",
            Unmet::NotReplied { .. } => "not_replied",
            Unmet::Unexplained { .. } => "unexplained",
            Unmet::Refused { .. } => "refused",
            Unmet::UnexplainedExpected { .. } => "unexplained_expected",
            Unmet::NotATest { agents: Some(_), .. } => "not_a_test_restored",
            Unmet::NotATest { from: None, .. } => "not_a_test",
            Unmet::NotATest { from: Some(_), .. } => "not_a_test_from",
            Unmet::NotByIdentity { .. } => "not_by_identity",
            Unmet::Uncommitted { .. } => "uncommitted",
            Unmet::Merging { .. } => "merging",
            Unmet::TreeUnchanged { .. } => "tree_unchanged",
            Unmet::NotAnEntry { .. } => "not_an_entry",
            Unmet::TreeForm { .. } => "tree_form",
            Unmet::Unanswered { .. } => "unanswered",
            Unmet::WouldStall { .. } => "would_stall",
            Unmet::ChangedWhileHeldBack { .. } => "changed_while_held_back",
            Unmet::WaitStands { .. } => "wait_stands",
            Unmet::WaitAnswerable { .. } => "wait_answerable",
            Unmet::OwnerMessage { .. } => "owner_message",
        }
    }

    /// What the thing wrong records, each value under the name of the field that holds it, in the order the variant
    /// holds them: a list is one pair for each of its elements. A name here is the record's, which the words of the
    /// file may take another for, as `{name}` of `not_run_by` is the datum or group the cell watches.
    pub fn values(&self) -> Vec<(&'static str, Recorded)> {
        let text = |name: &'static str, value: &str| (name, Recorded::Text(value.to_string()));
        let block = |block: &BlockId| ("block", Recorded::Text(block.to_string()));
        match self {
            Unmet::AsksNothing | Unmet::DealtWithNothing | Unmet::AsksAndWorks | Unmet::NothingLeftToWait => vec![],
            Unmet::NotAnOutput { block: b }
            | Unmet::WrittenTwice { block: b }
            | Unmet::NoValue { block: b }
            | Unmet::NotAChoice { block: b }
            | Unmet::NotHandedIn { block: b }
            | Unmet::NotRunBy { block: b }
            | Unmet::DealtWithTwice { block: b }
            | Unmet::ChoiceChanged { block: b }
            | Unmet::UnchangedDialogue { block: b }
            | Unmet::UnchangedFirst { block: b }
            | Unmet::UnchangedNotWritten { block: b } => vec![block(b)],
            Unmet::Unanswered { block: b, runs } => {
                let mut values = vec![block(b)];
                values.extend(runs.iter().map(|b| ("runs", Recorded::Text(b.to_string()))));
                values
            }
            Unmet::NotAValue { block: b, value } => vec![block(b), text("value", value)],
            Unmet::NothingBut {
                block: b,
                value,
                besides,
            } => {
                let mut values = vec![block(b), text("value", value)];
                values.extend(besides.iter().map(|b| ("besides", Recorded::Text(b.to_string()))));
                values
            }
            Unmet::Unreadable { why } => vec![text("why", why)],
            Unmet::WrittenOver { block: b, version } => vec![
                block(b),
                (
                    "version",
                    Recorded::Version {
                        block: b.clone(),
                        at: *version,
                    },
                ),
            ],
            Unmet::WordOwed { name, watched } => {
                let mut values = vec![("name", Recorded::Text(name.to_string()))];
                values.extend(watched.iter().map(|b| ("watched", Recorded::Text(b.to_string()))));
                values
            }
            Unmet::WordOwedAlone { name } => vec![("name", Recorded::Text(name.to_string()))],
            Unmet::NoPoint { block: b, value, name } => {
                vec![
                    block(b),
                    text("value", value),
                    ("name", Recorded::Text(name.to_string())),
                ]
            }
            Unmet::NotWatched { name }
            | Unmet::NotATool { name }
            | Unmet::NoSuchWait { name }
            | Unmet::QuestionTaken { name }
            | Unmet::NoSuchQuestion { name }
            | Unmet::QuestionAnswered { name }
            | Unmet::QuestionTwice { name }
            | Unmet::NotAnOption { name }
            | Unmet::NotAnswerable { name }
            | Unmet::NotAnswered { name }
            | Unmet::TreeUnchanged { name, .. } => vec![text("name", name)],
            Unmet::Unexplained { path } | Unmet::Refused { path } | Unmet::UnexplainedExpected { path } => {
                vec![text("path", path)]
            }
            Unmet::NotATest { path, from, agents } => {
                let mut values = vec![text("path", path)];
                values.extend(from.as_ref().map(|from| text("from", from)));
                values.extend(agents.as_ref().map(|agents| text("agents", agents)));
                values
            }
            Unmet::NotByIdentity {
                commit,
                author,
                committer,
                identity,
            } => vec![
                text("commit", commit),
                text("author", author),
                text("committer", committer),
                text("identity", identity),
            ],
            Unmet::Uncommitted { changes } | Unmet::Merging { changes } => vec![text("changes", changes)],
            Unmet::NotAnEntry { line, .. } => vec![text("line", line)],
            Unmet::TreeForm { lines } => lines.iter().map(|line| text("faults", line)).collect(),
            Unmet::WouldStall { blocks } | Unmet::ChangedWhileHeldBack { blocks } => {
                blocks.iter().map(|b| text("blocks", b.as_str())).collect()
            }
            Unmet::WaitStands { block: b, reference }
            | Unmet::WaitAnswerable { block: b, reference }
            | Unmet::NotReplied { block: b, reference }
            | Unmet::OwnerMessage { block: b, reference } => {
                vec![block(b), text("reference", reference)]
            }
            Unmet::TooManyRequests { name, count, most } => vec![
                text("name", name),
                text("count", &count.to_string()),
                text("most", &most.to_string()),
            ],
            Unmet::TooManyLines { block: b, lines, most } => vec![
                block(b),
                text("lines", &lines.to_string()),
                text("most", &most.to_string()),
            ],
        }
    }
}

/// What runs an act of the engine's again, of a block it wrote that runs a cell before it: the blocks that run the
/// act; whether the block of the questions' standing is among them, so that a question that stands unanswered runs it
/// once it is answered; and whether one of them has a version new to the act already, as the return is taken, which
/// runs it again whatever the return leaves. A return that deals with the block is held to leaving one of them new.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub runs: Vec<BlockId>,
    pub question: bool,
    pub new: bool,
}

/// What a pause of the run's work holds back of its rounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Nothing: the work is not paused, or it is and the run started for the owner's words, and no failure of it
    /// paused the work since its last round ended.
    Nothing,
    /// Only the round after one that failed: the work is paused, the run started for the owner's words, and its
    /// last round's failure paused the work.
    Retry,
    /// Every round: the work is paused, and the run did not start for the owner's words.
    Rounds,
}

/// The names a return gives as dealt with that ran the round, each once and in its order: a datum or group the cell
/// watches that stands for a block that ran the round ([`flow::ran`]). What it names beside, as it was given to the cell
/// or was written again, changes nothing and is none of what a check reads.
fn standing_names(dealt_with: &[BlockId], requires: Requires) -> Vec<BlockId> {
    let mut names: Vec<BlockId> = Vec::new();
    for named in dealt_with {
        let ran = flow::ran(flow::stands_on(requires.groups, named), &requires.told.ran_by)
            .next()
            .is_some();
        if ran && !names.contains(named) {
            names.push(named.clone());
        }
    }
    names
}

/// What the returns of a run that came back come to taken together: the last return, and, before it, what the returns
/// sent back earlier said and the round after each was not told was wrong, each part by its name replaced by a later
/// return's of the same name. A return that asks for calls holds, of the blocks and the dealing with, only what stood
/// before it: what it wrote itself is none of what it asks for, though [`next`] reads it as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Together {
    pub dealt_with: Vec<BlockId>,
    pub writes: Vec<Write>,
    pub calls: usize,
    pub found: Vec<Unmet>,
    pub waits: bool,
    pub questions: Vec<Asking>,
    pub read: Vec<BlockId>,
    pub seen: Vec<BlockId>,
    pub waits_for_questions: Option<Vec<String>>,
}

impl Unmet {
    /// The blocks of what was returned that this says are wrong, and, besides them, the blocks whose write it says is
    /// wrong where no return completes what stands, as when the run ends in a call. A later return that completes
    /// the first rechecks the second ([`unmet`]); the call does not. Every kind is named, so that a new one must say
    /// which blocks it is about.
    fn blocks(&self) -> (Vec<&BlockId>, Vec<&BlockId>) {
        match self {
            Unmet::NotAnOutput { block }
            | Unmet::WrittenTwice { block }
            | Unmet::NoValue { block }
            | Unmet::NotAValue { block, .. }
            | Unmet::NotAChoice { block }
            | Unmet::WrittenOver { block, .. }
            | Unmet::ChoiceChanged { block }
            | Unmet::UnchangedDialogue { block }
            | Unmet::UnchangedFirst { block }
            | Unmet::NotAnEntry { block: Some(block), .. }
            | Unmet::TooManyLines { block, .. } => (vec![block], Vec::new()),
            Unmet::NothingBut { block, besides, .. } => (std::iter::once(block).chain(besides).collect(), Vec::new()),
            Unmet::NoPoint { block, .. } => (Vec::new(), vec![block]),
            Unmet::TreeUnchanged { blocks, .. } => (Vec::new(), blocks.iter().collect()),
            Unmet::ChangedWhileHeldBack { blocks } => (blocks.iter().collect(), Vec::new()),
            Unmet::AsksNothing
            | Unmet::NotHandedIn { .. }
            | Unmet::Unreadable { .. }
            | Unmet::NotRunBy { .. }
            | Unmet::DealtWithTwice { .. }
            | Unmet::DealtWithNothing
            | Unmet::AsksAndWorks
            | Unmet::WordOwed { .. }
            | Unmet::WordOwedAlone { .. }
            | Unmet::NotWatched { .. }
            | Unmet::NotATool { .. }
            | Unmet::TooManyRequests { .. }
            | Unmet::UnchangedNotWritten { .. }
            | Unmet::NoSuchWait { .. }
            | Unmet::NothingLeftToWait
            | Unmet::QuestionTaken { .. }
            | Unmet::NoSuchQuestion { .. }
            | Unmet::QuestionAnswered { .. }
            | Unmet::QuestionTwice { .. }
            | Unmet::NotAnOption { .. }
            | Unmet::NotAnswerable { .. }
            | Unmet::NotAnswered { .. }
            | Unmet::NotReplied { .. }
            | Unmet::Unexplained { .. }
            | Unmet::Refused { .. }
            | Unmet::UnexplainedExpected { .. }
            | Unmet::NotATest { .. }
            | Unmet::NotByIdentity { .. }
            | Unmet::Uncommitted { .. }
            | Unmet::Merging { .. }
            | Unmet::NotAnEntry { block: None, .. }
            | Unmet::TreeForm { .. }
            | Unmet::Unanswered { .. }
            | Unmet::WouldStall { .. }
            | Unmet::WaitStands { .. }
            | Unmet::OwnerMessage { .. }
            | Unmet::WaitAnswerable { .. } => (Vec::new(), Vec::new()),
        }
    }

    /// The question of what was returned that this says is wrong.
    fn wrong_question(&self) -> Option<&str> {
        match self {
            Unmet::QuestionTaken { name }
            | Unmet::NoSuchQuestion { name }
            | Unmet::QuestionAnswered { name }
            | Unmet::QuestionTwice { name }
            | Unmet::NotAnOption { name }
            | Unmet::NotAnswerable { name } => Some(name),
            _ => None,
        }
    }

    /// The name this says was wrongly named in `dealt_with`: a later return is not held to it, and names it again
    /// only where it deals with it.
    fn wrongly_dealt_with(&self) -> Option<&str> {
        match self {
            Unmet::NotAnswered { name } => Some(name),
            Unmet::WaitStands { block, .. }
            | Unmet::WaitAnswerable { block, .. }
            | Unmet::NotReplied { block, .. }
            | Unmet::OwnerMessage { block, .. } => Some(block.as_str()),
            _ => None,
        }
    }
}

impl Together {
    /// What of this the faults it was sent back for do not name: the blocks, questions and dealt-with names they name
    /// are left out, and what it found as it was read is the return's own. With `unfit` the blocks whose write a later
    /// return would recheck are left out too ([`Unmet::blocks`]).
    fn without(mut self, faults: &[Unmet], asked_in: Option<&BlockId>, unfit: bool) -> Together {
        let dealt_with: Vec<&str> = faults.iter().filter_map(Unmet::wrongly_dealt_with).collect();
        self.dealt_with
            .retain(|d| !dealt_with.contains(&d.to_string().as_str()));
        // What leaves nothing to wait with is named anew. A wait sent back is taken as not written, which leaves one that
        // stood as it was: not as the empty list, which would end it.
        if faults.contains(&Unmet::NothingLeftToWait) {
            self.dealt_with = Vec::new();
            self.waits_for_questions = None;
        }
        let wrong = |n: &String| faults.contains(&Unmet::NoSuchWait { name: n.clone() });
        if let Some(names) = &mut self.waits_for_questions
            && names.iter().any(wrong)
        {
            names.retain(|n| !wrong(n));
            if names.is_empty() {
                self.waits_for_questions = None;
            }
        }
        let mut wrong: Vec<&BlockId> = Vec::new();
        for fault in faults {
            let (named, besides) = fault.blocks();
            wrong.extend(named);
            if unfit {
                wrong.extend(besides);
            }
        }
        self.writes.retain(|w| !wrong.contains(&&w.block));
        // A fault that says the return must hold none of the cell's questions, `asked_in`, makes each of them wrong.
        let all = asked_in.is_some_and(|block| wrong.contains(&block));
        let questions: Vec<&str> = faults.iter().filter_map(Unmet::wrong_question).collect();
        self.questions.retain(|q| !all && !questions.contains(&q.name.as_str()));
        self
    }

    /// This, carried, as a later return that asks for no call completes it: what the faults it was sent back for do
    /// not name.
    fn carried(self, faults: &[Unmet], asked_in: Option<&BlockId>) -> Together {
        self.without(faults, asked_in, false)
    }

    /// This, carried, into a return that asks for calls and so ends the run: what the faults it was sent back for do
    /// not name, and no write that a later return would have rechecked, since none comes.
    fn carried_into_calls(self, faults: &[Unmet], asked_in: Option<&BlockId>) -> Together {
        self.without(faults, asked_in, true)
    }

    /// This, carried, completed by a later return: a part of the later one replaces the one of its name.
    fn completed_by(mut self, later: Together) -> Together {
        for name in later.dealt_with {
            if !self.dealt_with.contains(&name) {
                self.dealt_with.push(name);
            }
        }
        self.writes.retain(|w| !later.writes.iter().any(|l| l.block == w.block));
        self.writes.extend(later.writes);
        self.questions
            .retain(|q| !later.questions.iter().any(|l| l.name == q.name));
        self.questions.extend(later.questions);
        self.waits_for_questions = later.waits_for_questions.or(self.waits_for_questions);
        self.waits = self.questions.iter().any(|q| q.waits && !q.withdrawn)
            || self.waits_for_questions.as_ref().is_some_and(|names| !names.is_empty())
            || later.waits;
        self.calls = later.calls;
        self.found = later.found;
        self.read = later.read;
        self.seen = later.seen;
        self
    }

    /// This, carried into a return that asks for calls: what stood stays, and the run deals with nothing. The writes and
    /// the dealing of the return itself are left out, as it asks for nothing else; where it had any it was sent back
    /// for that ([`Unmet::AsksAndWorks`]).
    fn asked_for_calls_by(mut self, later: Together) -> Together {
        self.dealt_with = Vec::new();
        self.questions
            .retain(|q| !later.questions.iter().any(|l| l.name == q.name));
        self.questions.extend(later.questions);
        self.waits_for_questions = later.waits_for_questions.or(self.waits_for_questions);
        self.waits = self.questions.iter().any(|q| q.waits && !q.withdrawn)
            || self.waits_for_questions.as_ref().is_some_and(|names| !names.is_empty())
            || later.waits;
        self.calls = later.calls;
        self.found = later.found;
        self.read = later.read;
        self.seen = later.seen;
        self
    }
}

/// What the returns of the rounds that came back come to taken together, with the faults the last of them was sent back
/// for; none where none came back. A round that failed leaves what came before it as it was. What stood of a return sent
/// back is carried into the next, whether that completes it or asks for calls; a return that asks for calls holds only
/// what stood before it, and the faults of the return before it are what leave a block out of it.
fn fold<'r>(rounds: &'r [Round], asked_in: Option<&BlockId>) -> Option<(Together, &'r [Unmet])> {
    let mut last: Option<(Together, &[Unmet])> = None;
    for round in rounds {
        let Some(Return::Came {
            dealt_with,
            writes,
            calls,
            found,
            waits,
            questions,
            read,
            seen,
            waits_for_questions,
        }) = &round.returned
        else {
            continue;
        };
        let now = Together {
            dealt_with: dealt_with.clone(),
            writes: writes.clone(),
            calls: *calls,
            found: found.clone(),
            waits: *waits,
            questions: questions.clone(),
            read: read.clone(),
            seen: seen.clone(),
            waits_for_questions: waits_for_questions.clone(),
        };
        let now = match (last.take(), now.calls) {
            (Some((before, faults)), 0) => before.carried(faults, asked_in).completed_by(now),
            (Some((before, faults)), _) => before.carried_into_calls(faults, asked_in).asked_for_calls_by(now),
            (None, 0) => now,
            (None, _) => Together::default().asked_for_calls_by(now),
        };
        last = Some((now, &round.sent_back));
    }
    last
}

/// What the returns of the rounds that came back come to taken together; none where none did. `asked_in` is the block
/// the cell's questions are written in, where it has one.
pub fn together(rounds: &[Round], asked_in: Option<&BlockId>) -> Option<Together> {
    fold(rounds, asked_in).map(|(taken, _)| taken)
}

/// What the next return of the run completes: what the returns that came back come to taken together, but for what the
/// faults the last of them was sent back for name; nothing where none came back.
pub fn carried(rounds: &[Round], asked_in: Option<&BlockId>) -> Together {
    match fold(rounds, asked_in) {
        Some((taken, faults)) => taken.carried(faults, asked_in),
        None => Together::default(),
    }
}

/// The blocks a return that is taken deals with: of each datum or group it names, in its order, the blocks it stands
/// for that ran the round, each once. A group is dealt with for each of its blocks that ran the round, and so each of
/// their versions the round was told of is consumed.
fn consumed(dealt_with: &[BlockId], requires: Requires) -> Vec<BlockId> {
    let mut blocks: Vec<BlockId> = Vec::new();
    for named in dealt_with {
        for block in flow::ran(flow::stands_on(requires.groups, named), &requires.told.ran_by) {
            if !blocks.contains(block) {
                blocks.push(block.clone());
            }
        }
    }
    blocks
}

/// What the run does next. Where the run would have a round that the pause of its work holds back, it is held.
pub fn next(log: &Log, requires: Requires, hold: Hold) -> Step {
    let Some(last) = log.rounds.last() else {
        return held(Step::Begin, hold);
    };
    let Some(returned) = &last.returned else {
        return Step::UnderWay;
    };
    // The rounds before the last, from where the owner last let the run go on: what has a limit is counted there.
    let before = log.rounds.len() - 1;
    let earlier = &log.rounds[log.let_go.min(before)..before];
    // Whether the owner let the run go on after the last round ended: what that round returned is then taken up
    // whatever the counts were.
    let let_on = log.let_go > before;
    let unmet = match returned {
        // What could not be read is sent back, as a return that is not of its form.
        Return::Failed {
            failure: Failure::Unreadable,
            why,
            ..
        } => vec![Unmet::Unreadable { why: why.clone() }],
        // In passing, the engine waits before the round is tried again; one let on since, or that paused the work,
        // waits no more.
        Return::Failed {
            failure: Failure::Passing,
            waits,
            ..
        } => {
            let failed = passing_in_a_row(log);
            if failed == 0 || failed > PASSING {
                return held(Step::Retry, hold);
            }
            if waits.is_empty() {
                return Step::Wait {
                    failed,
                    ms: wait(failed),
                    not_before: None,
                };
            }
            let open: Vec<HaltId> = waits.iter().filter(|c| !c.done).map(|c| c.halt).collect();
            if open.is_empty() {
                return held(Step::Retry, hold);
            }
            return Step::Rest { halts: open };
        }
        // Kept from running by the host for now, the engine waits as it does for a call so kept ([`held_wait`]); the
        // rounds so kept in a row set how long, and none pauses the work.
        Return::Failed {
            failure: Failure::Held,
            hindrance,
            waits,
            ..
        } => {
            let times = held_in_a_row(log);
            if times == 0 {
                return held(Step::Retry, hold);
            }
            if waits.is_empty() {
                let waiting = held_wait(times, hindrance.and_then(|hindrance| hindrance.retry));
                return Step::Wait {
                    failed: times,
                    ms: waiting.ms,
                    not_before: waiting.not_before,
                };
            }
            let open: Vec<HaltId> = waits.iter().filter(|c| !c.done).map(|c| c.halt).collect();
            if open.is_empty() {
                return held(Step::Retry, hold);
            }
            return Step::Rest { halts: open };
        }
        // Any other failure is no return sent back and makes no call: it counts against no limit. A round the run
        // guard stopped is tried in a new session of its line, which whatever carries it out begins; one whose cause
        // every work shares has its next round once agents' rounds may begin again; one that paused the work, once it
        // is let on.
        Return::Failed { .. } => return held(Step::Retry, hold),
        Return::Came {
            dealt_with: own_dealt_with,
            writes: own_writes,
            ..
        } => {
            // What the run has returned, taken together: the last round's return, with what the returns sent back
            // before it did not name as wrong.
            // default: no rounds begin the run, a round not returned is under way, `together` is none only where no
            // return came back, which the `Came` arm it is read in excludes, and `_ => Vec::new()` is a return with no
            // stuck block.
            let taken = together(&log.rounds, requires.questions).unwrap_or_default();
            // A return that asks for calls holds, in `taken`, only what stood before it. It is read as it was written, so
            // that what is wrong with what it wrote beside its calls is said at once (principle report-all-at-once): what
            // it wrote, and what stood but for the blocks it wrote again.
            let beside: Vec<Write>;
            let (read_dealt_with, read_writes) = if taken.calls == 0 {
                (&taken.dealt_with[..], &taken.writes[..])
            } else {
                beside = (taken.writes.iter())
                    .filter(|w| !own_writes.iter().any(|own| own.block == w.block))
                    .chain(own_writes)
                    .cloned()
                    .collect();
                (&own_dealt_with[..], &beside[..])
            };
            let came = Came {
                dealt_with: read_dealt_with,
                writes: read_writes,
                calls: taken.calls,
                found: &taken.found,
                // A question the return names as waited for stops the work at the cell as one that waits does.
                waits: taken.waits
                    || taken
                        .waits_for_questions
                        .as_ref()
                        .is_some_and(|names| !names.is_empty()),
                questions: &taken.questions,
                read: &taken.read,
                seen: &taken.seen,
                waits_for_questions: taken.waits_for_questions.as_deref(),
                // A return that asks for calls holds only what stood before it, so it is the return's own words that
                // say whether it asks for more.
                works: !(own_dealt_with.is_empty() && own_writes.is_empty()),
            };
            let unmet = unmet(&came, requires);
            if unmet.is_empty() {
                // What the round committed is the run's too, as the carrier read it of the branch, once the cell's work
                // is handed in: a return that asks for calls hands in none of it, and what it committed is read, with
                // what the run commits after, by the round that ends the cell's work. While a cell that may change the
                // work waits for the results of calls, the carrier reads none of the branch for any round, the waiting
                // cell's own round entered for the owner's words included, so there is nothing read to hand in; a round
                // entered while its cell waits for an answer holds nothing back (decision
                // a-version-read-at-a-rounds-end-is-that-rounds).
                let hands_in_the_commit = taken.calls == 0;
                let committed = (taken.read.iter())
                    .filter(|_| hands_in_the_commit)
                    .filter(|block| !taken.writes.iter().any(|w| &w.block == *block))
                    .map(|block| Write {
                        block: block.clone(),
                        meaning_unchanged: false,
                        value: None,
                        // What the carrier read of the branch, a commit, holds something.
                        empty: false,
                    });
                let dealt_with = consumed(&taken.dealt_with, requires);
                let writes: Vec<Write> = taken.writes.iter().cloned().chain(committed).collect();
                // With the return taken the work could not go on: a block its cell may write, which has no version
                // yet, would let it. Asked of a return that asks for no call and leaves its cell waiting for no answer,
                // since a call's result and the answer to a question waited for may run what nothing else would; a
                // question that does not wait runs nothing. A run entered by messages alone, or while its cell waited
                // for an answer, is asked too: its return may end that wait and leave the work nothing to go on. One
                // whose cell still waits for the results of calls, one told to hand in what it has, and one held back
                // to reply are not.
                let told = &requires.told;
                let asks =
                    came.calls == 0 && !came.waits && !told.owes && !told.hurried && !told.held_back_for_messages;
                let stuck = match requires.stuck {
                    Some(Stuck(stuck)) if asks => stuck(&dealt_with[..], &writes[..], came.questions),
                    _ => Vec::new(),
                };
                if stuck.is_empty() {
                    return Step::Finish { dealt_with, writes };
                }
                vec![Unmet::WouldStall { blocks: stuck }]
            } else {
                unmet
            }
        }
    };
    // Every return before this one that was read, or could not be, was sent back: the run would have finished
    // otherwise.
    let sent_back = earlier.iter().filter(|r| sent_back(r)).count() as u32;
    if !let_on && sent_back >= requires.returns {
        return Step::AtLimit(Limit::Returns { sent_back });
    }
    held(Step::SendBack { unmet }, hold)
}

/// The step, which begins a round, or its being held where the pause holds that round back.
fn held(step: Step, hold: Hold) -> Step {
    let holds = match hold {
        Hold::Nothing => false,
        Hold::Retry => step == Step::Retry,
        Hold::Rounds => true,
    };
    if holds { Step::Held } else { step }
}

/// Whether what the round returned was sent back: it is not the last round, and it was read or could not be. A round
/// that failed otherwise returned nothing to send back.
fn sent_back(round: &Round) -> bool {
    matches!(
        round.returned,
        Some(
            Return::Came { .. }
                | Return::Failed {
                    failure: Failure::Unreadable,
                    ..
                }
        )
    )
}

/// The failures the run's last rounds ended in, in a row, the last first: those since the owner last let the work on,
/// up to the last round that did not fail.
fn failures_in_a_row(log: &Log) -> impl Iterator<Item = Failure> + '_ {
    failures_of(&log.rounds, log.let_on)
}

/// The failures of these rounds, in a row from the last, counted from where the owner let the work on after `let_on`
/// of them had ended.
fn failures_of(rounds: &[Round], let_on: usize) -> impl Iterator<Item = Failure> + '_ {
    let since = let_on.min(rounds.len());
    (rounds[since..].iter().rev()).map_while(|round| match &round.returned {
        Some(Return::Failed { failure, .. }) => Some(*failure),
        _ => None,
    })
}

/// How many of the run's last rounds in a row failed in passing ([`failures_in_a_row`]).
fn passing_in_a_row(log: &Log) -> u32 {
    failures_in_a_row(log).filter(|f| *f == Failure::Passing).count() as u32
}

/// How many of the rounds of the run before its `number`th (the first being one) failed in passing, in a row from the
/// one before it and since the owner last let the work on, as the engine counts them to wait and to pause
/// ([`passing_in_a_row`]). The `number`th round itself is left out: while it is under way it has returned nothing, and
/// a row counted from it would be none.
pub fn passing_before(log: &Log, number: usize) -> u32 {
    let before = number.saturating_sub(1).min(log.rounds.len());
    failures_of(&log.rounds[..before], log.let_on)
        .filter(|f| *f == Failure::Passing)
        .count() as u32
}

/// How many of the run's last rounds in a row the host kept from running for now ([`failures_in_a_row`]). Such a round
/// is no failure of the work: it is in the row and breaks nothing, and counts toward no pause.
fn held_in_a_row(log: &Log) -> u32 {
    failures_in_a_row(log).filter(|f| *f == Failure::Held).count() as u32
}

/// How many of the run's last rounds in a row failed for a cause outside every work ([`failures_in_a_row`]). A round of
/// an engine cell that failed out of the host's reach is not counted: it spends nothing, and is waited out with its
/// cause said, so that a network that comes and goes for hours never pauses the work.
fn outside_in_a_row(log: &Log) -> u32 {
    failures_in_a_row(log)
        .filter(|f| f.shared() && !(log.engine_cell && *f == Failure::Offline))
        .count() as u32
}

/// Why the engine pauses the work as the run's last round fails, if it does: the failure is of a kind running again
/// cannot help, as a prompt too long for the model or a round the service's safety check flagged; or it is in passing,
/// or of a cause outside every work, and more of the run's last rounds in a row failed so than are tried again
/// ([`PASSING`]). A round the host only kept from running for now is no failure of the work and never pauses it. Any
/// other failure the run takes up itself ([`next`]). The failures in a row start anew where the owner let the work on.
///
/// A round of the run begins after one that failed for a cause outside every work only once the engine has found the
/// outside well, so that a row of them says the rounds meet what the engine's check does not find, as a limit of the
/// model the rounds run on alone; each wrote its message into its session, and the row is bounded as one in passing is.
/// A round of an engine cell writes none: where the network is out of the host's reach, it is waited out and never
/// pauses the work ([`Log::engine_cell`]).
pub fn pausing(log: &Log) -> Option<Pausing> {
    match failures_in_a_row(log).next()? {
        failure @ (Failure::PromptTooLong | Failure::NoModel | Failure::Other) => Some(Pausing::Failed(failure)),
        Failure::Passing => {
            let failed = passing_in_a_row(log);
            (failed > PASSING).then_some(Pausing::Passing { failed })
        }
        Failure::Flagged => Some(Pausing::Failed(Failure::Flagged)),
        Failure::UsageLimit | Failure::CannotRun | Failure::Offline | Failure::Unavailable => {
            let failed = outside_in_a_row(log);
            (failed > PASSING).then_some(Pausing::Outside { failed })
        }
        Failure::Held | Failure::Unreadable | Failure::Guarded | Failure::Ended => None,
    }
}

/// Each way in which what came back, taken together with what the returns sent back before it did not name as wrong
/// ([`together`]), does not meet what the flow requires, in one pass (principle `report-all-at-once`): first what was
/// found as it was read, in the order found; then whether it names the cell's own words as dealt with and writes no
/// answer in them, what it names that did not run the round being left out ([`standing_names`]); then one
/// for each write, in the order of the writes; then, of each choice it writes with a value that stands with nothing but
/// some blocks, what else it holds; then whether it asks for calls beside doing the cell's work; then whether it deals
/// with nothing while something ran its round, asks for no call and leaves its cell waiting for no answer of the
/// owner's; then each block the cell must hand in and did not, in the order the cell lists them, where the return asks
/// for no call, leaves its cell waiting for no answer, its cell waits for no result and it does more than answer the
/// owner in the cell's own words, but one found written in a shape it does not take; then each question it writes that
/// it may not, in the order it wrote them; then each block an act wrote that it deals with and leaves unanswered, in
/// the order it dealt with them.
fn unmet(came: &Came<'_>, requires: Requires) -> Vec<Unmet> {
    let Came {
        dealt_with,
        writes,
        calls,
        found,
        waits,
        questions,
        read,
        seen,
        waits_for_questions,
        works,
    } = *came;
    let told = requires.told;
    let mut unmet = found.to_vec();
    // What the return names as dealt with that ran the round, each once: a name that did not, or that is written again,
    // changes nothing and is left out of every check that follows.
    let named = standing_names(dealt_with, requires);
    let dealt_with: &[BlockId] = &named;
    let in_dialogue = |b: &BlockId| requires.dialogues.contains_key(b) || requires.judges.contains_key(b);
    let has_before = |b: &BlockId| told.outputs.get(b).is_some_and(|s| s.latest.is_some());
    for (i, write) in writes.iter().enumerate() {
        let block = || write.block.clone();
        if writes[..i].iter().any(|w| w.block == write.block) {
            unmet.push(Unmet::WrittenTwice { block: block() });
            continue;
        }
        if !requires.outputs.contains(&write.block) {
            unmet.push(Unmet::NotAnOutput { block: block() });
            continue;
        }
        match (requires.choices.get(&write.block), &write.value) {
            (Some(_), None) => unmet.push(Unmet::NoValue { block: block() }),
            (Some(values), Some(value)) if !values.contains(value) => unmet.push(Unmet::NotAValue {
                block: block(),
                value: value.clone(),
            }),
            (None, Some(_)) => unmet.push(Unmet::NotAChoice { block: block() }),
            _ => {}
        }
        let standing = told.outputs.get(&write.block);
        if let Some(Standing {
            told,
            latest: Some(latest),
            added: false,
            ..
        }) = standing
            && *told != Some(*latest)
        {
            unmet.push(Unmet::WrittenOver {
                block: block(),
                version: *latest,
            });
        }
        // A write named as having its meaning unchanged says so of the version before it: it cannot be, of what is
        // written in a dialogue, which is meant for the other side and always new to it, nor of a block with no version
        // before. Only where there is one is a choice's value compared with it.
        if write.meaning_unchanged {
            if in_dialogue(&write.block) {
                unmet.push(Unmet::UnchangedDialogue { block: block() });
            } else if !has_before(&write.block) {
                unmet.push(Unmet::UnchangedFirst { block: block() });
            } else if requires.choices.contains_key(&write.block)
                && standing.and_then(|s| s.value.as_ref()) != write.value.as_ref()
            {
                unmet.push(Unmet::ChoiceChanged { block: block() });
            }
        }
    }
    // A choice written with a value that stands with nothing but some blocks: the return holds no other block its cell
    // may write, and asks and withdraws no question, but what the choice's file names. A block the cell may not write is
    // said to be that alone.
    for (i, write) in writes.iter().enumerate() {
        let value = write.value.as_ref();
        let only = value.and_then(|v| requires.rules.nothing_but.get(&write.block)?.get(v));
        let (Some(value), Some(only)) = (value, only) else {
            continue;
        };
        if writes[..i].iter().any(|w| w.block == write.block) || !requires.outputs.contains(&write.block) {
            continue;
        }
        let mut besides: Vec<BlockId> = Vec::new();
        for other in writes.iter().map(|w| &w.block) {
            let held = *other != write.block && !only.contains(other) && requires.outputs.contains(other);
            if held && !besides.contains(other) {
                besides.push(other.clone());
            }
        }
        let asks = !questions.is_empty();
        if let Some(own) = requires.questions.filter(|q| asks && !only.contains(*q)) {
            besides.push(own.clone());
        }
        if !besides.is_empty() {
            unmet.push(Unmet::NothingBut {
                block: write.block.clone(),
                value: value.clone(),
                besides,
            });
        }
    }
    // A return of both kinds was found so as it was read, and is said so once.
    if calls > 0 && works && !found.contains(&Unmet::AsksAndWorks) {
        unmet.push(Unmet::AsksAndWorks);
    }
    // Whether a write gives its block a meaning, as the walk reads one: a version that changes nothing is new to no cell.
    // A mark that is sent back for stands for nothing: the write is read as the version it is.
    let changes = |w: &Write| {
        let standing = told.outputs.get(&w.block).filter(|s| s.latest.is_some());
        let over = standing.map(|s| s.value.as_deref());
        let saw = standing.is_none_or(|s| s.added || s.saw);
        let nothing =
            crate::meaning::says_nothing(w.empty, standing.map(|s| s.empty), standing.is_some_and(|s| s.added));
        let marked = w.meaning_unchanged && !in_dialogue(&w.block) && has_before(&w.block);
        crate::meaning::gives_meaning(w.value.as_deref(), over, !marked, saw, nothing)
    };
    // A wait for an answer stops the work at the cell, which may leave all that ran it for after the answer. A return
    // that writes nothing new is taken as it is: it leaves what ran the round new, and the cell is entered again for it
    // until the limit of leaves holds it.
    if calls == 0
        && dealt_with.is_empty()
        && !told.ran_by.is_empty()
        && !waits
        && !told.hurried
        && writes.iter().any(&changes)
    {
        unmet.push(Unmet::DealtWithNothing);
    }
    // A round the owner's messages alone ran while the work is held back replies to them and changes nothing: what it
    // writes that gives its block a meaning waits for the work to go on.
    let changed: Vec<BlockId> = (writes.iter())
        .filter(|&w| told.held_back_for_messages && changes(w))
        .map(|w| w.block.clone())
        .collect();
    if !changed.is_empty() {
        unmet.push(Unmet::ChangedWhileHeldBack { blocks: changed });
    }
    // The one woken in a dialogue owes the next word (design document `data-and-context`, 41, 42): a maker woken by a
    // point of the other side, an answer in the dialogue, a change of what the other side watches, the work's head
    // among it as the round committed it, or a question the work waits for; a judge woken by an answer or a change of
    // what it judges, a fail with its points. One woken by anything else owes nothing in the dialogue, but a judge's
    // fail that is new brings its points: one handed in as it stands changes nothing and is taken (22). A version that
    // changes nothing in meaning, as the walk reads it, is new to no cell (9): it answers nothing, changes nothing the
    // other side watches and brings no point. What is written in a dialogue is never named so, nor is a block's first
    // version, and the mark that is sent back for is not read as one. The round saw what it writes over where it was
    // told of the latest; one that did not is sent back for it, whatever it says.
    if calls == 0 && !told.waits {
        let said = || (writes.iter()).filter(|w| changes(w)).map(|w| &w.block);
        for (dialogue, watched) in requires.dialogues {
            let woken = told.points.contains(dialogue) && dealt_with.contains(dialogue);
            let answered = (said().chain(read)).any(|b| b == dialogue || watched.contains(b));
            if woken && !answered && !waits {
                unmet.push(if watched.is_empty() {
                    Unmet::WordOwedAlone { name: dialogue.clone() }
                } else {
                    Unmet::WordOwed {
                        name: dialogue.clone(),
                        watched: watched.clone(),
                    }
                });
            }
        }
        for write in writes {
            let Some(verdict) = requires.rules.verdicts.get(&write.block) else {
                continue;
            };
            let fails = write.value.as_deref() == Some(verdict.fails.as_str());
            // A fail that is new is a judgment the maker must be able to answer, whatever woke the judge.
            let owes = told.woken_to_judge.contains(&verdict.dialogue) || changes(write);
            if owes && fails && !said().any(|b| *b == verdict.dialogue) {
                unmet.push(Unmet::NoPoint {
                    block: write.block.clone(),
                    value: verdict.fails.clone(),
                    name: verdict.dialogue.clone(),
                });
            }
        }
    }
    // A block written in a shape it does not take was handed in, and is said to be wrong only for its shape.
    let misshapen = |block: &BlockId| {
        (found.iter()).any(|u| matches!(u, Unmet::NoValue { block: b } | Unmet::NotAChoice { block: b } if b == block))
    };
    if held_to_hand_in(came, requires) {
        for block in &requires.rules.must_write {
            if !writes.iter().any(|w| w.block == *block) && !misshapen(block) {
                unmet.push(Unmet::NotHandedIn { block: block.clone() });
            }
        }
    }
    // A wait names questions of the work that stand, one answered since the round began among them, and leaves the
    // cell something to be entered for once they are answered.
    let named = waits_for_questions.filter(|names| calls == 0 && !names.is_empty());
    if let Some(names) = named {
        for name in names {
            let asked = (told.questions.get(name).copied()).or_else(|| requires.asked.and_then(|of| (of.0)(name)));
            let here = questions.iter().any(|q| !q.withdrawn && q.name == *name);
            let to_wait_for = |a: Asked| a.stands && (a.unanswered || told.unanswered_as_began.contains(name));
            if !here && !asked.is_some_and(to_wait_for) {
                unmet.push(Unmet::NoSuchWait { name: name.clone() });
            }
        }
        let dealt = consumed(dealt_with, requires);
        if !told.waits && !told.hurried && told.ran_by.iter().all(|b| dealt.contains(b)) {
            unmet.push(Unmet::NothingLeftToWait);
        }
    }
    // A question is one cell's: its agent alone writes it anew, under a name no other question has. The cells of its line,
    // which share the session that asked it, withdraw it too.
    for (i, q) in questions.iter().enumerate() {
        let name = || q.name.clone();
        let taken = Unmet::QuestionTaken { name: name() };
        // A name the reading found taken is said so once, and nothing more of it.
        if found.contains(&taken) {
            continue;
        }
        // A question the round was not told of as unanswered is looked up by its name, where a lookup is given.
        let asked = (told.questions.get(&q.name).copied()).or_else(|| requires.asked.and_then(|of| (of.0)(&q.name)));
        if questions[..i].iter().any(|before| before.name == q.name) {
            unmet.push(Unmet::QuestionTwice { name: name() });
        } else if asked.is_some_and(|a| !a.own && !(q.withdrawn && a.of_line)) {
            unmet.push(taken);
        } else if q.withdrawn && !asked.is_some_and(|a| a.stands) {
            unmet.push(Unmet::NoSuchQuestion { name: name() });
        } else if q.withdrawn && asked.is_some_and(|a| !a.unanswered) {
            unmet.push(Unmet::QuestionAnswered { name: name() });
        }
    }
    // What an act of the engine's after the cell said to it is answered by what runs the act: what the return hands
    // in, what it committed of the work's branch, what the carrier saw the branch hold new while another cell's wait for
    // results kept the round from reading it (`seen`: the waiting cell's run hands it in as it ends, which runs the act,
    // whichever cell committed it), what is new to the act already, or an answer to come once the return is taken, to a
    // question it asks or to one that stands with no answer to its latest version. The act reads no words, and an
    // answered question has no answer to come: a work answered with none of these would never run it again.
    if calls == 0 && !told.waits {
        let withdrawn = |name: &str| questions.iter().any(|q| q.withdrawn && q.name == name);
        let to_come = waits
            || questions.iter().any(|q| !q.withdrawn)
            || (told.questions.iter()).any(|(name, q)| q.unanswered && !withdrawn(name));
        for block in consumed(dealt_with, requires) {
            let Some(answer) = requires.answered_by.get(&block) else {
                continue;
            };
            let written = (writes.iter().map(|w| &w.block))
                .chain(read)
                .chain(seen)
                .any(|b| answer.runs.contains(b));
            if !written && !answer.new && !(answer.question && to_come) {
                unmet.push(Unmet::Unanswered {
                    block,
                    runs: answer.runs.clone(),
                });
            }
        }
    }
    unmet
}

/// Whether the return is held to the blocks its cell must hand in each time: it asks for no call, has no question that
/// waits for the owner's answer, its cell waits for no result, it is not told to hand in what it has, and messages to
/// its line are not all that ran it. A round run only by messages hands in such a block only where a message shows it
/// must change (design document `data-and-context`, 35).
fn held_to_hand_in(came: &Came<'_>, requires: Requires) -> bool {
    let told = &requires.told;
    came.calls == 0 && !came.waits && !told.waits && !told.hurried && !told.by_messages()
}

/// What came back of a round as a return, as [`unmet`] reads it.
#[derive(Clone, Copy)]
struct Came<'r> {
    dealt_with: &'r [BlockId],
    writes: &'r [Write],
    calls: usize,
    found: &'r [Unmet],
    waits: bool,
    questions: &'r [Asking],
    read: &'r [BlockId],
    seen: &'r [BlockId],
    waits_for_questions: Option<&'r [String]>,
    /// Whether the return itself deals with something or writes a block, which a return that asks for calls does not.
    /// Its `writes` hold what stood before it beside what it wrote, so they cannot say.
    works: bool,
}
