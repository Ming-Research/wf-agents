//! Counts the records and price summaries that fork preparation and pricing read.

#[cfg(any(debug_assertions, test))]
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default)]
pub struct Reads {
    /// Seeks in ordered indexes, counted separately from the entries they give the reader.
    pub searches: usize,
    pub accounts: usize,
    pub checks: usize,
    pub recoveries: usize,
    pub failures: usize,
    pub rounds: usize,
    pub maintenance: usize,
    pub limits: usize,
    pub earliest_searches: usize,
    pub tree_probes: usize,
    pub tree_probe_bound: usize,
    pub price_summaries: usize,
}

#[cfg(any(debug_assertions, test))]
thread_local! {
    static READING: Cell<Option<Reads>> = const { Cell::new(None) };
}

/// Counts the reads on this thread for the duration of an ordinary operation.
#[cfg(any(debug_assertions, test))]
pub fn count<T>(read: impl FnOnce() -> T) -> (T, Reads) {
    struct Reading(Option<Reads>);
    impl Drop for Reading {
        fn drop(&mut self) {
            READING.set(self.0);
        }
    }
    let _reading = Reading(READING.replace(Some(Reads::default())));
    let value = read();
    (value, READING.get().expect("the scope is counting reads"))
}

#[cfg(any(debug_assertions, test))]
pub(crate) fn record(count: impl FnOnce(&mut Reads)) {
    if let Some(mut reads) = READING.get() {
        count(&mut reads);
        READING.set(Some(reads));
    }
}

#[cfg(not(any(debug_assertions, test)))]
pub(crate) fn record(_: impl FnOnce(&mut Reads)) {}
