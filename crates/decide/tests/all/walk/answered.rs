//! A named test of an answer (decision a-test-may-wait-for-the-owners-answer-about-what-it-reads): it holds where the
//! latest version of the question it names, asked by the cell it names after the latest version of what it reads,
//! stands and is answered with the option it names; and not where that version has no answer, has another option,
//! or was asked before the latest version of what it reads.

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

/// A drafting cell, which a change runs and which writes the proposal and asks the owner about it; the act that adopts
/// a proposal the owner said to follow, which requires the test and which only the proposal runs; and a cell that keeps
/// by the rules. The drafting cell ran once, and asked `follow` about its proposal, waiting for the answer or not.
/// Returns the question's version.
fn drafted(waits: bool) -> (World, Seq) {
    let cells = vec![
        cell(
            "draft",
            &["change", "draft_questions"],
            &["proposal", "draft_questions"],
        ),
        requiring("followed", cell("adopt", &["proposal"], &["rules"])),
        cell("keep", &["rules"], &[]),
    ];
    let tests = BTreeMap::from([(TestName::from("followed"), followed())]);
    let mut w = World::with_tests(cells, tests);
    w.written_by_cells("proposal");
    w.answering("draft_questions");
    w.person_writes("change");
    w.run("draft", &[("proposal", Matters)]);
    let version = w.questions("draft", "follow", waits);
    (w, version)
}

/// The wait before the act for the owner's answer, a version of the drafting cell's questions, or for that cell.
fn waits_for_the_answer() -> Decision {
    let answer = Maker::Outside {
        source: "answer".to_string(),
    };
    wait("adopt", vec![precondition("followed", vec![answer, by_cell("draft")])])
}

/// Whether the walk runs the act next.
fn adopts(w: &World) -> bool {
    matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "adopt")
}

// Fails before the test of an answer: the walk has no such kind.
#[test]
fn an_answer_with_the_option_to_the_question_asked_about_the_latest_version_lets_the_cell_run_on_what_it_watches() {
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
    assert!(adopts(&w), "{:?}", w.decide());
}

#[test]
fn a_question_with_no_answer_keeps_the_test_from_holding_and_the_work_waits_for_the_owner() {
    // A question the drafting cell does not wait for lets the work past that cell: the test holds it before the act.
    let (w, _) = drafted(false);
    assert_eq!(w.decide(), waits_for_the_answer());
}

#[test]
fn an_answer_with_another_option_keeps_the_test_from_holding() {
    let (mut w, version) = drafted(true);
    w.answers("follow", version, 2);
    assert_eq!(w.decide(), waits_for_the_answer());
    // The owner's later answer to the same version, with the option, is the one that stands.
    w.answers("follow", version, 1);
    assert!(adopts(&w), "{:?}", w.decide());
}

#[test]
fn an_answer_to_a_version_of_the_question_asked_before_a_later_proposal_holds_nothing_until_it_is_asked_anew() {
    let (mut w, version) = drafted(true);
    w.answers("follow", version, 1);
    // The change runs the drafting cell again, which writes a new proposal and asks nothing: the answer was about the
    // proposal before, and only the drafting cell can ask about this one, which has nothing new to run it.
    w.person_writes("change");
    w.run("draft", &[("proposal", Matters)]);
    assert_eq!(
        w.decide(),
        stalled("adopt", &["followed"], &[("draft", Unrun::NothingNew)])
    );
    // Asked anew about it, the question has no answer at that version.
    let anew = w.questions("draft", "follow", false);
    assert_eq!(w.decide(), waits_for_the_answer());
    // The answer to the earlier version answers it no more.
    w.answers("follow", version, 1);
    assert_eq!(w.decide(), waits_for_the_answer());
    w.answers("follow", anew, 1);
    assert!(adopts(&w), "{:?}", w.decide());
}

#[test]
fn a_question_asked_anew_about_the_same_proposal_needs_the_answer_again() {
    let (mut w, version) = drafted(false);
    w.answers("follow", version, 1);
    assert!(adopts(&w));
    w.questions("draft", "follow", false);
    assert_eq!(w.decide(), waits_for_the_answer());
}

#[test]
fn a_question_withdrawn_holds_no_answer_for_the_test() {
    let (mut w, version) = drafted(false);
    w.answers("follow", version, 1);
    w.withdraws("draft", "follow");
    assert_eq!(
        w.decide(),
        stalled("adopt", &["followed"], &[("draft", Unrun::NothingNew)])
    );
}

#[test]
fn a_proposal_never_written_keeps_the_test_from_holding_whatever_the_question() {
    let cells = vec![
        cell(
            "draft",
            &["change", "draft_questions"],
            &["proposal", "draft_questions"],
        ),
        requiring("followed", cell("adopt", &["change"], &["rules"])),
        cell("keep", &["rules"], &[]),
    ];
    let tests = BTreeMap::from([(TestName::from("followed"), followed())]);
    let mut w = World::with_tests(cells, tests);
    w.written_by_cells("proposal");
    w.answering("draft_questions");
    w.person_writes("change");
    w.run("draft", &[]);
    let version = w.questions("draft", "follow", false);
    w.answers("follow", version, 1);
    // The act is run by the change here, which is new to it; the drafting cell wrote no proposal for it to follow.
    assert_eq!(
        w.decide(),
        stalled("adopt", &["followed"], &[("draft", Unrun::NothingNew)])
    );
}
