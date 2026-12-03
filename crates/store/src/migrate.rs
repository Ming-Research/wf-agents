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
//! A migration is SQL alone. The four that also carry rows across by a step of the store ([`STEPS`]) are the ones of
//! the days before the names; a need that SQL cannot meet is a question of design, not a line there.
//!
//! The bridge from the numbering the migrations had before the names ([`bridge`]) is for the database the installation
//! already had, and for the copies of it taken before. It goes, together with [`STEPS`], [`LEGACY_LAST`], and the table
//! `schema_version` that the tests' first schema (`tests/all/store/schema-1.sql`) makes, when no database or copy that
//! holds a version number is to be opened any more.

use std::collections::BTreeSet;

use rusqlite::{Connection, OptionalExtension};

use crate::{Fault, SCHEMA, mains, tables};

mod built {
    include!(concat!(env!("OUT_DIR"), "/migrations.rs"));
}

/// A step of the store after a migration's SQL.
pub type Step = fn(&Connection) -> Result<(), Fault>;

/// A migration: its name, the SQL that brings a database one migration further, and the step of the store that runs
/// after it, where it has one.
#[derive(Clone, Copy)]
pub struct Migration {
    pub name: &'static str,
    pub sql: &'static str,
    pub then: Option<Step>,
}

/// The last migration made before the migrations had names for the store to go by: a database with the version `v` of
/// the old numbering has done the first `v - 1` migrations up to this one, in the order of their names.
pub const LEGACY_LAST: &str = "202611301400-keep-what-the-engine-read-of-the-nightly-workflows.sql";

/// How many migrations there are up to [`LEGACY_LAST`], the last version of the old numbering being one more.
const LEGACY_COUNT: usize = 49;

/// The steps of the store that go with the migrations of the old numbering, by the name of the migration, which a test
/// holds to the names the build lists. No migration is added to it.
const STEPS: &[(&str, Step)] = &[
    (
        "202611151600-say-whether-a-version-holds-anything.sql",
        tables::fill_empty,
    ),
    ("202611261700-keep-the-main-dependency-of-each-item.sql", mains::mark),
    (
        "202611281200-keep-what-the-owner-follows-and-clears-in-place-of-what-the-owner-read.sql",
        tables::follow_what_has_unread_replies,
    ),
    (
        "202611281510-place-each-message-of-a-talk-in-the-order-of-its-items-work.sql",
        tables::place_the_talks_messages,
    ),
];

/// The table of the migrations done, as the schema makes it: the same, for a database that has the version numbering
/// and not this table yet.
const RECORD: &str = "CREATE TABLE migrations (name TEXT PRIMARY KEY)";

/// Every migration there is, in the byte order of the names.
pub fn known() -> Vec<Migration> {
    built::MIGRATION_FILES
        .iter()
        .map(|&(name, sql)| Migration {
            name,
            sql,
            then: STEPS.iter().find(|(step, _)| *step == name).map(|&(_, then)| then),
        })
        .collect()
}

/// The names of the migrations there are, in the byte order.
pub fn names() -> Vec<&'static str> {
    built::MIGRATION_FILES.iter().map(|&(name, _)| name).collect()
}

/// What a database says of what was done to it.
enum Record {
    /// It has nothing at all.
    Empty,
    /// It has tables and the table of the migrations done, with these names.
    Names(BTreeSet<String>),
    /// It has the version of the old numbering and no table of the migrations done.
    Version(u32),
    /// It has tables and neither.
    Unrecorded,
}

fn has_table(db: &Connection, name: &str) -> Result<bool, Fault> {
    Ok(db.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |row| row.get(0),
    )?)
}

fn record(db: &Connection) -> Result<Record, Fault> {
    let objects: u64 = db.query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0))?;
    if objects == 0 {
        return Ok(Record::Empty);
    }
    if has_table(db, "migrations")? {
        let mut query = db.prepare("SELECT name FROM migrations")?;
        let names = query.query_map([], |row| row.get::<_, String>(0))?;
        return Ok(Record::Names(names.collect::<Result<_, _>>()?));
    }
    if has_table(db, "schema_version")? {
        let version: Option<u32> = db
            .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
            .optional()?;
        // A version table with no row says nothing of what was done: it is a database with no record, refused as one.
        return Ok(match version {
            Some(version) => Record::Version(version),
            None => Record::Unrecorded,
        });
    }
    Ok(Record::Unrecorded)
}

/// How many migrations the database says were done to it; none where it says nothing of them.
pub(crate) fn done_count(db: &Connection) -> Result<Option<usize>, Fault> {
    Ok(match record(db)? {
        Record::Names(done) => Some(done.len()),
        Record::Version(version) => Some((version as usize).saturating_sub(1)),
        Record::Empty | Record::Unrecorded => None,
    })
}

/// How many migrations a database made earlier has done, where opening it is to change it and not to refuse it; none
/// for a new or a current one, and for one that is refused.
pub(crate) fn to_do(db: &Connection, known: &[Migration]) -> Result<Option<usize>, Fault> {
    Ok(match record(db)? {
        Record::Names(done) => {
            let unknown = done.iter().any(|name| !known.iter().any(|m| m.name == name.as_str()));
            (!unknown && !known.iter().all(|m| done.contains(m.name))).then_some(done.len())
        }
        Record::Version(version) => match (version as usize).checked_sub(1) {
            Some(done) if done <= legacy(known).len() => Some(done),
            _ => None,
        },
        Record::Empty | Record::Unrecorded => None,
    })
}

/// The migrations of the old numbering, in the order of their names.
fn legacy(known: &[Migration]) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = known
        .iter()
        .map(|m| m.name)
        .filter(|name| *name <= LEGACY_LAST)
        .collect();
    names.sort_unstable();
    names
}

/// Records the migrations of a database that has the version of the old numbering: the first `version - 1` of the old
/// ones are done, and the table of the version gives way to the table of the migrations done.
fn bridge(db: &Connection, known: &[Migration], version: u32) -> Result<BTreeSet<String>, Fault> {
    let old = legacy(known);
    if old.len() != LEGACY_COUNT {
        return Err(Fault::Database(format!(
            "the program has {} migrations up to {LEGACY_LAST}, and the old numbering has {LEGACY_COUNT}",
            old.len()
        )));
    }
    let done = match (version as usize).checked_sub(1) {
        Some(done) if done <= old.len() => done,
        _ => return Err(Fault::SchemaVersion(version)),
    };
    db.execute_batch(RECORD)?;
    for name in &old[..done] {
        db.execute("INSERT INTO migrations (name) VALUES (?1)", [name])?;
    }
    db.execute_batch("DROP TABLE schema_version")?;
    Ok(old[..done].iter().map(|name| name.to_string()).collect())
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
        Record::Version(version) => bridge(db, &known, version)?,
        Record::Unrecorded => return Err(Fault::NoMigrationRecord),
    };
    let unknown: Vec<String> = (done.iter())
        .filter(|name| !known.iter().any(|m| m.name == name.as_str()))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        return Err(Fault::UnknownMigrations(unknown));
    }
    for migration in known.iter().filter(|m| !done.contains(m.name)) {
        if stop_before.is_some_and(|stop| migration.name >= stop) {
            break;
        }
        db.execute_batch(migration.sql)?;
        if let Some(then) = migration.then {
            then(db)?;
        }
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
    let unknown: Vec<String> = (done.iter())
        .filter(|name| !known.iter().any(|m| m.name == name.as_str()))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        return Err(Fault::UnknownMigrations(unknown));
    }
    let lacking: Vec<String> = (known.iter())
        .filter(|m| !done.contains(m.name))
        .map(|m| m.name.to_string())
        .collect();
    if !lacking.is_empty() {
        return Err(Fault::MigrationsNotDone(lacking));
    }
    Ok(())
}
