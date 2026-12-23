//! The records of the copies of the database: which were taken, which were uploaded off the machine, and what failed in
//! keeping them.
//!
//! They belong to no work and no decision of the engine reads them. The backup keeps these append-only records through
//! connections of its own, beside the loop that owns the [`Store`](crate::Store). A connection is opened for
//! each call, on a file the store has opened already, so its migrations are done; it waits for a lock another
//! connection holds rather than failing. Held across an await, [`Backups`] is therefore `Sync`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};
use work::Time;

use crate::Fault;

/// A copy that was taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The place in the order the copies were recorded in.
    pub seq: u64,
    /// The copy's name, which is also its file's.
    pub name: String,
    /// When it was taken, by the clock of the time.
    pub taken: Time,
}

/// A step of keeping a copy that failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The place in the order the failures were recorded in.
    pub seq: u64,
    pub at: Time,
    /// The copy it was about.
    pub name: String,
    /// Which step: `snapshot`, `private`, `upload`, `prune` or `works`.
    pub step: String,
    pub why: String,
}

/// Everything recorded of the copies.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records {
    /// The copies taken, in the order they were recorded in.
    pub copies: Vec<Kept>,
    /// When each copy that was uploaded was, by its name.
    pub uploads: BTreeMap<String, Time>,
    /// The failures, oldest first.
    pub failures: Vec<Failure>,
    /// The place of the newest failure that a step ending with nothing failing mended: the failures up to it are
    /// mended, by the order they were recorded in and not by time, which a clock that jumped makes wrong.
    pub mended: Option<u64>,
}

/// The failures no step ending with nothing failing has mended, as far as what tells of them needs: a run of failing
/// steps, those of one step being those recorded at its time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmended {
    /// When the first step of the run failed.
    pub first: Time,
    /// When the second did; none while one step alone has failed.
    pub second: Option<Time>,
    /// The step and why of each failure of the latest failed step, in the order they were recorded in.
    pub latest: Vec<(String, String)>,
    /// How many steps of the run failed in keeping the database's copies.
    pub copies_failed: u64,
    /// How many steps of the run failed in pushing the works' branches, a place that is not private stopping both.
    pub works_failed: u64,
}

/// The records of the copies, on connections of their own.
#[derive(Clone, Debug)]
pub struct Backups {
    path: PathBuf,
}

impl Backups {
    /// Opens the store's file for the records of the copies. The file is the store's: one whose migrations done are
    /// not the program's is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<Backups, Fault> {
        let backups = Backups {
            path: path.as_ref().to_path_buf(),
        };
        let db = backups.connect()?;
        crate::migrate::check_current(&db)?;
        Ok(backups)
    }

    /// A connection of its own to the file ([`crate::connect`]).
    fn connect(&self) -> Result<Connection, Fault> {
        crate::connect(&self.path)
    }

    /// Records that the copy of this name was taken at `taken`; it takes the next place in the order.
    pub fn taken(&self, name: &str, taken: Time) -> Result<(), Fault> {
        self.connect()?.execute(
            "INSERT INTO backups (name, taken) VALUES (?1, ?2)",
            rusqlite::params![name, taken.0],
        )?;
        Ok(())
    }

    /// Records that the copy of this name was uploaded at `at`; one recorded already stays as it was.
    pub fn uploaded(&self, name: &str, at: Time) -> Result<(), Fault> {
        let db = self.connect()?;
        let there: Option<i64> = db
            .query_row("SELECT 1 FROM backup_uploads WHERE name = ?1", [name], |row| row.get(0))
            .optional()?;
        if there.is_none() {
            db.execute(
                "INSERT INTO backup_uploads (name, at) VALUES (?1, ?2)",
                rusqlite::params![name, at.0],
            )?;
        }
        Ok(())
    }

    /// Records that this step failed at `at`, about the copy of this name, for this reason. Every failure takes the next
    /// place in the order, whatever its time: one with the same time, copy and step as an earlier one is a new failure,
    /// which a step that mended the earlier one has not mended.
    pub fn failed(&self, at: Time, name: &str, step: &str, why: &str) -> Result<(), Fault> {
        self.connect()?.execute(
            "INSERT INTO backup_failures (at, name, step, why) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![at.0, name, step, why],
        )?;
        Ok(())
    }

    /// Records that a step ended at `at` with nothing failing, which mends the failures up to the one at the place
    /// `mended`, the newest recorded when it ended; one that mended them already stays as it was.
    pub fn ended(&self, at: Time, mended: u64) -> Result<(), Fault> {
        let db = self.connect()?;
        let there: Option<i64> = db
            .query_row("SELECT 1 FROM backup_steps WHERE mended = ?1", [mended], |row| {
                row.get(0)
            })
            .optional()?;
        if there.is_none() {
            db.execute(
                "INSERT INTO backup_steps (mended, at) VALUES (?1, ?2)",
                rusqlite::params![mended, at.0],
            )?;
        }
        Ok(())
    }

    /// The run of failures not mended, none where there is none. It reads no failure that was mended, and the words of
    /// the latest step's alone, so that what it reads does not grow with all that was ever recorded.
    pub fn unmended(&self) -> Result<Option<Unmended>, Fault> {
        let mut db = self.connect()?;
        // One transaction, so that what is read is of one moment.
        let db = db.transaction()?;
        let mended: u64 = db.query_row("SELECT coalesce(max(mended), 0) FROM backup_steps", [], |row| {
            row.get(0)
        })?;
        let first: Option<u64> = db
            .query_row(
                "SELECT at FROM backup_failures WHERE seq > ?1 ORDER BY seq LIMIT 1",
                [mended],
                |row| row.get(0),
            )
            .optional()?;
        let Some(first) = first else {
            return Ok(None);
        };
        let second: Option<u64> = db
            .query_row(
                "SELECT at FROM backup_failures WHERE seq > ?1 AND at <> ?2 ORDER BY seq LIMIT 1",
                [mended, first],
                |row| row.get(0),
            )
            .optional()?;
        let latest = db
            .prepare(
                "SELECT step, why FROM backup_failures WHERE seq > ?1
                 AND at = (SELECT at FROM backup_failures ORDER BY seq DESC LIMIT 1) ORDER BY seq",
            )?
            .query_map([mended], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        let (copies_failed, works_failed) = db.query_row(
            "SELECT count(DISTINCT CASE WHEN step <> 'works' THEN at END),
                    count(DISTINCT CASE WHEN step IN ('works', 'private') THEN at END)
             FROM backup_failures WHERE seq > ?1",
            [mended],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(Some(Unmended {
            first: Time(first),
            second: second.map(Time),
            latest,
            copies_failed,
            works_failed,
        }))
    }

    /// Everything recorded.
    pub fn records(&self) -> Result<Records, Fault> {
        let db = self.connect()?;
        let mut copies = db.prepare("SELECT seq, name, taken FROM backups ORDER BY seq")?;
        let copies = copies
            .query_map([], |row| {
                Ok(Kept {
                    seq: row.get(0)?,
                    name: row.get(1)?,
                    taken: Time(row.get(2)?),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut uploads = db.prepare("SELECT name, at FROM backup_uploads")?;
        let uploads = uploads
            .query_map([], |row| Ok((row.get::<_, String>(0)?, Time(row.get(1)?))))?
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        let mut failures = db.prepare("SELECT seq, at, name, step, why FROM backup_failures ORDER BY seq")?;
        let failures = failures
            .query_map([], |row| {
                Ok(Failure {
                    seq: row.get(0)?,
                    at: Time(row.get(1)?),
                    name: row.get(2)?,
                    step: row.get(3)?,
                    why: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mended: Option<u64> = db.query_row("SELECT max(mended) FROM backup_steps", [], |row| row.get(0))?;
        Ok(Records {
            copies,
            uploads,
            failures,
            mended,
        })
    }
}
