//! The engine stopped by its store as the owner acts: the refusal says whether what was asked was kept. A save the store
//! does not take because the work differs from the rows it keeps, which leaves the store sound, pauses that work, or
//! has the engine add an observation where the work had ended, and stops nothing; what a carrier gave of the work that
//! was not kept is given again once the owner lets the work on.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use driver::{Asked, Failed, Fault};
use engine::Event;
use service::{AccountChange, Act, Inbox, Message, Refusal, Scripted, Service, TokioClock};
use store::{AccountKind, Item, ItemChange, ItemNumber, Observations, Storage, Store, WorkHead, WorkNumber};
use tokio::sync::oneshot;
use work::{Time, Took, Work};

use crate::works::{START, act_on, add_to, let_on, new_item, trial_flow};

/// The store of these tests: a store on a file, whose saves fail once a set number of them have been made.
struct Failing {
    store: Store,
    /// How many saves are made before every later one fails; none where none fails.
    saves: Arc<Mutex<Option<usize>>>,
    /// Whether the next save is refused as the store refuses a work that differs from the rows it keeps, saving nothing;
    /// the one after it is made.
    diverge: Arc<AtomicBool>,
    /// The work whose next save is refused so, whatever other works are saved before it; none where none is.
    diverge_of: Arc<Mutex<Option<WorkNumber>>>,
    /// Whether every observation the engine adds fails to be written.
    observations: Arc<AtomicBool>,
    /// Whether every record of what the owner did to an account fails to be kept.
    accounts: Arc<AtomicBool>,
    /// Whether the next scope fails at its commit, after recording any account move it caused.
    commit: Arc<AtomicBool>,
    /// Whether writing a ceiling reading with an account-wide refusal fails.
    ceiling_refusals: Arc<AtomicBool>,
    /// The contents a save of a work that holds one of them is refused for, as the store refuses a work that differs
    /// from the rows it keeps, every time.
    refuse: Arc<Mutex<Vec<String>>>,
    /// Whether a save with a fork end is always refused.
    refuse_fork_ends: Arc<AtomicBool>,
    /// The work that is read from the store without the times of what happened to it, as no store that checks what it
    /// keeps gives it: the engine cannot place its rounds.
    untimed: Arc<Mutex<Option<WorkNumber>>>,
}

/// What sets how the store of these tests fails.
struct Rigs {
    saves: Arc<Mutex<Option<usize>>>,
    diverge: Arc<AtomicBool>,
    diverge_of: Arc<Mutex<Option<WorkNumber>>>,
    observations: Arc<AtomicBool>,
    accounts: Arc<AtomicBool>,
    commit: Arc<AtomicBool>,
    ceiling_refusals: Arc<AtomicBool>,
    refuse: Arc<Mutex<Vec<String>>>,
    refuse_fork_ends: Arc<AtomicBool>,
    untimed: Arc<Mutex<Option<WorkNumber>>>,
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
        dependents: store::Dependents<'_>,
    ) -> Result<(ItemNumber, WorkNumber), store::Fault> {
        self.store.add(item, flow, at, first, dependents)
    }

    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
        by: Option<&work::Actor>,
    ) -> Result<(), store::Fault> {
        self.store.change(at, why, changes, works, by)
    }

    fn items(&self) -> Result<Vec<Item>, store::Fault> {
        self.store.items()
    }

    fn mains(&self) -> Result<store::Mains, store::Fault> {
        self.store.mains()
    }

    fn works(&self) -> Result<Vec<WorkHead>, store::Fault> {
        self.store.works()
    }

    fn part(&self, work: WorkNumber, from: decide::Seq, to: decide::Seq) -> Result<Work, store::Fault> {
        self.store.part(work, from, to)
    }

    fn load(&self, work: WorkNumber) -> Result<Work, store::Fault> {
        let mut loaded = self.store.load(work)?;
        if *self.untimed.lock().unwrap() == Some(work) {
            loaded.moments.clear();
        }
        Ok(loaded)
    }

    fn retired_pauses(&self) -> Result<Vec<store::RetiredPause>, store::Fault> {
        self.store.retired_pauses()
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

    fn moving_on_changes(&self, limit: usize) -> Result<Vec<store::SwitchChange>, store::Fault> {
        self.store.moving_on_changes(limit)
    }

    fn set_moving_on(&mut self, moving: bool, at: Time) -> Result<(), store::Fault> {
        self.store.set_moving_on(moving, at)
    }

    fn architect_answers(&self) -> Result<bool, store::Fault> {
        self.store.architect_answers()
    }

    fn set_architect_answers(&mut self, answering: bool, at: Time) -> Result<(), store::Fault> {
        self.store.set_architect_answers(answering, at)
    }

    fn accounts(&self) -> Result<Vec<store::AccountRecord>, store::Fault> {
        self.store.accounts()
    }

    fn keep_account(&mut self, record: &store::AccountRecord) -> Result<(), store::Fault> {
        if self.accounts.load(Ordering::SeqCst) {
            return Err(full());
        }
        self.store.keep_account(record)
    }

    fn account_ceilings(&self) -> Result<Vec<(store::CeilingAccountId, store::AccountCeiling)>, store::Fault> {
        self.store.account_ceilings()
    }

    fn keep_account_ceiling(
        &mut self,
        ceiling: &store::AccountCeiling,
    ) -> Result<store::CeilingAccountId, store::Fault> {
        self.store.keep_account_ceiling(ceiling)
    }

    fn keep_ceiling_reading(
        &mut self,
        account: store::CeilingAccountId,
        window: &str,
        reading: &store::CeilingReading,
    ) -> Result<(), store::Fault> {
        if self.ceiling_refusals.load(Ordering::SeqCst)
            && reading
                .whole_account
                .as_ref()
                .is_some_and(|whole| whole.state != store::WholeAccountState::Allowed)
        {
            return Err(full());
        }
        self.store.keep_ceiling_reading(account, window, reading)
    }

    fn clear_account_ceiling(&mut self, account: &str, window: &str) -> Result<(), store::Fault> {
        self.store.clear_account_ceiling(account, window)
    }

    fn retained_provider_limits(&self) -> Result<Vec<store::RetainedProviderLimits>, store::Fault> {
        self.store.retained_provider_limits()
    }

    fn keep_retained_provider_limits(
        &mut self,
        account: store::CeilingAccountId,
        refusals: Option<&store::ProviderRefusals>,
    ) -> Result<(), store::Fault> {
        self.store.keep_retained_provider_limits(account, refusals)
    }

    fn keep_account_readings(&mut self, readings: &[store::AccountReading]) -> Result<(), store::Fault> {
        self.store.keep_account_readings(readings)
    }

    fn account_readings(&self, from: work::Time) -> Result<Vec<store::AccountReading>, store::Fault> {
        self.store.account_readings(from)
    }

    fn stops(&self) -> Result<Vec<store::StopRecord>, store::Fault> {
        self.store.stops()
    }

    fn keep_stop(&mut self, record: &store::StopRecord) -> Result<(), store::Fault> {
        self.store.keep_stop(record)
    }

    fn has_work_observation(&self, work: store::WorkNumber, text: &str) -> Result<bool, store::Fault> {
        self.store.has_work_observation(work, text)
    }

    fn add_observation(&mut self, new: &store::NewObservation, at: Time) -> Result<u64, store::Fault> {
        if self.observations.load(Ordering::SeqCst) {
            return Err(full());
        }
        self.store.add_observation(new, at)
    }

    fn open_scope(&mut self) -> Result<(), store::Fault> {
        self.store.open_scope()
    }

    fn commit_scope(&mut self) -> Result<(), store::Fault> {
        if self.commit.swap(false, Ordering::SeqCst) {
            assert!(
                self.store
                    .accounts()?
                    .iter()
                    .any(|record| record.taker == store::AccountTaker::Engine),
                "the engine recorded its move inside the transaction"
            );
            self.store.roll_back_scope()?;
            return Err(full());
        }
        self.store.commit_scope()
    }

    fn roll_back_scope(&mut self) -> Result<(), store::Fault> {
        self.store.roll_back_scope()
    }

    fn change_observations(
        &mut self,
        why: &str,
        changes: &[(u64, store::ObservationChange)],
        at: Time,
    ) -> Result<Result<Vec<bool>, Vec<store::NotMade>>, store::Fault> {
        self.store.change_observations(why, changes, at)
    }

    fn engine_observations(&self) -> Result<Vec<store::Observation>, store::Fault> {
        self.store.engine_observations()
    }

    fn observations_place(&self) -> Result<(u64, u64), store::Fault> {
        self.store.observations_place()
    }

    fn observations(&self, selection: &store::Selection) -> Result<store::Listing, store::Fault> {
        self.store.observations(selection)
    }

    fn talk_texts(&self, item: store::ItemNumber) -> Result<Vec<(u64, String)>, store::Fault> {
        self.store.talk_texts(item)
    }

    fn message_page(
        &self,
        project: &str,
        start: store::MessageCursor,
        filter: &store::MessageFilter,
    ) -> Result<store::MessagePage, store::Fault> {
        self.store.message_page(project, start, filter)
    }

    fn slots_set(&self) -> Result<Vec<store::SlotsRecord>, store::Fault> {
        self.store.slots_set()
    }

    fn keep_slots(&mut self, record: &store::SlotsRecord) -> Result<(), store::Fault> {
        self.store.keep_slots(record)
    }

    fn scope_since_cleared(&self) -> Result<Vec<store::ScopeRecord>, store::Fault> {
        self.store.scope_since_cleared()
    }

    fn keep_scope(&mut self, record: &store::ScopeRecord) -> Result<(), store::Fault> {
        self.store.keep_scope(record)
    }

    fn keep_launch(&mut self, record: &store::LaunchRecord) -> Result<work::LaunchId, store::Fault> {
        self.store.keep_launch(record)
    }

    fn keep_settings_applied(&mut self, record: &store::AppliedRecord) -> Result<u64, store::Fault> {
        self.store.keep_settings_applied(record)
    }

    fn keep_launch_end(&mut self, end: &store::LaunchEnd) -> Result<(), store::Fault> {
        self.store.keep_launch_end(end)
    }

    fn keep_sample(&mut self, sample: &store::Sample) -> Result<(), store::Fault> {
        self.store.keep_sample(sample)
    }

    fn add_unfinished_update_observation(
        &mut self,
        new: &store::NewObservation,
        at: Time,
        update: &store::UnfinishedUpdate,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_unfinished_update_observation(new, at, update)
    }

    fn add_behind_checkout_observation(
        &mut self,
        new: &store::NewObservation,
        at: Time,
        behind: &store::BehindCheckout,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_behind_checkout_observation(new, at, behind)
    }

    fn add_slow_step_observation(
        &mut self,
        new: &store::NewObservation,
        at: Time,
        said: &store::SlowStep,
    ) -> Result<u64, store::Fault> {
        self.store.add_slow_step_observation(new, at, said)
    }

    fn add_loop_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        work: store::WorkNumber,
        line: &str,
        session: u32,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_loop_observation(new, at, work, line, session)
    }

    fn add_load_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        machine: &str,
        kind: &str,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_load_observation(new, at, machine, kind)
    }

    fn add_fast_request_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        key: &store::FastRequestKey,
        kept: &store::FastRequestKept,
    ) -> Result<u64, store::Fault> {
        self.store.add_fast_request_observation(new, at, key, kept)
    }

    fn fast_request_said(&self, key: &store::FastRequestKey) -> Result<Option<store::FastRequestSaid>, store::Fault> {
        self.store.fast_request_said(key)
    }

    fn add_machine_fault_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        key: &store::MachineFaultKey,
        failed_at: u64,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_machine_fault_observation(new, at, key, failed_at)
    }

    fn add_unreadable_runners_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        machine: &str,
        layers: &[store::RunnerLayer],
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_unreadable_runners_observation(new, at, machine, layers)
    }

    fn unhandled_machine_faults(&self) -> Result<Vec<(store::MachineFaultKey, u64)>, store::Fault> {
        self.store.unhandled_machine_faults()
    }

    fn handled_machine_faults(&self) -> Result<Vec<(store::MachineFaultKey, u64)>, store::Fault> {
        self.store.handled_machine_faults()
    }

    fn machine_holds(&self) -> Result<Vec<store::MachineHold>, store::Fault> {
        self.store.machine_holds()
    }

    fn machine_holds_for(
        &self,
        work: store::WorkNumber,
        asking: &str,
    ) -> Result<Vec<store::MachineHold>, store::Fault> {
        self.store.machine_holds_for(work, asking)
    }

    fn keep_machine_hold(&mut self, hold: &store::MachineHold) -> Result<(), store::Fault> {
        self.store.keep_machine_hold(hold)
    }

    fn keep_turn_taken(&mut self, turn: &store::TurnTaken) -> Result<(), store::Fault> {
        self.store.keep_turn_taken(turn)
    }

    fn turns_without_end(&self, work: store::WorkNumber, asking: &str) -> Result<Vec<store::TurnTaken>, store::Fault> {
        self.store.turns_without_end(work, asking)
    }

    fn slow_steps_said(
        &self,
    ) -> Result<std::collections::BTreeMap<store::SlowStep, store::SlowStepSaid>, store::Fault> {
        self.store.slow_steps_said()
    }

    fn nightly_reads(&self) -> Result<Vec<store::NightlyRead>, store::Fault> {
        self.store.nightly_reads()
    }

    fn keep_declaration_reading(
        &mut self,
        read: &store::DeclarationReading,
        launch: work::LaunchId,
        at: work::Time,
        new: Option<&store::NewObservation>,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.keep_declaration_reading(read, launch, at, new)
    }

    fn declaration_readings(&self, project: &str) -> Result<Vec<store::DeclarationRow>, store::Fault> {
        self.store.declaration_readings(project)
    }

    fn keep_nightly(&mut self, read: &store::NightlyRead) -> Result<(), store::Fault> {
        self.store.keep_nightly(read)
    }

    fn keep_main_readings(&mut self, run: &store::MainReadings) -> Result<Vec<work::timed::Reading>, store::Fault> {
        self.store.keep_main_readings(run)
    }

    fn main_readings(&self, commits: usize) -> Result<Vec<store::OfProject>, store::Fault> {
        self.store.main_readings(commits)
    }

    fn keep_nightly_list(&mut self, list: &store::NightlyList) -> Result<bool, store::Fault> {
        self.store.keep_nightly_list(list)
    }

    fn keep_flow(&mut self, kept: &store::KeptFlow) -> Result<(), store::Fault> {
        self.store.keep_flow(kept)
    }

    fn outlines(&self) -> Result<Vec<store::KeptOutline>, store::Fault> {
        self.store.outlines()
    }

    fn flow_file(&self, version: &str, path: &str) -> Result<Option<String>, store::Fault> {
        self.store.flow_file(version, path)
    }

    fn flow_block(&self, version: &str, block: &str) -> Result<Option<String>, store::Fault> {
        self.store.flow_block(version, block)
    }

    fn keep_pull_closing(&mut self, closing: &store::PullClosing) -> Result<(), store::Fault> {
        self.store.keep_pull_closing(closing)
    }

    fn pull_closings(&self) -> Result<Vec<store::PullClosing>, store::Fault> {
        self.store.pull_closings()
    }

    fn keep_batch_outcome(
        &mut self,
        work: WorkNumber,
        call: decide::HaltId,
        outcome: &store::BatchOutcome,
    ) -> Result<(), store::Fault> {
        self.store.keep_batch_outcome(work, call, outcome)
    }

    fn batch_outcomes(
        &self,
        work: WorkNumber,
        calls: &[decide::HaltId],
    ) -> Result<std::collections::BTreeMap<decide::HaltId, store::BatchOutcome>, store::Fault> {
        self.store.batch_outcomes(work, calls)
    }

    fn project_notice(&self, project: &str) -> Result<Option<store::ProjectNotice>, store::Fault> {
        self.store.project_notice(project)
    }

    fn keep_project_notice(
        &mut self,
        by: &work::Actor,
        why: &str,
        at: work::Time,
        notice: &store::ProjectNotice,
    ) -> Result<(), store::Fault> {
        self.store.keep_project_notice(by, why, at, notice)
    }

    fn keep_overseer_request(&mut self, by: &work::Actor, words: &str, at: work::Time) -> Result<(), store::Fault> {
        self.store.keep_overseer_request(by, words, at)
    }

    fn keep_overseer_words(
        &mut self,
        said: (&str, &work::Actor),
        after: u64,
        words: &str,
        at: work::Time,
    ) -> Result<Result<u64, store::PastLatest>, store::Fault> {
        self.store.keep_overseer_words(said, after, words, at)
    }

    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), store::Fault> {
        if self.refuse_fork_ends.load(Ordering::SeqCst) && !given.forked.is_empty() {
            return Err(divergence());
        }
        let refused = self.refuse.lock().expect("the contents refused");
        if given.contents.values().any(|content| {
            refused
                .iter()
                .any(|r| **r == *content.read().expect("the text is held"))
        }) {
            return Err(divergence());
        }
        drop(refused);
        if self.diverge.swap(false, Ordering::SeqCst) {
            return Err(divergence());
        }
        let mut diverge_of = self.diverge_of.lock().expect("the work whose save diverges");
        if *diverge_of == Some(work) {
            *diverge_of = None;
            return Err(divergence());
        }
        drop(diverge_of);
        let mut saves = self.saves.lock().expect("the count of saves");
        match saves.as_mut() {
            Some(0) => return Err(full()),
            Some(left) => *left -= 1,
            None => {}
        }
        self.store.save(work, given)
    }

    fn results_not_kept(&self) -> &std::collections::BTreeSet<String> {
        self.store.results_not_kept()
    }
}

/// The loop on a store that fails as the rigs say, which fails nowhere until they say it does, and the rigs.
fn rigged() -> (Service, Rigs, tempfile::TempDir) {
    let (service, _inbox, rigs, dir) = rigged_with_inbox();
    (service, rigs, dir)
}

/// The loop as [`rigged`] has it, and what the carriers send to it, for a test that takes it as the loop does.
fn rigged_with_inbox() -> (Service, Inbox, Rigs, tempfile::TempDir) {
    rigged_with_rounds(None)
}

fn rigged_with_rounds(rounds: Option<Arc<dyn service::Rounds>>) -> (Service, Inbox, Rigs, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let rigs = Rigs {
        saves: Arc::new(Mutex::new(None)),
        diverge: Arc::new(AtomicBool::new(false)),
        diverge_of: Arc::default(),
        observations: Arc::new(AtomicBool::new(false)),
        accounts: Arc::new(AtomicBool::new(false)),
        commit: Arc::new(AtomicBool::new(false)),
        ceiling_refusals: Arc::new(AtomicBool::new(false)),
        refuse: Arc::default(),
        refuse_fork_ends: Arc::default(),
        untimed: Arc::default(),
    };
    let (service, inbox) = opened_with_rounds(&dir, &rigs, rounds).expect("the loop opens");
    (service, inbox, rigs, dir)
}

/// The loop opened on the file of the directory, through a store that fails as the rigs say.
fn opened_on(dir: &tempfile::TempDir, rigs: &Rigs) -> Result<(Service, Inbox), service::Fault> {
    opened_with_rounds(dir, rigs, None)
}

fn opened_with_rounds(
    dir: &tempfile::TempDir,
    rigs: &Rigs,
    rounds: Option<Arc<dyn service::Rounds>>,
) -> Result<(Service, Inbox), service::Fault> {
    let store = Failing {
        store: Store::open(dir.path().join("store.sqlite")).expect("the store opens"),
        saves: rigs.saves.clone(),
        diverge: rigs.diverge.clone(),
        diverge_of: rigs.diverge_of.clone(),
        observations: rigs.observations.clone(),
        accounts: rigs.accounts.clone(),
        commit: rigs.commit.clone(),
        ceiling_refusals: rigs.ceiling_refusals.clone(),
        refuse: rigs.refuse.clone(),
        refuse_fork_ends: rigs.refuse_fork_ends.clone(),
        untimed: rigs.untimed.clone(),
    };
    let mut carriers = Scripted::new(crate::works::trial_script()).carriers(&crate::works::projects());
    if let Some(rounds) = rounds {
        carriers.agents = rounds;
    }
    let clock = Arc::new(TokioClock::new(START));
    Service::open(
        Box::new(store),
        vec![trial_flow(), repo_flows::home(), repo_flows::deliver()],
        carriers,
        clock,
        driver::Launch::new("test", &["claude"]),
    )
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
    let (answer, taken) = act_on(&mut service, work, Act::Follow { why: None });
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
    let taken = service.take(Message::Change {
        why,
        changes,
        by: service::Actor::Owner,
        reply,
    });
    let answer = answer.try_recv().expect("the loop answers at once");
    assert_eq!(answer, Err(stopped(true)));
    assert_eq!(taken, Err(service::Fault::Driver(Fault::Store(full()))));
    assert_eq!(
        stopped(true).to_string(),
        "The engine stopped: the store failed: the database failed: the disk is full. What you asked was kept: do not \
         give it again."
    );
}

// What a wait says of a machine, as a carrier says it to the loop, reaches the driver: a measurement that takes the turn
// on a machine, gives it back and says its turn ended has the turn kept in the store, with what the host said of it.
// Fails where the loop drops what the waits say of a machine, or does not keep the turn that is said to have ended.
#[tokio::test(start_paused = true)]
async fn what_a_wait_says_of_a_machine_reaches_the_driver_and_the_turn_that_ended_is_kept() {
    let (mut service, _rigs, dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let turn = store::MachineHold {
        work,
        asking: "call/1".to_string(),
        measure: "rebuild".to_string(),
        again: 0,
        slice: None,
        visit: 0,
        machine: "14900k".to_string(),
        asked: Time(1_000),
        began: Some(Time(1_500)),
        ended: Time(6_500),
        cores: Some(1),
        how: store::HoldEnd::Finished,
        unseen: false,
        disturbed: false,
        runner_checks_complete: None,
    };
    let mut say = |seen: driver::load::Seen| {
        service
            .take(Message::Machine {
                work,
                machine: "14900k".to_string(),
                seen,
            })
            .expect("the loop takes it");
    };
    say(driver::load::Seen::Holds(Some("rebuild".to_string())));
    tokio::time::advance(Duration::from_secs(5)).await;
    say(driver::load::Seen::Held(turn.clone()));
    say(driver::load::Seen::Holds(None));
    let kept = Store::open(dir.path().join("store.sqlite"))
        .expect("the store opens")
        .machine_holds()
        .expect("the turns are read");
    assert_eq!(kept, [turn]);
}

// The loop alone reads the clock, so whoever else needs the time asks the loop for it.
#[tokio::test(start_paused = true)]
async fn the_time_is_asked_of_the_loop_and_is_its_clocks() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let store = Store::open(dir.path().join("store.sqlite")).expect("the store opens");
    let carriers = Scripted::new(crate::works::trial_script()).carriers(&crate::works::projects());
    let clock = Arc::new(TokioClock::new(START));
    let (mut service, mut inbox) = Service::open(
        Box::new(store),
        vec![trial_flow(), repo_flows::home(), repo_flows::deliver()],
        carriers,
        clock,
        driver::Launch::new("test", &["claude"]),
    )
    .expect("the loop opens");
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
    // A work let on is held by no pause: the owner's follow, which is saved with the work, is what the store does not
    // take. (A cancel is a change of the item, saved with it.)
    assert!(let_on(&mut service, work).0.is_ok());
    *rigs.diverge_of.lock().unwrap() = Some(work);
    let follow = Act::Follow {
        why: Some("I want to see it.".to_string()),
    };
    let (answer, taken) = act_on(&mut service, work, follow);
    let refused = Refusal::Failed(Failed::Unsaved(divergence()));
    assert_eq!(answer, Err(refused.clone()));
    assert_eq!(taken, Ok(()), "the loop goes on");
    assert_eq!(
        refused.to_string(),
        "The store did not take it: the work given to be saved holds something else place 1 in the table moments, and \
         nothing was saved. What was asked was not kept."
    );
    let (by, why) = pause_of(&service, work).expect("the work is paused");
    assert_eq!(by, decide::Pauser::Engine);
    assert!(
        why.starts_with("The work as the engine held it did not match what the store keeps"),
        "{why}"
    );
    assert!(why.contains("holds something else"), "{why}");
    assert!(
        !why.contains("I want to see it"),
        "the owner's follow was not kept: {why}"
    );
    assert!(!service.driver().work(work).unwrap().work.records.followed());
    // The other work is let on as before.
    let (answer, taken) = let_on(&mut service, other);
    assert!(answer.is_ok() && taken.is_ok());
    assert_eq!(pause_of(&service, other), None);
    assert!(service.driver().fault().is_none());
}

// What a carrier gave of a work, and the store did not take as the work was held, was not kept: the work is paused, and
// the event is given again once the owner lets the work on, so that the round it ended is not left under way for ever.
#[tokio::test(start_paused = true)]
async fn what_a_carrier_gave_that_the_store_did_not_take_is_given_again_once_the_owner_lets_the_work_on() {
    let (mut service, mut inbox, rigs, _dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let returned = |work: WorkNumber, service: &Service| {
        service
            .driver()
            .work(work)
            .expect("the work")
            .work
            .records
            .returned
            .len()
    };
    // The end of the first round is what the store does not take.
    loop {
        let message = tokio::time::timeout(Duration::from_secs(3600), inbox.recv())
            .await
            .expect("something comes")
            .expect("the loop's channel stays open");
        let ends = matches!(
            &message,
            Message::Happened {
                event: Event::Returned { .. },
                ..
            }
        );
        if ends {
            rigs.diverge.store(true, Ordering::SeqCst);
        }
        service.take(message).expect("the loop takes it");
        if ends {
            break;
        }
    }
    let (by, why) = pause_of(&service, work).expect("the work is paused");
    assert_eq!(by, decide::Pauser::Engine);
    assert!(why.contains("did not match what the store keeps"), "{why}");
    assert_eq!(returned(work, &service), 0, "the end of the round was not kept");
    // Let on, the work is given the end of the round again, and keeps it.
    let (answer, taken) = let_on(&mut service, work);
    assert!(answer.is_ok() && taken.is_ok());
    assert_eq!(pause_of(&service, work), None);
    assert_eq!(
        returned(work, &service),
        1,
        "the end of the round is given again, and kept"
    );
    assert!(service.driver().fault().is_none());
}

// A carrier that waits to see its event kept before it goes on, as the host does before it sends a request to merge, is
// answered that it was kept once the work keeps it, and that it was not where the store did not take it: it does not
// send the request then, and the work is not given the request again once it is let on. Fails where the answer is `true`
// for an event the store did not take, or before it is kept, or where the request is kept all the same once the work is let on.
#[tokio::test(start_paused = true)]
async fn a_carrier_waiting_to_see_a_merge_request_kept_is_answered_that_it_was_and_that_it_was_not_where_the_store_did_not_take_it()
 {
    let (mut service, rigs, _dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let asks = |service: &mut Service| {
        let (kept, answer) = oneshot::channel();
        let event = Event::MergeSent {
            pull: 7,
            checked: "0123abc".to_string(),
        };
        service
            .take(Message::HappenedAndKept { work, event, kept })
            .expect("the loop takes it");
        answer
    };
    let sent = |service: &Service| {
        service
            .driver()
            .work(work)
            .expect("the work")
            .work
            .records
            .merge_sent
            .len()
    };
    let mut answer = asks(&mut service);
    assert_eq!(answer.try_recv(), Ok(true), "the work kept it");
    assert_eq!(sent(&service), 1);
    // The next save is what the store does not take: the request is not kept, and the carrier is told so.
    rigs.diverge.store(true, Ordering::SeqCst);
    let mut answer = asks(&mut service);
    assert_eq!(answer.try_recv(), Ok(false), "the store did not take it");
    assert_eq!(sent(&service), 1, "no second request is kept");
    let (by, _) = pause_of(&service, work).expect("the work is paused, as for any event the store did not take");
    assert_eq!(by, decide::Pauser::Engine);
    assert!(service.driver().fault().is_none());
    // Let on, the work is not given the request again: the carrier was told it was not kept, and sent nothing.
    let (answer, taken) = let_on(&mut service, work);
    assert!(answer.is_ok() && taken.is_ok());
    assert_eq!(
        sent(&service),
        1,
        "a request that was never sent is not kept once the work is let on"
    );
}

#[tokio::test(start_paused = true)]
async fn only_a_new_workflow_cancellation_intent_the_store_kept_gets_a_positive_reply() {
    let (mut service, mut inbox, rigs, dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let call = loop {
        let kept = service.driver().work(work).expect("the work").work;
        let awaiting = kept
            .halts
            .in_order()
            .find(|(call, _)| !kept.results.contains_key(*call));
        match awaiting {
            Some((call, work::Halt::Asked(work::Ask::Tool { .. }))) => break *call,
            Some((call, work::Halt::AtLimit(_))) => {
                let halt = *call;
                let (answer, taken) = act_on(&mut service, work, Act::GoOn { halt });
                assert!(answer.is_ok() && taken.is_ok());
            }
            _ => {}
        }
        let message = tokio::time::timeout(Duration::from_secs(3600), inbox.recv())
            .await
            .expect("something comes")
            .expect("the loop's channel stays open");
        service.take(message).expect("the loop takes it");
    };
    let asks = |service: &mut Service, run| {
        let (kept, mut answer) = oneshot::channel();
        let event = Event::WorkflowCancel {
            key: work::WorkflowCancelKey {
                call,
                repository: "github.example/one/project".to_string(),
                run,
            },
            state: work::WorkflowCancelState::Intent {
                time: START,
                limit_ms: 10_000,
                queued: None,
            },
        };
        service
            .take(Message::HappenedAndKept { work, event, kept })
            .expect("the loop takes it");
        answer.try_recv().expect("the loop answers at once")
    };
    let store = Store::open(dir.path().join("store.sqlite")).expect("the store reopens");
    let sent = asks(&mut service, 71);
    assert_eq!(store.load(work).unwrap().workflow_cancellations.len(), 1);
    assert!(
        sent,
        "the carrier must get permission to send the cancellation it just saved"
    );
    assert!(
        !asks(&mut service, 71),
        "the duplicate does not give permission to send again"
    );
    rigs.diverge.store(true, Ordering::SeqCst);
    assert!(!asks(&mut service, 72), "the store refused the new intent");
    assert_eq!(pause_of(&service, work).map(|(by, _)| by), Some(decide::Pauser::Engine));
    assert_eq!(store.load(work).unwrap().workflow_cancellations.len(), 1);
}

// The head a round of a line of tests began on is waited for as a merge request is: the carrier is answered that it was
// kept once the work keeps it, and that it was not where the work refuses it, a round that is none under way, which
// pauses the work, saying why. Fails where the answer is `true` for a head the work refused, or the head is kept for no
// round, or where `kept_count` counts the work's merge requests for it.
#[tokio::test(start_paused = true)]
async fn a_carrier_waiting_to_see_the_head_a_round_began_on_kept_is_answered_that_it_was_and_that_it_was_not_where_the_work_refused_it()
 {
    let (mut service, _rigs, _dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let (run, round) = {
        let kept = service.driver().work(work).expect("the work");
        let last = kept.work.records.rounds.last().expect("a round began");
        let number = kept.work.records.rounds.iter().filter(|r| r.run == last.run).count();
        (last.run, number)
    };
    let asks = |service: &mut Service, round: usize| {
        let (kept, answer) = oneshot::channel();
        let head = Some("0123abc".to_string());
        let event = Event::BeganOn { run, round, head };
        service
            .take(Message::HappenedAndKept { work, event, kept })
            .expect("the loop takes it");
        answer
    };
    let heads = |service: &Service| service.driver().work(work).expect("the work").work.began_on.len();
    let mut answer = asks(&mut service, round);
    assert_eq!(answer.try_recv(), Ok(true), "the work kept it");
    assert_eq!(heads(&service), 1);
    let mut answer = asks(&mut service, round + 5);
    assert_eq!(
        answer.try_recv(),
        Ok(false),
        "the work refused it: no such round is under way"
    );
    assert_eq!(heads(&service), 1, "kept for no round");
    let (by, _) = pause_of(&service, work).expect("the work is paused, as for any event it refuses");
    assert_eq!(by, decide::Pauser::Engine);
}

// What the store did not take is given again in the order it came: where the first is not taken again, what came after
// it waits behind it, and is not kept before it. Fails where an event is given again while one that came before it is
// held, which keeps the later one first.
#[tokio::test(start_paused = true)]
async fn what_the_store_did_not_take_is_given_again_in_the_order_it_came_and_none_before_one_that_came_earlier() {
    let (mut service, rigs, _dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let says = |content: &str| Message::Happened {
        work,
        event: Event::Wrote {
            block: "opinions".into(),
            by: decide::Outsider::Person,
            content: content.to_string(),
            matters: true,
            value: None,
        },
    };
    // What the block says, in the order it was written.
    let opinions = |service: &Service| -> Vec<String> {
        let kept = service.driver().work(work).expect("the work");
        (kept.work.contents.iter())
            .filter(|((block, _), _)| block.to_string() == "opinions")
            .map(|(_, content)| content.read().expect("the text is held").to_string())
            .collect()
    };
    let refuse = |contents: &[&str]| {
        *rigs.refuse.lock().expect("the contents") = contents.iter().map(|c| c.to_string()).collect()
    };
    // The store takes neither of two things said in turn, and the work is paused for the first.
    refuse(&["one", "two"]);
    service.take(says("one")).expect("the loop takes it");
    service.take(says("two")).expect("the loop takes it");
    assert_eq!(pause_of(&service, work).map(|(by, _)| by), Some(decide::Pauser::Engine));
    assert_eq!(opinions(&service), Vec::<String>::new());
    // Let on, the first is given again and the store still does not take it: the second is not given before it.
    refuse(&["one"]);
    let (answer, taken) = let_on(&mut service, work);
    assert!(answer.is_ok() && taken.is_ok());
    assert_eq!(pause_of(&service, work).map(|(by, _)| by), Some(decide::Pauser::Engine));
    assert_eq!(
        opinions(&service),
        Vec::<String>::new(),
        "the second was kept before the first"
    );
    // Let on again, both are kept, the first first.
    refuse(&[]);
    let (answer, taken) = let_on(&mut service, work);
    assert!(answer.is_ok() && taken.is_ok());
    assert_eq!(pause_of(&service, work), None);
    assert_eq!(opinions(&service), ["one".to_string(), "two".to_string()]);
}

// A work that had ended has no pause to say that the store did not take what a carrier gave of it: the engine adds an
// observation of its own project, which says which work and why, and goes on.
#[tokio::test(start_paused = true)]
async fn what_the_store_did_not_take_of_a_work_that_had_ended_is_an_observation_of_the_engine() {
    let (mut service, mut inbox, rigs, dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    assert!(act_on(&mut service, work, Act::Cancel { why: None }).0.is_ok());
    // What the work held is let go once it ended: that is what the store does not take.
    loop {
        let message = tokio::time::timeout(Duration::from_secs(3600), inbox.recv())
            .await
            .expect("something comes")
            .expect("the loop's channel stays open");
        let lets_go = matches!(
            &message,
            Message::Happened {
                event: Event::Released,
                ..
            }
        );
        if lets_go {
            rigs.diverge.store(true, Ordering::SeqCst);
        }
        service.take(message).expect("the loop takes it");
        if lets_go {
            break;
        }
    }
    assert!(service.driver().fault().is_none());
    let kept = Observations::open(dir.path().join("store.sqlite"))
        .expect("the observations open")
        .all()
        .expect("the observations are read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].engine_work, Some(work));
    assert_eq!(
        kept[0].title.as_deref(),
        Some("A save the store did not take for a work that had ended")
    );
    assert!(kept[0].text.contains("holds something else"), "{}", kept[0].text);
}

// A work whose records the engine cannot hold as it starts (here, a round the records give no time) does not stop the
// engine from starting: the loop opens, and the engine adds an observation of its own project that says which work and
// why.
#[tokio::test(start_paused = true)]
async fn a_work_whose_records_the_engine_cannot_read_as_it_starts_is_an_observation_of_the_engine_and_the_loop_opens() {
    let (mut service, rigs, dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    drop(service);
    *rigs.untimed.lock().unwrap() = Some(work);
    let (service, _inbox) =
        opened_on(&dir, &rigs).expect("the loop opens, though the records of one work cannot be read");
    assert!(service.driver().fault().is_none());
    let kept = Observations::open(dir.path().join("store.sqlite"))
        .expect("the observations open")
        .all()
        .expect("the observations are read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].engine_work, Some(work));
    assert_eq!(kept[0].title.as_deref(), Some("A work the engine could not hold"));
    assert!(
        kept[0].text.contains("lack the time of one of its rounds"),
        "{}",
        kept[0].text
    );
}

// A store that fails otherwise has not shown it is sound, and the engine stops, as it did: the same save, failing as the
// disk does, is not paused for.
#[tokio::test(start_paused = true)]
async fn a_save_the_store_failed_to_make_still_stops_the_engine() {
    let (mut service, rigs, _dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    *rigs.saves.lock().unwrap() = Some(0);
    let follow = Act::Follow {
        why: Some("I want to see it.".to_string()),
    };
    let (answer, taken) = act_on(&mut service, work, follow);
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
        halt: decide::HaltId(99),
        result: "late".to_string(),
    };
    let taken = service.take(Message::Happened { work, event: late });
    assert_eq!(taken, Err(service::Fault::Driver(Fault::Store(full()))));
}

// The opening of the loop fails after the driver has opened (here the observation of a work the engine cannot hold is
// not kept): the launch the driver kept ends as a fault, and is not left as one that ended without saying how. Fails
// where such a failure leaves the launch with no end.
#[tokio::test(start_paused = true)]
async fn an_opening_of_the_loop_that_fails_after_the_driver_opened_ends_its_launch_as_a_fault() {
    let (mut service, rigs, dir) = rigged();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    drop(service);
    *rigs.untimed.lock().unwrap() = Some(work);
    rigs.observations.store(true, Ordering::SeqCst);
    let opened = opened_on(&dir, &rigs);
    assert_eq!(opened.err(), Some(service::Fault::Driver(Fault::Store(full()))));
    let ends = launch_ends(&dir);
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert_eq!((ends[0].0, ends[0].1.as_str()), (2, "Fault"), "{ends:?}");
    assert!(ends[0].2.contains("the disk is full"), "{ends:?}");
}

/// How each launch of the store in the directory that ended was kept as ended, in order: the launch, how, why.
fn launch_ends(dir: &tempfile::TempDir) -> Vec<(i64, String, String)> {
    let db = rusqlite::Connection::open(dir.path().join("store.sqlite")).expect("the database opens");
    let mut query = db
        .prepare("SELECT launch, how, why FROM launch_ends ORDER BY launch")
        .expect("the query is made");
    query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

// The loop stops on a store that fails under it and keeps that its launch ended as a fault, with the fault in its words;
// the loop itself gives the fault. Fails where the loop returns its fault and leaves the launch with no end, which reads
// as one that ended without saying how.
#[tokio::test(start_paused = true)]
async fn a_loop_that_stops_on_a_store_that_fails_under_it_ends_its_launch_as_a_fault() {
    let (mut service, inbox, rigs, dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    let handle = service.handle();
    let ran = tokio::spawn(service.run(inbox));
    *rigs.saves.lock().unwrap() = Some(0);
    assert_eq!(
        handle.act(work, Act::Follow { why: None }, service::Actor::Owner).await,
        Err(stopped(false))
    );
    let ended = ran.await.expect("the loop ends");
    assert_eq!(ended, Err(service::Fault::Driver(Fault::Store(full()))));
    let ends = launch_ends(&dir);
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert_eq!((ends[0].0, ends[0].1.as_str()), (1, "Fault"), "{ends:?}");
    assert!(ends[0].2.contains("the disk is full"), "{ends:?}");
}

// The loop starts by recording what the forks the engine ended on took, and a store that fails there stops it before it
// takes anything: the launch ends as a fault, with the fault in its words, as it does for a store that fails in what the
// loop takes. Fails where the failure of that recovery returns the fault and leaves the launch with no end.
#[tokio::test(start_paused = true)]
async fn a_loop_whose_recovery_of_the_forks_the_engine_ended_on_fails_on_the_store_ends_its_launch_as_a_fault() {
    let (mut service, mut inbox, rigs, dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    // A round of the work runs, and a fork of it begins that the engine ends on.
    let run = loop {
        let kept = service.driver().work(work).expect("the work");
        if let Some(round) = kept.work.records.rounds.first() {
            break round.run;
        }
        let message = tokio::time::timeout(Duration::from_secs(3600), inbox.recv())
            .await
            .expect("something comes")
            .expect("the loop's channel stays open");
        service.take(message).expect("the loop takes it");
    };
    let (reply, mut answer) = oneshot::channel();
    let begins = Message::ForkBegins {
        payer: None,
        reading: None,
        work,
        run,
        round: 1,
        n: 1,
        reply,
    };
    service.take(begins).expect("the loop takes it");
    assert!(answer.try_recv().expect("the loop answered at once").is_ok());
    drop(service);
    let (service, inbox) = opened_on(&dir, &rigs).expect("the loop opens");
    *rigs.saves.lock().unwrap() = Some(0);
    let ended = service.run(inbox).await;
    assert_eq!(ended, Err(service::Fault::Driver(Fault::Store(full()))));
    let ends = launch_ends(&dir);
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert_eq!((ends[0].0, ends[0].1.as_str()), (2, "Fault"), "{ends:?}");
    assert!(ends[0].2.contains("the disk is full"), "{ends:?}");
}

// A save refused once leaves both starts available for the next launch. In particular, the second charge must
// not be saved ahead of the first, since the next launch pairs an end with the earliest outstanding start.
#[tokio::test(start_paused = true)]
async fn a_refused_recovery_save_stops_before_recording_the_next_fork() {
    let (mut service, mut inbox, rigs, dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let run = loop {
        let kept = service.driver().work(work).expect("the work");
        if let Some(round) = kept.work.records.rounds.first() {
            break round.run;
        }
        let message = tokio::time::timeout(Duration::from_secs(3600), inbox.recv())
            .await
            .expect("something comes")
            .expect("the loop's channel stays open");
        service.take(message).expect("the loop takes it");
    };
    for n in [1, 3] {
        let (reply, mut answer) = oneshot::channel();
        service
            .take(Message::ForkBegins {
                payer: None,
                reading: None,
                work,
                run,
                round: 1,
                n,
                reply,
            })
            .expect("the loop takes it");
        assert!(answer.try_recv().expect("the loop answered at once").is_ok());
    }
    drop(service);

    let (service, inbox) = opened_on(&dir, &rigs).expect("the loop opens");
    rigs.diverge.store(true, Ordering::SeqCst);
    let handle = service.handle();
    // Put an ordinary stop behind recovery in case recovery incorrectly lets the loop run.
    let (ended, _) = tokio::join!(service.run(inbox), handle.stop(true, store::OnRestart::Held));
    let load = || {
        Store::open(dir.path().join("store.sqlite"))
            .expect("the store")
            .load(work)
            .expect("the work")
    };
    let kept = load();
    assert_eq!(kept.forked.len(), 0, "a later charge was saved past the refused save");
    let open: Vec<_> = work::unended_forks(&kept).iter().map(|start| start.n).collect();
    assert_eq!(open, [1, 3]);
    let fault = service::Fault::Answer {
        work,
        failed: Failed::Unsaved(divergence()),
    };
    assert_eq!(ended, Err(fault.clone()));
    assert_eq!(launch_ends(&dir), [(2, "Fault".to_string(), fault.to_string())]);

    let (mut service, _inbox) = opened_on(&dir, &rigs).expect("the next launch opens");
    service.recover_forks().await.expect("both forks are recovered");
    let kept = load();
    assert_eq!(kept.forked.len(), 2);
    assert!(work::unended_forks(&kept).is_empty());
}

// A record of an account the store cannot keep stops the engine as any record it cannot keep does: the owner's act is
// refused saying it was not kept, no account stands that was not recorded, and the engine stays stopped for the next act
// though the store would keep it. Fails where an account is listed that the store lacks, or the engine goes on.
#[tokio::test(start_paused = true)]
async fn an_account_the_store_could_not_record_stops_the_engine_and_is_not_listed() {
    let (mut service, _inbox, rigs, _dir) = rigged_with_inbox();
    rigs.accounts.store(true, Ordering::SeqCst);
    let account = |name: &str| {
        let (reply, answer) = oneshot::channel();
        let message = Message::Account {
            name: name.to_string(),
            change: AccountChange::Add {
                kind: AccountKind::Token,
                program: "claude".to_string(),
                heard: None,
            },
            reply,
        };
        (message, answer)
    };
    let (message, mut answer) = account("work");
    assert_eq!(service.take(message), Err(service::Fault::Driver(Fault::Store(full()))));
    assert_eq!(answer.try_recv().expect("answered"), Err(stopped(false)));
    assert!(!service.driver().accounts().is_held("work"), "listed, not recorded");
    rigs.accounts.store(false, Ordering::SeqCst);
    let (message, mut answer) = account("home");
    assert!(service.take(message).is_err(), "the engine goes on");
    assert_eq!(answer.try_recv().expect("answered"), Err(stopped(false)));
    assert!(!service.driver().accounts().is_held("home"));
}

fn account_change(
    service: &mut Service,
    name: &str,
    change: AccountChange,
) -> (Result<(), Refusal>, Result<(), service::Fault>) {
    let (reply, mut answer) = oneshot::channel();
    let taken = service.take(Message::Account {
        name: name.to_string(),
        change,
        reply,
    });
    (answer.try_recv().expect("the account act was answered"), taken)
}

fn ceiling(percent: f64) -> AccountChange {
    AccountChange::UsageCeiling {
        window: "seven_day".to_string(),
        percent: Some(percent),
    }
}

fn measured(share: f64) -> driver::Said {
    driver::Said::Windows(vec![driver::Window {
        name: "seven_day".to_string(),
        utilization: Some(share),
        resets: Some(Time(START.0 + 86_400_000)),
        allowed: true,
        length: Some(604_800_000),
        lapses: true,
        refused: false,
    }])
}

// The first account holds work, the second was checked and can run, and the third still awaits a check.
fn during_a_ceiling_move() -> (Service, Rigs, tempfile::TempDir, WorkNumber) {
    struct NoRounds;

    impl service::Rounds for NoRounds {
        fn give(&self, round: service::Round, _: service::RoundReply) {
            panic!(
                "work {} was given a round before the account move committed",
                round.work.0
            );
        }

        fn stop(&self, round: service::Round, _: service::RoundReply) {
            panic!("work {} was given no round to stop", round.work.0);
        }
    }

    let (mut service, _inbox, rigs, dir) = rigged_with_rounds(Some(Arc::new(NoRounds)));
    for (name, share) in [("first", 0.91), ("second", 0.1), ("third", 0.8)] {
        assert_eq!(
            account_change(
                &mut service,
                name,
                AccountChange::Add {
                    kind: AccountKind::Token,
                    program: "claude".to_string(),
                    heard: None,
                }
            ),
            (Ok(()), Ok(()))
        );
        let addition = service.driver().accounts().addition(name);
        service
            .take(Message::UsageObserved {
                account: name.to_string(),
                addition,
                observations: vec![(START, measured(share))],
            })
            .unwrap();
    }
    assert_eq!(
        account_change(&mut service, "first", AccountChange::Take),
        (Ok(()), Ok(()))
    );
    assert_eq!(account_change(&mut service, "first", ceiling(90.0)), (Ok(()), Ok(())));
    assert_eq!(account_change(&mut service, "third", ceiling(95.0)), (Ok(()), Ok(())));
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert_eq!(let_on(&mut service, work).1, Ok(()));
    let (reply, mut answer) = oneshot::channel();
    service.take(Message::SetMovingOn { moving: true, reply }).unwrap();
    assert_eq!(answer.try_recv().unwrap(), Ok(()));
    let wake = service.driver().wake().expect("a candidate is due");
    assert_eq!(wake.candidate.as_ref().unwrap().account, "second");
    let addition = service.driver().accounts().addition("second");
    service
        .take(Message::Tick {
            wake,
            heard: Some(driver::Found::Well.into()),
            under: Some("second".to_string()),
            addition,
            host_reached: None,
        })
        .unwrap();
    assert_eq!(
        service.driver().accounts().in_use(),
        Some("first"),
        "the third account is still open to a check"
    );
    (service, rigs, dir, work)
}

#[tokio::test(start_paused = true)]
async fn a_ceiling_edit_with_a_failed_commit_keeps_the_previous_reading_and_publishes_no_move() {
    let (mut service, rigs, dir, work) = during_a_ceiling_move();
    let mut changes = service.handle().changes();
    rigs.commit.store(true, Ordering::SeqCst);
    assert_eq!(
        account_change(&mut service, "third", ceiling(80.0)),
        (Err(stopped(false)), Err(service::Fault::Driver(Fault::Store(full()))))
    );
    while let Ok(changed) = changes.try_recv() {
        assert!(!changed.accounts, "the tentative account move was announced");
    }
    assert_eq!(service.driver().accounts().in_use(), Some("first"));
    assert!(
        service
            .driver()
            .moves_since(START)
            .all(|moved| moved.by == store::AccountTaker::Owner)
    );
    drop(service);
    let (service, _) = opened_on(&dir, &rigs).expect("the loop reopens");
    let driver = service.driver();
    let (_, percent, reading) = driver.account_ceilings("third").next().unwrap();
    assert_eq!((percent, reading.unwrap().used), (95.0, 0.8));
    assert_eq!(driver.accounts().in_use(), Some("first"));
    assert!(
        driver
            .moves_since(START)
            .all(|moved| moved.by == store::AccountTaker::Owner)
    );
    assert!(driver.work(work).unwrap().work.records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_candidate_read_rolls_back_when_its_resulting_move_fails_to_save() {
    let (mut service, rigs, dir, work) = during_a_ceiling_move();
    let wake = service.driver().wake().unwrap();
    assert_eq!(wake.candidate.as_ref().unwrap().account, "third");
    let addition = service.driver().accounts().addition("third");
    rigs.accounts.store(true, Ordering::SeqCst);
    let done = service.take(Message::Tick {
        wake,
        heard: Some(service::Heard {
            usage: Some(measured(0.99)),
            ..driver::Found::Well.into()
        }),
        under: Some("third".to_string()),
        addition,
        host_reached: None,
    });
    assert_eq!(done, Err(service::Fault::Driver(Fault::Store(full()))));
    drop(service);
    let (service, _) = opened_on(&dir, &rigs).expect("the loop reopens");
    let driver = service.driver();
    let (_, percent, reading) = driver.account_ceilings("third").next().unwrap();
    assert_eq!((percent, reading.unwrap().used), (95.0, 0.8));
    assert_eq!(driver.accounts().in_use(), Some("first"));
    assert!(driver.work(work).unwrap().work.records.rounds.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_settings_check_rolls_back_its_reading_when_the_refusal_fails_to_save() {
    let (mut service, rigs, dir) = rigged();
    let account = "first".to_string();
    assert_eq!(
        account_change(
            &mut service,
            &account,
            AccountChange::Add {
                kind: AccountKind::Token,
                program: "claude".to_string(),
                heard: None,
            }
        ),
        (Ok(()), Ok(()))
    );
    assert_eq!(
        account_change(&mut service, &account, AccountChange::Take),
        (Ok(()), Ok(()))
    );
    let addition = service.driver().accounts().addition(&account);
    service
        .take(Message::UsageObserved {
            account: account.clone(),
            addition,
            observations: vec![(START, measured(0.97))],
        })
        .unwrap();
    assert_eq!(account_change(&mut service, &account, ceiling(95.0)), (Ok(()), Ok(())));
    let (_, work) = add_to(&mut service, new_item("Wait under the ceiling", &[]));
    assert_eq!(let_on(&mut service, work).1, Ok(()));
    assert!(service.driver().work(work).unwrap().work.records.rounds.is_empty());

    let addition = service.driver().accounts().addition(&account);
    let low = measured(0.89);
    rigs.ceiling_refusals.store(true, Ordering::SeqCst);
    let done = service.take(Message::Looked {
        account: account.clone(),
        addition,
        began: START,
        heard: service::Heard {
            found: driver::Found::Down {
                failure: decide::run::Failure::UsageLimit,
                why: "The short request was refused.".to_string(),
                resets: None,
            },
            usage: Some(low.clone().with_refusal(None)),
            observations: Some(vec![(START, low), (START, driver::Said::Limit { resets: None })]),
            not_read: None,
        },
    });
    assert_eq!(done, Err(service::Fault::Driver(Fault::Store(full()))));
    drop(service);
    let (service, _) = opened_on(&dir, &rigs).expect("the loop reopens");
    let driver = service.driver();
    let (_, percent, reading) = driver.account_ceilings(&account).next().unwrap();
    assert_eq!((percent, reading.unwrap().used), (95.0, 0.97));
    assert!(driver.gate().holds_agents());
    assert!(driver.work(work).unwrap().work.records.rounds.is_empty());
}

// A beginning of a fork that the store did not keep is answered as none, and is not among what the store did not keep
// that is given again once the owner lets the work on: no fork began, and the one asked after it takes the same number.
// Fails where it is given again, which keeps a beginning of a fork that never ran beside the next fork's own, so that
// one of the two is left unended and its cost is recorded again as the engine starts.
#[tokio::test(start_paused = true)]
async fn a_beginning_the_store_did_not_keep_is_not_given_again_and_the_next_fork_at_its_number_is_alone() {
    let (mut service, mut inbox, rigs, _dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    // A round of the work that began, which a fork is asked of.
    let run = loop {
        if let Some(began) = service
            .driver()
            .work(work)
            .expect("the work")
            .work
            .records
            .rounds
            .first()
        {
            break began.run;
        }
        let message = tokio::time::timeout(Duration::from_secs(3600), inbox.recv())
            .await
            .expect("something comes")
            .expect("the loop's channel stays open");
        service.take(message).expect("the loop takes it");
    };
    let begins = |service: &mut Service, n: usize| {
        let (reply, mut answer) = oneshot::channel();
        let message = Message::ForkBegins {
            payer: None,
            reading: None,
            work,
            run,
            round: 1,
            n,
            reply,
        };
        service.take(message).expect("the loop takes it");
        answer.try_recv().expect("the loop answers at once")
    };
    let kept_begun = |service: &Service| service.driver().work(work).expect("the work").work.fork_began.len();
    rigs.diverge.store(true, Ordering::SeqCst);
    assert!(begins(&mut service, 1).is_err(), "the store did not keep it");
    assert_eq!(kept_begun(&service), 0);
    assert_eq!(pause_of(&service, work).map(|(by, _)| by), Some(decide::Pauser::Engine));
    // Let on, what the store did not keep is given again: this is not.
    let (answer, taken) = let_on(&mut service, work);
    assert!(answer.is_ok() && taken.is_ok());
    assert_eq!(kept_begun(&service), 0, "no fork began, and none is kept as begun");
    // The fork asked next, at the same number, begins and is ended by its own entry, and none is left unended.
    assert!(begins(&mut service, 1).is_ok());
    let ends = Event::Forked {
        payer: None,
        run,
        round: 1,
        took: Took::NOTHING,
        on: None,
    };
    service
        .take(Message::Happened { work, event: ends })
        .expect("the loop takes it");
    let kept = service.driver().work(work).expect("the work");
    assert_eq!((kept.work.fork_began.len(), kept.work.forked.len()), (1, 1));
    assert!(work::unended_forks(kept.work).is_empty());
}

async fn first_started(service: &mut Service, inbox: &mut Inbox, work: WorkNumber) -> decide::RunId {
    loop {
        if let Some(round) = service.driver().work(work).unwrap().work.records.rounds.first() {
            return round.run;
        }
        let message = tokio::time::timeout(Duration::from_secs(3600), inbox.recv())
            .await
            .expect("something comes")
            .expect("the loop's channel stays open");
        service.take(message).expect("the loop takes it");
    }
}

async fn begin_isolated_fork(
    service: &mut Service,
    inbox: &mut Inbox,
    work: WorkNumber,
    caller: WorkNumber,
) -> work::fork_tree::Reading {
    assert!(let_on(service, work).0.is_ok());
    let run = first_started(service, inbox, work).await;
    let reading: work::fork_tree::Reading = serde_json::from_value(serde_json::json!({
        "caller":caller.0,"call":2,"target":work.0,"project":"trial","run":run,"round":1,"attempt":1,
        "message":"m-1","program":"claude","model":"sonnet","commit":"commit","tree":"tree",
        "fork":1,"into":"found","form_digest":"form","starts":[]
    }))
    .unwrap();
    let (reply, mut began) = oneshot::channel();
    service
        .take(Message::ForkBegins {
            payer: None,
            work,
            run,
            round: 1,
            n: 1,
            reading: Some(Box::new(reading.clone())),
            reply,
        })
        .unwrap();
    began.try_recv().unwrap().unwrap();
    reading
}

fn end_isolated_fork(reading: &work::fork_tree::Reading, took: Took) -> (Message, oneshot::Receiver<bool>) {
    let (kept, end) = oneshot::channel();
    (
        Message::HappenedAndKept {
            work: WorkNumber(reading.target),
            event: Event::ForkRead {
                payer: None,
                run: reading.run,
                round: reading.round,
                took,
                reading: Box::new(reading.clone()),
                on: None,
            },
            kept,
        },
        end,
    )
}

#[tokio::test(start_paused = true)]
async fn an_unsaved_isolated_fork_end_waits_for_its_work_to_resume() {
    let (mut service, mut inbox, rigs, _dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("The original work", &[]));
    let (_, caller) = add_to(&mut service, new_item("Another work", &[]));
    let reading = begin_isolated_fork(&mut service, &mut inbox, work, caller).await;
    let took = Took {
        usd_micros: 42,
        ..Took::NOTHING
    };
    let (message, mut end) = end_isolated_fork(&reading, took);
    rigs.diverge.store(true, Ordering::SeqCst);
    service.take(message).unwrap();
    assert!(matches!(end.try_recv(), Err(oneshot::error::TryRecvError::Empty)));
    assert_eq!(pause_of(&service, work).map(|(by, _)| by), Some(decide::Pauser::Engine));
    assert!(service.driver().work(work).unwrap().work.forked.is_empty());
    let (answer, taken) = let_on(&mut service, caller);
    assert!(answer.is_ok() && taken.is_ok());
    assert_eq!(pause_of(&service, caller), None);

    let (answer, taken) = act_on(&mut service, work, Act::Resume { why: None });
    assert!(answer.is_ok() && taken.is_ok());
    assert!(end.try_recv().expect("the end was kept"));
    let work = service.driver().work(work).unwrap().work;
    assert_eq!(work.forked.len(), 1);
    let end = &work.forked[0];
    assert_eq!((end.took, end.reading.as_deref()), (took, Some(&reading)));
    assert!(work::unended_forks(work).is_empty());
    assert!(service.driver().fault().is_none());
}

#[tokio::test(start_paused = true)]
async fn an_unsaved_isolated_fork_end_is_retried_when_its_target_can_no_longer_resume() {
    for already_stopped in [true, false] {
        let (mut service, mut inbox, rigs, _dir) = rigged_with_inbox();
        let (_, work) = add_to(&mut service, new_item("The original work", &[]));
        let (_, caller) = add_to(&mut service, new_item("The asking work", &[]));
        let reading = begin_isolated_fork(&mut service, &mut inbox, work, caller).await;
        let took = Took {
            usd_micros: 42,
            ..Took::NOTHING
        };
        let (message, mut end) = end_isolated_fork(&reading, took);

        if already_stopped {
            let (answer, taken) = act_on(&mut service, work, Act::Cancel { why: None });
            assert!(answer.is_ok() && taken.is_ok());
        }
        rigs.diverge.store(true, Ordering::SeqCst);
        service.take(message).unwrap();
        if !already_stopped {
            assert!(matches!(end.try_recv(), Err(oneshot::error::TryRecvError::Empty)));
            let (answer, taken) = act_on(&mut service, work, Act::Cancel { why: None });
            assert!(answer.is_ok() && taken.is_ok());
        }

        assert!(end.try_recv().expect("the stopped target's end was kept"));
        let original = service.driver().work(work).unwrap().work;
        assert_eq!(original.forked.len(), 1);
        assert_eq!(
            (original.forked[0].took, original.forked[0].reading.as_deref()),
            (took, Some(&reading))
        );
        assert!(work::unended_forks(original).is_empty());
        assert!(service.driver().fault().is_none());
    }
}

#[tokio::test(start_paused = true)]
async fn an_isolated_end_the_stopped_target_cannot_save_releases_its_waiter() {
    let (mut service, mut inbox, rigs, _dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("The original work", &[]));
    let (_, caller) = add_to(&mut service, new_item("The asking work", &[]));
    let reading = begin_isolated_fork(&mut service, &mut inbox, work, caller).await;
    let (answer, taken) = act_on(&mut service, work, Act::Cancel { why: None });
    assert!(answer.is_ok() && taken.is_ok());
    let (message, mut end) = end_isolated_fork(&reading, Took::NOTHING);

    rigs.refuse_fork_ends.store(true, Ordering::SeqCst);
    service.take(message).unwrap();
    assert!(!end.try_recv().expect("the task is told its end was not saved"));
    let original = service.driver().work(work).unwrap().work;
    assert!(original.forked.is_empty());
    assert_eq!(work::unended_forks(original).len(), 1);
    assert!(service.driver().fault().is_none());
}

#[tokio::test(start_paused = true)]
async fn an_unsaved_isolated_result_is_given_again_when_its_caller_resumes() {
    let (mut service, mut inbox, rigs, _dir) = rigged_with_inbox();
    let (_, target) = add_to(&mut service, new_item("The original work", &[]));
    let (_, work) = add_to(&mut service, new_item("The asking work", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let run = first_started(&mut service, &mut inbox, work).await;
    service
        .take(Message::Happened {
            work,
            event: Event::Returned {
                run,
                came: engine::Came::asks(vec![work::Ask::Tool {
                    name: "ci".into(),
                    input: "the work's branch".into(),
                }]),
                spent: work::Spent::NOTHING,
            },
        })
        .unwrap();
    let call = service
        .driver()
        .work(work)
        .unwrap()
        .work
        .records
        .halted
        .last()
        .expect("the pending call")
        .halt;
    let result = "The original isolated answer";
    rigs.diverge.store(true, Ordering::SeqCst);
    service
        .take(Message::TrialResult {
            work,
            call,
            target,
            result: result.into(),
        })
        .unwrap();
    assert!(
        service
            .driver()
            .work(work)
            .unwrap()
            .work
            .records
            .done_at(call)
            .is_none()
    );
    assert_eq!(pause_of(&service, work).map(|(by, _)| by), Some(decide::Pauser::Engine));
    assert!(service.driver().fault().is_none());

    let (answer, taken) = act_on(&mut service, work, Act::Resume { why: None });
    assert!(answer.is_ok() && taken.is_ok());
    let work = service.driver().work(work).unwrap().work;
    assert_eq!(&*work.results[&call].read().expect("the text is held"), result);
    assert_eq!(work.records.done.iter().filter(|done| done.halt == call).count(), 1);
}

// A wait's end that the store did not take is held; the owner then cancels the work, which withdraws the wait and answers
// it. Cancelling a work is no fault of the engine, so it leaves no observation: the held end has been overtaken by the
// withdrawal. Reference: the rule that a call has one result (`Tools::withdraw`, and `Refused::AlreadyDone`), and
// principle nothing-passes-for-normal, by which an observation says something went wrong. Fails where the held end is
// given after the withdrawal has answered the call, and the engine reports its own refusal of it.
#[tokio::test(start_paused = true)]
async fn cancelling_a_work_that_holds_an_unsaved_end_of_a_wait_adds_no_observation() {
    let (mut service, mut inbox, rigs, dir) = rigged_with_inbox();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert!(let_on(&mut service, work).0.is_ok());
    let run = first_started(&mut service, &mut inbox, work).await;
    service
        .take(Message::Happened {
            work,
            event: Event::Failed {
                run,
                why: "it failed in passing".to_string(),
                failure: decide::run::Failure::Passing,
                resets: None,
                hindrance: None,
                spent: work::Spent::NOTHING,
                stopped_after_ms: None,
            },
        })
        .expect("the loop takes it");
    let halt = {
        let kept = service.driver().work(work).expect("the work");
        (kept.work.records.halted.iter())
            .find(|halted| matches!(kept.work.halts.get(&halted.halt), Some(work::Halt::Wait { .. })))
            .expect("the round waits to be tried again")
            .halt
    };
    rigs.diverge.store(true, Ordering::SeqCst);
    service.take(Message::Due { work, halt }).expect("the loop takes it");
    assert_eq!(pause_of(&service, work).map(|(by, _)| by), Some(decide::Pauser::Engine));
    assert!(act_on(&mut service, work, Act::Cancel { why: None }).0.is_ok());
    let kept = Observations::open(dir.path().join("store.sqlite"))
        .expect("the observations open")
        .all()
        .expect("the observations are read");
    let said: Vec<_> = kept.iter().map(|o| (o.title.clone(), o.text.clone())).collect();
    assert_eq!(said, [], "cancelling added an observation");
}
