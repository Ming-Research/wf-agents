//! The guard of the test programs: each crate has one test program, built from its `tests/` directory (principle 4 of
//! `docs/fast-checks.md`). Cargo makes a test program of each `.rs` file directly under a crate's `tests/` and of each
//! directory there that holds a `main.rs`, and links each program whole with every library it uses, so each program
//! more is one link more after every change of what it uses. A crate's tests are modules of one program,
//! `tests/all/main.rs`.
//!
//! It reads the `tests/` directory of each crate under `crates/` and fails where one holds more than one test program,
//! naming each. A directory there without a `main.rs`, such as one of helpers or of fixtures, is no program.
//!
//! Its limit: a test program that a crate's manifest declares by a `[[test]]` table, and the tests in a crate's `src/`,
//! are not counted.

use std::fs;
use std::path::Path;

use crate::names::root;

/// The test programs Cargo finds in the `tests/` directory of the crate at `krate`: each `.rs` file directly in it and
/// each directory in it that holds a `main.rs`, as paths from the crate's directory, in order. A crate with no `tests/`
/// has none.
fn programs(krate: &Path) -> Vec<String> {
    let tests = krate.join("tests");
    let read = match fs::read_dir(&tests) {
        Ok(read) => read,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => panic!("{}: {e}", tests.display()),
    };
    let mut found = Vec::new();
    for entry in read {
        let path = entry.unwrap_or_else(|e| panic!("{}: {e}", tests.display())).path();
        let name = path
            .file_name()
            .unwrap_or_else(|| panic!("{} has no name", path.display()));
        let name = name.to_string_lossy();
        if path.is_file() && path.extension().is_some_and(|e| e == "rs") {
            found.push(format!("tests/{name}"));
        } else if path.join("main.rs").is_file() {
            found.push(format!("tests/{name}/main.rs"));
        }
    }
    found.sort();
    found
}

/// Each crate under `crates/` of the repository at `root` that has more than one test program, as its path and its
/// programs, in order.
fn crowded(root: &Path) -> Vec<String> {
    let crates = root.join("crates");
    let read = fs::read_dir(&crates).unwrap_or_else(|e| panic!("{}: {e}", crates.display()));
    let mut found = Vec::new();
    for entry in read {
        let krate = entry.unwrap_or_else(|e| panic!("{}: {e}", crates.display())).path();
        let programs = programs(&krate);
        if programs.len() > 1 {
            let at = krate
                .strip_prefix(root)
                .unwrap_or_else(|e| panic!("{}: {e}", krate.display()));
            found.push(format!("{}: {}", at.display(), programs.join(", ")));
        }
    }
    found.sort();
    found
}

#[test]
fn each_crate_has_one_test_program() {
    let root = root();
    assert_eq!(
        programs(&root.join("crates/wf-agents")),
        ["tests/all/main.rs"],
        "the programs are read"
    );
    let found = crowded(&root);
    assert!(
        found.is_empty(),
        "each crate is to have one test program, `tests/all/main.rs`, which declares a module for each part of its \
         tests: a file directly under `tests/`, or a directory there with a `main.rs`, is a test program of its own, \
         which Cargo links whole after every change of what it uses. Move each into `tests/all/` as a module:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_crate_with_a_second_test_program_is_found_and_helpers_and_fixtures_are_none() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    for (path, text) in [
        ("crates/file/tests/all/main.rs", "mod a;"),
        ("crates/file/tests/all/a.rs", ""),
        ("crates/file/tests/second.rs", ""),
        ("crates/directory/tests/all/main.rs", ""),
        ("crates/directory/tests/second/main.rs", ""),
        ("crates/one/tests/all/main.rs", "mod support;"),
        ("crates/one/tests/all/support/mod.rs", ""),
        ("crates/one/tests/support/mod.rs", ""),
        ("crates/one/tests/fixtures/data.json", "{}"),
        ("crates/one/tests/notes.md", ""),
        ("crates/none/src/lib.rs", ""),
    ] {
        let path = dir.path().join(path);
        let parent = path
            .parent()
            .unwrap_or_else(|| panic!("{} has no directory", path.display()));
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
    }
    assert_eq!(
        crowded(dir.path()),
        [
            "crates/directory: tests/all/main.rs, tests/second/main.rs",
            "crates/file: tests/all/main.rs, tests/second.rs",
        ]
    );
    assert_eq!(programs(&dir.path().join("crates/one")), ["tests/all/main.rs"]);
    assert_eq!(programs(&dir.path().join("crates/none")), Vec::<String>::new());
}
