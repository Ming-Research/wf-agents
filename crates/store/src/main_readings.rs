//! The readings of main: the seconds of steps a nightly workflow measured at the commits of a project's main branch,
//! which no work asked for. They are kept in the table of the runs of the project's CI (`timed`) beside the runs of the
//! works, and their steps in the table of steps, so that a step is judged by one history whichever kind of run measured
//! it. A reading is the installation's and no work's; it is kept once for each project, workflow, run and commit, and
//! never changed.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, Row, params};
use work::timed::{Base, Reading, Source, Status, Step};

use crate::{Fault, execute};

/// What the engine read of the steps of one run of a nightly workflow: a reading for each commit of main the run
/// measured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainReadings {
    pub project: String,
    /// The workflow, by its file's name.
    pub workflow: String,
    /// GitHub's number of the run.
    pub run: u64,
    /// One for each commit of main the run measured: its source is [`Source::Nightly`], its `asking` is
    /// `nightly/<run>`, and its base is the commit it was measured at, with that commit's time and work.
    pub readings: Vec<Reading>,
}

/// A reading of main with the project whose nightly workflow made it.
pub type OfProject = (String, Reading);

/// The readings of main of the newest commits, `commits` of each project: the condition on `timed` (as `r`) that picks
/// the rows of the commits a project's history is judged over.
const NEWEST: &str = "r.project IS NOT NULL AND (r.project, r.base_commit) IN (
        SELECT project, base_commit FROM (
            SELECT project, base_commit,
                   ROW_NUMBER() OVER (PARTITION BY project ORDER BY MAX(base_time) DESC, base_commit DESC) AS place
            FROM timed WHERE project IS NOT NULL GROUP BY project, base_commit
        ) WHERE place <= ?1)";

fn refuse(message: String) -> Fault {
    Fault::Value {
        table: "timed",
        message,
    }
}

/// Keeps the readings of a run of the project's nightly workflow, those not kept already, in a transaction of the
/// caller's, and gives those it kept. A reading that is no reading of main (not of the source nightly, or standing on no
/// commit of its own) is refused, and nothing is kept.
pub(crate) fn keep(db: &Connection, run: &MainReadings) -> Result<Vec<Reading>, Fault> {
    for reading in &run.readings {
        let own = reading.base.as_ref().is_some_and(|base| base.commit == reading.commit);
        if reading.source != Source::Nightly || !own || reading.workflow != run.workflow {
            return Err(refuse(format!(
                "a reading of main of the workflow {} must be of the source nightly, of its workflow, and stand on \
                 the commit it was measured at: {} on {} is not",
                run.workflow, reading.asking, reading.commit
            )));
        }
    }
    let mut kept = Vec::new();
    for reading in &run.readings {
        let known: bool = db.query_row(
            "SELECT EXISTS (SELECT 1 FROM timed WHERE project = ?1 AND workflow = ?2 AND asking = ?3 AND commit_id = ?4)",
            params![run.project, reading.workflow, reading.asking, reading.commit],
            |row| row.get(0),
        )?;
        if known {
            continue;
        }
        let base = reading
            .base
            .as_ref()
            .ok_or_else(|| refuse("a reading of main has no base".to_string()))?;
        execute(
            db,
            "INSERT INTO timed (project, asking, source, commit_id, workflow, again, base_commit, base_time, base_work) \
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8)",
            params![
                run.project,
                reading.asking,
                reading.source.as_str(),
                reading.commit,
                reading.workflow,
                base.commit,
                base.time,
                base.work
            ],
        )?;
        let number = db.last_insert_rowid();
        for step in &reading.steps {
            if let Some(machine) = &step.machine {
                execute(
                    db,
                    "INSERT INTO machines (name) VALUES (?1) ON CONFLICT DO NOTHING",
                    params![machine],
                )?;
            }
            execute(
                db,
                "INSERT INTO timed_steps (reading, command, step, unit, machine, millis, job, job_passed, status) \
                 VALUES (?1, ?2, ?3, ?4, (SELECT machine FROM machines WHERE name = ?5), ?6, ?7, ?8, ?9)",
                params![
                    number,
                    step.command,
                    step.step,
                    step.unit,
                    step.machine,
                    step.millis,
                    step.job,
                    step.job_passed,
                    step.status.map(Status::as_str)
                ],
            )?;
        }
        kept.push(reading.clone());
    }
    Ok(kept)
}

/// The status of a step in the column `at` of a row of `timed_steps`: none where the column is null, and a failure where it
/// holds a word that is no status, since a step kept so is a record the engine cannot read.
pub(crate) fn status_of(row: &Row<'_>, at: usize) -> rusqlite::Result<Option<Status>> {
    let Some(word) = row.get::<_, Option<String>>(at)? else {
        return Ok(None);
    };
    Status::named(&word).map(Some).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            at,
            rusqlite::types::Type::Text,
            format!("{word:?} is no status of a step").into(),
        )
    })
}

/// The readings of main of each project's newest `commits` commits, in the order they were kept, each with its project.
pub(crate) fn newest(db: &Connection, commits: usize) -> Result<Vec<OfProject>, Fault> {
    let mut steps: BTreeMap<i64, Vec<Step>> = BTreeMap::new();
    let mut query = db.prepare(&format!(
        "SELECT t.reading, t.command, t.step, t.unit, m.name, t.millis, t.job, t.job_passed, t.status FROM timed_steps t
         JOIN timed r ON r.reading = t.reading LEFT JOIN machines m ON m.machine = t.machine
         WHERE {NEWEST} ORDER BY t.reading, t.command, t.step, t.unit, m.name"
    ))?;
    let rows = query.query_map([commits as i64], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            Step {
                command: row.get(1)?,
                step: row.get(2)?,
                unit: row.get(3)?,
                machine: row.get(4)?,
                millis: row.get(5)?,
                job: row.get(6)?,
                job_passed: row.get(7)?,
                status: status_of(row, 8)?,
            },
        ))
    })?;
    for row in rows {
        let (reading, step) = row?;
        steps.entry(reading).or_default().push(step);
    }
    let mut query = db.prepare(&format!(
        "SELECT r.reading, r.project, r.asking, r.source, r.commit_id, r.workflow, r.again, r.base_commit, r.base_time,
                r.base_work
         FROM timed r WHERE {NEWEST} ORDER BY r.reading"
    ))?;
    let rows = query.query_map([commits as i64], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, u32>(6)?,
            row.get::<_, Option<String>>(7)?,
            row.get::<_, Option<u64>>(8)?,
            row.get::<_, Option<u64>>(9)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (number, project, asking, source, commit, workflow, again, base_commit, base_time, base_work) = row?;
        let source =
            Source::named(&source).ok_or_else(|| refuse(format!("{source:?} is no source of a run's times")))?;
        let base = base_commit.zip(base_time).map(|(commit, time)| Base {
            commit,
            time,
            work: base_work,
        });
        out.push((
            project,
            Reading {
                asking,
                source,
                commit,
                workflow,
                again,
                slice: 0,
                measure: String::new(),
                jobs: Vec::new(),
                tests: Vec::new(),
                base,
                // default: a reading with no rows of steps has none, which is a legal list.
                steps: steps.remove(&number).unwrap_or_default(),
                run: None,
                picked: None,
                measured_slice: None,
            }
            .normalised(),
        ));
    }
    Ok(out)
}

/// The runs of each workflow of each project whose readings are kept, by GitHub's number of the run.
pub(crate) fn kept_runs(db: &Connection) -> Result<BTreeMap<(String, String), BTreeSet<u64>>, Fault> {
    let mut query = db.prepare(
        "SELECT DISTINCT project, workflow, CAST(substr(asking, length('nightly/') + 1) AS INTEGER)
         FROM timed WHERE project IS NOT NULL",
    )?;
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
