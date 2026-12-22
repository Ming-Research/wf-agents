//! What came of each answer to a call of the tool `query`: whether it failed and which tables and columns it named.
//! The text of the answer is not kept (module [`crate::made_again`]), and these are kept of it, so that whether real
//! rounds' queries fail, and what they read, can be read from the records.

use decide::{HaltId, Seq};
use serde::{Deserialize, Serialize};

/// What an answer to a `query` call came to, as the tool says it beside the answer's text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryOutcome {
    /// Whether the answer is the tool's words of an error in place of rows.
    pub failed: bool,
    /// The tables and columns the query named, JSON `{"table": ["column", ...]}`, names of the schema alone.
    pub reads: String,
}

/// The outcome of one answer that was taken: the first answer of a call, or one of the call made again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queried {
    /// The place of the entry that took the answer: the call's `done`, or its `made_again`.
    pub at: Seq,
    pub halt: HaltId,
    pub outcome: QueryOutcome,
}
