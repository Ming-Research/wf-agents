//! The starts of the nightly workflows that the engine asked GitHub for, for the workflows a project's declaration says it
//! starts itself (`ci.nightly.start_every`): each is kept as a row `asked` before the request is sent and as a row
//! `accepted` or `failed` once it is answered, so that the engine, stopping at any step, does not make a start again.
//! The rows are the installation's and no work's, and are only added to.
//!
//! They are written by the watch of the nightly workflows, which must have a row stored before it sends a request, so
//! that they are kept through a connection of its own beside the loop that owns the [`Store`](crate::Store), as the
//! records of the copies are ([`NightlyStarts`]). A connection is opened for each call, on a file the store has opened
//! already, so its migrations are done; it waits for a lock another connection holds rather than failing.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use work::Time;

use crate::Fault;

/// What the engine knows of a request it made to start a workflow, at the time its row was kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartAnswer {
    /// The engine was about to send the request, and had stored it. No later row says what came of it, where the engine
    /// stopped between.
    Asked,
    /// GitHub took the request.
    Accepted,
    /// The request did not succeed: GitHub refused it or gave no answer, so whether it did anything is not known.
    Failed,
}

impl StartAnswer {
    /// How the table keeps it.
    fn as_str(self) -> &'static str {
        match self {
            StartAnswer::Asked => "asked",
            StartAnswer::Accepted => "accepted",
            StartAnswer::Failed => "failed",
        }
    }
}

/// A row of the starts: the request to start a workflow of a project, or what came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NightlyStart {
    pub project: String,
    /// The workflow, by its file's name.
    pub workflow: String,
    /// The number GitHub gives the latest run of the workflow on main the start was due after; 0 where it had none. The
    /// version the start is for.
    pub after_run: u64,
    /// When the row was kept.
    pub at: Time,
    pub answer: StartAnswer,
    /// How the request failed: where, and only where, it did.
    pub why: Option<String>,
}

/// The starts of the nightly workflows, on connections of their own.
#[derive(Clone, Debug)]
pub struct NightlyStarts {
    path: PathBuf,
}

impl NightlyStarts {
    /// Opens the store's file for the starts. The file is the store's: one whose migrations done are not the program's
    /// is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<NightlyStarts, Fault> {
        let starts = NightlyStarts {
            path: path.as_ref().to_path_buf(),
        };
        let db = starts.connect()?;
        crate::migrate::check_current(&db)?;
        Ok(starts)
    }

    /// A connection of its own to the file ([`crate::connect`]).
    fn connect(&self) -> Result<Connection, Fault> {
        crate::connect(&self.path)
    }

    /// Keeps a row, which takes the next place in the order. A row `failed` that holds no reason, or any other that holds
    /// one, is refused, as the table refuses it.
    pub fn keep(&self, start: &NightlyStart) -> Result<(), Fault> {
        self.connect()?.execute(
            "INSERT INTO nightly_starts (project, workflow, after_run, at, answer, why) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                start.project,
                start.workflow,
                start.after_run,
                start.at.0,
                start.answer.as_str(),
                start.why
            ],
        )?;
        Ok(())
    }

    /// The rows of the project, in the order they were kept.
    pub fn of_project(&self, project: &str) -> Result<Vec<NightlyStart>, Fault> {
        let db = self.connect()?;
        let mut query = db
            .prepare("SELECT workflow, after_run, at, answer, why FROM nightly_starts WHERE project = ?1 ORDER BY n")?;
        let rows = query.query_map([project], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u64>(1)?,
                row.get::<_, u64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })?;
        let mut starts = Vec::new();
        for row in rows {
            let (workflow, after_run, at, answer, why) = row?;
            let answer = match answer.as_str() {
                "asked" => StartAnswer::Asked,
                "accepted" => StartAnswer::Accepted,
                "failed" => StartAnswer::Failed,
                other => {
                    return Err(Fault::Value {
                        table: "nightly_starts",
                        message: format!("a row has the answer {other:?}, which is none the table knows"),
                    });
                }
            };
            starts.push(NightlyStart {
                project: project.to_string(),
                workflow,
                after_run,
                at: Time(at),
                answer,
                why,
            });
        }
        Ok(starts)
    }
}
