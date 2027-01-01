//! The walk: what a work does next, from the flow and its records (design document `data-and-context`, 5 to 12).
//!
//! A work's state is its data, each with versions. A cell names the blocks that run it; one of them is new to the cell
//! while it has a version, changing its meaning, later than the one the cell consumed, that the cell did not write
//! itself; a first version handed in as changing nothing in meaning says nothing, and is new to no cell. A run
//! consumes, as its return is taken, what the return says it dealt with, up to the version its round was told of; a
//! round that fails, a return sent back and a run stopped consume nothing, and nothing else does. The engine keeps no
//! place where a work is. Each time a round ends or something else happens to the work, it walks the cells from the
//! first, in their order: a cell whose condition is not met is skipped, what it wrote before still counting; at the
//! first that has a run at rest the run goes on, unless it waits for something; a cell whose last runs asked for calls
//! waits there until every result is in, and is then entered again, given them; at the first that applies with a
//! question it waits for standing unanswered, the work waits for the owner's answer, the cell being entered meanwhile
//! only for the owner turning to it and no later cell run (design document `data-and-context`, 32); the question of a
//! cell that is skipped holds nothing;
//! at the first whose preconditions do not hold, or that something new runs and that has reached a limit, the work
//! waits; the first that something new runs is otherwise entered, whether a cell before it or a cell after it wrote
//! what is new (decision the-walk-goes-from-the-first-cell); the rest are passed. A precondition that only a source
//! outside the work can make hold, of a cell a run of which has finished, does not stop the walk at its cell: it
//! holds back the run the walk comes to after it, and the work waits at that cell, for it and for whatever else holds
//! that cell. A work that waits only for what cells write, and in which nothing new runs a cell, nothing is under way
//! and no one is waited for, is stalled: every cell before where it stands was passed and every one after it is held,
//! so no cell will write what it waits for, and it goes on only once a person or a source outside the work writes what
//! runs a cell ([`Decision::Stalled`]). One round of a work is under way at a time: a round of a cell after one the
//! owner turned to, by words or by an answer, is told, once for each version, to hand in what it has now
//! ([`Decision::Hurry`]), or, where it is an act of the engine's, which has nothing to hand in, or a cell that ends the
//! work, whose finish would end it with no later run, is stopped; nothing else begins until it has ended, and what it
//! left undealt with is still new to its cell, which runs again later. A work has ended when a cell that ends it
//! ([`crate::flow::Cell::ends`]) has a run that finished, or its item is cancelled and not reopened since; a work none
//! of whose cells ends it goes on for good, its last cell run again by what is new to it. A reopened work is walked
//! from its records as any other, what its cancel abandoned leaving no record.
//!
//! A pause of the work changes none of this order. It holds back the run the walk comes to, unless one of that run's
//! reasons is the owner's words to the cell since the cell last ran (since the run of its record started, or with no
//! record its first run): a paused work holds everything it would do by itself, still answers the owner's words, and
//! lets nothing else a person writes pass, an answer to a question included: that
//! waits, kept, for the work to be let on, and the cell then runs once for all that was answered. Such a run has its
//! rounds while the work is paused ([`hold`]), and once it has finished what it wrote waits, as anything else does,
//! for the work to be let on.
//!
//! The walk reads whether a slot is free and whether it is the work's turn to check and merge from what the scheduler
//! gives it ([`Room`]): where no slot is free, a cell that takes one waits for it before it runs, a run that answers the
//! owner as much as any other; where it is not the work's turn, a cell that takes the turn waits for it, and the turn is
//! asked after the pause and before the slot.
//!
//! The walk reads the records through their index ([`crate::index`]), built in one pass for each decision, and asks it
//! only for what the rules read: the runs not ended, the halts with no result, the questions with no answer and the one
//! a test of an answer names, each cell's runs since the owner last let it go on or since its last run that went
//! forward, and, for each cell and each block that runs it, the versions written since the cell last dealt with the
//! block. Of a block's versions it reads back from the latest and stops where what is left cannot change the answer, by
//! the order the index sorted them in, never by an order the records are only expected to have. So what it reads grows
//! with what is not settled, not with the work's history; but a cell that never finishes dealing with a block, as a
//! cell whose finish ends the work, or a cell held at a precondition, is read every version of that block at each
//! decision, as the rule says.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use crate::flow::{BlockId, Cell, CellId, Condition, Flow, Test, TestKind, TestName};
use crate::index::{Fin, Index, Indexed, Raw, RunView, RunsRead, Versions};
use crate::meaning::{gives_meaning, says_nothing};
use crate::records::{
    CallsLine, Cause, Finished, HaltId, Halted, Pause, Pauser, Questioned, RecordFault, Records, RunId, Seq, Started,
    Who, Write, cancelled_of, merge_landed_of, merged_outside_of,
};
use crate::room::{Room, Stay, TurnWait, checks_a_lot, stays_before};
use crate::run::{Asking, Hold, Standing, Told};
use crate::shared::Part;

/// What a work does next, with the reason as data (principle decide-purely).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The records cannot be those of a work: nothing is decided on them.
    Fault(RecordFault),
    /// The work has ended.
    Ended(End),
    /// A round of this run is under way: nothing is decided until it ends, unless the work is cancelled or the owner
    /// turns to a cell before it, which tells the round once to hand in what it has ([`Decision::Hurry`]). The run may
    /// have been abandoned already, its round being stopped.
    Busy { cell: CellId, run: RunId },
    /// The work is paused, and what it would do next is run this cell, none of whose reasons is a change of the owner's
    /// words: that run waits for the work to be let on, an answer to the cell's questions
    /// among what it waits with. A cell one of whose reasons is such a change runs as if
    /// the work were not paused, and what begins no run is decided so too: a run at rest goes on, rests or is
    /// abandoned.
    Paused { cell: CellId },
    /// The work's item is on hold or outside the running scope, as the block whose source holds back rounds says by
    /// this value, which is not its default ([`crate::Outsiders::holds_rounds`]), and what it would do next is run this
    /// cell, an agent's or any cell of a work that has begun no round of a cell that takes a slot, none of whose
    /// reasons is a change of the owner's words: that run waits for the work to run again,
    /// an answer to the cell's questions among what it waits with. An act of the engine's of a work that has begun is
    /// not held back, so that a check and a merge under way go on to their end; what begins no run is decided as if the
    /// work were not held back.
    Stopped { cell: CellId, value: String },
    /// The cell runs: why, and the version of each block it reads or may write that the run starts from. The engine
    /// records the run as started with exactly these.
    Run {
        cell: CellId,
        because: Vec<Cause>,
        basis: BTreeMap<BlockId, Option<Seq>>,
    },
    /// The run, which is at rest and waits for nothing, goes on: what its last round returned is taken up, and it
    /// has its next round, which the pause of its work may hold back ([`hold`]). A run whose last round failed is at
    /// rest too, and its next round is that round again.
    GoOn { cell: CellId, run: RunId },
    /// The round under way of this run is told to stop where it is and hand in what it has now, and the walk is taken
    /// again: the owner turned to a cell before the run's, by this version of this block, and that cell is to run
    /// first, once the round has ended. The run is not abandoned: what its round hands in is taken as any return is,
    /// and what it leaves undealt with is still new to its cell. The engine records it ([`Hurried`]) and tells the
    /// round once for a version.
    ///
    /// [`Hurried`]: crate::records::Hurried
    Hurry {
        cell: CellId,
        run: RunId,
        /// The cell before the run's that the owner turned to.
        turned_to: CellId,
        block: BlockId,
        version: Seq,
    },
    /// The run is abandoned, consuming nothing, and the walk is taken again: it is at rest and its cell no longer
    /// applies, or its round under way is an act of the engine's, which cannot be told to hand in what it has, and is
    /// stopped for a cell before it that the owner turned to, or its work was cancelled, when it may have a round under
    /// way, which is stopped.
    Abandon {
        cell: CellId,
        run: RunId,
        because: Abandoning,
    },
    /// The work waits at this cell, for each of these: a person, the outside or the engine can give one of them, or a
    /// call owed to the cell is still to come.
    Wait { at: CellId, on: Vec<Waited> },
    /// The work has not ended and can go on by itself no further: nothing new runs a cell the flow lets run, nothing of
    /// it is under way, and what it waits for, if anything, only cells write, none of which will run. It goes on once a
    /// person or a source outside the work writes what runs a cell; until then it is shown as waiting for the owner,
    /// with these as its reason, worked out again from the records each time it is shown.
    Stalled {
        /// Where it stands: the first cell that applies whose preconditions do not hold, or, where there is none, its
        /// last cell, which nothing new runs.
        at: CellId,
        /// The keys of that cell's preconditions that do not hold, each of which only cells make hold; none where it
        /// stands at its last cell for want of anything new to run it.
        on: Vec<Condition>,
        /// Each cell that writes what the work waits for, in the order of the walk, with why it does not run: a block
        /// that keeps a key of `on` from holding, or, where `on` has none, a block that runs the last cell.
        by: Vec<Stalling>,
    },
}

/// A cell that writes what a stalled work waits for, and why it does not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stalling {
    pub cell: CellId,
    pub why: Unrun,
}

/// Why a cell that writes what a stalled work waits for does not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unrun {
    /// Its condition does not hold: these keys of it.
    Skipped { on: Vec<Condition> },
    /// Nothing new runs it: no block that runs it has a version new to it.
    NothingNew,
    /// It stands at or after the cell the work stands at, whose preconditions hold it and everything after it.
    Held,
}

/// How a work ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum End {
    /// A cell that ends the work, the merge, the conclusion of a study or the delivery of an item, has a run that
    /// finished.
    Merged,
    /// The work's ending act recorded completion without a merge.
    Completed,
    /// Its item was cancelled.
    Cancelled,
    /// Its item was ended as merged by a pull request outside the engine.
    MergedOutside,
}

/// Why a run is abandoned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Abandoning {
    /// Its work was cancelled.
    Cancelled,
    /// Its item was ended as merged by a pull request outside the engine.
    MergedOutside,
    /// The merge request the engine sent for the work landed on main, so that what its run was still to do is no more
    /// than what the work's end lets go of.
    MergeLanded,
    /// Its cell is skipped now, or is no longer in the flow.
    NoLongerApplies,
    /// A new version of this block turned the walk to this cell, and the cell is to run first: the round under way is
    /// stopped, and its cell runs again later. Either the owner turned to a cell before the run's, and the round cannot
    /// be told to hand in what it has (design document `data-and-context`, 35), as where its cell is an act of the
    /// engine's, which has nothing to hand in, or one that ends the work, whose finish would end it with no later run;
    /// or the round is an act of the engine's and the block stops such acts ([`crate::Outsiders::stops_acts`]), new to
    /// the run's own cell or to one before it: what the act was doing was for the version before; or the round is a
    /// lot's check with no verdict yet and the block stops such checks ([`crate::Outsiders::stops_lot_check`]), new
    /// to a cell before it: the work will not merge with that lot.
    Stopped { cell: CellId, block: BlockId },
}

/// What a work waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waited {
    /// The result of a halt the cell's run rests at: from this person, or from the engine where `on` is `None`.
    Halt { halt: HaltId, on: Option<Who> },
    /// A key of the cell's preconditions does not hold: each of these writes a block that keeps it from holding, and
    /// none other can make it hold.
    Precondition { on: Condition, by: Vec<Maker> },
    /// A cell after this one has sent it back, this many times in a row, and so would the next run be: the owner
    /// lets it go on or cancels the work. `by` is the sender whose row reached the limit.
    Limit { runs: u32, by: CellId },
    /// Another paid delivery needs the owner or overseer to let this exchange go on.
    Exchange { runs: u32, wait: crate::ExchangeWait },
    /// The cell's last runs, this many in a row, each asked for calls and dealt with nothing, no call among them a
    /// request that was new, nor a verified disposition made, nor, of a cell that may change the work, a tree of the
    /// branch new to them had, and it would be entered again for their results: the owner lets it go on or cancels the
    /// work.
    Calls { runs: u32 },
    /// The cell's last returns, this many in a row, each asked for no call and left every one of these blocks, which
    /// run it, undealt with at the version the next run would start from, and nothing new has come to the cell: it
    /// would be entered again for what it was told and left. The owner lets it go on or cancels the work.
    Left { blocks: Vec<BlockId>, runs: u32 },
    /// A free slot: the cell takes one, and as many rounds that take one are under way as the engine has slots. The
    /// engine gives it the first that comes free, in its order.
    Slot,
    /// The turn of the work's project: the cell takes it, and another work of the project holds it, or is before this
    /// one in the queue for it: whose it is, and since when the work has wanted it, as the room says. The engine gives
    /// it to the work first in the queue once the work that holds it lets go.
    Turn(TurnWait),
    /// The owner's answer to the latest version of this question, which the cell waits for: one it asked with
    /// `waits`, or one it named.
    Answer { question: String },
    /// A precondition does not hold, and only this run's cell can make it hold, which it does not before the source
    /// outside the work writes a new version of a block that runs it: the run said that what it wrote, this block among
    /// it, waits for that (the run's `waits_for`), and none has come yet.
    Outside { source: String, run: RunId, block: BlockId },
    /// The work stands at its last cell, which nothing new runs, and a new version of this block, which runs it, is
    /// what it waits for: each of these can write one, a person or a source outside the work among them, and a cell
    /// among them writes one only where it runs, which it does not.
    New { block: BlockId, by: Vec<Maker> },
    /// The work has not begun: the cell at which it stands has never run and none of the blocks that run it has a
    /// version, and a person or a source outside the work writes this one, `by`; its first version is owed by whoever
    /// made the item. Nothing the cells before it write is waited for, and nothing here is the owner's to rule on.
    First { block: BlockId, by: Vec<Maker> },
    /// The cell gathers what is new to it ([`crate::flow::Gathers`]): every block new to it is one it gathers, fewer of
    /// their versions are new than its count, `gathered` of them, the earliest at the place `since`, and the engine has
    /// not found that one waited long enough. The engine gives it: once the earliest has waited as long as the cell's
    /// file says, it records that ([`crate::records::Gathered`]) and the cell runs; a version that brings the count up,
    /// or anything else new to the cell, runs it at once.
    Gathering { since: Seq, gathered: u32 },
}

/// Who can make a precondition hold, by writing a block its test reads: the flow says who writes each block.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Maker {
    /// The owner, as people write the block.
    Owner,
    /// This source outside the work, such as the items the work depends on as they end.
    Outside { source: String },
    /// The cell, by what its next run writes.
    Cell { cell: CellId },
}

/// What the work does next, were nothing outside its records to hold it back ([`Room::FREE`]).
pub fn decide(flow: &Flow, records: &Records) -> Decision {
    decide_in(flow, records, Room::FREE)
}

/// How a work on these records ended, as the walk reads an end, by the cells of its flow that end a work alone,
/// `ending`: merged, where one of those cells has a run that finished; else, where no run of the work is open and no
/// round of it is under way, a round being stopped included, merged where a merge request the engine sent landed, else
/// cancelled or merged outside the engine, whichever stands; none where it has not ended. So a work that ended is read
/// as ended from its records and the cells of its flow that end a work, whatever else that flow holds, and nothing of
/// it is running (decisions a-work-that-ended-stays-on-its-version,
/// a-work-is-ended-only-when-no-round-of-it-is-under-way and a-landed-merge-ends-the-work-as-merged). With no cell that
/// ends it, a work ends only by its cancel or its merge outside the engine.
pub fn ended(ending: &[CellId], records: &Records) -> Option<End> {
    ended_with(ending, &[], records)
}

pub fn ended_with(ending: &[CellId], completing: &[CellId], records: &Records) -> Option<End> {
    records.with_index(|index, _, _| ended_in(ending, completing, &RunsRead::new(records, index)))
}

/// How the work ended ([`ended`]), read through where its runs are, as the records stand or as they stood before a
/// place.
pub(crate) fn ended_in(ending: &[CellId], completing: &[CellId], ix: &RunsRead<'_>) -> Option<End> {
    if ending
        .iter()
        .any(|cell| !completing.contains(cell) && ix.ended_here(cell))
    {
        return Some(End::Merged);
    }
    if ix.open().next().is_some() {
        return None;
    }
    // Only a work that was stopped, or whose merge landed, is asked whether a round of it is still under way: it has
    // ended once the round being stopped, or the merge round that is to return, has. A merge round that returned
    // finishing nothing leaves the work merged all the same: the merge is on main.
    if ix.any_unended() {
        return None;
    }
    ix.merge_landed()
        .map(|_| End::Merged)
        .or_else(|| stopped_as(ix.cancelled(), ix.merged_outside().map(|outside| outside.at)))
        .or_else(|| {
            completing
                .iter()
                .any(|cell| ix.ended_here(cell))
                .then_some(End::Completed)
        })
}

/// How a work on these records that a person stopped from outside, and a round of which is still under way, ends once
/// that round has come back; none where it was not stopped, or no round of it is under way. Until then it has not ended
/// ([`ended`]), and what would hold back nothing of an ended work holds back nothing of it. Whether a round is under
/// way is read of the runs the index kept of the records finds with one.
pub fn stopping(records: &Records) -> Option<End> {
    let outside = records.merged_outside().map(|outside| outside.at);
    let under_way = || records.with_index(|index, _, _| RunsRead::new(records, index).any_unended());
    stopped_as(records.cancelled(), outside).filter(|_| under_way())
}

/// How the work ends where it was stopped from outside, its cancel that stands and its merge outside the engine being
/// at these places: by the one that stands. A cancel stands only where no merge outside the engine came after it, and
/// none is made after one.
fn stopped_as(cancelled: Option<Seq>, outside: Option<Seq>) -> Option<End> {
    match (cancelled, outside) {
        (_, Some(outside)) if cancelled.is_none_or(|cancel| cancel < outside) => Some(End::MergedOutside),
        (Some(_), _) => Some(End::Cancelled),
        _ => None,
    }
}

/// Where a work on these records that ended as `end` says ended: at its cancel that stands, at its end as merged by a
/// pull request outside the engine, or at its merge's finish, the last finish of all; where the merge landed, at the
/// latest of that, the landing and the ends of the rounds and of the runs after it, so that nothing the failure of the
/// merge round added, nor what a cell before the merge did on records kept before a landed merge ended a work, is read
/// as after the end; none where the records hold no such entry. The engine lets go of what the work holds outside from
/// there, and the page says when the work ended by the time of it. Read as [`ended_at_before`] reads it with no place.
pub fn ended_at(end: End, records: &Records) -> Option<Seq> {
    ended_at_before(end, records, None)
}

/// Where a work that ended as `end` says ended ([`ended_at`]), on the records as they stood before the place `before`,
/// or as they stand where none is given: read through the index kept of them where it can read them so
/// ([`read_then`]), of each list the last entry read, found up to a place by halving; else on the records whole, or on
/// a copy of them with only the entries before the place, every entry of each list it reads.
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn ended_at_before(end: End, records: &Records, before: Option<Seq>) -> Option<Seq> {
    let read = read_then(records, before, |ix| match end {
        End::Cancelled => ix.cancelled(),
        End::MergedOutside => ix.merged_outside().map(|outside| outside.at),
        End::Completed => ix.last_read(&records.finished, |f| f.at).map(|f| f.at),
        End::Merged => {
            let finish = ix.last_read(&records.finished, |f| f.at).map(|f| f.at);
            match ix.merge_landed() {
                Some(landing) => (ix.last_read(&records.returned, |r| r.at).map(|r| r.at))
                    .into_iter()
                    .chain(ix.last_read(&records.abandoned, |a| a.at).map(|a| a.at))
                    .chain(finish)
                    .chain([landing])
                    .max(),
                None => finish,
            }
        }
    });
    // default: records the index cannot read so are read whole, or as a copy of them before the place, as the doc says.
    read.unwrap_or_else(|| match before {
        Some(place) => ended_at_whole(end, &records.before(place)),
        None => ended_at_whole(end, records),
    })
}

/// Where the work ended ([`ended_at`]), read of every entry of each list it reads: of records the index cannot read in
/// the order of their places.
fn ended_at_whole(end: End, records: &Records) -> Option<Seq> {
    match end {
        End::Cancelled => cancelled_of(records),
        End::MergedOutside => merged_outside_of(records).map(|outside| outside.at),
        End::Completed => records.finished.iter().map(|f| f.at).max(),
        End::Merged => {
            let finish = records.finished.iter().map(|f| f.at).max();
            match merge_landed_of(records) {
                Some(landing) => (records.returned.iter())
                    .map(|r| r.at)
                    .chain(records.abandoned.iter().map(|a| a.at))
                    .chain(finish)
                    .chain([landing])
                    .max(),
                None => finish,
            }
        }
    }
}

/// Reads the records as they stood before the place `before`, or as they stand where none is given, through the index
/// kept of them, where it can read them so: where it finds them orderly ([`Index::orderly`]) and their check finds no
/// fault, so that the entries before any place are those of records that went on in order and hold no fault. Gives what
/// `read` gives of them; none where the index cannot, and the reading that asks then reads a copy of the records before
/// the place, or the records as they stand, as it does with no place. A place given is one at which a step of the engine
/// ended, as the place a moment begins at is: inside a step that writes two entries together (a call held: the engine's
/// wait made, the holding written next), a copy of the records is at fault where the records as a whole are not, and
/// the index, which found no fault in them, reads them there as at any other place.
pub(crate) fn read_then<T>(records: &Records, before: Option<Seq>, read: impl FnOnce(Indexed<'_>) -> T) -> Option<T> {
    records.with_index(|index, checked, _| {
        if !index.orderly() || checked.result().is_err() {
            return None;
        }
        let ix = match before {
            Some(before) => Indexed::before(records, index, before),
            None => Indexed::new(records, index),
        };
        Some(read(ix))
    })
}

/// What the work does next, in the room the engine leaves it: where it is not the work's turn a cell that takes the
/// turn waits for it, and where no slot is free a cell that takes one waits for it.
pub fn decide_in(flow: &Flow, records: &Records, room: Room) -> Decision {
    decide_and_count(flow, records, room).0
}

/// What the work does next in the room ([`decide_in`]), on the records as they stood before the place `before`, or as
/// they stand where none is given: read through the index kept of them where it can read them so ([`read_then`]), with
/// no copy, and else on a copy of them with only the entries before the place, which decides as the copy is.
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn decide_before(flow: &Flow, records: &Records, room: Room, before: Option<Seq>) -> Decision {
    let Some(place) = before else {
        return decide_in(flow, records, room);
    };
    let read = decide_indexed_before(flow, records, room, place);
    // default: records the index cannot read before a place are read as a copy of them, as the doc says.
    read.unwrap_or_else(|| decide_in(flow, &records.before(place), room))
}

/// Decides as [`decide_before`] does when the index can read the records at `before`.
pub fn decide_indexed_before(flow: &Flow, records: &Records, room: Room, before: Seq) -> Option<Decision> {
    read_then(records, Some(before), |ix| decide_on(&Walk::new(flow, ix), room))
}

/// What the work does next ([`decide_in`]), with how many entries of the records were read to decide it: those the
/// index kept with them read as it was brought up to them, and those the walk read through it; none where the records
/// are at fault. A test holds by it that a work with a long history is decided on as many entries as one with a short
/// history that ends the same.
#[doc(hidden)]
pub fn decide_and_count(flow: &Flow, records: &Records, room: Room) -> (Decision, u64) {
    records.with_index(|index, checked, caught| {
        if let Err(fault) = checked.result() {
            return (Decision::Fault(fault.clone()), 0);
        }
        let walk = Walk::new(flow, Indexed::new(records, index));
        let decision = decide_on(&walk, room);
        (decision, caught + walk.ix().read())
    })
}

/// What the work does next on a walk already made of its records, which the records are not at fault for: the same as
/// [`decide_in`] on them, for whoever has the walk for another reason as well.
pub(crate) fn decide_on(walk: &Walk<'_>, room: Room) -> Decision {
    let (flow, ix) = (walk.flow, walk.ix());
    let cells = flow.cells();
    if let Some(end) = ended_in(flow.ending(), flow.completing(), ix) {
        return Decision::Ended(end);
    }
    if let Some(stopped) = ix.stopped()
        && let Some(run) = ix.open().next()
    {
        // Nothing of a stopped work goes on: each run that is still open is abandoned, whatever it is doing.
        let outside = ix.merged_outside().is_some_and(|outside| outside.at == stopped);
        return Decision::Abandon {
            cell: run.started.cell.clone(),
            run: run.started.run,
            because: if outside {
                Abandoning::MergedOutside
            } else {
                Abandoning::Cancelled
            },
        };
    }
    // A work whose merge landed has nothing more to run: each run of it that is open with no round under way is
    // abandoned, and its calls are withdrawn with it. A round under way is the merge round, which is left to return.
    if ix.merge_landed().is_some()
        && let Some(run) = ix.open().find(|r| r.at_rest())
    {
        return Decision::Abandon {
            cell: run.started.cell.clone(),
            run: run.started.run,
            because: Abandoning::MergeLanded,
        };
    }
    // One round of a work at a time: a round being stopped is under way until it has ended, and nothing else begins.
    if let Some(run) = ix.unended().find(|r| !r.open()) {
        return Decision::Busy {
            cell: run.started.cell.clone(),
            run: run.started.run,
        };
    }
    // A round under way is dealt with only for a cell before it that the owner turned to, and, of an act of the
    // engine's, for a new version of a block that stops it.
    if let Some(run) = ix.open().find(|r| r.under_way()) {
        if let Some((cell, block)) = walk.restarting(&run) {
            return Decision::Abandon {
                cell: run.started.cell.clone(),
                run: run.started.run,
                because: Abandoning::Stopped { cell, block },
            };
        }
        if let Some((turned_to, block, version)) = walk.stopping(&run) {
            // An agent's round is told to hand in what it has, and its cell runs again later, whether or not it takes
            // a slot and wherever it stands in the order. An act of the engine's has nothing to be told, and the finish
            // of a cell that ends the work would end it, with no later run: each is stopped.
            let tells = (walk.flow.place(&run.started.cell)).is_some_and(|i| cells[i].agent && !cells[i].ends);
            if !tells {
                return Decision::Abandon {
                    cell: run.started.cell.clone(),
                    run: run.started.run,
                    because: Abandoning::Stopped { cell: turned_to, block },
                };
            }
            let told = (ix.hurried_of(run.started.run)).any(|h| h.block == block && h.version == version);
            if !told {
                return Decision::Hurry {
                    cell: run.started.cell.clone(),
                    run: run.started.run,
                    turned_to,
                    block,
                    version,
                };
            }
        }
        return Decision::Busy {
            cell: run.started.cell.clone(),
            run: run.started.run,
        };
    }
    // A run at rest of a cell that no longer applies is abandoned before anything else: its next round, or the answer
    // to its call, would be for nothing.
    for run in ix.open().filter(|r| r.at_rest()) {
        if (walk.flow.place(&run.started.cell)).is_none_or(|i| !walk.applies(i)) {
            return Decision::Abandon {
                cell: run.started.cell.clone(),
                run: run.started.run,
                because: Abandoning::NoLongerApplies,
            };
        }
        if let Some(block) = walk.superseded_completion(&run) {
            let cell = run.started.cell.clone();
            return Decision::Abandon {
                cell: cell.clone(),
                run: run.started.run,
                because: Abandoning::Stopped { cell, block },
            };
        }
    }
    // What only a source outside the work can make hold, of the cells passed, which holds back whatever the walk comes
    // to after them.
    let mut held: Vec<Waited> = Vec::new();
    // The exchanges at their limit whose messages alone were new to the cells passed, with the first of those cells:
    // the walk goes on past them, to work that does not wait for them.
    let mut withheld: Option<(CellId, Vec<Waited>)> = None;
    for (i, cell) in cells.iter().enumerate() {
        // A cell that is skipped holds nothing, its questions included: nothing runs it to take the answer.
        if !walk.applies(i) {
            continue;
        }
        // Nothing takes the turn or ends the work while a message waits: the work waits where the message does.
        if let Some(waiting) = &withheld
            && (cell.turn || flow.ending().contains(&cell.id))
            && walk.comes_to(i)
        {
            return waits_at(waiting, &held);
        }
        let (gates, outside) = walk.unmet(i);
        for waited in outside {
            if !held.contains(&waited) {
                held.push(waited);
            }
        }
        // Every wait from here on says what holds the cell back and what holds back the work as well.
        let wait = |mut on: Vec<Waited>| {
            for waited in &held {
                if !on.contains(waited) {
                    on.push(waited.clone());
                }
            }
            with_withheld(walk.waiting(i, on), withheld.as_ref(), &held)
        };
        if let Some(run) = ix.open().find(|r| r.at_rest() && r.started.cell == cell.id) {
            let mut on = walk.open_calls(&run);
            on.extend(gates);
            if !on.is_empty() || !held.is_empty() {
                return wait(on);
            }
            return Decision::GoOn {
                cell: cell.id.clone(),
                run: run.started.run,
            };
        }
        // A question the cell waits for holds the work at the cell until it is answered, and the results of its calls
        // until they are in: the cell is entered meanwhile only for the owner turning to it, and no later cell runs.
        let (mut because, mut on) = walk.entering(i);
        // The limit of an exchange holds back only a run for messages alone: one that anything else pays for is given
        // them too.
        let messages = flow.line_input(&cell.id, false);
        let alone = because
            .iter()
            .all(|why| matches!(why, Cause::Changed { block, .. } if Some(block) == messages));
        let stopped = alone.then(|| walk.exchange_wait(cell)).flatten();
        if stopped.is_some() {
            because.clear();
        }
        // A precondition that does not hold holds the work at its cell whether or not something new runs the cell: a
        // gate guards what comes after it as much as its own cell.
        on.extend(gates);
        if because.is_empty() {
            match stopped {
                // The message is all the cell has: the work waits for it here only where it would take the turn or
                // end the work, or where nothing after it can go on.
                Some(stopped) if on.is_empty() => {
                    let (_, waits) = withheld.get_or_insert_with(|| (cell.id.clone(), Vec::new()));
                    waits.push(stopped);
                    if let Some(waiting) = &withheld
                        && (cell.turn || flow.ending().contains(&cell.id))
                    {
                        return waits_at(waiting, &held);
                    }
                    continue;
                }
                stopped => on.extend(stopped),
            }
            if on.is_empty() {
                continue;
            }
            return wait(on);
        }
        on.extend(walk.at_limit(cell, &because));
        if !on.is_empty() || !held.is_empty() {
            return wait(on);
        }
        // A pause holds back the run, unless it is for the owner's words to the cell:
        // everything before this is decided whether or not the work is paused.
        if walk.paused() && !walk.for_the_owners_words(i, &because, None) {
            return Decision::Paused { cell: cell.id.clone() };
        }
        // The item's hold or the running scope holds back the run in the same way, but for an act of the engine's of a
        // work that has begun, which goes on to the end of a check and a merge.
        if let Some(value) = walk.stopped_at(i, &because, None) {
            return Decision::Stopped {
                cell: cell.id.clone(),
                value: value.to_string(),
            };
        }
        // A cell that gathers waits for more of what it gathers, or for the engine to find the earliest waited long
        // enough, before it takes the turn or a slot.
        if let Some(gathering) = walk.gathering(i, &because) {
            return wait(vec![gathering]);
        }
        if let Some(turn) = room.turn_at(walk.flow, &cell.id) {
            return wait(vec![Waited::Turn(turn)]);
        }
        if cell.slot && !room.slot {
            return wait(vec![Waited::Slot]);
        }
        return Decision::Run {
            cell: cell.id.clone(),
            because,
            basis: walk.basis(cell),
        };
    }
    match &withheld {
        Some(waiting) => waits_at(waiting, &held),
        None => walk.stalled_at_the_end(),
    }
}

/// The work waiting, at the first cell passed with a message at its exchange's limit, for each such exchange to be let
/// go on, and for what else holds it back.
fn waits_at((at, waits): &(CellId, Vec<Waited>), held: &[Waited]) -> Decision {
    let mut on = waits.clone();
    on.extend(held.iter().filter(|waited| !waits.contains(waited)).cloned());
    Decision::Wait { at: at.clone(), on }
}

/// A wait the walk came to after passing messages at their exchanges' limits, naming those exchanges too where a person
/// or a source outside the work is waited for, so that they can be let go on; where it would be a stall, the messages
/// are what can still move the work, and it waits for them. A wait that passes by itself, for a call, a slot, the turn or
/// more to gather, is left as it is.
fn with_withheld(decision: Decision, withheld: Option<&(CellId, Vec<Waited>)>, held: &[Waited]) -> Decision {
    let Some(waiting) = withheld else {
        return decision;
    };
    match decision {
        Decision::Wait { at, mut on } => {
            let by_itself = |waited: &Waited| {
                matches!(
                    waited,
                    Waited::Halt { on: None, .. } | Waited::Turn(_) | Waited::Slot | Waited::Gathering { .. }
                )
            };
            if !on.iter().all(by_itself) {
                on.extend(waiting.1.iter().cloned());
            }
            Decision::Wait { at, on }
        }
        Decision::Stalled { .. } => waits_at(waiting, held),
        other => other,
    }
}

/// How [`stuck_blocks`] reads the work's questions, as they will stand once the return under check is taken.
#[derive(Clone, Copy, Debug, Default)]
pub struct AsTaken<'a> {
    /// The questions the return writes: one asked as not waited for, or withdrawn, holds nothing.
    pub questions: &'a [Asking],
    /// The block of the questions' standing, with the value it says once every question has its answer, which it is
    /// read as saying; none where the flow has no such block.
    pub answered: Option<(&'a BlockId, &'a str)>,
}

/// The blocks of the run's cell that would let the work go on, where it could not go on with the run finished as it is
/// given: it deals with these blocks and writes these. The walk is taken on the records with that finish added, and where
/// it leaves the work waiting for what cells write (`leaves_to_cells`), each block the cell may write that is none of the
/// cell's dialogues, none that runs the cell itself and that holds nothing as this finish leaves it (written by it holding
/// nothing, or not written by it and with a current version that holds nothing) is tried: written in turn alone, in
/// place of the finish's own write of it, and, of a choice, with each of its values in turn. Those after which the work is no
/// longer so held are the answer, any one of which will do. Where none does alone, because the work needs several of
/// them, the blocks that are no choice are written all at once, and, where the work then goes on, each is taken away in
/// the order the cell lists them and kept away where the work still goes on: what is left is the answer, all of which
/// are needed.
/// None where the work is not held so, or where no block of the cell would let it go on: that stall is the flow's,
/// which a return of this cell cannot mend. `choices` are the blocks that are choices with their values.
///
/// The walk reads the work as no question not waited for stands in its way, as it does at a cell's first asking, before
/// that asking is recorded ([`AsTaken`]). A question not waited for lets the work go on by its recommendation, so what
/// waits on such a question alone is no way for the work to go on.
pub fn stuck_blocks(
    flow: &Flow,
    records: &Records,
    run: RunId,
    dealt_with: &[BlockId],
    writes: &[Write],
    taken: AsTaken<'_>,
    choices: &BTreeMap<BlockId, Vec<String>>,
) -> Vec<BlockId> {
    // A question the return asks as not waited for, or withdraws, holds nothing once the return is taken.
    let AsTaken { questions, answered } = taken;
    let unheld: BTreeSet<String> = (questions.iter())
        .filter(|q| q.withdrawn || !q.waits)
        .map(|q| q.name.clone())
        .collect();
    records.with_index(|index, checked, _| {
        let ix = Indexed::new(records, index);
        let Some(cell) = (ix.run(run))
            .and_then(|r| flow.place(&r.started.cell))
            .map(|i| &flow.cells()[i])
        else {
            return Vec::new();
        };
        // The finish is supposed at the place after every entry, and the blocks tried are put into its writes in place of
        // those tried before, so that the walk reads the same records every time but for what is tried, with no copy of
        // them ([`Indexed::supposing`]). Records at fault, or that would be with the finish, decide only their fault,
        // which leaves nothing to cells.
        let mut finish = Finished {
            run,
            at: ix.next_place(),
            writes: writes.to_vec(),
            dealt_with: Some(dealt_with.to_vec()),
            waits_for: None,
            waits_for_questions: None,
        };
        if checked.result().is_err() || finish_fault(&ix, &finish) {
            #[cfg(debug_assertions)]
            {
                crate::index::uncounted(|| {
                    let mut with = records.clone();
                    with.push_finished(finish);
                    assert!(
                        matches!(decide_in(flow, &with, Room::FREE), Decision::Fault(_)),
                        "records found at fault with the finish supposed are not at fault with the finish added"
                    );
                });
            }
            return Vec::new();
        }
        // Whether the work is still held for what cells write, the finish being given these blocks too, each with the value
        // that stands in for it.
        let mut stalled = |extra: &[(&BlockId, Option<&str>)]| {
            // A block tried is written in place of the return's own write of it, which holds nothing.
            finish.writes.clear();
            finish.writes.extend(
                writes
                    .iter()
                    .filter(|w| !extra.iter().any(|(block, _)| **block == w.block))
                    .cloned(),
            );
            finish.writes.extend(extra.iter().map(|(block, value)| Write {
                block: (*block).clone(),
                meaning_unchanged: false,
                value: value.map(str::to_string),
                empty: false,
            }));
            let supposing = Indexed::supposing(records, index, &finish).expect("the run started");
            let decision = decide_on(
                &Walk::new(flow, supposing).supposing_taken(&unheld, answered),
                Room::FREE,
            );
            #[cfg(debug_assertions)]
            {
                crate::index::uncounted(|| {
                    let mut with = records.clone();
                    with.push_finished(finish.clone());
                    let again = with.with_index(|index, _, _| {
                        let walk = Walk::new(flow, Indexed::new(&with, index)).supposing_taken(&unheld, answered);
                        decide_on(&walk, Room::FREE)
                    });
                    assert!(
                        decision == again,
                        "the walk with a finish supposed differs from the walk on the records with the finish added"
                    );
                });
            }
            leaves_to_cells(&decision)
        };
        if !stalled(&[]) {
            return Vec::new();
        }
        let dialogues: Vec<&BlockId> = (cell.dialogues.keys())
            .chain(cell.verdicts.values().map(|v| &v.dialogue))
            .collect();
        // Whether the block holds nothing as the return would leave it: the return writes it holding nothing, or does
        // not write it and its current version holds nothing, or it has none. A block that holds something now is not
        // one the work lacks, whatever it held before.
        let holds_nothing = |block: &BlockId| match writes.iter().find(|w| &w.block == block) {
            Some(write) => write.empty,
            None => (ix.block(block))
                .and_then(|b| b.count().checked_sub(1).map(|k| ix.raw(b, k).empty))
                // default: a block with no version holds nothing, and a block the work was never given is one it lacks.
                .unwrap_or(true),
        };
        let candidates: Vec<&BlockId> = (cell.outputs.iter())
            .filter(|block| !dialogues.contains(block) && !cell.runs_on.contains(*block))
            .filter(|block| holds_nothing(block))
            .collect();
        // A block lets the work go on alone where some value of it does, a block that is no choice having none to give.
        let mut lets_go = |block: &BlockId| -> bool {
            match choices.get(block) {
                Some(values) => values.iter().any(|value| !stalled(&[(block, Some(value.as_str()))])),
                None => !stalled(&[(block, None)]),
            }
        };
        let alone: Vec<BlockId> = (candidates.iter())
            .filter(|block| lets_go(block))
            .map(|block| (**block).clone())
            .collect();
        if !alone.is_empty() {
            return alone;
        }
        let plain: Vec<&BlockId> = (candidates.iter())
            .filter(|block| !choices.contains_key(**block))
            .copied()
            .collect();
        let all: Vec<(&BlockId, Option<&str>)> = plain.iter().map(|block| (*block, None)).collect();
        if plain.len() < 2 || stalled(&all) {
            return Vec::new();
        }
        let mut needed = all;
        for block in &plain {
            let without: Vec<(&BlockId, Option<&str>)> =
                (needed.iter()).filter(|(kept, _)| kept != block).copied().collect();
            if !stalled(&without) {
                needed = without;
            }
        }
        needed.into_iter().map(|(block, _)| block.clone()).collect()
    })
}

/// Whether records with no fault would have one with this finish of an open run added at the place after every entry
/// ([`crate::index::check`]): its run finished or was abandoned before, it writes a block twice, or it names a block as
/// dealt with twice, or one its run was neither given as it began nor put in to it.
fn finish_fault(ix: &Indexed<'_>, finish: &Finished) -> bool {
    let Some(run) = ix.run(finish.run) else {
        return true;
    };
    let mut written = std::collections::BTreeSet::new();
    if !run.open() || !finish.writes.iter().all(|w| written.insert(&w.block)) {
        return true;
    }
    let mut named = std::collections::BTreeSet::new();
    (finish.dealt_with.iter().flatten()).any(|block| {
        let given = run.started.basis.contains_key(block) || ix.put_in_of(finish.run).any(|p| &p.block == block);
        !named.insert(block) || !given
    })
}

/// Whether the work, as this decides, goes no further for want of what cells write: it is stalled with cells to blame,
/// or it waits at a cell for preconditions alone, each of which a cell makes hold and no source outside the work could.
/// The owner may write such a block too, as where a verdict may be ruled on, but nothing the work waits for is on its
/// way: no call, question, limit, slot or turn is among it.
fn leaves_to_cells(decision: &Decision) -> bool {
    match decision {
        Decision::Stalled { by, .. } => !by.is_empty(),
        Decision::Wait { on, .. } => {
            !on.is_empty()
                && on.iter().all(|waited| match waited {
                    Waited::Precondition { by, .. } | Waited::New { by, .. } => {
                        by.iter().any(|m| matches!(m, Maker::Cell { .. }))
                            && !by.iter().any(|m| matches!(m, Maker::Outside { .. }))
                    }
                    _ => false,
                })
        }
        _ => false,
    }
}

/// What the round of the run was told, and how the blocks its cell may write stand now: what its return may name as
/// dealt with, and what it would write over ([`Told`]). `None` where the run never started.
pub fn told(flow: &Flow, records: &Records, run: RunId) -> Option<Told> {
    told_and_count(flow, records, run, None).0
}

/// What the round of the run was told ([`told`]), as the records stood before the place `before`: what [`told`] gives
/// of a copy of them with only the entries before it ([`Records::before`]), which is read with no copy where their index
/// lets them be. `None` where the run had not started by then.
pub fn told_before(flow: &Flow, records: &Records, run: RunId, before: Seq) -> Option<Told> {
    told_and_count(flow, records, run, Some(before)).0
}

/// What the round of the run was told ([`told`]), as the records stand or as they stood before the place `before`, with
/// how many entries of the records were read to say it: those the index kept with them read as it was brought up to
/// them, and those read through it, as the records stand and as they stood when the run began. A test holds by it that
/// what a run was told is read of a long history on as many entries as of a short one. Built with debug assertions, as
/// the tests are, what is read is held to what a copy of the records as they stood gives: a copy before the run began,
/// and before the place where one is given. The copy before the run began is kept with the index kept of the records
/// and made once while that index lives, as the entries before a place it read do not change; a call for another run,
/// or after the index was built anew, makes its own. As they stand, the records are read again through the index this
/// reading holds, which is the index built anew of them: every catch-up of it is held to one built anew (`brought_up`,
/// which this check rests on), and no entry changes in place without emptying it. Of records that hold their lists from
/// a place on ([`Records::hold_from`]), the entries before it are not there to copy, and nothing is held.
#[doc(hidden)]
pub fn told_and_count(flow: &Flow, records: &Records, run: RunId, before: Option<Seq>) -> (Option<Told>, u64) {
    records.with_index(|index, checked, caught| {
        let readable = index.orderly() && checked.result().is_ok();
        let (copy_now, copy_then) = (OnceCell::new(), OnceCell::new());
        let now = match before {
            Some(before) => read_before(records, index, readable, before, &copy_now),
            None => Indexed::new(records, index),
        };
        let walk = Walk::new(flow, now);
        let Some(r) = walk.ix().run(run) else {
            return (None, caught + walk.ix().read());
        };
        let began = Walk::new(flow, read_before(records, index, readable, r.started.at, &copy_then));
        let told = told_on(flow, &walk, &began, &r);
        let read = caught + walk.ix().read() + began.ix().read();
        #[cfg(debug_assertions)]
        if records.holds_every_entry() {
            crate::index::uncounted(|| {
                let copy_now = before.map(|before| {
                    let now = records.before(before);
                    let now_index = Index::of(&now);
                    (now, now_index)
                });
                let walk = match &copy_now {
                    Some((now, now_index)) => Walk::new(flow, Indexed::new(now, now_index)),
                    // default: with no place given, the records are read as they stand, through the index this reading
                    // holds, as the doc says.
                    None => Walk::new(flow, Indexed::new(records, index)),
                };
                let then = checked.copy_before(r.started.at);
                let began = Walk::new(flow, Indexed::new(&then.0, &then.1));
                let copied = walk.ix().run(run).map(|r| told_on(flow, &walk, &began, &r));
                assert!(
                    copied.as_ref() == Some(&told),
                    "what the run was told, read through the index, differs from what a copy of the records gives"
                );
            });
        }
        (Some(told), read)
    })
}

/// The records as they stood before the place `before`: read through their index where `readable` says it lets them
/// be ([`Index::orderly`], with no fault found), and else through a copy of them, which `copy` is made to hold and each
/// entry of which counts as read ([`Indexed::copied`]).
pub(crate) fn read_before<'a>(
    records: &'a Records,
    index: &'a Index,
    readable: bool,
    before: Seq,
    copy: &'a OnceCell<(Records, Index)>,
) -> Indexed<'a> {
    if readable {
        return Indexed::before(records, index, before);
    }
    let (records, index) = copy.get_or_init(|| {
        let copied = records.before(before);
        let index = Index::of(&copied);
        (copied, index)
    });
    Indexed::copied(records, index)
}

/// What the round of the run `r` was told ([`told`]), the walk reading the records as they stand, or stood, and
/// `began` as they stood when the run began.
fn told_on<'a>(flow: &'a Flow, walk: &Walk<'a>, began: &Walk<'a>, r: &RunView<'a>) -> Told {
    let ix = walk.ix();
    let run = r.started.run;
    let cell = flow.place(&r.started.cell).map(|i| &flow.cells()[i]);
    let mut ran_by: Vec<BlockId> = Vec::new();
    for cause in &r.started.because {
        match cause {
            Cause::Changed { block, .. } => ran_by.push(block.clone()),
            // A run started before the walk chose by what is new was run by every block it began from that ran its
            // cell.
            Cause::NoRecord => ran_by.extend(
                (r.started.basis.keys())
                    .filter(|b| cell.is_some_and(|c| c.runs_on.contains(b)))
                    .cloned(),
            ),
            Cause::Results { .. } => {}
        }
    }
    // A version put in runs the round only where its block runs the cell, as the owner's words do; one of a block the
    // cell writes, put in so that the round does not write over it, is told of and runs nothing (design document
    // `data-and-context`, 12).
    for p in ix.put_in_of(run) {
        if cell.is_some_and(|c| c.runs_on.contains(&p.block)) && !ran_by.contains(&p.block) {
            ran_by.push(p.block.clone());
        }
    }
    // A round entered while its cell is owed results answers the owner, and the cell goes on waiting (design document
    // `data-and-context`, 40, 42).
    let given: &[HaltId] = (r.started.because.iter())
        .find_map(|cause| match cause {
            Cause::Results { halts: calls } => Some(calls.as_slice()),
            _ => None,
        })
        // default: a run with no cell in the flow has no runs-on, a run with no results cause has no calls given, and a
        // run that never started gives none (the doc).
        .unwrap_or(&[]);
    // Of the dialogues the cell holds as the maker, each in which a point was new to it as its run began, while the
    // dialogue was open: a version written since the one the cell consumed by a run of the other side, a cell that
    // holds the dialogue as no maker; open while the verdict the flow pairs with the dialogue does not pass, or, of a
    // doubt, which has none, while its latest version is the other side's (design document `data-and-context`, 41).
    // Another maker's answer is no point.
    let maker =
        |id: &CellId, block: &BlockId| (flow.place(id)).is_some_and(|i| flow.cells()[i].dialogues.contains_key(block));
    let other_side = |v: &Raw<'_>, block: &BlockId| {
        (v.by.and_then(|run| began.ix().run(run))).is_some_and(|w| !maker(&w.started.cell, block))
    };
    let points = (r.started.because.iter())
        .filter_map(|cause| match cause {
            Cause::Changed { block, was, .. } if maker(&r.started.cell, block) => Some((block, *was)),
            _ => None,
        })
        .filter(|&(block, was)| {
            let point = began.ix().block(block).is_some_and(|b| {
                (0..b.count())
                    .rev()
                    .map(|k| (k, began.ix().raw(b, k)))
                    .take_while(|(_, v)| Some(v.at) > was)
                    .any(|(k, v)| !began.ruled(block, &v) && other_side(&v, block) && began.changes(block, b, k))
            });
            let paired = (flow.cells().iter())
                .flat_map(|c| &c.verdicts)
                .find(|(_, of)| &of.dialogue == block);
            let open = match paired {
                Some((verdict, of)) => began.current(verdict).and_then(|v| v.value) == Some(of.fails.as_str()),
                None => began.current(block).is_some_and(|v| other_side(&v, block)),
            };
            point && open
        })
        .map(|(block, _)| block.clone())
        .collect();
    // Of the dialogues the cell judges in, each in which it was woken as its run began: by a version of the dialogue
    // new to it, which none but the other side writes besides it, an answer; or by a change of what it judges (41).
    let woken_to_judge = (cell.into_iter())
        .flat_map(|c| c.verdicts.values().map(move |of| (c, &of.dialogue)))
        .filter(|&(c, dialogue)| {
            let judged = c.judges.get(dialogue);
            (r.started.because.iter()).any(|cause| {
                matches!(cause, Cause::Changed { block, .. }
                if block == dialogue || judged.is_some_and(|j| j.contains(block)))
            })
        })
        .map(|(_, dialogue)| dialogue.clone())
        .collect();
    // And one entered while its cell waited for the answer to a question (36): as the work stood when the run began,
    // which is what its round was entered for, whatever is answered while it runs.
    let place = flow.place(&r.started.cell);
    let owes = place.is_some_and(|i| walk.owed(i).0.iter().any(|c| !given.contains(c)));
    // A wait for a question by its name ends with a run that new input released and that does not name it again, so
    // such a run is held to everything.
    let waits = owes
        || place.is_some_and(|i| {
            let id = &flow.cells()[i].id;
            began.applies(i)
                && (!began.ix().held(id).is_empty()
                    || (walk.keeps_waits(r.started) && !began.named_waits(id).is_empty()))
        });
    // The round was given, after it began, a version of a block the owner writes to turn to a cell, which does not run
    // its own cell: it was told to hand in what it has now.
    let began_at = ix.last_round(run);
    let hurried = ix.put_in_of(run).any(|p| {
        Some(p.at) > began_at && flow.interrupts(&p.block) && !cell.is_some_and(|c| c.runs_on.contains(&p.block))
    });
    let outputs = (cell.into_iter().flat_map(|c| &c.outputs))
        .map(|block| {
            let latest = walk.current(block);
            let meaning = walk.latest_meaning(block);
            let told = ix.told(r, block);
            // The round saw the meaning of the latest version where the version it was told of has it.
            let saw = told
                .and_then(|at| {
                    let b = ix.block(block)?;
                    let k = ix.first_at(b, at, b.count())?;
                    Some(walk.meanings.meaning(block, b, k))
                })
                .is_some_and(|m| latest.is_some() && m == meaning);
            let standing = Standing {
                told,
                latest: latest.map(|v| v.at),
                saw,
                value: latest.and_then(|v| v.value).map(str::to_string),
                empty: latest.is_some_and(|v| v.empty),
                added: flow.adds_entries(block),
            };
            (block.clone(), standing)
        })
        .collect();
    // The questions that stand unanswered, which a return may leave to be answered: a question a return names is
    // looked up by its name as it is checked ([`crate::run::Requires::asked`]).
    let questions = (ix.unanswered_questions().into_iter())
        .map(|(name, q)| (name.to_string(), crate::questions::asked_of(flow, &r.started.cell, q)))
        .collect();
    let unanswered_as_began = (began.ix().unanswered_questions().into_iter())
        .map(|(name, _)| name.to_string())
        .collect();
    // Held back as the run began, and since, by the engine's pause, the item's hold or the running scope, and run by
    // the owner's messages to its line, which is all such a work lets run then: the round
    // replies to them and changes nothing (decision a-held-back-work-holds-an-answer-and-answers-messages).
    let held_back_for_messages =
        began_while_held_back(walk.held_back_since(), r.started.at) && ran_by.iter().any(|b| flow.is_words(b));
    Told {
        owner_messages: flow.line_input(&r.started.cell, true).cloned(),
        agent_messages: flow.line_input(&r.started.cell, false).cloned(),
        held_back_for_messages,
        ran_by,
        points,
        woken_to_judge,
        outputs,
        waits,
        owes,
        hurried,
        questions,
        unanswered_as_began,
    }
}

/// The receiver among the cells on a line. A cell must have run and still meet its condition and
/// preconditions. Prefer an open run, then a cell waiting for an answer or a call, then the last run.
/// This reads only the line, so choosing a receiver never needs to make a scheduling decision.
pub fn reached(flow: &Flow, records: &Records, cells: &[CellId]) -> Option<CellId> {
    records.with_index(|index, _, _| Walk::new(flow, Indexed::new(records, index)).reached(cells))
}

/// Whether the cell's condition is met now, so that what runs it would run it; false of a cell the flow does not
/// have.
pub fn applies(flow: &Flow, records: &Records, cell: &CellId) -> bool {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        flow.place(cell).is_some_and(|i| walk.applies(i))
    })
}

/// Of each cell that does not apply now, the keys of its condition that do not hold, which keep it from applying; a
/// cell that applies has none. All of them are worked out in one walk of the records.
pub fn skipped(flow: &Flow, records: &Records) -> BTreeMap<CellId, Vec<Condition>> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        (flow.cells().iter().enumerate())
            .map(|(i, cell)| (cell.id.clone(), walk.skipped_on(i)))
            .filter(|(_, on)| !on.is_empty())
            .collect()
    })
}

/// The blocks that keep this key of the cell's preconditions from holding now, by the value each has: a write of any of
/// them can make it hold. None where it holds, or where the flow has no such cell.
pub fn keeping(flow: &Flow, records: &Records, cell: &CellId, key: &Condition) -> Vec<BlockId> {
    records.with_index(|index, _, _| keeping_on(&Walk::new(flow, Indexed::new(records, index)), cell, key))
}

/// What keeps the cell from running by the condition ([`keeping`]), on the records as they stood before the place
/// `before`, or as they stand where none is given: read through the index kept of them where it can read them so
/// ([`read_then`]), and else on a copy of them with only the entries before the place.
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn keeping_before(
    flow: &Flow,
    records: &Records,
    cell: &CellId,
    key: &Condition,
    before: Option<Seq>,
) -> Vec<BlockId> {
    let Some(place) = before else {
        return keeping(flow, records, cell, key);
    };
    let read = keeping_indexed_before(flow, records, cell, key, place);
    // default: records the index cannot read before a place are read as a copy of them, as the doc says.
    read.unwrap_or_else(|| keeping(flow, &records.before(place), cell, key))
}

/// Finds what keeps the condition from holding as [`keeping_before`] does when the index can read `before`.
pub fn keeping_indexed_before(
    flow: &Flow,
    records: &Records,
    cell: &CellId,
    key: &Condition,
    before: Seq,
) -> Option<Vec<BlockId>> {
    read_then(records, Some(before), |ix| keeping_on(&Walk::new(flow, ix), cell, key))
}

/// What keeps the cell from running by the condition, on a walk of the records.
fn keeping_on(walk: &Walk<'_>, cell: &CellId, key: &Condition) -> Vec<BlockId> {
    // default: a cell the flow does not have keeps nothing, as the doc says.
    (walk.flow.place(cell)).map_or_else(Vec::new, |i| walk.keeping(key, i).into_iter().cloned().collect())
}

/// A cell that judges what a cell's preconditions wait on, by a block that runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judge {
    pub cell: CellId,
    /// The version of the block it consumed: the latest a run of it that dealt with the block was told of; `None`
    /// where none did.
    pub consumed: Option<Seq>,
}

/// Of each cell that writes a block the preconditions of the cell `of` read, that the block `by` runs and that applies
/// now, in the order of the walk, the version of `by` it consumed: what the check before the merge holds the work's
/// head to, the judges being found by the flow's graph alone. None where the flow has no cell `of`.
pub fn judges(flow: &Flow, records: &Records, of: &CellId, by: &BlockId) -> Vec<Judge> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        let Some(i) = flow.place(of) else {
            return Vec::new();
        };
        let mut read: Vec<&BlockId> = Vec::new();
        for key in &flow.cells()[i].requires {
            match key {
                Condition::Is { block, .. } => read.push(block),
                Condition::Test(name) => read.extend(flow.tests().get(name).into_iter().flat_map(|t| &t.reads)),
            }
        }
        (flow.cells().iter().enumerate())
            .filter(|(j, cell)| {
                cell.runs_on.contains(by) && read.iter().any(|b| cell.outputs.contains(b)) && walk.applies(*j)
            })
            .map(|(_, cell)| Judge {
                cell: cell.id.clone(),
                consumed: walk.consumed(&cell.id, by),
            })
            .collect()
    })
}

/// Of each cell that applies now and is owed the results of calls, those calls, in the order they were made: those its
/// runs asked for, as their returns were taken, that no run of it that finished since was given. A cell that is skipped
/// now waits for nothing: it is entered for them only if it applies again.
pub fn owed(flow: &Flow, records: &Records) -> BTreeMap<CellId, Vec<HaltId>> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        (0..flow.cells().len())
            .filter(|&i| walk.applies(i))
            .filter_map(|i| {
                let (calls, _) = walk.owed(i);
                (!calls.is_empty()).then(|| (flow.cells()[i].id.clone(), calls))
            })
            .collect()
    })
}

/// The blocks that run the cell and have a version new to it now, in the order the cell names them, for which the walk
/// enters it again once nothing holds it back; none where the flow has no such cell, or where it is skipped now.
pub fn new_to(flow: &Flow, records: &Records, cell: &CellId) -> Vec<BlockId> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        let Some(i) = flow.place(cell).filter(|&i| walk.applies(i)) else {
            return Vec::new();
        };
        (walk.needs(i).into_iter())
            .filter_map(|cause| match cause {
                Cause::Changed { block, .. } => Some(block),
                Cause::NoRecord | Cause::Results { .. } => None,
            })
            .collect()
    })
}

/// What makes a completion's final check obsolete.
pub enum CompletionInvalidated {
    /// This watched block has a newer meaning than the one the run used.
    Input(BlockId),
    /// The cell no longer applies or one of its preconditions no longer holds.
    Conditions,
}

/// The questions a run's cell waits for by name once the run finishes, where its return named these and asked
/// `asked_here`: the engine keeps them with the finish, as it judged them then. Those the return named; where it left them
/// out and the run was entered while its cell waited, those that stood before it; none otherwise. Of either, only those
/// with no answer: a question answered holds nothing, and a run that names one is not waiting.
pub fn standing_waits(
    flow: &Flow,
    records: &Records,
    run: RunId,
    named: Option<Vec<String>>,
    asked_here: &[Asking],
) -> Option<Vec<String>> {
    // A question the return asks is recorded after the finish, and one it asks anew has no answer by then.
    let asked = |name: &str| asked_here.iter().any(|q| !q.withdrawn && q.name == name);
    let withdrawn = |name: &str| asked_here.iter().any(|q| q.withdrawn && q.name == name);
    let unanswered =
        |name: &String| asked(name) || (!withdrawn(name) && records.standing_of(name).is_some_and(|q| q.unanswered()));
    if let Some(named) = named {
        return Some(named.into_iter().filter(unanswered).collect());
    }
    let before = records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        let run = walk.ix().run(run)?;
        if !walk.keeps_waits(run.started) {
            return None;
        }
        let before = walk.ix().finished_of(&run.started.cell).next_back()?;
        before.finish.waits_for_questions.clone()
    })?;
    let standing: Vec<String> = before.into_iter().filter(unanswered).collect();
    (!standing.is_empty()).then_some(standing)
}

/// Check whether a completion's declared inputs still authorize finishing its run.
pub fn check_completion_finish(flow: &Flow, records: &Records, run: RunId) -> Result<(), CompletionInvalidated> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        let Some(run) = walk.ix().run(run) else {
            return Err(CompletionInvalidated::Conditions);
        };
        if let Some(block) = walk.superseded_completion(&run) {
            return Err(CompletionInvalidated::Input(block));
        }
        if !flow
            .place(&run.started.cell)
            .is_some_and(|i| walk.applies(i) && walk.unmet(i).0.is_empty())
        {
            return Err(CompletionInvalidated::Conditions);
        }
        Ok(())
    })
}

/// Whether the version written at `at` was new input to the cell as soon as it was written, even if something held
/// the cell's round back. Finds the version and reads the cell's inputs through the index. None where the index cannot
/// read the records at the write.
pub fn input_is_new_indexed_at(
    flow: &Flow,
    records: &Records,
    cell: &CellId,
    block: &BlockId,
    at: Seq,
) -> Option<bool> {
    read_then(records, Some(Seq(at.0 + 1)), |ix| {
        let walk = Walk::new(flow, ix);
        if !flow
            .place(cell)
            .is_some_and(|i| flow.cells()[i].runs_on.contains(block) && walk.applies(i))
        {
            return false;
        }
        walk.ix().block(block).is_some_and(|versions| {
            let last = versions.count() - 1;
            let version = walk.ix().raw(versions, last);
            version.at == at
                && Some(at) > walk.consumed(cell, block)
                && walk.changes_for(cell, block, versions, last, &version)
        })
    })
}

/// What the pause of the work holds back of the run's rounds: nothing where the work is not paused; where it is, of a
/// run one of whose reasons was a change of the owner's words, only the round after one that
/// failed for which the engine paused the work, so that the owner sees why first, and nothing where the engine paused
/// it for none of the run's rounds since its last began; and every round of any other run.
pub fn hold(flow: &Flow, records: &Records, run: RunId) -> Hold {
    hold_in(flow, records, run, Room::FREE)
}

/// What holds back the run's rounds in the room the engine leaves the work: every round, where its cell takes the turn
/// and it is not the work's, or takes a slot and none is free; otherwise what the pause of the work would hold back
/// ([`hold`]), where the work is paused.
pub fn hold_in(flow: &Flow, records: &Records, run: RunId, room: Room) -> Hold {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        let Some(r) = walk.ix().run(run) else {
            return Hold::Rounds;
        };
        if room.turn_at(flow, &r.started.cell).is_some() {
            return Hold::Rounds;
        }
        if !room.slot && (flow.place(&r.started.cell)).is_none_or(|i| flow.cells()[i].slot) {
            return Hold::Rounds;
        }
        // The item's hold or the running scope holds back every round of a run it would not let begin.
        let stopped = match flow.place(&r.started.cell) {
            Some(i) => (walk.stopped_at(i, &r.started.because, Some(r.started.at))).is_some(),
            None => walk.stop_value().is_some(),
        };
        if stopped {
            return Hold::Rounds;
        }
        if !walk.paused() {
            return Hold::Nothing;
        }
        match flow.place(&r.started.cell) {
            Some(i) if walk.for_the_owners_words(i, &r.started.because, Some(r.started.at)) => {
                if walk.paused_by_its_failure(&r) {
                    Hold::Retry
                } else {
                    Hold::Nothing
                }
            }
            _ => Hold::Rounds,
        }
    })
}

/// The value of the block whose source holds back the work's rounds, where it holds them back now: its value is not
/// its default ([`crate::Outsiders::holds_rounds`]). None where the flow has no such block, or its value is its
/// default. Whether it holds back a given run is [`Decision::Stopped`] and [`hold_in`].
pub fn stop_value(flow: &Flow, records: &Records) -> Option<String> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        walk.stop_value().map(str::to_string)
    })
}

/// Whether a hold of the work's item, or the running scope, keeps a round of the cell from beginning: an act of the
/// engine's own of a work that has begun goes on to the end of its check and merge.
pub fn hold_keeps(flow: &Flow, records: &Records, cell: &CellId) -> bool {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        flow.place(cell).is_some_and(|i| walk.keeps(i))
    })
}

/// The value of the block whose source holds back the work's rounds, where it would hold back a round of the cell begun
/// now for anything but the owner's words to the cell ([`Decision::Stopped`]): what keeps the
/// cell from its next round once what it waits for has come. None where the flow has no such block, its value is its
/// default, the flow has no such cell, or the cell is one the block lets go on, as an act of the engine's of a work that
/// has begun, or a cell that takes the turn of a work that stood in its project's queue as the block came to hold it.
pub fn stops_at(flow: &Flow, records: &Records, cell: &CellId) -> Option<String> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        let i = flow.place(cell)?;
        walk.stopped_at(i, &[], None).map(str::to_string)
    })
}

/// Whether the work stood in its project's queue to check and merge as the block whose source holds back its rounds
/// came to hold them back, which it holds them back still: such a work finishes in the queue, its cells that take the
/// turn still beginning (decision `a-project-checks-and-merges-a-lot-at-a-time`).
pub fn queued_as_stopped(flow: &Flow, records: &Records) -> bool {
    records.with_index(|index, _, _| Walk::new(flow, Indexed::new(records, index)).queued_as_stopped())
}

/// The place of the version of the block whose source holds back the work's rounds from which it has had its value now
/// without a break: since when the work has run, or been held back as it is. None where the flow has no such block, or
/// it has no version.
pub fn stop_value_since(flow: &Flow, records: &Records) -> Option<Seq> {
    let (block, _) = flow.holds_rounds()?;
    records.with_index(|index, _, _| {
        let ix = Indexed::new(records, index);
        let versions = ix.block(block)?;
        let now = ix.raw(versions, versions.count().checked_sub(1)?).value;
        let mut first = versions.count() - 1;
        while first > 0 && ix.raw(versions, first - 1).value == now {
            first -= 1;
        }
        Some(ix.raw(versions, first).at)
    })
}

/// The place of the first version of the block whose source holds back the work's rounds that lets them go on, its
/// default ([`crate::Outsiders::holds_rounds`]): where the work first came to run. None where the flow has no such
/// block, or no version of it has let the rounds go on.
pub fn first_let_go_on(flow: &Flow, records: &Records) -> Option<Seq> {
    let (block, default) = flow.holds_rounds()?;
    let runs = default?;
    records.with_index(|index, _, _| {
        let ix = Indexed::new(records, index);
        let versions = ix.block(block)?;
        (0..versions.count())
            .map(|k| ix.raw(versions, k))
            .find(|version| version.value == Some(runs))
            .map(|version| version.at)
    })
}

/// The value of the block whose source holds back the work's rounds, where it held them back ([`stop_value`]), on the
/// records as they stood before the place `before`, or as they stand where none is given: read through the index kept
/// of them where it can read them so ([`read_then`]), else on a copy of them with only the entries before the place.
pub fn stop_value_before(flow: &Flow, records: &Records, before: Option<Seq>) -> Option<String> {
    let Some(place) = before else {
        return stop_value(flow, records);
    };
    let read = read_then(records, Some(place), |ix| {
        Walk::new(flow, ix).stop_value().map(str::to_string)
    });
    // default: records the index cannot read before a place are read as a copy of them, as the doc says.
    read.unwrap_or_else(|| stop_value(flow, &records.before(place)))
}

/// The value that held back the rounds of the run, on the records as they stood before the place `before`, or as they
/// stand where none is given, where it held them back ([`hold_in`]): the value of the block whose source holds back
/// the work's rounds, which is not its default, and the run is one it does not let go on ([`Decision::Stopped`]).
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn stopped_before(flow: &Flow, records: &Records, run: RunId, before: Option<Seq>) -> Option<String> {
    read_then(records, before, |ix| {
        let walk = Walk::new(flow, ix);
        let r = walk.ix().run(run)?;
        let value = match flow.place(&r.started.cell) {
            Some(i) => walk.stopped_at(i, &r.started.because, Some(r.started.at)),
            None => walk.stop_value(),
        };
        value.map(str::to_string)
    })
    .flatten()
}

/// Whether the work is paused: the latest of its pauses and lettings on that bears on it now ([`Pause::counts`]) is a
/// pause.
pub fn paused(records: &Records) -> bool {
    pause(records).is_some()
}

/// The pause that holds the work, with who paused it and why: the latest of its pauses and lettings on that bears on
/// it now ([`Pause::counts`]), where it is a pause. A person's pause and a pause of a batch, kept from before the
/// item's hold and the running scope held works back, hold nothing.
pub fn pause(records: &Records) -> Option<&Pause> {
    pause_before(records, None)
}

/// Where the work came to be held back as it is now: the earlier of where the stretch of pauses that holds it began
/// ([`Records::paused_since`]) and where the block whose source holds back its rounds, the item's hold or the running
/// scope, came to hold them back ([`stop_value`]). None where nothing holds the work back now.
pub fn held_back_since(flow: &Flow, records: &Records) -> Option<Seq> {
    records.with_index(|index, _, _| Walk::new(flow, Indexed::new(records, index)).held_back_since())
}

/// Whether a run that began at the place `began` began while what holds the work back now already held it, `since`
/// being where the work came to be held back ([`held_back_since`]): a pause made again while the work stays paused, as
/// one that gives a new reason, leaves that place as it was, and so does a hold of the item put on a work outside the
/// running scope. Such a run is there to reply to the owner's messages to its line, is told so, and changes nothing; a
/// run begun before finishes the work it began (decision a-held-back-work-holds-an-answer-and-answers-messages).
pub fn began_while_held_back(since: Option<Seq>, began: Seq) -> bool {
    since.is_some_and(|since| since < began)
}

/// The latest of the work's pauses and lettings on, the last of the list where two share a place, as the index kept of
/// the records finds it: whether the work is paused, or was let on, now.
pub fn latest_pause(records: &Records) -> Option<&Pause> {
    let latest = records.with_index(|index, _, _| index.pauses().last().copied())?;
    Some(records.pauses.at(latest))
}

/// The engine's pause that holds the work, beneath any pause made after it: of the pauses since the work was last let
/// on, the latest the engine made of the work alone ([`Pause::counts`]). None where the engine made none since. A
/// letting on lifts every pause that stands, and only a person lets a work on, so a person's pause or a pause of a batch
/// over the engine's, which holds nothing, leaves the engine's hold in force. Read back from the latest through the
/// index kept of the records, as far as the last letting on.
pub fn engine_hold(records: &Records) -> Option<&Pause> {
    engine_hold_before(records, None)
}

/// The latest of the work's pauses and lettings on before the place `before`, or of them all where none is given
/// ([`latest_pause`]): the index kept of the records holds them in the order of their places, and those before the
/// place are found by halving them.
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn latest_pause_before(records: &Records, before: Option<Seq>) -> Option<&Pause> {
    let latest = records.with_index(|index, _, _| pauses_read(records, index, before).last().copied())?;
    Some(records.pauses.at(latest))
}

/// The pause that holds the work ([`pause`]), on the records as they stood before the place `before`, or as they stand
/// where none is given: the latest pause or letting on before it that bears on whether the work is paused
/// ([`Pause::counts`]), where it is a pause.
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn pause_before(records: &Records, before: Option<Seq>) -> Option<&Pause> {
    let latest = records.with_index(|index, _, _| {
        let read = pauses_read(records, index, before);
        read.iter().rev().copied().find(|&i| records.pauses.at(i).counts())
    })?;
    Some(records.pauses.at(latest)).filter(|p| p.paused)
}

/// Whether a person's pause or a pause of a batch held the work before the place `before`, or now where none is given:
/// the latest of its pauses and lettings on before it is such a pause, and the block whose source holds back the work's
/// rounds ([`crate::Outsiders::holds_rounds`]) has no version before it. Such pauses held works until the engine first
/// wrote that block of the work, and hold nothing since ([`Pause::counts`]); what a work waited for is read so.
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn retired_pause_before(flow: &Flow, records: &Records, before: Option<Seq>) -> bool {
    let held = latest_pause_before(records, before).is_some_and(|p| p.paused && !p.counts());
    let unwritten = read_then(records, before, |ix| {
        flow.holds_rounds()
            .is_none_or(|(block, _)| ix.block(block).is_none_or(|b| b.count() == 0))
    });
    // default: records the index cannot read are read as the walk reads them then, as holding no retired pause.
    held && unwritten.unwrap_or(false)
}

/// The engine's pause that holds the work ([`engine_hold`]), on the records as they stood before the place `before`,
/// or as they stand where none is given: read back from the latest pause before it, as far as the last letting on.
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn engine_hold_before(records: &Records, before: Option<Seq>) -> Option<&Pause> {
    let held = records.with_index(|index, _, _| {
        let read = pauses_read(records, index, before);
        let mut since = (read.iter().rev().copied()).take_while(|&i| records.pauses.at(i).paused);
        since.find(|&i| records.pauses.at(i).counts())
    })?;
    Some(records.pauses.at(held))
}

/// The positions of the pauses and lettings on before the place `before`, or of them all where none is given, in the
/// order of their places, as the index kept of the records holds them: those before the place found by halving them.
fn pauses_read<'i>(records: &Records, index: &'i Index, before: Option<Seq>) -> Part<'i, usize> {
    let all = index.pauses();
    match before {
        Some(before) => all.take(all.partition_point(|&i| records.pauses.at(i).at < before)),
        None => all,
    }
}

/// The lettings on of the work's own pauses: each letting on that lifts a pause not written in a batch, or that lifts none
/// (the first, of a work added paused). Start all, or the owner's switch of a work paused in a batch, let on a pause of
/// every work going on before the running scope held works back, which is no letting on of this work as it stood: a
/// stop of every work and the start after it change nothing of what it failed, spent or waited (principle
/// keep-what-was-paid-for).
/// Read in the order of their places through the index kept of the records, with no sort.
pub fn lettings_on(records: &Records) -> Vec<&Pause> {
    records.with_index(|index, _, _| {
        let mut lifted: Option<&Pause> = None;
        let mut own = Vec::new();
        for pause in index.pauses().iter().map(|&i| records.pauses.at(i)) {
            if pause.paused {
                lifted = Some(pause);
            } else {
                if lifted.is_none_or(|lifted| lifted.batch.is_none()) {
                    own.push(pause);
                }
                lifted = None;
            }
        }
        own
    })
}

/// The latest of the work's own lettings on ([`lettings_on`]), as the index kept of the records keeps it while pauses
/// are added: one entry read, however many pauses and lettings on of batches came after it ([`crate::entries_read`]).
pub fn latest_letting_on(records: &Records) -> Option<&Pause> {
    let latest = records.with_index(|index, _, _| index.own_letting_on())?;
    crate::index::count_entries(1);
    Some(records.pauses.at(latest))
}

/// The line for the runs of the cell that only ask for calls, as its latest run that finished was given it as its last
/// round returned: none where the history gave none then, and the flow's limit of calls stands.
pub fn calls_line(records: &Records, cell: &CellId) -> Option<CallsLine> {
    records.with_index(|index, _, _| calls_line_in(&RunsRead::new(records, index), cell))
}

/// The line for the runs of the cell that only ask for calls ([`calls_line`]), on the records as they stood before the
/// place `before`, or as they stand where none is given: read through the index kept of them where it can read them so
/// ([`read_then`]), and else on a copy of them with only the entries before the place.
/// The place is one at which a step of the engine ended, as a moment's place is ([`read_then`]).
pub fn calls_line_before(records: &Records, cell: &CellId, before: Option<Seq>) -> Option<CallsLine> {
    let Some(place) = before else {
        return calls_line(records, cell);
    };
    let read = read_then(records, before, |ix| calls_line_in(&ix, cell));
    // default: records the index cannot read before a place are read as a copy of them, as the doc says.
    read.unwrap_or_else(|| calls_line(&records.before(place), cell))
}

/// The line for the runs of the cell that only ask for calls ([`calls_line`]), read through where the runs are.
fn calls_line_in(ix: &RunsRead<'_>, cell: &CellId) -> Option<CallsLine> {
    let latest = ix.finished_of(cell).next_back()?;
    ix.last_return(latest.run.started.run)?.calls_line
}

/// A row of runs of one cell that each asked for calls and dealt with nothing, which a run that did not end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Streak {
    pub cell: CellId,
    /// How many runs it had.
    pub runs: u32,
    /// The place where the run that ended it finished.
    pub at: Seq,
}

/// The rows of runs that each asked for calls and dealt with nothing, which the work has had, counted as the limit of
/// calls counts them ([`Waited::Calls`]): the runs of a cell in the order they finished, a row ended by a run that
/// asked for nothing or dealt with something. A row the owner let the cell go on after, because it reached its limit,
/// and one still going are not here: neither ended by itself.
pub fn streaks(records: &Records) -> Vec<Streak> {
    streaks_after(records, None)
}

/// The rows of runs of [`streaks`] that a run finished after this place ended, the earliest first; every row, where
/// no place is given. It reads the cells of the runs that finished after the place alone, and of each of them its
/// runs from the last before the place that was no such run, so that what it reads grows with what finished since,
/// not with the work's history. The records must hold their finishes in the order of their places from that place
/// on, as the engine records them.
pub fn streaks_after(records: &Records, after: Option<Seq>) -> Vec<Streak> {
    records.with_index(|index, _, _| {
        let ix = Indexed::new(records, index);
        let later = |at: Seq| after.is_none_or(|after| at > after);
        // The cells to read: every cell, or those of the runs that finished after the place.
        let cells: Vec<&CellId> = match after {
            None => ix.cells().collect(),
            Some(_) => {
                let mut cells: Vec<&CellId> = (records.finished.back())
                    .take_while(|f| later(f.at))
                    .filter_map(|f| ix.run(f.run))
                    .map(|run| &run.started.cell)
                    .collect();
                if !records.call_progress.is_empty() {
                    cells.extend(
                        records
                            .done
                            .back()
                            .take_while(|d| later(d.at))
                            .filter_map(|d| ix.tracked_result_cell(d.halt)),
                    );
                }
                cells.sort();
                cells.dedup();
                cells
            }
        };
        let mut found = Vec::new();
        for cell in cells {
            let lets = ix.lettings_go(cell);
            // The cell's runs that finished, back from the latest to the last before the place that was no such run, or
            // that a letting go parts from the run after it, either of which ends whatever row came before it; then read
            // in the order they finished, as the whole rows are.
            let mut back = Vec::new();
            let mut stop = None;
            // The stretch of lettings go the run's start is in.
            let stretch_of = |run: &crate::index::CallStep| lets.partition_point(|at| *at < run.start);
            for run in ix.call_steps(cell) {
                // A run in an earlier stretch than the run after it ends whatever row came before it too: the runs after
                // a letting go are counted apart.
                let parted = back.last().is_some_and(|after| stretch_of(&run) != stretch_of(after));
                if !later(run.at) && (parted || !run.asks_only) {
                    stop = Some(run);
                    break;
                }
                back.push(run);
            }
            back.reverse();
            // As the rows of the whole are counted from that run: none counted, in the stretch of lettings go its start
            // is in; or from the first run of the cell.
            let mut count = 0u32;
            // default: with no such run before the place, the rows are counted from the cell's first run, in the first
            // stretch of lettings go, as the whole rows are.
            let mut stretch = stop.map_or(0, |run| stretch_of(&run));
            for run in back {
                // The runs that started after a letting go are counted apart from those before it, as the limit counts
                // them.
                let since = stretch_of(&run);
                if since != stretch {
                    (count, stretch) = (0, since);
                }
                if run.asks_only {
                    count += 1;
                    continue;
                }
                if count > 0 && later(run.at) {
                    found.push(Streak {
                        cell: cell.clone(),
                        runs: count,
                        at: run.at,
                    });
                }
                count = 0;
            }
        }
        found.sort_by_key(|s| s.at);
        found
    })
}

/// The versions of a work's blocks with the meaning of each the walk reads, each worked out once and kept for the rest
/// of the reading.
pub(crate) struct Meanings<'a> {
    pub(crate) ix: Indexed<'a>,
    /// The flow, which says which blocks are records of entries; none where the versions are read without it.
    flow: Option<&'a Flow>,
    /// Of each version whose meaning was worked out, by its block's number and its position, whether it gives its
    /// block a meaning of its own.
    gives: RefCell<BTreeMap<(usize, usize), bool>>,
}

impl<'a> Meanings<'a> {
    pub(crate) fn new(ix: Indexed<'a>, flow: Option<&'a Flow>) -> Self {
        Self {
            ix,
            flow,
            gives: RefCell::new(BTreeMap::new()),
        }
    }

    /// Whether the version at position `k` gives its block a meaning of its own (the one reading of meaning,
    /// [`gives_meaning`]). Of a choice, where it or the version before has a value, where the value is another than the
    /// one before; of any other block, where it matters, or where its writer did not see the meaning it would keep. A
    /// person's write matters; the outside always saw the meaning; a run saw it where the version it was told of before
    /// it wrote has the meaning of the version before. A first version that does not matter, and a write that
    /// [`says_nothing`], give none (design document `data-and-context`, 9).
    pub(crate) fn gives(&self, block: &BlockId, b: Versions<'a>, k: usize) -> bool {
        if let Some(&gives) = self.gives.borrow().get(&(b.n, k)) {
            return gives;
        }
        let v = self.ix.raw(b, k);
        let over = k.checked_sub(1).map(|j| self.ix.raw(b, j));
        let saw = v.by.is_none() || v.matters || (over.is_some() && self.saw(block, b, k, &v));
        let adds = self.flow.is_some_and(|flow| flow.adds_entries(block));
        let nothing = says_nothing(v.empty, over.map(|o| o.empty), adds);
        let gives = gives_meaning(v.value, over.map(|o| o.value), v.matters, saw, nothing);
        self.gives.borrow_mut().insert((b.n, k), gives);
        gives
    }

    /// Whether the run that wrote the version at position `k`, which has a version before it, saw the meaning of that
    /// version: the version it was told of before it wrote is one of the block's before `k`, and has that meaning.
    fn saw(&self, block: &BlockId, b: Versions<'a>, k: usize, v: &Raw<'a>) -> bool {
        let Some(from) = v.by.and_then(|run| self.ix.told_before(run, block, v.at)) else {
            return false;
        };
        let Some(p) = self.ix.first_at(b, from, k) else {
            return false;
        };
        self.same_meaning(block, b, p, k - 1)
    }

    /// Whether the versions at positions `p` and `q`, `p` not after `q`, have one meaning: no version after `p` up to
    /// `q` gives one of its own, or the latest that does is at the place of the meaning `p` has.
    fn same_meaning(&self, block: &BlockId, b: Versions<'a>, p: usize, q: usize) -> bool {
        for j in self.ix.candidates_between(b, p + 1, q).rev() {
            if self.gives(block, b, j) {
                let at = self.ix.raw(b, j).at;
                return self.ix.raw(b, p).at == at && self.meaning(block, b, p) == Some(at);
            }
        }
        true
    }

    /// The place of the version at which the meaning of the version at position `k` last changed: the latest at or
    /// before it that gives one; none where none does, as of a first version handed in as changing nothing.
    pub(crate) fn meaning(&self, block: &BlockId, b: Versions<'a>, k: usize) -> Option<Seq> {
        (self.ix.candidates_between(b, 0, k).rev())
            .find(|&j| self.gives(block, b, j))
            .map(|j| self.ix.raw(b, j).at)
    }

    /// Whether the version at position `k` changes its block's meaning: the meaning it has is its own. No two versions
    /// of a block share a place, since each entry of the records takes a place of its own.
    pub(crate) fn changes(&self, block: &BlockId, b: Versions<'a>, k: usize) -> bool {
        self.gives(block, b, k)
    }
}

/// One walk of a work: the flow, and the records read through their index.
pub(crate) struct Walk<'a> {
    flow: &'a Flow,
    pub(crate) meanings: Meanings<'a>,
    /// Questions read as holding no cell, by name: those a return under check asks again as not waited for, or
    /// withdraws, which are recorded only once it is taken ([`stuck_blocks`]). None otherwise.
    unheld: BTreeSet<String>,
    /// A block read as saying this value where it was written, as the check of a return supposes the block of the
    /// questions' standing ([`stuck_blocks`]). None otherwise.
    supposed: Option<(BlockId, String)>,
}

impl<'a> Walk<'a> {
    pub(crate) fn new(flow: &'a Flow, ix: Indexed<'a>) -> Self {
        Self {
            flow,
            meanings: Meanings::new(ix, Some(flow)),
            unheld: BTreeSet::new(),
            supposed: None,
        }
    }

    fn supposing_taken(mut self, unheld: &BTreeSet<String>, answered: Option<(&BlockId, &str)>) -> Self {
        self.unheld.clone_from(unheld);
        self.supposed = answered.map(|(block, value)| (block.clone(), value.to_string()));
        self
    }

    /// The records, as the walk reads them.
    pub(crate) fn ix(&self) -> &Indexed<'a> {
        &self.meanings.ix
    }

    /// Whether the version at position `k` of the block changes its meaning ([`Meanings::changes`]).
    fn changes(&self, block: &BlockId, b: Versions<'a>, k: usize) -> bool {
        self.meanings.changes(block, b, k)
    }

    /// Whether a run of the cell wrote the version.
    fn own(&self, cell: &CellId, v: &Raw<'_>) -> bool {
        (v.by.and_then(|run| self.ix().run(run))).is_some_and(|r| &r.started.cell == cell)
    }

    /// Whether the version is a judge's point in its dialogue that the owner ruled on: written by a run of a judge
    /// whose verdict the flow pairs with the dialogue, before a version of that verdict a person wrote. It is new to no
    /// cell from then on (design document `data-and-context`, 39).
    pub(crate) fn ruled(&self, block: &BlockId, v: &Raw<'_>) -> bool {
        let Some(run) = v.by else {
            return false;
        };
        let mut judges = (self.flow.cells().iter())
            .flat_map(|judge| judge.verdicts.iter().map(move |(verdict, of)| (judge, verdict, of)))
            .filter(|(_, _, of)| &of.dialogue == block)
            .peekable();
        if judges.peek().is_none() {
            return false;
        }
        let Some(writer) = self.ix().run(run) else {
            return false;
        };
        judges.any(|(judge, verdict, _)| {
            writer.started.cell == judge.id && self.ix().person(verdict).is_some_and(|ruling| v.at < ruling)
        })
    }

    /// The questions that hold the work at the cell at this place, its own that wait and those it named, each the
    /// owner's answer to it waited for, in the order of their names. None of a cell that is skipped: a question holds
    /// the work only while its cell applies.
    fn held(&self, i: usize) -> Vec<Waited> {
        if !self.applies(i) {
            return Vec::new();
        }
        let cell = &self.flow.cells()[i].id;
        let names: BTreeSet<&str> = (self.ix().held(cell).into_iter())
            .chain(self.named_waits(cell))
            .filter(|q| !self.unheld.contains(&q.name))
            .map(|q| q.name.as_str())
            .collect();
        (names.into_iter())
            .map(|name| Waited::Answer {
                question: name.to_string(),
            })
            .collect()
    }

    /// The questions with no answer that the cell waits for by having named them, as its latest finished run left
    /// them ([`standing_waits`]).
    fn named_waits(&self, cell: &CellId) -> Vec<&'a Questioned> {
        let latest = self.ix().finished_of(cell).next_back();
        (latest
            .and_then(|run| run.finish.waits_for_questions.as_ref())
            .into_iter()
            .flatten())
        .filter_map(|name| self.ix().question(name))
        .filter(|q| q.unanswered())
        .map(|q| q.latest)
        .collect()
    }

    /// Whether the run was entered while a wait held its cell, and so keeps it unless its return says otherwise: for the
    /// owner turning to the cell, for the results it was owed, or both. New input that released the wait is among the
    /// causes of the run it released.
    fn keeps_waits(&self, started: &Started) -> bool {
        !started.because.is_empty()
            && started.because.iter().all(|cause| match cause {
                Cause::Changed { block, .. } => self.flow.interrupts(block),
                Cause::Results { .. } => true,
                Cause::NoRecord => false,
            })
    }

    fn reached(&self, cells: &[CellId]) -> Option<CellId> {
        let ix = self.ix();
        let ready = |cell: &CellId| {
            self.flow.place(cell).filter(|&i| {
                !self.flow.messages_only(cell)
                    && self.applies(i)
                    && self.flow.cells()[i]
                        .requires
                        .iter()
                        .all(|key| self.keeping(key, i).is_empty())
            })
        };
        let open = ix
            .open()
            .filter(|r| cells.contains(&r.started.cell) && ready(&r.started.cell).is_some());
        if let Some(run) = open.max_by_key(|r| r.started.at) {
            return Some(run.started.cell.clone());
        }
        let mut last = None;
        for cell in cells {
            let Some(run) = ix.runs_of(cell).next_back() else {
                continue;
            };
            let Some(i) = ready(cell) else { continue };
            if !self.held(i).is_empty() || !self.owed(i).1.is_empty() {
                return Some(cell.clone());
            }
            let start = run.started;
            if last.is_none_or(|prior: &crate::Started| (start.at, start.run) > (prior.at, prior.run)) {
                last = Some(start);
            }
        }
        last.map(|r| r.cell.clone())
    }

    /// Whether the condition of the cell at this place is met: every key of it holds; with none it always is.
    pub(crate) fn applies(&self, i: usize) -> bool {
        (self.flow.cells()[i].applies.iter()).all(|key| self.keeping(key, i).is_empty())
    }

    /// The keys of the condition of the cell at this place that do not hold now, in the order the cell names them: none
    /// where the cell applies, and, where it does not, each of the keys that keep it from applying.
    fn skipped_on(&self, i: usize) -> Vec<Condition> {
        (self.flow.cells()[i].applies.iter())
            .filter(|key| !self.keeping(key, i).is_empty())
            .cloned()
            .collect()
    }

    /// The blocks that keep one key of a condition or of the preconditions of the cell at this place from holding, by
    /// the value each has now; none where it holds. A write of any of them can change whether it holds.
    fn keeping(&self, key: &'a Condition, i: usize) -> Vec<&'a BlockId> {
        match key {
            Condition::Test(name) => self.holding(name, i),
            Condition::Is { block, value } if self.value_now(block) != Some(value.as_str()) => vec![block],
            Condition::Is { .. } => Vec::new(),
        }
    }

    /// The block's value now: its current version's, or, where it was never written, its default.
    fn value_now(&self, block: &BlockId) -> Option<&str> {
        match (self.current(block), &self.supposed) {
            (Some(_), Some((supposed, value))) if supposed == block => Some(value),
            (Some(v), _) => v.value,
            (None, _) => self.flow.default_of(block),
        }
    }

    /// The blocks the named test reads that keep it from holding, for the cell at this place, by the value each has
    /// now: a write of any of them can change whether it holds. The flow has every test its cells name.
    fn holding(&self, name: &TestName, i: usize) -> Vec<&'a BlockId> {
        let test = &self.flow.tests()[name];
        let has = |block: &BlockId| {
            let v = self.current(block);
            match (test.kind, test.is.as_deref()) {
                // A block never written holds nothing.
                (TestKind::AnyContent | TestKind::AllContent, _) => v.is_some_and(|v| !v.empty),
                // A test of a value that names none, which the compiler refuses, finds it in no block.
                (_, None) => false,
                // A block never written has its default, which no cell wrote and so stands.
                (kind, Some(is)) => match v {
                    Some(v) => v.value == Some(is) && (kind != TestKind::NoneStanding || self.stands(&v, i)),
                    None => self.flow.default_of(block) == Some(is),
                },
            }
        };
        let reads = test.reads.iter();
        match test.kind {
            TestKind::Latest => {
                let last = reads
                    .clone()
                    .filter_map(|b| self.current(b).map(|v| (v.at, b)))
                    .max_by_key(|(at, _)| *at);
                if last.is_some_and(|(_, b)| has(b)) {
                    Vec::new()
                } else {
                    reads.collect()
                }
            }
            TestKind::All | TestKind::AllContent => reads.filter(|b| !has(b)).collect(),
            TestKind::Any | TestKind::AnyContent if test.reads.iter().any(has) => Vec::new(),
            TestKind::Any | TestKind::AnyContent => reads.collect(),
            TestKind::None | TestKind::NoneStanding => reads.filter(|b| has(b)).collect(),
            TestKind::Answered => self.unanswered(test),
        }
    }

    /// The blocks that keep a test of an answer from holding: none where the owner answered the question it names,
    /// asked about the latest version of each block it reads, with its option ([`crate::questions::followed`]); where the
    /// question asks about them and has no such answer, the questions of the cell it is asked in, an answer of the
    /// owner's being a version of them; and where it does not ask about them, the blocks it reads, a new version of
    /// which is asked about anew. A test of an answer that names none, which the compiler refuses, is kept
    /// from holding by the blocks it reads.
    fn unanswered(&self, test: &'a Test) -> Vec<&'a BlockId> {
        let reads = || -> Vec<&'a BlockId> { test.reads.iter().collect() };
        let Some(answer) = &test.answer else {
            return reads();
        };
        let about: Vec<Option<Seq>> = (test.reads.iter()).map(|b| self.current(b).map(|v| v.at)).collect();
        let asked = (self.ix().question(&answer.question)).filter(|standing| standing.asks_about(answer, &about));
        match asked {
            Some(standing) if standing.answer.is_some_and(|a| a.option == answer.option) => Vec::new(),
            Some(_) => vec![&answer.questions],
            None => reads(),
        }
    }

    /// Whether the version stands, for the cell at this place: unless a run of a cell before it that is skipped now
    /// wrote it, whether that cell is skipped being decided first. What a person or the outside wrote always stands,
    /// and so does a version the cell wrote itself, as the only writer of a choice its condition reads, or one written
    /// by a cell that does not stand before it (one taken out of the flow, or moved after it, as only a changed flow
    /// gives).
    fn stands(&self, v: &Raw<'a>, i: usize) -> bool {
        let writer = (v.by)
            .and_then(|run| self.ix().run(run))
            .and_then(|r| self.flow.place(&r.started.cell));
        match writer {
            Some(j) if j < i => self.applies(j),
            _ => true,
        }
    }

    /// The cell's record: its latest finished run.
    pub(crate) fn record(&self, cell: &CellId) -> Option<RunView<'a>> {
        self.ix().finished_of(cell).next_back().map(|f| f.run)
    }

    /// The current version of the block: the latest written.
    pub(crate) fn current(&self, block: &BlockId) -> Option<Raw<'a>> {
        let b = self.ix().block(block)?;
        let k = b.count().checked_sub(1)?;
        Some(self.ix().raw(b, k))
    }

    /// The place of the version at which the meaning of the block's current version last changed.
    fn latest_meaning(&self, block: &BlockId) -> Option<Seq> {
        let b = self.ix().block(block)?;
        let k = b.count().checked_sub(1)?;
        self.meanings.meaning(block, b, k)
    }

    /// The version of the block the cell consumed: of its runs that finished dealing with the block, the latest
    /// version one of them was told of; `None` where none did (design document `data-and-context`, 9). Where the cell
    /// watches the block now and a finished run of it did not, what was written before that run began counts too.
    pub(crate) fn consumed(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        let told = (self.readers(cell, block).iter())
            .filter_map(|id| self.ix().consumed(id, block))
            .max();
        told.max(self.passed_unwatched(cell, block))
    }

    /// What a cell's watching a block it did not watch before covers ([`Indexed::passed_unwatched`]), so that a changed
    /// flow runs no cell it had passed (principle flow-change-spares-works): none for a block whose entries are each
    /// dealt with on their own, as messages to a line and a cell's questions are.
    fn passed_unwatched(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        let spec = &self.flow.cells()[self.flow.place(cell)?];
        let each = self.flow.receivers(block).is_some()
            || self.flow.adds_entries(block)
            || spec.told_at_most.contains_key(block);
        if each || !spec.runs_on.contains(block) {
            return None;
        }
        self.ix().passed_unwatched(cell, block)
    }

    // A line's cells share just its incoming queues. Ordinary work and formal dialogues
    // still belong to the individual cell.
    fn readers<'b>(&'b self, cell: &'b CellId, block: &BlockId) -> &'b [CellId] {
        match self.flow.receivers(block) {
            Some(cells) => cells,
            None if self.flow.reach.contains(cell) => &self.flow.reach,
            None => std::slice::from_ref(cell),
        }
    }

    fn receives(&self, cell: &CellId, block: &BlockId) -> bool {
        let Some(cells) = self.flow.receivers(block) else {
            return true;
        };
        // Only the delivery of previously accepted input can use a messages task.
        // The public choice of a recipient always uses the ordinary cells alone.
        let selected = self.reached(cells);
        let receiving = selected
            .as_ref()
            .or_else(|| cells.iter().find(|id| self.flow.messages_only(id)));
        if receiving != Some(cell) {
            return false;
        }
        // Only the owner can turn to a paused cell or one waiting for a call. A cell waiting for an answer takes a
        // message as it takes other new input (decision a-question-says-whether-its-cell-waits).
        self.flow.is_words(block) || (!self.paused() && self.ix().owed(cell).iter().all(|c| self.ix().done(c.halt)))
    }

    /// The version of the block the cell last worked from: the latest of the one it consumed, one a run of it wrote,
    /// and one the owner ruled on, a cell's own version being no change to it and a point the owner ruled on being new
    /// to no cell (design document `data-and-context`, 10). A message to the cell names it, and a cause records it.
    pub(crate) fn worked(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        let consumed = self.consumed(cell, block);
        let Some(b) = self.ix().block(block) else {
            return consumed;
        };
        // The latest the cell wrote, and the latest a judge of the dialogue wrote before the owner's ruling: a version
        // at or before the one consumed could not be later than it.
        let place = |k: usize| self.ix().raw(b, k).at;
        let own = self.ix().wrote_last(cell, block, b, None).map(place);
        let ruled = (self.flow.cells().iter())
            .flat_map(|judge| judge.verdicts.iter().map(move |(verdict, of)| (judge, verdict, of)))
            .filter(|(_, _, of)| &of.dialogue == block)
            .filter_map(|(judge, verdict, _)| {
                let ruling = self.ix().person(verdict)?;
                self.ix().wrote_last(&judge.id, block, b, Some(ruling)).map(place)
            })
            .max();
        consumed.max(own).max(ruled)
    }

    /// The versions of the block that are new to the cell, from the latest back: later than the one it consumed,
    /// changing the block's meaning, and not written by a run of the cell itself (design document `data-and-context`,
    /// 6 and 10). It gives the version the cell consumed, and the versions one at a time, each read only as it is asked
    /// for, among those that can change the block's meaning.
    pub(crate) fn new_versions(&self, cell: &CellId, block: &BlockId) -> (Option<Seq>, impl Iterator<Item = Raw<'a>>) {
        let was = self.consumed(cell, block);
        let new = self
            .ix()
            .block(block)
            .filter(|_| self.receives(cell, block))
            .into_iter()
            .flat_map(move |b| {
                (self.ix().candidates_between(b, 0, b.count()).rev())
                    .map(move |k| (k, self.ix().raw(b, k)))
                    .take_while(move |(_, v)| Some(v.at) > was)
                    .filter(move |(k, v)| self.changes_for(cell, block, b, *k, v))
                    .map(|(_, v)| v)
            });
        (was, new)
    }

    /// A version can be new to the cell where it changes the block, the cell did not write it and no ruling covers it.
    fn changes_for(&self, cell: &CellId, block: &BlockId, versions: Versions<'a>, k: usize, version: &Raw<'a>) -> bool {
        !self.own(cell, version) && !self.ruled(block, version) && self.changes(block, versions, k)
    }

    /// The versions of the block that are new to the cell, the earliest first ([`Walk::new_versions`]).
    pub(crate) fn new_to(&self, cell: &CellId, block: &BlockId) -> (Option<Seq>, Vec<Raw<'a>>) {
        let (was, new) = self.new_versions(cell, block);
        let mut new: Vec<Raw<'a>> = new.collect();
        new.reverse();
        (was, new)
    }

    /// The count of the pair's messages against the cell's limit ([`Walk::exchange_runs`]), ending in the newest of the
    /// pair that a round of the cell would be told; kept in `counted` for the next message of the pair.
    fn exchange_count<'p>(
        &self,
        cell: &Cell,
        block: &BlockId,
        versions: Versions<'a>,
        pair: &'p crate::Exchange,
        counted: &mut BTreeMap<&'p crate::Exchange, u32>,
    ) -> u32 {
        *counted.entry(pair).or_insert_with(|| {
            let ix = self.ix();
            let newest = (self.pending(cell, block, versions).rev())
                .map(|k| ix.raw(versions, k))
                .find(|v| v.exchange == Some(pair));
            // default: a pair with no message to tell has no row for one to end.
            newest.map_or(0, |v| self.exchange_runs(block, versions, pair, v.at, cell.limit))
        })
    }

    /// Read the finishes on one line backwards, including a supposed finish: how many rounds, up to the limit, the
    /// pair's messages have gone back and forth in a row, ending in the message at `latest`. A run that dealt with the
    /// line's messages counts only where the message counted after it (at first the one at `latest`) was written after
    /// the line was first told that run's batch: else the later one answers nothing the line did with it, and both are
    /// one backlog, delivered over several rounds. The row ends at a run that dealt with other work of the line, of
    /// which only what was put into its round counts.
    fn exchange_runs(
        &self,
        block: &BlockId,
        versions: Versions<'a>,
        pair: &crate::Exchange,
        mut latest: Seq,
        limit: u32,
    ) -> u32 {
        // The pair's messages a run that dealt with them was told, not yet judged: the earlier runs that were told them
        // and dealt with nothing may still show that they were given sooner.
        struct Batch {
            floor: Seq,
            newest: Seq,
            given: Seq,
        }
        fn judge(batch: &mut Option<Batch>, latest: &mut Seq, count: &mut u32) {
            if let Some(batch) = batch.take()
                && *latest > batch.given
            {
                *latest = batch.newest;
                *count += 1;
            }
        }
        let ix = self.ix();
        let released = ix.exchange_release(pair);
        let mut histories: Vec<_> = self
            .flow
            .receivers(block)
            .expect("a line input")
            .iter()
            .map(|id| ix.finished_of(id).rev().peekable())
            .collect();
        let of_pair = |k: usize| k < versions.count() && ix.raw(versions, k).exchange == Some(pair);
        let mut batch: Option<Batch> = None;
        let mut count = 0;
        while count < limit {
            let last = histories
                .iter_mut()
                .enumerate()
                .filter_map(|(k, history)| history.peek().map(|f| (f.finish.at, k)))
                .max();
            let Some((at, k)) = last else { break };
            if Some(at) <= released {
                break;
            }
            let fin = histories[k].next().expect("the latest finish");
            let start = fin.run.started;
            let consumed = |b: &BlockId| match &fin.finish.dealt_with {
                Some(names) => names.contains(b),
                None => start.basis.contains_key(b),
            };
            let owner = |b: &BlockId| self.flow.is_words(b) && consumed(b);
            let mut progress = false;
            let mut intervened = ix.put_in_of(start.run).any(|p| owner(&p.block));
            // The version of the line's messages the run's start was new from, where its messages ran it.
            let mut told_from = None;
            for cause in &start.because {
                match cause {
                    Cause::Results { .. } => {}
                    Cause::Changed { block: b, was, .. } if b == block => told_from = Some(*was),
                    Cause::Changed { block: b, .. } if owner(b) => intervened = true,
                    Cause::Changed { block: b, .. } if consumed(b) => progress = true,
                    _ => {}
                }
            }
            let dealt = consumed(block);
            if dealt {
                judge(&mut batch, &mut latest, &mut count);
            } else if let Some(batch) = &mut batch {
                // default: a run that started with no version of the block was told none at its start.
                if start.basis.get(block).copied().flatten() >= Some(batch.floor) {
                    batch.given = batch.given.min(start.at);
                }
                for put in ix.put_in_of(start.run) {
                    if put.block == *block && put.version >= batch.floor {
                        batch.given = batch.given.min(put.at);
                    }
                }
            }
            if intervened || count >= limit {
                break;
            }
            // A message of the pair put into the run's round while it was under way reached the line as one it began
            // with does (design document `data-and-context`, 45).
            let put_in = || {
                (ix.put_in_of(start.run)).filter(|p| p.block == *block && of_pair(ix.first_from(versions, p.version)))
            };
            // A run that dealt with other work of the line, asked for by a tool's result or sent back by a later cell
            // as any, ends the row before it: only what was put into it counts.
            if progress {
                judge(&mut batch, &mut latest, &mut count);
                if dealt && count < limit && put_in().any(|p| latest > p.at) {
                    count += 1;
                }
                break;
            }
            if !dealt {
                continue;
            }
            let through = start.basis.get(block).copied().flatten();
            if let (Some(was), Some(through)) = (told_from, through) {
                // default: a run new from no version was told from the first.
                let from = was.map_or(0, |at| ix.first_from(versions, at) + 1);
                let told = from..=ix.first_from(versions, through);
                let mut told = told.filter(|&k| of_pair(k)).map(|k| ix.raw(versions, k).at);
                if let Some(floor) = told.next() {
                    batch = Some(Batch {
                        floor,
                        // default: a batch of one message of the pair has it for its newest.
                        newest: told.last().unwrap_or(floor),
                        given: start.at,
                    });
                }
            }
            for put in put_in() {
                let batch = batch.get_or_insert(Batch {
                    floor: put.version,
                    newest: put.version,
                    given: put.at,
                });
                batch.newest = batch.newest.max(put.version);
            }
        }
        judge(&mut batch, &mut latest, &mut count);
        count
    }

    /// The places among the versions of a line's input of those a round of the cell would be told: the earliest the
    /// cell has not consumed, so many as its bound.
    fn pending(&self, cell: &Cell, block: &BlockId, versions: Versions<'a>) -> std::ops::Range<usize> {
        let ix = self.ix();
        let start = match self.consumed(&cell.id, block) {
            Some(at) => ix.first_from(versions, at) + 1,
            None => 0,
        };
        start..(start + cell.told_at_most[block].get() as usize).min(versions.count())
    }

    /// The wait for the exchange of the first message a round of the cell would be told, where each of them belongs to
    /// an exchange at the cell's limit, so that they alone begin no run; none where one of them does not, or there is
    /// no agent's message to tell.
    fn exchange_wait(&self, cell: &Cell) -> Option<Waited> {
        let block = self.flow.line_input(&cell.id, false)?;
        let versions = self.ix().block(block)?;
        if !self.receives(&cell.id, block) {
            return None;
        }
        let mut counted = BTreeMap::new();
        let mut first = None;
        for k in self.pending(cell, block, versions) {
            let v = self.ix().raw(versions, k);
            let pair = v.exchange.expect("an agent message carries both roles");
            let runs = self.exchange_count(cell, block, versions, pair, &mut counted);
            if runs < cell.limit {
                return None;
            }
            first.get_or_insert_with(|| Waited::Exchange {
                runs,
                wait: crate::ExchangeWait {
                    pair: pair.clone(),
                    version: v.at,
                },
            });
        }
        first
    }

    /// The version the cell's run starts from, and is told of, of each block that runs it or that it may write: the
    /// latest; but of a block the cell takes as a queue ([`Cell::told_at_most`]) where more of its versions are new to
    /// the cell than the bound, the last of the earliest so many, so that the run consumes only those and the rest stay
    /// new (design document `data-and-context`, 8).
    fn basis(&self, cell: &Cell) -> BTreeMap<BlockId, Option<Seq>> {
        let told = |b: &BlockId| {
            if self.flow.receivers(b).is_some() {
                let versions = self.ix().block(b)?;
                if !self.receives(&cell.id, b) {
                    return None;
                }
                // Each write is a fresh entry from outside. Take only the oldest pending prefix,
                // without walking the rest of a long queue or repeating a completed delivery.
                let end = self.pending(cell, b, versions).end;
                return (end > 0).then(|| self.ix().raw(versions, end - 1).at);
            }
            let queued = cell.told_at_most.get(b).and_then(|most| {
                let (_, new) = self.new_to(&cell.id, b);
                let most = most.get() as usize;
                (new.len() > most).then(|| new[most - 1].at)
            });
            queued.or_else(|| self.current(b).map(|v| v.at))
        };
        (cell.runs_on.iter().chain(&cell.outputs))
            .map(|b| (b.clone(), told(b)))
            .collect()
    }

    /// The calls the run rests at that have no result yet.
    fn open_calls(&self, run: &RunView<'a>) -> Vec<Waited> {
        let mut open: Vec<&Halted> = (self.ix().halts_of(run.started.run))
            .filter(|c| !self.ix().done(c.halt))
            .collect();
        // In the order the calls were made, however the records list them.
        open.sort_by_key(|c| c.at);
        (open.into_iter())
            .map(|c| Waited::Halt {
                halt: c.halt,
                on: c.on.clone(),
            })
            .collect()
    }

    /// The preconditions of the cell at this place that do not hold, each with who writes a block that keeps it from
    /// holding; or, where only cells write those blocks and the latest run of each said that what it wrote waits for a
    /// source outside the work, the wait for that source. They are in two lists. The first holds the work at the cell.
    /// The second holds what only a source outside the work can make hold, of a cell the work has passed, a run of
    /// which finished: it holds back the run the walk comes to after the cell and does not stop the walk at it.
    fn unmet(&self, i: usize) -> (Vec<Waited>, Vec<Waited>) {
        let passed = self.ix().has_finished(&self.flow.cells()[i].id);
        let (mut gates, mut held) = (Vec::new(), Vec::new());
        for key in &self.flow.cells()[i].requires {
            let keeping = self.keeping(key, i);
            if keeping.is_empty() {
                continue;
            }
            let by = self.makers(&keeping);
            let outside: Option<Vec<Waited>> = (by.iter())
                .map(|maker| match maker {
                    Maker::Cell { cell } => self.waits_for(cell, &keeping),
                    Maker::Owner | Maker::Outside { .. } => None,
                })
                .collect();
            match outside {
                Some(outside) if !outside.is_empty() => {
                    for waited in outside {
                        if !gates.contains(&waited) {
                            gates.push(waited);
                        }
                    }
                }
                _ if passed && !by.is_empty() && by.iter().all(|maker| matches!(maker, Maker::Outside { .. })) => {
                    held.push(Waited::Precondition { on: key.clone(), by });
                }
                _ => gates.push(Waited::Precondition { on: key.clone(), by }),
            }
        }
        (gates, held)
    }

    /// Whether a precondition that only a source outside the work can make hold, of a cell the work has passed at or
    /// before the place `j`, does not hold: nothing at or after the cell at `j` runs.
    fn held_up_to(&self, j: usize) -> bool {
        (0..=j).any(|i| self.applies(i) && !self.unmet(i).1.is_empty())
    }

    /// What the cell's latest finished run waits for, where it said that what it wrote, one of these blocks among it,
    /// waits for a new version of a block a source outside the work writes, and none is new to the cell yet: the wait
    /// for that source. None where the run waits for nothing, or where what it waits for has come.
    fn waits_for(&self, cell: &CellId, keeping: &[&BlockId]) -> Option<Waited> {
        let latest = self.ix().finished_of(cell).next_back()?.finish;
        let waits = latest.waits_for.as_ref()?;
        let source = self.flow.outsiders(waits)?.outside.clone()?;
        if self.new_versions(cell, waits).1.next().is_some() {
            return None;
        }
        let written = (latest.writes.iter()).find(|w| keeping.contains(&&w.block))?;
        Some(Waited::Outside {
            source,
            run: latest.run,
            block: written.block.clone(),
        })
    }

    /// What the work does, waiting at the cell at this place for each of these, of which there is at least one: it
    /// waits for them; or, where each is a precondition that only cells make hold and no call of the cell waits for its
    /// result, it is stalled there. Every cell before it was passed, with nothing new to it or its condition not
    /// holding, and every one after it is held, so none of those cells will write what it waits for.
    fn waiting(&self, i: usize, on: Vec<Waited>) -> Decision {
        if let Some(begun) = self.not_begun(i, &on) {
            return begun;
        }
        let at = self.flow.cells()[i].id.clone();
        // A call owed to the cell that has no result is still to come, where the owner turning to the cell left it out
        // of what the work waits for.
        if !self.owed(i).1.is_empty() {
            return Decision::Wait { at, on };
        }
        let mut keys = Vec::new();
        let mut cells = Vec::new();
        for waited in &on {
            let Waited::Precondition { on: key, by } = waited else {
                return Decision::Wait { at, on };
            };
            let mut only_cells = Vec::new();
            for maker in by {
                match maker {
                    Maker::Cell { cell } => only_cells.push(cell),
                    Maker::Owner | Maker::Outside { .. } => return Decision::Wait { at, on },
                }
            }
            keys.push(key.clone());
            cells.extend(only_cells);
        }
        Decision::Stalled {
            at,
            on: keys,
            by: self.stalling(i, cells),
        }
    }

    /// Where the work waits at the cell at this place for preconditions alone, and the cells that write what they need
    /// have all never run, what it waits for is not at that cell but before it: the first cell that applies and has
    /// never run, none of whose blocks that run it has a version, which a person or a source outside the work can write.
    /// A line's messages is no such block: a message asks the line to answer, not to do its work, and reaches it only once
    /// the line has joined the work, so the work never waits for one. The work waits at it for the first version of each
    /// such block.
    /// None where the work waits for anything else, where a cell that writes a precondition has run, or where no such
    /// cell stands before this one.
    fn not_begun(&self, i: usize, on: &[Waited]) -> Option<Decision> {
        if self.ix().open().next().is_some() {
            return None;
        }
        let mut writers = Vec::new();
        for waited in on {
            let Waited::Precondition { by, .. } = waited else {
                return None;
            };
            writers.extend(by.iter().filter_map(|maker| match maker {
                Maker::Cell { cell } => Some(cell),
                _ => None,
            }));
        }
        if writers.is_empty() || writers.into_iter().any(|cell| self.ix().has_finished(cell)) {
            return None;
        }
        let versioned = |block: &BlockId| self.ix().block(block).is_some_and(|versions| versions.count() > 0);
        self.flow.cells()[..i].iter().enumerate().find_map(|(j, cell)| {
            if !self.applies(j) || self.ix().has_finished(&cell.id) || cell.runs_on.iter().any(versioned) {
                return None;
            }
            let on: Vec<Waited> = (cell.runs_on.iter())
                .filter(|block| self.flow.receivers(block).is_none())
                .filter_map(|block| {
                    let by: Vec<Maker> = (self.makers(&[block]).into_iter())
                        .filter(|maker| !matches!(maker, Maker::Cell { .. }))
                        .collect();
                    (!by.is_empty()).then(|| Waited::First {
                        block: block.clone(),
                        by,
                    })
                })
                .collect();
            (!on.is_empty()).then(|| Decision::Wait {
                at: cell.id.clone(),
                on,
            })
        })
    }

    /// The work at its last cell, which nothing new runs, every cell before it passed: the cell has no record, or it
    /// does not end the work and has dealt with all that ran it. What the work waits for is what runs that cell. Where
    /// a person or a source outside the work writes one of those blocks, it waits for them, as it does at a
    /// precondition they make hold ([`Waited::New`]); where only cells do, it is stalled, and each cell that writes it,
    /// the last itself apart, is given with why it does not run.
    fn stalled_at_the_end(&self) -> Decision {
        let cells = self.flow.cells();
        let last = cells.len() - 1;
        let end = &cells[last];
        let mut on: Vec<Waited> = Vec::new();
        for block in &end.runs_on {
            let mut by = self.makers(&[block]);
            by.retain(|maker| !matches!(maker, Maker::Cell { cell } if *cell == end.id));
            if !by.is_empty()
                && !on
                    .iter()
                    .any(|w| matches!(w, Waited::New { block: b, .. } if b == block))
            {
                on.push(Waited::New {
                    block: block.clone(),
                    by,
                });
            }
        }
        let people = (on.iter()).any(|waited| match waited {
            Waited::New { by, .. } => by.iter().any(|m| !matches!(m, Maker::Cell { .. })),
            _ => false,
        });
        if people {
            return Decision::Wait { at: end.id.clone(), on };
        }
        let writers = (end.runs_on.iter())
            .flat_map(|block| self.flow.writers(block))
            .filter(|cell| cell.id != end.id)
            .map(|cell| &cell.id);
        Decision::Stalled {
            at: end.id.clone(),
            on: Vec::new(),
            by: self.stalling(last, writers),
        }
    }

    /// Each of these cells once, in the order of the walk, with why it does not run, the work standing at the cell at
    /// this place: it is held where it stands at or after that cell, skipped where its condition does not hold, and
    /// else has nothing new, since the walk passed it.
    fn stalling<'c>(&self, i: usize, cells: impl IntoIterator<Item = &'c CellId>) -> Vec<Stalling> {
        let mut places: Vec<usize> = cells.into_iter().filter_map(|cell| self.flow.place(cell)).collect();
        places.sort_unstable();
        places.dedup();
        (places.into_iter())
            .map(|j| {
                let cell = &self.flow.cells()[j];
                let why = if j >= i {
                    Unrun::Held
                } else if !self.applies(j) {
                    Unrun::Skipped { on: self.skipped_on(j) }
                } else {
                    Unrun::NothingNew
                };
                Stalling {
                    cell: cell.id.clone(),
                    why,
                }
            })
            .collect()
    }

    /// Who writes any of these blocks, each once, in the order of [`Maker`]: the owner where people write one, or where
    /// what its source writes changes only as the owner acts; else the source outside the work where one does; and each
    /// cell that has one among its outputs.
    fn makers(&self, blocks: &[&BlockId]) -> Vec<Maker> {
        let mut makers = std::collections::BTreeSet::new();
        for block in blocks {
            if let Some(outsiders) = self.flow.outsiders(block) {
                if outsiders.people || outsiders.by_owner {
                    makers.insert(Maker::Owner);
                }
                if let Some(source) = outsiders.outside.as_ref().filter(|_| !outsiders.by_owner) {
                    makers.insert(Maker::Outside { source: source.clone() });
                }
            }
            for cell in self.flow.writers(block) {
                makers.insert(Maker::Cell { cell: cell.id.clone() });
            }
        }
        makers.into_iter().collect()
    }

    /// What is new to the cell at this place: each block that runs it and has a version new to it, in the order the
    /// cell names them; empty where nothing is.
    pub(crate) fn needs(&self, i: usize) -> Vec<Cause> {
        let cell = &self.flow.cells()[i];
        (cell.runs_on.iter())
            .filter_map(|block| {
                // Only whether some version is new, and whether each was written by a cell after this one, is asked: the
                // reading stops at the first that a later cell did not write.
                let (was, mut new) = self.new_versions(&cell.id, block);
                let newest = new.next()?;
                let behind = self.later(&newest, i) && new.all(|v| self.later(&v, i));
                Some(Cause::Changed {
                    block: block.clone(),
                    was,
                    worked: self.worked(&cell.id, block),
                    behind,
                })
            })
            .collect()
    }

    /// The wait of the cell at this place for more of what it gathers ([`Waited::Gathering`]), where these reasons of
    /// its run are all versions of blocks it gathers, fewer of their versions are new to it than its count, and no
    /// gathering of the cell the engine recorded is after the earliest of them; none where the run goes ahead. It reads
    /// no more than the count of new versions of each block, from the latest back, so what it reads does not grow with
    /// what piles up.
    fn gathering(&self, i: usize, because: &[Cause]) -> Option<Waited> {
        let cell = &self.flow.cells()[i];
        let gathers = cell.gathers.as_ref()?;
        let gathered_only = (because.iter())
            .all(|cause| matches!(cause, Cause::Changed { block, .. } if gathers.blocks.contains(block)));
        if because.is_empty() || !gathered_only {
            return None;
        }
        let most = gathers.versions.get() as usize;
        let (mut since, mut gathered): (Option<Seq>, usize) = (None, 0);
        for block in &gathers.blocks {
            let room = most - gathered;
            let (_, new) = self.new_versions(&cell.id, block);
            for v in new.take(room) {
                gathered += 1;
                since = since.into_iter().chain([v.at]).min();
            }
            if gathered >= most {
                return None;
            }
        }
        let since = since?;
        if self.ix().gathered(&cell.id).is_some_and(|at| at > since) {
            return None;
        }
        Some(Waited::Gathering {
            since,
            gathered: gathered as u32,
        })
    }

    /// Whether the version was written by a run of a cell after the one at this place.
    fn later(&self, v: &Raw<'a>, i: usize) -> bool {
        (v.by.and_then(|run| self.ix().run(run)))
            .and_then(|r| self.flow.place(&r.started.cell))
            .is_some_and(|j| j > i)
    }

    /// Why the cell at this place is entered, and what it waits for instead: what is new to it, and the results of the
    /// calls its runs asked for once all are in. While one of them has no result, or a question the cell waits for
    /// stands unanswered, the cell waits for it, and only the owner turning to it enters it meanwhile (and, of a
    /// question alone, what has come to the cell from before it or from outside the work since a run of it was told what
    /// the question was asked on), what it waits for still waited for (design document `data-and-context`, 32, 35), by a
    /// version no run of the cell has seen: none that finished was told it, and none still open holds it. A run so
    /// entered that asks for calls in turn leaves what the owner wrote for the run their results begin; one abandoned
    /// saw nothing, and the cell is entered for it again. A cell a question holds that is owed results all of which
    /// are in is entered for them, with what the owner wrote that is new to it, as one its question does not hold is:
    /// it answers the owner at once (34); one entered for input that came after its question is given the results it
    /// is owed with that input, as is one no question holds.
    fn entering(&self, i: usize) -> (Vec<Cause>, Vec<Waited>) {
        let mut because = self.needs(i);
        let (calls, open) = self.owed(i);
        let held = self.held(i);
        let cell = &self.flow.cells()[i].id;
        // The latest version of the block a run of the cell that was not abandoned was told of: of those that
        // finished, as the index keeps it, and of those still open.
        let seen = |block: &BlockId| {
            let readers = self.readers(cell, block);
            let open = (self.ix().open())
                .filter(|r| readers.contains(&r.started.cell))
                .filter_map(|r| self.ix().told(&r, block))
                .max();
            readers
                .iter()
                .filter_map(|id| self.ix().seen(id, block))
                .max()
                .max(open)
        };
        // A question asked on what a run of the cell was told holds the work only while nothing reaches the cell from
        // before it or from outside the work after that: such an input may answer or undo the question, and the cell
        // is entered for it as for any other, with the question given to it, and for the results it is owed, all of
        // which are in. What the cell was told and did not deal with when it asked, what only a later cell wrote, and
        // the results of calls still to come, are left as they were; so is a cell no run of which was told anything,
        // as one the engine asked a question of ahead of its first run, which the question stands on no input of the
        // cell's to make stale. A message to the cell's line has always come after it, whatever the cell was told: it
        // was sent to the line, not found on what the cell was given. But only a message a round would now be given
        // releases ([`Walk::receives_past`]).
        let released = !held.is_empty()
            && (because.iter()).any(|cause| {
                matches!(cause, Cause::Changed { block, .. }
                if !self.flow.interrupts(block) && match self.flow.receivers(block) {
                    Some(_) => self.receives_past(i, block, seen(block)),
                    None => self.came_after(i, block, seen(block)),
                })
            });
        if !open.is_empty() || (!held.is_empty() && !released) {
            let results = open.is_empty() && !calls.is_empty();
            // The latest version the cell did not write itself: a dialogue the cell answers in holds its own answer
            // after what it was told, which is never new to it.
            let others = |block: &BlockId| {
                let b = self.ix().block(block)?;
                (0..b.count())
                    .rev()
                    .map(|k| self.ix().raw(b, k))
                    .find(|v| !self.own(cell, v))
                    .map(|v| v.at)
            };
            because.retain(|cause| {
                matches!(cause, Cause::Changed { block, .. }
                    if self.flow.interrupts(block) && (results || others(block) > seen(block)))
            });
            if results {
                because.push(Cause::Results { halts: calls });
            }
            let on = if because.is_empty() {
                held.into_iter().chain(open).collect()
            } else {
                Vec::new()
            };
            return (because, on);
        }
        if !calls.is_empty() {
            because.push(Cause::Results { halts: calls });
        }
        (because, Vec::new())
    }

    /// Whether a version of the block that is new to the cell at this place came after the latest a run of it was told
    /// of, `told`, and was not written by a cell after it alone: what such a version is has reached the cell since it
    /// asked what a question holds it for. False where no run of the cell was told the block, so that nothing is after.
    fn came_after(&self, i: usize, block: &BlockId, told: Option<Seq>) -> bool {
        let Some(told) = told else {
            return false;
        };
        let (_, new) = self.new_versions(&self.flow.cells()[i].id, block);
        new.take_while(|v| v.at > told).any(|v| !self.later(&v, i))
    }

    /// Whether a run of the cell at this place would be told of a message of the line's queue later than `told`, the
    /// latest a run of it was, that itself may begin one. A message beyond what one round is given is told to no round
    /// until those before it are dealt with: a run entered for it would be told only what the last one was. One of an
    /// exchange at its limit begins no run of its own.
    fn receives_past(&self, i: usize, block: &BlockId, told: Option<Seq>) -> bool {
        let cell = &self.flow.cells()[i];
        let Some(versions) = self.ix().block(block) else {
            return false;
        };
        let mut counted = BTreeMap::new();
        self.pending(cell, block, versions).any(|k| {
            let v = self.ix().raw(versions, k);
            Some(v.at) > told
                && (self.flow.is_words(block)
                    || v.exchange.is_some_and(|pair| {
                        self.exchange_count(cell, block, versions, pair, &mut counted) < cell.limit
                    }))
        })
    }

    /// Whether the walk, coming to the cell at this place, would do anything at it but pass it.
    fn comes_to(&self, i: usize) -> bool {
        let id = &self.flow.cells()[i].id;
        let (because, on) = self.entering(i);
        !because.is_empty()
            || !on.is_empty()
            || !self.unmet(i).0.is_empty()
            || self.ix().open().any(|r| r.at_rest() && r.started.cell == *id)
    }

    /// The calls the cell at this place is owed the results of, in the order they were made, and those of them that
    /// have no result yet. A call is owed where a run of the cell asked for it as its return was taken, after its last
    /// round ended and before it finished, and no run of the cell that finished since was given it.
    fn owed(&self, i: usize) -> (Vec<HaltId>, Vec<Waited>) {
        let cell = &self.flow.cells()[i];
        let owed: Vec<&Halted> = self.ix().owed(&cell.id);
        let open = (owed.iter())
            .filter(|c| !self.ix().done(c.halt))
            .map(|c| Waited::Halt {
                halt: c.halt,
                on: c.on.clone(),
            })
            .collect();
        (owed.into_iter().map(|c| c.halt).collect(), open)
    }

    /// Where the run's round under way is an act of the engine's, the cell and the block by which it is to begin again
    /// ([`Abandoning::Stopped`]): its own cell, where a block that stops acts and that it watches has a version later
    /// than the one its round was told of, which it did not write; else the first cell before it that applies to which
    /// such a block is new. A lot's check that has no verdict yet is stopped also by a block that stops only such
    /// checks ([`Flow::stops_lot_check`]), new to a cell before it: the work will not merge with this lot, and the
    /// others of it are not to wait for this check. Once the run has its share of the verdict, the works before a
    /// failing one may be landing on it, so that such a block waits for the round to end. None of an agent's round,
    /// which is told to hand in what it has instead.
    fn restarting(&self, run: &RunView<'a>) -> Option<(CellId, BlockId)> {
        let place = self.flow.place(&run.started.cell)?;
        let cells = self.flow.cells();
        let own = &cells[place];
        if own.agent {
            return None;
        }
        let later = (own.runs_on.iter().filter(|block| self.flow.stops_acts(block))).find(|block| {
            let told = self.ix().told(run, block);
            (self.ix().block(block)).is_some_and(|b| {
                (self.ix().candidates_between(b, 0, b.count()).rev())
                    .map(|k| (k, self.ix().raw(b, k)))
                    .take_while(|(_, v)| Some(v.at) > told)
                    .any(|(k, v)| !self.own(&own.id, &v) && self.changes(block, b, k))
            })
        });
        if let Some(block) = later {
            return Some((own.id.clone(), block.clone()));
        }
        let judging = checks_a_lot(self.flow, &own.id) && !self.ix().lot_judged(run.started);
        let stops = |block: &BlockId| self.flow.stops_acts(block) || (judging && self.flow.stops_lot_check(block));
        (0..place).filter(|&j| self.applies(j)).find_map(|j| {
            let block = self.needs(j).into_iter().find_map(|cause| match cause {
                Cause::Changed { block, .. } if stops(&block) => Some(block),
                _ => None,
            })?;
            Some((cells[j].id.clone(), block))
        })
    }

    fn superseded_completion(&self, run: &RunView<'a>) -> Option<BlockId> {
        if !self.flow.completing().contains(&run.started.cell) || run.at_rest() && run.finished.is_some() {
            return None;
        }
        let cell = &self.flow.cells()[self.flow.place(&run.started.cell)?];
        cell.runs_on
            .iter()
            .find(|block| self.latest_meaning(block) > self.ix().told(run, block))
            .cloned()
    }

    /// The cell before the run's that the owner turned to and that is to run, with the block by which the owner turned
    /// to it and its latest version, where there is one: the round under way of the run is then told to hand in what it
    /// has. Of the cells before the run's that apply, the first to which something that
    /// [interrupts](Flow::interrupts) is new, whose preconditions hold, that is at no limit, that the pause lets run,
    /// and that has no run at rest of its own.
    fn stopping(&self, run: &RunView<'a>) -> Option<(CellId, BlockId, Seq)> {
        let place = self.flow.place(&run.started.cell)?;
        let paused = self.paused();
        let stopped = |j: usize, because: &[Cause]| self.stopped_at(j, because, None).is_some();
        (0..place).filter(|&j| self.applies(j)).find_map(|j| {
            let cell = &self.flow.cells()[j];
            if self.ix().open().any(|r| r.started.cell == cell.id) {
                return None;
            }
            let (because, _) = self.entering(j);
            let block = because.iter().find_map(|cause| match cause {
                Cause::Changed { block, .. } if self.flow.interrupts(block) => Some(block.clone()),
                _ => None,
            })?;
            let held = !self.unmet(j).0.is_empty()
                || self.held_up_to(j)
                || self.at_limit(cell, &because).is_some()
                || (paused && !self.for_the_owners_words(j, &because, None))
                || stopped(j, &because);
            // The latest version of the block that the cell did not write itself: what the owner turned to it by.
            let b = self.ix().block(&block)?;
            let version = (0..b.count())
                .rev()
                .map(|k| self.ix().raw(b, k))
                .find(|v| !self.own(&cell.id, v))?
                .at;
            (!held).then(|| (cell.id.clone(), block, version))
        })
    }

    /// Whether one of these reasons of a run of the cell at this place, which starts at `before` (now where `None`), is
    /// the owner's since the cell last ran: the owner's words to it, written
    /// after the start of its latest run that finished dealing with something, or with none after the start of its
    /// first run, after the version the cell consumed, and before `before`. A cell with no record and one with a record
    /// so both count it until a run of it finishes, whatever runs were abandoned since. A cell no run of which has
    /// started has not run, and answers no one: a work added paused begins nothing. Of the owner's messages to the
    /// cell's line, one that a run of the cell that began while what holds the work back now held it, and finished, was
    /// given counts no more: such a run replied to it before its return was taken, and the line does what it asks once
    /// the work goes on (decision a-held-back-work-holds-an-answer-and-answers-messages).
    fn for_the_owners_words(&self, i: usize, because: &[Cause], before: Option<Seq>) -> bool {
        let cell = &self.flow.cells()[i];
        let earlier = |at: Seq| before.is_none_or(|before| at < before);
        // A run that only asked for calls dealt with nothing: the cell has not run for anything by it.
        let dealt = |f: &Finished| f.dealt_with.as_ref().is_none_or(|d| !d.is_empty());
        let record = (self.ix().finished_of(&cell.id).rev())
            .find(|f| earlier(f.run.started.at) && earlier(f.finish.at) && dealt(f.finish))
            .map(|f| f.run.started.at);
        let since = match record {
            Some(since) => since,
            None => match self.ix().runs_of(&cell.id).next() {
                Some(first) if earlier(first.started.at) => first.started.at,
                _ => return false,
            },
        };
        // The latest version of the owner's messages a run of the cell that began while what holds the work back now
        // held it, and finished, was given: the driver takes the return of such a run only once the line replied to
        // what it was given. A run that ended asking for calls, as for the `conversation` that replies, was taken
        // before any reply.
        let held_back_since = self.held_back_since();
        let answered = |block: &BlockId| {
            (self.ix().finished_of(&cell.id).rev())
                .take_while(|f| f.run.started.at > since)
                .filter(|f| earlier(f.finish.at) && began_while_held_back(held_back_since, f.run.started.at))
                .filter(|f| self.ix().halts_of(f.run.started.run).next().is_none())
                .filter_map(|f| self.ix().told(&f.run, block))
                .max()
        };
        let owners = |block: &BlockId, was: Option<Seq>| {
            // Only the owner's words are theirs: no version of another block is read for it.
            if !self.flow.is_words(block) {
                return false;
            }
            let Some(b) = self.ix().block(block) else {
                return false;
            };
            let after = was.max(answered(block));
            (0..b.count())
                .rev()
                .map(|k| (k, self.ix().raw(b, k)))
                .take_while(|(_, v)| v.at > since && Some(v.at) > after)
                .any(|(k, v)| v.by.is_none() && earlier(v.at) && self.changes(block, b, k))
        };
        because.iter().any(|cause| match cause {
            Cause::NoRecord => cell.runs_on.iter().any(|block| owners(block, None)),
            Cause::Changed { block, was, .. } => owners(block, *was),
            Cause::Results { .. } => false,
        })
    }

    /// Whether the work is paused: the latest of its pauses and lettings on that bears on it now ([`Pause::counts`])
    /// is a pause.
    fn paused(&self) -> bool {
        self.ix().pauses_back().find(|p| p.counts()).is_some_and(|p| p.paused)
    }

    /// The value of the block whose source holds back the work's rounds, where it holds them back: its value now is
    /// not its default ([`crate::Outsiders::holds_rounds`]). None where the flow has no such block, or its value now is
    /// its default.
    fn stop_value(&self) -> Option<&str> {
        let (block, default) = self.flow.holds_rounds()?;
        let value = self.value_now(block)?;
        (Some(value) != default).then_some(value)
    }

    /// Where the block whose source holds back the work's rounds came to hold them back as it does now: its versions,
    /// and the position of the first of those, read back from the latest, whose value is not its default. None where
    /// the flow has no such block, or it lets the rounds go on now ([`Walk::stop_value`]).
    fn came_to_stop(&self) -> Option<(Versions<'a>, usize)> {
        let (block, default) = self.flow.holds_rounds()?;
        let versions = self.ix().block(block)?;
        let stops = |k: usize| (self.ix().raw(versions, k).value).is_some_and(|value| Some(value) != default);
        let mut first = versions.count();
        while first > 0 && stops(first - 1) {
            first -= 1;
        }
        (first < versions.count()).then_some((versions, first))
    }

    /// Where the work came to be held back as it is now ([`held_back_since`]): the earlier of where the stretch of
    /// pauses that holds it began and where the block whose source holds back its rounds came to hold them back.
    fn held_back_since(&self) -> Option<Seq> {
        let stopped = (self.came_to_stop()).map(|(versions, first)| self.ix().raw(versions, first).at);
        [self.ix().paused_since(), stopped].into_iter().flatten().min()
    }

    /// The value that holds back the run of the cell at this place for these reasons ([`Walk::stop_value`]), where it
    /// does: the run is not for the owner's words to the cell, read before the place `before` (now where `None`), nor of
    /// a cell that takes the turn of a work that stood in its project's queue to check and merge
    /// as the value came to hold it back ([`Walk::queued_as_stopped`]), and the cell is an agent's, or the work has
    /// begun no round of a cell that takes a slot.
    fn stopped_at(&self, i: usize, because: &[Cause], before: Option<Seq>) -> Option<&str> {
        let value = self.stop_value()?;
        if self.for_the_owners_words(i, because, before) {
            return None;
        }
        self.keeps(i).then_some(value)
    }

    /// Whether a value that holds back the work's rounds keeps a round of the cell at this place from beginning.
    fn keeps(&self, i: usize) -> bool {
        let cell = &self.flow.cells()[i];
        // A work already in its project's queue to check and merge finishes there: a cell that takes the turn still
        // begins.
        if cell.turn && self.queued_as_stopped() {
            return false;
        }
        cell.agent || !self.has_begun()
    }

    /// Whether the work stood in its project's queue to check and merge as the block whose source holds back its rounds
    /// came to hold them back: on the records before the first of the versions that hold them back now, after one that
    /// let them go on since the latest reopen, the walk stood where a hold of the turn or a wait for it goes on. False
    /// where the block lets the rounds go on, or never did since the latest reopen: a work that never ran was in no
    /// queue.
    fn queued_as_stopped(&self) -> bool {
        let Some((versions, first)) = self.came_to_stop().filter(|&(_, first)| first > 0) else {
            return false;
        };
        let ran = self.ix().raw(versions, first - 1).at;
        let records = self.ix().records();
        if (self.ix().last_read(&records.reopens, |at| *at)).is_some_and(|reopen| *reopen > ran) {
            return false;
        }
        let stopped = self.ix().raw(versions, first).at;
        stays_before(self.flow, records, Some(stopped), Stay::Want)
    }

    /// Whether a round of a cell that takes a slot began, of any run of the work.
    fn has_begun(&self) -> bool {
        (self.flow.cells().iter())
            .filter(|cell| cell.slot)
            .any(|cell| self.ix().runs_of(&cell.id).any(|run| run.began > 0))
    }

    /// Whether the engine paused the work since the run's last round, which has ended, began, and the work was not let
    /// on since: as it does where the round's failure pauses it, or where the round took the work over its budget,
    /// which its carrier says before the round's end. The engine's pause of the works going on as it starts is none of
    /// these.
    fn paused_by_its_failure(&self, run: &RunView<'a>) -> bool {
        // default: where the last round has not ended or none began, the engine did not pause the work for it.
        let Some(began) = self.ix().last_round(run.started.run).filter(|_| run.ended == run.began) else {
            return false;
        };
        let let_on = self.ix().pauses_back().find(|p| !p.paused).map(|p| p.at);
        // default: a work never let on since its pauses is read from the round's beginning.
        let after = let_on.map_or(began, |at| at.max(began));
        (self.ix().pauses_back())
            .take_while(|p| p.at > after)
            .any(|p| p.paused && p.by == Pauser::Engine && p.batch.is_none())
    }

    /// The wait for the owner where the run these causes call for would be one too many: a way round, where a cell
    /// that wrote what is new to the cell has sent it back as many times in a row as the cell's limit allows (plan,
    /// D2); or an entering for the results of its calls, after as many of its runs in a row each asked for calls and
    /// dealt with nothing as its limit of calls allows (plan, D1); or an entering for nothing new, after as many of its
    /// returns in a row that asked for no call left what it would be entered for as its limit of leaves allows. All
    /// count since the owner last let the cell go on.
    fn at_limit(&self, cell: &Cell, because: &[Cause]) -> Option<Waited> {
        let let_go = self.ix().let_go(&cell.id);
        if way_round(because, |cause| self.ix().goes_forward(cause))
            && let Some(waited) = self.sent_back_to_the_limit(cell, because, let_go)
        {
            return Some(waited);
        }
        if because.iter().any(|c| matches!(c, Cause::Results { .. })) {
            // The cell's runs that finished, from the latest back, those that started at or before the letting go
            // passed over: where none before a run started after it, the count stops there.
            let mut runs = 0usize;
            for f in self.ix().call_steps(&cell.id) {
                if let_go.is_some_and(|at| f.highest <= at) {
                    break;
                }
                if let_go.is_some_and(|at| f.start <= at) {
                    continue;
                }
                if !f.asks_only {
                    break;
                }
                runs += 1;
            }
            // The flow's limit is the number of such runs at which the cell stops. A line is the most such runs in a
            // row that its history holds as usual, so the cell stops at the first run past it, and a row as long as
            // the line is let end.
            // default: a cell whose latest run was given no line, the history having too few rows or the run having
            // been kept before lines were, stops at the number the flow writes.
            let stops_at = calls_line_in(self.ix(), &cell.id).map_or(cell.calls, |line| line.allowed + 1);
            if runs >= stops_at as usize {
                return Some(Waited::Calls { runs: runs as u32 });
            }
        }
        self.left_to_the_limit(cell, because, let_go)
    }

    /// The wait where the cell would be entered for nothing but versions of blocks that run it which its last returns
    /// that asked for no call, as many in a row as its limit of leaves allows, were each told and left undealt with
    /// (design document `data-and-context`, 6): the cell is not entered again for what it has left that many times
    /// with nothing new to it. A run was told what the entering starts from where the version it was told of says what
    /// that one does: a version written over it that changes nothing in meaning is no new data. A run that asked for
    /// calls is passed over, as the limit of calls counts the rows of those; a run that was hurried to hand in what it
    /// had ends the row, which it did not leave of its own accord. The runs count from the owner's last letting the
    /// cell go on.
    fn left_to_the_limit(&self, cell: &Cell, because: &[Cause], let_go: Option<Seq>) -> Option<Waited> {
        // A reason other than a version new to the cell, the results of calls or a first run, is something new.
        let blocks: Vec<&BlockId> = (because.iter())
            .map(|cause| match cause {
                Cause::Changed { block, .. } => Some(block),
                Cause::NoRecord | Cause::Results { .. } => None,
            })
            .collect::<Option<_>>()?;
        if blocks.is_empty() {
            return None;
        }
        // The version each would start from; a block nothing is told of has none to have been left.
        let basis = self.basis(cell);
        // What the run was told is read before what woke it, so that the entries read of a run are the same whatever
        // woke it: two histories that end alike but for what woke the cell's latest run are read alike.
        let left = |run: &RunView<'a>| {
            blocks.iter().all(|block| {
                let version = basis.get(*block).copied().flatten();
                let told_the_same = version.is_some() && self.say_the_same(block, self.ix().told(run, block), version);
                told_the_same
                    && (run.started.because.iter()).any(|c| matches!(c, Cause::Changed { block: b, .. } if b == *block))
            })
        };
        let mut row = 0u32;
        for run in self.ix().unasked_of(&cell.id).rev() {
            if let_go.is_some_and(|at| run.started.at <= at) {
                break;
            }
            // A run that said its cell waits left what ran it for after the answer, and ends the row.
            let waited =
                (run.finished).is_some_and(|f| f.waits_for_questions.as_ref().is_some_and(|names| !names.is_empty()));
            if waited || self.ix().hurried_of(run.started.run).next().is_some() || !left(&run) {
                break;
            }
            row += 1;
            if row >= cell.leaves {
                return Some(Waited::Left {
                    blocks: blocks.iter().map(|block| (*block).clone()).collect(),
                    runs: row,
                });
            }
        }
        None
    }

    /// Whether the version of the block at the place `told` and the one at the place `version` say the same: none
    /// after the first up to the second changes the block's meaning, so that a cell told of the one is taken to have
    /// the other ([`Meanings::same_meaning`], which reads the versions between them and no more). False where either is
    /// none or is no version of the block, or the first is after the second, which no run's telling is.
    fn say_the_same(&self, block: &BlockId, told: Option<Seq>, version: Option<Seq>) -> bool {
        let (Some(told), Some(version)) = (told, version) else {
            return false;
        };
        if told == version {
            return true;
        }
        let Some(b) = self.ix().block(block) else {
            return false;
        };
        let position = |place: Seq| self.ix().first_at(b, place, b.count());
        let (Some(p), Some(q)) = (position(told), position(version)) else {
            return false;
        };
        p <= q && self.meanings.same_meaning(block, b, p, q)
    }

    /// Where a run of the cell last handed in new content of the work's branch ([`crate::flow::Outsiders::content`])
    /// after this place; none where none did.
    fn new_content(&self, cell: &CellId, after: Option<Seq>) -> Option<Seq> {
        (self.flow.content())
            .filter_map(|block| {
                let b = self.ix().block(block)?;
                (0..b.count())
                    .rev()
                    .map(|k| (k, self.ix().raw(b, k)))
                    .take_while(|(_, v)| after.is_none_or(|at| v.at > at))
                    .find(|(k, v)| self.own(cell, v) && self.changes(block, b, *k))
                    .map(|(_, v)| v.at)
            })
            .max()
    }

    /// The wait where a cell that wrote what is new to the cell has sent it back, in a row, as many times as the
    /// cell's limit allows. A cell sends this one back in a run of its own that wrote a version, changing its meaning,
    /// of a block that runs this one; a run of it that dealt with something and wrote none is a pass, which starts its
    /// count anew, and a run that dealt with nothing is passed over. Only runs after the cut count: the latest of the
    /// owner's last letting the cell go on, the start of the cell's latest run with a reason from before it, and the
    /// latest new content of the work's branch a run of the cell handed in. Of several senders at the limit, the one
    /// with the longest row, the first in the order of the flow where they tie.
    fn sent_back_to_the_limit(&self, cell: &Cell, because: &[Cause], let_go: Option<Seq>) -> Option<Waited> {
        // The latest start of a finished run with a reason from before the cell is the latest after the letting go
        // too, where one is after it; where none is, the letting go is the cut either way.
        let cut = self.ix().forward(&cell.id).max(let_go);
        // Whether the run sent a cell back through a block that runs this one: it wrote a version of such a block that
        // changes its meaning and is no point the owner ruled on.
        let sends = |run: &RunView<'a>| {
            let Some(f) = run.finished else {
                return false;
            };
            (f.writes.iter()).filter(|w| cell.runs_on.contains(&w.block)).any(|w| {
                let Some(b) = self.ix().block(&w.block) else {
                    return false;
                };
                let Some(first) = self.ix().first_at(b, f.at, b.count()) else {
                    return false;
                };
                (first..b.count())
                    .map(|k| (k, self.ix().raw(b, k)))
                    .take_while(|(_, v)| v.at == f.at)
                    .any(|(k, v)| {
                        v.by == Some(run.started.run) && self.changes(&w.block, b, k) && !self.ruled(&w.block, &v)
                    })
            })
        };
        // The cells whose runs wrote the versions that are the reasons of this run, in the order of the flow.
        let mut senders: Vec<(usize, &CellId)> = (because.iter())
            .filter_map(|cause| match cause {
                Cause::Changed { block, .. } => Some(self.new_to(&cell.id, block).1),
                _ => None,
            })
            .flatten()
            .filter_map(|v| v.by.and_then(|run| self.ix().run(run)))
            .filter_map(|r| self.flow.place(&r.started.cell).map(|place| (place, &r.started.cell)))
            .collect();
        senders.sort();
        senders.dedup();
        let longest = |cut: Option<Seq>| {
            (senders.iter())
                .map(|&(place, sender)| {
                    // The sender's runs that finished after the cut, from the latest back, while each sent the cell back;
                    // a run that dealt with nothing is passed over.
                    let mut row = 0u32;
                    for f in self.ix().finished_of(sender).rev() {
                        if cut.is_some_and(|at| f.finish.at <= at) {
                            break;
                        }
                        if f.finish.dealt_with.as_ref().is_some_and(Vec::is_empty) {
                            continue;
                        }
                        if !sends(&f.run) {
                            // Nor is a run that waits for an answer and sent nothing a pass.
                            if f.finish
                                .waits_for_questions
                                .as_ref()
                                .is_some_and(|names| !names.is_empty())
                            {
                                continue;
                            }
                            break;
                        }
                        row += 1;
                    }
                    (row, place, sender)
                })
                .filter(|(row, ..)| *row >= cell.limit)
                .max_by_key(|(row, place, _)| (*row, std::cmp::Reverse(*place)))
                .map(|(row, _, sender)| Waited::Limit {
                    runs: row,
                    by: sender.clone(),
                })
        };
        // The new content is looked for only where a row is at the limit without it, so that a cell that is not stopped
        // reads no more of its history for it.
        let stopped = longest(cut)?;
        match self.new_content(&cell.id, cut) {
            Some(at) => longest(Some(at)),
            None => Some(stopped),
        }
    }
}

/// The calls the run, which finished so, asked for as its return was taken: those made after its last round ended and
/// before it finished. The one reading of a run's calls that the calls a cell is owed and the limit of calls share, and
/// by which the history of the limit is counted ([`streaks`]).
fn asked_by<'a>(ix: &Indexed<'a>, run: RunId, finish: &'a Finished) -> impl Iterator<Item = &'a Halted> {
    let ended = ix.last_return(run).map(|r| r.at);
    ix.halts_of(run)
        .filter(move |c| ended.is_none_or(|e| c.at > e) && c.at < finish.at)
}

/// Whether the run asked for calls and dealt with nothing, and made no progress: no request it asked was new to its
/// cell's row of calls ([`crate::records::CallEvidence::NewRequests`]), and its branch tree was not
/// ([`crate::records::CallEvidence::BranchTree`]), as the limit of calls counts a run.
pub(crate) fn asks_only(ix: &Indexed<'_>, run: &Fin<'_>) -> bool {
    run.finish.dealt_with.as_ref().is_some_and(Vec::is_empty)
        && !ix.progressed(run.run.started.run)
        && asked_by(ix, run.run.started.run, run.finish).next().is_some()
}

/// The cell's row of calls: its runs that finished, from the latest back, while each dealt with nothing and asked for
/// calls, however they were counted by the limit of calls, each with the calls it asked. The runs of the row alone are
/// read, so that what a reading of it takes grows with the row, not with the work's history.
fn call_row<'a, 'i>(ix: &'i Indexed<'a>, cell: &'i CellId) -> impl Iterator<Item = (RunId, Vec<HaltId>)> + 'i {
    ix.finished_of(cell).rev().map_while(move |fin| {
        if fin.finish.dealt_with.as_ref().is_none_or(|dealt| !dealt.is_empty()) {
            return None;
        }
        let run = fin.run.started.run;
        let asked: Vec<HaltId> = asked_by(ix, run, fin.finish).map(|call| call.halt).collect();
        (!asked.is_empty()).then_some((run, asked))
    })
}

/// The calls the cell's runs asked for in its row of calls ([`call_row`]), the latest run's calls first. The row a run
/// whose return is being taken is in, which that run is not yet in.
pub fn asked_in_call_row(records: &Records, cell: &CellId) -> Vec<HaltId> {
    records.with_index(|index, _, _| {
        let ix = Indexed::new(records, index);
        call_row(&ix, cell).flat_map(|(_, asked)| asked).collect()
    })
}

/// The git trees of the work's branch that the runs of the cell's row of calls ([`call_row`]) kept, the latest run's
/// first.
pub fn trees_in_call_row(records: &Records, cell: &CellId) -> Vec<String> {
    records.with_index(|index, _, _| {
        let ix = Indexed::new(records, index);
        call_row(&ix, cell)
            .filter_map(|(run, _)| ix.branch_tree(run).map(str::to_string))
            .collect()
    })
}

/// Whether a run for these reasons is a way round: something new runs it, and no reason goes forward: every new
/// version was written by a cell after it or is other agents' messages.
fn way_round(because: &[Cause], goes_forward: impl Fn(&Cause) -> bool) -> bool {
    because.iter().any(|c| matches!(c, Cause::Changed { .. })) && !because.iter().any(goes_forward)
}
