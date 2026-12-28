//! A check or a call of `run_tests` given again after the engine started again, on the GitHub host: it finds the run
//! it asked for by the value the run's name holds, waits for it or reads it where it has ended, and asks for a run
//! again only where it finds none of its own, or only cancelled ones; for the full workflows and the fast one alike,
//! and where it was told to stop, the branch its commit was pushed to is kept until the result is read.

use std::future::Future;

use super::super::fast::Request;
use super::fast::{junit_green, measured, measuring, named, timings};
use super::*;
use crate::host::Named;

/// Waits until GitHub was asked for this many runs, and fails the test where it was not within a minute, so that a test
/// that goes on from here never goes on as if it had been.
pub(super) async fn asked_for(hub: &Hub, runs: usize) {
    until(&format!("GitHub asked for {runs} runs"), || {
        hub.dispatched().len() >= runs
    })
    .await;
}

/// Drives what asks for a run until GitHub was asked for one more, and drops it there, as the engine that stops
/// drops what it waits for: the run goes on on GitHub.
pub(super) async fn cut_off<T>(hub: &Hub, asking: impl Future<Output = T>) {
    cut_off_after(hub, asking, 1).await;
}

/// The same where it asks for this many runs together, as the check does for its full workflows: they are all asked for
/// as it is first driven, so that it is dropped with all of them asked for, not one.
async fn cut_off_after<T>(hub: &Hub, asking: impl Future<Output = T>, runs: usize) {
    let before = hub.dispatched().len();
    tokio::select! {
        _ = asking => panic!("it waits for the runs it asked for"),
        () = asked_for(hub, before + runs) => {}
    }
    assert_eq!(hub.dispatched().len(), before + runs, "{runs} runs were asked for");
}

impl Hub {
    /// What the call of `run_tests` finds of the work's tests and checks, these named.
    async fn tests_asked(&self, named: &Named, call: Asking) -> Result<Option<String>, String> {
        let place = self.place();
        let branch = branch(&place);
        (self
            .host
            .run_tests(&branch, named, call, &tokio::sync::Mutex::new(()), &mut Stop::never())
            .await)
            .map_err(|failed| failed.why)
    }

    /// The verdict the round of the check finds on the commit.
    pub(super) async fn judged(&self, commit: &str, round: Asking) -> Result<Option<Verdict>, String> {
        let place = self.place();
        let (branch, main, mut stop) = (branch(&place), self.main_on_github(), Stop::never());
        let repository = Mutex::new(());
        let verdict = self
            .host
            .verdict_at(&branch, commit, &main, round, &repository, &mut stop);
        verdict.await.map_err(String::from)
    }

    /// The value of each run GitHub was asked for, in order.
    fn calls(&self) -> Vec<String> {
        (self.dispatched().into_iter())
            .filter_map(|asked| match asked {
                Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == "call"),
                _ => None,
            })
            .map(|(_, value)| value)
            .collect()
    }

    /// Finishes the runs under way once the request given again has had time to ask for another, which it must not:
    /// the engine has looked at the runs three times since the test began to watch, and asks for a run, where it asks,
    /// before it looks for it.
    async fn finished_after_a_while(&self, asked: usize) {
        for _ in 0..3 {
            passed_and_looked_again(self, Duration::ZERO).await;
        }
        assert_eq!(self.dispatched().len(), asked, "{:?}", self.dispatched());
        self.github().finish_runs();
    }
}

// The engine stopped while the full workflows ran for the check before the merge: the check, given again, asks for no
// other run, waits for the one it asked for, and that run's is its verdict.
#[tokio::test]
async fn a_check_given_again_while_its_run_goes_on_waits_for_that_run() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let round = hub.round();
    cut_off(&hub, hub.judged(&head, round)).await;
    let (verdict, ()) = tokio::join!(hub.judged(&head, round), hub.finished_after_a_while(1));
    let verdict = verdict.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    assert_eq!(
        verdict.by.as_deref(),
        Some("the full workflows of the commit (https://github.example/actions/runs/1000)")
    );
    assert_eq!(hub.dispatched().len(), 1);
}

/// The project's full workflows are `ci.yml` and `slow.yml`.
pub(super) fn two_full(config: &mut Config) {
    if let Some(ci) = config.ci.as_mut() {
        ci.full.workflows.push("slow.yml".to_string());
    }
}

// The check before the merge asks GitHub for every full workflow at once: both runs are asked for before either ends,
// so that the check takes the time of the slowest workflow, not of all of them. Where the project names the kind
// input, the input goes to every full workflow the project declares, and each of the two runs is sent the kind of a
// formal check, under the name the project gives, once, and under no other name. Each run is given exactly the
// inputs its declaration names, the work's number and the kind beside them. Fails where a full workflow is sent no
// kind, or the kind twice, or under a name the code fixes, or under another name as well, or a run lacks one of its
// inputs, or has one more.
#[tokio::test]
async fn the_check_asks_for_every_full_workflow_at_once_with_its_kind_and_inputs() {
    let hub = Hub::new().with(two_full).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.kind_input = "run_kind".to_string();
        ci.full.work_input = "work".to_string();
    });
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let (verdict, ()) = tokio::join!(hub.judged(&head, hub.round()), hub.finished_after_a_while(2));
    let verdict = verdict.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    let by = verdict.by.expect("the runs are said");
    for run in ["runs/1000", "runs/1001"] {
        assert!(by.contains(run), "{by}");
    }
    assert_eq!(hub.dispatched().len(), 2);
    for workflow in ["ci.yml", "slow.yml"] {
        assert_eq!(
            values_named(&hub, workflow, "run_kind"),
            [vec!["check".to_string()]],
            "{workflow}"
        );
        assert_eq!(
            values_named(&hub, workflow, "kind"),
            [Vec::<String>::new()],
            "{workflow}"
        );
    }
    let mut want = vec![
        ("commit".to_string(), head),
        ("call".to_string(), "<call>".to_string()),
        ("runner".to_string(), "github".to_string()),
        ("work".to_string(), WORK.0.to_string()),
        ("run_kind".to_string(), "check".to_string()),
    ];
    want.sort();
    let dispatched: Vec<Vec<(String, String)>> = (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => Some(inputs),
            _ => None,
        })
        .collect();
    assert_eq!(dispatched.len(), 2);
    for mut inputs in dispatched {
        // The call is a number each run is given, different on each run: it must be there, and is compared as "<call>".
        for (name, value) in inputs.iter_mut() {
            if name.as_str() == "call" {
                *value = "<call>".to_string();
            }
        }
        inputs.sort();
        assert_eq!(inputs, want);
    }
}

// A project with six full workflows, as Whitefoot has: all six are asked for before any ends, and each one's failed
// job is said in the order the workflows are declared, whichever order the runs were asked for or end in. Reference:
// decision `the-check-before-the-merge-is-the-full-workflows-once`, which says the check runs them together and
// judges them all; the same runs one after the other gave the declared order.
#[tokio::test]
async fn the_check_asks_for_six_full_workflows_before_any_ends_and_says_each_failed_job_in_declared_order() {
    let names = ["ci.yml", "b.yml", "c.yml", "d.yml", "e.yml", "f.yml"];
    let hub = Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.full.workflows = names.iter().map(|name| name.to_string()).collect();
    });
    let head = hub.committed().await;
    let green = Some(("test-results", junit_green()));
    // Job names none of which is the start of another, so that finding one finds that one.
    let jobs = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta"];
    for (name, job) in names.iter().zip(jobs) {
        let red = super::super::api::Outcome::Failed("failure".into());
        hub.github()
            .of_workflow(name, &head, vec![check(job, red)], green.clone());
    }
    hub.github().runs_go_on();
    // Each job is red with no failed test of its own, so each workflow is run again once as its own run ends, and, red
    // again, once on main's head, where each run judges nothing here.
    let finishing = async {
        hub.finished_after_a_while(6).await;
        asked_for(&hub, 12).await;
        hub.github().finish_runs();
        asked_for(&hub, 18).await;
        hub.github().finish_runs();
    };
    let (verdict, ()) = tokio::join!(hub.judged(&head, hub.round()), finishing);
    let failed = verdict.unwrap().expect("nothing stopped it").failed.expect("it failed");
    let at: Vec<Option<usize>> = jobs.iter().map(|job| failed.find(job)).collect();
    assert!(at.iter().all(Option::is_some), "{failed}");
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{at:?}: {failed}");
    assert_eq!(
        hub.dispatched().len(),
        18,
        "the six asked for first, each run again, and each on main's head"
    );
}

// The engine stopped while both full workflows ran: the check, given again as the same round, asks for no other run,
// waits for both, and its verdict is of both.
#[tokio::test]
async fn a_check_given_again_while_its_full_runs_go_on_waits_for_all_of_them_and_asks_for_no_other() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let round = hub.round();
    tokio::select! {
        _ = hub.judged(&head, round) => panic!("it waits for the runs it asked for"),
        () = asked_for(&hub, 2) => {}
    }
    assert_eq!(hub.dispatched().len(), 2, "both runs were asked for");
    let (verdict, ()) = tokio::join!(hub.judged(&head, round), hub.finished_after_a_while(2));
    let verdict = verdict.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    let by = verdict.by.expect("the runs are said");
    for run in ["runs/1000", "runs/1001"] {
        assert!(by.contains(run), "{by}");
    }
    assert_eq!(hub.dispatched().len(), 2);
}

// The check told to stop while both full runs go on ends with no verdict, asks for no other run and cancels none.
#[tokio::test]
async fn a_check_told_to_stop_while_its_full_runs_go_on_gives_no_verdict_and_asks_for_no_other_run() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let (place, main, repository, round) = (hub.place(), hub.main_on_github(), Mutex::new(()), hub.round());
    let stopping = async {
        asked_for(&hub, 2).await;
        held.stop(1, ());
    };
    let on_branch = branch(&place);
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop),
        stopping
    );
    assert!(verdict.expect("no failure").is_none());
    assert_eq!(hub.dispatched().len(), 2);
    assert!(!(hub.github().asked().iter()).any(|asked| matches!(asked, Asked::Cancel(_))));
}

async fn stopped_dispatch() -> (Hub, Stop, String) {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let (asked, release) = hub.github().hold_dispatch_on(&head);
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let place = hub.place();
    let on_branch = branch(&place);
    let main = hub.main_on_github();
    let repository = Mutex::new(());
    let stopping = async {
        asked.await.expect("the dispatch began");
        held.stop(1, ());
        release.send(()).expect("the dispatch still takes its reply");
    };
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop),
        stopping,
    );
    assert!(verdict.expect("no failure").is_none());
    (hub, stop, head)
}

#[tokio::test]
async fn a_dispatch_that_replies_after_the_check_stops_can_still_be_cancelled() {
    let (hub, stop, head) = stopped_dispatch().await;
    let runs = stop.ran();
    assert_eq!(runs.len(), 1);
    let going = hub.github().going_on(&head);
    assert_eq!(going.len(), 1);
    crate::host::cancel_tracked(&hub.host, &stop).await.expect("cancelled");
    assert!(hub.github().going_on(&head).is_empty());
}

#[tokio::test]
async fn stop_cleanup_does_not_repeat_an_accepted_cancellation_that_still_looks_active() {
    let (hub, stop, head) = stopped_dispatch().await;
    let cleanup = Stop::never();
    cleanup.take_ran(&stop);
    let going = hub.github().going_on(&head);
    assert_eq!(going.len(), 1);
    hub.github().hold_cancels();
    hub.host
        .cancel_ahead(&cleanup.ran(), true, &cleanup)
        .await
        .expect("the first cancellation is accepted");
    assert_eq!(hub.github().going_on(&head), going, "GitHub still lists it as going");
    crate::host::cancel_tracked(&hub.host, &cleanup)
        .await
        .expect("the accepted request stands");
    let cancelled: Vec<_> = hub
        .github()
        .asked()
        .into_iter()
        .filter_map(|asked| match asked {
            Asked::Cancel(id) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(cancelled, going);
}

#[tokio::test]
async fn stop_cleanup_clears_the_lookup_fault_when_it_cancels_the_workflow() {
    let (hub, stop, head) = stopped_dispatch().await;
    let cleanup = Stop::never();
    cleanup.take_ran(&stop);
    hub.github()
        .refuse_runs_once("ci.yml", "HTTP 503: GitHub is unavailable");
    hub.host
        .cancel_ahead(&cleanup.ran(), false, &cleanup)
        .await
        .expect_err("the first read fails");
    assert_eq!(cleanup.cancellation_problems().len(), 1);
    crate::host::cancel_tracked(&hub.host, &cleanup)
        .await
        .expect("the next read finds and cancels the workflow");
    assert!(hub.github().going_on(&head).is_empty());
    assert!(cleanup.cancellation_problems().is_empty());
}

#[tokio::test]
async fn cancelling_a_check_does_not_wait_for_a_listed_run_already_cancelled() {
    let hub = Hub::new()
        .with(two_full)
        .with(|config| config.start = Duration::from_secs(60));
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let place = hub.place();
    let on_branch = branch(&place);
    let main = hub.main_on_github();
    let repository = Mutex::new(());
    let stopping = async {
        asked_for(&hub, 2).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        held.stop(1, ());
    };
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop),
        stopping,
    );
    assert!(verdict.expect("no failure").is_none());
    let runs = stop.ran();
    assert_eq!(runs.len(), 2);
    assert!(runs.iter().all(|run| !stop.awaits_listing(run)));
    hub.host
        .cancel_ahead(&runs[..1], false, &Stop::never())
        .await
        .expect("the first run was cancelled earlier");
    assert_eq!(hub.github().going_on(&head).len(), 1);
    tokio::time::timeout(Duration::from_secs(2), crate::host::cancel_tracked(&hub.host, &stop))
        .await
        .expect("the listed run has already ended")
        .expect("the other run is cancelled");
    assert!(hub.github().going_on(&head).is_empty());
}

// The engine stopped while the full workflows ran, and one of the runs ended before it started again while the other went
// on: the check, given again as the same round, asks for no other run, waits for the one that goes on, and reads both.
// Reference: decision `the-check-before-the-merge-is-the-full-workflows-once` (each workflow once) and principle
// `effects-known-as-done`. It differs from the test with both runs going on in that one wait reads at once and the other
// waits.
#[tokio::test]
async fn a_check_given_again_after_one_full_run_ended_and_the_other_goes_on_asks_for_no_other_and_reads_both() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let round = hub.round();
    cut_off_after(&hub, hub.judged(&head, round), 2).await;
    hub.github().finish_workflow("ci.yml");
    let (verdict, ()) = tokio::join!(hub.judged(&head, round), hub.finished_after_a_while(2));
    let verdict = verdict.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    let by = verdict.by.expect("the runs are said");
    for run in ["runs/1000", "runs/1001"] {
        assert!(by.contains(run), "{by}");
    }
    assert_eq!(hub.dispatched().len(), 2);
}

// Both full runs were cancelled while the engine was stopped: the check, given again as the same round, asks for another
// run of each workflow, and its verdict is of those two, never of a cancelled one. Reference: decision
// `the-check-before-the-merge-is-the-full-workflows-once`; a cancelled run judged nothing, as the test of one request's
// run cancelled says. It differs from that test in that the two waits share the looks at the runs and the stop.
#[tokio::test]
async fn a_check_given_again_whose_full_runs_were_cancelled_asks_for_another_of_each_and_reads_those() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let round = hub.round();
    cut_off_after(&hub, hub.judged(&head, round), 2).await;
    hub.github().cancel_runs();
    let finishing = async {
        asked_for(&hub, 4).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_runs();
    };
    let (verdict, ()) = tokio::join!(hub.judged(&head, round), finishing);
    let verdict = verdict.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    let by = verdict.by.expect("the runs are said");
    for run in ["runs/1002", "runs/1003"] {
        assert!(by.contains(run), "{by}");
    }
    for run in ["runs/1000", "runs/1001"] {
        assert!(!by.contains(run), "{by}");
    }
    assert_eq!(hub.dispatched().len(), 4, "one more run of each workflow");
    let workflows: Vec<String> = (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { workflow, .. } => Some(workflow),
            _ => None,
        })
        .collect();
    let (ci, slow) = (
        workflows.iter().filter(|w| *w == "ci.yml"),
        workflows.iter().filter(|w| *w == "slow.yml"),
    );
    assert_eq!((ci.count(), slow.count()), (2, 2), "{workflows:?}");
}

/// The round after this one of the same run of the check: the check tried again.
pub(super) fn next_round(round: Asking) -> Asking {
    match round {
        Asking::Round(run, number) => Asking::Round(run, number + 1),
        call => panic!("{call:?} is no round of the check"),
    }
}

/// How many runs of this workflow GitHub was asked for.
fn asked_of(hub: &Hub, workflow: &str) -> usize {
    (hub.dispatched().into_iter())
        .filter(|asked| matches!(asked, Asked::Dispatch { workflow: w, .. } if w == workflow))
        .count()
}

// A round of the check ended with a fault of GitHub's on one workflow while the other workflow's run went on to its end:
// the round tried again on the same commit asks for no run of the workflow that ended, and asks for the one that was
// refused. Reference: decision `the-check-before-the-merge-is-the-full-workflows-once` (each workflow once) and
// principle `keep-what-was-paid-for`. Fails where each round asks for runs of its own: then the second round asks for
// both workflows again.
#[tokio::test]
async fn a_round_tried_again_after_a_fault_on_one_workflow_asks_only_for_the_workflow_it_did_not_get() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    hub.github()
        .refuse_dispatch_of("ci.yml", "HTTP 503: GitHub is down for ci.yml");
    let first_round = hub.round();
    let ending = async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("slow.yml");
    };
    let (failed, ()) = tokio::join!(hub.judged(&head, first_round), ending);
    let failed = failed.expect_err("the refused workflow fails the round");
    assert!(failed.contains("GitHub is down for ci.yml"), "{failed}");
    assert_eq!((asked_of(&hub, "ci.yml"), asked_of(&hub, "slow.yml")), (1, 1));
    hub.github().allow_dispatch_of("ci.yml");
    let again = next_round(first_round);
    let finishing = async {
        asked_for(&hub, 3).await;
        hub.github().finish_runs();
    };
    let (verdict, ()) = tokio::join!(hub.judged(&head, again), finishing);
    let verdict = verdict.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    assert_eq!(
        (asked_of(&hub, "ci.yml"), asked_of(&hub, "slow.yml")),
        (2, 1),
        "the run of slow.yml is read, not asked for again: {:?}",
        hub.dispatched()
    );
    // What the verdict is of: the run of slow.yml the first round asked for (1000) and the run of ci.yml just asked for.
    let by = verdict.by.expect("the runs are said");
    for run in ["runs/1000", "runs/1001"] {
        assert!(by.contains(run), "{by}");
    }
}

// A round of the check ended with its runs going on, as the engine's own stop leaves them: the round after it, of the
// same run, on the same commit, waits for those runs and asks for no other. Fails where each round asks for runs of its
// own: then the second round asks for two more.
#[tokio::test]
async fn a_round_tried_again_while_the_runs_of_the_round_before_go_on_waits_for_them_and_asks_for_no_other() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let first = hub.round();
    cut_off_after(&hub, hub.judged(&head, first), 2).await;
    let (verdict, ()) = tokio::join!(hub.judged(&head, next_round(first)), hub.finished_after_a_while(2));
    let verdict = verdict.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    let by = verdict.by.expect("the runs are said");
    for run in ["runs/1000", "runs/1001"] {
        assert!(by.contains(run), "{by}");
    }
    assert_eq!(hub.dispatched().len(), 2);
}

// A round of another run of the check on the same commit, and a round tried again whose runs were cancelled, ask for runs
// of their own: a check is no older run's verdict, and a cancelled run judged nothing. Reference: decision
// `the-check-before-the-merge-is-the-full-workflows-once`.
#[tokio::test]
async fn another_run_of_the_check_and_a_round_whose_earlier_runs_were_cancelled_ask_for_runs_of_their_own() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let first = hub.round();
    cut_off_after(&hub, hub.judged(&head, first), 2).await;
    hub.github().cancel_runs();
    let other_run = hub.round();
    assert_ne!(other_run, first);
    let finishing = async {
        asked_for(&hub, 4).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_runs();
    };
    let (verdict, ()) = tokio::join!(hub.judged(&head, other_run), finishing);
    let verdict = verdict.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    assert_eq!(hub.dispatched().len(), 4, "a run of each workflow for the other run");
    // The first run's own next round finds only cancelled runs of its own, and asks for the two again.
    let finishing = async {
        asked_for(&hub, 6).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_runs();
    };
    let (verdict, ()) = tokio::join!(hub.judged(&head, next_round(first)), finishing);
    assert_eq!(verdict.unwrap().expect("nothing stopped it").failed, None);
    assert_eq!(
        hub.dispatched().len(),
        6,
        "a run of each workflow, the earlier ones being cancelled"
    );
}

// The check told to stop while one full run has ended and the other goes on ends with no verdict, asks for no other run
// and cancels none. If the caller then cancels the obsolete runs, it asks only for the one still running and reports
// an unknown reply. It differs from the test with both runs going on in that one wait has ended when the stop is told.
#[tokio::test]
async fn a_check_told_to_stop_while_one_full_run_has_ended_and_the_other_goes_on_gives_no_verdict() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let (place, main, repository, round) = (hub.place(), hub.main_on_github(), Mutex::new(()), hub.round());
    let stopping = async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        passed_and_looked_again(&hub, Duration::ZERO).await;
        held.stop(1, ());
    };
    let on_branch = branch(&place);
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop),
        stopping
    );
    assert!(verdict.expect("no failure").is_none());
    assert_eq!(hub.dispatched().len(), 2);
    assert!(!(hub.github().asked().iter()).any(|asked| matches!(asked, Asked::Cancel(_))));
    let going = hub.github().going_on(&head);
    assert_eq!(going.len(), 1);
    hub.github().lose_cancel_reply();
    let failed = crate::host::cancel_tracked(&hub.host, &stop)
        .await
        .expect_err("GitHub did not confirm the cancellation");
    assert!(failed.why.contains("503"), "{failed:?}");
    crate::host::cancel_tracked(&hub.host, &stop)
        .await
        .expect("another cleanup leaves the unconfirmed request alone");
    let problems = stop.cancellation_problems();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains(&format!("GitHub run {}", going[0])));
    let cancelled: Vec<_> = hub
        .github()
        .asked()
        .into_iter()
        .filter_map(|asked| match asked {
            Asked::Cancel(id) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(cancelled, going);
}

// The check told to stop while one full workflow was refused and the other's run goes on ends with no verdict: the stop
// is what ends the round, the refusal is found again when the round is given again. Reference: acceptance 6.
#[tokio::test]
async fn a_check_told_to_stop_while_one_full_workflow_was_refused_and_the_other_goes_on_gives_no_verdict() {
    let hub = Hub::new().with(two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    hub.github().refuse_dispatch_of("ci.yml", "HTTP 422: ci.yml is refused");
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let (place, main, repository, round) = (hub.place(), hub.main_on_github(), Mutex::new(()), hub.round());
    let stopping = async {
        until("a look at the runs", || !hub.github().looked().is_empty()).await;
        held.stop(1, ());
    };
    let on_branch = branch(&place);
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop),
        stopping
    );
    assert!(verdict.expect("no failure").is_none());
}

// The engine stopped while the fast workflow ran for a call of `run_tests`: the call, given again, waits for that run;
// had the run ended meanwhile, it would read it at once.
#[tokio::test]
async fn a_call_given_again_while_its_fast_run_goes_on_waits_for_that_run_and_one_ended_is_read() {
    let hub = Hub::new().with(super::lots::with_manifest);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, Vec::new(), Some(("test-results", junit_green())));
    hub.github().runs_go_on();
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    cut_off(&hub, hub.tests_asked(&asked, call)).await;
    // The run goes on, and the commit it checks out is still on the branch pushed for the call.
    assert_eq!(hub.trials().len(), 1, "the branch is kept while the run is not read");
    let (said, ()) = tokio::join!(hub.tests_asked(&asked, call), hub.finished_after_a_while(1));
    let said = said.unwrap().expect("nothing stopped it");
    let ran =
        format!("The fast workflow ran on the commit {head} (https://github.example/actions/runs/1000): 1 of the 1");
    assert!(said.starts_with(&ran), "{said}");
    assert!(hub.trials().is_empty(), "the branch is deleted once the result is read");
    // Given again once more, the run has ended: it is read, and no other is asked for.
    let again = hub.tests_asked(&asked, call).await.unwrap().expect("read");
    assert_eq!(again, said);
    assert_eq!(hub.dispatched().len(), 1);
    assert!(hub.trials().is_empty());
    assert!(
        super::lots::manifest_inputs(&hub, "review_manifest")
            .iter()
            .all(|(_, _, value)| value.is_none())
    );
}

// The engine stopped while a measurement's run went on for a call of `run_tests`: the call, given again, finds that run
// and waits for it, asking for no other and taking no turn on the machine, and the run ended meanwhile is read once
// more without another. Another request for the machine, which the turns the engine keeps in memory would let go at
// once after the stop, waits for that run all the same, since GitHub lists it there, and asks for its own once that run
// has ended. The requests are given three looks at the runs to ask for a run they must not ask for; the one test that
// a measurement's run is found again, and that one the turns do not know of holds the machine.
#[tokio::test]
async fn a_call_given_again_while_its_measurement_goes_on_waits_for_that_run_and_another_waits_for_it_to_end() {
    let hub = Hub::new().with(super::lots::with_manifest).with(measuring).sharing();
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    hub.github().runs_go_on();
    let asked = measured(&["compare"]);
    let call = hub.call();
    cut_off(&hub, hub.tests_asked(&asked, call)).await;
    assert_eq!(hub.trials().len(), 1, "the branch is kept while the run is not read");
    let other = hub.call();
    let (said, waited, ()) = tokio::join!(hub.tests_asked(&asked, call), hub.tests_asked(&asked, other), async {
        hub.finished_after_a_while(1).await;
        asked_for(&hub, 2).await;
        hub.github().finish_runs();
    });
    let said = said.unwrap().expect("nothing stopped it");
    let ran = format!("The measurement compare ran measure.yml on the commit {head}, whose change began from ");
    assert!(said.starts_with(&ran), "{said}");
    assert!(said.contains("every job of every slice passed."), "{said}");
    assert!(
        said.contains("The jobs of slice 1, rounds 1 to 6 (https://github.example/actions/runs/1000):"),
        "{said}"
    );
    assert!(said.contains("Slice 1, 18 rows, kept"), "{said}");
    let waited = waited.unwrap().expect("nothing stopped it");
    assert!(
        waited.contains("(https://github.example/actions/runs/1001)"),
        "{waited}"
    );
    assert!(
        hub.trials().is_empty(),
        "the branches are deleted once the results are read"
    );
    let again = hub.tests_asked(&asked, call).await.unwrap().expect("read");
    assert_eq!(again, said);
    assert_eq!(hub.dispatched().len(), 2);
    assert_eq!(hub.calls().len(), 2);
    assert!(
        super::lots::manifest_inputs(&hub, "review_manifest")
            .iter()
            .all(|(_, _, value)| value.is_none())
    );
}

// The engine stopped while a measurement's run went on, and the call given again finds that run on the machine already:
// it takes no turn, so its turn is said to have ended with none taken and as one the engine did not see all of, and its
// result says its run was on the machine already. Fails where the call asks for another run, takes a turn, or says its
// turn was seen whole.
#[tokio::test]
async fn a_call_given_again_while_its_measurement_goes_on_says_its_turn_ended_unseen_and_never_taken() {
    let hub = Hub::new().with(measuring).sharing();
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    hub.github().runs_go_on();
    let asked = measured(&["compare"]);
    let call = hub.call();
    cut_off(&hub, hub.tests_asked(&asked, call)).await;
    let (mut stop, mut heard) = super::fast::hosted(call, &[]);
    let place = hub.place();
    let branch = branch(&place);
    let repository = tokio::sync::Mutex::new(());
    let (said, ()) = tokio::join!(
        hub.host.run_tests(&branch, &asked, call, &repository, &mut stop),
        hub.finished_after_a_while(1)
    );
    let said = said.unwrap().expect("nothing stopped it");
    assert!(
        said.contains(
            "The runs of slice(s) 1 were on the machine 14900k already when they were asked for, so they took no \
             turn, and how long they held it is not known. It stopped because every piece ended."
        ),
        "{said}"
    );
    assert_eq!(hub.dispatched().len(), 1, "no other run was asked for");
    let mut said = super::loads::reports(&mut heard);
    let turns = super::loads::turns_of(&mut said);
    let [turn] = &turns[..] else {
        panic!("one turn is said: {turns:?}")
    };
    assert_eq!(turn.began, None);
    assert!(turn.unseen, "{turn:?}");
    assert_eq!(turn.how, store::HoldEnd::Finished);
}

// The engine stopped while a measurement's run went on, after it had said the turn it took, and kept that turn: the
// call given again, told of the turn, finds its run on the machine already and takes the turn as its own, with the times
// it asked for it and took it. Its turn is then said to have ended as one taken and not seen whole, the result says it
// held the machine and how long it waited, and no other run is asked for. Fails where the turn is not said as taken
// before the stop, where the turn of the second request has other times, begins at none, or is not said to be unseen,
// or where the result says the run took no turn.
#[tokio::test]
async fn a_call_given_again_while_its_measurement_goes_on_takes_the_turn_the_engine_kept_before_it_stopped() {
    use service::Clock as _;
    let hub = Hub::new().with(measuring).sharing();
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    hub.github().runs_go_on();
    let asked = measured(&["compare"]);
    let call = hub.call();
    let place = hub.place();
    let branch = branch(&place);
    let repository = tokio::sync::Mutex::new(());
    let before = service::SystemClock.now().expect("the clock reads");
    let (mut first, mut first_heard) = super::fast::hosted(call, &[]);
    cut_off(&hub, hub.host.run_tests(&branch, &asked, call, &repository, &mut first)).await;
    let after = service::SystemClock.now().expect("the clock reads");
    let mut said = super::loads::reports(&mut first_heard);
    let taken = super::loads::taken_of(&mut said);
    let [taken] = &taken[..] else {
        panic!("one turn is said as taken: {taken:?}")
    };
    assert!(
        before <= taken.asked && taken.asked <= taken.began && taken.began <= after,
        "{taken:?} between {before:?} and {after:?}"
    );
    // The request, dropped as the engine stopped, says its turn ended as one that failed; the loop that keeps what is said
    // is gone with the engine, so that is not kept, and only the turn said as taken is.
    let dropped = super::loads::turns_of(&mut said);
    let [dropped] = &dropped[..] else {
        panic!("the dropped request says its turn ended: {dropped:?}")
    };
    assert_eq!(dropped.how, store::HoldEnd::Failed, "{dropped:?}");
    let (stop, mut heard) = super::fast::hosted(call, &[]);
    let mut stop = stop.turns_without_end(vec![taken.clone()]);
    let (said, ()) = tokio::join!(
        hub.host.run_tests(&branch, &asked, call, &repository, &mut stop),
        hub.finished_after_a_while(1)
    );
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.contains("It held the machine 14900k in 1 turn(s), "), "{said}");
    assert!(!said.contains("took no turn"), "{said}");
    assert_eq!(hub.dispatched().len(), 1, "no other run was asked for");
    let mut said = super::loads::reports(&mut heard);
    assert!(
        super::loads::taken_of(&mut said).is_empty(),
        "no turn was taken again: {said:?}"
    );
    let turns = super::loads::turns_of(&mut said);
    let [turn] = &turns[..] else {
        panic!("one turn is said: {turns:?}")
    };
    assert_eq!((turn.asked, turn.began), (taken.asked, Some(taken.began)));
    assert_eq!((turn.cores, turn.how), (taken.cores, store::HoldEnd::Finished));
    assert!(turn.unseen, "{turn:?}");
}

// The engine stopped while the full workflows ran for the check before the merge, and the run ended before it started
// again: the check, given again, reads that run's result.
#[tokio::test]
async fn a_check_given_again_after_its_full_run_ended_reads_that_run() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let round = hub.round();
    cut_off(&hub, hub.judged(&head, round)).await;
    hub.github().finish_runs();
    let verdict = hub.judged(&head, round).await.unwrap().expect("read");
    assert_eq!(verdict.failed, None);
    assert_eq!(
        verdict.by.as_deref(),
        Some("the full workflows of the commit (https://github.example/actions/runs/1000)")
    );
    assert_eq!(hub.dispatched().len(), 1);
}

// A run cancelled while the engine was stopped judged nothing: the request, given again, asks for another, with the
// same value, and waits for that one, never reading the cancelled one.
#[tokio::test]
async fn a_request_given_again_whose_run_was_cancelled_asks_for_another_and_waits_for_it() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, Vec::new(), Some(("test-results", junit_green())));
    hub.github().runs_go_on();
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    cut_off(&hub, hub.tests_asked(&asked, call)).await;
    hub.github().cancel_runs();
    let finishing = async {
        asked_for(&hub, 2).await;
        hub.finished_after_a_while(2).await;
    };
    let (said, ()) = tokio::join!(hub.tests_asked(&asked, call), finishing);
    let said = said.unwrap().expect("nothing stopped it");
    assert!(
        said.starts_with(&format!(
            "The fast workflow ran on the commit {head} (https://github.example/actions/runs/1001): 1 of the 1"
        )),
        "{said}"
    );
    let calls = hub.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0], calls[1], "the request asks again under its own value");
}

// The engine stopped before the request asked for its run: given again, it finds none of its own, though runs of other
// requests on the same commit are there, and asks for one.
#[tokio::test]
async fn a_request_given_again_that_finds_no_run_of_its_own_asks_for_one() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.judged(&head, hub.round()).await.unwrap().expect("judged");
    hub.tests_asked(&named(&["tools::tests::a"], &[]), hub.call())
        .await
        .unwrap()
        .expect("run");
    let verdict = hub.judged(&head, hub.round()).await.unwrap().expect("judged");
    assert_eq!(
        verdict.by.as_deref(),
        Some("the full workflows of the commit (https://github.example/actions/runs/1002)")
    );
    let calls = hub.calls();
    assert_eq!(calls.len(), 3);
    assert!(
        calls[0] != calls[1] && calls[1] != calls[2] && calls[0] != calls[2],
        "{calls:?}"
    );
}

// The value a run's name holds is worked out whole from the request: the same for the same call or run of the check,
// whatever its round, workflow and commit of the same work, whenever it is worked out, and another for any other, or for
// another installation.
#[test]
fn the_value_of_a_run_is_its_requests_own_and_the_same_whenever_it_is_worked_out() {
    let hub = Hub::new();
    let request = |work: u64, asking: Asking, commit: &'static str| Request {
        work: WorkNumber(work),
        commit,
        asking,
        again: 0,
        runs: super::super::fast::Runs::Own,
        given: no_given(),
        lot_input: None,
        reads: None,
    };
    let (call, round) = (Asking::Call(HaltId(3)), Asking::Round(RunId(3), 1));
    let value = hub.host.call(request(1, call, "c0ffee"), "ci.yml");
    assert_eq!(value, hub.host.call(request(1, call, "c0ffee"), "ci.yml"));
    assert!(
        value.len() == 32 && value.chars().all(|c| c.is_ascii_hexdigit()),
        "{value}"
    );
    for other in [
        hub.host.call(request(2, call, "c0ffee"), "ci.yml"),
        hub.host.call(request(1, Asking::Call(HaltId(4)), "c0ffee"), "ci.yml"),
        hub.host.call(request(1, round, "c0ffee"), "ci.yml"),
        hub.host
            .call(request(1, Asking::Round(RunId(4), 1), "c0ffee"), "ci.yml"),
        hub.host.call(request(1, round, "beef"), "ci.yml"),
        hub.host.call(request(1, call, "beef"), "ci.yml"),
        hub.host.call(request(1, call, "c0ffee"), "fast.yml"),
    ] {
        assert_ne!(value, other);
    }
    // A run of the check asks for each workflow once on a commit, whichever round of it asks: the round tried again
    // works out the value the round before it did, and finds the runs that round asked for.
    let of_round = |number: usize| {
        hub.host
            .call(request(1, Asking::Round(RunId(3), number), "c0ffee"), "ci.yml")
    };
    assert_eq!(of_round(1), of_round(2));
    assert_eq!(of_round(2), of_round(7));
    // A request of tests and measurements asks for two runs, each with a value of its own.
    assert_ne!(
        hub.host.call(request(1, call, "c0ffee"), "fast.yml"),
        hub.host.call(request(1, call, "c0ffee"), "measure.yml")
    );
    let elsewhere = Hub::new().with(|config| config.installation = Uuid::from_u128(7));
    assert_ne!(value, elsewhere.host.call(request(1, call, "c0ffee"), "ci.yml"));
    // A run asked for again on the same commit by the same request has a value of its own for each time, the same each time
    // it is worked out, and the first is the value the request had before a run could be asked for again.
    let nth = |again: u32| Request {
        again,
        ..request(1, call, "c0ffee")
    };
    let values: Vec<String> = (0..3).map(|again| hub.host.call(nth(again), "fast.yml")).collect();
    assert_eq!(values[0], hub.host.call(request(1, call, "c0ffee"), "fast.yml"));
    assert!(
        values[0] != values[1] && values[1] != values[2] && values[0] != values[2],
        "{values:?}"
    );
    assert_eq!(values[1], hub.host.call(nth(1), "fast.yml"));
}
