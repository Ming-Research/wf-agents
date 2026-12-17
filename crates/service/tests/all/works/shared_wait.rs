//! A wait every work shares, as the loop carries it through with its own timer: it checks the outside of the agents'
//! rounds when the driver asks, under the account in use, begins no round while a check finds it down, and lets every
//! work on once one finds it well, whatever else the loop takes meanwhile, and after a restart at any moment of the
//! wait as well.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use decide::run::Failure;
use decide::{Decision, End};
use driver::Found;
use driver::outage::{PROBE, spacing};
use service::{Account, AccountChange, Act, Heard, Message, Outside};
use tokio::sync::oneshot;

use crate::works::Trial;
use crate::works::failing::failing_as;

/// The kinds of cause the loop's tests of the wait are run for: one that holds the rounds under every account, and the
/// usage limit, which is an account's own. The loop reads no kind: it checks when the driver asks, and the driver's own
/// tests hold each kind of cause to the rules of the wait.
const KINDS: [&str; 2] = ["unavailable", "usage_limit"];

/// The trial work with the plan's round after the owner's word failing for this kind of cause, let on, the owner
/// letting the plan's run go on, the failure taken: the wait stands.
async fn waiting(trial: &mut Trial) -> store::WorkNumber {
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial.step().await.unwrap();
    assert!(trial.service.driver().outage().is_some(), "the wait stands");
    work
}

/// The wait of this kind, the process stopped and started again once this long has passed since the failure: the work
/// goes on to its end by the loop's own timer.
async fn restarted_after(failure: &str, resets: Option<u64>, after: Duration) {
    let mut trial = Trial::with(failing_as(failure, resets));
    let work = waiting(&mut trial).await;
    tokio::time::advance(after).await;
    trial.restart_and_lift();
    assert_eq!(
        trial.drive(work).await,
        Decision::Ended(End::Merged),
        "{failure} after {after:?}"
    );
    assert_eq!(trial.service.driver().outage(), None);
}

// A check of the outside is no record, so the driver opened again knows of the wait only what the records say: the
// failure, and no check taken. Its first check is then due half a minute after the failure, as it was before the stop,
// and a restart comes either before that time or after it, when the check is due at once; a restart at any later time
// is the same case as one just after it.
#[tokio::test(start_paused = true)]
async fn a_restart_at_any_time_of_the_wait_checks_the_outside_again_and_goes_on() {
    for failure in KINDS {
        for seconds in [10, 31] {
            restarted_after(failure, None, Duration::from_secs(seconds)).await;
        }
    }
}

#[tokio::test(start_paused = true)]
async fn at_the_usage_limit_a_restart_before_or_after_the_reset_goes_on_at_the_reset() {
    let hour = 3_600_000;
    for seconds in [60, 3599, 3601, 7200] {
        restarted_after("usage_limit", Some(hour), Duration::from_secs(seconds)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn two_works_held_by_the_wait_both_go_on_by_the_loops_timer_whatever_comes_between() {
    for failure in KINDS {
        let mut trial = Trial::with(failing_as(failure, None));
        let held = waiting(&mut trial).await;
        let (_, busy) = trial.add("Greet the owner", &[]);
        trial.act(busy, Act::Resume { why: None }).unwrap();
        // The other work meets the wait as well, and the owner's answers come while the wait's time comes.
        let ended = |trial: &Trial| {
            [held, busy]
                .iter()
                .all(|w| matches!(trial.decision(*w), Decision::Ended(_)))
        };
        while !ended(&trial) {
            for work in [held, busy] {
                if trial.owners_call(work).is_some() {
                    trial.let_go_on(work);
                }
            }
            assert!(trial.step().await.is_some(), "{failure}: nothing more comes");
        }
        assert!(trial.service.driver().outage().is_none());
    }
}

/// An outside a check finds down so many times, the service not serving, and then well; it keeps when each check was
/// taken, by the loop's clock.
struct Downs {
    left: Mutex<u32>,
    taken: Mutex<Vec<tokio::time::Instant>>,
    /// The account each check was taken under, in order.
    under: Mutex<Vec<Option<String>>>,
}

impl Downs {
    fn new(left: u32) -> Arc<Downs> {
        Arc::new(Downs {
            left: Mutex::new(left),
            taken: Mutex::new(Vec::new()),
            under: Mutex::new(Vec::new()),
        })
    }

    fn taken(&self) -> Vec<tokio::time::Instant> {
        self.taken.lock().unwrap().clone()
    }

    fn under(&self) -> Vec<Option<String>> {
        self.under.lock().unwrap().clone()
    }
}

impl Outside for Downs {
    fn check_token(&self, _: &str, _: service::Token) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        Box::pin(async { Found::Well.into() })
    }

    fn check(&self, account: Option<Account>) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        Box::pin(async move {
            self.taken.lock().unwrap().push(tokio::time::Instant::now());
            self.under.lock().unwrap().push(account.map(|account| account.name));
            let mut left = self.left.lock().unwrap();
            if *left == 0 {
                return Found::Well.into();
            }
            *left -= 1;
            Found::Down {
                failure: Failure::Unavailable,
                why: "API Error: 529 Overloaded".to_string(),
                resets: None,
            }
            .into()
        })
    }
}

// The loop's timer checks the outside when the driver asks, each check longer after the one before while it finds it
// down, and begins no round meanwhile; once a check finds it well, the round that met the failure is run again and the
// work goes on to its end. Some six minutes of the paused clock, which passes at once.
#[tokio::test(start_paused = true)]
async fn while_the_checks_find_the_outside_down_no_round_begins_and_once_one_finds_it_well_the_work_goes_on() {
    let downs = Downs::new(3);
    let mut trial = Trial::with_outside(failing_as("unavailable", None), downs.clone());
    let work = waiting(&mut trial).await;
    let failed_at = tokio::time::Instant::now();
    let rounds = trial.work(work).records.rounds.len();
    while downs.taken().len() < 3 {
        assert!(trial.step().await.is_some(), "the loop's timer checks");
        assert_eq!(
            trial.work(work).records.rounds.len(),
            rounds,
            "a round began while the outside was down"
        );
        assert!(!decide::paused(&trial.work(work).records));
    }
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    let taken = downs.taken();
    assert_eq!(taken.len(), 4, "checked once more, and found well");
    let spaced: Vec<u64> = (std::iter::once(failed_at).chain(taken.iter().copied()))
        .collect::<Vec<_>>()
        .windows(2)
        .map(|w| (w[1] - w[0]).as_millis() as u64)
        .collect();
    assert_eq!(spaced, vec![PROBE, spacing(1), spacing(2), spacing(3)]);
    assert_eq!(trial.service.driver().outage(), None);
}

// Taking another account while the wait stands has the loop check the outside at once under the account taken, by its
// own timer, rather than at the spacing the checks under the account before had reached; and the work goes on once a
// check under it finds the outside well.
#[tokio::test(start_paused = true)]
async fn taking_another_account_while_the_wait_stands_checks_the_outside_at_once_under_it() {
    let downs = Downs::new(1);
    let mut trial = Trial::with_outside(failing_as("unavailable", None), downs.clone());
    let work = waiting(&mut trial).await;
    let added = AccountChange::Add {
        kind: store::AccountKind::Token,
        program: "claude".to_string(),
        heard: None,
    };
    for change in [added, AccountChange::Take] {
        let (reply, _answer) = oneshot::channel();
        let account = Message::Account {
            name: "work".to_string(),
            change,
            reply,
        };
        trial.service.take(account).expect("the loop takes it");
    }
    let taken_at = tokio::time::Instant::now();
    assert!(trial.step().await.is_some(), "the loop's timer checks");
    assert_eq!(downs.under(), [Some("work".to_string())]);
    let after = downs.taken()[0].duration_since(taken_at);
    assert!(
        after < Duration::from_millis(PROBE),
        "checked {after:?} after the account was taken"
    );
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    assert!(downs.under().iter().all(|under| under.as_deref() == Some("work")));
}

// A check the loop's timer takes under the account in use while the wait stands is a look at that account: what it
// found is the account's latest, as an owner's look leaves it, so the account's row says why where the check found the
// outside down, and says nothing once a later check finds it well. Fails where only the owner's look sets or clears an
// account's failure. Some seconds of the paused clock, which passes at once.
#[tokio::test(start_paused = true)]
async fn a_check_of_the_wait_under_the_account_in_use_is_a_look_at_it_and_sets_and_clears_its_failure() {
    let downs = Downs::new(1);
    let mut trial = Trial::with_outside(failing_as("unavailable", None), downs.clone());
    let work = waiting(&mut trial).await;
    let added = AccountChange::Add {
        kind: store::AccountKind::Token,
        program: "claude".to_string(),
        heard: None,
    };
    for change in [added, AccountChange::Take] {
        let (reply, _answer) = oneshot::channel();
        let account = Message::Account {
            name: "work".to_string(),
            change,
            reply,
        };
        trial.service.take(account).expect("the loop takes it");
    }
    let failed = |trial: &Trial| {
        trial
            .service
            .driver()
            .usage()
            .of("work")
            .and_then(|usage| usage.failed.clone())
    };
    assert_eq!(failed(&trial), None, "no look yet");
    assert!(trial.step().await.is_some(), "the loop's timer checks");
    assert_eq!(
        failed(&trial).as_deref(),
        Some("API Error: 529 Overloaded"),
        "the check that found the outside down is the account's latest look"
    );
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    assert_eq!(failed(&trial), None, "a later check found it well");
}
