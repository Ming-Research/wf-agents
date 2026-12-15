//! What the carrier reads of a fork's stream, a fork being asked two messages in Claude's command line (an opening and
//! the question): which message an error, a call and a spend belong to. The lines are Claude's own stream format
//! (`result` with `is_error`, `api_error_status`, `usage`, `structured_output`; `assistant` for a call), so the
//! expected values come from what each line says, not from the reader's earlier output.

use std::sync::Arc;

use carry::cli::{Stream, whole};
use program::{NoReturnKind, Program};

const QUESTION: &str = r#"{"type":"user","message":{"content":"Why?"},"parent_tool_use_id":null}"#;

fn claude() -> Arc<dyn Program> {
    Arc::new(claude::Claude)
}

fn words() -> flow::agents::ProgramWords {
    crate::real::beside().cost.program
}

fn error(status: u16, input: u64, output: u64) -> String {
    format!(
        r#"{{"type":"result","subtype":"error_during_execution","is_error":true,"api_error_status":{status},"errors":["failed"],"usage":{{"input_tokens":{input},"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":{output}}}}}"#
    )
}

fn error_without_status(input: u64, output: u64) -> String {
    format!(
        r#"{{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["failed"],"usage":{{"input_tokens":{input},"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":{output}}}}}"#
    )
}

fn success(input: u64, output: u64, text: &str) -> String {
    format!(
        r#"{{"type":"result","subtype":"success","is_error":false,"usage":{{"input_tokens":{input},"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":{output}}},"structured_output":{{"outcome":{{"outputs":{{"found":"{text}"}}}}}}}}"#
    )
}

fn call(id: &str, input: u64, output: u64) -> String {
    format!(
        r#"{{"type":"assistant","message":{{"id":"{id}","model":"claude-sonnet-5-5","usage":{{"input_tokens":{input},"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":{output}}}}},"parent_tool_use_id":null}}"#
    )
}

fn stream(lines: &[String]) -> Stream {
    whole(&claude(), lines.join("\n").as_bytes())
}

// The question's own failure is read from its own message: the opening's 401 is no part of what the question's result
// says, and the question's 529 is not read as the opening's. A question result that says no status is read as one
// with none: a status it does say replaces the opening's in any case, so only a result without one shows an opening's
// status carried into the reading of a later message, which would make a tool tell the caller of an authentication
// failure that the question never met.
#[test]
fn a_questions_failure_is_read_without_the_status_of_the_opening_before_it() {
    let lines = [error(401, 0, 0), QUESTION.to_string(), error(529, 0, 0)];
    let both = stream(&lines);
    assert_eq!(both.results(), 2);
    let no = both.read(&words()).expect_err("the question failed");
    assert_eq!(no.kind, NoReturnKind::ProgramError);
    assert_eq!(no.said.status, Some(529));
    // The opening's failure is what it was.
    let (_, opening) = both.previous_message_failure().expect("the opening failed");
    assert_eq!(opening.status, Some(401));
    let lines = [error(401, 0, 0), QUESTION.to_string(), error_without_status(0, 0)];
    let no = stream(&lines).read(&words()).expect_err("the question failed");
    assert_eq!(no.said.status, None);
}

// A question that was begun and never finished does not hold the failure of the opening either, and the opening's is
// still told apart. Where the question made a call, the call's own line says no status; where it did not, nothing of
// the question's has been read, so only a reading that begins each message afresh holds none.
#[test]
fn an_unfinished_question_holds_none_of_the_openings_failure() {
    for (question_call, calls) in [(None, None), (Some(call("q", 7, 3)), Some(true))] {
        let lines: Vec<String> = [error(401, 0, 0), QUESTION.to_string()]
            .into_iter()
            .chain(question_call)
            .collect();
        let stream = stream(&lines);
        assert_eq!(stream.results(), 1);
        let (_, unfinished) = stream.unfinished_failure().expect("no result for the question");
        assert_eq!(unfinished.status, None, "{lines:?}");
        let (_, opening) = stream.previous_message_failure().expect("the opening failed");
        assert_eq!(opening.status, Some(401));
        assert_eq!(stream.message_calls(2), calls);
    }
}

// An opening that succeeded leaves nothing to report as the opening's failure.
#[test]
fn an_opening_that_succeeded_has_no_failure_to_report() {
    let lines = [success(4, 2, "opening"), QUESTION.to_string(), call("q", 7, 3)];
    let stream = stream(&lines);
    assert_eq!(stream.results(), 1);
    assert!(stream.previous_message_failure().is_none());
}

// A paid opening that failed followed by a question that answered: the answer is taken, and the spend is both
// messages'.
#[test]
fn a_valid_answer_after_a_failed_opening_is_taken_with_both_messages_spend() {
    let lines = [error(529, 4, 2), QUESTION.to_string(), success(7, 3, "found it")];
    let stream = stream(&lines);
    let read = stream.read(&words()).expect("the question answered");
    assert_eq!(read.structured["outcome"]["outputs"]["found"], "found it");
    assert_eq!(stream.message_calls(2), Some(true));
    let took = stream.fork_took().expect("both reported usage");
    assert_eq!(
        (took.uncached_tokens, took.output_tokens, took.cached_tokens),
        (4 + 7, 2 + 3, 0)
    );
}

// Tokens reported on the question's result show that it reached the model, though no call line was printed; a result
// that reports none, and no call, shows that no call was reported; a result with an unreadable line before it cannot
// show that. The opening's tokens never stand for the question's.
#[test]
fn the_question_is_said_to_have_a_call_only_by_its_own_tokens_or_call_lines() {
    let paid_opening = success(50, 5, "opening");
    let with_tokens = stream(&[paid_opening.clone(), QUESTION.to_string(), error(529, 7, 0)]);
    assert_eq!(with_tokens.message_calls(2), Some(true));
    let without = stream(&[paid_opening.clone(), QUESTION.to_string(), error(529, 0, 0)]);
    assert_eq!(without.message_calls(2), Some(false));
    let torn = stream(&[
        paid_opening.clone(),
        QUESTION.to_string(),
        "{not json".to_string(),
        error(529, 0, 0),
    ]);
    assert_eq!(torn.message_calls(2), None);
    // The opening is not the question.
    let only_opening = stream(&[paid_opening]);
    assert_eq!(only_opening.message_calls(1), Some(true));
    assert_eq!(only_opening.message_calls(2), None);
}

// The program's text with no structured return is told from a program error, and an error is not read as the plain
// reply of the opening.
#[test]
fn a_plain_reply_and_an_error_are_different_kinds_of_no_return() {
    let plain = r#"{"type":"result","subtype":"success","is_error":false,"result":"I would rather not say.","usage":{"input_tokens":1,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":1}}"#;
    let lines = [success(4, 2, "opening"), QUESTION.to_string(), plain.to_string()];
    let no = stream(&lines).read(&words()).expect_err("no structured return");
    assert_eq!(no.kind, NoReturnKind::MissingReturn);
    let lines = [success(4, 2, "opening"), QUESTION.to_string(), error(529, 0, 0)];
    let no = stream(&lines).read(&words()).expect_err("an error");
    assert_eq!(no.kind, NoReturnKind::ProgramError);
}
