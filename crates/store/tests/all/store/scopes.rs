//! Scopes of writes: the writes made while one is open are kept together, all of them or none, each still whole in it,
//! and no other connection sees them until the scope commits. Outside any scope each write is kept at once, alone.

use store::{Divergence, Fault, NewObservation, ObservationChange, Scoping, SlowStep, in_scope};

use super::observations::kept;
use super::*;

/// A store on a file holding two items of the project `one`, each with its work, and the numbers of the works.
fn two_works() -> (Db, Store, WorkNumber, WorkNumber) {
    let db = Db::new();
    let mut store = db.open();
    let one = first_work(&mut store);
    let (_, two) = store
        .add(
            &first("the second item", "2", &[]),
            "judged",
            Time(START + 1),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the second item is added");
    (db, store, one, two)
}

/// A work on the judged flow whose writer asked for a tool, and which has the call's result.
fn called() -> Work {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came::asks(vec![tool("search")]));
    d.answer();
    assert!(!d.work.records.done.is_empty(), "the work holds no call's result");
    d.work
}

/// A work on the judged flow whose request a person wrote.
fn requested() -> Work {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.work
}

/// An observation of the project `one`, reported by it, with this text.
fn observation(text: &str) -> NewObservation {
    NewObservation {
        text: text.to_string(),
        title: None,
        tags: Vec::new(),
        project: "one".to_string(),
        reported_by: "one".to_string(),
        engine_work: None,
    }
}

// Two works saved in a scope, one with a call's result, are kept together once the scope commits. Until then the
// store's own reads see them, and another connection to the file sees none of it. Fails where a write in a scope makes
// a transaction of its own, which cannot begin within the scope's, or is kept before the scope commits.
#[test]
fn the_writes_of_a_scope_that_commits_are_kept_together_and_seen_by_no_other_connection_before() {
    let (db, mut store, one, two) = two_works();
    let (called, requested) = (called(), requested());
    let before = dump(&db.path);
    store.open_scope().expect("the scope opens");
    store.save(one, &called).expect("the first work is saved in the scope");
    store
        .save(two, &requested)
        .expect("the second work is saved in the scope");
    assert_eq!(store.load(one), Ok(called.clone()));
    assert_eq!(
        dump(&db.path),
        before,
        "another connection sees a write of the scope before it commits"
    );
    store.commit_scope().expect("the scope commits");
    let opened = db.open();
    assert_eq!(opened.load(one), Ok(called));
    assert_eq!(opened.load(two), Ok(requested));
}

// A scope rolled back keeps none of its writes, a work's or an observation's. Fails where one of them is kept.
#[test]
fn a_scope_rolled_back_keeps_none_of_its_writes() {
    let (db, mut store, one, two) = two_works();
    let before = dump(&db.path);
    store.open_scope().expect("the scope opens");
    store
        .save(one, &called())
        .expect("the first work is saved in the scope");
    store
        .save(two, &requested())
        .expect("the second work is saved in the scope");
    (store.add_observation(&observation("Seen in passing."), Time(START + 2)))
        .expect("the observation is added in the scope");
    store.roll_back_scope().expect("the scope is rolled back");
    assert_eq!(dump(&db.path), before);
}

// Where the second of two writes made in one scope fails, neither is kept: the store gives the second's fault and holds
// what it held before the scope. Fails where the first write is kept on its own.
#[test]
fn where_the_second_write_of_a_scope_fails_neither_is_kept() {
    let (db, mut store, one, two) = two_works();
    store.save(two, &requested()).expect("the second work is saved alone");
    let before = dump(&db.path);
    // The second work given again with nothing in it lacks what the store holds of it.
    let saved = in_scope(&mut store, |store| {
        store.save(one, &called())?;
        store.save(two, &Work::default())
    });
    assert!(
        matches!(
            saved,
            Err(Fault::Diverged {
                how: Divergence::Missing,
                ..
            })
        ),
        "{saved:?}"
    );
    assert_eq!(dump(&db.path), before, "the first write was kept");
}

// A write that fails in a scope undoes what it wrote, alone, and the scope goes on: once it commits, the writes before
// and after it are kept, and nothing of the one that failed. A step said a second time is refused only once its
// observation is written, so what that write wrote is what must be undone. Fails where the write that failed leaves its
// observation in the scope.
#[test]
fn a_write_that_fails_in_a_scope_undoes_itself_alone_and_the_scope_goes_on() {
    let (db, mut store, one, _) = two_works();
    let said = SlowStep {
        base: "0123abc".to_string(),
        command: "rust".to_string(),
        step: "compiling".to_string(),
        unit: "carry".to_string(),
        machine: "m".to_string(),
    };
    let slower = NewObservation {
        engine_work: Some(one),
        ..observation("A step became slower.")
    };
    let requested = requested();
    store.open_scope().expect("the scope opens");
    assert_eq!(store.add_slow_step_observation(&slower, Time(START + 2), &said), Ok(1));
    assert!(
        (store.add_slow_step_observation(&slower, Time(START + 3), &said)).is_err(),
        "a step was said twice"
    );
    store
        .save(one, &requested)
        .expect("the work is saved after the write that failed");
    store.commit_scope().expect("the scope commits");
    assert_eq!(kept(&db.path).iter().map(|o| o.number).collect::<Vec<_>>(), [1]);
    assert_eq!(db.open().load(one), Ok(requested));
}

// An observation added and changed in a scope is written on the store's own connection: it waits for no lock, is seen
// by no other connection before the scope commits, and is kept with the scope's other writes once it does, taken in by
// an item the same scope added. Fails where an observation is written on a connection of its own, which would wait for
// the lock the scope holds and then fail, or is kept outside the scope.
#[test]
fn observations_written_in_a_scope_wait_for_no_lock_and_are_kept_with_it() {
    let (db, mut store, _, _) = two_works();
    store.open_scope().expect("the scope opens");
    let (item, _) = store
        .add(
            &first("the item that takes it in", "2", &[]),
            "judged",
            Time(START + 2),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added in the scope");
    let number = (store.add_observation(&observation("Seen in passing."), Time(START + 3)))
        .expect("the observation is added in the scope");
    let changes = [
        (number, ObservationChange::Titled("Seen".to_string())),
        (number, ObservationChange::TakenIn(item)),
    ];
    assert_eq!(
        store.change_observations("The new item takes it in.", &changes, Time(START + 4)),
        Ok(Ok(vec![true, true]))
    );
    assert_eq!(
        kept(&db.path),
        Vec::new(),
        "another connection sees the observation before the scope commits"
    );
    store.commit_scope().expect("the scope commits");
    let all = kept(&db.path);
    assert_eq!(
        (all.iter())
            .map(|o| (o.number, o.title.as_deref(), o.taken_in_by))
            .collect::<Vec<_>>(),
        [(number, Some("Seen"), Some(item))]
    );
}

// A scope opened within another is part of it: rolled back, it undoes its own writes alone; committed, its writes go
// with the scope around it, kept when that one commits and undone when it is rolled back. Fails where the inner scope's
// rollback undoes the outer one's writes, or its commit keeps its writes in the file before the outer one commits.
#[test]
fn a_scope_within_another_is_rolled_back_alone_and_commits_into_the_one_around_it() {
    let (db, mut store, one, two) = two_works();
    let (called, requested) = (called(), requested());
    let (one_before, two_before) = (store.load(one), store.load(two));
    let before = dump(&db.path);
    store.open_scope().expect("the outer scope opens");
    store
        .save(one, &called)
        .expect("the first work is saved in the outer scope");
    store.open_scope().expect("the inner scope opens");
    store
        .save(two, &requested)
        .expect("the second work is saved in the inner scope");
    store.roll_back_scope().expect("the inner scope is rolled back");
    assert_eq!(store.load(two), two_before, "the inner scope's write is kept");
    assert_eq!(store.load(one), Ok(called.clone()), "the outer scope's write is undone");
    // Committed, the inner scope's write is the outer one's, which is then rolled back.
    store.open_scope().expect("the inner scope opens again");
    store
        .save(two, &requested)
        .expect("the second work is saved in the inner scope");
    store.commit_scope().expect("the inner scope commits");
    assert_eq!(store.load(two), Ok(requested.clone()));
    assert_eq!(
        dump(&db.path),
        before,
        "the inner scope's commit kept its write in the file"
    );
    store.roll_back_scope().expect("the outer scope is rolled back");
    assert_eq!((store.load(one), store.load(two)), (one_before, two_before));
    assert_eq!(dump(&db.path), before);
    // Committed into an outer scope that commits, both writes are kept.
    store.open_scope().expect("the outer scope opens");
    store.open_scope().expect("the inner scope opens");
    store
        .save(two, &requested)
        .expect("the second work is saved in the inner scope");
    store.commit_scope().expect("the inner scope commits");
    store
        .save(one, &called)
        .expect("the first work is saved in the outer scope");
    store.commit_scope().expect("the outer scope commits");
    let opened = db.open();
    assert_eq!((opened.load(one), opened.load(two)), (Ok(called), Ok(requested)));
}

// A scope is committed or rolled back only while one is open. Fails where closing a scope that is not open is taken as
// done.
#[test]
fn a_scope_is_committed_or_rolled_back_only_while_one_is_open() {
    let mut store = Store::in_memory().expect("the store opens");
    assert_eq!(store.commit_scope(), Err(Fault::Scope(Scoping::NoneOpen)));
    assert_eq!(store.roll_back_scope(), Err(Fault::Scope(Scoping::NoneOpen)));
    store.open_scope().expect("the scope opens");
    store.commit_scope().expect("the scope commits");
    assert_eq!(store.commit_scope(), Err(Fault::Scope(Scoping::NoneOpen)));
    assert_eq!(store.roll_back_scope(), Err(Fault::Scope(Scoping::NoneOpen)));
}

// Outside any scope, before one and after one, each write is kept at once in a transaction of its own: another
// connection sees it as soon as the write returns, and a write that fails keeps nothing. Fails where a scope that was
// closed leaves the store's writes in its transaction.
#[test]
fn a_write_outside_any_scope_is_kept_at_once_and_alone_before_and_after_a_scope() {
    let (db, mut store, one, two) = two_works();
    let (called, requested) = (called(), requested());
    store.save(two, &requested).expect("the second work is saved alone");
    assert_eq!(db.open().load(two), Ok(requested));
    let saved = dump(&db.path);
    assert!(
        matches!(store.save(two, &Work::default()), Err(Fault::Diverged { .. })),
        "a work that lacks what the store holds is saved"
    );
    assert_eq!(dump(&db.path), saved, "a write that failed kept something");
    store.open_scope().expect("the scope opens");
    store.roll_back_scope().expect("the scope is rolled back");
    store.save(one, &called).expect("the first work is saved alone");
    assert_eq!(db.open().load(one), Ok(called));
}
