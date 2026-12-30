//! A measurement run in slices on the GitHub host: the next slice runs the rounds after the last for the pieces still
//! measured, may take what the slices before it left of the measurement's time, and asks for its turn on the machine
//! anew; a slice that fails ends the measurement as the slices before it left it; a request given again reads each
//! slice's run and asks for none; and the result says why it stopped, the resolution each deciding metric was judged
//! by, and why a comparison has no interval.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use driver::load::Seen;
use store::{HoldEnd, MachineHold};

use super::fast::{FASTER, Standing, TWIN, hosted, measured, measuring, timings, uploaded};
use super::*;
use crate::dropping::{Dropped, Dropping};
use crate::host::Named;
use crate::host::github::machines::Idle;
use crate::projects::{ByProject, ProjectTools};
use crate::tools::{Limits, Querying, Said, Tools};
use service::Tools as _;

/// A head whose requests a second are 3 in a hundred off the base's at most and 1 in a hundred off in four rounds of
/// six: its interval of 6 rounds holds 1 and reaches past 2 in a hundred, and that of 12 lies within it.
const WIDE: [f64; 6] = [145500.0, 154500.0, 148500.0, 151500.0, 150000.0, 150000.0];

/// What `bench.csv` of a slice holds for these rounds: of each piece, a row of each side, the base's requests a second
/// 150,000, the twin's about it, and the head's as the piece gives them in each round of 6 running; the 99th
/// percentile 0.31 ms and the head's 0.29; every run a tenth of a second.
fn bench(rounds: RangeInclusive<u32>, pieces: &[(&str, [f64; 6])]) -> String {
    let mut text = "side,round,piece,took,rps,p99_ms\n".to_string();
    for round in rounds {
        let at = ((round - 1) % 6) as usize;
        for (piece, head) in pieces {
            text.push_str(&format!("base,{round},{piece},0.1,150000,0.31\n"));
            text.push_str(&format!("twin,{round},{piece},0.1,{},0.31\n", TWIN[at]));
            text.push_str(&format!("head,{round},{piece},0.1,{},0.29\n", head[at]));
        }
    }
    text
}

/// `compare` with an hour for all its slices together.
pub(super) fn for_an_hour(config: &mut Config) {
    measuring(config);
    let ci = config.ci.as_mut().expect("a declaration");
    ci.measure.get_mut("compare").expect("declared").too_long = "1h".to_string();
}

/// Has the runs of `compare` on the commit measure in two slices: the first, whose job passed in 4 seconds, six rounds
/// of `set`, whose head is told apart at once, and of `get`, which goes on; the second, whose jobs are `second`, rounds
/// 7 to 12 of `get`, within the resolution after them.
pub(super) fn in_two_slices(hub: &Hub, head: &str, second: Vec<Check>) {
    let first = bench(1..=6, &[("set", FASTER), ("get", WIDE)]);
    hub.github().of_workflow_in_turn(
        "measure.yml",
        head,
        vec![
            (
                vec![Check {
                    took: Some(4),
                    ..passed("bench")
                }],
                Some(("measurement", uploaded(&first))),
            ),
            (
                second,
                Some(("measurement", uploaded(&bench(7..=12, &[("get", WIDE)])))),
            ),
        ],
    );
}

/// What the head of `get` makes of the rounds that leave its interval of 12 rounds wider than the resolution: its
/// requests a second are 5 in a hundred off the base's at most, so after 12 rounds the interval, which holds 1, reaches
/// past 2 in a hundred, and a third slice runs.
const UNSETTLED: [f64; 6] = [142500.0, 157500.0, 146250.0, 153750.0, 150000.0, 150000.0];

/// Has the runs of `compare` on the commit measure in three slices: the first, whose job passed in 4 seconds, six rounds
/// of `set`, whose head is told apart at once, and of `get`, which goes on; the second, rounds 7 to 12 of `get`, which
/// goes on; the third, rounds 13 to 24 of `get`, whose head equals the base's in each, so that the interval of 24
/// rounds lies within the resolution.
pub(super) fn in_three_slices(hub: &Hub, head: &str) {
    let first = bench(1..=6, &[("set", FASTER), ("get", UNSETTLED)]);
    let second = bench(7..=12, &[("get", UNSETTLED)]);
    let third = bench(13..=24, &[("get", [150_000.0; 6])]);
    hub.github().of_workflow_in_turn(
        "measure.yml",
        head,
        vec![
            (
                vec![Check {
                    took: Some(4),
                    ..passed("bench")
                }],
                Some(("measurement", uploaded(&first))),
            ),
            (vec![passed("bench")], Some(("measurement", uploaded(&second)))),
            (vec![passed("bench")], Some(("measurement", uploaded(&third)))),
        ],
    );
}

/// The slice each run asked for was given, in the order asked: the input `slice` of `compare`, `{first} {rounds}
/// {pieces}`.
fn slices_asked(hub: &Hub) -> Vec<String> {
    slice_inputs_asked(hub, "slice")
}

/// The named input sent with each slice that takes it, in dispatch order.
fn slice_inputs_asked(hub: &Hub, input: &str) -> Vec<String> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == input),
            _ => None,
        })
        .map(|(_, value)| value)
        .collect()
}

/// What was said through the channel: the readings of the runs, and the turns on the machine as each ended.
fn readings_and_turns(
    heard: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>,
) -> (Vec<work::Reading>, Vec<MachineHold>) {
    let (mut readings, mut turns) = (Vec::new(), Vec::new());
    while let Ok(message) = heard.try_recv() {
        match message {
            service::Message::Happened {
                event: engine::Event::Timed { reading },
                ..
            } => readings.push(reading),
            service::Message::Machine {
                seen: Seen::Held(hold), ..
            } => turns.push(hold),
            _ => {}
        }
    }
    (readings, turns)
}

impl Hub {
    /// What the call of `run_tests` says, these measurements named.
    async fn asked_as(&self, named: &Named, call: Asking, stop: &mut Stop) -> String {
        let place = self.place();
        (self
            .host
            .run_tests(&branch(&place), named, call, &Mutex::new(()), stop)
            .await)
            .map_err(|failed| failed.why)
            .expect("the call ran")
            .expect("nothing stopped it")
    }
}

// A measurement call given again while its work is held back can look for a run it already dispatched. When there is
// none, its fresh slice leaves the machine open to other work and dispatches nothing. The placed job makes the
// distinction between reserving the machine and dispatching the measurement visible without waiting for a job.
#[tokio::test]
async fn a_paused_measurement_with_no_dispatched_run_leaves_its_machine_open() {
    held_back_with_no_dispatched_run(|records| {
        records.push_pauses(decide::Pause {
            at: decide::Seq(2),
            paused: true,
            by: decide::Pauser::Engine,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        })
    })
    .await;
}

// So does one whose work is outside the running scope, as every work is after the engine starts again until the owner
// opens its item: no pause holds it, and the block that holds back its rounds says so.
#[tokio::test]
async fn a_measurement_outside_the_running_scope_with_no_dispatched_run_leaves_its_machine_open() {
    held_back_with_no_dispatched_run(|records| {
        records.push_written(decide::Written {
            block: "running".into(),
            by: decide::Outsider::Outside,
            matters: true,
            value: Some("out".to_string()),
            empty: false,
            said_to: None,
            exchange: None,
            at: decide::Seq(2),
        })
    })
    .await;
}

/// Gives again a measurement call that dispatched no run, its work held back as `hold` writes in its records after the
/// call, and asserts that it leaves its engine-only machine open and dispatches nothing.
async fn held_back_with_no_dispatched_run(hold: impl FnOnce(&mut decide::Records)) {
    let machine = "14900k".to_string();
    let machines = Arc::new(Machines::new(Arc::new(service::SystemClock)).engine_only([machine.clone()]));
    let hub = Hub::new()
        .with(measuring)
        .with(|config| config.machines = machines.clone());
    hub.committed().await;
    let declared = [machine];
    let idle = |_: &str| Idle::Known(1);
    let _running = machines.place(&declared, None, &idle).expect("a job is already placed");

    let mut call = crate::tools::tests::run_tests_call();
    call.input = r#"{"measure":[{"name":"compare"}]}"#.to_string();
    let records = &mut Arc::make_mut(&mut call.kept).records;
    records.push_halted(decide::Halted {
        halt: call.call,
        run: call.run,
        on: None,
        at: decide::Seq(1),
    });
    hold(records);
    let tools = Tools::new(
        hub.host.clone(),
        hub.repo.project.clone(),
        hub.repo.data.clone(),
        crate::git::tests::TAG.to_string(),
        Arc::new(Mutex::new(())),
        Querying::new(Limits::FIXED, None, &hub.repo.data, ""),
        Said::of(&repo_flows::beside()).expect("the tool's words"),
    );
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.call(call.clone(), service::CallReply::new(call.work, call.call, to.clone()));
    tokio::select! {
        () = until("the call looked for its existing workflow run", || !hub.github().looked().is_empty()) => {}
        () = async {
            while let Some(message) = heard.recv().await {
                if let service::Message::Happened { event, .. } = message {
                    panic!("the held back measurement should still be waiting: {event:?}");
                }
            }
        } => panic!("the carrier stopped reporting"),
    }
    assert!(
        machines.place(&declared, None, &idle).is_ok(),
        "the held back measurement closed its engine-only machine"
    );
    assert!(
        hub.dispatched().is_empty(),
        "the held back measurement dispatched a workflow"
    );
    let reply = service::CallReply::new(call.work, call.call, to);
    tools.withdraw(call, reply);
}

fn recovery_hub() -> Hub {
    Hub::new().with(measuring).with(|config| {
        config.machines = Arc::new(
            Machines::new(Arc::new(service::SystemClock)).engine_only(["14900k".to_string(), "nuc".to_string()]),
        );
        config.ci.as_mut().unwrap().fast.runners = vec!["14900k".to_string()];
    })
}

fn project_tools(hub: &Hub, machines: Arc<Machines>) -> ProjectTools {
    let beside = repo_flows::beside();
    let tools: Arc<dyn service::Tools> = Arc::new(Tools::new(
        hub.host.clone(),
        hub.repo.project.clone(),
        hub.repo.data.clone(),
        crate::git::tests::TAG.to_string(),
        Arc::new(Mutex::new(())),
        Querying::new(Limits::FIXED, None, &hub.repo.data, ""),
        Said::of(&beside).unwrap(),
    ));
    ProjectTools {
        projects: ByProject {
            queue_projects: None,
            of: service::Swap::new([("project".to_string(), Ok(tools))].into()),
            said: beside.installation.no_project.clone(),
            withdrawn: beside.halts.withdrawn.clone(),
        },
        machines,
    }
}

fn recovery_of(tools: &ProjectTools, since: Option<work::Time>) -> Vec<store::Recovery> {
    tools.measurement_recovery(&service::RecoveryCall {
        work: WORK,
        halt: HaltId(2),
        project: "project",
        input: r#"{"tests":["tools::tests::a"],"measure":[{"name":"compare"}]}"#,
        since,
        turns: &[],
    })
}

#[tokio::test]
async fn a_replayed_fast_and_measurement_call_waits_for_independent_recovery_then_runs_in_order() {
    let hub = recovery_hub();
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("test")],
        Some(("test-results", super::fast::junit_green())),
    );
    let metrics = bench(1..=6, &[("set", FASTER)]);
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", uploaded(&metrics))),
    );
    let machines = hub.host.config.machines.clone();
    let tools = project_tools(&hub, machines.clone());
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let (began, release) = hub.github().hold_next_run_list();
    let scope = recovery_of(&tools, None);
    assert_eq!(
        scope.len(),
        1,
        "a call without a recorded turn still reserves its only candidate"
    );
    tools.recover_measurements(scope.clone(), service::RecoveryReply::new(to));
    let idle = |_: &str| Idle::Known(1);
    let candidate = ["14900k".to_string()];
    assert!(
        machines.place(&candidate, None, &idle).is_err(),
        "registration precedes the first host read"
    );
    assert!(machines.place(&["nuc".to_string()], None, &idle).is_ok());
    began.await.expect("independent recovery reached GitHub");

    let mut named = measured(&["compare"]);
    named.tests.push("tools::tests::a".to_string());
    let call = hub.call();
    let mut stop = Stop::never();
    let replay = hub.asked_as(&named, call, &mut stop);
    tokio::pin!(replay);
    tokio::select! {
        _ = &mut replay => panic!("fast passed the recovery hold"),
        () = until("fast looked for its earlier run", || !hub.github().looked().is_empty()) => {}
    }
    assert!(hub.dispatched().is_empty());
    release.send(()).unwrap();
    match heard.recv().await {
        Some(service::Message::MeasurementsRecovered(cleared)) => assert_eq!(cleared, scope),
        _ => panic!("the complete empty list should clear the reservation"),
    }
    replay.await;
    let workflows: Vec<_> = hub
        .dispatched()
        .into_iter()
        .filter_map(|ask| match ask {
            Asked::Dispatch { workflow, .. } => Some(workflow),
            _ => None,
        })
        .collect();
    assert_eq!(workflows, ["fast.yml", "measure.yml"]);
}

#[tokio::test]
async fn recovery_stops_at_a_host_fault_and_another_launch_can_clear_the_same_scope() {
    let hub = recovery_hub();
    let machines = &hub.host.config.machines;
    let tools = project_tools(&hub, machines.clone());
    let scope = recovery_of(&tools, None);
    hub.github().refuse_runs("HTTP 503: service unavailable");
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.recover_measurements(scope.clone(), service::RecoveryReply::new(to));
    match heard.recv().await {
        Some(service::Message::MeasurementRecoveryFailed { recovery, why }) => {
            assert_eq!(recovery.target.machine, "14900k");
            for detail in ["project/measure.yml", "503", "restart"] {
                assert!(why.contains(detail), "{why}");
            }
        }
        _ => panic!("one actionable recovery fault should be reported"),
    }
    assert!(heard.recv().await.is_none(), "this launch has no recovery attempt left");
    assert_eq!(
        hub.github().calls(),
        ["runs"],
        "a host error ends recovery at its first read"
    );
    hub.github().allow_runs();
    let only = ["14900k".to_string()];
    let idle = |_: &str| Idle::Known(1);
    assert!(machines.place(&only, None, &idle).is_err());
    assert!(machines.recovery_fault(&only).unwrap().contains("503"));

    let next = Arc::new(Machines::new(Arc::new(service::SystemClock)).engine_only(only.clone()));
    let tools = project_tools(&hub, next.clone());
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.recover_measurements(scope.clone(), service::RecoveryReply::new(to));
    match heard.recv().await {
        Some(service::Message::MeasurementsRecovered(cleared)) => assert_eq!(cleared, scope),
        _ => panic!("the next launch's complete read clears the earlier scope"),
    }
    assert_eq!(hub.github().calls(), ["runs", "runs"]);
    assert!(next.place(&only, None, &idle).is_ok());
}

// Two workflows of a project that could hold a measurement on the one machine, whose reads both fail: the machine's
// one report of the fault names both of them, as what the owner has to restore and check, and no second report follows.
// Fails where the report names only the workflow whose read failed first, or where each failed read is reported.
#[tokio::test]
async fn one_recovery_fault_on_a_machine_names_every_workflow_left_unconfirmed_on_it_and_is_reported_once() {
    let hub = recovery_hub().with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        let mut other = ci.measure.get("compare").expect("compare").clone();
        other.workflow = "other.yml".to_string();
        ci.measure.insert("other".to_string(), other);
    });
    let machines = &hub.host.config.machines;
    let tools = project_tools(&hub, machines.clone());
    let scope = tools.measurement_recovery(&service::RecoveryCall {
        work: WORK,
        halt: HaltId(2),
        project: "project",
        input: r#"{"tests":["tools::tests::a"],"measure":[{"name":"compare"},{"name":"other"}]}"#,
        since: None,
        turns: &[],
    });
    assert_eq!(
        scope.len(),
        2,
        "one check for each workflow, both on the machine 14900k"
    );
    hub.github().refuse_runs("HTTP 503: service unavailable");
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.recover_measurements(scope, service::RecoveryReply::new(to));
    match heard.recv().await {
        Some(service::Message::MeasurementRecoveryFailed { recovery, why }) => {
            assert_eq!(recovery.target.machine, "14900k");
            for detail in [
                "project/measure.yml on main",
                "project/other.yml on main",
                "503",
                "restart",
            ] {
                assert!(why.contains(detail), "{why}");
            }
        }
        _ => panic!("one actionable recovery fault should be reported"),
    }
    assert!(heard.recv().await.is_none(), "the machine's fault is reported once");
    let only = ["14900k".to_string()];
    let kept = machines
        .recovery_fault(&only)
        .expect("the machine stays closed by the fault");
    assert!(
        kept.contains("project/measure.yml on main") && kept.contains("project/other.yml on main"),
        "{kept}"
    );
}

#[tokio::test(start_paused = true)]
async fn recovery_follows_a_queued_run_outside_the_calls_history_window() {
    let hub = recovery_hub();
    hub.github().queue_runs();
    hub.github()
        .dispatch(
            "measure.yml",
            "main",
            &[
                ("commit".to_string(), "old".to_string()),
                ("call".to_string(), "old-call".to_string()),
                ("runner".to_string(), "14900k".to_string()),
            ],
        )
        .await
        .unwrap();
    hub.github()
        .ran_before("measure.yml", "main", &[1; super::super::api::WINDOW]);

    let machines = &hub.host.config.machines;
    let tools = project_tools(&hub, machines.clone());
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.recover_measurements(recovery_of(&tools, None), service::RecoveryReply::new(to));
    until("recovery followed the old queued run by number", || {
        hub.github().calls().contains(&"one_run")
    })
    .await;
    assert!(
        heard.try_recv().is_err(),
        "the old queued run can still take the machine"
    );
    assert!(
        machines
            .place(&["14900k".to_string()], None, &|_| Idle::Known(1))
            .is_err()
    );
    let calls = hub.github().calls();
    for read in ["runs", "runs_since", "nonterminal_runs"] {
        assert_eq!(
            calls.iter().filter(|&&call| call == read).count(),
            1,
            "one list for {read}"
        );
    }
    hub.github().finish_workflow("measure.yml");
    match heard.recv().await {
        Some(service::Message::MeasurementRecoveryFailed { why, .. }) => {
            assert!(why.contains("does not cover all possibly submitted runs"), "{why}");
        }
        _ => panic!("the partial history remains unresolved when the known run ends"),
    }
}

/// The numbers of the runs the startup check asked GitHub for by their numbers, in order.
fn followed(hub: &Hub) -> Vec<u64> {
    (hub.github().asked().into_iter())
        .filter_map(|asked| match asked {
            Asked::One(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// Dispatches the workflow `measure.yml` on main as the engine does, as a run that waits for a runner, on this runner.
async fn queued_on(hub: &Hub, call: &str, runner: &str) {
    let input = |name: &str, value: &str| (name.to_string(), value.to_string());
    hub.github()
        .dispatch(
            "measure.yml",
            "main",
            &[input("commit", "old"), input("call", call), input("runner", runner)],
        )
        .await
        .expect("the run is dispatched");
}

// A run of the workflow that GitHub lists on the machine and has not completed holds the machine through the startup
// check until it ends: the check follows that run by its number and clears only after it ended. Runs of the same
// workflow on GitHub's own machines and on another machine of the engine's, which the history lists beside it, are not
// followed and do not hold it. Reference: the plan's rule that the hold is released on host evidence that no relevant run
// can still take the machine, and an in-flight run on that machine is waited for. Fails where the check clears with the run
// still going, follows a run of another machine, or never clears.
#[tokio::test(start_paused = true)]
async fn recovery_holds_the_machine_for_a_listed_run_on_it_until_that_run_ends_and_for_no_run_beside_it() {
    let hub = recovery_hub().with(|config| config.runners.push("nuc".to_string()));
    hub.github().queue_runs();
    queued_on(&hub, "on-github", "github").await;
    queued_on(&hub, "on-nuc", "nuc").await;
    queued_on(&hub, "on-14900k", "14900k").await;
    let machines = &hub.host.config.machines;
    let tools = project_tools(&hub, machines.clone());
    let scope = recovery_of(&tools, None);
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.recover_measurements(scope.clone(), service::RecoveryReply::new(to));
    until("the check followed the run on the machine by its number", || {
        !followed(&hub).is_empty()
    })
    .await;
    assert!(
        followed(&hub).iter().all(|&id| id == 1002),
        "only the run on 14900k is followed, the third of those made: {:?}",
        followed(&hub)
    );
    assert!(heard.try_recv().is_err(), "the run is still going: nothing is cleared");
    let idle = |_: &str| Idle::Known(1);
    assert!(machines.place(&["14900k".to_string()], None, &idle).is_err());
    assert!(
        machines.place(&["nuc".to_string()], None, &idle).is_ok(),
        "a run on another machine is no reason to keep this one closed"
    );
    hub.github().finish_workflow("measure.yml");
    match heard.recv().await {
        Some(service::Message::MeasurementsRecovered(cleared)) => assert_eq!(cleared, scope),
        _ => panic!("the check clears once the run on the machine has ended"),
    }
    assert!(machines.place(&["14900k".to_string()], None, &idle).is_ok());
}

// A run that has not completed and cannot be told to be on any machine, one whose title names no runner the host knows,
// holds every machine the check protects: it may be on any of them. Reference: the plan's rule that unclassifiable runs
// and idle runners alone are insufficient evidence to release a machine. Fails where the check clears while such a run is
// going.
#[tokio::test(start_paused = true)]
async fn recovery_does_not_clear_a_machine_while_a_listed_run_cannot_be_placed_on_any_machine() {
    let hub = recovery_hub();
    hub.github().queue_runs();
    queued_on(&hub, "on-an-unknown-runner", "an-unknown-runner").await;
    let machines = &hub.host.config.machines;
    let tools = project_tools(&hub, machines.clone());
    let scope = recovery_of(&tools, None);
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.recover_measurements(scope.clone(), service::RecoveryReply::new(to));
    until("the check followed the run it cannot place", || {
        !followed(&hub).is_empty()
    })
    .await;
    assert!(
        heard.try_recv().is_err(),
        "the run may be on the machine: nothing is cleared"
    );
    assert!(
        machines
            .place(&["14900k".to_string()], None, &|_| Idle::Known(1))
            .is_err()
    );
    hub.github().finish_workflow("measure.yml");
    match heard.recv().await {
        Some(service::Message::MeasurementsRecovered(cleared)) => assert_eq!(cleared, scope),
        _ => panic!("the check clears once the run has ended"),
    }
}

// The startup check protects the machines a call may have measured on: those its measurement declares and those of the
// turns the call kept without an end, of that measurement alone and only where the installation names the machine
// engine-only. Reference: the plan's rule to register the measurements that could have submitted work and their candidate
// engine-only machines, with a saved turn, and the decision `a-measurement-times-while-no-other-job-runs-on-its-machine`
// that only an engine-only machine is emptied by the engine. Fails where a turn of another measurement or of a machine
// that is not engine-only is protected, or the turn of the measurement is not.
#[tokio::test]
async fn the_startup_check_covers_the_machines_of_a_calls_unfinished_turns_of_its_measurement_that_are_engine_only() {
    let hub = recovery_hub();
    let tools = project_tools(&hub, hub.host.config.machines.clone());
    let turn = |measure: &str, machine: &str| store::TurnTaken {
        work: WORK,
        asking: "call/2".to_string(),
        measure: measure.to_string(),
        again: 0,
        slice: Some(0),
        visit: 0,
        machine: machine.to_string(),
        asked: work::Time(1_000),
        began: work::Time(1_200),
        cores: Some(1),
    };
    let turns = [
        turn("compare", "nuc"),
        turn("another", "14900k"),
        turn("compare", "a-machine-that-is-not-engine-only"),
    ];
    let scope = tools.measurement_recovery(&service::RecoveryCall {
        work: WORK,
        halt: HaltId(2),
        project: "project",
        input: r#"{"tests":["tools::tests::a"],"measure":[{"name":"compare"}]}"#,
        since: Some(work::Time(5_000)),
        turns: &turns,
    });
    let machines: Vec<_> = scope.iter().map(|recovery| recovery.target.machine.as_str()).collect();
    assert_eq!(
        machines,
        ["14900k", "nuc"],
        "the declared machine and the turn's, each once"
    );
    assert!(
        scope
            .iter()
            .all(|recovery| recovery.target.workflow == "measure.yml" && recovery.target.branch == "main"),
        "{scope:?}"
    );
    assert!(
        scope.iter().all(
            |recovery| (recovery.work, recovery.halt, recovery.since) == (WORK, HaltId(2), Some(work::Time(5_000)))
        ),
        "{scope:?}"
    );
}

// After the first slice, a piece told apart is measured no more and one that goes on is measured alone in rounds 7 to
// 12, by a run of its own asked for with a call of its own; its comparison is then judged on 12 rounds and the other's
// keeps the 6 of the look that ended it. Each slice is a reading of its own, told apart by its number, and takes a turn
// of its own on the machine. Fails where the second run measures every piece again, starts from round 1, is not asked
// for, or is kept as the first. Milliseconds alone; the one test of a second slice that runs.
#[tokio::test]
async fn a_piece_that_goes_on_after_the_first_slice_is_measured_alone_in_the_next_rounds_by_a_run_of_its_own() {
    let hub = Hub::new().with(for_an_hour);
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![passed("bench")]);
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let said = hub.asked_as(&measured(&["compare"]), call, &mut stop).await;
    assert_eq!(slices_asked(&hub), ["1 6 ", "7 6 get"]);
    let calls: Vec<String> = (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == "call"),
            _ => None,
        })
        .map(|(_, value)| value)
        .collect();
    assert_ne!(calls[0], calls[1], "each slice is a run of its own");
    assert!(
        said.contains("in 2 slice(s), 12 rounds run and 12 judged: every job of every slice passed."),
        "{said}"
    );
    assert!(said.contains("It held the machine 14900k in 2 turn(s), "), "{said}");
    assert!(said.contains("It stopped because every piece ended."), "{said}");
    assert!(
        said.contains(
            "- set, `rps`, head over base, 6 rounds: medians 161000.5 over 150000 requests/s; +7.33 to +7.33; higher\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- get, `rps`, head over base, 12 rounds: medians 150000 over 150000 requests/s; -1.00 to +1.00; within 2 \
             in a hundred\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- get, `rps`, twin over base, 12 rounds: medians 150000 over 150000 requests/s; -0.03 to +0.03; the twin: \
             its interval holds 1\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "The jobs of slice 2, rounds 7 to 12 of get (https://github.example/actions/runs/1001):\n- bench: passed"
        ),
        "{said}"
    );
    assert!(said.contains("Slice 1, 36 rows, kept in `measurement_rows`."), "{said}");
    assert!(said.contains("Slice 2, 18 rows, kept in `measurement_rows`."), "{said}");
    assert!(!said.contains("side,round,piece"), "a kept table is left out: {said}");
    assert!(
        said.contains(&format!("asking = '{}', measure = 'compare', again = 0.", call.name())),
        "{said}"
    );
    let (readings, turns) = readings_and_turns(&mut heard);
    let kept: Vec<&work::timed::MeasuredSlice> = (readings.iter())
        .map(|reading| reading.measured_slice.as_ref().expect("its rows"))
        .collect();
    assert_eq!(kept[0].columns, ["rps", "p99_ms"]);
    assert_eq!((kept[0].rows.len(), kept[1].rows.len()), (36, 18));
    let first = &kept[0].rows[0];
    assert_eq!(
        (
            first.side.as_str(),
            first.round,
            first.piece.as_str(),
            f64::from_bits(first.took),
            first.cells.as_str()
        ),
        ("base", 1, "set", 0.1, "[150000,0.31]")
    );
    let rule = kept[0].rule.as_ref().expect("slice 0 says the rule");
    assert_eq!(
        (rule.reference.as_str(), rule.twin.as_str(), rule.too_long_ms),
        ("base", "twin", 3_600_000)
    );
    assert_eq!(
        rule.metrics,
        r#"{"p99_ms":{"resolution":null,"unit":"ms"},"rps":{"resolution":0.02,"unit":"requests/s"}}"#
    );
    assert_eq!(kept[1].rule, None);
    let slices: Vec<(&str, u32)> = (readings.iter())
        .map(|reading| (reading.measure.as_str(), reading.slice))
        .collect();
    assert_eq!(slices, [("compare", 0), ("compare", 1)]);
    assert_eq!(turns.len(), 2, "{turns:?}");
    assert!(
        (turns.iter()).all(|turn| turn.began.is_some() && turn.how == HoldEnd::Finished),
        "{turns:?}"
    );
}

// A piece that ended unresolved at a look before the last does not make the measurement stop for time: after the first
// slice the costly piece, whose rounds take 3 seconds against the cheap one's 0.3, ends unresolved, as no slice of it
// fits; the cheap one runs on alone and ends within its resolution after 12 rounds; and the measurement stopped
// because every piece ended. Fails where any piece that ended unresolved is taken for why it stopped. Milliseconds
// alone; the one test of why a measurement stopped where a piece ended for time before its last look.
#[tokio::test]
async fn a_piece_ended_unresolved_before_the_last_look_leaves_the_measurement_stopped_because_every_piece_ended() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    // The first slice's job took 35 seconds of the minute its slices may take: 19.8 of its rounds and 15.2 beside them.
    // Of the 25 left, a slice of the cheap piece alone, 15.2 + 6 * 0.3 = 17, fits, and one of the costly piece,
    // 15.2 + 6 * 3 = 33.2, does not. The second slice's job takes the 17.
    let first = bench(1..=6, &[("cheap", WIDE), ("costly", WIDE)]).replace(",costly,0.1,", ",costly,1,");
    let second = bench(7..=12, &[("cheap", WIDE)]);
    hub.github().of_workflow_in_turn(
        "measure.yml",
        &head,
        vec![
            (
                vec![Check {
                    took: Some(35),
                    ..passed("bench")
                }],
                Some(("measurement", uploaded(&first))),
            ),
            (
                vec![Check {
                    took: Some(17),
                    ..passed("bench")
                }],
                Some(("measurement", uploaded(&second))),
            ),
        ],
    );
    let call = hub.call();
    let (mut stop, _heard) = hosted(call, &[]);
    let said = hub.asked_as(&measured(&["compare"]), call, &mut stop).await;
    assert_eq!(slices_asked(&hub), ["1 6 ", "7 6 cheap"]);
    let costly = (said.lines())
        .find(|line| line.starts_with("- costly, `rps`, head over base, "))
        .expect("the costly piece's line");
    assert!(
        costly.contains(", 6 rounds: ") && costly.contains("ended for time, not told apart"),
        "{costly}"
    );
    assert!(
        said.contains(
            "- cheap, `rps`, head over base, 12 rounds: medians 150000 over 150000 requests/s; -1.00 to +1.00; within \
             2 in a hundred\n"
        ),
        "{said}"
    );
    assert!(said.contains("It stopped because every piece ended."), "{said}");
}

// The second slice may take only what the first left of the time the declaration gives the slices together: with 7
// seconds for all and 4 taken by the first slice's job, its run is cancelled after 3 seconds, not 7, and said so, and
// the measurement ends with the comparisons as the first slice left them. The workflow receives each allowance as
// a cutoff from the dispatch clock. Fails where either cutoff is wrong or each slice is given the whole time. The
// 3 seconds pass on the stopped clock, which the wait looks at each millisecond of, so they are kept as few as let
// the second slice, of about 2.2 seconds, begin; the one test of the time a later slice may take.
#[tokio::test]
async fn a_later_slice_may_take_only_what_the_slices_before_it_left_of_the_measurements_time() {
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        let compare = ci.measure.get_mut("compare").expect("declared");
        compare.too_long = "7s".to_string();
        compare
            .inputs
            .insert("deadline_ms".to_string(), "{deadline_ms}".to_string());
        config.machines = Arc::new(Machines::new(Arc::new(Standing)));
    });
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![check("bench", Outcome::Pending)]);
    hub.github().runs_go_on_after(1);
    let dispatches = Arc::new(std::sync::Mutex::new(Vec::new()));
    hub.github().on_dispatch({
        let dispatches = dispatches.clone();
        move || {
            let mut dispatches = dispatches.lock().expect("dispatch times");
            if dispatches.len() == 1 {
                tokio::time::pause();
            }
            dispatches.push(tokio::time::Instant::now());
        }
    });
    let said = hub
        .named_check(&measured(&["compare"]))
        .await
        .expect("said")
        .expect("run");
    let dispatches = dispatches.lock().expect("dispatch times");
    let [_, second] = dispatches.as_slice() else {
        panic!("expected exactly two dispatches");
    };
    tokio::time::resume();
    assert!(
        said.contains(
            "What slice 2 measured is not known: the run did not complete \
             within 3 seconds, the time it may take, and the engine cancelled it."
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "It stopped because the run of slice 2 was cancelled by the engine for running longer than the 3 seconds \
             it was allowed."
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- get, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -3.00 to +3.00; not yet \
             told apart when the measurement stopped\n"
        ),
        "{said}"
    );
    assert!(said.contains("in 2 slice(s), 6 rounds run and 6 judged"), "{said}");
    let cancels = hub.github().cancels_at();
    let [(1001, cancelled)] = cancels.as_slice() else {
        panic!("expected one cancellation for the second slice, got {cancels:?}");
    };
    let elapsed = cancelled.duration_since(*second);
    assert!(
        (Duration::from_secs(3)..=Duration::from_millis(3010)).contains(&elapsed),
        "the second slice was cancelled after {elapsed:?}"
    );
    assert_eq!(
        slice_inputs_asked(&hub, "deadline_ms"),
        ["1700000007000", "1700000003000"]
    );
}

// A slice whose job failed ends the measurement: no further slice is asked for, the comparisons are those the slices
// before it judged, and the result names the slice and how it ended. Fails where the failed slice's rows are judged or
// another slice is asked for. Milliseconds alone; the one test of a later slice that failed.
#[tokio::test]
async fn a_slice_whose_job_failed_ends_the_measurement_as_the_slices_before_it_left_it() {
    let hub = Hub::new().with(for_an_hour);
    let head = hub.committed().await;
    in_two_slices(
        &hub,
        &head,
        vec![check("bench", Outcome::Failed("failure".to_string()))],
    );
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let said = hub.asked_as(&measured(&["compare"]), call, &mut stop).await;
    let (readings, _) = readings_and_turns(&mut heard);
    let kept: Vec<bool> = readings
        .iter()
        .map(|reading| reading.measured_slice.is_some())
        .collect();
    assert_eq!(kept, [true, false], "a slice whose job failed keeps no row");
    assert_eq!(hub.dispatched().len(), 2);
    assert!(said.contains("not every job passed, as the jobs below say"), "{said}");
    assert!(
        said.contains("It stopped because the run of slice 2 finished and a job of it did not pass."),
        "{said}"
    );
    assert!(
        said.contains(
            "- get, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -3.00 to +3.00; not yet \
             told apart when the measurement stopped\n"
        ),
        "{said}"
    );
    assert!(said.contains("Slice 2, 18 rows:"), "what it wrote is given: {said}");
}

// While one measurement is between two slices, another work's measurement that waited for the machine takes it before
// the first's second slice: the turn goes to the first in line, and a slice asks for its turn anew. Fails where a
// measurement keeps its turn from one slice to the next. The second request is let go on once it says it waits for
// the machine; the one test of the turns between slices.
#[tokio::test]
async fn a_measurement_that_waits_for_the_machine_takes_it_between_two_slices_of_another() {
    struct Clock(AtomicU64);

    impl service::Clock for Clock {
        fn now(&self) -> Result<work::Time, String> {
            Ok(work::Time(self.0.load(Ordering::Relaxed)))
        }
    }

    let clock = Arc::new(Clock(AtomicU64::new(1_700_000_000_000)));
    let machines = Arc::new(Machines::new(clock.clone()));
    let shared = |config: &mut Config| config.machines = machines.clone();
    let firn = Hub::new().with(for_an_hour).with(shared).sharing();
    let whitefoot = Hub::new()
        .with(measuring)
        .with(shared)
        .with(|config| {
            let ci = config.ci.as_mut().expect("a declaration");
            let compare = ci.measure.get_mut("compare").expect("declared");
            compare.too_long = "60001ms".to_string();
            compare
                .inputs
                .insert("deadline_ms".to_string(), "{deadline_ms}".to_string());
        })
        .sharing();
    let firn_head = firn.committed().await;
    let whitefoot_head = whitefoot.committed().await;
    in_two_slices(&firn, &firn_head, vec![passed("bench")]);
    whitefoot.github().of_workflow(
        "measure.yml",
        &whitefoot_head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    firn.github().runs_go_on();
    whitefoot.github().runs_go_on();
    let asked = measured(&["compare"]);
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(77), to);
    let saying = reply.saying();
    let held: Held<u8, service::CallReply> = Held::new();
    let mut stop = held.hold(1, reply).expect("held").saying(saying);
    let place = whitefoot.place();
    let on = branch(&place);
    let repository = Mutex::new(());
    let whitefoot_asks = whitefoot
        .host
        .run_tests(&on, &asked, whitefoot.call(), &repository, &mut stop);
    let (firn_said, whitefoot_said) = tokio::join!(firn.named_check(&asked), async {
        until("firn's first slice", || firn.dispatched().len() == 1).await;
        tokio::pin!(whitefoot_asks);
        let waits = async {
            loop {
                match came.recv().await {
                    Some(service::Message::Along {
                        along: Some(service::Along::WaitsForMachine { .. }),
                        ..
                    }) => break,
                    Some(_) => {}
                    None => panic!("whitefoot's request said nothing more"),
                }
            }
        };
        tokio::select! {
            _ = &mut whitefoot_asks => panic!("whitefoot measured beside firn"),
            () = waits => {}
        }
        clock.0.store(1_700_000_001_234, Ordering::Relaxed);
        firn.github().finish_runs();
        tokio::select! {
            _ = &mut whitefoot_asks => panic!("whitefoot's run goes on"),
            () = until("whitefoot's run", || whitefoot.dispatched().len() == 1) => {}
        }
        assert_eq!(
            firn.dispatched().len(),
            1,
            "firn's second slice waits for the turn whitefoot took first"
        );
        whitefoot.github().finish_runs();
        let said = whitefoot_asks.await;
        until("firn's second slice", || firn.dispatched().len() == 2).await;
        firn.github().finish_runs();
        said
    });
    let firn_said = firn_said.unwrap().expect("read");
    assert!(firn_said.contains("in 2 turn(s)"), "{firn_said}");
    assert!(
        firn_said.contains("It stopped because every piece ended."),
        "{firn_said}"
    );
    let whitefoot_said = whitefoot_said.unwrap().expect("read");
    assert!(whitefoot_said.contains("Slice 1, 18 rows, kept"), "{whitefoot_said}");
    assert_eq!(slice_inputs_asked(&whitefoot, "deadline_ms"), ["1700000061235"]);
}

/// A clock that reads one time, or fails with one reason.
struct Reads(Result<u64, String>);

impl service::Clock for Reads {
    fn now(&self) -> Result<work::Time, String> {
        self.0.clone().map(work::Time)
    }
}

// A measurement whose declaration holds `{deadline_ms}` is not asked for where its deadline cannot be given: with a clock
// that cannot be read, the request fails in the words of the clock, and GitHub is asked for no run. The measurement is
// on GitHub's own machines, which take no turn, so that the dispatch is what reads the clock. The other two ways a
// deadline cannot be given, a time to take and a sum that a number does not hold, are made by the same function and
// leave the dispatch by the same `?`; the unit tests of `deadline_ms` say each. Fails where a run is asked for with the
// place unfilled or filled with 0, or where the dispatch is asked for before the time is known. Milliseconds alone; the
// one test of a dispatch that fails for its deadline.
#[tokio::test]
async fn a_deadline_that_cannot_be_given_fails_the_request_before_its_run_is_asked_for() {
    let hub = Hub::new()
        .with(measuring)
        .with(|config| {
            let ci = config.ci.as_mut().expect("a declaration");
            let compare = ci.measure.get_mut("compare").expect("declared");
            compare.runners = vec!["github".to_string()];
            compare
                .inputs
                .insert("deadline_ms".to_string(), "{deadline_ms}".to_string());
            let unreadable = Reads(Err("the clock is set before 1970".to_string()));
            config.machines = Arc::new(Machines::new(Arc::new(unreadable)));
        })
        .sharing();
    hub.committed().await;
    let failed = hub.named_check(&measured(&["compare"])).await.unwrap_err();
    assert_eq!(
        failed,
        "the deadline of the run cannot be given: the time cannot be read: the clock is set before 1970"
    );
    assert!(hub.dispatched().is_empty(), "{:?}", hub.dispatched());
}

// A request given again after two slices ran reads each slice's run by its call and asks for none: the same rows give
// the same next slice, so its comparisons, how each ended and why it stopped are as before, and it says of the slices
// read again that their runs were on the machine already, which they took no turn for. Fails where a slice is asked for
// again or judged otherwise. Milliseconds alone; the one test of a measurement of several slices given again.
#[tokio::test]
async fn a_request_given_again_after_two_slices_ran_asks_for_no_run_and_judges_them_as_before() {
    let hub = Hub::new().with(for_an_hour).sharing();
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![passed("bench")]);
    let asked = measured(&["compare"]);
    let call = hub.call();
    let said = hub.asked_as(&asked, call, &mut Stop::never()).await;
    assert_eq!(hub.dispatched().len(), 2);
    let again = hub.asked_as(&asked, call, &mut Stop::never()).await;
    assert_eq!(hub.dispatched().len(), 2, "no run is asked for again");
    let judged = |said: &str| -> String {
        let from = said.find("It stopped because").expect("why it stopped");
        let to = said.find("The jobs of slice 1").expect("the jobs");
        said[from..to].to_string()
    };
    assert_eq!(judged(&again), judged(&said));
    assert!(
        judged(&said).contains("get, `rps`, head over base, 12 rounds"),
        "{said}"
    );
    assert!(said.contains("in 2 turn(s)"), "{said}");
    assert!(
        again.contains(
            "The runs of slice(s) 1, 2 were on the machine 14900k already when they were asked for, so they took no \
             turn, and how long they held it is not known. It stopped because every piece ended."
        ),
        "{again}"
    );
    assert!(!again.contains("turn(s)"), "{again}");
}

// After a stop between the second dispatch and its result, reading the first slice again must leave the
// unfinished turn for the second slice. The store gives the carrier both the first slice's ended turn, the unfinished
// turn and a visit of the second slice that a pause ended. All their times are used in the result, the wait of the
// paused visit once, and only the unfinished turn is kept as ended.
#[tokio::test]
async fn replaying_a_completed_slice_does_not_take_the_turn_of_the_slice_still_running() {
    use super::{again, loads};

    let hub = Hub::new().with(for_an_hour).sharing();
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![passed("bench")]);
    hub.github().runs_go_on_after(1);
    let asked = measured(&["compare"]);
    let call = hub.call();
    let (mut first, mut first_heard) = hosted(call, &[]);
    tokio::select! {
        said = hub.asked_as(&asked, call, &mut first) => panic!("the second slice is still running: {said}"),
        () = again::asked_for(&hub, 2) => {}
    }
    let mut reports = loads::reports(&mut first_heard);
    let taken = loads::taken_of(&mut reports);
    let [_, second] = taken.as_slice() else {
        panic!("one turn for each of the two dispatches: {taken:?}");
    };
    let ended: Vec<_> = loads::turns_of(&mut reports)
        .into_iter()
        .filter(|hold| hold.how == store::HoldEnd::Finished)
        .collect();
    assert_eq!(ended.len(), 1, "only the first slice finished before the stop");
    // The second slice also waited in a visit a pause ended before the turn it took: three seconds, which the result
    // adds once to the waits of the two turns.
    let paused = MachineHold {
        slice: Some(1),
        visit: 0,
        began: None,
        asked: work::Time(1_000),
        ended: work::Time(4_000),
        how: HoldEnd::Paused,
        ..ended[0].clone()
    };
    let waited = |hold: &MachineHold| hold.began.map_or(0, |began| began.0 - hold.asked.0);
    let all_waits = waited(&ended[0]) + (second.began.0 - second.asked.0) + 3_000;
    let mut earlier = ended.clone();
    earlier.push(paused);

    hub.github().finish_runs();
    let (stop, mut heard) = hosted(call, &[]);
    let said = hub
        .asked_as(
            &asked,
            call,
            &mut stop.turns_without_end(vec![second.clone()]).ended_turns(earlier),
        )
        .await;
    let (readings, turns) = readings_and_turns(&mut heard);
    assert_eq!(hub.dispatched().len(), 2, "both existing workflows are reused");
    assert_eq!(readings.iter().map(|reading| reading.slice).collect::<Vec<_>>(), [0, 1]);
    assert!(
        said.contains("12 rounds run and 12 judged: every job of every slice passed."),
        "{said}"
    );
    assert!(said.contains("in 2 turn(s)"), "{said}");
    let waits = super::super::span(std::time::Duration::from_millis(all_waits));
    assert!(
        said.contains(&format!("after waiting {waits} in all for them")),
        "the paused visit's wait is added once: {said}"
    );
    let [restored] = turns.as_slice() else {
        panic!("only the unfinished turn needs an end record: {turns:?}");
    };
    assert_eq!((restored.asked, restored.began), (second.asked, Some(second.began)));
}

// The engine starts again while the work is paused, after the first slice ended and the second was dispatched. The
// call, given again, reads the first slice's run and follows the second's, each by its own slice, and the third slice,
// which no run was asked for, is not dispatched while the work is paused; once the work goes on it is dispatched once,
// and the measurement is judged by the rows of all three slices. Fails where a fresh slice is dispatched while the work
// is paused, where a slice that ran is dispatched again, or where the slices after the restart are judged by fewer
// rows than the three runs hold.
#[tokio::test]
async fn a_measurement_given_again_while_paused_reads_the_slices_that_ran_and_dispatches_the_next_only_once_the_work_goes_on()
 {
    use super::{again, loads};

    let hub = Hub::new().with(for_an_hour).sharing();
    let head = hub.committed().await;
    in_three_slices(&hub, &head);
    hub.github().runs_go_on_after(1);
    let asked = measured(&["compare"]);
    let call = hub.call();
    let (mut first, mut first_heard) = hosted(call, &[]);
    tokio::select! {
        said = hub.asked_as(&asked, call, &mut first) => panic!("the second slice is still running: {said}"),
        () = again::asked_for(&hub, 2) => {}
    }
    let mut reports = loads::reports(&mut first_heard);
    let taken = loads::taken_of(&mut reports);
    let [_, second] = taken.as_slice() else {
        panic!("one turn for each of the two dispatches: {taken:?}");
    };
    let ended: Vec<_> = loads::turns_of(&mut reports)
        .into_iter()
        .filter(|hold| hold.how == store::HoldEnd::Finished)
        .collect();
    assert_eq!(ended.len(), 1, "only the first slice finished before the stop");

    // The engine is started again with the work paused, and both runs on GitHub have ended.
    hub.github().finish_runs();
    let (work_status, receiver) = tokio::sync::watch::channel(service::MeasurementStatus::default());
    work_status.send_modify(|status| status.paused = true);
    let mut live = service::MeasurementWatch::fixed(true);
    live.receiver = receiver;
    let (stop, mut heard) = hosted(call, &[]);
    let mut stop = stop
        .turns_without_end(vec![second.clone()])
        .ended_turns(ended)
        .measurements(Some(live), false);
    let mut again_asked = Box::pin(hub.asked_as(&asked, call, &mut stop));
    let (mut readings, mut said_so_far) = (0, Vec::new());
    tokio::select! {
        said = &mut again_asked => panic!("the work is paused with a slice still to dispatch: {said}"),
        () = async {
            while readings < 2 {
                let Some(message) = heard.recv().await else {
                    panic!("the call said nothing more");
                };
                if matches!(
                    message,
                    service::Message::Happened { event: engine::Event::Timed { .. }, .. }
                ) {
                    readings += 1;
                }
                said_so_far.push(message);
            }
            // The call waits at the gate for a fresh slice, on a copy of the work's status that it holds while it waits.
            tokio::select! {
                () = until("the call waits at the gate for the work to go on", || work_status.receiver_count() > 1) => {}
                () = again::asked_for(&hub, 3) => panic!("a third slice was dispatched while the work is paused"),
            }
            // Had the call no gate it would go on from there to the dispatch, in memory, within these turns; so a slice
            // still undispatched after them is held back by the pause.
            for _ in 0..100 {
                tokio::task::yield_now().await;
            }
        } => {}
    }
    assert_eq!(
        hub.dispatched().len(),
        2,
        "no slice is dispatched while the work is paused, and the two that ran are not dispatched again"
    );
    // The third run is asked for after the stop, and ends as it is asked for, as the first did.
    hub.github().runs_go_on_after(usize::MAX);
    work_status.send_modify(|status| status.paused = false);
    let said = again_asked.await;
    assert_eq!(
        hub.dispatched().len(),
        3,
        "the third slice is dispatched once the work goes on"
    );
    assert_eq!(slices_asked(&hub), ["1 6 ", "7 6 get", "13 12 get"]);
    assert!(
        said.contains("every job of every slice passed") && said.contains("in 3 turn(s)"),
        "the three slices are judged together: {said}"
    );
    // What the call said while it waited, and then what it said.
    let (to, mut all_heard) = tokio::sync::mpsc::unbounded_channel();
    for message in said_so_far {
        to.send(message).expect("the receiver is held");
    }
    while let Ok(message) = heard.try_recv() {
        to.send(message).expect("the receiver is held");
    }
    let (timed, turns) = readings_and_turns(&mut all_heard);
    assert_eq!(timed.iter().map(|reading| reading.slice).collect::<Vec<_>>(), [0, 1, 2]);
    let of_slice = |slice| turns.iter().filter(move |hold| hold.slice == Some(slice));
    assert_eq!(
        of_slice(0).count(),
        0,
        "the first slice's finished turn is not kept again"
    );
    let [restored] = of_slice(1).collect::<Vec<_>>()[..] else {
        panic!("the second slice's unfinished turn is ended once: {turns:?}");
    };
    assert_eq!((restored.asked, restored.began), (second.asked, Some(second.began)));
    assert_eq!(of_slice(2).count(), 1, "the third slice took its own turn");
}

// The result says once for each metric that decides the resolution its comparisons were judged by, and where the
// request set it, that the request did and what the declaration gives: a request that sets none is judged by the
// declaration's; one that sets a coarser one for a metric the declaration gives one is judged by it; and one that sets
// one for a metric the declaration only reports has it decide, by the resolution set. Milliseconds alone; the one test
// of a resolution a request sets.
#[tokio::test]
async fn the_result_says_once_for_each_deciding_metric_the_resolution_it_was_judged_by_and_who_set_it() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let set = |metric: &str, part: f64| {
        let mut asked = measured(&["compare"]);
        asked.measure[0].resolution = BTreeMap::from([(metric.to_string(), flow::agents::Resolution(part))]);
        asked
    };
    let declared = "`rps` is judged to 2 in a hundred of the reference's value, as the declaration gives it.";
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("run");
    assert!(said.contains(declared), "{said}");
    assert_eq!(said.matches("is judged to").count(), 1, "{said}");
    let said = hub.named_check(&set("rps", 0.05)).await.unwrap().expect("run");
    assert!(
        said.contains(
            "`rps` is judged to 5 in a hundred of the reference's value, as the request set it; the declaration gives \
             2."
        ),
        "{said}"
    );
    assert_eq!(said.matches("is judged to").count(), 1, "{said}");
    let said = hub.named_check(&set("p99_ms", 0.1)).await.unwrap().expect("run");
    assert!(said.contains(declared), "{said}");
    assert!(
        said.contains(
            "`p99_ms` is judged to 10 in a hundred of the reference's value, as the request set it; the declaration \
             gives it none, and reports it only."
        ),
        "{said}"
    );
    assert!(
        said.contains("- set, `p99_ms`, head over base, 6 rounds: medians 0.29 over 0.31 ms; -6.45 to -6.45; lower\n"),
        "{said}"
    );
    assert!(
        said.contains("2 of the 2 comparisons that decide ended higher or lower"),
        "{said}"
    );
}

// A piece ended for time says the rounds its estimate needs and the time they would take, in the words `state_beyond`,
// `state_unresolved` and `state_ended_enough` of `flow/agents/tools/run_tests.toml`, and the measurement says it stopped
// for time: the first slice's job takes the whole minute its slices may take, so no slice fits; `near`, whose estimate is
// 6 rounds, ends unresolved with no count or time, as it ran those rounds, `mid`, whose estimate is 12 rounds, ends
// unresolved with both, and `far` ends beyond for its requests a second, whose estimate is 762 rounds, its 99th
// percentile, which the request has decide and whose estimate is 6 rounds, saying neither. The estimates are what the
// research's script gives these ratios (`e2` of `research/measurement-rounds-by-data.py`, run on them), and the time is
// the rounds still to run at 0.3 seconds a round, the three sides' tenths. Milliseconds alone; the one test that reads
// the words of a piece ended for time whole.
#[tokio::test]
async fn a_piece_ended_for_time_says_the_rounds_its_estimate_needs_and_their_time() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    let far = [120000.0, 180000.0, 135000.0, 165000.0, 127500.0, 172500.0];
    let mid = [146250.0, 152250.0, 148500.0, 151500.0, 149250.0, 150750.0];
    // The head's 99th percentile of `far`, as far off the base's 0.31 in each round as `WIDE` is off 150,000.
    let mut rows = bench(1..=6, &[("far", far), ("mid", mid), ("near", WIDE)]);
    for (at, p99) in [0.3007, 0.3193, 0.3069, 0.3131, 0.31, 0.31].into_iter().enumerate() {
        let (round, rps) = (at + 1, far[at]);
        rows = rows.replacen(
            &format!("head,{round},far,0.1,{rps},0.29"),
            &format!("head,{round},far,0.1,{rps},{p99}"),
            1,
        );
    }
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", uploaded(&rows))),
    );
    let mut asked = measured(&["compare"]);
    asked.measure[0].resolution = BTreeMap::from([("p99_ms".to_string(), flow::agents::Resolution(0.02))]);
    let said = hub.named_check(&asked).await.unwrap().expect("run");
    assert!(
        said.contains(
            "- far, `p99_ms`, head over base, 6 rounds: medians 0.31 over 0.31 ms; -3.00 to +3.00; ended for time, not \
             told apart\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- far, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -20.00 to +20.00; ended for \
             time: it needs about 762 rounds, 226 seconds more, far more than the time left allows\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- mid, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -2.50 to +1.50; not told \
             apart when the time ran out: it needs about 12 rounds, 1 second more\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- near, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -3.00 to +3.00; ended for \
             time, not told apart\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "It stopped because the rounds the next judgment needs would not end within the 0 seconds left of the 60 \
             seconds its slices may take together."
        ),
        "{said}"
    );
}

// A reported metric whose reference's value is not above zero in some rounds has no ratio of them: with the base's 99th
// percentile 0 in two of six rounds, its comparison gives its two medians and no interval, and says how many rounds gave
// a ratio and how many did not, while the deciding metric is judged as ever. Fails where a zero is divided by or the
// rounds without a ratio are not said. Milliseconds alone; the one test of the words of a comparison with no interval.
#[tokio::test]
async fn a_reported_comparison_with_rounds_of_no_ratio_gives_its_medians_and_why_it_has_no_interval() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    let rows = (bench(1..=6, &[("set", FASTER)]))
        .replacen("base,1,set,0.1,150000,0.31", "base,1,set,0.1,150000,0", 1)
        .replacen("base,2,set,0.1,150000,0.31", "base,2,set,0.1,150000,0", 1);
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", uploaded(&rows))),
    );
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("run");
    assert!(
        said.contains(
            "- set, `p99_ms`, head over base, 6 rounds: medians 0.29 over 0.31 ms; no interval, as 4 of its 6 rounds \
             gave a ratio, the reference's value not above zero in 2 and an interval needs 6; reported, deciding \
             nothing\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- set, `rps`, head over base, 6 rounds: medians 161000.5 over 150000 requests/s; +7.33 to +7.33; higher\n"
        ),
        "{said}"
    );
}

/// `compare` with an hour for all its slices together, each of at most 2 rounds.
fn in_twos(config: &mut Config) {
    for_an_hour(config);
    let ci = config.ci.as_mut().expect("a declaration");
    ci.measure.get_mut("compare").expect("declared").slice_rounds = Some(2);
}

/// Has the runs of `compare` on the commit measure the first look in three slices of 2 rounds of `set`, whose head is
/// told apart once all 6 ran: the first, whose job passed in this many seconds, and the two after it, whose jobs are
/// `second` and pass.
fn a_look_in_three_runs(hub: &Hub, head: &str, took: u64, second: Vec<Check>) {
    let rows = |rounds| Some(("measurement", uploaded(&bench(rounds, &[("set", FASTER)]))));
    hub.github().of_workflow_in_turn(
        "measure.yml",
        head,
        vec![
            (
                vec![Check {
                    took: Some(took),
                    ..passed("bench")
                }],
                rows(1..=2),
            ),
            (second, rows(3..=4)),
            (vec![passed("bench")], rows(5..=6)),
        ],
    );
}

// The engine starts again after the first slice of a look ended and the second was dispatched: the call, given again,
// reads the first slice's run and follows the second's, dispatches the third once, and judges the 6 rounds of the three
// runs, once. Fails where a run that was asked for is asked for again, where the slices after the restart ask for other
// rounds, or where a part of the look is judged. Milliseconds alone; the one test of a look in several slices.
#[tokio::test]
async fn a_look_in_several_slices_given_again_between_two_dispatches_no_run_twice_and_is_judged_once() {
    use super::{again, loads};

    let hub = Hub::new().with(in_twos).sharing();
    let head = hub.committed().await;
    a_look_in_three_runs(&hub, &head, 4, vec![passed("bench")]);
    hub.github().runs_go_on_after(1);
    let asked = measured(&["compare"]);
    let call = hub.call();
    let (mut first, mut first_heard) = hosted(call, &[]);
    tokio::select! {
        said = hub.asked_as(&asked, call, &mut first) => panic!("the second slice is still running: {said}"),
        () = again::asked_for(&hub, 2) => {}
    }
    let mut reports = loads::reports(&mut first_heard);
    let taken = loads::taken_of(&mut reports);
    let [_, second] = taken.as_slice() else {
        panic!("one turn for each of the two dispatches: {taken:?}");
    };
    let ended: Vec<_> = loads::turns_of(&mut reports)
        .into_iter()
        .filter(|hold| hold.how == store::HoldEnd::Finished)
        .collect();
    hub.github().finish_runs();
    hub.github().runs_go_on_after(usize::MAX);
    let (stop, _heard) = hosted(call, &[]);
    let mut stop = stop.turns_without_end(vec![second.clone()]).ended_turns(ended);
    let said = hub.asked_as(&asked, call, &mut stop).await;
    assert_eq!(slices_asked(&hub), ["1 2 ", "3 2 set", "5 2 set"]);
    assert!(
        said.contains("in 3 slice(s), 6 rounds run and 6 judged: every job of every slice passed."),
        "{said}"
    );
    assert!(said.contains("It stopped because every piece ended."), "{said}");
    assert_eq!(
        said.matches("- set, `rps`, head over base, 6 rounds: ").count(),
        1,
        "{said}"
    );
    assert!(!said.contains("Nothing was judged"), "{said}");
}

// A first look whose slices cannot end in the time the slices may take together ran some rounds and judged none, and the
// result says both and why it stopped. The first slice's job took 35 seconds of the minute, so the two slices still owed
// would take over 60. Fails where the result says nothing of the rounds that ran, or that the measurement stopped for
// another reason. Milliseconds alone.
#[tokio::test]
async fn a_first_look_stopped_for_time_says_the_rounds_that_ran_and_that_none_was_judged() {
    let hub = Hub::new().with(|config| {
        measuring(config);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("declared").slice_rounds = Some(2);
    });
    let head = hub.committed().await;
    a_look_in_three_runs(&hub, &head, 35, vec![passed("bench")]);
    let call = hub.call();
    let (mut stop, _heard) = hosted(call, &[]);
    let said = hub.asked_as(&measured(&["compare"]), call, &mut stop).await;
    assert_eq!(slices_asked(&hub), ["1 2 "]);
    assert!(said.contains("in 1 slice(s), 2 rounds run and 0 judged: "), "{said}");
    assert!(
        said.contains("Nothing was judged: an interval needs 6 rounds, and 2 ran."),
        "{said}"
    );
    assert!(
        said.contains("It stopped because the rounds the next judgment needs would not end within the "),
        "{said}"
    );
}

// A first look whose later slice fails judged nothing, and the result says the rounds that ran, that none was judged and
// which run stopped it. Fails where the rows of the slices before the failed one are judged or the run is not named.
// Milliseconds alone.
#[tokio::test]
async fn a_first_look_whose_later_slice_fails_says_the_rounds_that_ran_and_which_run_stopped_it() {
    let hub = Hub::new().with(in_twos);
    let head = hub.committed().await;
    a_look_in_three_runs(
        &hub,
        &head,
        4,
        vec![check("bench", Outcome::Failed("failure".to_string()))],
    );
    let call = hub.call();
    let (mut stop, _heard) = hosted(call, &[]);
    let said = hub.asked_as(&measured(&["compare"]), call, &mut stop).await;
    assert_eq!(slices_asked(&hub), ["1 2 ", "3 2 set"]);
    assert!(said.contains("in 2 slice(s), 2 rounds run and 0 judged: "), "{said}");
    assert!(
        said.contains("Nothing was judged: an interval needs 6 rounds, and 2 ran."),
        "{said}"
    );
    assert!(
        said.contains("It stopped because the run of slice 2 finished and a job of it did not pass."),
        "{said}"
    );
}

// A measurement cancelled while its second slice runs: that run is cancelled on GitHub, no third is asked for, and the
// result says who cancelled it and why, with the first slice's rows judged. Fails where the run goes on, a further slice
// is dispatched, or the result says nothing of the cancel.
#[tokio::test]
async fn a_measurement_cancelled_while_a_slice_runs_cancels_that_run_and_asks_for_no_other() {
    use super::again;

    let hub = Hub::new().with(for_an_hour).sharing();
    let head = hub.committed().await;
    in_three_slices(&hub, &head);
    hub.github().runs_go_on_after(1);
    let asked = measured(&["compare"]);
    let call = hub.call();
    let cancels = Arc::new(Dropping::default());
    let (stop, _heard) = hosted(call, &[]);
    let mut stop = stop.dropping(cancels.clone());
    let (said, ()) = tokio::join!(hub.asked_as(&asked, call, &mut stop), async {
        again::asked_for(&hub, 2).await;
        let dropped = Dropped {
            by: work::Actor::Owner,
            why: "Enough.".to_string(),
        };
        assert!(cancels.drop_measure(0, dropped), "it is under way");
    });
    assert!(
        said.contains("the owner cancelled what was left of it, saying: Enough."),
        "{said}"
    );
    assert!(
        said.contains("set") && said.contains("get"),
        "what the first slice measured is kept: {said}"
    );
    assert_eq!(hub.dispatched().len(), 2, "no third slice is dispatched");
    let cancelled_runs = (hub.github().asked().into_iter())
        .filter(|asked| matches!(asked, Asked::Cancel(_)))
        .count();
    assert_eq!(cancelled_runs, 1, "the second slice's run is cancelled");
    let late = Dropped {
        by: work::Actor::Owner,
        why: "Again.".to_string(),
    };
    assert!(!cancels.drop_measure(0, late), "it came to its end");
}

// A measurement cancelled before its first slice is asked for is not run at all.
#[tokio::test]
async fn a_measurement_cancelled_before_it_is_asked_for_is_not_run() {
    let hub = Hub::new().with(for_an_hour).sharing();
    let head = hub.committed().await;
    in_three_slices(&hub, &head);
    let asked = measured(&["compare"]);
    let call = hub.call();
    let cancels = Arc::new(Dropping::default());
    let dropped = Dropped {
        by: work::Actor::Session("overseer".to_string()),
        why: "Not needed.".to_string(),
    };
    assert!(cancels.drop_measure(0, dropped));
    let (stop, _heard) = hosted(call, &[]);
    let said = hub.asked_as(&asked, call, &mut stop.dropping(cancels)).await;
    assert!(
        said.contains("The measurement compare was not run: the overseer cancelled it, saying: Not needed."),
        "{said}"
    );
    assert_eq!(hub.dispatched().len(), 0);
}

// One of two measurements of a call is cancelled: the other is run and judged, and the result gives both, the cancelled
// one as not run. Fails where the cancel drops the call's other measurement, or the cancelled one is dispatched.
#[tokio::test]
async fn cancelling_one_of_two_measurements_leaves_the_other_to_run() {
    let hub = Hub::new().with(for_an_hour).sharing();
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![passed("bench")]);
    let asked = measured(&["compare", "compare"]);
    let call = hub.call();
    let cancels = Arc::new(Dropping::default());
    let dropped = Dropped {
        by: work::Actor::Owner,
        why: "One is enough.".to_string(),
    };
    assert!(cancels.drop_measure(1, dropped));
    let (stop, _heard) = hosted(call, &[]);
    let said = hub.asked_as(&asked, call, &mut stop.dropping(cancels)).await;
    assert!(
        said.contains("It stopped because every piece ended."),
        "the first ran to its end: {said}"
    );
    assert!(
        said.contains("The measurement compare was not run: the owner cancelled it, saying: One is enough."),
        "{said}"
    );
    assert_eq!(hub.dispatched().len(), 2, "the two slices of the first alone");
}

// A call carried out again after the engine started again reads the cancel recorded before: the cancelled measurement
// is not dispatched, and the result says who cancelled it and why. Fails where the new process runs it.
#[tokio::test]
async fn a_cancel_kept_in_the_records_holds_for_the_call_carried_out_again() {
    let hub = Hub::new().with(measuring);
    hub.committed().await;
    let mut call = crate::tools::tests::run_tests_call();
    call.input = r#"{"measure":[{"name":"compare"}]}"#.to_string();
    let kept = Arc::make_mut(&mut call.kept);
    kept.records.push_halted(decide::Halted {
        halt: call.call,
        run: call.run,
        on: None,
        at: decide::Seq(1),
    });
    kept.measures_cancelled.push(work::MeasureCancelled {
        at: decide::Seq(2),
        call: call.call,
        place: 0,
    });
    kept.moments.push(work::Moment {
        from: decide::Seq(2),
        at: work::Time(0),
        launch: None,
        applied: None,
    });
    let mut acted = work::Acted::by(work::Actor::Session("overseer".to_string()));
    acted.why = Some("Not needed.".to_string());
    kept.acted.insert(decide::Seq(2), acted);
    let tools = Tools::new(
        hub.host.clone(),
        hub.repo.project.clone(),
        hub.repo.data.clone(),
        crate::git::tests::TAG.to_string(),
        Arc::new(Mutex::new(())),
        Querying::new(Limits::FIXED, None, &hub.repo.data, ""),
        Said::of(&repo_flows::beside()).expect("the tool's words"),
    );
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.call(call.clone(), service::CallReply::new(call.work, call.call, to));
    let said = loop {
        let message = heard.recv().await.expect("the carrier answers");
        if let service::Message::Happened {
            event: engine::Event::Done { result, .. } | engine::Event::Verified { result, .. },
            ..
        } = message
        {
            break result;
        }
    };
    assert!(
        said.contains("The measurement compare was not run: the overseer cancelled it, saying: Not needed."),
        "{said}"
    );
    assert!(hub.dispatched().is_empty());
}

// A measurement cancelled while it waits for its turn behind another work's is not run, and leaves the machine's queue:
// the holder keeps its turn, and the next to ask takes the machine once that turn ends. Fails where the cancelled one
// goes on waiting, is dispatched, or keeps its place in the queue.
#[tokio::test]
async fn a_measurement_cancelled_while_it_waits_for_the_machine_is_not_run_and_leaves_the_queue() {
    let soon = std::time::Duration::from_secs(10);
    let poll = std::time::Duration::from_millis(1);
    let machines = Arc::new(Machines::new(Arc::new(service::SystemClock)));
    let shared = |config: &mut Config| config.machines = machines.clone();
    let hub = Hub::new().with(for_an_hour).with(shared).sharing();
    hub.committed().await;
    let never = Stop::never();
    let holder = (machines.turn("14900k", store::WorkNumber(99), poll, &never).await)
        .unwrap()
        .expect("a turn");
    let call = hub.call();
    let cancels = Arc::new(Dropping::default());
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(77), to);
    let (stop, _heard) = hosted(call, &[]);
    let mut stop = stop.saying(reply.saying()).dropping(cancels.clone());
    let asked = measured(&["compare"]);
    let both = async {
        tokio::join!(hub.asked_as(&asked, call, &mut stop), async {
            loop {
                let message = came.recv().await.expect("the request says where it stands");
                if let service::Message::Along {
                    along: Some(service::Along::WaitsForMachine { .. }),
                    ..
                } = message
                {
                    break;
                }
            }
            let dropped = Dropped {
                by: work::Actor::Owner,
                why: "Enough.".to_string(),
            };
            assert!(cancels.drop_measure(0, dropped), "it has not ended");
        })
    };
    let (said, ()) = (tokio::time::timeout(soon, both).await).expect("the cancelled measurement stops waiting");
    assert!(
        said.contains("The measurement compare was not run: the owner cancelled it, saying: Enough."),
        "{said}"
    );
    assert!(hub.dispatched().is_empty(), "{:?}", hub.dispatched());
    drop(holder);
    let next = tokio::time::timeout(soon, machines.turn("14900k", store::WorkNumber(98), poll, &never)).await;
    assert!(
        next.expect("the cancelled one left the queue").unwrap().is_some(),
        "the next takes the machine"
    );
}

// A measurement of a paused work is cancelled without waiting for the work to go on: the call has its result, and nothing
// is dispatched. Fails where the call goes on waiting for the work to be resumed.
#[tokio::test]
async fn a_measurement_cancelled_while_its_work_is_paused_gives_the_call_its_result() {
    let hub = Hub::new().with(measuring);
    hub.committed().await;
    let mut call = crate::tools::tests::run_tests_call();
    call.input = r#"{"measure":[{"name":"compare"}]}"#.to_string();
    let records = &mut Arc::make_mut(&mut call.kept).records;
    records.push_halted(decide::Halted {
        halt: call.call,
        run: call.run,
        on: None,
        at: decide::Seq(1),
    });
    records.push_pauses(decide::Pause {
        at: decide::Seq(2),
        paused: true,
        by: decide::Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    let tools = Tools::new(
        hub.host.clone(),
        hub.repo.project.clone(),
        hub.repo.data.clone(),
        crate::git::tests::TAG.to_string(),
        Arc::new(Mutex::new(())),
        Querying::new(Limits::FIXED, None, &hub.repo.data, ""),
        Said::of(&repo_flows::beside()).expect("the tool's words"),
    );
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    tools.call(call.clone(), service::CallReply::new(call.work, call.call, to));
    let soon = std::time::Duration::from_secs(10);
    let result = async {
        loop {
            match heard.recv().await.expect("the carrier answers") {
                service::Message::Along {
                    along: Some(service::Along::WaitingForResume),
                    ..
                } => {
                    let cancel = service::MeasureCancel {
                        work: call.work,
                        call: call.call,
                        item: &call.item,
                        place: 0,
                        by: &work::Actor::Owner,
                        why: "Not now.",
                    };
                    assert!(tools.cancel_measure(&cancel), "it has not ended");
                }
                service::Message::Happened {
                    event: engine::Event::Done { result, .. } | engine::Event::Verified { result, .. },
                    ..
                } => break result,
                _ => {}
            }
        }
    };
    let said = (tokio::time::timeout(soon, result).await).expect("the paused call has its result once cancelled");
    assert!(
        said.contains("The measurement compare was not run: the owner cancelled it, saying: Not now."),
        "{said}"
    );
    assert!(hub.dispatched().is_empty());
}
