//! The view of main of the asking work's project: its head, as the engine last told the project's works; whether it is
//! red, green or not known, green only where the latest reading on that head of each test, check and full workflow
//! passed; when red, what fails on the head, where each failure came in, as the merges main took after the last head it
//! passed on up to the first head it failed on, and the works that wait for main; then each nightly workflow the project
//! declares, with its latest run, its result and what failed in it. What the engine does not know is said as not known,
//! never as none.

use std::collections::BTreeMap;

use driver::Driver;
use driver::main_line::{Line, MainCommit};
use driver::nightly::{Failure, NO_REASON, Reason};
use driver::red_main::{Came, Failing, Known, OverLimit, Red};
use store::{NightlyRun, NightlyState, NightlyTests, WorkNumber};

use super::{Said, fitted, short};

/// What the view of main gives, in at most the first of `room`'s bytes, the second being its bound.
pub(super) fn view(driver: &Driver, said: &Said<'_>, room: (usize, usize)) -> String {
    let Some(project) = said.project else {
        return said.text("no_own_project", &[]);
    };
    let heads = driver.main_heads(project);
    let line = driver.main_lines().get(project);
    let mut lines = vec![head_line(said, project, &heads, line)];
    let unread = (driver.unreadable_main().into_iter()).find(|unread| unread.project == project);
    if let Some(unread) = unread {
        let since = said.moment(unread.since.0);
        lines.push(said.text("main_unread", &[("since", &since), ("why", &unread.why)]));
    }
    match (driver.red_main().into_iter()).find(|red| red.project == project) {
        Some(red) => {
            let came = driver.red_came(project);
            let waiting: Vec<String> = (red.waiting.iter())
                .map(|work| waiting_work(driver, said, *work))
                .collect();
            let run_said = |run: u64| driver.run_said(Some(project), &run.to_string());
            red_lines(said, (&red, came.as_slice()), line, &waiting, &run_said, &mut lines);
        }
        None => lines.push(standing(driver, said, project, &heads)),
    }
    nightly_lines(driver, said, project, &mut lines);
    fitted(said, &lines, room)
}

/// The line of main's head: the one its works were last told, with its first line and time where the line of main's
/// commits holds it; each of them where they were told more than one; not known where none is told one.
fn head_line(said: &Said<'_>, project: &str, heads: &[String], line: Option<&Line>) -> String {
    match heads {
        [] => said.text("main_no_head", &[("project", project)]),
        [head] => {
            let commit = match commit_of(line, head) {
                Some(commit) => said.text(
                    "main_commit",
                    &[("subject", &commit.subject), ("at", &said.moment(commit.time))],
                ),
                None => String::new(),
            };
            said.text(
                "main_head",
                &[("project", project), ("head", short(head)), ("commit", &commit)],
            )
        }
        more => said.text("main_heads", &[("project", project), ("heads", &shorts(more))]),
    }
}

/// The commit of this whole name as the line of main's commits holds it, where its latest read does.
fn commit_of<'a>(line: Option<&'a Line>, sha: &str) -> Option<&'a MainCommit> {
    match line {
        Some(Line::Read(read)) => read.commits.iter().rev().find(|commit| commit.sha == sha),
        _ => None,
    }
}

/// Commits by the start of their names, joined by commas.
fn shorts(commits: &[String]) -> String {
    let shorts: Vec<&str> = commits.iter().map(|commit| short(commit)).collect();
    shorts.join(", ")
}

/// Where main stands that is not red: as [`green_or_not_known`] says of its one head; not known otherwise, since those
/// heads or with no head known.
fn standing(driver: &Driver, said: &Said<'_>, project: &str, heads: &[String]) -> String {
    let [head] = heads else {
        return match heads.is_empty() {
            true => said.text("main_not_known_no_head", &[]),
            false => said.text("main_not_known", &[("head", &shorts(heads))]),
        };
    };
    green_or_not_known(said, head, &driver.known_of(project))
}

/// Green where `known` has a reading on the head of main of each test, check and full workflow it ran, and each latest
/// reading there passed, saying how many of each; not known since that head otherwise.
fn green_or_not_known(said: &Said<'_>, head: &str, known: &[Known]) -> String {
    match known.iter().find(|known| known.head == head) {
        Some(known)
            if (known.tests.values())
                .chain(known.checks.values())
                .chain(known.workflows.values())
                .all(|passed| *passed) =>
        {
            let tests = known.tests.len().to_string();
            let (checks, workflows) = (known.checks.len().to_string(), known.workflows.len().to_string());
            let slots = [
                ("head", short(head)),
                ("tests", &tests),
                ("checks", &checks),
                ("workflows", &workflows),
            ];
            said.text("main_green", &slots)
        }
        _ => said.text("main_not_known", &[("head", short(head))]),
    }
}

/// The lines of a red main: since when, what fails on its head and where each came in, as `came` says and the line of
/// main's commits holds them, and the works that wait for it, each as `waiting` names it.
fn red_lines(
    said: &Said<'_>,
    (red, came): (&Red, &[Came]),
    line: Option<&Line>,
    waiting: &[String],
    run_said: &dyn Fn(u64) -> String,
    lines: &mut Vec<String>,
) {
    lines.push(said.text("main_red", &[("since", &said.moment(red.since.0))]));
    if !red.tests.is_empty() || !red.checks.is_empty() || !red.workflows.is_empty() {
        lines.push(said.text("failing", &[]));
        for test in &red.tests {
            let subject = Failing::Test {
                unit: test.unit.clone(),
                name: test.name.clone(),
            };
            lines.push(failing_line(
                said,
                red,
                &subject,
                (&test.head, test.over_limit.as_ref()),
                run_said,
            ));
        }
        for check in &red.checks {
            let subject = Failing::Check {
                name: check.name.clone(),
            };
            lines.push(failing_line(said, red, &subject, (&check.head, None), run_said));
        }
        for workflow in &red.workflows {
            let subject = Failing::Workflow {
                name: workflow.name.clone(),
            };
            lines.push(failing_line(said, red, &subject, (&workflow.head, None), run_said));
        }
        came_lines(said, came, line, lines);
    }
    let works = match waiting.is_empty() {
        true => said.text("none", &[]),
        false => waiting.join(", "),
    };
    lines.push(said.text("waiting", &[("works", &works)]));
}

/// The red on this head, a failure or, for a test that passed, a time over the limit (`over`), with the ID the architect
/// can use to link a repair, and the run of CI that found it, where one did.
fn failing_line(
    said: &Said<'_>,
    red: &Red,
    subject: &Failing,
    (head, over): (&str, Option<&OverLimit>),
    run_said: &dyn Fn(u64) -> String,
) -> String {
    let failing = failing_named(said, subject);
    let came = match over {
        None => said.text("failed_on", &[("head", short(head))]),
        Some(over) => {
            let millis = over.millis.to_string();
            match over.limit {
                Some(limit) => said.text(
                    "over_limit_on",
                    &[
                        ("limit", &limit.to_string()),
                        ("head", short(head)),
                        ("millis", &millis),
                    ],
                ),
                None => said.text("over_a_limit_on", &[("head", short(head)), ("millis", &millis)]),
            }
        }
    };
    let came = match red.runs.get(subject) {
        Some(run) => said.text("failed_in_run", &[("came", &came), ("run", &run_said(*run))]),
        None => came,
    };
    let fields = [("failing", failing.as_str()), ("came", came.as_str())];
    match red.occurrences.get(subject) {
        Some(id) => said.text("failing_line_with_id", &[fields[0], fields[1], ("failure", id)]),
        None => said.text("failing_line", &fields),
    }
}

/// A test, a check or a workflow as the view names it.
fn failing_named(said: &Said<'_>, failing: &Failing) -> String {
    match failing {
        Failing::Test { unit, name } => said.text("failing_test", &[("name", name), ("unit", unit)]),
        Failing::Check { name } => said.text("failing_check", &[("name", name)]),
        Failing::Workflow { name } => said.text("failing_workflow", &[("name", name)]),
    }
}

/// Where the failures came in, those that came in between the same two heads together: the merges main took after the
/// head they last passed on up to the head they first failed on, a range and not one merge; and not known where no
/// reading of them passed before, or where the line of main's commits does not hold both heads.
fn came_lines(said: &Said<'_>, came: &[Came], line: Option<&Line>, lines: &mut Vec<String>) {
    let mut by_range: BTreeMap<(Option<&str>, &str), Vec<String>> = BTreeMap::new();
    for one in came {
        let range = (one.passed.as_deref(), one.failed.as_str());
        by_range
            .entry(range)
            .or_default()
            .push(failing_named(said, &one.failing));
    }
    if by_range.is_empty() {
        return;
    }
    lines.push(said.text("came", &[]));
    for ((passed, failed), failing) in by_range {
        let failing = failing.join(", ");
        let Some(passed) = passed else {
            lines.push(said.text("came_no_pass", &[("failing", &failing), ("failed", short(failed))]));
            continue;
        };
        if passed == failed {
            lines.push(said.text("came_same", &[("failing", &failing), ("failed", short(failed))]));
            continue;
        }
        let ends = [
            ("failing", failing.as_str()),
            ("passed", short(passed)),
            ("failed", short(failed)),
        ];
        match merges_between(said, line, passed, failed) {
            Ok(merges) => {
                let count = merges.len().to_string();
                let places: Vec<(&str, &str)> = ends.into_iter().chain([("count", count.as_str())]).collect();
                lines.push(said.text("came_range", &places));
                lines.extend(merges.iter().map(|merge| merge_line(said, merge)));
            }
            Err(why) => {
                let places: Vec<(&str, &str)> = ends.into_iter().chain([("why", why.as_str())]).collect();
                lines.push(said.text("came_unknown", &places));
            }
        }
    }
}

/// The first-parent commits main took after `passed` up to `failed`, as the latest read of its line holds them; or why
/// they are not known.
fn merges_between<'a>(
    said: &Said<'_>,
    line: Option<&'a Line>,
    passed: &str,
    failed: &str,
) -> Result<&'a [MainCommit], String> {
    match line {
        None => Err(said.text("line_not_read", &[])),
        Some(Line::Without) => Err(said.text("line_without", &[])),
        Some(Line::Unreadable { since, why }) => {
            Err(said.text("line_unread", &[("since", &said.moment(since.0)), ("why", why)]))
        }
        Some(Line::Read(read)) => (read.between(passed, failed)).ok_or_else(|| said.text("line_lacks", &[])),
    }
}

/// The line of a commit main took: the start of its name, its first line, the pull requests it came in by, and when
/// it was committed.
fn merge_line(said: &Said<'_>, commit: &MainCommit) -> String {
    let pulls: Vec<String> = (commit.pulls.iter())
        .map(|number| said.text("pull", &[("number", &number.to_string())]))
        .collect();
    let pulls = match pulls.is_empty() {
        true => String::new(),
        false => said.text("merge_pulls", &[("pulls", &pulls.join(", "))]),
    };
    said.text(
        "merge_line",
        &[
            ("commit", short(&commit.sha)),
            ("subject", &commit.subject),
            ("pulls", &pulls),
            ("at", &said.moment(commit.time)),
        ],
    )
}

/// A work that waits for main, with its item.
fn waiting_work(driver: &Driver, said: &Said<'_>, work: WorkNumber) -> String {
    let named = match driver.work(work) {
        Some(kept) => said.named(kept.item.number.0, &kept.item.title, kept.item.project.as_deref()),
        None => said.text("unknown", &[]),
    };
    said.text("waiting_work", &[("work", &work.to_string()), ("named", &named)])
}

/// The lines of the nightly workflows the project declares: for each, the run that makes main red where one does, and
/// its latest reading where that is another: passed, not known with why, not read yet, turned off on GitHub, or not yet
/// due for its first scheduled run.
fn nightly_lines(driver: &Driver, said: &Said<'_>, project: &str, lines: &mut Vec<String>) {
    let declared = driver.nightly_of(project);
    if declared.is_empty() {
        lines.push(said.text("nightly_none", &[]));
        return;
    }
    lines.push(said.text("nightly", &[]));
    let failed: Vec<Failure> = (driver.nightly_failed().into_iter())
        .filter(|(of, _)| of == project)
        .map(|(_, failure)| failure)
        .collect();
    let unknown = driver.nightly_unknown();
    for (workflow, latest) in declared {
        let failure = failed.iter().find(|failure| failure.workflow == workflow);
        if let Some(failure) = failure {
            failure_lines(said, failure, lines);
        }
        let Some(read) = latest else {
            lines.push(said.text("nightly_unread", &[("workflow", workflow)]));
            continue;
        };
        let run = run_said(said, read.run.as_ref());
        match read.state {
            // The run that failed is said above, with what failed in it.
            NightlyState::Failed if failure.is_some() => {}
            NightlyState::Failed => {
                lines.push(said.text("nightly_failed_read", &[("workflow", workflow), ("run", &run)]))
            }
            NightlyState::Passed => lines.push(said.text("nightly_passed", &[("workflow", workflow), ("run", &run)])),
            NightlyState::Off => lines.push(said.text("nightly_off", &[("workflow", workflow), ("run", &run)])),
            NightlyState::NotDue => {
                // default: a reading of this state is kept with the time it is due; one kept with none says that none
                // was kept, in the words the architect's look uses for the same gap.
                let why = read.why.clone().unwrap_or_else(|| NO_REASON.to_string());
                lines.push(said.text(
                    "nightly_not_due",
                    &[("workflow", workflow), ("why", &why), ("run", &run)],
                ))
            }
            NightlyState::NotRun | NightlyState::CadenceUnknown | NightlyState::Unreadable => {
                let found = (unknown.iter()).find(|unknown| unknown.project == project && unknown.workflow == workflow);
                let (since, why) = match found {
                    Some(found) => (found.since.0, reason(said, &found.reason)),
                    // What the engine cannot say of a workflow it keeps a reading of is always worked out; where it is
                    // not, the reading's own time and words are said.
                    None => {
                        // default: a reading kept with no words says that none were kept, not an empty reason.
                        let why = read.why.clone().unwrap_or_else(|| said.text("unknown", &[]));
                        (read.read_at.0, why)
                    }
                };
                let since = said.moment(since);
                lines.push(said.text(
                    "nightly_not_known",
                    &[("workflow", workflow), ("since", &since), ("why", &why), ("run", &run)],
                ));
            }
        }
    }
}

/// Why the engine cannot say what a nightly workflow is.
fn reason(said: &Said<'_>, reason: &Reason) -> String {
    match reason {
        Reason::NotRun { why, .. } | Reason::Unreadable { why, .. } => why.clone(),
        Reason::CadenceUnknown => said.text("nightly_once", &[]),
    }
}

/// The run a reading rests on, as a clause: its address, the commit of main it ran on and when; nothing where the
/// reading rests on none.
fn run_said(said: &Said<'_>, run: Option<&NightlyRun>) -> String {
    match run {
        Some(run) => said.text(
            "nightly_run",
            &[
                ("url", &run.url),
                ("commit", short(&run.commit)),
                ("at", &said.moment(run.at.0)),
            ],
        ),
        None => String::new(),
    }
}

/// The lines of a nightly workflow whose latest run that judged anything failed: the run, since when main is red by it,
/// and its failed jobs and tests as far as the engine read them.
fn failure_lines(said: &Said<'_>, failure: &Failure, lines: &mut Vec<String>) {
    lines.push(said.text(
        "nightly_failed",
        &[
            ("workflow", &failure.workflow),
            ("run", &run_said(said, Some(&failure.run))),
            ("since", &said.moment(failure.since.0)),
            ("failure", &failure.occurrence),
        ],
    ));
    let Some(found) = &failure.found else {
        lines.push(said.text("nightly_found_unknown", &[]));
        return;
    };
    match &found.jobs_unreadable {
        Some(why) => lines.push(said.text("nightly_jobs_unknown", &[("why", why)])),
        None => {
            let jobs: Vec<&str> = found.jobs.iter().map(|job| job.name.as_str()).collect();
            let jobs = match jobs.is_empty() {
                true => said.text("none", &[]),
                false => jobs.join(", "),
            };
            lines.push(said.text("nightly_jobs", &[("jobs", &jobs)]));
        }
    }
    match &found.tests {
        NightlyTests::Unreadable(why) => lines.push(said.text("nightly_tests_unknown", &[("why", why)])),
        NightlyTests::Read { failed, unbuilt, more } => {
            let tests: Vec<String> = (failed.iter())
                .map(|test| said.text("failing_test", &[("name", &test.name), ("unit", &test.unit)]))
                .collect();
            let tests = match tests.is_empty() {
                true => said.text("none", &[]),
                false => tests.join(", "),
            };
            let more = match more {
                0 => String::new(),
                more => said.text("nightly_more", &[("count", &more.to_string())]),
            };
            lines.push(said.text("nightly_tests", &[("tests", &tests), ("more", &more)]));
            if !unbuilt.is_empty() {
                let units: Vec<String> = (unbuilt.iter())
                    .map(|unit| said.text("nightly_unbuilt_unit", &[("unit", &unit.unit), ("why", &unit.why)]))
                    .collect();
                lines.push(said.text("nightly_unbuilt", &[("units", &units.join("; "))]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use driver::main_line::Read;
    use driver::red_main::RedTest;
    use work::Time;

    use super::*;

    /// The file of the tool as the engine reads it beside the repository's flows.
    fn tool() -> flow::agents::Tool {
        let mut beside = repo_flows::beside();
        beside.tools.remove("look").expect("the tool `look` has a file")
    }

    /// A commit of main's line, of a name of forty times this letter, by these pull requests.
    fn commit(letter: char, pulls: &[u64]) -> MainCommit {
        MainCommit {
            sha: letter.to_string().repeat(40),
            time: 1_000,
            author: "A. Person".to_string(),
            subject: format!("Commit {letter}"),
            pulls: pulls.to_vec(),
        }
    }

    /// The lines of a red main of the project `p` on which the test `t` of the unit `u` came to fail as `came` says, as
    /// this line of main's commits holds them.
    fn red_said(came: &[Came], line: Option<&Line>) -> Vec<String> {
        red_said_of(came, line, None, None)
    }

    /// As [`red_said`], the test red only as it took longer than the limit, as `over` says, where `over` is given.
    fn red_said_of(came: &[Came], line: Option<&Line>, over_limit: Option<OverLimit>, run: Option<u64>) -> Vec<String> {
        let tool = tool();
        let bounds = tool.bounds.clone().expect("the file gives bounds");
        let said = Said {
            tool: &tool,
            bounds: &bounds,
            now: Time(60_000),
            project: Some("p"),
            host: None,
            automatic: false,
            shared: Default::default(),
        };
        let red = Red {
            project: "p".to_string(),
            since: Time(5_000),
            tests: vec![RedTest {
                unit: "u".to_string(),
                name: "t".to_string(),
                head: "e".repeat(40),
                over_limit,
            }],
            checks: Vec::new(),
            workflows: Vec::new(),
            occurrences: BTreeMap::from([(
                Failing::Test {
                    unit: "u".to_string(),
                    name: "t".to_string(),
                },
                "failed-check-id".to_string(),
            )]),
            runs: (run.iter())
                .map(|run| {
                    let (unit, name) = ("u".to_string(), "t".to_string());
                    (Failing::Test { unit, name }, *run)
                })
                .collect(),
            waiting: Vec::new(),
            nightly: Vec::new(),
        };
        let mut lines = Vec::new();
        red_lines(&said, (&red, came), line, &[], &|run| run.to_string(), &mut lines);
        lines
    }

    /// The test `t` of the unit `u` came to fail on the commit of `failed`, having passed last on that of `passed`.
    fn came(passed: Option<char>, failed: char) -> Came {
        Came {
            failing: Failing::Test {
                unit: "u".to_string(),
                name: "t".to_string(),
            },
            passed: passed.map(|letter| letter.to_string().repeat(40)),
            failed: failed.to_string().repeat(40),
        }
    }

    #[test]
    fn a_red_says_the_current_failure_id_beside_the_failing_check() {
        let lines = red_said(&[], None);
        assert!(
            lines
                .iter()
                .any(|line| { line.starts_with("- test t of u, failed on ") && line.contains("failed-check-id") }),
            "{lines:?}"
        );
    }

    // A test red only as it passed and took longer than the limit on main's head is said so, with what it took, and not
    // as failed; where the engine read no limit it says the project's limit. Fails where such a test is said to fail.
    #[test]
    fn a_test_red_only_for_its_time_is_said_to_take_longer_than_the_limit_and_not_to_fail() {
        let over = |limit| OverLimit { millis: 535, limit };
        let line = |said: Vec<String>| {
            said.into_iter()
                .find(|line| line.starts_with("- test t of u, "))
                .expect("its line")
        };
        let head = "e".repeat(12);
        assert_eq!(
            line(red_said_of(&[], None, Some(over(Some(200))), None)),
            format!(
                "- test t of u, took longer than the limit of 200 ms on {head} (535 ms). Failure ID `failed-check-id`."
            )
        );
        assert_eq!(
            line(red_said_of(&[], None, Some(over(None)), None)),
            format!(
                "- test t of u, took longer than the project's limit for one test on {head} (535 ms). Failure ID \
                 `failed-check-id`."
            )
        );
    }

    // A red main says where its failure came in as a range: every commit main took after the head the test last passed
    // on up to the head it first failed on, each with the pull requests it came in by. Fails where only one commit is
    // given, or the commit it passed on is counted among them.
    #[test]
    fn a_red_says_the_commits_after_the_head_it_last_passed_on_up_to_the_head_it_first_failed_on() {
        let line = Line::Read(Read {
            commits: vec![
                commit('a', &[]),
                commit('b', &[12]),
                commit('c', &[14, 15]),
                commit('d', &[]),
            ],
            not_by: Vec::new(),
        });
        let lines = red_said(&[came(Some('a'), 'c')], Some(&line));
        let from = (lines.iter())
            .position(|line| line == "Where they came in:")
            .expect("where it came in is said");
        assert_eq!(
            lines[from + 1],
            "- test t of u: after aaaaaaaaaaaa, its last pass, to cccccccccccc, its first failure, by 2 commits of \
             main:"
        );
        assert!(
            lines[from + 2].starts_with("  - bbbbbbbbbbbb \"Commit b\", by PR12, committed at "),
            "{lines:?}"
        );
        assert!(
            lines[from + 3].starts_with("  - cccccccccccc \"Commit c\", by PR14, PR15, committed at "),
            "{lines:?}"
        );
        assert_eq!(lines[from + 4], "Works waiting for main: none.");
    }

    // A red test found by a run of CI says the run beside the head it failed on. Fails where no run is said.
    #[test]
    fn a_red_test_says_the_run_that_found_it_failing() {
        let lines = red_said_of(&[], None, None, Some(77));
        assert!(
            (lines.iter())
                .any(|line| line
                    == "- test t of u, failed on eeeeeeeeeeee, in the run 77. Failure ID `failed-check-id`."),
            "{lines:?}"
        );
    }

    // A red no reading of which passed before it failed is said as not known, never as no commits; and where the line
    // of main's commits was not read, which commits came between is said as not known with why. Fails where either is
    // said as none or as a count of nought.
    #[test]
    fn a_red_with_no_reading_that_passed_or_no_line_read_is_said_as_not_known_and_never_as_none() {
        let lines = red_said(&[came(None, 'c')], None);
        assert!(
            lines.iter().any(|line| line
                == "- test t of u: not known, as no reading of it passed before it first failed, on cccccccccccc."),
            "{lines:?}"
        );
        let lines = red_said(&[came(Some('a'), 'c')], None);
        assert!(
            lines.iter().any(|line| line
                == "- test t of u: after aaaaaaaaaaaa, its last pass, to cccccccccccc, its first failure; commits not \
                  known: main's commits were not read yet."),
            "{lines:?}"
        );
        for line in &lines {
            assert!(!line.contains("by 0 commits"), "{line}");
        }
    }

    // Main's head is said by the start of its name, with its first line and when it was committed where the line of
    // main's commits holds it, and with neither where it does not. Fails where a head the line does not hold is given a
    // first line.
    #[test]
    fn mains_head_is_said_with_its_first_line_where_the_line_of_mains_commits_holds_it() {
        let tool = tool();
        let bounds = tool.bounds.clone().expect("the file gives bounds");
        let said = Said {
            tool: &tool,
            bounds: &bounds,
            now: Time(60_000),
            project: Some("p"),
            host: None,
            automatic: false,
            shared: Default::default(),
        };
        let line = Line::Read(Read {
            commits: vec![commit('a', &[]), commit('b', &[12])],
            not_by: Vec::new(),
        });
        let head = "b".repeat(40);
        let said_head = head_line(&said, "p", std::slice::from_ref(&head), Some(&line));
        assert!(
            said_head.starts_with("Main of p: its head is bbbbbbbbbbbb, \"Commit b\", committed at "),
            "{said_head}"
        );
        let other = "f".repeat(40);
        assert_eq!(
            head_line(&said, "p", std::slice::from_ref(&other), Some(&line)),
            "Main of p: its head is ffffffffffff, as its works were last told."
        );
        assert_eq!(
            head_line(&said, "p", &[], Some(&line)),
            "Main of p: its head is not known, as no work of it that has not ended is told main's head."
        );
    }

    // A head of main whose only reading is a full workflow run there, as where the check ran no test or check on main,
    // is green by that workflow's pass, said with the one workflow and no test or check; and a test, a check and a
    // workflow that passed are each counted, while a workflow that failed there leaves the head not known. Fails where
    // the line counts no workflow, as it said "0 tests and 0 checks" of a head green by a workflow alone, or where a
    // failed workflow is not read.
    #[test]
    fn a_head_of_main_is_green_by_the_full_workflows_that_passed_there_and_says_how_many() {
        let tool = tool();
        let bounds = tool.bounds.clone().expect("the file gives bounds");
        let said = Said {
            tool: &tool,
            bounds: &bounds,
            now: Time(60_000),
            project: Some("p"),
            host: None,
            automatic: false,
            shared: Default::default(),
        };
        let head = "a".repeat(40);
        let known = |tests: &[(&str, bool)], checks: &[(&str, bool)], workflows: &[(&str, bool)]| {
            let of = |pairs: &[(&str, bool)]| {
                (pairs.iter())
                    .map(|(name, passed)| (name.to_string(), *passed))
                    .collect()
            };
            vec![Known {
                head: head.clone(),
                tests: of(tests),
                checks: of(checks),
                workflows: of(workflows),
                over_limit: Default::default(),
            }]
        };
        assert_eq!(
            green_or_not_known(&said, &head, &known(&[], &[], &[("gate.yml", true)])),
            "Green: the latest reading on aaaaaaaaaaaa of each of its 0 tests, 0 checks and 1 full workflows passed."
        );
        assert_eq!(
            green_or_not_known(
                &said,
                &head,
                &known(&[("t", true)], &[("lint", true)], &[("gate.yml", true)])
            ),
            "Green: the latest reading on aaaaaaaaaaaa of each of its 1 tests, 1 checks and 1 full workflows passed."
        );
        let failed = green_or_not_known(
            &said,
            &head,
            &known(&[("t", true)], &[("lint", true)], &[("gate.yml", false)]),
        );
        assert!(failed.starts_with("Not known since aaaaaaaaaaaa:"), "{failed}");
    }
}
