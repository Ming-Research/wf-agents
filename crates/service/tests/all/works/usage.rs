//! What the agents' service says of each account's usage, as the loop keeps it: under the account a call was handed out
//! with, whichever is in use as it is told; and the looks the owner's opening of the accounts takes, under each account
//! not heard of lately, the accounts said changed as each is taken and ends, and as the accounts or the usage limits
//! that stand change.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use decide::run::Failure;
use decide::{Decision, End};
use driver::{Found, LOOK_AFTER_MS, ProgramRead, Said, Window};
use service::{Account, AccountChange, Changed, Clock, Heard, Message, Outside, Token};
use store::{AccountAct, Storage};
use tokio::sync::{Semaphore, broadcast, oneshot};
use work::Time;

use crate::works::failing::failing_as;
use crate::works::pinging::pin_to;
use crate::works::{Pings, START, Trial, trial_script};

/// The week's window, so much of it used.
fn week(utilization: f64) -> Said {
    Said::Windows(vec![Window {
        name: "seven_day".to_string(),
        utilization: Some(utilization),
        resets: Some(Time(1_795_399_200_000)),
        allowed: true,
        length: None,
        lapses: true,
        refused: false,
    }])
}

fn weekly_reading(utilization: f64, resets: Time) -> Said {
    Said::Windows(vec![Window {
        name: "seven_day".to_string(),
        utilization: Some(utilization),
        resets: Some(resets),
        allowed: true,
        length: Some(604_800_000),
        lapses: true,
        refused: false,
    }])
}

fn set_ceiling(trial: &mut Trial, account: &str, percent: Option<f64>) {
    set_window_ceiling(trial, account, "seven_day", percent);
}

fn set_window_ceiling(trial: &mut Trial, account: &str, window: &str, percent: Option<f64>) {
    let (reply, mut answer) = oneshot::channel();
    trial.take(Message::Account {
        name: account.to_string(),
        change: AccountChange::UsageCeiling {
            window: window.to_string(),
            percent,
        },
        reply,
    });
    answer.try_recv().expect("an answer").expect("the ceiling is saved");
}

#[tokio::test(start_paused = true)]
async fn the_reported_weekly_drift_does_not_hide_a_new_measurement_at_the_ceiling() {
    let observed = Time(1_797_416_116_000);
    let mut trial = Trial::open();
    tokio::time::advance(Duration::from_millis(observed.0 - START.0)).await;
    trial.account_for("plan", AccountAct::Added, "codex");
    trial.account_for("plan", AccountAct::Taken, "codex");
    let account = "plan".to_string();
    let addition = trial.service.driver().accounts().addition(&account);
    trial.take(Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(observed, weekly_reading(0.07, Time(1_798_019_658_000)))],
    });
    set_ceiling(&mut trial, &account, Some(10.0));
    assert!(!trial.service.driver().gate().holds_agents());
    tokio::time::advance(Duration::from_secs(597)).await;
    trial.take(Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(Time(1_797_416_713_000), weekly_reading(0.10, Time(1_798_019_659_000)))],
    });
    assert!(trial.service.driver().gate().holds_agents());
    assert_eq!(
        trial.service.driver().ceiling_hold(&account).unwrap().until,
        Time(1_798_019_659_000)
    );
}

#[tokio::test(start_paused = true)]
async fn an_uncapped_accounts_usage_report_does_not_stop_dispatch_or_move() {
    let mut trial = Trial::open();
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "other", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    trial.set_moving_on(true);
    let resets = Time(1_795_399_200_000);
    let refusal = week(0.91).with_refusal(Some(resets));
    trial.take(trial.reading("first", refusal.clone()));
    assert_eq!(said(&trial, "first"), Some(refusal));
    let (_, work) = trial.add("Use the account the owner took", &[]);
    trial.let_on(work);
    assert!(
        !trial.work(work).records.rounds.is_empty(),
        "the report alone leaves dispatch open"
    );
    assert_eq!(trial.service.driver().accounts().in_use(), Some("first"));
    assert!(
        trial
            .service
            .driver()
            .wake()
            .is_none_or(|wake| wake.candidate.is_none())
    );
}

#[tokio::test(start_paused = true)]
async fn a_candidates_weekly_reset_survives_a_later_five_hour_report_without_replacing_its_share() {
    let mut trial = Trial::with_outside(trial_script(), Arc::new(Looks::default()));
    for name in ["first", "later-reset", "earlier-reset"] {
        account(&mut trial, name, AccountAct::Added);
    }
    account(&mut trial, "first", AccountAct::Taken);
    trial.take(trial.reading("first", week(0.91)));
    set_ceiling(&mut trial, "first", Some(90.0));
    let old_reset = Time(START.0 + 20_000);
    trial.take(trial.reading("later-reset", weekly_reading(0.20, old_reset)));
    set_ceiling(&mut trial, "later-reset", Some(90.0));
    let (_, work) = trial.add("Take the candidate whose weekly quota lapses first", &[]);
    trial.let_on(work);
    tokio::time::advance(Duration::from_millis(1)).await;
    trial.set_moving_on(true);
    for expected in ["later-reset", "earlier-reset"] {
        let message = trial.next_message().await.expect("a candidate check");
        assert!(matches!(&message, Message::Tick { wake, .. }
            if wake.candidate.as_ref().is_some_and(|check| check.account == expected)));
        trial.take(message);
    }
    let driver = trial.service.driver();
    assert_eq!(driver.accounts().in_use(), Some("earlier-reset"));
    let reading = driver.account_ceilings("later-reset").next().unwrap().2.unwrap();
    assert_eq!((reading.used, reading.resets), (0.20, old_reset));
    assert!(!trial.work(work).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_account_taken_by_the_owner_is_checked_before_candidates_for_its_reported_limit() {
    let outside = Arc::new(Looks::default());
    let mut trial = Trial::with_outside(trial_script(), outside.clone());
    account(&mut trial, "eligible", AccountAct::Added);
    account(&mut trial, "refused", AccountAct::Added);
    account(&mut trial, "eligible", AccountAct::Taken);
    trial.take(trial.reading("refused", week(0.20).with_refusal(Some(Time(1_795_399_200_000)))));
    set_ceiling(&mut trial, "refused", Some(95.0));
    account(&mut trial, "refused", AccountAct::Taken);
    let (_, work) = trial.add("Wait for the account the owner took to be checked", &[]);
    trial.let_on(work);
    trial.set_moving_on(true);
    for expected in ["refused", "eligible"] {
        let message = trial.next_message().await.expect("a short request returns");
        assert!(matches!(&message, Message::Tick { under: Some(name), .. } if name == expected));
        trial.take(message);
    }
    assert_eq!(trial.service.driver().accounts().in_use(), Some("eligible"));
    assert!(!trial.work(work).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_eligible_account_with_pinned_work_can_take_waiting_unpinned_work() {
    let outside = Arc::new(Looks::default());
    let mut trial = Trial::with_outside(trial_script(), outside.clone());
    for name in ["first", "capped", "refused", "eligible"] {
        account(&mut trial, name, AccountAct::Added);
        trial.take(trial.reading(name, week(0.1)));
    }
    account(&mut trial, "first", AccountAct::Taken);
    set_ceiling(&mut trial, "first", Some(90.0));
    set_ceiling(&mut trial, "capped", Some(15.0));
    set_ceiling(&mut trial, "refused", Some(95.0));
    let (item, pinned) = trial.add("Stay on the capped account", &[]);
    pin_to(&mut trial, item, "first");
    let (item, eligible_work) = trial.add("Stay on the eligible account", &[]);
    pin_to(&mut trial, item, "eligible");
    trial.let_on(eligible_work);
    trial.until_the_owners_call(eligible_work).await;
    trial.take(trial.reading("first", week(0.9)));
    let (_, plain) = trial.add("Go on with the account in use", &[]);
    for work in [pinned, plain] {
        trial.let_on(work);
        assert!(trial.work(work).records.rounds.is_empty());
    }
    trial.set_moving_on(true);
    for expected in ["capped", "refused", "eligible"] {
        let message = trial.next_message().await.expect("the candidate check comes back");
        assert!(
            matches!(&message, Message::Tick { wake, .. } if wake.candidate.as_ref().is_some_and(|check| check.account == expected))
        );
        trial.take(message);
    }
    assert_eq!(trial.service.driver().accounts().in_use(), Some("eligible"));
    assert!(trial.work(pinned).records.rounds.is_empty());
    assert!(!trial.work(plain).records.rounds.is_empty());
    assert_eq!(
        *outside.under.lock().unwrap(),
        [
            Some("capped".to_string()),
            Some("refused".to_string()),
            Some("eligible".to_string())
        ]
    );
    let moved = trial.service.driver().moves_since(START).next().unwrap();
    assert_eq!(moved.left_ceiling.unwrap().percent, "90");
}

#[tokio::test(start_paused = true)]
async fn two_usage_ceilings_release_independently_and_survive_restart() {
    let outside = Arc::new(Looks::default());
    let mut trial = Trial::with_outside(trial_script(), outside.clone());
    trial.account_for("first", AccountAct::Added, "codex");
    trial.account_for("first", AccountAct::Taken, "codex");
    let deadline = Time(START.0 + 20_000);
    let reported_reset = Time(deadline.0 - 1_000);
    let short_reset = Time(START.0 + 10_000);
    let mut readings = weekly_reading(0.88, deadline).windows().to_vec();
    let mut short = readings[0].clone();
    short.name = "five_hour".to_string();
    short.length = Some(18_000_000);
    short.resets = Some(short_reset);
    short.lapses = false;
    short.utilization = Some(0.91);
    readings.push(short);
    trial.take(trial.reading("first", Said::Windows(readings)));
    set_ceiling(&mut trial, "first", Some(89.0));
    set_window_ceiling(&mut trial, "first", "five_hour", Some(90.0));
    let addition = trial.service.driver().accounts().addition("first");
    tokio::time::advance(Duration::from_secs(1)).await;
    let at = trial.clock.now().unwrap();
    trial.take(Message::UsageObserved {
        account: "first".to_string(),
        addition,
        observations: vec![
            (at, weekly_reading(0.90, deadline)),
            (at, weekly_reading(0.90, reported_reset)),
        ],
    });
    trial.restart();
    let (_, percent, reading) = trial
        .service
        .driver()
        .account_ceilings("first")
        .find(|(name, _, _)| *name == "seven_day")
        .unwrap();
    let reading = reading.unwrap();
    assert_eq!((percent, reading.used, reading.resets), (89.0, 0.90, reported_reset));
    assert_eq!(
        trial
            .service
            .driver()
            .ceiling_hold("first")
            .expect("the saved hold")
            .until,
        deadline
    );
    assert_eq!(trial.service.driver().usage_expiry(), Some(short_reset));
    tokio::task::yield_now().await;
    assert!(outside.under.lock().unwrap().is_empty());
    assert!(outside.reads.lock().unwrap().is_empty(), "startup did not read usage");

    set_ceiling(&mut trial, "first", None);
    let driver = trial.service.driver();
    assert!(
        driver.gate().holds_agents(),
        "clearing the weekly ceiling leaves the five-hour hold"
    );
    let remaining = driver.ceiling_hold("first").expect("the five-hour ceiling still holds");
    assert_eq!(
        (remaining.reason.window.as_str(), remaining.until),
        ("five_hour", short_reset)
    );
    set_window_ceiling(&mut trial, "first", "five_hour", None);
    assert!(
        !trial.service.driver().gate().holds_agents(),
        "clearing the last ceiling opens dispatch"
    );

    // Reapply both ceilings to exercise their expiry in the same trial.
    set_ceiling(&mut trial, "first", Some(89.0));
    set_window_ceiling(&mut trial, "first", "five_hour", Some(90.0));
    let expiry = trial.next_message().await.expect("the five-hour reading expires first");
    assert!(matches!(expiry, Message::UsageExpired { at } if at == short_reset));
    trial.take(expiry);
    assert_eq!(
        trial
            .service
            .driver()
            .account_ceilings("first")
            .find(|(name, _, _)| *name == "five_hour"),
        Some(("five_hour", 90.0, None))
    );
    assert_eq!(trial.service.driver().ceiling_hold("first").unwrap().until, deadline);
    let expiry = trial
        .next_message()
        .await
        .expect("the weekly reading expires separately");
    assert!(matches!(expiry, Message::UsageExpired { at } if at == deadline));
    trial.take(expiry);
    assert!(!trial.service.driver().gate().holds_agents());

    trial.restart();
    assert_eq!(
        trial.service.driver().account_ceilings("first").collect::<Vec<_>>(),
        [("five_hour", 90.0, None), ("seven_day", 89.0, None)]
    );
    account(&mut trial, "second", AccountAct::Added);
    account(&mut trial, "second", AccountAct::Taken);
    let addition = trial.service.driver().accounts().addition("first");
    account(&mut trial, "first", AccountAct::Removed);
    account(&mut trial, "first", AccountAct::Added);
    let now = trial.clock.now().unwrap();
    trial.take(Message::UsageObserved {
        account: "first".to_string(),
        addition,
        observations: vec![(now, weekly_reading(0.92, Time(now.0 + 1_000)).with_refusal(None))],
    });
    assert!(
        said(&trial, "first").is_none(),
        "the former account's read was discarded"
    );
    trial.restart();
    assert!(trial.service.driver().account_ceilings("first").next().is_none());
    account(&mut trial, "first", AccountAct::Taken);
    let (_, work) = trial.add("Run under the re-added account", &[]);
    trial.let_on(work);
    assert!(!trial.work(work).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_provider_recovery_with_no_reading_keeps_the_ceiling_until_the_next_cycle() {
    let mut trial = Trial::opened(failing_as("usage_limit", Some(3_600_000)), Some(Pings::default()), None);
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    while !trial.service.driver().limits().contains_key("first") {
        assert!(trial.step().await.is_some(), "the provider refuses the round");
    }
    let account = "first".to_string();
    let now = trial.clock.now().unwrap();
    let resets = Time(now.0 + 3_600_000);
    let reading = weekly_reading(0.91, resets);
    let addition = trial.service.driver().accounts().addition(&account);
    trial.take(trial.reading(&account, reading.clone().with_refusal(Some(resets))));
    set_ceiling(&mut trial, &account, Some(90.0));
    set_ceiling(&mut trial, &account, None);
    assert!(
        trial.service.driver().gate().holds_agents(),
        "the provider still refuses rounds"
    );
    set_ceiling(&mut trial, &account, Some(90.0));
    trial.take(Message::Looked {
        account: account.clone(),
        addition,
        began: now,
        heard: Heard {
            not_read: Some("The read failed".to_string()),
            ..Found::Well.into()
        },
    });
    assert!(!trial.service.driver().limits().contains_key(&account));
    assert!(trial.service.driver().ceiling_hold(&account).is_some());
    assert_eq!(
        trial.service.driver().usage().of(&account).unwrap().not_read.as_deref(),
        Some("The read failed")
    );
    assert_eq!(trial.service.driver().usage_expiry(), Some(resets));
    tokio::time::advance(Duration::from_millis(3_600_000)).await;
    let deadline = trial
        .next_message()
        .await
        .expect("the engine wakes at the ceiling deadline");
    let next = trial.clock.now().unwrap();
    assert!(next.0 <= resets.0 + 1, "the timer did not wait a second hour");
    assert!(matches!(&deadline, Message::UsageExpired { at } if *at == resets));
    trial.take(deadline);
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: next,
        read: Some(Err("The next cycle could not be read".to_string())),
    });
    assert!(!trial.service.driver().gate().holds_agents());
    assert!(
        trial
            .service
            .driver()
            .account_ceilings(&account)
            .next()
            .unwrap()
            .2
            .is_none()
    );
    trial.take(Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(next, weekly_reading(0.02, Time(resets.0 + 604_800_000)))],
    });
    trial.take(Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(now, reading)],
    });
    assert!(trial.service.driver().ceiling_hold(&account).is_none());
    assert_eq!(
        trial
            .service
            .driver()
            .account_ceilings(&account)
            .next()
            .unwrap()
            .2
            .unwrap()
            .used,
        0.02
    );
}

#[tokio::test(start_paused = true)]
async fn a_new_cycle_releases_the_previous_ceiling_and_a_late_old_reading_cannot_restore_it() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    let early = Time(START.0 + 5_000);
    let late = Time(early.0 + 1_000);
    trial.take(trial.reading(&account, weekly_reading(0.90, late)));
    set_ceiling(&mut trial, &account, Some(90.0));
    let addition = trial.service.driver().accounts().addition(&account);
    let observe = |at, said| Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(at, said)],
    };
    let mut short = weekly_reading(0.1, Time(early.0 + 20_000)).windows()[0].clone();
    short.name = "five_hour".to_string();
    short.lapses = false;
    short.length = Some(18_000_000);
    trial.take(observe(START, weekly_reading(0.91, early)));
    trial.take(observe(START, Said::Windows(vec![short.clone()])));
    let hold = trial
        .service
        .driver()
        .ceiling_hold(&account)
        .expect("the weekly hold survives a short reading");
    assert_eq!((hold.reason.window.as_str(), hold.until), ("seven_day", late));
    let mut incomplete = weekly_reading(0.02, early).windows()[0].clone();
    incomplete.resets = None;
    trial.take(observe(START, Said::Windows(vec![incomplete])));
    assert_eq!(trial.service.driver().ceiling_hold(&account).unwrap().until, late);

    tokio::time::advance(Duration::from_secs(5)).await;
    assert!(trial.service.driver().gate().holds_agents());
    trial.take(observe(early, weekly_reading(0.02, Time(early.0 + 604_799_000))));
    assert!(!trial.service.driver().gate().holds_agents());
    trial.take(observe(START, weekly_reading(0.95, late)));
    tokio::time::advance(Duration::from_millis(100)).await;
    // The provider can still return the previous cycle just after the boundary.
    let mut old = weekly_reading(0.95, late).windows()[0].clone();
    old.allowed = false;
    old.refused = true;
    trial.take(observe(Time(early.0 + 100), Said::Windows(vec![old])));
    assert_eq!(
        trial
            .service
            .driver()
            .account_ceilings(&account)
            .next()
            .unwrap()
            .2
            .unwrap()
            .used,
        0.02
    );
    assert!(!trial.service.driver().gate().holds_agents());
    let mut previous_week = weekly_reading(0.95, late).windows().to_vec();
    previous_week.push(short);
    trial.take(observe(
        Time(early.0 + 100),
        Said::Windows(previous_week).with_refusal(Some(late)),
    ));
    assert!(!trial.service.driver().gate().holds_agents());
}

#[tokio::test(start_paused = true)]
async fn a_fractional_ceiling_holds_at_equality_and_accepts_the_next_lower_share() {
    let mut trial = Trial::open();
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let equal = 0.8954_f64;
    trial.take(trial.reading("first", week(equal.next_down())));
    set_ceiling(&mut trial, "first", Some(89.54));
    assert!(!trial.service.driver().gate().holds_agents());
    trial.take(trial.reading("first", week(equal)));
    assert!(trial.service.driver().gate().holds_agents());

    // The percentage lies between the decimal values of two adjacent provider shares.
    let below = 0.5000000000000001_f64;
    trial.take(trial.reading("first", week(below)));
    set_ceiling(&mut trial, "first", Some(50.000000000000014));
    assert!(!trial.service.driver().gate().holds_agents());
    trial.take(trial.reading("first", week(below.next_up())));
    assert!(trial.service.driver().gate().holds_agents());
}

#[tokio::test(start_paused = true)]
async fn a_late_whole_account_refusal_cannot_override_a_newer_report_covering_its_windows() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account_for(&account, AccountAct::Added, "codex");
    trial.account_for(&account, AccountAct::Taken, "codex");
    let addition = trial.service.driver().accounts().addition(&account);
    let began = Time(START.0 + 1_000);
    tokio::time::advance(Duration::from_secs(1)).await;
    let mut windows = weekly_reading(0.89, Time(START.0 + 10_000)).windows().to_vec();
    let mut short = windows[0].clone();
    short.name = "five_hour".to_string();
    short.lapses = false;
    short.length = Some(18_000_000);
    windows.push(short);
    let allowed = Said::Windows(windows);
    let report = |at, said| Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(at, said)],
    };
    trial.take(report(began, allowed.clone()));
    set_ceiling(&mut trial, &account, Some(95.0));
    trial.take(report(START, allowed.clone().with_refusal(None)));
    assert!(
        !trial.service.driver().gate().holds_agents(),
        "the older account refusal is stale"
    );

    trial.take(report(began, allowed.clone().with_refusal(None)));
    assert!(
        trial.service.driver().gate().holds_agents(),
        "a current refusal can arrive with valid readings"
    );
    trial.take(report(began, Said::Windows(allowed.windows()[..1].to_vec())));
    assert!(
        trial.service.driver().gate().holds_agents(),
        "one window alone does not confirm recovery"
    );
    trial.take(report(began, allowed));
    assert!(!trial.service.driver().gate().holds_agents());
}

#[tokio::test(start_paused = true)]
async fn a_whole_account_refusal_kept_with_a_reading_and_its_recovery_survive_restart() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account_for(&account, AccountAct::Added, "codex");
    trial.account_for(&account, AccountAct::Taken, "codex");
    let addition = trial.service.driver().accounts().addition(&account);
    let resets = Time(START.0 + 20_000);
    let refused = weekly_reading(0.91, resets).with_refusal(None);
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: START,
        read: Some(Ok(refused.clone())),
    });
    set_ceiling(&mut trial, &account, Some(95.0));
    trial.restart();
    assert!(
        trial.service.driver().gate().holds_agents(),
        "the whole-account refusal survives"
    );
    assert!(trial.service.driver().ceiling_hold(&account).is_none());
    let (_, work) = trial.add("Wait for the provider to allow calls", &[]);
    trial.let_on(work);
    assert!(trial.work(work).records.rounds.is_empty());

    tokio::time::advance(Duration::from_secs(1)).await;
    let began = trial.clock.now().unwrap();
    trial.take(Message::Looked {
        account: account.clone(),
        addition,
        began,
        heard: Found::Well.into(),
    });
    assert!(!trial.work(work).records.rounds.is_empty());
    let between_checks = Time(began.0 + 500);
    tokio::time::advance(Duration::from_secs(1)).await;
    trial.take(Message::Looked {
        account: account.clone(),
        addition,
        began: trial.clock.now().unwrap(),
        heard: Found::Well.into(),
    });
    trial.restart();
    let restored = trial
        .service
        .driver()
        .account_ceilings(&account)
        .next()
        .unwrap()
        .2
        .unwrap();
    assert_eq!((restored.at, restored.used), (START, 0.91));
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: between_checks,
        read: Some(Ok(refused)),
    });
    assert!(
        !trial.service.driver().gate().holds_agents(),
        "replay cannot undo the recovered availability"
    );
    let reading = trial
        .service
        .driver()
        .account_ceilings(&account)
        .next()
        .unwrap()
        .2
        .unwrap();
    assert_eq!((reading.at, reading.used), (between_checks, 0.91));
}

#[tokio::test(start_paused = true)]
async fn a_whole_account_refusal_still_holds_when_one_window_has_expired() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account_for(&account, AccountAct::Added, "codex");
    trial.account_for(&account, AccountAct::Taken, "codex");
    let addition = trial.service.driver().accounts().addition(&account);
    let mut windows = weekly_reading(0.91, Time(START.0 + 20_000)).windows().to_vec();
    let mut short = windows[0].clone();
    short.name = "five_hour".to_string();
    short.lapses = false;
    short.length = Some(18_000_000);
    short.resets = Some(Time(START.0 - 100));
    windows.push(short);
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: START,
        read: Some(Ok(Said::Windows(windows).with_refusal(None))),
    });
    set_ceiling(&mut trial, &account, Some(95.0));
    set_window_ceiling(&mut trial, &account, "five_hour", Some(95.0));
    assert!(trial.service.driver().gate().holds_agents());
    assert!(trial.service.driver().ceiling_hold(&account).is_none());
    let driver = trial.service.driver();
    let mut ceilings = driver.account_ceilings(&account);
    assert_eq!(ceilings.next(), Some(("five_hour", 95.0, None)));
    assert_eq!(ceilings.next().unwrap().2.unwrap().used, 0.91);
}

#[tokio::test(start_paused = true)]
async fn a_failed_read_without_a_current_measurement_leaves_dispatch_to_the_provider() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account_for(&account, AccountAct::Added, "codex");
    trial.account_for(&account, AccountAct::Taken, "codex");
    let addition = trial.service.driver().accounts().addition(&account);
    let mut window = weekly_reading(0.91, Time(START.0 + 20_000)).windows()[0].clone();
    window.utilization = None;
    trial.take(trial.reading(
        &account,
        Said::Windows(vec![window]).with_refusal(Some(Time(START.0 + 20_000))),
    ));
    set_ceiling(&mut trial, &account, Some(90.0));
    let why = "The provider did not return usage.";
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: START,
        read: Some(Err(why.to_string())),
    });
    assert_eq!(
        trial.service.driver().account_ceilings(&account).next(),
        Some(("seven_day", 90.0, None))
    );
    assert_eq!(
        trial.service.driver().usage().of(&account).unwrap().not_read.as_deref(),
        Some(why)
    );
    let (_, work) = trial.add("Wait for the provider to allow requests", &[]);
    trial.let_on(work);
    assert!(trial.work(work).records.rounds.is_empty());

    tokio::time::advance(Duration::from_secs(1)).await;
    trial.take(Message::Looked {
        account,
        addition,
        began: Time(START.0 + 1_000),
        heard: Heard {
            not_read: Some(why.to_string()),
            ..Found::Well.into()
        },
    });
    assert!(!trial.work(work).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_expired_window_cannot_confirm_recovery_from_a_whole_account_refusal() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    let addition = trial.service.driver().accounts().addition(&account);
    let resets = Time(START.0 + 3_000);
    let provider_reset = Time(START.0 + 20_000);
    let current = weekly_reading(0.8, resets);
    let report = |at, said| Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(at, said)],
    };
    trial.take(report(START, current.clone().with_refusal(Some(provider_reset))));
    set_ceiling(&mut trial, &account, Some(90.0));
    let (_, work) = trial.add("Wait for a current provider allowance", &[]);
    trial.let_on(work);
    assert!(trial.work(work).records.rounds.is_empty());

    tokio::time::advance(Duration::from_secs(2)).await;
    let now = trial.clock.now().unwrap();
    trial.take(report(now, weekly_reading(0.2, Time(resets.0 - 1_000))));
    assert_eq!(
        trial
            .service
            .driver()
            .reported_limit(&account)
            .map(|limit| limit.resets),
        Some(Some(provider_reset)),
        "an expired allowance supplies no evidence about the standing refusal"
    );
    assert!(trial.work(work).records.rounds.is_empty());

    trial.take(report(now, current));
    assert!(!trial.work(work).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_saved_provider_refusal_still_holds_after_the_ceiling_reading_expires_and_the_engine_restarts() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    let reset = Time(START.0 + 5_000);
    let provider_reset = Time(START.0 + 20_000);
    trial.take(trial.reading(&account, weekly_reading(0.91, reset).with_refusal(Some(provider_reset))));
    set_ceiling(&mut trial, &account, Some(90.0));
    let expiry = trial.next_message().await.expect("the reading expires");
    assert!(matches!(expiry, Message::UsageExpired { at } if at == reset));
    trial.take(expiry);
    assert!(trial.service.driver().ceiling_hold(&account).is_none());
    assert_eq!(
        trial.service.driver().reported_limit(&account).unwrap().resets,
        Some(provider_reset)
    );

    set_ceiling(&mut trial, &account, Some(95.0));
    trial.restart();
    assert_eq!(
        trial.service.driver().account_ceilings(&account).next(),
        Some(("seven_day", 95.0, None))
    );
    let (_, work) = trial.add("Wait until the provider restriction ends", &[]);
    trial.let_on(work);
    assert!(
        trial.work(work).records.rounds.is_empty(),
        "restart must preserve the provider restriction until its own deadline"
    );
    let expiry = trial.next_message().await.expect("the provider restriction expires");
    assert!(matches!(expiry, Message::UsageExpired { at } if at == provider_reset));
    trial.take(expiry);
    assert!(!trial.work(work).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_check_keeps_its_request_refusal_and_parallel_reading_across_restart() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account_for(&account, AccountAct::Added, "codex");
    trial.account_for(&account, AccountAct::Taken, "codex");
    let addition = trial.service.driver().accounts().addition(&account);
    let reading_at = Time(START.0 + 200);
    let reading = weekly_reading(0.91, Time(START.0 + 20_000));
    tokio::time::advance(Duration::from_millis(200)).await;
    trial.take(Message::Looked {
        account: account.clone(),
        addition,
        began: START,
        heard: Heard {
            found: Found::Down {
                failure: Failure::UsageLimit,
                why: "The short request was refused.".to_string(),
                resets: None,
            },
            usage: Some(reading.clone().with_refusal(None)),
            observations: Some(vec![(START, Said::Limit { resets: None }), (reading_at, reading)]),
            not_read: None,
        },
    });
    set_ceiling(&mut trial, &account, Some(95.0));
    assert!(trial.service.driver().gate().holds_agents());
    trial.restart();
    let driver = trial.service.driver();
    assert!(driver.gate().holds_agents(), "the request refusal survived");
    assert!(driver.ceiling_hold(&account).is_none());
    let saved = driver.account_ceilings(&account).next().unwrap().2.unwrap();
    assert_eq!((saved.at, saved.used), (reading_at, 0.91));
    assert_eq!(saved.whole_account.as_ref().unwrap().at, START);

    let expiry = trial.next_message().await.expect("the reading expires");
    assert!(matches!(expiry, Message::UsageExpired { .. }));
    trial.take(expiry);
    assert!(trial.service.driver().gate().holds_agents());
    trial.take(Message::Looked {
        addition: trial.service.driver().accounts().addition(&account),
        began: trial.clock.now().unwrap(),
        account: account.clone(),
        heard: Found::Well.into(),
    });
    assert!(!trial.service.driver().gate().holds_agents());
    trial.restart();
    assert!(
        trial.service.driver().reported_limit(&account).is_none(),
        "a successful check after the reading expires survives restart"
    );
}

#[tokio::test(start_paused = true)]
async fn clearing_a_ceiling_does_not_release_a_refusal_from_a_standalone_read() {
    let mut trial = Trial::open();
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    trial.take(trial.reading("first", week(0.91)));
    set_ceiling(&mut trial, "first", Some(90.0));
    let addition = trial.service.driver().accounts().addition("first");
    let resets = Time(START.0 + 20_000);
    let read = |at, said| Message::UsageRead {
        account: "first".to_string(),
        addition,
        at,
        read: Some(Ok(said)),
    };
    trial.take(read(START, weekly_reading(0.91, resets).with_refusal(Some(resets))));
    set_ceiling(&mut trial, "first", None);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    assert!(trial.work(work).records.rounds.is_empty());
    tokio::time::advance(Duration::from_secs(1)).await;
    trial.take(read(Time(START.0 + 1_000), weekly_reading(0.91, resets)));
    assert!(!trial.work(work).records.rounds.is_empty());
    trial.take(read(
        Time(START.0 + 1_000),
        weekly_reading(0.91, resets).with_refusal(Some(resets)),
    ));
    assert!(
        !trial.service.driver().gate().holds_agents(),
        "fresh refusals follow the uncapped account's rules"
    );
}

#[tokio::test(start_paused = true)]
async fn a_provider_refusal_already_holding_dispatch_survives_clearing_the_last_ceiling_and_restarting() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    let resets = Time(START.0 + 20_000);
    let current = weekly_reading(0.91, resets);
    trial.take(trial.reading(&account, current.clone()));
    set_ceiling(&mut trial, &account, Some(90.0));
    let addition = trial.service.driver().accounts().addition(&account);
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: START,
        read: Some(Ok(current.clone().with_refusal(Some(resets)))),
    });
    set_ceiling(&mut trial, &account, None);
    assert!(trial.service.driver().ceiling_hold(&account).is_none());
    assert!(trial.service.driver().reported_limit(&account).is_some());

    trial.restart();
    assert!(trial.service.driver().account_ceilings(&account).next().is_none());
    assert_eq!(trial.service.driver().usage_expiry(), Some(resets));
    let (_, work) = trial.add("Wait for the provider after the last ceiling is cleared", &[]);
    trial.let_on(work);
    assert!(
        trial.work(work).records.rounds.is_empty(),
        "the cleared ceiling does not make a standing provider refusal end at restart"
    );

    tokio::time::advance(Duration::from_secs(1)).await;
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: trial.clock.now().unwrap(),
        read: Some(Ok(current.clone())),
    });
    assert!(!trial.work(work).records.rounds.is_empty());

    trial.restart();
    assert!(
        trial.service.driver().reported_limit(&account).is_none(),
        "recovery survives restart"
    );
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition: trial.service.driver().accounts().addition(&account),
        at: trial.clock.now().unwrap(),
        read: Some(Ok(current.with_refusal(Some(resets)))),
    });
    assert!(
        trial.service.driver().reported_limit(&account).is_none(),
        "a fresh report follows the uncapped rules"
    );
}

#[tokio::test(start_paused = true)]
async fn a_retained_provider_refusal_that_ends_while_the_engine_is_stopped_is_taken_out_of_the_store() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    let resets = Time(START.0 + 20_000);
    let current = weekly_reading(0.91, resets);
    trial.take(trial.reading(&account, current.clone()));
    set_ceiling(&mut trial, &account, Some(90.0));
    let addition = trial.service.driver().accounts().addition(&account);
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: START,
        read: Some(Ok(current.with_refusal(Some(resets)))),
    });
    set_ceiling(&mut trial, &account, None);
    let kept = |trial: &Trial| {
        store::Store::open(&trial.path)
            .unwrap()
            .retained_provider_limits()
            .unwrap()
    };
    assert_eq!(kept(&trial).len(), 1, "the refusal standing at the clear is kept");

    tokio::time::advance(Duration::from_secs(21)).await;
    trial.restart();
    assert!(
        trial.service.driver().reported_limit(&account).is_none(),
        "the refusal has ended by the restart"
    );
    assert!(
        kept(&trial).is_empty(),
        "a refusal that ended while the engine was stopped is not restored again at each start"
    );
}

#[tokio::test(start_paused = true)]
async fn a_retained_provider_refusal_does_not_outlive_the_removal_of_its_account() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    let resets = Time(START.0 + 20_000);
    let current = weekly_reading(0.91, resets);
    trial.take(trial.reading(&account, current.clone()));
    set_ceiling(&mut trial, &account, Some(90.0));
    let addition = trial.service.driver().accounts().addition(&account);
    trial.take(Message::UsageRead {
        account: account.clone(),
        addition,
        at: START,
        read: Some(Ok(current.with_refusal(Some(resets)))),
    });
    set_ceiling(&mut trial, &account, None);
    assert!(trial.service.driver().reported_limit(&account).is_some());

    trial.account("second", AccountAct::Added);
    trial.account("second", AccountAct::Taken);
    trial.account(&account, AccountAct::Removed);
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    trial.restart();
    assert!(
        trial.service.driver().reported_limit(&account).is_none(),
        "the re-added account has no refusal of the removed one"
    );
    let (_, work) = trial.add("Run under the re-added account", &[]);
    trial.let_on(work);
    assert!(!trial.work(work).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn only_a_current_report_of_the_refused_window_can_release_it_by_reading() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    let addition = trial.service.driver().accounts().addition(&account);
    let resets = Time(START.0 + 20_000);
    let allowed = weekly_reading(0.91, resets);
    trial.take(trial.reading(&account, allowed.clone()));
    set_ceiling(&mut trial, &account, Some(95.0));
    let mut week = allowed.windows()[0].clone();
    week.refused = true;
    week.allowed = false;
    let mut short = allowed.windows()[0].clone();
    short.name = "five_hour".to_string();
    short.lapses = false;
    short.length = Some(18_000_000);
    let later = Time(START.0 + 1_000);
    tokio::time::advance(Duration::from_secs(1)).await;
    trial.take(Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(START, Said::Windows(vec![week])), (later, Said::Windows(vec![short]))],
    });
    let (_, work) = trial.add("Wait on the provider's weekly limit", &[]);
    trial.let_on(work);
    assert!(
        trial.work(work).records.rounds.is_empty(),
        "the five-hour window cannot release the week"
    );
    trial.take(Message::Looked {
        account: account.clone(),
        addition,
        began: Time(START.0 - 1),
        heard: Heard {
            usage: Some(allowed.clone()),
            observations: Some(vec![(Time(START.0 - 1), allowed.clone())]),
            ..Found::Well.into()
        },
    });
    assert!(
        trial.work(work).records.rounds.is_empty(),
        "the old check cannot release the week"
    );
    trial.take(Message::UsageObserved {
        account,
        addition,
        observations: vec![(later, allowed)],
    });
    assert!(
        !trial.work(work).records.rounds.is_empty(),
        "a current report of the week releases it"
    );
}

#[tokio::test(start_paused = true)]
async fn a_saved_window_refusal_and_its_recovery_survive_restart() {
    let mut trial = Trial::open();
    let account = "first".to_string();
    trial.account(&account, AccountAct::Added);
    trial.account(&account, AccountAct::Taken);
    let mut window = weekly_reading(0.91, Time(START.0 + 20_000)).windows()[0].clone();
    window.refused = true;
    window.allowed = false;
    let refused = Said::Windows(vec![window]);
    trial.take(trial.reading(&account, refused.clone()));
    set_ceiling(&mut trial, &account, Some(95.0));
    trial.restart();

    assert!(
        trial.service.driver().gate().holds_agents(),
        "the saved provider refusal holds at 91% with a 95% ceiling"
    );
    let (_, work) = trial.add("Wait until the provider allows new rounds", &[]);
    trial.let_on(work);
    assert!(trial.work(work).records.rounds.is_empty());
    tokio::time::advance(Duration::from_secs(1)).await;
    let addition = trial.service.driver().accounts().addition(&account);
    let began = trial.clock.now().unwrap();
    trial.take(Message::Looked {
        account: account.clone(),
        addition,
        began,
        heard: Found::Well.into(),
    });
    assert!(!trial.work(work).records.rounds.is_empty());
    trial.restart();
    trial.take(Message::UsageObserved {
        account: account.clone(),
        addition,
        observations: vec![(START, refused)],
    });
    assert!(trial.service.driver().reported_limit(&account).is_none());
    let reading = trial
        .service
        .driver()
        .account_ceilings(&account)
        .next()
        .unwrap()
        .2
        .unwrap();
    assert_eq!(
        (reading.at, reading.used, reading.provider_access().refused),
        (START, 0.91, false)
    );
}

#[tokio::test(start_paused = true)]
async fn adding_an_account_with_a_reading_dispatches_work_whose_ceiling_expired() {
    let mut trial = Trial::open();
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let resets = Time(START.0 + 5_000);
    trial.take(trial.reading("first", weekly_reading(0.91, resets)));
    set_ceiling(&mut trial, "first", Some(90.0));
    let (_, work) = trial.add("Wait for the first account's reset", &[]);
    trial.let_on(work);
    assert!(trial.work(work).records.rounds.is_empty());
    tokio::time::advance(Duration::from_secs(5)).await;
    let (reply, mut answer) = oneshot::channel();
    trial.take(Message::Account {
        name: "second".to_string(),
        change: AccountChange::Add {
            kind: store::AccountKind::Token,
            program: "claude".to_string(),
            heard: Some(Heard {
                usage: Some(week(0.2)),
                ..Found::Well.into()
            }),
        },
        reply,
    });
    answer.try_recv().unwrap().unwrap();
    assert!(!trial.work(work).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn expiry_releases_the_account_in_use_even_when_a_candidate_check_would_wait() {
    for candidate_is_capped in [true, false] {
        let outside = Arc::new(Looks {
            gate: Some(Semaphore::new(0)),
            ..Looks::default()
        });
        let mut trial = Trial::with_outside(trial_script(), outside.clone());
        let deadline = Time(START.0 + 5_000);
        for name in ["first", "second"] {
            account(&mut trial, name, AccountAct::Added);
            trial.take(trial.reading(name, weekly_reading(0.91, deadline)));
        }
        account(&mut trial, "first", AccountAct::Taken);
        set_ceiling(&mut trial, "first", Some(90.0));
        if candidate_is_capped {
            set_ceiling(&mut trial, "second", Some(90.0));
        }
        let (_, work) = trial.add("Greet the user", &[]);
        trial.let_on(work);
        trial.set_moving_on(true);
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(outside.under.lock().unwrap().len(), usize::from(!candidate_is_capped));
        let expiry = trial
            .next_message()
            .await
            .expect("expiry arrives without a check result");
        trial.take(expiry);
        assert!((deadline.0..=deadline.0 + 1).contains(&trial.clock.now().unwrap().0));
        assert_eq!(trial.service.driver().accounts().in_use(), Some("first"));
        assert!(!trial.work(work).records.rounds.is_empty());
        assert_eq!(outside.under.lock().unwrap().len(), usize::from(!candidate_is_capped));
    }
}

#[tokio::test(start_paused = true)]
async fn a_candidate_read_releases_its_pinned_work_after_switching_is_turned_off() {
    let mut trial = Trial::open();
    for (name, share) in [("first", 0.91), ("second", 0.2)] {
        account(&mut trial, name, AccountAct::Added);
        trial.take(trial.reading(name, week(share)));
        set_ceiling(&mut trial, name, Some(90.0));
    }
    account(&mut trial, "first", AccountAct::Taken);
    let (_, plain) = trial.add("Wait on the account in use", &[]);
    trial.let_on(plain);
    trial.set_moving_on(true);
    let wake = trial.service.driver().wake().expect("a candidate check is due");
    assert_eq!(wake.candidate.as_ref().unwrap().account, "second");
    trial.take(trial.reading("second", week(0.91)));
    trial.set_moving_on(false);
    let (item, pinned) = trial.add("Wait on the second account", &[]);
    pin_to(&mut trial, item, "second");
    trial.let_on(pinned);
    assert!(trial.work(pinned).records.rounds.is_empty());
    let addition = trial.service.driver().accounts().addition("second");
    trial.take(Message::Tick {
        wake,
        heard: Some(Heard {
            usage: Some(week(0.2)),
            ..Found::Well.into()
        }),
        under: Some("second".to_string()),
        addition,
        host_reached: None,
    });
    assert!(!trial.work(pinned).records.rounds.is_empty());
    assert!(trial.work(plain).records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_idle_accounts_low_reading_expires_and_notifies_settings_at_the_established_reset() {
    let mut trial = Trial::open();
    account(&mut trial, "first", AccountAct::Added);
    let early = Time(START.0 + 4_000);
    let late = Time(early.0 + 1_000);
    trial.take(trial.reading("first", weekly_reading(0.2, late)));
    set_ceiling(&mut trial, "first", Some(90.0));
    trial.take(trial.reading("first", weekly_reading(0.3, early)));
    let mut changes = trial.service.handle().changes();
    let expiry = trial
        .next_message()
        .await
        .expect("the low reading expires while the engine is idle");
    assert!((late.0..=late.0 + 1).contains(&trial.clock.now().unwrap().0));
    trial.take(expiry);
    assert!(changes.try_recv().unwrap().accounts);
    assert_eq!(
        trial.service.driver().account_ceilings("first").next(),
        Some(("seven_day", 90.0, None))
    );
}

#[tokio::test(start_paused = true)]
async fn the_usage_ceiling_uses_the_measured_share_with_its_full_precision() {
    let mut script = trial_script();
    script.slots = Some(4);
    let mut trial = Trial::with(script);
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let resets = Time(START.0 + 302_400_000);
    trial.take(trial.reading("first", weekly_reading(0.89, resets)));
    set_ceiling(&mut trial, "first", Some(90.0));
    let (_, running) = trial.add("Greet the user", &[]);
    trial.let_on(running);
    let first_round = trial.work(running).records.rounds.len();
    assert!(first_round > 0, "a round starts at 89%");

    trial.take(trial.reading("first", weekly_reading(0.8999, resets)));
    let (_, fractional) = trial.add("Greet a second user", &[]);
    trial.let_on(fractional);
    assert!(
        !trial.work(fractional).records.rounds.is_empty(),
        "a round starts at 89.99%"
    );

    trial.take(trial.reading("first", weekly_reading(0.90, resets)));
    let (_, held) = trial.add("Greet a third user", &[]);
    trial.let_on(held);
    assert!(trial.work(held).records.rounds.is_empty(), "a new round is held at 90%");
    while trial.work(running).records.returned.is_empty() {
        assert!(trial.step().await.is_some(), "the round already started comes back");
    }
    let completed = trial.work(running);
    assert_eq!(completed.records.returned[0].ended, decide::Ending::CameBack);
    assert_eq!(completed.records.rounds.len(), first_round);
    trial.take(trial.reading("first", weekly_reading(0.91, resets)));
    assert!(
        trial.work(held).records.rounds.is_empty(),
        "work is still held above the ceiling"
    );
    set_ceiling(&mut trial, "first", Some(92.0));
    assert!(
        !trial.work(held).records.rounds.is_empty(),
        "raising the ceiling lets work begin"
    );
    set_ceiling(&mut trial, "first", Some(91.0));
    let (_, next) = trial.add("Wait after lowering the ceiling", &[]);
    trial.let_on(next);
    assert!(
        trial.work(next).records.rounds.is_empty(),
        "the lower ceiling takes effect immediately"
    );
    set_ceiling(&mut trial, "first", None);
    assert!(
        !trial.work(next).records.rounds.is_empty(),
        "clearing the ceiling lets work begin"
    );
}

#[tokio::test(start_paused = true)]
async fn the_ceiling_waits_for_its_established_deadline_and_then_dispatches_without_a_check() {
    let outside = Arc::new(Looks::default());
    let mut trial = Trial::with_outside(trial_script(), outside.clone());
    let early = Time(1_798_019_658_000);
    let late = Time(1_798_019_659_000);
    let observed = Time(early.0 - 5_000);
    tokio::time::advance(Duration::from_millis(observed.0 - START.0)).await;
    for name in ["first", "second"] {
        account(&mut trial, name, AccountAct::Added);
    }
    account(&mut trial, "first", AccountAct::Taken);
    trial.take(trial.reading("first", weekly_reading(0.89, late)));
    let mut short = weekly_reading(0.91, late).windows()[0].clone();
    short.name = "five_hour".to_string();
    short.lapses = false;
    short.length = Some(18_000_000);
    trial.take(trial.reading("first", Said::Windows(vec![short])));
    set_ceiling(&mut trial, "first", Some(90.0));
    set_window_ceiling(&mut trial, "first", "five_hour", Some(90.0));
    let addition = trial.service.driver().accounts().addition("first");
    trial.take(Message::UsageObserved {
        account: "first".to_string(),
        addition,
        observations: vec![
            (observed, weekly_reading(0.90, late)),
            (observed, weekly_reading(0.90, early)),
        ],
    });
    let driver = trial.service.driver();
    assert_eq!(driver.ceiling_hold("first").expect("the hold").until, late);
    assert_eq!(
        driver
            .account_ceilings("first")
            .find(|(name, _, _)| *name == "seven_day")
            .unwrap()
            .2
            .unwrap()
            .resets,
        early
    );
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    tokio::time::advance(std::time::Duration::from_secs(5)).await;
    assert!(trial.work(work).records.rounds.is_empty());
    assert_eq!(trial.service.driver().accounts().in_use(), Some("first"));
    assert!(trial.service.driver().outage().is_none());
    let expiry = trial.next_message().await.expect("the engine wakes at expiry");
    assert!(matches!(expiry, Message::UsageExpired { at } if at == late));
    trial.take(expiry);
    assert!(!trial.work(work).records.rounds.is_empty());
    assert!(
        trial
            .service
            .driver()
            .account_ceilings("first")
            .all(|(_, _, reading)| reading.is_none())
    );
    assert!(outside.under.lock().unwrap().is_empty());
}

/// An outside whose short request says a tenth of the week used under the account `first`, a fifth under any other
/// account, and does not reach the service under `away`; it keeps the account each check was taken under, and each
/// check waits for a permit of `gate` before it answers, where one is given.
#[derive(Default)]
struct Looks {
    under: Mutex<Vec<Option<String>>>,
    gate: Option<Semaphore>,
    /// What each check that finds the service says besides its usage: why the usage could not be read.
    not_read: Mutex<Option<String>>,
    /// The account each read of the usage by the program's own start was made under, in order.
    reads: Mutex<Vec<String>>,
}

impl Outside for Looks {
    fn check(&self, account: Option<Account>) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        let account = account.map(|account| account.name);
        self.under.lock().unwrap().push(account.clone());
        Box::pin(async move {
            if let Some(gate) = &self.gate {
                gate.acquire().await.expect("the gate is open").forget();
            }
            match account.as_deref() {
                Some("away") | None => Found::Down {
                    failure: Failure::Offline,
                    why: "The network does not reach the agents' service.".to_string(),
                    resets: None,
                }
                .into(),
                Some(name) => {
                    let not_read = self.not_read.lock().unwrap().clone();
                    if name == "later-reset" {
                        let mut weekly = weekly_reading(0.2, Time(START.0 + 40_000)).windows()[0].clone();
                        weekly.utilization = None;
                        let short = Window {
                            name: "five_hour".to_string(),
                            utilization: Some(0.2),
                            resets: Some(Time(START.0 + 10_000)),
                            allowed: true,
                            refused: false,
                            length: Some(18_000_000),
                            lapses: false,
                        };
                        return Heard {
                            found: Found::Well,
                            usage: Some(Said::Windows(vec![weekly.clone(), short.clone()])),
                            observations: Some(vec![
                                (START, Said::Windows(vec![weekly])),
                                (Time(START.0 + 1), Said::Windows(vec![short])),
                            ]),
                            not_read,
                        };
                    }
                    Heard {
                        found: Found::Well,
                        usage: Some(match name {
                            "first" => week(0.1),
                            "earlier-reset" => weekly_reading(0.2, Time(START.0 + 30_000)),
                            "refused" => week(0.2).with_refusal(Some(Time(1_795_399_200_000))),
                            _ => week(0.2),
                        }),
                        observations: None,
                        not_read,
                    }
                }
            }
        })
    }

    fn check_token(&self, _: &str, _: Token) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        Box::pin(async { Found::Well.into() })
    }

    fn read_usage(&self, account: Account) -> Pin<Box<dyn Future<Output = ProgramRead> + Send + '_>> {
        self.reads.lock().unwrap().push(account.name.clone());
        Box::pin(async move {
            match account.name.as_str() {
                "bad" => Some(Err("the app-server gave no answer".to_string())),
                _ => Some(Ok(week(0.3))),
            }
        })
    }
}

/// The owner adds, or takes, the account of this name.
fn account(trial: &mut Trial, name: &str, what: AccountAct) {
    let (reply, mut answer) = oneshot::channel();
    let change = match what {
        AccountAct::Added => AccountChange::Add {
            kind: store::AccountKind::Token,
            program: "claude".to_string(),
            heard: None,
        },
        AccountAct::Removed => AccountChange::Remove,
        AccountAct::Taken => AccountChange::Take,
        AccountAct::OpenedToMoves => AccountChange::OpenToMoves { open: true },
        AccountAct::ClosedToMoves => AccountChange::OpenToMoves { open: false },
    };
    trial.take(Message::Account {
        name: name.to_string(),
        change,
        reply,
    });
    (answer.try_recv())
        .expect("the loop answers at once")
        .expect("it is done");
}

/// The owner opens the accounts: gives the names looked under.
fn look(trial: &mut Trial) -> Vec<String> {
    let (reply, mut answer) = oneshot::channel();
    trial.take(Message::Look { reply });
    (answer.try_recv())
        .expect("the loop answers at once")
        .expect("it is looked")
}

/// Whether whoever listens was told the accounts changed since it last read.
fn told_accounts(changes: &mut broadcast::Receiver<Changed>) -> bool {
    let mut told = false;
    while let Ok(changed) = changes.try_recv() {
        told |= changed.accounts;
    }
    told
}

/// Whether whoever listens was told the accounts changed, and whether the items did, since it last read.
fn told_accounts_and_items(changes: &mut broadcast::Receiver<Changed>) -> (bool, bool) {
    let mut told = (false, false);
    while let Ok(changed) = changes.try_recv() {
        told = (told.0 | changed.accounts, told.1 | changed.items);
    }
    told
}

/// What the loop knows the service last said of the usage of the account of this name.
fn said(trial: &Trial, name: &str) -> Option<Said> {
    let usage = trial.service.driver().usage().of(name)?;
    usage.seen.as_ref().map(|(_, said)| said.clone())
}

// A look is taken under each account not heard of lately, all at once and with none in use, none twice at a time; the
// accounts are said changed as the looks are taken and as each ends; a look that heard the week's window keeps it, and
// one that could not reach the service says why; neither is taken again until five minutes have passed. Milliseconds
// of the paused clock, nothing run: the one test of when the loop spends a look.
#[tokio::test(start_paused = true)]
async fn a_look_is_taken_under_each_account_not_heard_of_lately_and_the_accounts_are_said_changed() {
    let looks = Arc::new(Looks::default());
    let mut trial = Trial::with_outside(trial_script(), looks.clone());
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "away", AccountAct::Added);
    let mut changes = trial.service.handle().changes();
    assert_eq!(
        look(&mut trial),
        ["first", "away"],
        "none is in use, and both are looked under"
    );
    assert!(told_accounts(&mut changes), "looking");
    assert!(trial.service.driver().usage().of("first").is_some_and(|u| u.looking));
    assert_eq!(look(&mut trial), Vec::<String>::new(), "none twice at a time");
    for _ in 0..2 {
        assert!(trial.step().await.is_some(), "a look ends");
    }
    let mut under = looks.under.lock().unwrap().clone();
    under.sort();
    assert_eq!(
        under,
        [Some("away".to_string()), Some("first".to_string())],
        "each under its account"
    );
    assert!(told_accounts(&mut changes), "looked");
    assert_eq!(said(&trial, "first"), Some(week(0.1)));
    let away = trial.service.driver().usage().of("away").expect("away's usage").clone();
    assert_eq!((away.seen, away.looking), (None, false));
    assert_eq!(
        away.failed.as_deref(),
        Some("The network does not reach the agents' service.")
    );
    assert_eq!(look(&mut trial), Vec::<String>::new(), "both were heard of just now");
    tokio::time::advance(Duration::from_millis(LOOK_AFTER_MS + 1)).await;
    assert_eq!(
        look(&mut trial),
        ["first", "away"],
        "five minutes on, both are looked under again"
    );
}

// What a look could not read of an account's usage is kept with the account and cleared by the next look that read it.
// Milliseconds of the paused clock, nothing run: the loop's keeping of the word a check gives besides the usage.
#[tokio::test(start_paused = true)]
async fn what_a_look_could_not_read_is_kept_until_a_look_reads_it() {
    let looks = Arc::new(Looks::default());
    let why = "the app-server gave no answer";
    *looks.not_read.lock().unwrap() = Some(why.to_string());
    let mut trial = Trial::with_outside(trial_script(), looks.clone());
    account(&mut trial, "first", AccountAct::Added);
    assert_eq!(look(&mut trial), ["first"]);
    assert!(trial.step().await.is_some(), "the look ends");
    let kept = trial
        .service
        .driver()
        .usage()
        .of("first")
        .expect("first's usage")
        .clone();
    assert_eq!(kept.not_read.as_deref(), Some(why));
    assert_eq!(kept.failed, None, "the look itself did not fail");
    // Five minutes on, a look that reads the usage clears why.
    *looks.not_read.lock().unwrap() = None;
    tokio::time::advance(Duration::from_millis(LOOK_AFTER_MS + 1)).await;
    assert_eq!(look(&mut trial), ["first"]);
    assert!(trial.step().await.is_some(), "the second look ends");
    assert_eq!(
        trial
            .service
            .driver()
            .usage()
            .of("first")
            .expect("first's usage")
            .not_read,
        None
    );
}

// The usage a call says is kept under the account it was handed out with, whichever is in use as it is told, and the
// accounts are said changed, but not where it says again what it said; one that names an account not added is passed
// over. Each act on an account says the accounts changed. Milliseconds, nothing run: the loop's keeping of the word.
#[tokio::test(start_paused = true)]
async fn the_usage_a_call_says_is_kept_under_the_account_it_was_handed_out_with() {
    let mut trial = Trial::with_outside(trial_script(), Arc::new(Looks::default()));
    let mut changes = trial.service.handle().changes();
    for name in ["first", "second"] {
        account(&mut trial, name, AccountAct::Added);
        assert!(told_accounts(&mut changes), "{name} added");
    }
    account(&mut trial, "first", AccountAct::Taken);
    account(&mut trial, "second", AccountAct::Taken);
    assert!(told_accounts(&mut changes), "taken");
    trial.take(trial.reading("first", week(0.67)));
    assert!(told_accounts(&mut changes));
    assert_eq!(said(&trial, "first"), Some(week(0.67)), "under the call's account");
    assert_eq!(said(&trial, "second"), None, "not under the one in use");
    trial.take(trial.reading("first", week(0.67)));
    assert!(!told_accounts(&mut changes), "the same said again is no news");
    trial.take(trial.reading("gone", week(0.5)));
    assert!(!told_accounts(&mut changes), "no such account");
}

// A reading of an account's usage says the accounts changed and never the items, which every page would read again:
// the items hold nothing of the usage. Milliseconds of the paused clock, nothing run: the one test of what a reading of
// the usage tells.
#[tokio::test(start_paused = true)]
async fn a_reading_of_usage_tells_the_accounts_and_not_the_items() {
    let mut trial = Trial::with_outside(trial_script(), Arc::new(Looks::default()));
    account(&mut trial, "plan", AccountAct::Added);
    let mut changes = trial.service.handle().changes();
    for used in [0.1, 0.5, 0.9] {
        trial.take(trial.reading("plan", week(used)));
        assert_eq!(told_accounts_and_items(&mut changes), (true, false), "{used} used");
    }
}

// A check of the outside taken under one account that comes back after the owner took another is kept under the
// account it was taken under. Milliseconds of the paused clock, nothing run: the one test of the check's word reaching
// the right account across a switch.
#[tokio::test(start_paused = true)]
async fn a_check_that_comes_back_after_another_account_was_taken_is_kept_under_its_own() {
    let looks = Arc::new(Looks {
        gate: Some(Semaphore::new(0)),
        ..Looks::default()
    });
    let mut trial = Trial::with_outside(failing_as("unavailable", None), looks.clone());
    for name in ["first", "second"] {
        account(&mut trial, name, AccountAct::Added);
    }
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial.step().await.unwrap();
    assert!(trial.service.driver().outage().is_some(), "the wait stands");
    // The check under `first` is under way, held at the gate, as the owner takes `second`.
    account(&mut trial, "first", AccountAct::Taken);
    tokio::task::yield_now().await;
    account(&mut trial, "second", AccountAct::Taken);
    assert_eq!(trial.service.driver().accounts().in_use(), Some("second"));
    looks.gate.as_ref().expect("a gate").add_permits(10);
    while said(&trial, "first").is_none() {
        assert!(trial.step().await.is_some(), "the check comes back");
    }
    assert_eq!(
        said(&trial, "first"),
        Some(week(0.1)),
        "kept under the account it was taken under"
    );
    assert_ne!(said(&trial, "second"), Some(week(0.1)));
}

// A round that meets the usage limit under an account changes the limits that stand, and whoever listens is told the
// accounts changed with it. Milliseconds of the paused clock, the scripted rounds: the one test of the limits' notice.
#[tokio::test(start_paused = true)]
async fn a_round_that_meets_the_usage_limit_says_the_accounts_changed() {
    let mut trial = Trial::opened(failing_as("usage_limit", Some(3_600_000)), Some(Pings::default()), None);
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    while trial.owners_call(work).is_none() {
        assert!(trial.step().await.is_some(), "the plan calls the owner");
    }
    trial.let_go_on(work);
    let mut changes = trial.service.handle().changes();
    while !trial.service.driver().limits().contains_key("first") {
        assert!(trial.step().await.is_some(), "the plan's round meets the limit");
    }
    let mut told = Vec::new();
    while let Ok(changed) = changes.try_recv() {
        told.push(changed.accounts);
    }
    assert!(told.contains(&true), "{told:?}");
}

// A check that finds the account at its usage limit well ends that limit for the pages too: the account has no limit
// any more, and whoever listens is told the accounts changed. Milliseconds of the paused clock, the scripted rounds: the
// one test of the loop's wiring from a check's answer to the limits the pages read. Read before the next round of the
// work fails with the limit again, which the script makes every round do.
#[tokio::test(start_paused = true)]
async fn a_check_that_finds_the_account_well_ends_its_limit_for_the_pages() {
    let mut trial = Trial::opened(
        failing_as("usage_limit", Some(3_600_000)),
        Some(Pings::default()),
        Some(Arc::new(Looks::default())),
    );
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    while trial.owners_call(work).is_none() {
        assert!(trial.step().await.is_some(), "the plan calls the owner");
    }
    trial.let_go_on(work);
    while !trial.service.driver().limits().contains_key("first") {
        assert!(trial.step().await.is_some(), "the plan's round meets the limit");
    }
    let mut changes = trial.service.handle().changes();
    while said(&trial, "first").is_none() {
        assert!(trial.step().await.is_some(), "the check comes back");
    }
    assert!(
        !trial.service.driver().limits().contains_key("first"),
        "the check found the account well: its limit stands no more"
    );
    assert!(told_accounts(&mut changes), "the accounts changed");
}

// The look the owner's opening of the accounts takes under an account at its usage limit, that finds it well, ends the
// limit before the reset its record says, as a check of the wait does: the account has no limit, whoever listens is
// told the accounts changed, and the work's round begins at once, which goes on to the work's end. Milliseconds of the
// paused clock, the scripted rounds: the one test of the loop's wiring from a look's answer to the limits the pages
// read and the rounds that were held. Read at the look's own message, before the wait's check, which is an hour away at
// the reset the record says.
#[tokio::test(start_paused = true)]
async fn a_look_the_owner_opens_that_finds_the_account_well_ends_its_limit_and_lets_the_work_go_on() {
    let mut trial = Trial::opened(
        failing_as("usage_limit", Some(3_600_000)),
        Some(Pings::default()),
        Some(Arc::new(Looks::default())),
    );
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    while trial.owners_call(work).is_none() {
        assert!(trial.step().await.is_some(), "the plan calls the owner");
    }
    trial.let_go_on(work);
    while !trial.service.driver().limits().contains_key("first") {
        assert!(trial.step().await.is_some(), "the plan's round meets the limit");
    }
    let rounds = trial.work(work).records.rounds.len();
    let mut changes = trial.service.handle().changes();
    assert_eq!(look(&mut trial), ["first"], "the account is looked under");
    assert!(told_accounts(&mut changes), "looking");
    assert!(trial.step().await.is_some(), "the look comes back");
    assert_eq!(said(&trial, "first"), Some(week(0.1)), "it was the look that came back");
    assert!(
        !trial.service.driver().limits().contains_key("first"),
        "the look found the account well: its limit stands no more"
    );
    assert!(told_accounts(&mut changes), "the accounts changed");
    assert!(
        trial.work(work).records.rounds.len() > rounds,
        "the round the limit held began at once"
    );
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
}

// The loop, asked to read the usage of the account a call was made under (`Message::UsageDue`, which the carrier sends as a
// call of a try or of a fork is told, held by `real::program` in the carrier's tests), reads it by the program's own start,
// once for the account while its usage was heard of less than the spacing ago and none is under way, however many calls
// ask; each account is read on its own, one not added is read for none, a read that found the usage keeps it, one that
// failed says why, and the accounts are said changed; a read after the spacing that finds the same usage is said changed
// too, since the time it was read at is what the pages show. Milliseconds of the paused clock, nothing run: the one test of
// the loop's reading once it is asked.
#[tokio::test(start_paused = true)]
async fn calls_made_under_an_account_make_one_read_of_its_usage_in_the_spacing_and_none_while_one_is_under_way() {
    let looks = Arc::new(Looks::default());
    let mut trial = Trial::with_outside(trial_script(), looks.clone());
    for name in ["plan", "other", "bad"] {
        account(&mut trial, name, AccountAct::Added);
    }
    let mut changes = trial.service.handle().changes();
    let due = |trial: &mut Trial, name: &str| {
        trial.take(Message::UsageDue {
            account: name.to_string(),
        })
    };
    for name in ["plan", "plan", "other", "bad", "gone"] {
        due(&mut trial, name);
    }
    for _ in 0..3 {
        assert!(trial.step().await.is_some(), "a read ends");
    }
    let mut made = looks.reads.lock().unwrap().clone();
    made.sort();
    assert_eq!(
        made,
        ["bad", "other", "plan"],
        "one for each account added, none twice at a time, none for one not added"
    );
    assert!(told_accounts(&mut changes), "the usage is said changed");
    assert_eq!(said(&trial, "plan"), Some(week(0.3)));
    let bad = trial.service.driver().usage().of("bad").expect("bad's usage").clone();
    assert_eq!(
        (bad.seen, bad.not_read.as_deref(), bad.looking),
        (None, Some("the app-server gave no answer"), false)
    );
    // Within the spacing no read is made, whichever read ended last; once it has passed, one is.
    due(&mut trial, "plan");
    due(&mut trial, "bad");
    assert!(trial.step().await.is_none(), "nothing is read within the spacing");
    assert_eq!(looks.reads.lock().unwrap().len(), 3);
    assert!(!told_accounts(&mut changes), "nothing was read, nothing is told");
    tokio::time::advance(Duration::from_millis(LOOK_AFTER_MS + 1)).await;
    due(&mut trial, "plan");
    assert!(trial.step().await.is_some(), "a read ends");
    assert_eq!(looks.reads.lock().unwrap().len(), 4, "one more, after the spacing");
    assert_eq!(
        said(&trial, "plan"),
        Some(week(0.3)),
        "the same usage as the read before"
    );
    assert!(
        told_accounts(&mut changes),
        "the same usage read again is said changed: the pages show the time it was read at"
    );
}

// A usage limit is met by rounds under the account it was added as. Once that account is removed, another added under
// its name has met none. Fails where the limit is carried to it by the name.
#[tokio::test(start_paused = true)]
async fn an_account_added_again_under_a_removed_name_has_no_usage_limit_of_the_removed_one() {
    let mut trial = Trial::opened(failing_as("usage_limit", Some(3_600_000)), Some(Pings::default()), None);
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    while !trial.service.driver().limits().contains_key("first") {
        assert!(trial.step().await.is_some(), "the provider refuses the round");
    }
    account(&mut trial, "second", AccountAct::Added);
    account(&mut trial, "second", AccountAct::Taken);
    account(&mut trial, "first", AccountAct::Removed);
    tokio::time::advance(Duration::from_millis(1)).await;
    account(&mut trial, "first", AccountAct::Added);
    assert_eq!(trial.service.driver().limit_of("first"), None, "added again");
    trial.restart();
    assert_eq!(trial.service.driver().limit_of("first"), None, "read from the records");
}

// A check to move to an account that comes back after that account was removed and another added under its name is no
// check of the one added: it moves nothing, and the one added is checked. The same word, said of the one added, moves,
// so the setup would have moved on the old one. Reference: crates/driver/src/outage.rs (an account added again is
// another account). Fails where the check is taken by the name. Milliseconds of the paused clock, nothing run.
#[tokio::test(start_paused = true)]
async fn a_check_of_a_removed_candidate_that_comes_back_late_moves_nothing_to_the_one_added_again() {
    let mut trial = Trial::open();
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "second", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let addition = trial.service.driver().accounts().addition("first");
    let observed = trial.clock.now().unwrap();
    trial.take(Message::UsageObserved {
        account: "first".to_string(),
        addition,
        observations: vec![(observed, week(0.91))],
    });
    set_ceiling(&mut trial, "first", Some(90.0));
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.set_moving_on(true);
    let wake = trial.service.driver().wake().expect("a candidate check is due");
    assert_eq!(wake.candidate.as_ref().unwrap().account, "second");
    let removed = trial.service.driver().accounts().addition("second");
    account(&mut trial, "second", AccountAct::Removed);
    tokio::time::advance(Duration::from_millis(1)).await;
    account(&mut trial, "second", AccountAct::Added);
    let found = |addition| Message::Tick {
        wake: wake.clone(),
        heard: Some(Found::Well.into()),
        under: Some("second".to_string()),
        addition,
        host_reached: None,
    };
    trial.take(found(removed));
    assert_eq!(trial.service.driver().accounts().in_use(), Some("first"));
    let added = trial.service.driver().accounts().addition("second");
    trial.take(found(added));
    assert_eq!(trial.service.driver().accounts().in_use(), Some("second"));
}

// The work a removed account's usage limit held, the check of the account taken since having found it down and the next
// not yet due, is not left behind once the name is added again: the limit is gone with the removed account, so the loop
// hands out its round, or keeps a wait with a check still to come. Here neither a check is under way nor a round, so
// nothing else would make the engine look at the work. Fails where the wait is lifted as the account is added and the
// work is not looked at. Milliseconds of the paused clock, the scripted rounds.
#[tokio::test(start_paused = true)]
async fn a_work_held_by_a_removed_accounts_limit_goes_on_once_the_name_is_added_again() {
    let looks = Arc::new(Looks::default());
    // The rounds say the account they ran under only where the carriers hold pings.
    let script = failing_as("usage_limit", Some(3_600_000));
    let mut trial = Trial::opened(script, Some(Pings::default()), Some(looks.clone()));
    account(&mut trial, "first", AccountAct::Added);
    account(&mut trial, "first", AccountAct::Taken);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    while !trial.service.driver().limits().contains_key("first") {
        assert!(trial.step().await.is_some(), "the provider refuses the round");
    }
    let rounds = trial.work(work).records.rounds.len();
    // The checks of `away` find the network not reaching the service.
    account(&mut trial, "away", AccountAct::Added);
    account(&mut trial, "away", AccountAct::Taken);
    while trial
        .service
        .driver()
        .outage()
        .is_none_or(|outage| outage.checked.is_none())
    {
        assert!(trial.step().await.is_some(), "the check of `away` answers");
    }
    assert_eq!(trial.work(work).records.rounds.len(), rounds, "held after the check");
    account(&mut trial, "first", AccountAct::Removed);
    tokio::time::advance(Duration::from_millis(1)).await;
    account(&mut trial, "first", AccountAct::Added);
    let added = trial.clock.now().unwrap();
    while trial.work(work).records.rounds.len() == rounds && trial.service.driver().outage().is_none() {
        assert!(
            trial.step().await.is_some(),
            "the work is left with no round and nothing holds it"
        );
    }
    let waited = trial.clock.now().unwrap().0 - added.0;
    assert!(
        waited < 60_000,
        "the round or a wait came only {waited} ms after the account was added"
    );
}
