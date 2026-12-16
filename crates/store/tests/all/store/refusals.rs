//! A refused file is left byte for byte as it was. A new or current file needs no copy.

use store::{Fault, before_migration};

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
