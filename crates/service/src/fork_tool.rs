//! The tool `fork`: a cell asks a fork of a round of the session of a work that has ended a question, and is given what
//! the fork wrote in the block it named. The request is read here and the result is worded here, from the texts of
//! `agents/tools/fork.toml`; the fork itself is asked as the command line asks it ([`crate::Handle::fork`]).

use std::collections::BTreeMap;

use flow::agents::{Tool, fill};
use serde::Deserialize;

use crate::{ForkFailed, Forked};

/// What a call of the tool asks: the work, the run and the round of it whose session is forked (the run's last that ran
/// where no round is named), the block of the session's return the answer is written in, and the question.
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

/// The result of a call that asked a fork, in the tool's words: what the fork wrote in the block asked, what it cost and
/// what its first request read from the cache, or why no answer was given.
pub fn result(tool: &Tool, into: &str, asked: &Result<Result<Forked, ForkFailed>, String>) -> String {
    let forked = match asked {
        Ok(Ok(forked)) => forked,
        Ok(Err(failed)) => return said(tool, "failed", &[("why", &failed.to_string())]),
        Err(why) => return said(tool, "failed", &[("why", why)]),
    };
    let more = if forked.took.unpriced {
        said(tool, "unpriced", &[])
    } else {
        String::new()
    };
    let cost = format!("{:.4}{more}", forked.took.usd_micros as f64 / 1e6);
    let cache = match (forked.read, forked.held) {
        (Some(read), Some(held)) if held > 0 => {
            let share = (read.min(held) * 100 / held).to_string();
            let name = if driver::cache::missed(read, held) {
                "missed"
            } else {
                "read"
            };
            said(tool, name, &[("share", &share)])
        }
        _ => said(tool, "unknown_cache", &[]),
    };
    match written(forked.answer.as_deref(), into) {
        Some(text) => said(
            tool,
            "answered",
            &[("into", into), ("text", &text), ("cost", &cost), ("cache", &cache)],
        ),
        None => said(tool, "nothing", &[("into", into), ("cost", &cost), ("cache", &cache)]),
    }
}

/// What the fork's return holds in the text block `into` of its outcome's outputs: its text, where it is not blank. A
/// fork is asked only to write in a block that holds a text, so a value of another kind is no answer; the tool and the
/// command line both say a fork wrote nothing by this.
pub fn written(answer: Option<&str>, into: &str) -> Option<String> {
    // default: an answer that is no JSON holds nothing in the block, and the fork is said to have written nothing there.
    let answer: serde_json::Value = serde_json::from_str(answer?).ok()?;
    let text = answer.get("outcome")?.get("outputs")?.get(into)?.as_str()?;
    (!text.trim().is_empty()).then(|| text.to_string())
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
    // and says plainly where the block holds nothing.
    #[test]
    fn a_result_gives_the_answer_the_cost_and_the_cache_and_says_where_the_block_holds_nothing() {
        let forked = |answer: &str, read: u64| Forked {
            into: "found".to_string(),
            answer: Some(answer.to_string()),
            text: String::new(),
            took: work::Took {
                usd_micros: 1_234_500,
                ..work::Took::NOTHING
            },
            read: Some(read),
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
        let empty = result(&tool, "found", &Ok(Ok(forked(r#"{"outcome": {"outputs": {}}}"#, 300))));
        assert!(empty.starts_with("The fork wrote nothing in `found`."), "{empty}");
        assert!(empty.contains("read only 30% of the session"), "{empty}");
        let failed = result(&tool, "found", &Err("The fork's task failed: gone".to_string()));
        assert_eq!(failed, "No answer was given: The fork's task failed: gone");
    }
}
