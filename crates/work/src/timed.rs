//! What a run of the project's workflows said of how long each of its tests and jobs took, as the work's records keep
//! it: each run the host read, at a place of its own in the order of what happened to the work. Later tests and later
//! checks are judged by what earlier ones took (principle `judged-by-own-history`), so the times are kept as the host
//! read them, never as the words an agent was told.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Mutex, PoisonError};

use decide::{HaltId, RunId, Seq};
use serde::{Deserialize, Serialize};

/// Which kind of run of the project's CI a record is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// A run of the fast workflow, which a call of `run_tests` asked for: it runs only the tests and checks it names.
    Fast,
    /// The run of the fast workflow that a round of the check before the merge asks for on the commit it checks, beside
    /// the full workflows: it runs by name only the checks the project runs first (`ci.full.first_checks`).
    First,
    /// A run of the full workflows, which a round of the check before the merge asked for.
    Full,
    /// A host's run of the project's check command, which reads no JUnit: it has no job and no test, and says so by
    /// being the record of the run.
    Command,
    /// A run of a nightly workflow on main that no work asked for, with a reading for each commit of main it measured
    /// the seconds of steps at: it has no job and no test, and the commit it is a reading of stands on itself.
    Nightly,
    /// A run of a measurement's workflow, which a call of `run_tests` that named the measurement asked for: it has the
    /// jobs of the run and no test and no step, and says which measurement it is of ([`Reading::measure`]).
    Measure,
    /// A run that a step of the search for the first commit of a lot that fails asked for, on a commit of the lot
    /// before its last, of only what failed the last: the fast workflow's run of the tests and checks it names, or a
    /// full workflow's run, as its workflow says. It is no reading of main, and no run of the commit the check judged.
    Search,
    /// A full workflow's run on main's head that a round of the check or of the act `precheck` asked for, the commit it
    /// judged having failed that workflow only by jobs nothing of its own explains. The check's is a reading of main, of
    /// that workflow; one a round of `precheck` asked for is none.
    MainFull,
    /// A run of the workflows the project runs on a waiting work (`ci.full.precheck`), on a commit of the work on top of
    /// the works being checked, or on main alone. It is no reading of main, and no run of a commit the check judged.
    Precheck,
}

impl Source {
    /// The name the store keeps it by.
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Fast => "fast",
            Source::First => "first",
            Source::Full => "full",
            Source::Command => "command",
            Source::Nightly => "nightly",
            Source::Measure => "measure",
            Source::Search => "search",
            Source::MainFull => "main_full",
            Source::Precheck => "precheck",
        }
    }

    /// The source a name the store keeps names; none for any other.
    pub fn named(name: &str) -> Option<Source> {
        Source::ALL.into_iter().find(|s| s.as_str() == name)
    }

    /// Every source, each once.
    pub const ALL: [Source; 9] = [
        Source::Fast,
        Source::First,
        Source::Full,
        Source::Command,
        Source::Nightly,
        Source::Measure,
        Source::Search,
        Source::MainFull,
        Source::Precheck,
    ];

    /// Whether it is a run of the fast workflow, read as such: its jobs, its steps and the machine it was placed on are
    /// those of a fast run, whoever asked for it. Whether it is a request of the fast workflow, which the history of
    /// the fast requests holds, is another question (`driver::requests::is_request`). A step of a search's run is not
    /// read as one: it may be a full workflow's, and it runs on a commit another work made.
    pub fn of_fast_workflow(self) -> bool {
        matches!(self, Source::Fast | Source::First)
    }
}

/// What a job of a run came to, as the host records it: how long it took from its start to its end, how long it waited
/// for a runner before it started, whether it passed, and whether its name is a check the project's fast workflow runs
/// by name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub name: String,
    /// How long it took from its start to its end, in milliseconds; none where the host gave no time, and for a job
    /// whose time was not kept.
    pub millis: Option<u64>,
    /// How long it waited from when the host created it to when it started, in milliseconds, as the host records them;
    /// none where the host gave no usable time of either, and for a job read before this was kept.
    #[serde(default)]
    pub queued_millis: Option<u64>,
    /// Whether the job passed or failed, as its own conclusion; none where it came to neither, as one cancelled or
    /// skipped, and for a job read before this was kept: its conclusion is not known.
    #[serde(default)]
    pub passed: Option<bool>,
    /// Whether the job's name was one of the checks the project's fast workflow runs by name when the host read it.
    /// A fact beside `passed`: a job of another name, as the fast workflow's job of tests, is no check.
    #[serde(default)]
    pub named_check: bool,
    /// The machine it ran on, as the label the project declares for its runner, which the projects that share a machine
    /// name it by alike: `github` where it ran on a machine of GitHub's own, and none where the host did not say, as for
    /// a job read before this was kept.
    #[serde(default)]
    pub machine: Option<String>,
    /// The name GitHub gives the one runner that took it; none where no runner took it, GitHub gave none, and for a job
    /// read before this was kept.
    #[serde(default)]
    pub runner: Option<String>,
    /// When the host created it, in milliseconds since 1970; its start is this and `queued_millis` after it. None where
    /// the host gave no usable time, and for a job read before this was kept.
    #[serde(default)]
    pub created_at: Option<u64>,
    /// The name of the first step of the job that failed it, as the host gives the steps; none for a job that did not
    /// fail, where the host named no step that failed, and for a job read before this was kept.
    #[serde(default)]
    pub failed_step: Option<String>,
    /// Whether the job ended without judging the code, as one cancelled. Its time, where it has one, is how long it held
    /// its runner, and no length of a finished job. False for a job read before this was kept.
    #[serde(default)]
    pub cut_off: bool,
    /// The name of the first step a cut-off job ended in without a verdict; none for a job that was not cut off, where
    /// the host named no such step, and for a job read before this was kept.
    #[serde(default)]
    pub stopped_step: Option<String>,
}

/// What a test is called: the unit it is in (a test binary, a test file) and its name.
#[derive(Debug)]
pub struct Named {
    pub unit: &'static str,
    pub name: &'static str,
}

/// A test by its unit and name, held once for the process: every row of every reading that is of the test points at the
/// same entry, and so do the merged checks and whatever else keeps tests. Only [`NamedTest::of`] makes one, so no reader
/// or maker of a row can hold a copy of the texts. An entry lives as long as the process, as the store keeps every name
/// for good too. Equal handles are one entry; they sort as the pairs of unit and name do.
#[derive(Clone, Copy)]
pub struct NamedTest(&'static Named);

/// The tests named so far, by unit and then by name, the keys borrowed from the entries.
static TESTS: Mutex<BTreeMap<&'static str, BTreeMap<&'static str, NamedTest>>> = Mutex::new(BTreeMap::new());

impl NamedTest {
    /// The one entry for the test of this unit and name, made where this is the first time it is named.
    pub fn of(unit: &str, name: &str) -> NamedTest {
        // default: an entry is put in whole, so a poisoned lock is taken over.
        let mut tests = TESTS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&test) = tests.get(unit).and_then(|names| names.get(name)) {
            return test;
        }
        let unit: &'static str = match tests.get_key_value(unit) {
            Some((&held, _)) => held,
            None => Box::leak(unit.into()),
        };
        let name: &'static str = Box::leak(name.into());
        let test = NamedTest(Box::leak(Box::new(Named { unit, name })));
        tests.entry(unit).or_default().insert(name, test);
        test
    }
}

impl Deref for NamedTest {
    type Target = Named;

    fn deref(&self) -> &Named {
        self.0
    }
}

impl PartialEq for NamedTest {
    fn eq(&self, other: &NamedTest) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for NamedTest {}

impl Ord for NamedTest {
    fn cmp(&self, other: &NamedTest) -> Ordering {
        if self == other {
            return Ordering::Equal;
        }
        (self.unit, self.name).cmp(&(other.unit, other.name))
    }
}

impl PartialOrd for NamedTest {
    fn partial_cmp(&self, other: &NamedTest) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for NamedTest {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.unit, self.name).hash(state);
    }
}

impl fmt::Debug for NamedTest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The name of a machine a test ran on, held once for the process, as [`NamedTest`] holds a test's.
#[derive(Clone, Copy)]
pub struct MachineName(&'static Machine);

/// The entry a [`MachineName`] points at, so that the handle is one pointer wide.
struct Machine {
    name: &'static str,
}

/// The machines named so far.
static MACHINES: Mutex<BTreeMap<&'static str, MachineName>> = Mutex::new(BTreeMap::new());

impl MachineName {
    /// The one entry for the machine of this name, made where this is the first time it is named.
    pub fn of(name: &str) -> MachineName {
        // default: an entry is put in whole, so a poisoned lock is taken over.
        let mut machines = MACHINES.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&machine) = machines.get(name) {
            return machine;
        }
        let name: &'static str = Box::leak(name.into());
        let machine = MachineName(Box::leak(Box::new(Machine { name })));
        machines.insert(name, machine);
        machine
    }

    /// The name, which lives as long as the process.
    pub fn name(self) -> &'static str {
        self.0.name
    }
}

impl Deref for MachineName {
    type Target = str;

    fn deref(&self) -> &str {
        self.0.name
    }
}

impl PartialEq for MachineName {
    fn eq(&self, other: &MachineName) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for MachineName {}

impl Ord for MachineName {
    fn cmp(&self, other: &MachineName) -> Ordering {
        self.name().cmp(other.name())
    }
}

impl PartialOrd for MachineName {
    fn partial_cmp(&self, other: &MachineName) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for MachineName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name().hash(state);
    }
}

impl fmt::Debug for MachineName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name().fmt(f)
    }
}

/// What a test came to in a run, in the run's own results: which test it is, whether it passed, its time in
/// milliseconds where the results give one, and the machine it ran on. A test the run did not run has no reading and is
/// not here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Test {
    pub test: NamedTest,
    /// Whether the run's results say it passed, as they say it and for no other reason.
    pub passed: bool,
    pub millis: Option<u64>,
    /// Whether the check before a merge judged it, a test new to the project, with this reading, to have taken longer
    /// than the project's limit for one test in three readings at the commit this run read: this is the reading that
    /// completes them, over the limit as the two before it were. False for every test it did not judge, for a reading
    /// that completes none, and for a reading kept before the check judged by three readings, which was marked where
    /// this run alone was over the limit.
    pub over_line: bool,
    /// The machine the job that ran it ran on, as its name: the declared runner name of a self-hosted runner, or what
    /// a job on a machine of the host's says of itself; none where the run did not say and for a test read before this
    /// was kept.
    pub machine: Option<MachineName>,
}

/// A call of `run_tests` that the budget of the project's fast workflow kept tests of from running to their end: the
/// engine refused the request before anything ran, or the run stopped a test as the budget ran out and did not start
/// those after it. Its place in the order of what happened to the work tells when, and its call which request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortOfTime {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub call: HaltId,
    /// The budget the request had, in whole seconds.
    pub budget: u64,
    /// Each test the budget kept from its end, once, in the order the request named them: none is empty.
    pub tests: Vec<Short>,
}

/// A test the budget kept from its end, by the name it was asked for by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Short {
    pub name: String,
    pub how: ShortHow,
    /// How long it ran before it was stopped, as the run's results give it; for a test refused, the median of its
    /// times in the project's earlier fast runs; none where neither is known.
    pub millis: Option<u64>,
}

/// What the budget did to a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShortHow {
    /// The run stopped it as the budget ran out.
    Stopped,
    /// The run did not start it, the budget used up.
    NotStarted,
    /// The engine refused the request before anything ran, its tests known to take longer than the budget.
    Refused,
}

impl ShortHow {
    /// The name the store keeps it by.
    pub fn as_str(self) -> &'static str {
        match self {
            ShortHow::Stopped => "stopped",
            ShortHow::NotStarted => "not_started",
            ShortHow::Refused => "refused",
        }
    }

    /// What a name the store keeps names; none for any other.
    pub fn named(name: &str) -> Option<ShortHow> {
        [ShortHow::Stopped, ShortHow::NotStarted, ShortHow::Refused]
            .into_iter()
            .find(|how| how.as_str() == name)
    }
}

/// The commit of main a fast run's commit stood on: the newest commit of main the run's commit contains, as git gives
/// it when the run is read. A run is judged against the runs that stood on the same commit of main, so that what a merge
/// made slower is told from what a work made slower on its own. A slice of a measurement says the commit it was measured
/// against, the same commit of main, which only says what it was compared with. A reading of a nightly run, made at a
/// commit of main, stands on that commit itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    /// The commit of main, whole.
    pub commit: String,
    /// When that commit was made, in milliseconds since 1970, which puts the commits of main in order.
    pub time: u64,
    /// The work whose merge made the commit, from the `Work: W<n>` line of the commit's message; none where it has no such
    /// line.
    pub work: Option<u64>,
}

/// What one step of a fast run took, in single-thread seconds as the run's command reports it: the command (`rust`,
/// `page` or `lint`), the step, the unit the step worked on (empty for a step that has none, such as one crate compiled)
/// and the machine the command ran on. Only steps whose seconds do not depend on which tests a request names are
/// reported, so that the same step and unit of two requests can be compared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub command: String,
    pub step: String,
    pub unit: String,
    /// The machine the job that ran the command ran on, as for a test; none where the run did not say.
    pub machine: Option<String>,
    /// The seconds the step took, in milliseconds.
    pub millis: u64,
    /// The name of the job that reported the step, as the path of its file gives it; none for a step kept before this was.
    #[serde(default)]
    pub job: Option<String>,
    /// Whether that job passed, as its own conclusion, kept only for a step of a reading that has no jobs of its own, as a
    /// reading of main from a nightly run; the job result of a step of a run with jobs is on those jobs
    /// ([`Reading::job_result`]), where it is kept once, and is none here. Some(true): the job is known to have passed;
    /// Some(false): it is known to have failed; none: no pass or failure of it is known, as for a job that was cancelled or
    /// skipped, one the run has none of that name, and a step kept before this was.
    #[serde(default)]
    pub job_passed: Option<bool>,
    /// What the project says of how the step ended, in a file of statuses beside its file of seconds; none where it says
    /// nothing, and the job's result then stands for it.
    #[serde(default)]
    pub status: Option<Status>,
}

/// How a project says a step ended: the step ran to its end and exited with 0, or it stopped or exited otherwise. A step
/// that stopped may have a time that is the time it took to stop, which says nothing of what the step takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Ok,
    Failed,
}

impl Status {
    /// The word the project's file and the store keep it by.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Failed => "failed",
        }
    }

    /// The status a word names; none for any other.
    pub fn named(word: &str) -> Option<Status> {
        [Status::Ok, Status::Failed].into_iter().find(|s| s.as_str() == word)
    }
}

/// What a run of the project's CI was read for, as the reading's asking names it ([`Reading::asking`]): a call, by its
/// name, or a round, by its run and its number in the run. The driver reads by it how long a run waited, and the engine
/// where to look for a reading of the same run kept before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asked {
    Call(HaltId),
    Round(RunId, usize),
}

impl Asked {
    /// What the asking names: `call/<call>` a call, `run/<run>/round/<round>` a round; none where it names
    /// neither, as a run of the CI read for nothing the work keeps.
    pub fn of(asking: &str) -> Option<Asked> {
        let asked = match asking.strip_prefix("call/") {
            // default: an asking whose call is no number names nothing the work keeps.
            Some(call) => Asked::Call(HaltId(call.parse().ok()?)),
            None => {
                let (run, round) = asking.strip_prefix("run/")?.split_once("/round/")?;
                // default: an asking whose run or round is no number names nothing the work keeps.
                Asked::Round(RunId(run.parse().ok()?), round.parse().ok()?)
            }
        };
        // The one way each is written: another spelling of the same numbers names nothing.
        (asked.asking() == asking).then_some(asked)
    }

    /// The asking that names it, the one way each is written.
    pub fn asking(self) -> String {
        match self {
            Asked::Call(call) => format!("call/{}", call.0),
            Asked::Round(run, round) => format!("run/{}/round/{round}", run.0),
        }
    }
}

/// What one run of the project's CI said of time, before it has a place among the work's records. A reading of a nightly
/// workflow on main belongs to no work: its `asking` is `nightly/<GitHub's number of the run>`, its `commit` and the
/// commit of its `base` are the commit of main the steps were measured at, its `again` is none, and it has no job and no
/// test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// What asked for the run, as the host names it (`call/<call>` or `run/<run>/round/<round>`): the same asking
    /// given again after the engine started again reads the same run, and is kept once. The asking of the check before
    /// a merge runs every full workflow, each a run of its own, so a run is told apart by its workflow too. A round of
    /// the check tried again reads the runs of the round before it under its own asking, so one run may be read under
    /// several ([`each_run_once`]).
    pub asking: String,
    pub source: Source,
    /// The commit the run ran on.
    pub commit: String,
    /// The workflow the run is of, by the name of its file as the project's declaration gives it; empty for a host's
    /// own command, which is no workflow's run.
    pub workflow: String,
    /// Which run again of the commit this is: none for the run the check or the call first asked for, and one more for
    /// each run it asks for again of the same tests on the same commit, so that each is a run of its own. Kept as zero
    /// for a reading kept before it was.
    pub again: u32,
    /// The name of the measurement the run is of, as the project declares it, for a run of the source `measure`: a
    /// request may name several, which share the workflow's file, so the name tells their runs apart; empty for every
    /// other run, and for a reading kept before it was.
    pub measure: String,
    /// Which slice of a measurement's runs this is, from 0: a measurement runs in slices, each a run of its own; 0 for
    /// every other run, and for a reading kept before it was.
    pub slice: u32,
    pub jobs: Vec<Job>,
    pub tests: Vec<Test>,
    /// The commit of main the run's commit stood on, for a run of the fast workflow whose commit is known to stand on one;
    /// none for every other run, and for a reading kept before it was.
    pub base: Option<Base>,
    /// What each step of the run's commands took, where the run reported it; none for a reading kept before it was.
    pub steps: Vec<Step>,
    /// The machine the engine placed the run on, and why; none for a host's own command, and for a reading kept before it
    /// was.
    pub picked: Option<Picked>,
    /// The number GitHub gives the run, which tells a run from every other however many readings read it: a round of
    /// the check tried again reads the runs of the round before it, each as a reading of its own asking, and all of them
    /// have this number. None for a host's own command, which is no run of GitHub's, and for a reading kept before it
    /// was, which cannot read a run twice, as every round then asked for runs of its own.
    pub run: Option<u64>,
    /// The rows of the slice of a measurement, where the engine took them to judge it: the run finished with every job
    /// passed and its file read; none for every other run, and for a reading kept before it was.
    pub measured_slice: Option<MeasuredSlice>,
}

/// What a slice of a measurement measured, as the engine took it to judge it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeasuredSlice {
    /// The file's columns but `side`, `round`, `piece` and `took`, in the file's order.
    pub columns: Vec<String>,
    /// The file's rows, in its order.
    pub rows: Vec<MeasuredRow>,
    /// What the measurement is judged by, said by its first slice alone.
    pub rule: Option<MeasuredRule>,
}

/// One row of a slice's file: one side's run of one piece in one round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeasuredRow {
    pub side: String,
    pub round: u32,
    pub piece: String,
    /// The bits of the `f64` seconds the run took by the clock, so that the reading stays `Eq`.
    pub took: u64,
    /// The values of `columns` as a JSON array: a number as the file writes it, else its text.
    pub cells: String,
}

/// What a measurement's rows are judged by, as the request had it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeasuredRule {
    pub reference: String,
    pub twin: String,
    /// The time its slices may take together.
    pub too_long_ms: u64,
    /// Each metric's unit and resolution in force, as a JSON object by name; the resolution is null where it only
    /// reports.
    pub metrics: String,
}

/// Where the engine placed a run among the machines its workflow may run on, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picked {
    /// The machine, as the declaration names it.
    pub machine: String,
    /// Why: `build_here` (the work's build is there and it has an idle runner), `first` (the first declared that is open
    /// and has an idle runner), `queued` (none had an idle runner, so the run queues), `only` (it is the one machine the
    /// run may be placed on: the one declared, or the one left where a fault of a step keeps a measurement from the
    /// others) or `from_title` (a run asked for before the engine started again was there already, which its title says).
    pub why: String,
}

/// A [`Reading`] at its place in the order of what happened to the work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timed {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub reading: Reading,
}

impl Reading {
    /// The reading with its jobs in the order of their names and its tests in the order of their units and names, each
    /// once, the first reading of a name kept: the order the store gives them back in, so that what is kept is what was
    /// held.
    pub fn normalised(mut self) -> Reading {
        self.jobs.sort_by(|a, b| a.name.cmp(&b.name));
        self.jobs.dedup_by(|later, first| later.name == first.name);
        self.tests.sort_by_key(|t| t.test);
        self.tests.dedup_by(|later, first| later.test == first.test);
        self.tests.shrink_to_fit();
        self.steps.sort_by(|a, b| {
            (&a.command, &a.step, &a.unit, &a.machine).cmp(&(&b.command, &b.step, &b.unit, &b.machine))
        });
        self.steps.dedup_by(|later, first| {
            later.command == first.command
                && later.step == first.step
                && later.unit == first.unit
                && later.machine == first.machine
        });
        self
    }

    /// Whether the job that reported a step passed, as its own conclusion: where the reading has jobs, the job of the step's
    /// name, none where it has none of that name; a step kept before its job was named has the job result of the reading
    /// only where every one of its jobs passed, as it is not known which of them reported it; where the reading has no jobs,
    /// as a reading of main, what the step itself says. None where no pass or failure of the job is known.
    pub fn job_result(&self, step: &Step) -> Option<bool> {
        if self.jobs.is_empty() {
            return step.job_passed;
        }
        match &step.job {
            Some(name) => self.jobs.iter().find(|job| &job.name == name)?.passed,
            None => self.jobs.iter().all(|job| job.passed == Some(true)).then_some(true),
        }
    }

    /// Whether this is the same run as that other: the same asking of the same source on the same commit, of the same
    /// workflow and the same measurement, run again the same number of times, and the same slice of it.
    pub fn same_run(&self, other: &Reading) -> bool {
        self.asking == other.asking
            && self.source == other.source
            && self.commit == other.commit
            && self.workflow == other.workflow
            && self.measure == other.measure
            && self.again == other.again
            && self.slice == other.slice
    }
}

/// The readings with each run once, the first reading of it kept: a round of the check before a merge that is tried
/// again reads the runs the round before it asked for, so the run is read under both rounds, and what is counted of the
/// runs that were made must not count it twice. A reading with no number of a run ([`Reading::run`]) is kept.
pub fn each_run_once<'a>(readings: impl Iterator<Item = &'a Reading>) -> impl Iterator<Item = &'a Reading> {
    each_run_once_by(readings, |reading| reading)
}

/// [`each_run_once`] of entries that hold a reading, `reading_of` giving it, where what is counted needs more of the
/// entry than its reading, as the place it was kept at.
pub fn each_run_once_by<'a, T: 'a>(
    entries: impl Iterator<Item = &'a T>,
    reading_of: impl Fn(&'a T) -> &'a Reading,
) -> impl Iterator<Item = &'a T> {
    let mut read = std::collections::HashSet::new();
    entries.filter(move |entry| reading_of(entry).run.is_none_or(|run| read.insert(run)))
}

/// How long a test took, from the `time` its results give, in seconds with a fraction: in milliseconds, to the nearest.
/// An empty time is none; a time that is no number of seconds, is negative, or is more milliseconds than the store's
/// signed 64-bit integers keep, is why it is none.
pub fn millis_of(seconds: &str) -> Result<Option<u64>, String> {
    let seconds = seconds.trim();
    if seconds.is_empty() {
        return Ok(None);
    }
    match seconds.parse::<f64>() {
        Ok(s) if s.is_finite() && s >= 0.0 => {
            let millis = (s * 1000.0).round();
            // `i64::MAX` as a float is 2^63, the first integer the store cannot keep.
            if millis >= i64::MAX as f64 {
                return Err(format!("{seconds:?} is more seconds than the store can keep"));
            }
            Ok(Some(millis as u64))
        }
        _ => Err(format!("{seconds:?} is no time in seconds")),
    }
}

/// The names a request of `run_tests` asks for, as the request the call kept says them: the strings of its `tests`,
/// each as it is run ([`as_run`]). A request that is not a JSON object with a list of strings as `tests` names none: the
/// call that asked it ran nothing.
pub fn asked_tests(input: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct Asked {
        #[serde(default)]
        tests: Vec<String>,
    }
    // default: input that is no such request names no test, as a request the engine refused ran no test.
    serde_json::from_str::<Asked>(input).map_or_else(|_| Vec::new(), |asked| as_run(asked.tests).collect())
}

/// The names of a list of a request as `run_tests` takes them: each trimmed, a blank one left out.
fn as_run(names: Vec<String>) -> impl Iterator<Item = String> {
    (names.into_iter().map(|name| name.trim().to_string())).filter(|name| !name.is_empty())
}

/// The checks an input of `run_tests` names, each once and as it is run ([`as_run`]).
pub fn asked_checks(input: &str) -> BTreeSet<String> {
    #[derive(Deserialize)]
    struct Asked {
        #[serde(default)]
        checks: Vec<String>,
    }
    // default: input that is no such request names no check, as a request the engine refused ran none.
    serde_json::from_str::<Asked>(input).map_or_else(|_| BTreeSet::new(), |asked| as_run(asked.checks).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each test and each machine is one entry, so that a row holds no text of its own, and the entries sort as their
    // texts do. Fails where naming a test again makes another entry, where two units share one, or where the order is
    // that of the entries' making.
    #[test]
    fn a_test_named_again_is_the_same_entry_and_tests_sort_by_unit_and_then_name() {
        let later = NamedTest::of("named-unit-b", "a");
        let earlier = NamedTest::of("named-unit-a", "z");
        let again = NamedTest::of(&String::from("named-unit-b"), &String::from("a"));
        assert!(std::ptr::eq(later.name, again.name) && std::ptr::eq(later.unit, again.unit));
        assert!(later == again && later != NamedTest::of("named-unit-a", "a"));
        assert!(earlier < later, "by unit before name");
        assert!(
            NamedTest::of("named-unit-a", "a") < earlier,
            "and by name within a unit"
        );
        let machine = MachineName::of("named-machine");
        assert!(std::ptr::eq(
            machine.name(),
            MachineName::of(&String::from("named-machine")).name()
        ));
        assert!(MachineName::of("named-machine-a") > machine);
        assert!(std::mem::size_of::<Test>() <= 40, "{}", std::mem::size_of::<Test>());
    }

    // A reading is kept in the order the store gives it back in, each name once, its first reading kept.
    #[test]
    fn a_reading_is_normalised_to_the_order_the_store_gives_back_with_each_name_once() {
        let test = |unit: &str, name: &str, millis| Test {
            test: NamedTest::of(unit, name),
            passed: true,
            millis: Some(millis),
            over_line: false,
            machine: None,
        };
        let reading = Reading {
            asking: "call/1".to_string(),
            source: Source::Fast,
            commit: "c".to_string(),
            workflow: "w.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            picked: None,
            run: None,
            jobs: vec![
                Job {
                    name: "b".to_string(),
                    millis: Some(2),
                    queued_millis: None,
                    passed: Some(true),
                    named_check: false,
                    machine: None,
                    runner: None,
                    created_at: None,
                    failed_step: None,
                    cut_off: false,
                    stopped_step: None,
                },
                Job {
                    name: "a".to_string(),
                    millis: Some(1),
                    queued_millis: None,
                    passed: None,
                    named_check: true,
                    machine: None,
                    runner: None,
                    created_at: None,
                    failed_step: None,
                    cut_off: false,
                    stopped_step: None,
                },
            ],
            tests: vec![
                test("u2", "x", 5),
                test("u1", "y", 7),
                test("u2", "x", 9),
                test("u1", "a", 3),
            ],
            measured_slice: None,
        }
        .normalised();
        assert_eq!(reading.tests.capacity(), reading.tests.len(), "no spare room is held");
        assert_eq!(
            reading.jobs.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert_eq!(
            reading.tests,
            [test("u1", "a", 3), test("u1", "y", 7), test("u2", "x", 5)],
            "sorted by unit and name, the first reading of a name kept"
        );
    }

    // The check before a merge asks for each full workflow under one asking and one commit: the runs of two workflows
    // are two runs, and only the same workflow read again is the same run.
    #[test]
    fn two_workflows_of_one_asking_are_two_runs_and_one_workflow_read_again_is_one() {
        let run = |workflow: &str| Reading {
            asking: "run/1/round/1".to_string(),
            source: Source::Full,
            commit: "c".to_string(),
            workflow: workflow.to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            picked: None,
            run: None,
            jobs: Vec::new(),
            tests: Vec::new(),
            measured_slice: None,
        };
        assert!(run("ci.yml").same_run(&run("ci.yml")));
        assert!(!run("ci.yml").same_run(&run("other.yml")));
    }

    // The check runs the same tests on the same commit again, each time as a run of its own: the first and the second
    // run again of one asking are two runs, and only the same one read again is the same run.
    #[test]
    fn a_run_again_of_the_same_asking_on_the_same_commit_is_a_run_of_its_own() {
        let run = |again: u32| Reading {
            asking: "run/1/round/1".to_string(),
            source: Source::Fast,
            commit: "c".to_string(),
            workflow: "fast.yml".to_string(),
            again,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            picked: None,
            run: None,
            jobs: Vec::new(),
            tests: Vec::new(),
            measured_slice: None,
        };
        assert!(run(1).same_run(&run(1)));
        assert!(!run(0).same_run(&run(1)));
        assert!(!run(1).same_run(&run(2)));
    }

    // A request may name several measurements, which share the workflow's file, and one more than once, and each runs in
    // slices: the runs of one asking on one commit and workflow are told apart by the measurement, the entry of it and
    // the slice, and only the same slice of the same entry of the same measurement read again is the same run. Every source is read back by the name it is kept by.
    #[test]
    fn two_measurements_of_one_asking_are_two_runs_and_one_entry_read_again_is_one() {
        let run = |measure: &str, again: u32| Reading {
            asking: "call/1".to_string(),
            source: Source::Measure,
            commit: "c".to_string(),
            workflow: "measure.yml".to_string(),
            again,
            slice: 0,
            measure: measure.to_string(),
            base: None,
            steps: Vec::new(),
            picked: None,
            run: None,
            jobs: Vec::new(),
            tests: Vec::new(),
            measured_slice: None,
        };
        assert!(run("a", 0).same_run(&run("a", 0)));
        assert!(!run("a", 0).same_run(&run("b", 0)));
        assert!(!run("a", 0).same_run(&run("a", 1)));
        // Each slice of a measurement is a run of its own.
        let second = Reading {
            slice: 1,
            ..run("a", 0)
        };
        assert!(!run("a", 0).same_run(&second));
        assert!(second.same_run(&second.clone()));
        for source in Source::ALL {
            assert_eq!(Source::named(source.as_str()), Some(source));
        }
    }

    // The run of the checks the project runs first and the run again of what it failed are both runs of the fast workflow
    // that one round of the check asks for, on one commit, neither of them again: only their source tells them apart, so
    // that the second is not dropped as the first read again. Both are runs of the fast workflow; the run again alone is a
    // request of it.
    #[test]
    fn the_first_checks_run_and_a_run_again_of_one_round_on_one_commit_are_two_runs() {
        let run = |source: Source| Reading {
            asking: "run/1/round/1".to_string(),
            source,
            commit: "c".to_string(),
            workflow: "fast.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            picked: None,
            run: None,
            jobs: Vec::new(),
            tests: Vec::new(),
            measured_slice: None,
        };
        assert!(!run(Source::First).same_run(&run(Source::Fast)));
        assert!(run(Source::First).same_run(&run(Source::First)));
        let fast: Vec<Source> = (Source::ALL.into_iter()).filter(|s| s.of_fast_workflow()).collect();
        assert_eq!(fast, [Source::Fast, Source::First]);
    }

    // The run a round of the check tried again read once more is counted once: the readings of the two rounds have the
    // number GitHub gave the run, a run asked for afresh has another number, even on the same commit and workflow, and a
    // reading with no number is kept.
    #[test]
    fn a_run_read_under_two_rounds_is_one_run_and_a_run_made_afresh_is_another() {
        let reading = |asking: &str, workflow: &str, run: Option<u64>| Reading {
            asking: asking.to_string(),
            source: Source::Full,
            commit: "c".to_string(),
            workflow: workflow.to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            picked: None,
            run,
            jobs: Vec::new(),
            tests: Vec::new(),
            measured_slice: None,
        };
        let all = [
            reading("run/1/round/1", "gate.yml", Some(7)),
            reading("run/1/round/2", "gate.yml", Some(7)),
            reading("run/1/round/2", "proof.yml", Some(8)),
            reading("run/1/round/3", "gate.yml", Some(9)),
            reading("run/1/round/1", "io.yml", None),
            reading("run/1/round/2", "io.yml", None),
        ];
        let kept: Vec<(&str, &str)> = each_run_once(all.iter())
            .map(|r| (r.asking.as_str(), r.workflow.as_str()))
            .collect();
        assert_eq!(
            kept,
            [
                ("run/1/round/1", "gate.yml"),
                ("run/1/round/2", "proof.yml"),
                ("run/1/round/3", "gate.yml"),
                ("run/1/round/1", "io.yml"),
                ("run/1/round/2", "io.yml"),
            ]
        );
    }

    // A time is read to the millisecond, and one that is no time is refused rather than read as nothing.
    #[test]
    fn a_time_in_seconds_is_read_to_the_millisecond_and_a_non_time_is_refused() {
        assert_eq!(millis_of("4.887"), Ok(Some(4887)));
        assert_eq!(millis_of("0"), Ok(Some(0)));
        assert_eq!(millis_of("0.0216"), Ok(Some(22)));
        assert_eq!(millis_of(" "), Ok(None));
        for bad in ["abc", "-1", "NaN", "inf"] {
            assert!(millis_of(bad).is_err(), "{bad} is no time");
        }
    }

    // The store keeps a time as milliseconds in a signed 64-bit integer, 9.22e18: 9.2e15 seconds is read, and more is
    // refused, where a float of that size would otherwise be cut to the largest integer or kept as a number the store
    // cannot take.
    #[test]
    fn a_time_the_store_cannot_keep_is_refused_and_the_largest_it_keeps_is_read() {
        assert_eq!(millis_of("9.2e15"), Ok(Some(9_200_000_000_000_000_000)));
        for big in ["9.3e15", "1e16", "1e300", "1e308"] {
            assert!(
                millis_of(big).is_err_and(|why| why.contains("more seconds than the store can keep")),
                "{big} is more than the store keeps"
            );
        }
    }
}
