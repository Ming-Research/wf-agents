//! The agents' program's directory of settings and sessions, `profile` in the data directory, and what keeps the engine
//! from starting over it: a credential its settings file gives the program runs every round under that credential and
//! not under the owner's account (decision no-default-credential). The reference is that decision, which the owner
//! made: with no account in use nothing runs, and no sign-in stands in for one.

use std::path::Path;
use std::sync::Arc;

use program::Program;

/// The carriers made over this data directory as the engine makes them at its start, with the program the sample names
/// and the tokens kept in memory: why they are not made, or nothing where they are.
fn made_over(data: &Path) -> Result<(), String> {
    let programs = carry::Registry::new(vec![Arc::new(claude::Claude)], claude::NAME).expect("one program");
    let settings =
        carry::Settings::read(include_str!("../../install.sample.toml"), &programs).expect("the sample reads");
    let beside = repo_flows::beside();
    carry::carriers_keeping(
        settings,
        programs,
        data,
        beside,
        &[],
        Arc::new(service::KeptTokens::new()),
    )
    .map(|_| ())
}

/// The data directory, with the program's settings file holding this text.
fn with_settings(text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a directory");
    let profile = carry::account::profile(dir.path());
    std::fs::create_dir_all(&profile).expect("the directory of the program");
    std::fs::write(profile.join("settings.json"), text).expect("the settings file");
    dir
}

// A settings file of the program that names a command giving it a key, or a key of its own in its environment, keeps
// the carriers from being made, and the words name the file and what it names. One that names neither is not refused
// for its credential. Fails where the engine starts over a file that gives the program a credential.
#[test]
fn a_settings_file_of_the_program_that_gives_it_a_credential_keeps_the_carriers_from_being_made() {
    for (text, named) in [
        (r#"{"apiKeyHelper": "echo key"}"#, "apiKeyHelper"),
        (r#"{"env": {"ANTHROPIC_API_KEY": "key"}}"#, "env.ANTHROPIC_API_KEY"),
        (
            r#"{"env": {"ANTHROPIC_AUTH_TOKEN": "token"}}"#,
            "env.ANTHROPIC_AUTH_TOKEN",
        ),
    ] {
        let dir = with_settings(text);
        let why = made_over(dir.path()).expect_err("the carriers are not made");
        assert!(why.contains("settings.json") && why.contains(named), "{text}: {why}");
        assert!(
            why.contains("a credential other than the owner's accounts"),
            "{text}: {why}"
        );
    }
    let dir = with_settings("{}");
    let said = made_over(dir.path()).err().unwrap_or_default();
    assert!(!said.contains("settings.json"), "{said}");
}

// Each program the binary registers refuses its own directory where it holds what would give it a sign-in of no
// account's: Claude's settings file naming a key, Codex's sign-in file. A directory with neither is not refused. Fails
// where a program's refusal is not wired to the trait the carriers ask.
#[test]
fn each_program_refuses_a_directory_that_gives_it_a_credential_of_no_account() {
    let dir = with_settings(r#"{"apiKeyHelper": "echo key"}"#);
    let profile = carry::account::profile(dir.path());
    assert_eq!(claude::Claude.directory_faults(&profile).len(), 1);
    let dir = tempfile::tempdir().expect("a directory");
    assert_eq!(claude::Claude.directory_faults(dir.path()), Vec::<String>::new());
    assert_eq!(codex::Codex.directory_faults(dir.path()), Vec::<String>::new());
    std::fs::write(dir.path().join("auth.json"), "{}").expect("a sign-in");
    let faults = codex::Codex.directory_faults(dir.path());
    assert!(faults.len() == 1 && faults[0].contains("auth.json"), "{faults:?}");
}

// The program puts the address of its account record into every session, so the carriers leave it empty as they are
// made, every other value as it was, and a record that cannot be read does not keep them from being made
// (research/program-additions.md). The address is made up. Fails where the address stays, another value changes, or
// an unreadable record stops the engine.
#[test]
fn the_carriers_leave_no_address_in_the_programs_account_record() {
    let dir = with_settings("{}");
    let record = carry::account::profile(dir.path()).join(".claude.json");
    let was = r#"{"numStartups":3,"oauthAccount":{"accountUuid":"u-1","emailAddress":"made-up@example.com"}}"#;
    std::fs::write(&record, was).expect("the record");
    made_over(dir.path()).expect("the carriers are made");
    let is: serde_json::Value = serde_json::from_slice(&std::fs::read(&record).expect("the record")).expect("JSON");
    let now = serde_json::json!({"numStartups": 3, "oauthAccount": {"accountUuid": "u-1", "emailAddress": ""}});
    assert_eq!(is, now);

    let dir = with_settings("{}");
    let record = carry::account::profile(dir.path()).join(".claude.json");
    std::fs::write(&record, "{").expect("the record");
    made_over(dir.path()).expect("the carriers are made");
    assert_eq!(std::fs::read_to_string(&record).expect("the record"), "{");
}
