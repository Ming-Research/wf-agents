//! The command line's stream as it comes, line by line, read into facts ([`program::Reader`]).
//!
//! As runs of version 0.172.0 show (#530, t1, t3, t6, t8): `codex exec --json` prints a line of JSON for each thing
//! that happens: `thread.started` with the session's id, `turn.started`, an `item.started` and an `item.completed` for
//! each command it runs, a message of the model's (`agent_message`) or a notice of its own (`error`), an `error` line
//! for each try again, and at the end `turn.completed` or `turn.failed`. The return, under `--output-schema`, is the
//! text of the last message of the model. No line tells a call to the model: the usage of `turn.completed` is the
//! whole session's, summed over its every round. A hook after each call appends the call's own usage to a file, a line
//! of JSON as the hook was given it, which the carrier takes into the stream as it comes ([`program::Hooks::calls`]):
//! there `input_tokens` is the whole prompt, of which `cached_input_tokens` was read from the cache and
//! `cache_write_input_tokens` written to it, and `output_tokens` is what came back, the reasoning among it. The hook is
//! also given each request that failed, with its `error`, and each that was cancelled: as Codex's source has it
//! (`codex-rs/hooks/src/events/model_request.rs` at `rust-v0.172.0`), such a request has `token_usage` only where the
//! service answered part of it, and Codex counts as billed only a request that completed or one with that usage.

use flow::agents::{ProgramWords, fill};
use program::{Begin, Begun, Call, Fields, Line, NoReturn, NoReturnKind, Prompt, Reported, Said, Tokens, Usage};
use serde_json::Value;

use crate::{failure, strict};

/// How many times the program says in a row that it waits for the network before its round is stopped as offline: it
/// waits without end (#530, t6 `no_network`, still waiting after 150 s).
pub const WAITS: usize = 3;

/// The tokens of one call to the model, as the hook after it was given them.
pub fn tokens(usage: &Value) -> Tokens {
    // default: a count the usage does not give reads as 0, and the call is said not to be counted where `counted(usage)`
    // is false, so its cost is priced as not known and its tokens are said not to be all known.
    let n = |key: &str| usage[key].as_u64().unwrap_or(0);
    let (read, written) = (n("cached_input_tokens"), n("cache_write_input_tokens"));
    Tokens {
        input: n("input_tokens").saturating_sub(read + written),
        written_short: written,
        written_long: 0,
        split_unsaid: written > 0,
        read,
        output: n("output_tokens"),
    }
}

/// Whether a call's usage says the tokens sent, those of them read from the cache and written to it: the counts of
/// its prompt.
fn prompt_known(usage: &Value) -> bool {
    ["input_tokens", "cached_input_tokens", "cache_write_input_tokens"]
        .iter()
        .all(|key| usage[*key].is_u64())
}

/// Whether a call's usage says the counts of its prompt and the tokens that came back, as every one the hook was given
/// in the trials does; one that does not says nothing of what was taken, and is not read as nothing taken.
fn counted(usage: &Value) -> bool {
    prompt_known(usage) && usage["output_tokens"].is_u64()
}

/// Whether the hook's line is of a request Codex counts as billed: every one but a request cancelled, or one that failed
/// with no usage, as one the service refused. One that is not billed took nothing, and is no call.
fn billed(hook: &Value) -> bool {
    match hook["status"].as_str() {
        Some("cancelled") => false,
        Some("failed") => !hook["token_usage"].is_null(),
        // default: a line of a request that completed, or that says no status, is a call, read as not counted where
        // its usage does not say its tokens.
        _ => true,
    }
}

/// The stream as it was read.
#[derive(Debug, Default)]
pub struct Read {
    lines: usize,
    /// How many of them were no JSON.
    unreadable: usize,
    session: Option<String>,
    begun: Option<Begun>,
    calls: Vec<Call>,
    results: Vec<Reported>,
    /// The text of the model's latest message of the turn under way.
    said: Option<String>,
    /// What the program said as its turn failed.
    failed: Option<String>,
    /// The latest of the program's notices of an error.
    error: Option<String>,
    /// Whether a notice of an error was said and the model has given no item since.
    reporting: bool,
    /// How many times in a row it said it waits for the network.
    waiting: usize,
    /// The prompt of the latest call of the session's own agent in the turn under way, which is the context the turn
    /// ends with: a subagent's calls are of contexts of their own.
    context: Option<u64>,
    answered: bool,
}

impl program::Reader for Read {
    /// Takes one line of the stream, as [`Read::read_line`] reads it; the calls are only added to, so the first call the
    /// line changed is the first it added.
    fn line(&mut self, line: &[u8]) -> Line {
        let before = self.calls.len();
        let mut read = self.read_line(line);
        read.calls_from = (self.calls.len() > before).then_some(before);
        read
    }

    fn is_empty(&self) -> bool {
        self.lines == 0
    }

    fn unreadable(&self) -> usize {
        self.unreadable
    }

    fn calls(&self) -> &[Call] {
        &self.calls
    }

    fn results(&self) -> &[Reported] {
        &self.results
    }

    fn returned(&self, words: &ProgramWords) -> Result<Value, NoReturn> {
        if let Some(failed) = &self.failed {
            return Err(NoReturn {
                kind: NoReturnKind::ProgramError,
                why: fill(&words.error, &[("said", failed.as_str())]),
                report: failed.clone(),
            });
        }
        let Some(said) = &self.said else {
            return Err(NoReturn {
                kind: NoReturnKind::MissingReturn,
                why: words.no_return.clone(),
                report: String::new(),
            });
        };
        match serde_json::from_str::<Value>(said) {
            Ok(value) => Ok(strict::from_strict(value)),
            Err(e) => Err(NoReturn {
                kind: if said.trim_start().starts_with(['{', '[']) || said.trim_start().starts_with("```json") {
                    NoReturnKind::Unreadable
                } else {
                    NoReturnKind::MissingReturn
                },
                why: fill(
                    &words.last_attempt,
                    &[
                        ("reason", words.no_return.as_str()),
                        ("error", &e.to_string()),
                        ("refused", ""),
                    ],
                ),
                report: String::new(),
            }),
        }
    }

    fn has_result(&self) -> bool {
        !self.results.is_empty()
    }

    fn answer(&self) -> Option<String> {
        self.said.clone()
    }

    fn fields(&self) -> Fields {
        // default: a stream that said no failure and no error has no words, which quote no status.
        let said = self.failed.as_deref().or(self.error.as_deref()).unwrap_or_default();
        Fields {
            // An explicit safety refusal can come with a generic HTTP status.
            error: said
                .contains(decide::run::CODEX_SAFETY_REFUSAL)
                .then_some(decide::run::Failure::Flagged),
            status: failure::status(said),
            printed: self.has_result(),
            began: self.begun.is_some(),
            ..Fields::default()
        }
    }

    fn unfinished_error(&self) -> Option<&str> {
        if self.has_result() { None } else { self.error.as_deref() }
    }

    fn answered(&self) -> bool {
        self.answered
    }

    fn begun(&self) -> Option<&Begun> {
        self.begun.as_ref()
    }

    fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    fn refusal(&self) -> Option<Begin> {
        None
    }
}

impl Read {
    fn read_line(&mut self, line: &[u8]) -> Line {
        self.lines += 1;
        // default: a line that is no JSON is kept and counted in `unreadable`, which prices the round as not known.
        let Ok(value) = serde_json::from_slice::<Value>(line) else {
            self.unreadable += 1;
            return Line {
                kept: true,
                said: Vec::new(),
                calls_from: None,
            };
        };
        let mut said = Vec::new();
        if value["hook_event_name"] == "PostModelRequest" {
            // A request the service did not bill is kept, and is neither a call nor a prompt of the session's.
            if billed(&value) {
                self.call(&value, &mut said);
            }
            return Line {
                kept: true,
                said,
                calls_from: None,
            };
        }
        let waits = value["type"] == "error"
            && value["message"]
                .as_str()
                .is_some_and(|m| m.contains("waiting for network"));
        self.waiting = if waits { self.waiting + 1 } else { 0 };
        if self.waiting == WAITS {
            said.push(Said::Stop(decide::run::Failure::Offline));
        }
        // default: a line with no type is of none of the kinds below, and is kept as the program's.
        match value["type"].as_str().unwrap_or_default() {
            "thread.started" => {
                self.session = value["thread_id"].as_str().map(str::to_string);
                self.begun = Some(Begun::default());
            }
            "turn.started" => self.said = None,
            "error" => {
                self.error = value["message"].as_str().map(str::to_string);
                if let Some(message) = &self.error {
                    self.reporting = true;
                    said.push(Said::Error(Some(message.clone())));
                }
            }
            "item.started" | "item.completed" => {
                if std::mem::take(&mut self.reporting) {
                    said.push(Said::Error(None));
                }
                // A message of the model's the service gave whole answered a call with no error, as the short request
                // that checks the outside is told, whose start has no hook to say its calls.
                if value["item"]["type"] == "agent_message" {
                    self.answered |= value["type"] == "item.completed";
                    self.said = value["item"]["text"].as_str().map(str::to_string);
                }
            }
            "turn.completed" => self.result(true),
            "turn.failed" => {
                let why = value["error"]["message"].as_str().map(str::to_string);
                self.failed = why.or_else(|| self.error.clone()).or_else(|| Some(String::new()));
                self.result(false);
            }
            _ => {}
        }
        Line {
            kept: true,
            said,
            calls_from: None,
        }
    }

    /// Takes a call as the hook after it was given it: a call of the session's own agent where it is of the session's
    /// thread, else a subagent's, whose context is not the session's.
    fn call(&mut self, hook: &Value, said: &mut Vec<Said>) {
        let usage = &hook["token_usage"];
        let (unreadable, tokens) = (!counted(usage), tokens(usage));
        let prompt = prompt_known(usage).then_some(Prompt {
            fresh: tokens.input,
            read: tokens.read,
            written: tokens.written_short,
        });
        let own = match (&self.session, hook["thread_id"].as_str()) {
            (Some(session), Some(thread)) => session == thread,
            _ => true,
        };
        if own {
            self.context = prompt.is_some().then(|| tokens.prompt());
            said.push(Said::Own(prompt));
        }
        if hook["status"] == "completed" && hook["error"].is_null() {
            self.answered = true;
        }
        self.calls.push(Call {
            // default: an unnamed model stays empty and has no price, so the call is priced as not known.
            model: hook["model"].as_str().unwrap_or_default().to_string(),
            tokens,
            span: self.results.len(),
            unreadable,
            prompt_unknown: prompt.is_none(),
            subagent: !own,
        });
    }

    /// Takes the end of a turn, completed or failed, which answered the message the program was given: what its calls
    /// came to.
    fn result(&mut self, completed: bool) {
        let span = self.results.len();
        let mut usage = Usage {
            turns: 1,
            ..Usage::default()
        };
        // The hook gives each request a line, and a request the service did not bill is no call. A turn that completed
        // was answered by a call: one with none, or with a call whose tokens were not given, did not say what it took.
        // A turn that failed with no call had no request billed, as one whose every request the service refused, and
        // took nothing.
        let calls: Vec<&Call> = self.calls.iter().filter(|call| call.span == span).collect();
        let uncounted = (completed && calls.is_empty()) || calls.iter().any(|call| call.unreadable);
        for call in calls {
            usage.input += call.tokens.input;
            usage.written += call.tokens.written_short + call.tokens.written_long;
            usage.written_long += call.tokens.written_long;
            usage.split_unsaid |= call.tokens.split_unsaid;
            usage.read += call.tokens.read;
            usage.output += call.tokens.output;
        }
        usage.context = self.context.take();
        self.results.push(Reported {
            since: None,
            total: None,
            usage,
            unreadable: None,
            uncounted,
        });
    }
}

/// The tool an item is a use of, as the page names it, and what it was used on.
pub fn tool(item: &Value) -> (String, Option<String>) {
    // default: an item with no type is named by an empty name, in the feed nothing else reads.
    match item["type"].as_str().unwrap_or_default() {
        "command_execution" => ("shell".to_string(), item["command"].as_str().map(str::to_string)),
        "file_change" => {
            let paths: Vec<&str> = (item["changes"].as_array().into_iter().flatten())
                .filter_map(|change| change["path"].as_str())
                .collect();
            ("apply_patch".to_string(), (!paths.is_empty()).then(|| paths.join(", ")))
        }
        "web_search" => ("web_search".to_string(), item["query"].as_str().map(str::to_string)),
        // A tool for the subagents, as `spawn_agent` or `wait` (t9 `d`).
        "collab_tool_call" => (
            // default: a tool for the subagents that names none is shown as one, in the feed nothing else reads.
            item["tool"].as_str().unwrap_or("subagent").to_string(),
            item["prompt"].as_str().map(str::to_string),
        ),
        other => (other.to_string(), item["tool"].as_str().map(str::to_string)),
    }
}

#[cfg(test)]
mod tests {
    use program::Reader;
    use serde_json::json;

    use super::*;

    /// The lines of a run of #530 as its record keeps its stream.
    fn stream(record: &str) -> Vec<String> {
        let run: Value = serde_json::from_str(record).expect("a run's record");
        (run["events"].as_array().expect("its events").iter())
            .map(Value::to_string)
            .collect()
    }

    /// The words beside the flows.
    fn words() -> ProgramWords {
        flow::agents::cost(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow"))
            .expect("the words of the program's cost read")
            .program
    }

    /// The lines of a hook after each call, as t1 kept what each was given.
    fn hooked(record: &str) -> Vec<String> {
        let hooks: Value = serde_json::from_str(record).expect("the hooks' record");
        let events = hooks["events"].as_array().cloned().unwrap_or_default();
        (events.iter())
            .filter(|event| event["hook_event_name"] == "PostModelRequest")
            .map(Value::to_string)
            .collect()
    }

    // The session is the thread the stream says it started, and each line the hook after a call appended is a call of
    // the session's own agent, its prompt sent fresh being the whole less what was read from the cache, and what came
    // back its output tokens, the reasoning among them and not added again. Fails where the turn's usage, the
    // session's whole, is read as the round's calls.
    #[test]
    fn the_session_is_its_threads_and_each_hooked_line_is_a_call() {
        let mut read = Read::default();
        for line in stream(include_str!("../../../research/codex-trials/results/t1/run-cli.json")) {
            read.line(line.as_bytes());
        }
        assert_eq!(read.session(), Some("01a22603-5e3f-7a63-a9e3-cfbc5eba6fe2"));
        assert_eq!(read.calls().len(), 0, "the stream itself tells no call");
        let mut read = Read::default();
        read.line(br#"{"thread_id":"01a22603-5e3f-7a63-a9e3-cfbc5eba6fe2","type":"thread.started"}"#);
        let hooks = hooked(include_str!(
            "../../../research/codex-trials/results/t1/hook-events.json"
        ));
        assert!(hooks.len() >= 3, "{}", hooks.len());
        let first = read.line(hooks[0].as_bytes());
        assert_eq!(
            first.said,
            [Said::Own(Some(Prompt {
                fresh: 16602 - 13952,
                read: 13952,
                written: 0
            }))]
        );
        assert_eq!(read.calls()[0].tokens.output, 37);
        assert_eq!(read.calls()[0].model, "gpt-6.2-sol");
        // A call whose reasoning is counted among what came back, as t8's was: 143 out, 9 of them reasoning.
        let reasoned = json!({ "hook_event_name": "PostModelRequest", "thread_id": "01a22603-5e3f-7a63-a9e3-cfbc5eba6fe2",
            "model": "gpt-6.2-sol", "status": "completed", "error": null, "token_usage": { "input_tokens": 32554,
            "cached_input_tokens": 30000, "cache_write_input_tokens": 0, "output_tokens": 143,
            "reasoning_output_tokens": 9, "total_tokens": 32697 } });
        read.line(reasoned.to_string().as_bytes());
        assert_eq!(read.calls()[1].tokens.output, 143);
        // A subagent's call, of another thread, is spent but is not the session's.
        let other = json!({ "hook_event_name": "PostModelRequest", "thread_id": "another", "model": "gpt-6.2-sol",
            "token_usage": { "input_tokens": 10, "cached_input_tokens": 0, "output_tokens": 1 } });
        assert!(read.line(other.to_string().as_bytes()).said.is_empty());
        assert_eq!(read.calls().len(), 3);
        read.line(br#"{"type":"turn.completed","usage":{"input_tokens":999999}}"#);
        let usage = read.results()[0].usage;
        assert_eq!(
            usage.output,
            37 + 143 + 1,
            "what the calls came to, not the session's whole"
        );
        assert_eq!(usage.context, Some(32554), "the session's context, not the subagent's");
    }

    // A call's cache counts are each a count or the call is not counted: one missing or anything else is not read as
    // nothing read or written.
    #[test]
    fn a_call_whose_usage_lacks_a_count_of_the_cache_is_not_counted() {
        let whole = json!({ "input_tokens": 50, "cached_input_tokens": 0, "cache_write_input_tokens": 0,
            "output_tokens": 5 });
        assert!(counted(&whole) && prompt_known(&whole));
        for key in ["cached_input_tokens", "cache_write_input_tokens"] {
            for value in [None, Some(Value::Null), Some(json!("0")), Some(json!(-1))] {
                let mut usage = whole.clone();
                match value {
                    Some(value) => usage[key] = value,
                    None => drop(usage.as_object_mut().expect("an object").remove(key)),
                }
                assert!(!counted(&usage) && !prompt_known(&usage), "{usage}");
            }
        }
    }

    // A call whose usage does not say the tokens sent and the tokens that came back is not counted, nor is a turn that
    // holds such a call or completed with none, which the carrier prices as not known; a line that is no JSON is counted
    // as unreadable. Every call and turn of t9's run with a subagent says what it took, and each of its lines is read.
    // Fails where any of these is read as nothing taken.
    #[test]
    fn a_call_or_a_turn_that_does_not_say_what_it_took_is_not_counted_and_a_line_that_is_no_json_is_unreadable() {
        let (_, read) = read_t9("d");
        assert_eq!(read.unreadable(), 0);
        assert!(read.calls().iter().all(|call| !call.unreadable));
        assert!(!read.results()[0].uncounted);
        let call = |usage: Value| {
            json!({ "hook_event_name": "PostModelRequest", "thread_id": "t", "model": "gpt-6.2-sol", "token_usage": usage })
                .to_string()
        };
        let mut read = Read::default();
        read.line(br#"{"thread_id":"t","type":"thread.started"}"#);
        read.line(call(json!({ "input_tokens": 5 })).as_bytes());
        read.line(br#"{"type":"turn.completed"}"#);
        assert!(read.calls()[0].unreadable);
        assert!(read.results()[0].uncounted, "a turn with a call not counted");
        read.line(br#"{"type":"turn.completed"}"#);
        assert!(read.results()[1].uncounted, "a turn with no call");
        let whole = json!({ "input_tokens": 5, "output_tokens": 1, "cached_input_tokens": 0,
            "cache_write_input_tokens": 0 });
        read.line(call(whole).as_bytes());
        read.line(br#"{"type":"turn.completed"}"#);
        assert!(!read.calls()[1].unreadable && !read.results()[2].uncounted);
        assert_eq!(read.unreadable(), 0);
        assert!(read.line(b"not json at all").kept);
        assert_eq!(read.unreadable(), 1);
    }

    // A request Codex bills no part of, one that failed with no usage, as the service refused it, or one cancelled, is
    // no call and no prompt of the session's; a turn that failed with no call took nothing, and is counted, whether
    // the hook gave lines of its refused requests or none. One that failed after the service gave its usage, as one cut
    // short, is a call; and a turn that completed with no call did not say what it took. The lines are t9's line of a
    // call, made of a request that ended as Codex 0.172.0 gives such an end to the hook. Fails where a turn the service
    // refused is not counted, or a refused request is a call: the carrier prices both as not known, which pauses each
    // work on its own for a cause all works share. Microseconds.
    #[test]
    fn a_request_codex_bills_nothing_of_is_no_call_and_a_turn_that_failed_with_none_took_nothing() {
        let (_, calls) = t9("d");
        let ended = |status: &str, error: Option<&str>, usage: Value| {
            let mut line: Value = serde_json::from_str(&calls[0]).expect("a line of the hook");
            line["thread_id"] = json!("t");
            line["status"] = json!(status);
            line["error"] = json!(error);
            line["token_usage"] = usage;
            line.to_string()
        };
        let quota = "Quota exceeded. Check your plan and billing details.";
        let mut read = Read::default();
        read.line(br#"{"thread_id":"t","type":"thread.started"}"#);
        read.line(br#"{"type":"turn.started"}"#);
        for line in [
            ended("failed", Some(quota), Value::Null),
            ended("cancelled", None, Value::Null),
        ] {
            assert!(read.line(line.as_bytes()).said.is_empty(), "{line}");
        }
        read.line(json!({ "type": "error", "message": quota }).to_string().as_bytes());
        read.line(
            json!({ "type": "turn.failed", "error": { "message": quota } })
                .to_string()
                .as_bytes(),
        );
        assert!(read.calls().is_empty());
        assert_eq!(
            read.results()[0],
            Reported {
                since: None,
                total: None,
                usage: Usage {
                    turns: 1,
                    ..Usage::default()
                },
                unreadable: None,
                uncounted: false,
            }
        );
        assert!(!read.answered());
        // A turn that failed and whose hook gave no line, as t6 ran with none, took nothing too.
        let mut refused = Read::default();
        for line in stream(include_str!(
            "../../../research/codex-trials/results/t6/bad_api_key.json"
        )) {
            refused.line(line.as_bytes());
        }
        assert!(refused.calls().is_empty() && !refused.results()[0].uncounted);
        // Cut short with its usage given, a request is a call, and its turn counts it.
        let usage = json!({ "input_tokens": 50, "cached_input_tokens": 0, "cache_write_input_tokens": 0,
            "output_tokens": 5 });
        let cut = read.line(ended("failed", Some("response incomplete"), usage).as_bytes());
        assert_eq!(
            cut.said,
            [Said::Own(Some(Prompt {
                fresh: 50,
                read: 0,
                written: 0
            }))]
        );
        read.line(br#"{"type":"turn.failed","error":{"message":"response incomplete"}}"#);
        assert!(!read.calls()[0].unreadable && !read.results()[1].uncounted);
        assert_eq!((read.results()[1].usage.input, read.results()[1].usage.output), (50, 5));
        // A turn that completed with no call but one Codex did not bill did not say what it took.
        read.line(ended("failed", Some(quota), Value::Null).as_bytes());
        read.line(br#"{"type":"turn.completed"}"#);
        assert!(read.results()[2].uncounted);
    }

    /// What t9 kept of a run (`research/codex-trials/results/t9/`): its record, and the lines the hook after each call
    /// appended, as the program wrote them but for their paths.
    fn t9(run: &str) -> (Vec<String>, Vec<String>) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/codex-trials/results/t9");
        let read = |path: std::path::PathBuf| {
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        };
        let calls = read(dir.join("hooks").join(run).join("calls.jsonl"));
        (
            stream(&read(dir.join(format!("{run}.json")))),
            calls.lines().map(str::to_string).collect(),
        )
    }

    /// The stream of a run of t9 read with the lines its hook appended for its calls, taken before the turn's end as
    /// the carrier takes them before each line of the program's own: what each line said, and the reader.
    fn read_t9(run: &str) -> (Vec<Said>, Read) {
        let (stream, calls) = t9(run);
        let mut read = Read::default();
        let mut said = Vec::new();
        for line in &stream {
            if line.contains("\"turn.completed\"") {
                for call in &calls {
                    said.extend(read.line(call.as_bytes()).said);
                }
            }
            said.extend(read.line(line.as_bytes()).said);
        }
        (said, read)
    }

    // A call t9's hook kept with reasoning in what came back reads as its fresh prompt, what it read from the cache and
    // what came back, the reasoning among it and not added again; and a round whose agent ran a subagent spends every
    // call, the subagent's too, while only the session's own are its own and give its context. Fails where a
    // subagent's call is taken as the session's, or left out of what the round spent.
    #[test]
    fn a_rounds_calls_are_its_hooks_lines_and_a_subagents_are_spent_but_not_the_sessions() {
        let (_, calls) = t9("r1");
        let reasoned: Value = serde_json::from_str(&calls[3]).expect("a line of JSON");
        assert_eq!(reasoned["token_usage"]["reasoning_output_tokens"], 115);
        let tokens = tokens(&reasoned["token_usage"]);
        assert_eq!(
            (tokens.input, tokens.read, tokens.written_short, tokens.output),
            (23819 - 23680, 23680, 0, 280)
        );
        let (said, read) = read_t9("d");
        let session = read.session().expect("the session").to_string();
        let (_, lines) = t9("d");
        let threads: Vec<String> = (lines.iter())
            .map(|line| {
                serde_json::from_str::<Value>(line).expect("JSON")["thread_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            })
            .collect();
        assert_eq!(
            threads.iter().filter(|t| **t != session).count(),
            2,
            "the subagent's two calls"
        );
        assert_eq!(read.calls().len(), 5);
        let own = said.iter().filter(|s| matches!(s, Said::Own(_))).count();
        assert_eq!(own, 3);
        let usage = read.results()[0].usage;
        assert_eq!(usage.output, 61 + 21 + 36 + 7 + 15);
        assert_eq!(
            usage.input,
            (17715 + (17796 - 17536) + (17289 - 13440) + (17382 - 17280) + (17878 - 17792))
        );
        assert_eq!(usage.context, Some(17878));
    }

    /// What of a value a JSON schema of the engine's form refuses, by where: each keyword the form uses (types, enums,
    /// branches, required and named keys, a map's values, items, and how many keys an object holds), which is not all
    /// of JSON schema.
    fn breaks(value: &Value, schema: &Value, at: &str, out: &mut Vec<String>) {
        if let Some(branches) = schema.get("anyOf").and_then(Value::as_array) {
            let fits = |branch: &Value| {
                let mut found = Vec::new();
                breaks(value, branch, at, &mut found);
                found.is_empty()
            };
            if !branches.iter().any(fits) {
                out.push(format!("{at}: no branch of anyOf takes it"));
            }
            return;
        }
        if let Some(options) = schema.get("enum").and_then(Value::as_array)
            && !options.contains(value)
        {
            out.push(format!("{at}: {value} is none of {options:?}"));
        }
        let kind = match value {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        };
        if let Some(wanted) = schema.get("type").and_then(Value::as_str)
            && wanted != kind
            && !(wanted == "number" && kind == "integer")
        {
            out.push(format!("{at}: a {kind}, not a {wanted}"));
            return;
        }
        match value {
            Value::Object(object) => {
                let named = schema.get("properties").and_then(Value::as_object);
                for key in
                    (schema.get("required").and_then(Value::as_array).into_iter().flatten()).filter_map(Value::as_str)
                {
                    if !object.contains_key(key) {
                        out.push(format!("{at}: lacks {key}"));
                    }
                }
                for (key, inner) in object {
                    match (
                        named.and_then(|named| named.get(key)),
                        schema.get("additionalProperties"),
                    ) {
                        (Some(sub), _) => breaks(inner, sub, &format!("{at}.{key}"), out),
                        (None, Some(Value::Bool(false))) => out.push(format!("{at}: {key} is not named")),
                        (None, Some(extra @ Value::Object(_))) => breaks(inner, extra, &format!("{at}.{key}"), out),
                        _ => {}
                    }
                }
                let n = object.len() as u64;
                if schema
                    .get("minProperties")
                    .and_then(Value::as_u64)
                    .is_some_and(|least| n < least)
                    || schema
                        .get("maxProperties")
                        .and_then(Value::as_u64)
                        .is_some_and(|most| n > most)
                {
                    out.push(format!("{at}: {n} keys"));
                }
            }
            Value::Array(items) => {
                if let Some(sub) = schema.get("items") {
                    for (n, item) in items.iter().enumerate() {
                        breaks(item, sub, &format!("{at}[{n}]"), out);
                    }
                }
            }
            _ => {}
        }
    }

    /// The engineer's form of return as the engine gave it in #530's trials, which t9 made strict.
    fn engineers_form() -> Value {
        let situation = include_str!("../../../research/codex-trials/results/inputs/i1-situation.md");
        let (_, form) = situation
            .split_once("===== return form =====")
            .expect("the form is there");
        serde_json::from_str(form).expect("the form is JSON")
    }

    // Each return the model wrote in t9 under the engineer's form made strict, and t8's, reads as a return that the
    // form takes; t9 ran the form as the crate makes it strict; and the message as the model wrote it, nulls and all, is
    // one the form refuses, as the check of a return would. Fails where a return is not taken back, or taken back to
    // one the form refuses.
    #[test]
    fn the_returns_written_under_the_form_made_strict_read_as_returns_the_form_takes() {
        let form = engineers_form();
        let ran: Value = serde_json::from_str(include_str!(
            "../../../research/codex-trials/results/t9/engineer-form-strict.json"
        ))
        .expect("the form t9 ran");
        assert_eq!(strict::to_strict(&form).expect("made strict"), ran);
        let words = words();
        for run in ["n1", "r1", "ping", "fork"] {
            let (_, read) = read_t9(run);
            let returned = read.returned(&words).expect("a return");
            let mut found = Vec::new();
            breaks(&returned, &form, "$", &mut found);
            assert!(found.is_empty(), "{run}: {found:?} in {returned}");
            let written: Value = serde_json::from_str(&read.answer().expect("its message")).expect("JSON");
            let mut found = Vec::new();
            breaks(&written, &form, "$", &mut found);
            assert!(
                !found.is_empty(),
                "{run}: the message as written holds a null the form refuses: {written}"
            );
        }
        let mut read = Read::default();
        for line in stream(include_str!("../../../research/codex-trials/results/t8/round.json")) {
            read.line(line.as_bytes());
        }
        let returned = read.returned(&words).expect("t8's return");
        let mut found = Vec::new();
        breaks(&returned, &form, "$", &mut found);
        assert!(found.is_empty(), "t8: {found:?} in {returned}");
    }

    // A return is the last message of the model, taken back from its strict form; and t8's return of a real round,
    // which asked for a tool, reads so. Fails where the return is read from the turn's end, which holds none.
    #[test]
    fn the_return_is_the_models_last_message_taken_back() {
        let mut read = Read::default();
        for line in stream(include_str!("../../../research/codex-trials/results/t8/round.json")) {
            read.line(line.as_bytes());
        }
        assert!(read.has_result());
        let returned = read.returned(&words()).expect("a return");
        assert!(
            returned.get("outcome").is_none(),
            "a null is a key left out: {returned}"
        );
        assert_eq!(
            returned["tools"]["query"][0]["sql"]
                .as_str()
                .map(|s| s.starts_with("SELECT")),
            Some(true)
        );
        assert!(returned["tools"].get("run_tests").is_none());
    }

    #[test]
    fn plain_text_and_an_unreadable_json_object_give_different_failures() {
        let words = words();
        for (text, kind, detail) in [
            ("I have no answer.", NoReturnKind::MissingReturn, "expected value"),
            ("{\"outcome\":", NoReturnKind::Unreadable, "EOF while parsing a value"),
        ] {
            let mut read = Read::default();
            read.line(
                json!({"type":"item.completed", "item":{"type":"agent_message", "text":text}})
                    .to_string()
                    .as_bytes(),
            );
            read.line(br#"{"type":"turn.completed"}"#);
            let no = read.returned(&words).expect_err("no structured return");
            assert_eq!(no.kind, kind);
            assert!(no.why.contains(detail), "{}", no.why);
            assert!(no.report.is_empty());
        }
    }

    // The notice of a call Codex retries by itself is said as the program's error, and no longer once the model gives
    // an item. The line is as a round's stream gave it.
    #[test]
    fn a_notice_of_a_retry_is_said_as_an_error_until_the_model_goes_on() {
        let mut read = Read::default();
        let message = "Reconnecting... 1/5 (Selected model is at capacity. Please try a different model.)";
        let line = format!(r#"{{"type":"error","message":"{message}"}}"#);
        assert_eq!(
            read.line(line.as_bytes()).said,
            [Said::Error(Some(message.to_string()))]
        );
        let item = br#"{"type":"item.completed","item":{"type":"agent_message","text":"ok"}}"#;
        assert_eq!(read.line(item).said, [Said::Error(None)]);
        assert_eq!(read.line(item).said, []);
    }

    // A failed turn holds no return, and says why in the program's words, which tell its kind; a stream that waits for
    // the network says at its third wait in a row that the round is to be stopped as offline. Fails where a round that
    // waits without end is waited for.
    #[test]
    fn a_failed_turn_says_why_and_a_third_wait_for_the_network_stops_the_round() {
        let mut read = Read::default();
        for line in stream(include_str!(
            "../../../research/codex-trials/results/t6/bad_api_key.json"
        )) {
            read.line(line.as_bytes());
        }
        let no = read.returned(&words()).expect_err("no return");
        assert!(no.report.contains("401 Unauthorized"), "{}", no.report);
        assert_eq!(read.fields().status, Some(401));
        let mut read = Read::default();
        let mut stops = Vec::new();
        for line in stream(include_str!(
            "../../../research/codex-trials/results/t6/no_network.json"
        )) {
            stops.extend(
                read.line(line.as_bytes())
                    .said
                    .into_iter()
                    .filter(|said| matches!(said, Said::Stop(_))),
            );
        }
        assert_eq!(stops, [Said::Stop(decide::run::Failure::Offline)]);
    }

    // The short request that checks the outside, as t9 ran the crate's own check start, which has no hooks, is answered
    // by the model's message: the engine takes a check whose service answered as the outside working, which ends the
    // agents' wait. One whose key is refused, or with no network, is not answered. Fails where only a hook's line of a
    // call says the service answered, as no check would then find the outside working. Microseconds.
    #[test]
    fn the_check_t9_ran_is_answered_by_its_message_and_one_that_failed_is_not() {
        let read_all = |record: &str| {
            let mut read = Read::default();
            for line in stream(record) {
                read.line(line.as_bytes());
            }
            read
        };
        let check = read_all(include_str!("../../../research/codex-trials/results/t9/check.json"));
        assert!(check.calls().is_empty(), "the check has no hook to say its calls");
        assert!(check.answered());
        assert_eq!(check.answer().as_deref(), Some("OK"));
        for failed in [
            include_str!("../../../research/codex-trials/results/t6/bad_api_key.json"),
            include_str!("../../../research/codex-trials/results/t6/no_network.json"),
        ] {
            assert!(!read_all(failed).answered());
        }
    }
}
