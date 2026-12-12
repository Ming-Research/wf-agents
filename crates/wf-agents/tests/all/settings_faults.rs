//! `wf-agents settings check` on settings that are wrong in more than one way, and on a file that is not there or is no
//! TOML: every fault is said in one run, the command fails with words and not a panic, and the data directory is left as
//! it was. Reference: the item's background (one command that says every fault at once and writes nothing).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn engineer() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer")
}

fn sample() -> String {
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../carry/install.sample.toml");
    std::fs::read_to_string(sample).expect("the sample reads")
}

fn run(args: &[&Path]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command.args(["settings", "check", "--flow"]).arg(engineer());
    command.args(args);
    command.output().expect("the command runs")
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

// A settings file that is not there is said by its path, the command fails, and nothing is made in the data directory.
// Fails where the command passes, panics, or makes a file.
#[test]
fn a_settings_file_that_is_not_there_is_said_by_its_path_and_nothing_is_made() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let missing = dir.path().join("none.toml");
    let out = run(&[Path::new("--data"), &data, Path::new("--settings"), &missing]);
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    assert!(said.contains("none.toml"), "{said}");
    assert!(!said.contains("panicked"), "{said}");
    assert_eq!(names(&data), Vec::<String>::new());
}

// With no `--settings` the file is `install.toml` in the data directory, as the engine reads it: its absence is said and
// nothing is made. Fails where the command goes on without it or makes a file.
#[test]
fn with_no_settings_named_the_file_is_the_data_directorys_and_its_absence_is_said() {
    let dir = tempfile::tempdir().expect("a directory");
    let out = run(&[Path::new("--data"), dir.path()]);
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    assert!(said.contains("install.toml"), "{said}");
    assert!(!said.contains("panicked"), "{said}");
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

// A settings file that is no TOML is said once and the command fails. Fails where it passes or panics.
#[test]
fn settings_that_are_no_toml_fail_the_check_with_words() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let file = dir.path().join("install.toml");
    std::fs::write(&file, "this = = 1\n[").expect("written");
    let out = run(&[Path::new("--data"), &data, Path::new("--settings"), &file]);
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    assert!(!said.contains("panicked"), "{said}");
    assert!(said.contains("1 fault found"), "{said}");
    assert_eq!(names(&data), Vec::<String>::new());
}

// A file wrong in four ways, one run: a retired key of a project, a stray key at the top, a value fault and a retired
// key of `[agents]`. Each is named. Fails where any hides another.
#[test]
fn faults_of_every_kind_are_said_in_one_run() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let text = sample()
        .replacen("main = \"main\"", "main = \"main\"\ncheck = \"./test.sh\"", 1)
        .replace("slots = 2", "slots = 0")
        .replace(
            "highest_level = \"4\"",
            "highest_level = \"4\"\nmodel = \"claude-haiku-5-5\"",
        );
    let file = dir.path().join("install.toml");
    std::fs::write(&file, format!("stray_top = 1\n{text}")).expect("written");
    let out = run(&[Path::new("--data"), &data, Path::new("--settings"), &file]);
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    for part in [
        "projects.example.check",
        "stray_top",
        "projects.example.slots",
        "agents.model",
    ] {
        assert!(said.contains(part), "{part} is not said:\n{said}");
    }
    assert!(!said.contains("panicked"), "{said}");
    assert_eq!(names(&data), Vec::<String>::new());
}

// The data directory's settings file of the agents' program that gives it a credential is said by `settings check`, as
// it keeps the engine from starting, and the command writes nothing in the data directory; one that gives none is not
// said. Fails where the check passes over the file, or makes a file of its own.
#[test]
fn a_settings_file_of_the_program_that_gives_it_a_credential_fails_the_check_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    let profile = data.join("profile");
    std::fs::create_dir_all(&profile).expect("the program's directory");
    let file = dir.path().join("install.toml");
    std::fs::write(&file, sample()).expect("written");
    std::fs::write(profile.join("settings.json"), r#"{"apiKeyHelper": "echo key"}"#).expect("written");
    let out = run(&[Path::new("--data"), &data, Path::new("--settings"), &file]);
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    assert!(
        said.contains("settings.json") && said.contains("apiKeyHelper"),
        "{said}"
    );
    assert!(!said.contains("panicked"), "{said}");
    assert_eq!(names(&data), vec!["profile".to_string()]);
    assert_eq!(names(&profile), vec!["settings.json".to_string()]);
    std::fs::write(profile.join("settings.json"), "{}").expect("written");
    let said = stderr(&run(&[Path::new("--data"), &data, Path::new("--settings"), &file]));
    assert!(!said.contains("settings.json"), "{said}");
}
