//! Whether a message of the work's item's conversation is read: a cell's reply to the owner's words, or a message of the
//! architect in the item's talk. It is worked out from the entries that bear on the message, each at its own place, and
//! the latest of them decides; none of them is stored as a state of the message. The entries are:
//!
//! - the follow that stands, which reads what stood at or before its baseline, at the follow's own place;
//! - each clear of everything, which reads what stood at or before the place it cleared up to, at its own place;
//! - the owner's words after the message: to the architect, for a message of the talk; to the cell, for a reply of it;
//! - each mark of the owner on the message, read or unread.
//!
//! A message none of them bears on is unread. A message of an item that is not followed is no news to the owner.

use decide::{Heard, Reach, Seq};

use crate::Work;
use crate::talk::Who;

/// The place of the message in the order of what happened to the work; none where the work has no such message.
fn place(work: &Work, of: &Heard) -> Option<Seq> {
    match of {
        Heard::Reply { at, .. } => Some(*at),
        Heard::Talk { n } => work
            .talked
            .iter()
            .find(|message| message.n == *n)
            .map(|message| message.at),
    }
}

/// Whether the owner has read the message, as the entries that bear on it say; none read where the work has no such
/// message. Whether the item is followed is not asked here ([`is_unread`]).
pub fn is_read(work: &Work, of: &Heard) -> bool {
    let Some(at) = place(work, of) else {
        return false;
    };
    let records = &work.records;
    let mut latest: Option<(Seq, bool)> = None;
    let mut says = |place: Seq, read: bool| {
        if latest.is_none_or(|(was, _)| place > was) {
            latest = Some((place, read));
        }
    };
    if let Some(follow) = records
        .follow()
        .filter(|follow| follow.baseline.is_some_and(|b| at <= b))
    {
        says(follow.at, true);
    }
    for clear in records
        .clears
        .iter()
        .filter(|c| c.reach == Reach::Everything && at <= c.upto)
    {
        says(clear.at, true);
    }
    match of {
        Heard::Talk { .. } => {
            for message in work.talked.iter().filter(|m| m.who == Who::Owner && m.at > at) {
                says(message.at, true);
            }
        }
        Heard::Reply { block, .. } => {
            for written in records
                .written
                .iter()
                .filter(|w| &w.block == block && !w.empty && w.at > at)
            {
                says(written.at, true);
            }
        }
    }
    for mark in records.read_marks.iter().filter(|mark| &mark.of == of) {
        says(mark.at, mark.read);
    }
    latest.is_some_and(|(_, read)| read)
}

/// Whether the message is unread, and so new to the owner: the item is followed and the message is not read.
pub fn is_unread(work: &Work, of: &Heard) -> bool {
    work.records.followed() && !is_read(work, of)
}
