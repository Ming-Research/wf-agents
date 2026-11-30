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
            turns: Some(1),
            duration_ms: None,
            models: Vec::new(),
            written: None,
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
