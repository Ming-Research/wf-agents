//! What this repository's measure workflow writes, read as the engine reads a measurement's file: the file the harness
//! (`ci/measure.py`) writes, checked against this repository's declaration of `rust-build`.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::super::metrics;

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A measurement that writes pieces as `rust-build` does: a piece of the whole rebuild and one of the request, which
/// the candidate does in less time than the base, and a piece that took none, a true 0.
const STAND_IN: &str = r#"set -euo pipefail
[ "$MEASURE_PHASE" = time ] || exit 0
case "$MEASURE_SIDE" in candidate) whole=12.5 ;; *) whole=14.$MEASURE_PAIR ;; esac
printf 'whole-total,%s\nrequest-preparing,0\nrequest-total,4.8\n' "$whole" >> "$MEASURE_ROWS"
"#;

// The harness's file is what the engine reads for a measurement of this repository: run on three checkouts with a
// stand-in measurement, its file, under the name `rust-build` declares, is read by the engine's reader with that
// declaration and given whole, every row counted, the negative difference of a candidate that took less time among
// them. The references are the engine's reader of a measurement's file (`metrics.rs`), which a file it cannot read is
// refused by, and this repository's declaration as the engine reads it; the harness is the measure workflow's.
// Two pairs of a script that does nothing: under a second.
#[test]
fn the_harness_writes_a_file_the_engine_reads_by_the_declaration_of_rust_build() {
    let root = root();
    let beside = flow::agents::read(&root.join("flow")).expect("the files beside the flows");
    let text = std::fs::read_to_string(root.join("wf-agents.toml")).expect("the declaration");
    let declaration =
        flow::agents::Declaration::read(&text, "wf-agents.toml", &beside).expect("the declaration is read");
    let declared = (declaration.ci.as_ref())
        .and_then(|ci| ci.measure.get("rust-build"))
        .expect("rust-build is declared");

    let dir = tempfile::tempdir().expect("a directory");
    for side in ["base", "twin", "candidate"] {
        std::fs::create_dir_all(dir.path().join(side)).expect("a checkout");
    }
    std::fs::create_dir_all(dir.path().join("candidate/measure")).expect("a directory");
    std::fs::write(dir.path().join("candidate/measure/rust-build"), STAND_IN).expect("the stand-in");
    let out = dir.path().join(&declared.file);
    let side = |name: &str| dir.path().join(name).display().to_string();
    let ended = Command::new("python3")
        .arg("-I")
        .arg(root.join("ci/measure.py"))
        .args(["time", "rust-build", "--pairs", "2", "--arguments="])
        .args([
            "--base",
            &side("base"),
            "--twin",
            &side("twin"),
            "--candidate",
            &side("candidate"),
        ])
        .args(["--scratch", &side("scratch"), "--out", &out.display().to_string()])
        .env_remove("MEASURE_PAIR")
        .output()
        .expect("python3 starts");
    assert!(ended.status.success(), "{}", String::from_utf8_lossy(&ended.stderr));

    let bytes = std::fs::read(&out).expect("the harness wrote its file");
    let files = vec![
        ("host.txt".to_string(), b"cpus: 32".to_vec()),
        (declared.file.clone(), bytes),
    ];
    let table = metrics::read(&files, declared).expect("the engine reads the harness's file");
    // For each of the four pieces (`wall` and the three written), the three sides' medians and two differences; then
    // each of two pairs of three runs.
    assert_eq!(table.rows, 4 * 5 + 2 * 3 * 4, "{}", table.text);
    assert!(
        (table.text.lines()).any(|l| l == "rust-build,candidate-base,median,whole-total,-1.650000"),
        "{}",
        table.text
    );
    assert!(
        (table.text.lines()).any(|l| l == "rust-build,base,median,request-preparing,0.000000"),
        "{}",
        table.text
    );
}
