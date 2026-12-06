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
//! ([`Decision::Hurry`]), or, where it is an act of the engine's, which has nothing to hand in, or the last cell, whose
//! finish ends the work, is stopped; nothing else begins until it has ended, and what it left
//! undealt with is still new to its cell, which runs again later. A work has ended when its last
//! cell has a record or its item is cancelled and not reopened since; a reopened work is walked from its records as any
//! other, what its cancel abandoned leaving no record.
//!
//! A pause of the work changes none of this order. It holds back the run the walk comes to, unless one of that run's
//! reasons is a note a person wrote, or the owner turning to the cell, since the cell last ran (since the run of its
//! record started, or with no record its first run): a paused work holds everything it would do by itself, still
//! answers the owner, and lets nothing else a person writes pass. Such a run has its rounds while the work is paused
//! ([`hold`]), and once it has finished what it wrote waits, as anything else does, for the work to be let on.
//!
//! The walk reads whether a slot is free and whether it is the work's turn to check and merge from what the scheduler
//! gives it ([`Room`]): where no slot is free, a cell that takes one waits for it before it runs, a run that answers a
//! note as much as any other; where it is not the work's turn, a cell that takes the turn waits for it, and the turn is
//! asked after the pause and before the slot.

use std::collections::{BTreeMap, BTreeSet};

use crate::flow::{BlockId, Cell, CellId, Condition, Flow, TestKind, TestName};
use crate::questions::{self, Standing as Question};
use crate::records::{
    CallsLine, Cause, Finished, HaltId, Halted, Outsider, Pause, Pauser, PutIn, RecordFault, Records, RunId, Seq,
    Started, Who, Write,
};
use crate::room::{Room, TurnWait};
use crate::run::{Asked, Hold, Standing, Told};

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
    /// The work is paused, and what it would do next is run this cell, none of whose reasons is a change of a note a
    /// person made: that run waits for the work to be let on. A cell one of whose reasons is such a change runs as if
    /// the work were not paused, and what begins no run is decided so too: a run at rest goes on, rests or is
    /// abandoned.
    Paused { cell: CellId },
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
        /// last cell, which has no record.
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Its last cell, the merge, has a record.
    Merged,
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
    /// The owner turned to this cell before it, by a new version of this block, and the cell is to run first: the
    /// round under way, which cannot be told to hand in what it has, is stopped, and its cell runs again later (design
    /// document `data-and-context`, 35). A round cannot be told where its cell is an act of the engine's, which has
    /// nothing to hand in, or the flow's last, whose finish ends the work with no later run.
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
    /// The cell's last runs, this many in a row, each asked for calls and dealt with nothing, and it would be entered
    /// again for their results: the owner lets it go on or cancels the work.
    Calls { runs: u32 },
    /// A free slot: the cell takes one, and as many rounds that take one are under way as the engine has slots. The
    /// engine gives it the first that comes free, in its order.
    Slot,
    /// The turn of the work's project: the cell takes it, and another work of the project holds it, or has wanted it
    /// longer: whose it is, and since when the work has wanted it, as the room says. The engine gives it to the work
    /// that has wanted it longest once the work that holds it lets go.
    Turn(TurnWait),
    /// The owner's answer to the latest version of this question, which the cell asked and waits for.
    Answer { question: String },
    /// A precondition does not hold, and only this run's cell can make it hold, which it does not before the source
    /// outside the work writes a new version of a block that runs it: the run said that what it wrote, this block among
    /// it, waits for that (the run's `waits_for`), and none has come yet.
    Outside { source: String, run: RunId, block: BlockId },
    /// The work stands at its last cell, which nothing new runs, and a new version of this block, which runs it, is
    /// what it waits for: each of these can write one, a person or a source outside the work among them, and a cell
    /// among them writes one only where it runs, which it does not.
    New { block: BlockId, by: Vec<Maker> },
}

/// Who can make a precondition hold, by writing a block its test reads: the flow says who writes each block.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Maker {
    /// The owner, as people write the block.
    Owner,
    /// This source outside the work, such as the items the work depends on as they merge.
    Outside { source: String },
    /// The cell, by what its next run writes.
    Cell { cell: CellId },
}

/// What the work does next, were nothing outside its records to hold it back ([`Room::FREE`]).
pub fn decide(flow: &Flow, records: &Records) -> Decision {
    decide_in(flow, records, Room::FREE)
}

/// How a work on these records ended, as the walk reads an end, by the last cell of its flow alone: merged, where that
/// cell has a run that finished; else, where no run of the work is open and no round of it is under way, a round being
/// stopped included, merged where a merge request the engine sent landed, else cancelled or merged outside the engine,
/// whichever stands; none where it has not ended. So a work that ended is read as ended from its records and its flow's
/// last cell, whatever else that flow holds, and nothing of it is running (decisions
/// a-work-that-ended-stays-on-its-version, a-work-is-ended-only-when-no-round-of-it-is-under-way and
/// a-landed-merge-ends-the-work-as-merged).
pub fn ended(last: &CellId, records: &Records) -> Option<End> {
    let finished = |run| records.finished.iter().any(|f| f.run == run);
    if (records.started.iter()).any(|s| &s.cell == last && finished(s.run)) {
        return Some(End::Merged);
    }
    let abandoned = |run| records.abandoned.iter().any(|a| a.run == run);
    let open = (records.started.iter()).any(|s| !finished(s.run) && !abandoned(s.run));
    if open {
        return None;
    }
    // Only a work that was stopped, or whose merge landed, is asked whether a round of it is still under way: it has
    // ended once the round being stopped, or the merge round that is to return, has. A merge round that returned
    // finishing nothing leaves the work merged all the same: the merge is on main.
    if round_under_way(records) {
        return None;
    }
    records
        .merge_landed()
        .map(|_| End::Merged)
        .or_else(|| stopped_as(records))
}

/// How a work on these records that a person stopped from outside, and a round of which is still under way, ends once
/// that round has come back; none where it was not stopped, or no round of it is under way. Until then it has not ended
/// ([`ended`]), and what would hold back nothing of an ended work holds back nothing of it.
pub fn stopping(records: &Records) -> Option<End> {
    stopped_as(records).filter(|_| round_under_way(records))
}

/// How the work ends where it was stopped from outside: by its cancel or by its merge outside the engine, whichever
/// stands. A cancel stands only where no merge outside the engine came after it, and none is made after one.
fn stopped_as(records: &Records) -> Option<End> {
    match (records.cancelled(), records.merged_outside()) {
        (_, Some(outside)) if records.cancelled().is_none_or(|cancel| cancel < outside.at) => Some(End::MergedOutside),
        (Some(_), _) => Some(End::Cancelled),
        _ => None,
    }
}

/// Whether a round of any run of the records began and has not ended, in one pass over the rounds.
fn round_under_way(records: &Records) -> bool {
    let mut under_way: BTreeMap<RunId, isize> = BTreeMap::new();
    for round in &records.rounds {
        *under_way.entry(round.run).or_default() += 1;
    }
    for returned in &records.returned {
        *under_way.entry(returned.run).or_default() -= 1;
    }
    under_way.values().any(|rounds| *rounds > 0)
}

/// Where a work on these records that ended as `end` says ended: at its cancel that stands, at its end as merged by a
/// pull request outside the engine, or at its merge's finish, the last finish of all; where the merge landed, at the
/// latest of that, the landing and the ends of the rounds and of the runs after it, so that nothing the failure of the
/// merge round added, nor what a cell before the merge did on records kept before a landed merge ended a work, is read
/// as after the end; none where the records hold no such entry. The engine lets go of what the work holds outside from
/// there, and the page says when the work ended by the time of it.
pub fn ended_at(end: End, records: &Records) -> Option<Seq> {
    match end {
        End::Cancelled => records.cancelled(),
        End::MergedOutside => records.merged_outside().map(|outside| outside.at),
        End::Merged => {
            let finish = records.finished.iter().map(|f| f.at).max();
            match records.merge_landed() {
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

/// What the work does next, in the room the engine leaves it: where it is not the work's turn a cell that takes the
/// turn waits for it, and where no slot is free a cell that takes one waits for it.
pub fn decide_in(flow: &Flow, records: &Records, room: Room) -> Decision {
    if let Err(fault) = check(records) {
        return Decision::Fault(fault);
    }
    decide_on(&Walk::new(flow, records), room)
}

/// What the work does next on a walk already made of its records, which the records are not at fault for: the same as
/// [`decide_in`] on them, for whoever has the walk for another reason as well.
pub(crate) fn decide_on(walk: &Walk<'_>, room: Room) -> Decision {
    let (flow, records) = (walk.flow, walk.records);
    let cells = flow.cells();
    if let Some(end) = ended(&cells[cells.len() - 1].id, records) {
        return Decision::Ended(end);
    }
    if let Some(stopped) = records.stopped()
        && let Some(run) = walk.runs.values().find(|r| r.open())
    {
        // Nothing of a stopped work goes on: each run that is still open is abandoned, whatever it is doing.
        let outside = records.merged_outside().is_some_and(|outside| outside.at == stopped);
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
    if records.merge_landed().is_some()
        && let Some(run) = walk.runs.values().find(|r| r.at_rest())
    {
        return Decision::Abandon {
            cell: run.started.cell.clone(),
            run: run.started.run,
            because: Abandoning::MergeLanded,
        };
    }
    // One round of a work at a time: a round being stopped is under way until it has ended, and nothing else begins.
    if let Some(run) = walk.runs.values().find(|r| r.began > r.ended && !r.open()) {
        return Decision::Busy {
            cell: run.started.cell.clone(),
            run: run.started.run,
        };
    }
    // A round under way is dealt with only for a cell before it that the owner turned to.
    if let Some(run) = walk.runs.values().find(|r| r.under_way()) {
        if let Some((turned_to, block, version)) = walk.stopping(run) {
            // An agent's round is told to hand in what it has, and its cell runs again later. An act of the engine's
            // has nothing to be told, and the last cell's finish ends the work, with no later run: each is stopped.
            let tells = (walk.flow.place(&run.started.cell)).is_some_and(|i| i + 1 < cells.len() && cells[i].slot);
            if !tells {
                return Decision::Abandon {
                    cell: run.started.cell.clone(),
                    run: run.started.run,
                    because: Abandoning::Stopped { cell: turned_to, block },
                };
            }
            let told =
                (records.hurried.iter()).any(|h| h.run == run.started.run && h.block == block && h.version == version);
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
    for run in walk.runs.values().filter(|r| r.at_rest()) {
        if (walk.flow.place(&run.started.cell)).is_none_or(|i| !walk.applies(i)) {
            return Decision::Abandon {
                cell: run.started.cell.clone(),
                run: run.started.run,
                because: Abandoning::NoLongerApplies,
            };
        }
    }
    // What only a source outside the work can make hold, of the cells passed, which holds back whatever the walk comes
    // to after them.
    let mut held: Vec<Waited> = Vec::new();
    for (i, cell) in cells.iter().enumerate() {
        // A cell that is skipped holds nothing, its questions included: nothing runs it to take the answer.
        if !walk.applies(i) {
            continue;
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
            walk.waiting(i, on)
        };
        if let Some(run) = walk.runs.values().find(|r| r.at_rest() && r.started.cell == cell.id) {
            let mut on = walk.open_calls(run);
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
        let (because, mut on) = walk.entering(i);
        // A precondition that does not hold holds the work at its cell whether or not something new runs the cell: a
        // gate guards what comes after it as much as its own cell.
        on.extend(gates);
        if because.is_empty() {
            if on.is_empty() {
                continue;
            }
            return wait(on);
        }
        on.extend(walk.at_limit(cell, &because));
        if !on.is_empty() || !held.is_empty() {
            return wait(on);
        }
        // A pause holds back the run, unless it is for a note a person wrote or the owner turning to the cell:
        // everything before this is decided whether or not the work is paused.
        if paused(records) && !walk.for_a_note(i, &because, None) {
            return Decision::Paused { cell: cell.id.clone() };
        }
        if let Some(turn) = room.turn.filter(|_| cell.turn) {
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
    walk.stalled_at_the_end()
}

/// The blocks of the run's cell that would let the work go on, where it could not go on with the run finished as it is
/// given: it deals with these blocks and writes these. The walk is taken on the records with that finish added, and where
/// it leaves the work waiting for what cells write (`leaves_to_cells`), each block the cell may write that is none of the
/// cell's dialogues, none that runs the cell itself, not written by this finish and with no version that holds something
/// is tried: written in turn alone, and, of a choice, with each of its values in turn. Those after which the work is no
/// longer so held are the answer, any one of which will do. Where none does alone, because the work needs several of
/// them, the blocks that are no choice are written all at once, and, where the work then goes on, each is taken away in
/// the order the cell lists them and kept away where the work still goes on: what is left is the answer, all of which
/// are needed.
/// None where the work is not held so, or where no block of the cell would let it go on: that stall is the flow's,
/// which a return of this cell cannot mend. `choices` are the blocks that are choices with their values.
pub fn stuck_blocks(
    flow: &Flow,
    records: &Records,
    run: RunId,
    dealt_with: &[BlockId],
    writes: &[Write],
    choices: &BTreeMap<BlockId, Vec<String>>,
) -> Vec<BlockId> {
    let Some(cell) = (records.started.iter().find(|s| s.run == run))
        .and_then(|s| flow.place(&s.cell))
        .map(|i| &flow.cells()[i])
    else {
        return Vec::new();
    };
    // The records are copied once for the whole call: the finish is added to the copy, and the blocks tried are put into
    // its writes in place of those tried before, so that the walk is read on the same records every time but for what is
    // tried. Whether the work is still held for what cells write, the finish being given these blocks too, each with the
    // value that stands in for it.
    let mut with = records.clone();
    let at = with.next_place();
    with.finished.push(Finished {
        run,
        at,
        writes: writes.to_vec(),
        dealt_with: Some(dealt_with.to_vec()),
        waits_for: None,
    });
    let mut stalled = |extra: &[(&BlockId, Option<&str>)]| {
        let finish = with.finished.last_mut().expect("the finish added above");
        finish.writes.truncate(writes.len());
        finish.writes.extend(extra.iter().map(|(block, value)| Write {
            block: (*block).clone(),
            meaning_unchanged: false,
            value: value.map(str::to_string),
            empty: false,
        }));
        leaves_to_cells(&decide_in(flow, &with, Room::FREE))
    };
    if !stalled(&[]) {
        return Vec::new();
    }
    let dialogues: Vec<&BlockId> = (cell.dialogues.keys())
        .chain(cell.verdicts.values().map(|v| &v.dialogue))
        .collect();
    let candidates: Vec<&BlockId> = (cell.outputs.iter())
        .filter(|block| !dialogues.contains(block) && !cell.runs_on.contains(*block))
        .filter(|block| !writes.iter().any(|w| &w.block == *block))
        .filter(|block| !ever_held_something(records, block))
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
}

/// Whether some version of the block holds something: one that holds nothing is a block the work has not been given.
fn ever_held_something(records: &Records, block: &BlockId) -> bool {
    (records.written.iter().any(|w| &w.block == block && !w.empty))
        || (records.finished.iter()).any(|f| f.writes.iter().any(|w| &w.block == block && !w.empty))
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
    let walk = Walk::new(flow, records);
    let r = walk.runs.get(&run)?;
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
    for p in records.put_in.iter().filter(|p| p.run == run) {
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
    // And one entered while a question of its cell waited for its answer (36): as the work stood when the run began,
    // which is what its round was entered for, whatever is answered while it runs.
    let before = records.before(r.started.at);
    let began = Walk::new(flow, &before);
    // Of the dialogues the cell holds as the maker, each in which a point was new to it as its run began, while the
    // dialogue was open: a version written since the one the cell consumed by a run of the other side, a cell that
    // holds the dialogue as no maker; open while the verdict the flow pairs with the dialogue does not pass, or, of a
    // doubt, which has none, while its latest version is the other side's (design document `data-and-context`, 41).
    // Another maker's answer is no point.
    let maker =
        |id: &CellId, block: &BlockId| (flow.place(id)).is_some_and(|i| flow.cells()[i].dialogues.contains_key(block));
    let other_side = |v: &Version<'_>, block: &BlockId| {
        (v.by.and_then(|run| began.runs.get(&run))).is_some_and(|w| !maker(&w.started.cell, block))
    };
    let points = (r.started.because.iter())
        .filter_map(|cause| match cause {
            Cause::Changed { block, was, .. } if maker(&r.started.cell, block) => Some((block, *was)),
            _ => None,
        })
        .filter(|&(block, was)| {
            let point = (began.versions(block).iter())
                .any(|v| Some(v.at) > was && v.meaning == Some(v.at) && !v.ruled && other_side(v, block));
            let paired = (flow.cells().iter())
                .flat_map(|c| &c.verdicts)
                .find(|(_, of)| &of.dialogue == block);
            let open = match paired {
                Some((verdict, of)) => began.current(verdict).and_then(|v| v.value) == Some(of.fails.as_str()),
                None => began.current(block).is_some_and(|v| other_side(v, block)),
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
    let waits = flow
        .place(&r.started.cell)
        .is_some_and(|i| walk.owed(i).0.iter().any(|c| !given.contains(c)) || !began.held(i).is_empty());
    // The round was given, after it began, a version of a block the owner writes to turn to a cell, which does not run
    // its own cell: it was told to hand in what it has now.
    let began_at = records.rounds.iter().filter(|x| x.run == run).map(|x| x.at).max();
    let hurried = (records.put_in.iter()).any(|p| {
        p.run == run
            && Some(p.at) > began_at
            && flow.interrupts(&p.block)
            && !cell.is_some_and(|c| c.runs_on.contains(&p.block))
    });
    let outputs = (cell.into_iter().flat_map(|c| &c.outputs))
        .map(|block| {
            let latest = walk.current(block);
            let told = walk.told(r, block);
            // The round saw the meaning of the latest version where the version it was told of has it.
            let saw = told
                .and_then(|at| walk.versions(block).iter().find(|v| v.at == at))
                .is_some_and(|v| Some(v.meaning) == latest.map(|l| l.meaning));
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
    let questions = (walk.questions.iter())
        .map(|(name, q)| {
            let asked = Asked {
                own: q.latest.cell == r.started.cell && !q.latest.engine,
                stands: q.stands(),
                unanswered: q.unanswered(),
            };
            (name.to_string(), asked)
        })
        .collect();
    Some(Told {
        ran_by,
        points,
        woken_to_judge,
        outputs,
        waits,
        hurried,
        questions,
    })
}

/// The cell of these, the cells of one line that count, that the line has reached: the one with a run neither finished
/// nor abandoned, the one whose run started last where more than one has; with none, the one the work waits or stalls
/// at; else the one whose run started last; none where no run of any of them started and the work stands at none of
/// them (design document `data-and-context`, 32). Which cells count, as those the owner's words run, the caller says.
pub fn reached(flow: &Flow, records: &Records, cells: &[CellId]) -> Option<CellId> {
    let walk = Walk::new(flow, records);
    let of_line = |r: &&RunView| cells.contains(&r.started.cell);
    let open = (walk.runs.values()).filter(of_line).filter(|r| r.open());
    if let Some(run) = open.max_by_key(|r| r.started.at) {
        return Some(run.started.cell.clone());
    }
    let at = match decide(flow, records) {
        Decision::Wait { at, .. } | Decision::Stalled { at, .. } => Some(at),
        _ => None,
    };
    if let Some(at) = at.filter(|at| cells.contains(at)) {
        return Some(at);
    }
    (walk.runs.values().filter(of_line))
        .max_by_key(|r| r.started.at)
        .map(|r| r.started.cell.clone())
}

/// Whether the cell's condition is met now, so that what runs it would run it; false of a cell the flow does not
/// have.
pub fn applies(flow: &Flow, records: &Records, cell: &CellId) -> bool {
    let walk = Walk::new(flow, records);
    flow.place(cell).is_some_and(|i| walk.applies(i))
}

/// Of each cell that does not apply now, the keys of its condition that do not hold, which keep it from applying; a
/// cell that applies has none. All of them are worked out in one walk of the records.
pub fn skipped(flow: &Flow, records: &Records) -> BTreeMap<CellId, Vec<Condition>> {
    let walk = Walk::new(flow, records);
    (flow.cells().iter().enumerate())
        .map(|(i, cell)| (cell.id.clone(), walk.skipped_on(i)))
        .filter(|(_, on)| !on.is_empty())
        .collect()
}

/// The blocks that keep this key of the cell's preconditions from holding now, by the value each has: a write of any of
/// them can make it hold. None where it holds, or where the flow has no such cell.
pub fn keeping(flow: &Flow, records: &Records, cell: &CellId, key: &Condition) -> Vec<BlockId> {
    let walk = Walk::new(flow, records);
    // default: a cell the flow does not have keeps nothing, as the doc says.
    (flow.place(cell)).map_or_else(Vec::new, |i| walk.keeping(key, i).into_iter().cloned().collect())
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
    let walk = Walk::new(flow, records);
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
}

/// Of each cell that applies now and is owed the results of calls, those calls, in the order they were made: those its
/// runs asked for, as their returns were taken, that no run of it that finished since was given. A cell that is skipped
/// now waits for nothing: it is entered for them only if it applies again.
pub fn owed(flow: &Flow, records: &Records) -> BTreeMap<CellId, Vec<HaltId>> {
    let walk = Walk::new(flow, records);
    (0..flow.cells().len())
        .filter(|&i| walk.applies(i))
        .filter_map(|i| {
            let (calls, _) = walk.owed(i);
            (!calls.is_empty()).then(|| (flow.cells()[i].id.clone(), calls))
        })
        .collect()
}

/// The blocks that run the cell and have a version new to it now, in the order the cell names them, for which the walk
/// enters it again once nothing holds it back; none where the flow has no such cell, or where it is skipped now.
pub fn new_to(flow: &Flow, records: &Records, cell: &CellId) -> Vec<BlockId> {
    let walk = Walk::new(flow, records);
    let Some(i) = flow.place(cell).filter(|&i| walk.applies(i)) else {
        return Vec::new();
    };
    (walk.needs(i).into_iter())
        .filter_map(|cause| match cause {
            Cause::Changed { block, .. } => Some(block),
            Cause::NoRecord | Cause::Results { .. } => None,
        })
        .collect()
}

/// What the pause of the work holds back of the run's rounds: nothing where the work is not paused; where it is, of a
/// run one of whose reasons was a change of a note a person made, only the round after one that failed for which the
/// engine paused the work, so that the owner sees why first, and nothing where the engine paused it for none of the
/// run's rounds since its last began; and every round of any other run.
pub fn hold(flow: &Flow, records: &Records, run: RunId) -> Hold {
    hold_in(flow, records, run, Room::FREE)
}

/// What holds back the run's rounds in the room the engine leaves the work: every round, where its cell takes the turn
/// and it is not the work's, or takes a slot and none is free; otherwise what the pause of the work would hold back
/// ([`hold`]), where the work is paused.
pub fn hold_in(flow: &Flow, records: &Records, run: RunId, room: Room) -> Hold {
    let walk = Walk::new(flow, records);
    let Some(r) = walk.runs.get(&run) else {
        return Hold::Rounds;
    };
    if room.turn.is_some() && (flow.place(&r.started.cell)).is_some_and(|i| flow.cells()[i].turn) {
        return Hold::Rounds;
    }
    if !room.slot && (flow.place(&r.started.cell)).is_none_or(|i| flow.cells()[i].slot) {
        return Hold::Rounds;
    }
    if !paused(records) {
        return Hold::Nothing;
    }
    match flow.place(&r.started.cell) {
        Some(i) if walk.for_a_note(i, &r.started.because, Some(r.started.at)) => {
            if paused_by_its_failure(records, run) {
                Hold::Retry
            } else {
                Hold::Nothing
            }
        }
        _ => Hold::Rounds,
    }
}

/// Whether the engine paused the work since the run's last round, which has ended, began, and the work was not let on
/// since: as it does where the round's failure pauses it, or where the round took the work over its budget, which its
/// carrier says before the round's end. The engine's pause of the works going on as it starts is none of these.
fn paused_by_its_failure(records: &Records, run: RunId) -> bool {
    let began = (records.rounds.iter()).filter(|r| r.run == run).map(|r| r.at).max();
    let ended = records.returned.iter().filter(|r| r.run == run).count();
    let begun = records.rounds.iter().filter(|r| r.run == run).count();
    let let_on = (records.pauses.iter()).filter(|p| !p.paused).map(|p| p.at).max();
    let Some(began) = began.filter(|_| ended == begun) else {
        return false;
    };
    // default: where the last round has not ended or none began, the engine did not pause the work for it.
    let after = let_on.map_or(began, |at| at.max(began));
    (records.pauses.iter()).any(|p| p.paused && p.by == Pauser::Engine && p.batch.is_none() && p.at > after)
}

/// Whether the work is paused: the latest of its pauses and lettings on is a pause.
pub fn paused(records: &Records) -> bool {
    pause(records).is_some()
}

/// The pause that holds the work, with who paused it and why: the latest of its pauses and lettings on, where it is a
/// pause.
pub fn pause(records: &Records) -> Option<&Pause> {
    (records.pauses.iter()).max_by_key(|p| p.at).filter(|p| p.paused)
}

/// The lettings on of the work's own pauses: each letting on that lifts a pause not written in a batch, or that lifts none
/// (the first, of a work added paused). Start all, or the owner's switch of a work paused in a batch, lets on a pause of
/// every work going on, which is no letting on of this work as it stood: a stop of every work and the start after it
/// change nothing of what it failed, spent or waited (principle keep-what-was-paid-for).
pub fn lettings_on(records: &Records) -> Vec<&Pause> {
    let mut all: Vec<&Pause> = records.pauses.iter().collect();
    all.sort_by_key(|p| p.at);
    let mut lifted: Option<&Pause> = None;
    let mut own = Vec::new();
    for pause in all {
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
}

/// The line for the runs of the cell that only ask for calls, as its latest run that finished was given it as its last
/// round returned: none where the history gave none then, and the flow's limit of calls stands.
pub fn calls_line(records: &Records, cell: &CellId) -> Option<CallsLine> {
    let of_cell = |run: RunId| records.started.iter().any(|s| s.run == run && s.cell == *cell);
    let latest = (records.finished.iter())
        .filter(|f| of_cell(f.run))
        .max_by_key(|f| f.at)?;
    (records.returned.iter())
        .filter(|r| r.run == latest.run)
        .max_by_key(|r| r.at)?
        .calls_line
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
    let runs = read_runs(records);
    let mut by_cell: BTreeMap<&CellId, Vec<(Seq, &RunView<'_>)>> = BTreeMap::new();
    for run in runs.values() {
        if let Some(finished) = run.finished {
            by_cell.entry(&run.started.cell).or_default().push((finished.at, run));
        }
    }
    let mut found = Vec::new();
    for (cell, mut of_cell) in by_cell {
        of_cell.sort_by_key(|(finished, _)| *finished);
        let lets: Vec<Seq> = (records.let_go.iter())
            .filter(|l| l.cell == *cell)
            .map(|l| l.at)
            .collect();
        let (mut count, mut after) = (0u32, 0usize);
        for (finished, run) in of_cell {
            // The runs that started after a letting go are counted apart from those before it, as the limit counts
            // them.
            let since = lets.iter().filter(|at| **at < run.started.at).count();
            if since != after {
                (count, after) = (0, since);
            }
            if asks_only(records, run) {
                count += 1;
                continue;
            }
            if count > 0 {
                found.push(Streak {
                    cell: cell.clone(),
                    runs: count,
                    at: finished,
                });
            }
            count = 0;
        }
    }
    found.sort_by_key(|s| s.at);
    found
}

/// Whether the records can be those of a work.
pub(crate) fn check(records: &Records) -> Result<(), RecordFault> {
    let mut runs = BTreeSet::new();
    for s in &records.started {
        if !runs.insert(s.run) {
            return Err(RecordFault::RunTwice(s.run));
        }
    }
    let named = (records.rounds.iter().map(|r| r.run))
        .chain(records.returned.iter().map(|r| r.run))
        .chain(records.halted.iter().map(|c| c.run))
        .chain(records.finished.iter().map(|f| f.run))
        .chain(records.abandoned.iter().map(|a| a.run))
        .chain(records.put_in.iter().map(|d| d.run))
        .chain(records.hurried.iter().map(|h| h.run))
        .chain(records.questions.iter().map(|q| q.run));
    for run in named {
        if !runs.contains(&run) {
            return Err(RecordFault::UnknownRun(run));
        }
    }
    let mut finished = BTreeSet::new();
    for f in &records.finished {
        if !finished.insert(f.run) {
            return Err(RecordFault::FinishedTwice(f.run));
        }
        let mut blocks = BTreeSet::new();
        if !f.writes.iter().all(|w| blocks.insert(&w.block)) {
            return Err(RecordFault::WroteTwice(f.run));
        }
    }
    if let Some(a) = records.abandoned.iter().find(|a| finished.contains(&a.run)) {
        return Err(RecordFault::FinishedAndAbandoned(a.run));
    }
    for run in &runs {
        let began = records.rounds.iter().filter(|r| r.run == *run).count();
        let ended = records.returned.iter().filter(|r| r.run == *run).count();
        if ended > began {
            return Err(RecordFault::ReturnedWithoutRound(*run));
        }
    }
    let mut done = BTreeSet::new();
    for d in &records.done {
        if !records.halted.iter().any(|c| c.halt == d.halt) {
            return Err(RecordFault::UnknownHalt(d.halt));
        }
        if !done.insert(d.halt) {
            return Err(RecordFault::DoneTwice(d.halt));
        }
    }
    for h in &records.held {
        for halt in [h.halt, h.wait] {
            if !records.halted.iter().any(|c| c.halt == halt) {
                return Err(RecordFault::UnknownHalt(halt));
            }
        }
    }
    let places = records.entry_places();
    let mut seen = BTreeSet::new();
    for at in places {
        if !seen.insert(at) {
            return Err(RecordFault::PlaceTwice(at));
        }
    }
    for p in &records.put_in {
        put_in_fault(records, p)?;
    }
    for a in &records.answers {
        let asked = (records.questions.iter())
            .any(|q| q.name == a.question && q.at == a.version && !q.withdrawn && q.at < a.at);
        if !asked {
            return Err(RecordFault::AnswerNoVersion(a.at));
        }
    }
    // A reopen and the cancel before it come in turn: each reopen has a cancel after the reopen before it.
    for reopen in &records.reopens {
        let before = (records.reopens.iter()).filter(|at| *at < reopen).max();
        let cancelled = (records.cancels.iter()).any(|at| at < reopen && before.is_none_or(|before| at > before));
        if !cancelled {
            return Err(RecordFault::ReopenedNotCancelled(*reopen));
        }
    }
    for c in &records.halted {
        // The engine's wait for a call held is made as the call is held, which is after the run that asked for it has
        // finished.
        let waits = records.held.iter().any(|h| h.wait == c.halt);
        let ended = (records.finished.iter().filter(|f| f.run == c.run).map(|f| f.at))
            .chain(records.abandoned.iter().filter(|a| a.run == c.run).map(|a| a.at))
            .any(|at| at < c.at);
        if ended && !waits {
            return Err(RecordFault::HaltedAfterEnd(c.halt));
        }
    }
    for f in &records.finished {
        let Some(dealt_with) = &f.dealt_with else {
            continue;
        };
        let basis = (records.started.iter().find(|s| s.run == f.run)).map(|s| &s.basis);
        let mut named = BTreeSet::new();
        for block in dealt_with {
            if !named.insert(block) {
                return Err(RecordFault::DealtWithTwice(f.run));
            }
            let began_with = basis.is_some_and(|b| b.contains_key(block));
            let put_in = (records.put_in.iter()).any(|p| p.run == f.run && &p.block == block);
            if !began_with && !put_in {
                return Err(RecordFault::DealtWithUnknown(f.run));
            }
        }
    }
    Ok(())
}

/// What is wrong with a version put into a round: it is no version of its block, it was written at the place it was
/// put in or after, or its run had no round under way there, between a round's beginning and its end, and before the
/// run finished. A run abandoned has its round under way until that round ends, and what was given it meanwhile, as
/// the owner's words its hook gave it, is put in all the same: its session holds them.
fn put_in_fault(records: &Records, p: &PutIn) -> Result<(), RecordFault> {
    if !records.wrote(&p.block, p.version) {
        return Err(RecordFault::PutInNoVersion(p.at));
    }
    if p.version >= p.at {
        return Err(RecordFault::PutInBeforeWritten(p.at));
    }
    let mut began: Vec<Seq> = (records.rounds.iter())
        .filter(|r| r.run == p.run)
        .map(|r| r.at)
        .collect();
    let mut ended: Vec<Seq> = (records.returned.iter())
        .filter(|r| r.run == p.run)
        .map(|r| r.at)
        .collect();
    began.sort();
    ended.sort();
    let in_round = (began.iter().enumerate()).any(|(i, b)| *b < p.at && ended.get(i).is_none_or(|e| *e > p.at));
    let gone = (records.finished.iter()).any(|f| f.run == p.run && f.at <= p.at);
    if !in_round || gone {
        return Err(RecordFault::PutInNoRound(p.at));
    }
    Ok(())
}

/// A run, with what the records say became of it.
pub(crate) struct RunView<'a> {
    pub(crate) started: &'a Started,
    finished: Option<&'a Finished>,
    abandoned: bool,
    /// How many of its rounds began, and how many ended.
    pub(crate) began: usize,
    pub(crate) ended: usize,
}

impl RunView<'_> {
    /// Whether the run has neither finished nor been abandoned.
    pub(crate) fn open(&self) -> bool {
        self.finished.is_none() && !self.abandoned
    }

    /// Whether a round of the run is under way.
    pub(crate) fn under_way(&self) -> bool {
        self.open() && self.began > self.ended
    }

    /// Whether the run is at rest: open, with no round under way.
    fn at_rest(&self) -> bool {
        self.open() && self.began == self.ended
    }
}

/// A version of a block: the write that made it.
pub(crate) struct Version<'a> {
    /// The place of the entry that wrote it, which names it.
    pub(crate) at: Seq,
    /// The run that wrote it; `None` for a person or the outside.
    pub(crate) by: Option<RunId>,
    /// Which of a person and the outside wrote it, where no run did.
    pub(crate) outsider: Option<Outsider>,
    /// The version at which the meaning it has last changed; none where the block has said nothing yet, as of a first
    /// version handed in as changing nothing.
    pub(crate) meaning: Option<Seq>,
    /// The block's value, where it has one.
    pub(crate) value: Option<&'a str>,
    /// Whether it holds nothing.
    pub(crate) empty: bool,
    /// A judge's point in its dialogue that the owner ruled on: written before a version of the judge's verdict a
    /// person wrote in its place, it is new to no cell from then on (design document `data-and-context`, 39).
    pub(crate) ruled: bool,
}

/// A write of a block, by a run as it finished or by a person or the outside.
struct Written<'a> {
    block: &'a BlockId,
    at: Seq,
    by: Option<RunId>,
    outsider: Option<Outsider>,
    matters: bool,
    value: Option<&'a str>,
    empty: bool,
}

/// One walk of a work: the flow, the records, and what is worked out of them once.
pub(crate) struct Walk<'a> {
    flow: &'a Flow,
    records: &'a Records,
    pub(crate) runs: BTreeMap<RunId, RunView<'a>>,
    /// The versions of each block, in the order they were written.
    pub(crate) versions: BTreeMap<&'a BlockId, Vec<Version<'a>>>,
    /// Each question of the work as it stands, by its name.
    questions: BTreeMap<&'a str, Question<'a>>,
}

impl<'a> Walk<'a> {
    pub(crate) fn new(flow: &'a Flow, records: &'a Records) -> Self {
        let runs = read_runs(records);
        let mut versions = read_versions(records, &runs, Some(flow));
        rule(flow, &runs, &mut versions);
        Self {
            flow,
            records,
            runs,
            versions,
            questions: questions::questions(records),
        }
    }

    /// The questions of the cell at this place that hold the work there, each the owner's answer to it waited for, in
    /// the order of their names. None of a cell that is skipped: a question holds the work only while its cell applies.
    fn held(&self, i: usize) -> Vec<Waited> {
        if !self.applies(i) {
            return Vec::new();
        }
        let cell = &self.flow.cells()[i].id;
        (self.questions.iter())
            .filter(|(_, q)| &q.latest.cell == cell && q.holds())
            .map(|(name, _)| Waited::Answer {
                question: name.to_string(),
            })
            .collect()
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
        match self.current(block) {
            Some(v) => v.value,
            None => self.flow.default_of(block),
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
                    Some(v) => v.value == Some(is) && (kind != TestKind::NoneStanding || self.stands(v, i)),
                    None => self.flow.default_of(block) == Some(is),
                },
            }
        };
        let reads = test.reads.iter();
        match test.kind {
            TestKind::All | TestKind::AllContent => reads.filter(|b| !has(b)).collect(),
            TestKind::Any | TestKind::AnyContent if test.reads.iter().any(has) => Vec::new(),
            TestKind::Any | TestKind::AnyContent => reads.collect(),
            TestKind::None | TestKind::NoneStanding => reads.filter(|b| has(b)).collect(),
        }
    }

    /// Whether the version stands, for the cell at this place: unless a run of a cell before it that is skipped now
    /// wrote it, whether that cell is skipped being decided first. What a person or the outside wrote always stands,
    /// and so does a version the cell wrote itself, as the only writer of a choice its condition reads, or one written
    /// by a cell that does not stand before it (one taken out of the flow, or moved after it, as only a changed flow
    /// gives).
    fn stands(&self, v: &Version<'a>, i: usize) -> bool {
        let writer = (v.by)
            .and_then(|run| self.runs.get(&run))
            .and_then(|r| self.flow.place(&r.started.cell));
        match writer {
            Some(j) if j < i => self.applies(j),
            _ => true,
        }
    }

    /// The cell's record: its latest finished run.
    pub(crate) fn record(&self, cell: &CellId) -> Option<&RunView<'a>> {
        (self.runs.values())
            .filter(|r| &r.started.cell == cell)
            .filter_map(|r| r.finished.map(|f| (f.at, r)))
            .max_by_key(|(at, _)| *at)
            .map(|(_, r)| r)
    }

    fn versions(&self, block: &BlockId) -> &[Version<'a>] {
        // default: a block never written has no versions.
        self.versions.get(block).map_or(&[], Vec::as_slice)
    }

    /// The current version of the block: the latest written.
    pub(crate) fn current(&self, block: &BlockId) -> Option<&Version<'a>> {
        self.versions(block).last()
    }

    /// The latest version of the block the run's round was told of: the one it started from, or one put in to it
    /// since.
    pub(crate) fn told(&self, run: &RunView<'a>, block: &BlockId) -> Option<Seq> {
        let began = run.started.basis.get(block).copied().flatten();
        let put_in = (self.records.put_in.iter())
            .filter(|p| p.run == run.started.run && &p.block == block)
            .map(|p| p.version);
        began.into_iter().chain(put_in).max()
    }

    /// Whether the finished run dealt with the block: its return named it, or, of a run whose return did not say, the
    /// run began from it.
    fn dealt_with(&self, run: &RunView<'a>, block: &BlockId) -> bool {
        match run.finished.and_then(|f| f.dealt_with.as_ref()) {
            Some(named) => named.contains(block),
            None => run.finished.is_some() && run.started.basis.contains_key(block),
        }
    }

    /// The version of the block the cell consumed: of its runs that finished dealing with the block, the latest
    /// version one of them was told of; `None` where none did (design document `data-and-context`, 9).
    pub(crate) fn consumed(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        (self.runs.values())
            .filter(|r| &r.started.cell == cell && self.dealt_with(r, block))
            .filter_map(|r| self.told(r, block))
            .max()
    }

    /// The version of the block the cell last worked from: the latest of the one it consumed, one a run of it wrote,
    /// and one the owner ruled on, a cell's own version being no change to it and a point the owner ruled on being new
    /// to no cell (design document `data-and-context`, 10). A message to the cell names it, and a cause records it.
    pub(crate) fn worked(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        let own = |v: &Version<'a>| (v.by.and_then(|run| self.runs.get(&run))).is_some_and(|r| &r.started.cell == cell);
        let latest = (self.versions(block).iter())
            .filter(|v| own(v) || v.ruled)
            .map(|v| v.at)
            .max();
        self.consumed(cell, block).max(latest)
    }

    /// The versions of the block that are new to the cell: later than the one it consumed, changing the block's
    /// meaning, and not written by a run of the cell itself (design document `data-and-context`, 6 and 10).
    pub(crate) fn new_to(&self, cell: &CellId, block: &BlockId) -> (Option<Seq>, Vec<&Version<'a>>) {
        let was = self.consumed(cell, block);
        let own = |v: &Version<'a>| (v.by.and_then(|run| self.runs.get(&run))).is_some_and(|r| &r.started.cell == cell);
        let new = (self.versions(block).iter())
            .filter(|v| Some(v.at) > was && v.meaning == Some(v.at) && !own(v) && !v.ruled)
            .collect();
        (was, new)
    }

    /// The version the cell's run starts from, of each block that runs it or that it may write: the latest.
    fn basis(&self, cell: &Cell) -> BTreeMap<BlockId, Option<Seq>> {
        (cell.runs_on.iter().chain(&cell.outputs))
            .map(|b| (b.clone(), self.current(b).map(|v| v.at)))
            .collect()
    }

    /// The calls the run rests at that have no result yet.
    fn open_calls(&self, run: &RunView<'a>) -> Vec<Waited> {
        let records = self.records;
        let mut open: Vec<_> = (records.halted.iter())
            .filter(|c| c.run == run.started.run && !records.done.iter().any(|d| d.halt == c.halt))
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
        let passed = (self.runs.values()).any(|r| r.started.cell == self.flow.cells()[i].id && r.finished.is_some());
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
        let latest = (self.runs.values())
            .filter(|r| &r.started.cell == cell)
            .filter_map(|r| r.finished)
            .max_by_key(|f| f.at)?;
        let waits = latest.waits_for.as_ref()?;
        let source = self.flow.outsiders(waits)?.outside.clone()?;
        if !self.new_to(cell, waits).1.is_empty() {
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

    /// The work at its last cell, which has no record and which nothing new runs, every cell before it passed: what it
    /// waits for is what runs that cell. Where a person or a source outside the work writes one of those blocks, it
    /// waits for them, as it does at a precondition they make hold ([`Waited::New`]); where only cells do, it is
    /// stalled, and each cell that writes it, the last itself apart, is given with why it does not run.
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
        let mut makers = BTreeSet::new();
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
                let (was, new) = self.new_to(&cell.id, block);
                let behind = new.iter().all(|v| self.later(v, i));
                (!new.is_empty()).then(|| Cause::Changed {
                    block: block.clone(),
                    was,
                    worked: self.worked(&cell.id, block),
                    behind,
                })
            })
            .collect()
    }

    /// Whether the version was written by a run of a cell after the one at this place.
    fn later(&self, v: &Version<'a>, i: usize) -> bool {
        (v.by.and_then(|run| self.runs.get(&run)))
            .and_then(|r| self.flow.place(&r.started.cell))
            .is_some_and(|j| j > i)
    }

    /// Why the cell at this place is entered, and what it waits for instead: what is new to it, and the results of the
    /// calls its runs asked for once all are in. While one of them has no result, or a question the cell waits for
    /// stands unanswered, the cell waits for it, and only the owner turning to it enters it meanwhile, what it waits for
    /// still waited for (design document `data-and-context`, 32, 35), by a version no run of the cell has seen: none
    /// that finished was told it, and none still open holds it. A run so entered that asks for calls in turn leaves what
    /// the owner wrote for the run their results begin; one abandoned saw nothing, and the cell is entered for it again.
    /// A cell its question holds that is owed results all of which are in is entered for them, with what the owner
    /// wrote that is new to it, as one its question does not hold is: it answers the owner at once (34).
    fn entering(&self, i: usize) -> (Vec<Cause>, Vec<Waited>) {
        let mut because = self.needs(i);
        let (calls, open) = self.owed(i);
        let held = self.held(i);
        if !open.is_empty() || !held.is_empty() {
            let cell = &self.flow.cells()[i].id;
            let seen = |block: &BlockId| {
                (self.runs.values())
                    .filter(|r| &r.started.cell == cell && !r.abandoned)
                    .filter_map(|r| self.told(r, block))
                    .max()
            };
            let results = open.is_empty() && !calls.is_empty();
            // The latest version the cell did not write itself: a dialogue the cell answers in holds its own answer
            // after what it was told, which is never new to it.
            let others = |block: &BlockId| {
                (self.versions(block).iter().rev())
                    .find(|v| {
                        !v.by
                            .is_some_and(|run| self.runs.get(&run).is_some_and(|r| &r.started.cell == cell))
                    })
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

    /// The calls the cell at this place is owed the results of, in the order they were made, and those of them that
    /// have no result yet. A call is owed where a run of the cell asked for it as its return was taken, after its last
    /// round ended and before it finished, and no run of the cell that finished since was given it.
    fn owed(&self, i: usize) -> (Vec<HaltId>, Vec<Waited>) {
        let cell = &self.flow.cells()[i];
        let records = self.records;
        let given: BTreeSet<HaltId> = (self.runs.values())
            .filter(|r| r.started.cell == cell.id && r.finished.is_some())
            .flat_map(|r| &r.started.because)
            .flat_map(|cause| match cause {
                Cause::Results { halts: calls } => calls.as_slice(),
                _ => &[],
            })
            .copied()
            .collect();
        let mut owed: Vec<&Halted> = (self.runs.values())
            .filter(|r| r.started.cell == cell.id)
            .flat_map(|r| self.asked(r))
            .filter(|c| !given.contains(&c.halt))
            .collect();
        owed.sort_by_key(|c| c.at);
        let open = (owed.iter())
            .filter(|c| !records.done.iter().any(|d| d.halt == c.halt))
            .map(|c| Waited::Halt {
                halt: c.halt,
                on: c.on.clone(),
            })
            .collect();
        (owed.into_iter().map(|c| c.halt).collect(), open)
    }

    /// The calls the run asked for as its return was taken ([`asked_by`]).
    fn asked<'r>(&'r self, r: &'r RunView<'a>) -> impl Iterator<Item = &'a Halted> + 'r {
        asked_by(self.records, r)
    }

    /// The cell before the run's that the owner turned to and that is to run, with the block by which the owner turned
    /// to it and its latest version, where there is one: the round under way of the run is then told to hand in what it
    /// has. Of the cells before the run's that apply, the first to which something that
    /// [interrupts](Flow::interrupts) is new, whose preconditions hold, that is at no limit, that the pause lets run,
    /// and that has no run at rest of its own.
    fn stopping(&self, run: &RunView<'a>) -> Option<(CellId, BlockId, Seq)> {
        let place = self.flow.place(&run.started.cell)?;
        let paused = paused(self.records);
        (0..place).filter(|&j| self.applies(j)).find_map(|j| {
            let cell = &self.flow.cells()[j];
            if self.runs.values().any(|r| r.open() && r.started.cell == cell.id) {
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
                || (paused && !self.for_a_note(j, &because, None));
            // The latest version of the block that the cell did not write itself: what the owner turned to it by.
            let theirs = |v: &&Version<'a>| {
                !v.by
                    .is_some_and(|run| self.runs.get(&run).is_some_and(|r| r.started.cell == cell.id))
            };
            let version = self.versions(&block).iter().rev().find(theirs)?.at;
            (!held).then(|| (cell.id.clone(), block, version))
        })
    }

    /// Whether one of these reasons of a run of the cell at this place, which starts at `before` (now where `None`), is
    /// the owner's since the cell last ran: a note a person wrote to the cell, or the owner turning to it, written
    /// after the start of its latest run that finished dealing with something, or with none after the start of its
    /// first run, after the version the cell consumed, and before `before`. A cell with no record and one with a record
    /// so both count it until a run of it finishes, whatever runs were abandoned since. A cell no run of which has
    /// started has not run, and answers no one: a work added paused begins nothing.
    fn for_a_note(&self, i: usize, because: &[Cause], before: Option<Seq>) -> bool {
        let cell = &self.flow.cells()[i];
        let earlier = |at: Seq| before.is_none_or(|before| at < before);
        let of_cell = || (self.runs.values()).filter(|r| r.started.cell == cell.id && earlier(r.started.at));
        // A run that only asked for calls dealt with nothing: the cell has not run for anything by it.
        let dealt = |f: &Finished| f.dealt_with.as_ref().is_none_or(|d| !d.is_empty());
        let record = (of_cell())
            .filter_map(|r| {
                r.finished
                    .filter(|f| earlier(f.at) && dealt(f))
                    .map(|f| (f.at, r.started.at))
            })
            .max();
        let Some(since) = record
            .map(|(_, at)| at)
            .or_else(|| of_cell().map(|r| r.started.at).min())
        else {
            return false;
        };
        let owners = |block: &BlockId, was: Option<Seq>| {
            (self.versions(block).iter()).any(|v| {
                let theirs = (self.flow.is_note(block) && v.outsider == Some(Outsider::Person))
                    || (self.flow.interrupts(block) && v.by.is_none());
                theirs && v.meaning == Some(v.at) && v.at > since && Some(v.at) > was && earlier(v.at)
            })
        };
        because.iter().any(|cause| match cause {
            Cause::NoRecord => cell.runs_on.iter().any(|block| owners(block, None)),
            Cause::Changed { block, was, .. } => owners(block, *was),
            Cause::Results { .. } => false,
        })
    }

    /// The wait for the owner where the run these causes call for would be one too many: a way round, where a cell
    /// that wrote what is new to the cell has sent it back as many times in a row as the cell's limit allows (plan,
    /// D2); or an entering for the results of its calls, after as many of its runs in a row each asked for calls and
    /// dealt with nothing as its limit of calls allows (plan, D1). Both count since the owner last let the cell go on.
    fn at_limit(&self, cell: &Cell, because: &[Cause]) -> Option<Waited> {
        let let_go = (self.records.let_go.iter())
            .filter(|l| l.cell == cell.id)
            .map(|l| l.at)
            .max();
        let mut finished: Vec<(&Finished, &RunView<'a>)> = (self.runs.values())
            .filter(|r| r.started.cell == cell.id && let_go.is_none_or(|at| r.started.at > at))
            .filter_map(|r| r.finished.map(|f| (f, r)))
            .collect();
        finished.sort_by_key(|(f, _)| f.at);
        if way_round(because)
            && let Some(waited) = self.sent_back_to_the_limit(cell, because, let_go, &finished)
        {
            return Some(waited);
        }
        if because.iter().any(|c| matches!(c, Cause::Results { .. })) {
            let runs = (finished.iter().rev())
                .take_while(|(_, r)| asks_only(self.records, r))
                .count();
            // The flow's limit is the number of such runs at which the cell stops. A line is the most such runs in a
            // row that its history holds as usual, so the cell stops at the first run past it, and a row as long as
            // the line is let end.
            // default: a cell whose latest run was given no line, the history having too few rows or the run having
            // been kept before lines were, stops at the number the flow writes.
            let stops_at = calls_line(self.records, &cell.id).map_or(cell.calls, |line| line.allowed + 1);
            if runs >= stops_at as usize {
                return Some(Waited::Calls { runs: runs as u32 });
            }
        }
        None
    }

    /// The wait where a cell that wrote what is new to the cell has sent it back, in a row, as many times as the
    /// cell's limit allows. A cell sends this one back in a run of its own that wrote a version, changing its meaning,
    /// of a block that runs this one; a run of it that dealt with something and wrote none is a pass, which starts its
    /// count anew, and a run that dealt with nothing is passed over. Only runs after the cut count: the owner's last
    /// letting the cell go on, and the start of the cell's latest run with a reason from before it. Of several
    /// senders at the limit, the one with the longest row, the first in the order of the flow where they tie.
    fn sent_back_to_the_limit(
        &self,
        cell: &Cell,
        because: &[Cause],
        let_go: Option<Seq>,
        finished: &[(&Finished, &RunView<'a>)],
    ) -> Option<Waited> {
        let forward = (finished.iter())
            .filter(|(_, r)| r.started.because.iter().any(Cause::forward))
            .map(|(_, r)| r.started.at)
            .max();
        let cut = forward.max(let_go);
        // The runs that sent a cell back through a block that runs this one.
        let sending: BTreeSet<RunId> = (cell.runs_on.iter())
            .flat_map(|block| self.versions(block))
            .filter(|v| v.meaning == Some(v.at) && !v.ruled)
            .filter_map(|v| v.by)
            .collect();
        // The cells whose runs wrote the versions that are the reasons of this run, in the order of the flow.
        let mut senders: Vec<(usize, &CellId)> = (because.iter())
            .filter_map(|cause| match cause {
                Cause::Changed { block, .. } => Some(self.new_to(&cell.id, block).1),
                _ => None,
            })
            .flatten()
            .filter_map(|v| v.by.and_then(|run| self.runs.get(&run)))
            .filter_map(|r| self.flow.place(&r.started.cell).map(|place| (place, &r.started.cell)))
            .collect();
        senders.sort();
        senders.dedup();
        (senders.into_iter())
            .map(|(place, sender)| {
                let mut runs: Vec<(Seq, &RunView<'a>)> = (self.runs.values())
                    .filter(|r| &r.started.cell == sender)
                    .filter_map(|r| r.finished.map(|f| (f, r)))
                    .filter(|(f, _)| cut.is_none_or(|at| f.at > at))
                    // A run that dealt with nothing is passed over.
                    .filter(|(f, _)| f.dealt_with.as_ref().is_none_or(|d| !d.is_empty()))
                    .map(|(f, r)| (f.at, r))
                    .collect();
                runs.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
                let row = (runs.iter())
                    .take_while(|(_, r)| sending.contains(&r.started.run))
                    .count() as u32;
                (row, place, sender)
            })
            .filter(|(row, ..)| *row >= cell.limit)
            .max_by_key(|(row, place, _)| (*row, std::cmp::Reverse(*place)))
            .map(|(row, _, sender)| Waited::Limit {
                runs: row,
                by: sender.clone(),
            })
    }
}

/// The calls the run asked for as its return was taken: those made after its last round ended and before it finished;
/// none of a run that has not finished. The one reading of a run's calls that the calls a cell is owed and the limit of
/// calls share, and by which the history of the limit is counted ([`streaks`]).
fn asked_by<'a, 'r>(records: &'a Records, r: &'r RunView<'a>) -> impl Iterator<Item = &'a Halted> + 'r
where
    'a: 'r,
{
    let ended = (records.returned.iter())
        .filter(|e| e.run == r.started.run)
        .map(|e| e.at)
        .max();
    let (run, finished) = (r.started.run, r.finished);
    (records.halted.iter())
        .filter(move |c| finished.is_some_and(|f| c.run == run && ended.is_none_or(|e| c.at > e) && c.at < f.at))
}

/// Whether the run asked for calls and dealt with nothing, as the limit of calls counts a run.
fn asks_only(records: &Records, r: &RunView<'_>) -> bool {
    r.finished
        .is_some_and(|f| f.dealt_with.as_ref().is_some_and(Vec::is_empty))
        && asked_by(records, r).next().is_some()
}

/// Whether a run for these reasons is a way round: something new runs it, and every new version was written by a cell
/// after it.
fn way_round(because: &[Cause]) -> bool {
    because.iter().any(|c| matches!(c, Cause::Changed { .. })) && !because.iter().any(Cause::forward)
}

/// The runs of the records, each as the walk reads it.
pub(crate) fn read_runs(records: &Records) -> BTreeMap<RunId, RunView<'_>> {
    let mut runs = BTreeMap::new();
    for started in &records.started {
        let view = RunView {
            started,
            finished: records.finished.iter().find(|f| f.run == started.run),
            abandoned: records.abandoned.iter().any(|a| a.run == started.run),
            began: records.rounds.iter().filter(|r| r.run == started.run).count(),
            ended: records.returned.iter().filter(|r| r.run == started.run).count(),
        };
        runs.insert(started.run, view);
    }
    runs
}

/// Whether a write gives its block a meaning of its own, the one reading of meaning (design document
/// `data-and-context`, 9): of a choice, where this write or the version before has a value, where the value is
/// another than the one before, whatever its writer says, its first version always; of any other block, where it
/// matters, or where its writer did not see the meaning it would keep. `over` is the value of the version before, none
/// where there is none; a first version that does not matter says nothing. A write that `says_nothing` gives none,
/// whatever its writer says ([`says_nothing`]).
pub(crate) fn gives_meaning(
    value: Option<&str>,
    over: Option<Option<&str>>,
    matters: bool,
    saw: bool,
    says_nothing: bool,
) -> bool {
    if says_nothing {
        return false;
    }
    match over {
        Some(before) if value.is_some() || before.is_some() => value != before,
        Some(_) => matters || !saw,
        None => value.is_some() || matters,
    }
}

/// Whether a write that holds nothing, with no value and no content but whitespace, says nothing: it stands where no
/// version is before it, where the one before holds nothing too, and, of a block whose versions are entries added to a
/// record, which replace none, wherever it stands. An empty text over content is a clearing, and says something.
pub(crate) fn says_nothing(empty: bool, over_empty: Option<bool>, adds_entries: bool) -> bool {
    empty && (adds_entries || over_empty.is_none_or(|e| e))
}

/// Every version of every block, each with its meaning. A block that has a value in this version or the one before, a
/// choice, keeps the meaning of the version before when the two values are the same, and has its own when they are
/// not, whatever its writer says; its first version has its own. Of any other block, a person's write has its own
/// meaning, and so does a write that matters; a write that does not matter keeps the meaning of the version before it,
/// provided its writer saw that meaning: the outside always did, and a run did when the version it started from has
/// it. A run that did not, because the block's meaning was changed after it started, has a meaning of its own for what
/// it wrote. A first version handed in as not mattering has none: it says nothing, and is new to no cell (design
/// document `data-and-context`, 9). The check of a return sends such a return back, and one that names a dialogue's
/// block as not mattering too; a version already recorded so is read as it ran, so that the records replay. So has a write that holds nothing where it says nothing
/// ([`says_nothing`]); read without the flow, which says what blocks are records of entries, an empty entry over
/// content is taken to say something.
pub(crate) fn read_versions<'a>(
    records: &'a Records,
    runs: &BTreeMap<RunId, RunView<'a>>,
    flow: Option<&Flow>,
) -> BTreeMap<&'a BlockId, Vec<Version<'a>>> {
    let by_people = (records.written.iter()).map(|w| Written {
        block: &w.block,
        at: w.at,
        by: None,
        outsider: Some(w.by),
        matters: w.matters || w.by == Outsider::Person,
        value: w.value.as_deref(),
        empty: w.empty,
    });
    let by_runs = records.finished.iter().flat_map(|f| {
        f.writes.iter().map(|w| Written {
            block: &w.block,
            at: f.at,
            by: Some(f.run),
            outsider: None,
            matters: !w.meaning_unchanged,
            value: w.value.as_deref(),
            empty: w.empty,
        })
    });
    let mut writes: Vec<Written<'a>> = by_people.chain(by_runs).collect();
    writes.sort_by_key(|w| w.at);
    let mut versions: BTreeMap<&'a BlockId, Vec<Version<'a>>> = BTreeMap::new();
    for w in writes {
        let of_block = versions.entry(w.block).or_default();
        let over = of_block.last();
        // A run saw what it writes over when the version it was told of has the meaning of the version before; that
        // matters only to a write that says it changes nothing in meaning, the others being read the same either way.
        let saw = w.by.is_none()
            || w.matters
            || over.is_some_and(|over| {
                // The latest version the run was told of before it wrote: the one it started from, or one put in to its
                // round.
                let from = (w.by.and_then(|run| runs.get(&run))).and_then(|r| {
                    let began = r.started.basis.get(w.block).copied().flatten();
                    let put_in = (records.put_in.iter())
                        .filter(|p| p.run == r.started.run && &p.block == w.block && p.at < w.at)
                        .map(|p| p.version);
                    began.into_iter().chain(put_in).max()
                });
                of_block.iter().find(|v| Some(v.at) == from).map(|v| v.meaning) == Some(over.meaning)
            });
        let nothing = says_nothing(
            w.empty,
            over.map(|v| v.empty),
            flow.is_some_and(|flow| flow.adds_entries(w.block)),
        );
        let meaning = match over {
            _ if gives_meaning(w.value, over.map(|v| v.value), w.matters, saw, nothing) => Some(w.at),
            Some(v) => v.meaning,
            None => None,
        };
        of_block.push(Version {
            at: w.at,
            by: w.by,
            outsider: w.outsider,
            meaning,
            value: w.value,
            empty: w.empty,
            ruled: false,
        });
    }
    versions
}

/// Marks each judge's point the owner ruled on: of each verdict a cell hands in as a judge, the versions of its
/// dialogue a run of the judge wrote before a version of the verdict a person wrote (design document
/// `data-and-context`, 39).
pub(crate) fn rule(
    flow: &Flow,
    runs: &BTreeMap<RunId, RunView<'_>>,
    versions: &mut BTreeMap<&BlockId, Vec<Version<'_>>>,
) {
    for judge in flow.cells() {
        for (verdict, of) in &judge.verdicts {
            let ruling = (versions.get(verdict).into_iter().flatten())
                .filter(|v| v.outsider == Some(Outsider::Person))
                .map(|v| v.at)
                .max();
            let Some(ruling) = ruling else {
                continue;
            };
            let by_judge =
                |v: &Version<'_>| (v.by.and_then(|run| runs.get(&run))).is_some_and(|r| r.started.cell == judge.id);
            for v in versions.get_mut(&of.dialogue).into_iter().flatten() {
                if v.at < ruling && by_judge(v) {
                    v.ruled = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod scratch {
    use std::hint::black_box;
    use std::time::Instant;

    use super::*;
    use crate::flow::{Outsiders, Test};
    use crate::records::{Returned, Round, Written as PersonWrote};
    use crate::view::view;

    const CELLS: usize = 10;

    fn flow() -> Flow {
        let mut cells = Vec::new();
        for i in 0..CELLS {
            let mut c = Cell::new(&format!("c{i}"));
            let input = if i == 0 {
                "request".to_string()
            } else {
                format!("b{}", i - 1)
            };
            c.runs_on = vec![input.as_str().into()];
            c.outputs = vec![format!("b{i}").as_str().into()];
            cells.push(c);
        }
        let mut merge = Cell::new("merge");
        merge.runs_on = vec!["go".into()];
        merge.requires = vec!["go".into()];
        cells.push(merge);
        let mut tests = BTreeMap::new();
        tests.insert(
            TestName::from("go"),
            Test {
                kind: TestKind::All,
                reads: vec!["go".into()],
                is: Some("yes".to_string()),
            },
        );
        let mut outsiders = BTreeMap::new();
        for block in ["request", "go"] {
            outsiders.insert(
                BlockId::from(block),
                Outsiders {
                    people: true,
                    ..Outsiders::default()
                },
            );
        }
        Flow::new(cells, tests, outsiders).expect("a flow")
    }

    struct Built {
        records: Records,
        at: u64,
        runs: u64,
        /// The latest version of the request and of each cell's block.
        latest: Vec<Option<Seq>>,
        /// The version of its input each cell consumed.
        consumed: Vec<Option<Seq>>,
    }

    impl Built {
        fn new() -> Self {
            Built {
                records: Records::default(),
                at: 0,
                runs: 0,
                latest: vec![None; CELLS + 1],
                consumed: vec![None; CELLS],
            }
        }

        fn tick(&mut self) -> Seq {
            self.at += 1;
            Seq(self.at)
        }

        fn request(&mut self) {
            let at = self.tick();
            self.records.written.push(PersonWrote {
                block: "request".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                at,
            });
            self.latest[0] = Some(at);
        }

        fn once_round(&mut self) {
            self.request();
            for i in 0..CELLS {
                let input: BlockId = if i == 0 {
                    "request".into()
                } else {
                    format!("b{}", i - 1).as_str().into()
                };
                let output: BlockId = format!("b{i}").as_str().into();
                self.runs += 1;
                let run = RunId(self.runs);
                let at = self.tick();
                let mut basis = BTreeMap::new();
                basis.insert(input.clone(), self.latest[i]);
                basis.insert(output.clone(), self.latest[i + 1]);
                self.records.started.push(Started {
                    run,
                    cell: format!("c{i}").as_str().into(),
                    at,
                    because: vec![Cause::Changed {
                        block: input.clone(),
                        was: self.consumed[i],
                        worked: self.consumed[i],
                        behind: false,
                    }],
                    basis,
                });
                let at = self.tick();
                self.records.rounds.push(Round { run, at });
                let at = self.tick();
                self.records.returned.push(Returned {
                    run,
                    at,
                    calls_line: None,
                });
                let at = self.tick();
                self.records.finished.push(Finished {
                    run,
                    at,
                    writes: vec![Write {
                        block: output,
                        meaning_unchanged: false,
                        value: None,
                        empty: false,
                    }],
                    dealt_with: Some(vec![input]),
                    waits_for: None,
                });
                self.consumed[i] = self.latest[i];
                self.latest[i + 1] = Some(at);
            }
        }
    }

    /// (B) of the research note: maps by run, by cell and by block, built in one pass over the records.
    struct Maps<'a> {
        cell_of: BTreeMap<RunId, &'a CellId>,
        open: BTreeSet<RunId>,
        rounds: BTreeMap<RunId, (usize, usize)>,
        versions: BTreeMap<&'a BlockId, Vec<(Seq, Option<RunId>)>>,
        consumed: BTreeMap<(&'a CellId, &'a BlockId), Seq>,
        finished_of: BTreeMap<&'a CellId, Vec<RunId>>,
    }

    fn maps(records: &Records) -> Maps<'_> {
        let mut m = Maps {
            cell_of: BTreeMap::new(),
            open: BTreeSet::new(),
            rounds: BTreeMap::new(),
            versions: BTreeMap::new(),
            consumed: BTreeMap::new(),
            finished_of: BTreeMap::new(),
        };
        let mut started: BTreeMap<RunId, &Started> = BTreeMap::new();
        for s in &records.started {
            m.cell_of.insert(s.run, &s.cell);
            m.open.insert(s.run);
            started.insert(s.run, s);
        }
        for r in &records.rounds {
            m.rounds.entry(r.run).or_default().0 += 1;
        }
        for r in &records.returned {
            m.rounds.entry(r.run).or_default().1 += 1;
        }
        for a in &records.abandoned {
            m.open.remove(&a.run);
        }
        let mut put_in: BTreeMap<(RunId, &BlockId), Seq> = BTreeMap::new();
        for p in &records.put_in {
            let told = put_in.entry((p.run, &p.block)).or_insert(p.version);
            *told = (*told).max(p.version);
        }
        for w in &records.written {
            m.versions.entry(&w.block).or_default().push((w.at, None));
        }
        for f in &records.finished {
            m.open.remove(&f.run);
            let Some(&s) = started.get(&f.run) else {
                continue;
            };
            m.finished_of.entry(&s.cell).or_default().push(f.run);
            for w in &f.writes {
                m.versions.entry(&w.block).or_default().push((f.at, Some(f.run)));
            }
            let dealt: Vec<&BlockId> = match &f.dealt_with {
                Some(named) => named.iter().collect(),
                None => s.basis.keys().collect(),
            };
            for block in dealt {
                let began = s.basis.get(block).copied().flatten();
                let told = began.max(put_in.get(&(f.run, block)).copied());
                if let Some(told) = told {
                    let had = m.consumed.entry((&s.cell, block)).or_insert(told);
                    *had = (*had).max(told);
                }
            }
        }
        for versions in m.versions.values_mut() {
            versions.sort_by_key(|(at, _)| *at);
        }
        m
    }

    /// (C) of the research note: the reads one walk over the cells makes on the maps: the first cell a block is new
    /// to, none where a run is open or nothing is new.
    fn narrow<'a>(flow: &'a Flow, m: &Maps<'_>) -> Option<&'a CellId> {
        if let Some(run) = m.open.iter().next() {
            black_box(m.rounds.get(run));
            return None;
        }
        for cell in flow.cells() {
            black_box(m.finished_of.get(&cell.id).and_then(|runs| runs.last()));
            for block in cell.requires.iter().filter_map(|key| match key {
                Condition::Test(name) => flow.tests().get(name),
                Condition::Is { .. } => None,
            }) {
                for read in &block.reads {
                    black_box(m.versions.get(read).and_then(|v| v.last()));
                }
            }
            for block in &cell.runs_on {
                let was = m.consumed.get(&(&cell.id, block)).copied();
                let versions = m.versions.get(block).map_or(&[][..], Vec::as_slice);
                let new = (versions.iter().rev())
                    .take_while(|(at, _)| Some(*at) > was)
                    .any(|(_, by)| by.and_then(|run| m.cell_of.get(&run)).is_none_or(|of| **of != cell.id));
                if new {
                    return Some(&cell.id);
                }
            }
        }
        None
    }

    fn median(reps: usize, mut f: impl FnMut()) -> f64 {
        let mut times: Vec<u128> = (0..reps)
            .map(|_| {
                let began = Instant::now();
                f();
                began.elapsed().as_nanos()
            })
            .collect();
        times.sort_unstable();
        times[times.len() / 2] as f64 / 1000.0
    }

    #[test]
    fn times_of_one_decision_as_the_records_grow() {
        let flow = flow();
        let mut lines = vec![
            "entries state reps | decide_in check read_runs read_versions decide_on | told view clone before | B:maps \
             C:narrow (microseconds, medians)"
                .to_string(),
        ];
        let mut built = Built::new();
        for target in [1_000u64, 4_000, 16_000, 64_000] {
            while built.at + 41 <= target {
                built.once_round();
            }
            for state in ["rests", "new"] {
                let mut records = built.records.clone();
                if state == "new" {
                    let mut with = Built {
                        records,
                        at: built.at,
                        runs: built.runs,
                        latest: built.latest.clone(),
                        consumed: built.consumed.clone(),
                    };
                    with.request();
                    records = with.records;
                }
                let entries = records.entry_places().count();
                let decision = decide_in(&flow, &records, Room::FREE);
                let expected: Option<CellId> = match (&decision, state) {
                    (Decision::Wait { at, .. }, "rests") if at.as_str() == "merge" => None,
                    (Decision::Run { cell, .. }, "new") if cell.as_str() == "c0" => Some(cell.clone()),
                    other => panic!("the built work decides {other:?}"),
                };
                let m = maps(&records);
                assert_eq!(narrow(&flow, &m).cloned(), expected, "the stand-in names another cell");
                // One decision first, to choose how often each is repeated and what is left out where one takes seconds.
                let probe = median(1, || {
                    black_box(decide_in(&flow, black_box(&records), Room::FREE));
                });
                let reps = if probe < 50_000.0 {
                    5
                } else if probe < 1_000_000.0 {
                    3
                } else {
                    1
                };
                let whole = median(reps, || {
                    black_box(decide_in(&flow, black_box(&records), Room::FREE));
                });
                let parts = probe < 3_000_000.0;
                let part = |f: &mut dyn FnMut()| {
                    if parts {
                        format!("{:.0}", median(reps, f))
                    } else {
                        "-".to_string()
                    }
                };
                let always = |f: &mut dyn FnMut()| format!("{:.0}", median(reps, f));
                let checked = always(&mut || {
                    black_box(check(black_box(&records)).is_ok());
                });
                let runs = read_runs(&records);
                let read_runs_time = always(&mut || {
                    black_box(read_runs(black_box(&records)).len());
                });
                let read_versions_time = always(&mut || {
                    black_box(read_versions(black_box(&records), &runs, Some(&flow)).len());
                });
                let walk = Walk::new(&flow, &records);
                let walked = always(&mut || {
                    black_box(decide_on(black_box(&walk), Room::FREE));
                });
                let last_run = RunId(built.runs);
                let told_time = part(&mut || {
                    black_box(told(&flow, black_box(&records), last_run).is_some());
                });
                let view_time = part(&mut || {
                    black_box(view(&flow, black_box(&records)).cells.len());
                });
                let clone_time = always(&mut || {
                    black_box(black_box(&records).clone().started.len());
                });
                let before_time = always(&mut || {
                    black_box(black_box(&records).before(Seq(built.at)).started.len());
                });
                let b = median(reps.max(3), || {
                    black_box(maps(black_box(&records)).cell_of.len());
                });
                let c = median(101, || {
                    black_box(narrow(&flow, black_box(&m)));
                });
                lines.push(format!(
                    "{entries} {state} {reps} | {whole:.0} {checked} {read_runs_time} {read_versions_time} {walked} | \
                     {told_time} {view_time} {clone_time} {before_time} | {b:.0} {c:.2}"
                ));
            }
        }
        panic!("\n{}\n", lines.join("\n"));
    }
}
