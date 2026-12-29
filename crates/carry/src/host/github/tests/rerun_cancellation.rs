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
            discovery_ms: None,
            runner: runner.map(str::to_string),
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
        lookup_failed: None,
        beside_first: None,
        early: None,
        rerun: None,
        names_no_test: false,
        found_only: false,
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
    let lookup_failed = tokio::sync::watch::Sender::new(false);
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
    assert!(!*lookup_failed.borrow());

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
    let lookup_failed = tokio::sync::watch::Sender::new(false);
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
    assert!(!*lookup_failed.borrow());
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
    let lookup_failed = tokio::sync::watch::Sender::new(false);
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
    assert!(!*lookup_failed.borrow());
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
async fn a_merge_check_recovers_its_dispatch_when_only_the_dated_listing_shows_it() {
    let hub = recovery_hub(CLOCK_START);
    let github = hub.github();
    let commit = hub.main_on_github();
    let mut plan = plan("ci.yml", "4a70decf000041288000000000000001");
    plan.inputs = Inputs::Fixed(vec![
        ("commit".into(), commit.clone()),
        ("call".into(), plan.call.clone()),
    ]);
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
                discovery_ms: Some(100),
                runner: Some(HOSTED.into()),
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
            discovery_ms: Some(100),
            runner: Some("nuc".into()),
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
    let (stop, tell, mut messages) = journal(1, &work::Work::default());
    let (reply, ()) = tokio::join!(
        hub.host.dispatch_check("ci.yml", "old-check", HOSTED, &[], &stop),
        async {
            let (intent, kept) = next_operation(&mut messages).await;
            assert!(matches!(
                intent,
                Dispatch {
                    discovery_ms: Some(60_000),
                    runner: Some(runner), ..
                } if runner == HOSTED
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
