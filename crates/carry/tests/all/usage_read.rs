//! The check of a Codex account of a login reads its usage by a start of the program's own (`app-server`), run beside
//! the short request. These tests run the real check (`carry::outside::Check`) with a shell script that plays the
//! program, and give the app-server the behaviour of a program that is not a quick script that prints and ends: output
//! in pieces, much output on both its streams, a process of its own left behind, an end after the answer.
//!
//! The reference is what a program that serves a client over its standard input and output may do: a JSON-RPC server
//! keeps running after it has answered, may print more than it answers, and may leave helper processes that hold its
//! output pipes; the check has the answer once the line is printed, whatever the rest of the program does.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use driver::{Found, Said};
use service::{Account, Network, Outside};

/// A network that reaches the service.
struct Reached;

impl Network for Reached {
    fn reached(&self) -> bool {
        true
    }
}

/// The settings of the sample, with the table of Codex's program written, its command the script at `command`.
fn settings(command: &Path) -> carry::Settings {
    let programs: Vec<Arc<dyn program::Program>> = vec![Arc::new(claude::Claude), Arc::new(codex::Codex)];
    let programs = carry::Registry::new(programs, "claude").expect("two programs");
    let mut text = include_str!("../../install.sample.toml").to_string();
    text.push_str(&format!(
        "\n[agents.programs.codex]\ncommand = \"{}\"\n",
        command.display()
    ));
    text.push_str("[agents.programs.codex.models]\n1 = \"gpt-6-luna\"\n2 = \"gpt-6.1-terra\"\n3 = \"gpt-6.2-sol\"\n4 = \"gpt-6.2-astra\"\n");
    text.push_str("[agents.programs.codex.efforts]\n1 = \"low\"\n2 = \"medium\"\n3 = \"high\"\n4 = \"xhigh\"\n");
    for model in ["gpt-6-luna", "gpt-6.1-terra", "gpt-6.2-sol", "gpt-6.2-astra"] {
        text.push_str(&format!(
            "[agents.programs.codex.prices.\"{model}\"]\ninput = 1.0\ncached = 0.1\noutput = 2.0\n"
        ));
    }
    carry::Settings::read(&text, &programs).expect("the sample with Codex's table reads")
}

/// The check of a program that is this script for `app-server`, and answers the short request, under the login `plan`.
fn check_of(dir: &Path, app_server: &str) -> carry::outside::Check {
    let command = dir.join("codex");
    let body = format!(
        "#!/bin/sh\ncase \"$1\" in\napp-server)\n{app_server}\n;;\n*)\ncat <<'STREAM'\n{}\nSTREAM\n;;\nesac\n",
        r#"{"type":"thread.started","thread_id":"t"}
{"type":"item.completed","item":{"type":"agent_message","text":"ok"}}"#
    );
    std::fs::write(&command, body).unwrap();
    std::fs::set_permissions(&command, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let program: Arc<dyn program::Program> = Arc::new(codex::Codex);
    let named = command.display().to_string();
    let logins = carry::account::Logins::new(dir, &program, &named).expect("codex has accounts of a login");
    logins.prepare("plan").unwrap();
    std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
    let keychain = carry::keychain::Keychain::new(Path::new("/nowhere/security"), &uuid::Uuid::nil())
        .with_logins_of("codex", Some(logins));
    carry::outside::Check::of(
        &settings(&command),
        &repo_flows::beside(),
        Arc::new(keychain),
        dir,
        program,
    )
    .expect("the check is made")
    .reaching(Arc::new(Reached))
}

fn plan() -> Account {
    Account {
        addition: None,
        name: "plan".to_string(),
        kind: store::AccountKind::Login,
        program: "codex".to_string(),
    }
}

/// The seconds since 1970 now.
fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// What a check made of the weekly-window-less answer in the scripts: the single five-hour window of a share of 23, its
/// reset an hour after the script's own `now`, which lies between `before` and `after` seconds.
fn assert_read(heard: &service::Heard, before: u64, after: u64) {
    assert_eq!(heard.found, Found::Well);
    assert_eq!(heard.not_read, None, "the read failed");
    let Some(Said::Windows(windows)) = &heard.usage else {
        panic!("no windows: {:?}", heard.usage)
    };
    assert_eq!(windows.len(), 1, "{windows:?}");
    assert_eq!(windows[0].name, "five_hour");
    assert_eq!(windows[0].utilization, Some(0.23));
    let resets = windows[0].resets.expect("a reset").0;
    assert!(
        (before + 3600) * 1000 <= resets && resets <= (after + 3600) * 1000,
        "{resets} is not an hour after {before}..{after}"
    );
}

// The answer is the answer however the rest of the output comes: a lot of text that is no JSON on both the standard
// output and the standard error (more than a pipe holds, which a reader that waits for one while the program waits for
// the other would stop at), the answer itself printed in two pieces with a pause between, and the program running on
// afterwards. Fails where the read is lost, waits for the program to end, or fails to read what comes in pieces.
#[tokio::test]
async fn the_answer_is_read_among_much_output_on_both_streams_and_in_two_pieces() {
    let dir = tempfile::tempdir().unwrap();
    let script = r#"now=$(date +%s)
yes 'noise noise noise noise noise noise' | head -n 4000 >&2
yes 'noise noise noise noise noise noise' | head -n 4000
printf '{"id":0,"result":{"userAgent":"codex"}}\n'
printf '{"id":1,"result":{"rateLimits":{"primary":{"usedPercent":23,"windowDurationMins":300,'
sleep 0.05
printf '"resetsAt":%s}}}}\n' $((now+3600))
exec sleep 30"#;
    let check = check_of(dir.path(), script);
    let before = seconds();
    let heard = tokio::time::timeout(Duration::from_secs(20), check.check(Some(plan())))
        .await
        .expect("the check ends without waiting for the program");
    assert_read(&heard, before, seconds());
}

// The program that has given its answer is stopped, and a process it started that is still holding its output does not
// hold the read: the answer was printed and the read has what it came for. A server that serves its client from a
// helper process, or a launcher that starts the real program as a child, leaves such a process when the launcher is
// stopped. Fails (after four seconds) where the read waits for the standard error of the left-behind process to close,
// which here is eight seconds, and in a program's case whatever it holds it for, up to the whole limit of the read, the
// answer lost to a failure of "did not answer".
#[tokio::test]
async fn a_process_left_holding_the_output_does_not_hold_back_an_answer_already_printed() {
    let dir = tempfile::tempdir().unwrap();
    let script = r#"now=$(date +%s)
(sleep 8 &)
printf '{"id":1,"result":{"rateLimits":{"primary":{"usedPercent":23,"windowDurationMins":300,"resetsAt":%s}}}}\n' $((now+3600))
exec sleep 30"#;
    let check = check_of(dir.path(), script);
    let before = seconds();
    let heard = tokio::time::timeout(Duration::from_secs(4), check.check(Some(plan())))
        .await
        .expect("the read waited for a process left behind to close its output");
    assert_read(&heard, before, seconds());
}

// A program that answers and then fails is still read: the usage was printed, and its end with a failure is the end of a
// program the engine stopped or that stopped by itself, not a reason to throw the answer away. Fails where the exit
// status of the program, which the engine does not read for a program it has stopped, makes the read fail.
#[tokio::test]
async fn a_program_that_answers_and_then_fails_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let script = r#"now=$(date +%s)
printf '{"id":1,"result":{"rateLimits":{"primary":{"usedPercent":23,"windowDurationMins":300,"resetsAt":%s}}}}\n' $((now+3600))
echo "shutting down badly" >&2
exit 7"#;
    let check = check_of(dir.path(), script);
    let before = seconds();
    let heard = check.check(Some(plan())).await;
    assert_read(&heard, before, seconds());
}

// A line of the program's that is the answer to the request but no usage (an error of the program, here) is said by its
// message, with what the program said on its standard error after it, and the check's finding of the service stands.
// Fails where the message or the standard error is lost, or the finding is changed by a read that failed.
#[tokio::test]
async fn an_error_the_program_answers_with_is_said_and_the_check_stands() {
    let dir = tempfile::tempdir().unwrap();
    let script = r#"echo "warming up" >&2
printf '{"id":1,"error":{"code":-32600,"message":"Not initialized"}}\n'
exec sleep 30"#;
    let check = check_of(dir.path(), script);
    let heard = check.check(Some(plan())).await;
    assert_eq!(heard.found, Found::Well);
    assert_eq!(heard.usage, None);
    let why = heard.not_read.expect("a read that failed says why");
    assert!(why.contains("Not initialized"), "{why}");
    assert!(why.contains("warming up"), "{why}");
}
