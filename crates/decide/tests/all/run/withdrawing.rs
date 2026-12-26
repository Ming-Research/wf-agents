//! A cell withdraws only a question of its own that stands and that the owner has not answered at its latest version:
//! what the owner settled by answering is not for the cell to take back.

use super::*;

/// A round that handed in the plan and withdrew this question.
fn withdrawing(name: &str) -> Round {
    Round {
        returned: Some(Return::Came {
            dealt_with: vec!["request".into(), "opinions".into()],
            writes: vec![prose("plan")],
            calls: 0,
            found: vec![],
            waits: false,
            questions: vec![Asking {
                name: name.to_string(),
                withdrawn: true,
                waits: false,
            }],
            read: Vec::new(),
            seen: Vec::new(),
            waits_for_questions: None,
        }),
        sent_back: Vec::new(),
    }
}

/// The spec, where the work has this question as the cell stands to it.
fn with_question(own: bool, stands: bool, unanswered: bool) -> Spec {
    let mut s = spec();
    s.told.questions = BTreeMap::from([(
        "which".to_string(),
        Asked {
            own,
            of_line: own,
            stands,
            unanswered,
        },
    )]);
    s
}

#[test]
fn a_question_of_the_cell_that_stands_answered_is_not_withdrawn() {
    let s = with_question(true, true, false);
    let unmet = vec![Unmet::QuestionAnswered { name: "which".into() }];
    assert_eq!(step(vec![withdrawing("which")], &s), send_back(unmet));
}

#[test]
fn a_question_of_the_cell_that_stands_with_no_answer_to_its_latest_version_is_withdrawn() {
    // An answer to an earlier version answers it no more: the walk gives such a question as unanswered.
    let s = with_question(true, true, true);
    assert_eq!(step(vec![withdrawing("which")], &s), finish(vec![prose("plan")]));
}

#[test]
fn a_question_already_withdrawn_is_said_not_to_stand_and_not_to_be_answered() {
    // Whatever answer it kept, a question that no longer stands is said only not to stand.
    let s = with_question(true, false, false);
    let unmet = vec![Unmet::NoSuchQuestion { name: "which".into() }];
    assert_eq!(step(vec![withdrawing("which")], &s), send_back(unmet));
}

#[test]
fn an_answered_question_of_another_cell_is_said_to_be_taken_and_not_to_be_answered() {
    let s = with_question(false, true, false);
    let unmet = vec![Unmet::QuestionTaken { name: "which".into() }];
    assert_eq!(step(vec![withdrawing("which")], &s), send_back(unmet));
}
