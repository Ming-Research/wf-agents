//! The models `claude` runs, as the program says them itself: its print mode, given the request `initialize` as a line of
//! JSON on its standard input, answers with a list of them before any message, with no request to a model and no
//! sign-in (measured with version 2.1.355). Each entry holds the name `--model` takes (`value`, an alias for a family's
//! latest), the model it stands for (`resolvedModel`) and the efforts it runs at (`supportedEffortLevels`). The model
//! is named by what the alias stands for, so that a level goes on with the model chosen as the alias moves on.

use program::{Model, Start};
use serde_json::{Value, json};

/// The id of the request, which its answer holds.
const ASKED: &str = "models";

/// The start that asks for the models.
pub fn start() -> Start {
    let asked = json!({
        "type": "control_request",
        "request_id": ASKED,
        "request": { "subtype": "initialize" },
    });
    Start {
        args: [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--no-session-persistence",
        ]
        .map(String::from)
        .to_vec(),
        stdin: format!("{asked}\n").into_bytes(),
        files: Vec::new(),
        messages: 0,
    }
}

/// Whether this message is the answer to the request.
fn is_answer(value: &Value) -> bool {
    value["type"] == "control_response" && value["response"]["request_id"] == ASKED
}

/// Whether this line is the answer to the request.
pub fn answered(line: &[u8]) -> bool {
    // default: a line that is no JSON is not the answer, and what is read of the output says so where none came.
    serde_json::from_slice::<Value>(line).is_ok_and(|value| is_answer(&value))
}

/// The models the answer names, each once, or why it names none.
pub fn read(output: &[u8]) -> Result<Vec<Model>, String> {
    let text = String::from_utf8_lossy(output);
    let answer = (text.lines())
        // default: a line that is no JSON is not the answer, which is looked for among the lines that are.
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(is_answer)
        .ok_or_else(|| "claude gave no answer to the request for its models".to_string())?;
    let listed = answer["response"]["response"]["models"]
        .as_array()
        .ok_or_else(|| "claude's answer holds no list of models".to_string())?;
    let mut models: Vec<Model> = Vec::new();
    for entry in listed {
        let name = entry["resolvedModel"]
            .as_str()
            .ok_or_else(|| "claude's answer lists a model with no resolvedModel".to_string())?;
        if models.iter().any(|model| model.name == name) {
            continue;
        }
        let efforts = entry["supportedEffortLevels"].as_array().into_iter().flatten();
        models.push(Model::at(name, efforts.filter_map(Value::as_str)));
    }
    if models.is_empty() {
        return Err("claude's answer lists no model".to_string());
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use program::Effort;

    use super::*;

    // The answer as version 2.1.355 gives it, cut to what is read of it: an alias is named by the model it stands for,
    // a model listed under two aliases is given once, and an effort a level cannot be set to is left out. Fails where
    // the alias is given, which would move a level to another model by itself, or a model is given twice.
    #[test]
    fn the_models_are_those_the_answer_lists_each_once_by_its_full_name() {
        let answer = json!({ "type": "control_response", "response": {
            "subtype": "success", "request_id": "models", "response": { "models": [
                { "value": "default", "resolvedModel": "claude-opus-5-6", "supportedEffortLevels": ["low", "max"] },
                { "value": "opus", "resolvedModel": "claude-opus-5-6", "supportedEffortLevels": ["low", "max"] },
                { "value": "haiku", "resolvedModel": "claude-haiku-5-5", "supportedEffortLevels": ["medium", "ultra"] },
            ] },
        } })
        .to_string();
        let output = format!("{{\"type\":\"system\"}}\nnot JSON\n{answer}\n");
        assert!(answered(answer.as_bytes()));
        assert!(!answered(b"{\"type\":\"system\"}"));
        assert_eq!(
            read(output.as_bytes()),
            Ok(vec![
                Model {
                    name: "claude-opus-5-6".to_string(),
                    efforts: vec![Effort::Low, Effort::Max]
                },
                Model {
                    name: "claude-haiku-5-5".to_string(),
                    efforts: vec![Effort::Medium]
                },
            ])
        );
    }

    // Fails where an output with no answer, or an answer of another shape, is read as a program that runs no model.
    #[test]
    fn an_output_that_names_no_model_is_refused_with_why() {
        let of = |inner: Value| {
            json!({ "type": "control_response", "response": { "request_id": "models", "response": inner } }).to_string()
        };
        for (output, why) in [
            (String::new(), "claude gave no answer to the request for its models"),
            (of(json!({})), "claude's answer holds no list of models"),
            (of(json!({ "models": [] })), "claude's answer lists no model"),
            (
                of(json!({ "models": [{ "value": "opus" }] })),
                "claude's answer lists a model with no resolvedModel",
            ),
        ] {
            assert_eq!(read(output.as_bytes()), Err(why.to_string()));
        }
    }
}
