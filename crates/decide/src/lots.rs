//! The verdicts on the lots a work was checked in: the works the engine checks and merges together, each work's commit
//! made on the one before it in the lot's order, the first on main, and the full workflows run on the last alone (crate
//! `driver`, module `lot`). A work checked alone is a lot of one.

use serde::{Deserialize, Serialize};

use crate::records::{RunId, Seq};

/// A verdict on the lot a work was checked in, as the work's round of the check took its share of it, at a place of its
/// own in the order of what happened to the work: what the page and the measurement of lots read of which works were
/// checked together, which of them failed first, and how many steps found it. The walk reads of it whether a run of
/// the check has its share of the verdict.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LotChecked {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub check: LotCheck,
}

/// What a round of the check says of the verdict on the lot its work was checked in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LotCheck {
    /// The run of the check.
    pub run: RunId,
    /// The numbers of the lot's works, in order.
    pub works: Vec<u64>,
    /// The work's own commit, whole.
    pub commit: String,
    /// The lot's last commit, the one the host judged in full, whole.
    pub judged: String,
    pub outcome: LotOutcome,
    /// How many commits before the last were judged to find the first that fails.
    pub steps: u32,
}

/// How a verdict on a lot came out for the lot as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LotOutcome {
    /// Its last commit passed.
    Passed,
    /// What failed fails on main as well: every work of it waits for main.
    Held,
    /// The commit of the work of this number is the first of the lot that fails.
    Failed { red: u64 },
}
