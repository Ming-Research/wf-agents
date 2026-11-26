//! The engine stopped by its store as the owner acts: the refusal says whether what was asked was kept. A save the store
//! does not take because the work differs from the rows it keeps, which leaves the store sound, pauses that work and
//! stops nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use driver::{Asked, Failed, Fault};
use service::{Act, Message, Refusal, Scripted, Service, TokioClock};
use store::{Item, ItemChange, ItemNumber, Storage, Store, WorkHead, WorkNumber};
use tokio::sync::oneshot;
use work::{Time, Work};

use crate::{START, act_on, add_to, new_item, trial_flow};

/// The store of these tests: a store on a file, whose saves fail once a set number of them have been made.
struct Failing {
    store: Store,
    /// How many saves are made before every later one fails; none where none fails.
    saves: Arc<Mutex<Option<usize>>>,
    /// Whether the next save is refused as the store refuses a work that differs from the rows it keeps, saving nothing;
    /// the one after it is made.
    diverge: Arc<AtomicBool>,
    /// Whether every observation the engine adds fails to be written.
    observations: Arc<AtomicBool>,
}

/// What sets how the store of these tests fails.
struct Rigs {
    saves: Arc<Mutex<Option<usize>>>,
    diverge: Arc<AtomicBool>,
    observations: Arc<AtomicBool>,
}

fn divergence() -> store::Fault {
    store::Fault::Diverged {
        table: "moments",
        entry: store::Entry::At(decide::Seq(1)),
        how: store::Divergence::Changed,
    }
}

fn full() -> store::Fault {
    store::Fault::Database("the disk is full".to_string())
}

impl Storage for Failing {
    fn add(
        &mut self,
        item: &store::First,
        flow: &str,
        at: Time,
        first: &Work,
    ) -> Result<(ItemNumber, WorkNumber), store::Fault> {
        self.store.add(item, flow, at, first)
    }

    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
    ) -> Result<(), store::Fault> {
        self.store.change(at, why, changes, works)
    }

    fn items(&self) -> Result<Vec<Item>, store::Fault> {
        self.store.items()
    }

    fn works(&self) -> Result<Vec<WorkHead>, store::Fault> {
        self.store.works()
    }

    fn load(&self, work: WorkNumber) -> Result<Work, store::Fault> {
        self.store.load(work)
    }

    fn everything_paused(&self) -> Result<Option<store::EverythingPaused>, store::Fault> {
        self.store.everything_paused()
    }

    fn pause_everything(&mut self, paused: bool, by: decide::Pauser, at: Time) -> Result<(), store::Fault> {
        self.store.pause_everything(paused, by, at)
    }

    fn everything_pauses(&self) -> Result<Vec<store::PauseOfEverything>, store::Fault> {
        self.store.everything_pauses()
    }

    fn keeping_warm(&self) -> Result<bool, store::Fault> {
        self.store.keeping_warm()
    }

    fn keep_warm(&mut self, warm: bool, at: Time) -> Result<(), store::Fault> {
        self.store.keep_warm(warm, at)
    }

    fn moving_on(&self) -> Result<bool, store::Fault> {
        self.store.moving_on()
    }

    fn set_moving_on(&mut self, moving: bool, at: Time) -> Result<(), store::Fault> {
        self.store.set_moving_on(moving, at)
    }

    fn accounts(&self) -> Result<Vec<store::AccountRecord>, store::Fault> {
        self.store.accounts()
    }

    fn keep_account(&mut self, record: &store::AccountRecord) -> Result<(), store::Fault> {
        self.store.keep_account(record)
    }

    fn stops(&self) -> Result<Vec<store::StopRecord>, store::Fault> {
        self.store.stops()
    }

    fn keep_stop(&mut self, record: &store::StopRecord) -> Result<(), store::Fault> {
        self.store.keep_stop(record)
    }

    fn add_observation(&mut self, new: &store::NewObservation, at: Time) -> Result<u64, store::Fault> {
        if self.observations.load(Ordering::SeqCst) {
            return Err(full());
        }
        self.store.add_observation(new, at)
    }

    fn engine_observations(&self) -> Result<Vec<store::Observation>, store::Fault> {
        self.store.engine_observations()
    }

    fn keep_flow(&mut self, kept: &store::KeptFlow) -> Result<(), store::Fault> {
        self.store.keep_flow(kept)
    }

    fn outlines(&self) -> Result<Vec<store::KeptOutline>, store::Fault> {
        self.store.outlines()
    }

    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), store::Fault> {
        if self.diverge.swap(false, Ordering::SeqCst) {
            return Err(divergence());
        }
        let mut saves = self.saves.lock().expect("the count of saves");
        match saves.as_mut() {
            Some(0) => return Err(full()),
            Some(left) => *left -= 1,
            None => {}
        }
        self.store.save(work, given)
    }
}

/// The loop on a store that fails as the rigs say, which fails nowhere until they say it does, and the rigs.
fn rigged() -> (Service, Rigs, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let rigs = Rigs {
        saves: Arc::new(Mutex::new(None)),
        diverge: Arc::new(AtomicBool::new(false)),
        observations: Arc::new(AtomicBool::new(false)),
    };
    let store = Failing {
        store: Store::open(dir.path().join("store.sqlite")).expect("the store opens"),
        saves: rigs.saves.clone(),
        diverge: rigs.diverge.clone(),
        observations: rigs.observations.clone(),
    };
    let carriers = Scripted::new(crate::trial_script()).carriers();
    let clock = Arc::new(TokioClock::new(START));
    let (service, _inbox) =
        Service::open(Box::new(store), vec![trial_flow()], carriers, clock).expect("the loop opens");
    (service, rigs, dir)
}

/// The loop on a store whose saves fail once `saves` holds a number, and the way to set it.
fn failing() -> (Service, Arc<Mutex<Option<usize>>>, tempfile::TempDir) {
    let (service, rigs, dir) = rigged();
    (service, rigs.saves, dir)
}

fn stopped(kept: bool) -> Refusal {
    Refusal::Failed(Failed::Stopped {
        fault: Fault::Store(full()),
        kept,
    })
}

#[tokio::test(start_paused = true)]
async fn an_act_the_engine_stopped_before_keeping_is_to_be_given_again() {
    let (mut service, saves, _dir) = failing();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    *saves.lock().unwrap() = Some(0);
    let (answer, taken) = act_on(&mut service, work, Act::Resume);
    assert_eq!(answer, Err(stopped(false)));
    assert_eq!(taken, Err(service::Fault::Driver(Fault::Store(full()))));
    assert_eq!(
        stopped(false).to_string(),
        "The engine stopped: the store failed: the database failed: the disk is full. What you asked was not kept: give \
         it again once the engine runs."
    );
}

#[tokio::test(start_paused = true)]
async fn a_change_kept_before_the_engine_stopped_is_not_to_be_given_again() {
    let (mut service, saves, _dir) = failing();
    let (first, _) = add_to(&mut service, new_item("Greet the user", &[]));
    let (second, _) = add_to(&mut service, new_item("Say goodbye", &[]));
    // The change is kept; what the driver writes of what the item that comes to wait now waits for is not.
    *saves.lock().unwrap() = Some(0);
    let (reply, mut answer) = oneshot::channel();
    let changes = vec![(second, Asked::Item(ItemChange::DependsOn(first)))];
    let why = "It greets first.".to_string();
    let taken = service.take(Message::Change { why, changes, reply });
    let answer = answer.try_recv().expect("the loop answers at once");
    assert_eq!(answer, Err(stopped(true)));
    assert_eq!(taken, Err(service::Fault::Driver(Fault::Store(full()))));
    assert_eq!(
        stopped(true).to_string(),
        "The engine stopped: the store failed: the database failed: the disk is full. What you asked was kept: do not \
         give it again."
    );
}

// The loop alone reads the clock, so whoever else needs the time asks the loop for it.
#[tokio::test(start_paused = true)]
async fn the_time_is_asked_of_the_loop_and_is_its_clocks() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let store = Store::open(dir.path().join("store.sqlite")).expect("the store opens");
    let carriers = Scripted::new(crate::trial_script()).carriers();
    let clock = Arc::new(TokioClock::new(START));
    let (mut service, mut inbox) =
        Service::open(Box::new(store), vec![trial_flow()], carriers, clock).expect("the loop opens");
    let handle = service.handle();
    let asked = tokio::spawn(async move { handle.now().await });
    let message = inbox.recv().await.expect("the loop is asked");
    service.take(message).expect("the loop takes it");
    assert_eq!(asked.await.expect("the task ends"), Ok(START));
    tokio::time::advance(std::time::Duration::from_secs(5)).await;
    let handle = service.handle();
    let asked = tokio::spawn(async move { handle.now().await });
    let message = inbox.recv().await.expect("the loop is asked");
    service.take(message).expect("the loop takes it");
    assert_eq!(asked.await.expect("the task ends"), Ok(Time(START.0 + 5_000)));
}

/// Who paused the work, and the reason, where it is paused.
fn pause_of(service: &Service, work: WorkNumber) -> Option<(decide::Pauser, String)> {
    let kept = service.driver().work(work).expect("the work");
    decide::pause(&kept.work.records).map(|pause| (pause.by, pause.why.clone().unwrap_or_default()))
}

// A save the store did not take, because the work as the engine held it differs from the rows the store keeps, saved
// nothing and left the store sound: the owner is told what they asked was not kept, the work is paused as the engine
// pauses it, and the loop and the other works go on. Before, this stopped the engine.
#[tokio::test(start_paused = true)]
async fn a_save_the_store_did_not_take_as_the_work_was_held_pauses_that_work_and_stops_nothing() {
    let (mut service, rigs, _dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    let (_, other) = add_to(&mut service, new_item("Say goodbye", &[]));
    // A work let on is held by no pause: the owner's pause is what the store does not take.
    assert!(act_on(&mut service, work, Act::Resume).0.is_ok());
    rigs.diverge.store(true, Ordering::SeqCst);
    let pause = Act::Pause {
        why: Some("Wait for me.".to_string()),
        waits_for: Vec::new(),
    };
    let (answer, taken) = act_on(&mut service, work, pause);
    let refused = Refusal::Failed(Failed::Unsaved(divergence()));
    assert_eq!(answer, Err(refused.clone()));
    assert_eq!(taken, Ok(()), "the loop goes on");
    assert_eq!(
        refused.to_string(),
        "The store did not take it: the work given to be saved holds something else place 1 in the table moments, and \
         nothing was saved. The work is paused, and what was asked was not kept."
    );
    let (by, why) = pause_of(&service, work).expect("the work is paused");
    assert_eq!(by, decide::Pauser::Engine);
    assert!(
        why.starts_with("The work as the engine held it did not match what the store keeps"),
        "{why}"
    );
    assert!(why.contains("holds something else"), "{why}");
    assert!(!why.contains("Wait for me"), "the owner's pause was not kept: {why}");
    // The other work is let on as before.
    let (answer, taken) = act_on(&mut service, other, Act::Resume);
    assert!(answer.is_ok() && taken.is_ok());
    assert_eq!(pause_of(&service, other), None);
    assert!(service.driver().fault().is_none());
}

// A store that fails otherwise has not shown it is sound, and the engine stops, as it did: the same save, failing as the
// disk does, is not paused for.
#[tokio::test(start_paused = true)]
async fn a_save_the_store_failed_to_make_still_stops_the_engine() {
    let (mut service, rigs, _dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    *rigs.saves.lock().unwrap() = Some(0);
    let (answer, taken) = act_on(&mut service, work, Act::Resume);
    assert_eq!(answer, Err(stopped(false)));
    assert_eq!(taken, Err(service::Fault::Driver(Fault::Store(full()))));
}

// The observation the engine adds for a work that had ended is kept in the store: where the store fails to keep it, the
// engine does not know what it did, and stops.
#[tokio::test(start_paused = true)]
async fn an_observation_of_the_engine_the_store_fails_to_keep_stops_the_engine() {
    let (mut service, rigs, _dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(act_on(&mut service, work, Act::Cancel { why: None }).0.is_ok());
    rigs.observations.store(true, Ordering::SeqCst);
    let late = engine::Event::Done {
        call: decide::CallId(99),
        result: "late".to_string(),
    };
    let taken = service.take(Message::Happened { work, event: late });
    assert_eq!(taken, Err(service::Fault::Driver(Fault::Store(full()))));
}
