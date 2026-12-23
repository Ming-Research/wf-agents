//! The calls made again. The engine keeps no text of a result of a tool whose file says its results are not kept
//! (`kept = false`, decision a-tools-result-is-kept-whole-and-given-cut): the records keep only that the call was
//! answered, and when, and the text is held in memory until the rounds given it have it in their messages. Where the
//! work is read from the store again before then, as when the engine starts again, the text is lost: the call is made
//! again before a round is given its result, and its answer is kept here. Its text is held in memory, as the first
//! one's was.
//!
//! The text is held for as long as a round may still be given it: once a run that finished was given the result, no
//! cell is owed it any more, and once no run still open is given it either, nothing reads it again in memory. A page
//! that shows the call reads the result from the message of the round it was given in ([`Work::given_for_good`]).

use std::collections::BTreeSet;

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
    /// the run was entered for, and those any of its rounds was given. None of a run that has no start. Read of the
    /// run's start, as the index kept of the records finds it, and of what its own rounds were given.
    pub fn given_results(&self, run: RunId) -> Vec<HaltId> {
        let Some(started) = self.records.started_of(run) else {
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
        // The rounds of this run alone, which the map holds by the run and the round's number.
        for (_, round) in self.given.range((run, 0)..=(run, usize::MAX)) {
            if let Given::Results(halts) = round {
                add(halts.as_slice());
            }
        }
        given
    }

    /// The calls whose results the rounds of the run are given ([`Work::given_results`]) and whose results the work
    /// does not hold, in the order the run is given them. Each has its result in the records' `done`, and only its text
    /// is missing, as that of a tool whose results are not kept once the work was read from the store again. Whether
    /// each has its result is read through the index kept of the records.
    pub fn lost(&self, run: RunId) -> Vec<HaltId> {
        (self.given_results(run).into_iter())
            .filter(|halt| !self.results.contains_key(halt) && self.records.done_at(*halt).is_some())
            .collect()
    }

    /// Whether the work lacks the text of the call's result that a run still open is given: the call is made again, and
    /// its next answer is the result the run is given ([`Work::lost`]). Read of the runs still open alone, as the index
    /// kept of the records finds them, and only where the work holds no text of the result.
    pub fn lacks(&self, call: HaltId) -> bool {
        !self.results.contains_key(&call)
            && (self.records.open_runs().into_iter()).any(|run| self.lost(run).contains(&call))
    }

    /// Whether the call waits for its answer, as the records and the texts held say: it was made and has no result
    /// yet, or the work lacks the text of its result that a run still open is given, so that it was made again
    /// ([`Work::lacks`]). A call that has its result, or whose result no run still open is given, as one withdrawn
    /// with its run, waits for nothing. Whether it was made and has its result is read through the index kept of the
    /// records.
    pub fn waits_for_answer(&self, call: HaltId) -> bool {
        let records = &self.records;
        let made = records.halted_of(call).is_some();
        let answered = records.done_at(call).is_some();
        made && (!answered || self.lacks(call))
    }

    /// Of these calls, those whose results no round of the work will be given again: each was given to a run that
    /// finished, so that no cell is owed it any more, and is given to no run still open. A call given to no run yet, or
    /// only to runs abandoned, is owed still, and is not among them.
    pub fn given_for_good(&self, calls: &BTreeSet<HaltId>) -> BTreeSet<HaltId> {
        let records = &self.records;
        let finished: BTreeSet<RunId> = records.finished.iter().map(|f| f.run).collect();
        let abandoned: BTreeSet<RunId> = records.abandoned.iter().map(|a| a.run).collect();
        let (mut to_finished, mut to_open) = (BTreeSet::new(), BTreeSet::new());
        let mut given = |run: RunId, halts: &[HaltId]| {
            let into = match (finished.contains(&run), abandoned.contains(&run)) {
                (true, _) => &mut to_finished,
                (false, true) => return,
                (false, false) => &mut to_open,
            };
            into.extend(halts.iter().filter(|halt| calls.contains(*halt)).copied());
        };
        for started in &records.started {
            for cause in &started.because {
                if let Cause::Results { halts } = cause {
                    given(started.run, halts.as_slice());
                }
            }
        }
        for ((run, _), round) in &self.given {
            if let Given::Results(halts) = round {
                given(*run, halts.as_slice());
            }
        }
        to_finished.difference(&to_open).copied().collect()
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
        work.records.push_started(Started {
            run: RunId(2),
            cell: "write".into(),
            at: Seq(5),
            because: vec![Cause::Results {
                halts: vec![HaltId(1), HaltId(3)],
            }],
            basis: Default::default(),
        });
        for (halt, at) in [(1, 3), (3, 4)] {
            work.records.push_done(Done {
                halt: HaltId(halt),
                at: Seq(at),
            });
        }
        for (halt, result) in held {
            work.results.insert(HaltId(*halt), (*result).into());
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

    /// The calls 1 and 3, the results run 2 was entered for.
    fn both() -> BTreeSet<HaltId> {
        [HaltId(1), HaltId(3)].into()
    }

    // A result is given for good once the run given it finished, and not while that run is open or once it was
    // abandoned, which leaves the result owed to the cell's next run. Fails where a result a run may still be given is
    // taken as given for good, which would drop a text a round is still to be given.
    #[test]
    fn a_result_is_given_for_good_once_the_run_given_it_finished_and_no_open_run_is_given_it() {
        let open = work(&[(1, "rows"), (3, "a version")]);
        assert_eq!(open.given_for_good(&both()), BTreeSet::<HaltId>::new());
        let mut finished = open.clone();
        finished.records.push_finished(decide::Finished {
            run: RunId(2),
            at: Seq(9),
            writes: Vec::new(),
            dealt_with: Some(Vec::new()),
            waits_for: None,
            waits_for_questions: None,
        });
        assert_eq!(finished.given_for_good(&both()), both());
        let one = BTreeSet::from([HaltId(1)]);
        assert_eq!(finished.given_for_good(&one), one);
        let mut abandoned = open;
        abandoned.records.push_abandoned(decide::Abandoned {
            run: RunId(2),
            at: Seq(9),
            guarded: false,
            why: None,
        });
        assert_eq!(abandoned.given_for_good(&both()), BTreeSet::<HaltId>::new());
    }

    // A call waits for its answer while it has none, and again while a run still open is given its result and the work
    // lacks the text, as after the work was read from the store again; a call answered whose text the work holds, or
    // that no run still open is given, waits for nothing. Fails where whether a call waits is read from the texts held
    // alone, which takes a call withdrawn with its run, its text not kept, for one that waits.
    #[test]
    fn a_call_waits_for_its_answer_until_it_has_one_or_while_an_open_run_lacks_its_text() {
        let mut asked = work(&[]);
        asked
            .records
            .change_in_place(|r| r.done.retain(|done| done.halt != HaltId(3)));
        for (halt, at) in [(1, 1), (3, 2)] {
            asked.records.push_halted(decide::Halted {
                halt: HaltId(halt),
                run: RunId(1),
                on: None,
                at: Seq(at),
            });
        }
        assert!(asked.waits_for_answer(HaltId(3)), "a call with no result waits");
        assert!(asked.waits_for_answer(HaltId(1)), "an open run lacks its text");
        asked.results.insert(HaltId(1), "rows".into());
        assert!(!asked.waits_for_answer(HaltId(1)), "its text is held");
        asked.results.remove(&HaltId(1));
        asked.records.push_abandoned(decide::Abandoned {
            run: RunId(2),
            at: Seq(9),
            guarded: false,
            why: None,
        });
        assert!(!asked.waits_for_answer(HaltId(1)), "no open run is given it");
        assert!(
            !asked.waits_for_answer(HaltId(7)),
            "a call never made waits for nothing"
        );
    }
}
