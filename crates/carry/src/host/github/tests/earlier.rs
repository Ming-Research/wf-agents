//! The runs of `ci.full.earlier_commits` a lot's check asks for on each commit before the last as it begins (decision
//! the-named-workflows-of-a-lots-earlier-commits-start-with-its-check): the search for the work that fails finds them
//! by their calls, and those no step needs are cancelled. Each test here runs a repository on disk and GitHub in
//! memory.

use std::collections::BTreeMap;

use super::again::two_full;
use super::lots::{assert_manifest_inputs, counted, dispatches, entries_for, under_way, with_manifest};
use super::*;
use crate::acts::answering::Answering;
use crate::host::{LotVerdict, Part};

/// The full workflow the project asks for on the earlier commits.
const PROOF: &str = "slow.yml";

/// The project runs `slow.yml` beside `ci.yml`, and asks for it on a lot's earlier commits.
fn proof_early(config: &mut Config) {
    two_full(config);
    let ci = config.ci.as_mut().expect("a declaration");
    ci.full.earlier_commits = vec![PROOF.to_string()];
    config.start = Duration::from_millis(100);
}

/// A lot of three commits, each made on the one before it, every run of which passes unless the test says otherwise.
async fn lot(hub: &Hub) -> [String; 3] {
    let first = hub.committed().await;
    let place = hub.place();
    let commits = [
        first,
        commit(&place.dir, "two.txt", "Two.\n"),
        commit(&place.dir, "three.txt", "Three.\n"),
    ];
    for commit in &commits {
        hub.green(commit);
    }
    hub.green(&hub.main_on_github());
    commits
}

/// Has the workflow fail on these commits, by a job with no test of its own.
fn red_on(hub: &Hub, workflow: &str, commits: &[String]) {
    for commit in commits {
        let jobs = vec![check("proof", Outcome::Failed("failure".into()))];
        let green = Some(("test-results", fast::junit_green()));
        hub.github().of_workflow(workflow, commit, jobs, green);
    }
}

/// The verdict on the lot, asked for as a round's act asks the host.
async fn judged(hub: &Hub, commits: &[String], asking: Asking, stop: &mut Stop) -> Option<LotVerdict> {
    let (to, _said) = tokio::sync::mpsc::unbounded_channel();
    let host = Answering::new(hub.host.clone(), service::RoundReply::new(WORK, RunId(1), to).teller());
    let (entries, place, main) = (entries_for(commits), hub.place(), hub.main_on_github());
    let repository = Mutex::new(());
    crate::host::lot_verdict(&host, &branch(&place), &entries, &main, (asking, &repository), stop)
        .await
        .expect("the host judges")
}

/// The verdict on the lot, while `meanwhile` acts on GitHub.
async fn judged_while<T>(hub: &Hub, commits: &[String], meanwhile: impl Future<Output = T>) -> (LotVerdict, T) {
    let mut stop = Stop::never();
    let verdict = judged(hub, commits, hub.round(), &mut stop);
    let both = async { tokio::join!(verdict, meanwhile) };
    let (verdict, seen) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the check ends");
    (verdict.expect("not stopped"), seen)
}

/// Ends every run, again and again, until the verdict is had.
async fn finishing(hub: &Hub) {
    loop {
        hub.github().finish_runs();
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// The verdict on the lot, the runs GitHub goes on with ended, again and again, once `first` is over.
async fn judged_then(hub: &Hub, commits: &[String], mut stop: Stop, first: impl Future<Output = ()>) -> LotVerdict {
    let verdict = judged(hub, commits, hub.round(), &mut stop);
    let finishing = async {
        first.await;
        finishing(hub).await;
    };
    let both = async {
        tokio::select! {
            verdict = verdict => verdict,
            () = finishing => unreachable!("the finishing never ends"),
        }
    };
    let verdict = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the check ends");
    verdict.expect("not stopped")
}

/// The numbers of the runs going on on these commits.
fn going(hub: &Hub, commits: &[String]) -> Vec<u64> {
    (commits.iter())
        .flat_map(|commit| hub.github().going_on(commit))
        .collect()
}

fn runs_of(runs: &[(&str, &String, usize)]) -> BTreeMap<(String, String), usize> {
    (runs.iter())
        .map(|&(workflow, commit, times)| ((workflow.to_string(), commit.clone()), times))
        .collect()
}

// The named workflow is asked for on both earlier commits while the last commit's runs go on. It then fails the last
// commit and the second: the search finds the early runs and asks for no second one, only the run again that any red
// workflow has. Fails where nothing is asked for before the last commit's verdict, or the search asks anew.
#[tokio::test]
async fn a_lots_earlier_commits_are_asked_for_with_the_check_and_the_search_finds_those_runs() {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    red_on(&hub, PROOF, &commits[1..]);
    hub.github().runs_go_on();
    let found = judged_then(&hub, &commits, Stop::never(), async {
        dispatches(&hub, 4).await;
        assert_eq!(hub.github().going_on(&commits[0]).len(), 1);
        assert_eq!(hub.github().going_on(&commits[1]).len(), 1);
    })
    .await;
    assert_eq!(found.red.map(|(at, _)| at), Some(1));
    let main = hub.main_on_github();
    let expected = runs_of(&[
        ("ci.yml", &commits[2], 1),
        (PROOF, &commits[2], 2),
        (PROOF, &main, 1),
        (PROOF, &commits[0], 1),
        (PROOF, &commits[1], 2),
    ]);
    assert_eq!(counted(&hub), expected);
}

// The last commit fails by the named workflow and the first commit fails it too while the second's early run goes on:
// the first is named, and the run of the second is cancelled. Fails where it is left to run, or is asked for only by the
// search.
#[tokio::test]
async fn a_search_settled_early_leaves_no_early_run_going_on() {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    red_on(&hub, PROOF, &commits);
    hub.github().goes_on_from(PROOF, &commits[1], 0);
    hub.github().goes_on_from(PROOF, &commits[2], 0);
    let mut early = Vec::new();
    let mut stop = Stop::never();
    let verdict = judged(&hub, &commits, hub.round(), &mut stop);
    // The last commit's run, and the one that runs it again, are ended; the second commit's goes on.
    let finishing = async {
        dispatches(&hub, 4).await;
        under_way(&hub, &[&commits[1], &commits[2]]).await;
        early = hub.github().going_on(&commits[1]);
        loop {
            hub.github().finish_commit(&commits[2]);
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let both = async {
        tokio::select! {
            verdict = verdict => verdict,
            () = finishing => unreachable!("the finishing never ends"),
        }
    };
    let found = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the check ends")
        .expect("not stopped");
    assert_eq!(found.red.map(|(at, _)| at), Some(0));
    assert_eq!(cancelled(&hub), early);
}

// A lot that passes cancels the early runs still going, deletes the branches they were asked for on, and does not wait
// for their end. Fails where they are left to run, or the verdict waits for them.
#[tokio::test]
async fn a_lot_that_passes_cancels_its_early_runs() {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    hub.github().goes_on_from(PROOF, &commits[0], 0);
    hub.github().goes_on_from(PROOF, &commits[1], 0);
    hub.github().goes_on_from(PROOF, &commits[2], 0);
    let (found, early) = judged_while(&hub, &commits, async {
        dispatches(&hub, 4).await;
        under_way(&hub, &[&commits[0], &commits[1], &commits[2]]).await;
        let early = going(&hub, &commits[..2]);
        hub.github().finish_commit(&commits[2]);
        early
    })
    .await;
    assert_eq!(found.red, None);
    assert_eq!(early.len(), 2);
    assert_eq!(cancelled(&hub), early);
    assert_eq!(hub.checks(), Vec::<String>::new());
}

// GitHub never lists the early runs: the lot's verdict comes all the same. Fails where the cancel waits for a run to be
// listed. The run is said to take a minute to be listed, long against the five seconds the test gives the check.
#[tokio::test]
async fn a_verdict_waits_for_no_early_run_to_be_listed() {
    let hub = Hub::new()
        .with(proof_early)
        .with(|config| config.start = Duration::from_secs(60));
    let commits = lot(&hub).await;
    hub.github().hides_runs_on(&commits[0]);
    hub.github().hides_runs_on(&commits[1]);
    hub.github().goes_on_from(PROOF, &commits[2], 0);
    let (found, ()) = judged_while(&hub, &commits, async {
        dispatches(&hub, 4).await;
        under_way(&hub, &[&commits[2]]).await;
        hub.github().finish_commit(&commits[2]);
    })
    .await;
    assert_eq!(found.red, None);
}

// The last commit's verdict comes while the first early run is being asked for: none is asked for after it, and it is
// cancelled. Fails where the early start goes on after the verdict, or leaves the run it asked for going.
#[tokio::test]
async fn a_verdict_that_comes_during_the_early_start_ends_it() {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    hub.github().goes_on_from(PROOF, &commits[0], 0);
    hub.github().goes_on_from(PROOF, &commits[2], 0);
    let (held, release) = hub.github().hold_dispatch_on(&commits[0]);
    let (found, ()) = judged_while(&hub, &commits, async {
        held.await.expect("the first early run is asked for");
        under_way(&hub, &[&commits[2]]).await;
        hub.github().finish_commit(&commits[2]);
        // The check of the last commit deletes its branch once it has its verdict; the early one's stays.
        while hub.checks().len() > 2 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        release.send(()).expect("the ask waits");
    })
    .await;
    assert_eq!(found.red, None);
    let asked = counted(&hub);
    assert_eq!(asked.get(&(PROOF.to_string(), commits[0].clone())), Some(&1));
    assert_eq!(asked.get(&(PROOF.to_string(), commits[1].clone())), None);
    assert_eq!(cancelled(&hub).len(), 1);
    assert_eq!(going(&hub, &commits[..1]), Vec::<u64>::new());
}

#[tokio::test]
async fn a_stop_after_the_tail_pass_preserves_the_late_prefix_dispatch_for_cancellation() {
    let hub = Hub::new()
        .with(proof_early)
        .with(|config| config.start = Duration::from_secs(5));
    let prefix = hub.committed().await;
    let tail = commit(&hub.place().dir, "tail.txt", "Tail.\n");
    hub.green(&prefix);
    hub.green(&tail);
    hub.github().goes_on_from(PROOF, &prefix, 0);
    hub.github().goes_on_from(PROOF, &tail, 0);
    let (asked, release) = hub.github().hold_dispatch_on(&prefix);
    let (tell, told) = tokio::sync::watch::channel(false);
    let (to, mut messages) = tokio::sync::mpsc::unbounded_channel();
    let run = decide::RunId(1);
    let mut kept = work::Work::default();
    let mut stop = Stop::told_by(told)
        .hosting(service::RoundReply::new(WORK, run, to).hosting())
        .check_ci(run, 1, &kept);
    let commits = [prefix, tail];
    let stopping = async {
        asked.await.expect("the prefix dispatch began");
        under_way(&hub, &[&commits[1]]).await;
        hub.github().finish_commit(&commits[1]);
        while hub.checks().len() > 1 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        hub.github().hide_later_runs();
        tell.send(true).expect("the round listens");
        release.send(()).expect("the prefix dispatch still waits");
    };
    let (verdict, ()) = tokio::time::timeout(Duration::from_secs(5), async {
        let checking = async { tokio::join!(judged(&hub, &commits, hub.round(), &mut stop), stopping) };
        tokio::pin!(checking);
        loop {
            tokio::select! {
                result = &mut checking => break result,
                message = messages.recv() => {
                    if let service::Message::HappenedAndKept {
                        event: engine::Event::CheckCi { run, round, operation }, kept: reply, ..
                    } = message.expect("the carrier keeps its workflow operations") {
                        let at = kept.tick();
                        kept.keep_check_ci(work::CheckCi { at, run, round, operation });
                        reply.send(true).expect("the carrier waits for the store");
                    }
                }
            }
        }
    })
    .await
    .expect("the stopped check ends");
    assert!(verdict.is_none(), "the stopped lot cannot pass");
    let going = hub.github().going_on(&commits[0]);
    assert_eq!(going.len(), 1);
    let recovered = Stop::never().check_ci(run, 1, &kept);
    let looked = hub.github().looked().len();
    let listing = async {
        while hub.github().looked().len() == looked {
            tokio::task::yield_now().await;
        }
        hub.github().lists_runs();
    };
    let (cancelled_run, ()) = tokio::time::timeout(Duration::from_secs(2), async {
        tokio::join!(crate::host::cancel_tracked(&hub.host, &recovered), listing)
    })
    .await
    .expect("the late prefix run is found");
    cancelled_run.expect("the prefix run is cancelled");
    assert_eq!(cancelled(&hub), going);
}

#[tokio::test(start_paused = true)]
async fn cancellation_reports_a_dispatch_that_git_hub_never_lists() {
    let hub = Hub::new().with(proof_early);
    let stop = Stop::never();
    stop.note_asked(PROOF, "unlisted-prefix");
    let failed = crate::host::cancel_tracked(&hub.host, &stop)
        .await
        .expect_err("the cancellation could not be confirmed");
    assert!(failed.why.contains("unlisted-prefix"), "{failed:?}");
    assert!(failed.why.contains("cancellation could not be confirmed"), "{failed:?}");
    assert_eq!(stop.cancellation_problems().len(), 1);
    assert!(stop.cancellation_problems()[0].contains(PROOF));
    assert!(stop.cancellation_problems()[0].contains("unlisted-prefix"));
}

/// The tail fails by another workflow after its comparison with main, leaving both early runs active.
async fn failing_with_unwanted_runs() -> (Hub, [String; 3], String) {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    let main = hub.main_on_github();
    red_on(&hub, "ci.yml", &commits[1..]);
    // The last commit fails only once its run on main's head has ended, so that the early runs are seen going first.
    // The last commit's check has no run going: its runs are complete as they are asked for, so no look can show one
    // going and call it off for the failure.
    hub.github().goes_on_from("ci.yml", &main, 0);
    hub.github().goes_on_from(PROOF, &commits[0], 0);
    hub.github().goes_on_from(PROOF, &commits[1], 0);
    (hub, commits, main)
}

#[tokio::test]
async fn a_failure_of_another_workflow_cancels_the_early_runs() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let (hub, commits, main) = failing_with_unwanted_runs().await;
    let github = hub.github();
    let mut stop = Stop::never();
    let cancellations = stop.cleanup();
    let entering_search = Arc::new(AtomicBool::new(false));
    stop.tells_failed(entering_search.clone());
    let verdict = judged(&hub, &commits, hub.round(), &mut stop);
    let cleanup = async {
        under_way(&hub, &[&commits[0], &commits[1], &main]).await;
        let early = going(&hub, &commits[..2]);
        assert_eq!(early.len(), 2);
        let before_search = hub.dispatched().len();
        let (first_list, release_first) = github.hold_run_list_for(PROOF);
        let (first_cancel, first_reply) = github.hold_next_cancel_reply();
        github.finish_commit(&main);

        first_list.await.expect("the first cleanup lookup starts");
        let (mut second_list, release_second) = github.hold_run_list_for(PROOF);
        tokio::task::yield_now().await;
        assert_eq!(
            second_list.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty)
        );
        release_first.send(()).expect("the first lookup is held");
        let refused = first_cancel.await.expect("the first cancellation starts");
        tokio::time::timeout(Duration::from_secs(2), second_list)
            .await
            .expect("a second fresh lookup starts while the first cancellation reply is held")
            .expect("the second cleanup lookup starts");
        assert_eq!(
            cancelled(&hub),
            [refused],
            "the second lookup is still awaiting its reply"
        );
        let (second_cancel, second_reply) = github.hold_next_cancel_reply();
        release_second.send(()).expect("the second lookup is held");
        let other = tokio::time::timeout(Duration::from_secs(2), second_cancel)
            .await
            .expect("the second cancellation starts while the first reply is held")
            .expect("the second cancellation is requested");
        assert_ne!(refused, other);
        assert_eq!(cancelled(&hub), [refused, other]);
        assert_eq!(
            hub.dispatched().len(),
            before_search,
            "both cancellation replies are held"
        );
        let reason = "HTTP 403: cancellation refused";
        assert!(
            first_reply
                .send(Some(super::super::api::CancelReply::Refused(reason.to_string())))
                .is_ok(),
            "the first cancellation waits for its reply"
        );
        let refusal = format!("GitHub run {refused}, attempt 1): {reason}");
        until_within(
            "the check records the refused cancellation",
            Duration::from_secs(2),
            || {
                cancellations
                    .cancellation_problems()
                    .iter()
                    .any(|problem| problem.ends_with(&refusal))
            },
        )
        .await;
        assert!(
            !entering_search.load(Ordering::SeqCst),
            "cleanup must finish before entering search"
        );
        assert_eq!(hub.dispatched().len(), before_search, "search waits for the last reply");
        assert!(
            second_reply.send(None).is_ok(),
            "cleanup still processes the second reply"
        );
        (early, refused)
    };
    let (found, (mut early, refused)) =
        tokio::time::timeout(Duration::from_secs(5), async { tokio::join!(verdict, cleanup) })
            .await
            .expect("the check ends");
    let found = found.expect("not stopped");
    assert!(entering_search.load(Ordering::SeqCst));
    assert_eq!(found.last.part, Some(Part::Workflows(vec!["ci.yml".to_string()])));
    assert_eq!(found.red.map(|(at, _)| at), Some(1));
    let mut requested = cancelled(&hub);
    requested.sort_unstable();
    early.sort_unstable();
    assert_eq!(requested, early);
    assert_eq!(
        going(&hub, &commits[..2]),
        [refused],
        "the other cancellation took effect"
    );
}

#[tokio::test]
async fn a_stop_during_early_run_cancellation_starts_no_search() {
    let (hub, commits, main) = failing_with_unwanted_runs().await;
    let github = hub.github();
    let (tell, told) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(told);
    let verdict = judged(&hub, &commits, hub.round(), &mut stop);
    let stopping = async {
        under_way(&hub, &[&commits[0], &commits[1], &main]).await;
        let before_search = hub.dispatched().len();
        let (cancel, reply) = github.hold_next_cancel_reply();
        github.finish_commit(&main);
        cancel.await.expect("the first cancellation starts");
        tell.send(true).expect("the check listens");
        assert!(
            reply.send(Some(super::super::api::CancelReply::Accepted)).is_ok(),
            "the cancellation waits for its reply"
        );
        before_search
    };
    let (found, before_search) =
        tokio::time::timeout(Duration::from_secs(5), async { tokio::join!(verdict, stopping) })
            .await
            .expect("the stopped check ends");
    assert!(found.is_none());
    assert_eq!(hub.dispatched().len(), before_search);

    let requested = cancelled(&hub);
    assert!(!requested.is_empty());
    let cleanup = stop.cleanup();
    crate::host::cancel_tracked(&hub.host, &cleanup)
        .await
        .expect("cleanup finishes");
    let mut cancelled = cancelled(&hub);
    cancelled.sort_unstable();
    assert_eq!(cancelled.len(), 2);
    assert_ne!(cancelled[0], cancelled[1], "cleanup keeps the accepted attempt");
    assert_eq!(hub.dispatched().len(), before_search, "cleanup dispatches nothing");
}

// An early run GitHub refuses leaves the lot's verdict what it is, and the verdict says what could not be started. Fails
// where the refusal fails or holds the check, or is not said.
#[tokio::test]
async fn an_early_run_refused_is_said_beside_the_verdict() {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    hub.github().refuse_dispatch_on(&commits[0], "HTTP 403: not allowed");
    hub.github().goes_on_from("ci.yml", &commits[2], 0);
    let (found, ()) = judged_while(&hub, &commits, async {
        // The run refused is never made.
        dispatches(&hub, 3).await;
        hub.github().finish_commit(&commits[2]);
    })
    .await;
    assert_eq!(found.red, None);
    assert_eq!(found.last.failed, None);
    assert_eq!(found.last.held, None);
    let notes = found.last.notes.join("\n");
    assert!(
        notes.contains(&commits[0]) && notes.contains("HTTP 403: not allowed"),
        "{notes}"
    );
}

// The push of the earlier commits is refused: the lot's verdict is what it is, and says what could not be started and
// why. Fails where the refusal fails or holds the check, or is not said.
#[tokio::test]
async fn a_refused_push_of_the_earlier_commits_is_said_beside_the_verdict() {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    // Only the branch of the first earlier commit ends so; the last commit's has no place after its run.
    let refused = "case \"$1\" in refs/heads/wf-check/*-0) echo 'no such branches here' >&2; exit 1;; esac\n";
    hub.github().hooked("update", refused);
    let found = judged_then(&hub, &commits, Stop::never(), async {}).await;
    assert_eq!(found.red, None);
    assert_eq!(found.last.failed, None);
    assert_eq!(found.last.held, None);
    let notes = found.last.notes.join("\n");
    assert!(
        notes.contains("earlier commits") && notes.contains("no such branches here"),
        "{notes}"
    );
    let expected = runs_of(&[("ci.yml", &commits[2], 1), (PROOF, &commits[2], 1)]);
    assert_eq!(counted(&hub), expected);
    // The push may have taken the other branch, which a pass deletes.
    assert_eq!(hub.checks(), Vec::<String>::new());
}

// A round told to stop cancels nothing, its early runs noted as the round's, which a new list of the lot cancels; the
// round given again asks for none of them a second time. Fails where a stop cancels the runs, the round's stop does not
// hold them, or a run is asked for twice.
#[tokio::test]
async fn a_round_stopped_keeps_its_early_runs_for_the_next() {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    hub.github().runs_go_on();
    let (tell, told) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(told);
    let run = RunId(1);
    let first = judged(&hub, &commits, Asking::Round(run, 1), &mut stop);
    let stopping = async {
        dispatches(&hub, 4).await;
        under_way(&hub, &[&commits[0], &commits[1], &commits[2]]).await;
        tell.send(true).expect("the check listens");
    };
    let both = async { tokio::join!(first, stopping) };
    let (found, ()) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the stop ends the round");
    assert!(found.is_none(), "{found:?}");
    assert_eq!(cancelled(&hub), Vec::<u64>::new());
    assert_eq!(stop.ran().len(), 4, "{:?}", stop.ran());

    hub.github().finish_runs();
    let mut stop = Stop::never();
    let again = judged(&hub, &commits, Asking::Round(run, 2), &mut stop).await;
    assert_eq!(again.expect("not stopped").red, None);
    assert_eq!(hub.dispatched().len(), 4, "nothing is asked for twice");
}

// The last commit fails by another workflow, so the early runs are cancelled, and the round is then told to stop for a
// new list of its lot while the search goes on: cancelling what the round's stop holds, as that stop does, waits for
// none of them. Fails where an early run already cancelled is still held, and waited for as one not listed yet. The run
// is said to take a minute to be listed, long against the five seconds the test gives the cancel.
#[tokio::test]
async fn a_new_list_during_the_search_waits_for_no_early_run_already_cancelled() {
    let hub = Hub::new()
        .with(proof_early)
        .with(|config| config.start = Duration::from_secs(60));
    let commits = lot(&hub).await;
    let main = hub.main_on_github();
    red_on(&hub, "ci.yml", &commits[1..]);
    // The last commit fails only once its run on main's head has ended, so that the early runs are seen going first.
    // The last commit's check has no run going: its runs are complete as they are asked for, so no look can show one
    // going and call it off for the failure.
    hub.github().goes_on_from("ci.yml", &main, 0);
    for commit in &commits[..2] {
        hub.github().goes_on_from(PROOF, commit, 0);
    }
    hub.github().goes_on_from("ci.yml", &commits[0], 0);
    hub.github().goes_on_from("ci.yml", &commits[1], 0);
    let (tell, told) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(told);
    let verdict = judged(&hub, &commits, hub.round(), &mut stop);
    let stopping = async {
        under_way(&hub, &[&commits[0], &commits[1], &main]).await;
        hub.github().finish_commit(&main);
        // Both steps of the search have asked for their runs.
        dispatches(&hub, 8).await;
        under_way(&hub, &[&commits[0], &commits[1]]).await;
        tell.send(true).expect("the check listens");
    };
    let both = async { tokio::join!(verdict, stopping) };
    let (found, ()) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the stop ends the round");
    assert!(found.is_none(), "{found:?}");
    let cancel = crate::host::cancel_tracked(&hub.host, &stop);
    tokio::time::timeout(Duration::from_secs(5), cancel)
        .await
        .expect("no run already cancelled is waited for")
        .expect("cancelled");
    assert_eq!(going(&hub, &commits[..2]), Vec::<u64>::new());
}

// A project that names no workflow for earlier commits has only the last commit's runs asked for. Fails where the early
// start runs without the declaration.
#[tokio::test]
async fn a_project_that_names_none_asks_only_for_the_last_commits_runs() {
    let hub = Hub::new().with(two_full);
    let commits = lot(&hub).await;
    let found = judged_then(&hub, &commits, Stop::never(), async {}).await;
    assert_eq!(found.red, None);
    let expected = runs_of(&[("ci.yml", &commits[2], 1), (PROOF, &commits[2], 1)]);
    assert_eq!(counted(&hub), expected);
}

// The lot passes while the push of its earlier commits is still under way: nothing is asked for on them, and the
// branches the push made are deleted (docs/installing.md and the change's description: a pass deletes them). Fails where
// a branch of an earlier commit stays on GitHub.
#[tokio::test]
async fn a_lot_that_passes_during_the_early_push_leaves_no_branch_of_it() {
    let hub = Hub::new().with(proof_early);
    let commits = lot(&hub).await;
    let place = hub.place();
    let go = place.dir.join("go");
    // The push of the first earlier commit's branch waits until the test lets it on, five seconds at most.
    let waits = format!(
        "case \"$1\" in refs/heads/wf-check/*-0) n=0; while [ ! -f '{}' ] && [ $n -lt 500 ]; do sleep 0.01; n=$((n+1)); done;; esac\n",
        go.display()
    );
    hub.github().hooked("update", &waits);
    let (found, ()) = judged_while(&hub, &commits, async {
        dispatches(&hub, 2).await;
        // The check of the last commit deletes its branch once it has its verdict.
        while !hub.checks().is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        std::fs::write(&go, "").expect("the push is let on");
    })
    .await;
    assert_eq!(found.red, None);
    assert_eq!(hub.dispatched().len(), 2, "nothing is asked for on the earlier commits");
    assert_eq!(hub.checks(), Vec::<String>::new());
}

// Where the project names the lot input and the kind input, each early run is sent the manifest of its own prefix, as a
// step of the search is (decision a-project-declares-one-input-for-the-lot-manifest), and the kind `check`
// (docs/installing.md). Fails where an early run lacks the manifest, carries another prefix's, or another kind.
#[tokio::test]
async fn each_early_run_is_sent_the_manifest_of_its_prefix_and_the_kind_check() {
    let hub = Hub::new().with(proof_early).with(with_manifest).with(|config| {
        config.ci.as_mut().expect("a declaration").full.kind_input = "run_kind".to_string();
    });
    let commits = lot(&hub).await;
    hub.github().goes_on_from("ci.yml", &commits[2], 0);
    let (found, ()) = judged_while(&hub, &commits, async {
        dispatches(&hub, 4).await;
        hub.github().finish_commit(&commits[2]);
    })
    .await;
    assert_eq!(found.red, None);
    assert_manifest_inputs(&hub, &commits);
    let kinds: Vec<_> = (hub.dispatched().into_iter())
        .map(|asked| {
            let Asked::Dispatch { inputs, .. } = asked else {
                panic!("{asked:?}")
            };
            (inputs.into_iter())
                .find(|(key, _)| key == "run_kind")
                .map(|(_, value)| value)
        })
        .collect();
    assert_eq!(kinds, vec![Some("check".to_string()); 4]);
}
