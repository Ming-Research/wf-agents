//! The machines the projects' measurements run on, which every project's host shares. On a machine of the owner's own,
//! a self-hosted runner's label, one measurement runs at a time, of whatever project: a measurement that another one
//! ran beside would be disturbed by it and say nothing of it. GitHub's own machines give each run a machine of its own,
//! so a measurement there waits for none.
//!
//! A request waits for its turn on the machine, saying so as it waits, and holds the turn until the run it asks for
//! has ended and been read, or what asked for it stopped waiting. Repairs to main go first; requests of equal priority
//! go in the order they queued. A pause withdraws a request from the queue until the work resumes. A measurement runs in slices,
//! each a run, and each slice asks for its turn anew: a measurement that waits takes the machine between two slices of
//! another, so that no measurement holds the machine for all its slices while others wait. The one whose turn it is
//! waits further while GitHub lists a run of a measurement's workflow on the machine that has not completed, of any
//! project: a run asked for before the engine started again, which the turns kept in memory do not know of, or one a
//! person started by hand. A request whose own run GitHub lists already, asked for before the engine started again, takes no
//! turn: its run is on the machine, and it waits for it, while the one whose turn it is waits for that run to end.
//!
//! The turns keep the requests in order in the engine, where the owner's page shows each wait. On a machine the
//! installation names engine-only (`[machines] engine_only`), where every job is dispatched by the engine, the engine
//! keeps the account of the runs it placed there: an eligible request or an active measurement closes the machine, so
//! that no run is placed on it, and a turn is given once the runs placed there have ended and GitHub lists no unfinished run or
//! busy runner there; no job waits at a gate. On any other machine the machine's own gate (`runner/measure-gate.sh`,
//! docs/installing.md) keeps the machine's other jobs out while a measurement times, of whatever workflow: a run of
//! another workflow on a machine a measurement holds may wait in that gate, so its time is not counted against its limit
//! while the turn is held.
//!
//! The account is kept in memory under one lock, so that a run is placed on a machine and a machine is closed in a
//! single order whichever comes first: GitHub lists a run only some seconds after it is dispatched, so what it lists
//! cannot tell that a run was just placed. What GitHub lists covers what memory cannot know: runs from before the engine
//! started again, and jobs the engine did not dispatch.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::Duration;

use driver::load::Seen;
use service::{Along, Clock, MeasurementWatch, TurnHeld};
use store::{HoldEnd, MachineHold, RecoveryTarget, TurnTaken, WorkNumber};
use tokio::sync::watch;
use work::Time;

use super::fast::HOSTED;
use crate::held::Stop;
use crate::host::Failed;

/// What lists, for the project that shares a machine, what is on the machine now.
pub trait Busy: Send + Sync {
    /// The runs on a machine that have not completed, by their links: where the machine is engine-only, each run by hand
    /// of any workflow the project declares for it that is titled as run on it; otherwise each run by hand of a workflow
    /// of a measurement the project declares for it. Or why GitHub could not say, of the kind the host tells.
    fn going<'a>(
        &'a self,
        machine: &'a str,
        engine_only: bool,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>>;

    /// The names of the runners of the machine's label that are busy, as the repository's runners and its organisation's
    /// list them.
    fn busy_runners<'a>(
        &'a self,
        machine: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>>;
}

/// The machines the projects' runs go to, each by its runner's label as the declarations name it.
pub struct Machines {
    pub(crate) history: Arc<service::machine::History>,
    pub(crate) sampling: OnceLock<super::direct::load::Sessions>,
    writers: Mutex<BTreeMap<WorkNumber, Weak<tokio::sync::Mutex<()>>>>,
    clock: Arc<dyn Clock>,
    of: Mutex<BTreeMap<String, Arc<Machine>>>,
    /// The labels of the machines on which every job is dispatched by the engine, as the installation says now: a change
    /// of the settings put in force while the engine runs replaces them ([`Machines::set_engine_only`]).
    engine_only: Arc<service::Swap<BTreeSet<String>>>,
    /// What the engine placed on each machine, and which machines are closed.
    accounts: Arc<Accounts>,
}

/// What the engine keeps in memory of what it placed on the machines, all under one lock.
struct Accounts {
    of: Mutex<BTreeMap<String, Account>>,
    /// A count that goes up at every change, so that what waits for a machine to open or to empty looks again.
    changed: watch::Sender<u64>,
}

/// What the engine placed on one machine.
#[derive(Default)]
struct Account {
    slots: Option<usize>,
    /// One whole build per ssh destination, shared by the projects using it.
    whole: Arc<tokio::sync::Mutex<()>>,
    reach_slots: Option<usize>,
    reaching: usize,
    /// When a direct request may try this ssh destination again. Cleared by a reply.
    retry: Option<tokio::time::Instant>,
    /// Waiting requests in order. A direct destination has its own label and takes the first unconditionally.
    queued: BTreeMap<u64, WaitingSlice>,
    next: u64,
    /// Slices authorized to dispatch or found running, until their results have been read: by their work and the
    /// number of the turn.
    active: BTreeMap<(WorkNumber, u64), TurnHeld>,
    /// Startup checks for earlier dispatches whose clearance has not been established, each by the workflow it reads.
    recovering: Vec<RecoveryTarget>,
    /// The first failed startup check, which holds the machine closed until the next start.
    recovery_fault: Option<String>,
    /// The runs placed on the machine that have not ended.
    placed: usize,
    /// Of those, the runs none of whose jobs has taken a runner yet.
    unstarted: usize,
}

impl Account {
    /// Takes the startup check that was registered for this workflow off the machine.
    fn unregister(&mut self, target: &RecoveryTarget) {
        let at = (self.recovering.iter())
            .position(|registered| registered == target)
            .expect("a startup check that ends was registered");
        self.recovering.remove(at);
    }

    fn first(&self) -> Option<u64> {
        self.queued
            .iter()
            .filter_map(|(&id, slice)| slice.eligible().map(|repair| (!repair, id)))
            .min()
            .map(|(_, id)| id)
    }

    fn closed(&self) -> bool {
        !self.recovering.is_empty()
            || self.recovery_fault.is_some()
            || !self.active.is_empty()
            || self.queued.values().any(|slice| slice.eligible().is_some())
    }
}

/// Waits for the next change of the accounts. Their sender lives as long as the `Machines` whose method waits, so a
/// closed channel means the accounts were dropped under the wait, which is refused and not waited on.
async fn changed_again(changes: &mut watch::Receiver<u64>) -> Result<(), Failed> {
    (changes.changed().await)
        .map_err(|_| Failed::refused("the accounts of the machines were dropped while a wait for them went on"))
}

struct WaitingSlice {
    state: Option<MeasurementWatch>,
    pause: u64,
    ended: Option<Arc<OnceLock<Time>>>,
}

impl WaitingSlice {
    fn eligible(&self) -> Option<bool> {
        let Some(state) = &self.state else {
            return Some(false);
        };
        if self.ended.as_ref().is_some_and(|ended| ended.get().is_some()) {
            return None;
        }
        let status = state.receiver.borrow();
        (!status.paused && status.pause == self.pause).then_some(status.repairs_main)
    }
}

impl Accounts {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Account>> {
        // default: a poisoned lock is taken over; each change of the account is one assignment.
        self.of.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the account of a machine, and tells what waits that it changed.
    fn edit(&self, label: &str, change: impl FnOnce(&mut Account)) {
        change(self.lock().entry(label.to_string()).or_default());
        self.changed.send_modify(|n| *n += 1);
    }
}

/// What the engine knows of the runners a machine has idle, as `choose` takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Idle {
    /// No limit: GitHub's own machines give each run a machine of its own.
    Unlimited,
    /// How many runners of it are known to be idle, those the engine has just placed runs on not counted: at least that
    /// many where a list of its runners could not be read or a runner does not say whether it is busy. None known is
    /// none: a machine whose runners could not be told is not taken for one that has an idle runner.
    Known(u32),
}

impl Idle {
    /// Whether a runner is known to be idle.
    fn has_one(self) -> bool {
        match self {
            Idle::Unlimited => true,
            Idle::Known(idle) => idle > 0,
        }
    }
}

/// Why the engine placed a run on the machine it did, as the work's records keep it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The work's build is on it, and it has an idle runner.
    BuildHere,
    /// It is the first of those declared that is open and has an idle runner.
    First,
    /// None was known to have an idle runner: the run queues on the machine of the work's build, or the first open.
    Queued,
    /// It is the only machine the run may be placed on: the only one declared, the one left of those declared where a
    /// fault of a step keeps the measurement from the others, or the one a full run again for time is kept to, its
    /// first run's tests having been past that machine's history.
    Only,
    /// A run asked for before the engine started again was on it already, which its title says.
    Found,
}

impl Why {
    /// Its name as the work's records keep it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Why::BuildHere => "build_here",
            Why::First => "first",
            Why::Queued => "queued",
            Why::Only => "only",
            Why::Found => "from_title",
        }
    }
}

/// One machine a run may be placed on, as `choose` sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Candidate<'a> {
    pub machine: &'a str,
    /// A measurement holds it closed.
    pub closed: bool,
    /// What is known of the runners of it that are idle.
    pub idle: Idle,
}

/// The machine a run is placed on, `built_on` being the machine of the work's latest run: among the machines declared
/// that are not closed, the one the work's build is on where it has an idle runner, else the first with an idle runner;
/// where none has one, the one the work's build is on where it is open, else the first open. GitHub's own machines
/// (`github`) keep no build between runs, so a work whose latest run was there has no build machine: its run goes to
/// the first with an idle runner, which is a machine of the owner's again as soon as one declared before `github` has
/// an idle runner. The place in `declared` and why; none where every machine is closed.
pub(crate) fn choose(declared: &[Candidate<'_>], built_on: Option<&str>) -> Option<(usize, Why)> {
    let open: Vec<usize> = (0..declared.len()).filter(|&n| !declared[n].closed).collect();
    let first = *open.first()?;
    if declared.len() == 1 {
        return Some((first, Why::Only));
    }
    let built = (built_on.filter(|machine| *machine != HOSTED))
        .and_then(|machine| open.iter().copied().find(|&n| declared[n].machine == machine));
    let idle = |n: &usize| declared[*n].idle.has_one();
    if let Some(built) = built.filter(|n| idle(n)) {
        return Some((built, Why::BuildHere));
    }
    if let Some(first_idle) = open.iter().copied().find(idle) {
        return Some((first_idle, Why::First));
    }
    // default: with no idle runner anywhere the run queues on the work's build if it is open, else on the first open:
    // the rule of the pick.
    Some((built.unwrap_or(first), Why::Queued))
}

/// No machine of those a run may be placed on is open: every one is held closed by a measurement.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Wait {
    /// The first machine declared, which the wait is said for.
    pub machine: String,
    /// The measurement that holds the turn on it, where one does.
    pub behind: Option<TurnHeld>,
}

/// A run placed on a machine, counted in the engine's account of it until this is dropped, which is where the run has
/// ended however it ended.
pub(crate) struct Placed {
    accounts: Arc<Accounts>,
    machine: String,
    why: Why,
    started: AtomicBool,
    reach: bool,
}

impl Accounts {
    fn answered(&self, machine: &str, reached: bool) -> bool {
        let mut first = false;
        self.edit(machine, |account| {
            // A late reply from another slot must neither shorten nor extend the minute.
            let now = tokio::time::Instant::now();
            if account.retry.is_some_and(|at| at > now) {
                return;
            }
            first = account.retry.is_none();
            account.retry = (!reached).then(|| now + Duration::from_secs(60));
        });
        first
    }
}

impl Placed {
    /// Say a lost connection once, even when several calls found it together.
    pub(super) fn answered(&self, reached: bool) -> bool {
        self.accounts.answered(&self.machine, reached)
    }

    /// The machine the run is on.
    pub(crate) fn machine(&self) -> &str {
        &self.machine
    }

    /// Why it was placed there.
    pub(crate) fn why(&self) -> Why {
        self.why
    }

    /// Says that a job of the run has taken a runner, so that the machine's idle runners are counted without it.
    pub(crate) fn started(&self) {
        if !self.started.swap(true, Ordering::SeqCst) {
            self.accounts.edit(&self.machine, |account| {
                account.unstarted = account.unstarted.saturating_sub(1)
            });
        }
    }
}

impl Drop for Placed {
    fn drop(&mut self) {
        let started = self.started.load(Ordering::SeqCst);
        self.accounts.edit(&self.machine, |account| {
            if self.reach {
                account.reaching -= 1;
                return;
            }
            account.placed = account.placed.saturating_sub(1);
            if !started {
                account.unstarted = account.unstarted.saturating_sub(1);
            }
        });
    }
}

/// A slice's place in the queue, given up when it is removed or its turn begins.
struct Queue {
    accounts: Arc<Accounts>,
    machine: String,
    id: u64,
    asked: Time,
    slice: WaitingSlice,
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.accounts.edit(&self.machine, |account| {
            account.queued.remove(&self.id);
        });
    }
}

/// What lists the runs of each project's measurements on a machine.
struct Machine {
    /// The projects whose measurements run on it. They are not kept alive by it: a host that is gone lists nothing.
    sharing: Mutex<Vec<Weak<dyn Busy>>>,
}

/// A slice authorized to dispatch, held through the end of its workflow and reading its result.
pub(crate) struct Turn {
    accounts: Arc<Accounts>,
    machine: String,
    key: (WorkNumber, u64),
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.accounts.edit(&self.machine, |account| {
            account.active.remove(&self.key);
        });
    }
}

impl Account {
    /// The measurement a wait for the turn is said behind.
    fn holder(&self) -> Option<TurnHeld> {
        self.active.values().next().cloned()
    }

    /// Counts a turn taken, and gives its key.
    fn take(&mut self, held: TurnHeld) -> (WorkNumber, u64) {
        let key = (held.work, self.next);
        self.next += 1;
        self.active.insert(key, held);
        key
    }
}

impl std::fmt::Debug for Machines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // default: a poisoned lock is taken over to print the names of the machines, a debug text.
        let of = self.of.lock().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("Machines")
            .field("of", &of.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// What a measurement's request for the turn on a machine came to, kept from the moment it asks: its work, what asked, the
/// measurement, when it asked, when it took the turn and whether the engine saw all that was on the machine. It says
/// itself to the engine when it ends ([`HoldRecord::end`]), and where it is dropped before that, which is how every way
/// out of a request, a failure included, leaves the turn it asked for kept: as the way it was left says (`Failed` until
/// told otherwise).
pub(crate) struct HoldRecord<'a> {
    stop: &'a Stop,
    clock: Arc<dyn Clock>,
    hold: MachineHold,
    taken: Taken,
    said: bool,
    /// What the wait for the run says of the machine's runners.
    runners: Option<Arc<RunnerWatch>>,
    /// Whether the machine is one the installation names engine-only, the only kind whose runners are checked.
    engine_only: bool,
    queue: Option<Queue>,
    pub(crate) paused_wait_ms: u64,
    too_long: Duration,
}

/// What the wait for a measurement's run saw of the machine's runners: whether one was busy with a job that is none of the
/// run's, and how many of its checks were complete ([`Attribution::Checked`](super::fast)): the busy runners were read and
/// each was the run's own or could be told not to be.
#[derive(Default)]
pub(crate) struct RunnerWatch {
    beside: AtomicBool,
    complete: AtomicU32,
}

impl RunnerWatch {
    /// Says a runner was busy with a job that is none of the run's.
    pub(crate) fn saw_beside(&self) {
        self.beside.store(true, Ordering::Relaxed);
    }

    /// Says a check of the runners was complete.
    pub(crate) fn checked(&self) {
        self.complete.fetch_add(1, Ordering::Relaxed);
    }
}

/// What a wait for a turn saw of its own: when the turn was taken, and whether a run the engine's turns do not know was
/// on the machine then.
#[derive(Default)]
pub(crate) struct Taken {
    began: Option<Time>,
    foreign: bool,
}

/// Who asks for a turn: the request of a measurement.
pub(crate) struct HoldOf<'a> {
    pub machine: &'a str,
    pub work: WorkNumber,
    /// What asked for it, as `timed` keeps it.
    pub asking: String,
    pub measure: &'a str,
    pub again: u32,
    pub slice: u32,
    pub visit: u32,
    /// The cores the measurement's workflow times on, as the project declares them.
    pub cores: Option<u32>,
    /// The `too_long` the project declares for the measurement.
    pub too_long: Duration,
}

impl HoldRecord<'_> {
    /// The turn as a wait behind it names it.
    pub(crate) fn held(&self) -> TurnHeld {
        TurnHeld {
            work: self.hold.work,
            asking: self.hold.asking.clone(),
            measure: self.hold.measure.clone(),
            began: self.taken.began.map(|began| began.0),
            // default: a declared `too_long` past what a `u64` holds is said as the longest.
            too_long_ms: u64::try_from(self.too_long.as_millis()).unwrap_or(u64::MAX),
        }
    }

    /// Takes what the wait for the run says of the machine's runners: the turn is kept as disturbed where it says a job
    /// beside the run was seen, and with the number of complete checks where the machine is engine-only, whenever the turn
    /// ends.
    pub(crate) fn watch(&mut self, runners: Arc<RunnerWatch>) {
        self.runners = Some(runners);
    }

    /// Where the engine did not see all that was on the machine, as where the run was on it before the request was made:
    /// the stretch it is in is not counted in the machine's history.
    pub(crate) fn unseen(&mut self) {
        self.hold.unseen = true;
    }

    /// Takes, as this turn's own, a turn the engine took before it stopped and kept ([`TurnTaken`]), for the run of the
    /// slice that is on the machine already: it asked and took the turn at the times kept, and the cores kept are those it
    /// timed on. The engine did not see the machine while it was stopped, so the turn stays one not seen whole.
    pub(crate) fn restore(&mut self, turn: &TurnTaken) {
        self.hold.asked = turn.asked;
        self.hold.slice = turn.slice;
        self.hold.visit = turn.visit;
        self.hold.cores = turn.cores;
        self.taken.began = Some(turn.began);
        self.hold.unseen = true;
    }

    /// Says to the engine that the turn was taken, as it was asked for and taken, so that a stop of the engine does not
    /// lose it. Nothing where the turn was not taken.
    fn say_taken(&self) {
        if let Some(began) = self.taken.began {
            let turn = TurnTaken {
                work: self.hold.work,
                asking: self.hold.asking.clone(),
                measure: self.hold.measure.clone(),
                again: self.hold.again,
                slice: self.hold.slice,
                visit: self.hold.visit,
                machine: self.hold.machine.clone(),
                asked: self.hold.asked,
                began,
                cores: self.hold.cores,
            };
            self.stop.machine(&self.hold.machine, Seen::Taken(turn));
        }
    }

    /// Ends the turn as this way, says it to the engine, and gives it as it was said: ended at the time the clock reads
    /// now. Said once; an `Err` is that the clock could not be read, and nothing is said then.
    pub(crate) fn end(&mut self, how: HoldEnd) -> Result<MachineHold, String> {
        if self.said {
            return Ok(self.hold.clone());
        }
        let ended = self
            .clock
            .now()
            .map_err(|why| format!("the time cannot be read: {why}"))?;
        Ok(self.end_at(how, ended))
    }

    fn end_at(&mut self, how: HoldEnd, ended: Time) -> MachineHold {
        self.hold.how = how;
        self.hold.ended = ended;
        self.hold.began = self.taken.began;
        self.hold.unseen |= self.taken.foreign;
        if let Some(runners) = &self.runners {
            self.hold.disturbed |= runners.beside.load(Ordering::Relaxed);
            if self.engine_only {
                self.hold.runner_checks_complete = Some(runners.complete.load(Ordering::Relaxed));
            }
        }
        self.said = true;
        self.stop.machine(&self.hold.machine, Seen::Held(self.hold.clone()));
        self.hold.clone()
    }
}

impl Drop for HoldRecord<'_> {
    /// A request left in any way not told of says how it was left.
    fn drop(&mut self) {
        // default: where the clock cannot be read, the end is not known, and no turn is kept for it.
        let _ = self.end(self.hold.how);
    }
}

impl Machines {
    /// What the request of a measurement for the turn on a machine comes to, from now: the clock is read for when it asks.
    #[cfg(test)]
    pub(crate) fn hold<'a>(&self, stop: &'a Stop, of: HoldOf<'_>) -> Result<HoldRecord<'a>, String> {
        self.hold_slice(stop, of, true)
    }

    pub(crate) fn hold_slice<'a>(&self, stop: &'a Stop, of: HoldOf<'_>, fresh: bool) -> Result<HoldRecord<'a>, String> {
        let queue = fresh.then(|| self.enqueue(of.machine, stop)).transpose()?;
        let asked = match &queue {
            Some(queue) => queue.asked,
            None => self.now()?,
        };
        let engine_only = self.is_engine_only(of.machine);
        Ok(HoldRecord {
            stop,
            clock: self.clock.clone(),
            hold: MachineHold {
                work: of.work,
                asking: of.asking,
                measure: of.measure.to_string(),
                again: of.again,
                slice: Some(of.slice),
                visit: of.visit,
                machine: of.machine.to_string(),
                asked,
                began: None,
                ended: asked,
                cores: of.cores,
                how: HoldEnd::Failed,
                unseen: false,
                disturbed: false,
                runner_checks_complete: None,
            },
            taken: Taken::default(),
            said: false,
            runners: None,
            engine_only,
            queue,
            paused_wait_ms: 0,
            too_long: of.too_long,
        })
    }

    /// Reserves an engine-only machine before any startup effects can dispatch new work.
    pub(crate) fn register_recovery(&self, target: &RecoveryTarget) {
        self.accounts
            .edit(&target.machine, |account| account.recovering.push(target.clone()));
    }

    /// Records clearance of one startup check.
    pub(crate) fn clear_recovery(&self, target: &RecoveryTarget) {
        self.accounts
            .edit(&target.machine, |account| account.unregister(target));
    }

    /// Ends one startup check by a fault and keeps the machine closed until the next start. The first fault of a
    /// machine in this launch is the one that is reported: `said` makes its words from the workflows still
    /// unconfirmed on the machine, the failed one among them, and they are given back to report once.
    pub(crate) fn fail_recovery(
        &self,
        target: &RecoveryTarget,
        said: impl FnOnce(&BTreeSet<RecoveryTarget>) -> String,
    ) -> Option<String> {
        let mut report = None;
        self.accounts.edit(&target.machine, |account| {
            if account.recovery_fault.is_none() {
                let words = said(&account.recovering.iter().cloned().collect());
                account.recovery_fault = Some(words.clone());
                report = Some(words);
            }
            account.unregister(target);
        });
        report
    }

    /// Whether every candidate has a recovery fault, and the first of the reported reasons.
    pub(crate) fn recovery_fault(&self, declared: &[String]) -> Option<String> {
        let accounts = self.accounts.lock();
        let fault = |label: &String| accounts.get(label)?.recovery_fault.as_ref();
        let first = fault(declared.first()?)?;
        declared
            .iter()
            .all(|label| fault(label).is_some())
            .then(|| first.clone())
    }

    /// Recovery reads stop when every machine they serve has already reported a fault in this launch.
    pub(crate) async fn recovery_stopped(&self, labels: &[String]) {
        let mut changed = self.changes();
        while self.recovery_fault(labels).is_none() {
            if changed.changed().await.is_err() {
                return;
            }
        }
    }

    /// An earlier run can choose the machine for a group of workflows. Any fresh dispatch in that group still
    /// waits for startup recovery on the chosen machine.
    pub(crate) async fn wait_for_recovery(&self, label: &str, stop: &Stop) -> Result<bool, Failed> {
        if !self.is_engine_only(label) {
            return Ok(true);
        }
        let mut changed = self.changes();
        loop {
            {
                let accounts = self.accounts.lock();
                let Some(account) = accounts.get(label) else {
                    return Ok(true);
                };
                if let Some(why) = &account.recovery_fault {
                    return Err(Failed::refused(why));
                }
                if account.recovering.is_empty() {
                    return Ok(true);
                }
            }
            tokio::select! {
                () = stop.told() => return Ok(false),
                result = changed_again(&mut changed) => result?,
            }
        }
    }

    /// No machine yet, the time a wait begins read from the clock given, and no machine engine-only.
    pub fn new(clock: Arc<dyn Clock>) -> Machines {
        Machines {
            history: service::machine::History::new(clock.clone()),
            sampling: OnceLock::new(),
            writers: Mutex::default(),
            clock,
            of: Mutex::new(BTreeMap::new()),
            engine_only: service::Swap::new(BTreeSet::new()),
            accounts: Arc::new(Accounts {
                of: Mutex::new(BTreeMap::new()),
                changed: watch::Sender::new(0),
            }),
        }
    }

    /// The machines, those of these labels being the ones on which every job is dispatched by the engine.
    #[must_use]
    pub fn engine_only(self, labels: impl IntoIterator<Item = String>) -> Machines {
        self.set_engine_only(labels);
        self
    }

    /// Makes the machines of these labels the ones on which every job is dispatched by the engine, in place of those that
    /// were: what a use of the machines that begins from now takes.
    pub fn set_engine_only(&self, labels: impl IntoIterator<Item = String>) {
        self.engine_only.set(labels.into_iter().collect());
    }

    /// Whether every job on the machine of this label is dispatched by the engine, as the installation says.
    pub(crate) fn is_engine_only(&self, label: &str) -> bool {
        self.engine_only.get().contains(label)
    }

    /// Whether a measurement placed on the machine of this label takes the machine's gate, so that its workflow is told
    /// to ([`flow::agents::MEASURED_GATE`]): a self-hosted machine the installation does not name engine-only, where
    /// jobs the engine does not dispatch run too. On GitHub's own machines each run has a machine of its own, and on an
    /// engine-only one the engine empties the machine itself.
    pub(crate) fn takes_the_gate(&self, label: &str) -> bool {
        label != HOSTED && !self.is_engine_only(label)
    }

    fn enqueue(&self, label: &str, stop: &Stop) -> Result<Queue, String> {
        let state = stop.measurement();
        let mut accounts = self.accounts.lock();
        let publication = state.as_ref().map(MeasurementWatch::lock_publication);
        let asked = self.now()?;
        // default: a slice with no status of its work is never paused, so it has no pause to follow and no visit to end,
        // as `WaitingSlice::eligible` reads it.
        let (pause, ended) = state.as_ref().map_or((0, None), |state| {
            let status = state.receiver.borrow();
            let ended = if status.paused {
                Arc::new(OnceLock::from(asked))
            } else {
                status.visit_end()
            };
            (status.pause, Some(ended))
        });
        let account = accounts.entry(label.to_string()).or_default();
        let id = account.next;
        account.next += 1;
        account.queued.insert(
            id,
            WaitingSlice {
                state: state.clone(),
                pause,
                ended: ended.clone(),
            },
        );
        drop(publication);
        drop(accounts);
        self.accounts.changed.send_modify(|n| *n += 1);
        Ok(Queue {
            accounts: self.accounts.clone(),
            machine: label.to_string(),
            id,
            asked,
            slice: WaitingSlice { state, pause, ended },
        })
    }

    /// The time now, as the clock the machines were made with reads it.
    pub(crate) fn now(&self) -> Result<Time, String> {
        self.clock
            .now()
            .map_err(|why| format!("the time cannot be read: {why}"))
    }

    /// The machine a measurement is asked for on, of those its declaration names: the first that no other measurement
    /// holds closed, or else the first.
    pub(crate) fn measurement_machine<'a>(&self, declared: &'a [String]) -> &'a str {
        let account = self.accounts.lock();
        let allowed = || {
            declared.iter().filter(|machine| {
                !account
                    .get(machine.as_str())
                    .is_some_and(|kept| kept.recovery_fault.is_some())
            })
        };
        let open = allowed().find(|machine| {
            !self.is_engine_only(machine) || !account.get(machine.as_str()).is_some_and(Account::closed)
        });
        open.or_else(|| allowed().next())
            .or(declared.first())
            // default: a declaration that names no machine is refused where it is read, so `declared` is never empty here.
            .map_or("", String::as_str)
    }

    /// Tells, by a count that goes up, that the account of a machine changed.
    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.accounts.changed.subscribe()
    }

    /// How many runs the engine placed on the machine that have not ended.
    pub(crate) fn placed(&self, label: &str) -> usize {
        // default: a machine with no account has had no run placed on it.
        self.accounts.lock().get(label).map_or(0, |account| account.placed)
    }

    /// Places a run on one of the machines declared, in one step with the check that the machine is open: the machine
    /// [`choose`] gives, or why none can be. `idle` says what is known of the runners of a machine that are idle, as
    /// GitHub lists them.
    pub(crate) fn place(
        &self,
        declared: &[String],
        built_on: Option<&str>,
        idle: &dyn Fn(&str) -> Idle,
    ) -> Result<Placed, Wait> {
        let mut account = self.accounts.lock();
        let candidates: Vec<Candidate<'_>> = (declared.iter())
            .map(|machine| {
                let kept = account.get(machine);
                Candidate {
                    machine,
                    closed: self.is_engine_only(machine) && kept.is_some_and(Account::closed),
                    idle: match idle(machine.as_str()) {
                        Idle::Known(idle) => {
                            // default: a machine with no account has no run placed on it that has not started.
                            Idle::Known(idle.saturating_sub(kept.map_or(0, |kept| kept.unstarted as u32)))
                        }
                        Idle::Unlimited => Idle::Unlimited,
                    },
                }
            })
            .collect();
        let Some((place, why)) = choose(&candidates, built_on) else {
            // default: a declaration that names no machine is refused where it is read, so `declared` is never empty here.
            let machine = declared.first().cloned().unwrap_or_default();
            let behind = account.get(&machine).and_then(Account::holder);
            return Err(Wait { machine, behind });
        };
        let machine = declared[place].clone();
        let kept = account.entry(machine.clone()).or_default();
        kept.placed += 1;
        kept.unstarted += 1;
        drop(account);
        self.accounts.changed.send_modify(|n| *n += 1);
        Ok(Placed {
            accounts: self.accounts.clone(),
            machine,
            why,
            started: AtomicBool::new(false),
            reach: false,
        })
    }

    /// Only one writer of a work may ask for a slot. The remote lock also covers a previous engine.
    pub(super) async fn writer(&self, work: WorkNumber) -> tokio::sync::OwnedMutexGuard<()> {
        let lock = {
            // default: a poisoned lock over the map of writers is taken over, as its entries are only locks.
            let mut writers = self.writers.lock().unwrap_or_else(PoisonError::into_inner);
            writers.retain(|_, lock| lock.strong_count() > 0);
            match writers.get(&work).and_then(Weak::upgrade) {
                Some(lock) => lock,
                None => {
                    let lock = Arc::new(tokio::sync::Mutex::new(()));
                    writers.insert(work, Arc::downgrade(&lock));
                    lock
                }
            }
        };
        lock.lock_owned().await
    }

    pub(super) fn set_direct(&self, machine: &crate::settings::Direct) {
        self.accounts.edit(&format!("ssh/{}", machine.ssh), |account| {
            account.slots = Some(machine.slots);
            account.reach_slots = Some(machine.reach_slots);
        });
    }

    /// Reach has its own places. Give waiting direct requests first use of the machine.
    /// A reach check never joins their queue or takes one of their places.
    pub(super) fn reach(&self, machine: &crate::settings::Direct) -> Option<Placed> {
        let label = format!("ssh/{}", machine.ssh);
        let mut accounts = self.accounts.lock();
        let account = accounts.entry(label.clone()).or_default();
        if !account.queued.is_empty()
            || account.retry.is_some_and(|at| at > tokio::time::Instant::now())
            // default: before the first settings update use the limit of the machine we were given.
            || account.reaching >= account.reach_slots.unwrap_or(machine.reach_slots)
        {
            return None;
        }
        account.reaching += 1;
        Some(Placed {
            accounts: self.accounts.clone(),
            machine: label,
            why: Why::Only,
            started: AtomicBool::new(true),
            reach: true,
        })
    }

    /// Share the queue, placement count and wakeups across projects. A direct request needs a slot,
    /// not a measurement's exclusive turn. Dropping the wait or the placement gives it up.
    pub(super) async fn direct(
        &self,
        machine: &crate::settings::Direct,
        stop: &Stop,
    ) -> Result<Option<(Placed, Time)>, Failed> {
        self.direct_slot(machine, stop, true).await
    }

    pub(super) async fn whole(&self, label: &str) -> tokio::sync::OwnedMutexGuard<()> {
        let slot = self.accounts.lock().entry(label.into()).or_default().whole.clone();
        slot.lock_owned().await
    }

    pub(super) fn away(&self, label: &str) -> bool {
        self.accounts
            .lock()
            .get(label)
            .and_then(|a| a.retry)
            .is_some_and(|at| at > tokio::time::Instant::now())
    }

    pub(super) fn answered(&self, label: &str, reached: bool) -> bool {
        self.accounts.answered(label, reached)
    }

    /// Removal also takes a slot. It has no hosted alternative, so try it even during a backoff.
    pub(super) async fn removal(&self, machine: &crate::settings::Direct) -> Result<Placed, Failed> {
        let place = self.direct_slot(machine, &Stop::never(), false).await?;
        Ok(place.expect("only a check can go hosted").0)
    }

    async fn direct_slot(
        &self,
        machine: &crate::settings::Direct,
        stop: &Stop,
        can_go_hosted: bool,
    ) -> Result<Option<(Placed, Time)>, Failed> {
        let label = format!("ssh/{}", machine.ssh);
        let queue = self.enqueue(&label, stop)?;
        let mut changed = self.changes();
        let mut waiting = false;
        let place = loop {
            changed.borrow_and_update();
            {
                let mut accounts = self.accounts.lock();
                let account = accounts.get_mut(&label).expect("the request is queued");
                if can_go_hosted && account.retry.is_some_and(|at| at > tokio::time::Instant::now()) {
                    break None;
                }
                // default: a machine whose shared limit was never set takes the limit of the settings the request came with.
                if account.placed < account.slots.unwrap_or(machine.slots)
                    && account.queued.keys().next() == Some(&queue.id)
                {
                    account.placed += 1;
                    break Some((
                        Placed {
                            accounts: self.accounts.clone(),
                            machine: label,
                            why: Why::Only,
                            started: AtomicBool::new(true),
                            reach: false,
                        },
                        queue.asked,
                    ));
                }
            }
            if !waiting {
                waiting = true;
                stop.say(Some(Along::WaitsForMachine {
                    machine: label.clone(),
                    since: queue.asked.0,
                    behind: None,
                }));
            }
            changed_again(&mut changed).await?;
        };
        if waiting {
            stop.say(None);
        }
        Ok(place)
    }

    /// Places a run that is on a machine already, as a run asked for before the engine started again, which its title
    /// says: the machine is not asked whether it is open.
    pub(crate) fn place_found(&self, machine: &str) -> Placed {
        self.accounts.edit(machine, |account| {
            account.placed += 1;
            account.unstarted += 1;
        });
        Placed {
            accounts: self.accounts.clone(),
            machine: machine.to_string(),
            why: Why::Found,
            started: AtomicBool::new(false),
            reach: false,
        }
    }

    /// Counts a measurement whose workflow is already on the machine.
    pub(crate) fn measure_found(&self, machine: &str, held: TurnHeld) -> Turn {
        let mut key = (held.work, 0);
        self.accounts.edit(machine, |account| key = account.take(held));
        Turn {
            accounts: self.accounts.clone(),
            machine: machine.to_string(),
            key,
        }
    }

    /// The machine of this label, made the first time it is named.
    fn machine(&self, label: &str) -> Arc<Machine> {
        // default: a poisoned lock is taken over because the map of machines it guards is only added to and is sound.
        let mut of = self.of.lock().unwrap_or_else(PoisonError::into_inner);
        (of.entry(label.to_string()).or_insert_with(|| {
            Arc::new(Machine {
                sharing: Mutex::new(Vec::new()),
            })
        }))
        .clone()
    }

    /// Whether a measurement holds the turn on the machine of this label: no machine is held that no measurement ever
    /// asked for.
    pub(crate) fn held(&self, label: &str) -> bool {
        self.accounts
            .lock()
            .get(label)
            .is_some_and(|account| !account.active.is_empty())
    }

    /// How many slices wait unsubmitted on the machine of this label, whether or not their works may go on.
    #[cfg(test)]
    pub(crate) fn queued(&self, label: &str) -> usize {
        // default: a machine with no account has had no slice asked for it, so none waits.
        self.accounts
            .lock()
            .get(label)
            .map_or(0, |account| account.queued.len())
    }

    /// How many projects measure on the machine of this label, as they said; none where no project named it.
    #[cfg(test)]
    pub(crate) fn sharing(&self, label: &str) -> usize {
        // default: a poisoned lock is taken over to count, which is sound.
        let of = self.of.lock().unwrap_or_else(PoisonError::into_inner);
        of.get(label).map_or(0, |machine| {
            machine.sharing.lock().unwrap_or_else(PoisonError::into_inner).len()
        })
    }

    /// A project measures on the machine of this label, and `busy` lists its runs there. A project that says it again, as
    /// its declaration is read again, is listed once.
    pub fn share(&self, label: &str, busy: Weak<dyn Busy>) {
        let machine = self.machine(label);
        let mut sharing = machine
            .sharing
            .lock()
            // default: a poisoned lock is taken over to add to the list of projects sharing a machine, which is sound.
            .unwrap_or_else(PoisonError::into_inner);
        if !sharing.iter().any(|listed| Weak::ptr_eq(listed, &busy)) {
            sharing.push(busy);
        }
    }

    /// Waits for the turn without keeping a measurement record.
    #[cfg(test)]
    pub(crate) async fn turn(
        &self,
        label: &str,
        work: WorkNumber,
        poll: Duration,
        stop: &Stop,
    ) -> Result<Option<Turn>, Failed> {
        let queue = self.enqueue(label, stop)?;
        let held = TurnHeld {
            work,
            asking: "call/1".to_string(),
            measure: "measure".to_string(),
            began: None,
            too_long_ms: 60_000,
        };
        self.turn_asked(&queue, held, poll, stop, &mut Taken::default()).await
    }

    /// A pause ends the current visit to the queue. The same slice may queue again once the work resumes.
    pub(crate) async fn turn_held(&self, hold: &mut HoldRecord<'_>, poll: Duration) -> Result<Option<Turn>, Failed> {
        loop {
            let Some(queue) = &hold.queue else {
                return Ok(None);
            };
            let turn = self
                .turn_asked(queue, hold.held(), poll, hold.stop, &mut hold.taken)
                .await?;
            if turn.is_some() {
                hold.say_taken();
                hold.queue = None;
                return Ok(turn);
            }
            if queue.slice.eligible().is_some() {
                return Ok(None);
            }
            let ended = queue.slice.ended.as_deref().and_then(OnceLock::get).copied();
            hold.queue = None;
            hold.stop.say(None);
            // default: where no pause published the end of a visit that is no longer eligible, its end is not known and
            // it counts as ending where it asked: no wait is made up for it, so its paused wait adds none.
            let paused = hold.end_at(HoldEnd::Paused, ended.unwrap_or(hold.hold.asked).max(hold.hold.asked));
            hold.paused_wait_ms += paused.ended.0 - paused.asked.0;
            if !hold.stop.can_measure().await {
                return Ok(None);
            }
            let queue = self.enqueue(&hold.hold.machine, hold.stop)?;
            hold.hold.asked = queue.asked;
            hold.hold.visit += 1;
            hold.hold.how = HoldEnd::Failed;
            hold.hold.unseen = false;
            hold.taken = Taken::default();
            hold.said = false;
            hold.queue = Some(queue);
        }
    }

    async fn turn_asked(
        &self,
        queue: &Queue,
        held: TurnHeld,
        poll: Duration,
        stop: &Stop,
        taken: &mut Taken,
    ) -> Result<Option<Turn>, Failed> {
        let label = &queue.machine;
        let machine = self.machine(label);
        let engine_only = self.is_engine_only(label);
        let waits = |behind| Along::WaitsForMachine {
            machine: label.clone(),
            since: queue.asked.0,
            behind,
        };
        let mut changed = self.changes();
        let mut status = queue.slice.state.as_ref().map(|state| state.receiver.clone());
        let mut said = false;
        loop {
            changed.borrow_and_update();
            if queue.slice.eligible().is_none() {
                return Ok(None);
            }
            let (first, active) = {
                let accounts = self.accounts.lock();
                let account = &accounts[label];
                if let Some(why) = &account.recovery_fault {
                    return Err(Failed::refused(why));
                }
                let first = account.recovering.is_empty() && account.first() == Some(queue.id);
                (first, account.holder())
            };
            if !said || active.is_some() {
                stop.say_measurement_wait(waits(active.clone()), queue.slice.pause);
                said = true;
            }
            let changed_status = async {
                if let Some(status) = &mut status
                    && status.changed().await.is_ok()
                {
                    self.accounts.changed.send_modify(|n| *n += 1);
                    return;
                }
                std::future::pending::<()>().await;
            };
            tokio::pin!(changed_status);
            if !first || active.is_some() {
                tokio::select! {
                    biased;
                    () = stop.told() => return Ok(None),
                    () = &mut changed_status => {}
                    result = changed_again(&mut changed) => result?,
                }
                continue;
            }
            let clear = tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                () = &mut changed_status => continue,
                clear = self.drain(label, &machine, engine_only) => clear?,
            };
            if clear {
                let mut accounts = self.accounts.lock();
                // The service publishes all eligibility changes together. Keep that view through authorization.
                let publication = queue.slice.state.as_ref().map(MeasurementWatch::lock_publication);
                if queue.slice.eligible().is_none() {
                    return Ok(None);
                }
                let account = accounts.entry(label.clone()).or_default();
                if !account.recovering.is_empty()
                    || account.recovery_fault.is_some()
                    || account.first() != Some(queue.id)
                    || !account.active.is_empty()
                    || engine_only && account.placed != 0
                {
                    continue;
                }
                let began = self.now()?;
                account.queued.remove(&queue.id);
                let key = account.take(TurnHeld {
                    began: Some(began.0),
                    ..held.clone()
                });
                taken.began = Some(began);
                drop(publication);
                drop(accounts);
                self.accounts.changed.send_modify(|n| *n += 1);
                stop.say(None);
                return Ok(Some(Turn {
                    accounts: self.accounts.clone(),
                    machine: label.clone(),
                    key,
                }));
            }
            if self.placed(label) == 0 {
                // The stretch this turn is in did not begin with the engine's own turns.
                taken.foreign = true;
                stop.machine(label, Seen::Foreign);
            }
            stop.say_measurement_wait(waits(None), queue.slice.pause);
            tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                () = &mut changed_status => {}
                result = changed_again(&mut changed) => result?,
                () = tokio::time::sleep(poll) => {}
            }
        }
    }

    /// The engine's own placements can be ahead of GitHub's run list. On an engine-only machine also check the
    /// runners once there are no listed or placed runs, for jobs that the engine did not dispatch.
    async fn drain(&self, label: &str, machine: &Machine, engine_only: bool) -> Result<bool, Failed> {
        // default: a poisoned lock is taken over because the list of projects it guards is whole once it is changed.
        let sharing: Vec<Arc<dyn Busy>> = (machine.sharing.lock().unwrap_or_else(PoisonError::into_inner))
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        let mut going = false;
        for project in &sharing {
            going |= !project.going(label, engine_only).await?.is_empty();
        }
        if going || engine_only && self.placed(label) != 0 {
            return Ok(false);
        }
        if engine_only {
            for project in &sharing {
                if !project.busy_runners(label).await?.is_empty() {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

    use service::MeasurementStatus;

    use super::*;
    use crate::held::Held;

    /// A clock that always reads the same time.
    struct Still(u64);

    impl Clock for Still {
        fn now(&self) -> Result<Time, String> {
            Ok(Time(self.0))
        }
    }

    struct SetClock(AtomicU64);

    impl Clock for SetClock {
        fn now(&self) -> Result<Time, String> {
            Ok(Time(self.0.load(Ordering::SeqCst)))
        }
    }

    /// A project whose runs on a machine are as many as `going` says, each looked at counted, and whose busy runners are
    /// as many as `busy` says.
    #[derive(Default)]
    struct Runs {
        going: AtomicUsize,
        busy: AtomicUsize,
        looked: AtomicUsize,
        /// How many times the runners were listed.
        listed: AtomicUsize,
        /// GitHub cannot say which runners are busy.
        unreadable: AtomicBool,
    }

    impl Busy for Runs {
        fn going<'a>(
            &'a self,
            machine: &'a str,
            _engine_only: bool,
        ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
            self.looked.fetch_add(1, Ordering::SeqCst);
            let going = self.going.load(Ordering::SeqCst);
            Box::pin(async move { Ok((0..going).map(|n| format!("{machine}/{n}")).collect()) })
        }

        fn busy_runners<'a>(
            &'a self,
            machine: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
            self.listed.fetch_add(1, Ordering::SeqCst);
            if self.unreadable.load(Ordering::SeqCst) {
                return Box::pin(async { Err(Failed::passing("the runners cannot be listed")) });
            }
            let busy = self.busy.load(Ordering::SeqCst);
            Box::pin(async move { Ok((0..busy).map(|n| format!("{machine}-runner-{n}")).collect()) })
        }
    }

    const POLL: Duration = Duration::from_millis(5);

    // Whether a measurement's workflow is told to take the machine's gate is the installation's one answer: a
    // self-hosted machine it does not name engine-only takes it, and neither an engine-only machine, which the engine
    // empties itself, nor GitHub's own machines, one to each run, does. Fails where any of the three is answered the
    // other way. Nothing here waits or runs a program.
    #[test]
    fn a_self_hosted_machine_not_named_engine_only_takes_the_gate_and_no_other_machine_does() {
        let machines = Machines::new(Arc::new(Still(7))).engine_only(["nuc".to_string()]);
        assert!(machines.takes_the_gate("14900k"));
        assert!(!machines.takes_the_gate("nuc"));
        assert!(!machines.takes_the_gate(HOSTED));
    }

    #[tokio::test(start_paused = true)]
    async fn startup_recovery_blocks_both_kinds_of_dispatch_only_on_the_affected_machine() {
        let machines = Machines::new(Arc::new(Still(7))).engine_only(["nuc".to_string(), "other".to_string()]);
        let idle = |_: &str| Idle::Known(1);
        let nuc = ["nuc".to_string()];
        let target = |workflow: &str| RecoveryTarget {
            project: "project".to_string(),
            branch: "main".to_string(),
            workflow: workflow.to_string(),
            machine: "nuc".to_string(),
        };
        machines.register_recovery(&target("one.yml"));
        machines.register_recovery(&target("two.yml"));
        assert!(
            machines.place(&nuc, None, &idle).is_err(),
            "ordinary CI waits for recovery"
        );
        let other = ["other".to_string()];
        assert!(machines.place(&other, None, &idle).is_ok(), "another machine is open");

        let stop = Stop::never();
        let measurement = machines.turn("nuc", WorkNumber(12), POLL, &stop);
        tokio::pin!(measurement);
        tokio::select! {
            _ = &mut measurement => panic!("a new measurement was authorized during recovery"),
            () = tokio::task::yield_now() => {}
        }
        machines.clear_recovery(&target("one.yml"));
        tokio::select! {
            _ = &mut measurement => panic!("one clearance did not clear both startup checks"),
            () = tokio::task::yield_now() => {}
        }
        machines.clear_recovery(&target("two.yml"));
        let turn = measurement
            .await
            .unwrap()
            .expect("the recovered machine gives its turn");
        assert!(
            machines.place(&nuc, None, &idle).is_err(),
            "the authorized turn keeps CI out"
        );
        drop(turn);
        assert!(machines.place(&nuc, None, &idle).is_ok());
    }

    // The words of a machine's one report of a fault are made from every workflow its launch left unconfirmed on it, the
    // failed one among them and a cleared one not, and the next fault of the machine is not reported.
    #[test]
    fn the_first_fault_of_a_machine_names_every_workflow_still_unconfirmed_on_it_and_the_next_is_not_reported() {
        let machines = Machines::new(Arc::new(Still(7))).engine_only(["nuc".to_string(), "other".to_string()]);
        let target = |workflow: &str, machine: &str| RecoveryTarget {
            project: "project".to_string(),
            branch: "main".to_string(),
            workflow: workflow.to_string(),
            machine: machine.to_string(),
        };
        for (workflow, machine) in [
            ("one.yml", "nuc"),
            ("two.yml", "nuc"),
            ("three.yml", "nuc"),
            ("four.yml", "other"),
        ] {
            machines.register_recovery(&target(workflow, machine));
        }
        machines.clear_recovery(&target("three.yml", "nuc"));
        let said = |left: &BTreeSet<RecoveryTarget>| {
            left.iter()
                .map(|target| target.workflow.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(
            machines.fail_recovery(&target("two.yml", "nuc"), said).as_deref(),
            Some("one.yml two.yml"),
            "the report names the failed workflow and the one still unconfirmed, not the cleared one or another machine's"
        );
        assert_eq!(
            machines.fail_recovery(&target("one.yml", "nuc"), said),
            None,
            "a machine's later fault is not reported again"
        );
        let nuc = ["nuc".to_string()];
        assert_eq!(machines.recovery_fault(&nuc).as_deref(), Some("one.yml two.yml"));
        assert_eq!(machines.recovery_fault(&["other".to_string()]), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_confirmed_repair_moves_ahead_in_fifo_order_and_losing_confirmation_restores_ordinary_order() {
        let machines = Machines::new(Arc::new(Still(7)));
        let first = machines
            .turn("nuc", WorkNumber(1), POLL, &Stop::never())
            .await
            .unwrap()
            .unwrap();
        let ordinary = Stop::never();
        let (two, three) = (
            watch::channel(MeasurementStatus::default()),
            watch::channel(MeasurementStatus::default()),
        );
        let watched = |receiver| {
            let mut live = MeasurementWatch::fixed(false);
            live.receiver = receiver;
            Stop::never().measurements(Some(live), false)
        };
        let repair = watched(two.1);
        let later_repair = watched(three.1);
        let older = machines.enqueue("nuc", &ordinary).unwrap();
        let middle = machines.enqueue("nuc", &repair).unwrap();
        let last = machines.enqueue("nuc", &later_repair).unwrap();
        let next = || machines.accounts.lock()["nuc"].first();
        assert_eq!(next(), Some(older.id));
        three.0.send_modify(|state| state.repairs_main = true);
        assert_eq!(next(), Some(last.id), "a newly confirmed repair moves ahead");
        two.0.send_modify(|state| state.repairs_main = true);
        assert_eq!(next(), Some(middle.id), "repairs keep their original FIFO order");
        assert!(machines.held("nuc"), "priority does not take away the current turn");
        two.0.send_modify(|state| state.repairs_main = false);
        three.0.send_modify(|state| state.repairs_main = false);
        assert_eq!(
            next(),
            Some(older.id),
            "ordinary order resumes when confirmation is lost"
        );
        two.0.send_modify(|state| state.repairs_main = true);
        drop(first);
        let turn = machines
            .turn_asked(&middle, held_of(3), POLL, &repair, &mut Taken::default())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(next(), Some(older.id));
        drop(turn);
    }

    #[tokio::test(start_paused = true)]
    async fn a_pause_during_drain_ends_the_visit_even_if_the_state_changes_again_before_it_is_read() {
        let clock = Arc::new(SetClock(AtomicU64::new(1000)));
        let at = |now| clock.0.store(now, Ordering::SeqCst);
        let machines = Machines::new(clock.clone()).engine_only(["nuc".to_string()]);
        let only = ["nuc".to_string()];
        let ci = machines
            .place(&only, None, &plenty)
            .expect("ordinary CI is placed first");
        let mut live = MeasurementWatch::fixed(false);
        let (state, receiver) = watch::channel(MeasurementStatus::default());
        live.receiver = receiver;
        let stop = Stop::never().measurements(Some(live), false);
        let mut hold = machines
            .hold(
                &stop,
                HoldOf {
                    machine: "nuc",
                    ..of_3()
                },
            )
            .expect("asked");
        let mut waiting = Box::pin(machines.turn_held(&mut hold, POLL));
        tokio::select! {
            biased;
            _ = &mut waiting => panic!("the slice must drain CI already placed on the machine"),
            () = tokio::task::yield_now() => {}
        }
        at(2500);
        state.send_modify(|status| status.pause_at(Time(2500)));
        drop(machines.place(&only, None, &plenty).expect("pause opens the machine"));
        state.send_modify(|status| status.paused = false);
        state.send_modify(|status| status.pause_at(Time(4500)));
        at(7000);
        state.send_modify(|status| status.paused = false);
        tokio::select! {
            biased;
            _ = &mut waiting => panic!("the resumed slice must still drain CI"),
            () = tokio::task::yield_now() => {}
        }
        assert!(
            machines.place(&only, None, &plenty).is_err(),
            "the resumed slice queues again"
        );
        at(9000);
        drop(ci);
        let turn = waiting.as_mut().await.expect("the drain worked").expect("one turn");
        drop(waiting);
        at(10000);
        let ended = hold.end(HoldEnd::Finished).expect("the turn ended");
        assert_eq!(hold.paused_wait_ms, 1500, "the first pause ends the old visit");
        assert_eq!(ended.visit, 1, "only two visits were enqueued");
        assert_eq!(
            (ended.asked, ended.began, ended.ended),
            (Time(7000), Some(Time(9000)), Time(10000))
        );
        assert!(
            machines.place(&only, None, &plenty).is_err(),
            "the authorized slice still holds its turn"
        );
        drop(turn);
        assert!(machines.place(&only, None, &plenty).is_ok());
    }

    // Three requests for one machine take their turns one at a time in the order they came, each turn given only once
    // the one before it is let go of; a request for another machine waits for none of them. Nothing here runs a
    // program, so its waits pass on the stopped clock; the one test of the order of the turns.
    #[tokio::test(start_paused = true)]
    async fn requests_for_one_machine_take_their_turns_one_at_a_time_in_the_order_they_came() {
        let machines = Arc::new(Machines::new(Arc::new(Still(7))));
        let first = machines
            .turn("14900k", WorkNumber(1), POLL, &Stop::never())
            .await
            .unwrap()
            .expect("a turn");
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        for n in 1..=2 {
            let (machines, to) = (machines.clone(), to.clone());
            tokio::spawn(async move {
                let turn = machines.turn("14900k", WorkNumber(10 + n), POLL, &Stop::never()).await;
                to.send((n, "turn")).expect("sent");
                tokio::time::sleep(Duration::from_millis(20)).await;
                to.send((n, "done")).expect("sent");
                drop(turn);
            });
            // The second asks after the first has begun to wait.
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let other = machines
            .turn("other", WorkNumber(2), POLL, &Stop::never())
            .await
            .unwrap();
        assert!(other.is_some(), "another machine waits for none");
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(came.try_recv().is_err(), "nobody has the turn while the first holds it");
        drop(first);
        let mut order = Vec::new();
        for _ in 0..4 {
            order.push(came.recv().await.expect("said"));
        }
        assert_eq!(order, [(1, "turn"), (1, "done"), (2, "turn"), (2, "done")]);
    }

    // The one whose turn it is waits while a project sharing the machine lists a run there that has not completed, of
    // whichever project, looking again until none is; a project that measures on another machine is not looked at.
    // Its waits pass on the stopped clock; the one test that a run the turns do not know of holds the machine.
    #[tokio::test(start_paused = true)]
    async fn the_turn_waits_while_any_project_lists_a_run_on_the_machine_that_has_not_completed() {
        let machines = Machines::new(Arc::new(Still(7)));
        let (firn, whitefoot, elsewhere) = (
            Arc::new(Runs::default()),
            Arc::new(Runs::default()),
            Arc::new(Runs::default()),
        );
        let weak = |runs: &Arc<Runs>| Arc::downgrade(runs) as Weak<dyn Busy>;
        machines.share("14900k", weak(&firn));
        machines.share("14900k", weak(&whitefoot));
        machines.share("other", weak(&elsewhere));
        whitefoot.going.store(1, Ordering::SeqCst);
        let stop = Stop::never();
        let waiting = machines.turn("14900k", WorkNumber(1), POLL, &stop);
        tokio::pin!(waiting);
        tokio::select! {
            _ = &mut waiting => panic!("the turn is given while a run of whitefoot's is on the machine"),
            () = tokio::time::sleep(Duration::from_millis(30)) => {}
        }
        assert!(whitefoot.looked.load(Ordering::SeqCst) >= 2, "it is looked at again");
        whitefoot.going.store(0, Ordering::SeqCst);
        assert!(waiting.await.unwrap().is_some());
        assert_eq!(elsewhere.looked.load(Ordering::SeqCst), 0);
    }

    // A turn the engine gives while a run it does not know is on the machine says so to the work's loop at each look, so
    // that the stretch of holding the turn it begins is not taken for one the engine saw begin; a turn given with no such
    // run says nothing of the kind. Its waits pass on the stopped clock; the one test of that report.
    #[tokio::test(start_paused = true)]
    async fn a_turn_given_beside_a_run_the_engine_does_not_know_says_so_at_each_look_and_one_given_clear_says_nothing()
    {
        let machines = Machines::new(Arc::new(Still(7)));
        let whitefoot = Arc::new(Runs::default());
        machines.share("14900k", Arc::downgrade(&whitefoot) as Weak<dyn Busy>);
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::RoundReply::new(WorkNumber(1), decide::RunId(1), to);
        let stop = Stop::never().hosting(reply.hosting());
        let machine_said = |came: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>| {
            let mut said = Vec::new();
            while let Ok(message) = came.try_recv() {
                if let service::Message::Machine { work, machine, seen } = message {
                    said.push((work, machine, seen));
                }
            }
            said
        };
        // A turn with no run on the machine says nothing.
        let clear = machines.turn("14900k", WorkNumber(1), POLL, &stop).await.unwrap();
        assert!(clear.is_some());
        assert_eq!(machine_said(&mut came), []);
        drop(clear);
        // A run the engine does not know is on the machine: the turn waits for it, and says so at each look.
        whitefoot.going.store(1, Ordering::SeqCst);
        let waiting = machines.turn("14900k", WorkNumber(1), POLL, &stop);
        tokio::pin!(waiting);
        tokio::select! {
            _ = &mut waiting => panic!("the turn is given while a run of whitefoot's is on the machine"),
            () = tokio::time::sleep(Duration::from_millis(30)) => {}
        }
        let said = machine_said(&mut came);
        assert!(said.len() >= 2, "said at each look: {said:?}");
        assert!(
            said.iter().all(|(work, machine, seen)| *work == WorkNumber(1)
                && machine == "14900k"
                && *seen == driver::load::Seen::Foreign),
            "{said:?}"
        );
        whitefoot.going.store(0, Ordering::SeqCst);
        assert!(waiting.await.unwrap().is_some());
    }

    // A request that waits says that it waits for the machine, since when and behind which work, and says it again as
    // the work that has the turn changes; told to stop, it leaves the line and the next request is given the turn in
    // its place. Its waits pass on the stopped clock; the one test of what a wait says and of a stop while it waits.
    #[tokio::test(start_paused = true)]
    async fn a_request_says_behind_which_work_it_waits_and_leaves_the_line_when_told_to_stop() {
        let machines = Arc::new(Machines::new(Arc::new(Still(1_700_000_000_000))));
        let held: Held<u8, service::CallReply> = Held::new();
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(WorkNumber(3), decide::HaltId(4), to);
        let saying = reply.saying();
        let stop = held.hold(1, reply).expect("held").saying(saying);
        let first = (machines.turn("14900k", WorkNumber(9), POLL, &Stop::never()).await).unwrap();
        let second = {
            let machines = machines.clone();
            tokio::spawn(async move {
                let turn = machines.turn("14900k", WorkNumber(4), POLL, &Stop::never()).await;
                tokio::time::sleep(Duration::from_secs(60)).await;
                drop(turn);
            })
        };
        tokio::time::sleep(Duration::from_millis(10)).await;
        let waits = {
            let machines = machines.clone();
            tokio::spawn(
                async move { (machines.turn("14900k", WorkNumber(3), POLL, &stop).await).map(|t| t.is_some()) },
            )
        };
        tokio::time::sleep(Duration::from_millis(10)).await;
        let behind = |work: u64| {
            Some(Along::WaitsForMachine {
                machine: "14900k".to_string(),
                since: 1_700_000_000_000,
                behind: Some(held_of(work)),
            })
        };
        let mut said = || match came.try_recv() {
            Ok(service::Message::Along { along, .. }) => along,
            _ => panic!("where it stands is said"),
        };
        assert_eq!(said(), behind(9));
        drop(first);
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(said(), behind(4), "the work whose turn came is said");
        let (to, _) = tokio::sync::mpsc::unbounded_channel();
        held.stop(1, service::CallReply::new(WorkNumber(3), decide::HaltId(4), to));
        assert!(!waits.await.expect("ends").unwrap(), "told to stop, it has no turn");
        second.abort();
        let _ = second.await;
        let next = (machines.turn("14900k", WorkNumber(5), POLL, &Stop::never()).await).unwrap();
        assert!(next.is_some(), "the line goes on without the one that left it");
    }

    /// A clock that reads ten milliseconds later each time it is read, from ten.
    struct Stepping(std::sync::atomic::AtomicU64);

    impl Clock for Stepping {
        fn now(&self) -> Result<Time, String> {
            Ok(Time(self.0.fetch_add(10, Ordering::SeqCst) + 10))
        }
    }

    /// The turn of a work as `Machines::turn` takes it, begun at the time the stopped clock reads.
    fn held_of(work: u64) -> TurnHeld {
        TurnHeld {
            work: WorkNumber(work),
            asking: "call/1".to_string(),
            measure: "measure".to_string(),
            began: Some(1_700_000_000_000),
            too_long_ms: 60_000,
        }
    }

    /// The request of a measurement of the work 3 for the machine `14900k`.
    fn of_3() -> HoldOf<'static> {
        HoldOf {
            machine: "14900k",
            work: WorkNumber(3),
            asking: "call/4".to_string(),
            measure: "rust-build",
            again: 0,
            slice: 0,
            visit: 0,
            cores: Some(1),
            too_long: Duration::from_secs(60),
        }
    }

    // A work that waits behind its own other call is told that call, so that it is not read as waiting for itself.
    #[tokio::test(start_paused = true)]
    async fn a_wait_names_the_call_and_the_measurement_that_have_the_turn() {
        let machines = Machines::new(Arc::new(Still(1_000)));
        let never = Stop::never();
        let mut first = machines.hold(&never, of_3()).unwrap();
        let _turn = machines.turn_held(&mut first, POLL).await.unwrap().expect("a turn");
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(WorkNumber(3), decide::HaltId(9), to);
        let stop = Stop::never().saying(reply.saying());
        let other = HoldOf {
            asking: "call/9".to_string(),
            ..of_3()
        };
        let mut second = machines.hold(&stop, other).unwrap();
        {
            let waiting = machines.turn_held(&mut second, POLL);
            tokio::pin!(waiting);
            tokio::select! {
                biased;
                _ = &mut waiting => panic!("the turn is taken"),
                () = tokio::task::yield_now() => {}
            }
        }
        let behind = std::iter::from_fn(|| came.try_recv().ok()).find_map(|message| match message {
            service::Message::Along {
                along: Some(Along::WaitsForMachine { behind, .. }),
                ..
            } => behind,
            _ => None,
        });
        assert_eq!(
            behind,
            Some(TurnHeld {
                work: WorkNumber(3),
                asking: "call/4".to_string(),
                measure: "rust-build".to_string(),
                began: Some(1_000),
                too_long_ms: 60_000,
            })
        );
    }

    // A request whose turn is kept reads the clock once for when it asked, which its wait says as the time it began, once
    // for when it took the turn and once for when it ended, and says its turn once as it ended: said again, or dropped
    // after, it says nothing more. Its waits pass on the stopped clock; the one test of the times of a turn kept.
    #[tokio::test(start_paused = true)]
    async fn a_request_kept_reads_the_clock_for_when_it_asked_took_the_turn_and_ended_and_says_it_once() {
        let machines = Machines::new(Arc::new(Stepping(std::sync::atomic::AtomicU64::new(0))));
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(WorkNumber(3), decide::HaltId(4), to);
        let stop = Stop::never().hosting(reply.hosting()).saying(reply.saying());
        let mut hold = machines.hold(&stop, of_3()).unwrap();
        let turn = machines.turn_held(&mut hold, POLL).await.unwrap().expect("a turn");
        let ended = hold.end(HoldEnd::Finished).unwrap();
        assert_eq!(
            (ended.asked, ended.began, ended.ended),
            (Time(10), Some(Time(20)), Time(30))
        );
        assert_eq!(
            (ended.how, ended.cores, ended.unseen),
            (HoldEnd::Finished, Some(1), false)
        );
        assert_eq!(
            hold.end(HoldEnd::Failed).unwrap(),
            ended,
            "said once, as it first ended"
        );
        drop(hold);
        drop(turn);
        let mut kept = Vec::new();
        let mut waited_since = None;
        while let Ok(message) = came.try_recv() {
            match message {
                service::Message::Machine {
                    seen: Seen::Held(turn), ..
                } => kept.push(turn),
                service::Message::Along {
                    along: Some(Along::WaitsForMachine { since, .. }),
                    ..
                } => waited_since = Some(since),
                _ => {}
            }
        }
        assert_eq!(kept, [ended]);
        assert_eq!(waited_since, Some(10), "its wait began when it asked");
    }

    // A request dropped before it said how it ended, as one that failed or was cut off, says its turn ended as failed; one
    // that was told to stop leaves the line and is said as stopped, with the turn never taken.
    #[tokio::test(start_paused = true)]
    async fn a_request_dropped_says_its_turn_ended_as_failed_and_one_told_to_stop_as_stopped() {
        let machines = Machines::new(Arc::new(Stepping(std::sync::atomic::AtomicU64::new(0))));
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(WorkNumber(3), decide::HaltId(4), to);
        let stop = Stop::never().hosting(reply.hosting());
        drop(machines.hold(&stop, of_3()).unwrap());
        let mut stopped = machines.hold(&stop, HoldOf { again: 1, ..of_3() }).unwrap();
        stopped.end(HoldEnd::Stopped).unwrap();
        drop(stopped);
        let mut ways = Vec::new();
        while let Ok(message) = came.try_recv() {
            if let service::Message::Machine {
                seen: Seen::Held(turn), ..
            } = message
            {
                ways.push((turn.again, turn.how, turn.began));
            }
        }
        assert_eq!(ways, [(0, HoldEnd::Failed, None), (1, HoldEnd::Stopped, None)]);
    }

    // A turn given while a run the turns do not know is on the machine is said as one the engine did not see all of; a
    // turn given clear is not. Its waits pass on the stopped clock; the one test of what a turn kept says of what it saw.
    #[tokio::test(start_paused = true)]
    async fn a_turn_kept_that_waited_for_a_run_the_engine_does_not_know_is_said_unseen_and_one_given_clear_is_not() {
        let machines = Machines::new(Arc::new(Still(7)));
        let whitefoot = Arc::new(Runs::default());
        machines.share("14900k", Arc::downgrade(&whitefoot) as Weak<dyn Busy>);
        let stop = Stop::never();
        let mut clear = machines.hold(&stop, of_3()).unwrap();
        let turn = machines.turn_held(&mut clear, POLL).await.unwrap().expect("a turn");
        assert!(!clear.end(HoldEnd::Finished).unwrap().unseen);
        drop(turn);
        whitefoot.going.store(1, Ordering::SeqCst);
        let mut beside = machines.hold(&stop, HoldOf { again: 1, ..of_3() }).unwrap();
        {
            let waiting = machines.turn_held(&mut beside, POLL);
            tokio::pin!(waiting);
            tokio::select! {
                _ = &mut waiting => panic!("the turn is given while a run of whitefoot's is on the machine"),
                () = tokio::time::sleep(Duration::from_millis(30)) => {}
            }
            whitefoot.going.store(0, Ordering::SeqCst);
            assert!(waiting.await.unwrap().is_some());
        }
        assert!(beside.end(HoldEnd::Finished).unwrap().unseen);
    }

    /// A machine as `choose` sees it.
    fn open(machine: &str, idle: Idle) -> Candidate<'_> {
        Candidate {
            machine,
            closed: false,
            idle,
        }
    }

    // Where the machines are chosen from: the work's build first where it has an idle runner, else the first that has
    // one; where none has one the run queues on the work's build, else on the first; GitHub's own machines are never
    // the work's build; a closed machine is never chosen, and where every one is closed there is none. Pure, so each
    // rule is one case; the one test of the rule.
    #[test]
    fn a_run_is_placed_on_the_machine_of_the_works_build_that_has_an_idle_runner_else_the_first_that_has_one() {
        let (a, b) = ("a", "b");
        // The only machine declared is the only one chosen, whatever it has idle.
        assert_eq!(choose(&[open(a, Idle::Known(0))], None), Some((0, Why::Only)));
        // A machine whose idle runners are not known is none that has one, though it is the work's build: the run goes
        // to GitHub's own machines, which have no limit, and to the build again where it has an idle runner.
        assert_eq!(
            choose(&[open(a, Idle::Known(0)), open(HOSTED, Idle::Unlimited)], Some(a)),
            Some((1, Why::First))
        );
        assert_eq!(
            choose(&[open(a, Idle::Known(2)), open(HOSTED, Idle::Unlimited)], Some(a)),
            Some((0, Why::BuildHere))
        );
        // The work's build is on the second and it has an idle runner: it is chosen over the first, which has one too.
        assert_eq!(
            choose(&[open(a, Idle::Known(2)), open(b, Idle::Known(1))], Some(b)),
            Some((1, Why::BuildHere))
        );
        // The work's build has no idle runner: the first that has one.
        assert_eq!(
            choose(&[open(a, Idle::Known(2)), open(b, Idle::Known(0))], Some(b)),
            Some((0, Why::First))
        );
        // No build known: the first with an idle runner; a machine with no limit counts as idle.
        assert_eq!(
            choose(&[open(a, Idle::Known(0)), open(b, Idle::Unlimited)], None),
            Some((1, Why::First))
        );
        // None has an idle runner: the run queues where the work's build is, else on the first.
        assert_eq!(
            choose(&[open(a, Idle::Known(0)), open(b, Idle::Known(0))], Some(b)),
            Some((1, Why::Queued))
        );
        assert_eq!(
            choose(&[open(a, Idle::Known(0)), open(b, Idle::Known(0))], None),
            Some((0, Why::Queued))
        );
        // The work's latest run was on GitHub's own machines, which keep no build and, with no limit, are always idle:
        // the first with an idle runner takes the run, so the owner's machine where it has one, else GitHub's own.
        assert_eq!(
            choose(&[open(a, Idle::Known(1)), open(HOSTED, Idle::Unlimited)], Some(HOSTED)),
            Some((0, Why::First))
        );
        assert_eq!(
            choose(&[open(a, Idle::Known(0)), open(HOSTED, Idle::Unlimited)], Some(HOSTED)),
            Some((1, Why::First))
        );
        // A closed machine is never chosen, the work's build or not.
        let closed = Candidate {
            closed: true,
            ..open(b, Idle::Known(5))
        };
        assert_eq!(
            choose(&[open(a, Idle::Known(0)), closed], Some(b)),
            Some((0, Why::Queued))
        );
        assert_eq!(choose(&[closed], None), None, "every machine closed");
        assert_eq!(choose(&[], None), None, "no machine");
    }

    /// Machines whose `nuc` is engine-only.
    fn engine_only_nuc() -> Machines {
        Machines::new(Arc::new(Still(7))).engine_only(["nuc".to_string()])
    }

    /// Where the runners of every machine are idle.
    fn plenty(_: &str) -> Idle {
        Idle::Known(8)
    }

    // The machines the installation names engine-only are what the settings last gave them: the same machines, with their
    // count of runs, take another set in place of the one they had, and a measurement placed on a machine takes the gate
    // as that set says. Fails where the set the machines were made with is kept.
    #[test]
    fn the_machines_named_engine_only_are_those_the_settings_last_gave_the_same_machines() {
        let machines = engine_only_nuc();
        assert!(machines.is_engine_only("nuc") && !machines.takes_the_gate("nuc"));
        assert!(!machines.is_engine_only("14900k") && machines.takes_the_gate("14900k"));
        machines.set_engine_only(["14900k".to_string()]);
        assert!(!machines.is_engine_only("nuc") && machines.takes_the_gate("nuc"));
        assert!(machines.is_engine_only("14900k") && !machines.takes_the_gate("14900k"));
    }

    // The account counts the runs placed on a machine until each is dropped, and the idle runners a machine is chosen by
    // lose the runs placed there that have not started. Nothing here runs a program or waits; the one test of the count.
    #[test]
    fn the_account_counts_the_runs_placed_until_each_is_dropped_and_takes_those_not_started_from_the_idle_runners() {
        let machines = engine_only_nuc();
        let declared = ["14900k".to_string(), "nuc".to_string()];
        let first = machines.place(&declared, None, &|_| Idle::Known(1)).expect("placed");
        assert_eq!((first.machine(), first.why()), ("14900k", Why::First));
        assert_eq!(machines.placed("14900k"), 1);
        // Its one idle runner is taken by the run just placed, which has not started: the next goes where one is idle.
        let second = machines.place(&declared, None, &|_| Idle::Known(1)).expect("placed");
        assert_eq!(second.machine(), "nuc");
        // A run that has started no longer takes an idle runner from the count GitHub's list gives.
        first.started();
        let third = machines.place(&declared, None, &|_| Idle::Known(1)).expect("placed");
        assert_eq!((third.machine(), third.why()), ("14900k", Why::First));
        drop((first, second, third));
        assert_eq!((machines.placed("14900k"), machines.placed("nuc")), (0, 0));
    }

    // A measurement closes an engine-only machine from its request to its end, however it ends, and a run is then placed
    // elsewhere, or waits where there is no other; a machine that is not engine-only is never closed. Its waits pass on
    // the stopped clock; the one test of closing and opening.
    #[tokio::test(start_paused = true)]
    async fn a_measurement_closes_an_engine_only_machine_from_its_request_to_its_end_and_no_other_machine() {
        let machines = engine_only_nuc();
        let stop = Stop::never();
        let declared = ["nuc".to_string(), "14900k".to_string()];
        let hold = machines
            .hold(
                &stop,
                HoldOf {
                    machine: "nuc",
                    ..of_3()
                },
            )
            .unwrap();
        let placed = machines.place(&declared, None, &plenty).expect("placed");
        assert_eq!(
            placed.machine(),
            "14900k",
            "the machine the measurement holds is skipped"
        );
        drop(placed);
        let only_nuc = ["nuc".to_string()];
        assert!(
            machines.place(&only_nuc, None, &plenty).is_err(),
            "the only machine is closed"
        );
        assert_eq!(
            machines.measurement_machine(&declared),
            "14900k",
            "a second measurement goes to the other"
        );
        drop(hold);
        let opened = machines
            .place(&only_nuc, None, &plenty)
            .expect("opened at the end of the request");
        assert_eq!(opened.machine(), "nuc");
        // Not engine-only: the same request closes nothing.
        let hold = machines.hold(&stop, of_3()).unwrap();
        let beside = machines
            .place(&["14900k".to_string()], None, &plenty)
            .expect("not closed");
        assert_eq!(beside.why(), Why::Only);
        drop(hold);
    }

    // A turn on an engine-only machine is given only once the runs the engine placed there have ended, though GitHub lists
    // none yet (a run just dispatched is not listed for some seconds), and once no run and no runner GitHub lists is busy;
    // a run or a runner it lists that the engine placed none of is a stretch it did not see begin. The runners are listed
    // only once the two before them say the machine is empty, not at each look while a run placed there or a run listed
    // on it is waited for. Fails where the turn is given early, or where the runners are listed in the waits for a placed
    // run and a listed run (each of about six looks here). Its waits pass on the stopped clock; the one test of the wait
    // for empty.
    #[tokio::test(start_paused = true)]
    async fn the_turn_on_an_engine_only_machine_waits_for_the_runs_placed_there_and_for_what_github_lists() {
        let machines = Arc::new(engine_only_nuc());
        let github = Arc::new(Runs::default());
        machines.share("nuc", Arc::downgrade(&github) as Weak<dyn Busy>);
        let declared = ["nuc".to_string()];
        let placed = machines.place(&declared, None, &plenty).expect("placed");
        let stop = Stop::never();
        let waiting = machines.turn("nuc", WorkNumber(1), POLL, &stop);
        tokio::pin!(waiting);
        tokio::select! {
            _ = &mut waiting => panic!("the turn is given while a run placed there has not ended"),
            () = tokio::time::sleep(Duration::from_millis(30)) => {}
        }
        assert_eq!(
            github.listed.load(Ordering::SeqCst),
            0,
            "the runners are not listed while a run placed there is waited for"
        );
        github.going.store(1, Ordering::SeqCst);
        drop(placed);
        tokio::select! {
            _ = &mut waiting => panic!("the turn is given while a run GitHub lists is on the machine"),
            () = tokio::time::sleep(Duration::from_millis(30)) => {}
        }
        assert_eq!(
            github.listed.load(Ordering::SeqCst),
            0,
            "the runners are not listed while a run listed on the machine is waited for"
        );
        github.going.store(0, Ordering::SeqCst);
        github.busy.store(1, Ordering::SeqCst);
        tokio::select! {
            _ = &mut waiting => panic!("the turn is given while a runner there is busy"),
            () = tokio::time::sleep(Duration::from_millis(30)) => {}
        }
        assert!(
            github.listed.load(Ordering::SeqCst) > 0,
            "the runners are listed once nothing else is waited for"
        );
        github.busy.store(0, Ordering::SeqCst);
        assert!(waiting.await.unwrap().is_some());
    }

    // Where GitHub cannot say which runners of an engine-only machine are busy, the turn is not given: the wait ends with
    // why GitHub could not say, since an unread list says nothing of the machine being empty. Fails where the turn is
    // given, or where the wait goes on without saying why.
    #[tokio::test(start_paused = true)]
    async fn the_turn_on_an_engine_only_machine_is_not_given_where_github_cannot_say_which_runners_are_busy() {
        let machines = Arc::new(engine_only_nuc());
        let github = Arc::new(Runs::default());
        github.unreadable.store(true, Ordering::SeqCst);
        machines.share("nuc", Arc::downgrade(&github) as Weak<dyn Busy>);
        let Err(failed) = machines.turn("nuc", WorkNumber(1), POLL, &Stop::never()).await else {
            panic!("the turn is given though the runners could not be listed")
        };
        assert_eq!(failed.why, "the runners cannot be listed");
    }

    // The placement and the closing are one order whichever comes first: a run placed before a measurement asks is waited
    // for by it, and a run asked for after it is not placed there. Run in both orders, with nothing between the two.
    #[tokio::test(start_paused = true)]
    async fn a_placement_and_a_close_are_ordered_and_the_turn_follows_the_placed_run_in_both_orders() {
        for placed_first in [true, false] {
            let machines = Arc::new(engine_only_nuc());
            let stop = Stop::never();
            let declared = ["nuc".to_string()];
            let (placed, hold) = match placed_first {
                true => {
                    let placed = machines
                        .place(&declared, None, &plenty)
                        .expect("placed before the close");
                    (
                        Some(placed),
                        machines
                            .hold(
                                &stop,
                                HoldOf {
                                    machine: "nuc",
                                    ..of_3()
                                },
                            )
                            .unwrap(),
                    )
                }
                false => {
                    let hold = machines
                        .hold(
                            &stop,
                            HoldOf {
                                machine: "nuc",
                                ..of_3()
                            },
                        )
                        .unwrap();
                    assert!(
                        machines.place(&declared, None, &plenty).is_err(),
                        "not placed after the close"
                    );
                    (None, hold)
                }
            };
            let mut hold = hold;
            let waiting = machines.turn_held(&mut hold, POLL);
            tokio::pin!(waiting);
            match placed {
                Some(placed) => {
                    tokio::select! {
                        _ = &mut waiting => panic!("the turn is given while the run placed first has not ended"),
                        () = tokio::time::sleep(Duration::from_millis(30)) => {}
                    }
                    drop(placed);
                    assert!(waiting.await.unwrap().is_some(), "{placed_first}");
                }
                None => assert!(waiting.await.unwrap().is_some(), "{placed_first}"),
            }
        }
    }
}
