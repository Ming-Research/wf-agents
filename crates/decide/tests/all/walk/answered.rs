//! A named test of an answer, as a cell's condition: it holds where the latest version of the question it names, asked
//! by the cell it names after the latest version of what it reads, stands and is answered with the option it names;
//! and not where that version has no answer, has another option, or was asked before the latest version of what it
//! reads. While it does not hold, its cell is passed, and the cells after it go on.

use decide::{Answer, Test, TestKind, TestName};

use super::*;

/// The owner said to follow the latest proposal: the question `follow` of the drafting cell, about the proposal,
/// answered with its first option.
fn followed() -> Test {
    Test {
        kind: TestKind::Answered,
        reads: vec!["proposal".into()],
        is: None,
        answer: Some(Answer {
            question: "follow".to_string(),
            cell: "draft".into(),
            questions: "draft_questions".into(),
            option: 1,
        }),
    }
}

/// A drafting cell, which a change and its own questions run, the owner's answers being versions of them, and which
/// writes the proposal and asks the owner about it; the act that adopts a proposal the owner said to follow, which the
/// proposal runs where the test holds, its condition; a cell that keeps by the rules and by what happens, which a
/// source outside the work writes; and a last cell, which only the closing of the work runs, which no test writes, so
/// that the work does not end once the cell before it has run.
fn adopting() -> World {
    let cells = vec![
        cell(
            "draft",
            &["change", "draft_questions"],
            &["proposal", "draft_questions"],
        ),
        on_test("followed", cell("adopt", &["proposal"], &["rules"])),
        cell("keep", &["rules", "events"], &[]),
        cell("end", &["closing"], &[]),
    ];
    let tests = BTreeMap::from([(TestName::from("followed"), followed())]);
    let mut w = World::with_tests(cells, tests);
    w.written_by_cells("proposal");
    w.answering("draft_questions");
    w.written_outside("events", "happened");
    w.written_outside("closing", "closing");
    w
}

/// The drafting cell ran once for a change, and asked `follow` about its proposal, waiting for the answer or not.
/// Returns the question's version.
fn drafted(waits: bool) -> (World, Seq) {
    let mut w = adopting();
    w.person_writes("change");
    w.run("draft", &[("proposal", Matters)]);
    let version = w.questions("draft", "follow", waits);
    (w, version)
}

/// Whether the test holds now: the act's cell applies.
fn holds(w: &World) -> bool {
    decide::applies(&w.flow, &w.records, &"adopt".into())
}

/// The cell the walk runs next.
fn next_run(w: &World) -> String {
    reasons(&w.decide()).0
}

// Fails before the test of an answer: the walk has no such kind.
#[test]
fn an_answer_with_the_option_to_the_question_asked_about_the_latest_version_runs_the_cell_on_what_it_watches() {
    let (mut w, version) = drafted(true);
    assert_eq!(
        w.decide(),
        wait(
            "draft",
            vec![Waited::Answer {
                question: "follow".to_string()
            }]
        )
    );
    // The answer alone makes the test hold: the act is run by the proposal, new to it since it was written, and does
    // not watch the questions.
    w.answers("follow", version, 1);
    assert!(holds(&w));
    assert_eq!(next_run(&w), "adopt");
}

#[test]
fn a_question_with_no_answer_or_another_option_passes_the_cell_until_the_owner_answers_with_the_option() {
    // A question the drafting cell does not wait for lets the work past that cell.
    let (mut w, version) = drafted(false);
    assert!(!holds(&w));
    w.answers("follow", version, 2);
    assert!(!holds(&w));
    // The owner's later answer to the same version, with the option, is the one that stands.
    w.answers("follow", version, 1);
    assert!(holds(&w));
    assert_eq!(next_run(&w), "adopt");
}

#[test]
fn an_answer_to_a_version_of_the_question_asked_before_a_later_proposal_holds_nothing_until_it_is_asked_anew() {
    let (mut w, version) = drafted(true);
    w.answers("follow", version, 1);
    // The change runs the drafting cell again, which writes a new proposal and asks nothing: the answer was about the
    // proposal before.
    w.person_writes("change");
    w.run("draft", &[("proposal", Matters)]);
    assert!(!holds(&w));
    // Asked anew about it, the question has no answer at that version, and the answer to the earlier version answers it
    // no more.
    let anew = w.questions("draft", "follow", false);
    assert!(!holds(&w));
    w.answers("follow", version, 1);
    assert!(!holds(&w));
    w.answers("follow", anew, 1);
    assert_eq!(next_run(&w), "adopt");
}

#[test]
fn a_question_asked_anew_about_the_same_proposal_needs_the_answer_again() {
    let (mut w, version) = drafted(false);
    w.answers("follow", version, 1);
    assert!(holds(&w));
    w.questions("draft", "follow", false);
    assert!(!holds(&w));
}

#[test]
fn a_question_withdrawn_holds_no_answer_for_the_test() {
    let (mut w, version) = drafted(false);
    w.answers("follow", version, 1);
    w.withdraws("draft", "follow");
    assert!(!holds(&w));
}

#[test]
fn a_proposal_never_written_keeps_the_test_from_holding_whatever_the_question() {
    let mut w = adopting();
    w.person_writes("change");
    w.run("draft", &[]);
    let version = w.questions("draft", "follow", false);
    w.answers("follow", version, 1);
    assert!(!holds(&w));
}

// The cell the test passes holds back no cell after it: the one that keeps by the rules runs while there is no
// proposal, and while the proposal is answered not to follow, the drafting cell running first for that answer. Only the
// question the drafting cell waits for holds the work, at that cell.
#[test]
fn a_later_cell_runs_while_no_proposal_exists_and_while_the_proposal_is_answered_not_to_follow() {
    let mut w = adopting();
    w.outside_writes("events");
    assert_eq!(next_run(&w), "keep", "with no proposal, the act's cell is passed");
    w.run("keep", &[]);
    w.person_writes("change");
    w.run("draft", &[("proposal", Matters)]);
    let version = w.questions("draft", "follow", true);
    w.outside_writes("events");
    assert_eq!(
        w.decide(),
        wait(
            "draft",
            vec![Waited::Answer {
                question: "follow".to_string()
            }]
        ),
        "the question the drafting cell waits for holds the work there"
    );
    // The owner answers not to follow: the answer, a version of the drafting cell's questions, runs that cell first.
    w.answers("follow", version, 2);
    w.outside_writes("draft_questions");
    assert_eq!(next_run(&w), "draft");
    // It hands in nothing: the act's cell is passed, and the later cell runs for what happened.
    w.run("draft", &[]);
    assert!(!holds(&w));
    assert_eq!(next_run(&w), "keep");
}
