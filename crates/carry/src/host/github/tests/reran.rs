//! The check before a merge on the GitHub host where a full workflow ended with a job red that nothing explains: one that
//! ended without judging the code, or that failed with no failed test of its own, is no check the fast workflow runs by
//! name, and does not sum up other red jobs. The workflow is then run again on the same commit, once, as soon as its own
//! run has ended, and the run again is judged in place of the first: a job that passes there is said maybe flaky, and one
//! that does not pass fails the commit, unless it fails on main's head as well, where it is run once for each head. Where
//! the job red is the one that sums up the others and every other job passed or was skipped, only that job is run again,
//! in its own run, and the run is read at its next attempt. Each test here runs in well under a second alone, a
//! repository on disk and GitHub in memory, and is the only one that holds its outcome to the runs of a workflow asked
//! for again.

use super::fake::Turn;
use super::red::{CI, ci_runs, file, head_and_main, runs};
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

#[tokio::test]
async fn an_adopted_summary_failure_starts_a_fresh_workflow() {
    check_adopted_summary(Some(1), true, SavedRerun::None, Replacement::First).await;
}

#[tokio::test]
async fn a_stable_later_attempt_cannot_supply_the_archive_of_an_adopted_run() {
    check_adopted_summary(Some(2), true, SavedRerun::Accepted, Replacement::First).await;
}

#[tokio::test]
async fn an_adopted_intent_with_no_receipt_discovers_its_original_run() {
    check_adopted_summary(None, false, SavedRerun::None, Replacement::First).await;
}

#[tokio::test]
async fn a_summary_replacement_is_redispatched_if_it_advances_beyond_attempt_one() {
    for replacement in [Replacement::StartedAgain, Replacement::AdvancesDuringDownload] {
        check_adopted_summary(Some(1), true, SavedRerun::None, replacement).await;
    }
}

#[tokio::test]
async fn a_summary_replacement_without_an_attempt_is_left_for_recovery() {
    check_adopted_summary(Some(1), true, SavedRerun::None, Replacement::UnknownAttempt).await;
}

#[tokio::test]
async fn a_summary_replacement_stops_after_two_later_attempts_even_after_restart() {
    check_adopted_summary(Some(1), true, SavedRerun::None, Replacement::BothAdvance).await;
}

#[tokio::test]
async fn a_visible_later_attempt_after_an_unconfirmed_rerun_requires_a_fresh_dispatch() {
    check_adopted_summary(Some(2), true, SavedRerun::Intent, Replacement::First).await;
}

#[tokio::test]
async fn an_old_cancelled_attempt_does_not_replace_an_acknowledged_rerun() {
    check_adopted_summary(Some(1), true, SavedRerun::AcceptedButNotVisible, Replacement::First).await;
}

#[tokio::test]
async fn a_formal_check_rejects_a_different_saved_workflow_source() {
    check_adopted_evidence(OldEvidence::DifferentSource).await;
}

#[tokio::test]
async fn a_formal_check_rejects_a_first_role_for_a_full_workflow() {
    check_adopted_evidence(OldEvidence::FirstRole).await;
}

#[tokio::test]
async fn a_formal_check_rejects_an_omitted_effective_input() {
    check_adopted_evidence(OldEvidence::ExtraInput).await;
}

#[tokio::test]
async fn a_formal_check_revalidates_a_legacy_dispatch() {
    check_adopted_evidence(OldEvidence::Legacy).await;
}

#[tokio::test]
async fn a_formal_check_rejects_a_different_workflow_source_reported_by_github() {
    check_adopted_evidence(OldEvidence::ReportedSource(Some("another-source"))).await;
}

#[tokio::test]
async fn a_formal_check_rejects_an_absent_workflow_source_reported_by_github() {
    check_adopted_evidence(OldEvidence::ReportedSource(None)).await;
}

async fn check_adopted_evidence(evidence: OldEvidence) {
    judge_adopted(None, true, SavedRerun::None, Replacement::First, evidence).await;
}

#[tokio::test]
async fn a_released_check_dispatches_only_the_unrequested_seventh_workflow() {
    use super::super::api::{DispatchInputs, DispatchReceipt as Reply};
    use super::super::fast::{Request, Runs};
    use work::{CheckCi, CheckCiDispatch, CheckCiOperation::*, CheckCiPlace, CheckCiRequest, CheckCiRun};

    let workflows = [
        "fast.yml",
        "gate.yml",
        "io-hosts.yml",
        "sanitizers.yml",
        "proof.yml",
        "map-sanitizers.yml",
        "design-readiness.yml",
    ];
    let hub = Hub::new().with(|config| {
        let full = &mut config.ci.as_mut().unwrap().full;
        full.first_checks = vec!["lint".into()];
        full.workflows = workflows[1..].iter().map(|workflow| (*workflow).into()).collect();
    });
    let main = hub.main_on_github();
    hub.green(&main);
    hub.github().return_dispatch_details();
    let old = RunId(129);
    let new = RunId(131);
    let mut kept = work::Work::default();
    let mut record = |run, operation| {
        let at = kept.tick();
        kept.keep_check_ci(CheckCi {
            at,
            run,
            round: 1,
            operation,
        });
        CheckCiPlace { run, at }
    };
    let basis = record(
        old,
        Basis(work::CheckCiBasis {
            main: main.clone(),
            members: vec![work::CheckCiMember {
                work: WORK.0,
                run: old,
                date_run: old,
                head: main.clone(),
                commit: main.clone(),
            }],
        }),
    );
    let mut operations = Vec::new();
    let mut original = Vec::new();
    for (at, workflow) in workflows[..6].iter().copied().enumerate() {
        let mut inputs = vec![
            ("commit".into(), main.clone()),
            ("call".into(), workflow.into()),
            ("runner".into(), "github".into()),
        ];
        if at == 0 {
            inputs.extend([("tests".into(), String::new()), ("checks".into(), r#"["lint"]"#.into())]);
        }
        let sent = DispatchInputs::new(&inputs);
        let input_digest = sent.digest().unwrap();
        let Reply::Run(id) = hub
            .github()
            .dispatch_request(workflow, "main", sent, true)
            .await
            .unwrap()
        else {
            panic!("the host returns each run's ID")
        };
        operations.push(record(
            old,
            Dispatch {
                workflow: workflow.into(),
                call: workflow.into(),
                commit: Some(main.clone()),
                discovery_ms: Some(100),
                runner: Some("github".into()),
                prefix_completion: None,
                evidence: Some(CheckCiDispatch {
                    repository: "o/r".into(),
                    reference: "main".into(),
                    input_digest,
                    request: Some(CheckCiRequest {
                        source: main.clone(),
                        call: workflow.into(),
                        role: if at == 0 {
                            work::Source::First
                        } else {
                            work::Source::Full
                        },
                        again: 0,
                        inputs_without_call: None,
                    }),
                }),
            },
        ));
        operations.push(record(
            old,
            DispatchReceipt {
                workflow: workflow.into(),
                call: workflow.into(),
                run: CheckCiRun {
                    repository: "o/r".into(),
                    id,
                },
            },
        ));
        original.push(id);
    }
    record(new, Adopt { basis, operations });
    let mut stop = Stop::never().check_ci(new, 1, &kept);
    stop.set_check_source(&main);
    let given = hub.host.given_cell().get();
    let request = Request {
        work: WORK,
        commit: &main,
        asking: Asking::Round(new, 1),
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
        judgment.runs.iter().take(5).map(|run| run.run).collect::<Vec<_>>(),
        original[1..]
    );
    assert!(hub.github().jobs_requested_at().iter().any(|at| at.id == original[0]));
    let asked: Vec<_> = hub
        .dispatched()
        .into_iter()
        .map(|asked| match asked {
            Asked::Dispatch { workflow, .. } => workflow,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(asked, workflows);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SavedRerun {
    None,
    Intent,
    Accepted,
    AcceptedButNotVisible,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Replacement {
    First,
    StartedAgain,
    AdvancesDuringDownload,
    UnknownAttempt,
    BothAdvance,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OldEvidence {
    Matching,
    DifferentSource,
    FirstRole,
    ExtraInput,
    Legacy,
    ReportedSource(Option<&'static str>),
}

async fn check_adopted_summary(
    original_attempt: Option<u64>,
    with_receipt: bool,
    rerun: SavedRerun,
    replacement: Replacement,
) {
    judge_adopted(
        original_attempt,
        with_receipt,
        rerun,
        replacement,
        OldEvidence::Matching,
    )
    .await;
}

async fn judge_adopted(
    original_attempt: Option<u64>,
    with_receipt: bool,
    rerun: SavedRerun,
    replacement: Replacement,
    evidence: OldEvidence,
) {
    use super::super::api::{DispatchInputs, DispatchReceipt as Reply};
    use super::super::fast::{Request, Runs};
    use work::{
        CheckCi, CheckCiBasis, CheckCiDispatch, CheckCiMember, CheckCiOperation::*, CheckCiPlace, CheckCiRequest,
        CheckCiRun, Moment, Time,
    };

    let hub = Hub::new();
    hub.with_workflow(&format!("{CI}    steps:\n      - run: upload-the-archive\n"));
    let main = hub.main_on_github();
    let github = hub.github();
    let jobs = if original_attempt == Some(1) {
        vec![check("check", red())]
    } else {
        Vec::new()
    };
    github.of_workflow_in_turn("ci.yml", &main, vec![ci_run(jobs), ci_run(Vec::new())]);
    if let Some(attempt) = original_attempt {
        github.attempt_of("ci.yml", 0, Some(attempt));
    }
    if matches!(replacement, Replacement::StartedAgain | Replacement::BothAdvance) {
        github.attempt_of("ci.yml", 1, Some(2));
    }
    if replacement == Replacement::BothAdvance {
        github.attempt_of("ci.yml", 2, Some(2));
    }
    if replacement == Replacement::UnknownAttempt {
        github.attempt_of("ci.yml", 1, None);
    }
    if rerun == SavedRerun::AcceptedButNotVisible {
        github.runs_go_on();
    }
    github.return_dispatch_details();
    let mut inputs = vec![
        ("commit".into(), main.clone()),
        ("call".into(), "original-check".into()),
        ("runner".into(), "github".into()),
    ];
    if evidence == OldEvidence::ExtraInput {
        inputs.push(("test_stop".into(), "20".into()));
    }
    let sent = DispatchInputs::new(&inputs);
    let input_digest = sent.digest().unwrap();
    let Reply::Run(id) = github.dispatch_request("ci.yml", "main", sent, true).await.unwrap() else {
        panic!("the scripted host has a run ID")
    };
    if let OldEvidence::ReportedSource(source) = evidence {
        github.run_source(id, source);
    }
    if rerun == SavedRerun::AcceptedButNotVisible {
        github.cancel_runs();
    }
    if replacement == Replacement::AdvancesDuringDownload {
        github.rerun_during_artifact(id + 1);
    }

    let mut kept = work::Work::default();
    let old = RunId(1);
    let new = RunId(2);
    let mut record = |run, operation| {
        let at = kept.tick();
        kept.moments.push(Moment {
            from: at,
            at: Time(fake::CLOCK_START),
            launch: None,
            applied: None,
        });
        let operation = serde_json::from_slice(&serde_json::to_vec(&operation).unwrap()).unwrap();
        kept.keep_check_ci(CheckCi {
            at,
            run,
            round: 1,
            operation,
        });
        CheckCiPlace { run, at }
    };
    let basis = record(
        old,
        Basis(CheckCiBasis {
            main: main.clone(),
            members: vec![CheckCiMember {
                work: WORK.0,
                run: old,
                date_run: old,
                head: main.clone(),
                commit: main.clone(),
            }],
        }),
    );
    let intent = record(
        old,
        Dispatch {
            workflow: "ci.yml".into(),
            call: "original-check".into(),
            commit: Some(main.clone()),
            discovery_ms: Some(100),
            runner: Some("github".into()),
            prefix_completion: None,
            evidence: (evidence != OldEvidence::Legacy).then(|| CheckCiDispatch {
                repository: "o/r".into(),
                reference: "main".into(),
                input_digest,
                request: Some(CheckCiRequest {
                    source: if evidence == OldEvidence::DifferentSource {
                        "another-source".into()
                    } else {
                        main.clone()
                    },
                    call: "original-check".into(),
                    role: if evidence == OldEvidence::FirstRole {
                        work::Source::First
                    } else {
                        work::Source::Full
                    },
                    again: 0,
                    inputs_without_call: None,
                }),
            }),
        },
    );
    let mut operations = vec![intent];
    if with_receipt {
        operations.push(record(
            old,
            DispatchReceipt {
                workflow: "ci.yml".into(),
                call: "original-check".into(),
                run: CheckCiRun {
                    repository: "o/r".into(),
                    id,
                },
            },
        ));
    }
    if rerun != SavedRerun::None {
        operations.push(record(old, Rerun { id, attempt: 2 }));
    }
    if matches!(rerun, SavedRerun::Accepted | SavedRerun::AcceptedButNotVisible) {
        operations.push(record(old, RerunAccepted { id, attempt: 2 }));
    }
    record(new, Adopt { basis, operations });
    let given = hub.host.given_cell().get();
    let request = Request {
        work: WORK,
        commit: &main,
        asking: Asking::Round(new, 1),
        again: 0,
        runs: Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let mut judge = async |round| {
        let (to, mut journal) = tokio::sync::mpsc::unbounded_channel();
        let hosting = service::RoundReply::new(WORK, new, to).hosting();
        let mut stop = Stop::never().hosting(hosting).check_ci(new, round, &kept);
        stop.set_check_source(&main);
        let request = Request {
            asking: Asking::Round(new, round),
            ..request
        };
        let judgment = hub.host.judge_part(request, &main, &Part::Whole, &stop);
        tokio::pin!(judgment);
        loop {
            tokio::select! {
                judgment = &mut judgment => break judgment,
                message = journal.recv() => match message.expect("the check owns its journal") {
                    service::Message::HappenedAndKept { event: engine::Event::CheckCi { run, round, operation }, kept: reply, .. } => {
                        let operation = serde_json::from_slice(&serde_json::to_vec(&operation).unwrap()).unwrap();
                        let at = kept.tick();
                        kept.keep_check_ci(CheckCi { at, run, round, operation });
                        reply.send(true).unwrap();
                    }
                    service::Message::Happened { event: engine::Event::Timed { .. }, .. } | service::Message::Machine { .. } => {}
                    _ => panic!("unexpected message from the check"),
                }
            }
        }
    };
    let judgment = judge(1).await;
    if rerun == SavedRerun::AcceptedButNotVisible {
        let failure = judgment.err().expect("the acknowledged rerun has yet to appear");
        assert_eq!(failure.kind, Some(decide::run::Failure::Passing));
        assert!(failure.why.contains("attempt 2"), "{failure:?}");
        assert_eq!(calls_of(&hub).len(), 1);
        return;
    }
    if replacement == Replacement::BothAdvance {
        let after_restart = judge(2).await;
        assert_eq!(
            calls_of(&hub).len(),
            3,
            "the two replacements exhaust the check's budget"
        );
        for result in [judgment, after_restart] {
            let failed = result.err().expect("the formal check cannot verify either replacement");
            assert!(failed.why.contains("Automatic replacement has stopped"), "{failed:?}");
        }
        assert!(github.reruns_asked().is_empty());
        return;
    }
    if replacement == Replacement::UnknownAttempt {
        let failure = judgment.err().expect("the replacement's attempt is unknown");
        assert!(failure.why.contains("attempt 1"), "{failure:?}");
        assert_eq!(calls_of(&hub).len(), 2);
        assert!(github.reruns_asked().is_empty());
        return;
    }
    if replacement != Replacement::First {
        let reads = github.jobs_requested_at();
        assert_eq!(
            reads.iter().any(|read| read.id == id + 1 && read.attempt == Some(1)),
            replacement == Replacement::AdvancesDuringDownload
        );
        let first = judgment.unwrap().unwrap();
        assert!(first.verdict.failed.is_none());
        assert_eq!(first.runs[0].run, id + 2);
        let after_reload = judge(2).await.unwrap().unwrap();
        assert!(after_reload.verdict.failed.is_none());
        assert_eq!(
            (after_reload.runs[0].run, after_reload.runs[0].attempt),
            (id + 2, Some(1))
        );
        let calls = calls_of(&hub);
        assert_eq!(calls.len(), 3);
        assert_ne!(calls[1], calls[2]);
        assert!(github.reruns_asked().is_empty());
        return;
    }
    let judgment = judgment.unwrap().unwrap();
    let verdict = judgment.verdict;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(calls_of(&hub).len(), if with_receipt { 2 } else { 1 });
    if evidence != OldEvidence::Matching {
        assert!(
            !github.jobs_requested_at().iter().any(|read| read.id == id),
            "the mismatching run cannot contribute jobs"
        );
    }
    assert!(github.reruns_asked().is_empty());
    let expected = if with_receipt { id + 1 } else { id };
    assert_eq!(
        judgment
            .runs
            .iter()
            .map(|run| (run.run, run.attempt))
            .collect::<Vec<_>>(),
        [(expected, Some(1))]
    );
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
         step `Build the page`, with no failed test of its own, and passed when the check ran it again on that \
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
             with no failed test of its own, and passed when the check ran it again on that commit \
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
        ("fast.yml", head.as_str(), "tools::tests::b\n", ""),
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
    let hub = Hub::new().with(super::lots::with_manifest);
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
    super::lots::assert_manifest_inputs(&hub, std::slice::from_ref(&head));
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
            .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop),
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
    assert_eq!(
        hub.github().reruns_asked(),
        Vec::<u64>::new(),
        "{flaky}: no job is run again in its run"
    );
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

/// The full workflow `ci.yml` on the commit, in each of its runs: every job passed but `docs`, which failed with no
/// failed test of its own, the results read.
fn docs_red(hub: &Hub, commit: &str) {
    let jobs = ci_jobs(vec![check("docs", red())]);
    hub.github()
        .of_workflow("ci.yml", commit, jobs, Some(("test-results", ci_results())));
}

/// How many runs of each workflow on each commit GitHub was asked for.
fn counted(hub: &Hub) -> std::collections::BTreeMap<(String, String), usize> {
    let mut counted = std::collections::BTreeMap::new();
    for (workflow, commit, ..) in runs(hub) {
        *counted.entry((workflow, commit)).or_insert(0) += 1;
    }
    counted
}

/// The key of the runs of a workflow on a commit in [`counted`].
fn key(workflow: &str, commit: &str) -> (String, String) {
    (workflow.to_string(), commit.to_string())
}

// A full workflow red again with nothing of its own to explain it is run on main's head, before any search, and run
// again there by the same rule: where it fails there too, the commit is held and not failed. Before, the commit failed
// at once and nothing ran on main. Fails where a workflow main fails as well sends the work back.
#[tokio::test]
async fn a_workflow_red_again_with_nothing_to_explain_it_and_red_on_main_holds_the_commit() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    docs_red(&hub, &head);
    docs_red(&hub, &main);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.part), (&None, &None), "{verdict:?}");
    let held = verdict.held.expect("held: main fails the workflow as well");
    let says = format!(
        "These workflows did not pass on the commit only by jobs nothing of their own explains, did not pass again \
         when run again, and did not pass on the head of main, {main}, either: `ci.yml`."
    );
    assert!(held.starts_with(&says), "{held}");
    let both = std::collections::BTreeMap::from([(key("ci.yml", &head), 2), (key("ci.yml", &main), 2)]);
    assert_eq!(counted(&hub), both, "twice on the commit and twice on main's head");
}

// In a lot of three, the last commit held by a workflow that main fails as well holds the lot as a lot of one is held,
// and no commit before the last is judged. Fails where the search goes on past a red of main.
#[tokio::test]
async fn a_lot_whose_last_commit_is_held_by_a_workflow_red_on_main_judges_no_commit_before_it() {
    let hub = Hub::new();
    let first = hub.committed().await;
    let place = hub.place();
    let commits = [
        first,
        commit(&place.dir, "two.txt", "Two.\n"),
        commit(&place.dir, "three.txt", "Three.\n"),
    ];
    let main = hub.main_on_github();
    docs_red(&hub, &commits[2]);
    docs_red(&hub, &main);
    let judged = super::lots::lot_judged(&hub, &commits, hub.round()).await;
    assert!(judged.last.held.is_some() && judged.last.failed.is_none(), "{judged:?}");
    assert_eq!(
        (judged.red, judged.steps),
        (None, 0),
        "no commit before the last is judged"
    );
    let both = std::collections::BTreeMap::from([(key("ci.yml", &commits[2]), 2), (key("ci.yml", &main), 2)]);
    assert_eq!(counted(&hub), both);
}

// Where main's head passes the workflow, the commit fails, the part of the check that failed it being that workflow, and
// the run on main is said. Fails where a workflow main passes holds the work.
#[tokio::test]
async fn a_workflow_red_again_with_nothing_to_explain_it_and_green_on_main_fails_the_commit_by_it() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    docs_red(&hub, &head);
    (hub.github()).of_workflow(
        "ci.yml",
        &main,
        ci_jobs(Vec::new()),
        Some(("test-results", ci_results())),
    );
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.held, None, "{verdict:?}");
    assert_eq!(verdict.part, Some(Part::Workflows(vec!["ci.yml".to_string()])));
    let failed = verdict.failed.expect("failed: main passes the workflow");
    assert!(
        failed.contains(&format!("What failed was run on the head of main, {main}:")),
        "{failed}"
    );
    let both = std::collections::BTreeMap::from([(key("ci.yml", &head), 2), (key("ci.yml", &main), 1)]);
    assert_eq!(counted(&hub), both);
}

// Beside a workflow red by a failed test of its own, a workflow red again by nothing of its own is run on main's head
// and, failing there, is left out of what fails the commit, which the first workflow alone fails; the failed test is
// not run again. Fails where a workflow red by its own test is held by main, or where main's red holds a commit that
// another workflow fails.
#[tokio::test]
async fn beside_a_workflow_red_by_its_own_test_one_red_on_main_is_left_out_of_what_fails_the_commit() {
    let hub = Hub::new().with(super::again::two_full);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), check("test", red())],
        Some(("test-results", fast::junit())),
    );
    for commit in [&head, &main] {
        hub.github().of_workflow(
            "slow.yml",
            commit,
            vec![check("proof", red())],
            Some(("test-results", fast::junit_green())),
        );
    }
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.held, None, "{verdict:?}");
    assert_eq!(verdict.part, Some(Part::Workflows(vec!["ci.yml".to_string()])));
    let failed = verdict.failed.expect("failed by ci.yml");
    assert!(
        failed.ends_with(&format!(
            "and did not pass on the head of main, {main}, either: `slow.yml`."
        )),
        "{failed}"
    );
    let ran = std::collections::BTreeMap::from([
        (key("ci.yml", &head), 1),
        (key("slow.yml", &head), 2),
        (key("slow.yml", &main), 2),
    ]);
    assert_eq!(
        counted(&hub),
        ran,
        "only slow.yml on main's head, and no test run again"
    );
}

/// The verdict on a commit whose full workflow `ci.yml` failed its job of the tests with a unit not built, the job's
/// file holding these suites, main failing the workflow too: it fails, by `ci.yml`, and nothing is run on main's head.
/// The workflow is run on the commit as many times as `runs` says.
async fn a_unit_not_built_runs_nothing_on_main(suites: &str, runs: usize) {
    let hub = Hub::new();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let xml = format!("<testsuites>{suites}</testsuites>");
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), check("test", red())],
        Some(("test-results", vec![file("test", &xml)])),
    );
    docs_red(&hub, &main);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.held, None, "{verdict:?}");
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(verdict.part, Some(Part::Workflows(vec!["ci.yml".to_string()])));
    let ran = std::collections::BTreeMap::from([(key("ci.yml", &head), runs)]);
    assert_eq!(counted(&hub), ran, "nothing on main's head");
}

/// A suite of results of a unit that was not built.
const UNBUILT: &str = r#"<testsuite name="db::rounds"><error message="build failed"/></testsuite>"#;

// A workflow with a unit not built, whose red job failed a test of its own, is not run again and never run on main,
// whatever main makes of it. Fails where a workflow that did not build its own code is held by main.
#[tokio::test]
async fn a_workflow_that_did_not_build_a_unit_and_failed_a_test_is_not_run_on_main() {
    let failed = r#"<testsuite name="carry"><testcase name="tools::tests::b"><failure/></testcase></testsuite>"#;
    a_unit_not_built_runs_nothing_on_main(&format!("{failed}{UNBUILT}"), 1).await;
}

// A workflow with a unit not built and no failed test is run again, as nothing of its own explains its red, and, red
// again, still never run on main. Fails where a workflow that did not build its own code is held by main.
#[tokio::test]
async fn a_workflow_that_did_not_build_a_unit_and_failed_no_test_is_run_again_but_not_on_main() {
    a_unit_not_built_runs_nothing_on_main(UNBUILT, 2).await;
}

// A workflow is run on main's head once for every check that waits on that head: a second check of the same head reads
// what the first found there and runs nothing on main. Fails where the run on main's head is asked for again.
#[tokio::test]
async fn a_second_check_of_a_head_reads_the_workflow_there_from_the_first() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    docs_red(&hub, &head);
    (hub.github()).of_workflow(
        "ci.yml",
        &main,
        ci_jobs(Vec::new()),
        Some(("test-results", ci_results())),
    );
    for round in [hub.round(), hub.round()] {
        let verdict = hub.verdict_of(&head, round).await.expect("judged");
        assert!(verdict.failed.is_some(), "{verdict:?}");
    }
    let ran = std::collections::BTreeMap::from([(key("ci.yml", &head), 4), (key("ci.yml", &main), 1)]);
    assert_eq!(counted(&hub), ran, "main's head is run once");
}

// A check whose records know the workflow fails on main's head already reads that, is held, and runs nothing on main.
// Fails where what the records know of the head is run there again.
#[tokio::test]
async fn what_the_records_know_of_a_workflow_on_mains_head_is_not_run_there_again() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    docs_red(&hub, &head);
    let known = driver::red_main::Known {
        head: main.clone(),
        workflows: [("ci.yml".to_string(), false)].into(),
        ..driver::red_main::Known::default()
    };
    let place = hub.place();
    let verdict = (hub.host)
        .verdict_at(
            &branch(&place),
            &head,
            &main,
            hub.round(),
            &Mutex::new(()),
            &mut Stop::never().known_on_main(vec![known]),
        )
        .await
        .map_err(String::from)
        .expect("the check judges")
        .expect("judged");
    assert!(verdict.held.is_some() && verdict.failed.is_none(), "{verdict:?}");
    let ran = std::collections::BTreeMap::from([(key("ci.yml", &head), 2)]);
    assert_eq!(counted(&hub), ran, "nothing on main's head");
}

/// The first run of `ci.yml` in which the job that sums the others up, `sum`, is the only job that did not pass, the
/// others passed or, for `docs`, were skipped where `skipped` says so, and that uploaded nothing, as a run whose summing
/// job never merged its results does.
fn sum_alone_red(sum: Check, skipped: bool) -> Turn<'static> {
    let mut jobs = vec![sum];
    if skipped {
        jobs.push(check("docs", Outcome::Skipped));
    }
    (ci_jobs(jobs), None)
}

/// The words the check says a job maybe flaky in, the job `check` of `ci.yml` having been run again in its own run
/// (1000), with `step` its failed step, as the check says it.
fn flaky_in_its_run(head: &str, step: &str) -> String {
    format!(
        "The job `check` of `ci.yml` did not pass on the commit {head} \
         (https://github.example/actions/runs/1000/attempts/1){step}, with no failed test of its own, and passed when \
         the check ran it again on that commit (https://github.example/actions/runs/1000/attempts/2): it may be flaky."
    )
}

/// The job `sum` that sums the others up is the only one that did not pass (`docs` skipped where `skipped` says so): it
/// is run again in its own run and the workflow is not, and the commit passes, the job said maybe flaky, as `step` says
/// its failed step, with the links of its two attempts.
async fn sum_alone_is_run_again_in_its_run(sum: Check, skipped: bool, step: &str) {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let id = sum.id;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![sum_alone_red(sum, skipped)]);
    hub.github().after_rerun("ci.yml", &head, vec![ci_run(Vec::new())]);
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    // Both attempts are kept as readings of their own, of the same run, the first as asked for and the next as run again.
    let full: Vec<(u32, Option<u64>)> = (readings.iter())
        .filter(|reading| reading.source == work::Source::Full)
        .map(|reading| (reading.again, reading.run))
        .collect();
    assert_eq!(
        full,
        [(0, Some(1000)), (1, Some(1000))],
        "the two attempts are two readings"
    );
    let flaky = flaky_in_its_run(&head, step);
    assert!(verdict.notes.contains(&flaky), "{:?}", verdict.notes);
    assert_eq!(verdict.observations, [flaky]);
    assert_eq!(runs(&hub), ci_runs(&head, 1), "the workflow is asked for once");
    assert_eq!(hub.github().reruns_asked(), [id], "the one job was run again");
    let by = verdict.by.expect("the run judged is said");
    assert!(
        by.contains("actions/runs/1000") && !by.contains("actions/runs/1001"),
        "{by}"
    );
}

// The job that sums the others up is the only one that did not pass, as it is where it was cancelled, each other job
// passed or was skipped: it is run again in its own run and the workflow is not, and the commit passes where it passes
// there, the job said maybe flaky with the links of its two attempts. Before, the whole workflow was run again for it,
// which took a full run for a job of seconds. Reference: the job `check` of the project's own `ci.yml`, as `CI` here
// writes it.
#[tokio::test]
async fn the_job_that_sums_the_others_up_red_alone_is_run_again_in_its_own_run_and_the_workflow_is_not() {
    let cancelled = Check {
        failed_step: Some("Merge the results".to_string()),
        ..check("check", Outcome::Broken("cancelled".into()))
    };
    sum_alone_is_run_again_in_its_run(cancelled, true, " at the step `Merge the results`").await;
}

// The same where the job timed out, and so failed, with no job skipped.
#[tokio::test]
async fn the_job_that_sums_the_others_up_timed_out_alone_is_run_again_in_its_own_run_and_the_workflow_is_not() {
    sum_alone_is_run_again_in_its_run(check("check", Outcome::Failed("timed_out".into())), false, "").await;
}

// GitHub shows the next attempt some looks after the job is asked to run again, the attempt before, complete, till then:
// that run is not taken as ended, so the commit is judged by the attempt the job was run again in and not by the
// attempt before, in which the job that sums the others up is red. Fails where the run is taken as ended at the first
// look: the attempt before is then judged as the run again, and the commit fails.
#[tokio::test]
async fn a_run_that_still_shows_the_attempt_before_is_not_taken_as_the_job_run_again() {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let sum = check("check", Outcome::Broken("cancelled".into()));
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![sum_alone_red(sum, false)]);
    hub.github().after_rerun("ci.yml", &head, vec![ci_run(Vec::new())]);
    hub.github().rerun_shows_after(3);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(verdict.observations, [flaky_in_its_run(&head, "")]);
    assert_eq!(hub.github().reruns_asked().len(), 1);
}

/// The failure of the commit where the job that sums the others up is red in both attempts of its run, as the check says
/// it after what the full workflows found.
fn red_in_both_attempts(head: &str) -> String {
    format!(
        "`check` of `ci.yml` did not pass on the commit {head} with no failed test of its own \
         (https://github.example/actions/runs/1000/attempts/1), and did not pass when run again, once \
         (https://github.example/actions/runs/1000/attempts/2)."
    )
}

// The run is read at its second attempt with the job that sums the others up red alone, as it is by a round tried again
// after the job was asked to run again: the job is not run again once more, and the commit fails as it does where the
// check itself read both attempts, the workflow being read on main's head as well. Fails where a run of a later attempt
// is read as a first one: the workflow is then run again, and a third run is asked for.
#[tokio::test]
async fn a_run_read_at_a_later_attempt_with_the_summing_job_red_alone_fails_and_is_not_run_again() {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let sum = check("check", Outcome::Broken("cancelled".into()));
    // The results of the run are readable, so that what the run on main's head says of the workflow is read as it is.
    let jobs = (ci_jobs(vec![sum]), Some(("test-results", ci_results())));
    hub.github().of_workflow_in_turn("ci.yml", &head, vec![jobs]);
    hub.github().attempt_of("ci.yml", 0, Some(2));
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict
        .failed
        .expect("failed: the job is red in the attempt it was run again in");
    assert!(failed.contains(&red_in_both_attempts(&head)), "{failed}");
    let main = hub.main_on_github();
    assert_eq!(
        runs(&hub),
        head_and_main(&head, &main),
        "no run again, then main's head"
    );
    assert_eq!(hub.github().reruns_asked(), Vec::<u64>::new());
}

// GitHub refuses to run the job again because the run is going on again already, as it may where the engine's own ask
// was taken before its answer was lost: the run is looked at once more, shows its next attempt, and is waited for as if
// the ask had been taken. Fails where the refusal ends the round.
#[tokio::test]
async fn a_refused_rerun_of_a_run_that_shows_its_next_attempt_is_followed() {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let sum = check("check", Outcome::Broken("cancelled".into()));
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![sum_alone_red(sum, false)]);
    hub.github().after_rerun("ci.yml", &head, vec![ci_run(Vec::new())]);
    hub.github().refuse_rerun("HTTP 403: the run is going on again", true);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(verdict.observations, [flaky_in_its_run(&head, "")]);
    assert_eq!(hub.github().reruns_asked().len(), 1);
}

// GitHub refuses to run the job again and the run shows no next attempt: the round fails with GitHub's words, and the
// commit is not passed on what the run showed. Fails where the refusal is taken for a run again and the commit is judged.
#[tokio::test]
async fn a_rerun_github_refuses_fails_the_round_with_its_words() {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let sum = check("check", Outcome::Broken("cancelled".into()));
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![sum_alone_red(sum, false)]);
    hub.github()
        .refuse_rerun("HTTP 403: Resource not accessible by integration", false);
    let failed = hub
        .judged(&head, hub.round())
        .await
        .expect_err("the refusal fails the round");
    assert!(failed.contains("Resource not accessible by integration"), "{failed}");
    assert!(failed.contains("ci.yml"), "{failed}");
    assert_eq!(runs(&hub), ci_runs(&head, 1), "the workflow is not asked for again");
}

/// The round ends in a fault of GitHub's on a look at the runs after the job was asked to run again, and is tried again:
/// where the job `passes` in the attempt it was run again in, the commit passes; where it does not, the commit fails as
/// where the check read both attempts. The job is asked for once.
async fn a_round_cut_short_after_the_job_was_run_again(passes: bool) {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let sum = check("check", Outcome::Broken("cancelled".into()));
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![sum_alone_red(sum.clone(), false)]);
    let again = match passes {
        true => ci_run(Vec::new()),
        false => sum_alone_red(sum.clone(), false),
    };
    hub.github().after_rerun("ci.yml", &head, vec![again]);
    hub.github().refuse_runs_after_a_rerun("HTTP 503: GitHub is down");
    let round = hub.round();
    let failed = hub.judged(&head, round).await.expect_err("the fault ends the round");
    assert!(failed.contains("GitHub is down"), "{failed}");
    hub.github().allow_runs();
    let verdict = hub
        .judged(&head, super::again::next_round(round))
        .await
        .unwrap()
        .expect("judged");
    assert_eq!(hub.github().reruns_asked(), [sum.id], "the job is asked for once");
    match passes {
        true => assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}"),
        false => {
            let failed = verdict.failed.expect("failed: the job is red in its second attempt");
            assert!(failed.ends_with(&red_in_both_attempts(&head)), "{failed}");
        }
    }
}

// The round is tried again once the fault is over: the run shows the attempt the job was run again in, so it is judged by
// that and the job is not asked for once more, and the commit passes where the job passed in that attempt. Fails where
// the tried round asks to run the job again, or fails where the job passed.
#[tokio::test]
async fn a_round_tried_again_after_the_job_was_run_again_judges_the_attempt_it_passed_in() {
    a_round_cut_short_after_the_job_was_run_again(true).await;
}

// The same where the job did not pass in that attempt: the commit fails as where the check read both attempts, and the
// job is not asked for a third time.
#[tokio::test]
async fn a_round_tried_again_after_the_job_was_run_again_fails_by_the_attempt_it_failed_in() {
    a_round_cut_short_after_the_job_was_run_again(false).await;
}

// The round is cut short after the job was asked to run again, and when it is tried again the run still shows the attempt
// before, as GitHub may for a while: the job is asked a second time, GitHub refuses it as the run is going on again, and
// the next look shows the next attempt, which is judged. The commit is judged as where the round was not cut short, and
// the job was asked for twice. Fails where the tried round takes the refusal for a fault of the round, or does not look
// at the run once more after it.
#[tokio::test]
async fn a_round_tried_again_that_still_reads_the_attempt_before_asks_again_and_follows_the_refusal() {
    let hub = Hub::new();
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let sum = check("check", Outcome::Broken("cancelled".into()));
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![sum_alone_red(sum.clone(), false)]);
    hub.github().after_rerun("ci.yml", &head, vec![ci_run(Vec::new())]);
    hub.github().rerun_shows_after(usize::MAX);
    hub.github().refuse_runs_after_a_rerun("HTTP 503: GitHub is down");
    let round = hub.round();
    let failed = hub.judged(&head, round).await.expect_err("the fault ends the round");
    assert!(failed.contains("GitHub is down"), "{failed}");
    hub.github().allow_runs();
    let verdict = hub
        .judged(&head, super::again::next_round(round))
        .await
        .unwrap()
        .expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(verdict.observations, [flaky_in_its_run(&head, "")]);
    assert_eq!(
        hub.github().reruns_asked(),
        [sum.id, sum.id],
        "asked in each round, the second refused"
    );
    assert_eq!(runs(&hub), ci_runs(&head, 1), "the workflow is not asked for again");
}

// The attempt the job was run again in goes on past the time a run may take: it is cancelled once, as a run asked for
// anew is, and the commit fails by it, with nothing asked for again, neither the job a second time nor the workflow, nor
// the workflow on main's head. The time a run may take is 30 milliseconds here, so that the wait for it is short: the
// clock is left to run, as the host reads the workflow's file with git once its first run has ended. Fails where the
// wait for the attempt has no limit, or where a cut attempt is run again.
#[tokio::test]
async fn a_job_run_again_that_goes_over_the_time_a_run_may_take_is_cancelled_and_fails_the_commit() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").full.too_long = "30ms".to_string());
    hub.with_workflow(CI);
    let head = hub.committed().await;
    let sum = check("check", Outcome::Broken("cancelled".into()));
    let id = sum.id;
    hub.github()
        .of_workflow_in_turn("ci.yml", &head, vec![sum_alone_red(sum, false)]);
    hub.github().after_rerun("ci.yml", &head, vec![ci_run(Vec::new())]);
    hub.github().reruns_go_on();
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(hub.github().reruns_asked(), [id], "the job is asked for once");
    assert_eq!(
        super::cancelled(&hub),
        [1000],
        "the attempt that went on is cancelled once"
    );
    assert_eq!(runs(&hub), ci_runs(&head, 1), "nothing else is asked for");
}

// A unit the results mark `type="recurs"` says the same commit fails this way again: the workflow is not run again and
// the commit fails at once, as it does after the run again today.
#[tokio::test]
async fn a_unit_not_built_that_its_results_mark_as_recurring_is_not_run_again() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let suite =
        r#"<testsuites><testsuite name="docs"><error type="recurs">Type mismatch</error></testsuite></testsuites>"#;
    let mut results = ci_results();
    results.push(file("docs", suite));
    hub.github().of_workflow(
        "ci.yml",
        &head,
        ci_jobs(vec![check("docs", red())]),
        Some(("test-results", results)),
    );
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert!(verdict.failed.is_some() && verdict.held.is_none(), "{verdict:?}");
    assert_eq!(runs(&hub), ci_runs(&head, 1), "the workflow is not run again");
}
