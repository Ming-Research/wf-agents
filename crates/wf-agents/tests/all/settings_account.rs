//! `wf-agents settings check` asks the agents' program under an account, run as the command over a data directory whose
//! store records the accounts: the one named with `--account`, else the one the store says is in use, else none. The
//! reference is the store's own record of what was added and taken (decision no-default-credential: with none in use
//! nothing runs under a credential of another's).

use std::path::{Path, PathBuf};
use std::process::Command;

use store::{AccountAct, AccountKind, AccountRecord, AccountTaker, Storage, Store};

/// The check of the sample's settings over this data directory, asked under this account where one is named, as the
/// words it said on its standard error.
fn said(data: &Path, settings: &Path, account: Option<&str>) -> String {
    let flows = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command.args(["settings", "check", "--flow"]).arg(flows);
    command.arg("--data").arg(data).arg("--settings").arg(settings);
    if let Some(name) = account {
        command.args(["--account", name]);
    }
    let out = command.output().expect("the command runs");
    String::from_utf8_lossy(&out.stderr).into_owned()
}

// The account the check is asked under is the store's: with `--account` the one named, which must have been added and
// not removed; without it the one in use; and with none in use, none, said so. Each is in the words of the check. Fails
// where an account that was never added is asked under, the account in use is not the one asked under, an account added
// but never taken is run under, or one added for another program than the settings name is the one in use, or is named
// as no account added, or is run under the program in use. The command is run six times, two for the account of the
// other program: its two ways of asking each read the accounts, and neither is run by any other test.
#[test]
fn the_check_asks_the_program_under_the_account_named_else_the_one_in_use_else_none() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    std::fs::write(data.join("installation"), "00000000-0000-0000-0000-000000000000\n").expect("the installation's id");
    let settings = dir.path().join("install.toml");
    std::fs::write(&settings, include_str!("../../../carry/install.sample.toml")).expect("written");
    let mut store = Store::open(data.join(store::FILE)).expect("the store opens");
    let record = |name: &str, what: AccountAct, at: u64| AccountRecord {
        name: name.to_string(),
        what,
        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
        program: (what == AccountAct::Added).then(|| "claude".to_string()),
        at: work::Time(1_795_000_000_000 + at),
        taker: AccountTaker::Owner,
        left_resets: None,
    };
    store.keep_account(&record("work", AccountAct::Added, 0)).expect("kept");
    drop(store);
    // Added and never taken: none is in use.
    assert!(
        said(&data, &settings, None).contains("under no account"),
        "an account added and not taken is run under"
    );
    let mut store = Store::open(data.join(store::FILE)).expect("the store opens");
    store
        .keep_account(&record("work", AccountAct::Taken, 1000))
        .expect("kept");
    drop(store);
    let in_use = said(&data, &settings, None);
    assert!(in_use.contains("under the account work"), "{in_use}");
    let never = said(&data, &settings, Some("never"));
    assert!(never.contains("no account named never is added"), "{never}");
    assert!(!never.contains("under the account never"), "{never}");
    let named = said(&data, &settings, Some("work"));
    assert!(named.contains("under the account work"), "{named}");
    // An account added and taken later for another program than the sample's is not the one in use, which is of the
    // program the settings run; and the check may be asked under it, naming it: it is the account of codex, whose
    // table the sample does not give, which is said and not taken for an account that was never added.
    let mut store = Store::open(data.join(store::FILE)).expect("the store opens");
    let elsewhere = |what: AccountAct, at: u64| AccountRecord {
        program: (what == AccountAct::Added).then(|| "codex".to_string()),
        ..record("other", what, at)
    };
    store.keep_account(&elsewhere(AccountAct::Added, 2000)).expect("kept");
    store.keep_account(&elsewhere(AccountAct::Taken, 3000)).expect("kept");
    drop(store);
    let still = said(&data, &settings, None);
    assert!(still.contains("under the account work"), "{still}");
    let asked = said(&data, &settings, Some("other"));
    assert!(!asked.contains("no account named other is added"), "{asked}");
    assert!(
        asked.contains("the account other was added for the program codex"),
        "{asked}"
    );
}
