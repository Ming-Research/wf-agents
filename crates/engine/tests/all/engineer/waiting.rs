//! A return that names the questions its cell waits for (decision a-question-says-whether-its-cell-waits), on single
//! works of the engineer's flow: a reviewer's point that only the owner's answer to another cell's question settles
//! holds the work at the cell that says so, where before the two cells passed it back and forth.

use decide::run::Unmet;
use decide::{Decision, Waited};
use engine::spoken::To;
use engine::{Ask, Came, Effect, Event, Given, Spent};

use super::asking::{answers, choice};
use super::single::W;

/// The work with a question about a choice of the plan's, `naming`, that no cell waits for, its change handed in and
/// its code passed: the test review's round is under way.
fn testing_with_a_question() -> W {
    let mut w = W::passed_plan();
    w.asks("Q1", &[], vec![choice("naming", false)]);
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "T2");
    w
}

/// The work of [`testing_with_a_question`] with the test review having failed the change: the implementation's round
/// is under way.
fn failed_with_a_question() -> W {
    let mut w = testing_with_a_question();
    let failed = [
        ("test_ok", Some("no")),
        ("test_review", None),
        ("needs_testing", Some("no")),
    ];
    w.hands_in("T2", &failed, Vec::new());
    assert_eq!(w.round().1, "I1");
    w
}

/// The round under way, of this cell, returns naming these as dealt with and these questions as waited for, left out
/// where none are given, handing in nothing.
fn returns(w: &mut W, cell: &str, dealt_with: &[&str], waits_for: Option<&[&str]>) -> Vec<Effect> {
    let (run, under_way) = w.round();
    assert_eq!(under_way, cell, "the round under way is another cell's");
    let mut came = w.read(cell, dealt_with, &[]);
    came.said.waits_for_questions = waits_for.map(|names| names.iter().map(|&name| name.into()).collect());
    w.on(Event::Returned {
        run,
        came,
        spent: Spent::NOTHING,
    })
}

/// What the return was sent back for; nothing where it was taken.
fn sent_back(effects: &[Effect]) -> Vec<Unmet> {
    (effects.iter())
        .find_map(|effect| match effect {
            Effect::Round {
                given: Given::SentBack(unmet),
                ..
            } => Some(unmet.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn waiting_at(cell: &str) -> Decision {
    Decision::Wait {
        at: cell.into(),
        on: vec![Waited::Answer {
            question: "naming".to_string(),
        }],
    }
}

fn message(w: &mut W) -> Vec<Effect> {
    w.on(Event::Said {
        to: To::Cell("I1".into()),
        words: "Go on.".to_string(),
    })
}

#[test]
fn a_maker_that_names_another_cell_s_question_waits_for_it_with_the_point_still_to_do() {
    let mut w = failed_with_a_question();
    let effects = returns(&mut w, "I1", &[], Some(&["naming"]));
    assert_eq!(effects, [], "no further round");
    assert_eq!(w.decision(), waiting_at("I1"));
    // The option the plan goes by changes nothing, and still starts the cell that waited, on what it left.
    answers(&mut w, "naming", 1);
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    assert!(w.told(run, &cell).iter().any(|name| name == "test_review"));
}

#[test]
fn a_reviewer_that_names_a_question_holds_the_work_there_until_new_input_releases_it() {
    let mut w = testing_with_a_question();
    let effects = returns(&mut w, "T2", &[], Some(&["naming"]));
    assert_eq!(effects, [], "the maker is not started");
    assert_eq!(w.decision(), waiting_at("T2"));
    message(&mut w);
    w.returns("I1", &["engineer_owner_messages"], &[("code", None)]);
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    // Released by the new code, the reviewer is held to everything again.
    let effects = returns(&mut w, "T2", &[], None);
    assert!(
        sent_back(&effects).contains(&Unmet::NotHandedIn {
            block: "test_ok".into()
        }),
        "{effects:?}"
    );
}

#[test]
fn a_named_wait_stands_over_rounds_that_leave_it_out_and_ends_with_an_empty_list() {
    let mut w = failed_with_a_question();
    returns(&mut w, "I1", &[], Some(&["naming"]));
    message(&mut w);
    // A round a message ran asks for a call, and then answers with the field left out: the wait stands.
    let (run, _) = w.round();
    let came = Came {
        asks: vec![Ask::Tool {
            name: "query".to_string(),
            input: "{}".to_string(),
        }],
        ..Came::works(Vec::new(), Vec::new())
    };
    let effects = w.on(Event::Returned {
        run,
        came,
        spent: Spent::NOTHING,
    });
    let call = (effects.iter())
        .find_map(|effect| match effect {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no call is made: {effects:?}"));
    w.on(Event::Done {
        halt: call,
        result: "the rows".to_string(),
    });
    let effects = returns(&mut w, "I1", &["engineer_owner_messages"], None);
    assert_eq!(effects, []);
    assert_eq!(w.decision(), waiting_at("I1"));
    // Messages that leave the point where it is count toward no limit.
    for _ in 0..3 {
        message(&mut w);
        returns(&mut w, "I1", &["engineer_owner_messages"], None);
        assert_eq!(w.decision(), waiting_at("I1"));
    }
    message(&mut w);
    returns(&mut w, "I1", &["engineer_owner_messages"], Some(&[]));
    let (run, cell) = w.round();
    assert_eq!(cell, "I1", "the wait is over and the point is still to do");
    assert!(w.told(run, &cell).iter().any(|name| name == "test_review"));
}

#[test]
fn a_name_of_no_question_and_a_wait_no_answer_could_end_are_sent_back() {
    let mut w = failed_with_a_question();
    let effects = returns(&mut w, "I1", &[], Some(&["nothing"]));
    assert!(
        sent_back(&effects).contains(&Unmet::NoSuchWait {
            name: "nothing".to_string()
        }),
        "{effects:?}"
    );
    let effects = returns(&mut w, "I1", &["test_review"], Some(&["naming"]));
    assert!(sent_back(&effects).contains(&Unmet::NothingLeftToWait), "{effects:?}");
    // A name answered while the round ran is no fault: the cell runs again at once, the answer in hand.
    let (run, _) = w.round();
    answers(&mut w, "naming", 1);
    let effects = returns(&mut w, "I1", &[], Some(&["naming"]));
    assert_eq!(sent_back(&effects), [], "{effects:?}");
    let (again, cell) = w.round();
    assert_eq!(cell, "I1");
    assert_ne!(again, run);
}

#[test]
fn a_run_that_names_only_a_question_answered_in_its_round_does_not_end_the_row_as_one_that_waits() {
    let mut w = failed_with_a_question();
    for _ in 0..2 {
        returns(&mut w, "I1", &[], None);
    }
    answers(&mut w, "naming", 1);
    let effects = returns(&mut w, "I1", &[], Some(&["naming"]));
    assert_eq!(sent_back(&effects), [], "{effects:?}");
    let decision = w.decision();
    assert!(
        matches!(&decision, Decision::Wait { at, on }
            if at.as_str() == "I1" && matches!(on.as_slice(), [Waited::Left { runs: 3, .. }])),
        "{decision:?}"
    );
}

#[test]
fn a_run_that_waits_ends_the_row_of_runs_that_left_their_input() {
    let mut w = failed_with_a_question();
    for _ in 0..2 {
        returns(&mut w, "I1", &[], None);
    }
    returns(&mut w, "I1", &[], Some(&["naming"]));
    assert_eq!(w.decision(), waiting_at("I1"));
    answers(&mut w, "naming", 1);
    // As many runs that leave the point as the row before the wait held: the cell is still entered.
    for _ in 0..2 {
        returns(&mut w, "I1", &[], None);
        assert_eq!(w.round().1, "I1", "{:?}", w.decision());
    }
}

#[test]
fn a_run_that_waits_and_sends_nothing_is_no_pass_between_send_backs() {
    let mut w = failed_with_a_question();
    let fix = |w: &mut W| {
        w.hands_in("I1", &[("code", None), ("evidence", None)], Vec::new());
        w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
        assert_eq!(w.round().1, "T2");
    };
    let failed = [
        ("test_ok", Some("no")),
        ("test_review", None),
        ("needs_testing", Some("no")),
    ];
    fix(&mut w);
    w.hands_in("T2", &failed, Vec::new());
    fix(&mut w);
    returns(&mut w, "T2", &[], Some(&["naming"]));
    assert_eq!(w.decision(), waiting_at("T2"));
    // Another line's message releases the reviewer, which deals with it and names the question again: a run that waits,
    // dealt with something and sent nothing back.
    w.on(Event::Talked {
        who: work::talk::Who::Line("engineer".into()),
        to: work::talk::Who::Line("code_reviewer".into()),
        after: 0,
        text: "The head is as you reviewed it.".to_string(),
    });
    returns(&mut w, "T2", &["code_reviewer_agent_messages"], Some(&["naming"]));
    assert_eq!(w.decision(), waiting_at("T2"));
    answers(&mut w, "naming", 1);
    w.hands_in("T2", &failed, Vec::new());
    // The third time the test review sends the implementation back, its limit of send-backs, the wait between
    // notwithstanding.
    let Decision::Wait { at, on } = w.decision() else {
        panic!("the implementation is not held at its limit: {:?}", w.decision());
    };
    assert_eq!(at.as_str(), "I1");
    assert!(matches!(on.as_slice(), [Waited::Limit { runs: 3, .. }]), "{on:?}");
}

// A question answered before the round began is nothing to wait for: taken, a return could name it at every run, wait
// for nothing and start the count of runs that leave their input anew each time.
#[test]
fn a_question_answered_before_the_round_began_is_sent_back() {
    let mut w = failed_with_a_question();
    answers(&mut w, "naming", 1);
    returns(&mut w, "I1", &[], None);
    let effects = returns(&mut w, "I1", &[], Some(&["naming"]));
    assert!(
        sent_back(&effects).contains(&Unmet::NoSuchWait {
            name: "naming".to_string()
        }),
        "{effects:?}"
    );
}

#[test]
fn a_wait_sent_back_for_its_only_name_leaves_the_wait_that_stood() {
    let mut w = failed_with_a_question();
    returns(&mut w, "I1", &[], Some(&["naming"]));
    message(&mut w);
    let effects = returns(&mut w, "I1", &["engineer_owner_messages"], Some(&["nothing"]));
    assert!(!sent_back(&effects).is_empty(), "{effects:?}");
    // Completed as the words say, with the field left out.
    let effects = returns(&mut w, "I1", &[], None);
    assert_eq!(effects, [], "{effects:?}");
    assert_eq!(w.decision(), waiting_at("I1"));
}

#[test]
fn a_wait_that_left_nothing_to_wait_with_is_completed_without_the_field() {
    let mut w = failed_with_a_question();
    let effects = returns(&mut w, "I1", &["test_review"], Some(&["naming"]));
    assert!(sent_back(&effects).contains(&Unmet::NothingLeftToWait), "{effects:?}");
    let effects = w.returns("I1", &["test_review"], &[("code", None), ("evidence", None)]);
    assert_eq!(sent_back(&effects), [], "{effects:?}");
    assert_eq!(w.round().1, "T1");
}

// The field's words: "Naming one stops the work", until the answers the cell cannot go on without are in. One of two
// answered is not all of them.
#[test]
fn a_wait_for_two_questions_holds_until_both_are_answered() {
    let mut w = W::passed_plan();
    w.asks("Q1", &[], vec![choice("naming", false), choice("layout", false)]);
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    let failed = [
        ("test_ok", Some("no")),
        ("test_review", None),
        ("needs_testing", Some("no")),
    ];
    w.hands_in("T2", &failed, Vec::new());
    assert_eq!(returns(&mut w, "I1", &[], Some(&["naming", "layout"])), []);
    answers(&mut w, "naming", 1);
    assert_eq!(
        w.decision(),
        Decision::Wait {
            at: "I1".into(),
            on: vec![Waited::Answer {
                question: "layout".to_string(),
            }],
        }
    );
    answers(&mut w, "layout", 1);
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    assert!(w.told(run, &cell).iter().any(|name| name == "test_review"));
}

// Only the owner turning to the cell enters it while it waits, and by what no run of it has seen: a round that replies
// to nothing and leaves the message is not entered again for it.
#[test]
fn a_round_of_a_waiting_cell_that_leaves_the_owner_s_message_is_not_entered_again_for_it() {
    let mut w = failed_with_a_question();
    returns(&mut w, "I1", &[], Some(&["naming"]));
    message(&mut w);
    assert_eq!(returns(&mut w, "I1", &[], None), [], "no further round");
    assert_eq!(w.decision(), waiting_at("I1"));
}

// The decision (a-question-says-whether-its-cell-waits): a wait holds "until answered or new input reaches it". New
// input ends it for the maker too, and the results of a call the released round asks for do not bring it back.
#[test]
fn a_maker_released_by_new_input_does_not_wait_again_without_naming_the_question() {
    let mut w = failed_with_a_question();
    returns(&mut w, "I1", &[], Some(&["naming"]));
    assert_eq!(w.decision(), waiting_at("I1"));
    w.on(Event::Talked {
        who: work::talk::Who::Line("code_reviewer".into()),
        to: work::talk::Who::Line("engineer".into()),
        after: 0,
        text: "The head moved.".to_string(),
    });
    let (run, cell) = w.round();
    assert_eq!(cell, "I1", "new input runs the waiting cell");
    let came = Came {
        asks: vec![Ask::Tool {
            name: "query".to_string(),
            input: "{}".to_string(),
        }],
        ..Came::works(Vec::new(), Vec::new())
    };
    let effects = w.on(Event::Returned {
        run,
        came,
        spent: Spent::NOTHING,
    });
    let call = (effects.iter())
        .find_map(|effect| match effect {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no call is made: {effects:?}"));
    w.on(Event::Done {
        halt: call,
        result: "the rows".to_string(),
    });
    returns(&mut w, "I1", &["engineer_agent_messages"], None);
    let (run, cell) = w.round();
    assert_eq!(
        cell,
        "I1",
        "the point is still to do and nothing waits: {:?}",
        w.decision()
    );
    assert!(w.told(run, &cell).iter().any(|name| name == "test_review"));
}
