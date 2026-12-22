//! What the engine as a whole leaves a work room for (`decide::Room`): where no slot is free, a cell that takes one
//! waits for it before it runs, a run at rest of such a cell has no round, and a cell that takes none, as the engine's
//! own acts, goes on as it would; and what the work's own pause holds back of a run at rest, the owner's words being
//! answered under it.

use decide::run::Hold;
use decide::{Room, decide_in, hold_in, taking_slot};

use super::*;

/// No slot free.
const FULL: Room = Room {
    slot: false,
    turn: None,
    check: None,
};

/// A research that reads the background, which people write, and the owner's words to it; an implementation that reads the plan;
/// both ran once, and the work rests at the merge.
fn ran() -> World {
    let cells = vec![
        cell("research", &["background", "to research"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ];
    let mut w = World::with_gate(cells);
    w.words(&["to research"]);
    w.person_writes("background");
    w.run("research", &[("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    assert_eq!(w.decide(), resting());
    w
}

/// The work's records with its own pause besides, after everything else.
fn paused_itself(w: &World) -> decide::Records {
    let mut records = w.records.clone();
    let last = (records.started.iter().map(|e| e.at))
        .chain(records.rounds.iter().map(|e| e.at))
        .chain(records.returned.iter().map(|e| e.at))
        .chain(records.finished.iter().map(|e| e.at))
        .chain(records.written.iter().map(|e| e.at))
        .chain(records.pauses.iter().map(|e| e.at))
        .max()
        .unwrap_or_default();
    records.push_pauses(decide::Pause {
        paused: true,
        at: Seq(last.0 + 1),
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    records
}

#[test]
fn with_no_slot_free_a_cell_that_takes_one_waits_for_it_and_one_that_takes_none_runs() {
    let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
    w.person_writes("request");
    assert_eq!(
        decide_in(&w.flow, &w.records, FULL),
        Decision::Wait {
            at: "plan".into(),
            on: vec![Waited::Slot],
        }
    );
    assert!(matches!(
        decide_in(&w.flow, &w.records, Room::FREE),
        Decision::Run { .. }
    ));
    let mut act = cell("plan", &["request"], &["plan"]);
    act.slot = false;
    w.install(vec![act, gate()]);
    assert_eq!(decide_in(&w.flow, &w.records, FULL), w.decide());
    assert!(matches!(w.decide(), Decision::Run { .. }));
}

#[test]
fn a_message_answered_under_the_works_own_pause_waits_for_a_slot_too() {
    let mut w = ran();
    w.person_writes("to research");
    w.pause();
    assert_eq!(
        decide_in(&w.flow, &w.records, FULL),
        Decision::Wait {
            at: "research".into(),
            on: vec![Waited::Slot],
        }
    );
}

#[test]
fn a_slot_holds_back_every_round_of_a_cell_that_takes_one_and_a_pause_what_a_pause_does() {
    let mut w = ran();
    w.person_writes("background");
    let run = w.start("research");
    w.returns("research");
    assert_eq!(hold_in(&w.flow, &w.records, run, Room::FREE), Hold::Nothing);
    assert_eq!(hold_in(&w.flow, &w.records, run, FULL), Hold::Rounds);
    assert_eq!(decide::hold(&w.flow, &paused_itself(&w), run), Hold::Rounds);
    // Of a run for the owner's words, the work's own pause holds back only a round given again after one that failed for which the
    // engine paused the work, and so, with the pause made before the run began, nothing; a slot, every round.
    w.finish("research", &[("plan", Matters)]);
    let mut paused = w.clone();
    paused.pause();
    let mut spoken = None;
    for w in [&mut w, &mut paused] {
        w.person_writes("to research");
        spoken = Some(w.start("research"));
        w.returns("research");
    }
    let spoken = spoken.expect("the spoken's run started");
    assert_eq!(
        paused.records.started.last().map(|s| s.run),
        Some(spoken),
        "the same run in both"
    );
    assert_eq!(decide::hold(&w.flow, &paused.records, spoken), Hold::Nothing);
    assert_eq!(hold_in(&w.flow, &w.records, spoken, FULL), Hold::Rounds);
    // The run goes on whatever the room: what it does next is the engine's to hold back.
    assert_eq!(decide_in(&w.flow, &w.records, FULL), go_on("research", spoken));
}

#[test]
fn a_work_takes_a_slot_while_a_round_of_a_cell_that_takes_one_is_under_way() {
    let mut act = cell("start", &["request"], &["place"]);
    act.slot = false;
    let mut w = World::with_gate(vec![act, cell("plan", &["place"], &["plan"])]);
    w.person_writes("request");
    assert!(!taking_slot(&w.flow, &w.records));
    w.start("start");
    assert!(
        !taking_slot(&w.flow, &w.records),
        "an act of the engine's own takes no slot"
    );
    w.finish("start", &[("place", Matters)]);
    w.start("plan");
    assert!(taking_slot(&w.flow, &w.records));
    w.returns("plan");
    assert!(!taking_slot(&w.flow, &w.records), "a run at rest takes no slot");
}
