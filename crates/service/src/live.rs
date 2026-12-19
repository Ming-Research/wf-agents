//! A value that the carriers and the pages read each time they use it, and that a refresh of a project's declaration or
//! a change of the settings replaces whole, so that one use reads one value and never half of two.

use std::sync::{Arc, PoisonError, RwLock};

/// The value a carrier or a page was given last, by the project's declaration or by the settings. A reader takes the
/// value it holds as it begins and keeps that one to its end; a replacement is seen by the readers that begin after it.
#[derive(Debug)]
pub struct Swap<T>(RwLock<Arc<T>>);

impl<T> Swap<T> {
    /// A cell holding `value`.
    pub fn new(value: T) -> Arc<Swap<T>> {
        Arc::new(Swap(RwLock::new(Arc::new(value))))
    }

    /// The value the cell holds now.
    pub fn get(&self) -> Arc<T> {
        // default: a lock poisoned by a panicking thread holds a whole value, as a value is replaced in one step.
        self.0.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// A cell that holds this value, taken from another cell, which a replacement of that cell does not reach.
    pub fn pinned(value: Arc<T>) -> Arc<Swap<T>> {
        Arc::new(Swap(RwLock::new(value)))
    }

    /// Holds `value` in place of the one held.
    pub fn set(&self, value: T) {
        // default: as in `get`.
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(value);
    }
}

#[cfg(test)]
mod tests {
    use super::Swap;

    // A reader that took the value before a replacement keeps it, and one that takes it after sees the new: a use
    // reads one value. Microseconds.
    #[test]
    fn a_reader_keeps_the_value_it_took_while_a_replacement_is_seen_by_the_next() {
        let cell = Swap::new("old".to_string());
        let before = cell.get();
        cell.set("new".to_string());
        assert_eq!(*before, "old");
        assert_eq!(*cell.get(), "new");
    }
}
