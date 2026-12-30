//! Single works on the engineer's flow taken through `handle` step by step, each to what its merge rests on: the check
//! waits for the reviews' yes, whatever main does, so that no branch the reviews have not seen is checked or merged; the
//! work's head, which the reviews take and which runs the check, holds the merge to the head the reviews saw; the
//! implementation answers a red check by what runs the check again, a commit or a question, and a return that answers
//! it with neither is sent back; the owner's answer to a question the check asked, which only the implementation is
//! told, runs the check again by itself, so that the answer alone leads to the merge; and a question of a protected
//! change asked early, as a round of the implementation ends, holds the check and not the work, which goes by the
//! option it recommends until the owner answers. Once the check has passed, the merge still waits for every verdict that
//! stands, for what is new to a cell before it, and for a head the reviews and the check saw.

use std::path::Path;

use decide::run::{Failure, Unmet};
use decide::{BlockId, CellId, Decision, End, Outsider, Pauser, Room, TestName, TurnWait, Waited};
use engine::{Came, Effect, Event, Given, Halt, Question, Spent, Way, pending};
use flow::Compiled;
use flow::agents::{AskProtected, fill};

use super::asking::{answers, choice};
use super::single::{W, wrote};

/// What each judge the work's head runs dealt with last of it, as the check holds the head to them, by the judge.
fn seen(w: &W) -> Vec<(String, Option<String>)> {
    let head = BlockId::from("head");
    let judges = decide::judges(&w.flow.flow, &w.work.records, &CellId::from("M5"), &head);
    (judges.into_iter())
        .map(|judge| {
            let said = judge.consumed.and_then(|at| {
                w.work
                    .contents
                    .get(&(head.clone(), at))
                    .map(|c| c.read().expect("the text is held").to_string())
            });
            (judge.cell.0, said)
        })
        .collect()
}

/// Each of the three reviews of the change, the judges the work's head runs, having dealt last with this head.
fn all_saw(head: &str) -> Vec<(String, Option<String>)> {
    (["T1", "T2", "T3"].iter())
        .map(|judge| (judge.to_string(), Some(head.to_string())))
        .collect()
}

/// What the check before the merge runs on, and so what a return that deals with `check` of a work that merges must
/// leave new: the work's head, main, the questions' standing, the look at whether its commit lands, the list of its lot,
/// the work's result and the reasons for expected values. The cells of a completion without changes also write `check`,
/// but the work does not reach them.
fn check_runs_on() -> Vec<&'static str> {
    vec![
        "precheck",
        "head",
        "main",
        "asked",
        "not_landed",
        "lot",
        "ahead_run",
        "work_result",
        "expected_files",
        "protected_reasons",
    ]
}

/// What a return that deals with the check and leaves new nothing that runs it is sent back for ([`check_runs_on`]).
fn unanswered_check() -> Unmet {
    Unmet::Unanswered {
        block: "check".into(),
        runs: check_runs_on().into_iter().map(BlockId::from).collect(),
    }
}

/// The work from its start to the reviews' yes on the implementation's code, which its round committed at the head
/// `c1`: planned ([`W::planned`]), and the test review asks for no testing.
fn reviewed_at_c1() -> W {
    let mut w = W::planned();
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    w.reviews_pass();
    assert_eq!(seen(&w), all_saw("c1"));
    w
}

// W9's course: the review saw the change at one head; the check found main in conflict; the implementation merged main
// in, resolving the conflict, and handed in nothing but what it committed. Its new head runs the review and the check,
// and the review comes before the check, so that the merge lands only the head it saw. Run by what names a commit, the
// check passed and the merge landed a change of a design decision no review had seen.
#[test]
fn a_fix_run_by_a_red_check_reaches_the_review_and_the_check_through_the_head() {
    let mut w = reviewed_at_c1();
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    w.commits("I1", &[], &[("head", "c2")]);
    assert_eq!(w.round().1, "T1", "the reviews run before the check");
    assert_eq!(seen(&w), all_saw("c1"));
    w.reviews_pass();
    assert_eq!(seen(&w), all_saw("c2"));
    assert_eq!(w.round().1, "M5", "the check runs on the head the reviews saw");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// The check reads no words: a return that deals with it and commits nothing and asks nothing would leave nothing to run
// it again, and is sent back. The round given again commits its fix, and the work goes on to the review.
#[test]
fn a_return_that_answers_the_check_with_nothing_new_is_sent_back() {
    let mut w = reviewed_at_c1();
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    assert_eq!(w.told(run, "I1"), ["check"]);
    let effects = w.returns("I1", &["check"], &[("code", None)]);
    assert_eq!(sent_back(&effects, run), Some(vec![unanswered_check()]));
    w.commits("I1", &[("code", None)], &[("head", "c2")]);
    assert_eq!(w.round().1, "T1", "the fix runs the review");
}

// The evidence runs only the cells of a completion without changes, which a work that merges never reaches: a return
// that deals with the check and hands in the evidence alone leaves nothing to run the check again, and is sent back.
#[test]
fn a_return_that_answers_the_check_of_a_merge_with_the_evidence_alone_is_sent_back() {
    let mut w = reviewed_at_c1();
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    let effects = w.returns("I1", &["check"], &[("evidence", None)]);
    assert_eq!(sent_back(&effects, run), Some(vec![unanswered_check()]));
}

// Handing in that the work completes without changes answers the check of a merge: the result runs the preparing of the
// completion, and is a block the check before the merge runs on as well.
#[test]
fn a_return_that_answers_the_check_of_a_merge_by_choosing_the_completion_is_taken() {
    let mut w = reviewed_at_c1();
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    let effects = w.returns("I1", &["check"], &[("work_result", Some("no_change"))]);
    assert_eq!(sent_back(&effects, run), None);
    assert_eq!(w.round().1, "I3", "the completion is prepared");
}

// While another cell waits for the results of calls, the carrier reads none of the branch, and what the return commits is
// seen and not read: it answers the check, which runs again once the waiting cell's run hands the branch in, and the
// work's head is written by that run and not by this one (W397: the same return was sent back as nothing committed three
// times while the tester waited for a call).
#[test]
fn a_commit_seen_and_not_read_answers_the_check_and_leaves_the_head_to_the_run_that_hands_it_in() {
    let mut w = reviewed_at_c1();
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    let heads = |w: &W| {
        decide::versions(&w.work.records)
            .get(&BlockId::from("head"))
            .map_or(0, Vec::len)
    };
    let before = heads(&w);
    let effects = w.sees("I1", &["check"], &[("code", None)], &[("head", "c2")]);
    assert_eq!(sent_back(&effects, run), None, "the return is taken");
    assert_eq!(heads(&w), before, "what was seen is no version of the head");
    // The record of the return keeps the commit that let it pass, in the shape of what a round reads.
    let seen: Vec<Vec<(&str, String)>> = (w.work.back.iter())
        .filter(|((of, _), _)| *of == run)
        .filter_map(|(_, back)| match &**back {
            engine::Back::Returned { seen, .. } => Some(
                seen.iter()
                    .map(|h| {
                        (
                            h.block.as_str(),
                            h.content.read().expect("the text is held").to_string(),
                        )
                    })
                    .collect(),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(seen, [vec![("head", "c2".to_string())]]);
    // The run that ends the waiting hands the branch in, which runs the look at whether the work merges.
    w.commits("T1", &[("review_ok", Some("yes"))], &[("head", "c2")]);
    assert_eq!(heads(&w), before + 1);
    assert_eq!(w.round().1, "I2", "the new head runs the act");
}

// The carrier looks at the branch, where it may not read it, for the blocks the act after the cell reads, and only where
// the return deals with what the act wrote: a return that deals with the review's points alone makes no look.
#[test]
fn the_look_at_a_held_branch_is_for_what_the_act_reads_where_the_return_deals_with_its_finding() {
    let mut w = reviewed_at_c1();
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    let named = |names: &[&str]| -> Vec<BlockId> {
        let names: Vec<BlockId> = names.iter().map(|&n| n.into()).collect();
        engine::answered_by(&w.flow, &w.work, run, &names)
    };
    assert_eq!(
        named(&["check"]),
        check_runs_on().into_iter().map(BlockId::from).collect::<Vec<_>>()
    );
    assert_eq!(named(&["check", "check"]), named(&["check"]), "each block once");
    assert_eq!(named(&["review"]), Vec::<BlockId>::new());
    assert_eq!(named(&[]), Vec::<BlockId>::new());
}

/// What the engine sent a return of the run back for, as these effects say, where it sent one back.
pub(super) fn sent_back(effects: &[Effect], run: decide::RunId) -> Option<Vec<Unmet>> {
    (effects.iter()).find_map(|e| match e {
        Effect::Round {
            run: r,
            given: Given::SentBack(unmet),
            ..
        } if *r == run => Some(unmet.clone()),
        _ => None,
    })
}

// A question of the plan's choices that the owner answered stands, and is no answer to come: the implementation's return
// to a red check that commits nothing and asks nothing is sent back all the same, so that the check is not left red with
// nothing to run it again, a work stalled at the merge.
#[test]
fn a_return_that_answers_the_check_with_nothing_new_is_sent_back_though_a_question_the_owner_answered_stands() {
    let mut w = W::passed_plan();
    w.asks("Q1", &[], vec![choice("naming", false)]);
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    w.reviews_pass();
    answers(&mut w, "naming", 1);
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    assert_eq!(w.told(run, "I1"), ["check"]);
    let effects = w.returns("I1", &["check"], &[("code", None)]);
    assert_eq!(sent_back(&effects, run), Some(vec![unanswered_check()]));
    w.commits("I1", &[("code", None)], &[("head", "c2")]);
    assert_eq!(w.round().1, "T1", "the fix runs the review");
}

/// The work from its start to the check's yes on the head `c1`, handed in while the owner had paused the work: the merge
/// waits for the owner to let the work on.
fn checked_under_a_pause() -> W {
    pass_under_a_pause(reviewed_at_c1())
}

fn pass_under_a_pause(mut w: W) -> W {
    assert_eq!(w.round().1, "M5");
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    assert_eq!(w.decision(), Decision::Paused { cell: "M6".into() });
    w
}

// Only the reason changes after a passing check: the owner takes another option of the implementation's question, and
// its return gives a better reason and commits nothing. The test review still says yes. Neither a new head nor a change
// to what the questions stand at runs the check again, and the earlier pass would otherwise let the work merge.
#[test]
fn a_corrected_reason_for_an_expected_value_runs_the_test_review_and_the_check_again_at_the_same_head() {
    let mut w = W::planned();
    w.commits_and_asks(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[
            ("head", "c1"),
            ("expected_files", "greeting.txt: The plan specifies Pat."),
        ],
        vec![choice("naming", false)],
    );
    answers(&mut w, "naming", 1);
    w.reviews_pass();
    let mut w = pass_under_a_pause(w);
    answers(&mut w, "naming", 2);
    w.on(Event::Resumed);

    let (_, cell) = w.round();
    assert_eq!(cell, "I1", "the other option runs the implementation");
    w.commits(
        "I1",
        &[],
        &[("expected_files", "greeting.txt: Example 2 specifies Hello, Pat.")],
    );
    let (review, cell) = w.round();
    assert_eq!(cell, "T2");
    assert_eq!(w.told(review, "T2"), ["expected_files"]);
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    assert_eq!(seen(&w), all_saw("c1"));
    let (check, cell) = w.round();
    assert_eq!(cell, "M5", "the earlier pass cannot cover the corrected reason");
    assert_eq!(w.told(check, "M5"), ["expected_files"]);
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    assert_eq!(runs(&w, "M5"), 2);
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// The same of a protected file, whose reason the code review judges: the corrected reason runs that review and then the
// check, and no other review.
#[test]
fn a_corrected_reason_for_a_protected_file_runs_the_code_review_and_the_check_again_at_the_same_head() {
    let mut w = W::planned();
    w.commits_and_asks(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1"), ("protected_reasons", "AGENTS.md: The rule is new.")],
        vec![choice("naming", false)],
    );
    answers(&mut w, "naming", 1);
    w.reviews_pass();
    let mut w = pass_under_a_pause(w);
    answers(&mut w, "naming", 2);
    w.on(Event::Resumed);

    let (_, cell) = w.round();
    assert_eq!(cell, "I1", "the other option runs the implementation");
    w.commits(
        "I1",
        &[],
        &[("protected_reasons", "AGENTS.md: The rule is what the owner answered.")],
    );
    let (review, cell) = w.round();
    assert_eq!(cell, "T1");
    assert_eq!(w.told(review, "T1"), ["protected_reasons"]);
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    assert_eq!(seen(&w), all_saw("c1"));
    let (check, cell) = w.round();
    assert_eq!(cell, "M5", "the earlier pass cannot cover the corrected reason");
    assert_eq!(w.told(check, "M5"), ["protected_reasons"]);
}

// The owner's message to the implementation after a passing check brings a corrected reason and no commit: the message
// is dealt with, and the test review and the check run for the reason at the same head.
#[test]
fn a_reason_corrected_on_the_owners_message_runs_the_test_review_and_the_check_again_at_the_same_head() {
    let mut w = W::planned();
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[
            ("head", "c1"),
            ("expected_files", "greeting.txt: The plan specifies Pat."),
        ],
    );
    w.reviews_pass();
    let mut w = pass_under_a_pause(w);
    w.on(Event::Said {
        to: engine::spoken::To::Cell("I1".into()),
        words: "The reason for greeting.txt is wrong.".to_string(),
    });
    w.on(Event::Resumed);
    assert_eq!(w.round().1, "I1", "the message runs the implementation");
    w.commits(
        "I1",
        &[],
        &[("expected_files", "greeting.txt: Example 2 specifies Hello, Pat.")],
    );
    assert_eq!(w.round().1, "T2");
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    assert_eq!(w.round().1, "M5", "the earlier pass cannot cover the corrected reason");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
    assert_eq!((runs(&w, "I1"), runs(&w, "T2"), runs(&w, "M5")), (2, 2, 2));
}

// A protected reason corrected after a passing check: a review that fails, or a fresh check that fails, keeps the old
// pass from merging the work.
fn keeps_the_old_pass_from_merging(review_passes: bool) {
    let mut w = W::planned();
    w.commits_and_asks(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1"), ("protected_reasons", "AGENTS.md: The rule is new.")],
        vec![choice("naming", false)],
    );
    answers(&mut w, "naming", 1);
    w.reviews_pass();
    let mut w = pass_under_a_pause(w);
    answers(&mut w, "naming", 2);
    w.on(Event::Resumed);
    w.commits(
        "I1",
        &[],
        &[("protected_reasons", "AGENTS.md: The rule is what the owner answered.")],
    );
    assert_eq!(w.round().1, "T1");
    if review_passes {
        w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
        w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    } else {
        w.hands_in("T1", &[("review_ok", Some("no")), ("review", None)], Vec::new());
    }
    assert_eq!(w.round().1, "I1", "the work goes back to the implementation");
    assert_eq!(runs(&w, "M6"), 0, "no look at landing follows the old pass");
    assert_eq!(runs(&w, "M7"), 0);
}

#[test]
fn a_failed_review_of_a_corrected_reason_keeps_the_old_pass_from_merging() {
    keeps_the_old_pass_from_merging(false);
}

#[test]
fn a_failed_check_of_a_corrected_reason_keeps_the_old_pass_from_merging() {
    keeps_the_old_pass_from_merging(true);
}

/// The engineer's flow before the reasons of changed files ran a review or the check: the test review only read the
/// expected values' list, and there was no list of protected files.
fn flow_before_the_reasons_ran_cells() -> Compiled {
    let mut source = super::engineer_source();
    let replace = |text: &mut String, from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        *text = text.replace(from, to);
    };
    replace(&mut source.flow, ", \"protected_reasons\"", "");
    let review = source.cells.get_mut("T1").expect("the code review");
    replace(review, ", \"protected_reasons\"]", "]");
    replace(review, "protected_reasons = \"latest\"\n", "");
    let tests = source.cells.get_mut("T2").expect("the test review");
    replace(tests, ", \"expected_files\"]\nreads", "]\nreads");
    replace(
        tests,
        "  \"needs_testing\",\n]",
        "  \"expected_files\",\n  \"needs_testing\",\n]",
    );
    let entry = source.cells.get_mut("E1").unwrap();
    replace(entry, ", \"protected_reasons\"", "");
    let check = source.cells.get_mut("M5").expect("the check");
    replace(check, ", \"expected_files\", \"protected_reasons\"]", "]");
    super::compiled(&source)
}

/// What a work of the earlier flow kept of its changed files.
#[derive(Clone, Copy, Debug)]
enum Kept {
    Expected,
    Protected,
    Neither,
}

// A work whose reviews and check passed on the earlier flow goes on to its merge on this one with no cell run again,
// whether it listed an expected value, the owner let a protected change merge, or neither.
fn merges_with_no_cell_run_again(kept: Kept) {
    let mut w = W::planned_on(flow_before_the_reasons_ran_cells());
    let blocks = &[("code", None), ("title", None), ("evidence", None)];
    match kept {
        Kept::Expected => {
            let read = [("head", "c1"), ("expected_files", "greeting.txt: The plan says so.")];
            w.commits("I1", blocks, &read);
        }
        Kept::Protected => {
            w.hands_in("I1", blocks, vec![protected(false)]);
            let words = protected_words();
            let answer = Event::Answer {
                question: words.name.clone(),
                version: version(&w, &words.name),
                option: words.merges,
                why: None,
            };
            w.on(answer);
        }
        Kept::Neither => w.hands_in("I1", blocks, Vec::new()),
    }
    w.reviews_pass();
    let mut w = pass_under_a_pause(w);
    w.flow = super::engineer();
    w.on(Event::Resumed);
    assert_eq!(w.round().1, "M6", "{kept:?}");
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged), "{kept:?}");
    for cell in ["T1", "T2", "M5"] {
        assert_eq!(runs(&w, cell), 1, "{kept:?}: {cell}");
    }
}

#[test]
fn a_work_that_listed_an_expected_value_on_the_earlier_flow_merges_with_no_cell_run_again() {
    merges_with_no_cell_run_again(Kept::Expected);
}

#[test]
fn a_work_the_owner_let_merge_on_the_earlier_flow_merges_with_no_cell_run_again() {
    merges_with_no_cell_run_again(Kept::Protected);
}

#[test]
fn a_work_with_no_reason_to_list_on_the_earlier_flow_merges_with_no_cell_run_again() {
    merges_with_no_cell_run_again(Kept::Neither);
}

// An expected value's reason corrected after the pass and before the move is one the earlier flow ran nothing for: this
// flow runs the test review and the check once each.
#[test]
fn a_reason_corrected_before_the_move_runs_the_test_review_and_the_check_once() {
    let mut w = W::planned_on(flow_before_the_reasons_ran_cells());
    w.commits_and_asks(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[
            ("head", "c1"),
            ("expected_files", "greeting.txt: The plan specifies Pat."),
        ],
        vec![choice("naming", false)],
    );
    answers(&mut w, "naming", 1);
    w.reviews_pass();
    let mut w = pass_under_a_pause(w);
    answers(&mut w, "naming", 2);
    w.on(Event::Resumed);
    assert_eq!(w.round().1, "I1");
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    w.commits(
        "I1",
        &[],
        &[("expected_files", "greeting.txt: Example 2 specifies Hello, Pat.")],
    );
    w.flow = super::engineer();
    w.on(Event::Resumed);
    assert_eq!(w.round().1, "T2");
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    assert_eq!(w.round().1, "M5");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
    assert_eq!((runs(&w, "T2"), runs(&w, "M5")), (2, 2));
}

// A verdict the owner writes as no after the check passed stands, as the owner's ruling, whichever verdict it is: the
// merge does not begin while it stands, and begins once the owner writes it as yes.
#[test]
fn the_owners_no_on_any_verdict_after_the_check_passed_holds_the_merge_until_the_owner_writes_yes() {
    let verdicts = ["plan_ok", "tree_ok", "review_ok", "test_ok", "design_ok", "testing_ok"];
    let flow = super::engineer();
    let settled = &flow.flow.tests()[&TestName::from("settled")];
    assert_eq!(
        settled.reads,
        verdicts.map(BlockId::from),
        "the verdicts are not as this test knows them"
    );
    for verdict in verdicts {
        let mut w = checked_under_a_pause();
        w.on(wrote(verdict, Outsider::Person, Some("no")));
        w.on(Event::Resumed);
        assert!(
            matches!(w.decision(), Decision::Wait { .. }),
            "{verdict}: {:?}",
            w.decision()
        );
        assert_eq!(runs(&w, "M7"), 0, "{verdict}: the merge began over the owner's no");
        w.on(wrote(verdict, Outsider::Person, Some("yes")));
        w.hands_in("M6", &[], Vec::new());
        w.hands_in("M7", &[("merged", None)], Vec::new());
        assert_eq!(w.decision(), Decision::Ended(End::Merged), "{verdict}");
    }
}

// What is new to a cell before the merge after the check passed runs that cell before the merge: the background, written
// by the owner, runs the reading of the tree and the research. A review that then judges the plan as no holds the merge,
// though the check's record passes.
#[test]
fn what_is_new_after_the_check_passed_runs_before_the_merge_and_a_review_s_no_then_holds_it() {
    let mut w = checked_under_a_pause();
    w.on(wrote("background", Outsider::Person, None));
    w.on(Event::Resumed);
    assert_eq!(w.round().1, "R0", "the merge began on a record that is not current");
    w.hands_in("R0", &[("tree_entries", None)], Vec::new());
    w.hands_in("R1", &[("deep_needed", Some("no")), ("plan_agent", None)], Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("no")), ("plan_review", None)], Vec::new());
    assert_eq!(w.round().1, "R1", "the review's point goes to the research");
    assert_eq!(runs(&w, "M7"), 0, "the merge began over the review's no");
}

// The merge reads the work's head as it begins: a head moved since the check passed, by a commit no round made, fails the
// merge in passing, merging nothing. The reviews and the check run on the new head before the merge's run is taken again.
#[test]
fn a_head_moved_since_the_check_passed_fails_the_merge_in_passing_and_the_reviews_and_the_check_see_it_first() {
    let mut w = reviewed_at_c1();
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    let (merge, cell) = w.round();
    assert_eq!(cell, "M7");
    w.on(Event::Wrote {
        block: "head".into(),
        by: Outsider::Outside,
        content: "c2".to_string(),
        matters: true,
        value: None,
    });
    w.on(Event::Failed {
        run: merge,
        why: "The work's head moved to c2 since the check passed.".to_string(),
        failure: Failure::Passing,
        resets: None,
        hindrance: None,
        spent: Spent::NOTHING,
        stopped_after_ms: None,
    });
    w.looks();
    assert_eq!(w.round().1, "T1", "the reviews run on the moved head before the merge");
    w.reviews_pass();
    assert_eq!(seen(&w), all_saw("c2"));
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    let wait = (pending(&w.flow, &w.work).into_iter())
        .find_map(|effect| match effect {
            Effect::Halt {
                halt: call,
                what: Halt::Wait { .. },
                ..
            } => Some(call),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the merge does not wait: {:?}", w.decision()));
    w.on(Event::Done {
        halt: wait,
        result: "waited".to_string(),
    });
    let (again, cell) = w.round();
    assert_eq!((again, cell.as_str()), (merge, "M7"), "the merge's run is taken again");
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// The owner may rule on a review's point in the review's place: a yes written over the review's no stands, the point
// ruled on is new to no cell, and the work goes on to the check and the merge with the implementation not run again.
#[test]
fn the_owners_yes_over_a_review_s_no_lets_the_work_merge_and_the_point_ruled_on_runs_nothing() {
    let mut w = W::planned();
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    assert_eq!(w.round().1, "T3");
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    w.hands_in("T3", &[("design_ok", Some("no")), ("design_review", None)], Vec::new());
    w.on(wrote("design_ok", Outsider::Person, Some("yes")));
    w.on(Event::Resumed);
    assert_eq!(
        w.round().1,
        "M5",
        "the point the owner ruled on went back to the implementation"
    );
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
    assert_eq!(runs(&w, "I1"), 1);
}

// The adversarial testing runs where the test review asks for it, and its no goes to the implementation as the other
// reviews' points do. Once the test review no longer asks for testing, the testing is skipped: its no, written by a cell
// that no longer applies, stands no more, and the work merges.
#[test]
fn the_testing_the_test_review_asks_for_runs_and_its_no_holds_nothing_once_the_test_review_no_longer_asks_for_it() {
    let mut w = W::planned();
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    let review = [
        ("test_ok", Some("no")),
        ("test_review", None),
        ("needs_testing", Some("yes")),
    ];
    w.hands_in("T2", &review, Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1", "the test review's point goes to the implementation");
    assert_eq!(w.told(run, "I1"), ["test_review"]);
    w.commits("I1", &[("test_review", None)], &[("head", "c2")]);
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("yes"))],
        Vec::new(),
    );
    w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "T4", "the testing the test review asked for runs");
    w.hands_in("T4", &[("testing", None), ("testing_ok", Some("no"))], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1", "the testing's point goes to the implementation");
    assert_eq!(w.told(run, "I1"), ["testing"]);
    w.commits("I1", &[("testing", None)], &[("head", "c3")]);
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    assert!(!decide::applies(&w.flow.flow, &w.work.records, &CellId::from("T4")));
    assert_eq!(
        w.round().1,
        "M5",
        "the no of the testing, which no longer applies, held the check"
    );
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
    assert_eq!(runs(&w, "T4"), 1);
}

// The adversarial testing watches no code, so the implementation's fix, committed and not answered in `testing`, would
// leave the testing's old no holding the check with nothing to run it again (W672). The implementation owes its answer
// in `testing`: a return that only commits is sent back for it, and the answer runs the testing on the new head.
#[test]
fn the_implementation_woken_by_the_testing_s_no_is_sent_back_until_it_answers_in_testing_which_runs_the_testing_again()
{
    let mut w = W::planned();
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    let asks = [("test_ok", Some("yes")), ("needs_testing", Some("yes"))];
    w.hands_in("T2", &asks, Vec::new());
    w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "T4");
    w.hands_in("T4", &[("testing", None), ("testing_ok", Some("no"))], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    assert_eq!(w.told(run, "I1"), ["testing"]);
    // The fix is committed and nothing is said in `testing`.
    let effects = w.commits("I1", &[], &[("head", "c2")]);
    assert_eq!(
        sent_back(&effects, run),
        Some(vec![Unmet::WordOwedAlone { name: "testing".into() }])
    );
    // The answer, with the commit, is taken and the testing judges the new head.
    w.commits("I1", &[("testing", None)], &[("head", "c2")]);
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.hands_in("T2", &asks, Vec::new());
    w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "T4", "the answer runs the testing again");
    w.hands_in("T4", &[("testing_ok", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "M5", "the testing's yes lets the check run");
    assert_eq!(runs(&w, "T4"), 2);
}

// Reference: the decision the-owners-ruling-stands-until-the-judge-has-something-new. The owner may write the testing's
// verdict in its place, as the architect did over the testing's old no in W672: the points before it are new to no cell,
// so the implementation, which now owes its answer in `testing`, is not run for them, and the work goes on to the check.
#[test]
fn the_owners_yes_over_the_testing_s_no_runs_neither_the_implementation_nor_the_testing_and_the_work_merges() {
    let mut w = W::planned();
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("yes"))],
        Vec::new(),
    );
    w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    w.hands_in("T4", &[("testing", None), ("testing_ok", Some("no"))], Vec::new());
    w.on(wrote("testing_ok", Outsider::Person, Some("yes")));
    w.on(Event::Resumed);
    assert_eq!(w.round().1, "M5", "the points the owner ruled on went to no one");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
    assert_eq!(runs(&w, "I1"), 1);
    assert_eq!(runs(&w, "T4"), 1);
}

// A commit no round handed in, as a person's, is read by the check from outside for its round, which fails in passing
// as the review has not seen it: the review runs on it first, and the check is taken again after its wait.
#[test]
fn a_head_the_check_reads_that_the_review_has_not_seen_runs_the_review_before_the_check_again() {
    let mut w = reviewed_at_c1();
    let (run, cell) = w.round();
    assert_eq!(cell, "M5");
    w.on(Event::WroteForRound {
        value: None,
        run,
        block: "head".into(),
        content: "c3".to_string(),
    });
    w.on(Event::Failed {
        run,
        why: "The work's head is c3, which the review has not seen.".to_string(),
        failure: Failure::Passing,
        resets: None,
        hindrance: None,
        spent: Spent::NOTHING,
        stopped_after_ms: None,
    });
    assert_eq!(
        w.round().1,
        "I2",
        "the look at whether the work merges is first, on the head the check read"
    );
    w.looks();
    assert_eq!(w.round().1, "T1", "the reviews run next, on the head the check read");
    w.reviews_pass();
    assert_eq!(seen(&w), all_saw("c3"));
    let wait = (pending(&w.flow, &w.work).into_iter())
        .find_map(|effect| match effect {
            Effect::Halt {
                halt: call,
                what: Halt::Wait { .. },
                ..
            } => Some(call),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the check does not wait: {:?}", w.decision()));
    w.on(Event::Done {
        halt: wait,
        result: "waited".to_string(),
    });
    let (again, cell) = w.round();
    assert_eq!((again, cell.as_str()), (run, "M5"), "the check's run is taken again");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// The course of a lot of Whitefoot's: a round of the check failed in passing, a question was asked and answered while its
// run rested, the work was listed in a lot again, and the run was taken again and passed. The round taken again was
// begun with every question answered, so the check is not run once more for the answer, which would write the lot's list
// anew and check every work of it again.
#[test]
fn a_check_taken_again_after_a_question_was_asked_and_answered_is_not_run_once_more() {
    let mut w = reviewed_at_c1();
    let (run, cell) = w.round();
    assert_eq!(cell, "M5");
    w.on(Event::WroteForRound {
        value: None,
        run,
        block: "main".into(),
        content: "The main branch main is at m2.".to_string(),
    });
    w.on(Event::Failed {
        run,
        why: "The branch does not merge into main without a conflict.".to_string(),
        failure: Failure::Passing,
        resets: None,
        hindrance: None,
        spent: Spent::NOTHING,
        stopped_after_ms: None,
    });
    w.hands_in("I2", &[("mergeable_found", None)], Vec::new());
    w.commits_and_asks("I1", &[], &[("head", "c2")], vec![choice("naming", false)]);
    w.reviews_pass();
    answers(&mut w, "naming", 1);
    w.on(wrote("lot", Outsider::Outside, None));
    let wait = (pending(&w.flow, &w.work).into_iter())
        .find_map(|effect| match effect {
            Effect::Halt {
                halt: call,
                what: Halt::Wait { .. },
                ..
            } => Some(call),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the check does not wait: {:?}", w.decision()));
    w.on(Event::Done {
        halt: wait,
        result: "waited".to_string(),
    });
    assert_eq!(w.round(), (run, "M5".to_string()), "the check's run is taken again");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// A check whose round meets a main the records do not have, in conflict, fails in passing: the look at whether the work
// merges finds it, the implementation mends it and the check's run is taken again. The check's count of its own sends
// back holds what failed before and after, and not the conflict.
#[test]
fn a_conflict_the_check_leaves_to_the_look_adds_nothing_to_the_checks_count_of_sends_back() {
    let mut w = reviewed_at_c1();
    let fails = |w: &mut W, head: &str| {
        w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
        assert_eq!(w.round().1, "I1", "{:?}", w.decision());
        w.commits("I1", &[], &[("head", head)]);
        w.reviews_pass();
    };
    fails(&mut w, "c2");
    let (run, cell) = w.round();
    assert_eq!(cell, "M5");
    w.on(Event::WroteForRound {
        value: None,
        run,
        block: "main".into(),
        content: "The main branch main is at m2.".to_string(),
    });
    w.on(Event::Failed {
        run,
        why: "The branch does not merge into main without a conflict.".to_string(),
        failure: Failure::Passing,
        resets: None,
        hindrance: None,
        spent: Spent::NOTHING,
        stopped_after_ms: None,
    });
    w.hands_in("I2", &[("mergeable_found", None)], Vec::new());
    assert_eq!(w.round().1, "I1", "{:?}", w.decision());
    w.commits("I1", &[], &[("head", "c3")]);
    w.reviews_pass();
    let wait = (pending(&w.flow, &w.work).into_iter())
        .find_map(|effect| match effect {
            Effect::Halt {
                halt: call,
                what: Halt::Wait { .. },
                ..
            } => Some(call),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the check does not wait: {:?}", w.decision()));
    w.on(Event::Done {
        halt: wait,
        result: "waited".to_string(),
    });
    assert_eq!(w.round(), (run, "M5".to_string()), "the check's run is taken again");
    fails(&mut w, "c4");
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    assert!(
        matches!(
            w.decision(),
            Decision::Wait { at, on } if at.as_str() == "I1"
                && on.iter().any(|w| matches!(w, decide::Waited::Limit { runs: 3, by } if by.as_str() == "M5"))
        ),
        "the third failure of the check stops the work: {:?}",
        w.decision()
    );
}

/// The words of the question the engine asks of a change to a file the project protects, as `flow/agents/asks.toml`
/// has them.
fn protected_words() -> AskProtected {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let asks = flow::agents::asks(&root).expect("the questions the engine asks are read");
    asks.protected
}

/// The question the engine asks of a change of `AGENTS.md`, which the work says why of, as it asks it, in the words
/// of `flow/agents/asks.toml`: holding the work where the check before the merge asks it, and not where it is asked
/// early, as a round of the implementation ends; recommending the option `merges` names, which lets the change merge.
fn protected(waits: bool) -> Question {
    let words = protected_words();
    let why = "The guide must say it.";
    let file = fill(&words.file, &[("path", "AGENTS.md"), ("why", why), ("diff", "+Rules.")]);
    Question::Asked {
        name: words.name,
        waits,
        recommends: Some(words.merges),
        ask: fill(&words.ask, &[("files", file.as_str())]),
        options: (words.options.iter())
            .map(|o| Way {
                does: o.does.clone(),
                follows: o.follows.clone(),
            })
            .collect(),
        about: Some("AGENTS.md 0b5e".to_string()),
        reasons: [("AGENTS.md".to_string(), why.to_string())].into(),
    }
}

/// The number of the latest version of the question of this name, by which the owner answers it.
fn version(w: &W, name: &str) -> u64 {
    let questions = decide::questions::questions(&w.work.records);
    let asked = questions.get(name).expect("the question was asked");
    super::latest_number(&w.flow, &w.work.records, asked)
}

/// How many runs of the cell began.
fn runs(w: &W, cell: &str) -> usize {
    (w.work.records.started.iter())
        .filter(|s| s.cell.as_str() == cell)
        .count()
}

// Asked early, as a round of the implementation ends, the question of a protected change does not hold the work, which
// goes on by the option the question recommends, the one that lets the change merge (design document
// `data-and-context`, 31 and 34): the owner taking it while the review runs changes nothing the work goes by, tells no
// round and runs no cell again, and the check follows the review. Taking the change back tells the review's round under
// way to hand in what it has, and the work goes back to the implementation, which made the change.
#[test]
fn an_early_protected_question_answered_as_it_recommends_stops_nothing_and_taken_back_returns_to_the_implementation() {
    let words = protected_words();
    let other = if words.merges == 1 { 2 } else { 1 };
    for option in [words.merges, other] {
        let mut w = W::planned();
        w.hands_in(
            "I1",
            &[("code", None), ("title", None), ("evidence", None)],
            vec![protected(false)],
        );
        let (review, cell) = w.round();
        assert_eq!(cell, "T1", "asked early, the question does not hold the work");
        let implementing = runs(&w, "I1");
        let answer = Event::Answer {
            question: words.name.clone(),
            version: version(&w, &words.name),
            option,
            why: None,
        };
        let effects = w.on(answer);
        let stopped = effects.contains(&Effect::Stop { run: review });
        let told = (effects.iter()).find_map(|e| match e {
            Effect::Tell { run, telling } if *run == review => Some(telling.versions.clone()),
            _ => None,
        });
        assert!(
            !stopped,
            "the review, an agent's round, is told and not stopped: {effects:?}"
        );
        if option == words.merges {
            assert!(told.is_none(), "the option it recommends tells no round: {effects:?}");
            assert_eq!(w.round(), (review, "T1".to_string()), "the review goes on");
            w.reviews_pass();
            assert_eq!(w.round().1, "M5", "the check follows the reviews");
            assert_eq!(
                (runs(&w, "I1"), runs(&w, "T1")),
                (implementing, 1),
                "no cell runs again"
            );
        } else {
            let versions = told.expect("taking the change back tells the review to hand in what it has");
            w.on(Event::SaidToRound { run: review, versions });
            w.on(Event::Returned {
                run: review,
                came: Came::hands_in(Vec::new()),
                spent: Spent::NOTHING,
            });
            let (run, cell) = w.round();
            assert_eq!(cell, "I1", "the work goes back to the implementation");
            assert_eq!(w.told(run, "I1"), ["i1_questions"]);
        }
    }
}

// Asked early, the question lets the work go on to the review's yes, and the check waits while it stands unanswered;
// the owner's answer letting the change merge runs the check, and no cell before it.
#[test]
fn the_check_waits_for_the_answer_to_an_early_protected_question() {
    let words = protected_words();
    let mut w = W::planned();
    w.hands_in(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        vec![protected(false)],
    );
    w.reviews_pass();
    let Decision::Wait { at, on } = w.decision() else {
        panic!("the work does not wait: {:?}", w.decision());
    };
    assert_eq!(at.as_str(), "M5");
    let unanswered = decide::Condition::Is {
        block: "asked".into(),
        value: "answered".into(),
    };
    assert!(
        on.iter()
            .any(|waited| matches!(waited, Waited::Precondition { on, .. } if *on == unanswered)),
        "{on:?}"
    );
    let implementing = runs(&w, "I1");
    w.on(Event::Answer {
        question: words.name.clone(),
        version: version(&w, &words.name),
        option: words.merges,
        why: None,
    });
    assert_eq!(w.round().1, "M5", "the answer runs the check");
    assert_eq!(runs(&w, "I1"), implementing, "the implementation does not run again");
}

// The owner rules the plan no while the tree's review is judging, as the owner may in a judge's place: the work waits
// for the plan's verdicts before the owner is asked of its choices, and the check, behind that, runs on no move of
// main. The tree's review, whose return could not end that wait, is taken.
#[test]
fn the_check_waits_for_the_reviews_yes_whatever_main_does() {
    let mut w = W::started();
    w.hands_in("S1", &[("place", None)], Vec::new());
    w.hands_in("R0", &[("tree_entries", None)], Vec::new());
    w.hands_in(
        "R1",
        &[
            ("deep_needed", Some("no")),
            ("plan_owner", None),
            ("plan_agent", None),
            ("acceptance", None),
        ],
        Vec::new(),
    );
    w.hands_in("R2", &[], Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.on(wrote("plan_ok", Outsider::Person, Some("no")));
    // While the tree's review judges, the work is busy with its round and waits for no one.
    assert!(matches!(w.decision(), Decision::Busy { .. }), "{:?}", w.decision());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    for _ in 0..3 {
        let Decision::Wait { at, on } = w.decision() else {
            panic!("the work does not wait: {:?}", w.decision());
        };
        assert_eq!(at.as_str(), "Q1");
        // The design review has nothing new to judge again, so the owner's no stands and the owner, who wrote it, can
        // write it again: the wait names both who can make the plan's verdict yes.
        let plan_is_yes = decide::Condition::Is {
            block: "plan_ok".into(),
            value: "yes".into(),
        };
        assert!(
            on.iter().any(|waited| matches!(
                waited,
                Waited::Precondition { on, by }
                    if *on == plan_is_yes
                        && by.contains(&decide::Maker::Owner)
                        && by.contains(&decide::Maker::Cell { cell: "P1".into() })
            )),
            "{on:?}"
        );
        // Main moves, as the watch writes it: the check does not run.
        assert_eq!(w.on(wrote("main", Outsider::Outside, None)), vec![]);
        assert!(
            !(w.work.records.started.iter()).any(|s| s.cell.as_str() == "M5"),
            "the check ran before the review said yes"
        );
    }
}

#[test]
fn the_owners_answer_alone_to_the_checks_question_leads_to_the_merge() {
    let mut w = W::reviewed();
    // The check finds a change to a protected file the owner has not let merge, and asks the owner, in the questions of
    // the implementation, which the flow names for what the engine asks: the work waits there for the answer, the
    // implementation entered for nothing else meanwhile.
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], vec![protected(true)]);
    let Decision::Wait { at, on } = w.decision() else {
        panic!("the work does not wait for the answer: {:?}", w.decision());
    };
    assert_eq!(at.as_str(), "I1");
    assert!(
        on.iter().any(|waited| matches!(waited, Waited::Answer { .. })),
        "{on:?}"
    );
    let version = version(&w, "protected_files");
    // The owner lets the change merge: the implementation is told of the answer and of the failed check, and has nothing
    // to do: what failed was the owner's to decide.
    w.on(Event::Answer {
        question: "protected_files".to_string(),
        version,
        option: 1,
        why: None,
    });
    w.hands_in("I1", &[], Vec::new());
    // The answer runs the check again by itself, which passes now, and the merge follows.
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

/// The question the engine asks of a work whose item holds before its merge, as the check asks it, in the words of
/// `flow/agents/asks.toml`.
fn hold_question() -> (String, Question) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let words = flow::agents::asks(&root)
        .expect("the questions the engine asks are read")
        .hold;
    let question = Question::Asked {
        name: words.name.clone(),
        waits: true,
        recommends: Some(words.merges),
        ask: words.ask.clone(),
        options: (words.options.iter())
            .map(|o| Way {
                does: o.does.clone(),
                follows: o.follows.clone(),
            })
            .collect(),
        about: None,
        reasons: Default::default(),
    };
    (words.name, question)
}

// The check of a work whose item holds before its merge hands in the question alone, with no choice and no check: the
// work waits for the owner at the cell the flow names for what the engine asks, and no cell of an agent runs for it,
// nor the check again. The owner's answer tells that cell once, it having nothing to do, and runs the check, which
// passes, and the merge follows. Fails where the work does not wait for the answer, a cell of an agent runs before the
// answer, or the answer does not lead to the merge.
#[test]
fn a_hold_before_the_merge_waits_for_the_owner_and_the_answer_alone_leads_to_the_merge() {
    let (name, question) = hold_question();
    let mut w = W::reviewed();
    w.hands_in("M5", &[], vec![question]);
    let Decision::Wait { at, on } = w.decision() else {
        panic!("the work does not wait for the answer: {:?}", w.decision());
    };
    assert_eq!(at.as_str(), "I1");
    assert!(
        on.iter().any(|waited| matches!(waited, Waited::Answer { .. })),
        "{on:?}"
    );
    assert_eq!(
        runs(&w, "M5"),
        1,
        "the check does not run again while the question waits"
    );
    let implementing = runs(&w, "I1");
    let version = version(&w, &name);
    w.on(Event::Answer {
        question: name,
        version,
        option: 1,
        why: None,
    });
    // The answer is a version of the questions of the cell the flow names for what the engine asks, which that cell
    // watches: it is told of it once, has nothing to do, and the check follows.
    assert_eq!(w.round().1, "I1", "the cell the question is in is told of the answer");
    w.hands_in("I1", &[], Vec::new());
    assert_eq!(
        runs(&w, "I1"),
        implementing + 1,
        "one round of it, for the answer alone"
    );
    assert_eq!(w.round().1, "M5", "the answer runs the check");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// Reference: acceptance 6 and decision a-question-says-whether-its-cell-waits. A work waiting for the owner's answer to
// the hold before its merge does not begin the check when main moves: the look at whether it merges runs, the check does
// not, the question stays unanswered, and once the owner answers the check runs on the new main and the merge follows.
// Fails where main moving, or the look that follows it, runs the check, and so builds and tests for a work the owner has
// not let merge.
#[test]
fn main_moving_while_the_hold_before_the_merge_waits_does_not_run_the_check_before_the_answer() {
    let (name, question) = hold_question();
    let mut w = W::reviewed();
    w.hands_in("M5", &[], vec![question]);
    w.on(wrote("main", Outsider::Outside, None));
    w.looks();
    let Decision::Wait { at, .. } = w.decision() else {
        panic!("the work does not wait for the answer: {:?}", w.decision());
    };
    assert_eq!(at.as_str(), "I1");
    assert_eq!(runs(&w, "M5"), 1, "the check ran while the hold waited");
    let version = version(&w, &name);
    w.on(Event::Answer {
        question: name,
        version,
        option: 1,
        why: None,
    });
    w.hands_in("I1", &[], Vec::new());
    w.looks();
    assert_eq!(w.round().1, "M5", "the answer runs the check");
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// Reference: acceptance 7 and the item's words (#915): cancelling a held work merges nothing. The work waits for the
// owner's answer to the hold, is cancelled, and ends as cancelled with neither the merge request nor the merge run.
// Fails where a cancel at the hold lets the work go on to the merge, or leaves it open.
#[test]
fn cancelling_a_work_that_waits_at_the_hold_before_its_merge_ends_it_with_nothing_merged() {
    let (_, question) = hold_question();
    let mut w = W::reviewed();
    w.hands_in("M5", &[], vec![question]);
    w.on(Event::Cancelled { why: None });
    assert_eq!(w.decision(), Decision::Ended(End::Cancelled));
    assert_eq!(runs(&w, "M5"), 1);
    assert_eq!(runs(&w, "M6"), 0, "the merge request was made for a cancelled work");
    assert_eq!(runs(&w, "M7"), 0, "a cancelled work merged");
}

/// The work from its start to a check held for main: what fails also fails on main, so the work waits for main with the
/// check's run and its choice, and not for the owner.
fn held_for_main() -> W {
    let mut w = W::reviewed();
    let (run, cell) = w.round();
    assert_eq!(cell, "M5");
    let held = engine::Handed {
        block: "checked".into(),
        content: "It did not pass, and what fails also fails on main.".to_string(),
        matters: true,
        value: Some("no".to_string()),
    };
    let came = engine::Came {
        waits_for: Some("main".into()),
        ..engine::Came::hands_in(vec![held])
    };
    w.on(Event::Returned {
        run,
        came,
        spent: engine::Spent::NOTHING,
    });
    let outside = Waited::Outside {
        source: "main".to_string(),
        run,
        block: "checked".into(),
    };
    assert_eq!(
        w.decision(),
        Decision::Wait {
            at: "M6".into(),
            on: vec![outside]
        }
    );
    w
}

// A check held because what fails also fails on main says that what it wrote waits for main: the work waits for main,
// with the check's run and its choice, and not for the owner; main moving runs the check again, after the look at
// whether the work merges into the new main, which finds nothing here.
#[test]
fn a_check_held_for_main_has_the_work_wait_for_main_until_main_moves() {
    let mut w = held_for_main();
    w.on(wrote("main", Outsider::Outside, None));
    assert_eq!(w.round().1, "I2", "the look at whether the work merges comes first");
    w.hands_in("I2", &[], Vec::new());
    assert_eq!(w.round().1, "M5");
}

// A work that waits for the check, here held for main, learns that main moved into a conflict with it before the check
// runs again: the look at whether the work merges tells the implementation, which mends it, and the reviews and the
// check follow its new head. A look that then finds nothing hands in nothing, and runs the implementation no more.
#[test]
fn main_moving_into_a_conflict_sends_a_work_waiting_for_main_back_to_the_implementation_and_a_clean_look_does_not() {
    let mut w = held_for_main();
    w.finds_nothing = false;
    w.on(wrote("main", Outsider::Outside, None));
    assert_eq!(w.round().1, "I2");
    w.hands_in("I2", &[("mergeable_found", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1", "the conflict goes to the implementation, not to the check");
    assert_eq!(w.told(run, "I1"), ["mergeable_found"]);
    assert_eq!(
        runs(&w, "M5"),
        1,
        "the check does not run on a branch that does not merge"
    );
    w.commits("I1", &[], &[("head", "c2")]);
    assert_eq!(w.round().1, "I2", "the new head is looked at before the reviews");
    w.hands_in("I2", &[], Vec::new());
    assert_eq!(
        w.round().1,
        "T1",
        "a look that finds nothing hands in nothing: the implementation is not run again for it"
    );
    assert_eq!(runs(&w, "I1"), 2);
}

// Where another work of the project holds the turn, the check waits for it, and the look at whether the work merges,
// which takes none, goes on: main moving into a conflict is told to the implementation at once, the check does not
// begin, and the work never has the turn. Taken in a room where it is not the work's turn.
#[test]
fn main_moving_into_a_conflict_is_looked_at_while_the_check_waits_for_the_turn_another_work_holds() {
    let mut w = W::planned();
    // Another work of the project, the second, holds the turn, and has since the work began to want it.
    let theirs = TurnWait { holder: 2, since: 700 };
    w.room = Room {
        turn: Some(theirs),
        ..Room::FREE
    };
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.reviews_pass();
    let waits_for_the_turn = Decision::Wait {
        at: "M5".into(),
        on: vec![Waited::Turn(theirs)],
    };
    assert_eq!(
        w.decision(),
        waits_for_the_turn,
        "the check waits for the turn it does not have"
    );
    assert_eq!(runs(&w, "M5"), 0);
    w.finds_nothing = false;
    w.on(wrote("main", Outsider::Outside, None));
    assert_eq!(
        w.round().1,
        "I2",
        "the look takes no turn, so it runs while the check waits for one"
    );
    w.hands_in("I2", &[("mergeable_found", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1", "the conflict goes to the implementation");
    assert_eq!(w.told(run, "I1"), ["mergeable_found"]);
    w.commits("I1", &[], &[("head", "c2")]);
    assert_eq!(w.round().1, "I2", "the new head is looked at before the reviews");
    w.hands_in("I2", &[], Vec::new());
    w.reviews_pass();
    assert_eq!(
        w.decision(),
        waits_for_the_turn,
        "the work still waits for the turn, which it never had"
    );
    assert_eq!(runs(&w, "M5"), 0, "the check has not begun");
}

// The look is for the implementation's change: it runs once the plan passed its reviews, not before, whatever main does.
#[test]
fn the_look_at_whether_the_work_merges_does_not_run_before_the_plan_has_passed_its_reviews() {
    let mut w = W::started();
    w.finds_nothing = false;
    w.hands_in("S1", &[("place", None)], Vec::new());
    w.hands_in("R0", &[("tree_entries", None)], Vec::new());
    w.on(wrote("main", Outsider::Outside, None));
    assert_eq!(w.round().1, "R1");
    assert_eq!(runs(&w, "I2"), 0);
    let mut w = W::passed_plan();
    w.finds_nothing = false;
    w.on(wrote("main", Outsider::Outside, None));
    assert_eq!(
        w.round().1,
        "Q1",
        "the owner's choices are before the implementation and the look"
    );
    assert_eq!(runs(&w, "I2"), 0);
    let mut w = W::planned();
    w.finds_nothing = false;
    w.on(wrote("main", Outsider::Outside, None));
    assert_eq!(w.round().1, "I1", "the implementation is before the look");
    assert_eq!(runs(&w, "I2"), 0);
}

// The check before a work's turn hands in its failure as `check`, which runs the implementation as the check before the
// merge does. Fails where the implementation does not run, or is not told the check.
#[test]
fn a_failure_of_the_check_before_the_turn_runs_the_implementation() {
    let mut w = W::planned();
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    w.on(wrote("precheck", Outsider::Outside, None));
    w.reviews_pass();
    assert_eq!(w.round().1, "M4");
    w.hands_in("M4", &[("precheck_run", Some("red")), ("check", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    assert_eq!(w.told(run, "I1"), ["check"]);
}

fn before_reach() -> W {
    let mut w = W::planned();
    w.on(wrote("reach_declaration", Outsider::Outside, None));
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    assert_eq!(w.round().1, "I4");
    w
}

fn replay(w: &W, expected: &str) {
    let started = w.work.records.started_of(w.round().0).unwrap();
    let at = started.at;
    if matches!(expected, "I4" | "T6") {
        for name in ["head", "reach_declaration"] {
            let id = BlockId::from(name);
            assert_eq!(
                started.basis[&id].unwrap(),
                decide::latest_version(&w.work.records, &id, None).unwrap()
            );
        }
    }
    let next = decide::decide_before(&w.flow.flow, &w.work.records, w.room, Some(at));
    assert!(
        matches!(&next, Decision::Run {cell, ..} if cell.as_str() == expected),
        "{next:?}"
    );
}

#[test]
fn a_failed_reach_returns_to_the_engineer_and_the_pass_on_the_fix_counts_after_review() {
    let mut w = before_reach();
    replay(&w, "I4");
    w.hands_in("I4", &[("reach_failed", None)], Vec::new());
    let run = w.round().0;
    assert_eq!(w.told(run, "I1"), ["reach_failed"]);
    let effects = w.returns("I1", &["reach_failed"], &[("evidence", None)]);
    assert!(sent_back(&effects, run).is_some());
    w.commits("I1", &[], &[("head", "c2")]);
    w.hands_in("I4", &[], Vec::new());
    w.reviews_pass();
    assert_eq!(w.round().1, "M5");
    replay(&w, "M5");
}

#[test]
fn a_fix_in_review_gets_its_reach_check_only_after_the_reviews() {
    let mut w = before_reach();
    w.hands_in("I4", &[], Vec::new());
    w.hands_in("T1", &[("review", None), ("review_ok", Some("no"))], Vec::new());
    w.commits("I1", &[("review", None)], &[("head", "c2")]);
    w.reviews_pass();
    replay(&w, "T6");
    w.hands_in("T6", &[], Vec::new());
    assert_eq!(w.round().1, "M5");
}

#[test]
fn a_new_reach_declaration_also_needs_a_pass_on_the_reviewed_head() {
    let mut w = before_reach();
    w.hands_in("I4", &[], Vec::new());
    w.on(wrote("reach_declaration", Outsider::Outside, None));
    w.reviews_pass();
    w.hands_in("T6", &[("reach_failed", None)], Vec::new());
    assert_eq!(w.round().1, "I1");
    w.commits("I1", &[], &[("head", "c3")]);
    w.reviews_pass();
    w.hands_in("T6", &[], Vec::new());
    assert_eq!(w.round().1, "M5");
}

#[test]
fn a_head_changed_after_reviews_needs_a_new_reach_pass_before_merge() {
    let mut w = before_reach();
    w.hands_in("I4", &[], Vec::new());
    w.reviews_pass();
    w.hands_in("M5", &[("checked", Some("no")), ("check", None)], Vec::new());
    w.commits("I1", &[], &[("head", "c2")]);
    w.reviews_pass();
    replay(&w, "T6");
    w.hands_in("T6", &[], Vec::new());
    assert_eq!(w.round().1, "M5");
}

#[test]
fn a_batch_work_is_reviewed_before_entry_and_recalled_to_its_writer() {
    let mut w = W::planned();
    w.on(wrote("merge_mode", Outsider::Outside, Some("batches")));
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c1")],
    );
    w.reviews_pass();
    w.hands_in("E1", &[("admission", Some("conflict")), ("check", None)], vec![]);
    w.commits("I1", &[], &[("head", "c2")]);
    w.reviews_pass();
    w.hands_in("E1", &[("admission", Some("yes"))], vec![]);
    assert!(matches!(w.decision(),Decision::Wait{at,..}if at.as_str()=="M7"));
    w.on(wrote("completion_hold", Outsider::Outside, None));
    assert_eq!(w.round().1, "E1");
    w.hands_in("E1", &[("admission", Some("yes"))], vec![]);
    w.on(wrote("batch_return", Outsider::Outside, None));
    assert_eq!(w.round().1, "I1");
}

#[test]
fn entry_follows_the_reach_pass_on_the_reviewed_head_and_current_declaration() {
    let mut w = before_reach();
    w.on(wrote("merge_mode", Outsider::Outside, Some("batches")));
    w.hands_in("I4", &[], vec![]);
    w.hands_in("T1", &[("review", None), ("review_ok", Some("no"))], vec![]);
    w.commits("I1", &[("review", None)], &[("head", "c2")]);
    w.reviews_pass();
    replay(&w, "T6");
    w.hands_in("T6", &[("reach_failed", None)], vec![]);
    w.commits("I1", &[], &[("head", "c3")]);
    w.reviews_pass();
    replay(&w, "T6");
    w.hands_in("T6", &[], vec![]);
    w.hands_in("E1", &[("admission", Some("yes"))], vec![]);
    w.on(wrote("reach_declaration", Outsider::Outside, None));
    replay(&w, "T6");
    w.hands_in("T6", &[], vec![]);
    assert_eq!(w.round().1, "E1");
}

#[test]
fn entry_reuses_the_pass_before_review_when_the_head_and_declaration_stand() {
    let mut w = before_reach();
    w.on(wrote("merge_mode", Outsider::Outside, Some("batches")));
    w.hands_in("I4", &[], vec![]);
    w.reviews_pass();
    assert_eq!(w.round().1, "E1");
}
