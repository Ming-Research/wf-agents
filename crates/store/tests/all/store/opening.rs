//! Opening a database: a new one is made with the schema, one made before is opened with what it holds, one that lacks
//! migrations the program has is copied whole and then migrated, and one that holds a migration the program does not
//! have, or tables and no record of any, is refused.

use store::{Fault, ItemNumber, OnRestart, SCHEMA, StopAct, StopRecord, before_migration};

use super::*;

/// The tables the schema makes, as it names them.
fn schema_tables() -> BTreeSet<String> {
    (SCHEMA.lines())
        .filter_map(|line| line.strip_prefix("CREATE TABLE "))
        .map(|rest| rest.split_whitespace().next().expect("a name").to_string())
        .collect()
}

#[test]
fn a_new_file_is_made_with_the_schema_a_record_of_every_migration_and_a_write_ahead_log() {
    let db = Db::new();
    let store = db.open();
    assert_eq!(store.items(), Ok(vec![]));
    assert_eq!(store.works(), Ok(vec![]));
    let tables: BTreeSet<String> = dump(&db.path).into_keys().collect();
    assert_eq!(tables, schema_tables());
    assert_eq!(done(&db.path), all_migrations());
    let file = Connection::open(&db.path).expect("the database opens");
    let mode: String = (file.query_row("PRAGMA journal_mode", [], |row| row.get(0))).expect("a journal mode");
    assert_eq!(mode, "wal");
}

#[test]
fn a_read_only_check_preserves_the_wal_beside_an_empty_main_file() {
    let db = Db::new();
    let writer = Connection::open(&db.path).expect("the database opens");
    writer
        .set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .expect("the WAL is kept on close");
    writer
        .execute_batch("PRAGMA journal_mode = wal; CREATE TABLE kept (number INTEGER); INSERT INTO kept VALUES (1);")
        .expect("a record is committed to the WAL");
    drop(writer);
    let log = std::fs::read(db.path.with_extension("db-wal")).expect("SQLite left a WAL");
    assert!(!log.is_empty());

    // An incomplete restore left the log beside an empty main file. A check must leave the pair as it found it.
    let target = Db::new();
    let wal = target.path.with_extension("db-wal");
    std::fs::write(&target.path, []).expect("an empty main file is made");
    std::fs::write(&wal, &log).expect("the WAL is put beside it");
    let scratch = TempDir::new().expect("a directory for the check");
    assert!(Store::read_accounts(&target.path, scratch.path()).is_err());
    assert_eq!(std::fs::metadata(&target.path).expect("the main file remains").len(), 0);
    let left = std::fs::read(&wal).expect("the check leaves the WAL in place");
    assert!(left == log, "the check leaves the WAL bytes unchanged");
    assert!(!target.path.with_extension("db-shm").exists());
    assert_eq!(std::fs::read_dir(scratch.path()).expect("scratch is listed").count(), 0);
}

#[test]
fn the_named_migration_record_is_used_when_a_numbered_table_remains() {
    let db = Db::new();
    drop(db.open());
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute_batch(
        "CREATE TABLE schema_version (version INTEGER PRIMARY KEY); INSERT INTO schema_version VALUES (-1);",
    )
    .expect("an obsolete number is kept alongside the current names");
    drop(file);

    let scratch = TempDir::new().expect("a directory for the check");
    assert_eq!(Store::read_works(&db.path, scratch.path()), Ok(vec![]));
    drop(db.open());
    assert_eq!(done(&db.path), all_migrations());
    assert!(!before_migration::dir(&db.path).exists());
}

#[test]
fn a_file_made_before_is_opened_with_what_it_holds() {
    let mut d = Driver::new();
    history(&mut d);
    let db = Db::new();
    {
        let mut store = db.open();
        let work = first_work(&mut store);
        store
            .add(
                &first("second", "2", &[ItemNumber(1)]),
                "judged",
                Time(START + 1),
                &Work::default(),
                Dependents::default(),
            )
            .expect("the item is added");
        store.save(work, &d.work).expect("the work is saved");
    }
    let before = dump(&db.path);
    let store = db.open();
    assert_eq!(dump(&db.path), before, "opening changed the database");
    assert_eq!(store.items().expect("the items").len(), 2);
    assert_eq!(store.works().expect("the works").len(), 2);
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work));
}

/// Opening `path` is refused with this fault, and the file is as it was and no copy of it was taken.
fn refused_and_left_as_it_was(db: &Db, fault: Fault) {
    let before = dump(&db.path);
    assert_eq!(Store::open(&db.path).err(), Some(fault));
    assert_eq!(dump(&db.path), before);
    assert!(
        before_migration::copies(&before_migration::dir(&db.path))
            .expect("the copies are listed")
            .is_empty()
    );
}

fn first_schema_with_old_migration_number(file: &Connection) {
    first_schema_in(file);
    file.execute_batch(
        "DROP TABLE migrations; CREATE TABLE schema_version (version INTEGER PRIMARY KEY); \
         INSERT INTO schema_version VALUES (1);",
    )
    .expect("only the old number records the state of the first schema");
}

#[test]
fn a_file_with_only_the_old_migration_number_is_refused_without_changing_it() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("the database opens");
    first_schema_with_old_migration_number(&file);
    drop(file);
    let scratch = TempDir::new().expect("a directory for the read");
    let bytes = std::fs::read(&db.path).expect("the database file is read");
    let read = Store::read_works(&db.path, scratch.path()).err();
    assert_eq!(std::fs::read(&db.path).expect("the database file is read"), bytes);
    assert_eq!(std::fs::read_dir(scratch.path()).expect("scratch is listed").count(), 0);
    let opened = Store::open(&db.path).err();
    assert_eq!(
        (read, opened),
        (Some(Fault::NoMigrationRecord), Some(Fault::NoMigrationRecord))
    );
    assert_eq!(std::fs::read(&db.path).expect("the database file is read"), bytes);
    assert!(!before_migration::dir(&db.path).exists());
}

#[test]
fn refusing_a_file_with_only_the_old_migration_number_leaves_its_pending_wal_in_place() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("the database opens");
    let mode: String = file
        .pragma_update_and_check(None, "journal_mode", "wal", |row| row.get(0))
        .expect("the database switches to a write-ahead log");
    assert_eq!(mode, "wal");
    file.pragma_update(None, "wal_autocheckpoint", 0)
        .expect("automatic checkpoints are turned off");
    file.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .expect("the writer leaves its log when it closes");
    let bytes = std::fs::read(&db.path).expect("the database file is read");
    first_schema_with_old_migration_number(&file);
    drop(file);
    let wal_path = db.path.with_extension("db-wal");
    let wal = std::fs::read(&wal_path).expect("the writer left its log");
    assert!(!wal.is_empty(), "the writer left pending changes");
    assert!(std::fs::read(&db.path).expect("the database file is read") == bytes);

    assert_eq!(Store::open(&db.path).err(), Some(Fault::NoMigrationRecord));
    assert!(
        std::fs::read(&db.path).expect("the database file is read") == bytes,
        "refusing the database checkpointed its WAL into the main file"
    );
    assert!(std::fs::read(&wal_path).expect("the WAL is still there") == wal);
    assert!(!before_migration::dir(&db.path).exists());
}

// A file that holds a name the program does not have is refused whether or not it also lacks a migration the program
// has: in both it is left as it was and no copy is taken, which is what a file to be changed would be given first.
#[test]
fn a_file_that_holds_a_migration_the_program_does_not_have_is_refused() {
    for lacking_the_last in [false, true] {
        let db = Db::new();
        db.open();
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute(
            "INSERT INTO migrations (name) VALUES ('209912312359-from-a-later-program.sql')",
            [],
        )
        .expect("a migration is recorded");
        if lacking_the_last {
            let last = store::migration_names().pop().expect("a migration");
            file.execute("DELETE FROM migrations WHERE name = ?1", [last])
                .expect("the last migration is taken out of the record");
        }
        drop(file);
        refused_and_left_as_it_was(
            &db,
            Fault::UnknownMigrations(vec!["209912312359-from-a-later-program.sql".to_string()]),
        );
    }
}

#[test]
fn a_file_with_tables_and_no_record_of_migrations_is_refused() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute_batch("CREATE TABLE elsewhere (x INTEGER);")
        .expect("the database is made");
    drop(file);
    refused_and_left_as_it_was(&db, Fault::NoMigrationRecord);
    // Nothing was made in it.
    let tables: BTreeSet<String> = dump(&db.path).into_keys().collect();
    assert_eq!(tables, ["elsewhere".to_string()].into());
}

/// The store's first tables with no migration name recorded yet.
const SCHEMA_1: &str = include_str!("schema-1.sql");

/// Runs `make` on the file in one transaction, as the store brings a file to its schema (`Store::start`). Outside a
/// transaction every statement is a transaction of its own that the disk syncs, about a millisecond each, and a file
/// brought by the 104 migrations is some 460 statements: 570 ms there against 64 ms in one transaction, which is the
/// store's own way (`research/slow-growing-tests-measured.md`).
pub(crate) fn in_one_transaction<T>(file: &Connection, make: impl FnOnce(&Connection) -> T) -> T {
    let tx = file.unchecked_transaction().expect("the transaction begins");
    let made = make(&tx);
    tx.commit().expect("the transaction commits");
    made
}

/// Makes a file ready for the first migration.
pub(crate) fn first_schema_in(file: &Connection) {
    in_one_transaction(file, |file| {
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
    });
}

/// Brings a file by the migrations that come before `stop`, or by all it lacks where there is none, in one transaction.
pub(crate) fn bring_in_one_transaction(file: &Connection, stop: Option<&str>) {
    in_one_transaction(file, |file| {
        store::bring(file, &store::known(), stop).expect("the migrations run");
    });
}

/// What a table is made of: its columns, with their types, whether they may be null, their defaults and their places in
/// the keys; its indexes, each by the columns it covers and whether it is unique, a primary key's or one made by a
/// statement, which only is named; and the keys it holds to other tables, with what is done to a row as the one it
/// names changes.
pub(crate) type Shape = (Vec<Vec<String>>, Vec<Vec<String>>, Vec<Vec<String>>);

/// The shape of each table of the database. A migrated file and a new one are told apart by it where they hold the
/// same columns but not the same indexes or keys.
pub(crate) fn shape(path: &Path) -> BTreeMap<String, Shape> {
    let db = Connection::open(path).expect("the database opens");
    let described = "the table is described";
    let mut out = BTreeMap::new();
    for table in dump(path).into_keys() {
        let mut query = db.prepare(&format!("PRAGMA table_info({table})")).expect(described);
        let columns: Vec<Vec<String>> = (query.query_map([], |row| {
            (1..6)
                .map(|i| row.get::<_, Value>(i).map(|v| format!("{v:?}")))
                .collect::<Result<Vec<_>, _>>()
        }))
        .expect(described)
        .collect::<Result<_, _>>()
        .expect(described);
        // An index SQLite makes for a key has a name of its own making, which a table made anew under another name
        // carries over; only an index a statement made is told by its name.
        let mut query = db.prepare(&format!("PRAGMA index_list({table})")).expect(described);
        let listed: Vec<(String, i64, String, i64)> = (query
            .query_map([], |row| Ok((row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))))
        .expect(described)
        .collect::<Result<_, _>>()
        .expect(described);
        let mut indexes = Vec::new();
        for (name, unique, origin, partial) in listed {
            let mut query = db.prepare(&format!("PRAGMA index_info({name:?})")).expect(described);
            let covered: Vec<Option<String>> = (query.query_map([], |row| row.get(2)))
                .expect(described)
                .collect::<Result<_, _>>()
                .expect(described);
            let named = if origin == "c" { name } else { String::new() };
            indexes.push(vec![
                named,
                unique.to_string(),
                origin,
                partial.to_string(),
                format!("{covered:?}"),
            ]);
        }
        indexes.sort();
        let mut query = db
            .prepare(&format!("PRAGMA foreign_key_list({table})"))
            .expect(described);
        let mut keys: Vec<Vec<String>> = (query.query_map([], |row| {
            (2..8)
                .map(|i| row.get::<_, Value>(i).map(|v| format!("{v:?}")))
                .collect::<Result<Vec<_>, _>>()
        }))
        .expect(described)
        .collect::<Result<_, _>>()
        .expect(described);
        keys.sort();
        out.insert(table, (columns, indexes, keys));
    }
    out
}

/// The name of the migration whose name starts with `prefix`, which no other does. A prefix of the minute alone is enough
/// unless two migrations were written in that minute, when the words after it tell them apart.
pub(crate) fn migration(prefix: &str) -> &'static str {
    let found: Vec<&'static str> = (store::migration_names().into_iter())
        .filter(|name| name.starts_with(prefix))
        .collect();
    assert_eq!(found.len(), 1, "the migrations named {prefix}: {found:?}");
    found[0]
}

/// Brings a file from the first schema to just before the named migration.
pub(crate) fn migrate_before(file: &Connection, prefix: &str) {
    bring_in_one_transaction(file, Some(migration(prefix)));
}

/// The names of the migrations a database says were done to it.
pub(crate) fn done(path: &Path) -> Vec<String> {
    let file = Connection::open(path).expect("the database opens");
    let mut query = file
        .prepare("SELECT name FROM migrations ORDER BY name")
        .expect("the migrations done are read");
    let rows = query
        .query_map([], |row| row.get(0))
        .expect("the migrations done are read");
    rows.collect::<Result<_, _>>().expect("the migrations done are read")
}

/// The names of the migrations that come before the one written at this minute: a file as it was before it has done
/// these.
pub(crate) fn done_before(minute: &str) -> Vec<String> {
    let first = migration(minute);
    (store::migration_names().into_iter())
        .filter(|name| *name < first)
        .map(str::to_string)
        .collect()
}

/// The names of every migration there is: a file that is current has done these.
pub(crate) fn all_migrations() -> Vec<String> {
    store::migration_names().into_iter().map(str::to_string).collect()
}

/// A work as one kept before the engine paused works itself: the owner pauses it as it is added, and lets it on; the
/// writer hands in its text and the judge asks the owner a question. Only the engine's pause is let on now, so the
/// pause is taken as the engine's and kept as the owner's, as a work of then keeps it.
fn kept_before() -> Work {
    let mut d = Driver::new();
    d.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    d.wrote("request", Outsider::Person, None);
    d.on(Event::Resumed);
    d.work.records.change_in_place(|r| {
        for pause in r.pauses.iter_mut() {
            pause.by = Pauser::Person;
        }
    });
    d.end(hands_in(&[("text", None)]));
    d.end_recording_a_question(Came::asks(vec![tool("search")]));
    // Its rounds were kept before a round said the context it ended with and how often it was compacted, and its
    // runs before a return said what it dealt with.
    d.work.spent = (d.work.spent.in_order())
        .map(|(round, spent)| {
            let spent = Spent {
                context_tokens: None,
                compactions: 0,
                ..*spent
            };
            (*round, spent)
        })
        .collect();
    d.work.records.change_in_place(|r| {
        for finished in r.finished.iter_mut() {
            finished.dealt_with = None;
        }
    });
    d.work
}

/// A work as a file made before a round kept the line of calls holds it: no return came with a line.
pub(crate) fn before_the_line_of_calls(work: &mut Work) {
    work.records.change_in_place(|r| {
        for returned in r.returned.iter_mut() {
            returned.calls_line = None;
        }
    });
}

/// A work as a file made before a failed round kept its kind, obstacle and stop limit holds it: no return says why.
pub(crate) fn before_a_failed_round_kept_why(work: &mut Work) {
    work.records.change_in_place(|r| {
        for returned in r.returned.iter_mut() {
            returned.failed = None;
        }
    });
}

/// A work as a file made before pauses kept what they wait for holds it: its pauses wait for no item, which no table kept.
pub(crate) fn before_pauses_waited_for_items(work: &mut Work) {
    work.records.change_in_place(|r| {
        for pause in r.pauses.iter_mut() {
            pause.waits_for.clear();
        }
    });
}

/// A work as a file made before the calls the host could not carry out were kept holds it: no call is held until a wait of the engine's, which
/// no table kept. The wait itself is a call like any, and stays.
pub(crate) fn before_held_calls(work: &mut Work) {
    work.records.change_in_place(|r| r.held.clear());
}

/// A work as a file made before it was said where a cost is not known holds it: the cost of every round, keep-warm ping and fork is
/// known, no table saying where it was not.
pub(crate) fn before_unpriced(work: &mut Work) {
    work.spent = (work.spent.in_order())
        .map(|(round, spent)| {
            let mut spent = *spent;
            spent.took.unpriced = false;
            (*round, spent)
        })
        .collect();
    for ping in &mut work.pinged {
        ping.spent.took.unpriced = false;
    }
    for fork in &mut work.forked {
        fork.took.unpriced = false;
    }
}

/// A work as a file made before the slots were kept holds it: no job of a run of the CI says how long it waited for
/// a runner, which no column kept.
pub(crate) fn before_jobs_said_how_long_they_queued(work: &mut Work) {
    for timed in &mut work.timed {
        for job in &mut timed.reading.jobs {
            job.queued_millis = None;
        }
    }
}

/// A work as a file migrated from before its calls were judged holds it: the migration judges only the new requests the
/// limit of calls kept, of which these works have none.
pub(crate) fn before_calls_were_judged(mut work: Work) -> Work {
    work.first_asked.clear();
    before_a_failed_round_kept_why(&mut work);
    work
}

/// A work as a file migrated from before what the owner follows was kept holds it: such a file kept no follow or clear, whatever
/// the history the work was made from has, and the migration follows a work only for a reply the owner had not read,
/// which the flows of these works declare no cell's words block for. Nor did it keep a judgement of its calls
/// ([`before_calls_were_judged`]).
pub(crate) fn before_follows_were_kept(work: Work) -> Work {
    let mut work = before_calls_were_judged(work);
    work.records.change_in_place(|r| {
        r.follows.clear();
        r.clears.clear();
    });
    work
}

/// The rows of a table as a dump gives them, each with the value 0 after its last column, as a column a migration adds
/// with the default 0 gives them: in the order a dump gives rows.
fn with_a_zero_added(rows: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = (rows.iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Integer(0)".to_string());
            row
        })
        .collect();
    rows.sort();
    rows
}

/// The rows of the table of runs of a file made before the readings of main were kept, as the table holds them after: each
/// with the number its run takes, the runs numbered in the order of their works and places, in front, and with no project
/// after its place.
fn with_reading_numbers(mut rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let number = |cell: &str| -> u64 {
        (cell.strip_prefix("Integer(").and_then(|n| n.strip_suffix(')')))
            .and_then(|n| n.parse().ok())
            .expect("a number")
    };
    rows.sort_by_key(|row| (number(&row[0]), number(&row[1])));
    let mut numbered: Vec<Vec<String>> = (rows.into_iter().enumerate())
        .map(|(n, mut row)| {
            row.insert(2, "Null".to_string());
            row.insert(0, format!("Integer({})", n + 1));
            row
        })
        .collect();
    numbered.sort();
    numbered
}

/// The rows of a table as a dump gives them, each with `count` null values after its last column, as columns a migration
/// adds with no default give them.
fn with_nulls_added(rows: Vec<Vec<String>>, count: usize) -> Vec<Vec<String>> {
    (rows.into_iter())
        .map(|mut row| {
            row.extend(std::iter::repeat_n("Null".to_string(), count));
            row
        })
        .collect()
}

/// The rows of a table as a dump gives them, each with an empty text after its last column, as a column a migration adds
/// with the empty text as its default gives them.
fn with_an_empty_text_added(rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    (rows.into_iter())
        .map(|mut row| {
            row.push("Text(\"\")".to_string());
            row
        })
        .collect()
}

/// The work as a file made before the migration written at this minute holds it, and a current file that holds it: the rows a store of this version keeps, each copied into the earlier file in the columns its table has there.
pub(crate) fn kept_in(minute: &str, work: &Work) -> (Db, Db) {
    kept_in_works(minute, &[work])
}

/// As [`kept_in`], of several works, the first of the first item and each after it of an item of its own.
fn kept_in_works(minute: &str, works: &[&Work]) -> (Db, Db) {
    kept_in_flows(minute, works, &[])
}

/// As [`kept_in_works`], with these versions of flows kept first, which the works may have been on.
pub(crate) fn kept_in_flows(minute: &str, works: &[&Work], flows: &[store::KeptFlow]) -> (Db, Db) {
    let new = Db::new();
    {
        let mut store = new.open();
        for flow in flows {
            store.keep_flow(flow).expect("the flow is kept");
        }
        let number = first_work(&mut store);
        store.save(number, works[0]).expect("the work is saved");
        for (i, work) in works.iter().enumerate().skip(1) {
            let (_, number) = store
                .add(
                    &first("another item", "2", &[]),
                    "judged",
                    Time(START + i as u64),
                    &Work::default(),
                    Dependents::default(),
                )
                .expect("the item is added");
            store.save(number, work).expect("the work is saved");
        }
    }
    let old = Db::new();
    {
        let file = Connection::open(&old.path).expect("the database opens");
        // The rows are copied table by table, in no order of what they name.
        file.pragma_update(None, "foreign_keys", "OFF")
            .expect("the foreign keys are let be");
        first_schema_in(&file);
        migrate_before(&file, minute);
        let path = new.path.to_str().expect("the path is text");
        file.execute("ATTACH DATABASE ?1 AS new", [path])
            .expect("the new file is attached");
        // The tables are listed before the copy begins: the listing reads the file by a connection of its own.
        let tables: Vec<String> = dump(&old.path).into_keys().filter(|t| t != "migrations").collect();
        // One transaction for the copy, as the store brings a file in one; `file` is the transaction, which a
        // connection's methods are called on.
        let tx = file.unchecked_transaction().expect("the transaction begins");
        let file = &tx;
        for table in tables {
            // A table a new file no longer has holds no row of it: `owner_read` of the files before what the owner
            // follows was kept is replaced by what that keeps, and a file made with it keeps no reads;
            // `observations_read` and `reported_unlike_usages` are each dropped by a migration, which nothing ever wrote a
            // row to; the tables of the three switches kept before `switches` are replaced by `switches`, which a new file
            // holds no row of either. `called` and `calls` are `halted` and `halts` in a new file, which holds the same
            // rows, `test_names` is `tests_ever_reported`, and `depends` is `depends_when_added`, the name `depends` being
            // a view in a new file.
            let now = match table.as_str() {
                "called" => "halted",
                "calls" => "halts",
                "test_names" => "tests_ever_reported",
                "depends" => "depends_when_added",
                other => other,
            };
            // The rows of the tables that index the observations are made by the triggers of the old file as the rows
            // they are made from are copied, and copied again they would be there twice.
            if matches!(table.as_str(), "current_observations" | "current_observation_tags") {
                continue;
            }
            let kept_in_new: bool = file
                .query_row(
                    "SELECT count(*) > 0 FROM new.sqlite_master WHERE type = 'table' AND name = ?1",
                    [now],
                    |row| row.get(0),
                )
                .expect("the new file's tables are listed");
            if !kept_in_new {
                assert!(
                    [
                        "owner_read",
                        "observations_read",
                        "reported_unlike_usages",
                        "keep_warm",
                        "moving_on",
                        "everything_paused"
                    ]
                    .contains(&table.as_str()),
                    "a new file lacks the table {table}"
                );
                continue;
            }
            let mut query = file
                .prepare(&format!("PRAGMA main.table_info({table})"))
                .expect("the table is described");
            let names: Vec<String> = (query.query_map([], |row| row.get(1)).expect("its columns"))
                .collect::<Result<_, _>>()
                .expect("its columns");
            // The tokens sent and not read from the cache were named `input_tokens` in the tables of a round's, a ping's
            // and a fork's spend before the tokens written to the cache were kept apart. The number of a halt was `call`
            // in the tables of every halt, and the calls to the model a try made `calls`, before a halt was named.
            //
            // The text of an observation a run kept was null in the tables of the observations before the migration that
            // keeps it there (`202612151200`), whose check holds it null: a file before it is given none.
            let from: Vec<&str> = (names.iter())
                .map(|name| match (table.as_str(), name.as_str()) {
                    ("observations", "text") if minute <= "202612151200" => "CASE WHEN work IS NULL THEN text END",
                    ("spent" | "pinged" | "forked", "input_tokens") => "uncached_tokens",
                    ("called" | "calls" | "done" | "held" | "results", "call") => "halt",
                    ("measured", "calls") => "model_calls",
                    _ => name.as_str(),
                })
                .collect();
            // The steps of a run were named by the work and the place of the run before the runs of main, which no work
            // asked for, were kept: a new file names them by the run's number, and each is copied to the work and the place
            // of its run.
            if table == "timed_steps" && from.contains(&"work") {
                file.execute(
                    "INSERT INTO main.timed_steps (work, at, command, step, unit, machine, millis) \
                     SELECT t.work, t.at, s.command, s.step, s.unit, s.machine, s.millis \
                     FROM new.timed_steps s JOIN new.timed t ON t.reading = s.reading",
                    [],
                )
                .expect("the steps are copied");
                continue;
            }
            let (names, from) = (names.join(", "), from.join(", "));
            file.execute(
                &format!("INSERT INTO main.{table} ({names}) SELECT {from} FROM new.{now}"),
                [],
            )
            .expect("the rows are copied");
        }
        tx.commit().expect("the transaction commits");
    }
    (old, new)
}

#[test]
fn a_file_made_with_the_first_schema_is_migrated_and_its_pauses_read_as_the_owners() {
    let work = kept_before();
    let (old, new) = kept_in("202611101530", &work);
    let pauses: u64 = (Connection::open(&old.path).expect("the database opens"))
        .query_row("SELECT count(*) FROM pauses", [], |row| row.get(0))
        .expect("the pauses are counted");
    assert_eq!(pauses, 2, "the old file holds the pause and the letting on");

    let store = old.open();
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(work)));
    // The record of the migrations is every migration there is, as it is in a new file.
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(done(&new.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    // Opened again, it is opened as it is.
    drop(store);
    let before = dump(&old.path);
    old.open();
    assert_eq!(dump(&old.path), before, "opening the migrated file again changed it");
}

// Reference: before a stop kept what the owner chose for the works going on, every start held them, so a stop kept then
// reads as holding them: a file made before the choice was kept, opened, gives each stop it holds as `Held`, and is made
// as a new file is. Fails where the column's default is `GoOn` or the migration leaves a stop without the column.
// Milliseconds.
#[test]
fn a_file_before_the_owners_choice_for_the_works_was_kept_with_a_stop_is_migrated_and_each_stop_it_holds_reads_as_holding_them()
 {
    let (old, new) = (Db::new(), Db::new());
    drop(new.open());
    {
        let file = Connection::open(&old.path).expect("the database opens");
        first_schema_in(&file);
        migrate_before(&file, "202612111000");
        file.execute(
            "INSERT INTO stops (what, time) VALUES ('Asked', 1000), ('Now', 2000), ('Over', 3000)",
            [],
        )
        .expect("the stops are kept as they were before the choice");
    }
    let kept = [(StopAct::Asked, 1000), (StopAct::Now, 2000), (StopAct::Over, 3000)].map(|(what, at)| StopRecord {
        what,
        at: Time(at),
        works: OnRestart::Held,
    });
    assert_eq!(old.open().stops(), Ok(kept.to_vec()));
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
}

// Reference: what the owner read before conversations were read message by message stays read: a file made before the
// migration that gave a clear its reach and a follow the cause `said` holds a work's follows and its clear, and opened
// it keeps each follow with its cause, reason and baseline, reads the clear as reaching everything, so that no
// conversation read before comes up unread, and takes a follow for words said to a cell after. Fails where the column's
// default is another, or the follows are carried across short of a column. Milliseconds.
#[test]
fn a_file_made_before_conversations_were_read_message_by_message_opens_with_each_follow_as_it_was_and_each_clear_reaching_everything()
 {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    // Asked for with a reason, let go, followed again because the owner said something in the talk, and cleared.
    d.on(Event::Followed {
        added: false,
        why: Some("Look again.".to_string()),
    });
    d.on(Event::Unfollowed { why: None });
    d.on(Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: "Which goes first?".to_string(),
    });
    d.wrote("request", Outsider::Person, None);
    let upto = decide::Seq(d.work.tick().0 - 1);
    d.on(Event::Cleared { upto });
    // A clear kept before had no reach, and reads as reaching everything.
    d.work
        .records
        .change_in_place(|r| r.clears[0].reach = decide::Reach::Everything);
    let causes: Vec<_> = (d.work.records.follows.iter())
        .map(|f| (f.followed, f.cause.clone(), f.baseline.is_some()))
        .collect();
    assert_eq!(
        causes,
        [
            (
                true,
                decide::FollowCause::Asked {
                    why: Some("Look again.".to_string())
                },
                true
            ),
            (false, decide::FollowCause::Asked { why: None }, false),
            (true, decide::FollowCause::Talked, true),
        ]
    );
    let (old, new) = kept_in("202612041200", &d.work);
    let mut store = old.open();
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    // The migrated file takes a follow for words said to a cell, and keeps all it had.
    let at = d.work.tick();
    d.work.records.push_follows(decide::Follow {
        at,
        followed: true,
        cause: decide::FollowCause::Said,
        baseline: Some(at),
    });
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    drop(store);
    assert_eq!(old.open().load(WorkNumber(1)), Ok(d.work));
}

// A file made before the program of each try was kept is migrated: each try it kept ran with `claude`, the one agents' program there was, whatever a
// store of this version would say of it, and it keeps no session id a program said, whose table the next migration adds,
// empty. Fails where the migration names no program, names another, or leaves the table out. Milliseconds.
#[test]
fn a_file_before_the_program_of_each_try_was_kept_is_migrated_and_each_of_its_tries_reads_as_run_with_claude() {
    let mut work = of_the_new_form();
    for ran in &mut work.ran {
        ran.on.program = "another program".to_string();
    }
    let at = work.tick();
    let ran = work.ran.last().expect("a try").clone();
    work.said_sessions.push(work::SaidSession {
        at,
        run: ran.run,
        round: ran.round,
        attempt: ran.attempt,
        id: "the program's own id".to_string(),
    });
    let (old, new) = kept_in("202611281952", &work);
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert!(!loaded.ran.is_empty(), "the work's tries are kept");
    assert!(
        loaded.ran.iter().all(|ran| ran.on.program == "claude"),
        "{:?}",
        loaded.ran
    );
    assert_eq!(loaded.said_sessions, []);
    let mut before = work;
    for ran in &mut before.ran {
        ran.on.program = "claude".to_string();
    }
    before.said_sessions.clear();
    before_the_line_of_calls(&mut before);
    before_a_failed_round_kept_why(&mut before);
    assert_eq!(loaded, before, "the rest is read as it was kept");
}

// A file made before a try kept whether its program compacted the session before its first call is migrated: each try
// it kept reads as one whose stream did not say it, whatever a store of this version says of it, with every other column
// as it was. Fails where the migration leaves the column out, gives the rows already kept another value, or gives them
// none, which refuses a file that holds a try. Milliseconds.
#[test]
fn a_file_before_a_try_kept_whether_its_program_compacted_before_its_first_call_is_migrated_and_reads_each_try_as_not_said()
 {
    let mut work = of_the_new_form();
    let ran = work.ran.last().expect("a try").clone();
    let at = work.tick();
    work.measured.push(work::measured::Measured {
        at,
        run: ran.run,
        round: ran.round,
        attempt: ran.attempt,
        measures: work::Measures {
            model_calls: 2,
            first_read: Some(21_059),
            first_context: Some(437_574),
            compacted_first: true,
            given: 867_097,
            before: [("model".to_string(), "m".to_string())].into(),
            ..work::Measures::default()
        },
    });
    let (old, new) = kept_in("202612041600", &work);
    let before = dump(&old.path);
    assert!(!before["measured"].is_empty(), "the file holds the measures of a try");
    let file = Connection::open(&old.path).expect("the database opens");
    assert!(
        file.prepare("SELECT compacted_first FROM measured").is_err(),
        "a file made before the migration has no column for it"
    );
    drop(file);
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    assert_eq!(
        dump(&old.path)["measured"],
        with_a_zero_added(&before["measured"]),
        "each try is kept as it was, as one whose stream did not say it"
    );
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert_eq!(loaded.measured.len(), 1);
    assert!(!loaded.measured[0].measures.compacted_first);
}

// A file made before Pause all was a pause of each work is migrated: each pause it kept is carried as it was, names no batch and waits on no one, and the table of the
// batches is added, empty. Fails where the migration changes a pause, puts one in a batch, or leaves the table out.
// Milliseconds.
#[test]
fn a_file_before_pause_all_was_a_pause_of_each_work_is_migrated_keeping_each_pause_as_it_was_in_no_batch_and_with_a_table_for_batches()
 {
    let mut d = Driver::new();
    history_before_reaches(&mut d);
    let mut work = d.work;
    let (old, new) = kept_in("202611292000", &work);
    work = before_calls_were_judged(work);
    let before = dump(&old.path);
    assert!(!before["pauses"].is_empty(), "the work was paused");
    assert!(
        !before.contains_key("pause_batches"),
        "a file made before the batches has no batches"
    );
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    let after = dump(&old.path);
    let mut in_no_batch: Vec<Vec<String>> = (before["pauses"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            // A pause kept before it was kept whether it waits on the owner waits on no one.
            row.push("Integer(0)".to_string());
            row
        })
        .collect();
    in_no_batch.sort();
    assert_eq!(after["pauses"], in_no_batch);
    assert_eq!(after["pause_batches"], Vec::<Vec<String>>::new());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert!(loaded.records.pauses.iter().all(|pause| pause.batch.is_none()));
    assert_eq!(loaded, work, "the rest is read as it was kept");
}

// A file made before the conclusion of a job was kept is migrated: each test of a run it kept stays as it was, with its
// time and with no machine (the machines are kept by a later migration, which adds the column), each job stays with its
// time and reads as one with no conclusion that is no named check, and the table of the merges is added, empty. Fails
// where the rebuild of the tables of a run's jobs and tests loses a row or a time, where a job kept before reads as one
// that passed or failed or as a named check, or where the table of the merges is left out. Milliseconds.
#[test]
fn a_file_before_the_conclusion_of_a_job_was_kept_is_migrated_keeping_its_tests_and_jobs_and_reading_each_job_as_without_a_conclusion()
 {
    let mut d = Driver::new();
    history_before_reaches(&mut d);
    let work = d.work;
    assert!(
        work.timed
            .iter()
            .any(|t| !t.reading.jobs.is_empty() && !t.reading.tests.is_empty()),
        "the history has no run with jobs and tests"
    );
    let (old, new) = kept_in("202611301700", &work);
    let before = dump(&old.path);
    assert!(!before["timed_tests"].is_empty() && !before["timed_jobs"].is_empty());
    assert!(
        !before.contains_key("merges"),
        "a file made before the merges were kept has none"
    );
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    let after = dump(&old.path);
    // A test kept before the machines were kept has no machine, and one kept before the check judged tests by the
    // line was judged by none: the columns added after the others are none and 0, in the order they were added.
    let mut with_no_machine: Vec<Vec<String>> = (before["timed_tests"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            row
        })
        .collect();
    with_no_machine.sort();
    assert_eq!(
        after["timed_tests"],
        with_a_zero_added(&with_no_machine),
        "no test lost or changed"
    );
    assert_eq!(after["timed_jobs"].len(), before["timed_jobs"].len(), "no job lost");
    assert_eq!(after["merges"], Vec::<Vec<String>>::new());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert!(
        (loaded.timed.iter().flat_map(|t| &t.reading.jobs)).all(|job| job.passed.is_none() && !job.named_check),
        "a job kept before reads as one with no conclusion that is no named check"
    );
    assert_eq!(
        loaded,
        before_calls_were_judged(work),
        "the rest is read as it was kept"
    );
}

// A file made before the runs of one commit were told apart is migrated: each run it kept reads as the first run of its
// commit and each test it kept as one the check before a merge judged for its time in none of them, which is what the
// file recorded, and a run again of the same commit and a test judged over the line, written to the file afterwards,
// are kept beside them and read back. Fails where the migration leaves a column out, fills one in with another value,
// or makes the checks of the new columns refuse what a store of this version writes. Milliseconds.
#[test]
fn a_file_before_the_runs_again_of_a_commit_were_told_apart_is_migrated_and_reads_each_run_as_the_first_and_each_test_as_not_judged()
 {
    let mut d = Driver::new();
    history_before_reaches(&mut d);
    let work = d.work;
    assert!(
        work.timed.iter().any(|t| !t.reading.tests.is_empty()),
        "the history has no run with tests"
    );
    assert!(
        work.timed
            .iter()
            .all(|t| t.reading.again == 0 && t.reading.tests.iter().all(|test| !test.over_line)),
        "the history holds no run again and no test judged"
    );
    let (old, new) = kept_in("202612010900", &work);
    let before = dump(&old.path);
    let file = Connection::open(&old.path).expect("the database opens");
    let lacks = |sql: &str| file.prepare(sql).is_err();
    assert!(
        lacks("SELECT again FROM timed"),
        "a file made before the migration has no column for the run again"
    );
    assert!(
        lacks("SELECT over_line FROM timed_tests"),
        "a file made before the migration has no column for the line"
    );
    drop(file);
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    let after = dump(&old.path);
    // The runs kept before the commit of main a run stood on was known have none: its three columns are null. The runs
    // kept before the readings of main were are numbered in the order of their works and places, and have no project. The
    // runs kept before measurements were have no measurement: its column is the empty text. The runs kept before the
    // slices of a measurement were are each slice 0, the runs kept before the machine a run was placed on was kept have
    // that machine and its reason null, and the runs kept before the number GitHub gives a run was kept have no number.
    assert_eq!(
        after["timed"],
        with_reading_numbers(with_nulls_added(
            with_a_zero_added(&with_an_empty_text_added(with_nulls_added(
                with_a_zero_added(&before["timed"]),
                3
            ))),
            3
        )),
        "each run is kept, as the first of its commit, as one that stood on no known commit of main, of no measurement and on no known machine"
    );
    assert_eq!(
        after["timed_tests"],
        with_a_zero_added(&before["timed_tests"]),
        "each test is kept, as one the check judged none of"
    );
    let mut loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert_eq!(
        loaded,
        before_calls_were_judged(work),
        "the work is read as it was kept"
    );
    // A run again of the same commit, and a test judged over the line, written afterwards.
    let with_tests = loaded.timed.iter().find(|t| !t.reading.tests.is_empty());
    let first = with_tests.expect("a run with tests").reading.clone();
    let again = work::Reading {
        again: 1,
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        tests: (first.tests.iter().cloned())
            .map(|test| work::timed::Test {
                over_line: true,
                ..test
            })
            .collect(),
        ..first
    };
    let last_timed = loaded.timed.last().map_or(0, |t| t.at.0 + 1);
    let at = Seq(last_timed.max(loaded.records.next_place().0));
    loaded.timed.push(work::Timed { at, reading: again });
    store.save(WorkNumber(1), &loaded).expect("the work is saved");
    assert_eq!(
        store.load(WorkNumber(1)),
        Ok(loaded.clone()),
        "what is written after is read back"
    );
}

#[test]
fn a_file_before_a_run_said_what_its_return_dealt_with_is_migrated_and_its_runs_read_as_dealing_with_everything_that_ran_them()
 {
    // A work of the engine as one kept before a run said what its return dealt with holds it: its runs say nothing of what they dealt with; one of its
    // versions was handed in as changing nothing in meaning.
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    work.records.change_in_place(|r| {
        for finished in r.finished.iter_mut() {
            finished.dealt_with = None;
        }
        r.finished[0].writes[0].meaning_unchanged = true;
        // Nor were its questions and answers entries of their own.
        r.questions.clear();
        r.answers.clear();
    });
    // Nor did it keep a pull request.
    work.pulls.clear();
    before_pauses_waited_for_items(&mut work);
    before_held_calls(&mut work);
    before_unpriced(&mut work);
    // Nor how long the tests and jobs of a run of the CI took, which a current file keeps.
    work.timed.clear();
    // Its tries recorded the directory of the program's settings as their account, which a current file keeps apart.
    for ran in &mut work.ran {
        ran.on.account = None;
    }
    let mut kept = work.clone();
    for ran in &mut kept.ran {
        ran.on.account = ran.on.directory.take();
    }
    let (old, new) = kept_in("202611131500", &kept);
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    // Read as before: no run says what it dealt with, and what mattered and what did not is read as it was kept.
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert!(loaded.records.finished.iter().all(|f| f.dealt_with.is_none()));
    assert!(loaded.records.finished[0].writes[0].meaning_unchanged);
    let work = before_follows_were_kept(work);
    assert_eq!(loaded, work);
    // A work of the new form is kept in it beside, as in a file made at this version.
    let new = of_the_new_form();
    let (_, number) = store
        .add(
            &first("second", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    store.save(number, &new).expect("the work is saved");
    let opened = old.open();
    assert_eq!(opened.load(number), Ok(new));
    assert_eq!(opened.load(WorkNumber(1)), Ok(work));
}

#[test]
fn a_file_before_the_observations_of_the_returns_were_kept_is_migrated_with_the_observations_of_the_returns_its_runs_were_taken_on()
 {
    // A work as one kept before the observations of the returns were kept holds it: a return of the writer's sent back and the one taken, and the judge's
    // taken, each saying observations.
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: super::observations::observing(&["Said in a return sent back."]),
        ..wanting()
    });
    d.end(Came {
        said: super::observations::observing(&["The writer's first.", "The writer's second."]),
        ..hands_in(&[("text", None)])
    });
    d.end(Came {
        said: super::observations::observing(&["The judge's."]),
        ..hands_in(&[("opinions", None), ("verdict", Some("yes"))])
    });
    let (old, new) = kept_in("202611141600", &d.work);
    old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    // Its observations are kept as the file made before them kept them: those of the returns taken, numbered in the
    // order the runs finished. A file of this version keeps the sent-back return's too, as its runs
    // finish; the past is read as it ran, and the migration does not change it.
    let migrated = super::observations::kept(&old.path);
    assert_eq!(super::observations::kept(&new.path).len(), 4);
    // The item was kept before items had projects, so its observations are of no project and reported by none, which
    // the new file's, of an item of a project, are not.
    assert!(
        migrated.iter().all(|o| o.project.is_none() && o.reported_by.is_none()),
        "a migrated observation names a project"
    );
    assert!(
        (super::observations::kept(&new.path).iter()).all(|o| o.project.as_deref() == Some("one")),
        "an observation of the new file lacks the project of its item"
    );
    let said: Vec<(u64, &str, &str)> = (migrated.iter())
        .map(|o| {
            (
                o.number,
                o.text.as_str(),
                o.round.as_ref().expect("a round").cell.as_str(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (3, "The judge's.", "judge"),
            (2, "The writer's second.", "write"),
            (1, "The writer's first.", "write")
        ]
    );
}

#[test]
fn a_file_before_the_observations_an_architect_adds_were_kept_keeps_its_observations_and_loses_the_table_of_their_readings_as_it_is_migrated()
 {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: super::observations::observing(&["The first.", "The second."]),
        ..hands_in(&[("text", None)])
    });
    let (old, new) = kept_in("202611231400", &d.work);
    // A reading of the first, in the file made before: the table that held it is dropped with it.
    (Connection::open(&old.path).expect("the database opens"))
        .execute("INSERT INTO observations_read (observation, at) VALUES (1, 5000)", [])
        .expect("the reading is kept");
    old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    let migrated = super::observations::kept(&old.path);
    let said: Vec<(u64, &str)> = (migrated.iter()).map(|o| (o.number, o.text.as_str())).collect();
    assert_eq!(
        said,
        [(2, "The second."), (1, "The first.")],
        "the observations were not kept"
    );
    for path in [&old.path, &new.path] {
        let tables: u64 = (Connection::open(path).expect("the database opens"))
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'observations_read'",
                [],
                |row| row.get(0),
            )
            .expect("the tables are counted");
        assert_eq!(tables, 0, "the table of the readings is still in {path:?}");
    }
    assert!(
        migrated
            .iter()
            .all(|o| o.round.is_some() && o.title.is_none() && o.tags.is_empty())
    );
    // The migrated file takes an observation an architect adds, numbered after those kept.
    let observations = store::Observations::open(&old.path).expect("the observations open");
    let added = store::NewObservation {
        text: "Added.".to_string(),
        title: None,
        tags: Vec::new(),
        project: "one".to_string(),
        reported_by: "one".to_string(),
        engine_work: None,
    };
    assert_eq!(observations.add(&added, Time(6000)), Ok(3));
}

#[test]
fn a_file_before_the_engines_observations_were_kept_keeps_its_observations_none_of_them_the_engines_as_it_is_migrated()
{
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: super::observations::observing(&["Kept before."]),
        ..hands_in(&[("text", None)])
    });
    let (old, new) = kept_in("202611301200", &d.work);
    old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    let migrated = super::observations::kept(&old.path);
    assert_eq!(migrated.len(), 1);
    assert!(
        migrated.iter().all(|o| o.engine_work.is_none()),
        "an observation kept before is the engine's"
    );
}

/// The three columns of the line of calls of each return a file keeps, in the order the returns were taken.
fn lines_of_calls(path: &Path) -> Vec<(Option<i64>, Option<i64>, Option<i64>)> {
    let file = Connection::open(path).expect("the database opens");
    let mut query = file
        .prepare("SELECT calls_allowed, calls_samples, calls_whole_flow FROM returned ORDER BY at")
        .expect("the lines are read");
    let rows = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the lines are read");
    rows.collect::<Result<_, _>>().expect("the lines are read")
}

// A file made before a round kept the line of calls is migrated: each return it kept came with no line of calls, so its
// three columns hold nothing and it loads as it was kept, a round that failed or that the run guard stopped read as
// ended so from what came back of it; and a return written to the file afterwards with a line, and stopped by the
// guard, keeps both. Fails where the migration leaves a column out, fills one in, or makes an old row fail the checks of
// the new columns, where it reads a round as ending otherwise than what came back of it says, or where the line of a
// return, or how its round ended, is not written or read. Milliseconds.
#[test]
fn a_file_before_a_round_kept_the_line_of_calls_is_migrated_and_each_return_it_kept_reads_as_one_that_came_with_no_line()
 {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(hands_in(&[("text", None)]));
    // The judge's round is stopped by the run guard and tried again, and then fails, and the work is let on.
    let (run, _) = d.under_way();
    let spent = d.spent();
    d.on(Event::Failed {
        run,
        why: "the run guard stopped the round".to_string(),
        failure: decide::run::Failure::Guarded,
        resets: None,
        hindrance: None,
        spent,
        stopped_after_ms: None,
    });
    d.fail("The agent's program could not start.");
    d.on(Event::Resumed);
    d.end_recording_a_question(Came::asks(vec![tool("search")]));
    let work = d.work;
    let ended: Vec<decide::Ending> = work.records.returned.iter().map(|r| r.ended).collect();
    assert!(
        ended.contains(&decide::Ending::Guarded) && ended.contains(&decide::Ending::Failed),
        "a round failed and one was stopped by the guard: {ended:?}"
    );
    let (old, new) = kept_in("202611302130", &work);
    assert!(
        (Connection::open(&old.path).expect("the database opens"))
            .prepare("SELECT calls_allowed FROM returned")
            .is_err(),
        "a file made before the migration has no column for the line"
    );
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    let mut work = work;
    before_a_failed_round_kept_why(&mut work);
    let mut loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert_eq!(loaded, work, "the work is read as it was kept");
    assert!(loaded.records.returned.len() >= 2, "the work kept more than one return");
    assert_eq!(
        lines_of_calls(&old.path),
        vec![(None, None, None); loaded.records.returned.len()],
        "an old return has no line"
    );
    // A return written afterwards keeps its line and that the guard stopped it, and the old ones stay as they were.
    let line = decide::CallsLine {
        allowed: 3,
        samples: 20,
        whole_flow: false,
    };
    let run = loaded.records.returned.last().expect("a return").run;
    let at = loaded.records.next_place();
    loaded.records.push_returned(decide::Returned {
        run,
        at,
        ended: decide::Ending::Guarded,
        calls_line: Some(line),
        failed: None,
    });
    store.save(WorkNumber(1), &loaded).expect("the work is saved");
    assert_eq!(store.load(WorkNumber(1)), Ok(loaded.clone()));
    let lines = lines_of_calls(&old.path);
    assert_eq!(lines.len(), loaded.records.returned.len());
    assert_eq!(lines.last(), Some(&(Some(3), Some(20), Some(0))));
    assert!(lines[..lines.len() - 1].iter().all(|l| *l == (None, None, None)));
}

// The migrated file's foreign keys must name the tables as they are now, which a table made anew under another name and
// renamed can get wrong. The reference is SQLite's own `PRAGMA foreign_key_check` and its enforcement of the keys.
#[test]
fn a_migrated_file_has_sound_foreign_keys_and_takes_the_changes_of_each_kind_of_observation() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: super::observations::observing(&["Kept before."]),
        ..hands_in(&[("text", None)])
    });
    let (old, _new) = kept_in("202611231400", &d.work);
    old.open();
    let file = Connection::open(&old.path).expect("the database opens");
    let broken: Vec<String> = {
        let mut query = file.prepare("PRAGMA foreign_key_check").expect("the keys are checked");
        let rows = query
            .query_map([], |row| row.get::<_, String>(0))
            .expect("the keys are checked");
        rows.collect::<Result<_, _>>().expect("the keys are checked")
    };
    assert_eq!(broken, Vec::<String>::new(), "rows that name nothing");
    let observations = store::Observations::open(&old.path).expect("the observations open");
    let added = store::NewObservation {
        text: "Added.".to_string(),
        title: Some("Named".to_string()),
        tags: vec!["flow".to_string()],
        project: "one".to_string(),
        reported_by: "one".to_string(),
        engine_work: None,
    };
    assert_eq!(observations.add(&added, Time(6000)), Ok(2));
    // Both are changed, in the migrated file, with the keys enforced.
    let changes = [
        (1, store::ObservationChange::Titled("Kept".to_string())),
        (1, store::ObservationChange::Tagged("tests".to_string())),
        (2, store::ObservationChange::Untagged("flow".to_string())),
    ];
    assert_eq!(
        observations.change("Sorting.", &changes, Time(8000)),
        Ok(Ok(vec![true, true, true]))
    );
    let all = observations.all().expect("read");
    let said: Vec<_> = (all.into_iter()).map(|o| (o.number, o.title, o.tags)).collect();
    assert_eq!(
        said,
        [
            (2, Some("Named".to_string()), Vec::new()),
            (1, Some("Kept".to_string()), vec!["tests".to_string()])
        ]
    );
    // A row of the migrated table that is neither a run's nor an architect's is refused by its check.
    assert!(
        file.execute("INSERT INTO observations (text) VALUES ('half')", [])
            .is_err(),
        "a row with a text and no project was taken"
    );
}

/// A database in memory at the schema before the migration written at this minute, made as the engine kept it: a work
/// whose first round came back with a return that said two observations, those two kept without their text as the
/// schema before them says, a third an architect added, and a row in each table that names an observation. In memory,
/// since what is tried is the SQL of one migration and not a disk's.
fn before_the_text_was_kept_in_the_row(minute: &str) -> Connection {
    let file = Connection::open_in_memory().expect("the database opens");
    file.pragma_update(None, "foreign_keys", "OFF")
        .expect("the foreign keys are let be");
    first_schema_in(&file);
    migrate_before(&file, minute);
    let back = work::Back::Returned {
        dealt_with: Vec::new(),
        handed: Vec::new(),
        asks: Vec::new(),
        found: Vec::new(),
        said: super::observations::observing(&["First.", "Second."]),
        engine: Vec::new(),
        waits_for: None,
        read: Vec::new(),
        seen: Vec::new(),
        expected: Default::default(),
        protected_reasons: Default::default(),
        branch_tree: None,
    };
    file.execute_batch(
        r#"INSERT INTO items (number, title, added, project) VALUES (1, 'The item', 1, 'one');
           INSERT INTO works (number, item, flow, added) VALUES (1, 1, 'trial', 1);
           INSERT INTO started (work, at, run, cell, because) VALUES (1, 1, 1, 'write', 'request');"#,
    )
    .expect("the work is kept");
    file.execute(
        "INSERT INTO back (work, run, round, back) VALUES (1, 1, 1, ?1)",
        [serde_json::to_string(&back).expect("the return is written")],
    )
    .expect("the return is kept");
    file.execute_batch(
        r#"INSERT INTO observations (work, run, round, n) VALUES (1, 1, 1, 1), (1, 1, 1, 2);
           INSERT INTO observations (number, text, project, reported_by, added_at, title)
               VALUES (3, 'Added.', 'one', 'one', 1, 'Original');
           INSERT INTO observation_tagged VALUES (1, 'flow'), (3, 'tests');
           INSERT INTO observation_changes VALUES
               (1, 1, 2, '{"Titled":"Named"}', 'test'),
               (2, 1, 3, '{"TakenIn":1}', 'test'),
               (3, 1, 4, '{"Tagged":"more"}', 'test');
           INSERT INTO reported_loads (machine, kind, observation) VALUES ('nuc', 'queue', 2);"#,
    )
    .expect("the observations and the rows that name them are kept");
    // As the engine opens a file: the keys are enforced, and the migrations are one transaction.
    file.pragma_update(None, "foreign_keys", "ON")
        .expect("the foreign keys are enforced");
    file
}

// Reference: the schema's own words (db/schema.sql, `observations`): every observation has its text, and a run's is the
// one its return holds. The tables of what names an observation, and SQLite's own `PRAGMA foreign_key_check`, are the
// oracle for the rows that name one. Fails where a run's row is migrated without its text, where a row of a table that
// names the observations is lost or names another number, where a key names nothing, or where the index or the
// trigger of the table is lost or made twice. A run's observation that names a place its return has no text at, made
// so by hand, stops the migration, which is undone with the file as it was: no row is given a null text or left out;
// that part fails where the migration goes through, leaves a change, or stops for another reason than the missing
// text. Both are tried on one database, which is made once.
#[test]
fn a_file_before_the_text_of_a_runs_observation_was_kept_in_its_row_is_migrated_with_the_text_and_the_rows_that_name_it()
 {
    let file = before_the_text_was_kept_in_the_row("202612151200");
    let named = [
        "observation_tagged",
        "observation_changes",
        "current_observations",
        "current_observation_tags",
        "reported_loads",
    ];
    let before = dump_of(&file);
    let nulls: u64 = (file.query_row("SELECT count(*) FROM observations WHERE text IS NULL", [], |row| {
        row.get(0)
    }))
    .expect("the missing texts are counted");
    assert_eq!(
        nulls, 2,
        "the old file holds the two texts of the run's observations in no row"
    );
    for table in named {
        assert!(!before[table].is_empty(), "the old file holds no row of {table}");
    }

    {
        let tx = file.unchecked_transaction().expect("a transaction begins");
        tx.execute("UPDATE observations SET n = 9 WHERE number = 2", [])
            .expect("the row is changed by hand");
        let fault = store::bring(&tx, &store::known(), None).expect_err("the migration went through");
        assert!(format!("{fault:?}").contains("observations.text"), "{fault:?}");
    }
    assert_eq!(dump_of(&file), before, "the file was changed");

    let tx = file.unchecked_transaction().expect("a transaction begins");
    store::bring(&tx, &store::known(), None).expect("the migrations run");
    tx.commit().expect("the migrations are kept");
    let after = dump_of(&file);
    for table in named {
        let mut expected = before[table].clone();
        // A later migration gives `reported_loads` the columns of what was said of fast requests, null in every row kept
        // before it.
        if table == "reported_loads" {
            for row in &mut expected {
                row.extend(std::iter::repeat_n("Null".to_string(), 9));
            }
        }
        assert_eq!(after[table], expected, "the rows of {table} changed");
    }
    let texts: Vec<(u64, String)> = (file
        .prepare("SELECT number, text FROM observations ORDER BY number")
        .expect("the texts are read"))
    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
    .expect("the texts are read")
    .collect::<Result<_, _>>()
    .expect("the texts are read");
    assert_eq!(
        texts,
        [
            (1, "First.".to_string()),
            (2, "Second.".to_string()),
            (3, "Added.".to_string())
        ]
    );
    let broken: Vec<String> = (file.prepare("PRAGMA foreign_key_check").expect("the keys are checked"))
        .query_map([], |row| row.get::<_, String>(0))
        .expect("the keys are checked")
        .collect::<Result<_, _>>()
        .expect("the keys are checked");
    assert_eq!(broken, Vec::<String>::new(), "rows that name nothing");
    let kept: Vec<(String, String)> = (file
        .prepare(
            "SELECT name, type FROM sqlite_master
             WHERE tbl_name = 'observations' AND type IN ('index', 'trigger') AND name NOT LIKE 'sqlite_%'
             ORDER BY name",
        )
        .expect("the indexes and triggers are listed"))
    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
    .expect("the indexes and triggers are listed")
    .collect::<Result<_, _>>()
    .expect("the indexes and triggers are listed");
    assert_eq!(
        kept,
        [
            ("index_added_observation".to_string(), "trigger".to_string()),
            ("observations_of_work".to_string(), "index".to_string())
        ]
    );
    // The trigger works: an observation added now is indexed once.
    file.execute(
        "INSERT INTO observations (text, project, reported_by, added_at) VALUES ('Added after.', 'one', 'one', 7)",
        [],
    )
    .expect("an observation is added");
    let (rows, indexed): (u64, u64) = file
        .query_row(
            "SELECT (SELECT count(*) FROM observations), (SELECT count(*) FROM current_observations)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("the rows are counted");
    assert_eq!((rows, indexed), (4, 4));
}

/// A work as one kept before a write said whether a version holds anything holds it, in which a version is empty where `empty` says so and holds words
/// otherwise, and the same with `inverse` the other way round: the same places, blocks and writers, the two works
/// differing only in which version holds nothing. A request a person wrote, and the opinions a person wrote beside it
/// with words in both works, which run the writer where the request, holding nothing and written before any, says
/// nothing and runs no cell; the owner's main written by the outside as one that does not matter and said to a cell, a
/// choice the outside wrote with an empty content, and a run's writes, one of them changing nothing in meaning and one
/// with a value.
fn kept_at_17(inverse: bool) -> Work {
    // Whether the version of the pattern's `empty` holds nothing in this work.
    let nothing = |empty: bool| empty != inverse;
    let content = |empty: bool| if nothing(empty) { " \t\n\u{3000}" } else { "words" }.to_string();
    let mut d = Driver::new();
    d.on(Event::Wrote {
        block: "request".into(),
        by: Outsider::Person,
        content: content(true),
        matters: true,
        value: None,
    });
    d.on(Event::Wrote {
        block: "opinions".into(),
        by: Outsider::Person,
        content: "words".to_string(),
        matters: true,
        value: None,
    });
    d.on(Event::Wrote {
        block: "main".into(),
        by: Outsider::Outside,
        content: content(false),
        matters: false,
        value: None,
    });
    d.on(Event::Wrote {
        block: "checks".into(),
        by: Outsider::Outside,
        content: String::new(),
        matters: true,
        value: Some("pass".to_string()),
    });
    d.end(hands_in(&[("text", None)]));
    let mut work = d.work;
    let at = work.records.change_in_place(|r| {
        for w in r.written.iter_mut() {
            w.empty = match w.block.as_str() {
                "request" => nothing(true),
                "main" => {
                    w.said_to = Some(decide::CellId("write".into()));
                    nothing(false)
                }
                _ => false,
            };
        }
        let finished = &mut r.finished[0];
        finished.writes[0].empty = nothing(false);
        finished.writes.push(Write {
            block: "request".into(),
            meaning_unchanged: true,
            value: None,
            empty: nothing(true),
        });
        finished.writes.push(Write {
            block: "verdict".into(),
            meaning_unchanged: false,
            value: Some("no".to_string()),
            empty: false,
        });
        finished.at
    });
    work.contents.insert(("text".into(), at), content(false).into());
    work.contents.insert(("request".into(), at), content(true).into());
    work.contents.insert(("verdict".into(), at), "".into());
    work
}

#[test]
fn a_file_before_a_write_said_whether_a_version_holds_anything_is_migrated_and_each_of_its_writes_reads_as_holding_what_its_content_does()
 {
    let (kept, other) = (kept_at_17(false), kept_at_17(true));
    let of = |w: &Work| -> Vec<bool> {
        (w.records.written.iter().map(|w| w.empty))
            .chain(w.records.finished[0].writes.iter().map(|w| w.empty))
            .collect()
    };
    assert_eq!(of(&kept), [true, false, false, false, false, true, false]);
    assert_eq!(of(&other), [false, false, true, false, true, false, false]);
    let (old, new) = kept_in_works("202611151600", &[&kept, &other]);
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    // The migrated file says of each version what a current file does, each row with all its columns.
    let new = new.open();
    assert_eq!(new.load(WorkNumber(1)), Ok(kept.clone()));
    assert_eq!(new.load(WorkNumber(2)), Ok(other.clone()));
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(kept)));
    assert_eq!(store.load(WorkNumber(2)), Ok(before_follows_were_kept(other)));
}

/// A file made before a write said whether a version holds anything that lacks something `make` takes out of it, given the places of the request written and of the
/// run's finish, and says what the refusal says: it is not opened, nothing of it is changed, and the copy taken before
/// holds it as it was.
fn lacking(make: impl Fn(&Connection, i64, i64) -> String) {
    let (old, _) = kept_in("202611151600", &kept_at_17(false));
    let file = Connection::open(&old.path).expect("the database opens");
    let written: i64 =
        (file.query_row("SELECT at FROM written WHERE block = 'request'", [], |r| r.get(0))).expect("a place");
    let finished: i64 = (file.query_row("SELECT at FROM finished WHERE run = 1", [], |r| r.get(0))).expect("a place");
    let wanted = make(&file, written, finished);
    drop(file);
    let before = dump(&old.path);
    match Store::open(&old.path) {
        Err(Fault::Database(said)) => assert!(said.contains(&wanted), "{said:?} does not say {wanted:?}"),
        other => panic!("opened or failed otherwise: {:?}", other.map(|_| ())),
    }
    assert_eq!(dump(&old.path), before, "the file was changed");
    let copies = before_migration::copies(&before_migration::dir(&old.path)).expect("the copies are listed");
    assert_eq!(copies.len(), 1);
    assert_eq!(dump(&copies[0]), before, "the copy is not the file as it was");
}

#[test]
fn a_file_before_a_write_said_whether_a_version_holds_anything_that_lacks_the_content_of_a_version_written_is_not_opened_and_is_left_as_it_was()
 {
    lacking(|file, written, _| {
        file.execute(
            "DELETE FROM contents WHERE block = 'request' AND version = ?1",
            [written],
        )
        .expect("the content is lacking");
        format!("the content of the version of request written at {written} of W1 is missing")
    });
}

#[test]
fn a_file_before_a_write_said_whether_a_version_holds_anything_that_lacks_the_content_of_a_version_a_run_wrote_is_not_opened_and_is_left_as_it_was()
 {
    lacking(|file, _, finished| {
        file.execute(
            "DELETE FROM contents WHERE block = 'verdict' AND version = ?1",
            [finished],
        )
        .expect("the content is lacking");
        format!("the content of the version of verdict written by run 1 at {finished} of W1 is missing")
    });
}

#[test]
fn a_file_before_a_write_said_whether_a_version_holds_anything_with_a_write_of_a_run_that_has_no_end_is_not_opened_and_is_left_as_it_was()
 {
    lacking(|file, _, _| {
        file.pragma_update(None, "foreign_keys", "OFF")
            .expect("the foreign keys are let be");
        file.execute("DELETE FROM finished WHERE run = 1", [])
            .expect("the run is lacking");
        "by run 1 of W1 has no finished run".to_string()
    });
}

#[test]
fn a_file_before_the_accounts_were_kept_is_migrated_keeping_every_row_it_holds_its_tries_directories_moved_apart_and_no_account()
 {
    // A work as the engine keeps one, its tries' accounts none; and as a file made before the accounts were kept held
    // it, where what a try recorded as its account was the directory of the program's settings.
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    before_pauses_waited_for_items(&mut work);
    before_held_calls(&mut work);
    before_unpriced(&mut work);
    // A file made before the accounts were kept kept no times of the runs of the CI, which a current file keeps.
    work.timed.clear();
    for ran in &mut work.ran {
        ran.on.account = None;
    }
    let mut at_20 = work.clone();
    for ran in &mut at_20.ran {
        ran.on.account = ran.on.directory.take();
    }
    assert!(
        at_20.ran.iter().any(|ran| ran.on.account.is_some()),
        "a try ran with a directory"
    );
    let (old, new) = kept_in("202611191200", &at_20);
    let before = dump(&old.path);
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    let after = dump(&old.path);
    let spends = ["spent", "pinged", "forked"];
    for (table, rows) in &before {
        if table == "migrations"
            || table == "ran"
            || table == "items"
            || table == "pauses"
            || spends.contains(&table.as_str())
        {
            continue;
        }
        // The table of the readings of the observations is dropped, and no row was ever written to it.
        if table == "observations_read" {
            assert!(rows.is_empty(), "the file made before holds a reading");
            assert_eq!(after.get(table), None, "the table of the readings is still there");
            continue;
        }
        // The tables of the three switches are taken out by the migration that keeps them in one table and their rows
        // carried into `switches`, which the test of a file made before the switches were kept in one table in
        // `everything.rs` holds; this file holds no row of them.
        if ["keep_warm", "moving_on", "everything_paused"].contains(&table.as_str()) {
            assert!(rows.is_empty(), "the file holds rows of {table}");
            assert!(!after.contains_key(table), "the migrated file still has {table}");
            continue;
        }
        // The migration that keeps the line of calls adds three columns to `returned`, null in each row kept before, the
        // one that keeps how a round ended adds one more, read from what came back of the round, which the work loaded
        // at the end holds as it was kept, and the one that keeps why a round failed adds three, null in each.
        if table == "returned" {
            let mut with_no_line: Vec<Vec<String>> = rows
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.extend(["Null"; 3].map(str::to_string));
                    row
                })
                .collect();
            with_no_line.sort();
            assert!(
                (after[table].iter()).all(|row| row[row.len() - 3..].iter().all(|value| value == "Null")),
                "a row kept before says why its round failed"
            );
            let mut lines: Vec<Vec<String>> = (after[table].iter()).map(|row| row[..row.len() - 4].to_vec()).collect();
            lines.sort();
            assert_eq!(lines, with_no_line, "the rows of {table}");
            continue;
        }
        // The migration that keeps whether a run was abandoned for the run guard adds a column to `abandoned`, zero in
        // each row kept before. The one that keeps why a completion result was discarded adds a second, null in each
        // row kept before: no explanation was kept for them.
        if table == "abandoned" {
            let mut for_another_reason: Vec<Vec<String>> = rows
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.push("Integer(0)".to_string());
                    row.push("Null".to_string());
                    row
                })
                .collect();
            for_another_reason.sort();
            assert_eq!(after.get(table), Some(&for_another_reason), "the rows of {table}");
            continue;
        }
        // The migration that keeps each launch of the engine adds a column to `moments`, null in each row kept before: no
        // launch was kept for them to name. The one that keeps each application of the settings adds a second, also null:
        // no application was kept for them to name.
        if table == "moments" {
            let mut with_no_launch: Vec<Vec<String>> = rows
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.extend(["Null"; 2].map(str::to_string));
                    row
                })
                .collect();
            with_no_launch.sort();
            assert_eq!(after.get(table), Some(&with_no_launch), "the rows of {table}");
            continue;
        }
        // The migration that keeps the roles of an agent's message adds two columns to `written`, the sender and the
        // recipient, null in each row kept before: no version kept then was a message between two roles.
        if table == "written" {
            let mut with_no_roles: Vec<Vec<String>> = rows
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.extend(["Null"; 2].map(str::to_string));
                    row
                })
                .collect();
            with_no_roles.sort();
            assert_eq!(after.get(table), Some(&with_no_roles), "the rows of {table}");
            continue;
        }
        // The migration that keeps the questions a finished run waits for adds a column to `finished`, null in each row
        // kept before: no run kept then waited for a question by name.
        if table == "finished" {
            let mut with_no_waits: Vec<Vec<String>> = rows
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.push("Null".to_string());
                    row
                })
                .collect();
            with_no_waits.sort();
            assert_eq!(after.get(table), Some(&with_no_waits), "the rows of {table}");
            continue;
        }
        // What a halt is kept in is `halted` and `halts`, where the file made before had `called` and `calls`, and
        // what an item was added depending on is in `depends_when_added`, where it had `depends`.
        let now = match table.as_str() {
            "called" => "halted",
            "calls" => "halts",
            "depends" => "depends_when_added",
            other => other,
        };
        assert_eq!(after.get(now), Some(rows), "the rows of {table}");
    }
    // What a round, a ping and a fork took is carried whole, and none of it says how many tokens it wrote to the cache:
    // the column a later version added after the tokens not read from the cache holds none. A round says it only
    // where a try kept of it adds up to its own tokens, and none of this file's does.
    let file = Connection::open(&old.path).expect("the database opens");
    let adding_up: i64 = file
        .query_row(
            "SELECT count(*) FROM spent s JOIN measured m ON m.work = s.work AND m.run = s.run AND m.round = s.round \
             WHERE m.input_tokens + m.cache_written_tokens = s.uncached_tokens",
            [],
            |row| row.get(0),
        )
        .expect("the rounds are counted");
    assert_eq!(
        adding_up, 0,
        "no round of the file has a try whose tokens add up to its own"
    );
    assert!(!before["spent"].is_empty(), "the work has rounds that took something");
    // The file has no table of forks yet, which a later version makes empty. A later version also added, after the cost,
    // whether some of it is not known: none of it, as every cost was priced then. A later one added, after every other
    // column, whether some count of the tokens is not known: none, as what was kept before is read. The last one added,
    // at the end, how many written tokens are kept an hour, and to pings and forks the program, model and account they ran
    // on: none of them was kept.
    for (table, unpriced, written, added_last) in [("spent", 4, 6, 1), ("pinged", 5, 7, 4), ("forked", 5, 7, 4)] {
        let mut told_apart: Vec<Vec<String>> = (before.get(table).into_iter().flatten())
            .map(|row| {
                let mut row = row.clone();
                row.insert(unpriced, "Integer(0)".to_string());
                row.insert(written, "Null".to_string());
                row.push("Integer(0)".to_string());
                row.extend(std::iter::repeat_n("Null".to_string(), added_last));
                row
            })
            .collect();
        told_apart.sort();
        assert_eq!(after[table], told_apart, "the rows of {table}");
    }
    // Each pause's row is carried whole, names no batch and waits on no one: the columns later versions added to it hold none.
    assert!(!before["pauses"].is_empty(), "the work was paused");
    let mut in_no_batch: Vec<Vec<String>> = (before["pauses"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            // A pause kept before it was kept whether it waits on the owner waits on no one.
            row.push("Integer(0)".to_string());
            row
        })
        .collect();
    in_no_batch.sort();
    assert_eq!(after["pauses"], in_no_batch);
    // Each item's row is carried whole, and continues nothing: the column a later version added to it holds none.
    assert!(!before["items"].is_empty(), "the work has an item");
    let mut continuing_nothing: Vec<Vec<String>> = (before["items"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            row
        })
        .collect();
    continuing_nothing.sort();
    assert_eq!(after["items"], continuing_nothing);
    // Each try's row is carried whole, what it held as its account its directory, its account none, and its program
    // the one every try ran on before tries recorded their program.
    let mut moved: Vec<Vec<String>> = (before["ran"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            row.push("Text(\"claude\")".to_string());
            row
        })
        .collect();
    moved.sort();
    assert_eq!(after["ran"], moved);
    assert_eq!(after.get("accounts"), Some(&Vec::new()));
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(work)));
    assert_eq!(store.accounts(), Ok(Vec::new()));
}

// An account taken before the engine could take one was the owner's, and no reset of a limit it left was said; the
// engine may not move to another account until it is switched on.
#[test]
fn a_file_before_the_taking_of_an_account_was_recorded_is_migrated_keeping_its_accounts_as_the_owners_with_no_reset_and_moving_on_off()
 {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        first_schema_in(&file);
        migrate_before(&file, "202611221600");
        assert_eq!(done(&db.path), done_before("202611221600"));
        for (name, what, time) in [("work", "Added", 1), ("home", "Added", 2), ("home", "Taken", 3)] {
            file.execute(
                "INSERT INTO accounts (name, what, time) VALUES (?1, ?2, ?3)",
                rusqlite::params![name, what, time],
            )
            .expect("an account is kept");
        }
    }
    let new = Db::new();
    new.open();
    let store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    let records = store.accounts().expect("the accounts are read");
    assert_eq!(records.len(), 3);
    assert!(
        records
            .iter()
            .all(|r| r.taker == store::AccountTaker::Owner && r.left_resets.is_none()),
        "{records:?}"
    );
    assert_eq!(store.moving_on(), Ok(false));
    assert_eq!(
        shape(&db.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
}

// A file before each migration there is comes to the current schema: one file is brought from the first schema one
// migration at a time, each run alone in a connection of its own on the file as the migrations before it left it, as a
// file of each earlier version meets it, and each done is recorded by its name and no other. The file at the end has
// what a new file has, is opened by the store as it is, keeps the records of the copies like a new one and holds no
// observation. A file opened from the first schema, which runs every migration in one opening, is the test
// `a_file_made_with_the_first_schema_is_migrated_and_its_pauses_read_as_the_owners`. Fails where a migration needs
// what one before it left in its connection, or leaves the file other than a new one. Each migration is run once.
#[test]
fn a_file_before_each_of_the_migrations_is_brought_to_the_current_one_as_it_is_opened() {
    let new = Db::new();
    new.open();
    let old = Db::new();
    {
        let file = Connection::open(&old.path).expect("the database opens");
        first_schema_in(&file);
    }
    let names = store::migration_names();
    for (place, name) in names.iter().enumerate() {
        let file = Connection::open(&old.path).expect("the database opens");
        let next = names.get(place + 1).map(|next| &next[..12]);
        match next {
            Some(next) => migrate_before(&file, next),
            None => bring_in_one_transaction(&file, None),
        }
        assert_eq!(done(&old.path), all_migrations()[..=place], "after {name}");
    }
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    let before = dump(&old.path);
    old.open();
    assert_eq!(
        dump(&old.path),
        before,
        "the store changed a file it had nothing to do to"
    );
    // The migrated file keeps the records of the copies like a new one.
    let backups = store::Backups::open(&old.path).expect("the records of the copies open");
    backups.taken("store-1.sqlite.gz", Time(1)).expect("a copy is recorded");
    assert_eq!(backups.records().expect("the records").copies.len(), 1);
    // And it has no observation, as a new one has none.
    assert_eq!(super::observations::kept(&old.path), Vec::<store::Observation>::new());
}

#[test]
fn an_item_kept_before_items_had_levels_is_opened_at_none() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        first_schema_in(&file);
        migrate_before(&file, "202611102304");
        file.execute("INSERT INTO items (title, added) VALUES ('kept before', 5)", [])
            .expect("an item is kept");
    }
    let mut store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    let items = store.items().expect("the items are read");
    assert_eq!(items.len(), 1);
    assert_eq!(
        (items[0].title.as_str(), items[0].level.as_deref()),
        ("kept before", None)
    );
    // An item added now has its level.
    store
        .add(
            &first("added now", "1", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    assert_eq!(store.items().unwrap()[1].level.as_deref(), Some("1"));
}

// An item kept before items had projects belonged to the installation's one project, which had no name: it is opened
// with none, and an item added beside it has the project it is added to.
#[test]
fn an_item_kept_before_items_had_projects_is_opened_with_none() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        first_schema_in(&file);
        migrate_before(&file, "202611141700");
        assert_eq!(done(&db.path), done_before("202611141700"));
        file.execute(
            "INSERT INTO items (title, added, level) VALUES ('kept before', 5, '2')",
            [],
        )
        .expect("an item is kept");
    }
    let mut store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    store
        .add(
            &store::First {
                project: Some("two".to_string()),
                ..first("added now", "1", &[ItemNumber(1)])
            },
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added, depending on the one kept before");
    let items = store.items().expect("the items are read");
    assert_eq!(items[0].project, None);
    assert_eq!(items[1].project.as_deref(), Some("two"));
    assert_eq!(items[1].first.project.as_deref(), Some("two"));
    assert_eq!(items[1].depends_on, [ItemNumber(1)]);
}

// An item kept before items could continue a branch or a pull request continues nothing: it is opened with none, and
// an item added beside it keeps what it continues.
#[test]
fn an_item_kept_before_items_could_continue_anything_is_opened_continuing_nothing() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        first_schema_in(&file);
        migrate_before(&file, "202611221200");
        assert_eq!(done(&db.path), done_before("202611221200"));
        file.execute(
            "INSERT INTO items (title, added, level, project) VALUES ('kept before', 5, '2', 'one')",
            [],
        )
        .expect("an item is kept");
    }
    let mut store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    store
        .add(
            &store::First {
                continues: Some(store::Continues::Pull(226)),
                ..first("added now", "1", &[ItemNumber(1)])
            },
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    let items = store.items().expect("the items are read");
    assert_eq!(items[0].continues, None);
    assert_eq!(items[0].first.continues, None);
    assert_eq!(items[1].continues, Some(store::Continues::Pull(226)));
}

// Each opening has at least one earlier migration to undo. Reuse one database, advancing only when the bad row
// has been taken out. A refusal must say which table could not be read, even when the row is not a dependency,
// no reply needs its outline or there is no work to join to the talk.
#[test]
fn a_bad_change_outline_or_talk_stops_the_migrations_and_leaves_every_table_and_name_as_it_was() {
    let file = Connection::open_in_memory().expect("a database in memory");
    file.pragma_update(None, "foreign_keys", "ON")
        .expect("the keys are enforced");
    first_schema_in(&file);
    migrate_before(&file, "202611261400");
    file.execute_batch(
        "INSERT INTO items (number, title, added) VALUES (1, 'one', 1), (2, 'two', 2);
         INSERT INTO works (number, item, flow, added) VALUES (1, 1, 'judged', 1);",
    )
    .expect("one item has a work and the other lacks one");
    let try_open = |table: &'static str| {
        let before = dump_of(&file);
        let fault = {
            let tx = file.unchecked_transaction().expect("the opening begins");
            store::bring(&tx, &store::known(), None).err()
        };
        assert_eq!(dump_of(&file), before, "after a fault in {table}");
        (table, fault)
    };
    file.execute_batch(r#"INSERT INTO item_changes (item, n, at, change) VALUES (1, 1, 2, '{"Title":false}');"#)
        .expect("the title has the wrong type");
    let change = try_open("item_changes");
    file.execute_batch(
        "DELETE FROM item_changes;
         INSERT INTO flows (version, name, files, outline) VALUES ('a', 'judged', '{}', '{');
         INSERT INTO on_flow (work, at, version) VALUES (1, 1, 'a');",
    )
    .expect("the work used a flow whose outline is incomplete");
    let outline = try_open("flows");
    file.execute_batch("DELETE FROM on_flow; DELETE FROM flows;")
        .expect("the bad outline is removed");
    migrate_before(&file, "202611281200");
    file.execute_batch("INSERT INTO item_talk (item, n, at, who, after, text) VALUES (2, 1, 3, 'Owner', 0, 'Hi');")
        .expect("a message is kept without a work");
    let talk = try_open("item_talk");
    let failures: Vec<_> = [change, outline, talk]
        .into_iter()
        .filter(|(table, fault)| !matches!(fault, Some(Fault::Value { table: source, .. }) if source == table))
        .collect();
    assert!(failures.is_empty(), "wrong or missing refusals: {failures:?}");
}

#[test]
fn a_migration_that_fails_leaves_the_file_as_it_was() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("the database opens");
    // A file of the first schema whose table of pauses is not the one the migration remakes.
    file.execute_batch("CREATE TABLE migrations (name TEXT PRIMARY KEY); CREATE TABLE pauses (x INTEGER);")
        .expect("the database is made");
    drop(file);
    let before = dump(&db.path);
    assert!(matches!(Store::open(&db.path), Err(Fault::Database(_))));
    assert_eq!(dump(&db.path), before);
    // The copy taken before it holds the file as it was too.
    let copies = before_migration::copies(&before_migration::dir(&db.path)).expect("the copies are listed");
    assert_eq!(copies.len(), 1);
    assert_eq!(dump(&copies[0]), before);
}

// Save the files as a stopped process would leave them, then roll back in the source database.
fn interrupted_copy(source: &Db, tx: rusqlite::Transaction<'_>) -> Db {
    tx.cache_flush().expect("SQLite writes the uncommitted pages");
    let interrupted = Db::new();
    std::fs::copy(&source.path, &interrupted.path).expect("the database is copied");
    std::fs::copy(
        source.path.with_extension("db-journal"),
        interrupted.path.with_extension("db-journal"),
    )
    .expect("the rollback journal is copied");
    tx.rollback().expect("the source transaction rolls back");
    assert!(
        std::fs::read(&interrupted.path).expect("the uncommitted database is read")
            != std::fs::read(&source.path).expect("the committed database is read"),
        "the interrupted file must contain uncommitted pages"
    );
    interrupted
}

#[test]
fn opening_recovers_an_interrupted_migration_before_taking_its_backup_and_retrying() {
    let source = Db::new();
    let file = Connection::open(&source.path).expect("the database opens");
    first_schema_in(&file);
    let stop = "202612160509";
    migrate_before(&file, stop);
    let tx = file.unchecked_transaction().expect("the migration starts");
    store::bring(&tx, &store::known(), None).expect("the migrations run without committing");
    let interrupted = interrupted_copy(&source, tx);

    interrupted.open();
    let copies = before_migration::copies(&before_migration::dir(&interrupted.path)).expect("the copies are listed");
    assert_eq!(copies.len(), 1);
    assert_eq!(done(&copies[0]), done_before(stop));
    assert_eq!(done(&interrupted.path), all_migrations());
}

#[test]
fn an_interrupted_conversion_is_read_only_on_checks_and_matches_sqlite_recovery_on_refusal() {
    check_conversion(false);
}

fn check_conversion(link: bool) {
    fn files(db: &Db) -> BTreeMap<std::ffi::OsString, Vec<u8>> {
        std::fs::read_dir(db.path.parent().expect("a directory"))
            .expect("the directory is read")
            .map(|entry| {
                let entry = entry.expect("an entry");
                (entry.file_name(), std::fs::read(entry.path()).expect("a file"))
            })
            .collect()
    }
    let source = Db::new();
    let file = Connection::open(&source.path).expect("the database opens");
    first_schema_with_old_migration_number(&file);
    file.execute("INSERT INTO items (title, added) VALUES ('kept', 1)", [])
        .expect("an item is committed");
    let committed = dump_of(&file);
    let tx = file.unchecked_transaction().expect("the write starts");
    tx.execute_batch(
        "UPDATE items SET title = 'uncommitted';
         DROP TABLE schema_version;
         CREATE TABLE migrations (name TEXT PRIMARY KEY);",
    )
    .expect("an item and the record change without committing");
    let interrupted = interrupted_copy(&source, tx);
    let before = files(&interrupted);
    let reference = Db::new();
    for (name, bytes) in &before {
        std::fs::write(reference.path.with_file_name(name), bytes).expect("a second untouched copy");
    }

    let alias = Db::new();
    let path = if link {
        #[cfg(unix)]
        std::os::unix::fs::symlink(&interrupted.path, &alias.path).expect("a file symlink");
        &alias.path
    } else {
        &interrupted.path
    };
    let scratch = TempDir::new().expect("a directory for the reads");
    let works = Store::read_works(path, scratch.path()).err();
    assert!(files(&interrupted) == before, "reading works changed the files");
    assert_eq!(std::fs::read_dir(scratch.path()).expect("scratch is listed").count(), 0);
    let accounts = Store::read_accounts(path, scratch.path()).err();
    assert!(files(&interrupted) == before, "reading accounts changed the files");
    assert_eq!(std::fs::read_dir(scratch.path()).expect("scratch is listed").count(), 0);
    if link {
        assert_eq!(
            std::fs::read_dir(alias.path.parent().expect("a directory"))
                .expect("the directory is listed")
                .count(),
            1
        );
        assert!(alias.path.is_symlink());
    }
    assert!(
        matches!(works, Some(Fault::Database(_))) && matches!(accounts, Some(Fault::Database(_))),
        "works {works:?}, accounts {accounts:?}"
    );

    // Only the writable opening permits rollback. Compare it with recovery of the same stationary files.
    assert_eq!(dump(&reference.path), committed);
    let recovered = files(&reference);
    assert!(recovered != before, "SQLite did not need to recover the files");
    assert_eq!(Store::open(path).err(), Some(Fault::NoMigrationRecord));
    assert!(!before_migration::dir(&interrupted.path).exists());
    assert!(
        files(&interrupted) == recovered,
        "the files differ from plain SQLite recovery"
    );
}

#[cfg(unix)]
#[test]
fn checks_through_a_file_symlink_see_the_interrupted_conversion() {
    check_conversion(true);
}

/// A file made with the first version of the schema, which holds one item.
fn made_with_the_first_version(path: &Path) {
    let file = Connection::open(path).expect("the database opens");
    first_schema_in(&file);
    file.execute("INSERT INTO items (number, title, added) VALUES (1, 'kept', 1)", [])
        .expect("an item is kept");
}

/// The names of these files.
fn names(files: &[PathBuf]) -> Vec<String> {
    (files.iter())
        .map(|f| f.file_name().expect("a file's name").to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_file_that_lacks_migrations_is_copied_whole_before_it_is_migrated() {
    let db = Db::new();
    made_with_the_first_version(&db.path);
    let before = dump(&db.path);
    let dir = before_migration::dir(&db.path);
    assert!(
        before_migration::copies(&dir)
            .expect("the copies are listed")
            .is_empty()
    );
    db.open();
    assert_eq!(done(&db.path), all_migrations());
    // The copy is the file as it stood, and its name says how many migrations had been done to it.
    let copies = before_migration::copies(&dir).expect("the copies are listed");
    assert_eq!(names(&copies), ["before-migration-000001-done0.sqlite"]);
    assert_eq!(dump(&copies[0]), before);
    // Opened again, current, it is not copied again.
    db.open();
    assert_eq!(before_migration::copies(&dir).expect("the copies are listed").len(), 1);
}

#[test]
fn the_newest_copies_taken_before_a_migration_are_kept_and_no_other_file_is_removed() {
    let db = Db::new();
    made_with_the_first_version(&db.path);
    let dir = before_migration::dir(&db.path);
    std::fs::create_dir_all(&dir).expect("the directory of the copies is made");
    // Copies of earlier migrations, two more than are kept, the first of them named as they were before the migrations
    // had names, by the version of the old numbering; and a daily copy, which is not one of them.
    let earlier = before_migration::KEEP as u64 + 2;
    let old_form = 4;
    let named = |n: u64| {
        if n <= old_form {
            format!("before-migration-{n:06}-v1.sqlite")
        } else {
            format!("before-migration-{n:06}-done0.sqlite")
        }
    };
    for n in 1..=earlier {
        std::fs::write(dir.join(named(n)), b"").expect("a copy is put there");
    }
    let daily = dir.join("store-0000000000001.sqlite.gz");
    std::fs::write(&daily, b"").expect("a daily copy is put there");
    db.open();
    // The new copy is numbered after the last, and the oldest go until the newest are left.
    let kept = names(&before_migration::copies(&dir).expect("the copies are listed"));
    let oldest = earlier + 2 - before_migration::KEEP as u64;
    let expected: Vec<String> = (oldest..=earlier + 1).map(named).collect();
    assert_eq!(kept.len(), before_migration::KEEP);
    assert_eq!(kept, expected);
    assert!(daily.exists());
}

// The copies taken before a migration are numbered and pruned from the list of the directory, which a directory that
// cannot be listed gives wrongly as none: it is a fault naming the directory, and a path that is no directory is one.
// Fails where such a directory is taken as holding no copy.
#[test]
fn a_directory_of_copies_that_cannot_be_listed_is_a_fault_naming_it_and_not_a_directory_of_none() {
    let db = Db::new();
    let not_a_directory = db.path.with_file_name("a-file-where-the-copies-should-be");
    std::fs::write(&not_a_directory, b"").expect("a file is put there");
    match before_migration::copies(&not_a_directory) {
        Err(store::Fault::Database(why)) => assert!(
            why.starts_with("the copy before the migration, ") && why.contains("a-file-where-the-copies-should-be"),
            "{why}"
        ),
        other => panic!("not a fault of the database: {other:?}"),
    }
    let missing = db.path.with_file_name("no-such-directory");
    assert_eq!(before_migration::copies(&missing), Ok(Vec::new()));
}

// Reference: `db/schema.sql` says `works` of `stops` is `Held` or `GoOn` and defaults to `Held`. In a new file and in a
// file migrated from before the column, a stop kept with any other word is refused by the database, one kept with no
// choice reads as `Held`, and `GoOn` is kept. Fails where the migration's column has no `CHECK` (a word the store cannot
// read back would then stop every start) or has another default. Milliseconds.
#[test]
fn the_choice_for_the_works_kept_with_a_stop_is_one_of_two_words_in_a_new_file_and_a_migrated_one() {
    let (old, new) = (Db::new(), Db::new());
    drop(new.open());
    {
        let file = Connection::open(&old.path).expect("the database opens");
        first_schema_in(&file);
        migrate_before(&file, "202612111000");
    }
    drop(old.open());
    for db in [&new, &old] {
        let file = Connection::open(&db.path).expect("the database opens");
        assert!(
            file.execute("INSERT INTO stops (what, time, works) VALUES ('Asked', 1, 'Maybe')", [])
                .is_err(),
            "a word that is no choice is kept"
        );
        file.execute("INSERT INTO stops (what, time) VALUES ('Asked', 2)", [])
            .expect("a stop with no choice is kept");
        file.execute("INSERT INTO stops (what, time, works) VALUES ('Now', 3, 'GoOn')", [])
            .expect("a stop with the works going on is kept");
        let kept =
            [(StopAct::Asked, 2, OnRestart::Held), (StopAct::Now, 3, OnRestart::GoOn)].map(|(what, at, works)| {
                StopRecord {
                    what,
                    at: Time(at),
                    works,
                }
            });
        assert_eq!(db.open().stops(), Ok(kept.to_vec()));
    }
}

#[test]
fn a_lone_wal_with_the_committed_record_is_read_without_leaving_shared_memory() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("open");
    file.execute_batch("PRAGMA journal_mode=wal; PRAGMA wal_autocheckpoint=0;")
        .expect("a WAL");
    file.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .expect("keep WAL");
    first_schema_with_old_migration_number(&file);
    drop(file);
    let target = Db::new();
    let wal = target.path.with_extension("db-wal");
    std::fs::copy(&db.path, &target.path).expect("copy closed main");
    std::fs::copy(db.path.with_extension("db-wal"), &wal).expect("copy closed WAL");
    let main = std::fs::read(&target.path).expect("main");
    let log = std::fs::read(&wal).expect("log");
    assert!(!log.is_empty());
    let scratch = TempDir::new().expect("scratch");
    assert_eq!(
        Store::read_accounts(&target.path, scratch.path()).err(),
        Some(Fault::NoMigrationRecord)
    );
    assert_eq!(Store::open(&target.path).err(), Some(Fault::NoMigrationRecord));
    assert!(std::fs::read(&target.path).expect("main") == main);
    assert!(std::fs::read(&wal).expect("WAL") == log);
    assert!(!target.path.with_extension("db-shm").exists());
    assert!(!before_migration::dir(&target.path).exists());
}

#[test]
fn a_work_committed_only_in_a_lone_wal_is_read_without_adding_files() {
    let db = Db::new();
    let store = db.open();
    assert_eq!(store.works(), Ok(vec![]));
    drop(store);
    let writer = Connection::open(&db.path).expect("a writer opens the current database");
    writer
        .pragma_update(None, "wal_autocheckpoint", 0)
        .expect("the WAL will not be checkpointed");
    writer
        .set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .expect("the writer will leave the WAL when it closes");
    writer
        .execute_batch(
            "BEGIN; INSERT INTO items (number, title, added) VALUES (1, 'kept', 1);
         INSERT INTO works (number, item, flow, added) VALUES (1, 1, 'judged', 1); COMMIT;",
        )
        .expect("the work is committed to the WAL");
    drop(writer);
    let target = Db::new();
    let wal = target.path.with_extension("db-wal");
    std::fs::copy(&db.path, &target.path).expect("copy the closed main file");
    std::fs::copy(db.path.with_extension("db-wal"), &wal).expect("copy the closed WAL");
    let main = std::fs::read(&target.path).expect("the main file is read");
    let log = std::fs::read(&wal).expect("the WAL is read");
    let scratch = TempDir::new().expect("a directory for the read");

    assert_eq!(
        Store::read_works(&target.path, scratch.path()),
        Ok(vec![store::WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "judged".to_string(),
            added: Time(1),
        }])
    );
    assert!(std::fs::read(&target.path).expect("the main file is read") == main);
    assert!(std::fs::read(&wal).expect("the WAL is read") == log);
    let listed = std::fs::read_dir(target.path.parent().expect("a database directory"))
        .expect("the database directory is read")
        .map(|entry| entry.expect("an entry").file_name())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        listed,
        [target.path, wal]
            .map(|path| path.file_name().expect("a file name").to_owned())
            .into()
    );
    assert_eq!(std::fs::read_dir(scratch.path()).expect("scratch is listed").count(), 0);
}
