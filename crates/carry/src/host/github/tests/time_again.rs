//! The check before a merge on the GitHub host where the tests that passed in the full workflows took longer together
//! than the history of their machine says and nothing else failed: the full workflows are run again once, on the same
//! commit and on the machine that was slow, and the run again is judged in place of the first. The commit fails only
//! where the tests took longer again. Each test here runs in well under a second alone, a repository on disk and GitHub
//! in memory, and is the only one that holds the verdict to the run again for time.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::fake::Turn;
use super::slow::{jobs_of, junit_of};
use super::*;

/// The merged checks of the machine `machine`: `checks` of them, each with the one test `tools::tests::a` at 100 ms.
fn history_of(machine: &str, checks: u64) -> driver::timed::Suites {
    let key = work::timed::NamedTest::of("carry", "tools::tests::a");
    let merges: Vec<driver::timed::Merge> = (1..=checks)
        .map(|n| driver::timed::Merge {
            work: store::WorkNumber(n),
            time: None,
            jobs: BTreeMap::new(),
            workflows: Default::default(),
            tests: BTreeMap::from([(key, 100)]),
            machines: BTreeMap::from([(key, work::timed::MachineName::of(machine))]),
        })
        .collect();
    driver::timed::suites(&merges, 19)
}

/// The JUnit of a run whose one test, `tools::tests::a`, took `millis`, in the file of the job `test`, which says its
/// machine is `m`.
fn on_m(millis: u64) -> Vec<(String, Vec<u8>)> {
    let seconds = millis as f64 / 1000.0;
    let xml = format!(
        r#"<testsuites><properties><property name="machine" value="m"/></properties><testsuite name="carry"><testcase name="tools::tests::a" time="{seconds}"/></testsuite></testsuites>"#
    );
    vec![("test.xml".to_string(), xml.into_bytes())]
}

/// A run of the full workflow whose jobs passed, its one test having taken `millis`, on the machine `m`.
fn run_on_m(millis: u64) -> Turn<'static> {
    (
        vec![passed("lint"), passed("test")],
        Some(("test-results", on_m(millis))),
    )
}

/// The value each run GitHub was asked for was named by, with the workflow, in order.
fn calls_of(hub: &Hub) -> Vec<(String, String)> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { workflow, inputs, .. } => (inputs.into_iter())
                .find(|(name, _)| name == "call")
                .map(|(_, call)| (workflow, call)),
            other => panic!("{other:?}"),
        })
        .collect()
}

/// The `again` of each reading of the full workflows, in the order they were said, and what the test took in it.
fn again_of(readings: &[work::Reading]) -> Vec<(u32, Option<u64>)> {
    (readings.iter())
        .filter(|reading| reading.source == work::timed::Source::Full)
        .map(|reading| (reading.again, reading.tests.first().and_then(|test| test.millis)))
        .collect()
}

/// Has the run of any workflow GitHub is asked for beyond the `most`th fail the test where it is asked for, so that a
/// check that asks for one run too many fails the test and does not ask for runs without end.
fn at_most(hub: &Hub, most: usize) {
    let asked = std::sync::Arc::new(AtomicUsize::new(0));
    hub.github().on_dispatch(move || {
        let before = asked.fetch_add(1, Ordering::SeqCst);
        assert!(
            before < most,
            "a run beyond the {most} the check may ask for was asked for"
        );
    });
}

/// The turns of the full workflow `ci.yml` where its first run took 500 ms, its run again for time had a job red with no
/// failed test of its own, and its run again for that job took `third` ms.
fn red_job_in_the_run_again(third: u64) -> Vec<Turn<'static>> {
    let docs_red = (
        vec![
            passed("lint"),
            passed("test"),
            check("docs", Outcome::Broken("cancelled".into())),
        ],
        Some(("test-results", on_m(150))),
    );
    vec![run_on_m(500), docs_red, run_on_m(third)]
}

/// A host that declares the machines `14900k` and `nuc`, in this order, for the full workflows, and the commit of its
/// work: both have an idle runner until the first run is asked for, and from then the runner of `14900k` is busy.
async fn with_two_machines() -> (Hub, String) {
    let hub = Hub::new().with(|config| {
        config.runners = ["github", "14900k", "nuc"].map(str::to_string).to_vec();
        config.ci.as_mut().expect("a declaration").full.runners = ["14900k", "nuc"].map(str::to_string).to_vec();
    });
    let head = hub.committed().await;
    let listed = |busy_14900k: bool| {
        vec![
            super::loads::runner("big-1", true, Some(busy_14900k), "14900k"),
            super::loads::runner("small-1", true, Some(false), "nuc"),
        ]
    };
    hub.github().lists_runners(Ok(listed(false)), None);
    let github = hub.host.clone();
    hub.github().on_dispatch(move || {
        github.api.lists_runners(Ok(listed(true)), None);
    });
    (hub, head)
}

/// The value of the input `runner` of each run GitHub was asked for, in order.
fn runners_of(hub: &Hub) -> Vec<String> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == "runner").map(|(_, m)| m),
            _ => None,
        })
        .collect()
}

/// The machine and why of each place the readings of the full workflows say their runs were given, in order.
fn places_of(readings: &[work::Reading]) -> Vec<(String, String)> {
    (readings.iter())
        .filter(|reading| reading.source == work::timed::Source::Full)
        .filter_map(|reading| reading.picked.clone())
        .map(|picked| (picked.machine, picked.why))
        .collect()
}

// The tests took 500 ms, past 1.7 times the 100 ms median of the machine's merged checks, in the first run, and 150 ms,
// within the line, in the run again on the same commit: the commit passes, the check says that the first run was past
// the line and the run again was not, with the links of both, and the run again is read with an `again` above the first
// run's, which is what the machine's history keeps of this check. Before, the commit failed on the first run.
#[tokio::test]
async fn a_check_past_the_history_of_its_machine_that_is_within_it_when_run_again_passes_the_commit() {
    let hub = Hub::new().with(super::lots::with_manifest);
    let head = hub.committed().await;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![run_on_m(500), run_on_m(150)]);
    let (verdict, readings) = hub
        .judged_by_history(&head, &[], super::ends::history_of_m_suites(20))
        .await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let said = "The tests that ran on the machine m took longer than that machine's own history says in the first run of \
                the full workflows (https://github.example/actions/runs/1000), and did not in the run again on the same \
                commit and machine (https://github.example/actions/runs/1001), so the commit is not held for how long \
                its tests took.";
    assert!(verdict.notes.iter().any(|note| note == said), "{:?}", verdict.notes);
    let by = verdict.by.expect("the run judged is said");
    assert!(
        by.contains("actions/runs/1001") && !by.contains("actions/runs/1000"),
        "the check is judged by the run again: {by}"
    );
    assert_eq!(
        again_of(&readings),
        [(0, Some(500)), (4, Some(150))],
        "the run again is read above the first run, and is the check's"
    );
    assert_eq!(calls_of(&hub).len(), 2, "{:?}", calls_of(&hub));
    super::lots::assert_manifest_inputs(&hub, std::slice::from_ref(&head));
}

// The tests took longer than the line in both runs: the commit fails, what it says opens with the first run's link and
// that the tests took longer again, and then says the run again's sums; the full workflow was asked for twice, no more.
#[tokio::test]
async fn a_check_past_the_history_of_its_machine_in_both_runs_fails_the_commit_after_two_runs() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![run_on_m(500), run_on_m(600)]);
    at_most(&hub, 2);
    let (verdict, _) = hub
        .judged_by_history(&head, &[], super::ends::history_of_m_suites(20))
        .await;
    let failed = verdict.failed.expect("the commit fails");
    assert!(
        failed.starts_with(
            "The tests took longer than their machine's own history says in the first run of the full workflows \
             (https://github.example/actions/runs/1000), and the check ran the full workflows again on the same \
             commit and machine. They took longer in that run too.\n\nThe tests that ran on the machine m took longer"
        ),
        "{failed}"
    );
    assert!(failed.contains("took 600 ms together here"), "{failed}");
    assert_eq!(calls_of(&hub).len(), 2, "no third run: {:?}", calls_of(&hub));
}

// Where the tests were within the line the first time, nothing is run again; and where the machine has too few merged
// checks to be judged, nothing is run again though the tests took long.
#[tokio::test]
async fn a_check_within_the_history_or_on_a_machine_not_judged_is_run_once() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().of_workflow_in_turn("ci.yml", &head, vec![run_on_m(150)]);
    let (verdict, _) = hub
        .judged_by_history(&head, &[], super::ends::history_of_m_suites(20))
        .await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    assert_eq!(calls_of(&hub).len(), 1);

    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().of_workflow_in_turn("ci.yml", &head, vec![run_on_m(500)]);
    let (verdict, _) = hub.judged_by_history(&head, &[], history_of("m", 5)).await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    assert_eq!(calls_of(&hub).len(), 1);
}

// The run again goes to the machine the first run was slow on, though another has an idle runner then: the first run
// goes to the first declared machine, `14900k`, whose runner is busy afterwards, and the machine `nuc` is idle for the
// run again, which is kept from it. Fails where the run again takes the machine `nuc`, whose history says nothing of
// this check, and where it goes anywhere but where the first was.
#[tokio::test]
async fn the_run_again_for_time_is_kept_to_the_machine_the_first_run_was_slow_on() {
    let (hub, head) = with_two_machines().await;
    let on_14900k = |millis: u64| -> Turn<'static> {
        let jobs = vec![
            passed("lint"),
            Check {
                labels: vec!["self-hosted".to_string(), "14900k".to_string()],
                ..passed("test")
            },
        ];
        (
            jobs,
            Some((
                "test-results",
                junit_of("test.xml", &[("carry", "tools::tests::a", true, millis)]),
            )),
        )
    };
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![on_14900k(500), on_14900k(150)]);
    let (verdict, readings) = hub.judged_by_history(&head, &[], history_of("14900k", 20)).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        runners_of(&hub),
        ["14900k", "14900k"],
        "both runs are on the slow machine"
    );
    assert_eq!(
        places_of(&readings),
        [
            ("14900k".to_string(), "first".to_string()),
            ("14900k".to_string(), "only".to_string())
        ]
    );
}

// The tests were slow on a machine that only their results name, `m`, and that the project does not declare: the run
// again is placed as any run is, at the time it is asked for, and not kept to a name that is no machine. The first run
// goes to the first declared machine, `14900k`, whose runner is busy afterwards, so the run again goes to `nuc`. Fails
// where the run again has no machine to be placed on, and where it is kept to the machine the first run was placed on.
#[tokio::test]
async fn the_run_again_for_time_of_a_machine_the_project_does_not_declare_is_placed_as_any_run_is() {
    let (hub, head) = with_two_machines().await;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![run_on_m(500), run_on_m(150)]);
    let (verdict, readings) = hub
        .judged_by_history(&head, &[], super::ends::history_of_m_suites(20))
        .await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        runners_of(&hub),
        ["14900k", "nuc"],
        "the run again took the machine with an idle runner"
    );
    assert_eq!(
        places_of(&readings),
        [
            ("14900k".to_string(), "first".to_string()),
            ("nuc".to_string(), "first".to_string())
        ]
    );
}

// The run again has a job red with no failed test of its own, and its workflow is run again for that, as any run is: the
// three runs of the workflow, the first, the run again for time and its run again for the job, are asked for under three
// calls that differ, and the commit passes on the last, which is judged whole.
#[tokio::test]
async fn a_run_again_for_time_whose_job_is_red_is_run_again_for_the_job_under_a_call_of_its_own() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, red_job_in_the_run_again(150));
    let (verdict, readings) = hub
        .judged_by_history(&head, &[], super::ends::history_of_m_suites(20))
        .await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let calls = calls_of(&hub);
    assert_eq!(calls.len(), 3, "{calls:?}");
    let distinct: std::collections::BTreeSet<&String> = calls.iter().map(|(_, call)| call).collect();
    assert_eq!(distinct.len(), 3, "no two runs share a call: {calls:?}");
    let agains: Vec<u32> = again_of(&readings).into_iter().map(|(again, _)| again).collect();
    assert_eq!(
        agains,
        [0, 4, 5],
        "the run again for the job is one above the run again for time"
    );
}

// The run again for the job that the run again for time needed is past the line as well: the commit fails by it, saying
// the first run's link and that the tests took longer again, and no run is asked for after it, the three the commit
// has being all: a run again for time is asked for once. Fails where the run judged last is asked for again for time, as
// the first is, which the run asked for beyond the third fails.
#[tokio::test]
async fn a_run_again_for_time_whose_run_again_for_a_job_is_past_the_line_fails_the_commit_with_no_fourth_run() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, red_job_in_the_run_again(600));
    at_most(&hub, 3);
    let (verdict, readings) = hub
        .judged_by_history(&head, &[], super::ends::history_of_m_suites(20))
        .await;
    let failed = verdict.failed.expect("the commit fails");
    assert!(
        failed.starts_with(
            "The tests took longer than their machine's own history says in the first run of the full workflows \
             (https://github.example/actions/runs/1000), and the check ran the full workflows again on the same \
             commit and machine. They took longer in that run too."
        ),
        "{failed}"
    );
    assert!(failed.contains("took 600 ms together here"), "{failed}");
    assert_eq!(calls_of(&hub).len(), 3, "{:?}", calls_of(&hub));
    let agains: Vec<u32> = again_of(&readings).into_iter().map(|(again, _)| again).collect();
    assert_eq!(agains, [0, 4, 5]);
}

// The run again for time has a test that failed, in a job that failed with it: the commit is judged by that, as any
// commit whose full workflows failed a test is, the test run again by name by the fast workflow on the commit and on
// main's head, where it passes; and the full workflows are not run a third time for how long the tests took, though
// the test took longer than the line. Fails where the commit is judged by the time, or where the red run is run again.
#[tokio::test]
async fn a_run_again_for_time_with_a_failed_test_is_judged_by_that_and_asks_for_no_third_run() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let on_a = |passes: bool| [("carry", "tools::tests::a", passes, 600)];
    let red_run = (
        jobs_of(&on_a(false)),
        Some(("test-results", junit_of("test.xml", &on_a(false)))),
    );
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![run_on_m(500), red_run]);
    for (commit, passes) in [(&head, false), (&main, true)] {
        hub.github().of_workflow(
            "fast.yml",
            commit,
            jobs_of(&on_a(passes)),
            Some(("test-results", junit_of("junit.xml", &on_a(passes)))),
        );
    }
    at_most(&hub, 4);
    let (verdict, readings) = hub
        .judged_by_history(&head, &[], super::ends::history_of_m_suites(20))
        .await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.expect("the commit fails");
    assert!(!failed.contains("took longer"), "{failed}");
    assert!(
        failed.contains("https://github.example/actions/runs/1001") && !failed.contains("actions/runs/1000"),
        "the run again's test is what failed: {failed}"
    );
    assert!(
        failed.ends_with("These failed on the commit, but not on the head of main: `tools::tests::a`."),
        "{failed}"
    );
    let ran = [
        ("ci.yml", head.as_str(), ""),
        ("ci.yml", head.as_str(), ""),
        ("fast.yml", head.as_str(), "tools::tests::a\n"),
        ("fast.yml", main.as_str(), "tools::tests::a\n"),
    ];
    let ran: Vec<(String, String, String)> = (ran.iter())
        .map(|(workflow, commit, tests)| (workflow.to_string(), commit.to_string(), tests.to_string()))
        .collect();
    let runs: Vec<(String, String, String)> = (super::red::runs(&hub).into_iter())
        .map(|(workflow, commit, tests, _)| (workflow, commit, tests))
        .collect();
    assert_eq!(
        runs, ran,
        "the full workflows twice, then the test by name on the commit and on main's head"
    );
    let agains: Vec<u32> = again_of(&readings).into_iter().map(|(again, _)| again).collect();
    assert_eq!(agains, [0, 4]);
}

// A round tried again after the run again was asked for reads both runs and asks for no run: the calls are the same.
#[tokio::test]
async fn a_round_tried_again_after_the_run_again_for_time_asks_for_no_third_run() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![run_on_m(500), run_on_m(600)]);
    at_most(&hub, 2);
    let Asking::Round(run, number) = hub.round() else {
        panic!("a round of the check")
    };
    let mut verdicts = Vec::new();
    for tried in [number, number + 1] {
        let mut stop = Stop::never().suites(super::ends::history_of_m_suites(20));
        let (place, main) = (hub.place(), hub.main_on_github());
        let verdict = (hub.host)
            .verdict_at(
                &branch(&place),
                &head,
                &main,
                Asking::Round(run, tried),
                &Mutex::new(()),
                &mut stop,
            )
            .await
            .expect("checked")
            .expect("nothing stopped it");
        verdicts.push(verdict.failed);
    }
    assert!(verdicts[0].is_some(), "{verdicts:?}");
    assert_eq!(
        verdicts[0], verdicts[1],
        "the round tried again reads the same two runs"
    );
    assert_eq!(calls_of(&hub).len(), 2, "{:?}", calls_of(&hub));
}

// The tests were past the history of their machine in the first run and within it in the run again, and the project has
// the runs a check judged a commit by recorded on it: the check run names the run again alone, and a round tried again,
// which reads the same two runs, finds the check run the round before made and makes no second. Fails where the first
// run is named, or where each round makes one.
#[tokio::test]
async fn the_record_of_a_run_again_for_time_names_it_and_a_round_tried_again_makes_no_second_check_run() {
    let hub = Hub::new().with(super::record::publishing);
    let head = hub.committed().await;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![run_on_m(500), run_on_m(150)]);
    at_most(&hub, 2);
    let Asking::Round(run, number) = hub.round() else {
        panic!("a round of the check")
    };
    for tried in [number, number + 1] {
        let mut stop = Stop::never().suites(super::ends::history_of_m_suites(20));
        let (place, main) = (hub.place(), hub.main_on_github());
        let verdict = (hub.host)
            .verdict_at(
                &branch(&place),
                &head,
                &main,
                Asking::Round(run, tried),
                &Mutex::new(()),
                &mut stop,
            )
            .await
            .expect("checked")
            .expect("nothing stopped it");
        assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    }
    let made = hub.github().check_runs_made();
    assert_eq!(made.len(), 1, "{made:?}");
    let record: serde_json::Value = serde_json::from_str(&made[0].1.text).expect("the record is JSON");
    assert_eq!(
        record["runs"],
        serde_json::json!([{"workflow": "ci.yml", "run": 1001, "attempt": 1}])
    );
    let calls = hub.github().calls();
    let count = |name: &str| calls.iter().filter(|call| **call == name).count();
    assert_eq!((count("check_runs"), count("create_check_run")), (2, 1), "{calls:?}");
}

impl Hub {
    /// As [`Hub::judged_by_history`] where the project runs its lint first, beside the full workflows: its runs go on
    /// until the full run is cancelled, as the lint failed, and are finished at once from then.
    async fn judged_beside_the_lint(
        &self,
        commit: &str,
        suites: driver::timed::Suites,
    ) -> (Verdict, Vec<work::Reading>) {
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::RoundReply::new(WORK, RunId(1), to);
        let mut stop = Stop::never().hosting(reply.hosting()).suites(suites);
        let (place, main, repository) = (self.place(), self.main_on_github(), Mutex::new(()));
        let on_branch = branch(&place);
        let finishing = async {
            until("the full run is cancelled", || !cancelled(self).is_empty()).await;
            loop {
                self.github().finish_runs();
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        };
        let verdict = tokio::select! {
            verdict = (self.host).verdict_at(&on_branch, commit, &main, self.round(), &repository, &mut stop) => verdict,
            () = finishing => unreachable!("the finishing never ends"),
        };
        let verdict = verdict.expect("the check judges").expect("it was not told to stop");
        (verdict, super::ends::timed(&mut said))
    }
}

// The project runs its lint first, beside the full workflows, and the lint fails while the full run goes on and passes
// when run again: the full workflows are asked for anew, their job `docs` is red with no failed test and is run again,
// that run is past the line, and the full workflows are run again for time, within it. The five runs of the full
// workflows and of the lint the round asks for are each asked for under a call of its own, and the readings of the full
// workflows are told apart by `again`: none for the run cancelled, two for the run asked for anew, three for its run
// again for the job, and six, four above the run asked for anew, for the run again for time. Fails where the run again
// for time has the call of another run of the round, as the run again for the job's would be at one above the run
// asked for anew, and where the values of `again` are not these.
#[tokio::test]
async fn a_round_that_asks_for_the_full_workflows_anew_and_for_a_job_and_for_time_asks_for_each_under_its_own_call() {
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").full.first_checks = vec!["lint".to_string()];
    });
    let head = hub.committed().await;
    let lint = |outcome: Outcome| (vec![check("lint", outcome)], None);
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &head,
        vec![lint(Outcome::Failed("failure".into())), lint(Outcome::Passed)],
    );
    let docs_red = (
        vec![
            passed("lint"),
            passed("test"),
            check("docs", Outcome::Broken("cancelled".into())),
        ],
        Some(("test-results", on_m(150))),
    );
    // The turns of the full workflows: the run cancelled, the run asked for anew, its run again for the job, and the run
    // again for time.
    hub.github().of_workflow_in_turn(
        "ci.yml",
        &head,
        vec![run_on_m(150), docs_red, run_on_m(500), run_on_m(150)],
    );
    hub.github().runs_go_on();
    at_most(&hub, 6);
    let (verdict, readings) = hub
        .judged_beside_the_lint(&head, super::ends::history_of_m_suites(20))
        .await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert!(
        verdict
            .notes
            .iter()
            .any(|note| note
                .starts_with("The tests that ran on the machine m took longer than that machine's own history")),
        "{:?}",
        verdict.notes
    );
    let calls = calls_of(&hub);
    let distinct: std::collections::BTreeSet<&(String, String)> = calls.iter().collect();
    assert_eq!(calls.len(), 6, "{calls:?}");
    assert_eq!(
        distinct.len(),
        calls.len(),
        "no two runs of the round share a call: {calls:?}"
    );
    let agains: Vec<u32> = again_of(&readings).into_iter().map(|(again, _)| again).collect();
    assert_eq!(agains, [0, 2, 3, 6]);
}
