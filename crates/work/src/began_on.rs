//! The head of the work a round of a line that changes only the project's tests began on, which what the round changed
//! is counted from. The records' own latest head is not it: while a cell that may change the work waits for the results
//! of calls, what another cell commits is written as no version of the head, so that head stays where it was and
//! everything committed since would be counted as the round's. The carrier reads the work's head from git as the round
//! begins, and says it before the round's program is started, which is kept as a [`BeganOn`].
//!
//! A round of a run whose rounds come one after another needs no new reading: it begins on what the round before it
//! began on, since nothing but that run's own rounds changed the branch since. Where a round of another run came between
//! them, the branch is read again, and what the earlier rounds of the run were sent back for is held to the head the
//! run's first round with an entry began on. That is its first round, except for a run that began before entries were
//! kept: its first round with an entry is the first that began after they were, and the rounds before it, whose counts
//! took another cell's commits as the run's, are none of what it is held to.

use decide::run::Unmet;
use decide::{RunId, Seq};
use serde::{Deserialize, Serialize};

use crate::{Back, Work, sessions};

/// A round of a line that changes only the project's tests began on this head of the work, at a place of its own in the
/// order of what happened to the work, before its program was started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeganOn {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// Which round of the run, the first being one.
    pub round: usize,
    /// The work's head as the round began: the branch's head without the merges on top of it that bring only main's
    /// code; none where the branch held no change of its own.
    pub head: Option<String>,
}

/// What the carrier does for a round of a line that changes only the project's tests, as it begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// The round has its entry already, as a round given again after the engine ended has: it begins on this.
    Kept(Option<String>),
    /// The round before it, of the same run, is the latest round of the work: it begins on what that round began on,
    /// which is kept as its own entry.
    Carry(Option<String>),
    /// The head is read from the branch and kept: the run's first round, a round after a round of another run, or a
    /// round of a run that began before entries of this kind were kept, whose round before has none.
    Read,
}

/// How the round of this number of the run begins, as the records stand with that round begun.
pub fn start(work: &Work, run: RunId, round: usize) -> Start {
    let entry = |number: usize| work.began_on.iter().find(|b| b.run == run && b.round == number);
    if let Some(own) = entry(round) {
        return Start::Kept(own.head.clone());
    }
    let Some(before) = round.checked_sub(1).filter(|before| *before > 0) else {
        return Start::Read;
    };
    let Some(previous) = entry(before) else {
        return Start::Read;
    };
    // The latest round of the work that began before this one: the previous round of the run where no other run's
    // round began since. A round not recorded yet is the latest of all.
    let at = sessions::began_at(work, run, round);
    let latest = (work.records.rounds.iter())
        .filter(|r| at.is_none_or(|at| r.at < at))
        .max_by_key(|r| r.at);
    match latest {
        Some(latest) if latest.run == run => Start::Carry(previous.head.clone()),
        _ => Start::Read,
    }
}

/// The entry of the run's first round that has one: its first round, but for a run that began before entries were kept.
fn first_entry(work: &Work, run: RunId) -> Option<&BeganOn> {
    work.began_on.iter().filter(|b| b.run == run).min_by_key(|b| b.round)
}

/// The head the run's first round with an entry began on: the work's head as the run began, but for a run that began
/// before entries were kept. None where the run has no entry; where it has one, that is none for a run that began with
/// the branch holding no change of its own.
pub fn run_began_on(work: &Work, run: RunId) -> Option<Option<String>> {
    first_entry(work, run).map(|b| b.head.clone())
}

/// The path of each file the run's rounds before this number, from its first round with an entry, found changed
/// outside the project's tests, as a return was sent back for or a failure kept, in the order they were found, each
/// once. A run with no entry names none.
pub fn sent_back_for(work: &Work, run: RunId, round: usize) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    let Some(first) = first_entry(work, run) else {
        return paths;
    };
    for number in first.round..round {
        let found: Vec<&String> = match work.back.get(&(run, number)).map(|back| &**back) {
            Some(Back::Returned { found, .. }) => (found.iter())
                .filter_map(|unmet| match unmet {
                    Unmet::NotATest { path, .. } => Some(path),
                    _ => None,
                })
                .collect(),
            Some(Back::Failed { outside, .. }) => outside.iter().collect(),
            _ => continue,
        };
        for path in found {
            if !paths.contains(path) {
                paths.push(path.clone());
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use decide::records::Round;

    use super::*;

    fn began(at: u64, run: u64, round: usize, head: Option<&str>) -> BeganOn {
        BeganOn {
            at: Seq(at),
            run: RunId(run),
            round,
            head: head.map(str::to_string),
        }
    }

    fn work_of(rounds: &[(u64, u64)], began_on: Vec<BeganOn>) -> Work {
        let mut work = Work::default();
        work.records.extend_rounds(rounds.iter().map(|(at, run)| Round {
            run: RunId(*run),
            at: Seq(*at),
        }));
        work.began_on = began_on.into();
        work
    }

    /// A return that sent the run back for each of these files, as outside the project's tests.
    fn returned(paths: &[&str]) -> Back {
        Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: paths
                .iter()
                .map(|path| Unmet::NotATest {
                    path: path.to_string(),
                    from: None,
                })
                .collect(),
            said: Box::default(),
            engine: Vec::new(),
            waits_for: None,
            read: Vec::new(),
            seen: Vec::new(),
            expected: std::collections::BTreeMap::new(),
            protected_reasons: Default::default(),
        }
    }

    // A run's first round reads the branch; a round that has its entry is given it again; a round whose run has no
    // entry for the round before it is of a run that began before entries were kept, and reads the branch as well.
    #[test]
    fn a_first_round_reads_the_branch_and_a_kept_round_is_not_read_again() {
        let work = work_of(&[(2, 7)], vec![]);
        assert_eq!(start(&work, RunId(7), 1), Start::Read);
        let work = work_of(&[(2, 7)], vec![began(3, 7, 1, Some("aaa"))]);
        assert_eq!(start(&work, RunId(7), 1), Start::Kept(Some("aaa".to_string())));
        let work = work_of(&[(2, 7), (6, 7)], vec![]);
        assert_eq!(start(&work, RunId(7), 2), Start::Read);
    }

    // A round after a round of the same run, with no round of another run between them, goes on from what the round
    // before began on; with a round of another run between them it reads the branch.
    #[test]
    fn a_round_goes_on_from_the_round_before_it_unless_another_run_came_between() {
        let on = vec![began(3, 7, 1, Some("aaa"))];
        let work = work_of(&[(2, 7), (6, 7)], on.clone());
        assert_eq!(start(&work, RunId(7), 2), Start::Carry(Some("aaa".to_string())));
        let work = work_of(&[(2, 7), (4, 9), (6, 7)], on.clone());
        assert_eq!(start(&work, RunId(7), 2), Start::Read);
        // A round of another run before the run's first round is no round between its own.
        let work = work_of(&[(1, 9), (2, 7), (6, 7)], on.clone());
        assert_eq!(start(&work, RunId(7), 2), Start::Carry(Some("aaa".to_string())));
        // The round is not recorded yet: it is the latest of all.
        let work = work_of(&[(2, 7)], on);
        assert_eq!(start(&work, RunId(7), 2), Start::Carry(Some("aaa".to_string())));
    }

    // A run that began where the branch held no change of its own has an entry that says none, which is not no entry.
    #[test]
    fn an_entry_that_says_no_head_is_not_a_missing_entry() {
        let work = work_of(&[(2, 7), (6, 7)], vec![began(3, 7, 1, None)]);
        assert_eq!(start(&work, RunId(7), 2), Start::Carry(None));
        assert_eq!(run_began_on(&work, RunId(7)), Some(None));
        assert_eq!(run_began_on(&work, RunId(8)), None);
    }

    // The files the rounds before were sent back for are those of their returns' `NotATest`, once each, of this run.
    #[test]
    fn the_files_the_earlier_rounds_were_sent_back_for_are_named_once() {
        let mut work = Work {
            began_on: vec![began(3, 7, 1, Some("aaa")), began(4, 8, 1, None)].into(),
            ..Work::default()
        };
        work.back.insert((RunId(7), 1), returned(&["a.rs", "b.rs"]).into());
        work.back.insert((RunId(7), 2), returned(&["b.rs", "c.rs"]).into());
        work.back.insert((RunId(8), 1), returned(&["other.rs"]).into());
        assert_eq!(sent_back_for(&work, RunId(7), 3), ["a.rs", "b.rs", "c.rs"]);
        assert_eq!(sent_back_for(&work, RunId(7), 2), ["a.rs", "b.rs"]);
        assert!(sent_back_for(&work, RunId(7), 1).is_empty());
    }

    // A run that began before entries were kept has the first round that began after they were for its start: the
    // rounds before it, whose counts took other cells' commits as the run's, are neither its start nor held against
    // it; a run with no entry is held to no send-back. Fails where the run's start is taken to be its first round, or
    // none, or where the earlier send-backs are named.
    #[test]
    fn a_run_that_began_before_entries_were_kept_is_held_only_to_the_rounds_with_one() {
        // Rounds 1 and 2 were counted from the records' latest head; the run has an entry from round 3 on.
        let mut work = work_of(
            &[(1, 7), (2, 7), (3, 7), (4, 7)],
            vec![began(7, 7, 3, Some("ccc")), began(8, 7, 4, Some("ccc"))],
        );
        work.back.insert((RunId(7), 1), returned(&["old.rs"]).into());
        work.back.insert((RunId(7), 2), returned(&["older.rs"]).into());
        work.back.insert((RunId(7), 3), returned(&["own.rs"]).into());
        assert_eq!(run_began_on(&work, RunId(7)), Some(Some("ccc".to_string())));
        assert_eq!(sent_back_for(&work, RunId(7), 5), ["own.rs"]);
        assert_eq!(sent_back_for(&work, RunId(7), 3), Vec::<String>::new());
        // The round that follows the run's rounds without an entry begins on the branch as it stands.
        let work_without = work_of(&[(1, 7), (2, 7)], vec![]);
        assert_eq!(start(&work_without, RunId(7), 3), Start::Read);
        let mut no_entry = work_of(&[(1, 7)], vec![]);
        no_entry.back.insert((RunId(7), 1), returned(&["old.rs"]).into());
        assert!(sent_back_for(&no_entry, RunId(7), 2).is_empty());
        assert_eq!(run_began_on(&no_entry, RunId(7)), None);
    }
}
