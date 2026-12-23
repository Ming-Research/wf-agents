//! Whether the main branch of a project is red on a test, on a check the project's fast workflow runs by name, or on a
//! full workflow, worked out from the works' records whenever it is read and stored nowhere (principle
//! `state-from-records`).
//!
//! The check before a merge runs the tests and the named checks that failed the full workflows, or the checks the project
//! runs first, again, on the commit and, where they still fail there, on the head of main; and a full workflow that failed
//! only by jobs nothing of its own explains, on the head of main. Its runs are kept as readings of the work (module
//! [`work::timed`]), all under the one asking of the round of the check: the full workflows and the run of the checks run
//! first on the commit checked, the fast workflow on that commit, the fast workflow on the head of main, and a full
//! workflow on the head of main ([`Source::MainFull`]). So a reading is a run on the head of main where its asking is a
//! round of the check (`run/...`), its source is the fast workflow or a full workflow on main, and its commit is not one
//! the full workflows or the checks run first of the same asking ran on. A call of `run_tests` (`call/...`), the check's
//! own runs on the commit checked, and the runs of a step of a lot's search ([`Source::Search`]), on a commit of the
//! lot, are not. A full workflow's run says whether the workflow passed, by its jobs: it failed where one of them failed.
//!
//! A merge is a reading of the head it lands as well, of what the work's full workflows and checks run first found of the
//! commit that was checked ([`work::Merged`]): the merge landed a commit of the same tree, and a merge is made only of a
//! check that passed. Each test and each named check that passed in those runs, and failed in none of them, and each full
//! workflow no run of which there had a job that failed, passed on the head the merge landed, at the time of the merge; a
//! test with the longest time of its readings there. What the work found before it merged is no reading of main, whatever
//! it passed: it ran on the commit checked, and the commit that main has once the work merges is another. The passes of
//! a merge are read only where they matter: for a test, a check or a workflow that is red on main when the merge is made,
//! which they may end, and, where the merge landed the head main has, for each that has been red, so that a reading
//! stands on that head. The others are not read, so that what is read does not grow with every merge made.
//!
//! A test, a check or a full workflow is red on main of a project while it stands red at the latest reading of it on the
//! current head of main, in any work of the project: a reading that failed makes it red, and one that passed ends that.
//! A test is red as well where the check judged it, a test new to the project, to have taken longer than the project's
//! limit for one test in three readings (`over_line` of the reading that completes them, which says that and nothing of
//! whether the results say it passed). That red ends only by a passed reading that took the limit or less; a passed
//! reading that took longer, or that gives no time, ends none, whatever run it comes from and whichever head it is on,
//! and a failure after it makes the test red by failure. Where the project declares no limit a passed reading ends it.
//! What the readings say of a test, a check or a workflow is its spans of red, each from the reading that made it red to
//! the reading that ended it. Main has been red since the start of the run of such spans, of all of
//! them, that overlap or touch, up to the spans still open: one passing while another goes on failing leaves main red, and a
//! new red is one that begins after every span had ended. A reading is on the current head where its commit, the whole
//! id, is in the latest version of the block of main of a work that has not ended: the engine writes that block into
//! each of them each time the head changes ([`crate::Driver::outside`]) with the head in its words, and every version
//! of the words holds it. The comparison is of heads and not of times, so a reading kept after main moved on, of a run
//! on the head it left, is not a reading of the head main has, and a move of main is a move whatever else happened to
//! the work as it moved. Where the latest reading of a test failed on a head that main has left, what the project's
//! main is is not known until a check runs the test on the new head, and it is not said to be red or green; a red that
//! comes back so is the same one, since the same time. The same holds where no work of the project has not ended, and
//! so nothing tells which head main has.
//!
//! The works of a project that wait for main to pass are given beside it, as what the planner may look at first; main
//! is red whether any work waits or not.
//!
//! Main of a project is red as well where a nightly workflow of its declaration failed on it ([`crate::nightly`]): that
//! no test of the checks failed on its head says nothing of what the nightly run found. The two are one red, since the
//! earlier of their times, with what each found beside; a nightly red holds no work back.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decide::{BlockId, Decision, Seq, Waited, decide};
use store::WorkNumber;
use work::timed::{Reading, Source};
use work::{Time, Work};

use crate::nightly::Failure;
use crate::{Driver, MAIN, Standing, UnreadableMain};

/// A test that is red on the head of main: the unit it is in, its name, and the head of main it was red on, as the latest
/// reading of it has it; and, where that reading passed and is red only as the check judged it to have taken longer than
/// the project's limit for one test, what it took.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RedTest {
    pub unit: String,
    pub name: String,
    pub head: String,
    pub over_limit: Option<OverLimit>,
}

/// What a test red on main only for its time took on the head, in milliseconds, and the limit the project's declaration
/// writes for one test (`test_too_long` of `[ci]`), as the engine last read it: none where it read none.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OverLimit {
    pub millis: u64,
    pub limit: Option<u64>,
}

/// A check the project's fast workflow runs by name that fails on the head of main: its name, and the head of main it
/// failed on, as the latest reading of it has it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RedCheck {
    pub name: String,
    pub head: String,
}

/// A full workflow that fails on the head of main: its name, and the head of main it failed on, as the latest reading of
/// it has it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RedWorkflow {
    pub name: String,
    pub head: String,
}

/// What the readings on a head of main say of each test, each named check and each full workflow that ran there:
/// whether it passed, by the latest reading of it on that head, in any work of the project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    /// The head of main the readings ran on, whole.
    pub head: String,
    /// Each test by its name, whether its latest reading on the head passed and was not judged over the limit: a name
    /// that is in two units passed where it passed in both.
    pub tests: BTreeMap<String, bool>,
    /// Each named check by its name, whether it passed.
    pub checks: BTreeMap<String, bool>,
    /// Each full workflow by its name, whether it passed: no job of its run failed.
    pub workflows: BTreeMap<String, bool>,
    /// Each test that is red for its time at the latest reading of it on the head, by its unit and its name: judged
    /// over the project's limit for one test in three readings, and no reading since, there or on an earlier head, took
    /// the limit or less. A test already slow on main's head, however it reached main, which the check before a merge
    /// does not hold a work for.
    pub over_limit: BTreeSet<(String, String)>,
}

/// The main branch of a project is red.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Red {
    pub project: String,
    /// Since when main has been red without every failing test having passed between: the start of the run of spans in
    /// which a test failed, overlapping or touching, that the spans still open end, so that a test recovering while
    /// another goes on failing is no new red.
    pub since: Time,
    /// The tests that are red now, in the order of their units and names.
    pub tests: Vec<RedTest>,
    /// The named checks that are red now, in the order of their names.
    pub checks: Vec<RedCheck>,
    /// The full workflows that are red now, in the order of their names.
    pub workflows: Vec<RedWorkflow>,
    /// The identity of the current failure of each subject, from the first red reading in its streak.
    pub occurrences: BTreeMap<Failing, String>,
    /// GitHub's number of the run of the latest reading that found each subject failing, where that reading is of one.
    pub runs: BTreeMap<Failing, u64>,
    /// The works of the project that have not ended and wait for main to pass, in the order of their numbers.
    pub waiting: Vec<WorkNumber>,
    /// The nightly workflows of the project whose latest run that judged anything failed on main, in the order of their
    /// names. No work waits for them.
    pub nightly: Vec<Failure>,
}

/// A test, by its unit and its name, a check the project's fast workflow runs by name, by its name, or a full workflow,
/// by its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Failing {
    Test { unit: String, name: String },
    Check { name: String },
    Workflow { name: String },
}

/// Where a test, a check or a full workflow that is red on main came to fail, as its readings on main say: the head of
/// the latest reading of it that passed before the failures that make it red, none where no reading of it passed before
/// them, and the head of the first of those failures. The merges main took between the two brought the failure in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Came {
    pub failing: Failing,
    pub passed: Option<String>,
    pub failed: String,
}

/// A work of a project, as far as whether main is red is read from it.
pub struct Member<'a> {
    pub number: WorkNumber,
    pub work: &'a Work,
    /// The block of main of the flow the work is on, where it has one.
    pub main: Option<&'a BlockId>,
    /// Whether the work has ended, so that the engine writes it nothing more.
    pub ended: bool,
}

/// What one reading of a test, a check or a full workflow on the head of main said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// It failed.
    Failed,
    /// A test that passed and that the check before a merge judged, with this reading, to have taken longer than the
    /// project's limit for one test in three readings: what it took, in milliseconds.
    Marked(u64),
    /// It passed and was not so judged; for a test, what it took where the results give a time.
    Passed(Option<u64>),
}

impl Outcome {
    /// What a reading of a check or a full workflow says that passed or did not.
    fn of_check(passed: bool) -> Outcome {
        match passed {
            true => Outcome::Passed(None),
            false => Outcome::Failed,
        }
    }
}

/// Whether a test, a check or a full workflow is red after some of its readings, in the order they were kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stand {
    #[default]
    Not,
    /// A reading failed, and none has passed since.
    Failed,
    /// The check judged it over the limit, with what the reading that judged it took, and no reading has taken the limit
    /// or less since, nor failed.
    Time(u64),
}

impl Stand {
    fn is_red(self) -> bool {
        self != Stand::Not
    }

    /// Where it stands after another reading, given the project's limit for one test, none where it declares none. A
    /// failure makes it red by failure and a judgment by three readings makes it red for its time. A passed reading ends
    /// a red by failure, and a red for time only where it took the limit or less: one that took longer, or whose results
    /// give no time, says nothing of whether the test is still slow. Where the project declares no limit, nothing is
    /// judged slow, and a passed reading ends both.
    fn after(self, reading: Outcome, limit: Option<u64>) -> Stand {
        match (reading, self) {
            (Outcome::Failed, _) => Stand::Failed,
            (Outcome::Marked(millis), _) => Stand::Time(millis),
            (Outcome::Passed(time), Stand::Time(millis))
                if limit.is_some_and(|limit| time.is_none_or(|time| time > limit)) =>
            {
                Stand::Time(millis)
            }
            (Outcome::Passed(_), _) => Stand::Not,
        }
    }
}

/// What one reading of a test, a check or a full workflow on the head of main said, when it was kept and where.
struct Seen {
    time: Time,
    /// The place of the entry that kept it, which orders the readings kept in one moment.
    place: Seq,
    work: WorkNumber,
    outcome: Outcome,
    /// Whether the commit is the head of main that the works have been told last.
    current: bool,
    head: String,
    /// GitHub's number of the run, where the reading is of one.
    run: Option<u64>,
}

/// A test a reading says, by its unit and its name, and what the reading said of it.
type TestSaid<'a> = (&'a str, &'a str, Outcome);

/// A named check or a full workflow a reading says, by its name, and whether it passed.
type CheckSaid<'a> = (&'a str, bool);

/// What a reading of a run on a head of main said, as red is read from it: when and at what place it was kept, the
/// commit it ran on, each test it ran with whether it passed, each named check with whether it passed, and each full
/// workflow with whether it passed.
struct Said<'a> {
    time: Time,
    /// The place of the entry that kept it.
    place: Seq,
    commit: &'a str,
    /// GitHub's number of the run, where the reading is of one.
    run: Option<u64>,
    tests: Vec<TestSaid<'a>>,
    checks: Vec<CheckSaid<'a>>,
    workflows: Vec<CheckSaid<'a>>,
}

/// Whether a full workflow's run passed, as its jobs came to: none of them failed and one passed. None where no job came
/// to either, as a run cancelled, which says nothing.
fn workflow_passed(reading: &Reading) -> Option<bool> {
    let failed = (reading.jobs.iter()).any(|job| job.passed == Some(false));
    let passed = (reading.jobs.iter()).any(|job| job.passed == Some(true));
    (failed || passed).then_some(!failed)
}

/// The tests and the named checks a reading says, each as it came to.
fn says_of(reading: &Reading) -> (Vec<TestSaid<'_>>, Vec<CheckSaid<'_>>) {
    let tests = (reading.tests.iter())
        .map(|t| {
            let outcome = match (t.passed, t.over_line) {
                (false, _) => Outcome::Failed,
                // default: the check marks a reading only where the results gave the test a time over the limit, so a
                // mark with no time is not met.
                (true, true) => Outcome::Marked(t.millis.unwrap_or_default()),
                (true, false) => Outcome::Passed(t.millis),
            };
            (t.test.unit, t.test.name, outcome)
        })
        .collect();
    let checks = (reading.jobs.iter())
        .filter(|job| job.named_check)
        .filter_map(|job| job.passed.map(|passed| (job.name.as_str(), passed)))
        .collect();
    (tests, checks)
}

/// Each reading of the work of a run on the head of main that `head` says yes to the commit of: the runs of the check on
/// the head of main, of the fast workflow and of the full workflows it ran there ([`Source::MainFull`]). A run a step of
/// a lot's search asked for ([`Source::Search`]) is on a commit of the lot, and is none.
fn runs_on_main<'a>(work: &'a Work, head: &dyn Fn(&str) -> bool) -> Vec<Said<'a>> {
    let mut asked: BTreeMap<&str, Vec<&work::timed::Timed>> = BTreeMap::new();
    for timed in &work.timed {
        if timed.reading.asking.starts_with("run/") {
            asked.entry(timed.reading.asking.as_str()).or_default().push(timed);
        }
    }
    let mut found = Vec::new();
    for readings in asked.values() {
        // The commits the round checked: those its full workflows ran on, and that the run of the checks the project
        // runs first ran on beside them, which a round tried again reads though it asks for no full workflow.
        let checked: BTreeSet<&str> = (readings.iter())
            .filter(|t| matches!(t.reading.source, Source::Full | Source::First))
            .map(|t| t.reading.commit.as_str())
            .collect();
        if checked.is_empty() {
            continue;
        }
        for timed in readings {
            let reading = &timed.reading;
            if checked.contains(reading.commit.as_str()) || !head(&reading.commit) {
                continue;
            }
            // default: the store refuses a work with an entry no moment covers, so the time of a reading's place is
            // always known.
            let time = work.time_of(timed.at).unwrap_or_default();
            match reading.source {
                Source::Fast => {
                    let (tests, checks) = says_of(reading);
                    found.push(Said {
                        time,
                        place: timed.at,
                        commit: reading.commit.as_str(),
                        run: reading.run,
                        tests,
                        checks,
                        workflows: Vec::new(),
                    });
                }
                Source::MainFull => {
                    if let Some(passed) = workflow_passed(reading) {
                        found.push(Said {
                            time,
                            place: timed.at,
                            commit: reading.commit.as_str(),
                            run: reading.run,
                            tests: Vec::new(),
                            checks: Vec::new(),
                            workflows: vec![(reading.workflow.as_str(), passed)],
                        });
                    }
                }
                _ => {}
            }
        }
    }
    found
}

/// What the merge of a work gives the head it landed, as the check's own runs found the commit that was checked (its full
/// workflows, and the run of the checks the project runs first beside them): the tests that `test` says yes to and the
/// named checks that `check` says yes to that passed in them and failed in none of them, and the full workflows that
/// `workflow` says yes to none of whose runs there had a job that failed. None where it gives none.
fn merge_said<'a>(
    work: &'a Work,
    merged: &'a work::Merged,
    test: &dyn Fn(&str, &str) -> bool,
    check: &dyn Fn(&str) -> bool,
    workflow: &dyn Fn(&str) -> bool,
) -> Option<Said<'a>> {
    let full: Vec<&Reading> = (work.timed.iter())
        .map(|t| &t.reading)
        .filter(|r| matches!(r.source, Source::Full | Source::First) && r.commit == merged.checked)
        .collect();
    // What failed in any of the runs is no pass of the head the merge landed, whatever another run of it found.
    let failed_tests: BTreeSet<(&str, &str)> = (full.iter())
        .flat_map(|r| r.tests.iter())
        .filter(|t| !t.passed)
        .map(|t| (t.test.unit, t.test.name))
        .collect();
    let failed_checks: BTreeSet<&str> = (full.iter())
        .flat_map(|r| r.jobs.iter())
        .filter(|job| job.named_check && job.passed == Some(false))
        .map(|job| job.name.as_str())
        .collect();
    // Each test with the longest time of its readings there, as the check takes the longest of a test's readings.
    let mut slowest: BTreeMap<(&str, &str), Option<u64>> = BTreeMap::new();
    let passed = (full.iter())
        .flat_map(|r| r.tests.iter())
        .filter(|t| t.passed && test(t.test.unit, t.test.name) && !failed_tests.contains(&(t.test.unit, t.test.name)));
    for t in passed {
        let at = slowest.entry((t.test.unit, t.test.name)).or_insert(None);
        *at = (*at).max(t.millis);
    }
    let tests: Vec<TestSaid<'_>> = (slowest.into_iter())
        .map(|((unit, name), millis)| (unit, name, Outcome::Passed(millis)))
        .collect();
    let checks: Vec<CheckSaid<'_>> = (full.iter())
        .flat_map(|r| r.jobs.iter())
        .filter(|job| job.named_check && job.passed == Some(true))
        .filter(|job| check(&job.name) && !failed_checks.contains(job.name.as_str()))
        .map(|job| (job.name.as_str(), true))
        .collect();
    let mut workflows: BTreeMap<&str, bool> = BTreeMap::new();
    for reading in full
        .iter()
        .filter(|r| r.source == Source::Full && workflow(&r.workflow))
    {
        if let Some(passed) = workflow_passed(reading) {
            let all = workflows.entry(reading.workflow.as_str()).or_insert(true);
            *all = *all && passed;
        }
    }
    let workflows: Vec<CheckSaid<'_>> = (workflows.into_iter()).filter(|(_, passed)| *passed).collect();
    if tests.is_empty() && checks.is_empty() && workflows.is_empty() {
        return None;
    }
    Some(Said {
        // default: the store refuses a work with an entry no moment covers, so the time of an entry's place is always
        // known.
        time: work.time_of(merged.at).unwrap_or_default(),
        place: merged.at,
        commit: merged.commit.as_str(),
        run: None,
        tests,
        checks,
        workflows,
    })
}

/// Where the readings of a test, a check or a full workflow on main stand as the merges are read in order: the readings
/// in order, how many have been taken in, and whether it is red at that point.
#[derive(Default)]
struct Track {
    readings: Vec<(Kept, Outcome)>,
    read: usize,
    stand: Stand,
    /// Whether any reading of it is on the head main has.
    on_head: bool,
}

/// A test, by its unit and its name, a named check, or a full workflow.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Name<'a> {
    Test(&'a str, &'a str),
    Check(&'a str),
    Workflow(&'a str),
}

/// When and where a reading was kept: its time, the work and its place.
type Kept = (Time, WorkNumber, Seq);

impl Track {
    /// Takes in the readings kept before this moment.
    fn until(&mut self, key: Kept, limit: Option<u64>) {
        while let Some((at, outcome)) = self.readings.get(self.read) {
            if *at >= key {
                break;
            }
            self.stand = self.stand.after(*outcome, limit);
            self.read += 1;
        }
    }
}

/// The merges of the project that give a head a pass that matters, each with the passes that do: a pass matters where
/// the test, the check or the workflow is red when the merge is made, which it may end, or where the merge landed the
/// head main has, which every reading of main stands on. The merges are read in the order of their time, each only from
/// its first red on main to the first merge that ends it, so that what is read does not grow with every merge made after
/// a red was fixed, and the merges made while nothing is red are not read at all. A test red for its time stays red
/// through the merges that read it over the limit. One that no reading on the head main has says anything of, and that
/// no merge landing that head passes, has no span to give: it is not red, and the head has no reading of it. So no merge
/// is read for it. `limit` is the project's limit for one test, none where it declares none.
fn carried<'a>(
    members: &[Member<'a>],
    readings: &[(WorkNumber, Vec<Said<'a>>)],
    current: &dyn Fn(&str) -> bool,
    limit: Option<u64>,
) -> Vec<(WorkNumber, Said<'a>)> {
    let mut tracks: BTreeMap<Name<'a>, Track> = BTreeMap::new();
    for (work, saids) in readings {
        for said in saids {
            let key = (said.time, *work, said.place);
            let on_head = current(said.commit);
            let tests = (said.tests.iter()).map(|&(unit, name, outcome)| (Name::Test(unit, name), outcome));
            let checks = (said.checks.iter()).map(|&(name, passed)| (Name::Check(name), Outcome::of_check(passed)));
            let workflows =
                (said.workflows.iter()).map(|&(name, passed)| (Name::Workflow(name), Outcome::of_check(passed)));
            for (name, outcome) in tests.chain(checks).chain(workflows) {
                let track = tracks.entry(name).or_default();
                track.readings.push((key, outcome));
                track.on_head |= on_head;
            }
        }
    }
    // A name no run on main made red has no red for a pass to end.
    tracks.retain(|_, track| {
        (track.readings.iter()).any(|(_, outcome)| matches!(outcome, Outcome::Failed | Outcome::Marked(_)))
    });
    if tracks.is_empty() {
        return Vec::new();
    }
    let mut merges: Vec<(Kept, &Member<'a>, &'a work::Merged)> = Vec::new();
    for member in members {
        for merged in &member.work.merges {
            // default: the store refuses a work with an entry no moment covers, so the time of an entry's place is
            // always known.
            let time = member.work.time_of(merged.at).unwrap_or_default();
            merges.push(((time, member.number, merged.at), member, merged));
        }
    }
    merges.sort_by_key(|(key, ..)| *key);
    // What no reading on the head main has says anything of is anchored to it only by a merge that landed it.
    let loose: BTreeSet<Name<'a>> = (tracks.iter())
        .filter(|(_, track)| !track.on_head)
        .map(|(name, _)| *name)
        .collect();
    if !loose.is_empty() {
        let mut anchored: BTreeSet<Name<'a>> = BTreeSet::new();
        for &(_, member, merged) in merges.iter().filter(|&&(_, _, merged)| current(&merged.commit)) {
            let said = merge_said(
                member.work,
                merged,
                &|unit, name| loose.contains(&Name::Test(unit, name)),
                &|name| loose.contains(&Name::Check(name)),
                &|name| loose.contains(&Name::Workflow(name)),
            );
            if let Some(said) = said {
                anchored.extend(said.tests.iter().map(|&(unit, name, _)| Name::Test(unit, name)));
                anchored.extend(said.checks.iter().map(|&(name, _)| Name::Check(name)));
                anchored.extend(said.workflows.iter().map(|&(name, _)| Name::Workflow(name)));
            }
        }
        tracks.retain(|name, track| track.on_head || anchored.contains(name));
        if tracks.is_empty() {
            return Vec::new();
        }
    }
    for track in tracks.values_mut() {
        track.readings.sort_by_key(|(key, _)| *key);
    }
    let mut found = Vec::new();
    for (key, member, merged) in merges {
        for track in tracks.values_mut() {
            track.until(key, limit);
        }
        // What is read of the merge: what is red, or all that has been red where it landed the head main has.
        let lands = current(&merged.commit);
        let wanted: BTreeSet<Name<'a>> = (tracks.iter())
            .filter(|(_, track)| lands || track.stand.is_red())
            .map(|(name, _)| *name)
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let said = merge_said(
            member.work,
            merged,
            &|unit, name| wanted.contains(&Name::Test(unit, name)),
            &|name| wanted.contains(&Name::Check(name)),
            &|name| wanted.contains(&Name::Workflow(name)),
        );
        let Some(said) = said else { continue };
        for &(unit, name, outcome) in &said.tests {
            if let Some(track) = tracks.get_mut(&Name::Test(unit, name)) {
                track.stand = track.stand.after(outcome, limit);
            }
        }
        for &(name, passed) in &said.checks {
            if let Some(track) = tracks.get_mut(&Name::Check(name)) {
                track.stand = track.stand.after(Outcome::of_check(passed), limit);
            }
        }
        for &(name, passed) in &said.workflows {
            if let Some(track) = tracks.get_mut(&Name::Workflow(name)) {
                track.stand = track.stand.after(Outcome::of_check(passed), limit);
            }
        }
        found.push((member.number, said));
    }
    found
}

/// The latest version of the block of main of a work, which is where the head of main it was last told stands.
fn latest_main(member: &Member<'_>) -> Option<Arc<str>> {
    let block = member.main?;
    let (_, text) = (member.work.contents)
        .range((block.clone(), Seq(0))..=(block.clone(), Seq(u64::MAX)))
        .next_back()?;
    // default: words that cannot be read name no head here; that they cannot be read is said by
    // [`Driver::unreadable_main`].
    text.read().ok()
}

/// When the red that goes on now began, from the spans of time in which a test failed, each from its first failure to
/// the pass that ended it, or open where it has not: the start of the run of spans that overlap or touch and that the
/// open ones end. A test that recovers while another goes on failing so leaves the start where it was, and main having
/// been green between two spans, because every span before it had ended, makes the later one a start of its own.
fn began(mut spans: Vec<(Time, Option<Time>)>) -> Time {
    spans.sort_by_key(|(from, _)| *from);
    let mut chain: Option<(Time, Option<Time>)> = None;
    for (from, until) in spans {
        chain = Some(match chain {
            Some((start, end)) if end.is_none_or(|end| from <= end) => {
                let ends = match (end, until) {
                    (Some(end), Some(until)) => Some(end.max(until)),
                    _ => None,
                };
                (start, ends)
            }
            _ => (from, until),
        });
    }
    // default: an empty chain gives Time default, but its only caller returns before when no test is red, so spans are
    // never empty; the `_` arms are open spans and a new start.
    chain.map(|(start, _)| start).unwrap_or_default()
}

/// What the readings of one test or one check say: the spans of time it was red in, each pushed to `spans` as it came to
/// be, from the reading that made it red to the reading that ended it ([`Stand::after`]), and the head it is red on
/// where it stands red at the latest reading on the head main has, with what the reading that judged it took where it is
/// red only for its time. None where no reading is on that head, which says nothing of whether it is red, or where it
/// does not stand red there.
fn judged(mut list: Vec<Seen>, limit: Option<u64>, spans: &mut Vec<(Time, Option<Time>)>) -> Option<Judged> {
    list.sort_by_key(|s| (s.time, s.work, s.place));
    // Of the readings on the head main has, the latest decides: one that left it not red there is not red. Where none is
    // on it, it last was red on a head main has left, which is not known to be red, or last was not.
    let at = list.iter().rposition(|s| s.current)?;
    // The spans it was red in up to that reading: each ended by the reading that left it not red, the last open where it
    // stands red, which is the one that makes it red.
    let mut stand = Stand::Not;
    let mut red: Option<Kept> = None;
    for reading in &list[..=at] {
        stand = stand.after(reading.outcome, limit);
        match (stand.is_red(), red) {
            (true, None) => red = Some((reading.time, reading.work, reading.place)),
            (false, Some((from, _, _))) => {
                spans.push((from, Some(reading.time)));
                red = None;
            }
            _ => {}
        }
    }
    let first = red?;
    spans.push((first.0, None));
    let over_limit = match stand {
        Stand::Time(millis) => Some(millis),
        Stand::Failed | Stand::Not => None,
    };
    let run = (list[..=at].iter().rev())
        .find(|reading| matches!(reading.outcome, Outcome::Failed | Outcome::Marked(_)))
        .and_then(|reading| reading.run);
    Some(Judged {
        head: list[at].head.clone(),
        over_limit,
        first,
        run,
    })
}

/// What the readings of one test, check or workflow that stands red on the head main has say of it.
struct Judged {
    head: String,
    /// What the reading that judged it took, where it is red only for its time.
    over_limit: Option<u64>,
    /// The reading that first made it red in the spans still open.
    first: Kept,
    /// GitHub's number of the run of the latest reading that found it failing or slow, where it was one.
    run: Option<u64>,
}

/// The project, typed subject and first failed reading identify the occurrence across changes of main's head.
fn identity(project: &str, failing: &Failing, (_, work, place): Kept) -> String {
    let subject = match failing {
        Failing::Test { unit, name } => format!("test {unit:?} {name:?}"),
        Failing::Check { name } => format!("check {name:?}"),
        Failing::Workflow { name } => format!("workflow {name:?}"),
    };
    work::digest(&format!("{project:?} {subject} {} {}", work.0, place.0))
}

/// The heads of main the works that have not ended were last told, in the words of their blocks of main.
fn told_heads(members: &[Member<'_>]) -> BTreeSet<Arc<str>> {
    (members.iter())
        .filter(|m| !m.ended && m.main.is_some())
        .filter_map(latest_main)
        .collect()
}

/// The commit a version of the block of main names: the first run of 40 or 64 hexadecimal digits in its words, which
/// the engine fills with the whole name of the head it read; none where the words hold none.
fn commit_in(words: &str) -> Option<&str> {
    (words.split(|c: char| !c.is_ascii_hexdigit())).find(|run| run.len() == 40 || run.len() == 64)
}

/// What the readings on main of a project say, each with what each reading of it said: each test, by its unit and its
/// name; each named check, by its name; and each full workflow, by its name.
struct SeenOnMain<'a> {
    tests: BTreeMap<(&'a str, &'a str), Vec<Seen>>,
    checks: BTreeMap<&'a str, Vec<Seen>>,
    workflows: BTreeMap<&'a str, Vec<Seen>>,
}

/// Each test, each named check and each full workflow the readings on main of a project say anything of, with what each
/// reading of it said, in no order: the runs of the checks on the heads of main, and the passes of the merges that matter
/// ([`carried`]). `current` says whether a commit is a head of main the works not ended were told last.
fn seen_on_main<'a>(members: &[Member<'a>], current: &dyn Fn(&str) -> bool, limit: Option<u64>) -> SeenOnMain<'a> {
    let mut seen_tests: BTreeMap<(&'a str, &'a str), Vec<Seen>> = BTreeMap::new();
    let mut seen_checks: BTreeMap<&'a str, Vec<Seen>> = BTreeMap::new();
    let mut seen_workflows: BTreeMap<&'a str, Vec<Seen>> = BTreeMap::new();
    let mut readings: Vec<(WorkNumber, Vec<Said<'a>>)> = members
        .iter()
        .map(|m| (m.number, runs_on_main(m.work, &|_| true)))
        .collect();
    let given = carried(members, &readings, current, limit);
    readings.extend(given.into_iter().map(|(work, said)| (work, vec![said])));
    for (work, readings) in &readings {
        for said in readings {
            let on_head = current(said.commit);
            let seen = |outcome: Outcome| Seen {
                time: said.time,
                place: said.place,
                work: *work,
                outcome,
                current: on_head,
                head: said.commit.to_string(),
                run: said.run,
            };
            for (unit, name, outcome) in &said.tests {
                seen_tests.entry((*unit, *name)).or_default().push(seen(*outcome));
            }
            for (name, passed) in &said.checks {
                seen_checks
                    .entry(*name)
                    .or_default()
                    .push(seen(Outcome::of_check(*passed)));
            }
            for (name, passed) in &said.workflows {
                seen_workflows
                    .entry(*name)
                    .or_default()
                    .push(seen(Outcome::of_check(*passed)));
            }
        }
    }
    SeenOnMain {
        tests: seen_tests,
        checks: seen_checks,
        workflows: seen_workflows,
    }
}

/// Where main is red in the project, if it is: of its works, with how each waits given by `waiting`, and the project's
/// limit for one test in `limit`, none where it declares none. Where no work of it has not ended, nothing tells what the
/// head of main is: nothing is red then, and one that last failed is not known to be red or green.
pub fn of_project(
    project: &str,
    members: &[Member<'_>],
    limit: Option<u64>,
    waiting: impl Fn(WorkNumber) -> bool,
) -> Option<Red> {
    let going: Vec<&Member<'_>> = members.iter().filter(|m| !m.ended && m.main.is_some()).collect();
    // The works of a project are mostly told one head, so the readings are matched against the distinct words.
    let heads = told_heads(members);
    let current = |commit: &str| !commit.is_empty() && heads.iter().any(|head| head.contains(commit));
    let seen = seen_on_main(members, &current, limit);
    let mut tests = Vec::new();
    let mut checks = Vec::new();
    let mut workflows = Vec::new();
    let mut spans: Vec<(Time, Option<Time>)> = Vec::new();
    let mut occurrences = BTreeMap::new();
    let mut runs = BTreeMap::new();
    for ((unit, name), list) in seen.tests {
        if let Some(Judged {
            head,
            over_limit,
            first,
            run,
        }) = judged(list, limit, &mut spans)
        {
            let subject = Failing::Test {
                unit: unit.to_string(),
                name: name.to_string(),
            };
            occurrences.insert(subject.clone(), identity(project, &subject, first));
            runs.extend(run.map(|run| (subject.clone(), run)));
            tests.push(RedTest {
                unit: unit.to_string(),
                name: name.to_string(),
                head,
                // The limit is the declaration's, which these readings do not hold: the driver gives it.
                over_limit: over_limit.map(|millis| OverLimit { millis, limit: None }),
            });
        }
    }
    for (name, list) in seen.checks {
        if let Some(Judged { head, first, run, .. }) = judged(list, limit, &mut spans) {
            let subject = Failing::Check { name: name.to_string() };
            occurrences.insert(subject.clone(), identity(project, &subject, first));
            runs.extend(run.map(|run| (subject.clone(), run)));
            checks.push(RedCheck {
                name: name.to_string(),
                head,
            });
        }
    }
    for (name, list) in seen.workflows {
        if let Some(Judged { head, first, run, .. }) = judged(list, limit, &mut spans) {
            let subject = Failing::Workflow { name: name.to_string() };
            occurrences.insert(subject.clone(), identity(project, &subject, first));
            runs.extend(run.map(|run| (subject.clone(), run)));
            workflows.push(RedWorkflow {
                name: name.to_string(),
                head,
            });
        }
    }
    if tests.is_empty() && checks.is_empty() && workflows.is_empty() {
        return None;
    }
    let waiting = (going.iter())
        .map(|m| m.number)
        .filter(|number| waiting(*number))
        .collect();
    let since = began(spans);
    Some(Red {
        project: project.to_string(),
        since,
        tests,
        checks,
        workflows,
        occurrences,
        runs,
        waiting,
        nightly: Vec::new(),
    })
}

/// What the readings on each head of main the works have been told say of each test, each named check and each full
/// workflow: the latest reading of it on that head, in any work of the project, and the tests red for their time there.
/// A head no reading ran on, and a reading of a head main has left, are not here. `limit` is the project's limit for one
/// test, none where it declares none.
pub fn known_of_project(members: &[Member<'_>], limit: Option<u64>) -> Vec<Known> {
    let heads = told_heads(members);
    let current = |commit: &str| !commit.is_empty() && heads.iter().any(|head| head.contains(commit));
    // Each test's latest reading on a head: whether it passed and was not judged over the limit.
    let mut tests: BTreeMap<(&str, &str, &str), (Kept, bool)> = BTreeMap::new();
    let mut checks: BTreeMap<(&str, &str), (Kept, bool)> = BTreeMap::new();
    let mut workflows: BTreeMap<(&str, &str), (Kept, bool)> = BTreeMap::new();
    for member in members {
        let mut saids = runs_on_main(member.work, &current);
        let landed = (member.work.merges.iter()).filter(|merged| current(&merged.commit));
        saids.extend(landed.filter_map(|merged| merge_said(member.work, merged, &|_, _| true, &|_| true, &|_| true)));
        for said in saids {
            let key = (said.time, member.number, said.place);
            for (unit, name, outcome) in &said.tests {
                let read = (key, matches!(outcome, Outcome::Passed(_)));
                let entry = tests.entry((said.commit, *unit, *name)).or_insert(read);
                if key >= entry.0 {
                    *entry = read;
                }
            }
            for (name, passed) in &said.checks {
                let entry = checks.entry((said.commit, *name)).or_insert((key, *passed));
                if key >= entry.0 {
                    *entry = (key, *passed);
                }
            }
            for (name, passed) in &said.workflows {
                let entry = workflows.entry((said.commit, *name)).or_insert((key, *passed));
                if key >= entry.0 {
                    *entry = (key, *passed);
                }
            }
        }
    }
    let mut known: BTreeMap<String, Known> = BTreeMap::new();
    for ((commit, _, name), (_, passed)) in tests {
        let at = known.entry(commit.to_string()).or_insert_with(|| Known {
            head: commit.to_string(),
            ..Known::default()
        });
        let all = at.tests.entry(name.to_string()).or_insert(true);
        *all = *all && passed;
    }
    for ((commit, name), (_, passed)) in checks {
        let at = known.entry(commit.to_string()).or_insert_with(|| Known {
            head: commit.to_string(),
            ..Known::default()
        });
        at.checks.insert(name.to_string(), passed);
    }
    for ((commit, name), (_, passed)) in workflows {
        let at = known.entry(commit.to_string()).or_insert_with(|| Known {
            head: commit.to_string(),
            ..Known::default()
        });
        at.workflows.insert(name.to_string(), passed);
    }
    // A test red for its time at the latest reading of it on a head: where the readings before it, of any head, left it.
    for ((unit, name), mut list) in seen_on_main(members, &current, limit).tests {
        list.sort_by_key(|s| (s.time, s.work, s.place));
        let mut stand = Stand::Not;
        let mut on_heads: BTreeMap<&str, Stand> = BTreeMap::new();
        for reading in &list {
            stand = stand.after(reading.outcome, limit);
            if reading.current {
                on_heads.insert(reading.head.as_str(), stand);
            }
        }
        for (head, stand) in on_heads {
            if matches!(stand, Stand::Time(_)) {
                let at = known.entry(head.to_string()).or_insert_with(|| Known {
                    head: head.to_string(),
                    ..Known::default()
                });
                at.over_limit.insert((unit.to_string(), name.to_string()));
            }
        }
    }
    known.into_values().collect()
}

/// Where each test, each named check and each full workflow that is red on main of the project came to fail
/// ([`Came`]), the tests in the order of their units and names, then the checks and then the workflows in the order of
/// their names; read from the same readings as [`of_project`], so that what is red here is what is red there. `limit` is
/// the project's limit for one test, none where it declares none.
pub fn came_of_project(members: &[Member<'_>], limit: Option<u64>) -> Vec<Came> {
    let heads = told_heads(members);
    let current = |commit: &str| !commit.is_empty() && heads.iter().any(|head| head.contains(commit));
    let seen = seen_on_main(members, &current, limit);
    let mut came = Vec::new();
    for ((unit, name), list) in seen.tests {
        if let Some((passed, failed)) = came_in(list, limit) {
            let failing = Failing::Test {
                unit: unit.to_string(),
                name: name.to_string(),
            };
            came.push(Came {
                failing,
                passed,
                failed,
            });
        }
    }
    for (name, list) in seen.checks {
        if let Some((passed, failed)) = came_in(list, limit) {
            let failing = Failing::Check { name: name.to_string() };
            came.push(Came {
                failing,
                passed,
                failed,
            });
        }
    }
    for (name, list) in seen.workflows {
        if let Some((passed, failed)) = came_in(list, limit) {
            let failing = Failing::Workflow { name: name.to_string() };
            came.push(Came {
                failing,
                passed,
                failed,
            });
        }
    }
    came
}

/// Of the readings of one test or one check, where it is red as [`judged`] reads them: the head of the latest reading
/// that left it not red before the run of readings that makes it red, none where none did, and the head of the first of
/// those readings. None where it is not red: no reading is on the head main has, or it does not stand red there.
fn came_in(mut list: Vec<Seen>, limit: Option<u64>) -> Option<(Option<String>, String)> {
    list.sort_by_key(|s| (s.time, s.work, s.place));
    let at = list.iter().rposition(|s| s.current)?;
    let mut stand = Stand::Not;
    let mut first: Option<usize> = None;
    for (n, reading) in list[..=at].iter().enumerate() {
        stand = stand.after(reading.outcome, limit);
        match (stand.is_red(), first) {
            (true, None) => first = Some(n),
            (false, Some(_)) => first = None,
            _ => {}
        }
    }
    let first = first?;
    let passed = first.checked_sub(1).map(|before| list[before].head.clone());
    Some((passed, list[first].head.clone()))
}

impl Driver {
    /// Each project whose main is red, in the order of the projects' names.
    pub fn red_main(&self) -> Vec<Red> {
        self.red_in(None)
    }

    /// The identities that can be used to link a repair to a currently confirmed failure in this project.
    pub fn main_failure_ids(&self, project: &str) -> BTreeSet<String> {
        self.red_in(Some(project))
            .into_iter()
            .flat_map(|red| {
                red.occurrences
                    .into_values()
                    .chain(red.nightly.into_iter().map(|failed| failed.occurrence))
            })
            .collect()
    }

    /// The tests that are red on the main of the project the work's item belongs to; none where it belongs to none, or
    /// where its main is not known to be red.
    pub fn red_tests(&self, work: WorkNumber) -> Vec<RedTest> {
        let Some(project) = self.project_of(work) else {
            return Vec::new();
        };
        (self.red_in(Some(project)).into_iter())
            .flat_map(|red| red.tests)
            .collect()
    }

    /// The named checks that are red on the main of the project the work's item belongs to; none where it belongs to
    /// none, or where its main is not known to be red.
    pub fn red_checks(&self, work: WorkNumber) -> Vec<RedCheck> {
        let Some(project) = self.project_of(work) else {
            return Vec::new();
        };
        (self.red_in(Some(project)).into_iter())
            .flat_map(|red| red.checks)
            .collect()
    }

    /// What the readings on the heads of main say of each test, each named check and each full workflow, for the
    /// project the work's item belongs to ([`known_of_project`]); none where it belongs to none.
    pub fn known_on_main(&self, work: WorkNumber) -> Vec<Known> {
        let Some(project) = self.project_of(work) else {
            return Vec::new();
        };
        self.known_of(project)
    }

    /// What the readings on the heads of main of the project say of each test, each named check and each full workflow
    /// ([`known_of_project`]).
    pub fn known_of(&self, project: &str) -> Vec<Known> {
        let limit = self.test_limit_of(project);
        (self.members(Some(project)).into_values())
            .flat_map(|members| known_of_project(&members, limit))
            .collect()
    }

    /// Where each test, each named check and each full workflow that is red on the main of the project came to fail
    /// ([`came_of_project`]).
    pub fn red_came(&self, project: &str) -> Vec<Came> {
        let limit = self.test_limit_of(project);
        (self.members(Some(project)).into_values())
            .flat_map(|members| came_of_project(&members, limit))
            .collect()
    }

    /// The projects a work of which, not ended, was last told words of main's head that cannot be read now, since that
    /// version was written and why: what main stands at, and so whether it is red there, is not told by that work.
    pub(crate) fn lost_heads(&self) -> Vec<UnreadableMain> {
        let mut lost = Vec::new();
        for (project, members) in self.members(None) {
            let found = (members.iter()).filter(|member| !member.ended).find_map(|member| {
                let block = member.main?;
                let ((_, at), text) = (member.work.contents)
                    .range((block.clone(), Seq(0))..=(block.clone(), Seq(u64::MAX)))
                    .next_back()?;
                let why = text.read().err()?;
                Some((member.work.time_of(*at)?, why.to_string()))
            });
            if let Some((since, why)) = found {
                lost.push(UnreadableMain {
                    project: project.to_string(),
                    since,
                    why,
                });
            }
        }
        lost
    }

    /// The heads of main of the project that its works not ended were told last, each the whole name of its commit, in
    /// order: mostly one, as the engine tells them all each head it reads. None where no work of it that has not ended
    /// has a block of main, as then nothing tells what the head is.
    pub fn main_heads(&self, project: &str) -> Vec<String> {
        let members = self.members(Some(project));
        let mut heads: Vec<String> = (members.values())
            .flat_map(|members| told_heads(members))
            .filter_map(|words| commit_in(&words).map(str::to_string))
            .collect();
        heads.sort();
        heads.dedup();
        heads
    }

    /// Where main of the project is red on a test, a named check or a full workflow of its checks, as the readings on
    /// its head say ([`of_project`]): what the architect of the project watches ([`crate::watched`]). Neither the works
    /// that wait for main nor the nightly workflows are read: the nightly workflows are watched apart.
    pub(crate) fn red_of_checks(&self, project: &str) -> Option<Red> {
        let members = self.members(Some(project));
        let limit = self.test_limit_of(project);
        let mut red = (members.get(project)).and_then(|members| of_project(project, members, limit, |_| false))?;
        self.give_limit(&mut red);
        Some(red)
    }

    /// The limit the project's declaration writes for one test, as last read; none where it writes none.
    fn test_limit_of(&self, project: &str) -> Option<u64> {
        self.test_limit.get(project).copied().flatten()
    }

    /// Gives each test red only for its time the limit the project's declaration writes for one test, as last read.
    fn give_limit(&self, red: &mut Red) {
        let limit = self.test_limit_of(&red.project);
        for over in red.tests.iter_mut().filter_map(|test| test.over_limit.as_mut()) {
            over.limit = limit;
        }
    }

    /// The project the work's item belongs to.
    fn project_of(&self, work: WorkNumber) -> Option<&str> {
        (self.works.get(&work)).and_then(|held| held.item.project.as_deref())
    }

    /// The works of each project, only the project named where one is, as far as whether main is red is read from them.
    fn members(&self, only: Option<&str>) -> BTreeMap<&str, Vec<Member<'_>>> {
        let mut by_project: BTreeMap<&str, Vec<Member<'_>>> = BTreeMap::new();
        for held in self.shown() {
            let Some(project) = held
                .item
                .project
                .as_deref()
                .filter(|p| only.is_none_or(|only| only == *p))
            else {
                continue;
            };
            let main = (held.on.outline()).and_then(|outline| {
                (outline.from.iter())
                    .find(|(_, source)| source.as_str() == MAIN)
                    .map(|(block, _)| block)
            });
            by_project.entry(project).or_default().push(Member {
                number: held.head.number,
                work: &held.work,
                main,
                ended: held.standing != Standing::Going,
            });
        }
        by_project
    }

    /// The projects whose main is red, only the project named where one is.
    fn red_in(&self, only: Option<&str>) -> Vec<Red> {
        let mut reds: Vec<Red> = (self.members(only).into_iter())
            .filter_map(|(project, members)| {
                of_project(project, &members, self.test_limit_of(project), |number| {
                    self.waits_for_main(number)
                })
            })
            .collect();
        for red in &mut reds {
            self.give_limit(red);
        }
        // A nightly run that failed makes main red where no test of the checks did, and says what it found where one did.
        for (project, failure) in self.nightly.failed() {
            if only.is_some_and(|only| only != project) {
                continue;
            }
            match reds.iter_mut().find(|red| red.project == project) {
                Some(red) => {
                    red.since = red.since.min(failure.since);
                    red.nightly.push(failure);
                }
                None => reds.push(Red {
                    project,
                    since: failure.since,
                    tests: Vec::new(),
                    checks: Vec::new(),
                    workflows: Vec::new(),
                    occurrences: BTreeMap::new(),
                    runs: Default::default(),
                    waiting: Vec::new(),
                    nightly: vec![failure],
                }),
            }
        }
        reds.sort_by(|a, b| a.project.cmp(&b.project));
        reds
    }

    /// Whether the work waits for the head of main to change, as the check before the merge found a test it failed to
    /// fail on main as well.
    fn waits_for_main(&self, number: WorkNumber) -> bool {
        let Some(held) = self.works.get(&number) else {
            return false;
        };
        match decide(&held.flow.flow, &held.work.records) {
            Decision::Wait { on, .. } => {
                (on.iter()).any(|waited| matches!(waited, Waited::Outside { source, .. } if source == MAIN))
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use work::timed::{Job, NamedTest, Reading, Test, Timed};
    use work::{Merged, Moment, OnFlow};

    use super::*;

    const MAIN_BLOCK: &str = "main";

    /// The project's limit for one test, in milliseconds, in these tests.
    const LIMIT: u64 = 200;

    fn reading(asking: &str, source: Source, commit: &str, tests: &[(&str, bool)]) -> Reading {
        Reading {
            asking: asking.to_string(),
            source,
            commit: commit.to_string(),
            workflow: "ci.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs: Vec::new(),
            tests: (tests.iter())
                .map(|(name, passed)| Test {
                    test: NamedTest::of("unit", name),
                    passed: *passed,
                    millis: Some(10),
                    over_line: false,
                    machine: None,
                })
                .collect(),
            measured_slice: None,
        }
    }

    /// A work whose entries are at the places `1..`, each a moment of its own, the place n at the time 100 * n.
    fn work_of(places: u64) -> Work {
        Work {
            moments: (1..=places)
                .map(|n| Moment {
                    from: Seq(n),
                    at: Time(100 * n),
                    launch: None,
                    applied: None,
                })
                .collect(),
            ..Work::default()
        }
    }

    /// A check at the places `at`: the full workflows on `commit`, the fast workflow on it, and on main's head.
    fn check(
        work: &mut Work,
        at: u64,
        ask: &str,
        commit: &str,
        main: &str,
        on_commit: &[(&str, bool)],
        on_main: &[(&str, bool)],
    ) {
        let asking = format!("run/{ask}/round/1");
        for (n, reading) in [
            reading(&asking, Source::Full, commit, on_commit),
            reading(&asking, Source::Fast, commit, on_commit),
            reading(&asking, Source::Fast, main, on_main),
        ]
        .into_iter()
        .enumerate()
        {
            work.timed.push(Timed {
                at: Seq(at + n as u64),
                reading,
            });
        }
    }

    fn says(work: &mut Work, at: u64, text: &str) {
        work.contents
            .insert((BlockId(MAIN_BLOCK.to_string()), Seq(at)), text.into());
    }

    fn red_of(members: &[Member<'_>]) -> Option<Red> {
        of_project("project", members, Some(LIMIT), |_| false)
    }

    fn member<'a>(number: u64, work: &'a Work, block: &'a BlockId, ended: bool) -> Member<'a> {
        Member {
            number: WorkNumber(number),
            work,
            main: Some(block),
            ended,
        }
    }

    // A check whose run on the head of main failed makes the test red; the run on the commit is no run on main.
    #[test]
    fn a_test_that_failed_on_the_head_of_main_is_red() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(20);
        says(&mut work, 1, "main at A");
        check(
            &mut work,
            5,
            "1",
            "C",
            "A",
            &[("t", false), ("u", false)],
            &[("t", false), ("u", true)],
        );
        let red = red_of(&[member(1, &work, &block, false)]).expect("main is red on `t`");
        assert_eq!(
            red.tests,
            [RedTest {
                unit: "unit".to_string(),
                name: "t".to_string(),
                head: "A".to_string(),
                over_limit: None,
            }]
        );
        assert_eq!(red.since, Time(700), "the reading on main is the third of the check");
    }

    // What is red names the run of the latest reading that found it failing on main: the run on main, not the run on
    // the commit. Fails where no run is kept with the red.
    #[test]
    fn a_red_test_names_the_run_on_main_that_found_it_failing() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(20);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        for (run, timed) in (100..).zip(&mut work.timed) {
            timed.reading.run = Some(run);
        }
        let red = red_of(&[member(1, &work, &block, false)]).expect("main is red on `t`");
        let subject = Failing::Test {
            unit: "unit".to_string(),
            name: "t".to_string(),
        };
        assert_eq!(red.runs, BTreeMap::from([(subject, 102)]));
    }

    // What failed on the commit and was not run on main says nothing of main.
    #[test]
    fn a_failure_on_the_commit_alone_is_no_red_main() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(20);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", true)]);
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
    }

    // A call of `run_tests` is asked for by a call, and what it ran on is no head of main, whatever the commit is.
    #[test]
    fn a_call_of_run_tests_is_no_run_on_main() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(20);
        says(&mut work, 1, "main at A");
        work.timed.push(Timed {
            at: Seq(5),
            reading: reading("call/3", Source::Fast, "A", &[("t", false)]),
        });
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
    }

    // A red main stands though the work that found it was cancelled, and the work that waits for it was paused.
    #[test]
    fn the_fact_does_not_depend_on_the_work_that_found_it() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(20);
        says(&mut found, 1, "main at A");
        check(&mut found, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        let mut other = work_of(20);
        says(&mut other, 2, "main at A");
        let red = red_of(&[member(1, &found, &block, true), member(2, &other, &block, false)]);
        assert_eq!(red.map(|r| r.tests.len()), Some(1));
    }

    // Where every work of the project has ended, nothing tells whether main moved, and none is said red.
    #[test]
    fn a_project_with_no_work_going_has_no_red() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(20);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        assert_eq!(red_of(&[member(1, &work, &block, true)]), None);
    }

    // A later run of the test on main that passed ends the red, and one that failed again goes on with the same streak.
    #[test]
    fn a_pass_on_main_ends_it_and_a_failure_goes_on_with_the_streak() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(40);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        says(&mut work, 10, "main at B");
        check(&mut work, 15, "2", "D", "B", &[("t", false)], &[("t", false)]);
        let red = red_of(&[member(1, &work, &block, false)]).expect("still red");
        assert_eq!(red.since, Time(700), "the streak began with the first failure");
        assert_eq!(red.tests[0].head, "B");
        says(&mut work, 20, "main at E");
        check(&mut work, 25, "3", "F", "E", &[("t", false)], &[("t", true)]);
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
    }

    // A failure keeps its identity while readings confirm the same streak, including on a new head. A pass between
    // two failures creates two identities even on one head, and a failure belongs only to the project that read it.
    #[test]
    fn a_main_failure_keeps_its_identity_until_a_pass_ends_its_streak() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(40);
        let failing = Failing::Test {
            unit: "unit".into(),
            name: "t".into(),
        };
        let occurrence = |project: &str, work: &Work| {
            of_project(project, &[member(1, work, &block, false)], Some(LIMIT), |_| false)
                .and_then(|mut red| red.occurrences.remove(&failing))
        };
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        let first = occurrence("one", &work).expect("red main names the current failure");
        assert_ne!(occurrence("two", &work).as_ref(), Some(&first));
        says(&mut work, 10, "main at B");
        assert_eq!(occurrence("one", &work), None, "the new head has no reading yet");
        check(&mut work, 15, "2", "D", "B", &[("t", false)], &[("t", false)]);
        assert_eq!(occurrence("one", &work).as_ref(), Some(&first));
        check(&mut work, 20, "3", "D", "B", &[("t", false)], &[("t", true)]);
        assert_eq!(occurrence("one", &work), None);
        check(&mut work, 25, "4", "D", "B", &[("t", false)], &[("t", false)]);
        let second = occurrence("one", &work).expect("the same head failed again");
        assert_ne!(first, second);
    }

    // Once main moved and no run on it came after, it is not known red: it is not said to be.
    #[test]
    fn once_main_moved_it_is_not_known_to_be_red() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(40);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        says(&mut work, 10, "main at B");
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
        // A run on the new head that passes says where main stands: it is not red.
        check(&mut work, 15, "2", "D", "B", &[("t", false)], &[("t", true)]);
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
    }

    // A work added after main went red is told the head of main as its first version, which is the head the readings ran on.
    #[test]
    fn a_work_added_later_is_told_the_same_head_and_main_stays_red() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(40);
        says(&mut found, 1, "main at A");
        check(&mut found, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        let mut added = work_of(40);
        says(&mut added, 9, "main at A");
        let both = [member(1, &found, &block, false), member(2, &added, &block, false)];
        assert!(red_of(&both).is_some());
    }

    // Words of the block of main that another version of the flow gives hold the same head, so main stands.
    #[test]
    fn a_change_of_the_flows_words_is_no_move() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(40);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        work.flows.push(OnFlow {
            at: Seq(10),
            version: Some("v2".to_string()),
        });
        says(&mut work, 11, "The head of main is A.");
        assert!(red_of(&[member(1, &work, &block, false)]).is_some());
        // A real move after it is one.
        says(&mut work, 20, "The head of main is B.");
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
    }

    // Main moving on while the work is put on another version of its flow is a move: the head the readings ran on is not
    // the head the work was told, whatever words say it.
    #[test]
    fn a_move_together_with_a_change_of_the_flow_is_a_move() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(40);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        work.flows.push(OnFlow {
            at: Seq(10),
            version: Some("v2".to_string()),
        });
        says(&mut work, 11, "The head of main is B.");
        assert_eq!(
            red_of(&[member(1, &work, &block, false)]),
            None,
            "the red was read on a head main has left"
        );
    }

    // A reading kept after main moved on, of a run on the head main left, is not a reading of the head main has.
    #[test]
    fn a_failure_kept_after_main_moved_on_the_head_it_ran_on_is_not_red() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(40);
        says(&mut work, 1, "main at A");
        says(&mut work, 5, "main at B");
        check(&mut work, 10, "1", "C", "A", &[("t", false)], &[("t", false)]);
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
        // A run on the head main has says where it stands, and a late reading of the head it left does not hide that.
        check(&mut work, 15, "2", "D", "B", &[("t", false)], &[("t", false)]);
        check(&mut work, 20, "3", "E", "A", &[("t", false)], &[("t", true)]);
        let red = red_of(&[member(1, &work, &block, false)]).expect("red on the head main has");
        assert_eq!(red.tests[0].head, "B");
        assert_eq!(
            red.since,
            Time(1200),
            "the streak begins with the first reading on main, the one on the head main left, and ends with the one on the current head"
        );
    }

    // A test recovering while another goes on failing leaves main red since the start: not every failing test had passed.
    #[test]
    fn a_test_recovering_while_another_goes_on_failing_leaves_main_red_since_the_start() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(60);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("a", false)], &[("a", false)]);
        says(&mut work, 10, "main at B");
        check(
            &mut work,
            15,
            "2",
            "D",
            "B",
            &[("a", false), ("b", false)],
            &[("a", false), ("b", false)],
        );
        says(&mut work, 20, "main at E");
        check(
            &mut work,
            25,
            "3",
            "F",
            "E",
            &[("a", false), ("b", false)],
            &[("a", true), ("b", false)],
        );
        let red = red_of(&[member(1, &work, &block, false)]).expect("b is red");
        let names: Vec<&str> = red.tests.iter().map(|test| test.name.as_str()).collect();
        assert_eq!(names, ["b"], "a passed");
        assert_eq!(red.since, Time(700), "main was red from the first failure of a");
    }

    // Main green between two failures, every test that failed having passed, makes the later failure a red of its own.
    #[test]
    fn main_green_between_two_failures_makes_the_later_a_red_of_its_own() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(60);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("a", false)], &[("a", false)]);
        says(&mut work, 10, "main at B");
        check(&mut work, 15, "2", "D", "B", &[("a", false)], &[("a", true)]);
        says(&mut work, 20, "main at E");
        check(&mut work, 25, "3", "F", "E", &[("b", false)], &[("b", false)]);
        let red = red_of(&[member(1, &work, &block, false)]).expect("b is red");
        assert_eq!(red.since, Time(2700), "the red of b began after a had passed");
    }

    // Readings kept in one moment are in the order they were kept, not the order of the words of their askings.
    #[test]
    fn readings_kept_in_one_moment_are_in_the_order_they_were_kept() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = Work {
            moments: vec![Moment {
                from: Seq(1),
                at: Time(100),
                launch: None,
                applied: None,
            }]
            .into(),
            ..Work::default()
        };
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "9", "C", "A", &[("t", true)], &[("t", true)]);
        check(&mut work, 15, "10", "D", "A", &[("t", false)], &[("t", false)]);
        let red = red_of(&[member(1, &work, &block, false)]).expect("the later check failed");
        assert_eq!(red.since, Time(100));
    }

    // A test the check judged to take longer than the project's limit on the head of main is red there though the run's
    // results say it passed, and is said with what it took there, so that it is not said to fail; the same test judged
    // under the limit there is not red. Fails where a test red only for its time is said as one that failed.
    #[test]
    fn a_test_judged_over_the_line_on_the_head_of_main_is_red_though_it_passed() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let on_main = |over_line: bool| {
            let mut work = work_of(20);
            says(&mut work, 1, "main at A");
            let mut slow = reading("run/1/round/1", Source::Fast, "A", &[("t", true)]);
            slow.tests[0].over_line = over_line;
            let full = reading("run/1/round/1", Source::Full, "C", &[("t", true)]);
            work.timed.push(Timed {
                at: Seq(5),
                reading: full,
            });
            work.timed.push(Timed {
                at: Seq(6),
                reading: slow,
            });
            work
        };
        let over = on_main(true);
        let red = red_of(&[member(1, &over, &block, false)]).expect("main is red on `t`");
        assert_eq!(
            red.tests,
            [RedTest {
                unit: "unit".to_string(),
                name: "t".to_string(),
                head: "A".to_string(),
                over_limit: Some(OverLimit {
                    millis: 10,
                    limit: None
                }),
            }]
        );
        let under = on_main(false);
        assert_eq!(red_of(&[member(1, &under, &block, false)]), None);
    }

    // The works that wait are given beside it.
    #[test]
    fn the_works_that_wait_for_main_are_given() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(20);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        let red = of_project("project", &[member(7, &work, &block, false)], Some(LIMIT), |n| {
            n == WorkNumber(7)
        })
        .unwrap();
        assert_eq!(red.waiting, [WorkNumber(7)]);
    }

    fn job(name: &str, passed: bool, named_check: bool) -> Job {
        Job {
            name: name.to_string(),
            millis: Some(1_000),
            queued_millis: None,
            passed: Some(passed),
            named_check,
            machine: None,
            runner: None,
            created_at: None,
            failed_step: None,
        }
    }

    fn with_jobs(mut reading: Reading, jobs: Vec<Job>) -> Reading {
        reading.jobs = jobs;
        reading
    }

    fn push(work: &mut Work, at: u64, reading: Reading) {
        work.timed.push(Timed { at: Seq(at), reading });
    }

    /// The check of a work in its round `ask`, at the places `at` and the two after: its full workflows on `commit`,
    /// its fast workflow on `commit` and on `main`, the last with these jobs.
    fn check_of_jobs(work: &mut Work, at: u64, ask: &str, (commit, main): (&str, &str), on_main: Vec<Job>) {
        let asking = format!("run/{ask}/round/1");
        push(work, at, reading(&asking, Source::Full, commit, &[]));
        push(work, at + 1, reading(&asking, Source::Fast, commit, &[]));
        push(
            work,
            at + 2,
            with_jobs(reading(&asking, Source::Fast, main, &[]), on_main),
        );
    }

    // A check the project's fast workflow runs by name that failed on the head of main makes main red, named beside the
    // tests; a job that is no such check, as the fast workflow's job of tests, does not, whatever it came to; and a later
    // run of the check on the same head that passed ends it.
    #[test]
    fn a_named_check_that_failed_on_the_head_of_main_is_red_and_a_job_that_is_no_check_is_not() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(30);
        says(&mut work, 1, "main at A");
        check_of_jobs(
            &mut work,
            5,
            "1",
            ("C", "A"),
            vec![job("lint", false, true), job("test", false, false)],
        );
        let red = red_of(&[member(1, &work, &block, false)]).expect("main is red on the check");
        assert_eq!(
            red.checks,
            [RedCheck {
                name: "lint".to_string(),
                head: "A".to_string()
            }]
        );
        assert!(red.tests.is_empty());
        assert_eq!(red.since, Time(700), "the reading on main is the third of the check");

        let mut no_check = work_of(30);
        says(&mut no_check, 1, "main at A");
        check_of_jobs(&mut no_check, 5, "1", ("C", "A"), vec![job("test", false, false)]);
        assert_eq!(red_of(&[member(1, &no_check, &block, false)]), None);

        check_of_jobs(&mut work, 15, "2", ("D", "A"), vec![job("lint", true, true)]);
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
    }

    /// A work that fixed main and merged: its full workflows on the commit it was checked as, `F`, found these tests, and
    /// the merge landed `M`.
    fn merged_fix(tests: &[(&str, bool)], jobs: Vec<Job>) -> Work {
        let mut fixer = work_of(60);
        push(
            &mut fixer,
            30,
            with_jobs(reading("run/2/round/1", Source::Full, "F", tests), jobs),
        );
        fixer.merges.push(Merged {
            at: Seq(40),
            checked: "F".to_string(),
            commit: "M".to_string(),
        });
        fixer
    }

    // The merge that fixed main ends its red, and a failure after it, on a later head, is a red of its own: the passes of
    // the work's full workflows are readings of the head its merge landed, from the time of the merge.
    #[test]
    fn a_merge_ends_the_red_of_main_by_the_passes_of_what_was_checked_and_a_later_failure_is_a_new_red() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(80);
        says(&mut found, 1, "main at A");
        check(&mut found, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        let fixer = merged_fix(&[("t", true)], Vec::new());
        let red_of_both = |found: &Work| red_of(&[member(1, found, &block, false), member(2, &fixer, &block, true)]);
        let red = red_of_both(&found).expect("main is red while its head is A");
        assert_eq!(red.since, Time(700));
        // The head main has moved to is the one the merge landed: the red is over.
        says(&mut found, 45, "main at M");
        assert_eq!(red_of_both(&found), None);
        // A failure on a head after it is a red since its own time: the first was over.
        says(&mut found, 50, "main at N");
        check(&mut found, 55, "3", "G", "N", &[("t", false)], &[("t", false)]);
        let red = red_of_both(&found).expect("main is red again on the new head");
        assert_eq!(red.tests[0].head, "N");
        assert_eq!(
            red.since,
            Time(5700),
            "a red that began after the merge ended the one before"
        );
    }

    // A merge is read only where it matters: for the tests and the named checks that are failing on main when it is made,
    // which it ends, and, where it landed the head main has, for all that ever failed, so that every reading stands on a
    // head. One made before a failure, or after a merge ended it, is not read however many pass what failed, and one
    // made while another fails is read for that one alone. A test that failed only on a head main has left, and that no
    // merge landing the head main has passes, is read for nowhere: it has no span to give. Well under a second alone; no
    // other test holds which merges are read.
    #[test]
    fn a_merge_is_read_only_for_what_is_failing_on_main_and_all_that_failed_where_it_landed_the_head_main_has() {
        let block = BlockId(MAIN_BLOCK.to_string());
        // The work that read main's head: `t` and the named check `lint` failed on a head main has left, then `s` and `r`
        // on another, and `t` again a good while after.
        let mut found = work_of(100);
        says(&mut found, 1, "main at CUR");
        check(&mut found, 5, "1", "own", "A", &[("t", false)], &[("t", false)]);
        push(
            &mut found,
            8,
            with_jobs(
                reading("run/1/round/1", Source::Fast, "A", &[]),
                vec![job("lint", false, true)],
            ),
        );
        push(
            &mut found,
            9,
            reading("run/1/round/1", Source::Fast, "B", &[("s", false), ("r", false)]),
        );
        check(&mut found, 30, "2", "own2", "A", &[("t", false)], &[("t", false)]);
        // A work that merged at the place `at`, landing `head`, of a commit whose full workflows passed `t`, `lint`, a test
        // that never failed, `r`, and `s` unless it is the one that landed the head main has.
        let merging = |at: u64, head: &str| {
            let mut work = work_of(100);
            let mut tests = vec![("t", true), ("never failed", true), ("r", true)];
            if head != "CUR" {
                tests.push(("s", true));
            }
            let passed = with_jobs(
                reading("run/9/round/1", Source::Full, "F", &tests),
                vec![job("lint", true, true)],
            );
            push(&mut work, at - 1, passed);
            work.merges.push(Merged {
                at: Seq(at),
                checked: "F".to_string(),
                commit: head.to_string(),
            });
            work
        };
        // At the times 300 (before the first failure), 1000 (ends the first failures), 2000 (after they ended), 4000
        // (ends the second failure, which is of `t` alone), 5000 (after it ended) and 6000 (lands the head main has).
        let merges: Vec<Work> = [(3, "P0"), (10, "P1"), (20, "P2"), (40, "P3"), (50, "P4"), (60, "CUR")]
            .iter()
            .map(|(at, head)| merging(*at, head))
            .collect();
        let mut members = vec![member(1, &found, &block, false)];
        members.extend(
            merges
                .iter()
                .enumerate()
                .map(|(i, work)| member(i as u64 + 2, work, &block, true)),
        );
        let readings: Vec<(WorkNumber, Vec<Said<'_>>)> = (members.iter())
            .map(|m| (m.number, runs_on_main(m.work, &|_| true)))
            .collect();
        let read: Vec<(u64, &str, usize, usize)> =
            (carried(&members, &readings, &|commit| commit == "CUR", Some(LIMIT)).iter())
                .map(|(work, said)| (work.0, said.commit, said.tests.len(), said.checks.len()))
                .collect();
        assert_eq!(
            read,
            [(3, "P1", 2, 1), (5, "P3", 1, 0), (7, "CUR", 2, 1)],
            "P0, P2 and P4 are not read; P1 is read for `t` and `r`, which the head main has passes, and `lint`, and not for \
             `s`, which it has not; P3 only for `t`; the test that never failed is in none"
        );
    }

    // What the work found before it merged is no reading of main: with main's head still the one that failed, the passes
    // of its full workflows on the commit it was checked as, and a merge recorded for a head main has not been told, end
    // nothing.
    #[test]
    fn what_a_work_found_before_it_merged_does_not_end_the_red_of_main() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(80);
        says(&mut found, 1, "main at A");
        check(&mut found, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        let mut fixer = merged_fix(&[("t", true)], Vec::new());
        let members = |fixer: &Work| red_of(&[member(1, &found, &block, false), member(2, fixer, &block, true)]);
        assert_eq!(
            members(&fixer).map(|red| red.since),
            Some(Time(700)),
            "main's head is still A"
        );
        fixer.merges.clear();
        assert_eq!(
            members(&fixer).map(|red| red.since),
            Some(Time(700)),
            "no merge is recorded"
        );
    }

    // What a merge gives its head: the tests and the named checks that passed in the runs of the full workflows of the
    // commit checked and failed in none of them. A test or check that failed in a run is not given, whatever another run
    // of it found; a job that is no named check is not; a named check with no job of its name there is not; a named check
    // whose job was cancelled, having no conclusion, is not; nor is one that passed in a run of another commit of the work.
    #[test]
    fn a_merge_gives_its_head_only_what_passed_in_the_full_workflows_of_the_commit_checked_and_failed_in_none() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(80);
        says(&mut found, 1, "main at M");
        let mut fixer = merged_fix(
            &[("t", true), ("flaky", true), ("slow", true)],
            vec![
                job("lint", true, true),
                job("page", true, false),
                job("format", false, true),
                job("typecheck", true, true),
                Job {
                    passed: None,
                    ..job("build", true, true)
                },
            ],
        );
        // A second run of the same commit found `flaky` failing and `typecheck` failing.
        push(
            &mut fixer,
            31,
            with_jobs(
                reading("run/2/round/1", Source::Full, "F", &[("flaky", false)]),
                vec![job("typecheck", false, true)],
            ),
        );
        // The work's full workflows on another commit of it passed `older` and `older_check`: the merge gives what its own
        // check judged, not what the work found on any commit.
        push(
            &mut fixer,
            32,
            with_jobs(
                reading("run/1/round/1", Source::Full, "OLDER", &[("older", true)]),
                vec![job("older_check", true, true)],
            ),
        );
        let known = known_of_project(
            &[member(1, &found, &block, false), member(2, &fixer, &block, true)],
            Some(LIMIT),
        );
        assert_eq!(known.len(), 1, "one head has a reading: {known:?}");
        assert_eq!(known[0].head, "M");
        assert_eq!(
            known[0].tests,
            BTreeMap::from([("slow".to_string(), true), ("t".to_string(), true)]),
            "`flaky` failed in a run of the commit checked, and `older` passed in a run of another commit"
        );
        assert_eq!(
            known[0].checks,
            BTreeMap::from([("lint".to_string(), true)]),
            "`page` is no named check, `build` was cancelled, `format` and `typecheck` failed in a run, and `older_check` passed in a run of another commit"
        );
    }

    // A round of the check tried again whose checks run first had already failed asks for no full workflow: the run of
    // those checks on the commit tells the commit it checked, so its run on the head of main is a reading of main, and a
    // named check that failed there makes main red. Fails where only the full workflows tell a round's commit checked.
    #[test]
    fn a_round_whose_first_checks_failed_and_ran_no_full_workflow_still_reads_main() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(30);
        says(&mut work, 1, "main at A");
        let asking = "run/1/round/2";
        let red = vec![job("lint", false, true)];
        push(
            &mut work,
            5,
            with_jobs(reading(asking, Source::First, "C", &[]), red.clone()),
        );
        push(
            &mut work,
            6,
            with_jobs(reading(asking, Source::Fast, "C", &[]), red.clone()),
        );
        push(&mut work, 7, with_jobs(reading(asking, Source::Fast, "A", &[]), red));
        let red = red_of(&[member(1, &work, &block, false)]).expect("main is red on the check");
        assert_eq!(
            red.checks,
            [RedCheck {
                name: "lint".to_string(),
                head: "A".to_string()
            }]
        );
        assert_eq!(red.since, Time(700), "the reading on main is the third of the round");
    }

    // The merge of a work whose checks run first passed a named check gives the head it landed that pass, as its full
    // workflows' passes are: it ends main's red on the check, so a failure on a later head is a red of its own time, and
    // the head the merge landed is known to pass it. Fails where a merge gives its head the passes of its full workflows
    // alone, as `lint` is no job of the full workflows here.
    #[test]
    fn a_merge_gives_its_head_what_its_checks_run_first_passed() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(80);
        says(&mut found, 1, "main at A");
        check_of_jobs(&mut found, 5, "1", ("C", "A"), vec![job("lint", false, true)]);
        let mut fixer = merged_fix(&[], Vec::new());
        push(
            &mut fixer,
            31,
            with_jobs(
                reading("run/2/round/1", Source::First, "F", &[]),
                vec![job("lint", true, true)],
            ),
        );
        let both = |found: &Work| red_of(&[member(1, found, &block, false), member(2, &fixer, &block, true)]);
        assert_eq!(both(&found).expect("red while main is at A").since, Time(700));
        says(&mut found, 45, "main at M");
        let known = known_of_project(
            &[member(1, &found, &block, false), member(2, &fixer, &block, true)],
            Some(LIMIT),
        );
        assert_eq!(known.len(), 1, "{known:?}");
        assert_eq!(known[0].head, "M");
        assert_eq!(known[0].checks, BTreeMap::from([("lint".to_string(), true)]));
        says(&mut found, 50, "main at N");
        check_of_jobs(&mut found, 55, "3", ("G", "N"), vec![job("lint", false, true)]);
        let red = both(&found).expect("main is red again on the new head");
        assert_eq!(red.checks[0].head, "N");
        assert_eq!(
            red.since,
            Time(5700),
            "the merge ended the red before, so this one is of its own time"
        );
    }

    // What is known of a head of main is the latest reading of each test and check on it, of every work of the project, and
    // only of a head the works have been told last; and each test whose latest reading there passed and was judged over
    // the limit, by its unit and its name, which the check before a merge takes for a test already slow on main's head.
    // Fails where a test only over the limit on a head main has left, or no longer over it on the head, is said to be
    // slow there, or one over it there is not.
    #[test]
    fn what_is_known_of_a_head_of_main_is_the_latest_reading_on_the_head_main_has() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(60);
        says(&mut work, 1, "main at A");
        check(
            &mut work,
            5,
            "1",
            "C",
            "A",
            &[("t", false), ("u", true)],
            &[("t", false), ("u", true)],
        );
        check(&mut work, 15, "2", "D", "A", &[("t", false)], &[("t", true)]);
        // A head main has left is no head the works are told.
        check(&mut work, 25, "3", "E", "B", &[("t", false)], &[("t", false)]);
        // A check judges a test over the limit on main's head: `w` stays so, `u` passes within it later, and `x` is so
        // only on a head main has left.
        let slow = |work: &mut Work, at: u64, ask: &str, commit: &str, main: &str, name: &str| {
            check(work, at, ask, commit, main, &[(name, true)], &[(name, true)]);
            let on_main = work.timed.last_mut().expect("the check's run on main's head");
            on_main.reading.tests[0].over_line = true;
        };
        slow(&mut work, 30, "4", "F", "A", "w");
        slow(&mut work, 35, "5", "G", "A", "u");
        check(&mut work, 40, "6", "H", "A", &[("u", true)], &[("u", true)]);
        slow(&mut work, 45, "7", "I", "B", "x");
        let known = known_of_project(&[member(1, &work, &block, false)], Some(LIMIT));
        assert_eq!(
            known,
            [Known {
                head: "A".to_string(),
                tests: BTreeMap::from([
                    ("t".to_string(), true),
                    ("u".to_string(), true),
                    ("w".to_string(), false)
                ]),
                checks: BTreeMap::new(),
                workflows: BTreeMap::new(),
                over_limit: BTreeSet::from([("unit".to_string(), "w".to_string())]),
            }]
        );
    }

    // A test red on main came to fail between the head of its latest reading that passed and the head of the first of
    // the failures after it, however many failures follow on later heads; a test that passed on the head main has came
    // to fail nowhere. Fails where the range is one head, or ends at the latest failure and not the first.
    #[test]
    fn a_red_came_in_between_the_head_it_last_passed_on_and_the_head_it_first_failed_on() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(40);
        says(&mut work, 1, "main at A");
        check(
            &mut work,
            5,
            "1",
            "C",
            "A",
            &[("t", true), ("u", false)],
            &[("t", true), ("u", false)],
        );
        says(&mut work, 10, "main at B");
        check(
            &mut work,
            12,
            "2",
            "D",
            "B",
            &[("t", false)],
            &[("t", false), ("u", true)],
        );
        says(&mut work, 20, "main at E");
        check(
            &mut work,
            22,
            "3",
            "F",
            "E",
            &[("t", false)],
            &[("t", false), ("u", true)],
        );
        let members = [member(1, &work, &block, false)];
        assert_eq!(red_of(&members).map(|red| red.tests.len()), Some(1), "only `t` is red");
        assert_eq!(
            came_of_project(&members, Some(LIMIT)),
            [Came {
                failing: Failing::Test {
                    unit: "unit".to_string(),
                    name: "t".to_string(),
                },
                passed: Some("A".to_string()),
                failed: "B".to_string(),
            }]
        );
    }

    // A test that failed in every reading of it came to fail after no head that is known: none is said to have passed.
    // Fails where a red with no reading that passed is given a head it passed on.
    #[test]
    fn a_red_with_no_reading_that_passed_came_in_after_no_known_head() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(30);
        says(&mut work, 1, "main at A");
        check(&mut work, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        says(&mut work, 10, "main at B");
        check(&mut work, 12, "2", "D", "B", &[("t", false)], &[("t", false)]);
        let came = came_of_project(&[member(1, &work, &block, false)], Some(LIMIT));
        assert_eq!(came.len(), 1, "{came:?}");
        assert_eq!((came[0].passed.as_deref(), came[0].failed.as_str()), (None, "A"));
    }

    /// A run of the full workflow `workflow` that the check of the round `ask` ran on main's head `main`, at the place
    /// `at`, with one job that came to `passed`; none where it came to neither.
    fn main_full(work: &mut Work, at: u64, ask: &str, (workflow, main): (&str, &str), passed: Option<bool>) {
        let mut on_main = reading(&format!("run/{ask}/round/1"), Source::MainFull, main, &[]);
        on_main.workflow = workflow.to_string();
        on_main.jobs = vec![Job {
            passed,
            ..job("build", true, false)
        }];
        push(work, at, on_main);
    }

    // The runs of a step of a lot's search are on commits of the lot, and are no reading of main's head even on a commit
    // that is one: a search's fast run that passed `t` and failed `u` there changes nothing. A full workflow's run on
    // main's head under the same round says only whether that workflow passed: its tests are no reading of them, and its
    // commit is no commit the round checked, so the round's fast run on that head still reads `t` red. Fails where a
    // search's reading is taken for main's, or where the run on main's head makes the head one the round checked.
    #[test]
    fn a_search_reading_is_no_reading_of_main() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut without = work_of(30);
        says(&mut without, 1, "main at A");
        check(&mut without, 5, "1", "C", "A", &[("t", false)], &[("t", false)]);
        let mut with = without.clone();
        let search = |tests: &[(&str, bool)]| {
            with_jobs(
                reading("run/1/round/1", Source::Search, "A", tests),
                vec![job("lint", false, true)],
            )
        };
        push(&mut with, 10, search(&[("t", true)]));
        push(&mut with, 11, search(&[("u", false)]));
        let mut on_main = reading("run/1/round/1", Source::MainFull, "A", &[("t", true)]);
        on_main.workflow = "gate.yml".to_string();
        on_main.jobs = vec![job("build", true, false)];
        push(&mut with, 12, on_main);
        let (with, without) = ([member(1, &with, &block, false)], [member(1, &without, &block, false)]);
        let red = red_of(&with).expect("`t` failed on main's head A");
        assert_eq!(Some(&red), red_of(&without).as_ref());
        assert_eq!((red.tests.len(), red.since), (1, Time(700)));
        assert!(red.checks.is_empty() && red.workflows.is_empty(), "{red:?}");
        assert_eq!(
            came_of_project(&with, Some(LIMIT)),
            came_of_project(&without, Some(LIMIT))
        );
        let known = known_of_project(&with, Some(LIMIT));
        assert_eq!(known.len(), 1, "{known:?}");
        assert_eq!(known[0].tests, BTreeMap::from([("t".to_string(), false)]));
        assert!(known[0].checks.is_empty(), "{known:?}");
        assert_eq!(known[0].workflows, BTreeMap::from([("gate.yml".to_string(), true)]));
    }

    // A full workflow the check ran on main's head is known there by its latest run on the head main has, and one that
    // failed there makes main red since that run, came in after the head it last passed on; a run on a head main has left
    // is not known, and one none of whose jobs came to a verdict says nothing. Fails where a run on a head main left is
    // known, where an earlier run on the head decides, or where a workflow that failed on main is no red.
    #[test]
    fn a_workflow_red_on_main_is_known_and_makes_main_red() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(40);
        says(&mut work, 1, "main at B");
        check(&mut work, 5, "1", "C", "B", &[], &[]);
        main_full(&mut work, 8, "1", ("gate.yml", "B"), Some(true));
        says(&mut work, 10, "main at A");
        check(&mut work, 12, "2", "D", "A", &[], &[]);
        main_full(&mut work, 15, "2", ("gate.yml", "A"), Some(true));
        main_full(&mut work, 16, "2", ("gate.yml", "A"), Some(false));
        check(&mut work, 20, "3", "E", "A", &[], &[]);
        main_full(&mut work, 23, "3", ("gate.yml", "A"), None);
        let members = [member(1, &work, &block, false)];
        assert_eq!(
            known_of_project(&members, Some(LIMIT)),
            [Known {
                head: "A".to_string(),
                workflows: BTreeMap::from([("gate.yml".to_string(), false)]),
                ..Known::default()
            }]
        );
        let red = red_of(&members).expect("gate.yml failed on main's head A");
        assert_eq!(
            red.workflows,
            [RedWorkflow {
                name: "gate.yml".to_string(),
                head: "A".to_string()
            }]
        );
        assert!(red.tests.is_empty() && red.checks.is_empty(), "{red:?}");
        assert_eq!(red.since, Time(1600), "the run on A that failed");
        assert_eq!(
            came_of_project(&members, Some(LIMIT)),
            [Came {
                failing: Failing::Workflow {
                    name: "gate.yml".to_string()
                },
                passed: Some("A".to_string()),
                failed: "A".to_string(),
            }]
        );
    }

    // A full workflow red on main ends by a later run on the same head that passed, and by the merge of a work whose
    // check passed that workflow on the commit it checked: a failure after that merge, on a later head, is a red of its
    // own time, and the head the merge landed is known to pass it. Fails where a pass on main or a merge's pass of the
    // workflow does not end its red.
    #[test]
    fn a_workflow_red_of_main_ends_by_a_pass_or_a_merge() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut passes = work_of(30);
        says(&mut passes, 1, "main at A");
        check(&mut passes, 5, "1", "C", "A", &[], &[]);
        main_full(&mut passes, 8, "1", ("gate.yml", "A"), Some(false));
        assert!(red_of(&[member(1, &passes, &block, false)]).is_some(), "red on A");
        check(&mut passes, 12, "2", "D", "A", &[], &[]);
        main_full(&mut passes, 15, "2", ("gate.yml", "A"), Some(true));
        assert_eq!(red_of(&[member(1, &passes, &block, false)]), None, "passed on A again");

        let mut found = work_of(80);
        says(&mut found, 1, "main at A");
        check(&mut found, 5, "1", "C", "A", &[], &[]);
        main_full(&mut found, 8, "1", ("gate.yml", "A"), Some(false));
        let mut fixer = work_of(60);
        let mut checked = with_jobs(
            reading("run/2/round/1", Source::Full, "F", &[]),
            vec![job("build", true, false)],
        );
        checked.workflow = "gate.yml".to_string();
        push(&mut fixer, 30, checked);
        fixer.merges.push(Merged {
            at: Seq(40),
            checked: "F".to_string(),
            commit: "M".to_string(),
        });
        let both = |found: &Work| red_of(&[member(1, found, &block, false), member(2, &fixer, &block, true)]);
        assert_eq!(both(&found).map(|red| red.since), Some(Time(800)));
        says(&mut found, 45, "main at M");
        assert_eq!(both(&found), None);
        let known = known_of_project(
            &[member(1, &found, &block, false), member(2, &fixer, &block, true)],
            Some(LIMIT),
        );
        assert_eq!(
            known,
            [Known {
                head: "M".to_string(),
                workflows: BTreeMap::from([("gate.yml".to_string(), true)]),
                ..Known::default()
            }]
        );
        says(&mut found, 50, "main at N");
        check(&mut found, 55, "3", "G", "N", &[], &[]);
        main_full(&mut found, 58, "3", ("gate.yml", "N"), Some(false));
        let red = both(&found).expect("red again on N");
        assert_eq!((red.workflows[0].head.as_str(), red.since), ("N", Time(5800)));
    }

    // The head of main a version of the block of main names is the whole name of a commit in its words, and none where
    // they hold none. Fails where a word of hexadecimal letters shorter than a commit's name is taken for one.
    #[test]
    fn the_head_of_main_is_the_whole_name_of_a_commit_in_the_words_of_its_block() {
        let head = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(commit_in(&format!("The main branch main is at {head}.")), Some(head));
        assert_eq!(commit_in("The main branch dead is at beef."), None);
    }

    /// A round `ask` of the check whose fast run on main's head `main` read the test `t` as `(passed, millis, marked)`: the
    /// full workflows on `commit` are the round's, which makes the reading on main one of main's.
    fn timed_check(work: &mut Work, at: u64, ask: &str, (commit, main): (&str, &str), read: (bool, u64, bool)) {
        let asking = format!("run/{ask}/round/1");
        push(work, at, reading(&asking, Source::Full, commit, &[("t", true)]));
        let mut on_main = reading(&asking, Source::Fast, main, &[("t", read.0)]);
        on_main.tests[0].millis = Some(read.1);
        on_main.tests[0].over_line = read.2;
        push(work, at + 1, on_main);
    }

    /// The test `t` as the project's one red on main now, with what the reading that judged it took.
    fn over_limit_of(red: Option<Red>) -> Option<Option<u64>> {
        let red = red?;
        assert_eq!(red.tests.len(), 1, "{red:?}");
        Some(red.tests[0].over_limit.as_ref().map(|over| over.millis))
    }

    // Where a test stands after a reading: a failure makes it red by failure and a judgment by three readings red for its
    // time. A pass ends a red by failure, and a red for time only where it took the limit or less; one that took longer,
    // or that gives no time, leaves it, and with no limit declared a pass ends both. Fails where a pass over the limit
    // ends a red for time, or one within it does not.
    #[test]
    fn a_red_for_time_ends_only_by_a_pass_within_the_limit_and_a_red_by_failure_by_any_pass() {
        use Outcome::{Failed, Marked, Passed};
        let after = |stand: Stand, reading: Outcome, limit: Option<u64>| stand.after(reading, limit);
        let (some, none) = (Some(LIMIT), None);
        assert_eq!(after(Stand::Not, Failed, some), Stand::Failed);
        assert_eq!(after(Stand::Not, Marked(300), some), Stand::Time(300));
        assert_eq!(after(Stand::Failed, Marked(300), some), Stand::Time(300));
        assert_eq!(after(Stand::Time(300), Failed, some), Stand::Failed);
        assert_eq!(
            after(Stand::Time(300), Passed(Some(260)), some),
            Stand::Time(300),
            "over the limit"
        );
        assert_eq!(
            after(Stand::Time(300), Passed(None), some),
            Stand::Time(300),
            "no time says nothing"
        );
        assert_eq!(
            after(Stand::Time(300), Passed(Some(LIMIT)), some),
            Stand::Not,
            "the limit is not over it"
        );
        assert_eq!(after(Stand::Time(300), Passed(Some(150)), some), Stand::Not);
        assert_eq!(
            after(Stand::Time(300), Passed(Some(260)), none),
            Stand::Not,
            "no limit declared"
        );
        assert_eq!(
            after(Stand::Failed, Passed(Some(260)), some),
            Stand::Not,
            "a failure ends by any pass"
        );
        assert_eq!(after(Stand::Failed, Passed(None), some), Stand::Not);
        assert_eq!(
            after(Stand::Not, Passed(Some(260)), some),
            Stand::Not,
            "a pass over the limit is no red"
        );
    }

    // The test was judged over the limit on main's head and a later reading there, in another work, passed and took longer
    // than the limit: it is red still, with what the judged reading took. One that took the limit or less ends it. Fails
    // where any pass ends a red for time.
    #[test]
    fn a_reading_that_passed_over_the_limit_does_not_end_the_red_of_a_test_judged_over_it() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let on_main = |later: u64| {
            let mut judged = work_of(20);
            says(&mut judged, 1, "main at A");
            timed_check(&mut judged, 5, "1", ("C", "A"), (true, 300, true));
            let mut later_work = work_of(20);
            timed_check(&mut later_work, 10, "2", ("D", "A"), (true, later, false));
            (judged, later_work)
        };
        let (judged, over) = on_main(260);
        let red = red_of(&[member(1, &judged, &block, false), member(2, &over, &block, true)]);
        assert_eq!(over_limit_of(red), Some(Some(300)));
        let (judged, within) = on_main(150);
        assert_eq!(
            red_of(&[member(1, &judged, &block, false), member(2, &within, &block, true)]),
            None
        );
    }

    // A test that failed on main's head is red by failure, and any pass ends that, whatever it took.
    #[test]
    fn a_failure_on_the_head_of_main_ends_by_a_pass_that_took_longer_than_the_limit() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(30);
        says(&mut work, 1, "main at A");
        timed_check(&mut work, 5, "1", ("C", "A"), (false, 50, false));
        timed_check(&mut work, 10, "2", ("D", "A"), (true, 260, false));
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
    }

    // A test judged over the limit and a failure after it make it red by failure, which a pass over the limit ends.
    #[test]
    fn a_test_judged_over_the_limit_that_then_fails_is_red_by_failure_and_not_for_its_time() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(30);
        says(&mut work, 1, "main at A");
        timed_check(&mut work, 5, "1", ("C", "A"), (true, 300, true));
        timed_check(&mut work, 10, "2", ("D", "A"), (false, 50, false));
        assert_eq!(over_limit_of(red_of(&[member(1, &work, &block, false)])), Some(None));
        timed_check(&mut work, 15, "3", ("E", "A"), (true, 260, false));
        assert_eq!(red_of(&[member(1, &work, &block, false)]), None);
    }

    // With no limit declared nothing is slow: a reading that passed ends a red for time whatever it took.
    #[test]
    fn where_no_limit_is_declared_a_pass_ends_the_red_of_a_test_judged_over_it() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(20);
        says(&mut work, 1, "main at A");
        timed_check(&mut work, 5, "1", ("C", "A"), (true, 300, true));
        let members = [member(1, &work, &block, false)];
        assert!(of_project("project", &members, None, |_| false).is_some());
        timed_check(&mut work, 10, "2", ("D", "A"), (true, 260, false));
        let members = [member(1, &work, &block, false)];
        assert_eq!(of_project("project", &members, None, |_| false), None);
        assert!(of_project("project", &members, Some(LIMIT), |_| false).is_some());
    }

    /// A work that merged: its full workflows on the commit it was checked as, `F`, read the test `t` as passing in `millis`
    /// milliseconds, and the merge landed `head`, at the place `at`.
    fn merged_in(millis: u64, head: &str, at: u64) -> Work {
        let mut fixer = work_of(80);
        let mut full = reading("run/2/round/1", Source::Full, "F", &[("t", true)]);
        full.tests[0].millis = Some(millis);
        push(&mut fixer, at - 10, full);
        fixer.merges.push(Merged {
            at: Seq(at),
            checked: "F".to_string(),
            commit: head.to_string(),
        });
        fixer
    }

    // A merge whose full workflows read the test over the limit does not end its red for time, and one that read it within
    // the limit does; the red goes on to the head the merge landed. Fails where a merge's pass ends it whatever it took.
    #[test]
    fn a_merge_that_read_a_test_judged_over_the_limit_over_it_again_leaves_it_red_on_the_head_it_landed() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(80);
        says(&mut found, 1, "main at A");
        timed_check(&mut found, 5, "1", ("C", "A"), (true, 300, true));
        says(&mut found, 45, "main at M");
        let slow = merged_in(260, "M", 40);
        let red = red_of(&[member(1, &found, &block, false), member(2, &slow, &block, true)]).expect("still red on M");
        assert_eq!(
            (red.tests[0].head.as_str(), over_limit_of(Some(red.clone()))),
            ("M", Some(Some(300)))
        );
        let quick = merged_in(150, "M", 40);
        assert_eq!(
            red_of(&[member(1, &found, &block, false), member(2, &quick, &block, true)]),
            None
        );
    }

    // Where the head main has was landed by a merge that read the test over the limit, it is known slow there, so that the
    // check before a merge does not judge it again; where that merge read it within the limit it is not. Fails where the
    // known tests of a head are read from the readings on that head alone.
    #[test]
    fn a_test_red_for_its_time_is_known_slow_on_the_head_a_merge_that_read_it_over_the_limit_landed() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(80);
        says(&mut found, 1, "main at A");
        timed_check(&mut found, 5, "1", ("C", "A"), (true, 300, true));
        says(&mut found, 45, "main at M");
        for (millis, slow) in [(260, true), (150, false)] {
            let merger = merged_in(millis, "M", 40);
            let known = known_of_project(
                &[member(1, &found, &block, false), member(2, &merger, &block, true)],
                Some(LIMIT),
            );
            assert_eq!(known.len(), 1, "{known:?}");
            assert_eq!(known[0].head, "M");
            assert_eq!(
                known[0].over_limit.contains(&("unit".to_string(), "t".to_string())),
                slow,
                "{millis}: {known:?}"
            );
        }
    }

    // On one head, the test judged over the limit stays known slow after a reading there that took longer than the limit,
    // and is not after one that took the limit or less.
    #[test]
    fn a_test_judged_over_the_limit_stays_known_slow_on_its_head_until_a_reading_within_the_limit() {
        let block = BlockId(MAIN_BLOCK.to_string());
        for (millis, slow) in [(260, true), (150, false)] {
            let mut work = work_of(30);
            says(&mut work, 1, "main at A");
            timed_check(&mut work, 5, "1", ("C", "A"), (true, 300, true));
            timed_check(&mut work, 10, "2", ("D", "A"), (true, millis, false));
            let known = known_of_project(&[member(1, &work, &block, false)], Some(LIMIT));
            assert_eq!(known.len(), 1, "{known:?}");
            assert_eq!(
                known[0].over_limit.contains(&("unit".to_string(), "t".to_string())),
                slow,
                "{millis}"
            );
        }
    }

    // The merges are read for a test red for its time until one ends it: B reads it over the limit and leaves it, C, which
    // main does not have, reads it within the limit and ends it, and D, which landed the head main has, reads it over the
    // limit and finds it not red. Fails where B's pass over the limit ends the red, or C is not read, so that D's pass
    // over the limit is taken to leave it.
    #[test]
    fn the_merges_are_read_for_a_test_red_for_its_time_until_one_reads_it_within_the_limit() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut found = work_of(80);
        says(&mut found, 1, "main at CUR");
        timed_check(&mut found, 5, "1", ("K", "A"), (true, 300, true));
        let merges: Vec<Work> = [(260, "P1", 20), (150, "P2", 30), (260, "CUR", 40)]
            .iter()
            .map(|(millis, head, at)| merged_in(*millis, head, *at))
            .collect();
        let with = |only: &[usize]| {
            let mut members = vec![member(1, &found, &block, false)];
            members.extend(only.iter().map(|&n| member(n as u64 + 2, &merges[n], &block, true)));
            red_of(&members)
        };
        assert_eq!(with(&[0, 1, 2]), None);
        // Without the merge that read it within the limit, the test is red still on the head main has: what D read is no
        // end of it.
        assert_eq!(over_limit_of(with(&[0, 2])), Some(Some(300)));
    }

    // A test red for its time came to fail where the reading that judged it was, and nowhere that a pass over the limit
    // after it says; it is red, so it has a head it came to fail after: none, as no reading before it passed. Fails where
    // the latest reading on the head, a pass, says it did not come to fail.
    #[test]
    fn a_test_red_for_its_time_came_to_fail_at_the_head_that_judged_it() {
        let block = BlockId(MAIN_BLOCK.to_string());
        let mut work = work_of(30);
        says(&mut work, 1, "main at A");
        timed_check(&mut work, 5, "1", ("C", "A"), (true, 300, true));
        timed_check(&mut work, 10, "2", ("D", "A"), (true, 260, false));
        let came = came_of_project(&[member(1, &work, &block, false)], Some(LIMIT));
        assert_eq!(
            came,
            [Came {
                failing: Failing::Test {
                    unit: "unit".to_string(),
                    name: "t".to_string(),
                },
                passed: None,
                failed: "A".to_string(),
            }]
        );
    }
}
