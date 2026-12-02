//! What the room the engine leaves a work holds back, checked after every step in every room: the walk is asked what it
//! would decide in each, whatever room the history is in. With no slot free it decides what it decides with one, but
//! that a cell that takes a slot, which it would run, waits for one at that cell; and it holds back every round of a
//! run at rest of such a cell, and nothing else. When it is not the work's turn, it decides what it decides when it is,
//! but that a cell that takes the turn, which it would run, waits for it at that cell; and it holds back every round of
//! a run at rest of such a cell, and nothing else.

use decide::run::Hold;
use decide::{Decision, Flow, Records, Room, TurnWait, Waited, decide_in, hold_in};

use crate::histories::properties::Verdict;

/// What keeps the work from the turn in the rooms where it is not the work's.
const THEIRS: TurnWait = TurnWait { holder: 2, since: 700 };

pub const SLOT_HOLDS: &str = "with no slot free, a cell that takes one begins no round, and nothing else is held";
pub const TURN_HOLDS: &str =
    "when it is not the work's turn, a cell that takes the turn begins no round, and nothing else is held";

/// What the histories reached of the room, each of which at least `FLOOR` histories must reach.
pub const REACHED: &[&str] = &[SLOT_WAITED, SLOT_HELD, TURN_WAITED, TURN_HELD];

const SLOT_WAITED: &str = "a cell waits for a slot";
const SLOT_HELD: &str = "a run at rest has no round for want of a slot";
const TURN_WAITED: &str = "a cell waits for the turn";
const TURN_HELD: &str = "a run at rest has no round for want of the turn";

/// What must hold of the walk of these records in every room.
pub fn decision(v: &mut Verdict, flow: &Flow, records: &Records) {
    let free = decide_in(flow, records, Room { slot: true, turn: None });
    let full = decide_in(
        flow,
        records,
        Room {
            slot: false,
            turn: None,
        },
    );
    let expected = match &free {
        Decision::Run { cell, .. } if flow.cells()[flow.place(cell).expect("a cell of the flow")].slot => {
            v.count(SLOT_WAITED);
            Decision::Wait {
                at: cell.clone(),
                on: vec![Waited::Slot],
            }
        }
        other => other.clone(),
    };
    if full != expected {
        v.fail(
            SLOT_HOLDS,
            format!("with a slot free the walk decides {free:?}, and with none {full:?}"),
        );
    }
    for s in &records.started {
        let free = hold_in(flow, records, s.run, Room { slot: true, turn: None });
        let full = hold_in(
            flow,
            records,
            s.run,
            Room {
                slot: false,
                turn: None,
            },
        );
        let takes = flow.place(&s.cell).is_none_or(|i| flow.cells()[i].slot);
        let expected = if takes { Hold::Rounds } else { free };
        if takes
            && free != Hold::Rounds
            && matches!(decide_in(flow, records, Room::FREE), Decision::GoOn { run, .. } if run == s.run)
        {
            v.count(SLOT_HELD);
        }
        if full != expected {
            v.fail(
                SLOT_HOLDS,
                format!(
                    "of run {:?} with no slot free the room holds back {full:?}, with one {free:?}",
                    s.run
                ),
            );
        }
    }
    let mine = Room { slot: true, turn: None };
    let theirs = Room {
        slot: true,
        turn: Some(THEIRS),
    };
    let free = decide_in(flow, records, mine);
    let not_mine = decide_in(flow, records, theirs);
    let expected = match &free {
        Decision::Run { cell, .. } if flow.cells()[flow.place(cell).expect("a cell of the flow")].turn => {
            v.count(TURN_WAITED);
            Decision::Wait {
                at: cell.clone(),
                on: vec![Waited::Turn(THEIRS)],
            }
        }
        other => other.clone(),
    };
    if not_mine != expected {
        v.fail(
            TURN_HOLDS,
            format!("when it is the work's turn the walk decides {free:?}, and when it is not {not_mine:?}"),
        );
    }
    for s in &records.started {
        let free = hold_in(flow, records, s.run, mine);
        let not_mine = hold_in(flow, records, s.run, theirs);
        let takes = flow.place(&s.cell).is_some_and(|i| flow.cells()[i].turn);
        let expected = if takes { Hold::Rounds } else { free };
        if takes
            && free != Hold::Rounds
            && matches!(decide_in(flow, records, Room::FREE), Decision::GoOn { run, .. } if run == s.run)
        {
            v.count(TURN_HELD);
        }
        if not_mine != expected {
            v.fail(
                TURN_HOLDS,
                format!(
                    "of run {:?} when it is not the work's turn the room holds back {not_mine:?}, when it is {free:?}",
                    s.run
                ),
            );
        }
    }
}

/// What must hold of a decision to begin a round, as it is taken in the room the engine leaves the work: a cell that
/// takes the turn begins no run, in a room where it is not the work's.
pub fn begins(v: &mut Verdict, flow: &Flow, decision: &Decision, room: Room) {
    if let Decision::Run { cell, .. } = decision
        && room.turn.is_some()
        && flow.place(cell).is_some_and(|i| flow.cells()[i].turn)
    {
        v.fail(
            TURN_HOLDS,
            format!("{cell} begins a run when it is not the work's turn, though it takes the turn"),
        );
    }
}
