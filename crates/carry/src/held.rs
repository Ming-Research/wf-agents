//! What a carrier holds in this process: each round or call it was given, with the reply that answers it while it is
//! not answered, and the way to stop what carries it out. A round or a call is answered once: by whichever of its end
//! and its stop comes first.
//!
//! What was answered is held until the carrier is shown that the loop has taken the answer, so that a stop or a
//! second giving that comes before then is known for what it is: the carrier prunes it as it is given anything more
//! of the same work, whose records then show the answer taken. What is held is so bounded by the rounds and calls of
//! each work that were answered since the work was last given something.
//!
//! A round that failed is answered by saying so: its end is in the work's records, and the loop neither gives it again
//! nor stops it. Once its work is let on, the run's next round, a round of its own, is carried out anew. A round that
//! fails after it was told to stop has been stopped, and ends as a stop does.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use decide::{HaltId, RunId};
use driver::machine_fault::NotPlaced;
use driver::red_main::{Known, RedCheck, RedTest};
use driver::requests::FastUsual;
use driver::timed::Suites;
use service::{Along, Hosting, MeasurementWatch, Saying};
use tokio::sync::watch;
use work::Left;
use work::timed::NamedTest;

use crate::dropping::{Dropped, Dropping};
use crate::host::Asking;

/// The rounds or the calls a carrier was given, by their key.
pub(crate) struct Held<K, R> {
    slots: Mutex<BTreeMap<K, Slot<R>>>,
}

/// One round or call given.
struct Slot<R> {
    /// The reply, until it is used.
    reply: Option<R>,
    /// The way to tell what carries it out to stop, until it is told.
    stop: Option<watch::Sender<bool>>,
}

/// What a carrier does with a round that could not be carried out.
pub(crate) enum Failing<R> {
    /// Says it failed, with this reply.
    Fail(R),
    /// Ends it with nothing, with this reply: it was told to stop.
    End(R),
}

/// What carries a round or a call out is told by this to stop. It may be waited for again and again, as between the
/// looks of a wait, and by several waits at once: once told, it comes at once each time. Through it, too, what carries
/// it out says where it stands as it goes, and what the host found of the work, where it was given the way to; all of
/// it is used through a shared reference, so that waits that go on together share one.
pub(crate) struct Stop {
    /// Where it is told: true once it was. Never told where the way to tell it was dropped.
    told: watch::Receiver<bool>,
    /// Where this is a step of a lot's search: true once the search is settled, which tells the step to stop as it has
    /// no need of its verdict ([`Stop::probe`]).
    settled: Option<watch::Receiver<bool>>,
    /// An unreadable resource ends this check's waits without asking GitHub to cancel its runs.
    read_retry: Option<watch::Sender<Option<crate::host::Failed>>>,
    /// The lot still needs a judgment blocked by a retryable read in another search step.
    search_retry: Option<watch::Receiver<bool>>,
    /// Whether the runs asked for are kept as the round is told to stop ([`Stop::keeper`]).
    keeps: Arc<AtomicBool>,
    /// Whether only runs already asked for are waited for ([`Stop::following`]).
    found_only: bool,
    /// Set where the whole check of a lot's last commit fails ([`Stop::tells_failed`]).
    failed_whole: Arc<AtomicBool>,
    /// The measurements of the call that are cancelled, and the place of the one carried out now.
    dropping: Arc<Dropping>,
    measuring: Mutex<Option<usize>>,
    /// The way to say where it stands; none where nobody listens.
    saying: Option<Saying>,
    /// What each part of what is carried out says it stands at, and what was said last.
    says: Arc<Mutex<Says>>,
    /// Which of those that say where what is carried out stands this stop is ([`Says::speakers`]).
    speaker: usize,
    /// The way to say what the host found of the work; none where nobody listens.
    hosting: Option<Hosting>,
    workflow_call: Option<(Asking, Arc<work::Work>)>,
    check_round: Option<(RunId, usize)>,
    check_source: Option<Arc<str>>,
    check_records: Option<(decide::CellId, Arc<work::Work>)>,
    restored_check_dispatches: Arc<Mutex<BTreeSet<decide::Seq>>>,
    /// How long one test of the project's CI may run before it is stopped, in milliseconds, as the history of the
    /// project's merged checks says it; none where that history is too short.
    test_time: Option<f64>,
    /// The merged checks of the work's project by machine, which the check before a merge judges what its tests took by.
    suites: Suites,
    workflow_times: Arc<BTreeMap<String, u64>>,
    /// The median of each test's times in the project's earlier fast runs, in milliseconds, by its name; empty where
    /// none was given.
    fast_medians: Arc<BTreeMap<String, f64>>,
    /// What the earlier fast requests of the work's project usually take, which the result of a request that took longer
    /// says; nothing where none was given.
    fast_usual: Arc<FastUsual>,
    /// For each machine, how long a run may wait for a runner before it is past the line of the machine's worst waits;
    /// empty where none was given.
    queue_lines: Arc<BTreeMap<String, u64>>,
    /// The tests the merged checks of the work's project have, by their unit and their name: a test of the check before
    /// a merge that is not among them is new to the project, and is judged by the limit for one test unless it is
    /// already over it on the head of main ([`Stop::is_known`]). Empty where none was given.
    known_tests: Arc<BTreeSet<NamedTest>>,
    /// What the work's latest early run is of, where it has one.
    early: Option<Arc<crate::host::Early>>,
    /// The runs started early that are of what this round's verdict judges, which the check waits for before it asks
    /// for its own run of the same workflow.
    follows: Arc<Mutex<Vec<crate::host::EarlyRun>>>,
    /// Every run of the project's CI this round, or this step of a lot's search, asked for or found again, which a
    /// round told to stop, or a step the search has no need of, cancels where nothing else would read them.
    ran: Arc<Mutex<Vec<crate::host::EarlyRun>>>,
    /// Those of `ran` that were asked for and no look has listed yet: a cancel of one waits for it to be listed, and a
    /// cancel of any other finds it listed already, or never will.
    awaited: Arc<Mutex<BTreeMap<crate::host::EarlyRun, DispatchTime>>>,
    /// Cancellation requests and answers shared by all the cleanup paths of this check.
    cancellations: Arc<Mutex<CheckCancellations>>,
    prefixes: Option<Arc<crate::host::prefix::Checks>>,
    observes_prefixes: bool,
    prefix_dispatches: Arc<PrefixDispatches>,
    /// The tests that are red on the main of the work's project, which a failed test of a result of the tests an agent
    /// asked for is said to be among.
    red_on_main: Vec<RedTest>,
    /// The named checks that are red on the main of the work's project, which a failed check of a result is said to be
    /// among.
    red_checks_on_main: Vec<RedCheck>,
    /// What the readings on the heads of main said of each test and each named check when the round began.
    known_on_main: Vec<Known>,
    /// When what is carried out began, as the work's records say it, so that a host that looks for what it began for it
    /// before finds it however long ago, and the engine started again since; none where nothing says.
    began: Option<work::Time>,
    /// The machine the work's latest run of the project's CI ran on, where the work's build is kept unless it is
    /// GitHub's own, which keep none; none where the work has had no run, or where none was given.
    built_on: Option<String>,
    /// The measurements that are refused a machine, by the step that failed there for several works: what a request
    /// naming a measurement is placed by.
    machine_faults: Vec<NotPlaced>,
    /// The turns on a machine that measurements of the call took and no end was kept for, which a slice whose run is on
    /// the machine already after a stop takes its turn from.
    turns_without_end: Vec<store::TurnTaken>,
    ended_turns: Vec<store::MachineHold>,
    measurement: Option<MeasurementWatch>,
    /// How long what is carried out has run, and how long of it it waited for others.
    clock: Clock,
    /// What the host says of what it read, which the verdict of a check says among its notes, each once.
    read_notes: Arc<Mutex<Vec<String>>>,
}

#[derive(Clone)]
pub(crate) struct PrefixDispatch {
    pub(crate) lot: work::PrefixCompletion,
    pub(crate) commit: Option<String>,
    pub(crate) runner: Option<String>,
    /// A live send drops the sender after recording its receipt or its failure.
    pub(crate) pending: Option<watch::Receiver<bool>>,
    pub(crate) adopted: bool,
    pub(crate) retired: bool,
}

#[derive(Default)]
struct PrefixDispatches {
    calls: Mutex<BTreeMap<crate::host::EarlyRun, PrefixDispatch>>,
}

impl PrefixDispatches {
    fn calls(&self) -> MutexGuard<'_, BTreeMap<crate::host::EarlyRun, PrefixDispatch>> {
        // default: each change leaves the map well formed, as for the cancellation records.
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LegacyLookupPage {
    pub(crate) owner: RunId,
    pub(crate) confirmed: bool,
    pub(crate) before: Option<decide::Seq>,
    pub(crate) limit: usize,
}

#[derive(Default)]
struct CheckCancellations {
    #[cfg(test)]
    legacy_lookup_pages: Vec<LegacyLookupPage>,
    predecessor: Option<RunId>,
    restored_flat_workflows: BTreeSet<String>,
    rerun_attempts: BTreeMap<u64, u64>,
    accepted_reruns: BTreeSet<(u64, u64)>,
    dispatch_runners: BTreeMap<crate::host::EarlyRun, String>,
    dispatch_commits: BTreeMap<crate::host::EarlyRun, String>,
    dispatch_evidence: BTreeMap<crate::host::EarlyRun, work::CheckCiDispatch>,
    dispatch_order: BTreeMap<crate::host::EarlyRun, decide::Seq>,
    prepared_dispatches: BTreeMap<crate::host::EarlyRun, work::CheckCiRequest>,
    adopted_dispatches: BTreeSet<crate::host::EarlyRun>,
    claimed_dispatches: BTreeSet<crate::host::EarlyRun>,
    retired_dispatches: BTreeSet<crate::host::EarlyRun>,
    retirement_counts: BTreeMap<(String, String), usize>,
    terminal_dispatches: BTreeSet<(u64, u64)>,
    listed_runs: BTreeMap<crate::host::EarlyRun, Vec<u64>>,
    confirmed_runs: BTreeMap<crate::host::EarlyRun, BTreeMap<u64, work::CheckCiRun>>,
    dispatch_runs: BTreeMap<crate::host::EarlyRun, u64>,
    sending_dispatches: BTreeSet<crate::host::EarlyRun>,
    requests: BTreeMap<(u64, u64), CheckCancellation>,
    look_failures: BTreeMap<crate::host::EarlyRun, String>,
    id_look_failures: BTreeMap<(crate::host::EarlyRun, u64), crate::host::Failed>,
}

pub(crate) struct SendingDispatch<'a> {
    stop: &'a Stop,
    run: crate::host::EarlyRun,
}

impl Drop for SendingDispatch<'_> {
    fn drop(&mut self) {
        self.stop.cancellations().sending_dispatches.remove(&self.run);
    }
}

struct CheckCancellation {
    run: crate::host::EarlyRun,
    answer: Option<Result<(), crate::host::Failed>>,
    ended: bool,
}

/// How long what is carried out has run, less the time it waited for the other works of its lot or for the project's
/// repository ([`Stop::waiting`]): the time the limit of a round of an act judges, which the history of its cell keeps (decision
/// an-act-round-that-waits-for-no-ci-run-is-stopped-at-the-line-of-its-cells-history). Shared by the copies taken of it.
#[derive(Clone, Debug)]
pub(crate) struct Clock(Arc<Mutex<Ticking>>);

/// The time of a dispatch that still needs to be listed. Only this process knows its monotonic start.
#[derive(Clone, Copy, Default)]
pub(crate) struct DispatchTime {
    pub(crate) at: Option<work::Time>,
    pub(crate) sent: Option<tokio::time::Instant>,
    pub(crate) limit: Option<std::time::Duration>,
}

#[derive(Debug)]
struct Ticking {
    began: tokio::time::Instant,
    /// The time waited, of the waits that have ended.
    waited: std::time::Duration,
    /// Since when it waits, where it does now.
    since: Option<tokio::time::Instant>,
}

impl Clock {
    fn new() -> Clock {
        Clock(Arc::new(Mutex::new(Ticking {
            began: tokio::time::Instant::now(),
            waited: std::time::Duration::ZERO,
            since: None,
        })))
    }

    fn ticking(&self) -> MutexGuard<'_, Ticking> {
        // default: the times kept stay whole whatever panicked while they were held: each change is one assignment.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The time waited, the wait under way included.
    fn waited_until(ticking: &Ticking, now: tokio::time::Instant) -> std::time::Duration {
        // default: where no wait is under way, the time waited is that of the waits that ended.
        ticking.waited + ticking.since.map_or(std::time::Duration::ZERO, |since| now - since)
    }

    /// How long it has run, less the time it waited.
    pub(crate) fn run(&self) -> std::time::Duration {
        let ticking = self.ticking();
        let now = tokio::time::Instant::now();
        (now - ticking.began).saturating_sub(Self::waited_until(&ticking, now))
    }

    /// How long it waited, in whole milliseconds.
    pub(crate) fn waited_ms(&self) -> u64 {
        let ticking = self.ticking();
        let waited = Self::waited_until(&ticking, tokio::time::Instant::now());
        // default: a wait too long for 64 bits of milliseconds is kept as the longest that can be.
        u64::try_from(waited.as_millis()).unwrap_or(u64::MAX)
    }
}

/// Where what is carried out stands, as it says it, and what was said last of it.
#[derive(Default)]
struct Says {
    /// Where each that speaks of it stands: first the stop of what is carried out, then that of each judgment going on
    /// beside the others, by the place of its commit ([`Stop::probe`]).
    speakers: Vec<Speaker>,
    /// What was said last; none where nothing was said yet, or it was said not to stand anywhere.
    said: Option<Along>,
    /// The pause number of the reported measurement wait, where there is one.
    measurement_pause: Option<u64>,
}

/// Where one that speaks of what is carried out stands.
#[derive(Default)]
struct Speaker {
    /// Where its main part stands, with the pause number of its measurement wait where it has one.
    main: Option<(Along, Option<u64>)>,
    /// Where each of its parts stands, by its place among them, where it says.
    parts: Vec<Option<Along>>,
}

impl Speaker {
    /// Show the main part first, except when it is paused while another part still runs.
    fn current(&self) -> Option<(&Along, Option<u64>)> {
        let main = self.main.as_ref().map(|(along, pause)| (along, *pause));
        match main {
            None | Some((Along::WaitingForResume, _)) => {
                self.parts.iter().flatten().next().map(|along| (along, None)).or(main)
            }
            _ => main,
        }
    }
}

impl Says {
    fn speaker(&mut self, speaker: usize) -> &mut Speaker {
        if self.speakers.len() <= speaker {
            self.speakers.resize_with(speaker + 1, Speaker::default);
        }
        &mut self.speakers[speaker]
    }

    /// The place of the first speaker that stands anywhere.
    fn current(&self) -> Option<(&Along, Option<u64>)> {
        self.speakers.iter().find_map(Speaker::current)
    }
}

impl Stop {
    /// A stop that is never told: of what runs to its end once begun, as a keep-warm ping does.
    pub(crate) fn never() -> Stop {
        Stop::new(watch::channel(false).1)
    }

    /// A stop that is told when this is set: of what runs until whoever asked it has given it up, as a fork does.
    pub(crate) fn told_by(told: watch::Receiver<bool>) -> Stop {
        Stop::new(told)
    }

    fn new(told: watch::Receiver<bool>) -> Stop {
        Stop {
            told,
            settled: None,
            read_retry: None,
            search_retry: None,
            keeps: Arc::default(),
            found_only: false,
            failed_whole: Arc::default(),
            dropping: Arc::default(),
            measuring: Mutex::default(),
            saying: None,
            says: Arc::default(),
            speaker: 0,
            workflow_call: None,
            check_round: None,
            check_source: None,
            check_records: None,
            restored_check_dispatches: Arc::default(),
            hosting: None,
            test_time: None,
            suites: Suites::default(),
            workflow_times: Arc::default(),
            fast_medians: Arc::default(),
            fast_usual: Arc::default(),
            queue_lines: Arc::default(),
            known_tests: Arc::default(),
            early: None,
            follows: Arc::default(),
            ran: Arc::default(),
            awaited: Arc::default(),
            cancellations: Arc::default(),
            prefixes: None,
            observes_prefixes: false,
            prefix_dispatches: Arc::default(),
            red_on_main: Vec::new(),
            red_checks_on_main: Vec::new(),
            known_on_main: Vec::new(),
            began: None,
            built_on: None,
            machine_faults: Vec::new(),
            turns_without_end: Vec::new(),
            ended_turns: Vec::new(),
            measurement: None,
            clock: Clock::new(),
            read_notes: Arc::default(),
        }
    }

    /// The stop of one of several judgments of a lot's search that go on together, the one for the commit at `place`:
    /// told as this one is, and also once `settled` says the search has its answer ([`Stop::search_settled`]); saying
    /// to the same listeners, with where it stands, the notes of what it read and the runs it asked for its own, so that
    /// one that ends leaves the others' places said, no verdict takes another's notes, and a step the search stops
    /// cancels only its own runs.
    pub(crate) fn probe(&self, place: usize, settled: watch::Receiver<bool>) -> Stop {
        let mut stop = self.share();
        stop.settled = Some(settled);
        stop.speaker = place + 1;
        stop.ran = Arc::default();
        stop.observes_prefixes = false;
        stop.read_notes = Arc::default();
        stop
    }

    fn share(&self) -> Stop {
        Stop {
            told: self.told.clone(),
            settled: self.settled.clone(),
            read_retry: self.read_retry.clone(),
            search_retry: self.search_retry.clone(),
            keeps: self.keeps.clone(),
            found_only: self.found_only,
            failed_whole: self.failed_whole.clone(),
            dropping: self.dropping.clone(),
            measuring: Mutex::default(),
            saying: self.saying.clone(),
            says: self.says.clone(),
            speaker: self.speaker,
            hosting: self.hosting.clone(),
            workflow_call: self.workflow_call.clone(),
            check_round: self.check_round,
            check_source: self.check_source.clone(),
            check_records: self.check_records.clone(),
            restored_check_dispatches: self.restored_check_dispatches.clone(),
            test_time: self.test_time,
            suites: self.suites.clone(),
            workflow_times: self.workflow_times.clone(),
            fast_medians: self.fast_medians.clone(),
            fast_usual: self.fast_usual.clone(),
            queue_lines: self.queue_lines.clone(),
            known_tests: self.known_tests.clone(),
            early: self.early.clone(),
            follows: self.follows.clone(),
            ran: self.ran.clone(),
            awaited: self.awaited.clone(),
            cancellations: self.cancellations.clone(),
            prefixes: self.prefixes.clone(),
            observes_prefixes: self.observes_prefixes,
            prefix_dispatches: self.prefix_dispatches.clone(),
            red_on_main: self.red_on_main.clone(),
            red_checks_on_main: self.red_checks_on_main.clone(),
            known_on_main: self.known_on_main.clone(),
            began: self.began,
            built_on: self.built_on.clone(),
            machine_faults: self.machine_faults.clone(),
            turns_without_end: self.turns_without_end.clone(),
            ended_turns: self.ended_turns.clone(),
            measurement: self.measurement.clone(),
            clock: self.clock.clone(),
            read_notes: self.read_notes.clone(),
        }
    }

    /// A merge check can end its waits for a retry. It still shares the round's dispatch and cancellation records.
    pub(crate) fn interruptible_reads(&self) -> Stop {
        let mut stop = self.share();
        stop.read_retry = Some(watch::channel(None).0);
        stop
    }

    pub(crate) fn retry_known_read(&self, failed: crate::host::Failed) -> crate::host::Failed {
        let passing = failed.retry_known_read(self.records_check_ci());
        if passing.is_known_read_retry()
            && !self.was_told()
            && let Some(retry) = &self.read_retry
        {
            retry.send_if_modified(|reason| {
                if reason.is_some() {
                    return false;
                }
                *reason = Some(passing.clone());
                true
            });
        }
        passing
    }

    pub(crate) fn read_retry(&self) -> Option<crate::host::Failed> {
        self.read_retry.as_ref()?.borrow().clone()
    }

    pub(crate) fn retry_search_on(mut self, retry: watch::Receiver<bool>) -> Stop {
        self.search_retry = Some(retry);
        self
    }

    /// The stop of a check's own work beside its verdict, told once `settled` says the verdict has arrived.
    pub(crate) fn beside(&self, settled: watch::Receiver<bool>) -> Stop {
        let mut stop = self.probe(0, settled);
        stop.saying = None;
        stop
    }

    pub(crate) fn watch_prefixes(&mut self, checks: Arc<crate::host::prefix::Checks>, observes: bool) {
        self.prefixes = Some(checks);
        self.observes_prefixes = observes;
    }

    pub(crate) fn prefixes(&self) -> Option<&crate::host::prefix::Checks> {
        self.prefixes.as_deref()
    }

    pub(crate) fn observes_prefixes(&self) -> bool {
        self.observes_prefixes
    }

    /// These sends belong to this round even while the formal result is still being decided.
    pub(crate) fn prefix_sender(&self, settled: watch::Receiver<bool>) -> Stop {
        let mut sender = self.beside(settled);
        sender.ran = self.ran.clone();
        sender
    }

    pub(crate) fn note_prefix_dispatch(&self, asking: crate::host::EarlyRun, dispatch: PrefixDispatch) {
        self.prefix_dispatches.calls().insert(asking, dispatch);
    }

    pub(crate) fn prefix_history(&self) -> Vec<work::PrefixCompletion> {
        self.prefix_dispatches
            .calls()
            .values()
            .map(|dispatch| dispatch.lot.clone())
            .collect()
    }

    pub(crate) fn prefix_calls(&self) -> Vec<(crate::host::EarlyRun, PrefixDispatch)> {
        self.prefix_dispatches
            .calls()
            .iter()
            .map(|(call, dispatch)| (call.clone(), dispatch.clone()))
            .collect()
    }

    pub(crate) fn adopt_prefix_call(&self, run: &crate::host::EarlyRun) {
        if let Some(intent) = self.prefix_dispatches.calls().get_mut(run) {
            intent.adopted = true;
        }
    }

    pub(crate) fn is_prefix_call(&self, run: &crate::host::EarlyRun) -> bool {
        self.prefix_dispatches.calls().contains_key(run)
    }

    pub(crate) fn retire_prefix_call(&self, run: &crate::host::EarlyRun) {
        if let Some(intent) = self.prefix_dispatches.calls().get_mut(run) {
            intent.retired = true;
        }
    }

    pub(crate) fn prefix_call_retired(&self, run: &crate::host::EarlyRun) -> bool {
        self.prefix_dispatches
            .calls()
            .get(run)
            .is_some_and(|intent| intent.retired)
    }

    pub(crate) fn prefix_reply(&self, run: &crate::host::EarlyRun) -> Option<watch::Receiver<bool>> {
        self.prefix_dispatches
            .calls()
            .get(run)?
            .pending
            .clone()
            .filter(|reply| reply.has_changed().is_ok())
    }

    /// Follows workflows belonging to a check before the work's turn, without taking ownership.
    pub(crate) fn following(&self, settled: watch::Receiver<bool>) -> Stop {
        let mut stop = self.beside(settled);
        // Following another check must not change which dispatches of the whole check await listing.
        stop.awaited = Arc::default();
        stop.found_only = true;
        stop
    }

    /// What says whether the runs asked for are kept as the round is told to stop, another reading them.
    pub(crate) fn keeper(&self) -> Arc<AtomicBool> {
        self.keeps.clone()
    }

    /// Whether the runs this stop asked for are cancelled where it ends without its verdict: it was told to stop and
    /// nothing else reads them.
    pub(crate) fn cancels_runs(&self) -> bool {
        self.search_settled() || (*self.told.borrow() && !self.keeps.load(Ordering::SeqCst))
    }

    /// Whether only runs already asked for are waited for, none asked for anew.
    pub(crate) fn found_only(&self) -> bool {
        self.found_only
    }

    /// Has the stop also told once `settled` is set, the round's answer being had without what it waits for.
    pub(crate) fn settled_by(&mut self, settled: watch::Receiver<bool>) {
        self.settled = Some(settled);
    }

    /// Has the whole check of a lot's last commit, where it fails, set `flag`.
    pub(crate) fn tells_failed(&mut self, flag: Arc<AtomicBool>) {
        self.failed_whole = flag;
    }

    /// Says the whole check of the lot's last commit failed, before any search for the work that fails it.
    pub(crate) fn note_failed_whole(&self) {
        self.failed_whole.store(true, Ordering::SeqCst);
    }

    /// The cancels of the call's measurements.
    pub(crate) fn dropping(mut self, dropping: Arc<Dropping>) -> Stop {
        self.dropping = dropping;
        self
    }

    fn measuring_now(&self) -> MutexGuard<'_, Option<usize>> {
        // default: a poisoned lock is taken as it is, as each change is one assignment.
        self.measuring.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Says which measurement of the call is carried out now; none once it is done, after which it takes no cancel.
    pub(crate) fn measure(&self, place: Option<usize>) {
        let was = std::mem::replace(&mut *self.measuring_now(), place);
        if let (Some(was), None) = (was, place) {
            self.dropping.finish(was);
        }
    }

    /// The cancel of the measurement carried out now, where there is one.
    pub(crate) fn measure_dropped(&self) -> Option<Dropped> {
        self.dropping.dropped((*self.measuring_now())?)
    }

    /// Comes once the measurement carried out now is cancelled; never, where none is carried out.
    pub(crate) async fn until_dropped(&self) {
        let place = *self.measuring_now();
        match place {
            Some(place) => self.dropping.until_dropped(place).await,
            None => std::future::pending().await,
        }
    }

    /// Keeps a note of something read, once however often it is read.
    pub(crate) fn note_read(&self, note: String) {
        // default: each change of the notes is one push, so they stay whole whatever panicked while they were held.
        let mut notes = self.read_notes.lock().unwrap_or_else(PoisonError::into_inner);
        if !notes.contains(&note) {
            notes.push(note);
        }
    }

    /// The notes kept of what was read, which are then kept no longer.
    pub(crate) fn take_read_notes(&self) -> Vec<String> {
        // default: as in `note_read`.
        std::mem::take(&mut *self.read_notes.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The clock of what is carried out, shared with it.
    pub(crate) fn clock(&self) -> Clock {
        self.clock.clone()
    }

    pub(crate) fn measurements(mut self, live: Option<MeasurementWatch>, paused: bool) -> Stop {
        self.measurement = live.or_else(|| paused.then(|| MeasurementWatch::fixed(paused)));
        self
    }

    pub(crate) fn measurement(&self) -> Option<MeasurementWatch> {
        self.measurement.clone()
    }

    /// Waits for a fresh slice to become eligible, or for its call to be stopped.
    pub(crate) async fn can_measure(&self) -> bool {
        let Some(mut status) = self.measurement() else {
            return true;
        };
        if !status.receiver.borrow().paused {
            return !self.was_told();
        }
        self.say(Some(Along::WaitingForResume));
        let ready = tokio::select! {
            biased;
            () = self.told() => false,
            () = async {
                if status.receiver.wait_for(|status| !status.paused).await.is_err() {
                    std::future::pending::<()>().await;
                }
            } => true,
        };
        self.say(None);
        ready
    }

    /// Waits for `wait`, what is carried out waiting meanwhile for the other works of its lot or for the project's
    /// repository: its clock does not run.
    pub(crate) async fn waiting<T>(&self, wait: impl std::future::Future<Output = T>) -> T {
        self.clock.ticking().since = Some(tokio::time::Instant::now());
        let waited = wait.await;
        let mut ticking = self.clock.ticking();
        if let Some(since) = ticking.since.take() {
            ticking.waited += tokio::time::Instant::now() - since;
        }
        waited
    }

    /// The stop, through which where it stands is said this way.
    pub(crate) fn saying(mut self, saying: Saying) -> Stop {
        self.saying = Some(saying);
        self
    }

    /// The stop, through which what the host found of the work is said this way.
    pub(crate) fn hosting(mut self, hosting: Hosting) -> Stop {
        self.hosting = Some(hosting);
        self
    }

    /// The stop, which gives the host how long one test may run before it is stopped.
    pub(crate) fn test_time(mut self, test_time: Option<f64>) -> Stop {
        self.test_time = test_time;
        self
    }

    /// The stop, which gives the host the merged checks of the work's project by machine.
    pub(crate) fn suites(mut self, suites: Suites) -> Stop {
        self.suites = suites;
        self
    }

    /// The stop, which gives the host how long each workflow of the work's project usually takes, in milliseconds.
    pub(crate) fn workflow_times(mut self, times: Arc<BTreeMap<String, u64>>) -> Stop {
        self.workflow_times = times;
        self
    }

    /// How long each workflow of the work's project usually takes, in milliseconds, by its file.
    pub(crate) fn usual_workflow_times(&self) -> &BTreeMap<String, u64> {
        &self.workflow_times
    }

    /// The merged checks of the work's project by machine.
    pub(crate) fn merged_suites(&self) -> &Suites {
        &self.suites
    }

    /// The stop, which gives the host the median of each test's times in the project's earlier fast runs.
    pub(crate) fn fast_medians(mut self, fast_medians: Arc<BTreeMap<String, f64>>) -> Stop {
        self.fast_medians = fast_medians;
        self
    }

    /// The stop, which gives the host what the project's earlier fast requests usually take and how long a wait for a
    /// runner of each machine may be before it is past its line.
    pub(crate) fn fast_usual(mut self, usual: Arc<FastUsual>, queue_lines: Arc<BTreeMap<String, u64>>) -> Stop {
        self.fast_usual = usual;
        self.queue_lines = queue_lines;
        self
    }

    /// What the project's earlier fast requests usually take.
    pub(crate) fn usual(&self) -> &FastUsual {
        &self.fast_usual
    }

    /// How long a wait for a runner of the machine may be, in milliseconds, before it is past the line of the machine's
    /// worst waits of earlier hours; none where the machine has none.
    pub(crate) fn queue_line(&self, machine: &str) -> Option<u64> {
        self.queue_lines.get(machine).copied()
    }

    /// The stop, which gives the host what the work's latest early run is of.
    pub(crate) fn set_early(&mut self, early: Option<crate::host::Early>) {
        self.early = early.map(Arc::new);
    }

    pub(crate) fn early(&self) -> Option<Arc<crate::host::Early>> {
        self.early.clone()
    }

    pub(crate) fn set_follows(&mut self, runs: Vec<crate::host::EarlyRun>) {
        self.follows = Arc::new(Mutex::new(runs));
    }

    /// The early run of the workflow that the check waits for, where there is one.
    pub(crate) fn follows(&self, workflow: &str) -> Option<crate::host::EarlyRun> {
        // default: a poisoned lock is taken as it is, since each change to the list is one assignment or `retain`.
        let follows = self.follows.lock().unwrap_or_else(PoisonError::into_inner);
        follows.iter().find(|run| run.workflow == workflow).cloned()
    }

    /// Ends the wait for the early run of the workflow, so that no later run of the workflow that the round asks for
    /// waits for it again.
    pub(crate) fn followed(&self, workflow: &str) {
        // default: a poisoned lock is taken as it is, since each change to the list is one assignment or `retain`.
        let mut follows = self.follows.lock().unwrap_or_else(PoisonError::into_inner);
        follows.retain(|run| run.workflow != workflow);
    }

    /// Notes a run of the workflow the round asked for, or found again, by the value of its call.
    pub(crate) fn note_run(&self, workflow: &str, call: &str) {
        let run = crate::host::EarlyRun {
            workflow: workflow.to_string(),
            call: call.to_string(),
        };
        // default: a poisoned lock is taken as it is, since each change to the list is one push.
        let mut ran = self.ran.lock().unwrap_or_else(PoisonError::into_inner);
        if !ran.contains(&run) {
            ran.push(run);
        }
    }

    /// Notes a run just asked for ([`Stop::note_run`]), which no look has listed yet.
    pub(crate) fn note_asked(&self, workflow: &str, call: &str) {
        self.note_dispatch(workflow, call, DispatchTime::default(), None);
    }

    pub(crate) fn note_dispatch(&self, workflow: &str, call: &str, time: DispatchTime, runner: Option<&str>) {
        self.note_run(workflow, call);
        let run = crate::host::EarlyRun {
            workflow: workflow.to_string(),
            call: call.to_string(),
        };
        if let Some(runner) = runner {
            self.cancellations()
                .dispatch_runners
                .insert(run.clone(), runner.to_string());
        }
        // default: a poisoned lock is taken as it is, since a dispatch time is inserted as one entry.
        let mut awaited = self.awaited.lock().unwrap_or_else(PoisonError::into_inner);
        awaited.entry(run).or_insert(time);
    }

    pub(crate) fn begin_dispatch(
        &self,
        workflow: &str,
        call: &str,
        time: DispatchTime,
        runner: Option<&str>,
        commit: Option<&str>,
    ) {
        let run = crate::host::EarlyRun {
            workflow: workflow.into(),
            call: call.into(),
        };
        {
            let mut kept = self.cancellations();
            kept.dispatch_runs.remove(&run);
            kept.dispatch_runners.remove(&run);
            kept.dispatch_commits.remove(&run);
            if let Some(commit) = commit {
                kept.dispatch_commits.insert(run.clone(), commit.to_string());
            }
        }
        self.note_listed(workflow, call);
        self.note_dispatch(workflow, call, time, runner);
    }

    pub(crate) fn dispatch_commit(&self, run: &crate::host::EarlyRun) -> Option<String> {
        self.cancellations().dispatch_commits.get(run).cloned()
    }

    pub(crate) fn set_check_source(&mut self, source: &str) {
        if self.records_check_ci() {
            self.check_source = Some(Arc::from(source));
        }
    }

    pub(crate) fn check_source(&self) -> Option<&str> {
        self.check_source.as_deref()
    }

    pub(crate) fn indexed_check_ci(
        mut self,
        run: RunId,
        round: usize,
        cell: decide::CellId,
        records: Arc<work::Work>,
    ) -> Self {
        self.check_round = Some((run, round));
        for place in records.check_recovery.startup(run) {
            if let Some(entry) = records.check_ci.get(&(place.run, place.at)) {
                self.restore_check_operation(entry, &records);
            }
        }
        self.check_records = Some((cell, records));
        self
    }

    pub(crate) fn recover_predecessor(&self, run: RunId) {
        self.cancellations().predecessor = Some(run);
    }

    pub(crate) fn recovery_predecessor(&self) -> Option<RunId> {
        self.cancellations().predecessor
    }

    pub(crate) fn restore_dispatch_exclusions(&self, workflow: &str, call: &str) {
        if let Some((run, _, records)) = self.formal_check() {
            let ids = records
                .check_recovery
                .ids_before_dispatch(run, workflow, call)
                .collect();
            self.note_run_ids(workflow, call, ids);
        }
    }

    pub(crate) fn restore_check_dispatch(&self, owner: RunId, place: work::CheckCiPlace, records: &work::Work) {
        let mut restored = self
            .restored_check_dispatches
            .lock()
            // default: completed restorations remain recorded if a panic poisons the mutex.
            .unwrap_or_else(PoisonError::into_inner);
        if restored.contains(&place.at) {
            return;
        }
        if let Some(entry) = records.check_ci.get(&(place.run, place.at))
            && let work::CheckCiOperation::Dispatch { workflow, call, .. } = &entry.operation
            && let Some((current, _)) = self.check_round
        {
            self.note_run_ids(
                workflow,
                call,
                records.check_recovery.excluded_ids(owner, place).collect(),
            );
            let asking = crate::host::EarlyRun {
                workflow: workflow.clone(),
                call: call.clone(),
            };
            let mut kept = self.cancellations();
            if place.run != current {
                kept.adopted_dispatches.insert(asking.clone());
                if owner == current {
                    kept.claimed_dispatches.insert(asking);
                }
            }
        }
        for place in std::iter::once(place).chain(records.check_recovery.updates(owner, place)) {
            if let Some(entry) = records.check_ci.get(&(place.run, place.at)) {
                self.restore_check_operation(entry, records);
            }
        }
        restored.insert(place.at);
        // default: the recovered run list remains intact if a previous writer panicked.
        let mut ran = self.ran.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = self.cancellations();
        ran.retain(|run| !kept.adopted_dispatches.contains(run) || kept.claimed_dispatches.contains(run));
    }

    pub(crate) fn restore_flat_workflow(&self, workflow: &str) {
        if let Some((run, _, records)) = self.formal_check() {
            let _restoring = self
                .restored_check_dispatches
                .lock()
                // default: completed restorations remain recorded if a panic poisons the mutex.
                .unwrap_or_else(PoisonError::into_inner);
            if self.cancellations().restored_flat_workflows.insert(workflow.into()) {
                let operations: Vec<_> = records.check_recovery.flat_workflow(run, workflow).collect();
                self.restore_adopted(&operations, records);
            }
        }
    }

    pub(crate) fn restore_cleanup_page(
        &self,
        pending: bool,
        after: &mut decide::Seq,
        limit: usize,
        live: &BTreeSet<crate::host::EarlyRun>,
    ) -> Option<Vec<crate::host::EarlyRun>> {
        let (run, _, records) = self.formal_check()?;
        let mut places = records
            .check_recovery
            .cleanup_page(run, pending, *after, limit)
            .peekable();
        places.peek()?;
        let mut runs = Vec::new();
        for place in places {
            *after = place.at;
            if let Some(entry) = records.check_ci.get(&(place.run, place.at))
                && let work::CheckCiOperation::Dispatch { workflow, call, .. } = &entry.operation
            {
                let asking = crate::host::EarlyRun {
                    workflow: workflow.clone(),
                    call: call.clone(),
                };
                if !live.contains(&asking) {
                    self.restore_check_dispatch(run, place, records);
                    runs.push(asking);
                }
            }
        }
        Some(runs)
    }

    pub(crate) fn needs_cleanup(&self, run: &crate::host::EarlyRun) -> bool {
        if self.dispatch_retired(run) {
            return false;
        }
        let kept = self.cancellations();
        kept.dispatch_runs.get(run).is_none_or(|id| {
            // default: without a rerun, the binding owns attempt one.
            let attempt = kept.rerun_attempts.get(id).copied().unwrap_or(1);
            !kept.terminal_dispatches.contains(&(*id, attempt))
        })
    }

    pub(crate) async fn keep_terminal_dispatch(
        &self,
        run: &crate::host::EarlyRun,
        id: u64,
        attempt: u64,
    ) -> Result<(), crate::host::Failed> {
        if self.formal_check().is_some()
            && self.dispatch_run(run).is_some_and(|bound| bound.id == id)
            && self.needs_cleanup(run)
            // default: without a rerun, only the first attempt belongs to this binding.
            && self.expected_rerun_attempt(id).unwrap_or(1) == attempt
        {
            self.keep_check_ci(work::CheckCiOperation::Ended { id, attempt })
                .await?;
            self.cancellations().terminal_dispatches.insert((id, attempt));
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn restore_check_cleanup(&self) {
        if let Some((run, _, records)) = self.formal_check() {
            for workflow in records.check_recovery.flat_workflows(run) {
                self.restore_flat_workflow(workflow);
            }
            for place in records.check_recovery.dispatches(run) {
                self.restore_check_dispatch(run, place, records);
            }
        }
    }

    pub(crate) fn formal_check(&self) -> Option<(RunId, &decide::CellId, &Arc<work::Work>)> {
        let (cell, records) = self.check_records.as_ref()?;
        Some((self.check_round?.0, cell, records))
    }

    pub(crate) fn prepare_dispatch(&self, run: crate::host::EarlyRun, request: work::CheckCiRequest) {
        self.cancellations().prepared_dispatches.insert(run, request);
    }

    pub(crate) fn dispatch_request(&self, run: &crate::host::EarlyRun) -> Option<work::CheckCiRequest> {
        self.cancellations().prepared_dispatches.get(run).cloned()
    }

    pub(crate) fn note_dispatch_evidence(&self, workflow: &str, call: &str, evidence: work::CheckCiDispatch) {
        let run = crate::host::EarlyRun {
            workflow: workflow.into(),
            call: call.into(),
        };
        let mut kept = self.cancellations();
        if let Some(request) = &evidence.request {
            kept.prepared_dispatches.insert(run.clone(), request.clone());
        }
        kept.dispatch_evidence.insert(run, evidence);
    }

    #[cfg(test)]
    pub(crate) fn note_legacy_lookup_page(&self, page: LegacyLookupPage) {
        self.cancellations().legacy_lookup_pages.push(page);
    }

    #[cfg(test)]
    pub(crate) fn legacy_lookup_pages(&self) -> Vec<LegacyLookupPage> {
        self.cancellations().legacy_lookup_pages.clone()
    }

    #[cfg(test)]
    pub(crate) fn restored_dispatch_count(&self) -> usize {
        self.cancellations().dispatch_evidence.len()
    }

    pub(crate) fn check_dispatches(&self, workflow: &str) -> Vec<(String, String, work::CheckCiDispatch, bool)> {
        let kept = self.cancellations();
        let mut operations: Vec<_> = kept
            .dispatch_evidence
            .iter()
            .filter_map(|(run, evidence)| {
                if run.workflow != workflow || kept.retired_dispatches.contains(run) {
                    return None;
                }
                Some((
                    kept.dispatch_order.get(run).copied(),
                    (
                        run.call.clone(),
                        kept.dispatch_runners.get(run)?.clone(),
                        evidence.clone(),
                        kept.adopted_dispatches.contains(run),
                    ),
                ))
            })
            .collect();
        operations.sort_by_key(|(place, _)| *place);
        operations.into_iter().map(|(_, operation)| operation).collect()
    }

    pub(crate) fn adopted_dispatch(&self, run: &crate::host::EarlyRun) -> bool {
        self.cancellations().adopted_dispatches.contains(run)
    }

    pub(crate) fn claimed_dispatch(&self, run: &crate::host::EarlyRun) -> bool {
        self.cancellations().claimed_dispatches.contains(run)
    }

    pub(crate) async fn claim_dispatch(&self, run: &crate::host::EarlyRun) -> Result<(), crate::host::Failed> {
        if self.adopted_dispatch(run) && !self.claimed_dispatch(run) {
            self.keep_check_ci(work::CheckCiOperation::Claim {
                workflow: run.workflow.clone(),
                call: run.call.clone(),
            })
            .await?;
            self.cancellations().claimed_dispatches.insert(run.clone());
            self.note_run(&run.workflow, &run.call);
        }
        Ok(())
    }

    pub(crate) async fn retire_dispatch(&self, run: &crate::host::EarlyRun) -> Result<(), crate::host::Failed> {
        self.keep_check_ci(work::CheckCiOperation::Retire {
            workflow: run.workflow.clone(),
            call: run.call.clone(),
        })
        .await?;
        self.note_retired_dispatch(run);
        Ok(())
    }

    fn note_retired_dispatch(&self, run: &crate::host::EarlyRun) {
        let mut kept = self.cancellations();
        if kept.retired_dispatches.insert(run.clone())
            && !kept.adopted_dispatches.contains(run)
            && let Some(request) = kept.prepared_dispatches.get(run)
        {
            let key = (run.workflow.clone(), request.call.clone());
            *kept.retirement_counts.entry(key).or_default() += 1;
        }
    }

    pub(crate) fn dispatch_retired(&self, run: &crate::host::EarlyRun) -> bool {
        self.cancellations().retired_dispatches.contains(run)
            || self
                .formal_check()
                .is_some_and(|(owner, _, work)| work.check_recovery.retired(owner, &run.workflow, &run.call))
    }

    pub(crate) fn retired_check_dispatch_count(&self, workflow: &str, logical_call: &str) -> usize {
        let saved = self
            .formal_check()
            .and_then(|(run, _, work)| work.check_recovery.retirement_count(run, workflow, logical_call))
            // default: without a recorded retirement, no replacement has spent the budget.
            .unwrap_or(0);
        let kept = self.cancellations();
        let current = kept
            .retirement_counts
            .get(&(workflow.to_owned(), logical_call.to_owned()))
            .copied()
            // default: no entry means this round has not retired a replacement for this request.
            .unwrap_or(0);
        saved + current
    }

    pub(crate) fn call_for_run(&self, workflow: &str, id: u64) -> Option<String> {
        self.cancellations()
            .dispatch_runs
            .iter()
            .find(|(asking, run)| asking.workflow == workflow && **run == id)
            .map(|(asking, _)| asking.call.clone())
    }

    pub(crate) fn dispatch_run(&self, run: &crate::host::EarlyRun) -> Option<work::CheckCiRun> {
        let kept = self.cancellations();
        let id = kept.dispatch_runs.get(run)?;
        kept.confirmed_runs.get(run)?.get(id).cloned()
    }

    /// Keeps cleanup from choosing a listing candidate while this process may still receive the receipt.
    pub(crate) fn sending_dispatch(&self, workflow: &str, call: &str) -> SendingDispatch<'_> {
        let run = crate::host::EarlyRun {
            workflow: workflow.into(),
            call: call.into(),
        };
        self.cancellations().sending_dispatches.insert(run.clone());
        SendingDispatch { stop: self, run }
    }

    pub(crate) fn dispatch_in_flight(&self, run: &crate::host::EarlyRun) -> bool {
        self.cancellations().sending_dispatches.contains(run)
    }

    pub(crate) fn confirmed_run(&self, run: &crate::host::EarlyRun, id: u64) -> Option<work::CheckCiRun> {
        self.cancellations().confirmed_runs.get(run)?.get(&id).cloned()
    }

    /// Applies both a new and a restored confirmation to the current unresolved dispatch.
    pub(crate) fn note_confirmation(&self, asking: &crate::host::EarlyRun, run: &work::CheckCiRun) {
        // default: a poisoned lock retains its own map, as for dispatch and listing.
        let mut awaited = self.awaited.lock().unwrap_or_else(PoisonError::into_inner);
        if !awaited.contains_key(asking) {
            return;
        }
        let mut kept = self.cancellations();
        let known = kept.listed_runs.entry(asking.clone()).or_default();
        if known.contains(&run.id) {
            return;
        }
        known.push(run.id);
        known.sort_unstable();
        kept.confirmed_runs
            .entry(asking.clone())
            .or_default()
            .insert(run.id, run.clone());
        kept.dispatch_runs.insert(asking.clone(), run.id);
        awaited.remove(asking);
    }

    pub(crate) fn dispatch_runner(&self, run: &crate::host::EarlyRun) -> Option<String> {
        self.cancellations().dispatch_runners.get(run).cloned()
    }

    /// A look has listed a run of the workflow by the value of its call.
    pub(crate) fn note_listed(&self, workflow: &str, call: &str) {
        // default: as in [`Stop::note_run`].
        let mut awaited = self.awaited.lock().unwrap_or_else(PoisonError::into_inner);
        awaited.retain(|run, _| run.workflow != workflow || run.call != call);
    }

    /// Whether the run was asked for and no look has listed it yet ([`Stop::note_asked`]).
    pub(crate) fn awaits_listing(&self, run: &crate::host::EarlyRun) -> bool {
        self.unlisted_dispatch(run).is_some()
    }

    pub(crate) fn unlisted_dispatch(&self, run: &crate::host::EarlyRun) -> Option<DispatchTime> {
        // default: as in [`Stop::note_run`].
        let awaited = self.awaited.lock().unwrap_or_else(PoisonError::into_inner);
        awaited.get(run).copied()
    }

    pub(crate) fn restore_dispatch_limit(&self, run: &crate::host::EarlyRun, limit: std::time::Duration) {
        // default: as in [`Stop::note_run`].
        let mut awaited = self.awaited.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(dispatch) = awaited.get_mut(run) {
            dispatch.limit.get_or_insert(limit);
        }
    }

    /// Notes as this stop's the runs that `step`, a probe of it, noted.
    pub(crate) fn take_ran(&self, step: &Stop) {
        for run in step.ran() {
            self.take_run(step, &run);
        }
    }

    /// Takes a probe's run along with whether GitHub still has to list it.
    pub(crate) fn take_run(&self, step: &Stop, run: &crate::host::EarlyRun) {
        if let Some(time) = step.unlisted_dispatch(run) {
            self.note_dispatch(&run.workflow, &run.call, time, step.dispatch_runner(run).as_deref());
        } else {
            self.note_run(&run.workflow, &run.call);
            self.note_listed(&run.workflow, &run.call);
        }
    }

    /// The runs noted ([`Stop::note_run`]).
    pub(crate) fn ran(&self) -> Vec<crate::host::EarlyRun> {
        // default: as in [`Stop::note_run`].
        self.ran.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Continues cancellation after a round is told to stop while sharing the requests and what GitHub listed.
    pub(crate) fn cleanup(&self) -> Stop {
        let mut cleanup = Stop::never();
        cleanup.hosting = self.hosting.clone();
        cleanup.check_round = self.check_round;
        cleanup.check_records = self.check_records.clone();
        cleanup.cancellations = self.cancellations.clone();
        cleanup.awaited = self.awaited.clone();
        cleanup.prefix_dispatches = self.prefix_dispatches.clone();
        cleanup
    }

    /// Restores the workflow operations owned by this run, including attempts from its earlier rounds.
    pub(crate) fn check_ci(mut self, run: RunId, round: usize, kept: &work::Work) -> Self {
        self.check_round = Some((run, round));
        for entry in kept.check_ci_of(run) {
            if let work::CheckCiOperation::Adopt { operations, .. } = &entry.operation {
                self.restore_adopted(operations, kept);
            } else {
                self.restore_check_operation(entry, kept);
            }
        }
        self
    }

    pub(crate) fn restore_adopted(&self, operations: &[work::CheckCiPlace], kept: &work::Work) {
        for place in operations {
            let Some(entry) = kept.check_ci.get(&(place.run, place.at)) else {
                continue;
            };
            if let work::CheckCiOperation::Dispatch { workflow, call, .. } = &entry.operation {
                self.cancellations().adopted_dispatches.insert(crate::host::EarlyRun {
                    workflow: workflow.clone(),
                    call: call.clone(),
                });
            }
            self.restore_check_operation(entry, kept);
        }
        // default: the recovered run list is kept as it stands if a writer panicked.
        let mut ran = self.ran.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = self.cancellations();
        ran.retain(|run| !kept.adopted_dispatches.contains(run) || kept.claimed_dispatches.contains(run));
    }

    fn restore_check_operation(&self, entry: &work::CheckCi, kept: &work::Work) {
        use work::CheckCiOperation::*;
        match &entry.operation {
            Basis(_) | Adopt { .. } | Handoff { .. } => {}
            Claim { workflow, call } => {
                self.cancellations().claimed_dispatches.insert(crate::host::EarlyRun {
                    workflow: workflow.clone(),
                    call: call.clone(),
                });
                self.note_run(workflow, call);
            }
            Retire { workflow, call } => {
                self.note_retired_dispatch(&crate::host::EarlyRun {
                    workflow: workflow.clone(),
                    call: call.clone(),
                });
            }
            Dispatch {
                workflow,
                call,
                commit,
                discovery_ms,
                runner,
                prefix_completion,
                evidence,
            } => {
                self.begin_dispatch(
                    workflow,
                    call,
                    DispatchTime {
                        at: kept.time_of(entry.at),
                        sent: None,
                        limit: discovery_ms.map(std::time::Duration::from_millis),
                    },
                    runner.as_deref(),
                    commit.as_deref(),
                );
                if let Some(evidence) = evidence {
                    self.note_dispatch_evidence(workflow, call, evidence.clone());
                    self.cancellations().dispatch_order.insert(
                        crate::host::EarlyRun {
                            workflow: workflow.clone(),
                            call: call.clone(),
                        },
                        entry.at,
                    );
                }
                if let Some(lot) = prefix_completion {
                    self.note_prefix_dispatch(
                        crate::host::EarlyRun {
                            workflow: workflow.clone(),
                            call: call.clone(),
                        },
                        PrefixDispatch {
                            lot: lot.clone(),
                            commit: commit.clone(),
                            runner: runner.clone(),
                            pending: None,
                            adopted: false,
                            retired: false,
                        },
                    );
                }
            }
            Listed {
                workflow,
                call,
                ids,
                confirmed,
            } => {
                self.note_run(workflow, call);
                if let Some(confirmed) = confirmed {
                    self.note_confirmation(
                        &crate::host::EarlyRun {
                            workflow: workflow.clone(),
                            call: call.clone(),
                        },
                        confirmed,
                    );
                } else {
                    self.note_listed(workflow, call);
                }
                self.note_run_ids(workflow, call, ids.clone());
            }
            DispatchReceipt { workflow, call, run } => self.note_confirmation(
                &crate::host::EarlyRun {
                    workflow: workflow.clone(),
                    call: call.clone(),
                },
                run,
            ),
            DispatchRefused { workflow, call } => self.forget_check_dispatch(workflow, call),
            Ended { id, attempt } => {
                self.cancellations().terminal_dispatches.insert((*id, *attempt));
            }
            Rerun { id, attempt } => self.expect_rerun_attempt(*id, *attempt),
            RerunAccepted { id, attempt } => self.accept_rerun(*id, *attempt),
            RerunRefused { id, attempt } => self.forget_rerun_attempt(*id, *attempt),
            Cancel {
                workflow,
                call,
                id,
                attempt,
                ..
            } => {
                self.begin_cancel(
                    (*id, *attempt),
                    &crate::host::EarlyRun {
                        workflow: workflow.clone(),
                        call: call.clone(),
                    },
                );
            }
            CancelReply { id, attempt, error, .. } => {
                let answer = match error {
                    Some(why) => Err(crate::host::Failed::passing(why.clone())),
                    None => Ok(()),
                };
                self.finish_cancel((*id, *attempt), answer);
            }
        }
    }

    pub(crate) async fn keep_check_ci(&self, operation: work::CheckCiOperation) -> Result<(), crate::host::Failed> {
        if let (Some((run, round)), Some(hosting)) = (self.check_round, &self.hosting)
            && !self.found_only
            && !hosting.keep_check_ci(run, round, operation).await
        {
            return Err(crate::host::Failed::passing(
                "The engine could not keep the merge check's workflow operation.",
            ));
        }
        Ok(())
    }

    pub(crate) fn records_check_ci(&self) -> bool {
        self.check_round.is_some() && !self.found_only
    }

    pub(crate) fn forget_check_dispatch(&self, workflow: &str, call: &str) {
        // default: as in [`Stop::note_run`].
        let mut ran = self.ran.lock().unwrap_or_else(PoisonError::into_inner);
        if self.listed_run_ids(workflow, call).is_empty() {
            ran.retain(|run| run.workflow != workflow || run.call != call);
        }
        self.note_listed(workflow, call);
        let asking = crate::host::EarlyRun {
            workflow: workflow.to_string(),
            call: call.to_string(),
        };
        let mut kept = self.cancellations();
        kept.dispatch_runners.remove(&asking);
        kept.dispatch_commits.remove(&asking);
        kept.dispatch_runs.remove(&asking);
        kept.dispatch_evidence.remove(&asking);
    }

    fn cancellations(&self) -> MutexGuard<'_, CheckCancellations> {
        // default: each write replaces one request or inserts one problem, so a poisoned lock retains its entries.
        self.cancellations.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Shares the attempt the host is following with cleanup if the run is listed without its attempt.
    pub(crate) fn expect_rerun_attempt(&self, run: u64, attempt: u64) {
        self.cancellations().rerun_attempts.insert(run, attempt);
    }

    pub(crate) fn expected_rerun_attempt(&self, run: u64) -> Option<u64> {
        self.cancellations().rerun_attempts.get(&run).copied()
    }

    pub(crate) fn accept_rerun(&self, run: u64, attempt: u64) {
        self.cancellations().accepted_reruns.insert((run, attempt));
    }

    pub(crate) fn accepted_rerun_attempt(&self, run: u64) -> Option<u64> {
        let kept = self.cancellations();
        let attempt = *kept.rerun_attempts.get(&run)?;
        kept.accepted_reruns.contains(&(run, attempt)).then_some(attempt)
    }

    pub(crate) fn unconfirmed_rerun(&self, run: u64) -> Option<u64> {
        let kept = self.cancellations();
        let attempt = *kept.rerun_attempts.get(&run)?;
        (!kept.accepted_reruns.contains(&(run, attempt))).then_some(attempt)
    }

    pub(crate) fn forget_rerun_attempt(&self, run: u64, attempt: u64) {
        let mut kept = self.cancellations();
        kept.accepted_reruns.remove(&(run, attempt));
        if kept.rerun_attempts.get(&run) == Some(&attempt) {
            kept.rerun_attempts.remove(&run);
        }
    }

    pub(crate) fn note_run_ids(&self, workflow: &str, call: &str, ids: Vec<u64>) {
        if self.records_check_ci() {
            let run = crate::host::EarlyRun {
                workflow: workflow.to_string(),
                call: call.to_string(),
            };
            let mut kept = self.cancellations();
            let listed = kept.listed_runs.entry(run).or_default();
            listed.extend(ids);
            listed.sort_unstable();
            listed.dedup();
        }
    }

    pub(crate) fn listed_run_ids(&self, workflow: &str, call: &str) -> Vec<u64> {
        let run = crate::host::EarlyRun {
            workflow: workflow.to_string(),
            call: call.to_string(),
        };
        // default: a workflow with no listing recorded has no known host ID.
        self.cancellations().listed_runs.get(&run).cloned().unwrap_or_default()
    }

    /// Records a request before sending it. Only the first cleanup that sees a particular run may send it.
    pub(crate) fn begin_cancel(&self, attempt: (u64, u64), run: &crate::host::EarlyRun) -> bool {
        let mut kept = self.cancellations();
        let std::collections::btree_map::Entry::Vacant(request) = kept.requests.entry(attempt) else {
            return false;
        };
        request.insert(CheckCancellation {
            run: run.clone(),
            answer: None,
            ended: false,
        });
        true
    }

    pub(crate) fn finish_cancel(&self, attempt: (u64, u64), answer: Result<(), crate::host::Failed>) {
        if let Some(kept) = self.cancellations().requests.get_mut(&attempt) {
            kept.answer = Some(answer);
        }
    }

    pub(crate) fn cancel_was_accepted(&self, attempt: (u64, u64), run: &crate::host::EarlyRun) -> bool {
        self.cancellations()
            .requests
            .get(&attempt)
            .is_some_and(|kept| &kept.run == run && matches!(kept.answer, Some(Ok(()))))
    }

    pub(crate) fn note_cancel_ended(&self, attempt: (u64, u64)) {
        if let Some(kept) = self.cancellations().requests.get_mut(&attempt) {
            kept.ended = true;
        }
    }

    pub(crate) fn note_cancel_lookup_failed(&self, run: &crate::host::EarlyRun, why: &str) {
        self.cancellations().look_failures.insert(run.clone(), why.to_string());
    }

    pub(crate) fn note_cancel_lookup_read(&self, run: &crate::host::EarlyRun) {
        self.cancellations().look_failures.remove(run);
    }

    pub(crate) fn note_cancel_id_lookup(
        &self,
        run: &crate::host::EarlyRun,
        id: u64,
        failure: Option<crate::host::Failed>,
    ) {
        let mut kept = self.cancellations();
        let key = (run.clone(), id);
        if let Some(failure) = failure {
            kept.id_look_failures.insert(key, failure);
        } else {
            kept.id_look_failures.remove(&key);
        }
    }

    pub(crate) fn cancel_id_lookup_problem(
        &self,
        run: &crate::host::EarlyRun,
        id: Option<u64>,
    ) -> Option<crate::host::Failed> {
        let (first, last) = match id {
            Some(id) => (id, id),
            None => (0, u64::MAX),
        };
        self.cancellations()
            .id_look_failures
            .range((run.clone(), first)..=(run.clone(), last))
            .next()
            .map(|((_, id), failure)| {
                failure
                    .clone()
                    .said(|why| format!("Could not read GitHub run {id}: {why}"))
            })
    }

    /// What was unresolved when the round ends, including a request interrupted before a reply was received.
    pub(crate) fn cancellation_problems(&self) -> Vec<String> {
        let kept = self.cancellations();
        let requests =
            kept.requests
                .iter()
                .filter(|(_, request)| !request.ended)
                .filter_map(|((id, attempt), request)| {
                    let why = match &request.answer {
                        Some(Ok(())) => return None,
                        Some(Err(failed)) => failed.why.as_str(),
                        None => "no reply to the cancellation request",
                    };
                    let run = &request.run;
                    Some(format!(
                        "{} ({}, GitHub run {id}, attempt {attempt}): {why}",
                        run.workflow, run.call
                    ))
                });
        kept.look_failures
            .iter()
            .map(|(run, why)| format!("{} ({}): {why}", run.workflow, run.call))
            .chain(kept.id_look_failures.iter().map(|((run, id), why)| {
                format!(
                    "{} ({}, GitHub run {id}): cancellation could not be confirmed: {why}",
                    run.workflow, run.call
                )
            }))
            .chain(requests)
            .collect()
    }

    /// The stop, which gives the host the tests the project's merged checks have.
    pub(crate) fn known_tests(mut self, known_tests: Arc<BTreeSet<NamedTest>>) -> Stop {
        self.known_tests = known_tests;
        self
    }

    /// Whether a test of this unit and this name is not one the check before a merge judges by the limit for a new
    /// test: the merged checks of the work's project have it, or it was red for its time at the latest reading of it on
    /// the head of main `head`, when the round began (judged over the limit in three readings, and no reading since took
    /// the limit or less), so that it is already slow on main's head, however it reached main. A test a reading there
    /// ran within the limit is still judged: a work that makes it slow fails.
    pub(crate) fn is_known(&self, head: &str, unit: &str, name: &str) -> bool {
        self.known_tests.contains(&NamedTest::of(unit, name))
            || self
                .known_on(head)
                .is_some_and(|known| known.over_limit.contains(&(unit.to_string(), name.to_string())))
    }

    /// The median of a test's times in the project's earlier fast runs, in milliseconds; none where no fast run timed
    /// it.
    pub(crate) fn fast_median(&self, test: &str) -> Option<f64> {
        self.fast_medians.get(test).copied()
    }

    /// The stop, which gives the host the time what is carried out began, as the work's records say it.
    pub(crate) fn began(mut self, began: Option<work::Time>) -> Stop {
        self.began = began;
        self
    }

    /// When what is carried out began, as the work's records say it; none where they do not.
    pub(crate) fn began_at(&self) -> Option<work::Time> {
        self.began
    }

    /// The stop, which gives the host the machine of the work's latest run of the project's CI, which the host places
    /// the next run by.
    pub(crate) fn built_on_machine(mut self, built_on: Option<String>) -> Stop {
        self.built_on = built_on;
        self
    }

    /// The machine of the work's latest run of the project's CI, where the work's build is kept unless it is GitHub's
    /// own.
    pub(crate) fn built_on(&self) -> Option<&str> {
        self.built_on.as_deref()
    }

    /// The stop, which gives the host the measurements that are refused a machine.
    pub(crate) fn machine_faults(mut self, machine_faults: Vec<NotPlaced>) -> Stop {
        self.machine_faults = machine_faults;
        self
    }

    /// The measurements that are refused a machine, by the step that failed there for several works.
    pub(crate) fn refused_machines(&self) -> &[NotPlaced] {
        &self.machine_faults
    }

    /// The stop, which gives the host the turns that measurements of its call took and no end was kept for.
    pub(crate) fn turns_without_end(mut self, turns: Vec<store::TurnTaken>) -> Stop {
        self.turns_without_end = turns;
        self
    }

    pub(crate) fn ended_turns(mut self, turns: Vec<store::MachineHold>) -> Stop {
        self.ended_turns = turns;
        self
    }

    pub(crate) fn slice_holds<'a>(
        &'a self,
        asking: &'a str,
        measure: &'a str,
        again: u32,
    ) -> impl Iterator<Item = &'a store::MachineHold> + Clone {
        self.ended_turns
            .iter()
            .filter(move |hold| hold.asking == asking && hold.measure == measure && hold.again == again)
    }

    pub(crate) fn slice_turns<'a>(
        &'a self,
        asking: &'a str,
        measure: &'a str,
        again: u32,
    ) -> impl Iterator<Item = &'a store::TurnTaken> {
        self.turns_without_end
            .iter()
            .filter(move |turn| turn.asking == asking && turn.measure == measure && turn.again == again)
    }

    /// The turns the stop was given, as they were given, for the tests to read what reached the host.
    #[cfg(test)]
    pub(crate) fn turns_given(&self) -> &[store::TurnTaken] {
        &self.turns_without_end
    }

    /// The latest turn taken for the slice, and no end kept for, of the measurement's entry under this asking: the one
    /// a run of the slice found on the machine again takes as its own. None where the engine kept none.
    pub(crate) fn turn_lost(
        &self,
        asking: &str,
        measure: &str,
        again: u32,
        slice: u32,
        machine: &str,
    ) -> Option<&store::TurnTaken> {
        self.turns_without_end
            .iter()
            .filter(|turn| {
                turn.asking == asking
                    && turn.measure == measure
                    && turn.again == again
                    && turn.slice == Some(slice)
                    && turn.machine == machine
            })
            .max_by_key(|turn| (turn.asked, turn.visit))
    }

    /// The stop, which gives the host the tests that are red on the main of the work's project.
    pub(crate) fn red_on_main(mut self, red: Vec<RedTest>) -> Stop {
        self.red_on_main = red;
        self
    }

    /// The tests that are red on the main of the work's project.
    pub(crate) fn red_tests(&self) -> &[RedTest] {
        &self.red_on_main
    }

    /// The stop, which gives the host the named checks that are red on the main of the work's project.
    pub(crate) fn red_checks_on_main(mut self, red: Vec<RedCheck>) -> Stop {
        self.red_checks_on_main = red;
        self
    }

    /// The named checks that are red on the main of the work's project.
    pub(crate) fn red_checks(&self) -> &[RedCheck] {
        &self.red_checks_on_main
    }

    /// The stop, which gives the host what the readings on the heads of main said of each test and each named check.
    pub(crate) fn known_on_main(mut self, known: Vec<Known>) -> Stop {
        self.known_on_main = known;
        self
    }

    /// What the readings on the head of main `head` said of each test and each named check, when the round began; none
    /// where no reading ran on that head.
    pub(crate) fn known_on(&self, head: &str) -> Option<&Known> {
        self.known_on_main.iter().find(|known| known.head == head)
    }

    /// How long one test may run before it is stopped, in whole seconds rounded up, at least one; none where the
    /// history says none.
    pub(crate) fn test_seconds(&self) -> Option<u64> {
        let millis = self.test_time.filter(|millis| millis.is_finite() && *millis > 0.0)?;
        Some(((millis / 1000.0).ceil() as u64).max(1))
    }

    /// Says that the host checks the work through the pull request of this number, at this address.
    pub(crate) fn pulled(&self, number: u64, url: &str) {
        if let Some(hosting) = &self.hosting {
            hosting.pulled(number, url.to_string());
        }
    }

    /// Says that the engine merged the work's branch, landing `commit` on main, whose tree is that of `checked`, the
    /// commit the check judged.
    pub(crate) fn merged(&self, checked: &str, commit: &str) {
        if let Some(hosting) = &self.hosting {
            hosting.merged(checked.to_string(), commit.to_string());
        }
    }

    /// Says that a round of the check took its share of a verdict on the lot the work was checked in, as `check` says
    /// it; nothing where nobody listens.
    pub(crate) fn lot_checked(&self, check: work::LotCheck) {
        if let Some(hosting) = &self.hosting {
            hosting.lot_checked(check);
        }
    }

    /// The call and the records it was given, from which a retried wait recovers a cancellation.
    pub(crate) fn workflow_call(mut self, call: HaltId, kept: Arc<work::Work>) -> Self {
        self.workflow_call = Some((Asking::Call(call), kept));
        self
    }

    pub(crate) fn reach(mut self, asking: Asking, kept: Arc<work::Work>) -> Self {
        if let Asking::Round(run, round) = asking {
            self = self.check_ci(run, round, &kept);
        }
        self.workflow_call = Some((asking, kept));
        self
    }

    /// A retry completed before the owner let this run on needs a new call. A restart alone
    /// keeps the same call, even if the retry's reading reached the store before the stop.
    pub(crate) fn reach_retry(&self) -> u32 {
        let Some((asking @ Asking::Round(run, _), kept)) = &self.workflow_call else {
            return 1;
        };
        let Some(resumed) = decide::latest_letting_on(&kept.records) else {
            return 1;
        };
        let Some(held) = kept
            .records
            .returns_of_run(*run)
            .into_iter()
            .rfind(|r| r.at < resumed.at && r.failed.is_some_and(|f| f.failure == decide::run::Failure::Other))
        else {
            return 1;
        };
        let prefix = format!("{}/round/", asking.call_name());
        kept.timed
            .as_slice()
            .iter()
            .rev()
            .find(|t| t.at < held.at && t.reading.again > 0 && t.reading.asking.starts_with(&prefix))
            // default: the first retry is numbered one when no earlier retry completed before the hold.
            .map_or(1, |t| t.reading.again + 1)
    }

    pub(crate) fn direct_reading(&self, asking: Asking) -> Option<&work::Reading> {
        let (call, kept) = self.workflow_call.as_ref()?;
        let name = asking.call_name();
        kept.timed.as_slice().iter().map(|t| &t.reading).find(|read| {
            asking == *call
                && (read.asking == name
                    || read
                        .asking
                        .strip_prefix(&name)
                        .is_some_and(|rest| rest.starts_with("/round/")))
                && read.source == work::Source::Fast
                && read.workflow.is_empty()
        })
    }

    pub(crate) fn workflow_cancellations(
        &self,
        repository: &str,
        run: u64,
    ) -> Option<(work::WorkflowCancelKey, &work::Work)> {
        let (Asking::Call(call), kept) = self.workflow_call.as_ref()? else {
            return None;
        };
        Some((
            work::WorkflowCancelKey {
                call: *call,
                repository: repository.to_string(),
                run,
            },
            kept,
        ))
    }

    /// The latest saved GitHub limit from a cancellation made by this call.
    pub(crate) fn workflow_cancel_limit(&self, repository: &str) -> Option<(work::Time, &str)> {
        let (first, kept) = self.workflow_cancellations(repository, 0)?;
        let last = work::WorkflowCancelKey {
            run: u64::MAX,
            ..first.clone()
        };
        kept.workflow_cancellations
            .range((first, false)..=(last, true))
            .filter_map(|(_, record)| match &record.state {
                work::WorkflowCancelState::Refused {
                    why,
                    retry_at: Some(at),
                } => Some((*at, why.as_str())),
                _ => None,
            })
            .max_by_key(|(at, _)| at.0)
    }

    pub(crate) async fn keep_workflow_cancel(
        &self,
        key: Option<&work::WorkflowCancelKey>,
        state: work::WorkflowCancelState,
    ) -> bool {
        match (&self.hosting, key) {
            (Some(hosting), Some(key)) => hosting.keep_workflow_cancel(key.clone(), state).await,
            // A stand-alone host has no work records. When a call was given, it must have a way to keep the record.
            (None, None) => true,
            _ => false,
        }
    }

    /// Says that the engine is about to send a merge request for the work's pull request of this number, asking to merge
    /// the commit `checked`, and waits until the engine has kept the request: gives whether it was kept, which a request
    /// is sent only after. Where nothing is told, as in a test of the host alone, it is kept.
    pub(crate) async fn merge_sent(&self, pull: u64, checked: &str) -> bool {
        match &self.hosting {
            Some(hosting) => hosting.merge_sent(pull, checked.to_string()).await,
            None => true,
        }
    }

    /// Says that the engine learned for certain whether a merge request it sent for this pull request landed: the latest
    /// that has no answer and asked to merge `checked`.
    pub(crate) fn merge_settled(&self, pull: u64, checked: &str, landed: bool) {
        if let Some(hosting) = &self.hosting {
            hosting.merge_settled(pull, checked.to_string(), landed);
        }
    }

    /// Says that the engine learned for certain that no merge request it sent for this pull request landed or can: each
    /// that has no answer is answered as not landed.
    pub(crate) fn merges_not_landed(&self, pull: u64) {
        if let Some(hosting) = &self.hosting {
            hosting.merges_not_landed(pull);
        }
    }

    /// Says what this wait knows of the machine whose runner label this is: that a run still waits for a runner of it, that
    /// its runners were listed, or that a measurement holds the turn on it. Nothing where nobody listens.
    pub(crate) fn machine(&self, machine: &str, seen: driver::load::Seen) {
        if let Some(hosting) = &self.hosting {
            hosting.machine(machine, seen);
        }
    }

    /// Says how long the tests and jobs of a run of the project's CI took, as the host read it.
    pub(crate) fn timed(&self, reading: work::Reading) {
        if let Some(hosting) = &self.hosting {
            hosting.timed(reading);
        }
    }

    /// Says that the call of `run_tests` that asked, of this budget in whole seconds, had these of its tests kept from
    /// their end by the budget; nothing where none was, or where a round asked, which is given no budget.
    pub(crate) fn short_of_time(&self, asking: Asking, budget: u64, tests: Vec<work::Short>) {
        if let (Some(hosting), Asking::Call(call)) = (&self.hosting, asking)
            && !tests.is_empty()
        {
            hosting.short_of_time(call, budget, tests);
        }
    }

    /// Says that the project's check the host ran for what asked it ended by itself and left these many processes
    /// running in its group, which were stopped; nothing where it left none.
    pub(crate) fn left_behind(&self, asking: Asking, processes: usize) {
        let of = match asking {
            Asking::Call(call) => Left::Call { call },
            Asking::Round(run, round) => Left::Act { run, round },
        };
        if let Some(hosting) = &self.hosting
            && processes > 0
        {
            hosting.left_behind(of, processes);
        }
    }

    fn says(&self) -> MutexGuard<'_, Says> {
        // What is kept stays whole whatever panicked while it was held: each change is one assignment.
        // default: `unwrap_or_else(PoisonError::into_inner)` takes the lock of a mutex a panicking thread poisoned,
        // whose data are plain says that a panic cannot leave half written.
        self.says.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Says where the main part stands, or clears its place so a numbered part can be shown. Said once per change.
    pub(crate) fn say(&self, along: Option<Along>) {
        self.say_main(along.map(|along| (along, None)));
    }

    /// This wait belongs to the current visit to the measurement queue.
    pub(crate) fn say_measurement_wait(&self, along: Along, pause: u64) {
        self.say_main(Some((along, self.measurement.as_ref().map(|_| pause))));
    }

    fn say_main(&self, main: Option<(Along, Option<u64>)>) {
        let mut says = self.says();
        says.speaker(self.speaker).main = main;
        self.say_current(&mut says);
    }

    /// Says where a numbered part stands. The main part, when it has a place, is shown first. Otherwise the first
    /// numbered part with a place is shown, until it ends ([`Stop::part_ended`]).
    pub(crate) fn say_part(&self, part: usize, along: Along) {
        let mut says = self.says();
        let parts = &mut says.speaker(self.speaker).parts;
        if parts.len() <= part {
            parts.resize(part + 1, None);
        }
        parts[part] = Some(along);
        self.say_current(&mut says);
    }

    /// Clears every place of this stop, main and numbered, showing that of another where one has one: of a step of a
    /// lot's search that the search stopped, which stands nowhere.
    pub(crate) fn say_no_more(&self) {
        let mut says = self.says();
        let speaker = says.speaker(self.speaker);
        speaker.main = None;
        speaker.parts.clear();
        if says.current().is_some() {
            self.say_current(&mut says);
        }
    }

    /// The given part has ended, or the main part where none is given. Show another part's place if it has one.
    /// Otherwise keep the last place on display until the call or round gives another or ends.
    pub(crate) fn part_ended(&self, part: Option<usize>) {
        let mut says = self.says();
        let speaker = says.speaker(self.speaker);
        match part {
            Some(part) => {
                if let Some(slot) = speaker.parts.get_mut(part) {
                    *slot = None;
                }
            }
            None => speaker.main = None,
        }
        if says.current().is_some() {
            self.say_current(&mut says);
        }
    }

    fn say_current(&self, says: &mut Says) {
        let (along, pause) = match says.current() {
            Some((along, pause)) => (Some(along), pause),
            None => (None, None),
        };
        if let Some(saying) = &self.saying
            && (says.said.as_ref() != along || says.measurement_pause != pause)
        {
            let along = along.cloned();
            says.said.clone_from(&along);
            says.measurement_pause = pause;
            match (along, pause) {
                (Some(along), Some(pause)) => saying.measurement_wait(along, pause),
                (along, _) => saying.say(along),
            }
        }
    }

    /// Where the round or call is told to stop, apart from a lot's search telling one of its steps.
    pub(crate) fn round_told(&self) -> watch::Receiver<bool> {
        self.told.clone()
    }

    /// Whether the round or call has already been told to stop, or this step of a lot's search has.
    pub(crate) fn was_told(&self) -> bool {
        *self.told.borrow()
            || self.search_settled()
            || self.search_retry.as_ref().is_some_and(|retry| *retry.borrow())
            || self.read_retry.as_ref().is_some_and(|reason| reason.borrow().is_some())
    }

    /// Whether this is a step of a lot's search that the search told to stop, having its answer without it. The runs
    /// such a step asked for are read by nothing, unlike those of a round that was told to stop, which the round given
    /// again reads.
    pub(crate) fn search_settled(&self) -> bool {
        (self.settled.as_ref()).is_some_and(|settled| *settled.borrow())
    }

    /// Comes once the round or the call, or this step of a lot's search, is to stop, and at once each time after; never,
    /// where it is not.
    pub(crate) async fn told(&self) {
        // Each wait looks at its own copy of where it is told, so that waits that go on together do not share a place in
        // it; a way to tell it that was dropped without telling it never tells it.
        async fn heard(mut told: watch::Receiver<bool>) {
            if told.wait_for(|told| *told).await.is_err() {
                std::future::pending::<()>().await;
            }
        }
        async fn heard_if_present(told: Option<&watch::Receiver<bool>>) {
            match told {
                Some(told) => heard(told.clone()).await,
                None => std::future::pending::<()>().await,
            }
        }
        let stopped = async {
            tokio::select! {
                () = heard(self.told.clone()) => {}
                () = heard_if_present(self.settled.as_ref()) => {}
                () = heard_if_present(self.search_retry.as_ref()) => {}
            }
        };
        if let Some(retry) = &self.read_retry {
            let mut retry = retry.subscribe();
            tokio::select! {
                () = stopped => {}
                // default: the borrowed sender stays open, so only a retry can wake this branch.
                _ = retry.wait_for(Option::is_some) => {}
            }
        } else {
            stopped.await;
        }
    }
}

impl<K: Ord + Copy, R> Held<K, R> {
    pub(crate) fn new() -> Self {
        Held {
            slots: Mutex::new(BTreeMap::new()),
        }
    }

    fn slots(&self) -> MutexGuard<'_, BTreeMap<K, Slot<R>>> {
        // What is held stays whole whatever panicked while it was held: each change is one insert, take or remove.
        // default: a poisoned lock is taken as it is because each change to the slots is one insert, take or remove.
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds what was given, with its reply, and gives the way it is told to stop; gives nothing where it is held
    /// already, as when it is given again while it is carried out: it is the same round or call, carried out once.
    pub(crate) fn hold(&self, key: K, reply: R) -> Option<Stop> {
        let mut slots = self.slots();
        if slots.contains_key(&key) {
            return None;
        }
        let (stop, told) = watch::channel(false);
        let slot = Slot {
            reply: Some(reply),
            stop: Some(stop),
        };
        slots.insert(key, slot);
        Some(Stop::new(told))
    }

    /// Forgets each round or call that was answered and that `taken` says the loop has taken the answer of: nothing
    /// more can come for it.
    pub(crate) fn prune(&self, taken: impl Fn(&K) -> bool) {
        self.slots().retain(|key, slot| slot.reply.is_some() || !taken(key));
    }

    /// The reply, to answer with; none where it was used already. What was given stays held, so that given again it
    /// is not carried out a second time.
    pub(crate) fn take(&self, key: K) -> Option<R> {
        self.slots().get_mut(&key).and_then(|slot| slot.reply.take())
    }

    /// What to do with what could not be carried out: say it failed; or, where it was told to stop, end it as a stop
    /// does. None where its reply was used already. Either way it is answered, and held as any answered round is.
    pub(crate) fn fail(&self, key: K) -> Option<Failing<R>> {
        let mut slots = self.slots();
        let slot = slots.get_mut(&key)?;
        let reply = slot.reply.take()?;
        if slot.stop.take().is_none() {
            return Some(Failing::End(reply));
        }
        Some(Failing::Fail(reply))
    }

    /// Stops what was given: what carries it out is told to stop, and answers with the reply it holds. Gives the reply
    /// to answer with now where nothing carries it out: where it was not given in this process, the reply given with
    /// the stop; where it is no longer carried out and its reply is still held, that one; none where it was answered.
    pub(crate) fn stop(&self, key: K, reply: R) -> Option<R> {
        self.stopped(key, reply).map(|(reply, _)| reply)
    }

    /// Stops what was given, as [`Held::stop`] does, saying beside the reply to answer with whether it was given in this
    /// process: where it was, what carried it out has ended, and said what came of it, though its reply waits still.
    pub(crate) fn stopped(&self, key: K, reply: R) -> Option<(R, bool)> {
        let mut slots = self.slots();
        let Some(slot) = slots.get_mut(&key) else {
            slots.insert(
                key,
                Slot {
                    reply: None,
                    stop: None,
                },
            );
            return Some((reply, false));
        };
        match slot.stop.take().map(|stop| stop.send(true)) {
            Some(Ok(())) => None,
            // default: a stop that cannot be sent has no receiver: what carried it out has ended, and the reply still
            // held is the one given, as the comment above says.
            _ => slot.reply.take().map(|reply| (reply, true)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefix_send_is_visible_to_its_round_before_formal_completion() {
        let stop = Stop::never();
        let (_finished, finishing) = watch::channel(false);
        let sender = stop.prefix_sender(finishing);
        sender.begin_dispatch(
            "ci.yml",
            "early",
            DispatchTime {
                at: None,
                sent: None,
                limit: None,
            },
            Some("github"),
            Some("prefix"),
        );
        let run = crate::host::EarlyRun {
            workflow: "ci.yml".into(),
            call: "early".into(),
        };
        assert_eq!(stop.ran(), vec![run.clone()]);
        sender.note_confirmation(
            &run,
            &work::CheckCiRun {
                id: 42,
                repository: "o/r".into(),
            },
        );
        drop(sender);
        assert_eq!(stop.dispatch_run(&run).unwrap().id, 42);
    }

    #[test]
    fn a_new_dispatch_does_not_inherit_a_previous_id() {
        use work::CheckCiOperation::{Dispatch, DispatchReceipt, Listed};

        let asking = crate::host::EarlyRun {
            workflow: "ci.yml".into(),
            call: "same-call".into(),
        };
        let old_listing: work::CheckCiOperation =
            serde_json::from_str(r#"{"Listed":{"workflow":"ci.yml","call":"same-call","ids":[40,41]}}"#).unwrap();
        let dispatch = Dispatch {
            workflow: asking.workflow.clone(),
            call: asking.call.clone(),
            commit: None,
            discovery_ms: Some(10),
            runner: Some("nuc".into()),
            evidence: None,
            prefix_completion: None,
        };
        let receipt = work::CheckCiRun {
            repository: "o/r".into(),
            id: 42,
        };
        let mut kept = work::Work::default();
        let run = RunId(1);
        for (at, operation) in [
            old_listing,
            dispatch.clone(),
            DispatchReceipt {
                workflow: asking.workflow.clone(),
                call: asking.call.clone(),
                run: receipt.clone(),
            },
            dispatch,
            Listed {
                workflow: asking.workflow.clone(),
                call: asking.call.clone(),
                ids: vec![receipt.id],
                confirmed: Some(receipt.clone()),
            },
        ]
        .into_iter()
        .enumerate()
        {
            kept.keep_check_ci(work::CheckCi {
                at: decide::Seq(at as u64 + 1),
                run,
                round: 1,
                operation,
            });
        }
        let stop = Stop::never().check_ci(run, 2, &kept);
        assert!(stop.awaits_listing(&asking));
        assert!(stop.dispatch_run(&asking).is_none());
        assert_eq!(stop.confirmed_run(&asking, 42), Some(receipt));
        assert!(stop.confirmed_run(&asking, 41).is_none());
        assert_eq!(stop.listed_run_ids(&asking.workflow, &asking.call), [40, 41, 42]);
    }

    #[test]
    fn restoring_a_check_reads_only_its_run_and_keeps_earlier_rounds() {
        use decide::Seq;
        use work::CheckCiOperation::{Dispatch, Listed};

        let mut kept = work::Work::default();
        let run = RunId(200);
        let workflow = "proof.yml";
        for at in 1..=300 {
            let (owner, round, operation) = match at {
                200 => (
                    run,
                    1,
                    Dispatch {
                        workflow: workflow.into(),
                        call: "current".into(),
                        commit: None,
                        discovery_ms: None,
                        runner: None,
                        evidence: None,
                        prefix_completion: None,
                    },
                ),
                250 => (
                    run,
                    2,
                    Listed {
                        workflow: workflow.into(),
                        call: "current".into(),
                        ids: vec![1000],
                        confirmed: None,
                    },
                ),
                _ => (
                    RunId(at % 199 + 1),
                    1,
                    Dispatch {
                        workflow: workflow.into(),
                        call: "another".into(),
                        commit: None,
                        discovery_ms: None,
                        runner: None,
                        evidence: None,
                        prefix_completion: None,
                    },
                ),
            };
            kept.keep_check_ci(work::CheckCi {
                at: Seq(at),
                run: owner,
                round,
                operation,
            });
        }
        let before = decide::entries_read();
        let stop = Stop::never().check_ci(run, 3, &kept);
        assert_eq!(decide::entries_read() - before, 2);
        let runs = stop.ran();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].call, "current");
        assert!(!stop.awaits_listing(&runs[0]));
        assert_eq!(stop.listed_run_ids(workflow, "current"), [1000]);
    }

    #[test]
    fn a_search_passes_on_which_dispatched_runs_still_need_to_be_listed() {
        let round = Stop::never();
        let (_, settled) = watch::channel(false);
        let probe = round.probe(0, settled);
        probe.note_asked("proof.yml", "listed");
        probe.note_listed("proof.yml", "listed");
        probe.note_asked("proof.yml", "late");
        round.take_ran(&probe);
        let runs = round.ran();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].call, "listed");
        assert!(!round.awaits_listing(&runs[0]));
        assert_eq!(runs[1].call, "late");
        assert!(round.awaits_listing(&runs[1]));
    }

    #[test]
    fn a_stop_knows_the_tests_it_was_given_by_their_unit_and_their_name_and_no_other() {
        let given = Arc::new(BTreeSet::from([NamedTest::of("carry", "tools::tests::a")]));
        let stop = Stop::never().known_tests(given);
        assert!(stop.is_known("m1", "carry", "tools::tests::a"));
        assert!(
            !stop.is_known("m1", "other", "tools::tests::a"),
            "a test of another unit is another test"
        );
        assert!(!stop.is_known("m1", "carry", "tools::tests::b"));
        assert!(
            !Stop::never().is_known("m1", "carry", "tools::tests::a"),
            "a stop given none knows none"
        );
    }

    // A test already over the limit on the head of main, as its latest reading there says, is known on that head, as a test
    // the merged checks have is, however it reached main: a pull request merged outside the engine adds tests no merged
    // check has. It is not known on another head, nor in another unit, and a test the head ran within the limit is not
    // known, so that a work that makes it slow is judged. Fails where a test already slow on main's head is taken for one
    // the work adds, or one within the limit there is not judged.
    #[test]
    fn a_stop_knows_a_test_already_over_the_limit_on_the_head_of_main_on_that_head_alone() {
        let on_head = Known {
            head: "m1".to_string(),
            tests: BTreeMap::from([
                ("tools::tests::slow".to_string(), false),
                ("tools::tests::fast".to_string(), true),
            ]),
            over_limit: BTreeSet::from([("carry".to_string(), "tools::tests::slow".to_string())]),
            ..Known::default()
        };
        let stop = Stop::never().known_on_main(vec![on_head]);
        assert!(stop.is_known("m1", "carry", "tools::tests::slow"));
        assert!(
            !stop.is_known("m1", "carry", "tools::tests::fast"),
            "within the limit on the head"
        );
        assert!(
            !stop.is_known("m2", "carry", "tools::tests::slow"),
            "another head may not have it"
        );
        assert!(
            !stop.is_known("m1", "other", "tools::tests::slow"),
            "another unit's test is another test"
        );
    }

    // The turn a slice whose run is found on a machine again takes as its own is the latest asked of those kept for its
    // measurement and entry under its asking, whatever the order they are given in: an earlier turn, which a stop of the
    // engine left with no run, is not it, and a turn of another asking, measurement or entry is none of its turns. Fails
    // where the earliest, the first or the last given is taken, or where a turn of another asking, measurement or entry is.
    #[test]
    fn a_slice_found_again_takes_the_latest_turn_kept_for_its_measurement_entry_and_asking() {
        let turn = |asking: &str, measure: &str, again: u32, asked: u64| store::TurnTaken {
            work: store::WorkNumber(1),
            asking: asking.to_string(),
            measure: measure.to_string(),
            again,
            slice: Some(0),
            visit: 0,
            machine: "14900k".to_string(),
            asked: work::Time(asked),
            began: work::Time(asked + 100),
            cores: Some(1),
        };
        let earlier = turn("call/2", "rebuild", 0, 1_000);
        let latest = turn("call/2", "rebuild", 0, 5_000);
        let other_call = turn("call/3", "rebuild", 0, 9_000);
        let other_measure = turn("call/2", "other", 0, 9_000);
        let other_entry = turn("call/2", "rebuild", 1, 9_000);
        let beside = [other_call, other_measure, other_entry.clone()];
        for order in [[&earlier, &latest], [&latest, &earlier]] {
            let given = (order.into_iter().cloned()).chain(beside.iter().cloned()).collect();
            let stop = Stop::never().turns_without_end(given);
            assert_eq!(stop.turn_lost("call/2", "rebuild", 0, 0, "14900k"), Some(&latest));
            assert_eq!(stop.turn_lost("call/2", "rebuild", 1, 0, "14900k"), Some(&other_entry));
            assert_eq!(stop.turn_lost("call/2", "rebuild", 2, 0, "14900k"), None);
            assert_eq!(stop.turn_lost("call/4", "rebuild", 0, 0, "14900k"), None);
        }
        assert_eq!(
            Stop::never().turn_lost("call/2", "rebuild", 0, 0, "14900k"),
            None,
            "a stop given none has none"
        );
    }

    #[test]
    fn what_was_answered_is_forgotten_once_its_answer_was_taken() {
        let held: Held<u8, &str> = Held::new();
        held.hold(1, "first").expect("held");
        held.hold(2, "second").expect("held");
        assert_eq!(held.take(1), Some("first"));
        held.prune(|_| true);
        // The one answered is forgotten: given again, it is new. The one not answered is kept.
        assert!(held.hold(1, "again").is_some());
        assert!(held.hold(2, "twice").is_none());
        // Answered and not taken, it stays held.
        assert_eq!(held.take(1), Some("again"));
        held.prune(|_| false);
        assert!(held.hold(1, "third").is_none());
    }

    #[test]
    fn a_failed_round_is_answered_once_and_forgotten_once_its_answer_was_taken() {
        let held: Held<u8, &str> = Held::new();
        held.hold(1, "first").expect("held");
        assert!(matches!(held.fail(1), Some(Failing::Fail("first"))));
        assert!(held.fail(1).is_none(), "it is answered once");
        assert_eq!(held.stop(1, "stop"), None, "a stop after its end is dropped");
        assert!(
            held.hold(1, "again").is_none(),
            "given again before its answer was taken, it is not carried out"
        );
        held.prune(|_| true);
        assert!(held.hold(1, "again").is_some(), "its answer taken, it is forgotten");
    }

    // A stop not yet told does not come within a time, and one told comes at once each time it is waited for. The
    // runtime's clock is stopped, so that each time passes at once.
    #[tokio::test(start_paused = true)]
    async fn a_stop_may_be_waited_for_again_and_comes_at_once_once_told() {
        let held: Held<u8, ()> = Held::new();
        let stop = held.hold(1, ()).expect("held");
        let soon = std::time::Duration::from_millis(50);
        assert!(tokio::time::timeout(soon, stop.told()).await.is_err(), "not yet told");
        held.stop(1, ());
        for _ in 0..3 {
            assert!(tokio::time::timeout(soon, stop.told()).await.is_ok(), "told");
        }
        let never = Stop::never();
        for _ in 0..3 {
            assert!(tokio::time::timeout(soon, never.told()).await.is_err(), "never told");
        }
    }

    // A measurement between slices is quiet after Stop. Any other run of the call still counts until it finishes.
    #[tokio::test(start_paused = true)]
    async fn a_measurement_reports_when_only_resuming_its_work_can_start_the_next_slice() {
        let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(store::WorkNumber(1), decide::HaltId(2), to);
        let (status, receiver) = watch::channel(service::MeasurementStatus::default());
        status.send_modify(|s| s.paused = true);
        let mut live = MeasurementWatch::fixed(true);
        live.receiver = receiver;
        let stop = Stop::never().saying(reply.saying()).measurements(Some(live), false);
        let run = Along::Runs {
            at: "check".into(),
            queued_for: None,
        };
        stop.say_part(0, run.clone());
        let ready = stop.can_measure();
        tokio::pin!(ready);
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(1), &mut ready)
                .await
                .is_err()
        );
        stop.part_ended(Some(0));
        status.send_modify(|s| s.paused = false);
        assert!(ready.await);
        let mut said = Vec::new();
        while let Ok(message) = heard.try_recv() {
            if let service::Message::Along { along, .. } = message {
                said.push(along);
            }
        }
        assert_eq!(said, [Some(run), Some(Along::WaitingForResume), None]);
    }

    #[test]
    fn where_it_stands_is_said_once_for_each_change() {
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(store::WorkNumber(1), decide::HaltId(2), to);
        let saying = reply.saying();
        let held: Held<u8, service::CallReply> = Held::new();
        let stop = held.hold(1, reply).expect("held").saying(saying);
        let first = Along::Runs {
            at: "https://github.example/actions/runs/1".to_string(),
            queued_for: None,
        };
        let runs = Along::Runs {
            at: "https://github.example/actions/runs/2".to_string(),
            queued_for: None,
        };
        for along in [
            Some(first.clone()),
            Some(first.clone()),
            None,
            Some(runs.clone()),
            Some(runs.clone()),
        ] {
            stop.say(along);
        }
        let mut said = Vec::new();
        while let Ok(message) = came.try_recv() {
            if let service::Message::Along { along, .. } = message {
                said.push(along);
            }
        }
        assert_eq!(said, [Some(first.clone()), None, Some(runs)]);
        // Where nobody listens, nothing is said.
        Stop::never().say(Some(first));
    }

    #[test]
    fn parts_that_go_on_together_say_the_place_of_the_first_that_says_one_and_nothing_where_all_have_ended() {
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(store::WorkNumber(1), decide::HaltId(2), to);
        let saying = reply.saying();
        let held: Held<u8, service::CallReply> = Held::new();
        let stop = held.hold(1, reply).expect("held").saying(saying);
        let at = |run: u64| Along::Runs {
            at: format!("https://github.example/actions/runs/{run}"),
            queued_for: None,
        };
        // The second part says first: it is the only one that says where it stands. The first says next, and its place
        // is said as it comes before the second's; the second saying again changes nothing said.
        stop.say_part(1, at(2));
        stop.say_part(0, at(1));
        stop.say_part(1, at(2));
        // The first ends: the place of the second is said. It ends too: nothing is said, the last place stays.
        stop.part_ended(Some(0));
        stop.part_ended(Some(1));
        stop.part_ended(Some(1));
        // A part that says again after the others ended says its place, and one that ended is said no more.
        stop.say_part(0, at(3));
        let mut said = Vec::new();
        while let Ok(message) = came.try_recv() {
            if let service::Message::Along { along, .. } = message {
                said.push(along);
            }
        }
        assert_eq!(said, [Some(at(2)), Some(at(1)), Some(at(2)), Some(at(3))]);
    }

    #[test]
    fn ending_the_main_part_shows_the_part_still_under_way() {
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(store::WorkNumber(1), decide::HaltId(2), to);
        let stop = Stop::never().saying(reply.saying());
        let at = |run| Along::Runs {
            at: format!("https://github.example/actions/runs/{run}"),
            queued_for: None,
        };
        stop.say_part(1, at(3));
        stop.say(Some(at(1)));
        stop.say_part(0, at(2));
        stop.part_ended(Some(0));
        stop.part_ended(None);
        let places: Vec<_> = std::iter::from_fn(|| came.try_recv().ok())
            .filter_map(|msg| match msg {
                service::Message::Along { along, .. } => Some(along),
                _ => None,
            })
            .collect();
        assert_eq!(places, [Some(at(3)), Some(at(1)), Some(at(3))]);
    }

    // Two searches by name, which each say as the main part, and one by full workflows, which says numbered parts, go on
    // together: the place said is that of the first of them that stands anywhere, and one that ends leaves the others'.
    // Fails where the judgments share their places, so that one overwrites another or the end of one clears them all.
    #[test]
    fn judgments_that_go_on_together_each_keep_their_own_place() {
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(store::WorkNumber(1), decide::HaltId(2), to);
        let stop = Stop::never().saying(reply.saying());
        let at = |run: u64| Along::Runs {
            at: format!("https://github.example/actions/runs/{run}"),
            queued_for: None,
        };
        let mut places = || -> Vec<_> {
            std::iter::from_fn(|| came.try_recv().ok())
                .filter_map(|msg| match msg {
                    service::Message::Along { along, .. } => Some(along),
                    _ => None,
                })
                .collect()
        };
        let (_, settled) = tokio::sync::watch::channel(false);
        let probe = |place| stop.probe(place, settled.clone());
        let (first, second, third) = (probe(0), probe(1), probe(2));
        first.say(Some(at(1)));
        second.say(Some(at(2)));
        third.say_part(0, at(3));
        assert_eq!(places(), [Some(at(1))], "all under way");
        first.part_ended(None);
        assert_eq!(places(), [Some(at(2))], "the first ended");
        second.part_ended(None);
        assert_eq!(places(), [Some(at(3))], "the second ended");
        third.part_ended(Some(0));
        assert_eq!(places(), [], "the last place stays");
    }

    #[test]
    fn a_round_that_fails_after_its_stop_ends_as_a_stop_does() {
        let held: Held<u8, &str> = Held::new();
        let _told = held.hold(1, "first").expect("held");
        assert_eq!(held.stop(1, "stop"), None, "what carries it out is told");
        assert!(matches!(held.fail(1), Some(Failing::End("first"))));
    }
}
