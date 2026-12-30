//! The form of a return of a line, made of the flow and of what is written beside it: the engine's fields of the kind
//! that does the cell's work, in the order the return gives them, `outputs` holding exactly the blocks the cells of the
//! line write, each in its shape; and the tools the flow names, in the kind that asks for tools and nothing beside them;
//! with no choice at its top, and the same for every cell of the line.

use crate::support;

use std::path::{Path, PathBuf};

use decide::BlockId;
use flow::agents::Agents;
use flow::{Compiled, FLOW_FILE, Has, Kind, form};
use serde_json::{Value, json};

use support::{compiled, edit, valid};

/// What is written beside the repository's flows.
fn beside() -> Agents {
    support::read_beside()
}

/// A file of `agents/` beside the repository's flows as the TOML reader alone reads it, as JSON: the reference the
/// shapes of the form are held to.
fn raw(file: &str) -> Value {
    let text = std::fs::read_to_string(repository_flows().join("agents").join(file)).unwrap();
    let table: toml::Table = text.parse().unwrap_or_else(|e| panic!("{file}: {e}"));
    serde_json::to_value(table).unwrap()
}

/// The small flow, its `flow.toml` naming these tools.
fn small_with_tools(tools: &str) -> Compiled {
    let source = edit(
        valid(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        &format!("data = [\"request\", \"main\"]\ntools = {tools}"),
    );
    compiled(&source)
}

/// The form, as JSON read back.
fn parsed(form: &str) -> Value {
    serde_json::from_str(form).expect("the form is JSON")
}

/// The names of an object's members in the order the text writes them, from where `from` is first written in it.
fn in_order(form: &str, from: &str, object: &Value) -> Vec<String> {
    let Value::Object(members) = object else {
        panic!("{object} is no object");
    };
    let start = form.find(from).expect("it is written");
    let written = &form[start..];
    let mut names: Vec<&String> = members.keys().collect();
    // A member of the object stands less deep than one of the same name in a schema nested in it.
    names.sort_by_key(|name| {
        let key = format!("\"{name}\":");
        let (_, at) = (written.match_indices(&key))
            .map(|(at, _)| (depth(&written[..at]), at))
            .min()
            .expect("the member is written");
        at
    });
    names.into_iter().cloned().collect()
}

/// How many objects and arrays are open at the end of `json`, counted from its start, those in its texts left out.
fn depth(json: &str) -> i64 {
    let (mut depth, mut text, mut escaped) = (0, false, false);
    for c in json.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' if text => escaped = true,
            '"' => text = !text,
            '{' | '[' if !text => depth += 1,
            '}' | ']' if !text => depth -= 1,
            _ => {}
        }
    }
    depth
}

/// The blocks the form lists in `outputs`, in the order it writes them.
fn listed(form: &str) -> Vec<String> {
    let outputs = &parsed(form)["properties"]["outcome"]["properties"]["outputs"];
    in_order(form, "\"outputs\": {", &outputs["properties"])
}

/// The blocks the agent cells of the line write, each once, in the order of the walk and of each cell's outputs.
fn written_by(flow: &Compiled, line: &str) -> Vec<String> {
    let mut blocks: Vec<String> = Vec::new();
    for cell in (flow.flow.cells().iter()).filter(|c| {
        (flow.cells.iter()).any(|s| s.id == c.id && s.kind == Kind::Agent && s.line.as_deref() == Some(line))
    }) {
        for block in &cell.outputs {
            if !blocks.iter().any(|b| b == block.as_str()) {
                blocks.push(block.as_str().to_string());
            }
        }
    }
    blocks
}

/// The shape of a choice of these values, as the form holds it.
fn choice(values: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": { "value": { "type": "string", "enum": values }, "why": { "type": "string" } },
        "required": ["value", "why"],
        "additionalProperties": false,
    })
}

#[test]
fn a_line_s_form_lists_in_outputs_exactly_the_blocks_its_cells_write_each_in_its_shape() {
    let flow = compiled(&valid());
    let review = form::form(&flow, &beside(), "review").expect("the form is made");
    // The engine's fields, in the order the return's file gives them, each in the shape its own file gives; the blocks
    // the line's cells write are the members of `outputs`.
    let fields: Vec<String> = raw("return/return.toml")["form"]["outcome"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap().to_string())
        // A field of named waits is only of a flow that says `named_waits`, which the small flow does not.
        .filter(|name| raw(&format!("return/fields/{name}.toml"))["named_waits"] != json!(true))
        .collect();
    let mut properties = serde_json::Map::new();
    let mut required = Vec::new();
    for name in &fields {
        let file = raw(&format!("return/fields/{name}.toml"));
        if file["required"] == json!(true) {
            required.push(json!(name));
        }
        properties.insert(name.clone(), file["shape"].clone());
    }
    properties.insert(
        "outputs".to_string(),
        json!({
            "type": "object",
            "properties": { "needs_design": choice(&["yes", "no"]), "opinions": { "type": "string" } },
            "additionalProperties": false,
        }),
    );
    assert_eq!(
        parsed(&review),
        json!({
            "type": "object",
            "properties": {
                "outcome": {
                    "type": "object",
                    "properties": properties,
                    "required": required,
                    "additionalProperties": false,
                },
            },
            "minProperties": 1,
            "maxProperties": 1,
            "additionalProperties": false,
        })
    );
    assert!(
        required.contains(&json!("dealt_with")) && fields.len() > 2,
        "{fields:?}"
    );
    let outcome = &parsed(&review)["properties"]["outcome"]["properties"];
    assert_eq!(in_order(&review, "\"outcome\"", outcome), fields);
    // Each line's form lists the blocks of its own cells, in the order of the walk, and no other.
    for line in flow.lines.keys() {
        let form = form::form(&flow, &beside(), line).expect("the form is made");
        assert_eq!(listed(&form), written_by(&flow, line), "{line}");
    }
    let engineer = form::form(&flow, &beside(), "engineer").expect("the form is made");
    assert_eq!(listed(&engineer), ["plan", "design", "reply"]);
}

/// The directory that holds the flows of the repository.
fn repository_flows() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

/// The engineer's flow as the repository defines it, compiled against what the engine has for it.
fn engineer() -> Compiled {
    let source = flow::read(&repository_flows().join("engineer")).expect("the engineer's flow is read");
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = Has {
        sources: names(&[
            "completion_hold",
            "reach_declaration",
            "answer",
            "asked",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "running",
            "head",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "batch_return",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
            "conversation",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "deliver",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        system: names(&["guide", "constitution", "tree_rules", "how_you_work_here"]),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the engineer's flow compiles")
}

// A cell's questions are in the form of its line, in the shape their file gives, and in no other line's: a cell of a
// line that writes none is not told by its form that it may ask. So are its words, a text.
#[test]
fn the_engineer_s_lines_each_list_their_cells_blocks_and_only_those_that_write_questions_have_them() {
    let flow = engineer();
    let beside = beside();
    let source = |block: &str| flow.blocks[&BlockId::from(block)].writers.outside.clone();
    let questions = flow.blocks[&BlockId::from("r1_questions")]
        .shape
        .clone()
        .expect("the questions' shape")
        .0;
    let questions = serde_json::to_value(&questions).expect("the shape is JSON");
    for line in flow.lines.keys() {
        let form = form::form(&flow, &beside, line).expect("the form is made");
        // Its size, which every call of the line's session sends: printed, to be read where it grows.
        eprintln!("the form of the line {line}: {} bytes", form.len());
        let blocks = written_by(&flow, line);
        assert_eq!(listed(&form), blocks, "{line}");
        let outputs = &parsed(&form)["properties"]["outcome"]["properties"]["outputs"];
        assert_eq!(outputs["additionalProperties"], json!(false), "{line}");
        for block in &blocks {
            if source(block).as_deref() == Some("answer") {
                assert_eq!(outputs["properties"][block], questions, "{line} {block}");
            }
        }
        for block in &blocks {
            let declared = &flow.blocks[&BlockId::from(block.as_str())];
            if let Some(values) = &declared.values {
                let values: Vec<&str> = values.iter().map(String::as_str).collect();
                assert_eq!(outputs["properties"][block], choice(&values), "{line} {block}");
            }
        }
    }
    let asking: Vec<&str> = (flow.lines.keys().map(String::as_str))
        .filter(|line| (written_by(&flow, line).iter()).any(|b| source(b).as_deref() == Some("answer")))
        .collect();
    let quiet: Vec<&str> = (flow.lines.keys().map(String::as_str))
        .filter(|line| !asking.contains(line))
        .collect();
    assert!(!asking.is_empty() && !quiet.is_empty(), "{asking:?} {quiet:?}");
}

#[test]
fn the_tools_a_flow_names_are_each_a_list_of_requests_in_the_kind_that_asks_for_tools_beside_the_two_reasons() {
    let form = form::form(&small_with_tools("[\"query\"]"), &beside(), "engineer").expect("the form is made");
    let form_value = parsed(&form);
    let tools = &form_value["properties"]["tools"];
    let most = beside().tools["query"].requests;
    assert_eq!(
        tools,
        &json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": { "sql": { "type": "string" } },
                        "required": ["sql"],
                        "additionalProperties": false,
                    },
                    "maxItems": most,
                },
                "protected_changes": { "type": "object", "additionalProperties": { "type": "string" } },
                "expected_changes": { "type": "object", "additionalProperties": { "type": "string" } },
            },
            "additionalProperties": false,
        })
    );
    assert_eq!(in_order(&form, "{", &form_value["properties"]), ["tools", "outcome"]);
}

#[test]
fn the_form_is_two_spaces_to_a_level_and_the_same_each_time_it_is_made() {
    let flow = small_with_tools("[\"query\"]");
    let form = form::form(&flow, &beside(), "engineer").expect("the form is made");
    assert!(
        form.starts_with("{\n  \"type\": \"object\",\n  \"properties\": {\n    \"tools\": {"),
        "{form}"
    );
    assert_eq!(form::form(&flow, &beside(), "engineer"), Ok(form));
}

// The form a session is given is a function of its line alone: a cell of another line writing other blocks leaves it
// as it is, and one of the line's own cells writing another block changes it.
#[test]
fn a_line_s_form_is_the_same_whatever_the_cells_of_other_lines_write() {
    let flow = compiled(&valid());
    let engineer = form::form(&flow, &beside(), "engineer").expect("the form is made");
    let review = form::form(&flow, &beside(), "review").expect("the form is made");
    // The judge, of the review's line, writes no opinions, which people still write.
    let fewer = compiled(&edit(
        valid(),
        "cells/judge.toml",
        "outputs = [\"needs_design\", \"opinions\"]",
        "outputs = [\"needs_design\"]",
    ));
    assert_eq!(form::form(&fewer, &beside(), "engineer"), Ok(engineer));
    let narrower = form::form(&fewer, &beside(), "review").expect("the form is made");
    assert_ne!(narrower, review);
    assert_eq!(listed(&narrower), ["needs_design"]);
}

// The form is made in three parts, which together are the form as it is sent: the engine's fields, with the kind that
// asks for tools holding no tool, only the fields beside them, and `outputs` no block; the line's blocks, as `outputs`
// holds them; and the flow's tools, as that kind holds them. Nothing is in two of them.
#[test]
fn the_three_parts_of_a_line_s_form_together_are_the_form_and_none_holds_what_another_does() {
    let flow = small_with_tools("[\"query\"]");
    for line in ["engineer", "review"] {
        let form = parsed(&form::form(&flow, &beside(), line).expect("the form is made"));
        let parts = form::parts(&flow, &beside(), line).expect("the parts are made");
        let fields = parsed(&parts.fields);
        let blocks = parsed(parts.blocks.as_deref().expect("the form has outputs"));
        let tools = parsed(parts.tools.as_deref().expect("the flow names a tool"));
        let reasons = fields["properties"]["tools"]["properties"].clone();
        let named: Vec<&String> = reasons.as_object().expect("an object").keys().collect();
        assert_eq!(named, ["expected_changes", "protected_changes"], "{line}");
        let outputs = &fields["properties"]["outcome"]["properties"]["outputs"];
        assert!(outputs.get("properties").is_none(), "{line}: {outputs}");
        let mut asking = tools.clone();
        let properties = asking["properties"].as_object_mut().expect("an object");
        properties.extend(reasons.as_object().expect("an object").clone());
        assert_eq!(asking, form["properties"]["tools"], "{line}");
        assert_eq!(blocks, form["properties"]["outcome"]["properties"]["outputs"], "{line}");
        let mut whole = fields.clone();
        whole["properties"]["tools"] = asking;
        whole["properties"]["outcome"]["properties"]["outputs"] = blocks;
        assert_eq!(whole, form, "{line}");
    }
    // A flow that names no tool has no part of tools, and no kind that asks for them.
    let parts = form::parts(&compiled(&valid()), &beside(), "review").expect("the parts are made");
    assert_eq!(parts.tools, None);
    assert!(parsed(&parts.fields)["properties"].get("tools").is_none());
}

#[test]
fn the_form_has_no_choice_at_its_top() {
    let form = parsed(&form::form(&small_with_tools("[\"query\"]"), &beside(), "engineer").expect("the form is made"));
    for word in ["oneOf", "anyOf", "allOf"] {
        assert!(form.get(word).is_none(), "{word} at the top");
    }
}

#[test]
fn a_tool_the_flow_names_that_is_not_defined_beside_the_flows_is_said() {
    let mut beside = beside();
    beside
        .tools
        .remove("run_tests")
        .expect("the files beside the flows define run_tests");
    let refused = form::form(&small_with_tools("[\"query\", \"run_tests\"]"), &beside, "engineer").unwrap_err();
    assert!(refused.contains("run_tests"), "{refused}");
    assert!(refused.contains("agents/tools/"), "{refused}");
}

#[test]
fn the_engineer_s_form_is_made_of_the_files_beside_the_repository_s_flows() {
    let beside = beside();
    let form = form::form(&engineer(), &beside, "engineer").expect("the form is made");
    let value = parsed(&form);
    assert_eq!(in_order(&form, "{", &value["properties"]), ["tools", "outcome"]);
    let tools = &value["properties"]["tools"]["properties"];
    assert_eq!(
        in_order(&form, "\"tools\": {", tools),
        [
            "fork",
            "query",
            "run_tests",
            "version",
            "conversation",
            "item_text",
            "protected_changes",
            "expected_changes"
        ]
    );
    let outcome = &value["properties"]["outcome"];
    assert_eq!(outcome["required"], json!(["dealt_with"]));
    assert_eq!(outcome["additionalProperties"], json!(false));
    assert_eq!(
        in_order(&form, "\"outcome\": {", &outcome["properties"]),
        [
            "dealt_with",
            "waits_for_questions",
            "meaning_unchanged",
            "observations",
            "protected_changes",
            "expected_changes",
            "outputs"
        ]
    );
    // Why the work changes each file the project protects, and each file of its expected values: a text under each
    // file's path.
    for field in ["protected_changes", "expected_changes"] {
        assert_eq!(
            outcome["properties"][field],
            json!({ "type": "object", "additionalProperties": { "type": "string" } }),
            "{field}"
        );
    }
}

// Only a flow that says `named_waits` has `waits_for_questions`, in its form and in the words on returning: the
// architect's, which keeps a project's items, does not.
#[test]
fn a_flow_with_no_named_waits_has_no_field_for_them() {
    let beside = beside();
    let without = form::form(&small_with_tools("[\"query\"]"), &beside, "engineer").expect("the form is made");
    assert!(!without.contains("waits_for_questions"), "{without}");
}

// Each request can name tests, checks, workflow files and jobs whose log to give as lists of strings, and give a commit
// and a boolean to update the lock files. A measurement takes a name, text inputs and numeric resolutions. The form refuses any other
// field, including the former `publish` field.
#[test]
fn a_request_to_run_tests_names_tests_checks_workflows_measurements_a_commit_and_whether_to_lock_and_nothing_else() {
    let beside = beside();
    let form = form::form(&engineer(), &beside, "engineer").expect("the form is made");
    let run_tests = &parsed(&form)["properties"]["tools"]["properties"]["run_tests"];
    assert_eq!(run_tests["type"], json!("array"), "{run_tests}");
    let request = &run_tests["items"];
    let names = json!({ "type": "array", "items": { "type": "string" } });
    let measure = json!({ "type": "array", "items": {
        "type": "object",
        "properties": {
            "name": { "type": "string" },
            "inputs": { "type": "object", "additionalProperties": { "type": "string" } },
            "resolution": { "type": "object", "additionalProperties": { "type": "number" } }
        },
        "required": ["name"],
        "additionalProperties": false
    } });
    assert_eq!(
        request["properties"],
        json!({
            "tests": names, "checks": names, "workflows": names, "log": names, "measure": measure,
            "commit": { "type": "string" }, "lock": { "type": "boolean" }
        }),
        "{request}"
    );
    assert_eq!(request["additionalProperties"], json!(false), "{request}");
}

// A request to `look` is a list of views, each an object that holds the keys of one view and no other: the list of the
// observations takes `oldest` as a boolean and `after` as a number, beside the `tag` and `to` it took, so that a request
// that asks the oldest first is not refused before the view is read. Fails where either key is missing or of another
// kind, or where the object takes a key beside its list.
#[test]
fn a_request_to_look_takes_oldest_as_a_boolean_and_after_as_a_number_beside_the_keys_of_the_views() {
    let look = raw("tools/look.toml");
    let view = &look["request"]["items"];
    assert_eq!(view["properties"]["oldest"], json!({ "type": "boolean" }), "{view}");
    assert_eq!(view["properties"]["after"], json!({ "type": "integer" }), "{view}");
    assert_eq!(view["properties"]["tag"], json!({ "type": "string" }), "{view}");
    assert_eq!(view["properties"]["to"], json!({ "type": "integer" }), "{view}");
    assert_eq!(view["additionalProperties"], json!(false), "{view}");
}
