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
            assert_eq!(host, "builder");
            assert!(input.ends_with(b"\n"));
            self.calls
                .lock()
                .unwrap()
                .push((command.into(), serde_json::from_slice(input).unwrap()));
            let reply = self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("only direct requests reach ssh");
            self.began.notify_one();
            if reply.status.is_none() {
                return std::future::pending().await;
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

const GREEN: &str = r#"<testsuite name="unit"><testcase name="a" time="0.25"/></testsuite>"#;

#[tokio::test]
async fn direct_pushes_once_keeps_names_out_of_the_shell_and_reads_the_fast_result() {
    let (hub, builder) = enabled(Hub::new());
    let head = hub.committed().await;
    let base = hub.main_on_github();
    let xml = r#"<testsuites><properties><property name="wf.deferred" value="7"/></properties>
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
    assert!(ask().await.contains("a: passed"));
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
    hub.config_mut().machines = machines();
    builder.reply(0, GREEN);
    assert!(
        ask(&hub, &request, call, Stop::never())
            .await
            .unwrap()
            .contains("a: passed")
    );
    builder.reply(0, "");
    hub.host.end(&branch(&hub.place()), Ended::NoPull).await.unwrap();
    let pushes = builder.pushes.lock().unwrap();
    assert_eq!(pushes.len(), 2);
    assert_eq!(pushes[0], pushes[1]);
    let calls = builder.calls.lock().unwrap();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0], calls[1]);
    assert!(calls[2].0.contains("'bin/check' remove"));
    assert_eq!(calls[2].1["work"], 1);
    assert!(hub.dispatched().is_empty());
}

// Hold the slot until the caller queues. Advance the clock only while all it can do is wait.
#[tokio::test]
async fn a_direct_wait_and_run_have_separate_times_in_the_fast_reading() {
    let (hub, builder) = enabled(Hub::new());
    hub.committed().await;
    builder.reply(0, GREEN);
    let machines = &hub.host.config.machines;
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
    let line = "{\"repository\":\".\",\"work\":1}\n";
    let mut channel = crate::process::Dialogue::begin(command("run", bound), bound).unwrap();
    channel.say(line).await.unwrap();
    let ids = channel.hear().await.unwrap();
    let (status, errors) = channel.end().await.unwrap();
    assert_eq!(status.code(), Some(124), "{ids} {errors}");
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
    let call = hub.call();
    for (xml, passed) in [
        (r#"<testsuite name="checks"><testcase name="lint"/></testsuite>"#, true),
        ("<testsuites/>", false),
    ] {
        builder.reply(0, xml);
        let (stop, mut heard) = hosted(call, &[]);
        let said = ask(&hub, &request, call, stop).await.unwrap();
        assert_eq!(said.contains("1 of the 1 checks passed"), passed, "{said}");
        assert_eq!(ends::timed(&mut heard)[0].jobs[0].passed, Some(passed));
    }
    assert!(hub.dispatched().is_empty());
}
