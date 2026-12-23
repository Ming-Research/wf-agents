//! The rounds the owner or the overseer asked to end. An agent's round under way is stopped where one of them names
//! it, and ends as failed for that ([`decide::run::Failure::Ended`]); who asked and why are kept of the act at its
//! place.

use decide::{RunId, Seq};
use serde::{Deserialize, Serialize};

use crate::Work;

/// The round of this number of the run was asked to end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndAsked {
    /// The place of the act in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// The round's number in its run, the first being one.
    pub round: usize,
}

impl Work {
    /// The asking to end the round of this number of the run, where there is one.
    pub fn end_asked_of(&self, run: RunId, round: usize) -> Option<&EndAsked> {
        (self.end_asked.iter()).find(|asked| asked.run == run && asked.round == round)
    }
}
