//! A wait every work shares: a round of an agent that failed for a cause outside every work holds the agents' rounds
//! of every work from that first one, as one fact worked out from all their records; the engine checks the outside by
//! itself, at times that grow longer while it stays down, giving no round and touching no work's session, and every
//! work goes on once a check finds it well. The engine's own acts go on meanwhile, and no work is paused for it. An act
//! that fails for want of the network to its host holds the acts of every work, and only those, until a look at the
//! host reaches it and the host answers the act that goes first, or that act comes back. A usage limit is its account's
//! own: taking another account has the outside checked at once under it, and once that finds it well every round goes
//! on, none going first; the limit holds the rounds again only if its own account is taken back, until that account is
//! checked, at once and not at the reset its record says, since the owner may have reset it. A check is of the outside
//! as it was when it began.

use decide::run::{Failure, PASSING};
use driver::accounts::Instead;
use driver::outage::{LONGEST_CHECK, PROBE, spacing};
use driver::{Found, Limit, Said, Until, Wake, Window};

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
        stopped_after_ms: None,
    };
    h.on(work, event)
}

/// Two works of the plain flow, let on, each with its writer's first round under way.
pub(super) fn two() -> (H, WorkNumber, WorkNumber) {
    let mut h = H::new();
    h.checking_held = true;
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

/// The kinds of cause outside every work after which one round goes first once a check finds the outside well: every
/// kind but the usage limit, which a check that finds its account well ends for every round at once.
const GOES_FIRST: [Failure; 3] = [Failure::CannotRun, Failure::Offline, Failure::Unavailable];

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
// Six checks are taken: the time between two reaches the bound before the fifth and stays at it before the sixth.
#[test]
fn while_the_checks_find_the_outside_down_no_round_begins_and_the_checks_grow_longer_to_a_bound() {
    for failure in OUTSIDE {
        let (mut h, a, b) = two();
        fails(&mut h, a, failure, None);
        fails(&mut h, b, failure, None);
        let met = h.d().outage().expect("the wait stands").met;
        let mut at = Time(met.0 + PROBE);
        for taken in 0..6 {
            assert_eq!(next_check(&h), at, "{failure:?}, check {taken}");
            assert_eq!(h.tick(Time(at.0 - 1), None), vec![], "nothing begins before its time");
            assert_eq!(h.tick(at, Some(down(failure))), vec![], "{failure:?}: a round began");
            at = Time(at.0 + spacing(taken + 1));
        }
        assert_eq!((spacing(4), spacing(5)), (LONGEST_CHECK, LONGEST_CHECK));
        assert!(spacing(3) < LONGEST_CHECK);
        let outage = h.d().outage().expect("the wait stands");
        assert_eq!(outage.checked.as_ref().map(|c| c.taken), Some(6));
        assert_eq!(
            outage.down(),
            (failure, format!("the check found: {failure:?}").as_str())
        );
        assert_eq!(outage.until(), Until::Checked { at });
    }
}

// A check that finds the outside well, where its cause is not a usage limit, lets one round go first: that of the work
// whose round met the cause first, run again, which tries the outside for every work. The wait holds every other round
// until the service answers that one or it comes back, which ends it, and the others go on from where they were. Here
// the second work met the cause first.
#[test]
fn a_check_that_finds_the_outside_well_lets_the_round_that_met_it_first_go_first_and_the_rest_once_it_comes_back() {
    for failure in GOES_FIRST {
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

// A check that finds the account in use well ends its usage limit for every work at once: every round begins, none goes
// first and none waits for it, the wait is gone, and the limit's record is no limit any more, for the account's row and
// for the words of `wait`. Fails where one round goes first and the rest wait for it to come back, as for any other
// cause, or where the old limit is still said.
#[test]
fn a_check_that_finds_the_account_well_ends_its_usage_limit_for_every_work_at_once() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    assert!(h.d().limits().contains_key("first"));
    let todos = h.tick(next_check(&h), Some(Found::Well));
    let mut given = agents_rounds(&todos);
    given.sort();
    assert_eq!(given, vec![(a, "write".to_string(), 2), (b, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None, "no wait stands, so none says the old limit");
    assert!(!h.d().limits().contains_key("first"), "its limit stands no more");
    assert_eq!(h.d().wake(), None, "nothing more is checked");
}

// A look under the account in use, as the owner opens the accounts, that finds it well ends its usage limit for every
// work at once, as a check of the wait does: every round begins, none goes first, no wait stands and the account has no
// limit. Fails where the look leaves the limit to the next check, or one round goes first and the rest wait for it.
#[test]
fn a_look_that_finds_the_account_well_ends_its_usage_limit_for_every_work_at_once() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    assert!(h.d().limits().contains_key("first"));
    let at = Time(h.clock + 1_000);
    let todos = h.look_found(at, at, "first", Found::Well);
    let mut given = agents_rounds(&todos);
    given.sort();
    assert_eq!(given, vec![(a, "write".to_string(), 2), (b, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None, "no wait stands, so none says the old limit");
    assert!(!h.d().limits().contains_key("first"), "its limit stands no more");
}

// A look that began before the round that met the limit ended says nothing of that limit: it stands, and every round
// stays held. Fails where the time the look ended, not the time it began, decides which limits it ends.
#[test]
fn a_look_that_began_before_the_limit_was_met_ends_nothing() {
    let (mut h, a, b) = two_under_accounts();
    let began = Time(h.clock);
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let at = Time(h.clock + 1_000);
    assert_eq!(h.look_found(at, began, "first", Found::Well), vec![]);
    assert!(h.d().outage().expect("the wait stands").holds());
    assert!(h.d().limits().contains_key("first"));
}

// A look that found the account at its usage limit still, or the outside down, ends nothing: one driver takes both
// looks in turn, since a look that ends nothing leaves it as it was. Fails where any look ends the limit, whatever it
// found.
#[test]
fn a_look_that_finds_the_account_at_its_limit_or_the_outside_down_ends_nothing() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let at_limit = Found::Down {
        failure: Failure::UsageLimit,
        why: "You've hit your limit".to_string(),
        resets: Some(Time(resets.0 + 3_600_000)),
    };
    for found in [at_limit, down(Failure::Offline)] {
        let at = Time(h.clock + 1_000);
        assert_eq!(h.look_found(at, at, "first", found.clone()), vec![], "{found:?}");
        assert!(h.d().outage().expect("the wait stands").holds(), "{found:?}");
        assert!(h.d().limits().contains_key("first"), "{found:?}");
    }
}

// A check that finds the outside well with no account in use ends the usage limit that rounds under no account met, as
// it does for an account: every round begins and no wait stands. Fails where a check under no account records nothing.
#[test]
fn a_check_that_finds_the_outside_well_with_no_account_in_use_ends_a_usage_limit_every_round_met() {
    let (mut h, a, b) = two();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    assert!(h.d().outage().expect("the wait stands").holds());
    let todos = h.tick(next_check(&h), Some(Found::Well));
    let mut given = agents_rounds(&todos);
    given.sort();
    assert_eq!(given, vec![(a, "write".to_string(), 2), (b, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None, "no wait says the old limit");
}

// A check that found the account at its limit, or none taken, ends nothing: the rounds stay held until a check finds it
// well, and then every round begins. Fails where a check that found the limit still there lets a round begin.
#[test]
fn a_check_that_finds_the_account_at_its_limit_ends_nothing() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    let later = Time(resets.0 + 3_600_000);
    let still = Found::Down {
        failure: Failure::UsageLimit,
        why: "You've hit your limit".to_string(),
        resets: Some(later),
    };
    assert_eq!(h.tick(next_check(&h), Some(still)), vec![]);
    assert!(h.d().outage().expect("the wait stands").holds());
    assert!(h.d().limits().contains_key("first"));
    assert_eq!(
        h.d().wake().map(|wake| wake.at),
        Some(later),
        "checked at the reset it said"
    );
    assert_eq!(agents_rounds(&h.tick(later, Some(Found::Well))).len(), 2);
}

// A usage limit met again after a check ended it holds every round again, and is said with the time of that failure,
// not of the record the check ended, also after a later check found the account down; its checks go on from the count
// of the whole wait, so that an account whose short request passes while its rounds are refused is not tried every half
// minute. Fails where the wait says the first failure's time, where the next check is due half a minute after the new
// failure, or where a later check that found the account down brings the ended limit back.
#[test]
fn a_usage_limit_met_again_after_a_check_ended_it_is_said_from_the_new_failure_and_checked_less_often() {
    let (mut h, a, _) = two_under_accounts();
    fails(&mut h, a, Failure::UsageLimit, None);
    let old = h.d().outage().expect("the wait stands");
    let at = next_check(&h);
    let todos = h.tick(at, Some(Found::Well));
    assert_eq!(agents_rounds(&todos).len(), 1, "the other round is under way");
    assert_eq!(h.d().outage(), None);
    h.ran_under(a, "first");
    fails(&mut h, a, Failure::UsageLimit, None);
    let again = h.d().outage().expect("the wait stands again");
    assert!(again.holds());
    assert_eq!(again.since, again.met, "said from the new failure");
    assert!(again.since > old.since, "{again:?}");
    assert_eq!(
        next_check(&h),
        Time(again.met.0 + spacing(1)),
        "the count of the wait goes on"
    );
    assert_eq!(h.d().limits().get("first").map(|limit| limit.since), Some(again.since));
    // A later check that finds the account down does not bring the ended limit back: it is said from the new failure
    // still, in the wait and in the account's row.
    let at = next_check(&h);
    assert_eq!(h.tick(at, Some(down(Failure::Offline))), vec![]);
    let later = h.d().outage().expect("the wait stands");
    assert_eq!((later.since, later.began), (again.since, again.began), "{later:?}");
    assert_eq!(h.d().limits().get("first").map(|limit| limit.since), Some(again.since));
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

#[test]
fn a_manual_account_check_leaves_the_due_host_probe_and_the_act_can_retry() {
    for before_probe in [0, 1_000] {
        let mut h = H::new();
        h.checking_held = true;
        let (_, work) = h.add(new_item("a", &[], "plain"));
        h.let_on(work);
        h.add_account("first");
        h.add_account("limited");
        h.take_account("first");
        h.hands_in(work, &[("text", None)]);
        fails(&mut h, work, Failure::Offline, None);
        let host = h.d().wake().expect("the host needs a probe");
        assert!(host.look_at_host);
        let resets = Time(host.at.0 + PROBE);
        let usage = Said::Windows(vec![Window {
            name: "seven_day".to_string(),
            utilization: Some(0.91),
            resets: Some(resets),
            allowed: false,
            refused: true,
            length: None,
            lapses: true,
        }]);
        let at = h.now();
        h.dm().heard_usage(at, "limited", usage);
        h.dm()
            .set_usage_ceiling(at, "limited", "seven_day", Some(95.0))
            .unwrap();

        h.clock = host.at.0 - before_probe - 1_000;
        h.take_account("limited");
        let wake = h.d().wake().expect("the manual take needs a check");
        let check = wake.candidate.expect("a check under the account taken");
        assert_eq!(check.account, "limited");
        assert_eq!(wake.at.0, host.at.0 - before_probe);
        let returned = Time(host.at.0 + before_probe);
        h.finish_candidate(
            returned,
            wake.at,
            &check,
            Found::Down {
                failure: Failure::UsageLimit,
                why: "The account still has a limit.".to_string(),
                resets: Some(resets),
            },
        );

        assert_eq!(h.d().wake(), Some(host), "the account check did not probe the host");
        let todos = h.tick_host(returned, true);
        assert_eq!(rounds(&todos), vec![(work, "merge".to_string(), 2)]);
    }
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
        stopped_after_ms: None,
    };
    h.on(a, failed);
    assert_eq!(h.d().outage(), None);
    assert!(!h.hands_in(b, &[("text", None)]).is_empty(), "the other work was held");
}

// Once a check has let the works on, the first answer of the service to a round begun after the failure ends the
// wait, not that round's end, which may be long after.
#[test]
fn a_wait_is_over_once_the_service_answers_a_round_begun_after_the_check() {
    for failure in GOES_FIRST {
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

// The account limit rules distinguish a round answered at the same time in another work from a successful check at
// that time. A retry moves the round's answer to the new account. The last standing failure supplies the reset, and
// only round records survive a restart. See the account limit rules in crates/driver/src/outage.rs and decision
// an-account-found-able-to-run-ends-its-usage-limit-for-every-work.
#[test]
fn a_fork_uses_the_latest_standing_failure_through_an_answer_a_retry_and_a_restart() {
    let (mut h, early, late) = two_under_accounts();
    let (_, recovery) = h.add(new_item("recovery", &[], "plain"));
    h.let_on(recovery);
    h.ran_under(recovery, "first");
    let (run, ..) = h.round(recovery);
    let kept = h.d().work(recovery).expect("the recovery work").work;
    let began = kept.records.rounds.last().expect("the recovery round").at;
    let same = kept.time_of(began).expect("the round's start time");
    let earlier = Time(same.0 - 1);
    let reset = Time(same.0 + 3_600_000);
    let mut retry = kept.ran.last().expect("the recovery attempt").on.clone();
    retry.account = Some("second".to_string());
    h.take_account("second");

    let fail_at = |h: &mut H, work, at, resets| {
        let (run, ..) = h.round(work);
        let failure = Event::Failed {
            run,
            why: "the account hit its usage limit".to_string(),
            failure: Failure::UsageLimit,
            resets,
            hindrance: None,
            spent: h.spent(),
            stopped_after_ms: None,
        };
        assert!(matches!(h.try_on(at, work, failure), Outcome::Done(_)));
    };
    let limit = |since, met, resets| Some(Limit { since, met, resets });
    let check = |h: &H, stage: &str, expected: Option<Limit>, account, instead| {
        assert_eq!(h.d().limit_of("first"), expected, "{stage}");
        let choices = h.d().fork_accounts("claude", Some("first"), None);
        assert_eq!(choices.resets, expected.and_then(|limit| limit.resets), "{stage}");
        let (chosen, reason) = choices.first(Time(h.clock));
        assert_eq!(
            (chosen.map(|account| account.name.as_str()), reason),
            (Some(account), instead),
            "{stage}"
        );
    };

    fail_at(&mut h, early, earlier, Some(reset));
    check(
        &h,
        "the only failure supplies its reset",
        limit(earlier, earlier, Some(reset)),
        "second",
        Some(Instead::AtLimit("first".to_string())),
    );
    fail_at(&mut h, late, same, None);
    let both = limit(earlier, same, None);
    check(&h, "the latest failure gave no reset", both, "first", None);
    h.service_answers(recovery);
    check(
        &h,
        "another work answered at the same time",
        limit(same, same, None),
        "first",
        None,
    );
    h.on(
        recovery,
        Event::Ran {
            run,
            attempt: 2,
            on: retry,
        },
    );
    check(
        &h,
        "the retry moved the answer to the second account",
        both,
        "first",
        None,
    );
    h.hands_in(recovery, &[("text", None)]);

    let now = h.now();
    h.look_found(now, same, "first", Found::Well);
    check(
        &h,
        "a successful check at the same time clears both failures",
        None,
        "first",
        None,
    );
    h.restart();
    check(
        &h,
        "restart rebuilds the failures from round records",
        both,
        "first",
        None,
    );
}

// The round that goes first after a check finds the outside well, failing for a cause of its own work, lets the next
// go first: the wait holds no round for a cause the round's own work has, and that work is paused for it. The
// reference is the account of the wait in crates/driver/src/outage.rs ("one that fails for a cause of its own work
// lets the next go first"). Fails where every round goes at once after the check, or where the other round stays held
// once the first has failed so. Milliseconds; the engineer's tests end the first round by its coming back, its answer
// or the outside again, never by a cause of its own work.
#[test]
fn a_round_that_goes_first_and_fails_for_a_cause_of_its_own_lets_the_next_go() {
    for failure in GOES_FIRST {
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
// while that account is in use; taking another has that checked at once and, once it is found well, every round goes
// on; a round coming back under the other ends nothing of the first's limit; and taking the first back before its reset
// holds the rounds again until it is checked, at once: the reset its limit's record says is no basis, the owner may have
// reset the account since.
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
    assert_eq!(h.d().outage(), None, "the account taken was found well: no wait stands");
    h.ran_under(a, "second");
    h.hands_in(a, &[("text", None)]);
    assert_eq!(
        h.d().limits().get("first"),
        Some(&limit),
        "a round under another account ends nothing of the first's limit"
    );
    assert!(!h.d().limits().contains_key("second"));
    // Taken back before its reset, the first holds the rounds again until it is checked, at once and not at the reset
    // the limit's record says: the owner may have reset it since.
    h.take_account("first");
    let outage = h.d().outage().expect("the wait stands again");
    assert!(outage.holds() && outage.moved && outage.unchecked(), "{outage:?}");
    assert_eq!(outage.reset(), None, "the record's reset is no basis");
    let now = Time(h.clock);
    assert_eq!(next_check(&h), now, "checked at once");
    // A round under it that comes back ends its limit: the other work's, under way all along, began before it.
    h.hands_in(b, &[("text", None)]);
    assert!(
        h.d().limits().contains_key("first"),
        "a round begun before the limit ends nothing of it"
    );
    let todos = h.tick(now, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![]);
    assert_eq!(h.d().outage(), None, "found well, the first holds no round");
    assert!(!h.d().limits().contains_key("first"), "and has no limit");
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

// Taking the account that is in use keeps no record of a take and checks it at once, whatever reset the wait was told:
// the owner knows it may run again. No round is given before the check says so, and a check that finds it still at its
// limit leaves the wait to the reset. Fails where the take does nothing, or a round begins before the check.
#[test]
fn taking_the_account_already_in_use_checks_it_at_once() {
    let (mut h, a, _) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    assert_eq!(next_check(&h), resets, "the wait alone asks only at the reset");
    let records = h.d().accounts().every_record().len();
    let still = Found::Down {
        failure: Failure::UsageLimit,
        why: "still at its limit".to_string(),
        resets: Some(resets),
    };
    for (found, given) in [(still, vec![]), (Found::Well, vec![(a, "write".to_string(), 2)])] {
        let checked_before = h.d().outage().and_then(|o| o.checked);
        assert_eq!(agents_rounds(&h.take_account("first")), vec![], "not before the check");
        assert_eq!(
            h.d().outage().and_then(|o| o.checked),
            checked_before,
            "what the checks found stands"
        );
        let now = Time(h.clock);
        let wake = h.d().wake().expect("the take asks for a check");
        let checked = wake.candidate.map(|check| check.account);
        assert_eq!((wake.at, checked.as_deref()), (now, Some("first")));
        assert_eq!(h.d().accounts().every_record().len(), records, "no take is kept");
        let todos = h.tick_candidate(now, "first", found);
        assert_eq!(agents_rounds(&todos), given);
        if given.is_empty() {
            assert_eq!(next_check(&h), resets);
            assert!(
                h.d().outage().and_then(|o| o.checked).is_some(),
                "the check found it down"
            );
        }
    }
}

// The check a take of the account in use asks for is passed over where a round under way meets the limit while it is
// taken, as any check that began before the latest failure of its wait is; a check is then still to be asked for, well
// before the reset. The reference is `Driver::tick`'s contract: the wait still waits for a check, which is asked for
// again. Fails where the passed-over check is the only one the take asks for, and the rounds wait to the reset though
// the account answered.
#[test]
fn taking_the_account_in_use_checks_again_where_a_later_failure_passes_the_check_over() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("first");
    let wake = h.d().wake().expect("the take asks for a check");
    let check = wake.candidate.expect("a check under the account");
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    let late = Time(h.clock + 1);
    assert_eq!(
        agents_rounds(&h.finish_candidate(late, wake.at, &check, Found::Well)),
        vec![],
        "the check is of the outside before the latest failure"
    );
    let again = h.d().wake().expect("a check is asked for again");
    assert!(again.check && again.at < resets, "{again:?}, the reset {resets:?}");
}

// Pressing the account in use after the engine took it records no take by the owner: a limit of the account left that a
// round met before the press holds no round after it either. Fails where the press is kept as the owner's take, which
// comes after the limit and makes every work wait.
#[test]
fn a_late_limit_after_the_owner_presses_an_account_the_engine_took_holds_no_work() {
    let (mut h, a, b) = two_under_accounts();
    h.set_moving_on(true);
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let wake = h.d().wake().expect("the second is checked to move to it");
    h.tick_candidate(wake.at, "second", Found::Well);
    h.ran_under(a, "second");
    let todos = fails(&mut h, b, Failure::UsageLimit, Some(resets));
    assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 2)]);
    h.ran_under(b, "second");
    h.take_account("second");
    assert_eq!(h.d().outage(), None);
}

// Who took the account in use and when are read from the records: after a restart, a limit met before the owner's take
// still holds until the account taken is checked.
#[test]
fn a_limit_met_before_the_owners_take_holds_after_a_restart_until_the_check() {
    let (mut h, a, _) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    h.restart();
    let outage = h.d().outage().expect("the limit still holds");
    assert!(outage.holds() && outage.unchecked(), "{outage:?}");
    assert!(next_check(&h) < resets, "not at the reset");
}

/// A reading of the week of an account that resets at `resets`: this share of it used, and at its limit where `refused`.
pub(super) fn week(used: f64, refused: bool, resets: Time) -> Said {
    Said::Windows(vec![Window {
        name: "seven_day".to_string(),
        utilization: Some(used),
        resets: Some(resets),
        allowed: !refused,
        refused,
        length: None,
        lapses: true,
    }])
}

// Where the hold of the account in use comes from a reading of its usage, which holds rounds on an account with a
// ceiling, taking it checks it, and the reading the check makes, which says it may run, lets the rounds begin. Fails
// where the take asks for no check, or the earlier reading still holds.
#[test]
fn taking_the_account_in_use_lets_its_rounds_go_once_a_new_reading_says_it_may_run() {
    let (mut h, ..) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    let at = h.now();
    h.dm().heard_usage(at, "first", week(0.5, true, resets));
    (h.dm().set_usage_ceiling(at, "first", "seven_day", Some(95.0))).expect("the ceiling is set");
    let (_, c) = h.add(new_item("c", &[], "plain"));
    assert_eq!(agents_rounds(&h.let_on(c)), vec![], "the refusal holds the round");
    h.take_account("first");
    let wake = h.d().wake().expect("the take asks for a check");
    let check = wake.candidate.expect("a check under the account");
    let began = wake.at;
    let reports = [(began, week(0.1, false, resets))];
    let reading = driver::CandidateReading {
        found: Found::Well,
        reports: &reports,
        not_read: None,
    };
    let (_, todos) = (h.dm().candidate_read(began, began, &check, reading)).expect("the check is taken");
    assert_eq!(agents_rounds(&todos), vec![(c, "write".to_string(), 1)]);
}

// An owner's ceiling stands whatever a check of the account finds. Fails where taking the account in use lets a round
// begin past it.
#[test]
fn taking_the_account_in_use_leaves_its_ceiling_in_force() {
    let (mut h, ..) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    let at = h.now();
    h.dm().heard_usage(at, "first", week(0.97, false, resets));
    (h.dm().set_usage_ceiling(at, "first", "seven_day", Some(95.0))).expect("the ceiling is set");
    let later = h.now();
    (h.dm()
        .observe_usage(later, "first", &[(later, week(0.97, false, resets))]))
    .expect("the reading is taken");
    let (_, c) = h.add(new_item("c", &[], "plain"));
    assert_eq!(agents_rounds(&h.let_on(c)), vec![], "the ceiling holds the round");
    h.take_account("first");
    let wake = h.d().wake().expect("the take asks for a check");
    let todos = h.tick_candidate(wake.at, "first", Found::Well);
    assert_eq!(agents_rounds(&todos), vec![]);
}

// A round under an account the engine has left that meets its limit afterwards holds no other round: it runs again under
// the account in use, and so after a restart. Fails where the late limit makes every work wait for a check.
#[test]
fn a_late_limit_of_an_account_the_engine_left_holds_no_work() {
    let (mut h, a, b) = two_under_accounts();
    h.set_moving_on(true);
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let wake = h.d().wake().expect("the second is checked to move to it");
    let todos = h.tick_candidate(wake.at, "second", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    h.ran_under(a, "second");
    let todos = fails(&mut h, b, Failure::UsageLimit, Some(resets));
    assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None);
    h.restart();
    assert_eq!(h.d().outage(), None, "as the records say after a restart");
}

// The same where the owner took the account and it was found well: a round begun under the account left that meets its
// limit afterwards holds no other round and runs again at once. A failure of an account already left says nothing of the
// one in use. Fails where the late limit makes every work wait for another check.
#[test]
fn a_late_limit_of_an_account_the_owner_left_holds_no_work() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let todos = h.tick(next_check(&h), Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    h.ran_under(a, "second");
    let todos = fails(&mut h, b, Failure::UsageLimit, Some(resets));
    assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None);
}

// A limit of the account left met while the account the owner took is being checked adds nothing to the wait: the limit
// met before the take still holds until that check, which counts, and then every round begins.
#[test]
fn a_late_limit_while_the_account_taken_is_checked_does_not_pass_the_check_over() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let began = next_check(&h);
    assert_eq!(
        agents_rounds(&fails(&mut h, b, Failure::UsageLimit, Some(resets))),
        vec![]
    );
    let late = Time(h.clock + 1);
    let mut given = agents_rounds(&h.tick_begun(late, began, Found::Well));
    given.sort();
    assert_eq!(given, vec![(a, "write".to_string(), 2), (b, "write".to_string(), 2)]);
}

// Taking another account at the usage limit of the one in use does not let every round the limit held begin as the
// account is taken: the outside is checked under the account taken first, and, once it is found well, every work's
// round begins. Fails where a round begins as the account is taken, so that a failure of the account taken is met by
// every work, or where only one round goes first after the check.
#[test]
fn after_a_usage_limit_the_account_taken_is_checked_and_found_well_every_round_begins() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    assert_eq!(h.d().items_in_flight(), 2);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    assert_eq!(h.d().items_in_flight(), 1, "the other round is still running");
    fails(&mut h, b, Failure::UsageLimit, Some(resets));
    assert_eq!(h.d().items_in_flight(), 0, "neither slot means a round is running");
    let todos = h.take_account("second");
    assert_eq!(
        agents_rounds(&todos),
        vec![],
        "none begins before the account taken is checked"
    );
    let now = Time(h.clock);
    assert_eq!(next_check(&h), now, "checked at once");
    let todos = h.tick(now, Some(Found::Well));
    let mut given = agents_rounds(&todos);
    given.sort();
    assert_eq!(h.d().items_in_flight(), 2, "both rounds resumed");
    assert_eq!(
        given,
        vec![(a, "write".to_string(), 2), (b, "write".to_string(), 2)],
        "every work goes on"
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
// for: here the account taken is unchecked and the later failure is no account's own, the check due half a minute after
// it, a time the driver was told already. Fails where the passed-over check counts as the time the driver was told, and
// the wait is left with no check to wait for.
#[test]
fn a_wait_whose_check_was_passed_over_is_checked_again() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let began = next_check(&h);
    // While the check is under way the other work's round finds no network, which every account shares.
    fails(&mut h, b, Failure::Offline, None);
    // The check's answer comes late, after the time the next check is due.
    let late = Time(h.clock + 30_000);
    assert_eq!(agents_rounds(&h.tick_begun(late, began, Found::Well)), vec![]);
    assert!(h.d().outage().expect("the wait stands").holds());
    let wake = h.d().wake().expect("a check is asked for again");
    assert!(wake.check && wake.candidate.is_none(), "{wake:?}");
    // That check began at the time asked for, and its answer comes after it: it counts, and every round begins.
    let todos = h.tick_begun(Time(late.0 + 1), wake.at, Found::Well);
    assert_eq!(
        agents_rounds(&todos),
        vec![(b, "write".to_string(), 2)],
        "one round goes first"
    );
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
    // Taken back, the first holds the rounds again, until it is checked.
    h.take_account("first");
    assert!(h.d().outage().expect("the first's own limit holds again").holds());
}

// A usage limit is read from the records of the rounds, so a restart leaves it standing, though the work whose round
// met it is paused by the owner and is not let on as the engine opens: the limit holds the rounds of its account, it
// is checked at its reset, and taking another account has that one checked at once and lets the round that met it go
// first once the owner lets its work on. The reference is the account of the wait in crates/driver/src/outage.rs
// ("each is one fact, worked out from the records of every work"). Fails where a restart forgets the limit or its
// reset, so that a round is handed out under the account at its limit. Milliseconds.
#[test]
fn a_usage_limit_stands_across_a_restart_and_holds_the_rounds_of_its_account() {
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let limit = h.d().limits().get("first").copied().expect("the first's limit stands");
    let paused = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    };
    h.on(a, paused);
    let todos = h.restart();
    assert_eq!(agents_rounds(&todos), vec![(b, "write".to_string(), 1)]);
    assert_eq!(h.d().limits().get("first"), Some(&limit));
    assert!(h.d().outage().expect("the wait stands").holds());
    assert_eq!(next_check(&h), resets);
    assert_eq!(agents_rounds(&h.let_on(a)), vec![]);
    assert_eq!(agents_rounds(&h.take_account("second")), vec![]);
    let now = Time(h.clock);
    assert_eq!(next_check(&h), now, "checked at once");
    let todos = h.tick(now, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
}

// The history of the work's time, its waits carried on to ten seconds from now.
fn history(h: &H, work: WorkNumber) -> Vec<work::Stretch> {
    let d = h.d();
    let kept = d.work(work).expect("the work is there");
    let spans = d.outside_spans().to_vec();
    let to = Time(h.clock + 10_000);
    driver::time::stretches_to(
        &kept,
        d.retired_spans(),
        d.stop_spans(),
        &spans,
        Vec::new(),
        to,
        Some(to),
        &mut driver::time::Decided::default(),
    )
}

// Whether this stretch of a work's time is a wait for a usage limit, of an account or of none told.
fn for_a_limit(stretch: &work::Stretch) -> bool {
    matches!(stretch.went, work::Went::UsageLimit | work::Went::UnknownWait)
}

// One work of the plain flow, let on, with its writer's first round under way under the account `first`, which the
// owner took of the accounts `first` and `second`.
fn one_under_accounts() -> (H, WorkNumber) {
    let mut h = H::new();
    h.checking_held = true;
    let (_, a) = h.add(new_item("a", &[], "plain"));
    h.let_on(a);
    h.add_account("first");
    h.add_account("second");
    h.take_account("first");
    h.ran_under(a, "first");
    (h, a)
}

// The owner takes `second`, so that `first` may be removed, adds another account under the name `first` and takes it.
fn added_again(h: &mut H) {
    h.take_account("second");
    h.remove_account("first");
    h.add_account("first");
    h.take_account("first");
}

// An account added again under a removed name is another account: it has none of the removed one's usage limit, and
// taking it gives no wait. The reference is the account of the wait in
// crates/driver/src/outage.rs (a usage limit is its account's own). Fails where the limit is kept by name alone.
// Milliseconds.
#[test]
fn an_account_removed_and_added_again_has_no_usage_limit_of_the_removed_one() {
    let (mut h, a) = one_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    h.take_account("second");
    let now = Time(h.clock);
    h.tick(now, Some(Found::Well));
    h.ran_under(a, "second");
    h.hands_in(a, &[("text", None)]);
    assert_eq!(h.d().outage(), None, "a round under the second came back");
    added_again(&mut h);
    assert!(!h.d().limits().contains_key("first"));
    assert_eq!(h.d().outage(), None);
}

// The round the removed account's limit held, as the account taken since was not yet checked, is not left behind once
// that limit is gone with the name added again: it is given, or something still holds it. Reference: the harness's
// agreement of what is pending with what each work does (no work goes on with no round given and nothing holding it),
// which `add_account` checks. Fails where adding the account lifts the wait and no work is looked at again.
// Milliseconds.
#[test]
fn a_round_the_removed_accounts_limit_held_is_given_once_the_name_is_added_again() {
    let (mut h, a, _) = two_under_accounts();
    fails(&mut h, a, Failure::UsageLimit, None);
    h.take_account("second");
    assert!(h.d().outage().expect("held until the second is checked").holds());
    h.remove_account("first");
    h.add_account("first");
    assert_eq!(h.d().outage(), None);
}

// A try that began before the account of its name was added again was the removed account's: the usage limit it meets
// afterwards sets no limit and no wait, live and after a restart, and the round is run again.
// Fails where the failure is counted by the name the try ran under. Milliseconds.
#[test]
fn a_try_begun_before_an_account_was_added_again_sets_it_no_usage_limit() {
    let (mut h, a) = one_under_accounts();
    added_again(&mut h);
    let todos = fails(&mut h, a, Failure::UsageLimit, None);
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert!(!h.d().limits().contains_key("first"));
    assert_eq!(h.d().outage(), None);
    h.restart();
    assert!(!h.d().limits().contains_key("first"), "after a restart");
    assert_eq!(h.d().outage(), None, "after a restart");
}

// The history of a work that waits says the cause that held it, and not the usage limit a try of a removed account met
// meanwhile, though that failure is the latest: here the network went down before it, so the work's next round does not
// begin. Fails where the history counts the failure by the account's name, or by when the try ended. Milliseconds.
#[test]
fn a_wait_in_the_history_is_not_the_limit_a_try_of_a_removed_account_met() {
    let (mut h, a, b) = two_under_accounts();
    added_again(&mut h);
    fails(&mut h, b, Failure::Offline, None);
    assert_eq!(agents_rounds(&fails(&mut h, a, Failure::UsageLimit, None)), vec![]);
    let waits = history(&h, a);
    assert!(
        waits.iter().any(|stretch| stretch.went == work::Went::Offline),
        "{waits:?}"
    );
    assert!(!waits.iter().any(for_a_limit), "{waits:?}");
}

// A try begun after the account was added again is that account's, though its round began before: its usage limit
// stands and holds the rounds, and the failure of a try of the removed account that ends after it does not hide it.
// Fails where the round's beginning decides, or where only the latest failure of the name is looked at. The harness's
// checks after each call, which other tests of these calls make, are off past the setup for the test's time.
// Milliseconds.
#[test]
fn a_try_begun_after_an_account_was_added_again_sets_its_usage_limit_whatever_ends_after_it() {
    let (mut h, a, b) = two_under_accounts();
    h.checking = false;
    added_again(&mut h);
    h.ran_under(a, "first");
    fails(&mut h, a, Failure::UsageLimit, None);
    assert!(h.d().limits().contains_key("first"));
    assert!(h.d().outage().expect("the wait stands").holds());
    fails(&mut h, b, Failure::UsageLimit, None);
    let older_ended = Time(h.clock);
    assert!(h.d().limits().contains_key("first"), "the older try hides nothing");
    assert!(h.d().outage().expect("the wait stands").holds());
    let waits = history(&h, a);
    assert!(
        waits
            .iter()
            .any(|stretch| for_a_limit(stretch) && stretch.until > older_ended),
        "nor in the history: {waits:?}"
    );
    h.restart();
    assert!(h.d().limits().contains_key("first"), "after a restart");
    assert!(h.d().outage().expect("the wait stands").holds(), "after a restart");
}

// Adding a name again touches the limit of no other account.
#[test]
fn adding_an_account_again_keeps_the_usage_limit_of_another() {
    let (mut h, a, _) = two_under_accounts();
    h.take_account("second");
    h.ran_under(a, "second");
    fails(&mut h, a, Failure::UsageLimit, None);
    assert!(h.d().limits().contains_key("second"));
    added_again(&mut h);
    assert!(h.d().limits().contains_key("second"));
}

// What the owner is asked to mend where the command line cannot run names the account it was found under: the round's
// until a check finds it, then the account that check was taken under. Fails where the card names none, or the round's
// for what a check under another account found. Milliseconds.
#[test]
fn the_owners_wait_at_a_command_line_that_cannot_run_names_the_account_it_was_found_under() {
    let (mut h, a, _) = two_under_accounts();
    fails(&mut h, a, Failure::CannotRun, None);
    let said = |h: &H| format!("{:?}", super::happened::waits_on_owner(h, a));
    assert!(said(&h).contains("met under account first: "), "{}", said(&h));
    h.take_account("second");
    let now = Time(h.clock);
    h.tick(now, Some(down(Failure::CannotRun)));
    assert!(said(&h).contains("met under account second: "), "{}", said(&h));
    assert!(!said(&h).contains("account first"), "{}", said(&h));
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
    (h.d().outside_spans().iter())
        .filter(|span| span.service == driver::Service::Agents)
        .filter(|span| span.failures.iter().any(|failed| failed.failure == Failure::CannotRun))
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
        (Failure::UsageLimit, work::Went::UnknownWait),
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
            let spans = d.outside_spans().to_vec();
            let stretches = driver::time::stretches(
                &kept,
                d.retired_spans(),
                d.stop_spans(),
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

// A limit that a check ended is ended for the account it was of, whichever account is in use after: the account's row
// says none (`limits`), so the wait says none either, and taking another account afterwards holds no round for it. The
// reference is acceptance 2 and 8 of the work (once a check found the account well, the limit is gone from what is
// read and no wait says it) and the account page's own reading of the same records (`Driver::limits`). Fails where the
// wait of the account taken after still stands at the limit that the account's own check ended, and where the wait is
// then said from that old failure and not from the limit the account taken meets.
#[test]
fn a_limit_a_check_ended_holds_no_round_once_another_account_is_taken() {
    let (mut h, a, _) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, a, Failure::UsageLimit, Some(resets));
    let at = next_check(&h);
    let todos = h.tick(at, Some(Found::Well));
    assert_eq!(agents_rounds(&todos), vec![(a, "write".to_string(), 2)]);
    assert_eq!(h.d().outage(), None);
    assert!(!h.d().limits().contains_key("first"), "the account's row says no limit");
    h.take_account("second");
    assert!(!h.d().limits().contains_key("first"), "still no limit of the first");
    assert_eq!(
        h.d().outage(),
        None,
        "the limit the first's own check ended holds no round under the second"
    );
    // The second meets a limit of its own: the wait is said from that failure, not from the one the check ended.
    h.ran_under(a, "second");
    fails(&mut h, a, Failure::UsageLimit, None);
    let outage = h.d().outage().expect("the second's limit holds the rounds");
    assert!(outage.holds(), "{outage:?}");
    assert_eq!(outage.since, outage.met, "said from the second's failure: {outage:?}");
    assert!(h.d().limits().contains_key("second") && !h.d().limits().contains_key("first"));
}

// A usage limit ended by a check and another cause met in the same wait are two things: the check ended the limit alone,
// and the cause that stands still lets one round go first and is the cause the wait names, whichever of the two failed
// first. The reference is the account of the wait in crates/driver/src/outage.rs (a check of the account that finds it
// well ends the usage limits before it; after any other cause one round goes first and the rest wait for it). Fails
// where a round of every work begins at once, or none does, or the cause that stands is read as the limit.
fn a_check_ends_the_limit_alone(limit_first: bool) {
    let cause = Failure::Offline;
    let (mut h, a, b) = two_under_accounts();
    let resets = Time(h.clock + 3_600_000);
    if limit_first {
        fails(&mut h, b, Failure::UsageLimit, Some(resets));
        fails(&mut h, a, cause, None);
    } else {
        fails(&mut h, a, cause, None);
        fails(&mut h, b, Failure::UsageLimit, Some(resets));
    }
    let at = next_check(&h);
    let todos = h.tick(at, Some(Found::Well));
    let given = agents_rounds(&todos);
    assert_eq!(given.len(), 1, "one round goes first: {given:?}");
    let outage = h.d().outage().expect("the wait stands until that round comes back");
    assert_eq!(
        outage.failure, cause,
        "the cause that stands is named, not the limit: {outage:?}"
    );
    assert_eq!(outage.trying, Some(given[0].0));
    assert!(outage.holds_now() && !outage.holds(), "{outage:?}");
    assert!(!h.d().limits().contains_key("first"), "the limit is ended");
    // When that round comes back, the other work goes on.
    let first = given[0].0;
    let other = if first == a { b } else { a };
    let todos = h.hands_in(first, &[("text", None)]);
    assert!(
        agents_rounds(&todos).iter().any(|(work, ..)| *work == other),
        "{todos:?}"
    );
    assert_eq!(h.d().outage(), None);
}

// The limit failed first, the cause after it: the cause is the latest failure and the limit the earliest.
#[test]
fn a_check_ends_a_usage_limit_but_not_the_cause_met_after_it() {
    a_check_ends_the_limit_alone(true);
}

// The cause failed first, the limit after it: the limit is the latest failure, and the wait must still name the cause.
#[test]
fn a_check_ends_a_usage_limit_but_not_the_cause_met_before_it() {
    a_check_ends_the_limit_alone(false);
}

// What a round failed of is kept where a query reads it, by its kind, with no words of the failure: the words of a
// round may hold paths of the machine, and stay in what is hidden. Expectation from what the columns of `returned` say.
// Fails where the kind is not kept, or the words are.
#[test]
fn the_kind_a_round_failed_of_is_read_by_a_query_without_its_words() {
    let (mut h, a, _) = two();
    fails(&mut h, a, Failure::Offline, None);
    let db = rusqlite::Connection::open(&h.db.path).expect("the database opens");
    let (failure, obstacle, stopped): (Option<String>, Option<String>, Option<u64>) = db
        .query_row(
            "SELECT failure, obstacle, stopped_after_ms FROM returned WHERE work = ?1",
            [a.0],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("the round that ended is read");
    assert_eq!(failure.as_deref(), Some("offline"));
    assert_eq!((obstacle, stopped), (None, None));
    let words: u64 = db
        .query_row(
            "SELECT count(*) FROM returned WHERE work = ?1 AND (failure LIKE '%it failed%' OR obstacle LIKE '%it failed%')",
            [a.0],
            |row| row.get(0),
        )
        .expect("the rows are counted");
    assert_eq!(words, 0);
}

// A round held by the host and stopped at the engine's time limit has its kind, its obstacle and that limit read by a
// query, with none of the failure's words: the columns hold those three values alone. Expectation from what the columns
// of `returned` say. Fails where one of the three is not kept.
#[test]
fn what_kept_a_round_from_running_and_its_limit_are_read_by_a_query() {
    let (mut h, a, _) = two();
    let (run, ..) = h.round(a);
    let spent = h.spent();
    let event = Event::Failed {
        run,
        why: "it failed: at /home/someone".to_string(),
        failure: Failure::Held,
        resets: None,
        hindrance: Some(decide::Hindrance {
            obstacle: decide::Obstacle::Limit,
            retry: None,
        }),
        spent,
        stopped_after_ms: Some(100),
    };
    h.on(a, event);
    let db = rusqlite::Connection::open(&h.db.path).expect("the database opens");
    let read: (Option<String>, Option<String>, Option<u64>) = db
        .query_row(
            "SELECT failure, obstacle, stopped_after_ms FROM returned WHERE work = ?1",
            [a.0],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("the round that ended is read");
    assert_eq!(read, (Some("held".to_string()), Some("limit".to_string()), Some(100)));
}
