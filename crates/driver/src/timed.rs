//! What the times of the project's tests and jobs say, worked out from the works' records whenever they are read and
//! stored nowhere (principle `state-from-records`), by the history of their own kind (principle
//! `judged-by-own-history`): the merged checks of the project, each the runs of the full workflows that passed and
//! merged a work.
//!
//! - The tests of a work's check that got slower: those the check shares with each of a machine's last merged checks,
//!   added up in the work's check and in each of those, past the median of the sums by [`SLOWER_BY`] times
//!   ([`slower`]); judged by the history of the machine the tests ran on alone, so that a machine or an image changed
//!   starts a history of its own, and said by the tests furthest above their own median. The check before the merge
//!   runs the full workflows again once, on the same commit and machine, before it fails a work by it, and judges the
//!   run again (decision `a-check-is-sent-back-where-the-tests-main-has-took-longer-on-their-machine`).
//! - The series of the merges: for each, what its check took, job by job and tests in all, and the tests it added with
//!   what they take ([`History::series`]).
//! - What each machine's merged checks say now: how many there are, and where the latest stands against the rest
//!   ([`History::machines`]).
//! - What the work's own runs say of the tests it added, for the work's reviewers: the facts of the datum `test_times`
//!   ([`facts`], [`render`]). A new test that takes longer than the project's limit for one test is judged by the check
//!   before the merge, which runs it again before it fails the work (decision
//!   `a-new-test-over-the-line-in-three-readings-fails-the-merge-check`); the times of the new tests are for the
//!   reviewer, with these. The datum reads the fast workflow's runs alone, which run only the tests asked for and take
//!   longer than a run of the whole suite, so it sets no time of the merged checks beside them and says no standing
//!   among the project's tests; the merged checks only tell which tests are new, and the check before the merge judges
//!   the tests a merged check has, by machine.
//! - Which tests are new to the project: those no merged check has, by unit and name ([`History::names`]).
//! - What each test takes in a fast run: the median of its times in the project's earlier fast runs, by which a request
//!   of `run_tests` known to take longer than the budget of the fast workflow is refused before it runs
//!   ([`fast_medians`]). It is no health check: the budget is a bound, and a test no fast run timed is never refused.
//!
//! Nothing is judged where the history has fewer values than [`crate::history::HISTORY_SAMPLES`].

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use flow::Texts;
use flow::agents::{ObservedWords, fill};
use store::WorkNumber;
use work::timed::{Job, MachineName, NamedTest, Reading, Source, Status, Step, each_run_once};
use work::{Time, Work};

use crate::history::{HISTORY_SAMPLES, Sorted, line, line_of_sorted, median};

/// The tools and the sources of the datums of their calls: the engine writes a version of one for each call as its
/// result is taken (`engine::handle`), in the words these name.
pub use work::{FORK, FORK_RUNS, RUN_TESTS, TEST_RUNS};

/// The source of the datum that says what the work's runs took.
pub const TEST_TIMES: &str = "test_times";

/// The words the datum `test_runs`' definition gives in its `writes`, each a text the engine fills.
pub const RUNS_WORDS: [&str; 1] = ["call"];

/// The words the datum `fork_runs`' definition gives in its `writes`, each a text the engine fills.
pub const FORK_RUNS_WORDS: [&str; 1] = ["call"];

/// The words the datum's definition gives in its `writes`, each a text the engine fills.
pub const WORDS: [&str; 9] = [
    "no_times",
    "none_read",
    "basis",
    "not_compared",
    "covers",
    "new_title",
    "all_title",
    "test",
    "more",
];

/// How many tests of a kind a list here gives; the rest are left out, counted where the list says how many.
pub const LISTED: usize = 20;

/// How many of the latest merges the series gives.
pub const SERIES_ROWS: usize = 20;

/// A merged work's check: the full runs that passed and merged the work, with the time of each job and of each test
/// that passed.
#[derive(Clone, Debug, PartialEq)]
pub struct Merge {
    pub work: WorkNumber,
    /// When the last of the runs was read, where the work's records say.
    pub time: Option<Time>,
    /// Each job's time, by the name of the job under the workflow it ran in.
    pub jobs: BTreeMap<String, u64>,
    /// How long each workflow's run took ([`span`]), in milliseconds, by the workflow's file.
    pub workflows: BTreeMap<String, u64>,
    /// Each test's time; one that more than one workflow ran is at its slowest.
    pub tests: BTreeMap<NamedTest, u64>,
    /// The machine each of those tests ran on, where its run said; the machine of the slowest run of a test that more
    /// than one workflow ran.
    pub machines: BTreeMap<NamedTest, MachineName>,
}

/// The name a job goes by in a merged check: its own under the workflow it ran in, since two workflows may each have a
/// job of one name. A job of a run that is no workflow's goes by its own name.
pub fn job_name(workflow: &str, job: &str) -> String {
    if workflow.is_empty() {
        job.to_string()
    } else {
        format!("{workflow}:{job}")
    }
}

/// How long a run of a workflow took, in milliseconds, from the first of its jobs created to the last ended: a job cut
/// off has no length, so it is left out, and so is one that says no time; none where no job says when it was created and
/// how long it took.
pub fn span(jobs: &[Job]) -> Option<u64> {
    let whole = || jobs.iter().filter(|job| !job.cut_off);
    let began = whole().filter_map(|job| job.created_at).min()?;
    let ended = whole()
        // default: a job whose wait the host does not say started as it was created.
        .filter_map(|job| Some(job.created_at? + job.queued_millis.unwrap_or(0) + job.millis?))
        .max()?;
    Some(ended.saturating_sub(began))
}

impl Merge {
    /// The check of a merged work: the runs of the full workflows that its latest check asked for on the commit its
    /// latest merge names as checked, all of them, since the check runs every full workflow of the project under one
    /// asking on one commit; none where it has none. Of a workflow the check ran again on the commit, once its run had a
    /// job red that no failed test explained, or because the tests that passed were past the history of their machine,
    /// only the latest run stands, the one the check judged: the first run's times are not the merged check's. A check
    /// that failed, or was run again, was before the one that merged the work.
    /// A work merged in a lot whose last it was not had its commit judged by the lot's last commit, under the last
    /// work: it has no run on its own and gives none, and the runs a search for a lot's first failing commit asked for
    /// are on no commit that merged. A work with no merge kept, as one merged before merges were kept, is read by its
    /// latest check.
    pub fn of(number: WorkNumber, work: &Work) -> Option<Merge> {
        Merge::as_of(number, work, (work.merges.len(), work.timed.len()))
    }

    /// The check of the work as it was once its records held this many merges and this many readings of runs
    /// ([`Merge::of`]): both are only added to, so what was read of a work then can be read of it again.
    pub fn as_of(number: WorkNumber, work: &Work, (merges, readings): (usize, usize)) -> Option<Merge> {
        #[cfg(test)]
        MERGES_MADE.with(|made| made.set(made.get() + 1));
        let checked = (work.merges.iter().take(merges).next_back()).map(|merged| merged.checked.as_str());
        Self::on_tip(number, work, readings, checked)
    }

    /// A batch keeps its runs on the batch root. Its last work stands for the
    /// single check, including where a final repair follows that work.
    pub(crate) fn on_tip(number: WorkNumber, work: &Work, readings: usize, checked: Option<&str>) -> Option<Merge> {
        let timed = || work.timed.iter().take(readings);
        let latest = timed()
            .filter(|t| t.reading.source == Source::Full)
            .rfind(|t| checked.is_none_or(|checked| t.reading.commit == checked))?;
        let check = &latest.reading;
        let runs: Vec<&Reading> = timed()
            .map(|t| &t.reading)
            .filter(|r| r.source == Source::Full && r.asking == check.asking && r.commit == check.commit)
            .collect();
        let judged = (runs.iter().enumerate())
            .filter(|(at, run)| {
                !(runs.iter().enumerate())
                    .any(|(later, other)| other.workflow == run.workflow && (other.again, later) > (run.again, *at))
            })
            .map(|(_, run)| *run);
        Some(Merge::of_runs(number, work.time_of(latest.at), judged))
    }

    /// The check that these runs of the full workflows make, at this time: each job by its name under its workflow,
    /// each test that passed at its slowest and with the machine it ran on then.
    pub fn of_runs<'a>(number: WorkNumber, time: Option<Time>, runs: impl Iterator<Item = &'a Reading>) -> Merge {
        let mut jobs = BTreeMap::new();
        let mut workflows = BTreeMap::new();
        let mut tests: BTreeMap<NamedTest, u64> = BTreeMap::new();
        let mut machines: BTreeMap<NamedTest, MachineName> = BTreeMap::new();
        for reading in runs {
            if let Some(took) = span(&reading.jobs) {
                workflows.insert(reading.workflow.clone(), took);
            }
            // A job or a test the run gave no time for is no time, and the time of a cut-off job is no length of it.
            for job in &reading.jobs {
                if let Some(millis) = job.millis.filter(|_| !job.cut_off) {
                    jobs.insert(job_name(&reading.workflow, &job.name), millis);
                }
            }
            for test in reading.tests.iter().filter(|t| t.passed) {
                if let Some(millis) = test.millis {
                    let key = test.test;
                    if tests.get(&key).is_some_and(|slowest| *slowest >= millis) {
                        continue;
                    }
                    tests.insert(key, millis);
                    match test.machine {
                        Some(machine) => {
                            machines.insert(key, machine);
                        }
                        None => {
                            machines.remove(&key);
                        }
                    }
                }
            }
        }
        Merge {
            work: number,
            time,
            jobs,
            workflows,
            tests,
            machines,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many merged checks were made from a work's records on this thread ([`Merge::of`]).
    pub(crate) static MERGES_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many merged checks were read for the names of their tests on this thread ([`History`]).
    pub(crate) static NAMES_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The merged checks of a project as they are kept, in the order they were read (by their time, then by the work's
/// number), and brought up by one check at a time ([`History::add`]) as works merge. Every check keeps what is said of
/// it whole; the time and machine of each of its tests are kept only while a reader can compare them: the latest
/// [`SERIES_ROWS`] + 1 checks, which the series reads, and each machine's latest `samples + 2`, which its suite and the
/// standing of its latest check read. A check that left these never comes back into them by another check added; where
/// one is taken out, or more values are judged by, the works whose checks came back are given ([`History::lacking`]),
/// for the times of each to be read again ([`History::give`]). The names of every test of every check are kept whatever
/// the check's age, each with how many of the checks have it.
#[derive(Debug, Default)]
pub struct History {
    samples: usize,
    checks: Vec<Past>,
    names: Arc<BTreeSet<NamedTest>>,
    having: BTreeMap<NamedTest, u32>,
    lacking: Vec<WorkNumber>,
}

/// A merged check as [`History`] keeps it.
#[derive(Debug)]
struct Past {
    work: WorkNumber,
    time: Option<Time>,
    jobs: BTreeMap<String, u64>,
    workflows: BTreeMap<String, u64>,
    /// The machines its tests ran on.
    machines: BTreeSet<MachineName>,
    /// What its slowest test took, and what all its tests took together.
    slowest: Option<u64>,
    millis: u64,
    /// The time and machine of each of its tests, while a comparison can read them.
    read: Option<Times>,
}

/// The time of each test of a merged check, and the machine it ran on where its run said.
#[derive(Debug)]
struct Times {
    tests: BTreeMap<NamedTest, u64>,
    machines: BTreeMap<NamedTest, MachineName>,
}

impl Past {
    fn of(merge: Merge) -> Past {
        Past {
            work: merge.work,
            time: merge.time,
            jobs: merge.jobs,
            workflows: merge.workflows,
            machines: merge.machines.values().copied().collect(),
            slowest: merge.tests.values().max().copied(),
            millis: merge.tests.values().sum(),
            read: Some(Times {
                tests: merge.tests,
                machines: merge.machines,
            }),
        }
    }

    /// The times of a check that a comparison reads, which [`History`] keeps for as long as one can: none of a check
    /// whose work could not be read again ([`History::lacking`]), which whoever reads the history is told of.
    fn times(&self) -> &Times {
        static UNREAD: Times = Times {
            tests: BTreeMap::new(),
            machines: BTreeMap::new(),
        };
        // default: a history not read yet holds no times, and says so in what it lacks.
        self.read.as_ref().unwrap_or(&UNREAD)
    }
}

impl History {
    /// The history of these merged checks, in any order, judged by at least `samples` values.
    pub fn of(samples: usize, merges: Vec<Merge>) -> History {
        let mut history = History {
            samples,
            ..History::default()
        };
        for merge in merges {
            history.learn(&merge);
            history.checks.push(Past::of(merge));
        }
        history.checks.sort_by_key(|p| (p.time, p.work));
        history.let_go();
        history
    }

    /// Takes one more merged check into the history, in its place by its time.
    pub fn add(&mut self, merge: Merge) {
        self.learn(&merge);
        let place = (self.checks).partition_point(|p| (p.time, p.work) <= (merge.time, merge.work));
        self.checks.insert(place, Past::of(merge));
        self.let_go();
    }

    /// Takes the check of a work, as it was taken in, out of the history.
    pub fn take_out(&mut self, merge: &Merge) {
        self.checks.retain(|past| past.work != merge.work);
        for test in merge.tests.keys() {
            let left = match self.having.get_mut(test) {
                Some(having) => {
                    *having -= 1;
                    *having
                }
                None => continue,
            };
            if left == 0 {
                self.having.remove(test);
                Arc::make_mut(&mut self.names).remove(test);
            }
        }
        self.let_go();
    }

    /// Judges by at least this many values from now on.
    pub fn judge_by(&mut self, samples: usize) {
        self.samples = samples;
        self.let_go();
    }

    /// The works whose checks a comparison reads and whose times were let go of before.
    pub fn lacking(&self) -> &[WorkNumber] {
        &self.lacking
    }

    /// Gives the check of a work its times again.
    pub fn give(&mut self, merge: Merge) {
        self.lacking.retain(|work| *work != merge.work);
        if let Some(past) = self.checks.iter_mut().find(|past| past.work == merge.work) {
            *past = Past::of(merge);
        }
    }

    /// Adds the names of the tests of one merged check to the names known.
    fn learn(&mut self, merge: &Merge) {
        #[cfg(test)]
        NAMES_READ.with(|read| read.set(read.get() + 1));
        for test in merge.tests.keys() {
            let having = self.having.entry(*test).or_default();
            *having += 1;
            if *having == 1 {
                Arc::make_mut(&mut self.names).insert(*test);
            }
        }
    }

    /// Lets go of the times of the tests of the checks no comparison can read, and finds those it can that have none.
    fn let_go(&mut self) {
        let wanted = self.samples.saturating_add(2);
        let mut later: BTreeMap<MachineName, usize> = BTreeMap::new();
        self.lacking.clear();
        for (after, past) in self.checks.iter_mut().rev().enumerate() {
            let mut read = after <= SERIES_ROWS;
            for machine in &past.machines {
                // The borrow of `past.machines` is apart from that of `past.read`, set below.
                let count = later.entry(*machine).or_default();
                read |= *count < wanted;
                *count += 1;
            }
            if !read {
                past.read = None;
            } else if past.read.is_none() {
                self.lacking.push(past.work);
            }
        }
    }

    /// How many values a history is judged from at least.
    pub fn samples(&self) -> usize {
        self.samples
    }

    /// How many merged checks there are.
    pub fn len(&self) -> usize {
        self.checks.len()
    }

    /// Whether there is no merged check.
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty()
    }

    /// Every test the merged checks have, by its unit and its name: a test of a check before a merge that is not among
    /// them is new to the project, whether it was added, renamed or moved to another unit. A test of a merged check that
    /// failed is not in it, since a merged check holds the tests that passed.
    pub fn names(&self) -> &Arc<BTreeSet<NamedTest>> {
        &self.names
    }

    /// How many of the checks keep the times of their tests.
    #[cfg(test)]
    pub(crate) fn keeping_times(&self) -> usize {
        self.checks.iter().filter(|p| p.read.is_some()).count()
    }
}

/// What one merged check said, as a row of the series.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub work: WorkNumber,
    pub time: Option<Time>,
    /// Each job's time, in the order of the jobs' names.
    pub jobs: Vec<(String, u64)>,
    /// What all its tests took together.
    pub tests_millis: u64,
    /// How many tests it has that the check before it did not, and what they take.
    pub added: usize,
    pub added_millis: u64,
}

impl History {
    /// The latest `rows` merges, in order, each with what its check took and what it added to the check before it; at
    /// most [`SERIES_ROWS`], which the history keeps the times for.
    pub fn series(&self, rows: usize) -> Vec<Row> {
        let from = self.checks.len().saturating_sub(rows.min(SERIES_ROWS));
        (from..self.checks.len())
            .map(|i| {
                let past = &self.checks[i];
                let before = i.checked_sub(1).map(|b| &self.checks[b].times().tests);
                let new: Vec<u64> = (past.times().tests.iter())
                    .filter(|(key, _)| before.is_some_and(|b| !b.contains_key(*key)))
                    .map(|(_, millis)| *millis)
                    .collect();
                Row {
                    work: past.work,
                    time: past.time,
                    jobs: past.jobs.iter().map(|(n, m)| (n.clone(), *m)).collect(),
                    tests_millis: past.millis,
                    added: new.len(),
                    added_millis: new.iter().sum(),
                }
            })
            .collect()
    }
}

/// How many times the median of what a machine's earlier checks took, a work's check may take before it is past the line
/// of the machine's own history: the sum of the tests they share, taken in the work's check against its median in the
/// machine's last merged checks. A line a work's check is judged by, not a limit set for the project.
pub const SLOWER_BY: f64 = 1.7;

/// The merged checks of one machine as the check before a merge judges by them: each test's time in the machine's last
/// merged checks that have a test that ran on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suite {
    pub machine: String,
    /// How many merged checks it holds: the machine's latest `samples + 1` at most.
    pub checks: usize,
    /// Each test's times in them, the earliest first; a test that is in every one of them has `checks` of them.
    pub tests: BTreeMap<NamedTest, Vec<u64>>,
}

/// The suites of every machine of a project's merged checks, with how many merged checks a machine needs for one to
/// be judged; `samples` 0 judges nothing. Held apart from the history so that a round may be given it to carry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suites {
    pub samples: usize,
    pub of: Arc<Vec<Suite>>,
}

/// The suite of a machine from these of its merged checks, the earliest first.
fn suite_of(machine: &str, merges: &[&Past]) -> Suite {
    let mut tests: BTreeMap<NamedTest, Vec<u64>> = BTreeMap::new();
    for merge in merges {
        let times = merge.times();
        for (key, on) in &times.machines {
            if on.name() != machine {
                continue;
            }
            if let Some(millis) = times.tests.get(key) {
                tests.entry(*key).or_default().push(*millis);
            }
        }
    }
    Suite {
        machine: machine.to_string(),
        checks: merges.len(),
        tests,
    }
}

impl History {
    /// The merged checks of each machine, the earliest first: each check once for every machine one of its tests ran
    /// on.
    fn by_machine(&self) -> BTreeMap<&str, Vec<&Past>> {
        let mut by: BTreeMap<&str, Vec<&Past>> = BTreeMap::new();
        for past in &self.checks {
            for machine in &past.machines {
                by.entry(machine.name()).or_default().push(past);
            }
        }
        by
    }

    /// How long each workflow usually takes, in milliseconds, by its file: the median of its times in the latest
    /// `samples` merged checks that have one. None for a workflow fewer have, and none at all for a history judged by no
    /// number of values.
    pub fn workflow_times(&self) -> BTreeMap<String, u64> {
        let samples = self.samples;
        let mut values: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        for past in self.checks.iter().rev() {
            for (workflow, millis) in &past.workflows {
                let of = values.entry(workflow).or_default();
                if of.len() < samples {
                    of.push(*millis as f64);
                }
            }
        }
        (values.into_iter())
            .filter(|(_, of)| of.len() == samples)
            .filter_map(|(workflow, of)| Some((workflow.to_string(), median(&of)? as u64)))
            .collect()
    }

    /// The suite of each machine of the merged checks, from its latest `samples + 1` checks; none for a history judged
    /// by no number of values.
    pub fn suites(&self) -> Suites {
        let samples = self.samples;
        if samples == 0 {
            return Suites::default();
        }
        let of = (self.by_machine().into_iter())
            .map(|(machine, merges)| suite_of(machine, &merges[merges.len().saturating_sub(samples + 1)..]))
            .collect();
        Suites {
            samples,
            of: Arc::new(of),
        }
    }
}

/// The suite of each machine of these merged checks ([`History::suites`]).
pub fn suites(history: &[Merge], samples: usize) -> Suites {
    History::of(samples, history.to_vec()).suites()
}

/// A test of a check that took longer than its own median in the machine's last merged checks, the most by that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slowest {
    pub unit: String,
    pub name: String,
    pub millis: u64,
    pub median: u64,
}

/// What the tests of a check on one machine took together, against what the same tests took in each of the machine's
/// earlier merged checks.
#[derive(Clone, Debug, PartialEq)]
struct Against {
    /// How many tests those are: the check's tests that every earlier merged check of the machine has.
    tests: usize,
    sum: f64,
    median: f64,
    slowest: Vec<Slowest>,
}

/// The tests of a check on a machine, `check`, against the suite of the machine: those every one of its checks has,
/// added up in the check and in each of them. None where it shares no test with all of them.
fn against(suite: &Suite, check: &[(&NamedTest, u64)]) -> Option<Against> {
    let common: Vec<(&NamedTest, u64, &Vec<u64>)> = (check.iter())
        .filter_map(|(key, millis)| {
            (suite.tests.get(*key))
                .filter(|times| times.len() == suite.checks)
                .map(|times| (*key, *millis, times))
        })
        .collect();
    if common.is_empty() {
        return None;
    }
    // A test of `common` has one time in each of the suite's `checks`, so `times[i]` is there.
    let sums: Vec<f64> = (0..suite.checks)
        .map(|i| common.iter().map(|(_, _, times)| times[i] as f64).sum())
        .collect();
    let median = median(&sums)?;
    let mut slowest: Vec<(i64, Slowest)> = (common.iter())
        .map(|(key, millis, times)| {
            let own: Vec<f64> = times.iter().map(|t| *t as f64).collect();
            // default: the times of a test of `common` are not empty, since `common` holds only tests with `checks`
            // times and a suite is made of at least one check.
            let own = crate::history::median(&own).unwrap_or_default();
            let above = *millis as i64 - own.round() as i64;
            (
                above,
                Slowest {
                    unit: key.unit.to_string(),
                    name: key.name.to_string(),
                    millis: *millis,
                    median: own.round() as u64,
                },
            )
        })
        .collect();
    slowest.sort_by(|(a, x), (b, y)| b.cmp(a).then_with(|| (&x.unit, &x.name).cmp(&(&y.unit, &y.name))));
    slowest.truncate(LISTED);
    Some(Against {
        tests: common.len(),
        sum: common.iter().map(|(_, millis, _)| *millis).sum::<u64>() as f64,
        median,
        slowest: slowest.into_iter().map(|(_, s)| s).collect(),
    })
}

/// The tests of a check on a machine that took longer together than that machine's own history says.
#[derive(Clone, Debug, PartialEq)]
pub struct Slower {
    pub machine: String,
    /// What the tests the check shares with the machine's last merged checks took in it, in milliseconds.
    pub sum: u64,
    /// The median of what they took in each of those checks, and the line the check is judged by, in milliseconds.
    pub median: u64,
    pub line: u64,
    /// How many tests those are, and how many merged checks the median is of.
    pub tests: usize,
    pub checks: usize,
    /// The tests furthest above their own median in those checks, the most first, at most [`LISTED`].
    pub slowest: Vec<Slowest>,
}

/// A machine a check had tests on that is not judged, its merged checks being fewer than a judgement needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unjudged {
    pub machine: String,
    pub checks: usize,
}

/// A machine a check had tests on whose merged checks are enough to judge, but that has no test in common with the check:
/// every test of the check on it is missing from at least one of the checks, so that nothing was compared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unshared {
    pub machine: String,
    /// How many merged checks it was to be compared with.
    pub checks: usize,
}

/// What a check's tests say against the history of the machines they ran on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judged {
    pub slower: Vec<Slower>,
    /// The machines it had tests on that have too few merged checks, so that nothing is said of how long those took.
    pub unjudged: Vec<Unjudged>,
    /// The machines it had tests on that have merged checks enough, but no test in common with the check.
    pub unshared: Vec<Unshared>,
    /// How many of its tests said no machine they ran on, which are not judged.
    pub unnamed: usize,
}

/// What a check's tests, those that passed, say against each machine's own history: a machine's tests are slower where
/// the sum of those they share with each of its last merged checks is past the median of those checks' sums by
/// [`SLOWER_BY`] times. A machine with fewer merged checks than `suites.samples` is not judged, and is said so; where
/// `suites` is judged by no number of values nothing is said.
pub fn slower(suites: &Suites, check: &Merge) -> Judged {
    let mut judged = Judged::default();
    if suites.samples == 0 {
        return judged;
    }
    let mut on: BTreeMap<&str, Vec<(&NamedTest, u64)>> = BTreeMap::new();
    for (key, millis) in &check.tests {
        match check.machines.get(key) {
            Some(machine) => on.entry(machine.name()).or_default().push((key, *millis)),
            None => judged.unnamed += 1,
        }
    }
    for (machine, tests) in on {
        let suite = suites.of.iter().find(|suite| suite.machine == machine);
        let Some(suite) = suite.filter(|suite| suite.checks >= suites.samples) else {
            judged.unjudged.push(Unjudged {
                machine: machine.to_string(),
                // default: a machine with no suite has no merged check.
                checks: suite.map_or(0, |suite| suite.checks),
            });
            continue;
        };
        let Some(found) = against(suite, &tests) else {
            judged.unshared.push(Unshared {
                machine: machine.to_string(),
                checks: suite.checks,
            });
            continue;
        };
        if found.sum > found.median * SLOWER_BY {
            judged.slower.push(Slower {
                machine: machine.to_string(),
                sum: found.sum.round() as u64,
                median: found.median.round() as u64,
                line: (found.median * SLOWER_BY).round() as u64,
                tests: found.tests,
                checks: suite.checks,
                slowest: found.slowest,
            });
        }
    }
    judged
}

/// Where a machine's latest merged check stands against its earlier ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Latest {
    /// The work whose merge it was.
    pub work: WorkNumber,
    /// What the tests it shares with the machine's earlier merged checks took in it, the median of what they took in
    /// each of those, and the line, in milliseconds.
    pub sum: u64,
    pub median: u64,
    pub line: u64,
    pub tests: usize,
    /// Whether the check was past the line.
    pub slower: bool,
}

/// What a machine's latest merged check can be said of, against the ones before it.
#[derive(Clone, Debug, PartialEq)]
pub enum LatestStanding {
    /// The machine has fewer merged checks before its latest than a judgement needs, or none is asked for.
    TooFew,
    /// It has merged checks enough before its latest, but no test of the latest is in every one of them, so that
    /// nothing was compared.
    Unshared,
    /// The tests the latest shares with the ones before it, against what they took in those.
    Judged(Latest),
}

/// What a machine's merged checks say.
#[derive(Clone, Debug, PartialEq)]
pub struct MachineTimes {
    pub machine: String,
    /// How many merged checks have tests that ran on it.
    pub checks: usize,
    pub standing: LatestStanding,
}

impl History {
    /// What each machine's merged checks say: how many there are, and where the latest stands against the
    /// `samples + 1` before it where there are `samples`.
    pub fn machines(&self) -> Vec<MachineTimes> {
        let samples = self.samples;
        (self.by_machine().into_iter())
            .map(|(machine, merges)| {
                let standing = match merges.split_last() {
                    Some((last, earlier)) if samples > 0 && earlier.len() >= samples => {
                        let suite = suite_of(machine, &earlier[earlier.len().saturating_sub(samples + 1)..]);
                        let times = last.times();
                        let tests: Vec<(&NamedTest, u64)> = (times.machines.iter())
                            .filter(|(_, on)| on.name() == machine)
                            .filter_map(|(key, _)| times.tests.get(key).map(|millis| (key, *millis)))
                            .collect();
                        match against(&suite, &tests) {
                            Some(found) => LatestStanding::Judged(Latest {
                                work: last.work,
                                sum: found.sum.round() as u64,
                                median: found.median.round() as u64,
                                line: (found.median * SLOWER_BY).round() as u64,
                                tests: found.tests,
                                slower: found.sum > found.median * SLOWER_BY,
                            }),
                            None => LatestStanding::Unshared,
                        }
                    }
                    _ => LatestStanding::TooFew,
                };
                MachineTimes {
                    machine: machine.to_string(),
                    checks: merges.len(),
                    standing,
                }
            })
            .collect()
    }
}

/// What the merged checks of a project say: how many there are, what each machine's say, and the series of the merges.
#[derive(Clone, Debug, PartialEq)]
pub struct Tested {
    pub project: Option<String>,
    pub checks: usize,
    pub machines: Vec<MachineTimes>,
    pub series: Vec<Row>,
}

impl History {
    /// What the merged checks of the project say, judged by the history where at least `samples` of them tell it: with
    /// none, only the series.
    pub fn tested(&self, project: Option<String>) -> Tested {
        Tested {
            project,
            checks: self.len(),
            machines: self.machines(),
            series: self.series(SERIES_ROWS),
        }
    }

    /// How long one test of the project's CI may run before it is stopped, in milliseconds: the line of the slowest
    /// passed test of each of the latest `samples` merged checks, one value to a check, since what is judged is how slow
    /// the slowest test of a check may be, not how slow a test is among the thousands each check runs. A merged check
    /// that read no passed test's time has no value and is passed over: the history is the latest `samples` checks that
    /// have one, and there is no line from fewer.
    pub fn test_time(&self) -> Option<f64> {
        let samples = self.samples;
        if samples == 0 {
            return None;
        }
        let values: Vec<f64> = (self.checks.iter().rev())
            .filter_map(|past| past.slowest.map(|millis| millis as f64))
            .take(samples)
            .collect();
        if values.len() < samples {
            return None;
        }
        line(&values).filter(|line| *line > 0.0)
    }
}

/// The median of the times of each test the fast runs of these works read gave a time for, in milliseconds, by its name,
/// which is the name a request of `run_tests` asks for it by: where a run gave a time for several tests of the name, in
/// units of their own, their times together are what the name took in that run. A test counts where it passed, or where
/// the budget stopped it (the work's [`work::ShortOfTime`] of that call says so), with the time it ran, which is less
/// than it would have taken; a test that failed took the time of its failure, which says nothing of what the test
/// takes, as where a commit is made to fail on purpose to show a test red; one the budget did not start has no time,
/// and so no reading.
pub fn fast_medians<'a>(works: impl Iterator<Item = &'a Work>) -> BTreeMap<String, f64> {
    let mut times: BTreeMap<&'static str, Vec<u64>> = BTreeMap::new();
    for work in works {
        fast_times(work, (0, 0), &mut times);
    }
    medians_of(&times)
}

/// Adds the times of each test that the fast runs of the work gave ([`fast_medians`]), by the test's name, of what the
/// work's records hold past this many readings of runs and this many calls short of time, which were taken before.
pub(crate) fn fast_times(work: &Work, (readings, short): (usize, usize), times: &mut BTreeMap<&'static str, Vec<u64>>) {
    let stopped = |from: usize| -> BTreeSet<(String, &str)> {
        (work.short_of_time.iter().skip(from))
            .flat_map(|short| {
                let asking = format!("call/{}", short.call.0);
                (short.tests.iter())
                    .filter(|test| test.how == work::ShortHow::Stopped)
                    .map(move |test| (asking.clone(), test.name.as_str()))
            })
            .collect()
    };
    let (all, new) = (stopped(0), stopped(short));
    let mut read = HashSet::new();
    let runs = (work.timed.iter().map(|timed| &timed.reading).enumerate())
        .filter(|(_, reading)| reading.run.is_none_or(|run| read.insert(run)))
        .filter(|(_, reading)| reading.source == Source::Fast);
    for (at, reading) in runs {
        // Of a reading taken before, only what a call said to be short of time since adds to it.
        let counts = |passed: bool, name: &str| match at < readings {
            true => {
                let key = (reading.asking.clone(), name);
                !passed && new.contains(&key)
            }
            false => passed || all.contains(&(reading.asking.clone(), name)),
        };
        let mut took: BTreeMap<&'static str, u64> = BTreeMap::new();
        for test in &reading.tests {
            // A test the run gave no time for has no reading.
            let Some(millis) = test.millis else {
                continue;
            };
            let name: &'static str = test.test.name;
            if counts(test.passed, name) {
                *took.entry(name).or_default() += millis;
            }
        }
        for (name, millis) in took {
            times.entry(name).or_default().push(millis);
        }
    }
}

/// The median of each test's times.
pub(crate) fn medians_of(times: &BTreeMap<&'static str, Vec<u64>>) -> BTreeMap<String, f64> {
    (times.iter())
        .filter_map(|(name, values)| {
            let values: Vec<f64> = values.iter().map(|millis| *millis as f64).collect();
            median(&values).map(|median| (name.to_string(), median))
        })
        .collect()
}

/// How many groups of runs, from the one a step became slower at on, must all be past the line of the groups before
/// them for the step to be slower: one group's median may be one run's alone, and a step that is slower stays slower in
/// the next.
pub const STEP_RUN_OF: usize = 2;

/// The smallest rise of a step's medians, in milliseconds, that is said where the fast workflow's runs alone read the
/// step: a smaller one is too small to act on (principle judged-by-own-history).
const FAST_RISE_SAID_MS: f64 = 500.0;

/// How many commits of main, the newest, a project's runs are judged over: the history of a step is drawn from the runs
/// that stood on them. What a judgment costs follows the runs it reads, which grow with every run kept, so that the
/// history is the latest of them, as the check before a merge judges by the last merged checks of a machine.
pub const STEP_HISTORY: usize = 200;

/// A step of the fast workflow's commands, or of a nightly workflow that reports its steps, that became slower on a
/// machine from a commit of main, as the history of its own runs says ([`steps_slower`]).
#[derive(Clone, Debug, PartialEq)]
pub struct StepSlower {
    /// The project of the works whose runs were slower, none for works of no project: what is compared is the step of one
    /// project's runs with the same step of its own earlier ones.
    pub project: Option<String>,
    /// The commit of main the runs that were slower stood on, from which the step is slower, whole.
    pub base: String,
    /// The work whose merge made that commit, where its message names one.
    pub work: Option<u64>,
    pub command: String,
    pub step: String,
    pub unit: String,
    pub machine: String,
    /// The median of the step's groups before it became slower, in milliseconds.
    pub before: f64,
    /// The median of its groups since, in milliseconds.
    pub after: f64,
    /// The line of the groups before it became slower, in milliseconds.
    pub line: f64,
    /// How many commits of main, the first one included, the step has been past the line at: each has a run that was
    /// judged.
    pub groups: usize,
    /// How many runs of those commits were judged, and the newest of them, at most [`STEP_RUNS_SAID`], oldest first.
    pub used_runs: usize,
    pub used: Vec<StepRun>,
    /// How many runs of those commits were left out because the step or its job did not end well ([`judged`]), and the
    /// newest of them, at most [`STEP_RUNS_SAID`], oldest first.
    pub left_out_runs: usize,
    pub left_out: Vec<StepRun>,
    /// What was said of the step before, where this is a further rise past it; none for a rise said of no earlier one.
    /// Where it is set, `before` is what the step took before the earliest rise still in force, and `line` what it must
    /// pass to be slower than what was said.
    pub again: Option<SaidBefore>,
}

/// The level a step was said slower at before, as a further rise is judged against it.
#[derive(Clone, Debug, PartialEq)]
pub struct SaidBefore {
    /// What that rise comes to on the machine of the further rise, in milliseconds.
    pub level: f64,
    pub of: SaidOf,
}

/// Where a step was said slower before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaidOf {
    /// The observation that said it.
    Observation(u64),
    /// The one to be said at this place of the same judgment's steps, which has no number until it is added.
    Earlier(usize),
}

/// How many runs an observation of a slower step names, of those it judged and of those it left out.
pub const STEP_RUNS_SAID: usize = 8;

/// A run a step was read from, as the observation of a slower step names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRun {
    /// The number GitHub gives the run; for a reading of main from a nightly run, the number of that run.
    pub run: String,
    /// The job that reported the step, none where the record was kept before it was.
    pub job: Option<String>,
    /// Whether that job passed, none where no pass or failure of it is known.
    pub job_passed: Option<bool>,
    /// What the project said of how the step ended, none where it said nothing.
    pub status: Option<Status>,
}

/// Which step it is, on which machine it ran.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct StepOf {
    machine: String,
    command: String,
    step: String,
    unit: String,
}

/// The steps and the jobs' names that the runs kept have, each held once.
#[derive(Debug, Default)]
pub(crate) struct StepNames {
    steps: BTreeSet<Arc<StepOf>>,
    jobs: BTreeSet<Arc<str>>,
}

/// A step of a run as [`StepsOf`] keeps it.
#[derive(Debug)]
struct StepRow {
    of: Arc<StepOf>,
    millis: u64,
    job: Option<Arc<str>>,
    job_passed: Option<bool>,
    status: Option<Status>,
    /// Whether what it took is what the step takes ([`judged`]).
    judged: bool,
}

/// What the judging of steps reads of a run of the fast workflow, or of a reading of main, that stood on a known commit
/// of main: its steps that name a machine.
#[derive(Debug)]
pub(crate) struct StepsOf {
    nightly: bool,
    base: work::timed::Base,
    /// The run as a step of it names it.
    run: String,
    steps: Vec<StepRow>,
}

impl StepsOf {
    /// What is read of this reading; none where nothing of it is judged.
    pub(crate) fn of(reading: &Reading, names: &mut StepNames) -> Option<StepsOf> {
        let nightly = reading.source == Source::Nightly;
        if !nightly && !reading.source.of_fast_workflow() {
            return None;
        }
        let base = reading.base.clone()?;
        let run = match (reading.run, reading.asking.strip_prefix("nightly/")) {
            (Some(run), _) => run.to_string(),
            (None, Some(run)) => run.to_string(),
            (None, None) => reading.asking.clone(),
        };
        let steps = (reading.steps.iter())
            .filter_map(|step| {
                let of = StepOf {
                    machine: step.machine.clone()?,
                    command: step.command.clone(),
                    step: step.step.clone(),
                    unit: step.unit.clone(),
                };
                let of = match names.steps.get(&of) {
                    Some(of) => of.clone(),
                    None => {
                        let of = Arc::new(of);
                        names.steps.insert(of.clone());
                        of
                    }
                };
                let job = step.job.as_deref().map(|job| match names.jobs.get(job) {
                    Some(job) => job.clone(),
                    None => {
                        let job: Arc<str> = job.into();
                        names.jobs.insert(job.clone());
                        job
                    }
                });
                Some(StepRow {
                    of,
                    millis: step.millis,
                    job,
                    job_passed: reading.job_result(step),
                    status: step.status,
                    judged: judged(reading, step),
                })
            })
            .collect();
        Some(StepsOf {
            nightly,
            base,
            run,
            steps,
        })
    }

    /// The commit of main the run stood on: when it was made, and which it is.
    pub(crate) fn stood(&self) -> (u64, &str) {
        (self.base.time, self.base.commit.as_str())
    }

    fn step_run(&self, step: &StepRow) -> StepRun {
        StepRun {
            run: self.run.clone(),
            job: step.job.as_deref().map(str::to_string),
            job_passed: step.job_passed,
            status: step.status,
        }
    }
}

/// Whether the seconds of a step say what the step takes: the step ended well. Where the project says how it ended, that
/// is what counts, since a job that failed may hold steps that ran to their end, and a job that passed a step the project
/// knows stopped; where it says nothing, the step counts if its job passed. A step whose job is not known to have passed,
/// as one that failed, was cancelled or skipped, or one kept before the job was, is not judged: the seconds a step took
/// before it stopped are no seconds of the step.
fn judged(reading: &Reading, step: &Step) -> bool {
    match step.status {
        Some(Status::Ok) => true,
        Some(Status::Failed) => false,
        None => reading.job_result(step) == Some(true),
    }
}

/// Every run whose steps are judged, each with the project it is of: the runs of the works, each run once however many
/// rounds of the check read it ([`each_run_once`]), and the readings of main.
pub fn step_readings<'a>(
    works: impl Iterator<Item = (Option<&'a str>, &'a Work)> + 'a,
    mains: impl Iterator<Item = (Option<&'a str>, &'a Reading)> + 'a,
) -> impl Iterator<Item = (Option<&'a str>, &'a Reading)> + 'a {
    let works = works.flat_map(|(project, work)| {
        each_run_once(work.timed.iter().map(|t| &t.reading)).map(move |reading| (project, reading))
    });
    works.chain(mains)
}

/// The steps of the fast runs, and of the readings of main a nightly workflow made, that became slower. The runs are
/// grouped by the commit of main they stood on, and the commits ordered by when they were made; a step's value in a
/// group is the median of what it took in the group's runs, and a run that took no such step on that machine has no
/// value there, never none seconds. A step on a machine is slower from a group where every group from it on, at least
/// [`STEP_RUN_OF`] of them, is past the line of the groups before it: the larger of the line of the groups' values and
/// of the line of every run of those groups ([`crate::history::line`] of each), since the runs of a commit swing far
/// more than their median, and a median that stays within what single runs of the history reached is no slower step.
/// The earliest such group is taken back over the groups right before it that are past that line too, which began the
/// run. It is found the same whenever the runs are looked at, however long the step has been slower. Where every group
/// is one run, the two lines are one. A step is not judged where fewer than [`HISTORY_SAMPLES`] groups are before the
/// run, and the line it is given is the larger of the two lines of those groups, which may stand under the line the run
/// was found past, drawn from more groups. A run that stood on
/// no known commit of main, and a step with no machine, are not judged. A project's runs are judged over the newest
/// [`STEP_HISTORY`] commits of main they stood on.
///
/// What was said of a step (`said`) holds for its step on every machine, so that one rise is said once. A rise said on
/// a machine from a commit is in force on a machine that has [`HISTORY_SAMPLES`] commits before that commit, until
/// [`HISTORY_SAMPLES`] commits there since it have a median nearer what the step took before than what was said. Its
/// size is what the commits since that commit took on the machine it was said on over those before: the median of the
/// first [`STEP_RUN_OF`], which said it, or where larger the median of those of the first [`HISTORY_SAMPLES`] that are
/// not past that by more than the swing of the history before (its line less its median, or nothing where the line stands
/// under it, as of two values), since a commit past that is a further rise. While one is in force, a step is slower
/// only where its latest commits, at least [`STEP_RUN_OF`], are each past the level before times the largest such
/// rise, plus the distance of the line of the history before from its median. What one call gives counts as said for
/// the machines judged after it.
///
/// Each reading comes with the project of its work, or of the nightly
/// workflow that made it, since the steps of one project's runs say nothing of another's. Where `only` is a reading,
/// with its project, only the steps it has are judged: what a run adds to the history can change nothing else. In the
/// order of the projects, machines, commands, names and units.
pub fn steps_slower<'a>(
    readings: impl Iterator<Item = (Option<&'a str>, &'a Reading)>,
    only: Option<(Option<&str>, &Reading)>,
    said: &BTreeMap<store::SlowStep, store::SlowStepSaid>,
) -> Vec<StepSlower> {
    let mut names = StepNames::default();
    let kept: Vec<(Option<&str>, StepsOf)> = readings
        .filter_map(|(project, reading)| Some((project, StepsOf::of(reading, &mut names)?)))
        .collect();
    slower_of(kept.iter().map(|(project, run)| (*project, run)), only, said)
}

/// [`steps_slower`] of what is kept of each run.
pub(crate) fn slower_of<'a>(
    readings: impl Iterator<Item = (Option<&'a str>, &'a StepsOf)>,
    only: Option<(Option<&str>, &Reading)>,
    said: &BTreeMap<store::SlowStep, store::SlowStepSaid>,
) -> Vec<StepSlower> {
    // The project, machine, command, step and unit of a step.
    type Key<'k> = (Option<&'k str>, &'k str, &'k str, &'k str, &'k str);
    // What a step took in each run of a commit of main that is judged: the commit's work, the seconds, and the runs.
    struct Group {
        work: Option<u64>,
        took: Vec<f64>,
        used: Vec<StepRun>,
    }
    // A commit of main: when it was made, and which it is.
    type Commit<'c> = (u64, &'c str);
    // A rise said of a step on a machine from a commit, as it bears on the runs of one project.
    struct Rise<'r> {
        project: Option<&'r str>,
        machine: &'r str,
        since: Commit<'r>,
        of: SaidOf,
    }
    // The steps looked at, as those of the reading it is asked of, so that what is not looked at is not grouped.
    let wanted: Option<HashSet<Key>> = only.map(|(project, reading)| {
        (reading.steps.iter())
            .filter_map(|step| {
                let machine = step.machine.as_deref()?;
                Some((
                    project,
                    machine,
                    step.command.as_str(),
                    step.step.as_str(),
                    step.unit.as_str(),
                ))
            })
            .collect()
    });
    let readings: Vec<(Option<&str>, &StepsOf)> = readings.collect();
    // The oldest commit of main each project's runs are judged over: the newest [`STEP_HISTORY`] of those its runs stood on.
    let mut commits: BTreeMap<Option<&str>, BTreeSet<Commit>> = BTreeMap::new();
    for (project, reading) in &readings {
        commits.entry(*project).or_default().insert(reading.stood());
    }
    let oldest: BTreeMap<Option<&str>, Commit> = commits
        .iter()
        .filter_map(|(project, commits)| Some((*project, *commits.iter().rev().nth(STEP_HISTORY - 1)?)))
        .collect();
    // What was said, by command, step and unit, with each project whose runs stood on its commit: a commit no run of a
    // project stands on is older than what is judged.
    let mut said_on: HashMap<&str, Vec<(Option<&str>, Commit)>> =
        said.keys().map(|step| (step.base.as_str(), Vec::new())).collect();
    for (project, commits) in &commits {
        for commit in commits {
            if let Some(stood) = said_on.get_mut(commit.1) {
                stood.push((*project, *commit));
            }
        }
    }
    let mut rises: BTreeMap<(&str, &str, &str), Vec<Rise>> = BTreeMap::new();
    for (step, by) in said {
        let stood = said_on.get(step.base.as_str()).into_iter().flatten();
        for &(project, since) in stood.filter(|(project, _)| project.is_none_or(|project| project == by.project)) {
            let of = (step.command.as_str(), step.step.as_str(), step.unit.as_str());
            rises.entry(of).or_default().push(Rise {
                project,
                machine: step.machine.as_str(),
                since,
                of: SaidOf::Observation(by.observation),
            });
        }
    }
    // The machine, command, step and unit whose runs tell the size of a rise said of a step looked at.
    let sizes: HashSet<(&str, &str, &str, &str)> = (wanted.iter().flatten())
        .flat_map(|&(_, _, command, step, unit)| {
            (rises.get(&(command, step, unit)).into_iter().flatten())
                .map(move |rise| (rise.machine, command, step, unit))
        })
        .collect();
    // For each step, each commit of main with its time, and what the step took in the runs on it that are judged.
    let mut found: BTreeMap<Key, BTreeMap<Commit, Group>> = BTreeMap::new();
    // The steps a nightly workflow measured, whose every rise is said.
    let mut nightly_steps: HashSet<Key> = HashSet::new();
    // For each step, each commit of main with its time, and the runs on it that are left out ([`judged`]): they are no
    // group of the step, so that a commit with none judged has no value.
    let mut left: BTreeMap<Key, BTreeMap<Commit, Vec<StepRun>>> = BTreeMap::new();
    for (project, reading) in readings {
        let stood = reading.stood();
        if oldest.get(&project).is_some_and(|oldest| stood < *oldest) {
            continue;
        }
        for step in &reading.steps {
            let of = &*step.of;
            let key = (
                project,
                of.machine.as_str(),
                of.command.as_str(),
                of.step.as_str(),
                of.unit.as_str(),
            );
            // Besides the steps looked at, the runs that tell the size of what was said of them.
            if wanted.as_ref().is_some_and(|wanted| !wanted.contains(&key))
                && !sizes.contains(&(key.1, key.2, key.3, key.4))
            {
                continue;
            }
            if reading.nightly {
                nightly_steps.insert(key);
            }
            if !step.judged {
                left.entry(key)
                    .or_default()
                    .entry(stood)
                    .or_default()
                    .push(reading.step_run(step));
                continue;
            }
            let group = found.entry(key).or_default().entry(stood).or_insert_with(|| Group {
                work: reading.base.work,
                took: Vec::new(),
                used: Vec::new(),
            });
            group.took.push(step.millis as f64);
            group.used.push(reading.step_run(step));
        }
    }
    let mut slower: Vec<StepSlower> = Vec::new();
    for (&(project, machine, command, step, unit), groups) in &found {
        if wanted
            .as_ref()
            .is_some_and(|wanted| !wanted.contains(&(project, machine, command, step, unit)))
        {
            continue;
        }
        let nightly = nightly_steps.contains(&(project, machine, command, step, unit));
        let ordered: Vec<(&Commit, &Group)> = groups.iter().collect();
        let values: Vec<f64> = ordered.iter().filter_map(|(_, group)| median(&group.took)).collect();
        if values.len() < HISTORY_SAMPLES + STEP_RUN_OF {
            continue;
        }
        let runs_of = |groups: &[(&Commit, &Group)]| -> Vec<f64> {
            (groups.iter())
                .flat_map(|(_, group)| group.took.iter().copied())
                .collect()
        };
        let step_of = (command, step, unit);
        let commits_here: Vec<Commit> = ordered.iter().map(|(commit, _)| **commit).collect();
        // The rises in force here: each with the commit it was said from and the runs of the machine it was said on.
        let in_force: Vec<(Commit, Series, &Rise)> = (rises.get(&step_of).into_iter().flatten())
            .filter(|rise| rise.project == project)
            .filter_map(|rise| {
                let since = rise.since;
                let start = commits_here.partition_point(|one| *one < since);
                if start < HISTORY_SAMPLES {
                    return None;
                }
                let on = Series::of(
                    found
                        .get(&(project, rise.machine, command, step, unit))?
                        .iter()
                        .map(|(commit, group)| (*commit, group.took.as_slice())),
                );
                let size = on.rise(since, since)?;
                let halfway = median(&values[..start])? * (1.0 + size) / 2.0;
                let back = (values[start..].windows(HISTORY_SAMPLES))
                    .any(|later| median(later).is_some_and(|later| later <= halfway));
                (!back).then_some((since, on, rise))
            })
            .collect();
        // Where one is in force: the commits before the earliest, and the largest rise over what those took.
        let said_level = (in_force.iter().map(|(since, ..)| *since).min()).and_then(|first| {
            let start = commits_here.partition_point(|one| *one < first);
            let (size, of) = (in_force.iter())
                .filter_map(|(since, on, rise)| Some((on.rise(*since, first)?, rise.of)))
                .max_by(|one, other| one.0.total_cmp(&other.0))?;
            Some((start, median(&values[..start])?, size, of))
        });
        let (at, before_median, after_median, line, again) = match said_level {
            Some((start, usual, size, of)) => {
                let Some(history) = line(&values[..start])
                    .zip(line(&runs_of(&ordered[..start])))
                    .map(|(medians, runs)| medians.max(runs))
                else {
                    continue;
                };
                let level = usual * size;
                let bound = level + history - usual;
                let mut at = values.len();
                while at > start && values[at - 1] > bound {
                    at -= 1;
                }
                if values.len() - at < STEP_RUN_OF {
                    continue;
                }
                // default: at least two groups are from `at` on.
                let after = median(&values[at..]).unwrap_or_default();
                if !nightly && after - level < FAST_RISE_SAID_MS {
                    continue;
                }
                (at, usual, after, bound, Some(SaidBefore { level, of }))
            }
            None => {
                // The smallest value from each group to the end, which a line must be under for every group from it to be past.
                let mut least_from = vec![f64::INFINITY; values.len() + 1];
                for at in (0..values.len()).rev() {
                    least_from[at] = least_from[at + 1].min(values[at]);
                }
                // The groups before the one looked at, as the line is drawn from them: their medians, and every run of them,
                // since a run swings far more than the median of a commit's runs, and a median past the line of the medians
                // alone may stand where single runs of the history went before.
                let mut before = Counted::new(&values);
                let mut before_runs = Counted::new(&runs_of(&ordered));
                values[..HISTORY_SAMPLES].iter().for_each(|value| before.add(*value));
                runs_of(&ordered[..HISTORY_SAMPLES])
                    .into_iter()
                    .for_each(|run| before_runs.add(run));
                let mut start = None;
                for at in HISTORY_SAMPLES..=values.len() - STEP_RUN_OF {
                    // default: groups before the first one looked at are not empty, so that they have a line.
                    let of_medians = line_of_sorted(&before).unwrap_or(f64::INFINITY);
                    // default: every group has a run, so that the groups before the first one looked at have runs and a line.
                    let of_runs = line_of_sorted(&before_runs).unwrap_or(f64::INFINITY);
                    let line = of_medians.max(of_runs);
                    if least_from[at] > line {
                        start = Some((at, line));
                        break;
                    }
                    before.add(values[at]);
                    runs_of(&ordered[at..=at])
                        .into_iter()
                        .for_each(|run| before_runs.add(run));
                }
                let Some((at, past)) = start else {
                    continue;
                };
                // The run began with the groups right before the one found that are past its line as well.
                let mut run = at;
                while run > 0 && values[run - 1] > past {
                    run -= 1;
                }
                // The groups before the run are the history the step is slower than: fewer than a line needs, and it is not judged.
                let Some(line) = line(&values[..run])
                    .zip(line(&runs_of(&ordered[..run])))
                    .map(|(medians, runs)| medians.max(runs))
                    .filter(|_| run >= HISTORY_SAMPLES)
                else {
                    continue;
                };
                let at = run;
                // default: the groups before the start are not empty, as the start is past the first groups.
                let before_median = median(&values[..at]).unwrap_or_default();
                // default: the groups from the start are not empty, as the latest groups are among them.
                let after_median = median(&values[at..]).unwrap_or_default();
                if !nightly && after_median - before_median < FAST_RISE_SAID_MS {
                    continue;
                }
                (at, before_median, after_median, line, None)
            }
        };
        let (commit, group) = ordered[at];
        let first = *commit;
        let base = first.1;
        // The runs of the commits from the one it became slower at: those judged, and those left out for the step or its job.
        let used: Vec<&StepRun> = (ordered[at..].iter())
            .flat_map(|(_, group)| group.used.iter())
            .collect();
        let left_out: Vec<&StepRun> = (left.get(&(project, machine, command, step, unit)).into_iter())
            .flat_map(|commits| commits.range(first..))
            .flat_map(|(_, runs)| runs.iter())
            .collect();
        let newest = |runs: &[&StepRun]| -> Vec<StepRun> {
            runs[runs.len().saturating_sub(STEP_RUNS_SAID)..]
                .iter()
                .map(|run| (*run).clone())
                .collect()
        };
        let kept = store::SlowStep {
            base: base.to_string(),
            command: command.to_string(),
            step: step.to_string(),
            unit: unit.to_string(),
            machine: machine.to_string(),
        };
        // What was said of this commit and machine already is not said again ([`Driver::say_slower`]).
        if !said.contains_key(&kept) {
            rises.entry(step_of).or_default().push(Rise {
                project,
                machine,
                since: first,
                of: SaidOf::Earlier(slower.len()),
            });
        }
        slower.push(StepSlower {
            project: project.map(str::to_string),
            base: base.to_string(),
            work: group.work,
            command: command.to_string(),
            step: step.to_string(),
            unit: unit.to_string(),
            machine: machine.to_string(),
            before: before_median,
            after: after_median,
            line,
            groups: ordered.len() - at,
            used_runs: used.len(),
            used: newest(&used),
            left_out_runs: left_out.len(),
            left_out: newest(&left_out),
            again,
        });
    }
    slower
}

/// What a step took on one machine at each commit of main, the commits in order: the median of each commit's runs, and
/// the runs.
struct Series<'c, 't> {
    commits: Vec<(u64, &'c str)>,
    values: Vec<f64>,
    took: Vec<&'t [f64]>,
}

impl<'c, 't> Series<'c, 't> {
    fn of(groups: impl Iterator<Item = ((u64, &'c str), &'t [f64])>) -> Series<'c, 't> {
        let mut series = Series {
            commits: Vec::new(),
            values: Vec::new(),
            took: Vec::new(),
        };
        for (commit, took) in groups {
            if let Some(value) = median(took) {
                series.commits.push(commit);
                series.values.push(value);
                series.took.push(took);
            }
        }
        series
    }

    /// What the commits from `since` on take over what those before `usual_until` took. The first [`STEP_RUN_OF`] said
    /// the rise. The first [`HISTORY_SAMPLES`] read it better as more come, leaving out those past what was said by more
    /// than the swing of the history before, which are a further rise.
    fn rise(&self, since: (u64, &str), usual_until: (u64, &str)) -> Option<f64> {
        let until = self.commits.partition_point(|commit| *commit < usual_until);
        let usual = median(&self.values[..until])?;
        let runs: Vec<f64> = self.took[..until]
            .iter()
            .flat_map(|took| took.iter().copied())
            .collect();
        // The line of two values stands under their median ([`crate::history::line`]): that is no swing, not one less
        // than nothing.
        let swing = (line(&self.values[..until])?.max(line(&runs)?) - usual).max(0.0);
        let start = self.commits.partition_point(|commit| *commit < since);
        let first = |count: usize| &self.values[start..self.values.len().min(start + count)];
        let said = median(first(STEP_RUN_OF))?;
        let near: Vec<f64> = (first(HISTORY_SAMPLES).iter().copied())
            .filter(|value| *value <= said + swing)
            .collect();
        Some(said.max(median(&near)?) / usual)
    }
}

/// The values of a series that are added one at a time, kept as a count of each distinct value in a tree, so that a line
/// is drawn from the values so far in a time of the logarithm of how many there are, and each prefix of a series has its
/// own in time of the series' length, not of its square.
struct Counted {
    /// Each distinct value of the whole series, the smallest first.
    distinct: Vec<f64>,
    /// How many of the values added are each of them, as a tree indexed from one, each place holding the sum of the
    /// places below it that its lowest set bit says.
    tree: Vec<usize>,
    /// How many values are added.
    count: usize,
}

impl Counted {
    /// A count of none of the values of a series.
    fn new(series: &[f64]) -> Counted {
        let mut distinct = series.to_vec();
        distinct.sort_by(f64::total_cmp);
        distinct.dedup();
        let tree = vec![0; distinct.len() + 1];
        Counted {
            distinct,
            tree,
            count: 0,
        }
    }

    /// Adds a value of the series.
    fn add(&mut self, value: f64) {
        self.count += 1;
        let mut place = self
            .distinct
            .partition_point(|distinct| distinct.total_cmp(&value).is_lt())
            + 1;
        while place < self.tree.len() {
            self.tree[place] += 1;
            place += place.isolate_lowest_one();
        }
    }
}

impl Sorted for Counted {
    fn count(&self) -> usize {
        self.count
    }

    fn nth(&self, place: usize) -> f64 {
        // The distinct values whose counts, with those before them, do not pass the place, which are before the one at it.
        let (mut found, mut left) = (0, place);
        // default: a series of no value has no step to descend by, and no line is drawn from one, as `median_of_sorted`
        // gives none for a count of none before it asks for a place.
        let mut step = (self.tree.len() - 1).checked_ilog2().map_or(0, |bits| 1 << bits);
        while step > 0 {
            if found + step < self.tree.len() && self.tree[found + step] <= left {
                found += step;
                left -= self.tree[found];
            }
            step >>= 1;
        }
        self.distinct[found]
    }
}

/// What the engine says to the architect of a step that became slower, as the title and the text of an observation, in
/// the words of the flow: the text for a commit a work merged where `merged` says one, else the other. Seconds are given
/// to the millisecond, so that a median before, a median since and a line that differ by a few hundredths of a second
/// are not all one figure.
pub fn say_slower(words: &ObservedWords, slower: &StepSlower, merged: Option<WorkNumber>) -> (String, String) {
    let seconds = |millis: f64| format!("{:.3}", millis / 1000.0);
    let (before, after, line) = (seconds(slower.before), seconds(slower.after), seconds(slower.line));
    // default: the text for a commit that no work the engine holds merged is the one that does not say a work.
    let work = merged.map(|work| work.to_string()).unwrap_or_default();
    let (groups, used, failed) = (
        slower.groups.to_string(),
        slower.used_runs.to_string(),
        slower.left_out_runs.to_string(),
    );
    let (used_runs, failed_runs) = (said_runs(&slower.used), said_runs(&slower.left_out));
    // A further rise gives the level said before and the observation that said it.
    let (level, observation) = match &slower.again {
        Some(SaidBefore { level, of }) => (
            seconds(*level),
            match of {
                SaidOf::Observation(number) => number.to_string(),
                SaidOf::Earlier(_) => String::new(),
            },
        ),
        None => Default::default(),
    };
    let slots = [
        ("machine", slower.machine.as_str()),
        ("command", slower.command.as_str()),
        ("step", slower.step.as_str()),
        ("unit", slower.unit.as_str()),
        ("base", slower.base.as_str()),
        ("work", work.as_str()),
        ("before", before.as_str()),
        ("after", after.as_str()),
        ("line", line.as_str()),
        ("groups", groups.as_str()),
        ("used", used.as_str()),
        ("used_runs", used_runs.as_str()),
        ("failed", failed.as_str()),
        ("failed_runs", failed_runs.as_str()),
        ("said", level.as_str()),
        ("observation", observation.as_str()),
    ];
    let (title, text) = match (&slower.again, merged) {
        (None, Some(_)) => (&words.slower_title, &words.slower_text),
        (None, None) => (&words.slower_title, &words.slower_text_unowned),
        (Some(_), Some(_)) => (&words.slower_again_title, &words.slower_again_text),
        (Some(_), None) => (&words.slower_again_title, &words.slower_again_text_unowned),
    };
    (fill(title, &slots), fill(text, &slots))
}

/// The runs of a slower step, each as its number, the job that reported the step with whether it passed, and what the
/// project said of the step, joined by commas; a hyphen for none.
fn said_runs(runs: &[StepRun]) -> String {
    if runs.is_empty() {
        return "-".to_string();
    }
    let said: Vec<String> = (runs.iter())
        .map(|run| {
            // default: a step kept before its job was named has no job name, and the text says "a job" for it, as which
            // job reported it is not known.
            let job = run.job.as_deref().unwrap_or("a job");
            let passed = match run.job_passed {
                Some(true) => "passed",
                Some(false) => "failed",
                None => "no result",
            };
            let step = match run.status {
                Some(Status::Ok) => ", step ok",
                Some(Status::Failed) => ", step failed",
                None => "",
            };
            format!("{} ({job}: {passed}{step})", run.run)
        })
        .collect();
    said.join(", ")
}

/// One test of the work's runs, for the datum.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub unit: String,
    pub name: String,
    /// The median of its readings in the work's runs, in milliseconds, and how many readings there are.
    pub millis: u64,
    pub readings: usize,
    /// The commit of the latest of those runs, the one the test last passed on.
    pub commit: String,
}

/// What the datum `test_times` says of a work, before it is put in words.
#[derive(Clone, Debug, PartialEq)]
pub enum Facts {
    /// The work's host gives no time of any test.
    NoTimes,
    /// No fast run of the work has reported a test's time.
    NoneRead,
    /// What the work's fast runs reported.
    Read {
        /// How many merged checks the project has, and how many the comparisons need.
        checks: usize,
        samples: usize,
        /// Whether the history is long enough to tell which tests are new.
        compared: bool,
        /// The tests the work's fast runs reported: those in no merged check, and so new, where the history tells;
        /// every one of them where it does not. Those of the commit read latest are first, and of one commit the slowest.
        new: Vec<Listed>,
        /// How many of `new` there are in all.
        new_count: usize,
    },
}

/// The facts of the datum for a work's records: the tests its fast runs reported, those no merged check has where the
/// history of the project's merged checks is long enough to tell which they are. A fast run runs only the tests asked
/// for, so its readings are longer than a run of the whole suite gives and are set against no time of the merged checks;
/// a run of the full workflows, which the check before the merge and the act `precheck` ask for, is not read here. The
/// engine cannot tell which tests a commit holds, so each test is said with the commit it last passed on, and no time is
/// added across tests: a test of an earlier commit may be gone.
pub fn facts(work: &Work, history: &History) -> Facts {
    // Each test's times, with the commit of its latest reading: the runs are in the order they were kept.
    let mut readings: BTreeMap<NamedTest, (Vec<u64>, &str)> = BTreeMap::new();
    // The place of the latest run that gave a reading of each commit.
    let mut latest: BTreeMap<&str, usize> = BTreeMap::new();
    let runs = each_run_once(work.timed.iter().map(|t| &t.reading));
    for (place, reading) in runs.filter(|r| r.source == Source::Fast).enumerate() {
        for test in reading.tests.iter().filter(|t| t.passed) {
            // A test the run gave no time for has no reading.
            if let Some(millis) = test.millis {
                let (times, commit) = readings.entry(test.test).or_default();
                times.push(millis);
                *commit = &reading.commit;
                latest.insert(&reading.commit, place);
            }
        }
    }
    if readings.is_empty() {
        let none = work.timed.iter().any(|t| t.reading.source == Source::Command);
        return if none { Facts::NoTimes } else { Facts::NoneRead };
    }
    let samples = history.samples();
    let compared = samples > 0 && history.len() >= samples;
    let known = history.names();
    let mut new = Vec::new();
    for (key, (millis, commit)) in &readings {
        // A test a merged check has is not listed: its time is judged by the check before the merge, by machine.
        if known.contains(key) && compared {
            continue;
        }
        let mut sorted = millis.clone();
        sorted.sort_unstable();
        // default: a test is in `readings` only with a reading, so its list is never empty and has a median.
        let own = median(&sorted.iter().map(|m| *m as f64).collect::<Vec<_>>()).unwrap_or_default();
        new.push(Listed {
            unit: key.unit.to_string(),
            name: key.name.to_string(),
            millis: own.round() as u64,
            readings: sorted.len(),
            commit: commit.to_string(),
        });
    }
    // The commit read latest first, so that a list too long leaves out the tests of older commits.
    new.sort_by(|a, b| {
        latest
            .get(b.commit.as_str())
            .cmp(&latest.get(a.commit.as_str()))
            .then_with(|| b.millis.cmp(&a.millis))
            .then_with(|| (&a.unit, &a.name).cmp(&(&b.unit, &b.name)))
    });
    let new_count = new.len();
    new.truncate(LISTED);
    Facts::Read {
        checks: history.len(),
        samples,
        compared,
        new,
        new_count,
    }
}

/// The datum in the words its definition gives (`texts`, its `writes`), each filled with the facts and none written
/// here.
pub fn render(facts: &Facts, texts: &Texts) -> String {
    let says = |name: &str| texts.must(name);
    match facts {
        Facts::NoTimes => says("no_times").to_string(),
        Facts::NoneRead => says("none_read").to_string(),
        Facts::Read {
            checks,
            samples,
            compared,
            new,
            new_count,
        } => {
            let mut lines = vec![fill(says("basis"), &[("checks", &checks.to_string())])];
            if !compared {
                lines.push(fill(
                    says("not_compared"),
                    &[("checks", &checks.to_string()), ("needed", &samples.to_string())],
                ));
            }
            lines.push(says("covers").to_string());
            lines.push(says(if *compared { "new_title" } else { "all_title" }).to_string());
            for t in new {
                let slots = test_slots(t);
                lines.push(fill(says("test"), &slots_ref(&slots)));
            }
            if *new_count > new.len() {
                let left = new_count - new.len();
                lines.push(fill(says("more"), &[("left", &left.to_string())]));
            }
            lines.join("\n")
        }
    }
}

/// The slots a listed test fills its line with.
fn test_slots(t: &Listed) -> Vec<(&'static str, String)> {
    vec![
        ("name", t.name.clone()),
        ("unit", t.unit.clone()),
        ("millis", t.millis.to_string()),
        ("readings", t.readings.to_string()),
        // default: a commit named by fewer than ten characters is said whole.
        ("commit", t.commit.get(..10).unwrap_or(&t.commit).to_string()),
    ]
}

fn slots_ref<'a>(slots: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
    slots.iter().map(|(name, value)| (*name, value.as_str())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(history: &[Merge], rows: usize) -> Vec<Row> {
        History::of(0, history.to_vec()).series(rows)
    }

    fn machines(history: &[Merge], samples: usize) -> Vec<MachineTimes> {
        History::of(samples, history.to_vec()).machines()
    }

    fn test_time(history: &[Merge], samples: usize) -> Option<f64> {
        History::of(samples, history.to_vec()).test_time()
    }

    fn known_tests(history: &[Merge]) -> BTreeSet<NamedTest> {
        History::of(0, history.to_vec()).names().as_ref().clone()
    }

    fn facts(work: &Work, history: &[Merge], samples: usize) -> Facts {
        super::facts(work, &History::of(samples, history.to_vec()))
    }
    use decide::Seq;
    use work::Timed;
    use work::timed::{Reading, Test};

    fn merge(work: u64, tests: &[(&str, u64)], jobs: &[(&str, u64)]) -> Merge {
        Merge {
            work: WorkNumber(work),
            time: Some(Time(work)),
            jobs: jobs.iter().map(|(n, m)| (n.to_string(), *m)).collect(),
            workflows: BTreeMap::new(),
            tests: (tests.iter()).map(|(n, m)| (NamedTest::of("unit", n), *m)).collect(),
            machines: BTreeMap::new(),
        }
    }

    /// A merged check whose tests all ran on this machine.
    fn on(machine: &str, work: u64, tests: &[(&str, u64)]) -> Merge {
        let mut check = merge(work, tests, &[]);
        check.machines = (tests.iter())
            .map(|(n, _)| (NamedTest::of("unit", n), MachineName::of(machine)))
            .collect();
        check
    }

    /// The checks of a machine of this many merges, each with the same three tests of 100, 200 and 300 ms.
    fn steady(machine: &str, merges: u64) -> Vec<Merge> {
        (1..=merges)
            .map(|w| on(machine, w, &[("a", 100), ("b", 200), ("c", 300)]))
            .collect()
    }

    // A workflow usually takes the median of its spans in the latest merged checks that have it, as many as the history
    // is judged by, and none where fewer have it. A span runs from the first job created to the last ended, a cut-off
    // job left out. Taking a check out or adding one gives what a history built anew gives. Fails where an older check or
    // a cut-off job counts, or a short history gives a time.
    #[test]
    fn a_workflow_usually_takes_the_median_of_its_spans_in_the_latest_merged_checks() {
        let job = |created: u64, millis: u64, cut_off: bool| Job {
            name: "j".to_string(),
            millis: Some(millis),
            queued_millis: Some(5),
            passed: (!cut_off).then_some(true),
            named_check: false,
            machine: None,
            runner: None,
            created_at: Some(created),
            failed_step: None,
            cut_off,
            stopped_step: None,
        };
        let jobs = [job(100, 10, false), job(120, 40, false), job(10, 900, true)];
        assert_eq!(span(&jobs), Some(65));
        assert_eq!(span(&jobs[2..]), None);
        let check = |work: u64, millis: u64| {
            let mut check = merge(work, &[], &[]);
            check.workflows.insert("gate.yml".to_string(), millis);
            check
        };
        let checks: Vec<Merge> = [9_000, 300, 100, 200]
            .into_iter()
            .zip(1..)
            .map(|(m, w)| check(w, m))
            .collect();
        let mut history = History::of(3, checks.clone());
        let gate = |history: &History| history.workflow_times().get("gate.yml").copied();
        assert_eq!(gate(&history), Some(200));
        assert_eq!(gate(&History::of(5, checks.clone())), None, "fewer than asked for");
        assert_eq!(gate(&History::of(0, checks.clone())), None);
        history.take_out(&checks[3]);
        assert_eq!(gate(&history), gate(&History::of(3, checks[..3].to_vec())));
        history.add(check(5, 50));
        assert_eq!(gate(&history), Some(100));
    }

    #[test]
    fn a_tests_stop_is_the_line_of_the_slowest_test_of_each_of_the_latest_checks_and_none_for_a_short_history() {
        let checks: Vec<Merge> = (1..=5)
            .map(|n| merge(n, &[("a", 1_000), ("b", 3_000), ("c", 2_000 * n), ("d", 5_000)], &[]))
            .collect();
        // The slowest test of each of the five checks: 5, 5, 6, 8, 10 seconds. The largest is set aside, 8 is what is
        // left, and the median is 6.
        assert_eq!(test_time(&checks, 5), Some(10_000.0));
        // The few tests that are slow, among the many that are not, are what is judged: more quick tests change
        // nothing.
        let more: Vec<Merge> = checks
            .iter()
            .map(|check| {
                let mut check = check.clone();
                for n in 0..50 {
                    check.tests.insert(NamedTest::of("unit", &format!("quick{n}")), 20);
                }
                check
            })
            .collect();
        assert_eq!(test_time(&more, 5), Some(10_000.0));
        assert_eq!(test_time(&checks[..2], 5), None, "fewer checks than values asked for");
        assert_eq!(test_time(&checks, 0), None, "no number of values to judge by");
        assert_eq!(test_time(&[merge(1, &[], &[])], 1), None, "no test's time read");
    }

    // The check of a merged work holds the machine each test ran on, that of the slowest run where two workflows ran
    // a test, and none for a test that said none.
    #[test]
    fn a_check_holds_the_machine_each_test_ran_on_at_its_slowest_run() {
        let run = |workflow: &str, tests: &[(&str, u64, Option<&str>)]| Reading {
            asking: "run/1/round/1".to_string(),
            source: Source::Full,
            commit: "c".to_string(),
            workflow: workflow.to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs: Vec::new(),
            tests: (tests.iter())
                .map(|(name, millis, machine)| Test {
                    test: NamedTest::of("unit", name),
                    passed: true,
                    millis: Some(*millis),
                    over_line: false,
                    machine: machine.map(MachineName::of),
                })
                .collect(),
            measured_slice: None,
        };
        let first = run(
            "ci.yml",
            &[("both", 10, Some("m1")), ("one", 5, Some("m1")), ("none", 7, None)],
        );
        let mut second = run("other.yml", &[("both", 30, Some("m2")), ("none", 3, Some("m2"))]);
        let job = |name: &str, cut_off: bool| Job {
            name: name.to_string(),
            millis: Some(1_000),
            queued_millis: None,
            passed: (!cut_off).then_some(true),
            named_check: false,
            machine: None,
            runner: None,
            created_at: None,
            failed_step: None,
            cut_off,
            stopped_step: None,
        };
        second.jobs = vec![job("done", false), job("cut", true)];
        let check = Merge::of_runs(WorkNumber(1), None, [&first, &second].into_iter());
        assert_eq!(
            check.jobs.keys().collect::<Vec<_>>(),
            [&job_name("other.yml", "done")],
            "the time of a cut-off job is no length of it"
        );
        let key = |name: &str| NamedTest::of("unit", name);
        assert_eq!(check.tests[&key("both")], 30, "the slowest run of a test");
        assert_eq!(check.machines[&key("both")].name(), "m2", "the machine of that run");
        assert_eq!(check.machines[&key("one")].name(), "m1");
        assert_eq!(
            check.machines.get(&key("none")),
            None,
            "the slowest run of the test said no machine"
        );
    }

    // Reference: the rule in the module's header: the tests a check shares with each of the machine's last checks, added
    // up, are past the line where they are past the median of those sums by 1.7 times. Of three tests of 100, 200 and
    // 300 ms in each of 20 checks, the median is 600 and the line 1,020: 1,100 and 1,021 are past it and 1,000 is not.
    #[test]
    fn a_check_is_slower_where_its_tests_took_more_than_the_line_of_the_machines_own_history() {
        let suites = suites(&steady("m", 20), 19);
        let check = |c: u64| on("m", 21, &[("a", 100), ("b", 200), ("c", c)]);
        let found = slower(&suites, &check(800));
        assert_eq!(found.slower.len(), 1, "{found:?}");
        let one = &found.slower[0];
        assert_eq!(
            (
                one.machine.as_str(),
                one.sum,
                one.median,
                one.line,
                one.tests,
                one.checks
            ),
            ("m", 1_100, 600, 1_020, 3, 20)
        );
        assert_eq!(
            one.slowest[0],
            Slowest {
                unit: "unit".to_string(),
                name: "c".to_string(),
                millis: 800,
                median: 300
            },
            "the test furthest above its own median is the first"
        );
        assert_eq!(one.slowest.len(), 3, "each of the tests, the most above first");
        assert!(
            slower(&suites, &check(700)).slower.is_empty(),
            "1,000 is under the line"
        );
        assert_eq!(slower(&suites, &check(721)).slower.len(), 1);
    }

    // Of more tests than a verdict lists, it lists LISTED: those furthest above their own median, the most first, and
    // where as far above, in the order of their unit and name. 25 tests of 100 ms in each of 20 checks, five
    // of each excess of 100 to 500 ms in the work's check: the 20 of 200 to 500 are listed and the five of 100 are not.
    #[test]
    fn a_check_of_more_tests_than_are_listed_lists_those_furthest_above_their_own_median_by_name_where_as_far() {
        let names: Vec<String> = (0..25).map(|i| format!("t{i:02}")).collect();
        let on_m = |work: u64, excess: &dyn Fn(usize) -> u64| {
            let tests: Vec<(&str, u64)> = (names.iter().enumerate())
                .map(|(i, name)| (name.as_str(), 100 + excess(i)))
                .collect();
            on("m", work, &tests)
        };
        let history: Vec<Merge> = (1..=20).map(|w| on_m(w, &|_| 0)).collect();
        let found = slower(&suites(&history, 19), &on_m(21, &|i| 100 * (i as u64 % 5 + 1)));
        assert_eq!(found.slower.len(), 1, "{found:?}");
        let one = &found.slower[0];
        assert_eq!((one.tests, one.sum, one.median), (25, 10_000, 2_500));
        let listed: Vec<&str> = one.slowest.iter().map(|s| s.name.as_str()).collect();
        let mut expected: Vec<&str> = Vec::new();
        for rest in [4, 3, 2, 1] {
            expected.extend((0..25).filter(|i| i % 5 == rest).map(|i| names[i].as_str()));
        }
        assert_eq!(expected.len(), LISTED);
        assert_eq!(listed, expected);
        assert_eq!(one.slowest[0].millis - one.slowest[0].median, 500);
    }

    // Only the tests that every one of the machine's checks has count, in the work's check and in each of them: a test
    // the check has that the history does not, as the work's new tests, and one missing from one check of the history,
    // move nothing.
    #[test]
    fn a_test_the_machines_checks_do_not_all_have_is_left_out_of_what_a_check_is_judged_by() {
        let mut history = steady("m", 20);
        // `e` is in all but the first check; `f` is in none.
        for check in history.iter_mut().skip(1) {
            let key = NamedTest::of("unit", "e");
            check.tests.insert(key, 50);
            check.machines.insert(key, MachineName::of("m"));
        }
        let suites = suites(&history, 19);
        let check = on(
            "m",
            21,
            &[("a", 100), ("b", 200), ("c", 300), ("e", 100_000), ("f", 100_000)],
        );
        let found = slower(&suites, &check);
        assert!(found.slower.is_empty(), "{found:?}");
        assert!(found.unjudged.is_empty(), "the machine has checks enough: {found:?}");
        let times = |name: &str| NamedTest::of("unit", name);
        let held = &suites.of[0];
        assert_eq!(held.tests[&times("e")].len(), 19, "a test of 19 of its 20 checks");
        assert_eq!(held.checks, 20);
    }

    // Reference: the rule in the module's header: a machine with fewer merged checks than the judgement needs is not
    // judged, however slow its tests, and is said with how many it has, as is one with none, which a machine or an
    // image changed is; a test that said no machine is counted and not judged; and with no number of values nothing is
    // said.
    #[test]
    fn a_machine_with_too_few_checks_is_not_judged_and_is_said_so_with_the_tests_that_named_none() {
        let slow = |machine: &str| {
            let mut check = on(machine, 30, &[("a", 100_000), ("b", 100_000), ("c", 100_000)]);
            let key = NamedTest::of("unit", "unnamed");
            check.tests.insert(key, 1);
            check
        };
        let few = suites(&steady("m", 18), 19);
        let found = slower(&few, &slow("m"));
        assert!(found.slower.is_empty());
        assert_eq!(
            found.unjudged,
            [Unjudged {
                machine: "m".to_string(),
                checks: 18
            }]
        );
        assert_eq!(found.unnamed, 1, "the test that named no machine");
        let enough = suites(&steady("old", 20), 19);
        let renamed = slower(&enough, &slow("new"));
        assert!(
            renamed.slower.is_empty(),
            "a machine of a new name has no history to judge by"
        );
        assert_eq!(
            renamed.unjudged,
            [Unjudged {
                machine: "new".to_string(),
                checks: 0
            }]
        );
        assert_eq!(slower(&Suites::default(), &slow("m")), Judged::default());
        assert_eq!(suites(&steady("m", 20), 0), Suites::default());
    }

    // Each machine's checks are its own: a check that ran tests on two machines is judged against each machine's history
    // by the tests that ran on it, and counts as a check of each.
    #[test]
    fn a_check_on_two_machines_is_a_check_of_each_and_judged_against_each() {
        let mut history = steady("m1", 20);
        for check in &mut history {
            let key = NamedTest::of("unit", "x");
            check.tests.insert(key, 1_000);
            check.machines.insert(key, MachineName::of("m2"));
        }
        let suites = suites(&history, 19);
        let names: Vec<(&str, usize)> = suites.of.iter().map(|s| (s.machine.as_str(), s.checks)).collect();
        assert_eq!(names, [("m1", 20), ("m2", 20)]);
        let mut check = on("m1", 21, &[("a", 100), ("b", 200), ("c", 300)]);
        let key = NamedTest::of("unit", "x");
        check.tests.insert(key, 5_000);
        check.machines.insert(key, MachineName::of("m2"));
        let found = slower(&suites, &check);
        let slower_on: Vec<&str> = found.slower.iter().map(|s| s.machine.as_str()).collect();
        assert_eq!(slower_on, ["m2"], "only the machine whose tests took past its line");
    }

    // Where a machine's latest merged check stands is told by the same rule as a work's check is judged by, against the
    // checks before it: 1,100 ms of three tests against a median of 600 ms and a line of 1,020 ms; and nothing where the
    // checks before it are fewer than a judgement needs, or none is asked for.
    #[test]
    fn a_machines_latest_check_is_said_against_the_ones_before_it_and_not_where_they_are_too_few() {
        let mut history = steady("m", 20);
        history.push(on("m", 21, &[("a", 100), ("b", 200), ("c", 800)]));
        let found = machines(&history, 19);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].machine.as_str(), found[0].checks), ("m", 21));
        let LatestStanding::Judged(latest) = &found[0].standing else {
            panic!("19 checks before it are enough: {:?}", found[0]);
        };
        assert_eq!(
            (
                latest.work,
                latest.sum,
                latest.median,
                latest.line,
                latest.tests,
                latest.slower
            ),
            (WorkNumber(21), 1_100, 600, 1_020, 3, true)
        );
        let few = machines(&history[..19], 19);
        assert_eq!(
            (few[0].checks, few[0].standing.clone()),
            (19, LatestStanding::TooFew),
            "18 checks before it are too few"
        );
        assert_eq!(
            machines(&history, 0)[0].standing,
            LatestStanding::TooFew,
            "no number of values to judge by"
        );
        // 19 checks before it are enough, and none of the latest's tests is in them: nothing was compared, which is not
        // said as too few.
        let mut renamed = steady("m", 20);
        renamed.push(on("m", 21, &[("renamed", 100)]));
        assert_eq!(machines(&renamed, 19)[0].standing, LatestStanding::Unshared);
        assert_eq!(
            machines(&[merge(1, &[("a", 1)], &[])], 19),
            Vec::new(),
            "no machine is known"
        );
    }

    // The sums of the tests every one of the 74 merged checks since 2026-11-24 has, as research/merge-check-time-by-
    // machine.md reads them from the engine's records and its script replays them. Each is one test on one machine; the
    // first 19 are not judged, and of the 55 that are, none is past the line, and past it where 2, 1.5 and 1.3 times
    // slower in 47, 13 and 4: the note's 85 %, 24 % and 7 %.
    #[test]
    fn the_recorded_sums_are_judged_as_the_note_says_none_wrongly_and_two_times_slower_in_85_percent() {
        let sums: [u64; 74] = [
            601170, 589287, 713822, 763475, 564034, 510386, 1033367, 551989, 495641, 563314, 345810, 305943, 526634,
            357073, 308551, 376687, 305690, 417971, 459142, 432581, 518626, 485729, 439608, 724146, 448859, 394474,
            498683, 671156, 532091, 593550, 509224, 456301, 415314, 508736, 534671, 361826, 508843, 559988, 567046,
            529649, 522816, 540918, 501972, 430925, 586619, 455239, 520307, 381868, 505688, 374149, 645930, 377708,
            411027, 574064, 375389, 491690, 595884, 477317, 474835, 691859, 543358, 483724, 491875, 487011, 633584,
            445561, 509494, 502282, 455937, 484096, 599798, 521409, 480935, 444884,
        ];
        let checks: Vec<Merge> = (sums.iter().enumerate())
            .map(|(i, sum)| on("14900k", i as u64 + 1, &[("t", *sum)]))
            .collect();
        let (mut judged, mut wrong) = (0, 0);
        let mut told = [0; 3];
        for (i, check) in checks.iter().enumerate() {
            let suites = suites(&checks[..i], 19);
            let found = slower(&suites, check);
            if !found.unjudged.is_empty() {
                assert!(i < 19, "check {} has {i} before it and is not judged", i + 1);
                continue;
            }
            judged += 1;
            wrong += usize::from(!found.slower.is_empty());
            for (n, times) in [2.0, 1.5, 1.3].into_iter().enumerate() {
                let mut slow = check.clone();
                for millis in slow.tests.values_mut() {
                    *millis = (*millis as f64 * times) as u64;
                }
                told[n] += usize::from(!slower(&suites, &slow).slower.is_empty());
            }
        }
        assert_eq!((judged, wrong, told), (55, 0, [47, 13, 4]));
    }

    // What a merge added is the tests the check before it did not have, with what they take.
    #[test]
    fn the_series_gives_what_each_merge_added_to_the_check_before_it() {
        let h = vec![
            merge(1, &[("a", 10)], &[("test 1", 1000)]),
            merge(2, &[("a", 10), ("b", 30), ("c", 5)], &[("test 1", 2000)]),
        ];
        let rows = series(&h, 20);
        assert_eq!(
            (rows[0].added, rows[0].added_millis),
            (0, 0),
            "the first has nothing before it"
        );
        assert_eq!((rows[1].added, rows[1].added_millis, rows[1].tests_millis), (2, 35, 45));
        assert_eq!(rows[1].jobs, vec![("test 1".to_string(), 2000)]);
    }

    fn reading(source: Source, tests: &[(&str, u64)]) -> Timed {
        Timed {
            at: Seq(1),
            reading: Reading {
                asking: "call/1".to_string(),
                source,
                commit: "c".to_string(),
                workflow: "w.yml".to_string(),
                again: 0,
                slice: 0,
                measure: String::new(),
                base: None,
                steps: Vec::new(),
                run: None,
                picked: None,
                jobs: vec![Job {
                    name: "test".to_string(),
                    millis: Some(1),
                    queued_millis: None,
                    passed: Some(true),
                    named_check: false,
                    machine: None,
                    runner: None,
                    created_at: None,
                    failed_step: None,
                    cut_off: false,
                    stopped_step: None,
                }],
                tests: (tests.iter())
                    .map(|(n, m)| Test {
                        test: NamedTest::of("unit", n),
                        passed: true,
                        millis: Some(*m),
                        over_line: false,
                        machine: None,
                    })
                    .collect(),
                measured_slice: None,
            },
        }
    }

    /// A run the host read at a place of the work's records: of this asking, on this commit, of this workflow, with the
    /// time of each job and of each test, whether it passed.
    fn ran(
        at: u64,
        asking: &str,
        commit: &str,
        source: Source,
        workflow: &str,
        jobs: &[(&str, u64)],
        tests: &[(&str, bool, u64)],
    ) -> Timed {
        Timed {
            at: Seq(at),
            reading: Reading {
                asking: asking.to_string(),
                source,
                commit: commit.to_string(),
                workflow: workflow.to_string(),
                again: 0,
                slice: 0,
                measure: String::new(),
                base: None,
                steps: Vec::new(),
                run: None,
                picked: None,
                jobs: (jobs.iter())
                    .map(|(name, millis)| Job {
                        name: name.to_string(),
                        millis: Some(*millis),
                        queued_millis: None,
                        passed: Some(true),
                        named_check: false,
                        machine: None,
                        runner: None,
                        created_at: None,
                        failed_step: None,
                        cut_off: false,
                        stopped_step: None,
                    })
                    .collect(),
                tests: (tests.iter())
                    .map(|(name, passed, millis)| Test {
                        test: NamedTest::of("unit", name),
                        passed: *passed,
                        millis: Some(*millis),
                        over_line: false,
                        machine: None,
                    })
                    .collect(),
                measured_slice: None,
            },
        }
    }

    // A measurement's reading has jobs, and may carry anything a reading can: none of what reads the tests, the steps or the
    // check of a work takes it for a fast, full or nightly run. The reading here has tests that would move a median, steps
    // that would move a line and a base, and asks for the same run as the full check. Fails where the median of a test, the
    // facts of the datum, the check of a merged work or a slower step changes by a reading of source `measure`, or where
    // a work with only a measurement has a check or times.
    #[test]
    fn a_measurement_reading_beside_the_fast_and_full_ones_changes_nothing_they_say() {
        let mut without = Work::default();
        without.timed.push(ran(
            1,
            "call/1",
            "a",
            Source::Fast,
            "fast.yml",
            &[],
            &[("t1", true, 10)],
        ));
        without.timed.push(ran(
            2,
            "run/1/round/1",
            "b",
            Source::Full,
            "ci.yml",
            &[("test", 100)],
            &[("t1", true, 12)],
        ));
        let mut measure = ran(
            3,
            "run/1/round/1",
            "b",
            Source::Measure,
            "measure.yml",
            &[("bench", 900)],
            &[("t1", true, 5_000), ("t9", true, 7)],
        );
        measure.reading.measure = "compare".to_string();
        let mut with = without.clone();
        with.timed.push(measure.clone());
        assert_eq!(
            fast_medians(std::iter::once(&with)),
            fast_medians(std::iter::once(&without))
        );
        assert_eq!(Merge::of(WorkNumber(5), &with), Merge::of(WorkNumber(5), &without));
        assert_eq!(facts(&with, &[], 19), facts(&without, &[], 19));
        let mut only = Work::default();
        only.timed.push(measure);
        assert_eq!(Merge::of(WorkNumber(5), &only), None, "a measurement is no check");
        assert_eq!(facts(&only, &[], 19), Facts::NoneRead, "a measurement times no test");
        // The steps: the same runs with a measurement's copy of each, whose steps took far longer.
        let usual = history("carry", 25, 1_000, 3, 4_000);
        let measured: Vec<Reading> = usual
            .iter()
            .map(|reading| Reading {
                source: Source::Measure,
                slice: 0,
                measure: "compare".to_string(),
                steps: (reading.steps.iter())
                    .map(|step| work::timed::Step {
                        millis: step.millis * 100,
                        ..step.clone()
                    })
                    .collect(),
                ..reading.clone()
            })
            .collect();
        let alone = steps_slower(usual.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert!(!alone.is_empty(), "the runs alone have a slower step");
        assert_eq!(
            steps_slower(
                usual.iter().chain(&measured).map(|r| (Some("p"), r)),
                None,
                &Default::default()
            ),
            alone
        );
    }

    // The check of a merged work is every run of the full workflows its latest check asked for, one for each workflow,
    // and not an earlier check that failed nor a run of the fast workflow: a job goes by its name under its workflow, a
    // test that failed is left out, and a test two workflows ran is at its slowest.
    #[test]
    fn a_merged_works_check_is_the_runs_of_every_full_workflow_of_its_latest_check() {
        let key = |name: &str| NamedTest::of("unit", name);
        let mut work = Work::default();
        // The first check failed: it is no part of the merged check.
        work.timed.push(ran(
            1,
            "run/1/round/1",
            "a",
            Source::Full,
            "ci.yml",
            &[("test", 100)],
            &[("t1", true, 10), ("t2", false, 5)],
        ));
        // A fast run of the same asking, which reran what failed.
        work.timed.push(ran(
            2,
            "run/1/round/1",
            "a",
            Source::Fast,
            "fast.yml",
            &[],
            &[("t3", true, 1)],
        ));
        // The check that merged the work ran two workflows, each with a job named `test`.
        work.timed.push(ran(
            3,
            "run/1/round/2",
            "b",
            Source::Full,
            "ci.yml",
            &[("test", 120), ("lint", 30)],
            &[("t1", true, 12), ("t2", true, 7)],
        ));
        work.timed.push(ran(
            4,
            "run/1/round/2",
            "b",
            Source::Full,
            "slow.yml",
            &[("test", 200)],
            &[("t2", true, 9), ("t9", true, 50), ("t8", false, 1)],
        ));
        let check = Merge::of(WorkNumber(5), &work).expect("the work has a full check");
        assert_eq!(
            check.jobs.iter().map(|(n, m)| (n.as_str(), *m)).collect::<Vec<_>>(),
            [("ci.yml:lint", 30), ("ci.yml:test", 120), ("slow.yml:test", 200)],
            "both workflows' jobs, none of the first check's"
        );
        assert_eq!(
            check.tests,
            BTreeMap::from([(key("t1"), 12), (key("t2"), 9), (key("t9"), 50)]),
            "the tests of both workflows that passed, t2 at its slowest"
        );
        assert_eq!(
            Merge::of(WorkNumber(6), &Work::default()),
            None,
            "a work with no run has no check"
        );
        let mut fast = Work::default();
        fast.timed
            .push(ran(1, "call/1", "a", Source::Fast, "fast.yml", &[], &[("t1", true, 1)]));
        assert_eq!(Merge::of(WorkNumber(7), &fast), None, "a fast run is no check");
    }

    // A lot's merged check is its last work's runs on the commit that landed. The last work of a red lot, which then
    // landed in a later lot not as its last, has runs on the red lot's last commit and on a commit the search for the
    // first that fails judged, neither of which landed: it gives no check. The later lot's last work gives the check of
    // its runs on the commit its merge names. A work with no merge kept is read by its latest check, as before. Fails
    // where a red lot's runs or a search's reach the merged checks, or a work merged before merges were kept loses its.
    #[test]
    fn a_lots_merged_check_is_its_last_works_runs_on_the_commit_that_landed_and_a_red_lots_runs_are_none() {
        let merged = |checked: &str| work::Merged {
            at: Seq(90),
            checked: checked.to_string(),
            commit: checked.to_string(),
        };
        let mut red = Work::default();
        red.timed.push(ran(
            1,
            "run/1/round/1",
            "c4",
            Source::Full,
            "ci.yml",
            &[("test", 900)],
            &[("t1", false, 800)],
        ));
        red.timed.push(ran(
            2,
            "run/1/round/1",
            "c2",
            Source::Full,
            "ci.yml",
            &[("test", 100)],
            &[("t1", true, 80)],
        ));
        red.merges.push(merged("d2"));
        assert_eq!(
            Merge::of(WorkNumber(4), &red),
            None,
            "no run of it is on the commit that landed"
        );
        let mut last = Work::default();
        last.timed.push(ran(
            1,
            "run/2/round/1",
            "d3",
            Source::Full,
            "ci.yml",
            &[("test", 120)],
            &[("t1", true, 12)],
        ));
        last.merges.push(merged("d3"));
        let check = Merge::of(WorkNumber(5), &last).expect("the lot's last work has its check");
        assert_eq!(check.jobs, BTreeMap::from([("ci.yml:test".to_string(), 120)]));
        red.merges.clear();
        let before = Merge::of(WorkNumber(4), &red).expect("a work with no merge kept is read by its latest check");
        assert_eq!(before.jobs, BTreeMap::from([("ci.yml:test".to_string(), 100)]));
    }

    // A workflow the latest check ran again on the commit, once its run had a job red that no failed test explained, is in
    // the merged check by the run again alone: the first run's job times and test times are not what the check merged,
    // though the two readings are of one asking, one commit and one workflow, told apart by `again`. A workflow the check
    // did not run again is as it was. Fails where the first run's slower test or its job time reaches the check.
    #[test]
    fn a_merged_works_check_holds_only_the_run_again_of_a_workflow_the_check_ran_again() {
        let key = |name: &str| NamedTest::of("unit", name);
        let mut work = Work::default();
        work.timed.push(ran(
            1,
            "run/1/round/1",
            "a",
            Source::Full,
            "ci.yml",
            &[("test", 900), ("docs", 40)],
            &[("t1", true, 800), ("t2", true, 5)],
        ));
        let mut again = ran(
            2,
            "run/1/round/1",
            "a",
            Source::Full,
            "ci.yml",
            &[("test", 100)],
            &[("t1", true, 10), ("t3", true, 7)],
        );
        again.reading.again = 1;
        work.timed.push(again);
        work.timed.push(ran(
            3,
            "run/1/round/1",
            "a",
            Source::Full,
            "slow.yml",
            &[("proof", 70)],
            &[("t9", true, 50)],
        ));
        let check = Merge::of(WorkNumber(5), &work).expect("the work has a full check");
        assert_eq!(
            check.jobs.iter().map(|(n, m)| (n.as_str(), *m)).collect::<Vec<_>>(),
            [("ci.yml:test", 100), ("slow.yml:proof", 70)],
            "the run again's jobs, and the workflow that was not run again as it was"
        );
        assert_eq!(
            check.tests,
            BTreeMap::from([(key("t1"), 10), (key("t3"), 7), (key("t9"), 50)]),
            "t1 at the run again's time, and no test only the first run had"
        );
    }

    // A workflow the check ran again for how long its tests took (`again` four above the first run), and then again for a
    // job of that run (one more), is in the merged check by the last of the three alone, though the slow first run's
    // tests were read first. Fails where the slow first run, or the run again for time that the job's run again follows,
    // is what the machine's history keeps.
    #[test]
    fn a_merged_works_check_holds_only_the_last_run_of_a_workflow_run_again_for_time_and_for_a_job() {
        let mut work = Work::default();
        for (at, again, millis) in [(1, 0, 900), (2, 4, 600), (3, 5, 100)] {
            let mut run = ran(
                at,
                "run/1/round/1",
                "a",
                Source::Full,
                "ci.yml",
                &[("test", millis)],
                &[("t1", true, millis)],
            );
            run.reading.again = again;
            work.timed.push(run);
        }
        let check = Merge::of(WorkNumber(5), &work).expect("the work has a full check");
        assert_eq!(
            check.jobs.iter().map(|(n, m)| (n.as_str(), *m)).collect::<Vec<_>>(),
            [("ci.yml:test", 100)]
        );
        assert_eq!(check.tests, BTreeMap::from([(NamedTest::of("unit", "t1"), 100)]));
    }

    fn words() -> Texts {
        Texts(
            WORDS
                .iter()
                .map(|w| {
                    (
                        w.to_string(),
                        format!("<{w}:{{name}}:{{millis}}:{{readings}}:{{share}}:{{left}}:{{checks}}:{{commit}}>"),
                    )
                })
                .collect(),
        )
    }

    // A test no merged check has, by unit and name, is new: one added, one renamed and one moved to another unit.
    #[test]
    fn the_tests_the_merged_checks_have_are_every_passed_test_of_every_one_by_unit_and_name() {
        let history = [
            merge(1, &[("a", 5), ("b", 6)], &[]),
            merge(2, &[("b", 7), ("c", 8)], &[]),
        ];
        let named = |name: &str| NamedTest::of("unit", name);
        let moved = NamedTest::of("other", "a");
        let known = known_tests(&history);
        assert_eq!(known, BTreeSet::from([named("a"), named("b"), named("c")]));
        assert!(!known.contains(&named("d")), "a test added is new");
        assert!(!known.contains(&moved), "a test moved to another unit is new");
        assert!(known_tests(&[]).is_empty(), "no merged check, no test known");
    }

    // A host that gives no time says so, and a work whose runs reported no test says that; neither reads as no new test.
    #[test]
    fn a_host_that_gives_no_time_and_a_work_with_no_reading_are_said_apart() {
        let mut work = Work::default();
        assert_eq!(facts(&work, &[], 19), Facts::NoneRead);
        work.timed.push(reading(Source::Command, &[]));
        assert_eq!(facts(&work, &[], 19), Facts::NoTimes);
    }

    // A test no merged check has is new, with the median of the work's readings and their number; one a merged check
    // has is not listed; the history short of the samples tells none new, so every test is listed and none is
    // compared, and the datum says so.
    #[test]
    fn new_tests_are_listed_with_their_median_and_a_short_history_tells_none_new() {
        let history: Vec<Merge> = (1..=3)
            .map(|w| merge(w, &[("old", 100), ("quick", 10), ("quicker", 5), ("slow", 900)], &[]))
            .collect();
        let mut work = Work::default();
        work.timed.push(reading(Source::Fast, &[("fresh", 500), ("old", 100)]));
        work.timed.push(reading(Source::Fast, &[("fresh", 700), ("old", 100)]));
        let Facts::Read { new, compared, .. } = facts(&work, &history, 3) else {
            panic!("the work's runs reported tests");
        };
        assert!(compared);
        assert_eq!(new.len(), 1);
        assert_eq!(
            (new[0].name.as_str(), new[0].millis, new[0].readings),
            ("fresh", 600, 2)
        );
        let short = facts(&work, &history[..2], 3);
        let Facts::Read { new, compared, .. } = &short else {
            panic!("the work's runs reported tests");
        };
        assert_eq!(
            (new.len(), *compared),
            (2, false),
            "every test is listed, none compared"
        );
        let said = render(&short, &words());
        assert!(said.contains("<not_compared:"), "it says no comparison is made: {said}");
        assert!(
            said.contains("<all_title:"),
            "it lists the tests as all those read: {said}"
        );
    }

    // A test a merged check has is judged by the check before the merge, by machine, and by nothing here: a test run
    // alone in a fast run, which takes longer than in a run of the whole suite, is not said slower; nor is one whose
    // full run took long. Fails where the datum lists a test a merged check has by how its readings stand against the
    // history, as it did: the fast readings of 164 and 97 ms of a test whose merged checks took about 45 ms.
    #[test]
    fn a_test_a_merged_check_has_is_listed_nowhere_however_long_its_readings_in_the_work_are() {
        let history: Vec<Merge> = (1..=19)
            .map(|w| merge(w, &[("old", 40 + w % 10), ("other", 10)], &[]))
            .collect();
        let mut work = Work::default();
        work.timed.push(reading(Source::Fast, &[("old", 164), ("fresh", 164)]));
        work.timed.push(reading(Source::Fast, &[("old", 97), ("fresh", 97)]));
        let mut full = reading(Source::Full, &[("old", 400)]);
        full.reading.run = Some(7);
        work.timed.push(full);
        let facts = facts(&work, &history, 19);
        let Facts::Read { new, .. } = &facts else {
            panic!("the work's runs reported tests");
        };
        assert_eq!(
            new.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["fresh"],
            "only the test no merged check has is listed"
        );
        let said = render(&facts, &words());
        assert!(
            !said.contains("old"),
            "the test a merged check has is said nowhere: {said}"
        );
    }

    // A test no merged check has is said with the median of its readings and their number, and with no standing among
    // the project's tests, no share of a merged check's time and no line of what the latest merges added: its readings
    // come from fast runs, which take longer than the merged checks' runs of the whole suite, so none of the merged
    // checks' times can stand beside them. Fails where the datum says how the test stands, as it did, or the merges.
    #[test]
    fn a_new_test_is_said_with_its_median_and_readings_and_no_merged_check_time_beside_them() {
        let history: Vec<Merge> = (1..=3)
            .map(|w| merge(w, &[("old", 100), ("quick", 10), ("quicker", 5), ("slow", 900)], &[]))
            .collect();
        let mut work = Work::default();
        work.timed.push(reading(Source::Fast, &[("fresh", 500), ("old", 100)]));
        work.timed.push(reading(Source::Fast, &[("fresh", 700), ("old", 100)]));
        let said = render(&facts(&work, &history, 3), &words());
        let lines: Vec<&str> = said.lines().filter(|line| line.starts_with("<test:")).collect();
        assert_eq!(lines.len(), 1, "one line for the one new test: {said}");
        assert!(
            lines[0].starts_with("<test:fresh:600:2:"),
            "the line gives the test's name, median and readings: {said}"
        );
        for gone in ["<test_new:", "<test_plain:", "<sum_alone:", "<merges:"] {
            assert!(!said.contains(gone), "no {gone} is said: {said}");
        }
    }

    // Each test is said with the commit it last passed on, those of the commit read latest first, and no time is added
    // across them: a test renamed stands under its old name with the old commit, and a later run in which a test failed
    // is no commit it passed on. The commits are read in an order that is neither that of their ids nor its reverse.
    // Fails where the list is put in the order of times and summed, as it was, or in the order of the commits' ids.
    #[test]
    fn each_test_is_said_with_the_commit_it_last_passed_on_the_latest_commit_first_and_no_sum() {
        let history: Vec<Merge> = (1..=3).map(|w| merge(w, &[("old", 100)], &[])).collect();
        let run = |at, commit, tests| ran(at, &format!("call/{at}"), commit, Source::Fast, "fast.yml", &[], tests);
        let work = Work {
            timed: vec![
                run(1, "bbbbbbbbbbbbbbbb", &[("old_name", true, 800), ("kept", true, 5)]),
                run(2, "cccccccccccccccc", &[("between", true, 40)]),
                run(3, "aaaaaaaaaaaaaaaa", &[("new_name", true, 12), ("kept", true, 7)]),
                run(4, "dddddddddddddddd", &[("kept", false, 3)]),
            ]
            .into(),
            ..Work::default()
        };
        let said = render(&facts(&work, &history, 3), &words());
        let lines: Vec<&str> = said.lines().filter(|line| line.starts_with("<test:")).collect();
        let starts = [
            ("<test:new_name:12:1:", ":aaaaaaaaaa>"),
            ("<test:kept:6:2:", ":aaaaaaaaaa>"),
            ("<test:between:40:1:", ":cccccccccc>"),
            ("<test:old_name:800:1:", ":bbbbbbbbbb>"),
        ];
        assert_eq!(lines.len(), starts.len(), "{said}");
        for (line, (start, end)) in lines.iter().zip(starts) {
            assert!(line.starts_with(start) && line.ends_with(end), "{start}..{end}: {said}");
        }
        assert!(!said.contains("<sum:"), "no time is added across tests: {said}");
    }

    // A list too long leaves out the tests of older commits before any of the latest, however slow they are, and says
    // how many it left out. Fails where the slowest are kept whatever their commit.
    #[test]
    fn a_list_too_long_leaves_out_the_tests_of_older_commits_first() {
        let names: Vec<String> = (0..LISTED).map(|n| format!("new{n:02}")).collect();
        let newer: Vec<(&str, bool, u64)> = names.iter().map(|n| (n.as_str(), true, 1)).collect();
        let work = Work {
            timed: vec![
                ran(1, "call/1", "b", Source::Fast, "fast.yml", &[], &[("gone", true, 900)]),
                ran(2, "call/2", "a", Source::Fast, "fast.yml", &[], &newer),
            ]
            .into(),
            ..Work::default()
        };
        let Facts::Read { new, new_count, .. } = facts(&work, &[], 19) else {
            panic!("the work's runs reported tests");
        };
        assert_eq!(new_count, LISTED + 1);
        assert_eq!(
            new.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            names.iter().map(String::as_str).collect::<Vec<_>>()
        );
    }

    // A new test's median is of its readings in fast runs alone: the check's run of the full workflows, which a work
    // sent back by the check has, takes less than a fast run, and the datum says its readings are those of fast runs.
    // Reference: the median of 164 and 97 is 130.5. Fails where the full run's 400 is a third reading, which makes 164.
    #[test]
    fn a_new_tests_median_is_of_its_fast_readings_alone() {
        let history: Vec<Merge> = (1..=19).map(|w| merge(w, &[("old", 40 + w % 10)], &[])).collect();
        let mut work = Work::default();
        work.timed.push(reading(Source::Fast, &[("fresh", 164)]));
        work.timed.push(reading(Source::Fast, &[("fresh", 97)]));
        let mut full = reading(Source::Full, &[("fresh", 400)]);
        full.reading.run = Some(7);
        work.timed.push(full);
        let Facts::Read { new, .. } = facts(&work, &history, 19) else {
            panic!("the work's runs reported tests");
        };
        assert_eq!(new.len(), 1);
        assert_eq!((new[0].millis, new[0].readings), (131, 2));
    }

    // A work whose records hold a full run's readings and no fast run's has read none: the datum is of fast runs.
    #[test]
    fn a_work_with_only_full_runs_readings_has_no_fast_reading_read() {
        let mut work = Work::default();
        let mut full = reading(Source::Full, &[("fresh", 400)]);
        full.reading.run = Some(7);
        work.timed.push(full);
        assert_eq!(facts(&work, &[], 19), Facts::NoneRead);
    }

    // What a test takes in a fast run is the median of its times in the fast runs alone, the full runs' left out; a
    // name a run reported in two units took their times together there. Reference: the median of 10, 30 and 50 is 30,
    // of 10 and 30 is 20.
    #[test]
    fn a_tests_median_is_of_its_times_in_the_fast_runs_alone_its_units_in_one_run_summed() {
        let mut two_units = reading(Source::Fast, &[("both", 4)]);
        two_units.reading.tests.push(Test {
            test: NamedTest::of("other", "both"),
            passed: true,
            millis: Some(6),
            over_line: false,
            machine: None,
        });
        // A test the run gave no time for has no reading, and adds nothing to a name's time.
        two_units.reading.tests.push(Test {
            test: NamedTest::of("third", "both"),
            passed: true,
            millis: None,
            over_line: false,
            machine: None,
        });
        let work = Work {
            timed: vec![
                reading(Source::Fast, &[("a", 10), ("b", 10)]),
                reading(Source::Fast, &[("a", 50), ("b", 30)]),
                reading(Source::Fast, &[("a", 30)]),
                reading(Source::Full, &[("a", 1_000), ("full_only", 5)]),
                two_units,
            ]
            .into(),
            ..Work::default()
        };
        let medians = fast_medians(std::iter::once(&work));
        assert_eq!(
            medians,
            BTreeMap::from([
                ("a".to_string(), 30.0),
                ("b".to_string(), 20.0),
                ("both".to_string(), 10.0),
            ])
        );
    }

    /// The run this entry is of, read under this asking at this place of the work's records, the run GitHub numbered
    /// `run`: a run read under two rounds of the check is two entries of one number.
    fn read_as(mut timed: Timed, asking: &str, at: u64, run: u64) -> Timed {
        timed.at = Seq(at);
        timed.reading.asking = asking.to_string();
        timed.reading.run = Some(run);
        timed
    }

    // A run that a round of the check tried again read under the next round is one run to the median of a test: the
    // fast run again of round 1, read again by round 2, is one reading of 10 and the run made afresh in round 3 is
    // another of 30, a median of 20. Fails where each entry counts: then three readings, a median of 10.
    #[test]
    fn a_fast_run_read_under_two_rounds_is_one_reading_of_a_tests_median() {
        let work = Work {
            timed: vec![
                read_as(reading(Source::Fast, &[("a", 10)]), "run/1/round/1", 1, 100),
                read_as(reading(Source::Fast, &[("a", 10)]), "run/1/round/2", 2, 100),
                read_as(reading(Source::Fast, &[("a", 30)]), "run/1/round/3", 3, 500),
            ]
            .into(),
            ..Work::default()
        };
        assert_eq!(
            fast_medians(std::iter::once(&work)),
            BTreeMap::from([("a".to_string(), 20.0)])
        );
    }

    // The facts of the datum count a run read under two rounds once: a test of 500 in a run read under two rounds and of
    // 700 in a run made afresh has two readings and a median of 600, not three and 500.
    #[test]
    fn a_run_read_under_two_rounds_is_one_reading_of_a_test_in_the_facts_of_the_datum() {
        let history: Vec<Merge> = (1..=3).map(|w| merge(w, &[("old", 100)], &[])).collect();
        let work = Work {
            timed: vec![
                read_as(reading(Source::Fast, &[("fresh", 500)]), "run/1/round/1", 1, 100),
                read_as(reading(Source::Fast, &[("fresh", 500)]), "run/1/round/2", 2, 100),
                read_as(reading(Source::Fast, &[("fresh", 700)]), "run/1/round/3", 3, 500),
            ]
            .into(),
            ..Work::default()
        };
        let Facts::Read { new, .. } = facts(&work, &history, 3) else {
            panic!("the work's runs reported tests");
        };
        assert_eq!(
            (new[0].name.as_str(), new[0].millis, new[0].readings),
            ("fresh", 600, 2)
        );
    }

    // The runs whose steps are judged hold a run of a work once however many rounds read it, and every reading of main as
    // it is: the same run read under two rounds, and a run made afresh, are two runs of the work, and two readings of
    // main are two. Fails where each entry of the work counts: then three of its runs.
    #[test]
    fn the_steps_of_a_run_read_under_two_rounds_are_judged_once() {
        let stepped_as = |asking: &str, created: u64| {
            let mut timed = read_as(reading(Source::Fast, &[]), asking, 1, created);
            timed.reading.steps = stepped(("c000", 1, None), &[("compiling", "carry", 1_000)]).steps;
            timed.reading.base = stepped(("c000", 1, None), &[]).base;
            timed
        };
        let work = Work {
            timed: vec![
                stepped_as("run/1/round/1", 100),
                stepped_as("run/1/round/2", 100),
                stepped_as("run/1/round/3", 500),
            ]
            .into(),
            ..Work::default()
        };
        let on_main = stepped(("c000", 1, None), &[("compiling", "carry", 1_000)]);
        let mains = [on_main.clone(), on_main];
        let readings: Vec<(Option<&str>, &Reading)> = step_readings(
            std::iter::once((Some("p"), &work)),
            mains.iter().map(|reading| (Some("m"), reading)),
        )
        .collect();
        let of = |project: &str| readings.iter().filter(|(p, _)| *p == Some(project)).count();
        assert_eq!((of("p"), of("m")), (2, 2));
    }

    /// A fast run that stood on the commit `base` (made at `time`, merged by `work`), whose steps took these milliseconds
    /// on the machine `m`.
    fn stepped(base: (&str, u64, Option<u64>), steps: &[(&str, &str, u64)]) -> Reading {
        Reading {
            asking: "call/1".to_string(),
            source: Source::Fast,
            commit: "c".to_string(),
            workflow: "fast.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: Some(work::timed::Base {
                commit: base.0.to_string(),
                time: base.1,
                work: base.2,
            }),
            steps: (steps.iter())
                .map(|(step, unit, millis)| work::timed::Step {
                    command: "rust".to_string(),
                    step: step.to_string(),
                    unit: unit.to_string(),
                    machine: Some("m".to_string()),
                    millis: *millis,
                    job: Some("job".to_string()),
                    job_passed: Some(true),
                    status: None,
                })
                .collect(),
            jobs: Vec::new(),
            tests: Vec::new(),
            run: None,
            picked: None,
            measured_slice: None,
        }
    }

    /// `groups` commits of main, each with two runs of a step of this unit that took `usual` milliseconds, then `slower`
    /// commits whose runs took `after`; the commits are named `c<n>` and made at `n`, the one that begins the slower ones
    /// by work 900.
    fn history(unit: &str, groups: u64, usual: u64, slower: u64, after: u64) -> Vec<Reading> {
        let mut readings = Vec::new();
        for n in 0..groups + slower {
            let took = if n < groups { usual + n % 3 } else { after + n % 3 };
            let work = if n == groups { Some(900) } else { Some(n) };
            for _ in 0..2 {
                readings.push(stepped((&format!("c{n:03}"), n, work), &[("compiling", unit, took)]));
            }
        }
        readings
    }

    // A step whose seconds rise from a commit of main on, and stay risen in the commits after it, is slower from that
    // commit, which is named with the work that made it and the medians on both sides.
    #[test]
    fn a_step_that_rose_from_a_commit_and_stayed_is_slower_from_that_commit() {
        let readings = history("carry", 25, 1_000, 3, 4_000);
        let slower = steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert_eq!(slower.len(), 1, "{slower:?}");
        let one = &slower[0];
        assert_eq!((one.base.as_str(), one.work), ("c025", Some(900)));
        assert_eq!(
            (
                one.machine.as_str(),
                one.command.as_str(),
                one.step.as_str(),
                one.unit.as_str()
            ),
            ("m", "rust", "compiling", "carry")
        );
        assert!((one.before - 1_001.0).abs() < 1.0, "{}", one.before);
        assert!((one.after - 4_001.0).abs() < 2.0, "{}", one.after);
        assert!(one.line < 4_000.0, "{}", one.line);
        let words = ObservedWords {
            slower_title: "Slower: {step} ({command})".to_string(),
            slower_text: "{machine} {unit} {before} {after} {line} {base} by {work}".to_string(),
            slower_text_unowned: "{base} by none".to_string(),
            ..ObservedWords::default()
        };
        let (title, text) = say_slower(&words, one, Some(WorkNumber(900)));
        assert_eq!(title, "Slower: compiling (rust)");
        assert_eq!(
            text,
            format!("m carry 1.001 4.001 {:.3} c025 by W900", one.line / 1000.0)
        );
        // Where no work this engine holds merged the commit, the other words are said, with no work in them.
        let (_, unowned) = say_slower(&words, one, None);
        assert_eq!(unowned, "c025 by none");
    }

    // However long a step has been slower when the runs are looked at, it is slower from the commit it began at: the
    // groups since do not lift the line it is judged by, as they would were it drawn from every group but the latest.
    #[test]
    fn a_step_slower_for_many_groups_is_slower_from_the_commit_it_began_at() {
        let readings = history("carry", 25, 1_000, 12, 4_000);
        let slower = steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert_eq!(slower.len(), 1, "{slower:?}");
        assert_eq!((slower[0].base.as_str(), slower[0].work), ("c025", Some(900)));
        assert!((slower[0].before - 1_001.0).abs() < 1.0, "{}", slower[0].before);
    }

    // A rise too small to act on, under half a second, is not said of the check's steps, whose seconds the check is
    // judged by every time: from half a second it is. A step a nightly workflow measured is said however small its
    // rise. Reference: the principle judged-by-own-history and the decision of the steps' history. Fails where a rise
    // of 0.2 s of the fast runs is said, one of 0.6 s is not, or the nightly one of 0.2 s is not.
    #[test]
    fn a_rise_under_half_a_second_is_said_of_a_nightly_step_and_not_of_a_fast_one() {
        let small = history("carry", 25, 1_000, 3, 1_200);
        assert_eq!(
            steps_slower(small.iter().map(|r| (Some("p"), r)), None, &Default::default()),
            Vec::new()
        );
        let large = history("carry", 25, 1_000, 3, 1_600);
        assert_eq!(
            steps_slower(large.iter().map(|r| (Some("p"), r)), None, &Default::default()).len(),
            1
        );
        let nightly: Vec<Reading> = (small.iter())
            .map(|r| Reading {
                source: Source::Nightly,
                ..r.clone()
            })
            .collect();
        assert_eq!(
            steps_slower(nightly.iter().map(|r| (Some("p"), r)), None, &Default::default()).len(),
            1
        );
    }

    // A step that rose in two steps is slower from the commit of the first: the groups after it are past the line of the
    // groups before it, as the first is.
    #[test]
    fn a_step_that_rose_in_two_steps_is_slower_from_the_commit_of_the_first() {
        let mut readings = history("carry", 25, 1_000, 3, 4_000);
        // The runs on c024 took 1,500 ms, past the line of the groups before it, and the groups after it took 4,000.
        for reading in readings
            .iter_mut()
            .filter(|r| r.base.as_ref().is_some_and(|b| b.commit == "c024"))
        {
            reading.steps[0].millis = 1_500;
        }
        let slower = steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert_eq!(slower.len(), 1, "{slower:?}");
        assert_eq!(slower[0].base, "c024");
    }

    // A judgment asked of one reading says only the steps that reading has, as what a run adds to the history can change
    // nothing else; a reading of another project has none of this project's.
    #[test]
    fn a_judgment_asked_of_one_reading_says_only_the_steps_that_reading_has() {
        let mut readings = history("a", 25, 1_000, 3, 4_000);
        for (reading, other) in readings.iter_mut().zip(history("b", 25, 1_000, 3, 4_000)) {
            reading.steps.extend(other.steps);
        }
        let all = steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert_eq!(all.len(), 2, "{all:?}");
        let mut last = readings.last().expect("a reading").clone();
        last.steps.retain(|step| step.unit == "b");
        let only = steps_slower(
            readings.iter().map(|r| (Some("p"), r)),
            Some((Some("p"), &last)),
            &Default::default(),
        );
        let units: Vec<&str> = only.iter().map(|slower| slower.unit.as_str()).collect();
        assert_eq!(units, ["b"]);
        let other = steps_slower(
            readings.iter().map(|r| (Some("p"), r)),
            Some((Some("q"), &last)),
            &Default::default(),
        );
        assert_eq!(other, Vec::new());
    }

    // The line a series has as its values are added one at a time, duplicates among them, is the line the history module
    // draws from the values so far: the tree's count of values is what that line is made from, never another.
    #[test]
    fn a_series_counted_as_it_grows_has_at_each_step_the_line_of_the_values_so_far() {
        let series: Vec<f64> = (0..200u64).map(|i| ((i * 37 + i / 3) % 23) as f64 * 10.0).collect();
        let mut counted = Counted::new(&series);
        for (n, value) in series.iter().enumerate() {
            counted.add(*value);
            assert_eq!(line_of_sorted(&counted), line(&series[..=n]), "after {} values", n + 1);
        }
    }

    // A step is judged over the latest commits of main alone: what rose and stayed risen further back than they reach is
    // their history, and not said, while a rise within them is, however many commits come before.
    #[test]
    fn a_step_is_judged_over_the_latest_commits_of_main_alone() {
        let old = history("carry", 20, 1_000, STEP_HISTORY as u64 + 80, 4_000);
        assert_eq!(
            steps_slower(old.iter().map(|r| (Some("p"), r)), None, &Default::default()),
            Vec::new()
        );
        let new = history("carry", STEP_HISTORY as u64 + 50, 1_000, 3, 4_000);
        let slower = steps_slower(new.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert_eq!(slower.len(), 1, "{slower:?}");
        assert_eq!(slower[0].base, format!("c{:03}", STEP_HISTORY + 50));
    }

    // One group past the line is one group: a step is slower only where the latest groups, as many as a run of them
    // needs to be, are all past it.
    #[test]
    fn a_step_past_the_line_in_one_group_only_is_not_slower() {
        let readings = history("carry", 25, 1_000, 1, 4_000);
        assert_eq!(
            steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default()),
            Vec::new()
        );
    }

    // The two lower bounds of a judgment hold from both sides, by the numbers the design fixes: 19 groups before the rise,
    // which is the fewest a line is drawn from, and two groups past it. Exactly so many are enough, and one group fewer of
    // either is not, so that neither bound can move a group either way and leave the others as they are.
    #[test]
    fn a_step_is_judged_with_just_nineteen_groups_before_and_two_past_the_line_and_not_with_one_fewer() {
        let enough = history("carry", 19, 1_000, 2, 4_000);
        let slower = steps_slower(enough.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert_eq!(slower.len(), 1, "{slower:?}");
        assert_eq!(slower[0].base, "c019");
        let short_history = history("carry", 18, 1_000, 2, 4_000);
        assert_eq!(
            steps_slower(short_history.iter().map(|r| (Some("p"), r)), None, &Default::default()),
            Vec::new()
        );
        let short_run = history("carry", 19, 1_000, 1, 4_000);
        assert_eq!(
            steps_slower(short_run.iter().map(|r| (Some("p"), r)), None, &Default::default()),
            Vec::new()
        );
    }

    // The same rise on another unit or machine is another step: each step is judged by its own history, and what it names
    // is the unit and the machine.
    #[test]
    fn a_rise_of_one_unit_says_that_unit_and_leaves_the_others_unsaid() {
        let mut readings = history("slow unit", 25, 1_000, 3, 4_000);
        let steady = history("steady unit", 25, 1_000, 3, 1_000);
        let mut other_machine = history("slow unit", 25, 1_000, 3, 1_000);
        for reading in &mut other_machine {
            for step in &mut reading.steps {
                step.machine = Some("other".to_string());
            }
        }
        // Both units' steps are in the same runs, as one request's are.
        for (reading, (steady, other)) in readings.iter_mut().zip(steady.into_iter().zip(other_machine)) {
            reading.steps.extend(steady.steps);
            reading.steps.extend(other.steps);
        }
        let slower = steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default());
        let said: Vec<(&str, &str)> = slower.iter().map(|s| (s.machine.as_str(), s.unit.as_str())).collect();
        assert_eq!(said, [("m", "slow unit")]);
    }

    // A history of fewer groups than a line needs is not judged, and a run that stood on no known commit of main or
    // reported no machine is not in any group.
    #[test]
    fn a_step_with_too_short_a_history_or_a_run_with_no_commit_or_machine_is_not_judged() {
        let few = history("carry", HISTORY_SAMPLES as u64 - 1, 1_000, 3, 4_000);
        assert_eq!(
            steps_slower(few.iter().map(|r| (Some("p"), r)), None, &Default::default()),
            Vec::new()
        );
        let mut readings = history("carry", 25, 1_000, 3, 4_000);
        for reading in &mut readings {
            reading.base = None;
        }
        assert_eq!(
            steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default()),
            Vec::new()
        );
        let mut readings = history("carry", 25, 1_000, 3, 4_000);
        for reading in &mut readings {
            for step in &mut reading.steps {
                step.machine = None;
            }
        }
        assert_eq!(
            steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default()),
            Vec::new()
        );
    }

    // A run that took no such step has no value in its group, never none seconds: a step that only half of the runs of
    // each commit take is judged by the runs that took it.
    #[test]
    fn a_run_without_the_step_has_no_value_and_is_not_taken_for_none_seconds() {
        let mut readings = history("carry", 25, 1_000, 3, 4_000);
        // A run of each commit that did not compile the crate, among the runs that did.
        let others: Vec<Reading> = (readings.iter())
            .map(|r| Reading {
                steps: Vec::new(),
                run: None,
                picked: None,
                ..r.clone()
            })
            .collect();
        readings.extend(others);
        let slower = steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert_eq!(slower.len(), 1, "{slower:?}");
        assert!((slower[0].before - 1_001.0).abs() < 1.0, "{}", slower[0].before);
    }

    // A commit that names no work is named by itself: the step says so and is not given to the work before it.
    #[test]
    fn a_commit_that_names_no_work_is_said_without_one() {
        let mut readings = history("carry", 25, 1_000, 3, 4_000);
        for reading in &mut readings {
            if let Some(base) = reading.base.as_mut() {
                base.work = None;
            }
        }
        let slower = steps_slower(readings.iter().map(|r| (Some("p"), r)), None, &Default::default());
        assert_eq!((slower[0].base.as_str(), slower[0].work), ("c025", None));
    }

    // A test that failed in a fast run took the time of its failure, which is no reading of what it takes: a run on a
    // commit made to fail shows the test red, and the test's time there is not the test's. A test the budget stopped
    // counts with the time it ran, as a request refused for the budget is judged by it; one of another call's, or of
    // another work's, of the same name does not. Reference: the median of 10 and 30 is 20, of 4 alone is 4.
    #[test]
    fn a_test_that_failed_in_a_fast_run_has_no_reading_there_and_one_the_budget_stopped_has() {
        let run = |asking: &str, tests: &[(&str, bool, u64)]| ran(1, asking, "c", Source::Fast, "fast.yml", &[], tests);
        let work = Work {
            timed: vec![
                run("call/1", &[("t", true, 10), ("stopped", false, 4)]),
                run("call/2", &[("t", false, 1), ("stopped", false, 6)]),
                run("call/3", &[("t", true, 30), ("stopped", false, 8)]),
            ]
            .into(),
            short_of_time: vec![work::ShortOfTime {
                at: Seq(2),
                call: decide::HaltId(1),
                budget: 5,
                tests: vec![work::Short {
                    name: "stopped".to_string(),
                    how: work::ShortHow::Stopped,
                    millis: Some(4),
                }],
            }]
            .into(),
            ..Work::default()
        };
        let medians = fast_medians(std::iter::once(&work));
        assert_eq!(
            medians,
            BTreeMap::from([("t".to_string(), 20.0), ("stopped".to_string(), 4.0)]),
            "t failed in the second run; `stopped` counts in the first run, which the budget stopped it in, alone"
        );
    }

    /// The check of the work, merged at this time, of one test on each of two machines, the second on every third check
    /// alone, and a test only this check has.
    fn numbered(work: u64) -> Merge {
        let alone = format!("only-{work}");
        let mut tests = vec![("a", 100 + work), (alone.as_str(), 7)];
        if work % 3 == 0 {
            tests.push(("c", 1_000 + work * work));
        }
        let mut merge = on("m", work, &tests);
        if let Some(machine) = merge.machines.get_mut(&NamedTest::of("unit", "c")) {
            *machine = MachineName::of("n");
        }
        merge.time = Some(Time(work));
        merge
    }

    /// The check of this work as [`numbered`] makes it, but that machine `n` has one in every tenth, so that the checks
    /// its comparison reads go back past those the series reads.
    fn spread(work: u64) -> Merge {
        let alone = format!("only-{work}");
        let mut tests = vec![("a", 100 + work), (alone.as_str(), 7)];
        if work % 10 == 0 {
            tests.push(("c", 1_000 + work * work));
        }
        let mut merge = on("m", work, &tests);
        if let Some(machine) = merge.machines.get_mut(&NamedTest::of("unit", "c")) {
            *machine = MachineName::of("n");
        }
        merge.time = Some(Time(work));
        merge
    }

    /// Where a machine's latest check stands, read plainly from all the machine's checks, the earliest first: the sum of
    /// the tests it shares with each of the `samples + 1` before it, against the median of those checks' sums.
    fn plain_standing(of: &[&Merge], machine: &str, samples: usize) -> LatestStanding {
        let (last, earlier) = of.split_last().expect("a check");
        if earlier.len() < samples {
            return LatestStanding::TooFew;
        }
        let suite = &earlier[earlier.len().saturating_sub(samples + 1)..];
        let common: Vec<(&NamedTest, u64)> = (last.tests.iter())
            .filter(|(key, _)| last.machines.get(*key).is_some_and(|on| on.name() == machine))
            .filter(|(key, _)| (suite.iter()).all(|m| m.machines.get(*key).is_some_and(|on| on.name() == machine)))
            .map(|(key, millis)| (key, *millis))
            .collect();
        if common.is_empty() {
            return LatestStanding::Unshared;
        }
        let mut sums: Vec<u64> = (suite.iter())
            .map(|m| common.iter().map(|(key, _)| m.tests[*key]).sum())
            .collect();
        sums.sort_unstable();
        let median = (sums[(sums.len() - 1) / 2] + sums[sums.len() / 2]) as f64 / 2.0;
        let sum: u64 = common.iter().map(|(_, millis)| millis).sum();
        LatestStanding::Judged(Latest {
            work: last.work,
            sum,
            median: median.round() as u64,
            line: (median * SLOWER_BY).round() as u64,
            tests: common.len(),
            slower: sum as f64 > median * SLOWER_BY,
        })
    }

    // A history brought up one merged check at a time, checks read out of the order of their times among them, says what
    // one made of them all says: the names, each machine's suite, the longest one test may take, the series and where
    // each machine's latest check stands. What it says is also read plainly here from the whole list. Fails where the
    // times of a check a comparison reads were let go of, or a check was put out of its place.
    #[test]
    fn a_history_brought_up_one_check_at_a_time_says_what_all_the_checks_say() {
        let samples = 3;
        let all: Vec<Merge> = (1..=60).map(spread).collect();
        let mut history = History::of(samples, all[..5].to_vec());
        // Each pair is read in the other order, and the last is read early.
        for pair in all[5..].chunks(2) {
            for merge in pair.iter().rev() {
                history.add(merge.clone());
            }
        }
        history.add({
            let mut early = spread(61);
            early.time = Some(Time(2));
            early
        });
        let mut all = all;
        all.insert(2, {
            let mut early = spread(61);
            early.time = Some(Time(2));
            early
        });
        let names: BTreeSet<NamedTest> = all.iter().flat_map(|m| m.tests.keys().copied()).collect();
        assert_eq!(history.names().as_ref(), &names);
        assert_eq!(history.len(), all.len());
        let slowest: Vec<f64> = (all.iter().rev())
            .take(samples)
            .map(|m| *m.tests.values().max().expect("a test") as f64)
            .collect();
        assert_eq!(history.test_time(), line(&slowest));
        let added: Vec<(WorkNumber, u64, usize)> = (all.windows(2).skip(all.len() - 1 - SERIES_ROWS))
            .map(|two| {
                let new = two[1].tests.keys().filter(|k| !two[0].tests.contains_key(*k)).count();
                (two[1].work, two[1].tests.values().sum(), new)
            })
            .collect();
        let series: Vec<(WorkNumber, u64, usize)> = (history.series(SERIES_ROWS).iter())
            .map(|row| (row.work, row.tests_millis, row.added))
            .collect();
        assert_eq!(series, added);
        for suite in history.suites().of.iter() {
            let of: Vec<&Merge> = (all.iter())
                .filter(|m| m.machines.values().any(|on| on.name() == suite.machine))
                .collect();
            let latest = &of[of.len() - (samples + 1)..];
            let mut tests: BTreeMap<NamedTest, Vec<u64>> = BTreeMap::new();
            for merge in latest {
                for (key, on) in &merge.machines {
                    if on.name() == suite.machine {
                        tests.entry(*key).or_default().push(merge.tests[key]);
                    }
                }
            }
            assert_eq!(
                (suite.checks, &suite.tests),
                (latest.len(), &tests),
                "{}",
                suite.machine
            );
        }
        let machines: Vec<MachineTimes> = (["m", "n"].iter())
            .map(|machine| {
                let of: Vec<&Merge> = (all.iter())
                    .filter(|m| m.machines.values().any(|on| on.name() == *machine))
                    .collect();
                MachineTimes {
                    machine: machine.to_string(),
                    checks: of.len(),
                    standing: plain_standing(&of, machine, samples),
                }
            })
            .collect();
        assert_eq!(history.machines(), machines);
        let whole = History::of(samples, all);
        assert_eq!(history.tested(None), whole.tested(None));
        assert_eq!(history.suites(), whole.suites());
    }

    // A history whose check of a work was taken out, or replaced by a later one of the same work, or that is judged by more
    // values, says what one made whole of the checks it then has says, once the checks it names are given again, and
    // names those alone: of 60 checks the latest 21 keep their times, and machine n's latest five, which are every tenth.
    // Taking out the check 50 brings 39 back among the 21 and 10 among the five. With 25 values the latest 27 of machine m
    // are compared, six more than kept. Fails where a check that is compared again is not named, where one that is not
    // is, or where a name only the check taken out had stays.
    #[test]
    fn a_history_with_a_check_taken_out_or_replaced_or_judged_by_more_is_the_one_made_whole() {
        fn is_whole(history: &mut History, all: &[Merge], samples: usize, lacking: &[u64]) {
            let mut named: Vec<u64> = history.lacking().iter().map(|work| work.0).collect();
            named.sort_unstable();
            assert_eq!(named, lacking);
            for merge in all.iter().filter(|merge| named.contains(&merge.work.0)) {
                history.give(merge.clone());
            }
            assert!(history.lacking().is_empty(), "{:?}", history.lacking());
            let whole = History::of(samples, all.to_vec());
            assert_eq!(history.names(), whole.names());
            assert_eq!(history.tested(None), whole.tested(None));
            assert_eq!(history.suites(), whole.suites());
            assert_eq!(history.test_time(), whole.test_time());
            assert_eq!(history.keeping_times(), whole.keeping_times());
        }
        let mut all: Vec<Merge> = (1..=60).map(spread).collect();
        let mut history = History::of(3, all.clone());
        history.take_out(&all.remove(49));
        is_whole(&mut history, &all, 3, &[10, 39]);
        let was = all.remove(44);
        assert_eq!(was.work, WorkNumber(45));
        let later = on("m", 45, &[("a", 9_999), ("another", 5)]);
        history.take_out(&was);
        history.add(later.clone());
        all.insert(44, later);
        is_whole(&mut history, &all, 3, &[]);
        history.judge_by(25);
        is_whole(&mut history, &all, 25, &[33, 34, 35, 36, 37, 38]);
    }

    // The times of the tests are kept only of the checks a comparison can read: the series' latest and each machine's
    // latest samples + 2. Fails where every check keeps them, or one that is read let them go.
    #[test]
    fn the_times_of_the_tests_are_kept_only_for_the_checks_a_comparison_reads() {
        let mut history = History::of(3, (1..=60).map(numbered).collect());
        // The latest SERIES_ROWS + 1 = 21 checks, among which are machine m's latest 5 and machine n's (every third).
        assert_eq!((history.len(), history.keeping_times()), (60, 21));
        history.add(numbered(61));
        assert_eq!((history.len(), history.keeping_times()), (61, 21));
        // A machine whose checks are further back keeps them: the last five of machine n reach past the series' 21.
        let far = History::of(9, (1..=60).map(numbered).collect());
        assert_eq!(
            far.keeping_times(),
            21 + 4,
            "machine n's eleven latest reach back to check 30"
        );
    }
}
