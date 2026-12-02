//! The edges of opening by the names of the migrations: the bridge from the old numbering gives each version exactly the
//! names it had done, a file that is refused is left as it was down to its bytes, and a file that needs no change is not
//! copied.

use store::{Fault, before_migration, bring};

use super::*;

/// A way a file is made to be refused: what it is called, and what is done to a new file to make it so.
type Refusal = (&'static str, Box<dyn Fn(&Connection)>);

/// What a directory holds, every file and directory in it at any depth, by its path from the directory: a refused file
/// leaves nothing beside it that was not there.
fn listing(dir: &Path) -> BTreeSet<String> {
    fn walk(dir: &Path, from: &Path, into: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).expect("the directory is listed") {
            let path = entry.expect("an entry").path();
            into.insert(path.strip_prefix(from).expect("inside").display().to_string());
            if path.is_dir() {
                walk(&path, from, into);
            }
        }
    }
    let mut found = BTreeSet::new();
    walk(dir, dir, &mut found);
    found
}

fn names_recorded(db: &Connection) -> Vec<String> {
    let mut query = db
        .prepare("SELECT name FROM migrations ORDER BY name")
        .expect("the record is read");
    let rows = query.query_map([], |row| row.get(0)).expect("the record is read");
    rows.collect::<Result<_, _>>().expect("the record is read")
}

fn tables(db: &Connection) -> Vec<String> {
    let mut query = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .expect("the tables are listed");
    let rows = query.query_map([], |row| row.get(0)).expect("the tables are listed");
    rows.collect::<Result<_, _>>().expect("the tables are listed")
}

// Before the migrations had names, a database of the version `v` had done the first `v - 1` of the migrations in the
// list the program then held, the list being in the order of the names (the order of that list and of the names was
// compared when the names were introduced); opening one ran `MIGRATIONS[v - 1..]`. So a version gives the first `v - 1`
// names, for each version there was, and none but those: a name too many leaves a migration undone and one too few
// does a migration again. Each version is tried with no migration run (stopping before the first name), so that the
// record the bridge made is what is read.
#[test]
fn each_version_of_the_old_numbering_is_given_the_first_names_before_it_and_no_other() {
    let names = store::migration_names();
    let known = store::known();
    let last_version = names.iter().filter(|name| **name <= store::LEGACY_LAST).count() + 1;
    assert_eq!(last_version, 50);
    for version in 1..=last_version {
        let db = Connection::open_in_memory().expect("a database in memory");
        db.execute_batch(&format!(
            "CREATE TABLE schema_version (version INTEGER PRIMARY KEY); INSERT INTO schema_version VALUES ({version});"
        ))
        .expect("the version is written");
        bring(&db, &known, Some(names[0])).expect("the version is bridged");
        assert_eq!(names_recorded(&db), names[..version - 1], "version {version}");
        assert_eq!(tables(&db), ["migrations"], "version {version}");
    }
}

// A version the old numbering never reached is not a database of this program: the bridge refuses it and takes nothing
// away, the table of the version included.
#[test]
fn a_version_the_old_numbering_did_not_reach_is_refused_by_the_bridge_and_nothing_is_taken_away() {
    for version in [0, 51, 52, 4_000_000_000_u32] {
        let db = Connection::open_in_memory().expect("a database in memory");
        db.execute_batch(&format!(
            "CREATE TABLE schema_version (version INTEGER PRIMARY KEY); INSERT INTO schema_version VALUES ({version});"
        ))
        .expect("the version is written");
        assert_eq!(
            bring(&db, &store::known(), None),
            Err(Fault::SchemaVersion(version)),
            "version {version}"
        );
        assert_eq!(tables(&db), ["schema_version"], "version {version}");
    }
}

// A database whose version table holds no row says nothing of what was done: it is not read as version 0 or as a new
// one.
#[test]
fn a_version_table_with_no_row_is_a_database_with_no_record() {
    let db = Connection::open_in_memory().expect("a database in memory");
    db.execute_batch("CREATE TABLE schema_version (version INTEGER PRIMARY KEY);")
        .expect("the table is made");
    assert_eq!(bring(&db, &store::known(), None), Err(Fault::NoMigrationRecord));
    assert_eq!(tables(&db), ["schema_version"]);
}

// A file that is refused is as it was to its last byte, and nothing is made beside it, not a copy, a journal or a log:
// SQLite writes a rolled-back transaction nowhere. Of every way a file is refused.
#[test]
fn a_file_that_is_refused_is_the_same_bytes_and_has_nothing_made_beside_it() {
    let unknown = "209912312359-from-a-later-program.sql";
    let ways: Vec<Refusal> = vec![
        (
            "a name the program does not have",
            Box::new(move |file| {
                file.execute("INSERT INTO migrations (name) VALUES (?1)", [unknown])
                    .expect("a name is recorded");
            }),
        ),
        (
            "a name the program does not have, and the last one lacking",
            Box::new(move |file| {
                file.execute("INSERT INTO migrations (name) VALUES (?1)", [unknown])
                    .expect("a name is recorded");
                let last = store::migration_names().pop().expect("a migration");
                file.execute("DELETE FROM migrations WHERE name = ?1", [last])
                    .expect("a name is taken out");
            }),
        ),
        (
            "no record",
            Box::new(|file| {
                file.execute_batch("DROP TABLE migrations;")
                    .expect("the record is taken away");
            }),
        ),
        (
            "a version the program does not have",
            Box::new(|file| {
                file.execute_batch(
                    "DROP TABLE migrations; CREATE TABLE schema_version (version INTEGER PRIMARY KEY); \
                     INSERT INTO schema_version VALUES (999);",
                )
                .expect("the version is put in the place of the record");
            }),
        ),
    ];
    for (way, make) in ways {
        let db = Db::new();
        db.open();
        {
            let file = Connection::open(&db.path).expect("the database opens");
            make(&file);
        }
        let dir = db.path.parent().expect("a directory").to_path_buf();
        let (bytes, beside) = (std::fs::read(&db.path).expect("the file is read"), listing(&dir));
        assert!(Store::open(&db.path).is_err(), "{way}");
        assert_eq!(std::fs::read(&db.path).expect("the file is read"), bytes, "{way}");
        assert_eq!(listing(&dir), beside, "{way}");
    }
}

// What a refusal says is what the owner has to go by: it names each name the program does not have, in order.
#[test]
fn a_refusal_names_each_migration_the_program_does_not_have() {
    let db = Db::new();
    db.open();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        for name in ["209912312359-from-a-later-program.sql", "209912312358-from-another.sql"] {
            file.execute("INSERT INTO migrations (name) VALUES (?1)", [name])
                .expect("a name is recorded");
        }
    }
    let fault = Store::open(&db.path).err().expect("the file is refused");
    assert_eq!(
        fault,
        Fault::UnknownMigrations(vec![
            "209912312358-from-another.sql".to_string(),
            "209912312359-from-a-later-program.sql".to_string()
        ])
    );
    let said = fault.to_string();
    assert!(
        said.contains("209912312358-from-another.sql") && said.contains("209912312359-from-a-later-program.sql"),
        "{said}"
    );
}

// A copy is taken only where opening changes the file: a new file and a current one are not copied, however many times
// they are opened.
#[test]
fn a_new_file_and_a_current_one_are_not_copied() {
    let db = Db::new();
    let dir = before_migration::dir(&db.path);
    db.open();
    assert_eq!(before_migration::copies(&dir), Ok(vec![]));
    db.open();
    db.open();
    assert_eq!(before_migration::copies(&dir), Ok(vec![]));
    assert!(!dir.exists(), "a directory of copies was made for nothing");
}
