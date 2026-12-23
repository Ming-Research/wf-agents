//! A measurement of a call of the tool `run_tests` that the owner or the overseer cancelled: what is left of it is not
//! run, and the call's other measurements go on.

use decide::{HaltId, Seq};
use serde::{Deserialize, Serialize};

use crate::Work;

/// A measurement cancelled: who and why are the row of `acted` at its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeasureCancelled {
    pub at: Seq,
    pub call: HaltId,
    /// The place of the measurement among those the request names, the first being 0.
    pub place: usize,
}

impl Work {
    /// The cancel of the measurement at this place of the call, where it was cancelled.
    pub fn measure_cancelled(&self, call: HaltId, place: usize) -> Option<&MeasureCancelled> {
        (self.measures_cancelled.after(0).iter()).find(|one| one.call == call && one.place == place)
    }
}
