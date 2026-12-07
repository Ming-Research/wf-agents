//! What the engine as a whole leaves a work room for, beside the work's own records.
//!
//! Two things hold back every work at once, and neither is a cell or a block: the slots, which bound how many rounds of
//! agents go on at once, and the turn of a project, which lets one work of a project at a time check and merge. The
//! scheduler works them out, from the records it keeps of the installation, the settings and the records of every work,
//! and the walk reads them as given ([`Room`]), so that what a work does next is still a function of what it is given
//! alone (principle `decide-purely`). No pause is among them: every pause is a work's own, and the walk reads it from
//! the work's records.
//!
//! A slot is wanted by every round of a cell that takes one, a round that answers a note among them, and by nothing
//! that begins no round: what a round handed in is taken, and the calls it asked for are made, whether a slot is free
//! or not. The turn is wanted by every round of a cell that takes it, and likewise by nothing else.
//!
//! The turn is a function of the records of the works of a project: a work holds it from a round of a cell that takes
//! it for as long as its walk stays at such cells, and the work that has wanted it longest is the one to have it next.
//! Whether the walk stands where a hold goes on ([`keeps_turn`]), and whether it comes to a cell that takes the turn
//! ([`comes_to_turn`]), is said here of the records as they are; whether the walk stayed so since the round began, and
//! so whether the work holds the turn, is the scheduler's to work out over the moments of the work (crate `driver`).
//! Nothing is kept for it beyond those records and the flow.

use crate::flow::{CellId, Flow};
use crate::index::RunsRead;
use crate::records::{Records, Seq};
use crate::walk::{Decision, Waited, decide, ended};

/// What the engine leaves room for, as the scheduler gives it to the walk of one work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// Whether a slot is free for the work, were it to begin a round of a cell that takes one.
    pub slot: bool,
    /// What keeps the work from the turn to check and merge, were it to begin a round of a cell that takes the turn:
    /// another work of its project holds the turn, or has wanted it longer. None where the turn is the work's, or the
    /// work wants none (a work that comes to no cell that takes the turn is held by nothing of it).
    pub turn: Option<TurnWait>,
}

/// Whose the turn to check and merge is, where it is not the work's, and since when the work has wanted it: the one
/// reading of both, which the walk, what holds a work back, the page, the command line and the time bar all say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TurnWait {
    /// The number of the work that has the turn.
    pub holder: u64,
    /// The time, in milliseconds, since the work has wanted the turn without a break, its own pause not breaking it.
    pub since: u64,
}

impl Room {
    /// Room for everything: a slot is free, and nothing keeps the work from the turn.
    pub const FREE: Room = Room { slot: true, turn: None };
}

impl Default for Room {
    fn default() -> Self {
        Room::FREE
    }
}

/// What holds back the round a work would begin next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// The work's own pause, by the owner or by the engine.
    Pause,
    /// No slot is free.
    Slot,
    /// It is not the work's turn: another work of its project holds the turn, or has wanted it longer.
    Turn(TurnWait),
}

/// Whether the work has begun a round of a cell that takes a slot: a round of a cell that takes none, the engine's own
/// act or an agent's cell that says it takes none, does not make it begun, for such a cell runs as soon as it may.
pub fn begun(flow: &Flow, records: &Records) -> bool {
    records.with_index(|index, _, _| {
        (RunsRead::new(records, index.runs()).runs())
            .filter(|run| run.began > 0)
            .any(|run| (flow.place(&run.started.cell)).is_none_or(|i| flow.cells()[i].slot))
    })
}

/// Whether the work takes a slot now: a round of a cell that takes one is under way; a round of a cell that takes none,
/// an agent's among them, takes none. A round under way of a cell the flow no longer has takes one, for nothing says
/// that it does not; so does the round of a run that was abandoned, until it has ended.
pub fn taking_slot(flow: &Flow, records: &Records) -> bool {
    records.with_index(|index, _, _| {
        (RunsRead::new(records, index.runs()).unended())
            .any(|run| (flow.place(&run.started.cell)).is_none_or(|i| flow.cells()[i].slot))
    })
}

/// Whether the cell of this id takes the turn of its work's project. A cell the flow no longer has takes none: nothing
/// says that it does.
fn takes_turn(flow: &Flow, cell: &CellId) -> bool {
    flow.place(cell).is_some_and(|i| flow.cells()[i].turn)
}

/// Whether a hold of the turn goes on at the cell of this id: it takes the turn, or it is an act of the engine's own,
/// which no agent carries out and which runs as soon as it may. An agent's cell that takes no slot is no such act. A
/// cell the flow no longer has is neither.
fn within_turn(flow: &Flow, cell: &CellId) -> bool {
    flow.place(cell)
        .is_some_and(|i| flow.cells()[i].turn || !flow.cells()[i].agent)
}

/// Whether the work's walk stands where a hold of its project's turn goes on: it has not ended, and its latest round is
/// of a cell that takes the turn or of an act of the engine's own, and either that round is under way, or it has ended
/// and the work's walk stands at such a cell, to begin a round of it (a run to start, or a run at rest to go on) or
/// waiting there only for what the engine does for the run (the wait before a round that failed in passing is tried
/// again, a tool's call), with no pause of its own having held it since the round ended. So a check, the check again
/// where main moved, a round that failed and is tried again, the look at whether the work merges that main's move
/// before the merge calls for, and the merge that follows a check that passed are one hold; the work lets go as its
/// walk stands anywhere else (it was sent back, waits for main, for an answer or for the owner's word, has ended), and
/// as its own pause, the owner's or the engine's after rounds that failed, holds it once its round under way has ended.
/// A pause set and lifted while the round was under way does not end it. A hold begins only with a round of a cell that
/// takes the turn, which the caller sees: an act of the engine's own continues one and never begins one.
///
/// A pause written in a batch (Pause all, or the engine's pause of the works going on as it starts) is no pause of the
/// work's own here: it holds no other work up, and a stop of every work, or a restart, must not give the turn to another
/// work between a check that passed and its merge, which would be a passed check done again (principle
/// keep-what-was-paid-for). A work paused in a batch that holds the turn keeps it while it stands paused, and a work
/// let on alone waits for it until that work is let on and has merged.
///
/// A work holds the turn only while this has held at every moment since its round of such a cell began: once it let go,
/// its walk coming back to such a cell takes the turn back no more, and the hold begins again only with the work's next
/// round of such a cell, which begins only where the turn is given to it.
pub fn keeps_turn(flow: &Flow, records: &Records) -> bool {
    let Some(latest) = records.rounds.iter().max_by_key(|round| round.at) else {
        return false;
    };
    let Some(started) = records.started.iter().find(|s| s.run == latest.run) else {
        return false;
    };
    if !within_turn(flow, &started.cell) || records.stopped().is_some() {
        return false;
    }
    if ended(flow.ending(), records).is_some() {
        return false;
    }
    // The latest round of the run is the run's latest round of all, whichever it is.
    let began = records.rounds.iter().filter(|round| round.run == latest.run).count();
    let mut returned: Vec<Seq> = (records.returned.iter())
        .filter(|returned| returned.run == latest.run)
        .map(|returned| returned.at)
        .collect();
    if returned.len() < began {
        return true;
    }
    returned.sort();
    let Some(end) = returned.get(began - 1).copied() else {
        return false;
    };
    // Its own pause: one that held it as the round ended, or was set after. A pause written in a batch is not read: it
    // was written for every work going on, and holds no work up.
    let own = || records.pauses.iter().filter(|pause| pause.batch.is_none());
    let before = own()
        .filter(|pause| pause.at < end)
        .max_by_key(|pause| pause.at)
        .is_some_and(|pause| pause.paused);
    let after = own().any(|pause| pause.paused && pause.at > end);
    if before || after {
        return false;
    }
    match decide(flow, records) {
        // Held back by a pause only of a batch, for any other has been read above.
        Decision::Run { cell, .. } | Decision::GoOn { cell, .. } | Decision::Paused { cell } => {
            within_turn(flow, &cell)
        }
        Decision::Wait { at, on } => {
            within_turn(flow, &at)
                && !on.is_empty()
                && (on.iter()).all(|waited| matches!(waited, Waited::Halt { on: None, .. }))
        }
        _ => false,
    }
}

/// Whether the work's walk comes to a cell that takes the turn of its project, to begin a round of it, or, its own pause
/// holding it back, would. A work that comes to one and does not hold the turn wants it, and the one that has wanted it
/// longest has it next.
pub fn comes_to_turn(flow: &Flow, records: &Records) -> bool {
    match decide(flow, records) {
        Decision::Run { cell, .. } | Decision::GoOn { cell, .. } | Decision::Paused { cell } => takes_turn(flow, &cell),
        _ => false,
    }
}
