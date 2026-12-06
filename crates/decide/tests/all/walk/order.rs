//! The order of the cells, and how a work ends.

use super::*;

#[test]
fn the_cells_run_in_their_order_each_for_what_is_new_to_it_and_a_work_ends_when_the_merge_has_a_record() {
    let mut w = World::new(vec![
        cell("a", &["brief"], &["p"]),
        cell("b", &["p"], &["q"]),
        cell("merge", &["q"], &[]),
    ]);
    // Nothing has a version, so nothing runs a cell: the work is stalled at the merge, which only b writes what runs.
    assert_eq!(w.decide(), stalled("merge", &[], &[("b", Unrun::NothingNew)]));
    let brief = w.person_writes("brief");
    assert_eq!(
        w.decide(),
        runs("a", first(&["brief"]), &[("brief", Some(brief)), ("p", None)])
    );
    let p = w.run("a", &[("p", Matters)]);
    assert_eq!(w.decide(), runs("b", first(&["p"]), &[("p", Some(p)), ("q", None)]));
    let q = w.run("b", &[("q", Matters)]);
    assert_eq!(w.decide(), runs("merge", first(&["q"]), &[("q", Some(q))]));
    let merged = w.run("merge", &[]);
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
    // It merged where the merge finished, the last finish of all.
    assert_eq!(decide::ended_at(End::Merged, &w.records), Some(merged));
}

#[test]
fn a_work_in_which_nothing_new_runs_a_cell_is_stalled_at_its_last_cell_until_someone_writes_what_runs_one() {
    let mut w = World::new(vec![cell("a", &["brief"], &["p"]), cell("merge", &["p"], &[])]);
    w.person_writes("brief");
    // The cell deals with the brief and hands in nothing new: nothing runs the merge, and only a writes what runs it.
    w.run("a", &[]);
    assert_eq!(w.decide(), stalled("merge", &[], &[("a", Unrun::NothingNew)]));
    w.person_writes("brief");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "a"));
}

#[test]
fn a_merge_waits_for_its_precondition() {
    let mut w = World::with_gate(vec![]);
    // Nothing runs the merge yet, and its precondition holds the work there all the same.
    assert_eq!(w.decide(), wait("merge", vec![merge_word()]));
    let word = w.says("the merge may go", true);
    assert_eq!(
        w.decide(),
        runs(
            "merge",
            first(&["the merge may go"]),
            &[("the merge may go", Some(word))]
        )
    );
}

#[test]
fn a_cancelled_work_has_ended() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    // Before its cancel, a work holds no place where it ended either way.
    assert_eq!(decide::ended_at(End::Cancelled, &w.records), None);
    assert_eq!(decide::ended_at(End::Merged, &w.records), None);
    w.cancel();
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
    // It was cancelled where its cancel stands.
    assert_eq!(
        decide::ended_at(End::Cancelled, &w.records),
        w.records.cancels.last().copied()
    );
    assert!(decide::ended_at(End::Cancelled, &w.records).is_some());
}

#[test]
fn a_work_merged_outside_the_engine_has_ended_as_that_and_not_as_cancelled_or_merged() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    assert_eq!(decide::ended_at(End::MergedOutside, &w.records), None);
    w.merge_outside(559);
    assert_eq!(w.decide(), Decision::Ended(End::MergedOutside));
    // It ended where it was ended as merged outside, which the page says the time of.
    assert_eq!(
        decide::ended_at(End::MergedOutside, &w.records),
        w.records.merged_outside().map(|outside| outside.at)
    );
    assert!(decide::ended_at(End::MergedOutside, &w.records).is_some());
}

#[test]
fn a_work_merged_outside_the_engine_abandons_each_open_run_before_it_has_ended() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[]), cell("b", &["brief"], &[])]);
    w.person_writes("brief");
    let a = w.start("a");
    w.returns("a");
    w.merge_outside(559);
    assert_eq!(w.decide(), abandon("a", a, Abandoning::MergedOutside));
    w.abandon();
    assert_eq!(w.decide(), Decision::Ended(End::MergedOutside));
}

#[test]
fn a_work_with_no_run_that_is_merged_outside_the_engine_has_ended() {
    // A work added paused and never let on, as the owner's own session items are: it has no run and no pause lifted,
    // and ends all the same, with nothing of it to stop.
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.merge_outside(7);
    assert_eq!(w.decide(), Decision::Ended(End::MergedOutside));
}

#[test]
fn a_cancelled_work_abandons_its_run_at_rest_and_then_has_ended() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[]), cell("b", &["brief"], &[])]);
    w.person_writes("brief");
    let a = w.start("a");
    w.returns("a");
    w.cancel();
    assert_eq!(w.decide(), abandon("a", a, Abandoning::Cancelled));
    w.abandon();
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
}

#[test]
fn a_cancelled_work_abandons_even_a_run_with_a_round_under_way() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    let a = w.start("a");
    w.cancel();
    assert_eq!(w.decide(), abandon("a", a, Abandoning::Cancelled));
    // Its round is being stopped: the work has ended only once that round has.
    w.abandon();
    assert_eq!(w.decide(), busy("a", a));
    assert_eq!(decide::ended(&[decide::CellId::from("a")], &w.records), None);
    w.stopped(a);
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
}

#[test]
fn a_cancelled_work_abandons_each_open_run_in_turn_in_the_order_they_started() {
    let mut w = World::with_gate(vec![cell("a", &["x"], &[]), cell("b", &["y"], &[])]);
    w.person_writes("x");
    w.person_writes("y");
    w.run("a", &[]);
    let b = w.start("b");
    w.calls("b", Some(Who::Owner));
    w.person_writes("x");
    let a = w.start("a");
    w.cancel();
    assert_eq!(w.decide(), abandon("b", b, Abandoning::Cancelled));
    w.abandon();
    assert_eq!(w.decide(), abandon("a", a, Abandoning::Cancelled));
    w.abandon();
    // The second run's round is still being stopped.
    assert_eq!(w.decide(), busy("a", a));
    w.stopped(a);
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
}

#[test]
fn a_work_that_passed_and_is_then_cancelled_has_passed() {
    let mut w = World::new(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    w.run("a", &[]);
    w.cancel();
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
}

#[test]
fn an_ended_work_stays_ended_whatever_is_written_after() {
    let mut w = World::new(vec![cell("a", &["topic"], &["plan"]), cell("merge", &["plan"], &[])]);
    w.person_writes("topic");
    w.run("a", &[("plan", Matters)]);
    w.run("merge", &[]);
    w.person_writes("topic");
    w.person_writes("plan");
    w.pause();
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
}

// Reference for the three tests below: design decision `a-work-is-ended-only-when-no-round-of-it-is-under-way`, which
// says a work stopped from outside has ended only once no round of it is under way, whichever way it was stopped and
// however many rounds its run had.

#[test]
fn a_work_merged_outside_the_engine_with_a_round_under_way_has_ended_only_once_the_round_has() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    let a = w.start("a");
    w.merge_outside(559);
    assert_eq!(w.decide(), abandon("a", a, Abandoning::MergedOutside));
    w.abandon();
    assert_eq!(w.decide(), busy("a", a));
    assert_eq!(decide::ended(&[decide::CellId::from("a")], &w.records), None);
    w.stopped(a);
    assert_eq!(w.decide(), Decision::Ended(End::MergedOutside));
    assert_eq!(
        decide::ended(&[decide::CellId::from("a")], &w.records),
        Some(End::MergedOutside)
    );
}

#[test]
fn a_cancelled_work_whose_run_had_an_earlier_round_back_is_not_ended_while_its_later_round_is_under_way() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    let a = w.start("a");
    // The first round returned asking for a call, the call came back, and a second round began.
    let call = w.calls("a", None);
    w.done(call);
    w.go_on("a");
    w.cancel();
    assert_eq!(w.decide(), abandon("a", a, Abandoning::Cancelled));
    w.abandon();
    // One round came back and one did not: a count of returns against the run's rounds is what is under way.
    assert_eq!(w.decide(), busy("a", a));
    w.stopped(a);
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
}

#[test]
fn a_cancelled_work_stays_busy_for_the_round_of_one_run_though_another_run_has_none_under_way() {
    let mut w = World::with_gate(vec![cell("a", &["x"], &[]), cell("b", &["y"], &[])]);
    w.person_writes("x");
    w.person_writes("y");
    w.run("a", &[]);
    w.start("b");
    // `b` rests at a call of the owner's with no round under way; `a`'s second run has a round under way.
    w.calls("b", Some(Who::Owner));
    w.person_writes("x");
    let a = w.start("a");
    w.cancel();
    // The work has ended only when both runs are abandoned and the round of `a` is back.
    while !matches!(w.decide(), Decision::Busy { .. }) {
        assert!(matches!(w.decide(), Decision::Abandon { .. }), "{:?}", w.decide());
        w.abandon();
    }
    assert_eq!(w.decide(), busy("a", a));
    w.stopped(a);
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
}

// Reference: the doc of `decide::stopping`, and decision `a-work-is-ended-only-when-no-round-of-it-is-under-way`: a
// work is being stopped from the stop until its round is back, and neither before nor after, nor if never stopped.

#[test]
fn a_work_is_being_stopped_only_from_its_stop_until_its_round_is_back() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    let a = w.start("a");
    // Not stopped, though a round is under way.
    assert_eq!(decide::stopping(&w.records), None);
    w.cancel();
    assert_eq!(decide::stopping(&w.records), Some(End::Cancelled));
    w.abandon();
    assert_eq!(decide::stopping(&w.records), Some(End::Cancelled));
    w.stopped(a);
    // Back: it has ended, and is no longer being stopped.
    assert_eq!(decide::stopping(&w.records), None);
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
}

#[test]
fn a_work_merged_outside_is_being_stopped_as_that_while_its_round_is_under_way_and_a_stopped_work_with_none_is_not() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    let a = w.start("a");
    w.merge_outside(559);
    assert_eq!(decide::stopping(&w.records), Some(End::MergedOutside));
    w.abandon();
    w.stopped(a);
    assert_eq!(decide::stopping(&w.records), None);
    // A work cancelled with nothing under way was never being stopped.
    let mut v = World::with_gate(vec![cell("a", &["brief"], &[])]);
    v.person_writes("brief");
    v.cancel();
    assert_eq!(decide::stopping(&v.records), None);
}

// The engine's merge request landed on main while the merge's round was under way, and the round failed after it: the
// engine paused the work in the same step. The work has no merge to make, and its run is abandoned as a cancelled
// work's is, and then it has ended as merged. It ended at its run's abandon, after the failure's own pause, so that
// the pause is no failure to let go of what the work holds. Fails where the work is held at the cell whose round
// failed, until a person lets it on.
#[test]
fn a_work_whose_merge_landed_abandons_its_run_at_rest_and_has_ended_as_merged_whatever_failed_after() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    let a = w.start("a");
    let sent = w.merge_is_sent(616);
    let landed = w.merge_is_settled(sent, true);
    // The round is under way: it is the merge round, left to return and to finish its run.
    assert_ne!(w.decide(), Decision::Ended(End::Merged));
    assert!(!matches!(w.decide(), Decision::Abandon { .. }), "{:?}", w.decide());
    assert_eq!(decide::ended(&[decide::CellId::from("a")], &w.records), None);
    w.fails("a", "HTTP 422");
    assert_eq!(w.decide(), abandon("a", a, Abandoning::MergeLanded));
    assert_eq!(
        decide::ended(&[decide::CellId::from("a")], &w.records),
        None,
        "its run is still open"
    );
    w.abandon();
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
    let abandoned = w.records.abandoned.last().expect("the run is abandoned").at;
    let paused = w.records.pauses.last().expect("the failure paused the work").at;
    assert!(paused > landed && abandoned > paused);
    assert_eq!(decide::ended_at(End::Merged, &w.records), Some(abandoned));
}

// A merge request with no answer, or answered as not landed, ends nothing: the merge round that failed goes on as any
// other, and the work waits where it was. Fails where a request that may not have landed ends the work.
#[test]
fn a_work_whose_merge_request_has_no_answer_or_did_not_land_has_not_ended() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    w.start("a");
    let sent = w.merge_is_sent(616);
    w.fails("a", "GitHub did not answer");
    assert_eq!(decide::ended(&[decide::CellId::from("a")], &w.records), None);
    assert!(
        !matches!(w.decide(), Decision::Abandon { .. } | Decision::Ended(_)),
        "{:?}",
        w.decide()
    );
    w.merge_is_settled(sent, false);
    assert_eq!(decide::ended(&[decide::CellId::from("a")], &w.records), None);
    assert!(
        !matches!(w.decide(), Decision::Abandon { .. } | Decision::Ended(_)),
        "{:?}",
        w.decide()
    );
}

// The records as they stood before a place hold no landing at or after it, so that what was decided then is decided
// again from them. Fails where `before` drops the merge requests or keeps one it should not.
#[test]
fn the_records_before_a_place_hold_the_merge_requests_and_answers_before_it_alone() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    let sent = w.merge_is_sent(616);
    let landed = w.merge_is_settled(sent, true);
    let before = w.records.before(landed);
    assert_eq!((before.merge_sent.len(), before.merge_settled.len()), (1, 0));
    assert_eq!(before.merge_landed(), None);
    let after = w.records.before(Seq(landed.0 + 1));
    assert_eq!(after.merge_landed(), Some(landed));
    assert!(after.next_place() > landed, "the answer takes a place of its own");
}

// A work whose merge landed and whose merge run finished ended where the run finished, as any merged work does: the
// landing does not move it.
#[test]
fn a_work_whose_merge_landed_and_whose_run_finished_ended_at_that_finish() {
    let mut w = World::new(vec![cell("merge", &["brief"], &[])]);
    w.person_writes("brief");
    w.start("merge");
    let sent = w.merge_is_sent(616);
    w.merge_is_settled(sent, true);
    let finished = w.finish("merge", &[]);
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
    assert_eq!(decide::ended_at(End::Merged, &w.records), Some(finished));
}
