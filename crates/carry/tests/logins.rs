//! The login directory of an account of a login (`carry::account::Logins`), and the command the Settings view gives
//! the owner to sign in in it. The oracles are the shell's own, which runs the command as the owner's terminal does (its
//! quoting and its brace expansion, as `bash`'s manual gives them), and the filesystem's: a link is a link, and a
//! directory taken away takes away what it holds. None is the engine's earlier output.

#[macro_use]
extern crate test_support;

use std::collections::BTreeSet;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use carry::account::{Logins, profile};

/// The login directories of Codex's command line under this data directory.
fn logins(data: &Path) -> Arc<Logins> {
    let program: Arc<dyn program::Program> = Arc::new(codex::Codex);
    Logins::new(data, &program, "codex").expect("codex has accounts of a login")
}

/// What a terminal does with the command the page gives for the account `plan`, as `bash` runs it: the directory it
/// made, as the stand-in for the program named it in `CODEX_HOME`, and the other entries it made beside the data
/// directory. The stand-in is the only `codex` on the `PATH`.
fn signed_in_by_the_command(base: &Path, data_name: &str) -> (PathBuf, Option<PathBuf>, BTreeSet<String>) {
    let data = base.join(data_name);
    std::fs::create_dir_all(&data).unwrap();
    let tools = tempfile::tempdir().unwrap();
    let out = tools.path().join("home");
    let stand_in = tools.path().join("codex");
    std::fs::write(
        &stand_in,
        "#!/bin/sh\nprintf '%s' \"$CODEX_HOME\" > \"$STAND_IN_OUT\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&stand_in, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    // The page puts the name typed where the command says `{name}`.
    let command = logins(&data).command().replace("{name}", "plan");
    let output = Command::new("bash")
        .arg("-c")
        .arg(&command)
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", tools.path().display()))
        .env("STAND_IN_OUT", &out)
        .current_dir(base)
        .output()
        .expect("bash runs");
    assert!(
        output.status.success(),
        "{command}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let named = std::fs::read_to_string(&out).ok().map(PathBuf::from);
    let beside: BTreeSet<String> = std::fs::read_dir(base)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    (data.join("logins").join("plan"), named, beside)
}

// A few milliseconds for each path: the command the page gives, run by a shell, makes the directory of the account
// under the data directory and names that same directory to the program, whatever the data directory's own name holds:
// a space, a quote, a dollar, a brace, a semicolon, a glob or a parenthesis. A shell reads the unquoted braces of
// `{b,c}` as two words, and the command would make two directories that are not the data directory's, and name a third
// that is not there. Fails where a path is left unquoted that the shell reads as more than itself.
#[test]
fn the_command_that_signs_a_login_in_makes_and_names_the_directory_whatever_the_data_directory_is_called() {
    for data_name in [
        "plain", "my data", "it's", "$HOME", "a{b,c}d", "a;b", "a&b", "a*b", "a(b)", "a\"b", "#hash",
    ] {
        let base = tempfile::tempdir().unwrap();
        let (dir, named, beside) = signed_in_by_the_command(base.path(), data_name);
        assert!(
            dir.is_dir(),
            "{data_name:?}: the directory of the account is not made at {dir:?}"
        );
        assert_eq!(
            named,
            Some(dir),
            "{data_name:?}: the program is not told the directory made"
        );
        let only_the_data: BTreeSet<String> = [data_name.to_string()].into();
        assert_eq!(
            beside, only_the_data,
            "{data_name:?}: the command made other entries beside the data directory"
        );
    }
}

// A few filesystem calls: the directory of an account that already holds a `sessions` link to some other place, as one
// moved with an earlier data directory or made by hand does, is not left as it is: its sessions would be kept where no
// other account finds them, which is why a `sessions` of its own is refused. It is refused, or pointed at the engine's
// sessions. Fails where it is let through as it is.
#[test]
fn a_directory_whose_sessions_link_goes_elsewhere_is_refused_or_linked_to_the_engines_sessions() {
    let data = tempfile::tempdir().unwrap();
    let logins = logins(data.path());
    let dir = logins.dir("plan");
    std::fs::create_dir_all(&dir).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    symlink(elsewhere.path(), dir.join("sessions")).unwrap();
    if logins.prepare("plan").is_ok() {
        let engines = profile(data.path()).join("sessions");
        assert_eq!(
            std::fs::canonicalize(dir.join("sessions")).unwrap(),
            std::fs::canonicalize(engines).unwrap(),
            "a login's sessions are kept where no other account finds them"
        );
    }
}

// A few filesystem calls: where the owner made the login directory a link to a directory of their own, the account's
// removal takes the link away and leaves what it names, as the engine's own `sessions` link is left. Fails where the
// directory named by the link is emptied.
#[test]
fn removing_an_account_whose_directory_is_a_link_takes_the_link_and_leaves_what_it_names() {
    let data = tempfile::tempdir().unwrap();
    let logins = logins(data.path());
    let theirs = tempfile::tempdir().unwrap();
    std::fs::write(theirs.path().join("auth.json"), "{}").unwrap();
    std::fs::create_dir_all(data.path().join("logins")).unwrap();
    symlink(theirs.path(), logins.dir("plan")).unwrap();
    assert_eq!(logins.remove("plan"), Ok(()));
    assert!(
        std::fs::symlink_metadata(logins.dir("plan")).is_err(),
        "the link is still there"
    );
    assert_eq!(std::fs::read_to_string(theirs.path().join("auth.json")).unwrap(), "{}");
}
