use super::*;
use crate::root;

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
