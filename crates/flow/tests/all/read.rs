//! Reading a flow's directory into the text of its files, laid out one thing to a file, with what it may use beside the
//! flows.

use std::fs;
use std::path::Path;

use flow::read;

#[test]
fn a_directory_with_cells_is_read_one_file_to_a_thing_with_what_it_may_use_beside_the_flows() {
    let base = std::env::temp_dir().join(format!("flow-read-laid-out-{}", std::process::id()));
    let dir = base.join("one");
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("flow.toml", "name = \"one\"");
    write("cells/plan.toml", "title = \"Plan\"");
    write("cells/deep/not.toml", "not directly in cells");
    write("cells/notes.md", "not a cell");
    write("stray.toml", "not a part of a flow");
    write("lines/engineer.toml", "rules = []");
    write("lines/deep/not.toml", "not directly in lines");
    write("blocks/plan.toml", "");
    write("blocks/judging/deep/opinions.toml", "from = \"owner\"");
    write("blocks/notes.md", "not a block");
    write("tests/settled.toml", "says = \"\"");
    // Every Markdown file in the flow's directory, as deep as it is: a cell's task may be written in one.
    write("tasks/better_way.md", "Look for a better way.");
    write("../data/request.toml", "from = \"owner\"");
    write("../data/more/answers.toml", "shown = true");
    write("../triggers/on_main.toml", "not read with the flow");
    write("../agents/rules/rules.toml", "[general]\nfile = \"general.md\"");
    // Every `.toml` and `.md` file beside the flows under `agents/`, as deep as it is: what the engine says is kept with
    // the flow's version.
    write("../agents/rules/general.md", "Be careful.");
    write("../agents/waits.toml", "[paused]");
    write("../agents/session.toml", "parts = []");
    write("../agents/return/fields/deep/more.toml", "words = \"deep\"");
    write("../agents/notes.txt", "not toml or Markdown");
    write("../other/flow.toml", "another flow, not read with this one");

    let source = read(&dir);
    fs::remove_dir_all(&base).unwrap();

    let source = source.unwrap();
    assert_eq!(source.flow, "name = \"one\"");
    assert_eq!(
        source.cells.into_iter().collect::<Vec<_>>(),
        [("plan".to_string(), "title = \"Plan\"".to_string())]
    );
    assert_eq!(
        source.files.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "../agents/return/fields/deep/more.toml",
            "../agents/rules/general.md",
            "../agents/rules/rules.toml",
            "../agents/session.toml",
            "../agents/waits.toml",
            "../data/more/answers.toml",
            "../data/request.toml",
            "blocks/judging/deep/opinions.toml",
            "blocks/notes.md",
            "blocks/plan.toml",
            "cells/notes.md",
            "lines/engineer.toml",
            "tasks/better_way.md",
            "tests/settled.toml",
        ]
    );
    assert_eq!(source.files["../data/request.toml"], "from = \"owner\"");
    assert_eq!(source.files["../agents/rules/general.md"], "Be careful.");
}

// A change of one word of a file beside the flows is a change of the flow's files, which a version is named by; and a
// directory with no `agents/` beside it is read as before. Fails where the files under `agents/` that no flow reads
// itself are left out of the files.
#[test]
fn a_word_changed_in_a_file_beside_the_flows_changes_the_files_of_the_flow() {
    let base = std::env::temp_dir().join(format!("flow-read-beside-{}", std::process::id()));
    let dir = base.join("one");
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("flow.toml", "name = \"one\"");
    let alone = read(&dir).unwrap().files();
    assert_eq!(
        alone.len(),
        1,
        "a directory with no `agents/` beside it holds only the flow's own files"
    );
    write(
        "../agents/return/sent_back.toml",
        "[faults]\nnot_a_test = \"`{block}` is not a test.\"",
    );
    let before = read(&dir).unwrap().files();
    write(
        "../agents/return/sent_back.toml",
        "[faults]\nnot_a_test = \"`{block}` is no test.\"",
    );
    let after = read(&dir).unwrap().files();
    fs::remove_dir_all(&base).unwrap();

    let path = "../agents/return/sent_back.toml";
    let text = |files: &[(String, String)]| files.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone());
    assert!(text(&before).is_some_and(|t| t.contains("is not a test")), "{before:?}");
    assert!(text(&after).is_some_and(|t| t.contains("is no test")), "{after:?}");
    assert_ne!(before, after);
}

#[test]
fn the_files_of_a_flow_are_given_each_by_its_path_in_the_order_of_the_paths() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/project/small");
    let source = read(&dir).unwrap();
    let files = source.files();
    let paths: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();
    let mut sorted = paths.clone();
    sorted.sort();
    assert_eq!(paths, sorted);
    assert_eq!(paths.len(), 1 + source.cells.len() + source.files.len());
    let text = |path: &str| (files.iter()).find(|(p, _)| p == path).map(|(_, text)| text.as_str());
    assert_eq!(text("flow.toml"), Some(source.flow.as_str()));
    assert_eq!(text("cells/plan.toml"), Some(source.cells["plan"].as_str()));
    assert_eq!(
        text("blocks/plan.toml"),
        Some(source.files["blocks/plan.toml"].as_str())
    );
    assert_eq!(text("plan.toml"), None);
}

#[test]
fn a_directory_without_flow_toml_is_no_flow() {
    let dir = std::env::temp_dir().join(format!("flow-read-no-flow-{}", std::process::id()));
    fs::create_dir_all(dir.join("cells")).unwrap();
    fs::write(dir.join("cells").join("plan.toml"), "title = \"Plan\"").unwrap();

    let source = read(&dir);
    fs::remove_dir_all(&dir).unwrap();

    // The directory is there and so are its cells: what is missing is the file `read` starts from.
    assert_eq!(source.unwrap_err().kind(), std::io::ErrorKind::NotFound);
}
