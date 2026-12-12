//! The list of the works checked and merged together, a block a source outside the work writes whose new version stops
//! the engine's acts (`decide::Outsiders::stops_acts`): a check or a merge under way is stopped where a new list is new to
//! its cell or to a cell before it, and its cell runs again on the list; a check that left its lot and waits for a list
//! of its own wants the project's turn, which the list comes with, and holds none.

use decide::{Test, TestKind, comes_to_turn, keeps_turn, keeps_wanting, waits_anew};

use super::*;

/// The plan, then the check, an act of the engine's that takes the turn and watches the list, and the merge, an act that
/// takes the turn and runs once the check said yes. The list is written by its source, and stops the acts; main is
/// written by its own, which stops none.
fn listed() -> World {
    let mut check = cell("check", &["plan", "lot", "main"], &["checked"]);
    (check.slot, check.turn, check.agent) = (false, true, false);
    let mut merge = requiring("checked", cell("merge", &["checked"], &["merged"]));
    (merge.slot, merge.turn, merge.agent) = (false, true, false);
    let named = Test {
        kind: TestKind::All,
        reads: vec!["checked".into()],
        is: Some("yes".to_string()),
        answer: None,
    };
    let cells = vec![cell("plan", &["request"], &["plan"]), check, merge];
    let mut w = World::with_tests(cells, BTreeMap::from([("checked".into(), named)]));
    w.written_by_cells("checked");
    w.person_writes("request");
    w.listing("lot", "lot");
    w.written_outside("main", "main");
    w.run("plan", &[("plan", Matters)]);
    w.outside_writes("main");
    w.outside_writes("lot");
    w
}

// A new list while the check is under way is new to the check's own cell: the round is stopped, and the check runs again
// on the new list. A new main while it is under way stops nothing, main stopping no act. Fails where the round under way
// goes on with the list before, or where a block that stops no act stops it.
#[test]
fn a_check_under_way_is_stopped_by_a_new_list_and_runs_again_on_it() {
    let mut w = listed();
    let check = w.start("check");
    w.outside_writes("main");
    assert_eq!(w.decide(), busy("check", check), "main stops no act");
    w.outside_writes("lot");
    let stopped = Abandoning::Stopped {
        cell: "check".into(),
        block: "lot".into(),
    };
    assert_eq!(w.decide(), abandon("check", check, stopped.clone()));
    assert_eq!(w.abandon(), stopped);
    w.stopped(check);
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "check"));
}

// A new list while the merge is under way is new to the check before it: the merge's round is stopped, and the check
// runs again on it before any merge. Fails where the merge goes on landing the commit the check passed on the list
// before.
#[test]
fn a_merge_under_way_is_stopped_by_a_new_list_and_the_check_runs_again() {
    let mut w = listed();
    w.run("check", &[("checked", Value("yes"))]);
    let merge = w.start("merge");
    assert_eq!(w.decide(), busy("merge", merge));
    w.outside_writes("lot");
    let stopped = Abandoning::Stopped {
        cell: "check".into(),
        block: "lot".into(),
    };
    assert_eq!(w.decide(), abandon("merge", merge, stopped.clone()));
    assert_eq!(w.abandon(), stopped);
    w.stopped(merge);
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "check"));
}

// An agent's round is not stopped by a new list: it is told to hand in what it has where the owner turns to a cell before
// it, and a list is no owner's turning. Fails where the list stops a round of an agent's cell.
#[test]
fn an_agents_round_is_not_stopped_by_a_new_list() {
    let mut check = cell("check", &["plan", "lot"], &["checked"]);
    check.turn = true;
    let mut w = World::new(vec![cell("plan", &["request"], &["plan"]), check]);
    w.person_writes("request");
    w.listing("lot", "lot");
    w.run("plan", &[("plan", Matters)]);
    w.outside_writes("lot");
    let check = w.start("check");
    w.outside_writes("lot");
    assert_eq!(w.decide(), busy("check", check));
}

// A check that left its lot, as one whose work does not merge onto the works before it, says that what it wrote waits for
// a new list: the work waits at the cells of the turn for that list alone, so it wants the turn and holds none, and the
// next list runs the check again though main has not moved. A check that waits for main instead neither holds nor wants
// the turn. Fails where the work waiting for a list is taken to hold the turn, which would keep the lot it left from
// changing, or not to want it, which would leave it out of every later lot.
#[test]
fn a_check_waiting_for_a_new_list_wants_the_turn_and_holds_none_and_the_list_runs_it_again() {
    let mut w = listed();
    w.run_waiting_for("check", &[("checked", Value("no"))], "lot");
    assert!(!keeps_turn(&w.flow, &w.records), "it holds no turn");
    assert!(comes_to_turn(&w.flow, &w.records), "it wants the turn");
    assert!(keeps_wanting(&w.flow, &w.records), "a wait for it goes on");
    w.outside_writes("lot");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "check"));

    let mut w = listed();
    w.run_waiting_for("check", &[("checked", Value("no"))], "main");
    assert!(!keeps_turn(&w.flow, &w.records));
    assert!(
        !comes_to_turn(&w.flow, &w.records),
        "a check held for main waits for main"
    );
    assert!(!keeps_wanting(&w.flow, &w.records));
}

// A check that waits for a new list still waits for it where main moved: main runs the check again, as it is new to its
// cell, but the work holds no turn and wants it as one waiting for a list of its own, so that it is listed with no work
// of the lot it left; the list, written with main new as well, runs the check for both. Fails where main moving makes
// the work hold the turn, which would put it back into the lot it left, or where the list does not run the check.
#[test]
fn a_check_waiting_for_a_list_still_waits_for_it_where_main_moved_and_runs_on_both_once_the_list_comes() {
    let mut w = listed();
    w.run_waiting_for("check", &[("checked", Value("no"))], "lot");
    w.outside_writes("main");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "check"));
    assert!(!keeps_turn(&w.flow, &w.records), "it holds no turn");
    assert!(comes_to_turn(&w.flow, &w.records), "it wants the turn");
    assert!(waits_anew(&w.flow, &w.records), "it waits for a list of its own");
    w.outside_writes("lot");
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("the list runs the check: {:?}", w.decide());
    };
    assert_eq!(cell.as_str(), "check");
    let changed =
        |name: &str| (because.iter()).any(|c| matches!(c, Cause::Changed { block, .. } if block.as_str() == name));
    assert!(changed("lot") && changed("main"), "{because:?}");
    assert!(!waits_anew(&w.flow, &w.records), "its list came");
}
