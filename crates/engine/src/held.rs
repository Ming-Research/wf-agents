//! What holds a work back, as the engine leaves it between two things that happen to it.
//!
//! The walk says, as data, what holds back a run it would start: the engine's pause of the work (`Paused`), its item's
//! hold or the running scope (`Stopped`), the turn of the work's project or a slot (a wait for one). Of a run at rest
//! that goes on, it is what the run does next that says whether anything holds it: a pause holds back only a round, and
//! only some rounds of a run that answers the owner, and the turn and a slot only the rounds of a cell that takes them.
//! That is worked out here, with the run's own log, by the same functions the engine's loop uses, so that what is shown
//! of a work and what the loop did with it cannot differ.

use decide::run::{self, Hold, Step};
use decide::{BlockId, Decision, Holder, Room, RunId, Write, decide_in, hold_in, told};
use flow::Compiled;
use work::Work;

use crate::handle::{answers, choices, log, requires, return_rules, stuck_blocks};

/// What holds back the round the work would begin next, in the room the engine leaves it; none where nothing does, or
/// where the work would begin no round. Of the holders, the work's own pause is given first, for only the owner lifts
/// it and it outlasts the others; then the turn, which another work gives up; then a slot.
pub fn held(flow: &Compiled, work: &Work, room: Room) -> Option<Holder> {
    held_for_decision(flow, work, room, &decide_in(&flow.flow, &work.records, room))
}

/// The holder for a reader that has already decided the work in this room.
pub fn held_for_decision(flow: &Compiled, work: &Work, room: Room, decision: &Decision) -> Option<Holder> {
    let records = &work.records;
    match decision {
        Decision::Paused { .. } => Some(Holder::Pause),
        Decision::Stopped { .. } => Some(Holder::Stopped),
        Decision::Wait { on, .. } => match on.as_slice() {
            [decide::Waited::Turn(turn)] => Some(Holder::Turn(*turn)),
            [decide::Waited::Slot] => Some(Holder::Slot),
            _ => None,
        },
        Decision::GoOn { run, cell } => with_run(flow, work, *run, |log, requires| {
            let held = |hold: Hold| run::next(log, requires, hold) == Step::Held;
            // The pause alone, as if the turn were this work's and a slot were free; then the turn; then everything the
            // room holds back.
            if held(hold_in(&flow.flow, records, *run, Room::FREE)) {
                // The engine's pause before the item's hold or the running scope: a person lets it on.
                if decide::paused(records) {
                    return Some(Holder::Pause);
                }
                return Some(Holder::Stopped);
            }
            let turn_only = Room { slot: true, ..room };
            if held(hold_in(&flow.flow, records, *run, turn_only)) {
                return room.turn_at(&flow.flow, cell).map(Holder::Turn);
            }
            held(hold_in(&flow.flow, records, *run, room)).then_some(Holder::Slot)
        })?,
        _ => None,
    }
}

/// Whether the run, a run of the work at rest between two rounds, would send back what it last returned if nothing
/// held it: what the engine has decided for it, whether or not a pause, the turn or a slot holds the round back now.
/// None of the holders changes this, for they hold a round back and decide nothing of what it is.
pub fn sends_back(flow: &Compiled, work: &Work, run: RunId) -> bool {
    with_run(flow, work, run, |log, requires| {
        matches!(run::next(log, requires, Hold::Nothing), Step::SendBack { .. })
    })
    // default: a run not in the work or whose cell the flow lacks has no round to send back, so false is true.
    .unwrap_or(false)
}

/// What `then` makes of the run's own log and of what the flow requires of what it returns, as the engine's loop reads
/// them; none where they cannot be read.
fn with_run<R>(
    flow: &Compiled,
    work: &Work,
    run: RunId,
    then: impl FnOnce(&run::Log, run::Requires<'_>) -> R,
) -> Option<R> {
    let records = &work.records;
    let choices = choices(flow);
    let rules = return_rules(flow, work, run);
    let answers = answers(flow, work, run);
    let told = told(&flow.flow, records, run)?;
    // As the loop asks it: a round the pause holds back is held whether the return before it was sent back for what it
    // left out of the blocks the work needs, or for any other fault.
    let stuck = |dealt_with: &[BlockId], writes: &[Write], asks: &[run::Asking]| {
        stuck_blocks(flow, work, &choices, run, dealt_with, writes, asks)
    };
    let asked = |name: &str| decide::questions::asked_of_run(&flow.flow, records, run, name);
    let requires = requires(
        flow,
        &choices,
        &rules,
        &answers,
        &told,
        Some(run::Stuck(&stuck)),
        run::AskedOf(&asked),
        work,
        run,
    )?;
    // default: nothing is said of what holds the round, and the step that next needs the log is refused with the
    // failed read.
    let log = log(flow, work, run, &told).ok()?;
    Some(then(&log, requires))
}
