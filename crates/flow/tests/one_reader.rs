//! Every TOML file the engine reads into a shape is read by `flow::strict`, the one reader that names every unknown key
//! of a file: a read by `toml::from_str` into a shape would take an unknown key in silently, since no shape refuses one
//! itself (decision unknown-keys-are-named-by-one-reader). This scans the code of every crate that is not a test for
//! such a read.

#[macro_use]
extern crate test_support;

use std::fs;
use std::path::{Path, PathBuf};

/// The lines of a source file's code before its tests that read TOML into something that is neither a table nor a
/// value, by their numbers, each with its text. A read into a table or a value holds no shape that could refuse a key,
/// and says so on its line.
fn direct_reads(source: &str) -> Vec<(usize, String)> {
    let code = source.split("#[cfg(test)]").next().unwrap_or_default();
    let reads = [
        "toml::from_str",
        "toml::from_slice",
        "toml::de::from_str",
        ".try_into::<",
    ];
    code.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim_start().starts_with("//"))
        .filter(|(_, line)| reads.iter().any(|read| line.contains(read)))
        .filter(|(_, line)| !line.contains("toml::Table") && !line.contains("toml::Value"))
        .map(|(n, line)| (n + 1, line.trim().to_string()))
        .collect()
}

/// Each source file of the crates' code under this directory that is not a test's: not in a directory named `tests`
/// and not a file named `tests.rs`.
fn code_files(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("the directory reads") {
        let path = entry.expect("the entry reads").path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        if path.is_dir() {
            if name != "tests" {
                code_files(&path, into);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" {
            into.push(path);
        }
    }
}

#[test]
fn no_code_reads_a_toml_file_into_a_shape_but_the_one_reader() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates' directory");
    let mut files = Vec::new();
    for entry in fs::read_dir(crates).expect("the crates read") {
        let src = entry.expect("the entry reads").path().join("src");
        if src.is_dir() {
            code_files(&src, &mut files);
        }
    }
    assert!(files.len() > 100, "the scan found only {} files of code", files.len());
    let mut found = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file).expect("the file reads");
        for (n, line) in direct_reads(&source) {
            found.push(format!("{}:{n}: {line}", file.display()));
        }
    }
    assert!(
        found.is_empty(),
        "TOML read into a shape other than by `flow::strict`, which names every unknown key:\n{}",
        found.join("\n")
    );
}

/// The lines of a source file's code before its tests that set an attribute of a shape that refuses an unknown key
/// itself, by their numbers.
fn refusing_shapes(source: &str) -> Vec<usize> {
    let code = source.split("#[cfg(test)]").next().unwrap_or_default();
    code.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim_start().starts_with("//"))
        .filter(|(_, line)| line.contains("deny_unknown_fields"))
        .map(|(n, _)| n + 1)
        .collect()
}

#[test]
fn no_shape_a_toml_file_is_read_into_refuses_an_unknown_key_itself() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates' directory");
    // The crates whose code reads TOML into shapes: the flow's, the settings' and the script's.
    let mut files = Vec::new();
    code_files(&crates.join("flow/src"), &mut files);
    code_files(&crates.join("service/src"), &mut files);
    files.push(crates.join("carry/src/settings.rs"));
    let mut found = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file).expect("the file reads");
        for n in refusing_shapes(&source) {
            found.push(format!("{}:{n}", file.display()));
        }
    }
    assert!(
        found.is_empty(),
        "a shape read from TOML refuses an unknown key itself, which stops the read at the first and leaves the rest \
         unsaid; `flow::strict` names them all:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_scan_finds_the_attribute_of_a_shape_that_refuses_a_key_and_not_a_word_about_it() {
    let source = "// deny_unknown_fields is said in a comment\n#[serde(deny_unknown_fields)]\nstruct A;\n\
                  #[cfg(test)]\nmod tests {\n    #[serde(deny_unknown_fields)]\n    struct B;\n}\n";
    assert_eq!(refusing_shapes(source), [2]);
}

#[test]
fn the_scan_finds_a_read_into_a_shape_and_lets_a_read_into_a_table_pass() {
    let source = "fn a(text: &str) {\n    let table: toml::Table = toml::from_str(text).unwrap();\n}\n\
                  fn b(text: &str) -> Result<Settings, String> {\n    toml::from_str(text).map_err(|e| e.to_string())\n}\n\
                  fn c(table: toml::Table) {\n    let x = table.try_into::<Settings>();\n}\n\
                  // toml::from_str(text) is how a comment names it\n\
                  fn d(text: &str) {\n    let v: toml::Value = toml::from_str(text).unwrap();\n}\n";
    let found: Vec<usize> = direct_reads(source).into_iter().map(|(n, _)| n).collect();
    assert_eq!(found, [5, 8]);
}

#[test]
fn a_read_in_the_tests_of_a_file_is_not_a_read_of_its_code() {
    let source =
        "fn code() {}\n#[cfg(test)]\nmod tests {\n    fn t() { let x: Settings = toml::from_str(\"\").unwrap(); }\n}\n";
    assert!(direct_reads(source).is_empty());
}
