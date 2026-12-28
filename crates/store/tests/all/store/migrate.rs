//! The migrations the store goes by: each is found by its name, the store records the name of each one done, a
//! database that lacks names is brought to the schema by the migrations of those names in the order of the names, and
//! one that holds a name the program does not have, or has tables and no record, is refused. The build holds the
//! migration files in name order.

use store::{Backups, Fault, Migration, Observations, Talks, before_migration, bring};

use super::opening::{all_migrations, bring_in_one_transaction, done, first_schema_in, migration, shape};
use super::*;

// Migrations to try the rules on. `c` inserts into the table that `b` makes, so running `c` first fails.
const A: Migration = Migration {
    name: "202601010100-make-a.sql",
    sql: "CREATE TABLE a (x INTEGER);",
};
const B: Migration = Migration {
    name: "202601010200-make-b.sql",
    sql: "CREATE TABLE b (x INTEGER); INSERT INTO b VALUES (1);",
};
const C: Migration = Migration {
    name: "202601010300-add-to-b.sql",
    sql: "INSERT INTO b VALUES (2);",
};
const D: Migration = Migration {
    name: "202601010400-make-d.sql",
    sql: "CREATE TABLE d (x INTEGER);",
};

/// A database that holds these tables and a record of these migrations done.
fn holding(tables: &str, record: &[&str]) -> Connection {
    let db = Connection::open_in_memory().expect("a database in memory");
    db.execute_batch(&format!("CREATE TABLE migrations (name TEXT PRIMARY KEY); {tables}"))
        .expect("the tables are made");
    for name in record {
        db.execute("INSERT INTO migrations (name) VALUES (?1)", [name])
            .expect("a migration is recorded");
    }
    db
}

fn column(db: &Connection, sql: &str) -> Vec<String> {
    let mut query = db.prepare(sql).expect("the query is made");
    let rows = query
        .query_map([], |row| {
            row.get::<_, rusqlite::types::Value>(0).map(|v| format!("{v:?}"))
        })
        .expect("the rows are read");
    rows.collect::<Result<_, _>>().expect("the rows are read")
}

// A database with `a` and `d` done still needs `b` and `c`. Both must run in name order, although they sort before `d`
// and the caller gives them in the opposite order.
#[test]
fn a_migration_a_database_lacks_is_done_in_the_order_of_the_names_even_where_it_sorts_before_one_done() {
    let db = holding(
        "CREATE TABLE a (x INTEGER); CREATE TABLE d (x INTEGER);",
        &[A.name, D.name],
    );
    bring(&db, &[D, C, B, A], None).expect("the migrations are done");
    assert_eq!(
        column(&db, "SELECT name FROM migrations ORDER BY name"),
        [A, B, C, D].map(|m| format!("Text({:?})", m.name))
    );
    assert_eq!(
        column(&db, "SELECT x FROM b ORDER BY rowid"),
        ["Integer(1)", "Integer(2)"]
    );
}

#[test]
fn only_the_migrations_that_come_before_the_one_named_are_done() {
    let db = holding("CREATE TABLE a (x INTEGER);", &[A.name]);
    bring(&db, &[A, B, C, D], Some(C.name)).expect("the migrations are done");
    assert_eq!(
        column(&db, "SELECT name FROM migrations ORDER BY name"),
        [A, B].map(|m| format!("Text({:?})", m.name))
    );
    assert_eq!(column(&db, "SELECT x FROM b"), ["Integer(1)"]);
}

// A database whose record holds every name there is has nothing done again: each of these would fail if it were.
#[test]
fn a_database_that_has_done_every_migration_has_none_done_again() {
    let db = holding(
        "CREATE TABLE a (x INTEGER); CREATE TABLE b (x INTEGER); INSERT INTO b VALUES (1), (2); \
         CREATE TABLE d (x INTEGER);",
        &[A.name, B.name, C.name, D.name],
    );
    bring(&db, &[A, B, C, D], None).expect("nothing is done");
    assert_eq!(
        column(&db, "SELECT x FROM b ORDER BY rowid"),
        ["Integer(1)", "Integer(2)"]
    );
}

// A name the program does not have is a database another program made: it is refused naming it, with nothing of what
// the program has and the database lacks done to it. Fails where a missing migration is done first or the name is
// let by.
#[test]
fn a_database_that_holds_a_name_the_program_does_not_have_is_refused_and_nothing_is_done_to_it() {
    let db = holding(
        "CREATE TABLE a (x INTEGER);",
        &[A.name, "202601019999-from-another-program.sql"],
    );
    assert_eq!(
        bring(&db, &[A, B], None),
        Err(Fault::UnknownMigrations(vec![
            "202601019999-from-another-program.sql".to_string()
        ]))
    );
    assert_eq!(
        column(&db, "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name"),
        ["Text(\"a\")", "Text(\"migrations\")"]
    );
}

#[test]
fn a_database_with_tables_and_no_record_is_refused_by_the_migrations() {
    let db = Connection::open_in_memory().expect("a database in memory");
    db.execute_batch("CREATE TABLE elsewhere (x INTEGER);")
        .expect("the table is made");
    assert_eq!(bring(&db, &[A], None), Err(Fault::NoMigrationRecord));
}

// A file that lacks the last migration is copied before migration, and the copy names how many had been done.
// Running every migration before the last sets up the file even when another migration is added.
#[test]
fn a_file_that_lacks_the_name_of_the_last_migration_is_copied_and_brought_current() {
    let new = Db::new();
    new.open();
    let last = store::migration_names().pop().expect("a migration");
    let old = Db::new();
    {
        let file = Connection::open(&old.path).expect("the database opens");
        first_schema_in(&file);
        bring_in_one_transaction(&file, Some(last));
    }
    let before = dump(&old.path);
    assert_eq!(done(&old.path).len() + 1, all_migrations().len());
    old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    let copies = before_migration::copies(&before_migration::dir(&old.path)).expect("the copies are listed");
    assert_eq!(copies.len(), 1);
    assert!(
        copies[0]
            .to_string_lossy()
            .ends_with(&format!("-000001-done{}.sqlite", all_migrations().len() - 1)),
        "{copies:?}"
    );
    assert_eq!(dump(&copies[0]), before);
}

#[test]
fn a_check_base_stays_distinct_from_an_input_saved_before_the_migration() {
    let db = Db::new();
    db.open();
    {
        let mut file = Connection::open(&db.path).expect("the database opens");
        let before = file
            .transaction()
            .expect("the earlier schema and its data are made together");
        // Reverse the last schema change for this fixture. All earlier migrations have the shape they already gave it.
        before
            .execute("ALTER TABLE put_in DROP COLUMN adopted_main", [])
            .expect("the earlier column list is restored");
        assert_eq!(
            before
                .execute("DELETE FROM migrations WHERE name = ?1", [migration("202612280400")])
                .unwrap(),
            1
        );
        before
            .execute_batch(
                "INSERT INTO items (number, title, added, project) VALUES (1, 'The item', 1, 'one');
             INSERT INTO works (number, item, flow, added) VALUES (1, 1, 'engineer', 1);
             INSERT INTO moments (work, place, time) VALUES (1, 1, 1);
             INSERT INTO started (work, at, run, cell, because) VALUES (1, 1, 1, 'M5', '[]');
             INSERT INTO rounds (work, at, run) VALUES (1, 2, 1);
             INSERT INTO written (work, at, block, writer, matters, empty) VALUES (1, 3, 'main', 'Outside', 1, 0);
             INSERT INTO contents (work, block, version, content) VALUES (1, 'main', 3, 'Main is at m1.');
             INSERT INTO put_in (work, at, run, block, version) VALUES (1, 4, 1, 'main', 3);",
            )
            .expect("the earlier store keeps an ordinary main input");
        before.commit().expect("the earlier store is kept");
    }
    let number = WorkNumber(1);
    let run = RunId(1);
    let mut store = db.open();
    let mut work = store.load(number).expect("the migrated work loads");
    let at = work.tick();
    let confirmation = PutIn {
        run,
        block: "main".into(),
        version: Seq(3),
        at,
        adopted_main: true,
    };
    work.records.push_put_in(confirmation.clone());
    work.moments.push(Moment {
        from: at,
        at: Time(START),
        launch: None,
        applied: None,
    });
    store.save(number, &work).expect("the adoption is saved");
    drop(store);
    let loaded = db.open().load(number).expect("the saved work loads");
    let puts = loaded.records.put_in_of(run);
    assert_eq!(
        puts,
        [
            &PutIn {
                at: Seq(4),
                adopted_main: false,
                ..confirmation.clone()
            },
            &confirmation
        ]
    );
}

// The three connections other than the store's own open only a file that has done every migration there is and none
// else: the migrating is the store's, and a file that lacks a migration, holds one the program does not have or has no
// record of any is refused by each, with the fault that says which. Fails where one of them takes such a file.
#[test]
fn the_observations_the_copies_and_the_talks_open_only_a_file_that_has_done_the_migrations_there_are() {
    fn open_each(path: &Path) -> [Result<(), Fault>; 3] {
        [
            Observations::open(path).map(|_| ()),
            Backups::open(path).map(|_| ()),
            Talks::open(path).map(|_| ()),
        ]
    }
    let db = Db::new();
    db.open();
    assert_eq!(open_each(&db.path), [Ok(()), Ok(()), Ok(())]);
    let last = store::migration_names().pop().expect("a migration").to_string();
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute("DELETE FROM migrations WHERE name = ?1", [&last])
        .expect("the last migration is taken out of the record");
    let lacking = Fault::MigrationsNotDone(vec![last.clone()]);
    assert_eq!(
        open_each(&db.path),
        [Err(lacking.clone()), Err(lacking.clone()), Err(lacking)]
    );
    file.execute("INSERT INTO migrations (name) VALUES (?1)", [&last])
        .expect("it is put back");
    let unknown = "209912312359-from-a-later-program.sql";
    file.execute("INSERT INTO migrations (name) VALUES (?1)", [unknown])
        .expect("another is recorded");
    let found = Fault::UnknownMigrations(vec![unknown.to_string()]);
    assert_eq!(
        open_each(&db.path),
        [Err(found.clone()), Err(found.clone()), Err(found)]
    );
    let unrecorded = Db::new();
    Connection::open(&unrecorded.path)
        .expect("the database opens")
        .execute_batch("CREATE TABLE elsewhere (x INTEGER);")
        .expect("the table is made");
    assert_eq!(
        open_each(&unrecorded.path),
        [
            Err(Fault::NoMigrationRecord),
            Err(Fault::NoMigrationRecord),
            Err(Fault::NoMigrationRecord)
        ]
    );
}

// The program holds the files of the directory of the migrations, all of them, by their names in the byte order, the
// listing here being made without the build's own code. Fails where the build leaves a file out or takes the order
// from anywhere but the names.
#[test]
fn the_migrations_the_program_holds_are_the_files_of_the_directory_in_the_order_of_their_names() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../db/migrations");
    let mut files: Vec<String> = (std::fs::read_dir(&dir).expect("the directory is listed"))
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "the migration directory is empty");
    assert_eq!(store::migration_names(), files);
}
