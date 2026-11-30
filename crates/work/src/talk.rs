//! The talk between the owner and the architect in the work's item (decision
//! an-items-talk-is-the-owners-and-the-architects-alone): each message said in it, at a place of its own in the order of
//! what happened to the work, so that what is new to the owner in the item and the place the owner cleared up to read a
//! message as they read every other entry. The deciding code is not given the talk, and no cell reads it.
//!
//! A message is numbered within the talk, counting from one, and says how far into the talk its speaker had read when
//! they said it (`after`): it answers the other's messages numbered `after` or lower. When it was said is the time of the
//! thing that happened its place belongs to ([`Work::time_of`]).

use decide::Seq;
use serde::{Deserialize, Serialize};

use crate::Work;

/// Who says something in a talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Who {
    Owner,
    Architect,
}

impl Who {
    /// The one the other side of the talk is.
    pub fn other(self) -> Who {
        match self {
            Who::Owner => Who::Architect,
            Who::Architect => Who::Owner,
        }
    }
}

/// A message said in the item's talk, by whom, as having read the talk up to the message numbered `after` (none, 0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talked {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    /// Its number within the talk, counting from one.
    pub n: u64,
    pub who: Who,
    pub after: u64,
    pub text: String,
}

/// The number of the latest message of the work's talk; none, 0.
pub fn latest(work: &Work) -> u64 {
    // default: a talk with no message has latest number zero, documented as none.
    work.talked.last().map_or(0, |message| message.n)
}
