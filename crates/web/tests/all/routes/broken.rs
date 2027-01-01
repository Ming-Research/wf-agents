//! A work whose summary cannot be read keeps no other work from being given: `GET /api/v1/items` and `/api/v1/pulls`
//! answer as they do where no work is broken, and the broken work is given as unreadable, with what is certain of it.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use decide::{BlockId, Pauser};
use engine::{Came, Effect, Event};
use serde_json::{Value, json};
use service::{OpenPull, Round, RoundReply, Rounds, Scripted};
use store::{
    AccountRecord, Fault, First, Item, ItemChange, ItemNumber, KeptFlow, KeptOutline, NewObservation, Observation,
    RetiredPause, StopRecord, Storage, Store, WorkHead, WorkNumber,
};
use work::{Time, Work};

use crate::routes::{
    START, get_json, levels, projects, running_carried, running_flow, running_kept, running_on, trial_flow, trial_has,
    trial_script,
};

/// What the store cannot give of the first work's history.
pub(super) enum MissingWorkData {
    Given,
    Times,
    TimesBefore(Time),
    RemarkTime,
    MessageDirectory,
    /// The works are given whole until the test says that this one is given no more, and then not at all.
    Refused(Arc<Refusing>),
}

/// The work a store does not give once the test says so, and how many works were loaded.
pub(super) struct Refusing {
    pub(super) work: WorkNumber,
    pub(super) refuses: AtomicBool,
    pub(super) loads: AtomicUsize,
}

/// A store that gives the first work without one part needed to read its history.
pub(super) struct Unreadable {
    pub(super) store: Store,
    pub(super) missing: MissingWorkData,
}

impl Storage for Unreadable {
    fn add(
        &mut self,
        item: &First,
        flow: &str,
        at: Time,
        first: &Work,
        dependents: store::Dependents<'_>,
    ) -> Result<(ItemNumber, WorkNumber), Fault> {
        self.store.add(item, flow, at, first, dependents)
    }

    fn keep_flow(&mut self, kept: &KeptFlow) -> Result<(), Fault> {
        self.store.keep_flow(kept)
    }

    fn outlines(&self) -> Result<Vec<KeptOutline>, Fault> {
        self.store.outlines()
    }

    fn flow_file(&self, version: &str, path: &str) -> Result<Option<String>, Fault> {
        self.store.flow_file(version, path)
    }

    fn flow_block(&self, version: &str, block: &str) -> Result<Option<String>, Fault> {
        self.store.flow_block(version, block)
    }

    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
        by: Option<&work::Actor>,
    ) -> Result<(), Fault> {
        self.store.change(at, why, changes, works, by)
    }

    fn items(&self) -> Result<Vec<Item>, Fault> {
        self.store.items()
    }

    fn mains(&self) -> Result<store::Mains, Fault> {
        self.store.mains()
    }

    fn works(&self) -> Result<Vec<WorkHead>, Fault> {
        self.store.works()
    }

    fn part(&self, work: WorkNumber, from: decide::Seq, to: decide::Seq) -> Result<Work, Fault> {
        self.store.part(work, from, to)
    }

    fn load(&self, work: WorkNumber) -> Result<Work, Fault> {
        let mut loaded = self.store.load(work)?;
        if let MissingWorkData::Refused(refusing) = &self.missing {
            refusing.loads.fetch_add(1, Ordering::Relaxed);
            if work == refusing.work && refusing.refuses.load(Ordering::Relaxed) {
                return Err(Fault::Database("the disk gives no more of it".to_string()));
            }
        } else if work == WorkNumber(2) {
            match &self.missing {
                MissingWorkData::Given => loaded.given.clear(),
                MissingWorkData::Times => loaded.moments.clear(),
                MissingWorkData::TimesBefore(kept) => loaded.moments.retain(|moment| moment.at >= *kept),
                MissingWorkData::RemarkTime => {
                    // Put only the remark outside the times the work keeps.
                    loaded.remarks[0].at = decide::Seq(loaded.moments[0].from.0 - 1);
                }
                MissingWorkData::Refused(_) | MissingWorkData::MessageDirectory => {}
            }
        }
        Ok(loaded)
    }

    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), Fault> {
        self.store.save(work, given)
    }

    fn results_not_kept(&self) -> &std::collections::BTreeSet<String> {
        self.store.results_not_kept()
    }

    fn retired_pauses(&self) -> Result<Vec<RetiredPause>, Fault> {
        self.store.retired_pauses()
    }

    fn keeping_warm(&self) -> Result<bool, Fault> {
        self.store.keeping_warm()
    }

    fn keep_warm(&mut self, warm: bool, at: Time) -> Result<(), Fault> {
        self.store.keep_warm(warm, at)
    }

    fn moving_on(&self) -> Result<bool, Fault> {
        self.store.moving_on()
    }

    fn moving_on_changes(&self, limit: usize) -> Result<Vec<store::SwitchChange>, Fault> {
        self.store.moving_on_changes(limit)
    }

    fn set_moving_on(&mut self, moving: bool, at: Time) -> Result<(), Fault> {
        self.store.set_moving_on(moving, at)
    }

    fn architect_answers(&self) -> Result<bool, Fault> {
        self.store.architect_answers()
    }

    fn set_architect_answers(&mut self, answering: bool, at: Time) -> Result<(), Fault> {
        self.store.set_architect_answers(answering, at)
    }

    fn accounts(&self) -> Result<Vec<AccountRecord>, Fault> {
        self.store.accounts()
    }

    fn keep_account(&mut self, record: &AccountRecord) -> Result<(), Fault> {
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
    ) -> Result<(), Fault> {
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

    fn stops(&self) -> Result<Vec<StopRecord>, Fault> {
        self.store.stops()
    }

    fn keep_stop(&mut self, record: &StopRecord) -> Result<(), Fault> {
        self.store.keep_stop(record)
    }

    fn has_work_observation(&self, work: store::WorkNumber, text: &str) -> Result<bool, store::Fault> {
        self.store.has_work_observation(work, text)
    }

    fn add_observation(&mut self, new: &NewObservation, at: Time) -> Result<u64, Fault> {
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

    fn engine_observations(&self) -> Result<Vec<Observation>, Fault> {
        self.store.engine_observations()
    }

    fn observations_place(&self) -> Result<(u64, u64), Fault> {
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
        if matches!(self.missing, MissingWorkData::MessageDirectory) {
            return Err(Fault::Database("the message directory could not be read".into()));
        }
        self.store.message_page(project, start, filter)
    }

    fn slots_set(&self) -> Result<Vec<store::SlotsRecord>, Fault> {
        self.store.slots_set()
    }

    fn keep_slots(&mut self, record: &store::SlotsRecord) -> Result<(), Fault> {
        self.store.keep_slots(record)
    }

    fn scope_since_cleared(&self) -> Result<Vec<store::ScopeRecord>, Fault> {
        self.store.scope_since_cleared()
    }

    fn keep_scope(&mut self, record: &store::ScopeRecord) -> Result<(), Fault> {
        self.store.keep_scope(record)
    }

    fn keep_launch(&mut self, record: &store::LaunchRecord) -> Result<work::LaunchId, Fault> {
        self.store.keep_launch(record)
    }

    fn keep_settings_applied(&mut self, record: &store::AppliedRecord) -> Result<u64, Fault> {
        self.store.keep_settings_applied(record)
    }

    fn keep_launch_end(&mut self, end: &store::LaunchEnd) -> Result<(), Fault> {
        self.store.keep_launch_end(end)
    }

    fn keep_sample(&mut self, sample: &store::Sample) -> Result<(), Fault> {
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

    fn nightly_reads(&self) -> Result<Vec<store::NightlyRead>, Fault> {
        self.store.nightly_reads()
    }

    fn keep_declaration_reading(
        &mut self,
        read: &store::DeclarationReading,
        launch: work::LaunchId,
        at: work::Time,
        new: Option<&store::NewObservation>,
    ) -> Result<Option<u64>, Fault> {
        self.store.keep_declaration_reading(read, launch, at, new)
    }

    fn declaration_readings(&self, project: &str) -> Result<Vec<store::DeclarationRow>, Fault> {
        self.store.declaration_readings(project)
    }

    fn keep_nightly(&mut self, read: &store::NightlyRead) -> Result<(), Fault> {
        self.store.keep_nightly(read)
    }

    fn keep_main_readings(&mut self, run: &store::MainReadings) -> Result<Vec<work::timed::Reading>, Fault> {
        self.store.keep_main_readings(run)
    }

    fn main_readings(&self, commits: usize) -> Result<Vec<store::OfProject>, Fault> {
        self.store.main_readings(commits)
    }

    fn keep_nightly_list(&mut self, list: &store::NightlyList) -> Result<bool, Fault> {
        self.store.keep_nightly_list(list)
    }

    fn keep_pull_closing(&mut self, closing: &store::PullClosing) -> Result<(), Fault> {
        self.store.keep_pull_closing(closing)
    }

    fn pull_closings(&self) -> Result<Vec<store::PullClosing>, Fault> {
        self.store.pull_closings()
    }

    fn keep_batch_outcome(
        &mut self,
        work: WorkNumber,
        call: decide::HaltId,
        outcome: &store::BatchOutcome,
    ) -> Result<(), Fault> {
        self.store.keep_batch_outcome(work, call, outcome)
    }

    fn batch_outcomes(
        &self,
        work: WorkNumber,
        calls: &[decide::HaltId],
    ) -> Result<std::collections::BTreeMap<decide::HaltId, store::BatchOutcome>, Fault> {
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

    fn keep_overseer_request(&mut self, by: &work::Actor, words: &str, at: work::Time) -> Result<(), Fault> {
        self.store.keep_overseer_request(by, words, at)
    }

    fn keep_overseer_words(
        &mut self,
        said: (&str, &work::Actor),
        after: u64,
        words: &str,
        at: work::Time,
    ) -> Result<Result<u64, store::PastLatest>, Fault> {
        self.store.keep_overseer_words(said, after, words, at)
    }
}

/// Keeps in the store at this path two works on the trial flow before the loop's clock starts, each under a home of its
/// own: the first, W2, ran its plan as the engine paused it, and stands paused at the next cell, its item closed; the
/// second, W4, was added and not opened.
fn kept(path: &Path) -> driver::Driver {
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    kept_on(path, flow, Vec::new())
}

fn kept_on(path: &Path, flow: flow::Compiled, questions: Vec<engine::Question>) -> driver::Driver {
    let at = |ms: u64| Time(START - 10_000 + ms);
    let store = Store::open(path).unwrap();
    let (mut driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(2),
        None,
        at(0),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    for title in ["First", "Second"] {
        let new = driver::NewItem {
            title: title.to_string(),
            level: Some("2".to_string()),
            default_level: "2".to_string(),
            project: "trial".to_string(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
            flow: "trial".to_string(),
            writes: vec![driver::FirstWrite {
                block: BlockId("request".to_string()),
                content: "Please.".to_string(),
                value: None,
            }],
            follow: false,
            under: Vec::new(),
            root: false,
        };
        crate::routes::add_under_home(&mut driver, at(0), new).unwrap();
    }
    let first = WorkNumber(2);
    let todos = crate::routes::open_work(&mut driver, at(1000), first);
    let plan = (todos.iter())
        .find_map(|todo| match todo.effect {
            Effect::Round { run, .. } => Some(run),
            _ => None,
        })
        .expect("a round is given");
    let paused = Event::Paused {
        by: Pauser::Engine,
        why: Some("The round failed.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    driver.happened(at(1500), first, paused).unwrap();
    let handed = engine::Handed {
        block: BlockId("plan".to_string()),
        content: "The plan.".to_string(),
        matters: true,
        value: None,
    };
    let mut came = Came::hands_in(vec![handed]);
    came.said.questions = questions;
    let spent = work::Spent::NOTHING;
    driver
        .happened(at(2000), first, Event::Returned { run: plan, came, spent })
        .unwrap();
    let pulled = Event::Pulled {
        number: 12,
        url: "https://github.com/o/r/pull/12".to_string(),
    };
    driver.happened(at(2500), first, pulled).unwrap();
    // Its item is closed before the engine stops, so that a start, which closes the running scope, writes nothing to
    // it: what is certain of it is then what was kept here, whether or not its rounds can be read.
    let item = driver.work(first).expect("the driver has the work").head.item;
    driver.close_item(at(3000), item, &work::Actor::Owner).unwrap();
    driver
}

fn cancel_first(path: &Path, at: u64) {
    let mut driver = kept(path);
    cancel(&mut driver, at);
}

fn cancel(driver: &mut driver::Driver, at: u64) {
    driver
        .change(
            Time(at),
            Some("Work withdrawn."),
            &work::Actor::Owner,
            vec![(ItemNumber(2), driver::Asked::Cancel)],
        )
        .unwrap();
}

/// A store with the two works kept, as it is or as the one that cannot give the first work's rounds gives it.
fn store_of(unreadable: bool) -> (Box<dyn Storage + Send>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    kept(&path);
    let store = Store::open(&path).unwrap();
    match unreadable {
        true => (
            Box::new(Unreadable {
                store,
                missing: MissingWorkData::Given,
            }),
            dir,
        ),
        false => (Box::new(store), dir),
    }
}

/// What `GET /api/v1/items` says of the two works, through the store as it is or through the one that cannot give the
/// first work's rounds.
async fn items_of(unreadable: bool) -> Value {
    let (store, dir) = store_of(unreadable);
    let running = running_on(store, dir);
    get_json(&running.router, "/api/v1/items").await
}

/// The first work is held at fault with this reason, and its startup observation also reaches the planner.
async fn check_held_fault(router: &axum::Router, reason: &str, unreadable: bool) {
    let items = get_json(router, "/api/v1/items").await;
    let attention = get_json(router, "/api/v1/attention").await;
    let work = &items["items"][1]["work"];
    let now = &work["now"];
    let lines = attention["lines"].as_array().unwrap();
    let first_work = |kind: &str| {
        lines
            .iter()
            .find(|line| line["of"]["work"] == 2 && line["kind"] == kind)
    };
    let words = now["words"].as_str().unwrap_or_default();
    assert_eq!(
        (
            now["kind"].as_str(),
            words.contains(reason),
            work["unreadable"].as_bool().unwrap_or(false),
            first_work("fault").map(|line| &line["now"]),
            first_work("observed").and_then(|line| line["title"].as_str()),
        ),
        (
            Some("fault"),
            true,
            unreadable,
            Some(now),
            Some("A work the engine could not hold")
        ),
        "item: {now}; attention: {attention}"
    );
    assert_eq!(work["waits"], json!([]));
}

/// Keeps the trial outline without its plan cell and gives a newer version that still has that cell.
fn after_losing_the_plan_cell(path: &Path) -> flow::Source {
    let mut source = trial_flow();
    let flow = flow::compile(&source, &trial_has(&flow::Source::default())).unwrap();
    let mut outline = flow::Outline::of(&flow);
    outline.cells.retain(|cell| cell.id.as_str() != "plan");
    let version = work::version_of(&flow.files);
    let files = flow
        .files
        .into_iter()
        .map(|(path, text)| {
            let digest = version.files[&path].clone();
            (path, (digest, text))
        })
        .collect();
    Store::open(path)
        .unwrap()
        .keep_flow(&KeptFlow {
            version: version.version,
            name: flow.name,
            files,
            outline: outline.to_json(),
        })
        .unwrap();
    // The new version has the same cells. Reading the old round still uses its saved outline.
    source.flow.push('\n');
    source
}

// The engine holds a work at fault when a round's recorded flow version lacks its cell. The owner's item and the
// attention route must both say what could not be read. The store still holds the round, its time and its return.
#[tokio::test(start_paused = true)]
async fn a_round_whose_flow_version_lacks_its_cell_is_reported_on_the_item_and_in_attention() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let source = after_losing_the_plan_cell(&path);
    kept(&path);
    let store = Store::open(path).unwrap();
    let carriers = Scripted::new(trial_script()).carriers(&projects());
    let running = running_flow(Box::new(store), dir, carriers, &source);
    check_held_fault(&running.router, "the cell one of its rounds began on", false).await;
}

#[tokio::test(start_paused = true)]
async fn an_ended_work_keeps_its_ending_and_outline_when_startup_cannot_read_its_round() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let source = after_losing_the_plan_cell(&path);
    let cancelled = START - 7000;
    cancel_first(&path, cancelled);
    {
        let flow = flow::compile(&source, &trial_has(&flow::Source::default())).unwrap();
        let (driver, _) = driver::Driver::open(
            Box::new(Store::open(&path).unwrap()),
            vec![flow, repo_flows::home(), repo_flows::deliver()],
            crate::routes::project_slots(2),
            None,
            Time(START),
            driver::Launch::new("test", &["claude"]),
        )
        .unwrap();
        let work = WorkNumber(2);
        assert_eq!(driver.work(work).unwrap().on.end(), Some(decide::End::Cancelled));
        assert!(driver.tally(work).unwrap().first_unreadable().is_some());
        assert!(driver.fault_hold(work).is_none(), "{:?}", driver.fault_hold(work));
    }
    let store = Store::open(path).unwrap();
    let carriers = Scripted::new(trial_script()).carriers(&projects());
    let running = running_flow(Box::new(store), dir, carriers, &source);
    let router = &running.router;
    let items = get_json(router, "/api/v1/items").await;
    let summary = &items["items"][1]["work"];
    assert_eq!(summary["now"], json!({"kind":"cancelled","time":cancelled}));
    assert_eq!(summary["unreadable"], true);

    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(page["summary"]["now"], summary["now"]);
    assert_eq!(page["summary"]["unreadable"], true);
    assert!(page["flow"].is_null(), "{page}");
    let plan = page["outline"]["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cell| cell["id"] == "plan")
        .expect("the historical round names its cell");
    assert!(plan["title"].is_null(), "{plan}");

    let graph = get_json(router, "/api/v1/plan/graph/2").await;
    assert_eq!(graph["item"]["standing"], "cancelled");
    let system = get_json(router, "/api/v1/system").await;
    assert_eq!(system["cancelled"].as_array().map(Vec::len), Some(1), "{system}");
    let attention = get_json(router, "/api/v1/attention").await;
    let lines = attention["lines"].as_array().unwrap();
    assert!(
        lines
            .iter()
            .all(|line| line["of"]["work"] != 2 || line["kind"] != "fault"),
        "{attention}"
    );
    assert!(
        lines.iter().any(|line| line["of"]["work"] == 2
            && line["kind"] == "observed"
            && line["title"] == "A refusal for a work that had ended"),
        "{attention}"
    );
}

#[tokio::test(start_paused = true)]
async fn an_untimed_history_leaves_the_cancelled_work_detail_and_its_saved_outline_available() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let cancelled = START - 7000;
    cancel_first(&path, cancelled);
    let mut source = trial_flow();
    let plan = source.cells.get_mut("plan").unwrap();
    *plan = plan.replace("title = \"Plan\"", "title = \"A newer plan\"");
    assert!(plan.contains("A newer plan"));
    let store = Unreadable {
        store: Store::open(path).unwrap(),
        missing: MissingWorkData::TimesBefore(Time(cancelled)),
    };
    let carriers = Scripted::new(trial_script()).carriers(&projects());
    let running = running_flow(Box::new(store), dir, carriers, &source);
    let router = &running.router;
    let items = get_json(router, "/api/v1/items").await;
    let ending = &items["items"][1]["work"]["now"];
    assert_eq!(*ending, json!({"kind":"cancelled","time":cancelled}));

    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(page["summary"]["now"], *ending);
    assert_eq!(page["summary"]["unreadable"], true);
    assert_eq!(page["flow"], Value::Null);
    assert_eq!(page["record"], Value::Null);
    assert_eq!(page["steps"], json!([]));
    let error = page["historyFailed"]
        .as_str()
        .expect("the page reports why history is unreadable");
    assert!(error.contains("has no time"), "{error}");
    let plan = page["outline"]["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cell| cell["id"] == "plan")
        .unwrap();
    assert_eq!(plan["title"], "Plan");
}

#[tokio::test(start_paused = true)]
async fn an_untimed_question_remark_leaves_the_cancelled_work_detail_available() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let (flow, script) = super::acts::trial_with_messages();
    let cancelled = START - 7000;
    {
        let question = super::remarks::asked("scope", true);
        let mut driver = kept_on(&path, flow.clone(), vec![question]);
        driver
            .happened(
                Time(cancelled - 250),
                WorkNumber(2),
                Event::Remarked {
                    question: "scope".to_string(),
                    version: 1,
                    text: "Keep the shorter plan.".to_string(),
                    reservation: None,
                    awaits: None,
                },
            )
            .unwrap();
        cancel(&mut driver, cancelled);
    }
    let store = Unreadable {
        store: Store::open(path).unwrap(),
        missing: MissingWorkData::RemarkTime,
    };
    let carriers = Scripted::new(script).carriers(&projects());
    let (running, _, _) = crate::routes::running_compiled(
        Box::new(store),
        dir,
        carriers,
        flow,
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let items = get_json(router, "/api/v1/items").await;
    let summary = &items["items"][1]["work"];
    assert_eq!(summary["now"], json!({"kind":"cancelled","time":cancelled}));
    assert_eq!(summary["unreadable"], true);

    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(page["summary"]["now"], summary["now"]);
    assert_eq!(page["summary"]["unreadable"], true);
    assert_eq!(page["flow"], Value::Null);
    assert_eq!(page["outline"]["kept"], true);
    assert!(
        page["outline"]["cells"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cell| cell["title"] == "Plan")
    );
    assert_eq!(page["questions"], json!([]));
    assert!(page["record"].as_u64().is_some());
    assert!(
        page["steps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| step["kind"] == "run")
    );
    let error = page["historyFailed"].as_str().expect("the page reports the read error");
    assert!(
        error.contains("the work has no time its remark on the question scope was written at"),
        "{error}"
    );
}

// With the round time missing, the rest of the summary cannot be read. The item and attention can still say why
// the driver stopped the work.
#[tokio::test(start_paused = true)]
async fn a_round_without_its_time_is_reported_as_a_known_fault_on_the_item_and_in_attention() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    kept(&path);
    let store = Unreadable {
        store: Store::open(path).unwrap(),
        missing: MissingWorkData::Times,
    };
    let running = running_on(Box::new(store), dir);
    check_held_fault(&running.router, "the time of one of its rounds", true).await;
    let (status, detail) = crate::routes::refused(&running.router, "/api/v1/works/2").await;
    assert_eq!(status, axum::http::StatusCode::INTERNAL_SERVER_ERROR);
    assert!(detail.contains("the time of one of its rounds"), "{detail}");
}

#[test]
fn look_says_why_the_driver_stopped_a_work_with_an_untimed_round() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    kept(&path);
    let store = Unreadable {
        store: Store::open(path).unwrap(),
        missing: MissingWorkData::Times,
    };
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let (driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(2),
        None,
        Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let said = super::look::look(
        &driver,
        &super::look::looking(|_| {}),
        START,
        "trial",
        r#"[{"item":2,"part":"course"}]"#,
    );
    assert!(
        said.contains("Now: it cannot go on: the work's records of run 1 lack the time of one of its rounds"),
        "{said}"
    );
    assert!(said.contains("Not given: the entry at 7 has no time."), "{said}");
}

// Where the first work's rounds cannot be read, the items are still given: it says its state is broken, unreadable, with
// what is certain of it, and the second item is as it is where nothing is broken. Fails where the read answers 500, or
// where the broken work's summary is given as a work that did nothing, without saying that it is unreadable.
#[tokio::test(start_paused = true)]
async fn a_work_whose_rounds_cannot_be_read_is_given_broken_and_unreadable_and_the_other_items_as_they_are() {
    let whole = items_of(false).await;
    let broken = items_of(true).await;
    let (before, after) = (&whole["items"], &broken["items"]);
    assert_eq!(after.as_array().map(Vec::len), Some(4), "{broken}");
    // The work as it was read, paused by the engine at the cell after the plan, with the cost and the cells it has and
    // the pause it asks the owner to end.
    assert_eq!(before[1]["work"]["now"]["kind"], "paused", "{whole}");
    assert!(before[1]["work"].get("unreadable").is_none(), "{whole}");
    assert!(!before[1]["work"]["cells"].as_array().unwrap().is_empty());
    assert!(!before[1]["work"]["waits"].as_array().unwrap().is_empty(), "{whole}");
    // As it is given where its rounds cannot be read: what is certain of it and what waits on the owner, which its view
    // says, and nothing made up.
    let work = &after[1]["work"];
    assert_eq!(work["now"]["kind"], "broken", "{work}");
    let words = work["now"]["words"].as_str().expect("the words say why");
    assert!(words.contains("was given nothing"), "{words}");
    assert_eq!(work["unreadable"], json!(true), "{work}");
    assert_eq!(work["cells"], json!([]), "{work}");
    for certain in [
        "number", "item", "flow", "added", "paused", "last", "level", "pull", "waits",
    ] {
        assert_eq!(work[certain], before[1]["work"][certain], "{certain}: {work}");
    }
    assert_eq!(work["pull"]["number"], 12, "{work}");
    // Its item is as it was, and so is every other item.
    let mut item = after[1].clone();
    item["work"] = before[1]["work"].clone();
    assert_eq!(item, before[1]);
    for other in [0, 2, 3] {
        assert_eq!(
            after[other], before[other],
            "the other item, or its home, is as it is where no work is broken"
        );
    }
}

/// A host that says the pull request #12 is open on the repository of the first work's project.
struct Hosting {
    acts: Arc<dyn Rounds>,
}

impl Rounds for Hosting {
    fn give(&self, round: Round, reply: RoundReply) {
        self.acts.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.acts.stop(round, reply);
    }

    fn open_pulls(
        &self,
        project: &str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Vec<OpenPull>>, String>> + Send + '_>> {
        let said = match project {
            "trial" => Ok(Some(vec![OpenPull {
                own_main: false,
                branch_work: None,
                number: 12,
                title: "Greet the user".to_string(),
                url: "https://github.com/o/r/pull/12".to_string(),
                branch: "greet".to_string(),
                draft: false,
                updated: START - 3_600_000,
            }])),
            _ => Ok(None),
        };
        Box::pin(async move { said })
    }
}

/// What `GET /api/v1/pulls` says, with no read of the items before it, through the store as it is or the other.
async fn pulls_of(unreadable: bool) -> Value {
    let (store, dir) = store_of(unreadable);
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    carriers.acts = Arc::new(Hosting {
        acts: carriers.acts.clone(),
    });
    let running = running_carried(store, dir, carriers);
    get_json(&running.router, "/api/v1/pulls").await
}

// The pull requests are given where a work cannot be read, and the one that work keeps is still its own: the read of
// them is the one that fails where the items cannot be given, and it is read here with no read of the items before it.
// Fails where the pull requests answer 500, or where the broken work's pull request is given as no work's.
#[tokio::test(start_paused = true)]
async fn the_pull_request_a_work_that_cannot_be_read_keeps_is_given_as_its_own() {
    let whole = pulls_of(false).await;
    let broken = pulls_of(true).await;
    assert_eq!(whole["pulls"][0]["work"]["work"], 2, "{whole}");
    assert_eq!(broken["pulls"].as_array().map(Vec::len), Some(1), "{broken}");
    let (before, after) = (&whole["pulls"][0], &broken["pulls"][0]);
    assert_eq!(after["number"], 12, "{broken}");
    assert_eq!(after["work"]["work"], 2, "{broken}");
    assert_eq!(
        (
            after["work"]["now"]["kind"].as_str(),
            before["work"]["now"]["kind"].as_str()
        ),
        (Some("broken"), Some("paused"))
    );
    for same in ["item", "last"] {
        assert_eq!(after["work"][same], before["work"][same], "{same}: {broken}");
    }
    assert_eq!((&broken["failed"], &broken["without"]), (&json!([]), &json!(["other"])));
}

// A broken work's summary is worked out when what it is made from changes, as any work's is, and not at each read: a
// second read builds none again, and gives the page nothing, so that what is said of it on the engine's standard error
// is said once for each time it is worked out. Fails where the cache works a broken work's summary out again at each
// read.
#[tokio::test(start_paused = true)]
async fn a_broken_work_is_worked_out_once_until_what_it_is_made_from_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    kept(&path);
    let store = Unreadable {
        store: Store::open(&path).unwrap(),
        missing: MissingWorkData::Given,
    };
    let carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    let (running, cache, _) = running_kept(
        Box::new(store),
        dir,
        carriers,
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let first = get_json(router, "/api/v1/items").await;
    assert_eq!(first["items"][1]["work"]["now"]["kind"], "broken", "{first}");
    assert_eq!(cache.built(), 4, "each item was worked out once");
    let cursor = first["cursor"].as_str().unwrap();
    let again = get_json(router, &format!("/api/v1/items?since={cursor}")).await;
    assert_eq!(again["items"], json!([]), "{again}");
    assert_eq!(cache.built(), 4, "nothing changed, so nothing was worked out again");
}

/// The source of a store whose versions of the block `request` are lost.
struct NoRequests(Arc<dyn work::TextSource>);

impl work::TextSource for NoRequests {
    fn read(&self, key: &work::TextKey) -> Result<Arc<str>, String> {
        match key {
            work::TextKey::Version { block, .. } if block.0 == "request" => Err("the test lost it".to_string()),
            _ => self.0.read(key),
        }
    }
}

#[test]
fn an_unreadable_numbered_text_has_no_line_numbers_and_keeps_the_other_views() {
    let dir = super::look::in_memory_dir();
    let path = dir.path().join("store.sqlite");
    drop(kept(&path));
    let mut store = Store::open(path).unwrap();
    store.read_texts_through(|inner| Arc::new(NoRequests(inner)));
    let store = Unreadable {
        store,
        missing: MissingWorkData::MessageDirectory,
    };
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let (driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(2),
        None,
        Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let result = super::look::look(
        &driver,
        &super::look::looking(|_| {}),
        START,
        "trial",
        r#"[
        {"text":4,"block":"request","numbered":true},
        {"messages":0,"after_item":2,"after_message":3,"since":10,"before":20,"sender":"owner","recipient":"architect"},
        {"item":4,"part":"recipients"}
    ]"#,
    );
    assert!(result.contains("Available recipients: owner. No messages"), "{result}");
    assert!(
        result.contains("cannot be read: the test lost it") && !result.contains("1 |"),
        "{result}"
    );
    assert!(
        result.contains("Message directory unreadable") && !result.contains("Message directory complete"),
        "{result}"
    );
    let retry = result.split_once("Retry `").unwrap().1.split_once('`').unwrap().0;
    assert_eq!(
        serde_json::from_str::<Value>(retry).unwrap(),
        json!(
            {"messages":0,"after_item":2,"after_message":3,"since":10,"before":20,"sender":"owner","recipient":"architect"}
        )
    );
}

// Where a stored text cannot be read, the page of its version and the search of the plan say that it cannot, and the
// pages give the rest (decision `a-long-text-is-held-only-until-it-is-saved`). Fails where a lost text is given as
// empty or left out, or keeps a page from being given.
#[tokio::test(start_paused = true)]
async fn a_text_that_cannot_be_read_is_said_to_be_so_and_the_rest_is_given() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    drop(kept(&path));
    let mut store = Store::open(&path).unwrap();
    store.read_texts_through(|inner| Arc::new(NoRequests(inner)));
    let running = running_on(Box::new(store), dir);
    let items = get_json(&running.router, "/api/v1/items").await;
    assert!(!items["items"].as_array().unwrap().is_empty(), "{items}");
    get_json(&running.router, "/api/v1/works/2").await;
    let version = get_json(&running.router, "/api/v1/works/2/versions/request/1").await;
    let content = version["content"].as_str().unwrap_or_default();
    assert!(content.contains("cannot be read"), "{version}");
    let hits = get_json(&running.router, "/api/v1/plan/search?text=nowhere").await;
    assert!(hits.to_string().contains("cannot be read"), "{hits}");
}

/// The source of a store whose versions of the block `plan` are lost, and what was handed in of every round.
struct NoPlans(Arc<dyn work::TextSource>);

impl work::TextSource for NoPlans {
    fn read(&self, key: &work::TextKey) -> Result<Arc<str>, String> {
        match key {
            work::TextKey::Version { block, .. } if block.0 == "plan" => Err("the test lost it".to_string()),
            work::TextKey::Handed { .. } => Err("the test lost it".to_string()),
            _ => self.0.read(key),
        }
    }
}

/// Every object in the page that describes the block `plan` and gives a count of its characters.
fn counted_plans<'a>(page: &'a Value, under_plan: bool, found: &mut Vec<&'a Value>) {
    match page {
        Value::Object(object) => {
            let plan =
                under_plan || object.get("block") == Some(&json!("plan")) || object.get("name") == Some(&json!("plan"));
            if plan && object.contains_key("chars") {
                found.push(page);
            }
            for value in object.values() {
                counted_plans(value, plan, found);
            }
        }
        Value::Array(list) => {
            for value in list {
                counted_plans(value, under_plan, found);
            }
        }
        _ => {}
    }
}

// Principle `nothing-passes-for-normal`: what cannot be read is said, never shown as normal. The count of characters of
// a version and of a block a round handed in, whose text cannot be read, is no number that passes for the text's size:
// it is none, or the entry says that the text cannot be read. Fails where the count is that of the words of the error.
#[tokio::test(start_paused = true)]
async fn a_count_of_a_text_that_cannot_be_read_is_not_given_as_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    drop(kept(&path));
    let mut store = Store::open(&path).unwrap();
    store.read_texts_through(|inner| Arc::new(NoPlans(inner)));
    let running = running_on(Box::new(store), dir);
    let page = get_json(&running.router, "/api/v1/works/2").await;
    let mut found = Vec::new();
    counted_plans(&page, false, &mut found);
    assert!(!found.is_empty(), "{page}");
    let passing: Vec<&&Value> = (found.iter())
        .filter(|entry| entry["chars"].is_number() && !entry.to_string().contains("cannot be read"))
        .collect();
    assert!(passing.is_empty(), "{passing:?}");
}
