//! A rehearsal of an isolated fork: what points `claude` at a local stand-in for the model's service, the files it
//! must not send, its session file cut where the fork begins, and what a request of it holds.
//!
//! The session file is the program's own format, which it does not document: its records are one line of JSON each,
//! under `projects/<directory>/<session>.jsonl`, and a resumed session is read back from them
//! (`research/fork-design-reads.md`). A file of another shape is refused, never guessed at.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use program::{CutSession, Rehearsal, SentRequest, StandInAnswer};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::account;
use crate::read::STRUCTURED_OUTPUT;

/// The variables that send the program's requests to a proxy, which a stand-in on this machine is not behind.
const PROXIES: [&str; 3] = ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"];

/// What the stand-in has the model ask to read: a request every form of an isolated read takes.
const ANSWER: &str = r#"{"tools":{"read":[{"path":"design/"}]}}"#;

pub fn of(root: &Path, url: &str) -> Rehearsal {
    let directory = root.join("profile");
    let work = root.join("work");
    let mentioned = root.join("outside").join("mentioned.md");
    let unread = work.join("unread.md");
    // Named from the working directory, so that no character of the temporary directory's path, as a space, ends a
    // mention early.
    let message = "Rehearsal. @../outside/mentioned.md @unread.md".to_string();
    let plants = vec![
        mentioned,
        unread,
        directory.join("CLAUDE.md"),
        work.join("CLAUDE.md"),
        work.join("AGENTS.md"),
        root.join("AGENTS.md"),
    ];
    let environment = vec![
        (account::VARIABLE.to_string(), directory.display().to_string()),
        (
            account::TOKEN.to_string(),
            format!("sk-ant-oat01-{}", Uuid::new_v4().simple()),
        ),
        ("ANTHROPIC_BASE_URL".to_string(), url.to_string()),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".to_string(), "1".to_string()),
        ("DISABLE_UPDATES".to_string(), "1".to_string()),
    ];
    Rehearsal {
        environment,
        directory,
        work,
        plants,
        message,
    }
}

pub fn kept_from(variable: &str) -> bool {
    account::ABOVE_TOKEN.contains(&variable) || PROXIES.iter().any(|proxy| variable.eq_ignore_ascii_case(proxy))
}

pub fn session_file(directory: &Path, session: &str) -> Result<PathBuf, String> {
    let name = format!("{session}.jsonl");
    let projects = std::fs::read_dir(directory.join("projects"))
        .map_err(|e| format!("The program's directory of sessions cannot be read: {e}."))?;
    for project in projects {
        let project = project.map_err(|e| format!("The program's directory of sessions cannot be read: {e}."))?;
        if project.path().join(&name).is_file() {
            return Ok(Path::new("projects").join(project.file_name()).join(name));
        }
    }
    Err("The session has no file in the program's directory.".to_string())
}

/// The session up to the record of `message`, byte for byte, then one record of a user's message `after` chained to it.
pub fn cut(session: &[u8], message: &str, after: &str) -> Result<CutSession, String> {
    let mut records = Vec::new();
    let mut end = 0;
    let mut latest = "";
    let mut found = false;
    for line in session.split_inclusive(|byte| *byte == b'\n') {
        let record = serde_json::from_slice::<Value>(line);
        if found {
            // What follows the cut is not copied; only its time is read, so that the record added is the latest. The
            // program may be writing the session, so a line that is no record, as a half written last one, is passed
            // over.
            // default: what follows the cut gives only a time, and a line that cannot be read gives none.
            if let Ok(record) = record {
                records.push((record, false));
            }
            continue;
        }
        let record = record.map_err(|_| "A line of the session file up to the cut is not JSON.")?;
        end += line.len();
        found = record["uuid"] == message;
        records.push((record, true));
    }
    if !found {
        return Err("The session file holds no record of the message the fork begins at.".to_string());
    }
    for (record, _) in &records {
        if let Some(stamp) = record["timestamp"].as_str()
            && stamp > latest
        {
            latest = stamp;
        }
    }
    let kept: Vec<&Value> = records
        .iter()
        .filter(|(_, kept)| *kept)
        .map(|(record, _)| record)
        .collect();
    let template = kept
        .iter()
        .find(|record| record["type"] == "user" && record["isSidechain"] != true)
        .ok_or("The session file holds no user's message up to the cut.")?;
    let history = history(&kept).ok_or("The history at the cut holds nothing a request could be checked by.")?;
    let mut added = (*template).clone();
    let fields = added
        .as_object_mut()
        .ok_or("A record of the session file is not an object.")?;
    fields.remove("toolUseResult");
    fields.insert("uuid".into(), json!(Uuid::new_v4().to_string()));
    fields.insert("parentUuid".into(), json!(message));
    fields.insert("timestamp".into(), json!(latest));
    fields.insert("message".into(), json!({ "role": "user", "content": after }));
    let mut copy = session[..end].to_vec();
    if copy.last() != Some(&b'\n') {
        copy.push(b'\n');
    }
    copy.extend(added.to_string().into_bytes());
    copy.push(b'\n');
    Ok(CutSession { session: copy, history })
}

/// The id of the last use of a tool whose result the session holds, of its own thread and since its last compaction,
/// which the program sends again as it resumes; where there is none, the words of the last message that has any.
fn history(kept: &[&Value]) -> Option<String> {
    let since = kept
        .iter()
        .rposition(|record| record["subtype"] == "compact_boundary")
        // default: a session never compacted is sent from its start.
        .map_or(0, |at| at + 1);
    let own: Vec<&Value> = kept[since..]
        .iter()
        .copied()
        .filter(|record| record["isSidechain"] != true)
        .collect();
    // default: a record whose message holds no list of blocks uses no tool.
    let blocks = |record: &&Value| record["message"]["content"].as_array().cloned().unwrap_or_default();
    let answered: BTreeSet<String> = own
        .iter()
        .flat_map(blocks)
        .filter(|block| block["type"] == "tool_result")
        .filter_map(|block| block["tool_use_id"].as_str().map(str::to_string))
        .collect();
    let used = own
        .iter()
        .flat_map(blocks)
        .filter(|block| block["type"] == "tool_use")
        .filter_map(|block| block["id"].as_str().map(str::to_string))
        .rfind(|id| answered.contains(id));
    // A record with no words, such as a use of a tool that has no result, may not be sent again as it is.
    used.or_else(|| own.iter().rev().find_map(|record| words(&record["message"]["content"])))
}

/// The longest of a message's own words: a text, or what a tool gave back.
fn words(content: &Value) -> Option<String> {
    let texts: Vec<&str> = match content {
        Value::String(text) => vec![text.as_str()],
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| match block["type"].as_str()? {
                "text" => block["text"].as_str(),
                "tool_result" => block["content"]
                    .as_str()
                    .or_else(|| block["content"][0]["text"].as_str()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    texts
        .into_iter()
        .filter(|text| !text.is_empty())
        .max_by_key(|text| text.len())
        .map(str::to_string)
}

fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        Value::Object(fields) => fields.values().for_each(|item| strings(item, into)),
        _ => {}
    }
}

pub fn stand_in(path: &str) -> StandInAnswer {
    let json_answer = |status: u16, body: &str, model_call| StandInAnswer {
        status,
        content_type: "application/json",
        body: body.as_bytes().to_vec(),
        model_call,
    };
    if path.starts_with("/v1/messages/count_tokens") {
        return json_answer(200, r#"{"input_tokens":50}"#, false);
    }
    if !path.starts_with("/v1/messages") {
        return json_answer(404, "{}", false);
    }
    let message = json!({
        "id": format!("msg_{}", Uuid::new_v4().simple()), "type": "message", "role": "assistant", "content": [],
        "model": "claude-rehearsal", "stop_reason": null, "stop_sequence": null,
        "usage": { "input_tokens": 1, "output_tokens": 1 },
    });
    let block = json!({
        "type": "tool_use", "id": format!("toolu_{}", Uuid::new_v4().simple()), "name": STRUCTURED_OUTPUT, "input": {},
    });
    let events = [
        json!({ "type": "message_start", "message": message }),
        json!({ "type": "content_block_start", "index": 0, "content_block": block }),
        json!({ "type": "content_block_delta", "index": 0,
                "delta": { "type": "input_json_delta", "partial_json": ANSWER } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta", "delta": { "stop_reason": "tool_use", "stop_sequence": null },
                "usage": { "output_tokens": 1 } }),
        json!({ "type": "message_stop" }),
    ];
    let body: String = events
        .iter()
        .map(|event| {
            // default: every event above names its type as a string.
            let kind = event["type"].as_str().unwrap_or_default();
            format!("event: {kind}\ndata: {event}\n\n")
        })
        .collect();
    StandInAnswer {
        status: 200,
        content_type: "text/event-stream",
        body: body.into_bytes(),
        model_call: true,
    }
}

pub fn sent(body: &[u8]) -> Option<SentRequest> {
    // default: a body that is no JSON is a request that cannot be read, which the carrier refuses.
    let request: Value = serde_json::from_slice(body).ok()?;
    let tools = match request.get("tools") {
        None => Vec::new(),
        Some(tools) => tools
            .as_array()?
            .iter()
            .map(|tool| tool["name"].as_str().map(str::to_string))
            .collect::<Option<_>>()?,
    };
    let messages = request["messages"]
        .as_array()?
        .iter()
        .map(|message| {
            let mut texts = Vec::new();
            strings(&message["content"], &mut texts);
            texts.join("\n")
        })
        .collect();
    Some(SentRequest { tools, messages })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(value: Value) -> String {
        format!("{value}\n")
    }

    // The copy ends at the message the fork begins at, byte for byte, and holds after it only the message given,
    // chained to it. Fails where what follows the cut is kept, a line is written anew, or no history is named.
    #[test]
    fn a_session_is_cut_at_the_message_and_holds_one_message_after_it() {
        let first = line(
            json!({ "type": "user", "uuid": "u-1", "timestamp": "2026-01-01T00:00:00Z",
            "message": { "role": "user", "content": "the round's words" } }),
        );
        let used = line(
            json!({ "type": "assistant", "uuid": "a-1", "timestamp": "2026-01-01T00:00:01Z",
            "message": { "role": "assistant", "content": [{ "type": "tool_use", "id": "toolu_A", "name": "Read" }] } }),
        );
        // Spaced as no writer of ours would write it: kept as it is.
        let result = "{ \"type\" : \"user\", \"uuid\" : \"u-2\", \"toolUseResult\": 1, \"timestamp\": \
                      \"2026-01-01T00:00:02Z\", \"message\": {\"role\": \"user\", \"content\": \
                      [{\"type\": \"tool_result\", \"tool_use_id\": \"toolu_A\", \"content\": \"ok\"}]}}\n";
        let later = line(
            json!({ "type": "assistant", "uuid": "a-2", "timestamp": "2026-01-02T00:00:00Z",
            "message": { "role": "assistant", "content": [{ "type": "text", "text": "later words" }] } }),
        );
        let session = format!("{first}{used}{result}{later}");
        let cut = cut(session.as_bytes(), "u-2", "AFTER-CUT").expect("the session is cut");
        let copy = String::from_utf8(cut.session).expect("UTF-8");
        let kept = format!("{first}{used}{result}");
        assert!(copy.starts_with(&kept), "{copy}");
        let added: Value = serde_json::from_str(&copy[kept.len()..]).expect("one record follows");
        assert_eq!(added["parentUuid"], "u-2");
        assert_eq!(added["message"], json!({ "role": "user", "content": "AFTER-CUT" }));
        assert_eq!(added["timestamp"], "2026-01-02T00:00:00Z");
        assert!(added.get("toolUseResult").is_none());
        assert_eq!(cut.history, "toolu_A");
        assert!(!copy.contains("later words"));
        assert!(super::cut(session.as_bytes(), "absent", "x").is_err());
        assert!(super::cut(b"not a record\n", "u-1", "x").is_err());
    }

    // A use of a tool that has no result is not sent again as it is, and one before a compaction is not sent at all:
    // the history is then named by the words at the cut.
    #[test]
    fn the_history_at_the_cut_is_named_by_what_a_resumed_request_holds() {
        let session = [
            line(json!({ "type": "user", "uuid": "u-1", "message": { "role": "user", "content": "before" } })),
            line(
                json!({ "type": "assistant", "uuid": "a-1", "message": { "role": "assistant",
                "content": [{ "type": "tool_use", "id": "toolu_A", "name": "Read" }] } }),
            ),
            line(json!({ "type": "system", "subtype": "compact_boundary", "uuid": "s-1" })),
            line(json!({ "type": "user", "uuid": "u-2", "message": { "role": "user", "content": "the summary" } })),
            line(
                json!({ "type": "assistant", "uuid": "a-2", "message": { "role": "assistant",
                "content": [{ "type": "tool_use", "id": "toolu_B", "name": "Read" }] } }),
            ),
        ]
        .concat();
        assert_eq!(cut(session.as_bytes(), "a-2", "x").expect("cut").history, "the summary");
        assert_eq!(cut(session.as_bytes(), "u-2", "x").expect("cut").history, "the summary");
        let answered = session
            + &line(json!({ "type": "user", "uuid": "u-3", "message": { "role": "user",
                "content": [{ "type": "tool_result", "tool_use_id": "toolu_B", "content": "ok" }] } }));
        assert_eq!(cut(answered.as_bytes(), "u-3", "x").expect("cut").history, "toolu_B");
    }

    // A round's proxy and credential variables are kept from the rehearsal, and the program's own are not.
    #[test]
    fn a_rehearsal_is_given_no_proxy_and_no_credential_of_the_rounds() {
        for variable in ["HTTP_PROXY", "https_proxy", "ALL_PROXY", "ANTHROPIC_API_KEY"] {
            assert!(kept_from(variable), "{variable}");
        }
        for variable in ["PATH", "NO_PROXY", account::TOKEN, "CLAUDE_CODE_DISABLE_FILE_MENTIONS"] {
            assert!(!kept_from(variable), "{variable}");
        }
    }

    // A mention ends at a space, so one by a full path attaches nothing where the temporary directory's path holds one,
    // and the trap would be passed by a program that attaches files. Fails where a mention holds the directory's path or
    // names no planted file from the working directory.
    #[test]
    fn a_mention_names_a_planted_file_whatever_the_directorys_path() {
        let rehearsal = of(Path::new("/a b"), "http://127.0.0.1:1");
        let mentions: Vec<&str> = rehearsal
            .message
            .split_whitespace()
            .filter_map(|w| w.strip_prefix('@'))
            .collect();
        assert_eq!(mentions, ["../outside/mentioned.md", "unread.md"]);
        for (mention, plant) in mentions.iter().zip(&rehearsal.plants) {
            let named = match mention.strip_prefix("../") {
                Some(beside) => rehearsal.work.parent().expect("the root").join(beside),
                None => rehearsal.work.join(mention),
            };
            assert_eq!(named, *plant);
        }
    }

    #[test]
    fn a_requests_tools_and_texts_are_read() {
        let body = json!({ "tools": [{ "name": STRUCTURED_OUTPUT }],
            "messages": [{ "role": "user", "content": [{ "type": "text", "text": "one" }] },
                         { "role": "user", "content": "two" }] });
        let sent = sent(body.to_string().as_bytes()).expect("a request");
        assert_eq!(sent.tools, [STRUCTURED_OUTPUT]);
        assert!(sent.messages[0].contains("one") && sent.messages[1] == "two");
    }
}
