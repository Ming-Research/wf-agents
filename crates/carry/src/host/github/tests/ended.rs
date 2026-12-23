//! A run is given back once its jobs have ended: what the wait for them does where a job never ends,
//! where the wait is told to stop, and how a result is worded where the run came to nothing to count. The time a run may
//! take is shortened, and a test that goes through it stops the clock once a run is asked for, so that it passes at
//! once; what a test does to the fake GitHub after the engine has done something it waits for with `until`, never for a
//! time.

use super::super::api::Outcome;
use super::fast::{junit_green, named};
use super::*;

// GitHub's list of jobs may say a job of a completed run is in progress, and then that it waits for a runner, as it does
// for a run no machine has taken, and say so for good: neither is an end, so the jobs are waited for in both states, as
// long as the time the run may take, and the run is then given back with the job as it stands, said as GitHub lists it and
// how long after the run it did, not said to have been cancelled, since the engine cancelled nothing. The reference is the time the project's declaration gives (`too_long`),
// not the code's own. One run for both states: a wait that counts only one of them is given back when the job passes to
// the other, or at the first read, and is below the lower bound.
#[tokio::test]
async fn a_completed_run_whose_job_never_ends_is_given_back_after_the_time_it_may_take() {
    let (began, real) = (tokio::time::Instant::now(), std::time::Instant::now());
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
        stopped_once_asked(&hub, 1).await;
        // The run completes while its job reads in progress, and the engine reads that job once more before it reads it
        // waiting for a runner.
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        hub.github().finish_runs();
        let seen = hub.github().jobs_looked().len();
        until("a look at its jobs after the run completed", || {
            hub.github().jobs_looked().len() > seen
        })
        .await;
        hub.github().fast(
            &head,
            vec![check("lint", Outcome::Queued)],
            Some(("test-results", junit_green())),
        );
    });
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(
        said.contains(
            "- lint: GitHub still lists it as waiting for a runner, 1 second after it listed the run as completed"
        ),
        "{said}"
    );
    assert!(!said.contains("did not complete within"), "{said}");
    // The jobs were waited for the time the run may take, not given back at the first read or when the job changed.
    assert!(began.elapsed() >= Duration::from_millis(900), "{:?}", began.elapsed());
    super::assert_within_stopped(began, real);
}

// A job GitHub still lists as not ended when the wait for its run's jobs gave up says the state it is listed in and how
// long after the run was listed as completed that was, in the words of run_tests (`job_unsettled`, `state_pending`,
// `state_queued`); one not ended that no wait gave up on says it is not complete as before. Fails where the two states are
// said alike, the time is left out, or a job no wait gave up on takes the new words.
#[test]
fn a_job_listed_as_not_ended_says_its_state_and_for_how_long_and_a_job_no_wait_gave_up_on_says_not_complete() {
    let tool = tool();
    let words = tool.result.as_ref().expect("the words of the result");
    let line = |outcome, unsettled| {
        super::super::fast::job_line(
            words,
            &Check {
                unsettled,
                ..check("lint", outcome)
            },
        )
    };
    let link = "https://github.example/checks/lint";
    assert_eq!(
        line(Outcome::Pending, Some(Duration::from_secs(5))),
        format!("- lint: GitHub still lists it as in progress, 5 seconds after it listed the run as completed {link}")
    );
    assert_eq!(
        line(Outcome::Queued, Some(Duration::from_secs(0))),
        format!(
            "- lint: GitHub still lists it as waiting for a runner, 0 seconds after it listed the run as completed {link}"
        )
    );
    assert_eq!(line(Outcome::Pending, None), format!("- lint: not complete {link}"));
    assert_eq!(line(Outcome::Queued, None), format!("- lint: not complete {link}"));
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
    let verdict = hub.verdict(&head).await.unwrap().unwrap();
    // What failed is not told apart where no result was read, so a search judges the whole check.
    assert_eq!(verdict.part, Some(Part::Whole), "{verdict:?}");
    let failed = verdict.failed.expect("it failed");
    assert!(failed.contains("no result was read"), "{failed}");
    assert!(!failed.contains("): ."), "{failed}");
}

// Each full run is timed from its own asking and cancelled alone: of three full workflows, one ends within the limit and
// the other two never end, with a limit of one second; the check cancels the two at their limit and not the one that
// ended, and cancels the two together, not a limit apart as a wait that began once the first run had ended would.
// The same run with all three never ending would not tell a check that cancels every run at the limit from one that
// cancels each that is over it. Reference: the time the project's declaration gives (`ci.full.too_long`). The time
// passes on the clock stopped at the first ask of a run, so that the two cancels are a limit apart or not whatever the
// machine.
#[tokio::test]
async fn each_full_run_keeps_its_own_clock_so_the_check_is_over_after_one_limit_not_two() {
    let hub = Hub::new().with(|config| {
        super::again::two_full(config);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.workflows.push("proof.yml".to_string());
        ci.full.too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let began = tokio::time::Instant::now();
    let finishing = async {
        stopped_once_asked(&hub, 1).await;
        super::until("the three runs asked for", || hub.dispatched().len() >= 3).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("ci.yml");
    };
    let (verdict, ()) = tokio::join!(hub.verdict(&head), finishing);
    tokio::time::resume();
    let failed = verdict.unwrap().unwrap().failed;
    assert!(failed.is_some(), "runs that went over their limit fail the check");
    assert!(began.elapsed() >= Duration::from_millis(900), "{:?}", began.elapsed());
    // Each run is timed from its own asking: the two over their limit were cancelled together, not a limit apart as they
    // would be if the second's time began once the first was cancelled. The clock is stopped from the first ask, so the
    // real time between the asks does not reach the cancels.
    let cancels = hub.github().cancels_at();
    assert_eq!(cancels.len(), 2, "{cancels:?}");
    let apart = cancels[1].1.saturating_duration_since(cancels[0].1);
    assert!(
        apart < Duration::from_millis(500),
        "the two runs were cancelled {apart:?} apart"
    );
    let mut gone = super::cancelled(&hub);
    gone.sort_unstable();
    let ended = hub.run_of("ci.yml");
    let over: Vec<u64> = (1000..1003).filter(|run| *run != ended).collect();
    assert_eq!(
        gone, over,
        "each run over its limit was cancelled at its own, the one that ended was not"
    );
}
