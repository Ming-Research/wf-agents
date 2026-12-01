//! The account the agents' program makes its calls under, as the carrier gives it. The owner adds accounts, each a
//! name and a long-lived token the program makes, kept in the login keychain ([`crate::keychain`]); the account in use
//! is the engine's own state, handed out with every round, and the program is given the token of the account a call
//! runs under in a variable of its environment that the program names ([`program::Program::token`]). The program runs
//! under no credential but the owner's accounts (decision no-default-credential): a round and a keep-warm ping under
//! the account in use, a fork under its session's account or the one in use, a look under each account added, and the
//! check of a token under that token, before it is kept. With no account in use, a round, a ping or a fork is given no
//! token, and nothing of the program's is run.
//!
//! The program's directory of settings and sessions is the engine's, [`PROFILE`] in the data directory, which holds the
//! program's sessions under every account; the program is given it in a variable of its own, and its settings there
//! may name no credential and no permission mode, as the program says ([`program::Program::directory_faults`]). What
//! the service says of an account's usage the program's stream carries, as its reader says ([`program::Said::Usage`]).
//!
//! The program's home is the engine's too, [`HOME`] in the data directory, empty: whatever a command the program runs
//! looks for under `$HOME`, such as the owner's login of `gh`, is not there (decision agents-have-a-home-of-their-own).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use service::{Token, Tokens};

/// The program's directory of settings and sessions, in the data directory: the engine keeps it, and makes it where it
/// is missing (decision the-programs-directory-is-the-engines).
pub const PROFILE: &str = "profile";

/// The program's directory of settings and sessions in this data directory.
pub fn profile(data: &Path) -> PathBuf {
    data.join(PROFILE)
}

/// The home every start of the program is given in the data directory, in place of the owner's: the engine keeps it, and
/// makes it where it is missing (decision agents-have-a-home-of-their-own).
pub const HOME: &str = "home";

/// The home the program is given in this data directory.
pub fn home(data: &Path) -> PathBuf {
    data.join(HOME)
}

/// The token of the account of this name, as what keeps the tokens gives it, off the threads that carry the rounds; or
/// why it cannot be given, in the words of what keeps it, or, with no account named, in the words `none` beside the
/// flows say that none is in use.
pub async fn token_of(tokens: &Arc<dyn Tokens>, account: Option<&str>, none: &str) -> Result<Token, String> {
    let Some(name) = account else {
        return Err(none.to_string());
    };
    let (tokens, named) = (tokens.clone(), name.to_string());
    let given = tokio::task::spawn_blocking(move || tokens.token(&named)).await;
    match given {
        Ok(Ok(token)) => Ok(token),
        Ok(Err(why)) => Err(format!("the token of the account {name} could not be read: {why}")),
        Err(e) => Err(format!("the token of the account {name} could not be read: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use driver::{Said, Window};
    use serde_json::Value;
    use work::Time;

    use super::*;

    /// What a line of Claude's stream says of the usage of the account it runs under, as the engine knows usage.
    fn said(line: &Value) -> Option<Said> {
        claude::account::said(line).map(crate::cli::usage)
    }

    /// What the flow's words say where no account is in use.
    const NONE: &str = "No account is in use: choose one on the Settings view.";

    // A few milliseconds: a thread of the runtime's blocking pool. It guards that a token is given only of the account
    // named, and that no words say it.
    #[tokio::test]
    async fn a_token_is_given_of_the_account_named_and_none_without_one_and_its_lack_is_said_without_it() {
        let kept = service::KeptTokens::new();
        kept.keep("work", &Token::new("sk-ant-oat01-secret".to_string()))
            .unwrap();
        let tokens: Arc<dyn Tokens> = Arc::new(kept);
        assert_eq!(token_of(&tokens, None, NONE).await, Err(NONE.to_string()));
        let given = token_of(&tokens, Some("work"), NONE).await.expect("a token");
        assert_eq!(given.secret(), "sk-ant-oat01-secret");
        let lacking = token_of(&tokens, Some("home"), NONE).await.unwrap_err();
        assert_eq!(
            lacking,
            "the token of the account home could not be read: no token is kept under the name home"
        );
    }

    // Microseconds, nothing run: the only reading of the service's word on an account's usage.
    #[test]
    fn a_rate_limit_event_says_each_window_of_usage_as_the_service_gives_it_or_the_limit_where_it_names_none() {
        // As a round kept under the data directory's rounds has it, with a second window beside it.
        let event: Value = serde_json::from_str(
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"seven_day":{"utilization":0.67,"resetsAt":1795129200,"status":"allowed"},"five_hour":{"utilization":0.9,"resetsAt":1795000000,"status":"allowed_warning"}}}}"#,
        )
        .unwrap();
        assert_eq!(
            said(&event),
            Some(Said::Windows(vec![
                Window {
                    name: "five_hour".to_string(),
                    utilization: Some(0.9),
                    resets: Some(Time(1_795_000_000_000)),
                    allowed: false,
                },
                Window {
                    name: "seven_day".to_string(),
                    utilization: Some(0.67),
                    resets: Some(Time(1_795_129_200_000)),
                    allowed: true,
                },
            ]))
        );
        // An event that refuses names its window by its own fields.
        let refused: Value = serde_json::from_str(
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1793394000,"rateLimitType":"seven_day"}}"#,
        )
        .unwrap();
        assert_eq!(
            said(&refused),
            Some(Said::Windows(vec![Window {
                name: "seven_day".to_string(),
                utilization: None,
                resets: Some(Time(1_793_394_000_000)),
                allowed: false,
            }]))
        );
        // One that refuses and names no window says the account is at its limit, with its reset.
        let limit: Value = serde_json::from_str(
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1793394000}}"#,
        )
        .unwrap();
        assert_eq!(
            said(&limit),
            Some(Said::Limit {
                resets: Some(Time(1_793_394_000_000))
            })
        );
        for none in [
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}"#,
            r#"{"type":"result","rate_limit_info":{"rateLimitType":"seven_day"}}"#,
        ] {
            assert_eq!(said(&serde_json::from_str(none).unwrap()), None, "{none}");
        }
    }
}
