//! The command line's stream read back for the page: what a line at the end of a kept stream is, what a try's result
//! shows, and what a line says the agent did.

use program::{Done, Ending, Shown};
use serde_json::Value;

use crate::read;

/// What a line at the end of a kept stream is: the end of a turn is the program's result, and a line a hook after a
/// call appended may follow it; a line that is no JSON cannot be told.
pub fn ending(line: &[u8]) -> Ending {
    // default: a line that is no JSON is `Ending::Unreadable`, which is named for what it is.
    let Ok(value) = serde_json::from_slice::<Value>(line) else {
        return Ending::Unreadable;
    };
    match value["type"].as_str() {
        Some("turn.completed" | "turn.failed") => Ending::Result,
        _ if value["hook_event_name"] == "PostModelRequest" => Ending::After,
        _ => Ending::Other,
    }
}

/// What the page shows of the end of a turn: why it failed, where it did; else that it ended, the return being the
/// model's last message before it, which the records hold as what the round handed in.
pub fn shown(result: &[u8]) -> Result<Shown, String> {
    let value: Value = serde_json::from_slice(result).map_err(|e| e.to_string())?;
    match value["type"].as_str() {
        Some("turn.failed") => Ok(Shown::Failed(value["error"]["message"].as_str().map(str::to_string))),
        Some("turn.completed") => Ok(Shown::Returned {
            text: None,
            structured: None,
            // What the program printed of the thread's usage, each count under its own key.
            printed: (value["usage"].as_object().into_iter().flatten())
                .filter(|(_, count)| count.is_u64())
                .map(|(key, count)| (key.clone(), count.clone()))
                .collect(),
        }),
        _ => Err("it is not the end of a turn".to_string()),
    }
}

/// What a line of the stream says the agent did: a command or another tool it began to use, or a message it said.
pub fn done(line: &[u8]) -> Vec<Done> {
    // default: a line that is no JSON shows nothing of what the agent did, and the reader counts it in `unreadable`,
    // which prices the round as not known.
    let Ok(value) = serde_json::from_slice::<Value>(line) else {
        return Vec::new();
    };
    let item = &value["item"];
    match (value["type"].as_str(), item["type"].as_str()) {
        (
            Some("item.started"),
            Some("command_execution" | "file_change" | "web_search" | "mcp_tool_call" | "collab_tool_call"),
        ) => {
            let (name, on) = read::tool(item);
            vec![Done::Tool { name, on }]
        }
        (Some("item.completed"), Some("agent_message")) => item["text"]
            .as_str()
            .map(|text| vec![Done::Said(text.to_string())])
            // default: a message with no text shows nothing, in the feed that nothing else reads.
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The end of a turn is shown by the keys the program printed its usage under, each with its count and in no name of
    // ours, and a count that is no number is left out; a turn that failed is shown with why. Fails where a key is named
    // by the engine, not by the program, or a text is taken for a count.
    #[test]
    fn the_end_of_a_turn_shows_the_keys_the_program_printed_and_a_failed_one_why() {
        let done = br#"{"type":"turn.completed","usage":{"input_tokens":24763,"cached_input_tokens":24704,"output_tokens":122,"reasoning_output_tokens":64,"service_tier":"default"}}"#;
        assert_eq!(
            shown(done),
            Ok(Shown::Returned {
                text: None,
                structured: None,
                printed: vec![
                    ("cached_input_tokens".to_string(), Value::from(24704)),
                    ("input_tokens".to_string(), Value::from(24763)),
                    ("output_tokens".to_string(), Value::from(122)),
                    ("reasoning_output_tokens".to_string(), Value::from(64)),
                ],
            })
        );
        assert_eq!(
            shown(br#"{"type":"turn.completed"}"#),
            Ok(Shown::Returned {
                text: None,
                structured: None,
                printed: Vec::new(),
            })
        );
        assert_eq!(
            shown(br#"{"type":"turn.failed","error":{"message":"it broke"}}"#),
            Ok(Shown::Failed(Some("it broke".to_string())))
        );
        assert!(shown(br#"{"type":"item.completed"}"#).is_err());
    }
}
