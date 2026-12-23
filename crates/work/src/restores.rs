//! The files a round of a line that changes only the project's tests left changed outside them, which the engine puts
//! back. A restore is kept before the branch is touched, as [`Restore`], and what came of it as [`Restored`]; neither
//! is changed once added. A restore is owed while it is the latest kept for its round and nothing came of it, which is
//! worked out and not stored.

use decide::{RunId, Seq};
use serde::{Deserialize, Serialize};

use crate::Work;

/// A file to put back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreFile {
    pub path: String,
    /// The commit or tree whose content of the file it is to hold; none where no one content is known to be right.
    pub from: Option<String>,
    /// Git's name of the content the round left at the path, none where it left no file there.
    pub refused: Option<String>,
}

/// The engine is to put these files back, which the round of this number of the run changed outside the project's
/// tests.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Restore {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    pub round: usize,
    /// The work's head the round began on, none where the branch held no change of its own.
    pub began: Option<String>,
    /// The commit that holds the agent's version of the files, none where they could not be looked for.
    pub agents: Option<String>,
    /// None where the files could not be looked for.
    pub files: Vec<RestoreFile>,
}

/// What came of a restore.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    /// The files hold the content they were to be put back to.
    Made,
    /// A person changed the content the round left.
    Settled,
    /// The round was found to have left no file changed outside the tests.
    Nothing,
}

/// What came of the restore kept at `of`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Restored {
    pub at: Seq,
    pub of: Seq,
    pub outcome: Outcome,
}

/// The restores that stand, in the order they were kept: the latest of each round, which takes the place of the ones
/// kept before it. A file one of those named and the latest does not is no longer to be put back.
pub fn standing(work: &Work) -> impl Iterator<Item = &Restore> {
    (work.restores.iter()).filter(|r| {
        !(work.restores.iter()).any(|later| later.at > r.at && later.run == r.run && later.round == r.round)
    })
}

/// The restores that are owed, in the order they were kept.
pub fn owed(work: &Work) -> Vec<&Restore> {
    standing(work).filter(|r| outcome(work, r.at).is_none()).collect()
}

/// What came of the restore kept at `of`, where something did.
pub fn outcome(work: &Work, of: Seq) -> Option<&Outcome> {
    work.restored.iter().find(|r| r.of == of).map(|r| &r.outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn restore(at: u64, run: u64, round: usize) -> Restore {
        Restore {
            at: Seq(at),
            run: RunId(run),
            round,
            began: None,
            agents: None,
            files: Vec::new(),
        }
    }

    // Fails where a restore with an outcome, or one a later restore of its round supersedes, is still owed, or another
    // round's restore supersedes it.
    #[test]
    fn a_restore_is_owed_until_something_came_of_it_or_a_later_one_of_its_round_took_its_place() {
        let work = Work {
            restores: vec![restore(1, 7, 1), restore(2, 7, 2), restore(3, 7, 1), restore(4, 8, 1)].into(),
            restored: vec![Restored {
                at: Seq(5),
                of: Seq(4),
                outcome: Outcome::Settled,
            }]
            .into(),
            ..Work::default()
        };
        let owed: Vec<Seq> = owed(&work).iter().map(|r| r.at).collect();
        assert_eq!(owed, [Seq(2), Seq(3)]);
    }
}
