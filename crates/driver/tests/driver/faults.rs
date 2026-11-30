//! What the driver needs of a flow: each text it fills, given in the `writes` of the block it writes, so that nothing
//! it writes is empty, which the compiler checks against what the engine has ([`driver::texts`]), and the words beside
//! the flows. A flow that lacks one is not run, and the fault names the file that holds the block's words.

use std::fs;
use std::path::{Path, PathBuf};

use driver::DEPENDENCIES;
use flow::{Compiled, Fault, FaultKind, Has};
use tempfile::TempDir;

/// The repository's flows and what is beside them, copied into a directory of the test's own.
fn copied() -> TempDir {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                copy(&path, &to.join(entry.file_name()));
            } else {
                fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }
    let dir = TempDir::new().unwrap();
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow"), dir.path());
    dir
}

/// What the engine has for the engineer's flow.
fn has() -> Has {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    Has {
        sources: names(&[
            "answer",
            "asked",
            "handed_in",
            "words",
            DEPENDENCIES,
            "main",
            "start",
            "head",
            "test_times",
            "test_runs",
            "tree",
        ]),
        texts: driver::texts(),
        cell_texts: driver::cell_texts(),
        values: driver::values(),
        acts: names(&["start", "check", "mergeable", "merge", "deliver"]),
        tools: names(&["query", "run_tests"]),
        ..Default::default()
    }
}

/// The engineer's flow under this directory, compiled against what the engine has for it.
fn engineer(root: &Path) -> Compiled {
    let source = flow::read(&root.join("engineer")).expect("the engineer's flow is read");
    flow::compile(&source, &has()).expect("the engineer's flow compiles")
}

/// Why the engineer's flow under this directory is refused, against what the engine has for it: each block whose
/// writes lack texts, by the file that holds the block, with what it lacks.
fn lacking(root: &Path) -> Vec<(String, String, Vec<String>)> {
    let source = flow::read(&root.join("engineer")).expect("the engineer's flow is read");
    let refused: Vec<Fault> = flow::compile(&source, &has()).expect_err("the engineer's flow is refused");
    let mut found: Vec<(String, String, Vec<String>)> = refused
        .into_iter()
        .map(|fault| match fault.what {
            FaultKind::MissingText { block, keys, .. } => (fault.file, block, keys),
            other => panic!("a fault of another kind: {other:?}"),
        })
        .collect();
    found.sort();
    found
}

/// The file beside the flows, with the line that begins so taken out.
fn without(root: &Path, file: &str, begins: &str) -> PathBuf {
    let path = root.join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.lines().any(|l| l.starts_with(begins)),
        "{file} has a line {begins}"
    );
    let kept: Vec<&str> = text.lines().filter(|l| !l.starts_with(begins)).collect();
    fs::write(&path, kept.join("\n")).unwrap();
    path
}

#[test]
fn the_repository_s_flows_give_every_text_the_driver_fills() {
    let dir = copied();
    assert_eq!(driver::faults(&engineer(dir.path())), Vec::<String>::new());
    assert_eq!(driver::faults(&super::deliver()), Vec::<String>::new());
}

// The datum of the tests' times gives the words the engine writes it with: where its file gives none, the flow is
// refused, the fault on that file.
#[test]
fn a_test_time_report_the_flow_gives_no_words_for_is_refused_with_a_fault_on_the_file_that_holds_them() {
    let dir = copied();
    without(dir.path(), "data/test_times.toml", "covers = ");
    let lacking = lacking(dir.path());
    assert_eq!(lacking.len(), 1, "{lacking:?}");
    assert!(lacking[0].0.ends_with("data/test_times.toml"), "{lacking:?}");
    assert_eq!(
        (lacking[0].1.as_str(), lacking[0].2.as_slice()),
        ("test_times", &["covers".to_string()][..])
    );
}

// The datum of the calls of `run_tests` gives the words the engine writes it with: where its file gives none, the flow
// is refused, the fault on that file.
#[test]
fn a_call_report_the_flow_gives_no_words_for_is_refused_with_a_fault_on_the_file_that_holds_them() {
    let dir = copied();
    without(dir.path(), "data/test_runs.toml", "call = ");
    let lacking = lacking(dir.path());
    assert_eq!(lacking.len(), 1, "{lacking:?}");
    assert!(lacking[0].0.ends_with("data/test_runs.toml"), "{lacking:?}");
    assert_eq!(
        (lacking[0].1.as_str(), lacking[0].2.as_slice()),
        ("test_runs", &["call".to_string()][..])
    );
}

// A result of the calls of `run_tests` that is cut is told so in words the datum's file gives: where it gives none, the
// flow is refused, whichever of its words is the one lacking.
#[test]
fn a_cut_result_the_flow_gives_no_words_for_is_refused_with_a_fault_on_the_file_that_holds_them() {
    let dir = copied();
    without(dir.path(), "data/test_runs.toml", "cut = ");
    let lacking = lacking(dir.path());
    assert_eq!(lacking.len(), 1, "{lacking:?}");
    assert!(lacking[0].0.ends_with("data/test_runs.toml"), "{lacking:?}");
    assert_eq!(lacking[0].2, ["cut".to_string()]);
}

#[test]
fn a_start_the_flow_gives_no_words_for_is_refused_with_a_fault_on_the_file_that_holds_them() {
    let dir = copied();
    without(dir.path(), "data/start.toml", "text = ");
    let lacking = lacking(dir.path());
    assert_eq!(lacking.len(), 1, "{lacking:?}");
    assert!(lacking[0].0.ends_with("data/start.toml"), "{lacking:?}");
    assert_eq!(lacking[0].2, ["text".to_string()]);
}

// The block of the head of main gives the words the watch writes it with: where its file gives none, the flow is
// refused, the fault on that file.
#[test]
fn a_main_the_flow_gives_no_words_for_is_refused_with_a_fault_on_the_file_that_holds_them() {
    let dir = copied();
    without(dir.path(), "data/main.toml", "text = ");
    let lacking = lacking(dir.path());
    assert_eq!(lacking.len(), 1, "{lacking:?}");
    assert!(lacking[0].0.ends_with("data/main.toml"), "{lacking:?}");
    assert_eq!(
        (lacking[0].1.as_str(), lacking[0].2.as_slice()),
        ("main", &["text".to_string()][..])
    );
}

// The block that says a cell has handed in gives the words the engine writes with its yes: where its file gives none,
// each cell's of them is refused, each a fault on that file.
#[test]
fn a_cells_handed_in_that_gives_no_words_is_refused_with_a_fault_on_the_file_that_holds_it() {
    let dir = copied();
    without(dir.path(), "data/of_a_cell/handed_in.toml", "text = ");
    let lacking = lacking(dir.path());
    let blocks = ["d2_handed_in", "r2_handed_in"];
    assert_eq!(lacking.len(), blocks.len(), "{lacking:?}");
    for ((file, block, keys), expected) in lacking.iter().zip(blocks) {
        assert!(file.ends_with("data/of_a_cell/handed_in.toml"), "{file}");
        assert_eq!(block, expected);
        assert_eq!(keys, &["text".to_string()]);
    }
}

// A cell's own words give the words of its answers as well as of the owner's: where their file gives none for an
// answer, each cell's of them is refused, each a fault on that file.
#[test]
fn a_cells_words_that_give_no_words_for_an_answer_are_refused_with_a_fault_on_the_file_that_holds_them() {
    let dir = copied();
    without(dir.path(), "data/of_a_cell/words.toml", "reply = ");
    let lacking = lacking(dir.path());
    let blocks = ["d1_words", "i1_words", "q1_words", "q2_words", "r1_words"];
    assert_eq!(lacking.len(), blocks.len(), "{lacking:?}");
    for ((file, block, keys), expected) in lacking.iter().zip(blocks) {
        assert!(file.ends_with("data/of_a_cell/words.toml"), "{file}");
        assert_eq!(block, expected);
        assert_eq!(keys, &["reply".to_string()]);
    }
}

// What a cell's questions are written with is each kind of version of them: where their file lacks the words of one,
// each cell's of them is refused, saying which.
#[test]
fn a_cells_questions_that_give_no_words_for_a_withdrawn_one_are_refused_naming_the_words() {
    let dir = copied();
    without(dir.path(), "data/of_a_cell/questions.toml", "withdrawn = ");
    let lacking = lacking(dir.path());
    assert!(!lacking.is_empty(), "{lacking:?}");
    for (file, block, keys) in &lacking {
        assert!(file.ends_with("data/of_a_cell/questions.toml"), "{file} {block}");
        assert_eq!(keys, &["withdrawn".to_string()], "{block}");
    }
}

// The engine writes the yes of a cell's hand-in and the two values of the block of how the questions stand: a block of
// either source that does not offer them is refused, where the engine would write a value the block does not have.
#[test]
fn a_block_that_does_not_offer_the_value_the_engine_writes_is_refused() {
    let dir = copied();
    let file = dir.path().join("data/of_a_cell/handed_in.toml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("values = [\"no\", \"yes\"]"));
    fs::write(
        &file,
        text.replace("values = [\"no\", \"yes\"]", "values = [\"no\", \"maybe\"]"),
    )
    .unwrap();
    let source = flow::read(&dir.path().join("engineer")).expect("the engineer's flow is read");
    let refused = flow::compile(&source, &has()).expect_err("the engineer's flow is refused");
    let missing: Vec<(String, Vec<String>)> = refused
        .into_iter()
        .filter_map(|fault| match fault.what {
            FaultKind::MissingValue { block, values, .. } => Some((block, values)),
            _ => None,
        })
        .collect();
    assert_eq!(
        missing,
        [
            ("d2_handed_in".to_string(), vec!["yes".to_string()]),
            ("r2_handed_in".to_string(), vec!["yes".to_string()]),
        ]
    );
}

#[test]
fn a_flow_with_no_words_beside_it_for_the_owner_is_not_run() {
    let dir = copied();
    fs::remove_file(dir.path().join("agents/waits.toml")).unwrap();
    let faults = driver::faults(&engineer(dir.path()));
    // Every reason the engine says to the owner, and every reason it pauses a work with, would be empty.
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("../agents/waits.toml"), "{}", faults[0]);
    assert!(faults[0].contains("owner.paused"), "{}", faults[0]);
    assert!(faults[0].contains("paused.let_go"), "{}", faults[0]);
}

/// The file beside the flows, with the text of the line that begins `key = ` made empty.
fn emptied(root: &Path, file: &str, key: &str) {
    let path = root.join(file);
    let text = fs::read_to_string(&path).unwrap();
    let begins = format!("{key} = ");
    assert_eq!(
        text.lines().filter(|l| l.starts_with(&begins)).count(),
        1,
        "{file} has one line {begins}"
    );
    let lines: Vec<String> = (text.lines())
        .map(|l| {
            if l.starts_with(&begins) {
                format!("{key} = \"\"")
            } else {
                l.to_string()
            }
        })
        .collect();
    fs::write(path, lines.join("\n")).unwrap();
}

// The reasons the engine pauses a work with that came with the words moved out of the code (a round that failed for
// a cause no other says, a model the service does not have, and a miss of the session's cache) are each a fault where
// their text is empty, and each one is named alone: a pause with an empty reason would be shown as no reason.
#[test]
fn a_pause_reason_the_words_beside_the_flows_leave_empty_is_a_fault_naming_it_alone() {
    for key in ["failed", "no_model", "cache_miss_fault", "cache_miss_unknown"] {
        let dir = copied();
        emptied(dir.path(), "agents/waits.toml", key);
        let faults = driver::faults(&engineer(dir.path()));
        assert_eq!(faults.len(), 1, "{key}: {faults:?}");
        assert!(faults[0].contains("../agents/waits.toml"), "{}", faults[0]);
        assert!(faults[0].ends_with(&format!("must give paused.{key}")), "{}", faults[0]);
    }
}

// A key the file lacks is refused as the flow is read, before the driver has anything to check.
#[test]
fn a_pause_reason_the_words_beside_the_flows_lack_is_refused_as_the_flow_is_read() {
    for key in [
        "failed",
        "no_model",
        "cache_miss_fault",
        "cache_miss_unknown",
        "between",
    ] {
        let dir = copied();
        without(dir.path(), "agents/waits.toml", &format!("{key} = "));
        let source = flow::read(&dir.path().join("engineer")).expect("the engineer's flow is read");
        let Err(refused) = flow::compile(&source, &has()) else {
            panic!("a flow whose waits file lacks `{key}` compiles");
        };
        let refused = format!("{refused:?}");
        assert!(refused.contains(&format!("missing field `{key}`")), "{refused}");
        assert!(refused.contains("waits.toml"), "{refused}");
    }
}

#[test]
fn a_flow_written_before_flows_were_laid_out_takes_the_words_beside_it_and_without_them_is_not_run() {
    let flow = "name = \"small\"\norder = [\"merge\"]\n[limits]\nruns = 1\nreturns = 1\ncalls = 1\n[blocks.go]\npeople = true\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"go\"]\n";
    let has = Has {
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    let source = |files: &[(String, String)]| flow::Source {
        flow: flow.to_string(),
        cells: [("merge".to_string(), merge.to_string())].into(),
        files: files.iter().cloned().collect(),
        ..Default::default()
    };
    let bare = flow::compile(&source(&[]), &has).expect("the flow compiles");
    assert_eq!(driver::faults(&bare).len(), 1, "{:?}", driver::faults(&bare));
    let words = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/agents/waits.toml")).unwrap();
    let beside = flow::compile(&source(&[(flow::waits_file(), words)]), &has).expect("the flow compiles");
    assert_eq!(driver::faults(&beside), Vec::<String>::new());
}
