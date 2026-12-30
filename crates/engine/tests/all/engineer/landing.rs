//! The look at whether the commit the check passed lands, between the check and the merge, as the repository's
//! engineer's flow defines it (`flow/engineer`): where it says the commit cannot land, the work goes back to the check,
//! which makes it again on main's head, with no round of the merge tried again and the project's turn kept; where the
//! check passes again, the merge follows, with no wait for main to move. The reference is the design tree's decision
//! `a-commit-that-cannot-land-is-made-again-by-the-check`.

use decide::run::Unmet;
use decide::{BlockId, Decision, End, Outsider, RunId, TurnWait};

use super::asking::{answers, choice};
use super::merging::sent_back;
use super::single::{W, wrote};

fn prepared() -> W {
    let mut w = W::planned();
    w.room.turn = Some(TurnWait { holder: 9, since: 0 });
    w.hands_in(
        "I1",
        &[
            ("code", None),
            ("title", None),
            ("evidence", None),
            ("work_result", Some("no_change")),
        ],
        Vec::new(),
    );
    w.hands_in("I3", &[("completion_submission", None)], Vec::new());
    w
}

fn ready_to_complete() -> W {
    let mut w = prepared();
    w.reviews_pass();
    w.hands_in(
        "M1",
        &[("completion_checked", Some("yes")), ("completion_proof", None)],
        Vec::new(),
    );
    assert_eq!(w.round().1, "M2");
    w
}

#[test]
fn dialogue_only_verdicts_and_owner_rulings_cover_the_submission_already_reviewed() {
    for owner_rules in [false, true] {
        let mut w = prepared();
        w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
        w.hands_in(
            "T2",
            &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
            Vec::new(),
        );
        w.hands_in("T3", &[("design_ok", Some("no")), ("design_review", None)], Vec::new());
        w.hands_in("I1", &[("design_review", None)], Vec::new());
        let (dialogue, cell) = w.round();
        assert_eq!(cell, "T3");
        assert!(!w.told(dialogue, "T3").iter().any(|input| input == "change"));
        if owner_rules {
            w.hands_in("T3", &[("design_ok", Some("no")), ("design_review", None)], Vec::new());
            w.on(wrote("design_ok", Outsider::Person, Some("yes")));
        } else {
            w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
        }
        let reviewed = |w: &W| {
            decide::view::reviews_cover(
                &w.flow.flow,
                &w.work.records,
                &"M1".into(),
                &"completion_submission".into(),
            )
        };
        assert!(reviewed(&w), "the earlier review of this submission still counts");
        let at = w.work.tick();
        w.work.records.push_written(decide::Written {
            at,
            block: "completion_submission".into(),
            by: Outsider::Outside,
            value: None,
            matters: true,
            empty: false,
            said_to: None,
            exchange: None,
        });
        assert!(
            !reviewed(&w),
            "the verdict and ruling cover only the previous submission"
        );
    }
}

/// The work from the reviews' yes on a conclusion without changes to the red check of the completion, and the run of
/// the implementation that deals with its finding.
fn red_completion_check() -> (W, RunId) {
    let mut w = prepared();
    w.reviews_pass();
    w.hands_in("M1", &[("completion_checked", Some("no")), ("check", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    (w, run)
}

// What runs the cells of a completion without changes again is the work's result, the plan, the evidence, its head and
// main, the submission, the questions' standing, the verdicts and the merge hold, each once though two of the cells
// watch it. The look at whether a commit lands and the list of a lot run only the check before a merge, which the work
// does not reach: a return that commits nothing that these read is sent back.
#[test]
fn a_return_that_answers_the_check_of_a_completion_with_nothing_new_is_sent_back_for_what_runs_the_completion() {
    let (mut w, run) = red_completion_check();
    let effects = w.returns("I1", &["check"], &[("code", None)]);
    let runs = [
        "work_result",
        "plan_owner",
        "plan_agent",
        "acceptance",
        "evidence",
        "head",
        "main",
        "completion_submission",
        "asked",
        "plan_ok",
        "tree_ok",
        "review_ok",
        "test_ok",
        "design_ok",
        "testing_ok",
        "completion_hold",
    ];
    let unanswered = Unmet::Unanswered {
        block: "check".into(),
        runs: runs.map(BlockId::from).to_vec(),
    };
    assert_eq!(sent_back(&effects, run), Some(vec![unanswered]));
}

// Fresh evidence answers the check of a completion: it runs the preparing of the submission again.
#[test]
fn fresh_evidence_answers_the_check_of_a_completion() {
    let (mut w, run) = red_completion_check();
    let effects = w.returns("I1", &["check"], &[("evidence", None)]);
    assert_eq!(sent_back(&effects, run), None);
    assert_eq!(w.round().1, "I3", "the submission is prepared again");
}

#[test]
fn an_accepted_unchanged_work_completes_outside_the_merge_turn() {
    let mut w = ready_to_complete();
    assert!(!decide::comes_to_turn(&w.flow.flow, &w.work.records));
    w.hands_in("M2", &[("completed", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Completed));
    assert!(w.work.records.merge_sent.is_empty());
}

#[test]
fn a_new_hold_between_the_completion_check_and_its_return_discards_that_return() {
    let mut w = ready_to_complete();
    w.on(wrote("completion_hold", Outsider::Outside, None));
    w.hands_in("M2", &[("completed", None)], Vec::new());
    assert_eq!(w.round().1, "M1");
    assert!(decide::latest_version(&w.work.records, &"completed".into(), None).is_none());
    w.hands_in("M1", &[], vec![choice("close-on-hold", true)]);
    assert!(!matches!(w.decision(), Decision::Ended(_)));
    answers(&mut w, "close-on-hold", 1);
    if w.round().1 == "I1" {
        w.hands_in("I1", &[], Vec::new());
    }
    assert_eq!(w.round().1, "M1", "the permission requires a fresh check");
    w.hands_in(
        "M1",
        &[("completion_checked", Some("yes")), ("completion_proof", None)],
        Vec::new(),
    );
    w.hands_in("M2", &[("completed", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Completed));
    for judge in ["T1", "T2", "T3"] {
        assert_eq!(
            w.work
                .records
                .started
                .iter()
                .filter(|run| run.cell.as_str() == judge)
                .count(),
            1
        );
    }
}

const COMPLETION_PERMISSION: &str = "hold_before_completion";

fn on_completion_hold(w: &mut W) -> work::Question {
    let hold = decide::latest_version(&w.work.records, &"completion_hold".into(), None).expect("the hold is known");
    let mut question = choice(COMPLETION_PERMISSION, true);
    if let work::Question::Asked { about, .. } = &mut question {
        *about = Some(hold.0.to_string());
    }
    question
}

#[test]
fn a_late_question_for_a_replaced_hold_does_not_keep_the_next_check_waiting() {
    let mut w = prepared();
    w.on(wrote("completion_hold", Outsider::Outside, None));
    w.reviews_pass();
    let question = on_completion_hold(&mut w);
    w.on(wrote("completion_hold", Outsider::Outside, None));
    w.hands_in("M1", &[], vec![question]);
    assert!(!w.work.records.unanswered().contains(&COMPLETION_PERMISSION));
    assert_eq!(w.round().1, "M1");

    let question = on_completion_hold(&mut w);
    w.hands_in("M1", &[], vec![question]);
    assert!(w.work.records.unanswered().contains(&COMPLETION_PERMISSION));
}

#[test]
fn removing_the_hold_withdraws_its_unanswered_permission_but_keeps_other_questions() {
    let mut w = prepared();
    let mut source = super::engineer_source();
    let why = "This permission no longer applies to the work.";
    let old = &w.flow.completion_hold_question.as_ref().unwrap().withdrawn;
    let asks = source.files.get_mut(&flow::asks_file()).unwrap();
    *asks = asks.replace(&format!("withdrawn = {old:?}"), &format!("withdrawn = {why:?}"));
    w.flow = super::compiled(&source);
    w.on(wrote("completion_hold", Outsider::Outside, None));
    w.reviews_pass();
    let question = on_completion_hold(&mut w);
    w.hands_in("M1", &[], vec![question, choice("another-decision", true)]);
    assert!(w.work.records.unanswered().contains(&COMPLETION_PERMISSION));

    w.on(engine::Event::Wrote {
        block: "completion_hold".into(),
        by: Outsider::Outside,
        content: "The item no longer holds before merging.".into(),
        matters: true,
        value: None,
    });
    assert_eq!(w.work.records.unanswered(), ["another-decision"]);
    let withdrawn = w.work.records.latest_asked(COMPLETION_PERMISSION).unwrap();
    assert!(withdrawn.withdrawn);
    w.flow.completion_hold_question.as_mut().unwrap().withdrawn = "A later wording.".into();
    assert!(matches!(
        w.work.question(withdrawn),
        Some(work::Question::Withdrawn { why: saved, .. }) if saved == why
    ));
    answers(&mut w, "another-decision", 1);
    if w.round().1 == "I1" {
        w.hands_in("I1", &[], Vec::new());
    }
    assert_eq!(w.round().1, "M1");
}

#[test]
fn a_switch_to_merging_withdraws_an_unanswered_no_change_permission() {
    let mut w = prepared();
    w.room.turn = None;
    w.on(wrote("completion_hold", Outsider::Outside, None));
    w.reviews_pass();
    let question = on_completion_hold(&mut w);
    w.hands_in("M1", &[], vec![question]);
    let at = w.work.tick();
    w.work.records.push_written(decide::Written {
        at,
        block: "plan_owner".into(),
        by: Outsider::Person,
        value: None,
        matters: true,
        empty: false,
        said_to: None,
        exchange: None,
    });
    w.work.contents.insert(
        ("plan_owner".into(), at),
        "A change to the repository is required.".into(),
    );
    w.on(engine::Event::Look);
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    w.hands_in("Q1", &[], Vec::new());
    w.hands_in(
        "I1",
        &[("code", None), ("evidence", None), ("work_result", Some("merge"))],
        Vec::new(),
    );
    assert!(w.work.records.unanswered().is_empty());
    w.reviews_pass();
    assert_eq!(w.round().1, "M5");
}

#[test]
fn removing_the_completion_route_retires_its_unanswered_permission_on_restart() {
    let mut w = prepared();
    w.room.turn = None;
    w.on(wrote("completion_hold", Outsider::Outside, None));
    w.reviews_pass();
    let question = on_completion_hold(&mut w);
    w.hands_in("M1", &[], vec![question]);
    assert!(w.work.records.unanswered().contains(&COMPLETION_PERMISSION));

    let mut source = super::engineer_source();
    for cell in ["I3", "M1", "M2"] {
        source.cells.remove(cell);
        source.flow = source.flow.replace(&format!(", \"{cell}\""), "");
    }
    source.flow = source
        .flow
        .replace(", \"completion_hold\"", "")
        .replace(", \"completion_submission\"", "");
    let enter = source.cells.get_mut("E1").unwrap();
    *enter = enter.replace(", \"completion_hold\"", "");
    source.files.remove("../data/completion_hold.toml");
    for block in [
        "completed",
        "completion_checked",
        "completion_proof",
        "completion_submission",
    ] {
        source.files.remove(&format!("blocks/change/{block}.toml"));
    }
    for judge in ["T1", "T2", "T3"] {
        let cell = source.cells.get_mut(judge).unwrap();
        *cell = cell.replace("completion_submission = \"latest\"\n", "");
    }
    for cell in ["M5", "M6"] {
        let spec = source.cells.get_mut(cell).unwrap();
        *spec = spec.replace("when = { work_result = \"merge\", merge_mode = \"lots\" }\n", "");
    }
    let merge = source.cells.get_mut("M7").unwrap();
    *merge = merge.replace(", work_result = \"merge\"", "");

    w.flow = super::compiled(&source);
    w.on(engine::Event::Look);
    assert!(w.work.records.unanswered().is_empty());
    let withdrawn = w.work.records.latest_asked(COMPLETION_PERMISSION).unwrap();
    let expected = &w.flow.completion_hold_question.as_ref().unwrap().withdrawn;
    assert!(matches!(w.work.question(withdrawn), Some(work::Question::Withdrawn { why, .. }) if why == expected));
    assert_eq!(w.round().1, "M5");
}

#[test]
fn a_new_main_between_the_completion_check_and_its_return_discards_that_return() {
    let mut w = ready_to_complete();
    let run = w.round().0;
    w.on(wrote("main", Outsider::Outside, None));
    w.hands_in("M2", &[("completed", None)], Vec::new());
    w.looks();
    assert_eq!(w.round().1, "I3");
    assert!(decide::latest_version(&w.work.records, &"completed".into(), None).is_none());
    let abandoned = w.work.records.abandoned.last().unwrap();
    assert_eq!(abandoned.run, run);
    assert_eq!(
        abandoned.why.as_deref(),
        Some("The completion result was discarded because main changed during the final check.")
    );
}

#[test]
fn withdrawing_permission_in_the_plan_alone_discards_the_old_completion() {
    let mut w = ready_to_complete();
    let at = w.work.tick();
    w.work.records.push_written(decide::Written {
        at,
        block: "plan_owner".into(),
        by: Outsider::Person,
        value: None,
        matters: true,
        empty: false,
        said_to: None,
        exchange: None,
    });
    w.work.contents.insert(
        ("plan_owner".into(), at),
        "A change to the repository is required.".into(),
    );
    w.hands_in("M2", &[("completed", None)], Vec::new());
    assert!(decide::latest_version(&w.work.records, &"completed".into(), None).is_none());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    w.hands_in("Q1", &[], Vec::new());
    w.hands_in("I1", &[], Vec::new());
    assert_eq!(w.round().1, "I3", "the plan alone invalidates the prepared submission");
}

#[test]
fn a_question_recorded_with_the_completion_return_keeps_the_work_open() {
    let mut w = ready_to_complete();
    w.hands_in("M2", &[("completed", None)], vec![choice("permission", true)]);
    assert!(!matches!(w.decision(), Decision::Ended(_)));
    assert!(decide::latest_version(&w.work.records, &"completed".into(), None).is_none());
}

#[test]
fn completion_waits_for_testing_required_by_the_test_review() {
    let mut w = prepared();
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("yes"))],
        Vec::new(),
    );
    w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "T4");
    assert!(!matches!(w.decision(), Decision::Ended(_)));
    assert!(!w.work.records.started.iter().any(|run| run.cell.as_str() == "M1"));
}

#[test]
fn a_revised_submission_recorded_before_finish_discards_the_old_completion_on_the_same_head() {
    let mut w = ready_to_complete();
    let head = decide::latest_version(&w.work.records, &"head".into(), None);
    let old = decide::latest_version(&w.work.records, &"completion_submission".into(), None);
    let at = w.work.tick();
    w.work.records.push_written(decide::Written {
        at,
        block: "completion_submission".into(),
        by: Outsider::Outside,
        value: None,
        matters: true,
        empty: false,
        said_to: None,
        exchange: None,
    });
    assert!(Some(at) > old);
    w.hands_in("M2", &[("completed", None), ("completion_proof", None)], Vec::new());
    assert_eq!(decide::latest_version(&w.work.records, &"head".into(), None), head);
    assert!(decide::latest_version(&w.work.records, &"completed".into(), None).is_none());
    assert_eq!(w.round().1, "T1");
}

#[test]
fn an_owner_ruling_after_resubmission_does_not_cover_evidence_the_judge_has_not_reviewed() {
    let mut w = prepared();
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    w.hands_in("T3", &[("design_ok", Some("no")), ("design_review", None)], Vec::new());
    let head = decide::latest_version(&w.work.records, &"head".into(), None);
    let previous = decide::latest_version(&w.work.records, &"completion_submission".into(), None);
    w.hands_in(
        "I1",
        &[
            ("design_review", None),
            ("evidence", None),
            ("work_result", Some("no_change")),
        ],
        Vec::new(),
    );
    w.hands_in("I3", &[("completion_submission", None)], Vec::new());
    assert!(decide::latest_version(&w.work.records, &"completion_submission".into(), None) > previous);
    assert_eq!(decide::latest_version(&w.work.records, &"head".into(), None), head);
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    assert_eq!(w.round().1, "T3");
    w.on(wrote("design_ok", Outsider::Person, Some("yes")));
    assert!(!decide::view::reviews_cover(
        &w.flow.flow,
        &w.work.records,
        &"M1".into(),
        &"completion_submission".into(),
    ));
    assert!(!matches!(w.decision(), Decision::Ended(_)));
}

#[test]
fn a_no_change_submission_cannot_enter_the_merge_cells_on_an_old_checked_verdict() {
    let mut w = checked();
    for cell in ["M5", "M6", "M7"] {
        let at = w.flow.flow.place(&cell.into()).expect("the merge cell is installed");
        let cell = &w.flow.flow.cells()[at];
        let merge = decide::Condition::Is {
            block: "work_result".into(),
            value: "merge".to_string(),
        };
        assert!(cell.applies.contains(&merge) || cell.requires.contains(&merge));
    }
    let at = w.work.tick();
    w.work.records.push_written(decide::Written {
        at,
        block: "work_result".into(),
        by: Outsider::Outside,
        value: Some("no_change".to_string()),
        matters: true,
        empty: false,
        said_to: None,
        exchange: None,
    });
    w.hands_in("M6", &[], Vec::new());
    assert!(
        !w.work.records.started.iter().any(|run| run.cell.as_str() == "M7"),
        "the merge cannot use an old verdict"
    );
    assert!(!decide::comes_to_turn(&w.flow.flow, &w.work.records));
}

#[test]
fn the_added_completion_inputs_keep_ordinary_reviews_until_the_evidence_changes() {
    let mut previous = super::engineer_source();
    previous.flow = previous
        .flow
        .replace(", \"work_result\", \"completion_submission\"", "");
    for id in ["T1", "T2", "T3"] {
        let task = previous.cells.get_mut(id).expect("the review is defined");
        *task = task.replace("work_result = \"latest\"\ncompletion_submission = \"latest\"\n", "");
    }
    let mut w = W::planned_on(super::compiled(&previous));
    w.room.turn = Some(TurnWait { holder: 9, since: 0 });
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.reviews_pass();
    let before = w.decision();
    w.flow = super::engineer();
    assert_eq!(w.decision(), before, "the newly watched blocks have no versions");
    w.on(wrote("background", Outsider::Person, None));
    w.hands_in("R0", &[("tree_entries", None)], Vec::new());
    w.hands_in("R1", &[("deep_needed", Some("no")), ("acceptance", None)], Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    w.hands_in("Q1", &[], Vec::new());
    w.hands_in("I1", &[("evidence", None)], Vec::new());
    w.reviews_pass();
    for judge in ["T1", "T2", "T3"] {
        assert_eq!(
            w.work
                .records
                .started
                .iter()
                .filter(|run| run.cell.as_str() == judge)
                .count(),
            2
        );
    }
}

/// Whether the work holds the project's turn as its walk stands.
fn holds_the_turn(w: &W) -> bool {
    decide::keeps_turn(&w.flow.flow, &w.work.records)
}

/// The work from its start to a check that passed, the cell after it being the look.
fn checked() -> W {
    let mut w = W::reviewed();
    assert_eq!(w.round().1, "M5");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "M6", "the look comes after the check");
    w
}

// A commit the check passed that cannot land, with main as it was (the commit a check made before the commit that lands
// was made on main's head, which main does not move away from): the look says so, the work goes back to the check at
// once, and the merge's round is not tried. The check that follows passes, and the merge runs, with no wait for main to
// move: nothing would move it. Fails where the check does not watch what the look writes (the work goes to the merge),
// where the work lets go of the project's turn on its way back (a cell that takes a slot answers the look), and where
// the look runs again after the second check (the merge does not follow).
#[test]
fn a_commit_that_cannot_land_with_main_unmoved_sends_the_work_back_to_the_check_and_then_to_the_merge() {
    let mut w = checked();
    w.hands_in("M6", &[("not_landed", None)], Vec::new());
    assert!(
        holds_the_turn(&w),
        "the work keeps the project's turn through the check"
    );
    assert_eq!(
        w.round().1,
        "M5",
        "the check runs again on main's head, and no merge is tried"
    );
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    assert_eq!(
        w.round().1,
        "M7",
        "the check passed again with main unmoved: the merge follows, and waits for nothing"
    );
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// Main moved while the look was under way, and the watch has written its new head: the look, which read the old one,
// hands in nothing, and the check runs again, before the merge, which is not tried; once it passes, the look looks at
// the new commit, finds it lands, writes nothing, and the merge follows.
#[test]
fn main_moved_while_the_look_was_under_way_runs_the_check_again_before_the_merge() {
    let mut w = checked();
    w.on(wrote("main", Outsider::Outside, None));
    w.hands_in("M6", &[], Vec::new());
    w.looks();
    assert_eq!(
        w.round().1,
        "M5",
        "the check runs again before the merge, and no merge is tried"
    );
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.looks();
    assert_eq!(w.round().1, "M6", "the look comes again, main being new to it");
    w.hands_in("M6", &[], Vec::new());
    assert_eq!(
        w.round().1,
        "M7",
        "a look that finds nothing hands in nothing and lets the merge follow"
    );
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}
