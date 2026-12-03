//! Which blocks of a cell would let a work go on that waits for what cells write and none of which will run, where its
//! run finished as a return would have it: the walk is read on the records with that finish added.

use decide::stuck_blocks;
use decide::{Test, TestKind, TestName};

use super::support::Says;
use super::*;

/// The research, which says whether a deeper look is needed and writes the plan; the implementation of the plan where
/// it is not; the check of the code, which alone writes whether it passed; and the merge, which waits for that. The
/// research's own cell is given, so that a test can say what it may write.
fn research_to_merge(research: Cell) -> World {
    research_to_merge_by(research, true)
}

/// The same, where the check's `checked` is written only by cells, or, `false`, by people too, as where a verdict may be
/// ruled on.
fn research_to_merge_by(research: Cell, by_cells: bool) -> World {
    let named = Test {
        kind: TestKind::All,
        reads: vec!["checked".into()],
        is: Some("yes".to_string()),
    };
    let cells = vec![
        research,
        when("deep", "no", cell("implement", &["plan"], &["code"])),
        cell("check", &["code"], &["checked"]),
        requiring("checked", cell("merge", &["checked"], &[])),
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([(TestName::from("checked"), named)]));
    if by_cells {
        w.written_by_cells("checked");
    }
    w.person_writes("background");
    w
}

fn the_research() -> Cell {
    cell("research", &["background"], &["deep", "plan"])
}

fn deep_is_a_choice() -> BTreeMap<BlockId, Vec<String>> {
    BTreeMap::from([("deep".into(), vec!["yes".to_string(), "no".to_string()])])
}

/// The blocks that would let the work go on, where the research, its round ended, finishes dealing with the background
/// and writing these.
fn stuck_after(w: &mut World, writes: &[(&str, Says)]) -> Vec<BlockId> {
    stuck_after_pausing(w, writes, false)
}

/// The same, where `pausing` has the owner pause the work while the research's round is under way.
fn stuck_after_pausing(w: &mut World, writes: &[(&str, Says)], pausing: bool) -> Vec<BlockId> {
    let run = w.start("research");
    if pausing {
        w.pause();
    }
    w.returns("research");
    let writes: Vec<Write> = writes
        .iter()
        .map(|(block, says)| Write {
            block: (*block).into(),
            meaning_unchanged: false,
            empty: false,
            value: match says {
                Says::Value(v) => Some((*v).to_string()),
                _ => None,
            },
        })
        .collect();
    let blocks = stuck_blocks(
        &w.flow,
        &w.records,
        run,
        &["background".into()],
        &writes,
        &deep_is_a_choice(),
    );
    assert_eq!(
        blocks,
        one_copy_for_each_block(
            &w.flow,
            &w.records,
            run,
            &["background".into()],
            &writes,
            &deep_is_a_choice()
        ),
        "the blocks differ from those of a walk on its own copy of the records for each block"
    );
    blocks
}

/// What `stuck_blocks` says, worked out as its documentation says it: the walk is taken on a copy of the records with
/// the finish added, and, where that leaves the work held for what cells write, once more on a copy of its own for each
/// block of the cell that could be written in turn.
fn one_copy_for_each_block(
    flow: &Flow,
    records: &decide::Records,
    run: RunId,
    dealt_with: &[BlockId],
    writes: &[Write],
    choices: &BTreeMap<BlockId, Vec<String>>,
) -> Vec<BlockId> {
    let cell = &flow.cells()[flow
        .place(
            &records
                .started
                .iter()
                .find(|s| s.run == run)
                .expect("the run started")
                .cell,
        )
        .expect("the cell is in the flow")];
    let leaves_to_cells = |decision: &Decision| match decision {
        Decision::Stalled { by, .. } => !by.is_empty(),
        Decision::Wait { on, .. } => {
            !on.is_empty()
                && on.iter().all(|waited| match waited {
                    Waited::Precondition { by, .. } => {
                        by.iter().any(|m| matches!(m, Maker::Cell { .. }))
                            && !by.iter().any(|m| matches!(m, Maker::Outside { .. }))
                    }
                    _ => false,
                })
        }
        _ => false,
    };
    let stalled = |extra: Option<&BlockId>| {
        let mut with = records.clone();
        let at = with.next_place();
        let mut writes = writes.to_vec();
        writes.extend(extra.map(|block| Write {
            block: block.clone(),
            meaning_unchanged: false,
            value: None,
            empty: false,
        }));
        with.finished.push(decide::Finished {
            run,
            at,
            writes,
            dealt_with: Some(dealt_with.to_vec()),
            waits_for: None,
        });
        leaves_to_cells(&decide::decide_in(flow, &with, decide::Room::FREE))
    };
    if !stalled(None) {
        return Vec::new();
    }
    let dialogues: Vec<&BlockId> = (cell.dialogues.keys())
        .chain(cell.verdicts.values().map(|v| &v.dialogue))
        .collect();
    (cell.outputs.iter())
        .filter(|block| !choices.contains_key(*block) && !dialogues.contains(block) && !cell.runs_on.contains(*block))
        .filter(|block| !writes.iter().any(|w| &w.block == *block))
        .filter(|block| records.next_number([*block]) == 1)
        .filter(|block| !stalled(Some(*block)))
        .cloned()
        .collect()
}

// The item's case: the research says no deeper look is needed and hands in no plan, so nothing runs the implementation,
// the check never writes what the merge waits for, and the work stalls. The plan is what would let it go on.
#[test]
fn a_research_that_says_no_deeper_look_with_no_plan_would_leave_the_work_stuck_for_the_plan() {
    let mut w = research_to_merge(the_research());
    assert_eq!(stuck_after(&mut w, &[("deep", Value("no"))]), ["plan".into()]);
}

#[test]
fn a_research_that_hands_in_the_plan_beside_its_choice_leaves_the_work_able_to_go_on() {
    let mut w = research_to_merge(the_research());
    assert!(stuck_after(&mut w, &[("deep", Value("no")), ("plan", Matters)]).is_empty());
}

#[test]
fn a_plan_that_has_a_version_already_is_no_block_the_return_lacks() {
    let mut w = research_to_merge(the_research());
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("check", &[("checked", Value("no"))]);
    w.person_writes("background");
    // The research runs again for the background and changes nothing: the work would stall at the merge, but the plan
    // has a version, so there is no block of the research's that has none.
    assert!(stuck_after(&mut w, &[("deep", Value("no"))]).is_empty());
}

// The research has many blocks it could be told to write, and only the plan, which the implementation reads, would let
// the work go on: the walk is taken once for each block, and only the plan is named.
#[test]
fn a_cell_with_many_blocks_to_write_is_told_only_the_one_that_would_let_the_work_go_on() {
    let research = cell(
        "research",
        &["background"],
        &["deep", "notes", "risks", "sources", "plan", "summary"],
    );
    let mut w = research_to_merge(research);
    assert_eq!(stuck_after(&mut w, &[("deep", Value("no"))]), ["plan".into()]);
}

#[test]
fn a_stall_no_block_of_the_cell_would_end_is_the_flows_and_names_nothing() {
    let mut w = research_to_merge(cell("research", &["background"], &["deep"]));
    assert!(stuck_after(&mut w, &[("deep", Value("no"))]).is_empty());
}

#[test]
fn a_dialogue_block_of_the_cell_is_no_block_it_is_told_to_write() {
    let mut research = the_research();
    research.dialogues.insert("plan".into(), vec!["code".into()]);
    let mut w = research_to_merge(research);
    assert!(stuck_after(&mut w, &[("deep", Value("no"))]).is_empty());
}

// The work waits at the merge for what the check writes, which the owner may write too, as where a verdict may be ruled
// on: no call, question or limit is on its way, and the check, behind the research, will not run, so it is as stuck as
// where only cells write it, and was so in the item's case.
#[test]
fn a_precondition_the_owner_may_also_make_hold_is_one_no_cell_will_make_hold_either() {
    let mut w = research_to_merge_by(the_research(), false);
    assert_eq!(stuck_after(&mut w, &[("deep", Value("no"))]), ["plan".into()]);
    let mut w = research_to_merge_by(the_research(), false);
    assert!(stuck_after(&mut w, &[("deep", Value("no")), ("plan", Matters)]).is_empty());
}

// The pause of the work holds back what a cell would run and nothing the walk says before that (a wait, a stall), so a
// paused work is as stuck as one that is not, and one that a cell would go on with is not stuck for being paused.
#[test]
fn a_paused_work_is_stuck_where_it_would_be_if_it_were_not_and_not_where_a_cell_would_go_on() {
    let mut w = research_to_merge(the_research());
    assert_eq!(
        stuck_after_pausing(&mut w, &[("deep", Value("no"))], true),
        ["plan".into()]
    );
    let mut w = research_to_merge(the_research());
    assert!(stuck_after_pausing(&mut w, &[("deep", Value("no")), ("plan", Matters)], true).is_empty());
}

// A call held takes a place of the records like any entry, and the finish the check adds takes the place after every
// entry's, a call held's too: where it took the place of the hold, the records would be at fault (two entries at one
// place), which the check reads as a work that is not stuck. Here the hold of a call the research asked for is the last
// entry; the wait of the engine's it was held until is made after the run that asked finished, as the engine makes it.
#[test]
fn a_call_held_as_the_last_entry_of_the_records_does_not_hide_a_work_stuck_for_the_plan() {
    let mut w = research_to_merge(the_research());
    let asking = w.start("research");
    let asked = w.asks("research", None);
    w.done(asked);
    let run = w.start("research");
    w.returns("research");
    let wait = CallId(w.id());
    let at = w.tick();
    w.records.called.push(decide::Called {
        call: wait,
        run: asking,
        on: None,
        at,
    });
    let held = w.tick();
    w.records.held.push(decide::Held {
        call: asked,
        wait,
        at: held,
        obstacle: decide::Obstacle::Limit,
    });
    let deep = Write {
        block: "deep".into(),
        meaning_unchanged: false,
        empty: false,
        value: Some("no".to_string()),
    };
    assert_eq!(
        stuck_blocks(
            &w.flow,
            &w.records,
            run,
            &["background".into()],
            &[deep],
            &deep_is_a_choice()
        ),
        ["plan".into()]
    );
}

// A work that waits at its last cell for what only the owner writes is not waiting for what cells write: it is to be
// woken by the owner, and no return of the research is held for it.
#[test]
fn a_work_that_waits_only_for_the_owner_is_not_stuck() {
    let cells = vec![
        the_research(),
        when("deep", "no", cell("implement", &["plan"], &["code"])),
        cell("close", &["finish"], &[]),
    ];
    let mut w = World::new(cells);
    w.person_writes("background");
    assert!(stuck_after(&mut w, &[("deep", Value("no"))]).is_empty());
}

// A block the cell watches would run the cell itself again, not let the work go on.
#[test]
fn a_block_the_cell_itself_watches_is_no_block_it_is_told_to_write() {
    let mut w = research_to_merge(cell("research", &["background", "plan"], &["deep", "plan"]));
    assert!(stuck_after(&mut w, &[("deep", Value("no"))]).is_empty());
}
