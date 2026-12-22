//! Adversarial tests of the reading of a return. Reference: the acceptance of the work (a return in the form, or one of
//! the few shapes it names, is read; anything else, an unknown field, a required field made up, is an `Err`), and the
//! JSON grammar (RFC 8259) for what a string holding a form is.

use super::*;

fn form() -> Value {
    json!({"outcome": {"dealt_with": ["request"], "outputs": {"plan": "Greet."}}})
}

fn planned(content: &str) -> Result<Came, String> {
    Ok(Came {
        dealt_with: Some(vec!["request".into()]),
        writes: vec![handed("plan", content, true, None)],
        ..Came::default()
    })
}

#[test]
fn a_null_unknown_field_in_a_question_still_fails() {
    for r in [
        json!({"outcome": {"outputs": {"write_questions": [{"name": "q", "withdrawn": "x", "bogus": null}]}}}),
        json!({"outcome": {"outputs": {"write_questions": [{"name": "q", "waits": false, "recommends": 1, "ask": "Which?",
            "options": [], "bogus": null}]}}}),
    ] {
        assert!(read(&r).is_err(), "{r} is taken");
    }
}

#[test]
fn a_null_unknown_field_in_a_kind_or_the_form_still_fails() {
    for r in [
        json!({"outcome": {"dealt_with": [], "bogus": null}}),
        json!({"outcome": {}, "bogus": null}),
    ] {
        assert!(read(&r).is_err(), "{r} is taken");
    }
}

#[test]
fn a_question_with_both_shapes_filled_fails() {
    let r = json!({"outcome": {"outputs": {"write_questions": [{"name": "q", "waits": false, "recommends": 1, "ask": "Which?",
        "options": [], "withdrawn": "No longer."}]}}});
    assert!(read(&r).is_err());
}

#[test]
fn only_one_level_of_wrapping_is_taken() {
    assert!(read(&json!({"a": {"b": form()}})).is_err());
    assert!(read(&json!({"a": [form()]})).is_err());
    assert!(read(&json!({"a": 1})).is_err());
    assert!(read(&json!({"a": null})).is_err());
    assert!(read(&json!({"a": "nothing"})).is_err());
}

#[test]
fn a_kind_is_never_unwrapped() {
    assert!(read(&json!({"outcome": form()})).is_err());
    assert!(read(&json!({"tools": form()})).is_err());
}

#[test]
fn a_list_string_that_is_not_a_list_fails() {
    for list in [json!("{}"), json!("nothing"), json!(1), json!({})] {
        let r = json!({"outcome": {"dealt_with": list}});
        assert!(read(&r).is_err(), "{r} is taken");
        let r = json!({"tools": {"query": list}});
        assert!(read(&r).is_err(), "{r} is taken");
    }
}

#[test]
fn a_return_that_is_not_an_object_or_string_fails() {
    for r in [json!(null), json!(1), json!(true), json!([form()]), json!([])] {
        assert!(read(&r).is_err(), "{r} is taken");
    }
}

#[test]
fn a_string_of_a_non_object_or_with_other_trailing_text_fails() {
    let text = form().to_string();
    assert!(read(&json!(format!("[{text}]"))).is_err());
    assert!(read(&json!(format!("{text}{text}"))).is_err());
    assert!(read(&json!(format!("{text})"))).is_err());
    assert!(read(&json!(format!("```json\n{text}\n```"))).is_err());
    assert!(read(&json!("")).is_err());
    assert!(read(&json!("{")).is_err());
}

#[test]
fn a_content_that_looks_like_json_is_kept_whole() {
    let content = r#"{"outcome": {}}}"#;
    let r = json!({"outcome": {"dealt_with": ["request"], "outputs": {"plan": content}}});
    assert_eq!(read(&r), planned(content));
    assert_eq!(read(&json!({"o": r.clone()})), planned(content));
    assert_eq!(read(&json!(r.to_string())), planned(content));
}

#[test]
fn a_wrapped_string_form_with_trailing_brackets_is_read() {
    let text = format!("{}]}}", form());
    assert_eq!(read(&json!({"return": text})), planned("Greet."));
}

/// The text of an object without its last closing brace.
fn unclosed(object: &Value) -> String {
    let text = object.to_string();
    text.strip_suffix('}').expect("the text of an object").to_string()
}

// The model at times writes an object of the form as a string and leaves out its last closing brace. Fails where a place
// of the form that takes an object as a string does not take it so.
#[test]
fn an_object_written_as_a_string_without_its_last_brace_is_read() {
    let outcome = &form()["outcome"];
    for r in [
        json!({"outcome": unclosed(outcome)}),
        json!({"outcome": format!("{}\n", unclosed(outcome))}),
        json!({"outcome": {"dealt_with": ["request"], "outputs": unclosed(&outcome["outputs"])}}),
        json!(unclosed(&form())),
        json!({"return": unclosed(&form())}),
    ] {
        assert_eq!(read(&r), planned("Greet."), "{r}");
    }
    let tools = json!({"query": [{"sql": "select 1"}]});
    assert_eq!(
        read(&json!({"tools": unclosed(&tools)})),
        read(&json!({"tools": tools}))
    );
}

// Fails where more than the one missing brace is made up, or where a slip of another kind is mended.
#[test]
fn an_object_string_that_lacks_more_than_its_last_brace_fails() {
    for text in [
        // Nothing in it.
        "{",
        " { ",
        // A bracket inside it open too: a brace, and a square one.
        r#"{"dealt_with": ["request"], "outputs": {"plan": "Greet.""#,
        r#"{"outputs": {}, "dealt_with": ["request""#,
        // Cut off within a string, after a comma, after a name and after its colon.
        r#"{"dealt_with": ["request"], "outputs": {"plan": "Gre"#,
        r#"{"dealt_with": ["request"],"#,
        r#"{"dealt_with": ["request"], "outputs""#,
        r#"{"dealt_with": ["request"], "outputs":"#,
        // Closed too early, with more fields after it, with and without a last brace.
        r#"{"dealt_with": ["request"], "outputs": {}}, "observations": ["x"]}"#,
        r#"{"dealt_with": ["request"], "outputs": {}}, "observations": ["x"]"#,
        // A line break as it is within a string, with and without a last brace.
        "{\"dealt_with\": [\"request\"], \"outputs\": {\"plan\": \"Greet.\nTwice.\"}}",
        "{\"dealt_with\": [\"request\"], \"outputs\": {\"plan\": \"Greet.\nTwice.\"}",
        // A list, which a brace does not close.
        r#"["request""#,
    ] {
        assert!(read(&json!({"outcome": text})).is_err(), "{text} is taken");
    }
}

// The object read is held to the form as any other. Fails where an unknown field, a field of another type, or a kind
// within a kind is taken because a brace was added.
#[test]
fn an_object_string_without_its_last_brace_is_held_to_the_form() {
    for outcome in [
        json!({"dealt_with": ["request"], "bogus": 1}),
        json!({"dealt_with": [1]}),
        json!({"dealt_with": ["request"], "outputs": ["plan"]}),
        form(),
    ] {
        let r = json!({"outcome": unclosed(&outcome)});
        assert!(read(&r).is_err(), "{r} is taken");
    }
}

#[test]
fn a_content_that_looks_like_json_without_its_last_brace_is_kept_whole() {
    let content = unclosed(&form());
    let r = json!({"outcome": {"dealt_with": ["request"], "outputs": {"plan": content}}});
    assert_eq!(read(&r), planned(&content));
    assert_eq!(read(&json!({"outcome": unclosed(&r["outcome"])})), planned(&content));
}

#[test]
fn a_return_of_both_kinds_is_read_whole_for_the_run_s_check_to_send_back() {
    let mut r = form();
    r["tools"] = json!({"query": [{"sql": "select 1"}]});
    let came = read(&r).expect("it is read");
    assert_eq!(came.dealt_with, Some(vec!["request".into()]));
    assert_eq!(came.asks.len(), 1);
    assert_eq!(came.writes.len(), 1);
    assert_eq!(came.found, [Unmet::AsksAndWorks]);
}

#[test]
fn a_choice_of_more_or_other_members_than_its_value_and_why_is_not_one() {
    for choice in [
        json!({"value": "yes"}),
        json!({"value": "yes", "why": "x", "more": "y"}),
        json!({"value": 1, "why": "x"}),
        json!({"value": "yes", "because": "x"}),
        json!(["yes", "x"]),
        json!(null),
    ] {
        let r = json!({"outcome": {"dealt_with": ["request"], "outputs": {"ok": choice}}});
        let came = read(&r).expect("it is read");
        assert_eq!(came.found, [Unmet::NoValue { block: "ok".into() }], "{choice}");
        assert!(came.writes.is_empty(), "{choice}");
    }
}

/// A return of the cell `write` with the block `name` written beside `outputs`, or inside it.
fn with_block(name: &str, content: &Value, beside: bool) -> Value {
    let mut outcome = json!({"dealt_with": ["request"], "outputs": {}});
    if beside {
        outcome[name] = content.clone();
    } else {
        outcome["outputs"][name] = content.clone();
    }
    json!({"outcome": outcome})
}

#[test]
fn a_block_beside_outputs_is_read_as_the_same_block_in_them_whatever_it_holds() {
    // Reference: the item's rule, a block the cell writes beside `outputs` means the block in them, so the reading of
    // the two returns is the same, an error included.
    let contents = [
        json!(null),
        json!(1),
        json!(true),
        json!(""),
        json!("Greet."),
        json!(["a"]),
        json!({"a": 1}),
        json!({"value": "yes"}),
        json!({"value": "yes", "why": "x"}),
        json!("{\"value\": \"yes\", \"why\": \"x\"}"),
        json!("[]"),
        json!("not a list"),
        json!([{"name": "q", "withdrawn": "No longer."}]),
        json!([{"name": "q", "waits": false, "recommends": 1, "ask": "Which?", "options": [], "withdrawn": null}]),
        json!([1]),
        json!([{"name": null, "withdrawn": "x"}]),
    ];
    for name in ["plan", "ok", "write_questions"] {
        for content in &contents {
            let beside = with_block(name, content, true);
            let inside = with_block(name, content, false);
            assert_eq!(read(&beside), read(&inside), "{name} = {content}");
        }
    }
}

#[test]
fn a_block_beside_outputs_is_moved_when_outputs_is_left_out_or_the_return_is_wrapped() {
    let outcome = json!({"dealt_with": ["request"], "plan": "Greet.", "ok": {"value": "yes", "why": "It says how."}});
    let form = json!({"outcome": outcome});
    for r in [
        form.clone(),
        json!({"return": form.clone()}),
        json!({"return": form.to_string()}),
        json!(form.to_string()),
        json!({"outcome": outcome.to_string()}),
    ] {
        let came = read(&r).expect("it is read");
        assert_eq!(came.writes.len(), 2, "{r}");
        assert_eq!(came.writes[0], handed("plan", "Greet.", true, None), "{r}");
        assert_eq!(came.writes[1], handed("ok", "It says how.", true, Some("yes")), "{r}");
        assert!(came.found.is_empty(), "{r}");
    }
}

#[test]
fn a_block_beside_outputs_and_also_in_outputs_written_as_a_string_is_not_read() {
    let mut r = json!({"outcome": {"dealt_with": ["request"], "plan": "At noon."}});
    for outputs in [json!({"plan": "Greet."}).to_string(), json!({"plan": null}).to_string()] {
        r["outcome"]["outputs"] = json!(outputs);
        let error = read(&r).expect_err("it is taken");
        assert!(error.contains("plan"), "{error}");
    }
}

#[test]
fn a_block_beside_outputs_in_a_return_that_also_asks_for_tools_is_still_both_kinds() {
    let mut r = json!({"outcome": {"dealt_with": ["request"], "plan": "Greet."}});
    r["tools"] = json!({"query": [{"sql": "select 1"}]});
    let came = read(&r).expect("it is read");
    assert_eq!(came.writes, [handed("plan", "Greet.", true, None)]);
    assert_eq!(came.asks.len(), 1);
    assert_eq!(came.found, [Unmet::AsksAndWorks]);
}

#[test]
fn a_block_of_the_cell_beside_a_tool_request_is_not_moved() {
    // Only the kind that does the work holds blocks.
    let r = json!({"tools": {"plan": []}});
    let came = read(&r).expect("it is read");
    assert!(came.writes.is_empty());
    assert_eq!(came.found, [Unmet::NotATool { name: "plan".into() }]);
}

#[test]
fn a_cell_with_a_block_named_as_a_field_of_the_form_keeps_what_it_wrote_in_outputs() {
    // Reference: the form (`flow::agents::OUTPUTS` and the kind's fields): the field `outputs` holds the blocks, whatever
    // the cell's blocks are called. A block named as a field of the form is written inside `outputs`, as before.
    for field in [
        "outputs",
        "observations",
        "meaning_unchanged",
        "dealt_with",
        "protected_changes",
        "expected_changes",
    ] {
        let write = WRITE.replace(
            r#"outputs = ["plan", "ok", "write_questions"]"#,
            &format!(r#"outputs = ["plan", "ok", "{field}", "write_questions"]"#),
        );
        let block = format!("blocks/{field}.toml");
        let flow = compiled(FLOW, &write, &[(block.as_str(), "shown = true\n")]);
        let r = work();
        let came = came(&r, &flow, cell(&flow), &beside()).map(|reading| reading.came);
        assert_eq!(came, Ok(worked()), "a block named {field}");
    }
}
