//! Rounds: the first, and one under way.

use super::*;

#[test]
fn a_run_with_no_round_yet_has_its_first_round() {
    assert_eq!(step(vec![], &spec()), Step::Begin);
}

#[test]
fn while_a_round_is_under_way_nothing_is_decided() {
    assert_eq!(step(vec![under_way()], &spec()), Step::UnderWay);
    assert_eq!(step(vec![wanting(), under_way()], &spec()), Step::UnderWay);
}

#[test]
fn a_return_that_deals_with_nothing_writes_nothing_and_asks_for_nothing_is_taken() {
    // What ran the round stays new to its cell, which is entered again for it.
    assert_eq!(step(vec![asks_nothing()], &spec()), finish_asking());
}

#[test]
fn a_return_that_deals_with_nothing_asks_for_nothing_and_writes_a_new_version_is_sent_back() {
    assert_eq!(
        step(vec![works(&[], vec![prose("plan")])], &spec()),
        send_back(vec![Unmet::DealtWithNothing])
    );
}

#[test]
fn a_return_that_deals_with_nothing_asks_for_nothing_and_writes_what_gives_its_block_no_new_meaning_is_taken() {
    // A choice handed in with the value it has, and a block written as changing nothing in meaning over a version the
    // round saw, are no new version to any cell.
    let same = valued("verdict", "yes");
    let finish = Step::Finish {
        dealt_with: vec![],
        writes: vec![same.clone()],
    };
    assert_eq!(step(vec![works(&[], vec![same])], &spec()), finish);
    let mut unchanged = prose("plan");
    unchanged.meaning_unchanged = true;
    let finish = Step::Finish {
        dealt_with: vec![],
        writes: vec![unchanged.clone()],
    };
    assert_eq!(step(vec![works(&[], vec![unchanged])], &spec()), finish);
}

#[test]
fn a_return_that_deals_with_nothing_and_hands_in_the_choice_its_cell_must_write_with_the_value_it_has_is_taken() {
    let s = must_write(&["verdict"]);
    let same = valued("verdict", "yes");
    let finish = Step::Finish {
        dealt_with: vec![],
        writes: vec![same.clone()],
    };
    assert_eq!(step(vec![works(&[], vec![same])], &s), finish);
    // A return that writes nothing of what it must hand in is still sent back for that alone.
    assert_eq!(
        step(vec![works(&[], vec![])], &s),
        send_back(vec![Unmet::NotHandedIn {
            block: "verdict".into()
        }])
    );
}

#[test]
fn a_return_of_a_round_run_by_nothing_new_may_deal_with_nothing() {
    // A run entered only for the results of its calls was run by no block.
    let mut s = spec();
    s.told.ran_by.clear();
    let finish = Step::Finish {
        dealt_with: vec![],
        writes: vec![prose("plan")],
    };
    assert_eq!(step(vec![works(&[], vec![prose("plan")])], &s), finish);
    assert_eq!(step(vec![asks_nothing()], &s), finish_asking());
}
