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

use std::cell::OnceCell;

use decide::{Heard, Seq};

use crate::Work;
use crate::talk::Who;

/// The place of the message in the order of what happened to the work; none where the work has no such message. The
/// talk's messages are numbered from one with no gap, so a message of the talk is found by its number; a talk that does
/// not hold them so is looked through.
fn place(work: &Work, of: &Heard) -> Option<Seq> {
    match of {
        Heard::Reply { at, .. } => Some(*at),
        Heard::Talk { n } => {
            let numbered = (n.checked_sub(1))
                // default: a number past what this machine counts is at no position, and the talk is looked through.
                .and_then(|k| usize::try_from(k).ok())
                .and_then(|k| work.talked.get(k))
                .filter(|message| message.n == *n);
            let found = numbered.or_else(|| work.talked.iter().find(|message| message.n == *n));
            found.map(|message| message.at)
        }
    }
}

/// What a reading of messages of the conversation reads once for them all: the follow that stands, and, where a message
/// of the talk is asked of, the owner's latest message in the talk. The rest of what bears on a message the records'
/// index gives for the message alone ([`decide::Records::bearing_on`]).
pub struct Reading<'w> {
    work: &'w Work,
    /// The follow that stands, where it has a baseline: its place, and its baseline.
    follow: Option<(Seq, Seq)>,
    /// The place of the owner's latest message in the talk, none where the owner has said nothing there: the talk is
    /// kept in the order its messages were said, so it is read back from its last message to the owner's.
    owner_said: OnceCell<Option<Seq>>,
}

impl<'w> Reading<'w> {
    pub fn of(work: &'w Work) -> Reading<'w> {
        Reading {
            work,
            follow: (work.records.follow()).and_then(|follow| follow.baseline.map(|baseline| (follow.at, baseline))),
            owner_said: OnceCell::new(),
        }
    }

    /// Whether the owner has read the message, as the entries that bear on it say; none read where the work has no such
    /// message. Whether the item is followed is not asked here ([`is_unread`]).
    pub fn is_read(&self, of: &Heard) -> bool {
        let Some(at) = place(self.work, of) else {
            return false;
        };
        let bearing = self.work.records.bearing_on(of, at);
        let mut latest: Option<(Seq, bool)> = None;
        let mut says = |place: Seq, read: bool| {
            if latest.is_none_or(|(was, _)| place > was) {
                latest = Some((place, read));
            }
        };
        if let Some((follow, baseline)) = self.follow
            && at <= baseline
        {
            says(follow, true);
        }
        if let Some(cleared) = bearing.cleared {
            says(cleared, true);
        }
        // The owner's latest words after the message: to the architect, for a message of the talk; to the cell, for a
        // reply of it. Earlier words after it are no later than these.
        let words = match of {
            Heard::Talk { .. } => self.owner_said(),
            Heard::Reply { .. } => bearing.spoken,
        };
        if let Some(words) = words
            && words > at
        {
            says(words, true);
        }
        if let Some((mark, read)) = bearing.mark {
            says(mark, read);
        }
        latest.is_some_and(|(_, read)| read)
    }

    /// The place of the owner's latest message in the talk.
    fn owner_said(&self) -> Option<Seq> {
        *(self.owner_said).get_or_init(|| {
            let (said, _) = self.work.talked.back_to(|message| message.who == Who::Owner);
            said.map(|message| message.at)
        })
    }
}

/// Whether the owner has read the message, as the entries that bear on it say; none read where the work has no such
/// message. Whether the item is followed is not asked here ([`is_unread`]).
pub fn is_read(work: &Work, of: &Heard) -> bool {
    Reading::of(work).is_read(of)
}

/// Whether the message is unread, and so new to the owner: the item is followed and the message is not read.
pub fn is_unread(work: &Work, of: &Heard) -> bool {
    work.records.followed() && !is_read(work, of)
}
