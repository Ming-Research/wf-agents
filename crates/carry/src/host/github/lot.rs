//! The manifest input a project's fast and full workflows can accept when judging a lot or a prefix of it.

use std::collections::BTreeMap;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::host::{Failed, LotEntry, Manifest};

#[derive(Serialize)]
struct Body<'a> {
    version: u8,
    base: &'a str,
    works: &'a [LotEntry],
    tail: &'a str,
}

/// One encoded input, shared by all workflows dispatched for the same judgment.
#[derive(Debug)]
pub(super) struct LotInput<'a> {
    pub(super) name: &'a str,
    pub(super) sha256: String,
    /// The manifest's JSON, the text the digest is of.
    manifest: String,
    value: String,
}

impl<'a> LotInput<'a> {
    pub(super) fn new(name: &'a str, manifest: Manifest<'_>) -> Result<Self, Failed> {
        let width = manifest.base.len();
        let is_id = |id: &str| {
            id.len() == width
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        };
        if !matches!(width, 40 | 64)
            || !is_id(manifest.base)
            || manifest
                .works
                .iter()
                .any(|entry| !is_id(&entry.head) || !is_id(&entry.commit))
        {
            return Err(Failed::refused(
                "the lot manifest needs full lowercase Git object IDs of the same length",
            ));
        }
        let body = Body {
            version: 1,
            base: manifest.base,
            works: manifest.works,
            tail: manifest.tail(),
        };
        let json = serde_json::to_string(&body)
            .map_err(|why| Failed::refused(format!("the lot manifest could not be encoded: {why}")))?;
        let sha256 = format!("{:x}", Sha256::digest(json.as_bytes()));
        let value = format!(r#"{{"manifest":{json},"sha256":"{sha256}"}}"#);
        Ok(Self {
            name,
            sha256,
            manifest: json,
            value,
        })
    }

    /// The manifest as the workflows were given it: its compact JSON, the text its digest is of.
    pub(super) fn manifest(&self) -> &str {
        &self.manifest
    }

    /// Adds the manifest to the other inputs and checks the map that GitHub receives, including JSON escaping.
    pub(super) fn add(&self, workflow: &str, inputs: &mut Vec<(String, String)>) -> Result<(), Failed> {
        inputs.push((self.name.to_string(), self.value.clone()));
        dispatch_limit(workflow, inputs)
    }
}

/// GitHub's limits for inputs to a workflow_dispatch event.
fn dispatch_limit(workflow: &str, inputs: &[(String, String)]) -> Result<(), Failed> {
    const MAX_INPUTS: usize = 25;
    const MAX_PAYLOAD_CHARS: usize = 65_535;
    let refuse = |why| Failed::refused(format!("{workflow}: {why}"));
    if inputs.len() > MAX_INPUTS {
        return Err(refuse("workflow dispatch accepts at most 25 inputs"));
    }
    // GitHub Actions looks up input identifiers without regard to ASCII letter case.
    for (at, (name, _)) in inputs.iter().enumerate() {
        if let Some((other, _)) = inputs[..at].iter().find(|(other, _)| other.eq_ignore_ascii_case(name)) {
            return Err(Failed::refused(format!(
                "{workflow}: workflow dispatch input names {other:?} and {name:?} collide"
            )));
        }
    }
    let map: BTreeMap<_, _> = inputs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let json = serde_json::to_string(&map).map_err(|why| {
        Failed::refused(format!(
            "{workflow}: workflow dispatch inputs could not be encoded: {why}"
        ))
    })?;
    if json.chars().count() > MAX_PAYLOAD_CHARS {
        return Err(refuse(
            "workflow dispatch inputs exceed 65,535 characters with the lot manifest",
        ));
    }
    Ok(())
}
