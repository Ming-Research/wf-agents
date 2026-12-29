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

/// What the architect says a version of a question awaits before it can answer: the overseer, the architect of
/// another project, or an item of a project, to end or to write to it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Awaits {
    Overseer,
    Project(String),
    Item(u64),
}

impl Awaits {
    /// What the words say: `overseer`, `#n` for an item, or else a project's name; none for an item number that is
    /// none.
    pub fn read(words: &str) -> Option<Awaits> {
        if words == "overseer" {
            return Some(Awaits::Overseer);
        }
        match words.strip_prefix('#') {
            // default: none for text that is no item's number, which its callers refuse.
            Some(number) => number.parse().ok().filter(|number| *number > 0).map(Awaits::Item),
            None => Some(Awaits::Project(words.to_string())),
        }
    }
}

/// The exact mark on an unanswered question in a project's work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WaitMark {
    pub item: u64,
    pub version: Seq,
    pub remark: Seq,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WakeCause {
    Message(Awaits),
    ItemEnded(u64, Seq),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WakeChange {
    Arrived(WakeCause),
    Queued,
}

/// A trigger for a marked wait or the queueing of the notice it caused, recorded by the receiving work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wake {
    pub at: Seq,
    pub mark: WaitMark,
    pub change: WakeChange,
}

pub fn keep_wake(work: &mut Work, wake: Wake) {
    match &wake.change {
        WakeChange::Arrived(cause) => work.pending_wakes.insert(wake.mark, cause.clone()),
        WakeChange::Queued => work.pending_wakes.remove(&wake.mark),
    };
    work.wait_wakes.push(wake);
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
    pub awaits: Option<Awaits>,
}

/// Keep the remark and update the reservation and waiting mark indexes for its version.
pub fn keep(work: &mut Work, remark: Remark) {
    if remark.reservation.is_some() {
        work.remark_reservations.insert(remark.version, work.remarks.len());
    }
    if remark.reservation.is_some_and(Reservation::is_active) {
        work.remark_marks.remove(&remark.version);
    } else if remark.awaits.is_some() {
        work.remark_marks.insert(remark.version, work.remarks.len());
    }
    work.remarks.push(remark);
}

/// The active reservation on this version, whose reason may predate its latest ordinary remark.
pub fn reservation_on(work: &Work, version: Seq) -> Option<&Remark> {
    let remark = work.remarks.get(*work.remark_reservations.get(&version)?)?;
    remark.reservation.filter(|reservation| reservation.is_active())?;
    Some(remark)
}

/// What this version of a question awaits: what the latest remark that says so names, none where a reservation that
/// hands the question to the owner came after it. A later remark that says nothing of it leaves it standing.
pub fn awaits_on(work: &Work, version: Seq) -> Option<&Awaits> {
    marked(work, version).map(|(_, awaits)| awaits)
}

/// What this version of a question awaits ([`awaits_on`]), with the place of the remark that says so, which tells one
/// saying of it from the next.
pub fn marked(work: &Work, version: Seq) -> Option<(Seq, &Awaits)> {
    let remark = work.remarks.get(*work.remark_marks.get(&version)?)?;
    Some((remark.at, remark.awaits.as_ref()?))
}

/// The remark that stands on this version of a question, by its place: the last on it. None where it has none.
pub fn on_version(work: &Work, version: Seq) -> Option<&Remark> {
    (work.remarks.iter()).rfind(|remark| remark.version == version)
}

/// The latest remark on the question, whichever of its versions it is on. None where it has none.
pub fn latest<'a>(work: &'a Work, question: &str) -> Option<&'a Remark> {
    (work.remarks.iter()).rfind(|remark| remark.question == question)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A later remark that says nothing of what is awaited, and one that ends a reservation, leave it standing; one that
    // hands the question to the owner ends it. Fails where what is awaited is dropped by either of the first two, or
    // outlasts the last.
    #[test]
    fn what_is_awaited_stands_until_the_question_is_handed_to_the_owner() {
        let mut work = Work::default();
        let mut remarked = |at, reservation, awaits| {
            let remark = Remark {
                at: Seq(at),
                question: "scope".to_string(),
                version: Seq(1),
                text: "Why.".to_string(),
                reservation,
                awaits,
            };
            keep(&mut work, remark);
            awaits_on(&work, Seq(1)).cloned()
        };
        let overseer = Some(Awaits::Overseer);
        assert_eq!(remarked(2, None, overseer.clone()), overseer);
        assert_eq!(remarked(3, None, None), overseer);
        assert_eq!(remarked(4, Some(Reservation::NoLongerReserved), None), overseer);
        assert_eq!(remarked(5, Some(Reservation::OwnerDecision), None), None);
        assert_eq!(remarked(6, Some(Reservation::NoLongerReserved), None), None);
    }
}
