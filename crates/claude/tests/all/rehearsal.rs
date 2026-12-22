use claude::rehearsal;
use serde_json::{Value, json};

// A session that goes on is read while the program appends to it, so its last line may be half written, even in the
// middle of a character. A JSON Lines file (jsonlines.org) is whole only up to its last line end, and nothing after
// the message the fork begins at is copied. Fails where such a tail refuses the cut.
#[test]
fn a_session_still_being_written_is_cut_at_the_message() {
    let kept = format!(
        "{}\n",
        json!({ "type": "user", "uuid": "u-1", "timestamp": "2026-01-01T00:00:00Z",
                "message": { "role": "user", "content": "the round's words" } })
    );
    let half = r#"{"type":"assistant","uuid":"a-1","message":{"role":"assistant","content":""#;
    let mut inside_a_character = half.as_bytes().to_vec();
    inside_a_character.extend_from_slice(&"中".as_bytes()[..1]);
    for tail in [half.as_bytes(), &inside_a_character] {
        let session = [kept.as_bytes(), tail].concat();
        let cut = rehearsal::cut(&session, "u-1", "AFTER-CUT").unwrap_or_else(|why| panic!("{why}"));
        let added = cut
            .session
            .strip_prefix(kept.as_bytes())
            .expect("the recorded line is kept");
        let added: Value = serde_json::from_slice(added).expect("one whole record follows");
        assert_eq!(added["message"]["content"], "AFTER-CUT");
    }
}

// The paths of the Messages API are `/v1/messages` and `/v1/messages/count_tokens`, and the program adds a query to
// them. Fails where a call with a query is not judged as a call of the model, or a token count is taken for one.
#[test]
fn a_call_of_the_model_is_told_from_the_other_requests_by_its_path() {
    for (path, status, call) in [
        ("/v1/messages", 200, true),
        ("/v1/messages?beta=true", 200, true),
        ("/v1/messages/count_tokens?beta=true", 200, false),
        ("/", 404, false),
    ] {
        let answer = rehearsal::stand_in(path);
        assert_eq!((answer.status, answer.model_call), (status, call), "{path}");
    }
}
