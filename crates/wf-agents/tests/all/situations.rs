//! `wf-agents flow situations`, run as the command: a cell's directory it cannot read is refused.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn engineer() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer")
}

fn situations(flow: &Path, out: &Path, cell: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["flow", "situations"])
        .arg(flow)
        .arg("--out")
        .arg(out)
        .args(["--cell", cell])
        .output()
        .expect("the command runs")
}

// A cell's directory that cannot be read is refused naming it, and is not taken for one that holds no files and written
// over: here a file stands where it would be. Fails where the unreadable directory is taken as empty, which writes into
// it. The command stops before the search, so it takes about as long as reading the flow.
#[test]
fn a_cells_directory_that_cannot_be_read_is_refused_naming_it() {
    let out = tempfile::tempdir().expect("a directory");
    let at = out.path().join("R1");
    fs::write(&at, "not a directory").expect("a file");
    let ran = situations(&engineer(), out.path(), "R1");
    assert!(!ran.status.success());
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(said.contains(&at.display().to_string()), "{said}");
}
