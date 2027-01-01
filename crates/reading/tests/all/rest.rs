//! Where a work stands, read from its records alone (`Reading::rest`): each test builds a small work, as the walk's own
//! tests do, and says where the design tree puts it: moving, waiting for someone, stalled, or ended. What each expects
//! is taken from the design tree, never from the deciding code, which is asked only to agree.

use crate::support;

use std::collections::BTreeMap;

use decide::{Cell, CellId, Condition, Decision, Test, TestKind, TestName, Who};
use reading::{Reading, Rest};
use support::Says::{DoesNotMatter, Matters, Nothing, Value};
use support::{World, cell};

/// The cell requires the named test.
fn requiring(test: &str, mut c: Cell) -> Cell {
    c.requires.push(test.into());
    c
}

/// A cell that runs only while this block is this value.
fn when(block: &str, value: &str, mut c: Cell) -> Cell {
    c.applies = vec![Condition::Is {
        block: block.into(),
        value: value.into(),
    }];
    c
}

/// A cell that waits, by the named test of this name, until this block is yes; and the test.
fn waiting_for(test: &str, block: &str, c: Cell) -> (Cell, (TestName, Test)) {
    let named = Test {
        kind: TestKind::All,
        reads: vec![block.into()],
        is: Some("yes".to_string()),
        answer: None,
    };
    (requiring(test, c), (test.into(), named))
}

fn rest(w: &World) -> Rest {
    Reading::new(&w.flow, &w.records).rest(&w.flow)
}

fn id(cell: &str) -> CellId {
    cell.into()
}

fn stalled_at(cell: &str, on: &[&str]) -> Rest {
    Rest::Stalled {
        at: id(cell),
        on: on.iter().map(|t| Condition::Test((*t).into())).collect(),
    }
}

/// The research, which says whether a deeper look is needed and writes the plan; the implementation of the plan where
/// it is not; the check of the code, which alone writes whether it passed; and the merge, which waits for that.
fn research_to_merge() -> World {
    let (merge, named) = waiting_for("checked", "checked", cell("merge", &["checked"], &[]));
    let cells = vec![
        cell("research", &["background"], &["deep", "plan"]),
        when("deep", "no", cell("implement", &["plan"], &["code"])),
        cell("check", &["code"], &["checked"]),
        merge,
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_by_cells("checked");
    w.person_writes("background");
    w
}

/// The same, the check run by main as well, which a source outside the work writes.
fn checked_on_main() -> World {
    checked_on_main_by(cell("check", &["code", "main"], &["checked"]))
}

/// The same, with this cell as the check, which runs on main as well.
fn checked_on_main_by(check: Cell) -> World {
    let (merge, named) = waiting_for("checked", "checked", cell("merge", &["checked"], &[]));
    let cells = vec![
        cell("research", &["background"], &["deep", "plan"]),
        when("deep", "no", cell("implement", &["plan"], &["code"])),
        check,
        merge,
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_by_cells("checked");
    w.person_writes("background");
    w.written_outside("main", "main");
    w
}

#[test]
fn a_cell_with_something_new_to_run_on_is_moving_at_that_cell() {
    let w = research_to_merge();
    assert_eq!(rest(&w), Rest::Moving { at: id("research") });
}

#[test]
fn a_work_waiting_only_for_what_a_cell_writes_that_will_not_run_is_stalled() {
    let mut w = research_to_merge();
    w.run("research", &[("deep", Value("no"))]);
    // No plan: the implementation has nothing new, so neither has the check, and only the check makes the merge's
    // precondition hold.
    assert_eq!(rest(&w), stalled_at("merge", &["checked"]));
    // The same whether or not the work is paused.
    w.engine_pauses("it can go on by itself no further");
    assert_eq!(rest(&w), stalled_at("merge", &["checked"]));
}

#[test]
fn a_work_waiting_for_a_block_a_person_writes_waits_and_is_not_stalled() {
    // The merge waits for the owner's word, which people write.
    let mut w = World::with_gate(vec![cell("first", &["brief"], &["b0"])]);
    w.person_writes("brief");
    w.run("first", &[("b0", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("merge") });
}

#[test]
fn a_work_waiting_for_a_block_a_source_outside_the_work_writes_waits() {
    let (merge, named) = waiting_for("merged", "merged", cell("merge", &["merged"], &[]));
    let mut w = World::with_tests(vec![cell("first", &["brief"], &[]), merge], BTreeMap::from([named]));
    w.written_outside("merged", "dependencies");
    w.person_writes("brief");
    w.run("first", &[]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("merge") });
}

#[test]
fn a_check_that_said_what_it_wrote_waits_for_main_has_the_work_wait_and_without_it_stalls_it() {
    let mut w = checked_on_main();
    w.outside_writes("main");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run_waiting_for("check", &[("checked", Value("no"))], "main");
    assert_eq!(rest(&w), Rest::Waiting { at: id("merge") });
    // Main moves, and the check is entered again.
    w.outside_writes("main");
    assert_eq!(rest(&w), Rest::Moving { at: id("check") });

    let mut w = checked_on_main();
    w.outside_writes("main");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("check", &[("checked", Value("no"))]);
    assert_eq!(rest(&w), stalled_at("merge", &["checked"]));
}

#[test]
fn a_check_that_wrote_no_block_the_merge_waits_on_has_the_work_wait_for_nothing() {
    // The check says that what it wrote waits for main, but it wrote the report and not the word the merge waits on.
    let mut w = checked_on_main_by(cell("check", &["code", "main"], &["checked", "report"]));
    w.outside_writes("main");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run_waiting_for("check", &[("report", Matters)], "main");
    assert_eq!(rest(&w), stalled_at("merge", &["checked"]));
}

#[test]
fn a_work_waits_for_main_only_until_main_has_moved_where_the_check_cannot_run_on_it() {
    let mut w = checked_on_main_by(when("deep", "no", cell("check", &["code", "main"], &["checked"])));
    w.outside_writes("main");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run_waiting_for("check", &[("checked", Value("no"))], "main");
    assert_eq!(rest(&w), Rest::Waiting { at: id("merge") });
    // The research now says a deeper look is needed, which skips the check, and then main moves: what the check waited
    // for has come, and the check, skipped, is not run on it.
    w.person_writes("background");
    w.run("research", &[("deep", Value("yes")), ("plan", Matters)]);
    w.outside_writes("main");
    assert_eq!(rest(&w), stalled_at("merge", &["checked"]));
}

#[test]
fn a_call_for_a_person_is_waited_for_and_one_the_engine_makes_is_not() {
    let (gated, named) = waiting_for("ok", "ok", cell("gated", &["ok"], &[]));
    let mut w = World::with_tests(vec![cell("first", &["brief"], &["ok"]), gated], BTreeMap::from([named]));
    w.written_by_cells("ok");
    w.person_writes("brief");
    w.run("first", &[("ok", Value("yes"))]);
    w.start("gated");
    let call = w.calls("gated", Some(Who::Owner));
    assert_eq!(rest(&w), Rest::Waiting { at: id("gated") });
    w.done(call);
    assert_eq!(rest(&w), Rest::Moving { at: id("gated") });

    let (gated, named) = waiting_for("ok", "ok", cell("gated", &["ok"], &[]));
    let mut w = World::with_tests(vec![cell("first", &["brief"], &["ok"]), gated], BTreeMap::from([named]));
    w.written_by_cells("ok");
    w.person_writes("brief");
    w.run("first", &[("ok", Value("yes"))]);
    w.start("gated");
    w.calls("gated", None);
    assert_eq!(rest(&w), Rest::Moving { at: id("gated") });
}

#[test]
fn a_call_for_a_person_keeps_a_work_from_being_stalled_until_it_has_its_result() {
    let (gated, named) = waiting_for("ok", "ok", cell("gated", &["ok"], &[]));
    let mut w = World::with_tests(vec![cell("first", &["brief"], &["ok"]), gated], BTreeMap::from([named]));
    w.written_by_cells("ok");
    w.person_writes("brief");
    w.run("first", &[("ok", Value("yes"))]);
    w.start("gated");
    let call = w.calls("gated", Some(Who::Owner));
    w.person_writes("brief");
    w.run("first", &[("ok", Value("no"))]);
    // The owner's answer may come, and what is waited for besides is only the first cell's, which has nothing new.
    assert_eq!(rest(&w), Rest::Waiting { at: id("gated") });
    w.done(call);
    assert_eq!(rest(&w), stalled_at("gated", &["ok"]));
}

#[test]
fn a_cell_owed_the_result_of_a_call_it_asked_for_holds_the_work_at_it_until_the_result_is_in() {
    let cells = || vec![cell("first", &["brief"], &["b0"]), cell("later", &["b0"], &[])];
    let mut w = World::with_gate(cells());
    w.person_writes("brief");
    w.start("first");
    // The run asked and finished, dealing with nothing, and nothing runs the cell before the answer comes: the work
    // waits at the cell, not at the merge after it.
    let call = w.asks("first", Some(Who::Owner));
    assert_eq!(rest(&w), Rest::Waiting { at: id("first") });
    w.done(call);
    assert_eq!(rest(&w), Rest::Moving { at: id("first") });

    // A call the engine makes is not waited for: the work moves on at the cell as the engine makes it.
    let mut w = World::with_gate(cells());
    w.person_writes("brief");
    w.start("first");
    w.asks("first", None);
    assert_eq!(rest(&w), Rest::Moving { at: id("first") });
}

#[test]
fn a_question_that_waits_holds_the_work_waiting_until_it_is_answered() {
    let mut w = World::with_gate(vec![cell("ask", &["brief"], &["b0"]), cell("later", &["b0"], &[])]);
    w.person_writes("brief");
    w.run("ask", &[("b0", Matters)]);
    let at = w.questions("ask", "which", true);
    assert_eq!(rest(&w), Rest::Waiting { at: id("ask") });
    w.answers("which", at, 1);
    assert_ne!(rest(&w), Rest::Waiting { at: id("ask") });
}

#[test]
fn a_question_that_waits_holds_nothing_once_its_cell_is_skipped() {
    let cells = vec![
        cell("research", &["brief"], &["deep", "plan"]),
        when("deep", "no", cell("ask", &["plan"], &["b0"])),
        cell("later", &["b0"], &[]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("brief");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("ask", &[("b0", Matters)]);
    w.questions("ask", "which", true);
    assert_eq!(rest(&w), Rest::Waiting { at: id("ask") });
    // The brief is written again, which runs the research, the cell before the one the question holds; it now says a
    // deeper look is needed: the cell is skipped, and nothing runs it to take the answer.
    w.person_writes("brief");
    w.run("research", &[("deep", Value("yes")), ("plan", Matters)]);
    assert_ne!(rest(&w), Rest::Waiting { at: id("ask") });
    assert!(!matches!(w.decide(), Decision::Wait { at, .. } if at == id("ask")));
}

#[test]
fn a_work_whose_last_cell_has_run_has_ended_and_a_cancelled_one_with_a_run_open_is_moving() {
    let mut w = World::with_gate(vec![cell("first", &["brief"], &["b0"])]);
    w.person_writes("brief");
    w.run("first", &[("b0", Matters)]);
    w.says("the merge may go", true);
    w.run("merge", &[]);
    assert_eq!(rest(&w), Rest::Ended);
    assert!(matches!(w.decide(), Decision::Ended(_)));

    let mut w = World::with_gate(vec![cell("first", &["brief"], &["b0"])]);
    w.person_writes("brief");
    w.start("first");
    w.cancel();
    // Its run is still open, which is abandoned first.
    assert_eq!(rest(&w), Rest::Moving { at: id("first") });
}

#[test]
fn a_round_under_way_is_moving_at_the_cell_of_its_run() {
    let mut w = World::with_gate(vec![cell("first", &["brief"], &["b0"])]);
    w.person_writes("brief");
    w.start("first");
    assert_eq!(rest(&w), Rest::Moving { at: id("first") });

    // A person sets the word its precondition reads to no while the round is under way: the round ends first, and
    // only then does the work wait at the cell for the person's word.
    let (gated, named) = waiting_for("ok", "ok", cell("gated", &["ok"], &[]));
    let mut w = World::with_tests(vec![gated], BTreeMap::from([named]));
    w.person_sets("ok", "yes");
    w.start("gated");
    w.person_sets("ok", "no");
    assert_eq!(rest(&w), Rest::Moving { at: id("gated") });
    w.returns("gated");
    assert_eq!(rest(&w), Rest::Waiting { at: id("gated") });
}

#[test]
fn a_cancelled_work_whose_stopped_round_has_not_returned_is_moving_until_it_has() {
    let mut w = World::with_gate(vec![cell("first", &["brief"], &["b0"])]);
    w.person_writes("brief");
    let run = w.start("first");
    w.cancel();
    w.abandon();
    // The run is abandoned, and its round is still being stopped: nothing of the work is yet at rest.
    assert_eq!(rest(&w), Rest::Moving { at: id("first") });
    assert!(matches!(w.decide(), Decision::Busy { .. }));
    w.stopped(run);
    assert_eq!(rest(&w), Rest::Ended);
    assert!(matches!(w.decide(), Decision::Ended(_)));
}

#[test]
fn a_work_at_its_last_cell_waits_for_a_block_a_person_or_a_source_writes_and_is_stalled_only_for_cells() {
    let last = || cell("last", &["words"], &[]);
    // A person writes the block that runs the last cell, and no version of it is new.
    let mut w = World::new(vec![cell("first", &["brief"], &["b0"]), last()]);
    w.written_outside_by_owner("words", "words");
    w.person_writes("brief");
    w.run("first", &[("b0", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("last") });
    assert!(matches!(w.decide(), Decision::Wait { .. }));
    // A source outside the work writes it.
    w.written_outside("words", "dependencies");
    assert_eq!(rest(&w), Rest::Waiting { at: id("last") });
    assert!(matches!(w.decide(), Decision::Wait { .. }));
    // Only the cell before writes it, and it ran and wrote nothing.
    let mut w = World::new(vec![cell("first", &["brief"], &["words"]), last()]);
    w.person_writes("brief");
    w.run("first", &[]);
    assert_eq!(
        rest(&w),
        Rest::Stalled {
            at: id("last"),
            on: vec![]
        }
    );
    assert!(matches!(w.decide(), Decision::Stalled { .. }));
}

#[test]
fn a_work_held_by_a_test_of_all_content_is_stalled_until_every_block_it_reads_holds_something() {
    // The merge requires that both blocks the cell before writes hold something, which only that cell writes.
    let both = Test {
        kind: TestKind::AllContent,
        reads: vec!["a".into(), "b".into()],
        is: None,
        answer: None,
    };
    let merge = requiring("handed_in", cell("merge", &["a", "b"], &[]));
    let mut w = World::with_tests(
        vec![cell("first", &["brief"], &["a", "b"]), merge],
        BTreeMap::from([("handed_in".into(), both)]),
    );
    w.written_by_cells("a");
    w.written_by_cells("b");
    w.person_writes("brief");
    // One of them written: the other has nothing, so the test does not hold and nothing will run to write it.
    w.run("first", &[("a", Matters)]);
    assert_eq!(rest(&w), stalled_at("merge", &["handed_in"]));
    // Both written, the second holding nothing: it holds nothing still.
    w.person_writes("brief");
    w.run("first", &[("a", Matters), ("b", Nothing)]);
    assert_eq!(rest(&w), stalled_at("merge", &["handed_in"]));
    // Both holding something: the merge has something new to run on and nothing holds it.
    w.person_writes("brief");
    w.run("first", &[("a", Matters), ("b", Matters)]);
    assert_eq!(rest(&w), Rest::Moving { at: id("merge") });
    assert!(matches!(w.decide(), Decision::Run { .. }));
}

#[test]
fn a_cancelled_work_with_nothing_open_has_ended() {
    let mut w = World::with_gate(vec![cell("first", &["brief"], &["b0"])]);
    w.person_writes("brief");
    w.run("first", &[("b0", Matters)]);
    w.cancel();
    assert_eq!(rest(&w), Rest::Ended);
    assert!(matches!(w.decide(), Decision::Ended(_)));
}

#[test]
fn an_open_run_of_a_cell_that_no_longer_applies_is_moving_at_it_to_be_abandoned() {
    let cells = vec![
        cell("research", &["brief"], &["deep", "plan"]),
        when("deep", "no", cell("implement", &["plan"], &["code"])),
        cell("later", &["code"], &[]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("brief");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    // The implementation's run is at rest, its round ended, when the brief is written again and the research now says
    // a deeper look is needed: the cell is skipped, and its run is abandoned before anything else.
    w.start("implement");
    w.returns("implement");
    w.person_writes("brief");
    w.run("research", &[("deep", Value("yes")), ("plan", Matters)]);
    assert_eq!(rest(&w), Rest::Moving { at: id("implement") });
}

#[test]
fn a_cell_at_its_limit_of_ways_round_waits_for_the_owner_and_moves_once_let_go() {
    let cells = vec![
        cell("implement", &["plan", "opinions"], &["code"]),
        cell("review", &["code"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    // The review sends the code back twice, and its third opinion in a row, as many as the cell's limit, has the cell
    // wait.
    for _ in 0..2 {
        w.run("review", &[("opinions", Matters)]);
        w.run("implement", &[("code", Matters)]);
    }
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("implement") });
    w.let_go("implement");
    assert_eq!(rest(&w), Rest::Moving { at: id("implement") });
}

// A cell is at its limit where one cell has sent it back as many times in a row as the limit: a cell that passed between
// its sends starts its count anew, and the sends of different cells are not added (decision
// every-way-round-has-a-limit).
#[test]
fn a_cell_is_at_its_limit_of_ways_round_only_where_one_cell_sent_it_back_as_often_in_a_row() {
    let mut implement = cell("implement", &["plan", "opinions", "notes"], &["code"]);
    implement.limit = 2;
    let cells = vec![
        implement,
        cell("review", &["code"], &["opinions"]),
        cell("audit", &["code"], &["notes"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    // The review says no, the audit says no after the review passes, and the review says no again: the review passed
    // between its two no's, and the work is not at a limit, though the cell has gone round twice.
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[]);
    w.run("audit", &[("notes", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Moving { at: id("implement") });
    // The audit's second no in a row, its runs in between being none, is as many as the limit.
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[]);
    w.run("audit", &[("notes", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("implement") });
    w.let_go("implement");
    assert_eq!(rest(&w), Rest::Moving { at: id("implement") });
}

// New content of the work's branch that the cell sent back handed in starts the count anew; an answer without any does
// not (decision every-way-round-has-a-limit).
#[test]
fn a_cell_is_at_its_limit_of_ways_round_only_for_sends_back_since_its_last_new_branch_content() {
    let mut implement = cell("implement", &["plan", "opinions"], &["code", "reply"]);
    implement.limit = 2;
    let cells = vec![implement, cell("review", &["code", "reply"], &["opinions"])];
    let mut w = World::with_gate(cells);
    w.branch_content("code");
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    for _ in 0..3 {
        w.run("review", &[("opinions", Matters)]);
        assert_eq!(rest(&w), Rest::Moving { at: id("implement") });
        w.run("implement", &[("code", Matters)]);
    }
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("reply", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("implement") });
}

/// A cell kept by what happened and by waits, which writes nothing, and a person's version of each.
fn keeping() -> World {
    let mut w = World::unending(vec![cell("keep", &["happened", "waits"], &[])]);
    w.person_writes("waits");
    w.person_writes("happened");
    w
}

/// The cell is entered for what is new to it, and its return deals with all of that but the waits.
fn leaves_the_waits(w: &mut World) {
    w.start("keep");
    let dealt: Vec<String> = w.ran_by("keep").into_iter().filter(|block| block != "waits").collect();
    let dealt: Vec<&str> = dealt.iter().map(String::as_str).collect();
    w.finish_dealing("keep", &dealt, &[]);
}

// A version that another cell hands in as changing nothing in meaning over the one it was told of is no new data: the
// returns that left the version before it still count as having left it, and the cell stays at its limit of leaves.
#[test]
fn a_version_a_run_hands_in_as_changing_nothing_does_not_end_the_row_of_returns_that_left_the_waits() {
    let mut w = World::unending(vec![cell("other", &["go"], &["waits"]), cell("keep", &["waits"], &[])]);
    w.person_writes("waits");
    for _ in 0..3 {
        w.start("keep");
        w.finish_dealing("keep", &[], &[]);
    }
    assert_eq!(rest(&w), Rest::Waiting { at: id("keep") });
    w.person_writes("go");
    w.run("other", &[("waits", DoesNotMatter)]);
    assert_eq!(
        rest(&w),
        Rest::Waiting { at: id("keep") },
        "a version of what it left that changes nothing in meaning is no new data"
    );
}

// A cell is at its limit of leaves where its last returns, as many in a row as the limit, each asked for no call and
// left the same version of a block that runs it undealt with, and nothing else is new to it: a new version of what it
// left or of another block that runs it ends the row, and the owner letting it go on counts the returns anew (decision
// every-way-round-has-a-limit).
#[test]
fn a_cell_whose_last_returns_each_left_the_same_version_undealt_with_waits_for_the_owner_at_its_limit_of_leaves() {
    let mut w = keeping();
    for _ in 0..2 {
        assert_eq!(rest(&w), Rest::Moving { at: id("keep") });
        leaves_the_waits(&mut w);
    }
    assert_eq!(
        rest(&w),
        Rest::Moving { at: id("keep") },
        "two returns are one short of the limit"
    );
    leaves_the_waits(&mut w);
    assert_eq!(rest(&w), Rest::Waiting { at: id("keep") });
    w.person_writes("waits");
    assert_eq!(
        rest(&w),
        Rest::Moving { at: id("keep") },
        "a new version of what it left runs it"
    );

    let mut w = keeping();
    for _ in 0..3 {
        leaves_the_waits(&mut w);
    }
    assert_eq!(rest(&w), Rest::Waiting { at: id("keep") });
    w.person_writes("happened");
    assert_eq!(
        rest(&w),
        Rest::Moving { at: id("keep") },
        "another block that runs it is new to it"
    );

    let mut w = keeping();
    for _ in 0..3 {
        leaves_the_waits(&mut w);
    }
    w.let_go("keep");
    assert_eq!(rest(&w), Rest::Moving { at: id("keep") });
    for _ in 0..2 {
        leaves_the_waits(&mut w);
    }
    assert_eq!(
        rest(&w),
        Rest::Moving { at: id("keep") },
        "two returns since the owner let the cell go on"
    );
    leaves_the_waits(&mut w);
    assert_eq!(rest(&w), Rest::Waiting { at: id("keep") });
}

// A point of a judge that the owner ruled on is no send back, and ends the judge's row: the cell's limit counts the
// points that ran it (decision every-way-round-has-a-limit; design document `data-and-context`, 39).
#[test]
fn a_point_the_owner_ruled_on_ends_the_judges_row_toward_the_limit() {
    let mut review = cell("review", &["code", "opinions", "rules"], &["verdict", "opinions"]);
    review.verdicts = BTreeMap::from([(
        "verdict".into(),
        decide::Verdict {
            fails: "no".to_string(),
            dialogue: "opinions".into(),
        },
    )]);
    let cells = vec![cell("implement", &["plan", "opinions"], &["code"]), review];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.person_writes("rules");
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
        w.run("implement", &[("code", Matters)]);
    }
    w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("implement") });
    // The owner rules that the work passes, and the review then writes a fourth point for a new rule: the ruling ended
    // the row, so the implementation runs for it.
    w.person_sets("verdict", "yes");
    w.person_writes("rules");
    w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Moving { at: id("implement") });
}

// A run of the sender that dealt with nothing is passed over in its row: the review's three sends are as many as the
// limit, though a run of it that dealt with nothing came between the first and the second (decision
// every-way-round-has-a-limit).
#[test]
fn a_run_of_the_sender_that_dealt_with_nothing_is_passed_over_in_the_row_toward_the_limit() {
    let cells = vec![
        cell("implement", &["plan", "opinions"], &["code"]),
        cell("review", &["code"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.start("review");
    w.finish_dealing("review", &[], &[]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("implement") });
}

// A run of the cell with a reason from before it, here a plan a person wrote, starts the count anew: the sends before
// it are not counted, and the cell is at its limit again only at a third send after it.
#[test]
fn a_run_with_a_reason_a_person_wrote_starts_the_count_toward_the_limit_anew() {
    let cells = vec![
        cell("implement", &["plan", "opinions"], &["code"]),
        cell("review", &["code"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        w.run("review", &[("opinions", Matters)]);
        w.run("implement", &[("code", Matters)]);
    }
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("implement") });
    // The plan written again: the implementation runs for it and for the third opinion, and its run has a reason from
    // before it. Two sends after that run are one short of the limit; the third is the limit.
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Moving { at: id("implement") });
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("implement") });
}

/// A work whose first cell waits for the items it depends on, which a source outside the work writes, then a cell that
/// works, a cell that goes over what it made, and the owner's merge. The items have merged and the first two cells
/// have run, so that the review is to run.
fn past_its_start() -> World {
    let (start, named) = waiting_for("may start", "dependencies", cell("start", &["go"], &[]));
    let cells = vec![
        start,
        cell("work", &["plan"], &["code"]),
        cell("review", &["code"], &["notes"]),
        support::gate(),
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_outside("dependencies", "dependencies");
    w.outside_sets("dependencies", "yes");
    w.person_writes("go");
    w.person_writes("plan");
    w.run("start", &[]);
    w.run("work", &[("code", Matters)]);
    w
}

#[test]
fn what_only_a_source_outside_the_work_makes_hold_of_a_cell_already_run_holds_back_the_cell_the_work_comes_to() {
    let mut w = past_its_start();
    assert_eq!(rest(&w), Rest::Moving { at: id("review") });
    w.outside_sets("dependencies", "no");
    assert_eq!(rest(&w), Rest::Waiting { at: id("review") });
    w.outside_sets("dependencies", "yes");
    assert_eq!(rest(&w), Rest::Moving { at: id("review") });
}

#[test]
fn what_a_source_outside_the_work_holds_back_makes_the_work_wait_though_the_call_owed_is_the_engines_own() {
    let mut w = past_its_start();
    w.start("review");
    w.calls("review", None);
    assert_eq!(rest(&w), Rest::Moving { at: id("review") });
    w.outside_sets("dependencies", "no");
    assert_eq!(rest(&w), Rest::Waiting { at: id("review") });
}

#[test]
fn a_work_not_yet_started_waits_at_its_first_cell_for_the_items_whatever_a_later_cell_has_new() {
    let (start, named) = waiting_for("may start", "dependencies", cell("start", &["go"], &[]));
    let cells = vec![start, cell("work", &["plan"], &["code"]), support::gate()];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_outside("dependencies", "dependencies");
    w.outside_sets("dependencies", "no");
    w.person_writes("plan");
    assert_eq!(rest(&w), Rest::Waiting { at: id("start") });
    w.person_writes("go");
    assert_eq!(rest(&w), Rest::Waiting { at: id("start") });
}

#[test]
fn a_first_cell_that_has_not_finished_a_run_holds_the_work_at_itself_for_the_items() {
    let (start, named) = waiting_for("may start", "dependencies", cell("start", &["go"], &[]));
    let cells = vec![start, cell("work", &["plan"], &["code"]), support::gate()];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_outside("dependencies", "dependencies");
    w.outside_sets("dependencies", "yes");
    w.person_writes("go");
    w.person_writes("plan");
    w.start("start");
    w.returns("start");
    w.outside_sets("dependencies", "no");
    assert_eq!(rest(&w), Rest::Waiting { at: id("start") });
}

// Reference for the two tests below: design decision `a-work-is-ended-only-when-no-round-of-it-is-under-way`, which
// the walk's own tests state too: the reading must say moving while a round of a stopped work is under way, and ended
// after.

#[test]
fn a_work_merged_outside_the_engine_with_a_round_under_way_is_moving_until_the_round_has_returned() {
    let mut w = World::with_gate(vec![cell("first", &["brief"], &["b0"])]);
    w.person_writes("brief");
    let run = w.start("first");
    w.merge_outside(559);
    w.abandon();
    assert_eq!(rest(&w), Rest::Moving { at: id("first") });
    assert!(matches!(w.decide(), Decision::Busy { .. }));
    w.stopped(run);
    assert_eq!(rest(&w), Rest::Ended);
    assert!(matches!(w.decide(), Decision::Ended(_)));
}

#[test]
fn a_cancelled_work_whose_run_has_a_later_round_under_way_is_moving_though_an_earlier_round_returned() {
    let mut w = World::with_gate(vec![cell("first", &["brief"], &["b0"])]);
    w.person_writes("brief");
    let run = w.start("first");
    let call = w.calls("first", None);
    w.done(call);
    w.go_on("first");
    w.cancel();
    w.abandon();
    assert_eq!(rest(&w), Rest::Moving { at: id("first") });
    assert!(matches!(w.decide(), Decision::Busy { .. }));
    w.stopped(run);
    assert_eq!(rest(&w), Rest::Ended);
}

/// A drafting cell, which writes a proposal and asks the owner `follow` about it; an act that runs where the owner
/// answered that question about the latest proposal with the first option, its condition; a cell that keeps by the
/// rules and by what happens, which a source outside the work writes; and a last cell, which only the closing of the
/// work runs, which no test writes, so that the work does not end once the cell before it has run. The drafting cell
/// ran once and asked, not waiting for the answer. Returns the question's version.
fn drafted() -> (World, decide::Seq) {
    let followed = Test {
        kind: TestKind::Answered,
        reads: vec!["proposal".into()],
        is: None,
        answer: Some(decide::Answer {
            question: "follow".to_string(),
            cell: id("draft"),
            questions: "draft_questions".into(),
            option: 1,
        }),
    };
    let mut adopt = cell("adopt", &["proposal"], &["rules"]);
    adopt.applies = vec![Condition::Test("followed".into())];
    let cells = vec![
        cell(
            "draft",
            &["change", "draft_questions"],
            &["proposal", "draft_questions"],
        ),
        adopt,
        cell("keep", &["rules", "events"], &[]),
        cell("end", &["closing"], &[]),
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([(TestName::from("followed"), followed)]));
    w.written_by_cells("proposal");
    w.answering("draft_questions");
    w.written_outside("events", "happened");
    w.written_outside("closing", "closing");
    w.person_writes("change");
    w.run("draft", &[("proposal", Matters)]);
    let version = w.questions("draft", "follow", false);
    (w, version)
}

// The reading works the test out from the records' questions and answers on its own, and the walk is asked only to
// agree.
#[test]
fn a_test_of_an_answer_as_a_condition_passes_its_cell_until_the_answer_with_its_option_and_holds_back_no_later_cell() {
    let (mut w, version) = drafted();
    // No answer: the act is passed, nothing is new to the cell after it, and the work rests at its last cell.
    assert_eq!(rest(&w), Rest::Waiting { at: id("end") });
    w.outside_writes("events");
    assert_eq!(rest(&w), Rest::Moving { at: id("keep") });
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "keep"));
    w.run("keep", &[]);
    // Another option: the same.
    w.answers("follow", version, 2);
    assert_eq!(rest(&w), Rest::Waiting { at: id("end") });
    // The option: the act runs.
    w.answers("follow", version, 1);
    assert_eq!(rest(&w), Rest::Moving { at: id("adopt") });
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "adopt"));
    // A new proposal the question was not asked about: the act is passed again.
    w.person_writes("change");
    w.run("draft", &[("proposal", Matters)]);
    assert_eq!(rest(&w), Rest::Waiting { at: id("end") });
}
