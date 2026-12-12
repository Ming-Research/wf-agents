//! The turn of a project to check and merge (`decide::Room::turn`): where it is not the work's turn, a cell that takes it
//! waits for it before it runs and a run at rest of such a cell has no round; and the walk stands where a hold of the
//! turn goes on, and comes to a cell that takes it, as the work's flow and records say, with nothing kept beside them
//! (`keeps_turn`, `comes_to_turn`), and where a wait for it goes on (`keeps_wanting`). Whether a work holds the turn, its
//! walk having kept it at every moment since its round began, is the driver's to work out over the work's moments.

use std::num::NonZeroU32;

use decide::run::Hold;
use decide::{Gathers, Room, Test, TestKind, TurnWait, comes_to_turn, decide_in, hold_in, keeps_turn, keeps_wanting};

use super::*;

/// What keeps the work from the turn: work 2 has it, and this work has wanted it since 700.
const THEIRS: TurnWait = TurnWait { holder: 2, since: 700 };

/// Another work of the project holds the turn, a slot free.
const NOT_OURS: Room = Room {
    slot: true,
    turn: Some(THEIRS),
    check: None,
};

/// A plan that a request runs, a check of it that takes the turn and runs again where main moved, and the merge that
/// takes it too, which is the last cell: the work ends where it finishes.
pub(super) fn checking() -> World {
    let mut check = cell("check", &["plan", "main"], &["verdict"]);
    check.turn = true;
    let mut land = cell("land", &["verdict"], &["landed"]);
    land.turn = true;
    let mut w = World::new(vec![cell("plan", &["request"], &["plan"]), check, land]);
    w.person_writes("main");
    w.person_writes("request");
    w
}

/// The work with its plan made, its check to begin.
fn planned() -> World {
    let mut w = checking();
    w.run("plan", &[("plan", Matters)]);
    w
}

/// Whether the walk stands where a hold of the turn goes on, and whether it comes to a cell that takes the turn.
fn stands(w: &World) -> (bool, bool) {
    (keeps_turn(&w.flow, &w.records), comes_to_turn(&w.flow, &w.records))
}

#[test]
fn where_it_is_not_the_works_turn_a_cell_that_takes_it_waits_and_one_that_takes_none_runs() {
    let mut w = checking();
    assert!(matches!(
        decide_in(&w.flow, &w.records, NOT_OURS),
        Decision::Run { cell, .. } if cell.as_str() == "plan"
    ));
    w.run("plan", &[("plan", Matters)]);
    assert_eq!(
        decide_in(&w.flow, &w.records, NOT_OURS),
        Decision::Wait {
            at: "check".into(),
            on: vec![Waited::Turn(THEIRS)],
        }
    );
    assert!(matches!(
        decide_in(&w.flow, &w.records, Room::FREE),
        Decision::Run { cell, .. } if cell.as_str() == "check"
    ));
    assert_eq!(decide_in(&w.flow, &w.records, Room::FREE), w.decide());
}

#[test]
fn the_pause_comes_before_the_turn_and_the_turn_before_the_slot() {
    let w = planned();
    let neither = Room {
        slot: false,
        turn: Some(THEIRS),
        check: None,
    };
    assert_eq!(
        decide_in(&w.flow, &w.records, neither),
        Decision::Wait {
            at: "check".into(),
            on: vec![Waited::Turn(THEIRS)],
        }
    );
    let mut paused = planned();
    paused.pause();
    assert!(matches!(
        decide_in(&paused.flow, &paused.records, neither),
        Decision::Paused { cell } if cell.as_str() == "check"
    ));
}

#[test]
fn a_run_at_rest_of_a_cell_that_takes_the_turn_goes_on_but_has_no_round_while_it_is_not_the_works_turn() {
    let mut w = planned();
    let check = w.start("check");
    w.returns("check");
    assert_eq!(hold_in(&w.flow, &w.records, check, Room::FREE), Hold::Nothing);
    assert_eq!(hold_in(&w.flow, &w.records, check, NOT_OURS), Hold::Rounds);
    // The walk says to go on whatever the room: what the run does next is the engine's to hold back.
    assert_eq!(decide_in(&w.flow, &w.records, NOT_OURS), go_on("check", check));
    // A cell that takes no turn is not held by it.
    let mut w = checking();
    let plan = w.start("plan");
    w.returns("plan");
    assert_eq!(hold_in(&w.flow, &w.records, plan, NOT_OURS), Hold::Nothing);
}

#[test]
fn a_work_keeps_the_turn_from_its_round_of_a_cell_that_takes_it_and_comes_to_the_cell_before() {
    let mut w = checking();
    assert_eq!(stands(&w), (false, false), "its plan is next, which takes no turn");
    w.start("plan");
    assert_eq!(stands(&w), (false, false));
    w.finish("plan", &[("plan", Matters)]);
    assert_eq!(stands(&w), (false, true), "its check is next");
    w.start("check");
    assert_eq!(stands(&w), (true, false), "its round is under way");
}

#[test]
fn a_check_that_passed_keeps_the_turn_for_its_merge_until_the_merge_has_ended() {
    let mut w = planned();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&w), (true, true), "the merge is next, in the same hold");
    w.start("land");
    assert_eq!(stands(&w), (true, false));
    w.finish("land", &[("landed", Matters)]);
    assert!(matches!(w.decide(), Decision::Ended(_)));
    assert_eq!(stands(&w), (false, false), "it has ended");
}

/// `checking()`, its merge gathering what the check wrote: twenty versions, or the engine's finding of the time.
fn gathering_merge() -> World {
    let mut check = cell("check", &["plan", "main"], &["verdict"]);
    check.turn = true;
    let mut land = cell("land", &["verdict"], &["landed"]);
    land.turn = true;
    land.gathers = Some(Gathers {
        blocks: vec!["verdict".into()],
        versions: NonZeroU32::new(20).expect("twenty"),
    });
    let mut w = World::new(vec![cell("plan", &["request"], &["plan"]), check, land]);
    w.person_writes("main");
    w.person_writes("request");
    w
}

// A work that holds the turn through a check that passed lets it go once its walk waits to gather at the merge, which
// takes the turn, and a hold let go is not taken back: another work's merge would move main before this one's, and
// its check would be done again. The same walk, the merge waiting to run, keeps the turn. Fails where a wait to gather
// at a cell that takes the turn keeps the hold, which is why a cell that takes the turn does not gather.
#[test]
fn a_work_that_waits_to_gather_at_a_cell_that_takes_the_turn_lets_the_turn_go() {
    let mut w = gathering_merge();
    w.run("plan", &[("plan", Matters)]);
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    assert!(
        matches!(
            w.decide(),
            Decision::Wait { at, on } if at.as_str() == "land" && matches!(on.as_slice(), [Waited::Gathering { .. }])
        ),
        "{:?}",
        w.decide()
    );
    assert_eq!(
        stands(&w),
        (false, false),
        "the walk waits to gather, so the hold is let go"
    );
    let mut held = planned();
    held.start("check");
    held.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&held), (true, true), "the merge to run is in the same hold");
}

#[test]
fn a_check_again_after_main_moved_and_a_round_tried_again_are_one_hold_with_the_check_before() {
    let mut w = planned();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    w.person_writes("main");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "check"));
    assert_eq!(
        stands(&w),
        (true, true),
        "the check is to run again, and the work still keeps the turn"
    );
    w.start("check");
    w.returns("check");
    assert_eq!(stands(&w), (true, true), "a run at rest goes on");
}

// A round that failed in passing is tried again after a wait the engine makes as a call of the run: the walk stays at
// the cell through that wait, and the work keeps the turn. Fails where the wait lets go of the turn, so that another
// work begins its check meanwhile, and this one takes the turn back as its wait ends.
#[test]
fn a_round_that_failed_in_passing_keeps_the_turn_while_the_engine_waits_to_try_it_again() {
    let mut w = planned();
    w.start("check");
    let wait = w.calls("check", None);
    assert!(matches!(w.decide(), Decision::Wait { at, .. } if at.as_str() == "check"));
    assert_eq!(
        stands(&w),
        (true, false),
        "the engine waits before it tries the round again"
    );
    w.done(wait);
    assert_eq!(stands(&w), (true, true), "the round is to be tried again");
    w.go_on("check");
    assert_eq!(stands(&w), (true, false), "the round tried again is under way");
}

// The owner's word at a limit is no wait of the engine's: the work lets go of the turn while it waits for it, as for an
// answer.
#[test]
fn a_run_that_waits_for_the_owners_word_at_a_limit_lets_go_of_the_turn() {
    let mut w = planned();
    w.start("check");
    w.calls("check", Some(Who::Owner));
    assert!(matches!(w.decide(), Decision::Wait { at, .. } if at.as_str() == "check"));
    assert_eq!(stands(&w), (false, false));
}

#[test]
fn a_work_lets_go_of_the_turn_as_its_walk_stands_anywhere_else() {
    let mut w = planned();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&w), (true, true));
    // Sent back: the request changed, and its plan is to be made again.
    w.person_writes("request");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "plan"));
    assert_eq!(stands(&w), (false, false));
}

#[test]
fn a_work_that_waits_for_an_answer_at_its_check_neither_keeps_the_turn_nor_comes_to_it() {
    let mut w = planned();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&w), (true, true));
    w.questions("check", "which", true);
    assert!(matches!(w.decide(), Decision::Wait { .. }), "{:?}", w.decide());
    assert_eq!(stands(&w), (false, false));
}

#[test]
fn a_cancelled_work_neither_keeps_the_turn_nor_comes_to_it() {
    let mut w = planned();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&w), (true, true));
    w.cancel();
    assert_eq!(stands(&w), (false, false));
}

#[test]
fn a_work_paused_while_its_round_is_under_way_keeps_the_turn_until_the_round_ends() {
    let mut w = planned();
    w.start("check");
    w.pause();
    assert_eq!(stands(&w), (true, false), "the round under way runs to its end");
    w.returns("check");
    assert!(!stands(&w).0, "its own pause held it as the round ended");
    assert!(stands(&w).1, "and it comes to the check, which its pause holds back");
}

#[test]
fn a_pause_set_and_lifted_while_the_round_ran_does_not_let_go_of_the_turn() {
    let mut w = planned();
    w.start("check");
    w.pause();
    w.resume();
    w.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&w), (true, true));
}

#[test]
fn a_pause_after_the_round_ended_lets_go_and_lifting_it_does_not_take_the_turn_back() {
    let mut w = planned();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&w), (true, true));
    w.pause();
    assert_eq!(stands(&w), (false, true), "its merge is next, held by its own pause");
    w.resume();
    assert_eq!(
        stands(&w),
        (false, true),
        "it comes to the merge, and keeps no turn until its next round of such a cell begins"
    );
    w.start("land");
    assert_eq!(stands(&w), (true, false));
}

// A pause written in a batch (Pause all, or the engine's at start) holds no other work up, so it does not let go of the
// turn, whether it was set after the round ended or held the work as the round ended. Fails where `keeps_turn` reads
// the pauses of a batch as the work's own.
#[test]
fn a_pause_written_in_a_batch_does_not_let_go_of_the_turn_and_one_of_the_work_alone_does() {
    let mut w = planned();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&w), (true, true));
    w.pause_in_batch(1);
    assert_eq!(
        stands(&w),
        (true, true),
        "its merge is next, held by the batch, and the turn stays"
    );
    w.resume();
    assert_eq!(stands(&w), (true, true), "let on again, it merges in the same hold");
    w.pause();
    assert_eq!(stands(&w), (false, true), "a pause of its own lets go");

    // The round ends while the work stands paused in a batch.
    let mut w = planned();
    w.start("check");
    w.pause_in_batch(1);
    assert_eq!(stands(&w), (true, false), "the round under way runs to its end");
    w.returns("check");
    assert!(
        stands(&w).0,
        "the batch held it as the round ended, and it keeps the turn"
    );
    // The same with a pause of the work alone lets go (a_work_paused_while_its_round_is_under_way_...).
    let mut w = planned();
    w.start("check");
    w.pause();
    w.returns("check");
    assert!(!stands(&w).0);
}

#[test]
fn a_round_that_failed_and_paused_the_work_lets_go_of_the_turn_and_comes_to_it_again() {
    let mut w = planned();
    w.start("check");
    w.fails("check", "the agents' program could not run");
    assert_eq!(stands(&w), (false, true));
    w.resume();
    assert_eq!(stands(&w), (false, true));
    w.go_on("check");
    assert_eq!(stands(&w), (true, false), "the round tried again is under way");
}

/// The plan, then an act of the engine's own that looks at whether the work merges as main or the plan moves (it takes
/// no slot, takes no turn and runs before the check), the check that takes the turn, and the merge that takes it too.
/// The plan and the look are done, the check to begin.
fn looked() -> World {
    looked_as(false)
}

/// [`looked`], with the look carried out by an agent where `agent` says so, still taking no slot.
fn looked_as(agent: bool) -> World {
    let mut look = cell("look", &["plan", "main"], &["found"]);
    look.slot = false;
    look.agent = agent;
    let mut check = cell("check", &["plan"], &["verdict"]);
    check.turn = true;
    let mut land = cell("land", &["verdict"], &["landed"]);
    land.turn = true;
    let mut w = World::new(vec![cell("plan", &["request", "found"], &["plan"]), look, check, land]);
    w.person_writes("main");
    w.person_writes("request");
    w.run("plan", &[("plan", Matters)]);
    w.run("look", &[]);
    w
}

/// The check has passed and main has moved since the look: the look is to run before the merge.
fn passed_and_main_moved() -> World {
    let mut w = looked();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    w.person_writes("main");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "look"));
    w
}

// Main moves while a check runs, and the look, which comes before the check in the flow, has to run again before the
// merge. Fails where the hold ends as the walk stands at the look: the next work then takes the turn, and the check
// that passed is done again.
#[test]
fn a_check_that_passed_keeps_the_turn_through_an_act_of_the_engines_own_that_runs_before_its_merge() {
    let mut w = passed_and_main_moved();
    assert_eq!(
        stands(&w),
        (true, false),
        "the look is next, in the same hold, and wants no turn"
    );
    w.start("look");
    assert_eq!(stands(&w), (true, false), "its round is under way");
    w.finish("look", &[]);
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "land"));
    assert_eq!(stands(&w), (true, true), "the merge is next, in the same hold");
    w.start("land");
    assert_eq!(stands(&w), (true, false));
}

// An agent's cell that takes no slot is no act of the engine's own: the walk going back to it after a check that passed
// lets go of the turn, as it does at any agent's cell. Fails where taking no slot is read as being such an act.
#[test]
fn an_agents_cell_that_takes_no_slot_is_no_act_that_keeps_the_turn() {
    let mut w = looked_as(true);
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    w.person_writes("main");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "look"));
    assert_eq!(stands(&w), (false, false));
}

#[test]
fn an_act_that_waits_for_the_engine_to_try_it_again_keeps_the_turn() {
    let mut w = passed_and_main_moved();
    w.start("look");
    let wait = w.calls("look", None);
    assert!(matches!(w.decide(), Decision::Wait { at, .. } if at.as_str() == "look"));
    assert_eq!(stands(&w), (true, false));
    w.done(wait);
    assert_eq!(stands(&w), (true, false), "the round is to be tried again");
}

// What the look finds sends the work back to the plan, which a slot's agent makes: that is the work that cannot merge,
// and it lets go of the turn.
#[test]
fn a_work_that_the_act_finds_not_mergeable_lets_go_of_the_turn() {
    let mut w = passed_and_main_moved();
    w.start("look");
    w.finish("look", &[("found", Matters)]);
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "plan"));
    assert_eq!(stands(&w), (false, false));
}

// A stop of the engine, or a restart, leaves the work at the act with no round begun, and the pause of the engine at
// start is written in a batch: the turn stays with the work, as it does at the check or the merge. A pause of the work
// alone lets go, as it does there.
#[test]
fn a_batch_pause_while_the_work_stands_at_the_act_keeps_the_turn_and_a_pause_of_its_own_lets_go() {
    let mut w = passed_and_main_moved();
    w.pause_in_batch(1);
    assert_eq!(
        stands(&w),
        (true, false),
        "the engine's pause at start holds it at the look"
    );
    w.resume();
    assert_eq!(stands(&w), (true, false));
    w.pause();
    assert_eq!(stands(&w), (false, false), "a pause of its own lets go");
}

// A work that lets go of the turn and later comes to the act takes no turn back from it: only a round of a cell that
// takes the turn begins a hold, which the driver sees.
#[test]
fn an_act_of_the_engines_own_is_no_cell_a_work_comes_to_for_the_turn() {
    let mut w = looked();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    w.person_writes("request");
    w.run("plan", &[("plan", Matters)]);
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "look"));
    assert!(!comes_to_turn(&w.flow, &w.records), "an act takes no turn");
}

#[test]
fn a_cell_the_flow_no_longer_has_takes_no_turn() {
    let mut w = planned();
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    assert_eq!(stands(&w), (true, true));
    // The flow installed since has no check: the work that ran it holds nothing of it.
    let mut land = cell("land", &["verdict"], &["landed"]);
    land.turn = true;
    w.install(vec![cell("plan", &["request"], &["plan"]), land]);
    assert!(!stands(&w).0);
}

/// What a work held back for the items it depends on waits for.
fn held_on() -> Vec<Waited> {
    vec![Waited::Precondition {
        on: "items merged".into(),
        by: vec![Maker::Outside {
            source: "dependencies".to_string(),
        }],
    }]
}

#[test]
fn a_work_held_back_for_items_comes_to_no_turn_begins_no_check_and_lets_go_of_the_turn_between_rounds() {
    // The plan waits for the items the work depends on, which the outside says have merged; the check after it takes
    // the turn.
    let merged = Test {
        kind: TestKind::All,
        reads: vec!["dependencies".into()],
        is: Some("yes".to_string()),
        answer: None,
    };
    let mut plan = cell("plan", &["request"], &["plan"]);
    plan.requires = vec!["items merged".into()];
    let mut check = cell("check", &["plan", "main"], &["verdict"]);
    check.turn = true;
    let mut land = cell("land", &["verdict"], &["landed"]);
    land.turn = true;
    let mut w = World::with_tests(
        vec![plan, check, land],
        BTreeMap::from([("items merged".into(), merged)]),
    );
    w.written_outside("dependencies", "dependencies");
    w.outside_sets("dependencies", "yes");
    w.person_writes("main");
    w.person_writes("request");
    w.run("plan", &[("plan", Matters)]);
    assert_eq!(
        stands(&w),
        (false, true),
        "the items have merged, and the check is next"
    );
    // An item it comes to depend on has not merged: it waits where it stands, at the check, begins no round of it in
    // any room, and comes to no turn.
    let held = Decision::Wait {
        at: "check".into(),
        on: held_on(),
    };
    w.outside_sets("dependencies", "no");
    assert_eq!(w.decide(), held);
    assert_eq!(decide_in(&w.flow, &w.records, NOT_OURS), held);
    assert_eq!(stands(&w), (false, false));
    w.outside_sets("dependencies", "yes");
    assert_eq!(stands(&w), (false, true));
    // Its check's round under way holds the turn whatever the items say, and ends as it would; the run at rest after it
    // has no next round while the work waits for the items, and the work holds the turn no more.
    let check = w.start("check");
    w.outside_sets("dependencies", "no");
    assert_eq!(
        stands(&w),
        (true, false),
        "the round under way holds the turn until it ends"
    );
    w.returns("check");
    assert_eq!(
        w.decide(),
        Decision::Wait {
            at: "check".into(),
            on: held_on()
        }
    );
    assert_eq!(
        stands(&w),
        (false, false),
        "a run at rest that waits for the items keeps no turn"
    );
    assert!(matches!(hold_in(&w.flow, &w.records, check, Room::FREE), Hold::Nothing));
    // The items merge: the run goes on. Its walk stands where a hold would go on and comes to the check, but the work
    // let go of the turn while it waited, and wants it again until its next round begins.
    w.outside_sets("dependencies", "yes");
    assert_eq!(w.decide(), go_on("check", check));
    assert_eq!(stands(&w), (true, true));
}

/// A plan that a request runs, an act of the engine's own that looks at whether the work merges as the plan or main moves
/// (no agent carries it out, and it takes no slot and no turn), a review by an agent, the check that takes the turn and
/// runs again where main moved, and the merge. The work waits for the turn at its check, its latest round the review's,
/// an agent cell.
fn waiting() -> World {
    let mut look = cell("look", &["plan", "main"], &["found"]);
    look.slot = false;
    look.agent = false;
    let mut check = cell("check", &["opinion", "main"], &["verdict"]);
    check.turn = true;
    let mut land = cell("land", &["verdict"], &["landed"]);
    land.turn = true;
    let mut w = World::new(vec![
        cell("plan", &["request"], &["plan"]),
        look,
        cell("review", &["plan"], &["opinion"]),
        check,
        land,
    ]);
    w.person_writes("main");
    w.person_writes("request");
    w.run("plan", &[("plan", Matters)]);
    w.run("look", &[]);
    w.run("review", &[("opinion", Matters)]);
    w
}

/// The work that waits at its check, and main has moved: its look is next.
fn waiting_and_main_moved() -> World {
    let mut w = waiting();
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "check"));
    w.person_writes("main");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "look"));
    w
}

/// Whether the work that waits for the turn still wants it, and whether it comes to a cell that takes it.
fn wanting(w: &World) -> (bool, bool) {
    (keeps_wanting(&w.flow, &w.records), comes_to_turn(&w.flow, &w.records))
}

// A work that waits for the turn at its check and whose look at whether it merges runs again as main moves gives up no
// wait: its walk stands at the act of the engine's own from the moment main's new version is written, though the latest
// round it had is the agent's review, and until the look ends and the check is next again. Fails where the wait is read
// only from a walk at a cell that takes the turn, or only after a round of the act began.
#[test]
fn a_work_that_waits_for_the_turn_still_wants_it_while_the_engine_looks_again_at_whether_it_merges() {
    let mut w = waiting();
    assert_eq!(wanting(&w), (true, true), "the check is next, which it waits for");
    w.person_writes("main");
    assert_eq!(
        wanting(&w),
        (true, false),
        "main moved and the look is next, with no round of it begun"
    );
    w.start("look");
    assert_eq!(wanting(&w), (true, false), "the round of the look is under way");
    w.finish("look", &[]);
    assert_eq!(wanting(&w), (true, true), "the check is next again");
}

#[test]
fn an_act_that_waits_for_the_engine_to_try_it_again_or_for_the_works_own_pause_breaks_no_wait() {
    let mut w = waiting_and_main_moved();
    w.start("look");
    let wait = w.calls("look", None);
    assert!(matches!(w.decide(), Decision::Wait { at, .. } if at.as_str() == "look"));
    assert_eq!(wanting(&w), (true, false));
    w.done(wait);
    assert_eq!(wanting(&w), (true, false), "the round is to be tried again");
    let mut w = waiting_and_main_moved();
    w.pause();
    assert!(matches!(w.decide(), Decision::Paused { cell } if cell.as_str() == "look"));
    assert_eq!(
        wanting(&w),
        (true, false),
        "its own pause passes it over and breaks no wait"
    );
}

// Where the walk stands anywhere else the work has given up the wait, and the look that is next gives it back none: it
// comes to want the turn again from the time it comes to the check.
#[test]
fn a_work_whose_walk_leaves_the_turn_and_the_acts_of_the_engines_own_gives_up_the_wait() {
    // Sent back: the request changed, and its plan, which an agent makes, is next.
    let mut w = waiting();
    w.person_writes("request");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "plan"));
    assert_eq!(wanting(&w), (false, false));
    // It waits for an answer at its review.
    let mut w = waiting();
    w.questions("review", "which", true);
    assert!(matches!(w.decide(), Decision::Wait { .. }));
    assert_eq!(wanting(&w), (false, false));
    // A round of an agent's cell under way.
    let mut w = waiting();
    w.person_writes("request");
    w.start("plan");
    assert_eq!(wanting(&w), (false, false));
    // Cancelled, as the look's round is under way or not begun.
    let mut w = waiting_and_main_moved();
    w.cancel();
    assert_eq!(wanting(&w), (false, false));
    let mut w = waiting_and_main_moved();
    w.start("look");
    w.cancel();
    assert_eq!(
        wanting(&w),
        (false, false),
        "a round under way of an act does not make a stopped work want it"
    );
}

#[test]
fn a_work_that_has_ended_wants_no_turn() {
    let mut w = waiting();
    w.run("check", &[("verdict", Matters)]);
    w.run("land", &[("landed", Matters)]);
    assert!(matches!(w.decide(), Decision::Ended(_)));
    assert_eq!(wanting(&w), (false, false));
}
