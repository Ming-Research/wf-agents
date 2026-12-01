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
    stuck_blocks(
        &w.flow,
        &w.records,
        run,
        &["background".into()],
        &writes,
        &deep_is_a_choice(),
    )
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

#[test]
fn a_block_written_holding_nothing_is_a_block_the_return_lacks() {
    let mut w = research_to_merge(the_research());
    w.run("research", &[("deep", Value("no")), ("plan", Nothing)]);
    w.person_writes("background");
    // The plan has a version, which holds nothing: the implementation is not run by it, and a version that holds
    // something would run it.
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

// A choice the return left out is a block it is told to write too: a value of it lets the work go on, as here where the
// plan is handed in and the implementation waits to be told that no deeper look is needed.
#[test]
fn a_choice_the_return_leaves_out_is_named_where_a_value_of_it_lets_the_work_go_on() {
    let mut w = research_to_merge(the_research());
    assert_eq!(stuck_after(&mut w, &[("plan", Matters)]), ["deep".into()]);
}

/// The research, and an implementation that goes on only where the plan and the extra have each a version, as a named
/// test of all the content of both says: one of them alone does not let the work go on, and both together do.
fn research_whose_implementation_needs_both_the_plan_and_the_extra() -> World {
    let both = Test {
        kind: TestKind::AllContent,
        reads: vec!["plan".into(), "extra".into()],
        is: None,
    };
    let cells = vec![
        cell("research", &["background"], &["deep", "plan", "extra"]),
        when(
            "deep",
            "no",
            requiring("both", cell("implement", &["plan", "extra"], &["code"])),
        ),
        cell("check", &["code"], &["checked"]),
        requiring("checked", cell("merge", &["checked"], &[])),
    ];
    let checked = Test {
        kind: TestKind::All,
        reads: vec!["checked".into()],
        is: Some("yes".to_string()),
    };
    let tests = BTreeMap::from([("both".into(), both), ("checked".into(), checked)]);
    let mut w = World::with_tests(cells, tests);
    w.written_by_cells("checked");
    w.person_writes("background");
    w
}

// Where the work needs several blocks of the cell and none alone is enough, all those it needs are named together, each
// as one the work cannot do without.
#[test]
fn blocks_the_work_needs_together_are_named_together_and_only_those() {
    let mut w = research_whose_implementation_needs_both_the_plan_and_the_extra();
    assert_eq!(
        stuck_after(&mut w, &[("deep", Value("no"))]),
        ["plan".into(), "extra".into()]
    );
    // Where one of the two is handed in, the other alone is named.
    let mut w = research_whose_implementation_needs_both_the_plan_and_the_extra();
    assert_eq!(
        stuck_after(&mut w, &[("deep", Value("no")), ("plan", Matters)]),
        ["extra".into()]
    );
    let mut w = research_whose_implementation_needs_both_the_plan_and_the_extra();
    assert!(stuck_after(&mut w, &[("deep", Value("no")), ("plan", Matters), ("extra", Matters)]).is_empty());
}

// A block that lets the work go on alone is named alone, whatever else the cell may write.
#[test]
fn a_block_that_lets_the_work_go_on_alone_is_named_alone_beside_one_that_would_not() {
    let mut w = research_to_merge(cell("research", &["background"], &["deep", "plan", "extra"]));
    assert_eq!(stuck_after(&mut w, &[("deep", Value("no"))]), ["plan".into()]);
}

// A work at its last cell for a block that a cell and the owner both write is named for that block as one that only
// cells write is: the owner's word is no reason to leave out what the cell may write.
#[test]
fn a_block_that_runs_the_last_cell_and_the_owner_writes_too_is_named_where_the_cell_would_write_it() {
    let cells = vec![
        cell("research", &["background"], &["words"]),
        cell("last", &["words"], &[]),
    ];
    let mut w = World::new(cells);
    w.written_outside_by_owner("words", "words");
    w.person_writes("background");
    assert_eq!(stuck_after(&mut w, &[]), ["words".into()]);
}
