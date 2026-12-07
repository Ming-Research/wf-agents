//! The tests of what only the inside of the crate shows: how the statements the store keeps in its connection are run,
//! and what a scope of writes does when the database ends its transaction by itself.

use std::cell::{Cell, RefCell};

use work::{Time, Work};

use crate::{Dependents, Fault, First, Scoping, Storage, Store};

thread_local! {
    /// How often SQLite compiled again, at a run, a statement the store keeps ([`crate::cached`]), on this thread.
    pub(crate) static RECOMPILED: Cell<i32> = const { Cell::new(0) };
    /// Each statement the store took out of those it keeps ([`crate::cached`]), on this thread, in the order taken.
    pub(crate) static TAKEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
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

/// What SQLite plans for a query of the store: each step of the plan, in words.
fn plan(store: &Store, query: &str) -> Vec<String> {
    let mut asked = (store.db.prepare(&format!("EXPLAIN QUERY PLAN {query}"))).expect("the plan is asked for");
    // The plan is asked for with no value bound to the query's parameters: the store holds it to one plan whatever is
    // bound.
    let mut rows = asked.raw_query();
    let mut steps = Vec::new();
    while let Some(row) = rows.next().expect("the plan is read") {
        steps.push(row.get::<_, String>(3).expect("a step of the plan"));
    }
    steps
}

// What a save reads of what the store holds of a work is where each of its tables ends: each read searches an index
// for the latest row of a table, or for the rows that belong to it, and none reads a table through or sorts the rows
// of the work, so that a save costs the same however long the work's history (principle
// what-grows-is-read-in-bounded-parts). A read may sort the rows of one entry, as the tests of one timed run. The work
// saved holds nothing, so that every read is made and nothing is written. Fails where a read of the save scans a table
// or sorts the work's rows, as the reading of the whole work at each save did, or where an index a read needs is
// missing. Milliseconds, in memory.
#[test]
fn a_save_reads_where_each_table_of_the_work_ends_by_a_search_of_an_index() {
    let mut store = Store::in_memory().expect("the store opens");
    let (_, work) = (store.add(&item("one"), "a flow", Time(1), &Work::default(), Dependents::default()))
        .expect("the item is added");
    TAKEN.with(|taken| taken.borrow_mut().clear());
    store.save(work, &Work::default()).expect("the work is saved");
    let reads: Vec<String> = TAKEN.with(|taken| {
        let taken = taken.borrow();
        (taken.iter())
            .filter(|sql| sql.starts_with("SELECT"))
            .cloned()
            .collect()
    });
    assert!(reads.len() > 50, "where each table ends is read: {reads:?}");
    for sql in &reads {
        let steps = plan(&store, sql);
        let searched = |step: &String| {
            step.starts_with("SEARCH ")
                || step.contains("SCALAR SUBQUERY")
                // A sort of the rows after the first terms of the order, which the index gives: those of one entry.
                || step.starts_with("USE TEMP B-TREE FOR LAST")
                || step.starts_with("USE TEMP B-TREE FOR RIGHT PART")
        };
        assert!(
            steps.iter().all(searched),
            "{sql} searches an index alone, and sorts no more than one entry's rows: {steps:?}"
        );
        assert!(
            sql.contains("DESC LIMIT 1") || steps.iter().any(|step| step.contains("INTEGER PRIMARY KEY (rowid=?)")),
            "{sql} reads where the table ends"
        );
    }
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
