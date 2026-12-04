//! The engineer's flow and the study flow, as the repository defines them, pass `wf-agents flow check`: they compile
//! against the sources the engine has, and the check reminds the flow's writer of nothing: each block a cell writes is
//! given to it, read or watched, or is a verdict it hands in.

use std::path::PathBuf;
use std::process::Command;

/// What `wf-agents flow check` says of the flow of this name in the repository: its output, the command having
/// succeeded.
fn checked(name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(name);
    let out = Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["flow", "check"])
        .arg(&dir)
        .output()
        .expect("the command runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn the_engineers_flow_compiles_and_reminds_of_nothing() {
    let said = checked("engineer");
    assert_eq!(said.lines().count(), 1, "{said}");
}

#[test]
fn the_study_flow_compiles_and_reminds_of_nothing() {
    let said = checked("study");
    assert_eq!(said.lines().count(), 1, "{said}");
}
