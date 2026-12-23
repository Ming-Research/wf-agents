//! The measurements of one call of `run_tests` that the owner or the overseer cancelled while it is carried out, and
//! those that came to their end, after which there is nothing left to cancel.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;
use work::Actor;

/// Who cancelled a measurement, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Dropped {
    pub by: Actor,
    pub why: String,
}

#[derive(Debug, Default)]
struct State {
    cancelled: BTreeMap<usize, Dropped>,
    finished: BTreeSet<usize>,
}

/// The cancels of a call's measurements, by each one's place in the request.
#[derive(Debug)]
pub(crate) struct Dropping {
    state: Mutex<State>,
    changed: watch::Sender<()>,
}

impl Default for Dropping {
    fn default() -> Dropping {
        Dropping {
            state: Mutex::default(),
            changed: watch::channel(()).0,
        }
    }
}

impl Dropping {
    fn state(&self) -> MutexGuard<'_, State> {
        // default: a poisoned lock is taken as it is, as each change is one insert and leaves the state whole.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Cancels the measurement, unless it came to its end: whether it was taken. The first cancel stands.
    pub(crate) fn drop_measure(&self, place: usize, dropped: Dropped) -> bool {
        let mut state = self.state();
        if state.finished.contains(&place) {
            return false;
        }
        state.cancelled.entry(place).or_insert(dropped);
        drop(state);
        self.changed.send_replace(());
        true
    }

    /// Says the measurement came to its end.
    pub(crate) fn finish(&self, place: usize) {
        self.state().finished.insert(place);
    }

    /// The cancel of the measurement, where there is one.
    pub(crate) fn dropped(&self, place: usize) -> Option<Dropped> {
        self.state().cancelled.get(&place).cloned()
    }

    /// Comes once the measurement is cancelled, and at once after.
    pub(crate) async fn until_dropped(&self, place: usize) {
        let mut changed = self.changed.subscribe();
        while self.dropped(place).is_none() {
            // The sender is this value's own, so it is not dropped while this waits.
            if changed.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }
}
