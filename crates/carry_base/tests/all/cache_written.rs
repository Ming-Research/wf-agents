//! How long what a round wrote to the cache is kept, where its program printed no result.

use std::sync::Arc;

use carry_base::cli::Stream;
use claude::Claude;
use program::Program;
use serde_json::json;

// A round cut off says how long what it wrote is kept only from what each of its calls said; a call that wrote and said
// none makes it not known, never five minutes, and one that wrote nothing keeps it known. Reference: the service's
// usage, `cache_creation` with `ephemeral_1h_input_tokens` and `ephemeral_5m_input_tokens`.
#[test]
fn a_cut_off_round_knows_what_is_kept_an_hour_only_where_every_call_that_wrote_says_it() {
    let program: Arc<dyn Program> = Arc::new(Claude);
    let call = |id: &str, written: u64, split: Option<(u64, u64)>| {
        let mut usage = json!({ "input_tokens": 100, "cache_creation_input_tokens": written,
            "cache_read_input_tokens": 0, "output_tokens": 10 });
        if let Some((long, short)) = split {
            usage["cache_creation"] = json!({ "ephemeral_1h_input_tokens": long, "ephemeral_5m_input_tokens": short });
        }
        json!({ "type": "assistant", "parent_tool_use_id": null,
            "message": { "id": id, "model": "claude-opus-5-5", "usage": usage } })
        .to_string()
    };
    let of = |lines: &[String]| {
        let mut stream = Stream::of(&program);
        for line in lines {
            stream.line(line.as_bytes());
        }
        let took = stream.what_it_took().took;
        (took.cache_written_tokens, took.cache_written_long_tokens)
    };
    let said = call("msg_1", 10, Some((4, 6)));
    assert_eq!(of(std::slice::from_ref(&said)), (Some(10), Some(4)));
    assert_eq!(of(&[said.clone(), call("msg_2", 0, None)]), (Some(10), Some(4)));
    assert_eq!(of(&[said, call("msg_2", 5, None)]), (Some(15), None));
}
