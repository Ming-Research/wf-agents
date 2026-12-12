//! When a cell that gathers has gathered long enough.
//!
//! The walk says a work waits while a cell gathers ([`Waited::Gathering`]), from its records alone: it reads no clock,
//! so it cannot say that the earliest version gathered has waited long enough. The engine can: that version came with
//! the thing that happened it belongs to, whose time the work keeps, and the cell's file says how long it waits at
//! most. Once that time has come the engine records it ([`decide::Gathered`]), and the walk runs the cell. The driver
//! wakes the engine then, and the page and the command line say when it will be, all by the time worked out here.

use decide::{CellId, Decision, Seq, Waited, decide};
use flow::Compiled;
use work::{Time, Work};

/// When the work's cell that gathers will have gathered long enough, as the walk decides the work on its records: the
/// time of the earliest version it gathered, and as long after it as the cell's file says. None where the work does
/// not wait for a cell that gathers.
pub fn gathered_until(flow: &Compiled, work: &Work) -> Option<Time> {
    gathered_until_of(flow, work, &decide(&flow.flow, &work.records))
}

/// When the work's cell that gathers will have gathered long enough ([`gathered_until`]), as this decision of the work
/// says, which its reader has already made.
pub fn gathered_until_of(flow: &Compiled, work: &Work, decision: &Decision) -> Option<Time> {
    let (cell, since) = gathering(decision)?;
    until(flow, cell, work.time_of(since)?)
}

/// The cell the decision waits at while it gathers, and the place of the earliest version it gathered; none where the
/// decision is no such wait.
pub(crate) fn gathering(decision: &Decision) -> Option<(&CellId, Seq)> {
    match decision {
        Decision::Wait { at, on } => match on.as_slice() {
            [Waited::Gathering { since, .. }] => Some((at, *since)),
            _ => None,
        },
        _ => None,
    }
}

/// The time the cell has gathered long enough at, the earliest version it gathered having come at `since`: none where
/// the flow has no such cell, or the cell gathers nothing.
pub(crate) fn until(flow: &Compiled, cell: &CellId, since: Time) -> Option<Time> {
    let place = flow.flow.place(cell)?;
    let wait = flow.cells.get(place)?.gathers_for.as_ref()?;
    Some(Time(since.0.saturating_add(wait.ms)))
}
