//! The retained record of an isolated design-tree fork.

use decide::{HaltId, RunId};
use serde::{Deserialize, Serialize};

/// The call, historical source and separate program starts of one trial.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub caller: u64,
    pub call: HaltId,
    pub target: u64,
    pub project: String,
    pub run: RunId,
    pub round: usize,
    pub attempt: usize,
    #[serde(default)]
    pub message: String,
    pub program: String,
    pub model: String,
    pub effort: Option<String>,
    pub commit: String,
    pub tree: String,
    pub fork: usize,
    pub into: String,
    #[serde(default)]
    pub form_digest: String,
    pub starts: Vec<Start>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub number: usize,
    /// The version the program reported in the rehearsal of this start, which the start is held to; none where the
    /// record names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub opening: String,
    pub question: String,
    pub replies: Vec<Reply>,
    pub ended: End,
    pub answer_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Stop>,
    #[serde(default)]
    pub cache: Cache,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cache {
    pub read: Option<u64>,
    pub first_context: Option<u64>,
    pub compacted: bool,
    pub held: Option<u64>,
    pub expired: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Interrupted,
    Incomplete,
    Refused,
    Indeterminate,
    Answered,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    pub parts: Vec<Part>,
    #[serde(default)]
    pub request: String,
    pub digest: String,
    pub written: bool,
    pub acknowledged: bool,
    pub model_called: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stop {
    pub stage: Stage,
    pub reason: Reason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Opening,
    Question,
    Read,
    Reply,
    Final,
    Evidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Version,
    /// The program listed a tool besides the return as it started. A stop recorded before [`Reason::ToolCalled`] was
    /// kept apart may be of either.
    Tools,
    /// The model called a tool besides the return.
    ToolCalled,
    Connectors,
    Protocol,
    Receipt,
    InvalidRequest,
    InvalidAnswer,
    Limit,
    Repeated,
    Input,
    Stopped,
    ProgramEnded,
    Evidence,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    /// Only names approved by the historical tree may be retained.
    pub path: Option<String>,
    pub from: usize,
    pub last: Option<usize>,
    pub next: Option<usize>,
    pub refusal: Option<Refusal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    Path,
    Size,
    Batch,
    Object,
    Encoding,
    Range,
}
