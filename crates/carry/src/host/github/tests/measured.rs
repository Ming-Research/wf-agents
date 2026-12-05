//! What this repository's measure workflow writes, read as the engine reads a measurement's file: the file the harness
//! (`ci/measure.py`) writes for a slice, checked against this repository's declaration of `rust-build`.

use std::path::{Path, PathBuf};
use std::process::Command;

use flow::agents::Slice;

use super::super::metrics::{self, Asked};

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A measurement that writes as `rust-build` does: the pieces `whole` and `request`, and of each the four metrics, a
/// `total` the candidate takes less of than the base, and a `linking` of none, a true 0.
const STAND_IN: &str = r#"set -euo pipefail
case "$MEASURE_PHASE" in
  pieces) printf 'whole\nrequest\n' >> "$MEASURE_ROWS" ;;
  time)
    case "$MEASURE_SIDE" in candidate) total=12.5 ;; *) total=14.$MEASURE_ROUND ;; esac
    printf 'total,%s\ncompiling,9.5\nlinking,0\ncargo,0.4\n' "$total" >> "$MEASURE_ROWS" ;;
esac
"#;

/// Runs the harness's time phase on three checkouts under `dir` for the rounds and pieces given, and returns its file.
fn slice(dir: &Path, file: &str, first: &str, rounds: &str, pieces: &str) -> Vec<u8> {
    let out = dir.join(file);
    let side = |name: &str| dir.join(name).display().to_string();
    let ended = Command::new("python3")
        .arg("-I")
        .arg(root().join("ci/measure.py"))
        .args(["time", "rust-build", "--arguments=", &format!("--pieces={pieces}")])
        .args(["--first", first, "--rounds", rounds])
        .args([
            "--base",
            &side("base"),
            "--twin",
            &side("twin"),
            "--candidate",
            &side("candidate"),
        ])
        .args(["--scratch", &side("scratch"), "--out", &out.display().to_string()])
        .output()
        .expect("python3 starts");
    assert!(ended.status.success(), "{}", String::from_utf8_lossy(&ended.stderr));
    std::fs::read(&out).expect("the harness wrote its file")
}

// The harness's file is what the engine reads for a slice of a measurement of this repository: run on three checkouts
// with a stand-in measurement, its file, under the name `rust-build` declares, is read by the engine's reader with that
// declaration and the slice asked for, a row for each round, piece and side, with the four metrics the declaration
// names; a later slice of rounds 7 to 12 of the piece `request` alone is read against that slice. The references are
// the engine's reader of a measurement's file (`metrics.rs`), which refuses a file not as the contract says, and this
// repository's declaration as the engine reads it; the harness is the measure workflow's. 54 runs of a script that
// does next to nothing: under a second.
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
    let deciding: Vec<String> = declared.resolution.keys().cloned().collect();
    assert_eq!(deciding, ["total"], "the metric `rust-build` decides by");

    let dir = tempfile::tempdir().expect("a directory");
    for side in ["base", "twin", "candidate"] {
        std::fs::create_dir_all(dir.path().join(side)).expect("a checkout");
    }
    std::fs::create_dir_all(dir.path().join("candidate/measure")).expect("a directory");
    std::fs::write(dir.path().join("candidate/measure/rust-build"), STAND_IN).expect("the stand-in");
    let read = |bytes: Vec<u8>, slice: &Slice| {
        let files = vec![
            ("host.txt".to_string(), b"cpus: 32".to_vec()),
            (declared.file.clone(), bytes),
        ];
        metrics::read(
            &files,
            declared,
            &Asked {
                slice,
                deciding: &deciding,
            },
        )
        .expect("the engine reads the harness's file")
    };

    let first = Slice {
        first: 1,
        rounds: 6,
        pieces: Vec::new(),
    };
    let table = read(slice(dir.path(), &declared.file, "1", "6", ""), &first);
    assert_eq!(table.rows.len(), 6 * 2 * 3, "{}", table.text);
    assert_eq!(
        table.text.lines().next(),
        Some("side,round,piece,took,total,compiling,linking,cargo")
    );
    let candidate = (table.rows.iter())
        .find(|row| row.side == "candidate" && row.round == 3 && row.piece == "request")
        .expect("a row of the candidate's request in round 3");
    // The declaration's metrics in their order: cargo, compiling, linking, total.
    assert_eq!(candidate.values, [0.4, 9.5, 0.0, 12.5]);
    assert!(candidate.took > 0.0);

    let later = Slice {
        first: 7,
        rounds: 6,
        pieces: vec!["request".to_string()],
    };
    let table = read(slice(dir.path(), &declared.file, "7", "6", "request"), &later);
    assert_eq!(table.rows.len(), 6 * 3, "{}", table.text);
    assert!(
        (table.rows.iter()).all(|row| row.piece == "request" && (7..=12).contains(&row.round)),
        "{}",
        table.text
    );
}
