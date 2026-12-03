//! Where a write named as changing nothing in meaning is sent back for the mark, beside the cases of `handing_in` and
//! `owed`: what the mark is sent back for does not depend on whether a version stands before a dialogue's block, the
//! sendbacks come in the order of the writes and each alone, and a mark that is sent back for is not also said to leave
//! a word owed. What each test expects is taken from the rule: what is written in a dialogue is meant for the other side
//! and is always new to it, and a block with no version before it has nothing to leave unchanged.

use super::*;

/// A block with the version `at` standing before it.
fn standing(at: u64) -> Standing {
    Standing {
        told: Some(Seq(at)),
        latest: Some(Seq(at)),
        saw: true,
        value: None,
        empty: false,
        added: false,
    }
}

/// A block written as changing nothing in meaning.
fn unchanged(block: &str) -> Write {
    Write {
        meaning_unchanged: true,
        ..prose(block)
    }
}

/// The cell as the maker of the dialogue `opinions`, whose other side watches the plan.
fn maker() -> Spec {
    let mut s = spec();
    s.outputs.push("opinions".into());
    s.dialogues = BTreeMap::from([("opinions".into(), vec!["plan".into()])]);
    s
}

/// The cell as a judge in the dialogue `opinions` that hands in no verdict, a doubter.
fn doubter() -> Spec {
    let mut s = spec();
    s.outputs.push("opinions".into());
    s.judges = BTreeMap::from([("opinions".into(), vec!["plan".into()])]);
    s
}

fn dialogue(block: &str) -> Unmet {
    Unmet::UnchangedDialogue { block: block.into() }
}

fn first(block: &str) -> Unmet {
    Unmet::UnchangedFirst { block: block.into() }
}

// A dialogue's block is sent back as one whether a version stands before it or not: a standing version does not make
// the mark hold there.
#[test]
fn a_dialogue_block_handed_in_as_changing_nothing_is_sent_back_whether_or_not_a_version_stands_before_it() {
    for mut s in [maker(), doubter()] {
        assert_eq!(
            step(vec![handed_in(vec![unchanged("opinions")])], &s),
            send_back(vec![dialogue("opinions")]),
            "no version before it"
        );
        s.told.outputs.insert("opinions".into(), standing(7));
        assert_eq!(
            step(vec![handed_in(vec![unchanged("opinions")])], &s),
            send_back(vec![dialogue("opinions")]),
            "a version before it"
        );
        let answer = vec![prose("opinions")];
        assert_eq!(step(vec![handed_in(answer.clone())], &s), finish(answer));
    }
}

// A judge's pass written beside its points as changing nothing is sent back for that alone, not taken as a pass that
// brings nothing.
#[test]
fn a_judges_pass_with_its_points_handed_in_as_changing_nothing_is_sent_back_for_that_alone() {
    let mut s = spec();
    s.outputs.push("opinions".into());
    s.judges = BTreeMap::from([("opinions".into(), vec!["plan".into()])]);
    s.rules.verdicts = BTreeMap::from([(
        "verdict".into(),
        Verdict {
            fails: "no".to_string(),
            dialogue: "opinions".into(),
        },
    )]);
    s.told.woken_to_judge = vec!["opinions".into()];
    let pass = vec![valued("verdict", "yes"), unchanged("opinions")];
    assert_eq!(step(vec![handed_in(pass)], &s), send_back(vec![dialogue("opinions")]));
}

// A first version that is sent back for its mark is read as one that matters, so that the return is not also sent back
// for the word it would leave owed: the maker's change of what the other side watches answers.
#[test]
fn a_first_version_sent_back_for_its_mark_is_not_also_sent_back_for_a_word_owed() {
    let mut s = maker();
    s.told.points = vec!["opinions".into()];
    s.told.outputs.remove(&BlockId::from("plan"));
    assert_eq!(
        step(vec![handed_in(vec![unchanged("plan")])], &s),
        send_back(vec![first("plan")])
    );
    // The same block with a version before it, marked so, changes nothing: the word is owed, and the mark is taken.
    let mut s = maker();
    s.told.points = vec!["opinions".into()];
    assert_eq!(
        step(vec![handed_in(vec![unchanged("plan")])], &s),
        send_back(vec![Unmet::WordOwed {
            name: "opinions".into(),
            watched: vec!["plan".into()]
        }])
    );
}

// Each block that cannot be left unchanged is named once, in the order of the writes, beside a block that can.
#[test]
fn each_mark_that_is_sent_back_is_named_in_the_order_of_the_writes_beside_a_mark_that_is_taken() {
    let mut s = maker();
    s.outputs.push("notes".into());
    let writes = |blocks: &[&str]| blocks.iter().map(|b| unchanged(b)).collect::<Vec<_>>();
    assert_eq!(
        step(vec![handed_in(writes(&["notes", "plan", "opinions"]))], &s),
        send_back(vec![first("notes"), dialogue("opinions")])
    );
    assert_eq!(
        step(vec![handed_in(writes(&["opinions", "plan", "notes"]))], &s),
        send_back(vec![dialogue("opinions"), first("notes")])
    );
}

// A block the cell may not write is sent back for that alone, though the flow holds it as a dialogue's block for the
// cell: it is not one the cell writes in a dialogue.
#[test]
fn a_dialogue_block_the_cell_may_not_write_is_sent_back_as_not_an_output_alone() {
    let mut s = spec();
    s.dialogues = BTreeMap::from([("opinions".into(), vec!["plan".into()])]);
    assert_eq!(
        step(vec![handed_in(vec![unchanged("opinions")])], &s),
        send_back(vec![Unmet::NotAnOutput {
            block: "opinions".into()
        }])
    );
}

// A write handed in as changing nothing over a version its round was not told of is sent back for that. What it says
// meanwhile is read by what its round saw: where the version it was told of has the meaning of the latest, the mark is
// believed, and the word the maker owes is still owed; where it has not, the write changes the block and answers.
#[test]
fn a_mark_over_a_version_the_round_was_not_told_of_is_believed_where_the_round_saw_its_meaning() {
    let written_over = Unmet::WrittenOver {
        block: "plan".into(),
        version: Seq(6),
    };
    let owed = Unmet::WordOwed {
        name: "opinions".into(),
        watched: vec!["plan".into()],
    };
    let mut s = maker();
    s.told.points = vec!["opinions".into()];
    let later = Standing {
        told: Some(Seq(4)),
        latest: Some(Seq(6)),
        saw: true,
        value: None,
        empty: false,
        added: false,
    };
    s.told.outputs.insert("plan".into(), later.clone());
    assert_eq!(
        step(vec![handed_in(vec![unchanged("plan")])], &s),
        send_back(vec![written_over.clone(), owed])
    );
    s.told.outputs.insert("plan".into(), Standing { saw: false, ..later });
    assert_eq!(
        step(vec![handed_in(vec![unchanged("plan")])], &s),
        send_back(vec![written_over])
    );
}
