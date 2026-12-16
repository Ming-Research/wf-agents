//! The migrations of the store, and bringing a database to the schema by them.
//!
//! The build lists the files of `db/migrations/` (`build.rs`), in the byte order of their names, and the store keeps in
//! the table `migrations` the name of each one done to a database, only adding to it. A new database is made with the
//! schema, which is what every migration comes to, and holds the name of each. A database made earlier is brought to
//! the schema by the migrations whose names it lacks, each in the order of the names, whether a name sorts before one
//! it has or after it: a work that adds a migration changes no list and no number, so two that each add one do not
//! meet. A database that holds the name of a migration the program does not have was made by another program and is
//! not opened, and neither is one that has tables and no record of what was done to them.
//!
//! New migrations consist of SQL alone. Four older migrations also use the store's Rust code to carry records into
//! their new tables before their names are recorded.

use std::collections::BTreeSet;

use rusqlite::Connection;

use crate::{Fault, SCHEMA, mains, tables};

mod built {
    include!(concat!(env!("OUT_DIR"), "/migrations.rs"));
}

/// A migration's name and SQL.
#[derive(Clone, Copy)]
pub struct Migration {
    pub name: &'static str,
    pub sql: &'static str,
}

impl Migration {
    fn apply(&self, db: &Connection) -> Result<(), Fault> {
        db.execute_batch(self.sql)?;
        match self.name {
            "202611151600-say-whether-a-version-holds-anything.sql" => tables::fill_empty(db),
            "202611261700-keep-the-main-dependency-of-each-item.sql" => mains::mark(db),
            "202611281200-keep-what-the-owner-follows-and-clears-in-place-of-what-the-owner-read.sql" => {
                tables::follow_what_has_unread_replies(db)
            }
            "202611281510-place-each-message-of-a-talk-in-the-order-of-its-items-work.sql" => {
                tables::place_the_talks_messages(db)
            }
            _ => Ok(()),
        }
    }
}

/// Every migration there is, in the byte order of the names.
pub fn known() -> Vec<Migration> {
    built::MIGRATION_FILES
        .iter()
        .map(|&(name, sql)| Migration { name, sql })
        .collect()
}

/// The names of the migrations there are, in the byte order.
pub fn names() -> Vec<&'static str> {
    built::MIGRATION_FILES.iter().map(|&(name, _)| name).collect()
}

/// What a database says of what was done to it.
pub(crate) enum Record {
    /// It has nothing at all.
    Empty,
    /// It has tables and the table of the migrations done, with these names.
    Names(BTreeSet<String>),
    /// It has objects and no table of the migrations done.
    Unrecorded,
}

pub(crate) fn record(db: &Connection) -> rusqlite::Result<Record> {
    let objects: u64 = db.query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0))?;
    if objects == 0 {
        return Ok(Record::Empty);
    }
    let has_record: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'migrations')",
        [],
        |row| row.get(0),
    )?;
    if !has_record {
        return Ok(Record::Unrecorded);
    }
    let mut query = db.prepare("SELECT name FROM migrations")?;
    let names = query.query_map([], |row| row.get::<_, String>(0))?;
    Ok(Record::Names(names.collect::<Result<_, _>>()?))
}

/// How many migrations the database says were done to it; none where it says nothing of them.
pub(crate) fn done_count(db: &Connection) -> Result<Option<usize>, Fault> {
    Ok(match record(db)? {
        Record::Names(done) => Some(done.len()),
        Record::Empty | Record::Unrecorded => None,
    })
}

/// Checks that a database can be opened. Gives the number of migrations done if it needs migrating, or none if it is
/// empty or current.
pub(crate) fn to_do(recorded: &Record, known: &[Migration]) -> Result<Option<usize>, Fault> {
    match recorded {
        Record::Names(done) => {
            check_known(done, known)?;
            Ok((!known.iter().all(|m| done.contains(m.name))).then_some(done.len()))
        }
        Record::Empty => Ok(None),
        Record::Unrecorded => Err(Fault::NoMigrationRecord),
    }
}

fn check_known(done: &BTreeSet<String>, known: &[Migration]) -> Result<(), Fault> {
    let unknown: Vec<String> = done
        .iter()
        .filter(|name| !known.iter().any(|m| m.name == name.as_str()))
        .cloned()
        .collect();
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(Fault::UnknownMigrations(unknown))
    }
}

/// Brings the database to the schema by the migrations in `known` that it lacks, each in the order of the names, and
/// makes one that has nothing with the schema, holding every name; or refuses it, changing nothing, where it holds
/// the name of a migration not in `known` or has tables and no record of any. With `stop_before`, only the lacking
/// migrations that come before that name are done: a test makes a database as it was before a migration by it. It is
/// run in one transaction.
pub fn bring(db: &Connection, known: &[Migration], stop_before: Option<&str>) -> Result<(), Fault> {
    let mut known = known.to_vec();
    known.sort_by_key(|m| m.name);
    let done = match record(db)? {
        Record::Empty => {
            db.execute_batch(SCHEMA)?;
            for migration in &known {
                db.execute("INSERT INTO migrations (name) VALUES (?1)", [migration.name])?;
            }
            return Ok(());
        }
        Record::Names(done) => done,
        Record::Unrecorded => return Err(Fault::NoMigrationRecord),
    };
    check_known(&done, &known)?;
    for migration in known.iter().filter(|m| !done.contains(m.name)) {
        if stop_before.is_some_and(|stop| migration.name >= stop) {
            break;
        }
        migration.apply(db)?;
        db.execute("INSERT INTO migrations (name) VALUES (?1)", [migration.name])?;
    }
    Ok(())
}

/// Refuses a database that is not at the schema of the program as it stands: one that holds the name of a migration the
/// program does not have, one that lacks the name of one it has, or one that holds no record of them. The store's other
/// connections to the file open by it, the migrating being the store's own.
pub(crate) fn check_current(db: &Connection) -> Result<(), Fault> {
    let known = known();
    let Record::Names(done) = record(db)? else {
        return Err(Fault::NoMigrationRecord);
    };
    check_known(&done, &known)?;
    let lacking: Vec<String> = (known.iter())
        .filter(|m| !done.contains(m.name))
        .map(|m| m.name.to_string())
        .collect();
    if !lacking.is_empty() {
        return Err(Fault::MigrationsNotDone(lacking));
    }
    Ok(())
}
