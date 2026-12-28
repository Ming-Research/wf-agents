//! Cancellation of a rerun while GitHub listings omit its attempt number.

use super::super::tests::{Hub, cancelled, check};
use super::*;
use crate::host::github::fake::Asked;

fn plan<'a>(workflow: &'a str, call: &str) -> Plan<'a> {
    Plan {
        workflow,
        results: "test-results",
        inputs: Inputs::Fixed(Vec::new()),
        call: call.to_string(),
        limit: Duration::from_millis(1),
        runner: HOSTED,
        why: Why::Only,
        placed: None,
        measures: false,
        earlier: None,
        beside: None,
        part: None,
        notes: None,
        beside_first: None,
        early: None,
        rerun: None,
        names_no_test: false,
        found_only: false,
    }
}

fn journal() -> (
    Stop,
    tokio::sync::watch::Sender<bool>,
    tokio::sync::mpsc::UnboundedReceiver<service::Message>,
) {
    let (tell, told) = tokio::sync::watch::channel(false);
    let (to, messages) = tokio::sync::mpsc::unbounded_channel();
    let run = decide::RunId(1);
    let hosting = service::RoundReply::new(WorkNumber(1), run, to).hosting();
    let stop = Stop::told_by(told)
        .hosting(hosting)
        .check_ci(run, 1, &work::Work::default());
    (stop, tell, messages)
}

async fn next_operation(
    messages: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>,
) -> (work::CheckCiOperation, tokio::sync::oneshot::Sender<bool>) {
    let service::Message::HappenedAndKept {
        event: engine::Event::CheckCi { operation, .. },
        kept,
        ..
    } = tokio::time::timeout(Duration::from_secs(1), messages.recv())
        .await
        .expect("the operation is reported promptly")
        .expect("the operation is reported")
    else {
        panic!("expected a workflow operation");
    };
    (operation, kept)
}

#[tokio::test(start_paused = true)]
async fn a_recovered_dispatch_waits_for_listing_instead_of_dispatching_again() {
    let hub = Hub::new().with(|config| config.start = Duration::from_millis(5));
    let github = hub.github();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    github.hide_later_runs();
    github
        .dispatch(
            plan.workflow,
            "main",
            &[("commit".into(), commit.clone()), ("call".into(), plan.call.clone())],
        )
        .await
        .expect("the first dispatch is accepted");
    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(1),
        run,
        round: 1,
        operation: work::CheckCiOperation::Dispatch {
            workflow: plan.workflow.to_string(),
            call: plan.call.clone(),
        },
    });
    let stop = Stop::never().check_ci(run, 1, &kept);
    let failure = hub
        .host
        .execute(&plan, &commit, &stop, &Junit)
        .await
        .err()
        .expect("GitHub still has not listed the dispatch");
    assert_eq!(failure.kind, Some(decide::run::Failure::Other));
    assert!(
        failure.why.contains(&plan.call),
        "the paused work identifies the dispatch: {failure:?}"
    );
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn cleanup_cancels_a_recovered_run_that_is_no_longer_in_the_workflow_listing() {
    let hub = Hub::new();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    hub.github().runs_go_on();
    finished_run(&hub, &plan, &commit).await;
    hub.github().hide_runs();
    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(1),
        run,
        round: 1,
        operation: work::CheckCiOperation::Listed {
            workflow: plan.workflow.to_string(),
            call: plan.call.clone(),
            ids: vec![1000],
        },
    });
    let stop = Stop::never().check_ci(run, 1, &kept);
    crate::host::cancel_tracked(hub.host.as_ref(), &stop)
        .await
        .expect("the run is found by ID");
    assert_eq!(cancelled(&hub), [1000]);
}

#[tokio::test(start_paused = true)]
async fn cleanup_uses_the_saved_run_id_when_the_workflow_listing_fails() {
    let hub = Hub::new();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    let github = hub.github();
    github.runs_go_on();
    let run = finished_run(&hub, &plan, &commit).await;
    github.refuse_runs("HTTP 503: workflow listing unavailable");

    let recovered = recovered_cleanup(&plan, run.run, None);
    crate::host::cancel_tracked(hub.host.as_ref(), &recovered)
        .await
        .expect("the recovered ID identifies the run even when listing fails");
    assert_eq!(cancelled(&hub), [run.run]);
    assert!(github.asked().contains(&Asked::One(run.run)));
}

#[tokio::test(start_paused = true)]
async fn cleanup_waits_for_the_saved_rerun_when_github_still_shows_the_first_attempt() {
    let hub = Hub::new();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    let github = hub.github();
    let rerun = finished_run(&hub, &plan, &commit).await;
    github.reruns_go_on();
    github.rerun_shows_after(2);
    github.rerun_job(rerun.job).await.expect("GitHub accepted the rerun");

    let recovered = recovered_cleanup(&plan, rerun.run, Some(2));
    crate::host::cancel_tracked(hub.host.as_ref(), &recovered)
        .await
        .expect("the saved attempt appears within the cleanup window");

    assert_eq!(
        cancelled(&hub),
        [rerun.run],
        "attempt 1 ended, but attempt 2 still needs cancellation"
    );
    assert_eq!(github.reruns_asked(), [rerun.job]);
}

#[tokio::test(start_paused = true)]
async fn cleanup_reads_the_current_attempt_by_id_when_the_listing_stays_behind() {
    use super::super::api::{Listed, One};

    let hub = Hub::new().with(|config| config.start = Duration::from_millis(5));
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    let github = hub.github();
    let rerun = finished_run(&hub, &plan, &commit).await;
    github.keep_listing_run(rerun.run);
    github.reruns_go_on();
    github.hold_cancels();
    github.rerun_job(rerun.job).await.expect("GitHub accepted the rerun");
    let Listed::Runs { runs, .. } = github.runs(plan.workflow, "main", None).await.expect("the stale list") else {
        panic!("expected a workflow listing");
    };
    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].attempt, runs[0].completed), (Some(1), true));
    let One::Run { run, .. } = github.one_run(rerun.run.into(), None).await.expect("the current run") else {
        panic!("expected a run by ID");
    };
    assert_eq!((run.attempt, run.completed), (Some(2), false));

    let recovered = recovered_cleanup(&plan, rerun.run, Some(2));
    for _ in 0..2 {
        crate::host::cancel_tracked(hub.host.as_ref(), &recovered)
            .await
            .expect("cleanup finds attempt 2 by ID");
        assert_eq!(cancelled(&hub), [rerun.run]);
    }
    assert!(recovered.cancellation_problems().is_empty());
}

#[tokio::test(start_paused = true)]
async fn cleanup_reports_the_saved_attempt_if_only_the_old_attempt_appears() {
    let hub = Hub::new().with(|config| config.start = Duration::from_millis(5));
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    let github = hub.github();
    let rerun = finished_run(&hub, &plan, &commit).await;
    github.reruns_go_on();
    github.rerun_shows_after(100);
    github.rerun_job(rerun.job).await.expect("GitHub accepted the rerun");

    let recovered = recovered_cleanup(&plan, rerun.run, Some(2));
    crate::host::cancel_tracked(hub.host.as_ref(), &recovered)
        .await
        .expect_err("the saved attempt never appeared");
    assert!(cancelled(&hub).is_empty());
    assert_eq!(github.reruns_asked(), [rerun.job]);
    let problems = recovered.cancellation_problems();
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains("run 1000") && problems[0].contains("attempt 2"),
        "{problems:?}"
    );
}

fn recovered_cleanup(plan: &Plan<'_>, id: u64, attempt: Option<u64>) -> Stop {
    use work::CheckCiOperation::{Listed, Rerun};
    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(1),
        run,
        round: 1,
        operation: Listed {
            workflow: plan.workflow.to_string(),
            call: plan.call.clone(),
            ids: vec![id],
        },
    });
    if let Some(attempt) = attempt {
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(2),
            run,
            round: 1,
            operation: Rerun { id, attempt },
        });
    }
    Stop::never().check_ci(run, 2, &kept)
}

#[tokio::test(start_paused = true)]
async fn cleanup_cancels_the_live_run_and_reports_a_missing_saved_id() {
    let hub = Hub::new();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    hub.github().runs_go_on();
    finished_run(&hub, &plan, &commit).await;
    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(1),
        run,
        round: 1,
        operation: work::CheckCiOperation::Listed {
            workflow: plan.workflow.to_string(),
            call: plan.call.clone(),
            ids: vec![999, 1000],
        },
    });
    let stop = Stop::never().check_ci(run, 1, &kept);
    crate::host::cancel_tracked(hub.host.as_ref(), &stop)
        .await
        .expect_err("one ID could not be read");
    assert_eq!(cancelled(&hub), [1000]);
    let problems = stop.cancellation_problems();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("999"), "{problems:?}");
}

#[tokio::test]
async fn stopping_while_the_dispatch_is_being_kept_records_that_it_was_never_sent() {
    use work::CheckCiOperation::{Dispatch, DispatchRefused};
    let hub = Hub::new();
    let (stop, tell, mut messages) = journal();
    let (reply, ()) = tokio::join!(hub.host.dispatch_check("ci.yml", "old-check", &[], &stop), async {
        let (intent, kept) = next_operation(&mut messages).await;
        assert!(matches!(intent, Dispatch { .. }));
        tell.send_replace(true);
        kept.send(true).expect("the dispatch waits for the store");
        let (refused, kept) = next_operation(&mut messages).await;
        assert!(matches!(refused, DispatchRefused { .. }));
        kept.send(true).expect("the dispatch waits for the store");
    });
    assert!(reply.expect("the store took both operations").is_none());
    assert!(!hub.github().calls().contains(&"dispatch"));
    assert!(stop.ran().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_recovered_rerun_waits_for_the_saved_attempt_without_asking_again() {
    let hub = Hub::new();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    let rerun = finished_run(&hub, &plan, &commit).await;
    hub.github().rerun_shows_after(100);
    hub.github()
        .rerun_job(rerun.job)
        .await
        .expect("GitHub accepted the original rerun");
    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(1),
        run,
        round: 1,
        operation: work::CheckCiOperation::Rerun {
            id: rerun.run,
            attempt: 2,
        },
    });
    let stop = Stop::never().check_ci(run, 1, &kept);
    assert_eq!(
        hub.host
            .rerun_asked(&plan, rerun, &commit, &stop)
            .await
            .expect("the request is recovered"),
        Some(2)
    );
    assert_eq!(hub.github().reruns_asked(), [rerun.job]);
}

#[tokio::test(start_paused = true)]
async fn a_recovered_rerun_that_never_appears_pauses_with_its_attempt_number() {
    let hub = Hub::new().with(|config| config.start = Duration::from_millis(5));
    let commit = hub.main_on_github();
    let mut plan = plan("ci.yml", "merge-check");
    let rerun = finished_run(&hub, &plan, &commit).await;
    plan.rerun = Some(rerun);
    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(1),
        run,
        round: 1,
        operation: work::CheckCiOperation::Rerun {
            id: rerun.run,
            attempt: 2,
        },
    });
    let stop = Stop::never().check_ci(run, 1, &kept);
    let failure = hub
        .host
        .execute(&plan, &commit, &stop, &Junit)
        .await
        .err()
        .expect("GitHub still shows the first attempt");
    assert_eq!(failure.kind, Some(decide::run::Failure::Other));
    assert!(
        failure.why.contains("run 1000") && failure.why.contains("attempt 2"),
        "{failure:?}"
    );
    assert!(hub.github().reruns_asked().is_empty());
}

#[tokio::test(start_paused = true)]
async fn stopping_while_the_rerun_is_being_kept_records_that_it_was_never_sent() {
    use work::CheckCiOperation::{Rerun as RerunIntent, RerunRefused};
    let hub = Hub::new();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    let rerun = finished_run(&hub, &plan, &commit).await;
    let (stop, tell, mut messages) = journal();
    let (reply, ()) = tokio::join!(hub.host.rerun_asked(&plan, rerun, &commit, &stop), async {
        let (intent, kept) = next_operation(&mut messages).await;
        assert!(matches!(intent, RerunIntent { id: 1000, attempt: 2 }));
        tell.send_replace(true);
        kept.send(true).expect("the rerun waits for the store");
        let (refused, kept) = next_operation(&mut messages).await;
        assert!(matches!(refused, RerunRefused { id: 1000, attempt: 2 }));
        kept.send(true).expect("the rerun waits for the store");
    });
    assert_eq!(reply.expect("the store took both operations"), None);
    assert!(hub.github().reruns_asked().is_empty());
}

async fn finished_run(hub: &Hub, plan: &Plan<'_>, commit: &str) -> Rerun {
    let github = hub.github();
    let sum = check("check", Outcome::Broken("cancelled".into()));
    let job = sum.id;
    github.of_workflow(plan.workflow, commit, vec![sum], None);
    github
        .dispatch(
            plan.workflow,
            "main",
            &[("commit".into(), commit.into()), ("call".into(), plan.call.clone())],
        )
        .await
        .expect("the initial run is dispatched");
    Rerun { run: 1000, job }
}

#[tokio::test(start_paused = true)]
async fn stop_cleanup_does_not_repeat_cancellation_when_the_rerun_attempt_becomes_visible() {
    let hub = Hub::new();
    let github = hub.github();
    let commit = hub.main_on_github();
    let workflow = "ci.yml";
    let call = "merge-check";
    let mut plan = plan(workflow, call);
    let rerun = finished_run(&hub, &plan, &commit).await;
    plan.rerun = Some(rerun);
    github.reruns_go_on();
    github.hide_rerun_attempt(true);
    let (tell, told) = tokio::sync::watch::channel(false);
    github.stop_on_held_cancel(tell);
    let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
    let run = decide::RunId(1);
    let hosting = service::RoundReply::new(WorkNumber(1), run, to).hosting();
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(1),
        run,
        round: 1,
        operation: work::CheckCiOperation::Listed {
            workflow: workflow.to_string(),
            call: call.to_string(),
            ids: vec![1000],
        },
    });
    let stop = Stop::told_by(told).hosting(hosting).check_ci(run, 1, &kept);

    let (result, ()) = tokio::time::timeout(Duration::from_secs(1), async {
        tokio::join!(hub.host.execute(&plan, &commit, &stop, &Junit), async {
            for at in [2, 3, 4] {
                let service::Message::HappenedAndKept {
                    event: engine::Event::CheckCi { run, round, operation },
                    kept: reply,
                    ..
                } = events.recv().await.expect("the workflow operation is reported")
                else {
                    panic!("expected a workflow operation");
                };
                kept.keep_check_ci(work::CheckCi {
                    at: decide::Seq(at),
                    run,
                    round,
                    operation,
                });
                reply.send(true).expect("the check waits for the store");
            }
        })
    })
    .await
    .expect("the rerun stops after cancellation");
    assert!(result.expect("the rerun wait did not fail").is_none());
    assert_eq!(github.reruns_asked(), [rerun.job]);
    assert_eq!(cancelled(&hub), [1000]);
    assert_eq!(
        github.going_on(&commit),
        [1000],
        "the cancelled run is still listed as active"
    );

    let recovered = Stop::never().check_ci(run, 1, &kept);
    for hide in [false, true] {
        github.hide_rerun_attempt(hide);
        crate::host::cancel_tracked(hub.host.as_ref(), &recovered)
            .await
            .expect("the cancellation already stands");
        assert_eq!(cancelled(&hub), [1000], "cleanup with the attempt hidden: {hide}");
    }
    github.hide_runs();
    crate::host::cancel_tracked(hub.host.as_ref(), &recovered)
        .await
        .expect("cleanup can read a run that fell out of the listing");
    assert!(github.asked().contains(&Asked::One(1000)));
    assert_eq!(cancelled(&hub), [1000]);
}
