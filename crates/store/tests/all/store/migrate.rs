//! The migrations the store goes by: each is found by its name, the store records the name of each one done, a
//! database that lacks names is brought to the schema by the migrations of those names in the order of the names, and
//! one that holds a name the program does not have, or has tables and no record, is refused. Also the one bridge from
//! the numbering the migrations had before the names, and what the build holds of the directory of the migrations.

use store::{Backups, Fault, LEGACY_LAST, Migration, Observations, Talks, before_migration, bring};

use super::opening::{all_migrations, bring_in_one_transaction, done, first_schema_in, shape};
use super::*;

// A list of migrations to try the rules on, which are written without the program's own: `c` needs what `b` makes, so
// that it fails where it is done before it, and has a step that notes it was done.
const A: Migration = Migration {
    name: "202601010100-make-a.sql",
    sql: "CREATE TABLE a (x INTEGER);",
    then: None,
};
const B: Migration = Migration {
    name: "202601010200-make-b.sql",
    sql: "CREATE TABLE b (x INTEGER); INSERT INTO b VALUES (1);",
    then: None,
};
const C: Migration = Migration {
    name: "202601010300-add-to-b.sql",
    sql: "INSERT INTO b VALUES (2);",
    then: Some(note_c),
};
const D: Migration = Migration {
    name: "202601010400-make-d.sql",
    sql: "CREATE TABLE d (x INTEGER);",
    then: None,
};

fn note_c(db: &Connection) -> Result<(), Fault> {
    db.execute("INSERT INTO steps (note) VALUES ('c')", [])?;
    Ok(())
}

/// A database that holds these tables and a record of these migrations done.
fn holding(tables: &str, record: &[&str]) -> Connection {
    let db = Connection::open_in_memory().expect("a database in memory");
    db.execute_batch(&format!(
        "CREATE TABLE migrations (name TEXT PRIMARY KEY); CREATE TABLE steps (note TEXT); {tables}"
    ))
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

// A database that has done a, b and d lacks c, which comes before d by its name: it is done, after b and before nothing
// else, with its step, and the record holds all four. The list is given in no order. Fails where a migration is done
// only if it sorts after every one done, where the list is taken as it is given, or where a step is left out.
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
    // `c` ran after `b` made its table, and its step ran once.
    assert_eq!(
        column(&db, "SELECT x FROM b ORDER BY rowid"),
        ["Integer(1)", "Integer(2)"]
    );
    assert_eq!(column(&db, "SELECT note FROM steps"), ["Text(\"c\")"]);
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
    assert!(column(&db, "SELECT note FROM steps").is_empty());
}

// A database whose record holds every name there is has nothing done again: each of these would fail if it were.
#[test]
fn a_database_that_has_done_every_migration_has_none_done_again() {
    let db = holding(
        "CREATE TABLE a (x INTEGER); CREATE TABLE b (x INTEGER); CREATE TABLE d (x INTEGER);",
        &[A.name, B.name, C.name, D.name],
    );
    bring(&db, &[A, B, C, D], None).expect("nothing is done");
    assert!(column(&db, "SELECT note FROM steps").is_empty());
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
        ["Text(\"a\")", "Text(\"migrations\")", "Text(\"steps\")"]
    );
}

#[test]
fn a_database_with_tables_and_no_record_is_refused_by_the_migrations() {
    let db = Connection::open_in_memory().expect("a database in memory");
    db.execute_batch("CREATE TABLE elsewhere (x INTEGER);")
        .expect("the table is made");
    assert_eq!(bring(&db, &[A], None), Err(Fault::NoMigrationRecord));
}

/// A file with the first schema at version 1, as the program kept it before the migrations had names.
fn first_schema(path: &Path) -> Connection {
    let file = Connection::open(path).expect("the database opens");
    first_schema_in(&file);
    file
}

/// Brings the file by the migrations before the `done`th.
fn brought_before(file: &Connection, done: usize) {
    let known = store::known();
    let stop = known.get(done).map(|m| m.name);
    bring_in_one_transaction(file, stop);
}

/// A file made as the program kept it before the migrations had names: the first schema, brought by the migrations
/// before the `done`th, with the version `done + 1` in place of the record of the names.
fn made_with_the_old_numbering(path: &Path, done: usize) {
    let file = first_schema(path);
    brought_before(&file, done);
    to_the_old_numbering(&file, done);
}

/// A file brought by the migrations before the `done`th given the version `done + 1` in place of the record of the
/// names.
fn to_the_old_numbering(file: &Connection, done: usize) {
    file.execute_batch(&format!(
        "DROP TABLE migrations; CREATE TABLE schema_version (version INTEGER PRIMARY KEY); \
         INSERT INTO schema_version VALUES ({});",
        done + 1
    ))
    .expect("the old numbering is put back");
}

// A file with the version v has done the first v - 1 migrations: opened, it is given those names and no more, so that
// it is brought to what a new file is by the rest, and the copy taken is the file as it was. Two files are opened
// through the store, because each opening runs every migration the file lacks and costs more with each migration added:
// one that has done 16, which brings the four migrations that carry a step of the store after the bridge in the
// opening's one transaction, and so fails where the bridge gives a set other than the names it records; and one that
// has done 49, the last version of the old numbering and the file the installation had, where the copy is taken at the
// end of the old numbering. The names each version is given and the version's table taken away, for every version
// there is, are held by `each_version_of_the_old_numbering_is_given_the_first_names_before_it_and_no_other`; the
// opening of a file of the first version, its copy and its second opening by
// `a_file_that_lacks_migrations_is_copied_whole_before_it_is_migrated`; and the way from each migration to the current
// schema by `a_file_before_each_of_the_migrations_is_brought_to_the_current_one_as_it_is_opened`. One file is brought
// from the first schema through the versions in turn, and each old file is a copy of it as it stood at its version.
#[test]
fn a_file_with_a_version_of_the_old_numbering_is_given_the_names_the_migrations_of_that_version_had_done() {
    let new = Db::new();
    new.open();
    let current = shape(&new.path);
    let through = Db::new();
    let brought = first_schema(&through.path);
    for done_before in [16, 49] {
        brought_before(&brought, done_before);
        let old = Db::new();
        std::fs::copy(&through.path, &old.path).expect("the file is copied");
        to_the_old_numbering(&Connection::open(&old.path).expect("the database opens"), done_before);
        let before = dump(&old.path);
        old.open();
        assert_eq!(done(&old.path), all_migrations(), "from {done_before} done");
        let kept = dump(&old.path);
        assert!(
            !kept.contains_key("schema_version"),
            "from {done_before} done the version is still there"
        );
        assert_eq!(shape(&old.path), current, "from {done_before} done");
        // The copy taken is the file as it was, and its name says how many migrations had been done to it.
        let copies = before_migration::copies(&before_migration::dir(&old.path)).expect("the copies are listed");
        assert_eq!(copies.len(), 1, "from {done_before} done");
        assert!(
            copies[0]
                .to_string_lossy()
                .ends_with(&format!("-000001-done{done_before}.sqlite")),
            "{copies:?}"
        );
        assert_eq!(dump(&copies[0]), before, "from {done_before} done");
        // Opened again it is as it is.
        old.open();
        assert_eq!(dump(&old.path), kept, "from {done_before} done, opened again");
    }
}

// A file that lacks the name of a migration the program has is copied before it is brought to it, as one of the old
// numbering is, and the copy says how many had been done. The file is made as it was before the last migration by the
// migrations before it, whatever the last one makes, so that a work that adds a migration changes nothing here.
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
    // A file of the old numbering, which only the store's opening brings to the record of the names.
    let old = Db::new();
    made_with_the_old_numbering(&old.path, 10);
    assert_eq!(
        open_each(&old.path),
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
    assert!(files.len() >= 49, "{files:?}");
    assert_eq!(store::migration_names(), files);
    // What the program held when the migrations were numbered: the first 49, of which the last is `LEGACY_LAST`.
    let old: Vec<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|name| *name <= LEGACY_LAST)
        .collect();
    assert_eq!(old.len(), 49);
    assert_eq!(old.last().copied(), Some(LEGACY_LAST));
}

// The steps that go with migrations are those of the four that had them when the migrations were numbered, each by the
// name of a migration the program holds: a name misspelled in the table of the steps would leave its migration with no
// step and its rows not carried across, and a migration added later has none. Fails where a step is by a name the
// program does not hold, or where one is added.
#[test]
fn the_steps_that_go_with_migrations_are_those_of_four_of_the_first_migrations() {
    let expected = [
        "202611151600-say-whether-a-version-holds-anything.sql",
        "202611261700-keep-the-main-dependency-of-each-item.sql",
        "202611281200-keep-what-the-owner-follows-and-clears-in-place-of-what-the-owner-read.sql",
        "202611281510-place-each-message-of-a-talk-in-the-order-of-its-items-work.sql",
    ];
    let names = store::migration_names();
    for name in expected {
        assert!(names.contains(&name), "{name} is not a migration of the program");
        assert!(name <= LEGACY_LAST, "{name} is not one of the first");
    }
    let with_a_step: Vec<&str> = (store::known().iter())
        .filter(|migration| migration.then.is_some())
        .map(|migration| migration.name)
        .collect();
    assert_eq!(with_a_step, expected);
}
