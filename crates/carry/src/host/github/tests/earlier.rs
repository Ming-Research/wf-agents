//! The runs of `ci.full.earlier_commits` a lot's check asks for on each commit before the last as it begins (decision
//! the-named-workflows-of-a-lots-earlier-commits-start-with-its-check): the search for the work that fails finds them
//! by their calls, and those no step needs are cancelled. Each test here runs a repository on disk and GitHub in
//! memory.

use std::collections::BTreeMap;

use super::again::two_full;
use super::lots::{
    assert_manifest_inputs, counted, dispatches, entries_for, manifest_inputs, under_way, with_manifest,
};
use super::*;
use crate::acts::answering::Answering;
use crate::acts::ends::write_outside;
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

fn proof_commits(hub: &Hub) -> [String; 3] {
    let mut commits = BTreeMap::new();
    for (workflow, commit, manifest) in manifest_inputs(hub, "review_manifest") {
        if workflow == PROOF {
            let manifest: serde_json::Value = serde_json::from_str(&manifest.unwrap()).unwrap();
            let count = manifest["manifest"]["works"].as_array().unwrap().len();
            commits.insert(count, commit);
        }
    }
    assert_eq!(commits.len(), 3);
    [1, 2, 3].map(|place| commits.remove(&place).unwrap())
}

#[tokio::test]
async fn a_finished_adjacent_pair_starts_the_prefix_checks_while_the_tail_is_pending() {
    use crate::acts::{
        lot::Lots,
        lots::{checked, started},
    };

    let hub = Hub::new().with(proof_early).with(with_manifest).with(|config| {
        config.ci.as_mut().expect("a declaration").full.first_checks = vec!["lint".to_string()];
    });
    let (list, places, _) = started(
        &hub.repo,
        &[
            (2, "one.txt", "One.\n"),
            (3, "two.txt", "Two.\n"),
            (4, "three.txt", "Three.\n"),
        ],
    )
    .await;
    let (lots, repository) = (Lots::default(), Mutex::new(()));
    let mut stops = [
        Stop::never(),
        Stop::never(),
        Stop::never().check_ci(RunId(list[2].0), 1, &work::Work::default()),
    ];
    hub.github().return_dispatch_details();
    hub.github().runs_go_on();
    let mut rounds = stops.iter_mut().zip(&places).zip(&list).map(|((stop, place), &work)| {
        Box::pin(checked(
            &hub.repo,
            &hub.host,
            place,
            (&lots, &list, work),
            &repository,
            stop,
        ))
    });
    let (first, second, tail) = (rounds.next().unwrap(), rounds.next().unwrap(), rounds.next().unwrap());
    let rounds = async { tokio::join!(first, second, tail) };
    let observe = async {
        tokio::time::timeout(Duration::from_secs(5), dispatches(&hub, 5))
            .await
            .expect("the tail and both earlier Proof runs were dispatched");
        let [first, second, tail] = proof_commits(&hub);
        hub.github().finish_dispatched(PROOF, &first, "success");
        hub.github().finish_dispatched(PROOF, &second, "failure");
        tokio::time::timeout(Duration::from_secs(2), dispatches(&hub, 7))
            .await
            .expect("the matching prefix must dispatch its first and remaining full checks before the tail ends");
        assert_eq!(
            counted(&hub),
            runs_of(&[
                (PROOF, &first, 1),
                ("fast.yml", &first, 1),
                ("ci.yml", &first, 1),
                (PROOF, &second, 1),
                ("fast.yml", &tail, 1),
                ("ci.yml", &tail, 1),
                (PROOF, &tail, 1),
            ]),
        );
        assert_eq!(hub.github().going_on(&tail).len(), 3);
    };
    tokio::select! {
        () = observe => {}
        results = rounds => panic!("the tail ended while its runs were pending: {results:?}"),
    }
}

// The installation guide starts only first checks and remaining full workflows. With neither to start,
// runner placement serves no request, even when two machines would be eligible for a full workflow.
#[tokio::test]
async fn a_prefix_with_no_remaining_checks_does_not_list_runners() {
    use crate::host::prefix::{Checks, Evidence};
    use std::sync::Arc;

    let hub = Hub::new().with(|config| {
        config.runners.push("nuc".into());
        let full = &mut config.ci.as_mut().unwrap().full;
        full.runners.push("nuc".into());
        full.earlier_commits = full.workflows.clone();
    });
    let github = hub.github();
    github.lists_runners(Ok(vec![]), None);
    let first = hub.committed().await;
    let entries = entries_for(&[first]);
    let main = hub.main_on_github();
    let place = hub.place();
    let manifest = crate::host::Manifest::new(&main, &entries).unwrap();
    let lot = work::PrefixCompletion {
        tail_work: 3,
        tail_run: RunId(3),
        works: vec![1, 2, 3],
    };
    let checks = Arc::new(Checks::default());
    checks.open(lot.clone());
    checks.expect(
        BTreeMap::from([("ci.yml".into(), vec!["pass".into(), "fail".into()])]),
        vec!["prefix".into(), "next".into()],
    );
    checks.read("ci.yml", |call| match call {
        "pass" => Evidence::Passed,
        "fail" => Evidence::Failed,
        _ => unreachable!(),
    });
    assert_eq!(checks.reserved_branch(0).as_deref(), Some("prefix"));
    let mut stop = Stop::never();
    stop.watch_prefixes(checks, false);
    let before = github.runners_asked();
    let notes = hub
        .host
        .start_prefix_completion(&branch(&place), manifest, hub.round(), &lot, &stop)
        .await;
    assert!(notes.is_empty(), "{notes:?}");
    assert!(hub.dispatched().is_empty());
    assert_eq!(github.runners_asked() - before, 0, "no check needs placement");
}

#[tokio::test]
async fn a_passing_tail_leaves_the_prefix_open_to_keep_and_cancel_its_late_receipt() {
    late_unused_prefix_reply(TailVerdict::Passed).await;
}

#[tokio::test]
async fn a_failed_tail_can_find_a_different_first_failure_while_the_prefix_reply_is_held() {
    late_unused_prefix_reply(TailVerdict::Failed).await;
}

#[tokio::test]
async fn relisting_with_a_prefix_reply_in_flight_only_cancels_the_original_run() {
    use crate::acts::ends::listed_round;
    use crate::acts::lots::started;
    use crate::host::github::api::{Api, DispatchInputs, DispatchReceipt};
    use service::{Message, RoundReply, Rounds};
    use store::{Dependents, First, Storage, Store};
    use work::{CheckCi, CheckCiOperation, Moment, Time};

    let hub = Hub::new().with(proof_early).with(with_manifest);
    let (list, places, _) = started(
        &hub.repo,
        &[
            (2, "one.txt", "One.\n"),
            (3, "two.txt", "Two.\n"),
            (4, "three.txt", "Three.\n"),
        ],
    )
    .await;
    let acts = crate::acts::Acts::new(
        hub.host.clone(),
        hub.repo.project.clone(),
        hub.repo.data.clone(),
        crate::git::tests::TAG.to_string(),
        crate::acts::words(),
    )
    .declared_by(service::Swap::new(crate::acts::Protecting {
        tree: "design/".into(),
        ..Default::default()
    }));
    let github = hub.github();
    github.return_dispatch_details();
    github.runs_go_on();
    let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
    let mut rounds = list.iter().zip(&places).map(|(&work, place)| {
        let mut kept = work::Work::default();
        write_outside(
            &mut kept,
            "lot",
            "Checked and merged together, in this order: W2, W3, W4.",
        );
        let at = kept.tick();
        kept.records.push_started(decide::Started {
            run: RunId(5),
            cell: "check".into(),
            at,
            because: Vec::new(),
            basis: Default::default(),
        });
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        let mut round = listed_round("check", kept, &head);
        round.work = work;
        round
    });
    let mut owner = rounds.next().unwrap();
    let run = owner.run;
    let number = owner.number;
    let first = list[0];
    let tail = list[2];
    let operations = Arc::new(std::sync::Mutex::new(Vec::new()));
    let journal = operations.clone();
    let (receipt_to, mut receipt) = tokio::sync::mpsc::unbounded_channel();
    let (returned_to, mut returned) = tokio::sync::mpsc::unbounded_channel();
    let (tail_to, mut tail_ended) = tokio::sync::mpsc::unbounded_channel();
    let pump = tokio::spawn(async move {
        let mut cancelled_run = None;
        while let Some(message) = events.recv().await {
            if let Message::HappenedAndKept {
                work,
                event:
                    engine::Event::CheckCi {
                        run: owner,
                        round,
                        operation,
                    },
                ..
            } = &message
                && *work == first
            {
                assert_eq!((*owner, *round), (run, number));
                journal.lock().unwrap().push(operation.clone());
            }
            match message {
                Message::HappenedAndKept {
                    work,
                    event:
                        engine::Event::CheckCi {
                            run: owned,
                            round,
                            operation: CheckCiOperation::DispatchReceipt { run: github_run, .. },
                        },
                    kept,
                } if work == first => {
                    assert_eq!((owned, round), (run, number));
                    receipt_to
                        .send((github_run.id, kept))
                        .expect("the test waits for the owner's receipt");
                }
                Message::HappenedAndKept {
                    work,
                    event:
                        engine::Event::CheckCi {
                            run: owned,
                            round,
                            operation: CheckCiOperation::CancelReply { id, error, .. },
                        },
                    kept,
                } if work == first => {
                    assert_eq!((owned, round), (run, number));
                    assert!(error.is_none(), "{error:?}");
                    assert!(cancelled_run.replace(id).is_none());
                    kept.send(true)
                        .expect("the original round awaits its cancellation record");
                }
                Message::HappenedAndKept { kept, .. } => kept.send(true).expect("the act waits for the write"),
                Message::Happened {
                    work,
                    event: engine::Event::Returned { run: ended, came, .. },
                } if work == first => {
                    assert_eq!(ended, run);
                    let id = cancelled_run.expect("the cancellation reply is recorded before the owner returns");
                    returned_to
                        .send((id, came))
                        .expect("the test waits for the owner's return");
                }
                Message::Happened {
                    work,
                    event: engine::Event::Returned { .. },
                } if work == tail => {
                    tail_to.send(()).expect("the test waits for the tail");
                }
                Message::Happened {
                    event: engine::Event::Failed { why, .. },
                    ..
                } => panic!("the check failed: {why}"),
                _ => {}
            }
        }
    });
    acts.give(owner.clone(), RoundReply::new(first, run, to.clone()));
    for round in rounds {
        let reply = RoundReply::new(round.work, round.run, to.clone());
        acts.give(round, reply);
    }
    tokio::time::timeout(Duration::from_secs(8), async {
        dispatches(&hub, 4).await;
        let [prefix, second, tail_commit] = proof_commits(&hub);
        let (sent, http_reply) = github.hold_dispatch_on(&prefix);
        github.finish_dispatched(PROOF, &prefix, "success");
        github.finish_dispatched(PROOF, &second, "failure");
        sent.await.expect("the prefix's HTTP request is in flight");
        hub.green(&tail_commit);
        github.finish_commit(&tail_commit);
        tail_ended
            .recv()
            .await
            .expect("the tail passes while the HTTP reply is held");

        // Both live replacement runs use the same workflow and commit as the request being cleaned up.
        let mut replacement = Vec::new();
        for call in ["replacement-formal", "replacement-borrowed"] {
            let DispatchReceipt::Run(id) = github
                .dispatch_request(
                    "ci.yml",
                    "main",
                    DispatchInputs::new(&[("commit".into(), prefix.clone()), ("call".into(), call.into())]),
                    true,
                )
                .await
                .unwrap()
            else {
                panic!("GitHub returned a run ID for {call}");
            };
            replacement.push(id);
        }
        write_outside(
            Arc::make_mut(&mut owner.kept),
            "lot",
            "Checked and merged together, in this order: W2, W3.",
        );
        let (cancel_started, cancel_reply) = github.hold_next_cancel_reply();
        acts.stop(owner.clone(), RoundReply::new(first, run, to.clone()));
        assert!(
            returned.try_recv().is_err(),
            "the stopped owner must wait for the HTTP reply"
        );
        http_reply.send(()).expect("the owner still awaits the HTTP reply");

        let (owned_id, ack) = tokio::select! {
            biased;
            _ = returned.recv() => panic!("the owner returned before the receipt was recorded"),
            got = receipt.recv() => got.expect("the original owner records the receipt"),
        };
        assert!(cancelled(&hub).is_empty(), "cleanup waits for the receipt write");
        ack.send(true).expect("the owner waits for its receipt to be kept");
        let cancelled_id = tokio::select! {
            biased;
            _ = returned.recv() => panic!("the owner returned before cleanup"),
            got = cancel_started => got.expect("the relist cancels the late run"),
        };
        assert_eq!(cancelled_id, owned_id);
        assert!(
            returned.try_recv().is_err(),
            "the owner must await the cancellation response"
        );
        let directory = tempfile::tempdir().unwrap();
        let db = directory.path().join("relisted.sqlite");
        let mut store = Store::open(&db).unwrap();
        let time = Time(fake::CLOCK_START);
        let (_, saved) = store
            .add(
                &First {
                    title: "Relisted check".into(),
                    level: None,
                    project: None,
                    depends_on: Vec::new(),
                    tags: Vec::new(),
                    continues: None,
                },
                "relisted-check",
                time,
                &work::Work::default(),
                Dependents::default(),
            )
            .unwrap();
        let mut pending = (*owner.kept).clone();
        let first_place = pending.records.written.first().unwrap().at;
        let began = pending.moments.first().unwrap().at;
        pending.moments.insert(
            0,
            Moment {
                from: first_place,
                at: began,
                launch: None,
                applied: None,
            },
        );
        let records = operations.lock().unwrap().clone();
        assert!(matches!(records.last(), Some(CheckCiOperation::Cancel { id, .. }) if *id == owned_id));
        for operation in records {
            let at = pending.tick();
            pending.keep_check_ci(CheckCi {
                run,
                round: number,
                at,
                operation,
            });
        }
        store.save(saved, &pending).unwrap();
        drop(store);
        let store = Store::open(&db).unwrap();
        let mut restarted_round = owner.clone();
        restarted_round.kept = Arc::new(store.load(saved).unwrap());
        let restarted = crate::acts::Acts::new(
            hub.host.clone(),
            hub.repo.project.clone(),
            hub.repo.data.clone(),
            crate::git::tests::TAG.into(),
            crate::acts::words(),
        )
        .declared_by(service::Swap::new(crate::acts::Protecting {
            tree: "design/".into(),
            ..Default::default()
        }));
        let (restarted_to, mut restarted_events) = tokio::sync::mpsc::unbounded_channel();
        restarted.stop(restarted_round.clone(), RoundReply::new(first, run, restarted_to));
        loop {
            match restarted_events.recv().await.unwrap() {
                Message::Happened {
                    event: engine::Event::Returned { run: owner, came, .. },
                    ..
                } => {
                    assert_eq!(owner, run);
                    assert!(came.writes.is_empty());
                    break;
                }
                Message::HappenedAndKept { .. } => {
                    panic!("cleanup must not write another intent while GitHub's reply is unknown")
                }
                _ => {}
            }
        }
        assert_eq!(cancelled(&hub), [owned_id]);
        let mut in_flight = github.going_on(&prefix);
        in_flight.sort_unstable();
        let mut expected = [replacement.clone(), vec![owned_id]].concat();
        expected.sort_unstable();
        assert_eq!(in_flight, expected);
        let cancelled_by_new = Box::pin(cancel_one_from_the_new_lot(&hub, &restarted, restarted_round)).await;
        assert!(cancel_reply.send(None).is_ok(), "cleanup still waits for GitHub");
        let (recorded, came) = returned.recv().await.expect("the old round returns after cleanup");
        assert_eq!(recorded, owned_id);
        assert!(came.writes.is_empty(), "a replaced check returns no verdict");
        assert_eq!(cancelled(&hub), [owned_id, cancelled_by_new]);
        assert_eq!(
            github.going_on(&prefix),
            replacement,
            "formal and borrowed runs of the replacement remain active"
        );
    })
    .await
    .expect("the actual relist and cleanup finish");
    drop(to);
    pump.await.unwrap();
}

/// The successor runs a new singleton lot while GitHub still owes the abandoned lot a reply.
async fn cancel_one_from_the_new_lot(
    hub: &Hub,
    acts: &crate::acts::Acts<GitHub<fake::Fake>>,
    mut round: service::Round,
) -> u64 {
    use service::{Message, RoundReply, Rounds};
    use work::CheckCiOperation;

    let old = round.run;
    round.run = RunId(old.0 + 1);
    let work = round.work;
    let kept = Arc::make_mut(&mut round.kept);
    let at = kept.tick();
    kept.records.push_abandoned(decide::Abandoned {
        run: old,
        at,
        guarded: false,
        why: None,
    });
    let list = format!("Checked and merged together, in this order: {work}.");
    write_outside(kept, "lot", &list);
    let at = kept.tick();
    kept.records.push_started(decide::Started {
        run: round.run,
        cell: round.cell.id.clone(),
        at,
        because: Vec::new(),
        basis: Default::default(),
    });
    let at = kept.tick();
    kept.records.push_rounds(decide::Round { run: round.run, at });
    kept.moments.push(work::Moment {
        from: at,
        at: work::Time(fake::CLOCK_START),
        launch: None,
        applied: None,
    });
    hub.github().attempt_of(PROOF, 0, Some(2));
    let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
    let reply = || RoundReply::new(work, round.run, to.clone());
    acts.give(round.clone(), reply());
    let mut ids = BTreeMap::new();
    while ids.len() < 2 {
        match events.recv().await.unwrap() {
            Message::HappenedAndKept {
                event: engine::Event::CheckCi { run, operation, .. },
                kept,
                ..
            } => {
                assert_eq!(run, round.run);
                if let CheckCiOperation::DispatchReceipt { workflow, run, .. } = operation {
                    ids.insert(workflow, run.id);
                }
                kept.send(true).unwrap();
            }
            Message::HappenedAndKept { kept, .. } => kept.send(true).unwrap(),
            Message::Happened {
                event: engine::Event::Failed { why, .. },
                ..
            } => panic!("the successor failed: {why}"),
            _ => {}
        }
    }
    let own = ids["ci.yml"];
    let foreign = ids[PROOF];
    write_outside(Arc::make_mut(&mut round.kept), "lot", &list);
    let reply = RoundReply::new(work, round.run, to);
    acts.stop(round.clone(), reply);
    loop {
        match events.recv().await.unwrap() {
            Message::HappenedAndKept {
                event: engine::Event::CheckCi { run, operation, .. },
                kept,
                ..
            } => {
                assert_eq!(run, round.run);
                if let CheckCiOperation::Cancel { id, attempt, .. } = operation {
                    assert_eq!((id, attempt), (own, 1));
                }
                kept.send(true).unwrap();
            }
            Message::HappenedAndKept { kept, .. } => kept.send(true).unwrap(),
            Message::Happened {
                event: engine::Event::Returned { came, .. },
                ..
            } => {
                assert!(came.writes.is_empty());
                break;
            }
            Message::Happened {
                event: engine::Event::Failed { why, .. },
                ..
            } => panic!("the successor failed: {why}"),
            _ => {}
        }
    }
    assert!(cancelled(hub).contains(&own));
    assert!(!cancelled(hub).contains(&foreign));
    own
}

#[tokio::test]
async fn a_held_tail_leaves_the_prefix_open_to_keep_and_cancel_its_late_receipt() {
    late_unused_prefix_reply(TailVerdict::Held).await;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TailVerdict {
    Passed,
    Failed,
    Held,
}

async fn late_unused_prefix_reply(tail_verdict: TailVerdict) {
    let failing = tail_verdict == TailVerdict::Failed;
    let held = tail_verdict == TailVerdict::Held;
    use crate::acts::{
        lot::{Act, Lots},
        lots::{checked, started},
    };
    use work::CheckCiOperation::{Dispatch, DispatchReceipt};

    let hub = Hub::new().with(proof_early).with(with_manifest);
    let (list, places, main) = started(
        &hub.repo,
        &[
            (2, "one.txt", "One.\n"),
            (3, "two.txt", "Two.\n"),
            (4, "three.txt", "Three.\n"),
        ],
    )
    .await;
    let (lots, repository) = (Lots::default(), Mutex::new(()));
    let inspecting = lots
        .place(Act::Check, Some(&list), list[0])
        .expect("the first work is in the lot");
    let (relisted, old_list) = tokio::sync::watch::channel(false);
    let mut kept = work::Work::default();
    let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
    let (first_run, tail_run) = (RunId(list[0].0), RunId(list[2].0));
    let hosting = service::RoundReply::new(list[0], first_run, to).hosting();
    let mut stops = [
        Stop::never().hosting(hosting).check_ci(first_run, 1, &kept),
        Stop::told_by(old_list.clone()),
        Stop::told_by(old_list),
    ];
    hub.github().return_dispatch_details();
    hub.github().runs_go_on();
    let mut rounds = stops.iter_mut().zip(&places).zip(&list).map(|((stop, place), &work)| {
        Box::pin(checked(
            &hub.repo,
            &hub.host,
            place,
            (&lots, &list, work),
            &repository,
            stop,
        ))
    });
    let (first, second, tail) = (rounds.next().unwrap(), rounds.next().unwrap(), rounds.next().unwrap());
    let (tail_finished, wait_for_tail) = tokio::sync::oneshot::channel();
    let tail = async {
        let result = tail.await.unwrap();
        if failing {
            assert!(result.is_none(), "the tail waits for the list to change");
        } else {
            let result = result.unwrap();
            assert!(result.failed.is_none(), "{result:?}");
            assert_eq!(result.held.is_some(), held, "{result:?}");
            tail_finished.send(()).unwrap();
        }
    };
    let owner_done = std::cell::Cell::new(false);
    let first = async {
        let result = first.await.unwrap().unwrap();
        assert_eq!(result.failed.is_some(), failing, "{result:?}");
        assert_eq!(result.held.is_some(), held, "{result:?}");
        owner_done.set(true);
        if failing {
            relisted.send(true).unwrap();
        }
    };
    let observe = async {
        dispatches(&hub, 4).await;
        let [first, second, tail] = proof_commits(&hub);
        let (sent, reply) = hub.github().hold_dispatch_on(&first);
        hub.github().finish_dispatched(PROOF, &first, "success");
        hub.github().finish_dispatched(PROOF, &second, "failure");
        sent.await.expect("the prefix sent its remaining workflow");
        hub.green(&tail);
        let search_cancellations = if failing {
            let settings = hub.host.given_cell();
            let mut given = (*settings.get()).clone();
            given.ci.as_mut().expect("a declaration").full.kind_input = "kind".into();
            settings.set(given);
            hub.green(&main);
            red_on(&hub, "ci.yml", &[first.clone(), tail.clone()]);
            let (first_step, second_step) = loop {
                hub.github().finish_commit(&tail);
                hub.github().finish_commit(&main);
                let first_runs = hub.github().going_on(&first);
                let second_runs = hub.github().going_on(&second);
                if let ([first_step], [second_step]) = (first_runs.as_slice(), second_runs.as_slice()) {
                    break (*first_step, *second_step);
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            };
            // Only the first CI search step gets a verdict. Both Proof listings already ended.
            use super::super::{
                fast::{Request, Runs},
                lot::LotInput,
            };
            let entries = inspecting
                .gather
                .read(|shared| shared.entries.values().cloned().collect::<Vec<_>>());
            let given = hub.host.given();
            for (count, id, commit) in [(1, first_step, &first), (2, second_step, &second)] {
                let manifest = crate::host::Manifest::new(&main, &entries[..count]).unwrap();
                let input = LotInput::new("review_manifest", manifest).unwrap();
                let request = Request {
                    work: list[2],
                    commit,
                    asking: Asking::Round(tail_run, 1),
                    again: 0,
                    runs: Runs::Search,
                    given: &given,
                    lot_input: Some(&input),
                    reads: None,
                };
                let (workflow, title, on) = hub.github().dispatch_identity(id).unwrap();
                assert_eq!((&workflow[..], &on), ("ci.yml", commit));
                assert!(title.contains(&hub.host.call(request, &workflow)), "{title}");
            }
            loop {
                hub.github().finish_commit(&first);
                hub.github().finish_commit(&main);
                if let Some(judged) = inspecting.gather.read(|state| state.judged.clone()) {
                    assert_eq!(judged.red.as_ref().map(|(at, _)| *at), Some(0), "{:?}", judged.last);
                    assert_eq!(judged.last.part, Some(Part::Workflows(vec!["ci.yml".into()])));
                    break;
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            vec![second_step]
        } else {
            if held {
                red_on(&hub, "ci.yml", &[tail.clone(), main.clone()]);
                let finish = async {
                    loop {
                        hub.github().finish_commit(&tail);
                        hub.github().finish_commit(&main);
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                };
                tokio::select! {
                    ended = wait_for_tail => ended.expect("the tail is held before the prefix receipt"),
                    () = finish => unreachable!("the finishing continues until the verdict"),
                }
                let judged = inspecting
                    .gather
                    .read(|state| state.judged.clone())
                    .expect("the lot has a verdict");
                assert!(judged.red.is_none() && judged.last.held.is_some(), "{:?}", judged.last);
                let counts = counted(&hub);
                assert!(!counts.contains_key(&("ci.yml".into(), first.clone())));
                assert!(!counts.contains_key(&("ci.yml".into(), second.clone())));
            } else {
                hub.github().finish_commit(&tail);
                wait_for_tail
                    .await
                    .expect("the tail finishes before the prefix receipt");
            }
            Vec::new()
        };
        assert!(!owner_done.get(), "the prefix's round still owns the response");
        assert_eq!(
            cancelled(&hub),
            search_cancellations,
            "only the unused CI search step may be cancelled before the response"
        );
        reply.send(()).unwrap();
        search_cancellations
    };
    let checking = async {
        let ((), second, (), outcome) = tokio::join!(first, second, tail, observe);
        let second = second.unwrap();
        if failing {
            assert!(second.is_none(), "the second work waits for the list to change");
        } else {
            let second = second.unwrap();
            assert!(second.failed.is_none());
            assert_eq!(second.held.is_some(), held);
        }
        outcome
    };
    let mut expected_cancelled = tokio::time::timeout(
        Duration::from_secs(5),
        super::lots::keep_check_operations(checking, &mut events, &mut kept),
    )
    .await
    .expect("the tail and prefix rounds end");
    let mut kept_calls = kept.check_ci_of(first_run).filter_map(|entry| match &entry.operation {
        Dispatch {
            call,
            prefix_completion: Some(lot),
            ..
        } => {
            assert_eq!(lot.tail_run, tail_run);
            Some(call)
        }
        _ => None,
    });
    let call = kept_calls.next().expect("the prefix intent was kept");
    assert!(kept_calls.next().is_none());
    drop(kept_calls);
    let receipt = kept
        .check_ci_of(first_run)
        .find_map(|entry| match &entry.operation {
            DispatchReceipt {
                call: received, run, ..
            } if received == call => Some(run.id),
            _ => None,
        })
        .expect("the receipt was kept by the original owner");
    if failing {
        assert_eq!(hub.host.given().ci.as_ref().unwrap().full.kind_input, "kind");
        let original = hub
            .dispatched()
            .into_iter()
            .find_map(|asked| match asked {
                Asked::Dispatch { inputs, .. }
                    if inputs.iter().any(|(name, value)| name == "call" && value == call) =>
                {
                    Some(inputs)
                }
                _ => None,
            })
            .expect("the dispatch whose reply was held");
        assert!(
            original.iter().all(|(name, _)| name != "kind"),
            "the saved receipt is for the original inputs"
        );
    }
    expected_cancelled.push(receipt);
    assert_eq!(
        cancelled(&hub),
        expected_cancelled,
        "the reply adds only the cancellation of the unused prefix run"
    );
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
                .send(Some(super::super::api::CancelReply::Refused(
                    crate::host::Failed::refused(reason)
                )))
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
