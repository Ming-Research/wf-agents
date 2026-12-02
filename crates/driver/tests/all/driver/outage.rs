//! A wait every work shares: a round of an agent that failed for a cause outside every work holds the agents' rounds
//! of every work from that first one, as one fact worked out from all their records; the engine checks the outside by
//! itself, at times that grow longer while it stays down, giving no round and touching no work's session, and every
//! work goes on once a check finds it well. The engine's own acts go on meanwhile, and no work is paused for it. An act
//! that fails for want of the network to its host holds the acts of every work, and only those, until a look at the
//! host reaches it and the host answers the act that goes first, or that act comes back. A usage limit is its account's
//! own: taking another account has the outside checked at once under it, and then one round goes first, as after any
//! cause every account has; the limit holds the rounds again only if its own account is taken back. A check is of the
//! outside as it was when it began.

use std::collections::{BTreeMap, BTreeSet};

use decide::run::{Failure, PASSING};
use driver::outage::{LONGEST_CHECK, PROBE, spacing};
use driver::{Found, Until, Wake};

use super::*;

/// The round of the work under way fails for a cause of this kind, its usage limit resetting at `resets`.
pub(super) fn fails(h: &mut H, work: WorkNumber, failure: Failure, resets: Option<Time>) -> Vec<Todo> {
    let (run, ..) = h.round(work);
    let spent = h.spent();
    let event = Event::Failed {
        run,
        why: format!("it failed: {failure:?}"),
        failure,
        resets,
        hindrance: None,
        spent,
    };
    h.on(work, event)
}

/// Two works of the plain flow, let on, each with its writer's first round under way.
pub(super) fn two() -> (H, WorkNumber, WorkNumber) {
    let mut h = H::new();
    let (_, a) = h.add(new_item("a", &[], "plain"));
    let (_, b) = h.add(new_item("b", &[], "plain"));
    h.let_on(a);
    h.let_on(b);
    (h, a, b)
}

/// The rounds of agents' cells given among these.
pub(super) fn agents_rounds(todos: &[Todo]) -> Vec<(WorkNumber, String, usize)> {
    (todos.iter())
        .filter_map(|t| match &t.effect {
            Effect::Round { cell, number, .. } if cell.as_str() != "merge" => Some((t.work, cell.to_string(), *number)),
            _ => None,
        })
        .collect()
}

/// What a check finds down, of this kind.
pub(super) fn down(failure: Failure) -> Found {
    Found::Down {
        failure,
        why: format!("the check found: {failure:?}"),
        resets: None,
    }
}

/// The check the driver asks for next: when, as the wake says it.
fn next_check(h: &H) -> Time {
    let wake = h.d().wake().expect("the driver asks to be woken");
    assert!(wake.check, "{wake:?}");
    wake.at
}

/// The kinds of cause outside every work, the same for all.
const OUTSIDE: [Failure; 4] = [
    Failure::CannotRun,
    Failure::UsageLimit,
    Failure::Offline,
    Failure::Unavailable,
];

// The first round that meets a cause outside every work holds every work's next agent's round, its own included, and
// pauses none; a work let on meanwhile begins nothing. A round that began before goes on to its end, and its work's
// engine act after it goes on.
#[test]
fn the_first_round_that_meets_the_outside_down_holds_every_works_next_round_and_pauses_none() {
    for failure in OUTSIDE {
        let (mut h, a, b) = two();
        assert_eq!(fails(&mut h, a, failure, None), vec![], "{failure:?}");
        assert!(!decide::paused(&h.d().work(a).unwrap().work.records), "{failure:?}");
        let outage = h.d().outage().expect("the wait stands");
        assert_eq!((outage.failure, outage.work), (failure, a));
        assert!(outage.holds(), "{failure:?}");
        let todos = h.hands_in(b, &[("text", None)]);
        assert_eq!(rounds(&todos), vec![(b, "merge".to_string(), 1)], "{failure:?}");
        assert!(
            h.d().outage().is_some(),
            "a round begun before the failure lifts nothing"
        );
        let (_, c) = h.add(new_item("c", &[], "plain"));
        assert_eq!(agents_rounds(&h.let_on(c)), vec![], "{failure:?}");
    }
}

// While the outside is down the driver asks for nothing but checks of it, each later than the one before, from half
// a minute after the round that met it up to a bound, and gives no round of any work: no work's session is touched.
#[test]
fn while_the_checks_find_the_outside_down_no_round_begins_and_the_checks_grow_longer_to_a_bound() {
    for failure in OUTSIDE {
        let (mut h, a, b) = two();
        fails(&mut h, a, failure, None);
        fails(&mut h, b, failure, None);
        let met = h.d().outage().expect("the wait stands").met;
        let mut at = Time(met.0 + PROBE);
        for taken in 0..12 {
            assert_eq!(next_check(&h), at, "{failure:?}, check {taken}");
            assert_eq!(h.tick(Time(at.0 - 1), None), vec![], "nothing begins before its time");
            assert_eq!(h.tick(at, Some(down(failure))), vec![], "{failure:?}: a round began");
            at = Time(at.0 + spacing(taken + 1));
        }
        assert_eq!(spacing(12), LONGEST_CHECK);
        let outage = h.d().outage().expect("the wait stands");
        assert_eq!(outage.checked.as_ref().map(|c| c.taken), Some(12));
        assert_eq!(
            outage.down(),
            (failure, format!("the check found: {failure:?}").as_str())
        );
        assert_eq!(outage.until(), Until::Checked { at });
    }
}

// A check that finds the outside well lets one round go first: that of the work whose round met the cause first, run
// again, which tries the outside for every work. The wait holds every other round until the service answers that one
// or it comes back, which ends it, and the others go on from where they were. Here the second work met the cause first.
#[test]
fn a_check_that_finds_the_outside_well_lets_the_round_that_met_it_first_go_first_and_the_rest_once_it_comes_back() {
    for failure in OUTSIDE {
        let (mut h, a, b) = two();
        fails(&mut h, b, failure, None);
        fails(&mut h, a, failure, None);
        let first = next_check(&h);
        h.tick(first, Some(down(failure)));
        let well = next_check(&h);
        let todos = h.tick(well, Some(Found::Well));
        assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 2)], "{failure:?}");
        let outage = h.d().outage().expect("the wait stands until a round comes back");
        assert_eq!(outage.until(), Until::Well { at: well });
        assert_eq!(h.d().wake(), None, "nothing more is checked");
        // A look meanwhile begins nothing more.
        assert_eq!(agents_rounds(&h.tick(Time(well.0 + 1), None)), vec![], "{failure:?}");
        let todos = h.hands_in(b, &[("text", None)]);
        assert_eq!(h.d().outage(), None, "{failure:?}");
        assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)], "{failure:?}");
        assert!(!decide::paused(&h.d().work(a).unwrap().work.records));
    }
}

// At a usage limit whose reset was said, nothing is checked before the reset; a check at it that finds the limit still
// there, with a reset of its own, waits for that one.
#[test]
fn at_a_usage_limit_whose_reset_was_said_the_outside_is_checked_at_the_reset_and_not_before() {
    let (mut h, a, b) = two();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at: resets,
            check: true,
            candidate: None,
            look_at_host: false
        })
    );
    assert_eq!(h.tick(Time(resets.0 - 1), None), vec![]);
    let later = Time(resets.0 + 7_200_000);
    let still = Found::Down {
        failure: Failure::UsageLimit,
        why: "You've hit your limit".to_string(),
        resets: Some(later),
    };
    assert_eq!(h.tick(resets, Some(still)), vec![]);
    assert_eq!(next_check(&h), later);
    let todos = h.tick(later, Some(Found::Well));
    let mut given = agents_rounds(&todos);
    given.sort();
    assert_eq!(given, vec![(a, "write".to_string(), 2)]);
    // The other work's round, under way all along, ends: its merge goes on.
    let todos = h.hands_in(b, &[("text", None)]);
    assert_eq!(rounds(&todos), vec![(b, "merge".to_string(), 1)]);
}

// A round that meets the outside down again after a check found it well holds every round again, and the checks go on
// growing over the whole wait: a cause the check does not find is met no more often than the checks are taken. Past
// the bound on tries in a row, the round's work is paused, and only it.
#[test]
fn a_round_that_meets_the_outside_again_after_a_check_holds_every_round_again_and_the_checks_grow_on() {
    let (mut h, a, b) = two();
    fails(&mut h, a, Failure::Unavailable, None);
    let since = h.d().outage().expect("the wait stands").since;
    let mut taken = 0;
    for round in 2..=PASSING as usize + 1 {
        let at = next_check(&h);
        let todos = h.tick(at, Some(Found::Well));
        assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), round)]);
        taken += 1;
        let todos = fails(&mut h, a, Failure::Unavailable, None);
        assert_eq!(agents_rounds(&todos), vec![]);
        let outage = h.d().outage().expect("the wait stands");
        assert_eq!(outage.since, since, "one wait");
        assert!(outage.holds());
        assert_eq!(next_check(&h), Time(outage.met.0 + spacing(taken)));
    }
    let records = &h.d().work(a).unwrap().work.records;
    assert!(decide::paused(records), "past the bound the work waits for the owner");
    let why = records.pauses.last().and_then(|p| p.why.clone()).unwrap_or_default();
    assert!(why.contains("for a cause outside every work"), "{why}");
    assert!(!decide::paused(&h.d().work(b).unwrap().work.records));
}

#[test]
fn a_cause_one_work_has_holds_no_other_work() {
    for failure in [Failure::Passing, Failure::PromptTooLong, Failure::Other] {
        let (mut h, a, b) = two();
        fails(&mut h, a, failure, None);
        assert_eq!(h.d().outage(), None, "{failure:?}");
        let paused = decide::paused(&h.d().work(a).unwrap().work.records);
        assert_eq!(paused, failure != Failure::Passing, "{failure:?}");
        let todos = h.hands_in(b, &[("text", None)]);
        assert_eq!(rounds(&todos), vec![(b, "merge".to_string(), 1)], "{failure:?}");
        assert!(!decide::paused(&h.d().work(b).unwrap().work.records));
    }
}

// Each service has its own wait: without the network to the agents' service the engine's acts, which reach their own
// host, go on; and an act that fails for want of the network to its host holds the acts of every work, and only those,
// until a look at the host reaches it, an agent's round that comes back meanwhile ending nothing of it.
#[test]
fn without_the_network_to_the_agents_service_the_engines_own_acts_go_on() {
    let (mut h, a, b) = two();
    fails(&mut h, a, Failure::Offline, None);
    let todos = h.hands_in(b, &[("text", None)]);
    assert_eq!(rounds(&todos), vec![(b, "merge".to_string(), 1)]);
    assert_eq!(h.d().host_outage(), None);
}

#[test]
fn an_act_that_fails_for_want_of_its_hosts_network_holds_the_acts_alone_until_a_look_at_the_host_reaches_it() {
    let (mut h, a, b) = two();
    let todos = h.hands_in(a, &[("text", None)]);
    assert_eq!(rounds(&todos), vec![(a, "merge".to_string(), 1)]);
    fails(&mut h, a, Failure::Offline, None);
    assert!(
        !decide::paused(&h.d().work(a).unwrap().work.records),
        "the act pauses no work"
    );
    assert_eq!(h.d().outage(), None, "the agents' service is not held");
    let outage = h.d().host_outage().expect("the acts' wait stands");
    assert_eq!((outage.failure, outage.work), (Failure::Offline, a));
    let at = Time(outage.met.0 + PROBE);
    assert_eq!(outage.until(), Until::Looked { at });
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at,
            check: false,
            candidate: None,
            look_at_host: true
        })
    );
    // The other work's agent goes on, and comes back: the acts' wait stands, and its merge waits.
    let todos = h.hands_in(b, &[("text", None)]);
    assert_eq!(rounds(&todos), vec![]);
    assert!(h.d().host_outage().is_some());
    // A look at the host that does not reach it lets nothing on.
    assert_eq!(h.tick_host(at, false), vec![]);
    assert_eq!(
        h.d().wake(),
        Some(Wake {
            at: Time(at.0 + PROBE),
            check: false,
            candidate: None,
            look_at_host: true
        })
    );
    // One that does lets the act that met it go first, and every other act once that one comes back.
    let todos = h.tick_host(Time(at.0 + PROBE), true);
    assert_eq!(rounds(&todos), vec![(a, "merge".to_string(), 2)]);
    assert!(
        h.d().host_outage().is_some(),
        "the wait stands until the act comes back"
    );
    // The first work, merged, ends: what it held is let go, beside the other work's act.
    let todos = h.hands_in(a, &[("merged", None)]);
    assert_eq!(h.d().host_outage(), None);
    let (ended, acts): (Vec<_>, Vec<_>) = (todos.iter()).partition(|t| matches!(t.effect, Effect::Release { .. }));
    assert_eq!(ended.iter().map(|t| t.work).collect::<Vec<_>>(), vec![a]);
    let acts: Vec<Todo> = acts.into_iter().cloned().collect();
    assert_eq!(rounds(&acts), vec![(b, "merge".to_string(), 1)]);
}

// Once a look has let one act go first, the host's first answer to that act ends the acts' wait, not the act's end,
// which may be an hour after: every other act begins at once. Fails where the other acts wait for the first to come
// back. Milliseconds.
#[test]
fn the_acts_wait_is_over_once_the_host_answers_the_act_that_goes_first() {
    let (mut h, a, b) = two();
    h.hands_in(a, &[("text", None)]);
    fails(&mut h, a, Failure::Offline, None);
    assert_eq!(
        rounds(&h.hands_in(b, &[("text", None)])),
        vec![],
        "the other act is held"
    );
    let at = Time(h.d().host_outage().expect("the acts' wait stands").met.0 + PROBE);
    let todos = h.tick_host(at, true);
    assert_eq!(rounds(&todos), vec![(a, "merge".to_string(), 2)]);
    // The host answers the act that went first, which is still under way.
    let todos = h.service_answers(a);
    assert_eq!(h.d().host_outage(), None);
    assert_eq!(rounds(&todos), vec![(b, "merge".to_string(), 1)]);
    let (_, cell, number, _) = h.round(a);
    assert_eq!(
        (cell.as_str(), number),
        ("merge", 2),
        "the first act is still under way"
    );
    // Answered again, it changes nothing.
    assert_eq!(h.service_answers(a), vec![]);
}

#[test]
fn a_shared_failure_of_a_round_whose_work_was_cancelled_begins_no_wait() {
    let (mut h, a, b) = two();
    let todos = h.on(a, Event::Cancelled { why: None });
    assert!(
        matches!(
            &todos[..],
            [Todo {
                effect: Effect::Stop { .. },
                ..
            }]
        ),
        "{todos:?}"
    );
    // The carrier's failure comes after the stop: what came of the round is dropped.
    let run = h.d().work(a).unwrap().work.records.started[0].run;
    let spent = h.spent();
    let failed = Event::Failed {
        run,
        why: "You've hit your limit".to_string(),
        failure: Failure::UsageLimit,
        resets: None,
        hindrance: None,
        spent,
    };
    h.on(a, failed);
    assert_eq!(h.d().outage(), None);
    assert!(!h.hands_in(b, &[("text", None)]).is_empty(), "the other work was held");
}

// Once a check has let the works on, the first answer of the service to a round begun after the failure ends the
// wait, not that round's end, which may be long after.
#[test]
fn a_wait_is_over_once_the_service_answers_a_round_begun_after_the_check() {
    for failure in OUTSIDE {
        let (mut h, a, b) = two();
        fails(&mut h, a, failure, None);
        fails(&mut h, b, failure, None);
        let at = next_check(&h);
        h.tick(at, Some(Found::Well));
        // The round that met the cause first went first; once the service answers it, the other begins.
        let todos = h.service_answers(a);
        assert_eq!(h.d().outage(), None, "{failure:?}");
        assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 2)], "{failure:?}");
        // Answered again, it changes nothing.
        assert_eq!(h.service_answers(a), vec![]);
    }
}

// A check taken while no wait stands, as one whose wait a round's coming back ended meanwhile, is of no wait.
#[test]
fn a_check_of_a_wait_that_ended_is_of_no_other() {
    let (mut h, a, b) = two();
    fails(&mut h, a, Failure::CannotRun, None);
    let at = next_check(&h);
    h.tick(at, Some(Found::Well));
    h.hands_in(a, &[("text", None)]);
    assert_eq!(h.d().outage(), None);
    let late = Time(h.clock + 1);
    h.tick(late, Some(down(Failure::CannotRun)));
    // A new wait begins its checks anew, half a minute after the round that met it.
    fails(&mut h, b, Failure::CannotRun, None);
    let outage = h.d().outage().expect("a new wait stands");
    assert_eq!(outage.checked, None);
    assert_eq!(next_check(&h), Time(outage.met.0 + PROBE));
}

/// Two works of the plain flow, let on, each with its writer's first round under way under the account `first`, which
/// the owner took of the accounts `first` and `second`.
fn two_under_accounts() -> (H, WorkNumber, WorkNumber) {
    let (mut h, a, b) = two();
    h.add_account("first");
    h.add_account("second");
    h.take_account("first");
    h.ran_under(a, "first");
    h.ran_under(b, "first");
    (h, a, b)
}

// The round that goes first after a check finds the outside well, failing for a cause of its own work, lets the next
// go first: the wait holds no round for a cause the round's own work has, and that work is paused for it. The
// reference is the account of the wait in crates/driver/src/outage.rs ("one that fails for a cause of its own work
// lets the next go first"). Fails where every round goes at once after the check, or where the other round stays held
// once the first has failed so. Milliseconds; the engineer's tests end the first round by its coming back, its answer
// or the outside again, never by a cause of its own work.
#[test]
fn a_round_that_goes_first_and_fails_for_a_cause_of_its_own_lets_the_next_go() {
    for failure in OUTSIDE {
        let (mut h, a, b) = two();
        fails(&mut h, b, failure, None);
        fails(&mut h, a, failure, None);
        let well = next_check(&h);
        let todos = h.tick(well, Some(Found::Well));
        assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 2)], "{failure:?}");
        let todos = fails(&mut h, b, Failure::Other, None);
        assert!(decide::paused(&h.d().work(b).unwrap().work.records), "{failure:?}");
        assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)], "{failure:?}");
    }
}

// A usage limit is its account's own (decision a-shared-cause-is-one-wait): met under one account, it holds the rounds
// while that account is in use; taking another has that checked at once and then lets one round go first; a round
// coming back under the other ends the first's limit for the accounts not in use, and nothing of the limit's own
// account; and taking the first back before its reset holds the rounds again, checked at its reset.
#[test]
fn a_usage_limit_holds_the_rounds_only_until_the_account_taken_is_checked_and_a_round_under_it_comes_back() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds() && !outage.moved);
    let limit = h.d().limits().get("first").copied().expect("the first's limit stands");
    assert_eq!(limit.resets, Some(resets));
    // Taking another account has it checked at once, not at the first's reset; the round that met the limit is run
    // again, under it, once it is found well.
    let todos = h.take_account("second");
    assert_eq!(agents_rounds(&todos), vec![]);
    let outage = h
        .d()
        .outage()
        .expect("the wait stands until the account taken is checked");
    assert!(outage.holds() && outage.moved && outage.unchecked());
    let now = Time(h.clock);
    assert_eq!(next_check(&h), now, "checked at once");
    let todos = h.tick(now, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert!(!h.d().outage().expect("it stands until a round comes back").holds());
    h.ran_under(a, "second");
    h.hands_in(a, &[("text", None)]);
    assert_eq!(h.d().outage(), None, "a round that began after the limit came back");
    assert_eq!(
        h.d().limits().get("first"),
        Some(&limit),
        "a round under another account ends nothing of the first's limit"
    );
    assert!(!h.d().limits().contains_key("second"));
    // Taken back before its reset, the first holds the rounds again, and is checked at its reset and not before.
    h.take_account("first");
    assert!(h.d().outage().expect("the wait stands again").holds());
    assert_eq!(next_check(&h), resets);
    // A round under it that comes back ends its limit: the other work's, under way all along, began before it.
    h.hands_in(b, &[("text", None)]);
    assert!(
        h.d().limits().contains_key("first"),
        "a round begun before the limit ends nothing of it"
    );
    let todos = h.tick(resets, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![]);
}

// Taking another account drops what the checks found, which was of the account before, and the outside is checked at
// once under the one taken (decision the-engine-checks-the-outside-itself).
#[test]
fn taking_another_account_has_the_outside_checked_at_once_under_it() {
    let (mut h, a, _) = two_under_accounts();
    fails(&mut h, a, Failure::CannotRun, None);
    let first = next_check(&h);
    h.tick(first, Some(down(Failure::CannotRun)));
    assert_eq!(h.d().outage().and_then(|o| o.checked).map(|c| c.taken), Some(1));
    let todos = h.take_account("second");
    assert_eq!(
        agents_rounds(&todos),
        vec![],
        "a cause of every account holds until a check finds it well"
    );
    assert_eq!(h.d().outage().expect("the wait stands").checked, None);
    let now = Time(h.clock);
    assert_eq!(next_check(&h), now, "checked at once");
    let todos = h.tick(now, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
}

// Taking the account that is in use changes nothing: no round is run again, what the checks found stands, and no check
// is asked for at once.
#[test]
fn taking_the_account_already_in_use_changes_nothing() {
    let (mut h, a, _) = two_under_accounts();
    fails(&mut h, a, Failure::CannotRun, None);
    let first = next_check(&h);
    h.tick(first, Some(down(Failure::CannotRun)));
    let found = h.d().outage().and_then(|o| o.checked);
    assert!(found.is_some(), "the check found the outside down");
    let due = next_check(&h);
    let todos = h.take_account("first");
    assert!(todos.is_empty(), "a round was run again");
    assert_eq!(h.d().accounts().in_use(), Some("first"));
    assert_eq!(
        h.d().outage().and_then(|o| o.checked),
        found,
        "what the checks found stands"
    );
    assert_eq!(next_check(&h), due, "no check was asked for at once");
}

// Taking another account at the usage limit of the one in use does not let every round the limit held begin at once:
// the outside is checked under the account taken, and then one round goes first, as after any cause every account has,
// and the rest go on once it comes back. Fails where every held round begins as the account is taken, so that a
// failure of the account taken is met by every work.
#[test]
fn after_a_usage_limit_the_account_taken_is_checked_and_one_round_goes_first() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    let todos = h.take_account("second");
    assert_eq!(
        agents_rounds(&todos),
        vec![],
        "none begins before the account taken is checked"
    );
    let now = Time(h.clock);
    assert_eq!(next_check(&h), now, "checked at once");
    let todos = h.tick(now, Some(Found::Well));
    assert_eq!(
        agents_rounds(&todos),
        vec![(a, "write".to_string(), 2)],
        "one goes first"
    );
    h.ran_under(a, "second");
    let todos = h.hands_in(a, &[("text", None)]);
    assert!(
        agents_rounds(&todos).contains(&(b, "write".to_string(), 2)),
        "the other goes on once the first comes back"
    );
}

// A check is of the outside as it was when it began: one that began before the latest round of its wait failed says
// nothing of that failure, and ends nothing, whenever its answer comes; one that began after it counts.
#[test]
fn a_check_that_began_before_the_latest_failure_of_its_wait_ends_nothing() {
    let (mut h, a, b) = two();
    fails(&mut h, a, Failure::Offline, None);
    let began = h.d().outage().expect("the wait stands").met;
    fails(&mut h, b, Failure::Offline, None);
    let met = h.d().outage().expect("the wait stands").met;
    assert!(began < met);
    let late = Time(h.clock + 1);
    assert_eq!(agents_rounds(&h.tick_begun(late, began, Found::Well)), vec![]);
    let outage = h.d().outage().expect("the wait stands still");
    assert!(outage.holds() && outage.checked.is_none(), "{outage:?}");
    let todos = h.tick_begun(Time(late.0 + 1), met, Found::Well);
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert!(!h.d().outage().expect("it stands until a round comes back").holds());
}

// A check passed over, as it began before a later failure of its wait, leaves the wait with a check still to be asked
// for: here the account taken is unchecked, its check due when the later failure ended, a time the driver was told
// already. Fails where the passed-over check counts as the time the driver was told, and the wait is left with no check
// to wait for.
#[test]
fn a_wait_whose_check_was_passed_over_is_checked_again() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let began = next_check(&h);
    // While the check is under way the other work's round, begun under the first account, meets the first's limit.
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    // The check's answer comes late, after the time the next check is due.
    let late = Time(h.clock + 30_000);
    assert_eq!(agents_rounds(&h.tick_begun(late, began, Found::Well)), vec![]);
    assert!(h.d().outage().expect("the wait stands").holds());
    let wake = h.d().wake().expect("a check is asked for again");
    assert!(wake.check && wake.candidate.is_none(), "{wake:?}");
    // That check began at the time asked for, and its answer comes after it: it counts, and one round goes first.
    let todos = h.tick_begun(Time(late.0 + 1), wake.at, Found::Well);
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
}

// The usage limit of an account left ends once any round that began after it came back, whatever account it ran under: a
// third account taken later, before the first's reset, is not held by it again.
#[test]
fn the_usage_limit_of_an_account_left_ends_with_a_round_that_came_back_and_holds_no_third_account() {
    let (mut h, a, _) = two_under_accounts();
    h.add_account("third");
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let now = Time(h.clock);
    h.tick(now, Some(Found::Well));
    h.ran_under(a, "second");
    h.hands_in(a, &[("text", None)]);
    assert_eq!(h.d().outage(), None, "a round under the second came back");
    assert!(h.d().limits().contains_key("first"), "the first's own limit stands");
    let todos = h.take_account("third");
    assert_eq!(agents_rounds(&todos), vec![]);
    assert_eq!(h.d().outage(), None, "the first's limit holds no round under the third");
    // Taken back, the first holds the rounds again.
    h.take_account("first");
    assert!(h.d().outage().expect("the first's own limit holds again").holds());
}

/// What a history knows of the accounts from what it told the driver alone: the accounts added, the one it took, the
/// account each agent's round was handed out with, by its work, run and number, and each account whose usage limit
/// stands, from a round under it that met the limit until a check under it found the outside well.
struct Told {
    added: BTreeSet<String>,
    in_use: String,
    rounds: BTreeMap<(WorkNumber, RunId, usize), String>,
    limited: BTreeSet<String>,
}

/// The agents' rounds under way, each of a work by its run, with the account the history handed it out with.
fn under_way(h: &H, told: &Told) -> Vec<(WorkNumber, RunId, String)> {
    (h.outstanding.iter())
        .filter_map(|t| match &t.effect {
            Effect::Round { run, cell, number, .. } if cell.as_str() == "write" => {
                let account = told.rounds.get(&(t.work, *run, *number))?;
                Some((t.work, *run, account.clone()))
            }
            _ => None,
        })
        .collect()
}

/// Each agent's round among these that is new, not one given again as the engine opened, begins its try under the
/// account the history took, which it was handed out with, as its carrier says; none is handed out under an account
/// whose usage limit stands, as the history knows it. Gives how many were handed out.
fn handed_out(h: &mut H, todos: &[Todo], told: &mut Told) -> usize {
    let mut handed = 0;
    for (work, run, number) in (todos.iter()).filter_map(|t| match &t.effect {
        Effect::Round { run, cell, number, .. } if cell.as_str() == "write" => Some((t.work, *run, *number)),
        _ => None,
    }) {
        if told.rounds.contains_key(&(work, run, number)) {
            continue;
        }
        let in_use = told.in_use.clone();
        assert!(
            !told.limited.contains(&in_use),
            "a round of W{} run {} is handed out under {in_use}, whose usage limit stands",
            work.0,
            run.0
        );
        told.rounds.insert((work, run, number), in_use.clone());
        let more = h.ran_under(work, &in_use);
        handed += 1 + handed_out(h, &more, told);
    }
    handed
}

// Over random histories of three accounts, taken in turn at random, removed and added again, rounds meeting the usage
// limit, rounds coming back, the service answering a round, works added, checks finding the outside well or at the
// limit still, and the engine opened again, no agent's round is handed out under an account whose usage limit stands,
// as the history knows it from what it told the driver: from a round under the account that met the limit, until a
// check under that account found the outside well. Thirty-two histories of eighty steps, each step checked by the
// harness: about a second.
#[test]
fn no_round_is_handed_out_under_an_account_whose_usage_limit_stands() {
    const ACCOUNTS: [&str; 3] = ["first", "second", "third"];
    // Rounds handed out while another account's limit stood, limits met, accounts taken whose limit stood, limits a
    // check under their account found over, accounts removed, and openings anew.
    let (mut around, mut met, mut back, mut over, mut removed, mut reopened) = (0, 0, 0, 0, 0, 0);
    for seed in 0..32u64 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut draw = |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        let mut h = H::new();
        for name in ACCOUNTS {
            h.add_account(name);
        }
        h.take_account(ACCOUNTS[0]);
        let mut told = Told {
            added: ACCOUNTS.iter().map(|name| name.to_string()).collect(),
            in_use: ACCOUNTS[0].to_string(),
            rounds: BTreeMap::new(),
            limited: BTreeSet::new(),
        };
        let mut items = 0;
        for _ in 0..80 {
            let handed = match draw(8) {
                0 => {
                    let added: Vec<String> = told.added.iter().cloned().collect();
                    let name = added[draw(added.len() as u64) as usize].clone();
                    back += usize::from(told.limited.contains(&name));
                    let todos = h.take_account(&name);
                    told.in_use = name;
                    handed_out(&mut h, &todos, &mut told)
                }
                1 => match under_way(&h, &told).first().cloned() {
                    Some((work, run, account)) => {
                        let resets = (draw(2) == 0).then(|| Time(h.clock + 600_000));
                        let spent = h.spent();
                        let failed = Event::Failed {
                            run,
                            why: "You've hit your limit".to_string(),
                            failure: Failure::UsageLimit,
                            resets,
                            hindrance: None,
                            spent,
                        };
                        let todos = h.on(work, failed);
                        met += 1;
                        told.limited.insert(account);
                        handed_out(&mut h, &todos, &mut told)
                    }
                    None => 0,
                },
                2 => match under_way(&h, &told).first().cloned() {
                    Some((work, ..)) => {
                        let todos = h.hands_in(work, &[("text", None)]);
                        handed_out(&mut h, &todos, &mut told)
                    }
                    None => 0,
                },
                3 => match h.d().wake().filter(|wake| wake.check) {
                    Some(wake) => {
                        let well = draw(2) == 0;
                        let found = match well {
                            true => Found::Well,
                            false => Found::Down {
                                failure: Failure::UsageLimit,
                                why: "You've hit your limit".to_string(),
                                resets: None,
                            },
                        };
                        if well {
                            over += usize::from(told.limited.remove(&told.in_use));
                        }
                        let todos = h.tick_under(wake.at, Some(told.in_use.as_str()), found);
                        handed_out(&mut h, &todos, &mut told)
                    }
                    None => 0,
                },
                4 => match under_way(&h, &told).first().cloned() {
                    Some((work, ..)) => {
                        let todos = h.service_answers(work);
                        handed_out(&mut h, &todos, &mut told)
                    }
                    None => 0,
                },
                5 => {
                    // An account not in use is removed, or one removed is added again.
                    let gone: Vec<&str> = (ACCOUNTS.iter().copied())
                        .filter(|name| !told.added.contains(*name))
                        .collect();
                    match gone.first() {
                        Some(name) => {
                            h.add_account(name);
                            told.added.insert(name.to_string());
                        }
                        None => {
                            let others: Vec<String> = (told.added.iter())
                                .filter(|name| **name != told.in_use)
                                .cloned()
                                .collect();
                            let name = others[draw(others.len() as u64) as usize].clone();
                            h.remove_account(&name);
                            told.added.remove(&name);
                            removed += 1;
                        }
                    }
                    0
                }
                6 => {
                    // The engine opens anew, the owner letting on at once the works it pauses on works going on: what
                    // was under way is given again, under the account it was handed out with.
                    reopened += 1;
                    let todos = h.restart();
                    handed_out(&mut h, &todos, &mut told)
                }
                _ => {
                    // A merge under way comes back, or else a work is added and let on.
                    let merging = (h.outstanding.iter()).find_map(|t| match &t.effect {
                        Effect::Round { cell, .. } if cell.as_str() == "merge" => Some(t.work),
                        _ => None,
                    });
                    let todos = match merging {
                        Some(work) => h.hands_in(work, &[("merged", None)]),
                        None if items < 8 => {
                            items += 1;
                            let (_, work) = h.add(new_item(&format!("item {items}"), &[], "plain"));
                            h.let_on(work)
                        }
                        None => Vec::new(),
                    };
                    handed_out(&mut h, &todos, &mut told)
                }
            };
            if handed > 0 && told.limited.iter().any(|name| *name != told.in_use) {
                around += handed;
            }
        }
    }
    for (what, n) in [
        ("rounds handed out while another account's limit stood", around),
        ("limits met", met),
        ("accounts taken back while their limit stood", back),
        ("limits a check under their account found over", over),
        ("accounts removed", removed),
        ("openings anew", reopened),
    ] {
        assert!(n > 0, "never put to the test: {what}");
    }
}

// A check speaks only of the account it was taken under: one taken under the account before a switch, which comes
// back after it, is no check of the account taken, whose wait holds until a check under it finds the outside well.
#[test]
fn a_check_taken_under_another_account_than_the_one_in_use_is_no_check_of_it() {
    let (mut h, a, _) = two_under_accounts();
    fails(&mut h, a, Failure::CannotRun, None);
    let switched = {
        h.take_account("second");
        Time(h.clock)
    };
    assert_eq!(next_check(&h), switched);
    // The check asked for under the first account, before the switch, comes back after it, finding the outside well.
    let todos = h.tick_under(switched, Some("first"), Found::Well);
    assert_eq!(agents_rounds(&todos), vec![], "it speaks of the first account alone");
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds());
    assert_eq!(outage.checked, None);
    // The check asked for under the second, at the switch, finds it down, and then well.
    h.tick_under(switched, Some("second"), down(Failure::CannotRun));
    assert_eq!(h.d().outage().and_then(|o| o.checked).map(|c| c.taken), Some(1));
    let at = next_check(&h);
    let todos = h.tick_under(at, Some("second"), Found::Well);
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
}

/// Each stretch the driver gives in which the agents' command line could not run, from when and until when: of those
/// in which a cause every work shares held the rounds of agents, the ones a round that could not run began.
fn cannot_runs(h: &H) -> Vec<(Time, Option<Time>)> {
    (h.d().outside_spans().into_iter())
        .filter(|span| span.service == driver::Service::Agents)
        .filter(|span| {
            span.failures
                .iter()
                .any(|(_, failure, _)| *failure == Failure::CannotRun)
        })
        .map(|span| (span.from, span.until))
        .collect()
}

// A wait in which the agents' command line could not run is read from the records of the rounds once it is over: as it
// stands it is drawn from the time the round failed so, and once a round of an agent, of any work, has begun, from that
// time up to the beginning of that round, the same wait that stood, and none stands.
#[test]
fn a_wait_in_which_the_command_line_could_not_run_is_kept_in_the_records_once_it_is_over() {
    let (mut h, a, _) = two();
    fails(&mut h, a, Failure::CannotRun, None);
    let failed = Time(h.clock);
    assert_eq!(cannot_runs(&h), [(failed, None)], "as it stands");
    let first = next_check(&h);
    let todos = h.tick(first, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.d().at_once().cannot_run(), None);
    assert_eq!(
        cannot_runs(&h),
        [(failed, Some(first))],
        "once a round of an agent began"
    );
    // The same after a restart: what is over is read from the records alone.
    h.restart();
    assert!(
        cannot_runs(&h).contains(&(failed, Some(first))),
        "after a restart: {:?}",
        cannot_runs(&h)
    );
}

// The rounds of two works that failed so in the one wait, the second while the wait stood, make one wait; a wait of
// another cause is no wait in which the command line could not run.
#[test]
fn failures_in_one_wait_are_one_wait_and_a_cause_that_is_not_the_command_line_s_is_none() {
    let (mut h, a, b) = two();
    fails(&mut h, a, Failure::CannotRun, None);
    let failed = Time(h.clock);
    fails(&mut h, b, Failure::CannotRun, None);
    let first = next_check(&h);
    h.tick(first, Some(down(Failure::CannotRun)));
    let well = next_check(&h);
    h.tick(well, Some(Found::Well));
    let begun = cannot_runs(&h);
    assert_eq!(begun.len(), 1, "{begun:?}");
    assert_eq!(begun[0].0, failed);
    assert_eq!(begun[0].1, Some(well));
    let (mut h, a, _) = two();
    fails(&mut h, a, Failure::Offline, None);
    let first = next_check(&h);
    h.tick(first, Some(Found::Well));
    assert_eq!(cannot_runs(&h), []);
}

// What a work waited for while a cause outside every work held the agents' rounds is that cause, and is read from the
// records of the rounds alone: the same after the engine stops and starts again, though the service answered the round
// that went first while it was under way, which the engine keeps only in memory, and the wait is one wait, not the one
// that stood and the one that is over. Fails where the wait is read as anything else (`Other`, or a wait for a slot),
// or where a restart gives another wait, or two. Milliseconds, in memory.
#[test]
fn a_wait_on_the_outside_is_what_the_work_waited_for_and_is_read_alike_after_a_restart() {
    for (failure, went) in [
        (Failure::UsageLimit, work::Went::UsageLimit),
        (Failure::Offline, work::Went::Offline),
        (Failure::Unavailable, work::Went::Unavailable),
    ] {
        let (mut h, a, _) = two();
        fails(&mut h, a, failure, None);
        let failed = Time(h.clock);
        let first = next_check(&h);
        h.tick(first, Some(Found::Well));
        h.service_answers(a);
        let read = |h: &H| {
            let d = h.d();
            let kept = d.work(a).expect("the work is there");
            let spans = d.outside_spans();
            let stretches = driver::time::stretches(
                &kept,
                d.retired_spans(),
                &d.stop_spans(),
                &spans,
                Vec::new(),
                Time(h.clock),
            );
            (stretches, spans)
        };
        let over = |stretches: Vec<work::Stretch>| -> Vec<work::Stretch> {
            stretches.into_iter().filter(|s| s.until <= first).collect()
        };
        let (stretches, spans) = read(&h);
        assert_eq!(spans.len(), 1, "{failure:?}: {spans:?}");
        assert_eq!((spans[0].from, spans[0].until), (failed, Some(first)), "{failure:?}");
        let wait = work::Stretch {
            from: failed,
            until: first,
            went,
        };
        assert!(stretches.contains(&wait), "{failure:?}: {stretches:?}");
        h.restart();
        let (after, spans_after) = read(&h);
        assert_eq!(spans_after, spans, "{failure:?}");
        assert_eq!(over(after), over(stretches), "{failure:?}");
    }
}

// A check that found the account taken well speaks of the outside as it was when it began: a round of the account left
// that was under way, and meets its limit afterwards, makes the account taken unchecked again, so that the round that
// began after the check does not end the wait and no other round begins until a check taken after the failure finds it
// well. The reference is the account of the wait in crates/driver/src/outage.rs (a usage limit of an account not in use
// ends only with a round that began after it and came back; a check counts only where taken after the latest failure).
// Fails where the earlier check still holds the wait open, or where the round that went first ends it.
#[test]
fn a_late_limit_of_the_account_left_makes_the_account_taken_unchecked_again() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let todos = h.tick(next_check(&h), Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    h.ran_under(a, "second");
    // The other work's round, begun under the first account, meets the first's limit after the check.
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds() && outage.unchecked(), "{outage:?}");
    // The round that went first began before that failure: it ends nothing, and no other round begins.
    let todos = h.hands_in(a, &[("text", None)]);
    assert_eq!(agents_rounds(&todos), vec![]);
    assert!(h.d().outage().expect("the wait still stands").holds());
    // A check taken after the failure finds the account taken well: one round goes first.
    let todos = h.tick(next_check(&h), Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 2)]);
}

// The service answering a round under the account taken, begun after the limit of the account left, ends that limit as
// a round that came back does: the held rounds go on. The reference is the module comment of
// crates/driver/src/outage.rs ("any round that began after the limit and came back, or that the service answered").
// Fails where the answer leaves the limit of the account left holding the rounds.
#[test]
fn the_service_answering_a_round_under_the_account_taken_ends_the_limit_of_the_account_left() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let todos = h.tick(next_check(&h), Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    h.ran_under(a, "second");
    assert!(h.d().outage().is_some(), "the round that goes first is under way");
    let todos = h.service_answers(a);
    assert_eq!(h.d().outage(), None);
    assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 2)]);
}

// The round that went first under the account taken meets that account's own limit: the wait is then at the limit of
// the account in use, held until its reset as any such wait is, and taking a third account has that one checked at
// once. The reference is the module comment of crates/driver/src/outage.rs. Fails where the second's limit is read as
// the first's (moved, its reset dropped) or where the third is not checked at once.
#[test]
fn the_limit_of_the_account_taken_holds_to_its_reset_and_a_third_taken_is_checked_at_once() {
    let (mut h, a, _) = two_under_accounts();
    h.add_account("third");
    let first = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(first));
    h.take_account("second");
    h.tick(next_check(&h), Some(Found::Well));
    h.ran_under(a, "second");
    let second = Time(h.clock + 7_200_000);
    fails(&mut h, a, Failure::UsageLimit, Some(second));
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds() && !outage.moved && !outage.unchecked(), "{outage:?}");
    assert_eq!(outage.until(), Until::Checked { at: second });
    let todos = h.take_account("third");
    assert_eq!(agents_rounds(&todos), vec![]);
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.moved && outage.unchecked(), "{outage:?}");
    let now = Time(h.clock);
    assert_eq!(next_check(&h), now, "the third is checked at once, not at a reset");
    let todos = h.tick(now, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 3)]);
    h.ran_under(a, "third");
    h.hands_in(a, &[("text", None)]);
    assert_eq!(h.d().outage(), None, "a round under the third came back");
}

// With the switch to move on off, the account the owner took is found at its own limit by its check: the rounds are
// held to the reset that check said, and no account is checked to move to. The reference is the account of the wait in
// crates/driver/src/outage.rs (once a check has spoken of the account in use, the wait reads as any wait at its limit).
// Fails where the reset of the account left is the one waited for, or where the check is not asked for at that reset.
#[test]
fn a_check_of_the_account_taken_found_at_its_own_limit_holds_to_the_reset_it_said() {
    let (mut h, a, _) = two_under_accounts();
    let first = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(first));
    h.take_account("second");
    let now = next_check(&h);
    let second = Time(now.0 + 10_800_000);
    h.tick(
        now,
        Some(Found::Down {
            failure: Failure::UsageLimit,
            why: "the second is at its limit".to_string(),
            resets: Some(second),
        }),
    );
    let outage = h.d().outage().expect("the wait stands");
    assert!(outage.holds() && !outage.unchecked(), "{outage:?}");
    assert_eq!(outage.reset(), Some(second));
    let wake = h.d().wake().expect("a check is asked for");
    assert_eq!((wake.at, wake.check, wake.candidate), (second, true, None));
    let todos = h.tick(second, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
}
