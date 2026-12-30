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

    fn command<'a>(&'a self, host: &'a str, command: &'a str, input: &'a [u8], _: Duration) -> Pending<'a, Reply> {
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
            reply
        })
    }
}

fn machine(slots: usize) -> Direct {
    Direct {
        ssh: "builder".into(),
        slots,
        reach_slots: 2,
    }
}

fn enabled(mut hub: Hub) -> (Hub, Arc<Builder>) {
    let builder = Arc::new(Builder::default());
    let host = Arc::get_mut(&mut hub.host).unwrap();
    let mut given = (*host.given()).clone();
    given.ci.as_mut().unwrap().fast.direct = Some("bin/check".into());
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

async fn ask(hub: &Hub, named: &Named, call: Asking, mut stop: Stop) -> Option<String> {
    hub.host
        .run_tests(&branch(&hub.place()), named, call, &Mutex::new(()), &mut stop)
        .await
        .unwrap()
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
    for has_command in [true, false] {
        let mut given = (*hub.host.given()).clone();
        given.ci.as_mut().unwrap().fast.direct = has_command.then(|| "check".into());
        hub.host.given.set(given);
        hub.host.take(Tuned {
            direct: (!has_command).then(|| machine(1)),
            ..(*hub.host.tuned()).clone()
        });
        let said = hub
            .named_check(&named(&["tools::tests::a"], &[]))
            .await
            .unwrap()
            .unwrap();
        assert!(said.contains("The fast workflow ran"), "{said}");
    }
    assert_eq!(hub.dispatched().len(), 2);
    assert!(builder.pushes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_request_the_command_hands_over_goes_hosted_and_the_machine_stays_in_use() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    let ask = || async { hub.named_check(&named(&["a"], &[])).await.unwrap().unwrap() };
    let history = &hub.host.config.machines.history;
    history.configure(&["builder".to_string()].into());
    let (_, mut events) = history.subscribe().unwrap();
    builder.reply(75, GREEN);
    let said = ask().await;
    let Some(service::machine::Update::Answer { check, .. }) = events.try_recv().unwrap() else {
        panic!()
    };
    assert!(check.hosted);
    assert_eq!(check.kind, "fast");
    assert!(
        said.contains("The fast workflow ran") && !said.contains("could not be reached"),
        "{said}"
    );
    builder.reply(0, GREEN);
    assert!(!ask().await.contains("The fast workflow ran"));
    assert_eq!(builder.pushes.lock().unwrap().len(), 2);
    assert_eq!(hub.dispatched().len(), 1);
}

async fn advance(seconds: u64) {
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(seconds)).await;
    tokio::time::resume();
}

#[tokio::test]
async fn a_lost_connection_goes_hosted_once_per_call_and_is_said_once_until_recovery() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    let ask = || async { hub.named_check(&named(&["a"], &[])).await.unwrap().unwrap() };
    builder.unavailable.store(true, Ordering::Relaxed);
    let first = ask().await;
    assert_eq!(first.matches("could not be reached").count(), 1);
    assert!(first.contains("The fast workflow ran"));
    builder.unavailable.store(false, Ordering::Relaxed);
    advance(55).await;
    assert!(!ask().await.contains("could not be reached"));
    assert_eq!(builder.pushes.lock().unwrap().len(), 1);
    advance(5).await;
    builder.reply(255, "<testsuite");
    let broken = ask().await;
    assert!(broken.contains("The fast workflow ran") && !broken.contains("could not be reached"));
    advance(60).await;
    builder.reply(0, GREEN);
    assert!(ask().await.contains("a: passed"));
    builder.reply(1, "bad");
    assert!(ask().await.contains("direct command failed"));
    builder.reply(124, "");
    assert!(ask().await.contains("time limit"));
    builder.reply(255, GREEN);
    let call = hub.call();
    let (stop, mut heard) = hosted(call, &[]);
    let said = self::ask(&hub, &named(&["a"], &[]), call, stop).await.unwrap();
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
    builder.reply(255, "");
    assert!(ask().await.contains("could not be reached"));
    assert_eq!(hub.dispatched().len(), 4);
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
    assert!(machines.reach(&dest).is_none(), "waiting direct checks come first");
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
    machines.history.configure(&["builder".to_string()].into());
    let (_, mut history) = machines.history.subscribe().unwrap();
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
    let Some(service::machine::Update::Answer { check, .. }) = history.try_recv().unwrap() else {
        panic!()
    };
    assert_eq!(check.asked, this.created);
    assert_eq!(check.waited, this.queued);
    assert_eq!(Some(check.ran), this.ran);
    assert!(!check.hosted);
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
if sys.argv[1] == "reach":
    sys.exit(75)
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
    let output = crate::process::output_open(command("remove", bound), line.as_bytes(), bound)
        .await
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "a program exiting 255 cannot mean a lost connection"
    );
    assert_eq!(std::fs::read_to_string(counter).unwrap(), "11");
    let handed = crate::process::output_open(command("reach", bound), line.as_bytes(), bound)
        .await
        .unwrap();
    assert_eq!(handed.status.code(), Some(75));
}

#[tokio::test(start_paused = true)]
async fn a_late_answer_from_another_slot_cannot_end_the_minute_early() {
    let machines = machines();
    let (dest, stop) = (machine(2), Stop::never());
    let take = || machines.direct(&dest, &stop);
    let (first, _) = take().await.unwrap().unwrap();
    let (second, _) = take().await.unwrap().unwrap();
    assert!(first.answered(false));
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
    let mut next = std::pin::pin!(hub.host.direct(
        (Some(&dest), &given.ci.as_ref().unwrap().fast),
        Some("fast.yml"),
        request,
        &names,
        &stop,
        |lines| lines.join("\n\n")
    ));
    assert!(next.as_mut().now_or_never().is_none());
    assert_eq!(machines.placed("ssh/builder"), 1);
    let _other = machines.writer(WorkNumber(2)).await;
    assert!(machines.direct(&dest, &stop).now_or_never().unwrap().unwrap().is_some());
}

#[tokio::test]
async fn restart_after_fallback_reads_the_existing_workflow_without_another_push_to_the_builder() {
    let (mut hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    builder.unavailable.store(true, Ordering::Relaxed);
    let call = hub.call();
    let names = named(&["tools::tests::a"], &[]);
    hub.github().runs_go_on();
    super::again::cut_off(&hub, ask(&hub, &names, call, Stop::never())).await;
    restart(&mut hub);
    hub.github().finish_runs();
    builder.unavailable.store(false, Ordering::Relaxed);
    let mut given = (*hub.host.given()).clone();
    given.ci.as_mut().unwrap().fast.workflow = "renamed.yml".into();
    hub.host.given.set(given);
    let again = ask(&hub, &names, call, Stop::never()).await.unwrap();
    assert!(again.contains("The fast workflow ran"), "{again}");
    assert_eq!(hub.dispatched().len(), 1);
    assert_eq!(builder.pushes.lock().unwrap().len(), 1);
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
    hub.named_check(&named(&["a"], &[])).await.unwrap();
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
        hub.named_check(&named(&["a"], &[])).await.unwrap();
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
            let call = hub.call();
            let (stop, mut heard) = hosted(call, &[]);
            let said = ask(&hub, &named(&["a"], &[]), call, stop).await.unwrap();
            assert!(said.contains(key) && !said.contains("a: passed"), "{said}");
            let readings = ends::timed(&mut heard);
            assert_eq!(readings[0].jobs[0].passed, Some(false));
            assert!(readings[0].tests.is_empty());
        }
    }
    assert!(hub.dispatched().is_empty());
}

#[tokio::test]
async fn a_missing_hosted_runner_leaves_the_call_free_to_retry_direct() {
    let (hub, builder) = enabled(Hub::new().with(|config| {
        config.ci.as_mut().unwrap().fast.runners = vec!["absent".into()];
    }));
    hub.committed().await;
    let call = hub.call();
    let request = named(&["a"], &[]);
    builder.unavailable.store(true, Ordering::Relaxed);
    for _ in 0..2 {
        let failed = hub
            .host
            .run_tests(
                &branch(&hub.place()),
                &request,
                call,
                &Mutex::new(()),
                &mut Stop::never(),
            )
            .await
            .unwrap_err();
        assert_eq!(failed.hindrance.unwrap().obstacle, decide::Obstacle::NoRunner);
        assert!(!failed.why.contains("goes to the hosted workflow"));
    }
    advance(60).await;
    builder.unavailable.store(false, Ordering::Relaxed);
    builder.reply(0, GREEN);
    let said = ask(&hub, &request, call, Stop::never()).await.unwrap();
    assert!(said.contains("a: passed"), "{said}");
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
    let branch = branch(&place);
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

#[tokio::test]
async fn a_work_that_only_saw_the_cooldown_leaves_no_record() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    let (slot, _) = hub
        .host
        .config
        .machines
        .direct(&machine(1), &Stop::never())
        .await
        .unwrap()
        .unwrap();
    slot.answered(false);
    drop(slot);
    let call = hub.call();
    let said = ask(&hub, &named(&["tools::tests::a"], &[]), call, Stop::never())
        .await
        .unwrap();
    assert!(said.contains("The fast workflow ran"), "{said}");
    assert!(hub.host.earlier_direct(WORK, call).unwrap().is_some());
    hub.host.remove_direct(WORK).await.unwrap();
    assert!(hub.host.earlier_direct(WORK, call).unwrap().is_none());
    assert!(!hub.host.config.direct_dir.join(WORK.0.to_string()).exists());
    assert!(builder.pushes.lock().unwrap().is_empty() && builder.calls.lock().unwrap().is_empty());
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
        hub.named_check(&named(&["a"], &[])).await.unwrap();
        let input = builder.calls.lock().unwrap().last().unwrap().1.clone();
        let received = numbered(dir.path(), &input).await;
        assert_eq!(received["attempt"], expected);
        assert_eq!(received["call"], input["call"]);
        std::fs::remove_file(&path).unwrap();
        restart(&mut hub);
    }
}

async fn reach(hub: &Hub, head: &str, asking: Asking, stop: Stop) -> Verdict {
    try_reach(hub, head, asking, stop).await.unwrap()
}

async fn try_reach(hub: &Hub, head: &str, asking: Asking, stop: Stop) -> Result<Verdict, Failed> {
    let mut fast = hub.host.given().ci.as_ref().unwrap().fast.clone();
    fast.reach = Some(flow::agents::Reach {
        checks: vec!["everything".into()],
        too_long: "30m".into(),
    });
    hub.host
        .reach(&branch(&hub.place()), head, &fast, asking, &stop)
        .await
        .map(Option::unwrap)
}

#[tokio::test]
async fn reach_checks_the_work_with_its_own_limit_and_keeps_the_whole_failure() {
    let (mut hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    builder.reply(0, GREEN);
    assert!(reach(&hub, &head, hub.round(), Stop::never()).await.failed.is_none());
    let (command, input) = builder.calls.lock().unwrap()[0].clone();
    assert!(command.ends_with(" reach 1800"), "{command}");
    assert_eq!(input["seconds"], 1800);
    assert_eq!(input["commit"], head);
    assert_eq!(input["checks"], serde_json::json!([]));
    let asking = hub.round();
    let (stop, mut heard) = hosted(hub.call(), &[]);
    builder.reply(1, &GREEN.replace(r#"<testcase name="a" time="0.25"/>"#, r#"<testcase name="a"><failure>first error</failure></testcase><testcase name="b"><failure>second error</failure></testcase>"#));
    let failed = reach(&hub, &head, asking, stop).await.failed.unwrap();
    assert!(
        failed.contains("first error") && failed.contains("second error"),
        "{failed}"
    );
    let reading = ends::timed(&mut heard).pop().unwrap();
    assert_eq!(reading.jobs[0].name, "reach");
    let mut kept = work::Work::default();
    kept.timed.push(work::Timed {
        at: decide::Seq(1),
        reading,
    });
    restart(&mut hub);
    let Asking::Round(run, _) = asking else { unreachable!() };
    let again = Asking::Round(run, 2);
    let stop = Stop::never().reach(again, Arc::new(kept));
    assert_eq!(reach(&hub, &head, again, stop).await.failed.unwrap(), failed);
    assert_eq!(builder.calls.lock().unwrap().len(), 2);
    assert!(hub.dispatched().is_empty());
}

#[tokio::test]
async fn reach_goes_hosted_at_once_when_both_places_are_taken() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    let machines = &hub.host.config.machines;
    let _one = machines.reach(&machine(1)).unwrap();
    let _two = machines.reach(&machine(1)).unwrap();
    let _direct = machines.direct(&machine(1), &Stop::never()).await.unwrap().unwrap();
    hub.github()
        .fast(&head, vec![passed("everything")], Some(("test-results", junit_green())));
    let verdict = reach(&hub, &head, hub.round(), Stop::never()).await;
    assert!(verdict.failed.is_none(), "{:?}", verdict.failed);
    assert_eq!(values_named(&hub, "fast.yml", "checks"), [vec![r#"["everything"]"#]]);
    assert!(builder.pushes.lock().unwrap().is_empty());
    hub.host.remove_direct(WORK).await.unwrap();
    assert!(!hub.host.config.direct_dir.join(WORK.0.to_string()).exists());
}

#[tokio::test]
async fn reach_follows_the_hosted_run_after_a_restart_even_when_the_machine_is_back() {
    let (mut hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &head,
        vec![
            (vec![passed("other")], Some(("test-results", junit_green()))),
            (vec![passed("everything")], Some(("test-results", junit_green()))),
        ],
    );
    builder.unavailable.store(true, Ordering::Relaxed);
    let asking = hub.round();
    hub.github().runs_go_on();
    super::again::cut_off(&hub, reach(&hub, &head, asking, Stop::never())).await;
    restart(&mut hub);
    hub.github().finish_runs();
    builder.unavailable.store(false, Ordering::Relaxed);
    let Asking::Round(run, _) = asking else { unreachable!() };
    // The first hosted run omitted the job. Restart again during the hosted retry.
    super::again::cut_off(&hub, reach(&hub, &head, Asking::Round(run, 2), Stop::never())).await;
    restart(&mut hub);
    hub.github().finish_runs();
    let again = reach(&hub, &head, Asking::Round(run, 3), Stop::never()).await;
    assert!(again.failed.is_none());
    assert_eq!(hub.dispatched().len(), 2);
    assert_eq!(builder.pushes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_reach_interrupted_on_the_machine_uses_the_same_call_on_restart() {
    let (mut hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    let asking = hub.round();
    builder.replies.lock().unwrap().push_back(Reply {
        status: None,
        stdout: vec![],
    });
    tokio::select! {
        _ = reach(&hub, &head, asking, Stop::never()) => panic!("the builder is still running"),
        () = builder.began.notified() => {}
    }
    restart(&mut hub);
    builder.reply(124, GREEN);
    hub.github().fast(&head, vec![passed("everything")], None);
    let Asking::Round(run, _) = asking else { unreachable!() };
    let stopped = try_reach(&hub, &head, Asking::Round(run, 2), Stop::never()).await;
    assert!(stopped.unwrap().failed.is_none());
    let calls = builder.calls.lock().unwrap();
    assert_eq!(calls[0], calls[1]);
    assert_eq!(hub.dispatched().len(), 1);
}

#[tokio::test]
async fn a_hosted_job_timeout_retries_reach_on_the_same_head() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    builder.unavailable.store(true, Ordering::Relaxed);
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &head,
        vec![
            (vec![check("everything", Outcome::Failed("timed_out".into()))], None),
            (vec![passed("everything")], None),
        ],
    );
    let verdict = reach(&hub, &head, hub.round(), Stop::never()).await;
    assert!(verdict.failed.is_none(), "{verdict:?}");
    assert_eq!(hub.dispatched().len(), 2);
}

#[tokio::test]
async fn owner_resume_after_two_unknown_verdicts_gets_a_fresh_hosted_run_once() {
    let (mut hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    builder.reply(124, GREEN);
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &head,
        vec![(vec![passed("other")], None), (vec![passed("everything")], None)],
    );
    let asking = hub.round();
    let Asking::Round(run, _) = asking else { unreachable!() };
    let (stop, mut heard) = hosted(hub.call(), &[]);
    let fault = try_reach(&hub, &head, asking, stop).await.unwrap_err();
    let mut kept = work::Work::default();
    for reading in ends::timed(&mut heard) {
        kept.timed.push(work::Timed {
            at: kept.tick(),
            reading,
        });
    }
    kept.records.push_returned(decide::Returned {
        at: kept.tick(),
        run,
        ended: decide::Ending::Failed,
        calls_line: None,
        failed: Some(decide::FailedAs {
            failure: fault.kind.unwrap(),
            obstacle: None,
            stopped_after_ms: None,
        }),
    });
    for paused in [true, false] {
        kept.records.push_pauses(decide::Pause {
            at: kept.tick(),
            paused,
            by: decide::Pauser::Engine,
            why: paused.then(|| fault.why.clone()),
            batch: None,
            waits_for: vec![],
            waits_on_owner: false,
        });
    }
    let kept = Arc::new(kept);
    let again = Asking::Round(run, 2);
    for _ in 0..2 {
        let stop = Stop::never().reach(again, kept.clone());
        assert!(reach(&hub, &head, again, stop).await.failed.is_none());
        restart(&mut hub);
    }
    assert_eq!(builder.calls.lock().unwrap().len(), 1);
    assert_eq!(hub.dispatched().len(), 2);
}

#[tokio::test]
async fn reach_holds_only_after_two_unknown_verdicts_and_keeps_both_reasons() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("other")], Some(("test-results", junit_green())));
    for (code, xml, why) in [(1, "broken", "not XML"), (255, GREEN, "exit status is unknown")] {
        builder.reply(code, xml);
        let (stop, mut heard) = hosted(hub.call(), &[]);
        let asking = hub.round();
        let fault = try_reach(&hub, &head, asking, stop).await.unwrap_err();
        assert_eq!(fault.kind, Some(decide::run::Failure::Other));
        assert!(
            fault.why.contains(why) && fault.why.contains("No verdict for everything"),
            "{fault:?}"
        );
        let reading = ends::timed(&mut heard)
            .into_iter()
            .find(|r| r.workflow.is_empty())
            .unwrap();
        assert_eq!(reading.jobs[0].passed, None);
        let mut kept = work::Work::default();
        kept.timed.push(work::Timed {
            at: decide::Seq(1),
            reading,
        });
        let stop = Stop::never().reach(asking, Arc::new(kept));
        assert_eq!(try_reach(&hub, &head, asking, stop).await.unwrap_err(), fault);
    }
    assert_eq!(hub.dispatched().len(), 2);
    assert_eq!(builder.calls.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn reach_cannot_pass_a_check_that_never_started() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    builder.reply(
        0,
        &GREEN.replace("unit", "checks").replace(
            "time=\"0.25\"/>",
            r#"><skipped message="not run: the fast check's time was used up"/></testcase>"#,
        ),
    );
    let (stop, mut heard) = hosted(hub.call(), &[]);
    hub.github().fast(
        &head,
        vec![check("everything", Outcome::Failed("failure".into()))],
        Some(("test-results", junit_green())),
    );
    let failed = reach(&hub, &head, hub.round(), stop).await.failed.unwrap();
    assert!(failed.contains("everything"), "{failed}");
    assert_eq!(hub.dispatched().len(), 1);
    assert_eq!(ends::timed(&mut heard)[0].jobs[0].passed, None);
}

#[tokio::test]
async fn reach_can_retry_on_the_builder_after_a_full_machine_and_no_runner() {
    let (hub, builder) = enabled(Hub::new().with(|config| {
        config.ci.as_mut().unwrap().fast.runners = vec!["absent".into()];
    }));
    let head = hub.committed().await;
    let asking = hub.round();
    let machines = &hub.host.config.machines;
    let first = machines.reach(&machine(1)).unwrap();
    let _second = machines.reach(&machine(1)).unwrap();
    let held = try_reach(&hub, &head, asking, Stop::never()).await.unwrap_err();
    assert_eq!(held.hindrance.unwrap().obstacle, decide::Obstacle::NoRunner);
    assert!(hub.host.earlier_direct(WORK, asking).unwrap().is_none());
    drop(first);
    builder.reply(0, GREEN);
    assert!(reach(&hub, &head, asking, Stop::never()).await.failed.is_none());
    assert!(hub.dispatched().is_empty());
}

#[tokio::test]
async fn reach_does_not_repeat_an_accepted_dispatch_that_is_not_listed_on_restart() {
    unlisted_on_restart(false).await;
}

#[tokio::test]
async fn an_old_cancellation_does_not_send_reach_back_to_the_builder_during_a_replacement() {
    unlisted_on_restart(true).await;
}

async fn unlisted_on_restart(replacing: bool) {
    let (mut hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    hub.github().fast(&head, vec![passed("everything")], None);
    builder.unavailable.store(true, Ordering::Relaxed);
    hub.github().runs_go_on();
    let asking = hub.round();
    let Asking::Round(run, _) = asking else { unreachable!() };
    if replacing {
        super::again::cut_off(&hub, reach(&hub, &head, asking, Stop::never())).await;
        hub.github().cancel_runs();
    }
    hub.github().hide_later_runs();
    let expected = hub.dispatched().len() + 1;
    let mut kept = work::Work::default();
    {
        let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
        let stop = Stop::never()
            .hosting(service::RoundReply::new(WORK, run, to).hosting())
            .reach(asking, Arc::new(kept.clone()));
        let first = try_reach(&hub, &head, asking, stop);
        tokio::pin!(first);
        loop {
            tokio::select! {
                _ = &mut first => panic!("the run is still going"),
                _ = super::again::asked_for(&hub, expected) => break,
                Some(message) = events.recv() => {
                    if let service::Message::HappenedAndKept { event: engine::Event::CheckCi {run, round, operation}, kept: reply, .. } = message {
                        // Stop after GitHub accepts the dispatch, before any receipt reaches the store.
                        if matches!(operation, work::CheckCiOperation::DispatchReceipt { .. }) {
                            break;
                        }
                        let at = kept.tick();
                        kept.keep_check_ci(work::CheckCi {at, run, round, operation});
                        reply.send(true).unwrap();
                    }
                }
            }
        }
    }
    restart(&mut hub);
    hub.github().finish_runs();
    builder.unavailable.store(false, Ordering::Relaxed);
    builder.reply(0, GREEN);
    let again = Asking::Round(run, 2);
    let stop = Stop::never().reach(again, Arc::new(kept));
    let checking = try_reach(&hub, &head, again, stop);
    let before = hub.github().looked().len();
    let reveal = async {
        until("a look for the dispatch after restart", || {
            hub.github().looked().len() > before
        })
        .await;
        hub.github().lists_runs();
    };
    let (answer, ()) = tokio::join!(checking, reveal);
    assert_eq!(hub.dispatched().len(), expected);
    assert!(builder.calls.lock().unwrap().is_empty());
    assert!(answer.unwrap().failed.is_none());
}

#[tokio::test]
async fn a_cancelled_fallback_can_retry_direct_while_the_runner_is_offline() {
    let (hub, builder) = enabled(super::queued::on_14900k(Hub::new()));
    hub.committed().await;
    hub.github().queue_runs();
    builder.unavailable.store(true, Ordering::Relaxed);
    let call = hub.call();
    let request = named(&["a"], &[]);
    let place = hub.place();
    let branch = branch(&place);
    let repository = Mutex::new(());
    let mut stop = Stop::never();
    let first = hub.host.run_tests(&branch, &request, call, &repository, &mut stop);
    let (held, ()) = tokio::join!(first, stopped_once_asked(&hub, 1));
    tokio::time::resume();
    assert_eq!(
        held.unwrap_err().hindrance.unwrap().obstacle,
        decide::Obstacle::NoRunner
    );
    assert_eq!(cancelled(&hub), [1000]);
    assert!(hub.host.earlier_direct(WORK, call).unwrap().unwrap().hosted.is_some());

    advance(60).await;
    builder.unavailable.store(false, Ordering::Relaxed);
    builder.reply(0, GREEN);
    let said = ask(&hub, &request, call, Stop::never()).await.unwrap();
    assert!(said.contains("a: passed"), "{said}");
    assert!(hub.host.earlier_direct(WORK, call).unwrap().unwrap().hosted.is_none());
    assert_eq!(hub.dispatched().len(), 1);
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
async fn whole_goes_hosted_when_away_or_without_a_verdict() {
    for away in [true, false] {
        let (hub, builder) = batch_hub(true);
        let head = hub.committed().await;
        builder.unavailable.store(away, Ordering::Relaxed);
        if !away {
            builder.reply(0, GREEN);
        }
        for workflow in ["ci.yml", "proof.yml"] {
            hub.github().of_workflow(
                workflow,
                &head,
                vec![passed("lint"), passed("test")],
                Some(("test-results", junit_green())),
            );
        }
        let (_, saved) = whole(&hub, &head, hub.round()).await;
        let saved = saved.unwrap();
        hub.host.publish_batch(&head, &saved).await.unwrap();
        let made = hub.github().check_runs_made();
        let text: Value = serde_json::from_str(&made[0].1.text).unwrap();
        assert_eq!(text["version"], 1);
        assert_eq!(text["runs"].as_array().unwrap().len(), 2);
        assert_eq!(hub.dispatched().len(), 2);
        hub.host.promote_batch(WORK, &head, &saved).await.unwrap();
        assert_eq!(builder.calls.lock().unwrap().len(), usize::from(!away));
    }
}

#[tokio::test]
async fn whole_restarts_with_the_same_call_and_replays_the_saved_result() {
    let (hub, builder) = batch_hub(false);
    let head = hub.committed().await;
    builder.replies.lock().unwrap().push_back(Reply {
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
    let _first = machines.reach(&machine(1)).unwrap();
    let _second = machines.reach(&machine(1)).unwrap();
    assert!(machines.reach(&machine(1)).is_none());
    let (direct, _) = machines.direct(&machine(1), &Stop::never()).await.unwrap().unwrap();
    assert!(direct.answered(false));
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
    let ask = hub.round();
    let (_, payload) = whole(&hub, &head, ask).await;
    assert!(payload.is_some());
    hub.host.take(Tuned {
        direct: Some(machine(1)),
        ..(*hub.host.tuned()).clone()
    });
    assert_eq!(whole(&hub, &head, ask).await.1, payload);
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
    for direct in [
        None,
        Some(Direct {
            ssh: "other".into(),
            ..machine(1)
        }),
    ] {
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
            direct,
            ..(*hub.host.tuned()).clone()
        });
        hosted_proof(&hub, &head);
        builder.reply(0, WHOLE);
        let (verdict, record) = whole(&hub, &head, ask(2)).await;
        assert!(verdict.failed.unwrap().contains("bad proof"));
        assert!(record.is_none());
        assert_eq!(builder.calls.lock().unwrap().len(), 1);
        assert_eq!(hub.dispatched().len(), 1);
    }
}

#[tokio::test]
async fn whole_can_return_to_the_machine_after_confirmed_cancellation() {
    let (hub, builder) = batch_on(super::queued::on_14900k(Hub::new()), false);
    let head = hub.committed().await;
    hub.github().queue_runs();
    builder.unavailable.store(true, Ordering::Relaxed);
    let ask = |n| Asking::Round(RunId(9), n);
    let (held, ()) = tokio::join!(try_whole(&hub, &head, ask(1)), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    assert_eq!(
        held.err().unwrap().hindrance.unwrap().obstacle,
        decide::Obstacle::NoRunner
    );
    assert_eq!(cancelled(&hub), [1000]);
    assert_eq!(builder.pushes.lock().unwrap().len(), 1);
    advance(61).await;
    builder.unavailable.store(false, Ordering::Relaxed);
    builder.reply(0, WHOLE);
    assert!(whole(&hub, &head, ask(2)).await.1.is_some());
    assert_eq!(hub.dispatched().len(), 1);
    assert_eq!(builder.calls.lock().unwrap().len(), 1);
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
