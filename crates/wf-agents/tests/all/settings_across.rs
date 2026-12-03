//! `wf-agents settings check` on faults that lie in different kinds of file at once (a flow's file, a file beside the
//! flows, the settings, a project's declaration), on a settings path that cannot be read, and on what the check leaves
//! behind. Reference: the item's background (one command, every fault at once, nothing written, the engine not started)
//! and principle report-all-at-once.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sample() -> String {
    std::fs::read_to_string(root().join("crates/carry/install.sample.toml")).expect("the sample reads")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a directory is made");
    for entry in std::fs::read_dir(from).expect("a directory reads") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("a type").is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("a file is copied");
        }
    }
}

fn prepend(file: &Path, line: &str) {
    let text = std::fs::read_to_string(file).expect("the file reads");
    std::fs::write(file, format!("{line}\n{text}")).expect("the file is written");
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = (std::fs::read_dir(dir).expect("reads"))
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn check(data: &Path, settings: &Path, flows: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command.args(["settings", "check", "--data"]).arg(data);
    command.args(flows).arg("--settings").arg(settings);
    command
}

// A fault of a flow's own file, one of a file beside the flows and one of the settings are said by one run: the check's
// faults are not stopped by the first kind of file that has one. Fails where any of the three hides another, where a key
// is said more than once, or where the command panics.
#[test]
fn a_fault_of_a_flow_a_file_beside_it_and_the_settings_are_said_by_one_run() {
    let dir = tempfile::tempdir().expect("a directory");
    let flows = dir.path().join("flow");
    copy(&root().join("flow"), &flows);
    prepend(&flows.join("engineer/flow.toml"), "bogus_flow_key = 1");
    prepend(&flows.join("agents/refused.toml"), "bogus_beside_key = 1");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let settings = dir.path().join("install.toml");
    let text = sample().replacen("main = \"main\"", "main = \"main\"\ncheck = \"./test.sh\"", 1);
    std::fs::write(&settings, text).expect("the settings are written");
    let flow = flows.join("engineer");
    let out = check(&data, &settings, &["--flow", &flow.display().to_string()])
        .output()
        .expect("the command runs");
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    assert!(!said.contains("panicked"), "{said}");
    for key in ["bogus_flow_key", "bogus_beside_key", "check"] {
        let named = format!("unknown field `{key}`");
        assert_eq!(said.matches(&named).count(), 1, "{named} is not said once:\n{said}");
    }
    assert_eq!(names(&data), Vec::<String>::new());
}

// The program's own flows are taken out only into a directory the check makes and removes: the data directory gets no
// `flows/`, and the system's temporary directory holds nothing of the check's when it ends. Fails where the flows are
// taken out into the data directory or the directory made is left behind.
#[test]
fn the_flows_of_the_program_are_taken_out_where_the_check_leaves_nothing() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    let temp = dir.path().join("tmp");
    std::fs::create_dir(&data).expect("the data directory");
    std::fs::create_dir(&temp).expect("the temporary directory");
    let settings = dir.path().join("install.toml");
    std::fs::write(&settings, "some_key = 1\n").expect("the settings are written");
    let out = check(&data, &settings, &["--program-flow", "engineer"])
        .env("TMPDIR", &temp)
        .output()
        .expect("the command runs");
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    assert!(said.contains("unknown field `some_key`"), "the flows were not read:\n{said}");
    assert!(!said.contains(&temp.display().to_string()), "{said}");
    assert_eq!(names(&data), Vec::<String>::new(), "the check made something in the data directory");
    assert_eq!(names(&temp), Vec::<String>::new(), "the check left what it made in the temporary directory");
}

// A settings path that cannot be read as text (a directory, bytes that are no text) is a fault said by the path and not a
// panic, and nothing is made. Fails where the command panics or passes.
#[test]
fn a_settings_path_that_cannot_be_read_as_text_is_said_and_makes_nothing() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let flow = root().join("flow/engineer").display().to_string();
    let as_directory = dir.path().join("a_directory.toml");
    std::fs::create_dir(&as_directory).expect("a directory");
    let as_bytes = dir.path().join("bytes.toml");
    std::fs::write(&as_bytes, [0xff_u8, 0xfe, 0x00, 0x80]).expect("bytes");
    for file in [as_directory, as_bytes] {
        let out = check(&data, &file, &["--flow", &flow]).output().expect("the command runs");
        assert!(!out.status.success(), "{out:?}");
        let said = stderr(&out);
        assert!(!said.contains("panicked"), "{said}");
        assert!(said.contains(&file.display().to_string()), "the path is not said:\n{said}");
        assert_eq!(names(&data), Vec::<String>::new());
    }
}

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

// A project whose declaration on its main branch has two unknown keys is held and its line names both, each with its
// place; the settings themselves are right, so the held line is the check's only fault of the files. Fails where only the
// first key is said or the project is not held.
#[test]
fn a_declaration_with_two_unknown_keys_holds_its_project_and_both_are_named() {
    let dir = tempfile::tempdir().expect("a directory");
    let repo = dir.path().join("repo");
    std::fs::create_dir(&repo).expect("the repository directory");
    git(&repo, &["init", "-q", "-b", "main"]);
    let declaration = std::fs::read_to_string(root().join("wf-agents.toml")).expect("the declaration reads");
    std::fs::write(
        repo.join("wf-agents.toml"),
        format!("bogus_one = 1\nbogus_two = \"x\"\n{declaration}"),
    )
    .expect("the declaration is written");
    git(&repo, &["add", "wf-agents.toml"]);
    git(&repo, &["commit", "-q", "-m", "declaration"]);
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let settings = dir.path().join("install.toml");
    std::fs::write(
        &settings,
        sample().replace("/path/to/the/repository", &repo.display().to_string()),
    )
    .expect("the settings are written");
    let flow = root().join("flow/engineer").display().to_string();
    let out = check(&data, &settings, &["--flow", &flow]).output().expect("the command runs");
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    let held: Vec<&str> = said.lines().filter(|line| line.starts_with("projects.example: held")).collect();
    assert_eq!(held.len(), 1, "{said}");
    for key in ["bogus_one", "bogus_two"] {
        assert!(held[0].contains(&format!("`{key}`")), "{key} is not named by the held line:\n{said}");
    }
    assert_eq!(names(&data), Vec::<String>::new());
}
