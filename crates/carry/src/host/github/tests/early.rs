//! The check before a merge on the GitHub host judges a commit while some of its full workflows still run: once those
//! that have shown red have ended and the commit fails by them, the runs that have shown none are cancelled. Each test
//! here runs a repository on disk and GitHub in memory, with the two full workflows `ci.yml` and `slow.yml`, asked for
//! in that order.

use super::super::api::{Check, Outcome};
use super::super::fake::CLOCK_START;
use super::again::{asked_for, two_full};
use super::ahead::slow_ahead;
use super::red::runs;
use super::*;
use crate::host::Asking;
use crate::host::Part;

fn red() -> Outcome {
    Outcome::Failed("failure".into())
}

/// Results of the two tests `tools::tests::b` and `tools::tests::c`, each passed or failed.
fn results(b: bool, c: bool) -> Vec<(String, Vec<u8>)> {
    let case = |name: &str, passes: bool| {
        let failure = if passes { "" } else { r#"<failure message="broken"/>"# };
        format!(r#"<testcase name="tools::tests::{name}" time="0.1">{failure}</testcase>"#)
    };
    let xml = format!(
        r#"<testsuites><testsuite name="carry">{}{}</testsuite></testsuites>"#,
        case("b", b),
        case("c", c)
    );
    vec![("test.xml".to_string(), xml.into_bytes())]
}

/// Gives each run of the workflow on the commit one job of this outcome, and these results.
fn gives(hub: &Hub, workflow: &str, commit: &str, outcome: Outcome, b: bool, c: bool) {
    let jobs = vec![check("test", outcome)];
    (hub.github()).of_workflow(workflow, commit, jobs, Some(("test-results", results(b, c))));
}

/// A commit whose `ci.yml` fails `tools::tests::b`, which fails again on the commit and passes on main's head, and whose
/// `slow.yml` passes; every run goes on until it is finished.
async fn red_by_ci() -> (Hub, String, String) {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    gives(&hub, "ci.yml", &head, red(), false, true);
    gives(&hub, "slow.yml", &head, Outcome::Passed, true, true);
    gives(&hub, "fast.yml", &head, red(), false, false);
    gives(&hub, "fast.yml", &main, Outcome::Passed, true, true);
    hub.github().runs_go_on();
    (hub, head, main)
}

/// A job that GitHub says when it was created, and that ran for so many seconds.
fn timed(name: &str, outcome: Outcome, seconds: u64) -> Check {
    Check {
        created: Some(CLOCK_START),
        queued: Some(0),
        took: Some(seconds),
        ..check(name, outcome)
    }
}

/// The number of each run of the workflow GitHub was asked for, in order: runs are numbered from 1000 in the order they
/// were asked for.
fn numbers_of(hub: &Hub, workflow: &str) -> Vec<u64> {
    (hub.dispatched().into_iter().enumerate())
        .filter(|(_, asked)| matches!(asked, Asked::Dispatch { workflow: w, .. } if w == workflow))
        .map(|(place, _)| 1000 + place as u64)
        .collect()
}

/// Lets the engine look at the runs, and at the jobs of those that go on, a few times.
async fn looked(hub: &Hub) {
    for _ in 0..3 {
        passed_and_looked_again(hub, Duration::ZERO).await;
    }
}

/// The verdict of this round on the commit while `script` drives GitHub, every run of the fast workflow being finished
/// once the script has ended.
async fn judged_while(hub: &Hub, head: &str, round: Asking, script: impl Future<Output = ()>) -> Verdict {
    let driving = async {
        script.await;
        loop {
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let judging = tokio::time::timeout(Duration::from_secs(30), hub.judged(head, round));
    let verdict = tokio::select! {
        verdict = judging => verdict.unwrap_or_else(|_| panic!("the check still waits for a run: {:?}", hub.dispatched())),
        () = driving => unreachable!("the driving never ends"),
    };
    verdict.expect("checked").expect("nothing stopped it")
}

/// The same where the script only ends `ci.yml`, both full workflows having been asked for.
async fn judged_once_ci_ends(hub: &Hub, head: &str, round: Asking) -> Verdict {
    judged_while(hub, head, round, async {
        asked_for(hub, 2).await;
        hub.github().finish_workflow("ci.yml");
    })
    .await
}

/// Finishes the fast runs until GitHub was asked for this many runs in all, and then those asked for.
async fn fast_until(hub: &Hub, asked: usize) {
    until(&format!("GitHub asked for {asked} runs"), || {
        hub.github().finish_workflow("fast.yml");
        hub.dispatched().len() >= asked
    })
    .await;
    hub.github().finish_workflow("fast.yml");
}

// `ci.yml` fails a test while `slow.yml` goes on: once the test has failed again on the commit and passed on main's head,
// the run of `slow.yml` is cancelled and waited for, and the verdict fails the commit, saying that `slow.yml` came to no
// result and holding no time of it, so that no later judging takes it for the shorter workflow. Fails where the check
// waits for `slow.yml` to end, or gives its verdict before the cancelled run has ended, where the failure is taken for
// sure before the test ran again on the commit and on main's head, or where the cancelled workflow is not said or is
// timed.
#[tokio::test]
async fn a_commit_that_fails_already_cancels_the_full_run_that_has_shown_nothing() {
    let (hub, head, main) = red_by_ci().await;
    let jobs = vec![timed("test", red(), 60)];
    (hub.github()).of_workflow("ci.yml", &head, jobs, Some(("test-results", results(false, true))));
    // As cancelled, a short job of `slow.yml` had passed: a time of it would read as a shorter workflow's.
    hub.github().cancels_into(vec![timed("lint", Outcome::Passed, 1)]);
    hub.github().hold_cancels();
    let ended = std::cell::Cell::new(false);
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        fast_until(&hub, 4).await;
        until("the run of slow.yml is cancelled", || !cancelled(&hub).is_empty()).await;
        looked(&hub).await;
        ended.set(true);
        hub.github().cancel_runs();
    })
    .await;
    assert!(ended.get(), "the verdict came before the cancelled run had ended");
    assert_eq!(cancelled(&hub), numbers_of(&hub, "slow.yml"));
    let again: Vec<String> = (runs(&hub).into_iter())
        .filter(|(workflow, ..)| workflow == "fast.yml")
        .map(|(_, commit, ..)| commit)
        .collect();
    assert_eq!(again, [head.clone(), main]);
    let failed = verdict.failed.as_deref().expect("failed");
    assert!(failed.contains("tools::tests::b"), "{failed}");
    let note = format!(
        "The commit {head} had failed already, so these full workflows were cancelled and came to no result on it: \
         `slow.yml`."
    );
    assert!(verdict.notes.contains(&note), "{:?}", verdict.notes);
    assert!(verdict.took.contains_key("ci.yml"), "{:?}", verdict.took);
    assert!(!verdict.took.contains_key("slow.yml"), "{:?}", verdict.took);
    let both = ["ci.yml".to_string(), "slow.yml".to_string()];
    assert!(!super::super::rest_is_shorter(
        &both,
        &both[..1],
        &verdict,
        &verdict,
        &Default::default()
    ));
}

// A round asked again after it cancelled a run gives the same verdict, asks GitHub for nothing and cancels nothing more.
// Fails where the cancelled workflow is asked for anew before the failure is judged.
#[tokio::test]
async fn a_round_tried_again_after_it_cancelled_a_run_asks_for_no_other() {
    let (hub, head, _) = red_by_ci().await;
    let round = hub.round();
    let first = judged_once_ci_ends(&hub, &head, round).await;
    let (asked, cancels) = (hub.dispatched().len(), cancelled(&hub));
    let again = judged_while(&hub, &head, round, async {}).await;
    assert_eq!(hub.dispatched().len(), asked, "{:?}", hub.dispatched());
    assert_eq!(cancelled(&hub), cancels);
    // What the round said of main's run may differ: what was read of main's head once is not run there again.
    let failed = again.failed.expect("failed again");
    assert!(failed.contains("tools::tests::b"), "{failed}");
    assert_eq!(again.notes, first.notes);
}

// A job of `ci.yml` is red with nothing to explain it, so the workflow runs again: while that run goes on, nothing is
// cancelled and nothing else is asked for; once it has failed too, main's head is read and `slow.yml` is cancelled. No
// later judging of the works before takes the cancelled workflow for one that passed. Fails where the commit is judged
// by the first run alone.
#[tokio::test]
async fn a_red_workflow_that_runs_again_is_waited_for_before_anything_is_judged_or_cancelled() {
    let (hub, head, main) = red_by_ci().await;
    let docs = vec![check("docs", red())];
    (hub.github()).of_workflow("ci.yml", &head, docs, Some(("test-results", results(true, true))));
    gives(&hub, "ci.yml", &main, Outcome::Passed, true, true);
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 3).await;
        looked(&hub).await;
        assert_eq!(cancelled(&hub), Vec::<u64>::new());
        assert_eq!(hub.dispatched().len(), 3, "{:?}", hub.dispatched());
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 4).await;
        hub.github().finish_workflow("ci.yml");
    })
    .await;
    assert_eq!(cancelled(&hub), numbers_of(&hub, "slow.yml"));
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(verdict.part, Some(Part::Workflows(vec!["ci.yml".to_string()])));
}

// `slow.yml` shows a failed job while it goes on, before `ci.yml` ends red: `slow.yml` is not cancelled, nothing is
// judged until it has ended, and the verdict holds both failures. Fails where a run that has shown red is cancelled, or
// where the commit is judged without it.
#[tokio::test]
async fn a_run_with_a_failed_job_that_goes_on_is_waited_for_and_judged() {
    let (hub, head, _) = red_by_ci().await;
    gives(&hub, "slow.yml", &head, red(), true, false);
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        hub.github().shows_jobs("slow.yml");
        looked(&hub).await;
        hub.github().finish_workflow("ci.yml");
        looked(&hub).await;
        assert_eq!(cancelled(&hub), Vec::<u64>::new());
        assert_eq!(hub.dispatched().len(), 2, "{:?}", hub.dispatched());
        hub.github().finish_workflow("slow.yml");
    })
    .await;
    let failed = verdict.failed.expect("failed");
    for test in ["tools::tests::b", "tools::tests::c"] {
        assert!(failed.contains(test), "{test}: {failed}");
    }
}

// `slow.yml` shows a failed job while what `ci.yml` failed is run again: the commit fails by `ci.yml`, `slow.yml` is not
// cancelled but waited for, and the verdict holds its failure too. Fails where the verdict given early leaves it out.
#[tokio::test]
async fn a_run_that_shows_red_while_the_commit_is_judged_is_waited_for_and_judged_too() {
    let (hub, head, _) = red_by_ci().await;
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 3).await;
        gives(&hub, "slow.yml", &head, red(), true, false);
        hub.github().shows_jobs("slow.yml");
        looked(&hub).await;
        fast_until(&hub, 4).await;
        looked(&hub).await;
        assert_eq!(cancelled(&hub), Vec::<u64>::new());
        hub.github().finish_workflow("slow.yml");
    })
    .await;
    let failed = verdict.failed.expect("failed");
    for test in ["tools::tests::b", "tools::tests::c"] {
        assert!(failed.contains(test), "{test}: {failed}");
    }
    let Some(Part::Named { tests, .. }) = &verdict.part else {
        panic!("{:?}", verdict.part)
    };
    assert_eq!(tests, &["tools::tests::b", "tools::tests::c"]);
}

// What `ci.yml` failed passes when run again while `slow.yml` goes on: nothing is cancelled, and once `slow.yml` has
// passed the commit passes, the test said maybe flaky. Fails where a commit passed by the early judging has a run
// cancelled, or is judged without what was run again.
#[tokio::test]
async fn an_early_judging_that_passes_the_commit_cancels_nothing() {
    let (hub, head, _) = red_by_ci().await;
    gives(&hub, "fast.yml", &head, Outcome::Passed, true, true);
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        fast_until(&hub, 3).await;
        looked(&hub).await;
        assert_eq!(cancelled(&hub), Vec::<u64>::new());
        hub.github().finish_workflow("slow.yml");
    })
    .await;
    assert_eq!(cancelled(&hub), Vec::<u64>::new());
    assert_eq!(hub.dispatched().len(), 3, "{:?}", hub.dispatched());
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let flaky = (verdict.observations.iter()).any(|said| said.contains("tools::tests::b"));
    assert!(flaky, "{:?}", verdict.observations);
}

// What `ci.yml` failed fails on main's head too, so the commit is not failed yet: `slow.yml` is not cancelled. It then
// fails another test, which passes on main's head: that test too is run again, and the commit fails by it. Fails where a
// commit held by the early judging has a run cancelled, or where the later judging reads the earlier run again of fewer
// tests in place of its own.
#[tokio::test]
async fn an_early_judging_that_does_not_fail_the_commit_cancels_nothing_and_a_later_red_is_judged() {
    let (hub, head, main) = red_by_ci().await;
    gives(&hub, "fast.yml", &main, red(), false, true);
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        fast_until(&hub, 4).await;
        looked(&hub).await;
        assert_eq!(cancelled(&hub), Vec::<u64>::new());
        gives(&hub, "slow.yml", &head, red(), true, false);
        hub.github().finish_workflow("slow.yml");
    })
    .await;
    assert_eq!(cancelled(&hub), Vec::<u64>::new());
    let failed = verdict.failed.expect("failed by the second test");
    assert!(failed.contains("tools::tests::c"), "{failed}");
}

// `ci.yml` fails the commit while the check waits for the run of `slow.yml` started early: that run is cancelled, and no
// run of `slow.yml` is asked for by the check. Fails where the early run goes on, or the check waits for it.
#[tokio::test]
async fn a_commit_that_fails_already_cancels_the_early_run_the_check_waits_for() {
    let hub = Hub::new().with(slow_ahead);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    gives(&hub, "ci.yml", &head, red(), false, true);
    gives(&hub, "fast.yml", &head, red(), false, true);
    gives(&hub, "fast.yml", &main, Outcome::Passed, true, true);
    hub.github().runs_go_on();
    let given = hub.host.check_settings();
    let early = (hub.host.start_ahead(WORK, &head, None, &given, &Stop::never()).await)
        .expect("the run is started")
        .runs;
    let (place, repository) = (hub.place(), Mutex::new(()));
    let on_branch = branch(&place);
    let mut stop = Stop::never();
    (hub.host.landing(&on_branch, &main, &head, &mut stop).await).expect("the branch is pushed");
    stop.set_follows(early);
    let driving = async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        loop {
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let judging = hub
        .host
        .verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop);
    let verdict = tokio::select! {
        verdict = tokio::time::timeout(Duration::from_secs(30), judging) =>
            verdict.expect("the check still waits for the early run"),
        () = driving => unreachable!("the driving never ends"),
    };
    let verdict = verdict.expect("checked").expect("judged");
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(cancelled(&hub), numbers_of(&hub, "slow.yml"));
    assert_eq!(numbers_of(&hub, "slow.yml").len(), 1, "only the early run");
}

// Both full workflows fail a job with nothing to explain it, on the commit and on main's head, where `ci.yml` ends long
// before `slow.yml`: both are read to their end there, and the commit is held. Fails where a reading of main's head
// cancels a run, which would leave that workflow passing on main and the commit failed for main's own red.
#[tokio::test]
async fn a_reading_of_mains_head_cancels_no_run() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    for commit in [&head, &main] {
        for workflow in ["ci.yml", "slow.yml"] {
            let docs = vec![check("docs", red())];
            (hub.github()).of_workflow(workflow, commit, docs, Some(("test-results", results(true, true))));
        }
    }
    hub.github().runs_go_on();
    let finish_both = || {
        hub.github().finish_workflow("ci.yml");
        hub.github().finish_workflow("slow.yml");
    };
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        finish_both();
        asked_for(&hub, 4).await;
        finish_both();
        // On main's head too each workflow runs again for its red job: `ci.yml` ends both runs before `slow.yml`
        // ends its first.
        asked_for(&hub, 6).await;
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 7).await;
        hub.github().finish_workflow("ci.yml");
        looked(&hub).await;
        assert_eq!(cancelled(&hub), Vec::<u64>::new());
        hub.github().finish_workflow("slow.yml");
        asked_for(&hub, 8).await;
        hub.github().finish_workflow("slow.yml");
    })
    .await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    assert!(verdict.held.is_some(), "{verdict:?}");
}

/// The project runs its lint first, beside the two full workflows.
fn lint_first_of_two(config: &mut Config) {
    two_full(config);
    let ci = config.ci.as_mut().expect("a declaration");
    ci.full.first_checks = vec!["lint".to_string()];
}

/// The verdict where the lint, run first, fails only while what `ci.yml` failed is run again, and then, run again itself,
/// comes to `again`; with the hub it ran on.
async fn lint_fails_while_judged(again: Outcome) -> (Hub, Verdict) {
    let hub = Hub::new().with(lint_first_of_two);
    let (head, main) = (hub.committed().await, hub.main_on_github());
    gives(&hub, "ci.yml", &head, red(), false, true);
    gives(&hub, "slow.yml", &head, Outcome::Passed, true, true);
    let lint_and_test = |lint: Outcome, test: Outcome| vec![check("lint", lint), check("test", test)];
    let rerun = || {
        (
            lint_and_test(Outcome::Passed, red()),
            Some(("test-results", results(false, true))),
        )
    };
    let first = (lint_and_test(Outcome::Passed, Outcome::Passed), None);
    hub.github()
        .of_workflow_in_turn("fast.yml", &head, vec![first, rerun()]);
    let on_main = lint_and_test(Outcome::Passed, Outcome::Passed);
    (hub.github()).of_workflow("fast.yml", &main, on_main, Some(("test-results", results(true, true))));
    hub.github().runs_go_on();
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 3).await;
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 4).await;
        let lint_red = (vec![check("lint", red())], None);
        let turns = vec![lint_red, rerun(), (vec![check("lint", again.clone())], None)];
        hub.github().of_workflow_in_turn("fast.yml", &head, turns);
        hub.github().shows_jobs("fast.yml");
        until("the full run is cancelled", || !cancelled(&hub).is_empty()).await;
    })
    .await;
    (hub, verdict)
}

// The lint, run first, fails while what `ci.yml` failed is run again, and fails again: the verdict holds both failures,
// the search's part names both, and `slow.yml`, which the failed lint cancelled, is said to have come to no result.
// Fails where the verdict given early leaves the lint out, or says nothing of the run cancelled.
#[tokio::test]
async fn a_first_check_that_fails_while_the_commit_is_judged_is_in_the_verdict_too() {
    let (hub, verdict) = lint_fails_while_judged(red()).await;
    assert_eq!(cancelled(&hub), numbers_of(&hub, "slow.yml"));
    let failed = verdict.failed.expect("failed");
    for said in ["tools::tests::b", "`lint`"] {
        assert!(failed.contains(said), "{said}: {failed}");
    }
    let Some(Part::Named { tests, checks, .. }) = &verdict.part else {
        panic!("{:?}", verdict.part)
    };
    assert_eq!(tests, &["tools::tests::b"]);
    assert_eq!(checks, &["lint"]);
    let cut = (verdict.notes.iter()).any(|note| note.contains("came to no result on it: `slow.yml`"));
    assert!(cut, "{:?}", verdict.notes);
}

// The same where the lint passes when run again: the commit stays failed by `ci.yml`, the lint is said maybe flaky, and
// no full run is asked for anew. Fails where the flaky check is not said, or the failed commit's full runs are asked for
// again.
#[tokio::test]
async fn a_first_check_that_fails_while_the_commit_is_judged_and_passes_again_is_said_flaky() {
    let (hub, verdict) = lint_fails_while_judged(Outcome::Passed).await;
    assert!(verdict.failed.expect("failed").contains("tools::tests::b"));
    let flaky = (verdict.observations.iter()).any(|said| said.contains("The check `lint` failed"));
    assert!(flaky, "{:?}", verdict.observations);
    assert_eq!(numbers_of(&hub, "ci.yml").len() + numbers_of(&hub, "slow.yml").len(), 2);
}

// The commit fails by a job of `ci.yml` that nothing explains, and the lint, run first, fails while main's head is read:
// one part names a workflow and the other a check, so the search judges the whole check. Fails where either failure is
// left out of the part.
#[tokio::test]
async fn a_failed_workflow_and_a_failed_first_check_have_the_whole_check_searched() {
    let hub = Hub::new().with(lint_first_of_two);
    let (head, main) = (hub.committed().await, hub.main_on_github());
    let docs = vec![check("docs", red())];
    (hub.github()).of_workflow("ci.yml", &head, docs, Some(("test-results", results(true, true))));
    gives(&hub, "ci.yml", &main, Outcome::Passed, true, true);
    gives(&hub, "slow.yml", &head, Outcome::Passed, true, true);
    let lint = |outcome: Outcome| vec![check("lint", outcome)];
    hub.github().of_workflow("fast.yml", &head, lint(Outcome::Passed), None);
    hub.github().of_workflow("fast.yml", &main, lint(Outcome::Passed), None);
    hub.github().runs_go_on();
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 3).await;
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 4).await;
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 5).await;
        hub.github().of_workflow("fast.yml", &head, lint(red()), None);
        hub.github().shows_jobs("fast.yml");
        until("the full run is cancelled", || !cancelled(&hub).is_empty()).await;
        hub.github().finish_workflow("ci.yml");
    })
    .await;
    let failed = verdict.failed.expect("failed");
    for said in ["docs", "`lint`"] {
        assert!(failed.contains(said), "{said}: {failed}");
    }
    assert_eq!(verdict.part, Some(Part::Whole));
}

// `slow.yml` fails the commit's run by a job nothing explains, twice, while `ci.yml` goes on, and main's head is read:
// the page is told the run on main's head without the run of `ci.yml` taking its place at each look. Fails where the
// reading of main's head and the commit's own run are told at one place.
#[tokio::test]
async fn a_reading_of_mains_head_beside_the_checks_own_runs_is_not_told_in_their_place() {
    let hub = Hub::new().with(two_full);
    let (head, main) = (hub.committed().await, hub.main_on_github());
    gives(&hub, "ci.yml", &head, Outcome::Passed, true, true);
    for commit in [&head, &main] {
        let docs = vec![check("docs", red())];
        (hub.github()).of_workflow("slow.yml", commit, docs, Some(("test-results", results(true, true))));
    }
    hub.github().runs_go_on();
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().saying(reply.saying(1));
    let (place, repository) = (hub.place(), Mutex::new(()));
    let on_branch = branch(&place);
    let driving = async {
        for asked in 2..=3 {
            asked_for(&hub, asked).await;
            hub.github().finish_workflow("slow.yml");
        }
        asked_for(&hub, 4).await;
        looked(&hub).await;
        looked(&hub).await;
        hub.github().finish_workflow("slow.yml");
        asked_for(&hub, 5).await;
        hub.github().finish_workflow("slow.yml");
        looked(&hub).await;
        hub.github().finish_workflow("ci.yml");
        std::future::pending::<()>().await;
    };
    let judging = hub
        .host
        .verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop);
    let verdict = tokio::select! {
        verdict = tokio::time::timeout(Duration::from_secs(30), judging) => verdict.expect("still waits"),
        () = driving => unreachable!("the driving never ends"),
    };
    verdict.expect("checked").expect("judged");
    let mut links = Vec::new();
    while let Ok(message) = came.try_recv() {
        if let service::Message::Along {
            along: Some(service::Along::Runs { at, .. }),
            ..
        } = message
        {
            links.push(at);
        }
    }
    let on_main = format!(
        "https://github.example/actions/runs/{}",
        numbers_of(&hub, "slow.yml")[2]
    );
    let told: Vec<usize> = (links.iter().enumerate())
        .filter(|(_, at)| **at == on_main)
        .map(|(place, _)| place)
        .collect();
    let (Some(first), Some(last)) = (told.first(), told.last()) else {
        panic!("the run on main's head was not told: {links:?}")
    };
    assert!(links[*first..=*last].iter().all(|at| *at == on_main), "{links:?}");
}

// A round is cut off while it waits for the early run of `slow.yml`, its own run of `ci.yml` asked for; then `ci.yml`
// ends red and the early run is left cancelled, as a commit that failed already leaves them. The round tried again reads
// its follows from the records, finds the early run cancelled, and must ask for no run of `slow.yml` before `ci.yml`'s
// failure is judged. Fails where it dispatches a run of `slow.yml` of its own.
#[tokio::test]
async fn a_round_tried_again_after_the_early_run_was_cancelled_asks_for_no_run_of_its_own() {
    let hub = Hub::new().with(slow_ahead);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    gives(&hub, "ci.yml", &head, red(), false, true);
    gives(&hub, "fast.yml", &head, red(), false, true);
    gives(&hub, "fast.yml", &main, Outcome::Passed, true, true);
    hub.github().runs_go_on();
    let given = hub.host.check_settings();
    let early = (hub.host.start_ahead(WORK, &head, None, &given, &Stop::never()).await)
        .expect("the run is started")
        .runs;
    let (place, repository) = (hub.place(), Mutex::new(()));
    let on_branch = branch(&place);
    let round = hub.round();
    let mut stop = Stop::never();
    (hub.host.landing(&on_branch, &main, &head, &mut stop).await).expect("the branch is pushed");
    stop.set_follows(early.clone());
    tokio::select! {
        _ = hub.host.verdict_at(&on_branch, &head, &main, round, &repository, &mut stop) => panic!("it waits"),
        () = asked_for(&hub, 2) => {}
    }
    hub.github().finish_workflow("ci.yml");
    hub.github().cancel_runs();
    let mut stop = Stop::never();
    stop.set_follows(early);
    let driving = async {
        loop {
            hub.github().finish_workflow("fast.yml");
            hub.github().finish_workflow("slow.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let judging = hub
        .host
        .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop);
    let verdict = tokio::select! {
        verdict = tokio::time::timeout(Duration::from_secs(30), judging) => verdict.expect("still waits"),
        () = driving => unreachable!("the driving never ends"),
    };
    let verdict = verdict.expect("checked").expect("judged");
    assert!(verdict.failed.is_some(), "{verdict:?}");
    let slow = numbers_of(&hub, "slow.yml").len();
    assert_eq!(slow, 1, "a run of slow.yml of the round's own: {:?}", hub.dispatched());
}

// A round asked again after it cancelled a run meets a fault of GitHub's while it judges: the round says the fault and
// asks for no run. Fails where the cancelled workflow is asked for anew and waited for before the fault is said.
#[tokio::test]
async fn a_round_tried_again_whose_judging_meets_a_fault_asks_for_no_run() {
    let (hub, head, _) = red_by_ci().await;
    let round = hub.round();
    judged_once_ci_ends(&hub, &head, round).await;
    let asked = hub.dispatched().len();
    (hub.github()).refuse_runs_once("fast.yml", "HTTP 503: GitHub is down for fast.yml");
    let judged = tokio::time::timeout(Duration::from_secs(30), hub.judged(&head, round)).await;
    let failed = judged
        .expect("the check still waits for a run")
        .expect_err("the fault ends the round");
    assert!(failed.contains("GitHub is down for fast.yml"), "{failed}");
    assert_eq!(hub.dispatched().len(), asked, "{:?}", hub.dispatched());
}

// The commit is found failed while a look at another run has yet to read its failed job: that run is called off no
// longer, so it is waited for and judged, and the others stay called off. Fails where a run seen to fail a job is
// cancelled by a list made before the look.
#[test]
fn a_run_seen_to_fail_a_job_is_called_off_no_longer() {
    let mut reds = super::super::fast::Reds::default();
    reds.called_off.extend([1, 2]);
    assert!(reds.shows(1));
    assert_eq!(reds.called_off.iter().copied().collect::<Vec<_>>(), [2]);
    assert!(!reds.shows(1), "seen again, it is no news");
}

// `ci.yml` fails a test, a job of it passing when run again, and `slow.yml` then shows red with a test that passes when
// run again, as the first now does too: the commit stays failed, and what both judgings say is said once, with one list
// of the jobs. Fails where the second judging's notes and observations are only put after the first's.
#[tokio::test]
async fn a_later_judging_that_does_not_fail_the_commit_says_nothing_twice() {
    let hub = Hub::new().with(two_full);
    let (head, main) = (hub.committed().await, hub.main_on_github());
    let ci = |docs: Check| {
        let jobs = vec![passed("lint"), docs, check("test", red())];
        (jobs, Some(("test-results", results(false, true))))
    };
    let turns = vec![ci(check("docs", red())), ci(passed("docs"))];
    hub.github().of_workflow_in_turn("ci.yml", &head, turns);
    gives(&hub, "slow.yml", &head, Outcome::Passed, true, true);
    let fails_b = (vec![check("test", red())], Some(("test-results", results(false, true))));
    let passes = (vec![passed("test")], Some(("test-results", results(true, true))));
    hub.github()
        .of_workflow_in_turn("fast.yml", &head, vec![fails_b, passes]);
    gives(&hub, "fast.yml", &main, Outcome::Passed, true, true);
    hub.github().runs_go_on();
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 3).await;
        hub.github().finish_workflow("ci.yml");
        asked_for(&hub, 4).await;
        gives(&hub, "slow.yml", &head, red(), true, false);
        hub.github().shows_jobs("slow.yml");
        looked(&hub).await;
        fast_until(&hub, 5).await;
        looked(&hub).await;
        hub.github().finish_workflow("slow.yml");
    })
    .await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
    for said in [&verdict.notes, &verdict.observations] {
        let once: std::collections::BTreeSet<&String> = said.iter().collect();
        assert_eq!(once.len(), said.len(), "{said:?}");
    }
    let lists = (verdict.notes.iter()).filter(|note| note.starts_with("The jobs of the full workflows"));
    assert_eq!(lists.count(), 1, "{:?}", verdict.notes);
    let flaky = (verdict.observations.iter()).any(|said| said.contains("The job `docs`"));
    assert!(flaky, "{:?}", verdict.observations);
}

/// Whether the works before are judged by this verdict where `ci.yml`, which failed the commit, took `step` milliseconds
/// on the step's commit, and `slow.yml` usually takes a second.
fn shorter_than(verdict: &Verdict, step: u64) -> bool {
    let both = ["ci.yml".to_string(), "slow.yml".to_string()];
    let mut before = verdict.clone();
    before.took = [("ci.yml".to_string(), step)].into();
    let usual = [("slow.yml".to_string(), 1_000)].into();
    super::super::rest_is_shorter(&both, &both[..1], verdict, &before, &usual)
}

// The run of `slow.yml` the check asked for is cancelled once `ci.yml` has failed the commit: the verdict says how long
// it had run, and the verdict read again, asking for nothing, says the same. Fails where the cancelled run's time is
// lost, at the first reading or the next.
#[tokio::test]
async fn a_cancelled_full_run_is_said_to_have_run_as_long_as_it_did_at_each_reading() {
    let (hub, head, _) = red_by_ci().await;
    hub.github().cancelled_runs_had_run(700);
    let round = hub.round();
    let first = judged_once_ci_ends(&hub, &head, round).await;
    let asked = hub.dispatched().len();
    let again = judged_while(&hub, &head, round, async {}).await;
    assert_eq!(hub.dispatched().len(), asked, "{:?}", hub.dispatched());
    for verdict in [first, again] {
        assert_eq!(verdict.ran_at_least.get("slow.yml"), Some(&700_000), "{verdict:?}");
        assert!(!verdict.took.contains_key("slow.yml"), "{:?}", verdict.took);
        assert!(!shorter_than(&verdict, 600_000), "{verdict:?}");
        assert!(shorter_than(&verdict, 800_000), "{verdict:?}");
    }
}

// The run of `slow.yml` started early is cancelled while the check follows it, so that the check asks for no run of its
// own: the verdict says how long the early run had run. Fails where only the runs of the check's own call are read.
#[tokio::test]
async fn a_cancelled_early_run_is_said_to_have_run_as_long_as_it_did() {
    let hub = Hub::new().with(slow_ahead);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    gives(&hub, "ci.yml", &head, red(), false, true);
    gives(&hub, "fast.yml", &head, red(), false, true);
    gives(&hub, "fast.yml", &main, Outcome::Passed, true, true);
    hub.github().runs_go_on();
    hub.github().cancelled_runs_had_run(700);
    let given = hub.host.check_settings();
    let early = (hub.host.start_ahead(WORK, &head, None, &given, &Stop::never()).await)
        .expect("the run is started")
        .runs;
    let (place, repository) = (hub.place(), Mutex::new(()));
    let on_branch = branch(&place);
    let round = hub.round();
    let mut stop = Stop::never();
    stop.set_follows(early);
    let driving = async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        loop {
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let judging = hub
        .host
        .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop);
    let verdict = tokio::select! {
        verdict = tokio::time::timeout(Duration::from_secs(30), judging) => verdict.expect("still waits"),
        () = driving => unreachable!("the driving never ends"),
    };
    let verdict = verdict.expect("checked").expect("judged");
    assert_eq!(verdict.ran_at_least.get("slow.yml"), Some(&700_000), "{verdict:?}");
    assert_eq!(numbers_of(&hub, "slow.yml").len(), 1, "only the early run");
    assert!(!shorter_than(&verdict, 600_000), "{verdict:?}");
    assert!(shorter_than(&verdict, 800_000), "{verdict:?}");
}

// `slow.yml` ends green though its cancel was asked for, after the commit was judged failed without it: it is compared
// by what it took. Fails where the verdict keeps no time of it.
#[tokio::test]
async fn a_workflow_that_ends_after_the_early_judging_is_timed_by_its_run() {
    let (hub, head, _) = red_by_ci().await;
    let jobs = vec![timed("test", Outcome::Passed, 30)];
    (hub.github()).of_workflow("slow.yml", &head, jobs, Some(("test-results", results(true, true))));
    hub.github().hold_cancels();
    let verdict = judged_while(&hub, &head, hub.round(), async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        fast_until(&hub, 4).await;
        until("the run of slow.yml is cancelled", || !cancelled(&hub).is_empty()).await;
        hub.github().finish_workflow("slow.yml");
    })
    .await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(verdict.took.get("slow.yml"), Some(&30_000), "{verdict:?}");
}

// The lint, run first, fails and passes when run again, so that the full runs it cancelled after 700 seconds are asked
// for anew; `ci.yml` then fails the commit and the new run of `slow.yml` is cancelled after 100. The verdict, and the
// one read again, say `slow.yml` had run 700 seconds. Fails where only the runs asked for anew are read.
#[tokio::test]
async fn a_full_run_cancelled_for_a_flaky_first_check_counts_in_how_long_the_workflow_had_run() {
    let hub = Hub::new().with(two_full).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.first_checks = vec!["lint".to_string()];
    });
    let head = hub.committed().await;
    gives(&hub, "ci.yml", &head, red(), false, true);
    gives(&hub, "slow.yml", &head, Outcome::Passed, true, true);
    let turns = vec![
        (vec![check("lint", red())], None),
        (vec![passed("lint")], None),
        (
            vec![check("test", red())],
            Some(("test-results", results(false, false))),
        ),
    ];
    hub.github().of_workflow_in_turn("fast.yml", &head, turns);
    gives(&hub, "fast.yml", &hub.main_on_github(), Outcome::Passed, true, true);
    hub.github().runs_go_on();
    hub.github().cancelled_runs_had_run(700);
    let round = hub.round();
    let first = judged_while(&hub, &head, round, async {
        until("the full runs are cancelled", || {
            hub.github().finish_workflow("fast.yml");
            cancelled(&hub).len() >= 2
        })
        .await;
        hub.github().cancelled_runs_had_run(100);
        until("the full runs are asked for anew", || {
            hub.github().finish_workflow("fast.yml");
            numbers_of(&hub, "ci.yml").len() == 2 && numbers_of(&hub, "slow.yml").len() == 2
        })
        .await;
        hub.github().finish_workflow("ci.yml");
    })
    .await;
    let again = judged_while(&hub, &head, round, async {}).await;
    assert!(
        cancelled(&hub).contains(&numbers_of(&hub, "slow.yml")[1]),
        "{:?}",
        cancelled(&hub)
    );
    for verdict in [first, again] {
        assert!(verdict.failed.is_some(), "{verdict:?}");
        assert_eq!(verdict.ran_at_least.get("slow.yml"), Some(&700_000), "{verdict:?}");
    }
}

// The cancel of the run of `slow.yml` started early takes no effect yet, so that it goes on while the verdict is given:
// it is said to have run since GitHub made it, on the clock of the machine, and that decides. Fails where only an ended
// run's time counts.
#[tokio::test]
async fn an_early_run_that_goes_on_after_its_cancel_has_run_since_it_was_made() {
    struct At(u64);

    impl service::Clock for At {
        fn now(&self) -> Result<work::Time, String> {
            Ok(work::Time(self.0))
        }
    }

    let clock = Arc::new(At(CLOCK_START + 800_000));
    let hub = Hub::new()
        .with(slow_ahead)
        .with(move |config| config.machines = Arc::new(Machines::new(clock.clone())));
    let head = hub.committed().await;
    let main = hub.main_on_github();
    gives(&hub, "ci.yml", &head, red(), false, true);
    gives(&hub, "fast.yml", &head, red(), false, true);
    gives(&hub, "fast.yml", &main, Outcome::Passed, true, true);
    hub.github().runs_go_on();
    hub.github().hold_cancels();
    let given = hub.host.check_settings();
    let early = (hub.host.start_ahead(WORK, &head, None, &given, &Stop::never()).await)
        .expect("the run is started")
        .runs;
    let (place, repository) = (hub.place(), Mutex::new(()));
    let on_branch = branch(&place);
    let round = hub.round();
    let mut stop = Stop::never();
    stop.set_follows(early);
    let driving = async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        loop {
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let judging = hub
        .host
        .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop);
    let verdict = tokio::select! {
        verdict = tokio::time::timeout(Duration::from_secs(30), judging) => verdict.expect("still waits"),
        () = driving => unreachable!("the driving never ends"),
    };
    let verdict = verdict.expect("checked").expect("judged");
    assert_eq!(verdict.ran_at_least.get("slow.yml"), Some(&800_000), "{verdict:?}");
    assert!(!shorter_than(&verdict, 700_000), "{verdict:?}");
    assert!(shorter_than(&verdict, 900_000), "{verdict:?}");
}

// The run of `slow.yml` started early ended cancelled after 700 seconds, the check followed it and asked for its own,
// and the lint, run first, then failed and passed when run again: the runs asked for anew are not told of the early run,
// and the verdict still says `slow.yml` had run 700 seconds. Fails where only the runs the last call follows are read.
#[tokio::test]
async fn an_early_run_followed_before_a_flaky_first_check_counts_in_how_long_the_workflow_had_run() {
    let hub = Hub::new().with(slow_ahead).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.first_checks = vec!["lint".to_string()];
    });
    let head = hub.committed().await;
    let main = hub.main_on_github();
    gives(&hub, "ci.yml", &head, red(), false, true);
    gives(&hub, "slow.yml", &head, Outcome::Passed, true, true);
    let turns = vec![
        (vec![check("lint", red())], None),
        (vec![passed("lint")], None),
        (
            vec![check("test", red())],
            Some(("test-results", results(false, false))),
        ),
    ];
    hub.github().of_workflow_in_turn("fast.yml", &head, turns);
    gives(&hub, "fast.yml", &main, Outcome::Passed, true, true);
    hub.github().runs_go_on();
    let given = hub.host.check_settings();
    let early = (hub.host.start_ahead(WORK, &head, None, &given, &Stop::never()).await)
        .expect("the run is started")
        .runs;
    hub.github().cancelled_runs_had_run(700);
    hub.github().cancel_runs();
    hub.github().cancelled_runs_had_run(100);
    let (place, repository) = (hub.place(), Mutex::new(()));
    let on_branch = branch(&place);
    let round = hub.round();
    let mut stop = Stop::never();
    stop.set_follows(early);
    let driving = async {
        // The early run, and the check's own run of each full workflow: the early run has been followed.
        until("the full runs are asked for", || {
            numbers_of(&hub, "ci.yml").len() == 1 && numbers_of(&hub, "slow.yml").len() == 2
        })
        .await;
        until("the full runs are asked for anew", || {
            hub.github().finish_workflow("fast.yml");
            numbers_of(&hub, "ci.yml").len() == 2 && numbers_of(&hub, "slow.yml").len() == 3
        })
        .await;
        hub.github().finish_workflow("ci.yml");
        loop {
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let judging = hub
        .host
        .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop);
    let verdict = tokio::select! {
        verdict = tokio::time::timeout(Duration::from_secs(30), judging) => verdict.expect("still waits"),
        () = driving => unreachable!("the driving never ends"),
    };
    let verdict = verdict.expect("checked").expect("judged");
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(verdict.ran_at_least.get("slow.yml"), Some(&700_000), "{verdict:?}");
}
