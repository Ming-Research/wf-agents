//! What the engine read of a project's nightly workflows (`[ci.nightly]`), told to the loop as the engine's watch tells it,
//! as `GET /api/v1/attention` (what `wf-agents wait` gives) and `GET /api/v1/system` (the System view) give it.

use std::time::Duration;

use serde_json::{Value, json};
use service::Scripted;
use store::{NightlyFound, NightlyJob, NightlyRead, NightlyRun, NightlyState, NightlyTest, NightlyTests, Store};
use work::Time;

use crate::routes::{START, get_json, pass, running_kept, trial_flow, trial_script};

const HOUR: u64 = 3_600_000;

/// The interface over the trial flow's loop, and the handle the engine's watch tells the loop what it read by.
fn running_with_the_handle() -> (crate::routes::Running, service::Handle) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (running, _, handle) = running_kept(
        Box::new(store),
        dir,
        Scripted::new(trial_script()).carriers(&crate::routes::projects()),
        &trial_flow(),
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    (running, handle)
}

/// A reading of the workflow `nightly.yml` of the project `trial`, read at this time.
fn read(state: NightlyState, read_at: u64) -> NightlyRead {
    NightlyRead {
        project: "trial".to_string(),
        workflow: "nightly.yml".to_string(),
        read_at: Time(read_at),
        state,
        run: None,
        why: None,
        held: false,
        found: None,
    }
}

/// A reading of a run that failed and ended at this time, which says why as far as the engine read it.
fn failed(read_at: u64, ended: u64) -> NightlyRead {
    NightlyRead {
        run: Some(NightlyRun {
            id: 7,
            url: "https://github.example/actions/runs/7".to_string(),
            commit: "0123456789abcdef0123456789abcdef01234567".to_string(),
            at: Time(ended),
        }),
        found: Some(NightlyFound {
            jobs: vec![NightlyJob {
                name: "lint".to_string(),
                url: Some("https://github.example/actions/runs/7/job/1".to_string()),
                tail: Some("error: the end of the step that failed".to_string()),
            }],
            jobs_unreadable: None,
            tests: NightlyTests::Read {
                failed: vec![NightlyTest {
                    unit: "io".to_string(),
                    name: "hosts::a_test".to_string(),
                }],
                unbuilt: Vec::new(),
                more: 0,
            },
        }),
        ..read(NightlyState::Failed, read_at)
    }
}

fn kinds(answer: &Value) -> Vec<String> {
    (answer["lines"].as_array().unwrap().iter())
        .map(|line| line["kind"].as_str().unwrap().to_string())
        .collect()
}

fn mark(answer: &Value) -> String {
    answer["mark"].as_str().unwrap().to_string()
}

// A nightly run that failed on main is a line of a red main for `wf-agents wait`, with the run, the commit, the jobs and
// the tests that failed and none of what a failed step printed, which only the System view carries; it goes once the
// declaration no longer names the workflow, or the workflow passes. Reference: acceptance 12, 13, 16 and 17 of work 577.
#[tokio::test(start_paused = true)]
async fn a_failed_nightly_run_is_a_red_main_line_that_leaves_out_the_end_of_a_failed_step_and_the_system_view_gives_it()
{
    let (running, handle) = running_with_the_handle();
    let router = &running.router;
    handle.nightly_declared("trial", vec!["nightly.yml".to_string()]);
    handle.nightly(failed(START, START - 3 * HOUR));
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(kinds(&answer), ["mainRed"], "{answer}");
    let line = &answer["lines"][0];
    assert_eq!(line["project"], json!("trial"));
    assert_eq!(
        line["since"],
        json!(START - 3 * HOUR),
        "red since the end of the run that failed"
    );
    assert_eq!(line["tests"], json!([]));
    assert_eq!(line["works"], json!([]), "no work waits for it");
    let nightly = &line["nightly"][0];
    assert_eq!(nightly["workflow"], json!("nightly.yml"));
    assert_eq!(nightly["url"], json!("https://github.example/actions/runs/7"));
    assert_eq!(nightly["commit"], json!("0123456789abcdef0123456789abcdef01234567"));
    assert_eq!(nightly["jobs"][0]["name"], json!("lint"));
    assert_eq!(nightly["failed"][0]["name"], json!("hosts::a_test"));
    assert!(
        !line.to_string().contains("the end of the step that failed"),
        "wait carries no step's end: {line}"
    );

    let system = get_json(router, "/api/v1/system").await;
    let red = &system["redMain"][0];
    assert_eq!(red["project"], json!("trial"), "{system}");
    assert_eq!(red["since"], json!(START - 3 * HOUR));
    assert_eq!(
        red["nightly"][0]["jobs"][0]["tail"],
        json!("error: the end of the step that failed"),
        "the System view carries it"
    );
    assert_eq!(system["nightlyUnknown"], json!([]));

    // A workflow the declaration no longer names is not shown, though its reading is kept.
    handle.nightly_declared("trial", vec!["other.yml".to_string()]);
    assert_eq!(get_json(router, "/api/v1/attention").await["lines"], json!([]));
    assert_eq!(get_json(router, "/api/v1/system").await["redMain"], json!([]));
    handle.nightly_declared("trial", vec!["nightly.yml".to_string()]);
    assert_eq!(
        kinds(&get_json(router, "/api/v1/attention").await),
        ["mainRed"],
        "named again, shown again"
    );
    // The next run that passed ends it.
    let mut passed = read(NightlyState::Passed, START + HOUR);
    passed.run = Some(NightlyRun {
        id: 8,
        url: "https://github.example/actions/runs/8".to_string(),
        commit: "89abcdef".to_string(),
        at: Time(START + HOUR),
    });
    handle.nightly(passed);
    assert_eq!(get_json(router, "/api/v1/attention").await["lines"], json!([]));
    assert_eq!(get_json(router, "/api/v1/system").await["redMain"], json!([]));
}

// What the engine cannot say of a workflow: one that has not run, and one GitHub refused, are lines of `wait`; one that ran
// once, and one GitHub could not be read for by a fault that passes by itself, are only in the System view. A held request
// is answered as the engine reads one. Reference: acceptance 15 and 17 of work 577.
#[tokio::test(start_paused = true)]
async fn a_workflow_that_has_not_run_is_a_line_for_a_held_wait_and_one_that_ran_once_is_the_system_views_alone() {
    let (running, handle) = running_with_the_handle();
    let router = running.router.clone();
    handle.nightly_declared("trial", vec!["nightly.yml".to_string()]);
    let marked = mark(&get_json(&router, "/api/v1/attention").await);
    let asking = router.clone();
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=3600")).await });
    pass(1000).await;
    assert!(!held.is_finished(), "answered with nothing standing");
    let mut not_run = read(NightlyState::NotRun, START + 1000);
    not_run.why = Some("it has no run on main".to_string());
    handle.nightly(not_run);
    pass(1000).await;
    assert!(held.is_finished(), "the reading did not wake the held request");
    let answer = held.await.unwrap();
    assert_eq!(kinds(&answer), ["nightlyUnknown"], "{answer}");
    assert_eq!(answer["lines"][0]["workflow"], json!("nightly.yml"));
    assert_eq!(answer["lines"][0]["reason"]["kind"], json!("notRun"));

    // Ran once: the System view says it, `wait` does not.
    handle.nightly(read(NightlyState::CadenceUnknown, START + 3000));
    assert_eq!(get_json(&router, "/api/v1/attention").await["lines"], json!([]));
    let system = get_json(&router, "/api/v1/system").await;
    assert_eq!(
        system["nightlyUnknown"][0]["reason"]["kind"],
        json!("cadenceUnknown"),
        "{system}"
    );
    // A fault that passes by itself: the System view alone; one GitHub refused is for `wait` as well.
    let mut held_fault = read(NightlyState::Unreadable, START + 4000);
    held_fault.why = Some("HTTP 502".to_string());
    held_fault.held = true;
    handle.nightly(held_fault);
    assert_eq!(get_json(&router, "/api/v1/attention").await["lines"], json!([]));
    let mut refused = read(NightlyState::Unreadable, START + 5000);
    refused.why = Some("HTTP 404".to_string());
    handle.nightly(refused);
    let answer = get_json(&router, "/api/v1/attention").await;
    assert_eq!(kinds(&answer), ["nightlyUnknown"], "{answer}");
    assert_eq!(answer["lines"][0]["reason"]["held"], json!(false));
    // A pass ends them all.
    handle.nightly(read(NightlyState::Passed, START + 6000));
    assert_eq!(get_json(&router, "/api/v1/attention").await["lines"], json!([]));
    assert_eq!(get_json(&router, "/api/v1/system").await["nightlyUnknown"], json!([]));
}

// A nightly workflow the owner turned off on GitHub, and one whose first scheduled run is not due yet, are in neither the
// attention view nor the System view: each has its line in the look of main, where a workflow the engine cannot say of is
// not. Fails where either is listed in either view.
#[tokio::test(start_paused = true)]
async fn a_workflow_turned_off_or_not_yet_due_is_in_neither_the_attention_view_nor_the_system_view() {
    let (running, handle) = running_with_the_handle();
    let router = running.router.clone();
    handle.nightly_declared(
        "trial",
        vec!["nightly.yml".to_string(), "whole-rebuild.yml".to_string()],
    );
    let mut off = read(NightlyState::Off, START + 1000);
    off.workflow = "whole-rebuild.yml".to_string();
    handle.nightly(off);
    let mut due = read(NightlyState::NotDue, START + 2000);
    due.why = Some("its first scheduled run is due at 2026-12-04 16:41 UTC".to_string());
    handle.nightly(due);
    let attention = get_json(&router, "/api/v1/attention").await;
    assert_eq!(attention["lines"], json!([]), "{attention}");
    let system = get_json(&router, "/api/v1/system").await;
    assert_eq!(system["nightlyUnknown"], json!([]), "{system}");
}

// A request held open for `wf-agents wait` is answered as soon as the engine reads that a nightly run failed, as it is
// for any other thing that comes to need the planner, though the run that failed ended some time before the engine read it
// (the nightly runs at night, the engine reads it within the hour): what the planner learns is that main is red, when the
// engine learns it. `wf-agents wait` is a call that returns as soon as something needs whoever plans the work, so that
// the planner knows the day the run failed.
#[tokio::test(start_paused = true)]
async fn a_held_wait_is_answered_as_the_engine_reads_a_nightly_run_that_ended_before_it_was_read() {
    let (running, handle) = running_with_the_handle();
    let router = running.router.clone();
    handle.nightly_declared("trial", vec!["nightly.yml".to_string()]);
    let marked = mark(&get_json(&router, "/api/v1/attention").await);
    let asking = router.clone();
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=3600")).await });
    pass(1000).await;
    assert!(!held.is_finished(), "answered with nothing standing");
    handle.nightly(failed(START + 1000, START - 2 * HOUR));
    // Seconds, with no time passed for anything but the reading itself.
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert!(
        held.is_finished(),
        "the reading of a run that failed two hours ago did not answer the wait held open"
    );
    let answer = held.await.unwrap();
    assert_eq!(kinds(&answer), ["mainRed"], "{answer}");
}
