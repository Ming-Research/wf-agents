//! An item pinned to an account, and an item held before its merge: the driver keeps the account with the program it
//! was added for, refuses an account that is not added and the removal of one an unended item is pinned to, holds only
//! the rounds of the items pinned to an account at its usage limit, and keeps the rounds of the others going.

use decide::run::Failure;
use driver::{Asked, Found, Said, Window};
use store::{ItemChange, Pin};

use super::outage::{agents_rounds, fails};
use super::*;

const HOUR: u64 = 3_600_000;

fn pin(account: &str) -> ItemChange {
    ItemChange::Account(Some(Pin {
        account: account.to_string(),
        // The driver fills in the program the account was added for.
        program: String::new(),
    }))
}

/// The item's pin as the driver holds it.
fn pinned(h: &H, work: WorkNumber) -> Option<Pin> {
    h.d().work(work).expect("the work is there").item.account.clone()
}

#[test]
fn an_item_is_pinned_to_an_account_with_the_program_it_was_added_for_and_not_to_one_that_is_not_added() {
    let mut h = H::new();
    h.add_account("first");
    let (a, work) = h.add(new_item("a", &[], "plain"));
    assert_eq!(pinned(&h, work), None);
    let refused = h.changes(vec![(a, Asked::Item(pin("nobody")))]).err();
    assert_eq!(refused, Some(Failed::NoSuchAccount("nobody".to_string())));
    assert!(h.change(a, pin("first")).0);
    let program = h
        .d()
        .accounts()
        .holder("first")
        .expect("the account is added")
        .to_string();
    assert_eq!(
        pinned(&h, work),
        Some(Pin {
            account: "first".to_string(),
            program
        })
    );
    assert!(!h.change(a, pin("first")).0, "it is pinned to it already");
    assert!(h.change(a, ItemChange::Account(None)).0);
    assert_eq!(pinned(&h, work), None);
    assert!(
        !h.change(a, ItemChange::Account(None)).0,
        "it is pinned to none already"
    );
}

#[test]
fn an_account_an_unended_item_is_pinned_to_is_not_removed_until_the_item_has_ended() {
    let mut h = H::new();
    h.add_account("first");
    h.add_account("second");
    h.take_account("second");
    let (a, _) = h.add(new_item("a", &[], "plain"));
    h.change(a, pin("first"));
    let why = h.refused(|d, now| d.remove_account(now, "first"));
    assert_eq!(
        why,
        Failed::Pinned {
            name: "first".to_string(),
            items: vec![a]
        }
    );
    h.changes(vec![(a, Asked::Cancel)]).expect("the item is cancelled");
    h.remove_account("first");
}

#[test]
fn an_item_holds_before_its_merge_and_no_more_by_changes_that_keep_their_why() {
    let mut h = H::new();
    let (a, work) = h.add(new_item("a", &[], "plain"));
    assert!(!h.d().work(work).unwrap().item.holds_before_merge);
    assert!(h.change(a, ItemChange::HoldsBeforeMerge(true)).0);
    assert!(h.d().work(work).unwrap().item.holds_before_merge);
    assert!(!h.change(a, ItemChange::HoldsBeforeMerge(true)).0, "it holds already");
    assert!(h.change(a, ItemChange::HoldsBeforeMerge(false)).0);
    assert!(!h.d().work(work).unwrap().item.holds_before_merge);
    let kept = h.d().work(work).unwrap().item.changes().to_vec();
    assert!(
        kept.iter()
            .all(|change| change.why.as_deref() == Some("the planner says why"))
    );
}

/// Three works of the plain flow beside one the first account's limit holds: the account in use is `second`, the first
/// work is pinned to `first`, which its round ran under and which has met its usage limit.
fn limited() -> (H, ItemNumber) {
    let mut h = H::new();
    h.add_account("first");
    h.add_account("second");
    h.take_account("second");
    let (a, work) = h.add(new_item("a", &[], "plain"));
    h.change(a, pin("first"));
    h.let_on(work);
    h.ran_under(work, "first");
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, work, Failure::UsageLimit, Some(resets));
    (h, a)
}

// The wait of a pinned account says whose it is and that it is the account's own, as the wait of the account in use says
// its account and that it is not; and the windows the service refuses calls in are given for the account beside the
// waits, once the engine has heard them. Fails where a wait names no account, or the pinned one is not said to be the
// account's own, or no window is given.
#[test]
fn a_wait_says_whose_usage_limit_it_is_and_the_windows_refused_are_given_for_the_account() {
    let (mut h, _) = limited();
    let waits = h.d().pinned_waits();
    assert_eq!(
        (waits["first"].account.as_deref(), waits["first"].own),
        (Some("first"), true)
    );
    assert_eq!(
        waits["first"].reset(),
        waits["first"].resets,
        "the reset the round said"
    );
    assert!(
        h.d().at_once().refused.is_empty(),
        "nothing of the windows is heard yet"
    );
    let (_, other) = h.add(new_item("other", &[], "plain"));
    h.let_on(other);
    h.ran_under(other, "second");
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, other, Failure::UsageLimit, Some(resets));
    let shared = h.d().outage().expect("the account in use is at its limit");
    assert_eq!((shared.account.as_deref(), shared.own), (Some("second"), false));
    let at = h.now();
    let week = Window {
        name: "seven_day".to_string(),
        utilization: Some(1.0),
        resets: Some(Time(at.0 + 3 * HOUR)),
        allowed: false,
        refused: true,
        length: None,
        lapses: true,
    };
    h.dm().heard_usage(at, "first", Said::Windows(vec![week]));
    assert_eq!(h.d().at_once().refused["first"], ["seven_day".to_string()]);
    assert!(!h.d().at_once().refused.contains_key("second"));
}

// A service that names one window in each event, as Claude's does, has said both windows by its second event: a ceiling
// can be set for the window the first event named, and still none for a window it never named. Fails where the ceiling
// is refused for the window an earlier event named, or accepted for one no event named.
#[test]
fn a_ceiling_can_be_set_for_a_window_an_earlier_event_named_after_a_later_event_named_another() {
    let mut h = H::new();
    h.add_account("home");
    let at = h.now();
    let window = |name: &str, resets: u64| Window {
        name: name.to_string(),
        utilization: Some(0.5),
        resets: Some(Time(at.0 + resets)),
        allowed: true,
        refused: false,
        length: None,
        lapses: true,
    };
    h.dm()
        .heard_usage(at, "home", Said::Windows(vec![window("seven_day", 72 * HOUR)]));
    h.dm().heard_usage(
        Time(at.0 + 1_000),
        "home",
        Said::Windows(vec![window("five_hour", 3 * HOUR)]),
    );
    let later = Time(at.0 + 2_000);
    assert!(h.dm().set_usage_ceiling(later, "home", "seven_day", Some(95.0)).is_ok());
    assert_eq!(
        h.dm().set_usage_ceiling(later, "home", "monthly", Some(95.0)).err(),
        Some(Failed::UsageCeiling(
            "This account has no usage window named monthly.".to_string()
        ))
    );
}

// A pinned account's usage limit is its items' wait alone: the account in use has none, an item pinned to the account
// begins no round, and an item of the account in use begins its first at once. Fails where the limit holds every work,
// or none.
#[test]
fn a_pinned_account_at_its_usage_limit_holds_the_rounds_of_its_items_and_no_others() {
    let (mut h, _) = limited();
    assert!(h.d().outage().is_none(), "the account in use is not at a limit");
    let waits = h.d().pinned_waits();
    assert_eq!(waits.keys().map(String::as_str).collect::<Vec<_>>(), ["first"]);
    assert!(waits["first"].holds());
    let (_, other) = h.add(new_item("other", &[], "plain"));
    assert_eq!(
        agents_rounds(&h.let_on(other)),
        vec![(other, "write".to_string(), 1)],
        "an item of the account in use goes on"
    );
    let (again, held) = h.add(new_item("again", &[], "plain"));
    h.change(again, pin("first"));
    assert_eq!(
        agents_rounds(&h.let_on(held)),
        vec![],
        "an item pinned to the account waits for it"
    );
}

// An item pinned to an account that was removed and added again under its name waits for nothing the removed one met:
// the account's own wait is read from the same rounds as the shared one. Reference: crates/driver/src/outage.rs (an
// account added again under a removed name is another account). Fails where the pinned wait keeps the limit by name.
// Milliseconds.
#[test]
fn an_item_pinned_to_an_account_added_again_is_not_held_by_the_removed_ones_limit() {
    let (mut h, a) = limited();
    h.changes(vec![(a, Asked::Cancel)]).expect("the item is cancelled");
    h.remove_account("first");
    h.add_account("first");
    let (b, work) = h.add(new_item("b", &[], "plain"));
    h.change(b, pin("first"));
    assert_eq!(
        agents_rounds(&h.let_on(work)),
        vec![(work, "write".to_string(), 1)],
        "nothing is held for the account added"
    );
    assert!(h.d().pinned_waits().is_empty());
}

#[test]
fn the_time_of_a_work_waiting_for_a_slot_excludes_another_accounts_usage_limit() {
    // The other project has a slot for each of its works, as the work at its account's limit keeps the one it holds.
    let mut h = H::with_slots_of(flows(), [(PROJECT.to_string(), 1), ("other".to_string(), 2)].into());
    h.add_account("first");
    h.add_account("second");
    h.take_account("second");

    let (_, running) = h.add(new_item("running", &[], "plain"));
    h.let_on(running);
    h.ran_under(running, "second");

    let add_pinned = |h: &mut H, title: &str| {
        let mut item = new_item(title, &[], "plain");
        item.project = "other".to_string();
        let (item, work) = h.add(item);
        h.change(item, pin("first"));
        work
    };
    let limited = add_pinned(&mut h, "limited");
    h.let_on(limited);
    h.ran_under(limited, "first");
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, limited, Failure::UsageLimit, Some(resets));

    let held = add_pinned(&mut h, "held");
    h.let_on(held);
    let (_, queued) = h.add(new_item("queued", &[], "plain"));
    h.let_on(queued);
    assert_eq!(
        h.decision(queued),
        Decision::Wait {
            at: "write".into(),
            on: vec![Waited::Slot]
        }
    );

    let now = Time(h.clock + 1_000);
    let driver = h.d();
    for (work, reason) in [(held, work::Went::UsageLimit), (queued, work::Went::Slot)] {
        let kept = driver.work(work).unwrap();
        let stretches = driver::time::stretches_to(
            &kept,
            driver.retired_spans(),
            driver.stop_spans(),
            &driver.outside_spans(),
            Vec::new(),
            now,
            Some(now),
            &mut driver::time::Decided::default(),
        );
        assert_eq!(
            stretches.last().map(|s| (s.went, s.until)),
            Some((reason, now)),
            "{stretches:?}"
        );
    }
}

// A mark that closes an account to moves says only where the engine may move at a limit: an item is pinned to such an
// account as to any, and its rounds begin under it. Fails where a closed account is no account to pin an item to, or
// its items wait.
#[test]
fn an_item_pinned_to_an_account_closed_to_moves_is_pinned_and_begins_its_rounds() {
    let mut h = H::new();
    h.add_account("first");
    h.add_account("second");
    h.take_account("first");
    h.set_open_to_moves("second", false);
    let (kept, work) = h.add(new_item("kept", &[], "plain"));
    h.change(kept, pin("second"));
    assert_eq!(pinned(&h, work).expect("the item is pinned").account, "second");
    assert_eq!(
        agents_rounds(&h.let_on(work)),
        vec![(work, "write".to_string(), 1)],
        "an item pinned to the account closed to moves goes on"
    );
}

// The account in use at its limit holds the works of the items pinned to none, and an item pinned to another account
// goes on under it. Fails where the limit of the account in use holds a pinned work.
#[test]
fn the_account_in_use_at_its_usage_limit_does_not_hold_an_item_pinned_to_another_account() {
    let mut h = H::new();
    h.add_account("first");
    h.add_account("second");
    h.take_account("second");
    let (_, plain) = h.add(new_item("plain", &[], "plain"));
    h.let_on(plain);
    h.ran_under(plain, "second");
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, plain, Failure::UsageLimit, Some(resets));
    assert!(h.d().outage().expect("the account in use is at its limit").holds());
    let (unpinned, free) = h.add(new_item("unpinned", &[], "plain"));
    assert_eq!(agents_rounds(&h.let_on(free)), vec![], "an item pinned to none waits");
    let (kept, work) = h.add(new_item("kept", &[], "plain"));
    h.change(kept, pin("first"));
    assert_eq!(
        agents_rounds(&h.let_on(work)),
        vec![(work, "write".to_string(), 1)],
        "an item pinned to another account goes on"
    );
    let _ = unpinned;
}

// The engine moves the agents off the account in use only, never off a pinned account: with the owner's switch on and
// another account to move to, a pinned account at its limit moves nothing and the account in use stays; the engine
// checks the outside under the pinned account itself, at its reset, and its items go on once that check finds it well.
// Fails where the pinned wait is not checked under its own account, or where a check finds the account in use moved
// for it.
#[test]
fn a_pinned_account_at_its_limit_is_checked_under_itself_and_nothing_moves_for_it() {
    let (mut h, _) = limited();
    h.add_account("third");
    h.set_moving_on(true);
    assert!(h.d().outage().is_none(), "the account in use is not at a limit");
    let wake = h.d().wake().expect("the check of the pinned account is asked for");
    assert!(wake.check);
    assert_eq!(
        wake.candidate.as_ref().map(|check| check.account.as_str()),
        Some("first"),
        "under the pinned account, not under one to move to"
    );
    let todos = h.tick_candidate(wake.at, "first", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("second"), "the account in use stays");
    assert_eq!(h.engine_moves(), vec![], "nothing was moved");
    assert!(
        h.d().pinned_waits().is_empty(),
        "the check found the pinned account well"
    );
    assert_eq!(
        agents_rounds(&todos).len(),
        1,
        "the item pinned to it goes on under it, as it had no other account to go on under"
    );
}

// A check that finds a pinned account well ends its limit as a check of the wait does, whether it is the look the
// owner's opening of the accounts took or one asked for to move to it: its item's round begins. One that began before
// the limit was met is of the outside before, and ends nothing. Fails where a look ends no pinned limit, or where a
// check that began before the limit was met ends it.
#[test]
fn a_check_that_finds_a_pinned_account_well_ends_its_limit_only_where_it_began_after_it_was_met() {
    let met = |h: &H| h.d().limits().get("first").expect("the account is at its limit").since;
    let check = |h: &mut H, look: bool, began: Time| {
        let at = Time(h.clock + 1_000);
        if look {
            h.look_found(at, began, "first", Found::Well)
        } else {
            h.tick_candidate_begun(at, began, "first", Found::Well)
        }
    };
    for look in [true, false] {
        let (mut h, _) = limited();
        let before = Time(met(&h).0 - 1);
        assert_eq!(agents_rounds(&check(&mut h, look, before)), vec![], "look: {look}");
        assert!(h.d().limits().contains_key("first"), "look: {look}");
        assert_eq!(h.d().pinned_waits().len(), 1, "look: {look}");
        let after = Time(met(&h).0 + 1);
        let todos = check(&mut h, look, after);
        assert_eq!(
            agents_rounds(&todos).len(),
            1,
            "the item pinned to it goes on, look: {look}"
        );
        assert!(!h.d().limits().contains_key("first"), "look: {look}");
        assert!(h.d().pinned_waits().is_empty(), "look: {look}");
    }
}

/// Like [`limited`], with the number of the pinned item's work too.
fn limited_work() -> (H, ItemNumber, WorkNumber) {
    let mut h = H::new();
    h.add_account("first");
    h.add_account("second");
    h.take_account("second");
    let (a, work) = h.add(new_item("a", &[], "plain"));
    h.change(a, pin("first"));
    h.let_on(work);
    h.ran_under(work, "first");
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, work, Failure::UsageLimit, Some(resets));
    (h, a, work)
}

// Reference: acceptance 4 and decision a-shared-cause-is-one-wait: a usage limit holds the rounds of the items that run
// under its account, an item pinned to none running under the account in use. The account `second` is in use, and the
// limit is met by an item running under it (pinned to none) or by one pinned to `first`; the probe, pinned to none, to
// `first` or to `second`, is held exactly where its account is the one at its limit. Fails where a limit holds a pinned
// item of another account, lets one of the account at the limit through, or holds an unpinned item for the limit of an
// account it does not run under. Six small drivers: no smaller set of cases shows each of the three.
#[test]
fn an_accounts_usage_limit_holds_the_items_that_run_under_it_and_no_others_whichever_account_is_in_use() {
    let in_use = "second";
    for limited in ["first", "second"] {
        for probe_pin in [None, Some("first"), Some("second")] {
            let mut h = H::new();
            h.add_account("first");
            h.add_account("second");
            h.take_account(in_use);
            let (limiter_item, limiter) = h.add(new_item("limiter", &[], "plain"));
            if limited != in_use {
                h.change(limiter_item, pin(limited));
            }
            h.let_on(limiter);
            h.ran_under(limiter, limited);
            let resets = Time(h.clock + 3 * HOUR);
            fails(&mut h, limiter, Failure::UsageLimit, Some(resets));
            let (probe_item, probe) = h.add(new_item("probe", &[], "plain"));
            if let Some(account) = probe_pin {
                h.change(probe_item, pin(account));
            }
            let held = agents_rounds(&h.let_on(probe)).is_empty();
            assert_eq!(
                held,
                probe_pin.unwrap_or(in_use) == limited,
                "in use {in_use}, limit of {limited}, probe pinned to {probe_pin:?}"
            );
        }
    }
}

// Reference: decision a-shared-cause-is-one-wait: a cause outside every work holds the rounds of every work, a usage limit
// alone being its account's. A pinned item's round that met no network is no account's wait: the item of the account in
// use, an item pinned to none and an item pinned to a third account are all held. Fails where a pinned account's
// wait leaves a work of another account going for a cause that is not a usage limit.
#[test]
fn a_cause_that_is_no_usage_limit_met_by_a_pinned_item_holds_every_work() {
    let mut h = H::new();
    for name in ["first", "second", "third"] {
        h.add_account(name);
    }
    h.take_account("second");
    let (a, work) = h.add(new_item("a", &[], "plain"));
    h.change(a, pin("first"));
    h.let_on(work);
    h.ran_under(work, "first");
    fails(&mut h, work, Failure::Offline, None);
    assert!(h.d().outage().expect("the network is down for every work").holds());
    for (name, account) in [("plain", None), ("in-use", Some("second")), ("third", Some("third"))] {
        let (item, probe) = h.add(new_item(name, &[], "plain"));
        if let Some(account) = account {
            h.change(item, pin(account));
        }
        assert_eq!(
            agents_rounds(&h.let_on(probe)),
            vec![],
            "an item pinned to {account:?} goes on in an outage"
        );
    }
}

// Reference: acceptance 4 and decision a-shared-cause-is-one-wait. A pinned account's limit is waited for by the items
// pinned to it alone: an item taken off the account runs under the account in use at once, and is not held for the limit
// of an account it no longer runs under. Fails where the limit of the account it was pinned to, met by its own round,
// goes on holding it as the limit of an account the engine moved from.
#[test]
fn an_item_taken_off_the_account_at_its_limit_goes_on_under_the_account_in_use_at_once() {
    let (mut h, a, work) = limited_work();
    let (_, todos) = h.change(a, ItemChange::Account(None));
    assert_eq!(agents_rounds(&todos), vec![(work, "write".to_string(), 2)]);
    assert!(
        h.d().outage().is_none(),
        "no work waits for the limit of an account nothing runs under"
    );
}

// The same reference, for an item pinned instead to the account in use, which is what an item pinned to none runs under.
#[test]
fn an_item_pinned_instead_to_the_account_in_use_goes_on_under_it_at_once() {
    let (mut h, a, work) = limited_work();
    let (_, todos) = h.change(a, pin("second"));
    assert_eq!(agents_rounds(&todos), vec![(work, "write".to_string(), 2)]);
}

// Reference: acceptance 4. An item moved to another account that is not at its limit goes on under it at once, and the
// account's wait it left stays with its other items. Fails where the new account's rounds are held by the old one's limit.
#[test]
fn an_item_pinned_instead_to_an_account_that_is_not_at_its_limit_goes_on_under_it() {
    let (mut h, a, work) = limited_work();
    h.add_account("third");
    let (_, todos) = h.change(a, pin("third"));
    assert_eq!(agents_rounds(&todos), vec![(work, "write".to_string(), 2)]);
}

// Reference: decision the-engine-moves-to-the-account-whose-usage-resets-first and acceptance 4: the engine moves from the
// account in use only, and never takes an item off its pinned account. With the switch on, an item pinned to the account
// in use and an item pinned to none both meet its limit: the engine moves to the account found well, the item pinned to
// none goes on under it, the item pinned to the account left waits for it alone and is checked under it, and goes on once
// that check finds it well, the account in use staying the one moved to. Fails where the engine takes the pinned item
// along, or leaves it held after its account is found well.
#[test]
fn the_engine_moving_from_the_account_in_use_leaves_an_item_pinned_to_it_waiting_for_it() {
    let (mut h, plain_work, pinned_work) = two_at_the_limit();
    let wake = h.d().wake().expect("a check to move is asked for");
    assert_eq!(
        wake.candidate.as_ref().map(|check| check.account.as_str()),
        Some("second")
    );
    let todos = h.tick_candidate(wake.at, "second", Found::Well);
    assert_eq!(h.d().accounts().in_use(), Some("second"));
    assert_eq!(
        agents_rounds(&todos),
        vec![(plain_work, "write".to_string(), 2)],
        "only the item pinned to none goes on under the account moved to"
    );
    assert_eq!(
        h.d().pinned_waits().keys().map(String::as_str).collect::<Vec<_>>(),
        ["first"]
    );
    let wake = h.d().wake().expect("the pinned account is checked");
    assert_eq!(
        wake.candidate.as_ref().map(|check| check.account.as_str()),
        Some("first")
    );
    let todos = h.tick_candidate(wake.at, "first", Found::Well);
    assert_eq!(agents_rounds(&todos), vec![(pinned_work, "write".to_string(), 2)]);
    assert_eq!(h.d().accounts().in_use(), Some("second"), "nothing moved back");
    assert_eq!(h.engine_moves().len(), 1);
}

/// Two works of the plain flow, the account `first` in use and the engine let move: the first work is pinned to
/// `first` and the second to none, and both have met `first`'s usage limit. Gives the work pinned to none, then the pinned one.
fn two_at_the_limit() -> (H, WorkNumber, WorkNumber) {
    let mut h = H::new();
    h.add_account("first");
    h.add_account("second");
    h.take_account("first");
    let (pinned_item, pinned_work) = h.add(new_item("pinned", &[], "plain"));
    let (_, plain_work) = h.add(new_item("plain", &[], "plain"));
    h.change(pinned_item, pin("first"));
    h.let_on(pinned_work);
    h.let_on(plain_work);
    h.ran_under(pinned_work, "first");
    h.ran_under(plain_work, "first");
    h.set_moving_on(true);
    let resets = Time(h.clock + 3 * HOUR);
    fails(&mut h, pinned_work, Failure::UsageLimit, Some(resets));
    fails(&mut h, plain_work, Failure::UsageLimit, Some(resets));
    (h, plain_work, pinned_work)
}

// A window's reading is kept where it changes and not where it says the same again, after the driver is opened again as
// before: the history of a window is its changes. Fails where the same reading is kept twice, or a change is lost.
#[test]
fn a_changed_reading_of_a_window_is_kept_once_across_a_restart() {
    let mut h = H::new();
    h.add_account("home");
    let at = h.now();
    let window = |used: f64| Window {
        name: "seven_day".to_string(),
        utilization: Some(used),
        resets: Some(Time(at.0 + HOUR)),
        allowed: true,
        refused: false,
        length: Some(7 * 24 * HOUR),
        lapses: true,
    };
    let heard = |h: &mut H, after: u64, used: f64| {
        h.dm()
            .heard_usage(Time(at.0 + after), "home", Said::Windows(vec![window(used)]));
    };
    heard(&mut h, 0, 0.5);
    heard(&mut h, 1_000, 0.5);
    heard(&mut h, 2_000, 0.6);
    h.reopen();
    heard(&mut h, 3_000, 0.6);
    let kept = h.d().account_readings(Time(0)).expect("the readings are read");
    assert_eq!(
        kept.iter()
            .map(|r| (r.time.0 - at.0, r.utilization))
            .collect::<Vec<_>>(),
        [(0, Some(0.5)), (2_000, Some(0.6))]
    );
}
