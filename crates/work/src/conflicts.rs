//! The conflicts a work's branch met as main was taken into it (crate `carry`, module `catch_up`), kept so that the
//! engine can tell a work that main keeps sending back from one it conflicted with once.

use decide::{RunId, Seq};
use serde::{Deserialize, Serialize};

/// Main could not be merged into the work's branch before the first round of a run, at a place of its own in the order
/// of what happened to the work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MainConflict {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// Main's head that did not merge, whole.
    pub main: String,
    /// The files in conflict.
    pub files: Vec<String>,
}
