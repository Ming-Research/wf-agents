//! The engine's form of return as the service takes it for `codex exec --output-schema`, and a return in that form
//! taken back to the engine's: the service takes only a strict subset of JSON schema, in which every object names all
//! its keys as required and no others, so a key the form leaves optional may be null, and a map, an object whose keys
//! are not named, is an object of one key [`ENTRIES`], a list of its keys each with its value. Five runs of the
//! engineer's form made strict were each taken and answered whole (#530, `research/codex-trials/report.md`, t2).
//!
//! A return is taken back by its own shape, which the reader of the stream reads with no form beside it: every null
//! is a key left out, and every object of the one key [`ENTRIES`] whose value lists keys each with its value is the map
//! of them. So a form that holds a null of its own, or an object of the one key [`ENTRIES`], is refused, as its return
//! could not be taken back for certain ([`to_strict`]).

use serde_json::{Map, Value, json};

/// The one key of the object a map is made of in the strict form.
pub const ENTRIES: &str = "entries";

/// The most levels of objects one in another the service takes in a strict form.
pub const DEPTH: usize = 10;

/// The form made strict; or why it cannot be, in words: it holds what a return could not be taken back from, or it
/// nests objects deeper than the service takes.
pub fn to_strict(form: &Value) -> Result<Value, String> {
    let strict = strict(form, "$")?;
    let depth = depth(&strict);
    if depth > DEPTH {
        return Err(format!(
            "the form nests {depth} objects one in another, and the service takes {DEPTH}"
        ));
    }
    Ok(strict)
}

fn strict(schema: &Value, at: &str) -> Result<Value, String> {
    if let Some(branches) = schema.get("anyOf").and_then(Value::as_array) {
        let branches: Result<Vec<Value>, String> = (branches.iter().enumerate())
            .map(|(n, branch)| strict(branch, &format!("{at}|{n}")))
            .collect();
        return Ok(json!({ "anyOf": branches? }));
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("null") => Err(format!(
            "{at} may be null, which a return made strict could not tell from a key left out"
        )),
        Some("object") => {
            let properties = schema.get("properties").and_then(Value::as_object);
            let extra = schema.get("additionalProperties").filter(|extra| extra.is_object());
            if let (None, Some(extra)) = (properties, extra) {
                let entry = json!({
                    "type": "object",
                    "properties": { "key": { "type": "string" }, "value": strict(extra, &format!("{at}.*"))? },
                    "required": ["key", "value"],
                    "additionalProperties": false,
                });
                return Ok(json!({
                    "type": "object",
                    "properties": { ENTRIES: { "type": "array", "items": entry } },
                    "required": [ENTRIES],
                    "additionalProperties": false,
                }));
            }
            // default: an object whose schema names no properties has none, as JSON Schema reads it.
            let properties = properties.cloned().unwrap_or_default();
            if properties.len() == 1 && properties.contains_key(ENTRIES) {
                return Err(format!(
                    "{at} has the one key {ENTRIES}, which a return made strict could not tell from a map"
                ));
            }
            let required: Vec<&str> = (schema.get("required").and_then(Value::as_array).into_iter().flatten())
                .filter_map(Value::as_str)
                .collect();
            let mut out = Map::new();
            for (key, sub) in &properties {
                let made = strict(sub, &format!("{at}.{key}"))?;
                let made = if required.contains(&key.as_str()) {
                    made
                } else {
                    json!({ "anyOf": [made, { "type": "null" }] })
                };
                out.insert(key.clone(), made);
            }
            let keys: Vec<&String> = out.keys().collect();
            Ok(json!({ "type": "object", "properties": out, "required": keys, "additionalProperties": false }))
        }
        Some("array") => {
            // default: an array whose schema says nothing of its items is made strict as items of no schema, which the
            // service refuses in its own words.
            let items = schema.get("items").unwrap_or(&Value::Null);
            Ok(json!({ "type": "array", "items": strict(items, &format!("{at}[]"))? }))
        }
        _ => Ok(Value::Object(
            (schema.as_object().into_iter().flatten())
                .filter(|(key, _)| matches!(key.as_str(), "type" | "enum" | "description"))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        )),
    }
}

/// How many levels of objects one in another the schema nests.
pub fn depth(schema: &Value) -> usize {
    if let Some(branches) = schema.get("anyOf").and_then(Value::as_array) {
        // default: a choice of no branches nests nothing.
        return branches.iter().map(depth).max().unwrap_or(0);
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("object") => {
            let inner = (schema
                .get("properties")
                .and_then(Value::as_object)
                .into_iter()
                .flatten())
            .map(|(_, sub)| depth(sub))
            .max()
            // default: an object of no properties nests nothing within it.
            .unwrap_or(0);
            1 + inner
        }
        // default: an array whose schema says nothing of its items nests nothing.
        Some("array") => schema.get("items").map(depth).unwrap_or(0),
        _ => 0,
    }
}

/// A return in the strict form taken back to the engine's, by its own shape: a key whose value is null is left out,
/// and an object of the one key [`ENTRIES`] that lists keys each with its value, no key twice, is the map of them.
/// What is not of that shape is left as it is, for the engine's check of the return against its form to refuse.
pub fn from_strict(value: Value) -> Value {
    match value {
        Value::Object(object) => {
            if let Some(map) = entries(&object) {
                return Value::Object(map);
            }
            Value::Object(
                (object.into_iter())
                    .filter(|(_, value)| !value.is_null())
                    .map(|(key, value)| (key, from_strict(value)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(from_strict).collect()),
        other => other,
    }
}

/// The map an object of the one key [`ENTRIES`] lists; none where it is not of that shape.
fn entries(object: &Map<String, Value>) -> Option<Map<String, Value>> {
    if object.len() != 1 {
        return None;
    }
    let listed = object.get(ENTRIES)?.as_array()?;
    let mut map = Map::new();
    for entry in listed {
        let entry = entry.as_object().filter(|entry| entry.len() == 2)?;
        let key = entry.get("key")?.as_str()?;
        let value = entry.get("value")?;
        if map.insert(key.to_string(), from_strict(value.clone())).is_some() {
            return None;
        }
    }
    Some(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engineer's form of return as the engine gave it in #530's trials (`wf-agents flow situations`).
    fn form() -> Value {
        let situation = include_str!("../../../research/codex-trials/results/inputs/i1-situation.md");
        let (_, form) = situation
            .split_once("===== return form =====")
            .expect("the form is there");
        serde_json::from_str(form).expect("the form is JSON")
    }

    /// Every object of the schema, each as the strict form must have it.
    fn objects(schema: &Value, found: &mut Vec<Value>) {
        match schema {
            Value::Object(object) => {
                if object.get("type").and_then(Value::as_str) == Some("object") {
                    found.push(schema.clone());
                }
                object.values().for_each(|inner| objects(inner, found));
            }
            Value::Array(items) => items.iter().for_each(|inner| objects(inner, found)),
            _ => {}
        }
    }

    // The engineer's form made strict has every object closed, every key it names required, no bound on how many
    // keys an object holds, and nesting within what the service takes. Fails where an object is left open or a key
    // optional, which the service refuses (#530, t6 `schema_not_strict`).
    #[test]
    fn the_engineers_form_made_strict_closes_every_object_and_requires_every_key() {
        let strict = to_strict(&form()).expect("the form is made strict");
        let mut found = Vec::new();
        objects(&strict, &mut found);
        assert!(found.len() > 10, "{}", found.len());
        for object in found {
            assert_eq!(object["additionalProperties"], json!(false), "{object}");
            let mut named: Vec<&String> = object["properties"].as_object().expect("properties").keys().collect();
            let mut required: Vec<&str> = (object["required"].as_array().expect("required").iter())
                .filter_map(Value::as_str)
                .collect();
            named.sort();
            required.sort();
            assert_eq!(named, required, "{object}");
        }
        let text = strict.to_string();
        assert!(
            !text.contains("minProperties") && !text.contains("maxProperties"),
            "{text}"
        );
        assert!(depth(&strict) <= DEPTH, "{}", depth(&strict));
    }

    // A key the form leaves optional may be null and is left out once taken back; a map is listed as its entries and
    // taken back as the map, an empty one too; and a form whose return could not be taken back for certain is refused.
    #[test]
    fn a_return_made_strict_is_taken_back_by_its_shape() {
        let form = json!({ "type": "object", "properties": {
            "said": { "type": "string" },
            "why": { "type": "string" },
            "reasons": { "type": "object", "additionalProperties": { "type": "string" } },
            "each": { "type": "array", "items": { "type": "object", "properties": {
                "name": { "type": "string" } }, "required": ["name"], "additionalProperties": false } },
        }, "required": ["said"], "additionalProperties": false });
        let strict = to_strict(&form).expect("made strict");
        assert_eq!(strict["properties"]["said"], json!({ "type": "string" }));
        assert_eq!(strict["properties"]["why"]["anyOf"][1], json!({ "type": "null" }));
        let given = json!({ "said": "yes", "why": null,
            "reasons": { "entries": [{ "key": "a.md", "value": "one" }, { "key": "b.md", "value": "two" }] },
            "each": [{ "name": "x" }] });
        assert_eq!(
            from_strict(given),
            json!({ "said": "yes", "reasons": { "a.md": "one", "b.md": "two" }, "each": [{ "name": "x" }] })
        );
        assert_eq!(
            from_strict(json!({ "reasons": { "entries": [] } })),
            json!({ "reasons": {} })
        );
        // A key listed twice is no map: it is left for the engine's check to refuse.
        let twice = json!({ "entries": [{ "key": "a", "value": "1" }, { "key": "a", "value": "2" }] });
        assert_eq!(from_strict(twice.clone()), twice);
        let null = json!({ "type": "object", "properties": { "x": { "type": "null" } } });
        assert!(to_strict(&null).expect_err("refused").contains("$.x may be null"));
        let entries = json!({ "type": "object", "properties": { "entries": { "type": "array",
            "items": { "type": "string" } } } });
        assert!(
            to_strict(&entries)
                .expect_err("refused")
                .contains("the one key entries")
        );
    }
}
