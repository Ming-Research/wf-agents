//! The guard of the third-party crates' features: every build of the workspace's tests asks for the same features of
//! each third-party crate, so that no such build compiles a third-party crate, and every crate above it, a second time
//! (principle 3 of `docs/fast-checks.md`). The crate `third-party` names every third-party crate with all the features
//! the workspace's crates ask for, and every other crate of the workspace has it as a dev-dependency. Cargo switches on
//! the dev-dependencies of each crate whose tests a build takes in, so every build of tests has `third-party` in it; a
//! build of the binary alone does not, and keeps only the features the program itself asks for.
//!
//! It reads the root's manifest and the manifest of each crate under `crates/`, and fails where a crate of the
//! workspace:
//!
//! - names a third-party crate, or a feature of one, that the crate `third-party` does not name;
//! - takes a third-party crate's version, or its default features, from anywhere but the root's
//!   `[workspace.dependencies]`;
//! - does not have the crate `third-party` in `[dev-dependencies]`, or has it in `[dependencies]`, where it would bring
//!   the features only the tests ask for into the binary.
//!
//! It also fails where the crate `third-party` names a crate or a feature that no other crate asks for, since each
//! costs a compile in every build of tests. A crate's features are those of the root's table and those of its own line
//! together, as Cargo takes them.
//!
//! Its limit: a dependency is known by the name it is written under, so a crate taken under another name (`package =`)
//! is compared by that name.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The crate that names every third-party crate and its features.
const THIRD_PARTY: &str = "third-party";

/// The tables that list a manifest's dependencies, at its top and under each `[target.<…>]`.
const KINDS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// A manifest read: where it is, the name of its crate, and its table.
struct Manifest {
    at: String,
    name: String,
    table: toml::Table,
}

/// The manifest at `at`, from its text.
fn manifest(at: &str, text: &str) -> Manifest {
    let table: toml::Table = toml::from_str(text).unwrap_or_else(|e| panic!("{at}: {e}"));
    let name = (table
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(|n| n.as_str()))
    .unwrap_or_else(|| panic!("{at} names no package"))
    .to_string();
    Manifest {
        at: at.to_string(),
        name,
        table,
    }
}

/// A dependency as a manifest writes it: the table it is in, its name, and its line.
struct Dependency<'a> {
    kind: String,
    name: &'a str,
    line: &'a toml::Value,
}

/// Each dependency of the manifest, in every table that lists them.
fn dependencies(manifest: &Manifest) -> Vec<Dependency<'_>> {
    let mut tables: Vec<(String, &toml::Table)> = Vec::new();
    for kind in KINDS {
        if let Some(t) = manifest.table.get(kind).and_then(|t| t.as_table()) {
            tables.push((kind.to_string(), t));
        }
    }
    if let Some(targets) = manifest.table.get("target").and_then(|t| t.as_table()) {
        for (target, inner) in targets {
            for kind in KINDS {
                if let Some(t) = inner.get(kind).and_then(|t| t.as_table()) {
                    tables.push((format!("target.{target}.{kind}"), t));
                }
            }
        }
    }
    let mut found = Vec::new();
    for (kind, table) in tables {
        for (name, line) in table {
            found.push(Dependency {
                kind: kind.clone(),
                name,
                line,
            });
        }
    }
    found
}

/// The features a line names itself.
fn own_features(line: &toml::Value) -> BTreeSet<String> {
    let listed = line.get("features").and_then(|f| f.as_array());
    (listed.into_iter().flatten())
        .map(|f| {
            f.as_str()
                .unwrap_or_else(|| panic!("a feature is not a text: {f}"))
                .to_string()
        })
        .collect()
}

/// The features the line of a third-party crate asks for, the root's and its own together, as Cargo takes them. A line
/// that does not take its version and its default features from the root's table adds a finding to `found`, and so does
/// a line that takes a version the root's table does not hold.
fn asked(root: &toml::Table, at: &str, d: &Dependency, found: &mut Vec<String>) -> BTreeSet<String> {
    let mut features = own_features(d.line);
    let inherits = d.line.get("workspace").and_then(|w| w.as_bool()) == Some(true);
    if !inherits {
        found.push(format!(
            "{at} [{}] {}: the version is not taken from the root",
            d.kind, d.name
        ));
    } else if d.line.get("default-features").is_some() {
        found.push(format!(
            "{at} [{}] {}: the default features are not taken from the root",
            d.kind, d.name
        ));
    }
    match root.get(d.name) {
        Some(line) if inherits => features.extend(own_features(line)),
        Some(_) => {}
        None if inherits => found.push(format!("{at} [{}] {}: the root names no version of it", d.kind, d.name)),
        None => {}
    }
    features
}

/// What is wrong with the manifests: each finding as one line, in order. `workspace` is the root's manifest;
/// `members` are the manifests of the workspace's crates.
fn findings(workspace: &toml::Table, members: &[Manifest]) -> Vec<String> {
    let root = (workspace.get("workspace"))
        .and_then(|w| w.get("dependencies"))
        .and_then(|d| d.as_table())
        .unwrap_or_else(|| panic!("the root's manifest has no [workspace.dependencies]"));
    let ours: BTreeSet<&str> = members.iter().map(|m| m.name.as_str()).collect();
    let mut found = Vec::new();
    let Some(third) = members.iter().find(|m| m.name == THIRD_PARTY) else {
        panic!("no crate of the workspace is named {THIRD_PARTY}");
    };
    let mut named: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for d in dependencies(third) {
        if !ours.contains(d.name) {
            let features = asked(root, &third.at, &d, &mut found);
            named.entry(d.name).or_default().extend(features);
        }
    }
    let mut wanted_by_crates: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for member in members.iter().filter(|m| m.name != THIRD_PARTY) {
        let has = |kind: &str| (member.table.get(kind)).is_some_and(|d| d.get(THIRD_PARTY).is_some());
        if !has("dev-dependencies") {
            found.push(format!("{}: {THIRD_PARTY} is not in its [dev-dependencies]", member.at));
        }
        if has("dependencies") {
            found.push(format!(
                "{}: {THIRD_PARTY} is in its [dependencies], which brings into the binary what only the tests ask for",
                member.at
            ));
        }
        for d in dependencies(member) {
            if ours.contains(d.name) {
                continue;
            }
            let wanted = asked(root, &member.at, &d, &mut found);
            match named.get(d.name) {
                None => found.push(format!(
                    "{} [{}] {}: {THIRD_PARTY} does not name it",
                    member.at, d.kind, d.name
                )),
                Some(has) => {
                    for f in wanted.difference(has) {
                        found.push(format!(
                            "{} [{}] {}: {THIRD_PARTY} does not name its feature {f}",
                            member.at, d.kind, d.name
                        ));
                    }
                }
            }
            wanted_by_crates.entry(d.name).or_default().extend(wanted);
        }
    }
    for (name, has) in &named {
        match wanted_by_crates.get(name) {
            None => found.push(format!("{}: {name} is asked for by no crate", third.at)),
            Some(wanted) => {
                for f in has.difference(wanted) {
                    found.push(format!(
                        "{}: the feature {f} of {name} is asked for by no crate",
                        third.at
                    ));
                }
            }
        }
    }
    found
}

/// The manifests of the crates under `crates/` of the repository at `root`, in order of their paths.
fn members(root: &Path) -> Vec<Manifest> {
    let crates = root.join("crates");
    let read = fs::read_dir(&crates).unwrap_or_else(|e| panic!("{}: {e}", crates.display()));
    let mut paths: Vec<_> = (read.map(|e| e.unwrap_or_else(|e| panic!("{}: {e}", crates.display())).path()))
        .map(|krate| krate.join("Cargo.toml"))
        .filter(|path| path.is_file())
        .collect();
    paths.sort();
    (paths.iter())
        .map(|path| {
            let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let at = path
                .strip_prefix(root)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            manifest(&at.display().to_string(), &text)
        })
        .collect()
}

/// What the guard finds in the repository at `root`, each as one line: the root's manifest and every manifest of the
/// crates under `crates/`, held to the rules above. It stops (panics) where the root's manifest cannot be read, names
/// as members of the workspace anything but the crates under `crates/`, or where fewer than eleven crates are read.
pub fn findings_of(root: &Path) -> Vec<String> {
    let text = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_else(|e| panic!("Cargo.toml: {e}"));
    let workspace: toml::Table = toml::from_str(&text).unwrap_or_else(|e| panic!("Cargo.toml: {e}"));
    let globs = (workspace.get("workspace").and_then(|w| w.get("members")))
        .and_then(|m| m.as_array())
        .unwrap_or_else(|| panic!("Cargo.toml names no members of the workspace"));
    let globs: Vec<Option<&str>> = globs.iter().map(|g| g.as_str()).collect();
    assert!(
        globs == [Some("crates/*")],
        "the guard reads the crates under crates/, which are the workspace's members: {globs:?}"
    );
    let members = members(root);
    assert!(members.len() > 10, "the crates are read: {}", members.len());
    findings(&workspace, &members)
}

#[cfg(test)]
mod tests;
