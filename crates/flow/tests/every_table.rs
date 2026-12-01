//! A key that no shape has is named wherever it stands in a file the engine reads, not only where a test happened to
//! plant one. Every table of every file of the repository's own flow (`flow/engineer`), of the files beside the flows
//! (`flow/agents`) and of its own declaration (`wf-agents.toml`) is given one key that no file has, one table at a time,
//! and each must be refused with that key named exactly once.
//!
//! Reference: before the one reader, every shape refused an unknown key by `deny_unknown_fields`, so the tables that
//! took a planted key in were exactly the tables that hold free-form data; the list below was taken by running this on
//! the code before the change (the same list there). A table that takes the key in now and did not then is a shape the
//! change left without its refusal; one that took it then and does not now is a refusal the change added.

#[macro_use]
extern crate test_support;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use flow::agents::{self, Declaration};
use flow::{Has, Source};

const PLANTED: &str = "zz_planted";

/// A table of a file, by the keys and the numbers of array elements that lead to it.
type Place = Vec<String>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

fn has() -> Has {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    Has {
        sources: names(&[
            "answer",
            "asked",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "head",
            "test_times",
            "test_runs",
            "tree",
            "words",
        ]),
        acts: names(&["start", "check", "mergeable", "merge", "deliver"]),
        tools: names(&["query", "run_tests"]),
        ..Default::default()
    }
}

/// Each table in this value, by its place, the one at the top first.
fn tables(value: &toml::Value, at: &mut Place, into: &mut Vec<Place>) {
    match value {
        toml::Value::Table(table) => {
            into.push(at.clone());
            for (key, inner) in table {
                at.push(key.clone());
                tables(inner, at, into);
                at.pop();
            }
        }
        toml::Value::Array(items) => {
            for (n, inner) in items.iter().enumerate() {
                at.push(n.to_string());
                tables(inner, at, into);
                at.pop();
            }
        }
        _ => {}
    }
}

/// The text of the file with the planted key in the table at this place.
fn planted(text: &str, place: &Place) -> String {
    let mut value = toml::Value::Table(toml::from_str(text).expect("the file is TOML"));
    let mut table = &mut value;
    for step in place {
        table = match table {
            toml::Value::Table(inner) => inner.get_mut(step).expect("the key is there"),
            toml::Value::Array(items) => &mut items[step.parse::<usize>().expect("a number")],
            _ => unreachable!("a place leads through tables and arrays"),
        };
    }
    let toml::Value::Table(inner) = table else {
        unreachable!("a place ends at a table")
    };
    inner.insert(PLANTED.to_string(), toml::Value::Integer(1));
    toml::to_string(&value).expect("the table is written")
}

fn places_of(text: &str) -> Vec<Place> {
    let value = toml::Value::Table(toml::from_str(text).expect("the file is TOML"));
    let mut into = Vec::new();
    tables(&value, &mut Vec::new(), &mut into);
    into
}

/// What is said of the planted key: how many times it is named by a separate fault or line, or none.
fn named(said: &[String]) -> usize {
    said.iter()
        .filter(|line| line.contains(&format!("unknown field `{PLANTED}`")))
        .count()
}

/// The tables of a file that take the planted key in, or name it other than once, as `file: place`.
type Missed = BTreeSet<String>;

fn label(file: &str, place: &Place) -> String {
    format!("{file}: {}", place.join("."))
}

fn flow_files(source: &Source) -> Vec<(String, String)> {
    let mut files = vec![("flow.toml".to_string(), source.flow.clone())];
    files.extend(
        source
            .cells
            .iter()
            .map(|(id, text)| (format!("cells/{id}.toml"), text.clone())),
    );
    files.extend(
        source
            .files
            .iter()
            .filter(|(path, _)| path.ends_with(".toml"))
            .map(|(p, t)| (p.clone(), t.clone())),
    );
    files
}

fn with_file(source: &Source, file: &str, text: String) -> Source {
    let mut source = source.clone();
    if file == "flow.toml" {
        source.flow = text;
    } else if let Some(id) = file.strip_prefix("cells/").and_then(|f| f.strip_suffix(".toml")) {
        source.cells.insert(id.to_string(), text);
    } else {
        source.files.insert(file.to_string(), text);
    }
    source
}

/// What the compile says of the flow in the repository with the key planted in each table of each file of it.
fn missed_in_the_flow() -> Missed {
    let source = flow::read(&root().join("engineer")).expect("the engineer's flow is read");
    flow::compile(&source, &has()).expect("the engineer's flow compiles as it is");
    let mut missed = Missed::new();
    for (file, text) in flow_files(&source) {
        for place in places_of(&text) {
            let changed = with_file(&source, &file, planted(&text, &place));
            let said: Vec<String> = match flow::compile(&changed, &has()) {
                Ok(_) => Vec::new(),
                Err(faults) => faults.iter().map(|f| format!("{f:?}")).collect(),
            };
            if named(&said) != 1 {
                missed.insert(format!("{} ({} lines name it)", label(&file, &place), named(&said)));
            }
        }
    }
    missed
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a directory");
    for entry in fs::read_dir(from).expect("the directory reads") {
        let path = entry.expect("an entry").path();
        let target = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            fs::copy(&path, &target).expect("a file is copied");
        }
    }
}

fn tomls(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("the directory reads") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            tomls(&path, into);
        } else if path.extension().is_some_and(|e| e == "toml") {
            into.push(path);
        }
    }
}

/// What the read of the files beside the flows says with the key planted in each table of each file.
fn missed_beside_the_flows() -> Missed {
    let scratch = std::env::temp_dir().join(format!("every-table-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    copy_tree(&root().join("agents"), &scratch.join("agents"));
    // The rules file sits beside `agents/`, named by the reader.
    for entry in fs::read_dir(root()).expect("the flows read") {
        let path = entry.expect("an entry").path();
        if path.is_file() {
            fs::copy(&path, scratch.join(path.file_name().expect("a name"))).expect("a file is copied");
        }
    }
    agents::read(&scratch).expect("the files beside the flows read as they are");
    let mut files = Vec::new();
    tomls(&scratch.join("agents"), &mut files);
    let mut missed = Missed::new();
    for file in files {
        let original = fs::read_to_string(&file).expect("the file reads");
        let name = file.strip_prefix(&scratch).expect("inside").display().to_string();
        for place in places_of(&original) {
            fs::write(&file, planted(&original, &place)).expect("the file is written");
            let said = match agents::read(&scratch) {
                Ok(_) => Vec::new(),
                Err(text) => text.split("; ").map(str::to_string).collect(),
            };
            if named(&said) != 1 {
                missed.insert(format!("{} ({} lines name it)", label(&name, &place), named(&said)));
            }
        }
        fs::write(&file, original).expect("the file is put back");
    }
    fs::remove_dir_all(&scratch).expect("the scratch directory goes");
    missed
}

/// What the read of the repository's declaration says with the key planted in each of its tables.
fn missed_in_the_declaration() -> Missed {
    let beside = agents::read(&root()).expect("the files beside the flows are read");
    let text = fs::read_to_string(root().join("../wf-agents.toml")).expect("the declaration reads");
    Declaration::read(&text, "wf-agents.toml", &beside).expect("the declaration reads as it is");
    let mut missed = Missed::new();
    for place in places_of(&text) {
        let said = match Declaration::read(&planted(&text, &place), "wf-agents.toml", &beside) {
            Ok(_) => Vec::new(),
            Err(text) => text.split("; ").map(str::to_string).collect(),
        };
        if named(&said) != 1 {
            missed.insert(format!(
                "{} ({} lines name it)",
                label("wf-agents.toml", &place),
                named(&said)
            ));
        }
    }
    missed
}

#[test]
fn an_unknown_key_in_any_table_of_the_flows_files_is_named_once() {
    let missed = missed_in_the_flow();
    let missed: Vec<&str> = missed.iter().map(String::as_str).collect();
    assert!(missed == EXPECTED_FLOW, "{missed:#?}");
}

#[test]
fn an_unknown_key_in_any_table_beside_the_flows_is_named_once() {
    let missed = missed_beside_the_flows();
    let missed: Vec<&str> = missed.iter().map(String::as_str).collect();
    assert!(missed == EXPECTED_BESIDE, "{missed:#?}");
}

#[test]
fn an_unknown_key_in_any_table_of_the_declaration_is_named_once() {
    let missed = missed_in_the_declaration();
    let missed: Vec<&str> = missed.iter().map(String::as_str).collect();
    assert!(missed == EXPECTED_DECLARATION, "{missed:#?}");
}

const EXPECTED_FLOW: &[&str] = &[];
const EXPECTED_BESIDE: &[&str] = &[];
const EXPECTED_DECLARATION: &[&str] = &[];
