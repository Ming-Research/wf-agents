//! The tests of what only the inside of the crate shows: how the statements the store keeps in its connection are run,
//! and what a scope of writes does when the database ends its transaction by itself.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::Connection;

use decide::{Done, Finished, HaltId, Halted, Outsider, Returned, Round, RunId, Seq, Started, Write, Written};
use work::{Ask, Back, Given, Halt, Moment, Spent, Time, Work};

use crate::{BatchOutcome, Dependents, Fault, First, ItemNumber, Scoping, Storage, Store, WorkNumber};

type CaptureObserver = Box<dyn FnOnce(&Path)>;

thread_local! {
    static CAPTURE_OBSERVER: RefCell<Option<CaptureObserver>> = const { RefCell::new(None) };
    static BACKUP_OBSERVER: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    /// How often SQLite compiled again, at a run, a statement the store keeps ([`crate::cached`]), on this thread.
    pub(crate) static RECOMPILED: Cell<i32> = const { Cell::new(0) };
    /// Each statement the store took out of those it keeps ([`crate::cached`]), on this thread, in the order taken.
    pub(crate) static TAKEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The steps SQLite's machine ran for the reads the store keeps ([`crate::cached`]), each read's counted as it is
    /// taken out again after it ran, on this thread: they grow with the rows a read visits.
    pub(crate) static READ_STEPS: Cell<i64> = const { Cell::new(0) };
    /// How often the text of a table's query was built for a read of the store, on this thread.
    pub(crate) static BUILT: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn observe_store_capture(destination: &Path) {
    if let Some(observe) = CAPTURE_OBSERVER.take() {
        observe(destination);
    }
}

pub(super) fn observe_store_backup() {
    if let Some(observe) = BACKUP_OBSERVER.take() {
        observe();
    }
}

#[test]
fn a_work_committed_after_the_migration_record_is_read_stays_out_of_the_scratch_copy() {
    let directory = tempfile::tempdir().expect("a directory for the database");
    let path = directory.path().join("store.sqlite");
    let writer = Connection::open(&path).expect("a writer");
    let migrations = crate::known();
    let missing = migrations
        .iter()
        .find(|migration| migration.name.starts_with("202612160509-"))
        .expect("the migration that adds slot notices")
        .name;
    let tx = writer.unchecked_transaction().expect("the fixture transaction starts");
    tx.execute_batch(crate::SCHEMA).expect("the current schema is made");
    // This migration only adds an empty table. Leave out the table and its name so one migration remains to run.
    tx.execute_batch("DROP TABLE slot_notices;")
        .expect("the table is removed");
    for migration in migrations.iter().filter(|migration| migration.name != missing) {
        tx.execute("INSERT INTO migrations (name) VALUES (?1)", [migration.name])
            .expect("the migration is recorded");
    }
    tx.commit().expect("the older schema is committed");
    let mode: String = writer
        .pragma_update_and_check(None, "journal_mode", "wal", |row| row.get(0))
        .expect("the live store keeps a WAL");
    assert_eq!(mode, "wal");
    writer
        .pragma_update(None, "wal_autocheckpoint", 0)
        .expect("the WAL is kept during the read");
    writer
        .execute_batch(
            "BEGIN; INSERT INTO items (number, title, added) VALUES (1, 'first', 1);
         INSERT INTO works (number, item, flow, added) VALUES (1, 1, 'judged', 1); COMMIT;",
        )
        .expect("the first work is committed");
    let first = crate::WorkHead {
        number: WorkNumber(1),
        item: ItemNumber(1),
        flow: "judged".to_string(),
        added: Time(1),
    };
    assert_eq!(crate::items::works(&writer), Ok(vec![first.clone()]));
    let second = crate::WorkHead {
        number: WorkNumber(2),
        item: ItemNumber(2),
        flow: "other".to_string(),
        added: Time(2),
    };

    let committed_files = std::rc::Rc::new(RefCell::new(None));
    let observed = committed_files.clone();
    let source = path.clone();
    let wal = path.with_extension("sqlite-wal");
    BACKUP_OBSERVER.with_borrow_mut(|slot| {
        *slot = Some(Box::new(move || {
            let other = Connection::open(&source).expect("another writer opens the live store");
            other
                .busy_timeout(std::time::Duration::ZERO)
                .expect("the writer will not wait");
            other
                .execute_batch(
                    "BEGIN; INSERT INTO items (number, title, added) VALUES (2, 'second', 2);
                 INSERT INTO works (number, item, flow, added) VALUES (2, 2, 'other', 2); COMMIT;",
                )
                .expect("the second work is committed before the backup starts");
            *observed.borrow_mut() = Some((
                std::fs::read(&source).expect("the main file is read"),
                std::fs::read(source.with_extension("sqlite-wal")).expect("the committed WAL is read"),
            ));
        }));
    });
    let scratch = tempfile::tempdir().expect("a directory for the read");
    let works = Store::read_works(&path, scratch.path());
    let (main, log) = committed_files.take().expect("the write ran before the backup");
    assert_eq!(works, Ok(vec![first.clone()]));
    assert_eq!(crate::items::works(&writer), Ok(vec![first, second]));
    assert!(std::fs::read(&path).expect("the main file is read") == main);
    assert!(std::fs::read(&wal).expect("the WAL is read") == log);
    assert_eq!(std::fs::read_dir(scratch.path()).expect("scratch is listed").count(), 0);
    assert!(!crate::before_migration::dir(&path).exists());
}

#[test]
fn the_reader_locks_the_original_at_its_first_query() {
    let directory = tempfile::tempdir().expect("a directory for the database");
    let path = directory.path().join("store.sqlite");
    let writer = Connection::open(&path).expect("a writer");
    writer
        .execute_batch("CREATE TABLE item (number INTEGER); INSERT INTO item VALUES (1);")
        .expect("one row is committed");
    let reader = crate::guarded::reader(&path).expect("a reader");
    reader.busy_timeout(std::time::Duration::ZERO).expect("no waiting");
    writer
        .execute_batch("BEGIN EXCLUSIVE")
        .expect("the writer locks the file");
    assert!(!path.with_extension("sqlite-journal").exists());
    let read = || reader.query_row("SELECT number FROM item", [], |row| row.get::<_, i64>(0));
    assert_eq!(
        read().err().and_then(|error| error.sqlite_error_code()),
        Some(rusqlite::ErrorCode::DatabaseBusy)
    );
    writer.execute_batch("ROLLBACK").expect("the writer releases its lock");
    assert_eq!(read(), Ok(1));
}

#[test]
fn a_guarded_rollback_reader_prevents_the_writer_from_spilling_pages() {
    let directory = tempfile::tempdir().expect("a directory for the database");
    let path = directory.path().join("store.sqlite");
    let writer = Connection::open(&path).expect("a writer");
    writer.busy_timeout(std::time::Duration::ZERO).expect("no waiting");
    writer
        .execute_batch("CREATE TABLE item (number INTEGER); INSERT INTO item VALUES (1);")
        .expect("one row is committed");
    let reader = crate::guarded::reader(&path).expect("a reader");
    let snapshot = reader.unchecked_transaction().expect("a read transaction");
    let read = || snapshot.query_row("SELECT sum(number) FROM item", [], |row| row.get::<_, i64>(0));
    assert_eq!(read(), Ok(1));
    let tx = writer.unchecked_transaction().expect("a write transaction");
    tx.execute("INSERT INTO item VALUES (2)", [])
        .expect("a second row is written");
    assert_eq!(
        tx.cache_flush().err().and_then(|error| error.sqlite_error_code()),
        Some(rusqlite::ErrorCode::DatabaseBusy)
    );
    assert_eq!(read(), Ok(1));
    snapshot.commit().expect("the reader releases its lock");
    tx.cache_flush().expect("the writer can now flush");
    tx.rollback().expect("the write rolls back");
}

#[test]
fn a_wal_that_appears_during_a_private_read_invalidates_the_image() {
    let directory = tempfile::tempdir().expect("a directory for the database");
    let path = directory.path().join("store.sqlite");
    drop(Store::open(&path).expect("the store is made"));
    let wal = path.with_extension("sqlite-wal");
    assert!(!wal.exists());
    let state = std::rc::Rc::new(RefCell::new(None));
    let observed = state.clone();
    let source = path.clone();
    CAPTURE_OBSERVER.with_borrow_mut(|slot| {
        *slot = Some(Box::new(move |_| {
            let write = || -> rusqlite::Result<(i64, bool)> {
                let writer = Connection::open(&source)?;
                writer.busy_timeout(std::time::Duration::ZERO)?;
                writer.execute("INSERT INTO migrations (name) VALUES ('209912312359-later.sql')", [])?;
                let busy = writer.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
                drop(writer);
                Ok((busy, wal.exists()))
            };
            *observed.borrow_mut() = Some(write());
        }));
    });
    let scratch = tempfile::tempdir().expect("a directory for the read");
    let fault = Store::read_works(&path, scratch.path()).err();
    assert_eq!(*state.borrow(), Some(Ok((0, true))));
    assert!(matches!(fault, Some(Fault::Database(words)) if words.ends_with("the WAL changed during capture")));
    assert_eq!(std::fs::read_dir(scratch.path()).expect("scratch is listed").count(), 0);
    assert_eq!(
        Store::read_works(&path, scratch.path()).err(),
        Some(Fault::UnknownMigrations(vec!["209912312359-later.sql".into()]))
    );
}

#[test]
fn a_failed_wal_capture_cleans_up_and_leaves_the_next_read_free_to_open() {
    let directory = tempfile::tempdir().expect("a directory for the database");
    let path = directory.path().join("store.sqlite");
    let writer = Connection::open(&path).expect("a writer");
    writer
        .execute_batch("PRAGMA journal_mode = wal; PRAGMA wal_autocheckpoint = 0;")
        .expect("a WAL is enabled");
    writer
        .set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .expect("the writer will leave the log when it closes");
    writer
        .execute_batch("CREATE TABLE schema_version (version INTEGER); INSERT INTO schema_version VALUES (1);")
        .expect("the old migration record is committed");
    drop(writer);
    let source = directory.path().join("lone.sqlite");
    std::fs::copy(&path, &source).expect("copy the closed database");
    std::fs::copy(path.with_extension("sqlite-wal"), source.with_extension("sqlite-wal")).expect("copy the closed WAL");
    let captured_directory = std::rc::Rc::new(RefCell::new(None));
    let observed = captured_directory.clone();
    CAPTURE_OBSERVER.with_borrow_mut(|slot| {
        *slot = Some(Box::new(move |main| {
            let result = std::fs::create_dir(main.with_extension("sqlite-wal"));
            *observed.borrow_mut() = Some((main.parent().expect("a capture directory").to_path_buf(), result));
        }));
    });
    let scratch = tempfile::tempdir().expect("a directory for the read");
    assert!(matches!(
        Store::read_works(&source, scratch.path()),
        Err(Fault::Database(_))
    ));
    let (place, result) = captured_directory.take().expect("the first capture was observed");
    result.expect("the WAL destination is blocked");
    assert!(!place.exists(), "the failed capture is removed");
    assert!(!source.with_extension("sqlite-shm").exists());
    assert_eq!(std::fs::read_dir(scratch.path()).expect("scratch is listed").count(), 0);
    assert_eq!(
        Store::read_works(&source, scratch.path()).err(),
        Some(Fault::NoMigrationRecord)
    );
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

// A load, a part by places and a save, once each, build the text of the queries they ask; the same calls again build
// none: the text of each table's query is built at its first use and kept, not at each call. Fails where a read builds
// the text of a query anew at each call. Milliseconds, in memory.
#[test]
fn the_text_of_a_tables_query_is_built_once_and_not_at_each_call() {
    let mut store = Store::in_memory().expect("the store opens");
    let (_, work) = (store.add(&item("one"), "a flow", Time(1), &Work::default(), Dependents::default()))
        .expect("the item is added");
    let calls = |store: &mut Store| {
        store.load(work).expect("the work loads");
        store.part(work, Seq(1), Seq(10)).expect("the part is read");
        store.save(work, &Work::default()).expect("the work is saved");
    };
    calls(&mut store);
    let first = BUILT.with(Cell::get);
    for _ in 0..5 {
        calls(&mut store);
    }
    assert_eq!(
        BUILT.with(Cell::get) - first,
        0,
        "the texts built by five more rounds of a load, a part and a save"
    );
}

/// What SQLite plans for a query of the store: each step of the plan, in words, and whether it is a step of a subquery.
fn plan(store: &Store, query: &str) -> Vec<(String, bool)> {
    let mut asked = (store.db.prepare(&format!("EXPLAIN QUERY PLAN {query}"))).expect("the plan is asked for");
    // The plan is asked for with no value bound to the query's parameters: the store holds it to one plan whatever is
    // bound.
    let mut rows = asked.raw_query();
    let mut steps: Vec<(i64, i64, String)> = Vec::new();
    while let Some(row) = rows.next().expect("the plan is read") {
        let (id, parent) = (row.get(0).expect("its id"), row.get(1).expect("its parent"));
        steps.push((id, parent, row.get(3).expect("its words")));
    }
    let within = |mut parent: i64| {
        while let Some((_, up, words)) = steps.iter().find(|(id, ..)| *id == parent) {
            if words.contains("SUBQUERY") {
                return true;
            }
            parent = *up;
        }
        false
    };
    (steps.iter())
        .map(|(_, parent, words)| (words.clone(), within(*parent)))
        .collect()
}

/// The reads the store took out, of the statements taken since [`TAKEN`] was last cleared.
fn reads_taken() -> Vec<String> {
    TAKEN.with(|taken| {
        let taken = taken.borrow();
        let reads = (taken.iter()).filter(|sql| sql.starts_with("SELECT"));
        reads.cloned().collect()
    })
}

// What a save reads of what the store holds of a work is where each of its tables ends: each read searches an index
// for the latest row of a table, or for the rows that belong to it, by more than the work, and none reads a table
// through or sorts the rows of the work. A subquery finds the latest row as the first of an index that orders the
// work's rows, which its plan does not show: the count of rows a save reads holds that (the test below). A read may
// sort the rows of one entry, as the tests of one timed run. The work saved holds nothing, so that every read is made
// and nothing is written. Fails where a read of the save scans a table, sorts the work's rows, or searches the rows of
// the work alone, as the reading of the whole work at each save did, or where an index a read needs is missing.
// Milliseconds, in memory.
#[test]
fn a_save_reads_where_each_table_of_the_work_ends_by_a_search_of_an_index() {
    let mut store = Store::in_memory().expect("the store opens");
    let (_, work) = (store.add(&item("one"), "a flow", Time(1), &Work::default(), Dependents::default()))
        .expect("the item is added");
    TAKEN.with(|taken| taken.borrow_mut().clear());
    store.save(work, &Work::default()).expect("the work is saved");
    let reads = reads_taken();
    assert!(reads.len() > 50, "where each table ends is read: {reads:?}");
    for sql in &reads {
        let steps = plan(&store, sql);
        let searched = |(step, _): &(String, bool)| {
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
        let whole =
            |(step, within): &(String, bool)| !within && (step.ends_with("(work=?)") || step.ends_with("(item=?)"));
        assert!(
            !steps.iter().any(whole),
            "{sql} searches more than the rows of the work: {steps:?}"
        );
    }
}

/// A work of one run that made this many calls, each with its result, and beside each a version of a block written
/// from outside: five entries for each call, in lists by place (the halts, the writes), in maps by key (what each call
/// is, its result) and in the contents.
fn grown(calls: u64) -> Work {
    let mut work = Work::default();
    work.moments.push(Moment {
        from: Seq(1),
        at: Time(1),
        launch: None,
        applied: None,
    });
    work.records.push_started(Started {
        run: RunId(1),
        cell: "write".into(),
        at: Seq(1),
        because: Vec::new(),
        basis: BTreeMap::new(),
    });
    for n in 0..calls {
        call(&mut work, n);
    }
    work
}

/// Adds the work's call numbered `n`, from nought, with its result, and a version of a block written beside it.
fn call(work: &mut Work, n: u64) {
    let (at, halt) = (2 + 2 * n, HaltId(n + 1));
    work.records.push_halted(Halted {
        halt,
        run: RunId(1),
        on: None,
        at: Seq(at),
    });
    let input = format!("the call {n}");
    let name = "search".to_string();
    work.halts.insert(halt, Halt::Asked(Ask::Tool { name, input }));
    work.results.insert(halt, format!("the result of {n}").into());
    work.records.push_written(Written {
        block: "request".into(),
        by: Outsider::Person,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        exchange: None,
        at: Seq(at + 1),
    });
    work.contents
        .insert(("request".into(), Seq(at + 1)), format!("the request, {n}").into());
}

/// The steps SQLite ran for the reads, run since each was last taken out: each is taken out, which counts them.
fn steps_of(store: &Store, reads: &[String]) -> i64 {
    let before = READ_STEPS.with(Cell::get);
    for sql in reads {
        crate::cached(&store.db, sql).expect("the read is kept");
    }
    READ_STEPS.with(Cell::get) - before
}

/// The steps SQLite ran for the reads a save makes of what the store holds of a work of this many calls, saving its
/// next call.
fn steps_of_a_save(calls: u64) -> i64 {
    let mut store = Store::in_memory().expect("the store opens");
    let added = store.add(
        &item("grown"),
        "a flow",
        Time(1),
        &Work::default(),
        Dependents::default(),
    );
    let (_, number): (_, WorkNumber) = added.expect("the item is added");
    let mut work = grown(calls);
    store.save(number, &work).expect("the work is saved");
    // Saved again, the work makes the reads of a save and writes nothing; what they ran is then counted and set aside.
    TAKEN.with(|taken| taken.borrow_mut().clear());
    store.save(number, &work).expect("the work is saved again");
    let reads = reads_taken();
    steps_of(&store, &reads);
    call(&mut work, calls);
    store.save(number, &work).expect("the next call is saved");
    let steps = steps_of(&store, &reads);
    assert_eq!(store.load(number), Ok(work), "the next call is kept");
    steps
}

// Saving the next call of a work reads as many rows of the store for a work of 10 entries as for one of 10,000: what a
// save reads does not grow with the work's history (principle what-grows-is-read-in-bounded-parts). The rows are
// counted as the steps SQLite's machine ran for the save's reads, which grow with each row a read visits. Fails where a
// read of the save visits rows of the work before where its table ends, as the reading of the whole work at each save
// did. About a tenth of a second, in memory: the larger work is saved first whole.
#[test]
fn saving_the_next_call_reads_as_much_of_a_work_of_ten_thousand_entries_as_of_one_of_ten() {
    let (few, many) = (steps_of_a_save(2), steps_of_a_save(2_000));
    assert!(few > 0, "the reads of a save are counted");
    assert_eq!(
        few, many,
        "the steps of a save's reads of a work of 10 entries and of one of 10,000"
    );
}

// What a read of a part of a work by places reads of what the store holds of it is at those places: each read
// searches an index, by the work and a place, or by what a run or a call is kept by, and none visits the rows of the
// work alone. Fails where a read of a part scans a table or the rows of the work, or where an index it needs is missing.
// Milliseconds, in memory.
#[test]
fn a_part_by_places_reads_by_a_search_of_an_index() {
    let mut store = Store::in_memory().expect("the store opens");
    let (_, work) = (store.add(&item("one"), "a flow", Time(1), &Work::default(), Dependents::default()))
        .expect("the item is added");
    TAKEN.with(|taken| taken.borrow_mut().clear());
    store.part(work, Seq(1), Seq(10)).expect("the part is read");
    let reads = reads_taken();
    assert!(reads.len() > 50, "every table is read: {reads:?}");
    for sql in &reads {
        let steps = plan(&store, sql);
        let searched = |(step, _): &(String, bool)| {
            step.starts_with("SEARCH ")
                || step.contains("LIST SUBQUERY")
                // The runs of the rounds that began, and of those that ended, at the places, put together.
                || step == "MERGE (UNION)"
                || step == "LEFT"
                || step == "RIGHT"
                // A sort of the rows after the first terms of the order, which the index gives: those of one entry.
                || step.starts_with("USE TEMP B-TREE FOR LAST")
                || step.starts_with("USE TEMP B-TREE FOR RIGHT PART")
                || step.starts_with("USE TEMP B-TREE FOR ORDER BY")
        };
        assert!(steps.iter().all(searched), "{sql} searches an index alone: {steps:?}");
        // A part reads no step whole, not even within a subquery: each runs on the rows at the places alone.
        let whole = |(step, _): &(String, bool)| step.ends_with("(work=?)") || step.ends_with("(item=?)");
        assert!(
            !steps.iter().any(whole),
            "{sql} searches more than the rows at the places: {steps:?}"
        );
    }
}

/// A work of this many runs, one after another, each with an entry of every list a run fills: its start and its basis,
/// its round and what the round was given, a call the round made, what the call is and its result, the round's end,
/// what came back of it and what it took, and the run's finish, which writes a version of a block.
fn runs(count: u64) -> Work {
    let mut work = Work::default();
    work.moments.push(Moment {
        from: Seq(1),
        at: Time(1),
        launch: None,
        applied: None,
    });
    for k in 0..count {
        let (run, halt, at) = (RunId(k + 1), HaltId(k + 1), 1 + 6 * k);
        work.records.push_started(Started {
            run,
            cell: "write".into(),
            at: Seq(at),
            because: Vec::new(),
            basis: BTreeMap::from([("request".into(), None)]),
        });
        work.records.push_rounds(Round { run, at: Seq(at + 1) });
        work.given.insert((run, 1), Given::Task);
        work.records.push_halted(Halted {
            halt,
            run,
            on: None,
            at: Seq(at + 2),
        });
        let (name, input) = ("search".to_string(), format!("the call {k}"));
        work.halts.insert(halt, Halt::Asked(Ask::Tool { name, input }));
        work.records.push_done(Done { halt, at: Seq(at + 3) });
        work.results.insert(halt, format!("the result of {k}").into());
        work.records.push_returned(Returned {
            run,
            at: Seq(at + 4),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        work.back.insert((run, 1), Back::HandedIn(Vec::new()).into());
        work.spent.insert((run, 1), Spent::NOTHING);
        work.records.push_finished(Finished {
            run,
            at: Seq(at + 5),
            writes: vec![Write {
                block: "text".into(),
                meaning_unchanged: false,
                value: None,
                empty: false,
            }],
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        });
        work.contents
            .insert(("text".into(), Seq(at + 5)), format!("the text of {k}").into());
    }
    work
}

/// The steps SQLite ran for the reads of a part of a work of this many runs ([`runs`]): the part of the places of its
/// last four runs, read once to set its reads aside and once more to count them.
fn steps_of_a_part(count: u64) -> i64 {
    let mut store = Store::in_memory().expect("the store opens");
    let added = store.add(
        &item("grown"),
        "a flow",
        Time(1),
        &Work::default(),
        Dependents::default(),
    );
    let (_, number): (_, WorkNumber) = added.expect("the item is added");
    let work = runs(count);
    store.save(number, &work).expect("the work is saved");
    let (from, to) = (Seq(1 + 6 * (count - 4)), Seq(1 + 6 * count));
    TAKEN.with(|taken| taken.borrow_mut().clear());
    store.part(number, from, to).expect("the part is read");
    let reads = reads_taken();
    steps_of(&store, &reads);
    let part = store.part(number, from, to).expect("the part is read again");
    let r = &part.records;
    assert_eq!(
        (
            r.started.len(),
            r.finished.len(),
            part.given.len(),
            part.back.len(),
            part.results.len()
        ),
        (4, 4, 4, 4, 4),
        "the last four runs, each whole"
    );
    steps_of(&store, &reads)
}

// Reading a part of a work by places reads as many rows of the store for a work of 10 runs as for one of 300, each
// with an entry of every list a run fills: what a part reads grows with the places asked for, not with the work. The
// rows are counted as the steps SQLite's machine ran for the part's reads. Fails where a read of a part, or a subquery
// of one, visits rows of the work outside its places. A tenth of a second, in memory: the larger work is saved first
// whole.
#[test]
fn a_part_reads_as_much_of_a_work_of_three_hundred_runs_as_of_one_of_ten() {
    let (few, many) = (steps_of_a_part(10), steps_of_a_part(300));
    assert!(few > 0, "the reads of a part are counted");
    assert_eq!(
        few, many,
        "the steps of a part's reads of a work of 10 runs and of one of 300"
    );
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

// What came of each batch of the tool `act` reads back by the call that asked for it: whether it was made, and the
// number each add gave its item, in the order of the adds, only that call's; a batch refused was made not, and added
// nothing; a call the store kept nothing of, as one answered before it kept these, reads none, and so the page can tell
// it from one refused. The reads search the tables' primary keys, which order the adds, and sort nothing (no step of
// their plans but the search). A call kept already is refused, as what came of its batch was kept with it. Fails where
// the adds come back out of order or mixed with another call's, a batch refused reads as made or as none, where a read
// scans or sorts, or where a call's batch is kept twice. Milliseconds, in memory.
#[test]
fn what_came_of_each_batch_reads_back_by_its_call_whether_made_and_its_adds_in_order_through_the_primary_keys() {
    let mut store = Store::in_memory().expect("the store opens");
    let (_, work) =
        (store.add(&item("the root"), "a flow", Time(1), &grown(4), Dependents::default())).expect("the root is added");
    let mut added = Vec::new();
    for title in ["first", "second", "third"] {
        let (item, _) = (store.add(&item(title), "a flow", Time(2), &Work::default(), Dependents::default()))
            .expect("an item is added");
        added.push(item);
    }
    let made = |adds: Vec<ItemNumber>| BatchOutcome { made: true, adds };
    store
        .keep_batch_outcome(work, HaltId(1), &made(vec![added[2], added[0]]))
        .expect("the first call's batch is kept");
    store
        .keep_batch_outcome(work, HaltId(2), &made(vec![added[1]]))
        .expect("the second call's batch is kept");
    let refused = BatchOutcome {
        made: false,
        adds: Vec::new(),
    };
    store
        .keep_batch_outcome(work, HaltId(3), &refused)
        .expect("the third call's refusal is kept");
    let read = (store.batch_outcomes(work, &[HaltId(1), HaltId(2), HaltId(3), HaltId(4)])).expect("they read");
    assert_eq!(
        read,
        BTreeMap::from([
            (HaltId(1), made(vec![added[2], added[0]])),
            (HaltId(2), made(vec![added[1]])),
            (HaltId(3), refused.clone()),
        ]),
        "a call the store kept nothing of reads none"
    );
    assert!(
        store
            .keep_batch_outcome(work, HaltId(2), &made(vec![added[1]]))
            .is_err(),
        "a call's batch is kept twice"
    );
    // A table whose primary key is of several columns keeps it as an index of its own, which SQLite names.
    for (query, table) in [(crate::BATCH_MADE, "act_batches"), (crate::BATCH_ADDS, "act_adds")] {
        let steps = plan(&store, query);
        assert!(
            steps
                .iter()
                .all(|(step, _)| step.starts_with(&format!("SEARCH {table} USING "))),
            "{steps:?}"
        );
    }
}

// The copy taken before a migration is named for the migrations done to what it holds. A second process that read the
// count before another migrated the database keeps no copy under the old count, which would push a true old copy out of
// those kept. No other test migrates a database between the read of the count and the copy.
#[test]
fn a_copy_taken_after_another_process_migrated_is_not_named_for_the_count_read_before() {
    let directory = tempfile::tempdir().expect("a directory for the database");
    let path = directory.path().join("store.sqlite");
    let known = crate::migrate::known();
    let first = Connection::open(&path).expect("the first process opens");
    // Waiting for the disk after each statement of the schema would be most of the test's time.
    first.execute_batch("PRAGMA synchronous = OFF").expect("set");
    crate::migrate::bring(&first, &known, None).expect("the database");
    let done = crate::migrate::done_count(&first)
        .expect("the record is read")
        .expect("migrations were done");
    // The count the first process read before the second did the last migration.
    crate::before_migration::copy(&first, done - 1).expect("the first process goes on");
    let dir = crate::before_migration::dir(&path);
    let copies = crate::before_migration::copies(&dir).expect("the copies are listed");
    assert_eq!(copies, Vec::<std::path::PathBuf>::new());
}
