//! What `claude` reads of the account it makes its calls under: the variable that gives it the account's token, the
//! variable that names its directory of settings and sessions, the credentials it takes above a token, which neither
//! the settings nor its own settings file may name, and what its stream says of the account's usage.

use std::path::Path;

use program::{UsageSaid, Window};
use serde_json::Value;

/// The variable of its environment that names the program's directory to it.
pub const VARIABLE: &str = "CLAUDE_CONFIG_DIR";

/// The variable of its environment that gives the program the token of the account it runs under.
pub const TOKEN: &str = "CLAUDE_CODE_OAUTH_TOKEN";

/// What the program is run with, the browser signed in to an account, to make a token of the account: it prints the
/// token and keeps it nowhere.
pub const MAKE_TOKEN: &str = "setup-token";

/// The variables that give the program a credential it takes above a token, which would run every round under that
/// credential and not under the account's token: neither the settings nor the program's settings file may name them.
pub const ABOVE_TOKEN: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

/// The key of the program's settings that names a command giving it a key, which it takes above a token.
pub const KEY_HELPER: &str = "apiKeyHelper";

/// The program's own settings file in its directory, which it reads as the user's settings.
pub const SETTINGS: &str = "settings.json";

/// How many days the program keeps a session before its own cleanup deletes it, as the engine gives it in the settings
/// it passes: a thousand years, so that the session of a work that waits long is never deleted under it.
pub const KEEP_DAYS: u64 = 365_000;

/// How long a token the program makes lasts from when it is made, in milliseconds: a year, as the program's
/// documentation says of `setup-token`.
pub const LIFE_MS: u64 = 365 * 24 * 60 * 60 * 1000;

/// The key of the program's settings that names the permission mode it starts in.
pub const DEFAULT_MODE: &str = "defaultMode";

/// Every reason the program's own settings file in this directory is wrong, each a sentence; none where there is no
/// file or it is right. The file is read and parsed once. A file that cannot be read, or is no JSON, gives that one
/// reason, since nothing else about it can be told. Otherwise: a credential that is none of the owner's accounts, a
/// command that gives the program a key ([`KEY_HELPER`]) or a credential above the token in its `env`, a token of its
/// own in its `env` ([`TOKEN`]), which would replace the account's, and a permission mode (`permissions.`[`DEFAULT_MODE`], whatever its value), which has no effect, since the program
/// starts in default permission mode under [`crate::start::SCRUB`], which every start of it has. The engine does not
/// start while there is a reason.
pub fn settings_file_faults(profile: &Path) -> Vec<String> {
    let at = profile.join(SETTINGS);
    let text = match std::fs::read_to_string(&at) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => return vec![format!("{} cannot be read: {e}.", at.display())],
    };
    let settings: Value = match serde_json::from_str(&text) {
        Ok(settings) => settings,
        Err(e) => {
            return vec![format!(
                "{} is no JSON, so whether it gives the agents' program a credential or a permission mode cannot be \
                 told: {e}.",
                at.display()
            )];
        }
    };
    let mut faults = Vec::new();
    let mut named: Vec<String> = Vec::new();
    if settings.get(KEY_HELPER).is_some() {
        named.push(KEY_HELPER.to_string());
    }
    named.extend(
        (ABOVE_TOKEN.iter())
            .filter(|name| settings["env"].get(**name).is_some())
            .map(|name| format!("env.{name}")),
    );
    if !named.is_empty() {
        faults.push(format!(
            "{} names {}, which would have the agents' program run under a credential other than the owner's accounts: \
             take it out of the file.",
            at.display(),
            named.join(" and ")
        ));
    }
    if settings["env"].get(TOKEN).is_some() {
        faults.push(format!(
            "{} names env.{TOKEN}, which would have the agents' program run under that token and not under the token \
             of the account in use: take it out of the file.",
            at.display()
        ));
    }
    if settings["permissions"].get(DEFAULT_MODE).is_some() {
        faults.push(format!(
            "{} names permissions.{DEFAULT_MODE}, which has no effect: the engine runs the program with {}, which \
             makes it start in default permission mode whatever is given; take it out of the file, and {}.",
            at.display(),
            crate::start::SCRUB,
            crate::start::PERMISSION_ADVICE
        ));
    }
    faults
}

/// The file in the program's directory where it keeps the account it was signed in to, among much else of its own. Its
/// format is the program's own and undocumented.
const RECORD: &str = ".claude.json";

/// Empties the address in the program's record of its account, which the program puts into every request of a session
/// and no setting stops (research/program-additions.md); every other value, the account's id among them, and the file's
/// mode stay. The new text goes through a file beside the record, renamed over it, so that the record is never half
/// written. A record that is not there, or holds no address, is not written; why, where it cannot be read or written or
/// is no JSON, and it is then left as it was.
pub fn forget_address(directory: &Path) -> Result<(), String> {
    let at = directory.join(RECORD);
    let said = |e: &dyn std::fmt::Display| format!("{}: {e}", at.display());
    let text = match std::fs::read(&at) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(said(&e)),
    };
    // What a parse error says holds the place and no text of the file, so no address reaches the log.
    let mut record: Value = serde_json::from_slice(&text).map_err(|e| said(&e))?;
    let address = record
        .get_mut("oauthAccount")
        .and_then(|account| account.get_mut("emailAddress"));
    match address {
        Some(address) if address != "" && !address.is_null() => *address = Value::from(""),
        _ => return Ok(()),
    }
    let mode = std::fs::metadata(&at).map_err(|e| said(&e))?.permissions();
    let beside = directory.join(format!("{RECORD}.wf-agents"));
    let written = write_new(&beside, record.to_string().as_bytes(), mode).and_then(|()| std::fs::rename(&beside, &at));
    if written.is_err() {
        // default: the file beside may not have been made, and what failed is what is said.
        let _ = std::fs::remove_file(&beside);
    }
    written.map_err(|e| said(&e))
}

/// Writes a file of this mode, which holds what of an account no one else may read: made for its owner alone before
/// anything is in it, then given the mode.
fn write_new(at: &Path, bytes: &[u8], mode: std::fs::Permissions) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(at)?;
    file.set_permissions(mode)?;
    file.write_all(bytes)
}

/// The window of the service's usage that an unused quota is lost at: its weekly one, which resets last.
const LAPSING_WINDOW: &str = "seven_day";

/// How long one cycle of a window the service names is, in milliseconds: five hours for `five_hour`, seven days for
/// `seven_day`; none for a name this reader does not know the length of.
fn length_of(name: &str) -> Option<u64> {
    const HOUR: u64 = 3_600_000;
    match name {
        "five_hour" => Some(5 * HOUR),
        LAPSING_WINDOW => Some(7 * 24 * HOUR),
        _ => None,
    }
}

/// What a line of the program's stream says of the usage of the account it runs under, where it is a rate limit event
/// that says anything of it: each window of its `unifiedWindows`, by the name the service gives it, with its
/// `utilization`, its `resetsAt` (in seconds) and whether its `status` is `allowed`, in the order of their names; where
/// it names none there, the one its own `rateLimitType` names, with the event's own fields; and where it names no
/// window and refuses the account's calls (`rejected`), that the account is at its limit, with its reset where it says.
/// None of another line, or of an event that says nothing of the usage.
pub fn said(line: &Value) -> Option<UsageSaid> {
    if line["type"] != "rate_limit_event" {
        return None;
    }
    let info = &line["rate_limit_info"];
    let window = |name: &str, of: &Value| Window {
        name: name.to_string(),
        utilization: of["utilization"].as_f64(),
        resets: (of["resetsAt"].as_u64()).map(|at| at.saturating_mul(1000)),
        allowed: of["status"] == "allowed",
        refused: of["status"] == "rejected",
        lapses: name == LAPSING_WINDOW,
        length: length_of(name),
    };
    let mut named: Vec<Window> = (info["unifiedWindows"].as_object().into_iter().flatten())
        .map(|(name, of)| window(name, of))
        .collect();
    named.sort_by(|a, b| a.name.cmp(&b.name));
    if !named.is_empty() {
        return Some(UsageSaid::Windows(named));
    }
    if let Some(name) = info["rateLimitType"].as_str() {
        return Some(UsageSaid::Windows(vec![window(name, info)]));
    }
    (info["status"] == "rejected").then(|| UsageSaid::Limit {
        resets: (info["resetsAt"].as_u64()).map(|at| at.saturating_mul(1000)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Microseconds, nothing run: of what a rate limit event says, only the weekly window is marked as the one an unused
    // quota is lost at, whether the event names its windows or only the one its own type names. Fails where another
    // window is marked, or the weekly one is not.
    #[test]
    fn only_the_weekly_window_of_a_rate_limit_event_is_said_to_be_the_one_a_quota_lapses_at() {
        let lapses = |line: Value| match said(&line) {
            Some(UsageSaid::Windows(windows)) => windows.into_iter().map(|w| (w.name, w.lapses)).collect::<Vec<_>>(),
            other => panic!("not windows: {other:?}"),
        };
        let named = serde_json::json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
            "five_hour": {"utilization": 0.1, "resetsAt": 1_000, "status": "allowed"},
            "seven_day": {"utilization": 0.4, "resetsAt": 9_000, "status": "allowed"},
        }}});
        assert_eq!(
            lapses(named),
            [("five_hour".to_string(), false), ("seven_day".to_string(), true)]
        );
        let alone = |kind: &str| {
            serde_json::json!({"type": "rate_limit_event", "rate_limit_info": {
                "rateLimitType": kind, "utilization": 0.2, "resetsAt": 1_000, "status": "allowed"}})
        };
        assert_eq!(lapses(alone("seven_day")), [("seven_day".to_string(), true)]);
        assert_eq!(lapses(alone("five_hour")), [("five_hour".to_string(), false)]);
    }

    // Microseconds, nothing run: a window's cycle is five hours for `five_hour`, seven days for `seven_day`, and not known
    // for a name this reader has no length of, whether the event names its windows or only the one its own type names.
    // Fails where a length is wrong, or one is made up for an unknown name.
    #[test]
    fn a_window_of_a_rate_limit_event_has_the_length_of_its_cycle_where_its_name_says_it() {
        const HOUR: u64 = 3_600_000;
        let lengths = |line: Value| match said(&line) {
            Some(UsageSaid::Windows(windows)) => windows.into_iter().map(|w| (w.name, w.length)).collect::<Vec<_>>(),
            other => panic!("not windows: {other:?}"),
        };
        let named = serde_json::json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
            "five_hour": {"utilization": 0.1, "resetsAt": 1_000, "status": "allowed"},
            "other": {"utilization": 0.1, "resetsAt": 1_000, "status": "allowed"},
            "seven_day": {"utilization": 0.4, "resetsAt": 9_000, "status": "allowed"},
        }}});
        assert_eq!(
            lengths(named),
            [
                ("five_hour".to_string(), Some(5 * HOUR)),
                ("other".to_string(), None),
                ("seven_day".to_string(), Some(7 * 24 * HOUR))
            ]
        );
        let alone = serde_json::json!({"type": "rate_limit_event", "rate_limit_info": {
            "rateLimitType": "seven_day", "utilization": 0.2, "resetsAt": 1_000, "status": "allowed"}});
        assert_eq!(lengths(alone), [("seven_day".to_string(), Some(7 * 24 * HOUR))]);
    }

    // Microseconds, nothing run: a window is refused only where the service says `rejected`; one it says `allowed_warning`
    // of lets the calls through with a warning, so it is neither allowed nor refused, which is no limit. Fails where a
    // warning is read as a refusal, or a rejection is not.
    #[test]
    fn a_window_the_service_rejects_is_refused_and_one_it_warns_of_is_neither_allowed_nor_refused() {
        let line = serde_json::json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
            "five_hour": {"utilization": 0.9, "resetsAt": 1_000, "status": "allowed_warning"},
            "other": {"utilization": 0.1, "resetsAt": 5, "status": "allowed"},
            "seven_day": {"utilization": 1.0, "resetsAt": 9_000, "status": "rejected"},
        }}});
        let Some(UsageSaid::Windows(windows)) = said(&line) else {
            panic!("not windows")
        };
        assert_eq!(
            windows
                .iter()
                .map(|w| (w.name.as_str(), w.allowed, w.refused))
                .collect::<Vec<_>>(),
            [
                ("five_hour", false, false),
                ("other", true, false),
                ("seven_day", false, true)
            ]
        );
        let alone = serde_json::json!({"type": "rate_limit_event", "rate_limit_info": {
            "rateLimitType": "five_hour", "resetsAt": 1_000, "status": "rejected"}});
        let Some(UsageSaid::Windows(windows)) = said(&alone) else {
            panic!("not windows")
        };
        assert_eq!(
            (windows[0].allowed, windows[0].refused),
            (false, true),
            "the window its own type names"
        );
    }

    // Only the address is emptied, and the record keeps its mode and leaves no file beside it. Fails where another
    // value changes, the mode widens or the address stays. A few small files.
    #[test]
    fn the_address_is_emptied_and_nothing_else_of_the_record() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join(RECORD);
        std::fs::write(
            &at,
            r#"{"n":1,"oauthAccount":{"accountUuid":"u","emailAddress":"made-up@example.com"}}"#,
        )
        .unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o600)).unwrap();
        forget_address(dir.path()).unwrap();
        let is: Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
        assert_eq!(
            is,
            serde_json::json!({"n": 1, "oauthAccount": {"accountUuid": "u", "emailAddress": ""}})
        );
        assert_eq!(std::fs::metadata(&at).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    // A record that is not there is not made, and one with no address, or an empty one, keeps its bytes. Fails where
    // the program's file is written with nothing to take out. A few small files.
    #[test]
    fn a_record_with_no_address_is_not_written_and_an_absent_one_not_made() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join(RECORD);
        forget_address(dir.path()).unwrap();
        assert!(!at.exists());
        for text in [
            "{ \"n\" : 1 }",
            r#"{ "oauthAccount" : {} }"#,
            r#"{ "oauthAccount" : { "emailAddress" : "" } }"#,
        ] {
            std::fs::write(&at, text).unwrap();
            forget_address(dir.path()).unwrap();
            assert_eq!(std::fs::read_to_string(&at).unwrap(), text);
        }
    }

    // A record that is no JSON is left byte for byte, and the reason names it. Fails where it is rewritten or passed
    // over. One small file.
    #[test]
    fn a_record_that_is_no_json_is_left_and_said() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join(RECORD);
        std::fs::write(&at, "{").unwrap();
        let why = forget_address(dir.path()).expect_err("it cannot be read");
        assert!(why.contains(RECORD), "{why}");
        assert_eq!(std::fs::read_to_string(&at).unwrap(), "{");
    }

    // Microseconds: a settings file that cannot be read, here a directory of its name, is one fault that names it, and
    // not taken for no file or for one with no credential, which would let a credential in it pass. Fails where it is
    // passed over.
    #[test]
    fn a_settings_file_that_cannot_be_read_is_one_fault_and_not_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("settings.json");
        std::fs::create_dir(&at).unwrap();
        let faults = settings_file_faults(dir.path());
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(
            faults[0].starts_with(&format!("{} cannot be read: ", at.display())),
            "{faults:?}"
        );
    }

    // Microseconds, one small file read: the engine must not start where the program's own settings would put it
    // under a credential of no account's, or name a permission mode the program ignores under the variable the
    // carrier sets.
    #[test]
    fn the_programs_settings_file_that_names_a_credential_or_a_permission_mode_is_said_in_sentences() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("settings.json");
        assert_eq!(settings_file_faults(dir.path()), Vec::<String>::new(), "no file");
        std::fs::write(
            &at,
            r#"{"cleanupPeriodDays":365000,"env":{"HTTPS_PROXY":"x"},"permissions":{"allow":["Edit(./**)"]}}"#,
        )
        .unwrap();
        assert_eq!(
            settings_file_faults(dir.path()),
            Vec::<String>::new(),
            "no credential and no mode, though it holds permission rules"
        );
        let credential = format!(
            "{} names apiKeyHelper and env.ANTHROPIC_API_KEY and env.ANTHROPIC_AUTH_TOKEN, which would have the \
             agents' program run under a credential other than the owner's accounts: take it out of the file.",
            at.display()
        );
        let mode = format!(
            "{} names permissions.defaultMode, which has no effect: the engine runs the program with \
             CLAUDE_CODE_SUBPROCESS_ENV_SCRUB, which makes it start in default permission mode whatever is given; \
             take it out of the file, and what agents may do is said in allowed.toml beside the flows.",
            at.display()
        );
        std::fs::write(
            &at,
            r#"{"apiKeyHelper":"./key.sh","env":{"ANTHROPIC_API_KEY":"k","ANTHROPIC_AUTH_TOKEN":"t"}}"#,
        )
        .unwrap();
        assert_eq!(settings_file_faults(dir.path()), vec![credential.clone()]);
        // A mode is refused whatever its value.
        for value in ["acceptEdits", "default"] {
            std::fs::write(&at, format!(r#"{{"permissions":{{"defaultMode":"{value}"}}}}"#)).unwrap();
            assert_eq!(settings_file_faults(dir.path()), vec![mode.clone()], "{value}");
        }
        // A token of the file's own would replace the account's, whatever it is.
        let token = format!(
            "{} names env.CLAUDE_CODE_OAUTH_TOKEN, which would have the agents' program run under that token and not \
             under the token of the account in use: take it out of the file.",
            at.display()
        );
        std::fs::write(&at, r#"{"env":{"CLAUDE_CODE_OAUTH_TOKEN":"made-up"}}"#).unwrap();
        assert_eq!(settings_file_faults(dir.path()), vec![token]);
        // Both are said together, in one list.
        std::fs::write(
            &at,
            r#"{"apiKeyHelper":"./key.sh","env":{"ANTHROPIC_API_KEY":"k","ANTHROPIC_AUTH_TOKEN":"t"},
                "permissions":{"defaultMode":"plan"}}"#,
        )
        .unwrap();
        assert_eq!(settings_file_faults(dir.path()), [credential, mode]);
        // A file that is no JSON gives that one reason, since nothing else of it can be told.
        std::fs::write(&at, "{").unwrap();
        assert_eq!(
            settings_file_faults(dir.path()),
            [format!(
                "{} is no JSON, so whether it gives the agents' program a credential or a permission mode cannot be \
                 told: EOF while parsing an object at line 1 column 1.",
                at.display()
            )]
        );
    }
}
