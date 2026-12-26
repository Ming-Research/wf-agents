//! The commit a round of a line that changes only the project's tests was handed, which what the round changed is
//! counted from: the commit the work's branch was at as it began, merges of main on top included. The records' own
//! latest head of the work is not it: it leaves those merges out, and while a cell that may change the work waits for
//! the results of calls, what another cell commits is written as no version of the head, so that everything committed
//! since would be counted as the round's. The carrier reads the branch from git as the round begins, and says it before
//! the round's program is started, which is kept as a [`BeganOn`]. Every round reads it anew: the engine takes back
//! what a round changed outside the tests as it ends, so nothing of an earlier round is left to hold a later one to.

use decide::{RunId, Seq};
use serde::{Deserialize, Serialize};

use crate::Work;

/// A round of a line that changes only the project's tests began on this commit of the work's branch, at a place of its
/// own in the order of what happened to the work, before its program was started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeganOn {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// Which round of the run, the first being one.
    pub round: usize,
    /// The commit the work's branch was at as the round began. An entry kept before the engine kept that commit holds
    /// the branch's head without the merges of main on top of it, or none where the branch held no change of its own.
    pub head: Option<String>,
}

/// What the carrier does for a round of a line that changes only the project's tests, as it begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// The round has its entry already, as a round given again after the engine ended has: it begins on this.
    Kept(Option<String>),
    /// The branch is read and its commit kept.
    Read,
}

/// How the round of this number of the run begins, as the records stand with that round begun.
pub fn start(work: &Work, run: RunId, round: usize) -> Start {
    match work.began_on.iter().find(|b| b.run == run && b.round == round) {
        Some(own) => Start::Kept(own.head.clone()),
        None => Start::Read,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A round with no entry of its own reads the branch, whatever the round before it began on; a round that has its
    // entry is given it again, one that says no head included.
    #[test]
    fn a_round_reads_the_branch_unless_it_has_its_own_entry() {
        let began = |round, head: Option<&str>| BeganOn {
            at: Seq(3),
            run: RunId(7),
            round,
            head: head.map(str::to_string),
        };
        let work = Work {
            began_on: vec![began(1, Some("aaa")), began(2, None)].into(),
            ..Work::default()
        };
        assert_eq!(start(&work, RunId(7), 1), Start::Kept(Some("aaa".to_string())));
        assert_eq!(start(&work, RunId(7), 2), Start::Kept(None));
        assert_eq!(start(&work, RunId(7), 3), Start::Read);
    }
}
