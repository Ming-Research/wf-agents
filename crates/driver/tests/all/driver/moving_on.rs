//! The engine's moving to another account at a usage limit, where the owner lets it: with the account in use at its
//! usage limit and the switch on, the engine checks every other account, each by the short request under it, takes of
//! those found well the one whose usage resets first, and the agents go on under it; it records that it took the
//! account, which account it left and when that account's limit resets. An account whose limit stands until a time to
//! come is not checked before it, one found at its limit is passed over until its own reset, a cause that is no
//! account's is checked again after the spacing of the checks, and an account whose token is refused is passed over for
//! the wait. Nothing moves for a cause that is not a usage limit, with the switch off, or while everything is paused.
//! The account the owner takes is checked at once, whatever the record of its limit says, and moved on from only after.
//! An account marked closed to moves is none of the engine's candidates: it is not checked nor taken at a limit, the
//! owner may still take it, and opened again it is checked and taken.

use decide::run::Failure;
use driver::outage::spacing;
use driver::{Found, Moved, Said, Wake, Window};
use store::{AccountAct, AccountTaker};

use super::outage::{agents_rounds, down, fails, two};
use super::*;

const HOUR: u64 = 3_600_000;

/// Two works of the plain flow, let on, each with its writer's first round under way under the first of these
/// accounts, which the owner added in this order and took.
fn under(names: &[&str]) -> (H, WorkNumber, WorkNumber) {
    let (mut h, a, b) = two();
    for name in names {
        h.add_account(name);
    }
    h.take_account(names[0]);
    h.ran_under(a, names[0]);
    h.ran_under(b, names[0]);
    (h, a, b)
}

/// What a check under an account finds where its usage limit stands until `resets`.
fn at_limit(resets: Option<Time>) -> Found {
    Found::Down {
        failure: Failure::UsageLimit,
        why: "You've hit your limit".to_string(),
        resets,
    }
}

/// The check to move to an account that the driver asks for next: when, and under which account.
fn asked(h: &H) -> Option<(Time, String)> {
    let wake = h.d().wake()?;
    let at = wake.at;
    wake.candidate.map(|check| (at, check.account))
}

/// The check to move that is asked for now, as it is under way under `account` when something else happens.
fn under_way(h: &H, account: &str) -> driver::CandidateCheck {
    let mut check = (h.d().wake().and_then(|wake| wake.candidate)).expect("a check is asked for");
    check.account = account.to_string();
    check
}

// The switch is off until the owner switches it on: the same history that moves with it on moves nothing with it off,
// the wait's own check waits for the reset, and a check found well under another account takes nothing; switched on
// afterwards, the account that was found well is taken at once.
#[test]
fn with_the_switch_off_the_same_history_moves_nothing() {
    let (mut h, a, _) = under(&["first", "second"]);
    assert!(!h.d().moving_on(), "off until it is switched on");
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    assert!(!h.d().outage().expect("the wait stands").may_move);
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at: resets,
            check: true,
            candidate: None,
            look_at_host: false
        }),
        "only the wait's own check, at the reset"
    );
    h.set_moving_on(true);
    let wake = h.d().wake().expect("a candidate check is asked for");
    let check = wake.candidate.expect("the check for a move");
    h.set_moving_on(false);
    let at = Time(h.clock + 1);
    assert_eq!(h.finish_candidate(at, wake.at, &check, Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(h.engine_moves(), vec![]);
    assert!(h.d().outage().expect("the wait stands").holds());
    let todos = h.set_moving_on(true);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
}

// The accounts are all checked before one is taken, so that the one taken is the one whose usage resets first: the
// second found well is not taken while the third was never checked; with no usage known of either, the order added.
#[test]
fn with_the_switch_on_a_usage_limit_moves_the_agents_to_an_account_found_well_once_each_other_was_checked() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    assert!(h.d().moving_on());
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.may_move && outage.holds());
    // The accounts are checked in the order they were added, the first at once, none before the one before it.
    let wake = h.d().wake().expect("a check is asked for");
    assert_eq!(
        (wake.at, wake.candidate.as_ref().map(|check| check.account.as_str())),
        (outage.met, Some("second"))
    );
    assert!(wake.check && !wake.look_at_host);
    assert_eq!(h.tick_candidate(wake.at, "second", Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"), "the third was never checked");
    let (at, account) = asked(&h).expect("the third is checked");
    assert_eq!(account, "third");
    let todos = h.tick_candidate(at, "third", Found::Well);
    assert_eq!(
        h.d().accounts().in_use(),
        Some("second"),
        "no usage is known of either: the order added"
    );
    // The check that found the second well is the one the account taken is given: the first's limit holds no round under
    // it, and nothing more is asked.
    assert_eq!(h.d().outage(), None, "the second was found well");
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(
        h.engine_moves(),
        vec![Moved {
            at,
            from: Some("first".to_string()),
            to: "second".to_string(),
            by: AccountTaker::Engine,
            left_resets: Some(resets),
            left_ceiling: None,
        }]
    );
    let record = h
        .d()
        .accounts()
        .every_record()
        .last()
        .cloned()
        .expect("the take is kept");
    assert_eq!((record.what, record.taker), (AccountAct::Taken, AccountTaker::Engine));
    assert_eq!(h.d().wake(), None, "no account is checked more");
    // The first's limit stands, though no round runs under it.
    assert_eq!(
        h.d().limits().get("first").map(|limit| limit.resets),
        Some(Some(resets))
    );
}

// An account closed to moves is neither checked nor taken at a usage limit: of three accounts the second is closed, the
// checks are asked for the third alone, and the engine takes the third though the second would have been found well.
#[test]
fn an_account_closed_to_moves_is_neither_checked_nor_taken_at_a_limit() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    h.set_open_to_moves("second", false);
    assert_eq!(h.d().accounts().open_to_moves("second"), Some(false));
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let (at, account) = asked(&h).expect("a check is asked for");
    assert_eq!(account, "third", "the second is not asked for");
    let todos = h.tick_candidate(at, "third", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("third"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    let moves = h.engine_moves();
    assert_eq!(moves.len(), 1);
    assert_eq!(
        (moves[0].from.as_deref(), moves[0].to.as_str()),
        (Some("first"), "third")
    );
}

// With every other account closed to moves the engine has none to move to: no check is asked for, the wait stands to its
// own check at the reset, and nothing is taken; the owner may still take the account, which is taken as any is.
#[test]
fn with_every_other_account_closed_the_wait_stands_and_the_owner_may_still_take_one() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    h.set_open_to_moves("second", false);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds() && !outage.may_move, "no account is left to move to");
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at: resets,
            check: true,
            candidate: None,
            look_at_host: false
        }),
        "only the wait's own check, at the reset"
    );
    assert_eq!(h.engine_moves(), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    h.take_account("second");
    assert_eq!(
        h.d().accounts().in_use(),
        Some("second"),
        "the owner takes a closed account"
    );
}

// An account opened again in the wait is checked and taken as any is: the same wait that moved nowhere moves to it, once
// it is found well, and the move is the engine's.
#[test]
fn an_account_opened_again_in_the_wait_is_checked_and_taken() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    h.set_open_to_moves("second", false);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    assert_eq!(asked(&h), None, "none to check while the second is closed");
    h.set_open_to_moves("second", true);
    let (at, account) = asked(&h).expect("the second is checked once opened");
    assert_eq!(account, "second");
    let todos = h.tick_candidate(at, "second", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.engine_moves().len(), 1);
}

// An account a check found well and that is closed afterwards is not taken, though no other account was left to check:
// the third found well is taken in its place.
#[test]
fn an_account_found_well_and_closed_before_the_move_is_not_taken() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let (at, account) = asked(&h).expect("a check is asked for");
    assert_eq!(account, "second");
    assert_eq!(h.tick_candidate(at, "second", Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"), "the third is not checked yet");
    h.set_open_to_moves("second", false);
    let (at, account) = asked(&h).expect("the third is checked");
    assert_eq!(account, "third");
    h.tick_candidate(at, "third", Found::Well);
    assert_eq!(
        h.d().accounts().in_use(),
        Some("third"),
        "the closed second was found well and is passed over"
    );
}

// A mark that leaves the account as it is keeps no record, and a mark of an account that is not there is refused. Fails
// where either is kept as a change.
#[test]
fn a_mark_that_leaves_an_account_as_it_is_is_no_record_and_an_account_not_there_is_refused() {
    let (mut h, _, _) = under(&["first", "second"]);
    let before = h.d().accounts().every_record().len();
    h.set_open_to_moves("second", true);
    assert_eq!(
        h.d().accounts().every_record().len(),
        before,
        "an account added is open already"
    );
    h.set_open_to_moves("second", false);
    assert_eq!(h.d().accounts().every_record().len(), before + 1);
    h.set_open_to_moves("second", false);
    assert_eq!(h.d().accounts().every_record().len(), before + 1, "closed already");
    let now = h.now();
    assert!(
        h.dm().set_open_to_moves(now, "nobody", true).is_err(),
        "no such account"
    );
}

// The mark is kept in the store: opened again, the driver reads each account as it was marked, and what it was marked
// before an account was removed and added again does not hold for the account added again.
#[test]
fn a_mark_survives_reopening_and_an_account_added_again_starts_open() {
    let (mut h, _, _) = under(&["first", "second"]);
    h.set_open_to_moves("second", false);
    h.reopen();
    assert_eq!(h.d().accounts().open_to_moves("second"), Some(false));
    assert_eq!(h.d().accounts().open_to_moves("first"), Some(true));
    h.remove_account("second");
    h.add_account("second");
    assert_eq!(h.d().accounts().open_to_moves("second"), Some(true));
    h.reopen();
    assert_eq!(h.d().accounts().open_to_moves("second"), Some(true));
}

// What the engine took, who took it and what it left is kept in the store: opened again, the driver reads it so.
#[test]
fn a_move_survives_reopening() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let wake = h.d().wake().expect("a check is asked for");
    h.tick_candidate(wake.at, "second", Found::Well);
    let moves = h.engine_moves();
    assert_eq!(moves.len(), 1);
    h.reopen();
    assert!(h.d().moving_on());
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(h.engine_moves(), moves);
}

// An account whose usage limit stands, from a round under it that met it, until a time to come is not checked: the
// next one is.
#[test]
fn an_account_whose_limit_stands_with_a_reset_to_come_is_not_checked() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    let first_resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    // The owner takes the second, which is checked at once; the round that met the limit is run again under it, and
    // meets one of its own.
    h.take_account("second");
    h.tick(Time(h.clock), Some(Found::Well));
    h.ran_under(a, "second");
    h.set_moving_on(true);
    let second_resets = Time(h.clock + HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(second_resets));
    let outage = h.d().outage().expect("the wait stands");
    // The first's limit stands until a time to come: the third is checked, and the first is not.
    assert_eq!(asked(&h), Some((outage.met, "third".to_string())));
    #[cfg(debug_assertions)]
    for (path, reads) in [
        ("outage", driver::fork_reads::count(|| h.d().outage()).1),
        ("wake", driver::fork_reads::count(|| asked(&h)).1),
    ] {
        assert_eq!(reads.earliest_searches, 0, "{path} only needs candidates' resets");
        assert_eq!(reads.limits, 2, "{path} considers the first and third accounts");
        assert_eq!(reads.failures, 1, "{path} reads the first account's latest failure");
    }
    let todos = h.tick_candidate(outage.met, "third", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("third"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 3)]);
    let moves = h.engine_moves();
    assert_eq!(moves.len(), 1, "the engine took the third only");
    assert_eq!(
        (moves[0].from.as_deref(), moves[0].to.as_str(), moves[0].left_resets),
        (Some("second"), "third", Some(second_resets))
    );
}

// Two accounts at their limits are not handed the agents back and forth: the one left stands at its limit until its
// reset, and is checked again at it and not before.
#[test]
fn two_accounts_at_their_limits_do_not_hand_the_agents_back_and_forth() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let first_resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    let wake = h.d().wake().expect("a check is asked for");
    h.tick_candidate(wake.at, "second", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    h.ran_under(a, "second");
    let second_resets = Time(h.clock + HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(second_resets));
    assert!(h.d().outage().expect("the wait stands").holds());
    assert!(
        !h.d().outage().expect("the wait stands").may_move,
        "the first's limit stands until its reset"
    );
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at: second_resets,
            check: true,
            candidate: None,
            look_at_host: false
        }),
        "the second's own check, at its reset, comes before the first's"
    );
    assert_eq!(h.engine_moves().len(), 1, "no second move");
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    // The first resets after the second: at the first's reset the first is the one checked, and is taken.
    h.tick(second_resets, Some(at_limit(Some(first_resets))));
    assert_eq!(asked(&h), Some((first_resets, "first".to_string())));
    h.tick_candidate(first_resets, "first", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(h.engine_moves().len(), 2);
}

// An account found at its limit with its reset said is passed over until that reset, and the next is checked; at the
// reset it is checked again.
#[test]
fn a_candidate_found_at_its_limit_with_a_reset_is_passed_over_until_it_and_the_next_is_checked() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    let first_resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    let (at, account) = asked(&h).expect("a check is asked for");
    assert_eq!(account, "second");
    let second_resets = Time(at.0 + HOUR);
    assert_eq!(h.tick_candidate(at, "second", at_limit(Some(second_resets))), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    // The third is next, at once; a refused token passes it over for the wait.
    let (at, account) = asked(&h).expect("the next check is asked for");
    assert_eq!(account, "third");
    h.tick_candidate(at, "third", down(Failure::CannotRun));
    // The second is checked again at its reset, before the first's own check at its reset.
    assert_eq!(asked(&h), Some((second_resets, "second".to_string())));
    let todos = h.tick_candidate(second_resets, "second", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.engine_moves()[0].left_resets, Some(first_resets));
}

// A cause that is no account's, or a limit with no reset said, is checked again after the spacing of the checks, and
// is not passed over.
#[test]
fn a_candidate_found_at_its_limit_with_no_reset_or_met_offline_or_unavailable_is_checked_again_after_the_spacing() {
    for found in [at_limit(None), down(Failure::Offline), down(Failure::Unavailable)] {
        let (mut h, a, _) = under(&["first", "second"]);
        h.set_moving_on(true);
        let resets = Time(h.clock + 3 * HOUR);
        fails(&mut h, a, Failure::UsageLimit, Some(resets));
        let (at, _) = asked(&h).expect("a check is asked for");
        h.tick_candidate(at, "second", found.clone());
        let next = Time(at.0 + spacing(1));
        assert_eq!(asked(&h), Some((next, "second".to_string())), "{found:?}");
        assert!(h.d().outage().expect("the wait stands").may_move, "{found:?}");
        h.tick_candidate(next, "second", found.clone());
        assert_eq!(
            asked(&h),
            Some((Time(next.0 + spacing(2)), "second".to_string())),
            "{found:?}"
        );
        assert_eq!(h.d().accounts().in_use(), Some("first"));
        // Found well at last, it is taken.
        let (at, _) = asked(&h).expect("a check is asked for");
        h.tick_candidate(at, "second", Found::Well);
        assert_eq!(h.d().accounts().in_use(), Some("second"), "{found:?}");
    }
}

// An account whose token is refused is passed over for the wait, and is no account the wait may yet move to.
#[test]
fn a_candidate_whose_token_is_refused_is_passed_over_for_the_wait() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let (at, _) = asked(&h).expect("a check is asked for");
    h.tick_candidate(at, "second", down(Failure::CannotRun));
    assert_eq!(asked(&h), None);
    assert!(!h.d().outage().expect("the wait stands").may_move);
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at: resets,
            check: true,
            candidate: None,
            look_at_host: false
        }),
        "only the wait's own check, at the reset"
    );
    assert_eq!(h.d().accounts().in_use(), Some("first"));
}

// An account added again under a removed name is another account: what a check found of the removed one in this wait
// is no check of it, so it is checked. Fails where the check is kept by the name. Milliseconds.
#[test]
fn a_candidate_added_again_under_a_removed_name_is_checked() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let (at, name) = asked(&h).expect("a check is asked for");
    assert_eq!(name, "second");
    h.tick_candidate(at, "second", down(Failure::CannotRun));
    h.remove_account("second");
    h.add_account("second");
    let (at, name) = asked(&h).expect("a check is asked for");
    assert_eq!(name, "third", "never checked, and now the first of those added");
    h.tick_candidate(at, "third", down(Failure::CannotRun));
    assert_eq!(asked(&h).map(|(_, name)| name), Some("second".to_string()));
}

// A candidate added again under a removed name has none of the removed one's limit, so it is checked at once and not
// at that limit's reset. Reference: crates/driver/src/outage.rs (an account added again is another account) and the
// move's candidates ([`driver::outage`]: a candidate whose limit stands is checked at its reset). Fails where the
// removed account's reset is kept by the name. Milliseconds.
#[test]
fn a_candidate_added_again_under_a_removed_name_is_not_waited_for_until_the_removed_ones_reset() {
    let (mut h, a, b) = under(&["first", "second"]);
    h.take_account("second");
    h.ran_under(a, "second");
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("first");
    // The first is found well, so that nothing is held as the second is removed.
    let now = Time(h.clock);
    h.tick(now, Some(Found::Well));
    h.remove_account("second");
    h.add_account("second");
    h.set_moving_on(true);
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    let met = h.d().outage().expect("the wait stands").met;
    assert_eq!(asked(&h), Some((met, "second".to_string())));
}

// Only a usage limit of the account in use is moved off: a cause every account shares is waited out as it is, and no
// check under another account is asked for then.
#[test]
fn nothing_moves_for_a_cause_that_is_not_the_usage_limit_of_the_account_in_use() {
    for failure in [Failure::Offline, Failure::CannotRun, Failure::Unavailable] {
        let (mut h, a, _) = under(&["first", "second"]);
        h.set_moving_on(true);
        fails(&mut h, a, failure, None);
        assert_eq!(asked(&h), None, "{failure:?}");
        assert!(!h.d().outage().expect("the wait stands").may_move, "{failure:?}");
        assert_eq!(h.d().accounts().in_use(), Some("first"), "{failure:?}");
        assert_eq!(h.engine_moves(), vec![], "{failure:?}");
    }
}

// While every item is closed nothing is checked to move and nothing moves, though a check was found well; opened again,
// the account found well is taken.
#[test]
fn nothing_moves_while_every_item_is_closed_and_the_account_found_well_is_taken_when_they_are_opened() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let (at, _) = asked(&h).expect("a check is asked for");
    let check = under_way(&h, "second");
    h.close_all();
    assert_eq!(asked(&h), None, "no check is asked for while every item is closed");
    // The check that was under way as the items were closed comes back found well.
    assert_eq!(h.finish_candidate(at, at, &check, Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    let todos = h.open_all();
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.engine_moves().len(), 1);
}

// An account found well while every item was closed is taken as soon as one item is opened, as it is when all are.
#[test]
fn the_account_found_well_while_every_item_was_closed_is_taken_when_one_item_is_opened() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let (at, _) = asked(&h).expect("a check is asked for");
    let check = under_way(&h, "second");
    h.close_all();
    assert_eq!(h.finish_candidate(at, at, &check, Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    let todos = h.let_on(a);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.engine_moves().len(), 1);
}

// An account found well in one wait is not taken in a later wait: a check speaks of the wait it was taken in
// ([`driver::Driver::tick`]), and a wait ends when a round that began after its latest failed round comes back, so the
// limit met again after that is a new wait, in which the account is checked again.
#[test]
fn an_account_found_well_in_an_earlier_wait_is_not_taken_in_a_later_one() {
    let (mut h, a, b) = under(&["first", "second"]);
    let first_resets = Time(h.clock + HOUR);
    h.set_moving_on(true);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    let check = under_way(&h, "second");
    // Found well after the switch was turned off while the check was under way: kept, and taken by nobody.
    h.set_moving_on(false);
    let at = Time(h.clock + 1);
    assert_eq!(h.finish_candidate(at, at, &check, Found::Well), vec![]);
    // The first's own check at its reset finds it well, the round is handed out again, and it comes back: the wait ends.
    let todos = h.tick(first_resets, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    h.ran_under(a, "first");
    h.hands_in(a, &[("text", None)]);
    assert_eq!(h.d().outage(), None, "a round begun after the failed one came back");
    // The other work's round, begun before, meets the limit under the first again: a new wait.
    let second_resets = Time(h.clock + 5 * HOUR);
    fails(&mut h, b, Failure::UsageLimit, Some(second_resets));
    let outage = h.d().outage().expect("a new wait stands");
    assert!(outage.holds());
    // Switched on, the account is checked in this wait, and not taken for what was found in the one before.
    let todos = h.set_moving_on(true);
    assert_eq!(agents_rounds(&todos), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(h.engine_moves(), vec![]);
    assert_eq!(asked(&h), Some((outage.met, "second".to_string())));
}

// An account the owner removes after a check found it well is not moved to, and the next account is checked: the
// engine moves only to the accounts the owner lists.
#[test]
fn an_account_removed_after_it_was_found_well_is_not_taken() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    let resets = Time(h.clock + 3 * HOUR);
    h.set_moving_on(true);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let check = under_way(&h, "second");
    h.set_moving_on(false);
    let at = Time(h.clock + 1);
    h.finish_candidate(at, at, &check, Found::Well);
    h.remove_account("second");
    let todos = h.set_moving_on(true);
    assert_eq!(agents_rounds(&todos), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(h.engine_moves(), vec![]);
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.may_move);
    assert_eq!(asked(&h), Some((outage.met, "third".to_string())));
}

// What the move records of the account left is the reset the wait last said of it: where the account's own check at
// its first reset found its limit standing until a later time, that later time.
#[test]
fn the_move_records_the_latest_reset_the_wait_said_of_the_account_it_left() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let first_resets = Time(h.clock + HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    // The candidate is asked for at once; take the first's own check before it is answered.
    let later = Time(first_resets.0 + 4 * HOUR);
    h.tick(
        first_resets,
        Some(Found::Down {
            failure: Failure::UsageLimit,
            why: "You've hit your limit".to_string(),
            resets: Some(later),
        }),
    );
    let wake = h.d().wake().expect("a check is asked for");
    assert_eq!(
        wake.candidate.as_ref().map(|check| check.account.as_str()),
        Some("second")
    );
    let todos = h.tick_candidate(Time(wake.at.0.max(first_resets.0 + 1)), "second", Found::Well);
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    let moves = h.engine_moves();
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].left_resets, Some(later));
}

// The owner takes another account at the limit of the one in use: the account taken is checked at once, the engine moves
// on from it only after a check has spoken of it, and one found at its own limit is moved on from to the next.
#[test]
fn an_account_the_owner_took_and_the_check_found_at_its_limit_is_moved_on_from() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    let first_resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    h.take_account("second");
    let outage = h.d().outage().expect("the wait stands until the second is checked");
    assert!(
        outage.unchecked() && !outage.may_move,
        "no account is moved to before the second is checked"
    );
    let now = Time(h.clock);
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at: now,
            check: true,
            candidate: None,
            look_at_host: false
        }),
        "the second is checked at once, not at the first's reset"
    );
    let second_resets = Time(h.clock + HOUR);
    h.tick(now, Some(at_limit(Some(second_resets))));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds() && !outage.unchecked() && outage.may_move);
    let (at, account) = asked(&h).expect("the third is checked: the first's limit stands until its reset");
    assert_eq!(account, "third");
    let todos = h.tick_candidate(at, "third", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("third"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.engine_moves()[0].from.as_deref(), Some("second"));
}

// The check under an account the owner took says its limit resets at a time that has already passed: the move off it
// records no reset, since a time that is not after the move says nothing of when the account may be used again, and the
// page then says only that it was at its limit.
#[test]
fn a_move_records_no_reset_of_the_account_left_that_is_not_after_the_move() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    let first_resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    h.take_account("second");
    let now = Time(h.clock);
    h.tick(now, Some(at_limit(Some(Time(now.0 - HOUR)))));
    let (at, account) = asked(&h).expect("the third is checked");
    assert_eq!(account, "third");
    h.tick_candidate(at, "third", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("third"));
    let moves = h.engine_moves();
    assert_eq!(moves.len(), 1);
    assert_eq!(
        (moves[0].from.as_deref(), moves[0].left_resets),
        (Some("second"), None),
        "the reset said was an hour before the move"
    );
}

// The wait is the first account's limit, which resets in three hours; the owner takes the second, whose own check says
// its limit stands and names no time. The move off the second records no time: not the first's reset, which is another
// account's and which the wait still holds, so that the page does not say the second is usable again when the first's
// limit ends.
#[test]
fn a_move_records_the_reset_of_the_account_left_and_never_the_one_the_wait_holds_of_another() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    let first_resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    h.take_account("second");
    let now = Time(h.clock);
    h.tick(now, Some(at_limit(None)));
    let (at, account) = asked(&h).expect("the third is checked");
    assert_eq!(account, "third");
    h.tick_candidate(at, "third", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("third"));
    let moves = h.engine_moves();
    assert_eq!(moves.len(), 1);
    assert_eq!(
        (moves[0].from.as_deref(), moves[0].left_resets),
        (Some("second"), None),
        "the first's reset, {first_resets:?}, is not the second's"
    );
}

// A check to move to an account says nothing of the account once the owner has taken it: where the round run again
// under it met its limit while the check was under way, the answer that comes late ends nothing of that wait.
#[test]
fn a_check_to_move_to_an_account_that_was_taken_while_it_ran_ends_nothing() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let first_resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    let (_, account) = asked(&h).expect("a check is asked for");
    assert_eq!(account, "second");
    let check = under_way(&h, "second");
    // While it is under way the owner takes the account, which is checked at once, and the round run again under it
    // meets its limit.
    h.take_account("second");
    h.tick(Time(h.clock), Some(Found::Well));
    h.ran_under(a, "second");
    let second_resets = Time(h.clock + HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(second_resets));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds());
    // The check's answer comes late: it does not end the wait of the account's own limit.
    let late = Time(h.clock + 1);
    assert_eq!(h.finish_candidate(late, late, &check, Found::Well), vec![]);
    let after = h.d().outage().expect("the wait stands still");
    assert!(after.holds(), "{after:?}");
    assert_eq!(after.checked, outage.checked, "the late check was passed over");
}

// A usage limit that holds the rounds, the engine moving on or not, is no wait on the owner: it is the engine's to wait
// out or move off.
#[test]
fn a_usage_limit_is_not_a_wait_on_the_owner() {
    for moving in [false, true] {
        let (mut h, a, b) = under(&["first", "second"]);
        h.set_moving_on(moving);
        let resets = Time(h.clock + HOUR);
        fails(&mut h, a, Failure::UsageLimit, Some(resets));
        assert!(h.d().outage().expect("the wait stands").holds());
        let at_once = h.d().at_once();
        for work in [a, b] {
            let view = h.d().view_at(work, &at_once).expect("the work has a view");
            let held = h.d().held_at(work, &at_once);
            assert!(
                h.d().waits_on_owner_at(work, &view, held, &at_once).is_empty(),
                "moving on: {moving}, work {}",
                work.0
            );
        }
        assert_eq!(at_once.cannot_run(), None);
    }
}

// An account the owner takes is checked at once, whatever a check of it kept from before says of when its limit resets
// and whatever its limit's record says: the owner may have reset it. Fails where the check kept holds the wait until
// the reset it said, as the check of the account taken was once asked for at that time.
#[test]
fn an_account_the_owner_takes_is_checked_at_once_though_a_check_kept_of_it_says_its_limit_resets_later() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    // The engine checked the second as a candidate and found it at its limit, until a time to come: the check is kept.
    let (at, account) = asked(&h).expect("a check is asked for");
    assert_eq!(account, "second");
    let second_resets = Time(at.0 + 2 * HOUR);
    h.tick_candidate(at, "second", at_limit(Some(second_resets)));
    // The owner has reset it since, and takes it.
    h.take_account("second");
    let outage = h.d().outage().expect("the wait stands until the second is checked");
    assert!(outage.holds() && outage.unchecked(), "{outage:?}");
    let now = Time(h.clock);
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at: now,
            check: true,
            candidate: None,
            look_at_host: false
        }),
        "checked at once, not at the reset the check kept says"
    );
    let todos = h.tick(now, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
}

// The owner takes back the account whose limit round stands, though the limit's record says it resets later: the
// account is checked at once, and found well, every work's round begins, and the limit stands no more: no wait says it
// and the account has no limit. Fails where one round goes first and the rest wait for it to come back (the account
// then keeps its limit until a round under it does), or where the account taken back is checked at the reset its
// limit's record says, which holds every round until then, as it did for an account the owner reset before the record
// said.
#[test]
fn an_account_taken_back_with_its_limit_standing_is_checked_at_once_and_found_well_it_lets_every_work_go_on() {
    let (mut h, a, b) = under(&["first", "second"]);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let todos = h.take_account("first");
    assert_eq!(agents_rounds(&todos), vec![]);
    let outage = h.d().outage().expect("the wait stands until the first is checked");
    assert!(outage.holds() && outage.moved && outage.unchecked(), "{outage:?}");
    assert_eq!(outage.reset(), None, "the record's reset is no basis");
    let now = Time(h.clock);
    let wake = h.d().wake().expect("a check is asked for");
    assert!((wake.at, wake.check) == (now, true), "{wake:?}");
    let todos = h.tick(now, Some(Found::Well));
    let mut given = agents_rounds(&todos);
    given.sort();
    assert_eq!(given, vec![(a, "write".to_string(), 2), (b, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None, "no wait says the old limit");
    assert!(!h.d().limits().contains_key("first"), "its limit stands no more");
}

// The engine does not move off an account the owner just took before it is checked, though another account has a check
// that found it well in this wait: a record of a limit older than the take is no reason to move. Moved on from once the
// check finds it at its limit, to the account found well.
#[test]
fn the_engine_does_not_move_off_an_account_the_owner_took_before_it_is_checked() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let wake = h.d().wake().expect("a check is asked for");
    let check = under_way(&h, "second");
    h.tick_candidate(wake.at, "second", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("second"), "the engine moved");
    h.ran_under(a, "second");
    h.hands_in(a, &[("text", None)]);
    assert_eq!(h.d().outage(), None, "a round under the second came back");
    // The owner takes the first back. The check kept of the second, found well before, is the engine's reason to move
    // off the first at once: it must wait for the first's own check.
    h.take_account("first");
    let outage = h.d().outage().expect("the first's own limit stands");
    assert!(outage.holds() && outage.unchecked(), "{outage:?}");
    let late = Time(h.clock + 1);
    // The check asked for in the earlier wait comes back found well in this one.
    assert_eq!(h.finish_candidate(late, late, &check, Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(h.engine_moves().len(), 1, "no second move before the first is checked");
    assert!(!h.d().outage().expect("the wait stands").may_move);
    // Found at its limit, it is moved on from at once to the account found well, which nothing else would ask to check.
    let now = Time(late.0 + 1);
    h.tick(now, Some(at_limit(Some(resets))));
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert!(
        h.d().outage().is_none_or(|outage| !outage.holds()),
        "no wait holds the rounds under the second, which a round has come back under"
    );
    assert_eq!(h.engine_moves().len(), 2);
    assert_eq!(
        (h.engine_moves()[0].from.as_deref(), h.engine_moves()[0].left_resets),
        (Some("first"), Some(resets))
    );
}

// What the owner took is in the store and the checks are not: opened again, the driver reads the account in use from
// the store and checks it at once, not at the reset its limit's record says; found well, it lets every work's round
// begin, the old limit standing in the records no more.
#[test]
fn after_a_restart_an_account_the_owner_took_with_its_limit_standing_is_checked_at_once() {
    let (mut h, a, b) = under(&["first", "second"]);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    h.take_account("first");
    h.reopen();
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds() && outage.unchecked(), "{outage:?}");
    let wake = h.d().wake().expect("a check is asked for");
    assert!(wake.check, "{wake:?}");
    assert!(wake.at.0 <= h.clock, "not at the reset: {wake:?}");
    // The driver pauses every work as it opens: the owner lets them on, and the check finds the account well.
    h.let_on(a);
    h.let_on(b);
    let todos = h.tick(Time(h.clock), Some(Found::Well));
    let mut given = agents_rounds(&todos);
    given.sort();
    assert_eq!(given, vec![(a, "write".to_string(), 2), (b, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None);
}

// A check that found the account well is of the outside before a later take of it: the owner takes the account again,
// and the limit that check ended stands again until the account is checked, at once. Fails where the account taken
// keeps the check that found it well, so that its old limit is no limit and nothing is checked.
#[test]
fn an_account_taken_again_after_a_check_found_it_well_is_checked_again_at_once() {
    let (mut h, a, _) = under(&["first", "second"]);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    h.take_account("first");
    h.tick(Time(h.clock), Some(Found::Well));
    assert_eq!(h.d().outage(), None, "the check found the account well");
    h.take_account("second");
    h.take_account("first");
    let outage = h
        .d()
        .outage()
        .expect("the old limit stands until the account is checked");
    assert!(outage.holds() && outage.unchecked(), "{outage:?}");
    let wake = h.d().wake().expect("a check is asked for");
    assert!(wake.check && wake.at.0 <= h.clock, "{wake:?}");
}

// A look is of the outside as it was when it began: one that began before the owner took the account is of the outside
// before the take, and does not bring back what the take put away, so the limit stands until the account is checked, at
// once; one that began after the take ends it. Fails where a look that began before the take ends the limit, or where
// one that began after it does not.
#[test]
fn a_look_that_began_before_the_account_was_taken_does_not_end_its_limit_and_one_after_does() {
    let (mut h, a, _) = under(&["first", "second"]);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let before = Time(h.clock);
    h.take_account("second");
    h.take_account("first");
    let at = Time(h.clock);
    assert_eq!(h.look_found(at, before, "first", Found::Well), vec![]);
    let outage = h.d().outage().expect("the limit stands until the account is checked");
    assert!(outage.holds() && outage.unchecked(), "{outage:?}");
    assert!(h.d().limits().contains_key("first"));
    let todos = h.look_found(at, at, "first", Found::Well);
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None);
    assert!(!h.d().limits().contains_key("first"));
}

// An account that is not in use keeps its usage limit, which the Settings view reads to show whether it can be used,
// until a check finds it well: the owner's look at it finds it well, and its limit stands no more, with no round to
// wait for. Fails where only a check of a wait ends the limit of an account that is not in use.
#[test]
fn a_look_that_finds_an_account_not_in_use_well_ends_its_limit() {
    let (mut h, a, _) = under(&["first", "second"]);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    assert!(
        h.d().limits().contains_key("first"),
        "the account left stands at its limit"
    );
    let at = Time(h.clock + 1_000);
    h.look_found(at, at, "first", Found::Well);
    assert!(!h.d().limits().contains_key("first"), "its limit stands no more");
}

// What the engine took keeps the check that found it well as its basis: the account moved to is not checked again, and
// the limit of the account left holds no round under it.
#[test]
fn an_account_the_engine_took_is_not_checked_again_after_the_check_that_found_it_well() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let wake = h.d().wake().expect("a check is asked for");
    h.tick_candidate(wake.at, "second", Found::Well);
    assert_eq!(
        h.d().outage(),
        None,
        "the check that found it well ended the limit: no check is asked for first"
    );
    assert_eq!(h.d().wake(), None);
}

/// What the service says of the usage of an account when its weekly window, the one a quota lapses at, resets at this
/// time.
fn weekly(resets: Time) -> Said {
    Said::Windows(vec![Window {
        name: "weekly".to_string(),
        utilization: Some(0.5),
        resets: Some(resets),
        allowed: true,
        length: None,
        lapses: true,
        refused: false,
    }])
}

/// What the service says when it names only a window that is not the one a quota lapses at, resetting at this time.
fn shorter(resets: Time) -> Said {
    Said::Windows(vec![Window {
        name: "shorter".to_string(),
        utilization: Some(0.9),
        resets: Some(resets),
        allowed: true,
        length: None,
        lapses: false,
        refused: false,
    }])
}

/// Three accounts, the first at its usage limit, the others checked and found well, in the order they were added; gives
/// which the engine took, none where it took none. `heard` is what the service said of each account's usage, told after
/// the limit and, where `restart` is set, after the driver was opened again: what is known of usage and the checks taken
/// are kept in memory, so a restart loses them, and the checks are asked for again once the owner lets a work on.
fn moves_to(heard: &[(&str, Said)], restart: bool) -> Option<String> {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    if restart {
        let (at, account) = asked(&h).expect("an account is checked");
        h.tick_candidate(at, &account, Found::Well);
        h.reopen();
        // The driver pauses every work as it opens, and nothing moves while none goes on: the owner lets one on.
        h.let_on(a);
    }
    let now = Time(h.clock);
    for (account, said) in heard {
        h.dm().heard_usage(now, account, said.clone());
    }
    for _ in 0..2 {
        let (at, account) = asked(&h).expect("an account is checked");
        h.tick_candidate(at, &account, Found::Well);
    }
    (h.d().accounts().in_use() != Some("first")).then(|| h.d().accounts().in_use().expect("one is in use").to_string())
}

// Of the accounts found well, the engine takes the one whose usage resets first, since what it has left unused is lost
// at its reset: not the first added, and an account whose reset is not known after those known. What a window that is
// not the one a quota lapses at says is no reset, so the accounts are never compared by different windows. Two cases
// show the driver's own wiring from what the service said (`heard_usage`) to the choice, which the unit tests of
// `resets_of` and `move_on` leave to it: the account that resets first is taken; and after a restart, which loses the
// checks and what was heard, both are asked for again and the account last reported by a shorter window alone, whose
// sooner reset is not the one that counts, is taken after the account whose weekly reset is known. That the order added
// decides where nothing is known, and ties, is shown by the test of the switch and by the unit test of `move_on`.
// Fails where the first found well is taken, where any window's reset counts, where an account of no known reset comes
// before one with a reset, or where a check taken before a restart is counted after it.
#[test]
fn of_the_accounts_found_well_the_engine_takes_the_one_whose_usage_resets_first() {
    let day = 24 * HOUR;
    let soon = |plus: u64| Time(START + plus);
    assert_eq!(
        moves_to(
            &[("second", weekly(soon(5 * day))), ("third", weekly(soon(2 * day)))],
            false
        )
        .as_deref(),
        Some("third"),
        "the third resets before the second"
    );
    assert_eq!(
        moves_to(
            &[("second", shorter(soon(day / 2))), ("third", weekly(soon(5 * day)))],
            true
        )
        .as_deref(),
        Some("third"),
        "the second's sooner reset is of a window a quota does not lapse at"
    );
}
