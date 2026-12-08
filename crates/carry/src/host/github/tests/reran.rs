//! The check before a merge on the GitHub host where a full workflow ended with a job red that nothing explains: one that
//! ended without judging the code, or that failed with no failed test of its own, is no check the fast workflow runs by
//! name, and does not sum up other red jobs. The workflow is then run again on the same commit, once, as soon as its own
//! run has ended, and the run again is judged in place of the first: a job that passes there is said maybe flaky, and one
//! that does not pass fails the commit. Each test here runs in well under a second alone, a repository on disk and GitHub
//! in memory, and is the only one that holds its outcome to the runs of a workflow asked for again.

use super::fake::Turn;
use super::red::{CI, ci_runs, file, runs};
use super::slow::{Case, SLOW, fast_in_turn, junit_of};
use super::*;

fn red() -> Outcome {
    Outcome::Failed("failure".into())
}

/// The results of the jobs `page` and `test` of the project's full workflow, each passing its one test.
fn ci_results() -> Vec<(String, Vec<u8>)> {
    let page = r#"<testsuites><testsuite name="src/page.test.ts"><testcase name="a page > shows the list"/></testsuite></testsuites>"#;
    let test =
        r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a" time="0.1"/></testsuite></testsuites>"#;
    vec![file("page", page), file("test", test)]
}

/// The jobs of the full workflow, each passed but those `not_passed` gives in its place.
fn ci_jobs(not_passed: Vec<Check>) -> Vec<Check> {
    ["lint", "page", "test", "docs", "check"]
        .into_iter()
        .map(|name| {
            (not_passed.iter())
                .find(|job| job.name == name)
                .cloned()
                .unwrap_or_else(|| passed(name))
        })
        .collect()
}

/// A run of the full workflow with these jobs not passed, uploading the results of the page and the tests.
fn ci_run(not_passed: Vec<Check>) -> Turn<'static> {
    (ci_jobs(not_passed), Some(("test-results", ci_results())))
}

/// The value each run GitHub was asked for was named by, in order.
fn calls_of(hub: &Hub) -> Vec<String> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs
                .into_iter()
                .find(|(name, _)| name == "call")
                .map(|(_, call)| call),
            other => panic!("{other:?}"),
        })
        .collect()
}

// A job red with no failed test of its own, as the page's build failing at a step, runs its workflow again once, on the
// same commit and under a call of its own; the job passes there, so the commit passes, and the check says the job maybe
// flaky in its notes and as an observation, with the step GitHub named and the links of both runs. The job that sums the
// others up was red beside it and is no second red. The verdict is of the run again alone. Before, the commit failed at
// once, as a run of the first kind failed.
#[tokio::test]
async fn a_job_red_with_no_failed_test_that_passes_when_its_workflow_is_run_again_passes_the_commit_and_is_observed() {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let page = Check {
        failed_step: Some("Build the page".to_string()),
        ..check("page", red())
    };
    hub.github().of_workflow_in_turn(
        "ci.yml",
        &head,
        vec![ci_run(vec![page, check("check", red())]), ci_run(Vec::new())],
    );
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let flaky = format!(
        "The job `page` of `ci.yml` did not pass on the commit {head} (https://github.example/actions/runs/1000) at the \
         step `Build the page`, with no failed test of its own, and passed when the check ran `ci.yml` again on that \
         commit (https://github.example/actions/runs/1001): it may be flaky."
    );
    assert!(verdict.notes.contains(&flaky), "{:?}", verdict.notes);
    assert_eq!(verdict.observations, [flaky]);
    assert_eq!(runs(&hub), ci_runs(&head, 2));
    let calls = calls_of(&hub);
    assert_ne!(calls[0], calls[1], "the run again has a call of its own");
    let by = verdict.by.expect("the run judged is said");
    assert!(
        by.contains("actions/runs/1001") && !by.contains("actions/runs/1000"),
        "the check is judged by the run again: {by}"
    );
}

// The job that was red passes in the run again with no step named: the check says it without one.
#[tokio::test]
async fn a_job_red_that_passes_when_run_again_is_said_without_a_step_where_github_names_none() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let docs = check("docs", Outcome::Broken("cancelled".into()));
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![ci_run(vec![docs]), ci_run(Vec::new())]);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.failed, None, "{verdict:?}");
    assert_eq!(
        verdict.observations,
        [format!(
            "The job `docs` of `ci.yml` did not pass on the commit {head} (https://github.example/actions/runs/1000), \
             with no failed test of its own, and passed when the check ran `ci.yml` again on that commit \
             (https://github.example/actions/runs/1001): it may be flaky."
        )]
    );
}

// The run again fails a test of its own where the first run failed none: the test is run again by name, as any test the
// full workflows failed is, and where it passes there it is said maybe flaky; the job is not, as it did not pass in the
// run again. The test is judged by the run again, the first having reported none.
#[tokio::test]
async fn a_job_that_fails_a_test_when_run_again_is_judged_by_that_test() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = || vec![passed("lint"), check("test", red())];
    hub.github().of_workflow_in_turn(
        "ci.yml",
        &head,
        vec![
            (jobs(), Some(("test-results", fast::junit_green()))),
            (jobs(), Some(("test-results", fast::junit()))),
        ],
    );
    let b = &[("carry", "tools::tests::b", true, 300)];
    hub.github().of_workflow(
        "fast.yml",
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", junit_of("junit.xml", b))),
    );
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(verdict.observations.len(), 1, "{verdict:?}");
    let flaky = &verdict.observations[0];
    assert!(
        flaky.starts_with("The test `tools::tests::b` failed on the full workflows"),
        "{flaky}"
    );
    let ran = [
        ("ci.yml", head.as_str(), "", ""),
        ("ci.yml", head.as_str(), "", ""),
        ("fast.yml", head.as_str(), "tools::tests::b\n", "[\"lint\"]"),
    ];
    let ran: Vec<_> = (ran.iter())
        .map(|(w, c, t, k)| (w.to_string(), c.to_string(), t.to_string(), k.to_string()))
        .collect();
    assert_eq!(runs(&hub), ran);
}

// Of two full workflows, only the one with a job red that nothing explains is run again; the other's first run stands.
#[tokio::test]
async fn only_the_workflow_with_a_job_red_that_nothing_explains_is_run_again() {
    let hub = Hub::new().with(super::again::two_full);
    let head = hub.committed().await;
    let green = Some(("test-results", fast::junit_green()));
    hub.github()
        .of_workflow("ci.yml", &head, vec![passed("lint"), passed("test")], green.clone());
    hub.github().of_workflow_in_turn(
        "slow.yml",
        &head,
        vec![
            (vec![check("proof", red())], green.clone()),
            (vec![passed("proof")], green),
        ],
    );
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.failed, None, "{verdict:?}");
    let workflows: Vec<String> = runs(&hub).into_iter().map(|(workflow, ..)| workflow).collect();
    assert_eq!(workflows, ["ci.yml", "slow.yml", "slow.yml"]);
    assert_eq!(verdict.observations.len(), 1, "{verdict:?}");
    assert!(verdict.observations[0].starts_with("The job `proof` of `slow.yml` did not pass"));
}

// The check given again as the same round, its runs having ended, finds the run again by its call and asks for none:
// both runs of the workflow are read where they stand, and the verdict is the same.
#[tokio::test]
async fn a_check_given_again_reads_the_run_again_it_asked_for_and_asks_for_none() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().of_workflow_in_turn(
        "ci.yml",
        &head,
        vec![ci_run(vec![check("docs", red())]), ci_run(Vec::new())],
    );
    let round = hub.round();
    let first = hub.verdict_of(&head, round).await.expect("judged");
    assert_eq!(runs(&hub), ci_runs(&head, 2));
    assert_eq!(first.observations.len(), 1, "{first:?}");
    let again = hub.verdict_of(&head, round).await.expect("judged");
    assert_eq!(runs(&hub), ci_runs(&head, 2), "nothing is asked for twice");
    assert_eq!(
        (&again.failed, &again.observations),
        (&first.failed, &first.observations)
    );
}

// The workflow is run again as soon as its own run has ended, not when the other workflows' have: the run again is asked
// for while another workflow's run is still under way, so that the check waits for the longest of the chains and not for
// the sum of the two longest runs.
#[tokio::test]
async fn the_run_again_is_asked_for_while_another_workflows_run_is_still_under_way() {
    let hub = Hub::new().with(super::again::two_full);
    let head = hub.committed().await;
    hub.github().of_workflow_in_turn(
        "ci.yml",
        &head,
        vec![ci_run(vec![check("docs", red())]), ci_run(Vec::new())],
    );
    hub.github().of_workflow(
        "slow.yml",
        &head,
        vec![passed("proof")],
        Some(("test-results", fast::junit_green())),
    );
    hub.github().runs_go_on();
    let driving = async {
        super::again::asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        // The run of slow.yml is not finished: the third run is asked for with it still going on.
        super::again::asked_for(&hub, 3).await;
        hub.github().finish_runs();
    };
    let (place, main, repository, round) = (hub.place(), hub.main_on_github(), Mutex::new(()), hub.round());
    let on_branch = branch(&place);
    let mut stop = Stop::never();
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict(&on_branch, &head, &main, round, &repository, &mut stop),
        driving
    );
    let verdict = verdict.expect("checked").expect("nothing stopped it");
    assert_eq!(verdict.failed, None, "{verdict:?}");
    let workflows: Vec<String> = runs(&hub).into_iter().map(|(workflow, ..)| workflow).collect();
    assert_eq!(workflows, ["ci.yml", "slow.yml", "ci.yml"]);
}

/// The workflow whose first run is `first`, run again once with every job passing: the commit passes, with the one job
/// `flaky` said maybe flaky, and the workflow was asked for twice and nothing else was.
async fn passes_when_run_again(first: Turn<'static>, flaky: &str) {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![first, ci_run(Vec::new())]);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.failed, None, "{flaky}: {verdict:?}");
    assert_eq!(verdict.observations.len(), 1, "{flaky}: {verdict:?}");
    assert!(
        verdict.observations[0].starts_with(&format!("The job `{flaky}` of `ci.yml` did not pass on the commit")),
        "{:?}",
        verdict.observations
    );
    assert_eq!(runs(&hub), ci_runs(&head, 2), "{flaky}");
}

// A check the fast workflow runs by name that ended without judging the code is no red the run again would find again,
// and the job that sums the others up beside it is no second red: the workflow is run again once, and where the check
// passes there the commit passes with the check said maybe flaky. Before, the commit failed at once.
#[tokio::test]
async fn a_check_that_ended_without_judging_the_code_runs_the_workflow_again_beside_the_sum() {
    let broken = Outcome::Broken("cancelled".into());
    passes_when_run_again(ci_run(vec![check("lint", broken), check("check", red())]), "lint").await;
}

// Where a job that failed a test of its own is red beside one that ended without judging the code, the workflow is run
// again as well: the first is no reason to leave the second. Before, the commit failed at once.
#[tokio::test]
async fn a_job_that_ended_without_judging_the_code_runs_the_workflow_again_beside_a_job_that_failed_a_test() {
    let jobs = ci_jobs(vec![
        check("test", red()),
        check("page", Outcome::Broken("cancelled".into())),
        check("check", red()),
    ]);
    passes_when_run_again((jobs, Some(("test-results", fast::junit()))), "page").await;
}

// A test new to the project that took longer than the line only in the run again is judged by it: it is run again by
// name as one that took longer in the first run is, and the times of the check are of the run again, which the work's
// records keep beside the first run, told from it by `again`.
#[tokio::test]
async fn a_new_test_over_the_line_only_in_the_run_again_is_judged_and_both_runs_are_kept() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let ran = |tests: &[Case]| junit_of("test.xml", tests);
    let first: &[Case] = &[("carry", "tools::tests::a", true, 10)];
    let second: &[Case] = &[("carry", "tools::tests::a", true, 10), ("carry", SLOW, true, 300)];
    let jobs = |docs: Outcome| vec![passed("lint"), passed("test"), check("docs", docs)];
    hub.github().of_workflow_in_turn(
        "ci.yml",
        &head,
        vec![
            (jobs(red()), Some(("test-results", ran(first)))),
            (jobs(Outcome::Passed), Some(("test-results", ran(second)))),
        ],
    );
    fast_in_turn(&hub, &head, &[&[("carry", SLOW, true, 100)]]);
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    let named: Vec<(String, String)> = (runs(&hub).into_iter())
        .map(|(workflow, _, tests, _)| (workflow, tests))
        .collect();
    assert_eq!(
        named,
        [
            ("ci.yml".to_string(), String::new()),
            ("ci.yml".to_string(), String::new()),
            ("fast.yml".to_string(), format!("{SLOW}\n")),
        ]
    );
    let full: Vec<u32> = (readings.iter())
        .filter(|reading| reading.source == work::Source::Full)
        .map(|reading| reading.again)
        .collect();
    assert_eq!(full, [0, 1], "the first run and the run again are two readings");
}
