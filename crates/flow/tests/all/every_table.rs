//! A key that no shape has is named wherever it stands in a file the engine reads, not only where a test happened to
//! plant one. Every table of every file of the repository's own flow (`flow/engineer`), of the files beside the flows
//! (`flow/agents`) and of its own declaration (`wf-agents.toml`) is given one key that no file has, one table at a time,
//! and each must be refused with that key named exactly once.
//!
//! Reference: before the one reader, every shape refused an unknown key by `deny_unknown_fields`, so the tables that
//! took a planted key in were exactly the tables that hold free-form data; the list below was taken by running this on
//! the code before the change (the same list there). A table that takes the key in now and did not then is a shape the
//! change left without its refusal; one that took it then and does not now is a refusal the change added.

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
            "expected_files",
            "lot",
            "fork_runs",
            "test_runs",
            "tree",
            "words",
        ]),
        acts: names(&["start", "check", "mergeable", "landable", "merge", "deliver"]),
        tools: names(&["fork", "query", "run_tests", "version"]),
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
            // A flow's files hold every file beside the flows too (`../agents/`), kept with its version; the compile
            // shapes only the rules, the waits, the engine's own questions and the design tree's rules of them, and of
            // an act's file reads only whether the act ends a work. The others, and the tree's rules, which that read
            // shapes as the compile does, are shaped by the read of the files beside the flows, which
            // `missed_beside_the_flows` plants a key in.
            .filter(|(path, _)| {
                !path.starts_with("../agents/")
                    || path.as_str() == flow::rules_file()
                    || path.as_str() == flow::waits_file()
                    || path.as_str() == flow::asks_file()
            })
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

/// A table of the declaration, with the name of a measurement written as `<name>`: every measurement has the same
/// tables, so a measurement the declaration gains is not another table to list.
fn declared(place: &Place) -> Place {
    let mut place = place.clone();
    if place.len() > 2 && place[0] == "ci" && place[1] == "measure" {
        place[2] = "<name>".to_string();
    }
    place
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
                label("wf-agents.toml", &declared(&place)),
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

// The tables in which a block's file gives the owner's page its words (`[page]`, `[page.written]`) refuse an unknown key
// as every shape does. The engineer's flow, which the test above plants keys in, has no such table, so the key is
// planted in the architect's block of its draft, which has both. Fails where either table takes an unknown key in, or
// names it other than once.
#[test]
fn an_unknown_key_in_the_tables_of_a_blocks_words_for_the_page_is_named_once() {
    let source = flow::read(&root().join("architect")).expect("the architect's flow is read");
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    let has = Has {
        sources: names(&[
            "answer",
            "answering",
            "architects",
            "happened",
            "owner_waits",
            "main",
            "session",
            "start",
            "talks",
            "tree",
            "words",
        ]),
        acts: names(&["place", "adopt"]),
        tools: names(&["act", "look", "query", "version"]),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the architect's flow compiles as it is");
    let file = "blocks/policy_draft.toml";
    let text = &source.files[file];
    let mut missed = Missed::new();
    for place in [
        vec!["page".to_string()],
        vec!["page".to_string(), "written".to_string()],
    ] {
        let said: Vec<String> = match flow::compile(&with_file(&source, file, planted(text, &place)), &has) {
            Ok(_) => Vec::new(),
            Err(faults) => faults.iter().map(|f| format!("{f:?}")).collect(),
        };
        if named(&said) != 1 {
            missed.insert(format!("{} ({} lines name it)", label(file, &place), named(&said)));
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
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

// Each is a table whose keys are names the file gives (a block, a cell kind, a wait) or a free-form schema, where a
// planted key is a name or data and not an unknown field; the same tables took the key in before the change, which
// besides took it in silently in each `task` of a cell and each part of `session.toml` (untagged choices that
// `deny_unknown_fields` cannot see into).
const EXPECTED_FLOW: &[&str] = &[
    "../agents/rules/rules.toml:  (0 lines name it)",
    "../data/answering.toml: writes (0 lines name it)",
    "../data/architects.toml: writes (0 lines name it)",
    "../data/asked.toml: writes (0 lines name it)",
    "../data/dependencies.toml: writes (0 lines name it)",
    "../data/expected_files.toml: writes (0 lines name it)",
    "../data/fork_runs.toml: writes (0 lines name it)",
    "../data/happened.toml: writes (0 lines name it)",
    "../data/lot.toml: writes (0 lines name it)",
    "../data/main.toml: writes (0 lines name it)",
    "../data/of_a_cell/handed_in.toml: writes (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0 (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.ask (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.name (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.options (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.options.items (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.options.items.properties (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.options.items.properties.does (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.options.items.properties.follows (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.recommends (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.0.properties.waits (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.1 (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.1.properties (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.1.properties.name (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.1.properties.withdrawn (0 lines name it)",
    "../data/of_a_cell/questions.toml: writes (0 lines name it)",
    "../data/of_a_cell/words.toml: writes (0 lines name it)",
    "../data/owner_waits.toml: writes (0 lines name it)",
    "../data/session.toml: writes (0 lines name it)",
    "../data/start.toml: writes (0 lines name it)",
    "../data/talks.toml: writes (0 lines name it)",
    "../data/test_runs.toml: writes (0 lines name it)",
    "../data/test_times.toml: writes (0 lines name it)",
    "blocks/plan/deep_needed.toml: with_nothing_but (0 lines name it)",
    "cells/D1.toml: do (0 lines name it)",
    "cells/D1.toml: kinds (0 lines name it)",
    "cells/D1.toml: when (0 lines name it)",
    "cells/D2.toml: do (0 lines name it)",
    "cells/D2.toml: kinds (0 lines name it)",
    "cells/D2.toml: when (0 lines name it)",
    "cells/I1.toml: do (0 lines name it)",
    "cells/I1.toml: kinds (0 lines name it)",
    "cells/I2.toml: requires (0 lines name it)",
    "cells/M1.toml: requires (0 lines name it)",
    "cells/M2.toml: requires (0 lines name it)",
    "cells/M3.toml: requires (0 lines name it)",
    "cells/P1.toml: do (0 lines name it)",
    "cells/P1.toml: kinds (0 lines name it)",
    "cells/P2.toml: do (0 lines name it)",
    "cells/P2.toml: kinds (0 lines name it)",
    "cells/Q1.toml: do (0 lines name it)",
    "cells/Q1.toml: kinds (0 lines name it)",
    "cells/Q1.toml: requires (0 lines name it)",
    "cells/Q1.toml: when (0 lines name it)",
    "cells/Q2.toml: do (0 lines name it)",
    "cells/Q2.toml: kinds (0 lines name it)",
    "cells/Q2.toml: requires (0 lines name it)",
    "cells/Q2.toml: when (0 lines name it)",
    "cells/R0.toml: do (0 lines name it)",
    "cells/R0.toml: kinds (0 lines name it)",
    "cells/R1.toml: do (0 lines name it)",
    "cells/R1.toml: kinds (0 lines name it)",
    "cells/R1.toml: when (0 lines name it)",
    "cells/R2.toml: do (0 lines name it)",
    "cells/R2.toml: kinds (0 lines name it)",
    "cells/R2.toml: when (0 lines name it)",
    "cells/S1.toml: requires (0 lines name it)",
    "cells/T1.toml: do (0 lines name it)",
    "cells/T1.toml: kinds (0 lines name it)",
    "cells/T2.toml: do (0 lines name it)",
    "cells/T2.toml: kinds (0 lines name it)",
    "cells/T3.toml: do (0 lines name it)",
    "cells/T3.toml: kinds (0 lines name it)",
    "cells/T4.toml: do (0 lines name it)",
    "cells/T4.toml: kinds (0 lines name it)",
    "cells/T4.toml: when (0 lines name it)",
    "flow.toml: earlier_ids.0.ids (0 lines name it)",
    "flow.toml: every_agent.kinds (0 lines name it)",
    "flow.toml: groups (0 lines name it)",
];

const EXPECTED_BESIDE: &[&str] = &[
    "agents/acts/mergeable.toml:  (0 lines name it)",
    "agents/refused.toml: environment (0 lines name it)",
    "agents/return/fields/dealt_with.toml: shape (0 lines name it)",
    "agents/return/fields/dealt_with.toml: shape.items (0 lines name it)",
    "agents/return/fields/expected_changes.toml: shape (0 lines name it)",
    "agents/return/fields/expected_changes.toml: shape.additionalProperties (0 lines name it)",
    "agents/return/fields/meaning_unchanged.toml: shape (0 lines name it)",
    "agents/return/fields/meaning_unchanged.toml: shape.items (0 lines name it)",
    "agents/return/fields/observations.toml: shape (0 lines name it)",
    "agents/return/fields/observations.toml: shape.items (0 lines name it)",
    "agents/return/fields/outputs.toml: shape (0 lines name it)",
    "agents/return/fields/protected_changes.toml: shape (0 lines name it)",
    "agents/return/fields/protected_changes.toml: shape.additionalProperties (0 lines name it)",
    "agents/rules/rules.toml:  (0 lines name it)",
    "agents/tools/act.toml: request (0 lines name it)",
    "agents/tools/act.toml: request.properties (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.add (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.after (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.answer (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.as (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.cancel (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.change (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.close_pull (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.comment (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.continues (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.continues.properties (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.continues.properties.branch (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.continues.properties.pull (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.delete (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.depends_on (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.depends_on.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.engine (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.flow (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.follow (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.go_on (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.level (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.main (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.merged_outside (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.no_longer_depends_on (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.no_longer_depends_on.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.observations (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.observations.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.observe (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.option (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.pause (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.question (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.remark (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.reopen (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.resume (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.tags (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.tags.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.take_into (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.talk (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.tell (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.text (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.title (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.under (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.under.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.untags (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.untags.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.until (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.version (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.wait (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.waits_for (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.waits_for.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.write (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.write.additionalProperties (0 lines name it)",
    "agents/tools/act.toml: request.properties.why (0 lines name it)",
    "agents/tools/act.toml: texts (0 lines name it)",
    "agents/tools/fork.toml: request (0 lines name it)",
    "agents/tools/fork.toml: request.properties (0 lines name it)",
    "agents/tools/fork.toml: request.properties.into (0 lines name it)",
    "agents/tools/fork.toml: request.properties.question (0 lines name it)",
    "agents/tools/fork.toml: request.properties.round (0 lines name it)",
    "agents/tools/fork.toml: request.properties.run (0 lines name it)",
    "agents/tools/fork.toml: request.properties.work (0 lines name it)",
    "agents/tools/fork.toml: texts (0 lines name it)",
    "agents/tools/look.toml: request (0 lines name it)",
    "agents/tools/look.toml: request.items (0 lines name it)",
    "agents/tools/look.toml: request.items.properties (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.after (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.before (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.block (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.ended (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.from (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.item (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.items (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.main (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.observations (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.oldest (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.owner (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.part (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.project (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.pulls (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.recent (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.search (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.startable (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.tag (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.text (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.to (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.version (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.wait (0 lines name it)",
    "agents/tools/look.toml: texts (0 lines name it)",
    "agents/tools/query.toml: request (0 lines name it)",
    "agents/tools/query.toml: request.properties (0 lines name it)",
    "agents/tools/query.toml: request.properties.sql (0 lines name it)",
    "agents/tools/query.toml: texts (0 lines name it)",
    "agents/tools/run_tests.toml: places (0 lines name it)",
    "agents/tools/run_tests.toml: places.measure (0 lines name it)",
    "agents/tools/run_tests.toml: places.named_checks (0 lines name it)",
    "agents/tools/run_tests.toml: request (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.checks (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.checks.items (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.commit (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.lock (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.measure (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.measure.items (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.measure.items.properties (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.measure.items.properties.inputs (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.measure.items.properties.inputs.additionalProperties (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.measure.items.properties.name (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.measure.items.properties.resolution (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.measure.items.properties.resolution.additionalProperties (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.tests (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.tests.items (0 lines name it)",
    "agents/tools/version.toml: request (0 lines name it)",
    "agents/tools/version.toml: request.properties (0 lines name it)",
    "agents/tools/version.toml: request.properties.block (0 lines name it)",
    "agents/tools/version.toml: request.properties.version (0 lines name it)",
    "agents/tools/version.toml: texts (0 lines name it)",
    "agents/waits.toml:  (0 lines name it)",
    "agents/waits.toml: abandoned (0 lines name it)",
    "agents/waits.toml: observed (0 lines name it)",
    "agents/waits.toml: owner (0 lines name it)",
    "agents/waits.toml: paused (0 lines name it)",
    "agents/waits.toml: refused_from (0 lines name it)",
    "agents/waits.toml: refused_why (0 lines name it)",
    "agents/waits.toml: stalled (0 lines name it)",
    "agents/waits.toml: stray_todo (0 lines name it)",
    "agents/waits.toml: stray_why (0 lines name it)",
];

// Each is a table whose keys are names the declaration gives, so that a planted key is a name and not an unknown field:
// the measurements (`ci.measure`) and the inputs, metrics and resolutions of each (a resolution's key that is no metric
// is refused as none of metrics), the project's files, its settings (`project`), its environment variables, and the
// words said of a change to each protected path (`protected.say`).
const EXPECTED_DECLARATION: &[&str] = &[
    "wf-agents.toml: ci.measure (0 lines name it)",
    "wf-agents.toml: ci.measure.<name>.inputs (0 lines name it)",
    "wf-agents.toml: ci.measure.<name>.metrics (0 lines name it)",
    "wf-agents.toml: ci.measure.<name>.resolution (0 lines name it)",
    "wf-agents.toml: environment (0 lines name it)",
    "wf-agents.toml: files (0 lines name it)",
    "wf-agents.toml: project (0 lines name it)",
    "wf-agents.toml: protected.say (0 lines name it)",
];
