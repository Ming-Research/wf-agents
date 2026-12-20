//! The architect's remarks on the questions put to the owner: what the architect says of a version of a question, such
//! as which option to take and why, for the owner to read with it. An explicit reservation records who follows up and
//! leaves the question unanswered. The project's architect can look up active reservations and their reasons.
//!
//! Each remark is an entry of the work, at a place of its own in the order of what happened to it; when it was written
//! is the time of the thing that happened its place belongs to ([`Work::time_of`]). A reader can find both the
//! latest remark and the latest explicit reservation decision on a version.

use decide::Seq;
use serde::{Deserialize, Serialize};

use crate::Work;

/// An explicit decision about who should answer this version of a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reservation {
    ProjectRule,
    OwnerDecision,
    NoLongerReserved,
}

impl Reservation {
    pub fn is_active(self) -> bool {
        self != Self::NoLongerReserved
    }
}

/// A remark on a version of a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remark {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    /// The question, by its name.
    pub question: String,
    /// The version of the question it is on, by the place of the entry that wrote it.
    pub version: Seq,
    pub text: String,
    pub reservation: Option<Reservation>,
}

/// Keep the remark and index the latest explicit reservation decision on its version.
pub fn keep(work: &mut Work, remark: Remark) {
    if remark.reservation.is_some() {
        work.remark_reservations.insert(remark.version, work.remarks.len());
    }
    work.remarks.push(remark);
}

/// The active reservation on this version, whose reason may predate its latest ordinary remark.
pub fn reservation_on(work: &Work, version: Seq) -> Option<&Remark> {
    let remark = work.remarks.get(*work.remark_reservations.get(&version)?)?;
    remark.reservation.filter(|reservation| reservation.is_active())?;
    Some(remark)
}

/// The remark that stands on this version of a question, by its place: the last on it. None where it has none.
pub fn on_version(work: &Work, version: Seq) -> Option<&Remark> {
    (work.remarks.iter()).rfind(|remark| remark.version == version)
}

/// The latest remark on the question, whichever of its versions it is on. None where it has none.
pub fn latest<'a>(work: &'a Work, question: &str) -> Option<&'a Remark> {
    (work.remarks.iter()).rfind(|remark| remark.question == question)
}
