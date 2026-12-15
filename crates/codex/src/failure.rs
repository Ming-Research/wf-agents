//! What `codex` says of a failure, read into its kind: the words it said as runs of version 0.172.0 failed (#530, t6),
//! and those its source at that version prints for the failures no trial reached (`codex-rs/protocol/src/error.rs` of
//! `openai/codex` at `rust-v0.172.0`, each error's `#[error(...)]`, and the messages of a sign-in that cannot be
//! renewed in `codex-rs/login/src/auth/manager.rs`).

use decide::run::Failure;
use program::Begin;

/// What the program says on its standard error, printing nothing, where a session gone on in is not there.
pub const NO_SESSION: &str = "no rollout found";

/// The words that tell each kind, in the order they are looked for.
///
/// A usage limit is a plan's (`UsageLimitReached`), an API key's spent quota or credit (`QuotaExceeded`), which Codex
/// itself classes with it, and the spend limit of an API key, project or organization (`APISpendLimitExceeded`): each
/// lifts once the billing allows the key more, not by anything a retry does, as a plan's limit resets. A model at
/// capacity (`ServerOverloaded`) and a fault of the service (`InternalServerError`) are the service not serving; a
/// session past its model's window (`ContextWindowExceeded`) is a prompt too long. The API's own codes are among the
/// body of an answer of an unexpected status, which the program prints. A sign-in that cannot be renewed (its refresh
/// token expired, used already, revoked, unknown, or of an account the file no longer holds) is a command line that
/// cannot run, which the owner mends by signing in again, as a key the service refuses is.
const KINDS: [(&str, Failure); 21] = [
    (decide::run::CODEX_SAFETY_REFUSAL, Failure::Flagged),
    ("hit your usage limit", Failure::UsageLimit),
    ("usage_limit_reached", Failure::UsageLimit),
    (
        "Quota exceeded. Check your plan and billing details.",
        Failure::UsageLimit,
    ),
    ("has reached its spend limit", Failure::UsageLimit),
    ("model is not supported", Failure::NoModel),
    ("model_not_found", Failure::NoModel),
    ("Input exceeds the maximum length", Failure::PromptTooLong),
    ("context_length_exceeded", Failure::PromptTooLong),
    ("ran out of room in the model's context window", Failure::PromptTooLong),
    ("waiting for network", Failure::Offline),
    ("error sending request", Failure::Offline),
    ("server_overloaded", Failure::Unavailable),
    ("Selected model is at capacity", Failure::Unavailable),
    ("currently experiencing high demand", Failure::Unavailable),
    ("401 Unauthorized", Failure::CannotRun),
    ("because your refresh token has expired", Failure::CannotRun),
    ("because your refresh token was already used", Failure::CannotRun),
    ("because your refresh token was revoked", Failure::CannotRun),
    (
        "because you have since logged out or signed in to another account",
        Failure::CannotRun,
    ),
    (
        "Your access token could not be refreshed. Please log out and sign in again.",
        Failure::CannotRun,
    ),
];

/// The kind the words of what the program reported tell; none where they tell none.
pub fn words(report: &str) -> Option<Failure> {
    KINDS
        .iter()
        .find(|(said, _)| report.contains(said))
        .map(|(_, kind)| *kind)
}

/// Whether what the program said on its standard error, printing nothing, means the session cannot be begun or gone on
/// in the way `begin` says: a session it begins it names itself, so only one gone on in can be missing.
pub fn refuses(begin: Begin, said: &str) -> bool {
    begin == Begin::Resume && said.contains(NO_SESSION)
}

/// The status the service answered a failed call with, as the program's words quote it.
pub fn status(said: &str) -> Option<u16> {
    let (_, after) = said.split_once("unexpected status ")?;
    // default: words that quote no number after the status tell none, and the kind is then read from the words alone.
    after.split_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_provider_safety_refusal_is_classified() {
        assert_eq!(
            words("The command line's result is an error: This content was flagged for possible cybersecurity risk."),
            Some(Failure::Flagged)
        );
    }

    /// What a failed run of #530's t6 said, the last of its stream's errors or, where it printed none, its standard
    /// error.
    fn said(label: &str) -> String {
        let text = match label {
            "bad_api_key" => include_str!("../../../research/codex-trials/results/t6/bad_api_key.json"),
            "bad_model" => include_str!("../../../research/codex-trials/results/t6/bad_model.json"),
            "too_many_characters" => include_str!("../../../research/codex-trials/results/t6/too_many_characters.json"),
            "unknown_session" => include_str!("../../../research/codex-trials/results/t6/unknown_session.json"),
            "no_network" => include_str!("../../../research/codex-trials/results/t6/no_network.json"),
            _ => panic!("{label}"),
        };
        let run: serde_json::Value = serde_json::from_str(text).expect("a run's record");
        let failed = (run["events"].as_array().into_iter().flatten())
            .rev()
            .find_map(|event| event["error"]["message"].as_str().or(event["message"].as_str()));
        failed.map_or_else(
            || run["stderr"].as_str().unwrap_or_default().to_string(),
            str::to_string,
        )
    }

    // Each failure t6 met reads as its kind: a key refused as one the program cannot run under, a model it has not as
    // no model, a message too long as a prompt too long, and a network lost as offline; a session gone on in that is
    // not there is a refused resume. Fails where a kind is told from words the program does not say.
    #[test]
    fn each_failure_the_trials_met_reads_as_its_kind() {
        assert_eq!(status(&said("bad_api_key")), Some(401));
        assert_eq!(words(&said("bad_api_key")), Some(Failure::CannotRun));
        assert_eq!(words(&said("bad_model")), Some(Failure::NoModel));
        assert_eq!(words(&said("too_many_characters")), Some(Failure::PromptTooLong));
        assert_eq!(words(&said("no_network")), Some(Failure::Offline));
        assert!(refuses(Begin::Resume, &said("unknown_session")));
        assert!(!refuses(Begin::New, &said("unknown_session")));
        assert_eq!(
            words("You've hit your usage limit. Try again later."),
            Some(Failure::UsageLimit)
        );
        assert_eq!(words("all is well"), None);
    }

    // The spend limit of an API key, a project or an organization, in the words Codex's source prints it in
    // (`APISpendLimitExceeded`, "Your API {} has reached its spend limit."), is a usage limit: the engine waits it out,
    // or moves to another account where the owner lets it, as at a plan's limit (decision
    // a-failure-is-handled-by-its-kind). Fails where it tells no kind, and each work pauses on its own. Microseconds.
    #[test]
    fn a_spent_limit_of_a_key_a_project_or_an_organization_is_a_usage_limit() {
        for scope in ["key", "project", "organization"] {
            let said = format!("Your API {scope} has reached its spend limit.");
            assert_eq!(words(&said), Some(Failure::UsageLimit), "{said}");
        }
    }
}
