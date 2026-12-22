//! The lists of tests of the nightly runs: every test a whole run of a nightly workflow that the project declares as
//! listing its tests ran, with whether it passed, how long it took and the machine it ran on. They are the installation's
//! and no work's. A run is kept once for each project, workflow and run, with its tests, and never changed, so that a
//! name the records hold is told from a test main has now by the latest list.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, params};

use crate::{Fault, execute};

/// What a test of a nightly run's list came to: it ran and passed, it ran and failed, or it did not run, as a test that is
/// ignored does not. A test that did not run is a test main has all the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListedOutcome {
    Passed,
    Failed,
    Skipped,
}

impl ListedOutcome {
    /// How the table keeps it.
    fn as_str(self) -> &'static str {
        match self {
            ListedOutcome::Passed => "passed",
            ListedOutcome::Failed => "failed",
            ListedOutcome::Skipped => "skipped",
        }
    }
}

/// One test of a nightly run's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// The unit the test is in, as the run's results name it.
    pub unit: String,
    pub name: String,
    pub outcome: ListedOutcome,
    /// How long it took, in milliseconds, where the results give a time.
    pub millis: Option<u64>,
    /// The machine the job that ran it ran on, where the results say.
    pub machine: Option<String>,
}

/// The tests of one whole run of a nightly workflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NightlyList {
    pub project: String,
    /// The workflow, by its file's name.
    pub workflow: String,
    /// GitHub's number of the run.
    pub run: u64,
    /// The commit of main the run was made on.
    pub head: String,
    /// When the run began, in milliseconds since 1970, where the host says.
    pub run_at: Option<u64>,
    pub tests: Vec<Listed>,
}

/// Keeps the list of a run, in a transaction of the caller's, unless the run's list is kept already: gives whether it was
/// kept now. A test the list names twice is kept once, with its first reading.
pub(crate) fn keep(db: &Connection, list: &NightlyList) -> Result<bool, Fault> {
    let known: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM nightly_lists WHERE project = ?1 AND workflow = ?2 AND run = ?3)",
        params![list.project, list.workflow, list.run],
        |row| row.get(0),
    )?;
    if known {
        return Ok(false);
    }
    execute(
        db,
        "INSERT INTO nightly_lists (project, workflow, run, head, run_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![list.project, list.workflow, list.run, list.head, list.run_at],
    )?;
    let listing = db.last_insert_rowid();
    for test in &list.tests {
        execute(
            db,
            "INSERT INTO tests_ever_reported (unit, name) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            params![test.unit, test.name],
        )?;
        if let Some(machine) = &test.machine {
            execute(
                db,
                "INSERT INTO machines (name) VALUES (?1) ON CONFLICT DO NOTHING",
                params![machine],
            )?;
        }
        execute(
            db,
            "INSERT INTO nightly_tests (listing, test, outcome, millis, machine) \
             VALUES (?1, (SELECT test FROM tests_ever_reported WHERE unit = ?2 AND name = ?3), ?4, ?5, \
                     (SELECT machine FROM machines WHERE name = ?6)) ON CONFLICT DO NOTHING",
            params![
                listing,
                test.unit,
                test.name,
                test.outcome.as_str(),
                test.millis,
                test.machine
            ],
        )?;
    }
    Ok(true)
}

/// The runs of each workflow of each project whose lists are kept, by GitHub's number of the run: read from the lists'
/// own rows, never from their tests.
pub(crate) fn kept_runs(db: &Connection) -> Result<BTreeMap<(String, String), BTreeSet<u64>>, Fault> {
    let mut query = db.prepare("SELECT project, workflow, run FROM nightly_lists")?;
    let rows = query.query_map([], |row| {
        Ok((
            (row.get::<_, String>(0)?, row.get::<_, String>(1)?),
            row.get::<_, u64>(2)?,
        ))
    })?;
    let mut kept: BTreeMap<(String, String), BTreeSet<u64>> = BTreeMap::new();
    for row in rows {
        let (of, run) = row?;
        kept.entry(of).or_default().insert(run);
    }
    Ok(kept)
}
