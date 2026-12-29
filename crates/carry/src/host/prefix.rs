//! The evidence and the single reservation shared by the check rounds of one lot.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use store::WorkNumber;
use tokio::sync::Notify;
use work::PrefixCompletion;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Evidence {
    #[default]
    Unknown,
    Passed,
    Failed,
}

#[derive(Default)]
pub(crate) struct Checks {
    state: Mutex<State>,
    changed: Notify,
}

/// The tail stops new sends even when its check future is dropped.
pub(crate) struct Close<'a>(pub(crate) &'a Checks);

impl Drop for Close<'_> {
    fn drop(&mut self) {
        self.0.close();
    }
}

#[derive(Default)]
struct State {
    lot: Option<PrefixCompletion>,
    history: BTreeMap<usize, Vec<PrefixCompletion>>,
    workflows: BTreeMap<String, Vec<(String, Evidence)>>,
    branches: Vec<String>,
    chosen: Option<usize>,
    closed: bool,
}

impl Checks {
    fn state(&self) -> MutexGuard<'_, State> {
        // default: each change leaves the state well formed if the waiter panics.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn remember(&self, place: usize, history: Vec<PrefixCompletion>) {
        self.state().history.insert(place, history);
    }

    pub(crate) fn open(&self, lot: PrefixCompletion) {
        let mut state = self.state();
        if state.lot.as_ref() == Some(&lot) {
            return;
        }
        let choices: Vec<_> = state
            .history
            .iter()
            .filter(|(_, history)| history.contains(&lot))
            .map(|(place, _)| *place)
            .collect();
        state.closed = !choices.is_empty();
        if choices.len() > 1 {
            engine_log::say!(
                "More than one prefix was recorded for the lot ending at {}.",
                WorkNumber(lot.tail_work)
            );
        }
        state.lot = Some(lot);
        state.chosen = (choices.len() == 1).then(|| choices[0]);
        state.workflows.clear();
        state.branches.clear();
    }

    pub(crate) fn expect(&self, calls: BTreeMap<String, Vec<String>>, branches: Vec<String>) {
        let mut state = self.state();
        state.branches = branches;
        if !state.closed {
            state.workflows = calls
                .into_iter()
                .map(|(name, calls)| (name, calls.into_iter().map(|call| (call, Evidence::Unknown)).collect()))
                .collect();
        }
    }

    pub(crate) fn reserved_branch(&self, place: usize) -> Option<String> {
        let state = self.state();
        (state.chosen == Some(place))
            .then(|| state.branches.get(place).cloned())
            .flatten()
    }

    pub(crate) fn holds_branch(&self, branch: &str) -> bool {
        let state = self.state();
        state
            .chosen
            .and_then(|place| state.branches.get(place))
            .is_some_and(|held| held == branch)
    }

    pub(crate) fn read(&self, workflow: &str, evidence: impl Fn(&str) -> Evidence) {
        let mut state = self.state();
        if state.closed || state.chosen.is_some() {
            return;
        }
        let Some(calls) = state.workflows.get_mut(workflow) else {
            return;
        };
        for (call, seen) in calls.iter_mut() {
            *seen = evidence(call);
        }
        let count = calls.len();
        let evidence = |place: usize| state.workflows.values().map(move |runs| runs[place].1);
        for place in 0..count.saturating_sub(1) {
            if !evidence(place).all(|seen| seen == Evidence::Passed) {
                return;
            }
            if evidence(place + 1).any(|seen| seen == Evidence::Failed) {
                state.chosen = Some(place);
                self.changed.notify_waiters();
                return;
            }
        }
    }

    pub(crate) fn close(&self) {
        self.state().closed = true;
        self.changed.notify_waiters();
    }

    pub(crate) fn closed(&self) -> bool {
        self.state().closed
    }

    pub(crate) fn is_current(&self, lot: &PrefixCompletion) -> bool {
        self.state().lot.as_ref() == Some(lot)
    }

    pub(crate) fn workflows(&self) -> Vec<String> {
        self.state().workflows.keys().cloned().collect()
    }

    pub(crate) async fn done(&self) {
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if self.closed() {
                return;
            }
            changed.await;
        }
    }

    pub(crate) async fn selected(&self, place: usize) -> Option<PrefixCompletion> {
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            {
                let state = self.state();
                if state.closed {
                    return None;
                }
                if state.chosen == Some(place) {
                    return state.lot.clone();
                }
            }
            changed.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use decide::RunId;

    fn lot() -> PrefixCompletion {
        PrefixCompletion {
            tail_work: 4,
            tail_run: RunId(7),
            works: vec![1, 2, 3, 4],
        }
    }

    fn expects(checks: &Checks, workflow: &[&str]) {
        checks.expect(
            workflow
                .iter()
                .map(|&name| (name.to_owned(), ["0", "1", "2"].map(str::to_owned).to_vec()))
                .collect(),
            ["a", "b", "c"].map(str::to_owned).to_vec(),
        );
    }

    #[test]
    fn the_whole_prefix_must_pass_before_its_immediate_successor_fails() {
        let checks = Checks::default();
        checks.open(lot());
        expects(&checks, &["proof", "lint"]);
        use Evidence::{Failed, Passed, Unknown};
        checks.read("proof", |call| if call == "2" { Failed } else { Passed });
        assert_eq!(checks.state().chosen, None, "lint has no results");
        checks.read("lint", |call| if call == "0" { Unknown } else { Passed });
        assert_eq!(checks.state().chosen, None, "a gap precedes the failure");
        checks.read("lint", |_| Passed);
        assert_eq!(checks.state().chosen, Some(1));
        checks.read("proof", |call| if call == "1" { Failed } else { Passed });
        assert_eq!(checks.state().chosen, Some(1), "the first choice stands");
        checks.close();
        assert!(checks.closed());
    }

    #[test]
    fn a_lot_needs_a_declared_workflow_and_two_commits_before_the_tail() {
        let mut short = lot();
        short.works = vec![3, 4];
        let checks = Checks::default();
        checks.open(short);
        checks.expect(
            BTreeMap::from([("proof".into(), vec!["first".into()])]),
            vec!["branch".into()],
        );
        checks.read("proof", |_| Evidence::Passed);
        assert_eq!(checks.state().chosen, None);

        checks.open(lot());
        expects(&checks, &[]);
        checks.read("proof", |call| {
            if call == "1" {
                Evidence::Failed
            } else {
                Evidence::Passed
            }
        });
        assert_eq!(checks.state().chosen, None);
    }

    #[test]
    fn an_attributed_intent_consumes_the_choice_even_without_a_running_workflow() {
        let checks = Checks::default();
        checks.remember(1, vec![lot()]);
        checks.open(lot());
        expects(&checks, &["proof"]);
        checks.read("proof", |call| {
            if call == "1" {
                Evidence::Failed
            } else {
                Evidence::Passed
            }
        });
        assert_eq!(
            checks.state().chosen,
            Some(1),
            "recovery retains the original owner's branch"
        );
        assert!(checks.closed());

        let mut replacement = lot();
        replacement.works[2] = 5;
        checks.open(replacement);
        expects(&checks, &["proof"]);
        checks.read("proof", |call| {
            if call == "1" {
                Evidence::Failed
            } else {
                Evidence::Passed
            }
        });
        assert_eq!(checks.state().chosen, Some(0), "the attribution is for the old lot");
    }

    #[tokio::test]
    async fn dropping_the_tail_stops_sends_by_a_prefix_already_chosen() {
        let checks = Checks::default();
        checks.open(lot());
        expects(&checks, &["proof"]);
        {
            let _tail = Close(&checks);
            checks.read("proof", |call| {
                if call == "1" {
                    Evidence::Failed
                } else {
                    Evidence::Passed
                }
            });
            assert_eq!(checks.selected(0).await, Some(lot()));
        }
        assert_eq!(checks.selected(0).await, None);
        assert!(checks.closed());
    }
}
