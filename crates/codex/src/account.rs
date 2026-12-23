//! What `codex` reads of the account it makes its calls under: the variable that gives it the account's API key, the
//! variable that names its directory of settings and sessions, the variables it reads itself, and what in its directory
//! would run a round under something other than the owner's account or the flow's rules.

use std::path::Path;

/// The variable of its environment that names the program's directory to it.
pub const VARIABLE: &str = "CODEX_HOME";

/// The variable of its environment that gives the program the API key of the account it runs under: the program takes
/// it before every other credential, its directory's sign-in among them (#447, section 2; #530, t6 `bad_api_key`).
pub const TOKEN: &str = "CODEX_API_KEY";

/// The starts of the names of the variables the program reads itself: its own, and those of OpenAI's service, its
/// endpoint and its keys among them. Neither the settings nor a project's declaration may give one, and none reaches a
/// command its model runs.
pub const OWN: [&str; 2] = ["CODEX_", "OPENAI_"];

/// The variables that give the program a credential that is no account's: neither the settings nor a project's
/// declaration may give them.
pub const CREDENTIALS: [&str; 2] = ["OPENAI_API_KEY", "CODEX_ACCESS_TOKEN"];

/// The files in the program's directory that would change a round past the engine's arguments: a sign-in, which would
/// be a credential of no account's where a round had no key, the guides the program reads into every session itself,
/// which the engine gives the session in its system prompt instead, and a file of hooks, which the program runs in every
/// session. Its settings file the engine has it ignore (`--ignore-user-config`), and its rules (`--ignore-rules`).
pub const REFUSED: [&str; 4] = ["auth.json", "AGENTS.md", "AGENTS.override.md", HOOKS];

/// The file in a login directory that holds the sign-in, which the program writes as the owner signs in and renews
/// itself (`cli_auth_credentials_store` as it is by default, `file`).
pub const LOGIN_FILE: &str = "auth.json";

/// The file of hooks in the program's directory, which the program runs in every session: it has no switch that stops
/// them and keeps the engine's own (research/program-additions.md).
const HOOKS: &str = "hooks.json";

/// What may be in no directory a round runs with, a login's among them, each with what it would do there: a guide the
/// program reads from its directory into every session itself, which the engine gives the session in its system prompt
/// instead, and the file of hooks.
pub const UNGIVEN: [(&str, &str); 3] = [
    ("AGENTS.md", GUIDE),
    ("AGENTS.override.md", GUIDE),
    (HOOKS, "a file of hooks the agents' program would run in every session"),
];

/// What a guide in a directory of the program's would do.
const GUIDE: &str = "a guide every session of the agents' program would read past its system prompt";

/// The sentence the page shows under the form that adds an account.
pub const ADDING: &str = "Make an API key on OpenAI's API keys page (platform.openai.com/api-keys) for the account, and \
     paste it: it has no end, and lasts until it is deleted there.";

/// Every reason a login directory of an account is wrong, each a sentence: each file of [`UNGIVEN`] it holds. Its
/// sign-in file is no fault there.
pub fn login_faults(directory: &Path) -> Vec<String> {
    (UNGIVEN.iter())
        .map(|(name, would)| (directory.join(name), would))
        .filter(|(at, _)| at.exists())
        .map(|(at, would)| format!("{} is {would}. Move it out of the login directory.", at.display()))
        .collect()
}

/// Every reason the program's directory is wrong, each a sentence: each file of [`REFUSED`] it holds.
pub fn directory_faults(directory: &Path) -> Vec<String> {
    (REFUSED.iter())
        .map(|name| directory.join(name))
        .filter(|at| at.exists())
        .map(|at| {
            format!(
                "{} would give the agents' program what the engine does not: a sign-in of no account's, a guide every \
                 session reads past its system prompt, or hooks every session runs. Move it out of the directory.",
                at.display()
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // A directory holding a sign-in or a guide of the program's own is refused, each by its file; one that holds only
    // the program's settings and its sessions is not. Fails where a sign-in left in the directory would run rounds
    // under no account of the owner's, or a guide would reach every session unseen.
    #[test]
    fn a_directory_with_a_sign_in_or_a_guide_is_refused_and_one_with_settings_and_sessions_is_not() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.toml"), "model = \"x\"\n").unwrap();
        std::fs::create_dir(dir.path().join("sessions")).unwrap();
        assert_eq!(directory_faults(dir.path()), Vec::<String>::new());
        for name in REFUSED {
            std::fs::write(dir.path().join(name), "{}").unwrap();
            let faults = directory_faults(dir.path());
            assert!(faults.iter().any(|fault| fault.contains(name)), "{name}: {faults:?}");
            std::fs::remove_file(dir.path().join(name)).unwrap();
        }
    }

    // The program runs the hooks of `hooks.json` in its directory in every session, past `--ignore-user-config`
    // (research/program-additions.md). Fails where a directory that holds the file is not refused by its name.
    #[test]
    fn a_directory_with_a_file_of_hooks_is_refused_as_the_programs_and_as_a_logins() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("hooks.json"), "{}").unwrap();
        for faults in [directory_faults(dir.path()), login_faults(dir.path())] {
            assert!(faults.len() == 1 && faults[0].contains("hooks.json"), "{faults:?}");
        }
    }

    // A login directory holds the sign-in, which is no fault there as it is in the engine's own directory, and a guide
    // the program would read into every session, which is. Fails where the sign-in of a login is refused, or a guide
    // is let through.
    #[test]
    fn a_login_directory_with_a_sign_in_is_right_and_one_with_a_guide_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(LOGIN_FILE), "{}").unwrap();
        std::fs::create_dir(dir.path().join("sessions")).unwrap();
        assert_eq!(login_faults(dir.path()), Vec::<String>::new());
        for name in UNGIVEN.map(|(name, _)| name) {
            std::fs::write(dir.path().join(name), "guide").unwrap();
            let faults = login_faults(dir.path());
            assert!(faults.len() == 1 && faults[0].contains(name), "{name}: {faults:?}");
            std::fs::remove_file(dir.path().join(name)).unwrap();
        }
        assert!(!login_faults(dir.path()).iter().any(|f| f.contains(LOGIN_FILE)));
    }
}
