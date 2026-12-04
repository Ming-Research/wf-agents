//! A run is given back once its jobs have ended: what the wait for them does where a job never ends, by the line of
//! the history of the workflow's own waits and by the time the run may take where it has none, where an old answer is
//! confirmed unchanged, where the wait is told to stop, what the check before a merge does with a job GitHub still lists
//! as not ended (it holds, and judges after the time the run may take), and how a result is worded where the run came to
//! nothing to count. The time a run may take is shortened, and a test that goes through it stops the clock once the runs
//! are asked for, so that it passes at once; what a test does to the fake GitHub after the engine has done something it
//! waits for with `until`, never for a time.

use std::sync::atomic::{AtomicU64, Ordering};

use decide::Obstacle;

use super::super::api::Outcome;
use super::fast::{junit_green, measured, measuring, named, timings};
use super::*;

// GitHub's list of jobs may say a job of a completed run is in progress, and then that it waits for a runner, as it does
// for a run no machine has taken, and say so for good: neither is an end, so the jobs are waited for in both states, as
// long as the time the run may take where the workflow has no history of its own waits to draw a line from, and the run
// is then given back with the job as it stands, said as GitHub lists it and how long after the run it did, not said to
// have been cancelled, since the engine cancelled nothing. The reference is the time the project's declaration gives
// (`too_long`), not the code's own. One run for both states: a wait that counts only one of them is given back when the
// job passes to the other, or at the first read, and is below the lower bound.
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
    assert!(began.elapsed() < Duration::from_secs(30), "{:?}", began.elapsed());
}

/// A stop that gives these lines, in milliseconds, of how long the jobs of a run of each workflow took to be listed as
/// ended before.
fn lines(lines: &[(&str, f64)]) -> Stop {
    let lines = lines.iter().map(|(workflow, line)| (workflow.to_string(), *line));
    Stop::never().settle_lines(std::sync::Arc::new(lines.collect()))
}

/// A clock whose time the test sets, in milliseconds since the start of 1970: the time of the machine the host reads, as
/// the host reads it to tell how long ago a run ended, and no time the test's own waits pass.
struct Set(AtomicU64);

impl service::Clock for Set {
    fn now(&self) -> Result<work::Time, String> {
        Ok(work::Time(self.0.load(Ordering::SeqCst)))
    }
}

/// The machines of a host whose clock reads this time, and the clock to set again.
fn machines_set(now: u64) -> (Arc<Set>, Arc<Machines>) {
    let clock = Arc::new(Set(AtomicU64::new(now)));
    (clock.clone(), Arc::new(Machines::new(clock)))
}

/// How many seconds the words of a job that GitHub still lists as not ended say it was so listed after its run.
fn seconds_listed(said: &str) -> u64 {
    let (_, after) = said.split_once(", ").expect("the words of a job listed as not ended");
    let (seconds, _) = after
        .split_once(" seconds after it listed the run as completed")
        .expect("the time");
    seconds.parse().expect("whole seconds")
}

// The wait for the jobs of a completed run is the line of how long the jobs of this workflow's earlier runs took to be
// listed as ended, not the time the run may take: a job that is never listed as ended is waited for the two seconds the
// line gives, of a time the run may take of forty minutes, and the result says the state GitHub lists the job in and how
// long after the run that was. The reference is the line the history gives (decision
// `a-completed-runs-jobs-are-waited-for-by-the-line-of-their-own-history`): the time passes on the clock stopped once the
// run is asked for.
#[tokio::test]
async fn a_completed_runs_jobs_are_waited_for_by_the_line_of_their_own_history_not_the_time_the_run_may_take() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "40m".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let mut stop = lines(&[("fast.yml", 2000.0)]);
    let place = hub.place();
    let asked = named(&["tools::tests::a"], &["lint"]);
    let began = tokio::time::Instant::now();
    let finishing = async {
        stopped_once_asked(&hub, 1).await;
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        hub.github().finish_runs();
    };
    let (on_branch, lock, call) = (branch(&place), Mutex::new(()), hub.call());
    let (said, ()) = tokio::join!(
        hub.host.run_tests(&on_branch, &asked, call, &lock, &mut stop),
        finishing
    );
    tokio::time::resume();
    let said = said.expect("no failure").expect("run");
    assert!(
        said.contains("- lint: GitHub still lists it as in progress, 2 seconds after it listed the run as completed"),
        "{said}"
    );
    let waited = began.elapsed();
    assert!(
        waited >= Duration::from_secs(2) && waited < Duration::from_secs(60),
        "{waited:?}, not the forty minutes a run may take"
    );
}

// An old answer GitHub keeps confirming as unchanged does not hold a completed run's result back: the jobs of a run
// that has completed are read with no entity tag of the last answer, so that the list GitHub gives now is what is read.
// The jobs ended after the last answer they were read in, and every look that sends a tag is answered as unchanged, as
// the lag of the run W397 asked for showed: given back at once, the job passed, not after the forty seconds the run may
// take.
#[tokio::test]
async fn an_old_answer_confirmed_unchanged_does_not_hold_back_the_result_of_a_completed_run() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").fast.too_long = "40s".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asked = named(&["tools::tests::a"], &["lint"]);
    let began = tokio::time::Instant::now();
    let before = std::cell::Cell::new(0);
    let (said, ()) = tokio::join!(hub.named_check(&asked), async {
        stopped_once_asked(&hub, 1).await;
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        hub.github().confirm_jobs_as_unchanged();
        hub.github()
            .fast(&head, vec![passed("lint")], Some(("test-results", junit_green())));
        before.set(hub.github().jobs_looked_afresh());
        hub.github().finish_runs();
    });
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(said.contains("- lint: passed"), "{said}");
    assert!(!said.contains("GitHub still lists it"), "{said}");
    assert!(began.elapsed() < Duration::from_secs(30), "{:?}", began.elapsed());
    assert_eq!(
        hub.github().jobs_looked_afresh(),
        before.get() + 1,
        "one look with no tag after the run completed, and the answer to it was read"
    );
}

// Where the workflow has no line and a job stays listed as not ended, the jobs are read every poll for the time the run
// may take, one request each, charged to GitHub's limit since each is sent with no entity tag: the time over the poll
// plus the first read. That is the cost the plan states in numbers (301 for the fast workflow's 25 minutes and 1,441 for
// a full workflow's 2 hours, at 5 seconds), counted here at a poll of 1 second and a time of 10 seconds. Fails where the
// reads are more or fewer, as where the poll is not slept or the wait ends at the first read.
#[tokio::test]
async fn a_job_that_stays_listed_as_not_ended_with_no_line_costs_a_request_each_poll_for_the_time_the_run_may_take() {
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").fast.too_long = "10s".to_string();
        config.fast_poll = Duration::from_secs(1);
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asked = named(&["tools::tests::a"], &["lint"]);
    let before = std::cell::Cell::new(0);
    let (said, ()) = tokio::join!(hub.named_check(&asked), async {
        stopped_once_asked(&hub, 1).await;
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        before.set(hub.github().jobs_looked_afresh());
        hub.github().finish_runs();
    });
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(said.contains("GitHub still lists it as in progress"), "{said}");
    assert_eq!(
        hub.github().jobs_looked_afresh() - before.get(),
        11,
        "a read at the start and one each second of ten"
    );
}

// A look at a completed run's jobs sends no entity tag, so GitHub cannot say it is unchanged: an answer that says so is
// refused and said, never taken as the jobs of the last look, which may be none and so read as every job ended.
// Reference: GitHub's conditional requests answer 304 only to a request that carries an entity tag.
#[tokio::test]
async fn an_answer_of_unchanged_to_a_look_at_a_completed_runs_jobs_that_sent_no_entity_tag_is_refused() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("lint")], Some(("test-results", junit_green())));
    hub.github().confirm_every_look_at_the_jobs_as_unchanged();
    let asked = named(&["tools::tests::a"], &["lint"]);
    let refused = hub.named_check(&asked).await.expect_err("refused");
    assert!(
        refused.contains("as unchanged, though it was sent no entity tag"),
        "{refused}"
    );
}

// Where the line of the history is nought, as it is where the list is hardly ever behind, a run whose job is listed as
// not ended is given back after one more read, and the result says so in the words of the job's state; asked again, the
// job ended, it says it passed. Reference: the words of run_tests (flow/agents/tools/run_tests.toml, `job_unsettled`).
#[tokio::test]
async fn a_job_listed_as_not_ended_after_one_more_read_is_said_so_and_the_call_asked_again_gives_it_passed() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let place = hub.place();
    let asked = named(&["tools::tests::a"], &["lint"]);
    let on_branch = branch(&place);
    let mut stop = lines(&[("fast.yml", 0.0)]);
    let said = (hub
        .host
        .run_tests(&on_branch, &asked, hub.call(), &Mutex::new(()), &mut stop)
        .await)
        .expect("no failure")
        .expect("run");
    assert!(
        said.contains("- lint: GitHub still lists it as in progress, 0 seconds after it listed the run as completed"),
        "{said}"
    );
    assert_eq!(hub.github().jobs_looked_afresh(), 2, "the first read, and one more");
    hub.github()
        .fast(&head, vec![passed("lint")], Some(("test-results", junit_green())));
    let mut stop = lines(&[("fast.yml", 0.0)]);
    let said = (hub
        .host
        .run_tests(&on_branch, &asked, hub.call(), &Mutex::new(()), &mut stop)
        .await)
        .expect("no failure")
        .expect("run");
    assert!(said.contains("- lint: passed"), "{said}");
}

// A measurement is waited for as a call of the fast workflow is: its job that GitHub still lists as not ended after the
// line of the history of the measure workflow's waits is said in the result with its state and the wait, in the same
// words, and the measurement is not said to have passed. Reference: the words of run_tests (`job_unsettled`).
#[tokio::test]
async fn a_measurements_job_listed_as_not_ended_after_the_line_is_said_so_in_the_result() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![check("bench", Outcome::Queued)],
        Some(("measurement", timings())),
    );
    let place = hub.place();
    let on_branch = branch(&place);
    let mut stop = lines(&[("measure.yml", 0.0)]);
    let said = (hub
        .host
        .run_tests(
            &on_branch,
            &measured(&["compare"]),
            hub.call(),
            &Mutex::new(()),
            &mut stop,
        )
        .await)
        .expect("no failure")
        .expect("run");
    assert!(
        said.contains(
            "- bench: GitHub still lists it as waiting for a runner, 0 seconds after it listed the run as completed"
        ),
        "{said}"
    );
    assert!(said.contains("not every job of it passed"), "{said}");
}

/// The verdict of the check on the commit, asked for as this round, with the line of the history this stop gives.
async fn verdict_of_round(hub: &Hub, commit: &str, asking: Asking, mut stop: Stop) -> Result<Option<Verdict>, Failed> {
    let place = hub.place();
    let main = hub.main_on_github();
    hub.host
        .verdict(&branch(&place), commit, &main, asking, &Mutex::new(()), &mut stop)
        .await
}

/// The words of a hold: the obstacle it says, and whether it is a hold.
fn held_for(failed: &Failed) -> (Option<Obstacle>, Option<Failure>) {
    (failed.hindrance.as_ref().map(|h| h.obstacle), failed.kind)
}

// The check before a merge does not judge a job GitHub lists as not ended after it listed the run as completed: it is
// held, saying the list is behind the run and which job, and runs nothing again, and asked again for the same round, the
// job ended, it passes. Reference: GitHub's own word that the run completed, which a job still in progress contradicts;
// a job not ended is no verdict on the code. The time of the machine is a stand-in clock two seconds after the run ended,
// and the time the run may take is a minute.
#[tokio::test]
async fn the_check_holds_and_does_not_judge_a_run_with_a_job_listed_as_not_ended_and_passes_once_it_is_listed_as_ended()
{
    let (_, machines) = machines_set(fake::CLOCK_START + 1000 + 2000);
    let hub = Hub::new().with(|config| config.machines = machines);
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("lint"), check("test", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asking = hub.round();
    let held = verdict_of_round(&hub, &head, asking, lines(&[("ci.yml", 0.0)]))
        .await
        .expect_err("held, not judged");
    assert_eq!(
        held_for(&held),
        (Some(Obstacle::Behind), Some(Failure::Held)),
        "{held:?}"
    );
    assert!(held.why.contains("test (in progress)"), "{held:?}");
    assert!(
        held.why.contains("https://github.example/actions/runs/1000"),
        "{held:?}"
    );
    assert_eq!(
        hub.dispatched().len(),
        1,
        "no run again, and none of the same asked for twice"
    );
    // The same round asked for again finds its run, and the job is listed as ended now.
    hub.github().fast(
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", junit_green())),
    );
    let verdict = verdict_of_round(&hub, &head, asking, lines(&[("ci.yml", 0.0)]))
        .await
        .expect("judged")
        .expect("not stopped");
    assert_eq!(verdict.failed, None);
    assert_eq!(hub.dispatched().len(), 1, "the run of the first ask was read again");
}

// The hold has an end: a job still listed as not ended once the time the run may take has passed since it ended is
// judged as it stands, as not passed, and says how long it was listed so, where before that it is held. The time the run
// may take is ten seconds, the stand-in clock five seconds after the run ended at the first ask and a minute after at the
// second, which is as far as the second is past the limit.
#[tokio::test]
async fn the_check_stops_holding_a_job_listed_as_not_ended_once_the_time_the_run_may_take_has_passed_since_it_ended() {
    let (clock, machines) = machines_set(fake::CLOCK_START + 1000 + 5000);
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").full.too_long = "10s".to_string();
        config.machines = machines;
    });
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("lint"), check("test", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asking = hub.round();
    let held = verdict_of_round(&hub, &head, asking, lines(&[("ci.yml", 0.0)]))
        .await
        .expect_err("held before the time the run may take has passed");
    assert_eq!(
        held_for(&held),
        (Some(Obstacle::Behind), Some(Failure::Held)),
        "{held:?}"
    );
    clock.0.store(fake::CLOCK_START + 1000 + 60_000, Ordering::SeqCst);
    let verdict = verdict_of_round(&hub, &head, asking, lines(&[("ci.yml", 0.0)]))
        .await
        .expect("judged")
        .expect("not stopped");
    let failed = verdict.failed.expect("a job not ended is not a pass");
    assert!(
        failed.contains("- test: GitHub still lists it as in progress, "),
        "{failed}"
    );
    assert_eq!(seconds_listed(&failed), 60, "{failed}");
}

// Where the history has no line for the workflow of a full run, the wait for its jobs is the time the run may take, and a
// job listed as not ended after it is held for the check as it is after a line: the result of what is left is the same
// either way, and the tests that waited a minute here wait the second only.
#[tokio::test]
async fn the_check_waits_the_time_a_run_may_take_where_the_workflow_has_no_line_and_then_holds() {
    let (_, machines) = machines_set(fake::CLOCK_START + 1000);
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").full.too_long = "1s".to_string();
        config.machines = machines;
    });
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("lint"), check("test", Outcome::Queued)],
        Some(("test-results", junit_green())),
    );
    let began = tokio::time::Instant::now();
    let (held, ()) = tokio::join!(verdict_of_round(&hub, &head, hub.round(), Stop::never()), async {
        stopped_once_asked(&hub, 1).await;
    });
    tokio::time::resume();
    let held = held.expect_err("held");
    assert_eq!(
        held_for(&held),
        (Some(Obstacle::Behind), Some(Failure::Held)),
        "{held:?}"
    );
    assert!(held.why.contains("test (waiting for a runner)"), "{held:?}");
    assert!(began.elapsed() >= Duration::from_millis(900), "{:?}", began.elapsed());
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
    let failed = hub.verdict(&head).await.unwrap().unwrap().failed.expect("it failed");
    assert!(failed.contains("no result was read"), "{failed}");
    assert!(!failed.contains("): ."), "{failed}");
}

// Each full run is timed from its own asking and cancelled alone: of three full workflows, one ends within the limit and
// the other two never end, with a limit of one second; the check cancels the two at their limit and not the one that
// ended, and cancels the two together, not a limit apart as a wait that began once the first run had ended would.
// The same run with all three never ending would not tell a check that cancels every run at the limit from one that
// cancels each that is over it. Reference: the time the project's declaration gives (`ci.full.too_long`). The time
// passes on the clock stopped once the three runs are asked for, so that the two cancels are a limit apart or not
// whatever the machine.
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
        stopped_once_asked(&hub, 3).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("ci.yml");
    };
    let (verdict, ()) = tokio::join!(hub.verdict(&head), finishing);
    tokio::time::resume();
    let failed = verdict.unwrap().unwrap().failed;
    assert!(failed.is_some(), "runs that went over their limit fail the check");
    assert!(began.elapsed() >= Duration::from_millis(900), "{:?}", began.elapsed());
    // Each run is timed from its own asking: the two over their limit were cancelled together, not a limit apart as they
    // would be if the second's time began once the first was cancelled. A slow machine moves both cancels together.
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

// A check that one full workflow has already failed is judged red at once, though another full workflow's run lists a job
// as not ended after it completed: a failure is not mended by waiting, and holding the verdict until the time the run may
// take has passed (two hours for a full workflow) would keep the failure from the work for that long. Reference: the
// engine's own comment on the check ("a failure is not mended by waiting") and what a hold is for, which is a job that
// may still turn out to have passed; a job of `ci.yml` that failed cannot.
#[tokio::test]
async fn the_check_is_judged_red_at_once_where_one_full_workflow_failed_though_another_lists_a_job_as_not_ended() {
    let (_, machines) = machines_set(fake::CLOCK_START + 1000 + 2000);
    let hub = Hub::new().with(|config| {
        super::again::two_full(config);
        config.machines = machines;
    });
    let head = hub.committed().await;
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), check("test", Outcome::Failed("failure".into()))],
        Some(("test-results", junit_green())),
    );
    hub.github().of_workflow(
        "slow.yml",
        &head,
        vec![check("slow", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let both = lines(&[("ci.yml", 0.0), ("slow.yml", 0.0)]);
    let judged = verdict_of_round(&hub, &head, hub.round(), both).await;
    let verdict = judged.expect("judged red, not held").expect("not stopped");
    let failed = verdict.failed.expect("a job failed");
    assert!(failed.contains("test"), "{failed}");
}

// The hold ends at the time the run may take after the run ended, to the millisecond: held up to the last millisecond
// before it, judged from it. A machine whose clock is behind the one that made the run (the run ended after the machine's
// now) is held, not judged, and the sum does not go below zero. Reference: decision
// `a-completed-runs-jobs-are-waited-for-by-the-line-of-their-own-history` ("held while less than the time the run may take
// has passed since it ended").
#[tokio::test]
async fn the_hold_ends_exactly_at_the_time_the_run_may_take_after_it_ended_and_a_clock_behind_the_run_holds() {
    let ended = fake::CLOCK_START + 1000;
    let (clock, machines) = machines_set(ended + 9_999);
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").full.too_long = "10s".to_string();
        config.machines = machines;
    });
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("lint"), check("test", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let asking = hub.round();
    for now in [ended + 9_999, ended - 500_000] {
        clock.0.store(now, Ordering::SeqCst);
        let held = verdict_of_round(&hub, &head, asking, lines(&[("ci.yml", 0.0)]))
            .await
            .expect_err("held");
        assert_eq!(held_for(&held), (Some(Obstacle::Behind), Some(Failure::Held)), "{now}");
    }
    clock.0.store(ended + 10_000, Ordering::SeqCst);
    let verdict = verdict_of_round(&hub, &head, asking, lines(&[("ci.yml", 0.0)]))
        .await
        .expect("judged at the limit")
        .expect("not stopped");
    let failed = verdict.failed.expect("a job not ended is not a pass");
    assert_eq!(seconds_listed(&failed), 10, "{failed}");
}

// The wait is never longer than the time the run may take, whatever the line of the history says: a line of ten minutes
// of a workflow whose runs may take three seconds waits the three seconds. Reference: the time the project's declaration
// gives (`ci.fast.too_long`) as the bound of any wait.
#[tokio::test]
async fn a_line_longer_than_the_time_the_run_may_take_waits_the_time_the_run_may_take() {
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").fast.too_long = "3s".to_string();
        config.fast_poll = Duration::from_secs(1);
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let mut stop = lines(&[("fast.yml", 600_000.0)]);
    let place = hub.place();
    let asked = named(&["tools::tests::a"], &["lint"]);
    let (on_branch, lock, call) = (branch(&place), Mutex::new(()), hub.call());
    let (said, ()) = tokio::join!(hub.host.run_tests(&on_branch, &asked, call, &lock, &mut stop), async {
        stopped_once_asked(&hub, 1).await;
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        hub.github().finish_runs();
    });
    tokio::time::resume();
    let said = said.expect("no failure").expect("run");
    assert!(
        said.contains("- lint: GitHub still lists it as in progress, 3 seconds after it listed the run as completed"),
        "{said}"
    );
}

// A line the history draws for another workflow is not the line of this one: the fast run waits the time the run may take
// where only `ci.yml` has a line, which is nought. Reference: the line is of a workflow's own history (decision
// `a-line-comes-from-the-history-of-its-kind`).
#[tokio::test]
async fn the_line_of_another_workflow_is_not_the_line_of_the_workflow_waited_for() {
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").fast.too_long = "2s".to_string();
        config.fast_poll = Duration::from_secs(1);
    });
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let mut stop = lines(&[("ci.yml", 0.0)]);
    let place = hub.place();
    let asked = named(&["tools::tests::a"], &["lint"]);
    let (on_branch, lock, call) = (branch(&place), Mutex::new(()), hub.call());
    let (said, ()) = tokio::join!(hub.host.run_tests(&on_branch, &asked, call, &lock, &mut stop), async {
        stopped_once_asked(&hub, 1).await;
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        hub.github().finish_runs();
    });
    tokio::time::resume();
    let said = said.expect("no failure").expect("run");
    assert!(
        said.contains("GitHub still lists it as in progress, 2 seconds after it listed the run as completed"),
        "{said}"
    );
}

// The reading of a run that waited for its jobs says how long: a run whose job is never listed as ended is read after the
// two seconds its line gives, and its reading holds those seconds, not nought. A check that was held says no reading at
// all (it judged nothing), and the ask after it, the job ended, says nought. Reference: the schema's comment on
// `timed.settled_millis` ("0 where the first read found every job ended, the time waited where the host gave the jobs as
// they stood").
#[tokio::test]
async fn the_reading_of_a_run_that_waited_says_the_wait_and_a_check_held_says_no_reading() {
    let hub = Hub::new().with(|config| config.fast_poll = Duration::from_secs(1));
    let head = hub.committed().await;
    hub.github().runs_go_on();
    hub.github().fast(
        &head,
        vec![check("lint", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = lines(&[("fast.yml", 2000.0)]).hosting(reply.hosting());
    let place = hub.place();
    let asked = named(&["tools::tests::a"], &["lint"]);
    let (on_branch, lock, call) = (branch(&place), Mutex::new(()), hub.call());
    let (waited, ()) = tokio::join!(hub.host.run_tests(&on_branch, &asked, call, &lock, &mut stop), async {
        stopped_once_asked(&hub, 1).await;
        until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
        hub.github().finish_runs();
    });
    tokio::time::resume();
    waited.expect("no failure").expect("run");
    let readings = super::ends::timed(&mut said);
    assert_eq!(readings.len(), 1, "{readings:?}");
    let settled = readings[0].settled_millis.expect("the run was read after a wait");
    assert!((2000..60_000).contains(&settled), "{settled}");
}

// A run whose jobs were listed as ended at the first read says it waited nought, though the request took time: what GitHub
// takes to answer is no wait for its list to catch up. Reference: the schema's comment on `timed.settled_millis` ("0
// where the first read found every job ended"). A look that takes 40 milliseconds is the stand-in for a request that
// takes some hundred.
#[tokio::test]
async fn a_run_whose_jobs_were_listed_as_ended_at_the_first_read_says_nought_though_the_read_took_time() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", junit_green())),
    );
    hub.github().delay_jobs(Duration::from_millis(40));
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let place = hub.place();
    let main = hub.main_on_github();
    let mut stop = lines(&[("ci.yml", 0.0)]).hosting(reply.hosting());
    (hub.host)
        .verdict(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect("judged")
        .expect("not stopped");
    let readings = super::ends::timed(&mut said);
    assert_eq!(readings.len(), 1, "{readings:?}");
    assert_eq!(readings[0].settled_millis, Some(0));
}

// A check that is held writes no reading of the run it held for, and the ask that follows, the job listed as ended at the
// first read, writes one of nought. Reference: the schema's comment on `timed.settled_millis`, and the plan's change 5 ("a
// check held for an unsettled job writes no reading").
#[tokio::test]
async fn a_check_held_for_a_job_listed_as_not_ended_keeps_no_reading_and_the_ask_after_it_keeps_one_of_nought() {
    let (_, machines) = machines_set(fake::CLOCK_START + 1000 + 2000);
    let hub = Hub::new().with(|config| config.machines = machines);
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("lint"), check("test", Outcome::Pending)],
        Some(("test-results", junit_green())),
    );
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let place = hub.place();
    let asking = hub.round();
    let main = hub.main_on_github();
    let mut stop = lines(&[("ci.yml", 0.0)]).hosting(reply.hosting());
    let held = (hub.host)
        .verdict(&branch(&place), &head, &main, asking, &Mutex::new(()), &mut stop)
        .await
        .expect_err("held");
    assert_eq!(held_for(&held).0, Some(Obstacle::Behind));
    assert_eq!(super::ends::timed(&mut said), Vec::<work::Reading>::new());
    hub.github().fast(
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", junit_green())),
    );
    let mut stop = lines(&[("ci.yml", 0.0)]).hosting(reply.hosting());
    (hub.host)
        .verdict(&branch(&place), &head, &main, asking, &Mutex::new(()), &mut stop)
        .await
        .expect("judged")
        .expect("not stopped");
    let readings = super::ends::timed(&mut said);
    assert_eq!(readings.len(), 1, "{readings:?}");
    assert_eq!(readings[0].settled_millis, Some(0));
}
