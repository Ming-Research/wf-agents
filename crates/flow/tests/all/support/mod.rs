//! A small valid flow, as the files of a directory hold it, for the tests of the compile to break one place at a time.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use flow::{CELLS_DIR, Compiled, FLOW_FILE, Fault, FaultKind, Has, Source};

/// The directory of the small flow, laid out one thing to a file, beside what it shares with any flow
/// (`tests/project/data`).
pub fn small_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/project/small")
}

/// The small flow's files, and beside them the sets of rules for the agents that a line may name, the design tree's
/// rules, which name the kinds of the tree's entries a line may take whole, and the file of the act `merge`, which says
/// that the small flow's last cell ends its work: the repository's own (`flow/agents/rules/rules.toml`,
/// `flow/agents/tree.toml`, `flow/agents/acts/merge.toml`), put where `flow::read` finds each beside a flow's
/// directory.
pub fn valid() -> Source {
    let mut source = flow::read(&small_dir()).expect("the small flow is read");
    let beside = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let rules = beside.join(flow::agents::RULES_FILE);
    let rules = std::fs::read_to_string(&rules).expect("the repository's sets of rules are read");
    source.files.insert(flow::rules_file(), rules);
    let tree = beside.join(flow::agents::AGENTS_DIR).join(flow::agents::TREE_FILE);
    let tree = std::fs::read_to_string(&tree).expect("the repository's rules of the design tree are read");
    source.files.insert(flow::tree_file(), tree);
    let merge = beside.join("agents/acts/merge.toml");
    let merge = std::fs::read_to_string(&merge).expect("the repository's act merge is read");
    source.files.insert(flow::act_file("merge"), merge);
    source
}

/// What is written beside the repository's flows (`flow/agents/`), as the engine reads it all, read once for the process:
/// no test of this program changes those files (a test that changes them reads a copy, in a directory of its own), so
/// each call is given a copy of the one read.
pub fn read_beside() -> flow::agents::Agents {
    static READ: std::sync::OnceLock<flow::agents::Agents> = std::sync::OnceLock::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    READ.get_or_init(|| flow::agents::read(&root).expect("what is written beside the flows is read"))
        .clone()
}

/// What the engine has: the source outside a work and the acts the small flow names, two tools, and two parts of a
/// line's system prompt that it fills in itself.
pub fn has() -> Has {
    Has {
        sources: names(&["main"]),
        acts: names(&["check", "merge"]),
        tools: names(&["fork", "query", "run_tests", "version", "conversation"]),
        system: names(&["guide", "tree_rules"]),
        ..Default::default()
    }
}

/// A set of names.
pub fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// The text of a file of the source, by its path from the flow's directory.
fn text<'a>(source: &'a mut Source, file: &str) -> &'a mut String {
    if file == FLOW_FILE {
        return &mut source.flow;
    }
    let cell = file.strip_prefix(&format!("{CELLS_DIR}/"));
    match cell.and_then(|name| name.strip_suffix(".toml")) {
        Some(id) => source.cells.entry(id.to_string()).or_default(),
        None => source.files.entry(file.to_string()).or_default(),
    }
}

/// The flow with `from` replaced by `to` in one file; `from` must be there.
pub fn edit(source: Source, file: &str, from: &str, to: &str) -> Source {
    let mut source = source;
    let text = text(&mut source, file);
    assert!(text.contains(from), "{file} has no {from:?}");
    *text = text.replacen(from, to, 1);
    source
}

/// The flow with this file's text set, the file being added if it was not there.
pub fn set(source: Source, file: &str, to: &str) -> Source {
    let mut source = source;
    *text(&mut source, file) = to.to_string();
    source
}

/// The faults of a definition against what the small flow names.
pub fn faults(source: &Source) -> Vec<Fault> {
    faults_with(source, &has())
}

/// The faults of a definition against what this engine has.
pub fn faults_with(source: &Source, has: &Has) -> Vec<Fault> {
    match flow::compile(source, has) {
        Ok(_) => panic!("the definition should not compile"),
        Err(faults) => faults,
    }
}

/// The definition compiled against what the small flow names.
pub fn compiled(source: &Source) -> Compiled {
    match flow::compile(source, &has()) {
        Ok(compiled) => compiled,
        Err(faults) => panic!("the definition should compile: {}", test_support::short(&faults)),
    }
}

/// A fault in this file and field.
pub fn at(file: &str, field: &str, what: FaultKind) -> Fault {
    Fault {
        file: file.to_string(),
        field: field.to_string(),
        what,
    }
}

/// Asserts that one fault of the definition is that this file has a key the format does not, the key `key`, at a place of
/// the file that ends in it. The faults of the rest of the definition are not refused: an edit that takes a key out to
/// put another in may leave what it served unserved, which is said as well.
pub fn unknown_key(source: &Source, file: &str, key: &str) {
    let found = faults(source);
    let said = format!("unknown field `{key}`");
    let names_it = found.iter().filter(|fault| {
        let ends = fault.field == key || fault.field.ends_with(&format!(".{key}"));
        fault.file == file && ends && matches!(&fault.what, FaultKind::Unreadable { message } if *message == said)
    });
    assert_eq!(
        names_it.count(),
        1,
        "{file}: {said} is not said once: {}",
        test_support::short(&found)
    );
}

/// The parser's words, for a definition that has exactly one fault and it is that a file could not be read.
pub fn unreadable(source: &Source, file: &str) -> String {
    let faults = faults(source);
    match faults.as_slice() {
        [
            Fault {
                file: f,
                field,
                what: FaultKind::Unreadable { message },
            },
        ] if f == file && field.is_empty() => message.clone(),
        other => panic!("{file} alone should be unreadable: {}", test_support::short(&other)),
    }
}
