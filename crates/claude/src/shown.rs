//! What the page reads back of a try's kept stream: its result, the last line of the stream but for the command line's
//! own `system` lines, which may follow it ([`ending`]), as much of it as the page shows ([`shown`]); and what each line
//! says the agent did ([`done`]). The rest of a line, ids of sessions and of credentials among it, is never read.

use std::collections::BTreeMap;

use program::{Done, Ending, Shown};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

/// What the command line printed, as much of it as the page is given.
#[derive(Deserialize)]
struct Printed {
    #[serde(default)]
    is_error: bool,
    subtype: Option<String>,
    result: Option<String>,
    structured_output: Option<Value>,
    num_turns: Option<u64>,
    duration_ms: Option<u64>,
    #[serde(rename = "modelUsage", default)]
    model_usage: BTreeMap<String, IgnoredAny>,
    #[serde(default)]
    usage: Option<PrintedUsage>,
}

/// Of the tokens the command line printed, what the records do not keep apart.
#[derive(Deserialize)]
struct PrintedUsage {
    /// As printed, so that a count the program wrote wrong does not fail the reading of the whole page.
    cache_creation_input_tokens: Option<Value>,
}

/// What a line at the end of the stream is: the result, a `system` line of the command line's own, a line that is no
/// JSON, or anything else.
pub fn ending(line: &[u8]) -> Ending {
    // default: a line that is no JSON is `Ending::Unreadable`, which is named for what it is.
    let Ok(value) = serde_json::from_slice::<Value>(line) else {
        return Ending::Unreadable;
    };
    match value["type"].as_str() {
        Some("result") => Ending::Result,
        Some("system") => Ending::After,
        _ => Ending::Other,
    }
}

/// What the page shows of what the command line printed: that it failed and why, where it says it failed, by its
/// `is_error` or a subtype that is an error; else what it returned. The closing words of a round that returned in its
/// form are the structured return itself, written compactly, and are none apart from it.
pub fn shown(printed: &[u8]) -> Result<Shown, String> {
    let printed: Printed = serde_json::from_slice(printed).map_err(|e| e.to_string())?;
    let subtype = printed.subtype.filter(|s| s != "success");
    if printed.is_error || subtype.as_deref().is_some_and(|s| s.starts_with("error")) {
        let result = printed.result.filter(|r| !r.trim().is_empty());
        let why: Vec<String> = subtype.into_iter().chain(result).collect();
        return Ok(Shown::Failed((!why.is_empty()).then(|| why.join(": "))));
    }
    let structured = printed.structured_output.filter(|value| !value.is_null());
    // default: the `.ok()` only compares the result text with the structured return, and a text that is no JSON is
    // simply not the same, so it is kept.
    let same = |text: &String| serde_json::from_str::<Value>(text).ok() == structured;
    let text = printed.result.filter(|text| structured.is_none() || !same(text));
    let models: Vec<String> = printed.model_usage.into_keys().collect();
    let keys = [
        ("num_turns", printed.num_turns.map(Value::from)),
        ("duration_ms", printed.duration_ms.map(Value::from)),
        (
            "modelUsage",
            (!models.is_empty()).then(|| Value::from(models.join(", "))),
        ),
        (
            "cache_creation_input_tokens",
            printed.usage.and_then(|usage| usage.cache_creation_input_tokens),
        ),
    ];
    Ok(Shown::Returned {
        text,
        structured,
        printed: keys
            .into_iter()
            .filter_map(|(key, value)| Some((key.to_string(), value?)))
            .collect(),
    })
}

/// How much of the start of a line is looked at for its type, in bytes: the program writes the type first.
const TYPE_AT: usize = 64;

/// The type of a line of what a tool or the owner gave the agent, as the program writes it.
const GIVEN: &[u8] = br#""type":"user""#;

/// What a line of the command line's stream says the agent did: each tool it used, with what its input names, and
/// what it said; or that its session was compacted. Anything else says nothing. A line that begins as what a tool or
/// the owner gave the agent, as a tool's long result, is not read further.
pub fn done(line: &[u8]) -> Vec<Done> {
    let start = &line[..line.len().min(TYPE_AT)];
    if start.windows(GIVEN.len()).any(|w| w == GIVEN) {
        return Vec::new();
    }
    // default: a line that is no JSON shows nothing of what the agent did, and the reader counts it in `unreadable`,
    // which prices the round as not known.
    let Ok(value) = serde_json::from_slice::<Value>(line) else {
        return Vec::new();
    };
    match value["type"].as_str() {
        Some("assistant") => (value["message"]["content"].as_array().into_iter().flatten())
            .filter_map(|content| match content["type"].as_str()? {
                "tool_use" => Some(Done::Tool {
                    // default: a tool use with no name is shown without one, in the feed that nothing else reads.
                    name: content["name"].as_str().unwrap_or_default().to_string(),
                    on: subject(&content["input"]).map(str::to_string),
                }),
                "text" => (content["text"].as_str())
                    .filter(|text| !text.trim().is_empty())
                    .map(|text| Done::Said(text.to_string())),
                _ => None,
            })
            .collect(),
        Some("system") if value["subtype"] == "compact_boundary" => vec![Done::Compacting],
        _ => Vec::new(),
    }
}

/// What a tool's input says it is used on: the first of the keys that name it that the input has.
fn subject(input: &Value) -> Option<&str> {
    ["command", "file_path", "path", "pattern", "description", "url", "query"]
        .iter()
        .find_map(|key| input[*key].as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    // A line that is no JSON, or no text, is not the end of a stream that gave nothing yet: it is told apart from the
    // program's own lines, which are JSON.
    #[test]
    fn a_line_that_is_no_json_is_unreadable_and_a_line_of_the_programs_is_not() {
        assert_eq!(ending(b"Segmentation fault"), Ending::Unreadable);
        assert_eq!(ending(&[0xff, 0xfe, b'{']), Ending::Unreadable);
        assert_eq!(ending(br#"{"type":"result","is_error":false}"#), Ending::Result);
        assert_eq!(ending(br#"{"type":"system","subtype":"task_summary"}"#), Ending::After);
        assert_eq!(ending(br#"{"type":"assistant","message":{}}"#), Ending::Other);
    }

    // The result of a turn is shown by the keys the program prints it under: the turns, the time, the models, and what
    // was written to the cache, each only where the result says it. Fails where a key is named otherwise or one the
    // result does not hold is shown.
    #[test]
    fn a_result_is_shown_by_the_keys_the_program_printed_and_a_missing_one_is_not_shown() {
        let result = br#"{"type":"result","is_error":false,"num_turns":3,"duration_ms":1500,"modelUsage":{"claude-opus-5-5":{},"claude-haiku-5-5":{}},"usage":{"cache_creation_input_tokens":9090}}"#;
        let Ok(Shown::Returned { printed, .. }) = shown(result) else {
            panic!("a result is shown");
        };
        assert_eq!(
            printed,
            vec![
                ("num_turns".to_string(), Value::from(3)),
                ("duration_ms".to_string(), Value::from(1500)),
                (
                    "modelUsage".to_string(),
                    Value::from("claude-haiku-5-5, claude-opus-5-5")
                ),
                ("cache_creation_input_tokens".to_string(), Value::from(9090)),
            ]
        );
        let Ok(Shown::Returned { printed, .. }) = shown(br#"{"type":"result","is_error":false,"num_turns":1}"#) else {
            panic!("a result is shown");
        };
        assert_eq!(printed, vec![("num_turns".to_string(), Value::from(1))]);
        // A count the program wrote as no number is shown as it was written, and the rest of the result with it.
        let wrong = br#"{"type":"result","is_error":false,"num_turns":1,"usage":{"cache_creation_input_tokens":"9"}}"#;
        let Ok(Shown::Returned { printed, .. }) = shown(wrong) else {
            panic!("a result is shown");
        };
        assert_eq!(
            printed,
            vec![
                ("num_turns".to_string(), Value::from(1)),
                ("cache_creation_input_tokens".to_string(), Value::from("9")),
            ]
        );
    }
}
