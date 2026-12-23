//! Tool-only runs that account for progress when their last result arrives.

use super::{Index, Indexed, Part, SharedMap, SharedVec};
use crate::flow::CellId;
use crate::records::{CallEvidence, HaltId, Records, RunId, Seq, WaitDisposition};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Progress {
    tracked: SharedMap<RunId, usize>,
    /// The runs that made progress as their return was taken: a request new to their cell's row of calls, or a branch
    /// tree new to it.
    progressed: SharedMap<RunId, ()>,
    /// The entry that keeps each run's branch tree.
    trees: SharedMap<RunId, usize>,
    evidence: SharedMap<HaltId, usize>,
    /// The most recent verified disposition of each exact wait.
    disposed: SharedMap<WaitDisposition, Seq>,
    credited: SharedMap<(u64, String), ()>,
    settled: SharedMap<CellId, SharedVec<CallStep>>,
}

/// One run's effect on its cell's streak, at the first place where the effect is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CallStep {
    pub at: Seq,
    pub start: Seq,
    pub highest: Seq,
    pub asks_only: bool,
}

impl Index {
    pub(super) fn update_call_progress(&mut self, r: &Records, evidence: usize, finished: usize, done: usize) {
        if r.call_progress.is_empty() {
            return;
        }
        for (n, entry) in (evidence..).zip(r.call_progress.tail_from(evidence)) {
            match &entry.evidence {
                CallEvidence::Track { run, .. } => self.progress.tracked.insert(*run, n),
                CallEvidence::Disposed { halt, waits } => {
                    for wait in waits {
                        let latest = self.progress.disposed.get_or_default(wait.clone());
                        *latest = (*latest).max(entry.at);
                    }
                    self.progress.evidence.insert(*halt, n)
                }
                CallEvidence::NewRequests { run, .. } => self.progress.progressed.insert(*run, ()),
                CallEvidence::BranchTree { run, new, .. } => {
                    if *new {
                        self.progress.progressed.insert(*run, ());
                    }
                    self.progress.trees.insert(*run, n)
                }
            };
        }
        let later = |at: Seq| self.latest.is_none_or(|previous| at > previous);
        let runs: std::collections::BTreeSet<_> = r
            .finished
            .tail_from(finished)
            .iter()
            .map(|f| f.run)
            .chain(
                r.done
                    .tail_from(done)
                    .iter()
                    .filter_map(|result| self.run_of_halt(r, result.halt)),
            )
            .filter(|run| self.progress.tracked.contains_key(run))
            .collect();
        let mut settled = Vec::new();
        for run in runs {
            let Some((cell, entry, results)) = self.settlement(r, run) else {
                continue;
            };
            if later(entry.at) || (finished == 0 && done == 0) {
                settled.push((cell, entry, results));
            }
        }
        settled.sort_by_key(|(_, entry, _)| entry.at);
        for (cell, mut entry, results) in settled {
            for halt in results {
                let Some(n) = self.progress.evidence.get(&halt) else {
                    continue;
                };
                let CallEvidence::Disposed { waits, .. } = &r.call_progress.at(*n).evidence else {
                    continue;
                };
                for wait in waits {
                    if self.progress.credited.insert((wait.work, wait.reference.clone()), ()) {
                        entry.asks_only = false;
                    }
                }
            }
            let steps = self.progress.settled.get_or_default(cell.clone());
            // default: the first step of the cell that settled has only its own start to be the latest of.
            entry.highest = steps.last().map_or(entry.start, |last| last.highest.max(entry.start));
            steps.push(entry);
        }
    }

    pub(super) fn run_of_halt(&self, r: &Records, halt: HaltId) -> Option<RunId> {
        Some(r.halted.at(self.halts.get(&halt)?.made?).run)
    }

    fn settlement<'r>(&self, r: &'r Records, run: RunId) -> Option<(&'r CellId, CallStep, Vec<HaltId>)> {
        let at = self.runs.runs.get(&run)?;
        let start = r.started.at(at.start?);
        let finish = r.finished.at(at.finish?);
        let returned = at.returns.last().map(|&i| r.returned.at(i).at);
        let mut known = finish.at;
        let mut results = Vec::new();
        for &i in self.did.get(&run)?.halts.iter().rev() {
            let call = r.halted.at(i);
            if call.at >= finish.at {
                continue;
            }
            if returned.is_some_and(|returned| call.at <= returned) {
                break;
            }
            let result = r.done.at(self.halts.get(&call.halt)?.done?);
            known = known.max(result.at);
            results.push(call.halt);
        }
        let step = CallStep {
            at: known,
            start: start.at,
            highest: start.at,
            asks_only: !results.is_empty() && !self.progress.progressed.contains_key(&run),
        };
        Some((&start.cell, step, results))
    }
}

impl<'a> Indexed<'a> {
    /// Whether the run made progress as its return was taken ([`CallEvidence::NewRequests`], or a new
    /// [`CallEvidence::BranchTree`]).
    pub(crate) fn progressed(&self, run: RunId) -> bool {
        self.index.progress.progressed.contains_key(&run)
    }

    /// The git tree of the work's branch the run's return was taken at ([`CallEvidence::BranchTree`]); none where none
    /// was kept.
    pub(crate) fn branch_tree(&self, run: RunId) -> Option<&'a str> {
        match &self
            .records
            .call_progress
            .at(*self.index.progress.trees.get(&run)?)
            .evidence
        {
            CallEvidence::BranchTree { tree, .. } => Some(tree),
            _ => None,
        }
    }

    pub(crate) fn tracks_calls(&self, run: RunId) -> bool {
        self.index.progress.tracked.contains_key(&run)
    }

    /// Completed evidence and ordinary finishes, latest first, read at their respective record positions.
    pub(crate) fn call_steps(&self, cell: &CellId) -> impl Iterator<Item = CallStep> + '_ {
        let progress = self
            .index
            .progress
            .settled
            .get(cell)
            // default: a cell none of whose runs settled has no step to read.
            .map_or(Part::none(), SharedVec::all);
        let progress = progress.take(self.read_of(progress, |s| s.at));
        let mut progress = progress.iter().rev().copied().peekable();
        let mut ordinary = self
            .finished_of(cell)
            .rev()
            .filter(|fin| !self.tracks_calls(fin.finish.run))
            .peekable();
        std::iter::from_fn(move || {
            let fin = ordinary.peek();
            let step = progress.peek();
            let recorded = fin.map(|fin| fin.highest);
            let verified = step.map(|step| step.highest);
            if step.is_some_and(|step| fin.is_none_or(|fin| step.at > fin.finish.at)) {
                self.note();
                return progress.next().map(|mut step| {
                    // default: with no ordinary finish left, no earlier start is to be carried, and the least place
                    // leaves the step's own.
                    step.highest = step.highest.max(recorded.unwrap_or_default());
                    step
                });
            }
            ordinary.next().map(|fin| CallStep {
                at: fin.finish.at,
                start: fin.run.started.at,
                // default: with no settled step left, no later start is to be carried, and the least place leaves the
                // finish's own.
                highest: fin.highest.max(verified.unwrap_or_default()),
                asks_only: crate::walk::asks_only(self, &fin),
            })
        })
    }

    pub(crate) fn tracked_result_cell(&self, halt: HaltId) -> Option<&'a CellId> {
        let run = self.index.run_of_halt(self.records, halt)?;
        self.tracks_calls(run)
            .then(|| self.run(run))
            .flatten()
            .map(|run| &run.started.cell)
    }
}

impl Records {
    /// Whether a verified disposition for this exact wait was kept after this place.
    pub fn wait_disposed_after(&self, wait: &WaitDisposition, since: Seq) -> bool {
        self.with_index(|index, _, _| index.progress.disposed.get(wait).is_some_and(|at| *at > since))
    }

    /// The verified dispositions that the results of calls kept after this place: the waits a made act of a batch
    /// cleared, or explained why only the owner can clear. A run that asks for calls ends, and the cell's next run is
    /// given the results, so the calls of a cell's runs since it last dealt with a datum are what its next return is
    /// held to. Read from the newest evidence back, so that it grows with those runs and not with the work's history.
    pub fn dispositions_since(&self, since: Seq) -> Vec<WaitDisposition> {
        (self.call_progress.iter().rev())
            .take_while(|progress| progress.at > since)
            .filter_map(|progress| match &progress.evidence {
                CallEvidence::Disposed { waits, .. } => Some(waits),
                CallEvidence::Track { .. } | CallEvidence::NewRequests { .. } | CallEvidence::BranchTree { .. } => None,
            })
            .flatten()
            .cloned()
            .collect()
    }
}
