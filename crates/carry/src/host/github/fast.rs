//! The project's workflows, which the engine runs by hand through the project's declaration (`ci` in
//! `wf-agents.toml`), always by their files on main, given the commit to run on, each run found by a value its
//! name holds, which is worked out from what asked for it; and what each reports, read from the JUnit XML it uploads
//! (`results`), never guessed from a log.
//!
//! The value is the same each time the same call of `run_tests` or the same round of the check asks for the same
//! workflow on the same commit with the same selection and manifest, and is had by no other: given again after the engine started again, the request
//! finds the run it asked for before and waits for it, or reads it where it has ended, and asks for a run again only
//! where it finds none but runs that were cancelled, which judged nothing.
//!
//! The run is looked for in the latest runs of the workflow, which are a hundred and say whether they are all there
//! are; where it is not among them, and they are not all and do not reach back to the time its call began, in every run
//! made since then, as GitHub gives them, a thousand at most. Once found it is followed by its number, so that runs
//! made after it do not hide it. Where those cannot show whether the run was made, the request fails and says so: a run
//! not found is not a run not made, and none is asked for again. The run a request has just asked for is looked for in
//! the latest runs alone.
//!
//! - fast: runs the tests and checks a request names, and builds only what they need, besides the tests the project's
//!   workflow runs beside a request. It runs the named tests and checks of a hosted `run_tests` and what the
//!   check before a merge runs again of what failed and of the tests new to the project that took longer in the full
//!   workflows than the project's limit for one test. Its result counts and says each test named, and says of the other
//!   tests of the run only those that did not pass, and each unit not built that no named test says.
//! - a measurement: the workflow a measurement the project declares names (`ci.measure.<name>`), run for each
//!   measurement a request names, on the commit, with the commit the work's change began from among its inputs where
//!   the declaration puts it there. It is run in slices, each a run of rounds of the pieces still measured, at most
//!   `slice_rounds` of them where the declaration says; each reports a row for each round, piece and side as a CSV
//!   file, which the engine reads by the measurement's contract (`metrics`). Once all the rounds of a look have run,
//!   after 6, 12, 24, ... rounds, the engine judges every comparison of a side with the reference by the interval of
//!   their ratios (`comparing`), until each piece has ended or the time the declaration gives the slices together is
//!   used. On a machine of the project's own, each slice waits for its turn (`machines`).
//! - full: the workflows that hold every job required to merge; the check before a merge runs them all together on the
//!   commit to merge, each once, or twice where a job of its run did not pass with no failed test of its own to explain
//!   it ([`to_run_again`]; where only the job that sums up the others did not pass, that job alone is run again in its
//!   own run, [`how_again`]; where a run's results say a unit failed in a way the same commit fails again
//!   ([`recurs`]), it is not run again), and nothing else runs them.
//!
//! A request of `run_tests` has a budget: the time the tests it names may take together, the project's `ci.fast.budget`
//! or else the one `run_tests.toml` gives every project. Where the medians of their times in the project's earlier fast
//! runs say that one of them, or all of them together, would take longer, nothing is run ([`over_budget`]); otherwise
//! the fast workflow is given the budget, where it takes it, and stops the tests when it is used up. A test with no
//! time in an earlier fast run is never refused. What the budget kept from running to its end is said apart from what
//! failed, and is no failure the check before a merge runs again: that check's runs are given no budget.
//!
//! What is said of a run: each test, with what became of it, how long it took and what a failed one said; and each
//! job of the workflow, with how it ended and, where it ran to a conclusion, the wall time GitHub records for it. A
//! run that names a test, or is a full workflow, and uploaded no JUnit the engine can read is said so: no result is
//! guessed from a log. A run that names no test, with a check passed, says that no test was named; with no JUnit file
//! it says none came, and with one it says which jobs sent one and which passed checks sent none. A job that failed
//! with no failed test of its own to say why, as a lint, is said with what the step that failed it printed, whole, read
//! from its log on GitHub with the engine's token (`log`); a log that cannot be read is said so, and nothing else.

mod report;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use driver::load::{RunnersSeen, Seen as OfMachine, UnreadableLayer};
use driver::machine_fault::NotPlaced;
use driver::red_main::{Known, RedCheck, RedTest};
use driver::timed::{Judged, Merge, slower, span};
use flow::agents::{
    Ci, CiFast, CiFull, Measurement, MeasurementWords, Resolution, ResultWords, RunWords, Slice, Tool, fill,
};
use store::{HoldEnd, LayerKind, MachineHold, RunnerLayer, WorkNumber};
use uuid::Uuid;

use super::api::{
    Api, Artifact, CancelReply, Check, DispatchInputs, DispatchReceipt, File, Outcome, Run, Runners, WINDOW,
};
use super::lot::LotInput;
use super::machines::{HoldOf, Idle, Placed, RunnerWatch, Why};
use super::metrics::{self, Table};
use super::results::{self, Became, Case};
use super::{GitHub, Given, log, pushed};
use crate::comparing;
use crate::dropping::Dropped;
use crate::git;
use crate::held::{DispatchTime, PrefixDispatch, Stop};
use crate::host::output;
use crate::host::{
    Asking, Budgets, EarlyRun, EarlyStart, Failed, Failure, Measure, Named, NewTest, Part, RunKind, Verdict,
    test_names_on_one_line,
};
use crate::programs::Git;
use decide::Obstacle;
use service::{Along, Queued};
use work::Actor;
use work::timed::{
    Base, Job, MachineName, MeasuredRow, MeasuredRule, MeasuredSlice, NamedTest, Picked, Reading, Source, Step, Test,
};

/// How many runs again a call is above the run it follows where the check runs the full workflows again for how long the
/// tests took. A run again for a job is one above its run, and a run asked for anew after a check the project runs first
/// is two above the first, its run again for a job three. Four is the least that gives a run again for time (four and
/// five above its run, so six and seven above the run asked for anew) an `again` none of those has, so that a value of
/// `again` names one kind of run, in the calls and in the readings kept; at one it would be the very call of a run again
/// for a job.
const TIME_AGAIN: u32 = 4;

/// A request for runs of the workflows: the commit they run on, and which of the work's asks it is, by which its runs
/// are found again.
#[derive(Clone, Copy, Debug)]
pub(super) struct Request<'a> {
    pub(super) work: WorkNumber,
    pub(super) commit: &'a str,
    pub(super) asking: Asking,
    /// Which run again of the same tests on the same commit this asks for: none for the first run, and one more for
    /// each after it, so that each is a run of its own, found again and kept as such.
    pub(super) again: u32,
    /// Which of the runs of its call or its round this asks for, which names them and keeps their readings apart.
    pub(super) runs: Runs,
    /// The declaration read once for this lot or tool call.
    pub(super) given: &'a Given,
    /// The manifest for the commit being judged, where the project accepts it.
    pub(super) lot_input: Option<&'a LotInput<'a>>,
    /// Where the commit is the last of the works before a failed lot's first failing one, judged by the whole check: the
    /// runs a step of the lot's search asked for on it, which are read in place of runs of its own. Its full workflows
    /// are not run again for the time their tests took, which would take as long as the lot's next check.
    pub(super) reads: Option<SearchRuns<'a>>,
}

impl Request<'_> {
    /// A completed prefix reads the search request for workflows already judged by that search.
    fn full_workflow(self, workflow: &str) -> Self {
        if let Some(search) = self.reads.filter(|search| {
            matches!(self.runs, Runs::Own) && search.workflows.iter().any(|searched| searched == workflow)
        }) {
            Self {
                work: search.work,
                asking: search.asking,
                runs: Runs::Search,
                reads: None,
                ..self
            }
        } else {
            self
        }
    }
}

/// The runs of full workflows a step of a lot's search asked for on a commit: by which work and asking, and of which
/// workflows.
#[derive(Clone, Copy, Debug)]
pub(super) struct SearchRuns<'a> {
    pub(super) work: WorkNumber,
    pub(super) asking: Asking,
    pub(super) workflows: &'a [String],
}

/// The test and check selections exactly as the fast workflow receives them.
pub(super) struct Selection {
    tests: String,
    checks: Option<String>,
}

impl Selection {
    pub(super) fn new(named: &Named) -> Self {
        Self {
            tests: named.tests.iter().map(|name| format!("{}\n", name.trim())).collect(),
            checks: (!named.checks.is_empty()).then(|| serde_json::json!(named.checks).to_string()),
        }
    }
}

/// Which of the runs of a call of `run_tests` or of a round of the check a request asks for: its call is named apart from
/// the others' ([`GitHub::call`]), so that each is found again as itself, and its reading is kept as its own source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Runs {
    /// The runs a call asks for on its commit, or a round of the check on the commit it judges and, of what failed
    /// again, on main's head, where a round of the act `precheck` asks for them too: kept as [`Source::Fast`] and
    /// [`Source::Full`].
    Own,
    /// The run of the checks the project runs first, which a round of the check asks for beside the full workflows
    /// ([`CiFull::first_checks`]): kept as [`Source::First`], so that it is no run again of the same checks on the
    /// same commit.
    First,
    /// The runs of a step of the search for the first commit of a lot that fails, on a commit before the last, of only
    /// what failed the last: kept as [`Source::Search`], so that no whole check of the same commit takes them for its own
    /// and no reading of main counts them.
    Search,
    /// A full workflow run on main's head by a round of the check or of the act `precheck`, to tell whether main fails
    /// it as the commit does: kept as [`Source::MainFull`], so that the head is not taken for a commit the check judged.
    Main,
    /// The runs on a waiting work before its turn: kept as [`Source::Precheck`].
    Precheck,
}

impl Runs {
    /// The source a run of the fast workflow, or of a full workflow where `full`, that these runs ask for is kept as.
    fn source(self, full: bool) -> Source {
        match (self, full) {
            (Runs::Own | Runs::First, true) => Source::Full,
            (Runs::Own | Runs::Main, false) => Source::Fast,
            (Runs::First, false) => Source::First,
            (Runs::Search, _) => Source::Search,
            (Runs::Precheck, _) => Source::Precheck,
            (Runs::Main, true) => Source::MainFull,
        }
    }

    /// The kind a full workflow's run is dispatched as, where the project names the kind input: a run on a work waiting
    /// for its turn is a precheck's, and every other run of the full workflows is a formal check.
    fn kind(self) -> RunKind {
        match self {
            Runs::Precheck => RunKind::Precheck,
            Runs::Own | Runs::First | Runs::Search | Runs::Main => RunKind::Check,
        }
    }
}

/// The checks the project runs first, which failed on the commit, in the order the project declares them, as the run of
/// those checks notes them and the full workflows' runs beside it read them: a run that reads one is cancelled, and a
/// workflow none of whose runs stands is not asked for.
type FirstRed = tokio::sync::watch::Sender<Vec<String>>;

/// What a full workflow's run reads of [`FirstRed`].
type FirstRedSeen = tokio::sync::watch::Receiver<Vec<String>>;

/// What the runs of a check's full workflows have come to so far, by each workflow's place among them, which the early
/// judging of a commit reads as they are waited for ([`GitHub::judge_early`]), and what that judging says back to them.
#[derive(Default)]
pub(super) struct Reds {
    /// The workflows that have shown red: a look at the run's jobs showed one failed, or the run ended with a test
    /// failed, a job that did not pass or results that cannot be read.
    shown: BTreeSet<usize>,
    /// What each workflow whose wait ended came to by its rule.
    settled: BTreeMap<usize, Settled>,
    /// The workflows whose wait has ended, however it ended.
    finished: BTreeSet<usize>,
    /// The workflows whose runs had ended, and were not cancelled, as the waits began.
    listed_ended: BTreeSet<usize>,
    /// Outstanding dispatches whose run may already have ended, while each is still being looked up.
    discovering: BTreeSet<usize>,
    /// The red workflows the early judging last judged the commit by and did not fail it.
    unsure: BTreeSet<usize>,
    /// The workflows whose runs are called off, the commit having failed by others.
    pub(super) called_off: BTreeSet<usize>,
    /// The early judging has come to its end, and calls off nothing more.
    judged: bool,
    /// The early judging ended on a fault, which the round says: no run called off before is asked for again.
    broken: bool,
}

impl Reds {
    /// Notes that the workflow at this place has shown red: it is waited for and judged, so it is not called off, even
    /// where the commit was found failed by others just before. Whether that is news.
    pub(super) fn shows(&mut self, part: usize) -> bool {
        let new = self.shown.insert(part);
        self.called_off.remove(&part) || new
    }

    /// Whether there is something to judge early: there are settled red workflows, not those judged last, every one
    /// that has shown red is settled, and the wait of every one whose run had ended as the waits began is over. The
    /// verdict then holds every run that was there to read, as where the runs of a round before had all ended. Such a
    /// wait is over however it ended: one whose read failed settles nothing, and must not keep a failure from being
    /// judged.
    fn due(&self) -> bool {
        let red: BTreeSet<usize> = (self.settled.iter())
            .filter(|(_, one)| one.adopted().red())
            .map(|(part, _)| *part)
            .collect();
        !red.is_empty()
            && red != self.unsure
            && self.shown.iter().all(|part| self.settled.contains_key(part))
            && self.listed_ended.is_subset(&self.finished)
    }

    /// Drops the opening scan and failure evidence for an abandoned request before its replacement starts.
    fn abandon_prefix(&mut self, part: usize) {
        self.discovering.remove(&part);
        self.listed_ended.remove(&part);
        self.shown.remove(&part);
        self.settled.remove(&part);
        self.finished.remove(&part);
        self.unsure.remove(&part);
    }

    /// A cancelled workflow can run again after outstanding dispatches are found and ended runs are read.
    /// The check judges any red runs first.
    fn may_ask(&self, part: usize) -> bool {
        let read = self
            .listed_ended
            .iter()
            .all(|k| self.shown.contains(k) || self.finished.contains(k));
        self.discovering.is_empty()
            && read
            && (self.called_off.contains(&part)
                || self.judged
                || self.shown.is_empty()
                || self.shown.iter().all(|k| self.finished.contains(k)) && !self.due())
    }
}

type Early = tokio::sync::watch::Sender<Reds>;

/// The part of the check that failed a commit by both: the tests and checks of both where each names them, the workflows
/// of both where each names workflows, and the whole check otherwise.
fn both_parts(one: Option<Part>, other: Option<Part>) -> Option<Part> {
    let join = |mut into: Vec<String>, more: Vec<String>| {
        for name in more {
            if !into.contains(&name) {
                into.push(name);
            }
        }
        into
    };
    Some(match (one, other) {
        (
            Some(Part::Named {
                tests,
                checks,
                mut new_tests,
            }),
            Some(Part::Named {
                tests: more_tests,
                checks: more_checks,
                new_tests: more_new,
            }),
        ) => {
            new_tests.extend(more_new);
            Part::Named {
                tests: join(tests, more_tests),
                checks: join(checks, more_checks),
                new_tests,
            }
        }
        (Some(Part::Workflows(workflows)), Some(Part::Workflows(more))) => Part::Workflows(join(workflows, more)),
        _ => Part::Whole,
    })
}

/// Notes that the workflow at this place has shown red.
fn show(early: &Early, part: usize) {
    early.send_if_modified(|reds| reds.shows(part));
}

/// Ends once the run of the workflow at this place is called off; never where it is not, or where nothing judges early.
async fn called_off(early: Option<(&mut tokio::sync::watch::Receiver<Reds>, usize)>) {
    if let Some((seen, part)) = early
        && seen.wait_for(|reds| reds.called_off.contains(&part)).await.is_ok()
    {
        return;
    }
    std::future::pending::<()>().await;
}

/// The results that must survive joining the first check and the full workflows.
#[derive(Default)]
struct Lookup {
    failed: tokio::sync::watch::Sender<bool>,
    progress: Mutex<LookupProgress>,
}

#[derive(Default)]
struct LookupProgress {
    active: BTreeSet<usize>,
    ended: Vec<usize>,
    missing: BTreeMap<usize, DispatchMiss>,
    interrupted: BTreeSet<usize>,
    full: Option<DeferredFull>,
    decisive: bool,
    recovering: BTreeSet<usize>,
    original_again: Option<u32>,
    completing: BTreeSet<usize>,
}

#[derive(Clone)]
struct DispatchMiss {
    asking: EarlyRun,
    commit: String,
    since: u64,
    failure: Failed,
    waiting_for: BTreeSet<usize>,
    ended_before: usize,
}

struct DeferredFull {
    ran: Vec<Option<Settled>>,
    failed: BTreeMap<usize, Failed>,
}

impl LookupProgress {
    fn only_misses(&self, deferred: &DeferredFull) -> bool {
        deferred.failed.keys().all(|part| self.missing.contains_key(part))
    }
}

fn search_is_decisive(settled: &[Option<Settled>]) -> bool {
    let mut adopted = settled.iter().flatten().map(Settled::adopted);
    adopted.clone().all(|run| run.results.is_ok()) && adopted.any(Ran::red)
}

impl Lookup {
    fn progress(&self) -> MutexGuard<'_, LookupProgress> {
        // default: a poisoned lock retains the completed updates to the progress of this check.
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn observe(&self, part: usize, run: &Run) {
        let mut progress = self.progress();
        if run.completed {
            if progress.active.remove(&part) {
                progress.ended.push(part);
            }
        } else if run.started {
            progress.active.insert(part);
        }
    }

    fn miss(&self, part: usize, asking: &EarlyRun, commit: &str, since: u64, failure: Failed) {
        let mut progress = self.progress();
        let mut waiting_for = progress.active.clone();
        waiting_for.remove(&part);
        let ended_before = progress.ended.len();
        progress.missing.insert(
            part,
            DispatchMiss {
                asking: asking.clone(),
                commit: commit.into(),
                since,
                failure,
                waiting_for,
                ended_before,
            },
        );
    }

    fn late(&self, part: usize) -> Option<DispatchMiss> {
        let mut progress = self.progress();
        let miss = progress.missing.remove(&part)?;
        progress.ended[miss.ended_before..]
            .iter()
            .any(|part| miss.waiting_for.contains(part))
            .then_some(miss)
    }
}

async fn dispatch_lookup_failed(failure: Option<&Lookup>, part: Option<usize>) {
    if let Some(failure) = failure {
        let mut seen = failure.failed.subscribe();
        // The sender outlives the waits for it.
        let _seen = seen.wait_for(|failed| *failed).await;
        if let Some(part) = part {
            failure.progress().interrupted.insert(part);
        }
    } else {
        std::future::pending::<()>().await;
    }
}

fn note_dispatch_lookup_failure(failure: Option<&Lookup>) {
    if let Some(failure) = failure {
        failure.failed.send_replace(true);
    }
}

/// What the run of the full workflows of a check came to ([`GitHub::run_checks`]).
enum Came {
    /// The commit failed before every workflow ended: the verdict, the others' runs cancelled.
    Sure(Box<Judgment>),
    /// Every workflow's wait ended, and what each came to is to be judged.
    Ran(Vec<Option<Settled>>),
}

/// What the run of the checks the project runs first notes as it is waited for: the checks, and where it notes each of
/// them that has failed.
#[derive(Clone, Copy)]
struct Notes<'a> {
    checks: &'a [String],
    red: &'a FirstRed,
    lookup_failed: &'a Lookup,
}

/// The checks run first and the full workflows share the signal that ends new placement waits.
#[derive(Clone, Copy)]
struct BesideFirst<'a> {
    red: &'a FirstRedSeen,
    lookup_failed: &'a Lookup,
}

/// The call to make and what GitHub already has for it. Keep the two together from lookup to dispatch.
pub(super) struct FastRuns {
    call: String,
    listed: Vec<Run>,
}

impl FastRuns {
    /// A cancellation can belong to a run whose replacement GitHub has yet to list.
    pub(super) fn all_cancelled(&self, workflow: &str, stop: &Stop) -> bool {
        !self.listed.is_empty()
            && self.listed.iter().all(Run::cancelled)
            && !stop.awaits_listing(&EarlyRun {
                workflow: workflow.into(),
                call: self.call.clone(),
            })
    }
}

/// The checks the project runs first, looked up before asking for any full workflow.
struct FirstRun<'a> {
    part: usize,
    runs: FastRuns,
    notes: Notes<'a>,
}

/// Ends once a check the project runs first is noted as failed, where it is read; never where it is not, or where what
/// notes them has ended.
async fn first_fails(seen: Option<&mut FirstRedSeen>) {
    if let Some(seen) = seen
        && seen.wait_for(|failed| !failed.is_empty()).await.is_ok()
    {
        return;
    }
    std::future::pending::<()>().await;
}

fn dispatch_unconfirmed(asking: &EarlyRun, commit: &str, why: String) -> String {
    format!(
        "GitHub did not list {} on {commit} for call {}. The dispatch could not be confirmed. No usable dispatch receipt was kept. {why}",
        asking.workflow, asking.call
    )
}

fn note_unlisted_cancellation(asking: &EarlyRun, stop: &Stop) -> Failed {
    let why = format!(
        "No usable dispatch receipt or matching GitHub listing identifies the run of {} for call {}, so the dispatch could not be confirmed and its run could not be cancelled.",
        asking.workflow, asking.call
    );
    stop.note_cancel_lookup_failed(asking, &why);
    Failed::passing(why)
}

/// Notes in `red` each of the checks that failed in these jobs, with those noted before, in the order `checks` gives
/// them; said again only where that adds one.
fn note_red(red: &FirstRed, checks: &[String], jobs: &[Check]) {
    red.send_if_modified(|noted| {
        let failed =
            |name: &String| (jobs.iter()).any(|job| &job.name == name && matches!(job.outcome, Outcome::Failed(_)));
        let now: Vec<String> = (checks.iter())
            .filter(|name| noted.contains(name) || failed(name))
            .cloned()
            .collect();
        let added = now != *noted;
        *noted = now;
        added
    });
}

/// What a run's workflow is dispatched with.
enum Inputs<'a> {
    /// Known before the run is waited for: those of the fast and the full workflows.
    Fixed(Vec<(String, String)>),
    /// A measurement slice's, made only as the dispatch is about to be asked for, and not for a run found: an input that
    /// holds `{deadline_ms}` is the time of that dispatch, which the waits before it (for the machine's turn, for the
    /// run to be let go) move.
    Measured(Measured<'a>),
}

/// What a measurement slice's inputs are made of besides the plan's call, machine and limit ([`Plan::dispatch_inputs`]).
struct Measured<'a> {
    declared: &'a Measurement,
    commit: &'a str,
    base: &'a str,
    /// Whether the machine the slice is placed on takes the gate.
    gate: bool,
    slice: &'a Slice,
    /// The inputs the request sets, which are never filled.
    set: &'a BTreeMap<String, String>,
}

/// The workflow to run, the artifact its results are in, and what it is run with.
struct Plan<'a> {
    workflow: &'a str,
    results: &'a str,
    inputs: Inputs<'a>,
    call: String,
    limit: Duration,
    /// The machine the workflow runs on. A confirmed run can be followed without knowing its original placement.
    runner: Option<&'a str>,
    /// Why the engine chose that machine.
    why: Why,
    /// The run's place in the engine's account of the machine, which the wait says has started once a job of the run has
    /// taken a runner; none for a measurement, which holds the machine's turn instead.
    placed: Option<&'a Placed>,
    /// Whether the run is a measurement's, which holds the turn on its machine itself; a run that is not waits, and is
    /// not timed, while a measurement holds the turn on its machine, as its jobs wait in the machine's gate then.
    measures: bool,
    /// The runs of the call that GitHub listed just before, where the pick read them; the wait takes them as the runs
    /// asked for before it began, and reads them itself where there are none.
    earlier: Option<Vec<Run>>,
    /// Where a measurement's wait says what it saw of its machine's runners: that one was busy with a job that is none of
    /// the run's, and how many of its checks were complete; none for a run that is not a measurement's.
    beside: Option<&'a RunnerWatch>,
    /// Which of the workflows run together this is, in the order they are declared; none where it is run alone. The run
    /// of the first that is not over is the one said to be where the call or the round stands.
    part: Option<usize>,
    /// For the run of the checks the project runs first, where it notes each of them that has failed, at every look at
    /// its jobs and once it has ended; none for any other run.
    notes: Option<Notes<'a>>,
    /// A dispatch lookup failure ends new placement waits in this group of checks.
    lookup: Option<(&'a Lookup, usize)>,
    /// For a full workflow's run beside the checks the project runs first, what it reads of them: once one has failed,
    /// the run is cancelled, and waited for until GitHub ends it; none for any other run.
    beside_first: Option<&'a FirstRedSeen>,
    /// For a full workflow's run of a check that is judged early, where it says it has shown red and reads whether it is
    /// called off, at its place `part`: once it is, the run is cancelled, and waited for as one cancelled beside a check
    /// the project runs first is; none for any other run.
    early: Option<&'a Early>,
    /// A job of the run, asked to run again in its own run in place of the run being asked for anew: the wait asks for
    /// that, where the run does not show the attempt after it already, and waits for the run to end as that attempt.
    rerun: Option<Rerun>,
    /// Whether this is a fast run that names no test, so that its tests job does not run and uploads no JUnit file:
    /// where its artifact holds no `.xml` file, its result is what [`Reader::read_unnamed`] gives, not a missing file.
    /// False for a full workflow, whose tests job runs without names, so a missing JUnit file is a missing result there,
    /// and for a measurement, which has its own workflow and reads metrics, not JUnit.
    names_no_test: bool,
    /// Whether only a run already asked for is waited for: the first run of a workflow before a work's turn, as the
    /// work's check follows it.
    found_only: bool,
    first_attempt_only: bool,
}

/// A job of a run that is asked to run again in its run: the run's number and the job's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rerun {
    run: u64,
    job: u64,
}

fn cancel_attempt(run: &Run, stop: &Stop) -> (u64, u64) {
    let attempt = run.attempt.or_else(|| stop.expected_rerun_attempt(run.id));
    // default: without a listed attempt or a known rerun, the cancellation is for the original run.
    (run.id, attempt.unwrap_or(1))
}

fn unconfirmed_prefix_rerun(workflow: &str, id: u64, attempt: u64) -> Failed {
    Failed::refused(format!(
        "GitHub did not confirm the job rerun of {workflow} (run {id}, attempt {attempt}). Its result cannot be attributed to this check."
    ))
}

fn replacement_attempt(workflow: &str, id: u64) -> Failed {
    Failed::passing(format!(
        "GitHub did not confirm attempt 1 of the replacement run {id} for {workflow}."
    ))
}

#[derive(PartialEq, Eq)]
enum Cancellation {
    Requested,
    Unowned,
}

fn unowned_cancellation(workflow: &str, id: u64) -> Failed {
    Failed::refused(format!(
        "GitHub run {id} for {workflow} was left running because this check could not confirm ownership of its attempt."
    ))
}

fn check_jobs(run: &Run, asking: &EarlyRun, stop: &Stop, first_attempt_only: bool) -> super::api::RunAt {
    super::api::RunAt {
        id: run.id,
        attempt: if first_attempt_only || stop.is_prefix_call(asking) || stop.adopted_dispatch(asking) {
            run.attempt
        } else {
            None
        },
    }
}

fn unseen_rerun_attempt(run: &Run, stop: &Stop) -> Option<u64> {
    stop.expected_rerun_attempt(run.id)
        .filter(|&expected| match run.attempt {
            Some(attempt) => attempt < expected,
            // A completed run without a number may still be the previous attempt.
            None => run.completed,
        })
}

impl Plan<'_> {
    /// What the workflow is dispatched with, made now: a measurement's inputs are filled here, and its `{deadline_ms}`,
    /// where its declaration holds one, is the time `now` gives plus what the run may take ([`deadline_ms`]). Where that
    /// time cannot be given there are no inputs and nothing is dispatched.
    fn dispatch_inputs(
        &self,
        now: impl FnOnce() -> Result<work::Time, String>,
    ) -> Result<Cow<'_, [(String, String)]>, String> {
        match &self.inputs {
            Inputs::Fixed(inputs) => Ok(Cow::Borrowed(inputs)),
            Inputs::Measured(of) => {
                let placed = flow::agents::Placed {
                    runner: self.runner.ok_or("A measurement needs a declared runner.")?,
                    gate: of.gate,
                };
                of.declared
                    .inputs_of(of.commit, of.base, &self.call, placed, of.slice, of.set, || {
                        deadline_ms(now(), self.limit)
                    })
                    .map(Cow::Owned)
            }
        }
    }
}

/// The time a run asked for at `now` must be over by for the engine not to cancel it, in milliseconds since 1970: `now`
/// plus `limit`, the time it may take, whole, as the workflow's own clock reads milliseconds. The engine counts what a
/// run may take from the dispatch less its waits for a runner, so the engine cancels it no earlier than this.
fn deadline_ms(now: Result<work::Time, String>, limit: Duration) -> Result<u64, String> {
    let now = now.map_err(|why| format!("the deadline of the run cannot be given: {why}"))?;
    let may_take = u64::try_from(limit.as_millis()).map_err(|_| {
        format!(
            "the deadline of the run cannot be given: the time it may take, {}, is more milliseconds than a number \
             holds",
            super::span(limit)
        )
    })?;
    now.0.checked_add(may_take).ok_or_else(|| {
        format!(
            "the deadline of the run cannot be given: the time now, {} milliseconds since 1970, and the {may_take} \
             milliseconds the run may take together are more milliseconds than a number holds",
            now.0
        )
    })
}

/// Where the runs of a request were placed, and the runs of each of its calls GitHub listed as they were placed, in the
/// order of the calls: none for a call whose runs were not listed then.
struct Pick {
    placed: Placed,
    earlier: Vec<Option<Vec<Run>>>,
}

/// How many heads of main the readings of this process are kept for: the checks of the works wait on the head main has,
/// or on one it has just left.
const FLIGHTS: usize = 4;

/// What this process read of the tests, the checks and the full workflows that failed on the commit of a check, by running
/// them on a head of main: each by its name, whether it failed there.
#[derive(Default)]
pub(super) struct Seen {
    tests: BTreeMap<String, bool>,
    checks: BTreeMap<String, bool>,
    workflows: BTreeMap<String, bool>,
}

/// The shared readings of each head of main, with the head, oldest first.
pub(super) type Flights = std::sync::Mutex<Vec<(String, Arc<tokio::sync::Mutex<Seen>>)>>;

/// A measurement's turn on a machine, held until this is dropped, and said to the engine while it is: the stretch in which
/// measurements hold the machine is told from it.
struct Holding<'a> {
    stop: &'a Stop,
    machine: String,
    _turn: super::machines::Turn,
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        self.stop.machine(&self.machine, OfMachine::Holds(None));
    }
}

/// A run that waits in a machine's gate behind a measurement, said to the engine while it does, and that it no longer does
/// where the wait ends however it ends: the runs a stretch of measurements holds back are told from it.
struct Behind<'a> {
    stop: &'a Stop,
    machine: &'a str,
    said: bool,
}

impl Behind<'_> {
    /// Says it where the run has begun, or stopped, waiting behind a measurement since the last look.
    fn is(&mut self, behind: bool) {
        if behind != self.said {
            self.said = behind;
            self.stop.machine(self.machine, OfMachine::Behind(behind));
        }
    }
}

impl Drop for Behind<'_> {
    fn drop(&mut self) {
        self.is(false);
    }
}

/// The runner that is GitHub's own machines, which a workflow's `runner` names `github`: they are never offline, and
/// each run has a machine of its own.
pub(super) const HOSTED: &str = "github";

/// How much earlier than its call began a run of the call is looked for: the clock GitHub stamps a run with and the
/// clock the work's records stamp the call with differ by seconds, and a wide bound costs only a few runs more read.
pub(super) const RUN_CLOCK_MARGIN: Duration = Duration::from_secs(60);

/// The fewest runs a workflow's usual time is worked out of: with fewer, the median is one or two runs' time, and the
/// workflow has none.
const USUAL_OF: usize = 5;

/// How long after a look the next one comes, of a run waited for this long and near the time it is expected to end, or
/// past it: a sixtieth of the wait, so that its end is seen later by no more than that share of the wait, but no less
/// than a fast poll and no more than four slow ones. Each look starts a program: while GitHub gave few machines, runs
/// waited an hour and more in its queue, and looks at them every five seconds started 250 programs a minute.
pub(super) fn waited_poll(waited: Duration, fast: Duration, slow: Duration) -> Duration {
    (waited / 60).min(4 * slow).max(fast)
}

/// How long the workflow's runs usually take: the median of the times of those of these runs that completed and were
/// not cancelled, the upper of the two middle ones where they are an even number; none where fewer than [`USUAL_OF`]
/// have a time.
pub(super) fn usual(runs: &[Run]) -> Option<Duration> {
    let mut took: Vec<u64> = runs.iter().filter_map(|run| run.took).collect();
    if took.len() < USUAL_OF {
        return None;
    }
    took.sort_unstable();
    Some(Duration::from_secs(took[took.len() / 2]))
}

/// Which run a look at the runs of a workflow is for, which decides where else than the latest runs it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seeking {
    /// A run the call may have asked for before this look, as the call given again after the engine started again did:
    /// where the latest runs do not hold it, those made since the call began may.
    Earlier,
    /// The run this wait has just asked for. It is the newest run there is, so the latest runs hold it, or GitHub has
    /// not listed it yet, and then the runs made since the call began, which GitHub lists as well, do not hold it
    /// either.
    Asked,
    /// The run found before, by its number: it is read so where the latest runs no longer hold it.
    Found(u64),
    /// Looks for every owned run, recording failed reads without discarding other runs.
    Cleanup,
}

/// Whether a runner of a kind is online.
pub(super) enum Online {
    Yes,
    No,
    /// It could not be told: no layer of runners lists one, and GitHub's words for why a layer could not be read.
    Unknown(String),
}

/// Why a workflow cannot be run.
pub(super) enum Unrunnable {
    /// What the request or the declaration asks cannot be done: it is said to who asked.
    Why(String),
    /// Only a machine this installation lacks stands in the way, which the installation's settings can add: what asks
    /// is held and asked again.
    NoRunner(String),
}

impl Unrunnable {
    fn why(&self) -> &String {
        let (Unrunnable::Why(why) | Unrunnable::NoRunner(why)) = self;
        why
    }
}

/// Whether a run that has started waits for a runner: none of its jobs runs, and one waits for a runner to take it. A
/// run whose jobs wait on one another, as one that needs the others, is not told apart by this: a job runs first.
fn waits_for_a_runner(jobs: &[Check]) -> bool {
    !jobs.iter().any(|j| j.outcome == Outcome::Pending) && jobs.iter().any(|j| j.outcome == Outcome::Queued)
}

/// Since when the jobs of a run that have not started have waited for a runner, as GitHub stamps them: the time it
/// created the oldest of them, in milliseconds since 1970. None where no job waits, and where none that waits has a time
/// from GitHub. That is the wait of a job counted as the history of a machine's waits counts them, from its creation
/// to its start, so that what a run has waited is judged by the worst waits of the machine's earlier hours, which are
/// of jobs so counted; the time the engine first looked is not it, for a look sees a run that waits at each of several
/// jobs' short waits and takes them for one. The engine's clock and GitHub's are taken to agree to the second, to which
/// GitHub's times are given.
pub(super) fn queued_since(jobs: &[Check]) -> Option<u64> {
    (jobs.iter())
        .filter(|job| job.outcome == Outcome::Queued)
        .filter_map(|job| job.created)
        .min()
}

/// How long a run has waited for a runner and how long it has not, as the waits for it saw it at each look.
pub(super) struct Waiting {
    /// The time the run may take counts: the time it did not wait for a runner, and the time it waited where none of its
    /// kind was online.
    pub(super) ran_for: Duration,
    /// When it was last looked at, and whether it waited for a runner then, which holds until the next look.
    last: tokio::time::Instant,
    waiting: bool,
    /// Whether the time it waits is not counted: so until the runners are asked after and none of its kind is online,
    /// and again once one is or it stops waiting.
    excused: bool,
    /// Since when it has waited for a runner without a break; none while it does not.
    since: Option<tokio::time::Instant>,
    /// Before when the runners are not asked after again; none where they were not asked after.
    next: Option<tokio::time::Instant>,
}

impl Waiting {
    pub(super) fn new(now: tokio::time::Instant) -> Waiting {
        Waiting {
            ran_for: Duration::ZERO,
            last: now,
            waiting: false,
            excused: true,
            since: None,
            next: None,
        }
    }

    /// The run was looked at now, and does or does not wait for a runner: what came since the last look is counted
    /// where it did not wait then, or waited where none of its kind was online.
    pub(super) fn tick(&mut self, now: tokio::time::Instant, waiting: bool) {
        if !self.waiting || !self.excused {
            self.ran_for += now.saturating_duration_since(self.last);
        }
        self.last = now;
        self.waiting = waiting;
        if waiting {
            self.since.get_or_insert(now);
        } else {
            self.since = None;
            self.next = None;
            self.excused = true;
        }
    }

    /// How long it has waited for a runner without a break.
    pub(super) fn waited(&self, now: tokio::time::Instant) -> Duration {
        self.since
            // default: a run that is not waiting for a runner has waited zero time, which is true.
            .map_or(Duration::ZERO, |since| now.saturating_duration_since(since))
    }

    /// Whether the runners are to be asked after: it has waited for a window, and, where they were asked after, the
    /// window since has passed.
    pub(super) fn due(&self, now: tokio::time::Instant, window: Duration) -> bool {
        self.waited(now) >= window && self.next.is_none_or(|next| now >= next)
    }

    /// When, as it was last looked at, it comes to a time that is judged: that it may run (`limit`), where its time is
    /// counted, or that the runners are to be asked after ([`Waiting::due`]), where it waits for one.
    pub(super) fn judged_at(&self, window: Duration, limit: Duration) -> Option<tokio::time::Instant> {
        let ends = (!self.waiting || !self.excused).then(|| self.last + limit.saturating_sub(self.ran_for));
        // default: runners not asked after yet are first asked after a window from when the wait for one began.
        let asks = self.since.map(|since| self.next.unwrap_or(since + window));
        ends.into_iter().chain(asks).min()
    }

    /// The runners were asked after now, and one of its kind was online or not: they are asked after again a window
    /// from now, and until then the time it waits is not counted where one was, and is where none was.
    pub(super) fn asked(&mut self, now: tokio::time::Instant, window: Duration, online: bool) {
        self.next = Some(now + window);
        self.excused = online;
    }
}

/// What a run of a workflow came to: its jobs, its results as the reader of what it uploaded read them, and what the
/// log of each job that failed with nothing in the results to say why says of it ([`Reader::unexplained`]).
#[derive(Clone)]
struct Ran<T = results::Run> {
    /// The machine the run was placed on, empty if unknown, and why when known.
    machine: String,
    why: Why,
    run: Run,
    jobs: Vec<Check>,
    results: Result<T, String>,
    /// What each step of the commands the jobs ran took, as their files of seconds report it, with its budget where a
    /// file of budgets gives one; none where the run uploaded none or its results could not be read.
    steps: Vec<results::Seconds>,
    /// Why a job's timed steps have no machine.
    step_machine_problems: BTreeMap<String, BTreeSet<String>>,
    /// The budgets its files of budgets give that no step of the run matches; none where the run uploaded none or its
    /// results could not be read.
    unmatched: Vec<results::Budget>,
    ends: Vec<StepEnd>,
    /// An unread runner check or a busy runner whose job still could not be attributed when the slice ended.
    runner_check_problem: Option<String>,
    /// Whether the engine cancelled the run for taking longer than it may, and so judged nothing.
    cut: Cut,
}

/// Whether, how far and why the engine cut a run short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cut {
    /// It did not: the run ended as it did by itself, or as someone else made it, a cancel of the engine's that came
    /// after its end included.
    Never,
    /// It cancelled the run for taking longer than it may, and the run ended cancelled.
    OverLimit,
    /// It cancelled the run for taking longer than it may, and GitHub had not ended it a time the run may take after.
    Unended,
    /// It cancelled the run as the commit failed beside it, by a check the project runs first or by other full
    /// workflows, and the run ended cancelled or GitHub had not ended it a time the run may take after. The run is read
    /// as it ended.
    CalledOff,
}

/// How what a run uploaded in its artifact is read.
trait Reader: Sync {
    type Read: Send;

    /// What the files of the artifact say, or why they say nothing.
    fn read(&self, files: &[File]) -> Result<Self::Read, String>;

    /// What the reader gives for a run that names no test whose artifact holds no `.xml` file, as the files it does
    /// read say; none where the reader has no such result, and its artifact is then an error to read.
    fn read_unnamed(&self, _files: &[File]) -> Option<Result<Self::Read, String>> {
        None
    }

    /// What each step of the commands the run's jobs ran took, as the files of seconds of the artifact say, and the
    /// budgets its files of budgets give; none for a reader whose artifact has none.
    fn seconds(&self, _artifacts: &[Artifact]) -> Result<results::Steps, String> {
        Ok(results::Steps::default())
    }

    /// The ids of the jobs that failed with nothing in what was read to say why, whose logs are read.
    fn unexplained(&self, jobs: &[Check], read: &Result<Self::Read, String>) -> Vec<u64>;
}

/// JUnit XML, as the fast and the full workflows report each test.
struct Junit;

impl Reader for Junit {
    type Read = results::Run;

    fn read(&self, files: &[File]) -> Result<results::Run, String> {
        results::read(files)
    }

    fn read_unnamed(&self, files: &[File]) -> Option<Result<results::Run, String>> {
        Some(results::read_unnamed(files))
    }

    fn seconds(&self, artifacts: &[Artifact]) -> Result<results::Steps, String> {
        results::seconds(artifacts)
    }

    fn unexplained(&self, jobs: &[Check], read: &Result<results::Run, String>) -> Vec<u64> {
        unexplained(jobs, read).map(|job| job.id).collect()
    }
}

/// The CSV file a slice of a measurement uploads what it measured in, as its declaration names it, read against the
/// slice asked for and the metrics that decide for the request.
struct Metrics<'a> {
    declared: &'a Measurement,
    slice: &'a Slice,
    deciding: &'a [String],
}

impl Reader for Metrics<'_> {
    type Read = Table;

    fn read(&self, files: &[File]) -> Result<Table, String> {
        let asked = metrics::Asked {
            slice: self.slice,
            deciding: self.deciding,
        };
        metrics::read(files, self.declared, &asked)
    }

    /// Every job that failed: a measurement reports no test of its own to say why one did.
    fn unexplained(&self, jobs: &[Check], _: &Result<Table, String>) -> Vec<u64> {
        (jobs.iter())
            .filter(|job| matches!(job.outcome, Outcome::Failed(_)))
            .map(|job| job.id)
            .collect()
    }
}

/// What the log of a job says of the step that failed it: what the step printed, whole ([`log::failed_step`]), or why
/// the log could not be read.
#[derive(Clone)]
pub(super) struct StepEnd {
    pub(super) job: u64,
    pub(super) said: Result<String, String>,
}

/// The jobs of a run that failed with nothing in its results to say why: each that judged the code and found it
/// wanting and reported no failed test of its own, in results of its own as the paths of their files tell
/// ([`results::job_of`]), as a lint that reports no test, or a job whose own step failed before its tests; each that
/// failed with a unit of its own not built, whose results hold only the first line of the compiler's error and whose
/// log holds the rest; and each that failed, where the results could not be read.
pub(super) fn unexplained<'a>(
    jobs: &'a [Check],
    read: &'a Result<results::Run, String>,
) -> impl Iterator<Item = &'a Check> {
    // A test the budget stopped or did not start says why its job failed as a failed test does.
    let ended = |outcome: results::Outcome| {
        matches!(
            outcome,
            results::Outcome::Failed | results::Outcome::Stopped | results::Outcome::NotStarted
        )
    };
    let explained = move |job: &Check| {
        (read.as_ref()).is_ok_and(|run| {
            (run.cases.iter()).any(|c| job.is_job(&c.job) && ended(c.outcome))
                && !(run.unbuilt.iter()).any(|u| job.is_job(&u.job))
        })
    };
    (jobs.iter()).filter(move |&job| matches!(job.outcome, Outcome::Failed(_)) && !explained(job))
}

/// What one full workflow's run is asked for with: the workflows of the check, which of them it is, where they were
/// placed, and how long it may take; and the checks the fast workflow runs by name, which explain a job of the run that
/// failed.
#[derive(Clone, Copy)]
struct Wait<'a> {
    full: &'a CiFull,
    workflow: &'a str,
    part: usize,
    placement: FullPlacement<'a>,
    limit: Duration,
    named: &'a [String],
    /// What the run reads of the checks the project runs first beside it; none where none run beside it.
    beside_first: Option<&'a FirstRedSeen>,
    /// Where the check is judged early, what its runs say and read of that ([`Reds`]).
    early: Option<&'a Early>,
    /// A lookup failure interrupts waits for placement or redispatch while already running workflows can finish.
    lookup_failed: &'a Lookup,
    first_attempt_only: bool,
}

#[derive(Clone, Copy)]
enum FullPlacement<'a> {
    Shared(&'a Placed),
    NewDispatches(&'a tokio::sync::OnceCell<Option<Placed>>),
}

impl Wait<'_> {
    /// Whether no run is to be asked for: a check the project runs first failed beside it, or it is called off.
    fn off(&self) -> bool {
        self.beside_first.is_some_and(|red| !red.borrow().is_empty())
            || self
                .early
                .is_some_and(|early| early.borrow().called_off.contains(&self.part))
    }
}

/// What the full workflows came to: the run of each, in the order they are declared, that the check judges, which is
/// the run again where a workflow was run again, with the name of its workflow; each workflow that was; and the jobs of
/// each workflow's file that sum up the others, where its file was read for them.
struct Full {
    workflows: Vec<String>,
    ran: Vec<Ran>,
    reran: Vec<Reran>,
    summing: Vec<Option<Vec<String>>>,
}

/// What one full workflow came to: the run first asked for, and where it ended with a job red that nothing explains, the
/// run again that stands in its place; and the jobs of its file that sum up the others, where the file was read.
/// `whole` says whether it came to that by its rule alone: not where a check the project runs first failed beside it,
/// or the early judging called it off, and its run, or its run again, was cancelled, or its run again was not asked for.
#[derive(Clone)]
struct Settled {
    first: Ran,
    again: Option<(Ran, Reran)>,
    /// Where the run was read as it was at its second attempt or later with the job that sums up the others red alone,
    /// which says that job was run again in its run before this reading was made: what that came to, the run being
    /// `first`.
    done: Option<Reran>,
    summing: Option<Vec<String>>,
    whole: bool,
}

/// A run as one reading of it is told from another: its number and the attempt GitHub says it was, since a job run
/// again in its run is read in each of its attempts.
type RunAttempt = (u64, Option<u64>);

/// The attempt of a run that [`RunAttempt`] names.
fn run_attempt(run: &Run) -> RunAttempt {
    (run.id, run.attempt)
}

impl Settled {
    /// The run the check judges: the run again where the workflow was run again.
    fn adopted(&self) -> &Ran {
        // default: a workflow not run again is judged by its first run.
        self.again.as_ref().map_or(&self.first, |(second, _)| second)
    }

    /// The runs it read, each in its attempt.
    fn runs(&self) -> impl Iterator<Item = RunAttempt> + '_ {
        std::iter::once(run_attempt(&self.first.run))
            .chain(self.again.as_ref().map(|(second, _)| run_attempt(&second.run)))
    }
}

impl Full {
    /// What the full workflows came to, from what each of `workflows` came to, in the order they are declared; a
    /// workflow none of whose runs stood beside a check the project runs first that failed has none, nor has one not
    /// given, its wait not ended as the commit is judged early.
    fn of(workflows: &[String], settled: Vec<Option<Settled>>) -> Full {
        let mut full = Full {
            workflows: Vec::new(),
            ran: Vec::new(),
            reran: Vec::new(),
            summing: Vec::new(),
        };
        for (workflow, one) in workflows.iter().zip(settled) {
            let Some(Settled {
                first,
                again,
                done,
                summing,
                ..
            }) = one
            else {
                continue;
            };
            full.workflows.push(workflow.clone());
            full.summing.push(summing);
            match (again, done) {
                (Some((second, reran)), _) => {
                    full.ran.push(second);
                    full.reran.push(reran);
                }
                (None, Some(reran)) => {
                    full.ran.push(first);
                    full.reran.push(reran);
                }
                (None, None) => full.ran.push(first),
            }
        }
        full
    }
}

/// The run of a full workflow that a verdict was judged by: the one the check read last of it, which is the run again where
/// the workflow was run again for a job nothing explains or for the time its tests took, and the run asked for anew where
/// a check run beside it cancelled the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Adopted {
    /// The workflow's file.
    pub(super) workflow: String,
    /// The run's number, and where a person sees it.
    pub(super) run: u64,
    pub(super) url: String,
    /// The attempt GitHub says the run was when it was read; none where it gave none.
    pub(super) attempt: Option<u64>,
}

/// A verdict of the whole check with the runs of the full workflows it was judged by, in the order the workflows are
/// declared: none for a verdict that no run of a full workflow judged, as a step of the search that ran the fast
/// workflow alone.
pub(super) struct Judgment {
    pub(super) verdict: Verdict,
    pub(super) runs: Vec<Adopted>,
}

impl Judgment {
    /// A verdict that no run of a full workflow judged.
    fn alone(verdict: Verdict) -> Judgment {
        Judgment {
            verdict,
            runs: Vec::new(),
        }
    }
}

/// How long the run took, as a merged check keeps it ([`span`]).
fn run_span(one: &Ran) -> Option<u64> {
    span(&jobs_read(&one.jobs, &one.machine, &[]))
}

/// How long each workflow's run in `ran` took, where its jobs say it ([`run_span`]).
fn took(workflows: &[String], ran: &[Ran]) -> BTreeMap<String, u64> {
    (workflows.iter().zip(ran))
        .filter_map(|(workflow, one)| Some((workflow.clone(), run_span(one)?)))
        .collect()
}

/// The runs `ran` holds, each with the workflow it is of.
fn adopted(workflows: &[String], ran: &[Ran]) -> Vec<Adopted> {
    (workflows.iter().zip(ran))
        .map(|(workflow, one)| Adopted {
            workflow: workflow.clone(),
            run: one.run.id,
            url: one.run.url.clone(),
            attempt: one.run.attempt,
        })
        .collect()
}

/// What the first run of the full workflows on a commit was, where the check runs them again because the tests that
/// passed were past the history of their machine and nothing else failed: the links of its runs, the machines that were
/// past their history, and what its jobs said of themselves, which the run again says too.
struct ForTime {
    first: String,
    machines: Vec<String>,
    /// The notes and the observations of the first run's jobs that did not pass and passed when run again.
    flaky: Vec<String>,
}

/// A full workflow run again on the commit, once its run had ended with a job red that nothing explains ([`to_run_again`]):
/// the links of both runs, and what became of each such job.
#[derive(Clone)]
struct Reran {
    workflow: String,
    /// The link of the run first asked for, which the jobs did not pass in.
    failed: String,
    /// The link of the run again.
    again: String,
    jobs: Vec<RanAgain>,
    /// Whether the run again has a job red that nothing explains as well, which fails the commit.
    still: bool,
}

/// A job of a full workflow's run that did not pass with nothing to explain it, as the run again found it.
#[derive(Clone)]
struct RanAgain {
    name: String,
    /// The step of the job GitHub lists as the first that failed; none where it lists none.
    step: Option<String>,
    /// Whether the job passed in the run again.
    passed: bool,
}

/// The full workflows red with failed tests and failed checks the fast workflow runs by name alone: what they found,
/// said as the check says it, the names of the tests they failed, the names of the checks they failed, and their runs'
/// links. Where nothing failed, and the tests run again are those that took long, `first` is none, and `tests` and
/// `checks` are empty. Where the checks the project runs first failed beside the full workflows, it is what their run
/// found, the checks are those, and `urls` its link.
struct Failing<'a> {
    /// The full workflows, which run a skipped test on main's head.
    full: &'a CiFull,
    first: Option<String>,
    tests: Vec<String>,
    checks: Vec<String>,
    urls: String,
    /// Whether what failed is the run of the checks the project runs first's, which a check that passed when run again
    /// names in place of the full workflows (`first_checks_flaky`).
    of_first: bool,
    /// The checks of `checks` whose results say the same commit fails them again ([`recurs_in`]): they are not run
    /// again on the commit.
    recurring: Vec<String>,
    /// For each of `tests`, the full workflows whose runs of the commit say it failed: what is run on main's head where
    /// the run again skips it.
    reported: BTreeMap<String, Vec<String>>,
}

/// Whether the test failed in these workflows' runs, as `full` holds them: it did where it failed in one, and did not
/// where it passed in every one; none where a run does not say either, as one that has no test of the name, which may
/// not have been selected there.
fn failed_in_full(name: &String, workflows: &[String], full: &Full) -> Option<bool> {
    let mut passed = 0;
    for (workflow, one) in full.workflows.iter().zip(&full.ran) {
        if !workflows.contains(workflow) {
            continue;
        }
        let rows = judged(std::slice::from_ref(one), std::slice::from_ref(name));
        match rows.iter().flatten().next().map(|row| row.became) {
            Some(Became::Failed) => return Some(true),
            Some(Became::Passed) => passed += 1,
            _ => {}
        }
    }
    (passed > 0 && passed == workflows.len()).then_some(false)
}

/// A test new to the project that passed in the full workflows and took longer there than the project's limit for one
/// test: the unit it is in, its name, and its time, the slowest where more than one run gave one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Candidate {
    unit: String,
    name: String,
    millis: u64,
}

/// The tests new to the project that took longer in the full workflows than the project's limit for one test, which
/// the check runs again to judge, and that limit in milliseconds. With no limit declared there is no candidate.
struct Slow {
    limit: u64,
    candidates: Vec<Candidate>,
}

/// What a run made again to judge the time of the tests it names is read for: the limit, and the tests that were
/// candidates, of which a reading over the limit is kept as such ([`Test::over_line`](work::timed::Test::over_line)).
/// Only the run that completes the three readings of a test over the limit at a commit is given one: the second run again
/// on the commit, and the third run on main's head. A reading kept as over the line says that the check judged, with it,
/// that the test took longer than the limit in three readings there. A run with a job that ended without a conclusion
/// judged nothing, and none of its tests is kept as over the line.
struct Judging<'a> {
    limit: u64,
    tests: &'a [Candidate],
}

/// What the tests and the checks the full workflows failed, and the new tests that took long there, came to when they
/// were run again: what fails the commit, or what holds it, in words, and neither where it passes; each test or check
/// that failed and then passed, in words; what is said beside, of the new tests that took long and are not judged yet;
/// and, where the commit failed by what was run again alone, that part of the check ([`Verdict::part`]).
#[derive(Default)]
struct Again {
    failed: Option<String>,
    held: Option<String>,
    flaky: Vec<String>,
    notes: Vec<String>,
    part: Option<Part>,
}

impl Again {
    /// The commit failed, as these say, each a paragraph of its own: by the whole check, where what failed it is not
    /// told apart from the rest.
    fn failed(said: Vec<String>) -> Again {
        Again {
            failed: Some(said.join("\n\n")),
            part: Some(Part::Whole),
            ..Again::default()
        }
    }
}

/// What the full workflows came to on a commit that something else than tests and checks alone failed ([`failed_alone`]):
/// the name of each workflow and its run the check judges, in the order they are declared, each workflow that was run
/// again, and what they found, in words.
struct RedFull<'a> {
    workflows: &'a [String],
    ran: &'a [Ran],
    reran: &'a [Reran],
    first: Option<String>,
}

/// What such a commit came to once the full workflows that may have failed it as they fail main's head were read there
/// ([`GitHub::workflows_on_main`]): what fails it, or what holds it, in words, and the part of the check that fails it.
struct OnMainFull {
    failed: Option<String>,
    held: Option<String>,
    part: Option<Part>,
}

/// What a step of the search of a lot came to on its commit ([`GitHub::judge_part`]): its verdict, or, where what it
/// ran there could not judge what failed, why, in words.
enum Searched {
    Judged(Box<Verdict>),
    Unjudged(String),
}

/// The paragraphs of a failure of the commit: what the full workflows found where they found something, then these.
fn lead(first: &Option<String>, rest: Vec<String>) -> Vec<String> {
    first.iter().cloned().chain(rest).collect()
}

/// Each job that did not pass with no failed test of its own to explain it, in a full workflow's run, and passed when
/// the workflow was run again, as the check says it may be flaky: in order of the workflows and their jobs.
fn flaky_jobs(check: &flow::agents::Check, commit: &str, reran: &[Reran]) -> Vec<String> {
    (reran.iter())
        .flat_map(|reran| {
            (reran.jobs.iter()).filter(|job| job.passed).map(move |job| {
                let step = job
                    .step
                    .as_ref()
                    // default: where GitHub names no step the job failed at, the sentence says none, which is true.
                    .map_or_else(String::new, |step| fill(&check.step_named, &[("step", step)]));
                let slots = [
                    ("job", job.name.as_str()),
                    ("workflow", reran.workflow.as_str()),
                    ("commit", commit),
                    ("failed", reran.failed.as_str()),
                    ("again", reran.again.as_str()),
                    ("step", step.as_str()),
                ];
                fill(&check.flaky_job, &slots)
            })
        })
        .collect()
}

/// What the check says of a full workflow that was run again and did not pass again: the jobs of the first run that did not
/// pass with no failed test of their own to explain it, and the links of both runs.
fn whole_again(check: &flow::agents::Check, commit: &str, reran: &Reran) -> String {
    let jobs: Vec<String> = (reran.jobs.iter())
        .map(|job| fill(&check.check_named, &[("check", &job.name)]))
        .collect();
    let slots = [
        ("workflow", reran.workflow.as_str()),
        ("commit", commit),
        ("jobs", &jobs.join(&check.tests_between)),
        ("failed", reran.failed.as_str()),
        ("again", reran.again.as_str()),
    ];
    fill(&check.again_whole, &slots)
}

/// What the runs of the full workflows say of the budgets the project gives the steps its commands took, each as a line
/// in the words of the check: every step that took longer than its budget, whatever else the runs came to, and every
/// budget that no step of its run matches, said only where every run came whole (its results read, not cut by the
/// engine, and every job passed), since a job that did not pass has no steps to match. Neither fails or holds the
/// commit.
fn budgets_of(check: &flow::agents::Check, ran: &[Ran]) -> Budgets {
    let unit_of = |unit: &str| {
        if unit.is_empty() {
            String::new()
        } else {
            fill(&check.budget_unit, &[("unit", unit)])
        }
    };
    let mut budgets = Budgets::default();
    for one in ran {
        for step in &one.steps {
            let Some(budget) = step.budget.filter(|budget| step.millis > *budget) else {
                continue;
            };
            budgets.over.push(fill(
                &check.over_budget_step,
                &[
                    ("step", &step.step),
                    ("command", &step.command),
                    ("unit", &unit_of(&step.unit)),
                    ("job", &step.job),
                    ("seconds", &seconds(step.millis)),
                    ("budget", &seconds(budget)),
                    ("url", &one.run.url),
                ],
            ));
        }
    }
    let whole = ran.iter().all(|one| {
        one.results.is_ok() && one.cut == Cut::Never && one.jobs.iter().all(|job| job.outcome == Outcome::Passed)
    });
    if whole {
        for row in ran.iter().flat_map(|one| &one.unmatched) {
            budgets.unmatched.push(fill(
                &check.budget_unmatched_row,
                &[
                    ("step", &row.step),
                    ("command", &row.command),
                    ("unit", &unit_of(&row.unit)),
                    ("budget", &seconds(row.millis)),
                    ("file", &row.file),
                ],
            ));
        }
    }
    budgets
}

/// The tests that took long in the full workflows, as the check says each of them is not judged yet.
fn unconfirmed(check: &flow::agents::Check, slow: &Slow) -> Vec<String> {
    let line = seconds(slow.limit);
    (slow.candidates.iter())
        .map(|c| {
            let time = seconds(c.millis);
            fill(
                &check.unconfirmed,
                &[("test", &c.name), ("time", &time), ("line", &line)],
            )
        })
        .collect()
}

/// A time in milliseconds as seconds, as a number says it: `0.35`, `2`.
fn seconds(millis: u64) -> String {
    format!("{}", millis as f64 / 1000.0)
}

/// The tests of the passed cases of the runs that took longer than the limit and that the check judges by it: the
/// project's merged checks do not have them, so that they are new to it, the latest reading of them on the head of main
/// `main` was not over the limit already ([`Stop::is_known`]), and no file of the artifact lists them as tests run in
/// the whole check on main. Each once, at its slowest, in the order of its unit and name. A run whose results could not
/// be read has none.
fn slow_new(ran: &[Ran], limit: u64, stop: &Stop, main: &str) -> Vec<Candidate> {
    let nightly = |unit: &str, name: &str| {
        ran.iter()
            .any(|one| one.results.as_ref().is_ok_and(|run| run.night.has(unit, name)))
    };
    let mut slowest: BTreeMap<(String, String), u64> = BTreeMap::new();
    for one in ran {
        // default: a run whose results could not be read has no test to judge, and the check fails for it as a run it
        // could not read, whatever its tests were.
        let Ok(run) = &one.results else {
            continue;
        };
        for case in &run.cases {
            let Some(millis) = case.millis else {
                continue;
            };
            let (unit, name) = (case.test.unit.as_str(), case.test.name.as_str());
            if case.outcome != results::Outcome::Passed
                || millis <= limit
                || stop.is_known(main, unit, name)
                || nightly(unit, name)
            {
                continue;
            }
            let at = slowest.entry((unit.to_string(), name.to_string())).or_insert(0);
            *at = (*at).max(millis);
        }
    }
    (slowest.into_iter())
        .map(|((unit, name), millis)| Candidate { unit, name, millis })
        .collect()
}

/// What a test that is too slow on the commit came to on main's head, where it did not pass within the limit there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlowThere {
    /// It failed there: it is red on main.
    Failed,
    /// It passed and took longer than the limit there too: it is already slow on main's head.
    Over,
}

/// The cases of the candidate's own unit and name in what became of the tests a run named. The rows are by name alone, so
/// a case of another unit's test of the name is left out.
fn own_cases<'a>(rows: &[results::Row<'a>], candidate: &Candidate) -> Vec<&'a results::Case> {
    (rows.iter())
        .filter(|row| row.named == candidate.name)
        .flat_map(|row| row.matched.iter().copied())
        .filter(|case| case.test.unit == candidate.unit)
        .collect()
}

/// What a test that is too slow on the commit came to in one run on main's head: that it failed or took longer than the
/// limit there; none where it took the limit or less, or the head has no test of its unit and name.
fn slow_there(rows: &[results::Row<'_>], candidate: &Candidate, limit: u64) -> Option<SlowThere> {
    let own = own_cases(rows, candidate);
    if own.iter().any(|case| case.outcome == results::Outcome::Failed) {
        return Some(SlowThere::Failed);
    }
    let over = (own.iter())
        .any(|case| case.outcome == results::Outcome::Passed && case.millis.is_some_and(|millis| millis > limit));
    over.then_some(SlowThere::Over)
}

/// What one candidate's run again says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reread {
    /// It took the limit or less.
    Under,
    /// It took longer, this many milliseconds.
    Over(u64),
    /// It failed.
    Failed,
    /// The run gave no passed test of its unit and name with a time.
    Unjudged,
}

/// What the run again says of the candidate, from the cases of its unit and name among what became of the tests it named.
fn judge_candidate(rows: &[results::Row<'_>], candidate: &Candidate, limit: u64) -> Reread {
    let own = own_cases(rows, candidate);
    if own.iter().any(|case| case.outcome == results::Outcome::Failed) {
        return Reread::Failed;
    }
    let passed = own.iter().find(|case| case.outcome == results::Outcome::Passed);
    match passed.and_then(|case| case.millis) {
        Some(millis) if millis > limit => Reread::Over(millis),
        Some(_) => Reread::Under,
        None => Reread::Unjudged,
    }
}

/// The jobs of the run of a full workflow that did not pass and that nothing explains: one that ended without judging the
/// code, or that was not ended, and one that failed with no failed test of its own in readable results, that is none of
/// `named`, the checks the fast workflow runs by name, and that does not sum up the others (`summing`, the jobs of the
/// workflow that need every other, and so at most one) beside another that did not pass. Each such job is one that
/// [`failed_alone`] counts as something else than tests and checks: that function gives none for a run with one. The
/// converse does not hold: a unit not built, where each red job has a failed test of its own, or a job of the name of a
/// check the fast workflow runs by name that reported results of its own and no failed test, leaves none here, and
/// [`failed_alone`] then fails the commit at once.
fn unexplained_red<'a>(one: &'a Ran, named: &[String], summing: &[String]) -> Vec<&'a Check> {
    let red: Vec<&Check> = one.jobs.iter().filter(|j| red_job(j)).collect();
    let failed_of_its_own = |job: &Check| {
        (one.results.as_ref()).is_ok_and(|run| {
            run.cases
                .iter()
                .any(|c| job.is_job(&c.job) && c.outcome == results::Outcome::Failed)
        })
    };
    let explained = |job: &Check| {
        matches!(job.outcome, Outcome::Failed(_))
            && (failed_of_its_own(job) || named.contains(&job.name) || summing.contains(&job.name) && red.len() > 1)
    };
    red.iter().copied().filter(|job| !explained(job)).collect()
}

/// Whether the run's results say a unit failed in a way the same commit fails again ([`results::Unbuilt::recurs`]),
/// whichever job's file says it: the commit cannot pass, so nothing of it is run again on that commit.
fn recurs(one: &Ran) -> bool {
    (one.results.as_ref()).is_ok_and(|run| run.unbuilt.iter().any(|unit| unit.recurs))
}

/// Whether the runs' results say so of a unit of this job.
fn recurs_in(ran: &[Ran], job: &str) -> bool {
    (ran.iter().flat_map(|one| &one.results)).any(|run| run.unbuilt.iter().any(|unit| unit.recurs && unit.job == job))
}

/// The jobs of the run of a full workflow whose workflow is run again: [`unexplained_red`], none where the engine cut the
/// run short ([`Cut`]): one cut for taking longer than it may judged nothing and is not asked for twice, one cut
/// beside a check the project runs first that failed is asked for anew where that check proves flaky, and one called off
/// by the early judging is not asked for again.
fn to_run_again<'a>(one: &'a Ran, named: &[String], summing: &[String]) -> Vec<&'a Check> {
    if one.cut != Cut::Never || recurs(one) {
        return Vec::new();
    }
    unexplained_red(one, named, summing)
}

/// How a full workflow whose run ended with a job nothing explains is run again.
enum HowAgain<'a> {
    /// The workflow is run again as a run of its own, once, where these jobs did not pass.
    Run(Vec<&'a Check>),
    /// The job that sums up the other jobs, red alone with every other job passed or skipped, is run again in its own
    /// run: it only gathers what they uploaded, so what it gathers is the same however often it runs.
    Job(&'a Check),
    /// The run is read at an attempt after the first with that job red alone, which says it was run again in its run
    /// already, so that it is not run again once more.
    Done(&'a Check),
}

/// How [`to_run_again`] says the workflow is run again: none where it is not. A job red alone that sums up the others
/// ([`unexplained_red`]) is run again in its own run where the run is its first attempt, and is the run it was run
/// again in where it is a later one; a run GitHub gave no attempt for, or any other red nothing explains, runs the
/// workflow again.
fn how_again<'a>(one: &'a Ran, named: &[String], summing: &[String]) -> Option<HowAgain<'a>> {
    let red = to_run_again(one, named, summing);
    let lone = match red.as_slice() {
        [job] if summing.contains(&job.name) && (one.jobs.iter()).filter(|j| red_job(j)).count() == 1 => Some(*job),
        _ => None,
    };
    match (lone, one.run.attempt) {
        (Some(job), Some(1)) => Some(HowAgain::Job(job)),
        (Some(job), Some(_)) => Some(HowAgain::Done(job)),
        _ if red.is_empty() => None,
        _ => Some(HowAgain::Run(red)),
    }
}

/// The page of a run at the attempt, where GitHub gave one; the run's own where it gave none.
fn attempt_url(run: &str, attempt: Option<u64>) -> String {
    match attempt {
        Some(attempt) => format!("{run}/attempts/{attempt}"),
        None => run.to_string(),
    }
}

/// The names of the tests the runs failed and of the checks they failed, each once, in the order the runs give them,
/// where nothing but tests and checks did not pass: each run's results were read, none has a unit not built, each job
/// that did not pass judged the code and found it wanting, and each such job reported a failed test of its own in
/// results of its own, or is among the jobs `accounted` for without ([`GitHub::accounted`]). A check is a job that did
/// not pass whose name is one of `named`, the checks the fast workflow runs by name, and that has no failed test of its
/// own. None where anything else did not pass, as a job of tests red for a step before or beside them, or one that
/// left no results, or where no test failed and no check did.
fn failed_alone(ran: &[Ran], accounted: &[String], named: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let mut tests: Vec<String> = Vec::new();
    let mut checks: Vec<String> = Vec::new();
    for one in ran {
        // default: a run whose results could not be read gives none (the commit is not judged as failing by tests and
        // checks alone), and the caller then says the whole of what failed.
        let run = one.results.as_ref().ok()?;
        let judged = (one.jobs.iter())
            .filter(|j| red_job(j))
            .all(|j| matches!(j.outcome, Outcome::Failed(_)));
        // A job that did not pass and reported no failed test of its own failed for something else, unless the run
        // again reproduces it or it only sums up the others.
        let own =
            (one.jobs.iter())
                .filter(|j| red_job(j))
                .all(|j| match run.reported.iter().any(|name| j.is_job(name)) {
                    true => (run.cases.iter()).any(|c| j.is_job(&c.job) && c.outcome == results::Outcome::Failed),
                    false => accounted.contains(&j.name),
                });
        if !run.unbuilt.is_empty() || !judged || !own {
            return None;
        }
        for case in (run.cases.iter()).filter(|c| c.outcome == results::Outcome::Failed) {
            if !tests.contains(&case.test.name) {
                tests.push(case.test.name.clone());
            }
        }
        // A check is a job of the name of one the fast workflow runs by name, that failed with no test of its own.
        let own_failed =
            |job: &Check| (run.cases.iter()).any(|c| job.is_job(&c.job) && c.outcome == results::Outcome::Failed);
        for job in (one.jobs.iter()).filter(|j| red_job(j) && named.contains(&j.name) && !own_failed(j)) {
            if !checks.contains(&job.name) {
                checks.push(job.name.clone());
            }
        }
    }
    (!tests.is_empty() || !checks.is_empty()).then_some((tests, checks))
}

/// Whether every job of the run ran to a conclusion, so that the run judged the code.
fn concluded(ran: &Ran) -> bool {
    (ran.jobs.iter()).all(|j| matches!(j.outcome, Outcome::Skipped | Outcome::Passed | Outcome::Failed(_)))
}

/// What became of each test named on the one run of the fast workflow, where the run judged them: every job of it ran
/// to a conclusion, and its results were read where a test is named. None where it judged nothing. Where no test is
/// named, as for a run of checks alone, which uploads no results, there is nothing to read of them.
fn judged<'a>(ran: &'a [Ran], tests: &'a [String]) -> Option<Vec<results::Row<'a>>> {
    let [one] = ran else {
        return None;
    };
    if !concluded(one) {
        return None;
    }
    if tests.is_empty() {
        return Some(Vec::new());
    }
    // default: unreadable results give none, so no test is said to have passed or failed from them.
    let run = one.results.as_ref().ok()?;
    Some(results::rows(tests, run))
}

/// The machine a run of a call is on, among those declared, as the title of the first of its runs that was not cancelled
/// and names one says; none where no such run stands.
fn machine_found(asked: &[Run], declared: &[String]) -> Option<String> {
    (asked.iter())
        .filter(|run| !run.cancelled())
        .find_map(|run| {
            declared
                .iter()
                .find(|machine| run.title.ends_with(&format!(" on {machine}")))
        })
        .cloned()
}

/// An older dispatch can name its runner anywhere in the display title.
fn machine_in_run_title(run: &Run, declared: &[String]) -> Option<String> {
    if let Some(machine) = machine_found(std::slice::from_ref(run), declared) {
        return Some(machine);
    }
    let separates = |ch: char| !ch.is_alphanumeric() && !matches!(ch, '-' | '_' | '.');
    let mut named = declared.iter().filter(|label| {
        run.title.match_indices(label.as_str()).any(|(at, name)| {
            run.title[..at].chars().next_back().is_none_or(separates)
                && run.title[at + name.len()..].chars().next().is_none_or(separates)
        })
    });
    let machine = named.next()?;
    named.next().is_none().then(|| machine.to_string())
}

/// The machine a job ran on as the engine names one, the runner label the projects declare: where the job asked for a
/// self-hosted runner, the project's declared runner among the labels it asked for, however its case is written, named as
/// the declaration names it; where it asked for none of that name, none, which says only that it is not known. A job on
/// machines of GitHub's own, where the workflow's declared runner is those, is on `github`.
pub(super) fn job_machine(job: &Check, declared: &str) -> Option<String> {
    if job.labels.iter().any(|label| label == "self-hosted") {
        return (job.labels.iter())
            .any(|label| label.eq_ignore_ascii_case(declared))
            .then(|| declared.to_string());
    }
    (declared == HOSTED).then(|| HOSTED.to_string())
}

/// The machine the job that reported a test ran on: where it ran on a self-hosted runner, [`job_machine`], the one rule
/// of which machine a self-hosted job ran on, whatever the case its label is written in (GitHub matches a job to its
/// runner by label without regard to case); where it ran on a machine of the host's, what its results file says of it,
/// which is none where the file says none.
pub(super) fn machine_of(job: Option<&Check>, declared: &str, said: Option<&String>) -> Option<String> {
    match job {
        Some(job) if job.labels.iter().any(|label| label == "self-hosted") => job_machine(job, declared),
        _ => said.cloned(),
    }
}

/// A step belongs to a single job of the run. Hosted jobs report the environment of their steps in machine.csv.
fn step_machine(
    name: &str,
    jobs: &[Check],
    declared: &str,
    reported: Result<String, String>,
) -> Result<String, String> {
    let mut matching = jobs.iter().filter(|job| job.is_job(name));
    let Some(job) = matching.next() else {
        return Err("the run has no job of that name".to_string());
    };
    if matching.next().is_some() {
        return Err("the run has more than one job of that name".to_string());
    }
    if matches!(job.outcome, Outcome::Skipped | Outcome::Queued) {
        return Err("GitHub says the job did not take a runner".to_string());
    }
    if job.labels.iter().any(|label| label == "self-hosted") {
        return job_machine(job, declared)
            .ok_or_else(|| format!("the self-hosted job did not ask for the declared runner {declared:?}"));
    }
    reported
}

/// Attach machines only from the directory that holds a step's timing file within its artifact. Two different
/// identities for one job make its reports unusable, since its steps were timed by one runner.
pub(super) fn assign_step_machines(
    artifacts: &mut [results::ArtifactSteps],
    jobs: &[Check],
    declared: &str,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut problems: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut known = BTreeMap::new();
    let mut conflicting = BTreeSet::new();
    for artifact in artifacts.iter_mut() {
        let mut machines = BTreeMap::new();
        for step in &mut artifact.steps {
            let job = step.job.as_str();
            let directory = step.directory.as_str();
            let machine = machines.entry((job, directory)).or_insert_with(|| {
                let reported = match artifact.machines.remove(directory) {
                    Some(report) => report,
                    None => {
                        let location = if directory.is_empty() {
                            "the root".to_string()
                        } else {
                            format!("directory {directory:?}")
                        };
                        Err(format!(
                            "no machine.csv was uploaded beside the timings in {location} of artifact {:?}",
                            artifact.name
                        ))
                    }
                };
                match step_machine(job, jobs, declared, reported) {
                    Ok(machine) => {
                        if let Some(before) = known.insert(job.to_string(), machine.clone())
                            && before != machine
                        {
                            conflicting.insert(job.to_string());
                        }
                        Some(machine)
                    }
                    Err(why) => {
                        problems.entry(job.to_string()).or_default().insert(why);
                        None
                    }
                }
            });
            step.machine.clone_from(machine);
        }
    }
    if !conflicting.is_empty() {
        for step in artifacts.iter_mut().flat_map(|artifact| &mut artifact.steps) {
            if conflicting.contains(&step.job) {
                step.machine = None;
            }
        }
    }
    for job in conflicting {
        problems
            .entry(job)
            .or_default()
            .insert("its machine reports name different machines".to_string());
    }
    problems
}

/// What the check before a merge says of how long the tests that passed took, against the history of the machine each
/// ran on: the failure, where a machine's tests took longer together than its own history says, one for each such
/// machine; and a note for each machine too young in merged checks to judge, and for the tests that said no machine.
/// `needed` is how many merged checks a machine needs to be judged.
fn by_time(words: &flow::agents::Check, needed: usize, judged: &Judged) -> (Option<String>, Vec<String>) {
    let said: Vec<String> = (judged.slower.iter())
        .map(|slower| {
            let slowest: Vec<String> = (slower.slowest.iter())
                .map(|test| {
                    fill(
                        &words.slower_test,
                        &[
                            ("test", &test.name),
                            ("unit", &test.unit),
                            ("millis", &test.millis.to_string()),
                            ("median", &test.median.to_string()),
                        ],
                    )
                })
                .collect();
            fill(
                &words.slower,
                &[
                    ("machine", &slower.machine),
                    ("tests", &slower.tests.to_string()),
                    ("checks", &slower.checks.to_string()),
                    ("sum", &slower.sum.to_string()),
                    ("median", &slower.median.to_string()),
                    ("line", &slower.line.to_string()),
                    ("slowest", &slowest.join(&words.slower_between)),
                ],
            )
        })
        .collect();
    let mut notes: Vec<String> = (judged.unjudged.iter())
        .map(|young| {
            fill(
                &words.not_judged,
                &[
                    ("machine", &young.machine),
                    ("checks", &young.checks.to_string()),
                    ("needed", &needed.to_string()),
                ],
            )
        })
        .collect();
    notes.extend((judged.unshared.iter()).map(|alone| {
        fill(
            &words.unshared,
            &[("machine", &alone.machine), ("checks", &alone.checks.to_string())],
        )
    }));
    if judged.unnamed > 0 {
        notes.push(fill(&words.unnamed, &[("count", &judged.unnamed.to_string())]));
    }
    ((!said.is_empty()).then(|| said.join("\n\n")), notes)
}

/// What the jobs of a run came to, as the work's records keep them: each that ran to a conclusion or that GitHub gave a time
/// for, with whether it passed and whether its name is one of the checks the fast workflow runs by name (`named`), and
/// the machine it ran on, by the runner the project's declaration names for the workflow (`declared`).
pub(super) fn jobs_read(jobs: &[Check], declared: &str, named: &[String]) -> Vec<Job> {
    (jobs.iter())
        .filter_map(|job| {
            let passed = match job.outcome {
                Outcome::Passed => Some(true),
                Outcome::Failed(_) => Some(false),
                _ => None,
            };
            let cut_off = matches!(job.outcome, Outcome::Broken(_));
            // A job that came to neither, was not cut off and has no time says nothing.
            if passed.is_none() && job.took.is_none() && !cut_off {
                return None;
            }
            let stopped_step = (job.steps.iter())
                // A job no runner took was in no step, whatever steps the host lists for it.
                .filter(|_| cut_off && job.runner.is_some())
                .find(|step| matches!(step.outcome, Outcome::Broken(_)))
                .map(|step| step.name.clone());
            Some(Job {
                name: job.name.clone(),
                millis: job.took.or(job.cut_after).map(|seconds| seconds * 1000),
                queued_millis: job.queued.map(|seconds| seconds * 1000),
                passed,
                named_check: named.contains(&job.name),
                machine: job_machine(job, declared),
                runner: job.runner.clone(),
                created_at: job.created,
                failed_step: job.failed_step.clone(),
                cut_off,
                stopped_step,
            })
        })
        .collect()
}

/// What a slice of a measurement came to, as the work's records keep it: its jobs, and no test and no step, since what
/// it measured is the project's own, and the commit of main it was measured against. `measure` is the measurement's
/// name, `again` the number of entries of the same name the request had before this one, and `slice` which slice of the
/// measurement's it is, from 0.
fn measure_reading(ran: &Ran<Table>, of: &Of<'_>, slice: u32) -> Reading {
    let (measuring, request) = (of.measuring, of.request);
    let declared = measuring.declared;
    Reading {
        asking: request.asking.name(),
        source: Source::Measure,
        commit: request.commit.to_string(),
        workflow: declared.workflow.clone(),
        again: measuring.again,
        measure: measuring.name.to_string(),
        slice,
        base: Some(of.base.clone()),
        steps: Vec::new(),
        jobs: jobs_read(&ran.jobs, &ran.machine, &[]),
        tests: Vec::new(),
        picked: picked_of(ran),
        run: Some(ran.run.id),
        measured_slice: judged_table(ran).map(|table| slice_rows(table, of, slice)),
    }
    .normalised()
}

/// The file of a slice's run whose rows the engine keeps to judge: none where its run did not finish with every job
/// passed, or its file could not be read, which ends the measurement at it.
fn judged_table(ran: &Ran<Table>) -> Option<&Table> {
    match (how_ended(ran), &ran.results) {
        (RunEnd::Finished, Ok(table)) => Some(table),
        // default: the rows of a run that did not finish, or of a file not read, are not judged; the result says why.
        _ => None,
    }
}

/// The rows of the slice as the work's records keep them, with what they are judged by for slice 0.
fn slice_rows(table: &Table, of: &Of<'_>, slice: u32) -> MeasuredSlice {
    let rows = (table.rows.iter().zip(&table.cells))
        .map(|(row, cells)| MeasuredRow {
            side: row.side.clone(),
            round: row.round,
            piece: row.piece.clone(),
            took: row.took.to_bits(),
            cells: cells.clone(),
        })
        .collect();
    let rule = (slice == 0).then(|| {
        let rule = of.measuring.rule();
        let metrics: serde_json::Map<String, serde_json::Value> = (rule.metrics.iter())
            .map(|metric| {
                let unit = of.measuring.declared.metrics.get(&metric.name);
                (
                    metric.name.clone(),
                    serde_json::json!({"unit": unit, "resolution": metric.resolution}),
                )
            })
            .collect();
        MeasuredRule {
            reference: rule.reference,
            twin: rule.twin,
            // default: a limit of more milliseconds than 64 bits hold is no time a declaration gives.
            too_long_ms: u64::try_from(of.limit.as_millis()).unwrap_or(u64::MAX),
            metrics: serde_json::Value::Object(metrics).to_string(),
        }
    });
    MeasuredSlice {
        columns: table.columns.clone(),
        rows,
        rule,
    }
}

fn tests_read(
    results: &Result<results::Run, String>,
    judging: Option<&Judging<'_>>,
    machine: impl Fn(&Case) -> Option<MachineName>,
) -> Vec<Test> {
    match results {
        Ok(run) => (run.cases.iter())
            .filter(|case| !matches!(case.outcome, results::Outcome::Skipped | results::Outcome::NotStarted))
            .map(|case| Test {
                test: NamedTest::of(&case.test.unit, &case.test.name),
                passed: case.outcome == results::Outcome::Passed,
                millis: case.millis,
                machine: machine(case),
                over_line: judging.is_some_and(|judging| {
                    case.millis.is_some_and(|millis| millis > judging.limit)
                        && (judging.tests.iter()).any(|c| c.unit == case.test.unit && c.name == case.test.name)
                }),
            })
            .collect(),
        // default: this builds the record of how long jobs and tests took, so a run with unreadable results keeps only
        // its jobs, while the verdict says the results were unread elsewhere.
        Err(_) => Vec::new(),
    }
}

/// What the jobs and the tests of a run came to, as the work's records keep it: each job that ran to a conclusion or
/// that GitHub gave a time for, with whether it passed and whether its name is one of the checks the fast workflow runs
/// by name (`named`), and each test the run ran, with its time where it gave one and the machine it ran on, by the
/// runner the project's declaration names for the workflow (`declared`); one of the candidates `judging` gives that
/// took longer than its limit in a run that judged the code (every job ran to a conclusion) said so. A run whose results
/// could not be read has its jobs only.
fn reading(
    ran: &Ran,
    source: Source,
    workflow: &str,
    request: Request<'_>,
    named: &[String],
    judging: Option<&Judging<'_>>,
) -> Reading {
    let declared = ran.machine.as_str();
    let jobs = jobs_read(&ran.jobs, declared, named);
    let judged_the_code = concluded(ran);
    let tests = tests_read(&ran.results, judging.filter(|_| judged_the_code), |case| {
        machine_of(
            ran.jobs.iter().find(|job| job.is_job(&case.job)),
            declared,
            case.machine.as_ref(),
        )
        .as_deref()
        .map(MachineName::of)
    });
    let steps = (ran.steps.iter())
        .map(|seconds| Step {
            command: seconds.command.clone(),
            step: seconds.step.clone(),
            unit: seconds.unit.clone(),
            machine: seconds.machine.clone(),
            millis: seconds.millis,
            job: Some(seconds.job.clone()),
            // default: the result of the job is on the reading's jobs, and is kept once, there.
            job_passed: None,
            status: seconds.status,
        })
        .collect();
    Reading {
        asking: request.asking.name(),
        source,
        commit: request.commit.to_string(),
        workflow: workflow.to_string(),
        again: request.again,
        slice: 0,
        measure: String::new(),
        base: None,
        steps,
        jobs,
        tests,
        picked: picked_of(ran),
        run: Some(ran.run.id),
        measured_slice: None,
    }
    .normalised()
}

/// Whether the job of this name passed, as its own conclusion: true where it passed, false where it failed, and none where
/// it came to neither (cancelled, skipped, not ended), where the run has no job of the name and where it has more than one,
/// which none of them is the one that reported a step.
pub(super) fn job_passed(jobs: &[Check], name: &str) -> Option<bool> {
    let mut named = jobs.iter().filter(|job| job.is_job(name));
    let job = named.next()?;
    if named.next().is_some() {
        return None;
    }
    match job.outcome {
        Outcome::Passed => Some(true),
        Outcome::Failed(_) => Some(false),
        _ => None,
    }
}

/// Where the engine placed a run and why, as the work's records keep it.
fn picked_of<T>(ran: &Ran<T>) -> Option<Picked> {
    (!ran.machine.is_empty()).then(|| Picked {
        machine: ran.machine.clone(),
        why: ran.why.name().to_string(),
    })
}

/// The number of the work the message of a merge names, in its last line `Work: W<n>`; none where it has none.
pub(super) fn work_line(message: &str) -> Option<u64> {
    let line = message.lines().rev().find(|line| !line.trim().is_empty())?;
    // default: a work line that holds no number names no work, as a message with none does.
    line.strip_prefix("Work: W")?.trim().parse().ok()
}

/// The input that says how long one test may run before it is stopped, in whole seconds, where the project's workflows
/// take one and the history of its merged checks says it.
pub(super) fn test_stop(input: &str, stop: &Stop) -> Option<(String, String)> {
    if input.is_empty() {
        return None;
    }
    Some((input.to_string(), stop.test_seconds()?.to_string()))
}

/// The input that says the number of the work the run is asked for, where the project's workflows take one.
fn work_number(input: &str, request: Request<'_>) -> Option<(String, String)> {
    if input.is_empty() {
        return None;
    }
    Some((input.to_string(), request.work.0.to_string()))
}

/// One run of a full workflow to ask for.
struct FullRun<'a> {
    workflow: &'a str,
    commit: &'a str,
    call: &'a str,
    runner: &'a str,
    work: WorkNumber,
    lot_input: Option<&'a LotInput<'a>>,
    kind: RunKind,
}

/// The inputs a run of a full workflow is asked for with.
fn full_inputs(full: &CiFull, asked: &FullRun<'_>, stop: &Stop) -> Result<Vec<(String, String)>, Failed> {
    let mut inputs = vec![
        (full.commit_input.clone(), asked.commit.to_string()),
        (full.call_input.clone(), asked.call.to_string()),
        (full.runner_input.clone(), asked.runner.to_string()),
    ];
    inputs.extend(test_stop(&full.test_stop_input, stop));
    if !full.work_input.is_empty() {
        inputs.push((full.work_input.clone(), asked.work.0.to_string()));
    }
    if let Some(lot) = asked.lot_input {
        lot.add(asked.workflow, &mut inputs)?;
    }
    if !full.kind_input.is_empty() {
        inputs.push((full.kind_input.clone(), asked.kind.wire().to_string()));
    }
    Ok(inputs)
}

fn fast_inputs(
    fast: &CiFast,
    request: Request<'_>,
    named: &Named,
    call: &str,
    runner: &str,
    budget: Option<u64>,
    stop: &Stop,
) -> Result<Vec<(String, String)>, Failed> {
    let selection = Selection::new(named);
    let mut inputs = vec![
        (fast.commit_input.clone(), request.commit.to_string()),
        (fast.call_input.clone(), call.to_string()),
        (fast.runner_input.clone(), runner.to_string()),
        (fast.tests_input.clone(), selection.tests),
    ];
    if let Some(checks) = selection.checks {
        inputs.push((fast.checks_input.clone(), checks));
    }
    inputs.extend(test_stop(&fast.test_stop_input, stop));
    if let Some(budget) = budget
        && !fast.budget_input.is_empty()
    {
        inputs.push((fast.budget_input.clone(), budget.to_string()));
    }
    inputs.extend(work_number(&fast.work_input, request));
    if let Some(lot) = request.lot_input {
        lot.add(&fast.workflow, &mut inputs)?;
    }
    Ok(inputs)
}

fn prefix_evidence(listed: &[Run], call: &str, bound: Option<u64>, stop: &Stop) -> crate::host::prefix::Evidence {
    use crate::host::prefix::Evidence;
    let mut matching = listed.iter().filter(|run| {
        // default: without a receipt the exact call identifying the prefix must be in the listing.
        bound.map_or_else(|| run.title.contains(call), |id| run.id == id)
    });
    let Some(run) = matching.next() else {
        return Evidence::Unknown;
    };
    if matching.next().is_some()
        || !run.completed
        || run.attempt != Some(1)
        || unseen_rerun_attempt(run, stop).is_some()
    {
        return Evidence::Unknown;
    }
    match run.conclusion.as_deref() {
        Some("success") => Evidence::Passed,
        Some("failure") => Evidence::Failed,
        _ => Evidence::Unknown,
    }
}

/// A test a request names whose median, by the project's earlier fast runs, is over the budget, or which a request is
/// refused with: its name, and its median in milliseconds, none where no fast run timed it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Refused<'a> {
    pub(super) name: &'a str,
    pub(super) median: Option<f64>,
}

/// The tests of a request known to take longer than the budget, in whole seconds, together or one alone, by the median
/// of each one's times in the project's earlier fast runs: each test named, once, trimmed, in the order named, where
/// the request is refused; none where it is not. A test no fast run timed counts for nothing, and is never refused for
/// itself.
pub(super) fn over_budget<'a>(
    tests: &'a [String],
    budget: u64,
    median: impl Fn(&str) -> Option<f64>,
) -> Option<Vec<Refused<'a>>> {
    let mut seen = BTreeSet::new();
    let named: Vec<Refused<'a>> = (tests.iter())
        .map(|t| t.trim())
        .filter(|t| seen.insert(*t))
        .map(|name| Refused {
            name,
            median: median(name),
        })
        .collect();
    let limit = budget as f64 * 1000.0;
    let sum: f64 = named.iter().filter_map(|t| t.median).sum();
    (sum > limit).then_some(named)
}

/// Whole seconds of a time in milliseconds, rounded up: a time over a budget is said over it.
fn seconds_up(millis: f64) -> u64 {
    (millis / 1000.0).ceil() as u64
}

/// Whether a request that failed so may still have been taken: not where GitHub answered it with a refusal, its limit
/// on requests among them; no answer and a fault of GitHub's own leave it open.
fn may_have_been_taken(failed: &Failed) -> bool {
    let limited = (failed.hindrance.as_ref()).is_some_and(|hindrance| hindrance.obstacle == Obstacle::Limit);
    failed.kind != Some(Failure::Other) && !limited
}

/// What a request refused for its budget is told, in the words of the tool's file: each test named with why.
fn refused_words(
    github: &flow::agents::GithubWords,
    result: &ResultWords,
    refused: &[Refused<'_>],
    budget: u64,
) -> String {
    let budget_s = budget.to_string();
    let sum = seconds_up(refused.iter().filter_map(|t| t.median).sum()).to_string();
    let lines: Vec<String> = (refused.iter())
        .map(|t| {
            let why = match t.median {
                Some(median) => {
                    let median_s = seconds_up(median).to_string();
                    let word = if median > budget as f64 * 1000.0 {
                        &github.refused_over
                    } else {
                        &github.refused_sum
                    };
                    fill(word, &[("median", &median_s), ("sum", &sum), ("budget", &budget_s)])
                }
                None => github.refused_untimed.clone(),
            };
            fill(&result.test, &[("name", t.name), ("became", &why), ("time", "")])
        })
        .collect();
    fill(
        &github.over_budget,
        &[("budget", &budget_s), ("tests", &lines.join("\n"))],
    )
}

/// The record of what a request refused for its budget kept from running: every test named.
fn refused_record(refused: &[Refused<'_>]) -> Vec<work::Short> {
    (refused.iter())
        .map(|t| work::Short {
            name: t.name.to_string(),
            how: work::ShortHow::Refused,
            millis: t.median.map(|m| m.round() as u64),
        })
        .collect()
}

/// The record of what the budget of a run kept from running to its end: each test named, once, that it stopped or did
/// not start, with how long a stopped one ran, its cases' times together.
fn short_record(tests: &[String], run: &results::Run) -> Vec<work::Short> {
    let mut seen = BTreeSet::new();
    (results::rows(tests, run).into_iter())
        .filter(|row| seen.insert(row.named.trim()))
        .filter_map(|row| {
            let how = match row.became {
                Became::Stopped => work::ShortHow::Stopped,
                Became::NotStarted => work::ShortHow::NotStarted,
                _ => return None,
            };
            let times: Vec<u64> = (row.matched.iter())
                .filter(|c| c.outcome == results::Outcome::Stopped)
                .filter_map(|c| c.millis)
                .collect();
            Some(work::Short {
                name: row.named.trim().to_string(),
                how,
                millis: (!times.is_empty()).then(|| times.iter().sum()),
            })
        })
        .collect()
}

/// Which of the project's workflows a result says what became of: the fast one or the full ones.
pub(super) enum Role {
    Fast,
    Full,
}

/// A measurement a request names, as the project declares it, with the inputs the request sets, and its place among
/// the measurements the request names, which tells its run from that of another of them.
pub(super) struct Measuring<'a> {
    pub(super) name: &'a str,
    pub(super) declared: &'a Measurement,
    /// The machines of the declaration it is placed on: those it is not refused for a step that failed there for several
    /// works.
    pub(super) runners: Vec<String>,
    pub(super) set: &'a BTreeMap<String, String>,
    /// The resolution of each metric the request sets in place of the declaration's.
    pub(super) resolution: &'a BTreeMap<String, Resolution>,
    pub(super) place: usize,
    /// How many entries of the request before this one name the same measurement: what tells the runs of one request apart
    /// that are of one measurement.
    pub(super) again: u32,
}

impl Measuring<'_> {
    /// What its rows are judged by: the reference, the twin, the other sides in the declaration's order, and each
    /// metric, in the order of the declaration's, with the resolution in force: the request's, else the declaration's,
    /// else none.
    fn rule(&self) -> comparing::Declared {
        let declared = self.declared;
        comparing::Declared {
            reference: declared.reference.clone(),
            twin: declared.twin.clone(),
            others: (declared.sides.iter())
                .filter(|side| **side != declared.reference && **side != declared.twin)
                .cloned()
                .collect(),
            slice_rounds: declared.slice_rounds,
            metrics: (declared.metrics.keys())
                .map(|name| comparing::Metric {
                    name: name.clone(),
                    resolution: (self.resolution.get(name))
                        .or_else(|| declared.resolution.get(name))
                        .map(|part| part.0),
                })
                .collect(),
        }
    }
}

/// What a slice is run for: the measurement, the commit of main the work's change began from, the request, and the
/// metrics that decide for it.
struct Of<'a> {
    measuring: &'a Measuring<'a>,
    base: &'a Base,
    request: Request<'a>,
    deciding: &'a [String],
    /// The time the measurement's slices may take together.
    limit: Duration,
}

/// A slice that ran: what it asked for, what its run came to, and the turn it took on its machine, none where it ran
/// on GitHub's own.
struct SliceRan {
    asked: Slice,
    ran: Ran<Table>,
    hold: Option<MachineHold>,
    previous_wait_ms: u64,
    /// The time its run was allowed.
    allowed: Duration,
}

/// How a slice that ends the measurement ended: its number from 0, how its run ended, and whether its file could not be
/// read.
#[derive(Clone, Copy)]
struct SliceEnd {
    number: u32,
    how: RunEnd,
    unreadable: bool,
    /// The time its run was allowed.
    allowed: Duration,
}

/// Why a measurement stopped.
#[derive(Clone, Copy)]
enum Stopped {
    /// Every piece ended, and none at the last look for want of time for a further slice of it.
    Ended,
    /// No piece goes on, and the last look, or the look under way, ended one as what it still needs would not end in the
    /// time left.
    Time,
    /// A slice did not finish with every job passed, or gave no file the engine could read.
    Slice(SliceEnd),
    /// The owner or the overseer cancelled what was left of it.
    Cancelled,
}

/// What the slices of a measurement came to: the comparisons, why it stopped, the rule they were judged by, and the time
/// its slices may take together and what was left of it.
struct Ended<'a> {
    judged: &'a comparing::Judged,
    /// Who cancelled it and why, where [`Stopped::Cancelled`].
    dropped: Option<Dropped>,
    stopped: Stopped,
    rule: &'a comparing::Declared,
    left: Duration,
    limit: Duration,
    /// The least time between two checks of a machine's runners while a slice timed.
    gap: Duration,
}

#[cfg(test)]
fn test_recovery_inputs(call: &str, setting: &str) -> Vec<(String, String)> {
    vec![("call".into(), call.into()), ("setting".into(), setting.into())]
}

#[cfg(test)]
pub(crate) fn test_recovery_digests(call: &str, setting: &str) -> (String, String) {
    let inputs = test_recovery_inputs(call, setting);
    (
        DispatchInputs::new(&inputs).digest().unwrap(),
        DispatchInputs::new(&inputs).comparison_digest("call").unwrap(),
    )
}

impl<A: Api> GitHub<A> {
    /// The words of the tool, or why there are none.
    pub(super) fn tool(&self) -> Result<&Tool, String> {
        self.config
            .tool
            .as_ref()
            .ok_or_else(|| "the words of run_tests (agents/tools/run_tests.toml) are not given".to_string())
    }

    /// What is said where the run asked of the host cannot be had, as the tool's file gives it.
    pub(super) fn run_words(&self) -> Result<&RunWords, String> {
        (self.tool()?.run.as_ref()).ok_or_else(|| "the words of run_tests have no [run]".to_string())
    }

    /// The budget of what asked, in whole seconds: for a call of `run_tests`, the project's `ci.fast.budget`, or else
    /// the one the tool's file gives every project; none for a round of the check before a merge or of the act
    /// `precheck`, whose runs again of what failed run whole, as the full workflows did.
    pub(super) fn budget(&self, given: &Given, asking: Asking) -> Result<Option<u64>, String> {
        if matches!(asking, Asking::Round(..)) {
            return Ok(None);
        }
        let own = (given.ci.as_ref()).and_then(|ci| ci.fast.budget.as_deref());
        let (key, text) = match own {
            Some(own) => ("ci.fast.budget", own),
            None => {
                let fast = (self.tool()?.fast.as_ref())
                    .ok_or("the words of run_tests (agents/tools/run_tests.toml) have no [fast]")?;
                ("fast.budget of run_tests", fast.budget.as_str())
            }
        };
        flow::agents::budget_of(text)
            .map(Some)
            .map_err(|why| format!("{key}: {why}"))
    }

    /// What a request of `run_tests` whose tests are known by the project's earlier fast runs to take longer than its
    /// budget is told, where it is ([`over_budget`]), said as kept from running; none where it may run, or where it
    /// names no test. Nothing has run or been pushed.
    pub(super) fn refused_for_time(
        &self,
        given: &Given,
        named: &Named,
        asking: Asking,
        stop: &Stop,
    ) -> Result<Option<String>, String> {
        let Some(budget) = self.budget(given, asking)? else {
            return Ok(None);
        };
        let Some(refused) = over_budget(&named.tests, budget, |test| stop.fast_median(test)) else {
            return Ok(None);
        };
        let tool = self.tool()?;
        let github = (tool.github.as_ref()).ok_or("the words of run_tests have no [github]")?;
        let result = (tool.result.as_ref()).ok_or("the words of run_tests have no [result]")?;
        stop.short_of_time(asking, budget, refused_record(&refused));
        Ok(Some(refused_words(github, result, &refused, budget)))
    }

    /// The failure of the check that cannot run the full workflows: held, where the only fault is a machine this
    /// installation lacks, and otherwise refused. It says which reading of the declaration it comes of.
    fn check_refused(&self, refused: Unrunnable, given: &super::Given) -> Result<Failed, String> {
        Ok(match refused {
            Unrunnable::Why(why) => Failed::refused(self.says_which_reading(why, given)?),
            Unrunnable::NoRunner(why) => Failed::held(self.says_which_reading(why, given)?, Obstacle::NoRunner, None),
        })
    }

    /// Why a workflow's runners are not all ones this installation has, in the words of the tool's file, for the first
    /// that is not; none where each is.
    pub(super) fn runner_missing(&self, runners: &[String]) -> Result<Option<String>, String> {
        let words = self
            .tool()?
            .github
            .as_ref()
            .ok_or("the words of run_tests have no [github]")?;
        let installed = self.tuned().runners.clone();
        let have = installed.join(", ");
        Ok((runners.iter())
            .find(|runner| !installed.contains(runner))
            .map(|runner| fill(&words.runner_missing, &[("runner", runner), ("have", &have)])))
    }

    /// Why a request that names tests or checks cannot be run by the project's fast workflow, or that workflow. A request that names neither is refused by its caller, before this is asked.
    pub(super) fn fast_role<'a>(
        &'a self,
        ci: Option<&'a Ci>,
        named: &Named,
    ) -> Result<Result<&'a CiFast, Unrunnable>, String> {
        if let Err(why) = test_names_on_one_line(&named.tests) {
            return Ok(Err(Unrunnable::Why(why)));
        }
        let words = self
            .tool()?
            .github
            .as_ref()
            .ok_or("the words of run_tests have no [github]")?;
        let Some(ci) = ci else {
            return Ok(Err(Unrunnable::Why(words.no_fast.clone())));
        };
        let fast = &ci.fast;
        let unknown: Vec<&str> = (named.checks.iter())
            .filter(|c| !fast.checks.contains(c))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            let (runs, unknown) = (fast.checks.join(", "), unknown.join(", "));
            return Ok(Err(Unrunnable::Why(fill(
                &words.unknown_checks,
                &[("runs", &runs), ("unknown", &unknown)],
            ))));
        }
        match self.runner_missing(&fast.runners)? {
            Some(why) => Ok(Err(Unrunnable::NoRunner(why))),
            None => Ok(Ok(fast)),
        }
    }

    /// A refusal that comes of the project's declaration, with which reading of the declaration it was made from: the
    /// commit of main and when it was read, and, where main holds a newer one the engine cannot use, which and why. The
    /// refusal as it is where the host holds no reading.
    pub(super) fn says_which_reading(&self, refused: String, given: &super::Given) -> Result<String, String> {
        let Some(read) = &given.read else {
            return Ok(refused);
        };
        let words = self
            .tool()?
            .github
            .as_ref()
            .ok_or("the words of run_tests have no [github]")?;
        let mut said = vec![
            refused,
            fill(&words.declaration_read, &[("commit", &read.commit), ("at", &read.at)]),
        ];
        if let Some(behind) = &read.behind {
            said.push(fill(
                &words.declaration_behind,
                &[("commit", &behind.commit), ("why", &behind.why)],
            ));
        }
        Ok(said.join("\n"))
    }

    /// The measurements a request names as the project declares them, or why the request cannot be run, in the words of
    /// the tool's file, every reason at once, each once: the project declares no measurement; it declares none of a
    /// name named; a measurement named is set an input it does not let an agent set, or a resolution of a metric it does
    /// not have or that is no part above 0 and under 1; or it runs on a machine the installation lacks. A request that
    /// names none does not ask this. A measurement is placed on those of its machines that are not refused it, where a
    /// step failed for several works that `refused` names, and is refused where every machine of it is.
    pub(super) fn measurements<'a>(
        &'a self,
        ci: Option<&'a Ci>,
        named: &'a [Measure],
        refused_on: &[NotPlaced],
    ) -> Result<Result<Vec<Measuring<'a>>, Unrunnable>, String> {
        let words = self
            .tool()?
            .github
            .as_ref()
            .ok_or("the words of run_tests have no [github]")?;
        let declared = match ci {
            Some(ci) if !ci.measure.is_empty() => &ci.measure,
            _ => return Ok(Err(Unrunnable::Why(words.no_measure.clone()))),
        };
        let mut refused: Vec<String> = Vec::new();
        let mut missing_runners: Vec<String> = Vec::new();
        let mut refuse = |why: String| {
            if !refused.contains(&why) {
                refused.push(why);
            }
        };
        let mut measuring = Vec::new();
        for (place, asked) in named.iter().enumerate() {
            let Some((name, measurement)) = declared.get_key_value(&asked.name) else {
                let names: Vec<String> = declared.keys().map(|name| format!("`{name}`")).collect();
                refuse(fill(
                    &words.unknown_measure,
                    &[("name", &asked.name), ("declared", &names.join(", "))],
                ));
                continue;
            };
            let closed: Vec<&str> = (asked.inputs.keys())
                .filter(|input| !measurement.open.contains(*input))
                .map(String::as_str)
                .collect();
            if !closed.is_empty() {
                let open: Vec<String> = measurement.open.iter().map(|input| format!("`{input}`")).collect();
                let open = if open.is_empty() {
                    words.none_open.clone()
                } else {
                    open.join(", ")
                };
                let closed: Vec<String> = closed.iter().map(|input| format!("`{input}`")).collect();
                refuse(fill(
                    &words.not_open,
                    &[("name", name), ("inputs", &closed.join(", ")), ("open", &open)],
                ));
                continue;
            }
            let metrics: Vec<String> = measurement.metrics.keys().map(|metric| format!("`{metric}`")).collect();
            let wrong: Vec<String> = (asked.resolution.iter())
                .filter_map(|(metric, part)| match () {
                    () if !measurement.metrics.contains_key(metric) => Some(fill(
                        &words.resolution_no_metric,
                        &[("metric", metric), ("metrics", &metrics.join(", "))],
                    )),
                    () if !part.is_a_part() => Some(fill(
                        &words.resolution_no_part,
                        &[("metric", metric), ("value", &part.0.to_string())],
                    )),
                    () => None,
                })
                .collect();
            if !wrong.is_empty() {
                refuse(fill(
                    &words.resolution_refused,
                    &[("name", name), ("why", &wrong.join("; "))],
                ));
                continue;
            }
            if let Some(missing) = self.runner_missing(&measurement.runners)? {
                if !missing_runners.contains(&missing) {
                    missing_runners.push(missing);
                }
                continue;
            }
            // A machine that takes the gate times only under it, and only an input that holds `{gate}` tells the
            // workflow to take it: where none does, the measurement would be timed beside the machine's other jobs
            // unseen.
            if !measurement.maps_the_gate()
                && let Some(machine) =
                    (measurement.runners.iter()).find(|runner| self.config.machines.takes_the_gate(runner))
            {
                refuse(fill(
                    &words.gate_unmapped,
                    &[
                        ("name", name),
                        ("machine", machine),
                        ("place", flow::agents::MEASURED_GATE),
                    ],
                ));
                continue;
            }
            let refusing = |runner: &String| {
                refused_on
                    .iter()
                    .find(|r| r.workflow == measurement.workflow && r.measure == *name && r.machine == *runner)
            };
            let runners: Vec<String> = (measurement.runners.iter())
                .filter(|runner| refusing(runner).is_none())
                .cloned()
                .collect();
            if runners.is_empty() {
                for fault in measurement.runners.iter().filter_map(refusing) {
                    refuse(fill(
                        &words.machine_fault,
                        &[
                            ("name", name),
                            ("machine", &fault.machine),
                            ("job", &fault.job),
                            ("step", &fault.step),
                            ("observation", &format!("O{}", fault.observation)),
                        ],
                    ));
                }
                continue;
            }
            measuring.push(Measuring {
                name,
                declared: measurement,
                runners,
                set: &asked.inputs,
                resolution: &asked.resolution,
                place,
                again: named[..place].iter().filter(|before| before.name == asked.name).count() as u32,
            });
        }
        // A request with something else wrong is refused with every reason; one whose only fault is a machine this
        // installation lacks waits for it.
        Ok(match (refused.is_empty(), missing_runners.is_empty()) {
            (true, true) => Ok(measuring),
            (true, false) => Err(Unrunnable::NoRunner(missing_runners.join("\n"))),
            (false, _) => {
                refused.append(&mut missing_runners);
                Err(Unrunnable::Why(refused.join("\n")))
            }
        })
    }

    /// The machines this project's workflows may run on that are not GitHub's own, each once: every runner the fast and the
    /// full workflows and the measurements name, which the turns of the measurements on a machine are shared by.
    pub(super) fn declared_machines(&self) -> Vec<String> {
        let given = self.given();
        let Some(ci) = given.ci.as_ref() else {
            return Vec::new();
        };
        let mut machines: Vec<String> = (ci.fast.runners.iter())
            .chain(ci.full.runners.iter())
            .chain(ci.measure.values().flat_map(|measurement| measurement.runners.iter()))
            .filter(|runner| *runner != HOSTED)
            .cloned()
            .collect();
        machines.sort();
        machines.dedup();
        machines
    }

    /// The runs of this project's workflows on the machine that have not completed, by their links: each run by hand on
    /// main, as the look every wait on that workflow shares found them, of a workflow that may run on the machine and is
    /// titled as run on it where the machine is engine-only (every job there is the engine's, so any workflow's run is
    /// what a measurement waits for); otherwise of a workflow of a measurement that may run there.
    pub(super) async fn running_on(&self, machine: &str, engine_only: bool) -> Result<Vec<String>, Failed> {
        let given = self.given();
        let Some(ci) = given.ci.as_ref() else {
            return Ok(Vec::new());
        };
        let mut workflows: Vec<&str> = (ci.measure.values())
            .filter(|measurement| measurement.runners.iter().any(|runner| runner == machine))
            .map(|measurement| measurement.workflow.as_str())
            .collect();
        if engine_only {
            if ci.fast.runners.iter().any(|runner| runner == machine) {
                workflows.push(&ci.fast.workflow);
            }
            if ci.full.runners.iter().any(|runner| runner == machine) {
                workflows.extend(ci.full.workflows.iter().map(String::as_str));
            }
        }
        workflows.sort_unstable();
        workflows.dedup();
        let on = format!(" on {machine}");
        let mut going = Vec::new();
        for workflow in workflows {
            let found = (self.looks)
                .runs(&self.api, workflow, &self.project.main, self.config.fast_poll)
                .await?;
            going.extend(
                (found.runs.into_iter())
                    .filter(|run| !run.completed)
                    // A run of a machine that is not engine-only is any run of a measurement's workflow there.
                    .filter(|run| !engine_only || run.title.ends_with(&on))
                    .map(|run| run.url),
            );
        }
        Ok(going)
    }

    /// The names of the runners of this machine's label that are busy, as the repository's runners and its
    /// organisation's list them. Why GitHub could not say, where a layer of the runners could not be read or a runner
    /// does not say whether it is busy: what is not known is no sign that the machine is free.
    pub(super) async fn busy_on(&self, machine: &str) -> Result<Vec<String>, Failed> {
        let listed = online_with_label(&self.api.runners().await, machine);
        Ok(listed.busy(machine)?.map(str::to_string).collect())
    }

    /// What GitHub lists of the runners of each machine declared that is not GitHub's own: read once for all of them, and
    /// only where there is more than one machine to choose from.
    async fn listed_for(&self, declared: &[String]) -> BTreeMap<String, OnLabel> {
        let mut listed = BTreeMap::new();
        if declared.len() < 2 {
            return listed;
        }
        let runners = self.api.runners().await;
        for machine in declared.iter().filter(|machine| *machine != HOSTED) {
            listed.insert(machine.clone(), online_with_label(&runners, machine));
        }
        listed
    }

    /// The machine a run of the call is on already, among those declared, as the title of the run says: a run asked for
    /// before the engine started again; none where no run of it that was not cancelled stands, or its title names none
    /// of them. With it, the runs of the call GitHub listed, which a wait that follows takes as the runs asked for
    /// before, so that they are not read twice. The outer none is that it was told to stop.
    async fn found_on(
        &self,
        workflow: &str,
        call: &str,
        declared: &[String],
        stop: &Stop,
    ) -> Result<Option<(Option<String>, Vec<Run>)>, Failed> {
        let asking = EarlyRun {
            workflow: workflow.into(),
            call: call.into(),
        };
        let pending = stop.records_check_ci() && stop.awaits_listing(&asking);
        let binding = stop.dispatch_run(&asking);
        if !pending
            && binding.is_none()
            && let Some(asked) = self.looks.recovered(workflow, &self.project.main, call)
        {
            return Ok(Some((machine_found(&asked, declared), asked)));
        }
        let Some((asked, _, _)) = self
            .runs_for(workflow, call, Duration::ZERO, Seeking::Earlier, stop)
            .await?
        else {
            return Ok(None);
        };
        let machine = if pending {
            None
        } else if binding.is_some() && asked.iter().any(|run| !run.cancelled()) {
            stop.dispatch_runner(&asking)
                .or_else(|| machine_found(&asked, declared))
        } else {
            machine_found(&asked, declared)
        };
        Ok(Some((machine, asked)))
    }

    /// Places the runs of a request on one of the machines declared, as `runs`, the workflows with their calls, which go
    /// on the same machine; and keeps the place until what is returned is dropped. Where a run of the request is on one
    /// already, that is the machine. Otherwise the engine's account picks ([`super::machines::choose`]) from what GitHub
    /// lists of the idle runners and where the work's build is; where every machine declared is closed by a measurement
    /// the wait is said and goes on until one opens. None where it was told to stop. With the place, the runs of each call
    /// GitHub listed, where the place was taken as they were listed, none where it was waited for: the runs of a call
    /// are then read again by the wait for them, which is not to read stale lists. The wait for a machine is said as the
    /// part of what goes on together the runs are (`part`, [`Stop::say_part`]), where they are one.
    async fn place_run(
        &self,
        declared: &[String],
        runs: &[(&str, &str)],
        part: Option<usize>,
        stop: &Stop,
    ) -> Result<Option<Pick>, Failed> {
        let mut earlier = Vec::new();
        for (workflow, call) in runs {
            let Some((found, listed)) = self.found_on(workflow, call, declared, stop).await? else {
                return Ok(None);
            };
            earlier.push(Some(listed));
            if let Some(machine) = found {
                let placed = self.config.machines.place_found(&machine);
                earlier.resize(runs.len(), None);
                return Ok(Some(Pick { placed, earlier }));
            }
        }
        self.place_anew(declared, earlier, part, stop).await
    }

    /// [`GitHub::place_run`] for a fast workflow whose runs GitHub listed already.
    async fn place_listed(
        &self,
        declared: &[String],
        listed: Vec<Run>,
        part: Option<usize>,
        lookup_failed: Option<&Lookup>,
        stop: &Stop,
    ) -> Result<Option<Pick>, Failed> {
        if let Some(machine) = machine_found(&listed, declared) {
            let placed = self.config.machines.place_found(&machine);
            return Ok(Some(Pick {
                placed,
                earlier: vec![Some(listed)],
            }));
        }
        tokio::select! {
            biased;
            () = dispatch_lookup_failed(lookup_failed, part) => Ok(None),
            picked = self.place_anew(declared, vec![Some(listed)], part, stop) => picked,
        }
    }

    /// Places runs none of whose calls has a run on a machine already, as [`GitHub::place_run`] says, given the runs of
    /// each call GitHub listed: given back with the place where it was taken at once, and none where it was waited for.
    async fn place_anew(
        &self,
        declared: &[String],
        mut earlier: Vec<Option<Vec<Run>>>,
        part: Option<usize>,
        stop: &Stop,
    ) -> Result<Option<Pick>, Failed> {
        let machines = &self.config.machines;
        let since = machines.now()?;
        let mut changes = machines.changes();
        loop {
            if let Some(why) = machines.recovery_fault(declared) {
                return Err(Failed::refused(why));
            }
            let listed = self.listed_for(declared).await;
            // What was read is told as it was, a list that could not be read included, so that a machine whose runners
            // cannot be counted is seen where no run waits for it.
            for (machine, on_label) in &listed {
                if let Some(seen) = on_label.seen() {
                    stop.machine(machine, OfMachine::Runners(seen));
                }
            }
            match machines.place(declared, stop.built_on(), &|machine| match listed.get(machine) {
                Some(on_label) => Idle::Known(on_label.idle()),
                None if machine == HOSTED => Idle::Unlimited,
                // default: a machine that was not listed, as where there is one declared, is not known to have one idle.
                None => Idle::Known(0),
            }) {
                Ok(placed) => return Ok(Some(Pick { placed, earlier })),
                Err(wait) => {
                    earlier.iter_mut().for_each(|listed| *listed = None);
                    let waits = Along::WaitsForMachine {
                        machine: wait.machine,
                        since: since.0,
                        behind: wait.behind,
                    };
                    match part {
                        Some(part) => stop.say_part(part, waits),
                        None => stop.say(Some(waits)),
                    }
                    tokio::select! {
                        Ok(()) = changes.changed() => {}
                        () = stop.told() => return Ok(None),
                    }
                }
            }
        }
    }

    /// Runs the measurement on the commit, pushed already, in slices, and says what became of it; none where it was told
    /// to stop. After each slice the rows so far are judged ([`comparing::judge`]), which says the next slice to ask
    /// for: the first runs rounds of every piece from 1, and a later one goes on with a look or starts the next with the
    /// pieces still measured, where one goes on and the time the declaration lets the slices take together leaves room.
    /// A slice whose
    /// run did not finish with every job passed, or whose file could not be read, ends the measurement, the comparisons
    /// as the slices before it left them. The engine started again finds each slice's run by its call, reads it again,
    /// and so asks for the same next slice: no run is asked for twice.
    pub(super) async fn run_measurement(
        &self,
        measuring: &Measuring<'_>,
        base: &Base,
        request: Request<'_>,
        stop: &Stop,
    ) -> Result<Option<String>, Failed> {
        let declared = measuring.declared;
        let tool = self.tool()?;
        let words = (tool.result.as_ref()).ok_or("the words of run_tests have no [result]")?;
        let said = (tool.measurement.as_ref()).ok_or("the words of run_tests have no [measurement]")?;
        let key = format!("ci.measure.{}.too_long", measuring.name);
        let limit = flow::agents::span(&declared.too_long).map_err(|why| format!("{key}: {why}"))?;
        let rule = measuring.rule();
        let deciding: Vec<String> = (rule.metrics.iter())
            .filter(|metric| metric.resolution.is_some())
            .map(|metric| metric.name.clone())
            .collect();
        let mut ran: Vec<SliceRan> = Vec::new();
        let mut read: Vec<comparing::Slice> = Vec::new();
        let mut used = Duration::ZERO;
        let mut judged = comparing::judge(&rule, &read, limit.as_secs_f64());
        stop.measure(Some(measuring.place));
        let stopped = loop {
            let Some(next) = &judged.next else {
                break if judged.time_ran_out {
                    Stopped::Time
                } else {
                    Stopped::Ended
                };
            };
            let asked = Slice {
                first: next.first,
                rounds: next.rounds,
                pieces: next.pieces.clone(),
            };
            let number = ran.len() as u32;
            // A cancelled measurement asks for no further slice; a run of this one that is under way or done already is
            // still read, and cancelled where it is under way.
            if stop.measure_dropped().is_some() {
                let call = self.call(request, &slice_asking(measuring, number));
                let Some((_, listed)) = self
                    .found_on(&declared.workflow, &call, &declared.runners, stop)
                    .await?
                else {
                    stop.measure(None);
                    return Ok(None);
                };
                if listed.iter().all(|run| run.cancelled()) {
                    break Stopped::Cancelled;
                }
            }
            let left = limit.saturating_sub(used);
            let of = Of {
                measuring,
                base,
                request,
                deciding: &deciding,
                limit,
            };
            let Some(slice) = self.run_slice(&of, &asked, number, left, stop).await? else {
                if stop.measure_dropped().is_some() && !stop.was_told() {
                    break Stopped::Cancelled;
                }
                stop.measure(None);
                return Ok(None);
            };
            // The slice's time is its jobs' from their start to their end, as GitHub keeps them, which a slice read again
            // after the engine started again gives the same.
            let seconds: u64 = slice.ran.jobs.iter().filter_map(|job| job.took).sum();
            used += Duration::from_secs(seconds);
            let how = how_ended(&slice.ran);
            let rows = judged_table(&slice.ran).map(|table| table.rows.clone());
            let unreadable = slice.ran.results.is_err();
            let allowed = slice.allowed;
            ran.push(slice);
            let Some(rows) = rows else {
                if stop.measure_dropped().is_some() {
                    break Stopped::Cancelled;
                }
                let end = SliceEnd {
                    number,
                    how,
                    unreadable,
                    allowed,
                };
                break Stopped::Slice(end);
            };
            read.push(comparing::Slice {
                rows,
                seconds: seconds as f64,
            });
            judged = comparing::judge(&rule, &read, limit.as_secs_f64());
        };
        let dropped = stop.measure_dropped();
        stop.measure(None);
        // A measurement that came to its own end is said so, whether or not a cancel reached it too late to matter.
        let dropped = dropped.filter(|_| matches!(stopped, Stopped::Cancelled));
        let ended = Ended {
            judged: &judged,
            dropped,
            stopped,
            rule: &rule,
            left: limit.saturating_sub(used),
            limit,
            gap: self.config.slow_poll,
        };
        Ok(Some(measured(
            words,
            said,
            measuring,
            request,
            &base.commit,
            &ran,
            &ended,
        )))
    }

    /// Runs one slice of the measurement, the `number`th from 0, and gives what its run came to with the turn it took;
    /// none where it was told to stop. Its workflow is run by its file on main, given the inputs its declaration gives,
    /// the commit, the commit the work's change began from, the call and the slice filled in, and those the request
    /// sets, and may take `limit`. On a machine of the project's own the run waits for its turn first, and holds it
    /// until its result is read, so that a measurement that waits takes the machine between two slices of another; a
    /// run the request asked for before, which GitHub lists, is on the machine already and takes no turn.
    async fn run_slice(
        &self,
        of: &Of<'_>,
        slice: &Slice,
        number: u32,
        limit: Duration,
        stop: &Stop,
    ) -> Result<Option<SliceRan>, Failed> {
        let (measuring, request) = (of.measuring, of.request);
        let declared = measuring.declared;
        let asking = slice_asking(measuring, number);
        let call = self.call(request, &asking);
        // The machine: where a run of the request is on one already, that one; otherwise the first of those it may be placed
        // on (declared, and not kept from by a fault) that no other measurement holds.
        let Some((found, asked)) = self
            .found_on(&declared.workflow, &call, &declared.runners, stop)
            .await?
        else {
            return Ok(None);
        };
        let fresh = asked.iter().all(|run| run.cancelled());
        let running = asked.iter().any(|run| !run.cancelled() && !run.completed);
        if fresh {
            let may = tokio::select! {
                may = stop.can_measure() => may,
                () = stop.until_dropped() => false,
            };
            if !may {
                return Ok(None);
            }
        }
        let (machine, measurement_why) = match found {
            Some(machine) => (machine, Why::Found),
            None => (
                self.config
                    .machines
                    .measurement_machine(&of.measuring.runners)
                    .to_string(),
                match of.measuring.runners.len() {
                    1 => Why::Only,
                    _ => Why::First,
                },
            ),
        };
        let asking = request.asking.name();
        let earlier_holds = stop.slice_holds(&asking, measuring.name, measuring.again);
        let ended = earlier_holds.clone().filter(|hold| hold.slice == Some(number));
        let selected = asked.iter().filter(|run| !run.cancelled()).min_by_key(|run| run.id);
        let saved = selected.filter(|run| run.completed).and_then(|run| {
            let recorded_result = |hold: &&MachineHold| {
                hold.machine == machine && matches!(hold.how, HoldEnd::Finished | HoldEnd::JobFailed)
            };
            ended
                .clone()
                .filter(recorded_result)
                .max_by_key(|hold| hold.visit)
                .or_else(|| {
                    // A legacy turn did not name its slice. Use its time only if the whole second of the
                    // run's creation is inside that turn; a run created at a boundary could be either slice.
                    let mut matching = earlier_holds.filter(recorded_result).filter(|hold| {
                        hold.slice.is_none()
                            && hold.began.is_some_and(|began| began.0 <= run.created)
                            && run.created.saturating_add(999) < hold.ended.0
                    });
                    let first = matching.next()?;
                    matching.next().is_none().then_some(first)
                })
        });
        let next_visit = ended
            .clone()
            .map(|hold| hold.visit)
            .chain(
                stop.slice_turns(&asking, measuring.name, measuring.again)
                    .filter(|turn| turn.slice == Some(number))
                    .map(|turn| turn.visit),
            )
            .max()
            // default: a slice with no visit kept has its first visit now, which is visit 0.
            .map_or(0, |visit| visit + 1);
        let waited: u64 = ended
            .filter(|hold| hold.began.is_none() && !hold.unseen)
            .map(|hold| hold.ended.0.saturating_sub(hold.asked.0))
            .sum();
        // What the wait for the run saw of the machine's runners: whether one was busy with a job that is none of the
        // run's, and how many checks were complete, which the turn's record keeps.
        let beside = Arc::new(RunnerWatch::default());
        let plan = Plan {
            workflow: &declared.workflow,
            results: &declared.artifact,
            // Made as the dispatch is asked for, after the turn on the machine, so that the time it holds is the dispatch's.
            inputs: Inputs::Measured(Measured {
                declared,
                commit: request.commit,
                base: &of.base.commit,
                gate: self.config.machines.takes_the_gate(&machine),
                slice,
                set: measuring.set,
            }),
            call,
            limit,
            runner: Some(&machine),
            why: measurement_why,
            placed: None,
            measures: true,
            beside: Some(beside.as_ref()),
            earlier: Some(asked),
            part: None,
            notes: None,
            lookup: None,
            beside_first: None,
            early: None,
            rerun: None,
            names_no_test: false,
            found_only: false,
            first_attempt_only: false,
        };
        // What each way out of this leaves of the turn asked for: the engine keeps it, as it ended ([`HoldRecord`]).
        let mut record = None;
        let turn = match machine == HOSTED || saved.is_some() {
            true => None,
            false => {
                let mut hold = (self.config.machines).hold_slice(
                    stop,
                    HoldOf {
                        machine: &machine,
                        work: request.work,
                        asking: asking.clone(),
                        measure: measuring.name,
                        again: measuring.again,
                        slice: number,
                        visit: next_visit,
                        cores: declared.cores,
                        too_long: limit,
                    },
                    fresh,
                )?;
                hold.watch(beside.clone());
                let turn = match !fresh {
                    // Its run is on the machine already, so the engine's turns do not know of it and it takes none. Where
                    // the engine kept the turn it took before it stopped, that is this slice's turn, with the times it
                    // asked for it and took it; where it kept none, what was on the machine before it asked is not
                    // known.
                    true => {
                        match stop.turn_lost(
                            &request.asking.name(),
                            measuring.name,
                            measuring.again,
                            number,
                            &machine,
                        ) {
                            Some(lost) => hold.restore(lost),
                            None => hold.unseen(),
                        }
                        running.then(|| self.config.machines.measure_found(&machine, hold.held()))
                    }
                    false => match tokio::select! {
                        turn = (self.config.machines).turn_held(&mut hold, self.config.fast_poll) => turn?,
                        () = stop.until_dropped() => None,
                    } {
                        Some(turn) => Some(turn),
                        None => {
                            // default: where the clock cannot be read the end is not known, and no turn is kept for it.
                            let _ = hold.end(HoldEnd::Stopped);
                            return Ok(None);
                        }
                    },
                };
                record = Some(hold);
                turn
            }
        };
        // The engine says while the turn is held, and that it no longer is where this ends, however it ends.
        let held = turn.map(|turn| {
            stop.machine(&machine, OfMachine::Holds(Some(measuring.name.to_string())));
            Holding {
                stop,
                machine: machine.clone(),
                _turn: turn,
            }
        });
        let reader = Metrics {
            declared,
            slice,
            deciding: of.deciding,
        };
        let Some(ran) = self.execute(&plan, request.commit, stop, &reader).await? else {
            if let Some(record) = record.as_mut() {
                // default: where the clock cannot be read the end is not known, and no turn is kept for it.
                let _ = record.end(HoldEnd::Stopped);
            }
            return Ok(None);
        };
        let hold = match record.as_mut() {
            Some(record) => Some(record.end(how_ended(&ran).hold_end())?),
            None => saved.cloned(),
        };
        // default: where no record of this slice's turn was kept, no visit of it was ended by a pause, so none of its
        // wait is a paused wait.
        let previous_wait_ms = waited + record.as_ref().map_or(0, |record| record.paused_wait_ms);
        drop(held);
        stop.timed(measure_reading(&ran, of, number));
        Ok(Some(SliceRan {
            asked: slice.clone(),
            ran,
            hold,
            previous_wait_ms,
            allowed: limit,
        }))
    }

    /// Why the check before a merge cannot run the project's full workflows, in the words of the check's file, or those
    /// workflows.
    pub(super) fn full_role<'a>(&'a self, ci: Option<&'a Ci>) -> Result<Result<&'a CiFull, Unrunnable>, String> {
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let Some(ci) = ci else {
            return Ok(Err(Unrunnable::Why(check.no_full.clone())));
        };
        Ok(self
            .runner_missing(&ci.full.runners)?
            // default: map_or turns a missing runner into a hold and no missing runner into the full workflows.
            .map_or(Ok(&ci.full), |why| Err(Unrunnable::NoRunner(why))))
    }

    /// Looks up the fast runs of this call without placing or starting one. None if told to stop. The call is named
    /// here, with the selection `named` makes, and the dispatch uses this very call.
    pub(super) async fn fast_runs(
        &self,
        fast: &CiFast,
        request: Request<'_>,
        named: &Named,
        stop: &Stop,
    ) -> Result<Option<FastRuns>, Failed> {
        let ordinary = self.fast_call(request, &fast.workflow, &Selection::new(named));
        let key = EarlyRun {
            workflow: fast.workflow.clone(),
            call: ordinary.clone(),
        };
        let saved = self.saved_check_call(
            &key,
            (request.runs.source(false), request.again),
            &fast.runners,
            (request.commit, &fast.call_input),
            stop,
            |call, runner| {
                let budget = self.budget(request.given, request.asking)?;
                fast_inputs(fast, request, named, call, runner, budget, stop)
            },
        );
        let mut call = saved
            .or_else(|| {
                self.adopt_prefix(&fast.workflow, &fast.runners, request, &ordinary, stop, |runner| {
                    let budget = self.budget(request.given, request.asking)?;
                    fast_inputs(fast, request, named, &ordinary, runner, budget, stop)
                })
            })
            // default: without a matching early request the ordinary fast call is used.
            .unwrap_or_else(|| ordinary.clone());
        let asking = EarlyRun {
            workflow: fast.workflow.clone(),
            call: call.clone(),
        };
        if call != ordinary && !self.prefix_sent(&asking, stop).await {
            call = ordinary;
        }
        self.earlier_runs(&fast.workflow, call, stop).await
    }

    pub(super) async fn fallback_cancelled(
        &self,
        request: Request<'_>,
        workflows: &[String],
        stop: &Stop,
    ) -> Result<bool, Failed> {
        let full = &request.given.ci.as_ref().expect("whole workflows").full;
        for workflow in workflows {
            let call = self.full_call(full, request, workflow, stop);
            let runs = self.earlier_runs(workflow, call, stop).await?;
            if !runs.is_some_and(|runs| runs.all_cancelled(workflow, stop)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    async fn earlier_runs(&self, workflow: &str, call: String, stop: &Stop) -> Result<Option<FastRuns>, Failed> {
        let found = self
            .runs_for(workflow, &call, Duration::ZERO, Seeking::Earlier, stop)
            .await?;
        Ok(found.map(|(listed, _, _)| FastRuns { call, listed }))
    }

    fn fast_lines(
        &self,
        words: &ResultWords,
        request: Request<'_>,
        named: &Named,
        stop: &Stop,
        reports: &Reports<'_>,
        read: Option<&Reading>,
    ) -> Vec<String> {
        let on_main = OnMain {
            main: &self.project.main,
            red: stop.red_tests(),
            checks: stop.red_checks(),
        };
        let limit = request.given.ci.as_ref().and_then(Ci::test_limit_millis);
        let mut lines = said_lines(
            words,
            &Role::Fast,
            request.commit,
            reports,
            named,
            Some(&on_main),
            limit,
        );
        // Where the request took longer than the project's own history says, the result says so, after what it opens with.
        if let Some(read) = read {
            let asked = driver::requests::AskedFor {
                tests: named.tests.clone(),
                checks: named.checks.iter().cloned().collect(),
            };
            if let Some(this) = driver::requests::Request::of(request.work, read, Some(asked))
                && let Some(slow) = slow_said(words, stop, &this, &named.tests, reports)
            {
                lines.insert(1, slow);
            }
        }
        lines
    }

    /// Runs the fast workflow on the commit, pushed already, and says what became of it; none where it was told to
    /// stop. The workflow is run by its file on main, so that no work chooses what runs on the project's machines, and
    /// GitHub always has that file and that branch.
    pub(super) async fn run_role(
        &self,
        fast: &CiFast,
        request: Request<'_>,
        named: &Named,
        base: Option<Base>,
        runs: FastRuns,
        stop: &Stop,
    ) -> Result<Option<String>, Failed> {
        let Some(ran) = self
            .execute_fast_on(fast, request, named, None, None, base, runs, stop)
            .await?
        else {
            return Ok(None);
        };
        let words = &self
            .tool()?
            .result
            .as_ref()
            .ok_or("the words of run_tests have no [result]")?;
        let read = ran.first().map(|first| {
            reading(
                first,
                Source::Fast,
                &fast.workflow,
                request,
                &Self::fast_checks(request.given),
                None,
            )
        });
        let mut lines = self.fast_lines(words, request, named, stop, &Reports::of(&ran), read.as_ref());
        for name in &named.log {
            let asked = tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                asked = self.asked_log(words, &ran, name) => asked?,
            };
            lines.push(asked);
        }
        // A job that failed with nothing to say why may have failed on what the workflow of main passes the commit's
        // scripts, which main may have changed since the branch took it in: git is asked only then.
        let unsaid = (ran.iter()).any(|one| unexplained(&one.jobs, &one.results).next().is_some());
        if unsaid && self.workflow_changed_since(request.commit, &fast.workflow).await {
            lines.push(fill(&words.workflow_changed, &[("main", &self.project.main)]));
        }
        Ok(Some(lines.join("\n\n")))
    }

    /// The jobs of the full workflows that did not pass may be let through with no failed test of their own, as the
    /// project's own declaration and workflows say them, the files of them as main holds them at `main`, the head the
    /// commit checked holds: each check the fast workflow runs by name, which the run again runs and so finds red
    /// again; and each job of a full workflow that needs every other job of it, which only sums them up
    /// ([`super::workflow::summing`]). A workflow whose file cannot be read lets none through for summing up. The
    /// workflows whose jobs `read` already holds, in the order the project declares them, are not read again.
    pub(super) async fn accounted(&self, given: &Given, main: &str, read: &[Option<Vec<String>>]) -> Vec<String> {
        let ci = given.ci.as_ref();
        // default: no declaration means no check is accounted for.
        let mut accounted = ci.map_or_else(Vec::new, |ci| ci.fast.checks.clone());
        // default: no declaration means no workflow is looked at.
        let workflows = ci.map_or(&[][..], |ci| &ci.full.workflows[..]);
        for (at, workflow) in workflows.iter().enumerate() {
            match read.get(at).and_then(Option::as_ref) {
                Some(summing) => accounted.extend(summing.iter().cloned()),
                None => accounted.extend(self.summing_of(workflow, main).await),
            }
        }
        accounted
    }

    /// What a request asks of the job `name` of its run: the job's line, its steps with how long each took, and what
    /// each step printed, passed or not; or that no job of the name ran.
    async fn asked_log(&self, words: &ResultWords, ran: &[Ran], name: &str) -> Result<String, Failed> {
        let jobs: Vec<&Check> = (ran.iter().flat_map(|one| &one.jobs))
            .filter(|job| job.is_job(name))
            .collect();
        if jobs.is_empty() {
            return Ok(fill(&words.no_job, &[("job", name)]));
        }
        let pushed = (self.tool()?.pushed.as_ref()).ok_or("the words of run_tests have no [pushed]")?;
        let mut lines = Vec::new();
        for job in jobs {
            lines.push(job_line(words, job));
            lines.extend(steps_said(words, job));
            if pushed::ran(&job.outcome) {
                let printed = self.printed_by(job).await?;
                lines.extend(pushed::printed_said(pushed, words, &printed, None));
            }
        }
        Ok(lines.join("\n"))
    }

    /// Whether main has changed the workflow's file since the newest commit of main `commit` holds, main as GitHub has
    /// it now, whose workflow is the one that runs: it is fetched first, as the local main may be behind it or hold
    /// commits not pushed. One start of git more than reading the kept main, only for a job that failed with nothing to
    /// say why, where the kept main may be as old as the last merge. No where git cannot say, the line said on a yes
    /// being advice.
    async fn workflow_changed_since(&self, commit: &str, workflow: &str) -> bool {
        // default: no advice is given where GitHub's main could not be fetched.
        let Ok(main) = crate::Host::main(self).await else {
            return false;
        };
        let range = format!("{commit}..{main}");
        let file = format!(".github/workflows/{workflow}");
        let args = ["log", "-1", "--format=%H", "--end-of-options", &range, "--", &file];
        match git::said(Git::Read, &self.project.repo, &args).await {
            Ok(said) => said.ok && !said.out.trim().is_empty(),
            // default: no advice is given where git could not be asked.
            Err(_) => false,
        }
    }

    /// The jobs of the full workflow that only sum up the others, as the file of the workflow at `main` says
    /// ([`super::workflow::summing`]); none where the file cannot be read, so that no job is let through as one.
    async fn summing_of(&self, workflow: &str, main: &str) -> Vec<String> {
        let file = format!("{main}:.github/workflows/{workflow}");
        match git::said(Git::Read, &self.project.repo, &["show", &file]).await {
            Ok(said) if said.ok => super::workflow::summing(&said.out),
            // default: a workflow file that cannot be read lets no job through as a summing-up job, so the commit stays
            // judged by its red jobs.
            _ => Vec::new(),
        }
    }

    /// The commit of main the commit stands on: the newest commit of main it contains, when it was made and the work
    /// named by the `Work: W<n>` line of its message, as git in the project's clone says, main being as it was last
    /// fetched. Why not, with what git said, where git says no commit of main is in it, or cannot be asked.
    ///
    /// It starts git twice for a request, a median of 24.7 ms together (`research/fast-step-bases-measured.md`): the
    /// second read needs the commit the first names, so one start cannot give both, and no read of the engine's records
    /// names the newest commit of main a work's commit contains, which a commit made outside the flow also has.
    pub(super) async fn base_read(&self, commit: &str) -> Result<Base, String> {
        let main = super::kept_main(&self.tuned().remote, &self.project.main);
        let repo = &self.project.repo;
        let base = git::git(Git::Read, repo, &["merge-base", commit, &main]).await?;
        self.base_at(base).await
    }

    /// A batch already knows its exact base. Only Git has its time and work line.
    pub(super) async fn base_at(&self, base: String) -> Result<Base, String> {
        let shown = git::git(
            Git::Read,
            &self.project.repo,
            &["show", "-s", "--format=%ct%n%B", &base],
        )
        .await?;
        let (time, message) = (shown.split_once('\n')).ok_or_else(|| format!("git show of {base} gave no time"))?;
        let time: u64 = (time.trim().parse()).map_err(|_| format!("git show of {base} gave no time: {time}"))?;
        Ok(Base {
            commit: base,
            time: time * 1000,
            work: work_line(message),
        })
    }

    /// [`GitHub::base_read`] where a commit that stands on no known commit of main is no fault: the run of the commit is
    /// then not judged by the commit it stood on.
    pub(super) async fn base_of(&self, commit: &str) -> Option<Base> {
        // default: a commit that has no merge base with main, or a clone git cannot be asked in, stands on no known
        // commit of main, and its run is not judged by the commit it stood on.
        self.base_read(commit).await.ok()
    }

    /// The checks the project's fast workflow runs by name, as its declaration says; none where it declares no workflows.
    pub(super) fn fast_checks(given: &Given) -> Vec<String> {
        // default: no declaration means the fast workflow runs no check by name.
        given.ci.as_ref().map_or_else(Vec::new, |ci| ci.fast.checks.clone())
    }

    /// The readings of main's head `head` made by this process, shared by the checks of the works that wait on it at once:
    /// the entry of the head, made where there is none, and the oldest dropped where there are too many.
    fn flight(&self, head: &str) -> Arc<tokio::sync::Mutex<Seen>> {
        // default: `unwrap_or_else(PoisonError::into_inner)` takes the lock of a mutex a panicking thread poisoned, whose
        // data are readings that stay true whatever panicked, as each is one insertion.
        let mut flights = self.flights.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, flight)) = flights.iter().find(|(kept, _)| kept == head) {
            return flight.clone();
        }
        if flights.len() >= FLIGHTS {
            flights.remove(0);
        }
        let flight = Arc::new(tokio::sync::Mutex::new(Seen::default()));
        flights.push((head.to_string(), flight.clone()));
        flight
    }

    /// The value the run of the workflow asked for by the request holds in its name: a name-based UUID (version 5) of
    /// the work, what the request asks ([`Asking::call_name`]: a call, or a run of the check whatever its round), the
    /// workflow and the commit, in the namespace of this installation, so that the request given again, a round of the
    /// check tried again included, works out the same, and no other request, of this installation or another, has it.
    /// The run again of the same workflow on the same commit is named by how many came before it, and the runs are named
    /// by what they are for ([`Runs`]): the run of the checks the project runs first apart from the fast workflow's
    /// other runs on the commit, a step of a lot's search apart from the whole check of the same commit, and a full
    /// workflow run on main's head apart from the others. The manifest's input name and digest identify the view judged.
    pub(super) fn call(&self, request: Request<'_>, workflow: &str) -> String {
        self.call_for(request, workflow, None)
    }

    /// A fast request of a check includes the selection it asks the workflow to run.
    pub(super) fn fast_call(&self, request: Request<'_>, workflow: &str, selection: &Selection) -> String {
        let selected = matches!(request.asking, Asking::Round(..)).then_some(selection);
        self.call_for(request, workflow, selected)
    }

    fn call_for(&self, request: Request<'_>, workflow: &str, selection: Option<&Selection>) -> String {
        let Request { work, asking, runs, .. } = request.full_workflow(workflow);
        let mut name = format!(
            "work/{}/{}/workflow/{workflow}/commit/{}",
            work.0,
            asking.call_name(),
            request.commit
        );
        // The first run of the tests on the commit is named as it was before a run could be asked for again.
        if request.again > 0 {
            name.push_str(&format!("/again/{}", request.again));
        }
        match runs {
            Runs::Own => {}
            Runs::First => name.push_str("/first"),
            Runs::Search => name.push_str("/search"),
            Runs::Main => name.push_str("/main"),
            Runs::Precheck => name.push_str("/precheck"),
        }
        if let Some(lot) = request.lot_input {
            name.push_str(&format!("/lot/{}/{}/{}", lot.name.len(), lot.name, lot.sha256));
        }
        if let Some(selection) = selection {
            let tests = &selection.tests;
            name.push_str(&format!("/tests/{}/{tests}/checks/", tests.len()));
            if let Some(checks) = &selection.checks {
                name.push_str(checks);
            }
        }
        let call = Uuid::new_v5(&self.config.installation, name.as_bytes());
        call.simple().to_string()
    }

    fn prefix_call(
        &self,
        lot: &work::PrefixCompletion,
        ordinary: &str,
        inputs: &[(String, String)],
    ) -> Result<String, Failed> {
        let input = serde_json::to_vec(&(lot, ordinary, inputs)).map_err(|why| why.to_string())?;
        let mut name = b"prefix-completion/v1/".to_vec();
        name.extend(input);
        Ok(Uuid::new_v5(&self.config.installation, &name).simple().to_string())
    }

    #[cfg(test)]
    pub(crate) fn test_saved_formal_call(&self, setting: &str, stop: &Stop) -> Option<String> {
        let asking = EarlyRun {
            workflow: "ci.yml".into(),
            call: "formal".into(),
        };
        self.saved_check_call(
            &asking,
            (Source::Full, 0),
            &["github".into()],
            ("candidate", "call"),
            stop,
            |call, _| Ok(test_recovery_inputs(call, setting)),
        )
    }

    fn saved_check_call(
        &self,
        asking: &EarlyRun,
        identity: (Source, u32),
        runners: &[String],
        (candidate, correlation): (&str, &str),
        stop: &Stop,
        inputs: impl Fn(&str, &str) -> Result<Vec<(String, String)>, Failed>,
    ) -> Option<String> {
        let source = stop.check_source()?;
        let (role, again) = identity;
        if let Some((run, _, kept)) = stop.formal_check()
            && matches!(role, Source::First | Source::Full)
        {
            let mut matched = None;
            for runner in runners {
                // default: this runner cannot establish a matching request if its inputs cannot be rebuilt.
                let Ok(effective) = inputs(&asking.call, runner) else {
                    continue;
                };
                // default: an unencodable input map cannot establish a matching request.
                let Ok(digest) = DispatchInputs::new(&effective).comparison_digest(correlation) else {
                    continue;
                };
                let key = work::check_recovery::RequestKey {
                    candidate: candidate.into(),
                    repository: self.api.repository().to_ascii_lowercase(),
                    workflow: asking.workflow.clone(),
                    runner: runner.clone(),
                    reference: self.project.main.clone(),
                    source: source.into(),
                    first: role == Source::First,
                    again,
                    inputs: digest,
                };
                for owner in std::iter::once(run).chain(stop.recovery_predecessor()) {
                    for key in [
                        key.clone(),
                        work::check_recovery::RequestKey {
                            inputs: String::new(),
                            ..key.clone()
                        },
                    ] {
                        for confirmed in [false, true] {
                            let mut before = None;
                            let limit = if confirmed && !key.inputs.is_empty() { 1 } else { 32 };
                            'page: loop {
                                if stop.was_told() {
                                    return None;
                                }
                                #[cfg(test)]
                                if key.inputs.is_empty() {
                                    stop.note_legacy_lookup_page(crate::held::LegacyLookupPage {
                                        owner,
                                        confirmed,
                                        before,
                                        limit,
                                    });
                                }
                                let mut page = kept
                                    .check_recovery
                                    .matching(owner, &key, confirmed, before, limit)
                                    .peekable();
                                if page.peek().is_none() {
                                    break;
                                }
                                for place in page {
                                    before = Some(place.at);
                                    if stop.was_told() {
                                        return None;
                                    }
                                    let Some(entry) = kept.check_ci.get(&(place.run, place.at)) else {
                                        continue;
                                    };
                                    let work::CheckCiOperation::Dispatch {
                                        call,
                                        evidence: Some(evidence),
                                        ..
                                    } = &entry.operation
                                    else {
                                        continue;
                                    };
                                    let saved = EarlyRun {
                                        workflow: asking.workflow.clone(),
                                        call: call.clone(),
                                    };
                                    if stop.dispatch_retired(&saved)
                                        || place.run == run
                                            && evidence
                                                .request
                                                .as_ref()
                                                .is_none_or(|request| request.call != asking.call)
                                    {
                                        continue;
                                    }
                                    // default: a request whose inputs cannot be rebuilt cannot prove a match.
                                    let Ok(effective) = inputs(call, runner) else { continue };
                                    if matches!(DispatchInputs::new(&effective).digest(), Ok(wire) if wire == evidence.input_digest)
                                    {
                                        let rank = (!confirmed, place.run == run, place.at);
                                        if matched.is_none_or(|(best, _, _): (_, decide::RunId, work::CheckCiPlace)| {
                                            rank > best
                                        }) {
                                            matched = Some((rank, owner, place));
                                        }
                                        break 'page;
                                    }
                                }
                                if limit == 1 {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            if let Some((_, owner, place)) = matched {
                stop.restore_check_dispatch(owner, place, kept);
                if let Some(entry) = kept.check_ci.get(&(place.run, place.at))
                    && let work::CheckCiOperation::Dispatch { call, .. } = &entry.operation
                {
                    return Some(call.clone());
                }
            }
        }
        stop.restore_flat_workflow(&asking.workflow);
        let mut found = None;
        for (call, runner, evidence, adopted) in stop.check_dispatches(&asking.workflow) {
            let Some(request) = evidence.request else { continue };
            if request.role != role
                || request.again != again
                || request.source != source
                || (!adopted && request.call != asking.call)
                || !runners.contains(&runner)
                || evidence.reference != self.project.main
                || !evidence.repository.eq_ignore_ascii_case(self.api.repository())
            {
                continue;
            }
            // default: a request whose inputs cannot be rebuilt cannot prove a match.
            let Ok(effective) = inputs(&call, &runner) else {
                continue;
            };
            // default: a map that cannot be encoded cannot prove a match.
            if DispatchInputs::new(&effective).digest().ok().as_ref() != Some(&evidence.input_digest) {
                continue;
            }
            if !adopted {
                return Some(call);
            }
            found = Some(call);
        }
        found
    }

    /// Names a fresh check dispatch once its runner is chosen. Existing bindings already have a wire call.
    fn prepare_check_call(
        &self,
        asking: &EarlyRun,
        identity: (Source, u32),
        call_input: &str,
        inputs: &mut [(String, String)],
        stop: &Stop,
    ) -> Result<Option<String>, Failed> {
        let Some(source) = stop.check_source() else {
            return Ok(None);
        };
        if stop.is_prefix_call(asking)
            || !stop.dispatch_retired(asking)
                && (stop.dispatch_request(asking).is_some()
                    || stop.awaits_listing(asking)
                    || stop.dispatch_run(asking).is_some()
                    || stop.dispatch_commit(asking).is_some())
            || identity.0 == Source::Search
            || inputs.is_empty()
        {
            return Ok(None);
        }
        let (role, again) = identity;
        let inputs_without_call = DispatchInputs::new(inputs).comparison_digest(call_input)?;
        let key = serde_json::to_vec(&(
            "check-dispatch/v1",
            &asking.call,
            source,
            self.api.repository(),
            &self.project.main,
            DispatchInputs::new(inputs).digest()?,
        ))
        .map_err(|_| Failed::refused("Could not encode the workflow dispatch identity."))?;
        let mut call = Uuid::new_v5(&self.config.installation, &key).simple().to_string();
        let mut wire = EarlyRun {
            workflow: asking.workflow.clone(),
            call: call.clone(),
        };
        // A retired dispatch keeps its call for discovery and cleanup. Its successor needs a different one.
        while stop.dispatch_retired(&wire) {
            call = Uuid::new_v5(
                &self.config.installation,
                format!("retired-check-dispatch/v1/{call}").as_bytes(),
            )
            .simple()
            .to_string();
            wire.call = call.clone();
        }
        for (_, value) in inputs.iter_mut().filter(|(name, _)| name == call_input) {
            *value = call.clone();
        }
        stop.prepare_dispatch(
            wire,
            work::CheckCiRequest {
                source: source.into(),
                call: asking.call.clone(),
                role,
                again,
                inputs_without_call: Some(inputs_without_call),
            },
        );
        Ok(Some(call))
    }

    fn adopt_prefix(
        &self,
        workflow: &str,
        runners: &[String],
        request: Request<'_>,
        ordinary: &str,
        stop: &Stop,
        inputs: impl Fn(&str) -> Result<Vec<(String, String)>, Failed>,
    ) -> Option<String> {
        let search = request.reads?;
        if request.again != 0
            || !matches!(request.runs, Runs::Own | Runs::First)
            || matches!(request.runs, Runs::Own) && search.workflows.iter().any(|name| name == workflow)
        {
            return None;
        }
        let prefixes = stop.prefixes()?;
        let matches = stop.prefix_calls().into_iter().filter(|(asking, dispatch)| {
            asking.workflow == workflow
                && !dispatch.retired
                && dispatch.commit.as_deref() == Some(request.commit)
                && prefixes.is_current(&dispatch.lot)
                && dispatch
                    .runner
                    .as_ref()
                    .filter(|runner| runners.contains(runner))
                    // default: inputs that cannot be rebuilt cannot prove a match.
                    .and_then(|runner| inputs(runner).ok())
                    // default: a call that cannot be reconstructed cannot prove a match.
                    .and_then(|inputs| self.prefix_call(&dispatch.lot, ordinary, &inputs).ok())
                    .as_deref()
                    == Some(&asking.call)
        });
        let mut matches = matches;
        let (asking, _) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        // Definite refusal clears the commit. An uncertain acknowledgement leaves it for normal discovery.
        (stop.dispatch_commit(&asking).is_some() || stop.prefix_reply(&asking).is_some()).then_some(asking.call)
    }

    async fn prefix_sent(&self, asking: &EarlyRun, stop: &Stop) -> bool {
        if let Some(mut reply) = stop.prefix_reply(asking) {
            tokio::select! {
                biased;
                () = stop.told() => return false,
                // default: the sender closes after recording the outcome.
                _ = reply.changed() => {}
            }
        }
        !stop.is_prefix_call(asking) || stop.dispatch_commit(asking).is_some()
    }

    fn full_call(&self, full: &CiFull, request: Request<'_>, workflow: &str, stop: &Stop) -> String {
        let ordinary = self.call(request, workflow);
        let dispatch = request.full_workflow(workflow);
        let own = EarlyRun {
            workflow: workflow.into(),
            call: ordinary.clone(),
        };
        if !stop.dispatch_retired(&own) && stop.dispatch_commit(&own).as_deref() == Some(request.commit) {
            return ordinary;
        }
        if let Some(call) = self.saved_check_call(
            &own,
            (dispatch.runs.source(true), request.again),
            &full.runners,
            (request.commit, &full.call_input),
            stop,
            |call, runner| {
                full_inputs(
                    full,
                    &FullRun {
                        workflow,
                        commit: request.commit,
                        call,
                        runner,
                        work: dispatch.work,
                        lot_input: request.lot_input,
                        kind: dispatch.runs.kind(),
                    },
                    stop,
                )
            },
        ) {
            return call;
        }
        self.adopt_prefix(workflow, &full.runners, request, &ordinary, stop, |runner| {
            let asked = FullRun {
                workflow,
                commit: request.commit,
                call: &ordinary,
                runner,
                work: request.work,
                lot_input: request.lot_input,
                kind: request.runs.kind(),
            };
            full_inputs(full, &asked, stop)
        })
        // default: the ordinary call is used if no speculative request matches.
        .unwrap_or(ordinary)
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_prefix(
        &self,
        workflow: &str,
        request: Request<'_>,
        runner: &str,
        ordinary: &str,
        mut inputs: Vec<(String, String)>,
        lot: &work::PrefixCompletion,
        stop: &Stop,
    ) -> Result<(), Failed> {
        let call = self.prefix_call(lot, ordinary, &inputs)?;
        // Both input builders place the call second, after the commit.
        inputs[1].1.clone_from(&call);
        let (_sent, pending) = tokio::sync::watch::channel(false);
        let asking = EarlyRun {
            workflow: workflow.to_owned(),
            call: call.clone(),
        };
        stop.note_prefix_dispatch(
            asking,
            PrefixDispatch {
                lot: lot.clone(),
                commit: Some(request.commit.to_owned()),
                runner: Some(runner.to_owned()),
                pending: Some(pending),
                adopted: false,
                retired: false,
            },
        );
        if let Some(reply) = self
            .dispatch_check(workflow, &call, request.commit, runner, &inputs, Some(lot), stop)
            .await?
        {
            reply?;
        }
        Ok(())
    }

    pub(super) async fn start_prefix_checks(
        &self,
        full: &CiFull,
        request: Request<'_>,
        lot: &work::PrefixCompletion,
        notes: &mut Vec<String>,
        stop: &Stop,
    ) -> Result<(), Failed> {
        let Some(prefixes) = stop.prefixes() else {
            return Ok(());
        };
        let place = |runners| async move {
            tokio::select! {
                biased;
                () = prefixes.done() => Ok(None),
                placed = self.place_anew(runners, Vec::new(), None, stop) => placed,
            }
        };
        let first = async {
            if full.first_checks.is_empty() {
                return Ok(());
            }
            let named = Named {
                checks: full.first_checks.clone(),
                ..Named::default()
            };
            let fast = match self.fast_role(request.given.ci.as_ref(), &named)? {
                Ok(fast) => fast,
                Err(refused) => return Err(Failed::refused(refused.why().to_string())),
            };
            let Some(Pick { placed, .. }) = place(&fast.runners).await? else {
                return Ok(());
            };
            let request = Request {
                runs: Runs::First,
                ..request
            };
            let call = self.fast_call(request, &fast.workflow, &Selection::new(&named));
            let budget = self.budget(request.given, request.asking)?;
            let inputs = fast_inputs(fast, request, &named, &call, placed.machine(), budget, stop)?;
            self.send_prefix(&fast.workflow, request, placed.machine(), &call, inputs, lot, stop)
                .await
        };
        let remaining = async {
            let searched = prefixes.workflows();
            let missing: Vec<_> = full
                .workflows
                .iter()
                .filter(|workflow| !searched.contains(workflow))
                .collect();
            let mut notes = Vec::new();
            if missing.is_empty() {
                return Ok(notes);
            }
            let Some(Pick { placed, .. }) = place(&full.runners).await? else {
                return Ok::<_, Failed>(notes);
            };
            for workflow in missing {
                if prefixes.closed() || stop.was_told() {
                    break;
                }
                let call = self.call(request, workflow);
                let asked = FullRun {
                    workflow,
                    commit: request.commit,
                    call: &call,
                    runner: placed.machine(),
                    work: request.work,
                    lot_input: request.lot_input,
                    kind: request.runs.kind(),
                };
                let result = match full_inputs(full, &asked, stop) {
                    Ok(inputs) => {
                        self.send_prefix(workflow, request, placed.machine(), &call, inputs, lot, stop)
                            .await
                    }
                    Err(why) => Err(why),
                };
                if let Err(why) = result {
                    notes.push(format!("{workflow}: {}", why.why));
                }
            }
            Ok(notes)
        };
        let (first, remaining) = tokio::join!(first, remaining);
        if let Err(why) = first {
            notes.push(why.why);
        }
        notes.extend(remaining?);
        Ok(())
    }

    /// Runs the fast workflow, once, and gives what it came to; none where it was told to stop. A run that judges the time
    /// of tests ([`Judging`]) keeps each that took longer than its limit as such. The run of the checks the project runs
    /// first goes on beside the full workflows ([`FirstRun`]), and is kept as such ([`Source::First`]).
    async fn execute_fast(
        &self,
        fast: &CiFast,
        request: Request<'_>,
        named: &Named,
        judging: Option<&Judging<'_>>,
        first: Option<FirstRun<'_>>,
        stop: &Stop,
    ) -> Result<Option<Vec<Ran>>, Failed> {
        // The commit of main it stands on is read before the run is asked, so that no program is started while
        // the run is waited on: a test that stops the clock once the run is asked relies on that.
        let base = self.base_of(request.commit).await;
        let (runs, first) = match first {
            Some(FirstRun { part, runs, notes }) => (runs, Some((part, notes))),
            None => {
                let Some(runs) = self.fast_runs(fast, request, named, stop).await? else {
                    return Ok(None);
                };
                (runs, None)
            }
        };
        self.execute_fast_on(fast, request, named, judging, first, base, runs, stop)
            .await
    }

    /// [`GitHub::execute_fast`] where the commit of main the request's commit stands on is read already, as one request
    /// of `run_tests` reads it once for the fast run and each measurement it asks for.
    #[allow(clippy::too_many_arguments)]
    async fn execute_fast_on(
        &self,
        fast: &CiFast,
        request: Request<'_>,
        named: &Named,
        judging: Option<&Judging<'_>>,
        first: Option<(usize, Notes<'_>)>,
        base: Option<Base>,
        runs: FastRuns,
        stop: &Stop,
    ) -> Result<Option<Vec<Ran>>, Failed> {
        let commit = request.commit;
        let mut ran = Vec::new();
        let FastRuns { mut call, listed } = runs;
        let (part, notes) = first.unzip();
        let lookup_failed = notes.map(|notes| notes.lookup_failed);
        let asking = EarlyRun {
            workflow: fast.workflow.clone(),
            call: call.clone(),
        };
        stop.claim_dispatch(&asking).await?;
        let (placed, mut earlier) =
            if let Some(dispatch) = stop.unlisted_dispatch(&asking).filter(|_| stop.records_check_ci()) {
                let Some((runner, run)) = self
                    .resume_dispatch_for_placement(
                        &asking,
                        commit,
                        &fast.runners,
                        Some(listed),
                        (dispatch, lookup_failed.zip(part)),
                        stop,
                    )
                    .await
                    .inspect_err(|_| note_dispatch_lookup_failure(lookup_failed))?
                else {
                    return Ok(None);
                };
                (
                    runner.map(|machine| self.config.machines.place_found(&machine)),
                    Some(vec![run]),
                )
            } else if stop.records_check_ci()
                && let Some(run) = listed.iter().filter(|run| !run.cancelled()).min_by_key(|run| run.id)
            {
                let runner = Self::dispatched_runner(&asking, &fast.runners, run, stop);
                (
                    runner.map(|machine| self.config.machines.place_found(&machine)),
                    Some(listed),
                )
            } else {
                let Some(Pick { placed, earlier }) = self
                    .place_listed(&fast.runners, listed, part, lookup_failed, stop)
                    .await?
                else {
                    return Ok(None);
                };
                (Some(placed), earlier.into_iter().next().flatten())
            };
        let budget = self.budget(request.given, request.asking)?;
        let mut inputs = placed
            .as_ref()
            .map(|placed| fast_inputs(fast, request, named, &call, placed.machine(), budget, stop))
            .transpose()?
            // default: a saved run with unknown placement is read without new dispatch inputs.
            .unwrap_or_default();
        if let Some(wire) = self.prepare_check_call(
            &asking,
            (request.runs.source(false), request.again),
            &fast.call_input,
            &mut inputs,
            stop,
        )? {
            call = wire;
            earlier = Some(Vec::new());
        }
        let limit = flow::agents::span(&fast.too_long).map_err(|why| format!("ci.fast.too_long: {why}"))?;
        let plan = Plan {
            workflow: &fast.workflow,
            results: &fast.results,
            inputs: Inputs::Fixed(inputs),
            call,
            limit,
            runner: placed.as_ref().map(Placed::machine),
            // default: a confirmed run without an identified runner has no placement to report.
            why: placed.as_ref().map_or(Why::Found, Placed::why),
            placed: placed.as_ref(),
            measures: false,
            beside: None,
            earlier,
            part,
            notes,
            lookup: lookup_failed.zip(part),
            beside_first: None,
            early: None,
            rerun: None,
            names_no_test: named.tests.is_empty(),
            found_only: false,
            first_attempt_only: false,
        };
        let source = request.runs.source(false);
        match self.execute(&plan, commit, stop, &Junit).await? {
            Some(one) => {
                let mut read = reading(
                    &one,
                    source,
                    &fast.workflow,
                    request,
                    &Self::fast_checks(request.given),
                    judging,
                );
                read.base = base;
                stop.timed(read);
                // default: a run whose results could not be read has no tests to count as short of time; the
                // failure to read them is told in the result the agent gets.
                if let (Some(budget), Ok(run)) = (budget, &one.results) {
                    stop.short_of_time(request.asking, budget, short_record(&named.tests, run));
                }
                ran.push(one);
            }
            None if !stop.was_told() && (stop.prefix_call_retired(&asking) || stop.dispatch_retired(&asking)) => {
                let Some(runs) = self.fast_runs(fast, request, named, stop).await? else {
                    return Ok(None);
                };
                return Box::pin(self.execute_fast_on(
                    fast,
                    request,
                    named,
                    judging,
                    part.zip(notes),
                    base,
                    runs,
                    stop,
                ))
                .await;
            }
            None => return Ok(None),
        }

        Ok(Some(ran))
    }

    /// Runs the full workflows on the commit, all together, and gives what each came to, in the order they are declared;
    /// none where it was told to stop. The workflows are asked for and waited for as one run alone is: the runs go on
    /// at GitHub at once, and each is looked at from its asking, so that its time and its start are its own. A workflow
    /// whose run ended with a job red that no failed test of its own, a check the fast workflow runs by name or a sum of
    /// the others red beside another explains ([`to_run_again`]) is run again at once, on the same commit, once, with
    /// no wait for the other workflows; the run again stands in place of the first, which is kept in the records
    /// beside it. Beside the checks the project runs first (`beside_first`), once one of them has failed, a run that
    /// goes on is cancelled and waited for until GitHub ends it, one that has ended is read as it is, and a workflow none
    /// of whose runs stands is not asked for; none is run again, and each run read is kept in the records.
    ///
    /// `from` is what each workflow came to beside such a check, where that check passed when run again: each goes on
    /// from it as it would have gone on alone. What came to its end by its rule stands as it is, and nothing is asked
    /// for where all of them did; a run that ended by itself stands and is run again where its rule asks it; a run cut
    /// short beside the check, or a workflow none of whose runs stood, is asked for anew by the request. A run read
    /// before is not kept in the records again.
    #[allow(clippy::too_many_arguments)]
    async fn execute_full(
        &self,
        full: &CiFull,
        request: Request<'_>,
        main: &str,
        beside_first: Option<BesideFirst<'_>>,
        early: Option<&Early>,
        from: Vec<Option<Settled>>,
        stop: &Stop,
    ) -> Result<Option<Vec<Option<Settled>>>, Failed> {
        let local = Lookup::default();
        // default: full workflows without a first check share a lookup signal of their own.
        let lookup = beside_first.map(|first| first.lookup_failed).unwrap_or(&local);
        let result = self
            .collect_full(full, request, main, beside_first, early, from, lookup, stop)
            .await;
        if beside_first.is_some() || early.is_some() || stop.was_told() {
            return result;
        }
        let Err(failure) = result else {
            return result;
        };
        let deferred = {
            let mut progress = lookup.progress();
            let Some(deferred) = progress.full.take() else {
                return Err(failure);
            };
            if matches!(request.runs, Runs::Search)
                && progress.only_misses(&deferred)
                && search_is_decisive(&deferred.ran)
            {
                return Ok(Some(deferred.ran));
            }
            deferred
        };
        let next = Lookup::default();
        if !self.recover_full_misses(lookup, &deferred, &next, stop).await? {
            return Ok(None);
        }
        let Some(ran) = self
            .collect_full(full, request, main, None, None, deferred.ran, &next, stop)
            .await?
        else {
            return Ok(None);
        };
        Self::require_full(full, request.commit, &ran)?;
        Ok(Some(ran))
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_full<'a>(
        &'a self,
        full: &'a CiFull,
        request: Request<'a>,
        main: &'a str,
        beside_first: Option<BesideFirst<'a>>,
        early: Option<&'a Early>,
        mut from: Vec<Option<Settled>>,
        lookup_failed: &'a Lookup,
        stop: &'a Stop,
    ) -> impl Future<Output = Result<Option<Vec<Option<Settled>>>, Failed>> + 'a {
        // The initial and resumed waits share this path. Keep its async state out of the enclosing check.
        Box::pin(async move {
            from.resize_with(full.workflows.len(), || None);
            if from
                .iter()
                .all(|settled| settled.as_ref().is_some_and(|settled| settled.whole))
            {
                return Ok(Some(from));
            }
            let read: BTreeSet<RunAttempt> = from.iter().flatten().flat_map(Settled::runs).collect();
            let limit = flow::agents::span(&full.too_long).map_err(|why| format!("ci.full.too_long: {why}"))?;
            let (recovering, completing, original_again) = {
                let progress = lookup_failed.progress();
                (
                    progress.recovering.clone(),
                    progress.completing.clone(),
                    progress.original_again,
                )
            };
            // Only the recovered workflows keep the original request when the first checks passed on a rerun.
            let requests: Vec<Request<'_>> = (0..full.workflows.len())
                .map(|part| match original_again {
                    Some(again) if recovering.contains(&part) => Request { again, ..request },
                    _ => request,
                })
                .collect();
            // New dispatches share a placement. Each recovered workflow follows its own runner.
            let calls: Vec<_> = full
                .workflows
                .iter()
                .zip(&requests)
                .map(|(workflow, request)| self.full_call(full, *request, workflow, stop))
                .collect();
            let runs: Vec<(&str, &str)> = (full.workflows.iter())
                .map(String::as_str)
                .zip(calls.iter().map(String::as_str))
                .collect();
            let place = (!matches!(request.runs, Runs::Main)).then_some(0);
            let (shared, mut earlier) = if stop.records_check_ci() {
                (None, vec![None; runs.len()])
            } else {
                let Some(Pick { placed, earlier }) = self.place_run(&full.runners, &runs, place, stop).await? else {
                    return Ok(None);
                };
                (Some(placed), earlier)
            };
            let fresh = tokio::sync::OnceCell::new();
            let placement = match shared.as_ref() {
                Some(placed) => FullPlacement::Shared(placed),
                None => FullPlacement::NewDispatches(&fresh),
            };
            // A round tried again after runs were called off must not ask for them anew before it has judged the runs that
            // showed the commit failed: which runs had ended, and which workflows stand only cancelled, is read first.
            let (mut ended, mut cancelled) = (BTreeSet::new(), BTreeSet::new());
            let mut discovering = recovering;
            if early.is_some() {
                for (part, ((workflow, call), listed)) in runs.iter().zip(&mut earlier).enumerate() {
                    if from[part].as_ref().is_some_and(|settled| settled.whole) {
                        continue;
                    }
                    let asking = EarlyRun {
                        workflow: (*workflow).into(),
                        call: (*call).into(),
                    };
                    if stop.records_check_ci() && stop.awaits_listing(&asking) || stop.prefix_reply(&asking).is_some() {
                        discovering.insert(part);
                        continue;
                    }
                    if listed.is_none() {
                        let found = self.runs_for(workflow, call, Duration::ZERO, Seeking::Earlier, stop);
                        let Some((found, _, _)) = found.await? else {
                            return Ok(None);
                        };
                        *listed = Some(found);
                    }
                    let listed = listed.iter().flatten();
                    if listed.clone().any(|run| run.completed && !run.cancelled()) {
                        ended.insert(part);
                    } else if listed.clone().next().is_some() {
                        if listed.clone().all(Run::cancelled) {
                            cancelled.insert(part);
                        }
                    } else if let Some(early) = stop.follows(workflow) {
                        // A run started early and cancelled for a failure found before stands as the workflow's own would.
                        let found = self.runs_for(workflow, &early.call, Duration::ZERO, Seeking::Earlier, stop);
                        let Some((found, _, _)) = found.await? else {
                            return Ok(None);
                        };
                        if !found.is_empty() && found.iter().all(Run::cancelled) {
                            cancelled.insert(part);
                        }
                    }
                }
            }
            let waits_to_redispatch = !ended.is_empty() || !discovering.is_empty();
            if let Some(early) = early {
                early.send_modify(|reds| {
                    reds.listed_ended = ended;
                    reds.discovering = discovering;
                });
            }
            let (earlier, cancelled, completing) = (&earlier, &cancelled, &completing);
            let beside_first = beside_first.map(|first| first.red);
            let named = Self::fast_checks(request.given);
            let named = &named;
            let waits = (full.workflows.iter())
                .zip(from)
                .enumerate()
                .map(|(part, (workflow, from))| {
                    let on = Wait {
                        full,
                        workflow,
                        part,
                        placement,
                        limit,
                        named,
                        beside_first,
                        early,
                        lookup_failed,
                        first_attempt_only: false,
                    };
                    let earlier = earlier.get(part).cloned().flatten();
                    let request = requests[part];
                    let call = calls[part].as_str();
                    async move {
                        if let Some(early) = early
                            && (waits_to_redispatch && cancelled.contains(&part) || completing.contains(&part))
                        {
                            let mut seen = early.subscribe();
                            tokio::select! {
                                biased;
                                () = stop.told() => return Ok(None),
                                () = dispatch_lookup_failed(Some(lookup_failed), Some(part)) => return Ok(Some(None)),
                                // default: the sender outlives the waits, and a closed one leaves nothing to wait for.
                                _ = seen.wait_for(|reds| reds.broken || reds.may_ask(part)) => {}
                            }
                        }
                        if early.is_some_and(|early| early.borrow().broken)
                            && (cancelled.contains(&part) || completing.contains(&part))
                        {
                            return Ok(Some(None));
                        }
                        let waited = self.settle(on, request, main, earlier, from, call, stop).await;
                        if let Some(early) = early {
                            early.send_modify(|reds| {
                                // default: a wait stopped or failed settled nothing, and is handled below.
                                if let Ok(Some(Some(settled))) = &waited {
                                    if settled.adopted().red() {
                                        reds.shown.insert(part);
                                    }
                                    reds.settled.insert(part, settled.clone());
                                }
                                reds.discovering.remove(&part);
                                reds.finished.insert(part);
                            });
                        }
                        waited
                    }
                });
            // Keep the readings that finish. A 404 that ends the round releases the other waits, and the
            // next round reads the runs the check already asked for.
            let waited = futures_util::future::join_all(waits).await;
            let stopped = waited.iter().any(|one| matches!(one, Ok(None)));
            let mut ended = Vec::new();
            let mut failed = BTreeMap::new();
            for (part, (workflow, one)) in full.workflows.iter().zip(waited).enumerate() {
                let request = requests[part];
                match one {
                    Ok(Some(settled)) => {
                        if let Some(Settled { first, again, .. }) = &settled {
                            if !read.contains(&run_attempt(&first.run)) {
                                stop.timed(reading(
                                    first,
                                    request.runs.source(true),
                                    workflow,
                                    request,
                                    named,
                                    None,
                                ));
                            }
                            if let Some((second, _)) = again
                                .as_ref()
                                .filter(|(second, _)| !read.contains(&run_attempt(&second.run)))
                            {
                                let again = Request {
                                    again: request.again + 1,
                                    ..request
                                };
                                stop.timed(reading(second, request.runs.source(true), workflow, again, named, None));
                            }
                        }
                        ended.push(settled);
                    }
                    Ok(None) => {}
                    // The first of the workflows, as they are declared, that failed is the one said.
                    Err(why) => {
                        failed.insert(part, why);
                        ended.push(None);
                    }
                }
            }
            if let Some(retry) = stop.read_retry() {
                return Err(retry);
            }
            if stopped {
                return Ok(None);
            }
            let failure = failed.values().next().cloned();
            let mut progress = lookup_failed.progress();
            if failure.is_some() || !progress.interrupted.is_empty() {
                progress.full = Some(DeferredFull {
                    ran: ended.clone(),
                    failed,
                });
            }
            match failure {
                Some(failure) => Err(failure),
                None => Ok(Some(ended)),
            }
        })
    }

    /// One full workflow's run, asked for and waited for, and, where it ended with a job red that nothing explains
    /// ([`to_run_again`]), the run again of the workflow that follows at once; gone on from what the workflow came to
    /// beside a check the project runs first that failed (`from`), as [`GitHub::execute_full`] says. None where it was
    /// told to stop; within it, none where a check the project runs first had failed beside it, or it was called off, and
    /// no run of it stood ([`GitHub::run_full`]).
    #[allow(clippy::too_many_arguments)]
    async fn settle(
        &self,
        on: Wait<'_>,
        request: Request<'_>,
        main: &str,
        earlier: Option<Vec<Run>>,
        from: Option<Settled>,
        call: &str,
        stop: &Stop,
    ) -> Result<Option<Option<Settled>>, Failed> {
        let named = on.named;
        // What came to its end by its rule stands; a run that ended by itself is gone on from.
        let (first, summing) = match from {
            Some(settled) if settled.whole => return Ok(Some(Some(settled))),
            Some(Settled { first, summing, .. }) if first.cut != Cut::CalledOff => (first, summing),
            _ => {
                let asking = EarlyRun {
                    workflow: on.workflow.into(),
                    call: call.to_string(),
                };
                let earlier = if stop.records_check_ci() && stop.awaits_listing(&asking) || stop.is_prefix_call(&asking)
                {
                    earlier
                } else {
                    self.after_early(&on, call, earlier, stop).await?
                };
                let Some(first) = self.run_full(&on, request, earlier, None, call, stop).await? else {
                    return Ok(None);
                };
                let Some(first) = first else {
                    if stop.prefix_call_retired(&asking) || stop.dispatch_retired(&asking) {
                        return self.settle_replacement(on, request, main, stop).await;
                    }
                    return Ok(Some(None));
                };
                (first, None)
            }
        };
        if let Some(early) = on.early
            && first.red()
        {
            show(early, on.part);
        }
        // Only a run with a red job needs the file of its workflow, which says which job sums up the others. A run cut
        // short beside a check the project runs first that failed, or as called off, is judged by what cut it, and is not
        // run again; there, the run again is asked for as [`GitHub::run_full`] says, which cancels one the round before
        // asked for that goes on, and asks for none.
        if !first.jobs.iter().any(red_job) || first.cut == Cut::CalledOff {
            let whole = first.cut != Cut::CalledOff;
            return Ok(Some(Some(Settled {
                first,
                again: None,
                done: None,
                summing,
                whole,
            })));
        }
        let summing = match summing {
            Some(summing) => summing,
            None => tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                summing = self.summing_of(on.workflow, main) => summing,
            },
        };
        let wire = stop.call_for_run(on.workflow, first.run.id);
        // default: a run without a saved binding still uses the call that found it.
        let call = wire.as_deref().unwrap_or(call);
        let first_call = EarlyRun {
            workflow: on.workflow.into(),
            call: call.into(),
        };
        let mut replacement = on;
        let (red, rerun) = match how_again(&first, named, &summing) {
            None => {
                return Ok(Some(Some(Settled {
                    first,
                    again: None,
                    done: None,
                    summing: Some(summing),
                    whole: true,
                })));
            }
            // The job was run again in its run before this reading: the run shows it, wherever the round that asked began.
            Some(HowAgain::Done(job)) => {
                let reran = Reran {
                    workflow: on.workflow.to_string(),
                    failed: attempt_url(&first.run.url, Some(1)),
                    again: attempt_url(&first.run.url, first.run.attempt),
                    jobs: vec![RanAgain {
                        name: job.name.clone(),
                        step: job.failed_step.clone(),
                        passed: false,
                    }],
                    still: true,
                };
                return Ok(Some(Some(Settled {
                    first,
                    again: None,
                    done: Some(reran),
                    summing: Some(summing),
                    whole: true,
                })));
            }
            Some(HowAgain::Run(red)) => (red, None),
            Some(HowAgain::Job(job)) if stop.adopted_dispatch(&first_call) => {
                replacement.first_attempt_only = true;
                (vec![job], None)
            }
            Some(HowAgain::Job(job)) => {
                let rerun = Rerun {
                    run: first.run.id,
                    job: job.id,
                };
                (vec![job], Some(rerun))
            }
        };
        // A job run again is run in the run the request asked for, by its call; a workflow run again is asked for under
        // a call of its own.
        let asking = match rerun {
            Some(_) => request,
            None => Request {
                again: request.again + 1,
                ..request
            },
        };
        let rerun_on = rerun.map(|rerun| (first.machine.as_str(), rerun));
        let call = if rerun_on.is_some() && !stop.prefix_call_retired(&first_call) {
            call.to_string()
        } else {
            self.full_call(on.full, asking, on.workflow, stop)
        };
        let Some(second) = self.run_full(&replacement, asking, None, rerun_on, &call, stop).await? else {
            return Ok(None);
        };
        // A check the project runs first failed beside the run again, or the workflow was called off, before it was asked
        // for: the first run is what the workflow came to, short of its rule.
        let Some(second) = second else {
            if rerun_on.is_some() && call == first_call.call && stop.prefix_call_retired(&first_call) {
                return self.settle_replacement(on, request, main, stop).await;
            }
            return Ok(Some(Some(Settled {
                first,
                again: None,
                done: None,
                summing: Some(summing),
                whole: false,
            })));
        };
        let (failed, again) = match rerun {
            Some(_) => (
                attempt_url(&first.run.url, first.run.attempt),
                attempt_url(&second.run.url, second.run.attempt),
            ),
            None => (first.run.url.clone(), second.run.url.clone()),
        };
        let reran = Reran {
            workflow: on.workflow.to_string(),
            failed,
            again,
            jobs: (red.iter())
                .map(|job| RanAgain {
                    name: job.name.clone(),
                    step: job.failed_step.clone(),
                    passed: (second.jobs.iter()).any(|j| j.name == job.name && j.outcome == Outcome::Passed),
                })
                .collect(),
            still: !unexplained_red(&second, named, &summing).is_empty(),
        };
        let whole = second.cut != Cut::CalledOff;
        Ok(Some(Some(Settled {
            first,
            again: Some((second, reran)),
            done: None,
            summing: Some(summing),
            whole,
        })))
    }

    /// Waits, before the check's own run of the workflow is asked for, for the run of it started early on what the
    /// check judges ([`GitHub::follow_early`]); not where the check's run stands already, or a check the project runs
    /// first fails beside the wait. Where the workflow is called off meanwhile, the early run is cancelled. Gives the runs of the check's own call as listed, for the wait that follows.
    async fn after_early(
        &self,
        on: &Wait<'_>,
        call: &str,
        earlier: Option<Vec<Run>>,
        stop: &Stop,
    ) -> Result<Option<Vec<Run>>, Failed> {
        let Some(early) = stop.follows(on.workflow) else {
            return Ok(earlier);
        };
        let listed = match earlier {
            Some(listed) => listed,
            None => {
                match self
                    .runs_for(on.workflow, call, Duration::ZERO, Seeking::Earlier, stop)
                    .await?
                {
                    Some((listed, _, _)) => listed,
                    None => return Ok(None),
                }
            }
        };
        if listed.iter().all(|run| run.cancelled()) {
            let mut red = on.beside_first.cloned();
            let mut seen = on.early.map(Early::subscribe);
            tokio::select! {
                () = self.follow_early(&early, on.limit, on.part, stop) => stop.followed(on.workflow),
                // The check may ask for the workflow anew, and waits for the early run then.
                () = first_fails(red.as_mut()) => {}
                // The commit failed by other workflows: what the early run would leave behind is of no use.
                () = called_off(seen.as_mut().map(|seen| (seen, on.part))) => {
                    if let Err(why) = self.cancel_early(std::slice::from_ref(&early), false, stop).await {
                        engine_log::say!("the early run of {} was not cancelled: {why}", on.workflow);
                    }
                    stop.followed(on.workflow);
                }
            }
        } else {
            stop.followed(on.workflow);
        }
        Ok(Some(listed))
    }

    /// Asks GitHub to run a job of a run again in the run, unless the run shows a later attempt than the one the job was
    /// read in already that was not cancelled, and gives the attempt the run must show before it is taken as ended. A
    /// refusal of an ordinary check is followed by a look at the run: GitHub may refuse a job of a run it took again
    /// already. For an adopted prefix run, an attempt needs an acknowledgement, and a definite refusal fails the request.
    /// None where it was told to stop.
    async fn rerun_asked(
        &self,
        plan: &Plan<'_>,
        rerun: Rerun,
        commit: &str,
        stop: &Stop,
    ) -> Result<Option<u64>, Failed> {
        use work::CheckCiOperation::{Rerun as RerunIntent, RerunAccepted, RerunRefused};
        let said = self.run_words()?;
        let refusal = |failed: Failed| {
            failed.said(|why| {
                fill(
                    &said.dispatch_refused,
                    &[
                        ("workflow", plan.workflow),
                        ("main", &self.project.main),
                        ("commit", commit),
                        ("why", &why),
                    ],
                )
            })
        };
        let look = || self.runs_of(plan, Duration::ZERO, Seeking::Found(rerun.run), stop);
        let of_run = |runs: &[Run]| {
            (runs.iter())
                .find(|r| r.id == rerun.run)
                .map(|r| (r.attempt, r.completed && r.cancelled()))
        };
        let asking = EarlyRun {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
        };
        let prefix = stop.is_prefix_call(&asking);
        if prefix && let Some(attempt) = stop.unconfirmed_rerun(rerun.run) {
            return Err(unconfirmed_prefix_rerun(plan.workflow, rerun.run, attempt));
        }
        let current = if prefix {
            // An earlier workflow listing can still show attempt 1 after GitHub has replaced it.
            let run = tokio::select! {
                () = stop.told() => return Ok(None),
                run = self.looks.run(&self.api, rerun.run, Duration::ZERO) => {
                    run.map_err(|failed| stop.retry_known_read(failed))?
                },
            };
            Some((run.attempt, run.completed && run.cancelled()))
        } else {
            let Some((runs, _, _)) = look().await? else {
                return Ok(None);
            };
            of_run(&runs)
        };
        if prefix {
            if let Some(expected) = stop.expected_rerun_attempt(rerun.run) {
                if current.is_some_and(|(attempt, cancelled)| {
                    attempt.is_some_and(|attempt| attempt > expected || attempt == expected && cancelled)
                }) {
                    stop.retire_prefix_call(&asking);
                    return Ok(None);
                }
                return Ok(Some(expected));
            }
            if current != Some((Some(1), false)) {
                stop.retire_prefix_call(&asking);
                return Ok(None);
            }
        }
        if let Some(expected) = stop.expected_rerun_attempt(rerun.run)
            && !current.is_some_and(|(seen, cancelled)| seen.is_some_and(|seen| seen >= expected) && cancelled)
        {
            let visible = current.and_then(|(attempt, _)| attempt);
            // default: a missing attempt does not establish that the request for the saved attempt was refused.
            return Ok(Some(visible.map_or(expected, |attempt| attempt.max(expected))));
        }
        let Some((Some(attempt), cancelled)) = current else {
            return Err(Failed::from(format!(
                "GitHub gave no attempt for the run {} of {}, so a job of it cannot be run again and followed",
                rerun.run, plan.workflow
            )));
        };
        if attempt >= 2 && !cancelled {
            stop.keep_check_ci(RerunIntent { id: rerun.run, attempt }).await?;
            return Ok(Some(attempt));
        }
        if !plan.measures
            && let Some(runner) = plan.runner
            && !self.config.machines.wait_for_recovery(runner, stop).await?
        {
            return Ok(None);
        }
        let expected = attempt + 1;
        let intent = RerunIntent {
            id: rerun.run,
            attempt: expected,
        };
        let refused = RerunRefused {
            id: rerun.run,
            attempt: expected,
        };
        stop.keep_check_ci(intent).await?;
        if stop.was_told() {
            stop.keep_check_ci(refused).await?;
            return Ok(None);
        }
        stop.expect_rerun_attempt(rerun.run, expected);
        match self.api.rerun_job(rerun.job).await {
            Ok(()) => {
                if prefix || stop.dispatch_request(&asking).is_some() {
                    stop.keep_check_ci(RerunAccepted {
                        id: rerun.run,
                        attempt: expected,
                    })
                    .await?;
                }
                stop.accept_rerun(rerun.run, expected);
                Ok(Some(expected))
            }
            Err(failed) if prefix => {
                if may_have_been_taken(&failed) {
                    return Err(unconfirmed_prefix_rerun(plan.workflow, rerun.run, expected));
                }
                stop.keep_check_ci(refused).await?;
                stop.forget_rerun_attempt(rerun.run, expected);
                Err(refusal(failed))
            }
            Err(failed) => {
                let Some((runs, _, _)) = look().await? else {
                    return Ok(None);
                };
                match of_run(runs.as_slice()) {
                    Some((Some(now), false)) if now > attempt => {
                        if now != expected {
                            stop.keep_check_ci(RerunIntent {
                                id: rerun.run,
                                attempt: now,
                            })
                            .await?;
                        }
                        Ok(Some(now))
                    }
                    _ if may_have_been_taken(&failed) && stop.records_check_ci() => Ok(Some(expected)),
                    _ => {
                        stop.keep_check_ci(refused).await?;
                        stop.forget_rerun_attempt(rerun.run, expected);
                        Err(refusal(failed))
                    }
                }
            }
        }
    }

    /// Asks for a run of each workflow the project declares to run ahead on the commit, with the inputs the check's full
    /// run of it would have, and waits for none. A workflow whose run by the same value stands already is not asked
    /// for again. Each is started on its own: one that fails stops no other, and is said.
    pub(super) async fn start_ahead(
        &self,
        work: WorkNumber,
        commit: &str,
        lot_input: Option<&LotInput<'_>>,
        given: &Given,
        stop: &Stop,
    ) -> Result<EarlyStart, Failed> {
        let full = match self.full_role(given.ci.as_ref())? {
            Ok(full) => full,
            Err(refused) => return Err(self.check_refused(refused, given)?),
        };
        let runs: Vec<EarlyRun> = (full.ahead.iter())
            .map(|workflow| {
                let name = format!("ahead/{workflow}/commit/{commit}");
                EarlyRun {
                    workflow: workflow.clone(),
                    call: Uuid::new_v5(&self.config.installation, name.as_bytes())
                        .simple()
                        .to_string(),
                }
            })
            .collect();
        let calls: Vec<(&str, &str)> = (runs.iter())
            .map(|run| (run.workflow.as_str(), run.call.as_str()))
            .collect();
        let Some(Pick { placed, .. }) = self.place_run(&full.runners, &calls, None, stop).await? else {
            return Ok(EarlyStart::default());
        };
        let mut started = EarlyStart::default();
        for run in runs {
            if stop.was_told() {
                break;
            }
            let looked = self
                .runs_for(&run.workflow, &run.call, Duration::ZERO, Seeking::Earlier, stop)
                .await;
            let listed = match looked {
                Ok(Some((listed, _, _))) => listed,
                Ok(None) => break,
                Err(why) => {
                    started.failed.push(format!("{}: {why}", run.workflow));
                    continue;
                }
            };
            if listed.iter().any(|listed| !listed.cancelled()) {
                started.runs.push(run);
                continue;
            }
            let asked = FullRun {
                workflow: &run.workflow,
                commit,
                call: &run.call,
                runner: placed.machine(),
                work,
                lot_input,
                kind: RunKind::Ahead,
            };
            if self.dispatch_unwaited(full, &asked, &mut started.failed, stop).await? {
                started.runs.push(run);
            }
        }
        Ok(started)
    }

    /// Asks for one run of a full workflow that nothing waits for, saying in `failed` why where it could not be: whether
    /// GitHub may have taken it, so that a run of the call may stand.
    async fn dispatch_unwaited(
        &self,
        full: &CiFull,
        asked: &FullRun<'_>,
        failed: &mut Vec<String>,
        stop: &Stop,
    ) -> Result<bool, Failed> {
        let inputs = match full_inputs(full, asked, stop) {
            Ok(inputs) => inputs,
            Err(why) => {
                failed.push(why.why);
                return Ok(false);
            }
        };
        let main = &self.project.main;
        let said = self.run_words()?;
        let Some(reply) = self
            .dispatch_check(
                asked.workflow,
                asked.call,
                asked.commit,
                asked.runner,
                &inputs,
                None,
                stop,
            )
            .await?
        else {
            return Ok(false);
        };
        let Err(refused) = reply else {
            return Ok(true);
        };
        failed.push(fill(
            &said.dispatch_refused,
            &[
                ("workflow", asked.workflow),
                ("main", main),
                ("commit", asked.commit),
                ("why", &refused.why),
            ],
        ));
        Ok(may_have_been_taken(&refused))
    }

    /// Keeps ownership before sending a dispatch that recovery may have to cancel.
    #[allow(clippy::too_many_arguments)]
    async fn dispatch_check(
        &self,
        workflow: &str,
        call: &str,
        commit: &str,
        runner: &str,
        inputs: &[(String, String)],
        prefix_completion: Option<&work::PrefixCompletion>,
        stop: &Stop,
    ) -> Result<Option<Result<(), Failed>>, Failed> {
        use work::CheckCiOperation::{Dispatch, DispatchReceipt as Receipt, DispatchRefused};
        let discovery = (stop.records_check_ci() || prefix_completion.is_some()).then(|| self.tuned().start);
        let inputs = DispatchInputs::new(inputs);
        let repository = self.api.repository().to_ascii_lowercase();
        let asking = EarlyRun {
            workflow: workflow.into(),
            call: call.into(),
        };
        let evidence = if discovery.is_some() {
            Some(work::CheckCiDispatch {
                repository: repository.clone(),
                reference: self.project.main.clone(),
                input_digest: inputs.digest()?,
                request: stop.dispatch_request(&asking),
            })
        } else {
            None
        };
        stop.keep_check_ci(Dispatch {
            workflow: workflow.to_string(),
            call: call.to_string(),
            commit: discovery.map(|_| commit.to_string()),
            discovery_ms: discovery.map(|limit| limit.as_millis().min(u128::from(u64::MAX)) as u64),
            runner: discovery.map(|_| runner.to_string()),
            evidence: evidence.clone(),
            prefix_completion: prefix_completion.cloned(),
        })
        .await?;
        let refused = DispatchRefused {
            workflow: workflow.to_string(),
            call: call.to_string(),
        };
        if stop.was_told()
            || prefix_completion.is_some() && stop.prefixes().is_some_and(crate::host::prefix::Checks::closed)
        {
            stop.keep_check_ci(refused).await?;
            return Ok(None);
        }
        let _sending = discovery.map(|_| stop.sending_dispatch(workflow, call));
        if let Some(limit) = discovery {
            stop.restore_dispatch_exclusions(workflow, call);
            // default: an unreadable wall clock cannot date a later lookup, but need not stop regular discovery.
            let at = self.config.machines.now().ok();
            stop.begin_dispatch(
                workflow,
                call,
                DispatchTime {
                    at,
                    sent: Some(tokio::time::Instant::now()),
                    limit: Some(limit),
                },
                Some(runner),
                Some(commit),
            );
            if let Some(evidence) = evidence {
                stop.note_dispatch_evidence(workflow, call, evidence);
            }
        }
        let reply = self
            .api
            .dispatch_request(workflow, &self.project.main, inputs, discovery.is_some())
            .await;
        if reply.as_ref().is_err_and(|why| !may_have_been_taken(why)) {
            stop.keep_check_ci(refused).await?;
            if stop.records_check_ci() {
                stop.forget_check_dispatch(workflow, call);
            }
        }
        // default: a missing receipt leaves discovery to the listing, and an error is returned below.
        if let Ok(DispatchReceipt::Run(id)) = reply {
            let run = work::CheckCiRun { repository, id };
            stop.keep_check_ci(Receipt {
                workflow: workflow.into(),
                call: call.into(),
                run: run.clone(),
            })
            .await?;
            stop.note_confirmation(&asking, &run);
        }
        Ok(Some(reply.map(|_| ())))
    }

    async fn keep_listed(&self, workflow: &str, call: &str, ids: Vec<u64>, stop: &Stop) -> Result<(), Failed> {
        stop.keep_check_ci(work::CheckCiOperation::Listed {
            workflow: workflow.to_string(),
            call: call.to_string(),
            ids: ids.clone(),
            confirmed: None,
        })
        .await?;
        stop.note_run(workflow, call);
        stop.note_listed(workflow, call);
        stop.note_run_ids(workflow, call, ids);
        Ok(())
    }

    fn dispatch_candidates(asking: &EarlyRun, runs: Vec<Run>, stop: &Stop) -> BTreeMap<u64, Run> {
        let known = stop.listed_run_ids(&asking.workflow, &asking.call);
        runs.into_iter()
            .filter(|run| !run.cancelled() && run.title.contains(&asking.call) && !known.contains(&run.id))
            .map(|run| (run.id, run))
            .collect()
    }

    fn recent_dispatch(asking: &EarlyRun, commit: &str, runs: Vec<Run>, stop: &Stop) -> Result<Option<Run>, Failed> {
        let candidates = Self::dispatch_candidates(asking, runs, stop);
        if candidates.len() > 1 {
            return Err(Failed::refused(format!(
                "The dispatch of {} on {commit} for call {} could not be confirmed. The recent listing found {} eligible runs.",
                asking.workflow,
                asking.call,
                candidates.len(),
            )));
        }
        Ok(candidates.into_values().next())
    }

    /// Keeps a unique listing match before the check uses it or issues a cancellation.
    async fn keep_confirmation(&self, asking: &EarlyRun, id: u64, stop: &Stop) -> Result<(), Failed> {
        let confirmed = work::CheckCiRun {
            repository: self.api.repository().to_ascii_lowercase(),
            id,
        };
        stop.keep_check_ci(work::CheckCiOperation::Listed {
            workflow: asking.workflow.clone(),
            call: asking.call.clone(),
            ids: vec![id],
            confirmed: Some(confirmed.clone()),
        })
        .await?;
        stop.note_confirmation(asking, &confirmed);
        if stop.dispatch_run(asking).as_ref() == Some(&confirmed) {
            Ok(())
        } else {
            Err(Failed::passing(format!(
                "The listing for {} and call {} no longer identifies its outstanding dispatch.",
                asking.workflow, asking.call,
            )))
        }
    }

    /// Asks for each of these runs of a step of a lot's search, the request and the workflow of each, that GitHub lists
    /// none of by its call, and waits for none. A run listed already, a cancelled one too, is left to the step that
    /// needs it. Notes on `stop` each run it asked for or found going; asks for no more once `stop` is told.
    pub(super) async fn start_searched(
        &self,
        full: &CiFull,
        wanted: &[(Request<'_>, &str)],
        failed: &mut Vec<String>,
        stop: &Stop,
    ) -> Result<(), Failed> {
        let runs: Vec<EarlyRun> = (wanted.iter())
            .map(|&(request, workflow)| EarlyRun {
                workflow: workflow.to_string(),
                call: self.full_call(full, request, workflow, stop),
            })
            .collect();
        let calls: Vec<(&str, &str)> = (runs.iter())
            .filter(|run| !stop.records_check_ci() || !stop.awaits_listing(run) && stop.dispatch_run(run).is_none())
            .map(|run| (run.workflow.as_str(), run.call.as_str()))
            .collect();
        if calls.is_empty() {
            return Ok(());
        }
        let Some(Pick { placed, .. }) = self.place_run(&full.runners, &calls, None, stop).await? else {
            return Ok(());
        };
        for (&(request, _), run) in wanted.iter().zip(runs) {
            if stop.was_told() {
                break;
            }
            let looked = self
                .runs_for(&run.workflow, &run.call, Duration::ZERO, Seeking::Earlier, stop)
                .await;
            let listed = match looked {
                Ok(Some((listed, _, _))) => listed,
                Ok(None) => break,
                Err(why) => {
                    failed.push(format!("{}: {why}", run.workflow));
                    continue;
                }
            };
            if stop.records_check_ci() && stop.awaits_listing(&run) {
                match Self::recent_dispatch(&run, request.commit, listed, stop) {
                    Ok(Some(found)) => self.keep_confirmation(&run, found.id, stop).await?,
                    Ok(None) => {}
                    Err(why) => failed.push(why.why),
                }
                continue;
            }
            if !listed.is_empty() {
                if stop.dispatch_run(&run).is_none() && listed.iter().any(|listed| !listed.cancelled()) {
                    self.keep_listed(
                        &run.workflow,
                        &run.call,
                        listed.iter().map(|run| run.id).collect(),
                        stop,
                    )
                    .await?;
                }
                continue;
            }
            if stop.was_told() {
                break;
            }
            if stop.awaits_listing(&run) {
                continue;
            }
            let asked = FullRun {
                workflow: &run.workflow,
                commit: request.commit,
                call: &run.call,
                runner: placed.machine(),
                work: request.work,
                lot_input: request.lot_input,
                kind: request.runs.kind(),
            };
            if self.dispatch_unwaited(full, &asked, failed, stop).await? && !stop.records_check_ci() {
                stop.note_asked(&run.workflow, &run.call);
            }
        }
        Ok(())
    }

    /// Cancels each of these runs started early that the latest runs of its workflow show has not ended, each whatever
    /// became of the others, and gives the first failure. A run just asked for may not be listed yet: it is looked for
    /// until it is, for as long as a run takes to be.
    pub(super) async fn cancel_early(&self, runs: &[EarlyRun], just_asked: bool, stop: &Stop) -> Result<(), Failed> {
        let mut failed = None;
        for run in runs {
            if let Err(why) = self.cancel_one(run, just_asked, stop).await {
                failed.get_or_insert(why);
            }
        }
        match failed {
            Some(failed) => Err(failed),
            None => Ok(()),
        }
    }

    async fn cancel_one(&self, run: &EarlyRun, just_asked: bool, stop: &Stop) -> Result<(), Failed> {
        let began = tokio::time::Instant::now();
        let start = self.tuned().start;
        let deadline = match stop.unlisted_dispatch(run) {
            Some(dispatch) if stop.records_check_ci() && just_asked => {
                self.discovery_deadline(dispatch, began, start)?
            }
            _ => began + start,
        };
        let mut within = Duration::ZERO;
        let mut listing_wait = Duration::ZERO;
        let mut failure = None;
        loop {
            let before = stop.dispatch_run(run);
            let lookup = self
                .runs_for_counting_listing_wait(
                    &run.workflow,
                    &run.call,
                    within,
                    Seeking::Cleanup,
                    stop,
                    Some(&mut listing_wait),
                )
                .await;
            let sending = stop.dispatch_in_flight(run);
            if stop.dispatch_run(run) != before {
                // The receipt was saved during the look. Reuse its listing and read the exact ID if needed.
                within = self.config.fast_poll;
                continue;
            }
            let Some((mut listed, _, _)) = lookup.inspect_err(|why| stop.note_cancel_lookup_failed(run, &why.why))?
            else {
                return Ok(());
            };
            let unresolved = stop.records_check_ci() && stop.awaits_listing(run);
            if unresolved || sending {
                let known = stop.listed_run_ids(&run.workflow, &run.call);
                let (owned, candidates): (Vec<_>, Vec<_>) =
                    listed.into_iter().partition(|candidate| known.contains(&candidate.id));
                listed = owned;
                let commit = stop.dispatch_commit(run);
                // default: legacy dispatch records do not name the checked commit.
                let commit = commit.as_deref().unwrap_or("(checked commit unavailable)");
                let confirmed = if sending {
                    Ok(None)
                } else {
                    Self::recent_dispatch(run, commit, candidates, stop)
                };
                let confirmed = match (confirmed, stop.unlisted_dispatch(run)) {
                    (Ok(None), Some(dispatch)) if !sending && just_asked && tokio::time::Instant::now() >= deadline => {
                        self.recover_dispatch(run, commit, dispatch.at, None, stop).await
                    }
                    (confirmed, _) => confirmed,
                };
                match confirmed {
                    Ok(Some(confirmed)) => match self.keep_confirmation(run, confirmed.id, stop).await {
                        Ok(()) => listed.push(confirmed),
                        Err(why) => {
                            stop.note_cancel_lookup_failed(run, &why.why);
                            failure.get_or_insert(why);
                        }
                    },
                    Ok(None) => {}
                    Err(why) => {
                        stop.note_cancel_lookup_failed(run, &why.why);
                        failure.get_or_insert(why);
                    }
                }
            }
            let mut waiting_for_attempts = Vec::new();
            for found in &listed {
                if let Some(attempt) = stop.unconfirmed_rerun(found.id) {
                    // Old records can hold a cancellation reply for an acknowledged rerun whose reply was never kept.
                    if stop.cancel_was_accepted((found.id, attempt), run) {
                        continue;
                    }
                    let why = unconfirmed_prefix_rerun(&run.workflow, found.id, attempt);
                    stop.note_cancel_lookup_failed(run, &why.why);
                    failure.get_or_insert(why);
                    continue;
                }
                if found.completed && (found.attempt.is_some() || stop.expected_rerun_attempt(found.id).is_none()) {
                    stop.note_cancel_ended(cancel_attempt(found, stop));
                    if let Some(attempt) = found.attempt
                        && let Err(why) = stop.keep_terminal_dispatch(run, found.id, attempt).await
                    {
                        failure.get_or_insert(why);
                    }
                }
                if let Some(expected) = unseen_rerun_attempt(found, stop) {
                    waiting_for_attempts.push((found.id, expected));
                } else if !found.completed
                    && let Err(why) = self.cancel_run(found, &run.workflow, &run.call, stop).await
                {
                    failure.get_or_insert(why);
                }
            }
            // A cancelled run of the same call, asked for before, is not the one just asked for.
            let binding = stop.dispatch_run(run);
            if let Some(bound) = &binding
                && binding != before
                && !listed.iter().any(|run| run.id == bound.id)
            {
                // The receipt was saved while cleanup waited for an earlier run's cancellation.
                within = self.config.fast_poll;
                continue;
            }
            let shown = (!stop.records_check_ci() || !stop.awaits_listing(run))
                && listed.iter().any(|listed| match &binding {
                    Some(bound) => bound.id == listed.id,
                    None => !listed.cancelled(),
                });
            if shown {
                stop.note_listed(&run.workflow, &run.call);
                stop.note_cancel_lookup_read(run);
            }
            // Once the dispatch has an ID, a failed read of that run takes precedence over the discovery deadline.
            if let Some(bound) = &binding
                && let Some(why) = stop.cancel_id_lookup_problem(run, Some(bound.id))
            {
                return Err(why);
            }
            if !waiting_for_attempts.is_empty() {
                if began.elapsed().saturating_sub(listing_wait) >= self.tuned().start {
                    for (id, attempt) in waiting_for_attempts {
                        let why =
                            format!("GitHub did not show attempt {attempt}, so cancellation could not be confirmed.");
                        stop.note_cancel_id_lookup(run, id, Some(Failed::passing(why)));
                    }
                    break;
                }
            } else if shown || failure.is_some() && unresolved {
                break;
            } else if !just_asked {
                if unresolved || sending {
                    failure.get_or_insert_with(|| note_unlisted_cancellation(run, stop));
                } else if !listed.is_empty() && !stop.awaits_listing(run) {
                    stop.note_cancel_lookup_read(run);
                } else if listed.is_empty()
                    && stop.records_check_ci()
                    && !stop.awaits_listing(run)
                    && stop.cancel_id_lookup_problem(run, None).is_none()
                {
                    let why = format!(
                        "GitHub no longer lists the run of {} for {}, so cancellation could not be confirmed.",
                        run.workflow, run.call
                    );
                    stop.note_cancel_lookup_failed(run, &why);
                    return Err(Failed::passing(why));
                }
                break;
            } else if tokio::time::Instant::now() >= deadline {
                let why = format!(
                    "GitHub did not list the run of {} for {}, so cancellation could not be confirmed.",
                    run.workflow, run.call
                );
                stop.note_cancel_lookup_failed(run, &why);
                return Err(Failed::passing(why));
            }
            let next = tokio::time::Instant::now() + self.config.fast_poll;
            let next = if stop.records_check_ci() && waiting_for_attempts.is_empty() {
                next.min(deadline)
            } else {
                next
            };
            tokio::time::sleep_until(next).await;
            within = self.config.fast_poll;
        }
        match failure.or_else(|| stop.cancel_id_lookup_problem(run, None)) {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// The wait and cleanup both cancel through the same record, even while GitHub still lists the run as active.
    async fn cancel_run(&self, run: &Run, workflow: &str, call: &str, stop: &Stop) -> Result<Cancellation, Failed> {
        let asking = EarlyRun {
            workflow: workflow.to_string(),
            call: call.to_string(),
        };
        let expected = stop.expected_rerun_attempt(run.id);
        if stop.dispatch_retired(&asking)
            || stop.unconfirmed_rerun(run.id).is_some()
            || expected.is_some_and(|expected| run.attempt.is_some_and(|seen| seen != expected))
        {
            return Ok(Cancellation::Unowned);
        }
        let attempt = cancel_attempt(run, stop);
        // default: when no rerun is recorded, only attempt one belongs to this dispatch.
        let expected = expected.unwrap_or(1);
        if stop.adopted_dispatch(&asking) && (!stop.claimed_dispatch(&asking) || run.attempt != Some(expected))
            || stop.dispatch_request(&asking).is_some() && run.attempt.is_some_and(|seen| seen != expected)
        {
            return Ok(Cancellation::Unowned);
        }
        if !stop.begin_cancel(attempt, &asking) {
            return Ok(Cancellation::Requested);
        }
        let repository = self.api.repository().to_ascii_lowercase();
        stop.keep_check_ci(work::CheckCiOperation::Cancel {
            workflow: workflow.to_string(),
            call: call.to_string(),
            repository: repository.clone(),
            id: attempt.0,
            attempt: attempt.1,
        })
        .await?;
        let answer = self.api.cancel(run.id).await.and_then(CancelReply::require);
        stop.keep_check_ci(work::CheckCiOperation::CancelReply {
            repository,
            id: attempt.0,
            attempt: attempt.1,
            error: answer.as_ref().err().map(|failed| failed.why.clone()),
        })
        .await?;
        stop.finish_cancel(attempt, answer.clone());
        answer.map(|()| Cancellation::Requested).map_err(|mut failed| {
            failed.why = format!("GitHub run {}: {}", run.id, failed.why);
            failed
        })
    }

    /// Notes, for the check to say beside its verdict, why it did not wait for a run started early to its end.
    fn note_early(&self, said: fn(&flow::agents::Check) -> &String, early: &EarlyRun, why: &str, stop: &Stop) {
        // default: a check with no words is refused before it judges ([`GitHub::judge_full`]), so none waits here.
        if let Some(words) = self.config.check.as_ref() {
            stop.note_read(fill(
                said(words),
                &[("workflow", early.workflow.as_str()), ("why", why)],
            ));
        }
    }

    /// Waits for a run started early to end, so that the check's own run of the workflow starts with what it kept:
    /// until it has ended, it has taken as long as a run may, it is not listed in the time a run takes to be, or
    /// GitHub cannot be read. What it came to is never read: the check's verdict is of its own run alone.
    async fn follow_early(&self, early: &EarlyRun, limit: Duration, part: usize, stop: &Stop) {
        let start = self.tuned().start;
        let began = tokio::time::Instant::now();
        let mut found: Option<u64> = None;
        loop {
            // default: until a run is found, it is sought by the call that asked for it
            let seeking = found.map_or(Seeking::Asked, Seeking::Found);
            let looked = self
                .runs_for(&early.workflow, &early.call, self.config.fast_poll, seeking, stop)
                .await;
            let (runs, at) = match looked {
                Ok(Some((runs, at, _))) => (runs, at),
                Ok(None) => return,
                // A look that fails ends the wait, said beside the verdict, and the check asks for its own run.
                Err(why) => return self.note_early(|words| &words.early_unread, early, &why.to_string(), stop),
            };
            // A run cancelled before it was asked for again is listed by the same call: one not cancelled comes first.
            match runs.iter().min_by_key(|run| (run.cancelled(), run.id)) {
                Some(run) if run.completed => return,
                Some(run) => {
                    found = Some(run.id);
                    stop.say_part(
                        part,
                        Along::Runs {
                            at: run.url.clone(),
                            queued_for: None,
                        },
                    );
                }
                None if began.elapsed() >= start => {
                    let waited = format!("{} s", start.as_secs());
                    return self.note_early(|words| &words.early_not_listed, early, &waited, stop);
                }
                None => {}
            }
            if began.elapsed() >= limit {
                return;
            }
            tokio::select! {
                () = tokio::time::sleep_until(at + self.config.fast_poll) => {}
                () = stop.told() => return,
            }
        }
    }

    /// Asks for one full workflow's run on the request's commit, by the call the request names it by, and waits for it
    /// to end ([`GitHub::execute`]). None where it was told to stop; within it, none where a check the project runs first
    /// has failed beside it, or the workflow is called off, and no run of the call that was not cancelled stands: none is
    /// asked for.
    ///
    /// Where `rerun` names a job of a run of the call, the run is not asked for: that job is asked to run again in its
    /// run, and the wait is for the run's next attempt to end; none is asked for where a check the project runs first
    /// has failed beside it already, or the workflow is called off.
    async fn run_full(
        &self,
        on: &Wait<'_>,
        request: Request<'_>,
        earlier: Option<Vec<Run>>,
        rerun_on: Option<(&str, Rerun)>,
        call: &str,
        stop: &Stop,
    ) -> Result<Option<Option<Ran>>, Failed> {
        let Wait {
            full,
            workflow,
            part,
            placement,
            limit,
            beside_first,
            ..
        } = *on;
        // Verify the fresh dispatch and at most one successor in this formal check, including after a restart.
        if on.first_attempt_only && stop.retired_check_dispatch_count(workflow, &self.call(request, workflow)) >= 2 {
            return Err(Failed::refused(format!(
                "Two replacement runs of {workflow} advanced beyond attempt 1 before their results could be verified. Automatic replacement has stopped for this check."
            )));
        }
        if rerun_on.is_some() && on.off() {
            return Ok(Some(None));
        }
        let asking = EarlyRun {
            workflow: workflow.into(),
            call: call.to_string(),
        };
        stop.claim_dispatch(&asking).await?;
        if stop.is_prefix_call(&asking) && !self.prefix_sent(&asking, stop).await {
            if stop.was_told() {
                return Ok(None);
            }
            stop.retire_prefix_call(&asking);
            return Ok(Some(None));
        }
        let (original, mut earlier) =
            if let Some(dispatch) = stop.unlisted_dispatch(&asking).filter(|_| stop.records_check_ci()) {
                let mut first = beside_first.cloned();
                let mut seen = on.early.map(Early::subscribe);
                let discovering = self.find_dispatched_run(
                    &asking,
                    request.commit,
                    earlier.clone(),
                    dispatch,
                    Some((on.lookup_failed, part)),
                    stop,
                );
                let run = tokio::select! {
                    biased;
                    () = stop.told() => return Ok(None),
                    () = first_fails(first.as_mut()) => None,
                    () = called_off(seen.as_mut().map(|seen| (seen, part))) => None,
                    run = discovering => {
                        let Some(run) = run.inspect_err(|_| note_dispatch_lookup_failure(Some(on.lookup_failed)))?
                        else {
                            return Ok(None);
                        };
                        Some(run)
                    }
                };
                let run = if let Some(run) = run {
                    run
                } else {
                    // The existing verdict still uses runs that ended and cancels listed runs that are active.
                    // An unlisted run is left in the journal for any later check that still needs it.
                    let listed = match earlier {
                        Some(listed) => Ok(Some(listed)),
                        None => self
                            .runs_for(workflow, &asking.call, Duration::ZERO, Seeking::Asked, stop)
                            .await
                            .map(|listed| listed.map(|(runs, _, _)| runs)),
                    };
                    let listed = match listed {
                        Ok(Some(listed)) => listed,
                        Ok(None) => return Ok(None),
                        Err(why) => {
                            stop.note_cancel_lookup_failed(&asking, &why.why);
                            return Ok(Some(None));
                        }
                    };
                    match Self::recent_dispatch(&asking, request.commit, listed, stop) {
                        Ok(Some(run)) => run,
                        Ok(None) => {
                            note_unlisted_cancellation(&asking, stop);
                            return Ok(Some(None));
                        }
                        Err(why) => {
                            stop.note_cancel_lookup_failed(&asking, &why.why);
                            return Ok(Some(None));
                        }
                    }
                };
                if stop.was_told() {
                    return Ok(None);
                }
                self.keep_confirmation(&asking, run.id, stop)
                    .await
                    .inspect_err(|_| note_dispatch_lookup_failure(Some(on.lookup_failed)))?;
                let runner = Self::dispatched_runner(&asking, &full.runners, &run, stop);
                if let Some(early) = on.early {
                    early.send_modify(|reds| {
                        if reds.discovering.remove(&part) && run.completed {
                            reds.listed_ended.insert(part);
                        }
                    });
                }
                (runner, Some(vec![run]))
            } else {
                let lookup = on.off() || matches!(placement, FullPlacement::NewDispatches(_)) && rerun_on.is_none();
                let earlier = if earlier.is_none() && lookup {
                    let Some((runs, _, _)) = self
                        .runs_for(workflow, &asking.call, Duration::ZERO, Seeking::Earlier, stop)
                        .await?
                    else {
                        return Ok(None);
                    };
                    Some(runs)
                } else {
                    earlier
                };
                let original = match rerun_on {
                    Some((runner, _)) => (!runner.is_empty()).then(|| runner.to_string()),
                    None => earlier.as_ref().and_then(|runs| {
                        let run = runs.iter().filter(|run| !run.cancelled()).min_by_key(|run| run.id)?;
                        Self::dispatched_runner(&asking, &full.runners, run, stop)
                    }),
                };
                (original, earlier)
            };
        // A run asked for in the moment before the commit is seen to fail is cancelled at its first look.
        if on.off() && earlier.iter().flatten().all(|run| run.cancelled()) {
            return Ok(Some(None));
        }
        let on_original = original
            .as_deref()
            .filter(|&runner| !matches!(placement, FullPlacement::Shared(placed) if runner == placed.machine()))
            .map(|runner| self.config.machines.place_found(runner));
        let without_runner = original.is_none()
            && (rerun_on.is_some()
                || (stop.records_check_ci() || on.off()) && earlier.iter().flatten().any(|run| !run.cancelled()));
        let placed = match (without_runner, on_original.as_ref(), placement) {
            (true, _, _) => None,
            (false, Some(placed), _) | (false, None, FullPlacement::Shared(placed)) => Some(placed),
            (false, None, FullPlacement::NewDispatches(fresh)) => {
                let part = (!matches!(request.runs, Runs::Main)).then_some(part);
                let mut first = beside_first.cloned();
                let mut seen = on.early.map(Early::subscribe);
                let placing = fresh.get_or_try_init(|| async {
                    self.place_anew(&full.runners, Vec::new(), part, stop)
                        .await
                        .map(|pick| pick.map(|pick| pick.placed))
                });
                tokio::select! {
                    biased;
                    () = dispatch_lookup_failed(Some(on.lookup_failed), Some(on.part)) => return Ok(Some(None)),
                    () = first_fails(first.as_mut()) => return Ok(Some(None)),
                    () = called_off(seen.as_mut().map(|seen| (seen, on.part))) => return Ok(Some(None)),
                    placed = placing => match placed? {
                        Some(placed) => Some(placed),
                        None => return Ok(None),
                    },
                }
            }
        };
        let rerun = rerun_on.map(|(_, rerun)| rerun);
        let dispatch = request.full_workflow(workflow);
        // A job run again in its run is given no inputs: the run has the ones it was asked for with.
        let mut inputs = if let Some(placed) = placed.filter(|_| rerun.is_none()) {
            // The kind of the run is a formal check, a main reading, a search step or a precheck. A job run again in its
            // run is given no inputs, so it keeps the kind of the run it reruns.
            let asked = FullRun {
                workflow,
                commit: request.commit,
                call: &asking.call,
                runner: placed.machine(),
                work: dispatch.work,
                lot_input: request.lot_input,
                kind: dispatch.runs.kind(),
            };
            full_inputs(full, &asked, stop)?
        } else {
            Vec::new()
        };
        let call = if let Some(wire) = self.prepare_check_call(
            &asking,
            (dispatch.runs.source(true), request.again),
            &full.call_input,
            &mut inputs,
            stop,
        )? {
            earlier = Some(Vec::new());
            wire
        } else {
            asking.call.clone()
        };
        let plan = Plan {
            workflow,
            results: &full.results,
            inputs: Inputs::Fixed(inputs),
            call,
            limit,
            runner: placed.map(Placed::machine),
            // default: a run without an identified runner has no placement to report.
            why: placed.map_or(Why::Found, Placed::why),
            placed,
            measures: false,
            beside: None,
            earlier,
            // A reading of main's head may go on beside the check's own runs, whose places these are.
            part: (!matches!(request.runs, Runs::Main)).then_some(part),
            notes: None,
            lookup: Some((on.lookup_failed, part)),
            beside_first,
            early: on.early,
            rerun,
            names_no_test: false,
            found_only: request.again == 0 && matches!(request.runs, Runs::Precheck) && stop.found_only(),
            first_attempt_only: on.first_attempt_only,
        };
        let dispatched = EarlyRun {
            workflow: workflow.into(),
            call: plan.call.clone(),
        };
        match self.execute(&plan, request.commit, stop, &Junit).await? {
            None if !stop.was_told() && stop.prefix_call_retired(&asking) => Ok(Some(None)),
            None if !stop.was_told() && on.off() => Ok(Some(None)),
            None if !stop.was_told() && stop.dispatch_retired(&dispatched) => {
                let call = self.full_call(full, request, workflow, stop);
                Box::pin(self.run_full(on, request, None, None, &call, stop)).await
            }
            ran => Ok(ran.map(Some)),
        }
    }

    /// Looks for the ordinary request before letting an early verdict call off a new dispatch.
    async fn settle_replacement(
        &self,
        on: Wait<'_>,
        request: Request<'_>,
        main: &str,
        stop: &Stop,
    ) -> Result<Option<Option<Settled>>, Failed> {
        let call = self.full_call(on.full, request, on.workflow, stop);
        let part = on.part;
        if let Some(early) = on.early {
            early.send_modify(|reds| {
                reds.abandon_prefix(part);
                // Hold the early verdict until the opening scan of the replacement is complete.
                reds.listed_ended.insert(part);
            });
        }
        let asking = EarlyRun {
            workflow: on.workflow.into(),
            call: call.clone(),
        };
        let pending = stop.records_check_ci() && stop.awaits_listing(&asking);
        let earlier = if pending {
            None
        } else {
            let Some((runs, _, _)) = self
                .runs_for(on.workflow, &call, Duration::ZERO, Seeking::Earlier, stop)
                .await?
            else {
                return Ok(None);
            };
            Some(runs)
        };
        if let Some(early) = on.early {
            early.send_modify(|reds| {
                if !earlier.iter().flatten().any(|run| run.completed && !run.cancelled()) {
                    reds.listed_ended.remove(&part);
                }
                if pending {
                    reds.discovering.insert(part);
                }
            });
            if !pending && earlier.iter().flatten().all(Run::cancelled) {
                let mut seen = early.subscribe();
                let mut first = on.beside_first.cloned();
                tokio::select! {
                    biased;
                    () = stop.told() => return Ok(None),
                    () = dispatch_lookup_failed(Some(on.lookup_failed), Some(part)) => return Ok(Some(None)),
                    () = first_fails(first.as_mut()) => return Ok(Some(None)),
                    // default: the sender outlives the waits, and a closed one leaves nothing to wait for.
                    _ = seen.wait_for(|reds| reds.broken || reds.may_ask(part)) => {}
                }
                if early.borrow().broken {
                    return Ok(Some(None));
                }
            }
        }
        Box::pin(self.settle(on, request, main, earlier, None, &call, stop)).await
    }

    /// The verdict of the check before a merge on the commit, pushed already, which holds the head of main `main`: the
    /// project's full workflows run on it, each once, and judged by what they uploaded and by their jobs. A workflow
    /// whose run had a job that did not pass with no failed test of its own to explain it is run again once, as soon as
    /// that run has ended ([`GitHub::execute_full`]), and the run again is judged in place of the first: a job that
    /// passes there is said maybe flaky, and one that does not pass fails the commit, unless the workflow fails on main's
    /// head as well, nothing else failing the commit ([`GitHub::workflows_on_main`]). It failed where a test failed,
    /// where a job did not pass (in the run judged), or where a run uploaded no JUnit the engine can read, said as
    /// `run_tests` says what a run found, of what did not pass; but where tests failed and nothing else did, they are
    /// run again ([`GitHub::again`]), as are the tests new to the project that passed and took longer than the limit
    /// the project declares for one test ([`Slow`]), which are run again though nothing failed. Where the tests passed,
    /// how long the tests main already has took is judged as well, by the history of the machine each ran on
    /// ([`slower`]); where they took longer by it, the full workflows are run again once on the same commit and
    /// machine ([`GitHub::again_for_time`]) and the run again is judged whole in place of the first, a commit that took
    /// longer by it in both runs failing. None where it was told to stop. The verdict comes with the runs of the full
    /// workflows it was judged by ([`Judgment`]), which the record of a check that passed is made of.
    ///
    /// Where the project runs some checks first ([`CiFull::first_checks`]), the fast workflow runs them beside the full
    /// workflows, and the verdict is as [`GitHub::judge_first`] gives it; where the fast workflow cannot run them, the
    /// full workflows alone judge the commit, and a note says why.
    pub(super) async fn judge_full(
        &self,
        request: Request<'_>,
        main: &str,
        stop: &Stop,
    ) -> Result<Option<Judgment>, Failed> {
        let given = request.given;
        let full = match self.full_role(given.ci.as_ref())? {
            Ok(full) => full,
            Err(refused) => return Err(self.check_refused(refused, given)?),
        };
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let mut not_run = None;
        if !full.first_checks.is_empty() {
            let named = Named {
                checks: full.first_checks.clone(),
                ..Named::default()
            };
            match self.fast_role(given.ci.as_ref(), &named)? {
                Ok(fast) => return self.judge_first(full, fast, &named, request, main, stop).await,
                // The first checks only save time, so without their machine the check goes on with the full workflows.
                Err(refused) => not_run = Some(fill(&check.first_checks_not_run, &[("why", refused.why())])),
            }
        }
        let Some(came) = self
            .run_checks(full, full, request, main, None, Vec::new(), None, stop)
            .await?
        else {
            return Ok(None);
        };
        let judged = match came {
            Came::Sure(judged) => Some(*judged),
            Came::Ran(ran) => {
                let ran = Full::of(&full.workflows, ran);
                self.judge_ran(full, request, main, ran, None, stop).await?
            }
        };
        let Some(mut judged) = judged else {
            return Ok(None);
        };
        judged.verdict.notes.extend(not_run);
        Ok(Some(judged))
    }

    /// The verdict of the check before a merge where the fast workflow runs the checks the project runs first on the
    /// commit, beside the full workflows: started together, the run of those checks notes each of them that fails as soon
    /// as a look at its jobs shows it, which cancels the full workflows' runs that go on ([`GitHub::execute_full`]). A
    /// round tried again reads the jobs of the run of those checks the round before asked for, before it asks for
    /// anything, so that it asks for no full workflow where one of them has failed already.
    ///
    /// Where none of them failed, the full workflows judge the commit as they do alone ([`GitHub::judge_ran`]); where
    /// any of them came to no verdict, a note says so. Where one failed, it is run again as the full workflows' failed
    /// checks are ([`GitHub::again`]): on the commit, unless its results say the same commit fails it again
    /// ([`recurs_in`]), and on main's head where it failed again, so that the commit
    /// fails, or is held where it fails on main as well. Where every one of them passed when run again, they may be
    /// flaky, and the full workflows go on from what each came to beside them and judge the commit: a run that ended by
    /// itself stands, and one cancelled beside them is asked for anew, under a call no run of the round had, the round's
    /// own and its runs again having `again` and one more. None where it was told to stop.
    async fn judge_first(
        &self,
        full: &CiFull,
        fast: &CiFast,
        named: &Named,
        request: Request<'_>,
        main: &str,
        stop: &Stop,
    ) -> Result<Option<Judgment>, Failed> {
        let commit = request.commit;
        let words = &self
            .tool()?
            .result
            .as_ref()
            .ok_or("the words of run_tests have no [result]")?;
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let first = Request {
            runs: Runs::First,
            ..request
        };
        let (red, seen) = tokio::sync::watch::channel(Vec::new());
        let lookup_failed = &Lookup::default();
        // What the round before found of the checks is read before any full workflow is asked for.
        let Some(runs) = self.fast_runs(fast, first, named, stop).await? else {
            return Ok(None);
        };
        let asking = EarlyRun {
            workflow: fast.workflow.clone(),
            call: runs.call.clone(),
        };
        // execute_fast confirms an outstanding dispatch before its jobs can signal a failure.
        if !stop.is_prefix_call(&asking)
            && !(stop.records_check_ci() && stop.awaits_listing(&asking))
            && let Some(before) = runs
                .listed
                .iter()
                .filter(|run| !run.cancelled())
                .min_by_key(|run| run.id)
        {
            let Some(jobs) = self.jobs_of(before.id, Duration::ZERO, stop).await? else {
                return Ok(None);
            };
            note_red(&red, &full.first_checks, &jobs);
        }
        let beside = FirstRun {
            part: full.workflows.len(),
            runs,
            notes: Notes {
                checks: &full.first_checks,
                red: &red,
                lookup_failed,
            },
        };
        // The runs started early that the full runs' waits follow: each wait lets go of the one it has followed, and runs
        // asked for anew are not told of it.
        let followed: Vec<EarlyRun> = (full.workflows.iter())
            .filter_map(|workflow| stop.follows(workflow))
            .collect();
        let (first_ran, full_ran) = tokio::join!(
            self.execute_fast(fast, first, named, None, Some(beside), stop),
            self.run_checks(
                full,
                full,
                request,
                main,
                Some(BesideFirst {
                    red: &seen,
                    lookup_failed
                }),
                Vec::new(),
                None,
                stop
            ),
        );
        if stop.was_told() {
            return Ok(None);
        }
        let first_part = full.workflows.len();
        let next = Lookup::default();
        let deferred = lookup_failed.progress().full.take();
        let full_failed = full_ran.is_err();
        let Some(mut full_ran) = (match full_ran {
            Ok(came) => came,
            Err(failure) => {
                let Some(deferred) = deferred else {
                    return Err(failure);
                };
                if lookup_failed.progress().decisive || !red.borrow().is_empty() || deferred.failed.is_empty() {
                    return Err(failure);
                }
                if !self.recover_full_misses(lookup_failed, &deferred, &next, stop).await? {
                    return Ok(None);
                }
                Some(Came::Ran(deferred.ran))
            }
        }) else {
            return Ok(None);
        };
        let first_interrupted = lookup_failed.progress().interrupted.contains(&first_part);
        let first_again = match &first_ran {
            Ok(first) => first.is_none() && first_interrupted && full_failed,
            Err(failure) => {
                if lookup_failed.progress().missing.contains_key(&first_part)
                    && let Came::Sure(judged) = full_ran
                {
                    return Ok(Some(*judged));
                }
                let Some(miss) = lookup_failed.late(first_part) else {
                    return Err(failure.clone());
                };
                if !self.read_late_dispatch(&miss, stop).await? {
                    return Ok(None);
                }
                true
            }
        };
        if first_interrupted
            && full_failed
            && let Came::Ran(from) = full_ran
        {
            let Some(recovered) = self
                .finish_recovered_full(full, full, request, main, from, None, &next, stop)
                .await?
            else {
                return Ok(None);
            };
            if let Came::Sure(judged) = recovered {
                return Ok(Some(*judged));
            }
            full_ran = recovered;
        }
        let first_ran = if first_again {
            let Some(runs) = self.fast_runs(fast, first, named, stop).await? else {
                return Ok(None);
            };
            let resumed = FirstRun {
                part: first_part,
                runs,
                notes: Notes {
                    checks: &full.first_checks,
                    red: &red,
                    lookup_failed: &next,
                },
            };
            self.execute_fast(fast, first, named, None, Some(resumed), stop).await?
        } else {
            first_ran?
        };
        let Some(first_ran) = first_ran else {
            return Ok(None);
        };

        if !first_interrupted
            && (first_again || full_failed)
            && red.borrow().is_empty()
            && let Came::Ran(from) = full_ran
        {
            next.progress().completing = lookup_failed.progress().interrupted.clone();
            let Some(recovered) = self
                .finish_recovered_full(full, full, request, main, from, None, &next, stop)
                .await?
            else {
                return Ok(None);
            };
            full_ran = recovered;
        }
        let named_checks = |names: &[String]| {
            let named: Vec<String> = (names.iter())
                .map(|name| fill(&check.check_named, &[("check", name)]))
                .collect();
            named.join(&check.tests_between)
        };
        // Where the commit failed by full workflows, that verdict stands, beside what a check run first may add to it: one
        // may have failed while the commit was judged.
        let (full_ran, sure) = match full_ran {
            Came::Sure(mut judged) => {
                if red.borrow().is_empty() {
                    judged.verdict.notes.extend(step_machine_notes(words, &first_ran));
                    return Ok(Some(*judged));
                }
                (Vec::new(), Some(*judged))
            }
            Came::Ran(ran) => (ran, None),
        };
        let urls: Vec<&str> = first_ran.iter().map(|one| one.run.url.as_str()).collect();
        let urls = urls.join(", ");
        let failed = red.borrow().clone();
        if failed.is_empty() {
            let ran = Full::of(&full.workflows, full_ran);
            let Some(mut judged) = self.judge_ran(full, request, main, ran, None, stop).await? else {
                return Ok(None);
            };
            let unjudged: Vec<String> = (full.first_checks.iter())
                .filter(|name| check_came(&first_ran, name) != CheckCame::Passed)
                .cloned()
                .collect();
            if first_again && !unjudged.is_empty() && judged.verdict.failed.is_none() && judged.verdict.held.is_none() {
                return Err(Failed::refused(format!(
                    "{} on {commit} did not supply its required checks after dispatch recovery: {}.",
                    fast.workflow,
                    named_checks(&unjudged)
                )));
            }
            if !unjudged.is_empty() {
                let checks = named_checks(&unjudged);
                let slots = [("checks", checks.as_str()), ("commit", commit), ("url", &urls)];
                judged.verdict.notes.push(fill(&check.first_checks_not_judged, &slots));
            }
            judged.verdict.notes.extend(step_machine_notes(words, &first_ran));
            return Ok(Some(judged));
        }
        let (run, checks) = (
            said(words, &Role::Fast, commit, &first_ran, named, None, None),
            named_checks(&failed),
        );
        let opening = [("checks", checks.as_str()), ("commit", commit), ("run", &run)];
        // A first check whose failure recurs has failed for good on this commit, and is not run again on it; each other
        // one that failed is.
        let recurring = failed
            .iter()
            .filter(|check| recurs_in(&first_ran, check))
            .cloned()
            .collect();
        let failing = Failing {
            full,
            first: Some(fill(&check.first_checks_red, &opening)),
            tests: Vec::new(),
            checks: failed,
            urls,
            of_first: true,
            recurring,
            reported: BTreeMap::new(),
        };
        // What failed is judged by its run again alone: no test of the full workflows' is a candidate for its time.
        let slow = Slow {
            limit: 0,
            candidates: Vec::new(),
        };
        let Some(again) = self.again(request, main, failing, &slow, words, stop).await? else {
            return Ok(None);
        };
        if let Some(mut judged) = sure {
            if again.failed.is_some() {
                judged.verdict.part = both_parts(judged.verdict.part.take(), again.part);
            }
            for said in again.failed.into_iter().chain(again.held) {
                let of_full = judged.verdict.failed.get_or_insert_default();
                of_full.push_str("\n\n");
                of_full.push_str(&said);
            }
            judged.verdict.notes.extend(again.flaky.iter().cloned());
            judged.verdict.notes.extend(again.notes);
            judged.verdict.observations.extend(again.flaky);
            judged.verdict.notes.extend(step_machine_notes(words, &first_ran));
            return Ok(Some(judged));
        }
        let mut judged = match (again.failed, again.held) {
            (None, None) => {
                // The round's runs have `again` and, where run again, one more: a run asked for anew has a call of its
                // own.
                let anew = Request {
                    again: request.again + 2,
                    ..request
                };
                let recovered = {
                    let mut progress = next.progress();
                    if progress.recovering.is_empty() {
                        false
                    } else {
                        progress.original_again = Some(request.again);
                        true
                    }
                };
                let Some(came) = (if recovered {
                    Box::pin(self.finish_recovered_full(full, full, anew, main, full_ran, None, &next, stop)).await?
                } else {
                    self.run_checks(full, full, anew, main, None, full_ran, None, stop)
                        .await?
                }) else {
                    return Ok(None);
                };
                let judged = match came {
                    Came::Sure(judged) => Some(*judged),
                    Came::Ran(ran) => {
                        let ran = Full::of(&full.workflows, ran);
                        self.judge_ran(full, anew, main, ran, None, stop).await?
                    }
                };
                let Some(mut judged) = judged else {
                    return Ok(None);
                };
                // The runs cancelled for the check that failed first ran on the commit as well.
                let counted = self.note_ran_at_least(&mut judged.verdict, &full.workflows, &followed, request, stop);
                if counted.await?.is_none() {
                    return Ok(None);
                }
                judged
            }
            (failed, held) => Judgment::alone(Verdict {
                failed,
                held,
                part: again.part,
                ..Verdict::default()
            }),
        };
        judged.verdict.notes.extend(again.flaky.iter().cloned());
        judged.verdict.notes.extend(again.notes);
        judged.verdict.observations.extend(again.flaky);
        Ok(Some(judged))
    }

    /// Runs the full workflows of a check on the commit, as `run` declares them, and judges it early by those that have
    /// ended ([`GitHub::judge_early`]), `full` being the workflows the verdict is judged by. Where the commit fails by
    /// them, the runs that have shown no red are cancelled and the verdict is that judging's, a note naming the
    /// workflows with no result; a workflow that showed red while the commit was judged is waited for, and the commit
    /// judged once more, so that the verdict holds its failure too. Where that judging does not fail the commit, the
    /// first verdict stands. None where it was told to stop.
    #[allow(clippy::too_many_arguments)]
    async fn run_checks(
        &self,
        run: &CiFull,
        full: &CiFull,
        request: Request<'_>,
        main: &str,
        beside_first: Option<BesideFirst<'_>>,
        from: Vec<Option<Settled>>,
        again_for_time: Option<&ForTime>,
        stop: &Stop,
    ) -> Result<Option<Came>, Failed> {
        let local = Lookup::default();
        // default: full workflows without a first check share a lookup signal of their own.
        let lookup = beside_first.map(|first| first.lookup_failed).unwrap_or(&local);
        let result = self
            .run_checks_wave(
                run,
                full,
                request,
                main,
                beside_first,
                from,
                again_for_time,
                lookup,
                stop,
            )
            .await;
        if beside_first.is_some() || stop.was_told() {
            return result;
        }
        let Err(failure) = result else {
            return result;
        };
        let deferred = {
            let mut progress = lookup.progress();
            if progress.decisive {
                return Err(failure);
            }
            progress.full.take()
        };
        let Some(deferred) = deferred else {
            return Err(failure);
        };
        let next = Lookup::default();
        if !self.recover_full_misses(lookup, &deferred, &next, stop).await? {
            return Ok(None);
        }
        self.finish_recovered_full(run, full, request, main, deferred.ran, again_for_time, &next, stop)
            .await
    }

    async fn recover_full_misses(
        &self,
        lookup: &Lookup,
        deferred: &DeferredFull,
        next: &Lookup,
        stop: &Stop,
    ) -> Result<bool, Failed> {
        for (part, failure) in &deferred.failed {
            let Some(miss) = lookup.late(*part) else {
                return Err(failure.clone());
            };
            if !self.read_late_dispatch(&miss, stop).await? {
                return Ok(false);
            }
            next.progress().recovering.insert(*part);
        }
        next.progress().completing = lookup.progress().interrupted.clone();
        Ok(true)
    }

    async fn read_late_dispatch(&self, miss: &DispatchMiss, stop: &Stop) -> Result<bool, Failed> {
        if stop.was_told() {
            return Ok(false);
        }
        if stop.dispatch_run(&miss.asking).is_some() {
            return Ok(true);
        }
        if !stop.awaits_listing(&miss.asking) {
            return Err(miss.failure.clone());
        }
        let Some(run) = self
            .dated_dispatch(&miss.asking, &miss.commit, miss.since, None, stop)
            .await?
        else {
            return Ok(false);
        };
        if stop.was_told() {
            return Ok(false);
        }
        self.keep_confirmation(&miss.asking, run.id, stop).await?;
        Ok(!stop.was_told())
    }

    #[allow(clippy::too_many_arguments)]
    async fn finish_recovered_full(
        &self,
        run: &CiFull,
        full: &CiFull,
        request: Request<'_>,
        main: &str,
        from: Vec<Option<Settled>>,
        again_for_time: Option<&ForTime>,
        lookup: &Lookup,
        stop: &Stop,
    ) -> Result<Option<Came>, Failed> {
        let came = self
            .run_checks_wave(run, full, request, main, None, from, again_for_time, lookup, stop)
            .await?;
        if let Some(Came::Ran(ran)) = &came {
            Self::require_full(run, request.commit, ran)?;
        }
        Ok(came)
    }

    fn require_full(run: &CiFull, commit: &str, ran: &[Option<Settled>]) -> Result<(), Failed> {
        if let Some((_, workflow)) = run
            .workflows
            .iter()
            .enumerate()
            .find(|(part, _)| !ran.get(*part).and_then(Option::as_ref).is_some_and(|one| one.whole))
        {
            return Err(Failed::refused(format!(
                "{workflow} on {commit} did not supply its required result after dispatch recovery."
            )));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn run_checks_wave<'a>(
        &'a self,
        run: &'a CiFull,
        full: &'a CiFull,
        request: Request<'a>,
        main: &'a str,
        beside_first: Option<BesideFirst<'a>>,
        from: Vec<Option<Settled>>,
        again_for_time: Option<&'a ForTime>,
        lookup: &'a Lookup,
        stop: &'a Stop,
    ) -> impl Future<Output = Result<Option<Came>, Failed>> + 'a {
        // The enclosing lot check can wait on several groups at once. Keep each group's async state on the heap.
        Box::pin(async move {
            let early = Early::default();
            let count = run.workflows.len();
            // The runs started early that the waits follow, which each wait lets go of once it has followed one.
            let followed: Vec<EarlyRun> = (run.workflows.iter())
                .filter_map(|workflow| stop.follows(workflow))
                .collect();
            let running = self.collect_full(run, request, main, beside_first, Some(&early), from, lookup, stop);
            let judging = async {
                let judged = self
                    .judge_early(
                        full,
                        request,
                        main,
                        beside_first.map(|first| first.red),
                        again_for_time,
                        (&early, count, lookup),
                        stop,
                    )
                    .await;
                early.send_modify(|reds| match &judged {
                    Ok(_) => reds.judged = true,
                    // default: the fault is what the round says, once the runs not held back have ended.
                    Err(_) => reds.broken = true,
                });
                judged
            };
            let running = async {
                let ran = running.await;
                // Every wait has ended, those never begun included.
                early.send_modify(|reds| reds.finished.extend(0..count));
                ran
            };
            let (ran, judged) = tokio::join!(running, judging);
            let ran = if matches!(&judged, Ok(Some(_))) {
                let mut progress = lookup.progress();
                progress.decisive = true;
                match (ran, &progress.full) {
                    // default: a decisive failure settles the check without the workflows whose dispatches are still missing.
                    (Err(_), Some(deferred)) if progress.only_misses(deferred) => Ok(Some(deferred.ran.clone())),
                    (ran, _) => ran,
                }
            } else {
                ran
            };
            let Some(mut ran) = ran? else {
                return Ok(None);
            };
            let Some((mut judged, red)) = judged? else {
                return Ok(Some(Came::Ran(ran)));
            };
            let mut unjudged = Vec::new();
            let mut ended: Vec<(&String, u64)> = Vec::new();
            for (part, one) in ran.iter_mut().enumerate() {
                // Cancelled for this verdict, or by a check run first that failed meanwhile: either way it has no result.
                if one.as_ref().is_none_or(|one| one.adopted().cut == Cut::CalledOff) {
                    *one = None;
                    unjudged.push(run.workflows[part].as_str());
                }
                if let Some(took) = one.as_ref().and_then(|one| run_span(one.adopted())) {
                    ended.push((&run.workflows[part], took));
                }
            }
            let now: BTreeSet<usize> = (ran.iter().enumerate())
                .filter(|(_, one)| one.as_ref().is_some_and(|one| one.adopted().red()))
                .map(|(part, _)| part)
                .collect();
            if now != red {
                let ran = Full::of(&full.workflows, ran);
                let Some(again) = self.judge_ran(full, request, main, ran, again_for_time, stop).await? else {
                    return Ok(None);
                };
                // A commit found failed stays failed: a test that passes on a later run again is flaky, and a workflow
                // cancelled for that failure came to no result, so no later judging passes or holds the commit.
                if again.verdict.failed.is_some() {
                    judged = again;
                } else {
                    self.add_new(&mut judged.verdict, again.verdict)?;
                }
            }
            // A run that ended after the early judging looked, and was not cancelled, has its own time.
            for (workflow, took) in ended {
                judged.verdict.took.entry(workflow.clone()).or_insert(took);
            }
            let counted = self.note_ran_at_least(&mut judged.verdict, &run.workflows, &followed, request, stop);
            if counted.await?.is_none() {
                return Ok(None);
            }
            if !unjudged.is_empty() {
                let check = (self.config.check.as_ref())
                    .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
                let named: Vec<String> = (unjudged.iter())
                    .map(|workflow| fill(&check.check_named, &[("check", workflow)]))
                    .collect();
                let slots = [
                    ("commit", request.commit),
                    ("workflows", &named.join(&check.tests_between)),
                ];
                judged.verdict.notes.push(fill(&check.called_off, &slots));
            }
            Ok(Some(Came::Sure(Box::new(judged))))
        })
    }

    /// Keeps in `verdict`, for each of the workflows it holds no time of, how long a run of it on the request's commit had
    /// run ([`GitHub::ran_at_least`]), where that is longer than what it holds. None where it was told to stop.
    async fn note_ran_at_least(
        &self,
        verdict: &mut Verdict,
        workflows: &[String],
        followed: &[EarlyRun],
        request: Request<'_>,
        stop: &Stop,
    ) -> Result<Option<()>, Failed> {
        for workflow in workflows {
            if verdict.took.contains_key(workflow) {
                continue;
            }
            let Some(ran) = self.ran_at_least(workflow, followed, request, stop).await? else {
                return Ok(None);
            };
            if let Some(ran) = ran {
                let longest = verdict.ran_at_least.entry(workflow.clone()).or_insert(ran);
                *longest = (*longest).max(ran);
            }
        }
        Ok(Some(()))
    }

    /// How long the longest of the workflow's runs on the request's commit had run, in milliseconds: those of the
    /// check's own call and of the run started early that the round followed (`followed`), cancelled ones included, read
    /// from the list of runs, so that a round given again reads the same. A run that goes on has run since it was made.
    /// None within where no such run is listed; none where it was told to stop.
    async fn ran_at_least(
        &self,
        workflow: &str,
        followed: &[EarlyRun],
        request: Request<'_>,
        stop: &Stop,
    ) -> Result<Option<Option<u64>>, Failed> {
        let own = if let Some(ci) = &request.given.ci {
            self.full_call(&ci.full, request, workflow, stop)
        } else {
            self.call(request, workflow)
        };
        let early = followed.iter().filter(|early| early.workflow == workflow);
        let mut longest = None;
        for call in std::iter::once(&own).chain(early.map(|early| &early.call)) {
            let asking = EarlyRun {
                workflow: workflow.into(),
                call: call.clone(),
            };
            if stop.records_check_ci() && stop.awaits_listing(&asking) {
                continue;
            }
            let found = self.runs_for(workflow, call, Duration::ZERO, Seeking::Earlier, stop);
            let Some((runs, _, _)) = found.await? else {
                return Ok(None);
            };
            for run in runs {
                let ran = match run.completed {
                    true => run.took.or(run.cancelled_after).map(|seconds| seconds * 1000),
                    false => Some(self.config.machines.now()?.0.saturating_sub(run.created)),
                };
                longest = longest.max(ran);
            }
        }
        Ok(Some(longest))
    }

    /// Adds to `verdict` what a later judging of the same runs and more says and it does not yet: each note and
    /// observation once, the later list of the other jobs, which holds the earlier's, in that one's place.
    fn add_new(&self, verdict: &mut Verdict, later: Verdict) -> Result<(), Failed> {
        let words = &(self.tool()?.result.as_ref()).ok_or("the words of run_tests have no [result]")?;
        let opening = words.verdict_jobs.split_once("{jobs}").map(|(opening, _)| opening);
        let lists_jobs = |note: &String| opening.is_some_and(|opening| note.starts_with(opening));
        if later.notes.iter().any(lists_jobs) {
            verdict.notes.retain(|note| !lists_jobs(note));
        }
        for note in later.notes {
            if !verdict.notes.contains(&note) {
                verdict.notes.push(note);
            }
        }
        for said in later.observations {
            if !verdict.observations.contains(&said) {
                verdict.observations.push(said);
            }
        }
        Ok(())
    }

    /// Judges the commit while full workflows of it still run: each time there is something to judge early
    /// ([`Reds::due`]), by all that have ended, as [`GitHub::judge_ran`] judges. Where the commit fails, the runs of the
    /// workflows that have shown no red are called off, and that verdict is given with the places of the red workflows it
    /// was judged by. None where every wait ended first (as where every run had ended before the waits began, so that the
    /// commit is judged once, by all of them), where a check the project runs first failed, which judges the commit its
    /// own way, or where it was told to stop.
    #[allow(clippy::too_many_arguments)]
    async fn judge_early(
        &self,
        full: &CiFull,
        request: Request<'_>,
        main: &str,
        beside_first: Option<&FirstRedSeen>,
        again_for_time: Option<&ForTime>,
        (early, count, lookup): (&Early, usize, &Lookup),
        stop: &Stop,
    ) -> Result<Option<(Judgment, BTreeSet<usize>)>, Failed> {
        let mut seen = early.subscribe();
        loop {
            let settled: Vec<Option<Settled>> = {
                // default: a closed channel means the waits are over, with nothing left to judge early.
                let Ok(reds) = seen.wait_for(|reds| reds.finished.len() == count || reds.due()).await else {
                    return Ok(None);
                };
                if reds.finished.len() == count && (!reds.due() || lookup.progress().missing.is_empty()) {
                    return Ok(None);
                }
                // At a discovery miss, the last workflow may already supply a failure that settles the check.
                (0..count).map(|part| reds.settled.get(&part).cloned()).collect()
            };
            if beside_first.is_some_and(|red| !red.borrow().is_empty()) {
                return Ok(None);
            }
            let red: BTreeSet<usize> = (settled.iter().enumerate())
                .filter(|(_, one)| one.as_ref().is_some_and(|one| one.adopted().red()))
                .map(|(part, _)| part)
                .collect();
            let ran = Full::of(&full.workflows, settled);
            let Some(judged) = self.judge_ran(full, request, main, ran, again_for_time, stop).await? else {
                return Ok(None);
            };
            if judged.verdict.failed.is_some() {
                early.send_modify(|reds| {
                    reds.called_off = (0..count)
                        .filter(|part| !reds.shown.contains(part) && !reds.finished.contains(part))
                        .collect();
                });
                return Ok(Some((judged, red)));
            }
            early.send_modify(|reds| reds.unsure = red);
        }
    }

    /// The verdict of the check before a merge on what the full workflows came to, as [`GitHub::judge_full`] says it;
    /// none where it was told to stop. `again_for_time` is none for the first run of the full workflows on the commit:
    /// where its tests that passed were past the history of their machine and nothing else failed, the full workflows
    /// are run again once on the same commit and on the machine that was past it ([`GitHub::again_for_time`]), and the
    /// run again is judged in its place. It is the first run's, and what it says of that, where this is that run again.
    async fn judge_ran(
        &self,
        full: &CiFull,
        request: Request<'_>,
        main: &str,
        ran: Full,
        again_for_time: Option<&ForTime>,
        stop: &Stop,
    ) -> Result<Option<Judgment>, Failed> {
        let (commit, named) = (request.commit, Named::default());
        let given = request.given;
        let role = Role::Full;
        let Full {
            workflows,
            ran,
            reran,
            summing,
        } = ran;
        // The runs this verdict is judged by, which a verdict of the run again for time says of that run again instead.
        let runs = adopted(&workflows, &ran);
        let words = &self
            .tool()?
            .result
            .as_ref()
            .ok_or("the words of run_tests have no [result]")?;
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let red = ran.iter().any(|one| match &one.results {
            Ok(run) => run.cases.iter().any(|c| c.outcome == results::Outcome::Failed) || one.jobs.iter().any(red_job),
            // default: results that could not be read count as red, so the check fails and says so rather than passing.
            Err(_) => true,
        });
        let urls: Vec<&str> = ran.iter().map(|r| r.run.url.as_str()).collect();
        // What failed is said above with its jobs that did not pass; the note gives each other job, so that no job is
        // told twice and, where the check passed, every job is.
        let others: Vec<String> = (ran.iter().flat_map(|r| &r.jobs))
            .filter(|j| !red_job(j))
            .map(|j| job_line(words, j))
            .collect();
        let notes = if others.is_empty() {
            Vec::new()
        } else {
            vec![fill(&words.verdict_jobs, &[("jobs", &others.join("\n  "))])]
        };
        let mut verdict = Verdict {
            by: Some(fill(&words.verdict_by, &[("urls", &urls.join(", "))])),
            notes,
            ..Verdict::default()
        };
        // A job that did not pass with no failed test to explain it, and passed when its workflow was run again, may be
        // flaky: said among the notes and observed, whatever else the commit comes to.
        let flaky = flaky_jobs(check, commit, &reran);
        verdict.notes.extend(flaky.iter().cloned());
        verdict.observations = flaky;
        verdict.budgets = budgets_of(check, &ran);
        verdict.took = took(&workflows, &ran);
        let slow = match given.ci.as_ref().and_then(Ci::test_limit_millis) {
            Some(limit) => Slow {
                limit,
                candidates: slow_new(&ran, limit, stop, main),
            },
            // No limit is declared, so no test is judged for its time, and the limit is never read.
            None => Slow {
                limit: 0,
                candidates: Vec::new(),
            },
        };
        // How long the tests main already has took is judged by the history of the machine each ran on, where the tests
        // passed; a commit that fails by it fails whatever the new tests came to, and says both.
        let mut by_history = None;
        if !red {
            let readings: Vec<Reading> = (workflows.iter().zip(&ran))
                .map(|(workflow, one)| reading(one, Source::Full, workflow, request, &Self::fast_checks(given), None))
                .collect();
            let merge = Merge::of_runs(request.work, None, readings.iter());
            let judged = slower(stop.merged_suites(), &merge);
            if judged != Judged::default() {
                let (failed, notes) = by_time(check, stop.merged_suites().samples, &judged);
                verdict.notes.extend(notes);
                by_history = failed;
            }
            // The whole check of the works before a lot's first failing one is not run again for time
            // ([`Host::complete`]): past the history it has failed, and nothing more is asked for.
            if by_history.is_some() && request.reads.is_some() {
                verdict.part = Some(Part::Whole);
                verdict.failed = by_history;
                return Ok(Some(Judgment { verdict, runs }));
            }
            if by_history.is_some() && again_for_time.is_none() {
                let first = ForTime {
                    first: urls.join(", "),
                    machines: judged.slower.iter().map(|slower| slower.machine.clone()).collect(),
                    flaky: verdict.observations.clone(),
                };
                return self.again_for_time(full, request, main, first, stop).await;
            }
            match (&mut by_history, again_for_time) {
                (Some(history), Some(first)) => {
                    let opening = fill(&check.slower_still, &[("first", first.first.as_str())]);
                    *history = format!("{opening}\n\n{history}");
                }
                (None, Some(first)) => verdict.notes.push(fill(
                    &check.slower_passed_again,
                    &[
                        ("machine", &first.machines.join(", ")),
                        ("first", first.first.as_str()),
                        ("again", &urls.join(", ")),
                    ],
                )),
                (_, None) => {}
            }
        }
        if !red && slow.candidates.is_empty() {
            // The time of the tests main has is judged on the whole check alone.
            verdict.part = by_history.as_ref().map(|_| Part::Whole);
            verdict.failed = by_history;
            return Ok(Some(Judgment { verdict, runs }));
        }
        // What the full workflows found, then what a workflow found again that was run again and did not pass again.
        let first = red.then(|| {
            let found = said(words, &role, commit, &ran, &named, None, None);
            let again = reran
                .iter()
                .filter(|reran| reran.still)
                .map(|reran| whole_again(check, commit, reran));
            std::iter::once(found).chain(again).collect::<Vec<_>>().join("\n\n")
        });
        let (tests, checks) = if red {
            let accounted = self.accounted(given, main, &summing).await;
            let Some(failed) = failed_alone(&ran, &accounted, &Self::fast_checks(given)) else {
                let red_full = RedFull {
                    workflows: &workflows,
                    ran: &ran,
                    reran: &reran,
                    first,
                };
                let Some(on_main) = self
                    .workflows_on_main(full, request, main, red_full, words, stop)
                    .await?
                else {
                    return Ok(None);
                };
                verdict.failed = on_main.failed;
                verdict.held = on_main.held;
                verdict.part = on_main.part;
                verdict.notes.extend(unconfirmed(check, &slow));
                return Ok(Some(Judgment { verdict, runs }));
            };
            failed
        } else {
            (Vec::new(), Vec::new())
        };
        let reported = (tests.iter())
            .map(|test| {
                let says_failed = |one: &Ran| {
                    let rows = judged(std::slice::from_ref(one), std::slice::from_ref(test));
                    rows.iter().flatten().any(|row| row.became == Became::Failed)
                };
                let by = (workflows.iter().zip(&ran))
                    .filter(|(_, one)| says_failed(one))
                    .map(|(workflow, _)| workflow.clone())
                    .collect();
                (test.clone(), by)
            })
            .collect();
        let failing = Failing {
            full,
            first,
            tests,
            checks,
            urls: urls.join(", "),
            of_first: false,
            recurring: Vec::new(),
            reported,
        };
        let Some(again) = self.again(request, main, failing, &slow, words, stop).await? else {
            return Ok(None);
        };
        match by_history {
            // The commit fails by its own change whatever the new tests came to, and says all it found: a test too slow
            // on main's head as well does not hold it.
            Some(history) => {
                let said: Vec<String> = [history].into_iter().chain(again.failed).chain(again.held).collect();
                verdict.failed = Some(said.join("\n\n"));
                verdict.part = Some(Part::Whole);
            }
            None => {
                verdict.failed = again.failed;
                verdict.held = again.held;
                verdict.part = again.part;
            }
        }
        verdict.notes.extend(again.flaky.iter().cloned());
        verdict.notes.extend(again.notes);
        verdict.observations.extend(again.flaky);
        Ok(Some(Judgment { verdict, runs }))
    }

    /// The verdict of the check before a merge where the tests that passed in the full workflows' first run on the
    /// commit were past the history of their machine and nothing else failed: the full workflows are run again, once, on
    /// the same commit and only on the machines that were past it, so that the second reading is judged by the same
    /// history; where none of those machines is one the declaration names (a machine of the host's, named by its results
    /// alone), the workflows are placed as any run is. The run again has a call of its own, above the job reruns' and
    /// the run asked for anew's, so that a round tried again reads it and asks for no other, and the commit is judged by
    /// it alone, whole, as [`GitHub::judge_ran`] says. None where it was told to stop.
    async fn again_for_time(
        &self,
        full: &CiFull,
        request: Request<'_>,
        main: &str,
        first: ForTime,
        stop: &Stop,
    ) -> Result<Option<Judgment>, Failed> {
        let mut pinned = full.clone();
        pinned.runners.retain(|runner| first.machines.contains(runner));
        if pinned.runners.is_empty() {
            pinned.runners = full.runners.clone();
        }
        let again = Request {
            again: request.again + TIME_AGAIN,
            ..request
        };
        // The run again is judged by the function that asked for it, which a future cannot hold inside itself unboxed.
        let running = Box::pin(self.run_checks(&pinned, full, again, main, None, Vec::new(), Some(&first), stop));
        let Some(came) = running.await? else {
            return Ok(None);
        };
        let judged = match came {
            Came::Sure(judged) => Some(*judged),
            Came::Ran(ran) => {
                let ran = Full::of(&full.workflows, ran);
                Box::pin(self.judge_ran(full, again, main, ran, Some(&first), stop)).await?
            }
        };
        let Some(mut judged) = judged else {
            return Ok(None);
        };
        // What the first run's jobs said stands, before what the run again says.
        let said: Vec<String> = (first.flaky.iter())
            .filter(|said| !judged.verdict.observations.contains(said))
            .cloned()
            .collect();
        judged.verdict.notes.splice(0..0, said.iter().cloned());
        judged.verdict.observations.splice(0..0, said);
        Ok(Some(judged))
    }

    /// Runs again by the fast workflow the tests and the checks run by name the full workflows failed, they alone having
    /// failed, and the tests new to the project that took longer than its limit there ([`Slow`]). A check of
    /// [`Failing::recurring`] is not run on the commit, and has failed again as it stands. What failed again
    /// runs on the head of `main` where no reading on that head is known from the records or from other works waiting
    /// on the same head ([`GitHub::flight`]). A failed test the run again skips is run there by the full workflows that
    /// reported it, since a fast run would skip it there too. A test or check that failed and then passed on the commit is said to be
    /// possibly flaky.
    ///
    /// A test new to the project that took longer than the limit again is run once more, on the commit, and one that
    /// took longer in all three runs is too slow; one that took the limit or less in either is not, and nothing more is
    /// said of it. A test that failed in a run again fails as one the full workflows failed. What failed again, and what
    /// is too slow, is then run on the head of main, where what failed again fails as before. A test that is too slow is
    /// read there as it was on the commit: it is run again there where it took longer than the limit, and once more where
    /// it took longer in that, and one that took longer in all three runs there is already slow there, however it reached
    /// main: the change did not make it slow, a note says so, and it neither fails nor holds the commit, its third reading
    /// there marked over the line, which makes main red. One that failed in any reading there is red on main; one that took
    /// the limit or less in any, or that main's head does not have, is made slow by the change.
    ///
    /// Where everything that failed again passed there and every test that is too slow is already slow there, the commit
    /// passes; where everything that failed again, and every test that is too slow and not already slow there, is red
    /// on main, the commit is held, its change not being what fails it; and otherwise it failed, said as the full
    /// workflows found it, then as each run again found it. A run
    /// again that judged nothing, as one whose results cannot be read, and tests or checks that could not be run again,
    /// not run, not built or, for a new test, skipped on the commit, fail the commit as the full workflows found it and as that run found
    /// it, which says why; such a test is not said to have failed again, and a test too slow to be judged is said not to
    /// be judged yet. None where it was told to stop.
    async fn again(
        &self,
        request: Request<'_>,
        main: &str,
        failing: Failing<'_>,
        slow: &Slow,
        words: &ResultWords,
        stop: &Stop,
    ) -> Result<Option<Again>, Failed> {
        let Failing {
            full,
            first,
            tests,
            checks,
            urls,
            of_first,
            recurring,
            reported,
        } = failing;
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let ci = request.given.ci.as_ref();
        // The tests run again: those that failed, then the candidates that are not among them, each name once.
        let mut names = tests.clone();
        for candidate in &slow.candidates {
            if !names.contains(&candidate.name) {
                names.push(candidate.name.clone());
            }
        }
        let named = Named {
            tests: names.clone(),
            checks,
            ..Named::default()
        };
        // What is said of the candidates where the commit fails before they are judged.
        let not_judged = unconfirmed(check, slow);
        let early = |said: Vec<String>, flaky: Vec<String>| Again {
            flaky,
            notes: not_judged.clone(),
            ..Again::failed(said)
        };
        let fast = match self.fast_role(ci, &named)? {
            Ok(fast) => fast,
            // What failed would be judged without the rerun, so the whole check waits for the machine.
            Err(Unrunnable::NoRunner(why)) => return Err(Failed::held(why, Obstacle::NoRunner, None)),
            Err(Unrunnable::Why(why)) => {
                let said = lead(&first, vec![fill(&check.again_not_run, &[("why", &why)])]);
                return Ok(Some(early(said, Vec::new())));
            }
        };
        let role = Role::Fast;
        let commit = request.commit;
        let judging = Judging {
            limit: slow.limit,
            tests: &slow.candidates,
        };
        let section = |word: &str, head: &str, ran: &[Ran], named: &Named| {
            let run = said(words, &role, head, ran, named, None, None);
            let slots = [("main", self.project.main.as_str()), ("head", head), ("run", &run)];
            fill(word, &slots)
        };
        // The reading that completes the three readings over the limit is the one that is marked ([`Judging`]): the first
        // run again is none.
        let on_the_commit = Named {
            checks: (named.checks.iter())
                .filter(|check| !recurring.contains(check))
                .cloned()
                .collect(),
            ..named.clone()
        };
        let none = on_the_commit.tests.is_empty() && on_the_commit.checks.is_empty();
        let (on_commit, again_on_commit) = if none {
            (Vec::new(), Vec::new())
        } else {
            let asked = self
                .execute_fast(fast, request, &on_the_commit, None, None, stop)
                .await?;
            let Some(on_commit) = asked else {
                return Ok(None);
            };
            let said = section(&check.again_on_commit, commit, &on_commit, &on_the_commit);
            (on_commit, vec![said])
        };
        let mut again_on_commit = again_on_commit;
        let rows = if none {
            Some(Vec::new())
        } else {
            judged(&on_commit, &names)
        };
        let Some(rows) = rows else {
            return Ok(Some(early(lead(&first, again_on_commit.clone()), Vec::new())));
        };
        let again_url: Vec<&str> = on_commit.iter().map(|r| r.run.url.as_str()).collect();
        let again_url = again_url.join(", ");
        let came: Vec<(&str, CheckCame)> = (named.checks.iter())
            .map(|name| match recurring.contains(name) {
                true => (name.as_str(), CheckCame::Failed),
                false => (name.as_str(), check_came(&on_commit, name)),
            })
            .collect();
        // A test that passed in the run again is flaky where it failed in the full workflows; a test that took long there
        // and passed is no flaky one.
        let flaky_tests = (rows.iter())
            .filter(|row| row.became == Became::Passed && tests.iter().any(|t| t.as_str() == row.named))
            .map(|row| {
                let slots = [
                    ("test", row.named),
                    ("commit", commit),
                    ("failed", &urls),
                    ("again", &again_url),
                ];
                fill(&check.flaky, &slots)
            });
        let flaky_checks = (came.iter())
            .filter(|(_, came)| *came == CheckCame::Passed)
            .map(|(name, _)| {
                let slots = [
                    ("check", *name),
                    ("commit", commit),
                    ("failed", &urls),
                    ("again", &again_url),
                ];
                match of_first {
                    true => fill(&check.first_checks_flaky, &slots),
                    false => fill(&check.flaky_check, &slots),
                }
            });
        let flaky: Vec<String> = flaky_tests.chain(flaky_checks).collect();
        // A failed test the run again skipped has neither passed nor failed again: what it is on main's head decides.
        let skipped: BTreeSet<String> = (rows.iter())
            .filter(|row| row.became == Became::Skipped && tests.iter().any(|t| t.as_str() == row.named))
            .map(|row| row.named.to_string())
            .collect();
        if !skipped.is_empty()
            && let Some(word) = &check.skipped_not_judged
        {
            let named: Vec<String> = (skipped.iter())
                .map(|test| fill(&check.test_named, &[("test", test)]))
                .collect();
            again_on_commit.push(fill(word, &[("tests", &named.join(&check.tests_between))]));
        }
        let mut red_tests: Vec<String> = (rows.iter())
            .filter(|row| row.became == Became::Failed || skipped.contains(row.named))
            .map(|row| row.named.to_string())
            .collect();
        let red_checks: Vec<String> = (came.iter())
            .filter(|(_, came)| *came == CheckCame::Failed)
            .map(|(name, _)| name.to_string())
            .collect();
        // A test the run again did not run or could not build, a new test it skipped, and a check it did not run, was not
        // run again, and has not failed again: the commit fails as the run again found it, which says what became of it,
        // and nothing is run on main.
        let not_run_again = (rows.iter())
            .any(|row| !matches!(row.became, Became::Passed | Became::Failed) && !skipped.contains(row.named))
            || came.iter().any(|(_, came)| *came == CheckCame::NotRun);
        // Each candidate that took longer than the limit in the run again as well, with its times so far.
        let mut over: Vec<(&Candidate, Vec<u64>)> = Vec::new();
        let mut unjudged = false;
        for candidate in &slow.candidates {
            match judge_candidate(&rows, candidate, slow.limit) {
                Reread::Over(millis) => over.push((candidate, vec![candidate.millis, millis])),
                Reread::Unjudged => unjudged = true,
                Reread::Under | Reread::Failed => {}
            }
        }
        if not_run_again || unjudged {
            return Ok(Some(early(lead(&first, again_on_commit.clone()), flaky)));
        }
        let mut confirmed: Vec<(&Candidate, Vec<u64>)> = Vec::new();
        if !over.is_empty() {
            let mut again_names: Vec<String> = Vec::new();
            for (candidate, _) in &over {
                if !again_names.contains(&candidate.name) {
                    again_names.push(candidate.name.clone());
                }
            }
            let second_named = Named {
                tests: again_names.clone(),
                ..Named::default()
            };
            let second = Request {
                again: request.again + 1,
                ..request
            };
            let Some(on_commit_again) = self
                .execute_fast(fast, second, &second_named, Some(&judging), None, stop)
                .await?
            else {
                return Ok(None);
            };
            let Some(rows_again) = judged(&on_commit_again, &again_names) else {
                return Ok(Some(early(lead(&first, again_on_commit.clone()), flaky)));
            };
            // A test of a name run again that failed, the candidate's own or another unit's of its name, is a failed test.
            for row in rows_again.iter().filter(|row| row.became == Became::Failed) {
                if !red_tests.iter().any(|name| name == row.named) {
                    red_tests.push(row.named.to_string());
                }
            }
            for (candidate, mut seen) in over {
                match judge_candidate(&rows_again, candidate, slow.limit) {
                    Reread::Over(millis) => {
                        seen.push(millis);
                        confirmed.push((candidate, seen));
                    }
                    Reread::Unjudged => unjudged = true,
                    Reread::Under | Reread::Failed => {}
                }
            }
            if unjudged {
                return Ok(Some(early(lead(&first, again_on_commit.clone()), flaky)));
            }
        }
        if red_tests.is_empty() && red_checks.is_empty() && confirmed.is_empty() {
            return Ok(Some(Again {
                flaky,
                ..Again::default()
            }));
        }
        let line = seconds(slow.limit);
        let too_slow_of = |confirmed: &[&(&Candidate, Vec<u64>)]| -> Vec<String> {
            (confirmed.iter())
                .map(|(candidate, seen)| {
                    let times: Vec<String> = seen.iter().map(|millis| seconds(*millis)).collect();
                    let slots = [
                        ("test", candidate.name.as_str()),
                        ("times", &times.join(", ")),
                        ("line", &line),
                    ];
                    fill(&check.too_slow, &slots)
                })
                .collect()
        };
        let slow_ones: Vec<Candidate> = confirmed.iter().map(|(candidate, _)| (*candidate).clone()).collect();
        // What failed again is read on main's head once for every check that waits on it: this one waits its turn, and
        // finds what the one before it read. A test that is too slow is read on main's head by this check alone.
        let flight = self.flight(main);
        let mut seen = tokio::select! {
            held = flight.lock() => held,
            () = stop.told() => return Ok(None),
        };
        let known = stop.known_on(main);
        let unknown_tests: Vec<String> = (red_tests.iter())
            .filter(|name| failed_there(&seen, known, name, true).is_none())
            .cloned()
            .collect();
        let unknown_checks: Vec<String> = (red_checks.iter())
            .filter(|name| failed_there(&seen, known, name, false).is_none())
            .cloned()
            .collect();
        // The fast run on main's head would skip a test the run again skipped: the full workflows run it there.
        let (unknown_skipped, mut main_tests): (Vec<String>, Vec<String>) =
            (unknown_tests.iter().cloned()).partition(|name| skipped.contains(name));
        for candidate in &slow_ones {
            if !main_tests.contains(&candidate.name) {
                main_tests.push(candidate.name.clone());
            }
        }
        let mut again_on_main: Vec<String> = Vec::new();
        // What each test that is too slow came to on main's head, in the order of `confirmed`: none where it passed within
        // the limit there or the head has no test of its unit and name.
        let mut on_main_head: Vec<Option<SlowThere>> = vec![None; confirmed.len()];
        if !main_tests.is_empty() || !unknown_checks.is_empty() {
            let at_main = |again: u32| Request {
                work: request.work,
                commit: main,
                asking: request.asking,
                again,
                runs: Runs::Own,
                given: request.given,
                lot_input: None,
                reads: None,
            };
            let named_main = Named {
                tests: main_tests.clone(),
                checks: unknown_checks.clone(),
                ..Named::default()
            };
            let Some(on_main) = self
                .execute_fast(fast, at_main(0), &named_main, None, None, stop)
                .await?
            else {
                return Ok(None);
            };
            let said_main = section(&check.again_on_main, main, &on_main, &named_main);
            let came_main: Vec<(&String, CheckCame)> = (unknown_checks.iter())
                .map(|name| (name, check_came(&on_main, name)))
                .collect();
            let rows_main = judged(&on_main, &main_tests);
            // As in a step of a lot's search, only a test that failed or passed there, or that the head does not have, is
            // judged: one skipped, stopped, not started or in a unit not built says nothing of whether main fails it.
            let judges = |row: &results::Row<'_>| {
                matches!(row.became, Became::Failed | Became::Passed | Became::NotRun)
                    || !unknown_tests.iter().any(|name| name == row.named)
            };
            let Some(rows_main) = rows_main
                .filter(|rows| rows.iter().all(judges))
                .filter(|_| came_main.iter().all(|(_, came)| *came != CheckCame::NotRun))
            else {
                let mut failures = lead(&first, [again_on_commit.clone(), vec![said_main]].concat());
                failures.extend(too_slow_of(&confirmed.iter().collect::<Vec<_>>()));
                return Ok(Some(Again {
                    flaky,
                    ..Again::failed(failures)
                }));
            };
            for row in &rows_main {
                if unknown_tests.iter().any(|name| name == row.named) {
                    seen.tests.insert(row.named.to_string(), row.became == Became::Failed);
                }
            }
            for (name, came) in &came_main {
                seen.checks.insert((*name).clone(), *came == CheckCame::Failed);
            }
            again_on_main.push(said_main);
            // A test that is too slow is red on main's head where it failed there, and already slow there where it passed
            // and took longer than the limit there in three readings, as it did on the commit: the first reading is the
            // run above, and each test over the limit in it is read again, and again once more where it is over in that.
            // One that failed in any reading is red there, and one that took the limit or less in any, or that the head
            // does not have, is none of them. Only the third reading is marked over the line ([`Judging`]).
            let mut over_there: Vec<usize> = Vec::new();
            for (at, (candidate, _)) in confirmed.iter().enumerate() {
                match slow_there(&rows_main, candidate, slow.limit) {
                    Some(SlowThere::Over) => over_there.push(at),
                    there => on_main_head[at] = there,
                }
            }
            for reading in 1..=2u32 {
                if over_there.is_empty() {
                    break;
                }
                let still: Vec<Candidate> = over_there.iter().map(|&at| confirmed[at].0.clone()).collect();
                let mut again_names: Vec<String> = Vec::new();
                for candidate in &still {
                    if !again_names.contains(&candidate.name) {
                        again_names.push(candidate.name.clone());
                    }
                }
                let named_again = Named {
                    tests: again_names.clone(),
                    ..Named::default()
                };
                let marking = Judging {
                    limit: slow.limit,
                    tests: &still,
                };
                let Some(on_again) = self
                    .execute_fast(
                        fast,
                        at_main(reading),
                        &named_again,
                        (reading == 2).then_some(&marking),
                        None,
                        stop,
                    )
                    .await?
                else {
                    return Ok(None);
                };
                again_on_main.push(section(&check.again_on_main, main, &on_again, &named_again));
                let Some(rows_again) = judged(&on_again, &again_names) else {
                    let mut failures = lead(&first, again_on_commit.clone());
                    failures.extend(again_on_main);
                    failures.extend(too_slow_of(&confirmed.iter().collect::<Vec<_>>()));
                    return Ok(Some(Again {
                        flaky,
                        ..Again::failed(failures)
                    }));
                };
                let mut next = Vec::new();
                for at in over_there {
                    match slow_there(&rows_again, confirmed[at].0, slow.limit) {
                        Some(SlowThere::Over) => next.push(at),
                        there => on_main_head[at] = there,
                    }
                }
                over_there = next;
            }
            for at in over_there {
                on_main_head[at] = Some(SlowThere::Over);
            }
        }
        if !unknown_skipped.is_empty() {
            let workflows: Vec<String> = (full.workflows.iter())
                .filter(|workflow| unknown_skipped.iter().any(|test| reported[test].contains(workflow)))
                .cloned()
                .collect();
            let Some((ran_main, said_main)) = self
                .full_on_main(full, workflows, request, main, words, &mut seen, stop)
                .await?
            else {
                return Ok(None);
            };
            again_on_main.push(said_main);
            let mut unjudged = false;
            for name in &unknown_skipped {
                match failed_in_full(name, &reported[name], &ran_main) {
                    Some(failed) => {
                        seen.tests.insert(name.clone(), failed);
                    }
                    None => unjudged = true,
                }
            }
            if unjudged {
                let mut failures = lead(&first, again_on_commit.clone());
                failures.extend(again_on_main);
                failures.extend(too_slow_of(&confirmed.iter().collect::<Vec<_>>()));
                return Ok(Some(Again {
                    flaky,
                    ..Again::failed(failures)
                }));
            }
        }
        let filled = |word: &str, items: &[(bool, &str)]| {
            let named: Vec<String> = (items.iter())
                .map(|(is_check, name)| match *is_check {
                    true => fill(&check.check_named, &[("check", *name)]),
                    false => fill(&check.test_named, &[("test", *name)]),
                })
                .collect();
            let items = named.join(&check.tests_between);
            fill(word, &[("main", &self.project.main), ("head", main), ("tests", &items)])
        };
        // A test or a check that failed again and did not fail on main, passing there or not run there, as a test the
        // change adds, is no red of main's: it fails the commit. So is a test that is too slow and took the limit or less
        // on main's head, or that the head does not have: the change made it slow. A test that is too slow and took longer
        // than the limit on main's head too is already slow there, however it reached main: its time is main's, which the
        // red of main says, and it neither fails nor holds the commit. One that failed there is red on main.
        let mut here: Vec<(bool, &str)> = Vec::new();
        let mut also: Vec<(bool, &str)> = Vec::new();
        for (is_check, names) in [(false, &red_tests), (true, &red_checks)] {
            for name in names {
                match failed_there(&seen, known, name, !is_check) == Some(true) {
                    true => also.push((is_check, name.as_str())),
                    false => here.push((is_check, name.as_str())),
                }
            }
        }
        let slow_of = |came: Option<SlowThere>| -> Vec<&(&Candidate, Vec<u64>)> {
            (confirmed.iter().zip(&on_main_head))
                .filter(|(_, there)| **there == came)
                .map(|(confirmed, _)| confirmed)
                .collect()
        };
        // Each of these tests by its name, as `filled` names tests.
        fn names_of<'a>(slow: &[&(&'a Candidate, Vec<u64>)]) -> Vec<(bool, &'a str)> {
            slow.iter()
                .map(|(candidate, _)| (false, candidate.name.as_str()))
                .collect()
        }
        let (slow_here, slow_failed, slow_also) = (
            slow_of(None),
            slow_of(Some(SlowThere::Failed)),
            slow_of(Some(SlowThere::Over)),
        );
        let notes: Vec<String> = match slow_also.is_empty() {
            true => Vec::new(),
            false => vec![filled(&check.slow_on_main_too, &names_of(&slow_also))],
        };
        if here.is_empty() && slow_here.is_empty() {
            if also.is_empty() && slow_failed.is_empty() {
                return Ok(Some(Again {
                    flaky,
                    notes,
                    ..Again::default()
                }));
            }
            let mut held = Vec::new();
            if !also.is_empty() {
                held.push(filled(&check.on_main_too, &also));
            }
            if !slow_failed.is_empty() {
                held.push(filled(&check.slow_failed_on_main, &names_of(&slow_failed)));
            }
            held.extend(lead(&first, again_on_commit.clone()));
            held.extend(again_on_main);
            held.extend(too_slow_of(&slow_failed));
            return Ok(Some(Again {
                held: Some(held.join("\n\n")),
                flaky,
                notes,
                ..Again::default()
            }));
        }
        // What failed by the change alone is what a search of a lot judges on the commits before ([`Verdict::part`]).
        let part = Part::Named {
            tests: (here.iter())
                .filter(|(is_check, _)| !is_check)
                .map(|(_, name)| name.to_string())
                .collect(),
            checks: (here.iter())
                .filter(|(is_check, _)| *is_check)
                .map(|(_, name)| name.to_string())
                .collect(),
            new_tests: (slow_here.iter())
                .map(|(candidate, seen)| NewTest {
                    unit: candidate.unit.clone(),
                    name: candidate.name.clone(),
                    millis: seen.clone(),
                    limit: slow.limit,
                })
                .collect(),
        };
        let mut failures = lead(&first, again_on_commit.clone());
        failures.extend(again_on_main);
        failures.extend(too_slow_of(&slow_here));
        failures.extend(too_slow_of(&slow_failed));
        // What failed on main as well is said so, that what the change did not make is not looked for in the change.
        for (word, items) in [
            (&check.only_here, &here),
            (&check.slow_only_here, &names_of(&slow_here)),
            (&check.on_main_too, &also),
            (&check.slow_failed_on_main, &names_of(&slow_failed)),
        ] {
            if !items.is_empty() {
                failures.push(filled(word, items));
            }
        }
        Ok(Some(Again {
            flaky,
            notes,
            part: Some(part),
            ..Again::failed(failures)
        }))
    }

    /// The verdict on a commit that something else than tests and checks alone failed in the full workflows
    /// ([`failed_alone`]), as [`GitHub::judge_ran`] gives it. Each workflow that failed only by jobs nothing of its own
    /// explains, and did not pass again when run again, with no failed test and no unit not built, may fail as main's
    /// head fails it: it is read on the head of main `main`, from what this process read there ([`GitHub::flight`]),
    /// else from the records the round was given, else by running it there once, kept as such ([`Runs::Main`]), the
    /// checks of the works that wait on the head reading it once. The commit is held where every workflow that failed it
    /// is such a one and did not pass on main's head either; otherwise it fails, and the part of the check that fails it
    /// is every workflow that failed it but those ([`Part::Workflows`]). Where a run's results could not be read, what
    /// failed is not told apart, and the commit fails by the whole check. None where it was told to stop.
    async fn workflows_on_main(
        &self,
        full: &CiFull,
        request: Request<'_>,
        main: &str,
        red: RedFull<'_>,
        words: &ResultWords,
        stop: &Stop,
    ) -> Result<Option<OnMainFull>, Failed> {
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let RedFull {
            workflows,
            ran,
            reran,
            first,
        } = red;
        let failing: Vec<&str> = (workflows.iter().zip(ran))
            .filter(|(_, one)| one.jobs.iter().any(red_job) || failed_case(one))
            .map(|(workflow, _)| workflow.as_str())
            .collect();
        // Where a run's results could not be read, or no workflow is found red, what failed is not told apart, and a search
        // judges the whole check.
        if failing.is_empty() || ran.iter().any(|one| one.results.is_err()) {
            return Ok(Some(OnMainFull {
                part: first.as_ref().map(|_| Part::Whole),
                failed: first,
                held: None,
            }));
        }
        let unbuilt = |one: &Ran| (one.results.as_ref()).is_ok_and(|run| !run.unbuilt.is_empty());
        let may: Vec<&str> = (workflows.iter().zip(ran))
            .filter(|(workflow, one)| {
                (reran.iter()).any(|reran| &reran.workflow == *workflow && reran.still)
                    && !failed_case(one)
                    && !unbuilt(one)
            })
            .map(|(workflow, _)| workflow.as_str())
            .collect();
        let mut on_main = None;
        let mut also: Vec<&str> = Vec::new();
        if !may.is_empty() {
            let flight = self.flight(main);
            let mut seen = tokio::select! {
                held = flight.lock() => held,
                () = stop.told() => return Ok(None),
            };
            let known = stop.known_on(main);
            let unknown: Vec<String> = (may.iter())
                .filter(|workflow| workflow_failed_there(&seen, known, workflow).is_none())
                .map(|workflow| workflow.to_string())
                .collect();
            if !unknown.is_empty() {
                let Some((_, said_main)) = self
                    .full_on_main(full, unknown, request, main, words, &mut seen, stop)
                    .await?
                else {
                    return Ok(None);
                };
                on_main = Some(said_main);
            }
            also = (may.iter().copied())
                .filter(|workflow| workflow_failed_there(&seen, known, workflow) == Some(true))
                .collect();
        }
        let here: Vec<String> = (failing.iter())
            .filter(|workflow| !also.contains(workflow))
            .map(|workflow| workflow.to_string())
            .collect();
        let named: Vec<String> = (also.iter())
            .map(|workflow| fill(&check.check_named, &[("check", *workflow)]))
            .collect();
        let slots = [
            ("main", self.project.main.as_str()),
            ("head", main),
            ("workflows", &named.join(&check.tests_between)),
        ];
        let too = (!also.is_empty()).then(|| fill(&check.workflow_on_main_too, &slots));
        if here.is_empty() {
            let held: Vec<String> = too.into_iter().chain(first).chain(on_main).collect();
            return Ok(Some(OnMainFull {
                failed: None,
                held: Some(held.join("\n\n")),
                part: None,
            }));
        }
        let failed: Vec<String> = first.into_iter().chain(on_main).chain(too).collect();
        Ok(Some(OnMainFull {
            failed: Some(failed.join("\n\n")),
            held: None,
            part: Some(Part::Workflows(here)),
        }))
    }

    /// Runs these full workflows on main's head `main`, kept as such ([`Runs::Main`]), by a caller that holds the head's
    /// flight: what each came to, and what that says, in words. What each workflow came to is put in `seen`. None where
    /// it was told to stop.
    #[allow(clippy::too_many_arguments)]
    async fn full_on_main(
        &self,
        full: &CiFull,
        workflows: Vec<String>,
        request: Request<'_>,
        main: &str,
        words: &ResultWords,
        seen: &mut Seen,
        stop: &Stop,
    ) -> Result<Option<(Full, String)>, Failed> {
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let view = CiFull {
            workflows,
            ..full.clone()
        };
        let at_main = Request {
            work: request.work,
            commit: main,
            asking: request.asking,
            again: 0,
            runs: Runs::Main,
            given: request.given,
            lot_input: None,
            reads: None,
        };
        let Some(settled) = self
            .execute_full(&view, at_main, main, None, None, Vec::new(), stop)
            .await?
        else {
            return Ok(None);
        };
        let ran_main = Full::of(&view.workflows, settled);
        // A run failed where a job of it failed, and passed where none did and one passed; a run none of whose jobs came
        // to either, as one cancelled, says nothing, as the records read it (`driver::red_main`).
        for (workflow, one) in ran_main.workflows.iter().zip(&ran_main.ran) {
            let failed = (one.jobs.iter()).any(|job| matches!(job.outcome, Outcome::Failed(_)));
            let passed = (one.jobs.iter()).any(|job| job.outcome == Outcome::Passed);
            if failed || passed {
                seen.workflows.insert(workflow.clone(), failed);
            }
        }
        let run = said(words, &Role::Full, main, &ran_main.ran, &Named::default(), None, None);
        let slots = [("main", self.project.main.as_str()), ("head", main), ("run", &run)];
        Ok(Some((ran_main, fill(&check.again_on_main, &slots))))
    }

    /// The verdict of a step of the search for the first commit of a lot that fails ([`crate::host::lot_verdict`]), on a
    /// commit before the lot's last, pushed already: only `part`, what failed the last by its own change, is run on it,
    /// under runs of the search's own ([`Runs::Search`]), so that no whole check of the commit takes them for its own;
    /// the whole check where `part` is it ([`GitHub::judge_full`]). Where what failed cannot be judged on the commit, as a
    /// test skipped there or one a unit not built may hold, a check not run, or results that could not be read, the
    /// commit is judged by the whole check, and a note says why. None where it was told to stop.
    pub(super) fn judge_part<'a>(
        &'a self,
        request: Request<'a>,
        main: &'a str,
        part: &'a Part,
        stop: &'a Stop,
    ) -> impl Future<Output = Result<Option<Judgment>, Failed>> + 'a {
        // Several judgments of one lot can be live at once. Keep their wait state off the caller's stack.
        Box::pin(async move {
            let reads = stop.records_check_ci().then(|| stop.interruptible_reads());
            // default: a check without saved dispatches keeps its ordinary stop.
            let stop = reads.as_ref().unwrap_or(stop);
            let judged = self.judge_part_wait(request, main, part, stop).await;
            match stop.read_retry() {
                Some(failed) => Err(failed),
                None => judged,
            }
        })
    }

    async fn judge_part_wait(
        &self,
        request: Request<'_>,
        main: &str,
        part: &Part,
        stop: &Stop,
    ) -> Result<Option<Judgment>, Failed> {
        let searched = match part {
            Part::Whole => return self.judge_full(request, main, stop).await,
            Part::Named {
                tests,
                checks,
                new_tests,
            } => self.search_named(request, tests, checks, new_tests, stop).await?,
            Part::Workflows(workflows) => self.search_workflows(request, main, workflows, stop).await?,
            Part::BeforeTurn => return self.judge_before_turn(request, main, stop).await,
        };
        match searched {
            None => Ok(None),
            Some(Searched::Judged(verdict)) => Ok(Some(Judgment::alone(*verdict))),
            Some(Searched::Unjudged(why)) => {
                let check = (self.config.check.as_ref())
                    .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
                let Some(mut judged) = self.judge_full(request, main, stop).await? else {
                    return Ok(None);
                };
                let slots = [("commit", request.commit), ("why", why.as_str())];
                // The runs of this step are not those of a step that ran what failed alone, so no later judging of the
                // commit reads them in their place ([`Host::complete`]).
                judged.verdict.took.clear();
                judged.verdict.notes.insert(0, fill(&check.search_not_judged, &slots));
                Ok(Some(judged))
            }
        }
    }

    /// What these full workflows came to on the commit, for the agent that named them. The runs are kept as a search's,
    /// so that no check takes them for its own.
    pub(super) async fn run_whole(
        &self,
        request: Request<'_>,
        main: &str,
        workflows: Vec<String>,
        stop: &Stop,
    ) -> Result<Option<String>, Failed> {
        let given = request.given;
        let full = match self.full_role(given.ci.as_ref())? {
            Ok(full) => full,
            Err(refused) => return Err(self.check_refused(refused, given)?),
        };
        let view = CiFull {
            workflows,
            ..full.clone()
        };
        let request = Request {
            runs: Runs::Search,
            ..request
        };
        let ran = self.execute_full(&view, request, main, None, None, Vec::new(), stop);
        let Some(ran) = ran.await? else {
            return Ok(None);
        };
        let words = &self.tool()?.result;
        let words = words.as_ref().ok_or("the words of run_tests have no [result]")?;
        let ran = Full::of(&view.workflows, ran).ran;
        let named = Named::default();
        Ok(Some(said(words, &Role::Full, request.commit, &ran, &named, None, None)))
    }

    /// The verdict of these full workflows, each followed to its end whatever the others come to, so that all that fails
    /// is said at once. None where it was told to stop.
    pub(super) async fn judge_to_the_end(
        &self,
        workflows: Vec<String>,
        request: Request<'_>,
        main: &str,
        stop: &Stop,
    ) -> Result<Option<Judgment>, Failed> {
        let given = request.given;
        let full = match self.full_role(given.ci.as_ref())? {
            Ok(full) => full,
            Err(refused) => return Err(self.check_refused(refused, given)?),
        };
        let view = CiFull {
            workflows,
            first_checks: Vec::new(),
            ..full.clone()
        };
        let Some(ran) = self
            .execute_full(&view, request, main, None, None, Vec::new(), stop)
            .await?
        else {
            return Ok(None);
        };
        self.judge_ran(&view, request, main, Full::of(&view.workflows, ran), None, stop)
            .await
    }

    /// The verdict on a waiting work's commit by the full workflows of `ci.full.precheck` alone, as the whole check judges them
    /// ([`GitHub::judge_ran`]). A round told to stop cancels the runs it asked for, which nothing else would read, unless
    /// the work's check follows them ([`Stop::cancels_runs`]). As it follows them, a first run that was not asked for is
    /// not asked for, and there is no verdict.
    async fn judge_before_turn(
        &self,
        request: Request<'_>,
        main: &str,
        stop: &Stop,
    ) -> Result<Option<Judgment>, Failed> {
        // default: a project with no workflows is refused by what judges them.
        let workflows = (request.given.ci.as_ref()).map_or_else(Vec::new, |ci| ci.full.precheck.clone());
        let request = Request {
            runs: Runs::Precheck,
            ..request
        };
        let judged = self.judge_to_the_end(workflows, request, main, stop).await?;
        if judged.is_none() && stop.cancels_runs() {
            // Every run the judgment asked for, those it ran again and those on main's head included. One asked for just
            // now may not be listed yet.
            if let Err(why) = self.cancel_early(&stop.ran(), true, &Stop::never()).await {
                engine_log::say!("the runs of {} before its turn were not cancelled: {why}", request.work);
            }
        }
        Ok(judged)
    }

    /// A step of the search on the tests and the checks the fast workflow runs by name that failed the lot's last
    /// commit, and the tests new to the project that took longer than the limit there: one run of the fast workflow
    /// names them all. The commit fails where a test of them failed; where a new test of them ran, failed or passed, its
    /// work being the first of the lot that has it; and where a check of them failed. A test the commit does not have
    /// does not fail it. Anything else, a test skipped, stopped, not started or not built, or a check not run, cannot
    /// say, and the step is not judged. None where it was told to stop.
    async fn search_named(
        &self,
        request: Request<'_>,
        tests: &[String],
        checks: &[String],
        new_tests: &[NewTest],
        stop: &Stop,
    ) -> Result<Option<Searched>, Failed> {
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let words = &self
            .tool()?
            .result
            .as_ref()
            .ok_or("the words of run_tests have no [result]")?;
        let mut names = tests.to_vec();
        for new in new_tests {
            if !names.contains(&new.name) {
                names.push(new.name.clone());
            }
        }
        let named = Named {
            tests: names.clone(),
            checks: checks.to_vec(),
            ..Named::default()
        };
        let fast = match self.fast_role(request.given.ci.as_ref(), &named)? {
            Ok(fast) => fast,
            // The full workflows judge the step in its place.
            Err(refused) => return Ok(Some(Searched::Unjudged(refused.why().clone()))),
        };
        let search = Request {
            runs: Runs::Search,
            ..request
        };
        let Some(ran) = self.execute_fast(fast, search, &named, None, None, stop).await? else {
            return Ok(None);
        };
        let commit = request.commit;
        let run = said(words, &Role::Fast, commit, &ran, &named, None, None);
        let Some(rows) = judged(&ran, &names) else {
            return Ok(Some(Searched::Unjudged(run)));
        };
        let became = |name: &str| (rows.iter()).find(|row| row.named == name).map(|row| row.became);
        let mut red_tests = Vec::new();
        for name in tests {
            match became(name) {
                Some(Became::Failed) => red_tests.push(name.clone()),
                Some(Became::Passed | Became::NotRun) => {}
                _ => return Ok(Some(Searched::Unjudged(run))),
            }
        }
        // A new test is told by its unit and name: a case of another unit's test of the name says nothing of whether the
        // commit has it, and nor does a run that did not build some unit.
        let built_every_unit = matches!(
            ran.as_slice(),
            [one] if one.results.as_ref().is_ok_and(|run| run.unbuilt.is_empty())
        );
        let mut red_new = Vec::new();
        for new in new_tests {
            let own: Vec<results::Outcome> = (rows.iter())
                .filter(|row| row.named == new.name)
                .flat_map(|row| row.matched.iter())
                .filter(|case| case.test.unit == new.unit)
                .map(|case| case.outcome)
                .collect();
            let ran_it = (own.iter()).any(|o| matches!(o, results::Outcome::Passed | results::Outcome::Failed));
            if ran_it {
                red_new.push(new.clone());
                continue;
            }
            let lacks_it = own.is_empty() && (built_every_unit || became(&new.name) == Some(Became::NotRun));
            if !lacks_it {
                return Ok(Some(Searched::Unjudged(run)));
            }
        }
        let mut red_checks = Vec::new();
        for name in checks {
            match check_came(&ran, name) {
                CheckCame::Failed => red_checks.push(name.clone()),
                CheckCame::Passed => {}
                CheckCame::NotRun => return Ok(Some(Searched::Unjudged(run))),
            }
        }
        let urls: Vec<&str> = ran.iter().map(|one| one.run.url.as_str()).collect();
        let mut verdict = Verdict {
            by: Some(fill(&words.verdict_by, &[("urls", &urls.join(", "))])),
            ..Verdict::default()
        };
        if red_tests.is_empty() && red_new.is_empty() && red_checks.is_empty() {
            return Ok(Some(Searched::Judged(Box::new(verdict))));
        }
        let mut failed = vec![fill(&check.search_ran, &[("commit", commit), ("run", &run)])];
        for new in &red_new {
            let times: Vec<String> = new.millis.iter().map(|millis| seconds(*millis)).collect();
            let slots = [
                ("test", new.name.as_str()),
                ("times", &times.join(", ")),
                ("line", &seconds(new.limit)),
                ("commit", commit),
            ];
            failed.push(fill(&check.search_new_test, &slots));
        }
        verdict.failed = Some(failed.join("\n\n"));
        verdict.part = Some(Part::Named {
            tests: red_tests,
            checks: red_checks,
            new_tests: red_new,
        });
        Ok(Some(Searched::Judged(Box::new(verdict))))
    }

    /// A step of the search on the full workflows that failed the lot's last commit by its own change: those alone are
    /// run on the commit, each run again where its rule runs it again ([`GitHub::execute_full`]). The commit fails by
    /// each whose run judged has a job that did not pass or a test that failed. Where a run's results could not be read,
    /// the step is not judged. None where it was told to stop.
    async fn search_workflows(
        &self,
        request: Request<'_>,
        main: &str,
        workflows: &[String],
        stop: &Stop,
    ) -> Result<Option<Searched>, Failed> {
        let given = request.given;
        let full = match self.full_role(given.ci.as_ref())? {
            Ok(full) => full,
            Err(refused) => return Err(self.check_refused(refused, given)?),
        };
        let check = (self.config.check.as_ref())
            .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?;
        let words = &self
            .tool()?
            .result
            .as_ref()
            .ok_or("the words of run_tests have no [result]")?;
        let view = CiFull {
            workflows: workflows.to_vec(),
            ..full.clone()
        };
        let search = Request {
            runs: Runs::Search,
            ..request
        };
        let Some(settled) = self
            .execute_full(&view, search, main, None, None, Vec::new(), stop)
            .await?
        else {
            return Ok(None);
        };
        let Full {
            workflows: names,
            ran,
            reran,
            ..
        } = Full::of(&view.workflows, settled);
        let commit = request.commit;
        let run = said(words, &Role::Full, commit, &ran, &Named::default(), None, None);
        if ran.iter().any(|one| one.results.is_err()) {
            return Ok(Some(Searched::Unjudged(run)));
        }
        let red: Vec<String> = (names.iter().zip(&ran))
            .filter(|(_, one)| one.jobs.iter().any(red_job) || failed_case(one))
            .map(|(workflow, _)| workflow.clone())
            .collect();
        let urls: Vec<&str> = ran.iter().map(|one| one.run.url.as_str()).collect();
        // A job that did not pass and passed when its workflow was run again may be flaky, as the whole check says.
        let flaky = flaky_jobs(check, commit, &reran);
        let mut verdict = Verdict {
            by: Some(fill(&words.verdict_by, &[("urls", &urls.join(", "))])),
            notes: flaky.clone(),
            observations: flaky,
            took: took(&names, &ran),
            ..Verdict::default()
        };
        if red.is_empty() {
            return Ok(Some(Searched::Judged(Box::new(verdict))));
        }
        let found = fill(&check.search_ran, &[("commit", commit), ("run", &run)]);
        let again = (reran.iter())
            .filter(|reran| reran.still)
            .map(|reran| whole_again(check, commit, reran));
        verdict.failed = Some(std::iter::once(found).chain(again).collect::<Vec<_>>().join("\n\n"));
        verdict.part = Some(Part::Workflows(red));
        Ok(Some(Searched::Judged(Box::new(verdict))))
    }

    /// Waits for the run of the workflow the plan asks for, and reads what it uploaded: the run its request asked for
    /// already, before the engine started again, where one was not cancelled; or, where none was, one the workflow is
    /// dispatched for now with the plan's inputs. Of two runs of the request, the first asked for is waited for, which
    /// began first. None where it was told to stop.
    ///
    /// A run waits for a runner while GitHub says it is queued, or while it is under way and none of its jobs runs and
    /// one waits ([`waits_for_a_runner`]). A run is under way once a job of it has started, which its jobs tell: GitHub
    /// says a run queued again when a job has run and the next waits for a runner, so the jobs of a run it says is
    /// queued are read where that decides what is done, once it has waited a window, and a run seen under way once is
    /// under way after. Once it has waited as long as the CI may take to start, the engine asks GitHub whether a
    /// runner of the workflow's kind is online ([`GitHub::online_seen`]), and asks again after each further such time.
    /// Where one is, busy or not, the run waits on, said to wait for that runner, and its wait is no time it is judged
    /// by. Where none is, or it cannot be told, a run no job of which has started is cancelled where it is listed, so
    /// that it does not run later for nothing, and holds what asked ([`Failed::held`]): what stops it is no work's
    /// (GitHub, or a runner offline), and asked for again after a wait another run is asked for, which may start. A run
    /// under way is never so cancelled, since what its jobs did would be lost: it waits on, and the time it waits until
    /// a runner of its kind is online again is counted as time it ran. A run that is not complete in the time it may
    /// take is cancelled once and waited for, a time it may take at most: it is given back when GitHub has ended it,
    /// its jobs as they are then (cancelled ones say so, one that finished before the cancel took effect says how it
    /// ended), and no test's result known where the run ended cancelled; or, where GitHub has not ended it, as it
    /// stands, said so. A run is given back only once no job of it is pending or queued, or a time it may take after its
    /// jobs were first read has passed ([`GitHub::ended_jobs`]).
    ///
    /// The runs are looked at by the look every wait on the workflow shares ([`super::looks`]): the first time by one
    /// sent now, so that a run the request asked for moments before is found; then by the last one, where it is younger
    /// than [`Config::fast_poll`](super::Config::fast_poll), and the wait sleeps until that one is that old, so that the
    /// waits on a workflow look at it together, once each time. The jobs of a run that has started are looked at in the
    /// same way, and so is a run the latest runs no longer hold, by its number ([`GitHub::runs_of`]). Once the run is
    /// found, it is looked at so only near the time it is expected to end, from half the time the workflow's runs
    /// listed with it usually take ([`usual`]) after the wait began; before that, every
    /// [`Config::slow_poll`](super::Config::slow_poll). A workflow with no usual time is looked at often from the start.
    /// A run waited for long is looked at less often, in step with how long it was waited for ([`waited_poll`]). A run
    /// asked for before the engine started again is timed from the wait, which began later than the run.
    async fn execute<R: Reader>(
        &self,
        plan: &Plan<'_>,
        commit: &str,
        stop: &Stop,
        reader: &R,
    ) -> Result<Option<Ran<R::Read>>, Failed> {
        let mut run = None;
        let ran = self.wait_for(plan, commit, stop, &mut run, reader).await;
        if let Some(run) = run {
            self.looks.forget(run);
        }
        stop.part_ended(plan.part);
        ran
    }

    /// [`GitHub::execute`], which leaves in `run` the number of the run it found, so that the look at its jobs is let go
    /// however the wait ends.
    async fn wait_for<R: Reader>(
        &self,
        plan: &Plan<'_>,
        commit: &str,
        stop: &Stop,
        found: &mut Option<u64>,
        reader: &R,
    ) -> Result<Option<Ran<R::Read>>, Failed> {
        let workflow = plan.workflow;
        let main = &self.project.main;
        let said = self.run_words()?;
        let (fast, slow) = (self.config.fast_poll, self.config.slow_poll);
        let start = self.tuned().start;
        let asking = EarlyRun {
            workflow: workflow.to_string(),
            call: plan.call.clone(),
        };
        let prefix = stop.is_prefix_call(&asking);
        let missing_attempt = |run: &Run, attempt| {
            let why = format!(
                "GitHub did not show attempt {attempt} of run {} ({}) for {workflow}. \
                 The rerun request could not be confirmed. Check that attempt in GitHub before resuming.",
                run.id, run.url
            );
            if stop.records_check_ci() {
                Failed::refused(why)
            } else {
                Failed::passing(why)
            }
        };
        // The attempt a run that a job of it was asked to run again in must show before it is taken as ended: none for a run
        // asked for anew, which has only the one.
        let mut need: Option<u64> = None;
        let cancelled: Vec<u64> = if let Some(rerun) = plan.rerun {
            // The run is the one found before, and is followed by its number from the start.
            *found = Some(rerun.run);
            let Some(attempt) = self.rerun_asked(plan, rerun, commit, stop).await? else {
                return Ok(None);
            };
            stop.expect_rerun_attempt(rerun.run, attempt);
            need = Some(attempt);
            Vec::new()
        } else {
            let binding = stop.dispatch_run(&asking);
            let asked = match (&plan.earlier, &binding) {
                (Some(listed), None) => listed.clone(),
                (Some(listed), Some(bound))
                    if bound.repository.eq_ignore_ascii_case(self.api.repository())
                        && listed.len() == 1
                        && listed[0].id == bound.id
                        && unseen_rerun_attempt(&listed[0], stop).is_none() =>
                {
                    listed.clone()
                }
                _ => {
                    let Some((asked, _, _)) = self.runs_of(plan, Duration::ZERO, Seeking::Earlier, stop).await? else {
                        return Ok(None);
                    };
                    asked
                }
            };
            let asked = if stop.records_check_ci() && stop.awaits_listing(&asking) {
                let found = Self::recent_dispatch(&asking, commit, asked, stop)
                    .inspect_err(|_| note_dispatch_lookup_failure(plan.lookup.map(|(lookup, _)| lookup)))?;
                if let Some(run) = &found {
                    self.keep_confirmation(&asking, run.id, stop).await?;
                }
                found.into_iter().collect()
            } else {
                asked
            };
            // A run cancelled judged nothing, and is passed over: the request asks for another.
            let cancelled: Vec<u64> = asked
                .iter()
                .filter(|run| {
                    run.cancelled()
                        && !((prefix || stop.adopted_dispatch(&asking)) && unseen_rerun_attempt(run, stop).is_some())
                        && (!plan.first_attempt_only || run.attempt == Some(1))
                })
                .map(|run| run.id)
                .collect();
            if plan.found_only && asked.len() == cancelled.len() {
                return Ok(None);
            }
            if asked.len() == cancelled.len() && !stop.awaits_listing(&asking) {
                // The lookup can finish before the push. A stop during the rest of the push still rules out a new run.
                if stop.was_told() {
                    return Ok(None);
                }
                if stop.is_prefix_call(&asking) || stop.adopted_dispatch(&asking) {
                    if stop.adopted_dispatch(&asking) {
                        stop.retire_dispatch(&asking).await?;
                    } else {
                        stop.retire_prefix_call(&asking);
                    }
                    return Ok(None);
                }
                let runner = plan.runner.ok_or("A new dispatch needs a declared runner.")?;
                if plan.measures && runner == HOSTED && !stop.can_measure().await {
                    return Ok(None);
                }
                if !plan.measures && !self.config.machines.wait_for_recovery(runner, stop).await? {
                    return Ok(None);
                }
                // A run of this call was cancelled, as one no runner took is: where no runner is online still, asking
                // again would only be cancelled again. It costs one start of `gh` on such a retry, in place of a
                // dispatch, its looks and a cancel; a first run asks for no listing.
                if !cancelled.is_empty() && runner != HOSTED {
                    let (online, listed) = self.online_seen(runner).await;
                    if let Some(listed) = listed {
                        stop.machine(runner, OfMachine::Runners(listed));
                    }
                    if matches!(online, Online::No) {
                        let why = fill(
                            &said.no_runner_yet,
                            &[("workflow", workflow), ("commit", commit), ("runner", runner)],
                        );
                        return Err(Failed::held(why, Obstacle::NoRunner, None));
                    }
                }
                // The inputs are made last, so that the time they may hold is that of the dispatch itself.
                let inputs = plan.dispatch_inputs(|| self.config.machines.now())?;
                let Some(asked) = self
                    .dispatch_check(workflow, &plan.call, commit, runner, &inputs, None, stop)
                    .await?
                else {
                    return Ok(None);
                };
                // default: a dispatch with no failure was taken, and one that got no answer may have been.
                if !stop.records_check_ci() && asked.as_ref().map_or_else(may_have_been_taken, |()| true) {
                    stop.note_asked(workflow, &plan.call);
                }
                asked.map_err(|failed| {
                    failed.said(|why| {
                        fill(
                            &said.dispatch_refused,
                            &[
                                ("workflow", workflow),
                                ("main", main),
                                ("commit", commit),
                                ("why", &why),
                            ],
                        )
                    })
                })?;
                *found = stop.dispatch_run(&asking).map(|run| run.id);
            } else if asked.len() != cancelled.len() {
                // The run asked for before is found: it is followed by its number from here, which the latest runs may
                // not hold, and not looked for again among the runs made since the call began at each look.
                *found = (asked.iter())
                    .filter(|r| !cancelled.contains(&r.id))
                    .map(|r| r.id)
                    .min();
                if !found.is_some_and(|id| stop.listed_run_ids(workflow, &plan.call).contains(&id)) {
                    self.keep_listed(workflow, &plan.call, asked.iter().map(|run| run.id).collect(), stop)
                        .await?;
                }
            }
            cancelled
        };
        let began = tokio::time::Instant::now();
        let dispatch = if stop.records_check_ci() && found.is_none() {
            stop.unlisted_dispatch(&asking)
        } else {
            None
        };
        let discovery_deadline = match dispatch {
            Some(time) => self.discovery_deadline(time, began, start)?,
            None => began + start,
        };
        let mut waiting = Waiting::new(began);
        // default: an empty runner leaves no machine attribution on a run whose original placement is unknown.
        let runner = plan.runner.unwrap_or_default();
        let mut behind = Behind {
            stop,
            machine: runner,
            said: false,
        };
        // Whether a job of the run has started, as GitHub's word for the run or, where that is queued, its jobs said.
        let mut under_way = false;
        // When the runners of the machine were last listed for a job beside the run, and the runners said busy with one.
        let mut looked: Option<tokio::time::Instant> = None;
        let mut said_beside: BTreeSet<String> = BTreeSet::new();
        let mut runner_check_unreadable = None;
        let mut unresolved_runners = BTreeMap::new();
        let engine_only_measurement = plan.beside.is_some() && self.config.machines.is_engine_only(runner);
        let mut jobs_before = Vec::new();
        let mut active_before = false;
        let mut measurement_jobs = MeasurementJobs::default();
        // When the engine cancelled the run for taking longer than it may, and whether GitHub had not ended it a time the
        // run may take after.
        let mut cancelled_at: Option<tokio::time::Instant> = None;
        let mut unended = false;
        // Whether the engine cancelled the run as the commit failed beside it: it is then read as it ended, not as one cut
        // for its time.
        let mut called = false;
        // The measurement was cancelled, and the run with it.
        let mut dropped_run = false;
        let mut first_red = plan.beside_first.cloned();
        // default: a run with no place is no run of the check's own, and nothing judges it early.
        let (mut seen_early, part) = (plan.early.map(Early::subscribe), plan.part.unwrap_or_default());
        // From when the run is near the time it is expected to end; none until it is found, or where its workflow has
        // no usual time.
        let mut near: Option<tokio::time::Instant> = None;
        // When the time it ran or waited is next judged: a look comes then, however seldom it is looked at.
        let mut judged_at: Option<tokio::time::Instant> = None;
        let run = loop {
            let now = tokio::time::Instant::now();
            let poll = match near {
                Some(near) if now < near => slow,
                _ if judged_at.is_some_and(|at| now >= at) => fast,
                _ => waited_poll(now - began, fast, slow),
            };
            // default: no run of the call found yet means the wait asked for it just now, as the wait that found none
            // dispatches one, so it is looked for as the run just asked for; a run found before is followed by its
            // number.
            let seeking = found.map_or(Seeking::Asked, Seeking::Found);
            let Some((runs, at, usual)) = self.runs_of(plan, poll, seeking, stop).await? else {
                return Ok(None);
            };
            let ids = runs.iter().map(|run| run.id).collect();
            let mut mine = if found.is_none() && dispatch.is_some() {
                Self::recent_dispatch(&asking, commit, runs, stop)
                    .inspect_err(|_| note_dispatch_lookup_failure(plan.lookup.map(|(lookup, _)| lookup)))?
            } else {
                runs.into_iter()
                    .filter(|r| !cancelled.contains(&r.id))
                    .min_by_key(|r| r.id)
            };
            if mine.is_none()
                && found.is_none()
                && let Some(dispatch) = dispatch.filter(|_| tokio::time::Instant::now() >= discovery_deadline)
            {
                let recovery = self.recover_dispatch(&asking, commit, dispatch.at, plan.lookup, stop);
                let Some(run) = (tokio::select! {
                    biased;
                    () = stop.told() => return Ok(None),
                    () = first_fails(first_red.as_mut()) => {
                        note_unlisted_cancellation(&asking, stop);
                        return Ok(None);
                    }
                    () = called_off(seen_early.as_mut().map(|seen| (seen, part))) => {
                        note_unlisted_cancellation(&asking, stop);
                        return Ok(None);
                    }
                    recovered = recovery => recovered.inspect_err(|_| note_dispatch_lookup_failure(plan.lookup.map(|(lookup, _)| lookup)))?,
                }) else {
                    return Ok(None);
                };
                mine = Some(run);
            }
            if let Some(run) = &mine {
                if stop.awaits_listing(&asking) {
                    if dispatch.is_some() {
                        self.keep_confirmation(&asking, run.id, stop).await?;
                    } else {
                        self.keep_listed(workflow, &plan.call, ids, stop).await?;
                    }
                }
                *found = Some(run.id);
                if plan.first_attempt_only {
                    match run.attempt {
                        Some(1) => {}
                        Some(_) => {
                            stop.retire_dispatch(&asking).await?;
                            return Ok(None);
                        }
                        None => return Err(replacement_attempt(workflow, run.id)),
                    }
                }
                if stop.adopted_dispatch(&asking) {
                    let Some(attempt) = run.attempt else {
                        return Err(Failed::passing(format!(
                            "GitHub did not name the attempt of run {} for {workflow}.",
                            run.id
                        )));
                    };
                    if let Some(expected) = stop.expected_rerun_attempt(run.id)
                        && attempt < expected
                    {
                        return Err(Failed::passing(missing_attempt(run, expected).why));
                    }
                    if attempt != 1 || run.source.as_deref() != stop.check_source() {
                        stop.retire_dispatch(&asking).await?;
                        return Ok(None);
                    }
                } else if let Some(expected) = stop.dispatch_request(&asking)
                    && run.source.as_deref() != Some(expected.source.as_str())
                {
                    return Err(Failed::passing(format!(
                        "GitHub run {} for {workflow} did not name the expected workflow revision.",
                        run.id
                    )));
                }
                if prefix {
                    if let Some(attempt) = stop.unconfirmed_rerun(run.id) {
                        return Err(unconfirmed_prefix_rerun(workflow, run.id, attempt));
                    }
                    let accepted = stop.accepted_rerun_attempt(run.id);
                    if let Some(attempt) = accepted
                        && run.attempt.is_none_or(|seen| seen < attempt)
                    {
                        let until = began + start;
                        if tokio::time::Instant::now() >= until {
                            return Err(missing_attempt(run, attempt));
                        }
                        tokio::select! {
                            () = stop.told() => return Ok(None),
                            () = tokio::time::sleep_until((at + fast).min(until)) => {}
                        }
                        continue;
                    }
                    // default: an adopted run without a formal rerun is judged on the original attempt.
                    let expected = accepted.unwrap_or(1);
                    if run.attempt != Some(expected) || cancelled_at.is_none() && run.cancelled() {
                        stop.retire_prefix_call(&asking);
                        return Ok(None);
                    }
                    stop.adopt_prefix_call(&asking);
                }
                if let Some((lookup, part)) = plan.lookup {
                    lookup.observe(part, run);
                }
            }
            under_way |= mine.as_ref().is_some_and(|run| run.started);
            // A job of the run that has taken a runner is no longer counted among the machine's runners left idle.
            if under_way && let Some(placed) = plan.placed {
                placed.started();
            }
            // The jobs can show an active job while the run still says queued. Revalidate them after the runner
            // snapshot so a cached response cannot miss a runner assignment already reflected in it.
            let listing = if engine_only_measurement
                && mine.as_ref().is_some_and(|run| !run.completed)
                && active_before
                && looked.is_none_or(|at| at.elapsed() >= slow)
            {
                looked = Some(tokio::time::Instant::now());
                Some(self.runners_on(runner).await)
            } else {
                None
            };
            // The run's queued status contributes to wait accounting. Its jobs are read at every look, even while
            // it says queued. They show which jobs are active and how long the oldest queued job has waited. GitHub
            // answers unchanged at no cost where nothing changed.
            let (queued, queued_since, mut jobs) = match &mine {
                None => (false, None, Vec::new()),
                Some(run) if run.completed => (false, None, Vec::new()),
                Some(run) => {
                    let within = if listing.is_some() { Duration::ZERO } else { poll };
                    let Some(jobs) = self
                        .jobs_of(check_jobs(run, &asking, stop, plan.first_attempt_only), within, stop)
                        .await?
                    else {
                        return Ok(None);
                    };
                    (!run.started || waits_for_a_runner(&jobs), queued_since(&jobs), jobs)
                }
            };
            if let Some(notes) = plan.notes {
                note_red(notes.red, notes.checks, &jobs);
            }
            if let Some(early) = plan.early
                && jobs.iter().any(|job| matches!(job.outcome, Outcome::Failed(_)))
            {
                show(early, part);
            }
            if engine_only_measurement {
                if let Some(listing) = &listing {
                    measurement_jobs.note_runners(listing);
                }
                measurement_jobs.note_jobs(&jobs);
            }
            resolve_runner_assignments(&mut unresolved_runners, &jobs);
            let off = first_red.as_ref().is_some_and(|red| !red.borrow().is_empty())
                || (seen_early.as_ref()).is_some_and(|seen| seen.borrow().called_off.contains(&part));
            if off && mine.is_none() && found.is_none() && dispatch.is_some() {
                note_unlisted_cancellation(&asking, stop);
                return Ok(None);
            }
            let now = tokio::time::Instant::now();
            let machine_seen = if let (Some(beside), Some(listing)) = (plan.beside, listing.as_ref()) {
                let runners = match listing.beside(runner, &jobs, &jobs_before, &measurement_jobs) {
                    Ok(Some(Attribution::Checked(runners))) => {
                        beside.checked();
                        runners
                    }
                    Ok(Some(Attribution::Incomplete { runners, active_jobs })) => {
                        unresolved_runners.entry(active_jobs).or_default().extend(runners);
                        Vec::new()
                    }
                    Ok(None) => Vec::new(),
                    Err(why) => {
                        runner_check_unreadable.get_or_insert(why.why);
                        Vec::new()
                    }
                };
                listing.seen().map(|listed| {
                    if runners.iter().any(|runner| !said_beside.contains(runner)) {
                        beside.saw_beside();
                        said_beside.extend(runners.iter().cloned());
                        OfMachine::Beside { runners, listed }
                    } else {
                        OfMachine::Runners(listed)
                    }
                })
            } else {
                None
            };
            // A run on a machine a measurement holds may wait in the machine's gate, and that wait is the
            // measurement's, not the run's: it is not timed, as a wait for a runner is not.
            let measured_beside = plan.runner.is_some()
                && !plan.measures
                && !self.config.machines.is_engine_only(runner)
                && self.config.machines.held(runner);
            waiting.tick(now, queued || measured_beside);
            behind.is(measured_beside && runner != HOSTED);
            // What the machine's load is judged by is said at every look: how long a run has waited for a runner of it,
            // and, while a measurement runs on it, how long measurements have held it.
            if plan.runner.is_some() && runner != HOSTED && (queued || plan.measures) {
                // default: without runner news, the workflow's wait alone still gives the driver a look at its load.
                stop.machine(runner, machine_seen.unwrap_or(OfMachine::Beat));
            }
            // Once its run is found, the call or the act runs as it, at its link, and says the runner it waits for.
            if let Some(run) = &mine {
                let along = Along::Runs {
                    at: run.url.clone(),
                    queued_for: plan.runner.filter(|_| queued).map(|runner| Queued {
                        runner: runner.to_string(),
                        since: queued_since,
                    }),
                };
                match plan.part {
                    Some(part) => stop.say_part(part, along),
                    None => stop.say(Some(along)),
                }
            }
            // Once the run is found, it is near its end from half the workflow's usual time after the wait began.
            let near_from = mine.as_ref().and(usual).map(|usual| began + usual / 2);
            match mine {
                Some(run) if run.completed => {
                    // A rerun is not ended while GitHub still shows the earlier attempt.
                    if let Some(attempt) = need
                        && !run.attempt.is_some_and(|seen| seen >= attempt)
                    {
                        if began.elapsed() >= start {
                            return Err(missing_attempt(&run, attempt));
                        }
                    } else {
                        stop.note_cancel_ended(cancel_attempt(&run, stop));
                        if let Some(attempt) = run.attempt {
                            stop.keep_terminal_dispatch(&asking, run.id, attempt).await?;
                        }
                        break run;
                    }
                }
                // The commit failed beside the run: it is cancelled once, and waited for as one cancelled for its time is.
                Some(run) if cancelled_at.is_none() && off => {
                    if self.cancel_run(&run, workflow, &plan.call, stop).await? == Cancellation::Unowned {
                        stop.note_cancel_lookup_failed(&asking, &unowned_cancellation(workflow, run.id).why);
                        return Ok(None);
                    }
                    cancelled_at = Some(now);
                    called = true;
                }
                // The measurement was cancelled: its run is cancelled once, and waited for as one cancelled for its time.
                Some(run) if cancelled_at.is_none() && plan.measures && stop.measure_dropped().is_some() => {
                    self.api.cancel(run.id).await?.require()?;
                    cancelled_at = Some(now);
                    dropped_run = true;
                }
                // GitHub has not ended a run the engine cancelled in the time the run may take: it is given back as it
                // stands, said so.
                Some(run) if cancelled_at.is_some_and(|at| now.saturating_duration_since(at) >= plan.limit) => {
                    unended = true;
                    break run;
                }
                None if dispatch.is_none() && began.elapsed() >= start => {
                    let waited = super::span(start);
                    return Err(Failed::held(
                        fill(
                            &said.not_listed,
                            &[("workflow", workflow), ("commit", commit), ("waited", &waited)],
                        ),
                        Obstacle::Fault,
                        None,
                    ));
                }
                Some(run) if cancelled_at.is_none() && queued && waiting.due(now, start) => {
                    if !under_way && listing.is_none() {
                        let Some(latest_jobs) = self
                            .jobs_of(check_jobs(&run, &asking, stop, plan.first_attempt_only), poll, stop)
                            .await?
                        else {
                            return Ok(None);
                        };
                        jobs = latest_jobs;
                        if engine_only_measurement {
                            measurement_jobs.note_jobs(&jobs);
                            resolve_runner_assignments(&mut unresolved_runners, &jobs);
                        }
                        under_way = jobs.iter().any(|job| job.outcome.started());
                    }
                    let (online, listed) = if let Some(listing) = listing {
                        // This poll already read both lists and reported what the runner listing could tell.
                        under_way |= jobs.iter().any(|job| job.outcome.started());
                        (listing.online(), None)
                    } else if engine_only_measurement {
                        let listing = self.runners_on(runner).await;
                        // The queue check reads its runner list after the latest jobs response.
                        measurement_jobs.note_runners(&listing);
                        if let Err(why) = listing.busy_for_attribution(runner) {
                            runner_check_unreadable.get_or_insert(why.why);
                        }
                        (listing.online(), listing.seen())
                    } else if let Some(runner) = plan.runner {
                        self.online_seen(runner).await
                    } else {
                        (
                            Online::Unknown("the run's original runner could not be identified".into()),
                            None,
                        )
                    };
                    if let Some(listed) = listed {
                        stop.machine(runner, OfMachine::Runners(listed));
                    }
                    waiting.asked(now, start, matches!(online, Online::Yes));
                    // default: the message names no particular kind when the original runner is unknown.
                    let asked_of = plan.runner.unwrap_or("the requested kind");
                    let waited = super::span(waiting.waited(now));
                    // Listed at once as queued where no runner is online: given up as never started, not waited for
                    // until the run would time out.
                    let never = |text: &str, why: &str| {
                        fill(
                            text,
                            &[
                                ("workflow", workflow),
                                ("commit", commit),
                                ("waited", waited.as_str()),
                                ("url", run.url.as_str()),
                                ("runner", asked_of),
                                ("why", why),
                            ],
                        )
                    };
                    let never = match online {
                        Online::Yes => None,
                        Online::Unknown(_) if engine_only_measurement => None,
                        _ if under_way => None,
                        Online::No => Some(never(&said.no_runner, "")),
                        Online::Unknown(why) => Some(never(&said.runner_unknown, &why)),
                    };
                    if let Some(never) = never {
                        if self.cancel_run(&run, workflow, &plan.call, stop).await? == Cancellation::Unowned {
                            return Err(unowned_cancellation(workflow, run.id));
                        }
                        return Err(Failed::held(never, Obstacle::NoRunner, None));
                    }
                }
                // The run is cancelled once, and waited for: what its jobs say before the cancel takes effect is not
                // what they come to, so they are read once the run has ended ([`GitHub::ended_jobs`]).
                Some(run) if cancelled_at.is_none() && waiting.ran_for >= plan.limit => {
                    if self.cancel_run(&run, workflow, &plan.call, stop).await? == Cancellation::Unowned {
                        return Err(unowned_cancellation(workflow, run.id));
                    }
                    cancelled_at = Some(now);
                }
                _ => {}
            }
            near = near_from;
            if engine_only_measurement {
                active_before = jobs.iter().any(|job| job.outcome == Outcome::Pending);
                jobs_before = jobs;
            }
            // When the first active job appears, check for interference on a fast poll even early in a usual run.
            let first_sample_due = looked.is_none() && active_before;
            let next = match near {
                Some(near) if now < near && !first_sample_due => (at + slow).min(near),
                _ if first_sample_due => at + fast,
                _ => {
                    judged_at = waiting.judged_at(start, plan.limit);
                    let next = at + waited_poll(now - began, fast, slow);
                    // default: with nothing to judge the next look comes as the wait's length says.
                    judged_at.map_or(next, |judged| next.min(judged.max(at + fast)))
                }
            };
            let next = if dispatch.is_some() && found.is_none() {
                next.min(discovery_deadline)
            } else {
                next
            };
            tokio::select! {
                () = tokio::time::sleep_until(next) => {}
                // A commit seen to fail beside a run with cancellation outstanding is acted on at once.
                () = first_fails(first_red.as_mut().filter(|_| (found.is_some() || dispatch.is_some()) && cancelled_at.is_none())) => {}
                () = called_off(
                    seen_early.as_mut().filter(|_| (found.is_some() || dispatch.is_some()) && cancelled_at.is_none()).map(|seen| (seen, part)),
                ) => {}
                () = stop.until_dropped(), if plan.measures && found.is_some() && cancelled_at.is_none() => {}
                () = stop.told() => return Ok(None),
            }
        };
        // A run cancelled with its measurement judged nothing, and is read as one cancelled.
        let cut_short = !dropped_run && cancelled_at.is_some() && (unended || run.cancelled());
        let cut_for_time = cut_short && !called;
        // Once GitHub ends the run, its files and final jobs can be read together. Act on a red job as soon as
        // the jobs settle. Keep a download that finishes first, but never judge it before the jobs.
        let run_id = run.id;
        let download = async {
            let files = self
                .api
                .artifact(run_id, plan.results)
                .await
                .map_err(|failed| stop.retry_known_read(failed));
            match files {
                Err(failed) if failed.kind == Some(decide::run::Failure::Passing) => Err(failed),
                files => Ok(files),
            }
        };
        tokio::pin!(download);
        let mut downloaded = None;
        let attempt = check_jobs(&run, &asking, stop, plan.first_attempt_only);
        let jobs = if unended {
            self.jobs_of(attempt, Duration::ZERO, stop).await?
        } else {
            let ending = self.ended_jobs(attempt, plan.limit, fast, stop);
            tokio::pin!(ending);
            tokio::select! {
                biased;
                jobs = &mut ending => jobs?,
                files = &mut download, if !cut_for_time => {
                    downloaded = Some(files?);
                    ending.await?
                }
            }
        };
        let Some(jobs) = jobs else {
            return Ok(None);
        };
        resolve_runner_assignments(&mut unresolved_runners, &jobs);
        if let Some(notes) = plan.notes {
            note_red(notes.red, notes.checks, &jobs);
        }
        let words = self
            .tool()?
            .result
            .as_ref()
            .ok_or("the words of run_tests have no [result]")?;
        let artifact = |text: &str, why: &str| fill(text, &[("name", plan.results), ("why", why)]);
        // A run that ended cancelled by the engine for its time, or that GitHub had not ended then, found nothing: no
        // result is known. One the engine cancelled beside a check the project runs first that failed, or as called off, is read as it ended.
        let mut steps = results::Steps::default();
        let results = if cut_for_time {
            let unended = if unended { words.over_limit_unended.as_str() } else { "" };
            let limit = super::span(plan.limit);
            Err(fill(&words.over_limit, &[("limit", &limit), ("unended", unended)]))
        } else {
            let files = match downloaded {
                Some(files) => files,
                None => tokio::select! {
                    () = stop.told() => return Ok(None),
                    files = download => files?,
                },
            };
            if attempt.attempt.is_some() {
                // Artifacts are listed by run ID, so recheck the attempt after the download.
                let current = tokio::select! {
                    () = stop.told() => return Ok(None),
                    run = self.looks.run(&self.api, run.id, Duration::ZERO) => {
                        run.map_err(|failed| stop.retry_known_read(failed))?
                    },
                };
                if current.attempt != attempt.attempt {
                    if plan.first_attempt_only {
                        if current.attempt.is_none() {
                            return Err(replacement_attempt(workflow, run.id));
                        }
                        stop.retire_dispatch(&asking).await?;
                        return Ok(None);
                    }
                    if stop.adopted_dispatch(&asking) {
                        stop.retire_dispatch(&asking).await?;
                    } else {
                        stop.retire_prefix_call(&asking);
                    }
                    return Ok(None);
                }
            }
            match files {
                Ok(Some(artifacts)) => {
                    // The seconds of the steps are read whether or not the tests' results are, as a run that only linted
                    // has none of the tests'; a file of seconds that cannot be read fails the reading of the artifact, as a
                    // JUnit file does.
                    let timed = reader.seconds(&artifacts);
                    // Where the run held several artifacts of a name, the check says which was read.
                    if let Some(check) = &self.config.check {
                        for one in artifacts.iter().filter(|one| one.taken.copies > 1) {
                            let (copies, id) = (one.taken.copies.to_string(), one.taken.id.to_string());
                            let slots = [
                                ("url", run.url.as_str()),
                                ("copies", &copies),
                                ("name", &one.name),
                                ("created", &one.taken.created),
                                ("id", &id),
                            ];
                            stop.note_read(fill(&check.copy_taken, &slots));
                        }
                    }
                    let files = Artifact::into_files(artifacts);
                    // A run that names no test uploads no JUnit file for one to be missing from: where its files hold
                    // no `.xml` file, what they hold is read as it is, and no test result is missing.
                    let unnamed = plan.names_no_test && !results::holds_xml(&files);
                    // default: a run that names no test and whose reader has a result for one reads its files that way; every other run reads its files as they are.
                    let read = match unnamed.then(|| reader.read_unnamed(&files)).flatten() {
                        Some(read) => read,
                        None => reader.read(&files),
                    };
                    let read = read.map_err(|why| artifact(&said.artifact_unreadable, &why));
                    match timed {
                        Ok(found) => {
                            steps = found;
                            read
                        }
                        Err(why) => Err(artifact(&said.artifact_unreadable, &why)),
                    }
                }
                // No artifact at all: a run that names no test has no file to be missing, so its result is what no
                // files give.
                Ok(None) => match plan.names_no_test.then(|| reader.read_unnamed(&[])).flatten() {
                    Some(read) => read,
                    None => Err(artifact(&said.artifact_missing, "")),
                },
                // GitHub's limit, or its own fault, keeps the results from being read for now: not a run without
                // results.
                Err(failed) if failed.hindrance.is_some() => return Err(failed),
                Err(why) => Err(artifact(&said.artifact_not_fetched, &why.to_string())),
            }
        };
        let cut = match (cut_short, called, unended) {
            (false, _, _) => Cut::Never,
            (true, true, _) => Cut::CalledOff,
            (true, false, true) => Cut::Unended,
            (true, false, false) => Cut::OverLimit,
        };
        let read_logs = logs_to_read(cut, &jobs, reader.unexplained(&jobs, &results));
        let ends = tokio::select! {
            biased;
            () = stop.told() => return Ok(None),
            ends = self.step_ends(&jobs, &read_logs) => ends?,
        };
        let runner_check_problem = if unresolved_runners.is_empty() {
            runner_check_unreadable
        } else {
            let runners: BTreeSet<String> = unresolved_runners.into_values().flatten().collect();
            let runners = runners.into_iter().collect::<Vec<_>>().join(", ");
            let attribution = format!(
                "GitHub did not give all its job runner assignments while it listed these runners as busy ({runners})"
            );
            Some(match runner_check_unreadable {
                Some(why) => format!("{why}, and {attribution}"),
                None => attribution,
            })
        };
        let step_machine_problems = assign_step_machines(&mut steps.artifacts, &jobs, runner);
        Ok(Some(Ran {
            machine: runner.to_string(),
            why: plan.why,
            run,
            jobs,
            results,
            steps: steps
                .artifacts
                .into_iter()
                .flat_map(|artifact| artifact.steps)
                .collect(),
            step_machine_problems,
            unmatched: steps.unmatched,
            ends,
            runner_check_problem,
            cut,
        }))
    }

    /// Whether a runner of this kind is online, as the repository's runners and its organisation's say: GitHub's own
    /// machines always are; any other is, where a layer lists an online runner, busy or not, with a label equal to it,
    /// ignoring the case; it cannot be told where no layer lists one and a layer could not be read, as a token that may
    /// not read runners is refused. With it, what the lists said of how many runners of this kind are online and how
    /// many of those are busy, each runner counted once by its name however many layers list it, and the lists that
    /// could not be read, so that where there are any each count is of the lists read and says at least that many
    /// ([`OnLabel::seen`]): none where every list was read and a runner online says nothing of whether it is busy, since
    /// a count with such a runner in it is no count.
    pub(super) async fn online_seen(&self, runner: &str) -> (Online, Option<RunnersSeen>) {
        if runner == HOSTED {
            return (Online::Yes, None);
        }
        let listing = self.runners_on(runner).await;
        (listing.online(), listing.seen())
    }

    async fn runners_on(&self, runner: &str) -> OnLabel {
        online_with_label(&self.api.runners().await, runner)
    }

    /// What the log of each job of a run that failed with nothing in what it uploaded to say why, by its id, says of
    /// the step that failed it ([`Reader::unexplained`]); a log that cannot be read is said so, and fails nothing else.
    pub(super) async fn step_ends(&self, jobs: &[Check], unexplained: &[u64]) -> Result<Vec<StepEnd>, Failed> {
        let mut ends = Vec::new();
        for job in jobs.iter().filter(|job| unexplained.contains(&job.id)) {
            let said = match self.api.log(job.id).await {
                Ok(text) => Ok(log::failed_step(&text)),
                // GitHub's limit, its own fault or the network keeps the log from being read for now: the run is read
                // again.
                Err(failed) => match crate::acts::failing::told(failed) {
                    failed if failed.hindrance.is_some() => return Err(failed),
                    failed => Err(failed.why),
                },
            };
            ends.push(StepEnd { job: job.id, said });
        }
        Ok(ends)
    }

    /// The jobs of a run that has completed, read again while a job of it is pending or queued, which GitHub's list of
    /// jobs may say for a moment after it says the run has completed: a run is given back only once its jobs have
    /// ended: a job GitHub gives a conclusion and the time it completed at has ended, whatever its status. A
    /// job still not ended a time `limit` after the first read is said as it stands, marked with the time waited
    /// ([`Check::unsettled`]). None where it was told to stop.
    pub(super) async fn ended_jobs(
        &self,
        run: impl Into<super::api::RunAt> + Copy,
        limit: Duration,
        poll: Duration,
        stop: &Stop,
    ) -> Result<Option<Vec<Check>>, Failed> {
        let began = tokio::time::Instant::now();
        loop {
            let Some(jobs) = self.jobs_of(run, Duration::ZERO, stop).await? else {
                return Ok(None);
            };
            let ended = !jobs
                .iter()
                .any(|job| matches!(job.outcome, Outcome::Pending | Outcome::Queued));
            if ended {
                return Ok(Some(jobs));
            }
            let waited = began.elapsed();
            if waited >= limit {
                let jobs = (jobs.into_iter())
                    .map(|job| match matches!(job.outcome, Outcome::Pending | Outcome::Queued) {
                        true => Check {
                            unsettled: Some(waited),
                            ..job
                        },
                        false => job,
                    })
                    .collect();
                return Ok(Some(jobs));
            }
            tokio::select! {
                () = tokio::time::sleep(poll.min(limit.saturating_sub(waited))) => {}
                () = stop.told() => return Ok(None),
            }
        }
    }

    /// The jobs of the run, as the look every wait on it shares found them, sent less than `within` ago, or else as one
    /// sent now finds them; none where it was told to stop.
    pub(super) async fn jobs_of(
        &self,
        run: impl Into<super::api::RunAt> + Copy,
        within: Duration,
        stop: &Stop,
    ) -> Result<Option<Vec<Check>>, Failed> {
        tokio::select! {
            jobs = self.looks.jobs(&self.api, run, within) => {
                jobs.map(Some).map_err(|failed| stop.retry_known_read(failed))
            },
            () = stop.told() => Ok(None),
        }
    }

    /// The runs by hand of the plan's workflow on main whose name holds the plan's value, as the shared look at the
    /// latest runs found them that was sent less than `within` ago, or else one sent now; when that look was sent; and
    /// how long the runs it lists usually take ([`usual`]). None where it was told to stop.
    ///
    /// The runs of the plan's value are found where the latest runs do not hold them, so that a run is found however
    /// many runs were made after it: a run found before is read by its number; and where a run asked for before is not
    /// found, and the latest runs are not every run there is nor reach back to the time its call began, the runs made
    /// since that time are read. Where those cannot show whether the run is there, it is an `Err`: a run that is not
    /// found is not a run that was not made. For recorded dispatches still awaiting listing, the check's wait makes
    /// the dated lookup at the discovery deadline.
    async fn runs_of(
        &self,
        plan: &Plan<'_>,
        within: Duration,
        seeking: Seeking,
        stop: &Stop,
    ) -> Result<Option<(Vec<Run>, tokio::time::Instant, Option<Duration>)>, Failed> {
        self.runs_for(plan.workflow, &plan.call, within, seeking, stop).await
    }

    fn discovery_deadline(
        &self,
        dispatch: DispatchTime,
        began: tokio::time::Instant,
        start: Duration,
    ) -> Result<tokio::time::Instant, Failed> {
        // default: where neither the dispatch nor its historical settings give a limit, use the host's current one.
        let limit = dispatch.limit.unwrap_or(start);
        if let Some(sent) = dispatch.sent {
            return Ok(sent + limit);
        }
        match dispatch.at {
            Some(at) => {
                let now = self.config.machines.now()?;
                let elapsed = Duration::from_millis(now.0.saturating_sub(at.0));
                Ok(began + limit.saturating_sub(elapsed))
            }
            None => Ok(began + limit),
        }
    }

    /// Finds a dispatch from an earlier round before asking the machine account for a new placement.
    async fn resume_dispatch_for_placement(
        &self,
        asking: &EarlyRun,
        commit: &str,
        declared: &[String],
        listed: Option<Vec<Run>>,
        discovery: (DispatchTime, Option<(&Lookup, usize)>),
        stop: &Stop,
    ) -> Result<Option<(Option<String>, Run)>, Failed> {
        let Some(run) = self
            .find_dispatched_run(asking, commit, listed, discovery.0, discovery.1, stop)
            .await?
        else {
            return Ok(None);
        };
        if stop.was_told() {
            return Ok(None);
        }
        self.keep_confirmation(asking, run.id, stop).await?;
        let runner = Self::dispatched_runner(asking, declared, &run, stop);
        Ok(Some((runner, run)))
    }

    async fn find_dispatched_run(
        &self,
        asking: &EarlyRun,
        commit: &str,
        mut listed: Option<Vec<Run>>,
        dispatch: DispatchTime,
        lookup: Option<(&Lookup, usize)>,
        stop: &Stop,
    ) -> Result<Option<Run>, Failed> {
        let EarlyRun { workflow, call } = asking;
        let fast = self.config.fast_poll;
        let deadline = self.discovery_deadline(dispatch, tokio::time::Instant::now(), self.tuned().start)?;
        loop {
            let (runs, at) = match listed.take() {
                Some(runs) => (runs, tokio::time::Instant::now()),
                None => {
                    let Some((runs, at, _)) = self.runs_for(workflow, call, fast, Seeking::Asked, stop).await? else {
                        return Ok(None);
                    };
                    (runs, at)
                }
            };
            if let Some(run) = Self::recent_dispatch(asking, commit, runs, stop)? {
                return Ok(Some(run));
            }
            if tokio::time::Instant::now() >= deadline {
                return self.recover_dispatch(asking, commit, dispatch.at, lookup, stop).await;
            }
            tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                () = tokio::time::sleep_until((at + fast).min(deadline)) => {}
            }
        }
    }

    fn dispatched_runner(asking: &EarlyRun, declared: &[String], run: &Run, stop: &Stop) -> Option<String> {
        stop.dispatch_runner(asking)
            .or_else(|| machine_in_run_title(run, declared))
    }

    /// Confirms an outstanding dispatch from a fresh dated listing before the check would pause.
    async fn recover_dispatch(
        &self,
        asking: &EarlyRun,
        commit: &str,
        dispatched_at: Option<work::Time>,
        lookup: Option<(&Lookup, usize)>,
        stop: &Stop,
    ) -> Result<Option<Run>, Failed> {
        let Some(dispatched_at) = dispatched_at else {
            return Err(Failed::refused(dispatch_unconfirmed(
                asking,
                commit,
                "The dispatch time is missing, so GitHub could not be checked by date.".into(),
            )));
        };
        let since = dispatched_at.0.saturating_sub(RUN_CLOCK_MARGIN.as_millis() as u64);
        self.dated_dispatch(asking, commit, since, lookup, stop).await
    }

    async fn dated_dispatch(
        &self,
        asking: &EarlyRun,
        commit: &str,
        since: u64,
        lookup: Option<(&Lookup, usize)>,
        stop: &Stop,
    ) -> Result<Option<Run>, Failed> {
        let EarlyRun { workflow, .. } = asking;
        let context = |why| dispatch_unconfirmed(asking, commit, why);
        let unconfirmed = |why| Failed::refused(context(why));
        let window = tokio::select! {
            biased;
            () = stop.told() => return Ok(None),
            window = self.api.runs_since(workflow, &self.project.main, since) => {
                window.map_err(|failure| failure.said(|why| context(format!("The dated lookup failed: {why}"))))?
            }
        };
        if stop.was_told() {
            return Ok(None);
        }
        let read = window.runs.len();
        let matches = Self::dispatch_candidates(asking, window.runs, stop);
        match (window.complete, matches.len()) {
            (true, 1) => Ok(matches.into_values().next()),
            (true, 0) => {
                let failure = unconfirmed("The dated listing found no eligible run.".into());
                if let Some((lookup, part)) = lookup {
                    lookup.miss(part, asking, commit, since, failure.clone());
                }
                Err(failure)
            }
            (true, count) => Err(unconfirmed(format!("The dated listing found {count} eligible runs."))),
            (false, count) => Err(unconfirmed(format!(
                "The dated listing was incomplete: GitHub did not confirm that the {read} runs supplied were the whole list. It showed {count} eligible runs."
            ))),
        }
    }

    /// [`GitHub::runs_of`] for a workflow and the value of a call, which need no plan.
    async fn runs_for(
        &self,
        workflow: &str,
        call: &str,
        within: Duration,
        seeking: Seeking,
        stop: &Stop,
    ) -> Result<Option<(Vec<Run>, tokio::time::Instant, Option<Duration>)>, Failed> {
        self.runs_for_counting_listing_wait(workflow, call, within, seeking, stop, None)
            .await
    }

    async fn runs_for_counting_listing_wait(
        &self,
        workflow: &str,
        call: &str,
        within: Duration,
        mut seeking: Seeking,
        stop: &Stop,
        listing_wait: Option<&mut Duration>,
    ) -> Result<Option<(Vec<Run>, tokio::time::Instant, Option<Duration>)>, Failed> {
        let asking = EarlyRun {
            workflow: workflow.into(),
            call: call.into(),
        };
        let binding = stop.dispatch_run(&asking);
        if let Some(run) = &binding
            && seeking != Seeking::Cleanup
            && !matches!(seeking, Seeking::Found(id) if id != run.id)
        {
            if !run.repository.eq_ignore_ascii_case(self.api.repository()) {
                return Err(Failed::refused(format!(
                    "GitHub run {} for {workflow} and call {call} belongs to {}, expected {}.",
                    run.id,
                    run.repository,
                    self.api.repository()
                )));
            }
            seeking = Seeking::Found(run.id);
        }
        let unresolved = stop.records_check_ci() && stop.awaits_listing(&asking);
        let ids = if matches!(seeking, Seeking::Found(_)) || unresolved && seeking != Seeking::Cleanup {
            Vec::new()
        } else {
            stop.listed_run_ids(workflow, call)
        };
        let owned_only = seeking == Seeking::Cleanup && !unresolved && !ids.is_empty();
        let found = tokio::select! {
            found = self.looks.runs_counting_wait(&self.api, workflow, &self.project.main, within, listing_wait) => found,
            () = stop.told() => return Ok(None),
        };
        let found = match found {
            Ok(found) => found,
            // default: the exact run can still be read by its recorded ID when the workflow listing is unavailable.
            Err(_)
                if seeking == Seeking::Cleanup && !ids.is_empty()
                    || binding.is_some() && matches!(seeking, Seeking::Found(_)) =>
            {
                super::looks::Found {
                    runs: Vec::new(),
                    all: false,
                    at: tokio::time::Instant::now(),
                }
            }
            Err(why) => return Err(why),
        };
        if stop.observes_prefixes()
            && let Some(prefixes) = stop.prefixes()
        {
            use crate::host::prefix::Evidence;
            prefixes.read(workflow, |call| {
                let asking = EarlyRun {
                    workflow: workflow.to_owned(),
                    call: call.to_owned(),
                };
                let binding = stop.dispatch_run(&asking);
                if binding
                    .as_ref()
                    .is_some_and(|bound| !bound.repository.eq_ignore_ascii_case(self.api.repository()))
                {
                    return Evidence::Unknown;
                }
                prefix_evidence(&found.runs, call, binding.map(|bound| bound.id), stop)
            });
        }
        let usual = usual(&found.runs);
        let mut mine: Vec<Run> = found
            .runs
            .iter()
            .filter(|r| match seeking {
                Seeking::Found(id) => r.id == id,
                _ => r.title.contains(call),
            })
            .cloned()
            .collect();
        // A run found before that the latest runs no longer hold.
        if let Seeking::Found(id) = seeking
            && !mine
                .iter()
                .any(|run| run.id == id && (binding.is_none() || unseen_rerun_attempt(run, stop).is_none()))
        {
            let run = tokio::select! {
                run = self.looks.run(&self.api, id, within) => {
                    run.map_err(|failed| stop.retry_known_read(failed))?
                },
                () = stop.told() => return Ok(None),
            };
            mine = vec![run];
        }
        if !ids.is_empty() {
            for id in ids {
                let confirmed = stop.confirmed_run(&asking, id);
                if let Some(run) = &confirmed
                    && !run.repository.eq_ignore_ascii_case(self.api.repository())
                {
                    let why = format!(
                        "GitHub run {id} belongs to {}, expected {}.",
                        run.repository,
                        self.api.repository()
                    );
                    mine.retain(|candidate| candidate.id != id);
                    if seeking == Seeking::Cleanup {
                        stop.note_cancel_id_lookup(&asking, id, Some(Failed::refused(why)));
                        continue;
                    }
                    return Err(Failed::refused(why));
                }
                if confirmed.is_some()
                    && !mine.iter().any(|run| run.id == id)
                    && let Some(run) = found.runs.iter().find(|run| run.id == id)
                {
                    mine.push(run.clone());
                }
                let listed = mine.iter().position(|run| run.id == id);
                if let Some(index) = listed
                    && (seeking != Seeking::Cleanup || unseen_rerun_attempt(&mine[index], stop).is_none())
                {
                    if seeking == Seeking::Cleanup {
                        stop.note_cancel_id_lookup(&asking, id, None);
                    }
                    continue;
                }
                let run = tokio::select! {
                    run = self.looks.run(&self.api, id, within) => {
                        if seeking == Seeking::Cleanup {
                            run
                        } else {
                            run.map_err(|failed| stop.retry_known_read(failed))
                        }
                    },
                    () = stop.told() => return Ok(None),
                };
                let run = run.and_then(|run| {
                    if run.id == id && (confirmed.is_some() || run.title.contains(call)) {
                        Ok(run)
                    } else {
                        Err(Failed::passing(format!(
                            "GitHub did not identify run {id} of {workflow} for {call}."
                        )))
                    }
                });
                match run {
                    Ok(run) => {
                        if seeking == Seeking::Cleanup {
                            stop.note_cancel_id_lookup(&asking, id, None);
                        }
                        if let Some(index) = listed {
                            let previous = &mine[index];
                            if previous.completed && previous.attempt.is_some() {
                                stop.note_cancel_ended(cancel_attempt(previous, stop));
                            }
                            mine[index] = run;
                        } else {
                            mine.push(run);
                        }
                    }
                    Err(why) if seeking == Seeking::Cleanup => stop.note_cancel_id_lookup(&asking, id, Some(why)),
                    Err(why) => return Err(why),
                }
            }
        }
        if owned_only {
            let known = stop.listed_run_ids(workflow, call);
            mine.retain(|run| known.contains(&run.id));
        }
        if mine.is_empty()
            && !found.all
            && seeking == Seeking::Earlier
            && !(stop.records_check_ci()
                && stop.awaits_listing(&EarlyRun {
                    workflow: workflow.into(),
                    call: call.into(),
                }))
        {
            let said = self.run_words()?;
            let Some(began) = stop.began_at() else {
                return Err(Failed::refused(fill(
                    &said.runs_unknown_began,
                    &[("workflow", workflow)],
                )));
            };
            let from = began.0.saturating_sub(RUN_CLOCK_MARGIN.as_millis() as u64);
            if !found.runs.iter().any(|r| r.created <= from) {
                let window = tokio::select! {
                    window = self.api.runs_since(workflow, &self.project.main, from) => window?,
                    () = stop.told() => return Ok(None),
                };
                mine = (window.runs.into_iter()).filter(|r| r.title.contains(call)).collect();
                if mine.is_empty() && window.page_limit {
                    let (most, since) = (WINDOW.to_string(), engine_log::utc(began.0));
                    return Err(Failed::refused(fill(
                        &said.runs_window_passed,
                        &[("workflow", workflow), ("most", &most), ("since", &since)],
                    )));
                }
            }
        }
        Ok(Some((mine, found.at, usual)))
    }
}

/// The tests that are red on the head of main, as the engine knows them from the checks it ran there, so that a test of a
/// result that failed and is among them is said to have failed on main too.
struct OnMain<'a> {
    /// The main branch's name.
    main: &'a str,
    red: &'a [RedTest],
    /// The checks the fast workflow runs by name that are red on the head of main, as the engine knows them from the
    /// checks it ran there.
    checks: &'a [RedCheck],
}

impl OnMain<'_> {
    /// What is said beneath the failed case where its test is red on main: that the test failed there, at the head it
    /// last failed on. None for a case that did not fail, and for a test main is not known to fail.
    fn said(&self, words: &ResultWords, case: &Case) -> Option<String> {
        if case.outcome != results::Outcome::Failed {
            return None;
        }
        let red = (self.red.iter()).find(|red| red.unit == case.test.unit && red.name == case.test.name)?;
        Some(fill(&words.also_on_main, &[("main", self.main), ("head", &red.head)]))
    }

    /// What is said beneath the line of a job that failed where it is a check red on main: that the check failed there,
    /// at the head it last failed on. None for a job that did not fail, and for a check main is not known to fail.
    fn said_of_check(&self, words: &ResultWords, job: &Check) -> Option<String> {
        if !matches!(job.outcome, Outcome::Failed(_)) {
            return None;
        }
        let red = (self.checks.iter()).find(|red| red.name == job.name)?;
        Some(fill(
            &words.also_on_main_check,
            &[("main", self.main), ("head", &red.head)],
        ))
    }
}

/// What became of the runs, in words for the agent: a line of what they came to, each job, the tests that did not
/// pass, those the budget did not let finish, and the tests that passed, so that what a result cut at its end gives is
/// what matters most: only tests are cut. Of the fast workflow it says each
/// test the request named, and each job; of the full workflows, which name no test, only what did not pass: the tests
/// that failed, and the jobs that did not pass. A run whose results could not be read says no test's result is known,
/// unless it names no test; then its reason is said as it is.
///
/// A test that failed and is red on the main of the project as well, which `on_main` gives, is said so beneath its line.
/// A test that passed and took longer than `limit`, the limit the project declares for one test, is said so beside its
/// time.
fn said(
    words: &ResultWords,
    role: &Role,
    commit: &str,
    ran: &[Ran],
    named: &Named,
    on_main: Option<&OnMain<'_>>,
    limit: Option<u64>,
) -> String {
    said_lines(words, role, commit, &Reports::of(ran), named, on_main, limit).join("\n\n")
}

/// What a result of the fast workflow says of how long the request took, where it took longer than the project's own
/// earlier requests did or waited for a runner longer than the machine's worst waits of earlier hours: which line each is
/// past, and the median run time of the earlier requests that asked for the tests the request named. None where it is
/// past neither, and so for a request of a project whose history is too young to judge by.
fn slow_said(
    words: &ResultWords,
    stop: &Stop,
    this: &driver::requests::Request,
    named: &[String],
    reports: &Reports<'_>,
) -> Option<String> {
    let usual = stop.usual();
    let ran_past = (usual.line.zip(usual.median))
        .zip(this.ran)
        .filter(|((line, _), ran)| *ran as f64 > *line);
    let queued_past = (this.machine.as_deref())
        .and_then(|machine| stop.queue_line(machine))
        .filter(|line| this.queued > *line);
    if ran_past.is_none() && queued_past.is_none() {
        return None;
    }
    let span = driver::load::span;
    let mut parts: Vec<String> = Vec::new();
    if let Some(((line, median), ran)) = ran_past {
        parts.push(fill(
            &words.slow_ran,
            &[
                ("ran", span(ran).as_str()),
                ("line", span(line as u64).as_str()),
                ("median", span(median as u64).as_str()),
            ],
        ));
    }
    if let Some(line) = queued_past {
        parts.push(fill(
            &words.slow_queued,
            &[("queued", span(this.queued).as_str()), ("line", span(line).as_str())],
        ));
    }
    let names: BTreeSet<&String> = named.iter().collect();
    let mut asked: Vec<(&String, usize, f64)> = (names.into_iter())
        .filter_map(|name| usual.names.get(name).map(|(requests, with)| (name, *requests, *with)))
        .collect();
    asked.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(b.0)));
    if !asked.is_empty() {
        let lines: Vec<String> = (asked.iter())
            .take(driver::timed::LISTED)
            .map(|(name, requests, with)| {
                fill(
                    &words.slow_name,
                    &[
                        ("name", name.as_str()),
                        ("with", span(*with as u64).as_str()),
                        ("requests", requests.to_string().as_str()),
                    ],
                )
            })
            .collect();
        let mut listed = lines.join("\n");
        if let Some(left) = asked.len().checked_sub(driver::timed::LISTED).filter(|left| *left > 0) {
            listed = format!(
                "{listed}\n{}",
                fill(&words.slow_more, &[("left", left.to_string().as_str())])
            );
        }
        parts.push(format!("{}\n{listed}", words.slow_names_title));
    }
    let cases: Vec<&Case> = (reports.results.iter())
        // default: a run whose results could not be read has no test to say a time of; the result says that beside this.
        .filter_map(|one| one.as_ref().ok())
        .flat_map(|run| run.cases.iter())
        .collect();
    if !cases.is_empty() && cases.iter().all(|case| case.millis.is_none()) {
        parts.push(words.slow_untimed.clone());
    }
    Some(parts.join("\n"))
}

/// What the fast result and the check before a merge say about steps with no machine.
fn step_machine_notes<'a>(words: &'a ResultWords, ran: &'a [Ran]) -> impl Iterator<Item = String> + 'a {
    ran.iter()
        .flat_map(|run| &run.step_machine_problems)
        .filter_map(|(job, problems)| {
            let line = words.step_machine_unknown.as_deref()?;
            let why = problems.iter().map(String::as_str).collect::<Vec<_>>().join(", and ");
            Some(fill(line, &[("job", &format!("{job:?}")), ("why", &why)]))
        })
}

/// A direct command has no GitHub run, logs or step artifacts. Both routes report the same JUnit and checks.
struct Reports<'a> {
    hosted: &'a [Ran],
    results: Vec<&'a Result<results::Run, String>>,
    jobs: Vec<&'a Check>,
    ends: Vec<&'a StepEnd>,
}

impl<'a> Reports<'a> {
    fn of(hosted: &'a [Ran]) -> Self {
        Self {
            hosted,
            results: hosted.iter().map(|r| &r.results).collect(),
            jobs: hosted.iter().flat_map(|r| &r.jobs).collect(),
            ends: hosted.iter().flat_map(|r| &r.ends).collect(),
        }
    }
}

/// The lines [`said`] joins: what it opens with, then the rest.
fn said_lines(
    words: &ResultWords,
    role: &Role,
    commit: &str,
    reports: &Reports<'_>,
    named: &Named,
    on_main: Option<&OnMain<'_>>,
    limit: Option<u64>,
) -> Vec<String> {
    let ran = reports.hosted;
    let which = match role {
        Role::Fast => &words.which_fast,
        Role::Full => &words.which_full,
    };
    let urls: Vec<&str> = ran.iter().map(|r| r.run.url.as_str()).collect();
    let mut lines = Vec::new();
    let mut tests: Vec<String> = Vec::new();
    let mut short: Vec<String> = Vec::new();
    let mut green: Vec<String> = Vec::new();
    let (mut total, mut passed) = (0, 0);
    // The tests of the fast run nobody named that did not pass, which the head counts apart from those asked for.
    let mut beside = 0;
    let mut unreadable: Vec<String> = Vec::new();
    for one in &reports.results {
        let run = match one {
            Ok(run) => run,
            Err(why) => {
                // A run that names no test has no test results to be missing, so its read failure is said as it is.
                let said_why = match role {
                    Role::Fast if named.tests.is_empty() => why.clone(),
                    _ => fill(&words.no_junit, &[("why", why)]),
                };
                unreadable.push(said_why);
                continue;
            }
        };
        match role {
            Role::Fast => {
                let rows = results::rows(&named.tests, run);
                for row in &rows {
                    total += 1;
                    passed += usize::from(row.became == Became::Passed);
                    let lines = test_lines(words, row, run, on_main, limit);
                    match row.became {
                        Became::Passed => green.extend(lines),
                        Became::Stopped | Became::NotStarted => short.extend(lines),
                        _ => tests.extend(lines),
                    }
                }
                // What the run reported besides, which the workflow ran beside the request, is not counted, and is said
                // where it did not pass.
                let (red, kept, failing) = unnamed_lines(words, run, &rows, on_main, limit);
                beside += failing;
                tests.extend(red);
                short.extend(kept);
            }
            Role::Full => {
                for case in &run.cases {
                    total += 1;
                    if case.outcome == results::Outcome::Passed {
                        passed += 1;
                    } else {
                        tests.extend(case_lines(words, case, None, None));
                    }
                }
                tests.extend(run.unbuilt.iter().map(|u| unbuilt_line(words, u)));
            }
        }
    }
    let jobs = &reports.jobs;
    // The checks that came to something: the jobs named in the fast workflow, every job in the full ones, but for a
    // job that did not run.
    let checks: Vec<&Check> = (jobs.iter().copied())
        .filter(|j| j.outcome != Outcome::Skipped)
        .filter(|j| match role {
            Role::Full => true,
            Role::Fast => named.checks.contains(&j.name),
        })
        .collect();
    let mut came = Vec::new();
    if total > 0 || matches!(role, Role::Full) && unreadable.is_empty() {
        let (passed, total) = (passed.to_string(), total.to_string());
        came.push(fill(&words.came_tests, &[("passed", &passed), ("total", &total)]));
    }
    if !checks.is_empty() {
        let passed_checks = checks.iter().filter(|j| !red_job(j)).count();
        let green = passed_checks.to_string();
        let all = checks.len().to_string();
        came.push(fill(&words.came_checks, &[("passed", &green), ("total", &all)]));
        // A run that names no test, where a check passed, says what came of its JUnit files, as facts: none came, so no
        // test was asked for and none came; some came, so the jobs that sent them are named, and the passed checks that
        // sent none are said unknown, since the engine cannot tell whether they have test results. A run whose results
        // could not be read is not said any of this: its reason is said by its own line.
        let names_none = matches!(role, Role::Fast) && named.tests.is_empty();
        let all_read = reports.results.iter().all(|one| one.is_ok());
        let mut sent: Vec<&str> = Vec::new();
        // default: a run whose results could not be read names no job here; `all_read` then keeps this sentence unsaid.
        for read in reports.results.iter().filter_map(|one| one.as_ref().ok()) {
            for job in &read.reported {
                if !sent.contains(&job.as_str()) {
                    sent.push(job.as_str());
                }
            }
        }
        if !ran.is_empty() && names_none && passed_checks > 0 && all_read {
            if sent.is_empty() {
                came.extend(words.came_no_results.clone());
            } else {
                came.extend(
                    words
                        .came_results
                        .as_ref()
                        .map(|text| fill(text, &[("jobs", &sent.join(", "))])),
                );
                let silent: Vec<&str> = (checks.iter())
                    .filter(|j| !red_job(j) && !sent.contains(&j.name.as_str()))
                    .map(|j| j.name.as_str())
                    .collect();
                came.extend(
                    words
                        .came_results_unknown
                        .as_ref()
                        .filter(|_| !silent.is_empty())
                        .map(|text| fill(text, &[("checks", &silent.join(", "))])),
                );
            }
        }
    }
    if matches!(role, Role::Fast) {
        if beside > 0 {
            came.push(fill(&words.came_beside, &[("failed", &beside.to_string())]));
        }
        let other: Vec<&str> = (jobs.iter())
            .filter(|j| red_job(j) && !named.checks.contains(&j.name))
            .map(|j| j.name.as_str())
            .collect();
        if !other.is_empty() {
            came.push(fill(&words.came_jobs, &[("jobs", &other.join(", "))]));
        }
    }
    // Where nothing came to be counted, the head says so, not an empty ending.
    let came = if came.is_empty() {
        words.came_none.clone()
    } else {
        came.join(&words.came_join)
    };
    let head = if ran.is_empty() && !reports.results.is_empty() {
        format!("The direct check ran on the commit {commit}. {came}.")
    } else {
        fill(
            &words.head,
            &[
                ("which", which),
                ("commit", commit),
                ("url", &urls.join(", ")),
                ("came", &came),
            ],
        )
    };
    lines.push(head);
    lines.extend(unreadable);
    let missing: Vec<&String> = match role {
        Role::Fast => (named.checks.iter())
            .filter(|c| !jobs.iter().any(|j| &j.name == *c))
            .collect(),
        Role::Full => Vec::new(),
    };
    // Every job of the runs, with how it ended and how long it took, and beneath one whose log was read what it says;
    // only those that did not pass where only what did not pass is said, the others being the note of the check. They
    // come before the tests, since a result too long for a message is cut at its end, and what is cut is tests.
    let shown = jobs.iter().filter(|j| matches!(role, Role::Fast) || red_job(j));
    let mut said_jobs: Vec<String> = shown
        .map(|j| {
            job_said(
                words,
                j,
                &reports.ends,
                on_main.and_then(|on_main| on_main.said_of_check(words, j)),
            )
        })
        .collect();
    said_jobs.extend(missing.iter().map(|c| {
        fill(
            &words.job,
            &[("name", c), ("how", &words.job_missing), ("time", ""), ("link", "")],
        )
    }));
    if !said_jobs.is_empty() {
        lines.push(format!("{}\n{}", words.jobs_title, said_jobs.join("\n")));
    }
    if matches!(role, Role::Fast) {
        lines.extend(step_machine_notes(words, ran));
        // Each step with a budget is said with how it came out against it.
        let budgeted: Vec<String> = (ran.iter().flat_map(|r| &r.steps))
            .filter_map(|step| {
                let budget = step.budget?;
                let unit = if step.unit.is_empty() {
                    String::new()
                } else {
                    fill(&words.step_unit, &[("unit", &step.unit)])
                };
                let how = if step.millis > budget {
                    &words.step_over
                } else {
                    &words.step_within
                };
                Some(fill(
                    &words.step,
                    &[
                        ("step", &step.step),
                        ("command", &step.command),
                        ("unit", &unit),
                        ("seconds", &seconds(step.millis)),
                        ("budget", &seconds(budget)),
                        ("how", how),
                    ],
                ))
            })
            .collect();
        if !budgeted.is_empty() {
            lines.push(format!("{}\n{}", words.steps_title, budgeted.join("\n")));
        }
    }
    if !tests.is_empty() {
        lines.push(format!("{}\n{}", words.tests_title, tests.join("\n")));
    }
    if !short.is_empty() {
        lines.push(format!("{}\n{}", words.short_title, short.join("\n")));
    }
    if !green.is_empty() {
        lines.push(format!("{}\n{}", words.passed_title, green.join("\n")));
    }
    lines
}

/// How a measurement's run ended, which is how its turn ended where it took one: the ways a run that was read ends.
#[derive(Clone, Copy)]
enum RunEnd {
    Finished,
    JobFailed,
    Cancelled,
    OverLimit,
    Unended,
}

impl RunEnd {
    /// How the turn the run ended on is kept.
    fn hold_end(self) -> HoldEnd {
        match self {
            RunEnd::Finished => HoldEnd::Finished,
            RunEnd::JobFailed => HoldEnd::JobFailed,
            RunEnd::Cancelled => HoldEnd::Cancelled,
            RunEnd::OverLimit => HoldEnd::OverLimit,
            RunEnd::Unended => HoldEnd::Unended,
        }
    }

    /// How a slice's run that ends the measurement ended, in words for the agent.
    fn said(self, said: &MeasurementWords) -> &str {
        match self {
            RunEnd::Finished => &said.how_unreadable,
            RunEnd::JobFailed => &said.how_job_failed,
            RunEnd::Cancelled => &said.how_cancelled,
            RunEnd::OverLimit => &said.how_over_limit,
            RunEnd::Unended => &said.how_unended,
        }
    }
}

/// What the run of a slice is asked for by, beside the request: the first as a measurement's one run was before it ran
/// in slices.
fn slice_asking(measuring: &Measuring<'_>, number: u32) -> String {
    let mut asking = format!(
        "{}/measurement/{}/{}",
        measuring.declared.workflow, measuring.place, measuring.name
    );
    if number > 0 {
        asking.push_str(&format!("/slice/{number}"));
    }
    asking
}

/// How a measurement's run ended, by what became of it.
fn how_ended(ran: &Ran<Table>) -> RunEnd {
    match (ran.cut, ran.run.cancelled()) {
        (Cut::Unended, _) => RunEnd::Unended,
        (Cut::OverLimit, _) => RunEnd::OverLimit,
        (Cut::CalledOff, _) | (Cut::Never, true) => RunEnd::Cancelled,
        (Cut::Never, false) if ran.jobs.iter().any(red_job) => RunEnd::JobFailed,
        (Cut::Never, false) => RunEnd::Finished,
    }
}

/// These words of a cancel, filled with who cancelled it, `{who}`, and why, `{why}`.
fn cancelled_said(said: &MeasurementWords, words: &str, dropped: Option<&Dropped>) -> String {
    let who = match dropped.map(|dropped| &dropped.by) {
        Some(Actor::Session(_)) => &said.cancelled_by_overseer,
        _ => &said.cancelled_by_owner,
    };
    // default: a cancel always gives a reason, and only a measurement that was cancelled is said so.
    let why = dropped.map_or("", |dropped| dropped.why.as_str());
    fill(words, &[("who", who), ("why", why)])
}

/// What a measurement held of its machine and why it stopped, in words for the agent, from what the engine kept of each
/// slice's turn: on a machine of the host's own, which it shares with none, nothing; else the turns its slices took,
/// their waits and holds together, the slices whose runs were on the machine already, which took none, and the slices
/// beside which a job was seen, whose readings may be disturbed.
fn held_said(said: &MeasurementWords, ran: &[SliceRan], ended: &Ended<'_>) -> String {
    let end = match ended.stopped {
        Stopped::Ended => said.end_every.clone(),
        Stopped::Cancelled => cancelled_said(said, &said.end_cancelled, ended.dropped.as_ref()),
        Stopped::Time => fill(
            &said.end_time,
            &[("left", &super::span(ended.left)), ("limit", &super::span(ended.limit))],
        ),
        Stopped::Slice(end) => {
            let how = match end.unreadable && matches!(end.how, RunEnd::Finished) {
                true => &said.how_unreadable,
                false => end.how.said(said),
            };
            let how = fill(how, &[("allowed", &super::span(end.allowed))]);
            fill(
                &said.end_slice,
                &[("slice", &(end.number + 1).to_string()), ("how", &how)],
            )
        }
    };
    let stopped = fill(&said.stopped, &[("end", &end)]);
    if ran.iter().all(|slice| slice.hold.is_none()) {
        return format!("{} {stopped}", said.held_hosted);
    }
    let mut parts = Vec::new();
    let turns: Vec<(&MachineHold, work::Time)> = (ran.iter().filter_map(|slice| slice.hold.as_ref()))
        .filter_map(|hold| hold.began.map(|began| (hold, began)))
        .collect();
    if let Some((first, _)) = turns.first() {
        let mut waited: u64 = ran.iter().map(|slice| slice.previous_wait_ms).sum();
        let mut held = 0u64;
        for (hold, began) in &turns {
            waited += began.0.saturating_sub(hold.asked.0);
            held += hold.ended.0.saturating_sub(began.0);
        }
        let cores = match first.cores {
            Some(cores) => fill(&said.cores, &[("cores", &cores.to_string())]),
            None => said.cores_unknown.clone(),
        };
        parts.push(fill(
            &said.held,
            &[
                ("machine", &machines_of(turns.iter().map(|(hold, _)| *hold))),
                ("turns", &turns.len().to_string()),
                ("waited", &super::span(Duration::from_millis(waited))),
                ("held", &super::span(Duration::from_millis(held))),
                ("cores", &cores),
            ],
        ));
    }
    let already: Vec<(usize, &MachineHold)> = (ran.iter().enumerate())
        .filter_map(|(number, slice)| slice.hold.as_ref().map(|hold| (number, hold)))
        .filter(|(_, hold)| hold.began.is_none())
        .collect();
    if !already.is_empty() {
        let numbers: Vec<String> = already.iter().map(|(number, _)| (number + 1).to_string()).collect();
        parts.push(fill(
            &said.held_already_running,
            &[
                ("machine", &machines_of(already.iter().map(|(_, hold)| *hold))),
                ("slices", &numbers.join(", ")),
            ],
        ));
    }
    let disturbed: Vec<(usize, &MachineHold)> = (ran.iter().enumerate())
        .filter_map(|(number, slice)| slice.hold.as_ref().map(|hold| (number, hold)))
        .filter(|(_, hold)| hold.disturbed)
        .collect();
    if !disturbed.is_empty() {
        let numbers: Vec<String> = disturbed.iter().map(|(number, _)| (number + 1).to_string()).collect();
        parts.push(fill(
            &said.disturbed,
            &[
                ("machine", &machines_of(disturbed.iter().map(|(_, hold)| *hold))),
                ("slices", &numbers.join(", ")),
            ],
        ));
    }
    // A slice whose run did not finish well, or whose file could not be read, on an engine-only machine: how many of the
    // checks of its machine's runners were complete, since a turn not marked disturbed may have been looked at or not.
    for (number, slice) in ran.iter().enumerate() {
        let Some(hold) = slice.hold.as_ref() else {
            continue;
        };
        let (Some(checks), true) = (
            hold.runner_checks_complete,
            slice.ran.results.is_err() || hold.how != HoldEnd::Finished,
        ) else {
            continue;
        };
        let none = match checks > 0 && !hold.disturbed {
            true => said.runner_checks_none.as_str(),
            false => "",
        };
        parts.push(fill(
            &said.runner_checks,
            &[
                ("slice", &(number + 1).to_string()),
                ("machine", &hold.machine),
                ("checks", &checks.to_string()),
                ("gap", &super::span(ended.gap)),
                ("none", none),
            ],
        ));
    }
    for (number, slice) in ran.iter().enumerate() {
        if let Some(why) = slice.ran.runner_check_problem.as_deref() {
            parts.push(fill(
                &said.runner_check_unreadable,
                &[
                    ("slice", &(number + 1).to_string()),
                    ("machine", &slice.ran.machine),
                    ("why", why),
                ],
            ));
        }
    }
    parts.push(stopped);
    parts.join(" ")
}

/// The machines the turns were taken on, each once, in the order of the turns, apart by commas.
fn machines_of<'a>(holds: impl Iterator<Item = &'a MachineHold>) -> String {
    let mut machines: Vec<&str> = Vec::new();
    for hold in holds {
        if !machines.contains(&hold.machine.as_str()) {
            machines.push(&hold.machine);
        }
    }
    machines.join(", ")
}

/// A number as the result says it: at most six decimals, with no zeros at its end.
fn number(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    match text {
        "-0" => "0".to_string(),
        _ => text.to_string(),
    }
}

/// A part as parts in a hundred: `0.02` is 2.
fn hundred(part: f64) -> String {
    number(part * 100.0)
}

/// What a ratio is off 1, in parts in a hundred, with its sign, to two decimals.
fn off_one(ratio: f64) -> String {
    format!("{:+.2}", (ratio - 1.0) * 100.0)
}

/// A comparison's line, or its twin's: the piece, the metric, the side over the reference, the rounds, the two medians
/// with the metric's unit, the interval in parts in a hundred off 1 or why it has none, and what it came to.
fn comparison_said(
    said: &MeasurementWords,
    declared: &Measurement,
    rule: &comparing::Declared,
    comparison: &comparing::Comparison,
) -> String {
    use comparing::State;
    let metric = &comparison.metric;
    // default: every comparison is of a metric the declaration names, which has a unit.
    let unit = declared.metrics.get(metric).map_or("", String::as_str);
    let medians = fill(
        &said.medians,
        &[
            ("reference", &number(comparison.medians.0)),
            ("side", &number(comparison.medians.1)),
            ("unit", unit),
        ],
    );
    let interval = match comparison.interval {
        Some((low, high)) => fill(&said.interval, &[("low", &off_one(low)), ("high", &off_one(high))]),
        None => {
            let ratios = comparison.rounds - comparison.unratioed;
            let unratioed = match comparison.unratioed {
                0 => String::new(),
                n => fill(&said.unratioed, &[("unratioed", &n.to_string())]),
            };
            fill(
                &said.no_interval,
                &[
                    ("ratios", &ratios.to_string()),
                    ("rounds", &comparison.rounds.to_string()),
                    ("unratioed", &unratioed),
                ],
            )
        }
    };
    let resolution = (rule.metrics.iter())
        .find(|m| m.name == *metric)
        .and_then(|m| m.resolution);
    let estimate = |text: &str| match comparison.estimate {
        Some(estimate) => fill(
            text,
            &[
                ("rounds", &estimate.rounds.to_string()),
                ("time", &super::span(Duration::from_secs_f64(estimate.seconds.max(0.0)))),
            ],
        ),
        None => String::new(),
    };
    let state = match comparison.state {
        State::Higher => said.state_higher.clone(),
        State::Lower => said.state_lower.clone(),
        // default: a comparison within its resolution is of a deciding metric, which has one.
        State::Within => fill(&said.state_within, &[("part", &hundred(resolution.unwrap_or(0.0)))]),
        State::Biased => said.state_biased.clone(),
        // An estimate no more than the rounds run has no rounds or time still needed to say.
        State::Beyond | State::Unresolved if comparison.estimate.is_some_and(|of| of.rounds <= comparison.rounds) => {
            said.state_ended_enough.clone()
        }
        State::Beyond => estimate(&said.state_beyond),
        State::Unresolved => estimate(&said.state_unresolved),
        State::Going => said.state_going.clone(),
        State::Reported => said.state_reported.clone(),
        State::Twin(Some(true)) => said.twin_holds.clone(),
        State::Twin(Some(false)) => said.twin_off.clone(),
        State::Twin(None) => said.twin_none.clone(),
    };
    fill(
        &said.comparison,
        &[
            ("piece", &comparison.piece),
            ("metric", metric),
            ("side", &comparison.side),
            ("reference", &rule.reference),
            ("rounds", &comparison.rounds.to_string()),
            ("medians", &medians),
            ("interval", &interval),
            ("state", &state),
        ],
    )
}

/// What became of a measurement, in words for the agent: a line of its slices and rounds, saying whether every job of
/// them passed; what it held of its machine and why it stopped; the resolution each deciding metric is judged by, and
/// who set it; a line for each comparison and each twin's; how many comparisons ended as changed and how many chance
/// gives; each slice's jobs, with how each ended, and beneath one that failed what its failed step printed;
/// and last, what each slice measured: the count of the rows the engine keeps and where they are read, or, for a slice it
/// keeps no row of, its file's lines as the file holds them, so that the bound of a result cuts them first.
fn measured(
    words: &ResultWords,
    said: &MeasurementWords,
    measuring: &Measuring<'_>,
    request: Request<'_>,
    base: &str,
    ran: &[SliceRan],
    ended: &Ended<'_>,
) -> String {
    let declared = measuring.declared;
    let judged = ended.judged;
    if ran.is_empty() && matches!(ended.stopped, Stopped::Cancelled) {
        let words = fill(&said.cancelled_before, &[("name", measuring.name)]);
        return cancelled_said(said, &words, ended.dropped.as_ref());
    }
    let came = match (ran.iter()).any(|slice| slice.ran.jobs.iter().any(red_job)) {
        true => &said.came_failed,
        false => &said.came_passed,
    };
    let head = fill(
        &said.head,
        &[
            ("name", measuring.name),
            ("workflow", &declared.workflow),
            ("commit", request.commit),
            ("base", base),
            ("slices", &ran.len().to_string()),
            ("ran", &judged.ran.to_string()),
            ("rounds", &judged.rounds.to_string()),
            ("came", came),
        ],
    );
    let mut lines = vec![head];
    if judged.ran > 0 && judged.rounds == 0 {
        lines.push(fill(
            &said.none_judged,
            &[
                ("first", &comparing::FIRST.to_string()),
                ("ran", &judged.ran.to_string()),
            ],
        ));
    }
    lines.push(held_said(said, ran, ended));
    let resolutions: Vec<String> = (ended.rule.metrics.iter())
        .filter_map(|metric| {
            let part = hundred(metric.resolution?);
            let name = metric.name.as_str();
            Some(match (measuring.resolution.get(name), declared.resolution.get(name)) {
                (None, _) => fill(&said.resolution, &[("metric", name), ("part", &part)]),
                (Some(_), Some(declared)) => fill(
                    &said.resolution_set,
                    &[("metric", name), ("part", &part), ("declared", &hundred(declared.0))],
                ),
                (Some(_), None) => fill(&said.resolution_set_none, &[("metric", name), ("part", &part)]),
            })
        })
        .collect();
    if !resolutions.is_empty() {
        lines.push(resolutions.join("\n"));
    }
    if !judged.comparisons.is_empty() {
        let compared: Vec<String> = (judged.comparisons.iter())
            .map(|comparison| comparison_said(said, declared, ended.rule, comparison))
            .collect();
        lines.push(format!("{}\n{}", said.comparisons_title, compared.join("\n")));
        if judged.deciding > 0 {
            lines.push(fill(
                &said.counts,
                &[
                    ("changed", &judged.changed().to_string()),
                    ("deciding", &judged.deciding.to_string()),
                    ("off", &judged.twins_off(ended.rule).to_string()),
                    ("chance", &format!("{:.2}", judged.chance)),
                ],
            ));
        }
    }
    for (number, slice) in ran.iter().enumerate() {
        let ends: Vec<&StepEnd> = slice.ran.ends.iter().collect();
        let jobs: Vec<String> = (slice.ran.jobs.iter())
            .map(|job| job_said(words, job, &ends, None))
            .collect();
        let pieces = match slice.asked.pieces.is_empty() {
            true => String::new(),
            false => fill(&said.pieces, &[("pieces", &slice.asked.pieces.join(", "))]),
        };
        let last = slice.asked.first + slice.asked.rounds - 1;
        lines.push(fill(
            &said.slice_jobs,
            &[
                ("slice", &(number + 1).to_string()),
                ("first", &slice.asked.first.to_string()),
                ("last", &last.to_string()),
                ("pieces", &pieces),
                ("url", &slice.ran.run.url),
                ("jobs", &jobs.join("\n")),
            ],
        ));
    }
    let units: Vec<String> = (declared.metrics.iter())
        .map(|(metric, unit)| fill(&said.unit, &[("metric", metric), ("unit", unit)]))
        .collect();
    let mut wrote = vec![fill(
        &said.measured_title,
        &[("file", &declared.file), ("units", &units.join(&said.units_join))],
    )];
    for (number, slice) in ran.iter().enumerate() {
        let slice_number = (number + 1).to_string();
        wrote.push(match &slice.ran.results {
            Ok(table) if judged_table(&slice.ran).is_some() => fill(
                &said.kept,
                &[("slice", &slice_number), ("rows", &table.rows.len().to_string())],
            ),
            Ok(table) => fill(
                &said.measured,
                &[
                    ("slice", &slice_number),
                    ("rows", &table.rows.len().to_string()),
                    ("table", &output::fenced(&table.text)),
                ],
            ),
            Err(why) => fill(&said.unreadable, &[("slice", &slice_number), ("why", why)]),
        });
    }
    if ran.iter().any(|slice| judged_table(&slice.ran).is_some()) {
        wrote.push(fill(
            &said.kept_where,
            &[
                ("work", &request.work.0.to_string()),
                ("asking", &request.asking.name()),
                ("measure", measuring.name),
                ("again", &measuring.again.to_string()),
            ],
        ));
    }
    lines.push(wrote.join("\n"));
    lines.join("\n\n")
}

/// A job's name and what came of it, with how long it took where it ran to a conclusion, and its link. A job that
/// ran to a conclusion and has no time says GitHub gave none.
pub(super) fn job_line(words: &ResultWords, job: &Check) -> String {
    let link = job
        .url
        .as_ref()
        // default: a job with no link is shown with no link, and a job that ran to a conclusion with no time says that
        // GitHub gave none.
        .map_or(String::new(), |url| fill(&words.link, &[("url", url)]));
    let how = how_a_job_ended(words, &job.outcome, job.unsettled);
    let time = match (job.took, &job.outcome) {
        (Some(took), _) => fill(&words.time, &[("time", &took.to_string())]),
        (None, Outcome::Passed | Outcome::Failed(_)) => words.job_untimed.clone(),
        (None, _) => String::new(),
    };
    fill(
        &words.job,
        &[("name", &job.name), ("how", &how), ("time", &time), ("link", &link)],
    )
}

/// What became of a job or a step, in the words of a result: how it ended, or that it did not, and, for one GitHub
/// still listed as not ended after the time the engine waited for it, how long after its run was listed completed.
pub(super) fn how_a_job_ended(words: &ResultWords, outcome: &Outcome, unsettled: Option<Duration>) -> String {
    match outcome {
        Outcome::Passed => words.job_passed.clone(),
        Outcome::Failed(how) => fill(&words.job_failed, &[("how", how)]),
        Outcome::Broken(how) => fill(&words.job_broken, &[("how", how)]),
        Outcome::Unknown(Some(status)) => fill(&words.job_status_unrecognised, &[("status", status)]),
        Outcome::Unknown(None) => words.job_status_missing.clone(),
        Outcome::Pending | Outcome::Queued => match unsettled {
            Some(waited) => fill(
                &words.job_unsettled,
                &[("state", state_word(words, outcome)), ("waited", &super::span(waited))],
            ),
            None => words.job_pending.clone(),
        },
        Outcome::Skipped => words.job_skipped.clone(),
    }
}

/// The word for the state GitHub lists a job that is not ended in.
fn state_word<'a>(words: &'a ResultWords, outcome: &Outcome) -> &'a str {
    match outcome {
        Outcome::Queued => &words.state_queued,
        _ => &words.state_pending,
    }
}

/// The steps GitHub lists beneath a job, in its order, each as it ended and in what time: the title, then a line for each;
/// none where GitHub lists none.
pub(super) fn steps_said(words: &ResultWords, job: &Check) -> Vec<String> {
    if job.steps.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![words.job_steps_title.clone()];
    for step in &job.steps {
        let time = match step.took {
            Some(took) => fill(&words.time, &[("time", &took.to_string())]),
            None => String::new(),
        };
        let how = how_a_job_ended(words, &step.outcome, None);
        lines.push(fill(
            &words.job_step,
            &[("name", &step.name), ("how", &how), ("time", &time)],
        ));
    }
    lines
}

/// A job's line ([`job_line`]), beneath it `also` where it is said to be red on main as well, and beneath a job whose
/// log was read, what the step that failed it printed, whole, said as what a failed test said is, or why its log could
/// not be read, in one line. A job that ended with no verdict ([`unjudged`]) has its steps said first, so that the step it
/// was in is seen with what that step printed.
fn job_said(words: &ResultWords, job: &Check, ends: &[&StepEnd], also: Option<String>) -> String {
    let line = match also {
        Some(also) => format!("{}\n{also}", job_line(words, job)),
        None => job_line(words, job),
    };
    let Some(end) = ends.iter().find(|end| end.job == job.id) else {
        return line;
    };
    let line = match unjudged(job) {
        true => std::iter::once(line)
            .chain(steps_said(words, job))
            .collect::<Vec<_>>()
            .join("\n"),
        false => line,
    };
    let below = match &end.said {
        Ok(said) => output::said(&words.output, said),
        Err(why) => {
            let why: Vec<&str> = why.split_whitespace().collect();
            fill(&words.log_unreadable, &[("why", &why.join(" "))])
        }
    };
    format!("{line}\n{below}")
}

/// What became of a check the fast workflow runs by name, on one run of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CheckCame {
    /// Its job passed.
    Passed,
    /// Its job failed.
    Failed,
    /// No job of the name ran to a verdict: none is in the run, or one was skipped.
    NotRun,
}

/// What became of the check `name` on the runs.
fn check_came(ran: &[Ran], name: &str) -> CheckCame {
    let jobs: Vec<&Check> = (ran.iter().flat_map(|r| &r.jobs)).filter(|j| j.name == name).collect();
    match () {
        () if jobs.is_empty() => CheckCame::NotRun,
        () if jobs.iter().any(|j| matches!(j.outcome, Outcome::Failed(_))) => CheckCame::Failed,
        () if jobs.iter().all(|j| j.outcome == Outcome::Passed) => CheckCame::Passed,
        () => CheckCame::NotRun,
    }
}

/// Whether the test or the check `name` failed on the head of main, as what this process read there says, else as the
/// records said when the round began; none where neither says.
fn failed_there(seen: &Seen, known: Option<&Known>, name: &str, test: bool) -> Option<bool> {
    let (read, said) = match test {
        true => (seen.tests.get(name), known.and_then(|k| k.tests.get(name))),
        false => (seen.checks.get(name), known.and_then(|k| k.checks.get(name))),
    };
    read.copied().or_else(|| said.map(|passed| !passed))
}

/// Whether the full workflow `name` failed on the head of main, a job of its run failing there, as what this process read
/// there says, else as the records said when the round began; none where neither says.
fn workflow_failed_there(seen: &Seen, known: Option<&Known>, name: &str) -> Option<bool> {
    let said = known.and_then(|known| known.workflows.get(name));
    seen.workflows.get(name).copied().or_else(|| said.map(|passed| !passed))
}

impl Ran {
    /// Whether the run is one the check does not pass as it stands: a test failed, a job did not pass, or its results
    /// could not be read. A run cancelled as called off is none: it judged nothing.
    fn red(&self) -> bool {
        self.cut != Cut::CalledOff && (self.results.is_err() || failed_case(self) || self.jobs.iter().any(red_job))
    }
}

/// Whether a run's results hold a test that failed; none where they could not be read.
fn failed_case(one: &Ran) -> bool {
    (one.results.as_ref()).is_ok_and(|run| run.cases.iter().any(|c| c.outcome == results::Outcome::Failed))
}

/// The ids of the jobs whose logs are read: those the reader found red with nothing to say why (`unexplained`), and the
/// jobs a runner took that ended with no verdict ([`unjudged`]), whose log says which step they were in. A run called off,
/// by a check that failed beside it or by the early judging, has none of the second, as every job of it was cancelled for a reason known.
pub(super) fn logs_to_read(cut: Cut, jobs: &[Check], mut unexplained: Vec<u64>) -> Vec<u64> {
    if cut != Cut::CalledOff {
        let others: Vec<u64> = (jobs.iter())
            .filter(|job| unjudged(job) && !unexplained.contains(&job.id))
            .map(|job| job.id)
            .collect();
        unexplained.extend(others);
    }
    unexplained
}

/// Whether a runner took the job and it ended with no verdict on the code, or GitHub did not say how it ended: it was
/// cancelled, say. Its steps and the log of the step it was in say where it stopped.
pub(super) fn unjudged(job: &Check) -> bool {
    job.runner.is_some() && matches!(job.outcome, Outcome::Broken(_) | Outcome::Pending | Outcome::Unknown(_))
}

/// Whether a job did not pass: one that did not run, its condition false, passed nothing and failed nothing.
fn red_job(job: &Check) -> bool {
    !matches!(job.outcome, Outcome::Passed | Outcome::Skipped)
}

/// How long a test took, as the results give it, in the words of the file; nothing where they give none. A test that
/// passed and took longer than `limit` says the limit too, in the words of the file.
fn time(words: &ResultWords, case: &Case, limit: Option<u64>) -> String {
    let over = match (limit, case.millis) {
        (Some(limit), Some(millis)) => case.outcome == results::Outcome::Passed && millis > limit,
        _ => false,
    };
    case.time
        .as_ref()
        // default: a test the results gave no time for is shown with no time words, the time being an optional detail
        // of the line.
        .map_or(String::new(), |time| match (over, limit) {
            (true, Some(limit)) => fill(&words.time_over, &[("time", time), ("line", &seconds(limit))]),
            _ => fill(&words.time, &[("time", time)]),
        })
}

/// A test as a line of what became of it and how long it took, and what a failed one said beneath it.
fn case_lines(words: &ResultWords, case: &Case, also: Option<String>, limit: Option<u64>) -> Vec<String> {
    let failed_as;
    let became = match case.outcome {
        results::Outcome::Passed => &words.passed,
        results::Outcome::Failed => match &case.kind {
            Some(kind) => {
                failed_as = fill(&words.failed_as, &[("kind", kind)]);
                &failed_as
            }
            None => &words.failed,
        },
        results::Outcome::Skipped => &words.skipped,
        results::Outcome::Stopped => &words.stopped,
        results::Outcome::NotStarted => &words.not_started,
    };
    let mut lines = vec![fill(
        &words.test,
        &[
            ("name", &case.test.name),
            ("became", became),
            ("time", &time(words, case, limit)),
        ],
    )];
    lines.extend(also);
    if matches!(case.outcome, results::Outcome::Failed | results::Outcome::Skipped)
        && let Some(said) = &case.said
    {
        lines.push(output::said(&words.output, said));
    }
    lines
}

/// A unit a run could not build, as the line of a test that did not pass.
fn unbuilt_line(words: &ResultWords, unit: &results::Unbuilt) -> String {
    let why = fill(&words.unit_not_built, &[("unit", &unit.unit), ("why", &unit.why)]);
    fill(
        &words.test,
        &[
            ("name", &unit.unit),
            ("became", &fill(&words.not_built, &[("why", &why)])),
            ("time", ""),
        ],
    )
}

/// What a run of the fast workflow reported that the request did not name, as the lines of what did not pass and of what
/// the budget kept from passing or failing: each test of another name that failed, was stopped or was not started, and
/// each unit the run could not build that no named test already says (a named test the run has no result for says every
/// unit it did not build), and how many tests of other names did not pass. A test that passed or was skipped is left out, and so is a test a name names, which
/// `test_lines` says.
fn unnamed_lines(
    words: &ResultWords,
    run: &results::Run,
    rows: &[results::Row<'_>],
    on_main: Option<&OnMain<'_>>,
    limit: Option<u64>,
) -> (Vec<String>, Vec<String>, usize) {
    let named: BTreeSet<&str> = rows.iter().map(|row| row.named.trim()).collect();
    let (mut red, mut kept) = (Vec::new(), Vec::new());
    let mut failing = 0;
    for case in run.cases.iter().filter(|case| !named.contains(case.test.name.as_str())) {
        failing += usize::from(!matches!(
            case.outcome,
            results::Outcome::Passed | results::Outcome::Skipped
        ));
        match case.outcome {
            results::Outcome::Passed | results::Outcome::Skipped => {}
            results::Outcome::Failed => red.extend(case_lines(
                words,
                case,
                on_main.and_then(|red| red.said(words, case)),
                limit,
            )),
            results::Outcome::Stopped | results::Outcome::NotStarted => {
                kept.extend(case_lines(words, case, None, limit))
            }
        }
    }
    if !rows.iter().any(|row| row.became == Became::NotBuilt) {
        red.extend(run.unbuilt.iter().map(|unit| unbuilt_line(words, unit)));
    }
    (red, kept, failing)
}

/// What is said beneath the line of a name no test of the run has: the tests of the commit a runner says have the
/// closest names, that it holds nothing close, or that it said nothing of the name, so that a runner that does not say
/// is not taken for one that looked and found none.
fn near_line(words: &ResultWords, named: &str, run: &results::Run) -> String {
    match run.unfound.get(named.trim()) {
        Some(near) if !near.is_empty() => fill(&words.nearest_in_commit, &[("names", &near.join(", "))]),
        Some(_) => words.none_near_in_commit.clone(),
        None => words.no_near_said.clone(),
    }
}

/// A test an agent named, as the lines of the tests of the run it names, or of why none is.
fn test_lines(
    words: &ResultWords,
    row: &results::Row<'_>,
    run: &results::Run,
    on_main: Option<&OnMain<'_>>,
    limit: Option<u64>,
) -> Vec<String> {
    let mut lines = Vec::new();
    match row.became {
        Became::NotRun | Became::NotBuilt => {
            let why = if row.became == Became::NotRun {
                words.no_such_test.clone()
            } else {
                let units: Vec<String> = (run.unbuilt.iter())
                    .map(|u| fill(&words.unit_not_built, &[("unit", &u.unit), ("why", &u.why)]))
                    .collect();
                fill(&words.no_such_test_unbuilt, &[("units", &units.join("; "))])
            };
            let became = fill(
                if row.became == Became::NotRun {
                    &words.not_run
                } else {
                    &words.not_built
                },
                &[("why", &why)],
            );
            lines.push(fill(
                &words.test,
                &[("name", row.named), ("became", &became), ("time", "")],
            ));
            if row.became == Became::NotRun {
                lines.push(near_line(words, row.named, run));
            }
        }
        // Why it did not run, where the results say, is what the one who asked can act on.
        Became::Skipped if row.matched.iter().any(|case| case.said.is_some()) => {
            for case in &row.matched {
                lines.extend(case_lines(words, case, None, limit));
            }
        }
        Became::Skipped => {
            let became = fill(&words.not_run, &[("why", &words.all_skipped)]);
            lines.push(fill(
                &words.test,
                &[("name", row.named), ("became", &became), ("time", "")],
            ));
        }
        // The budget's own words say why a test did not start, which is no failure and has no output to give.
        Became::NotStarted => {
            lines.push(fill(
                &words.test,
                &[("name", row.named), ("became", &words.not_started), ("time", "")],
            ));
        }
        Became::Passed | Became::Failed | Became::Stopped => {
            for case in &row.matched {
                lines.extend(case_lines(
                    words,
                    case,
                    on_main.and_then(|red| red.said(words, case)),
                    limit,
                ));
            }
        }
    }
    lines
}

/// What one listing of the runners says of a machine: the online runners with its label, each once by its name with
/// whether it is busy (a runner the repository lists may be listed by its organisation too), and the lists that could
/// not be read, each with whose it is and GitHub's words for why.
struct OnLabel {
    /// The repository the listing is of, by its full name.
    source: String,
    runners: Vec<(String, Option<bool>)>,
    unreadable: Vec<UnreadableLayer>,
}

/// The busy runners the known assignments leave unaccounted for. With incomplete assignments, keep the unassigned
/// jobs active on both sides of this sample so a later assignment can explain it.
enum Attribution {
    Checked(Vec<String>),
    Incomplete {
        runners: Vec<String>,
        active_jobs: Vec<u64>,
    },
}

/// Jobs already seen for this measurement slice, including those a later response leaves out.
/// The last listing that saw each runner idle can be compared with the job's end once its runner is known.
#[derive(Default)]
struct MeasurementJobs {
    listing: usize,
    jobs: BTreeMap<u64, JobAssignment>,
    idle_at: BTreeMap<String, usize>,
}

#[derive(Default)]
struct JobAssignment {
    runner: Option<String>,
    /// The first runner listing that can follow the job's confirmed end.
    ended_before: Option<usize>,
}

impl MeasurementJobs {
    fn note_jobs(&mut self, jobs: &[Check]) {
        for job in jobs {
            if job.outcome == Outcome::Skipped {
                self.jobs.remove(&job.id);
                continue;
            }
            let assignment = self.jobs.entry(job.id).or_default();
            if let Some(runner) = job.runner.as_deref().filter(|name| !name.trim().is_empty())
                && assignment.runner.as_deref() != Some(runner)
            {
                assignment.runner = Some(runner.to_owned());
            }
            if job.outcome.ended() {
                assignment.ended_before.get_or_insert(self.listing + 1);
            } else if matches!(job.outcome, Outcome::Pending | Outcome::Queued) {
                assignment.ended_before = None;
            }
        }
    }

    /// Both queue checks and interference checks can show a runner idle, including in a partial listing.
    fn note_runners(&mut self, listing: &OnLabel) {
        self.listing += 1;
        for (name, busy) in &listing.runners {
            if *busy == Some(false) && !name.trim().is_empty() {
                self.idle_at.insert(name.clone(), self.listing);
            }
        }
    }

    fn released(&self, assignment: &JobAssignment, runner: &str) -> bool {
        assignment
            .ended_before
            .zip(self.idle_at.get(runner))
            .is_some_and(|(ended, idle)| ended <= *idle)
    }
}

/// Each set of job IDs belongs to the samples those jobs spanned. A later assignment explains a sample only if it
/// puts a job from that set on its busy runner. An empty set has no jobs that can explain those samples later.
fn resolve_runner_assignments(unresolved: &mut BTreeMap<Vec<u64>, BTreeSet<String>>, jobs: &[Check]) {
    unresolved.retain(|active_jobs, runners| {
        for job in jobs {
            if active_jobs.contains(&job.id)
                && let Some(runner) = &job.runner
            {
                runners.remove(runner);
            }
        }
        !runners.is_empty()
    });
}

impl OnLabel {
    /// Whether any runner is online, even if the listing is incomplete.
    fn online(&self) -> Online {
        match (self.runners.is_empty(), self.unreadable.is_empty()) {
            (false, _) => Online::Yes,
            (true, true) => Online::No,
            (true, false) => Online::Unknown(self.reasons()),
        }
    }

    /// Whether every runner says whether it is busy.
    fn known(&self) -> bool {
        self.runners.iter().all(|(_, busy)| busy.is_some())
    }

    /// The busy runners, or why the listing cannot say which are busy.
    fn busy(&self, machine: &str) -> Result<impl Iterator<Item = &str>, Failed> {
        if !self.unreadable.is_empty() {
            return Err(Failed::passing(format!(
                "GitHub did not list the runners of the machine {machine}: {}",
                self.reasons()
            )));
        }
        if let Some((name, _)) = self.runners.iter().find(|(_, busy)| busy.is_none()) {
            return Err(Failed::passing(format!(
                "GitHub did not say whether the runner {name} of the machine {machine} is busy"
            )));
        }
        Ok(self
            .runners
            .iter()
            .filter_map(|(name, busy)| (*busy == Some(true)).then_some(name.as_str())))
    }

    /// The busy runners whose names can be compared with job assignments, or why the listing cannot name them all.
    fn busy_for_attribution(&self, machine: &str) -> Result<impl Iterator<Item = &str>, Failed> {
        let busy = self.busy(machine)?;
        if self
            .runners
            .iter()
            .any(|(name, busy)| *busy == Some(true) && name.trim().is_empty())
        {
            return Err(Failed::passing(format!(
                "GitHub did not name a busy runner on the machine {machine}"
            )));
        }
        Ok(busy)
    }

    /// Busy runners with no known assignment to the measurement's run, where the sample overlaps it. An unassigned
    /// job that may have run or may be starting leaves attribution incomplete. A completed job may still explain a
    /// busy runner until a runner read has seen it idle after the job was seen finished.
    fn beside(
        &self,
        machine: &str,
        jobs: &[Check],
        jobs_before: &[Check],
        measurement_jobs: &MeasurementJobs,
    ) -> Result<Option<Attribution>, Failed> {
        let busy = self.busy_for_attribution(machine)?;
        let active_during = |job: &Check| {
            job.outcome == Outcome::Pending
                && jobs_before
                    .iter()
                    .any(|before| before.id == job.id && before.outcome == Outcome::Pending)
        };
        if !jobs.iter().any(active_during) {
            return Ok(None);
        }
        let mut own = BTreeSet::new();
        let mut complete = true;
        for assignment in measurement_jobs.jobs.values() {
            if let Some(name) = assignment.runner.as_deref() {
                if !measurement_jobs.released(assignment, name) {
                    own.insert(name);
                }
            } else {
                complete = false;
            }
        }
        let mut runners: Vec<String> = busy.filter(|name| !own.contains(name)).map(str::to_string).collect();
        runners.sort();
        if complete || runners.is_empty() {
            Ok(Some(Attribution::Checked(runners)))
        } else {
            let mut active_jobs: Vec<_> = jobs
                .iter()
                .filter(|job| {
                    active_during(job)
                        && measurement_jobs
                            .jobs
                            .get(&job.id)
                            .is_some_and(|assignment| assignment.runner.is_none())
                })
                .map(|job| job.id)
                .collect();
            active_jobs.sort_unstable();
            Ok(Some(Attribution::Incomplete { runners, active_jobs }))
        }
    }

    /// How many runners are known to be idle: at least that many where a list could not be read, and none counted among
    /// those that do not say whether they are busy.
    fn idle(&self) -> u32 {
        self.runners.iter().filter(|(_, busy)| *busy == Some(false)).count() as u32
    }

    /// What the listing tells the engine of the machine's load: the counts of the lists read, and the lists not read. A
    /// count says it is of the whole machine where every list was read, so that a runner that does not say whether it is
    /// busy leaves none there; where a list was not read the count is already said to be at least that many, which such a
    /// runner, counted online and not known busy, keeps true.
    fn seen(&self) -> Option<RunnersSeen> {
        (self.known() || !self.unreadable.is_empty()).then(|| RunnersSeen {
            source: self.source.clone(),
            online: self.runners.len(),
            busy: self.runners.iter().filter(|(_, busy)| *busy == Some(true)).count(),
            unreadable: self.unreadable.clone(),
        })
    }

    /// The lists that could not be read, each with whose it is and GitHub's words for why, joined.
    fn reasons(&self) -> String {
        unreadable_said(&self.unreadable)
    }
}

/// The lists of runners that could not be read, each as whose it is and GitHub's words for why, joined by `; `.
pub(super) fn unreadable_said(unreadable: &[UnreadableLayer]) -> String {
    let said: Vec<String> = (unreadable.iter())
        .map(|unreadable| {
            let kind = match unreadable.layer.kind {
                LayerKind::Repository => "the repository",
                LayerKind::Organisation => "the organisation",
            };
            format!("the runners of {kind} {}: {}", unreadable.layer.name, unreadable.why)
        })
        .collect();
    said.join("; ")
}

/// The online runners with the machine's label in one listing of the runners, and why each list that could not be read
/// could not. The label is compared ignoring the case.
fn online_with_label(listed: &Runners, machine: &str) -> OnLabel {
    let mut runners: Vec<(String, Option<bool>)> = Vec::new();
    let mut unreadable = Vec::new();
    // default: the first part of a split of the repository's full name always exists, the owner's.
    let organisation = listed.named.split('/').next().unwrap_or_default();
    let layers = [
        (LayerKind::Repository, listed.named.as_str(), Some(&listed.repository)),
        (LayerKind::Organisation, organisation, listed.organisation.as_ref()),
    ];
    for (kind, name, layer) in layers {
        match layer {
            None => {}
            Some(Ok(layer)) => {
                for runner in layer
                    .iter()
                    .filter(|r| r.online && r.labels.iter().any(|label| label.eq_ignore_ascii_case(machine)))
                {
                    if runner.name.is_empty() || !runners.iter().any(|(name, _)| *name == runner.name) {
                        runners.push((runner.name.clone(), runner.busy));
                    }
                }
            }
            Some(Err(why)) => unreadable.push(UnreadableLayer {
                layer: RunnerLayer {
                    kind,
                    name: name.to_string(),
                },
                why: why.clone(),
            }),
        }
    }
    OnLabel {
        source: listed.named.clone(),
        runners,
        unreadable,
    }
}

#[cfg(test)]
mod machines {
    use decide::RunId;

    use super::*;

    fn job(name: &str, labels: &[&str]) -> Check {
        Check {
            id: 1,
            name: name.to_string(),
            outcome: Outcome::Passed,
            url: None,
            took: Some(60),
            queued: Some(2),
            labels: labels.iter().map(|label| label.to_string()).collect(),
            runner: None,
            created: None,
            failed_step: None,
            unsettled: None,
            steps: Vec::new(),
            cut_after: None,
        }
    }

    fn case(job: &str, name: &str, machine: Option<&str>) -> Case {
        Case {
            test: results::Reported {
                unit: "carry".to_string(),
                name: name.to_string(),
            },
            job: job.to_string(),
            outcome: results::Outcome::Passed,
            ended: None,
            kind: None,
            said: None,
            time: Some("0.1".to_string()),
            millis: Some(100),
            machine: machine.map(str::to_string),
        }
    }

    // A job whose label differs from the declared runner only in case is on that machine, named as the declaration names
    // it, for the job's own record and for the tests it reported alike, as the runners' list counts it. Fails where one
    // of the two takes the label as written, or leaves the job on no machine.
    #[test]
    fn a_label_that_differs_only_in_case_is_the_same_machine_for_a_job_and_for_its_tests() {
        let same = job("test", &["self-hosted", "14900K"]);
        assert_eq!(job_machine(&same, "14900k"), Some("14900k".to_string()));
        assert_eq!(machine_of(Some(&same), "14900k", None), Some("14900k".to_string()));
        let other = job("elsewhere", &["self-hosted", "other"]);
        assert_eq!(job_machine(&other, "14900k"), None);
        assert_eq!(machine_of(Some(&other), "14900k", Some(&"said".to_string())), None);
    }

    // Reference: the file's convention (results.rs, header): a test is of the machine its job ran on: the declared runner
    // name where the job ran on a self-hosted runner that has the label, none where it ran on a self-hosted runner that
    // does not, and what its file says where it ran on a machine of the host's. Fails where a hosted job is given the
    // declared name, or a self-hosted job takes what its file says, or a self-hosted job without the label is given one.
    #[test]
    fn a_test_is_of_the_machine_its_job_ran_on_by_the_runners_label_or_by_what_its_file_says() {
        let run = Run {
            source: None,
            id: 1,
            title: "run".to_string(),
            started: true,
            completed: true,
            conclusion: None,
            url: "https://github.example/actions/runs/1".to_string(),
            took: Some(90),
            cancelled_after: None,
            created: 0,
            attempt: Some(1),
        };
        let ran = Ran {
            machine: "14900k".to_string(),
            why: Why::Only,
            run,
            jobs: vec![
                job("test 1 of 3", &["self-hosted", "14900k"]),
                job("elsewhere", &["self-hosted", "other"]),
                job("tree", &["ubuntu-24.04"]),
                job("ci / build", &["self-hosted", "14900k"]),
            ],
            steps: Vec::new(),
            step_machine_problems: BTreeMap::new(),
            unmatched: Vec::new(),
            cut: Cut::Never,
            results: Ok(results::Run {
                cases: vec![
                    case("test 1 of 3", "a", Some("said by its own file")),
                    case("elsewhere", "b", Some("said by its own file")),
                    case("tree", "c", Some("AMD EPYC 7763, ubuntu-24.04 20261101.1")),
                    case("tree", "d", None),
                    case("not a job of the run", "e", Some("a file of no job")),
                    case("build", "f", None),
                ],
                ..results::Run::default()
            }),
            ends: Vec::new(),
            runner_check_problem: None,
        };
        let request = Request {
            work: WorkNumber(1),
            commit: "0123abc",
            asking: Asking::Round(RunId(1), 1),
            again: 0,
            runs: Runs::Own,
            given: crate::host::github::tests::no_given(),
            lot_input: None,
            reads: None,
        };
        let read = reading(&ran, Source::Full, "ci.yml", request, &[], None);
        let machines: Vec<(&str, Option<&str>)> = (read.tests.iter())
            .map(|t| (t.test.name, t.machine.map(MachineName::name)))
            .collect();
        assert_eq!(
            machines,
            [
                ("a", Some("14900k")),
                ("b", None),
                ("c", Some("AMD EPYC 7763, ubuntu-24.04 20261101.1")),
                ("d", None),
                ("e", Some("a file of no job")),
                ("f", Some("14900k")),
            ]
        );
    }

    // GitHub names a job of a called workflow `ci / test` and its results file `test`. Such a job with a failed test of
    // its own is explained by it, fails the commit by that test alone, and is where its steps ran. Fails where any of the
    // three compares the two names whole.
    #[test]
    fn a_job_of_a_called_workflow_is_matched_with_the_results_that_name_it_by_its_own_name() {
        let called = Check {
            outcome: Outcome::Failed("failure".to_string()),
            ..job("ci / test", &["self-hosted", "14900k"])
        };
        let ran = Ran {
            machine: "14900k".to_string(),
            why: Why::Only,
            run: Run {
                source: None,
                id: 1,
                title: "run".to_string(),
                started: true,
                completed: true,
                conclusion: None,
                url: "https://github.example/actions/runs/1".to_string(),
                took: Some(90),
                cancelled_after: None,
                created: 0,
                attempt: Some(1),
            },
            jobs: vec![called],
            steps: Vec::new(),
            step_machine_problems: BTreeMap::new(),
            unmatched: Vec::new(),
            cut: Cut::Never,
            results: Ok(results::Run {
                cases: vec![Case {
                    outcome: results::Outcome::Failed,
                    ..case("test", "a", None)
                }],
                reported: vec!["test".to_string()],
                ..results::Run::default()
            }),
            ends: Vec::new(),
            runner_check_problem: None,
        };
        assert_eq!(unexplained_red(&ran, &[], &[]), Vec::<&Check>::new());
        assert_eq!(
            step_machine("test", &ran.jobs, "14900k", Err("none reported".to_string())),
            Ok("14900k".to_string())
        );
        assert_eq!(
            failed_alone(&[ran], &[], &[]),
            Some((vec!["a".to_string()], Vec::new()))
        );
    }
}

#[cfg(test)]
#[path = "tests/rerun_cancellation.rs"]
mod rerun_cancellation;

#[cfg(test)]
mod deadline {
    use super::*;

    const NOW: u64 = 1_700_000_000_000;

    fn at(now: u64) -> Result<work::Time, String> {
        Ok(work::Time(now))
    }

    // The time a run must be over by is the time its dispatch is asked for at plus the time it may take, in whole
    // milliseconds, and the greatest a number holds is given. Fails where the time to take is cut to whole seconds,
    // or the sum is given short of what a number holds. Microseconds alone; the one test of the sum.
    #[test]
    fn the_deadline_is_the_time_of_the_dispatch_plus_the_time_the_run_may_take_in_whole_milliseconds() {
        assert_eq!(deadline_ms(at(NOW), Duration::from_secs(7)), Ok(NOW + 7_000));
        assert_eq!(deadline_ms(at(NOW), Duration::from_millis(60_001)), Ok(NOW + 60_001));
        assert_eq!(
            deadline_ms(at(u64::MAX - 60_000), Duration::from_secs(60)),
            Ok(u64::MAX)
        );
        assert_eq!(deadline_ms(at(0), Duration::from_millis(u64::MAX)), Ok(u64::MAX));
    }

    // A deadline that cannot be given fails, and each way it cannot says so in words of its own: the clock cannot be
    // read, the time a run may take is more milliseconds than a number holds, and the time now with it is. Fails where
    // two of them are said alike, or one is given as a number. Microseconds alone; the one test of the three.
    #[test]
    fn a_deadline_that_cannot_be_given_says_which_of_three_ways_it_cannot() {
        let unreadable = deadline_ms(
            Err("the time cannot be read: the clock is set before 1970".to_string()),
            Duration::from_secs(1),
        )
        .unwrap_err();
        assert_eq!(
            unreadable,
            "the deadline of the run cannot be given: the time cannot be read: the clock is set before 1970"
        );
        let too_long = deadline_ms(at(NOW), Duration::from_secs(u64::MAX)).unwrap_err();
        assert_eq!(
            too_long,
            "the deadline of the run cannot be given: the time it may take, 18446744073709551615 seconds, is more \
             milliseconds than a number holds"
        );
        let past = deadline_ms(at(u64::MAX - 59_999), Duration::from_secs(60)).unwrap_err();
        assert_eq!(
            past,
            "the deadline of the run cannot be given: the time now, 18446744073709491616 milliseconds since 1970, and \
             the 60000 milliseconds the run may take together are more milliseconds than a number holds"
        );
    }

    fn declared(inputs: &[(&str, &str)]) -> Measurement {
        Measurement {
            about: String::new(),
            workflow: "measure.yml".to_string(),
            runners: vec!["14900k".to_string()],
            too_long: "1m".to_string(),
            slice_rounds: None,
            sides: Vec::new(),
            reference: String::new(),
            twin: String::new(),
            resolution: BTreeMap::new(),
            inputs: (inputs.iter())
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            open: Vec::new(),
            artifact: String::new(),
            file: String::new(),
            metrics: BTreeMap::new(),
            cores: None,
        }
    }

    fn plan_of<'a>(inputs: Inputs<'a>, call: &str) -> Plan<'a> {
        Plan {
            workflow: "measure.yml",
            results: "measurement",
            inputs,
            call: call.to_string(),
            limit: Duration::from_secs(3),
            runner: Some("14900k"),
            why: Why::Only,
            placed: None,
            measures: true,
            earlier: None,
            beside: None,
            part: None,
            notes: None,
            lookup: None,
            beside_first: None,
            early: None,
            rerun: None,
            names_no_test: false,
            found_only: false,
            first_attempt_only: false,
        }
    }

    fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
        (of.iter())
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    // A measurement's inputs are made as the dispatch is asked for, from the plan's call, machine and time to take: an
    // input that holds `{deadline_ms}` is the time then plus that time, the inputs the request set are not filled, and
    // where the time cannot be read there are no inputs. A declaration that holds no place, and the inputs of the fast
    // and the full workflows, do not ask for the time. Fails where the time is asked for in either of those, where
    // the time to take is not the plan's, or where an input the request set is filled. Microseconds alone; the one test
    // of how a plan makes its inputs.
    #[test]
    fn a_measurements_inputs_are_made_at_the_dispatch_and_ask_for_the_time_only_where_they_hold_the_place() {
        let set = BTreeMap::from([("passes".to_string(), "{deadline_ms}".to_string())]);
        let slice = Slice {
            first: 1,
            rounds: 6,
            pieces: Vec::new(),
        };
        let measured = |declared| {
            Inputs::Measured(Measured {
                declared,
                commit: "c0ffee",
                base: "ba5e",
                gate: true,
                slice: &slice,
                set: &set,
            })
        };
        let no_time = || -> Result<work::Time, String> { panic!("the time was asked for") };
        let mapped = declared(&[
            ("call", "{call}"),
            ("cutoff", "{deadline_ms}"),
            ("gate", "{gate}"),
            ("runner", "{runner}"),
        ]);
        let plan = plan_of(measured(&mapped), "f00d");
        let made = plan.dispatch_inputs(|| at(NOW)).unwrap();
        assert_eq!(
            made.into_owned(),
            pairs(&[
                ("call", "f00d"),
                ("cutoff", "1700000003000"),
                ("gate", "yes"),
                ("runner", "14900k"),
                ("passes", "{deadline_ms}"),
            ])
        );
        let unreadable = plan.dispatch_inputs(|| Err("no clock".to_string()));
        assert_eq!(
            unreadable.unwrap_err(),
            "the deadline of the run cannot be given: no clock"
        );
        let unmapped = declared(&[("call", "{call}"), ("runner", "{runner}")]);
        let plan = plan_of(measured(&unmapped), "f00d");
        let made = plan.dispatch_inputs(no_time).unwrap();
        assert_eq!(
            made.into_owned(),
            pairs(&[("call", "f00d"), ("runner", "14900k"), ("passes", "{deadline_ms}")])
        );
        let fixed = pairs(&[("tests", "a\n")]);
        let plan = plan_of(Inputs::Fixed(fixed.clone()), "f00d");
        let made = plan.dispatch_inputs(no_time).unwrap();
        assert_eq!(made.into_owned(), fixed);
    }
}

#[cfg(test)]
mod budgets {
    use super::*;

    fn step(name: &str, unit: &str, (millis, budget): (u64, Option<u64>)) -> results::Seconds {
        results::Seconds {
            job: "test".to_string(),
            directory: "test".to_string(),
            commit: None,
            command: "rust".to_string(),
            step: name.to_string(),
            unit: unit.to_string(),
            millis,
            budget,
            machine: None,
            status: None,
        }
    }

    fn row(name: &str) -> results::Budget {
        results::Budget {
            file: "budgets/rust.budgets.csv".to_string(),
            command: "rust".to_string(),
            step: name.to_string(),
            unit: String::new(),
            millis: 1250,
        }
    }

    fn job(outcome: Outcome) -> Check {
        Check {
            id: 1,
            name: "test".to_string(),
            outcome,
            url: None,
            took: Some(60),
            queued: Some(2),
            labels: Vec::new(),
            runner: None,
            created: None,
            failed_step: None,
            unsettled: None,
            steps: Vec::new(),
            cut_after: None,
        }
    }

    /// A run of a workflow with this job, whose files gave these steps and these rows of budgets that match none.
    fn ran(job: Check, steps: Vec<results::Seconds>, unmatched: Vec<results::Budget>) -> Ran {
        Ran {
            machine: "github".to_string(),
            why: Why::Only,
            run: Run {
                source: None,
                id: 1,
                title: "run".to_string(),
                started: true,
                completed: true,
                conclusion: None,
                url: "https://github.example/actions/runs/1".to_string(),
                took: Some(90),
                cancelled_after: None,
                created: 0,
                attempt: Some(1),
            },
            jobs: vec![job],
            results: Ok(results::Run::default()),
            steps,
            step_machine_problems: BTreeMap::new(),
            unmatched,
            ends: Vec::new(),
            runner_check_problem: None,
            cut: Cut::Never,
        }
    }

    // Reference: the words of the check (`flow/agents/acts/check.toml`). A step is over where it took more than its
    // budget: a step that took exactly its budget, or has none, is not; the unit of a step that has one is said and one
    // that has none is not. Fails where a step within its budget is given, one over it is not, or the words are not the
    // check's. Well under a second alone, which reads the check's words; the one test of which steps are over.
    #[test]
    fn a_step_is_over_where_it_took_more_than_its_budget_and_is_said_with_its_job_its_seconds_and_its_run() {
        let steps = vec![
            step("cargo", "", (40_500, Some(35_000))),
            step("compiling", "a", (3_000, Some(3_000))),
            step("compiling", "b", (3_000, Some(2_500))),
            step("linking", "", (2_000, None)),
        ];
        let run = ran(job(Outcome::Passed), steps, Vec::new());
        let said = budgets_of(&crate::acts::words().check, &[run]);
        let url = "https://github.example/actions/runs/1";
        assert_eq!(
            said.over,
            [
                format!(
                    "- the step `cargo` of `rust`, in the job `test`, took 40.5 s against its budget of 35 s ({url})"
                ),
                format!(
                    "- the step `compiling` of `rust` for the unit `b`, in the job `test`, took 3 s against its budget of 2.5 s ({url})"
                ),
            ]
        );
        assert_eq!(said.unmatched, Vec::<String>::new());
    }

    // A budget that no step of a run matches is said where every run came whole: its results read, not cut by the engine,
    // and every job passed. Where a job did not pass (it failed, was skipped, ended without judging, or is not ended), or
    // the engine cut the run, or its results could not be read, the steps of that job may be what is missing, and the
    // row is not said, of that run or of any beside it; a step that was read is still judged. Fails where a row is said of
    // a run that did not come whole, or is not said of one that did.
    #[test]
    fn a_budget_matching_no_step_is_said_only_where_every_run_came_whole() {
        let check = &crate::acts::words().check;
        let line = "- the step `gone` of `rust`, budget 1.25 s, in `budgets/rust.budgets.csv`".to_string();
        let whole = || ran(job(Outcome::Passed), Vec::new(), vec![row("gone")]);
        assert_eq!(budgets_of(check, &[whole()]).unmatched, [line]);
        let broken = [
            Outcome::Failed("failure".to_string()),
            Outcome::Skipped,
            Outcome::Broken("cancelled".to_string()),
            Outcome::Pending,
            Outcome::Queued,
            Outcome::Unknown(None),
        ];
        for outcome in broken {
            let said = budgets_of(check, &[ran(job(outcome.clone()), Vec::new(), vec![row("gone")])]);
            assert_eq!(said.unmatched, Vec::<String>::new(), "{outcome:?}");
            // Another run beside it that came whole does not say its own row either.
            let beside = budgets_of(check, &[whole(), ran(job(outcome.clone()), Vec::new(), Vec::new())]);
            assert_eq!(beside.unmatched, Vec::<String>::new(), "{outcome:?}");
        }
        for cut in [Cut::OverLimit, Cut::Unended, Cut::CalledOff] {
            let mut run = whole();
            run.cut = cut;
            assert_eq!(budgets_of(check, &[run]).unmatched, Vec::<String>::new(), "{cut:?}");
        }
        let mut unreadable = whole();
        unreadable.results = Err("no JUnit".to_string());
        assert_eq!(budgets_of(check, &[unreadable]).unmatched, Vec::<String>::new());
        // A step that was read is judged whether or not the run came whole.
        let over = vec![step("cargo", "", (40_500, Some(35_000)))];
        let failed = ran(job(Outcome::Failed("failure".to_string())), over, vec![row("gone")]);
        let said = budgets_of(check, &[failed]);
        assert_eq!((said.over.len(), said.unmatched.len()), (1, 0));
    }
}

#[cfg(test)]
mod early_judging {
    #[tokio::test]
    async fn a_failed_job_and_a_failed_tail_attempt_supply_no_signal_or_extra_listing() {
        use crate::host::github::tests::Hub;
        use crate::host::prefix::Checks;
        use std::sync::Arc;

        let hub = Hub::new();
        let github = hub.github();
        let commit = hub.main_on_github();
        github.runs_go_on();
        github.attempt_of("ci.yml", 2, Some(2));
        for call in ["pass", "pending", "tail"] {
            github
                .dispatch(
                    "ci.yml",
                    "main",
                    &[("commit".into(), commit.clone()), ("call".into(), call.into())],
                )
                .await
                .unwrap();
        }
        github.title_run(1000, "a [pass]".into());
        github.title_run(1001, "a [pending]".into());
        github.title_run(1002, "a [tail]".into());
        github.set_run_conclusion(1000, "success");
        github.of_workflow(
            "ci.yml",
            &commit,
            vec![Check {
                id: 1,
                name: "proof".into(),
                outcome: Outcome::Failed("failure".into()),
                url: None,
                took: Some(1),
                queued: Some(0),
                labels: Vec::new(),
                runner: None,
                created: None,
                failed_step: None,
                unsettled: None,
                steps: Vec::new(),
                cut_after: None,
            }],
            None,
        );
        let jobs = hub
            .host
            .jobs_of(1001_u64, Duration::ZERO, &Stop::never())
            .await
            .unwrap()
            .unwrap();
        assert!(jobs.iter().any(red_job));

        let checks = Arc::new(Checks::default());
        checks.open(work::PrefixCompletion {
            tail_work: 4,
            tail_run: decide::RunId(9),
            works: vec![2, 3, 4],
        });
        checks.expect(
            BTreeMap::from([("ci.yml".into(), vec!["[pass]".into(), "[pending]".into()])]),
            vec!["prefix".into(), "second".into()],
        );
        let mut observing = Stop::never();
        observing.watch_prefixes(checks.clone(), true);
        let ordinary = Stop::never();
        for stop in [&ordinary, &observing] {
            let before = github.calls().len();
            let (runs, _, _) = hub
                .host
                .runs_for("ci.yml", "[tail]", Duration::ZERO, Seeking::Asked, stop)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(runs.len(), 1);
            assert!(!runs[0].completed);
            assert_eq!(&github.calls()[before..], ["runs"]);
            assert_eq!(checks.reserved_branch(0), None);
        }
        github.set_run_conclusion(1001, "success");
        github.set_run_conclusion(1002, "failure");
        let before = github.calls().len();
        let (runs, _, _) = hub
            .host
            .runs_for("ci.yml", "[tail]", Duration::ZERO, Seeking::Asked, &observing)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(runs[0].attempt, Some(2));
        assert!(runs[0].completed && runs[0].conclusion.as_deref() == Some("failure"));
        assert_eq!(&github.calls()[before..], ["runs"]);
        assert_eq!(checks.reserved_branch(0), None);

        github.set_run_conclusion(1001, "failure");
        hub.host
            .runs_for("ci.yml", "[tail]", Duration::ZERO, Seeking::Asked, &observing)
            .await
            .unwrap();
        assert_eq!(checks.reserved_branch(0).as_deref(), Some("prefix"));
    }

    #[tokio::test]
    async fn replacement_reads_an_ended_ordinary_run_even_when_called_off() {
        let hub = crate::host::github::tests::Hub::new();
        let given = hub.host.given();
        let full = &given.ci.as_ref().unwrap().full;
        let commit = hub.main_on_github();
        hub.green(&commit);
        let request = Request {
            work: WorkNumber(3),
            commit: &commit,
            asking: Asking::Round(decide::RunId(7), 2),
            again: 0,
            runs: Runs::Own,
            given: &given,
            lot_input: None,
            reads: None,
        };
        let call = hub.host.call(request, "ci.yml");
        hub.github()
            .dispatch(
                "ci.yml",
                "main",
                &[("commit".into(), commit.clone()), ("call".into(), call)],
            )
            .await
            .unwrap();
        let (early, _) = tokio::sync::watch::channel(Reds {
            called_off: BTreeSet::from([0]),
            listed_ended: BTreeSet::from([0]),
            ..Reds::default()
        });
        let fresh = tokio::sync::OnceCell::new();
        let on = Wait {
            full,
            workflow: "ci.yml",
            part: 0,
            placement: FullPlacement::NewDispatches(&fresh),
            limit: Duration::from_secs(30),
            named: &[],
            beside_first: None,
            early: Some(&early),
            lookup_failed: &Lookup::default(),
            first_attempt_only: false,
        };
        let settled = hub
            .host
            .settle_replacement(on, request, &commit, &Stop::never())
            .await
            .unwrap()
            .unwrap()
            .expect("the ended ordinary run belongs to the verdict");
        assert!(settled.whole);
        assert_eq!(settled.first.run.id, 1000);
        assert_eq!(
            hub.github().calls().iter().filter(|&&call| call == "dispatch").count(),
            1
        );
    }

    #[test]
    fn adoption_binds_the_full_fast_input_list_runner_and_lot() {
        use crate::host::github::tests::Hub;
        use crate::host::prefix::Checks;
        use decide::RunId;
        use std::sync::Arc;

        let hub = Hub::new();
        let given = hub.host.given();
        let mut fast = given.ci.as_ref().unwrap().fast.clone();
        fast.budget_input = "budget".into();
        fast.work_input = "work".into();
        let searched = SearchRuns {
            work: WorkNumber(4),
            asking: Asking::Round(RunId(9), 1),
            workflows: &[],
        };
        let request = Request {
            work: WorkNumber(2),
            commit: "prefix",
            asking: Asking::Round(RunId(3), 1),
            again: 0,
            runs: Runs::First,
            given: &given,
            lot_input: None,
            reads: Some(searched),
        };
        let named = Named {
            checks: vec!["lint".into()],
            ..Named::default()
        };
        let ordinary = hub.host.fast_call(request, &fast.workflow, &Selection::new(&named));
        let mut stop = Stop::never().test_time(Some(500.0));
        let lot = work::PrefixCompletion {
            tail_work: 4,
            tail_run: RunId(9),
            works: vec![1, 2, 3, 4],
        };
        let checks = Arc::new(Checks::default());
        checks.open(lot.clone());
        stop.watch_prefixes(checks.clone(), false);
        let inputs = fast_inputs(&fast, request, &named, &ordinary, HOSTED, Some(30), &stop).unwrap();
        let run = EarlyRun {
            workflow: fast.workflow.clone(),
            call: hub.host.prefix_call(&lot, &ordinary, &inputs).unwrap(),
        };
        stop.begin_dispatch(
            &run.workflow,
            &run.call,
            DispatchTime {
                at: None,
                sent: None,
                limit: None,
            },
            Some(HOSTED),
            Some(request.commit),
        );
        let intent = PrefixDispatch {
            lot: lot.clone(),
            commit: Some(request.commit.into()),
            runner: Some(HOSTED.into()),
            pending: None,
            adopted: false,
            retired: false,
        };
        stop.note_prefix_dispatch(run.clone(), intent.clone());
        assert_eq!(
            inputs.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(),
            [
                "commit",
                "call",
                "runner",
                "tests",
                "checks",
                "test_stop",
                "budget",
                "work"
            ]
        );
        let matched = hub
            .host
            .adopt_prefix(&run.workflow, &fast.runners, request, &ordinary, &stop, |_| {
                Ok(inputs.clone())
            });
        assert_eq!(matched.as_deref(), Some(run.call.as_str()));

        for index in 0..inputs.len() {
            for change_name in [false, true] {
                let mut changed = inputs.clone();
                let pair = &mut changed[index];
                if change_name {
                    pair.0.push_str("_changed");
                } else {
                    pair.1.push('2');
                }
                let matched = hub
                    .host
                    .adopt_prefix(&run.workflow, &fast.runners, request, &ordinary, &stop, |_| {
                        Ok(changed.clone())
                    });
                assert_eq!(matched, None, "{changed:?}");
            }
        }
        for request in [
            Request {
                commit: "different",
                ..request
            },
            Request { again: 1, ..request },
        ] {
            let matched = hub
                .host
                .adopt_prefix(&run.workflow, &fast.runners, request, &ordinary, &stop, |_| {
                    Ok(inputs.clone())
                });
            assert_eq!(matched, None);
        }
        let matched = hub
            .host
            .adopt_prefix(&run.workflow, &[], request, &ordinary, &stop, |_| Ok(inputs.clone()));
        assert_eq!(matched, None, "the original runner is no longer allowed");
        stop.note_prefix_dispatch(
            run.clone(),
            PrefixDispatch {
                runner: None,
                ..intent.clone()
            },
        );
        let matched = hub
            .host
            .adopt_prefix(&run.workflow, &fast.runners, request, &ordinary, &stop, |_| {
                Ok(inputs.clone())
            });
        assert_eq!(matched, None, "the original runner is unknown");

        stop.note_prefix_dispatch(run.clone(), intent);
        checks.open(work::PrefixCompletion {
            works: vec![1, 2, 5, 4],
            ..lot
        });
        let matched = hub
            .host
            .adopt_prefix(&run.workflow, &fast.runners, request, &ordinary, &stop, |_| {
                Ok(inputs.clone())
            });
        assert_eq!(matched, None, "the prefix now belongs to another lot");
    }

    #[test]
    fn prefix_evidence_requires_a_unique_completed_first_attempt() {
        use super::{Run, Stop, prefix_evidence};
        use crate::host::prefix::Evidence::{Failed, Passed, Unknown};

        let stop = Stop::never();
        let first = Run {
            source: None,
            id: 1,
            title: "proof prefix-call".into(),
            started: true,
            completed: true,
            conclusion: Some("success".into()),
            url: String::new(),
            took: None,
            cancelled_after: None,
            created: 0,
            attempt: Some(1),
        };
        let red = Run {
            source: None,
            id: 2,
            conclusion: Some("failure".into()),
            ..first.clone()
        };
        let unknown = [
            Run {
                completed: false,
                ..red.clone()
            },
            Run {
                conclusion: Some("cancelled".into()),
                ..red.clone()
            },
            Run {
                conclusion: None,
                ..red.clone()
            },
            Run {
                attempt: None,
                ..red.clone()
            },
            Run {
                attempt: Some(2),
                ..red.clone()
            },
        ];
        let read = |runs: &[Run], bound| prefix_evidence(runs, "prefix-call", bound, &stop);
        assert_eq!(read(&[], None), Unknown);
        assert_eq!(read(std::slice::from_ref(&first), None), Passed);
        assert_eq!(read(std::slice::from_ref(&red), None), Failed);
        assert_eq!(read(&[first.clone(), red.clone()], None), Unknown);
        assert_eq!(read(&[first, red.clone()], Some(2)), Failed);
        assert_eq!(read(std::slice::from_ref(&red), Some(3)), Unknown);
        for run in unknown {
            assert_eq!(read(std::slice::from_ref(&run), None), Unknown, "{run:?}");
        }
        stop.expect_rerun_attempt(red.id, 2);
        assert_eq!(prefix_evidence(&[red], "prefix-call", Some(2), &stop), Unknown);
    }

    use super::*;

    // Two runs had ended as the waits began, and one of them, which failed, is read: there is nothing to judge early until
    // the reading of the other is over, and there is once it is, though it gave no result, so that a cancelled run of a
    // third workflow is then not asked for anew. Fails where the judging does not wait for the other reading, or waits
    // for its result.
    #[test]
    fn a_red_run_is_judged_once_the_runs_that_had_ended_are_read_whether_or_not_a_read_failed() {
        let job = Check {
            id: 1,
            name: "proof".to_string(),
            outcome: Outcome::Failed("failure".to_string()),
            url: None,
            took: Some(60),
            queued: Some(0),
            labels: Vec::new(),
            runner: None,
            created: None,
            failed_step: None,
            unsettled: None,
            steps: Vec::new(),
            cut_after: None,
        };
        let first = Ran {
            machine: "github".to_string(),
            why: Why::Only,
            run: Run {
                source: None,
                id: 1,
                title: "run".to_string(),
                started: true,
                completed: true,
                conclusion: None,
                url: "https://github.example/actions/runs/1".to_string(),
                took: Some(90),
                cancelled_after: None,
                created: 0,
                attempt: Some(1),
            },
            jobs: vec![job],
            results: Ok(results::Run::default()),
            steps: Vec::new(),
            step_machine_problems: BTreeMap::new(),
            unmatched: Vec::new(),
            ends: Vec::new(),
            runner_check_problem: None,
            cut: Cut::Never,
        };
        let mut reds = Reds {
            listed_ended: BTreeSet::from([0, 1]),
            ..Reds::default()
        };
        reds.shows(0);
        let settled = Settled {
            first,
            again: None,
            done: None,
            summing: None,
            whole: true,
        };
        reds.settled.insert(0, settled);
        reds.finished.insert(0);
        assert!(!reds.due());
        // An opening scan of a completed speculative request must not make the new request hold the verdict.
        reds.shows(1);
        reds.abandon_prefix(1);
        assert!(reds.due());
        assert!(!reds.may_ask(1));
        reds.listed_ended.insert(1);
        assert!(!reds.due());
        reds.finished.insert(1);
        assert!(reds.due());
        assert!(!reds.may_ask(2));
    }
}
