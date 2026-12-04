//! Calls: a return that asks for calls ends the run, dealing with nothing; one that mixes calls with the cell's work is
//! sent back; and the waits the engine makes before a round is tried again are rested at.

use super::*;

#[test]
fn a_return_that_asks_for_calls_finishes_the_run_having_dealt_with_nothing() {
    assert_eq!(step(vec![asks(1)], &spec()), finish_asking());
    assert_eq!(step(vec![asks(5)], &spec()), finish_asking());
}

#[test]
fn a_return_that_asks_for_calls_is_not_held_to_what_the_cell_must_hand_in() {
    assert_eq!(step(vec![asks(2)], &must_write(&["verdict"])), finish_asking());
}

#[test]
fn a_return_that_asks_for_calls_and_deals_with_something_or_writes_a_block_is_sent_back() {
    let dealing = Round {
        returned: Some(Return::Came {
            dealt_with: vec!["request".into()],
            writes: vec![],
            calls: 1,
            found: vec![],
            waits: false,
            questions: Vec::new(),
            read: Vec::new(),
            seen: Vec::new(),
            protected: Default::default(),
        }),
        sent_back: Vec::new(),
    };
    assert_eq!(step(vec![dealing], &spec()), send_back(vec![Unmet::AsksAndWorks]));
    let writing = Round {
        returned: Some(Return::Came {
            dealt_with: vec![],
            writes: vec![prose("plan")],
            calls: 2,
            found: vec![],
            waits: false,
            questions: Vec::new(),
            read: Vec::new(),
            seen: Vec::new(),
            protected: Default::default(),
        }),
        sent_back: Vec::new(),
    };
    assert_eq!(step(vec![writing], &spec()), send_back(vec![Unmet::AsksAndWorks]));
}

#[test]
fn a_return_that_asks_for_calls_after_returns_were_sent_back_finishes_the_run() {
    // Three returns were not met: the third reached the limit of two, and the owner let the run go on.
    let rounds = vec![wanting(), wanting(), wanting(), asks(1)];
    assert_eq!(step_let_go(rounds, 3, &spec()), finish_asking());
}

#[test]
fn a_run_rests_at_the_waits_the_engine_made_that_have_no_result_in_the_order_they_were_made() {
    let rounds = vec![waited_after(Failure::Passing, &[(9, false), (3, false)])];
    let rest = Step::Rest {
        halts: vec![HaltId(9), HaltId(3)],
    };
    assert_eq!(step(rounds, &spec()), rest);
}

#[test]
fn a_return_found_of_both_kinds_as_it_was_read_is_said_so_once() {
    let both = Round {
        returned: Some(Return::Came {
            dealt_with: vec!["request".into()],
            writes: vec![],
            calls: 1,
            found: vec![Unmet::AsksAndWorks],
            waits: false,
            questions: Vec::new(),
            read: Vec::new(),
            seen: Vec::new(),
            protected: Default::default(),
        }),
        sent_back: Vec::new(),
    };
    assert_eq!(step(vec![both], &spec()), send_back(vec![Unmet::AsksAndWorks]));
}

// Reference: principle report-all-at-once (a check reports every problem it finds in one pass), and what the run did
// with this return before a return sent back was carried into a return that asks for calls: the writes of a return that
// asks for calls beside them were checked like any other, so that the cell, told to give calls alone, was told of a
// block it may not write, a value its choice does not take and a block written twice in the same pass.
#[test]
fn a_return_that_asks_for_calls_beside_writes_is_sent_back_for_what_is_wrong_with_them_too() {
    let both = Round {
        returned: Some(Return::Came {
            dealt_with: vec![],
            writes: vec![
                valued("verdict", "maybe"),
                prose("stranger"),
                prose("plan"),
                prose("plan"),
            ],
            calls: 1,
            found: vec![Unmet::AsksAndWorks],
            waits: false,
            questions: Vec::new(),
            read: Vec::new(),
            seen: Vec::new(),
            protected: Default::default(),
        }),
        sent_back: Vec::new(),
    };
    assert_eq!(
        step(vec![both], &spec()),
        send_back(vec![
            Unmet::AsksAndWorks,
            Unmet::NotAValue {
                block: "verdict".into(),
                value: "maybe".to_string(),
            },
            Unmet::NotAnOutput {
                block: "stranger".into(),
            },
            Unmet::WrittenTwice { block: "plan".into() },
        ])
    );
}

// What stood before a return that asks for calls is read beside what it wrote, and a block it writes again replaces the
// one that stood, as a return that completes another does, so that it is not said to be written twice.
#[test]
fn a_return_that_asks_for_calls_and_writes_again_a_block_that_stood_is_not_said_to_write_it_twice() {
    let before = Round {
        sent_back: vec![Unmet::DealtWithNothing],
        ..handed_in(vec![prose("plan")])
    };
    let both = Round {
        returned: Some(Return::Came {
            dealt_with: vec![],
            writes: vec![prose("plan")],
            calls: 1,
            found: vec![],
            waits: false,
            questions: Vec::new(),
            read: Vec::new(),
            seen: Vec::new(),
            protected: Default::default(),
        }),
        sent_back: Vec::new(),
    };
    assert_eq!(step(vec![before, both], &spec()), send_back(vec![Unmet::AsksAndWorks]));
}
