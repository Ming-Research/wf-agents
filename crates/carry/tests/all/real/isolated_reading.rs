//! The isolated reading trial through the carriers, against a program that prints what Claude Code's command line 2.1.334
//! printed in a recorded run of it (https://github.com/Ming-Research/wf-agents/actions/runs/51052677554). For each
//! message of its input it prints its start report, a status, the message back, the model call, the return and its tool
//! result, and the result. The start report comes with every message, not once a process. Given a stand-in's address,
//! it is the engine's rehearsal of the fork (`rehearsed.sh`).

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use store::WorkNumber;
use work::fork_tree::{End, Reason};

use crate::real::{Fake, On, PROJECT, Real, beside, git_in};

const ONLY_RETURN: &str = r#"["StructuredOutput"]"#;
const OPENED: &str = r#"{"outcome":{}}"#;
const READS: &str = r#"{"tools":{"read":[{"path":"design/decisions/a.md"}]}}"#;
const ANSWERS: &str = r#"{"outcome":{"dealt_with":[],"outputs":{"plan":"I read the original."}}}"#;

/// The program's script: it returns each of `returns` in turn, reporting `later_tools` from the second message on, and
/// prints `pieces` lines of a partial message in one write after the first message's model call.
fn script(later_tools: &str, returns: &[&str], pieces: usize) -> String {
    let piece = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":""}},"parent_tool_use_id":null}"#;
    let pieces = format!("{piece}\n").repeat(pieces);
    let mut script = String::from(
        r#"#!/bin/sh
set -eu
if [ -n "${ANTHROPIC_BASE_URL:-}" ]; then
    exec sh "${0%/*}/rehearsed.sh" faithful 2.1.334
fi
turn() {
    IFS= read -r frame
    printf '{"type":"system","subtype":"init","claude_code_version":"2.1.334","mcp_servers":[],"tools":%s}\n' "$1"
    printf '%s\n' '{"type":"system","subtype":"status","status":"requesting"}'
    printf '%s\n' "$frame"
    printf '%s\n' '{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100}}},"parent_tool_use_id":null}'
    pieces
    pieces() { :; }
    printf '{"type":"assistant","parent_tool_use_id":null,"message":{"role":"assistant","content":[{"type":"tool_use","name":"StructuredOutput","id":"toolu_1","input":%s}]}}\n' "$2"
    printf '%s\n' '{"type":"user","parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"Structured output provided successfully"}]}}'
    printf '{"type":"result","subtype":"success","is_error":false,"model_usage_since_last_result":{"model":{"costUSD":0.1}},"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100,"output_tokens":2},"structured_output":%s}\n' "$2"
}
"#,
    );
    script.push_str(&format!("pieces() {{\ncat <<'PIECES'\n{pieces}PIECES\n}}\n"));
    for (n, value) in returns.iter().enumerate() {
        let tools = if n == 0 { ONLY_RETURN } else { later_tools };
        script.push_str(&format!("turn '{tools}' '{value}'\n"));
    }
    script
}

/// Gives every kept stream under the directory one message with an ID, which the fake's rounds do not print.
fn name_the_messages(dir: &Path) {
    for entry in std::fs::read_dir(dir).expect("the directory is read") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            name_the_messages(&path);
        } else if path.to_string_lossy().ends_with(".stream.jsonl") {
            std::fs::write(&path, r#"{"type":"assistant","uuid":"old-message"}"#).expect("the stream is written");
        }
    }
}

/// A plan's round of the trial flow with a design file committed, and the trial of it as the carriers are asked it.
/// The loop is given too, which keeps the directories the trial reads.
async fn prepared() -> (Real, service::Carriers, service::Fork) {
    let mut real = Real::open(On::Trial, Fake::default(), None, "true");
    let work: WorkNumber = real.add().await;
    real.let_on(work);
    real.until(|real| real.finished(work).iter().any(|cell| cell == "plan"))
        .await;
    let run = real.run_of(work, "plan");
    std::fs::create_dir_all(real.repo.join("design/decisions")).expect("the design directory");
    std::fs::write(real.repo.join("design/decisions/a.md"), "The original line.\n").expect("the file is written");
    git_in(&real.repo, &["add", "design/decisions/a.md"]);
    git_in(&real.repo, &["commit", "-q", "-m", "The original design"]);
    let version = format!(
        "{} {}",
        git_in(&real.repo, &["rev-parse", "HEAD"]).trim(),
        git_in(&real.repo, &["rev-parse", "HEAD:design"]).trim()
    );
    name_the_messages(&real.data);
    record_the_session(&real);
    let ran = (real.work(work).ran.iter())
        .rfind(|ran| ran.run == run)
        .expect("the round ran")
        .clone();
    let carriers = carry::carriers_keeping(
        real.settings.clone(),
        real.programs.clone(),
        &real.data,
        beside(),
        std::slice::from_ref(&real.flow),
        real.tokens.clone(),
    )
    .expect("the carriers are made");
    let mut fork = service::fork_of(
        real.service.driver(),
        (work, run, Some(1)),
        ("What did you read?".to_string(), "plan".to_string()),
        (
            service::ForkTeller::to_none(work, real.service.driver().fork_prices(work, run, 1)),
            tokio::sync::watch::channel(false).1,
        ),
    )
    .expect("the work")
    .expect("the fork request");
    fork.tree_trial = Some(service::ForkTreeTrial {
        caller: work,
        call: decide::HaltId(1),
        project: PROJECT.to_string(),
        tries: vec![driver::history::ForkTry {
            ran,
            tree: Some(version.into()),
        }],
        entry_directories: vec!["decisions/".into()],
        previous: None,
    });
    (real, carriers, fork)
}

/// The session file of the round, which the fake keeps none of: the round's words and the message the fork begins at.
fn record_the_session(real: &Real) {
    let args = &real.calls()[0].args;
    let at = args
        .iter()
        .position(|arg| arg == "--session-id" || arg == "--resume")
        .expect("the round's session");
    let dir = real.data.join("profile/projects/a-project");
    std::fs::create_dir_all(&dir).expect("the directory of sessions");
    let record = |uuid: &str, role: &str, text: &str| {
        serde_json::json!({ "type": role, "uuid": uuid, "timestamp": "2026-01-01T00:00:00Z",
            "message": { "role": role, "content": [{ "type": "text", "text": text }] } })
    };
    let lines = [
        record("first-message", "user", "The words of the round."),
        record("old-message", "assistant", "What the round said at the cut."),
    ];
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(dir.join(format!("{}.jsonl", args[at + 1])), text).expect("the session is written");
}

/// Puts the script in the place of the program the carriers run.
fn printing(real: &Real, script: &str) {
    let program = real.data.parent().expect("the loop's directory").join("fake-claude");
    std::fs::write(&program, script).expect("the program is written");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("the program can be run");
    std::fs::write(program.with_file_name("rehearsed.sh"), include_str!("rehearsed.sh"))
        .expect("the rehearsal is written");
}

fn stopped(failed: &service::ForkFailed) -> Option<work::fork_tree::Stop> {
    failed
        .diagnostic
        .reading
        .as_ref()
        .and_then(|reading| reading.starts[0].stop)
}

// The command line reports how it started with every message it is given, and each report is held to the isolation: a
// tool that a later one lists stops the trial, and a trial whose reports all list the return alone is answered. Fails
// where only the first report is taken, as every trial then stops as its question is answered; and where the later ones
// are passed over unread.
#[tokio::test]
async fn an_isolated_trial_takes_and_checks_the_start_report_of_every_turn() {
    let (real, carriers, fork) = prepared().await;
    printing(
        &real,
        &script(r#"["StructuredOutput","Read"]"#, &[OPENED, READS, ANSWERS], 0),
    );
    let failed = carriers.agents.fork(fork.clone()).await.expect_err("the trial stops");
    assert_eq!(stopped(&failed).map(|stop| stop.reason), Some(Reason::Tools));

    printing(&real, &script(ONLY_RETURN, &[OPENED, READS, ANSWERS], 0));
    let answered = carriers
        .agents
        .fork(fork)
        .await
        .unwrap_or_else(|failed| panic!("the trial stopped: {:?}", stopped(&failed)));
    let reading = answered.diagnostic.reading.expect("reading evidence");
    assert_eq!(reading.starts[0].ended, End::Answered);
    let [reply] = reading.starts[0].replies.as_slice() else {
        panic!("one read reply: {:?}", reading.starts[0].replies);
    };
    assert!(reply.written && reply.acknowledged && reply.model_called);
    // The trial reads by `tools`, so its question does not say that nothing asked there is run.
    let asked: Vec<String> = files(&real.data)
        .into_iter()
        .filter(|(path, _)| {
            path.to_string_lossy().ends_with(".message.md") && path.to_string_lossy().contains(".fork.")
        })
        .map(|(_, bytes)| String::from_utf8(bytes).expect("the question is text"))
        .collect();
    assert!(!asked.is_empty(), "no question was kept");
    for question in asked {
        assert!(
            question.contains("What did you read?") && !question.contains("is run"),
            "{question}"
        );
    }
}

/// Every file under `dir` with its bytes.
fn files(dir: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut found = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(dir).expect("the directory is read") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            let bytes = std::fs::read(&path).expect("the file is read");
            found.insert(path, bytes);
        }
    }
    found
}

/// The directories the rehearsal gave the program, as it noted them beside itself, are gone.
fn rehearsal_is_gone(real: &Real) {
    let noted = real.data.parent().expect("the loop's directory").join("rehearsed.dirs");
    let dirs = std::fs::read_to_string(noted).expect("the rehearsal noted its directories");
    assert!(
        !dirs.is_empty() && dirs.lines().all(|dir| !Path::new(dir).exists()),
        "{dirs}"
    );
}

/// Gives the trial up while the program of its rehearsal waits, answering nothing.
async fn given_up_in_a_rehearsal(real: &Real, carriers: &service::Carriers, mut fork: service::Fork) {
    printing(
        real,
        r#"#!/bin/sh
if [ -n "${ANTHROPIC_BASE_URL:-}" ]; then
    printf '%s\n' "$CLAUDE_CONFIG_DIR" > "${0%/*}/rehearsed.dirs"
    : > "${0%/*}/waiting"
    exec cat > /dev/null
fi
case " $* " in *" --resume-session-at "*) : > "${0%/*}/forked" ;; esac
"#,
    );
    let beside = real.data.parent().expect("the loop's directory").to_path_buf();
    let (give_up, given_up) = tokio::sync::watch::channel(false);
    fork.cut = given_up;
    let trial = carriers.agents.fork(fork);
    tokio::pin!(trial);
    let waiting = async {
        while !beside.join("waiting").exists() {
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
    };
    let failed = tokio::select! {
        ended = &mut trial => ended,
        () = waiting => {
            give_up.send(true).expect("the trial listens");
            trial.await
        }
    };
    let failed = failed.expect_err("the trial is given up");
    assert_eq!(
        failed.diagnostic.attempt,
        service::ForkAttempt::NotStarted(service::ForkPreparation::GivenUp),
        "{}",
        failed.why
    );
    assert_eq!(failed.took, None);
    assert!(!beside.join("forked").exists(), "the fork's program started");
    rehearsal_is_gone(real);
}

// The command line is asked for partial messages, so it prints a line for each piece of a return, many at once where
// the pieces arrive together. Fails where the program is stopped for printing faster than its lines are taken. The
// pieces come with the opening, which no later start report precedes. The answered trial also leaves the program's
// directory, `profile/`, as it was, its sessions among it, and takes the rehearsal's own directories away: fails where
// the rehearsal writes into `profile/` or leaves its copy behind.
//
// First, on the same round: a rehearsal has no time limit of its own, so giving the trial up is what ends one whose
// program never answers. The fork's program, told by the message it would begin at, never starts, nothing is spent and
// the rehearsal's directories are taken away. Fails where the rehearsal does not heed the trial being given up, which
// leaves this test waiting.
#[tokio::test]
async fn an_isolated_trial_takes_a_return_that_arrives_in_many_pieces_at_once() {
    let (real, carriers, fork) = prepared().await;
    given_up_in_a_rehearsal(&real, &carriers, fork.clone()).await;
    printing(&real, &script(ONLY_RETURN, &[OPENED, ANSWERS], 1000));
    let before = files(&real.data.join("profile"));
    let answered = carriers
        .agents
        .fork(fork)
        .await
        .unwrap_or_else(|failed| panic!("the trial stopped: {:?}", stopped(&failed)));
    assert_eq!(
        answered.diagnostic.reading.expect("reading evidence").starts[0].ended,
        End::Answered
    );
    assert!(
        files(&real.data.join("profile")) == before,
        "the program's directory changed"
    );
    rehearsal_is_gone(&real);
}
