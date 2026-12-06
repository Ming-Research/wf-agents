//! The calls made again. The engine keeps no text of a result of a tool whose file says its results are not kept
//! (`kept = false`, decision a-tools-result-is-kept-whole-and-given-cut): the records keep only that the call was
//! answered, and when, and the text is held in memory until the rounds given it have it in their messages. Where the
//! work is read from the store again before then, as when the engine starts again, the text is lost: the call is made
//! again before a round is given its result, and its answer is kept here. Its text is held in memory, as the first
//! one's was.

use decide::{Cause, HaltId, RunId, Seq};
use serde::{Deserialize, Serialize};

use crate::{Given, Work};

/// A call that had its result was made again, as the work did not hold its result, and has its result again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeAgain {
    /// The place of the entry in the order of what happened to the work: when the answer of the call made again was
    /// taken.
    pub at: Seq,
    pub halt: HaltId,
}

impl Work {
    /// The calls whose results the rounds of the run are given, each once, in the order the run is given them: those
    /// the run was entered for, and those any of its rounds was given. None of a run that has no start.
    pub fn given_results(&self, run: RunId) -> Vec<HaltId> {
        let Some(started) = self.records.started.iter().find(|s| s.run == run) else {
            return Vec::new();
        };
        let mut given: Vec<HaltId> = Vec::new();
        let mut add = |halts: &[HaltId]| {
            for halt in halts {
                if !given.contains(halt) {
                    given.push(*halt);
                }
            }
        };
        for cause in &started.because {
            if let Cause::Results { halts } = cause {
                add(halts.as_slice());
            }
        }
        for ((of, _), round) in &self.given {
            if let (true, Given::Results(halts)) = (*of == run, round) {
                add(halts.as_slice());
            }
        }
        given
    }

    /// The calls whose results the rounds of the run are given ([`Work::given_results`]) and whose results the work
    /// does not hold, in the order the run is given them. Each has its result in the records' `done`, and only its text
    /// is missing, as that of a tool whose results are not kept once the work was read from the store again.
    pub fn lost(&self, run: RunId) -> Vec<HaltId> {
        let done = |halt: &HaltId| self.records.done.iter().any(|d| d.halt == *halt);
        (self.given_results(run).into_iter())
            .filter(|halt| done(halt) && !self.results.contains_key(halt))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use decide::{Done, Started};

    use super::*;

    /// A work whose run 2 was entered for the results of the calls 1 and 3, both answered, with this result held of
    /// each that has one.
    fn work(held: &[(u64, &str)]) -> Work {
        let mut work = Work::default();
        work.records.started.push(Started {
            run: RunId(2),
            cell: "write".into(),
            at: Seq(5),
            because: vec![Cause::Results {
                halts: vec![HaltId(1), HaltId(3)],
            }],
            basis: Default::default(),
        });
        for (halt, at) in [(1, 3), (3, 4)] {
            work.records.done.push(Done {
                halt: HaltId(halt),
                at: Seq(at),
            });
        }
        for (halt, result) in held {
            work.results.insert(HaltId(*halt), result.to_string());
        }
        work
    }

    // A run is short of the results it was entered for that the work does not hold, in the order it was given them,
    // and of none where the work holds them all; a run with no start is short of none. Fails where a result held is
    // taken for lost, or a lost one for held.
    #[test]
    fn a_run_lacks_the_results_it_is_given_that_the_work_does_not_hold() {
        assert_eq!(work(&[]).lost(RunId(2)), [HaltId(1), HaltId(3)]);
        assert_eq!(work(&[(1, "rows")]).lost(RunId(2)), [HaltId(3)]);
        assert_eq!(work(&[(1, "rows"), (3, "a version")]).lost(RunId(2)), []);
        assert_eq!(work(&[]).lost(RunId(9)), []);
    }
}
