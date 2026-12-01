//! The engine's moving to another account at a usage limit, where the owner lets it: with the account in use at its
//! usage limit and the switch on, the engine checks the other accounts one at a time, in the order they were added,
//! each by the short request under it, takes the first that is found well, and the agents go on under it; it records
//! that it took the account, which account it left and when that account's limit resets. An account whose limit stands
//! until a time to come is not checked before it, one found at its limit is passed over until its own reset, a cause
//! that is no account's is checked again after the spacing of the checks, and an account whose token is refused is
//! passed over for the wait. Nothing moves for a cause that is not a usage limit, with the switch off, or while
//! everything is paused.

use decide::run::Failure;
use driver::outage::spacing;
use driver::{Found, Moved, Wake};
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
    wake.candidate.map(|account| (at, account))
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
    let at = Time(h.clock + 1);
    assert_eq!(h.tick_candidate(at, "second", Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(h.d().moves(), vec![]);
    assert!(h.d().outage().expect("the wait stands").holds());
    let todos = h.set_moving_on(true);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
}

#[test]
fn with_the_switch_on_a_usage_limit_moves_the_agents_to_the_first_account_a_check_finds_well() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    h.set_moving_on(true);
    assert!(h.d().moving_on());
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.may_move && outage.holds());
    // The accounts are checked in the order they were added, the first at once, none before the one before it.
    let wake = h.d().wake().expect("a check is asked for");
    assert_eq!((wake.at, wake.candidate.as_deref()), (outage.met, Some("second")));
    assert!(wake.check && !wake.look_at_host);
    let todos = h.tick_candidate(wake.at, "second", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    // The check that found the second well is the one the account taken is given: one round goes first, and nothing
    // more is asked of the third.
    let outage = h
        .d()
        .outage()
        .expect("the wait stands until a round under the second comes back");
    assert!(outage.moved && !outage.holds() && !outage.may_move, "{outage:?}");
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(
        h.d().moves(),
        vec![Moved {
            at: wake.at,
            from: Some("first".to_string()),
            to: "second".to_string(),
            left_resets: Some(resets),
        }]
    );
    let record = h.d().accounts().records().last().cloned().expect("the take is kept");
    assert_eq!((record.what, record.taker), (AccountAct::Taken, AccountTaker::Engine));
    assert_eq!(h.d().wake(), None, "the third is checked no more");
    // The first's limit stands, though no round runs under it.
    assert_eq!(
        h.d().limits().get("first").map(|limit| limit.resets),
        Some(Some(resets))
    );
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
    let moves = h.d().moves();
    assert_eq!(moves.len(), 1);
    h.reopen();
    assert!(h.d().moving_on());
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(h.d().moves(), moves);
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
    let todos = h.tick_candidate(outage.met, "third", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("third"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 3)]);
    let moves = h.d().moves();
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
    assert_eq!(h.d().moves().len(), 1, "no second move");
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    // The first resets after the second: at the first's reset the first is the one checked, and is taken.
    h.tick(second_resets, Some(at_limit(Some(first_resets))));
    assert_eq!(asked(&h), Some((first_resets, "first".to_string())));
    h.tick_candidate(first_resets, "first", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(h.d().moves().len(), 2);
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
    assert_eq!(h.d().moves()[0].left_resets, Some(first_resets));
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

// Only a usage limit of the account in use is moved off: a cause every account shares is waited out as it is, and a
// check found well under another account takes nothing then.
#[test]
fn nothing_moves_for_a_cause_that_is_not_the_usage_limit_of_the_account_in_use() {
    for failure in [Failure::Offline, Failure::CannotRun, Failure::Unavailable] {
        let (mut h, a, _) = under(&["first", "second"]);
        h.set_moving_on(true);
        fails(&mut h, a, failure, None);
        assert_eq!(asked(&h), None, "{failure:?}");
        assert!(!h.d().outage().expect("the wait stands").may_move, "{failure:?}");
        let at = Time(h.clock + 1);
        assert_eq!(h.tick_candidate(at, "second", Found::Well), vec![], "{failure:?}");
        assert_eq!(h.d().accounts().in_use(), Some("first"), "{failure:?}");
        assert_eq!(h.d().moves(), vec![], "{failure:?}");
    }
}

// While every work is paused nothing is checked to move and nothing moves, though a check was found well; let on, the
// account found well is taken.
#[test]
fn nothing_moves_while_every_work_is_paused_and_the_account_found_well_is_taken_when_they_are_let_on() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let (at, _) = asked(&h).expect("a check is asked for");
    h.pause_all();
    assert_eq!(asked(&h), None, "no check is asked for while every work is paused");
    assert_eq!(h.tick_candidate(at, "second", Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    let todos = h.start_all();
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.d().moves().len(), 1);
}

// An account found well while every work was paused is taken as soon as one work is let on, as it is when all are.
#[test]
fn the_account_found_well_while_every_work_was_paused_is_taken_when_one_work_is_let_on() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let (at, _) = asked(&h).expect("a check is asked for");
    h.pause_all();
    assert_eq!(h.tick_candidate(at, "second", Found::Well), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    let todos = h.let_on(a);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.d().moves().len(), 1);
}

// An account found well in one wait is not taken in a later wait: a check speaks of the wait it was taken in
// ([`driver::Driver::tick`]), and a wait ends when a round that began after its latest failed round comes back, so the
// limit met again after that is a new wait, in which the account is checked again.
#[test]
fn an_account_found_well_in_an_earlier_wait_is_not_taken_in_a_later_one() {
    let (mut h, a, b) = under(&["first", "second"]);
    let first_resets = Time(h.clock + HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    // Found well while the switch is off: kept, and taken by nobody.
    let at = Time(h.clock + 1);
    assert_eq!(h.tick_candidate(at, "second", Found::Well), vec![]);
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
    assert_eq!(h.d().moves(), vec![]);
    assert_eq!(asked(&h), Some((outage.met, "second".to_string())));
}

// An account the owner removes after a check found it well is not moved to, and the next account is checked: the
// engine moves only to the accounts the owner lists.
#[test]
fn an_account_removed_after_it_was_found_well_is_not_taken() {
    let (mut h, a, _) = under(&["first", "second", "third"]);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let at = Time(h.clock + 1);
    h.tick_candidate(at, "second", Found::Well);
    h.remove_account("second");
    let todos = h.set_moving_on(true);
    assert_eq!(agents_rounds(&todos), vec![]);
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(h.d().moves(), vec![]);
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
    assert_eq!(wake.candidate.as_deref(), Some("second"));
    let todos = h.tick_candidate(Time(wake.at.0.max(first_resets.0 + 1)), "second", Found::Well);
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    let moves = h.d().moves();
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
    assert_eq!(h.d().moves()[0].from.as_deref(), Some("second"));
}

// A check to move to an account is of the outside as it was when the check began: one that began before the account was
// taken and met its limit says nothing of that limit, and ends nothing, whenever its answer comes.
#[test]
fn a_check_to_move_to_an_account_that_began_before_it_met_its_limit_ends_nothing() {
    let (mut h, a, _) = under(&["first", "second"]);
    h.set_moving_on(true);
    let first_resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(first_resets));
    let (began, account) = asked(&h).expect("a check is asked for");
    assert_eq!(account, "second");
    // While it is under way the owner takes the account, which is checked at once, and the round run again under it
    // meets its limit.
    h.take_account("second");
    h.tick(Time(h.clock), Some(Found::Well));
    h.ran_under(a, "second");
    let second_resets = Time(h.clock + HOUR);
    fails(&mut h, a, Failure::UsageLimit, Some(second_resets));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds());
    // The check's answer comes late: it says nothing of the limit met since.
    let late = Time(h.clock + 1);
    assert_eq!(h.tick_candidate_begun(late, began, "second", Found::Well), vec![]);
    let after = h.d().outage().expect("the wait stands still");
    assert!(after.holds(), "{after:?}");
    assert_eq!(after.checked, outage.checked, "the late check was passed over");
    let outage = after;
    // A check that began after the limit was met counts.
    h.tick_candidate_begun(late, outage.met, "second", Found::Well);
    assert!(!h.d().outage().expect("it stands until a round comes back").holds());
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
