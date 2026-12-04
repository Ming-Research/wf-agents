//! `wf-agents settings check`, run as the command: the settings are checked without an engine being started, every
//! fault is said at once, the command fails where there is one, and nothing is written to the data directory.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The directory of the engineer's flow, as the repository defines it.
fn engineer() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer")
}

fn check(data: &Path, settings: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["settings", "check", "--data"])
        .arg(data)
        .arg("--flow")
        .arg(engineer())
        .arg("--settings")
        .arg(settings)
        .output()
        .expect("the command runs")
}

/// The names of what a directory holds.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = (std::fs::read_dir(dir).expect("the directory reads"))
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// Two keys of the settings that the program does not know are both said, with where each is, and the command fails; no
// engine is started, no port is bound, and the data directory is left as it was. Fails where only the first of the keys
// is said, where the command succeeds, or where anything is written to the data directory.
#[test]
fn every_unknown_key_of_the_settings_is_said_at_once_and_the_data_directory_is_left_as_it_was() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let settings = dir.path().join("install.toml");
    std::fs::write(&settings, "retired_one = 1\nretired_two = \"x\"\n").expect("the settings are written");
    let out = check(&data, &settings);
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("retired_one") && said.contains("retired_two"), "{said}");
    assert!(said.contains("faults found"), "{said}");
    assert!(out.stdout.is_empty(), "{}", String::from_utf8_lossy(&out.stdout));
    assert_eq!(
        names(&data),
        Vec::<String>::new(),
        "the check wrote to the data directory"
    );
}

// A block an agent cell writes and is not given is told by `flow check` alone: the small flow has such blocks (that
// command's tests), and `settings check` over it says only the fault of the settings, with no line of a reminder and with
// the flow compiled. Fails where `settings check` prints a reminder, or where the small flow does not compile there.
#[test]
fn the_check_of_the_settings_tells_no_reminder_of_the_flows_it_compiles() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let settings = dir.path().join("install.toml");
    std::fs::write(&settings, "retired_one = 1\n").expect("the settings are written");
    let small = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../web/tests/flows/small");
    let out = Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["settings", "check", "--data"])
        .arg(&data)
        .arg("--flow")
        .arg(&small)
        .arg("--settings")
        .arg(&settings)
        .output()
        .expect("the command runs");
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("retired_one"), "{said}");
    assert!(said.contains("1 fault found"), "{said}");
    let told = String::from_utf8_lossy(&out.stdout);
    assert!(
        !told.contains("neither reads nor watches") && !said.contains("neither reads nor watches"),
        "{told}{said}"
    );
    assert!(told.is_empty(), "{told}");
}

// The key `check` of a project, which an installation written for an earlier program holds and the program no longer
// reads, is named with its place in the file, and the command fails: the fault that kept an engine from starting for
// hours is found by running the new program on the old file. Fails where the key is passed, or said without its place.
#[test]
fn a_key_an_earlier_program_read_and_this_one_does_not_is_named_with_its_place_and_fails_the_check() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../carry/install.sample.toml");
    let text = std::fs::read_to_string(sample).expect("the sample reads");
    assert!(text.contains("main = \"main\""), "the sample's project has no main");
    let settings = dir.path().join("install.toml");
    std::fs::write(
        &settings,
        text.replacen("main = \"main\"", "main = \"main\"\ncheck = \"./test.sh\"", 1),
    )
    .expect("the settings are written");
    let out = check(&data, &settings);
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("projects.example.check: unknown field `check`"), "{said}");
    // The project's repository is not there to read its declaration from, so the engine would hold it: said as held,
    // beside the key, in the same run.
    assert!(said.contains("projects.example: held"), "{said}");
    assert_eq!(
        names(&data),
        Vec::<String>::new(),
        "the check wrote to the data directory"
    );
}

// The check takes no hold of the data directory: it runs while an engine holds it, as it must to check the settings of a
// build before that build replaces the engine that runs. Fails where the check is refused for the hold, or where it
// does not get to what it checks.
#[test]
fn the_check_runs_while_an_engine_holds_the_data_directory() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let held = std::fs::File::create(data.join("engine.lock")).expect("the lock file");
    held.try_lock().expect("the lock is taken");
    let settings = dir.path().join("install.toml");
    std::fs::write(&settings, "held_unknown = 1\n").expect("the settings are written");
    let out = check(&data, &settings);
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("held_unknown: unknown field `held_unknown`"), "{said}");
    assert!(!said.contains("an engine already runs"), "{said}");
    drop(held);
}

// A data directory that is none is said by its path, and the command fails with nothing made. Fails where the check goes
// on in a directory that is not there, or makes it.
#[test]
fn a_data_directory_that_is_none_is_said_and_not_made() {
    let dir = tempfile::tempdir().expect("a directory");
    let none = dir.path().join("none");
    let out = check(&none, &dir.path().join("install.toml"));
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains(&none.display().to_string()), "{said}");
    assert!(said.contains("no such directory"), "{said}");
    assert!(!none.exists());
}

// The program's own flows are named as `run` names them, and the two ways of giving flows are not given together. Fails
// where both are taken.
#[test]
fn flows_of_directories_and_the_programs_own_are_not_given_together() {
    let dir = tempfile::tempdir().expect("a directory");
    let out = Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["settings", "check", "--data"])
        .arg(dir.path())
        .arg("--flow")
        .arg(engineer())
        .args(["--program-flow", "engineer"])
        .output()
        .expect("the command runs");
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("cannot be used with"), "{said}");
}
