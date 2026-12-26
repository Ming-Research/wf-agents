//! Answering an act: a return that deals with what an act of the engine's after its cell wrote leaves new what runs
//! that act, by what it writes or what it committed, finds something new to the act already, or has a question stand
//! unanswered where an answer runs the act; else it is sent back, since the act reads no words and would never run
//! again.

use super::*;

/// The cell, run by the request and by the check, which an act after it writes and which runs again on the work's head
/// and, where `question`, on the questions' standing; it may ask the owner. Nothing that runs the check is new to it.
fn answering(question: bool) -> Spec {
    let mut runs: Vec<BlockId> = vec!["head".into()];
    if question {
        runs.push("asked".into());
    }
    let s = spec();
    let answer = Answer {
        runs,
        question,
        new: false,
    };
    Spec {
        told: Told {
            ran_by: vec!["request".into(), "check".into()],
            ..s.told
        },
        answered_by: BTreeMap::from([("check".into(), answer)]),
        ..s
    }
}

/// A round whose return dealt with these, wrote these, committed these and asked these questions.
fn answer(dealt_with: &[&str], writes: Vec<Write>, read: &[&str], questions: Vec<Asking>) -> Round {
    Round {
        returned: Some(Return::Came {
            dealt_with: dealt_with.iter().map(|&b| b.into()).collect(),
            writes,
            calls: 0,
            found: vec![],
            waits: false,
            questions,
            read: read.iter().map(|&b| b.into()).collect(),
            seen: Vec::new(),
            waits_for_questions: None,
        }),
        sent_back: Vec::new(),
    }
}

/// A round whose return dealt with these and wrote and committed nothing, and whose carrier saw these blocks of the
/// branch hold new, which it did not read as another cell's wait for results kept it from.
fn answer_seen(dealt_with: &[&str], seen: &[&str]) -> Round {
    let mut round = answer(dealt_with, vec![], &[], vec![]);
    if let Some(Return::Came { seen: said, .. }) = &mut round.returned {
        *said = seen.iter().map(|&b| b.into()).collect();
    }
    round
}

/// A question the return asks, or withdraws.
fn asking(name: &str, withdrawn: bool) -> Asking {
    Asking {
        name: name.to_string(),
        withdrawn,
        waits: false,
    }
}

/// What a return that deals with the check and leaves new nothing that runs it is sent back for, the blocks that run it
/// being these.
fn unanswered(runs: &[&str]) -> Vec<Unmet> {
    vec![Unmet::Unanswered {
        block: "check".into(),
        runs: runs.iter().map(|&b| b.into()).collect(),
    }]
}

fn finish_with(dealt_with: &[&str], writes: Vec<Write>) -> Step {
    Step::Finish {
        dealt_with: dealt_with.iter().map(|&b| b.into()).collect(),
        writes,
    }
}

#[test]
fn a_return_that_answers_the_check_with_nothing_new_is_sent_back() {
    let round = answer(&["request", "check"], vec![prose("plan")], &[], vec![]);
    let unmet = unanswered(&["head", "asked"]);
    assert_eq!(step(vec![round], &answering(true)), send_back(unmet));
}

#[test]
fn a_return_that_answers_the_check_with_a_new_head_finishes_the_run_writing_the_head_after_its_own_blocks() {
    let round = answer(&["request", "check"], vec![prose("plan")], &["head"], vec![]);
    let writes = vec![prose("plan"), prose("head")];
    assert_eq!(
        step(vec![round], &answering(true)),
        finish_with(&["request", "check"], writes)
    );
}

#[test]
fn a_return_that_answers_the_check_with_a_question_finishes_the_run_where_an_answer_runs_the_check() {
    let round = || answer(&["check"], vec![], &[], vec![asking("not_this_change", false)]);
    assert_eq!(step(vec![round()], &answering(true)), finish_with(&["check"], vec![]));
    let unmet = unanswered(&["head"]);
    assert_eq!(step(vec![round()], &answering(false)), send_back(unmet));
}

#[test]
fn a_question_of_the_cell_that_still_stands_answers_the_check_and_one_withdrawn_does_not() {
    let mut s = answering(true);
    s.told.questions = BTreeMap::from([(
        "not_this_change".to_string(),
        Asked {
            own: true,
            of_line: true,
            stands: true,
            unanswered: true,
        },
    )]);
    let standing = answer(&["check"], vec![], &[], vec![]);
    assert_eq!(step(vec![standing], &s), finish_with(&["check"], vec![]));
    let withdrawn = answer(&["check"], vec![], &[], vec![asking("not_this_change", true)]);
    let unmet = unanswered(&["head", "asked"]);
    assert_eq!(step(vec![withdrawn], &s), send_back(unmet));
}

// An answered question that still stands has no answer to come, which is what would run the check again, whichever
// cell asked it.
#[test]
fn a_question_answered_that_still_stands_does_not_answer_the_check() {
    for own in [true, false] {
        let mut s = answering(true);
        let answered = Asked {
            own,
            of_line: own,
            stands: true,
            unanswered: false,
        };
        s.told.questions = BTreeMap::from([("which".to_string(), answered)]);
        let round = answer(&["check"], vec![], &[], vec![]);
        let unmet = unanswered(&["head", "asked"]);
        assert_eq!(step(vec![round], &s), send_back(unmet), "its own: {own}");
    }
}

// What is new to the check already runs it again whatever the return leaves, as an answer the owner gave to the
// cell's own question since the check last ran does, whether or not the questions' standing runs the check.
#[test]
fn what_is_new_to_the_check_already_answers_it() {
    for question in [true, false] {
        let mut s = answering(question);
        if let Some(answer) = s.answered_by.get_mut(&BlockId::from("check")) {
            answer.new = true;
        }
        let round = answer(&["check"], vec![], &[], vec![]);
        let finish = finish_with(&["check"], vec![]);
        assert_eq!(step(vec![round], &s), finish, "the questions run it: {question}");
    }
}

// The answer to come of another cell's question runs the check as well.
#[test]
fn a_question_of_another_cell_that_stands_unanswered_answers_the_check() {
    let mut s = answering(true);
    let unanswered = Asked {
        own: false,
        of_line: false,
        stands: true,
        unanswered: true,
    };
    s.told.questions = BTreeMap::from([("which".to_string(), unanswered)]);
    let round = answer(&["check"], vec![], &[], vec![]);
    assert_eq!(step(vec![round], &s), finish_with(&["check"], vec![]));
}

#[test]
fn a_return_that_leaves_the_check_undealt_with_is_not_held_to_answer_it() {
    let round = answer(&["request"], vec![prose("plan")], &[], vec![]);
    assert_eq!(
        step(vec![round], &answering(true)),
        finish_with(&["request"], vec![prose("plan")])
    );
}

#[test]
fn a_block_committed_that_does_not_run_the_act_does_not_answer_it() {
    let round = answer(&["check"], vec![], &["tree"], vec![]);
    let unmet = unanswered(&["head", "asked"]);
    assert_eq!(step(vec![round], &answering(true)), send_back(unmet));
}

#[test]
fn a_round_told_to_hand_in_what_it_has_that_answers_the_check_with_nothing_new_is_still_sent_back() {
    let mut s = answering(true);
    s.told.hurried = true;
    let round = answer(&["request", "check"], vec![prose("plan")], &[], vec![]);
    let unmet = unanswered(&["head", "asked"]);
    assert_eq!(step(vec![round], &s), send_back(unmet));
}

// While another cell waits for results the carrier reads none of the branch: what it saw the branch hold new answers the
// check, and is no version, so the run writes none of it. The waiting cell's run hands the head in as it ends, which
// runs the check.
#[test]
fn a_head_seen_new_and_not_read_answers_the_check_and_is_not_written() {
    let round = answer_seen(&["check"], &["head"]);
    assert_eq!(step(vec![round], &answering(true)), finish_with(&["check"], vec![]));
}

#[test]
fn a_block_seen_new_that_does_not_run_the_act_does_not_answer_it() {
    let round = answer_seen(&["check"], &["tree"]);
    let unmet = unanswered(&["head", "asked"]);
    assert_eq!(step(vec![round], &answering(true)), send_back(unmet));
}

// What the return writes as changing nothing in meaning has no part in whether its commit answers the check: the head
// the round committed is written beside its blocks whatever they say of themselves.
#[test]
fn a_commit_answers_the_check_whatever_the_blocks_the_return_wrote_say_of_their_meaning() {
    let unchanged = Write {
        block: "plan".into(),
        meaning_unchanged: true,
        empty: false,
        value: None,
    };
    let round = answer(&["request", "check"], vec![unchanged.clone()], &["head"], vec![]);
    let writes = vec![unchanged, prose("head")];
    assert_eq!(
        step(vec![round], &answering(true)),
        finish_with(&["request", "check"], writes)
    );
}

// What the carrier saw of the branch at a return's end is that return's own, as what it read is: the carrier looks for
// what the run dealt with, which a return that completes one sent back deals with beside its own, so the head seen
// answers the check for the return that sees it; and where that return saw nothing, the sight of the return before is
// not carried in its place. Reference: the doc of `fold` in `decide::run` ("what stood of a return sent back is carried
// into the next") for what is carried, which is what the return said and not what the branch held then.
#[test]
fn what_the_branch_held_at_the_end_of_the_return_that_completes_one_sent_back_answers_the_check() {
    let sent_back_for_the_form = || Round {
        sent_back: vec![Unmet::TreeForm {
            lines: vec!["a line is not in the form".to_string()],
        }],
        ..answer_seen(&["check"], &["head"])
    };
    let sees_the_head = answer_seen(&[], &["head"]);
    assert_eq!(
        step(vec![sent_back_for_the_form(), sees_the_head], &answering(true)),
        finish_with(&["check"], vec![])
    );
    let sees_nothing = answer(&[], vec![], &[], vec![]);
    assert_eq!(
        step(vec![sent_back_for_the_form(), sees_nothing], &answering(true)),
        send_back(unanswered(&["head", "asked"]))
    );
}
