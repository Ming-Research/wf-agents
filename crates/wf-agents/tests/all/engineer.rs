//! The engineer's flow, the study flow and the architect's flow, as the repository defines them, pass `wf-agents flow
//! check`: they compile against the sources the engine has. The check reminds the writer of the first two of
//! nothing: each block a cell writes is given to it, read or watched, or is a verdict it hands in. Of the architect's,
//! it reminds only that L1 and K1 write `policy_change` and are not given it, which each writes anew for P1 to draft
//! from.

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

#[test]
fn the_architects_flow_compiles_and_reminds_only_that_l1_and_k1_write_the_change_of_the_policy_anew() {
    let said = checked("architect");
    let mut lines = said.lines();
    assert!(
        lines
            .next()
            .is_some_and(|first| first.starts_with("architect compiles: 5 cells, ")),
        "{said}"
    );
    let reminded: Vec<&str> = lines.collect();
    assert_eq!(reminded.len(), 2, "{said}");
    for cell in ["L1", "K1"] {
        let about = format!("the cell {cell} writes policy_change and neither reads nor watches it");
        assert_eq!(
            reminded.iter().filter(|line| line.contains(&about)).count(),
            1,
            "{said}"
        );
    }
}
