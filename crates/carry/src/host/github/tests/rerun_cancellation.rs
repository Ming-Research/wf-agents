//! Recovery of unlisted dispatches and cancellation of reruns while GitHub listings omit their attempt numbers.

use super::super::tests::{Hub, cancelled, check};
use super::*;
use crate::host::github::fake::Asked;
use crate::host::github::fake::CLOCK_START;

fn recovery_hub(now: u64) -> Hub {
    Hub::new().with(|config| {
        config.start = Duration::from_millis(100);
        config.machines = Arc::new(super::super::machines::Machines::new(Arc::new(
            service::TokioClock::new(work::Time(now)),
        )));
    })
}

fn kept_dispatch(plan: &Plan<'_>) -> work::Work {
    kept_dispatch_on(plan, None)
}

fn kept_dispatch_on(plan: &Plan<'_>, runner: Option<&str>) -> work::Work {
    let mut kept = work::Work::default();
    let at = decide::Seq(1);
    kept.moments.push(work::Moment {
        from: at,
        at: work::Time(CLOCK_START),
        launch: None,
        applied: None,
    });
    kept.keep_check_ci(work::CheckCi {
        at,
        run: decide::RunId(1),
        round: 1,
        operation: work::CheckCiOperation::Dispatch {
            workflow: plan.workflow.to_string(),
            call: plan.call.clone(),
            commit: None,
            discovery_ms: None,
            runner: runner.map(str::to_string),
            evidence: None,
            prefix_completion: None,
        },
    });
    kept
}

async fn dispatch(hub: &Hub, plan: &Plan<'_>, commit: &str, call: &str) {
    hub.github()
        .dispatch(
            plan.workflow,
            "main",
            &[("commit".into(), commit.into()), ("call".into(), call.into())],
        )
        .await
        .expect("GitHub accepts the dispatch");
}

fn plan<'a>(workflow: &'a str, call: &str) -> Plan<'a> {
    Plan {
        workflow,
        results: "test-results",
        inputs: Inputs::Fixed(Vec::new()),
        call: call.to_string(),
        limit: Duration::from_millis(1),
        runner: Some(HOSTED),
        why: Why::Only,
        placed: None,
        measures: false,
        earlier: None,
        beside: None,
        part: None,
        notes: None,
        lookup: None,
        beside_first: None,
        early: None,
        rerun: None,
        names_no_test: false,
        found_only: false,
        first_attempt_only: false,
    }
}

#[tokio::test(start_paused = true)]
async fn an_already_red_first_check_does_not_wait_for_a_missing_full_dispatch() {
    a_verdict_does_not_wait_for_a_missing_full_dispatch(true).await;
}

#[tokio::test(start_paused = true)]
async fn a_certain_verdict_stops_an_in_flight_dated_lookup() {
    a_verdict_does_not_wait_for_a_missing_full_dispatch(false).await;
}

#[tokio::test(start_paused = true)]
async fn a_red_first_check_cancels_a_confirmed_run_without_knowing_its_runner() {
    a_red_first_check_follows_the_confirmed_run_to_its_end(false).await;
}

#[tokio::test(start_paused = true)]
async fn a_run_that_completes_before_cancellation_still_supplies_its_result() {
    a_red_first_check_follows_the_confirmed_run_to_its_end(true).await;
}

#[tokio::test(start_paused = true)]
async fn stopping_after_cancelling_a_run_found_by_date_keeps_one_cancellation() {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        config.ci.as_mut().expect("a declaration").full.workflows = vec!["ci.yml".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let full = &given.ci.as_ref().expect("a declaration").full;
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let plan = plan("ci.yml", &hub.host.call(request, "ci.yml"));
    github.runs_go_on();
    github.hold_cancels();
    github.hide_later_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;

    let mut kept = kept_dispatch_on(&plan, full.runners.first().map(String::as_str));
    let (stop, tell, mut messages) = journal(2, &kept);
    let (red, seen) = tokio::sync::watch::channel(Vec::new());
    let lookup_failed = Lookup::default();
    let waiting = hub.host.execute_full(
        full,
        request,
        &commit,
        Some(BesideFirst {
            red: &seen,
            lookup_failed: &lookup_failed,
        }),
        None,
        Vec::new(),
        &stop,
    );
    tokio::pin!(waiting);
    let persisted = async {
        for at in 2..=4 {
            let (operation, reply) = next_operation(&mut messages).await;
            match at {
                2 => {
                    assert_eq!(
                        operation,
                        work::CheckCiOperation::Listed {
                            workflow: plan.workflow.into(),
                            call: plan.call.clone(),
                            ids: vec![1000],
                            confirmed: Some(work::CheckCiRun {
                                repository: github.repository().to_ascii_lowercase(),
                                id: 1000
                            }),
                        }
                    );
                    red.send(vec!["static".into()]).expect("the first check reports red");
                }
                3 => assert!(matches!(operation, work::CheckCiOperation::Cancel { id: 1000, .. })),
                _ => {
                    assert!(matches!(
                        operation,
                        work::CheckCiOperation::CancelReply {
                            id: 1000,
                            error: None,
                            ..
                        }
                    ));
                    tell.send(true).expect("the check is still listening");
                }
            }
            kept.keep_check_ci(work::CheckCi {
                at: decide::Seq(at),
                run: decide::RunId(1),
                round: 2,
                operation,
            });
            reply.send(true).expect("the check waits for the store");
        }
    };
    tokio::select! {
        result = &mut waiting => panic!("the check ended before keeping the recovered run and cancellation: {:?}", result.err()),
        () = persisted => {}
    }
    assert!(waiting.await.expect("the stop does not fail the check").is_none());
    assert_eq!(github.going_on(&commit), [1000]);
    assert_eq!(github.windows_read(), [CLOCK_START - 60_000]);
    assert!(!*lookup_failed.failed.borrow());

    let restored = Stop::never().check_ci(decide::RunId(1), 2, &kept);
    crate::host::cancel_tracked(hub.host.as_ref(), &restored)
        .await
        .expect("cleanup recognises the accepted cancellation");
    assert_eq!(cancelled(&hub), [1000]);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_completed_run_found_by_date_supplies_its_result_without_runner_attribution() {
    a_check_found_by_date_supplies_its_result(false, false).await;
}

#[tokio::test(start_paused = true)]
async fn a_completed_fast_run_found_by_date_supplies_its_result_without_runner_attribution() {
    a_check_found_by_date_supplies_its_result(true, false).await;
}

#[tokio::test(start_paused = true)]
async fn an_active_full_run_found_by_date_is_followed_without_runner_attribution() {
    a_check_found_by_date_supplies_its_result(false, true).await;
}

#[tokio::test(start_paused = true)]
async fn an_active_fast_run_found_by_date_is_followed_without_runner_attribution() {
    a_check_found_by_date_supplies_its_result(true, true).await;
}

#[tokio::test(start_paused = true)]
async fn a_recovered_run_with_no_jobs_is_held_at_the_queue_limit_if_its_runner_is_unknown() {
    a_recovered_run_with_an_unknown_runner_keeps_its_limits(false).await;
}

#[tokio::test(start_paused = true)]
async fn a_recovered_run_with_started_jobs_counts_requeued_time_if_its_runner_is_unknown() {
    a_recovered_run_with_an_unknown_runner_keeps_its_limits(true).await;
}

async fn a_recovered_run_with_an_unknown_runner_keeps_its_limits(started: bool) {
    let hub = recovery_hub(CLOCK_START + 100);
    let github = hub.github();
    let commit = hub.main_on_github();
    let mut plan = plan("ci.yml", "merge-check");
    plan.runner = None;
    plan.limit = Duration::from_millis(30);
    github.hide_later_runs();
    if started {
        github.of_workflow(
            plan.workflow,
            &commit,
            vec![check("first", Outcome::Passed), check("next", Outcome::Queued)],
            None,
        );
        github.requeue_runs();
    } else {
        github.queue_runs();
    }
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch(&plan));
    let began = tokio::time::Instant::now();
    let result = tokio::time::timeout(
        Duration::from_millis(200),
        hub.host.execute(&plan, &commit, &stop, &Junit),
    )
    .await
    .expect("the check respects its own limits even without runner attribution");
    if started {
        let ran = result
            .expect("the run started before its next job queued")
            .expect("the run is read");
        assert_eq!(ran.cut, Cut::OverLimit);
    } else {
        let failure = result.err().expect("the run with no started job is held");
        assert_eq!(failure.kind, Some(Failure::Held));
        assert_eq!(
            failure.hindrance.expect("the cause is kept").obstacle,
            Obstacle::NoRunner
        );
        assert!(failure.why.starts_with("RUN-RUNNER-UNKNOWN "), "{failure:?}");
        assert!(
            failure
                .why
                .contains("the run's original runner could not be identified"),
            "{failure:?}"
        );
    }
    let expected = if started { 130 } else { 100 };
    assert_eq!(github.cancels_at(), [(1000, began + Duration::from_millis(expected))]);
    assert_eq!(stop.listed_run_ids(plan.workflow, &plan.call), [1000]);
    assert_eq!(github.runners_asked(), 0);
}

async fn a_check_found_by_date_supplies_its_result(fast: bool, active: bool) {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.runners = vec!["nuc".into(), "other".into()];
        ci.fast.runners.clone_from(&ci.full.runners);
        ci.full.workflows = vec!["ci.yml".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let ci = given.ci.as_ref().expect("a declaration");
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let named = Named::default();
    let (workflow, call, artifact) = if fast {
        let workflow = &ci.fast.workflow;
        let call = hub.host.fast_call(request, workflow, &Selection::new(&named));
        (workflow.as_str(), call, &ci.fast.results)
    } else {
        ("ci.yml", hub.host.call(request, "ci.yml"), &ci.full.results)
    };
    let plan = plan(workflow, &call);
    github.hide_later_runs();
    github.of_workflow(
        plan.workflow,
        &commit,
        vec![check("test", Outcome::Passed)],
        Some((
            artifact,
            vec![(
                "test.xml".into(),
                br#"<testsuite name="carry"><testcase name="finished"/></testsuite>"#.to_vec(),
            )],
        )),
    );
    if active {
        github.runs_go_on();
    }
    dispatch(&hub, &plan, &commit, &plan.call).await;
    github.title_run(1000, format!("CI {} between nuc and other", plan.call));
    let (stop, _tell, mut messages) = journal(2, &kept_dispatch(&plan));

    let first = if fast {
        Some(
            hub.host
                .fast_runs(&ci.fast, request, &named, &stop)
                .await
                .expect("the regular listing can be read")
                .expect("the check continues"),
        )
    } else {
        None
    };
    let waiting = async {
        if let Some(first) = first {
            Ok(hub
                .host
                .execute_fast_on(&ci.fast, request, &named, None, None, None, first, &stop)
                .await?
                .expect("the fast check continues")
                .remove(0))
        } else {
            Ok(hub
                .host
                .execute_full(&ci.full, request, &commit, None, None, Vec::new(), &stop)
                .await?
                .expect("the full check continues")
                .remove(0)
                .expect("the check adopts the recovered run")
                .first)
        }
    };
    tokio::pin!(waiting);
    tokio::select! {
        result = &mut waiting => panic!("the check ended before recording the run: {:?}", result.err()),
        () = keep_listing(&mut messages, &plan, 1000) => {}
    }
    if active {
        assert!(
            tokio::time::timeout(Duration::from_millis(20), &mut waiting)
                .await
                .is_err(),
            "the check keeps waiting while the confirmed run is active"
        );
        assert_eq!(github.going_on(&commit), [1000]);
        github.finish_runs();
    }
    let ran: Result<Ran, Failed> = waiting.await;
    let ran = ran.expect("the unique run can be read by its ID");
    assert_eq!(github.windows_read(), [CLOCK_START - 60_000]);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
    assert_eq!(ran.run.id, 1000);
    assert!(picked_of(&ran).is_none());
    assert_eq!(stop.listed_run_ids(plan.workflow, &plan.call), [1000]);
    let results = ran.results.as_ref().expect("the recovered run supplies its artifact");
    assert_eq!(results.cases[0].test.name, "finished");
    assert_eq!(results.cases[0].outcome, results::Outcome::Passed);
}

async fn a_red_first_check_follows_the_confirmed_run_to_its_end(completed: bool) {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        let full = &mut config.ci.as_mut().expect("a declaration").full;
        full.runners = vec!["nuc".into(), "other".into()];
        full.workflows = vec!["ci.yml".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let full = &given.ci.as_ref().expect("a declaration").full;
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let plan = plan("ci.yml", &hub.host.call(request, "ci.yml"));
    github.runs_go_on();
    github.hold_cancels();
    if completed {
        github.of_workflow(
            plan.workflow,
            &commit,
            vec![check("test", Outcome::Passed)],
            Some((
                &full.results,
                vec![(
                    "test.xml".into(),
                    br#"<testsuite name="carry"><testcase name="finished"/></testsuite>"#.to_vec(),
                )],
            )),
        );
    }
    dispatch(&hub, &plan, &commit, &plan.call).await;
    github.title_run(1000, format!("CI {} between nuc and other", plan.call));
    let (stop, _tell, mut messages) = journal(2, &kept_dispatch(&plan));
    let (_red, seen) = tokio::sync::watch::channel(vec!["static".into()]);
    let lookup_failed = Lookup::default();
    let waiting = hub.host.execute_full(
        full,
        request,
        &commit,
        Some(BesideFirst {
            red: &seen,
            lookup_failed: &lookup_failed,
        }),
        None,
        Vec::new(),
        &stop,
    );
    tokio::pin!(waiting);
    let persisted = async {
        keep_listing(&mut messages, &plan, 1000).await;
        let (operation, kept) = next_operation(&mut messages).await;
        assert!(matches!(operation, work::CheckCiOperation::Cancel { id: 1000, .. }));
        kept.send(true)
            .expect("the check keeps the cancellation before sending it");
        let (operation, kept) = next_operation(&mut messages).await;
        assert!(matches!(
            operation,
            work::CheckCiOperation::CancelReply {
                id: 1000,
                error: None,
                ..
            }
        ));
        kept.send(true).expect("the check keeps GitHub's answer");
    };
    tokio::select! {
        result = &mut waiting => panic!("the check ended before recording the cancellation: {:?}", result.err()),
        () = persisted => {}
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut waiting)
            .await
            .is_err(),
        "accepting the cancellation request does not end the run"
    );
    if completed {
        github.finish_runs();
    } else {
        github.cancel_runs();
    }
    let settled = waiting
        .await
        .expect("a known ID is enough to cancel")
        .expect("the check continues to its verdict");
    let settled = settled[0].as_ref().expect("the check reads how the run ended");
    assert_eq!(settled.first.run.id, 1000);
    assert!(picked_of(&settled.first).is_none());
    assert!(settled.first.run.completed);
    assert_eq!(settled.first.run.cancelled(), !completed);
    assert_eq!(settled.whole, completed);
    if completed {
        let results = settled
            .first
            .results
            .as_ref()
            .expect("the artifact is read from the completed run");
        assert_eq!(results.cases.len(), 1);
        assert_eq!(results.cases[0].test.name, "finished");
        assert_eq!(results.cases[0].outcome, results::Outcome::Passed);
    }
    assert_eq!(cancelled(&hub), [1000]);
    assert!(github.windows_read().is_empty());
    assert!(!*lookup_failed.failed.borrow());
}

async fn a_verdict_does_not_wait_for_a_missing_full_dispatch(first_red: bool) {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        config.ci.as_mut().expect("a declaration").full.workflows = vec!["ci.yml".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let full = &given.ci.as_ref().expect("a declaration").full;
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let plan = plan("ci.yml", &hub.host.call(request, "ci.yml"));
    github.hide_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let (stop, _tell, mut messages) = journal(2, &kept_dispatch(&plan));
    let (_red, seen) = tokio::sync::watch::channel(if first_red { vec!["static".into()] } else { Vec::new() });
    let lookup_failed = Lookup::default();
    let early = Early::default();
    let waiting = hub.host.execute_full(
        full,
        request,
        &commit,
        Some(BesideFirst {
            red: &seen,
            lookup_failed: &lookup_failed,
        }),
        Some(&early),
        Vec::new(),
        &stop,
    );
    tokio::pin!(waiting);
    let _release = if first_red {
        None
    } else {
        let (began, release) = github.hold_next_run_window();
        tokio::select! {
            seen = began => seen.expect("the dated lookup starts"),
            result = &mut waiting => panic!("the check ended before the dated lookup: {:?}", result.err()),
        }
        early.send_modify(|reds| {
            reds.called_off.insert(0);
        });
        Some(release)
    };
    let result = tokio::time::timeout(Duration::from_secs(1), &mut waiting)
        .await
        .expect("the verdict does not wait for recovery")
        .expect("a missing run does not replace the verdict")
        .expect("the round continues with the verdict");
    assert_eq!(result.len(), 1);
    assert!(result[0].is_none());
    assert_unlisted(&stop, &plan);
    assert!(messages.try_recv().is_err());
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
    assert!(!*lookup_failed.failed.borrow());
    let expected_reads = usize::from(!first_red);
    assert_eq!(github.windows_read().len(), expected_reads);
}

fn journal(
    round: usize,
    kept: &work::Work,
) -> (
    Stop,
    tokio::sync::watch::Sender<bool>,
    tokio::sync::mpsc::UnboundedReceiver<service::Message>,
) {
    let (tell, told) = tokio::sync::watch::channel(false);
    let (to, messages) = tokio::sync::mpsc::unbounded_channel();
    let run = decide::RunId(1);
    let hosting = service::RoundReply::new(WorkNumber(1), run, to).hosting();
    let stop = Stop::told_by(told).hosting(hosting).check_ci(run, round, kept);
    (stop, tell, messages)
}

fn assert_unlisted(stop: &Stop, plan: &Plan<'_>) {
    assert!(stop.awaits_listing(&EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone()
    }));
    assert!(stop.listed_run_ids(plan.workflow, &plan.call).is_empty());
}

async fn keep_listing(messages: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>, plan: &Plan<'_>, id: u64) {
    let (operation, kept) = next_operation(messages).await;
    assert_eq!(
        operation,
        work::CheckCiOperation::Listed {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
            ids: vec![id],
            confirmed: Some(work::CheckCiRun {
                repository: "o/r".into(),
                id
            }),
        }
    );
    kept.send(true)
        .expect("the check waits for the store to keep the listing");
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
    let hub = recovery_hub(CLOCK_START + 100);
    let github = hub.github();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    github.hide_runs();
    github
        .dispatch(
            plan.workflow,
            "main",
            &[("commit".into(), commit.clone()), ("call".into(), plan.call.clone())],
        )
        .await
        .expect("the first dispatch is accepted");
    let (stop, _tell, mut messages) = journal(2, &kept_dispatch(&plan));
    let failure = tokio::select! {
        (operation, _) = next_operation(&mut messages) => panic!("the unresolved dispatch wrote {operation:?}"),
        result = hub.host.execute(&plan, &commit, &stop, &Junit) => result.err().expect("GitHub still has not listed the dispatch"),
    };
    assert_eq!(failure.kind, Some(decide::run::Failure::Other));
    assert!(
        failure.why.contains(&plan.call),
        "the paused work identifies the dispatch: {failure:?}"
    );
    assert_unlisted(&stop, &plan);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_dispatch_record_distinguishes_effective_inputs() {
    use work::CheckCiOperation::{Dispatch, DispatchReceipt};

    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    hub.github().return_dispatch_details();
    let call = "4a70decf000041288000000000000001";
    let mut intents = Vec::new();
    for test_stop in ["30", "60"] {
        let (stop, _tell, mut messages) = journal(1, &work::Work::default());
        let inputs = [
            ("commit".into(), commit.clone()),
            ("call".into(), call.into()),
            ("test_stop".into(), test_stop.into()),
        ];
        let (reply, intent) = tokio::join!(
            hub.host
                .dispatch_check("ci.yml", call, &commit, HOSTED, &inputs, None, &stop),
            async {
                let (intent, kept) = next_operation(&mut messages).await;
                assert!(matches!(&intent, Dispatch { .. }));
                kept.send(true).unwrap();
                let (receipt, kept) = next_operation(&mut messages).await;
                assert!(matches!(receipt, DispatchReceipt { .. }));
                kept.send(true).unwrap();
                intent
            }
        );
        reply.unwrap().unwrap().unwrap();
        intents.push(intent);
    }
    assert_ne!(
        intents[0], intents[1],
        "the dispatch records lost the different test stops"
    );
}

#[tokio::test(start_paused = true)]
async fn a_formal_retry_uses_only_the_dispatch_with_matching_inputs() {
    use work::CheckCiOperation::Dispatch;

    let hub = recovery_hub(CLOCK_START);
    let main = hub.main_on_github();
    hub.green(&main);
    hub.github().return_dispatch_details();
    let mut kept = work::Work::default();
    let run = decide::RunId(1);
    let given = hub.host.given_cell().get();
    for (round, seconds, dispatches) in [(1, 30.0, 1), (2, 30.0, 1), (3, 60.0, 2), (4, 60.0, 2)] {
        let (stop, _tell, mut messages) = journal(round, &kept);
        let mut stop = stop.test_time(Some(seconds * 1000.0));
        stop.set_check_source(&main);
        let request = Request {
            work: WorkNumber(1),
            commit: &main,
            asking: Asking::Round(run, round),
            again: 0,
            runs: Runs::Own,
            given: &given,
            lot_input: None,
            reads: None,
        };
        let judgment = hub.host.judge_part(request, &main, &Part::Whole, &stop);
        tokio::pin!(judgment);
        loop {
            tokio::select! {
                result = &mut judgment => {
                    let judged = result.unwrap().unwrap();
                    assert!(judged.verdict.failed.is_none());
                    assert_eq!(judged.runs[0].run, 999 + dispatches as u64);
                    break;
                }
                message = messages.recv() => {
                    use service::Message::{Happened, HappenedAndKept, Machine};
                    use engine::Event::{CheckCi, Timed};
                    match message.expect("the check still owns its journal") {
                        HappenedAndKept { event: CheckCi { run, round, operation }, kept: reply, .. } => {
                            let operation = serde_json::from_slice(&serde_json::to_vec(&operation).unwrap()).unwrap();
                            let at = kept.tick();
                            kept.keep_check_ci(work::CheckCi { at, run, round, operation });
                            reply.send(true).unwrap();
                        }
                        Happened { event: Timed { .. }, .. } | Machine { .. } => {}
                        _ => panic!("unexpected carrier message during formal retry"),
                    }
                }
            }
        }
        assert_eq!(
            hub.github().calls().iter().filter(|&&call| call == "dispatch").count(),
            dispatches
        );
    }
    let calls: BTreeSet<_> = kept
        .check_ci_of(run)
        .filter_map(|entry| match &entry.operation {
            Dispatch { call, .. } => Some(call),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 2, "the changed input must get a distinct GitHub call");

    let following = decide::RunId(2);
    let mut stop = Stop::never()
        .indexed_check_ci(following, 1, "check".into(), Arc::new(kept))
        .test_time(Some(30_000.0));
    stop.set_check_source(&main);
    stop.recover_predecessor(run);
    let request = Request {
        work: WorkNumber(1),
        commit: &main,
        asking: Asking::Round(following, 1),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let judgment = hub
        .host
        .judge_part(request, &main, &Part::Whole, &stop)
        .await
        .unwrap()
        .unwrap();
    assert!(judgment.verdict.failed.is_none());
    assert_eq!(
        judgment.runs[0].run, 1000,
        "the following check returned to the original test stop"
    );
    assert_eq!(
        hub.github().calls().iter().filter(|&&call| call == "dispatch").count(),
        2
    );
}

#[tokio::test(start_paused = true)]
async fn handoff_preserves_a_first_check_when_the_call_and_tests_fields_are_swapped() {
    check_handoff_with_swapped_fields(false);
    check_handoff_with_swapped_fields(true);
}

fn check_handoff_with_swapped_fields(legacy: bool) {
    use work::CheckCiOperation::{Dispatch, DispatchReceipt};

    let hub = recovery_hub(CLOCK_START);
    let main = hub.main_on_github();
    let run = decide::RunId(1);
    let following = decide::RunId(2);
    let mut kept = work::Work::default();
    let mut stop = Stop::never().check_ci(run, 1, &kept);
    stop.set_check_source(&main);
    let request = EarlyRun {
        workflow: "fast.yml".into(),
        call: "original-formal-check".into(),
    };
    let inputs = |call_field: &str, tests_field: &str, call: &str, runner: &str| {
        vec![
            (call_field.into(), call.into()),
            (tests_field.into(), String::new()),
            ("commit".into(), main.clone()),
            ("runner".into(), runner.into()),
        ]
    };
    let mut digests = BTreeSet::new();
    let mut legacy_digests = BTreeSet::new();
    for (call_field, tests_field, id) in [("call", "tests", 1000), ("tests", "call", 1001)] {
        let mut sent = inputs(call_field, tests_field, &request.call, HOSTED);
        let call = hub
            .host
            .prepare_check_call(&request, (Source::First, 0), call_field, &mut sent, &stop)
            .unwrap()
            .unwrap();
        let asking = EarlyRun {
            call: call.clone(),
            ..request.clone()
        };
        let input_digest = DispatchInputs::new(&sent).digest().unwrap();
        digests.insert(input_digest.clone());
        let mut prepared = stop.dispatch_request(&asking).expect("the formal dispatch identity");
        if legacy {
            let old = inputs(call_field, tests_field, "", HOSTED);
            let digest = DispatchInputs::new(&old).digest().unwrap();
            legacy_digests.insert(digest.clone());
            prepared.inputs_without_call = Some(digest);
        }
        for operation in [
            Dispatch {
                workflow: request.workflow.clone(),
                call: call.clone(),
                commit: Some(main.clone()),
                discovery_ms: Some(100),
                runner: Some(HOSTED.into()),
                prefix_completion: None,
                evidence: Some(work::CheckCiDispatch {
                    repository: "o/r".into(),
                    reference: "main".into(),
                    input_digest,
                    request: Some(prepared),
                }),
            },
            DispatchReceipt {
                workflow: request.workflow.clone(),
                call,
                run: work::CheckCiRun {
                    repository: "o/r".into(),
                    id,
                },
            },
        ] {
            let at = kept.tick();
            kept.keep_check_ci(work::CheckCi {
                at,
                run,
                round: 1,
                operation,
            });
        }
    }
    assert_eq!(digests.len(), 2);
    if legacy {
        assert_eq!(legacy_digests.len(), 1, "the old summaries collide");
    }
    let mut stop = Stop::never().indexed_check_ci(following, 1, "check".into(), Arc::new(kept.clone()));
    stop.set_check_source(&main);
    stop.recover_predecessor(run);
    for (call_field, tests_field, id) in [("call", "tests", 1000), ("tests", "call", 1001)] {
        let call = hub
            .host
            .saved_check_call(
                &request,
                (Source::First, 0),
                &[HOSTED.into()],
                (&main, call_field),
                &stop,
                |call, runner| Ok(inputs(call_field, tests_field, call, runner)),
            )
            .expect("the matching dispatch survived handoff");
        let asking = EarlyRun {
            call,
            ..request.clone()
        };
        assert_eq!(stop.dispatch_run(&asking).unwrap().id, id);
    }
    let first = kept.check_ci_of(run).next().unwrap().operation.clone();
    let Dispatch {
        workflow,
        commit,
        discovery_ms,
        runner,
        prefix_completion,
        evidence: Some(mut evidence),
        ..
    } = first
    else {
        panic!("the first request was dispatched")
    };
    let call = "pending-older-call";
    evidence.input_digest = DispatchInputs::new(&inputs("call", "tests", call, HOSTED))
        .digest()
        .unwrap();
    let pending_run = decide::RunId(3);
    let at = kept.tick();
    kept.keep_check_ci(work::CheckCi {
        run: pending_run,
        at,
        round: 1,
        operation: Dispatch {
            workflow,
            call: call.into(),
            commit,
            discovery_ms,
            runner,
            prefix_completion,
            evidence: Some(evidence),
        },
    });
    // Give the predecessor a newer confirmation in the very same request bucket.
    let original: Vec<_> = kept
        .check_ci_of(run)
        .take(2)
        .map(|entry| entry.operation.clone())
        .collect();
    for operation in original {
        let at = kept.tick();
        kept.keep_check_ci(work::CheckCi {
            run: pending_run,
            at,
            round: 1,
            operation,
        });
    }
    let mut stop = Stop::never().indexed_check_ci(following, 1, "check".into(), Arc::new(kept));
    stop.set_check_source(&main);
    stop.recover_predecessor(pending_run);
    let chosen = hub.host.saved_check_call(
        &request,
        (Source::First, 0),
        &[HOSTED.into()],
        (&main, "call"),
        &stop,
        |call, runner| Ok(inputs("call", "tests", call, runner)),
    );
    assert_eq!(chosen.as_deref(), Some(call));
    assert!(stop.awaits_listing(&EarlyRun {
        call: call.into(),
        ..request
    }));
}

#[tokio::test(start_paused = true)]
async fn a_formal_check_pauses_for_an_ambiguous_dispatch_without_another_post() {
    use work::CheckCiOperation::Dispatch;
    let hub = recovery_hub(CLOCK_START).with(|config| {
        let full = &mut config.ci.as_mut().unwrap().full;
        full.workflows = vec!["ci.yml".into()];
        full.first_checks.clear();
    });
    let commit = hub.main_on_github();
    let github = hub.github();
    hub.green(&commit);
    let [old, current] = [decide::RunId(1), decide::RunId(2)];
    let call = "original-check";
    let inputs = [
        ("commit".into(), commit.clone()),
        ("call".into(), call.into()),
        ("runner".into(), HOSTED.into()),
    ];
    for _ in 0..2 {
        github.dispatch("ci.yml", "main", &inputs).await.unwrap();
    }
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        run: old,
        at: decide::Seq(1),
        round: 1,
        operation: Dispatch {
            workflow: "ci.yml".into(),
            call: call.into(),
            commit: Some(commit.clone()),
            discovery_ms: Some(100),
            runner: Some(HOSTED.into()),
            prefix_completion: None,
            evidence: Some(work::CheckCiDispatch {
                repository: "o/r".into(),
                reference: "main".into(),
                input_digest: DispatchInputs::new(&inputs).digest().unwrap(),
                request: Some(work::CheckCiRequest {
                    source: commit.clone(),
                    call: call.into(),
                    role: Source::Full,
                    again: 0,
                    inputs_without_call: None,
                }),
            }),
        },
    });
    let mut stop = Stop::never().indexed_check_ci(current, 1, "check".into(), Arc::new(kept));
    stop.set_check_source(&commit);
    stop.recover_predecessor(old);
    let given = hub.host.given_cell().get();
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(current, 1),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let failure = hub
        .host
        .judge_part(request, &commit, &Part::Whole, &stop)
        .await
        .err()
        .expect("ambiguous discovery cannot produce a formal verdict");
    assert!(failure.why.contains("2 eligible runs"), "{failure:?}");
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
}

#[tokio::test(start_paused = true)]
async fn legacy_dispatch_lookup_pages_only_the_requested_runner_and_stops_without_dispatching() {
    use crate::held::LegacyLookupPage;
    use work::CheckCiOperation::Dispatch;

    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let commit = hub.main_on_github();
    let [old, current] = [decide::RunId(1), decide::RunId(2)];
    let requesting = EarlyRun {
        workflow: "ci.yml".into(),
        call: "formal".into(),
    };
    let inputs = |call: &str, runner: &str, setting: &str| {
        [
            ("commit".into(), commit.clone()),
            ("call".into(), call.into()),
            ("runner".into(), runner.into()),
            ("setting".into(), setting.into()),
        ]
    };
    let mut kept = work::Work::default();
    let mut page_boundary = None;
    for index in 0..=32 {
        for runner in [HOSTED, "other-runner"] {
            let call = format!("{runner}-{index}");
            let setting = if index == 0 { "wanted" } else { "different" };
            let wire = DispatchInputs::new(&inputs(&call, runner, setting)).digest().unwrap();
            let at = kept.tick();
            if index == 1 && runner == HOSTED {
                page_boundary = Some(at);
            }
            kept.keep_check_ci(work::CheckCi {
                at,
                run: old,
                round: 1,
                operation: Dispatch {
                    workflow: requesting.workflow.clone(),
                    call,
                    commit: Some(commit.clone()),
                    discovery_ms: Some(100),
                    runner: Some(runner.into()),
                    prefix_completion: None,
                    evidence: Some(work::CheckCiDispatch {
                        repository: "o/r".into(),
                        reference: "main".into(),
                        input_digest: wire,
                        request: Some(work::CheckCiRequest {
                            source: commit.clone(),
                            call: "old".into(),
                            role: Source::Full,
                            again: 0,
                            inputs_without_call: None,
                        }),
                    }),
                },
            });
        }
    }
    let kept = Arc::new(kept);
    for interrupted in [true, false] {
        let (tell, told) = tokio::sync::watch::channel(false);
        let mut stop = Stop::told_by(told).indexed_check_ci(current, 1, "check".into(), kept.clone());
        stop.set_check_source(&commit);
        stop.recover_predecessor(old);
        let visited = std::cell::RefCell::new(Vec::new());
        let saved = hub.host.saved_check_call(
            &requesting,
            (Source::Full, 0),
            &[HOSTED.into()],
            (&commit, "call"),
            &stop,
            |call, runner| {
                if call != requesting.call {
                    let mut visited = visited.borrow_mut();
                    visited.push(call.to_owned());
                    if interrupted && visited.len() == 32 {
                        tell.send_replace(true);
                    }
                }
                Ok(inputs(call, runner, "wanted").to_vec())
            },
        );
        let requests: Vec<_> = stop
            .legacy_lookup_pages()
            .into_iter()
            .filter(|page| page.owner == old && !page.confirmed)
            .collect();
        let first = LegacyLookupPage {
            owner: old,
            confirmed: false,
            before: None,
            limit: 32,
        };
        if interrupted {
            assert_eq!(requests, [first], "stop before requesting another page");
        } else {
            let boundary = page_boundary.expect("the fixture records the last entry on the first page");
            assert_eq!(
                requests,
                [
                    first,
                    LegacyLookupPage {
                        before: Some(boundary),
                        ..first
                    }
                ],
                "formal lookup requests bounded pages with the previous page's last position"
            );
        }
        let visited = visited.into_inner();
        let count = if interrupted { 32 } else { 33 };
        assert_eq!(
            visited,
            (33 - count..=32)
                .rev()
                .map(|index| format!("{HOSTED}-{index}"))
                .collect::<Vec<_>>()
        );
        if interrupted {
            assert!(saved.is_none());
            assert_eq!(stop.restored_dispatch_count(), 0);
            let plan = plan("ci.yml", "formal");
            assert!(hub.host.execute(&plan, &commit, &stop, &Junit).await.unwrap().is_none());
        } else {
            let call = saved.expect("the second page contains the matching intent");
            assert_eq!(call, format!("{HOSTED}-0"));
            let plan = plan("ci.yml", &call);
            assert_eq!(stop.restored_dispatch_count(), 1);
            let failure = hub
                .host
                .execute(&plan, &commit, &stop, &Junit)
                .await
                .err()
                .expect("without a receipt or listing the workflow remains unresolved");
            assert!(failure.why.contains(&call), "{failure:?}");
        }
        assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 0);
    }
}

#[tokio::test(start_paused = true)]
async fn an_adopted_run_needs_a_claim_and_a_known_attempt_before_cancellation() {
    use super::super::api::One;
    use work::CheckCiOperation::{Claim, Dispatch, DispatchReceipt, Handoff};

    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let main = hub.main_on_github();
    let plan = plan("ci.yml", "original-check");
    github.runs_go_on();
    dispatch(&hub, &plan, &main, &plan.call).await;
    let new = decide::RunId(2);
    let old = decide::RunId(1);
    let mut kept = work::Work::default();
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(1),
        run: old,
        round: 1,
        operation: Dispatch {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
            commit: Some(main.clone()),
            discovery_ms: Some(100),
            runner: Some(HOSTED.into()),
            prefix_completion: None,
            evidence: Some(work::CheckCiDispatch {
                repository: "o/r".into(),
                reference: "main".into(),
                input_digest: "wire".into(),
                request: Some(work::CheckCiRequest {
                    source: main.clone(),
                    call: plan.call.clone(),
                    role: Source::Full,
                    again: 0,
                    inputs_without_call: Some("sha256:workflow-inputs:v2:test".into()),
                }),
            }),
        },
    });
    let receipt_at = kept.tick();
    kept.keep_check_ci(work::CheckCi {
        at: receipt_at,
        run: decide::RunId(1),
        round: 1,
        operation: DispatchReceipt {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
            run: work::CheckCiRun {
                repository: "o/r".into(),
                id: 1000,
            },
        },
    });
    let stop = Stop::never().check_ci(new, 1, &kept);
    let operations: Vec<_> = kept
        .check_ci_of(decide::RunId(1))
        .map(|entry| work::CheckCiPlace {
            run: entry.run,
            at: entry.at,
        })
        .collect();
    stop.restore_adopted(&operations, &kept);
    let One::Run { mut run, .. } = github.one_run(1000.into(), None).await.unwrap() else {
        panic!("the run exists")
    };
    hub.host
        .cancel_run(&run, plan.workflow, &plan.call, &stop)
        .await
        .unwrap();
    assert!(cancelled(&hub).is_empty());
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    for operation in [
        Handoff {
            basis: work::CheckCiPlace {
                run: old,
                at: decide::Seq(1),
            },
            predecessor: old,
        },
        Claim {
            workflow: asking.workflow.clone(),
            call: asking.call.clone(),
        },
    ] {
        let at = kept.tick();
        kept.keep_check_ci(work::CheckCi {
            at,
            run: new,
            round: 1,
            operation,
        });
    }
    let stop = Stop::never().indexed_check_ci(new, 2, "check".into(), Arc::new(kept));
    stop.restore_check_cleanup();
    assert!(stop.adopted_dispatch(&asking));
    assert!(stop.claimed_dispatch(&asking));
    assert_eq!(stop.dispatch_run(&asking).unwrap().id, 1000);
    for attempt in [None, Some(2)] {
        run.attempt = attempt;
        hub.host
            .cancel_run(&run, plan.workflow, &plan.call, &stop)
            .await
            .unwrap();
    }
    assert!(cancelled(&hub).is_empty());
    run.attempt = Some(1);
    for _ in 0..2 {
        hub.host
            .cancel_run(&run, plan.workflow, &plan.call, &stop)
            .await
            .unwrap();
    }
    assert_eq!(cancelled(&hub), [1000]);
}

#[tokio::test(start_paused = true)]
async fn restarted_cleanup_cancels_the_claimed_run_after_a_refused_rerun_once() {
    use work::CheckCiOperation::{Cancel, CancelReply, Claim, Dispatch, DispatchReceipt, Handoff, Rerun, RerunRefused};

    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let commit = hub.main_on_github();
    let workflow = "ci.yml";
    let predecessor = decide::RunId(1);
    let owner = decide::RunId(2);
    let target = 1032;
    let mut kept = work::Work::default();
    let record = |kept: &mut work::Work, run, round, operation| {
        let at = kept.tick();
        kept.keep_check_ci(work::CheckCi {
            at,
            run,
            round,
            operation,
        });
    };
    github.runs_go_on();
    github.hold_cancels();
    for id in 1000..=target {
        let call = format!("call-{id}");
        dispatch(&hub, &plan(workflow, &call), &commit, &call).await;
        record(
            &mut kept,
            predecessor,
            1,
            Dispatch {
                workflow: workflow.into(),
                call: call.clone(),
                commit: Some(commit.clone()),
                discovery_ms: Some(100),
                runner: Some(HOSTED.into()),
                prefix_completion: None,
                evidence: Some(work::CheckCiDispatch {
                    repository: github.repository().into(),
                    reference: "main".into(),
                    input_digest: call.clone(),
                    request: Some(work::CheckCiRequest {
                        source: commit.clone(),
                        call: call.clone(),
                        role: Source::Full,
                        again: 0,
                        inputs_without_call: Some(format!("sha256:workflow-inputs:v2:{id}")),
                    }),
                }),
            },
        );
        record(
            &mut kept,
            predecessor,
            1,
            DispatchReceipt {
                workflow: workflow.into(),
                call: call.clone(),
                run: work::CheckCiRun {
                    repository: github.repository().into(),
                    id,
                },
            },
        );
        if id < target {
            record(
                &mut kept,
                predecessor,
                1,
                Cancel {
                    workflow: workflow.into(),
                    call,
                    repository: github.repository().into(),
                    id,
                    attempt: 1,
                },
            );
        }
    }
    record(
        &mut kept,
        owner,
        1,
        Handoff {
            predecessor,
            basis: work::CheckCiPlace {
                run: predecessor,
                at: decide::Seq(1),
            },
        },
    );
    for id in 1000..=target {
        record(
            &mut kept,
            owner,
            1,
            Claim {
                workflow: workflow.into(),
                call: format!("call-{id}"),
            },
        );
    }
    record(&mut kept, owner, 1, Rerun { id: target, attempt: 2 });
    record(&mut kept, owner, 1, RerunRefused { id: target, attempt: 2 });

    for round in [2, 3] {
        let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
        let hosting = service::RoundReply::new(WorkNumber(1), owner, to).hosting();
        let stop =
            Stop::never()
                .hosting(hosting)
                .indexed_check_ci(owner, round, "check".into(), Arc::new(kept.clone()));
        let cleanup = crate::host::cancel_tracked(hub.host.as_ref(), &stop);
        tokio::pin!(cleanup);
        let mut written = Vec::new();
        loop {
            tokio::select! {
                result = &mut cleanup => {
                    result.expect("the current owner finishes cleanup");
                    break;
                }
                message = events.recv() => {
                    let Some(service::Message::HappenedAndKept {
                        event: engine::Event::CheckCi { run, round: event_round, operation },
                        kept: reply, ..
                    }) = message else {
                        panic!("expected a saved workflow operation");
                    };
                    assert_eq!((run, event_round), (owner, round));
                    written.push(operation.clone());
                    record(&mut kept, run, event_round, operation);
                    reply.send(true).expect("cleanup waits for the journal");
                }
            }
        }
        if round == 2 {
            assert_eq!(
                written,
                [
                    Cancel {
                        workflow: workflow.into(),
                        call: format!("call-{target}"),
                        repository: github.repository().into(),
                        id: target,
                        attempt: 1,
                    },
                    CancelReply {
                        repository: github.repository().into(),
                        id: target,
                        attempt: 1,
                        error: None,
                    },
                ]
            );
        } else {
            assert!(written.is_empty(), "restart repeats a cancellation write: {written:?}");
        }
        assert_eq!(cancelled(&hub), [target]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_dispatch_receipt_survives_a_stop_before_the_first_lookup() {
    use work::CheckCiOperation::{Dispatch, DispatchReceipt};

    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let github = hub.github();
    github.queue_runs();
    github.return_dispatch_details();
    let mut kept = work::Work::default();
    let run = decide::RunId(1);
    let (stop, tell, mut messages) = journal(1, &kept);
    let inputs = [("commit".into(), commit.clone()), ("call".into(), plan.call.clone())];
    let (reply, ()) = tokio::join!(
        hub.host
            .dispatch_check(plan.workflow, &plan.call, &commit, HOSTED, &inputs, None, &stop),
        async {
            for at in 1..=2 {
                let (operation, reply) = next_operation(&mut messages).await;
                if at == 1 {
                    assert!(matches!(operation, Dispatch { .. }));
                } else {
                    assert!(matches!(&operation, DispatchReceipt { run, .. } if run.id == 1000));
                    tell.send_replace(true);
                }
                kept.keep_check_ci(work::CheckCi {
                    at: decide::Seq(at),
                    run,
                    round: 1,
                    operation,
                });
                reply.send(true).expect("the dispatch waits for the record");
            }
        }
    );
    reply.unwrap().unwrap().unwrap();
    github.title_run(1000, "ci".into());
    let competing_commit = github.moves_main();
    dispatch(&hub, &plan, &competing_commit, &plan.call).await;
    github.hides_runs_on(&commit);
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    github.hold_cancels();
    for round in 2..=3 {
        let (restored, tell, mut messages) = journal(round, &kept);
        assert_eq!(restored.dispatch_runner(&asking).as_deref(), Some(HOSTED));
        assert!(!restored.awaits_listing(&asking));
        let (look, release) = github.hold_next_jobs();
        let waiting = hub.host.execute(&plan, &commit, &restored, &Junit);
        tokio::pin!(waiting);
        tokio::select! {
            looked = look => looked.expect("the check reads jobs of the queued run"),
            result = &mut waiting => panic!("the check ended before waiting: {:?}", result.err()),
        }
        assert!(github.asked().contains(&Asked::One(1000)));
        assert!(!github.asked().contains(&Asked::One(1001)));
        assert_eq!(github.going_on(&commit), [1000]);
        release.send(()).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(2), &mut waiting)
                .await
                .is_err()
        );
        tell.send_replace(true);
        assert!(waiting.await.unwrap().is_none());
        let cleanup = crate::host::cancel_tracked(hub.host.as_ref(), &restored);
        if round == 2 {
            let (result, ()) = tokio::join!(cleanup, async {
                for at in 3..=4 {
                    let (operation, saved) = next_operation(&mut messages).await;
                    assert!(matches!(
                        (&operation, at),
                        (work::CheckCiOperation::Cancel { id: 1000, .. }, 3)
                            | (
                                work::CheckCiOperation::CancelReply {
                                    id: 1000,
                                    error: None,
                                    ..
                                },
                                4
                            )
                    ));
                    kept.keep_check_ci(work::CheckCi {
                        at: decide::Seq(at),
                        run,
                        round,
                        operation,
                    });
                    saved.send(true).unwrap();
                }
            });
            result.unwrap();
        } else {
            cleanup.await.unwrap();
        }
    }
    assert_eq!(cancelled(&hub), [1000]);
    assert_eq!(github.going_on(&competing_commit), [1001]);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
}

#[tokio::test(start_paused = true)]
async fn cleanup_follows_a_receipt_that_arrives_after_its_first_lookup_begins() {
    cleanup_follows_a_receipt_saved_during(CleanupPause::Listing).await;
}

#[tokio::test(start_paused = true)]
async fn cleanup_follows_a_receipt_saved_during_a_failed_listing() {
    cleanup_follows_a_receipt_saved_during(CleanupPause::FailedListing).await;
}

#[tokio::test(start_paused = true)]
async fn cleanup_preserves_the_rate_limit_for_a_receipt_saved_during_listing() {
    cleanup_follows_a_receipt_saved_during(CleanupPause::RateLimited).await;
}

#[tokio::test(start_paused = true)]
async fn cleanup_follows_a_receipt_saved_during_an_earlier_cancellation() {
    cleanup_follows_a_receipt_saved_during(CleanupPause::OldCancellation).await;
}

enum CleanupPause {
    Listing,
    FailedListing,
    RateLimited,
    OldCancellation,
}

async fn cleanup_follows_a_receipt_saved_during(pause: CleanupPause) {
    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let commit = hub.main_on_github();
    let competing_commit = github.moves_main();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    github.queue_runs();
    github.return_dispatch_details();
    dispatch(&hub, &plan, &competing_commit, &plan.call).await;
    let mut kept = work::Work::default();
    let previous = matches!(pause, CleanupPause::OldCancellation);
    if previous {
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(1),
            run: decide::RunId(1),
            round: 1,
            operation: work::CheckCiOperation::Listed {
                workflow: plan.workflow.into(),
                call: plan.call.clone(),
                ids: vec![1000],
                confirmed: None,
            },
        });
    }
    let (stop, tell, mut messages) = journal(1, &kept);
    let inputs = [("commit".into(), commit.clone()), ("call".into(), plan.call.clone())];
    let (sent, accept) = github.hold_dispatch_on(&commit);
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    let dispatching = hub
        .host
        .dispatch_check(plan.workflow, &plan.call, &commit, HOSTED, &inputs, None, &stop);
    tokio::pin!(dispatching);
    let posted = async {
        let (operation, saved) = next_operation(&mut messages).await;
        assert!(matches!(operation, work::CheckCiOperation::Dispatch { .. }));
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(2),
            run: decide::RunId(1),
            round: 1,
            operation,
        });
        saved.send(true).unwrap();
        sent.await.expect("the dispatch request is in flight");
    };
    tokio::select! {
        () = posted => {}
        result = &mut dispatching => panic!("the dispatch ended before sending the POST: {result:?}"),
    }
    tell.send_replace(true);
    let one_look = stop.cleanup();
    let one_look_runs = std::slice::from_ref(&asking);
    if !previous {
        assert_unlisted(&stop, &plan);
        let failure = tokio::select! {
            result = hub.host.cancel_early(one_look_runs, false, &one_look) => result.unwrap_err(),
            (operation, _) = next_operation(&mut messages) => panic!("cleanup treated a candidate as owned: {operation:?}"),
        };
        assert!(failure.why.contains("receipt"), "{failure:?}");
        assert!(cancelled(&hub).is_empty());
    }
    let cleaning = async {
        if previous {
            hub.host.cancel_early(one_look_runs, false, &one_look).await
        } else {
            crate::host::cancel_tracked(hub.host.as_ref(), &stop).await
        }
    };
    tokio::pin!(cleaning);
    let release_listing;
    let release_cancellation;
    if previous {
        release_listing = None;
        release_cancellation = Some(tokio::select! {
            result = &mut cleaning => panic!("cleanup ended before cancelling the older run: {result:?}"),
            saved = async {
                let (operation, saved) = next_operation(&mut messages).await;
                assert!(matches!(operation, work::CheckCiOperation::Cancel { id: 1000, .. }), "{operation:?}");
                saved.send(true).unwrap();
                let (operation, saved) = next_operation(&mut messages).await;
                assert!(matches!(operation, work::CheckCiOperation::CancelReply { id: 1000, .. }), "{operation:?}");
                saved
            } => saved,
        });
    } else {
        let (look, listed) = github.hold_next_run_list();
        tokio::select! {
            started = look => started.expect("the cleanup began reading the listing"),
            result = &mut cleaning => panic!("cleanup ended before reading the workflow: {result:?}"),
        }
        release_listing = Some(listed);
        release_cancellation = None;
    }
    accept.send(()).expect("allow GitHub to take the original dispatch");
    let (reply, ()) = tokio::join!(&mut dispatching, async {
        let (operation, saved) = next_operation(&mut messages).await;
        assert!(matches!(&operation, work::CheckCiOperation::DispatchReceipt { run, .. } if run.id == 1001));
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(3),
            run: decide::RunId(1),
            round: 1,
            operation,
        });
        saved.send(true).unwrap();
    });
    reply.unwrap().unwrap().unwrap();
    assert_eq!(stop.dispatch_run(&asking).unwrap().id, 1001);
    github.hides_runs_on(&commit);
    github.title_run(1001, "ci".into());
    if matches!(pause, CleanupPause::FailedListing) {
        github.refuse_runs_once(plan.workflow, "HTTP 503: workflow listing unavailable");
    }
    let rate_limited = matches!(pause, CleanupPause::RateLimited);
    if rate_limited {
        github.reply_to_next_run_read(Err(Failed::held(
            "HTTP 429: rate limited",
            Obstacle::Limit,
            Some(decide::Retry::In(37)),
        )));
    }
    if let Some(listed) = release_listing {
        listed.send(()).expect("release the first listing");
    }
    if let Some(saved) = release_cancellation {
        saved.send(true).expect("the earlier cancellation response is saved");
    }

    if rate_limited {
        let failure = tokio::select! {
            result = &mut cleaning => result.expect_err("the exact-ID lookup is rate-limited"),
            (operation, _) = next_operation(&mut messages) =>
                panic!("cleanup must return the rate limit before sending another request: {operation:?}"),
        };
        assert!(failure.why.contains("GitHub run 1001"), "{failure:?}");
        let hold = failure.hindrance.expect("cleanup preserves the rate limit");
        assert_eq!(hold.obstacle, Obstacle::Limit);
        assert_eq!(hold.retry, Some(decide::Retry::In(37)));
        assert_eq!(github.asked().iter().filter(|ask| **ask == Asked::One(1001)).count(), 1);
        assert!(github.windows_read().is_empty());
        assert!(cancelled(&hub).is_empty());
        let restored = Stop::never().check_ci(decide::RunId(1), 2, &kept);
        assert_eq!(restored.dispatch_run(&asking).unwrap().id, 1001);
        return;
    }

    let (result, ()) = tokio::join!(&mut cleaning, async {
        let (operation, saved) = next_operation(&mut messages).await;
        assert!(
            matches!(operation, work::CheckCiOperation::Cancel { id: 1001, .. }),
            "{operation:?}"
        );
        saved.send(true).unwrap();
        let (operation, saved) = next_operation(&mut messages).await;
        assert!(
            matches!(operation, work::CheckCiOperation::CancelReply { id: 1001, .. }),
            "{operation:?}"
        );
        saved.send(true).unwrap();
    });
    result.unwrap();
    if previous {
        assert_eq!(cancelled(&hub), [1000, 1001]);
        assert!(github.going_on(&competing_commit).is_empty());
    } else {
        assert_eq!(cancelled(&hub), [1001]);
        assert_eq!(github.going_on(&competing_commit), [1000]);
    }
    let restored = Stop::never().check_ci(decide::RunId(1), 2, &kept);
    assert_eq!(restored.dispatch_run(&asking).unwrap().id, 1001);
}

#[tokio::test(start_paused = true)]
async fn a_receipt_for_a_different_repository_cannot_be_used_for_cleanup_or_waiting() {
    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let github = hub.github();
    github.runs_go_on();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let mut kept = kept_dispatch(&plan);
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(2),
        run: decide::RunId(1),
        round: 1,
        operation: work::CheckCiOperation::DispatchReceipt {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
            run: work::CheckCiRun {
                repository: "another/repository".into(),
                id: 1000,
            },
        },
    });
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept);
    let read = hub
        .host
        .runs_of(&plan, Duration::ZERO, Seeking::Earlier, &stop)
        .await
        .unwrap_err();
    assert!(read.why.contains("another/repository"), "{read:?}");
    let cleanup = crate::host::cancel_tracked(hub.host.as_ref(), &stop).await.unwrap_err();
    assert!(cleanup.why.contains("another/repository"), "{cleanup:?}");
    assert!(cancelled(&hub).is_empty());
}

#[tokio::test]
async fn a_wrong_repository_in_the_http_run_reply_keeps_the_original_binding() {
    use super::super::{Credential, gh::Gh};
    use std::os::unix::fs::PermissionsExt;

    let fixture = recovery_hub(CLOCK_START);
    let commit = fixture.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("gh");
    let reply = dir.path().join("run.json");
    let cancels = dir.path().join("cancels");
    std::fs::write(
        &script,
        format!(
            r#"#!/bin/sh
case "$*" in
*"--method POST"*"actions/runs/1000/cancel"*)
  printf '1000\n' >> '{}'
  printf 'HTTP/2 202 Accepted\r\n\r\n'
  ;;
*"actions/runs/1000"*)
  while IFS= read -r line; do printf '%s\n' "$line"; done < '{}'
  ;;
*)
  printf 'HTTP/2 200 OK\r\n\r\n%s' '{{"total_count":0,"workflow_runs":[]}}'
  ;;
esac
"#,
            cancels.display(),
            reply.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let host = GitHub::new(
        Gh::new(
            &script.display().to_string(),
            "o/r",
            Credential::Given("test-token".into()),
            dir.path(),
        ),
        fixture.host.project.clone(),
        fixture.host.config.clone(),
    );
    let write_run = |repository: &str, status: &str| {
        let body = serde_json::json!({
            "id": 1000, "display_title": "ci", "created_at": "2026-12-01T00:00:00Z",
            "status": status, "run_attempt":1, "html_url":"https://github.com/o/r/actions/runs/1000",
            "repository": {"full_name": repository},
        });
        std::fs::write(&reply, format!("HTTP/2 200 OK\r\n\r\n{body}\n")).unwrap();
    };
    write_run("another/repository", "completed");
    let mut kept = kept_dispatch(&plan);
    let confirmed = work::CheckCiRun {
        repository: "o/r".into(),
        id: 1000,
    };
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(2),
        run: decide::RunId(1),
        round: 1,
        operation: work::CheckCiOperation::DispatchReceipt {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
            run: confirmed.clone(),
        },
    });
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept);
    let failure = host
        .execute(&plan, &commit, &stop, &Junit)
        .await
        .err()
        .expect("repository mismatch rejects the wait");
    assert!(failure.why.contains("names a different repository"), "{failure:?}");
    write_run("another/repository", "queued");
    let failure = crate::host::cancel_tracked(&host, &stop).await.unwrap_err();
    assert!(failure.why.contains("names a different repository"), "{failure:?}");
    assert!(!cancels.exists());
    assert_eq!(stop.dispatch_run(&asking), Some(confirmed.clone()));

    // Acceptance 5 requires both readers to retain the exact-ID failure classification. Retry-After is in seconds.
    std::fs::write(
        &reply,
        "HTTP/2 429 Too Many Requests\r\nRetry-After: 37\r\n\r\n{\"message\":\"rate limited\"}\n",
    )
    .unwrap();
    let waiting = host.execute(&plan, &commit, &stop, &Junit).await.err().unwrap();
    let cleanup = crate::host::cancel_tracked(&host, &stop).await.unwrap_err();
    assert!(!cancels.exists());
    assert_eq!(stop.dispatch_run(&asking), Some(confirmed));
    for (reader, failure) in [("waiting", waiting), ("cleanup", cleanup)] {
        let hold = failure
            .hindrance
            .as_ref()
            .unwrap_or_else(|| panic!("{reader} lost GitHub's rate limit: {failure:?}"));
        assert_eq!(hold.obstacle, Obstacle::Limit, "{reader}");
        assert_eq!(hold.retry, Some(decide::Retry::In(37)), "{reader}");
    }

    write_run("o/r", "queued");
    crate::host::cancel_tracked(&host, &stop).await.unwrap();
    assert_eq!(std::fs::read_to_string(cancels).unwrap(), "1000\n");
}

#[tokio::test]
async fn a_known_read_404_ends_the_round_while_other_workflows_are_running() {
    use decide::run::Failure;

    for first_checks in [false, true] {
        let hub = recovery_hub(CLOCK_START).with(|config| {
            let ci = config.ci.as_mut().unwrap();
            ci.full.workflows.push("slow.yml".into());
            if first_checks {
                ci.full.first_checks.push("lint".into());
            }
        });
        let commit = hub.main_on_github();
        hub.green(&commit);
        let github = hub.github();
        github.return_dispatch_details();
        github.runs_go_on();
        let (mut log_started, mut release_log) = (None, None);
        if first_checks {
            github.of_workflow(
                "slow.yml",
                &commit,
                vec![check("lint", Outcome::Failed("red".into()))],
                None,
            );
            let (started, release) = github.hold_next_log();
            log_started = Some(started);
            release_log = Some(release);
        }
        let given = hub.host.given_cell().get();
        let run = decide::RunId(1);
        let request = Request {
            work: WorkNumber(1),
            commit: &commit,
            asking: Asking::Round(run, 1),
            again: 0,
            runs: Runs::Own,
            given: &given,
            lot_input: None,
            reads: None,
        };
        let stop = Stop::never().check_ci(run, 1, &work::Work::default());
        let count = if first_checks { 3 } else { 2 };
        let dispatched = || github.calls().iter().filter(|&&call| call == "dispatch").count();
        let check = async {
            let judged = hub.host.judge_part(request, &commit, &Part::Whole, &stop);
            let ready = async {
                while dispatched() < count {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                if let Some(started) = log_started {
                    github.finish_workflow("slow.yml");
                    started.await.expect("the sibling is reading its optional log");
                }
                github.refuse_artifact(Some("HTTP 404: Not Found"));
                github.finish_workflow("ci.yml");
            };
            tokio::join!(judged, ready).0
        };
        let failure = tokio::time::timeout(Duration::from_millis(300), check)
            .await
            .expect("the 404 ends the round while the other runs are active")
            .err()
            .expect("the round fails without a verdict");
        assert_eq!(failure.kind, Some(Failure::Passing));
        assert!(failure.why.contains("HTTP 404"), "{failure}");
        assert!(cancelled(&hub).is_empty());
        assert_eq!(github.going_on(&commit).len(), count - 1 - usize::from(first_checks));
        assert_eq!(stop.ran().len(), count);
        if let Some(release) = release_log {
            assert!(release.send(()).is_err(), "the optional log read has stopped");
            continue;
        }

        github.refuse_artifact(None);
        github.finish_runs();
        let next = Request {
            asking: Asking::Round(run, 2),
            ..request
        };
        let judgment = hub
            .host
            .judge_part(next, &commit, &Part::Whole, &stop)
            .await
            .unwrap()
            .unwrap();
        assert!(judgment.verdict.failed.is_none());
        assert_eq!(dispatched(), count);
        assert!(cancelled(&hub).is_empty());
    }
}

#[tokio::test]
async fn a_check_paused_by_nine_github_404s_reopens_its_readings_and_resumes() {
    a_check_retries_a_github_404(9).await;
}

#[tokio::test]
async fn a_check_recovers_from_a_zip_404_after_its_wait() {
    a_check_retries_a_github_404(1).await;
}

// Feed the GitHub host's reports to the engine as an act's carrier does. The clock advances to each
// requested wake, so the test checks the real wait and pause decisions without sleeping through them.
async fn a_check_retries_a_github_404(failures: usize) {
    use super::super::{Credential, gh::Gh};
    use decide::{Outsider, Pauser, run::Failure};
    use engine::{Came, Effect, Event, handle};
    use service::{Message, RoundReply};
    use std::os::unix::fs::PermissionsExt;
    use store::{Dependents, First, Storage, Store};
    use work::{CheckCiOperation, Halt, Spent, Time};

    let mut source = flow::Source {
        flow: "name = \"check-recovery\"\norder = [\"check\"]\n[limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3"
            .into(),
        cells: [(
            "check".into(),
            "title = \"Check\"\nkind = \"engine\"\nact = \"check\"\nwatches = [\"main\"]\noutputs = [\"verdict\"]"
                .into(),
        )]
        .into(),
        files: [
            ("blocks/main.toml".into(), "from = \"main\"".into()),
            ("blocks/verdict.toml".into(), "shown = true".into()),
        ]
        .into(),
    };
    source.files.insert(
        flow::source::waits_file(),
        include_str!("../../../../../../flow/agents/waits.toml").into(),
    );
    let flow = flow::compile(
        &source,
        &flow::Has {
            acts: ["check".into()].into(),
            sources: ["main".into()].into(),
            ..flow::Has::default()
        },
    )
    .expect("the check flow compiles");
    let hub = recovery_hub(CLOCK_START).with(|config| {
        config.ci.as_mut().unwrap().full.workflows.push("slow.yml".into());
    });
    let commit = hub.main_on_github();
    hub.green(&commit);
    let github = hub.github();
    github.return_dispatch_details();
    let dir = tempfile::tempdir().unwrap();
    let route = if failures == 1 {
        let script = dir.path().join("gh");
        std::fs::write(
            &script,
            r#"#!/bin/sh
case "$*" in
  *repos/o/r/actions/runs/1001/artifacts*)
    printf 'HTTP/2 200 OK\r\n\r\n%s' '{"total_count":1,"artifacts":[{"id":42,"name":"test-results","created_at":"2026-12-29T20:31:00Z","expired":false}]}'
    ;;
  *repos/o/r/actions/artifacts/42/zip*)
    printf '%s\n' 'gh: HTTP 404' >&2
    exit 1
    ;;
  *) exit 2 ;;
esac
"#,
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        github.read_artifact_by_command(
            1001,
            Some(Gh::new(
                &script.display().to_string(),
                "o/r",
                Credential::Given("the-token".into()),
                dir.path(),
            )),
        );
        "repos/o/r/actions/artifacts/42/zip"
    } else {
        let route = "repos/o/r/actions/runs/1001/artifacts";
        github.refuse_workflow_artifact("slow.yml", Some(&format!("HTTP 404: Not Found (GET {route})")));
        route
    };

    let db = dir.path().join("work.sqlite");
    let mut store = Store::open(&db).unwrap();
    let mut kept = work::Work::default();
    let mut now = Time(CLOCK_START);
    let (_, work) = store
        .add(
            &First {
                title: "Check recovery".into(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            },
            "check-recovery",
            now,
            &kept,
            Dependents::default(),
        )
        .unwrap();
    let mut effects = handle(
        &flow,
        &mut kept,
        now.into(),
        Event::Wrote {
            block: "main".into(),
            by: Outsider::Outside,
            content: commit.clone(),
            matters: true,
            value: None,
        },
    )
    .unwrap();
    let [Effect::Round { run, .. }] = &effects[..] else {
        panic!("the formal check begins: {effects:?}");
    };
    let run = *run;
    let given = hub.host.given_cell().get();
    let readings = |kept: &work::Work, round| {
        let asking = format!("run/{}/round/{round}", run.0);
        kept.timed
            .iter()
            .filter(|timed| timed.reading.asking == asking)
            .map(|timed| {
                let reading = &timed.reading;
                assert_eq!(reading.commit, commit);
                assert_eq!(reading.again, 0);
                assert!(!reading.jobs.is_empty());
                assert!(reading.jobs.iter().all(|job| job.passed == Some(true)));
                reading.run.unwrap()
            })
            .collect::<BTreeSet<_>>()
    };

    let last = failures + 1;
    for round in 1..=last {
        assert!(
            matches!(&effects[..], [Effect::Round { run: tried, number, cell, .. }]
                if *tried == run && *number == round && cell.as_str() == "check"),
            "round {round} of the original check: {effects:?}"
        );
        let (send, mut receive) = tokio::sync::mpsc::unbounded_channel();
        let reply = RoundReply::new(work, run, send);
        let stop = Stop::never().hosting(reply.hosting()).check_ci(run, round, &kept);
        let carrier = async {
            let request = Request {
                work,
                commit: &commit,
                asking: Asking::Round(run, round),
                again: 0,
                runs: Runs::Own,
                given: &given,
                lot_input: None,
                reads: None,
            };
            match hub.host.judge_part(request, &commit, &Part::Whole, &stop).await {
                Err(failed) => {
                    let (kind, hindrance) = crate::acts::failing::kind(&failed, async || Some(true)).await;
                    reply.act_failed(kind, hindrance, None, failed.why);
                }
                Ok(Some(judged)) => {
                    assert!(judged.verdict.failed.is_none());
                    reply.ended(
                        Came::hands_in(vec![work::Handed {
                            block: "verdict".into(),
                            content: "passed".into(),
                            matters: true,
                            value: None,
                        }]),
                        Spent::NOTHING,
                    );
                }
                Ok(None) => panic!("the check stopped before it had a verdict"),
            }
        };
        let engine = async {
            loop {
                let (event, ack) = match receive.recv().await.expect("the carrier reports its round") {
                    Message::Happened { event, .. } => (event, None),
                    Message::HappenedAndKept { event, kept, .. } => (event, Some(kept)),
                    _ => panic!("unexpected carrier message"),
                };
                let ended = match &event {
                    Event::Failed {
                        failure, why: found, ..
                    } => {
                        assert!(round < last);
                        assert_eq!(*failure, Failure::Passing, "{found}");
                        assert!(found.contains("HTTP 404"), "{found}");
                        assert!(found.contains(&format!("GET {route}")), "{found}");
                        true
                    }
                    Event::Returned { .. } => {
                        assert_eq!(round, last, "a dispatch receipt cannot pass the check");
                        true
                    }
                    _ => false,
                };
                let next = handle(&flow, &mut kept, now.into(), event).unwrap();
                if let Some(ack) = ack {
                    store.save(work, &kept).unwrap();
                    ack.send(true).expect("the carrier waits for the persisted operation");
                }
                if ended {
                    if matches!(round, 1 | 9) {
                        store.save(work, &kept).unwrap();
                    }
                    break next;
                }
                assert!(next.is_empty(), "{next:?}");
            }
        };
        effects = tokio::join!(carrier, engine).1;
        if round == failures {
            github.read_artifact_by_command(1001, None);
            github.refuse_workflow_artifact("slow.yml", None);
        }
        match round {
            round if round == last => {
                assert_eq!(readings(&kept, 1), [1000].into());
                assert_eq!(readings(&kept, round), [1000, 1001].into());
            }
            1..=8 => {
                let [
                    Effect::Halt {
                        halt,
                        run: waiting,
                        what: Halt::Wait { until, failed },
                    },
                ] = &effects[..]
                else {
                    panic!("round {round} waits to be retried: {effects:?}");
                };
                assert_eq!(*waiting, run);
                assert_eq!(*failed as usize, round);
                assert_eq!(*until, Time(now.0 + decide::run::wait(*failed)));
                assert!(!decide::paused(&kept.records));
                now = *until;
                effects = handle(
                    &flow,
                    &mut kept,
                    now.into(),
                    Event::Done {
                        halt: *halt,
                        result: String::new(),
                    },
                )
                .unwrap();
            }
            9 => {
                assert!(effects.is_empty(), "{effects:?}");
                let pause = kept.records.pauses.last().unwrap();
                assert_eq!(pause.by, Pauser::Engine);
                let reason = pause.why.as_deref().expect("the engine records why it paused");
                assert!(reason.contains("HTTP 404"), "{reason}");
                assert!(reason.contains(&format!("GET {route}")), "{reason}");
                drop(store);
                store = Store::open(&db).unwrap();
                kept = store.load(work).unwrap();
                assert!(decide::paused(&kept.records));
                assert_eq!(readings(&kept, 1), [1000].into());
                now = Time(now.0 + 1);
                effects = handle(&flow, &mut kept, now.into(), Event::Resumed).unwrap();
                assert!(!decide::paused(&kept.records));
            }
            _ => unreachable!(),
        }
    }
    let receipts: BTreeSet<_> = kept
        .check_ci_of(run)
        .filter_map(|entry| match &entry.operation {
            CheckCiOperation::DispatchReceipt { run, .. } => Some(run.id),
            _ => None,
        })
        .collect();
    assert_eq!(receipts, [1000, 1001].into());
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
    assert!(github.reruns_asked().is_empty());
    assert!(cancelled(&hub).is_empty());
}

#[tokio::test]
async fn saved_workflows_resume_after_known_reads_return_404_without_another_write() {
    use super::super::{Credential, gh::Gh};
    use decide::run::Failure;
    use std::os::unix::fs::PermissionsExt;
    use work::CheckCiOperation::{Dispatch, DispatchReceipt};

    // The seven IDs and workflow names are from W2287. The HTTP responses are simulated.
    let workflows = [
        ("fast.yml", 52607645424_u64),
        ("gate.yml", 52607676618),
        ("io-hosts.yml", 52607677687),
        ("sanitizers.yml", 52607677797),
        ("proof.yml", 52607677538),
        ("map-sanitizers.yml", 52607678095),
        ("design-readiness.yml", 52607678265),
    ];
    let fixture = recovery_hub(CLOCK_START);
    let commit = "9225e9caf1e17e05b2028124d13299b496f70233";
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("gh");
    let missing = dir.path().join("missing");
    let writes = dir.path().join("writes");
    std::fs::write(
        &script,
        format!(
            r#"#!/bin/sh
for path do
  case "$path" in repos/*) break ;; esac
done
case "$*" in
  *"--method POST"*|*"--method DELETE"*|*"--method PATCH"*)
    printf '%s\n' "$path" >> '{}'
    exit 1 ;;
esac
route=${{path%%\?*}}
IFS= read -r missing < '{}'
if [ "$route" = "$missing" ]; then
  printf 'HTTP/2 404 Not Found\r\n\r\n{{}}'
  exit 1
fi
case "$route" in
  */workflows/*/runs) body='{{"total_count":0,"workflow_runs":[]}}' ;;
  */runs/*/jobs)
    body='{{"total_count":1,"jobs":[{{"id":1,"name":"check","status":"completed","conclusion":"success","html_url":"https://github.com/o/r/runs/1"}}]}}' ;;
  */runs/*/artifacts) body='{{"total_count":0,"artifacts":[]}}' ;;
  */runs/*)
    id=${{route##*/}}
    printf 'HTTP/2 200 OK\r\n\r\n{{"id":%s,"head_sha":"fcc8a877e5856069edf4d7bda358d62cc9f4a8ba","display_title":"check","created_at":"2026-12-29T20:31:00Z","status":"completed","conclusion":"success","run_attempt":1,"html_url":"https://github.com/o/r/runs/%s"}}' "$id" "$id"
    exit 0 ;;
  *) exit 1 ;;
esac
printf 'HTTP/2 200 OK\r\n\r\n%s' "$body"
"#,
            writes.display(),
            missing.display(),
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let open = || {
        GitHub::new(
            Gh::new(
                &script.display().to_string(),
                "o/r",
                Credential::Given("token".into()),
                dir.path(),
            ),
            fixture.host.project.clone(),
            fixture.host.config.clone(),
        )
    };
    let run = decide::RunId(129);
    let source = "fcc8a877e5856069edf4d7bda358d62cc9f4a8ba";
    let mut kept = work::Work::default();
    let plans: Vec<_> = workflows
        .iter()
        .map(|(workflow, _)| {
            let mut plan = plan(workflow, workflow);
            plan.names_no_test = true;
            plan
        })
        .collect();
    for (index, ((_, id), plan)) in workflows.iter().zip(&plans).enumerate() {
        for (offset, operation) in [
            Dispatch {
                workflow: plan.workflow.into(),
                call: plan.call.clone(),
                commit: Some(commit.into()),
                discovery_ms: None,
                runner: Some(HOSTED.into()),
                evidence: Some(work::CheckCiDispatch {
                    repository: "o/r".into(),
                    reference: "main".into(),
                    input_digest: DispatchInputs::new(&[]).digest().unwrap(),
                    request: Some(work::CheckCiRequest {
                        source: source.into(),
                        call: plan.call.clone(),
                        role: if index == 0 { Source::First } else { Source::Full },
                        again: 0,
                        inputs_without_call: None,
                    }),
                }),
                prefix_completion: None,
            },
            DispatchReceipt {
                workflow: plan.workflow.into(),
                call: plan.call.clone(),
                run: work::CheckCiRun {
                    id: *id,
                    repository: "o/r".into(),
                },
            },
        ]
        .into_iter()
        .enumerate()
        {
            kept.keep_check_ci(work::CheckCi {
                at: decide::Seq((index * 2 + offset + 1) as u64),
                run,
                round: 1,
                operation,
            });
        }
    }

    let host = open();
    std::fs::write(&missing, "").unwrap();
    let first = Stop::never().check_ci(run, 1, &kept);
    let read = async |host: &GitHub<Gh>, stop: &Stop, count| {
        futures_util::future::join_all(
            plans
                .iter()
                .zip(workflows)
                .take(count)
                .map(|(plan, (_, id))| async move {
                    let result = host.execute(plan, commit, stop, &Junit).await.unwrap().unwrap();
                    assert_eq!(result.run.id, id);
                    assert!(result.results.is_ok());
                    assert!(result.jobs.iter().any(|job| job.outcome == Outcome::Passed));
                }),
        )
        .await;
    };
    read(&host, &first, 6).await;
    let last = plans.last().unwrap();
    for (round, suffix) in (1..).zip(["", "/jobs", "/artifacts"]) {
        let route = format!("repos/o/r/actions/runs/52607678265{suffix}");
        std::fs::write(&missing, format!("{route}\n")).unwrap();
        let stop = Stop::never().check_ci(run, round, &kept);
        let failure = open()
            .execute(last, commit, &stop, &Junit)
            .await
            .err()
            .expect("a receipt cannot pass the workflow");
        assert_eq!(failure.kind, Some(Failure::Passing), "{failure}");
        assert!(failure.why.contains(&format!("GET {route}")), "{failure}");
    }
    std::fs::write(&missing, "").unwrap();
    let restored = Stop::never().check_ci(run, 4, &kept);
    let host = open();
    read(&host, &restored, workflows.len()).await;
    let new = decide::RunId(131);
    let mut released = Stop::never().check_ci(new, 1, &kept);
    released.set_check_source(source);
    let operations: Vec<_> = kept
        .check_ci_of(run)
        .map(|operation| work::CheckCiPlace { run, at: operation.at })
        .collect();
    released.restore_adopted(&operations, &kept);
    for (index, plan) in plans.iter().enumerate() {
        let asking = EarlyRun {
            workflow: plan.workflow.into(),
            call: "new-check".into(),
        };
        let role = if index == 0 { Source::First } else { Source::Full };
        let recovered = host.saved_check_call(
            &asking,
            (role, 0),
            &[HOSTED.into()],
            (commit, "call"),
            &released,
            |_, _| Ok(Vec::new()),
        );
        assert_eq!(recovered.as_deref(), Some(plan.call.as_str()));
        released
            .claim_dispatch(&EarlyRun {
                call: plan.call.clone(),
                ..asking
            })
            .await
            .unwrap();
    }
    read(&host, &released, workflows.len()).await;
    assert!(!writes.exists(), "recovery must not dispatch, rerun or cancel");
}

#[tokio::test(start_paused = true)]
async fn a_terminal_cancelled_receipt_can_be_replaced_by_a_new_dispatch() {
    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    let mut plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let github = hub.github();
    github.queue_runs();
    let old = finished_run(&hub, &plan, &commit).await;
    plan.runner = Some("14900k");
    let mut kept = kept_dispatch_on(&plan, plan.runner);
    kept.keep_check_ci(work::CheckCi {
        at: decide::Seq(2),
        run: decide::RunId(1),
        round: 1,
        operation: work::CheckCiOperation::DispatchReceipt {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
            run: work::CheckCiRun {
                repository: github.repository().into(),
                id: old.run,
            },
        },
    });
    github.cancel_runs();
    github.start_runs();
    github.return_dispatch_details();
    github.of_workflow(plan.workflow, &commit, vec![check("check", Outcome::Passed)], None);
    plan.inputs = Inputs::Fixed(vec![
        ("commit".into(), commit.clone()),
        ("call".into(), plan.call.clone()),
    ]);
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept);
    github.lists_runners(Ok(Vec::new()), None);
    let offline = hub
        .host
        .execute(&plan, &commit, &stop, &Junit)
        .await
        .err()
        .expect("the recorded self-hosted runner is offline");
    assert_eq!(offline.hindrance.unwrap().obstacle, Obstacle::NoRunner);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
    github.lists_runners(
        Ok(vec![super::super::api::Runner {
            name: "runner".into(),
            online: true,
            busy: Some(false),
            labels: vec!["14900K".into()],
        }]),
        None,
    );
    let result = hub.host.execute(&plan, &commit, &stop, &Junit).await.unwrap().unwrap();
    assert_eq!(result.run.id, 1001);
    assert_eq!(stop.listed_run_ids(plan.workflow, &plan.call), [1000, 1001]);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_dispatch_sent_after_restart_excludes_ids_saved_before_a_refusal() {
    use work::CheckCiOperation::{Dispatch, DispatchReceipt, DispatchRefused};

    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "same-formal-call");
    github.of_workflow(plan.workflow, &commit, vec![check("check", Outcome::Passed)], None);
    dispatch(&hub, &plan, &commit, &plan.call).await;
    github.attempt_of(plan.workflow, 0, Some(2));

    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    let intent = || Dispatch {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
        commit: Some(commit.clone()),
        discovery_ms: Some(100),
        runner: Some(HOSTED.into()),
        prefix_completion: None,
        evidence: Some(work::CheckCiDispatch {
            repository: github.repository().into(),
            reference: "main".into(),
            input_digest: "wire".into(),
            request: Some(work::CheckCiRequest {
                source: commit.clone(),
                call: plan.call.clone(),
                role: Source::Full,
                again: 0,
                inputs_without_call: Some("sha256:workflow-inputs:v2:same".into()),
            }),
        }),
    };
    for operation in [
        intent(),
        DispatchReceipt {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
            run: work::CheckCiRun {
                repository: github.repository().into(),
                id: 1000,
            },
        },
        intent(),
        DispatchRefused {
            workflow: plan.workflow.into(),
            call: plan.call.clone(),
        },
    ] {
        let at = kept.tick();
        kept.keep_check_ci(work::CheckCi {
            at,
            run,
            round: 1,
            operation,
        });
    }
    assert_eq!(kept.check_recovery.dispatches(run).count(), 0);
    let stop = Stop::never().indexed_check_ci(run, 2, "check".into(), Arc::new(kept));
    assert!(stop.listed_run_ids(plan.workflow, &plan.call).is_empty());

    github.return_invalid_dispatch_details();
    let inputs = [("commit".into(), commit.clone()), ("call".into(), plan.call.clone())];
    let sent = hub
        .host
        .dispatch_check(plan.workflow, &plan.call, &commit, HOSTED, &inputs, None, &stop)
        .await;
    assert!(matches!(sent, Ok(Some(Ok(())))));
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    assert!(stop.awaits_listing(&asking));
    assert_eq!(stop.listed_run_ids(plan.workflow, &plan.call), [1000]);
    let matched = hub.host.execute(&plan, &commit, &stop, &Junit).await.unwrap().unwrap();
    assert_eq!(
        matched.run.id, 1001,
        "only the newly dispatched run can satisfy discovery"
    );
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_failed_receipt_write_leaves_the_dispatch_unresolved() {
    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let github = hub.github();
    github.return_dispatch_details();
    let mut kept = work::Work::default();
    let (stop, _tell, mut messages) = journal(1, &kept);
    let inputs = [("commit".into(), commit.clone()), ("call".into(), plan.call.clone())];
    let (result, ()) = tokio::join!(
        hub.host
            .dispatch_check(plan.workflow, &plan.call, &commit, HOSTED, &inputs, None, &stop),
        async {
            let (intent, saved) = next_operation(&mut messages).await;
            assert!(matches!(intent, work::CheckCiOperation::Dispatch { .. }));
            kept.keep_check_ci(work::CheckCi {
                at: decide::Seq(1),
                run: decide::RunId(1),
                round: 1,
                operation: intent,
            });
            saved.send(true).unwrap();
            let (receipt, kept) = next_operation(&mut messages).await;
            assert!(matches!(receipt, work::CheckCiOperation::DispatchReceipt { .. }));
            kept.send(false).unwrap();
        }
    );
    let failure = result.expect_err("the check cannot use a receipt it could not save");
    assert_eq!(failure.kind, Some(Failure::Passing));
    assert_unlisted(&stop, &plan);
    assert!(cancelled(&hub).is_empty());
    let restored = Stop::never().check_ci(decide::RunId(1), 2, &kept);
    assert_unlisted(&restored, &plan);
    let ran = hub
        .host
        .execute(&plan, &commit, &restored, &Junit)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ran.run.id, 1000);
    assert_eq!(restored.listed_run_ids(plan.workflow, &plan.call), [1000]);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn invalid_dispatch_details_leave_recovery_to_the_original_call() {
    let hub = recovery_hub(CLOCK_START + 100);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let github = hub.github();
    github.return_invalid_dispatch_details();
    let mut kept = work::Work::default();
    let at = decide::Seq(1);
    kept.moments.push(work::Moment {
        from: at,
        at: work::Time(CLOCK_START),
        launch: None,
        applied: None,
    });
    let run = decide::RunId(1);
    let (stop, _tell, mut messages) = journal(1, &kept);
    let inputs = [("commit".into(), commit.clone()), ("call".into(), plan.call.clone())];
    let (result, ()) = tokio::join!(
        hub.host
            .dispatch_check(plan.workflow, &plan.call, &commit, HOSTED, &inputs, None, &stop),
        async {
            let (intent, saved) = next_operation(&mut messages).await;
            assert!(matches!(intent, work::CheckCiOperation::Dispatch { .. }));
            kept.keep_check_ci(work::CheckCi {
                at,
                run,
                round: 1,
                operation: intent,
            });
            saved.send(true).unwrap();
        }
    );
    assert!(matches!(result, Ok(Some(Ok(())))));
    assert!(messages.try_recv().is_err(), "invalid details create no receipt record");
    assert_unlisted(&stop, &plan);

    github.title_run(1000, "ci".into());
    let unresolved = Stop::never().check_ci(run, 2, &kept);
    let failure = hub
        .host
        .execute(&plan, &commit, &unresolved, &Junit)
        .await
        .err()
        .expect("title does not prove ownership");
    assert!(failure.why.contains("No usable dispatch receipt"), "{failure:?}");
    assert_unlisted(&unresolved, &plan);
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    hub.host
        .cancel_early(std::slice::from_ref(&asking), false, &unresolved)
        .await
        .unwrap_err();
    assert!(cancelled(&hub).is_empty());

    github.title_run(1000, plan.call.clone());
    let restored = Stop::never().check_ci(run, 3, &kept);
    let matched = hub
        .host
        .execute(&plan, &commit, &restored, &Junit)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(matched.run.id, 1000);
    assert_eq!(restored.dispatch_run(&asking).unwrap().id, 1000);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_dated_confirmation_can_be_replayed_after_the_title_loses_the_call() {
    let hub = recovery_hub(CLOCK_START + 100);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let github = hub.github();
    github.queue_runs();
    github.hide_later_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let mut kept = kept_dispatch_on(&plan, Some(HOSTED));
    let (stop, _tell, mut messages) = journal(2, &kept);
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    let time = stop.unlisted_dispatch(&asking).unwrap();
    let (matched, ()) = tokio::join!(
        hub.host
            .resume_dispatch_for_placement(&asking, &commit, &[], None, (time, None), &stop),
        async {
            let (operation, saved) = next_operation(&mut messages).await;
            assert!(
                matches!(&operation, work::CheckCiOperation::Listed { confirmed: Some(run), .. } if run.id == 1000)
            );
            kept.keep_check_ci(work::CheckCi {
                at: decide::Seq(2),
                run: decide::RunId(1),
                round: 2,
                operation,
            });
            saved.send(true).unwrap();
        }
    );
    let (runner, matched) = matched.unwrap().unwrap();
    assert_eq!(matched.id, 1000);
    assert_eq!(runner.as_deref(), Some(HOSTED));
    github.title_run(1000, "ci".into());
    let restored = Stop::never().check_ci(decide::RunId(1), 3, &kept);
    assert_eq!(restored.dispatch_runner(&asking).as_deref(), Some(HOSTED));
    github.reply_to_next_run_read(Err(Failed::passing("GitHub run read was interrupted")));
    let failure = hub
        .host
        .runs_of(&plan, Duration::ZERO, Seeking::Earlier, &restored)
        .await
        .unwrap_err();
    assert_eq!(failure.kind, Some(Failure::Passing));
    assert_eq!(restored.dispatch_run(&asking).unwrap().id, 1000);
    github.reply_to_next_run_read(Ok(1001));
    let failure = hub
        .host
        .runs_of(&plan, Duration::ZERO, Seeking::Earlier, &restored)
        .await
        .unwrap_err();
    assert!(failure.why.contains("returned run 1001"), "{failure:?}");
    assert_eq!(restored.dispatch_run(&asking).unwrap().id, 1000);
    assert!(cancelled(&hub).is_empty());
    github.reply_to_next_run_read(Ok(1001));
    let failure = crate::host::cancel_tracked(hub.host.as_ref(), &restored)
        .await
        .unwrap_err();
    assert!(failure.why.contains("returned run 1001"), "{failure:?}");
    assert_eq!(restored.dispatch_run(&asking).unwrap().id, 1000);
    assert!(cancelled(&hub).is_empty());
    crate::host::cancel_tracked(hub.host.as_ref(), &restored).await.unwrap();
    assert_eq!(cancelled(&hub), [1000]);
    assert_eq!(github.windows_read(), [CLOCK_START - 60_000]);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_duplicate_listing_for_one_run_confirms_only_that_run() {
    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    dispatch(&hub, &plan, &commit, &plan.call).await;
    crate::git::tests::run(&hub.github().bare, &["update-ref", "refs/heads/other-branch", &commit]);
    hub.github()
        .dispatch(
            plan.workflow,
            "other-branch",
            &[("commit".into(), commit.clone()), ("call".into(), plan.call.clone())],
        )
        .await
        .unwrap();
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch(&plan));
    let (listed, _, _) = hub
        .host
        .runs_of(&plan, Duration::ZERO, Seeking::Earlier, &stop)
        .await
        .unwrap()
        .unwrap();
    let [run] = listed.as_slice() else {
        panic!("only the dispatch branch is in scope");
    };
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    let time = stop.unlisted_dispatch(&asking).unwrap();
    let confirmed = hub
        .host
        .resume_dispatch_for_placement(
            &asking,
            &commit,
            &[],
            Some(vec![run.clone(), run.clone()]),
            (time, None),
            &stop,
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(confirmed.1.id, 1000);
    assert_eq!(stop.dispatch_run(&asking).unwrap().id, 1000);
    assert!(hub.github().windows_read().is_empty());
}

#[tokio::test(start_paused = true)]
async fn cleanup_reports_two_candidates_without_cancelling_either() {
    use work::CheckCiOperation::{Dispatch, Listed};

    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let github = hub.github();
    github.runs_go_on();
    finished_run(&hub, &plan, &commit).await;
    for _ in 0..2 {
        github
            .dispatch(
                plan.workflow,
                "main",
                &[("commit".into(), commit.clone()), ("call".into(), plan.call.clone())],
            )
            .await
            .expect("GitHub accepted a candidate for the outstanding dispatch");
    }

    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    for (at, operation) in [
        (
            1,
            Listed {
                workflow: plan.workflow.into(),
                call: plan.call.clone(),
                ids: vec![1000],
                confirmed: None,
            },
        ),
        (
            2,
            Dispatch {
                workflow: plan.workflow.into(),
                call: plan.call.clone(),
                commit: None,
                discovery_ms: Some(100),
                runner: Some(HOSTED.into()),
                evidence: None,
                prefix_completion: None,
            },
        ),
    ] {
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(at),
            run,
            round: 1,
            operation,
        });
    }
    let stop = Stop::never().check_ci(run, 2, &kept);

    let result = crate::host::cancel_tracked(hub.host.as_ref(), &stop).await;

    assert_eq!(cancelled(&hub), [1000], "only the previously recorded run is owned");
    let failure = result.expect_err("two distinct candidates leave the dispatch unconfirmed");
    assert!(
        failure.why.contains(&plan.call) && failure.why.contains("2"),
        "{failure:?}"
    );
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 3);
}

#[tokio::test(start_paused = true)]
async fn waiting_reports_two_candidates_without_selecting_a_run() {
    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    dispatch(&hub, &plan, &commit, &plan.call).await;
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch(&plan));

    let result = hub.host.execute(&plan, &commit, &stop, &Junit).await;

    let failure = result
        .err()
        .expect("two candidates cannot identify the run to wait for");
    assert!(
        failure.why.contains(&plan.call) && failure.why.contains("2 eligible runs"),
        "{failure:?}"
    );
    assert_unlisted(&stop, &plan);
    assert!(cancelled(&hub).is_empty());
    assert_eq!(
        hub.github().calls().iter().filter(|&&call| call == "dispatch").count(),
        2
    );
}

#[tokio::test(start_paused = true)]
async fn recovery_before_placement_reports_two_candidates_without_selecting_a_run() {
    let hub = recovery_hub(CLOCK_START);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    dispatch(&hub, &plan, &commit, &plan.call).await;
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch(&plan));
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };
    let dispatch = stop.unlisted_dispatch(&asking).expect("the earlier intent is restored");

    let result = hub
        .host
        .resume_dispatch_for_placement(&asking, &commit, &[], None, (dispatch, None), &stop)
        .await;

    let failure = result.expect_err("two candidates cannot identify the run to place");
    assert!(
        failure.why.contains(&plan.call) && failure.why.contains("2 eligible runs"),
        "{failure:?}"
    );
    assert_unlisted(&stop, &plan);
    assert!(cancelled(&hub).is_empty());
    assert_eq!(
        hub.github().calls().iter().filter(|&&call| call == "dispatch").count(),
        2
    );
}

#[tokio::test(start_paused = true)]
async fn a_merge_check_recovers_its_dispatch_when_only_the_dated_listing_shows_it() {
    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let commit = hub.main_on_github();
    let mut plan = plan("ci.yml", "4a70decf000041288000000000000001");
    let inputs = vec![("commit".into(), commit.clone()), ("call".into(), plan.call.clone())];
    plan.inputs = Inputs::Fixed(inputs.clone());
    github.of_workflow(plan.workflow, &commit, vec![check("check", Outcome::Passed)], None);
    github.hide_later_runs();
    let (stop, _tell, mut messages) = journal(1, &work::Work::default());
    let stop = stop.began(Some(work::Time(CLOCK_START)));

    let (result, ()) = tokio::join!(hub.host.execute(&plan, &commit, &stop, &Junit), async {
        let (operation, kept) = next_operation(&mut messages).await;
        assert_eq!(
            operation,
            work::CheckCiOperation::Dispatch {
                workflow: plan.workflow.into(),
                call: plan.call.clone(),
                commit: Some(commit.clone()),
                discovery_ms: Some(100),
                runner: Some(HOSTED.into()),
                evidence: Some(work::CheckCiDispatch {
                    repository: "o/r".into(),
                    reference: "main".into(),
                    input_digest: DispatchInputs::new(&inputs).digest().unwrap(),
                    request: None,
                }),
                prefix_completion: None,
            }
        );
        kept.send(true).expect("the dispatch waits for the store");
        keep_listing(&mut messages, &plan, 1000).await;
    });
    let ran = match result {
        Ok(Some(ran)) => ran,
        Ok(None) => panic!("the check stopped"),
        Err(failure) => panic!("the dated listing should recover the dispatch: {failure:?}"),
    };
    assert_eq!(ran.run.id, 1000);
    assert!(ran.run.completed);
    assert!(matches!(ran.jobs[0].outcome, Outcome::Passed));
    assert_eq!(stop.listed_run_ids(plan.workflow, &plan.call), [ran.run.id]);
    assert_eq!(github.windows_read().len(), 1);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_outstanding_dispatch_checks_one_complete_dated_listing_for_a_unique_match() {
    for (others, matches, cancelled, expected) in [
        (101, 0, false, Err("no eligible run")),
        (101, 2, false, Err("2 eligible runs")),
        (WINDOW, 1, false, Err("incomplete")),
        (101, 1, true, Ok(1102)),
    ] {
        let hub = recovery_hub(CLOCK_START + 1000);
        let github = hub.github();
        let commit = hub.main_on_github();
        let plan = plan("ci.yml", "merge-check");
        github.ran_before(plan.workflow, "main", &vec![10; others]);
        github.hide_later_runs();
        if cancelled {
            github.runs_go_on();
            dispatch(&hub, &plan, &commit, &plan.call).await;
            github.cancel_runs();
        }
        for _ in 0..matches {
            dispatch(&hub, &plan, &commit, &plan.call).await;
        }
        let (stop, _tell, mut messages) = journal(2, &kept_dispatch(&plan));
        let stop = stop.began(Some(work::Time(CLOCK_START + 1000)));
        match expected {
            Ok(id) => {
                github.finish_runs();
                let waiting = hub.host.execute(&plan, &commit, &stop, &Junit);
                tokio::pin!(waiting);
                tokio::select! {
                    result = &mut waiting => panic!("the check ended before recording the eligible run: {:?}", result.err()),
                    () = keep_listing(&mut messages, &plan, id) => {}
                }
                let ran = waiting
                    .await
                    .expect("the uncancelled run is recovered")
                    .expect("the check continues");
                assert_eq!(ran.run.id, id);
                assert_eq!(stop.listed_run_ids(plan.workflow, &plan.call), [id]);
            }
            Err(reason) => {
                let failure = tokio::select! {
                    (operation, _) = next_operation(&mut messages) => panic!("the unresolved dispatch wrote {operation:?}"),
                    result = hub.host.execute(&plan, &commit, &stop, &Junit) => result.err().expect("identity is unresolved"),
                };
                assert_eq!(failure.kind, Some(Failure::Other));
                assert!(
                    failure.why.contains(reason) && failure.why.contains(&plan.call),
                    "{failure:?}"
                );
                assert_unlisted(&stop, &plan);
            }
        }
        assert_eq!(github.windows_read(), [CLOCK_START - 60_000]);
        assert_eq!(
            github.calls().iter().filter(|&&call| call == "dispatch").count(),
            matches + usize::from(cancelled)
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_restored_dispatch_uses_its_original_deadline_and_waits_for_the_run_it_finds() {
    let hub = recovery_hub(CLOCK_START + 40);
    let github = hub.github();
    let commit = hub.main_on_github();
    let mut plan = plan("ci.yml", "merge-check");
    plan.limit = Duration::from_secs(1);
    github.runs_go_on();
    github.of_workflow(
        plan.workflow,
        &commit,
        vec![check("check", Outcome::Broken("failed".into()))],
        None,
    );
    github.hide_later_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let kept = kept_dispatch(&plan);
    let stop = Stop::never()
        .began(Some(work::Time(CLOCK_START + 40)))
        .check_ci(decide::RunId(1), 2, &kept);
    let began = tokio::time::Instant::now();
    let waiting = hub.host.execute(&plan, &commit, &stop, &Junit);
    tokio::pin!(waiting);
    let ending = async {
        while stop.listed_run_ids(plan.workflow, &plan.call).is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert_eq!(began.elapsed(), Duration::from_millis(60));
        github.finish_runs();
    };
    let ran = tokio::select! {
        biased;
        result = &mut waiting => panic!("the check ended before the recovered run: {:?}", result.err()),
        () = ending => waiting.await.expect("the recovered run can be read").expect("the check continues"),
    };
    assert_eq!(ran.run.id, 1000);
    assert!(matches!(ran.jobs[0].outcome, Outcome::Broken(_)));
    assert_eq!(github.windows_read(), [CLOCK_START - 60_000]);

    // Resume from the same dispatch record after the deadline has passed.
    tokio::time::advance(Duration::from_millis(1)).await;
    let stop = Stop::never()
        .began(Some(work::Time(CLOCK_START + 101)))
        .check_ci(decide::RunId(1), 3, &kept);
    let began = tokio::time::Instant::now();
    let ran = hub
        .host
        .execute(&plan, &commit, &stop, &Junit)
        .await
        .expect("the restored check reads GitHub")
        .expect("the check continues");
    assert_eq!(ran.run.id, 1000);
    assert_eq!(began.elapsed(), Duration::ZERO);
    assert_eq!(github.windows_read(), [CLOCK_START - 60_000; 2]);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_temporary_dated_lookup_failure_keeps_the_dispatch_and_its_retry() {
    let hub = recovery_hub(CLOCK_START + 100);
    let github = hub.github();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    github.hide_later_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let kept = kept_dispatch(&plan);
    for obstacle in [Obstacle::Network, Obstacle::Limit, Obstacle::Fault] {
        github.refuse_run_window_once(Failed::held(
            "GitHub cannot give the listing now",
            obstacle,
            Some(decide::Retry::In(60)),
        ));
        let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept);
        let failure = hub
            .host
            .execute(&plan, &commit, &stop, &Junit)
            .await
            .err()
            .expect("GitHub could not be read");
        assert_eq!(failure.kind, Some(Failure::Held));
        assert!(
            failure.why.contains(&plan.call) && failure.why.contains("cannot give"),
            "{failure:?}"
        );
        let hindrance = failure.hindrance.expect("the act waits and retries automatically");
        assert_eq!(hindrance.obstacle, obstacle);
        assert_eq!(hindrance.retry, Some(decide::Retry::In(60)));
    }
    let stop = Stop::never().check_ci(decide::RunId(1), 3, &kept);
    let ran = hub
        .host
        .execute(&plan, &commit, &stop, &Junit)
        .await
        .expect("the retry reads GitHub")
        .expect("the check continues");
    assert_eq!(ran.run.id, 1000);
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
    assert_eq!(github.windows_read(), [CLOCK_START - 60_000; 4]);
}

#[tokio::test(start_paused = true)]
async fn stopping_a_merge_check_drops_its_dated_lookup() {
    let hub = recovery_hub(CLOCK_START + 100);
    let github = hub.github();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    github.hide_later_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let (began, release) = github.hold_next_run_window();
    let (stop, tell, mut messages) = journal(2, &kept_dispatch(&plan));
    let waiting = hub.host.execute(&plan, &commit, &stop, &Junit);
    tokio::pin!(waiting);
    tokio::select! {
        seen = began => seen.expect("the dated lookup starts"),
        result = &mut waiting => panic!("the check ended before the dated lookup: {:?}", result.err()),
    }
    tell.send(true).expect("the check was told to stop");
    release.send(()).expect("GitHub's answer is now ready");
    tokio::select! {
        (operation, _) = next_operation(&mut messages) => panic!("the stopped dispatch wrote {operation:?}"),
        result = &mut waiting => assert!(result.expect("stopping is not a failure").is_none()),
    }
    assert_unlisted(&stop, &plan);
}

#[tokio::test(start_paused = true)]
async fn a_first_wait_reports_two_candidates_after_the_dispatch_returns() {
    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let commit = hub.main_on_github();
    let mut plan = plan("ci.yml", "4a70decf000041288000000000000001");
    plan.inputs = Inputs::Fixed(vec![
        ("commit".into(), commit.clone()),
        ("call".into(), plan.call.clone()),
    ]);
    let (stop, _tell, mut messages) = journal(1, &work::Work::default());
    let (asked, release) = github.hold_dispatch_on(&commit);
    let waiting = hub.host.execute(&plan, &commit, &stop, &Junit);
    tokio::pin!(waiting);
    let competing = async {
        let (operation, kept) = next_operation(&mut messages).await;
        assert!(matches!(operation, work::CheckCiOperation::Dispatch { .. }));
        kept.send(true).expect("the POST waits for the intent");
        asked.await.expect("the check sent its dispatch");
        dispatch(&hub, &plan, &commit, &plan.call).await;
        release.send(()).expect("GitHub can now accept the check's dispatch");
    };
    tokio::select! {
        () = competing => {}
        result = &mut waiting => panic!("the check ended before GitHub took the dispatch: {:?}", result.err()),
    }
    let failure = tokio::select! {
        (operation, _) = next_operation(&mut messages) => panic!("the ambiguous dispatch wrote {operation:?}"),
        result = waiting => result.err().expect("the first wait must reject two candidates"),
    };
    assert!(
        failure.why.contains(&plan.call) && failure.why.contains("2 eligible runs"),
        "{failure:?}"
    );
    assert_unlisted(&stop, &plan);
    assert!(cancelled(&hub).is_empty());
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_regular_match_for_a_recorded_dispatch_needs_no_dated_lookup() {
    let hub = recovery_hub(CLOCK_START + 100);
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch(&plan));
    let ran = hub
        .host
        .execute(&plan, &commit, &stop, &Junit)
        .await
        .expect("GitHub listed the run")
        .expect("the check continues");
    assert_eq!(ran.run.id, 1000);
    assert!(hub.github().windows_read().is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_outstanding_run_is_read_on_its_original_machine_even_when_new_placement_is_closed() {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        config.machines.set_engine_only(["nuc".into(), "other".into()]);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = ["other".into(), "nuc".into()].into();
        ci.full.runners.clone_from(&ci.fast.runners);
        ci.full.workflows = vec!["ci.yml".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let ci = given.ci.as_ref().expect("a declaration");
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let machines = &hub.host.config.machines;
    let measuring = Stop::never();
    let nuc = machines
        .turn("nuc", WorkNumber(2), Duration::from_millis(1), &measuring)
        .await
        .expect("the machine can be reserved")
        .expect("the measurement holds nuc");
    let other = machines
        .turn("other", WorkNumber(3), Duration::from_millis(1), &measuring)
        .await
        .expect("the machine can be reserved")
        .expect("the measurement holds other");
    let named = Named::default();
    let fast_call = hub.host.fast_call(request, &ci.fast.workflow, &Selection::new(&named));
    let full_call = hub.host.call(request, "ci.yml");
    for (workflow, call) in [(&ci.fast.workflow, &fast_call), (&ci.full.workflows[0], &full_call)] {
        if workflow == &ci.full.workflows[0] {
            github.hide_later_runs();
        }
        github.of_workflow(workflow, &commit, vec![check("check", Outcome::Passed)], None);
        github
            .dispatch(
                workflow,
                "main",
                &[
                    ("commit".into(), commit.clone()),
                    ("call".into(), call.clone()),
                    ("runner".into(), "nuc".into()),
                ],
            )
            .await
            .expect("the original dispatch was accepted");
    }
    github.title_run(1000, format!("CI {fast_call} on nuc (merge)"));
    github.title_run(1001, format!("CI {full_call} between nuc and other"));
    let stop = Stop::never().check_ci(
        decide::RunId(1),
        2,
        &kept_dispatch(&plan(&ci.fast.workflow, &fast_call)),
    );
    let ran = tokio::time::timeout(
        Duration::from_millis(5),
        hub.host.execute_fast_on(
            &ci.fast,
            request,
            &named,
            None,
            None,
            None,
            FastRuns {
                call: fast_call,
                listed: hub
                    .host
                    .fast_runs(&ci.fast, request, &named, &stop)
                    .await
                    .expect("the latest list can be read")
                    .expect("it was not stopped")
                    .listed,
            },
            &stop,
        ),
    )
    .await
    .expect("the fast run does not wait for new placement")
    .expect("the fast check runs")
    .expect("it was not stopped");
    assert_eq!((ran[0].run.id, ran[0].machine.as_str()), (1000, "nuc"));

    let stop = Stop::never().check_ci(
        decide::RunId(1),
        2,
        &kept_dispatch_on(&plan("ci.yml", &full_call), Some("nuc")),
    );
    let ran = tokio::time::timeout(
        Duration::from_millis(5),
        hub.host
            .execute_full(&ci.full, request, &commit, None, None, Vec::new(), &stop),
    )
    .await
    .expect("the full run does not wait for new placement")
    .expect("the full check runs")
    .expect("it was not stopped");
    let ran = &ran[0].as_ref().expect("a full result").first;
    assert_eq!((ran.run.id, ran.machine.as_str()), (1001, "nuc"));
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
    drop((nuc, other));
}

#[tokio::test(start_paused = true)]
async fn a_restored_dispatch_uses_the_wait_limit_kept_before_settings_changed() {
    let hub = recovery_hub(CLOCK_START + 101).with(|config| config.start = Duration::from_millis(200));
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "merge-check");
    hub.github().hide_later_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let mut kept = kept_dispatch(&plan);
    let at = decide::Seq(2);
    kept.keep_check_ci(work::CheckCi {
        at,
        run: decide::RunId(2),
        round: 1,
        operation: serde_json::from_value(serde_json::json!({
            "Dispatch": { "workflow": plan.workflow, "call": plan.call, "discovery_ms": 100 }
        }))
        .expect("the original dispatch record reads"),
    });
    let stop = Stop::never().check_ci(decide::RunId(2), 2, &kept);
    let began = tokio::time::Instant::now();
    let ran = hub
        .host
        .execute(&plan, &commit, &stop, &Junit)
        .await
        .expect("the dated listing recovers the dispatch")
        .expect("the check continues");
    assert_eq!(ran.run.id, 1000);
    assert_eq!(began.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_legacy_dispatch_uses_the_settings_in_force_when_it_was_kept() {
    use store::{AppliedRecord, LaunchRecord, Storage, Store};

    let data = tempfile::tempdir().expect("a store directory");
    let mut db = Store::open(data.path().join(store::FILE)).expect("a store");
    let settings = |minutes| format!("[projects.example.github]\nrepository = 'o/r'\nstart_minutes = {minutes}\n");
    let launch = db
        .keep_launch(&LaunchRecord {
            at: work::Time(CLOCK_START - 1000),
            program: "wf-agents".into(),
            settings: Some(settings(15)),
            flows: Vec::new(),
        })
        .expect("the launch settings are kept");
    let applied = db
        .keep_settings_applied(&AppliedRecord {
            launch,
            at: work::Time(CLOCK_START - 500),
            settings: settings(10),
        })
        .expect("the settings change is kept");
    let current_limit_ms = 20 * 60_000;
    for (elapsed_ms, wait_ms, launch, applied) in [
        (16 * 60_000, 0, Some(launch), None),
        (11 * 60_000, 0, Some(launch), Some(applied)),
        (current_limit_ms - 1, 1, None, None),
    ] {
        let hub = recovery_hub(CLOCK_START + elapsed_ms).with(|config| {
            config.start = Duration::from_millis(current_limit_ms);
        });
        let commit = hub.main_on_github();
        let plan = plan("ci.yml", "merge-check");
        hub.github().hide_later_runs();
        dispatch(&hub, &plan, &commit, &plan.call).await;
        let mut kept = kept_dispatch(&plan);
        kept.moments[0].launch = launch;
        kept.moments[0].applied = applied;
        let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept);
        assert_eq!(
            crate::acts::restore_dispatch_limits(data.path(), Some("example"), decide::RunId(1), &kept, &stop)
                .await
                .expect("the check can read its historical settings"),
            usize::from(launch.is_none())
        );
        let (lookup, release) = hub.github().hold_next_run_window();
        let began = tokio::time::Instant::now();
        let waiting = hub.host.execute(&plan, &commit, &stop, &Junit);
        tokio::pin!(waiting);
        tokio::select! {
            started = lookup => started.expect("the dated lookup starts"),
            result = &mut waiting => panic!("the check ended before the dated lookup: {:?}", result.err()),
        }
        assert_eq!(
            began.elapsed(),
            Duration::from_millis(wait_ms),
            "settings application {applied:?}"
        );
        release.send(()).expect("the check waits for the dated listing");
        let ran = waiting
            .await
            .expect("the dated listing recovers the legacy dispatch")
            .expect("the check continues");
        assert_eq!(ran.run.id, 1000);
    }
}

#[tokio::test(start_paused = true)]
async fn full_workflows_resume_by_their_own_deadlines_beside_a_fresh_dispatch() {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        config.machines.set_engine_only(["nuc".into(), "other".into()]);
        let full = &mut config.ci.as_mut().expect("a declaration").full;
        full.runners = vec!["nuc".into(), "other".into()];
        full.workflows = vec!["slow.yml".into(), "ci.yml".into(), "lint.yml".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let full = &given.ci.as_ref().expect("a declaration").full;
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let measuring = Stop::never();
    let turn = hub
        .host
        .config
        .machines
        .turn("nuc", WorkNumber(2), Duration::from_millis(1), &measuring)
        .await
        .expect("the machine can be reserved")
        .expect("the measurement holds nuc");
    let call = hub.host.call(request, "ci.yml");
    let slow_call = hub.host.call(request, "slow.yml");
    github.hide_later_runs();
    for (workflow, call) in [("ci.yml", &call), ("slow.yml", &slow_call)] {
        github
            .dispatch(
                workflow,
                "main",
                &[
                    ("commit".into(), commit.clone()),
                    ("call".into(), call.clone()),
                    ("runner".into(), "nuc".into()),
                ],
            )
            .await
            .expect("the original dispatch was accepted");
    }
    let mut kept = kept_dispatch(&plan("ci.yml", &call));
    let at = decide::Seq(2);
    kept.moments.push(work::Moment {
        from: at,
        at: work::Time(CLOCK_START + 90),
        launch: None,
        applied: None,
    });
    kept.keep_check_ci(work::CheckCi {
        at,
        run: decide::RunId(1),
        round: 1,
        operation: work::CheckCiOperation::Dispatch {
            workflow: "slow.yml".into(),
            call: slow_call,
            commit: None,
            discovery_ms: Some(100),
            runner: Some("nuc".into()),
            evidence: None,
            prefix_completion: None,
        },
    });
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept);
    let began = tokio::time::Instant::now();
    let (result, ()) = tokio::join!(
        hub.host
            .execute_full(full, request, &commit, None, None, Vec::new(), &stop),
        async {
            while github.calls().iter().filter(|&&call| call == "dispatch").count() < 3 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            assert!(
                began.elapsed() < Duration::from_millis(90),
                "fresh placement waited for the recent dispatch"
            );
            let dated: Vec<_> = github
                .asked()
                .into_iter()
                .filter_map(|asked| match asked {
                    Asked::Since { workflow, .. } => Some(workflow),
                    _ => None,
                })
                .collect();
            assert_eq!(dated, ["ci.yml"], "the expired dispatch must be looked for first");
            github.lists_runs();
        }
    );
    let ran = result.expect("the workflows can be read").expect("the check continues");
    let machines: Vec<_> = ran
        .iter()
        .map(|one| one.as_ref().expect("a full result").first.machine.as_str())
        .collect();
    assert_eq!(machines, ["nuc", "nuc", "other"]);
    drop(turn);
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_sibling_waits_for_the_restored_workflows_already_ended_result() {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        config.ci.as_mut().expect("a declaration").full.workflows = vec!["ci.yml".into(), "lint.yml".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let full = &given.ci.as_ref().expect("a declaration").full;
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let lint = plan("lint.yml", &hub.host.call(request, "lint.yml"));
    github.goes_on_from(lint.workflow, &commit, 0);
    dispatch(&hub, &lint, &commit, &lint.call).await;
    github.cancel_runs();
    let ci = plan("ci.yml", &hub.host.call(request, "ci.yml"));
    github.of_workflow(
        ci.workflow,
        &commit,
        vec![check("test", Outcome::Passed)],
        Some((
            "test-results",
            vec![(
                "test.xml".into(),
                br#"<testsuite name="carry"><testcase name="a"><failure message="failed"/></testcase></testsuite>"#
                    .to_vec(),
            )],
        )),
    );
    github
        .dispatch(
            ci.workflow,
            "main",
            &[
                ("commit".into(), commit.clone()),
                ("call".into(), ci.call.clone()),
                ("runner".into(), full.runners[0].clone()),
            ],
        )
        .await
        .expect("the original check was accepted and ended");
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch(&ci));
    let early = Early::default();
    let (reading, release) = github.hold_next_jobs();
    let (ran, ()) = tokio::time::timeout(Duration::from_millis(10), async {
        tokio::join!(
            hub.host
                .execute_full(full, request, &commit, None, Some(&early), Vec::new(), &stop),
            async {
                reading.await.expect("the check reads the restored result");
                tokio::time::sleep(Duration::from_millis(1)).await;
                assert_eq!(
                    github.calls().iter().filter(|&&call| call == "dispatch").count(),
                    2,
                    "the cancelled workflow must wait for the already ended result"
                );
                release.send(()).expect("the restored result is now readable");
                early
                    .subscribe()
                    .wait_for(Reds::due)
                    .await
                    .expect("the failed result is ready to judge");
                early.send_modify(|reds| {
                    reds.called_off.insert(1);
                    reds.judged = true;
                });
            }
        )
    })
    .await
    .expect("the restored result and cancellation settle");
    let ran = ran.expect("the check was read").expect("the check continues");
    assert!(ran[0].as_ref().expect("the recovered result").adopted().red());
    assert!(ran[1].is_none());
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_held_dated_lookup_ends_waits_for_new_runner_placement() {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        config.machines.set_engine_only(["nuc".into()]);
        let full = &mut config.ci.as_mut().expect("a declaration").full;
        full.runners = vec!["nuc".into()];
        full.workflows = vec!["lint.yml".into(), "ci.yml".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let full = &given.ci.as_ref().expect("a declaration").full;
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let ci = plan("ci.yml", &hub.host.call(request, "ci.yml"));
    github.hide_later_runs();
    github
        .dispatch(
            ci.workflow,
            "main",
            &[
                ("commit".into(), commit.clone()),
                ("call".into(), ci.call.clone()),
                ("runner".into(), "nuc".into()),
            ],
        )
        .await
        .expect("the original check was accepted");
    let measuring = Stop::never();
    let turn = hub
        .host
        .config
        .machines
        .turn("nuc", WorkNumber(2), Duration::from_millis(1), &measuring)
        .await
        .expect("the machine can be reserved")
        .expect("the measurement holds nuc");
    let kept = kept_dispatch(&ci);
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept);
    github.refuse_run_window_once(Failed::held(
        "HTTP 429: rate limit",
        Obstacle::Limit,
        Some(decide::Retry::In(60)),
    ));
    let result = tokio::time::timeout(
        Duration::from_millis(5),
        hub.host
            .execute_full(full, request, &commit, None, Some(&Early::default()), Vec::new(), &stop),
    )
    .await
    .expect("the lookup failure reaches the engine while the runner is closed");
    let failure = result.err().expect("the dated lookup is rate limited");
    assert_eq!(failure.kind, Some(Failure::Held));
    let hindrance = failure.hindrance.expect("the engine can retry the check");
    assert_eq!(hindrance.obstacle, Obstacle::Limit);
    assert_eq!(hindrance.retry, Some(decide::Retry::In(60)));
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
    assert!(stop.awaits_listing(&EarlyRun {
        workflow: ci.workflow.into(),
        call: ci.call.clone()
    }));

    drop(turn);
    github.lists_runs();
    let stop = Stop::never().check_ci(decide::RunId(1), 3, &kept);
    let ran = hub
        .host
        .execute_full(full, request, &commit, None, None, Vec::new(), &stop)
        .await
        .expect("the same check retries")
        .expect("the check continues");
    assert_eq!(
        ran[1].as_ref().expect("the original workflow result").first.run.id,
        1000
    );
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 2);
}

#[tokio::test]
async fn an_ambiguous_first_check_does_not_read_candidate_jobs() {
    let hub = recovery_hub(CLOCK_START).with(|config| {
        config.machines.set_engine_only(["nuc".into()]);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec!["nuc".into()];
        ci.fast.checks = vec!["static".into()];
        ci.full.runners = vec!["nuc".into()];
        ci.full.workflows = vec!["ci.yml".into()];
        ci.full.first_checks = vec!["static".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let ci = given.ci.as_ref().expect("a declaration");
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let first = Request {
        runs: Runs::First,
        ..request
    };
    let named = Named {
        checks: ci.full.first_checks.clone(),
        ..Named::default()
    };
    let workflow = &ci.fast.workflow;
    let plan = plan(workflow, &hub.host.fast_call(first, workflow, &Selection::new(&named)));
    github.of_workflow_in_turn(
        plan.workflow,
        &commit,
        vec![
            (vec![check("static", Outcome::Failed("red".into()))], None),
            (vec![check("static", Outcome::Passed)], None),
        ],
    );
    dispatch(&hub, &plan, &commit, &plan.call).await;
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let measuring = Stop::never();
    let _turn = hub
        .host
        .config
        .machines
        .turn("nuc", WorkNumber(2), Duration::from_millis(1), &measuring)
        .await
        .unwrap()
        .unwrap();
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch_on(&plan, Some("nuc")));

    let result = tokio::time::timeout(
        Duration::from_secs(1),
        hub.host
            .judge_first(&ci.full, &ci.fast, &named, request, &commit, &stop),
    )
    .await
    .expect("the check reports ambiguity without waiting for placement");

    assert!(
        github.jobs_looked().is_empty(),
        "unconfirmed first checks cannot send a red signal"
    );
    let failure = result.err().expect("the dispatch is ambiguous");
    assert!(failure.why.contains("2 eligible runs"), "{failure:?}");
    assert_unlisted(&stop, &plan);
    assert!(cancelled(&hub).is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_unconfirmed_dispatch_contributes_no_time_to_an_existing_verdict() {
    let hub = recovery_hub(CLOCK_START + 100_000);
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let workflow = "ci.yml";
    let plan = plan(workflow, &hub.host.call(request, workflow));
    github.runs_go_on();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    dispatch(&hub, &plan, &commit, &plan.call).await;
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch(&plan));
    let time = hub.host.ran_at_least(workflow, &[], request, &stop).await.unwrap();
    assert_eq!(time, Some(None), "the verdict has no timing from unconfirmed runs");
    assert_unlisted(&stop, &plan);
}

#[tokio::test(start_paused = true)]
async fn one_look_cleanup_reports_an_unconfirmed_search_dispatch() {
    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let commit = hub.main_on_github();
    let plan = plan("ci.yml", "4a70decf000041288000000000000001");
    github.queue_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    github.title_run(1000, "ci".into());
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch(&plan));
    let asking = EarlyRun {
        workflow: plan.workflow.into(),
        call: plan.call.clone(),
    };

    let result = hub.host.cancel_early(&[asking], false, &stop).await;

    assert!(cancelled(&hub).is_empty());
    assert!(github.windows_read().is_empty());
    let failure = result.expect_err("cleanup reports the missing ownership evidence");
    assert!(
        failure.why.contains(&plan.call) && failure.why.contains("receipt"),
        "{failure:?}"
    );
    assert!(stop.cancellation_problems().iter().any(|why| why.contains(&plan.call)));
}

#[tokio::test]
async fn a_held_first_check_lookup_ends_full_workflow_placement() {
    a_held_lookup_ends_placement_beside_first_checks(true).await;
}

#[tokio::test]
async fn a_held_full_workflow_lookup_ends_first_check_placement() {
    a_held_lookup_ends_placement_beside_first_checks(false).await;
}

async fn a_held_lookup_ends_placement_beside_first_checks(first: bool) {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        config.machines.set_engine_only(["nuc".into()]);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec!["nuc".into()];
        ci.fast.checks = vec!["static".into()];
        ci.full.runners = vec!["nuc".into()];
        ci.full.workflows = vec!["ci.yml".into()];
        ci.full.first_checks = vec!["static".into()];
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let ci = given.ci.as_ref().expect("a declaration");
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let named = Named {
        checks: ci.full.first_checks.clone(),
        ..Named::default()
    };
    let (workflow, call) = if first {
        let first = Request {
            runs: Runs::First,
            ..request
        };
        (
            ci.fast.workflow.as_str(),
            hub.host.fast_call(first, &ci.fast.workflow, &Selection::new(&named)),
        )
    } else {
        ("ci.yml", hub.host.call(request, "ci.yml"))
    };
    let plan = plan(workflow, &call);
    github.hide_later_runs();
    dispatch(&hub, &plan, &commit, &call).await;
    let measuring = Stop::never();
    let turn = hub
        .host
        .config
        .machines
        .turn("nuc", WorkNumber(2), Duration::from_millis(1), &measuring)
        .await
        .expect("the machine can be reserved")
        .expect("the measurement holds nuc");
    let (to, mut messages) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WorkNumber(1), decide::RunId(1), to);
    let stop =
        Stop::never()
            .saying(reply.saying(2))
            .check_ci(decide::RunId(1), 2, &kept_dispatch_on(&plan, Some("nuc")));
    let (began, release) = github.hold_next_run_window();
    let (checked, ()) = tokio::time::timeout(Duration::from_secs(1), async {
        tokio::join!(
            hub.host
                .judge_first(&ci.full, &ci.fast, &named, request, &commit, &stop),
            async {
                began.await.expect("the dated lookup starts");
                loop {
                    if let service::Message::Along {
                        along: Some(service::Along::WaitsForMachine { machine, behind, .. }),
                        ..
                    } = messages
                        .recv()
                        .await
                        .expect("the other workflow reports its runner wait")
                    {
                        assert_eq!(machine, "nuc");
                        assert_eq!(behind.expect("a measurement holds the runner").work, WorkNumber(2));
                        break;
                    }
                }
                github.refuse_run_window_once(Failed::held(
                    "HTTP 429: rate limit",
                    Obstacle::Limit,
                    Some(decide::Retry::In(60)),
                ));
                release
                    .send(())
                    .expect("GitHub returns the rate limit after placement started waiting");
            }
        )
    })
    .await
    .expect("the held lookup returns while the runner is closed");
    let failure = checked.err().expect("the dated lookup is rate limited");
    assert!(failure.why.contains(&call), "{failure:?}");
    assert_eq!(failure.kind, Some(Failure::Held));
    let hindrance = failure.hindrance.expect("the engine can retry the check");
    assert_eq!(hindrance.obstacle, Obstacle::Limit);
    assert_eq!(hindrance.retry, Some(decide::Retry::In(60)));
    assert_eq!(github.calls().iter().filter(|&&call| call == "dispatch").count(), 1);
    assert!(stop.awaits_listing(&EarlyRun {
        workflow: workflow.into(),
        call
    }));
    drop(turn);
}

#[tokio::test(start_paused = true)]
async fn cleanup_keeps_the_completed_result_of_a_run_named_in_a_receipt() {
    cleanup_keeps_a_completed_result(true).await;
}

#[tokio::test(start_paused = true)]
async fn cleanup_keeps_the_completed_result_of_a_run_found_by_its_call() {
    cleanup_keeps_a_completed_result(false).await;
}

async fn cleanup_keeps_a_completed_result(receipt: bool) {
    let hub = recovery_hub(CLOCK_START + 100);
    let github = hub.github();
    let commit = hub.main_on_github();
    let run = decide::RunId(1);
    let plan = plan("ci.yml", "merge-check");
    let given = hub.host.given_cell().get();
    let full = &given.ci.as_ref().expect("a declaration").full;
    github.of_workflow(
        plan.workflow,
        &commit,
        vec![check("test", Outcome::Passed)],
        Some((
            &full.results,
            vec![(
                "result.xml".into(),
                br#"<testsuite name="core"><testcase name="completed"/></testsuite>"#.to_vec(),
            )],
        )),
    );
    github.hide_later_runs();
    dispatch(&hub, &plan, &commit, &plan.call).await;
    github.finish_runs();

    let mut kept = kept_dispatch_on(&plan, Some(HOSTED));
    if receipt {
        github.title_run(1000, "ci".into());
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(2),
            run,
            round: 1,
            operation: work::CheckCiOperation::DispatchReceipt {
                workflow: plan.workflow.into(),
                call: plan.call.clone(),
                run: work::CheckCiRun {
                    repository: "o/r".into(),
                    id: 1000,
                },
            },
        });
    }
    let stop = Stop::never().check_ci(run, 2, &kept);
    crate::host::cancel_tracked(hub.host.as_ref(), &stop)
        .await
        .expect("the confirmed run has already ended");
    assert!(cancelled(&hub).is_empty());
    assert_eq!(stop.listed_run_ids(plan.workflow, &plan.call), [1000]);
    let windows = if receipt {
        Vec::new()
    } else {
        vec![CLOCK_START - 60_000]
    };
    assert_eq!(github.windows_read(), windows);

    let ran = hub.host.execute(&plan, &commit, &stop, &Junit).await.unwrap().unwrap();
    assert_eq!(ran.run.id, 1000);
    assert!(ran.run.completed);
    let results = ran.results.expect("the completed run still supplies its artifact");
    assert_eq!(results.cases[0].test.name, "completed");
    assert_eq!(results.cases[0].outcome, results::Outcome::Passed);
    assert_eq!(github.windows_read(), windows);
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
            confirmed: None,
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

    let recovered = recovered_cleanup(&plan, rerun.run, Some((2, true)));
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

    let recovered = recovered_cleanup(&plan, rerun.run, Some((2, true)));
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

    let recovered = recovered_cleanup(&plan, rerun.run, Some((2, true)));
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

fn recovered_cleanup(plan: &Plan<'_>, id: u64, rerun: Option<(u64, bool)>) -> Stop {
    use work::CheckCiOperation::{Listed, Rerun, RerunAccepted};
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
            confirmed: None,
        },
    });
    if let Some((attempt, accepted)) = rerun {
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(2),
            run,
            round: 1,
            operation: Rerun { id, attempt },
        });
        if accepted {
            kept.keep_check_ci(work::CheckCi {
                at: decide::Seq(3),
                run,
                round: 1,
                operation: RerunAccepted { id, attempt },
            });
        }
    }
    Stop::never().check_ci(run, 2, &kept)
}

#[tokio::test(start_paused = true)]
async fn cleanup_does_not_cancel_an_external_attempt_matching_an_unconfirmed_intent() {
    let hub = Hub::new();
    let plan = plan("ci.yml", "merge-check");
    let rerun = finished_run(&hub, &plan, &hub.main_on_github()).await;
    let github = hub.github();
    github.reruns_go_on();
    github.rerun_externally(rerun.run);
    let stop = recovered_cleanup(&plan, rerun.run, Some((2, false)));
    let failure = crate::host::cancel_tracked(hub.host.as_ref(), &stop)
        .await
        .expect_err("the engine has no acknowledgement of attempt 2");
    assert!(failure.why.contains("attempt 2"), "{failure:?}");
    assert!(cancelled(&hub).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_running_attempt_with_unconfirmed_ownership_does_not_enter_cancellation_wait() {
    for off in [false, true] {
        let hub = Hub::new();
        let mut plan = plan("ci.yml", "merge-check");
        let commit = hub.main_on_github();
        let rerun = finished_run(&hub, &plan, &commit).await;
        let github = hub.github();
        github.reruns_go_on();
        github.rerun_externally(rerun.run);
        plan.rerun = Some(rerun);
        let (_red, seen) = tokio::sync::watch::channel(if off { vec!["lint".to_string()] } else { Vec::new() });
        plan.beside_first = off.then_some(&seen);
        let stop = recovered_cleanup(&plan, rerun.run, Some((2, false)));
        let result = hub.host.execute(&plan, &commit, &stop, &Junit).await;
        if off {
            assert!(result.unwrap().is_none());
            assert!(
                stop.cancellation_problems()
                    .iter()
                    .any(|why| why.contains("left running"))
            );
        } else {
            let error = result.err().expect("the timed-out attempt is still active");
            assert!(error.why.contains("left running"), "{error:?}");
        }
        assert!(cancelled(&hub).is_empty());
        assert_eq!(github.going_on(&commit), [rerun.run]);
    }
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
            confirmed: None,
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
    let (stop, tell, mut messages) = journal(1, &work::Work::default());
    let (reply, ()) = tokio::join!(
        hub.host
            .dispatch_check("ci.yml", "old-check", "checked", HOSTED, &[], None, &stop),
        async {
            let (intent, kept) = next_operation(&mut messages).await;
            assert!(matches!(
                intent,
                Dispatch {
                    commit: Some(commit),
                    discovery_ms: Some(60_000),
                    runner: Some(runner), ..
                } if runner == HOSTED && commit == "checked"
            ));
            tell.send_replace(true);
            kept.send(true).expect("the dispatch waits for the store");
            let (refused, kept) = next_operation(&mut messages).await;
            assert!(matches!(refused, DispatchRefused { .. }));
            kept.send(true).expect("the dispatch waits for the store");
        }
    );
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
    let (stop, tell, mut messages) = journal(1, &work::Work::default());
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
async fn cleanup_keeps_its_rerun_wait_after_another_listing_holds_the_lock() {
    use futures_util::FutureExt;

    let start = Duration::from_millis(5);
    let hub = Hub::new().with(|config| config.start = start);
    let github = hub.github();
    let plan = plan("ci.yml", "merge-check");
    let rerun = finished_run(&hub, &plan, &hub.main_on_github()).await;
    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    for (at, operation) in (1..).zip([
        work::CheckCiOperation::Listed {
            workflow: plan.workflow.to_string(),
            call: plan.call.clone(),
            ids: vec![rerun.run],
            confirmed: None,
        },
        work::CheckCiOperation::Rerun {
            id: rerun.run,
            attempt: 2,
        },
        work::CheckCiOperation::RerunAccepted {
            id: rerun.run,
            attempt: 2,
        },
    ]) {
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(at),
            run,
            round: 1,
            operation,
        });
    }
    let stop = Stop::never().check_ci(run, 1, &kept);
    let early = EarlyRun {
        workflow: plan.workflow.to_string(),
        call: plan.call,
    };
    let (mut first, release) = github.hold_next_run_list();
    let listing = hub.host.looks.runs(github, plan.workflow, "main", Duration::ZERO);
    let cleanup = hub.host.cancel_one(&early, false, &stop);
    tokio::pin!(listing, cleanup);
    assert!(listing.as_mut().now_or_never().is_none());
    first.try_recv().expect("the first listing holds the lock");
    assert!(cleanup.as_mut().now_or_never().is_none());

    tokio::time::advance(start * 2).await;
    release.send(()).expect("the first listing is held");
    listing.await.expect("the first listing finishes");
    assert!(
        cleanup.as_mut().now_or_never().is_none(),
        "the queued lookup still has time to wait for attempt 2"
    );
    github.reruns_go_on();
    github.rerun_job(rerun.job).await.expect("attempt 2 now appears");
    tokio::time::timeout(start * 4, cleanup)
        .await
        .expect("cleanup can see the rerun")
        .expect("the rerun is cancelled");
    assert_eq!(cancelled(&hub), [rerun.run]);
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
            confirmed: None,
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

#[tokio::test(start_paused = true)]
async fn a_first_check_listed_after_its_deadline_is_read_before_the_round_pauses() {
    late_dispatch_in_group(true, LateReply::Pass).await;
}

#[tokio::test(start_paused = true)]
async fn a_full_check_listed_after_its_deadline_reuses_the_already_read_sibling() {
    late_dispatch_in_group(false, LateReply::Pass).await;
}

#[tokio::test(start_paused = true)]
async fn a_receipt_saved_after_a_deadline_miss_obviates_the_final_lookup() {
    late_dispatch_in_group(false, LateReply::SavedReceipt).await;
}

#[tokio::test(start_paused = true)]
async fn a_run_found_in_the_final_lookup_can_still_be_active() {
    late_dispatch_in_group(false, LateReply::Active).await;
}

#[tokio::test(start_paused = true)]
async fn an_empty_final_lookup_does_not_repeat() {
    late_dispatch_in_group(true, LateReply::Empty).await;
}

#[tokio::test(start_paused = true)]
async fn an_ambiguous_final_lookup_does_not_bind_either_run() {
    late_dispatch_in_group(true, LateReply::Ambiguous).await;
}

#[tokio::test(start_paused = true)]
async fn an_incomplete_final_lookup_does_not_bind_a_run() {
    late_dispatch_in_group(true, LateReply::Incomplete).await;
}

#[tokio::test(start_paused = true)]
async fn a_fault_during_the_final_lookup_preserves_its_retry() {
    late_dispatch_in_group(true, LateReply::Limited).await;
}

#[tokio::test(start_paused = true)]
async fn stopping_during_the_final_lookup_does_not_bind_a_run() {
    late_dispatch_in_group(true, LateReply::Stop).await;
}

#[tokio::test(start_paused = true)]
async fn an_already_completed_sibling_does_not_trigger_a_final_lookup() {
    late_dispatch_in_group(true, LateReply::NoWait).await;
}

#[tokio::test(start_paused = true)]
async fn an_incomplete_deadline_lookup_does_not_trigger_a_final_lookup() {
    late_dispatch_in_group(true, LateReply::IncompleteFirst).await;
}

#[tokio::test(start_paused = true)]
async fn an_ambiguous_deadline_lookup_does_not_trigger_a_final_lookup() {
    late_dispatch_in_group(true, LateReply::AmbiguousFirst).await;
}

#[tokio::test(start_paused = true)]
async fn a_failed_deadline_lookup_does_not_trigger_a_final_lookup() {
    late_dispatch_in_group(true, LateReply::LimitedFirst).await;
}

#[tokio::test(start_paused = true)]
async fn a_decisive_full_result_obviates_a_final_lookup_for_the_first_check() {
    late_dispatch_in_group(true, LateReply::Decisive).await;
}

#[tokio::test(start_paused = true)]
async fn a_decisive_full_result_obviates_a_final_lookup_for_a_full_sibling() {
    late_dispatch_in_group(false, LateReply::Decisive).await;
}

#[derive(Clone, Copy, PartialEq)]
enum LateReply {
    Pass,
    SavedReceipt,
    Active,
    Empty,
    Ambiguous,
    Incomplete,
    Limited,
    Stop,
    NoWait,
    Decisive,
    IncompleteFirst,
    AmbiguousFirst,
    LimitedFirst,
}

async fn late_dispatch_in_group(first_group: bool, reply: LateReply) {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec![HOSTED.into()];
        ci.fast.checks = vec!["static".into()];
        ci.full.runners = vec![HOSTED.into()];
        ci.full.workflows = vec!["ci.yml".into()];
        if first_group {
            ci.full.first_checks = vec!["static".into()];
        } else {
            ci.full.workflows.push("late.yml".into());
        }
    });
    let github = hub.github();
    let main = hub.main_on_github();
    let commit = if reply == LateReply::Decisive {
        github.moves_main()
    } else {
        main.clone()
    };
    let given = hub.host.given_cell().get();
    let ci = given.ci.as_ref().expect("a declaration");
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let named = Named {
        checks: ci.full.first_checks.clone(),
        ..Named::default()
    };
    let first = Request {
        runs: Runs::First,
        ..request
    };
    let (workflow, call, job, artifact) = if first_group {
        (
            ci.fast.workflow.as_str(),
            hub.host.fast_call(first, &ci.fast.workflow, &Selection::new(&named)),
            "static",
            &ci.fast.results,
        )
    } else {
        ("late.yml", hub.host.call(request, "late.yml"), "test", &ci.full.results)
    };
    let late = plan(workflow, &call);
    let full = plan("ci.yml", &hub.host.call(request, "ci.yml"));
    let passed = br#"<testsuite name="core"><testcase name="check"/></testsuite>"#;
    if reply == LateReply::Decisive {
        github.of_workflow(
            full.workflow,
            &main,
            vec![check("test", Outcome::Passed)],
            Some((&ci.full.results, vec![("result.xml".into(), passed.to_vec())])),
        );
        github.goes_on_from(full.workflow, &commit, 0);
    } else {
        github.runs_go_on();
    }
    for (workflow, job, artifact) in [(&full, "test", &ci.full.results), (&late, job, artifact)] {
        if reply == LateReply::AmbiguousFirst && workflow.workflow == late.workflow {
            github.hide_later_runs();
        }
        // A missing artifact needs a comparison of the workflow on main, without rerunning a named test first.
        let results = (reply != LateReply::Decisive || workflow.workflow != full.workflow)
            .then(|| (artifact.as_str(), vec![("result.xml".into(), passed.to_vec())]));
        github.of_workflow(workflow.workflow, &commit, vec![check(job, Outcome::Passed)], results);
        dispatch(&hub, workflow, &commit, &workflow.call).await;
    }
    if reply == LateReply::AmbiguousFirst {
        dispatch(&hub, &late, &commit, &late.call).await;
    } else {
        github.title_run(1001, "workflow".into());
    }
    if reply == LateReply::NoWait {
        github.finish_workflow("ci.yml");
    }
    if reply == LateReply::IncompleteFirst {
        github.short_run_window();
    }
    if reply == LateReply::LimitedFirst {
        github.refuse_run_window_once(Failed::held(
            "rate limited",
            Obstacle::Limit,
            Some(decide::Retry::In(60)),
        ));
    }
    let mut kept = kept_dispatch_on(&late, Some(HOSTED));
    let (stop, tell, mut messages) = journal(2, &kept);
    let (finish_journal, mut journal_finished) = tokio::sync::oneshot::channel();
    let journal = tokio::spawn(async move {
        let mut at = 2;
        loop {
            let message = tokio::select! {
                _ = &mut journal_finished => break,
                message = messages.recv() => message.expect("the check still owns its journal"),
            };
            if let service::Message::HappenedAndKept {
                event: engine::Event::CheckCi { run, round, operation },
                kept: saved,
                ..
            } = message
            {
                kept.keep_check_ci(work::CheckCi {
                    at: decide::Seq(at),
                    run,
                    round,
                    operation,
                });
                at += 1;
                saved.send(true).unwrap();
            }
        }
        kept
    });
    let (began, release) = github.hold_next_run_window();
    let judging = hub.host.judge_full(request, &main, &stop);
    tokio::pin!(judging);
    tokio::select! {
        looked = began => looked.expect("the original discovery deadline causes a dated lookup"),
        result = &mut judging => panic!("the check ended before the deadline lookup: {:?}", result.err()),
    }
    if reply != LateReply::NoWait {
        // The sibling is already observed running when the initial dated lookup returns its miss.
        let observed = async {
            while !github.calls().contains(&"jobs") {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        };
        tokio::select! {
            observed = tokio::time::timeout(Duration::from_secs(2), observed) =>
                observed.expect("the sibling is observed before the deadline lookup returns"),
            result = &mut judging => panic!("the check ended before observing the sibling: {:?}", result.err()),
        }
    }
    release.send(()).unwrap();
    let asking = EarlyRun {
        workflow: late.workflow.into(),
        call: call.clone(),
    };
    if reply == LateReply::NoWait {
        let failure = judging.await.err().expect("the round pauses after the original miss");
        assert!(failure.why.contains("no eligible run"), "{failure:?}");
        assert_eq!(github.windows_read(), [CLOCK_START - 60_000]);
        finish_journal.send(()).unwrap();
        journal.await.unwrap();
        return;
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(2), &mut judging)
            .await
            .is_err()
    );
    assert!(stop.awaits_listing(&asking));
    let confirmed = work::CheckCiRun {
        repository: "o/r".into(),
        id: 1001,
    };
    if reply == LateReply::SavedReceipt {
        stop.keep_check_ci(work::CheckCiOperation::DispatchReceipt {
            workflow: workflow.into(),
            call: call.clone(),
            run: confirmed.clone(),
        })
        .await
        .unwrap();
        stop.note_confirmation(&asking, &confirmed);
    } else if !matches!(reply, LateReply::Empty | LateReply::Decisive) {
        github.title_run(1001, format!("{workflow} {call} on github"));
    }
    if reply == LateReply::Ambiguous {
        dispatch(&hub, &late, &commit, &late.call).await;
    }
    if reply == LateReply::Incomplete {
        github.short_run_window();
    }
    if reply == LateReply::Limited {
        github.refuse_run_window_once(Failed::held(
            "rate limited",
            Obstacle::Limit,
            Some(decide::Retry::In(60)),
        ));
    }
    let final_read = (reply == LateReply::Stop).then(|| github.hold_next_run_window());
    if reply == LateReply::Active {
        github.finish_workflow(full.workflow);
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut judging)
                .await
                .is_err()
        );
        assert_eq!(stop.dispatch_run(&asking).unwrap().id, 1001);
        assert_eq!(github.going_on(&commit), [1001]);
        github.finish_workflow(workflow);
    } else {
        github.finish_runs();
    }
    if let Some((began, reply)) = final_read {
        tokio::select! {
            looked = began => looked.expect("the last read starts"),
            result = &mut judging => panic!("the round ended without the last read: {:?}", result.err()),
        }
        tell.send_replace(true);
        assert!(judging.await.unwrap().is_none());
        drop(reply);
    } else {
        let result = judging.await;
        match reply {
            LateReply::Decisive => {
                let judged = result.expect("the decisive workflow supplies the verdict").unwrap();
                assert!(judged.verdict.failed.is_some() && judged.verdict.held.is_none());
            }
            LateReply::Pass | LateReply::Active | LateReply::SavedReceipt => {
                let judged = result
                    .unwrap_or_else(|why| panic!("the visible result should be adopted: {why}"))
                    .unwrap();
                assert!(
                    judged.verdict.failed.is_none() && judged.verdict.held.is_none(),
                    "failed: {:?}; held: {:?}",
                    judged.verdict.failed,
                    judged.verdict.held
                );
                assert_eq!(stop.dispatch_run(&asking).unwrap().id, 1001);
                assert_eq!(github.calls().iter().filter(|&&call| call == "artifact").count(), 2);
            }
            LateReply::Limited | LateReply::LimitedFirst => {
                let failure = result.err().expect("the last read is rate limited");
                let hold = failure.hindrance.unwrap();
                assert_eq!(hold.obstacle, Obstacle::Limit);
                assert_eq!(hold.retry, Some(decide::Retry::In(60)));
            }
            _ => {
                let failure = result.err().expect("the last listing cannot identify a run");
                let expected = match reply {
                    LateReply::Ambiguous | LateReply::AmbiguousFirst => "2 eligible runs",
                    LateReply::Incomplete | LateReply::IncompleteFirst => "incomplete",
                    _ => "no eligible run",
                };
                assert!(failure.why.contains(expected), "{failure:?}");
            }
        }
    }
    finish_journal.send(()).unwrap();
    let kept = journal.await.unwrap();
    if matches!(reply, LateReply::Pass | LateReply::Active | LateReply::SavedReceipt) {
        let run = decide::RunId(1);
        let operations: Vec<_> = kept
            .check_ci_of(run)
            .filter(|entry| entry.round == 2)
            .filter_map(|entry| match &entry.operation {
                work::CheckCiOperation::DispatchReceipt { workflow, call, .. }
                | work::CheckCiOperation::Listed { workflow, call, .. }
                    if workflow == &asking.workflow && call == &asking.call =>
                {
                    Some(&entry.operation)
                }
                _ => None,
            })
            .collect();
        let expected = if reply == LateReply::SavedReceipt {
            work::CheckCiOperation::DispatchReceipt {
                workflow: workflow.into(),
                call: call.clone(),
                run: confirmed.clone(),
            }
        } else {
            work::CheckCiOperation::Listed {
                workflow: workflow.into(),
                call: call.clone(),
                ids: vec![1001],
                confirmed: Some(confirmed.clone()),
            }
        };
        assert_eq!(operations, [&expected], "the confirmation is kept exactly once");
        let restored = Stop::never().check_ci(run, 3, &kept);
        assert_eq!(restored.dispatch_run(&asking), Some(confirmed));
        assert_eq!(restored.dispatch_runner(&asking).as_deref(), Some(HOSTED));
        github.title_run(1001, "workflow".into());
        let replay = Plan {
            results: artifact,
            ..late
        };
        let ran = hub
            .host
            .execute(&replay, &commit, &restored, &Junit)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(ran.run.id, 1001);
        assert_eq!(ran.results.unwrap().cases[0].test.name, "check");
    } else {
        assert!(stop.awaits_listing(&asking));
        assert!(stop.dispatch_run(&asking).is_none());
        assert!(cancelled(&hub).is_empty());
    }
    let looks = if matches!(
        reply,
        LateReply::IncompleteFirst
            | LateReply::AmbiguousFirst
            | LateReply::LimitedFirst
            | LateReply::Decisive
            | LateReply::SavedReceipt
    ) {
        1
    } else {
        2
    };
    assert_eq!(github.windows_read(), vec![CLOCK_START - 60_000; looks]);
    let dispatched = if matches!(reply, LateReply::Ambiguous | LateReply::AmbiguousFirst) {
        3
    } else {
        2
    };
    assert_eq!(
        github.calls().iter().filter(|&&call| call == "dispatch").count(),
        dispatched
    );
}

#[tokio::test(start_paused = true)]
async fn late_first_check_recovery_resumes_a_required_workflow_before_passing() {
    complete_a_workflow_interrupted_by_lookup(Required::Pass).await;
}

#[tokio::test(start_paused = true)]
async fn a_failure_in_the_resumed_required_workflow_prevents_a_pass() {
    complete_a_workflow_interrupted_by_lookup(Required::Fail).await;
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_workflow_resumes_redispatch_after_a_sibling_is_recovered() {
    complete_a_workflow_interrupted_by_lookup(Required::Replace).await;
}

#[tokio::test(start_paused = true)]
async fn an_offline_runner_still_holds_replacement_after_late_recovery() {
    complete_a_workflow_interrupted_by_lookup(Required::Offline).await;
}

#[tokio::test(start_paused = true)]
async fn interrupted_placement_alone_does_not_trigger_a_final_lookup() {
    complete_a_workflow_interrupted_by_lookup(Required::NoSibling).await;
}

#[tokio::test(start_paused = true)]
async fn a_late_workflow_failure_does_not_restart_interrupted_placement() {
    complete_a_workflow_interrupted_by_lookup(Required::Decisive).await;
}

#[derive(Copy, Clone, PartialEq)]
enum Required {
    Pass,
    Fail,
    Decisive,
    Replace,
    Offline,
    NoSibling,
}

async fn complete_a_workflow_interrupted_by_lookup(required: Required) {
    let replacement = matches!(required, Required::Replace | Required::Offline);
    let full_only = replacement || required == Required::Decisive;
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        config.runners = vec!["nuc".into(), HOSTED.into()];
        config.machines.set_engine_only(["nuc".into()]);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec![HOSTED.into()];
        ci.fast.checks = vec!["static".into()];
        ci.full.runners = vec!["nuc".into()];
        ci.full.workflows = vec!["sibling.yml".into(), "needed.yml".into()];
        if full_only {
            ci.full.workflows.push("late.yml".into());
            ci.full.first_checks.clear();
        } else {
            ci.full.first_checks = vec!["static".into()];
        }
    });
    let github = hub.github();
    let main = hub.main_on_github();
    let commit = github.moves_main();
    let given = hub.host.given_cell().get();
    let ci = given.ci.as_ref().expect("a declaration");
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(decide::RunId(1), 2),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let needed = plan("needed.yml", &hub.host.call(request, "needed.yml"));
    let sibling = plan("sibling.yml", &hub.host.call(request, "sibling.yml"));
    let named = Named {
        checks: ci.full.first_checks.clone(),
        ..Named::default()
    };
    let first = Request {
        runs: Runs::First,
        ..request
    };
    let (workflow, call, job, artifact) = if full_only {
        ("late.yml", hub.host.call(request, "late.yml"), "test", &ci.full.results)
    } else {
        (
            ci.fast.workflow.as_str(),
            hub.host.fast_call(first, &ci.fast.workflow, &Selection::new(&named)),
            "static",
            &ci.fast.results,
        )
    };
    let late = plan(workflow, &call);
    if replacement {
        github.queue_runs();
        dispatch(&hub, &needed, &commit, &needed.call).await;
        github.cancel_runs();
        github.start_runs();
    }
    let sibling_id = if replacement { 1001 } else { 1000 };
    let late_id = sibling_id + 1;
    let passed = br#"<testsuite name="core"><testcase name="required"/></testsuite>"#;
    let failed = br#"<testsuite name="core"><testcase name="required"><failure message="required workflow failed"/></testcase></testsuite>"#;
    for (plan, job, artifact) in [
        (&sibling, "test", &ci.full.results),
        (&late, job, artifact),
        (&needed, "test", &ci.full.results),
    ] {
        let contents: &[u8] = if required == Required::Fail && plan.workflow != sibling.workflow {
            failed
        } else {
            passed
        };
        let results = (required != Required::Decisive || plan.workflow != late.workflow)
            .then(|| (artifact.as_str(), vec![("result.xml".into(), contents.to_vec())]));
        github.of_workflow(plan.workflow, &commit, vec![check(job, Outcome::Passed)], results);
    }
    if required == Required::Fail {
        github.of_workflow(
            &ci.fast.workflow,
            &main,
            vec![check("static", Outcome::Passed)],
            Some((&ci.fast.results, vec![("result.xml".into(), passed.to_vec())])),
        );
    }
    if required != Required::NoSibling {
        github.goes_on_from(sibling.workflow, &commit, 0);
    }
    github.goes_on_from(needed.workflow, &commit, usize::from(replacement));
    dispatch(&hub, &sibling, &commit, &sibling.call).await;
    dispatch(&hub, &late, &commit, &late.call).await;
    github.title_run(late_id, "workflow".into());
    github.lists_runners(
        Ok(if required == Required::Offline {
            Vec::new()
        } else {
            vec![super::super::api::Runner {
                name: "runner".into(),
                online: true,
                busy: Some(false),
                labels: vec!["nuc".into()],
            }]
        }),
        None,
    );
    let measuring = Stop::never();
    let turn = if replacement {
        None
    } else {
        hub.host
            .config
            .machines
            .turn("nuc", WorkNumber(2), Duration::from_millis(1), &measuring)
            .await
            .unwrap()
    };
    let stop = Stop::never().check_ci(decide::RunId(1), 2, &kept_dispatch_on(&late, Some(HOSTED)));
    let (began, release) = github.hold_next_run_window();
    let judging = hub.host.judge_full(request, &main, &stop);
    tokio::pin!(judging);
    tokio::select! {
        looked = began => looked.expect("the deadline lookup starts while the required workflow cannot dispatch"),
        result = &mut judging => panic!("the check ended before the deadline lookup: {:?}", result.err()),
    }
    release.send(()).unwrap();
    let original_dispatches = if replacement { 3 } else { 2 };
    if required == Required::NoSibling {
        let failure = judging
            .await
            .err()
            .expect("interrupted placement cannot trigger a second lookup");
        assert!(failure.why.contains("no eligible run"));
        assert_eq!(github.windows_read(), [CLOCK_START - 60_000]);
        assert_eq!(
            github.calls().iter().filter(|&&call| call == "dispatch").count(),
            original_dispatches
        );
        return;
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(2), &mut judging)
            .await
            .is_err()
    );
    let (rechecking, finish_recheck) = github.hold_next_run_window();
    github.title_run(late_id, format!("{workflow} {call} on github"));
    github.finish_workflow(sibling.workflow);
    tokio::select! {
        looked = rechecking => looked.expect("the round is about to pause and rechecks the missing dispatch"),
        result = &mut judging => panic!("the check ended without the final lookup: {:?}", result.err()),
    }
    finish_recheck.send(()).unwrap();
    if required == Required::Decisive {
        let judged = judging.await.unwrap().unwrap();
        assert!(judged.verdict.failed.is_some() && judged.verdict.held.is_none());
        assert!(
            !github
                .asked()
                .iter()
                .any(|asked| { matches!(asked, Asked::Dispatch { workflow, .. } if workflow == needed.workflow) })
        );
    } else if required == Required::Offline {
        let failure = judging
            .await
            .err()
            .expect("a cancelled run cannot be replaced with no runner online");
        assert_eq!(failure.hindrance.unwrap().obstacle, Obstacle::NoRunner);
        assert_eq!(
            github.calls().iter().filter(|&&call| call == "dispatch").count(),
            original_dispatches
        );
    } else {
        let (asking, dispatch_needed) = github.hold_dispatch_on(&commit);
        if !replacement {
            assert!(
                tokio::time::timeout(Duration::from_millis(2), &mut judging)
                    .await
                    .is_err(),
                "a successful first check and sibling cannot pass while the required workflow is unplaced"
            );
        }
        drop(turn);
        tokio::select! {
            sent = asking => sent.expect("the missing workflow is the only additional dispatch"),
            result = &mut judging => panic!("the check ended without the required workflow: {:?}", result.err()),
        }
        dispatch_needed.send(()).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(2), &mut judging)
                .await
                .is_err(),
            "a required workflow's own result is needed"
        );
        assert_eq!(github.going_on(&commit), [late_id + 1]);
        github.finish_workflow(needed.workflow);
        let judgment = judging.await.unwrap().unwrap();
        assert_eq!(
            judgment.verdict.failed.is_some(),
            required == Required::Fail,
            "{:?}",
            judgment.verdict.by
        );
        assert!(judgment.verdict.held.is_none());
        if required != Required::Fail {
            assert_eq!(
                github.calls().iter().filter(|&&call| call == "dispatch").count(),
                original_dispatches + 1
            );
            assert_eq!(github.calls().iter().filter(|&&call| call == "artifact").count(), 3);
            assert!(judgment.runs.iter().any(|run| run.run == late_id + 1));
        }
    }
    assert_eq!(github.windows_read(), [CLOCK_START - 60_000; 2]);
    let original = EarlyRun {
        workflow: workflow.into(),
        call,
    };
    assert_eq!(stop.dispatch_run(&original).unwrap().id, late_id);
}

#[derive(Clone, Copy, PartialEq)]
enum LateReview {
    FlakyFirst,
    Main,
    Search,
}

#[tokio::test(start_paused = true)]
async fn a_flaky_first_check_reuses_the_full_run_confirmed_at_the_final_lookup() {
    late_review_group(LateReview::FlakyFirst).await;
}

#[tokio::test(start_paused = true)]
async fn a_main_comparison_rechecks_a_dispatch_after_waiting_for_its_sibling() {
    late_review_group(LateReview::Main).await;
}

#[tokio::test(start_paused = true)]
async fn a_search_uses_a_decisive_workflow_without_rechecking_a_missing_sibling() {
    late_review_group(LateReview::Search).await;
}

async fn late_review_group(case: LateReview) {
    let hub = recovery_hub(CLOCK_START + 100).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec![HOSTED.into()];
        ci.fast.checks = vec!["static".into()];
        ci.full.runners = vec![HOSTED.into()];
        ci.full.workflows = vec!["ci.yml".into(), "late.yml".into()];
        if case == LateReview::FlakyFirst {
            ci.full.first_checks = vec!["static".into()];
        }
    });
    let github = hub.github();
    let commit = hub.main_on_github();
    let given = hub.host.given_cell().get();
    let ci = given.ci.as_ref().expect("a declaration");
    let run = decide::RunId(1);
    let request = Request {
        work: WorkNumber(1),
        commit: &commit,
        asking: Asking::Round(run, 2),
        again: 0,
        runs: match case {
            LateReview::FlakyFirst => Runs::Own,
            LateReview::Main => Runs::Main,
            LateReview::Search => Runs::Search,
        },
        given: &given,
        lot_input: None,
        reads: None,
    };
    let sibling = plan("ci.yml", &hub.host.call(request, "ci.yml"));
    let late = plan("late.yml", &hub.host.call(request, "late.yml"));
    let passed: &[u8] = br#"<testsuite name="core"><testcase name="check"/></testsuite>"#;
    let failed: &[u8] = br#"<testsuite name="core"><testcase name="check"><failure message="the search found a failure"/></testcase></testsuite>"#;
    github.goes_on_from(sibling.workflow, &commit, 0);
    for workflow in [&sibling, &late] {
        let results = if case == LateReview::Search && workflow.workflow == sibling.workflow {
            failed
        } else {
            passed
        };
        github.of_workflow(
            workflow.workflow,
            &commit,
            vec![check("test", Outcome::Passed)],
            Some((&ci.full.results, vec![("result.xml".into(), results.to_vec())])),
        );
        dispatch(&hub, workflow, &commit, &workflow.call).await;
    }
    github.title_run(1001, "workflow".into());
    let mut kept = kept_dispatch_on(&late, Some(HOSTED));
    let first_call = if case == LateReview::FlakyFirst {
        let first_request = Request {
            runs: Runs::First,
            ..request
        };
        let named = Named {
            checks: ci.full.first_checks.clone(),
            ..Named::default()
        };
        let first = plan(
            &ci.fast.workflow,
            &hub.host
                .fast_call(first_request, &ci.fast.workflow, &Selection::new(&named)),
        );
        github.of_workflow_in_turn(
            first.workflow,
            &commit,
            vec![
                (vec![check("static", Outcome::Failed("red".into()))], None),
                (vec![check("static", Outcome::Passed)], None),
            ],
        );
        dispatch(&hub, &first, &commit, &first.call).await;
        github.title_run(1002, "first checks".into());
        let operation = work::CheckCiOperation::Dispatch {
            workflow: first.workflow.into(),
            call: first.call.clone(),
            commit: Some(commit.clone()),
            discovery_ms: Some(100),
            runner: Some(HOSTED.into()),
            evidence: None,
            prefix_completion: None,
        };
        kept.keep_check_ci(work::CheckCi {
            at: decide::Seq(2),
            run,
            round: 1,
            operation,
        });
        Some(first.call)
    } else {
        None
    };
    let stop = Stop::never().check_ci(run, 2, &kept);
    let (looked, release) = github.hold_next_run_window();
    let judging = async {
        match case {
            LateReview::FlakyFirst => {
                let judged = hub.host.judge_full(request, &commit, &stop).await?.unwrap();
                assert!(judged.verdict.failed.is_none() && judged.verdict.held.is_none());
                assert!(judged.verdict.by.unwrap().contains("/1001"));
            }
            LateReview::Main => {
                let words = hub.host.tool().unwrap().result.as_ref().unwrap();
                let mut seen = Seen::default();
                let (full, _) = hub
                    .host
                    .full_on_main(
                        &ci.full,
                        ci.full.workflows.clone(),
                        request,
                        &commit,
                        words,
                        &mut seen,
                        &stop,
                    )
                    .await?
                    .unwrap();
                assert_eq!(full.ran.iter().map(|one| one.run.id).collect::<Vec<_>>(), [1000, 1001]);
                assert_eq!(seen.workflows.len(), 2);
            }
            LateReview::Search => {
                let judged = hub
                    .host
                    .search_workflows(request, &commit, &ci.full.workflows, &stop)
                    .await?;
                let Some(Searched::Judged(verdict)) = judged else {
                    panic!("the search adopts the decisive result");
                };
                assert!(verdict.failed.is_some());
                assert!(matches!(verdict.part, Some(Part::Workflows(names)) if names == [sibling.workflow]));
            }
        }
        Ok::<(), Failed>(())
    };
    tokio::pin!(judging);
    tokio::select! {
        looked = looked => looked.expect("the original discovery deadline causes a dated lookup"),
        result = &mut judging => panic!("the check ended before the dated lookup: {result:?}"),
    }
    release.send(()).unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(2), &mut judging)
            .await
            .is_err()
    );
    let windows_before = 1 + usize::from(case == LateReview::FlakyFirst);
    if github.windows_read().len() < windows_before {
        let (looked, release) = github.hold_next_run_window();
        tokio::select! {
            looked = tokio::time::timeout(Duration::from_secs(2), looked) =>
                looked.expect("both original dispatches reach their deadlines").unwrap(),
            result = &mut judging => panic!("the check ended before both deadline lookups: {result:?}"),
        }
        release.send(()).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(2), &mut judging)
                .await
                .is_err()
        );
    }
    assert_eq!(github.windows_read(), vec![CLOCK_START - 60_000; windows_before]);
    if case != LateReview::Search {
        github.title_run(1001, format!("late {}", late.call));
    }
    if let Some(call) = first_call {
        github.title_run(1002, format!("first {call}"));
    }
    github.finish_workflow(sibling.workflow);
    judging.await.unwrap();
    let (windows, dispatches) = match case {
        LateReview::FlakyFirst => (4, 4),
        LateReview::Main => (2, 2),
        LateReview::Search => (1, 2),
    };
    assert_eq!(github.windows_read(), vec![CLOCK_START - 60_000; windows]);
    assert_eq!(
        github.calls().iter().filter(|&&call| call == "dispatch").count(),
        dispatches
    );
    assert!(cancelled(&hub).is_empty());
}
