//! What a stream of the agents' program costs, as `carry::cli::Stream` works it out. The oracle of each test is the
//! program's own account of what it spent, which the real streams kept in `fixtures/` carry in their results
//! (`model_usage_since_last_result`, and the `usage` of each call's `message_delta`), or the shape of a result the
//! program printed in a real round, as each test says; none is the engine's own earlier output.

use std::collections::BTreeMap;
use std::sync::Arc;

use carry::cli::Stream;
use serde_json::{Value, json};

/// A stream of Claude's command line, whose real streams the fixtures are, read from its first line.
fn claude() -> Stream {
    let program: Arc<dyn program::Program> = Arc::new(claude::Claude);
    Stream::of(&program)
}

/// The real stream of a session's first round, with its two calls and its result.
const STREAM: &str = include_str!("../fixtures/stream.jsonl");

/// The real stream of a round the command line gave up on: two calls and a result.
const GAVE_UP: &str = include_str!("../fixtures/gave-up.jsonl");

/// The lines of a real stream of a round that was stopped while its program ran, which carry what its two calls took:
/// the start and the end of the first call and the start of the second, which was still being written when the round was
/// stopped. Its other lines, and the session's and the machine's names, are left out.
const STOPPED: &str = include_str!("../fixtures/stopped.jsonl");

/// The lines of a real stream of a round that called a subagent three times, cut before its result, which carry what its
/// calls took: the session's own two calls, each with its start and its end, and the subagent's three, each as its first
/// message tells it. What the messages of a subagent hold is left out, and the session's and the machine's names.
const SUBAGENT: &str = include_str!("../fixtures/subagent-cut.jsonl");

/// The words beside the flows of this repository, which the sentences of a result are in.
fn program() -> flow::agents::ProgramWords {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    flow::agents::cost(&root)
        .expect("the words of the program's cost are read")
        .program
}

fn lines(text: &str) -> Vec<String> {
    text.lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// What the program's earlier reports of a work's calls on Haiku 5.5, the model of the fixtures' calls, tell of its
/// prices: what its own count makes them.
fn haiku() -> BTreeMap<driver::prices::Priced, driver::prices::Prices> {
    [(
        ("claude".to_string(), "claude-haiku-5-5".to_string()),
        driver::prices::Prices {
            input: 0.1,
            read: 0.01,
            output: None,
        },
    )]
    .into()
}

/// The lines read into a stream of a work whose earlier reports price Haiku 5.5.
fn feed(lines: &[String]) -> Stream {
    let mut stream = claude();
    stream.learned = haiku();
    for line in lines {
        stream.line(line.as_bytes());
    }
    stream
}

fn is_result(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| v["type"] == "result")
}

/// The lines with the stream's one result changed as `change` says.
fn with_result(lines: &[String], change: impl FnOnce(&mut Value)) -> Vec<String> {
    let mut lines = lines.to_vec();
    let at = lines
        .iter()
        .position(|l| is_result(l))
        .expect("the stream holds a result");
    let mut result: Value = serde_json::from_str(&lines[at]).expect("JSON");
    change(&mut result);
    lines[at] = result.to_string();
    lines
}

/// What the program's own result says it spent since the result before it, in millionths of a dollar, summed over its
/// models as the program gives them.
fn told(lines: &[String]) -> u64 {
    let result: Value = serde_json::from_str(lines.iter().find(|l| is_result(l)).expect("a result")).expect("JSON");
    let usd: f64 = (result["model_usage_since_last_result"].as_object().expect("the field"))
        .values()
        .map(|m| m["costUSD"].as_f64().expect("a cost"))
        .sum();
    (usd * 1_000_000.0).round() as u64
}

/// A second message of the same session, as the real stream's but its first line.
fn second(lines: &[String]) -> Vec<String> {
    (lines.iter().skip(1))
        .map(|line| line.replace("msg_011", "msg_022").replace("toolu_01", "toolu_02"))
        .collect()
}

fn without_the_field(result: &mut Value) {
    result
        .as_object_mut()
        .expect("an object")
        .remove("model_usage_since_last_result");
}

// The two real streams: what the program says it spent in their results is what they cost, whatever their calls would
// be priced at: the gave-up stream's last call is one the program's own count leaves out (its `iterations` is empty and
// its $0.0004 is not in the result's cost), so a cost that priced the calls and added the result would differ from the
// program's. A few milliseconds, in memory; a stream of the test's own making could not show that the real lines are
// read so, and the engineer's tests read the first fixture alone.
#[test]
fn a_real_stream_costs_what_its_result_says_it_spent_and_no_call_is_added_to_it() {
    for text in [STREAM, GAVE_UP] {
        let all = lines(text);
        let said = told(&all);
        let stream = feed(&all);
        assert_eq!(stream.cost(), (said, false), "the program's own count, none priced");
        assert!(!stream.estimated());
        let spent = match stream.read(&program()) {
            Ok(read) => read.spent,
            Err(no) => no.spent.expect("a result says what it cost"),
        };
        assert_eq!(spent.took.usd_micros, said);
    }
}

// A result names the models the program spent on, each with its cost: the round's cost is their sum, not the first's
// or the largest. The program's own account is the oracle: its `total_cost_usd` is the sum of the `costUSD` of its
// models, as it is in each real result (one model in the fixtures, several where a subagent runs another). A few
// milliseconds, in memory; no other test has a result of more than one model.
#[test]
fn a_result_of_several_models_costs_the_sum_of_theirs() {
    let lines = with_result(&lines(STREAM), |result| {
        result["model_usage_since_last_result"] = json!({
            "claude-opus-5-5": { "costUSD": 1.25 },
            "claude-haiku-5-5": { "costUSD": 0.5 },
        });
        result["total_cost_usd"] = json!(99.0);
    });
    assert_eq!(feed(&lines).cost(), (1_750_000, false));
    assert_eq!(
        feed(&lines).read(&program()).expect("it reads").spent.took.usd_micros,
        1_750_000
    );
}

// A result that names a model with no cost does not say what the program spent: the calls are priced and the stream
// says so, instead of taking the models that give a cost and leaving the other out. The fixture's calls come to
// $0.002614 at their models' prices, as its own result says. A few milliseconds, in memory.
#[test]
fn a_result_that_names_a_model_with_no_cost_is_priced_from_its_calls_and_says_so() {
    let lines = with_result(&lines(STREAM), |result| {
        result["model_usage_since_last_result"] = json!({
            "claude-haiku-5-5": { "costUSD": 0.5 },
            "claude-opus-5-5": { "inputTokens": 5 },
        });
    });
    assert_eq!(feed(&lines).cost(), (2614, true));
}

// A round of a first message that does not say what it spent and a second that does: the first is priced from its own
// calls alone and the second is told, so that the cost is the first's calls and the second's result, and one reading
// that prices every call when any result says nothing, or none when any result does, is wrong. The other way round is
// the same. A few milliseconds, in memory; the engineer's two-message test has the result of each told.
#[test]
fn of_two_messages_the_one_whose_result_says_nothing_is_priced_and_the_other_is_told() {
    let first = lines(STREAM);
    let silent = with_result(&first, without_the_field);
    let spoken = |usd: f64| {
        with_result(&second(&first), move |result| {
            result["model_usage_since_last_result"] = json!({ "m": { "costUSD": usd } })
        })
    };
    let mut both = silent.clone();
    both.extend(spoken(0.3));
    let stream = feed(&both);
    assert_eq!(stream.results(), 2);
    assert_eq!(stream.cost(), (2614 + 300_000, true));

    let loud = with_result(&first, |result| {
        result["model_usage_since_last_result"] = json!({ "m": { "costUSD": 0.5 } })
    });
    let mut both = loud;
    both.extend(with_result(&second(&first), without_the_field));
    let stream = feed(&both);
    assert_eq!(stream.results(), 2);
    assert_eq!(stream.cost(), (500_000 + 2614, true));
}

// The calls of a result that says the program spent nothing since the one before it cost nothing, and are no estimate:
// a round whose calls to the service all failed, as the program says in a result with an empty
// `model_usage_since_last_result` while its `total_cost_usd` holds the session's whole cost. This is the shape of two of
// the real results kept (an `api_retry` series ended by a synthetic message of no tokens). A few milliseconds, in memory.
#[test]
fn a_result_that_names_no_model_spent_nothing_whatever_the_session_cost_before() {
    let lines: Vec<String> = [
        r#"{"type":"system","subtype":"init","session_id":"s-1","claude_code_version":"9.9.9"}"#,
        r#"{"type":"system","subtype":"api_retry","attempt":10,"max_retries":10}"#,
        r#"{"type":"assistant","parent_tool_use_id":null,"error":"unknown","message":{"id":"synthetic-1","model":"<synthetic>","usage":{"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0},"content":[{"type":"text","text":"API Error"}]}}"#,
        r#"{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":9.4939593,"model_usage_since_last_result":{},"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"result":"API Error: unavailable"}"#,
    ]
    .map(str::to_string)
    .to_vec();
    let stream = feed(&lines);
    assert_eq!(stream.cost(), (0, false));
    let no = stream.read(&program()).expect_err("an error result is no return");
    assert_eq!(no.spent.map(|s| s.took.usd_micros), Some(0));
}

// A result that says nothing of what was spent, printed for a round that made no call, is no estimate: nothing was priced
// from calls, and the flag is what the owner's page marks a round as estimated by. The real kept streams hold 34 such
// results, each `error_during_execution` with `total_cost_usd` 0 and no call (the one here is a session the program no
// longer had, its stream one line); before this work such a try recorded `priced` false. A few milliseconds, in
// memory; no other test reads a stream of no call.
#[test]
fn a_result_of_a_round_that_made_no_call_and_says_nothing_of_cost_is_no_estimate() {
    let lines = vec![
        r#"{"type":"result","subtype":"error_during_execution","duration_ms":0,"is_error":true,"num_turns":0,"session_id":"s-1","total_cost_usd":0,"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0,"iterations":[]},"modelUsage":{},"errors":["No conversation found with session ID: s-1"]}"#
            .to_string(),
    ];
    let stream = feed(&lines);
    assert_eq!(stream.cost(), (0, false));
    assert!(!stream.estimated());
}

// A call's end that comes before its message, or whose start was not kept, still takes the model the message names: the
// price of 100 tokens out, 1,000 read and 2 sent is $0.00006 at Haiku 5.5's prices, and a call of no model has a cost
// that is not known. A few milliseconds, in memory; the engineer's tests give each call its start.
#[test]
fn a_calls_end_before_its_message_or_its_start_is_priced_at_the_model_its_message_names() {
    let end = r#"{"type":"stream_event","parent_tool_use_id":null,"api_message_id":"msg_x","event":{"type":"message_delta","usage":{"input_tokens":2,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":100}}}"#;
    let message = r#"{"type":"assistant","parent_tool_use_id":null,"message":{"id":"msg_x","model":"claude-haiku-5-5","usage":{"input_tokens":2,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":5}}}"#;
    let start = r#"{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"message_start","message":{"id":"msg_x","model":"claude-haiku-5-5","usage":{"input_tokens":2,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":5}}}}"#;
    // 2 × 0.1 + 1,000 × 0.01 + 100 × 0.5 millionths.
    for order in [[end, message], [end, start], [message, end], [start, end]] {
        let stream = feed(&order.map(str::to_string));
        assert_eq!(stream.cost(), (60, true), "{order:?}");
        assert!(!stream.unpriced(), "{order:?}");
    }
    assert!(feed(&[end.to_string()]).unpriced(), "a call of no model");
}

// A call the program reported no cost of, of a model no earlier report of the work prices, a model the code has never
// been told of among them, has a cost that is not known: it adds nothing to what the stream cost, and the stream says
// so, never that it cost nothing. A call of the same model in a work whose reports price it is priced at what they
// tell. Fails where a call is priced from a table of models by their names. A few milliseconds, in memory.
#[test]
fn a_call_no_report_prices_has_a_cost_that_is_not_known() {
    let message = r#"{"type":"assistant","parent_tool_use_id":null,"message":{"id":"msg_y","model":"claude-never-seen-9","usage":{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":10}}}"#;
    let mut unknown = claude();
    unknown.line(message.as_bytes());
    assert_eq!(unknown.cost(), (0, true));
    assert!(unknown.unpriced());
    assert_eq!(
        unknown.took().map(|s| (s.took.usd_micros, s.took.unpriced)),
        Some((0, true))
    );
    let mut known = claude();
    known.learned = [(
        ("claude".to_string(), "claude-never-seen-9".to_string()),
        driver::prices::Prices {
            input: 4.0,
            read: 0.2,
            output: None,
        },
    )]
    .into();
    known.line(message.as_bytes());
    // 100 × 4 + 1,000 × 0.2 + 10 × 20 millionths.
    assert_eq!(known.cost(), (800, true));
    assert!(!known.unpriced());
    // The prices of another program's model of the same name are not this program's.
    let mut other = claude();
    other.learned = [(
        ("other".to_string(), "claude-never-seen-9".to_string()),
        driver::prices::Prices {
            input: 4.0,
            read: 0.2,
            output: None,
        },
    )]
    .into();
    other.line(message.as_bytes());
    assert_eq!(other.cost(), (0, true));
    assert!(other.unpriced());
}

/// What each call of these lines took by the lines' own usage, independent of how the engine reads them: the tokens sent
/// fresh or written to the cache, the tokens read from it and the tokens that came back, as the largest of what the
/// lines of the call say, since a call's lines say its output as it grows, the last as it ended. A stream that has a
/// result is cut before it.
fn by_the_lines_own_usage(lines: &[String]) -> (u64, u64, u64) {
    let mut calls: BTreeMap<String, [u64; 3]> = BTreeMap::new();
    for line in lines {
        let v: Value = serde_json::from_str(line).expect("JSON");
        let (id, usage) = match (v["type"].as_str(), v["event"]["type"].as_str()) {
            (Some("assistant"), _) => (v["message"]["id"].clone(), v["message"]["usage"].clone()),
            (Some("stream_event"), Some("message_start")) => (
                v["event"]["message"]["id"].clone(),
                v["event"]["message"]["usage"].clone(),
            ),
            (Some("stream_event"), Some("message_delta")) => (v["api_message_id"].clone(), v["event"]["usage"].clone()),
            _ => continue,
        };
        let call = calls.entry(id.as_str().expect("an id").to_string()).or_default();
        let at = |key: &str| usage[key].as_u64().unwrap_or(0);
        let sent = at("input_tokens") + at("cache_creation_input_tokens");
        let said = [sent, at("cache_read_input_tokens"), at("output_tokens")];
        for (kept, said) in call.iter_mut().zip(said) {
            *kept = (*kept).max(said);
        }
    }
    calls
        .values()
        .fold((0, 0, 0), |(a, b, c), [x, y, z]| (a + x, b + y, c + z))
}

// A round stopped while its program ran, or cut off before its result, took what its calls took: the real stream of a
// stopped round gives two calls, the second still being written, and the tokens it took are those the lines of its calls
// say, with no result to say them, so that the round is recorded as taking them and not nothing; at the prices of its
// model its cost is known, and with none it is said not to be. Fails where a stream with no result takes nothing. A few
// milliseconds, in memory; the engineer's tests stop a round of a stand-in program.
#[test]
fn a_real_stream_of_a_round_stopped_before_its_result_took_what_its_calls_took() {
    let all = lines(STOPPED);
    let (sent, read, output) = by_the_lines_own_usage(&all);
    // The reference for the lines themselves, from the round's record in the engine's store: the round read 355,361
    // tokens from the cache in its two calls, and sent 15,213 that were not.
    assert_eq!((sent, read, output), (15_213, 355_361, 295));
    let mut stream = claude();
    for line in &all {
        stream.line(line.as_bytes());
    }
    let spent = stream.what_it_took();
    assert_eq!(
        (
            spent.took.uncached_tokens,
            spent.took.cached_tokens,
            spent.took.output_tokens
        ),
        (sent, read, output)
    );
    assert!(
        spent.took.unpriced,
        "no report prices its model: what it cost is not known"
    );
    stream.learned = [(
        ("claude".to_string(), "claude-sonnet-5-5".to_string()),
        driver::prices::Prices {
            input: 3.0,
            read: 0.3,
            output: None,
        },
    )]
    .into();
    let priced = stream.what_it_took();
    assert!(!priced.took.unpriced && priced.took.usd_micros > 0, "{priced:?}");
}

// A round cut before its result that had a subagent make calls took them too: their lines are counted with the session's
// own, and, as the stream gives a subagent's call as its first message alone, with the few output tokens that message
// began with (17, 6 and 16 where the subagent's own record of its calls says 544, 637 and 546), the round is said to have
// cost more than what is counted, not what is counted. Fails where a subagent's calls are left out, or counted as if
// their count were whole. A few milliseconds, in memory.
#[test]
fn a_stream_cut_before_its_result_counts_the_calls_a_subagent_made_and_says_their_count_is_not_whole() {
    let all = lines(SUBAGENT);
    let (sent, read, output) = by_the_lines_own_usage(&all);
    // The session's own calls end with 1,234 and 301 tokens out, and the subagent's three say 17, 6 and 16.
    assert_eq!(output, 1_234 + 301 + 17 + 6 + 16);
    let mut stream = claude();
    stream.learned = [
        (
            ("claude".to_string(), "claude-opus-5-5".to_string()),
            driver::prices::Prices {
                input: 5.0,
                read: 0.5,
                output: None,
            },
        ),
        (
            ("claude".to_string(), "claude-sonnet-5-5".to_string()),
            driver::prices::Prices {
                input: 3.0,
                read: 0.3,
                output: None,
            },
        ),
    ]
    .into();
    for line in &all {
        stream.line(line.as_bytes());
    }
    let took = stream.took_or_not_known().expect("calls");
    assert_eq!(
        (
            took.took.uncached_tokens,
            took.took.cached_tokens,
            took.took.output_tokens
        ),
        (sent, read, output)
    );
    assert!(
        took.took.unpriced,
        "the subagent's calls were counted by their first message"
    );
    assert!(took.took.usd_micros > 0);
}

// A stream cut before its result, as the real stream of a round the command line gave up on is when its result is taken
// away, counts both its calls, the second of which the program's own result leaves out, and every one is priced.
// Fails where only the calls its result counts are, or one is left unpriced. A few milliseconds, in memory.
#[test]
fn a_stream_cut_before_its_result_counts_every_call_it_holds_including_the_one_the_result_leaves_out() {
    let cut: Vec<String> = lines(GAVE_UP).into_iter().filter(|line| !is_result(line)).collect();
    let (sent, read, output) = by_the_lines_own_usage(&cut);
    let stream = feed(&cut);
    let spent = stream.what_it_took();
    assert_eq!(
        (
            spent.took.uncached_tokens,
            spent.took.cached_tokens,
            spent.took.output_tokens
        ),
        (sent, read, output)
    );
    assert!(!spent.took.unpriced, "every call is of a model its reports price");
    // The result counts the first call alone, as its `iterations` hold one: the second is not in it.
    let counted: Value =
        serde_json::from_str(lines(GAVE_UP).iter().find(|l| is_result(l)).expect("the result")).expect("JSON");
    assert_eq!(counted["usage"]["iterations"].as_array().map(Vec::len), Some(1));
    assert!(spent.took.cached_tokens > counted["usage"]["cache_read_input_tokens"].as_u64().expect("a count"));
}

// Where the program tells no cost, a round's cost is what its calls come to. A result whose counts its calls fall short
// of, one of them no number, says some call was not read, so what the calls come to is not the whole cost: the cost is
// said not to be known (decision a-cost-not-reported-is-priced-from-reports-or-not-known). Fails where the estimate
// passes for the cost.
#[test]
fn a_result_that_tells_no_cost_and_counts_more_than_its_calls_leaves_the_cost_not_known() {
    let call = json!({ "type": "assistant", "parent_tool_use_id": null,
        "message": { "id": "msg_1", "model": "claude-haiku-5-5", "usage": { "input_tokens": 100,
            "cache_creation_input_tokens": 0, "cache_read_input_tokens": 1000, "output_tokens": 10 } } });
    // The result counts ten times the input and five times the cache read of the one call read.
    let result = json!({ "type": "result", "subtype": "success", "is_error": false,
        "usage": { "input_tokens": 1000, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 5000,
            "output_tokens": "10" }, "structured_output": {} });
    let stream = feed(&[call.to_string(), result.to_string()]);
    assert!(stream.what_it_took().took.unpriced, "the round");
    assert!(stream.fork_took().expect("spend").unpriced, "a fork of it");
}
