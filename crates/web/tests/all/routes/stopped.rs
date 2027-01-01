//! The engine stopped by its store as the owner acts: the refusal says whether what was asked was kept.

use std::sync::{Arc, Mutex};

use axum::http::StatusCode;
use serde_json::json;
use store::{Item, ItemChange, ItemNumber, Storage, Store, WorkHead, WorkNumber};
use work::{Time, Work};

use crate::routes::{add_item, post, running_on};

/// A store on a file whose saves fail once `failing` is set.
struct Failing {
    store: Store,
    failing: Arc<Mutex<bool>>,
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
        self.store.load(work)
    }

    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), store::Fault> {
        if *self.failing.lock().unwrap() {
            return Err(store::Fault::Database("the disk is full".to_string()));
        }
        self.store.save(work, given)
    }

    fn results_not_kept(&self) -> &std::collections::BTreeSet<String> {
        self.store.results_not_kept()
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
        self.store.add_observation(new, at)
    }

    fn open_scope(&mut self) -> Result<(), store::Fault> {
        self.store.open_scope()
    }

    fn commit_scope(&mut self) -> Result<(), store::Fault> {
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
}

// An act whose save of its work is the first thing the store fails is not kept, and the refusal says to give it again.
// The act is a follow, which nothing but that save keeps: an item's cancel keeps the change of the item first, and only
// what is done after it can fail. Fails where the refusal says an act was kept that was not.
#[tokio::test(start_paused = true)]
async fn an_act_the_engine_stopped_before_keeping_says_it_was_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let failing = Arc::new(Mutex::new(false));
    let store = Failing {
        store: Store::open(dir.path().join("store.sqlite")).unwrap(),
        failing: failing.clone(),
    };
    let running = running_on(Box::new(store), dir);
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    });
    assert_eq!(add_item(&running.router, &item).await.0, StatusCode::OK);
    *failing.lock().unwrap() = true;
    assert_eq!(
        post(&running.router, "/api/v1/works/2/acts", &json!({ "kind": "follow" })).await,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({
                "error": "The engine stopped: the store failed: the database failed: the disk is full. What you asked \
                          was not kept: give it again once the engine runs.",
                "kept": false,
            })
        )
    );
    // The loop has stopped.
    let (status, words) = crate::routes::refused(&running.router, "/api/v1/items").await;
    assert_eq!(
        (status, words.as_str()),
        (StatusCode::SERVICE_UNAVAILABLE, "The engine is not running.")
    );
}
