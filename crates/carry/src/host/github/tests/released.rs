//! Formal release using the workflow identities and partial readings of Whitefoot W2287.

use std::collections::BTreeSet;

use super::super::api::DispatchInputs;
use super::*;
use crate::acts::ends::{listed_round, write_outside};
use decide::{Abandoned, Pause, Pauser, Round as Began, Started};
use engine::Event;
use service::{Message, RoundReply, Rounds};
use store::{Dependents, First, Storage, Store};
use work::{CheckCi, CheckCiOperation, Moment, Time, Timed, Work};

const WORKFLOWS: [(&str, u64); 7] = [
    ("fast.yml", 52607645424),
    ("gate.yml", 52607676618),
    ("io-hosts.yml", 52607677687),
    ("sanitizers.yml", 52607677797),
    ("proof.yml", 52607677538),
    ("map-sanitizers.yml", 52607678095),
    ("design-readiness.yml", 52607678265),
];
const LAST: u64 = WORKFLOWS[6].1;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Original {
    AllReceipts,
    MissingReceipt,
    SixDispatches,
}

impl Original {
    fn missing_receipt(self) -> bool {
        self == Self::MissingReceipt
    }
}

#[test]
fn a_released_formal_check_rereads_the_seven_original_whitefoot_runs() {
    run_release(Original::AllReceipts);
}

#[test]
fn a_released_formal_check_discovers_the_seventh_whitefoot_run_without_a_post() {
    run_release(Original::MissingReceipt);
}

#[test]
fn a_second_release_rereads_whitefoot_runs_dispatched_by_two_formal_checks() {
    run_release(Original::SixDispatches);
}

#[derive(Clone, Copy)]
enum CheckPoint {
    Original(Original),
    Complete,
    BeforeVerdict,
}

fn run_release(original: Original) {
    // The carrier and the SQLite driver run on the same thread here, unlike in the engine.
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(Box::pin(release(original)))
        })
        .unwrap()
        .join()
        .unwrap_or_else(|failure| std::panic::resume_unwind(failure));
}

async fn release(original: Original) {
    let hub = Hub::new().with(|config| {
        let full = &mut config.ci.as_mut().unwrap().full;
        full.first_checks = vec!["lint".into()];
        full.workflows = WORKFLOWS[1..].iter().map(|(workflow, _)| (*workflow).into()).collect();
        full.precheck = vec!["precheck.yml".into()];
        config.machines = Arc::new(super::super::machines::Machines::new(Arc::new(
            service::TokioClock::new(Time(fake::CLOCK_START)),
        )));
    });
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let github = hub.github();
    github.first_dispatch_ids(&WORKFLOWS);
    github.return_dispatch_details();
    for ((workflow, _), count) in WORKFLOWS.into_iter().zip([2, 4, 3, 3, 4, 2, 1]) {
        let jobs = std::iter::once(passed("lint"))
            .chain((1..count).map(|n| passed(&format!("job {n}"))))
            .collect();
        github.default_workflow_results(workflow, (jobs, Some(("test-results", fast::junit_green()))));
    }
    github.default_workflow_results(
        "precheck.yml",
        (vec![passed("lint")], Some(("test-results", fast::junit_green()))),
    );
    let declaration = hub.host.given_cell();
    let full = (*declaration.get()).clone();
    if original == Original::SixDispatches {
        let mut six = full.clone();
        six.ci.as_mut().unwrap().full.workflows.pop().unwrap();
        declaration.set(six);
    }

    let directory = tempfile::tempdir().unwrap();
    let db = directory.path().join("work.sqlite");
    let mut store = Store::open(&db).unwrap();
    let mut work = Work::default();
    let (_, number) = store
        .add(
            &First {
                title: "Greet the user".into(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            },
            "whitefoot-recovery",
            Time(fake::CLOCK_START),
            &work,
            Dependents::default(),
        )
        .unwrap();
    assert_eq!(number, WORK);
    let from = write_outside(&mut work, "head", &head);
    work.moments.push(Moment {
        from,
        at: Time(fake::CLOCK_START),
        launch: None,
        applied: None,
    });
    write_outside(&mut work, "lot", "Checked and merged together, in this order: W1.");
    let [a, early, b, c] = [RunId(129), RunId(130), RunId(131), RunId(132)];
    let check = listed_round("check", Work::default(), &head);
    let candidate = carry(
        &hub,
        &mut store,
        &mut work,
        check.clone(),
        a,
        CheckPoint::Original(original),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(readings(&work, a), WORKFLOWS[..6].iter().map(|(_, id)| *id).collect());
    assert_eq!(
        work.timed
            .iter()
            .filter(|reading| reading.reading.asking == "run/129/round/1")
            .flat_map(|reading| &reading.reading.jobs)
            .filter(|job| job.passed == Some(true))
            .count(),
        18
    );
    assert_eq!(
        hub.dispatched().len(),
        if original == Original::SixDispatches { 6 } else { 7 }
    );
    let old_posts = hub.dispatched().len();
    declaration.set(full);

    released(&mut work, a);
    let ask = format!("Check {head} before its turn, on top of main alone, on main at {main}.");
    let precheck = crate::acts::precheck_tests::round(&ask, None);
    write_outside(&mut work, "precheck", &ask);
    store.save(WORK, &work).unwrap();
    drop(store);
    let mut store = Store::open(&db).unwrap();
    let mut work = store.load(WORK).unwrap();
    assert!(
        carry(&hub, &mut store, &mut work, precheck, early, CheckPoint::Complete)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(hub.dispatched().len(), old_posts + 1);
    assert_eq!(readings(&work, early).len(), 1);
    assert!(work.check_ci_of(early).next().is_none());

    let mut before = github.jobs_requested_at().len();
    let point = if original == Original::SixDispatches {
        github.goes_on_from(WORKFLOWS[6].0, &candidate, 0);
        CheckPoint::BeforeVerdict
    } else {
        CheckPoint::Complete
    };
    let judged = carry(&hub, &mut store, &mut work, check.clone(), b, point).await;
    let extra: Vec<_> = hub.dispatched().into_iter().skip(old_posts + 1).collect();
    if original == Original::SixDispatches {
        assert!(judged.unwrap().is_none(), "B was stopped before its verdict");
        assert!(matches!(&extra[..], [Asked::Dispatch { workflow, .. }] if workflow == WORKFLOWS[6].0));
        released(&mut work, b);
        store.save(WORK, &work).unwrap();
        drop(store);
        let mut store = Store::open(&db).unwrap();
        let mut work = store.load(WORK).unwrap();
        assert!(handoff_is_saved(&work, b));
        assert_eq!(work.check_recovery.predecessor(b), Some(a));
        assert_eq!(work.check_recovery.dispatches(b).count(), 7);
        github.finish_workflow(WORKFLOWS[6].0);
        before = github.jobs_requested_at().len();
        assert_eq!(
            carry(&hub, &mut store, &mut work, check, c, CheckPoint::Complete)
                .await
                .unwrap(),
            Some(candidate)
        );
        assert_reads(&hub, &work, c, before, &WORKFLOWS);
        assert_eq!(hub.dispatched().len(), old_posts + 2);
    } else {
        assert_eq!(judged.unwrap(), Some(candidate));
        assert_reads(&hub, &work, b, before, &WORKFLOWS);
        assert!(extra.is_empty());
        if original == Original::MissingReceipt {
            assert!(work.check_ci_of(b).any(|entry| matches!(&entry.operation,
                CheckCiOperation::Listed { confirmed: Some(run), .. } if run.id == LAST)));
        }
    }
    assert!(cancelled(&hub).is_empty());
    assert!(github.reruns_asked().is_empty());
}

fn check_reordered_input_digest(operation: &CheckCiOperation) {
    if let CheckCiOperation::Dispatch {
        workflow,
        evidence,
        commit,
        call,
        runner,
        ..
    } = operation
        && workflow == WORKFLOWS[6].0
    {
        let inputs = [
            ("runner".into(), runner.clone().unwrap()),
            ("call".into(), call.clone()),
            ("commit".into(), commit.clone().unwrap()),
        ];
        assert_eq!(
            evidence.as_ref().unwrap().input_digest,
            DispatchInputs::new(&inputs).digest().unwrap()
        );
    }
}

fn handoff_is_saved(work: &Work, run: RunId) -> bool {
    let mut claims = BTreeSet::new();
    let mut receipt = false;
    for entry in work.check_ci_of(run) {
        match &entry.operation {
            CheckCiOperation::Claim { workflow, .. } => {
                claims.insert(workflow.as_str());
            }
            CheckCiOperation::DispatchReceipt { workflow, run, .. } if workflow == WORKFLOWS[6].0 && run.id == LAST => {
                receipt = true;
            }
            _ => {}
        }
    }
    receipt && claims == WORKFLOWS[..6].iter().map(|(name, _)| *name).collect()
}

fn readings(work: &Work, run: RunId) -> BTreeSet<u64> {
    let asking = format!("run/{}/round/1", run.0);
    work.timed
        .iter()
        .filter(|timed| timed.reading.asking == asking)
        .map(|timed| {
            assert!(timed.reading.jobs.iter().all(|job| job.passed == Some(true)));
            timed.reading.run.unwrap()
        })
        .collect()
}

fn assert_reads(hub: &Hub, work: &Work, run: RunId, after: usize, adopted: &[(&str, u64)]) {
    assert_eq!(readings(work, run), WORKFLOWS.into_iter().map(|(_, id)| id).collect());
    let reads = hub.github().jobs_requested_at();
    for (_, id) in adopted {
        assert!(
            reads[after..]
                .iter()
                .any(|read| read.id == *id && read.attempt == Some(1)),
            "run {id}"
        );
    }
}

fn released(work: &mut Work, run: RunId) {
    for (paused, by) in [(true, Pauser::Engine), (false, Pauser::Person)] {
        let at = work.tick();
        work.records.push_pauses(Pause {
            paused,
            at,
            by,
            why: paused.then(|| "The round failed. The cause: HTTP 404: Not Found.".into()),
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        });
    }
    let at = work.tick();
    work.records.push_abandoned(Abandoned {
        run,
        at,
        guarded: false,
        why: None,
    });
}

async fn carry(
    hub: &Hub,
    store: &mut Store,
    work: &mut Work,
    mut round: service::Round,
    run: RunId,
    point: CheckPoint,
) -> Result<Option<String>, String> {
    let time = Time(fake::CLOCK_START + (run.0 - 129) * 10_000);
    let at = work.tick();
    work.records.push_started(Started {
        run,
        at,
        cell: round.cell.id.clone(),
        because: Vec::new(),
        basis: Default::default(),
    });
    // The request that caused the precheck supplies the time of its candidate.
    let from = work.records.written.last().unwrap().at;
    if round.cell.act.as_deref() == Some("precheck") {
        work.moments.push(Moment {
            from,
            at: time,
            launch: None,
            applied: None,
        });
    }
    let at = work.tick();
    work.records.push_rounds(Began { run, at });
    work.moments.push(Moment {
        from: at,
        at: time,
        launch: None,
        applied: None,
    });
    round.work = WORK;
    round.run = run;
    round.kept = Arc::new(work.clone());
    let acts = crate::acts::Acts::new(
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
    let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
    let original = match point {
        CheckPoint::Original(original) => Some(original),
        _ => None,
    };
    acts.give(round.clone(), RoundReply::new(WORK, run, to.clone()));
    let mut stopped = false;
    tokio::time::timeout(Duration::from_secs(3), async {
        let mut passed = None;
        loop {
            match events.recv().await.unwrap() {
                Message::HappenedAndKept {
                    event:
                        Event::CheckCi {
                            run: owner,
                            round: number,
                            operation,
                        },
                    kept,
                    ..
                } => {
                    assert_eq!(owner, run);
                    if original == Some(Original::MissingReceipt) {
                        check_reordered_input_digest(&operation);
                    }
                    if !(original.is_some_and(Original::missing_receipt)
                        && matches!(&operation, CheckCiOperation::DispatchReceipt { run, .. } if run.id == LAST))
                    {
                        let at = work.tick();
                        work.keep_check_ci(CheckCi {
                            run,
                            round: number,
                            at,
                            operation,
                        });
                        store.save(WORK, work).unwrap();
                    }
                    kept.send(true).unwrap();
                    if !stopped && matches!(point, CheckPoint::BeforeVerdict) && handoff_is_saved(work, run) {
                        acts.stop(round.clone(), RoundReply::new(WORK, run, to.clone()));
                        stopped = true;
                    }
                }
                Message::HappenedAndKept { kept, .. } => kept.send(true).unwrap(),
                Message::Happened {
                    event: Event::Timed { reading },
                    ..
                } => {
                    if original.is_none() || reading.run != Some(LAST) {
                        let at = work.tick();
                        work.timed.push(Timed {
                            at,
                            reading: reading.normalised(),
                        });
                    }
                }
                Message::Happened {
                    event: Event::LotChecked { check },
                    ..
                } => {
                    assert!(
                        !matches!(point, CheckPoint::BeforeVerdict),
                        "B must never publish a verdict"
                    );
                    assert_eq!(check.run, run);
                    assert_eq!(check.outcome, work::LotOutcome::Passed);
                    passed = Some(check.judged.clone());
                }
                Message::Happened {
                    event: Event::Returned { run: owner, came, .. },
                    ..
                } => {
                    assert_eq!(owner, run);
                    if matches!(point, CheckPoint::BeforeVerdict) {
                        assert!(stopped, "B must stop after persisting the handoff");
                        assert!(came.writes.is_empty(), "B must never hand in a verdict");
                    } else {
                        assert!(!came.writes.is_empty());
                    }
                    store.save(WORK, work).unwrap();
                    return Ok(passed);
                }
                Message::Happened {
                    event: Event::Failed { why, .. },
                    ..
                } => return Err(why),
                _ => {}
            }
        }
    })
    .await
    .expect("the carrier completes its round")
}
