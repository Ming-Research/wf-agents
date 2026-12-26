//! The run of a full workflow started before the turn of the works it is of (decision
//! the-next-lots-slowest-checks-start-early): it is asked for once, the check of the same commit waits for it before it
//! asks for its own run of that workflow and takes its verdict from its own run alone, and it is cancelled where it goes
//! on and is of nothing checked. Each test here runs a repository on disk and GitHub in memory.

use super::super::api::Outcome;
use super::again::two_full;
use super::*;
use crate::host::{Asking, EarlyRun};

/// The project runs `slow.yml` ahead, beside `ci.yml`, and a run is listed within a moment or not at all.
pub(super) fn slow_ahead(config: &mut Config) {
    two_full(config);
    let ci = config.ci.as_mut().expect("a declaration");
    ci.full.ahead = vec!["slow.yml".to_string()];
    config.start = Duration::from_millis(100);
}

/// How many runs of the workflow GitHub was asked for.
fn asked_of(hub: &Hub, workflow: &str) -> usize {
    (hub.dispatched().into_iter())
        .filter(|asked| matches!(asked, Asked::Dispatch { workflow: w, .. } if w == workflow))
        .count()
}

/// The verdict of the check on the commit where it is told of these runs started early, the runs GitHub goes on with
/// finished as `finishing` says.
async fn judged_after(hub: &Hub, head: &str, early: Vec<EarlyRun>, finishing: impl Future<Output = ()>) -> Verdict {
    judged_as(hub, head, early, hub.round(), finishing).await
}

/// As [`judged_after`], asked by this round of the check.
async fn judged_as(
    hub: &Hub,
    head: &str,
    early: Vec<EarlyRun>,
    asking: Asking,
    finishing: impl Future<Output = ()>,
) -> Verdict {
    let main = hub.main_on_github();
    let pushed = hub
        .host
        .landing(&branch(&hub.place()), &main, head, &mut Stop::never())
        .await;
    pushed.expect("the branch is pushed");
    judged_pushed(hub, head, &main, early, asking, finishing).await
}

/// As [`judged_as`], of a commit whose branch is pushed already.
async fn judged_pushed(
    hub: &Hub,
    head: &str,
    main: &str,
    early: Vec<EarlyRun>,
    asking: Asking,
    finishing: impl Future<Output = ()>,
) -> Verdict {
    let (place, repository) = (hub.place(), Mutex::new(()));
    let on_branch = branch(&place);
    let mut stop = Stop::never();
    stop.set_follows(early);
    let verdict = hub
        .host
        .verdict_at(&on_branch, head, main, asking, &repository, &mut stop);
    let finishing = async {
        finishing.await;
        loop {
            hub.github().finish_runs();
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = verdict => verdict,
        () = finishing => unreachable!("the finishing never ends"),
    };
    assert_eq!(
        stop.follows("slow.yml"),
        None,
        "no later run of the workflow waits for it again"
    );
    verdict.expect("checked").expect("nothing stopped it")
}

async fn started_early(hub: &Hub, head: &str) -> Vec<EarlyRun> {
    let given = hub.host.check_settings();
    let started = hub.host.start_ahead(WORK, head, None, &given, &Stop::never()).await;
    started.expect("the run is started").runs
}

// The declared workflow is started early once, however often it is asked for. The check of that commit asks for the
// other workflow at once and for this one only after the early run has ended, and passes by its own runs though the
// early run failed. Fails where the early run is asked for twice, the check asks for its own run while the early one
// goes on or waits before the other workflow, or the early run's failure fails the commit.
#[tokio::test]
async fn the_check_waits_for_the_run_started_early_and_takes_nothing_from_what_it_came_to() {
    let hub = Hub::new().with(slow_ahead);
    let head = hub.committed().await;
    hub.green(&head);
    let green = || Some(("test-results", fast::junit_green()));
    let failed = vec![check("test", Outcome::Failed("failure".into()))];
    (hub.github()).of_workflow_in_turn("slow.yml", &head, vec![(failed, None), (vec![passed("test")], green())]);
    hub.github().runs_go_on();
    let early = started_early(&hub, &head).await;
    assert_eq!(started_early(&hub, &head).await, early);
    assert_eq!(asked_of(&hub, "slow.yml"), 1, "asked for once");
    let verdict = judged_after(&hub, &head, early, async {
        until("the other workflow is asked for", || asked_of(&hub, "ci.yml") == 1).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(asked_of(&hub, "slow.yml"), 1, "not while the early run goes on");
        hub.github().finish_workflow("slow.yml");
        until("the check's own run is asked for", || asked_of(&hub, "slow.yml") == 2).await;
    })
    .await;
    assert_eq!(verdict.failed, None);
    assert_eq!(cancelled(&hub), Vec::<u64>::new());
}

// A run started early that GitHub does not list in the time a run takes to be is waited for no longer: the check asks
// for its own run. Fails where the check waits on.
#[tokio::test]
async fn the_check_asks_for_its_own_run_where_the_early_one_is_not_listed() {
    let hub = Hub::new()
        .with(slow_ahead)
        .with(|config| config.start = Duration::from_millis(20));
    let head = hub.committed().await;
    hub.green(&head);
    let missing = vec![EarlyRun {
        workflow: "slow.yml".to_string(),
        call: "no-such-run".to_string(),
    }];
    let verdict = judged_after(&hub, &head, missing, async {}).await;
    assert_eq!(verdict.failed, None);
    assert_eq!(asked_of(&hub, "slow.yml"), 1);
    let notes = verdict.notes.join("\n");
    assert!(
        notes.contains("`slow.yml`") && notes.contains("was not listed"),
        "{notes}"
    );
}

// A run started early that goes on and is of nothing checked is cancelled, and one that ended is left. Fails where the
// run goes on, or an ended run is asked to be cancelled. Where the project names the kind input, the early run is sent
// the kind ahead, which tells it from a run of the check. Fails where the early run is sent no kind, or another one.
#[tokio::test]
async fn a_run_started_early_is_cancelled_while_it_goes_on_and_not_once_it_ended() {
    let hub = Hub::new().with(slow_ahead).with(names_kind);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let early = started_early(&hub, &head).await;
    assert_eq!(early.len(), 1, "{early:?}");
    assert_eq!(kinds_of(&hub, "slow.yml"), [Some("ahead".to_string())]);
    (hub.host.cancel_early(&early, false, &Stop::never()).await).expect("cancelled");
    assert_eq!(cancelled(&hub), [1000]);
    (hub.host.cancel_early(&early, false, &Stop::never()).await).expect("nothing to cancel");
    assert_eq!(cancelled(&hub), [1000]);
}

// A start GitHub refuses, or does not answer, stops no other workflow run ahead and drops none. A run whose request
// got no answer stays named, since GitHub may have taken it, and one GitHub refused does not; why is said either way.
// Fails where one failure fails the whole start, or a run that may be going on goes unnamed.
#[tokio::test]
async fn a_workflow_that_fails_to_start_early_drops_no_run_that_did_or_may_have() {
    for (why, named) in [
        ("HTTP 422: no such input", false),
        ("HTTP 502: Server Error", true),
        ("connection reset by peer", true),
    ] {
        let hub = Hub::new().with(slow_ahead).with(|config| {
            let ci = config.ci.as_mut().expect("a declaration");
            ci.full.ahead = vec!["slow.yml".to_string(), "ci.yml".to_string()];
        });
        let head = hub.committed().await;
        hub.github().refuse_dispatch_of("slow.yml", why);
        let given = hub.host.check_settings();
        let started = hub.host.start_ahead(WORK, &head, None, &given, &Stop::never()).await;
        let started = started.expect("no failure of the whole start");
        let names: Vec<&str> = started.runs.iter().map(|run| run.workflow.as_str()).collect();
        let expected: &[&str] = if named { &["slow.yml", "ci.yml"] } else { &["ci.yml"] };
        assert_eq!(names, expected, "{why}");
        let [said] = &started.failed[..] else {
            panic!("{why}: one start failed: {:?}", started.failed);
        };
        assert!(said.contains("slow.yml") && said.contains(why), "{said}");
        assert_eq!(asked_of(&hub, "ci.yml"), 1, "{why}");
    }
}

// A run that cannot be cancelled keeps none of the others from being asked to. Fails where the first refusal ends the
// cancelling.
#[tokio::test]
async fn every_early_run_is_cancelled_though_one_cancellation_is_refused() {
    let hub = Hub::new().with(slow_ahead).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.ahead = vec!["slow.yml".to_string(), "ci.yml".to_string()];
    });
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let early = started_early(&hub, &head).await;
    hub.github().refuse_cancellation("Resource not accessible");
    let refused = hub.host.cancel_early(&early, false, &Stop::never()).await;
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(cancelled(&hub).len(), 2);
}

// A start told to stop asks for no further workflow and names those it asked for, so that they can be cancelled.
// Fails where a run asked for goes unnamed.
#[tokio::test]
async fn a_start_told_to_stop_names_the_runs_it_asked_for() {
    let hub = Hub::new().with(slow_ahead).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.ahead = vec!["slow.yml".to_string(), "ci.yml".to_string()];
    });
    let head = hub.committed().await;
    let (told, stopped) = tokio::sync::watch::channel(false);
    hub.github().on_dispatch(move || {
        told.send_replace(true);
    });
    let given = hub.host.check_settings();
    let stop = Stop::told_by(stopped);
    let started = hub.host.start_ahead(WORK, &head, None, &given, &stop).await;
    let started = started.expect("no failure");
    assert_eq!(started.runs.len(), 1);
    assert_eq!(hub.dispatched().len(), 1);
}

// A look for an earlier run that fails starts nothing of that workflow, stops no other and is said. Fails where the
// whole start fails or nothing is said.
#[tokio::test]
async fn a_look_that_fails_before_an_early_start_is_said_and_drops_no_other_run() {
    let hub = Hub::new().with(slow_ahead).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.ahead = vec!["ci.yml".to_string(), "slow.yml".to_string()];
    });
    let head = hub.committed().await;
    (hub.github()).refuse_runs_after_dispatch("slow.yml", "HTTP 502: Server Error");
    let given = hub.host.check_settings();
    let started = hub.host.start_ahead(WORK, &head, None, &given, &Stop::never()).await;
    let started = started.expect("no failure of the whole start");
    let names: Vec<&str> = started.runs.iter().map(|run| run.workflow.as_str()).collect();
    assert_eq!(names, ["ci.yml"]);
    let said = started.failed.join(" ");
    assert!(said.contains("slow.yml") && said.contains("HTTP 502"), "{said}");
    assert_eq!(asked_of(&hub, "slow.yml"), 0);
}

// A look at the early run that fails while the check waits for it ends the wait: the check says why, asks for its own
// run and passes by it. Fails where the check fails or is held, waits on, or says nothing.
#[tokio::test]
async fn a_look_that_fails_while_the_check_waits_ends_the_wait_and_is_said() {
    let hub = Hub::new().with(slow_ahead);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let early = started_early(&hub, &head).await;
    (hub.github()).refuse_runs_after_dispatch("slow.yml", "HTTP 502: Server Error");
    let verdict = judged_after(&hub, &head, early, async {
        until("the check's own run is asked for", || asked_of(&hub, "slow.yml") == 2).await;
    })
    .await;
    assert_eq!(verdict.failed, None);
    let notes = verdict.notes.join("\n");
    assert!(notes.contains("`slow.yml`") && notes.contains("HTTP 502"), "{notes}");
}

// An early run that passed passes nothing: the commit fails where the check's own run of the workflow fails. Fails
// where the early run's pass is taken for the check's.
#[tokio::test]
async fn an_early_run_that_passed_does_not_pass_a_commit_the_check_s_own_run_fails() {
    let hub = Hub::new().with(slow_ahead);
    let head = hub.committed().await;
    hub.green(&head);
    let green = || Some(("test-results", fast::junit_green()));
    let failed = || (vec![check("test", Outcome::Failed("failure".into()))], None);
    (hub.github()).of_workflow_in_turn(
        "slow.yml",
        &head,
        vec![(vec![passed("test")], green()), failed(), failed()],
    );
    let early = started_early(&hub, &head).await;
    let verdict = judged_after(&hub, &head, early, async {}).await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
}

// An early run that was cancelled holds nothing up: the check asks for its own run and passes by it. Fails where the
// check waits on or takes the cancellation for a failure.
#[tokio::test]
async fn a_cancelled_early_run_leaves_the_check_to_its_own_run() {
    let hub = Hub::new().with(slow_ahead);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let early = started_early(&hub, &head).await;
    (hub.host.cancel_early(&early, false, &Stop::never()).await).expect("cancelled");
    let verdict = judged_after(&hub, &head, early, async {}).await;
    assert_eq!(verdict.failed, None);
    assert_eq!(asked_of(&hub, "slow.yml"), 2);
}

// A check tried again, whose own run stands, waits for no early run, though one it is told of was never listed. Fails
// where it waits again, as its notes would say.
#[tokio::test]
async fn a_check_tried_again_with_its_own_run_standing_waits_for_no_early_run() {
    let hub = Hub::new()
        .with(slow_ahead)
        .with(|config| config.start = Duration::from_millis(20));
    let head = hub.committed().await;
    hub.green(&head);
    let missing = vec![EarlyRun {
        workflow: "slow.yml".to_string(),
        call: "no-such-run".to_string(),
    }];
    let asking = hub.round();
    judged_as(&hub, &head, Vec::new(), asking, async {}).await;
    let main = hub.main_on_github();
    let again = judged_pushed(&hub, &head, &main, missing, asking, async {}).await;
    assert_eq!(asked_of(&hub, "slow.yml"), 1);
    let notes = again.notes.join("\n");
    assert!(!notes.contains("was not listed"), "{notes}");
}

// An early run cancelled and then asked for again on the same commit, as the act carried out again after it was stopped
// does, leaves two runs by the same value. The check waits for the one that goes on. Fails where it takes the cancelled
// one, which ended, for the early run and asks for its own while the new one goes on.
#[tokio::test]
async fn the_check_waits_for_the_early_run_asked_for_again_after_an_earlier_one_was_cancelled() {
    let hub = Hub::new().with(slow_ahead);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let early = started_early(&hub, &head).await;
    (hub.host.cancel_early(&early, false, &Stop::never()).await).expect("cancelled");
    assert_eq!(started_early(&hub, &head).await, early);
    assert_eq!(asked_of(&hub, "slow.yml"), 2, "asked for again");
    let verdict = judged_after(&hub, &head, early, async {
        until("the other workflow is asked for", || asked_of(&hub, "ci.yml") == 1).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(asked_of(&hub, "slow.yml"), 2, "not while the early run goes on");
        hub.github().finish_workflow("slow.yml");
        until("the check's own run is asked for", || asked_of(&hub, "slow.yml") == 3).await;
    })
    .await;
    assert_eq!(verdict.failed, None);
}

// The same two runs by one value, the second not listed yet as a stopped start cancels what it just asked for: it is
// waited for and cancelled. Fails where the cancelled run listed already is taken for the one just asked for, which
// leaves the new one going.
#[tokio::test]
async fn a_run_just_asked_for_is_cancelled_though_a_cancelled_one_of_the_same_value_is_listed() {
    let hub = Hub::new()
        .with(slow_ahead)
        .with(|config| config.start = Duration::from_secs(30));
    let head = hub.committed().await;
    hub.github().runs_go_on();
    let early = started_early(&hub, &head).await;
    (hub.host.cancel_early(&early, false, &Stop::never()).await).expect("cancelled");
    hub.github().hide_later_runs();
    assert_eq!(started_early(&hub, &head).await, early);
    let stop = Stop::never();
    let (cancelling, ()) = tokio::join!(hub.host.cancel_early(&early, true, &stop), async {
        tokio::time::sleep(Duration::from_millis(30)).await;
        hub.github().lists_runs();
    });
    cancelling.expect("cancelled");
    assert_eq!(cancelled(&hub), [1000, 1001]);
}

// A check the project runs first fails while the check waits for an early run that goes on: the commit fails without the
// wait's end, and the workflow the wait held back is not asked for. Fails where the red waits for the early run, or the
// check asks for the run of a commit that failed already.
#[tokio::test]
async fn a_first_check_that_fails_ends_the_wait_for_an_early_run() {
    let hub = Hub::new().with(slow_ahead).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.first_checks = vec!["lint".to_string()];
    });
    let head = hub.committed().await;
    hub.green(&head);
    let lint = |outcome| (vec![check("lint", outcome)], None);
    let red = || lint(Outcome::Failed("failure".into()));
    hub.github().of_workflow_in_turn("fast.yml", &head, vec![red(), red()]);
    let main = hub.main_on_github();
    (hub.github()).of_workflow_in_turn("fast.yml", &main, vec![lint(Outcome::Passed)]);
    hub.github().runs_go_on();
    let early = started_early(&hub, &head).await;
    let (place, repository) = (hub.place(), Mutex::new(()));
    let on_branch = branch(&place);
    let mut stop = Stop::never();
    (hub.host.landing(&on_branch, &main, &head, &mut stop).await).expect("the branch is pushed");
    stop.set_follows(early);
    let finishing = async {
        let began = tokio::time::Instant::now();
        loop {
            assert!(
                began.elapsed() < Duration::from_secs(30),
                "the check still waits for the early run"
            );
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.host.verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop) =>
            verdict.expect("checked").expect("judged"),
        () = finishing => unreachable!("the finishing never ends"),
    };
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(asked_of(&hub, "slow.yml"), 1, "only the early run");
}
