//! The hook before each use of a tool that the agents' programs are given, run by `sh` as they run it: it runs
//! `wf-agents hook refuse`.

use std::io::Write;
use std::process::{Command, Stdio};

use program::refuse::{Guard, Kind, Rules, command};
use serde_json::{Value, json};

/// What Codex's hook before a use of a tool was given in t9 as the model ran `cargo build`
/// (`research/codex-trials/results/t9/hooks/r1/PreToolUse.3.stdin`).
const RAN: &str = include_str!("../../../../research/codex-trials/results/t9/hooks/r1/PreToolUse.3.stdin");

/// What the hook prints on this input, run for an agent as the engine gives its variables to agents' programs.
fn ran(input: &str) -> String {
    let guard = Guard {
        program: env!("CARGO_BIN_EXE_wf-agents").to_string(),
        rules: Rules {
            said: "refused `{command}`: {why}".to_string(),
            commands: vec![Kind {
                why: "heavy".to_string(),
                refused: vec!["cargo build".to_string()],
            }],
            tools: Kind::default(),
        },
        edits: String::new(),
        unchecked: "not checked".to_string(),
    };
    let mut child = Command::new("sh")
        .args(["-c", &command(&guard, &guard.rules(&[]))])
        .env("WF_AGENTS_AGENT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("sh runs");
    (child.stdin.take().expect("its input"))
        .write_all(input.as_bytes())
        .expect("the input is written");
    let out = child.wait_with_output().expect("it ends");
    assert!(out.status.success(), "{:?}", out.status);
    String::from_utf8(out.stdout).expect("it prints text")
}

// The hook refuses the command t9 ran, saying the command and why, and lets another be, for an agent too. Fails where
// the program does not read what the hook is given, or refuses the hook to an agent as it refuses its other commands.
#[test]
fn the_hook_runs_the_engines_program_which_refuses_what_it_is_told_to() {
    let denial: Value = serde_json::from_str(&ran(RAN)).expect("a denial");
    let said = &denial["hookSpecificOutput"];
    assert_eq!(said["permissionDecision"], "deny");
    assert_eq!(said["permissionDecisionReason"], "refused `cargo build`: heavy");
    let mut other: Value = serde_json::from_str(RAN).expect("JSON");
    other["tool_input"]["command"] = json!("ls");
    assert_eq!(ran(&other.to_string()), "");
    // What cannot be read is not let through.
    let unread: Value = serde_json::from_str(&ran("not JSON")).expect("a denial");
    assert_eq!(unread["hookSpecificOutput"]["permissionDecisionReason"], "not checked");
}
