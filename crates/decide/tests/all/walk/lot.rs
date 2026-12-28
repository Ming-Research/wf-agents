//! The list of the works checked and merged together, a block a source outside the work writes whose new version stops
//! the engine's acts (`decide::Outsiders::stops_acts`): a check or a merge under way is stopped where a new list is new to
//! its cell or to a cell before it, and its cell runs again on the list; a check that left its lot and waits for a list
//! of its own wants the project's turn, which the list comes with, and holds none. And a message to a line of the work,
//! a block whose new version stops a lot's check alone (`decide::Outsiders::stops_lot_check`): a check with no verdict
//! yet is stopped by it, and nothing else is.

use std::num::NonZeroU32;

use decide::{LotCheck, LotChecked, LotOutcome, Test, TestKind, comes_to_turn, keeps_turn, keeps_wanting, waits_anew};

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

/// [`listed`], the plan reading the messages of other agents too, one a round, its exchanges held to three. A new
/// message stops a lot's check where `stopping` says so, as its block's file declares.
fn heard(stopping: bool) -> World {
    let mut w = listed();
    let mut cells = w.flow.cells().to_vec();
    cells[0].runs_on.push("messages".into());
    cells[0].told_at_most = [("messages".into(), NonZeroU32::new(1).expect("one"))].into();
    cells[0].limit = 3;
    w.install(cells);
    if stopping {
        w.stopping_lot_checks("messages", "conversation");
    } else {
        w.written_outside("messages", "conversation");
    }
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w
}

/// Keeps the run's share of the verdict on its lot, as the engine does as the check's round tells it.
fn judged(w: &mut World, run: RunId) {
    let at = w.tick();
    let check = LotCheck {
        run,
        works: vec![1, 2],
        commit: "0000".to_string(),
        judged: "1111".to_string(),
        outcome: LotOutcome::Failed { red: 1 },
        steps: 1,
    };
    w.records.push_lot_checks(LotChecked { at, check });
}

/// What the walk says of the check's round where the plan's messages stop it.
fn stopped_by_the_message() -> Abandoning {
    Abandoning::Stopped {
        cell: "plan".into(),
        block: "messages".into(),
    }
}

// A message to the line while the lot's check is under way and has no verdict: the work does not merge with this lot, so
// the round is stopped, though the work has been put on hold meanwhile or not. A verdict kept of another run protects
// none. Fails where the check goes on to its end, as the others of its lot then wait for it.
#[test]
fn a_lots_check_with_no_verdict_is_stopped_by_a_message_to_a_cell_before_it() {
    for held in [false, true] {
        let mut w = heard(true);
        w.holding_rounds("running", "running");
        w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
        let check = w.start("check");
        // Another run's verdict, kept while this one's round is under way.
        judged(&mut w, RunId(999));
        assert_eq!(w.decide(), busy("check", check));
        if held {
            w.outside_sets("running", "on_hold");
        }
        w.architect_says("messages");
        assert_eq!(
            w.decide(),
            abandon("check", check, stopped_by_the_message()),
            "held: {held}"
        );
        assert_eq!(w.abandon(), stopped_by_the_message());
        w.stopped(check);
        let then = w.decide();
        match held {
            true => assert!(matches!(then, Decision::Stopped { .. }), "{then:?}"),
            false => assert!(
                matches!(&then, Decision::Run { cell, .. } if cell.as_str() == "plan"),
                "{then:?}"
            ),
        }
    }
}

// A message past its exchange's limit begins no round until a person lets it, but still keeps the work from merging, so
// it stops the check as any does. Fails where the limit keeps the check going.
#[test]
fn a_message_at_its_exchanges_limit_still_stops_the_lots_check() {
    let mut w = heard(true);
    w.architect_says("messages");
    for _ in 0..2 {
        w.start("plan");
        w.architect_says("messages");
        w.finish_dealing("plan", &[], &[]);
        w.start("plan");
        w.finish_dealing("plan", &["messages"], &[]);
    }
    w.start("plan");
    w.finish_dealing("plan", &["messages"], &[]);
    let check = w.start("check");
    w.architect_says("messages");
    assert_eq!(w.abandon(), stopped_by_the_message());
    w.stopped(check);
    let waits = w.decide();
    assert!(
        matches!(
            &waits,
            Decision::Wait { on, .. } if matches!(on.as_slice(), [Waited::Exchange { runs: 3, .. }])
        ),
        "{waits:?}"
    );
}

// Once the run has its share of the verdict, the works before a failing one may be landing on it: the message waits for
// the round to end. Fails where the round is stopped, as the list then changes and they are checked again.
#[test]
fn a_message_after_the_runs_verdict_stops_nothing() {
    let mut w = heard(true);
    let check = w.start("check");
    judged(&mut w, check);
    w.architect_says("messages");
    assert_eq!(w.decide(), busy("check", check));
}

// No message stops a check where the block's file declares nothing, nor one the line has dealt with already, nor the
// merge's round, which is no lot's check. Fails where the engine stops a round by knowing what a message is, or by a
// message already read, or where every act is stopped.
#[test]
fn only_a_declared_new_message_stops_and_only_a_lots_check() {
    let mut w = heard(false);
    let check = w.start("check");
    w.architect_says("messages");
    assert_eq!(w.decide(), busy("check", check), "the block declares nothing");

    // A second cell that reads the line's messages and never ran: what the plan dealt with is not new to it.
    let mut w = heard(true);
    let mut cells = w.flow.cells().to_vec();
    let mut mend = cell("mend", &["messages"], &["mended"]);
    mend.told_at_most = cells[0].told_at_most.clone();
    cells.insert(1, mend);
    w.install(cells);
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.architect_says("messages");
    w.start("plan");
    w.finish_dealing("plan", &["messages"], &[]);
    let check = w.start("check");
    assert_eq!(w.decide(), busy("check", check), "the message was dealt with");

    let mut w = heard(true);
    w.run("check", &[("checked", Value("yes"))]);
    let merge = w.start("merge");
    w.architect_says("messages");
    assert_eq!(w.decide(), busy("merge", merge), "the merge is no lot's check");
}
