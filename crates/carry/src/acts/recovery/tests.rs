use super::*;
use decide::{Abandoned, Pause, Pauser, Round, Started};
use work::{CheckCi, CheckCiDispatch, CheckCiRequest, CheckCiRun, Moment};

fn start(kept: &mut Work, run: RunId, cell: &str, date: Time) {
    let at = kept.tick();
    kept.records.push_started(Started {
        run,
        cell: cell.into(),
        at,
        because: Vec::new(),
        basis: BTreeMap::new(),
    });
    let at = kept.tick();
    kept.records.push_rounds(Round { run, at });
    kept.moments.push(Moment {
        from: at,
        at: date,
        launch: None,
        applied: None,
    });
}

fn interrupt(kept: &mut Work, run: RunId) {
    for paused in [true, false] {
        let at = kept.tick();
        kept.records.push_pauses(Pause {
            paused,
            at,
            by: Pauser::Engine,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        });
    }
    let at = kept.tick();
    kept.records.push_abandoned(Abandoned {
        run,
        at,
        guarded: false,
        why: None,
    });
}

fn record(kept: &mut Work, run: RunId, operation: CheckCiOperation) {
    let at = kept.tick();
    let encoded = serde_json::to_vec(&operation).unwrap();
    kept.keep_check_ci(CheckCi {
        run,
        at,
        round: 1,
        operation: serde_json::from_slice(&encoded).unwrap(),
    });
}

fn member(kept: &Work, run: RunId, head: &str) -> Member {
    Member {
        number: WorkNumber(2287),
        run,
        cell: "check".into(),
        kept: Arc::new(kept.clone()),
        head: head.into(),
    }
}

#[tokio::test]
async fn formal_retry_startup_does_not_visit_unrelated_dispatch_groups() {
    use CheckCiOperation::{Basis, Dispatch, DispatchReceipt};

    use crate::host::github::{test_recovery_digests, tests::Hub};
    use store::{Dependents, First, Storage, Store};
    let hub = Hub::new();
    let run = RunId(1);
    let following = RunId(2);
    let fixture = |count| {
        let mut kept = Work::default();
        start(&mut kept, run, "check", Time(1_000));
        let mut at = kept.tick();
        let mut append = |kept: &mut Work, operation| {
            kept.keep_check_ci(CheckCi {
                run,
                at,
                round: 1,
                operation,
            });
            at.0 += 1;
        };
        append(
            &mut kept,
            Basis(CheckCiBasis {
                main: "main".into(),
                members: vec![CheckCiMember {
                    work: 2287,
                    run,
                    date_run: run,
                    head: "head".into(),
                    commit: "candidate".into(),
                }],
            }),
        );
        for id in 1..=count {
            let call = format!("call-{id}");
            let (wire, comparable) = test_recovery_digests(&call, &id.to_string());
            append(
                &mut kept,
                Dispatch {
                    workflow: "ci.yml".into(),
                    call: call.clone(),
                    commit: Some("candidate".into()),
                    discovery_ms: Some(100),
                    runner: Some("github".into()),
                    prefix_completion: None,
                    evidence: Some(CheckCiDispatch {
                        repository: "o/r".into(),
                        reference: "main".into(),
                        input_digest: wire,
                        request: Some(CheckCiRequest {
                            source: "main".into(),
                            call: "formal".into(),
                            role: Source::Full,
                            again: 0,
                            inputs_without_call: Some(comparable),
                        }),
                    }),
                },
            );
            append(
                &mut kept,
                DispatchReceipt {
                    workflow: "ci.yml".into(),
                    call,
                    run: CheckCiRun {
                        repository: "o/r".into(),
                        id,
                    },
                },
            );
        }
        interrupt(&mut kept, run);
        start(&mut kept, following, "check", Time(2_000));
        kept.moments[0].from = decide::Seq(1);
        kept
    };
    let reads = async |kept: &Work, data: &std::path::Path| {
        let next = member(kept, following, "head");
        let kept = next.kept.clone();
        let before = decide::entries_read();
        let choice = choose("main", [&next]).expect("the preceding check is eligible");
        assert_eq!(choice.predecessor, Some(run));
        let mut released = Stop::never().indexed_check_ci(following, 1, "check".into(), kept.clone());
        released.recover_predecessor(run);
        assert_eq!(
            crate::acts::restore_dispatch_limits(data, None, following, &kept, &released)
                .await
                .unwrap(),
            0
        );
        assert!(released.ran().is_empty());
        let handoff_reads = decide::entries_read() - before;
        let before = decide::entries_read();
        let mut stop = Stop::never().indexed_check_ci(run, 2, "check".into(), kept.clone());
        assert!(basis(&kept, run).is_some());
        assert_eq!(
            crate::acts::restore_dispatch_limits(data, None, run, &kept, &stop)
                .await
                .unwrap(),
            0
        );
        assert!(adopted(&kept, run).is_none());
        let retry_reads = decide::entries_read() - before;
        let restored_at_start = (stop.restored_dispatch_count(), released.restored_dispatch_count());
        let lookup = |stop: &mut Stop| {
            stop.set_check_source("main");
            let before = decide::entries_read();
            let restored = stop.restored_dispatch_count();
            assert!(hub.host.test_saved_formal_call("missing", stop).is_none());
            let miss_reads = decide::entries_read() - before;
            assert_eq!(stop.restored_dispatch_count(), restored);
            let before = decide::entries_read();
            let call = hub
                .host
                .test_saved_formal_call("1", stop)
                .expect("the formal request matches");
            let asking = crate::host::EarlyRun {
                workflow: "ci.yml".into(),
                call,
            };
            assert_eq!(stop.dispatch_run(&asking).unwrap().id, 1);
            let hit_reads = decide::entries_read() - before;
            (miss_reads, hit_reads, stop.restored_dispatch_count() - restored)
        };
        let retry_lookup = lookup(&mut stop);
        let handoff_lookup = lookup(&mut released);
        assert!(released.ran().is_empty(), "a lookup does not claim the run");
        (
            retry_reads,
            handoff_reads,
            restored_at_start,
            retry_lookup,
            handoff_lookup,
        )
    };
    let across_reload = async |count| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.sqlite");
        let mut store = Store::open(&path).unwrap();
        let kept = fixture(count);
        let (_, number) = store
            .add(
                &First {
                    title: "Recover a matching workflow".into(),
                    level: None,
                    project: None,
                    depends_on: Vec::new(),
                    tags: Vec::new(),
                    continues: None,
                },
                "recovery",
                Time(1_000),
                &Work::default(),
                Dependents::default(),
            )
            .unwrap();
        let before = reads(&kept, dir.path()).await;
        store.save(number, &kept).unwrap();
        drop(store);
        let loaded = Store::open(&path).unwrap().load(number).unwrap();
        assert_eq!(
            reads(&loaded, dir.path()).await,
            before,
            "reload changes the recovery reads"
        );
        before
    };
    let small = across_reload(1).await;
    let large = across_reload(1_024).await;
    assert_eq!(small.0, large.0, "current-run startup visits unrelated journal entries");
    assert_eq!(small.1, large.1, "handoff startup visits unrelated journal entries");
    assert_eq!(
        (small.2, large.2),
        ((0, 0), (0, 0)),
        "startup must defer restoring dispatch bindings"
    );
    assert_eq!(small.3, large.3, "retry lookup visits unrelated journal entries");
    assert_eq!(small.4, large.4, "predecessor lookup visits unrelated journal entries");
    assert_eq!(
        (large.3.2, large.4.2),
        (1, 1),
        "only the matching request restores a binding"
    );
}

#[tokio::test]
async fn cleanup_pages_skip_recorded_terminal_runs_and_retired_replacements() {
    use CheckCiOperation::{Dispatch, DispatchReceipt, Ended, Rerun, RerunRefused, Retire};
    let run = RunId(1);
    let mut kept = Work::default();
    for id in 1..=103 {
        let call = format!("call-{id}");
        record(
            &mut kept,
            run,
            Dispatch {
                workflow: "ci.yml".into(),
                call: call.clone(),
                commit: Some("candidate".into()),
                discovery_ms: Some(100),
                runner: Some("github".into()),
                prefix_completion: None,
                evidence: Some(CheckCiDispatch {
                    repository: "o/r".into(),
                    reference: "main".into(),
                    input_digest: format!("wire-{id}"),
                    request: Some(CheckCiRequest {
                        source: "main".into(),
                        call: "formal".into(),
                        role: Source::Full,
                        again: 0,
                        inputs_without_call: Some(format!("sha256:workflow-inputs:v2:{id}")),
                    }),
                }),
            },
        );
        if id <= 33 {
            continue;
        }
        record(
            &mut kept,
            run,
            DispatchReceipt {
                workflow: "ci.yml".into(),
                call: call.clone(),
                run: CheckCiRun {
                    repository: "o/r".into(),
                    id,
                },
            },
        );
        if id <= 68 {
            record(&mut kept, run, Ended { id, attempt: 1 });
            if id == 34 {
                record(&mut kept, run, Rerun { id, attempt: 2 });
                record(&mut kept, run, RerunRefused { id, attempt: 2 });
            }
        } else if id == 103 {
            record(
                &mut kept,
                run,
                Retire {
                    workflow: "ci.yml".into(),
                    call,
                },
            );
        }
    }
    let stop = Stop::never().indexed_check_ci(run, 2, "check".into(), Arc::new(kept));
    assert_eq!(stop.restored_dispatch_count(), 0);
    assert_eq!(stop.retired_check_dispatch_count("ci.yml", "formal"), 1);
    assert_eq!(stop.retired_check_dispatch_count("ci.yml", "other"), 0);
    let host = crate::host::fake::Fake::new("main");
    crate::host::cancel_tracked(&host, &stop).await.unwrap();
    assert_eq!(
        stop.restored_dispatch_count(),
        67,
        "restore only runs that still need cleanup"
    );
    let expected: Vec<Vec<String>> = [69..101, 101..103, 1..33, 33..34]
        .into_iter()
        .map(|page| page.map(|id| format!("call-{id}")).collect())
        .collect();
    assert_eq!(
        host.cancelled_ahead(),
        expected,
        "all listed pages precede pending pages"
    );
}

#[test]
fn a_restarted_replacement_excludes_the_previous_dispatch_id() {
    use CheckCiOperation::{Dispatch, DispatchReceipt, DispatchRefused, Handoff};
    let run = RunId(1);
    let following = RunId(2);
    let mut kept = Work::default();
    let dispatch = || Dispatch {
        workflow: "ci.yml".into(),
        call: "same-call".into(),
        commit: Some("candidate".into()),
        discovery_ms: Some(100),
        runner: Some("github".into()),
        prefix_completion: None,
        evidence: Some(CheckCiDispatch {
            repository: "o/r".into(),
            reference: "main".into(),
            input_digest: "wire".into(),
            request: Some(CheckCiRequest {
                source: "main".into(),
                call: "formal".into(),
                role: Source::Full,
                again: 0,
                inputs_without_call: Some("sha256:workflow-inputs:v2:same".into()),
            }),
        }),
    };
    record(&mut kept, run, dispatch());
    record(
        &mut kept,
        run,
        DispatchReceipt {
            workflow: "ci.yml".into(),
            call: "same-call".into(),
            run: CheckCiRun {
                repository: "o/r".into(),
                id: 41,
            },
        },
    );
    record(&mut kept, run, dispatch());
    record(
        &mut kept,
        run,
        DispatchRefused {
            workflow: "ci.yml".into(),
            call: "same-call".into(),
        },
    );
    record(&mut kept, run, dispatch());
    record(
        &mut kept,
        following,
        Handoff {
            predecessor: run,
            basis: CheckCiPlace {
                run,
                at: decide::Seq(1),
            },
        },
    );
    let kept = Arc::new(kept);
    let stop = Stop::never().indexed_check_ci(following, 1, "check".into(), kept.clone());
    let [place] = kept.check_recovery.dispatches(run).collect::<Vec<_>>()[..] else {
        panic!("only the replacement dispatch remains eligible");
    };
    stop.restore_check_dispatch(run, place, &kept);
    let asking = crate::host::EarlyRun {
        workflow: "ci.yml".into(),
        call: "same-call".into(),
    };
    assert!(stop.awaits_listing(&asking));
    assert!(stop.dispatch_run(&asking).is_none());
    assert_eq!(stop.listed_run_ids(&asking.workflow, &asking.call), [41]);
}

#[test]
fn repeated_release_uses_the_original_dates_and_both_dispatch_origins() {
    use CheckCiOperation::{Adopt, Basis, Claim, Dispatch, DispatchReceipt, Retire};

    let mut kept = Work::default();
    let [a, b, c] = [RunId(129), RunId(131), RunId(133)];
    let workflows = [
        ("fast.yml", 52607645424),
        ("gate.yml", 52607676618),
        ("io-hosts.yml", 52607677687),
        ("sanitizers.yml", 52607677797),
        ("proof.yml", 52607677538),
        ("map-sanitizers.yml", 52607678095),
        ("design-readiness.yml", 52607678265),
    ];
    let checked = |run| CheckCiBasis {
        main: "base".into(),
        members: vec![CheckCiMember {
            work: 2287,
            run,
            date_run: a,
            head: "head".into(),
            commit: "candidate".into(),
        }],
    };
    let dispatch = |kept: &mut Work, run, (workflow, call, id): (&str, &str, u64)| {
        record(
            kept,
            run,
            Dispatch {
                workflow: workflow.into(),
                call: call.into(),
                commit: Some("candidate".into()),
                discovery_ms: Some(100),
                runner: Some("github".into()),
                prefix_completion: None,
                evidence: Some(CheckCiDispatch {
                    repository: "o/r".into(),
                    reference: "main".into(),
                    input_digest: call.into(),
                    request: Some(CheckCiRequest {
                        source: "base".into(),
                        call: call.into(),
                        role: Source::Full,
                        again: 0,
                        inputs_without_call: Some("sha256:workflow-inputs:v2:same".into()),
                    }),
                }),
            },
        );
        if id != 0 {
            record(
                kept,
                run,
                DispatchReceipt {
                    workflow: workflow.into(),
                    call: call.into(),
                    run: CheckCiRun {
                        repository: "o/r".into(),
                        id,
                    },
                },
            );
        }
    };
    start(&mut kept, a, "check", Time(1_000));
    record(&mut kept, a, Basis(checked(a)));
    let (discovered, discovered_id) = workflows[0];
    dispatch(&mut kept, a, (discovered, discovered, 0));
    for &(workflow, id) in &workflows[1..6] {
        dispatch(&mut kept, a, (workflow, workflow, id));
    }
    let (seventh, id) = workflows[6];
    dispatch(&mut kept, a, (seventh, "old-inputs", 52607600000));
    interrupt(&mut kept, a);
    start(&mut kept, RunId(130), "precheck", Time(2_000));
    start(&mut kept, b, "check", Time(3_000));
    let first = choose("base", [&member(&kept, b, "head")]).expect("B resumes A across a precheck");
    assert_eq!(first.dates, [Time(1_000)]);
    assert_eq!(first.predecessor, Some(a));
    let operations = recorded_operations(&kept, a, "candidate");
    assert_eq!(operations.len(), 13);
    record(
        &mut kept,
        b,
        Adopt {
            basis: first.basis,
            operations,
        },
    );
    record(&mut kept, b, Basis(checked(b)));
    for (workflow, _) in &workflows[..6] {
        record(
            &mut kept,
            b,
            Claim {
                workflow: (*workflow).into(),
                call: (*workflow).into(),
            },
        );
    }
    dispatch(&mut kept, b, (seventh, seventh, id));
    record(
        &mut kept,
        b,
        DispatchReceipt {
            workflow: discovered.into(),
            call: discovered.into(),
            run: CheckCiRun {
                repository: "o/r".into(),
                id: discovered_id,
            },
        },
    );
    let restarted = Stop::never().indexed_check_ci(b, 2, "check".into(), Arc::new(kept.clone()));
    restarted.restore_check_cleanup();
    let asking = crate::host::EarlyRun {
        workflow: discovered.into(),
        call: discovered.into(),
    };
    assert!(restarted.claimed_dispatch(&asking));
    assert!(!restarted.awaits_listing(&asking));
    assert_eq!(restarted.dispatch_run(&asking).unwrap().id, discovered_id);
    let mut completed = kept.clone();
    let at = completed.tick();
    completed.records.push_finished(decide::Finished {
        run: b,
        at,
        writes: Vec::new(),
        dealt_with: None,
        waits_for: None,
        waits_for_questions: None,
    });
    start(&mut completed, c, "check", Time(4_000));
    assert!(
        choose("base", [&member(&completed, c, "head")]).is_none(),
        "a completed check blocks fallback even when it has an older adoption journal"
    );
    interrupt(&mut kept, b);
    start(&mut kept, c, "check", Time(4_000));
    let resumed = choose("base", [&member(&kept, c, "head")]).expect("C resumes B after another release");
    assert_eq!(resumed.dates, [Time(1_000)]);
    assert_eq!(resumed.predecessor, Some(b));
    let stop = Stop::never().indexed_check_ci(c, 1, "check".into(), Arc::new(kept.clone()));
    for place in kept.check_recovery.dispatches(b) {
        stop.restore_check_dispatch(b, place, &kept);
    }
    assert!(
        stop.dispatch_run(&crate::host::EarlyRun {
            workflow: seventh.into(),
            call: "old-inputs".into(),
        })
        .is_none()
    );
    assert!(
        stop.ran().is_empty(),
        "an input comparison must authorize each claim before cleanup"
    );
    for (workflow, id) in workflows {
        let asking = crate::host::EarlyRun {
            workflow: workflow.into(),
            call: workflow.into(),
        };
        assert_eq!(stop.dispatch_run(&asking).unwrap().id, id);
    }
    let mut retired = kept.clone();
    record(
        &mut retired,
        b,
        Retire {
            workflow: seventh.into(),
            call: seventh.into(),
        },
    );
    dispatch(&mut retired, b, (seventh, "replacement-1", id + 1));
    dispatch(&mut retired, b, (seventh, "replacement-2", id + 2));
    let pending = retired
        .check_ci_of(b)
        .find_map(|entry| match &entry.operation {
            operation @ Dispatch { call, .. } if call == "replacement-2" => Some(operation.clone()),
            _ => None,
        })
        .unwrap();
    let Dispatch {
        mut call,
        workflow,
        commit,
        discovery_ms,
        runner,
        evidence,
        prefix_completion,
    } = pending
    else {
        panic!("the operation is a dispatch")
    };
    call.push_str("-pending");
    record(
        &mut retired,
        b,
        Dispatch {
            call,
            workflow,
            commit,
            discovery_ms,
            runner,
            evidence,
            prefix_completion,
        },
    );
    let key = work::check_recovery::RequestKey {
        candidate: "candidate".into(),
        repository: "o/r".into(),
        workflow: seventh.into(),
        runner: "github".into(),
        reference: "main".into(),
        source: "base".into(),
        first: false,
        again: 0,
        inputs: "sha256:workflow-inputs:v2:same".into(),
    };
    for (confirmed, expected) in [(true, "replacement-2"), (false, "replacement-2-pending")] {
        let place = retired
            .check_recovery
            .matching(b, &key, confirmed, None, 1)
            .next()
            .unwrap();
        assert!(
            matches!(&retired.check_ci.get(&(place.run, place.at)).unwrap().operation,
            Dispatch { call, .. } if call == expected)
        );
    }
    assert_eq!(retired.check_recovery.dispatches(b).count(), 9);
    assert!(choose("changed base", [&member(&kept, c, "head")]).is_none());
    assert!(choose("base", [&member(&kept, c, "changed head")]).is_none());
    interrupt(&mut kept, c);
    let superseding = RunId(134);
    start(&mut kept, superseding, "check", Time(5_000));
    assert!(
        choose("base", [&member(&kept, superseding, "head")]).is_none(),
        "an older matching basis cannot supersede C"
    );
}

#[tokio::test]
async fn a_formal_lot_rebuilds_each_git_commit_before_reusing_any() {
    use crate::acts::lot::{Act, Lots};
    use crate::git::{
        commit_tree,
        tests::{Repo, commit, run},
    };
    use crate::host::Landing;

    let repo = Repo::new("true");
    let project = &repo.project;
    let main = run(&project.repo, &["rev-parse", "main"]);
    let heads = [
        commit(&project.repo, "one.txt", "One\n"),
        commit(&project.repo, "two.txt", "Two\n"),
    ];
    let trees = heads
        .each_ref()
        .map(|head| run(&project.repo, &["rev-parse", &format!("{head}^{{tree}}")]));
    let landing = Landing {
        message: "Cover the lot".into(),
        merges: false,
    };
    let dates = [Time(10_000), Time(11_000)];
    let first = commit_tree(project, (&main, &heads[0], &trees[0]), &landing, dates[0])
        .await
        .unwrap();
    let second = commit_tree(project, (&first, &heads[1], &trees[1]), &landing, dates[1])
        .await
        .unwrap();
    let expected = [first, second];
    let old = RunId(1);
    let new = RunId(2);
    let works = [WorkNumber(2), WorkNumber(3)];
    let mut histories = dates.map(|date| {
        let mut kept = Work::default();
        start(&mut kept, old, "check", date);
        kept
    });
    let tail = &mut histories[1];
    record(
        tail,
        old,
        CheckCiOperation::Basis(CheckCiBasis {
            main: main.clone(),
            members: (0..2)
                .map(|at| CheckCiMember {
                    work: works[at].0,
                    run: old,
                    date_run: old,
                    head: heads[at].clone(),
                    commit: expected[at].clone(),
                })
                .collect(),
        }),
    );
    record(
        tail,
        old,
        CheckCiOperation::Dispatch {
            workflow: "ci.yml".into(),
            call: "old".into(),
            commit: Some(expected[1].clone()),
            discovery_ms: Some(100),
            runner: Some("github".into()),
            prefix_completion: None,
            evidence: Some(CheckCiDispatch {
                repository: "o/r".into(),
                reference: "main".into(),
                input_digest: "digest".into(),
                request: Some(CheckCiRequest {
                    source: main.clone(),
                    call: "logical".into(),
                    role: Source::Full,
                    again: 0,
                    inputs_without_call: None,
                }),
            }),
        },
    );
    for kept in &mut histories {
        interrupt(kept, old);
        start(kept, new, "check", Time(20_000));
    }
    let stops = histories.map(|kept| Stop::never().indexed_check_ci(new, 1, "check".into(), Arc::new(kept)));
    let rebuild_lot = async |last_landing: &Landing| {
        let lots = Lots::default();
        let places = works.map(|work| lots.place(Act::Check, Some(&works), work).unwrap());
        let make = |at: usize, parent: String, date, landing| {
            let (head, tree) = (heads[at].as_str(), trees[at].as_str());
            async move { Ok(Some(commit_tree(project, (&parent, head, tree), landing, date).await?)) }
        };
        let (first, second) = tokio::join!(
            rebuild(
                Some(&places[0]),
                &stops[0],
                works[0],
                &main,
                &heads[0],
                |parent, date| make(0, parent, date, &landing)
            ),
            rebuild(
                Some(&places[1]),
                &stops[1],
                works[1],
                &main,
                &heads[1],
                |parent, date| make(1, parent, date, last_landing)
            ),
        );
        [first.unwrap().unwrap(), second.unwrap().unwrap()]
    };
    let rebuilt = rebuild_lot(&landing).await.map(|entry| entry.unwrap().commit);
    assert_eq!(rebuilt, expected);
    let changed = Landing {
        message: "Different landing".into(),
        merges: false,
    };
    assert!(rebuild_lot(&changed).await.iter().all(Option::is_none));
}

#[test]
fn a_formal_lot_rejects_a_reordered_prefix_with_the_same_tail() {
    use CheckCiOperation::{Basis, Dispatch};

    let old = RunId(1);
    let current = RunId(2);
    let mut histories = [2, 3, 4].map(|number| {
        let mut kept = Work::default();
        start(&mut kept, old, "check", Time(number * 1_000));
        kept
    });
    let tail = &mut histories[2];
    record(
        tail,
        old,
        Basis(CheckCiBasis {
            main: "main".into(),
            members: (2..=4)
                .map(|work| CheckCiMember {
                    work,
                    run: old,
                    date_run: old,
                    head: format!("head-{work}"),
                    commit: format!("candidate-{work}"),
                })
                .collect(),
        }),
    );
    record(
        tail,
        old,
        Dispatch {
            workflow: "ci.yml".into(),
            call: "old".into(),
            commit: Some("candidate-4".into()),
            discovery_ms: Some(100),
            runner: Some("github".into()),
            prefix_completion: None,
            evidence: Some(CheckCiDispatch {
                repository: "o/r".into(),
                reference: "main".into(),
                input_digest: "digest".into(),
                request: Some(CheckCiRequest {
                    source: "main".into(),
                    call: "logical".into(),
                    role: Source::Full,
                    again: 0,
                    inputs_without_call: None,
                }),
            }),
        },
    );
    let members: Vec<_> = histories
        .into_iter()
        .zip(2..=4)
        .map(|(mut kept, number)| {
            interrupt(&mut kept, old);
            start(&mut kept, current, "check", Time(10_000));
            Member {
                number: WorkNumber(number),
                run: current,
                cell: "check".into(),
                kept: Arc::new(kept),
                head: format!("head-{number}"),
            }
        })
        .collect();
    let [first, second, tail] = members.as_slice() else {
        panic!("three members")
    };
    assert_eq!(
        choose("main", [first, second, tail])
            .expect("the original order matches")
            .predecessor,
        Some(old)
    );
    assert!(
        choose("main", [second, first, tail]).is_none(),
        "only the lot's prefix order changed"
    );
}
