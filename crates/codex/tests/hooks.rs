//! The hook before each use of a tool that a start of `codex` is given, run by `sh` as the program runs it, on what the
//! program gave it in t9 with only its command changed.
//!
//! The reference is how the same refusals are carried out for Claude Code, the other program behind the same
//! permissions (`program::Permissions`, which the file beside the flows gives every program alike, decision
//! the-flow-says-what-agents-may-do): the crate `claude` gives each refused command as a rule `Bash(<command> *)`, and
//! Claude Code's documentation of its permissions (code.claude.com/docs/en/permissions, "Compound commands") says that
//! deny rules apply when any subcommand matches them, the commands being split at `&&`, `||`, `;`, `|`, `|&`, `&` and
//! newlines, so that a rule refuses `cd /tmp && git clean -f` as it does `git clean -f`.

#[macro_use]
extern crate test_support;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use program::Permissions;
use serde_json::Value;

/// What the hook before a use of a tool was given in t9 as the model ran `cargo build`, as the program wrote it but
/// for its paths, which the trial replaced (`research/codex-trials/results/t9/hooks/r1/PreToolUse.3.stdin`).
const RAN: &str = include_str!("../../../research/codex-trials/results/t9/hooks/r1/PreToolUse.3.stdin");

/// That input with the model running this command instead.
fn running(command: &str) -> Vec<u8> {
    let mut input: Value = serde_json::from_str(RAN).expect("t9's input is JSON");
    assert_eq!(
        input["tool_input"]["command"], "cargo build",
        "t9's input is of the command"
    );
    input["tool_input"]["command"] = Value::from(command);
    input.to_string().into_bytes()
}

/// The permissions of a line that writes or only reads, refused pushing and a heavy command, as the start's own tests
/// give them.
fn permissions(reads_only: bool) -> Permissions {
    Permissions::of(
        reads_only,
        &[],
        Path::new("<WORKTREE>"),
        Path::new("<TEMP>"),
        &["git push".to_string(), "cargo build".to_string()],
    )
}

/// Whether the hook's command, run by `sh` on this input, refuses the use of the tool.
fn refuses(hook: &str, input: &[u8]) -> bool {
    let mut child = (Command::new("sh").arg("-c").arg(hook))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("sh runs");
    (child.stdin.take().expect("its input"))
        .write_all(input)
        .expect("the input is written");
    let out = child.wait_with_output().expect("it ends");
    assert!(out.status.success(), "{hook}: {:?}", out.status);
    let printed = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str::<Value>(printed.trim())
        .is_ok_and(|value| value["hookSpecificOutput"]["permissionDecision"] == "deny")
}

// A refused command is refused where the model runs it after another in one command line, as it often does after a
// `cd`, and as Claude Code's rules refuse it under the same permissions; and a line that only reads is refused a commit
// made so. A command line none of whose commands is refused is let be. Fails where only how the whole command line
// begins is matched, which lets `cd crates/x && cargo build` run the heavy work on the host that every agent is refused
// (principle refuse-as-little-as-must-be).
#[test]
fn the_hook_before_a_tool_refuses_a_refused_command_run_after_another() {
    let writes = codex::start::refusing_command(&permissions(false));
    let reads = codex::start::refusing_command(&permissions(true));
    assert!(refuses(&writes, &running("cargo build --release")), "as t9 ran it");
    for chained in [
        "cd crates/codex && cargo build --release",
        "ls; cargo build --release",
        "test -d target || cargo build --release",
        "cd crates/codex\ncargo build --release",
    ] {
        assert!(refuses(&writes, &running(chained)), "{chained:?}");
        assert!(refuses(&reads, &running(chained)), "{chained:?}");
    }
    let commit = "git add -A && git commit -m 'a change'";
    assert!(!refuses(&writes, &running(commit)), "a line that writes commits");
    assert!(refuses(&reads, &running(commit)), "a line that only reads does not");
    for let_be in ["cd crates/codex && ls", "ls; cat Cargo.toml"] {
        assert!(!refuses(&writes, &running(let_be)), "{let_be:?}");
    }
}

// A refused command is refused where the model runs it under a wrapper that runs its argument as the command
// (`timeout`, `time`, `nice`, `nohup`), after an assignment of a variable, in a subshell, in a command substitution or
// in the body of a loop or of a branch of a `case`, as Claude Code's rules refuse it under the same permissions: its
// documentation strips those wrappers and any leading assignment before a deny rule is matched ("Wrappers"), and
// applies a deny rule to a command nested in a subshell, a substitution or a control-flow body ("Compound commands").
// A wrapper around a command that is not refused, a refused command's words given to `echo` as text, and a branch of a
// `case` whose command is not refused are let be. Fails where only a command that begins the command line or follows a
// separator is matched, which lets `timeout 600 cargo build` and `RUSTFLAGS=-Dwarnings cargo build` run the heavy work
// on the host that every agent is refused.
#[test]
fn the_hook_before_a_tool_refuses_a_refused_command_under_a_wrapper_an_assignment_or_a_subshell() {
    let writes = codex::start::refusing_command(&permissions(false));
    for wrapped in [
        "timeout 600 cargo build --release",
        "time cargo build --release",
        "nice cargo build --release",
        "nohup cargo build --release > build.log",
        "RUSTFLAGS=-Dwarnings cargo build --release",
        "(cargo build --release)",
        "echo \"$(cargo build --release 2>&1 | tail -n 5)\"",
        "for p in a b; do cargo build --release; done",
        "case \"$1\" in build) cargo build --release;; esac",
    ] {
        assert!(refuses(&writes, &running(wrapped)), "{wrapped:?}");
    }
    for let_be in [
        "timeout 5 ls",
        "echo cargo build is refused",
        "case \"$1\" in list) ls;; esac",
    ] {
        assert!(!refuses(&writes, &running(let_be)), "{let_be:?}");
    }
}

// A refused command is refused after an assignment whose value is a command substitution, in `$(` and `)`, nested or
// not, or in backquotes, as a model sets a variable to a directory it makes for the run: Claude Code's documentation
// ("Wrappers") says a deny rule matches past any leading assignment, giving `FOO=bar rm -rf tmp/` as its example, and
// names no kind of value it does not match past. The same assignment before a command that is not refused is let be.
// Fails where an assignment's value may hold no parenthesis, or no backquote, which lets
// `CARGO_TARGET_DIR=$(mktemp -d) cargo build` run the heavy work on the host.
#[test]
fn the_hook_before_a_tool_refuses_a_refused_command_after_an_assignment_of_a_command_substitution() {
    let writes = codex::start::refusing_command(&permissions(false));
    for assigned in [
        "CARGO_TARGET_DIR=$(mktemp -d) cargo build --release",
        "cd crates/codex && TARGET=$(pwd)/target cargo build --release",
        "TARGET=$(dirname $(pwd))/target cargo build --release",
        "cd crates/codex && TARGET=`pwd`/target cargo build --release",
    ] {
        assert!(refuses(&writes, &running(assigned)), "{assigned:?}");
    }
    for let_be in ["CARGO_TARGET_DIR=$(mktemp -d) ls", "TARGET=`pwd`/target ls"] {
        assert!(!refuses(&writes, &running(let_be)), "{let_be:?}");
    }
}
