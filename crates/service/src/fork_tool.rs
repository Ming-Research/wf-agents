//! The tool `fork`: a cell asks a fork of a round of the session of a work a question, and is given what the fork
//! wrote in the block it named. The request is read here and the result is worded here, from the texts of
//! `agents/tools/fork.toml`; the fork itself is asked as the command line asks it ([`crate::Handle::fork`]).

use std::collections::BTreeMap;

use flow::agents::{Tool, fill};
use serde::Deserialize;

use decide::run::Failure;

use crate::{ForkAttempt, ForkDiagnostic, ForkEnd, ForkFailed, ForkPreparation, ForkProblem, Forked};

/// What a call of the tool asks: the work, the run and the round of it whose session is forked (the run's last that
/// ended where no round is named), the block of the session's return the answer is written in, and the question.
#[derive(Clone, Debug, Deserialize)]
pub struct Request {
    pub work: u64,
    pub run: u64,
    #[serde(default)]
    pub round: Option<usize>,
    pub into: String,
    pub question: String,
    /// The keys the request holds that the tool's shape has none of.
    #[serde(flatten)]
    other: BTreeMap<String, serde_json::Value>,
}

impl Request {
    /// What the request holds that the tool's shape does not allow, each key named, where it holds any: a misspelt key
    /// would otherwise be left out unseen, as `round` left out asks the run's last round.
    pub fn unknown(&self) -> Option<String> {
        if self.other.is_empty() {
            return None;
        }
        let names: Vec<String> = self.other.keys().map(|key| format!("`{key}`")).collect();
        let noun = if names.len() == 1 { "field" } else { "fields" };
        Some(format!("unknown {noun} {}", names.join(", ")))
    }
}

/// A text of the tool's file, its places filled.
pub fn said(tool: &Tool, name: &str, places: &[(&str, &str)]) -> String {
    // default: the texts a tool's file must hold are required by `TOOL_TEXTS`, so a missing one is a file the engine
    // refused as it read it.
    fill(tool.texts.get(name).map(String::as_str).unwrap_or_default(), places)
}

/// The result of a call that asked a fork, in the tool's words: what the fork wrote in the block asked, what it cost,
/// what was measured of how it began (a compaction before its first call, a first request that held under half of what
/// its round ended with) and what its first request read from the cache, or why no answer was given.
pub fn result(tool: &Tool, into: &str, asked: &Result<Result<Forked, ForkFailed>, String>) -> String {
    let forked = match asked {
        Ok(Ok(forked)) => forked,
        Ok(Err(failed)) => return failure(tool, into, failed),
        Err(_) => return said(tool, "task_failed", &[]),
    };
    let more = if forked.took.unpriced {
        said(tool, "unpriced", &[])
    } else {
        String::new()
    };
    let cost = format!("{:.4}{more}", forked.took.usd_micros as f64 / 1e6);
    // What was measured of how the fork began, each said where it holds and with no cause beside it: the program
    // compacted the session before the fork's first call, and the first request held under half of what the round ended
    // with.
    let mut start = String::new();
    if forked.compacted_first {
        start.push_str(&said(tool, "compacted", &[]));
        start.push(' ');
    }
    if let (Some(first), Some(held)) = (forked.first_context, forked.held)
        && driver::cache::began_short(first, held)
    {
        start.push_str(&said(
            tool,
            "shorter",
            &[("first", &first.to_string()), ("held", &held.to_string())],
        ));
        start.push(' ');
    }
    let cache = match (forked.read, forked.first_context, forked.held) {
        (Some(read), Some(_), Some(held)) if held > 0 => {
            let share = (read.min(held) * 100 / held).to_string();
            match forked.expired {
                Some(minutes) if driver::cache::missed(read, held) => {
                    said(tool, "expired", &[("share", &share), ("minutes", &minutes.to_string())])
                }
                _ => said(tool, "read", &[("share", &share)]),
            }
        }
        _ => said(tool, "unknown_cache", &[]),
    };
    match block(forked.answer.as_deref(), into) {
        Block::Text(text) => said(
            tool,
            "answered",
            &[
                ("into", into),
                ("text", &text),
                ("cost", &cost),
                ("start", &start),
                ("cache", &cache),
            ],
        ),
        block => {
            let reason = match block {
                Block::NoReturn => describe(tool, into, forked.diagnostic, None),
                block => describe(
                    tool,
                    into,
                    forked.diagnostic,
                    Some(said(tool, block.message(), &[("into", into)])),
                ),
            };
            said(
                tool,
                "unanswered",
                &[
                    ("reason", &reason),
                    ("cost", &cost),
                    ("start", &start),
                    ("cache", &cache),
                ],
            )
        }
    }
}

/// The tool uses only the facts in the diagnostic. The internal failure text is for the command line.
pub fn failure(tool: &Tool, into: &str, failed: &ForkFailed) -> String {
    let reply = describe(tool, into, *failed.diagnostic, None);
    if let Some(took) = failed.took {
        let more = if took.unpriced {
            said(tool, "unpriced", &[])
        } else {
            String::new()
        };
        let cost = format!("{:.4}{more}", took.usd_micros as f64 / 1e6);
        said(tool, "failed_cost", &[("reason", &reply), ("cost", &cost)])
    } else {
        reply
    }
}

fn describe(tool: &Tool, into: &str, diagnostic: ForkDiagnostic, returned: Option<String>) -> String {
    let last = attempt(tool, into, diagnostic.attempt, returned);
    match diagnostic.earlier {
        Some(earlier) => said(
            tool,
            "retried",
            &[("first", &attempt(tool, into, earlier, None)), ("second", &last)],
        ),
        None => last,
    }
}

fn attempt(tool: &Tool, into: &str, attempt: ForkAttempt, returned: Option<String>) -> String {
    let progress = match attempt {
        ForkAttempt::Started(progress) => progress,
        ForkAttempt::NotStarted(problem) => {
            let name = match problem {
                ForkPreparation::Unknown => "unknown_cause",
                ForkPreparation::EmptyQuestion => "empty_question",
                ForkPreparation::MissingDestination => "missing_destination",
                ForkPreparation::InvalidDestination => "invalid_destination",
                ForkPreparation::RoundUnavailable => "round_unavailable",
                ForkPreparation::RoundUnderWay => "round_under_way",
                ForkPreparation::SessionUnavailable => "session_unavailable",
                ForkPreparation::SessionBusy => "session_busy",
                ForkPreparation::WorktreeUnavailable => "worktree_unavailable",
                ForkPreparation::CredentialUnavailable => "credential_unavailable",
                ForkPreparation::GivenUp => "given_up",
                ForkPreparation::SpawnFailed => "spawn_failed",
            };
            return said(tool, "not_started", &[("reason", &said(tool, name, &[("into", into)]))]);
        }
    };
    let end = match progress.end {
        ForkEnd::Returned => returned.unwrap_or_else(|| said(tool, "missing_return", &[])),
        ForkEnd::PlainText => said(tool, "plain_text", &[]),
        ForkEnd::MissingReturn => said(tool, "missing_return", &[]),
        ForkEnd::UnreadableReturn => said(tool, "unreadable_return", &[]),
        ForkEnd::ProgramError => said(tool, "program_error", &[]),
        ForkEnd::Incomplete { ended, expected } => said(
            tool,
            "incomplete",
            &[("ended", &ended.to_string()), ("expected", &expected.to_string())],
        ),
        ForkEnd::Stopped => said(tool, "stopped", &[]),
        ForkEnd::StoppedAsItBegan => said(tool, "stopped_as_it_began", &[]),
        ForkEnd::ProcessIo => said(tool, "process_io", &[]),
        ForkEnd::OutputIo => said(tool, "output_io", &[]),
    };
    let name = match progress.problem {
        Some(ForkProblem::SessionUnavailable) => Some("session_unavailable"),
        Some(ForkProblem::Reported(kind)) => match kind {
            Failure::UsageLimit => Some("usage_limit"),
            Failure::Unavailable => Some("service_unavailable"),
            Failure::PromptTooLong => Some("prompt_too_long"),
            Failure::Unreadable if progress.end != ForkEnd::UnreadableReturn => Some("unreadable_return"),
            Failure::Offline => Some("offline"),
            Failure::NoModel => Some("no_model"),
            Failure::Flagged => Some("flagged"),
            _ => None,
        },
        None => None,
    };
    let why = name.or_else(|| {
        matches!(
            progress.end,
            ForkEnd::ProgramError | ForkEnd::Incomplete { .. } | ForkEnd::Stopped | ForkEnd::ProcessIo
        )
        .then_some("unknown_cause")
    });
    let activity = match progress.question_calls {
        Some(true) => "question_call",
        Some(false) => "no_question_call",
        None => "unknown_question_call",
    };
    let activity = said(tool, activity, &[]);
    match why {
        Some(why) => said(
            tool,
            "progress_with_cause",
            &[
                ("stage", &end),
                ("cause", &said(tool, why, &[])),
                ("activity", &activity),
            ],
        ),
        None => said(tool, "progress", &[("stage", &end), ("activity", &activity)]),
    }
}

/// What the fork wrote in the requested text block, for the command line as well as the tool.
pub fn written(answer: Option<&str>, into: &str) -> Option<String> {
    match block(answer, into) {
        Block::Text(text) => Some(text),
        _ => None,
    }
}

enum Block {
    Text(String),
    NoReturn,
    Unreadable,
    Tools,
    NoOutcome,
    Missing,
    Blank,
    WrongType,
}

impl Block {
    fn message(&self) -> &'static str {
        match self {
            Self::Text(_) | Self::NoReturn => unreachable!("these results have their own text"),
            Self::Unreadable => "unreadable_return",
            Self::Tools => "tools_return",
            Self::NoOutcome => "no_outcome",
            Self::Missing => "omitted_block",
            Self::Blank => "blank_block",
            Self::WrongType => "wrong_block_type",
        }
    }
}

fn block(answer: Option<&str>, into: &str) -> Block {
    use serde_json::Value;
    let Some(answer) = answer else { return Block::NoReturn };
    let Ok(answer) = serde_json::from_str::<Value>(answer) else {
        return Block::Unreadable;
    };
    let Some(outcome) = answer.get("outcome").filter(|outcome| outcome.is_object()) else {
        return if answer.get("tools").is_some_and(|tools| tools.is_object()) {
            Block::Tools
        } else {
            Block::NoOutcome
        };
    };
    match outcome.get("outputs").and_then(|outputs| outputs.get(into)) {
        None | Some(Value::Null) => Block::Missing,
        Some(Value::String(text)) if text.trim().is_empty() => Block::Blank,
        Some(Value::String(text)) => Block::Text(text.clone()),
        Some(_) => Block::WrongType,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool() -> Tool {
        toml::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/fork.toml"
        )))
        .expect("the file of fork reads")
    }

    fn returned() -> ForkDiagnostic {
        ForkDiagnostic::started(crate::ForkProgress {
            end: ForkEnd::Returned,
            question_calls: None,
            problem: None,
        })
    }

    // The block named is read from the outcome's outputs; an empty text, a block the return lacks, a return of tools and
    // an answer that is no JSON hold nothing. Fails where any of them is read as an answer.
    #[test]
    fn what_a_fork_wrote_is_read_from_the_block_it_was_asked_to_write_in_and_nothing_else_is_an_answer() {
        let outcome = |outputs: &str| format!(r#"{{"outcome": {{"dealt_with": [], "outputs": {outputs}}}}}"#);
        assert_eq!(
            written(Some(&outcome(r#"{"found": "Two words."}"#)), "found").as_deref(),
            Some("Two words.")
        );
        assert_eq!(written(Some(&outcome(r#"{"found": "  "}"#)), "found"), None);
        assert_eq!(written(Some(&outcome(r#"{"found": 3}"#)), "found"), None);
        assert_eq!(written(Some(&outcome(r#"{"found": ["Two."]}"#)), "found"), None);
        assert_eq!(written(Some(&outcome(r#"{"plan_owner": "Not it."}"#)), "found"), None);
        assert_eq!(written(Some(r#"{"tools": {"query": []}}"#), "found"), None);
        assert_eq!(written(Some("not json"), "found"), None);
        assert_eq!(written(None, "found"), None);
    }

    // A result says the block, what the fork cost and the share of the session read from the cache, in the file's words,
    // and says plainly where the block holds nothing. Fails where a low share is said to be more than a low share.
    #[test]
    fn a_result_gives_the_answer_the_cost_and_the_cache_and_says_where_the_block_holds_nothing() {
        let forked = |answer: &str, read: u64| Forked {
            into: "found".to_string(),
            answer: Some(answer.to_string()),
            text: String::new(),
            diagnostic: returned(),
            took: work::Took {
                usd_micros: 1_234_500,
                ..work::Took::NOTHING
            },
            read: Some(read),
            first_context: Some(1_000),
            compacted_first: false,
            held: Some(1_000),
            expired: None,
            round: (decide::RunId(3), 2),
            later: Vec::new(),
            kept: String::new(),
            account: String::new(),
            instead: None,
            usage: None,
            left: 0,
        };
        let tool = tool();
        let answered = result(
            &tool,
            "found",
            &Ok(Ok(forked(
                r#"{"outcome": {"outputs": {"found": "Reads two ways."}}}"#,
                900,
            ))),
        );
        assert!(answered.starts_with("found:\nReads two ways."), "{answered}");
        assert!(answered.contains("The fork cost $1.2345."), "{answered}");
        assert!(answered.contains("read 90% of the session"), "{answered}");
        let cases = [
            (
                r#"{"outcome":{"outputs":{}}}"#,
                "The fork returned an outcome that omitted `found`.",
            ),
            (
                r#"{"outcome":{"outputs":{"found":null}}}"#,
                "The fork returned an outcome that omitted `found`.",
            ),
            (
                r#"{"outcome":{"outputs":{"found":" \t"}}}"#,
                "The fork returned blank text in `found`.",
            ),
            (
                r#"{"outcome":{"outputs":{"found":false}}}"#,
                "The fork returned a value other than text in `found`.",
            ),
            (
                r#"{"tools":{"query":[]}}"#,
                "The fork asked for tools without returning an outcome.",
            ),
            (r#"{"outcome":null}"#, "The fork returned no outcome."),
            ("bad JSON", "The program's structured return could not be read."),
        ];
        // A low share, with no expired cache, claims no cause.
        for (answer, expected) in cases {
            let empty = result(&tool, "found", &Ok(Ok(forked(answer, 300))));
            assert!(empty.starts_with(expected), "{empty}");
            assert!(empty.contains("read 30% of the session"), "{empty}");
            assert!(!empty.contains("only") && !empty.contains("did not begin"), "{empty}");
        }
        let failed = result(&tool, "found", &Err("The fork's task failed: gone".to_string()));
        assert_eq!(
            failed,
            "The fork's task failed. Whether the program started and the specific cause are unknown."
        );
    }

    // A result says what was measured of how the fork began, each where it holds and neither as the cause of the other
    // or of the cache's share: that the program compacted the session before the fork's first call, and that the first
    // request held under half of what the round ended with. A low share says how long the cache had expired where it
    // had, and claims no cause where it had not. Fails where a cache that expired is told as a fork that began
    // otherwise (the 4 results of work 710, 792, 845 and 907 that were told so), where a fork that held under half of
    // its round (work 376 run 86, which compacted the session itself) is not told, or where either is told that holds
    // no such thing.
    #[test]
    fn a_result_says_what_was_measured_of_the_forks_start_and_the_cache_share_with_no_cause() {
        let forked = |read: u64, first: u64, compacted_first: bool, expired: Option<u64>| Forked {
            into: "found".to_string(),
            answer: Some(r#"{"outcome": {"outputs": {"found": "Two."}}}"#.to_string()),
            text: String::new(),
            diagnostic: returned(),
            took: work::Took::NOTHING,
            read: Some(read),
            first_context: Some(first),
            compacted_first,
            held: Some(1_000),
            expired,
            round: (decide::RunId(3), 2),
            later: Vec::new(),
            kept: String::new(),
            account: String::new(),
            instead: None,
            usage: None,
            left: 0,
        };
        let tool = tool();
        let said = |forked: Forked| result(&tool, "found", &Ok(Ok(forked)));
        let compacted = "compacted the session before the fork's first call";

        // A first prompt that held what the round held, its cache expired 240 minutes before: the share, and how long.
        let expired = said(forked(0, 1_010, false, Some(240)));
        assert!(
            expired.contains(
                "read only 0% of the session from the cache: the session's cache had expired 240 minutes before."
            ),
            "{expired}"
        );
        assert!(
            !expired.contains(compacted) && !expired.contains("under half:"),
            "{expired}"
        );
        // The same share with no expiry: the share alone.
        let alone = said(forked(0, 1_010, false, None));
        assert!(alone.ends_with("read 0% of the session from the cache."), "{alone}");
        assert!(
            !alone.contains("expired") && !alone.contains(compacted) && !alone.contains("under half"),
            "{alone}"
        );
        // A share that is not low says nothing of an expiry.
        let high = said(forked(900, 1_010, false, Some(5)));
        assert!(high.ends_with("read 90% of the session from the cache."), "{high}");
        // A first prompt under half of what the round ended with, the program not compacting before it.
        let short = said(forked(400, 450, false, None));
        assert!(
            short.contains("held 450 of the 1000 tokens the round ended with, under half"),
            "{short}"
        );
        assert!(!short.contains(compacted), "{short}");
        let not_half = said(forked(700, 700, false, None));
        assert!(!not_half.contains("under half"), "{not_half}");
        // The program compacting before the first call with the first prompt as long as before: only that.
        let summary = said(forked(1_000, 1_010, true, None));
        assert!(summary.contains(compacted), "{summary}");
        assert!(!summary.contains("under half"), "{summary}");
        // Both, the compaction first.
        let both = said(forked(30, 40, true, None));
        let (a, b) = (both.find(compacted), both.find("held 40 of the 1000 tokens"));
        assert!(a.is_some() && b.is_some() && a < b, "{both}");
        // What its first request held is not told: the cache is said not to be known.
        let unknown = said(Forked {
            first_context: None,
            ..forked(900, 0, false, None)
        });
        assert!(unknown.contains("is not known"), "{unknown}");
    }
}
