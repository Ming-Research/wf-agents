//! What happens to a work, and what is to be done for it.

use std::collections::{BTreeMap, BTreeSet};

use decide::run::{Failure, Unmet};
use decide::{BlockId, CellId, End, HaltId, Heard, Hindrance, Obstacle, Outsider, Pauser, Retry, RunId, Seq};
use flow::{Compiled, Kind};

use work::{
    Ask, Fill, Given, Halt, Handed, Left, Measures, Question, RanAs, RanOn, Reading, Said, Short, Spent, Time, Took,
    Why,
};

use crate::remark::NoRemark;
use crate::spoken::{NoOne, Telling, To};

/// One thing that happened to a work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    WaitWake {
        mark: work::remark::WaitMark,
        change: work::remark::WakeChange,
    },
    /// Nothing new is recorded: the work is looked at again. A new work, or a changed flow.
    Look,
    /// A person or the outside wrote a block. A person's write to a work that merged is refused
    /// ([`Refused::HasEnded`]).
    Wrote {
        block: BlockId,
        by: Outsider,
        content: String,
        /// Whether what the outside wrote changes the block's meaning; not read for a person's prose or a choice.
        matters: bool,
        value: Option<String>,
    },
    /// The outside wrote a block while the round of this run was under way, as its carrier's own doing for that round,
    /// as taking main in is: the version is written and put into the round, so that the round is told of it and the
    /// run consumes it. Where the block's latest version says it already, as the watch of main may have written the
    /// head a check reads, no version is written and that one is put in, unless the round was told of it already; a
    /// run abandoned while its round is under way consumes nothing, and the version is only written.
    WroteForRound {
        value: Option<String>,
        run: RunId,
        block: BlockId,
        content: String,
    },
    /// A check fixed its base at this version of main, even if the round began with that version.
    AdoptedMain {
        run: RunId,
        round: usize,
        block: BlockId,
        content: String,
    },
    /// The owner let the cell go on at its limit: the work waits at the cell for the owner, one cell having sent it back
    /// as many times in a row as the cell's limit allows, or its last runs in a row, that only ask, having reached the
    /// limit of calls. Anywhere else it is refused
    /// ([`Refused::NotAtItsLimit`]).
    LetGo { cell: CellId },
    /// Release one exchange at its first withheld input.
    ReleaseExchange { wait: decide::ExchangeWait },
    /// The work was paused: by the owner, who may say why and the items it waits for, or by the engine itself, for this
    /// reason, as when it spent more than it may. A round that fails pauses its work by [`Event::Failed`] instead. The
    /// owner's pause of a work that has ended is refused ([`Refused::HasEnded`]).
    Paused {
        by: Pauser,
        why: Option<String>,
        /// The items, by their numbers, that the pause waits for ([`decide::Pause::waits_for`]).
        waits_for: Vec<u64>,
        /// The batch the pause is one of, where it is a pause of every work going on ([`decide::Pause::batch`]).
        batch: Option<u64>,
    },
    /// The driver gave the work a slot of its project (`holds`), which it holds from then on whatever it waits for, or
    /// took back the one it held, as its item came to be on hold or out of the running scope, or it came to wait for
    /// items. What says what the work holds already adds nothing, and a work that has ended is given and taken nothing.
    SlotHeld { holds: bool },
    /// The work's item came to be followed: by the command line as it was added (`added`), or because someone asked,
    /// who may say why. One already followed adds nothing. A work that has ended takes it too.
    Followed { added: bool, why: Option<String> },
    /// The work's item ceased to be followed, for this reason where one is given. One not followed adds nothing. A work
    /// that has ended takes it too.
    Unfollowed { why: Option<String> },
    /// The owner cleared what was new in the sections of the work's item's card: all written up to this place is read.
    /// A place no entry of the work has reached is refused ([`Refused::NoSuchPlace`]); one not later than the latest
    /// clear adds nothing. The conversation of the item is no part of it ([`Event::Marked`]). A work that has ended
    /// takes it too.
    Cleared { upto: Seq },
    /// The owner marked a message of the item's conversation read or unread. An item not followed is refused
    /// ([`Refused::NotFollowed`]), and so is a message the work does not have ([`Refused::NoSuchMessage`]); a message
    /// that stands as the mark says adds nothing. A work that has ended takes it too.
    Marked { of: Heard, read: bool },
    /// One participant spoke to another in the item's talk, as having read it up to the message numbered
    /// `after` (none, 0): the message is the talk's next, at a place of its own ([`work::talk`]). Where the owner said it
    /// and the item is not followed, the item comes to be followed from then on, so that what the architect answers is
    /// new to the owner. A message that says nothing is refused ([`Refused::SaysNothing`]), and so is one said as
    /// having read more than the talk holds ([`Refused::ReadTooFar`]). Only the owner and architect remain after the work ends.
    Talked {
        who: work::talk::Who,
        to: work::talk::Who,
        after: u64,
        text: String,
    },
    /// An agent told a line something that asks for nothing: a message as of [`Event::Talked`], kept in the talk and
    /// written into the line's input no cell watches, so that it starts no round and holds no merge. Refused
    /// ([`Refused::NoFyi`]) of the owner, of a role that is no line, and of a line the flow gives no such input.
    Fyi {
        who: work::talk::Who,
        to: work::talk::Who,
        after: u64,
        text: String,
    },
    /// The architect puts a choice to the owner in the item's talk: one that asks whether the item, on hold, is to
    /// start among the rest, the driver having held it to that ([`work::talk::ItemQuestion::controls_start`]).
    AskedInTalk { question: work::talk::ItemQuestion },
    /// The owner chooses an option of this exact question version: the work keeps the choice, and is cancelled where
    /// the option does that ([`work::talk::ChoiceAction::Cancel`]); what it does to the item's hold the driver does.
    AnsweredInTalk { message: u64, version: u64, option: u64 },
    /// The architect takes back the question asked in this message of the item's talk, for this reason, while the owner
    /// has not chosen: the question is kept and counts for nothing, and no option of it can be chosen. It is refused of
    /// a message that asks nothing ([`Refused::NoSuchQuestion`]), of a question answered ([`Refused::AlreadyAnswered`])
    /// or withdrawn already ([`Refused::NotTheLatest`]), and with no reason ([`Refused::SaysNothing`]).
    WithdrewInTalk { message: u64, reason: String },
    /// The work was let on again. Where no pause holds it, it is refused ([`Refused::NotPaused`]); so is a work that has
    /// ended, but where letting go of what it holds failed and waits for the owner, which this lets go of again
    /// ([`Refused::HasEnded`]).
    Resumed,
    /// The work's item was cancelled, for this reason where whoever cancelled it gave one.
    Cancelled { why: Option<String> },
    /// The work's item was ended as merged by this pull request, outside the engine, for this reason where whoever
    /// ended it gave one. A work that is stopped already, cancelled or ended, takes no such end, nor one whose merge
    /// round is under way or whose merge landed ([`Refused::AlreadyStopped`]).
    MergedOutside { pull: u64, why: Option<String> },
    /// The work's item, which was cancelled, was reopened, for this reason: the work no longer ends there, and is
    /// paused by the owner, as a work added is, until it is let on.
    Reopened { why: String },
    /// The owner or the overseer ends the agent round of this run that is under way, to have the run given it again:
    /// its carrier is told to stop it ([`Effect::Stop`]), and what comes of a round so stopped ([`Came::stopped`]) is
    /// its failure ([`Failure::Ended`]). A return that came before the stop is taken as any return is. A run with no
    /// round under way is refused ([`Refused::NoRoundUnderWay`]).
    EndRound { run: RunId },
    /// The owner or the overseer cancels the measurement at this place of the call of `run_tests`, which has no result
    /// yet: what is left of it is not run. A call that has its result, or that the work does not have, is refused
    /// ([`Refused::AlreadyDone`], [`Refused::NoSuchHalt`]).
    CancelMeasure { call: HaltId, place: usize },
    /// The round of the run that was under way ended, having taken this.
    Returned { run: RunId, came: Came, spent: Spent },
    /// The round of the run that was under way failed, for this reason, having taken this: nothing came back. The
    /// cause is of the kind `failure`, as whatever carried the round out told it apart, and `resets` says when the
    /// account's usage limit resets, where that is the cause and its report says when. Where the kind is
    /// [`Failure::Held`], `hindrance` says what kept the host from running the engine's act and when it may be asked
    /// again where it says; it is none otherwise. Where the run is open, the
    /// engine handles the failure as its kind says (crate `decide`, module `run`): where that is to pause the work, it
    /// pauses it with the reason as it takes this; the run's next round is given what the failed one was given.
    Failed {
        run: RunId,
        why: String,
        failure: Failure,
        resets: Option<Time>,
        hindrance: Option<Hindrance>,
        /// The time limit, in milliseconds, at which the engine stopped the round, where it did.
        stopped_after_ms: Option<u64>,
        spent: Spent,
    },
    /// The halt has its result.
    Done { halt: HaltId, result: String },
    /// A tool result with engine-verified dispositions of delivered waits.
    Verified {
        halt: HaltId,
        result: String,
        waits: Vec<decide::records::WaitDisposition>,
        brought: bool,
    },
    /// The halt has its result, which brought in what the engine's records do not hold, as a read of the project's
    /// host does: it is taken as [`Event::Done`] is, and its text is kept with the work's records whatever the file of
    /// its tool says of keeping its results (`Work::brought`).
    Brought { halt: HaltId, result: String },
    /// The halt, a call of the tool `query`, has its result: it is taken as [`Event::Done`] is, and what came of the
    /// answer is kept beside it ([`work::Queried`]).
    Queried {
        halt: HaltId,
        result: String,
        outcome: work::QueryOutcome,
    },
    /// The host could not carry the call out for now, for this reason, and says when it may be asked for again where it
    /// knows: the call has no result yet, and the engine holds it until a wait of its own has (crate `decide`, `Held`).
    Held {
        halt: HaltId,
        obstacle: Obstacle,
        retry: Option<Retry>,
    },
    /// The owner says these words to a cell of the work's flow, or to a line of it: to the cell the engine chooses
    /// (crate module `spoken`).
    Said { to: To, words: String },
    /// What the owner said or answered reached the round of this run that is under way, after a use of one of its
    /// program's own tools: these versions, which the engine gave its carrier to tell the round ([`Effect::Tell`]), are put into it.
    SaidToRound { run: RunId, versions: Vec<(BlockId, Seq)> },
    /// Answers this version of the question, by its number among the versions of its cell's questions, taking this
    /// option, counted from one (design document `data-and-context`, 30). An answer to a
    /// version that is not the question's latest is refused ([`Refused::NotTheLatest`]), and so is one taking the
    /// option the latest version is answered with already ([`Refused::AlreadyAnswered`]).
    Answer {
        question: String,
        version: u64,
        option: u64,
        /// Why the option was taken, where whoever answers says: the architect's reason for an answer it gives.
        why: Option<String>,
    },
    /// The architect remarks this on the version of the question, by its number among the versions of its cell's
    /// questions, for the owner to read with it. A reservation can change who is reminded about that version. A
    /// remark on anything but the latest version of a question that stands unanswered, one that says nothing and one on
    /// a work that has ended are refused ([`Refused::NoRemark`]). `awaits` says what the architect waits for before it
    /// can answer.
    Remarked {
        question: String,
        version: u64,
        text: String,
        reservation: Option<work::remark::Reservation>,
        awaits: Option<work::remark::Awaits>,
    },
    /// A new session of the line began, or is to begin with the line's next round, for this reason.
    Anew { line: String, why: Why },
    /// A try of the round of the run that is under way began, on this: the try of this number in the round, the first
    /// being one.
    Ran { run: RunId, attempt: usize, on: RanOn },
    /// The message of the try of this number of the round of the run that is under way filled this into its session,
    /// as the context manager worked it out (crate `context`).
    Filled {
        run: RunId,
        attempt: usize,
        fills: Vec<Fill>,
    },
    /// What the calls to the model of the try of this number of the round of the run that is under way came to, as
    /// its carrier read them.
    Measured {
        run: RunId,
        attempt: usize,
        measures: Measures,
    },
    /// A program run for the work ended by itself and left these many processes running in its group, one or more,
    /// which its carrier stopped before it gave the program's end: a try of the round under way, the check of an act's
    /// round under way or of a call with no result yet, or a keep-warm ping.
    LeftBehind { of: Left, processes: usize },
    /// The program of the try of this number of the round of the run that is under way said the session it runs in by
    /// this id, its own.
    SaidSession { run: RunId, attempt: usize, id: String },
    /// The round of this number of the run that is under way of a line that changes only the project's tests begins on
    /// this head of the work, which the carrier says before the round's program is started; none where the branch holds
    /// no change of its own. Kept with the work once for each round: what the round changed is counted from it.
    BeganOn {
        run: RunId,
        round: usize,
        head: Option<String>,
    },
    /// Main at `main` did not merge into the work's branch before the first round of this run, which is under way, the
    /// `files` in conflict: the carrier says it before the round's program is started. Kept once for each run.
    MainConflicted {
        run: RunId,
        main: String,
        files: Vec<String>,
    },
    /// The engine is to put these files back, which the round of this number of the run, of a line that changes only
    /// the project's tests, changed outside them: kept before the work's branch is touched ([`work::Restore`]). Said
    /// again as it was kept, it is kept once.
    RestoreKept {
        run: RunId,
        round: usize,
        began: Option<String>,
        agents: Option<String>,
        files: Vec<work::RestoreFile>,
    },
    /// This came of the latest restore kept of the round of this number of the run. Said again of a restore something came
    /// of, nothing is kept.
    RestoreCame {
        run: RunId,
        round: usize,
        outcome: work::restores::Outcome,
    },
    /// A keep-warm ping of the session of this number of the line ended, having taken this, or failed for this
    /// reason, as [`Effect::Ping`] asked.
    Pinged {
        line: String,
        session: u32,
        spent: Spent,
        failed: Option<String>,
        on: Option<RanAs>,
    },
    /// A fork of the session the round of this number of the run ran in began, being the fork of this number of that
    /// round, before its program was started: kept with the work, so that what the fork takes is recorded once it ends,
    /// or, where the engine ended first, as the next one starts ([`work::unended_forks`]).
    ForkBegan {
        run: RunId,
        round: usize,
        n: usize,
        /// The work that asked for the fork and pays for it, none where the work forked pays.
        payer: Option<u64>,
        reading: Option<Box<work::fork_tree::Reading>>,
    },
    /// A fork of the session the round of this number of the run ran in, asked a question, ended, having taken this,
    /// whether it answered or not. It is taken of a work that has ended too, and in whatever place the run's round is.
    Forked {
        run: RunId,
        round: usize,
        took: Took,
        payer: Option<u64>,
        on: Option<RanAs>,
    },
    ForkRead {
        run: RunId,
        round: usize,
        took: Took,
        reading: Box<work::fork_tree::Reading>,
        payer: Option<u64>,
        on: Option<RanAs>,
    },
    /// A fork this work asked of the round of this number of the run of the work `of` ended, having taken this: said to
    /// the work that pays as the fork's end is kept with the work forked.
    ForkPaid {
        of: u64,
        run: RunId,
        round: usize,
        took: Took,
        on: Option<RanAs>,
    },
    /// The host of the work's repository found the work checked through the pull request of this number, at this
    /// address, opening it where the work had none: kept with the work where it is another than the latest kept.
    Pulled { number: u64, url: String },
    /// The engine merged the work's branch, landing `commit` on main, where the commit the check judged, `checked`, has
    /// the same tree: kept with the work, once for each merge. A merge of a request is kept already with the request's
    /// answer ([`Event::MergeSettled`]), and saying it here adds nothing.
    Merged { checked: String, commit: String },
    /// A round of the check took its share of a verdict on the lot the work was checked in, as `check` says it: kept
    /// with the work, once for each verdict of the run.
    LotChecked { check: work::LotCheck },
    /// The engine is about to send a merge request for the work's pull request of this number, asking to merge the
    /// commit `checked`, which the check judged: kept with the work before the request is sent, and once for each
    /// request.
    MergeSent { pull: u64, checked: String },
    /// The intent or the answer of a request to cancel a workflow started by a tool call's push.
    WorkflowCancel {
        key: work::WorkflowCancelKey,
        state: work::WorkflowCancelState,
    },
    /// An operation of a hosted workflow owned by a merge check.
    CheckCi {
        run: RunId,
        round: usize,
        operation: work::CheckCiOperation,
    },
    /// The engine learned for certain whether a merge request it sent for this pull request landed: the latest that has
    /// no answer kept, and that asked to merge the commit `checked`. Kept with the work as that request's answer, and
    /// where it landed, with the merge of `checked`, which is the commit on main; said where there is no such request,
    /// it is kept for none.
    MergeSettled { pull: u64, checked: String, landed: bool },
    /// The engine learned for certain that no merge request it sent for this pull request landed or can: every request
    /// for it that has no answer kept is answered as not landed, each in an entry of its own. Said where none waits, it
    /// is kept for none.
    MergesNotLanded { pull: u64 },
    /// The host of the work's repository read a run of the project's CI, which a call of `run_tests` or a round of the
    /// check asked for, and says how long its tests and jobs took, or that it gives no time: kept with the work where
    /// the same run is not kept already.
    Timed { reading: Reading },
    /// The host ran, or refused before running, a call of `run_tests` whose tests the budget of the project's fast
    /// workflow kept from their end, as [`work::ShortOfTime`] says: kept with the work, said before the call's result,
    /// and once for the call.
    ShortOfTime {
        call: HaltId,
        budget: u64,
        tests: Vec<Short>,
    },
    /// What the work held outside the engine was let go, as [`Effect::Release`] asked.
    Released,
    /// What the work held outside the engine could not be let go, for this reason, as whatever carried out
    /// [`Effect::Release`] says.
    NotReleased { why: String },
}

impl Event {
    /// The run whose round under way this reports on, where it is what the round's carrier says of the round itself:
    /// that a try began, what it filled and measured, the session its program said, the head it began on, and how the
    /// round ended. What is taken of such an event is the round's own, taken under the application of settings the round
    /// was given under ([`work::Taken::own`]). Everything else is taken under the application in force: the owner's
    /// words, a tool's result, a change of the work.
    pub fn round_reported(&self) -> Option<RunId> {
        match self {
            Event::Ran { run, .. }
            | Event::Filled { run, .. }
            | Event::Measured { run, .. }
            | Event::SaidSession { run, .. }
            | Event::BeganOn { run, .. }
            | Event::MainConflicted { run, .. }
            | Event::RestoreKept { run, .. }
            | Event::CheckCi { run, .. }
            | Event::Returned { run, .. }
            | Event::Failed { run, .. } => Some(*run),
            _ => None,
        }
    }

    /// A tool result and any dispositions verified while making it.
    pub fn tool_result(
        halt: HaltId,
        result: String,
        waits: Vec<decide::records::WaitDisposition>,
        brought: bool,
    ) -> Self {
        match (waits.is_empty(), brought) {
            (true, false) => Self::Done { halt, result },
            (true, true) => Self::Brought { halt, result },
            (false, _) => Self::Verified {
                halt,
                result,
                waits,
                brought,
            },
        }
    }
}

/// What came back at the end of a round: the return of the agent, or of the engine's act. A return either asks for
/// calls, and for nothing else, or does the cell's work (design document `data-and-context`, 30).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Came {
    /// Which of what ran the round the return dealt with, in the order it names them; `None` where it does not say, as
    /// the engine's acts and no return read in the form before a return named it do: such a return dealt with
    /// everything that ran the round, and the engine records that.
    pub dealt_with: Option<Vec<BlockId>>,
    /// The blocks it writes.
    pub writes: Vec<Handed>,
    /// The calls it asks for.
    pub asks: Vec<Ask>,
    /// What was found wrong with it as it was read against the cell it was entered for, which only its reading can
    /// see, in the order found: the run's check names these first, with everything else wrong with it.
    pub found: Vec<Unmet>,
    /// What it says beside its work. Boxed, so that [`Event::Returned`] is not much larger than the other events (the
    /// lint `large_enum_variant`).
    pub said: Box<Said>,
    /// What the engine itself asks the owner as the round ends, from what it found of the work then, such as a change
    /// of a path the project protects: no word of the agent's, and so no question the return is held to or let off for.
    /// It is recorded as the round's end is taken, whether or not the return is.
    pub engine: Vec<Question>,
    /// A block a source outside the work writes, which runs the cell, a new version of which what the return writes
    /// waits for, as the engine's own act says where what it found waits for that source; none of an agent's return.
    pub waits_for: Option<BlockId>,
    /// What the carrier read of the work's branch as the round ended, of the blocks a source outside the work writes
    /// from it, where it differs from what each says: what the round committed, which the run writes as it finishes,
    /// beside its own blocks; nothing of it is written where the return is sent back or asks for calls, the round that
    /// ends the cell's work reading it with what that round commits. The carrier reads none of the branch for a round
    /// while a cell that may change the work waits for the results of calls.
    pub read: Vec<Handed>,
    /// What the carrier saw the work's branch hold new as the round ended, of the same blocks as `read`, but did not
    /// read, because another cell that may change the work waits for the results of calls and what the branch holds is
    /// that cell's to hand in: the round dealt with what an act of the engine's after its cell wrote, which reads these
    /// blocks. None of it is written; it says only that the act runs again once the waiting cell's run hands the branch
    /// in, which the commit seen may be the waiting cell's own does not change. It is kept with the round, in the shape
    /// of `read`, so that what let the return pass is known without looking at the branch.
    pub seen: Vec<Handed>,
    /// The git tree of the work's branch as the round ended, where the round was of a cell that may change the work, its
    /// return asks for calls and the carrier read the branch: what the limit of calls judges a change of the work by.
    pub branch_tree: Option<String>,
    /// Each file of the project's expected values that the work's branch changes as the round ends, of which the return,
    /// or an earlier return of the work for the file's change as it was then, says why, kept with the return so that a
    /// later one need not say it again while the file's change is the same.
    pub expected: BTreeMap<String, work::Explained>,
    /// Each protected file of which this return records a reason, or records that it has none, with its change: kept with
    /// the return (`work::Back::Returned`).
    pub protected_reasons: BTreeMap<String, work::Reasoned>,
    /// The line the history of the run's cell gives, as the round ends, for how many of its runs in a row may each ask
    /// for calls and deal with nothing: kept with the round's end, where the walk reads it. None where the history
    /// gives none.
    pub calls_line: Option<decide::CallsLine>,
    /// How long the round of an act waited for the other works of the lot its work merges with and for the project's
    /// repository, in milliseconds: kept with the round's end, so that the history of the act's time takes the round's time without it. None where it
    /// waited for none, as every agent's round.
    pub waited: Option<u64>,
    /// Whether the round came back because its carrier stopped it, so that nothing came of it.
    pub stopped: bool,
}

impl Came {
    /// What comes back of a round its carrier stopped: nothing.
    pub fn stopped() -> Came {
        Came {
            stopped: true,
            ..Came::default()
        }
    }

    /// A return that does the cell's work, writing these blocks, without naming what it dealt with: it dealt with
    /// everything that ran its round, as the engine's acts and a return of the form before a return named it do.
    pub fn hands_in(writes: Vec<Handed>) -> Came {
        Came {
            writes,
            ..Came::default()
        }
    }

    /// A return that asks for these calls, and so deals with nothing.
    pub fn asks(asks: Vec<Ask>) -> Came {
        Came {
            dealt_with: Some(Vec::new()),
            asks,
            ..Came::default()
        }
    }

    /// A return that does the cell's work: it dealt with these, and writes these blocks.
    pub fn works(dealt_with: Vec<BlockId>, writes: Vec<Handed>) -> Came {
        Came {
            dealt_with: Some(dealt_with),
            writes,
            ..Came::default()
        }
    }
}

/// What is to be done for a work outside the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// This round of the run is given to the cell's agent, or acted out where the cell is the engine's own.
    Round {
        run: RunId,
        cell: CellId,
        /// Which round of the run it is, the first being one.
        number: usize,
        given: Given,
    },
    /// This halt is made.
    Halt { halt: HaltId, run: RunId, what: Halt },
    /// This halt is withdrawn: its run was abandoned, or its work ended before its cell was entered for its result.
    /// It is to be done until the halt is said to have its result, which is then that it was withdrawn, or whatever
    /// came back before it could be.
    Withdraw { halt: HaltId },
    /// What the owner said, or the turning of the owner to a cell before the run's, is to be told to the round of this
    /// run under way, after its next use of one of its program's own tools ([`Telling`]). Once the round was given it,
    /// its carrier says so with its `versions` ([`Event::SaidToRound`]); what reached no round before it ended stays
    /// new to the cell, which runs again for it. It is not given again after the engine stops.
    Tell { run: RunId, telling: Box<Telling> },
    /// The round of this run that is under way is stopped: the run was abandoned, with its work cancelled or for a
    /// cell before it that the owner turned to. It is to be done until the round is said to have ended; what comes
    /// back from it is dropped.
    Stop { run: RunId },
    /// The work has ended so, and nothing of it is under way: what it holds outside the engine is let go (its
    /// worktree; its pull request where it did not merge, its branch then staying; of one that merged through its pull
    /// request, a pull request still open and its branch on the host). It is to be done until the work is said to have
    /// released it.
    Release { end: End },
    /// The session of this number of the line, which has no round under way, is sent a keep-warm ping, so that the
    /// prompt cache does not let it go. Whatever drives the engine gives it, not the work's loop: it is to be done
    /// until the ping is said to have ended or failed, and given again where it is still due after a stop.
    Ping { line: String, session: u32 },
}

/// Which rounds may begin, of this work as of every other: a round that failed for a cause every work shares, such as
/// the account's usage limit, holds them, as whatever drives the engine works out from the records of every work. It
/// holds back nothing of a run but the beginning of its rounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gate {
    /// Every round may begin.
    #[default]
    Open,
    /// No round of an agent begins; the engine's own acts do.
    Agents,
    /// No round of the engine's own acts begins, their host being out of reach; the agents' do.
    Acts,
    /// No round begins, of an agent or an act.
    Every,
}

impl Gate {
    /// Whether it holds the agents' rounds.
    pub fn holds_agents(self) -> bool {
        matches!(self, Gate::Agents | Gate::Every)
    }

    /// Whether it holds the engine's own acts.
    pub fn holds_acts(self) -> bool {
        matches!(self, Gate::Acts | Gate::Every)
    }

    /// The gate that holds what either holds.
    pub fn and(self, other: Gate) -> Gate {
        match (self, other) {
            (Gate::Open, gate) | (gate, Gate::Open) => gate,
            (Gate::Agents, Gate::Agents) => Gate::Agents,
            (Gate::Acts, Gate::Acts) => Gate::Acts,
            _ => Gate::Every,
        }
    }
}

/// Which rounds of a work may begin: those the wait every work shares lets ([`Gate`]), and those of a cell in none of
/// the lines whose session a keep-warm ping of the work has under way, which the session's program runs once for each
/// at a time. Whatever drives the engine works it out from the records of every work and the pings it has given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hold {
    /// The rounds the wait every work shares holds.
    pub gate: Gate,
    /// The lines whose session is being pinged: no round of a cell of one of them begins.
    pub lines: BTreeSet<String>,
}

impl From<Gate> for Hold {
    fn from(gate: Gate) -> Hold {
        Hold {
            gate,
            lines: BTreeSet::new(),
        }
    }
}

impl Hold {
    /// The hold that holds what this does and what the gate does.
    pub fn and(mut self, gate: Gate) -> Hold {
        self.gate = self.gate.and(gate);
        self
    }

    /// Whether the rounds of the cell are held: by the gate, which holds every round, or an agent's and the cell is
    /// one an agent carries out, or an act's and the cell is one the engine carries out; or by its line being pinged.
    pub fn holds(&self, flow: &Compiled, cell: &CellId) -> bool {
        let spec = (flow.cells.iter()).find(|spec| spec.id == *cell);
        let by_gate = match self.gate {
            Gate::Open => false,
            Gate::Every => true,
            Gate::Agents => spec.is_some_and(|spec| spec.kind == Kind::Agent),
            Gate::Acts => spec.is_some_and(|spec| spec.kind == Kind::Engine),
        };
        by_gate
            || spec
                .and_then(|spec| spec.line.as_ref())
                .is_some_and(|line| self.lines.contains(line))
    }
}

/// Why what happened was not taken: it cannot have happened to this work, or nothing can be decided of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Doing what the deciding code decides on the work's records leads it to decide again without end: the loop
    /// stopped at its bound, deciding this last. What the work was given meanwhile is let go with what happened.
    WithoutEnd(decide::Decision),
    /// A text what happened needs cannot be read, or does not say what it has to: what was done to the work for this is
    /// let go.
    Unreadable(String),
    /// The flow has no such block.
    NoSuchBlock(BlockId),
    /// The flow does not let this writer write the block.
    NotTheirs { block: BlockId, by: Outsider },
    /// The block is a choice, and was written with no value.
    NoValue { block: BlockId },
    /// The block is a choice, and this is not one of its values.
    NotAValue { block: BlockId, value: String },
    /// The block is no choice, and was written with a value.
    NotAChoice { block: BlockId },
    /// The flow has no such cell.
    NoSuchCell(CellId),
    /// The work does not wait at this cell for the owner past the cell's limit, which is the only place a cell is let
    /// go on: a let-go anywhere else would change nothing now and start the count of the cell's limit anew.
    NotAtItsLimit(CellId),
    /// This role cannot release agent exchanges.
    CannotReleaseExchange,
    /// This occurrence is no longer the one the work waits on.
    NotAtExchange,
    /// No round of the run is under way.
    NoRoundUnderWay(RunId),
    /// The work has no such run, or the run has no such round that began.
    NoSuchRound { run: RunId, round: usize },
    /// The work has no such halt.
    NoSuchHalt(HaltId),
    /// The halt has its result already.
    AlreadyDone(HaltId),
    /// The flow has no cell on such a line.
    NoSuchLine(String),
    /// The work has not ended, or something of it is still under way: it has nothing to let go yet.
    NotToRelease,
    /// No pause holds the work, so letting it on changes nothing.
    NotPaused,
    /// The work has ended, so a pause of it holds nothing back, a letting on of it lets nothing on, and (where it
    /// merged) a block a person writes to it is read by no cell, ever: what is asked changes nothing.
    HasEnded(decide::End),
    /// The work has no question of this name.
    NoSuchQuestion(String),
    /// The version of the question is not its latest, which was asked again or withdrawn since, so an answer to it
    /// answers no question that stands. `latest` is the number of the latest version, none where it was withdrawn.
    NotTheLatest {
        question: String,
        version: u64,
        latest: Option<u64>,
    },
    /// The latest version of the question is answered with this option already, so the answer changes nothing.
    AlreadyAnswered { question: String, option: u64 },
    /// The question has no version of this number that asks it: none of its versions has that number among the
    /// versions of its cell's questions, or the one that has withdrew the question.
    NoSuchVersion { question: String, version: u64 },
    /// The version of the question has no option of this number.
    NotAnOption { question: String, option: u64 },
    /// The architect's remark on a question is not taken, for this reason.
    NoRemark(NoRemark),
    /// The work has no entry at or after this place: a clear cannot reach what is not written yet.
    NoSuchPlace { upto: u64 },
    /// The work's item is not followed: none of its conversation is new to the owner, and a message of it is not marked.
    NotFollowed,
    /// The work has no such message of its item's conversation: no reply of a cell written there, and no message of
    /// the architect with that number in the talk.
    NoSuchMessage,
    /// A message of the item's talk says nothing.
    SaysNothing,
    /// An item message must name two different roles.
    SameRole,
    /// A message was marked `fyi` where none can be: it is the owner's, it goes to a role that is no line, or the
    /// work's flow gives that line no input for such messages.
    NoFyi,
    /// A message of the item's talk says it was said as having read up to the message numbered `after`, and the talk
    /// holds only `latest`.
    ReadTooFar { after: u64, latest: u64 },
    /// The work's item is not cancelled: there is no cancel to reopen.
    NotCancelled,
    /// The work is stopped already, by a cancel or by a merge outside the engine, or has ended: it takes no merge
    /// outside the engine, and a cancel is taken no more once one stands.
    AlreadyStopped,
    /// No cell can take the owner's words, for this reason: they go to no other.
    NoOneSpokenTo(NoOne),
    /// The work's records lack, of a run under way, what a round of it needs: they were not kept as the engine keeps
    /// them, and the run cannot be carried on.
    RunLacks { run: RunId, what: &'static str },
    /// The work ended on a version of its flow that is not installed, or on none that was kept, and no flow decides it
    /// now: what happened would be decided by one.
    NotInstalled,
}

impl From<work::Unreadable> for Refused {
    fn from(unreadable: work::Unreadable) -> Refused {
        Refused::Unreadable(unreadable.to_string())
    }
}

#[cfg(test)]
mod tests {
    //! Which rounds a hold holds back.

    use flow::{Has, Source, compile};

    use super::*;

    /// Two agent cells on two lines, `write` on `main` and `judge` on `second`, and the merge, an act of the engine.
    fn flow() -> Compiled {
        let text = r#"
            name = "lines"
            order = ["write", "judge", "merge"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let cell = |line: &str, watches: &str, outputs: &str| {
            format!(
                "title = \"A cell\"\nkind = \"agent\"\nline = \"{line}\"\ntask = \"Do it.\"\n\
                 watches = [\"{watches}\"]\noutputs = [\"{outputs}\"]\n[kinds]\n{watches} = \"last_and_latest\"\n"
            )
        };
        let merge =
            "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"verdict\"]\noutputs = [\"merged\"]\n";
        let source = Source {
            flow: text.to_string(),
            cells: [
                ("write", cell("main", "request", "text")),
                ("judge", cell("second", "text", "verdict")),
                ("merge", merge.to_string()),
            ]
            .into_iter()
            .map(|(id, text)| (id.to_string(), text))
            .collect(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (
                    &flow::act_file("merge"),
                    include_str!("../../../flow/agents/acts/merge.toml"),
                ),
                ("lines/main.toml", ""),
                ("lines/second.toml", ""),
                ("blocks/request.toml", "from = \"owner\"\n"),
                ("blocks/text.toml", ""),
                ("blocks/verdict.toml", ""),
                ("blocks/merged.toml", "shown = true\n"),
            ]),
        };
        let has = Has {
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    // The gate holds the agents' rounds, the acts' or every one, and a pinged line holds the rounds of its cells and no
    // other's, each as the table says: whether the rounds of `write`, `judge` and `merge` are held. Fails where the
    // gate's agents and acts are taken the other way round, where a line holds the cells of another, or where a hold
    // by line holds an act. Microseconds.
    #[test]
    fn a_hold_holds_the_rounds_its_gate_holds_and_those_of_the_cells_of_a_pinged_line() {
        let flow = flow();
        let table: [(Gate, Vec<&str>, [bool; 3]); 12] = [
            (Gate::Open, vec![], [false, false, false]),
            (Gate::Open, vec!["main"], [true, false, false]),
            (Gate::Open, vec!["second"], [false, true, false]),
            (Gate::Agents, vec![], [true, true, false]),
            (Gate::Agents, vec!["main"], [true, true, false]),
            (Gate::Agents, vec!["second"], [true, true, false]),
            (Gate::Acts, vec![], [false, false, true]),
            (Gate::Acts, vec!["main"], [true, false, true]),
            (Gate::Acts, vec!["second"], [false, true, true]),
            (Gate::Every, vec![], [true, true, true]),
            (Gate::Every, vec!["main"], [true, true, true]),
            (Gate::Every, vec!["second"], [true, true, true]),
        ];
        for (gate, lines, held) in table {
            let hold = Hold {
                gate,
                lines: lines.iter().map(|line| line.to_string()).collect(),
            };
            for (cell, held) in ["write", "judge", "merge"].into_iter().zip(held) {
                assert_eq!(
                    hold.holds(&flow, &CellId::from(cell)),
                    held,
                    "{gate:?} and the lines {lines:?} for {cell}"
                );
            }
        }
    }
}
