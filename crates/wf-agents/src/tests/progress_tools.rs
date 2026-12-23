//! The repository's flows carry the request forms the agents use and the tools whose new requests count as progress
//! toward the limit of calls (decision the-limit-of-calls-is-the-line-of-the-cells-history).

use std::path::Path;

use super::has;

#[test]
fn the_flows_of_the_repository_carry_the_tools_whose_files_say_a_new_request_is_progress() {
    let beside = repo_flows::beside();
    let has = has(Some(&beside));
    for name in ["architect", "engineer", "study"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(name);
        let source = flow::read(&dir).expect("the flow is read");
        let compiled = flow::compile(&source, &has).expect("the flow compiles");
        let progress: Vec<&str> = compiled.progress_tools.iter().map(String::as_str).collect();
        assert_eq!(
            progress,
            ["act", "item_text", "look", "query", "run_tests", "version"],
            "{name}"
        );
    }
}

#[test]
fn a_plan_reviewer_can_request_another_items_version_and_its_next_part() {
    let beside = repo_flows::beside();
    let has = has(Some(&beside));
    for (name, line) in [("engineer", "plan_reviewer"), ("architect", "project_architect")] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(name);
        let source = flow::read(&dir).expect("the flow is read");
        let compiled = flow::compile(&source, &has).expect("the flow compiles");
        let parts = flow::form::parts(&compiled, &beside, line).expect("the line's return form is made");
        let tools: serde_json::Value =
            serde_json::from_str(&parts.tools.expect("the line is given tools")).expect("the tool form is JSON");
        let text = &tools["properties"]["item_text"];
        assert_eq!(text["type"], "array", "{line} is given the item text tool");
        let fields = &text["items"]["properties"];
        for (field, kind) in [
            ("item", "integer"),
            ("block", "string"),
            ("version", "integer"),
            ("from", "integer"),
        ] {
            assert_eq!(fields[field]["type"], kind, "{line}'s item text field {field}");
        }
    }
}

#[test]
fn the_item_text_form_holds_every_request_field_and_at_most_two_requests() {
    let beside = repo_flows::beside();
    let has = has(Some(&beside));
    for (name, line) in [("engineer", "plan_reviewer"), ("architect", "project_architect")] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(name);
        let source = flow::read(&dir).expect("the flow is read");
        let compiled = flow::compile(&source, &has).expect("the flow compiles");
        let parts = flow::form::parts(&compiled, &beside, line).expect("the line's return form is made");
        let tools: serde_json::Value =
            serde_json::from_str(&parts.tools.expect("the line is given tools")).expect("the tool form is JSON");
        let text = &tools["properties"]["item_text"];
        assert_eq!(text["maxItems"], 2, "{name}");
        let request = &text["items"];
        assert_eq!(request["required"], serde_json::json!(["item"]), "{name}");
        assert_eq!(request["additionalProperties"], false, "{name}");
        let fields: Vec<&str> = request["properties"]
            .as_object()
            .expect("the request's fields")
            .keys()
            .map(String::as_str)
            .collect();
        let mut fields = fields;
        fields.sort_unstable();
        assert_eq!(
            fields,
            ["after", "before", "block", "from", "item", "version", "versions"],
            "{name}"
        );
    }
}
