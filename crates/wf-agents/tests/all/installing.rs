//! `wf-agents install`, run as the command, as far as it goes without GitHub: what it reads first is the installation's
//! settings, and it is refused in words, with nothing made in the data directory, where they are not there. Reference:
//! the command's own description (it checks the installation with the new program, which has the last word on the
//! settings) and the decision that one strict reader names every unknown key (decision
//! unknown-keys-are-named-by-one-reader), which the new program's check applies.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn install(data: &Path, settings: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command.arg("install").arg("--data").arg(data);
    if let Some(settings) = settings {
        command.arg("--settings").arg(settings);
    }
    command.output().expect("the command runs")
}

fn sample() -> String {
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../carry/install.sample.toml");
    std::fs::read_to_string(sample).expect("the sample reads")
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = (std::fs::read_dir(dir).expect("reads"))
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// With no `--settings` the file is `install.toml` of the data directory; its absence is said by name, the command fails
// and nothing is made in the directory. Fails where the command goes on without settings, panics, or makes a file.
#[test]
fn an_install_with_no_settings_file_says_which_and_makes_nothing() {
    let dir = tempfile::tempdir().expect("a directory");
    let out = install(dir.path(), None);
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("install.toml"), "{said}");
    assert!(
        !said.contains("unrecognized subcommand") && !said.contains("panicked"),
        "{said}"
    );
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

// A key the settings hold that this program does not know is the new program's to judge, not the one that runs the
// install: the new build is checked against the settings as the owner has changed them for it, and a program that
// refused them would keep the install from ever reaching its check. Fails where the program that installs names the
// key as the fault that stops the install.
#[test]
fn a_key_of_the_settings_that_only_the_new_program_knows_does_not_stop_the_install_before_its_check() {
    let dir = tempfile::tempdir().expect("a directory");
    let settings = dir.path().join("future.toml");
    let text = format!("a_key_only_a_newer_program_reads = 1\n{}", sample());
    std::fs::write(&settings, text).expect("settings written");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let out = install(&data, Some(&settings));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!said.contains("unrecognized subcommand"), "{said}");
    assert!(
        !said.contains("a_key_only_a_newer_program_reads"),
        "the program that installs judged a key the new program is to judge: {said}"
    );
}

// The install reads only what it needs to find the build: a settings file lacking a key the program requires (here the
// owner's language, which stands for any key a new program drops), with a key none knows, is read as far as the engine's
// own project, which the sample does not put on GitHub, and the command says that and nothing of the keys it did not
// read. Reference: the sample, with the owner's language cut out and a key put in. Fails where the install reads the
// whole settings and so refuses the file for a key it does not need.
#[test]
fn an_install_reads_only_the_keys_it_needs_and_not_the_rest_of_the_settings() {
    let dir = tempfile::tempdir().expect("a directory");
    let settings = dir.path().join("narrow.toml");
    let text = sample().replace("language = \"Chinese\"\n", "");
    assert_ne!(text, sample(), "the sample names the owner's language");
    std::fs::write(&settings, format!("a_key_nothing_reads = 1\n{text}")).expect("settings written");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let out = install(&data, Some(&settings));
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("projects.example: the engine's own project is not on GitHub"),
        "the install did not read the engine's own project: {said}"
    );
    assert!(
        !said.contains("language") && !said.contains("a_key_nothing_reads"),
        "the install judged keys it does not need: {said}"
    );
}

// A key the install does need, missing, is said with the settings' file and the key. Fails where the install goes on
// without the engine's own project's branch.
#[test]
fn an_install_says_which_key_it_needs_is_missing() {
    let dir = tempfile::tempdir().expect("a directory");
    let settings = dir.path().join("short.toml");
    let text = sample().replace("main = \"main\"\n", "");
    assert_ne!(text, sample(), "the sample names the main branch");
    std::fs::write(&settings, text).expect("settings written");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let out = install(&data, Some(&settings));
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("short.toml") && said.contains("main"), "{said}");
}
