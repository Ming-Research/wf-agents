//! A run is given back once its jobs have ended: what the wait for them does where a job never ends,
//! where the wait is told to stop, and how a result is worded where the run came to nothing to count. Each wait here is
//! real time, with the time a run may take shortened.

use super::super::api::Outcome;
use super::fast::{junit_green, named};
use super::*;

// GitHub's list of jobs may say a job of a completed run is in progress, and then that it waits for a runner, as it does
// for a run no machine has taken, and say so for good: neither is an end, so the jobs are waited for in both states, as
// long as the time the run may take, and the run is then given back with the job as it stands, not said to have been
// cancelled, since the engine cancelled nothing. The reference is the time the project's declaration gives (`too_long`),
// not the code's own. One run for both states: a wait that counts only one of them is given back when the job passes to
// the other, or at the first read, and is below the lower bound.
#[tokio::test]
async fn a_completed_run_whose_job_never_ends_is_given_back_after_the_time_it_may_take() {
    let began = tokio::time::Instant::now();
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "1s".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asked = named(&["tools::tests::a"], &["lint"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        hub.github().finish_runs();
        tokio::time::sleep(Duration::from_millis(300)).await;
        hub.github().fast(
            &head,
            vec![check("lint", Outcome::Queued)],
            Some(("test-results", junit_green())),
        );
    });
    let said = said.expect("said").expect("run");
    assert!(said.contains("- lint: not complete"), "{said}");
    assert!(!said.contains("did not complete within"), "{said}");
    // The jobs were waited for the time the run may take, not given back at the first read or when the job changed.
    assert!(began.elapsed() >= Duration::from_millis(900), "{:?}", began.elapsed());
    assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
}

// A call withdrawn while the jobs of a completed run are read again, to wait for them to end, stops at once and gives
// nothing, not after the time the run may take: here five seconds, which the call must not wait out.
#[tokio::test]
async fn a_call_withdrawn_while_the_jobs_of_a_completed_run_are_waited_for_gives_nothing_at_once() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "5s".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let place = hub.place();
    let asked = named(&["tools::tests::a"], &["lint"]);
    let began = tokio::time::Instant::now();
    let withdrawing = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        hub.github().finish_runs();
        tokio::time::sleep(Duration::from_millis(250)).await;
        held.stop(1, ());
    };
    let (on_branch, lock, call) = (branch(&place), Mutex::new(()), hub.call());
    let (said, ()) = tokio::join!(
        hub.host.run_tests(&on_branch, &asked, call, &lock, &mut stop),
        withdrawing
    );
    assert_eq!(said.expect("no failure"), None);
    assert!(began.elapsed() < Duration::from_secs(3), "{:?}", began.elapsed());
}

// Of the full workflows, a run with no result that was read and no job that came to anything is said by a first line
// that says so, as a run of the fast workflow is: the line does not end `): .`.
#[tokio::test]
async fn a_full_run_with_no_result_that_was_read_says_so_in_its_first_line() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![check("lint", Outcome::Skipped)], None);
    let failed = hub.verdict(&head).await.unwrap().unwrap().failed.expect("it failed");
    assert!(failed.contains("no result was read"), "{failed}");
    assert!(!failed.contains("): ."), "{failed}");
}

// Each full run is timed from its own asking: with two full workflows whose runs never end and a limit of two seconds, the
// check cancels both at their limit and is over after about one limit, not after two as a wait that began once the first
// run had ended would take. Real time: about two seconds.
#[tokio::test]
async fn each_full_run_keeps_its_own_clock_so_the_check_is_over_after_one_limit_not_two() {
    let hub = Hub::new().with(|config| {
        super::again::two_full(config);
        config.ci.as_mut().expect("a declaration").full.too_long = "2s".to_string();
    });
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let began = tokio::time::Instant::now();
    let failed = hub.verdict(&head).await.unwrap().unwrap().failed;
    assert!(failed.is_some(), "runs that went over their limit fail the check");
    assert!(began.elapsed() >= Duration::from_millis(1900), "{:?}", began.elapsed());
    assert!(began.elapsed() < Duration::from_millis(3500), "{:?}", began.elapsed());
    let cancelled = (hub.github().asked().into_iter())
        .filter(|asked| matches!(asked, Asked::Cancel(_)))
        .count();
    assert_eq!(cancelled, 2, "each run was cancelled at its own limit");
}

// A full run over its limit is cancelled alone: of two full workflows, one ended within the limit and the other never
// does, the check cancels only the second's run, at its own limit and not after, and fails with it. Reference: the time
// the project's declaration gives (`ci.full.too_long`) and decision `a-run-is-given-back-only-once-its-jobs-have-ended`.
// Real time: about one second; the test with two runs over their limit cancels both, and so cannot tell a check that
// cancels every run at the first limit from one that cancels each at its own.
#[tokio::test]
async fn a_full_run_over_its_limit_is_cancelled_alone_where_the_other_ended_within_it() {
    let hub = Hub::new().with(|config| {
        super::again::two_full(config);
        config.ci.as_mut().expect("a declaration").full.too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let began = tokio::time::Instant::now();
    let finishing = async {
        super::again::asked_for(&hub, 2).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        hub.github().finish_workflow("ci.yml");
    };
    let (verdict, ()) = tokio::join!(hub.verdict(&head), finishing);
    let verdict = verdict.unwrap().unwrap();
    assert!(
        verdict.failed.is_some(),
        "the run that went over its limit fails the check"
    );
    assert!(began.elapsed() >= Duration::from_millis(900), "{:?}", began.elapsed());
    assert!(began.elapsed() < Duration::from_millis(1900), "{:?}", began.elapsed());
    // Runs are numbered from 1000 in the order they were asked for: ci.yml's is 1000, slow.yml's 1001.
    assert_eq!(super::cancelled(&hub), [1001]);
}
