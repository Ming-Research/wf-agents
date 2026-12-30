//! The agents' `run_tests` on the GitHub host with the tests and checks they name, run by the project's fast workflow,
//! and with none named, run by nothing: a workflow run by hand on main's file with the commit given, whose JUnit
//! results say each test's own result and time, and whose jobs' logs say why a job failed that no test of its own says.

use driver::machine_fault::NotPlaced;
use driver::red_main::{RedCheck, RedTest};

use std::collections::BTreeMap;

use super::super::api::{Check, Outcome, Step};
use super::*;
use crate::host::{Measure, Named};
use decide::Obstacle;

pub(super) fn named(tests: &[&str], checks: &[&str]) -> Named {
    let all = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect();
    Named {
        tests: all(tests),
        checks: all(checks),
        ..Named::default()
    }
}

/// The JUnit a run uploads, in the file of the job `test`: `tools::tests::a` passed, `tools::tests::b` failed, saying why.
pub(super) fn junit() -> Vec<(String, Vec<u8>)> {
    let xml = r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="tools::tests::b" time="0.3"><failure message="assertion failed">thread 'tools::tests::b' panicked at crates/carry/src/tools.rs:9:5:
assertion failed: said.is_empty()</failure></testcase>
</testsuite></testsuites>"#;
    vec![("test.xml".to_string(), xml.as_bytes().to_vec())]
}

/// The JUnit of a run in which the one test it holds passed, in the file of the job `test`.
pub(super) fn junit_green() -> Vec<(String, Vec<u8>)> {
    let xml = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.12"/></testsuite></testsuites>"#;
    vec![("test.xml".to_string(), xml.as_bytes().to_vec())]
}

/// A check of this id.
pub(super) fn job(name: &str, outcome: Outcome, id: u64) -> Check {
    Check {
        id,
        ..check(name, outcome)
    }
}

/// The log of a lint job that failed on one error of clippy's, as GitHub keeps it: each line after the time it was
/// written, the first after the mark of UTF-8 that begins the file; the runner's set-up, the checkout, the format,
/// which passed, then clippy, coloured as cargo colours it, and the clean-up after it.
pub(super) fn clippy_log() -> String {
    let lines = [
        "Current runner version: '2.329.0'",
        "##[group]Run actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "with:",
        "  persist-credentials: false",
        "##[endgroup]",
        "##[group]Run cargo fmt --all --check",
        "cargo fmt --all --check",
        "shell: /usr/bin/bash -e {0}",
        "##[endgroup]",
        "##[group]Run cargo clippy --workspace --all-targets --locked -- -D warnings",
        "cargo clippy --workspace --all-targets --locked -- -D warnings",
        "shell: /usr/bin/bash -e {0}",
        "##[endgroup]",
        "\x1b[1m\x1b[92m    Checking\x1b[0m driver v0.1.0 (/runner/work/r/r/crates/driver)",
        "\x1b[0m\x1b[1m\x1b[91merror\x1b[0m\x1b[0m\x1b[1m: this `if` statement can be collapsed\x1b[0m",
        "\x1b[0m    \x1b[0m\x1b[1m\x1b[94m--> \x1b[0mcrates/driver/src/lib.rs:1533:9",
        "\x1b[1m\x1b[94m     |\x1b[0m",
        "\x1b[1m\x1b[94m1533\x1b[0m \x1b[1m\x1b[94m|\x1b[0m \x1b[1m\x1b[91m/\x1b[0m         if held {",
        "\x1b[1m\x1b[94m1534\x1b[0m \x1b[1m\x1b[94m|\x1b[0m \x1b[1m\x1b[91m|\x1b[0m             if ended {",
        "\x1b[1m\x1b[94m     |\x1b[0m \x1b[1m\x1b[91m|_________^\x1b[0m",
        "     = note: `-D clippy::collapsible-if` implied by `-D warnings`",
        "\x1b[1m\x1b[96mhelp\x1b[0m: collapse nested if block",
        "1533 ~         if held",
        "1534 ~             && ended {",
        "",
        "\x1b[1m\x1b[91merror\x1b[0m\x1b[1m:\x1b[0m could not compile `driver` (lib) due to 1 previous error",
        "##[error]Process completed with exit code 101.",
        "Post job cleanup.",
        "[command]/usr/bin/git version",
        "git version 2.43.0",
        "Cleaning up orphan processes",
    ];
    let stamped: String = (lines.iter().enumerate())
        .map(|(n, line)| {
            let fraction = n * 13_717;
            format!("2026-11-21T09:48:{n:02}.{fraction:07}Z {line}\n")
        })
        .collect();
    format!("\u{feff}{stamped}")
}

/// The failed step of [`clippy_log`], as a reader of what a job said is given it: clippy's step, from its
/// command to the error that ended it, without its colours and times.
pub(super) const CLIPPY_STEP: &str = "##[group]Run cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --locked -- -D warnings
shell: /usr/bin/bash -e {0}
##[endgroup]
    Checking driver v0.1.0 (/runner/work/r/r/crates/driver)
error: this `if` statement can be collapsed
    --> crates/driver/src/lib.rs:1533:9
     |
1533 | /         if held {
1534 | |             if ended {
     | |_________^
     = note: `-D clippy::collapsible-if` implied by `-D warnings`
help: collapse nested if block
1533 ~         if held
1534 ~             && ended {

error: could not compile `driver` (lib) due to 1 previous error
##[error]Process completed with exit code 101.";

impl Hub {
    pub(super) async fn named_check(&self, named: &Named) -> Result<Option<String>, String> {
        self.named_failed(named).await.map_err(|failed| failed.why)
    }

    /// As [`Hub::named_check`], the failure as the host told it, with its kind and what holds what asked.
    pub(super) async fn named_failed(&self, named: &Named) -> Result<Option<String>, Failed> {
        self.named_failed_as(named, self.call()).await
    }

    /// As [`Hub::named_failed`], as the call of `run_tests` given, which finds the runs it asked for before.
    async fn named_failed_as(&self, named: &Named, call: Asking) -> Result<Option<String>, Failed> {
        let place = self.place();
        self.host
            .run_tests(
                &branch(&place),
                named,
                call,
                &tokio::sync::Mutex::new(()),
                &mut Stop::never(),
            )
            .await
    }

    /// As [`Hub::named_check`], with these measurements not placed on the machines named, as a step that failed there
    /// for several works keeps them.
    pub(super) async fn named_check_not_placed(
        &self,
        named: &Named,
        not_placed: Vec<NotPlaced>,
    ) -> Result<Option<String>, String> {
        let place = self.place();
        self.host
            .run_tests(
                &branch(&place),
                named,
                self.call(),
                &tokio::sync::Mutex::new(()),
                &mut Stop::never().machine_faults(not_placed),
            )
            .await
            .map_err(|failed| failed.why)
    }

    /// The runs by hand GitHub was asked for.
    pub(super) fn dispatched(&self) -> Vec<Asked> {
        (self.github().asked().into_iter())
            .filter(|a| matches!(a, Asked::Dispatch { .. }))
            .collect()
    }

    /// The number GitHub gives the run of a workflow: runs are numbered from 1000 in the order they were asked for,
    /// which the engine's own waits, one for each workflow, do not keep from one run to the next.
    pub(super) fn run_of(&self, workflow: &str) -> u64 {
        let place = (self.dispatched().into_iter())
            .position(|asked| matches!(asked, Asked::Dispatch { workflow: w, .. } if w == workflow))
            .expect("asked for");
        1000 + place as u64
    }

    /// The runs by hand GitHub was asked for, each request's own value, which differs at each, said as `<call>`.
    fn dispatched_as_said(&self) -> Vec<Asked> {
        let mut calls = Vec::new();
        let said = (self.dispatched().into_iter())
            .map(|asked| match asked {
                Asked::Dispatch {
                    workflow,
                    branch,
                    inputs,
                } => {
                    let inputs = (inputs.into_iter())
                        .map(|(name, value)| {
                            if name != "call" {
                                return (name, value);
                            }
                            assert!(
                                value.len() == 32 && value.chars().all(|c| c.is_ascii_hexdigit()),
                                "{value}"
                            );
                            calls.push(value);
                            (name, "<call>".to_string())
                        })
                        .collect();
                    Asked::Dispatch {
                        workflow,
                        branch,
                        inputs,
                    }
                }
                other => other,
            })
            .collect();
        let mut apart = calls.clone();
        apart.dedup();
        assert_eq!(apart, calls, "each request has a value of its own");
        said
    }
}

/// The inputs of a run asked for on the commit with these tests, and these checks where some are named.
fn inputs(commit: &str, tests: &str, checks: Option<&str>) -> Vec<(String, String)> {
    let mut inputs = vec![
        ("commit".to_string(), commit.to_string()),
        ("call".to_string(), "<call>".to_string()),
        ("runner".to_string(), "github".to_string()),
        ("tests".to_string(), tests.to_string()),
    ];
    inputs.extend(checks.map(|c| ("checks".to_string(), c.to_string())));
    inputs
}

// The line the engine gives is an input of the run, in whole seconds rounded up; where the history gives none, or the
// project's workflow takes no such input, the run is asked for without it.
#[tokio::test]
async fn the_stop_the_engine_gives_is_an_input_of_the_run_in_whole_seconds_rounded_up() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    let place = hub.place();
    let mut stop = Stop::never().test_time(Some(12_001.0));
    (hub.host
        .run_tests(
            &branch(&place),
            &named(&["tools::tests::a"], &[]),
            hub.call(),
            &tokio::sync::Mutex::new(()),
            &mut stop,
        )
        .await)
        .expect("run")
        .expect("nothing stopped it");
    let mut want = inputs(&head, "tools::tests::a\n", None);
    want.push(("test_stop".to_string(), "13".to_string()));
    let asked = hub.dispatched_as_said();
    assert!(
        matches!(asked.as_slice(), [Asked::Dispatch { inputs, .. }] if *inputs == want),
        "{asked:?}"
    );
}

#[test]
fn a_stop_is_given_only_where_the_history_says_one_and_the_workflow_takes_one() {
    let said =
        |input: &str, millis: Option<f64>| super::super::fast::test_stop(input, &Stop::never().test_time(millis));
    assert_eq!(
        said("test_stop", Some(1.0)),
        Some(("test_stop".to_string(), "1".to_string()))
    );
    assert_eq!(
        said("test_stop", Some(5_000.0)),
        Some(("test_stop".to_string(), "5".to_string()))
    );
    assert_eq!(said("test_stop", None), None, "the history gives none");
    assert_eq!(said("test_stop", Some(0.0)), None, "no time is no stop");
    assert_eq!(said("", Some(5_000.0)), None, "the workflow takes none");
}

#[tokio::test]
async fn the_tests_named_run_by_the_fast_workflow_and_each_is_said_with_its_result_and_time() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let test = job("test", Outcome::Failed("failure".into()), 5);
    hub.github().fast(&head, vec![test], Some(("test-results", junit())));
    let asked = named(&["tools::tests::a", "tools::tests::b", "a_name_of_no_test"], &[]);
    let said = hub.named_check(&asked).await.unwrap().expect("nothing stopped it");
    assert!(
        said.starts_with(&format!(
            "The fast workflow ran on the commit {head} (https://github.example/actions/runs/1000): 1 of the 3 tests \
             passed; failed jobs: test."
        )),
        "{said}"
    );
    assert!(
        !said.contains("also failed on"),
        "no test is known to be red on main: {said}"
    );
    for line in [
        "The tests that passed:\n- tools::tests::a: passed in 0.12 s",
        "The tests that did not pass:\n- tools::tests::b: failed in 0.3 s\n  What it said:\n```\nthread 'tools::tests::b' panicked at \
         crates/carry/src/tools.rs:9:5:\nassertion failed: said.is_empty()\n```",
        "- a_name_of_no_test: not run: no test in the run has this name",
    ] {
        assert!(said.contains(line), "{line}\n\n{said}");
    }
    assert_eq!(
        hub.dispatched_as_said(),
        [Asked::Dispatch {
            workflow: "fast.yml".to_string(),
            branch: "main".to_string(),
            inputs: inputs(&head, "tools::tests::a\ntools::tests::b\na_name_of_no_test\n", None),
        }]
    );
    assert_eq!(hub.opened(), 0, "no pull request is opened for a run");
}

// A named test the fast workflow would not run is written as skipped with why, which is what says so: it is shown
// with the test. Milliseconds, a repository on disk and GitHub in memory; no other test holds a skip's words to
// what a call is told.
#[tokio::test]
async fn a_named_test_skipped_with_a_message_is_said_with_it() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let xml = r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a"><skipped message="not run: the fast check runs no whole walk"/></testcase>
</testsuite></testsuites>"#;
    let results = vec![("test.xml".to_string(), xml.as_bytes().to_vec())];
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", results)));
    let said = (hub.named_check(&named(&["tools::tests::a"], &[])).await)
        .unwrap()
        .expect("nothing stopped it");
    assert!(said.contains("tools::tests::a: skipped"), "{said}");
    assert!(said.contains("not run: the fast check runs no whole walk"), "{said}");
}

// A test that failed and is red on the head of main as the engine knows it is said so beneath its own lines, with main's
// name and the head it failed on; one that failed and is not red there, and one that passed, are not. The one test of
// what a result says of main, and of which tests it says it for. Milliseconds alone, a repository on disk and GitHub in
// memory.
#[tokio::test]
async fn a_failed_test_that_is_red_on_main_is_said_to_have_failed_there_too_and_no_other_is() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let xml = r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="tools::tests::b" time="0.3"><failure message="assertion failed">b panicked</failure></testcase>
  <testcase name="tools::tests::c" time="0.2"><failure message="assertion failed">c panicked</failure></testcase>
</testsuite></testsuites>"#;
    let results = vec![("test.xml".to_string(), xml.as_bytes().to_vec())];
    hub.github().fast(
        &head,
        vec![job("test", Outcome::Failed("failure".into()), 5)],
        Some(("test-results", results)),
    );
    let red = |unit: &str, name: &str| RedTest {
        unit: unit.to_string(),
        name: name.to_string(),
        head: "9f8e7d6c5b4a".to_string(),
        over_limit: None,
    };
    // A test that passed is never said to have failed, whatever the engine knows of main; and `tools::tests::c` is red
    // on main in another unit, so it is another test than the one of this result.
    let known = vec![
        red("carry", "tools::tests::b"),
        red("carry", "tools::tests::a"),
        red("db", "tools::tests::c"),
    ];
    let place = hub.place();
    let mut stop = Stop::never().red_on_main(known);
    let said = (hub.host)
        .run_tests(
            &branch(&place),
            &named(&["tools::tests::a", "tools::tests::b", "tools::tests::c"], &[]),
            hub.call(),
            &tokio::sync::Mutex::new(()),
            &mut stop,
        )
        .await
        .expect("run")
        .expect("nothing stopped it");
    let also = "  This test also failed on main, at its head 9f8e7d6c5b4a.";
    assert_eq!(said.matches(also).count(), 1, "{said}");
    assert!(
        said.contains(&format!(
            "- tools::tests::b: failed in 0.3 s\n{also}\n  What it said:\n```\nb panicked\n```"
        )),
        "{said}"
    );
    let c = said.split("- tools::tests::c").nth(1).expect("the test is said");
    assert!(!c.contains("also failed on main"), "{said}");
}

// A check run by name that failed and is red on the head of main as the engine knows it is said so beneath its job's line,
// before what its log says, with main's name and the head it failed on; one that failed and is not red there, and one that
// passed, are not. The one test of what a result says of main for a check. Milliseconds alone, a repository on disk and
// GitHub in memory.
#[tokio::test]
async fn a_check_that_failed_and_is_red_on_main_is_said_to_have_failed_there_too_and_no_other_is() {
    let hub = Hub::new().with(|config| {
        if let Some(ci) = &mut config.ci {
            ci.fast.checks = ["lint", "docs", "page"].map(String::from).to_vec();
        }
    });
    let head = hub.committed().await;
    let red = || Outcome::Failed("failure".into());
    let jobs = vec![job("lint", red(), 9), job("docs", red(), 10), passed("page")];
    hub.github().fast(&head, jobs, None);
    hub.github().logged(9, &clippy_log());
    let known = vec![
        RedCheck {
            name: "lint".to_string(),
            head: "9f8e7d6c5b4a".to_string(),
        },
        // A check that passed is never said to have failed, whatever the engine knows of main.
        RedCheck {
            name: "page".to_string(),
            head: "9f8e7d6c5b4a".to_string(),
        },
    ];
    let place = hub.place();
    let mut stop = Stop::never().red_checks_on_main(known);
    let said = (hub.host)
        .run_tests(
            &branch(&place),
            &named(&[], &["lint", "docs", "page"]),
            hub.call(),
            &tokio::sync::Mutex::new(()),
            &mut stop,
        )
        .await
        .expect("run")
        .expect("nothing stopped it");
    let also = "  This check also failed on main, at its head 9f8e7d6c5b4a.";
    assert!(
        said.contains(&format!(
            "- lint: failed (failure) in 60 s https://github.example/checks/lint\n{also}\n  What it said:\n```\n##[group]Run cargo clippy"
        )),
        "{said}"
    );
    let docs = said.split("- docs:").nth(1).expect("the job is said");
    assert!(
        !docs.split("- page:").next().unwrap().contains("also failed on main"),
        "{said}"
    );
    let page = said.split("- page:").nth(1).expect("the job is said");
    assert!(!page.contains("also failed on main"), "{said}");
    assert_eq!(said.matches(also).count(), 1, "{said}");
}

// A run whose results hold more tests than the call named: the result counts and lists each test named once with its
// time, and says of the others only those that did not pass, with what they said; the passed and skipped are left out.
#[tokio::test]
async fn a_result_counts_and_lists_the_tests_named_and_says_of_the_others_the_run_holds_only_those_that_did_not_pass() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let xml = r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="tools::tests::b" time="0.3"/>
  <testcase name="tools::tests::c" time="0.4"><failure message="assertion failed">boom</failure></testcase>
  <testcase name="tools::tests::d" time="0.5"/>
  <testcase name="tools::tests::e" time="0.6"><skipped/></testcase>
</testsuite></testsuites>"#;
    let results = vec![("test.xml".to_string(), xml.as_bytes().to_vec())];
    hub.github().fast(&head, vec![], Some(("test-results", results)));
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("nothing stopped it");
    // The test the request did not name is not counted among those asked for, but the first line says that one failed.
    assert!(
        said.contains(": 1 of the 1 tests passed; tests you did not name that did not pass: 1."),
        "{said}"
    );
    assert_eq!(said.matches("tools::tests::a: passed in 0.12 s").count(), 1, "{said}");
    assert!(
        said.contains(
            "The tests that did not pass:\n- tools::tests::c: failed in 0.4 s\n  What it said:\n```\nboom\n```"
        ),
        "{said}"
    );
    for other in ["tools::tests::b", "tools::tests::d", "tools::tests::e"] {
        assert!(
            !said.contains(other),
            "{other} was not named and did not fail\n\n{said}"
        );
    }
}

// A test the run reported that the request did not name, and that the fast run's budget stopped or did not start, is said
// apart from those that did not pass, as a named one is, and a test of the same name as one named is said once.
#[tokio::test]
async fn a_test_the_request_did_not_name_that_the_budget_stopped_or_did_not_start_is_said_apart() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let xml = format!(
        r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="tools::tests::b" time="9"><error message="{}">too long</error></testcase>
  <testcase name="tools::tests::c"><skipped message="{}"/></testcase>
</testsuite></testsuites>"#,
        crate::host::github::results::STOPPED,
        crate::host::github::results::NOT_STARTED
    );
    hub.github().fast(
        &head,
        vec![],
        Some(("test-results", vec![("test.xml".to_string(), xml.into_bytes())])),
    );
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("nothing stopped it");
    let (above, below) = said
        .split_once("The tests the fast check's time did not let finish:")
        .expect("the tests the budget kept are said");
    assert!(below.contains("- tools::tests::b: stopped"), "{said}");
    assert!(below.contains("- tools::tests::c: not run"), "{said}");
    assert!(
        !above.contains("The tests that did not pass:"),
        "none of them failed\n\n{said}"
    );
    assert!(
        said.contains(": 1 of the 1 tests passed; tests you did not name that did not pass: 2."),
        "{said}"
    );
}

#[tokio::test]
async fn a_name_is_the_name_its_results_give_and_no_part_of_it_names_a_test() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![], Some(("test-results", junit())));
    let said = hub
        .named_check(&named(&["a", "tests::a", "carry tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(
        said.contains("): 0 of the 3 tests passed; tests you did not name that did not pass: 1."),
        "{said}"
    );
    assert_eq!(
        said.matches(": not run: no test in the run has this name").count(),
        3,
        "{said}"
    );
}

// A check that reports no test, as the lint, failed with nothing in the results to say why: it is said with what the
// step that failed it printed, read from its log, without the colours and the times GitHub's log holds, and
// without the steps before it and the clean-up after it. Well under a second alone, a repository on disk and GitHub in
// memory; the one test of a job's log on `run_tests`.
//
// Such a job is also said to have run main's workflow where GitHub's main changed it after the branch took main in, and
// only then: a commit of the local main not pushed changes nothing of what runs. One more request and a few git commands.
#[tokio::test]
async fn a_check_named_runs_beside_the_tests_and_a_red_one_is_said_with_what_its_failed_step_printed() {
    let hub = Hub::new();
    let head = hub.committed().await;
    std::fs::create_dir_all(hub.repo.project.repo.join(".github/workflows")).expect("the directory is made");
    commit(&hub.repo.project.repo, ".github/workflows/fast.yml", "name: local\n");
    let ask = || async {
        let lint = job("lint", Outcome::Failed("failure".into()), 9);
        hub.github().fast(&head, vec![lint], None);
        hub.github().logged(9, &clippy_log());
        hub.named_check(&named(&[], &["lint"])).await.unwrap().expect("run")
    };
    let said = ask().await;
    assert!(said.contains("): 0 of the 1 checks passed."), "{said}");
    let lint = format!(
        "The jobs:\n- lint: failed (failure) in 60 s https://github.example/checks/lint\n  What it said:\n```\n{CLIPPY_STEP}\n```"
    );
    assert!(said.ends_with(&lint), "{said}");
    assert!(
        !said.contains('\u{1b}') && !said.contains("2026-11-21T09:48:"),
        "{said}"
    );
    assert_eq!(hub.github().logs_asked(), [9]);
    let asked = match hub.dispatched_as_said().as_slice() {
        [Asked::Dispatch { inputs, .. }] => inputs.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(asked, inputs(&head, "", Some("[\"lint\"]")));
    let change = (1_900_000_000, ".github/workflows/fast.yml", Some("name: fast\n"));
    history(&hub.github().bare, &[change]);
    let said = ask().await;
    assert!(
        said.ends_with("merge main into your branch.") && said.contains("main has changed it since your branch"),
        "{said}"
    );
}

/// The log of a job whose one step printed far more than a result gives of it, an error in its middle: the step begins
/// with its command, prints `lines` lines, and is ended by the error GitHub writes for a step that failed.
pub(super) fn long_step_log(lines: usize) -> String {
    let stamp = "2026-11-21T09:48:00.0000000Z";
    let printed: String = (0..lines)
        .map(|n| match n == lines / 2 {
            true => format!("{stamp} error: Proof.lean:12:3: the error in the middle of the step\n"),
            false => format!("{stamp} Building stage {n:05}\n"),
        })
        .collect();
    format!(
        "{stamp} ##[group]Run ./prove.sh\n{stamp} ./prove.sh\n{stamp} ##[endgroup]\n{printed}{stamp} ##[error]Process completed with exit code 1.\n"
    )
}

// What the step that failed a job with no test of its own printed is kept whole in the result, as what a test said is,
// however long: an error in the middle of a step longer than the end `process::TAIL` keeps is in it, and nothing says it
// was left out. Well under a second alone, a repository on disk and GitHub in memory; the one test of a long step.
#[tokio::test]
async fn what_a_failed_step_printed_is_kept_whole() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let lint = job("lint", Outcome::Failed("failure".into()), 9);
    hub.github().fast(&head, vec![lint], None);
    hub.github().logged(9, &long_step_log(1_000));
    let said = hub.named_check(&named(&[], &["lint"])).await.unwrap().expect("run");
    assert!(said.len() > 3 * crate::process::TAIL, "{}", said.len());
    assert!(
        said.contains("\n  What it said:\n```\n##[group]Run ./prove.sh\n"),
        "{said}"
    );
    assert!(
        said.contains("\nerror: Proof.lean:12:3: the error in the middle of the step\n"),
        "{said}"
    );
    assert!(
        said.contains("Building stage 00000\n") && said.contains("Building stage 00999\n"),
        "{said}"
    );
    assert!(
        said.ends_with("##[error]Process completed with exit code 1.\n```"),
        "{said}"
    );
    assert!(!said.contains("left out"), "{said}");
}

/// The JUnit of the job `test` as the fast workflow uploads it: in a directory of the job's name, a file of a Rust test
/// program that ran, and where `unbuilt` a file of a program that did not compile.
fn junit_in_the_directory_of_the_job(unbuilt: bool) -> Vec<(String, Vec<u8>)> {
    let ran = r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="tools::tests::b" time="0.3"><failure message="assertion failed">assertion failed: said.is_empty()</failure></testcase>
</testsuite></testsuites>"#;
    let gone = r#"<testsuites><testsuite name="soak"><error message="could not compile">error[E0432]: unresolved import</error></testsuite></testsuites>"#;
    let mut files = vec![("test/rust-1.xml".to_string(), ran.as_bytes().to_vec())];
    if unbuilt {
        files.push(("test/rust-unbuilt.xml".to_string(), gone.as_bytes().to_vec()));
    }
    files
}

/// The files of a run whose runner said, in its own file, the names it holds no test of: one with two close tests, one
/// with none; `later` it said nothing of. With `unbuilt`, a unit that did not build is said beside them.
fn junit_with_names_no_test_has(unbuilt: bool) -> Vec<(String, Vec<u8>)> {
    let said = r#"<testsuites><properties>
  <property name="unfound" value="runouts::a"/>
  <property name="near" value="driver::runouts::a"/>
  <property name="near" value="driver::runouts::a_second"/>
  <property name="unfound" value="gone::b"/>
</properties></testsuites>"#;
    let mut files = junit_in_the_directory_of_the_job(unbuilt);
    files.push(("test/rust-not-found.xml".to_string(), said.as_bytes().to_vec()));
    files
}

// Where a name has no test in the run, the tests of the commit that the runner says are the closest are said beneath its
// line; where the runner says it found none, that; where the runner said nothing of the name, that, not "none". A test
// that ran has no such line. The one test of the three lines. Milliseconds alone, a repository on disk and GitHub in
// memory.
#[tokio::test]
async fn a_name_no_test_has_is_said_with_the_nearest_tests_the_runner_said_or_that_it_said_none_or_nothing() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let test = job("test", Outcome::Failed("failure".into()), 5);
    hub.github().fast(
        &head,
        vec![test],
        Some(("test-results", junit_with_names_no_test_has(false))),
    );
    let said = hub
        .named_check(&named(&["runouts::a", "gone::b", "later", "tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    let not_run = "not run: no test in the run has this name: a name is a test's name exactly as the results give it, \
                   with nothing added";
    for line in [
        format!(
            "- runouts::a: {not_run}\n  This commit holds these tests of a close name: driver::runouts::a, \
             driver::runouts::a_second."
        ),
        format!("- gone::b: {not_run}\n  This commit holds no test of a close name."),
        format!("- later: {not_run}\n  The project's test runner did not say any close name for it."),
    ] {
        assert!(said.contains(&line), "{line}\n\n{said}");
    }
    assert_eq!(
        said.matches("close name").count(),
        3,
        "a test that ran has none: {said}"
    );
}

// A name the runner found in no source is not run even where a unit was not built, and the unit is still said among what
// did not pass, once. Fails where the unit's words take the place of the near tests, or the unit is lost.
#[tokio::test]
async fn a_name_the_runner_found_in_no_source_is_not_run_beside_a_unit_not_built_and_the_unit_is_said() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let test = job("test", Outcome::Failed("failure".into()), 5);
    hub.github().fast(
        &head,
        vec![test],
        Some(("test-results", junit_with_names_no_test_has(true))),
    );
    hub.github().logged(5, &clippy_log());
    let said = hub
        .named_check(&named(&["runouts::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(
        said.contains("- runouts::a: not run: no test in the run has this name: a name is a test's name exactly"),
        "{said}"
    );
    assert!(
        said.contains(
            "  This commit holds these tests of a close name: driver::runouts::a, driver::runouts::a_second."
        ),
        "{said}"
    );
    assert!(!said.contains("these units were not built"), "{said}");
    assert_eq!(
        said.matches("soak: error[E0432]").count(),
        1,
        "the unit is said once\n\n{said}"
    );
}

// The near tests are said only beneath a name the runner found in no source: a name it said nothing of, whose unit was not
// built, is told as not built and has none of the three lines, though a name beside it has. Fails where the line is
// said beneath a name that may be in the unit not built.
#[tokio::test]
async fn a_name_that_may_be_in_a_unit_not_built_has_no_line_of_near_tests_beside_one_that_has() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let test = job("test", Outcome::Failed("failure".into()), 5);
    hub.github().fast(
        &head,
        vec![test],
        Some(("test-results", junit_with_names_no_test_has(true))),
    );
    hub.github().logged(5, &clippy_log());
    let said = hub
        .named_check(&named(&["runouts::a", "later"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(
        said.contains("- later: not built: no test in the run has this name, but these units were not built"),
        "{said}"
    );
    assert!(
        said.contains("- runouts::a: not run: no test in the run has this name: a name is a test's name exactly"),
        "{said}"
    );
    assert_eq!(
        said.matches("close name").count(),
        1,
        "only the name the runner found in no source has the line: {said}"
    );
    assert!(
        said.contains(
            "with nothing added\n  This commit holds these tests of a close name: driver::runouts::a, driver::runouts::a_second."
        ),
        "the one line is beneath the name the runner found in no source: {said}"
    );
}

// The fast workflow's job `test` uploads its files in a directory of its own name, and a failed test of one of them says
// why the job failed: the log of that job is not read, while the log of a job with no test of its own, as the lint, is.
// Well under a second alone, a repository on disk and GitHub in memory.
#[tokio::test]
async fn a_failed_job_whose_results_are_in_a_directory_of_its_name_is_said_by_its_failed_test_and_not_by_its_log() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![
        job("test", Outcome::Failed("failure".into()), 5),
        job("lint", Outcome::Failed("failure".into()), 9),
    ];
    hub.github().fast(
        &head,
        jobs,
        Some(("test-results", junit_in_the_directory_of_the_job(false))),
    );
    hub.github().logged(5, &clippy_log());
    hub.github().logged(9, &clippy_log());
    let said = hub
        .named_check(&named(&["tools::tests::b"], &["lint"]))
        .await
        .unwrap()
        .expect("run");
    assert_eq!(hub.github().logs_asked(), [9], "only the log of the lint is read");
    let (above, below) = said.split_once("- lint:").expect("the lint is said");
    assert!(
        !above.contains("What it said"),
        "the job `test` has its failed test to say why: {said}"
    );
    assert!(
        below.contains(&format!(
            "https://github.example/checks/lint\n  What it said:\n```\n{CLIPPY_STEP}\n```"
        )),
        "{said}"
    );
    assert!(said.contains("- tools::tests::b: failed in 0.3 s"), "{said}");
}

// A job whose own files hold a unit that did not build has only the first line of the compiler's error in its results,
// and the end of its log holds the rest: it is read beside the job's failed test.
#[tokio::test]
async fn a_failed_job_with_a_unit_of_its_own_not_built_is_said_with_the_end_of_its_log_beside_its_failed_test() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![job("test", Outcome::Failed("failure".into()), 5)];
    hub.github().fast(
        &head,
        jobs,
        Some(("test-results", junit_in_the_directory_of_the_job(true))),
    );
    hub.github().logged(5, &clippy_log());
    let said = hub
        .named_check(&named(&["tools::tests::b"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert_eq!(hub.github().logs_asked(), [5]);
    assert!(
        said.contains(&format!("\n  What it said:\n```\n{CLIPPY_STEP}\n```")),
        "{said}"
    );
    assert!(said.contains("- tools::tests::b: failed in 0.3 s"), "{said}");
}

// A unit the run could not build, beside a request that names a test of another program, is said with the first line of
// the compiler's error among the tests that did not pass, though no test it names is in it, and so is a test of that
// run that failed and was not named.
#[tokio::test]
async fn a_unit_not_built_is_said_beside_a_request_that_names_a_test_of_another_program() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![job("test", Outcome::Failed("failure".into()), 5)];
    hub.github().fast(
        &head,
        jobs,
        Some(("test-results", junit_in_the_directory_of_the_job(true))),
    );
    hub.github().logged(5, &clippy_log());
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    // `tools::tests::b` failed in the run beside the one named, and the unit `soak` was not built: both are said.
    assert!(
        said.contains("The tests that did not pass:\n- tools::tests::b: failed in 0.3 s"),
        "{said}"
    );
    assert!(
        said.contains("- soak: not built: soak: error[E0432]: unresolved import"),
        "{said}"
    );
    assert!(said.contains("- tools::tests::a: passed in 0.12 s"), "{said}");
    assert!(
        said.contains(": 1 of the 1 tests passed; tests you did not name that did not pass: 1; failed jobs: test."),
        "{said}"
    );
}

// Where a test the request names has no result and a unit was not built, the unit is said once, in that test's own line,
// and not again among the tests that did not pass.
#[tokio::test]
async fn a_unit_not_built_that_a_named_test_has_no_result_for_is_said_once() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![job("test", Outcome::Failed("failure".into()), 5)];
    hub.github().fast(
        &head,
        jobs,
        Some(("test-results", junit_in_the_directory_of_the_job(true))),
    );
    hub.github().logged(5, &clippy_log());
    let said = hub
        .named_check(&named(&["in_the_soak"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(
        said.contains("in_the_soak: not built: no test in the run has this name, but these units were not built"),
        "{said}"
    );
    assert_eq!(
        said.matches("soak: error[E0432]").count(),
        1,
        "the unit is said once\n\n{said}"
    );
}

// A test nobody named that failed and the job that is no named check and failed are said in the first line, beside the
// count of the tests asked for.
#[tokio::test]
async fn the_first_line_says_a_failed_job_and_a_failed_test_nobody_named() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let xml = r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="tools::tests::b" time="0.4"><failure message="assertion failed">boom</failure></testcase>
</testsuite></testsuites>"#;
    let results = vec![("test.xml".to_string(), xml.as_bytes().to_vec())];
    let jobs = vec![job("test", Outcome::Failed("failure".into()), 5)];
    hub.github().fast(&head, jobs, Some(("test-results", results)));
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    let first = said.lines().next().unwrap_or_default();
    assert!(
        first.ends_with(": 1 of the 1 tests passed; tests you did not name that did not pass: 1; failed jobs: test."),
        "{said}"
    );
}

// A job of the run that a request asks the log of is given with its steps, how long each took and what they printed,
// though it passed, and a name no job has is said so. Fails where a passed job's log is not read, its steps or their
// times are left out, or an unknown name is passed over in silence.
#[tokio::test]
async fn the_log_of_a_job_of_the_run_is_given_where_asked_though_it_passed_and_a_name_no_job_has_is_said() {
    let hub = super::direct::hosted_only(Hub::new());
    let head = hub.committed().await;
    let mut lint = job("lint", Outcome::Passed, 9);
    lint.steps = vec![Step {
        name: "Run cargo fmt --all --check".to_string(),
        outcome: Outcome::Passed,
        took: Some(7),
        reported_time: None,
    }];
    let jobs = vec![lint, job("test", Outcome::Passed, 5)];
    let xml = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.12"/></testsuite></testsuites>"#;
    let results = vec![("test.xml".to_string(), xml.as_bytes().to_vec())];
    hub.github().fast(&head, jobs, Some(("test-results", results)));
    hub.github().logged(9, &clippy_log());
    let asked = Named {
        log: vec!["lint".to_string(), "nope".to_string()],
        ..named(&["tools::tests::a"], &[])
    };
    let said = hub.named_check(&asked).await.unwrap().expect("run");
    assert!(said.contains("could not compile `driver`"), "{said}");
    assert!(
        said.contains("\n  Its steps:\n    - Run cargo fmt --all --check: passed in 7 s\n"),
        "{said}"
    );
    assert!(
        said.contains("No job named nope ran in the fast run of this request."),
        "{said}"
    );
    assert_eq!(hub.github().logs_asked(), [9], "only the log asked for is read");
}

#[tokio::test]
async fn a_check_the_fast_workflow_does_not_run_by_name_is_refused_before_anything_is_pushed() {
    let hub = Hub::new();
    hub.committed().await;
    let said = hub
        .named_check(&named(&["a"], &["clippy"]))
        .await
        .unwrap()
        .expect("said");
    assert_eq!(
        said,
        "Nothing was run: the fast workflow runs only these checks by name: lint; not clippy."
    );
    assert!(hub.github().asked().is_empty(), "GitHub was asked nothing");
}

// A run that uploaded no results is said so, and a job of it that failed has its log read; a log GitHub does not give
// is said in one line, and the rest of the result is given. Well under a second alone, a repository on disk and GitHub
// in memory; the one test of a log that cannot be read on `run_tests`.
#[tokio::test]
async fn a_run_that_uploads_no_junit_is_said_so_and_a_log_that_cannot_be_read_is_said_in_one_line() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![job("test", Outcome::Failed("failure".into()), 5)], None);
    let said = hub.named_check(&named(&["a"], &[])).await.unwrap().expect("run");
    assert!(
        said.contains(
            "The run uploaded no JUnit results the engine can read, so no test's result is known: \
             RUN-ARTIFACT-MISSING test-results."
        ),
        "{said}"
    );
    assert!(
        said.ends_with(
            "The jobs:\n- test: failed (failure) in 60 s https://github.example/checks/test\n  Its log could not be \
             read: HTTP 404: Not Found"
        ),
        "{said}"
    );
    assert_eq!(hub.github().logs_asked(), [5]);
}

// A request that names only checks is not told that test results are missing: it asked for no test, so none is due. Its
// run uploaded only the seconds of its lint, and what is said is the check's result.
#[tokio::test]
async fn a_request_that_names_only_checks_is_not_told_test_results_are_missing_when_only_seconds_came() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let files = vec![(
        "lint/lint.seconds.csv".to_string(),
        b"command,step,unit,seconds\nlint,clippy,,12.5\n".to_vec(),
    )];
    let lint = Check {
        labels: vec!["self-hosted".to_string(), "github".to_string()],
        ..job("lint", Outcome::Passed, 6)
    };
    let (said, _) = run_with(&hub, &head, vec![lint], files, &named(&[], &["lint"])).await;
    assert!(
        said.contains("1 of the 1 checks passed; no test named, no test result file."),
        "{said}"
    );
    assert!(!said.contains("RUN-ARTIFACT-"), "{said}");
    assert!(!said.contains("no JUnit file"), "{said}");
    assert!(!said.contains("uploaded no JUnit results"), "{said}");
}

// A request that names only checks, whose passed check left no artifact at all, is said its check's result and nothing
// missing: a check that uploads nothing is normal where no test is asked for.
#[tokio::test]
async fn a_request_that_names_only_checks_is_said_its_check_passed_when_no_artifact_came() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![job("lint", Outcome::Passed, 1)], None);
    let said = hub.named_check(&named(&[], &["lint"])).await.unwrap().expect("said");
    assert!(
        said.contains("1 of the 1 checks passed; no test named, no test result file."),
        "{said}"
    );
    assert!(!said.contains("RUN-ARTIFACT-"), "{said}");
    assert!(!said.contains("uploaded no JUnit results"), "{said}");
}

// A request that names only checks, whose failed check left no artifact, is said its check's result, not anything
// missing.
#[tokio::test]
async fn a_request_that_names_only_checks_is_said_its_failed_check_when_no_artifact_came() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![job("lint", Outcome::Failed("failure".into()), 9)], None);
    let said = hub.named_check(&named(&[], &["lint"])).await.unwrap().expect("said");
    assert!(said.contains("0 of the 1 checks passed"), "{said}");
    assert!(!said.contains("no test named"), "{said}");
    assert!(!said.contains("RUN-ARTIFACT-"), "{said}");
    assert!(!said.contains("uploaded no JUnit results"), "{said}");
}

// A request that names a test is still told that its run uploaded no JUnit results when the run uploaded only seconds.
#[tokio::test]
async fn a_request_that_names_a_test_is_still_told_no_junit_came_when_only_seconds_came() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let files = vec![(
        "test/test.seconds.csv".to_string(),
        b"command,step,unit,seconds\ntest,cargo,,12.5\n".to_vec(),
    )];
    let test = job("test", Outcome::Passed, 2);
    let (said, _) = run_with(&hub, &head, vec![test], files, &named(&["tools::tests::a"], &[])).await;
    assert!(
        said.contains("The run uploaded no JUnit results the engine can read"),
        "{said}"
    );
    assert!(!said.contains("no test named"), "{said}");
}

// A request that names only checks is told of a file of its artifact that is not JUnit, as one that names a test is.
#[tokio::test]
async fn a_request_that_names_only_checks_is_told_an_xml_file_that_is_not_junit() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let files = vec![(
        "lint.xml".to_string(),
        b"<report><testcase name=\"t\"/></report>".to_vec(),
    )];
    let (said, _) = run_with(
        &hub,
        &head,
        vec![job("lint", Outcome::Passed, 6)],
        files,
        &named(&[], &["lint"]),
    )
    .await;
    assert!(said.contains("lint.xml is not JUnit"), "{said}");
    assert!(!said.contains("no test named"), "{said}");
}

// A request that names only checks is told when its seconds cannot be read, as a request that names a test is.
#[tokio::test]
async fn a_request_that_names_only_checks_is_told_when_its_seconds_cannot_be_read() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let files = vec![("lint/lint.seconds.csv".to_string(), b"not,the,header\n".to_vec())];
    let (said, _) = run_with(
        &hub,
        &head,
        vec![job("lint", Outcome::Passed, 6)],
        files,
        &named(&[], &["lint"]),
    )
    .await;
    assert!(
        said.contains("RUN-ARTIFACT-UNREADABLE test-results: lint/lint.seconds.csv"),
        "{said}"
    );
    assert!(!said.contains("uploaded no JUnit results"), "{said}");
    assert!(!said.contains("no test named"), "{said}");
}

// A request that names only checks, whose results GitHub refuses to give for a cause no wait mends, is said so in the
// words of that refusal, and not as a run that uploaded no JUnit. Fails where the refusal is said with the sentence.
#[tokio::test]
async fn a_request_that_names_only_checks_is_said_its_results_could_not_be_fetched() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![job("lint", Outcome::Passed, 6)], None);
    hub.github().refuse_artifact(Some("HTTP 410: Gone"));
    let said = hub.named_check(&named(&[], &["lint"])).await.unwrap().expect("said");
    assert!(
        said.contains("RUN-ARTIFACT-NOT-FETCHED test-results: HTTP 410: Gone"),
        "{said}"
    );
    assert!(!said.contains("uploaded no JUnit results"), "{said}");
    assert!(!said.contains("no test named"), "{said}");
}

// A request that names only checks, whose run the engine cut for its time, is said that it was cut, and not that its
// test results are missing. Fails where the cut is said with the sentence.
#[tokio::test]
async fn a_request_that_names_only_checks_cut_for_its_time_is_said_so_and_not_that_results_are_missing() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    let lint = Check {
        runner: Some("runner-1".to_string()),
        ..job("lint", Outcome::Broken("cancelled".to_string()), 9)
    };
    hub.github().fast(&head, vec![check("lint", Outcome::Pending)], None);
    hub.github().cancels_into(vec![lint]);
    hub.github().logged(9, &cancelled_log());
    let asked = named(&[], &["lint"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(said.contains("the run did not complete within"), "{said}");
    assert!(!said.contains("uploaded no JUnit results"), "{said}");
    assert!(!said.contains("no test named"), "{said}");
}

// A request that names only checks, where one passed check uploaded JUnit and another passed check sent no file, is said
// that no test was named, which job sent the JUnit, and that the engine cannot tell whether the other check has test
// results. Fails where the run is said nothing of its files, or where the other check is not said unknown.
#[tokio::test]
async fn a_request_that_names_only_checks_says_which_job_sent_junit_beside_a_passed_check_that_sent_none() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.checks = ["lint", "all-rust-tests"].map(String::from).to_vec();
    });
    let head = hub.committed().await;
    let files = vec![(
        "all-rust-tests/junit.xml".to_string(),
        br#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.12"/></testsuite></testsuites>"#
            .to_vec(),
    )];
    let jobs = vec![
        job("lint", Outcome::Passed, 6),
        job("all-rust-tests", Outcome::Passed, 7),
    ];
    let (said, _) = run_with(&hub, &head, jobs, files, &named(&[], &["lint", "all-rust-tests"])).await;
    assert!(
        said.contains(
            "2 of the 2 checks passed; no test named; test result files came from all-rust-tests; no result file came \
             from lint, and the engine cannot tell whether they have test results."
        ),
        "{said}"
    );
    assert!(!said.contains("no test named, no test result file"), "{said}");
    assert!(!said.contains("uploaded no JUnit results"), "{said}");
}

// A request that names only checks, where every passed check uploaded its JUnit file, is said which jobs sent them and
// nothing unknown, since no passed check is without its file. Fails where a passed check is said unknown though all of
// them came.
#[tokio::test]
async fn a_request_that_names_only_checks_says_which_job_sent_junit_where_every_passed_check_sent_one() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.checks = ["all-rust-tests"].map(String::from).to_vec();
    });
    let head = hub.committed().await;
    let files = vec![(
        "all-rust-tests/junit.xml".to_string(),
        br#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.12"/></testsuite></testsuites>"#
            .to_vec(),
    )];
    let (said, _) = run_with(
        &hub,
        &head,
        vec![job("all-rust-tests", Outcome::Passed, 7)],
        files,
        &named(&[], &["all-rust-tests"]),
    )
    .await;
    assert!(
        said.contains("1 of the 1 checks passed; no test named; test result files came from all-rust-tests."),
        "{said}"
    );
    assert!(!said.contains("cannot tell"), "{said}");
    assert!(!said.contains("no result file came"), "{said}");
}

// A request that names only checks, where one passed check sent its file, another passed check sent none, and a failed
// check sent none, is said the passed check that sent none as unknown, and not the failed one. The failed check is one of
// the checks that did not pass, so it is not among the 2 that passed in "2 of the 3 checks passed". Fails where the failed
// check is named among those whose results are unknown.
#[tokio::test]
async fn a_request_that_names_only_checks_says_unknown_only_for_the_passed_check_that_sent_none() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.checks = ["lint", "all-rust-tests", "page"].map(String::from).to_vec();
    });
    let head = hub.committed().await;
    let files = vec![(
        "all-rust-tests/junit.xml".to_string(),
        br#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.12"/></testsuite></testsuites>"#
            .to_vec(),
    )];
    let jobs = vec![
        job("lint", Outcome::Passed, 6),
        job("all-rust-tests", Outcome::Passed, 7),
        job("page", Outcome::Failed("failure".into()), 9),
    ];
    let (said, _) = run_with(
        &hub,
        &head,
        jobs,
        files,
        &named(&[], &["lint", "all-rust-tests", "page"]),
    )
    .await;
    assert!(
        said.contains(
            "2 of the 3 checks passed; no test named; test result files came from all-rust-tests; no result file came \
             from lint, and the engine cannot tell whether they have test results."
        ),
        "{said}"
    );
}

// A request that names only checks, with one check passed and one failed and no artifact at all, is said that no test was
// named and no test result file came, beside the count of the checks that passed.
#[tokio::test]
async fn a_request_that_names_only_checks_says_no_test_named_beside_a_passed_check_and_a_failed_one() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.checks = ["lint", "page"].map(String::from).to_vec();
    });
    let head = hub.committed().await;
    let jobs = vec![
        job("lint", Outcome::Passed, 1),
        job("page", Outcome::Failed("failure".into()), 2),
    ];
    hub.github().fast(&head, jobs, None);
    let said = hub
        .named_check(&named(&[], &["lint", "page"]))
        .await
        .unwrap()
        .expect("said");
    assert!(
        said.contains("1 of the 2 checks passed; no test named, no test result file."),
        "{said}"
    );
}

// A request that names only checks, where one check passed and another was cut short for its time, and the passed check
// uploaded only its seconds, is said the cut and not that no test was named: the run did not finish, so it says its cut
// alone. Fails where the sentence is said beside the cut.
#[tokio::test]
async fn a_request_that_names_only_checks_cut_short_beside_a_passed_check_is_not_said_no_test_named() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.too_long = "1s".to_string();
        ci.fast.checks = ["lint", "page"].map(String::from).to_vec();
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    let files = vec![(
        "lint/lint.seconds.csv".to_string(),
        b"command,step,unit,seconds\nlint,clippy,,12.5\n".to_vec(),
    )];
    let lint = Check {
        labels: vec!["self-hosted".to_string(), "github".to_string()],
        ..job("lint", Outcome::Passed, 6)
    };
    let page = Check {
        runner: Some("runner-1".to_string()),
        ..job("page", Outcome::Broken("cancelled".to_string()), 9)
    };
    hub.github().fast(
        &head,
        vec![lint.clone(), check("page", Outcome::Pending)],
        Some(("test-results", files)),
    );
    // A cancelled run lists each job as the cancel left it: the lint that passed before the cut, and the page it cut.
    hub.github().cancels_into(vec![lint, page]);
    hub.github().logged(9, &cancelled_log());
    let asked = named(&[], &["lint", "page"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    // A check passed, so the sentence is one that would be said were the run read as a finished one.
    assert!(said.contains("1 of the 2 checks passed"), "{said}");
    assert!(!said.contains("no test named"), "{said}");
    assert!(!said.contains("uploaded no JUnit results"), "{said}");
    assert!(said.contains("the run did not complete within"), "{said}");
}

// The jobs come first, then what did not pass, then the tests that passed, each with its time: a result cut short loses
// what passed first, which is what the agent least needs, and never the jobs. Where the names are few, nothing is left
// out of it.
#[tokio::test]
async fn the_jobs_and_what_did_not_pass_are_said_before_the_tests_that_passed_each_with_its_time() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let lint = Check {
        took: Some(192),
        queued: None,
        ..passed("lint")
    };
    let jobs = vec![lint, job("test", Outcome::Failed("failure".into()), 5)];
    hub.github().fast(&head, jobs, Some(("test-results", junit())));
    let asked = named(&["tools::tests::a", "tools::tests::b"], &["lint"]);
    let said = hub.named_check(&asked).await.unwrap().expect("run");
    assert!(
        said.starts_with(&format!(
            "The fast workflow ran on the commit {head} (https://github.example/actions/runs/1000): 1 of the 2 tests \
             passed; 1 of the 1 checks passed; failed jobs: test."
        )),
        "{said}"
    );
    let b = said.find("- tools::tests::b: failed in 0.3 s").expect("b");
    let a = said.find("- tools::tests::a: passed in 0.12 s").expect("a");
    assert!(b < a, "{said}");
    assert!(said.contains("assertion failed: said.is_empty()"), "{said}");
    let jobs = "The jobs:\n- lint: passed in 192 s https://github.example/checks/lint\n- test: failed (failure) in 60 \
                s https://github.example/checks/test";
    let at = said.find(jobs).expect("the jobs");
    assert!(at < b && b < a, "{said}");
    assert!(
        said.ends_with("The tests that passed:\n- tools::tests::a: passed in 0.12 s"),
        "{said}"
    );
    assert_eq!(
        hub.dispatched_as_said(),
        [Asked::Dispatch {
            workflow: "fast.yml".to_string(),
            branch: "main".to_string(),
            inputs: inputs(&head, "tools::tests::a\ntools::tests::b\n", Some("[\"lint\"]")),
        }]
    );
}

// A result longer than what a message gives is cut at its end: what is cut is tests, never the line of what the run
// came to or the jobs, even where one failed test said more than the whole bound.
#[tokio::test]
async fn a_result_cut_at_its_end_keeps_its_first_line_and_its_jobs_whole() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let long = "x".repeat(30_000);
    let xml = format!(
        r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.1"><failure message="no">{long}</failure></testcase></testsuite></testsuites>"#
    );
    hub.github().fast(
        &head,
        vec![passed("lint"), job("test", Outcome::Failed("failure".into()), 5)],
        Some(("test-results", vec![("test.xml".to_string(), xml.into_bytes())])),
    );
    let said = hub
        .named_check(&named(&["tools::tests::a"], &["lint"]))
        .await
        .unwrap()
        .expect("run");
    let given = tool().given.expect("the words say how much a result gives");
    assert!(
        said.len() > given.bound,
        "the result is longer than the bound: {} bytes",
        said.len()
    );
    let cut = given.cut_with(&said, |_, _| "(cut)".to_string());
    assert!(cut.len() < said.len() && cut.ends_with("(cut)"), "it was cut");
    assert!(cut.starts_with("The fast workflow ran on the commit"), "{cut:.300}");
    assert!(
        cut.contains(
            "The jobs:\n- lint: passed in 60 s https://github.example/checks/lint\n- test: failed (failure) in 60 s"
        ),
        "{cut:.800}"
    );
    assert!(
        cut.contains("The tests that did not pass:\n- tools::tests::a: failed"),
        "{cut:.800}"
    );
}

// A job says how it ended and, where it ran to a conclusion, its wall time; one that did not run, did not finish or was
// cancelled says so in place of a time, and a job that did not run is no check that came to anything.
#[tokio::test]
async fn each_job_is_said_with_how_it_ended_and_its_wall_time_or_why_it_has_none() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.checks = ["lint", "page", "docs", "test"].map(String::from).to_vec();
    });
    let head = hub.committed().await;
    let jobs = vec![
        Check {
            took: Some(192),
            queued: None,
            ..passed("lint")
        },
        check("page", Outcome::Broken("cancelled".into())),
        check("docs", Outcome::Skipped),
        Check {
            took: None,
            queued: None,
            ..passed("test")
        },
    ];
    hub.github().fast(&head, jobs, Some(("test-results", junit_green())));
    let every = named(&["tools::tests::a"], &["lint", "page", "docs", "test"]);
    let said = hub.named_check(&every).await.unwrap().expect("run");
    assert!(said.contains("; 2 of the 3 checks passed."), "{said}");
    assert!(
        said.contains(
            "The jobs:\n\
             - lint: passed in 192 s https://github.example/checks/lint\n\
             - page: ended without judging the code (cancelled) https://github.example/checks/page\n\
             - docs: did not run https://github.example/checks/docs\n\
             - test: passed (GitHub gives no time for it) https://github.example/checks/test"
        ),
        "{said}"
    );
}

// The fast workflow's run says every job it ran, the one named and the one that did not run alike.
#[tokio::test]
async fn the_fast_workflows_run_says_every_job_of_it_and_a_check_named_that_it_has_none_of() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![
        Check {
            took: Some(95),
            queued: None,
            ..passed("test")
        },
        check("lint", Outcome::Skipped),
    ];
    hub.github().fast(&head, jobs, Some(("test-results", junit_green())));
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(
        said.contains(
            "The jobs:\n- test: passed in 95 s https://github.example/checks/test\n\
             - lint: did not run https://github.example/checks/lint"
        ),
        "{said}"
    );
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![passed("test")], None);
    let said = hub.named_check(&named(&[], &["lint"])).await.unwrap().expect("run");
    assert!(
        said.ends_with(
            "- test: passed in 60 s https://github.example/checks/test\n- lint: the run has no job of that name"
        ),
        "{said}"
    );
}

#[tokio::test]
async fn nothing_can_be_run_where_the_project_declares_no_workflows() {
    let hub = Hub::new().with(|config| config.ci = None);
    hub.committed().await;
    let said = hub.named_check(&named(&["a"], &[])).await.unwrap().expect("said");
    assert_eq!(
        said,
        "Nothing was run: the project declares no workflows, so nothing can be run through run_tests."
    );
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
    assert!(hub.trials().is_empty());
}

// Only what is named is run: a request that names neither a test nor a check, a commit alone included, runs nothing, and
// pushes nothing, whatever the project's workflows are.
#[tokio::test]
async fn a_request_that_names_neither_a_test_nor_a_check_runs_nothing_and_pushes_nothing() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let commit_alone = Named {
        commit: Some(head),
        ..Named::default()
    };
    for nothing in [Named::default(), commit_alone] {
        let said = hub.named_check(&nothing).await.unwrap().expect("said");
        assert_eq!(
            said,
            "Nothing was run: you named no test and no check, and only what is named is run. Name what to run, and ask \
             again. Nothing was pushed."
        );
    }
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
    assert!(hub.trials().is_empty());
}

// A request from a worktree that is off the work's branch is refused before anything is read or pushed, in the tool's
// words for it with where the worktree is and the branch it should be on, as a refusal and not as a check that could not
// be run.
#[tokio::test]
async fn a_request_from_a_worktree_off_the_works_branch_runs_nothing_and_says_where_it_is() {
    let hub = Hub::new();
    hub.committed().await;
    let place = hub.place();
    crate::git::tests::run(&place.dir, &["switch", "-q", "-c", "elsewhere"]);
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("said");
    let (dir, branch) = (place.dir.display().to_string(), place.reference());
    let expected = flow::agents::fill(
        &tool().github.expect("words").not_on_branch,
        &[("dir", &dir), ("at", "refs/heads/elsewhere"), ("branch", &branch)],
    );
    assert_eq!(said, expected);
    assert!(said.ends_with("Nothing was pushed."), "{said}");
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
}

// A request that names nothing is told that a measurement may be named where the project declares one, in the words
// the tool's own words use for it, and told nothing of measurements where it declares none.
#[tokio::test]
async fn a_request_that_names_nothing_says_a_measurement_may_be_named_only_where_the_project_declares_one() {
    let hub = Hub::new().with(measuring);
    hub.committed().await;
    let said = hub.named_check(&Named::default()).await.unwrap().expect("said");
    assert!(
        said.starts_with("Nothing was run: you named no test and no check, and only what is named is run."),
        "{said}"
    );
    assert!(
        said.contains("Add `\"measure\": [")
            && said.contains("to run measurements this project declares on `commit`: `compare`,"),
        "{said}"
    );
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
    let hub = Hub::new();
    hub.committed().await;
    let said = hub.named_check(&Named::default()).await.unwrap().expect("said");
    assert!(!said.contains("measure"), "{said}");
}

#[tokio::test]
async fn a_workflow_that_runs_where_the_installation_has_no_runner_is_held() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec!["14900K".to_string()];
    });
    hub.committed().await;
    let failed = hub.named_failed(&named(&["a"], &[])).await.expect_err("held");
    assert_eq!(
        failed.why,
        "Nothing was run: the workflow runs on 14900K, and this installation has only github."
    );
    assert_eq!(
        failed.hindrance.map(|hindrance| hindrance.obstacle),
        Some(Obstacle::NoRunner)
    );
    assert!(hub.dispatched().is_empty());
    let hub = Hub::new().with(|config| config.runners = vec!["github".to_string(), "14900K".to_string()]);
    let head = hub.committed().await;
    hub.github().fast(&head, vec![], Some(("test-results", junit())));
    assert!(
        hub.named_check(&named(&["tools::tests::a"], &[]))
            .await
            .unwrap()
            .is_some()
    );
}

// A request that also names a workflow runs it by pushing the commit: held for a runner, it pushes nothing all the same.
#[tokio::test]
async fn a_request_naming_a_workflow_held_for_a_runner_pushes_no_test_branch() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec!["14900K".to_string()];
    });
    hub.committed().await;
    let asked = Named {
        workflows: vec!["nightly.yml".to_string()],
        ..named(&["tools::tests::a"], &[])
    };
    let failed = hub.named_failed(&asked).await.expect_err("held");
    assert_eq!(
        failed.hindrance.map(|hindrance| hindrance.obstacle),
        Some(Obstacle::NoRunner)
    );
    assert!(hub.trials().is_empty(), "no test branch is pushed");
}

// The runners the installation has are what the settings last gave the host: a workflow held for a runner the
// installation lacked is run by the same host once the settings put in force give it the runner. Fails where the host
// keeps the runners it was made with.
#[tokio::test]
async fn a_workflow_held_for_a_runner_is_run_by_the_same_host_once_the_settings_give_the_runner() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec!["14900K".to_string()];
    });
    let head = hub.committed().await;
    hub.github().fast(&head, vec![], Some(("test-results", junit())));
    let failed = hub
        .named_failed(&named(&["tools::tests::a"], &[]))
        .await
        .expect_err("held");
    assert!(
        failed.why.starts_with("Nothing was run: the workflow runs on 14900K"),
        "{failed}"
    );
    hub.host.take(crate::host::github::Tuned {
        runners: vec!["github".to_string(), "14900K".to_string()],
        ..(*hub.host.tuned()).clone()
    });
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("said");
    assert!(said.contains("- tools::tests::a: passed"), "{said}");
    assert_eq!(hub.github().runners_asked(), 0, "a first run lists no runners");
}

// The work's branch may hold no file of the workflow, or one of its own making: the run is always asked for on main,
// by main's file, with the commit to test given, and the commit is pushed to a branch of its own that is gone once the
// result is read: nothing stays on GitHub but main.
#[tokio::test]
async fn the_workflow_is_run_by_mains_file_with_the_commit_given_and_nothing_stays_pushed() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![], Some(("test-results", junit())));
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(said.contains("- tools::tests::a: passed in 0.12 s"), "{said}");
    let branches = run(
        &hub.github().bare,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    );
    assert_eq!(branches, "main", "the branch pushed for the run is deleted");
    assert!(
        hub.github()
            .asked()
            .iter()
            .any(|a| matches!(a, Asked::Delete(name) if name.starts_with("wf-try/"))),
        "it was deleted by asking GitHub"
    );
}

// A request that asks for the lock files beside tests has the engine make the lock commit first, which the work's branch
// is then at: the host, asked for the tests, runs that commit and none before it. The host here is GitHub's, its API in
// memory over a repository on disk; the lock step is the engine's own.
#[tokio::test]
async fn tests_named_after_the_lock_files_run_on_the_commit_the_lock_step_made() {
    use crate::tools::Locking;
    use crate::tools::lock::{Update, Updated, update};
    let hub = Hub::new();
    let before = hub.committed().await;
    let locking = Locking {
        entries: vec![flow::agents::Lock {
            command: "echo resolved > a.lock".to_string(),
            files: vec!["a.lock".to_string()],
        }],
        ..Locking::none()
    };
    let words = tool()
        .lock
        .expect("the file of run_tests says what it tells of the lock files");
    let place = hub.place();
    let work = branch(&place);
    let repository = Mutex::new(());
    let request = Update {
        project: &hub.repo.project,
        repository: &repository,
        branch: &work,
        words: &words,
        may_change: true,
        asking: hub.call(),
        kept: &work::Work::default(),
    };
    let lock = Named {
        lock: true,
        ..Named::default()
    };
    let made = update(&locking, &request, &lock, &mut Stop::never())
        .await
        .expect("the lock step is carried out");
    let Updated::Standing { commit, .. } = made else {
        panic!("the lock step did not select a commit: {made:?}");
    };
    let after = run(&place.dir, &["rev-parse", "HEAD"]);
    assert_ne!(after, before, "the lock step made a commit");
    assert_eq!(commit, after);
    let later = crate::git::tests::commit(&place.dir, "after-lock.txt", "After the lock step.\n");
    assert_ne!(later, after);
    hub.github().fast(&after, vec![], Some(("test-results", junit())));
    let check = Named {
        lock_commit: Some(commit),
        ..named(&["tools::tests::a"], &[])
    };
    let said = hub.named_check(&check).await.unwrap().expect("run");
    assert!(
        said.contains(&format!("The fast workflow ran on the commit {after}")),
        "{said}"
    );
    assert!(
        hub.trials().is_empty(),
        "the call's own branch is gone once its result is read"
    );
}

// With no runner of its kind online, the run is listed at once, queued: once the start is waited for it is cancelled,
// and what asked is held, not failed, the timeout of a run not being waited for. The window passes on the stopped
// clock.
#[tokio::test]
async fn a_run_no_runner_took_is_cancelled_and_holds_what_asked() {
    let hub = super::queued::on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github().queue_runs();
    let began = std::time::Instant::now();
    let asked = named(&["a"], &[]);
    let (failed, ()) = tokio::join!(hub.named_failed(&asked), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let failed = failed.expect_err("not run");
    assert!(
        failed.why.starts_with(&format!("RUN-NO-RUNNER fast.yml {head} after ")),
        "{failed}"
    );
    assert!(
        failed
            .why
            .ends_with(" (https://github.example/actions/runs/1000) 14900k"),
        "{failed}"
    );
    assert_eq!(
        failed.hindrance,
        Some(decide::Hindrance {
            obstacle: Obstacle::NoRunner,
            retry: None
        })
    );
    assert!(
        began.elapsed() < Duration::from_secs(30),
        "the timeout was not waited for"
    );
    assert_eq!(hub.github().runners_asked(), 1, "the runners were asked after once");
    assert_eq!(cancelled(&hub), [1000]);
}

/// A call of the fast workflow on the runner `14900k`, whose first run no runner took and the engine cancelled.
async fn cancelled_for_want_of_a_runner(asked: &Named) -> (Hub, String, Asking) {
    let hub = super::queued::on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github().queue_runs();
    let call = hub.call();
    let (first, ()) = tokio::join!(hub.named_failed_as(asked, call), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    first.expect_err("not run");
    (hub, head, call)
}

// A call whose run was cancelled because no runner was online asks for no other run while none is: it is held again,
// saying so. Fails where the held call dispatches a run to cancel at each retry.
#[tokio::test]
async fn a_call_whose_run_was_cancelled_asks_for_no_new_run_while_no_runner_is_online() {
    let asked = named(&["tools::tests::a"], &[]);
    let (hub, head, call) = cancelled_for_want_of_a_runner(&asked).await;
    let again = hub.named_failed_as(&asked, call).await.expect_err("held");
    assert_eq!(again.why, format!("RUN-NO-RUNNER-YET fast.yml {head} 14900k"));
    assert_eq!(
        again.hindrance.map(|hindrance| hindrance.obstacle),
        Some(Obstacle::NoRunner)
    );
    assert_eq!(
        hub.dispatched().len(),
        1,
        "no run is asked for while no runner is online"
    );
}

// Once a runner is online, the same call asks for its run.
#[tokio::test]
async fn a_call_whose_run_was_cancelled_asks_for_a_new_run_once_a_runner_is_online() {
    let asked = named(&["tools::tests::a"], &[]);
    let (hub, head, call) = cancelled_for_want_of_a_runner(&asked).await;
    hub.github().lists_runners(super::queued::online(), None);
    hub.github().start_runs();
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit())));
    hub.named_failed_as(&asked, call).await.expect("run");
    assert_eq!(hub.dispatched().len(), 2);
}

// A run GitHub never lists, in the time the CI may take to start, is a fault of GitHub's for now: what asked is held, the
// run is not cancelled (there is none to cancel) and the timeout of a run is not waited for. The time passes on the
// stopped clock.
#[tokio::test]
async fn a_run_github_never_lists_holds_what_asked_as_a_fault_of_its_own() {
    let hub = super::queued::on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github().hide_runs();
    let began = std::time::Instant::now();
    let asked = named(&["a"], &[]);
    let (failed, ()) = tokio::join!(hub.named_failed(&asked), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let failed = failed.expect_err("not run");
    assert!(
        failed
            .why
            .starts_with(&format!("RUN-NOT-LISTED fast.yml {head} after ")),
        "{failed}"
    );
    assert_eq!(
        failed.hindrance,
        Some(decide::Hindrance {
            obstacle: Obstacle::Fault,
            retry: None
        })
    );
    assert!(
        began.elapsed() < Duration::from_secs(30),
        "the timeout was not waited for"
    );
    assert!(cancelled(&hub).is_empty(), "no run was listed to cancel");
}

// GitHub's own faults and its limit on the requests it takes keep a request from being run for now, at each place the
// host asks it: they hold what asked, with when it may be asked again where GitHub says, and nothing of them is said as
// the result of the tests.
#[tokio::test]
async fn a_fault_of_githubs_or_its_limit_holds_what_asked_and_says_nothing_of_the_tests() {
    for (refused, obstacle, retry) in [
        ("HTTP 503: Service Unavailable", Obstacle::Fault, None),
        ("HTTP 502: Bad Gateway", Obstacle::Fault, None),
        (
            "HTTP 429: Too Many Requests",
            Obstacle::Limit,
            Some(decide::Retry::In(60)),
        ),
    ] {
        let hub = Hub::new();
        hub.committed().await;
        hub.github().refuse_dispatch(refused);
        let failed = hub.named_failed(&named(&["a"], &[])).await.expect_err("held");
        assert_eq!(
            failed.hindrance,
            Some(decide::Hindrance { obstacle, retry }),
            "{refused}"
        );
    }
    // Any other refusal is the agent's to read, and holds nothing.
    let hub = Hub::new();
    hub.committed().await;
    hub.github().refuse_dispatch("HTTP 422: No ref found for: main");
    let failed = hub.named_failed(&named(&["a"], &[])).await.expect_err("refused");
    assert_eq!(failed.hindrance, None);
}

// A run that ended, whose results GitHub cannot give for now, holds what asked and is not said to have no results;
// asked again, it reads the same run, which no second one was asked for.
#[tokio::test]
async fn results_githubs_fault_keeps_from_being_read_hold_what_asked_and_are_read_by_asking_again() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![], Some(("test-results", junit_green())));
    hub.github().refuse_artifact(Some("HTTP 502: Bad Gateway"));
    let place = hub.place();
    let (at, request, call) = (branch(&place), named(&["tools::tests::a"], &[]), hub.call());
    let first = hub
        .host
        .run_tests(&at, &request, call, &tokio::sync::Mutex::new(()), &mut Stop::never())
        .await;
    let failed = first.expect_err("held");
    assert_eq!(
        failed.hindrance,
        Some(decide::Hindrance {
            obstacle: Obstacle::Fault,
            retry: None
        })
    );
    hub.github().refuse_artifact(None);
    let said = hub
        .host
        .run_tests(&at, &request, call, &tokio::sync::Mutex::new(()), &mut Stop::never())
        .await;
    assert!(said.expect("read").expect("run").contains("tools::tests::a"));
    assert_eq!(hub.dispatched().len(), 1, "one run on {head}");
}

// A run that ended, whose results GitHub refuses for a cause no wait mends, is said to have results that could not be
// fetched, with what GitHub said: the run is not said to have uploaded none.
#[tokio::test]
async fn results_githubs_refusal_keeps_from_being_read_are_said_to_be_unfetched() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![], Some(("test-results", junit_green())));
    hub.github().refuse_artifact(Some("HTTP 410: Gone"));
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(
        said.contains("RUN-ARTIFACT-NOT-FETCHED test-results: HTTP 410: Gone"),
        "{said}"
    );
    assert!(!said.contains("RUN-ARTIFACT-MISSING"), "{said}");
}

// The log of a job that failed with nothing in the results to say why is read to say it: where GitHub cannot give it
// for now, what asked is held and not told that the log could not be read; asked again, it reads the same run and the
// log.
#[tokio::test]
async fn a_log_githubs_fault_keeps_from_being_read_holds_what_asked_and_is_read_by_asking_again() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![job("test", Outcome::Failed("failure".into()), 5)], None);
    hub.github().refuse_log(Some("HTTP 503: Service Unavailable"));
    let place = hub.place();
    let (at, request, call) = (branch(&place), named(&["a"], &[]), hub.call());
    let first = hub
        .host
        .run_tests(&at, &request, call, &tokio::sync::Mutex::new(()), &mut Stop::never())
        .await;
    let failed = first.expect_err("held");
    assert_eq!(
        failed.hindrance,
        Some(decide::Hindrance {
            obstacle: Obstacle::Fault,
            retry: None
        })
    );
    hub.github().refuse_log(None);
    hub.github().logged(5, "the log of the job");
    let said = hub
        .host
        .run_tests(&at, &request, call, &tokio::sync::Mutex::new(()), &mut Stop::never())
        .await;
    assert!(said.expect("read").expect("run").contains("the log of the job"));
    assert_eq!(hub.dispatched().len(), 1, "one run on {head}");
}

// `gh` says nothing of GitHub's status where the network keeps it from reaching GitHub: the log is then not read for
// the network's failure, which holds what asked as a failure of GitHub's does, and not told that the log could not be
// read; asked again, it reads the same run and the log.
#[tokio::test]
async fn a_log_the_network_keeps_from_being_read_holds_what_asked_and_is_read_by_asking_again() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![job("test", Outcome::Failed("failure".into()), 5)], None);
    hub.github().refuse_log(Some(
        "gh api GET repos/o/r/actions/jobs/5/logs gave no answer (exit status: 1): error connecting to api.github.com\n\
         check your internet connection or https://githubstatus.com",
    ));
    let place = hub.place();
    let (at, request, call) = (branch(&place), named(&["a"], &[]), hub.call());
    let first = hub
        .host
        .run_tests(&at, &request, call, &tokio::sync::Mutex::new(()), &mut Stop::never())
        .await;
    let failed = first.expect_err("held");
    assert_eq!(
        failed.hindrance,
        Some(decide::Hindrance {
            obstacle: Obstacle::Network,
            retry: None
        })
    );
    hub.github().refuse_log(None);
    hub.github().logged(5, "the log of the job");
    let said = hub
        .host
        .run_tests(&at, &request, call, &tokio::sync::Mutex::new(()), &mut Stop::never())
        .await;
    assert!(said.expect("read").expect("run").contains("the log of the job"));
    assert_eq!(hub.dispatched().len(), 1, "one run on {head}");
}

// Hold the final jobs reply on the stopped clock. The download must start in the same poll as the jobs read,
// and the result must still include both the test and the skipped job, from one read of each.
#[tokio::test]
async fn a_completed_run_downloads_once_while_its_final_jobs_are_in_flight() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("test"), check("lint", Outcome::Skipped)],
        Some(("test-results", junit_green())),
    );
    hub.github().delay_next_jobs(Duration::from_secs(20));
    let asked = named(&["tools::tests::a"], &["lint"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), async {
        stopped_once_asked(&hub, 1).await;
        until("the final jobs read", || !hub.github().jobs_looked().is_empty()).await;
        assert!(
            hub.github().calls().contains(&"artifact"),
            "the download waited for the jobs"
        );
    });
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(
        said.contains("tools::tests::a: passed") && said.contains("lint: did not run"),
        "{said}"
    );
    assert_eq!(hub.github().jobs_looked().len(), 1);
    assert_eq!(
        hub.github().calls().iter().filter(|&&call| call == "artifact").count(),
        1
    );
}

// A run not complete in the time a run may take is cancelled, and said as what it found once GitHub has ended it: each
// job as it ended, the one it cancelled said so, and no test's result known. The time passes on the stopped clock.
#[tokio::test]
async fn a_run_past_its_time_is_cancelled_and_said_with_its_jobs_as_they_ended() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "1s".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    let jobs = vec![check("lint", Outcome::Pending)];
    hub.github().fast(&head, jobs, Some(("test-results", junit())));
    let asked = named(&["a"], &["lint"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(
        said.contains("the run did not complete within 1 second, the time it may take, and the engine cancelled it"),
        "{said}"
    );
    assert!(
        said.contains("- test: ended without judging the code (cancelled)") && !said.contains(": not complete"),
        "{said}"
    );
    assert!(
        hub.github().asked().contains(&Asked::Cancel(1000)),
        "the run is cancelled"
    );
    assert!(!hub.github().calls().contains(&"artifact"), "no results for a timeout");
}

// A job in progress at the limit may finish before the cancel takes effect, as one did in 18 seconds: the run is waited
// for once it is cancelled, and the job is said as it ended, passed, not as it stood when the cancel was asked. The run
// ended by itself, so its results are read. The time a run may take passes on the stopped clock; the one test of a
// cancel that takes effect late.
#[tokio::test]
async fn a_job_that_passes_after_the_cancel_was_asked_is_said_passed() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "1s".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().hold_cancels();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asked = named(&["tools::tests::a"], &["lint"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), async {
        stopped_once_asked(&hub, 1).await;
        // The job passes once the cancel was asked, not before.
        until("the cancel asked", || {
            hub.github().asked().contains(&Asked::Cancel(1000))
        })
        .await;
        hub.github()
            .fast(&head, vec![passed("lint")], Some(("test-results", junit_green())));
        hub.github().finish_runs();
    });
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(said.contains("- lint: passed"), "{said}");
    assert!(
        !said.contains(": not complete") && !said.contains("did not complete within"),
        "{said}"
    );
    assert!(said.contains("1 of the 1 tests passed"), "{said}");
}

// GitHub's list of jobs may still say a job is in progress for a moment after it says the run has completed: the jobs
// are read again until none is, and the run is given back with them ended.
#[tokio::test]
async fn a_completed_run_whose_jobs_still_read_in_progress_is_read_again_until_they_end() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asked = named(&["tools::tests::a"], &["lint"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), async {
        // The run completes while its job reads in progress, and the engine reads the job again before it passes.
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        hub.github().finish_runs();
        let seen = hub.github().jobs_looked().len();
        until("a look at its jobs after the run completed", || {
            hub.github().jobs_looked().len() > seen
        })
        .await;
        hub.github()
            .fast(&head, vec![passed("lint")], Some(("test-results", junit_green())));
    });
    let said = said.expect("said").expect("run");
    assert!(
        said.contains("- lint: passed") && !said.contains(": not complete"),
        "{said}"
    );
}

// Where a cancel never takes effect, a job stays in progress and GitHub does not end the run: the run is given back
// after the time it may take, with its job as it stands, and says that GitHub had not ended it. The waits, the time the
// run may take and then the same again for the cancel, pass on the stopped clock; the one test of the bound of the wait
// for a run cancelled and not ended.
#[tokio::test]
async fn a_run_whose_cancel_never_takes_effect_is_given_back_after_the_time_it_may_take_with_its_jobs_as_they_stand() {
    let (began, real) = (tokio::time::Instant::now(), std::time::Instant::now());
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "1s".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().hold_cancels();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asked = named(&["tools::tests::a"], &["lint"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(
        said.contains(
            "the run did not complete within 1 second, the time it may take, and the engine cancelled it, but GitHub \
             had not ended it"
        ),
        "{said}"
    );
    assert!(said.contains("- lint: not complete"), "{said}");
    super::assert_within_stopped(began, real);
}

// A job is said not complete only where the run was given back before it ended: the word for a job in progress and one
// that waits for a runner.
#[test]
fn a_job_that_has_not_ended_is_said_not_complete() {
    let words = tool().result.expect("the words of a result");
    for outcome in [Outcome::Pending, Outcome::Queued] {
        assert_eq!(
            super::super::fast::job_line(&words, &check("deploy", outcome)),
            "- deploy: not complete https://github.example/checks/deploy"
        );
    }
}

// A run that came to nothing a result can count, with no job counted either, is not said by an empty ending.
#[tokio::test]
async fn a_run_with_no_result_that_was_read_says_so_in_its_first_line() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, Vec::new(), None);
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .expect("said")
        .expect("run");
    assert!(
        said.starts_with(&format!(
            "The fast workflow ran on the commit {head} (https://github.example/actions/runs/1000): no result was read."
        )),
        "{said}"
    );
    assert!(!said.contains("): ."), "{said}");
}

// GitHub's refusal of the run, whatever its words, "No ref found" or that the workflow takes no such request, is
// said once as GitHub's, with nothing else pushed or run in its place.
#[tokio::test]
async fn a_refusal_to_run_a_workflow_is_said_once_as_githubs() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().refuse_dispatch("HTTP 422: No ref found for: main");
    let why = hub.named_check(&named(&["a"], &[])).await.expect_err("not run");
    assert_eq!(
        why,
        format!("RUN-DISPATCH-REFUSED fast.yml main {head}: HTTP 422: No ref found for: main")
    );
    assert_eq!(hub.dispatched().len(), 1, "asked once");
}

// Another request of the same work asks for a run of the same commit just after this one: each reads the run it asked
// for, told by its own value in the run's name, never the newest.
#[tokio::test]
async fn a_request_reads_the_run_it_asked_for_where_another_asked_for_one_after_it() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![], Some(("test-results", junit())));
    hub.github().another_call_after_each();
    let said = hub
        .named_check(&named(&["tools::tests::a"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(
        said.starts_with(&format!(
            "The fast workflow ran on the commit {head} (https://github.example/actions/runs/1000): 1 of the 1 tests \
             passed; tests you did not name that did not pass: 1."
        )),
        "{said}"
    );
    assert!(!said.contains(super::super::fake::ANOTHER_CALLS), "{said}");
}

// What a test said is kept whole, however long.
#[tokio::test]
async fn what_a_failed_test_said_is_kept_whole() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let said: String = (0..70).map(|n| format!("line {n:02} {}\n", "x".repeat(90))).collect();
    let xml = format!(
        r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b" time="0.3"><failure message="m">{said}</failure></testcase></testsuite></testsuites>"#
    );
    let files = vec![("junit.xml".to_string(), xml.into_bytes())];
    hub.github().fast(&head, Vec::new(), Some(("test-results", files)));
    let told = hub
        .named_check(&named(&["tools::tests::b"], &[]))
        .await
        .unwrap()
        .expect("run");
    assert!(told.len() > crate::process::TAIL, "{}", told.len());
    assert!(told.contains("line 00 ") && told.contains("line 69 "), "{told}");
    assert!(!told.contains("left out"), "{told}");
}

/// The measurement `compare`, as the tests' project declares it where it measures: `measure.yml` on the machine
/// `14900k`, which the installation has, given the commit, the commit the change began from, the call, both commits in
/// one input and the slice in another, letting an agent set `passes`, comparing the sides `base` (the reference),
/// `twin` and `head`, and reporting the requests a second, which decide to 2 in a hundred, and the 99th percentile of
/// each piece in `bench.csv` of the artifact `measurement`.
pub(super) fn measuring(config: &mut Config) {
    let pairs = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    };
    let compare = flow::agents::Measurement {
        about: "the commit against where its change began".to_string(),
        workflow: "measure.yml".to_string(),
        runners: vec!["14900k".to_string()],
        too_long: "1m".to_string(),
        slice_rounds: None,
        sides: vec!["base".to_string(), "twin".to_string(), "head".to_string()],
        reference: "base".to_string(),
        twin: "twin".to_string(),
        resolution: BTreeMap::from([("rps".to_string(), flow::agents::Resolution(0.02))]),
        inputs: pairs(&[
            ("commit", "{commit}"),
            ("base", "{base}"),
            ("call", "{call}"),
            ("runner", "{runner}"),
            ("gate", "{gate}"),
            ("revisions", "base={base} head={commit}"),
            ("slice", "{first} {rounds} {pieces}"),
        ]),
        open: vec!["passes".to_string()],
        artifact: "measurement".to_string(),
        file: "bench.csv".to_string(),
        metrics: pairs(&[("rps", "requests/s"), ("p99_ms", "ms")]),
        cores: Some(1),
    };
    let ci = config.ci.as_mut().expect("a declaration");
    ci.measure.insert("compare".to_string(), compare);
    config.runners.push("14900k".to_string());
}

/// A request that names these measurements, setting none of their inputs.
pub(super) fn measured(names: &[&str]) -> Named {
    Named {
        measure: (names.iter())
            .map(|name| Measure {
                name: name.to_string(),
                inputs: BTreeMap::new(),
                resolution: BTreeMap::new(),
            })
            .collect(),
        ..Named::default()
    }
}

/// The twin's requests a second over the base's 150,000 in six rounds running: its least under 1 and its greatest over.
pub(super) const TWIN: [f64; 6] = [149900.0, 150100.0, 150000.0, 149950.0, 150050.0, 150000.0];

/// What `bench.csv` of a slice holds: a row of each side for each of its rounds and pieces, the base's requests a second
/// 150,000, the twin's about it, and the head's those `head` gives in each round of 6 running; the 99th percentile
/// 0.31 ms and the head's 0.29; every run a second.
pub(super) fn bench(rounds: std::ops::RangeInclusive<u32>, pieces: &[&str], head: [f64; 6]) -> String {
    let mut text = "side,round,piece,took,rps,p99_ms\n".to_string();
    for round in rounds {
        let at = ((round - 1) % 6) as usize;
        for piece in pieces {
            text.push_str(&format!("base,{round},{piece},1,150000,0.31\n"));
            text.push_str(&format!("twin,{round},{piece},1,{},0.31\n", TWIN[at]));
            text.push_str(&format!("head,{round},{piece},1,{},0.29\n", head[at]));
        }
    }
    text
}

/// A head whose requests a second are 7.3 in a hundred over the base's in every round: told apart at the first look.
pub(super) const FASTER: [f64; 6] = [161000.5; 6];

/// What the first slice of `compare` writes: six rounds of the piece `set`, whose head is told apart at once.
pub(super) fn first_slice() -> String {
    bench(1..=6, &["set"], FASTER)
}

/// What a run of `compare` uploads: the host's description beside `bench.csv`.
pub(super) fn uploaded(bench: &str) -> Vec<(String, Vec<u8>)> {
    vec![
        ("host.txt".to_string(), b"cpus: 32".to_vec()),
        ("bench.csv".to_string(), bench.as_bytes().to_vec()),
    ]
}

/// What the first slice of `compare` uploads, which ends every piece.
pub(super) fn timings() -> Vec<(String, Vec<u8>)> {
    uploaded(&first_slice())
}

/// Main moves on GitHub, as other works merge, and the host fetches it: its head now.
async fn main_moves(hub: &Hub) -> String {
    let other = hub.repo.data.join("other");
    run(
        &hub.repo.data,
        &["clone", "-q", &hub.github().bare.display().to_string(), "other"],
    );
    run(&other, &["config", "user.name", "Someone"]);
    run(&other, &["config", "user.email", "someone@example.com"]);
    let moved = commit(&other, "weather.txt", "Sunny.\n");
    run(&other, &["push", "-q", "origin", "main"]);
    assert_eq!(hub.host.main().await, Ok(moved.clone()));
    moved
}

/// A clock that stands at one time.
pub(super) struct Standing;

impl service::Clock for Standing {
    fn now(&self) -> Result<work::Time, String> {
        Ok(work::Time(1_700_000_000_000))
    }
}

// A measurement named runs its first slice, on main's file, with the inputs its declaration gives, the commit, the
// commit the work's change began from (not main's head once main has moved on), the run's own value and the slice, its
// first six rounds of every piece, filled in, and the inputs the request sets beside them. A slice that ends every piece
// is its last. What it said is its slices and rounds, what it held, the resolution its comparisons were judged by, each
// comparison and twin's line, how many ended as changed against chance, each slice's jobs, and what it measured as the
// file holds it. Milliseconds alone, a repository on disk and GitHub in memory; the one test of a measurement's inputs
// and of how its whole result is said.
#[tokio::test]
async fn a_measurement_named_runs_its_workflow_with_the_inputs_declared_and_set_and_what_it_measured_is_said() {
    // The machines read a clock that stands, so that what the measurement held of its machine is the same each run.
    let hub = Hub::new()
        .with(measuring)
        .with(|config| config.machines = Arc::new(Machines::new(Arc::new(Standing))));
    let head = hub.committed().await;
    let began = run(&hub.place().dir, &["rev-parse", "HEAD~1"]);
    let moved = main_moves(&hub).await;
    assert_ne!(moved, began, "main has moved past where the change began");
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let mut asked = measured(&["compare"]);
    asked.measure[0].inputs.insert("passes".to_string(), "6".to_string());
    let said = hub.named_check(&asked).await.unwrap().expect("nothing stopped it");
    assert_eq!(
        said,
        format!(
            "The measurement compare ran measure.yml on the commit {head}, whose change began from {began}, in 1 \
             slice(s), 6 rounds run and 6 judged: every job of every slice passed.\n\n\
             It held the machine 14900k in 1 turn(s), 0 seconds in all, after waiting 0 seconds in all for them, and \
             timed on 1 core(s). It stopped because every piece ended.\n\n\
             `rps` is judged to 2 in a hundred of the reference's value, as the declaration gives it.\n\n\
             The comparisons, each a side's value over the reference's, round by round, with the interval at 95 in a \
             hundred of the median of those ratios, as parts in a hundred off 1. Where the twin of a deciding metric \
             holds no 1 but lies within the resolution, a verdict must also clear its farther end's distance from 1:\n\
             - set, `p99_ms`, head over base, 6 rounds: medians 0.29 over 0.31 ms; -6.45 to -6.45; reported, deciding \
             nothing\n\
             - set, `p99_ms`, twin over base, 6 rounds: medians 0.31 over 0.31 ms; +0.00 to +0.00; the twin: its \
             interval holds 1\n\
             - set, `rps`, head over base, 6 rounds: medians 161000.5 over 150000 requests/s; +7.33 to +7.33; higher\n\
             - set, `rps`, twin over base, 6 rounds: medians 150000 over 150000 requests/s; -0.07 to +0.07; the twin: \
             its interval holds 1\n\n\
             1 of the 1 comparisons that decide ended higher or lower, and 0 of their twins' intervals held no 1 at \
             their last look. Where nothing changed, chance alone ends about 0.03 of them higher or lower at the first \
             look, and each later look adds a little to that.\n\n\
             The jobs of slice 1, rounds 1 to 6 (https://github.example/actions/runs/1000):\n\
             - bench: passed in 60 s https://github.example/checks/bench\n\n\
             What the slices wrote to bench.csv, whose metrics are `p99_ms` in ms, `rps` in requests/s:\n\
             Slice 1, 18 rows, kept in `measurement_rows`.\n\
             Read kept rows with `query`: `timed` where work = {}, asking = 'call/1', measure = 'compare', again = 0.",
            WORK.0
        )
    );
    assert_eq!(
        hub.dispatched_as_said(),
        [Asked::Dispatch {
            workflow: "measure.yml".to_string(),
            branch: "main".to_string(),
            inputs: vec![
                ("base".to_string(), began.clone()),
                ("call".to_string(), "<call>".to_string()),
                ("commit".to_string(), head.clone()),
                ("gate".to_string(), "yes".to_string()),
                ("revisions".to_string(), format!("base={began} head={head}")),
                ("runner".to_string(), "14900k".to_string()),
                ("slice".to_string(), "1 6 ".to_string()),
                ("passes".to_string(), "6".to_string()),
            ],
        }]
    );
    assert_eq!(hub.opened(), 0, "no pull request is opened for a run");
    assert!(hub.trials().is_empty(), "nothing stays pushed: {:?}", hub.trials());
}

/// What the engine gave each run of a measurement's workflow as the input `gate`, in the order the runs were asked for:
/// one text for each run that was given the input.
pub(super) fn gates_dispatched(hub: &Hub) -> Vec<String> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == "gate"),
            _ => None,
        })
        .map(|(_, value)| value)
        .collect()
}

// A measurement that may run on a machine that takes the gate, a self-hosted one the installation does not name
// engine-only, and holds no `{gate}` in its inputs is refused before anything is pushed or asked for, in words that
// name the measurement and the machine: its workflow could not be told to take the gate, and the measurement would be
// timed beside the machine's other jobs unseen. The refusal does not wait for the pick between the machines it may run
// on: it holds where only one of two takes the gate, and its words name that one, though the other is listed first.
// One that runs only on GitHub's own machines is not refused with none, and is given the input empty where it holds the
// place. Fails where the request runs on the machine, where the words name neither the measurement nor the machine that
// takes the gate, or where the one on GitHub is refused or told `yes`. Milliseconds alone.
#[tokio::test]
async fn a_measurement_that_may_take_the_gate_and_holds_no_place_for_it_is_refused_and_one_that_may_not_is_told_none() {
    fn without_the_place(config: &mut Config) {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("compare").inputs.remove("gate");
    }
    // It may run on the engine-only nuc and on the 14900k, which takes the gate, and the nuc is listed first.
    let hub = Hub::new().with(measuring).with(without_the_place).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("compare").runners = vec!["nuc".to_string(), "14900k".to_string()];
        config.runners.push("nuc".to_string());
        config.machines = super::picks::nuc_engine_only();
    });
    hub.committed().await;
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("said");
    assert_eq!(
        said,
        "Nothing was run: the measurement compare may run on 14900k, which the installation's `machines.engine_only` \
         does not name, so it must take the machine's gate there, and its declaration has no input that holds {gate}, \
         by which the engine tells the workflow to take it. Nothing was pushed."
    );
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
    // Where the only machine it may run on is GitHub's own, each run has a machine of its own and takes no gate: no
    // place is needed, and where one is held it is filled with nothing.
    fn on_github(config: &mut Config) {
        config.runners = vec!["github".to_string()];
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("compare").runners = vec!["github".to_string()];
    }
    for holds_it in [true, false] {
        let hub = Hub::new().with(measuring).with(on_github).with(move |config| {
            if !holds_it {
                without_the_place(config);
            }
        });
        let head = hub.committed().await;
        hub.github().of_workflow(
            "measure.yml",
            &head,
            vec![passed("bench")],
            Some(("measurement", timings())),
        );
        let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("said");
        assert!(!said.starts_with("Nothing was run"), "{said}");
        assert_eq!(
            gates_dispatched(&hub),
            if holds_it { vec![String::new()] } else { vec![] }
        );
    }
}

// A request that names tests and two measurements has the fast workflow run, then each measurement in the order named,
// each with a value of its own, though both are of one workflow on one commit, and says all in one result, the fast
// workflow's first. Milliseconds alone; the one test of a request of several.
#[tokio::test]
async fn tests_and_measurements_named_together_run_the_fast_workflow_and_then_each_measurement() {
    let hub = super::direct::hosted_only(Hub::new().with(measuring));
    let head = hub.committed().await;
    hub.github().fast(&head, vec![], Some(("test-results", junit())));
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let asked = Named {
        tests: vec!["tools::tests::a".to_string()],
        ..measured(&["compare", "compare"])
    };
    let said = hub.named_check(&asked).await.unwrap().expect("nothing stopped it");
    let fast = said
        .find("The fast workflow ran on the commit")
        .expect("the fast workflow is said");
    let measure = said
        .find("The measurement compare ran")
        .expect("the measurement is said");
    assert!(fast < measure, "{said}");
    assert_eq!(said.matches("The measurement compare ran").count(), 2, "{said}");
    assert!(said.contains("tools::tests::a: passed in 0.12 s"), "{said}");
    let workflows: Vec<String> = (hub.dispatched_as_said().into_iter())
        .map(|asked| match asked {
            Asked::Dispatch { workflow, .. } => workflow,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(workflows, ["fast.yml", "measure.yml", "measure.yml"]);
    let calls: Vec<String> = (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == "call"),
            _ => None,
        })
        .map(|(_, value)| value)
        .collect();
    assert_eq!(calls.len(), 3);
    assert!(calls[0] != calls[1] && calls[1] != calls[2], "{calls:?}");
    assert!(hub.trials().is_empty(), "nothing stays pushed: {:?}", hub.trials());
}

// A measurement the project cannot run is refused before anything is pushed or asked for, and the tests named beside
// it are not run either: where the project declares none; and, every reason at once, a measurement it does not
// declare, an input the measurement does not let an agent set, a resolution of a metric it does not have or that is
// no part above 0 and under 1, and a machine the installation lacks. Milliseconds alone; the one test of what refuses
// a measurement named.
#[tokio::test]
async fn a_measurement_the_project_cannot_run_is_refused_before_anything_is_pushed_and_runs_no_test_either() {
    let with_tests = |named: Named| Named {
        tests: vec!["tools::tests::a".to_string()],
        ..named
    };
    let hub = Hub::new();
    hub.committed().await;
    let said = hub
        .named_check(&with_tests(measured(&["compare"])))
        .await
        .unwrap()
        .expect("said");
    assert_eq!(
        said,
        "Nothing was run: the project declares no measurement, so none can be named. Nothing was pushed."
    );
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
    let hub = Hub::new().with(measuring);
    hub.committed().await;
    let mut asked = with_tests(measured(&["startup", "compare", "compare"]));
    asked.measure[1].inputs.insert("mode".to_string(), "scale".to_string());
    asked.measure[2].resolution = BTreeMap::from([
        ("wall".to_string(), flow::agents::Resolution(0.01)),
        ("rps".to_string(), flow::agents::Resolution(1.5)),
    ]);
    let said = hub.named_check(&asked).await.unwrap().expect("said");
    assert_eq!(
        said,
        "Nothing was run: the project declares no measurement startup; it declares `compare`. Nothing was pushed.\n\
         Nothing was run: the measurement compare does not let you set `mode`; it lets you set `passes`. Nothing was \
         pushed.\n\
         Nothing was run: the measurement compare cannot take the resolution set: 1.5 for rps is no part above 0 and \
         under 1, such as 0.02; it has no metric wall, but `p99_ms`, `rps`. Nothing was pushed."
    );
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
    let hub = Hub::new()
        .with(measuring)
        .with(|config| config.runners = vec!["github".to_string()]);
    let head = hub.committed().await;
    let failed = hub
        .named_failed(&with_tests(measured(&["compare"])))
        .await
        .expect_err("held");
    assert_eq!(
        failed.why,
        "Nothing was run: the workflow runs on 14900k, and this installation has only github."
    );
    assert_eq!(
        failed.hindrance.map(|hindrance| hindrance.obstacle),
        Some(Obstacle::NoRunner)
    );
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
    assert!(hub.trials().is_empty());
    // Once the settings give the runner, the same request is measured.
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    hub.host.take(crate::host::github::Tuned {
        runners: vec!["github".to_string(), "14900k".to_string()],
        ..(*hub.host.tuned()).clone()
    });
    hub.named_check(&measured(&["compare"])).await.unwrap().expect("said");
    assert!(!hub.dispatched().is_empty(), "the measurement is asked for");
}

// A measurement that failed at a step of a job on a machine for several works, which an observation says that nobody has
// taken in, is not placed on that machine: a request naming it is refused before anything is pushed or asked for, in
// words that name the machine, the job, the step and the observation as O<n>, where that is every machine it may run
// on; where it may run on another, it is placed there; and a measurement of another name is placed as it was. Fails
// where the request is run on the machine, where the refusal names no observation or a bare number, where the other
// machine is not used, or where another measurement is refused. Milliseconds alone; the one test of what keeps a
// measurement from a machine.
#[tokio::test]
async fn a_measurement_kept_from_its_only_machine_is_refused_and_from_one_of_two_is_placed_on_the_other() {
    let step = |measure: &str, machine: &str| NotPlaced {
        workflow: "measure.yml".to_string(),
        measure: measure.to_string(),
        machine: machine.to_string(),
        job: "measure".to_string(),
        step: "Prepare the compiler".to_string(),
        observation: 2499,
    };
    let hub = Hub::new().with(measuring);
    hub.committed().await;
    let said = hub
        .named_check_not_placed(&measured(&["compare"]), vec![step("compare", "14900k")])
        .await
        .unwrap()
        .expect("said");
    assert_eq!(
        said,
        "Nothing was run: the measurement compare failed at the step Prepare the compiler of the job measure on the \
         machine 14900k for several works, which O2499 says and nobody has taken in; it is not run there until it is \
         taken in. Nothing was pushed."
    );
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
    assert!(hub.trials().is_empty());

    // Kept from a name this request does not name, or from another machine, it is no refusal.
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        let compare = ci.measure.get_mut("compare").expect("compare");
        compare.runners = vec!["14900k".to_string(), "nuc".to_string()];
        config.runners.push("nuc".to_string());
    });
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let place = hub.place();
    let call = hub.call();
    let (stop, mut heard) = hosted(call, &[]);
    let mut stop = stop.machine_faults(vec![step("compare", "14900k"), step("startup", "nuc")]);
    let said = (hub
        .host
        .run_tests(
            &branch(&place),
            &measured(&["compare"]),
            call,
            &tokio::sync::Mutex::new(()),
            &mut stop,
        )
        .await)
        .expect("answered")
        .expect("nothing stopped it");
    assert!(said.contains("The measurement compare ran measure.yml"), "{said}");
    // Two machines were declared and one is left: the record says it is the only one the run could be placed on, not the
    // first of several.
    let events = super::ends::heard(&mut heard);
    let picked: Vec<(&str, &str)> = (timed_of(&events).into_iter())
        .filter(|reading| reading.source == work::Source::Measure)
        .filter_map(|reading| reading.picked.as_ref())
        .map(|picked| (picked.machine.as_str(), picked.why.as_str()))
        .collect();
    assert_eq!(picked, [("nuc", "only")]);
    let runners: Vec<String> = (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == "runner"),
            _ => None,
        })
        .map(|(_, value)| value)
        .collect();
    assert_eq!(runners, ["nuc"], "placed on the machine it is not kept from");
}

// A request that names a measurement kept from its only machine and another that is not kept is refused as a whole, with
// the words of the kept one alone and nothing pushed, and a reason of another kind in the same request is said with it at
// once. Reference: the doc of `GitHub::measurements` ("every reason at once, each once", "refused where every machine of it
// is") and the words `Nothing was pushed`. Fails where the request that names both runs the one not kept, where the
// words name the one not kept, or where the other reason is left out. Milliseconds alone.
#[tokio::test]
async fn a_request_naming_a_kept_measurement_and_another_is_refused_as_a_whole_with_every_reason() {
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        let startup = ci.measure.get("compare").expect("compare").clone();
        ci.measure.insert("startup".to_string(), startup);
    });
    hub.committed().await;
    let kept = NotPlaced {
        workflow: "measure.yml".to_string(),
        measure: "compare".to_string(),
        machine: "14900k".to_string(),
        job: "measure".to_string(),
        step: "Prepare the compiler".to_string(),
        observation: 2499,
    };
    let said = hub
        .named_check_not_placed(&measured(&["compare", "startup"]), vec![kept.clone()])
        .await
        .unwrap()
        .expect("said");
    assert!(
        said.contains("the measurement compare failed at the step Prepare the compiler"),
        "{said}"
    );
    assert!(said.contains("O2499"), "{said}");
    assert!(!said.contains("startup"), "the one not kept is no reason: {said}");
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");

    let said = hub
        .named_check_not_placed(&measured(&["compare", "nonsense"]), vec![kept])
        .await
        .unwrap()
        .expect("said");
    assert!(
        said.contains("O2499") && said.contains("nonsense"),
        "every reason at once: {said}"
    );
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
}

// A refusal that comes of the project's declaration says which reading of the declaration the engine made it from: the
// commit of main and when it was read, and, where main holds a newer one the engine cannot use, which commit and why; a
// host that holds no reading says the refusal as it is. A refusal that is not of the declaration says no reading.
// Milliseconds alone; the one test of the words that name the reading, with the fault the item's own request met: a
// measurement named that the reading the engine goes on with does not declare.
#[tokio::test]
async fn a_refusal_that_comes_of_the_declaration_says_which_reading_it_was_made_from_and_which_newer_one_it_cannot_use()
{
    use crate::host::github::{Behind, Given, Read};
    let hub = Hub::new();
    hub.committed().await;
    let refused = "Nothing was run: the project declares no measurement, so none can be named. Nothing was pushed.";
    let named = Named {
        tests: vec!["tools::tests::a".to_string()],
        ..measured(&["compare"])
    };
    assert_eq!(hub.named_check(&named).await.unwrap().expect("said"), refused);
    let cell = hub.host.given_cell();
    let read_at = |behind: Option<Behind>| Given {
        read: Some(Read {
            commit: "1111111".to_string(),
            at: "2026-12-06 11:00:00".to_string(),
            behind,
        }),
        ..(*cell.get()).clone()
    };
    cell.set(read_at(None));
    let said = hub.named_check(&named).await.unwrap().expect("said");
    assert_eq!(
        said,
        format!(
            "{refused}\nThe engine read the project's declaration at the commit 1111111 of main, at 2026-12-06 11:00:00."
        )
    );
    cell.set(read_at(Some(Behind {
        commit: "2222222".to_string(),
        why: "unknown key `nonsense`.".to_string(),
    })));
    let said = hub.named_check(&named).await.unwrap().expect("said");
    assert_eq!(
        said,
        format!(
            "{refused}\nThe engine read the project's declaration at the commit 1111111 of main, at 2026-12-06 11:00:00.\n\
             Main holds a newer declaration, at the commit 2222222, which this engine cannot use: unknown key \
             `nonsense`. Start the engine again, on a program that reads it, to use it."
        )
    );
    // A request that is refused for something else says no reading.
    let said = hub.named_check(&Named::default()).await.unwrap().expect("said");
    assert!(!said.contains("2222222") && !said.contains("1111111"), "{said}");
    assert!(hub.github().asked().is_empty(), "nothing was pushed or asked");
}

// A measurement's run is waited for as long as its own declaration says, not as long as the fast workflow's: one that
// goes on past it is cancelled, and said so, with the time it was allowed and no metric given, and so is one a person
// cancels, said not to be known who cancelled it. Each is said with the steps of the jobs a runner took, that ended with
// no verdict, and what the step each was in printed, or why the log of one cannot be read. The wait passes on the stopped
// clock; the one test of the limit of a measurement's run and of one cancelled. Fails where a
// cancelled job is said with its line alone, where the log of a job is left unsaid or read twice in a request, where
// the time allowed is left out, or where the cancel of a person is said to be someone else's.
#[tokio::test]
async fn a_measurement_cancelled_by_its_limit_or_by_a_person_is_said_so_and_gives_no_metric() {
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.too_long = "1m".to_string();
        ci.measure.get_mut("compare").expect("declared").too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![check("bench", Outcome::Pending)],
        Some(("measurement", timings())),
    );
    // Two jobs a runner took, cut in their third step: the log of one is kept, that of the other is not.
    let took = |name: &str, id: u64| Check {
        runner: Some("runner-1".to_string()),
        steps: steps_cut_in_the_third(),
        ..job(name, Outcome::Broken("cancelled".to_string()), id)
    };
    hub.github().cancels_into(vec![took("bench", 7), took("prepare", 8)]);
    hub.github().logged(7, &cancelled_log());
    let unreadable_job = "- prepare: ended without judging the code (cancelled) https://github.example/checks/prepare\n  \
                      Its \
                      steps:\n    - Set up job: passed in 2 s\n    - Build: passed in 40 s\n    - Time the benchmark: ended \
                      without judging the code (cancelled)\n  Its log could not be read: HTTP 404: Not Found";
    let asked = measured(&["compare"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(said.contains("not every job passed"), "{said}");
    assert!(
        said.contains(
            "It stopped because the run of slice 1 was cancelled by the engine for running longer than the 1 second \
             it was allowed."
        ),
        "{said}"
    );
    assert!(said.contains(&cancelled_job_said("bench")), "{said}");
    assert!(said.contains(unreadable_job), "{said}");
    assert!(
        said.contains(
            "What slice 1 measured is not known: the run did not complete \
             within 1 second, the time it may take, and the engine cancelled it."
        ),
        "{said}"
    );
    assert!(!said.contains("rows:"), "{said}");
    assert!(
        hub.github().asked().contains(&Asked::Cancel(1000)),
        "the run is cancelled"
    );
    // A person cancels the run of the next request while it goes on.
    let asked = measured(&["compare"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), async {
        until("the run of the next request", || hub.dispatched().len() >= 2).await;
        hub.github().cancel_runs();
    });
    let said = said.expect("said").expect("run");
    assert!(
        said.contains("It stopped because the run of slice 1 was cancelled, and who cancelled it is not known."),
        "{said}"
    );
    assert!(!said.contains("someone else"), "{said}");
    assert!(said.contains(&cancelled_job_said("bench")), "{said}");
    assert!(said.contains(unreadable_job), "{said}");
    assert!(
        said.contains(
            "What slice 1 measured is not known: RUN-ARTIFACT-MISSING \
             measurement."
        ),
        "{said}"
    );
    let mut logs = hub.github().logs_asked();
    logs.sort_unstable();
    assert_eq!(logs, [7, 7, 8, 8], "the log of each job is read once in a request");
}

/// The steps of a job a runner took that was cancelled in its third, as GitHub lists them.
fn steps_cut_in_the_third() -> Vec<Step> {
    let step = |name: &str, outcome: Outcome, took: Option<u64>| Step {
        name: name.to_string(),
        outcome,
        took,
        reported_time: None,
    };
    vec![
        step("Set up job", Outcome::Passed, Some(2)),
        step("Build", Outcome::Passed, Some(40)),
        step("Time the benchmark", Outcome::Broken("cancelled".to_string()), None),
    ]
}

/// The log of that job as GitHub keeps it: its first two steps ran to their end, the third was cut by the cancellation.
fn cancelled_log() -> String {
    let lines = [
        "Current runner version: '2.329.0'",
        "##[group]Run ./build.sh",
        "./build.sh",
        "##[endgroup]",
        "built",
        "##[group]Run ./time.sh",
        "./time.sh",
        "##[endgroup]",
        "round 3 of 6",
        "##[error]The operation was canceled.",
        "Post job cleanup.",
        "Cleaning up orphan processes",
    ];
    let stamped: String = (lines.iter().enumerate())
        .map(|(n, line)| format!("2026-12-20T09:48:{n:02}.0000000Z {line}\n"))
        .collect();
    format!("\u{feff}{stamped}")
}

/// The step of [`cancelled_log`] the job was in, as a reader of what a job said is given it.
const CANCELLED_STEP: &str = "##[group]Run ./time.sh
./time.sh
##[endgroup]
round 3 of 6
##[error]The operation was canceled.";

/// What is said beneath the cancelled job `name` of [`steps_cut_in_the_third`]: its line, its steps and what the step it was
/// in printed.
fn cancelled_job_said(name: &str) -> String {
    format!(
        "- {name}: ended without judging the code (cancelled) https://github.example/checks/{name}\n  Its steps:\n    \
         - Set up job: passed in 2 s\n    - Build: passed in 40 s\n    - Time the benchmark: ended without judging the \
         code (cancelled)\n  What it said:\n```\n{CANCELLED_STEP}\n```"
    )
}

// A run of the fast workflow the engine cut for its time says the steps and the log of the job a runner took that was
// cancelled, as a measurement does, and reads no log of a job no runner took. The time passes on the stopped clock. Fails
// where the cancelled job is said with its line alone, or where the log of a job no runner took is asked for.
#[tokio::test]
async fn a_run_cut_for_its_time_says_the_steps_and_the_log_of_the_job_a_runner_took() {
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.too_long = "1s".to_string();
        ci.fast.checks = ["lint", "page"].map(String::from).to_vec();
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    let lint = Check {
        runner: Some("runner-1".to_string()),
        steps: steps_cut_in_the_third(),
        ..job("lint", Outcome::Broken("cancelled".to_string()), 9)
    };
    let waiting = job("page", Outcome::Broken("cancelled".to_string()), 10);
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending), check("page", Outcome::Pending)],
        Some(("test-results", junit())),
    );
    hub.github().cancels_into(vec![lint, waiting]);
    hub.github().logged(9, &cancelled_log());
    let asked = named(&["a"], &["lint", "page"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(said.contains(&cancelled_job_said("lint")), "{said}");
    assert!(
        said.contains("- page: ended without judging the code (cancelled) https://github.example/checks/page"),
        "{said}"
    );
    assert_eq!(said.matches("Its steps:").count(), 1, "{said}");
    assert_eq!(hub.github().logs_asked(), [9]);
}

// The logs read are those of the jobs the reader found red with nothing to say why and of the jobs a runner took that
// ended with no verdict, each once; none of the second where the run was cut beside a check that failed. Fails where a
// job no runner took, a job that passed, or any job of a run cut beside a failed check is read, or where a job is read
// twice.
#[test]
fn the_logs_read_are_those_of_jobs_that_ended_with_no_verdict_after_a_runner_took_them() {
    use super::super::fast::{Cut, logs_to_read};
    let took = |name: &str, outcome: Outcome, id: u64| Check {
        runner: Some("runner-1".to_string()),
        ..job(name, outcome, id)
    };
    let jobs = vec![
        took("cancelled", Outcome::Broken("cancelled".to_string()), 1),
        job("never taken", Outcome::Broken("cancelled".to_string()), 2),
        took("passed", Outcome::Passed, 3),
        took("failed", Outcome::Failed("failure".to_string()), 4),
        took("running", Outcome::Pending, 5),
        took("unknown", Outcome::Unknown(None), 6),
        took("skipped", Outcome::Skipped, 7),
    ];
    for cut in [Cut::Never, Cut::OverLimit, Cut::Unended] {
        assert_eq!(logs_to_read(cut, &jobs, vec![4]), [4, 1, 5, 6], "{cut:?}");
        assert_eq!(logs_to_read(cut, &jobs, vec![1]), [1, 5, 6], "{cut:?}");
    }
    assert_eq!(logs_to_read(Cut::CalledOff, &jobs, vec![4]), [4]);
}

// A measurement whose job failed is said so, with what its failed step printed, and what it measured all
// the same where its file can be read, though a slice that failed judges nothing; one whose file is not as its
// declaration says is said with why, and none of it is given. Milliseconds alone; the one test of a failed
// measurement and of a file refused.
#[tokio::test]
async fn a_failed_measurement_is_said_with_its_step_and_a_file_not_as_declared_is_said_with_why() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![job("bench", Outcome::Failed("failure".to_string()), 7)],
        Some(("measurement", timings())),
    );
    hub.github().logged(7, &clippy_log());
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("run");
    assert!(said.contains("not every job passed, as the jobs below say"), "{said}");
    assert!(
        said.contains("It stopped because the run of slice 1 finished and a job of it did not pass."),
        "{said}"
    );
    assert!(said.contains("- bench: failed (failure)"), "{said}");
    assert!(
        said.contains(&format!("\n  What it said:\n```\n{CLIPPY_STEP}\n```")),
        "{said}"
    );
    let table = format!("Slice 1, 18 rows:\n```\n{}\n```", first_slice().trim_end());
    assert!(
        said.contains(&table),
        "a slice not judged is said with its rows: {said}"
    );
    assert!(
        !said.contains("The comparisons"),
        "a failed slice judges nothing: {said}"
    );
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    let wrong = vec![("bench.csv".to_string(), b"line,rps\nbase,fast\n".to_vec())];
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", wrong)),
    );
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("run");
    assert!(
        said.contains(
            "What slice 1 measured is not known: RUN-ARTIFACT-UNREADABLE \
             measurement: bench.csv is not as the measurement's contract says:\n- it has no column side"
        ),
        "{said}"
    );
    assert!(
        said.contains("- it has no column p99_ms, which every file of a measurement, or its declaration, names"),
        "{said}"
    );
    assert!(
        said.contains("It stopped because the run of slice 1 finished, and what it measured could not be read."),
        "{said}"
    );
    assert!(!said.contains("base,fast"), "{said}");
}

// Two projects that measure on one machine take turns: while one's run goes on there, the other's request asks GitHub
// for no run and says that it waits for the machine; once that run has ended and been read, the other's run is asked
// for. The second request is let go on once it says it waits for the machine, which it says before it would ask for a
// run; the one test of the turns across projects.
#[tokio::test]
async fn a_measurement_waits_while_another_project_measures_on_the_same_machine_and_runs_once_that_ends() {
    let machines = super::machines();
    let shared = |config: &mut Config| config.machines = machines.clone();
    let firn = Hub::new().with(measuring).with(shared).sharing();
    let whitefoot = Hub::new().with(measuring).with(shared).sharing();
    let firn_head = firn.committed().await;
    let whitefoot_head = whitefoot.committed().await;
    for (hub, head) in [(&firn, &firn_head), (&whitefoot, &whitefoot_head)] {
        hub.github().of_workflow(
            "measure.yml",
            head,
            vec![passed("bench")],
            Some(("measurement", timings())),
        );
    }
    firn.github().runs_go_on();
    let asked = measured(&["compare"]);
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(77), to);
    let saying = reply.saying();
    let held: Held<u8, service::CallReply> = Held::new();
    let mut stop = held.hold(1, reply).expect("held").saying(saying);
    let place = whitefoot.place();
    let on = branch(&place);
    let repository = tokio::sync::Mutex::new(());
    let whitefoot_asks = whitefoot
        .host
        .run_tests(&on, &asked, whitefoot.call(), &repository, &mut stop);
    let mut said = Vec::new();
    let (firn_said, whitefoot_said) = tokio::join!(firn.named_check(&asked), async {
        until("firn's run", || !firn.dispatched().is_empty()).await;
        tokio::pin!(whitefoot_asks);
        let waits = async {
            while !matches!(said.last(), Some(Some(service::Along::WaitsForMachine { .. }))) {
                match came.recv().await {
                    Some(service::Message::Along { along, .. }) => said.push(along),
                    Some(_) => {}
                    None => panic!("whitefoot's request said nothing more"),
                }
            }
        };
        tokio::select! {
            _ = &mut whitefoot_asks => panic!("whitefoot measured beside firn"),
            () = until("a run of whitefoot's", || !whitefoot.dispatched().is_empty()) => {
                panic!("whitefoot asked for a run while firn's went on")
            }
            () = waits => {}
        }
        assert!(
            whitefoot.dispatched().is_empty(),
            "no run of whitefoot's is asked for while firn's goes on"
        );
        firn.github().finish_runs();
        whitefoot_asks.await
    });
    assert!(
        firn_said
            .unwrap()
            .expect("read")
            .contains("every job of every slice passed")
    );
    assert!(
        whitefoot_said
            .unwrap()
            .expect("read")
            .contains("Slice 1, 18 rows, kept")
    );
    assert_eq!(whitefoot.dispatched().len(), 1);
    while let Ok(message) = came.try_recv() {
        if let service::Message::Along { along, .. } = message {
            said.push(along);
        }
    }
    assert!(
        matches!(said.first(), Some(Some(service::Along::WaitsForMachine { machine, .. })) if machine == "14900k"),
        "{said:?}"
    );
    assert!(
        matches!(said.last(), Some(Some(service::Along::Runs { .. }))),
        "it runs once its turn came: {said:?}"
    );
}

// Another project's run has the machine's turn, and a slice of another work has asked for it. A request of a work that
// repairs a current failure of its project's main then asks for the machine, and is the second to wait. The turn in hand
// is not taken from its holder by the repair; once it has ended, the repair's run is asked for before the slice that
// asked earlier, which gets the turn only once the repair's run has ended and been read. The two others take their turns
// in the machines' queue directly, so that the test holds one host, its repository and its one run: the order of the
// queue is the same whoever asks. Fails where the host does not give the queue its work's live status, so that the
// repair waits behind the earlier slice, or where a request is asked for a run beside the turn in hand.
#[tokio::test]
async fn a_repair_of_main_is_run_before_an_earlier_slice_waiting_for_the_machine_and_after_the_turn_in_hand() {
    let machines = super::machines();
    let shared = |config: &mut Config| config.machines = machines.clone();
    let orchid = Hub::new().with(measuring).with(shared).sharing();
    let head = orchid.committed().await;
    orchid.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    orchid.github().runs_go_on();
    let asked = measured(&["compare"]);
    let repository = tokio::sync::Mutex::new(());
    let (repairs, receiver) = tokio::sync::watch::channel(service::MeasurementStatus::default());
    repairs.send_modify(|status| status.repairs_main = true);
    let mut live = service::MeasurementWatch::fixed(false);
    live.receiver = receiver;
    let call = orchid.call();
    let (repairing, _heard) = hosted(call, &[]);
    let mut repairing = repairing.measurements(Some(live), false);
    let place = orchid.place();
    let poll = Duration::from_millis(1);
    let in_hand = machines
        .turn("14900k", WorkNumber(2), poll, &Stop::never())
        .await
        .expect("the turn is asked for")
        .expect("the turn is given");
    let earlier_has_its_turn = std::cell::Cell::new(false);
    let earlier = async {
        let stop = Stop::never();
        let turn = machines
            .turn("14900k", WorkNumber(3), poll, &stop)
            .await
            .expect("the turn is asked for")
            .expect("the turn is given");
        earlier_has_its_turn.set(true);
        drop(turn);
    };
    let repair_asks = async {
        until("the earlier slice waits for the machine", || {
            machines.queued("14900k") == 1
        })
        .await;
        let on = branch(&place);
        orchid
            .host
            .run_tests(&on, &asked, call, &repository, &mut repairing)
            .await
    };
    let steps = async {
        until("the repair waits behind the earlier slice", || {
            machines.queued("14900k") == 2
        })
        .await;
        assert!(
            orchid.dispatched().is_empty(),
            "no run is asked for beside the turn in hand"
        );
        drop(in_hand);
        tokio::select! {
            () = until("the repair's run", || !orchid.dispatched().is_empty()) => {}
            () = until("the earlier slice's turn", || earlier_has_its_turn.get()) => {
                panic!("the earlier slice was given the turn before the repair")
            }
        }
        assert!(
            !earlier_has_its_turn.get() && machines.queued("14900k") == 1,
            "the earlier slice waits while the repair's run goes on"
        );
        orchid.github().finish_runs();
    };
    let (said, (), ()) = tokio::join!(repair_asks, earlier, steps);
    let said = said
        .unwrap_or_else(|failed| panic!("the repair's request failed: {}", failed.why))
        .expect("the repair's request was not stopped");
    assert!(said.contains("every job of every slice passed"), "{said}");
    assert!(
        earlier_has_its_turn.get(),
        "the earlier slice has its turn once the repair's run ended"
    );
    assert_eq!(orchid.dispatched().len(), 1, "the repair asked for one run");
}

// A measurement on GitHub's own machines waits for no other: its run is asked for, run and read while the run of
// another project's measurement goes on.
#[tokio::test]
async fn a_measurement_on_githubs_own_machines_waits_for_no_other() {
    let machines = super::machines();
    let shared = |config: &mut Config| config.machines = machines.clone();
    let asked = measured(&["compare"]);
    let on_github = |config: &mut Config| {
        measuring(config);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("declared").runners = vec!["github".to_string()];
    };
    let one = Hub::new().with(on_github).with(shared).sharing();
    let other = Hub::new().with(on_github).with(shared).sharing();
    let (one_head, other_head) = (one.committed().await, other.committed().await);
    for (hub, head) in [(&one, &one_head), (&other, &other_head)] {
        hub.github().of_workflow(
            "measure.yml",
            head,
            vec![passed("bench")],
            Some(("measurement", timings())),
        );
    }
    one.github().runs_go_on();
    let one_asks = one.named_check(&asked);
    tokio::pin!(one_asks);
    // Its run is asked for first, and goes on until the other's has been asked for, run and read.
    tokio::select! {
        _ = &mut one_asks => panic!("its run goes on"),
        () = until("one's run", || !one.dispatched().is_empty()) => {}
    }
    let other_said = tokio::select! {
        _ = &mut one_asks => panic!("its run goes on"),
        said = other.named_check(&asked) => said,
    };
    assert!(
        other_said
            .unwrap()
            .expect("read")
            .contains("every job of every slice passed")
    );
}

// A fast run on a machine a measurement holds may wait in the machine's gate, and that wait is the measurement's: it is
// not timed against the run's limit, as a wait for a runner is not, and the run is cancelled for its limit only once the
// measurement has let the machine go. The waits pass on the stopped clock; the one test of a run's time while a
// measurement holds its machine.
#[tokio::test]
async fn a_run_is_not_timed_while_a_measurement_holds_its_machine() {
    let hub = Hub::new().with(measuring).with(|config| {
        let fast = &mut config.ci.as_mut().expect("a declaration").fast;
        fast.runners = vec!["14900k".to_string()];
        fast.too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("test", Outcome::Pending)],
        Some(("test-results", junit())),
    );
    let machines = hub.host.config.machines.clone();
    let poll = Duration::from_millis(10);
    let turn = (machines.turn("14900k", WorkNumber(7), poll, &Stop::never()).await)
        .unwrap()
        .expect("a turn");
    let asked = named(&["tools::tests::a"], &[]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), async {
        // The run is asked for, and more than the time it may take passes while the machine is held, the engine looking
        // at it after that time.
        stopped_once_asked(&hub, 1).await;
        passed_and_looked_again(&hub, Duration::from_millis(1500)).await;
        let asked = hub.github().asked();
        assert_eq!(hub.dispatched().len(), 1, "{asked:?}");
        assert!(
            !asked.contains(&Asked::Cancel(1000)),
            "the run was cancelled while the machine was held"
        );
        drop(turn);
    });
    tokio::time::resume();
    let said = said.unwrap().expect("run");
    assert!(said.contains("did not complete within 1 second"), "{said}");
    assert!(hub.github().asked().contains(&Asked::Cancel(1000)));
}

/// The tests' project's fast workflow as one that takes the budget and the work's number.
pub(super) fn takes_budget_and_work(config: &mut Config) {
    let fast = &mut config.ci.as_mut().expect("a declaration").fast;
    fast.budget_input = "budget_seconds".to_string();
    fast.work_input = "work".to_string();
}

/// No run the fast workflow was asked for was given a time budget.
pub(super) fn assert_no_budget(hub: &Hub) {
    let asked = hub.dispatched();
    let fast: Vec<_> = (asked.iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { workflow, inputs, .. } if workflow == "fast.yml" => Some(inputs),
            _ => None,
        })
        .collect();
    assert!(!fast.is_empty(), "{asked:?}");
    for inputs in fast {
        assert!(inputs.iter().all(|(name, _)| name != "budget_seconds"), "{inputs:?}");
    }
}

/// A stop through which what the host says reaches the loop for this call, knowing these medians of the project's
/// earlier fast runs; and the way to hear what it said.
pub(super) fn hosted(
    call: Asking,
    medians: &[(&str, f64)],
) -> (Stop, tokio::sync::mpsc::UnboundedReceiver<service::Message>) {
    let Asking::Call(id) = call else {
        panic!("a call of run_tests is asked for");
    };
    let (to, said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, id, to);
    let medians: std::collections::BTreeMap<String, f64> = (medians.iter())
        .map(|(name, millis)| (name.to_string(), *millis))
        .collect();
    let stop = Stop::never()
        .hosting(reply.hosting())
        .fast_medians(std::sync::Arc::new(medians));
    (stop, said)
}

// A call of run_tests gives the fast workflow its budget in whole seconds, the one run_tests.toml gives every project,
// and the work's number, each as the input the declaration names; a workflow that names neither is given neither, as
// the other tests of this file show. Where the project names the kind input, the fast workflow is still given no kind:
// the kind is for the full workflows alone, and the exact list of inputs shows that none is given. Fails where the fast
// workflow is sent one.
#[tokio::test]
async fn a_call_gives_the_fast_workflow_its_budget_and_the_works_number_where_the_declaration_names_their_inputs() {
    let hub = Hub::new().with(takes_budget_and_work).with(super::names_kind);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    (hub.named_check(&named(&["tools::tests::a"], &[])).await)
        .expect("run")
        .expect("nothing stopped it");
    let mut want = inputs(&head, "tools::tests::a\n", None);
    want.push(("budget_seconds".to_string(), "600".to_string()));
    want.push(("work".to_string(), WORK.0.to_string()));
    let asked = hub.dispatched_as_said();
    assert!(
        matches!(asked.as_slice(), [Asked::Dispatch { inputs, .. }] if *inputs == want),
        "{asked:?}"
    );
}

// The check before a merge gives the project's full workflows the work's number as the input the declaration names;
// where it names none they are given none, as the test that they are run once on the commit checked shows.
#[tokio::test]
async fn the_check_gives_the_full_workflows_the_works_number_where_the_declaration_names_its_input() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").full.work_input = "work".to_string());
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let want = [
        ("commit".to_string(), head),
        ("call".to_string(), "<call>".to_string()),
        ("runner".to_string(), "github".to_string()),
        ("work".to_string(), WORK.0.to_string()),
    ];
    let asked = hub.dispatched_as_said();
    assert!(
        matches!(asked.as_slice(), [Asked::Dispatch { inputs, .. }] if *inputs == want),
        "{asked:?}"
    );
}

// The project's own budget takes the place of the one every project has; the check before a merge, which runs again
// what its full workflows failed, has none, so that what it runs again runs whole as the full workflows ran it.
#[test]
fn a_call_has_its_projects_budget_or_else_the_tools_and_a_round_of_the_check_has_none() {
    let hub = Hub::new();
    let budget = |hub: &Hub, asking: Asking| hub.host.budget(&hub.host.given(), asking);
    assert_eq!(budget(&hub, hub.call()), Ok(Some(600)), "run_tests.toml's 10m");
    assert_eq!(budget(&hub, hub.round()), Ok(None));
    let hub = hub.with(|config| config.ci.as_mut().expect("a declaration").fast.budget = Some("90s".to_string()));
    assert_eq!(budget(&hub, hub.call()), Ok(Some(90)));
    assert_eq!(budget(&hub, hub.round()), Ok(None));
}

// A request is refused where the medians of its tests' times in earlier fast runs, one alone or together, are over the
// budget; never at the budget, never for a test no fast run timed, and each name counts once, trimmed.
#[test]
fn a_request_is_refused_where_one_median_or_their_sum_is_over_the_budget_and_an_untimed_test_counts_for_nothing() {
    let medians: std::collections::BTreeMap<&str, f64> =
        std::collections::BTreeMap::from([("a", 30_000.0), ("b", 31_000.0), ("c", 61_000.0), ("whole", 60_000.0)]);
    let median = |test: &str| medians.get(test).copied();
    let refused = |tests: &[&str]| {
        let tests: Vec<String> = tests.iter().map(|t| t.to_string()).collect();
        super::super::fast::over_budget(&tests, 60, median).map(|refused| {
            (refused.iter())
                .map(|t| (t.name.to_string(), t.median))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(refused(&["a"]), None);
    assert_eq!(refused(&["whole"]), None, "a median at the budget is not over it");
    assert_eq!(
        refused(&["a", "never_timed"]),
        None,
        "a test no fast run timed counts for nothing"
    );
    assert_eq!(refused(&[]), None);
    assert_eq!(
        refused(&["c"]),
        Some(vec![("c".to_string(), Some(61_000.0))]),
        "one test over the budget alone"
    );
    assert_eq!(
        refused(&["a", " b ", "a", "never_timed"]),
        Some(vec![
            ("a".to_string(), Some(30_000.0)),
            ("b".to_string(), Some(31_000.0)),
            ("never_timed".to_string(), None),
        ]),
        "together over it, each named once and in order"
    );
}

// A request known to take longer than the budget runs nothing and pushes nothing: it says why for each test it named,
// and is said to the loop as short of time, each test with its median.
#[tokio::test]
async fn a_request_known_to_run_over_the_budget_runs_nothing_and_says_why_for_each_test() {
    let hub = Hub::new()
        .with(takes_budget_and_work)
        .with(|config| config.ci.as_mut().expect("a declaration").fast.budget = Some("60s".to_string()));
    hub.committed().await;
    let medians = [("long", 75_000.0), ("short", 20_000.0), ("shorter", 44_500.0)];
    let place = hub.place();
    let call = hub.call();
    let (mut stop, mut said) = hosted(call, &medians);
    let asked = named(&["long", "never_timed"], &[]);
    let result = (hub
        .host
        .run_tests(&branch(&place), &asked, call, &tokio::sync::Mutex::new(()), &mut stop)
        .await)
        .expect("answered")
        .expect("nothing stopped it");
    assert_eq!(
        result,
        "Nothing was run, and nothing was pushed: by their times in this project's earlier fast runs, the tests you named \
         would take longer than the fast check's budget of 60 s. Name fewer or shorter tests; the check before the merge \
         runs every test.\n\
         - long: refused: its median of 75 s is over the budget of 60 s\n\
         - never_timed: not run with the others, though not refused itself: no earlier fast run timed it"
    );
    assert!(hub.trials().is_empty(), "nothing was pushed");
    assert!(hub.github().asked().is_empty(), "GitHub was asked nothing");
    let Asking::Call(id) = call else { unreachable!() };
    let short = |name: &str, millis: Option<u64>| work::Short {
        name: name.to_string(),
        how: work::ShortHow::Refused,
        millis,
    };
    assert_eq!(
        super::ends::heard(&mut said),
        [engine::Event::ShortOfTime {
            call: id,
            budget: 60,
            tests: vec![short("long", Some(75_000)), short("never_timed", None)],
        }]
    );
    // Two tests each under the budget and over it together are refused, each saying what they come to.
    let call = hub.call();
    let (mut stop, _) = hosted(call, &medians);
    let asked = named(&["short", "shorter"], &[]);
    let result = (hub
        .host
        .run_tests(&branch(&place), &asked, call, &tokio::sync::Mutex::new(()), &mut stop)
        .await)
        .expect("answered")
        .expect("nothing stopped it");
    for line in [
        "- short: refused: its median of 20 s brings the tests named to 65 s, over the budget of 60 s",
        "- shorter: refused: its median of 45 s brings the tests named to 65 s, over the budget of 60 s",
    ] {
        assert!(result.contains(line), "{line}\n\n{result}");
    }
    assert!(hub.github().asked().is_empty(), "GitHub was asked nothing");
}

/// The JUnit of a run whose budget ran out: `tools::tests::a` passed, `slow` was stopped as the budget ran out, and
/// `later` was not started; in the file of the job `test`, which failed for it.
fn junit_short_of_time() -> Vec<(String, Vec<u8>)> {
    let xml = r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="slow" time="58.5"><error message="stopped: the fast check's time ran out after 60 s"/></testcase>
  <testcase name="later"><skipped message="not run: the fast check's time was used up"/></testcase>
</testsuite></testsuites>"#;
    vec![("test.xml".to_string(), xml.as_bytes().to_vec())]
}

// What the budget kept from running to its end is said apart from what did not pass, in the budget's own words, and is
// no failure: the call has its result, its job's failure needs no log, and the loop is told the tests it kept short.
#[tokio::test]
async fn the_tests_a_run_stopped_or_did_not_start_for_its_budget_are_said_apart_from_failures_and_kept() {
    let hub = Hub::new().with(takes_budget_and_work);
    let head = hub.committed().await;
    let test = job("test", Outcome::Failed("failure".into()), 5);
    hub.github()
        .fast(&head, vec![test], Some(("test-results", junit_short_of_time())));
    let place = hub.place();
    let call = hub.call();
    let (mut stop, mut said) = hosted(call, &[]);
    let asked = named(&["tools::tests::a", "slow", "later"], &[]);
    let result = (hub
        .host
        .run_tests(&branch(&place), &asked, call, &tokio::sync::Mutex::new(()), &mut stop)
        .await)
        .expect("answered")
        .expect("nothing stopped it");
    assert!(
        result.contains("1 of the 3 tests passed; failed jobs: test."),
        "{result}"
    );
    assert!(
        result.contains(
            "The tests the fast check's time did not let finish:\n\
             - slow: stopped: the fast check's time ran out in 58.5 s\n\
             - later: not run: the fast check's time was used up"
        ),
        "{result}"
    );
    assert!(!result.contains("The tests that did not pass"), "{result}");
    assert!(hub.github().logs_asked().is_empty(), "the stop says why its job failed");
    let Asking::Call(id) = call else { unreachable!() };
    let events = super::ends::heard(&mut said);
    let timed: Vec<&work::Reading> = (events.iter())
        .filter_map(|e| match e {
            engine::Event::Timed { reading } => Some(reading),
            _ => None,
        })
        .collect();
    let tests: Vec<&str> = timed[0].tests.iter().map(|t| t.test.name).collect();
    assert_eq!(tests, ["slow", "tools::tests::a"], "a test not started has no time");
    let short: Vec<&engine::Event> = (events.iter())
        .filter(|e| matches!(e, engine::Event::ShortOfTime { .. }))
        .collect();
    assert_eq!(
        short,
        [&engine::Event::ShortOfTime {
            call: id,
            budget: 600,
            tests: vec![
                work::Short {
                    name: "slow".to_string(),
                    how: work::ShortHow::Stopped,
                    millis: Some(58_500),
                },
                work::Short {
                    name: "later".to_string(),
                    how: work::ShortHow::NotStarted,
                    millis: None,
                },
            ],
        }]
    );
}

/// The lines `tools::tests::b` says in [`junit_said`]: a state of a work printed line by line, as the test that stopped
/// the work W377 printed its whole state, with a character of more than one byte in each.
pub(super) fn said_lines(lines: usize) -> String {
    (0..lines)
        .map(|n| format!("state of the work {n:06} é"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The JUnit of a run in which `tools::tests::a` passed, `tools::tests::b` failed saying `said` and `tools::tests::c`
/// failed saying one line.
pub(super) fn junit_said(said: &str) -> Vec<(String, Vec<u8>)> {
    let xml = format!(
        r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="tools::tests::b" time="0.3"><failure message="assertion failed">{said}</failure></testcase>
  <testcase name="tools::tests::c" time="0.2"><failure message="assertion failed">c panicked</failure></testcase>
</testsuite></testsuites>"#
    );
    vec![("test.xml".to_string(), xml.into_bytes())]
}

/// What `tools::tests::b` is said to have said in a result, the fence not included.
pub(super) fn said_of_b(result: &str) -> String {
    let head = "- tools::tests::b: failed in 0.3 s\n  What it said:\n```\n";
    let body = result.split_once(head).expect("the test is said").1;
    body.split_once("\n```\n")
        .expect("what it said is fenced")
        .0
        .to_string()
}

// A test that failed saying a million bytes is in the result of the fast workflow whole, and the next test that failed is
// still said after it: the records keep what a test said as it said it, and what a round is given of it is cut where it
// is given (`flow::agents::ResultWords::given`). The one test of what the fast workflow's result holds of a test's
// output; alone, a repository on disk and GitHub in memory.
#[tokio::test]
async fn a_failed_test_that_said_a_million_bytes_is_in_the_result_whole() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let said = said_lines(40_000);
    hub.github().fast(
        &head,
        vec![job("test", Outcome::Failed("failure".into()), 5)],
        Some(("test-results", junit_said(&said))),
    );
    let asked = named(&["tools::tests::a", "tools::tests::b", "tools::tests::c"], &[]);
    let result = hub.named_check(&asked).await.unwrap().expect("nothing stopped it");
    assert_eq!(said_of_b(&result), said, "what it said is in the result as it said it");
    assert!(
        result.contains("- tools::tests::c: failed in 0.2 s\n  What it said:\n```\nc panicked\n```"),
        "{}",
        result.len()
    );
    // What a round is given of it is cut as the tool's words say, and what the other test said is as it was.
    let words = tool().result.expect("the tool has result words");
    let given = words.given(&result);
    let body = said_of_b(&given);
    assert!(
        body.len() <= words.output_bytes,
        "{} of {}",
        body.len(),
        words.output_bytes
    );
    assert!(body.starts_with("state of the work 000000 é\n"), "{body}");
    assert!(body.ends_with("\nstate of the work 039999 é"), "{body}");
    assert!(given.contains("- tools::tests::c: failed in 0.2 s\n  What it said:\n```\nc panicked\n```"));
}

// A test that failed is said with the kind its results call its failure, and with what it wrote on its standard error
// after what its failure says: a test the time limit stopped says so on its line, and the cut a round is given of a
// long standard error keeps the failure's words at the beginning, whatever the standard error holds in its middle.
#[tokio::test]
async fn a_failed_test_is_said_with_its_kind_and_its_failure_before_its_long_standard_error() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let failure = "thread 'b' panicked at tools.rs:9:5:\ncalled `Result::unwrap()` on an `Err` value";
    let err = format!("{}\n{failure}\n{}", said_lines(20_000), said_lines(20_000));
    let xml = format!(
        r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="0.12"/>
  <testcase name="tools::tests::b" time="60"><failure type="test timeout">{failure}</failure><system-err>{err}</system-err></testcase>
  <testcase name="tools::tests::c" time="0.2"><failure message="assertion failed">c panicked</failure></testcase>
</testsuite></testsuites>"#
    );
    hub.github().fast(
        &head,
        vec![job("test", Outcome::Failed("failure".into()), 5)],
        Some(("test-results", vec![("test.xml".to_string(), xml.into_bytes())])),
    );
    let asked = named(&["tools::tests::a", "tools::tests::b", "tools::tests::c"], &[]);
    let result = hub.named_check(&asked).await.unwrap().expect("nothing stopped it");
    let said = |result: &str| {
        let head = "- tools::tests::b: failed (test timeout) in 60 s\n  What it said:\n```\n";
        let body = result
            .split_once(head)
            .expect("the stopped test is said with its kind")
            .1;
        body.split_once("\n```\n")
            .expect("what it said is fenced")
            .0
            .to_string()
    };
    assert_eq!(
        said(&result),
        format!("{failure}\n{err}"),
        "what it said is in the result whole"
    );
    // A test with no kind is said as before.
    assert!(
        result.contains("- tools::tests::c: failed in 0.2 s\n  What it said:\n```\nc panicked\n```"),
        "{result}"
    );
    // What a round is given is cut in its middle, where the failure's words are not.
    let words = tool().result.expect("the tool has result words");
    let body = said(&words.given(&result));
    assert!(
        body.len() <= words.output_bytes,
        "{} of {}",
        body.len(),
        words.output_bytes
    );
    assert!(body.starts_with(failure), "{body}");
    assert!(body.contains(" of what it said are left out]"), "{body}");
    assert!(body.ends_with("\nstate of the work 019999 é"), "{body}");
}

/// The seconds a run's commands report, as the files of two jobs hold them: `rust` and `page` in the directory of the job
/// `test`, `lint` in the directory of the job `lint`, which is another artifact's.
fn seconds_files() -> Vec<(String, Vec<u8>)> {
    let file = |path: &str, text: &str| (path.to_string(), text.as_bytes().to_vec());
    vec![
        file(
            "test/rust.seconds.csv",
            "command,step,unit,seconds\nrust,cargo,,0.5\nrust,compiling,carry carry (tests),3.25\nrust,compiling,\"a, b\",1\n",
        ),
        file(
            "lint/lint.seconds.csv",
            "command,step,unit,seconds\nlint,clippy,,12.5\n",
        ),
    ]
}

/// Runs the request on the work's commit with the jobs and the files the fake GitHub gives it, and gives what the agent
/// is told and what the host said to the loop.
async fn run_with(
    hub: &Hub,
    head: &str,
    jobs: Vec<Check>,
    files: Vec<(String, Vec<u8>)>,
    asked: &Named,
) -> (String, Vec<engine::Event>) {
    hub.github().fast(head, jobs, Some(("test-results", files)));
    let place = hub.place();
    let call = hub.call();
    let (mut stop, mut said) = hosted(call, &[]);
    let result = (hub
        .host
        .run_tests(&branch(&place), asked, call, &tokio::sync::Mutex::new(()), &mut stop)
        .await)
        .expect("answered")
        .expect("nothing stopped it");
    (result, super::ends::heard(&mut said))
}

fn timed_of(events: &[engine::Event]) -> Vec<&work::Reading> {
    (events.iter())
        .filter_map(|e| match e {
            engine::Event::Timed { reading } => Some(reading),
            _ => None,
        })
        .collect()
}

fn hosted_job(name: &str, id: u64) -> Check {
    Check {
        labels: vec!["ubuntu-24.04".to_string()],
        ..job(name, Outcome::Passed, id)
    }
}

fn machine_file(job: &str, row: &str) -> (String, Vec<u8>) {
    (
        format!("{job}/machine.csv"),
        format!("cpu,architecture,vcpus,image,version\n{row}\n").into_bytes(),
    )
}

#[tokio::test]
async fn hosted_machine_reports_require_a_positive_vcpu_count_and_one_row() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let mut files = junit_green();
    let valid = "AMD EPYC 7763,X64,1,ubuntu24,20261129.29.1";
    let cases = [
        (
            "lint",
            "AMD EPYC 7763,X64,0,ubuntu24,20261129.29.1",
            "vcpus is not a positive whole number",
        ),
        (
            "rust-workspace-lint",
            "AMD EPYC 7763,X64,1,ubuntu24,20261129.29.1\nAMD EPYC 7763,X64,1,ubuntu24,20261129.29.1",
            "the file has more than one machine row",
        ),
    ];
    files.push(machine_file("test", valid));
    files.push((
        "test/rust.seconds.csv".to_string(),
        b"command,step,unit,seconds\nrust,cargo,,0.5\n".to_vec(),
    ));
    for (name, row, _) in cases {
        files.push(machine_file(name, row));
        files.push((
            format!("{name}/lint.seconds.csv"),
            format!("command,step,unit,seconds\n{name},clippy,,1.5\n").into_bytes(),
        ));
    }
    let (said, events) = run_with(
        &hub,
        &head,
        vec![
            hosted_job("test", 1),
            hosted_job("lint", 2),
            hosted_job("rust-workspace-lint", 3),
        ],
        files,
        &named(&["tools::tests::a"], &["lint"]),
    )
    .await;
    assert!(said.contains("1 of the 1 tests passed"), "{said}");
    assert!(said.contains("1 of the 1 checks passed"), "{said}");
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    let mut steps: Vec<_> = read
        .steps
        .iter()
        .map(|step| (step.command.as_str(), step.millis, step.machine.as_deref()))
        .collect();
    steps.sort_unstable();
    for (name, _, reason) in cases {
        assert!(steps.contains(&(name, 1_500, None)), "{steps:?}");
        let report = format!("{name}/machine.csv: {reason}");
        assert_eq!(said.matches(&report).count(), 1, "{said}");
    }
    assert_eq!(
        steps,
        [
            ("lint", 1_500, None),
            (
                "rust",
                500,
                Some("AMD EPYC 7763 (X64, 1 vCPUs), ubuntu24 20261129.29.1")
            ),
            ("rust-workspace-lint", 1_500, None),
        ]
    );
}

#[tokio::test]
async fn a_hosted_step_uses_only_the_machine_report_in_its_timing_files_directory() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let amd = "AMD EPYC 7763,X64,4,ubuntu24,20261129.29.1";
    let files = vec![
        machine_file("lint", amd),
        (
            "lint/lint.seconds.csv".to_string(),
            b"command,step,unit,seconds\nlint,clippy,,1\n".to_vec(),
        ),
        (
            "lint/other/lint.seconds.csv".to_string(),
            b"command,step,unit,seconds\nlint,checking,,2\n".to_vec(),
        ),
        machine_file("lint/with-report", amd),
        (
            "lint/with-report/lint.seconds.csv".to_string(),
            b"command,step,unit,seconds\nlint,linking,,3\n".to_vec(),
        ),
        machine_file("test", amd),
        (
            "test/rust.seconds.csv".to_string(),
            b"command,step,unit,seconds\nrust,cargo,,4\n".to_vec(),
        ),
        machine_file("test/other", "Intel Xeon Platinum 8370C,X64,4,ubuntu24,20261129.29.1"),
        (
            "test/other/rust.seconds.csv".to_string(),
            b"command,step,unit,seconds\nrust,compiling,,5\n".to_vec(),
        ),
    ];
    let (said, events) = run_with(
        &hub,
        &head,
        vec![hosted_job("lint", 1), hosted_job("test", 2)],
        files,
        &named(&[], &["lint"]),
    )
    .await;
    assert!(said.contains("1 of the 1 checks passed"), "{said}");
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    let mut steps: Vec<_> = read
        .steps
        .iter()
        .map(|step| (step.step.as_str(), step.millis, step.machine.as_deref()))
        .collect();
    steps.sort_unstable();
    let machine = Some("AMD EPYC 7763 (X64, 4 vCPUs), ubuntu24 20261129.29.1");
    assert_eq!(
        steps,
        [
            ("cargo", 4_000, None),
            ("checking", 2_000, None),
            ("clippy", 1_000, machine),
            ("compiling", 5_000, None),
            ("linking", 3_000, machine),
        ]
    );
    assert_eq!(
        said.matches("Steps of job \"lint\" with an unknown machine are excluded from timing comparisons because ")
            .count(),
        1,
        "{said}"
    );
    assert!(
        said.contains(
            "no machine.csv was uploaded beside the timings in directory \"lint/other\" of artifact \"test-results\""
        ),
        "{said}"
    );
    let notes: Vec<_> = said
        .lines()
        .filter(|line| line.starts_with("Steps of job \"test\" with an unknown machine are excluded"))
        .collect();
    assert_eq!(
        notes,
        [
            "Steps of job \"test\" with an unknown machine are excluded from timing comparisons because its machine reports name different machines."
        ],
        "{said}"
    );
}

// What each step of the commands took is kept with the run, from the files of the jobs that ran them, whichever artifact
// holds the file, each with the machine of its job, and the commit of main the run's commit stood on is kept with it. The
// result says each step that has a budget, in a file ending `.budgets.csv`, with whether it was over, and no step with
// none or a budget that matches no step.
#[tokio::test]
async fn the_seconds_each_step_took_are_kept_with_its_machine_and_the_commit_of_main_the_run_stood_on() {
    let hub = Hub::new();
    let head = hub.committed().await;
    // The engine fetches main before it starts a work, so that the commit of main the work stands on is one it holds.
    hub.host.main().await.expect("main is fetched");
    let on = |name: &str| Check {
        labels: vec!["self-hosted".to_string(), "github".to_string()],
        ..job(name, Outcome::Passed, 5)
    };
    let mut files = junit_green();
    files.extend(seconds_files());
    files.push((
        "test/rust.budgets.csv".to_string(),
        b"command,step,unit,budget\nrust,cargo,,0.4\nrust,compiling,\"a, b\",2\nrust,gone,,1\n".to_vec(),
    ));
    let (said, events) = run_with(
        &hub,
        &head,
        vec![on("test"), on("lint")],
        files,
        &named(&["tools::tests::a"], &["lint"]),
    )
    .await;
    assert!(
        said.contains(
            "The steps with a budget:\n- cargo (`rust`): 0.5 s, over its budget of 0.4 s\n- compiling (`rust` for the unit a, b): 1 s, within its budget of 2 s"
        ),
        "{said}"
    );
    assert!(!said.contains("gone") && !said.contains("clippy"), "{said}");
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    let steps: Vec<(&str, &str, &str, Option<&str>, u64)> = (read.steps.iter())
        .map(|s| {
            (
                s.command.as_str(),
                s.step.as_str(),
                s.unit.as_str(),
                s.machine.as_deref(),
                s.millis,
            )
        })
        .collect();
    assert_eq!(
        steps,
        [
            ("lint", "clippy", "", Some("github"), 12_500),
            ("rust", "cargo", "", Some("github"), 500),
            ("rust", "compiling", "a, b", Some("github"), 1_000),
            ("rust", "compiling", "carry carry (tests)", Some("github"), 3_250),
        ]
    );
    // The commit the work stood on is the head of main it was started from, as git in the project's clone says.
    let main = run(&hub.repo.project.repo, &["rev-parse", "main"]);
    let base = read.base.as_ref().expect("the run stood on a commit of main");
    assert_eq!(base.commit, main);
    assert!(base.time > 1_000_000_000_000, "{}", base.time);
    assert_eq!(base.work, None, "the commit's message names no work");
}

// Two hosted jobs in one fast run can report different machines even when the run uploaded no JUnit. Machine data
// identifies the job that timed the steps and does not stand in for a report of test results.
#[tokio::test]
async fn a_fast_runs_steps_take_the_machine_reported_by_each_hosted_job() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let mut files = seconds_files();
    files.extend([
        machine_file("lint", "AMD EPYC 7763,X64,4,ubuntu24,20261129.29.1"),
        machine_file("test", "Intel Xeon Platinum 8370C,X64,4,ubuntu24,20261129.29.2"),
    ]);
    let (said, events) = run_with(
        &hub,
        &head,
        vec![hosted_job("test", 1), hosted_job("lint", 2)],
        files,
        &named(&["tools::tests::a"], &["lint"]),
    )
    .await;
    assert!(said.contains("it holds no JUnit file"), "{said}");
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    let steps: Vec<_> = read
        .steps
        .iter()
        .map(|step| (step.command.as_str(), step.machine.as_deref()))
        .collect();
    let lint = "AMD EPYC 7763 (X64, 4 vCPUs), ubuntu24 20261129.29.1";
    let test = "Intel Xeon Platinum 8370C (X64, 4 vCPUs), ubuntu24 20261129.29.2";
    assert_eq!(
        steps,
        [
            ("lint", Some(lint)),
            ("rust", Some(test)),
            ("rust", Some(test)),
            ("rust", Some(test))
        ]
    );
}

#[tokio::test]
async fn a_hosted_lint_only_request_keeps_the_machine_of_its_steps() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let mut files = seconds_files();
    files.retain(|(path, _)| path.starts_with("lint/"));
    files.push(machine_file("lint", "AMD EPYC 7763,X64,4,ubuntu24,20261129.29.1"));
    let (said, events) = run_with(&hub, &head, vec![hosted_job("lint", 1)], files, &named(&[], &["lint"])).await;
    assert!(said.contains("1 of the 1 checks passed"), "{said}");
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    let [step] = read.steps.as_slice() else {
        panic!("the one lint step was read: {:?}", read.steps);
    };
    assert_eq!(
        (step.machine.as_deref(), step.millis),
        (Some("AMD EPYC 7763 (X64, 4 vCPUs), ubuntu24 20261129.29.1"), 12_500)
    );
}

#[tokio::test]
async fn a_fast_run_keeps_steps_with_unknown_machines_and_says_why_for_each_job() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let mut files = junit_green();
    files.extend(seconds_files());
    files.extend([
        machine_file("test", "AMD EPYC 7763,X64,4,ubuntu24,20261129.29.1"),
        machine_file("incomplete", "AMD EPYC 7763,X64,4,ubuntu24,"),
        machine_file("malformed", "\"AMD EPYC 7763,X64,4,ubuntu24,20261129.29.1"),
        machine_file("conflicting", "AMD EPYC 7763,X64,4,ubuntu24,20261129.29.1"),
        machine_file("conflicting", "AMD EPYC 7763,X64,4,ubuntu24,20261129.29.2"),
        machine_file("orphan", "AMD EPYC 7763,X64,4,ubuntu24,20261129.29.1"),
        machine_file("ambiguous", "AMD EPYC 7763,X64,4,ubuntu24,20261129.29.1"),
    ]);
    for name in ["lint", "incomplete", "malformed", "conflicting", "orphan", "ambiguous"] {
        files.push((
            format!("{name}/extra.seconds.csv"),
            format!("command,step,unit,seconds\n{name},extra,,1.5\n").into_bytes(),
        ));
    }
    let jobs = [
        "test",
        "lint",
        "incomplete",
        "malformed",
        "conflicting",
        "ambiguous",
        "ambiguous",
    ]
    .into_iter()
    .zip(1..)
    .map(|(name, id)| hosted_job(name, id))
    .collect();
    let (said, events) = run_with(&hub, &head, jobs, files, &named(&["tools::tests::a"], &["lint"])).await;
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    assert_eq!(read.steps.len(), 10, "{:?}", read.steps);
    for step in &read.steps {
        let expected = (step.command == "rust").then_some("AMD EPYC 7763 (X64, 4 vCPUs), ubuntu24 20261129.29.1");
        assert_eq!(step.machine.as_deref(), expected, "{step:?}");
        if step.step == "extra" {
            assert_eq!(step.millis, 1_500, "{step:?}");
        }
    }
    assert!(
        said.contains("1 of the 1 tests passed") && said.contains("1 of the 1 checks passed"),
        "{said}"
    );
    for (name, reason) in [
        ("lint", "no machine.csv was uploaded"),
        ("incomplete", "version is empty"),
        ("malformed", "a quoted value has no closing quote"),
        ("conflicting", "more than one machine.csv"),
        ("orphan", "the run has no job of that name"),
        ("ambiguous", "the run has more than one job of that name"),
    ] {
        let prefix =
            format!("Steps of job {name:?} with an unknown machine are excluded from timing comparisons because ");
        let mut found = said.lines().filter(|line| line.starts_with(&prefix));
        assert!(found.next().is_some_and(|line| line.contains(reason)), "{said}");
        assert!(found.next().is_none(), "{said}");
    }
}

#[tokio::test]
async fn hosted_step_history_separates_each_part_of_the_reported_machine() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let mut files = Vec::new();
    let mut jobs = Vec::new();
    for (index, row) in [
        "\"Vendor CPU, model \"\"A\"\"\",X64,4,ubuntu24,20261129.29.1",
        "Other CPU,X64,4,ubuntu24,20261129.29.1",
        "\"Vendor CPU, model \"\"A\"\"\",ARM64,4,ubuntu24,20261129.29.1",
        "\"Vendor CPU, model \"\"A\"\"\",X64,8,ubuntu24,20261129.29.1",
        "\"Vendor CPU, model \"\"A\"\"\",X64,4,ubuntu22,20261129.29.1",
        "\"Vendor CPU, model \"\"A\"\"\",X64,4,ubuntu24,20261129.29.2",
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("build-{index}");
        let seconds = if index == 0 { 1 } else { 4 };
        files.push((
            format!("{name}/build.seconds.csv"),
            format!("command,step,unit,seconds\nrust,compiling,carry,{seconds}\n").into_bytes(),
        ));
        files.push(machine_file(&name, row));
        jobs.push(hosted_job(&name, index as u64 + 1));
    }
    let (_, events) = run_with(&hub, &head, jobs, files, &named(&[], &["lint"])).await;
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    let steady = read.steps.iter().find(|step| step.millis == 1_000).unwrap();
    let history = |recent: &work::Reading| {
        (0..21)
            .map(|index| {
                let mut reading = if index < 19 {
                    let mut usual = read.clone();
                    usual.steps = vec![steady.clone()];
                    usual
                } else {
                    recent.clone()
                };
                reading.base = Some(work::timed::Base {
                    commit: format!("base-{index}"),
                    time: index,
                    work: None,
                });
                reading
            })
            .collect::<Vec<_>>()
    };
    let judged = |history: &[work::Reading]| {
        driver::timed::steps_slower(
            history.iter().map(|reading| (Some("project"), reading)),
            None,
            &Default::default(),
        )
    };
    assert_eq!(read.steps.len(), 6, "{:?}", read.steps);
    assert!(judged(&history(read)).is_empty(), "{:?}", read.steps);
    let mut recent = read.clone();
    recent
        .steps
        .iter_mut()
        .find(|step| step.millis == 1_000)
        .unwrap()
        .millis = 4_000;
    let slower = judged(&history(&recent));
    let [step] = slower.as_slice() else {
        panic!("one step was slower: {slower:?}");
    };
    assert_eq!(
        step.machine,
        "Vendor CPU, model \"A\" (X64, 4 vCPUs), ubuntu24 20261129.29.1"
    );
    assert_eq!(
        (&*step.command, &*step.step, &*step.unit, &*step.base),
        ("rust", "compiling", "carry", "base-19")
    );
}

// A file of seconds that cannot be read fails the reading of the artifact, said with its file and its line, and no step
// of it is kept; the run's jobs are.
#[tokio::test]
async fn a_file_of_seconds_that_cannot_be_read_fails_the_reading_of_the_artifact_and_keeps_no_step() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let mut files = junit_green();
    files.push((
        "test/rust.seconds.csv".to_string(),
        b"command,step,unit,seconds\nrust,cargo,,0.5\nrust,linking,,slow\n".to_vec(),
    ));
    let (said, events) = run_with(
        &hub,
        &head,
        vec![passed("test")],
        files,
        &named(&["tools::tests::a"], &[]),
    )
    .await;
    assert!(
        said.contains("RUN-ARTIFACT-UNREADABLE test-results: test/rust.seconds.csv, line 3: the seconds"),
        "{said}"
    );
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    assert!(read.steps.is_empty(), "{:?}", read.steps);
    assert_eq!(read.jobs.len(), 1);
}

// A request that only lints uploads no JUnit, and its steps are kept all the same: the slowness of a lint is what the
// seconds are read for.
#[tokio::test]
async fn the_steps_of_a_request_that_only_lints_are_kept_though_the_run_uploaded_no_junit() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let files = vec![(
        "lint/lint.seconds.csv".to_string(),
        b"command,step,unit,seconds\nlint,clippy,,12.5\n".to_vec(),
    )];
    let lint = Check {
        labels: vec!["self-hosted".to_string(), "github".to_string()],
        ..job("lint", Outcome::Passed, 6)
    };
    let (_, events) = run_with(&hub, &head, vec![lint], files, &named(&[], &["lint"])).await;
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    assert_eq!(read.steps.len(), 1);
    assert_eq!((read.steps[0].step.as_str(), read.steps[0].millis), ("clippy", 12_500));
    assert_eq!(read.steps[0].machine.as_deref(), Some("github"));
}

// A step keeps the name of the job that reported it, no result of that job, which the run's jobs keep once, and the status
// the project's file of statuses gave it; the result of its job is then found on the run by the job's name. Fails where
// the job's name or the status is lost, or where the result is kept on the step of a run that has jobs.
#[tokio::test]
async fn a_step_keeps_the_job_that_reported_it_and_the_status_the_project_gave_it_and_not_the_jobs_result() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let files = vec![
        (
            "lint/lint.seconds.csv".to_string(),
            b"command,step,unit,seconds\nlint,clippy,,12.5\nlint,format,,1\n".to_vec(),
        ),
        (
            "lint/lint.status.csv".to_string(),
            b"command,step,unit,status\nlint,clippy,,failed\n".to_vec(),
        ),
    ];
    let lint = Check {
        labels: vec!["self-hosted".to_string(), "github".to_string()],
        ..job("lint", Outcome::Passed, 6)
    };
    let (_, events) = run_with(&hub, &head, vec![lint], files, &named(&[], &["lint"])).await;
    let [read] = timed_of(&events)[..] else {
        panic!("one run was read: {events:?}");
    };
    let steps: Vec<_> = (read.steps.iter())
        .map(|s| (s.step.as_str(), s.job.as_deref(), s.job_passed, s.status))
        .collect();
    assert_eq!(
        steps,
        [
            ("clippy", Some("lint"), None, Some(work::timed::Status::Failed)),
            ("format", Some("lint"), None, None),
        ]
    );
    assert_eq!(
        read.job_result(&read.steps[0]),
        Some(true),
        "the job passed, by the run's jobs"
    );
}

/// A commit of main made by someone else on GitHub, with this message, which the host fetches: gives it. Their clone is
/// made once and kept for the commits after it.
async fn main_merges(hub: &Hub, file: &str, message: &str) -> String {
    let other = hub.repo.data.join("merging");
    if !other.exists() {
        run(
            &hub.repo.data,
            &["clone", "-q", &hub.github().bare.display().to_string(), "merging"],
        );
        run(&other, &["config", "user.name", "Someone"]);
        run(&other, &["config", "user.email", "someone@example.com"]);
    }
    std::fs::write(other.join(file), "Merged.\n").expect("the file is written");
    run(&other, &["add", file]);
    run(&other, &["commit", "-q", "-m", message]);
    run(&other, &["push", "-q", "origin", "main"]);
    let made = run(&other, &["rev-parse", "HEAD"]);
    assert_eq!(hub.host.main().await, Ok(made.clone()));
    made
}

// The commit of main a request's commit stood on is the newest one it contains, whenever the request is made: a commit
// made after three merges of main that contains none stands on the commit it began from, and one that took them in
// stands on the last. The work a commit names is read from its message, and a commit with no such line, as one a person
// other than the engine pushed, names none. Fails where the base is the head of main as it is when the run is read, or
// the work is taken from anything but the base's own message.
#[tokio::test]
async fn a_request_stands_on_the_newest_commit_of_main_its_commit_contains_and_the_work_that_commit_names() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let began = run(&hub.repo.project.repo, &["rev-parse", &format!("{head}^")]);
    let one = main_merges(&hub, "one.txt", "One (#1)\n\nItem: 4\nWork: W11").await;
    let owners = main_merges(&hub, "owners.txt", "A change of the owner's").await;
    let three = main_merges(
        &hub,
        "three.txt",
        "Three (#3)\n\nCo-authored-by: Ada <ada@example.org>\nItem: 5\nWork: W12",
    )
    .await;
    let base = |commit: &str| {
        let commit = commit.to_string();
        let host = hub.host.clone();
        async move { host.base_of(&commit).await.map(|base| (base.commit, base.work)) }
    };
    // The work's commit was made after all three and contains none of them.
    assert_eq!(base(&head).await, Some((began.clone(), None)));
    // Each commit of main stands on itself, with the work its message names, if it names one.
    assert_eq!(base(&one).await, Some((one.clone(), Some(11))));
    assert_eq!(base(&owners).await, Some((owners.clone(), None)));
    // The work takes main in, as the engine does, and its next commit stands on the last of the three.
    let dir = hub.place().dir;
    run(&dir, &["merge", "-q", "--no-edit", &three]);
    let next = commit(&dir, "more.txt", "More.\n");
    assert_eq!(base(&next).await, Some((three.clone(), Some(12))));
    // When it was made is the time git gives it, in milliseconds.
    let said = hub.host.base_of(&three).await.expect("a base");
    let at: u64 = run(&hub.repo.project.repo, &["show", "-s", "--format=%ct", &three])
        .parse()
        .expect("a number");
    assert_eq!(said.time, at * 1000);
}

// The work a commit of main names is read from the last line of its message, `Work: W<n>`, as the engine's merges write
// it; a message without the line, or with a line that holds no number, names none.
#[test]
fn the_work_a_merge_names_is_read_from_the_last_line_of_its_message() {
    use super::super::fast::work_line;
    assert_eq!(
        work_line("Greet the user (PR1)\n\nGreets.\n\nItem: 36\nWork: W12\n"),
        Some(12)
    );
    assert_eq!(work_line("Item: 36\nWork: W7"), Some(7));
    assert_eq!(work_line("Work: W7\nA line after it"), None);
    assert_eq!(work_line("Item: 36\nWork: Wnone"), None);
    assert_eq!(work_line("A commit of the owner's"), None);
    assert_eq!(work_line(""), None);
}

// A request that asks for the fast workflow and a measurement keeps, with the fast run and with the slice of the
// measurement, the commit of main its commit stood on, when it was made and the work its message names, and gives the
// measurement's workflow that commit as its base: one commit for all three. Fails where the slice is kept with no base,
// with another commit or time or work than the fast run's, or where the workflow was given another commit as its base.
#[tokio::test]
async fn a_request_keeps_the_commit_of_main_it_stood_on_with_the_fast_run_and_with_each_slice_of_a_measurement() {
    let hub = Hub::new().with(measuring);
    hub.committed().await;
    let one = main_merges(&hub, "one.txt", "One (#1)\n\nItem: 4\nWork: W11").await;
    let dir = hub.place().dir;
    run(&dir, &["merge", "-q", "--no-edit", &one]);
    let next = commit(&dir, "more.txt", "More.\n");
    hub.github()
        .fast(&next, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().of_workflow(
        "measure.yml",
        &next,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let asked = Named {
        commit: Some(next.clone()),
        measure: measured(&["compare"]).measure,
        ..named(&["tools::tests::a"], &[])
    };
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let place = hub.place();
    (hub.host
        .run_tests(&branch(&place), &asked, call, &tokio::sync::Mutex::new(()), &mut stop)
        .await)
        .expect("answered")
        .expect("nothing stopped it");
    let at: u64 = run(&hub.repo.project.repo, &["show", "-s", "--format=%ct", &one])
        .parse()
        .expect("a number");
    let base = work::timed::Base {
        commit: one.clone(),
        time: at * 1000,
        work: Some(11),
    };
    let events = super::ends::heard(&mut heard);
    let bases = |source: work::Source| -> Vec<Option<work::timed::Base>> {
        (timed_of(&events).into_iter())
            .filter(|reading| reading.source == source)
            .map(|reading| reading.base.clone())
            .collect()
    };
    assert_eq!(bases(work::Source::Fast), [Some(base.clone())]);
    assert_eq!(bases(work::Source::Measure), [Some(base)]);
    let given: Vec<String> = (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { workflow, inputs, .. } if workflow == "measure.yml" => {
                inputs.into_iter().find(|(name, _)| name == "base")
            }
            _ => None,
        })
        .map(|(_, value)| value)
        .collect();
    assert_eq!(given, [one], "the workflow is given the commit the slice is kept with");
}

// A commit that stands on no commit of main (one with no history in common with it) has its measurement refused before
// anything is run, with what git said, and nothing is dispatched or kept for it; asked for the fast workflow alone, the
// same commit runs and is kept with no base. Fails where the measurement is asked for, where a run is kept for it, where
// the refusal does not say what git said, or where the fast run is refused or kept with a base.
#[tokio::test]
async fn a_commit_standing_on_no_commit_of_main_is_refused_its_measurements_before_anything_runs_and_is_run_with_no_base()
 {
    let hub = Hub::new().with(measuring);
    hub.committed().await;
    let dir = hub.place().dir;
    let tree = run(&dir, &["rev-parse", "HEAD^{tree}"]);
    let orphan = run(&dir, &["commit-tree", &tree, "-m", "A commit with no history"]);
    hub.github()
        .fast(&orphan, vec![passed("test")], Some(("test-results", junit_green())));
    let both = Named {
        commit: Some(orphan.clone()),
        measure: measured(&["compare"]).measure,
        ..named(&["tools::tests::a"], &[])
    };
    let place = hub.place();
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let refused = (hub
        .host
        .run_tests(&branch(&place), &both, call, &tokio::sync::Mutex::new(()), &mut stop)
        .await)
        .expect_err("it is refused")
        .why;
    assert!(refused.contains("git merge-base"), "{refused}");
    assert!(hub.dispatched().is_empty(), "nothing was run: {:?}", hub.dispatched());
    assert!(timed_of(&super::ends::heard(&mut heard)).is_empty(), "nothing was kept");
    let fast_only = Named {
        commit: Some(orphan),
        ..named(&["tools::tests::a"], &[])
    };
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    (hub.host
        .run_tests(
            &branch(&place),
            &fast_only,
            call,
            &tokio::sync::Mutex::new(()),
            &mut stop,
        )
        .await)
        .expect("answered")
        .expect("nothing stopped it");
    let events = super::ends::heard(&mut heard);
    let kept: Vec<Option<work::timed::Base>> = (timed_of(&events).into_iter())
        .map(|reading| reading.base.clone())
        .collect();
    assert_eq!(kept, [None], "the fast run is kept with no base");
}

// What is done once a reading of the declaration has replaced what the host goes on with: the machines the new
// declaration names are told that the project measures there, once however often it is read. Fails where it does
// nothing, or lists the project again each time. Milliseconds alone; the one test of that closure, which the engine gives
// the refresh of each project on GitHub.
#[tokio::test]
async fn a_declaration_read_again_that_names_a_machine_has_the_project_listed_there_once() {
    let hub = Hub::new();
    let machines = hub.host.config.machines.clone();
    GitHub::share_machines(&hub.host);
    let reshare = GitHub::resharing(&hub.host);
    assert_eq!(machines.sharing("newbox"), 0);
    let mut given = (*hub.host.given()).clone();
    given
        .ci
        .as_mut()
        .expect("workflows")
        .fast
        .runners
        .push("newbox".to_string());
    hub.host.given.set(given);
    assert_eq!(machines.sharing("newbox"), 0, "the host's own reading tells no machine");
    reshare();
    assert_eq!(machines.sharing("newbox"), 1);
    reshare();
    assert_eq!(machines.sharing("newbox"), 1);
}

/// What a request of the fast workflow, whose one job `test` took 60 s and waited 5 s for a runner of the machine
/// `github`, tells the agent that asked for these tests, the results of its run being these files, when the project's
/// earlier fast requests usually take what `usual` says and the machines' lines of waits are these (milliseconds). The
/// commit the run was on is written `<head>`.
async fn told_of_time(
    usual: driver::requests::FastUsual,
    queue_lines: &[(&str, u64)],
    files: Vec<(String, Vec<u8>)>,
    asked: &Named,
) -> String {
    let hub = Hub::new();
    let head = hub.committed().await;
    let test = Check {
        labels: vec!["self-hosted".to_string(), "github".to_string()],
        created: Some(super::super::fake::CLOCK_START),
        ..job("test", Outcome::Passed, 5)
    };
    hub.github().fast(&head, vec![test], Some(("test-results", files)));
    let place = hub.place();
    let call = hub.call();
    let (stop, _) = hosted(call, &[]);
    let lines: BTreeMap<String, u64> = (queue_lines.iter())
        .map(|(machine, line)| (machine.to_string(), *line))
        .collect();
    let mut stop = stop.fast_usual(std::sync::Arc::new(usual), std::sync::Arc::new(lines));
    let result = (hub
        .host
        .run_tests(&branch(&place), asked, call, &tokio::sync::Mutex::new(()), &mut stop)
        .await)
        .expect("answered")
        .expect("nothing stopped it");
    result.replace(&head, "<head>")
}

/// What the earlier fast requests of a project took, as a call is given it: the line of their run times and their
/// median, in milliseconds, and for each test how many asked for it and the median run time of those.
fn usual(line: f64, median: f64, names: &[(&str, usize, f64)]) -> driver::requests::FastUsual {
    driver::requests::FastUsual {
        line: Some(line),
        median: Some(median),
        names: (names.iter())
            .map(|(name, requests, with)| (name.to_string(), (*requests, *with)))
            .collect(),
    }
}

/// The result with the lines of a request's time put after what it opens with, as the result of a request whose time was
/// as usual has no such lines.
fn with_time_after_the_head(ordinary: &str, said: &str) -> String {
    let (head, rest) = ordinary.split_once("\n\n").expect("the result has more than its head");
    format!("{head}\n\n{said}\n\n{rest}")
}

// The result of a request whose run took longer than the line the project's earlier requests draw says how long it ran
// against the line and the median, and, for each test it named that earlier requests asked for, the median run time of
// those requests and how many they were, right after the head; any other part of the result is as it is where the host
// is given no history. Fails where the lines are missing, put elsewhere, or tell something else.
#[tokio::test]
async fn the_result_of_a_request_that_ran_past_the_projects_line_says_what_the_requests_that_asked_for_its_tests_took()
{
    let asked = named(&["tools::tests::a"], &[]);
    let ordinary = told_of_time(driver::requests::FastUsual::default(), &[], junit_green(), &asked).await;
    let past = usual(
        30_000.0,
        12_000.0,
        &[("tools::tests::a", 3, 45_000.0), ("tools::tests::other", 2, 9_000.0)],
    );
    let said = told_of_time(past, &[], junit_green(), &asked).await;
    let slow = "This request ran 60 s. This project's earlier fast requests that named the same checks rarely ran past 30 s; their median is 12 s.\n\
                Earlier fast requests of the same checks that asked for the tests you named:\n\
                - tools::tests::a: 3 request(s) that asked for it ran a median of 45 s";
    assert_eq!(said, with_time_after_the_head(&ordinary, slow));
}

// The result of a request that waited for a runner longer than the line of the machine's worst waits of earlier hours
// says so, whatever its run time, right after the head; the rest is as it is where the host is given no line of waits.
// Fails where a wait past the line is not said.
#[tokio::test]
async fn the_result_of_a_request_that_waited_past_its_machines_line_says_so() {
    let asked = named(&["tools::tests::a"], &[]);
    let ordinary = told_of_time(driver::requests::FastUsual::default(), &[], junit_green(), &asked).await;
    let past = told_of_time(
        usual(120_000.0, 12_000.0, &[]),
        &[("github", 2_000)],
        junit_green(),
        &asked,
    )
    .await;
    let slow = "It waited 5 s for a runner. On this machine the worst waits of earlier hours rarely passed 2 s.";
    assert_eq!(past, with_time_after_the_head(&ordinary, slow));
}

// A request that ran within the project's line and waited no longer than the line of its machine (a wait at the line is
// within it, and the line of a machine the job did not run on says nothing of it) gets the result it gets where the host is
// given no history. Fails where a request within its lines is told anything.
#[tokio::test]
async fn the_result_of_a_request_within_both_its_lines_is_as_it_is_without_a_history() {
    let asked = named(&["tools::tests::a"], &[]);
    let ordinary = told_of_time(driver::requests::FastUsual::default(), &[], junit_green(), &asked).await;
    let within = usual(120_000.0, 12_000.0, &[("tools::tests::a", 3, 45_000.0)]);
    let said = told_of_time(within, &[("github", 5_000), ("14900k", 1)], junit_green(), &asked).await;
    assert_eq!(said, ordinary);
}

// Where the results of a request past the line give no test a time, the result says so, and that the seconds it names are
// those of the requests that asked for the tests. Fails where the note is missing, or is said where a test has a time.
#[tokio::test]
async fn the_result_of_a_slow_request_says_where_its_results_give_no_test_a_time() {
    let asked = named(&["tools::tests::a"], &[]);
    let untimed = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a"/></testsuite></testsuites>"#;
    let files = vec![("test.xml".to_string(), untimed.as_bytes().to_vec())];
    let past = || usual(30_000.0, 12_000.0, &[("tools::tests::a", 3, 45_000.0)]);
    let said = told_of_time(past(), &[], files, &asked).await;
    assert!(
        said.contains(
            "- tools::tests::a: 3 request(s) that asked for it ran a median of 45 s\n\
             The results give no test a time, so a test's own seconds are not known: these are the seconds of whole requests."
        ),
        "{said}"
    );
    let timed = told_of_time(past(), &[], junit_green(), &asked).await;
    assert!(!timed.contains("give no test a time"), "{timed}");
}

// A result names at most the bound of tests the existing lists of tests use, the ones whose requests took longest, and
// says how many it left out and where to read all of them. Fails where it names more, or does not say how many it left.
#[tokio::test]
async fn the_result_of_a_slow_request_names_no_more_tests_than_the_bound_and_says_how_many_it_left_out() {
    let names: Vec<String> = (0..25).map(|n| format!("tools::tests::t{n:02}")).collect();
    let cases: String = (names.iter())
        .map(|name| format!(r#"<testcase name="{name}" time="0.1"/>"#))
        .collect();
    let xml = format!(r#"<testsuites><testsuite name="carry">{cases}</testsuite></testsuites>"#);
    let files = vec![("test.xml".to_string(), xml.into_bytes())];
    let each: Vec<(&str, usize, f64)> = (names.iter().enumerate())
        .map(|(n, name)| (name.as_str(), 1, 1_000.0 * (n as f64 + 1.0)))
        .collect();
    let asked = named(&names.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let said = told_of_time(usual(30_000.0, 12_000.0, &each), &[], files, &asked).await;
    let listed = said
        .lines()
        .filter(|line| line.contains(" request(s) that asked for it"))
        .count();
    assert_eq!(listed, driver::timed::LISTED, "{said}");
    assert!(
        said.contains("- tools::tests::t24: 1 request(s) that asked for it ran a median of 25 s"),
        "{said}"
    );
    assert!(
        !said.contains("- tools::tests::t04: 1 request(s) that asked for it ran a median of 5 s"),
        "the five that took least are left out: {said}"
    );
    assert!(
        said.contains(
            "5 more tests you named are not listed. Read all of them from the rows of `timed_tests` and `timed_jobs` of \
             the project's fast runs, with `query`."
        ),
        "{said}"
    );
}

// A machine this installation lacks holds a request only where nothing else refuses it. One that names a test whose time
// in earlier fast runs is over the budget is refused at once, and not held and asked again until the machine is there.
// Reference: the plan of the item, "Other refusals stay refusals; a request with both is refused".
#[tokio::test]
async fn a_request_over_its_budget_is_refused_and_not_held_for_a_missing_runner() {
    let hub = Hub::new().with(takes_budget_and_work).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.budget = Some("60s".to_string());
        ci.fast.runners = vec!["14900K".to_string()];
    });
    hub.committed().await;
    let place = hub.place();
    let call = hub.call();
    let (mut stop, _said) = hosted(call, &[("long", 75_000.0)]);
    let asked = named(&["long"], &[]);
    let result = hub
        .host
        .run_tests(&branch(&place), &asked, call, &tokio::sync::Mutex::new(()), &mut stop)
        .await;
    result.expect("refused, not held").expect("nothing stopped it");
    assert!(hub.trials().is_empty(), "nothing was pushed");
    assert!(hub.dispatched().is_empty());
}

// The same for a commit that cannot be had: no runner the settings add makes the request one that can be run.
#[tokio::test]
async fn a_request_for_a_commit_that_is_not_there_is_refused_and_not_held_for_a_missing_runner() {
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").fast.runners = vec!["14900K".to_string()];
    });
    hub.committed().await;
    let asked = Named {
        commit: Some("no-such-commit".to_string()),
        ..named(&["tools::tests::a"], &[])
    };
    let result = hub.named_failed(&asked).await;
    result.expect("refused, not held").expect("nothing stopped it");
    assert!(hub.dispatched().is_empty());
}

// Where the runners cannot be listed, a call whose run was cancelled asks for its run again as before: only a machine
// known to have no runner online keeps it from being asked for.
#[tokio::test]
async fn a_call_whose_run_was_cancelled_asks_again_where_the_runners_cannot_be_listed() {
    let asked = named(&["tools::tests::a"], &[]);
    let (hub, head, call) = cancelled_for_want_of_a_runner(&asked).await;
    hub.github().lists_runners(super::queued::refused(), None);
    hub.github().start_runs();
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit())));
    hub.named_failed_as(&asked, call).await.expect("run");
    assert_eq!(hub.dispatched().len(), 2);
}
