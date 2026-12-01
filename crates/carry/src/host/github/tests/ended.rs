//! A run is given back once its jobs have ended: what the wait for them does where a job never ends,
//! where the wait is told to stop, and how a result is worded where the run came to nothing to count. The time a run may
//! take is shortened to a second, which passes on a clock the test moves where the test is of the wait for it; what a test
//! does to the fake GitHub after the engine has done something it waits for with `until`, never for a time.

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
    let clock = moved();
    let began = clock.now().expect("the clock reads");
    let hub = Hub::new()
        .on(&clock)
        .with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "1s".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asked = named(&["tools::tests::a"], &["lint"]);
    let said = tokio::select! {
        said = hub.named_check(&asked) => said,
        never = async {
            // The run completes while its job reads in progress, and the engine reads that job once more before it reads
            // it waiting for a runner.
            until_moving(&clock, "a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
            hub.github().finish_runs();
            let seen = hub.github().jobs_looked().len();
            until_moving(&clock, "a look at its jobs after the run completed", || {
                hub.github().jobs_looked().len() > seen
            })
            .await;
            hub.github().fast(
                &head,
                vec![check("lint", Outcome::Queued)],
                Some(("test-results", junit_green())),
            );
            passing_for_ever(&clock).await
        } => match never {},
    };
    let said = said.expect("said").expect("run");
    assert!(said.contains("- lint: not complete"), "{said}");
    assert!(!said.contains("did not complete within"), "{said}");
    // The jobs were waited for the time the run may take, not given back at the first read or when the job changed.
    let took = clock.now().expect("the clock reads").since(began);
    assert!(took >= Duration::from_millis(900), "{took:?}");
    assert!(took < Duration::from_secs(30), "{took:?}");
}

// A call withdrawn while the jobs of a completed run are read again, to wait for them to end, stops at once and gives
// nothing, not after the time the run may take: here forty seconds, which the call must not wait out.
#[tokio::test]
async fn a_call_withdrawn_while_the_jobs_of_a_completed_run_are_waited_for_gives_nothing_at_once() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "40s".to_string());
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
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        hub.github().finish_runs();
        let seen = hub.github().jobs_looked().len();
        until("a look at its jobs after the run completed", || {
            hub.github().jobs_looked().len() > seen
        })
        .await;
        held.stop(1, ());
    };
    let (on_branch, lock, call) = (branch(&place), Mutex::new(()), hub.call());
    let (said, ()) = tokio::join!(
        hub.host.run_tests(&on_branch, &asked, call, &lock, &mut stop),
        withdrawing
    );
    assert_eq!(said.expect("no failure"), None);
    assert!(began.elapsed() < Duration::from_secs(30), "{:?}", began.elapsed());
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

// Each full run is timed from its own asking and cancelled alone: of three full workflows, one ends within the limit and
// the other two never end, with a limit of one second; the check cancels the two at their limit and not the one that
// ended, and cancels the two together, not a limit apart as a wait that began once the first run had ended would.
// The same run with all three never ending would not tell a check that cancels every run at the limit from one that
// cancels each that is over it. Reference: the time the project's declaration gives (`ci.full.too_long`). The time
// passes on a clock the test moves, so that the check is over after one limit if it took a second of it and less than
// two.
#[tokio::test]
async fn each_full_run_keeps_its_own_clock_so_the_check_is_over_after_one_limit_not_two() {
    let clock = moved();
    let hub = Hub::new().on(&clock).with(|config| {
        super::again::two_full(config);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.workflows.push("proof.yml".to_string());
        ci.full.too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let began = clock.now().expect("the clock reads");
    let verdict = tokio::select! {
        verdict = hub.verdict(&head) => verdict,
        never = async {
            super::again::asked_for(&hub, 3).await;
            passed_and_looked_again_on(&clock, &hub, Duration::ZERO).await;
            hub.github().finish_workflow("ci.yml");
            passing_for_ever(&clock).await
        } => match never {},
    };
    let failed = verdict.unwrap().unwrap().failed;
    assert!(failed.is_some(), "runs that went over their limit fail the check");
    // Each run is timed from its own asking: the two over their limit were cancelled together, after one limit, not a
    // limit apart as they would be if the second's time began once the first was cancelled, which is after two.
    let took = clock.now().expect("the clock reads").since(began);
    assert!(took >= Duration::from_millis(900), "the check was over after {took:?}");
    assert!(
        took < Duration::from_millis(1500),
        "the two runs were cancelled a limit apart: the check was over after {took:?}"
    );
    let cancels = hub.github().cancels_at();
    assert_eq!(cancels.len(), 2, "{cancels:?}");
    let mut gone = super::cancelled(&hub);
    gone.sort_unstable();
    let ended = hub.run_of("ci.yml");
    let over: Vec<u64> = (1000..1003).filter(|run| *run != ended).collect();
    assert_eq!(
        gone, over,
        "each run over its limit was cancelled at its own, the one that ended was not"
    );
}
