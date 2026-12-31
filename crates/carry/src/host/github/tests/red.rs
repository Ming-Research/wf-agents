//! The check before a merge on the GitHub host where the full workflows failed tests and checks run by name and nothing
//! else: what failed is run again by the fast workflow on the commit, and what fails again there is run on main's head,
//! unless a reading of it on that head is known already. A test or a check that
//! passes again passes the commit and is observed as maybe flaky; one that fails on main's head as well holds the
//! commit; one that fails on the commit alone, or that could not be run again, fails it, and so does a run again that
//! judged nothing. Each test here runs in well under a second alone, a repository on disk and GitHub in memory, and is
//! the only one that holds its outcome to the runs.

use std::collections::BTreeMap;

use driver::red_main::Known;

use super::super::api::Outcome;
use super::*;

/// The JUnit of a run in which `tools::tests::b`, the test the full workflows failed, passed or failed.
fn b(passed: bool) -> Vec<(String, Vec<u8>)> {
    let outcome = if passed {
        ""
    } else {
        "<failure message=\"assertion failed\">thread 'tools::tests::b' panicked</failure>"
    };
    let xml = format!(
        r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b" time="0.3">{outcome}</testcase></testsuite></testsuites>"#
    );
    vec![("junit.xml".to_string(), xml.into_bytes())]
}

/// The JUnit of a run of `tools::tests::b` and `tools::tests::c`, each passed or failed as given, in this file: the full
/// workflows' is the file of the job `test`, and the fast workflow's is one file for the whole run.
fn b_and_c(file: &str, b: bool, c: bool) -> Vec<(String, Vec<u8>)> {
    let case = |name: &str, passed: bool| {
        let failure = if passed {
            String::new()
        } else {
            format!("<failure message=\"assertion failed\">thread '{name}' panicked</failure>")
        };
        format!(r#"<testcase name="{name}" time="0.3">{failure}</testcase>"#)
    };
    let xml = format!(
        r#"<testsuites><testsuite name="carry">{}{}</testsuite></testsuites>"#,
        case("tools::tests::b", b),
        case("tools::tests::c", c)
    );
    vec![(file.to_string(), xml.into_bytes())]
}

fn red() -> Outcome {
    Outcome::Failed("failure".into())
}

/// Each run GitHub was asked for: its workflow, the commit it runs on, the tests and the checks it names.
pub(super) fn runs(hub: &Hub) -> Vec<(String, String, String, String)> {
    (hub.dispatched().into_iter())
        .map(|asked| match asked {
            Asked::Dispatch { workflow, inputs, .. } => {
                let input = |name: &str| {
                    (inputs.iter())
                        .find(|(n, _)| n == name)
                        .map_or(String::new(), |(_, v)| v.clone())
                };
                (workflow, input("commit"), input("tests"), input("checks"))
            }
            other => panic!("{other:?}"),
        })
        .collect()
}

/// The runs of the full workflow `ci.yml` GitHub was asked for on the commit, as many as `times`, each with no test and
/// no check named: where a job did not pass with no failed test to explain it, the check runs the workflow again once.
pub(super) fn ci_runs(commit: &str, times: usize) -> Vec<(String, String, String, String)> {
    let one = ("ci.yml".to_string(), commit.to_string(), String::new(), String::new());
    vec![one; times]
}

/// The runs of `ci.yml` on the commit, twice, its red having nothing of its own to explain it, and then once on main's
/// head, as the check reads whether main fails it as well.
fn full_and_main(commit: &str, main: &str) -> Vec<(String, String, String, String)> {
    on_main_after(ci_runs(commit, 2), main)
}

/// The runs of `ci.yml` on the commit, once, its job that sums the others up having been run again in its own run, and
/// then once on main's head, as the check reads whether main fails it as well.
pub(super) fn head_and_main(commit: &str, main: &str) -> Vec<(String, String, String, String)> {
    on_main_after(ci_runs(commit, 1), main)
}

fn on_main_after(mut ran: Vec<(String, String, String, String)>, main: &str) -> Vec<(String, String, String, String)> {
    ran.push(("ci.yml".to_string(), main.to_string(), String::new(), String::new()));
    ran
}

/// The project's full workflow as main holds it in these tests: the page, the tests and the docs, and `check`, which
/// needs every other job and so sums them up.
pub(super) const CI: &str = "name: ci\njobs:\n  page:\n    runs-on: x\n  test:\n    runs-on: x\n  docs:\n    runs-on: x\n  \
                  check:\n    needs: [page, test, docs]\n    if: always()\n";

/// A file of results of the job, named by it.
pub(super) fn file(job: &str, xml: &str) -> (String, Vec<u8>) {
    (format!("{job}.xml"), xml.as_bytes().to_vec())
}

impl Hub {
    /// Main holds this file of the full workflow, on GitHub as here: before the work starts, which takes main in.
    pub(super) fn with_workflow(&self, text: &str) {
        let repo = &self.repo.project.repo;
        std::fs::create_dir_all(repo.join(".github/workflows")).unwrap();
        commit(repo, ".github/workflows/ci.yml", text);
        run(repo, &["push", "-q", &self.github().bare.display().to_string(), "main"]);
    }

    /// The work's commit, whose full workflows pass the lint and fail `tools::tests::b`, the job of the tests failing
    /// with it; and the head of main on GitHub.
    pub(super) async fn red_by_b(&self) -> (String, String) {
        let head = self.committed().await;
        let jobs = vec![passed("lint"), check("test", red())];
        self.github()
            .of_workflow("ci.yml", &head, jobs, Some(("test-results", fast::junit())));
        (head, self.main_on_github())
    }

    /// The verdict of this round of the check on the commit, which holds main's head on GitHub: given again after the
    /// engine started again, a round is the same one.
    pub(super) async fn verdict_of(&self, commit: &str, round: Asking) -> Option<Verdict> {
        let (place, main) = (self.place(), self.main_on_github());
        (self.host)
            .verdict_at(
                &branch(&place),
                commit,
                &main,
                round,
                &Mutex::new(()),
                &mut Stop::never(),
            )
            .await
            .map_err(String::from)
            .expect("the check judges")
    }

    /// The verdict of a round of the check on the commit, whose records say these of the readings on the heads of main.
    async fn verdict_knowing(&self, commit: &str, known: Vec<Known>) -> Verdict {
        let (place, main) = (self.place(), self.main_on_github());
        (self.host)
            .verdict_at(
                &branch(&place),
                commit,
                &main,
                self.round(),
                &Mutex::new(()),
                &mut Stop::never().known_on_main(known),
            )
            .await
            .map_err(String::from)
            .expect("the check judges")
            .expect("judged")
    }

    /// The fast workflow on the commit passes the lint, and passes or fails `tools::tests::b`.
    pub(super) fn fast_on(&self, commit: &str, passes: bool, lint: Outcome) {
        let test = if passes { passed("test") } else { check("test", red()) };
        let jobs = vec![check("lint", lint), test];
        self.github()
            .of_workflow("fast.yml", commit, jobs, Some(("test-results", b(passes))));
    }
}

// The test fails on the full workflows and passes on the commit again: the commit passes, the test is said maybe
// flaky in the notes and observed in the same words, and nothing is run on main. Each run here held two artifacts of a
// name, and the notes say which was read of the full workflows' run and of the run again.
#[tokio::test]
async fn a_failed_test_that_passes_when_the_commit_is_run_again_passes_it_and_is_observed() {
    let hub = Hub::new();
    let (head, _) = hub.red_by_b().await;
    hub.fast_on(&head, true, Outcome::Passed);
    hub.github().artifact_copies(2);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let noted: Vec<&String> = (verdict.notes.iter())
        .filter(|note| note.contains("artifacts named"))
        .collect();
    let said = |run: u64, id: u64| {
        format!(
            "The run https://github.example/actions/runs/{run} held 2 artifacts named `test-results`: the check read \
             the one made last, at 2026-12-16T13:28:19Z (id {id})."
        )
    };
    assert_eq!(noted, [&said(1000, 1700), &said(1001, 1701)]);
    let flaky = format!(
        "The test `tools::tests::b` failed on the full workflows of the commit {head} \
         (https://github.example/actions/runs/1000) and passed when the fast workflow ran it again on that commit \
         (https://github.example/actions/runs/1001): it may be flaky."
    );
    assert!(verdict.notes.contains(&flaky), "{:?}", verdict.notes);
    assert_eq!(verdict.observations, [flaky]);
    let ran = [
        ("ci.yml", head.as_str(), "", ""),
        ("fast.yml", head.as_str(), "tools::tests::b\n", ""),
    ];
    let ran: Vec<_> = (ran.iter())
        .map(|(w, c, t, k)| (w.to_string(), c.to_string(), t.to_string(), k.to_string()))
        .collect();
    assert_eq!(runs(&hub), ran);
}

#[tokio::test]
async fn a_failed_test_name_with_a_line_break_cannot_be_run_again_by_name() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let xml = r#"<testsuites><testsuite name="src/a.test.ts">
  <testcase name="a &gt; first&#10;second"><failure message="failed"/></testcase>
</testsuite></testsuites>"#;
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![check("test", red())],
        Some(("test-results", vec![file("test", xml)])),
    );
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", fast::junit_green())));

    let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
    assert_eq!(runs(&hub), ci_runs(&head, 1));
    let failed = verdict.failed.expect("the original failure still stands");
    let name = "a > first\nsecond";
    assert!(
        failed.contains("line break") && failed.contains(&format!("{name:?}")),
        "{failed}"
    );
}

// A passing change lint does not stand in for the workspace lint, even when both are available by name.
#[tokio::test]
async fn a_failed_workspace_check_needs_a_result_of_its_own() {
    let workspace = "rust-workspace-lint";
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().unwrap().fast.checks.push(workspace.to_string());
    });
    let head = hub.committed().await;
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![check(workspace, red()), passed("test")],
        Some(("test-results", fast::junit_green())),
    );
    for (at, outcome) in [Some(Outcome::Passed), Some(Outcome::Skipped), None]
        .into_iter()
        .enumerate()
    {
        let workspace_passed = outcome == Some(Outcome::Passed);
        let mut jobs = vec![passed("lint")];
        jobs.extend(outcome.map(|outcome| check(workspace, outcome)));
        hub.github().of_workflow("fast.yml", &head, jobs, None);

        let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
        assert_eq!(verdict.failed.is_none(), workspace_passed, "{verdict:?}");
        assert!(verdict.held.is_none(), "{verdict:?}");
        if workspace_passed {
            let [observation] = verdict.observations.as_slice() else {
                panic!("one observation for the passing workspace check: {verdict:?}");
            };
            assert!(
                observation.starts_with(&format!("The check `{workspace}` failed")),
                "{observation}"
            );
            assert!(observation.ends_with("it may be flaky."), "{observation}");
        } else {
            assert!(verdict.observations.is_empty(), "{verdict:?}");
        }
        let ran = runs(&hub);
        assert_eq!(ran.len(), 2 * (at + 1), "{ran:?}");
        assert_eq!(ran.last().unwrap().3, "[\"rust-workspace-lint\"]");
    }
}

// The test fails again on the commit, and on main's head too: the commit is held, not failed, saying which test fails
// on main as well, with what each run found.
#[tokio::test]
async fn a_test_that_fails_again_and_on_mains_head_holds_the_commit() {
    let hub = Hub::new().with(super::fast::takes_budget_and_work);
    let (head, main) = hub.red_by_b().await;
    hub.fast_on(&head, false, Outcome::Passed);
    hub.fast_on(&main, false, Outcome::Passed);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.failed, None);
    assert!(verdict.observations.is_empty(), "{verdict:?}");
    let held = verdict.held.expect("held");
    let says = format!(
        "These failed on the commit, and also failed on the head of main, \
         {main}: `tools::tests::b`.\n\nThe full workflows ran on the commit {head}"
    );
    assert!(held.starts_with(&says), "{held}");
    for part in [
        "The fast workflow ran again on the commit:",
        &format!("What failed was run on the head of main, {main}:\n\nThe fast workflow ran on the commit {main}"),
    ] {
        assert!(held.contains(part), "{part}\n\n{held}");
    }
    let main_run = (main.clone(), "tools::tests::b\n".to_string(), String::new());
    let on_main: Vec<_> = (runs(&hub).into_iter())
        .filter(|(_, commit, _, _)| *commit == main)
        .map(|(_, c, t, k)| (c, t, k))
        .collect();
    assert_eq!(on_main, [main_run], "main's head is run with the test alone");
    super::fast::assert_no_budget(&hub);
}

/// A commit whose full workflows fail `tools::tests::b`, which the run again skips, and main's head, where the full
/// workflow gives these results of its job.
async fn skipped_on_the_commit(main_full: &str) -> (Hub, String, String) {
    let hub = Hub::new();
    let (head, main) = hub.red_by_b().await;
    let skipped = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><skipped message="not here"/></testcase></testsuite></testsuites>"#;
    let jobs = vec![passed("lint"), passed("test")];
    let artifact = |xml: &str| vec![("test.xml".to_string(), xml.as_bytes().to_vec())];
    hub.github().of_workflow(
        "fast.yml",
        &head,
        jobs.clone(),
        Some(("test-results", artifact(skipped))),
    );
    hub.github()
        .of_workflow("ci.yml", &main, jobs, Some(("test-results", artifact(main_full))));
    (hub, head, main)
}

/// The workflow and the tests of each run asked for on main's head.
fn on_head(hub: &Hub, main: &str) -> Vec<(String, String)> {
    (runs(hub).into_iter())
        .filter(|(_, commit, ..)| commit == main)
        .map(|(workflow, _, tests, _)| (workflow, tests))
        .collect()
}

/// What the records say of main's head: whether `tools::tests::b` passed there, and whether the full workflow did.
fn main_head_known(main: &str, test: Option<bool>, workflow: Option<bool>) -> Vec<Known> {
    vec![Known {
        head: main.to_string(),
        tests: (test.into_iter())
            .map(|passed| ("tools::tests::b".to_string(), passed))
            .collect(),
        workflows: (workflow.into_iter())
            .map(|passed| ("ci.yml".to_string(), passed))
            .collect(),
        ..Known::default()
    }]
}

// The run again skipped the failed test and no record holds its result on main's head: the full workflow that reported
// it is run there, though the records say that workflow passed there, and it fails there too, so the commit is held. The
// fast workflow is not run on main, which would skip it. Under a second, a repository on disk and GitHub in memory.
#[tokio::test]
async fn a_skipped_test_that_the_full_workflow_fails_on_mains_head_holds_the_commit() {
    let failing = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><failure message="broken"/></testcase></testsuite></testsuites>"#;
    let (hub, head, main) = skipped_on_the_commit(failing).await;
    let verdict = hub
        .verdict_knowing(&head, main_head_known(&main, None, Some(true)))
        .await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    assert!(verdict.held.expect("held").contains("not here"));
    assert_eq!(on_head(&hub, &main), [("ci.yml".to_string(), String::new())]);
}

// The full workflow on main's head passes the skipped test: the commit fails, as not failed on main. A later round with
// the record of that pass runs nothing on main. Under a second, a repository on disk and GitHub in memory.
#[tokio::test]
async fn a_skipped_test_that_passes_on_mains_head_fails_the_commit() {
    let passing = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"/></testsuite></testsuites>"#;
    let (hub, head, main) = skipped_on_the_commit(passing).await;
    let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.expect("failed");
    assert!(failed.contains("not on the head of main"), "{failed}");
    assert!(
        failed.contains("not judged whether flaky: `tools::tests::b`"),
        "{failed}"
    );
    assert_eq!(on_head(&hub, &main).len(), 1);
}

// The records of main's head hold the test's own result, as a full run there leaves it: it answers, and nothing runs on
// main. Under a second, a repository on disk and GitHub in memory.
#[tokio::test]
async fn a_skipped_test_whose_result_on_mains_head_is_kept_runs_nothing_there() {
    let (hub, head, main) = skipped_on_the_commit("<testsuites/>").await;
    let verdict = hub
        .verdict_knowing(&head, main_head_known(&main, Some(false), None))
        .await;
    assert!(verdict.held.is_some() && verdict.failed.is_none(), "{verdict:?}");
    assert_eq!(on_head(&hub, &main), []);
}

/// The commit whose skipped test the full run on main's head, giving these results, does not judge: it fails, and main
/// is not said to pass the test.
async fn not_judged_on_mains_head(main_full: &str) {
    let (hub, head, main) = skipped_on_the_commit(main_full).await;
    for _ in 0..2 {
        let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
        assert_eq!(verdict.held, None, "{verdict:?}");
        let failed = verdict.failed.expect("failed");
        assert!(!failed.contains("not on the head of main"), "{failed}");
    }
    assert_eq!(on_head(&hub, &main).len(), 2, "nothing was kept of main");
}

// The full run on main's head did not build a unit that may hold the test. Under a second, a repository on disk and
// GitHub in memory.
#[tokio::test]
async fn a_skipped_test_in_a_unit_the_full_run_on_main_did_not_build_is_not_said_to_pass_there() {
    let unbuilt = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a"/></testsuite>
<testsuite name="db::rounds"><error message="build failed"/></testsuite></testsuites>"#;
    not_judged_on_mains_head(unbuilt).await;
}

// Two full workflows fail one test each, and the run again on the commit skips the test of `ci.yml` and fails that of
// `proof.yml`. Main's head is judged for the second by the fast workflow and for the skipped one by `ci.yml` alone, which
// reported it: the second passes there, so the commit fails by it, and the first fails there and is said so. Fails where
// every full workflow is run on main, or where either test is judged by the other's run. Under a second, a repository on
// disk and GitHub in memory.
#[tokio::test]
async fn a_skipped_test_is_run_on_main_by_the_full_workflow_that_reported_it_beside_one_run_by_name() {
    let hub = Hub::new().with(|config| {
        if let Some(ci) = config.ci.as_mut() {
            ci.full.workflows.push("proof.yml".to_string());
        }
    });
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let run = |workflow: &str, commit: &str, cases: &str| {
        let xml = format!(r#"<testsuites><testsuite name="carry">{cases}</testsuite></testsuites>"#);
        let jobs = match cases.contains("<failure") {
            true => vec![passed("lint"), check("test", red())],
            false => vec![passed("lint"), passed("test")],
        };
        let files = vec![("test.xml".to_string(), xml.into_bytes())];
        hub.github()
            .of_workflow(workflow, commit, jobs, Some(("test-results", files)));
    };
    let failed_b = r#"<testcase name="tools::tests::b"><failure message="broken"/></testcase>"#;
    let failed_c = r#"<testcase name="tools::tests::c"><failure message="broken"/></testcase>"#;
    let skipped_b = r#"<testcase name="tools::tests::b"><skipped message="not here"/></testcase>"#;
    run("ci.yml", &head, failed_b);
    run("proof.yml", &head, failed_c);
    run("fast.yml", &head, &format!("{skipped_b}{failed_c}"));
    run("fast.yml", &main, r#"<testcase name="tools::tests::c"/>"#);
    run("ci.yml", &main, failed_b);
    let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
    let failed = verdict.failed.expect("failed");
    for part in [
        "but not on the head of main: `tools::tests::c`.".to_string(),
        format!("also failed on the head of main, {main}: `tools::tests::b`."),
    ] {
        assert!(failed.contains(&part), "{part}\n\n{failed}");
    }
    let on_main = [("fast.yml", "tools::tests::c\n"), ("ci.yml", "")];
    let on_main: Vec<_> = (on_main.iter())
        .map(|(workflow, tests)| (workflow.to_string(), tests.to_string()))
        .collect();
    assert_eq!(on_head(&hub, &main), on_main);
}

// The full run on main's head has no test of the name: it may not have been selected there. Under a second, a
// repository on disk and GitHub in memory.
#[tokio::test]
async fn a_skipped_test_the_full_run_on_main_has_no_result_of_is_not_said_to_pass_there() {
    let without = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a"/></testsuite></testsuites>"#;
    not_judged_on_mains_head(without).await;
}

// The full run on main's head skips the test too. Under a second, a repository on disk and GitHub in memory.
#[tokio::test]
async fn a_skipped_test_the_full_run_on_main_skips_is_not_said_to_pass_there() {
    let skipped = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><skipped/></testcase></testsuite></testsuites>"#;
    not_judged_on_mains_head(skipped).await;
}

/// The verdicts of two rounds of the check on a commit whose failed test fails again there and gives these results on
/// main's head: each fails the commit without saying main passes the test, and each runs main, nothing being kept of it.
async fn two_rounds_where_mains_head_did_not_judge(results: &str) {
    let hub = Hub::new();
    let (head, main) = hub.red_by_b().await;
    hub.fast_on(&head, false, Outcome::Passed);
    let xml = vec![("test.xml".to_string(), results.as_bytes().to_vec())];
    let jobs = vec![passed("lint"), passed("test")];
    hub.github()
        .of_workflow("fast.yml", &main, jobs, Some(("test-results", xml)));
    for _ in 0..2 {
        let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
        assert_eq!(verdict.held, None);
        let failed = verdict.failed.expect("failed");
        assert!(!failed.contains("not on the head of main"), "{failed}");
    }
    let on_main = (runs(&hub).into_iter())
        .filter(|(_, commit, ..)| *commit == main)
        .count();
    assert_eq!(on_main, 2, "nothing was kept of main");
}

// Main's head skipped the test: that says nothing of whether main fails it. Under a second, a repository on disk and
// GitHub in memory.
#[tokio::test]
async fn a_test_mains_head_skipped_is_neither_said_nor_kept_as_passing_there() {
    let skipped = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><skipped message="not here"/></testcase></testsuite></testsuites>"#;
    two_rounds_where_mains_head_did_not_judge(skipped).await;
}

// Main's head did not build a unit that may hold the test: that says nothing of whether main fails it. Under a second, a
// repository on disk and GitHub in memory.
#[tokio::test]
async fn a_test_in_a_unit_mains_head_did_not_build_is_neither_said_nor_kept_as_passing_there() {
    let unbuilt = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a"/></testsuite>
<testsuite name="db::rounds"><error message="build failed"/></testsuite></testsuites>"#;
    two_rounds_where_mains_head_did_not_judge(unbuilt).await;
}

// The run of the tests on main's head is read as a reading under the head the host gives, whole, in a round of the check
// and by the fast workflow: the engine tells that run from the others by it, and by whether the block of main holds it,
// which says the head the host gives (the same `Host::main`).
#[tokio::test]
async fn the_run_on_mains_head_is_read_under_the_head_the_host_reads_whole() {
    let hub = Hub::new();
    let (head, _) = hub.red_by_b().await;
    let main = hub.host.main().await.expect("main is read");
    assert_eq!(main, hub.main_on_github());
    assert!(
        main.len() == 40 && main.bytes().all(|b| b.is_ascii_hexdigit()),
        "{main}"
    );
    hub.fast_on(&head, false, Outcome::Passed);
    hub.fast_on(&main, false, Outcome::Passed);
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    hub.host
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect("checked")
        .expect("judged");
    let readings = super::ends::timed(&mut said);
    let on_main: Vec<_> = (readings.iter())
        .filter(|reading| reading.source == work::Source::Fast && reading.commit == main)
        .collect();
    assert_eq!(on_main.len(), 1, "{readings:?}");
    assert!(on_main[0].asking.starts_with("run/"), "{:?}", on_main[0].asking);
    let on_commit = (readings.iter()).filter(|reading| reading.commit == head && reading.asking == on_main[0].asking);
    assert_eq!(
        on_commit.count(),
        2,
        "the full workflows and the fast one on the commit, under one asking"
    );
}

// The test fails again on the commit and passes on main's head: the change fails it, and the commit fails, said as
// the full workflows found it, then as each run again found it.
#[tokio::test]
async fn a_test_that_fails_again_and_passes_on_mains_head_fails_the_commit() {
    let hub = Hub::new();
    let (head, main) = hub.red_by_b().await;
    hub.fast_on(&head, false, Outcome::Passed);
    hub.fast_on(&main, true, Outcome::Passed);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.held, None);
    let failed = verdict.failed.expect("failed");
    assert!(
        failed.starts_with(&format!("The full workflows ran on the commit {head}")),
        "{failed}"
    );
    assert!(
        failed.ends_with("These failed on the commit, but not on the head of main: `tools::tests::b`."),
        "{failed}"
    );
    // The full workflows ran `tools::tests::a` too, and it passed: only what did not pass is said of them.
    assert!(!failed.contains("tools::tests::a"), "{failed}");
    // Each run held one artifact of a name, so nothing is said of which was read.
    assert!(
        !verdict.notes.iter().any(|note| note.contains("artifacts named")),
        "{:?}",
        verdict.notes
    );
}

// Where the full workflows failed several tests and nothing else, and each fails again on the commit, the commit is held
// only where every one of them fails on main's head as well; one that passes there is the change's, and the commit
// fails, saying it. Well under a second alone each way, a repository on disk and GitHub in memory; no other test holds
// a verdict to more than one test failed.
#[tokio::test]
async fn several_tests_that_fail_again_hold_the_commit_only_where_all_fail_on_mains_head() {
    for c_passes_on_main in [false, true] {
        let hub = Hub::new();
        let head = hub.committed().await;
        let jobs = || vec![passed("lint"), check("test", red())];
        hub.github().of_workflow(
            "ci.yml",
            &head,
            jobs(),
            Some(("test-results", b_and_c("test.xml", false, false))),
        );
        let main = hub.main_on_github();
        hub.github().of_workflow(
            "fast.yml",
            &head,
            jobs(),
            Some(("test-results", b_and_c("junit.xml", false, false))),
        );
        hub.github().of_workflow(
            "fast.yml",
            &main,
            jobs(),
            Some(("test-results", b_and_c("junit.xml", false, c_passes_on_main))),
        );
        let verdict = hub.verdict(&head).await.unwrap().expect("judged");
        if c_passes_on_main {
            assert_eq!(verdict.held, None, "{verdict:?}");
            // What fails on main as well is said after it, so that it is not looked for in the change.
            let failed = verdict.failed.expect("failed");
            assert!(
                failed.ends_with(&format!(
                    "These failed on the commit, but not on the head of main: `tools::tests::c`.\n\nThese \
                     failed on the commit, and also failed on the head of \
                     main, {main}: `tools::tests::b`."
                )),
                "{failed}"
            );
        } else {
            assert_eq!(verdict.failed, None, "{verdict:?}");
            let held = verdict.held.expect("held");
            assert!(
                held.starts_with(&format!(
                    "These failed on the commit, and also failed on the head \
                     of main, {main}: `tools::tests::b`, `tools::tests::c`."
                )),
                "{held}"
            );
        }
    }
}

// The check given again, as after the engine started again, its runs having ended and the process that read main's head
// being a new one: it finds the full run, the run again on the commit and the run on main's head by the values it asked
// for them by, asks for none of them twice, and comes to the same verdict. Well under a second alone, a repository on
// disk and GitHub in memory; no other test gives a check that ran its failed tests again a second time.
#[tokio::test]
async fn a_check_given_again_finds_its_runs_again_and_asks_for_none_twice() {
    let hub = Hub::new();
    let (head, main) = hub.red_by_b().await;
    hub.fast_on(&head, false, Outcome::Passed);
    hub.fast_on(&main, false, Outcome::Passed);
    let round = hub.round();
    let first = hub.verdict_of(&head, round).await.expect("judged");
    assert!(first.held.is_some(), "{first:?}");
    let asked = runs(&hub);
    assert_eq!(
        asked.len(),
        3,
        "the full workflows, the run again and the run on main: {asked:?}"
    );
    // A process that began again has read nothing of main's head.
    hub.host.flights.lock().unwrap().clear();
    let again = hub.verdict_of(&head, round).await.expect("judged");
    assert_eq!(runs(&hub), asked, "nothing is asked for twice");
    assert_eq!((&again.held, &again.failed), (&first.held, &first.failed));
}

// A check the full workflows found red beside a failed test is red again on the commit and is run on main's head, where
// it passes: the commit fails by it, whatever became of the test, which passed and is observed; main's head is run with
// the check alone.
#[tokio::test]
async fn a_red_lint_beside_a_failed_test_fails_the_commit_when_it_is_red_again_and_green_on_main() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![check("lint", red()), check("test", red())];
    hub.github()
        .of_workflow("ci.yml", &head, jobs, Some(("test-results", fast::junit())));
    hub.fast_on(&head, true, red());
    let main = hub.main_on_github();
    hub.fast_on(&main, true, Outcome::Passed);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.held, None);
    assert_eq!(verdict.observations.len(), 1, "{verdict:?}");
    let failed = verdict.failed.expect("the lint fails it");
    // What the run again found is said after what the full workflows found: its jobs, the lint red again, with what its
    // log says, here none to be read, and the test's job passed.
    let again = failed
        .split("The fast workflow ran again on the commit")
        .nth(1)
        .expect("the run again is said");
    assert!(
        again.contains(
            "- lint: failed (failure) in 60 s https://github.example/checks/lint\n  Its log could not be read: HTTP \
             404: Not Found\n- test: passed in 60 s https://github.example/checks/test"
        ),
        "{failed}"
    );
    assert!(
        failed.ends_with("These failed on the commit, but not on the head of main: `lint`."),
        "{failed}"
    );
    let on_main: Vec<_> = (runs(&hub).into_iter())
        .filter(|(_, commit, _, _)| *commit == main)
        .map(|(_, _, tests, checks)| (tests, checks))
        .collect();
    assert_eq!(
        on_main,
        [(String::new(), "[\"lint\"]".to_string())],
        "main's head is run with the lint alone"
    );
}

// Where the workspace lint alone failed, compare that check on the commit and on main. A prior change lint pass on
// main gives no workspace result. The commit is held where the workspace lint also fails on main.
#[tokio::test]
async fn a_check_that_fails_alone_holds_the_commit_only_where_it_fails_on_mains_head_too() {
    let workspace = "rust-workspace-lint";
    for red_on_main in [true, false] {
        let hub = Hub::new().with(|config| {
            config.ci.as_mut().unwrap().fast.checks.push(workspace.to_string());
        });
        let head = hub.committed().await;
        let jobs = vec![check(workspace, red()), passed("test")];
        hub.github()
            .of_workflow("ci.yml", &head, jobs, Some(("test-results", fast::junit_green())));
        let main = hub.main_on_github();
        let on_main = if red_on_main { red() } else { Outcome::Passed };
        // A run of checks alone uploads no results.
        hub.github()
            .of_workflow("fast.yml", &head, vec![check(workspace, red())], None);
        hub.github()
            .of_workflow("fast.yml", &main, vec![check(workspace, on_main)], None);
        let verdict = hub
            .verdict_knowing(&head, vec![known_of(&main, &[], &[("lint", true)])])
            .await;
        assert!(verdict.observations.is_empty(), "{verdict:?}");
        if red_on_main {
            assert_eq!(verdict.failed, None, "{verdict:?}");
            let held = verdict.held.expect("held");
            assert!(
                held.starts_with(&format!(
                    "These failed on the commit, and also failed on the head \
                     of main, {main}: `{workspace}`.\n\nThe full workflows ran on the commit {head}"
                )),
                "{held}"
            );
        } else {
            assert_eq!(verdict.held, None, "{verdict:?}");
            let failed = verdict.failed.expect("failed");
            assert!(
                failed.ends_with(&format!(
                    "These failed on the commit, but not on the head of main: `{workspace}`."
                )),
                "{failed}"
            );
        }
        let ran = [
            ("ci.yml", head.as_str(), "", ""),
            ("fast.yml", head.as_str(), "", "[\"rust-workspace-lint\"]"),
            ("fast.yml", main.as_str(), "", "[\"rust-workspace-lint\"]"),
        ];
        let ran: Vec<_> = (ran.iter())
            .map(|(w, c, t, k)| (w.to_string(), c.to_string(), t.to_string(), k.to_string()))
            .collect();
        assert_eq!(runs(&hub), ran, "main's head is run with the check alone");
    }
}

// The workspace lint on a lot's prefix fails after ordinary lint passed there. Its new result moves the first failure
// to the prefix, and the third round reuses that result. The test runs in the nightly group `lot-retries` because it
// pushes a branch for each commit it judges in three rounds.
#[tokio::test]
async fn a_changed_named_check_gets_a_new_comparison_on_main_and_the_same_prefix() {
    let workspace = "rust-workspace-lint";
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().unwrap().fast.checks.push(workspace.to_string());
    });
    let first = hub.committed().await;
    let place = hub.place();
    let second = commit(&place.dir, "one.txt", "The second work.\n");
    let old_tail = commit(&place.dir, "old.txt", "The old tail.\n");
    let new_tail = commit(&place.dir, "new.txt", "The new tail.\n");
    let main = hub.main_on_github();
    for (tail, name) in [(&old_tail, "lint"), (&new_tail, workspace)] {
        hub.github().of_workflow(
            "ci.yml",
            tail,
            vec![check(name, red()), passed("test")],
            Some(("test-results", fast::junit_green())),
        );
        hub.github()
            .of_workflow("fast.yml", tail, vec![check(name, red())], None);
    }
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &main,
        vec![(vec![passed("lint")], None), (vec![passed(workspace)], None)],
    );
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &second,
        vec![(vec![passed("lint")], None), (vec![check(workspace, red())], None)],
    );
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &first,
        vec![(vec![passed("lint")], None), (vec![passed(workspace)], None)],
    );
    // In the first round the second commit passes, which clears the first: the search may then stop the first's step
    // before it asks for its run, unless that step ends before the second's.
    hub.github().goes_on_until_deleted(&second, "-0");
    for (round, tail) in [(1, old_tail), (2, new_tail.clone()), (3, new_tail)] {
        let lot = [first.clone(), second.clone(), tail];
        let judged = super::lots::lot_judged(&hub, &lot, Asking::Round(RunId(1), round)).await;
        let selected = |commit: &str| {
            runs(&hub)
                .into_iter()
                .filter(|(_, on, _, _)| on == commit)
                .map(|(_, _, tests, checks)| {
                    assert!(tests.is_empty());
                    checks
                })
                .collect::<Vec<_>>()
        };
        let expected = ["[\"lint\"]", "[\"rust-workspace-lint\"]"];
        let count = if round == 1 { 1 } else { 2 };
        assert_eq!(selected(&main), expected[..count], "main, round {round}: {judged:?}");
        assert_eq!(
            selected(&second),
            expected[..count],
            "prefix, round {round}: {judged:?}"
        );
        assert_eq!(
            selected(&first),
            expected[..count],
            "first work, round {round}: {judged:?}"
        );
        assert_eq!(judged.red.map(|(at, _)| at), Some(if round == 1 { 2 } else { 1 }));
    }
}

// A test and a check that fail again are run on main's head together, by one run, and the commit is held only where both
// fail there: where the check passes on main's head, it is the change's, and the commit fails, saying it and, after it,
// the test that fails on main as well. Well under a second alone each way; no other test holds a test and a check that
// fail together.
#[tokio::test]
async fn a_test_and_a_check_that_fail_again_hold_the_commit_only_where_both_fail_on_mains_head() {
    for lint_red_on_main in [true, false] {
        let hub = Hub::new();
        let head = hub.committed().await;
        let jobs = vec![check("lint", red()), check("test", red())];
        hub.github()
            .of_workflow("ci.yml", &head, jobs, Some(("test-results", fast::junit())));
        let main = hub.main_on_github();
        hub.fast_on(&head, false, red());
        hub.fast_on(&main, false, if lint_red_on_main { red() } else { Outcome::Passed });
        let verdict = hub.verdict(&head).await.unwrap().expect("judged");
        if lint_red_on_main {
            assert_eq!(verdict.failed, None, "{verdict:?}");
            let held = verdict.held.expect("held");
            assert!(
                held.starts_with(&format!(
                    "These failed on the commit, and also failed on the head \
                     of main, {main}: `tools::tests::b`, `lint`."
                )),
                "{held}"
            );
        } else {
            assert_eq!(verdict.held, None, "{verdict:?}");
            let failed = verdict.failed.expect("failed");
            assert!(
                failed.ends_with(&format!(
                    "These failed on the commit, but not on the head of main: `lint`.\n\nThese failed on the \
                     commit, and also failed on the head of main, {main}: \
                     `tools::tests::b`."
                )),
                "{failed}"
            );
        }
        let on_main: Vec<_> = (runs(&hub).into_iter())
            .filter(|(_, commit, _, _)| *commit == main)
            .map(|(_, _, tests, checks)| (tests, checks))
            .collect();
        assert_eq!(on_main, [("tools::tests::b\n".to_string(), "[\"lint\"]".to_string())]);
    }
}

// A check the full workflows found red that passes when the fast workflow runs it again on the commit passes the commit,
// said maybe flaky in the notes and observed in the same words, as a test is; nothing is run on main.
#[tokio::test]
async fn a_check_that_fails_on_the_full_workflows_and_passes_again_on_the_commit_passes_it_and_is_observed() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![check("lint", red()), passed("test")];
    hub.github()
        .of_workflow("ci.yml", &head, jobs, Some(("test-results", fast::junit_green())));
    hub.github().of_workflow("fast.yml", &head, vec![passed("lint")], None);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let flaky = format!(
        "The check `lint` failed on the full workflows of the commit {head} \
         (https://github.example/actions/runs/1000) and passed when the fast workflow ran it again on that commit \
         (https://github.example/actions/runs/1001): it may be flaky."
    );
    assert_eq!(verdict.notes.last(), Some(&flaky));
    assert_eq!(verdict.observations, [flaky]);
    assert_eq!(runs(&hub).len(), 2, "nothing is run on main");
}

/// What the records say of the readings on `head`: each of these tests and checks, whether it passed there.
fn known_of(head: &str, tests: &[(&str, bool)], checks: &[(&str, bool)]) -> Known {
    let of = |names: &[(&str, bool)]| -> BTreeMap<String, bool> {
        names.iter().map(|(name, passed)| (name.to_string(), *passed)).collect()
    };
    Known {
        head: head.to_string(),
        tests: of(tests),
        checks: of(checks),
        workflows: Default::default(),
        over_limit: Default::default(),
    }
}

// What the records the round was given say of a test on the head of main is not run there again: a test known to fail
// there holds the commit, one known to pass there fails it, and in neither is a run started on main's head. Where the
// records know the test and not the check that failed beside it, only the check is run on main, and a reading on another
// head says nothing of this one. Well under a second alone each way; no other test gives the check what the records know.
#[tokio::test]
async fn what_the_records_know_of_mains_head_is_not_run_there_again() {
    for b_passes_on_main in [false, true] {
        let hub = Hub::new();
        let (head, main) = hub.red_by_b().await;
        hub.fast_on(&head, false, Outcome::Passed);
        let known = vec![known_of(&main, &[("tools::tests::b", b_passes_on_main)], &[])];
        let verdict = hub.verdict_knowing(&head, known).await;
        match b_passes_on_main {
            false => assert!(verdict.held.is_some() && verdict.failed.is_none(), "{verdict:?}"),
            true => assert!(verdict.held.is_none() && verdict.failed.is_some(), "{verdict:?}"),
        }
        assert_eq!(runs(&hub).len(), 2, "nothing is run on main's head");
    }

    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![check("lint", red()), check("test", red())];
    hub.github()
        .of_workflow("ci.yml", &head, jobs, Some(("test-results", fast::junit())));
    let main = hub.main_on_github();
    hub.fast_on(&head, false, red());
    hub.fast_on(&main, false, red());
    // The reading of the lint on another head says nothing of this one.
    let known = vec![
        known_of("0".repeat(40).as_str(), &[], &[("lint", true)]),
        known_of(&main, &[("tools::tests::b", false)], &[]),
    ];
    let verdict = hub.verdict_knowing(&head, known).await;
    let held = verdict.held.expect("both fail on main's head");
    assert!(held.contains("`tools::tests::b`, `lint`"), "{held}");
    let on_main: Vec<_> = (runs(&hub).into_iter())
        .filter(|(_, commit, _, _)| *commit == main)
        .map(|(_, _, tests, checks)| (tests, checks))
        .collect();
    assert_eq!(
        on_main,
        [(String::new(), "[\"lint\"]".to_string())],
        "only the check is run on main's head"
    );
}

// The checks of two works that wait on the same head of main run what failed on it once: the second finds what the first
// read there, holds its work for it as the first did, and asks for no run on main. Well under a second alone; no other
// test gives two checks one head.
#[tokio::test]
async fn two_checks_that_wait_on_one_head_of_main_run_what_failed_there_once() {
    let hub = Hub::new();
    let (head, main) = hub.red_by_b().await;
    hub.fast_on(&head, false, Outcome::Passed);
    hub.fast_on(&main, false, Outcome::Passed);
    let first = hub.verdict(&head).await.unwrap().expect("judged");
    let second = hub.verdict(&head).await.unwrap().expect("judged");
    let says = format!(
        "These failed on the commit, and also failed on the head of main, \
         {main}: `tools::tests::b`."
    );
    for verdict in [&first, &second] {
        let held = verdict.held.as_deref().expect("held");
        assert!(held.starts_with(&says), "{verdict:?}");
        assert_eq!(verdict.failed, None, "{verdict:?}");
    }
    let on_main = (runs(&hub).into_iter())
        .filter(|(_, commit, _, _)| *commit == main)
        .count();
    assert_eq!(on_main, 1, "main's head is run once for both checks");
    assert_eq!(
        runs(&hub).len(),
        5,
        "the full workflows and the run again, for each check, and main's once"
    );
}

// The checks of two works that wait on the same head of main at the same time run what failed on it once: the one that
// comes second waits for the one that began, and finds what it read. Well under a second alone; no other test gives
// two works one head of main at once.
#[tokio::test]
async fn the_checks_of_two_works_that_wait_on_one_head_of_main_at_once_run_what_failed_there_once() {
    let hub = Hub::new();
    let (head, main) = hub.red_by_b().await;
    // A second work, on a branch of its own, whose commit fails the same test.
    let other = hub.repo.place(WorkNumber(2));
    let other_branch = Branch {
        work: WorkNumber(2),
        item: store::ItemNumber(37),
        title: "Greet the user again",
        about: "",
        place: &other,
        continues: None,
        batch: false,
    };
    let started = crate::acts::start(
        &hub.repo.project,
        &hub.host,
        &other_branch,
        &Mutex::new(()),
        &crate::held::Stop::never(),
    )
    .await
    .expect("the second work starts");
    let head_of_other = commit(&started.place.dir, "welcome.txt", "Hello.\n");
    let jobs = vec![passed("lint"), check("test", red())];
    hub.github()
        .of_workflow("ci.yml", &head_of_other, jobs, Some(("test-results", fast::junit())));
    for on in [&head, &head_of_other, &main] {
        hub.fast_on(on, false, Outcome::Passed);
    }
    let (place, repository) = (hub.place(), Mutex::new(()));
    let first_branch = branch(&place);
    let (mut first_stop, mut second_stop) = (Stop::never(), Stop::never());
    let (first, second) = tokio::join!(
        hub.host
            .verdict_at(&first_branch, &head, &main, hub.round(), &repository, &mut first_stop),
        hub.host.verdict_at(
            &other_branch,
            &head_of_other,
            &main,
            hub.round(),
            &repository,
            &mut second_stop
        ),
    );
    for verdict in [first, second] {
        let verdict = verdict.map_err(String::from).unwrap().expect("judged");
        assert!(verdict.held.is_some() && verdict.failed.is_none(), "{verdict:?}");
    }
    let on_main = (runs(&hub).into_iter())
        .filter(|(_, commit, _, _)| *commit == main)
        .count();
    assert_eq!(on_main, 1, "main's head is run once for both checks");
}

// A test the full workflows ran and failed, whose results give no time, and each job of the run with how it ended, are
// said among the readings of the run, with the jobs that are checks the fast workflow runs by name told from those that
// are not: a failed test with no time was not kept, and a red of main that showed in it alone was not seen. Well under a
// second alone; no other test reads a test of no time.
#[tokio::test]
async fn a_failed_test_with_no_time_and_how_each_job_ended_are_said_among_the_readings_of_the_run() {
    let xml = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.12"/><testcase name="tools::tests::b"><failure message="boom"/></testcase></testsuite></testsuites>"#;
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![passed("lint"), check("test", red())];
    hub.github()
        .of_workflow("ci.yml", &head, jobs, Some(("test-results", vec![file("test", xml)])));
    hub.fast_on(&head, true, Outcome::Passed);
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let (place, main) = (hub.place(), hub.main_on_github());
    hub.host
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect("checked")
        .expect("judged");
    let readings = super::ends::timed(&mut said);
    let full = (readings.iter())
        .find(|reading| reading.source == work::Source::Full)
        .expect("the full workflows' run is read");
    let jobs: Vec<_> = (full.jobs.iter())
        .map(|job| (job.name.as_str(), job.passed, job.named_check))
        .collect();
    assert_eq!(jobs, [("lint", Some(true), true), ("test", Some(false), false)]);
    let tests: Vec<_> = (full.tests.iter())
        .map(|test| (test.test.name, test.passed, test.millis))
        .collect();
    assert_eq!(
        tests,
        [("tools::tests::a", true, Some(120)), ("tools::tests::b", false, None)]
    );
}

// What failed beside the tests is not run again by the fast workflow: a job that ended without judging the code, a unit
// not built; the full workflow is run again once, as a job did not pass with no failed test of its own, and fails the
// commit where that run does not pass either.
#[tokio::test]
async fn nothing_is_run_again_where_more_than_tests_failed() {
    let unbuilt = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><failure/></testcase></testsuite>
<testsuite name="db::rounds"><error message="build failed"/></testsuite></testsuites>"#;
    let unbuilt = vec![("junit.xml".to_string(), unbuilt.as_bytes().to_vec())];
    for (jobs, junit) in [
        (
            vec![passed("lint"), check("test", Outcome::Broken("cancelled".into()))],
            fast::junit(),
        ),
        (vec![passed("lint"), check("test", red())], unbuilt),
    ] {
        let hub = Hub::new();
        let head = hub.committed().await;
        hub.github()
            .of_workflow("ci.yml", &head, jobs, Some(("test-results", junit)));
        let verdict = hub.verdict(&head).await.unwrap().expect("judged");
        let failed = verdict.failed.expect("failed");
        assert!(!failed.contains("The fast workflow ran again"), "{failed}");
        assert!(failed.contains("of `ci.yml` did not pass on the commit"), "{failed}");
        assert_eq!(runs(&hub), ci_runs(&head, 2), "only the full workflow ran, twice");
    }
}

/// The failure of the check on `head`, which must be that the installation has no runner of the label `14900K`.
async fn held_for_the_runner(hub: &Hub, head: &str, round: Asking) {
    let failed = hub.failing_at(head, round).await.expect_err("held");
    assert_eq!(
        failed.why,
        "Nothing was run: the workflow runs on 14900K, and this installation has only github."
    );
    assert_eq!(
        failed.hindrance.map(|hindrance| hindrance.obstacle),
        Some(decide::Obstacle::NoRunner)
    );
}

/// The settings give the installation the runner `14900K` too.
fn give_the_runner(hub: &Hub) {
    hub.host.take(crate::host::github::Tuned {
        runners: vec!["github".to_string(), "14900K".to_string()],
        ..(*hub.host.tuned()).clone()
    });
}

// A machine this installation has no runner of holds the whole check, so that nothing is judged without what it would
// have run: here the fast workflow, which runs the failed tests again. Fails where the commit is failed or passed for
// want of the runner.
#[tokio::test]
async fn a_check_whose_failed_tests_need_a_runner_the_installation_lacks_holds_and_judges_nothing() {
    let hub = Hub::new().with(|config| {
        if let Some(ci) = &mut config.ci {
            ci.fast.runners = vec!["14900K".to_string()];
        }
    });
    let (head, _) = hub.red_by_b().await;
    let round = hub.round();
    held_for_the_runner(&hub, &head, round).await;
    assert_eq!(runs(&hub).len(), 1, "only the full workflow ran");
    hub.fast_on(&head, true, Outcome::Passed);
    give_the_runner(&hub);
    hub.failing_at(&head, round).await.unwrap().expect("judged");
    let ran: Vec<String> = runs(&hub).into_iter().map(|(workflow, ..)| workflow).collect();
    assert_eq!(ran, ["ci.yml", "fast.yml"], "the full workflow is not run again");
}

// The same where the full workflow itself needs the runner.
#[tokio::test]
async fn a_check_whose_full_workflow_needs_a_runner_the_installation_lacks_holds_and_judges_nothing() {
    let hub = Hub::new().with(|config| {
        if let Some(ci) = &mut config.ci {
            ci.full.runners = vec!["14900K".to_string()];
        }
    });
    let head = hub.committed().await;
    let round = hub.round();
    held_for_the_runner(&hub, &head, round).await;
    assert!(runs(&hub).is_empty(), "nothing ran");
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", fast::junit_green())),
    );
    give_the_runner(&hub);
    let verdict = hub.failing_at(&head, round).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
}

// A job of tests that did not pass and reported no failed test of its own, in the file named by it, failed for a step
// before or beside its tests: the full workflow is run again once, and where that does not pass either the commit fails
// as the full workflows found it and no test is run again by the fast workflow, though the failed test of another job
// would pass again; and a step the job says failed, as its file says it, is said with the job. Well under a second
// alone, a repository on disk and GitHub in memory; no other test holds a job to its own file.
#[tokio::test]
async fn a_job_red_with_no_failed_test_of_its_own_fails_the_commit_beside_a_test_that_would_pass_again() {
    let tests = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><failure/></testcase></testsuite></testsuites>"#;
    let page = r#"<testsuites><testsuite name="src/page.test.ts"><testcase name="a page > shows the list"/></testsuite></testsuites>"#;
    let step = r#"<testsuites><testsuite name="page"><error message="the step Build the page of the job failed"/></testsuite></testsuites>"#;
    for (page, said) in [
        (page, None),
        (step, Some("page: the step Build the page of the job failed")),
    ] {
        let hub = Hub::new();
        hub.with_workflow(CI);
        let head = hub.committed().await;
        let jobs = vec![check("page", red()), check("test", red()), check("check", red())];
        let files = vec![file("page", page), file("test", tests)];
        hub.github()
            .of_workflow("ci.yml", &head, jobs, Some(("test-results", files)));
        hub.fast_on(&head, true, Outcome::Passed);
        let verdict = hub.verdict(&head).await.unwrap().expect("judged");
        assert_eq!((&verdict.held, verdict.observations.len()), (&None, 0), "{verdict:?}");
        let failed = verdict.failed.expect("failed");
        assert!(!failed.contains("The fast workflow ran again"), "{failed}");
        assert!(failed.contains("- page: failed (failure)"), "{failed}");
        assert!(
            failed.ends_with(&format!(
                "`page` of `ci.yml` did not pass on the commit {head} with no failed test of its own \
                 (https://github.example/actions/runs/1000), and did not pass when run again, once \
                 (https://github.example/actions/runs/1001)."
            )),
            "{failed}"
        );
        if let Some(said) = said {
            assert!(failed.contains(said), "{failed}");
        }
        assert_eq!(runs(&hub), ci_runs(&head, 2), "only the full workflow ran, twice");
    }
}

// The job `tree` of a run on a change of only the design tree fails a step of its own: its results say so as a suite of
// its name with an error, a unit not built, not as a test that failed. The full workflow is run again once, and the
// commit fails as the full workflows found it, with that step said, and no test is run by the fast workflow, as would be
// a test of that name. Well under a second alone, a repository on disk and GitHub in memory; no other test holds a job
// of no tests to its own file.
#[tokio::test]
async fn a_design_tree_check_that_failed_fails_the_commit_by_its_step_and_runs_no_test_again() {
    let step = r#"<testsuites><testsuite name="tree"><error message="the step Citations of the documents of the job failed"/></testsuite></testsuites>"#;
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let jobs = vec![
        passed("scope"),
        check("tree", red()),
        check("page", Outcome::Skipped),
        check("test", Outcome::Skipped),
        check("check", red()),
    ];
    hub.github()
        .of_workflow("ci.yml", &head, jobs, Some(("test-results", vec![file("tree", step)])));
    hub.fast_on(&head, true, Outcome::Passed);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.held, verdict.observations.len()), (&None, 0), "{verdict:?}");
    let failed = verdict.failed.expect("failed");
    assert!(!failed.contains("The fast workflow ran again"), "{failed}");
    assert!(failed.contains("- tree: failed (failure)"), "{failed}");
    assert!(
        failed.contains("tree: the step Citations of the documents of the job failed"),
        "{failed}"
    );
    assert!(
        failed.contains("`tree` of `ci.yml` did not pass on the commit"),
        "{failed}"
    );
    assert_eq!(runs(&hub), ci_runs(&head, 2), "only the full workflow ran, twice");
}

// A job that did not pass and left no results of its own, as one whose runner died before it named them, is let
// through only where the run again reproduces it, as a check the fast workflow runs by name, or where it only sums up
// the others, needing every other job of the full workflow as main holds it: beside a failed test of another job that
// would pass again, any other such job runs the full workflow again once, and fails the commit as the full workflows
// found it where that does not pass either, and no test is run again by the fast workflow. Well under a second alone, a
// repository on disk and GitHub in memory; no other test holds a red job with no results.
#[tokio::test]
async fn a_red_job_that_left_no_results_of_its_own_fails_the_commit_unless_the_run_again_or_the_sum_accounts_for_it() {
    let tests = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><failure/></testcase></testsuite></testsuites>"#;
    let judged = |workflow: bool, jobs: Vec<Check>| async move {
        let hub = Hub::new();
        if workflow {
            hub.with_workflow(CI);
        }
        let head = hub.committed().await;
        let files = vec![file("test", tests)];
        hub.github()
            .of_workflow("ci.yml", &head, jobs, Some(("test-results", files)));
        hub.fast_on(&head, true, Outcome::Passed);
        let verdict = hub.verdict(&head).await.unwrap().expect("judged");
        (verdict, runs(&hub).len())
    };
    // The docs left nothing, and neither the run again nor the sum accounts for them.
    let (verdict, ran) = judged(
        true,
        vec![check("docs", red()), check("test", red()), check("check", red())],
    )
    .await;
    let failed = verdict.failed.expect("the docs fail it");
    assert!(
        failed.contains("- docs: failed (failure)") && !failed.contains("The fast workflow ran again"),
        "{failed}"
    );
    assert_eq!(
        (ran, verdict.observations.len()),
        (2, 0),
        "only the full workflow is run again, once"
    );
    // The lint is a check the fast workflow runs by name, which the run again passes; `check` sums up the others.
    let (verdict, ran) = judged(
        true,
        vec![check("lint", red()), check("test", red()), check("check", red())],
    )
    .await;
    assert_eq!(
        (verdict.failed, ran),
        (None, 2),
        "the run again accounts for the lint, the sum for check"
    );
    // With no file of the workflow on main, nothing says `check` only sums up the others.
    let (verdict, ran) = judged(false, vec![check("test", red()), check("check", red())]).await;
    assert!(
        verdict.failed.is_some_and(|f| f.contains("- check: failed (failure)")),
        "check fails it"
    );
    assert_eq!(ran, 2, "check is no sum, so the full workflow is run again once");
}

// A run again that judged nothing fails the commit, never holds it, said as the full workflows found it and as that run
// found it: on the commit, a run that uploaded no results, after which nothing is run on main; on main's head, a run
// whose job of the tests ended without judging the code, though the results it uploaded fail the test there as well.
// Well under a second alone each, a repository on disk and GitHub in memory; no other test holds a run again that
// judged nothing.
#[tokio::test]
async fn a_run_again_on_the_commit_or_on_mains_head_that_judged_nothing_fails_the_commit() {
    let hub = Hub::new();
    let (head, _) = hub.red_by_b().await;
    let jobs = vec![passed("lint"), passed("test")];
    hub.github().of_workflow("fast.yml", &head, jobs, None);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.held, None, "{verdict:?}");
    // A run again whose results could not be read tells nothing apart, so a search judges the whole check.
    assert_eq!(verdict.part, Some(Part::Whole), "{verdict:?}");
    let failed = verdict.failed.expect("failed");
    assert!(
        failed.starts_with(&format!("The full workflows ran on the commit {head}")),
        "{failed}"
    );
    let again = failed
        .split("The fast workflow ran again on the commit")
        .nth(1)
        .expect("the run again is said");
    assert!(
        again.contains("The run uploaded no JUnit results the engine can read"),
        "{failed}"
    );
    assert_eq!(runs(&hub).len(), 2, "nothing is run on main");

    let hub = Hub::new();
    let (head, main) = hub.red_by_b().await;
    hub.fast_on(&head, false, Outcome::Passed);
    let broken = vec![check("test", Outcome::Broken("cancelled".into()))];
    hub.github()
        .of_workflow("fast.yml", &main, broken, Some(("test-results", b(false))));
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.held, None, "main's run judged nothing: {verdict:?}");
    let failed = verdict.failed.expect("failed");
    let on_main = failed
        .split(&format!("What failed was run on the head of main, {main}:"))
        .nth(1)
        .expect("main's run is said");
    assert!(
        on_main.contains("- test: ended without judging the code (cancelled)"),
        "{failed}"
    );
    assert!(!failed.contains("These failed on the commit"), "{failed}");
    assert_eq!(runs(&hub).len(), 3);
}

// A test the run again did not run could not be run again: the commit fails as the full workflows found it and as the
// run again found it, which says the test was not run, and never says it failed again; nothing is run on main,
// whatever main would make of it. Counted as failed again, a test run on neither read "Failed again on the commit, and
// not on the head of main", and one that fails on main's head held the work for main. Well under a second alone each
// way, a repository on disk and GitHub in memory; no other test holds a test the run again did not run.
#[tokio::test]
async fn a_test_the_run_again_did_not_run_fails_the_commit_and_is_never_said_to_have_failed_again() {
    for fails_on_main in [false, true] {
        let hub = Hub::new();
        let (head, main) = hub.red_by_b().await;
        // The run again holds no test of that name.
        let ran = || vec![passed("lint"), passed("test")];
        hub.github()
            .of_workflow("fast.yml", &head, ran(), Some(("test-results", fast::junit_green())));
        if fails_on_main {
            hub.fast_on(&main, false, Outcome::Passed);
        } else {
            hub.github()
                .of_workflow("fast.yml", &main, ran(), Some(("test-results", fast::junit_green())));
        }
        let verdict = hub.verdict(&head).await.unwrap().expect("judged");
        assert_eq!(verdict.held, None, "{verdict:?}");
        let failed = verdict.failed.expect("failed");
        let again = failed
            .split("The fast workflow ran again on the commit")
            .nth(1)
            .expect("the run again is said");
        assert!(
            again.contains("- tools::tests::b: not run: no test in the run has this name"),
            "{failed}"
        );
        assert!(!failed.contains("These failed on the commit"), "{failed}");
        assert_eq!(runs(&hub).len(), 2, "nothing is run on main");
    }
}

// A full run whose `lint` is red has the job that sums the others up red as well, which is how every red of the real
// workflow looks: the summing job is no second red, so the check is run again and judged as `lint` alone, held where
// main's lint is red too. Where another job is red as well, one of tests that reported none failed of its own, the
// full workflow is run again once and the commit fails as the full workflows found it, though main's lint is red. Where
// the summing job is red alone, it is accounted for but is no check the fast workflow runs by name and nothing explains
// it, so that job is run again in its own run, once, and the commit fails where it is red again: a run by name again
// would find nothing red and pass it. In both, the workflow red again with nothing of its own to explain it is run on
// main's head as well, where its run judges nothing here, so main is not known to fail it. Reference: the summing job `check` of the project's
// own `ci.yml` (it needs every other job and runs `if: always()`), as `CI` here writes it. Well under a second alone
// each way, a repository on disk and GitHub in memory; no other test has the summing job red beside a red check or alone.
#[tokio::test]
async fn a_red_check_beside_the_red_job_that_sums_the_others_up_is_the_only_red_unless_another_job_is_red() {
    let page_ran = r#"<testsuites><testsuite name="src/page.test.ts"><testcase name="a page > shows the list"/></testsuite></testsuites>"#;
    let test_ran =
        r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.1"/></testsuite></testsuites>"#;
    for red_jobs in [&["lint", "check"][..], &["lint", "page", "check"][..], &["check"][..]] {
        let hub = Hub::new().with(names_kind);
        hub.with_workflow(CI);
        let head = hub.committed().await;
        let outcome = |name: &str| {
            if red_jobs.contains(&name) {
                red()
            } else {
                Outcome::Passed
            }
        };
        let jobs = vec![
            check("lint", outcome("lint")),
            check("page", outcome("page")),
            passed("test"),
            passed("docs"),
            check("check", outcome("check")),
        ];
        let files = vec![file("page", page_ran), file("test", test_ran)];
        hub.github()
            .of_workflow("ci.yml", &head, jobs, Some(("test-results", files)));
        let main = hub.main_on_github();
        hub.github()
            .of_workflow("fast.yml", &head, vec![check("lint", outcome("lint"))], None);
        hub.github()
            .of_workflow("fast.yml", &main, vec![check("lint", outcome("lint"))], None);
        let verdict = hub.verdict(&head).await.unwrap().expect("judged");
        match red_jobs {
            ["lint", "check"] => {
                assert_eq!(verdict.failed, None, "{verdict:?}");
                let held = verdict.held.expect("held: lint is red on main too");
                assert!(held.contains("`lint`"), "{held}");
                assert_eq!(runs(&hub).len(), 3, "the full workflows, the run again and main's head");
            }
            ["lint", "page", "check"] => {
                assert_eq!(verdict.held, None, "{verdict:?}");
                let failed = verdict.failed.expect("failed");
                assert!(failed.contains("- page: failed"), "{failed}");
                assert!(!failed.contains("The fast workflow ran again"), "{failed}");
                assert_eq!(
                    runs(&hub),
                    full_and_main(&head, &main),
                    "the full workflow, twice, then on main"
                );
            }
            ["check"] => {
                assert_eq!(verdict.held, None, "{verdict:?}");
                let failed = verdict.failed.expect("failed: the summing job alone is red");
                assert!(failed.contains("- check: failed"), "{failed}");
                assert!(!failed.contains("The fast workflow ran again"), "{failed}");
                // The job that sums the others up is run again in its own run, not the workflow: asked for once, then
                // on main's head.
                assert_eq!(
                    runs(&hub),
                    head_and_main(&head, &main),
                    "the full workflow once, then on main"
                );
                assert_eq!(hub.github().reruns_asked(), [check("check", red()).id]);
            }
            other => unreachable!("a case of the loop: {other:?}"),
        }
        // Where the project names the kind input, each dispatch of the workflow is sent the kind check, and the run again
        // of the summing job is none of them.
        let kinds = kinds_of(&hub, "ci.yml");
        assert!(
            !kinds.is_empty() && kinds.iter().all(|kind| kind.as_deref() == Some("check")),
            "{kinds:?}"
        );
    }
}
