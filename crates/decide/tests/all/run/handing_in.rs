//! Handing in: what meets everything finishes the run, and each way in which it does not is said.

use super::*;

#[test]
fn a_return_that_meets_everything_finishes_the_run_with_exactly_its_writes() {
    let writes = vec![prose("plan"), valued("verdict", "no")];
    assert_eq!(step(vec![handed_in(writes.clone())], &spec()), finish(writes));
}

#[test]
fn a_return_that_writes_nothing_meets_everything() {
    assert_eq!(step(vec![handed_in(vec![])], &spec()), finish(vec![]));
}

#[test]
fn a_return_that_lacks_a_block_the_cell_must_hand_in_is_sent_back_naming_each_block_it_lacks() {
    let s = must_write(&["verdict", "plan"]);
    let unmet = vec![Unmet::NotHandedIn {
        block: "verdict".into(),
    }];
    assert_eq!(step(vec![handed_in(vec![prose("plan")])], &s), send_back(unmet));
    let unmet = vec![
        Unmet::NotHandedIn {
            block: "verdict".into(),
        },
        Unmet::NotHandedIn { block: "plan".into() },
    ];
    assert_eq!(step(vec![handed_in(vec![])], &s), send_back(unmet));
}

#[test]
fn a_return_with_every_block_the_cell_must_hand_in_finishes_the_run() {
    let writes = vec![valued("verdict", "yes"), prose("plan")];
    assert_eq!(
        step(vec![handed_in(writes.clone())], &must_write(&["plan", "verdict"])),
        finish(writes)
    );
}

#[test]
fn a_round_entered_for_the_owner_while_its_cell_waits_is_held_to_no_block_its_cell_must_write() {
    let mut s = must_write(&["verdict", "plan"]);
    s.told.waits = true;
    assert_eq!(step(vec![handed_in(vec![])], &s), finish(vec![]));
    // What it hands in is still checked.
    let unmet = vec![Unmet::NoValue {
        block: "verdict".into(),
    }];
    assert_eq!(step(vec![handed_in(vec![prose("verdict")])], &s), send_back(unmet));
}

#[test]
fn a_round_told_to_hand_in_what_it_has_is_held_to_no_block_its_cell_must_write_and_may_deal_with_nothing() {
    let mut s = must_write(&["verdict", "plan"]);
    s.told.hurried = true;
    assert_eq!(step(vec![works(&[], vec![])], &s), finish_asking());
    assert_eq!(
        step(vec![handed_in(vec![prose("plan")])], &s),
        finish(vec![prose("plan")])
    );
    // The same return of a round that was not told is sent back for what it lacks: it writes nothing, so it is not sent
    // back for what it deals with.
    let s = must_write(&["verdict", "plan"]);
    let unmet = vec![
        Unmet::NotHandedIn {
            block: "verdict".into(),
        },
        Unmet::NotHandedIn { block: "plan".into() },
    ];
    assert_eq!(step(vec![works(&[], vec![])], &s), send_back(unmet));
}

#[test]
fn what_a_round_told_to_hand_in_what_it_has_hands_in_is_still_checked() {
    let mut s = must_write(&["plan"]);
    s.told.hurried = true;
    // A choice written with no value is sent back, as for any round.
    let unmet = vec![Unmet::NoValue {
        block: "verdict".into(),
    }];
    assert_eq!(step(vec![handed_in(vec![prose("verdict")])], &s), send_back(unmet));
}

/// The cell, which must hand in its verdict, on a line whose owner's messages and other agents' messages run it, its
/// round run by these.
fn messaged(ran_by: &[&str]) -> Spec {
    let mut s = must_write(&["verdict"]);
    s.told.owner_messages = Some("owner_messages".into());
    s.told.agent_messages = Some("agent_messages".into());
    s.told.ran_by = ran_by.iter().map(|&b| b.into()).collect();
    s
}

// Design document `data-and-context`, 35: a round that messages to its line alone ran hands in a block its cell hands
// in every time only where a message shows it must change; one it hands in is taken and checked as any. Fails where
// such a round is held to the block, or where a message of either kind is not counted as one.
#[test]
fn a_round_that_messages_alone_ran_owes_no_block_its_cell_must_write() {
    for ran_by in [
        &["owner_messages"][..],
        &["agent_messages"],
        &["owner_messages", "agent_messages"],
    ] {
        let s = messaged(ran_by);
        let finish = Step::Finish {
            dealt_with: ran_by.iter().map(|&b| b.into()).collect(),
            writes: vec![],
        };
        assert_eq!(step(vec![works(ran_by, vec![])], &s), finish, "{ran_by:?}");
        let finish = Step::Finish {
            dealt_with: ran_by.iter().map(|&b| b.into()).collect(),
            writes: vec![valued("verdict", "yes")],
        };
        assert_eq!(
            step(vec![works(ran_by, vec![valued("verdict", "yes")])], &s),
            finish,
            "{ran_by:?}"
        );
        let unmet = vec![Unmet::NoValue {
            block: "verdict".into(),
        }];
        assert_eq!(
            step(vec![works(ran_by, vec![prose("verdict")])], &s),
            send_back(unmet),
            "{ran_by:?}"
        );
    }
}

// A round that something besides messages ran owes the block, whatever its return deals with. Fails where a round is
// excused for what its return names rather than for what ran it.
#[test]
fn a_round_that_more_than_messages_ran_owes_what_its_cell_must_write() {
    let s = messaged(&["owner_messages", "request"]);
    let unmet = vec![Unmet::NotHandedIn {
        block: "verdict".into(),
    }];
    assert_eq!(
        step(vec![works(&["owner_messages"], vec![])], &s),
        send_back(unmet.clone())
    );
    let asking = asks_beside(&["owner_messages"], vec![], false);
    assert_eq!(step(vec![asking], &s), send_back(unmet));
}

// Decision a-held-back-work-holds-an-answer-and-answers-messages: a round the owner's messages alone ran while the work
// is paused replies to them and changes nothing. Its return that names them, or names nothing, and writes nothing is
// taken; one that writes a block a meaning is sent back for it, whatever it names. Fails where a paused round's write
// is taken, where its return that only replies is sent back, or where a round of the same messages with the work not
// paused is held to changing nothing.
#[test]
fn a_round_the_owners_messages_alone_ran_while_the_work_is_paused_changes_nothing() {
    let mut s = messaged(&["owner_messages"]);
    s.told.held_back_for_messages = true;
    let named = Step::Finish {
        dealt_with: vec!["owner_messages".into()],
        writes: vec![],
    };
    assert_eq!(step(vec![works(&["owner_messages"], vec![])], &s), named);
    assert_eq!(step(vec![works(&[], vec![])], &s), finish_asking());
    let changed = |blocks: &[&str]| Unmet::ChangedWhileHeldBack {
        blocks: blocks.iter().map(|&b| b.into()).collect(),
    };
    assert_eq!(
        step(vec![works(&["owner_messages"], vec![prose("plan")])], &s),
        send_back(vec![changed(&["plan"])])
    );
    assert_eq!(
        step(vec![works(&[], vec![prose("plan")])], &s),
        send_back(vec![Unmet::DealtWithNothing, changed(&["plan"])])
    );
    // The same round with the work not paused may write.
    let s = messaged(&["owner_messages"]);
    let finish = Step::Finish {
        dealt_with: vec!["owner_messages".into()],
        writes: vec![prose("plan")],
    };
    assert_eq!(step(vec![works(&["owner_messages"], vec![prose("plan")])], &s), finish);
}

#[test]
fn a_block_the_cell_must_hand_in_handed_in_wrongly_is_said_only_to_be_wrong() {
    let unmet = vec![Unmet::NoValue {
        block: "verdict".into(),
    }];
    assert_eq!(
        step(vec![handed_in(vec![prose("verdict")])], &must_write(&["verdict"])),
        send_back(unmet)
    );
}

#[test]
fn what_a_return_lacks_is_said_after_what_its_writes_do_not_meet() {
    let unmet = vec![
        Unmet::NotAnOutput { block: "code".into() },
        Unmet::NotHandedIn {
            block: "verdict".into(),
        },
    ];
    assert_eq!(
        step(vec![handed_in(vec![prose("code")])], &must_write(&["verdict"])),
        send_back(unmet)
    );
}

#[test]
fn a_return_that_deals_with_only_part_of_what_ran_its_round_is_still_held_to_what_the_cell_must_hand_in() {
    let s = must_write(&["verdict"]);
    let partial = works(&["opinions"], vec![prose("plan")]);
    let unmet = vec![Unmet::NotHandedIn {
        block: "verdict".into(),
    }];
    assert_eq!(step(vec![partial], &s), send_back(unmet));
    let finish = Step::Finish {
        dealt_with: vec!["opinions".into()],
        writes: vec![prose("plan"), valued("verdict", "yes")],
    };
    let partial = works(&["opinions"], vec![prose("plan"), valued("verdict", "yes")]);
    assert_eq!(step(vec![partial], &s), finish);
}

#[test]
fn a_return_with_a_question_that_waits_is_held_to_no_block_its_cell_must_write_and_may_deal_with_nothing() {
    let s = must_write(&["verdict", "plan"]);
    let finish = Step::Finish {
        dealt_with: vec![],
        writes: vec![],
    };
    assert_eq!(step(vec![came(&[], vec![], vec![], true)], &s), finish);
    // What it hands in is still checked.
    let unmet = vec![Unmet::NoValue {
        block: "verdict".into(),
    }];
    assert_eq!(
        step(vec![came(&["request"], vec![prose("verdict")], vec![], true)], &s),
        send_back(unmet)
    );
}

#[test]
fn what_was_found_as_a_return_was_read_is_said_first_with_everything_else_wrong_with_it() {
    let found = vec![
        Unmet::NotWatched {
            name: "on_nothing".to_string(),
        },
        Unmet::UnchangedNotWritten {
            block: "verdict".into(),
        },
    ];
    let round = came(&["request", "plan"], vec![prose("code")], found.clone(), false);
    let mut unmet = found;
    unmet.extend([
        Unmet::NotAnOutput { block: "code".into() },
        Unmet::NotHandedIn {
            block: "verdict".into(),
        },
    ]);
    assert_eq!(step(vec![round], &must_write(&["verdict"])), send_back(unmet));
    // What was found alone sends a return back that meets everything else.
    let found = vec![Unmet::NotATool {
        name: "browse".to_string(),
    }];
    let round = came(&["request", "opinions"], vec![], found.clone(), false);
    assert_eq!(step(vec![round], &spec()), send_back(found));
}

#[test]
fn a_return_that_names_what_did_not_run_its_round_or_names_a_block_twice_deals_with_what_ran_it_once() {
    let finish = Step::Finish {
        dealt_with: vec!["request".into()],
        writes: vec![],
    };
    let round = works(&["request", "plan", "request"], vec![]);
    assert_eq!(step(vec![round], &spec()), finish);
    // Naming only what did not run the round, it deals with nothing.
    let round = works(&["plan", "plan"], vec![prose("plan")]);
    assert_eq!(step(vec![round], &spec()), send_back(vec![Unmet::DealtWithNothing]));
}

/// The cell, watching besides the group `planned`, of the opinions and the acceptance, which a return names
/// by the group's name: the opinions ran its round, and the acceptance did not.
fn grouped() -> Spec {
    let group = vec!["acceptance".into(), "opinions".into()];
    Spec {
        groups: BTreeMap::from([("planned".into(), group)]),
        ..spec()
    }
}

#[test]
fn a_return_that_names_a_group_deals_with_each_of_its_blocks_that_ran_the_round_as_one() {
    let s = grouped();
    let finish = |dealt_with: &[&str]| Step::Finish {
        dealt_with: dealt_with.iter().map(|&b| b.into()).collect(),
        writes: vec![prose("plan")],
    };
    // The group ran the round by one of its blocks: dealing with it deals with that block, and not with the one that
    // did not run it.
    assert_eq!(
        step(vec![works(&["planned"], vec![prose("plan")])], &s),
        finish(&["opinions"])
    );
    // Named beside one of its blocks, each block is dealt with once.
    let round = works(&["opinions", "planned", "request"], vec![prose("plan")]);
    assert_eq!(step(vec![round], &s), finish(&["opinions", "request"]));
    // Named twice, it is dealt with once.
    let round = works(&["planned", "request", "planned"], vec![prose("plan")]);
    assert_eq!(step(vec![round], &s), finish(&["opinions", "request"]));
}

#[test]
fn a_group_none_of_whose_blocks_ran_the_round_is_not_dealt_with() {
    let mut s = grouped();
    s.told.ran_by = vec!["request".into()];
    let finish = Step::Finish {
        dealt_with: vec!["request".into()],
        writes: vec![prose("plan")],
    };
    let round = works(&["planned", "request"], vec![prose("plan")]);
    assert_eq!(step(vec![round], &s), finish);
    // Run by the acceptance alone, the group ran it.
    s.told.ran_by = vec!["acceptance".into()];
    let finish = Step::Finish {
        dealt_with: vec!["acceptance".into()],
        writes: vec![prose("plan")],
    };
    assert_eq!(step(vec![works(&["planned"], vec![prose("plan")])], &s), finish);
}

#[test]
fn a_return_that_writes_over_a_version_its_round_was_not_told_of_is_sent_back_and_one_that_adds_an_entry_is_not() {
    let mut s = spec();
    s.told.outputs.get_mut(&BlockId::from("plan")).expect("the plan").latest = Some(Seq(9));
    let unmet = vec![Unmet::WrittenOver {
        block: "plan".into(),
        version: Seq(9),
    }];
    assert_eq!(step(vec![handed_in(vec![prose("plan")])], &s), send_back(unmet));
    // A block it does not write it may leave as another wrote it.
    assert_eq!(
        step(vec![handed_in(vec![valued("verdict", "no")])], &s),
        finish(vec![valued("verdict", "no")])
    );
    // Of a record entries are added to, a version another added since replaces nothing, and the return's entry is
    // taken beside it.
    s.told.outputs.get_mut(&BlockId::from("plan")).expect("the plan").added = true;
    assert_eq!(
        step(vec![handed_in(vec![prose("plan")])], &s),
        finish(vec![prose("plan")])
    );
}

#[test]
fn a_choice_handed_in_as_changing_nothing_in_meaning_with_another_value_is_sent_back() {
    let unchanged = |value: &str| Write {
        meaning_unchanged: true,
        empty: false,
        ..valued("verdict", value)
    };
    let unmet = vec![Unmet::ChoiceChanged {
        block: "verdict".into(),
    }];
    assert_eq!(step(vec![handed_in(vec![unchanged("no")])], &spec()), send_back(unmet));
    assert_eq!(
        step(vec![handed_in(vec![unchanged("yes")])], &spec()),
        finish(vec![unchanged("yes")])
    );
}

// A block named as having its meaning unchanged has a version before, which it leaves so: a block with none is sent
// back, once, whether it is prose or a choice: a first version has nothing before it to leave unchanged.
#[test]
fn a_block_with_no_version_before_handed_in_as_changing_nothing_is_sent_back_once() {
    let unchanged = |write: Write| Write {
        meaning_unchanged: true,
        ..write
    };
    let mut s = spec();
    s.outputs.push("notes".into());
    s.choices.insert("ok".into(), vec!["yes".to_string(), "no".to_string()]);
    s.outputs.push("ok".into());
    let first = |block: &str| vec![Unmet::UnchangedFirst { block: block.into() }];
    // Prose and a choice with no version before.
    assert_eq!(
        step(vec![handed_in(vec![unchanged(prose("notes"))])], &s),
        send_back(first("notes"))
    );
    assert_eq!(
        step(vec![handed_in(vec![unchanged(valued("ok", "yes"))])], &s),
        send_back(first("ok"))
    );
    // The same, not named so, are taken.
    let written = vec![prose("notes"), valued("ok", "yes")];
    assert_eq!(step(vec![handed_in(written.clone())], &s), finish(written));
    // Prose that has a version before, named so, is taken as it was.
    let again = vec![unchanged(prose("plan"))];
    assert_eq!(step(vec![handed_in(again.clone())], &spec()), finish(again));
    // A block standing with no latest version has none before it either.
    s.told.outputs.insert("notes".into(), Standing::default());
    assert_eq!(
        step(vec![handed_in(vec![unchanged(prose("notes"))])], &s),
        send_back(first("notes"))
    );
}

#[test]
fn a_return_sent_back_for_what_it_lacks_counts_against_the_limit_of_returns() {
    let lacking = || Round {
        sent_back: vec![Unmet::NotHandedIn {
            block: "verdict".into(),
        }],
        ..handed_in(vec![prose("plan")])
    };
    assert_eq!(
        step(vec![lacking(), lacking(), lacking()], &must_write(&["verdict"])),
        returns_limit(2)
    );
}

#[test]
fn a_block_that_is_not_an_output_is_sent_back() {
    let unmet = vec![Unmet::NotAnOutput { block: "code".into() }];
    assert_eq!(step(vec![handed_in(vec![prose("code")])], &spec()), send_back(unmet));
}

#[test]
fn a_block_written_twice_in_one_return_is_sent_back() {
    let unmet = vec![Unmet::WrittenTwice { block: "plan".into() }];
    assert_eq!(
        step(vec![handed_in(vec![prose("plan"), prose("plan")])], &spec()),
        send_back(unmet)
    );
}

#[test]
fn a_choice_written_with_no_value_is_sent_back() {
    let unmet = vec![Unmet::NoValue {
        block: "verdict".into(),
    }];
    assert_eq!(step(vec![handed_in(vec![prose("verdict")])], &spec()), send_back(unmet));
}

#[test]
fn a_choice_written_with_a_value_it_does_not_offer_is_sent_back() {
    let unmet = vec![Unmet::NotAValue {
        block: "verdict".into(),
        value: "maybe".into(),
    }];
    assert_eq!(
        step(vec![handed_in(vec![valued("verdict", "maybe")])], &spec()),
        send_back(unmet)
    );
}

#[test]
fn a_block_that_is_no_choice_written_with_a_value_is_sent_back() {
    assert_eq!(step(vec![wanting()], &spec()), send_back(wanting_unmet()));
}

#[test]
fn every_way_a_return_does_not_meet_what_is_required_is_said_at_once_in_the_order_of_the_writes() {
    let writes = vec![
        valued("verdict", "maybe"),
        prose("code"),
        valued("plan", "yes"),
        prose("plan"),
    ];
    let unmet = vec![
        Unmet::NotAValue {
            block: "verdict".into(),
            value: "maybe".into(),
        },
        Unmet::NotAnOutput { block: "code".into() },
        Unmet::NotAChoice { block: "plan".into() },
        Unmet::WrittenTwice { block: "plan".into() },
    ];
    assert_eq!(step(vec![handed_in(writes)], &spec()), send_back(unmet));
}

#[test]
fn a_block_that_is_not_an_output_and_is_written_twice_is_said_to_be_both() {
    let unmet = vec![
        Unmet::NotAnOutput { block: "code".into() },
        Unmet::WrittenTwice { block: "code".into() },
    ];
    assert_eq!(
        step(vec![handed_in(vec![prose("code"), prose("code")])], &spec()),
        send_back(unmet)
    );
}

#[test]
fn a_choice_of_a_block_the_cell_may_not_write_is_said_only_not_to_be_an_output() {
    let mut s = spec();
    s.choices.insert("other".into(), vec!["yes".into()]);
    let unmet = vec![Unmet::NotAnOutput { block: "other".into() }];
    assert_eq!(
        step(vec![handed_in(vec![valued("other", "yes")])], &s),
        send_back(unmet)
    );
}

#[test]
fn a_return_handed_in_after_one_sent_back_replaces_what_the_one_before_was_told_was_wrong() {
    let rounds = vec![wanting(), handed_in(vec![prose("plan")])];
    assert_eq!(step(rounds, &spec()), finish(vec![prose("plan")]));
}

#[test]
fn a_block_written_three_times_is_said_to_be_written_twice_at_each_later_write() {
    let unmet = vec![
        Unmet::WrittenTwice { block: "plan".into() },
        Unmet::WrittenTwice { block: "plan".into() },
    ];
    let writes = vec![prose("plan"), prose("plan"), prose("plan")];
    assert_eq!(step(vec![handed_in(writes)], &spec()), send_back(unmet));
}

#[test]
fn a_block_the_cell_must_hand_in_found_written_in_a_shape_it_does_not_take_is_said_wrong_once_for_its_shape() {
    let found = vec![Unmet::NoValue {
        block: "verdict".into(),
    }];
    let round = came(&["request", "opinions"], vec![], found.clone(), false);
    assert_eq!(step(vec![round], &must_write(&["verdict"])), send_back(found));
}
