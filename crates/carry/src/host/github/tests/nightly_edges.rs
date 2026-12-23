//! The nightly workflows of a project, at the edges of what GitHub lists: each conclusion GitHub's REST API documents for a
//! workflow run, and a project that names more than one workflow.

use std::sync::Arc;

use service::{Clock, TokioClock};
use store::{NightlyRead, NightlyState};
use tokio::sync::mpsc::unbounded_channel;
use work::Time;

use super::super::api::Past;
use super::super::nightly::classify;
use super::fast::{job, junit};
use super::*;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;
const NIGHT: u64 = 1_795_000_000_000;

fn run(id: u64, conclusion: Option<&str>, days_before: u64) -> Past {
    let started = NIGHT - days_before * DAY;
    Past {
        id,
        url: format!("https://github.example/actions/runs/{id}"),
        commit: format!("commit-{id}"),
        completed: conclusion.is_some(),
        conclusion: conclusion.map(str::to_string),
        started,
        ended: conclusion.map(|_| started + HOUR),
    }
}

// What GitHub's REST API documents of a workflow run's `conclusion` (success, failure, neutral, cancelled, skipped,
// timed_out, action_required, stale, startup_failure): only success is a pass, only failure, timed_out and
// startup_failure are failures, and the rest judged nothing of the code, so that a workflow whose latest runs ended so is
// not taken for green after them and is not taken for red either. Reference: GitHub REST API, "List workflow runs for a
// workflow", the `conclusion` values.
#[test]
fn each_conclusion_github_documents_is_a_pass_a_failure_or_no_judgment_of_the_code() {
    let wrong = |what: &str, got: NightlyState, wanted: NightlyState| format!("{what}: {got:?}, wanted {wanted:?}");
    let mut wrong_ones = Vec::new();
    for (conclusion, as_latest_after_a_pass) in [
        ("success", NightlyState::Passed),
        ("failure", NightlyState::Failed),
        ("timed_out", NightlyState::Failed),
        ("startup_failure", NightlyState::Failed),
        ("neutral", NightlyState::NotRun),
        ("cancelled", NightlyState::NotRun),
        ("skipped", NightlyState::NotRun),
        ("action_required", NightlyState::NotRun),
        ("stale", NightlyState::NotRun),
    ] {
        let runs = [
            run(1, Some("success"), 2),
            run(2, Some("success"), 1),
            run(3, Some(conclusion), 0),
        ];
        let got = classify(&runs, NIGHT, "main", None).state;
        if got != as_latest_after_a_pass {
            wrong_ones.push(wrong(conclusion, got, as_latest_after_a_pass));
        }
    }
    assert!(wrong_ones.is_empty(), "{wrong_ones:#?}");
}

// A failure stays a failure however long ago the run was and whatever else is listed: the workflow not having run since
// is no reason to say it has not run instead of that it failed, and a run still going or queued after it judges nothing.
#[test]
fn a_failure_stands_for_as_long_as_the_runs_after_it_judge_nothing() {
    let runs = [
        run(1, Some("success"), 40),
        run(2, Some("failure"), 30),
        run(3, None, 0),
    ];
    let said = classify(&runs, NIGHT + 365 * DAY, "main", None);
    assert_eq!(said.state, NightlyState::Failed);
    assert_eq!(said.run.map(|run| run.id), Some(2));
}

// A run that passed after the failure ends it, the runs listed in any order; a passed run is the one a pass rests on. Each
// of the six orders the three runs may be listed in says so: a list kept in the order GitHub gives it, newest first, is
// but one of them.
#[test]
fn a_pass_after_a_failure_is_the_workflow_passing_in_whatever_order_the_runs_are_listed() {
    let runs = [
        run(1, Some("success"), 2),
        run(2, Some("failure"), 1),
        run(3, Some("success"), 0),
    ];
    let mut wrong = Vec::new();
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let listed: Vec<Past> = order.iter().map(|&at| runs[at].clone()).collect();
        let said = classify(&listed, NIGHT, "main", None);
        let id = said.run.map(|run| run.id);
        if (said.state, id) != (NightlyState::Passed, Some(3)) {
            wrong.push(format!("listed as {order:?}: {:?} on run {id:?}", said.state));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn declaring(workflows: &[&str]) -> impl FnOnce(&mut Config) {
    let workflows: Vec<String> = workflows.iter().map(|w| w.to_string()).collect();
    move |config| {
        config.ci.as_mut().expect("the tests' project has CI").nightly = Some(flow::agents::CiNightly {
            workflows,
            results: "test-results".to_string(),
            step_seconds: Vec::new(),
            tests: Vec::new(),
            start_every: std::collections::BTreeMap::new(),
        });
    }
}

// A project that names two nightly workflows has each read on its own, once each reading: a failed one and a passing one
// are told apart, each hour's look is one request for each, and what GitHub answers as unchanged for one is not taken
// for the other's. Reference: acceptance 18 of work 577 (at most one list request for each declared workflow in each
// reading, none that runs a workflow).
#[tokio::test(start_paused = true)]
async fn two_declared_workflows_are_each_read_once_in_a_reading_and_each_as_its_own_runs_say() {
    let hub = Hub::new().with(declaring(&["nightly.yml", "soak.yml"]));
    hub.github()
        .scheduled("nightly.yml", "main", run(1, Some("success"), 1), Vec::new(), None);
    hub.github()
        .scheduled("nightly.yml", "main", run(2, Some("success"), 0), Vec::new(), None);
    hub.github().scheduled(
        "soak.yml",
        "main",
        run(11, Some("failure"), 0),
        vec![job("soak", super::super::api::Outcome::Failed("failure".into()), 31)],
        Some(("test-results", junit())),
    );
    let clock: Arc<dyn Clock> = Arc::new(TokioClock::new(Time(NIGHT)));
    let nightly = GitHub::nightly(&hub.host, "wf", clock, NIGHTLY_EVERY);
    let (said, mut readings) = unbounded_channel::<NightlyRead>();
    on_main_without_schedule(&hub);
    let running = tokio::spawn(holding_the_clock(nightly.run(move |read| {
        let _ = said.send(read);
    })));
    let first = [readings.recv().await.unwrap(), readings.recv().await.unwrap()];
    assert_eq!(first[0].workflow, "nightly.yml");
    assert_eq!(first[0].state, NightlyState::Passed);
    assert_eq!(first[0].run.as_ref().map(|run| run.id), Some(2));
    assert_eq!(first[1].workflow, "soak.yml");
    assert_eq!(first[1].state, NightlyState::Failed);
    assert_eq!(first[1].run.as_ref().map(|run| run.id), Some(11));
    let asked = |hub: &Hub| {
        (hub.github().asked().iter())
            .filter(|asked| matches!(asked, Asked::Latest { .. }))
            .count()
    };
    assert_eq!(asked(&hub), 2, "one request for each workflow");
    tokio::time::advance(std::time::Duration::from_secs(3600)).await;
    let second = [readings.recv().await.unwrap(), readings.recv().await.unwrap()];
    assert_eq!(asked(&hub), 4, "one request for each workflow in each reading");
    assert_eq!(
        hub.github()
            .latest_looked()
            .iter()
            .map(|look| look.counted)
            .collect::<Vec<_>>(),
        [true, true, false, false],
        "each workflow sends the entity tag of its own answer"
    );
    assert_eq!(second[0].state, NightlyState::Passed);
    assert_eq!(second[1].state, NightlyState::Failed);
    assert!(
        second[1].same_as(&first[1]),
        "the same failed run says no more than it said"
    );
    running.abort();
}
