use decide::HaltId;
use rusqlite::{Connection, params};
use work::Time;

use crate::{Fault, WorkNumber, cached, execute};

/// A workflow that could have a measurement on this machine from before startup.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecoveryTarget {
    pub project: String,
    pub branch: String,
    pub workflow: String,
    pub machine: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovery {
    pub target: RecoveryTarget,
    pub work: WorkNumber,
    pub halt: HaltId,
    /// The oldest open call that may have dispatched here. None means its time was unavailable.
    pub since: Option<Time>,
}

pub(crate) fn outstanding(db: &Connection) -> Result<Vec<Recovery>, Fault> {
    let mut stmt = cached(
        db,
        "SELECT project, branch, workflow, machine, since, work, halt FROM measurement_recoveries \
         WHERE n IN (SELECT MAX(n) FROM measurement_recoveries GROUP BY project, branch, workflow, machine) \
         AND NOT cleared",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Recovery {
            target: RecoveryTarget {
                project: row.get(0)?,
                branch: row.get(1)?,
                workflow: row.get(2)?,
                machine: row.get(3)?,
            },
            since: row.get::<_, Option<u64>>(4)?.map(Time),
            work: WorkNumber(row.get(5)?),
            halt: HaltId(row.get(6)?),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(crate) fn keep(db: &Connection, recoveries: &[Recovery], cleared: bool) -> Result<(), Fault> {
    for Recovery {
        target,
        since,
        work,
        halt,
    } in recoveries
    {
        execute(
            db,
            "INSERT INTO measurement_recoveries (project, branch, workflow, machine, since, cleared, work, halt) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                target.project,
                target.branch,
                target.workflow,
                target.machine,
                since.map(|at| at.0),
                cleared,
                work.0,
                halt.0
            ],
        )?;
    }
    Ok(())
}
