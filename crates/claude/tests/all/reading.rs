//! What the reader of Claude's stream says of a usage, through the interface of the crate program. The oracle of each
//! test is the service's protocol, in which a count is a whole number, and what is left out or null is none.

use program::Program;
use serde_json::{Value, json};

// The split of the written tokens may be left out or null; where it is given it holds the count kept an hour, and one
// that does not leaves the usage not counted, not read as nothing kept an hour. Fails where a malformed split is read
// as none.
#[test]
fn a_split_of_the_written_tokens_that_gives_no_count_leaves_the_usage_not_counted() {
    let cases = [
        (None, true),
        (Some(Value::Null), true),
        (Some(json!({ "ephemeral_1h_input_tokens": 0 })), true),
        (Some(json!({})), false),
        (Some(json!({ "ephemeral_1h_input_tokens": "3" })), false),
        (Some(json!("3")), false),
    ];
    let mut wrong = Vec::new();
    for (split, counted) in &cases {
        let mut usage = json!({ "input_tokens": 5, "output_tokens": 1,
            "cache_read_input_tokens": 0, "cache_creation_input_tokens": 3 });
        if let Some(split) = split {
            usage["cache_creation"] = split.clone();
        }
        let mut read = claude::Claude.reader();
        let call = json!({ "type": "assistant", "parent_tool_use_id": null,
            "message": { "id": "m1", "model": "claude-x", "usage": usage } });
        read.line(call.to_string().as_bytes());
        if read.calls()[0].unreadable == *counted {
            wrong.push(format!("call, {split:?}"));
        }
        let mut read = claude::Claude.reader();
        read.line(json!({ "type": "result", "usage": usage }).to_string().as_bytes());
        if read.results()[0].uncounted == *counted {
            wrong.push(format!("result, {split:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// The context a result ends with is the prompt of its last iteration, and none where a count of that prompt is not one:
// not the sum of the counts that are. Fails where a bad cache count is read as no tokens in the context.
#[test]
fn a_last_iteration_with_a_cache_count_that_is_no_number_tells_no_context() {
    let context = |read_from_cache: Value| {
        let last = json!({ "input_tokens": 5, "output_tokens": 1, "cache_creation_input_tokens": 2,
            "cache_read_input_tokens": read_from_cache });
        let result = json!({ "type": "result", "usage": { "input_tokens": 5, "output_tokens": 1,
            "cache_creation_input_tokens": 2, "cache_read_input_tokens": 100, "iterations": [last] } });
        let mut read = claude::Claude.reader();
        read.line(result.to_string().as_bytes());
        read.results()[0].usage.context
    };
    assert_eq!(context(json!(100)), Some(107));
    assert_eq!(context(json!("100")), None);
}
