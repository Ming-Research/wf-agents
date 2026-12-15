//! `wf-agents flow definition`, run as the command: it writes the definition of a directory as the owner's page gives
//! it, in the form the page's tests keep their copy of the engineer flow in, and writes nothing where the definition
//! does not compile.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::copy_all;

fn flow_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

fn definition(dir: &Path, file: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["flow", "definition"])
        .arg(dir)
        .arg(file)
        .output()
        .expect("the command runs")
}

/// What the command writes, to a file of this name, for the engineer flow in the copy of the repository's `flow/` in
/// `root`.
fn written_for(root: &Path, name: &str) -> String {
    let file = root.join(name);
    let out = definition(&root.join("flow/engineer"), &file);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    fs::read_to_string(&file).expect("the file is written")
}

// The copy the page's tests read of the engineer flow is what the command writes for it, as the program that carries the
// flow's code reads it. Fails where the command writes another form than the test of the route holds the copy to, or
// reads the flow differently from the route's test, which the test of the route does not see.
#[test]
fn the_copy_of_the_engineer_flow_is_what_the_command_writes_for_it() {
    let at = tempfile::tempdir().expect("a directory");
    let out = definition(&flow_dir().join("engineer"), &at.path().join("copy.json"));
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let written = fs::read_to_string(at.path().join("copy.json")).expect("the file is written");
    let kept =
        fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../client/src/graph/engineer-flow.json"))
            .expect("the copy is read");
    assert!(
        written == kept,
        "the command writes {} bytes and the copy holds {}",
        written.len(),
        kept.len()
    );
}

// A change of one word in a task file is, in what the command writes, the task line of each cell that names the file
// and no other line, so that a work that changes the flow's words gets the new copy by running the command and has
// nothing to write by hand. Fails where the word reaches a line of another cell or of anything but a task, or where a
// cell that names the file is not changed.
#[test]
fn a_changed_word_of_a_task_file_changes_the_task_line_of_each_cell_that_names_it_and_no_other() {
    let root = tempfile::tempdir().expect("a directory");
    copy_all(&flow_dir(), &root.path().join("flow"));
    let before = written_for(root.path(), "before.json");
    let task = root.path().join("flow/engineer/tasks/better_way.md");
    let text = fs::read_to_string(&task).expect("the task is read");
    fs::write(&task, format!("Zebra {text}")).expect("the task is written");
    let after = written_for(root.path(), "after.json");
    let naming = fs::read_dir(root.path().join("flow/engineer/cells"))
        .expect("the cells are read")
        .filter(|cell| {
            let cell = fs::read_to_string(cell.as_ref().expect("a cell").path()).expect("a cell is read");
            cell.contains("tasks/better_way.md")
        })
        .count();
    assert!(naming > 0, "no cell names the task file");
    let changed: Vec<(&str, &str)> = before.lines().zip(after.lines()).filter(|(a, b)| a != b).collect();
    assert_eq!(before.lines().count(), after.lines().count());
    assert_eq!(changed.len(), naming, "{changed:?}");
    for (was, is) in changed {
        assert!(is.contains("\"task\": \"Zebra "), "{is}");
        assert!(!was.contains("Zebra"), "{was}");
    }
}

// A definition that does not compile is said as `flow check` says it and writes nothing: a file that is there is as it
// was, and one that is not there is not made. Fails where a text of the faults is put in the place of the copy.
#[test]
fn a_definition_that_does_not_compile_writes_nothing() {
    let dir = tempfile::tempdir().expect("a directory");
    let flow = dir.path().join("small");
    copy_all(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../web/tests/flows/small"),
        &flow,
    );
    let blocks = flow.join("blocks/main.toml");
    let text = fs::read_to_string(&blocks).expect("the block is read");
    fs::write(&blocks, text.replacen("from = \"main\"", "from = \"mian\"", 1)).expect("the block is written");
    let (kept, made) = (dir.path().join("kept.json"), dir.path().join("made.json"));
    fs::write(&kept, "as it was").expect("the file is written");
    for file in [&kept, &made] {
        let out = definition(&flow, file);
        assert!(!out.status.success());
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            "blocks/main.toml from: main is written by the source mian, which the engine does not have\n"
        );
    }
    assert_eq!(fs::read_to_string(&kept).unwrap(), "as it was");
    assert!(!made.exists());
}

// A definition that compiles but cannot be put in the file named, here a directory that stands in its place, is said as a
// fault of that file, and the text written beside it to be renamed over it is not left behind. Fails where the temporary
// file of a write that failed stays in the directory.
#[test]
fn a_write_that_fails_leaves_no_half_written_file_behind() {
    let dir = tempfile::tempdir().expect("a directory");
    let target = dir.path().join("copy.json");
    fs::create_dir(&target).expect("a directory stands in the file's place");
    let out = definition(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../web/tests/flows/small"),
        &target,
    );
    assert!(!out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.starts_with(&format!("{}: ", target.display())), "{said}");
    assert!(target.is_dir());
    assert!(!dir.path().join("copy.json.writing").exists());
}
