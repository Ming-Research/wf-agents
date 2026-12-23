//! What the driver leaves in the store of its works' long texts, as the engine says it as it starts (decision
//! `a-long-text-is-held-only-until-it-is-saved`).

use std::fmt;

use work::{Ask, Back, Halt, Text, Work};

use crate::Driver;
use crate::works::Seen;

/// Bytes of the long texts of every work that are left in the store, and of the requests of calls, which are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextsLeft {
    pub versions: usize,
    pub results: usize,
    pub handed: usize,
    pub requests: usize,
}

impl fmt::Display for TextsLeft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Of the works' long texts, {} bytes of versions, {} of call results and {} of what rounds handed in are \
             left in the store; {} bytes of the requests of calls are held.",
            self.versions, self.results, self.handed, self.requests
        )
    }
}

impl Driver {
    /// What the works the driver holds leave in the store, and what they hold of the requests of calls. It reads no
    /// text.
    pub fn texts_left(&self) -> TextsLeft {
        let mut left = TextsLeft::default();
        for seen in self.works.every_seen() {
            match seen {
                Seen::Whole(held) => left.add(&held.work),
                Seen::Left(_, of) => left.sum(of.texts),
            }
        }
        left
    }
}

impl TextsLeft {
    /// Adds what a work whose records are let go leaves in the store: its calls' requests are held no more.
    fn sum(&mut self, other: TextsLeft) {
        self.versions += other.versions;
        self.results += other.results;
        self.handed += other.handed;
    }

    pub(crate) fn add(&mut self, work: &Work) {
        let stored = |text: &Text| if text.is_stored() { text.len() } else { 0 };
        self.versions += work.contents.values().map(stored).sum::<usize>();
        self.results += work.results.values().map(stored).sum::<usize>();
        let backs = work.back.values();
        self.handed += backs.flat_map(|back| back.texts()).map(stored).sum::<usize>();
        let asked = work.halts.values().filter_map(|halt| match halt {
            Halt::Asked(ask) => Some(ask),
            _ => None,
        });
        let returned = work.back.values().flat_map(|back| match &**back {
            Back::Asked(asks) | Back::Returned { asks, .. } => asks.as_slice(),
            _ => &[],
        });
        self.requests += asked
            .chain(returned)
            .map(|ask| match ask {
                Ask::Tool { input, .. } => input.len(),
                Ask::Person { question, .. } => question.len(),
            })
            .sum::<usize>();
    }
}
