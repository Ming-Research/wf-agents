//! The readings the engine makes of each project's declaration (`wf-agents.toml` on its main): which the launch ran on,
//! and which it said it could not use. They are the installation's and no work's.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use work::{LaunchId, Time};

use crate::observations::{NewObservation, Observations};
use crate::{Fault, cached};

/// A reading of a project's declaration as the engine made it, to be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationReading {
    pub project: String,
    /// The commit of the project's main it was read at, whole.
    pub commit: String,
    /// The text read; none where main held no file there that could be read.
    pub text: Option<String>,
    /// Why the engine cannot use it; none where it can.
    pub unusable: Option<String>,
    /// Whether the engine made it as it started, which a launch keeps whatever its last reading was.
    pub start: bool,
}

/// A reading as it is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationRow {
    pub n: u64,
    pub project: String,
    pub at: Time,
    pub launch: LaunchId,
    pub commit: String,
    pub text: Option<String>,
    pub unusable: Option<String>,
    /// The engine observation that said it, where one did.
    pub observation: Option<u64>,
}

/// Keeps the reading for the launch, where the launch has no reading of the project yet, or where it is not the start's
/// and its text or its being usable differs from the launch's last reading of the project; in the same transaction, the
/// observation `new`, where the reading is unusable and is not the start's, which is refused, with nothing kept, where
/// it is given none. So an unusable declaration is said once where it is read again by the same launch (it differs
/// from the last reading in neither text nor being usable) and where another launch reads it as it starts (the start's
/// own reading says nothing, the project being held). Gives the number of the observation added, if any.
pub(crate) fn keep(
    db: &mut Connection,
    read: &DeclarationReading,
    launch: LaunchId,
    at: Time,
    new: Option<&NewObservation>,
) -> Result<Option<u64>, Fault> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let digest = read.text.as_deref().map(work::digest);
    let last: Option<(Option<String>, Option<String>)> = tx
        .query_row(
            "SELECT digest, unusable FROM declaration_readings WHERE project = ?1 AND launch = ?2 \
             ORDER BY n DESC LIMIT 1",
            params![read.project, launch.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let keeps = match &last {
        None => true,
        Some((kept, unusable)) => !read.start && !(*kept == digest && unusable.is_some() == read.unusable.is_some()),
    };
    if !keeps {
        return Ok(None);
    }
    if let (Some(digest), Some(text)) = (&digest, &read.text) {
        tx.execute(
            "INSERT OR IGNORE INTO declaration_texts (digest, text) VALUES (?1, ?2)",
            params![digest, text],
        )?;
    }
    let said = match (&read.unusable, new) {
        (Some(_), Some(new)) if !read.start => Some(Observations::insert_in(&tx, new, at)?),
        (Some(_), None) if !read.start => {
            return Err(Fault::Value {
                table: "declaration_readings",
                message: format!(
                    "the reading of the declaration of {} at {} cannot be used, and it was given no observation to say so",
                    read.project, read.commit
                ),
            });
        }
        _ => None,
    };
    tx.execute(
        "INSERT INTO declaration_readings (project, at, launch, commit_id, digest, unusable, observation) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![read.project, at.0, launch.0, read.commit, digest, read.unusable, said],
    )?;
    tx.commit()?;
    Ok(said)
}

/// The readings kept of the project, in the order they were kept.
pub(crate) fn of_project(db: &Connection, project: &str) -> Result<Vec<DeclarationRow>, Fault> {
    let mut query = cached(
        db,
        "SELECT r.n, r.at, r.launch, r.commit_id, t.text, r.unusable, r.observation \
         FROM declaration_readings r LEFT JOIN declaration_texts t ON t.digest = r.digest \
         WHERE r.project = ?1 ORDER BY r.n",
    )?;
    let rows = query.query_map([project], |row| {
        Ok(DeclarationRow {
            n: row.get(0)?,
            project: project.to_string(),
            at: Time(row.get(1)?),
            launch: LaunchId(row.get(2)?),
            commit: row.get(3)?,
            text: row.get(4)?,
            unusable: row.get(5)?,
            observation: row.get(6)?,
        })
    })?;
    let mut kept = Vec::new();
    for row in rows {
        kept.push(row?);
    }
    Ok(kept)
}
