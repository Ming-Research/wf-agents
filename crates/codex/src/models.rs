//! The models `codex` runs, as its app-server says them: the request `model/list`, made as the read of an account's usage
//! is ([`crate::usage`]), answered with `data`, whose entries each hold the name `-m` takes (`model`) and the efforts it
//! runs at (`supportedReasoningEfforts`). The app-server answers it with no sign-in and asks no model anything
//! (measured with version 0.177.3). It leaves out the models it hides from its own pick.

use program::{Model, Start};
use serde_json::{Value, json};

/// The method of the request for the models.
const LIST: &str = "model/list";

/// The start that asks the app-server for the models.
pub fn start() -> Start {
    crate::usage::asking(LIST, json!({}))
}

/// The models the answer names, each once, or why it names none.
pub fn read(output: &[u8]) -> Result<Vec<Model>, String> {
    let result = crate::usage::result(output, "its models")?;
    let listed = result["data"]
        .as_array()
        .ok_or_else(|| "the app-server's answer holds no list of models".to_string())?;
    let mut models: Vec<Model> = Vec::new();
    for entry in listed {
        let name = entry["model"]
            .as_str()
            .ok_or_else(|| "the app-server's answer lists a model with no name".to_string())?;
        if models.iter().any(|model| model.name == name) {
            continue;
        }
        let efforts = entry["supportedReasoningEfforts"].as_array().into_iter().flatten();
        models.push(Model::at(
            name,
            efforts.filter_map(|effort| effort["reasoningEffort"].as_str()),
        ));
    }
    if models.is_empty() {
        return Err("the app-server's answer lists no model".to_string());
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use program::Effort;

    use super::*;

    // The answer as version 0.177.3 gives it, cut to what is read of it: `ultra`, which hands the work out to agents of
    // the program's own, is not among a model's efforts. Fails where it is, or where a model is left out.
    #[test]
    fn the_models_are_those_the_app_server_lists_at_the_efforts_a_level_may_have() {
        let effort = |name: &str| json!({ "reasoningEffort": name, "description": "" });
        let answer = json!({ "id": 1, "result": { "nextCursor": null, "data": [
            { "model": "gpt-6.3-astra", "supportedReasoningEfforts": [effort("medium"), effort("xhigh"), effort("ultra")] },
            { "model": "gpt-6-luna", "supportedReasoningEfforts": [effort("low")] },
        ] } })
        .to_string();
        assert!(crate::usage::answered(answer.as_bytes()));
        let output = format!("{{\"id\":0,\"result\":{{}}}}\n{answer}\n");
        assert_eq!(
            read(output.as_bytes()),
            Ok(vec![
                Model {
                    name: "gpt-6.3-astra".to_string(),
                    efforts: vec![Effort::Medium, Effort::Xhigh]
                },
                Model {
                    name: "gpt-6-luna".to_string(),
                    efforts: vec![Effort::Low]
                },
            ])
        );
    }

    // Fails where an app-server that answers with an error, or with no model, is read as one that runs none.
    #[test]
    fn an_answer_that_names_no_model_is_refused_with_why() {
        for (answer, why) in [
            (
                json!({ "id": 1, "result": {} }),
                "the app-server's answer holds no list of models",
            ),
            (
                json!({ "id": 1, "result": { "data": [] } }),
                "the app-server's answer lists no model",
            ),
            (
                json!({ "id": 1, "error": { "message": "no such method" } }),
                "the app-server refused the request for its models: no such method",
            ),
            (
                json!({ "id": 0, "result": {} }),
                "the app-server gave no answer to the request for its models",
            ),
        ] {
            assert_eq!(read(answer.to_string().as_bytes()), Err(why.to_string()));
        }
    }
}
