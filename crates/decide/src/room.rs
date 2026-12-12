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
//! So is whether a work has wanted the turn without a break: it wants it at a cell that takes it, and its wait goes on
//! while its walk stands at the cells of the turn or at an act of the engine's own ([`keeps_wanting`]).
//! Nothing is kept for it beyond those records and the flow.

use crate::flow::{CellId, Flow};
use crate::index::{Indexed, RunsRead};
use crate::records::{Records, Seq};
use crate::walk::{Decision, Waited, Walk, decide, decide_before, decide_on, ended, ended_in, read_then};

/// What the engine leaves room for, as the scheduler gives it to the walk of one work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// Whether a slot is free for the work, were it to begin a round of a cell that takes one.
    pub slot: bool,
    /// What keeps the work from the turn to check and merge, were it to begin a round of a cell that takes the turn:
    /// another work of its project holds the turn, or has wanted it longer. None where the turn is the work's, or the
    /// work wants none (a work that comes to no cell that takes the turn is held by nothing of it).
    pub turn: Option<TurnWait>,
    /// What keeps the work, which holds the turn in a lot, from beginning a round of its lot's check, a cell that takes
    /// the turn and that a datum stopping the engine's acts runs ([`checks_a_lot`]): another work of the lot, which is
    /// to check with it and cannot begin yet, or is past its check, which is then to be checked again with it; or, where
    /// the work's check would run on a version of the list that a run of it ended on, another work of the lot, until the
    /// list is written anew. None where nothing does. A cell of the turn that is not such a check is held by
    /// [`Room::turn`] alone.
    pub check: Option<TurnWait>,
}

/// Whose the turn to check and merge is, where it is not the work's, and since when the work has wanted it: the one
/// reading of both, which the walk, what holds a work back, the page, the command line and the time bar all say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TurnWait {
    /// The number of the work that has the turn.
    pub holder: u64,
    /// The time, in milliseconds, since the work has wanted the turn without a break, neither its own pause nor the
    /// engine's look at whether it merges breaking it ([`keeps_wanting`]).
    pub since: u64,
}

impl Room {
    /// Room for everything: a slot is free, and nothing keeps the work from the turn.
    pub const FREE: Room = Room {
        slot: true,
        turn: None,
        check: None,
    };

    /// What keeps the work from beginning a round of this cell for the turn: the turn, where the cell takes it; else,
    /// where the cell is a lot's check, what keeps that check from beginning.
    pub fn turn_at(&self, flow: &Flow, cell: &CellId) -> Option<TurnWait> {
        if !takes_turn(flow, cell) {
            return None;
        }
        self.turn.or(self.check.filter(|_| checks_a_lot(flow, cell)))
    }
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
        (RunsRead::new(records, index).runs())
            .filter(|run| run.began > 0)
            .any(|run| (flow.place(&run.started.cell)).is_none_or(|i| flow.cells()[i].slot))
    })
}

/// Whether the work takes a slot now: a round of a cell that takes one is under way; a round of a cell that takes none,
/// an agent's among them, takes none. A round under way of a cell the flow no longer has takes one, for nothing says
/// that it does not; so does the round of a run that was abandoned, until it has ended.
pub fn taking_slot(flow: &Flow, records: &Records) -> bool {
    records.with_index(|index, _, _| {
        (RunsRead::new(records, index).unended())
            .any(|run| (flow.place(&run.started.cell)).is_none_or(|i| flow.cells()[i].slot))
    })
}

/// Whether the cell of this id takes the turn of its work's project. A cell the flow no longer has takes none: nothing
/// says that it does.
fn takes_turn(flow: &Flow, cell: &CellId) -> bool {
    flow.place(cell).is_some_and(|i| flow.cells()[i].turn)
}

/// Whether the cell of this id is a lot's check: it takes the turn, and a datum that stops the engine's acts runs it
/// ([`crate::Outsiders::stops_acts`]), as the list of the works checked together does. A cell the flow no longer has is
/// none.
pub fn checks_a_lot(flow: &Flow, cell: &CellId) -> bool {
    flow.place(cell)
        .map(|i| &flow.cells()[i])
        .is_some_and(|cell| cell.turn && cell.runs_on.iter().any(|block| flow.stops_acts(block)))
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
    keeps_turn_before(flow, records, None)
}

/// Whether the walk stands where a hold of the turn goes on ([`keeps_turn`]), on the records as they stood before the
/// place `before`, or as they stand where none is given ([`stays_before`]).
/// The place is one at which a step of the engine ended, as a moment's place is (`walk::read_then`).
pub fn keeps_turn_before(flow: &Flow, records: &Records, before: Option<Seq>) -> bool {
    stays_before(flow, records, before, Stay::Hold)
}

/// Whether a work that has wanted the turn still wants it: its walk stands at a cell that takes the turn or at an act of
/// the engine's own, as for a hold ([`keeps_turn`]), or waits there for a list of its own ([`comes_to_turn`]). The look
/// at whether the work merges, which the engine makes again
/// as main moves while the work waits for the turn, breaks no wait; a work whose walk goes anywhere else (it was sent
/// back, waits for an answer or for the owner's word, was cancelled, has ended) gave the wait up, and wants the turn
/// from the time it comes to it again.
///
/// Unlike a hold, it does not read which cell the latest round was of where none is under way: the work that waits for
/// the turn at its check comes from the cell before it, and the look that main's move calls for comes next. It does not
/// read the work's own pause either, which passes the work over and breaks no wait.
pub fn keeps_wanting(flow: &Flow, records: &Records) -> bool {
    keeps_wanting_before(flow, records, None)
}

/// Whether a work that has wanted the turn still wants it ([`keeps_wanting`]), on the records as they stood before the
/// place `before`, or as they stand where none is given ([`stays_before`]).
/// The place is one at which a step of the engine ended, as a moment's place is (`walk::read_then`).
pub fn keeps_wanting_before(flow: &Flow, records: &Records, before: Option<Seq>) -> bool {
    stays_before(flow, records, before, Stay::Want)
}

/// What a walk stays at the cells of the turn for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stay {
    /// A hold of the turn goes on ([`keeps_turn`]).
    Hold,
    /// A wait for the turn goes on ([`keeps_wanting`]).
    Want,
}

/// Whether the work's walk stands where a hold of the turn or a wait for it goes on, on the records as they stood before
/// the place `before`, or as they stand where none is given: read through the index kept of them where it can read them
/// so (`walk::read_then`), the latest round and the run's returns and pauses found through it, and else on the records
/// whole or a copy of them with only the entries before the place.
fn stays_before(flow: &Flow, records: &Records, before: Option<Seq>, stay: Stay) -> bool {
    let read = read_then(records, before, |ix| stays_on(flow, &Walk::new(flow, ix), stay));
    // default: records the index cannot read so are read whole, or as a copy of them before the place, as the doc says.
    read.unwrap_or_else(|| match before {
        Some(place) => stays_whole(flow, &records.before(place), stay),
        None => stays_whole(flow, records, stay),
    })
}

/// Whether the walk stands where a hold of the turn or a wait for it goes on ([`stays_before`]), on a walk of records
/// that went on in order and hold no fault: what holds and what wants have in common, and what only a hold reads.
fn stays_on(flow: &Flow, walk: &Walk<'_>, stay: Stay) -> bool {
    let ix = walk.ix();
    if ix.stopped().is_some() || ended_in(flow.ending(), ix).is_some() {
        return false;
    }
    match ix.latest_round() {
        Some(latest) => {
            // A round of a run that never started is a fault of the records, which the walk reads elsewhere.
            let Some(run) = ix.run(latest.run) else {
                return false;
            };
            let within = within_turn(flow, &run.started.cell);
            // The latest round of the run is the run's latest round of all, whichever it is.
            if run.ended < run.began {
                return within;
            }
            if stay == Stay::Hold {
                if !within {
                    return false;
                }
                let Some(end) = ix.return_place(latest.run, run.began - 1) else {
                    return false;
                };
                // Its own pause: one that held it as the round ended, or was set after. A pause written in a batch is
                // not read: it was written for every work going on, and holds no work up. Read back from the latest
                // pause to the latest before the end.
                let mut after = false;
                let mut before = false;
                for pause in ix.pauses_back().filter(|pause| pause.batch.is_none()) {
                    if pause.at < end {
                        before = pause.paused;
                        break;
                    }
                    after |= pause.paused && pause.at > end;
                }
                if before || after {
                    return false;
                }
            }
        }
        // default: a work with no round has no hold; one that wanted the turn is read by what its walk comes to.
        None if stay == Stay::Hold => return false,
        None => {}
    }
    turn_held_by(flow, &decide_on(walk, Room::FREE), stay, || {
        waits_for_a_list_in(flow, ix)
    })
}

/// Whether the work's walk stands where a hold of the turn or a wait for it goes on ([`stays_before`]), on these records
/// whole, which may not have gone on in order.
fn stays_whole(flow: &Flow, records: &Records, stay: Stay) -> bool {
    if records.stopped().is_some() || ended(flow.ending(), records).is_some() {
        return false;
    }
    let latest = records.rounds.iter().max_by_key(|round| round.at);
    let started = latest.and_then(|latest| records.started.iter().find(|s| s.run == latest.run));
    let within = started.is_some_and(|started| within_turn(flow, &started.cell));
    match latest {
        Some(latest) => {
            // The latest round of the run is the run's latest round of all, whichever it is.
            let began = records.rounds.iter().filter(|round| round.run == latest.run).count();
            let mut returned: Vec<Seq> = (records.returned.iter())
                .filter(|returned| returned.run == latest.run)
                .map(|returned| returned.at)
                .collect();
            if returned.len() < began {
                return within;
            }
            if stay == Stay::Hold {
                if !within {
                    return false;
                }
                returned.sort();
                let Some(end) = returned.get(began - 1).copied() else {
                    return false;
                };
                // Its own pause: one that held it as the round ended, or was set after. A pause written in a batch is
                // not read: it was written for every work going on, and holds no work up.
                let own = || records.pauses.iter().filter(|pause| pause.batch.is_none());
                let before = own()
                    .filter(|pause| pause.at < end)
                    .max_by_key(|pause| pause.at)
                    .is_some_and(|pause| pause.paused);
                let after = own().any(|pause| pause.paused && pause.at > end);
                if before || after {
                    return false;
                }
            }
        }
        // default: a work with no round has no hold; one that wanted the turn is read by what its walk comes to.
        None if stay == Stay::Hold => return false,
        None => {}
    }
    turn_held_by(flow, &decide(flow, records), stay, || {
        waits_for_a_list_whole(flow, records)
    })
}

/// Whether the work, its own pauses read, stands where a hold of the turn or a wait for it goes on, on this decision:
/// the walk stands at a cell within the turn, to run it, go on with it or wait for its run's calls the engine makes; or,
/// for a wait, waits there only for a list of its own ([`waits_anew`]). A check that left its lot and runs again, as
/// where main moved, holds no turn while it still waits for a list of its own, which `waits_for_a_list` says.
fn turn_held_by(flow: &Flow, decision: &Decision, stay: Stay, waits_for_a_list: impl Fn() -> bool) -> bool {
    match decision {
        // A check that left its lot runs again where main moved, but still waits for a list of its own: it holds no
        // turn, and wants it.
        Decision::Run { cell, .. } | Decision::Paused { cell }
            if stay == Stay::Hold && takes_turn(flow, cell) && waits_for_a_list() =>
        {
            false
        }
        // Held back by a pause only of a batch, for any other has been read above.
        Decision::Run { cell, .. } | Decision::GoOn { cell, .. } | Decision::Paused { cell } => within_turn(flow, cell),
        Decision::Wait { at, on } => {
            within_turn(flow, at)
                && !on.is_empty()
                && ((on.iter()).all(|waited| matches!(waited, Waited::Halt { on: None, .. }))
                    || (stay == Stay::Want && waits_for_acts_anew(flow, on)))
        }
        _ => false,
    }
}

/// Whether each of these is a wait for a new version of a block that stops the engine's acts
/// ([`crate::Outsiders::stops_acts`]), which only its source outside the work writes: a check that left a lot waits for
/// a list of its own, and so for its project's turn, which the list comes with. Such a work wants the turn and holds
/// none.
fn waits_for_acts_anew(flow: &Flow, on: &[Waited]) -> bool {
    !on.is_empty()
        && (on.iter()).all(|waited| matches!(waited, Waited::Outside { source, .. } if flow.source_stops_acts(source)))
}

/// Whether the work's walk comes to a cell that takes the turn of its project, to begin a round of it, or, its own pause
/// holding it back, would; or waits at the cells of the turn only for a new version of a block that stops the engine's
/// acts, which comes with the turn, as a check that left its lot waits for a list of its own. A work that comes to one
/// and does not hold the turn wants it, and the one that has wanted it longest has it next.
pub fn comes_to_turn(flow: &Flow, records: &Records) -> bool {
    comes_to_turn_before(flow, records, None)
}

/// Whether the work's walk comes to a cell that takes the turn ([`comes_to_turn`]), on the records as they stood before
/// the place `before`, or as they stand where none is given, as [`decide_before`] decides on them.
/// The place is one at which a step of the engine ended, as a moment's place is (`walk::read_then`).
pub fn comes_to_turn_before(flow: &Flow, records: &Records, before: Option<Seq>) -> bool {
    match decide_before(flow, records, Room::FREE, before) {
        Decision::Run { cell, .. } | Decision::GoOn { cell, .. } | Decision::Paused { cell } => takes_turn(flow, &cell),
        // A check that left a lot waits at the cells of the turn for a list of its own, which comes with the turn.
        Decision::Wait { at, on } => within_turn(flow, &at) && waits_for_acts_anew(flow, &on),
        _ => false,
    }
}

/// Whether the work's walk waits at the cells of the turn only for a new version of a block that stops the engine's
/// acts ([`comes_to_turn`]): a check that left its lot, as its work does not merge onto the works before it in the
/// list, waits for a list of its own, which the driver does not give it with those works. Read through the index kept of
/// the records where it can read them (`walk::read_then`), and else on the records whole.
pub fn waits_anew(flow: &Flow, records: &Records) -> bool {
    let read = read_then(records, None, |ix| {
        let walk = Walk::new(flow, ix);
        waits_anew_on(flow, &decide_on(&walk, Room::FREE), || {
            waits_for_a_list_in(flow, walk.ix())
        })
    });
    // default: records the index cannot read are read whole, as the doc says.
    read.unwrap_or_else(|| waits_anew_on(flow, &decide(flow, records), || waits_for_a_list_whole(flow, records)))
}

/// Whether the work waits for a list of its own ([`waits_anew`]) on this decision, `waits_for_a_list` saying whether its
/// check's latest run said it waits for one that has not come.
fn waits_anew_on(flow: &Flow, decision: &Decision, waits_for_a_list: impl FnOnce() -> bool) -> bool {
    match decision {
        Decision::Wait { at, on } => within_turn(flow, at) && waits_for_acts_anew(flow, on),
        // Another block new to the cell, as main moving, runs it again, but what it waits for has not come.
        Decision::Run { cell, .. } | Decision::Paused { cell } => takes_turn(flow, cell) && waits_for_a_list(),
        _ => false,
    }
}

/// Whether the latest finished run of a cell that takes the turn said that what it wrote waits for a new version of a
/// block that stops the engine's acts, and since it finished no version of that block was written and no run of such a
/// cell began: a check that left its lot still waits for a list of its own, though another block new to it, as main
/// moving, would run it again. Read through the index kept of the records, on the records it reads.
fn waits_for_a_list_in(flow: &Flow, ix: &Indexed<'_>) -> bool {
    let of_turn = || (flow.cells().iter()).filter(|cell| cell.turn).map(|cell| &cell.id);
    let Some(latest) = of_turn()
        .filter_map(|cell| ix.finished_of(cell).next_back())
        .max_by_key(|fin| fin.finish.at)
    else {
        return false;
    };
    let at = latest.finish.at;
    let Some(waits) = &latest.finish.waits_for else {
        return false;
    };
    let came = ix.block(waits).is_some_and(|b| ix.raw(b, b.count() - 1).at > at);
    let began = of_turn().any(|cell| ix.runs_of(cell).next_back().is_some_and(|run| run.started.at > at));
    stops_acts_by_source(flow, waits) && !came && !began
}

/// Whether the latest finished run of a cell that takes the turn said that it waits for a list that has not come
/// ([`waits_for_a_list_in`]), on these records whole, which the index cannot read.
fn waits_for_a_list_whole(flow: &Flow, records: &Records) -> bool {
    let of_turn = |run| (records.started.iter()).any(|s| s.run == run && takes_turn(flow, &s.cell));
    let Some(latest) = (records.finished.iter())
        .filter(|finished| of_turn(finished.run))
        .max_by_key(|finished| finished.at)
    else {
        return false;
    };
    let Some(waits) = &latest.waits_for else {
        return false;
    };
    let came = (records.written.iter()).any(|w| w.block == *waits && w.at > latest.at);
    let began = (records.started.iter()).any(|s| s.at > latest.at && takes_turn(flow, &s.cell));
    stops_acts_by_source(flow, waits) && !came && !began
}

/// Whether the block is written by a source outside the work whose blocks stop the engine's acts.
fn stops_acts_by_source(flow: &Flow, block: &crate::flow::BlockId) -> bool {
    (flow.outsiders(block).and_then(|o| o.outside.as_deref())).is_some_and(|s| flow.source_stops_acts(s))
}
