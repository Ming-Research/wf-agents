//! The command line's stream as it comes, line by line, read into facts ([`program::Reader`]).
//!
//! As runs of version 2.1.323 show: `--output-format stream-json --verbose` prints a line of JSON for each thing that
//! happens, and near the end the result, which only the command line's own `system` lines (a `task_summary`) follow,
//! with the structured return in `structured_output`, the tokens of this call in `usage`, and in
//! `model_usage_since_last_result` what the program spent, subagents and compactions included, since the result before
//! it, or since the program began where there is none; `total_cost_usd` is the whole session's cost. Each message of the
//! model comes whole in an `assistant` line; with `--include-partial-messages` it also comes in pieces as the model
//! writes it (`stream_event` lines), the input of each tool among them. The result gives no text of an attempt at a
//! return the command line refused: an attempt that is JSON is whole in its `assistant` line, and one cut off, which is
//! no JSON, only in its pieces. A failed call exits with 1 and, where it got as far, prints a result with `is_error` set
//! and its reason in `result` or `errors`, which at a return given up on ends with the last refusal, quoting the
//! attempt where it could not be parsed. Beginning a session whose id is taken says on the standard error
//! `Session ID <id> is already in use.`, and going on in one there is none of says
//! `No conversation found with session ID: <id>`; both print nothing on the standard output. Version 2.1.327 says the
//! second in the `errors` of a result with `is_error` set instead, which is the one line it prints, and exits with 1.

use flow::agents::{ProgramWords, fill};
use program::{Begin, Begun, Call, Fields, Line, NoReturn, NoReturnKind, Prompt, Reported, Said, Tokens, Usage};
use serde::Deserialize;
use serde_json::Value;

use crate::failure;

/// What the command line says when a session is begun under an id that has one already.
pub const IN_USE: &str = "is already in use";
/// What the command line says when a session that is not there is gone on in.
pub const NOT_FOUND: &str = "No conversation found with session ID";

/// The tool the command line hands a return in with, under `--json-schema`.
pub const STRUCTURED_OUTPUT: &str = "StructuredOutput";

/// What a partial message's line starts with, as the command line writes it.
pub const PARTIAL: &str = r#"{"type":"stream_event""#;

/// Whether what the command line said means the session cannot be begun, or gone on in, the way `begin` says.
pub fn refuses(begin: Begin, said: &str) -> bool {
    match begin {
        Begin::New => said.contains(IN_USE),
        Begin::Resume => said.contains(NOT_FOUND),
    }
}

/// Each count of a `usage`, none where the usage does not give it validly: a count is a whole number of at least
/// none. The two counts of the cache may also be null, which the service's protocol allows and reads as none, and so
/// may the split of what was written, which every message's end leaves out.
#[derive(Clone, Copy, Debug)]
struct Counts {
    input: Option<u64>,
    written: Option<u64>,
    /// Of `written`, what is kept an hour.
    written_long: Option<u64>,
    /// Whether the usage says how much of what was written is kept an hour.
    split_said: bool,
    read: Option<u64>,
    output: Option<u64>,
}

impl Counts {
    fn of(usage: &Value) -> Counts {
        let cache = |key: &str| match usage.get(key) {
            Some(Value::Null) => Some(0),
            given => given.and_then(Value::as_u64),
        };
        let written_long = match usage.get("cache_creation") {
            None | Some(Value::Null) => Some(0),
            Some(split) => split["ephemeral_1h_input_tokens"].as_u64(),
        };
        Counts {
            input: usage["input_tokens"].as_u64(),
            written: cache("cache_creation_input_tokens"),
            written_long,
            split_said: usage["cache_creation"]["ephemeral_1h_input_tokens"].is_u64(),
            read: cache("cache_read_input_tokens"),
            output: usage["output_tokens"].as_u64(),
        }
    }

    /// The prompt, where each of its counts and the split of what was written are known.
    fn prompt(&self) -> Option<Prompt> {
        self.written_long?;
        Some(Prompt {
            fresh: self.input?,
            read: self.read?,
            written: self.written?,
        })
    }

    /// Whether the prompt and what came back are all known.
    fn whole(&self) -> bool {
        self.prompt().is_some() && self.output.is_some()
    }

    /// The tokens, a count that is not known being none of them here: every caller says so beside them.
    fn tokens(&self) -> Tokens {
        // default: a count that is not known adds no tokens; `whole` and `prompt` say it is not known.
        let n = |count: Option<u64>| count.unwrap_or(0);
        let written = n(self.written);
        let written_long = n(self.written_long).min(written);
        Tokens {
            input: n(self.input),
            written_short: written - written_long,
            written_long,
            split_unsaid: written > 0 && !self.split_said,
            read: n(self.read),
            output: n(self.output),
        }
    }
}

/// The command line's result, as much of it as is read.
#[derive(Debug, Deserialize)]
struct Result {
    /// What kind of end it is, as the command line names it: `success`, or the error it ended in.
    #[serde(default)]
    subtype: Option<String>,
    #[serde(default)]
    is_error: bool,
    #[serde(default)]
    result: Option<String>,
    /// What went wrong on the command line's side, such as running out of tries at the return, where the result
    /// has no text of it.
    #[serde(default)]
    errors: Vec<String>,
    structured_output: Option<Value>,
}

impl Result {
    /// What the result says went wrong: its text and its errors, each without its quote of an attempt at the return.
    fn said(&self) -> String {
        (self.result.iter().chain(&self.errors))
            .map(|said| without_quote(said))
            .filter(|said| !said.is_empty())
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// What the reader keeps of a call to the model beside what it tells of it ([`Call`]): its message's id, by which the
/// stream's lines name it, and whether the call's `message_delta` gave its tokens in the end, which a line before or
/// after it does not change.
#[derive(Debug)]
struct Called {
    id: String,
    ended: bool,
}

/// What a result the program printed reports, as the reader tells it ([`program::Reader::results`]), of the calls of
/// the message it answered, `ended` saying of each whether its end gave what came back, and `torn` whether a line of
/// the stream could not be read.
///
/// A count the result's usage does not give validly is the sum of that count over those calls. The result is counted
/// only where the calls make each such count known: every count it does give is what its calls add up to, which a
/// result that leaves a call out does not, every call is counted, no line was lost, and, for what came back, every
/// call ended.
fn reported(result: &Value, calls: &[Call], ended: bool, torn: bool) -> Reported {
    let micros = |usd: f64| (usd.max(0.0) * 1_000_000.0).round() as u64;
    let usage = &result["usage"];
    let given = Counts::of(usage);
    let mut sum = program::Usage::default();
    for call in calls {
        let tokens = call.tokens;
        sum.input += tokens.input;
        sum.written += tokens.written_short + tokens.written_long;
        sum.read += tokens.read;
        sum.output += tokens.output;
    }
    let counts = [
        (given.input, sum.input),
        (given.written, sum.written),
        (given.read, sum.read),
        (given.output, sum.output),
    ];
    let known = given.whole()
        || (!torn
            && !calls.is_empty()
            && calls.iter().all(|call| !call.unreadable)
            && counts.iter().any(|(given, _)| given.is_some())
            && counts
                .iter()
                .all(|(given, sum)| given.is_none_or(|given| given == *sum))
            && (given.output.is_some() || ended));
    let context = (usage["iterations"].as_array())
        .and_then(|calls| calls.last())
        .and_then(|call| Counts::of(call).prompt())
        .map(|prompt| prompt.fresh + prompt.read + prompt.written);
    // default: a count neither the result nor its calls give adds none, and `uncounted` says so.
    let or_sum = |given: Option<u64>, sum: u64| given.unwrap_or(sum);
    let written = or_sum(given.written, sum.written);
    let long = usage["cache_creation"]["ephemeral_1h_input_tokens"].as_u64();
    Reported {
        since: since_last(result),
        total: result["total_cost_usd"].as_f64().map(micros),
        usage: Usage {
            input: or_sum(given.input, sum.input),
            written,
            // default: a result that says no lifetime reads as 0 kept long, and `split_unsaid` says it is not known.
            written_long: long.unwrap_or(0).min(written),
            split_unsaid: written > 0 && long.is_none(),
            read: or_sum(given.read, sum.read),
            output: or_sum(given.output, sum.output),
            thinking: usage["output_tokens_details"]["thinking_tokens"].as_u64(),
            // default: a result with no `num_turns` reads as 0 turns, which only the page shows.
            turns: result["num_turns"].as_u64().unwrap_or(0),
            context,
        },
        unreadable: Result::deserialize(result).err().map(|e| e.to_string()),
        uncounted: !known,
    }
}

/// What the program says it spent since the result before this one, in millionths of a dollar: what each model's usage
/// cost, summed; none where the result gives none of it.
fn since_last(result: &Value) -> Option<u64> {
    let models = result.get("model_usage_since_last_result")?.as_object()?;
    let usd = (models.values())
        .map(|usage| usage["costUSD"].as_f64())
        .sum::<Option<f64>>()?;
    Some((usd.max(0.0) * 1_000_000.0).round() as u64)
}

/// The names an array of the program's first line holds, in order; none where it is not an array of names.
fn names(list: &Value) -> Option<Vec<String>> {
    (list.as_array()?.iter())
        .map(|name| name.as_str().map(str::to_string))
        .collect()
}

/// What is said of a call the command line tries again by itself, from the fields of its notice that it gives.
fn retry(notice: &Value) -> String {
    let mut said = "the call to the model is tried again".to_string();
    if let (Some(attempt), Some(most)) = (notice["attempt"].as_u64(), notice["max_retries"].as_u64()) {
        said.push_str(&format!(", attempt {attempt} of {most}"));
    }
    if let Some(error) = notice["error"].as_str() {
        said.push_str(&format!(": {error}"));
    }
    if let Some(status) = notice["error_status"].as_u64() {
        said.push_str(&format!(" (HTTP {status})"));
    }
    said
}

/// The command line's stream as it comes, line by line: its results, and each attempt at a return, rebuilt from the
/// partial messages, with what the command line said of those it refused; the calls to the model, by their messages'
/// ids; and what it said of itself, of its session and of the service's errors.
#[derive(Debug, Default)]
pub struct Read {
    /// How many lines it gave.
    lines: usize,
    /// How many of them were no text or no JSON.
    unreadable: usize,
    /// Its result: the last it gave, of the message being answered.
    result: Option<Value>,
    /// The results of the messages answered before it, where the program was given more than one message: each ended
    /// before the next message's first call began.
    earlier: Vec<Value>,
    attempts: Attempts,
    /// What the command line said of each use of a tool of the agent's own that it refused, by the use's id.
    refusals: Vec<(String, String)>,
    /// What it said of the service's errors, in its own fields.
    fields: Fields,
    /// The failure fields of the latest result moved to `earlier`.
    earlier_fields: Fields,
    /// Each call to the model, in the order they came: the pieces of one call each give the usage so far, and the
    /// call's own `message_delta` gives the tokens it wrote in the end. Kept as the reader tells them, so that they are
    /// told on every line that changes them without being made again.
    calls: Vec<Call>,
    /// Of each call, at its place in `calls`, what names it and whether it ended.
    called: Vec<Called>,
    /// What each result reports, as the reader tells it: those of `earlier`, then that of `result`, each read once as
    /// its result comes.
    reported: Vec<Reported>,
    /// Whether the service has answered a call of the main loop with a message that is no error.
    answered: bool,
    /// Whether a retry was said and no call of the session's own agent has begun since.
    retrying: bool,
    /// What the program said of itself in its first line.
    begun: Option<Begun>,
    /// The session the program says it runs in, from the first line that names it.
    session: Option<String>,
    /// The first call the line being read added or changed, where it did.
    touched: Option<usize>,
}

impl program::Reader for Read {
    /// Takes one line of the stream, as [`Read::read_line`] reads it, and says from which call on it changed the calls.
    fn line(&mut self, line: &[u8]) -> Line {
        self.touched = None;
        let mut read = self.read_line(line);
        read.calls_from = self.touched.take();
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
        &self.reported
    }

    /// The return the command line took, or, where it gave up on the return or the agent stopped trying and the result
    /// holds none, its last attempt at it, rebuilt; or why there is no return to take, in these words.
    fn returned(&self, words: &ProgramWords) -> std::result::Result<Value, NoReturn> {
        let result = match (self.result.as_ref()).map(Result::deserialize) {
            Some(Ok(result)) => result,
            Some(Err(e)) => {
                let report = e.to_string();
                let why = fill(&words.unreadable_result, &[("why", &report)]);
                return Err(NoReturn {
                    kind: NoReturnKind::Unreadable,
                    why,
                    report,
                });
            }
            None => {
                return Err(NoReturn {
                    kind: NoReturnKind::MissingResult,
                    why: words.no_stream_result.clone(),
                    report: String::new(),
                });
            }
        };
        if !result.is_error {
            // The agent may stop trying after the command line refused its attempts, and end its turn: its last
            // attempt is read as one the command line gave up on is.
            return match result.structured_output {
                Some(structured) => Ok(structured),
                None => last_attempt(
                    self.attempts.clone(),
                    &self.refusals,
                    NoReturn {
                        kind: NoReturnKind::MissingReturn,
                        why: words.no_return.clone(),
                        report: String::new(),
                    },
                    words,
                ),
            };
        }
        // What it says goes back to the agent where the return is sent back: its quote of the attempt is left out.
        let said = result.said();
        let kind = result.subtype.as_deref().filter(|subtype| *subtype != "success");
        let why = match kind {
            Some(subtype) => fill(&words.error_kind, &[("subtype", subtype), ("said", &said)]),
            None => fill(&words.error, &[("said", &said)]),
        };
        // What the command line reported, the words that tell the kind of the failure: its kind and what it said.
        let report = kind.into_iter().chain([said.as_str()]).collect::<Vec<_>>().join(": ");
        // The command line gave up on the return, having refused every attempt at it: the last is read as any return
        // is, by the engine's own reading, which sends it back where it cannot be read.
        let gave_up = failure::gave_up(&report, &self.fields);
        let no = NoReturn {
            kind: if gave_up {
                NoReturnKind::Unreadable
            } else {
                NoReturnKind::ProgramError
            },
            why,
            report,
        };
        if gave_up {
            return last_attempt(self.attempts.clone(), &self.refusals, no, words);
        }
        Err(no)
    }

    fn has_result(&self) -> bool {
        self.result.is_some()
    }

    fn answer(&self) -> Option<String> {
        (self.result.as_ref().or(self.earlier.last())).and_then(|result| result["result"].as_str().map(str::to_string))
    }

    fn fields(&self) -> Fields {
        self.fields
    }

    fn previous_message_failure(&self) -> Option<(String, Fields)> {
        // default: an earlier result the reader cannot read tells no failure; `Reported::unreadable` says it was
        // unreadable, and the reply then names no cause for the opening.
        let result = Result::deserialize(self.earlier.last()?).ok()?;
        result.is_error.then(|| (result.said(), self.earlier_fields))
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

    /// The way the command line refused to begin the session or to go on in it, where all the stream holds is a result
    /// that is an error saying so; none where it holds anything else, as where the program reached the model.
    fn refusal(&self) -> Option<Begin> {
        let result = self.result.as_ref().filter(|_| self.lines == 1)?;
        // default: a result that cannot be read gives no refusal (`None`), and the unreadable result is told elsewhere,
        // by `returned` and `Reported::unreadable`.
        let result = Result::deserialize(result).ok().filter(|result| result.is_error)?;
        let said = result.said();
        [Begin::New, Begin::Resume]
            .into_iter()
            .find(|begin| refuses(*begin, &said))
    }
}

impl Read {
    /// Takes one line of the stream: every line is kept but a partial message, which is kept only where it rebuilds an
    /// attempt at a return or starts or ends a call, so that what is kept rebuilds the attempts and the calls again, as
    /// a try its engine did not see end is read, and holds each token of the model's once.
    fn read_line(&mut self, line: &[u8]) -> Line {
        self.lines += 1;
        let kept = |said| Line {
            kept: true,
            said,
            calls_from: None,
        };
        // default: a line that is no text is counted in `unreadable`, which prices the round as not known.
        let Ok(text) = std::str::from_utf8(line) else {
            self.unreadable += 1;
            return kept(Vec::new());
        };
        // The first partial message of each call tells its prompt, whether or not it rebuilds an attempt at a return.
        let starts = text.starts_with(PARTIAL) && text.contains(r#""message_start""#);
        let ends = text.starts_with(PARTIAL) && text.contains(r#""message_delta""#);
        if starts && self.result.is_some() {
            self.next_message();
        }
        if text.starts_with(PARTIAL) && !starts && !ends && !self.attempts.wants(text) {
            return Line::default();
        }
        // default: a line that is no JSON is counted in `unreadable`, which prices the round as not known.
        let Ok(v) = serde_json::from_str::<Value>(text) else {
            self.unreadable += 1;
            return kept(Vec::new());
        };
        let own_message = matches!(v["type"].as_str(), Some("assistant" | "user")) && v["parent_tool_use_id"].is_null();
        if own_message && self.result.is_some() {
            self.next_message();
        }
        if self.session.is_none() {
            self.session = v["session_id"].as_str().map(str::to_string);
        }
        failure::line(&mut self.fields, &v);
        self.called(&v);
        let mut said = Vec::new();
        if let Some(usage) = crate::account::said(&v) {
            said.push(Said::Usage(usage));
        }
        match v["type"].as_str() {
            Some("stream_event") => {
                let own = starts && v["parent_tool_use_id"].is_null();
                if own {
                    if std::mem::take(&mut self.retrying) {
                        said.push(Said::Error(None));
                    }
                    let usage = &v["event"]["message"]["usage"];
                    said.push(Said::Own(Counts::of(usage).prompt()));
                }
                match v["event"]["type"].as_str() {
                    Some("message_start") => self.started(&v["event"]["message"], !v["parent_tool_use_id"].is_null()),
                    Some("message_delta") => self.ended(&v),
                    _ => {}
                }
                // What a call cost is read from its start and its end, whoever made the call, so that a try the engine
                // did not see end is priced again from what it kept as it was.
                let wanted = self.attempts.event(&v) || starts || ends;
                return Line {
                    kept: wanted,
                    said,
                    calls_from: None,
                };
            }
            Some("result") => {
                // A result given again for the message being answered replaces the one it gave before.
                if self.result.is_some() {
                    self.reported.pop();
                }
                let span = self.reported.len();
                let of_span = self
                    .calls
                    .iter()
                    .zip(&self.called)
                    .filter(|(call, _)| call.span == span);
                let ended = of_span.clone().all(|(_, called)| called.ended);
                let calls: Vec<Call> = of_span.map(|(call, _)| call.clone()).collect();
                self.reported.push(reported(&v, &calls, ended, self.unreadable > 0));
                self.result = Some(v);
            }
            Some("user") if v["parent_tool_use_id"].is_null() => self.refusals.extend(refusals(&v)),
            Some("system") if v["subtype"] == "api_retry" && v["parent_tool_use_id"].is_null() => {
                self.retrying = true;
                said.push(Said::Error(Some(retry(&v))));
            }
            Some("system") if v["subtype"] == "compact_boundary" && v["parent_tool_use_id"].is_null() => {
                said.push(Said::Compacted);
            }
            Some("system") if v["subtype"] == "init" => {
                self.begun = Some(Begun {
                    version: v["claude_code_version"].as_str().map(str::to_string),
                    tools: names(&v["tools"]),
                    agents: names(&v["agents"]),
                });
            }
            _ => {}
        }
        kept(said)
    }

    /// Notes that the call at this place was added or changed by the line being read.
    fn touch(&mut self, n: usize) {
        // default: where no call was touched yet by this line, this one is the first.
        self.touched = Some(self.touched.map_or(n, |first| first.min(n)));
    }

    /// A message after the one the result ended begins: that result is kept with the earlier ones, and what is read of
    /// a message's return, its attempts, what the program refused and what it said of the service's errors, begins
    /// again, so that the return is read from the last message alone. A stream of one message never comes here.
    fn next_message(&mut self) {
        if let Some(result) = self.result.take() {
            self.earlier.push(result);
            self.earlier_fields = self.fields;
        }
        self.attempts = Attempts::default();
        self.refusals.clear();
        self.fields = Fields::default();
    }

    /// Takes what a message of the model's says of its call: its tokens, and whether the service answered.
    fn called(&mut self, v: &Value) {
        if v["type"] != "assistant" {
            return;
        }
        let message = &v["message"];
        if v["parent_tool_use_id"].is_null() && v["error"].is_null() && v["api_error"].is_null() {
            self.answered = true;
        }
        let (Some(id), Some(usage)) = (message["id"].as_str(), message.get("usage")) else {
            return;
        };
        // default: an unnamed model stays empty and has no learned price, so the call is priced as not known.
        let model = message["model"].as_str().unwrap_or_default().to_string();
        // A subagent's call is told by its messages alone, which hold the tokens it began with, a few of those it wrote:
        // the stream has no line for its end (its program's own record of the subagent's calls has the final count, as
        // 544, 637 and 546 where the stream said 17, 6 and 16), so what it cost is a count of at least these.
        let by_a_subagent = !v["parent_tool_use_id"].is_null();
        let counts = Counts::of(usage);
        let (unreadable, tokens) = (!counts.whole() || by_a_subagent, counts.tokens());
        let prompt_unknown = counts.prompt().is_none();
        match self.place(id) {
            // The end of a call has its final tokens, which nothing after it changes; the model it does not say.
            Some(n) if self.called[n].ended => {
                self.calls[n].model = Self::model_of(&self.calls[n].model, model);
                self.touch(n);
            }
            Some(n) => {
                (self.calls[n].model, self.calls[n].tokens) = (model, tokens);
                self.calls[n].unreadable = unreadable;
                self.calls[n].prompt_unknown = prompt_unknown;
                self.calls[n].subagent = by_a_subagent;
                self.touch(n);
            }
            None => self.call(id, model, counts, false, by_a_subagent, unreadable),
        }
    }

    /// Takes a call whose message begins: its prompt, which its own end does not repeat apart from its tokens.
    fn started(&mut self, message: &Value, by_a_subagent: bool) {
        let Some(id) = message["id"].as_str() else {
            return;
        };
        // default: an unnamed model stays empty and has no learned price, so the call is priced as not known.
        let model = message["model"].as_str().unwrap_or_default().to_string();
        if let Some(n) = self.place(id) {
            self.calls[n].model = Self::model_of(&self.calls[n].model, model);
            self.touch(n);
            return;
        }
        let counts = Counts::of(&message["usage"]);
        self.call(id, model, counts, false, by_a_subagent, !counts.whole());
    }

    /// The model of a call: the one it has, or, where its end came before any line that names it, the one a later line
    /// names.
    fn model_of(has: &str, named: String) -> String {
        if has.is_empty() { named } else { has.to_string() }
    }

    /// Takes the end of a call, which names it as `api_message_id`: the tokens it wrote, which its message's start and
    /// its whole message give as the few it began with. A call whose start was not seen is taken as the end gives it,
    /// with no model until a line of its own names it.
    fn ended(&mut self, line: &Value) {
        let (Some(id), usage) = (line["api_message_id"].as_str(), &line["event"]["usage"]) else {
            return;
        };
        let Some(output) = usage["output_tokens"].as_u64() else {
            return;
        };
        match self.place(id) {
            Some(n) => {
                (self.calls[n].tokens.output, self.called[n].ended) = (output, true);
                self.touch(n);
            }
            None => {
                let by_a_subagent = !line["parent_tool_use_id"].is_null();
                let counts = Counts::of(usage);
                self.call(id, String::new(), counts, true, by_a_subagent, !counts.whole());
            }
        }
    }

    /// The place of the call its message's id names, among those taken: looked for from the latest, which is the one the
    /// lines of a stream name most.
    fn place(&self, id: &str) -> Option<usize> {
        self.called.iter().rposition(|call| call.id == id)
    }

    fn call(&mut self, id: &str, model: String, counts: Counts, ended: bool, subagent: bool, unreadable: bool) {
        let span = self.earlier.len() + usize::from(self.result.is_some());
        self.calls.push(Call {
            model,
            tokens: counts.tokens(),
            span,
            unreadable,
            prompt_unknown: counts.prompt().is_none(),
            subagent,
        });
        self.called.push(Called {
            id: id.to_string(),
            ended,
        });
        self.touch(self.calls.len() - 1);
    }
}

/// The last attempt at a return in the stream, read as any return is, by the engine's own reading, which sends it
/// back where it cannot be read; or, as the reason there is none and what the command line reported, the first of the
/// pair where the stream holds no attempt, and that with what is wrong with the attempt where it is no JSON, with
/// what the command line said of it where the reason does not already hold that.
fn last_attempt(
    attempts: Attempts,
    refusals: &[(String, String)],
    no: NoReturn,
    words: &ProgramWords,
) -> std::result::Result<Value, NoReturn> {
    let Some((id, raw)) = attempts.last() else {
        return Err(no);
    };
    let NoReturn { why, report, .. } = no;
    serde_json::from_str::<Value>(&raw).map_err(|e| {
        let refused = (refusals.iter())
            .find(|(refused, _)| *refused == id)
            .map(|(_, said)| without_quote(said))
            .filter(|said| !why.contains(said.as_str()));
        let told = refused
            .as_ref()
            // default: where the command line's refusal text is none, the words that quote it are left empty, which is
            // a legal part of the sentence.
            .map_or_else(String::new, |said| fill(&words.refused, &[("said", said)]));
        let error = e.to_string();
        // The reason before it is a whole sentence, whatever the command line ended what it said with.
        let reason = flow::agents::sentence(&why);
        let why = fill(
            &words.last_attempt,
            &[("reason", &reason), ("error", &error), ("refused", &told)],
        );
        let report = [report]
            .into_iter()
            .chain(refused)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        NoReturn {
            kind: NoReturnKind::Unreadable,
            why,
            report: report.join("; "),
        }
    })
}

/// The inputs the model gave the command line's tool for the return, each an attempt at a return, rebuilt whole from
/// the partial messages (`input_json_delta`) of the agent's own messages; the pieces of every other input are passed
/// over unreadable.
#[derive(Clone, Debug, Default)]
struct Attempts {
    /// The input being written: its block's index in its message, its use's id, and the input so far.
    open: Option<(i64, String, String)>,
    /// Each input written, by its use's id, in order.
    done: Vec<(String, String)>,
}

impl Attempts {
    /// Whether a line that is a partial message may start, add to or end an input.
    fn wants(&self, line: &str) -> bool {
        let ends = ["input_json_delta", "content_block_stop", "message_start"];
        line.contains("content_block_start") || (self.open.is_some() && ends.iter().any(|kind| line.contains(kind)))
    }

    /// Takes a partial message, and says whether it started, added to or ended an input.
    fn event(&mut self, v: &Value) -> bool {
        if !v["parent_tool_use_id"].is_null() {
            return false;
        }
        let event = &v["event"];
        let index = event["index"].as_i64();
        match event["type"].as_str() {
            // A new message numbers its blocks afresh: an input left open was cut off, and is kept as it came.
            Some("message_start") => self.close(None),
            Some("content_block_start") => {
                let block = &event["content_block"];
                let Some(index) = index.filter(|_| block["type"] == "tool_use" && block["name"] == STRUCTURED_OUTPUT)
                else {
                    return false;
                };
                self.close(None);
                // default: a block with no id is keyed by an empty id that only pairs the attempt with a refusal text,
                // and `_ => false` says an event is no part of an input.
                let id = block["id"].as_str().unwrap_or_default().to_string();
                self.open = Some((index, id, String::new()));
                true
            }
            Some("content_block_delta") if event["delta"]["type"] == "input_json_delta" => {
                match (&mut self.open, event["delta"]["partial_json"].as_str()) {
                    (Some((at, _, raw)), Some(piece)) if Some(*at) == index => {
                        raw.push_str(piece);
                        true
                    }
                    _ => false,
                }
            }
            Some("content_block_stop") => self.close(index),
            _ => false,
        }
    }

    /// Ends the input being written, at the stop of its block, or whatever block it is at for none; and says whether
    /// one was ended.
    fn close(&mut self, index: Option<i64>) -> bool {
        match self.open.take() {
            Some((at, id, raw)) if index.is_none_or(|index| index == at) => {
                self.done.push((id, raw));
                true
            }
            open => {
                self.open = open;
                false
            }
        }
    }

    /// The last input written, cut off or not, with its use's id.
    fn last(mut self) -> Option<(String, String)> {
        self.close(None);
        self.done.pop()
    }
}

/// The uses of tools the command line refused that a message of the agent's own answers, each by its use's id with
/// what the command line said: the results of tools that are errors.
fn refusals(message: &Value) -> Vec<(String, String)> {
    let content = message["message"]["content"].as_array().into_iter().flatten();
    (content.filter(|c| c["type"] == "tool_result" && c["is_error"] == true))
        .map(|c| {
            let said = match &c["content"] {
                Value::String(text) => text.clone(),
                Value::Array(parts) => (parts.iter().filter_map(|part| part["text"].as_str()))
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            };
            // default: a refused tool result of no known shape gives an empty text, which `last_attempt` leaves out of
            // the words, so nothing false is said.
            (c["tool_use_id"].as_str().unwrap_or_default().to_string(), said)
        })
        .collect()
}

/// What the command line said, of an input it refused or of a return it gave up on, without its tags and without the
/// part of the input it quotes last, after "You sent (first 200 of N bytes):", which is the agent's own return.
fn without_quote(said: &str) -> String {
    let said = match said.find("bytes):") {
        Some(at) => &said[..at + "bytes)".len()],
        None => said,
    };
    let said = said.replace("<tool_use_error>", "").replace("</tool_use_error>", "");
    said.trim().to_string()
}

/// Reads the messages used by the isolated fork in the form proved by the CLI receipt trial.
pub(crate) fn fork_exchange(line: &[u8]) -> Option<program::ForkExchange> {
    use program::{ForkExchange, ForkIsolation};
    let value: Value = match serde_json::from_slice(line) {
        Ok(value) => value,
        // default: an unreadable exchange event stops the isolated fork.
        Err(_) => return Some(ForkExchange::Unsafe(ForkIsolation::Protocol)),
    };
    if !value["parent_tool_use_id"].is_null() {
        return Some(ForkExchange::Unsafe(ForkIsolation::Protocol));
    }
    match value["type"].as_str()? {
        "system" if value["subtype"] == "init" => {
            // The rehearsal of the fork holds each version to what it sends; the real fork is held to the same one.
            let Some(version) = value["claude_code_version"].as_str().filter(|v| !v.is_empty()) else {
                return Some(ForkExchange::Unsafe(ForkIsolation::Version));
            };
            if !matches!(value["tools"].as_array().map(Vec::as_slice), Some([only]) if only == STRUCTURED_OUTPUT) {
                return Some(ForkExchange::Unsafe(ForkIsolation::Tools));
            }
            if !value["mcp_servers"].as_array().is_some_and(Vec::is_empty) {
                return Some(ForkExchange::Unsafe(ForkIsolation::Connectors));
            }
            Some(ForkExchange::Ready(version.to_owned()))
        }
        "user" => {
            let message = &value["message"];
            let content = &message["content"];
            if message["role"] != "user" {
                return Some(ForkExchange::Unsafe(ForkIsolation::Protocol));
            }
            if let Some(text) = content.as_str() {
                return Some(ForkExchange::Receipt(text.to_owned()));
            }
            let blocks = content.as_array()?;
            match blocks.as_slice() {
                [text] if text["type"] == "text" => {
                    text["text"].as_str().map(|text| ForkExchange::Receipt(text.to_owned()))
                }
                blocks if !blocks.is_empty() && blocks.iter().all(|block| block["type"] == "tool_result") => None,
                _ => Some(ForkExchange::Unsafe(ForkIsolation::Protocol)),
            }
        }
        "stream_event" if value["event"]["type"] == "message_start" => Some(ForkExchange::ModelCall),
        "assistant"
            if value["message"]["content"].as_array().is_some_and(|blocks| {
                blocks
                    .iter()
                    .any(|b| b["type"] == "tool_use" && b["name"] != STRUCTURED_OUTPUT)
            }) =>
        {
            Some(ForkExchange::Unsafe(ForkIsolation::ToolCalled))
        }
        "result" => Some(ForkExchange::Return(
            // default: A result that does not establish success carries no trusted answer.
            (!value["is_error"].as_bool().unwrap_or(true))
                .then(|| value.get("structured_output"))
                .flatten()
                .filter(|value| !value.is_null())
                .map(Value::to_string),
        )),
        _ => None,
    }
}

/// The last message of a round in its session, as the round's stream names it: the id of the last message the program
/// said it wrote to the session, of the session's own agent or given to it; a subagent's, which is not of the session's
/// own thread, is passed over, as [`Read`] passes it over. None where the stream names none; why, where a line after
/// the last that names one cannot be read, which may have named a later message, so that a fork begun at the one before
/// it would hold less of the session than it is taken to.
pub fn last_message(stream: &[u8]) -> std::result::Result<Option<String>, String> {
    message_boundary(stream, false)
}

pub(crate) fn message_boundary(stream: &[u8], prove: bool) -> std::result::Result<Option<String>, String> {
    let stream = if prove {
        std::borrow::Cow::Borrowed(std::str::from_utf8(stream).map_err(|_| "The source stream is not UTF-8.")?)
    } else {
        String::from_utf8_lossy(stream)
    };
    let mut last = None;
    let mut unreadable = 0;
    for line in stream.lines() {
        // default: a line that is no JSON is counted in `unreadable`, which is why where it follows the last message.
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            unreadable += 1;
            continue;
        };
        let own = (value["type"] == "assistant" || value["type"] == "user") && value["parent_tool_use_id"].is_null();
        if own {
            match value["uuid"].as_str() {
                Some(id)
                    if !prove
                        || (!id.is_empty()
                            && id.len() <= 128
                            && id
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))) =>
                {
                    last = Some(id.to_string());
                    unreadable = 0;
                }
                _ if prove => unreadable += 1,
                _ => {}
            }
        }
    }
    match unreadable {
        0 => Ok(last),
        n => Err(format!(
            "{n} lines after its last message cannot be read, so its last message is not known"
        )),
    }
}

#[cfg(test)]
mod tests {
    use program::Reader;
    use serde_json::json;

    use super::*;

    /// A stream the command line printed for a session's first round, what named the machine and the account replaced:
    /// a tool used, then the return written in pieces and taken, the result, and a `task_summary` after it.
    const STREAM: &str = include_str!("../../carry/tests/fixtures/stream.jsonl");

    // The notice of a call Claude Code tries again by itself is said as the program's error, and no longer once a call
    // of the session's own agent begins. The line is as a round's stream gave it.
    #[test]
    fn a_retry_of_a_call_is_said_as_an_error_until_the_next_call_begins() {
        let mut read = Read::default();
        let line = br#"{"type":"system","subtype":"api_retry","attempt":2,"max_retries":9,"retry_delay_ms":1103,"error_status":529,"error":"unknown"}"#;
        assert_eq!(
            read.line(line).said,
            [Said::Error(Some(
                "the call to the model is tried again, attempt 2 of 9: unknown (HTTP 529)".to_string()
            ))]
        );
        let start = br#"{"type":"stream_event","event":{"type":"message_start","message":{"id":"m1","usage":{}}},"parent_tool_use_id":null}"#;
        assert_eq!(read.line(start).said.first(), Some(&Said::Error(None)));
        assert!(!read.line(start).said.contains(&Said::Error(None)));
    }

    #[test]
    fn an_isolated_fork_takes_any_version_with_only_the_structured_return() {
        use program::{
            ForkExchange::{Ready, Unsafe},
            ForkIsolation,
        };
        let mut init = json!({
            "type": "system", "subtype": "init", "claude_code_version": "2.1.334",
            "tools": [STRUCTURED_OUTPUT], "mcp_servers": []
        });
        let exchange = |value: &Value| fork_exchange(value.to_string().as_bytes());
        assert_eq!(exchange(&init), Some(Ready("2.1.334".into())));
        init["claude_code_version"] = json!("9.9.9");
        assert_eq!(exchange(&init), Some(Ready("9.9.9".into())));
        init["claude_code_version"] = json!("2.1.334");
        init["tools"] = json!([STRUCTURED_OUTPUT, "Read"]);
        assert_eq!(exchange(&init), Some(Unsafe(ForkIsolation::Tools)));
        init["tools"] = json!([]);
        assert_eq!(exchange(&init), Some(Unsafe(ForkIsolation::Tools)));
        init["tools"] = json!([STRUCTURED_OUTPUT]);
        init["mcp_servers"] = json!([{"name": "external"}]);
        assert_eq!(exchange(&init), Some(Unsafe(ForkIsolation::Connectors)));
        init["mcp_servers"] = json!([]);
        init["claude_code_version"] = json!("");
        assert_eq!(exchange(&init), Some(Unsafe(ForkIsolation::Version)));
        init.as_object_mut().expect("an object").remove("claude_code_version");
        assert_eq!(exchange(&init), Some(Unsafe(ForkIsolation::Version)));
        assert_eq!(
            exchange(&json!({
                "type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Read"}]}
            })),
            Some(Unsafe(ForkIsolation::ToolCalled))
        );
    }

    #[test]
    fn an_isolated_fork_refuses_a_later_message_without_an_id() {
        let valid = r#"{"type":"assistant","uuid":"old-id"}"#;
        let later = r#"{"type":"assistant","message":{"content":[]}}"#;
        assert_eq!(message_boundary(valid.as_bytes(), true), Ok(Some("old-id".into())));
        assert!(message_boundary(later.as_bytes(), true).is_err());
        let stream = format!("{valid}\n{later}");
        assert!(message_boundary(stream.as_bytes(), true).is_err());
        assert_eq!(last_message(stream.as_bytes()), Ok(Some("old-id".into())));
    }

    // A list of the first line that is not a list of names is no list: it says nothing, not a shorter list.
    #[test]
    fn a_list_of_the_first_line_that_holds_other_than_names_says_none() {
        assert_eq!(
            names(&json!(["Bash", "Read"])),
            Some(vec!["Bash".to_string(), "Read".to_string()])
        );
        assert_eq!(names(&json!([])), Some(Vec::new()));
        assert_eq!(names(&json!(["Bash", 7])), None);
        assert_eq!(names(&json!("Bash")), None);
        assert_eq!(names(&Value::Null), None);
    }

    // What the reader keeps of the real stream rebuilds the same attempts at a return, and only those: a try its engine
    // did not see end is read from it. The calls it rebuilds are the carrier's to check (crate `carry`, module `cli`).
    #[test]
    fn a_partial_message_is_kept_only_where_it_rebuilds_an_attempt_at_a_return_or_starts_an_agents_call() {
        let mut stream = Read::default();
        let kept: Vec<&str> = (STREAM.lines())
            .filter(|line| stream.line(line.as_bytes()).kept)
            .collect();
        let mut again = Read::default();
        for line in &kept {
            assert!(again.line(line.as_bytes()).kept, "{line}");
        }
        assert_eq!(again.attempts.done.len(), 1);
        let raw = again.attempts.last().map(|(_, raw)| raw).expect("an attempt");
        assert_eq!(
            serde_json::from_str::<Value>(&raw).unwrap(),
            json!({ "hands_in": [{ "block": "greeting", "content": "BANANA" }], "asks": [] })
        );
    }

    // An attempt at a return a subagent writes is not kept, and is no attempt of the session's.
    #[test]
    fn an_attempt_of_a_subagent_or_of_another_failure_is_not_taken() {
        let mut stream = Read::default();
        let sub = json!({ "type": "stream_event", "parent_tool_use_id": "toolu_9",
            "event": { "type": "content_block_start", "index": 0,
                       "content_block": { "type": "tool_use", "id": "x", "name": STRUCTURED_OUTPUT } } });
        assert!(
            !stream.line(sub.to_string().as_bytes()).kept,
            "a subagent's is not kept"
        );
        assert!(stream.attempts.last().is_none());
    }

    // A usage that does not say the tokens sent and the tokens that came back is not a count of nothing: the result and
    // the call it belongs to are said not to be counted, which the carrier prices as not known.
    #[test]
    fn a_usage_that_gives_no_count_of_tokens_is_said_not_to_be_counted() {
        let uncounted = |result: &Value| reported(result, &[], true, false).uncounted;
        let whole = json!({ "type": "result", "usage": { "input_tokens": 3, "output_tokens": 4,
            "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0 } });
        assert!(!uncounted(&whole));
        let no_output = json!({ "type": "result", "usage": { "input_tokens": 3,
            "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0 } });
        assert!(uncounted(&no_output));
        let no_usage = json!({ "type": "result" });
        assert!(uncounted(&no_usage));
        let mut read = Read::default();
        let call = |usage: Value| json!({ "type": "assistant", "message": { "id": "m1", "model": "claude-x", "usage": usage } });
        read.line(call(json!({ "input_tokens": 5 })).to_string().as_bytes());
        assert!(read.calls()[0].unreadable);
        let mut read = Read::default();
        read.line(
            call(json!({ "input_tokens": 5, "output_tokens": 1,
                "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0 }))
            .to_string()
            .as_bytes(),
        );
        assert!(!read.calls()[0].unreadable);
    }

    // A cache count is read as the service's protocol gives it, a count or a null for none. One that is missing or is
    // anything else is not read as nothing read or written: the call and the result are said not to be counted.
    #[test]
    fn a_cache_count_that_is_missing_or_no_count_leaves_the_usage_not_counted() {
        let cases = [
            (Some(json!(0)), true),
            (Some(Value::Null), true),
            (None, false),
            (Some(json!("0")), false),
            (Some(json!(-1)), false),
            (Some(json!(1.5)), false),
        ];
        let mut wrong = Vec::new();
        for key in ["cache_read_input_tokens", "cache_creation_input_tokens"] {
            for (value, counted) in &cases {
                let mut usage = json!({ "input_tokens": 5, "output_tokens": 1,
                    "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0 });
                match value {
                    Some(value) => usage[key] = value.clone(),
                    None => drop(usage.as_object_mut().expect("an object").remove(key)),
                }
                let mut read = Read::default();
                let call = json!({ "type": "assistant",
                    "message": { "id": "m1", "model": "claude-x", "usage": usage } });
                read.line(call.to_string().as_bytes());
                let result = json!({ "type": "result", "usage": usage });
                if read.calls()[0].unreadable == *counted {
                    wrong.push(format!("call, {key} = {value:?}"));
                }
                if reported(&result, &[], true, false).uncounted == *counted {
                    wrong.push(format!("result, {key} = {value:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    // A call a subagent made is told by its messages alone, whose count of the tokens written is the few it began with
    // (the real stream says 17 where the subagent's own record has 544), so it is said not to be counted, and what it
    // cost is a count of at least what is read; the session's own call, told the same, is counted. Fails where a
    // subagent's call is read as one whose count is whole.
    #[test]
    fn a_call_a_subagent_made_is_said_not_to_be_counted_whole_and_the_sessions_own_is_counted() {
        let call = |parent: Value| {
            json!({ "type": "assistant", "parent_tool_use_id": parent,
                "message": { "id": "m1", "model": "claude-x", "usage": { "input_tokens": 2, "output_tokens": 17,
                    "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0 } } })
        };
        let mut read = Read::default();
        read.line(call(Value::Null).to_string().as_bytes());
        assert!(!read.calls()[0].unreadable);
        let mut read = Read::default();
        read.line(call(json!("toolu_1")).to_string().as_bytes());
        assert!(read.calls()[0].unreadable);
        assert_eq!(read.calls()[0].tokens.output, 17, "what is read of it is still counted");
    }

    // The real stream gives every count, so none of its calls or results is said not to be counted, and each line of it
    // is read.
    #[test]
    fn the_real_stream_is_read_whole_and_counted_whole() {
        let mut read = Read::default();
        for line in STREAM.lines() {
            read.line(line.as_bytes());
        }
        assert_eq!(read.unreadable(), 0);
        assert!(!read.calls().is_empty() && read.calls().iter().all(|call| !call.unreadable));
        assert!(!read.results().is_empty() && read.results().iter().all(|result| !result.uncounted));
    }

    // A line that is no text or no JSON is counted, where the carrier prices the round as not known.
    #[test]
    fn a_line_that_is_no_text_or_no_json_is_counted_as_unreadable() {
        let mut read = Read::default();
        read.line(b"not json at all");
        read.line(&[0xff, 0xfe, 0xfd]);
        read.line(br#"{"type":"system","subtype":"init"}"#);
        assert_eq!(read.unreadable(), 2);
    }

    #[test]
    fn a_rounds_last_message_is_the_last_of_its_own_thread_the_program_wrote_to_its_session() {
        // The real stream's last message of its own is the result of the tool that took the return; a subagent's message
        // after it is not the session's own.
        let taken = Some("ebcbcfba-6b99-4d90-b5d8-667683894910");
        assert_eq!(last_message(STREAM.as_bytes()).unwrap().as_deref(), taken);
        let sub = json!({ "type": "assistant", "uuid": "sub-1", "parent_tool_use_id": "toolu_9", "message": {} });
        let with_sub = format!("{}\n{sub}\n", STREAM.trim_end());
        assert_eq!(last_message(with_sub.as_bytes()).unwrap().as_deref(), taken);
        let stream = [
            r#"{"type":"system","subtype":"init","uuid":"s-1"}"#,
            r#"{"type":"assistant","uuid":"a-1"}"#,
            r#"{"type":"stream_event","uuid":"e-1"}"#,
            r#"{"type":"user","uuid":"u-1"}"#,
            r#"{"type":"stream_event","uuid":"e-2"}"#,
            r#"{"type":"result","subtype":"success","uuid":"r-1"}"#,
        ]
        .join("\n");
        assert_eq!(last_message(stream.as_bytes()).unwrap().as_deref(), Some("u-1"));
        assert_eq!(last_message(br#"{"type":"result","uuid":"r-1"}"#), Ok(None));
    }

    // A line after the last message that cannot be read may name a later one: the last message is then not known, and a
    // fork is not begun at the one before. A line before the last message that cannot be read hides nothing after it.
    // Fails where the torn line is passed over.
    #[test]
    fn a_line_after_the_last_message_that_cannot_be_read_is_why_and_not_the_message_before_it() {
        let torn_after = [
            r#"{"type":"user","uuid":"u-1"}"#,
            r#"{"type":"assistant","uuid":"a-2","mess"#,
        ]
        .join("\n");
        let why = last_message(torn_after.as_bytes()).expect_err("the last line may name a later message");
        assert!(why.contains("1 lines after its last message cannot be read"), "{why}");
        let torn_before = [r#"{"type":"user","uu"#, r#"{"type":"assistant","uuid":"a-2"}"#].join("\n");
        assert_eq!(last_message(torn_before.as_bytes()), Ok(Some("a-2".to_string())));
    }

    #[test]
    fn a_refused_session_is_tried_the_other_way() {
        let in_use = "Error: Session ID 6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43 is already in use.";
        let not_found = "No conversation found with session ID: 6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43";
        assert!(refuses(Begin::New, in_use));
        assert!(!refuses(Begin::New, not_found));
        assert!(refuses(Begin::Resume, not_found));
        assert_eq!(Begin::New.other(), Begin::Resume);
    }
}
