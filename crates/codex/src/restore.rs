//! What Codex actually added to its session at compaction. The hook can mark the compaction and then fail or have
//! its output cut. Only the message in Codex's own transcript, followed by a call in that turn, confirms delivery.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Stop at four MiB even if the session goes on for months. An earlier restoration stays unconfirmed.
const LIMIT: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct Request {
    thread: String,
    turn: String,
    response: String,
    transcript: PathBuf,
}

impl Request {
    pub(crate) fn from_hook(thread: &str, hook: &Value) -> Option<Self> {
        if thread.is_empty() || hook["status"] != "completed" || !hook["error"].is_null() {
            return None;
        }
        let field = |name: &str| hook[name].as_str().filter(|value| !value.is_empty());
        Some(Self {
            thread: thread.to_string(),
            turn: field("turn_id")?.to_string(),
            response: field("response_id")?.to_string(),
            transcript: PathBuf::from(field("transcript_path")?),
        })
    }

    pub(crate) fn confirmed(&self, profile: &Path, system: &str, message: &str) -> io::Result<bool> {
        // A login directory points here too. Only accept the actual rollout for this thread in this profile.
        let sessions = profile.canonicalize()?.join("sessions");
        let path = &self.transcript;
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return Ok(false);
        };
        if !name.starts_with("rollout-")
            || !name.ends_with(&format!("-{}.jsonl", self.thread))
            || !path.starts_with(&sessions)
            || path.components().any(|p| p == std::path::Component::ParentDir)
            || path.canonicalize()? != *path
            || !path.metadata()?.is_file()
        {
            return Ok(false);
        }
        let expected = format!("{system}\n\n{message}");
        if expected.chars().count() > crate::start::CONTEXT_CAP as usize {
            return Ok(false);
        }
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        let len = size.min(LIMIT as u64) as usize;
        let mut tail = vec![0; len];
        let mut end = len;
        let mut answered = false;
        let mut restored = false;
        // Read back a piece at a time. Complete lines start after a newline or at the start of the file.
        const PIECE: usize = 64 * 1024;
        for high in (1..=len).rev().step_by(PIECE) {
            let low = high.saturating_sub(PIECE);
            file.seek(SeekFrom::Start(size - (len - low) as u64))?;
            file.read_exact(&mut tail[low..high])?;
            if high == len && tail.last() != Some(&b'\n') {
                return Ok(false);
            }
            let starts = (low..high).rev().filter(|&i| tail[i] == b'\n').map(|i| i + 1);
            for start in starts.chain((low == 0 && size == len as u64).then_some(0)) {
                if start == len {
                    continue;
                }
                let line: Value = serde_json::from_slice(&tail[start..end])?;
                let kind = line["type"].as_str();
                let event = &line["payload"];
                let last = end == len;
                end = start;
                if last {
                    if kind != Some("event_msg") || event["type"] != "task_complete" || event["turn_id"] != self.turn {
                        return Ok(false);
                    }
                    continue;
                }
                match kind {
                    Some("event_msg")
                        if event["type"] == "item_completed" && event["item"]["type"] == "ContextCompaction" =>
                    {
                        // The first such event going back is the last compaction. Its very next line must be the
                        // restored message. Never look through a later compaction for an earlier successful one.
                        return Ok(restored && event["thread_id"] == self.thread && event["turn_id"] == self.turn);
                    }
                    Some("token_usage_record") => {
                        if event["thread_id"] != self.thread
                            || event["turn_id"] != self.turn
                            || (!answered && event["response_id"] != self.response)
                        {
                            return Ok(false);
                        }
                        answered = true;
                    }
                    Some("event_msg")
                        if !matches!(event["type"].as_str(), Some("task_started" | "task_complete") | None) => {}
                    Some("response_item") => {}
                    _ => return Ok(false),
                }
                restored = answered && kind == Some("response_item") && delivered(event, &expected);
            }
        }
        Ok(false)
    }
}

/// SessionStart prints the prompt and the whole message separated by a blank line. Codex strips the last newline.
fn delivered(item: &Value, expected: &str) -> bool {
    let Some([part]) = item["content"].as_array().map(Vec::as_slice) else {
        return false;
    };
    item["type"] == "message"
        && item["role"] == "developer"
        && part["type"] == "input_text"
        && part["text"]
            .as_str()
            .is_some_and(|text| text == expected || text == expected.trim_end_matches('\n'))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use program::Reader;
    use serde_json::json;

    use super::*;

    // Feed the same fields the stream and PostModelRequest give, including a subagent's later call. A marker by
    // itself, a developer message from an earlier compaction, and a partial message all leave the session empty.
    #[test]
    fn the_last_compaction_must_have_delivered_this_message_before_the_threads_call() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let profile = root.join("profile");
        let sessions = profile.join("sessions");
        let dir = sessions.join("2026/01/01");
        fs::create_dir_all(&dir).unwrap();
        let login = root.join("login");
        fs::create_dir(&login).unwrap();
        std::os::unix::fs::symlink(&sessions, login.join("sessions")).unwrap();
        let file = dir.join("rollout-date-thread.jsonl");
        let mut read = crate::read::Read::default();
        read.line(br#"{"type":"thread.started","thread_id":"thread"}"#);
        read.line(br#"{"type":"turn.started"}"#);
        let mut request = json!({"hook_event_name":"PostModelRequest","status":"completed","thread_id":"thread",
            "turn_id":"turn","response_id":"answer","transcript_path":file,
            "token_usage":{"input_tokens":200,"output_tokens":2}});
        read.line(request.to_string().as_bytes());
        request["thread_id"] = json!("another");
        read.line(request.to_string().as_bytes());
        read.line(br#"{"type":"turn.completed"}"#);

        let record = |kind: &str, data: Value| format!("{}\n", json!({"type":kind,"payload":data}));
        let mark = record(
            "event_msg",
            json!({"type":"item_completed","thread_id":"thread","turn_id":"turn",
            "item":{"type":"ContextCompaction"}}),
        );
        let body = "text".repeat(20_000);
        let developer = record(
            "response_item",
            json!({"type":"message","role":"developer",
            "content":[{"type":"input_text","text":format!("system\n\n{body}")}]}),
        );
        let call = record(
            "token_usage_record",
            json!({"thread_id":"thread","turn_id":"turn","response_id":"answer"}),
        );
        let done = record("event_msg", json!({"type":"task_complete","turn_id":"turn"}));
        let restored = |records: &str| {
            fs::write(&file, records).unwrap();
            read.confirmation().unwrap()(&profile, "system", &format!("{body}\n"))
        };
        let complete = format!("{mark}{developer}{call}{done}");
        assert!(restored(&complete), "a developer message that spans two reads");
        assert!(!restored(&format!("{mark}{call}{done}")));
        assert!(!restored(&format!("{mark}{developer}{mark}{call}{done}")));
        assert!(!restored(&format!("{mark}{developer}{call}")));
        assert!(!restored(&format!("{mark}{developer}{done}")));
        assert!(!restored(&complete.replace(&body, "text")));
        assert!(!restored(&complete.replace("developer", "assistant")));
        assert!(!restored(&complete.replace("thread", "other")));
        assert!(!restored(&complete.replace("turn", "another")));
        assert!(!restored(&complete.replace("answer", "previous")));
        assert!(!restored(&format!("{complete}{{")));
        let large = record("response_item", json!({"type":"reasoning","text":"x".repeat(LIMIT)}));
        assert!(!restored(&format!("{mark}{developer}{large}{call}{done}")));
        assert!(restored(&format!("{large}{complete}")));
        let elsewhere = root.join("elsewhere");
        fs::rename(&file, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &file).unwrap();
        assert!(
            !read.confirmation().unwrap()(&profile, "system", &body),
            "a link outside the profile"
        );
        read.line(br#"{"type":"turn.failed"}"#);
        assert!(read.confirmation().is_none());
    }
}
