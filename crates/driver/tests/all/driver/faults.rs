//! What the driver needs of a flow: each text it fills, given in the `writes` of the block it writes, so that nothing
//! it writes is empty, which the compiler checks against what the engine has ([`driver::texts`]), and the words beside
//! the flows. A flow that lacks one is not run, and the fault names the file that holds the block's words.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use decide::{BlockId, CellId, Decision, End, HaltId, Outsider, RunId};
use driver::DEPENDENCIES;
use engine::Refused;
use engine::remark::NoRemark;
use engine::spoken::NoOne;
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
            "conversation",
            DEPENDENCIES,
            "main",
            "start",
            "head",
            "test_times",
            "expected_files",
            "lot",
            "fork_runs",
            "test_runs",
            "tree",
        ]),
        texts: driver::texts(),
        cell_texts: driver::cell_texts(),
        turning_texts: driver::turning_texts(),
        values: driver::values(),
        acts: names(&["start", "check", "mergeable", "landable", "merge", "deliver"]),
        tools: names(&["fork", "query", "run_tests", "version", "conversation"]),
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

// A line's owner messages turn to the line, and give the header a message has while the work is paused and once the
// line replied, which its other agents' messages, which do not turn to it, need not: where the owner messages' file
// gives none for a paused work, each line's of them is refused, a fault on that file. Fails where the texts of a block
// that turns to its cells are not required, or are required of every block of the source.
#[test]
fn a_lines_owner_messages_that_give_no_header_for_a_paused_work_are_refused_with_a_fault_on_the_file_that_holds_them() {
    let dir = copied();
    without(dir.path(), "data/of_a_line/owner_messages.toml", "paused = ");
    let lacking = lacking(dir.path());
    let blocks = [
        "code_reviewer_owner_messages",
        "deep_researcher_owner_messages",
        "engineer_owner_messages",
        "plan_reviewer_owner_messages",
        "tester_owner_messages",
    ];
    assert_eq!(lacking.len(), blocks.len(), "{lacking:?}");
    for ((file, block, keys), expected) in lacking.iter().zip(blocks) {
        assert!(file.ends_with("data/of_a_line/owner_messages.toml"), "{file}");
        assert_eq!(block, expected);
        assert_eq!(keys, &["paused".to_string()]);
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
    for key in [
        "failed",
        "flagged",
        "no_model",
        "cache_miss_fault",
        "cache_miss_unknown",
    ] {
        let dir = copied();
        emptied(dir.path(), "agents/waits.toml", key);
        let faults = driver::faults(&engineer(dir.path()));
        assert_eq!(faults.len(), 1, "{key}: {faults:?}");
        assert!(faults[0].contains("../agents/waits.toml"), "{}", faults[0]);
        assert!(faults[0].ends_with(&format!("must give paused.{key}")), "{}", faults[0]);
    }
}

/// The keys of the table `table` of the file beside the flows, in the order written.
fn keys_of(text: &str, table: &str) -> Vec<String> {
    let head = format!("[{table}]");
    let mut keys = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.trim() == head;
        } else if inside
            && !line.starts_with('#')
            && let Some((key, _)) = line.split_once(" = ")
        {
            keys.push(key.trim().to_string());
        }
    }
    keys
}

/// The text of a file beside the flows with the key of the table emptied.
fn emptied_in(text: &str, table: &str, key: &str) -> String {
    let (head, begins) = (format!("[{table}]"), format!("{key} = "));
    let mut inside = false;
    let mut done = false;
    let lines: Vec<String> = (text.lines())
        .map(|line| {
            if line.starts_with('[') {
                inside = line.trim() == head;
            } else if inside && line.starts_with(&begins) {
                done = true;
                return format!("{key} = \"\"");
            }
            line.to_string()
        })
        .collect();
    assert!(done, "the file has a line {begins} in {head}");
    lines.join("\n")
}

// The words of why the engine paused a work for what it refused, and of what it adds as an observation for a work that
// had ended, are each a fault where their text is empty, and each is named alone: a pause with an empty reason would be
// shown as no reason. Every key of these tables is tried, as it is read from the file, so that a key added to the file
// and left out of the driver's list fails here. The flow is compiled once, with the file as it is; each emptied file is
// read into the flow's words as the compiler reads the file, by its shape alone, so that a key costs no compile of the
// whole flow.
#[test]
fn a_flow_kept_before_owner_wait_withdrawal_passes_the_driver_startup_checks() {
    let flows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut source = flow::read(&flows.join("engineer")).unwrap();
    let act = source.files.get_mut("../agents/tools/act.toml").unwrap();
    *act = act
        .lines()
        .filter(|line| !line.starts_with("withdraw_owner_wait = ") && !line.starts_with("owner_wait_reference = "))
        .map(|line| format!("{line}\n"))
        .collect();
    let waits = source.files.get_mut(&flow::waits_file()).unwrap();
    *waits = waits
        .lines()
        .filter(|line| {
            ![
                "owner_wait_changed",
                "cannot_withdraw_owner_wait",
                "cannot_release_owner_pause",
            ]
            .iter()
            .any(|key| line.starts_with(&format!("{key} = ")))
        })
        .map(|line| format!("{line}\n"))
        .collect();
    let compiled = flow::compile(&source, &has()).unwrap();
    assert_eq!(driver::faults(&compiled), Vec::<String>::new());
    flow::agents::keep_owner_wait_compatibility(&mut source).unwrap();
    let path = "../agents/compat/owner-wait.toml";
    let kept = flow::compile(&source, &has()).unwrap();
    assert!(kept.files.iter().any(|(file, _)| file == path));
    assert!(
        kept.waits
            .refused_why
            .owner_wait_texts()
            .iter()
            .all(|(_, text)| text.is_some())
    );
    source
        .files
        .get_mut(path)
        .unwrap()
        .push_str("unknown_word = \"typo\"\n");
    let refused = flow::compile(&source, &has()).unwrap_err();
    assert!(
        refused
            .iter()
            .any(|fault| fault.file == path && fault.field == "unknown_word"),
        "{refused:?}"
    );
}

#[test]
fn a_refusal_word_the_words_beside_the_flows_leave_empty_is_a_fault_naming_it_alone() {
    let tables = ["refused_from", "refused_why", "stray_todo", "stray_why", "observed"];
    let flows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let source = flow::read(&flows.join("engineer")).expect("the engineer's flow is read");
    let waits = source.files[&flow::waits_file()].clone();
    let whole = flow::compile(&source, &has()).expect("the engineer's flow compiles");
    assert_eq!(
        driver::faults(&whole),
        Vec::<String>::new(),
        "the flow as it is has a fault"
    );
    let mut each: Vec<(&str, Vec<String>)> =
        vec![("paused", ["refused", "unsaved", "stray"].map(String::from).to_vec())];
    each.extend(tables.map(|table| (table, keys_of(&waits, table))));
    let mut tried = 0;
    for (table, keys) in each {
        assert!(!keys.is_empty(), "the table {table} has keys");
        for key in keys {
            let mut compiled = whole.clone();
            compiled.waits = toml::from_str(&emptied_in(&waits, table, &key)).expect("the emptied words are read");
            let faults = driver::faults(&compiled);
            assert_eq!(faults.len(), 1, "{table}.{key}: {faults:?}");
            assert!(faults[0].contains("../agents/waits.toml"), "{}", faults[0]);
            assert!(
                faults[0].ends_with(&format!("must give {table}.{key}")),
                "{}",
                faults[0]
            );
            tried += 1;
        }
    }
    assert!(tried > 40, "{tried} words tried");
}

// What begins a work is written with no value: a flow whose block of the source `start` is a choice would refuse every
// start, and is a fault that names the block.
#[test]
fn a_start_block_that_is_a_choice_is_a_fault_naming_it() {
    let faults = driver::faults(&super::choosing());
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(
        faults[0].contains("the block start (from start) is a choice"),
        "{}",
        faults[0]
    );
    assert!(faults[0].contains("written with no value"), "{}", faults[0]);
}

// What tells that a line's session begins is written with no value: a flow whose block of the source `session` is a
// choice would refuse every step of a work as its line begins a new session, and is a fault that names the block.
#[test]
fn a_session_block_that_is_a_choice_is_a_fault_naming_it() {
    let words: String = (driver::SESSION_WORDS.iter())
        .map(|word| format!("{word} = \"{word}\"\n"))
        .collect();
    let session = format!(
        "values = [\"new\", \"old\"]\nfrom = \"{}\"\n[writes]\n{words}",
        driver::SESSION
    );
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        ("blocks/session.toml", session.as_str()),
    ];
    let write = "title = \"Write\"\nkind = \"agent\"\neffort = \"high\"\nline = \"main\"\ntask = \"Write.\"\n\
                 watches = [\"session\"]\noutputs = [\"text\"]\n[kinds]\nsession = \"latest\"\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
    let source = flow::Source {
        flow: "name = \"choosing\"\norder = [\"write\", \"merge\"]\n[limits]\nruns = 2\nreturns = 2\ncalls = 3\nleaves = 3\n"
            .to_string(),
        cells: test_support::texts(&[("write", write), ("merge", merge)]),
        files: super::beside_with(&parts),
    };
    let has = Has {
        sources: [driver::SESSION.to_string()].into(),
        texts: driver::texts(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    let choosing = flow::compile(&source, &has).expect("the definition compiles");
    let faults = driver::faults(&choosing);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(
        faults[0].contains("the block session (from session) is a choice"),
        "{}",
        faults[0]
    );
    assert!(faults[0].contains("written with no value"), "{}", faults[0]);
}

// A key the file lacks is refused as the flow is read, before the driver has anything to check.
#[test]
fn a_pause_reason_the_words_beside_the_flows_lack_is_refused_as_the_flow_is_read() {
    for key in [
        "failed",
        "flagged",
        "no_model",
        "refused",
        "unsaved",
        "stray",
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
fn a_flow_takes_the_words_beside_it_and_without_them_is_not_run() {
    let flow = "name = \"small\"\norder = [\"merge\"]\n[limits]\nruns = 1\nreturns = 1\ncalls = 1\nleaves = 3\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"go\"]\n";
    let has = Has {
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    let source = |files: &[(String, String)]| flow::Source {
        flow: flow.to_string(),
        cells: [("merge".to_string(), merge.to_string())].into(),
        files: files
            .iter()
            .cloned()
            .chain([("blocks/go.toml".to_string(), "from = \"owner\"\n".to_string())])
            .collect(),
    };
    let bare = flow::compile(&source(&[]), &has).expect("the flow compiles");
    assert_eq!(driver::faults(&bare).len(), 1, "{:?}", driver::faults(&bare));
    let words = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/agents/waits.toml")).unwrap();
    let beside = flow::compile(&source(&[(flow::waits_file(), words)]), &has).expect("the flow compiles");
    assert_eq!(driver::faults(&beside), Vec::<String>::new());
}

// A refusal is told by one clause, the flow's: what a person is told whose request the work refused, on the owner's page
// and in the command line, and the reason of the pause of a work that refused what a carrier gave, are filled from the
// same words. Every refusal, each reason no cell takes the owner's words and each reason a remark is not taken, has a
// clause of the repository's own words that says what it is about, that has no place left unfilled, and that no other
// has the words of. The reasons that name a line, a cell or a question the flow or the work lacks are said as the
// refusals of the same cause are.
#[test]
fn each_refusal_is_told_by_a_clause_of_the_repository_s_words_that_says_what_it_is_about_and_no_two_are_alike() {
    let read = copied();
    let flow = engineer(read.path());
    let (code, cell, line, question) = (
        BlockId::from("code"),
        CellId::from("R9"),
        "planner".to_string(),
        "check".to_string(),
    );
    let no_one = |why| Refused::NoOneSpokenTo(why);
    let no_remark = |why| Refused::NoRemark(why);
    let cases: Vec<(Refused, &[&str])> = vec![
        (Refused::NoSuchBlock(code.clone()), &["no block `code`"]),
        (
            Refused::NotTheirs {
                block: code.clone(),
                by: Outsider::Person,
            },
            &["people do not write", "`code`"],
        ),
        (
            Refused::NotTheirs {
                block: code.clone(),
                by: Outsider::Outside,
            },
            &["nothing outside the work writes", "`code`"],
        ),
        (
            Refused::NoValue { block: code.clone() },
            &["`code` is a choice", "no value"],
        ),
        (
            Refused::NotAValue {
                block: code.clone(),
                value: "maybe".to_string(),
            },
            &["`maybe`", "`code`"],
        ),
        (Refused::NotAChoice { block: code.clone() }, &["`code` is no choice"]),
        (Refused::NoSuchCell(cell.clone()), &["no cell `R9`"]),
        (
            Refused::NotAtItsLimit(cell.clone()),
            &["`R9` is not at its limit", "waits at it for the owner"],
        ),
        (Refused::NotAtExchange, &["not waiting for this exchange"]),
        (Refused::CannotReleaseExchange, &["only the owner or overseer"]),
        (Refused::NoRoundUnderWay(RunId(3)), &["run 3", "under way"]),
        (
            Refused::NoSuchRound {
                run: RunId(3),
                round: 5,
            },
            &["run 3 has no round 5"],
        ),
        (Refused::NoSuchHalt(HaltId(8)), &["no halt 8"]),
        (Refused::AlreadyDone(HaltId(8)), &["halt 8 has its result already"]),
        (Refused::NoSuchLine(line.clone()), &["line `planner`"]),
        (Refused::NotToRelease, &["has not ended"]),
        (Refused::NoSuchQuestion(question.clone()), &["no question `check`"]),
        (
            Refused::NoSuchVersion {
                question: question.clone(),
                version: 3,
            },
            &["`check`", "no version 3"],
        ),
        (
            Refused::NotAnOption {
                question: question.clone(),
                option: 4,
            },
            &["`check`", "no option 4"],
        ),
        (Refused::NoSuchPlace { upto: 9 }, &["place 9", "cleared"]),
        (Refused::SameRole, &["different role"]),
        (Refused::SaysNothing, &["says nothing"]),
        (
            Refused::ReadTooFar { after: 4, latest: 2 },
            &["up to message 4", "holds 2"],
        ),
        (Refused::NotCancelled, &["not cancelled", "no cancel to reopen"]),
        (
            Refused::AlreadyStopped,
            &["stopped already", "merge outside the engine"],
        ),
        (Refused::NotInstalled, &["not installed"]),
        (Refused::NotPaused, &["not paused", "changes nothing"]),
        (
            Refused::HasEnded(End::Cancelled),
            &["cancelled", "reopening it pauses it again"],
        ),
        (Refused::HasEnded(End::Merged), &["has merged", "no cell reads"]),
        (
            Refused::NotTheLatest {
                question: question.clone(),
                version: 1,
                latest: Some(2),
            },
            &["version 1 of the question `check`", "latest, which is version 2"],
        ),
        (
            Refused::NotTheLatest {
                question: question.clone(),
                version: 1,
                latest: None,
            },
            &["version 1 of the question `check`", "withdrawn"],
        ),
        (
            Refused::AlreadyAnswered {
                question: question.clone(),
                option: 2,
            },
            &["question `check`", "option 2 already"],
        ),
        (
            Refused::RunLacks {
                run: RunId(2),
                what: "its start",
            },
            &["run 2", "lack its start", "cannot be carried on"],
        ),
        (
            Refused::WithoutEnd(Decision::Ended(End::Merged)),
            &["without end", "Ended(Merged)"],
        ),
        (no_remark(NoRemark::Ended), &["has ended", "no question of it waits"]),
        (no_remark(NoRemark::Empty), &["remark says nothing"]),
        (
            no_remark(NoRemark::Withdrawn(question.clone())),
            &["question `check` was withdrawn", "takes no remark"],
        ),
        (
            no_remark(NoRemark::NotTheLatest {
                question: question.clone(),
                version: 1,
                latest: Some(2),
            }),
            &[
                "version 1 of the question `check`",
                "which is version 2",
                "remark on that",
            ],
        ),
        (
            no_remark(NoRemark::NotTheLatest {
                question: question.clone(),
                version: 1,
                latest: None,
            }),
            &[
                "version 1 of the question `check`",
                "no version of its cell's questions",
            ],
        ),
        (
            no_remark(NoRemark::Answered {
                question: question.clone(),
                option: 2,
            }),
            &["question `check` is answered already", "option 2", "takes no remark"],
        ),
        (no_one(NoOne::Ended), &["has ended"]),
        (no_one(NoOne::Ending), &["work is ending", "cannot take messages"]),
        (
            no_one(NoOne::MergeInDoubt),
            &["merge request", "landed", "cannot take messages"],
        ),
        (
            no_one(NoOne::NotReady(line.clone())),
            &["`planner`", "has not started", "take messages"],
        ),
        (
            no_one(NoOne::NoneOfTheLine(line.clone())),
            &["`planner`", "takes the owner's messages"],
        ),
        (
            no_one(NoOne::NotSpokenTo(cell.clone())),
            &["`R9`", "takes no messages of the owner's"],
        ),
        (no_one(NoOne::Skipped(cell.clone())), &["`R9`", "does not apply"]),
    ];
    let mut all = BTreeSet::new();
    for (refused, parts) in &cases {
        let words = driver::refused_clause(&flow.waits, refused);
        for part in *parts {
            assert!(
                words.contains(part),
                "{refused:?} is said {words:?}, which lacks {part:?}"
            );
        }
        assert!(
            !words.contains(['{', '}']),
            "{refused:?} is said {words:?}, which has a place left unfilled"
        );
        all.insert(words);
    }
    assert_eq!(all.len(), cases.len(), "two refusals are said alike: {all:?}");
    // A line or a cell the flow lacks is refused as the flow lacks it, whether it was named to a work or to its words.
    for (named, refused) in [
        (no_one(NoOne::NoSuchLine(line.clone())), Refused::NoSuchLine(line)),
        (no_one(NoOne::NoSuchCell(cell.clone())), Refused::NoSuchCell(cell)),
        (
            no_remark(NoRemark::NoSuchQuestion(question.clone())),
            Refused::NoSuchQuestion(question),
        ),
    ] {
        assert_eq!(
            driver::refused_clause(&flow.waits, &named),
            driver::refused_clause(&flow.waits, &refused)
        );
    }
}
