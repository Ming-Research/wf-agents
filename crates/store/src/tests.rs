//! The tests of what only the inside of the crate shows: how the statements the store keeps in its connection are run,
//! and what a scope of writes does when the database ends its transaction by itself.

use std::cell::Cell;

use work::{Time, Work};

use crate::{Dependents, Fault, First, Scoping, Storage, Store};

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

/// Adds an item of this title, depending on nothing, with its work.
fn add(store: &mut Store, title: &str) -> Result<(), Fault> {
    let added = store.add(&item(title), "a flow", Time(1), &Work::default(), Dependents::default());
    added.map(|_| ())
}

/// The titles of the items the store holds, in the order of their numbers.
fn titles(store: &Store) -> Vec<String> {
    let items = store.items().expect("the items are read");
    items.into_iter().map(|item| item.title).collect()
}

// Where the database ends a scope's transaction by itself, as it does on some faults, nothing more is written in the
// scope, since it would be kept alone, outside it; the scope's commit is refused, as none of its writes was kept, and a
// rollback of a scope within it is refused too, as the writes of the scope around it are lost with it. Once the scopes
// are closed, each write is kept alone again. The test ends the transaction itself, as the database would. Fails where a
// write after the loss is kept as though the scope held it, or a commit of the lost scope is taken as done.
#[test]
fn a_scope_whose_transaction_the_database_ended_writes_nothing_more_and_does_not_commit() {
    let mut store = Store::in_memory().expect("the store opens");
    store.open_scope().expect("the scope opens");
    add(&mut store, "in the scope").expect("the item is added in the scope");
    store.db.execute_batch("ROLLBACK").expect("the transaction ends");
    assert_eq!(add(&mut store, "after"), Err(Fault::Scope(Scoping::Lost)));
    assert_eq!(store.commit_scope(), Err(Fault::Scope(Scoping::Lost)));
    assert_eq!(titles(&store), Vec::<String>::new());
    store.open_scope().expect("the outer scope opens");
    store.open_scope().expect("the inner scope opens");
    add(&mut store, "in the inner scope").expect("the item is added in the inner scope");
    store.db.execute_batch("ROLLBACK").expect("the transaction ends");
    assert_eq!(store.roll_back_scope(), Err(Fault::Scope(Scoping::Lost)));
    store
        .roll_back_scope()
        .expect("the outer scope is rolled back, as the database left it");
    add(&mut store, "alone").expect("the item is added alone");
    assert_eq!(titles(&store), ["alone"]);
}
