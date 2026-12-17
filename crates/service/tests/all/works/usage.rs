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
use service::{Account, AccountChange, Act, Changed, Heard, Message, Outside, Scripted, Token};
use store::{AccountAct, Storage};
use tokio::sync::{Semaphore, broadcast, oneshot};
use work::Time;

use crate::works::failing::failing_as;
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

/// An outside whose short request says a tenth of the week used under the account `first`, a fifth under any other
/// account, and does not reach the service under `away`; it keeps the account each check was taken under, and each
/// check waits for a permit of `gate` before it answers, where one is given.
#[derive(Default)]
struct Looks {
    under: Mutex<Vec<Option<String>>>,
    gate: Option<Semaphore>,
    /// What each check that finds the service says besides its usage: why the usage could not be read, and what the
    /// check says of itself in an observation.
    besides: Mutex<Besides>,
    /// The account each read of the usage by the program's own start was made under, in order.
    reads: Mutex<Vec<String>>,
}

/// What a check says besides the usage: why it could not be read, and the title and text of an observation.
type Besides = (Option<String>, Option<(String, String)>);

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
                    let (not_read, observed) = self.besides.lock().unwrap().clone();
                    Heard {
                        found: Found::Well,
                        usage: Some(week(if name == "first" { 0.1 } else { 0.2 })),
                        not_read,
                        observed,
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

// What a look could not read of an account's usage is kept with the account and cleared by the next look that read it, and
// what a check says of itself is added once as an observation of the engine's own project while the owner or an item has
// not taken it in. Milliseconds of the paused clock, nothing run: the loop's keeping of the two words a check gives
// besides the usage.
#[tokio::test(start_paused = true)]
async fn what_a_look_could_not_read_is_kept_and_what_a_check_says_of_itself_is_observed_once() {
    let looks = Arc::new(Looks::default());
    let why = "the app-server gave no answer";
    *looks.besides.lock().unwrap() = (
        Some(why.to_string()),
        Some((
            "The windows do not show the limit".to_string(),
            "The account first.".to_string(),
        )),
    );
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
    let observed = |trial: &Trial| store::Store::open(&trial.path).unwrap().engine_observations().unwrap();
    let said = observed(&trial);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].title.as_deref(), Some("The windows do not show the limit"));
    assert_eq!(said[0].text, "The account first.");
    assert_eq!(
        (said[0].project.as_deref(), said[0].engine_work),
        (Some(Scripted::ENGINE_PROJECT), None)
    );
    // Five minutes on, a look that reads the usage clears why, and one that says the same of itself adds nothing while
    // the first is not taken in.
    *looks.besides.lock().unwrap() = (
        None,
        Some(("The windows do not show the limit".to_string(), "Again.".to_string())),
    );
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
    assert_eq!(observed(&trial).len(), 1, "said once while it is not taken in");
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
    let usage = |account: &str, said: Said| Message::Usage {
        account: account.to_string(),
        said,
    };
    trial.take(usage("first", week(0.67)));
    assert!(told_accounts(&mut changes));
    assert_eq!(said(&trial, "first"), Some(week(0.67)), "under the call's account");
    assert_eq!(said(&trial, "second"), None, "not under the one in use");
    trial.take(usage("first", week(0.67)));
    assert!(!told_accounts(&mut changes), "the same said again is no news");
    trial.take(usage("gone", week(0.5)));
    assert!(!told_accounts(&mut changes), "no such account");
}

// A reading of an account's usage says the items changed only where the account's windows that run out before they
// reset changed with it, which the items hold: not for a reading at a slow pace, whichever it says, but for the first
// that runs the week out, for a later one of the same cycle that moves the time it runs out, and for the one that takes
// it away; the accounts are said changed by each. Milliseconds of the paused clock, nothing run: the one test of when
// the usage tells the items, which every page reads again.
#[tokio::test(start_paused = true)]
async fn a_reading_of_usage_tells_the_items_only_where_the_windows_that_run_out_changed() {
    const DAY: u64 = 24 * 3_600_000;
    let mut trial = Trial::with_outside(trial_script(), Arc::new(Looks::default()));
    account(&mut trial, "plan", AccountAct::Added);
    let mut changes = trial.service.handle().changes();
    // Three days into a week that resets at its seventh day.
    tokio::time::advance(Duration::from_millis(3 * DAY)).await;
    let reading = |used: f64| Message::Usage {
        account: "plan".to_string(),
        said: Said::Windows(vec![Window {
            name: "seven_day".to_string(),
            utilization: Some(used),
            resets: Some(Time(START.0 + 7 * DAY)),
            allowed: true,
            length: Some(7 * DAY),
            lapses: true,
            refused: false,
        }]),
    };
    let mut hear = |trial: &mut Trial, used: f64| {
        trial.take(reading(used));
        told_accounts_and_items(&mut changes)
    };
    assert_eq!(hear(&mut trial, 0.1), (true, false), "a slow pace runs out of nothing");
    assert_eq!(hear(&mut trial, 0.15), (true, false), "another reading at a slow pace");
    assert_eq!(hear(&mut trial, 0.5), (true, true), "a pace that runs the week out");
    assert_eq!(hear(&mut trial, 0.55), (true, true), "it runs out at another time");
    assert_eq!(hear(&mut trial, 0.1), (true, true), "a slow pace again takes it away");
    assert_eq!(hear(&mut trial, 0.12), (true, false), "and none stands to change");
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
    trial.act(work, Act::Resume { why: None }).unwrap();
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
    trial.act(work, Act::Resume { why: None }).unwrap();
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
    trial.act(work, Act::Resume { why: None }).unwrap();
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
    trial.act(work, Act::Resume { why: None }).unwrap();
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
