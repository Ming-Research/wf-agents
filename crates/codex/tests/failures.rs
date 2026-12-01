//! What `codex` says as a turn fails for a cause the trials of #530 did not meet, read into its kind as the carrier
//! reads it: the words of the stream's failed turn, through the program's reader and its words.
//!
//! The reference is Codex's own source at the version the crate runs, `rust-v0.172.0` of `openai/codex`:
//! `codex-rs/protocol/src/error.rs` gives the words each error is printed in (its `#[error(...)]` attributes), which
//! `codex exec --json` prints as the message of its `error` and `turn.failed` lines, as t6's runs show; and
//! `to_codex_protocol_error` in the same file gives the class Codex itself puts each error in.

#[macro_use]
extern crate test_support;

use program::{Failure, Program, Reader};
use serde_json::json;

/// The words beside the flows.
fn words() -> flow::agents::ProgramWords {
    flow::agents::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow"))
        .expect("the words beside the flows read")
        .cost
        .program
}

/// The kind the program's words tell of a stream whose turn failed with this message, as `codex exec --json` prints
/// it: an `error` line and then `turn.failed`, after the thread and the turn began.
fn kind_of(message: &str) -> Option<Failure> {
    let mut read = codex::read::Read::default();
    for line in [
        json!({ "type": "thread.started", "thread_id": "01a226b0-5ef3-7b83-b201-176eaff62b2b" }),
        json!({ "type": "turn.started" }),
        json!({ "type": "error", "message": message }),
        json!({ "type": "turn.failed", "error": { "message": message } }),
    ] {
        read.line(line.to_string().as_bytes());
    }
    let no = read.returned(&words()).expect_err("a failed turn holds no return");
    assert_eq!(no.report, message, "the report is what the program said");
    codex::Codex.words(&no.report)
}

// An account's API key whose quota or credit is spent fails a turn in the words of Codex's `QuotaExceeded`, which
// Codex itself classes with a usage limit (`CodexErrorInfo::UsageLimitExceeded`, as it does a ChatGPT plan's "You've
// hit your usage limit"); the crate's accounts are API keys alone, so this is the usage limit its rounds meet. A model
// at capacity fails in the words of `ServerOverloaded`, and a fault of the service in those of `InternalServerError`,
// both the service not serving the round; a session past its model's window in those of `ContextWindowExceeded`, a
// prompt too long. Fails where the crate looks only for the API's own codes (`server_overloaded`,
// `context_length_exceeded`) or a ChatGPT plan's words, which Codex does not print for these: the kind is then told by
// nothing, and each work's round is paused on its own as a failure of no kind, instead of every work waiting once.
#[test]
fn the_words_codex_prints_for_a_spent_quota_an_overload_and_a_full_window_tell_their_kinds() {
    for (message, kind) in [
        (
            "Quota exceeded. Check your plan and billing details.",
            Failure::UsageLimit,
        ),
        (
            "Selected model is at capacity. Please try a different model.",
            Failure::Unavailable,
        ),
        (
            "We\u{2019}re currently experiencing high demand, which may cause temporary errors.",
            Failure::Unavailable,
        ),
        (
            "Codex ran out of room in the model's context window. Start a new thread or clear earlier history before \
             retrying.",
            Failure::PromptTooLong,
        ),
    ] {
        assert_eq!(kind_of(message), Some(kind), "{message}");
    }
}
