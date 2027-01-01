//! The existing fake GitHub and a machine whose replies, clock and stops are under the test's control.

use super::super::direct::{Pending, Reply, Ssh};
use super::fast::{hosted, junit_green, named};
use super::*;
use crate::settings::Direct;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Mutex as Lock;

#[derive(Default)]
struct Builder {
    pushes: Lock<Vec<(String, String)>>,
    calls: Lock<Vec<(String, Value)>>,
    hosts: Lock<Vec<String>>,
    replies: Lock<VecDeque<Reply>>,
    unavailable: std::sync::atomic::AtomicBool,
    began: tokio::sync::Notify,
}

impl Builder {
    fn reply(&self, status: i32, xml: &str) {
        self.replies.lock().unwrap().push_back(Reply {
            error: String::new(),
            status: Some(status),
            stdout: xml.as_bytes().to_vec(),
        });
    }
}

impl Ssh for Builder {
    fn push<'a>(&'a self, _: &'a Path, destination: &'a str, target: &'a str, with: With) -> Pending<'a, bool> {
        Box::pin(async move {
            assert!(with.env.iter().all(|(key, _)| key != TOKEN));
            self.pushes.lock().unwrap().push((destination.into(), target.into()));
            !self.unavailable.load(Ordering::Relaxed)
        })
    }

    fn command<'a>(
        &'a self,
        host: &'a str,
        command: &'a str,
        input: &'a [u8],
        _: Duration,
        file: Option<std::fs::File>,
    ) -> Pending<'a, Reply> {
        Box::pin(async move {
            self.hosts.lock().unwrap().push(host.into());
            assert!(input.ends_with(b"\n"));
            self.calls
                .lock()
                .unwrap()
                .push((command.into(), serde_json::from_slice(input).unwrap()));
            let mut reply = self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("only direct requests reach ssh");
            self.began.notify_one();
            if reply.status.is_none() {
                return std::future::pending().await;
            }
            let request: Value = serde_json::from_slice(input).unwrap();
            let xml = String::from_utf8(reply.stdout).unwrap();
            reply.stdout = xml
                .replace("$call", request["call"].as_str().unwrap_or_default())
                .replace("$commit", request["commit"].as_str().unwrap_or_default())
                .into_bytes();
            if let Some(mut file) = file {
                use std::io::Write;
                file.write_all(&reply.stdout).unwrap();
                reply.stdout.clear();
            }
            reply
        })
    }
}

fn machine(slots: usize) -> Direct {
    Direct {
        ssh: "builder".into(),
        slots,
    }
}

fn enabled(mut hub: Hub) -> (Hub, Arc<Builder>) {
    let builder = Arc::new(Builder::default());
    let host = Arc::get_mut(&mut hub.host).unwrap();
    let mut given = (*host.given()).clone();
    let ci = given.ci.as_mut().unwrap();
    ci.fast.direct = Some("bin/check".into());
    ci.full.whole.get_or_insert_with(|| flow::agents::Whole {
        receive: None,
        workflows: vec!["ci.yml".into()],
        too_long: "1m".into(),
    });
    host.given.set(given);
    host.project.github = Some(toml::from_str("repository = 'owner/name'").unwrap());
    host.take(Tuned {
        direct: Some(machine(1)),
        ..(*host.tuned()).clone()
    });
    host.ssh = builder.clone();
    (hub, builder)
}

pub(super) fn hosted_only(hub: Hub) -> Hub {
    enabled(hub).0
}

/// The branch of the batch item, whose calls the machine answers.
fn batch_branch(place: &Place) -> Branch<'_> {
    Branch {
        batch: true,
        ..branch(place)
    }
}

async fn ask(hub: &Hub, named: &Named, call: Asking, mut stop: Stop) -> Option<String> {
    hub.host
        .run_tests(&batch_branch(&hub.place()), named, call, &Mutex::new(()), &mut stop)
        .await
        .unwrap()
}

/// What the check waits for, where no machine took it.
async fn waits(hub: &Hub, named: &Named, call: Asking) -> String {
    let (place, repository, mut stop) = (hub.place(), Mutex::new(()), Stop::never());
    let failed = (hub.host)
        .run_tests(&batch_branch(&place), named, call, &repository, &mut stop)
        .await
        .unwrap_err();
    assert_eq!(failed.hindrance.unwrap().obstacle, decide::Obstacle::NoRunner);
    failed.why
}

const GREEN: &str = r#"<testsuites><properties>
<property name="wf.call" value="$call"/><property name="wf.commit" value="$commit"/>
<property name="wf.deferred" value="0"/></properties>
<testsuite name="unit"><testcase name="a" time="0.25"/></testsuite></testsuites>"#;

#[tokio::test]
async fn direct_pushes_once_keeps_names_out_of_the_shell_and_reads_the_fast_result() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    let base = hub.main_on_github();
    let xml = r#"<testsuites><properties><property name="wf.call" value="$call"/><property name="wf.commit" value="$commit"/><property name="wf.deferred" value="7"/></properties>
        <testsuite name="checks"><testcase name="lint"><failure>bad lint</failure></testcase></testsuite>
        <testsuite name="unit"><testcase name="a" time="0.25"/><testcase name="b"><failure>bad test</failure></testcase></testsuite>
        </testsuites>"#;
    builder.reply(1, xml);
    let hostile = "a' $(echo unsafe) `false` ; \" \\";
    let request = named(&["a", "b", hostile], &["lint"]);
    let call = hub.call();
    let (stop, mut heard) = hosted(call, &[]);
    let said = ask(&hub, &request, call, stop.test_time(Some(12500.0))).await.unwrap();
    for text in [
        "1 of the 3 tests passed",
        "0 of the 1 checks passed",
        "bad lint",
        "bad test",
        "a: passed in 0.25 s",
        "not run",
        "full build: 7",
    ] {
        assert!(said.contains(text), "{text} in {said}");
    }
    assert!(hub.dispatched().is_empty());
    assert_eq!(
        *builder.pushes.lock().unwrap(),
        [(
            "builder:wf-checks/owner/name.git".into(),
            format!("+{head}:refs/wf/{INSTALLATION}/1/{head}")
        )]
    );
    let calls = builder.calls.lock().unwrap();
    let [(command, input)] = &calls[..] else {
        panic!("one command")
    };
    assert!(command.contains("'bin/check' run 60"));
    assert!(!command.contains("unsafe"));
    assert_eq!(input["commit"], head);
    assert_eq!(input["work"], 1);
    assert_eq!(input["base"], base);
    assert_eq!(input["tests"], serde_json::json!(request.tests));
    assert_eq!(input["checks"], serde_json::json!(["lint"]));
    assert_eq!(input["seconds"], 60);
    assert_eq!(input["test_seconds"], 13);
    let readings = ends::timed(&mut heard);
    let [read] = &readings[..] else { panic!("one reading") };
    assert_eq!(read.source, work::Source::Fast);
    assert_eq!(read.run, None);
    assert!(read.workflow.is_empty());
    assert_eq!(read.base.as_ref().unwrap().commit, base);
    assert_eq!(read.jobs[0].passed, Some(false));
    assert_eq!(read.tests.len(), 2);
    assert!(read.tests.iter().any(|test| test.millis == Some(250)));
}

#[tokio::test]
async fn either_half_alone_keeps_the_hosted_workflow() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    for has_machine in [true, false] {
        let mut given = (*hub.host.given()).clone();
        let whole = &mut given.ci.as_mut().unwrap().full.whole;
        *whole = whole.take().filter(|_| !has_machine);
        hub.host.given.set(given);
        hub.host.take(Tuned {
            direct: has_machine.then(|| machine(1)),
            ..(*hub.host.tuned()).clone()
        });
        let said = ask(&hub, &named(&["tools::tests::a"], &[]), hub.call(), Stop::never())
            .await
            .unwrap();
        assert!(said.contains("The fast workflow ran"), "{said}");
        enabled_whole(&hub);
    }
    assert_eq!(hub.dispatched().len(), 2);
    assert!(builder.pushes.lock().unwrap().is_empty());
}

fn enabled_whole(hub: &Hub) {
    let mut given = (*hub.host.given()).clone();
    given.ci.as_mut().unwrap().full.whole = Some(flow::agents::Whole {
        receive: None,
        workflows: vec!["ci.yml".into()],
        too_long: "1m".into(),
    });
    hub.host.given.set(given);
}

async fn advance(seconds: u64) {
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(seconds)).await;
    tokio::time::resume();
}

// A machine that is away, or that answers with nothing to read, holds the call. Nothing goes hosted, whether a runner
// stands ready or not.
#[tokio::test]
async fn a_call_waits_for_its_machine_and_goes_nowhere_else() {
    let (hub, builder) = enabled(Hub::new());
    hub.committed().await;
    let (request, call) = (named(&["a"], &[]), hub.call());
    builder.unavailable.store(true, Ordering::Relaxed);
    let why = waits(&hub, &request, call).await;
    assert!(why.contains("builder could not be reached"), "{why}");
    builder.unavailable.store(false, Ordering::Relaxed);
    // Within the minute the machine is not tried.
    advance(55).await;
    waits(&hub, &request, call).await;
    assert_eq!(builder.pushes.lock().unwrap().len(), 1);
    advance(5).await;
    builder.reply(255, "<testsuite");
    waits(&hub, &request, call).await;
    advance(60).await;
    builder.reply(1, "bad");
    let why = waits(&hub, &request, call).await;
    assert!(why.contains("no readable answer"), "{why}");
    builder.reply(0, GREEN);
    let said = ask(&hub, &request, call, Stop::never()).await.unwrap();
    assert!(said.contains("a: passed"), "{said}");
    {
        // The command keeps its replies. A lost one is asked for again, one with nothing to read is not.
        let calls = builder.calls.lock().unwrap();
        let ids: Vec<_> = calls.iter().map(|(_, input)| &input["call"]).collect();
        assert_eq!(ids[0], ids[1]);
        assert_ne!(ids[1], ids[2]);
    }
    builder.reply(124, "");
    let said = ask(&hub, &request, hub.call(), Stop::never()).await.unwrap();
    assert!(said.contains("time limit"), "{said}");
    builder.reply(255, GREEN);
    let call = hub.call();
    let (stop, mut heard) = hosted(call, &[]);
    let said = ask(&hub, &request, call, stop).await.unwrap();
    assert!(
        said.contains("a: passed") && said.contains("exit status is unknown"),
        "{said}"
    );
    let readings = ends::timed(&mut heard);
    let job = &readings[0].jobs[0];
    assert_eq!(job.passed, None);
    assert!(job.cut_off);
    assert_eq!(
        driver::requests::Request::of(WORK, &readings[0], None).unwrap().ran,
        None
    );
    assert!(hub.dispatched().is_empty());
}

#[tokio::test(start_paused = true)]
async fn slots_are_shared_in_arrival_order_and_a_dropped_wait_leaves_the_queue() {
    use futures_util::FutureExt;
    let machines = machines();
    let (dest, stop) = (machine(2), Stop::never());
    let take = || machines.direct(&dest, &stop);
    let first = take().await.unwrap().unwrap();
    let second = take().await.unwrap().unwrap();
    let mut third = Box::pin(take());
    let mut fourth = Box::pin(take());
    let mut fifth = Box::pin(take());
    assert!(third.as_mut().now_or_never().is_none());
    assert!(fourth.as_mut().now_or_never().is_none());
    assert!(fifth.as_mut().now_or_never().is_none());
    drop(fourth);
    drop(first);
    assert!(fifth.as_mut().now_or_never().is_none());
    let third = third.await.unwrap().unwrap();
    assert!(fifth.as_mut().now_or_never().is_none());
    drop(second);
    let _last = fifth.await.unwrap().unwrap();
    assert_eq!(machines.queued("ssh/builder"), 0);
    drop(third);
}

#[tokio::test]
async fn stopping_then_asking_again_uses_the_same_ref_and_call_and_removal_needs_no_push() {
    let (mut hub, builder) = enabled(Hub::new());
    hub.committed().await;
    let request = named(&["a"], &[]);
    let call = hub.call();
    let (tell, told) = tokio::sync::watch::channel(false);
    builder.replies.lock().unwrap().push_back(Reply {
        error: String::new(),
        status: None,
        stdout: vec![],
    });
    let cancel = async {
        builder.began.notified().await;
        tell.send(true).unwrap();
    };
    let (answer, ()) = tokio::join!(ask(&hub, &request, call, Stop::told_by(told)), cancel);
    assert_eq!(answer, None);
    assert_eq!(hub.host.config.machines.placed("ssh/builder"), 0);
    restart(&mut hub);
    let mut given = (*hub.host.given()).clone();
    given.ci.as_mut().unwrap().fast.workflow = "renamed.yml".into();
    hub.host.given.set(given);
    builder.reply(0, GREEN);
    assert!(
        ask(&hub, &request, call, Stop::never())
            .await
            .unwrap()
            .contains("a: passed")
    );
    restart(&mut hub);
    builder.reply(0, GREEN);
    ask(&hub, &request, hub.call(), Stop::never()).await.unwrap();
    builder.reply(0, "");
    hub.host.remove_builds(WORK).await;
    let pushes = builder.pushes.lock().unwrap();
    assert_eq!(pushes.len(), 3);
    assert_eq!(pushes[0], pushes[1]);
    let calls = builder.calls.lock().unwrap();
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[0], calls[1]);
    assert_ne!(calls[1].1["call"], calls[2].1["call"]);
    assert!(calls[3].0.contains("'bin/check' remove"));
    assert_eq!(calls[3].1["work"], 1);
    assert!(calls.iter().all(|(_, request)| request.get("attempt").is_none()));
    assert!(hub.dispatched().is_empty());
}

// Hold the slot until the caller queues. Advance the clock only while all it can do is wait.
#[tokio::test]
async fn a_direct_wait_and_run_have_separate_times_in_the_fast_reading() {
    let (hub, builder) = enabled(Hub::new());
    hub.committed().await;
    builder.reply(0, GREEN);
    let machines = &hub.host.config.machines;
    machines.monitor.configure(&["builder".to_string()].into());
    let held = machines.direct(&machine(1), &Stop::never()).await.unwrap().unwrap();
    let call = hub.call();
    let (stop, mut events) = hosted(call, &[]);
    let give_up = async {
        let mut changes = machines.changes();
        while machines.queued("ssh/builder") == 0 {
            changes.changed().await.unwrap();
        }
        advance(500).await;
        drop(held);
    };
    let request = named(&["a"], &[]);
    let (answer, ()) = tokio::join!(ask(&hub, &request, call, stop), give_up);
    assert!(answer.unwrap().contains("a: passed"));
    let readings = ends::timed(&mut events);
    let this = driver::requests::Request::of(WORK, &readings[0], None).unwrap();
    assert!(machines.monitor.current()["builder"].is_empty());
    let (name, check) = service::machine::Check::of(WORK.0, &readings[0]).unwrap();
    assert_eq!(name, "builder");
    assert_eq!(check.asked, this.created);
    assert_eq!(check.waited, this.queued);
    assert_eq!(check.ran, this.ran);
    assert_eq!(check.kind, service::machine::Kind::Named);
    assert_eq!(check.passed, Some(true));
    assert!(this.queued >= 500_000);
    assert!(this.ran.unwrap() < this.queued);
    assert_eq!(this.machine.as_deref(), Some("ssh/builder"));
}

// Run the actual far end over pipes. The grandchild escapes the parent's process group before
// announcing itself. No sleep or process-table polling can make a race pass.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn closing_the_channel_stops_the_remote_command_and_a_child_in_another_session() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("check's name");
    std::fs::write(
        &program,
        r#"#!/usr/bin/env python3
import os, signal, sys
if sys.argv[1] == "remove":
    sys.exit(255)
if os.fork() == 0:
    os.setsid()
    print(os.getppid(), os.getpid(), flush=True)
signal.pause()
"#,
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    let command = |action, limit| {
        let cmd = super::super::direct::remote(program.to_str().unwrap(), action, limit);
        crate::process::shell(&cmd, dir.path(), &[])
    };
    let bound = Duration::from_secs(10);
    let counter = dir.path().join("wf-last-id-1");
    std::fs::write(&counter, r#"[9,"run","old"]"#).unwrap();
    let line = "{\"repository\":\".\",\"installation\":\"id\",\"work\":1,\"call\":\"a\"}\n";
    let mut channel = crate::process::Dialogue::begin(command("run", bound), bound).unwrap();
    channel.say(line).await.unwrap();
    let ids = channel.hear().await.unwrap();
    let (status, errors) = channel.end().await.unwrap();
    assert_eq!(status.code(), Some(124), "{ids} {errors}");
    assert_eq!(std::fs::read_to_string(&counter).unwrap(), "10");
    assert_eq!(ids.split_whitespace().count(), 2);
    for pid in ids.split_whitespace() {
        assert!(!Path::new("/proc").join(pid).exists(), "{pid} was left running");
    }
    let output = crate::process::output_open(command("remove", bound), line.as_bytes(), bound, None)
        .await
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "a program exiting 255 cannot mean a lost connection"
    );
    assert_eq!(std::fs::read_to_string(counter).unwrap(), "11");
}

#[tokio::test(start_paused = true)]
async fn a_late_answer_from_another_slot_cannot_end_the_minute_early() {
    let machines = machines();
    let (dest, stop) = (machine(2), Stop::never());
    let take = || machines.direct(&dest, &stop);
    let (first, _) = take().await.unwrap().unwrap();
    let (second, _) = take().await.unwrap().unwrap();
    first.answered(false);
    drop(first);
    tokio::time::advance(Duration::from_secs(59)).await;
    second.answered(true);
    assert!(take().await.unwrap().is_none());
    tokio::time::advance(Duration::from_secs(1)).await;
    let (retry, _) = take().await.unwrap().unwrap();
    retry.answered(true);
}

#[tokio::test]
async fn checks_alone_run_direct_and_missing_cases_cannot_turn_a_reading_green() {
    let (hub, builder) = enabled(Hub::new());
    hub.committed().await;
    let request = named(&[], &["lint"]);
    for passed in [true, false] {
        let call = hub.call();
        let xml = GREEN
            .replace("unit", "checks")
            .replace("name=\"a\"", if passed { "name=\"lint\"" } else { "name=\"other\"" });
        builder.reply(0, &xml);
        let (stop, mut heard) = hosted(call, &[]);
        let said = ask(&hub, &request, call, stop).await.unwrap();
        assert_eq!(said.contains("1 of the 1 checks passed"), passed, "{said}");
        assert_eq!(ends::timed(&mut heard)[0].jobs[0].passed, Some(passed));
    }
    assert!(hub.dispatched().is_empty());
}

// Keep only disk and the two outside systems. In particular, forget flights, slots and cooldowns.
fn restart(hub: &mut Hub) {
    let mut config = hub.config_with_given();
    config.machines = machines();
    let mut project = hub.host.project.clone();
    project.github.as_mut().unwrap().direct = hub.host.tuned().direct.clone();
    let host = Arc::get_mut(&mut hub.host).unwrap();
    let api = std::mem::replace(&mut host.api, Fake::new(Path::new("unused").into()));
    let ssh = host.ssh.clone();
    *host = GitHub::new(api, project, config);
    host.ssh = ssh;
}

#[tokio::test]
async fn a_second_call_for_the_work_waits_before_taking_a_slot() {
    use futures_util::FutureExt;
    let (hub, _) = enabled(Hub::new());
    let machines = &hub.host.config.machines;
    let dest = machine(2);
    machines.set_direct(&dest);
    let _first = machines.writer(WORK).await;
    let _slot = machines.direct(&dest, &Stop::never()).await.unwrap().unwrap();
    let given = hub.host.given();
    let request = super::super::fast::Request {
        work: WORK,
        asking: hub.call(),
        commit: "head",
        given: &given,
        again: 0,
        runs: super::super::fast::Runs::Own,
        lot_input: None,
        reads: None,
    };
    let stop = Stop::never();
    let names = named(&["a"], &[]);
    let mut next = std::pin::pin!(
        hub.host
            .direct(&dest, request, &names, &stop, |lines| lines.join("\n\n"))
    );
    assert!(next.as_mut().now_or_never().is_none());
    assert_eq!(machines.placed("ssh/builder"), 1);
    let _other = machines.writer(WorkNumber(2)).await;
    assert!(machines.direct(&dest, &stop).now_or_never().unwrap().unwrap().is_some());
}

#[tokio::test]
async fn the_recorded_direct_reading_keeps_its_answer_across_a_restart() {
    let (mut hub, builder) = enabled(Hub::new());
    hub.committed().await;
    let call = hub.call();
    let Asking::Call(id) = call else { unreachable!() };
    let (stop, mut heard) = hosted(call, &[]);
    let request = named(&["a"], &[]);
    builder.reply(0, GREEN);
    let first = ask(&hub, &request, call, stop).await.unwrap();
    let reading = ends::timed(&mut heard).pop().unwrap();
    assert_eq!(reading.jobs[0].passed, Some(true));
    let mut kept = work::Work::default();
    kept.timed.push(work::Timed {
        at: decide::Seq(1),
        reading,
    });
    restart(&mut hub);
    builder.reply(1, "broken");
    let stop = Stop::never().workflow_call(id, Arc::new(kept));
    assert_eq!(ask(&hub, &request, call, stop).await.unwrap(), first);
    assert_eq!(builder.calls.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn removal_times_out_while_waiting_for_a_slot() {
    let (hub, builder) = enabled(Hub::new());
    hub.committed().await;
    builder.reply(0, GREEN);
    ask(&hub, &named(&["a"], &[]), hub.call(), Stop::never()).await;
    tokio::time::pause();
    let machines = &hub.host.config.machines;
    let _hold = machines.direct(&machine(1), &Stop::never()).await.unwrap().unwrap();
    let result = tokio::time::timeout(Duration::from_secs(61), hub.host.remove_direct(WORK))
        .await
        .unwrap();
    assert!(result.unwrap_err().contains("minute"));
    assert_eq!(machines.queued("ssh/builder"), 0);
    assert_eq!(builder.calls.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn queued_calls_observe_a_lower_limit_and_wake_on_a_raise() {
    use futures_util::FutureExt;
    let (hub, _) = enabled(Hub::new());
    let machines = &hub.host.config.machines;
    let set = |slots| {
        hub.host.take(Tuned {
            direct: Some(machine(slots)),
            ..(*hub.host.tuned()).clone()
        })
    };
    set(2);
    let (dest, stop) = (machine(2), Stop::never());
    let take = || machines.direct(&dest, &stop);
    let _first = take().await.unwrap().unwrap();
    let second = take().await.unwrap().unwrap();
    let mut third = std::pin::pin!(take());
    assert!(third.as_mut().now_or_never().is_none());
    set(1);
    drop(second);
    assert!(third.as_mut().now_or_never().is_none());
    let mut changes = machines.changes();
    set(2);
    assert!(changes.has_changed().unwrap());
    changes.borrow_and_update();
    assert!(third.as_mut().now_or_never().unwrap().unwrap().is_some());
}

#[tokio::test]
async fn removal_after_a_restart_remembers_every_destination_even_when_disabled() {
    let (mut hub, builder) = enabled(Hub::new());
    hub.committed().await;
    for host in ["builder", "second"] {
        let mut dest = machine(1);
        dest.ssh = host.into();
        hub.host.take(Tuned {
            direct: Some(dest),
            ..(*hub.host.tuned()).clone()
        });
        builder.reply(0, GREEN);
        ask(&hub, &named(&["a"], &[]), hub.call(), Stop::never()).await;
    }
    hub.host.take(Tuned {
        direct: None,
        ..(*hub.host.tuned()).clone()
    });
    let mut given = (*hub.host.given()).clone();
    given.ci.as_mut().unwrap().fast.direct = None;
    hub.host.given.set(given);
    restart(&mut hub);
    builder.reply(0, "");
    builder.reply(0, "");
    hub.host.remove_builds(WORK).await;
    assert_eq!(
        *builder.hosts.lock().unwrap(),
        ["builder", "second", "builder", "second"]
    );
    assert!(
        builder.calls.lock().unwrap()[2..]
            .iter()
            .all(|(cmd, _)| cmd.contains("'bin/check' remove"))
    );
}

#[tokio::test]
async fn a_passing_document_needs_the_right_call_commit_and_deferred_count() {
    let (hub, builder) = enabled(Hub::new());
    hub.committed().await;
    for (key, value) in [("wf.call", "$call"), ("wf.commit", "$commit"), ("wf.deferred", "0")] {
        let property = format!(r#"<property name="{key}" value="{value}"/>"#);
        for replacement in [String::new(), property.replace(value, "invalid"), property.repeat(2)] {
            builder.reply(0, &GREEN.replace(&property, &replacement));
            let why = waits(&hub, &named(&["a"], &[]), hub.call()).await;
            assert!(why.contains(key), "{why}");
        }
    }
    assert!(hub.dispatched().is_empty());
}

#[tokio::test]
async fn replay_precedes_a_new_conflict_with_main_and_a_changed_worktree() {
    let (hub, builder) = enabled(Hub::new());
    hub.committed().await;
    let call = hub.call();
    let Asking::Call(id) = call else { unreachable!() };
    let request = named(&["a"], &[]);
    let (stop, mut heard) = hosted(call, &[]);
    builder.reply(0, GREEN);
    let first = ask(&hub, &request, call, stop).await.unwrap();
    let mut kept = work::Work::default();
    kept.timed.push(work::Timed {
        at: decide::Seq(1),
        reading: ends::timed(&mut heard).pop().unwrap(),
    });
    let mut stop = Stop::never().workflow_call(id, Arc::new(kept));
    let repo = &hub.repo.project.repo;
    let main = commit(repo, "farewell.txt", "A conflicting change.\n");
    run(repo, &["update-ref", &hub.host.kept_main(), &main]);
    let place = hub.place();
    let branch = batch_branch(&place);
    let repository = Mutex::new(());
    let check = |asking, stop| {
        crate::tools::run_tests(
            &hub.host,
            &hub.repo.project,
            &branch,
            &request,
            (asking, false),
            &repository,
            stop,
        )
    };
    let mut fresh_stop = Stop::never();
    let fresh = check(hub.call(), &mut fresh_stop).await.unwrap().unwrap();
    assert!(fresh.contains("nothing was checked"), "{fresh}");
    assert_eq!(check(call, &mut stop).await.unwrap().unwrap(), first);
    run(&place.dir, &["checkout", "--detach", "-q"]);
    assert_eq!(ask(&hub, &request, call, stop).await.unwrap(), first);
    assert_eq!(builder.calls.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_prepared_host_changes_no_live_limit_until_activation() {
    use futures_util::FutureExt;
    let (hub, _) = enabled(Hub::new());
    let machines = &hub.host.config.machines;
    let (dest, stop) = (machine(1), Stop::never());
    let _held = machines.direct(&dest, &stop).await.unwrap().unwrap();
    let mut next = std::pin::pin!(machines.direct(&dest, &stop));
    assert!(next.as_mut().now_or_never().is_none());
    let mut project = hub.host.project.clone();
    project.github.as_mut().unwrap().direct = Some(machine(2));
    let prepare = || {
        Arc::new(GitHub::new(
            Fake::new(hub.github().bare.clone()),
            project.clone(),
            hub.config_with_given(),
        ))
    };
    drop(prepare());
    assert!(next.as_mut().now_or_never().is_none());
    let prepared = prepare();
    assert!(next.as_mut().now_or_never().is_none());
    GitHub::activate(&prepared);
    assert!(next.as_mut().now_or_never().unwrap().unwrap().is_some());
}

// Exercise the actual supervisor without ssh. The project's command returns the line it got.
#[cfg(target_os = "linux")]
async fn numbered(dir: &Path, request: &Value) -> Value {
    std::fs::write(
        dir.join("run"),
        r#"IFS= read -r line
printf '%s\n' "$line"
"#,
    )
    .unwrap();
    let bound = Duration::from_secs(10);
    let cmd = super::super::direct::remote("/bin/sh", "run", bound);
    let output = crate::process::output_open(
        crate::process::shell(&cmd, dir, &[]),
        format!("{request}\n").as_bytes(),
        bound,
        None,
    )
    .await
    .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn an_unfinished_call_can_resume_after_another_writer_ran_first() {
    let dir = tempfile::tempdir().unwrap();
    let request = |call: &str| serde_json::json!({"repository":".","installation":"id","work":1,"call":call});
    let first = numbered(dir.path(), &request("a")).await;
    let other = numbered(dir.path(), &request("b")).await;
    let resumed = numbered(dir.path(), &request("a")).await;
    assert_eq!(first["attempt"], 1);
    assert_eq!(other["attempt"], 2);
    assert_eq!(resumed["attempt"], 3);
    assert_eq!(first["call"], resumed["call"]);
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn losing_the_local_dispatch_record_cannot_reset_the_builders_number() {
    let (mut hub, builder) = enabled(Hub::new());
    hub.committed().await;
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("wf-checks/owner/name.git");
    std::fs::create_dir_all(&bare).unwrap();
    let path = hub
        .host
        .config
        .direct_dir
        .join(WORK.0.to_string())
        .join("requests.json");
    for expected in [1, 2] {
        builder.reply(0, GREEN);
        ask(&hub, &named(&["a"], &[]), hub.call(), Stop::never()).await;
        let input = builder.calls.lock().unwrap().last().unwrap().1.clone();
        let received = numbered(dir.path(), &input).await;
        assert_eq!(received["attempt"], expected);
        assert_eq!(received["call"], input["call"]);
        std::fs::remove_file(&path).unwrap();
        restart(&mut hub);
    }
}

async fn reach(hub: &Hub, head: &str, asking: Asking) -> Verdict {
    let (place, stop) = (hub.place(), Stop::never());
    let workflows = ["ci.yml".to_string(), "gate.yml".to_string()];
    let branch = branch(&place);
    let checked = hub.host.reach(&branch, head, &workflows, asking, &stop);
    checked.await.unwrap().unwrap()
}

#[tokio::test]
async fn only_the_batch_item_asks_the_machine() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    let github = hub.github();
    github.fast(&head, vec![passed("everything")], Some(("test-results", junit_green())));
    let place = hub.place();
    let mut stop = Stop::never();
    let request = named(&["a"], &[]);
    let said = hub
        .host
        .run_tests(&branch(&place), &request, hub.call(), &Mutex::new(()), &mut stop)
        .await;
    assert!(said.unwrap().is_some());
    assert_eq!(hub.dispatched().len(), 1);
    assert!(builder.pushes.lock().unwrap().is_empty());
    assert!(builder.calls.lock().unwrap().is_empty());
}

/// The check of a work alone, where both full workflows end so.
async fn alone(outcome: Outcome) -> String {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    for (workflow, job) in [("ci.yml", "lint"), ("gate.yml", "gate")] {
        let runs = vec![check(job, outcome.clone())];
        let results = Some(("test-results", junit_green()));
        hub.github().of_workflow(workflow, &head, runs, results);
    }
    let checked = reach(&hub, &head, hub.round()).await;
    assert!(builder.calls.lock().unwrap().is_empty());
    assert!(cancelled(&hub).is_empty());
    for workflow in ["ci.yml", "gate.yml"] {
        assert!(values_named(&hub, workflow, "commit").iter().any(|all| all[0] == head));
    }
    checked.failed.unwrap_or_default()
}

// A work is judged by every full workflow, hosted, on its own commit.
#[tokio::test]
async fn a_work_is_checked_whole_on_its_own_commit() {
    assert_eq!(alone(Outcome::Passed).await, "");
}

#[tokio::test]
async fn a_work_checked_whole_is_told_every_failure_at_once() {
    let said = alone(Outcome::Failed("failure".into())).await;
    assert!(said.contains("lint") && said.contains("gate"), "{said}");
}

#[tokio::test]
async fn replay_includes_the_untracked_files_or_the_lock_outcome() {
    use crate::tools::tests::{answer_with_stop, two_lock_files};
    for (input, expected) in [
        (r#"{"tests":["a"]}"#, "excluded.txt"),
        (r#"{"lock":true,"tests":["a"]}"#, "LOCK-STANDING"),
    ] {
        let (mut hub, builder) = enabled(Hub::new());
        hub.committed().await;
        let file = hub.place().dir.join("excluded.txt");
        if expected == "excluded.txt" {
            std::fs::write(&file, "outside the commit").unwrap();
        }
        let id = HaltId(1);
        let (mut stop, mut heard) = hosted(Asking::Call(id), &[]);
        builder.reply(0, GREEN);
        let locking = two_lock_files();
        let first = answer_with_stop(&hub.host, &hub.repo, "run_tests", input, &locking, true, &mut stop).await;
        assert!(first.contains(expected) && first.contains("a: passed"), "{first}");
        let mut kept = work::Work::default();
        kept.timed.push(work::Timed {
            at: decide::Seq(1),
            reading: ends::timed(&mut heard).pop().unwrap(),
        });
        restart(&mut hub);
        if file.exists() {
            std::fs::remove_file(file).unwrap();
        }
        let mut stop = Stop::never().workflow_call(id, Arc::new(kept));
        let again = answer_with_stop(&hub.host, &hub.repo, "run_tests", input, &locking, true, &mut stop).await;
        assert_eq!(again, first);
        assert_eq!(builder.calls.lock().unwrap().len(), 1);
    }
}

const WHOLE: &str = r#"<testsuites><properties>
<property name="wf.call" value="$call"/><property name="wf.commit" value="$commit"/>
<property name="wf.deferred" value="0"/></properties>
<testsuite name="checks"><testcase name="proof.yml"/></testsuite></testsuites>"#;

fn batch_hub(mixed: bool) -> (Hub, Arc<Builder>) {
    batch_on(Hub::new(), mixed)
}

fn batch_on(hub: Hub, mixed: bool) -> (Hub, Arc<Builder>) {
    enabled(hub.with(|config| {
        super::record::publishing(config);
        let full = &mut config.ci.as_mut().unwrap().full;
        if !mixed {
            full.workflows.clear();
        }
        full.workflows.push("proof.yml".into());
        full.whole = Some(flow::agents::Whole {
            receive: None,
            workflows: vec!["proof.yml".into()],
            too_long: "40m".into(),
        });
    }))
}

async fn whole(hub: &Hub, head: &str, asking: Asking) -> (Verdict, Option<String>) {
    try_whole(hub, head, asking).await.unwrap()
}

async fn try_whole(hub: &Hub, head: &str, asking: Asking) -> Result<(Verdict, Option<String>), Failed> {
    use crate::host::{LotEntry, Manifest};
    let place = hub.place();
    let b = branch(&place);
    let base = hub.main_on_github();
    let entries = [LotEntry::new(&b, head.into(), head.into())];
    let record = std::sync::OnceLock::new();
    let mut manifest = Manifest::new(&base, &entries).unwrap();
    manifest.publication = Some(&record);
    let verdict = hub
        .host
        .verdict(
            &b,
            manifest,
            &hub.host.check_settings(),
            asking,
            &Mutex::new(()),
            &mut Stop::never(),
        )
        .await?
        .unwrap();
    Ok((verdict, record.into_inner()))
}

#[tokio::test]
async fn whole_publishes_both_sources_after_reservation_and_promotes_the_build() {
    let (hub, builder) = batch_hub(true);
    let head = hub.committed().await;
    builder.reply(0, WHOLE);
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", junit_green())),
    );
    let (verdict, payload) = whole(&hub, &head, hub.round()).await;
    assert!(verdict.failed.is_none(), "{:?}", verdict.failed);
    assert!(hub.github().check_runs_made().is_empty());
    assert_eq!(hub.dispatched().len(), 1);
    let payload = payload.unwrap();
    hub.host.publish_batch(&head, &payload).await.unwrap();
    let made = hub.github().check_runs_made();
    let record: Value = serde_json::from_str(&made[0].1.text).unwrap();
    assert_eq!(record["version"], 2);
    assert_eq!(
        record["runs"][0],
        serde_json::json!({"workflow":"ci.yml","run":hub.run_of("ci.yml"),"attempt":1})
    );
    let (command, input) = builder.calls.lock().unwrap()[0].clone();
    assert!(command.contains("'bin/check' whole 2400"));
    assert_eq!(input["base"], hub.main_on_github());
    assert_eq!(input["commit"], head);
    assert_eq!(input["checks"], serde_json::json!(["proof.yml"]));
    assert_eq!(
        record["runs"][1],
        serde_json::json!({"workflow":"proof.yml","machine":"builder","call":input["call"]})
    );
    hub.github().branch_at("main", &head);
    for status in [1, 0] {
        builder.reply(status, "");
        let result = hub.host.promote_batch(WORK, &head, &payload).await;
        assert_eq!(result.is_ok(), status == 0);
        let (command, promotion) = builder.calls.lock().unwrap().last().unwrap().clone();
        assert!(command.contains("'bin/check' main 60"));
        for field in ["work", "commit", "call", "installation", "repository"] {
            assert_eq!(promotion[field], input[field]);
        }
    }
}

#[tokio::test]
async fn whole_mends_in_the_same_directory_and_keeps_a_failed_verdict() {
    let (hub, builder) = batch_hub(false);
    let head = hub.committed().await;
    builder.reply(1, &bad_proof());
    let (verdict, record) = whole(&hub, &head, hub.round()).await;
    assert!(record.is_none());
    assert!(verdict.failed.unwrap().contains("bad proof"));
    let next = commit(&hub.place().dir, "repair", "fixed");
    builder.reply(0, WHOLE);
    let (_, record) = whole(&hub, &next, hub.round()).await;
    assert!(record.is_some());
    let calls = builder.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_ne!(calls[0].1["call"], calls[1].1["call"]);
    assert_eq!(calls[0].1["work"], calls[1].1["work"]);
    assert!(hub.dispatched().is_empty());
}

#[tokio::test]
async fn whole_waits_for_its_machine_when_away() {
    let (hub, builder) = batch_hub(false);
    let head = hub.committed().await;
    builder.unavailable.store(true, Ordering::Relaxed);
    let failed = try_whole(&hub, &head, hub.round()).await.err().unwrap();
    assert_eq!(failed.hindrance.unwrap().obstacle, decide::Obstacle::NoRunner);
    assert!(failed.why.contains("could not be reached"), "{}", failed.why);
    assert!(hub.dispatched().is_empty());
}

// The workflows of the machine wait for it. The others run hosted beside, and are not asked for twice.
#[tokio::test]
async fn whole_without_a_verdict_waits_and_asks_its_machine_by_a_new_call() {
    let (hub, builder) = batch_hub(true);
    let head = hub.committed().await;
    let lacking = "proof.yml\"><skipped message=\"no toolchain\"/></testcase>";
    builder.reply(1, &WHOLE.replace("proof.yml\"/>", lacking));
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", junit_green())),
    );
    let ask = |n| Asking::Round(RunId(9), n);
    let failed = try_whole(&hub, &head, ask(1)).await.err().unwrap();
    assert_eq!(failed.hindrance.unwrap().obstacle, decide::Obstacle::NoRunner);
    assert!(failed.why.contains("proof.yml (no toolchain)"), "{}", failed.why);
    advance(61).await;
    builder.reply(0, WHOLE);
    assert!(whole(&hub, &head, ask(2)).await.1.is_some());
    assert_eq!(workflows_asked(&hub), ["ci.yml"]);
    let calls = builder.calls.lock().unwrap();
    assert_ne!(calls[0].1["call"], calls[1].1["call"]);
}

// What failed before the time ran out goes to the mender.
#[tokio::test]
async fn whole_that_runs_out_of_time_keeps_its_failures() {
    let (hub, builder) = batch_hub(false);
    let head = hub.committed().await;
    builder.reply(124, &bad_proof());
    let (verdict, record) = whole(&hub, &head, hub.round()).await;
    assert!(record.is_none());
    assert_eq!(verdict.names, ["proof.yml"]);
    let said = verdict.failed.unwrap();
    assert!(said.contains("time limit") && said.contains("bad proof"), "{said}");
}

// A machine may be slow once. A commit that runs out of time twice goes to the mender, with what had not finished.
#[tokio::test]
async fn whole_that_runs_out_of_time_twice_on_a_commit_failed() {
    let (hub, builder) = batch_hub(false);
    let head = hub.committed().await;
    let ask = |n| Asking::Round(RunId(9), n);
    builder.reply(124, "");
    let failed = try_whole(&hub, &head, ask(1)).await.err().unwrap();
    assert_eq!(failed.hindrance.unwrap().obstacle, decide::Obstacle::NoRunner);
    advance(61).await;
    builder.reply(124, "");
    let (verdict, record) = whole(&hub, &head, ask(2)).await;
    assert!(record.is_none());
    assert_eq!(verdict.names, ["proof.yml"]);
    let said = verdict.failed.unwrap();
    assert!(said.contains("ran out of its 2400 s twice on this commit"), "{said}");
}

#[tokio::test]
async fn whole_restarts_with_the_same_call_and_replays_the_saved_result() {
    let (hub, builder) = batch_hub(false);
    let head = hub.committed().await;
    builder.replies.lock().unwrap().push_back(Reply {
        error: String::new(),
        status: None,
        stdout: vec![],
    });
    let ask = |n| Asking::Round(RunId(9), n);
    tokio::select! {
        _=builder.began.notified()=>{},
        _=whole(&hub,&head,ask(1))=>panic!("command should be running"),
    }
    builder.reply(0, WHOLE);
    let (_, record) = whole(&hub, &head, ask(2)).await;
    assert!(record.is_some());
    assert_eq!(whole(&hub, &head, ask(3)).await.1, record);
    let calls = builder.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].1["call"], calls[1].1["call"]);
}

#[tokio::test]
async fn whole_shares_one_slot_per_destination_and_the_direct_backoff() {
    let machines = machines();
    let label = "ssh/builder";
    let held = machines.whole(label).await;
    let another = machines.whole(label);
    tokio::pin!(another);
    assert!(
        another
            .as_mut()
            .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
            .is_pending()
    );
    let _other = machines.whole("ssh/other").await;
    let (direct, _) = machines.direct(&machine(1), &Stop::never()).await.unwrap().unwrap();
    direct.answered(false);
    assert!(machines.away(label));
    drop(held);
    let _next = another.await;
    advance(61).await;
    assert!(!machines.away(label));
}

#[tokio::test]
async fn whole_without_a_machine_uses_the_full_hosted_check() {
    let (hub, builder) = batch_hub(false);
    hub.host.take(Tuned {
        direct: None,
        ..(*hub.host.tuned()).clone()
    });
    let head = hub.committed().await;
    hosted_proof(&hub, &head);
    let (_, payload) = whole(&hub, &head, hub.round()).await;
    assert!(payload.is_some());
    assert_eq!(hub.dispatched().len(), 1);
    assert!(builder.calls.lock().unwrap().is_empty());
}

fn bad_proof() -> String {
    WHOLE.replace(
        "name=\"proof.yml\"/>",
        "name=\"proof.yml\"><failure>bad proof</failure></testcase>",
    )
}

fn hosted_proof(hub: &Hub, head: &str) {
    hub.github().of_workflow(
        "proof.yml",
        head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", junit_green())),
    );
}

#[tokio::test]
async fn whole_keeps_a_reported_failure_after_ssh_disconnects() {
    let (hub, builder) = batch_hub(false);
    let head = hub.committed().await;
    hosted_proof(&hub, &head);
    builder.reply(255, &bad_proof());
    let (verdict, record) = whole(&hub, &head, hub.round()).await;
    assert!(record.is_none());
    assert!(verdict.failed.unwrap().contains("bad proof"));
    assert!(hub.dispatched().is_empty());
}

#[tokio::test]
async fn whole_replays_the_first_verdict_after_a_machine_change() {
    let (mut hub, builder) = batch_hub(true);
    let head = hub.committed().await;
    builder.reply(1, &bad_proof());
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", junit_green())),
    );
    let ask = |n| Asking::Round(RunId(9), n);
    // Stop after the machine saved its verdict, while the other workflow is still being read.
    let (reading, _release) = hub.github().hold_next_jobs();
    tokio::select! {
        _ = whole(&hub, &head, ask(1)) => panic!("still reading ci.yml"),
        () = async {
            reading.await.unwrap();
            builder.began.notified().await;
            drop(hub.host.config.machines.writer(WORK).await);
        } => {}
    }
    restart(&mut hub);
    hub.host.take(Tuned {
        direct: Some(Direct {
            ssh: "other".into(),
            ..machine(1)
        }),
        ..(*hub.host.tuned()).clone()
    });
    builder.reply(0, WHOLE);
    let (verdict, record) = whole(&hub, &head, ask(2)).await;
    assert!(verdict.failed.unwrap().contains("bad proof"));
    assert!(record.is_none());
    assert_eq!(builder.calls.lock().unwrap().len(), 1);
    assert_eq!(hub.dispatched().len(), 1);
}

#[tokio::test]
async fn whole_skips_promotion_if_main_moves_while_waiting_for_the_slot() {
    let (hub, builder) = batch_hub(false);
    let head = hub.committed().await;
    builder.reply(0, WHOLE);
    let payload = whole(&hub, &head, hub.round()).await.1.unwrap();
    hub.github().branch_at("main", &head);
    let held = hub.host.config.machines.whole("ssh/builder").await;
    let promote = hub.host.promote_batch(WORK, &head, &payload);
    tokio::pin!(promote);
    assert!(
        promote
            .as_mut()
            .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
            .is_pending()
    );
    hub.github()
        .branch_at("main", &commit(&hub.place().dir, "later", "by hand"));
    builder.reply(0, "");
    drop(held);
    promote.await.unwrap();
    assert_eq!(builder.calls.lock().unwrap().len(), 1);
}

/// A hub whose machine runs two of the three full workflows whole.
fn two_workflows() -> (Hub, Arc<Builder>) {
    batch_on(
        Hub::new().with(|config| {
            let full = &mut config.ci.as_mut().unwrap().full;
            full.workflows.push("gate.yml".into());
        }),
        true,
    )
}

/// The workflows asked for, each once, in the order of their names.
fn workflows_asked(hub: &Hub) -> Vec<String> {
    let mut names: Vec<String> = (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { workflow, .. } => Some(workflow),
            _ => None,
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

fn runs_both(hub: &Hub) {
    let mut given = (*hub.host.given()).clone();
    let whole = given.ci.as_mut().unwrap().full.whole.as_mut().unwrap();
    whole.workflows = vec!["gate.yml".into(), "proof.yml".into()];
    hub.host.given.set(given);
}

/// The machine's reply on the workflows `gate.yml` and `proof.yml`, each as what stands in its case.
fn replied(gate: &str, proof: &str, tests: &str) -> String {
    WHOLE.replace(
        "<testcase name=\"proof.yml\"/></testsuite>",
        &format!(
            "<testcase name=\"gate.yml\">{gate}</testcase><testcase name=\"proof.yml\">{proof}</testcase></testsuite>\
             <testsuite name=\"unit\">{tests}</testsuite>"
        ),
    )
}

// One reply holds every workflow's verdict. A failure is a verdict though another workflow has none.
#[tokio::test]
async fn one_reply_judges_each_workflow() {
    let failed = "<failure>bad gate</failure>";
    let unknown = "<skipped message=\"not started\"/>";
    let case = "<testcase name=\"a\"><failure>bad a</failure></testcase>";
    for (gate, proof, tests) in [("", "", ""), (failed, unknown, case)] {
        let (hub, builder) = two_workflows();
        runs_both(&hub);
        let head = hub.committed().await;
        hub.github().of_workflow(
            "ci.yml",
            &head,
            vec![passed("lint"), passed("test")],
            Some(("test-results", junit_green())),
        );
        let red = !gate.is_empty();
        builder.reply(i32::from(red), &replied(gate, proof, tests));
        let (verdict, record) = whole(&hub, &head, hub.round()).await;
        assert_eq!(workflows_asked(&hub), ["ci.yml"]);
        let calls = builder.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1["checks"], serde_json::json!(["gate.yml", "proof.yml"]));
        assert_eq!(record.is_none(), red);
        assert_eq!(verdict.names, if red { vec!["gate.yml", "a"] } else { vec![] });
        if red {
            assert!(verdict.failed.unwrap().contains("bad gate"));
        } else {
            let made: Value = serde_json::from_str(&record.unwrap()).unwrap();
            let text: Value = serde_json::from_str(made["text"].as_str().unwrap()).unwrap();
            let on_machine = (text["runs"].as_array().unwrap().iter()).filter(|run| run["machine"] == "builder");
            assert_eq!(on_machine.count(), 2);
        }
    }
}

// The machine runs none of the hosted workflows for the mender.
#[tokio::test]
async fn a_batch_names_a_failed_hosted_workflow_as_one_no_call_can_run() {
    let (hub, builder) = two_workflows();
    let head = hub.committed().await;
    builder.reply(0, WHOLE);
    for (workflow, job) in [("ci.yml", "lint"), ("gate.yml", "gate")] {
        let failed = vec![check(job, Outcome::Failed("failure".into()))];
        let results = Some(("test-results", junit_green()));
        hub.github().of_workflow(workflow, &head, failed, results);
    }
    let (verdict, _) = whole(&hub, &head, hub.round()).await;
    assert_eq!(
        verdict.names,
        ["ci.yml", "gate.yml"].map(|name| format!("{name}{}", driver::mq::UNRUN))
    );
}

// A failure of one hosted workflow does not call off the others: the mender gets every failure at once.
#[tokio::test]
async fn a_hosted_batch_check_waits_for_every_workflow_and_says_every_failure() {
    let (hub, _) = two_workflows();
    hub.host.take(Tuned {
        direct: None,
        ..(*hub.host.tuned()).clone()
    });
    let head = hub.committed().await;
    for (workflow, job) in [("ci.yml", "lint"), ("gate.yml", "gate"), ("proof.yml", "proof")] {
        let jobs = vec![match workflow {
            "gate.yml" => passed(job),
            _ => check(job, Outcome::Failed("failure".into())),
        }];
        hub.github()
            .of_workflow(workflow, &head, jobs, Some(("test-results", junit_green())));
    }
    let (verdict, record) = whole(&hub, &head, hub.round()).await;
    assert!(record.is_none());
    assert!(cancelled(&hub).is_empty());
    let said = verdict.failed.unwrap();
    for name in ["lint", "proof"] {
        assert!(said.contains(name), "{said}");
    }
    assert_eq!(verdict.names, ["ci.yml", "proof.yml"]);
}

// A batch's agent names whole workflows as it names checks. They and its checks have the whole check's time.
#[tokio::test]
async fn a_batch_names_whole_workflows_beside_its_checks() {
    let (hub, builder) = two_workflows();
    hub.committed().await;
    let request = named(&[], &["lint", "proof.yml"]);
    builder.reply(
        0,
        &WHOLE.replace(
            "<testcase name=\"proof",
            "<testcase name=\"lint\"/><testcase name=\"proof",
        ),
    );
    let said = ask(&hub, &request, hub.call(), Stop::never()).await.unwrap();
    assert!(said.contains("2 of the 2 checks passed"), "{said}");
    {
        let calls = builder.calls.lock().unwrap();
        assert!(calls[0].0.contains("'bin/check' run 2400"));
        assert_eq!(calls[0].1["checks"], serde_json::json!(["lint", "proof.yml"]));
        assert_eq!(calls[0].1["seconds"], 2400);
    }
    // One the machine does not run whole is refused as any check the project does not name.
    let said = ask(&hub, &named(&[], &["gate.yml"]), hub.call(), Stop::never()).await;
    assert!(said.unwrap().contains("not gate.yml"));
    // What only the host runs is asked for apart.
    let mut mixed = request.clone();
    mixed.log.push("lint".into());
    let said = ask(&hub, &mixed, hub.call(), Stop::never()).await.unwrap();
    assert!(said.contains("apart from"), "{said}");
    assert!(hub.dispatched().is_empty());
}

async fn promoted() -> (Hub, Arc<Builder>, String) {
    let (hub, builder) = batch_hub(false);
    let mut given = (*hub.host.given()).clone();
    given.ci.as_mut().unwrap().full.whole.as_mut().unwrap().receive = Some("receive.yml".into());
    hub.host.given.set(given);
    let head = hub.committed().await;
    builder.reply(0, WHOLE);
    let (_, record) = whole(&hub, &head, hub.round()).await;
    run(
        &hub.place().dir,
        &["push", "-q", &hub.github().bare.display().to_string(), "HEAD:main"],
    );
    hub.github().branch_at("main", &head);
    builder.reply(0, "");
    hub.host.promote_batch(WORK, &head, &record.unwrap()).await.unwrap();
    assert_eq!(builder.calls.lock().unwrap().len(), 2);
    assert!(hub.dispatched().is_empty());
    (hub, builder, head)
}

async fn send(hub: &Hub) -> Option<Duration> {
    hub.host.send_latest(&|_, _, why| panic!("{why}")).await.unwrap()
}

fn transfer(hub: &Hub) -> Value {
    serde_json::from_slice(&std::fs::read(hub.host.sends().join("transfer")).unwrap()).unwrap()
}

fn receiver(hub: &Hub, head: &str, step: &str) {
    let mut job = passed("receive");
    job.steps.push(super::super::api::Step {
        name: step.into(),
        outcome: Outcome::Passed,
        took: None,
        reported_time: None,
    });
    hub.github().of_workflow("receive.yml", head, vec![job], None);
}

#[tokio::test]
async fn the_watch_resumes_the_promoted_build_and_finds_the_run_after_a_lost_reply() {
    let (mut hub, builder, head) = promoted().await;
    restart(&mut hub);
    builder.reply(0, "{}");
    builder.reply(1, "");
    assert!(send(&hub).await.is_some());
    assert!(hub.dispatched().is_empty());
    restart(&mut hub);
    builder.reply(0, "{}");
    builder.reply(0, "abc");
    hub.github().runs_go_on();
    assert!(send(&hub).await.is_some());
    assert_eq!(hub.github().build_parts(), vec![b"abc".to_vec()]);
    let Asked::Dispatch {
        workflow,
        branch,
        inputs,
    } = hub.dispatched().remove(0)
    else {
        panic!()
    };
    assert_eq!((workflow.as_str(), branch.as_str()), ("receive.yml", "main"));
    let inputs: BTreeMap<_, _> = inputs.into_iter().collect();
    assert_eq!(inputs["commit"], head);
    assert_eq!(inputs["release"], "21");
    assert_eq!(transfer(&hub)["release"], 21);
    assert!(transfer(&hub)["run"].is_null());
    assert_eq!(
        inputs["call"],
        builder.calls.lock().unwrap()[1].1["call"].as_str().unwrap()
    );
    hub.github().created_at(1000, transfer(&hub)["asked"].as_u64().unwrap());
    hub.github().list_existing_runs_only_by_date();
    assert_eq!(
        inputs["sha256"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    restart(&mut hub);
    assert!(send(&hub).await.is_some());
    assert_eq!(transfer(&hub)["run"], 1000);
    restart(&mut hub);
    hub.github().hide_runs();
    receiver(&hub, &head, "Build kept");
    hub.github().finish_dispatched("receive.yml", &head, "success");
    assert_eq!(send(&hub).await, None);
    assert_eq!(transfer(&hub)["end"], "Kept");
    restart(&mut hub);
    assert_eq!(send(&hub).await, None);
    assert_eq!(hub.dispatched().len(), 1);
}

#[tokio::test]
async fn a_failed_receiver_gets_another_try_only_while_its_commit_heads_main() {
    let (mut hub, builder, _) = promoted().await;
    hub.github().return_dispatch_details();
    for id in [1000, 1001] {
        builder.reply(0, "{}");
        builder.reply(0, "data");
        assert!(send(&hub).await.is_some());
        hub.github().set_run_conclusion(id, "failure");
        restart(&mut hub);
        if id == 1000 {
            assert!(send(&hub).await.is_some());
        }
    }
    hub.github().branch_at("main", &"2".repeat(40));
    assert_eq!(send(&hub).await, None);
    assert!(hub.github().build_parts().is_empty());
    assert_eq!(hub.dispatched().len(), 2);
}

#[tokio::test]
async fn the_builder_gets_the_one_index_it_named_from_the_main_cache_listing() {
    let (hub, builder, head) = promoted().await;
    hub.github().of_workflow(
        "check.yml",
        &head,
        vec![],
        Some(("base", vec![("index".into(), b"contents".to_vec())])),
    );
    hub.github()
        .dispatch("check.yml", "main", &[("commit".into(), head)])
        .await
        .unwrap();
    builder.reply(0, r#"{"run":1000,"artifact":"base"}"#);
    builder.reply(0, "delta");
    assert!(send(&hub).await.is_some());
    let calls = builder.calls.lock().unwrap();
    assert_eq!(calls[2].1["caches"], serde_json::json!(["base"]));
    assert_eq!(calls[3].1["index"], "contents");
    assert_eq!(calls[3].1["artifact"], "base");
    assert_eq!(hub.github().build_parts(), vec![b"delta".to_vec()]);
}

#[tokio::test]
async fn a_refusal_ends_delivery_and_the_run_number_survives_a_stop() {
    let (mut hub, builder, head) = promoted().await;
    hub.github().return_dispatch_details();
    builder.reply(0, "{}");
    builder.reply(0, "data");
    assert!(send(&hub).await.is_some());
    assert_eq!(transfer(&hub)["run"], 1000);
    restart(&mut hub);
    receiver(&hub, &head, "Build refused");
    hub.github().set_run_conclusion(1000, "success");
    assert_eq!(send(&hub).await, None);
    assert_eq!(transfer(&hub)["end"], "Refused");
    restart(&mut hub);
    assert_eq!(send(&hub).await, None);
    assert_eq!(hub.dispatched().len(), 1);
}

#[tokio::test]
async fn infrastructure_failures_stop_at_the_engine_limit_and_report_once() {
    let (mut hub, builder, _) = promoted().await;
    let notes = Lock::new(Vec::new());
    let observe = |work, title, text| {
        let (kept, answer) = tokio::sync::oneshot::channel();
        let mut notes = notes.lock().unwrap();
        notes.push((work, title, text));
        if notes.len() > 1 {
            kept.send(()).unwrap();
        }
        answer
    };
    for n in 1..=decide::run::PASSING {
        restart(&mut hub);
        builder.reply(1, "");
        assert_eq!(
            hub.host.send_latest(&observe).await.unwrap(),
            Some(Duration::from_millis(decide::run::wait(n)))
        );
    }
    builder.reply(1, "");
    assert!(hub.host.send_latest(&observe).await.is_err());
    assert!(transfer(&hub)["end"].is_null());
    for _ in 0..2 {
        restart(&mut hub);
        assert_eq!(hub.host.send_latest(&observe).await.unwrap(), None);
    }
    let notes = notes.lock().unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0], notes[1]);
    assert_eq!(notes[0].0, WORK);
    assert_eq!(transfer(&hub)["end"]["Unresolved"], notes[0].2);
    assert!(hub.dispatched().is_empty());
}
