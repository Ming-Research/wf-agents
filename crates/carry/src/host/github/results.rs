//! What a run of a project's workflow reports of its tests, read from the JUnit XML files of the artifact the project's
//! declaration names (`ci.fast.results`, `ci.full.results`): each test it reported, with what became of it, how long
//! it took and what it said, and each unit it did not build; and what became of each test an agent named. The workflow
//! and the engine hold to these conventions:
//!
//! - The results are JUnit XML: the artifact holds one or more files ending in `.xml`. Each `testsuite` is a unit (a
//!   test binary, a test file), named by its `name`; each `testcase` in it is a test, named by its `name`. A testcase
//!   with a `failure` or an `error` element in it failed; one with a `skipped` element and neither of those did not
//!   run; any other passed. Its `time` is in seconds. What a test that failed said is the text of its failure element
//!   (or its message) and, after it, its `system-err`; the element's `type` is the kind of its failure. A testcase in a
//!   testsuite inside another is of the innermost one.
//! - A direct command prints one such document. The suite `checks` gives one case per named check.
//!   Its root properties must echo `wf.call` and `wf.commit`. The count of files left is required as `wf.deferred`.
//! - A test a fast workflow will not run is written as skipped, the reason as the `skipped` element's message, which is
//!   said to the one who asked; never as a failure, which says the code was judged.
//!   The check before a merge gives its fast runs no budget, so that a workflow can run for it what it refuses an agent
//!   for its time; one that skips it there as well is answered too: see `GitHub::again`.
//! - A unit that was not built, so that none of its tests could run, is a `testsuite` with no `testcase` and an
//!   `error` element, whose text (or, when it has none, its `message`) says why.
//! - Where the same commit fails such a unit again however often it runs, as where the compiler or a proof refuses the
//!   code, the `error` element says so with `type="recurs"`, and the engine does not run it again on the commit. A
//!   failure that may not repeat (a timeout, a memory limit, a download or a setup fault) never says it.
//! - A test's name is the `name` its results give it, and the one string an agent asks for it by and the project's fast
//!   workflow takes to run it: the engine treats it as it is, and decides nothing by its parts.
//! - The files of a job are told apart from those of another by the job's name, as GitHub gives it: a file at the top
//!   of the artifact is named `<job>.xml`, and a job that writes more than one file puts them in a directory named by
//!   the job. The full workflows and the fast workflow alike hold to it. A job that runs tests writes its files whatever
//!   became of them, and says a step of its own that failed beside its tests as a testsuite of the job's name with an
//!   error naming the step, as a unit not built is said.
//! - A job on a machine of the host's, not a self-hosted runner the project's declaration names, says what machine it
//!   ran on in its file: the root element holds `<properties><property name="machine" value="..."/></properties>`, the
//!   value naming the machine's model and its image, so that a change of either is a machine of another name. Every
//!   test of the file is of that machine; a file with none says none.
//! - A runner that is asked for a name no test of its sources has may say the nearest names it has, so that the one who
//!   asked is told: the root element's properties hold, for each such name, a `<property name="unfound" value="...">`
//!   with the name as its value, and after it a `<property name="near" value="...">` for each of up to three tests of
//!   the sources, with its name as its value. An `unfound` with no `near` after it says the runner looked and holds
//!   nothing close; a `near` before any `unfound` refuses the file. The properties of the files of a run are read
//!   together ([`Run::unfound`]).
//! - A fast run given a budget for its tests (`ci.fast.budget_input`) says a test it stopped as the budget ran out
//!   as an error whose message begins [`STOPPED`], and a test it did not start, the budget used up, as skipped with a
//!   message that begins [`NOT_STARTED`]; a failure with the same message is read as an error. Neither passed or
//!   failed: the budget, not the test, ended it.
//! - A file of the artifact whose name ends in [`NIGHT_FILES`] lists tests the project runs in its whole check on main and, before a
//!   merge, only where a change touches what they read, one to a line: a test as its unit, a tab and its name; a unit
//!   alone, as a line that holds no tab, names every test of it. The check before a merge does not judge the time of
//!   such a test as it judges a test new to the project, since where a change touches the tests of such a group and
//!   adds one, it takes the time it takes ([`Night`]).

use std::collections::{BTreeMap, btree_map::Entry};

use work::timed::Status;

use super::api::{Artifact, File};

/// How the message of a test's error begins where the fast run stopped it as its budget ran out.
pub const STOPPED: &str = "stopped: the fast check's time ran out";

/// How the message of a skipped test begins where the fast run did not start it, its budget used up.
pub const NOT_STARTED: &str = "not run: the fast check's time was used up";

/// The end of the name of a file of the artifact that lists tests the project runs in its whole check on main.
pub const NIGHT_FILES: &str = "nightly-tests.txt";

/// The tests the files of an artifact that list the project's nightly tests name ([`NIGHT_FILES`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Night {
    /// The units all of whose tests are named.
    pub units: std::collections::BTreeSet<String>,
    /// The tests named singly, each as its unit and its name.
    pub tests: std::collections::BTreeSet<(String, String)>,
}

impl Night {
    /// Whether the test of this unit and this name is named.
    pub fn has(&self, unit: &str, name: &str) -> bool {
        self.units.contains(unit) || self.tests.contains(&(unit.to_string(), name.to_string()))
    }

    /// What a file of nightly tests names, one to a line: a unit, or a unit and a name after a tab. A line of white space
    /// alone is no test. Added to what is named already.
    fn add(&mut self, text: &str) {
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            match line.split_once('\t') {
                Some((unit, name)) => {
                    self.tests.insert((unit.to_string(), name.to_string()));
                }
                None => {
                    self.units.insert(line.to_string());
                }
            }
        }
    }
}

/// A test as a run reported it: the unit it is in (a test binary, a test file) and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reported {
    pub unit: String,
    pub name: String,
}

impl Reported {
    /// The test as a reader of its unit sees it: its unit and its name, joined by a space.
    #[cfg(test)]
    pub fn whole(&self) -> String {
        format!("{} {}", self.unit, self.name)
    }
}

/// What became of a test in a run, as its results say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    Skipped,
    /// Stopped as the fast run's budget ran out ([`STOPPED`]).
    Stopped,
    /// Not started, the fast run's budget used up ([`NOT_STARTED`]).
    NotStarted,
}

impl Outcome {
    /// How a result gives it.
    #[cfg(test)]
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Passed => "passed",
            Outcome::Failed => "failed",
            Outcome::Skipped => "skipped",
            Outcome::Stopped => "stopped",
            Outcome::NotStarted => "not started",
        }
    }
}

/// A test a run reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub test: Reported,
    /// The job that reported it, as the path of its file gives it ([`job_of`]).
    pub job: String,
    pub outcome: Outcome,
    /// The element that says it did not pass (`failure` or `error`), for a test that failed.
    pub ended: Option<String>,
    /// What that element calls the kind of its failure (its `type`, as nextest's `test timeout` or vitest's
    /// `AssertionError`), for a test that failed and where it says one.
    pub kind: Option<String>,
    /// What a test that failed said: the text of that element, or else its message, and after it what the test wrote on
    /// its standard error unless the text holds that whole; where it has neither, what the test wrote on its standard
    /// error or output. Of a skipped test, why its element says it did not run (its message, or else its text).
    pub said: Option<String>,
    /// How long it took, in seconds, as the results give it.
    pub time: Option<String>,
    /// How long it took, in milliseconds: none where the results give no time.
    pub millis: Option<u64>,
    /// The machine its file says it ran on; none where the file says none.
    pub machine: Option<String>,
}

/// A unit a run did not build, so that none of its tests ran: its name, the job that reported it as its file gives it
/// ([`job_of`]), and the first line of why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unbuilt {
    pub unit: String,
    pub job: String,
    pub why: String,
    /// Whether the results say the same commit fails this unit again (`type="recurs"`).
    pub recurs: bool,
}

/// What a run reported: every test, in the order its files hold them, every unit it did not build, and each job that
/// reported a file of its own, as the paths of its files give them ([`job_of`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    /// Files above the change left for the full build, when the command gives a count.
    pub deferred: Option<u64>,
    pub cases: Vec<Case>,
    pub unbuilt: Vec<Unbuilt>,
    pub reported: Vec<String>,
    /// The tests the artifact says the project runs in its whole check on main, from the files that list them.
    pub night: Night,
    /// The names a runner says no test of its sources has, each with the names of the tests it says are the nearest
    /// (none where it holds nothing close), from the properties of the root elements of the files. Two runners that say
    /// the same name are read as one; a name a runner says none of its sources has may be a test of another runner.
    pub unfound: std::collections::BTreeMap<String, Vec<String>>,
}

/// The job that reported a file, by its path in the artifact: where the file is in a directory, the directory's name, the first part of its path;
/// else the file's name without `.xml`.
pub fn job_of(path: &str) -> &str {
    match path.split_once('/') {
        Some((directory, _)) => directory,
        // default: a name with no `.xml` is kept whole.
        None => path.strip_suffix(".xml").unwrap_or(path),
    }
}

/// The parent directory and file name within an artifact. A file at its root has an empty parent.
fn directory_and_name(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some(parts) => parts,
        None => ("", path),
    }
}

/// Whether the files of an artifact hold a `.xml` file, which [`read`] takes as JUnit.
pub fn holds_xml(files: &[(String, Vec<u8>)]) -> bool {
    files.iter().any(|(path, _)| path.ends_with(".xml"))
}

/// Adds to a run the nightly lists its files hold, each as [`read`] reads them.
fn add_nightly_lists(files: &[(String, Vec<u8>)], run: &mut Run) -> Result<(), String> {
    for (path, bytes) in files.iter().filter(|(p, _)| p.ends_with(NIGHT_FILES)) {
        let text = std::str::from_utf8(bytes).map_err(|e| format!("{path} is not UTF-8: {e}"))?;
        run.night.add(text);
    }
    Ok(())
}

/// What the files of a run that names no test say, where the run holds no `.xml` file: no test result, as none is due,
/// and the nightly lists the files hold, as [`read`] reads them. Fails as [`read`] does where a list is not text.
pub fn read_unnamed(files: &[(String, Vec<u8>)]) -> Result<Run, String> {
    let mut run = Run::default();
    add_nightly_lists(files, &mut run)?;
    Ok(run)
}

/// Reads the files of a run's artifact, each as its path in the artifact and its bytes: every file whose path ends in
/// `.xml`, and every file that lists the project's nightly tests ([`NIGHT_FILES`]), the others left alone. Fails, saying
/// which file and why, when one is not JUnit XML the engine reads, or a list is not text, or when there is no JUnit
/// file: a test of a file that cannot be read may be any of those named, so none is read as passed.
pub fn read(files: &[(String, Vec<u8>)]) -> Result<Run, String> {
    read_files(files, None)
}

pub(super) fn direct(document: Vec<u8>, call: &str, commit: &str) -> Result<Run, String> {
    read_files(&[("direct.xml".into(), document)], Some((call, commit)))
}

fn read_files(files: &[(String, Vec<u8>)], direct: Option<(&str, &str)>) -> Result<Run, String> {
    let mut run = Run::default();
    let any = holds_xml(files);
    add_nightly_lists(files, &mut run)?;
    for (path, bytes) in files.iter().filter(|(p, _)| p.ends_with(".xml")) {
        let job = job_of(path);
        if !run.reported.iter().any(|j| j == job) {
            run.reported.push(job.to_string());
        }
        let text = std::str::from_utf8(bytes).map_err(|e| format!("{path} is not UTF-8: {e}"))?;
        let doc = roxmltree::Document::parse(text).map_err(|e| format!("{path} is not XML the engine reads: {e}"))?;
        let root = doc.root_element();
        if !(root.has_tag_name("testsuites") || root.has_tag_name("testsuite")) {
            return Err(format!(
                "{path} is not JUnit: its root element is <{}>, not <testsuites> or <testsuite>",
                root.tag_name().name()
            ));
        }
        if let Some((call, commit)) = direct {
            let required = |name: &str| {
                let mut found = root
                    .children()
                    .filter(|p| p.has_tag_name("properties"))
                    .flat_map(|p| p.children())
                    .filter(|p| p.has_tag_name("property") && p.attribute("name") == Some(name));
                let value = found
                    .next()
                    .and_then(|p| p.attribute("value"))
                    .ok_or_else(|| format!("direct result has no {name}"))?;
                if found.next().is_some() {
                    return Err(format!("direct result repeats {name}"));
                }
                Ok(value)
            };
            for (key, expected) in [("wf.call", call), ("wf.commit", commit)] {
                if required(key)? != expected {
                    return Err(format!("direct result has the wrong {key}"));
                }
            }
            run.deferred = Some(
                required("wf.deferred")?
                    .parse()
                    .map_err(|_| "wf.deferred must be a file count")?,
            );
        }
        let machine = (root.children().find(|c| c.has_tag_name("properties")))
            .and_then(|properties| {
                (properties.children()).find(|c| c.has_tag_name("property") && c.attribute("name") == Some("machine"))
            })
            .and_then(|property| property.attribute("value"))
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let mut asked: Option<&str> = None;
        let properties = (root.children().find(|c| c.has_tag_name("properties"))).into_iter();
        for property in properties
            .flat_map(|p| p.children())
            .filter(|c| c.has_tag_name("property"))
        {
            let Some(kind @ ("unfound" | "near")) = property.attribute("name") else {
                continue;
            };
            let Some(value) = property.attribute("value").map(str::trim).filter(|v| !v.is_empty()) else {
                return Err(format!("{path}: a property `{kind}` has no value"));
            };
            match kind {
                "unfound" => {
                    run.unfound.entry(value.to_string()).or_default();
                    asked = Some(value);
                }
                _ => {
                    let Some(of) = asked else {
                        return Err(format!(
                            "{path}: the property `near` {value} comes before any property `unfound` to be near to"
                        ));
                    };
                    let near = run.unfound.entry(of.to_string()).or_default();
                    if !near.iter().any(|n| n == value) {
                        near.push(value.to_string());
                    }
                }
            }
        }
        for case in root.descendants().filter(|n| n.has_tag_name("testcase")) {
            // A testcase that names no test may be a failed one: no test is read as passed for it.
            let Some(name) = case.attribute("name") else {
                return Err(format!("{path} holds a testcase with no name"));
            };
            // A testcase is of the innermost testsuite it is in.
            let unit = case
                .ancestors()
                .find(|a| a.has_tag_name("testsuite"))
                .and_then(|s| s.attribute("name"))
                .ok_or_else(|| format!("{path}: the testcase {name} is in no testsuite"))?;
            let child = |tag: &str| case.children().find(|c| c.has_tag_name(tag));
            let failed = child("failure").or_else(|| child("error"));
            let text = |node: roxmltree::Node| -> String {
                (node.descendants().filter(|n| n.is_text()).filter_map(|n| n.text())).collect()
            };
            // What an element says begins its message, or else its text.
            let begins = |node: roxmltree::Node, with: &str| {
                // default: a node with no `message` attribute is judged by its text.
                let said = node.attribute("message").map_or_else(|| text(node), str::to_string);
                said.trim_start().starts_with(with)
            };
            let outcome = match (&failed, child("skipped")) {
                (Some(f), _) if begins(*f, STOPPED) => Outcome::Stopped,
                (Some(_), _) => Outcome::Failed,
                (None, Some(s)) if begins(s, NOT_STARTED) => Outcome::NotStarted,
                (None, Some(_)) => Outcome::Skipped,
                (None, None) => Outcome::Passed,
            };
            let said = failed.and_then(|f| {
                let own = Some(text(f)).filter(|t| !t.trim().is_empty());
                let message = f.attribute("message").map(str::to_string);
                let written = |tag: &str| child(tag).map(text).filter(|t| !t.trim().is_empty());
                match (own.or(message), written("system-err")) {
                    // What the test wrote on its standard error beside what its failure says: the failure's words
                    // first, since a result too long is cut in its middle, and the standard error only where the
                    // failure's words do not hold it whole.
                    (Some(said), Some(err)) if said.contains(err.trim()) => Some(said),
                    (Some(said), Some(err)) => Some(format!("{}\n{}", said.trim_end(), err.trim_start_matches('\n'))),
                    (Some(said), None) => Some(said),
                    (None, err) => err.or_else(|| written("system-out")),
                }
            });
            // Why a skipped test did not run, where its element says: its message, or else its text.
            let why_skipped = (child("skipped").filter(|_| outcome == Outcome::Skipped))
                .and_then(|skipped| {
                    let message = skipped.attribute("message").map(str::to_string);
                    message.or_else(|| Some(text(skipped)))
                })
                .filter(|why| !why.trim().is_empty());
            let said = said.or(why_skipped);
            let kind = failed
                .and_then(|f| f.attribute("type"))
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string);
            let millis = match case.attribute("time") {
                Some(time) => {
                    work::timed::millis_of(time).map_err(|why| format!("{path}: the time of the test {name}: {why}"))?
                }
                None => None,
            };
            run.cases.push(Case {
                test: Reported {
                    unit: unit.to_string(),
                    name: name.to_string(),
                },
                job: job.to_string(),
                outcome,
                ended: failed.map(|f| f.tag_name().name().to_string()),
                kind,
                said,
                time: case.attribute("time").map(str::to_string),
                millis,
                machine: machine.clone(),
            });
        }
        // A unit not built is a testsuite with no testcase in it, and an error of its own.
        for suite in root.descendants().filter(|n| n.has_tag_name("testsuite")) {
            if suite.descendants().any(|n| n.has_tag_name("testcase")) {
                continue;
            }
            let Some(error) = suite.children().find(|c| c.has_tag_name("error")) else {
                continue;
            };
            let text: String = error
                .descendants()
                .filter(|n| n.is_text())
                .filter_map(|n| n.text())
                .collect();
            let why = first_line(&text)
                .or_else(|| error.attribute("message").and_then(first_line))
                // default: an error with neither text nor message says nothing of why, and is still counted as not
                // built.
                .unwrap_or_default();
            run.unbuilt.push(Unbuilt {
                // default: a suite with no name is told with an empty unit, and the suite is still said not built.
                unit: suite.attribute("name").unwrap_or_default().to_string(),
                job: job.to_string(),
                why: why.to_string(),
                recurs: error.attribute("type").map(str::trim) == Some("recurs"),
            });
        }
    }
    if !any {
        return Err("it holds no JUnit file (no file ending in .xml)".to_string());
    }
    Ok(run)
}

/// The end of the name of a file of the artifact that holds the seconds each step of a command took.
pub const SECONDS_FILES: &str = ".seconds.csv";

/// The header of a file of seconds: what each row says.
const SECONDS_HEADER: [&str; 4] = ["command", "step", "unit", "seconds"];

/// The header of a file of seconds a nightly run reports, whose every row says the commit of main it was measured at.
const COMMIT_SECONDS_HEADER: [&str; 5] = ["commit", "command", "step", "unit", "seconds"];

/// The end of the name of a file of the artifact that holds how each step a project's command took ended, beside its
/// file of seconds: a step that ran to its end with exit 0 is `ok`, one that stopped or exited otherwise is `failed`.
pub const STATUS_FILES: &str = ".status.csv";

/// The header of a file of statuses: what each row says.
const STATUS_HEADER: [&str; 4] = ["command", "step", "unit", "status"];

/// The header of a file of statuses a nightly run reports, whose every row says the commit of main it was measured at.
const COMMIT_STATUS_HEADER: [&str; 5] = ["commit", "command", "step", "unit", "status"];

/// The end of the name of a file of the artifact that holds the budget of each step a project's command gives one: the
/// seconds a step may take, which the engine compares with the seconds the step took.
pub const BUDGET_FILES: &str = ".budgets.csv";

/// The header of a file of budgets: what each row says.
const BUDGET_HEADER: [&str; 4] = ["command", "step", "unit", "budget"];

/// What a command reports of one step it took: the job that reported it, as the path of its file gives it
/// ([`job_of`]), the command, the step, the unit it worked on (empty for a step that has none) and the seconds, in
/// milliseconds; for a nightly run, the commit of main the row was measured at, which a fast run's rows do not have;
/// and, where a file of budgets gives the same command, step and unit one ([`BUDGET_FILES`]), its budget in
/// milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seconds {
    pub job: String,
    /// The directory of the timing file within its artifact. The artifact root has an empty directory name.
    pub directory: String,
    pub commit: Option<String>,
    pub command: String,
    pub step: String,
    pub unit: String,
    pub millis: u64,
    pub budget: Option<u64>,
    /// The machine, once the fast workflow reader has matched the step to its job.
    pub machine: Option<String>,
    /// What the project's file of statuses says of how the step ended, where it has a row for the step.
    pub status: Option<Status>,
}

/// One row of a file of budgets: the file it is in, the command, the step, the unit, and the budget in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    pub file: String,
    pub command: String,
    pub step: String,
    pub unit: String,
    pub millis: u64,
}

/// What the files of an artifact say of the steps a run's commands took: each step, with its budget where a file of
/// budgets gives one, and each row of the files of budgets that no step of the run matches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Steps {
    pub artifacts: Vec<ArtifactSteps>,
    pub unmatched: Vec<Budget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactSteps {
    pub name: String,
    pub steps: Vec<Seconds>,
    /// What each job directory's machine file says, or why that report could not be used.
    pub machines: BTreeMap<String, Result<String, String>>,
}

/// The steps the files of an artifact that hold seconds ([`SECONDS_FILES`]) report, as a fast run's commands do: each
/// file is CSV with the header `command,step,unit,seconds`, a row for each step. Each file that holds budgets
/// ([`BUDGET_FILES`]) is CSV with the header `command,step,unit,budget`, the budget in seconds, a row for each step it
/// budgets; a step takes the budget of the row with its command, step and unit, wherever in the run's artifacts the file is,
/// and a row no step matches is given beside the steps. Fails, saying the file and the line, at the first file that is
/// not so, and gives nothing of the others: a file that cannot be read is no steps read as none.
pub fn seconds(artifacts: &[Artifact]) -> Result<Steps, String> {
    let mut timed = Vec::new();
    for artifact in artifacts {
        let mut steps = read_seconds(&artifact.files, false)?;
        join_statuses(&mut steps, read_statuses(&artifact.files, false)?)?;
        if !steps.is_empty() {
            timed.push(ArtifactSteps {
                name: artifact.name.clone(),
                steps,
                machines: read_machines(&artifact.files),
            });
        }
    }
    let mut unmatched = Vec::new();
    for budget in read_budgets(artifacts.iter().flat_map(|artifact| &artifact.files))? {
        let mut matched = false;
        for step in timed
            .iter_mut()
            .flat_map(|artifact| &mut artifact.steps)
            .filter(|step| step.command == budget.command && step.step == budget.step && step.unit == budget.unit)
        {
            step.budget = Some(budget.millis);
            matched = true;
        }
        if !matched {
            unmatched.push(budget);
        }
    }
    Ok(Steps {
        artifacts: timed,
        unmatched,
    })
}

const MACHINE_HEADER: [&str; 5] = ["cpu", "architecture", "vcpus", "image", "version"];

/// An optional machine report, or its error, applies to timing files in the same directory. The seconds and budgets
/// are read even when a machine report is unusable.
fn read_machines(files: &[(String, Vec<u8>)]) -> BTreeMap<String, Result<String, String>> {
    let mut machines = BTreeMap::new();
    for (path, bytes) in files {
        let (directory, name) = directory_and_name(path);
        if directory.is_empty() || name != "machine.csv" {
            continue;
        }
        match machines.entry(directory.to_string()) {
            Entry::Vacant(place) => {
                place.insert(read_machine(bytes).map_err(|why| format!("{path}: {why}")));
            }
            Entry::Occupied(mut place) => {
                *place.get_mut() = Err("more than one machine.csv was uploaded".to_string());
            }
        }
    }
    machines
}

fn read_machine(bytes: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(bytes).map_err(|why| format!("the file is not UTF-8: {why}"))?;
    let mut lines = text.lines();
    let header = lines.next().ok_or("the file has no header")?;
    if super::metrics::values(header)? != MACHINE_HEADER {
        return Err(format!("the header must be {}", MACHINE_HEADER.join(",")));
    }
    let row = lines.next().ok_or("the file has no machine row")?;
    if lines.next().is_some() {
        return Err("the file has more than one machine row".to_string());
    }
    let row = <[String; 5]>::try_from(super::metrics::values(row)?)
        .map_err(|row| format!("the row has {} fields, expected 5", row.len()))?;
    let [cpu, architecture, vcpus, image, version] = row.each_ref().map(|field| field.trim());
    for (name, value) in MACHINE_HEADER
        .into_iter()
        .zip([cpu, architecture, vcpus, image, version])
    {
        if value.is_empty() {
            return Err(format!("{name} is empty"));
        }
        // The last four fields are single tokens so their boundaries in the machine key are unambiguous.
        if value.chars().any(char::is_control) || (name != "cpu" && value.chars().any(char::is_whitespace)) {
            return Err(format!("{name} has invalid whitespace or control characters"));
        }
    }
    let vcpus = vcpus
        .parse::<std::num::NonZeroU32>()
        .map_err(|_| "vcpus is not a positive whole number")?;
    Ok(format!("{cpu} ({architecture}, {vcpus} vCPUs), {image} {version}"))
}

/// The steps the files of a nightly run's artifact that hold seconds report, each file as CSV with the header
/// `commit,command,step,unit,seconds`: a row for each step of each commit of main measured, the commit named on the
/// row. Fails as [`seconds`] does, and at a row that names no commit.
pub fn seconds_of_commits(files: &[(String, Vec<u8>)]) -> Result<Vec<Seconds>, String> {
    let mut steps = read_seconds(files, true)?;
    join_statuses(&mut steps, read_statuses(files, true)?)?;
    Ok(steps)
}

/// One row of a file of statuses: the file and the line it is on, the directory of the file within its artifact, the
/// commit it is of for a nightly run, the command, the step and the unit, and how the step ended.
struct StatusRow {
    file: String,
    line: usize,
    directory: String,
    commit: Option<String>,
    command: String,
    step: String,
    unit: String,
    status: Status,
}

/// The rows of the files of an artifact that hold statuses ([`STATUS_FILES`]), in the order of the files. Fails, saying
/// the file and the line, at a file with another header, a row of another width, a status that is neither `ok` nor
/// `failed`, a row with no commit in a nightly run's file, and a step that is given a status twice.
fn read_statuses(files: &[(String, Vec<u8>)], of_commits: bool) -> Result<Vec<StatusRow>, String> {
    let expected: &[&str] = if of_commits {
        &COMMIT_STATUS_HEADER
    } else {
        &STATUS_HEADER
    };
    let mut out: Vec<StatusRow> = Vec::new();
    for (path, bytes) in files.iter().filter(|(p, _)| p.ends_with(STATUS_FILES)) {
        let (directory, _) = directory_and_name(path);
        let text = std::str::from_utf8(bytes).map_err(|e| format!("{path} is not UTF-8: {e}"))?;
        let mut lines = text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty());
        let header = match lines.next() {
            Some((_, line)) => super::metrics::values(line).map_err(|why| format!("{path}, line 1: {why}"))?,
            None => return Err(format!("{path} is empty: it has no header line")),
        };
        if header != expected {
            return Err(format!(
                "{path}: its header is {:?}, not {:?}",
                header.join(","),
                expected.join(",")
            ));
        }
        for (at, line) in lines {
            let number = at + 1;
            let mut row = super::metrics::values(line).map_err(|why| format!("{path}, line {number}: {why}"))?;
            if row.len() != expected.len() {
                return Err(format!(
                    "{path}, line {number}: {} values, and the header names {} columns",
                    row.len(),
                    expected.len()
                ));
            }
            let commit = if of_commits { Some(row.remove(0)) } else { None };
            if commit.as_deref().is_some_and(|commit| commit.trim().is_empty()) {
                return Err(format!("{path}, line {number}: the row names no commit"));
            }
            let [command, step, unit, word] = <[String; 4]>::try_from(row).map_err(|row| {
                format!(
                    "{path}, line {number}: {} values, and the header names 4 columns",
                    row.len()
                )
            })?;
            let status = Status::named(&word)
                .ok_or_else(|| format!("{path}, line {number}: the status {word:?} is neither ok nor failed"))?;
            if let Some(given) = out.iter().find(|row| {
                row.directory == directory
                    && row.commit == commit
                    && row.command == command
                    && row.step == step
                    && row.unit == unit
            }) {
                return Err(format!(
                    "{path}, line {number}: the step {step:?} of {command:?} for the unit {unit:?} has a status already, in {}, line {}",
                    given.file, given.line
                ));
            }
            out.push(StatusRow {
                file: path.clone(),
                line: number,
                directory: directory.to_string(),
                commit,
                command,
                step,
                unit,
                status,
            });
        }
    }
    Ok(out)
}

/// Gives each step the status the row of the same directory, commit, command, step and unit says. A row that says `ok`
/// and matches no step is refused: a step that ended well has seconds, so the file of statuses and the file of seconds
/// disagree on the name of a step or its unit. A row that says `failed` and matches none is not a fault: a step that
/// stopped may have stopped before its time was taken, and the job's own result says the run failed; it joins nothing.
fn join_statuses(steps: &mut [Seconds], statuses: Vec<StatusRow>) -> Result<(), String> {
    for row in statuses {
        let mut matched = false;
        for step in steps.iter_mut().filter(|step| {
            step.directory == row.directory
                && step.commit == row.commit
                && step.command == row.command
                && step.step == row.step
                && step.unit == row.unit
        }) {
            step.status = Some(row.status);
            matched = true;
        }
        if !matched && row.status == Status::Ok {
            return Err(format!(
                "{}, line {}: the step {:?} of {:?} for the unit {:?} is said to have ended well, and no file of seconds beside it has it",
                row.file, row.line, row.step, row.command, row.unit
            ));
        }
    }
    Ok(())
}

fn read_seconds(files: &[(String, Vec<u8>)], of_commits: bool) -> Result<Vec<Seconds>, String> {
    let expected: &[&str] = if of_commits {
        &COMMIT_SECONDS_HEADER
    } else {
        &SECONDS_HEADER
    };
    let mut out = Vec::new();
    for (path, bytes) in files.iter().filter(|(p, _)| p.ends_with(SECONDS_FILES)) {
        let job = job_of(path);
        let (directory, _) = directory_and_name(path);
        let text = std::str::from_utf8(bytes).map_err(|e| format!("{path} is not UTF-8: {e}"))?;
        let mut lines = text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty());
        let header = match lines.next() {
            Some((_, line)) => super::metrics::values(line).map_err(|why| format!("{path}, line 1: {why}"))?,
            None => return Err(format!("{path} is empty: it has no header line")),
        };
        if header != expected {
            return Err(format!(
                "{path}: its header is {:?}, not {:?}",
                header.join(","),
                expected.join(",")
            ));
        }
        for (at, line) in lines {
            let number = at + 1;
            let mut row = super::metrics::values(line).map_err(|why| format!("{path}, line {number}: {why}"))?;
            if row.len() != expected.len() {
                return Err(format!(
                    "{path}, line {number}: {} values, and the header names {} columns",
                    row.len(),
                    expected.len()
                ));
            }
            let commit = if of_commits { Some(row.remove(0)) } else { None };
            if commit.as_deref().is_some_and(|commit| commit.trim().is_empty()) {
                return Err(format!("{path}, line {number}: the row names no commit"));
            }
            let [command, step, unit, seconds] = <[String; 4]>::try_from(row).map_err(|row| {
                format!(
                    "{path}, line {number}: {} values, and the header names 4 columns",
                    row.len()
                )
            })?;
            let millis = work::timed::millis_of(&seconds)
                .map_err(|why| format!("{path}, line {number}: the seconds: {why}"))?
                .ok_or_else(|| format!("{path}, line {number}: the seconds are empty"))?;
            out.push(Seconds {
                job: job.to_string(),
                directory: directory.to_string(),
                commit,
                command,
                step,
                unit,
                millis,
                budget: None,
                machine: None,
                status: None,
            });
        }
    }
    Ok(out)
}

/// The rows of the files of an artifact that hold budgets ([`BUDGET_FILES`]), in the order of the files. Fails, saying
/// the file and the line, at a file with another header, a row of another width, a budget that is empty or no number
/// of seconds, or a step that is given a budget twice.
fn read_budgets<'a>(files: impl Iterator<Item = &'a File>) -> Result<Vec<Budget>, String> {
    let mut out: Vec<Budget> = Vec::new();
    // The line of each row of `out` in its file.
    let mut lines_of: Vec<usize> = Vec::new();
    for (path, bytes) in files.filter(|(p, _)| p.ends_with(BUDGET_FILES)) {
        let text = std::str::from_utf8(bytes).map_err(|e| format!("{path} is not UTF-8: {e}"))?;
        let mut lines = text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty());
        let header = match lines.next() {
            Some((_, line)) => super::metrics::values(line).map_err(|why| format!("{path}, line 1: {why}"))?,
            None => return Err(format!("{path} is empty: it has no header line")),
        };
        if header != BUDGET_HEADER {
            return Err(format!(
                "{path}: its header is {:?}, not {:?}",
                header.join(","),
                BUDGET_HEADER.join(",")
            ));
        }
        for (at, line) in lines {
            let number = at + 1;
            let row = super::metrics::values(line).map_err(|why| format!("{path}, line {number}: {why}"))?;
            let [command, step, unit, budget] = <[String; 4]>::try_from(row).map_err(|row| {
                format!(
                    "{path}, line {number}: {} values, and the header names {} columns",
                    row.len(),
                    BUDGET_HEADER.len()
                )
            })?;
            let millis = work::timed::millis_of(&budget)
                .map_err(|why| format!("{path}, line {number}: the budget: {why}"))?
                .ok_or_else(|| format!("{path}, line {number}: the budget is empty"))?;
            let given = out
                .iter()
                .position(|row| row.command == command && row.step == step && row.unit == unit);
            if let Some(given) = given {
                return Err(format!(
                    "{path}, line {number}: the step {step:?} of {command:?} for the unit {unit:?} has a budget already, in {}, line {}",
                    out[given].file, lines_of[given]
                ));
            }
            out.push(Budget {
                file: path.clone(),
                command,
                step,
                unit,
                millis,
            });
            lines_of.push(number);
        }
    }
    Ok(out)
}

/// The first line of a text that holds more than white space, trimmed.
fn first_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|l| !l.is_empty())
}

/// What became of a test an agent named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    Passed,
    Failed,
    /// Each test it names was skipped.
    Skipped,
    /// A test it names was stopped as the fast run's budget ran out, and none failed.
    Stopped,
    /// A test it names was not started, the fast run's budget used up, and none failed or was stopped.
    NotStarted,
    /// No test of the run has the name, and the run built every unit.
    NotRun,
    /// No test of the run has the name, and the run did not build some unit, which the engine cannot tell the test is
    /// not in.
    NotBuilt,
}

/// What became of one test an agent named: the tests it names, each with its own result, and what they come to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub named: &'a str,
    pub matched: Vec<&'a Case>,
    pub became: Became,
}

/// What became of each test named, from what the run reported. A name names the tests whose name it is, as it is,
/// trimmed. It is failed when any test it names failed; else stopped when one was stopped by the budget, else not
/// started when one was not started for it, since what the budget kept from running is not known to pass; skipped when
/// each was, and passed otherwise.
pub fn rows<'a>(tests: &'a [String], run: &'a Run) -> Vec<Row<'a>> {
    (tests.iter())
        .map(|named| {
            let matched: Vec<&Case> = (run.cases.iter()).filter(|c| c.test.name == named.trim()).collect();
            let any = |outcome: Outcome| matched.iter().any(|c| c.outcome == outcome);
            let became = match () {
                // A name a runner found in none of its sources is in no unit, built or not.
                () if matched.is_empty() && run.unfound.contains_key(named.trim()) => Became::NotRun,
                () if matched.is_empty() && !run.unbuilt.is_empty() => Became::NotBuilt,
                () if matched.is_empty() => Became::NotRun,
                () if any(Outcome::Failed) => Became::Failed,
                () if any(Outcome::Stopped) => Became::Stopped,
                () if any(Outcome::NotStarted) => Became::NotStarted,
                () if any(Outcome::Passed) => Became::Passed,
                () => Became::Skipped,
            };
            Row { named, matched, became }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::api::Taken;
    use super::*;

    fn file(path: &str, xml: &str) -> (String, Vec<u8>) {
        (path.to_string(), xml.as_bytes().to_vec())
    }

    fn names(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    /// Results as a Rust test runner and a page's test runner write them, in two files, the second with a unit that
    /// was not built; and a file that is no JUnit, which is left alone.
    fn two_files() -> Vec<(String, Vec<u8>)> {
        vec![
            file(
                "rust/junit.xml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="ci" tests="5" failures="1" errors="1">
  <testsuite name="engine::e2e" tests="3">
    <testcase name="a_row" classname="engine::e2e" time="0.731"/>
    <testcase name="a_row_into_the_asking_part" classname="engine::e2e" time="0.734">
      <failure type="test failure">thread 'a_row_into_the_asking_part' panicked</failure>
      <system-out>out</system-out>
    </testcase>
    <testcase name="flaky_one" classname="engine::e2e" time="1.5">
      <flakyFailure type="test failure">failed once</flakyFailure>
    </testcase>
  </testsuite>
  <testsuite name="engine" tests="2">
    <testcase name="tools::tests::a_row" classname="engine" time="0.002">
      <error message="timed out"/>
    </testcase>
    <testcase name="tools::tests::later" classname="engine"><skipped/></testcase>
  </testsuite>
</testsuites>"#,
            ),
            file(
                "page/junit.xml",
                r#"<testsuites>
  <testsuite name="src/page.test.ts">
    <testcase name="a page &gt; shows the owner&apos;s list" time="0.01"/>
  </testsuite>
  <testsuite name="db::rounds">
    <error message="build failed"><![CDATA[
error[E0599]: no method named `rounds_mark` found
  --> crates/db/tests/rounds.rs:12:5
]]></error>
  </testsuite>
</testsuites>"#,
            ),
            file("rust/notes.txt", "not XML at all <"),
        ]
    }

    // Each test of each file is read with its unit, its name, its result and its time; a failure or an error is a
    // failure, by the element's name; a test that failed once and then passed passed; a skipped test did not run; and a
    // testsuite with no testcase and an error is a unit not built, with the first line of its error.
    #[test]
    fn a_run_s_junit_files_give_each_test_and_each_unit_not_built() {
        let run = read(&two_files()).unwrap();
        let got: Vec<(String, &str, Option<&str>, Option<&str>)> = run
            .cases
            .iter()
            .map(|c| {
                (
                    c.test.whole(),
                    c.outcome.as_str(),
                    c.ended.as_deref(),
                    c.time.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("engine::e2e a_row".to_string(), "passed", None, Some("0.731")),
                (
                    "engine::e2e a_row_into_the_asking_part".to_string(),
                    "failed",
                    Some("failure"),
                    Some("0.734")
                ),
                ("engine::e2e flaky_one".to_string(), "passed", None, Some("1.5")),
                (
                    "engine tools::tests::a_row".to_string(),
                    "failed",
                    Some("error"),
                    Some("0.002")
                ),
                ("engine tools::tests::later".to_string(), "skipped", None, None),
                (
                    "src/page.test.ts a page > shows the owner's list".to_string(),
                    "passed",
                    None,
                    Some("0.01")
                ),
            ]
        );
        assert_eq!(
            run.unbuilt,
            [Unbuilt {
                unit: "db::rounds".to_string(),
                job: "page".to_string(),
                why: "error[E0599]: no method named `rounds_mark` found".to_string(),
                recurs: false,
            }]
        );
    }

    // A test's time is read in milliseconds from its `time`; a test with none has none; a time that is no number refuses
    // the file, saying the file and the test.
    #[test]
    fn a_tests_time_in_milliseconds_is_read_and_a_time_that_is_no_number_refuses_the_file() {
        let one = |attributes: &str| {
            let xml =
                format!(r#"<testsuites><testsuite name="u"><testcase name="a"{attributes}/></testsuite></testsuites>"#);
            read(&[file("test.xml", &xml)])
        };
        assert_eq!(one(r#" time="4.887""#).unwrap().cases[0].millis, Some(4887));
        assert_eq!(one("").unwrap().cases[0].millis, None);
        let Err(refused) = one(r#" time="soon""#) else {
            panic!("a time that is no number is refused");
        };
        assert!(
            refused.contains("test.xml") && refused.contains("the time of the test a"),
            "{refused}"
        );
    }

    // A testcase that names no test, or that no named testsuite holds, is no test read as passed: the file is refused,
    // saying which.
    #[test]
    fn a_testcase_with_no_name_or_in_no_named_testsuite_refuses_the_file() {
        let nameless =
            r#"<testsuites><testsuite name="u"><testcase classname="c"><failure/></testcase></testsuite></testsuites>"#;
        let Err(refused) = read(&[file("a.xml", nameless)]) else {
            panic!("a testcase with no name is refused");
        };
        assert!(refused.contains("a.xml") && refused.contains("no name"), "{refused}");
        let unplaced = r#"<testsuites><testsuite><testcase name="t"/></testsuite></testsuites>"#;
        let Err(refused) = read(&[file("b.xml", unplaced)]) else {
            panic!("a testcase in no named testsuite is refused");
        };
        assert!(
            refused.contains("b.xml") && refused.contains("the testcase t"),
            "{refused}"
        );
    }

    // A file is of the job its name or its directory's name gives: a file at the top of the artifact by its name without
    // `.xml`, and a file in a directory by the directory's name, whatever the file is called.
    #[test]
    fn a_file_is_of_the_job_its_name_or_its_directorys_name_gives() {
        assert_eq!(job_of("page tests.xml"), "page tests");
        assert_eq!(job_of("test.xml"), "test");
        assert_eq!(job_of("test/rust-1.xml"), "test");
        assert_eq!(job_of("test/more/rust.xml"), "test");
        assert_eq!(job_of("page tests/page.xml"), "page tests");
    }

    // Each test is of the job its file is of, and each job that reported a file is said once, in the order of the
    // files; a unit not built is of the job its file is of as well.
    #[test]
    fn each_test_and_each_unit_not_built_is_of_the_job_its_file_is_of() {
        let xml = |name: &str| {
            format!(r#"<testsuites><testsuite name="u"><testcase name="{name}"/></testsuite></testsuites>"#)
        };
        let gone = r#"<testsuites><testsuite name="g"><error message="could not compile"/></testsuite></testsuites>"#;
        let files = [
            file("page.xml", &xml("a")),
            file("test 1 of 3.xml", &xml("b")),
            file("test/rust-1.xml", &xml("c")),
            file("test/rust-2.xml", &xml("d")),
            file("test/rust-unbuilt.xml", gone),
        ];
        let run = read(&files).unwrap();
        let jobs: Vec<(&str, &str)> = (run.cases.iter())
            .map(|c| (c.test.name.as_str(), c.job.as_str()))
            .collect();
        assert_eq!(
            jobs,
            [("a", "page"), ("b", "test 1 of 3"), ("c", "test"), ("d", "test")]
        );
        assert_eq!(run.reported, ["page", "test 1 of 3", "test"]);
        let unbuilt: Vec<(&str, &str)> = (run.unbuilt.iter())
            .map(|u| (u.unit.as_str(), u.job.as_str()))
            .collect();
        assert_eq!(unbuilt, [("g", "test")]);
    }

    // A testcase is of the innermost testsuite it is in, and an outer testsuite that holds testcases only in inner
    // ones is no unit not built; an error with no text gives its message.
    #[test]
    fn nested_testsuites_give_each_test_its_innermost_unit() {
        let xml = r#"<testsuite name="outer">
  <testsuite name="inner"><testcase name="t"/></testsuite>
  <testcase name="u"/>
  <testsuite name="gone"><error message="could not compile&#10;more"/></testsuite>
</testsuite>"#;
        let run = read(&[file("a.xml", xml)]).unwrap();
        let units: Vec<String> = run.cases.iter().map(|c| c.test.whole()).collect();
        assert_eq!(units, ["inner t", "outer u"]);
        assert_eq!(
            run.unbuilt,
            [Unbuilt {
                unit: "gone".to_string(),
                job: "a".to_string(),
                why: "could not compile".to_string(),
                recurs: false,
            }]
        );
    }

    // A unit not built whose error says `type="recurs"` fails the same commit again; any other says nothing of it.
    #[test]
    fn a_unit_not_built_says_whether_it_recurs() {
        let xml = r#"<testsuites><testsuite name="proof"><error type="recurs">Type mismatch</error></testsuite>
<testsuite name="tools"><error type="setup">no toolchain</error></testsuite></testsuites>"#;
        let run = read(&[file("a.xml", xml)]).unwrap();
        let recurs: Vec<(&str, bool)> = (run.unbuilt.iter())
            .map(|unit| (unit.unit.as_str(), unit.recurs))
            .collect();
        assert_eq!(recurs, [("proof", true), ("tools", false)]);
    }

    // A file of the artifact that lists the project's nightly tests names each as a unit and a name after a tab, and a unit
    // alone as every test of it; it is read from any path that ends so, beside the JUnit, which it is no part of, and a file
    // that is not text is refused as a JUnit that is not XML is. A test it does not name is not named.
    #[test]
    fn the_files_that_list_the_nightly_tests_name_each_test_and_each_unit_they_list() {
        let junit = file(
            "a.xml",
            r#"<testsuites><testsuite name="u"><testcase name="t" time="1"/></testsuite></testsuites>"#,
        );
        let run = read(&[
            junit.clone(),
            file(
                "rust-nightly-tests.txt",
                "binary::a\tslow_one\nbinary::a\tslow two\n\n  \n",
            ),
            file("deep/page-nightly-tests.txt", "src/console/console.browser.test.tsx\n"),
        ])
        .unwrap();
        assert!(run.night.has("binary::a", "slow_one"));
        assert!(run.night.has("binary::a", "slow two"), "a name holds a space");
        assert!(!run.night.has("binary::a", "quick"), "only the tests it lists");
        assert!(!run.night.has("binary::b", "slow_one"), "a test is of its unit");
        assert!(
            run.night.has("src/console/console.browser.test.tsx", "any > name"),
            "a unit alone names all of it"
        );
        assert_eq!(run.cases.len(), 1, "a list holds no test of the run");
        let none = read(std::slice::from_ref(&junit)).unwrap();
        assert_eq!(none.night, Night::default(), "no list names no test");
        let broken = read(&[junit, ("nightly-tests.txt".to_string(), vec![0xff, 0xfe])]);
        assert!(broken.unwrap_err().contains("nightly-tests.txt is not UTF-8"));
    }

    // A run that names no test uploads no `.xml` file, but a list of the nightly tests its artifact holds is still read,
    // as a run with a JUnit file reads it: no test result is due, and the list is kept. Without a list, the read is empty.
    #[test]
    fn a_run_that_names_no_test_keeps_the_nightly_lists_its_files_hold() {
        let list = file("rust-nightly-tests.txt", "binary::a\tslow_one\n");
        let files = std::slice::from_ref(&list);
        assert!(!holds_xml(files));
        let run = read_unnamed(files).unwrap();
        assert!(run.night.has("binary::a", "slow_one"), "the list is kept");
        assert!(run.cases.is_empty(), "no test is due, so none is read");
        assert!(
            read(files).unwrap_err().contains("no JUnit file"),
            "a read that wants JUnit still says it is missing"
        );
        assert_eq!(read_unnamed(&[]).unwrap().night, Night::default(), "no files, no list");
        let broken = read_unnamed(&[("nightly-tests.txt".to_string(), vec![0xff, 0xfe])]);
        assert!(broken.unwrap_err().contains("nightly-tests.txt is not UTF-8"));
    }

    // Retries as nextest's JUnit documentation writes them (nexte.st/docs/machine-readable/junit): a test that failed on
    // every try has its last failure as `failure` and each earlier one as `rerunFailure`, and failed; one that failed
    // and then passed has only `flakyFailure` or `flakyError` elements, and passed; one marked to fail when flaky has
    // `failure` beside them, and failed. The same with `error` and `rerunError`.
    #[test]
    fn a_test_that_failed_on_every_try_failed_and_one_that_passed_on_a_retry_passed() {
        let xml = r#"<testsuites><testsuite name="u">
  <testcase name="always" time="0.3">
    <failure type="test failure">last</failure>
    <rerunFailure type="test failure">first</rerunFailure>
    <rerunFailure type="test failure">second</rerunFailure>
  </testcase>
  <testcase name="rerun_first" time="0.3">
    <rerunFailure type="test failure">first</rerunFailure>
    <failure type="test failure">last</failure>
  </testcase>
  <testcase name="crashed"><error type="test abort"/><rerunError type="test abort"/></testcase>
  <testcase name="flaky">
    <flakyFailure type="test failure">once</flakyFailure>
    <flakyFailure type="test failure">twice</flakyFailure>
  </testcase>
  <testcase name="flaky_error"><flakyError type="test abort"/></testcase>
  <testcase name="flaky_fail"><failure type="flaky"/><flakyFailure type="test failure"/></testcase>
</testsuite></testsuites>"#;
        let run = read(&[file("junit.xml", xml)]).unwrap();
        let got: Vec<(&str, &str, Option<&str>)> = run
            .cases
            .iter()
            .map(|c| (c.test.name.as_str(), c.outcome.as_str(), c.ended.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("always", "failed", Some("failure")),
                ("rerun_first", "failed", Some("failure")),
                ("crashed", "failed", Some("error")),
                ("flaky", "passed", None),
                ("flaky_error", "passed", None),
                ("flaky_fail", "failed", Some("failure")),
            ]
        );
        assert!(run.unbuilt.is_empty(), "{:?}", run.unbuilt);
    }

    // A file that is not XML, not UTF-8 or not JUnit makes the whole run unread, saying which file; an artifact with no
    // JUnit file is unread too, so that a test of a file that cannot be read is never taken for passed.
    #[test]
    fn a_file_that_cannot_be_read_leaves_the_run_unread() {
        let good = file(
            "a.xml",
            "<testsuites><testsuite name=\"u\"><testcase name=\"t\"/></testsuite></testsuites>",
        );
        for (bad, says) in [
            (
                file("b.xml", "<testsuites><testsuite>"),
                "b.xml is not XML the engine reads",
            ),
            (("c.xml".to_string(), vec![0xff, 0xfe]), "c.xml is not UTF-8"),
            (
                file("d.xml", "<report><testcase name=\"t\"/></report>"),
                "d.xml is not JUnit",
            ),
            (
                file("e.xml", "<!DOCTYPE x [<!ENTITY a \"b\">]><testsuites/>"),
                "e.xml is not XML the engine reads",
            ),
        ] {
            let why = read(&[good.clone(), bad]).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        assert!(read(&[file("notes.txt", "x")]).unwrap_err().contains("no JUnit file"));
        assert!(read(&[]).is_err());
    }

    // Each name is given the tests whose name it is, as it is, and a result from theirs: `a_row` is the passing `a_row` of
    // the e2e binary only, never the failing `a_row_into_the_asking_part` nor the unit test whose name ends so; a
    // name of tests all skipped is skipped; one that is no test's name is not built while a unit was not built, and
    // not run otherwise.
    #[test]
    fn each_name_is_given_the_tests_whose_name_it_is_and_their_result() {
        let run = read(&two_files()).unwrap();
        let named = names(&[
            "a_row",
            "tools::tests::a_row",
            "a page > shows the owner's list",
            "tools::tests::later",
            "missing",
            "  flaky_one ",
        ]);
        let got = rows(&named, &run);
        let became: Vec<Became> = got.iter().map(|r| r.became).collect();
        assert_eq!(
            became,
            [
                Became::Passed,
                Became::Failed,
                Became::Passed,
                Became::Skipped,
                Became::NotBuilt,
                Became::Passed
            ]
        );
        let matched: Vec<String> = got[0].matched.iter().map(|c| c.test.whole()).collect();
        assert_eq!(matched, ["engine::e2e a_row"]);
        let built = Run {
            unbuilt: Vec::new(),
            ..run.clone()
        };
        assert_eq!(rows(&named[4..5], &built)[0].became, Became::NotRun);
    }

    // What a failed test said is the text of its failure, or its message, or what it wrote.
    #[test]
    fn a_failed_test_is_read_with_what_it_said() {
        let xml = r#"<testsuites><testsuite name="u">
  <testcase name="text"><failure message="short">thread 'text' panicked at a.rs:1:2</failure></testcase>
  <testcase name="message"><failure message="expected 1 to be 2" type="AssertionError"/></testcase>
  <testcase name="written"><error type="test abort"/><system-err>killed by signal 9</system-err></testcase>
  <testcase name="passed"><system-out>fine</system-out></testcase>
</testsuite></testsuites>"#;
        let run = read(&[file("junit.xml", xml)]).unwrap();
        let said: Vec<Option<&str>> = run.cases.iter().map(|c| c.said.as_deref()).collect();
        assert_eq!(
            said,
            [
                Some("thread 'text' panicked at a.rs:1:2"),
                Some("expected 1 to be 2"),
                Some("killed by signal 9"),
                None
            ]
        );
    }

    // What a failed test wrote on its standard error is said after what its failure says, where the failure's words do
    // not hold it whole, so that the message of a thread, a task or a stack overflow that nextest's short description
    // leaves out is not lost; the failure's words are first, and never left out. The shapes are what nextest wrote on
    // a real run for a panic in a spawned thread, a panic in a task and a stack overflow.
    #[test]
    fn a_failed_test_is_read_with_its_failure_and_then_what_it_wrote_on_its_standard_error() {
        let xml = r#"<testsuites><testsuite name="u">
  <testcase name="thread"><failure type="test failure with exit code 101">thread 'thread' panicked at a.rs:5:23:
called `Result::unwrap()` on an `Err` value: Any { .. }</failure><system-err>
thread '&lt;unnamed&gt;' panicked at a.rs:4:44:
the thread's own message

thread 'thread' panicked at a.rs:5:23:
called `Result::unwrap()` on an `Err` value: Any { .. }
</system-err></testcase>
  <testcase name="overflow"><failure type="test abort">process aborted with signal 6 (SIGABRT)</failure><system-err>
thread 'overflow' has overflowed its stack
fatal runtime error: stack overflow, aborting
</system-err></testcase>
  <testcase name="inside"><failure>a.rs:1: boom, and then more</failure><system-err>boom</system-err></testcase>
  <testcase name="message"><failure message="short"/><system-err>long
</system-err></testcase>
</testsuite></testsuites>"#;
        let run = read(&[file("junit.xml", xml)]).unwrap();
        let said: Vec<Option<&str>> = run.cases.iter().map(|c| c.said.as_deref()).collect();
        assert_eq!(
            said,
            [
                Some(
                    "thread 'thread' panicked at a.rs:5:23:\ncalled `Result::unwrap()` on an `Err` value: Any { .. }\n\
                     thread '<unnamed>' panicked at a.rs:4:44:\nthe thread's own message\n\n\
                     thread 'thread' panicked at a.rs:5:23:\ncalled `Result::unwrap()` on an `Err` value: Any { .. }\n"
                ),
                Some(
                    "process aborted with signal 6 (SIGABRT)\n\
                     thread 'overflow' has overflowed its stack\nfatal runtime error: stack overflow, aborting\n"
                ),
                Some("a.rs:1: boom, and then more"),
                Some("short\nlong\n"),
            ]
        );
    }

    // A failed test is said with the kind its results call its failure, as the element's `type` says it, and none
    // where it says none; the engine decides nothing by it, and a test the time limit stopped is still a failure.
    #[test]
    fn a_failed_test_is_read_with_the_kind_its_results_call_its_failure() {
        let xml = r#"<testsuites><testsuite name="u">
  <testcase name="stopped" time="60"><failure type="test timeout"/><system-err></system-err></testcase>
  <testcase name="abort"><error type=" test abort "/></testcase>
  <testcase name="class"><failure message="expected 1 to be 2" type="AssertionError"/></testcase>
  <testcase name="none"><failure message="no"/></testcase>
  <testcase name="blank"><failure type=" "/></testcase>
  <testcase name="passed"/>
</testsuite></testsuites>"#;
        let run = read(&[file("junit.xml", xml)]).unwrap();
        let got: Vec<(Outcome, Option<&str>)> = run.cases.iter().map(|c| (c.outcome, c.kind.as_deref())).collect();
        assert_eq!(
            got,
            [
                (Outcome::Failed, Some("test timeout")),
                (Outcome::Failed, Some("test abort")),
                (Outcome::Failed, Some("AssertionError")),
                (Outcome::Failed, None),
                (Outcome::Failed, None),
                (Outcome::Passed, None),
            ]
        );
        assert_eq!(run.cases[0].said, None, "a test that said nothing says nothing");
    }

    // The files wf-agents' own fast CI uploaded on a run where a test file did not compile and a page test failed ,
    // cut to a few testcases each: nextest's JUnit of the units that compiled, the units not built, and vitest's JUnit.
    // Each name, as an agent writes it, is given the result of its own test.
    #[test]
    fn the_results_wf_agents_fast_ci_uploads_give_each_name_its_test() {
        let rust = r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="3" skipped="0" failures="0" errors="0" uuid="82d63cd6-f1b8-414b-9c31-77acf0a1f9be" timestamp="2026-11-03T19:43:21.068+00:00" time="4.895">
    <testsuite name="config::title_width" tests="1" skipped="0" errors="0" failures="0">
        <testcase name="each_character_is_counted_as_its_east_asian_width_class_says" classname="config::title_width" timestamp="2026-11-03T19:43:21.069+00:00" time="0.006"/>
    </testsuite>
    <testsuite name="config" tests="1" skipped="0" errors="0" failures="0">
        <testcase name="tests::a_project_merges_onto_what_it_extends" classname="config" timestamp="2026-11-03T19:43:21.069+00:00" time="0.006"/>
    </testsuite>
    <testsuite name="engine::e2e" tests="1" skipped="0" errors="0" failures="0">
        <testcase name="building_a_message_writes_nothing" classname="engine::e2e" timestamp="2026-11-03T19:43:21.075+00:00" time="4.887"/>
    </testsuite>
</testsuites>"#;
        let unbuilt = r#"<testsuites>
  <testsuite name="config::probe_broken" tests="0" errors="1">
    <error message="not built">error[E0308]: mismatched types
 --&gt; crates/config/tests/probe_broken.rs:5:18
  |
5 |     let n: u32 = &quot;not a number&quot;;
  |            ---   ^^^^^^^^^^^^^^ expected `u32`, found `&amp;str`
</error>
  </testsuite>
</testsuites>"#;
        let page = r#"<?xml version="1.0" encoding="UTF-8" ?>
<testsuites name="vitest tests" tests="4" failures="1" errors="0" time="0.038510988">
    <testsuite name="src/probe.test.ts" timestamp="2026-11-03T19:43:31.574Z" hostname="runnervm48cm3" tests="1" failures="1" errors="0" skipped="0" time="0.010965329">
        <testcase classname="src/probe.test.ts" name="the probe &gt; fails on purpose in the probe" time="0.009069242">
            <failure message="expected 1 to be 2 // Object.is equality" type="AssertionError">
AssertionError: expected 1 to be 2 // Object.is equality
 ❯ src/probe.test.ts:6:15
            </failure>
        </testcase>
    </testsuite>
    <testsuite name="src/side.test.tsx" timestamp="2026-11-03T19:43:31.577Z" hostname="runnervm48cm3" tests="1" failures="0" errors="0" skipped="0" time="0.021864793">
        <testcase classname="src/side.test.tsx" name="the head of the one-to-one with an architect &gt; shows each hold with its source, its reason and a Release, and the owner&apos;s Hold new starts while they hold none" time="0.02">
        </testcase>
    </testsuite>
    <testsuite name="src/system.test.ts" timestamp="2026-11-03T19:43:31.579Z" hostname="runnervm48cm3" tests="2" failures="0" errors="0" skipped="1" time="0.005680866">
        <testcase classname="src/system.test.ts" name="the System view &gt; asks for the weeks of its period in the owner’s time zone" time="0">
            <skipped/>
        </testcase>
        <testcase classname="src/system.test.ts" name="the System view &gt; sums the weeks and the merges" time="0.003816229">
        </testcase>
    </testsuite>
</testsuites>"#;
        let run = read(&[
            file("page.xml", page),
            file("rust-1.xml", rust),
            file("unbuilt.xml", unbuilt),
        ])
        .unwrap();
        let named = names(&[
            "each_character_is_counted_as_its_east_asian_width_class_says",
            "tests::a_project_merges_onto_what_it_extends",
            "building_a_message_writes_nothing",
            "the System view > sums the weeks and the merges",
            "the probe > fails on purpose in the probe",
            "the System view > asks for the weeks of its period in the owner’s time zone",
            "a_probe_that_does_not_compile",
            "sums the weeks and the merges",
        ]);
        let got = rows(&named, &run);
        let became: Vec<Became> = got.iter().map(|r| r.became).collect();
        assert_eq!(
            became,
            [
                Became::Passed,
                Became::Passed,
                Became::Passed,
                Became::Passed,
                Became::Failed,
                Became::Skipped,
                Became::NotBuilt,
                Became::NotBuilt,
            ]
        );
        assert_eq!(got[2].matched[0].time.as_deref(), Some("4.887"));
        assert_eq!(got[4].matched[0].ended.as_deref(), Some("failure"));
        assert_eq!(run.unbuilt[0].unit, "config::probe_broken");
    }

    // A test that the units of a run each report, in a testsuite of its own: each is read with its unit and its time, in
    // the order of the file, and a name asked for has every one of them. Milliseconds alone.
    #[test]
    fn a_test_reported_by_several_units_is_read_with_each_unit_and_in_the_order_written() {
        let xml = r#"<testsuites>
  <testsuite name="one"><testcase name="a_row" time="0.50"/><testcase name="a_row" time="0.52"/></testsuite>
  <testsuite name="two"><testcase name="a_row" time="0.40"/></testsuite>
  <testsuite name="three"><testcase name="a_row" time="0.51"/></testsuite>
  <testsuite name="one"><testcase name="other" time="1.00"/></testsuite>
</testsuites>"#;
        let run = read(&[file("tests.xml", xml)]).unwrap();
        let named = names(&["a_row", "missing"]);
        let got = rows(&named, &run);
        let timed: Vec<(&str, Option<&str>)> = got[0]
            .matched
            .iter()
            .map(|c| (c.test.unit.as_str(), c.time.as_deref()))
            .collect();
        assert_eq!(
            timed,
            [
                ("one", Some("0.50")),
                ("one", Some("0.52")),
                ("two", Some("0.40")),
                ("three", Some("0.51")),
            ]
        );
        assert_eq!(got[0].became, Became::Passed);
        assert_eq!(got[1].became, Became::NotRun);
        assert_eq!(run.reported, ["tests"]);
    }

    // A fast run's budget says what it stopped and what it did not start by the messages the interface fixes: an
    // error or a failure whose message begins with the stop, a skip whose message begins with the not-started; any
    // other error fails, any other skip is skipped, and the words only count at the start.
    #[test]
    fn a_test_stopped_or_not_started_by_the_budget_is_read_apart_from_one_that_failed_or_was_skipped() {
        let xml = r#"<testsuites><testsuite name="u">
  <testcase name="stopped" time="59.9"><error message="stopped: the fast check's time ran out after 600 s"/></testcase>
  <testcase name="stopped_failure"><failure>stopped: the fast check's time ran out</failure></testcase>
  <testcase name="not_started"><skipped message="not run: the fast check's time was used up"/></testcase>
  <testcase name="failed"><error message="timed out: stopped: the fast check's time ran out"/></testcase>
  <testcase name="skipped"><skipped message="ignored"/></testcase>
  <testcase name="passed" time="1"/>
</testsuite></testsuites>"#;
        let run = read(&[file("t.xml", xml)]).unwrap();
        let got: Vec<(&str, Outcome)> = (run.cases.iter()).map(|c| (c.test.name.as_str(), c.outcome)).collect();
        assert_eq!(
            got,
            [
                ("stopped", Outcome::Stopped),
                ("stopped_failure", Outcome::Stopped),
                ("not_started", Outcome::NotStarted),
                ("failed", Outcome::Failed),
                ("skipped", Outcome::Skipped),
                ("passed", Outcome::Passed),
            ]
        );
        assert_eq!(
            run.cases[0].millis,
            Some(59_900),
            "a stopped test keeps the time it ran"
        );
    }

    // A name whose tests the budget ended is neither passed nor failed: failed where one of its tests failed, else
    // stopped where one was stopped, else not started where one was not started, before any that passed.
    #[test]
    fn a_name_is_stopped_or_not_started_where_the_budget_ended_a_test_of_it_and_none_failed() {
        let case = |name: &str, unit: &str, outcome: Outcome| Case {
            test: Reported {
                unit: unit.to_string(),
                name: name.to_string(),
            },
            job: "test".to_string(),
            outcome,
            ended: None,
            kind: None,
            said: None,
            time: None,
            millis: None,
            machine: None,
        };
        let run = Run {
            cases: vec![
                case("a", "u1", Outcome::Stopped),
                case("a", "u2", Outcome::Passed),
                case("b", "u1", Outcome::NotStarted),
                case("b", "u2", Outcome::Passed),
                case("c", "u1", Outcome::Stopped),
                case("c", "u2", Outcome::Failed),
                case("d", "u1", Outcome::Stopped),
                case("d", "u2", Outcome::NotStarted),
                case("e", "u1", Outcome::NotStarted),
            ],
            ..Run::default()
        };
        let named = names(&["a", "b", "c", "d", "e"]);
        let became: Vec<Became> = rows(&named, &run).iter().map(|r| r.became).collect();
        assert_eq!(
            became,
            [
                Became::Stopped,
                Became::NotStarted,
                Became::Failed,
                Became::Stopped,
                Became::NotStarted
            ]
        );
    }

    // Reference: the convention in this file's header: the machine a file says it ran on is the value of its root's
    // property `machine`, and each test of that file is of it; a file with no such property, or an empty one, says none.
    // Fails where the machine is read from another place, or given to the tests of another file, or an empty one is
    // kept as a machine.
    #[test]
    fn the_machine_a_file_says_it_ran_on_is_the_machine_of_each_test_of_that_file_and_none_where_it_says_none() {
        let hosted = r#"<testsuites><properties><property name="machine" value=" AMD EPYC 7763, ubuntu-24.04 20261101.1 "/></properties>
<testsuite name="u"><testcase name="a" time="0.5"/></testsuite></testsuites>"#;
        let silent = r#"<testsuites><testsuite name="u"><testcase name="b" time="0.5"/></testsuite></testsuites>"#;
        let empty = r#"<testsuites><properties><property name="machine" value=" "/><property name="other" value="x"/></properties>
<testsuite name="u"><testcase name="c" time="0.5"/></testsuite></testsuites>"#;
        let other = r#"<testsuites><properties><property name="other" value="x"/></properties>
<testsuite name="u"><testcase name="d" time="0.5"/></testsuite></testsuites>"#;
        let run = read(&[
            file("hosted.xml", hosted),
            file("silent.xml", silent),
            file("empty.xml", empty),
            file("other.xml", other),
        ])
        .unwrap();
        let got: Vec<(&str, &str, Option<&str>)> = (run.cases.iter())
            .map(|c| (c.test.name.as_str(), c.job.as_str(), c.machine.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("a", "hosted", Some("AMD EPYC 7763, ubuntu-24.04 20261101.1")),
                ("b", "silent", None),
                ("c", "empty", None),
                ("d", "other", None),
            ]
        );
    }

    // Reference: the convention in this file's header: a runner says, in its root element's properties, each name no test of
    // its sources has as `unfound` and after it each of up to three nearest tests as `near`; the files of a run are read
    // together. Fails where the names are taken from a file's test suites, or one file's names replace another's, or a
    // `near` is given to the name before it, or the order of the names is lost, or `machine` is no longer read beside them.
    #[test]
    fn the_names_no_test_has_are_read_with_their_nearest_tests_from_the_root_properties_of_every_file() {
        let rust = r#"<testsuites><properties>
  <property name="unfound" value="runouts::a"/>
  <property name="near" value="driver::runouts::a"/>
  <property name="near" value="driver::runouts::a2"/>
  <property name="unfound" value="gone::b"/>
  <property name="unfound" value="shared"/>
  <property name="near" value="x::shared"/>
</properties></testsuites>"#;
        let page = r#"<testsuites><properties>
  <property name="unfound" value="shared"/>
  <property name="near" value="a &gt; shared"/>
  <property name="near" value="x::shared"/>
  <property name="unfound" value="a page &gt; row"/>
</properties></testsuites>"#;
        let tests = r#"<testsuites><properties><property name="machine" value="m"/><property name="other" value="x"/></properties>
<testsuite name="u"><testcase name="t"/></testsuite></testsuites>"#;
        let run = read(&[
            file("test/page-not-found.xml", page),
            file("test/rust-not-found.xml", rust),
            file("test/rust.xml", tests),
        ])
        .unwrap();
        let said: Vec<(&str, Vec<&str>)> = (run.unfound.iter())
            .map(|(name, near)| (name.as_str(), near.iter().map(String::as_str).collect()))
            .collect();
        assert_eq!(
            said,
            [
                ("a page > row", vec![]),
                ("gone::b", vec![]),
                ("runouts::a", vec!["driver::runouts::a", "driver::runouts::a2"]),
                ("shared", vec!["a > shared", "x::shared"]),
            ]
        );
        assert_eq!(run.cases[0].machine.as_deref(), Some("m"));
        assert!(read(&[file("test/rust.xml", tests)]).unwrap().unfound.is_empty());
    }

    // Reference: the header's convention: a `near` before any `unfound` refuses the file, and so does a name with no value.
    #[test]
    fn a_near_test_before_any_name_or_a_name_with_no_value_refuses_the_file() {
        let before = r#"<testsuites><properties><property name="near" value="a::b"/></properties></testsuites>"#;
        let Err(refused) = read(&[file("test/rust-not-found.xml", before)]) else {
            panic!("a near name before any name is refused");
        };
        assert!(
            refused.contains("test/rust-not-found.xml") && refused.contains("a::b") && refused.contains("near"),
            "{refused}"
        );
        let empty = r#"<testsuites><properties><property name="unfound" value=" "/></properties></testsuites>"#;
        let Err(refused) = read(&[file("test/page-not-found.xml", empty)]) else {
            panic!("a name with no value is refused");
        };
        assert!(
            refused.contains("test/page-not-found.xml") && refused.contains("unfound"),
            "{refused}"
        );
    }

    // Reference: the header's convention that a name a runner found in none of its sources is in no unit: a unit not built
    // does not make it a test that may be in the unit. Fails where it is told as not built, and where the other name beside
    // it, which no runner said, is told as not run.
    #[test]
    fn a_name_a_runner_found_in_no_source_is_not_run_beside_a_unit_not_built() {
        let unbuilt = r#"<testsuites><testsuite name="db::rounds" tests="0" errors="1"><error message="not built">error[E0599]</error></testsuite></testsuites>"#;
        let said = r#"<testsuites><properties><property name="unfound" value="runouts::a"/></properties></testsuites>"#;
        let run = read(&[
            file("test/rust-unbuilt.xml", unbuilt),
            file("test/rust-not-found.xml", said),
        ])
        .unwrap();
        let named = names(&["runouts::a", " runouts::a ", "elsewhere::b"]);
        let became: Vec<Became> = rows(&named, &run).iter().map(|r| r.became).collect();
        assert_eq!(became, [Became::NotRun, Became::NotRun, Became::NotBuilt]);
        assert_eq!(run.unbuilt.len(), 1, "the unit is still said not built");
    }

    fn csv(path: &str, text: &str) -> (String, Vec<u8>) {
        (path.to_string(), text.as_bytes().to_vec())
    }

    fn seconds(files: &[File]) -> Result<Steps, String> {
        super::seconds(&[Artifact {
            name: "test-results".to_string(),
            files: files.to_vec(),
            taken: Taken {
                id: 1,
                created: String::new(),
                copies: 1,
            },
        }])
    }

    // The files of seconds, each in the directory of the job that wrote it, give each row as a step of that job: seconds
    // to the millisecond, a unit that holds a comma quoted, and files that are no files of seconds left alone.
    #[test]
    fn the_files_of_seconds_give_each_step_of_the_job_whose_directory_holds_the_file() {
        let steps = seconds(&[
            csv(
                "test/rust.seconds.csv",
                "command,step,unit,seconds\nrust,cargo,,0.4567\nrust,compiling,\"a, b (tests)\",3\n",
            ),
            csv(
                "lint/lint.seconds.csv",
                "command,step,unit,seconds\nlint,clippy,,12.5\n\n",
            ),
            file("test/rust.xml", "<testsuites/>"),
            csv("test/notes.csv", "not,steps"),
        ])
        .unwrap();
        let steps = &steps.artifacts[0].steps;
        let said: Vec<(&str, &str, &str, &str, u64)> = (steps.iter())
            .map(|s| {
                (
                    s.job.as_str(),
                    s.command.as_str(),
                    s.step.as_str(),
                    s.unit.as_str(),
                    s.millis,
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                ("test", "rust", "cargo", "", 457),
                ("test", "rust", "compiling", "a, b (tests)", 3000),
                ("lint", "lint", "clippy", "", 12_500),
            ]
        );
        assert_eq!(seconds(&[file("test/rust.xml", "<testsuites/>")]), Ok(Steps::default()));
    }

    // A file that gives each step its status, beside the files of seconds, is no file of seconds, budgets, JUnit or machine,
    // and gives each step of the same directory, command, step and unit its status; a step it does not name has none. The
    // seconds and the tests are read as they are read without it.
    #[test]
    fn a_status_file_beside_the_files_of_seconds_gives_each_step_of_the_same_directory_command_step_and_unit_its_status()
     {
        let plain = vec![
            csv(
                "test/rust.seconds.csv",
                "command,step,unit,seconds\nrust,cargo,,0.4\nrust,compiling,a,3\nrust,linking,,2\n",
            ),
            csv("lint/lint.seconds.csv", "command,step,unit,seconds\nrust,cargo,,10\n"),
            file(
                "test/rust.xml",
                r#"<testsuites><testsuite name="u"><testcase name="t" time="0.1"/></testsuite></testsuites>"#,
            ),
        ];
        let mut with = plain.clone();
        with.push(csv(
            "test/rust.status.csv",
            "command,step,unit,status\nrust,cargo,,ok\nrust,compiling,a,failed\nrust,gone,,failed\n",
        ));
        let got = |files: &[File]| -> Vec<(String, String, String, Option<Status>)> {
            (seconds(files).unwrap().artifacts[0].steps.iter())
                .map(|s| (s.job.clone(), s.step.clone(), s.unit.clone(), s.status))
                .collect()
        };
        assert_eq!(
            got(&with),
            [
                ("test", "cargo", "", Some(Status::Ok)),
                ("test", "compiling", "a", Some(Status::Failed)),
                ("test", "linking", "", None),
                ("lint", "cargo", "", None),
            ]
            .map(|(job, step, unit, status)| (job.to_string(), step.to_string(), unit.to_string(), status))
        );
        let unjoined: Vec<_> = got(&plain)
            .into_iter()
            .map(|(job, step, unit, _)| (job, step, unit))
            .collect();
        let joined: Vec<_> = got(&with)
            .into_iter()
            .map(|(job, step, unit, _)| (job, step, unit))
            .collect();
        assert_eq!(joined, unjoined, "the status file adds no step and takes none away");
        assert_eq!(read(&with).map(|run| run.cases.len()), Ok(1));
    }

    // A file of statuses that is not so is refused, with the file and the line: a status that is neither ok nor failed, a
    // row of another length, a step given a status twice, a header that is not the one, an empty file, and a row that says
    // `ok` for a step no file of seconds of the same directory has. A row that says `failed` for such a step is no fault:
    // a step may stop before its time is taken. The files of seconds beside it are not read in part.
    #[test]
    fn a_status_file_that_is_not_so_is_refused_with_its_file_and_its_line() {
        let refused = |text: &str| {
            seconds(&[
                csv("test/rust.seconds.csv", "command,step,unit,seconds\nrust,cargo,,1\n"),
                csv("test/rust.status.csv", text),
            ])
            .unwrap_err()
        };
        let head = "command,step,unit,status\n";
        assert_eq!(
            refused(&format!("{head}rust,cargo,,fine\n")),
            "test/rust.status.csv, line 2: the status \"fine\" is neither ok nor failed"
        );
        assert_eq!(
            refused(&format!("{head}rust,cargo,ok\n")),
            "test/rust.status.csv, line 2: 3 values, and the header names 4 columns"
        );
        assert_eq!(
            refused(&format!("{head}rust,cargo,,ok\nrust,cargo,,failed\n")),
            "test/rust.status.csv, line 3: the step \"cargo\" of \"rust\" for the unit \"\" has a status already, in test/rust.status.csv, line 2"
        );
        assert_eq!(
            refused("step,status\ncargo,ok\n"),
            "test/rust.status.csv: its header is \"step,status\", not \"command,step,unit,status\""
        );
        assert_eq!(refused(""), "test/rust.status.csv is empty: it has no header line");
        assert_eq!(
            refused(&format!("{head}rust,gone,,ok\n")),
            "test/rust.status.csv, line 2: the step \"gone\" of \"rust\" for the unit \"\" is said to have ended well, and no file of seconds beside it has it"
        );
        // The same step in the directory of another job is not the step of the file of seconds beside it.
        let other = seconds(&[
            csv("test/rust.seconds.csv", "command,step,unit,seconds\nrust,cargo,,1\n"),
            csv("other/rust.status.csv", &format!("{head}rust,cargo,,ok\n")),
        ])
        .unwrap_err();
        assert!(other.starts_with("other/rust.status.csv, line 2: the step"), "{other}");
        let stopped = seconds(&[
            csv("test/rust.seconds.csv", "command,step,unit,seconds\nrust,cargo,,1\n"),
            csv("test/rust.status.csv", &format!("{head}rust,gone,,failed\n")),
        ])
        .unwrap();
        assert_eq!(stopped.artifacts[0].steps[0].status, None);
    }

    // A nightly run's file of statuses names the commit on each row, as its file of seconds does, and a status is joined to
    // the row of the same commit.
    #[test]
    fn the_status_file_of_a_nightly_run_gives_each_row_of_a_commit_its_status() {
        let said = seconds_of_commits(&[
            csv(
                "whole-rebuild/whole-rebuild.seconds.csv",
                "commit,command,step,unit,seconds\nc1,whole-rebuild,total,,10\nc2,whole-rebuild,total,,11\n",
            ),
            csv(
                "whole-rebuild/whole-rebuild.status.csv",
                "commit,command,step,unit,status\nc1,whole-rebuild,total,,ok\nc2,whole-rebuild,total,,failed\n",
            ),
        ])
        .unwrap();
        let said: Vec<(&str, Option<Status>)> = said.iter().map(|s| (s.commit.as_deref().unwrap(), s.status)).collect();
        assert_eq!(said, [("c1", Some(Status::Ok)), ("c2", Some(Status::Failed))]);
        let wrong_commit = seconds_of_commits(&[
            csv(
                "whole-rebuild/whole-rebuild.seconds.csv",
                "commit,command,step,unit,seconds\nc1,whole-rebuild,total,,10\n",
            ),
            csv(
                "whole-rebuild/whole-rebuild.status.csv",
                "commit,command,step,unit,status\nc2,whole-rebuild,total,,ok\n",
            ),
        ])
        .unwrap_err();
        assert!(
            wrong_commit.starts_with("whole-rebuild/whole-rebuild.status.csv, line 2: the step"),
            "{wrong_commit}"
        );
    }

    // A file of budgets gives each step of the same command, step and unit its budget, in seconds to the millisecond,
    // wherever in the artifact the file is; a step it does not name has none; and a row that no step matches is given
    // beside the steps, with its file. Fails where a budget is not joined to its step, or a row that matches none is lost.
    #[test]
    fn a_file_of_budgets_gives_each_step_of_the_same_command_step_and_unit_its_budget() {
        let read = seconds(&[
            csv(
                "test/rust.seconds.csv",
                "command,step,unit,seconds\nrust,cargo,,40.5\nrust,compiling,a,3\nrust,linking,,2\n",
            ),
            csv("lint/lint.seconds.csv", "command,step,unit,seconds\nrust,cargo,,10\n"),
            csv(
                "budgets/rust.budgets.csv",
                "command,step,unit,budget\nrust,cargo,,35\nrust,compiling,a,3.5\nrust,gone,,1.25\n",
            ),
        ])
        .unwrap();
        let got: Vec<(&str, &str, &str, Option<u64>)> = (read.artifacts[0].steps.iter())
            .map(|s| (s.job.as_str(), s.step.as_str(), s.unit.as_str(), s.budget))
            .collect();
        assert_eq!(
            got,
            [
                ("test", "cargo", "", Some(35_000)),
                ("test", "compiling", "a", Some(3500)),
                ("test", "linking", "", None),
                ("lint", "cargo", "", Some(35_000)),
            ]
        );
        assert_eq!(
            read.unmatched,
            [Budget {
                file: "budgets/rust.budgets.csv".to_string(),
                command: "rust".to_string(),
                step: "gone".to_string(),
                unit: String::new(),
                millis: 1250,
            }]
        );
    }

    // A file of budgets that is not so is refused, with the file and the line: a number that is none, a negative one, an
    // empty one, a row of another length, a step given a budget twice, a header that is not the one, and an empty file.
    // The files of seconds beside it are still read as they were.
    #[test]
    fn a_file_of_budgets_that_is_not_so_is_refused_with_its_file_and_its_line() {
        let refused = |text: &str| {
            seconds(&[
                csv("test/rust.seconds.csv", "command,step,unit,seconds\nrust,cargo,,1\n"),
                csv("budgets/rust.budgets.csv", text),
            ])
            .unwrap_err()
        };
        let head = "command,step,unit,budget\n";
        let soon = refused(&format!("{head}rust,cargo,,35\nrust,linking,,soon\n"));
        assert!(
            soon.starts_with("budgets/rust.budgets.csv, line 3: the budget: "),
            "{soon}"
        );
        let negative = refused(&format!("{head}rust,cargo,,-1\n"));
        assert!(
            negative.starts_with("budgets/rust.budgets.csv, line 2: the budget: "),
            "{negative}"
        );
        assert_eq!(
            refused(&format!("{head}rust,cargo,,\n")),
            "budgets/rust.budgets.csv, line 2: the budget is empty"
        );
        assert_eq!(
            refused(&format!("{head}rust,cargo,35\n")),
            "budgets/rust.budgets.csv, line 2: 3 values, and the header names 4 columns"
        );
        assert_eq!(
            refused(&format!("{head}rust,cargo,,35\nrust,cargo,,36\n")),
            "budgets/rust.budgets.csv, line 3: the step \"cargo\" of \"rust\" for the unit \"\" has a budget already, in budgets/rust.budgets.csv, line 2"
        );
        assert_eq!(
            refused("step,budget\ncargo,1\n"),
            "budgets/rust.budgets.csv: its header is \"step,budget\", not \"command,step,unit,budget\""
        );
        assert_eq!(refused(""), "budgets/rust.budgets.csv is empty: it has no header line");
        // A file of seconds read without one of budgets has no budget on any step and no row to match.
        let alone = seconds(&[csv(
            "test/rust.seconds.csv",
            "command,step,unit,seconds\nrust,cargo,,1\n",
        )])
        .unwrap();
        assert_eq!((alone.artifacts[0].steps[0].budget, alone.unmatched.len()), (None, 0));
    }

    // A file of seconds that is not so is refused, with the file and the line, and none of the others is read in part: a
    // number that is none, a negative one, a row of another length, a header that is not the one, and an empty file.
    #[test]
    fn a_file_of_seconds_that_is_not_so_is_refused_with_its_file_and_its_line() {
        let refused = |text: &str| {
            seconds(&[
                csv("lint/lint.seconds.csv", "command,step,unit,seconds\nlint,format,,1\n"),
                csv("test/rust.seconds.csv", text),
            ])
            .unwrap_err()
        };
        let head = "command,step,unit,seconds\n";
        let slow = refused(&format!("{head}rust,cargo,,0.5\nrust,linking,,slow\n"));
        assert!(
            slow.starts_with("test/rust.seconds.csv, line 3: the seconds: "),
            "{slow}"
        );
        let negative = refused(&format!("{head}rust,cargo,,-1\n"));
        assert!(
            negative.starts_with("test/rust.seconds.csv, line 2: the seconds: "),
            "{negative}"
        );
        let short = refused(&format!("{head}rust,cargo,0.5\n"));
        assert_eq!(
            short,
            "test/rust.seconds.csv, line 2: 3 values, and the header names 4 columns"
        );
        let empty = refused(&format!("{head}rust,cargo,,\n"));
        assert_eq!(empty, "test/rust.seconds.csv, line 2: the seconds are empty");
        let other = refused("step,seconds\ncargo,1\n");
        assert_eq!(
            other,
            "test/rust.seconds.csv: its header is \"step,seconds\", not \"command,step,unit,seconds\""
        );
        assert_eq!(refused(""), "test/rust.seconds.csv is empty: it has no header line");
    }

    // A nightly run's files of seconds name the commit on each row, and are read only as that: a fast run's file, whose
    // rows name none, is refused by the reading of commits and a file that names commits by the reading of a fast run.
    #[test]
    fn the_files_of_seconds_of_a_nightly_run_name_the_commit_of_each_row_and_the_two_kinds_are_not_taken_for_each_other()
     {
        let said = seconds_of_commits(&[
            csv(
                "whole-rebuild/whole-rebuild.seconds.csv",
                "commit,command,step,unit,seconds\nc1,whole-rebuild,total,,10.5\nc2,whole-rebuild,compiling,\"a, b\",1.25\n",
            ),
            file("whole-rebuild/whole-rebuild.xml", "<testsuites/>"),
        ])
        .unwrap();
        let said: Vec<(&str, &str, &str, &str, &str, u64)> = (said.iter())
            .map(|s| {
                (
                    s.job.as_str(),
                    s.commit.as_deref().unwrap(),
                    s.command.as_str(),
                    s.step.as_str(),
                    s.unit.as_str(),
                    s.millis,
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                ("whole-rebuild", "c1", "whole-rebuild", "total", "", 10_500),
                ("whole-rebuild", "c2", "whole-rebuild", "compiling", "a, b", 1250),
            ]
        );
        let fast = csv("test/rust.seconds.csv", "command,step,unit,seconds\nrust,cargo,,1\n");
        assert_eq!(
            seconds_of_commits(&[fast]).unwrap_err(),
            "test/rust.seconds.csv: its header is \"command,step,unit,seconds\", not \"commit,command,step,unit,seconds\""
        );
        let named = csv(
            "whole-rebuild/whole-rebuild.seconds.csv",
            "commit,command,step,unit,seconds\nc1,whole-rebuild,total,,1\n",
        );
        assert_eq!(
            seconds(&[named]).unwrap_err(),
            "whole-rebuild/whole-rebuild.seconds.csv: its header is \"commit,command,step,unit,seconds\", not \"command,step,unit,seconds\""
        );
        let none = csv(
            "whole-rebuild/whole-rebuild.seconds.csv",
            "commit,command,step,unit,seconds\n,whole-rebuild,total,,1\n",
        );
        assert_eq!(
            seconds_of_commits(&[none]).unwrap_err(),
            "whole-rebuild/whole-rebuild.seconds.csv, line 2: the row names no commit"
        );
        let short = csv(
            "whole-rebuild/whole-rebuild.seconds.csv",
            "commit,command,step,unit,seconds\nc1,whole-rebuild,total,1\n",
        );
        assert_eq!(
            seconds_of_commits(&[short]).unwrap_err(),
            "whole-rebuild/whole-rebuild.seconds.csv, line 2: 4 values, and the header names 5 columns"
        );
    }

    // The rows of the nightly measurement's own run (the trial of 3 December 2026, run 47269765406 of the measure workflow,
    // three commits of main: `crates/carry/tests/fixtures/whole-rebuild.seconds.csv`, the totals and the units of 0.5 s or
    // more of each) are read as the file of a nightly run: every row has its commit, and the three commits come in the
    // order the file has them. Fails where the reading cannot read what the script writes.
    #[test]
    fn the_seconds_the_nightly_script_wrote_in_a_real_run_are_read_by_commit() {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/whole-rebuild.seconds.csv"
        ));
        let said = seconds_of_commits(&[csv("whole-rebuild/whole-rebuild.seconds.csv", text)]).unwrap();
        assert_eq!(said.len(), 15);
        assert!(
            said.iter()
                .all(|s| s.job == "whole-rebuild" && s.command == "whole-rebuild")
        );
        let mut commits: Vec<&str> = said.iter().filter_map(|s| s.commit.as_deref()).collect();
        commits.dedup();
        assert_eq!(
            commits,
            [
                "5ef7f04f220580dd39ebde2f57a12037d802ebbd",
                "001fb04967aabffd432f11ca4d1c8cc8141b5390",
                "7c1543e394a4559e16d93bd0e7e8a4e7e901447c"
            ]
        );
        let total = said.iter().find(|s| s.step == "total").unwrap();
        assert_eq!((total.unit.as_str(), total.millis), ("", 11_508));
        assert!(
            said.iter()
                .any(|s| s.step == "compiling" && s.unit == "carry carry (tests)" && s.millis == 1_771)
        );
        // The reading of a fast run does not take it.
        assert!(seconds(&[csv("whole-rebuild/whole-rebuild.seconds.csv", text)]).is_err());
    }
}
