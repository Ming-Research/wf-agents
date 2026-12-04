//! The tests of what only the inside of the crate shows: how the statements the store keeps in its connection are run.

use std::cell::Cell;

use work::{Time, Work};

use crate::{Dependents, First, Storage, Store};

thread_local! {
    /// How often SQLite compiled again, at a run, a statement the store keeps ([`crate::cached`]), on this thread.
    pub(crate) static RECOMPILED: Cell<i32> = const { Cell::new(0) };
}

/// An item to add, of the project `one`, depending on nothing.
fn item(title: &str) -> First {
    First {
        title: title.to_string(),
        level: Some("2".to_string()),
        project: Some("one".to_string()),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    }
}

// Loads of two works, one after the other, each binding another work to the statements the store keeps, compile none of
// them again at a run: the store's connection holds the planner to one plan whatever value is bound to a statement
// (`set_up` of the crate). Each statement's count is read as it is taken out for the next load, so the last load only
// reads what the loads before it did. Fails where a kept statement is compiled again at the first run after its bound
// value changes, as SQLite built with STAT4 does without that guarantee. Milliseconds, in memory.
#[test]
fn a_load_of_another_work_compiles_none_of_the_statements_the_store_keeps_again() {
    let mut store = Store::in_memory().expect("the store opens");
    let (_, one) = (store.add(&item("one"), "a flow", Time(1), &Work::default(), Dependents::default()))
        .expect("the first is added");
    let (_, two) = (store.add(&item("two"), "a flow", Time(2), &Work::default(), Dependents::default()))
        .expect("the second is added");
    RECOMPILED.with(|count| count.set(0));
    for work in [one, two, one, two, one] {
        store.load(work).expect("the work loads");
    }
    assert_eq!(RECOMPILED.with(Cell::get), 0, "statements compiled again at their runs");
}
