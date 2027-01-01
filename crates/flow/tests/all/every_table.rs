//! A key that no shape has is named wherever it stands in a file the engine reads, not only where a test happened to
//! plant one. Every table of every file of the repository's own flow (`flow/engineer`), of the files beside the flows
//! (`flow/agents`) and of its own declaration (`wf-agents.toml`) is given one key that no file has, and each must be
//! refused with that key named exactly once.
//!
//! The tables of the flow's files and of the files beside the flows are given a key of its own each and read together,
//! not one read for each table: a read that says only the planted keys judges every table of it. A key is planted with a
//! text for its value, which a table of free-form texts takes in as it takes its own. A read that says anything else has
//! a table whose key the read refuses for another reason, as a tool's file refuses a text the engine does not say, which
//! makes the file's read fail where it stands, so the tables of that read are read again in halves, each half with the
//! keys of its tables alone, until every table is judged; a table read alone is judged as it would be if planted by
//! itself.
//!
//! The declaration is read once for each table, as a read of it is the cost of a small file.
//!
//! Reference: before the one reader, every shape refused an unknown key by `deny_unknown_fields`, so the tables that
//! took a planted key in were exactly the tables that hold free-form data; the list below was taken by running this on
//! the code before the change (the same list there). A table that takes the key in now and did not then is a shape the
//! change left without its refusal; one that took it then and does not now is a refusal the change added.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use flow::agents::{self, Declaration};
use flow::{Has, Source};

const PLANTED: &str = "zz_planted";

/// The start of what is said of any planted key that no shape has, whichever of the keys of a read it is.
const UNKNOWN: &str = "unknown field `zz_planted";

/// A table of a file, by the keys and the numbers of array elements that lead to it.
type Place = Vec<String>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

fn has() -> Has {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    Has {
        sources: names(&[
            "completion_hold",
            "reach_declaration",
            "answer",
            "asked",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "running",
            "head",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
            "conversation",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "deliver",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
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

/// The text of the file with each key planted in the table at its place.
fn planted_in(text: &str, planting: &[(&Place, String)]) -> String {
    let mut value = toml::Value::Table(toml::from_str(text).expect("the file is TOML"));
    for (place, key) in planting {
        let mut table = &mut value;
        for step in place.iter() {
            table = match table {
                toml::Value::Table(inner) => inner.get_mut(step).expect("the key is there"),
                toml::Value::Array(items) => &mut items[step.parse::<usize>().expect("a number")],
                _ => unreachable!("a place leads through tables and arrays"),
            };
        }
        let toml::Value::Table(inner) = table else {
            unreachable!("a place ends at a table")
        };
        inner.insert(key.clone(), toml::Value::String("1".to_string()));
    }
    toml::to_string(&value).expect("the table is written")
}

/// The text of the file with the planted key in the table at this place.
fn planted(text: &str, place: &Place) -> String {
    planted_in(text, &[(place, PLANTED.to_string())])
}

fn places_of(text: &str) -> Vec<Place> {
    let value = toml::Value::Table(toml::from_str(text).expect("the file is TOML"));
    let mut into = Vec::new();
    tables(&value, &mut Vec::new(), &mut into);
    into
}

/// What is said of a key: how many times it is named by a separate fault or line, or none.
fn lines_naming(said: &[String], key: &str) -> usize {
    said.iter()
        .filter(|line| line.contains(&format!("unknown field `{key}`")))
        .count()
}

/// What is said of the planted key: how many times it is named by a separate fault or line, or none.
fn named(said: &[String]) -> usize {
    lines_naming(said, PLANTED)
}

/// The key planted as the `n`th table of a read of many: no two tables of one read are given the same, so that what is
/// said of a key is said of its table alone.
fn key_of(n: usize) -> String {
    format!("{PLANTED}_{n}")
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

/// The source with the text of this file in place of its own.
fn set_file(source: &mut Source, file: &str, text: String) {
    if file == "flow.toml" {
        source.flow = text;
    } else if let Some(id) = file.strip_prefix("cells/").and_then(|f| f.strip_suffix(".toml")) {
        source.cells.insert(id.to_string(), text);
    } else {
        source.files.insert(file.to_string(), text);
    }
}

fn with_file(source: &Source, file: &str, text: String) -> Source {
    let mut source = source.clone();
    set_file(&mut source, file, text);
    source
}

/// Every table of the files read, by its file's name and its place in the file. The tables of a file stand together, in
/// the file's order, so that a range of them is a part of one file or of files beside each other.
type Tables = Vec<(String, Place)>;

/// What a read said where it was given tables to plant keys in.
struct Said {
    /// Every line it said.
    lines: Vec<String>,
    /// For each range of tables it was given: whether it said anything of that range's file that is not a planted key
    /// no shape has, so that a table of the range did not take its key in as an unknown one.
    others: Vec<bool>,
}

/// Whether a line says something but that a planted key is unknown.
fn other(line: &str) -> bool {
    !line.contains(UNKNOWN)
}

/// The tables whose planted key is not named exactly once, by reading with keys planted in the ranges of `first` at
/// once. A range whose read said anything else is read again as its two halves, the halves of every such range of a
/// read together, and a table read by itself is judged as it would be if planted by itself.
fn judged(tables: &[(String, Place)], first: Vec<Range<usize>>, read: impl Fn(&[Range<usize>]) -> Said) -> Missed {
    let mut missed = Missed::new();
    let mut reads = vec![first];
    while let Some(ranges) = reads.pop() {
        let said = read(&ranges);
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for (range, others) in ranges.into_iter().zip(said.others.iter()) {
            if *others && range.len() > 1 {
                let middle = range.start + range.len() / 2;
                front.push(range.start..middle);
                back.push(middle..range.end);
                continue;
            }
            for n in range {
                let count = lines_naming(&said.lines, &key_of(n));
                if count != 1 {
                    let (file, place) = &tables[n];
                    missed.insert(format!("{} ({count} lines name it)", label(file, place)));
                }
            }
        }
        reads.extend([front, back].into_iter().filter(|half| !half.is_empty()));
    }
    missed
}

/// What the compile says of the flow in the repository with a key planted in each table of each file of it. The compile
/// says the faults of every file at once, each with its file, so a read that failed in a file is repeated in halves of
/// that file's tables alone, and the files that read are judged by the first read.
fn missed_in_the_flow() -> Missed {
    let source = flow::read(&root().join("engineer")).expect("the engineer's flow is read");
    flow::compile(&source, &has()).expect("the engineer's flow compiles as it is");
    let files = flow_files(&source);
    let mut tables = Tables::new();
    let mut first = Vec::new();
    for (file, text) in &files {
        let start = tables.len();
        tables.extend(places_of(text).into_iter().map(|place| (file.clone(), place)));
        first.push(start..tables.len());
    }
    let texts: BTreeMap<&str, &str> = files.iter().map(|(f, t)| (f.as_str(), t.as_str())).collect();
    let read = |ranges: &[Range<usize>]| {
        let mut changed = source.clone();
        for range in ranges {
            let file = tables[range.start].0.as_str();
            let planting: Vec<(&Place, String)> = range.clone().map(|n| (&tables[n].1, key_of(n))).collect();
            set_file(&mut changed, file, planted_in(texts[file], &planting));
        }
        let faults = match flow::compile(&changed, &has()) {
            Ok(_) => Vec::new(),
            Err(faults) => faults,
        };
        let lines: Vec<String> = faults.iter().map(|f| format!("{f:?}")).collect();
        let others = (ranges.iter())
            .map(|range| {
                let file = &tables[range.start].0;
                (faults.iter().zip(&lines)).any(|(fault, line)| fault.file == *file && other(line))
            })
            .collect();
        Said { lines, others }
    };
    judged(&tables, first, read)
}

/// What the read of the files beside the flows says with a key planted in each table of each file. The read stops at the
/// first file it cannot read, so a read that said anything else is repeated in halves of the tables, in the order of
/// the files' names.
fn missed_beside_the_flows() -> Missed {
    let held = agents::read_files(&root()).expect("the files beside the flows are held");
    agents::from_files(&root(), &held).expect("the files beside the flows read as they are");
    let mut tables = Tables::new();
    for (file, text) in held.iter().filter(|(file, _)| file.ends_with(".toml")) {
        tables.extend(places_of(text).into_iter().map(|place| (file.clone(), place)));
    }
    let read = |ranges: &[Range<usize>]| {
        let mut changed = held.clone();
        let mut planting: BTreeMap<&str, Vec<(&Place, String)>> = BTreeMap::new();
        for n in ranges.iter().flat_map(|range| range.clone()) {
            planting
                .entry(tables[n].0.as_str())
                .or_default()
                .push((&tables[n].1, key_of(n)));
        }
        for (file, planting) in planting {
            changed.insert(file.to_string(), planted_in(&held[file], &planting));
        }
        let lines: Vec<String> = match agents::from_files(&root(), &changed) {
            Ok(_) => Vec::new(),
            Err(text) => text.split("; ").map(str::to_string).collect(),
        };
        let others = vec![lines.iter().any(|line| other(line)); ranges.len()];
        Said { lines, others }
    };
    let all = 0..tables.len();
    judged(&tables, vec![all], read)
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
    let beside = crate::support::read_beside();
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
            "completion_hold",
            "answer",
            "answering",
            "architects",
            "happened",
            "owner_waits",
            "main",
            "session",
            "start",
            "running",
            "talks",
            "tree",
            "conversation",
        ]),
        acts: names(&["place", "adopt"]),
        tools: names(&["act", "item_text", "look", "query", "version", "conversation"]),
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
    "../data/ahead.toml: writes (0 lines name it)",
    "../data/answering.toml: writes (0 lines name it)",
    "../data/architects.toml: writes (0 lines name it)",
    "../data/asked.toml: writes (0 lines name it)",
    "../data/dependencies.toml: writes (0 lines name it)",
    "../data/expected_files.toml: writes (0 lines name it)",
    "../data/fork_runs.toml: writes (0 lines name it)",
    "../data/happened.toml: writes (0 lines name it)",
    "../data/lot.toml: writes (0 lines name it)",
    "../data/main.toml: writes (0 lines name it)",
    "../data/merge_first.toml: writes (0 lines name it)",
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
    "../data/of_a_cell/questions.toml: shape.items.anyOf.1.properties.why (0 lines name it)",
    "../data/of_a_cell/questions.toml: shape.items.anyOf.1.properties.withdraw (0 lines name it)",
    "../data/of_a_cell/questions.toml: writes (0 lines name it)",
    "../data/of_a_line/agent_messages.toml: writes (0 lines name it)",
    "../data/of_a_line/fyi_messages.toml: writes (0 lines name it)",
    "../data/of_a_line/owner_messages.toml: writes (0 lines name it)",
    "../data/owner_waits.toml: writes (0 lines name it)",
    "../data/precheck.toml: writes (0 lines name it)",
    "../data/project_notice.toml: writes (0 lines name it)",
    "../data/protected_reasons.toml: writes (0 lines name it)",
    "../data/running.toml: writes (0 lines name it)",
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
    "cells/D3.toml: kinds (0 lines name it)",
    "cells/E1.toml: requires (0 lines name it)",
    "cells/E1.toml: when (0 lines name it)",
    "cells/I1.toml: do (0 lines name it)",
    "cells/I1.toml: kinds (0 lines name it)",
    "cells/I2.toml: requires (0 lines name it)",
    "cells/I2.toml: when (0 lines name it)",
    "cells/I3.toml: when (0 lines name it)",
    "cells/I4.toml: requires (0 lines name it)",
    "cells/I4.toml: when (0 lines name it)",
    "cells/M1.toml: requires (0 lines name it)",
    "cells/M1.toml: when (0 lines name it)",
    "cells/M2.toml: requires (0 lines name it)",
    "cells/M2.toml: when (0 lines name it)",
    "cells/M3.toml: when (0 lines name it)",
    "cells/M4.toml: when (0 lines name it)",
    "cells/M5.toml: requires (0 lines name it)",
    "cells/M5.toml: when (0 lines name it)",
    "cells/M6.toml: requires (0 lines name it)",
    "cells/M6.toml: when (0 lines name it)",
    "cells/M7.toml: requires (0 lines name it)",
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
    "cells/T5.toml: kinds (0 lines name it)",
    "cells/T6.toml: requires (0 lines name it)",
    "cells/T6.toml: when (0 lines name it)",
    "flow.toml: earlier_ids.0.ids (0 lines name it)",
    "flow.toml: earlier_ids.1.ids (0 lines name it)",
    "flow.toml: earlier_ids.2.ids (0 lines name it)",
    "flow.toml: earlier_ids.3.ids (0 lines name it)",
    "flow.toml: every_agent.kinds (0 lines name it)",
    "flow.toml: groups (0 lines name it)",
];

const EXPECTED_BESIDE: &[&str] = &[
    "agents/acts/check_completion.toml:  (0 lines name it)",
    "agents/acts/enter.toml:  (0 lines name it)",
    "agents/acts/gather.toml:  (0 lines name it)",
    "agents/acts/land.toml:  (0 lines name it)",
    "agents/acts/mergeable.toml:  (0 lines name it)",
    "agents/acts/prepare_completion.toml:  (0 lines name it)",
    "agents/acts/reach.toml:  (0 lines name it)",
    "agents/acts/whole.toml:  (0 lines name it)",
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
    "agents/return/fields/waits_for_questions.toml: shape (0 lines name it)",
    "agents/return/fields/waits_for_questions.toml: shape.items (0 lines name it)",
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
    "agents/tools/act.toml: request.properties.acts.items.properties.ask_item (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.awaits (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.before (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.cancel (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.change (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.ask (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.options (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.options.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.options.items.properties (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.options.items.properties.action (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.options.items.properties.does (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.options.items.properties.follows (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.recommends (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.choice.properties.why (0 lines name it)",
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
    "agents/tools/act.toml: request.properties.acts.items.properties.first (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.flow (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.follow (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.fyi (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.go_on (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.hold (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.hold_before_merge (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.insert (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.insert.properties (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.insert.properties.after_line (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.insert.properties.block (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.insert.properties.text (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.insert.properties.version (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.items.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.last (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.level (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.line (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.main (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.merged_outside (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.message (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.new_session (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.no_longer_depends_on (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.no_longer_depends_on.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.observations (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.observations.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.observe (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.option (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.order (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.order_layer (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.parent (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.publish_notice (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.question (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.reason (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.remark (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.reopen (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.repairs_main (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.reserved_for_owner (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.resume (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.tags (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.tags.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.take_into (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.talk (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.tell (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.text (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.title (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.to (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.under (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.under.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.unhold (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.untags (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.untags.items (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.version (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.wait (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.withdraw_notice (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.withdraw_question (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.write (0 lines name it)",
    "agents/tools/act.toml: request.properties.acts.items.properties.write.additionalProperties (0 lines name it)",
    "agents/tools/act.toml: request.properties.why (0 lines name it)",
    "agents/tools/act.toml: texts (0 lines name it)",
    "agents/tools/conversation.toml: request (0 lines name it)",
    "agents/tools/conversation.toml: request.properties (0 lines name it)",
    "agents/tools/conversation.toml: request.properties.before (0 lines name it)",
    "agents/tools/conversation.toml: request.properties.fyi (0 lines name it)",
    "agents/tools/conversation.toml: request.properties.item (0 lines name it)",
    "agents/tools/conversation.toml: request.properties.text (0 lines name it)",
    "agents/tools/conversation.toml: request.properties.to (0 lines name it)",
    "agents/tools/conversation.toml: texts (0 lines name it)",
    "agents/tools/fork.toml: request (0 lines name it)",
    "agents/tools/fork.toml: request.properties (0 lines name it)",
    "agents/tools/fork.toml: request.properties.into (0 lines name it)",
    "agents/tools/fork.toml: request.properties.preview (0 lines name it)",
    "agents/tools/fork.toml: request.properties.question (0 lines name it)",
    "agents/tools/fork.toml: request.properties.read_tree (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties.replace (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties.replace.items (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties.replace.items.properties (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties.replace.items.properties.block (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties.replace.items.properties.version (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties.replace.items.properties.with (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties.round (0 lines name it)",
    "agents/tools/fork.toml: request.properties.resend.properties.run (0 lines name it)",
    "agents/tools/fork.toml: request.properties.round (0 lines name it)",
    "agents/tools/fork.toml: request.properties.run (0 lines name it)",
    "agents/tools/fork.toml: request.properties.work (0 lines name it)",
    "agents/tools/fork.toml: texts (0 lines name it)",
    "agents/tools/item_text.toml: request (0 lines name it)",
    "agents/tools/item_text.toml: request.properties (0 lines name it)",
    "agents/tools/item_text.toml: request.properties.after (0 lines name it)",
    "agents/tools/item_text.toml: request.properties.before (0 lines name it)",
    "agents/tools/item_text.toml: request.properties.block (0 lines name it)",
    "agents/tools/item_text.toml: request.properties.from (0 lines name it)",
    "agents/tools/item_text.toml: request.properties.item (0 lines name it)",
    "agents/tools/item_text.toml: request.properties.version (0 lines name it)",
    "agents/tools/item_text.toml: request.properties.versions (0 lines name it)",
    "agents/tools/item_text.toml: texts (0 lines name it)",
    "agents/tools/look.toml: request (0 lines name it)",
    "agents/tools/look.toml: request.items (0 lines name it)",
    "agents/tools/look.toml: request.items.properties (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.accounts (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.after (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.after_branch (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.after_item (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.after_message (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.after_reservation (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.before (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.block (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.count (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.ended (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.from (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.item (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.items (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.layer (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.main (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.messages (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.numbered (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.observations (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.oldest (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.order (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.owner (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.part (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.project (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.project_notice (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.pulls (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.recent (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.recipient (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.reserved (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.search (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.sender (0 lines name it)",
    "agents/tools/look.toml: request.items.properties.since (0 lines name it)",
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
    "agents/tools/run_tests.toml: request.properties.log (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.log.items (0 lines name it)",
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
    "agents/tools/run_tests.toml: request.properties.workflows (0 lines name it)",
    "agents/tools/run_tests.toml: request.properties.workflows.items (0 lines name it)",
    "agents/tools/version.toml: request (0 lines name it)",
    "agents/tools/version.toml: request.properties (0 lines name it)",
    "agents/tools/version.toml: request.properties.block (0 lines name it)",
    "agents/tools/version.toml: request.properties.version (0 lines name it)",
    "agents/tools/version.toml: texts (0 lines name it)",
    "agents/waits.toml:  (0 lines name it)",
    "agents/waits.toml: abandoned (0 lines name it)",
    "agents/waits.toml: ended (0 lines name it)",
    "agents/waits.toml: fault (0 lines name it)",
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
// is refused as none of metrics), the nightly workflows the engine starts, each with its time (`ci.nightly.start_every`:
// a planted name is refused as none of the workflows), the project's files, its settings (`project`), its environment
// variables, the words said of a change to each protected path (`protected.say`), and the ceilings of the texts agents
// are sent (`protected.ceilings`: a planted name's text is refused as no number).
const EXPECTED_DECLARATION: &[&str] = &[
    "wf-agents.toml: ci.measure (0 lines name it)",
    "wf-agents.toml: ci.measure.<name>.inputs (0 lines name it)",
    "wf-agents.toml: ci.measure.<name>.metrics (0 lines name it)",
    "wf-agents.toml: ci.measure.<name>.resolution (0 lines name it)",
    "wf-agents.toml: ci.nightly.start_every (0 lines name it)",
    "wf-agents.toml: environment (0 lines name it)",
    "wf-agents.toml: files (0 lines name it)",
    "wf-agents.toml: project (0 lines name it)",
    "wf-agents.toml: protected.ceilings (0 lines name it)",
    "wf-agents.toml: protected.say (0 lines name it)",
];
