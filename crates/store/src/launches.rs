//! The launches of the engine: each time the engine runs on the store, with the program, the settings and the flow
//! versions it ran with, and how it ended where it said so. They are the installation's and no work's.

use rusqlite::{Connection, params};
use work::{LaunchId, Time};

use crate::{Fault, cached, execute};

/// A launch of the engine, as it is kept as the engine starts to run on the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchRecord {
    pub at: Time,
    /// The program as it names itself: its version and the commit it was built from.
    pub program: String,
    /// The text of the installation's settings as the engine read it; none for an engine that runs on a script, which
    /// reads no settings. It is kept once for each text, whichever launches read it.
    pub settings: Option<String>,
    /// The flows installed at the launch, each by its name and the version kept for it (a row of `flows`).
    pub flows: Vec<(String, String)>,
}

/// The settings put in force while the engine ran, as they are kept when the engine puts them in force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedRecord {
    /// The launch that put them in force.
    pub launch: LaunchId,
    pub at: Time,
    /// The text of the settings put in force. It is kept once for each text, whichever launches or applications hold it.
    pub settings: String,
}

/// How a launch ended, where it could say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndHow {
    /// The stop the owner asked for ended it.
    Stopped,
    /// The program was sent a signal that ends it.
    Signal,
    /// The engine's loop failed, or the engine could not go on from the store.
    Fault,
    /// The server of the pages ended first.
    Server,
}

impl EndHow {
    /// The name the store keeps it by.
    pub fn name(self) -> &'static str {
        match self {
            EndHow::Stopped => "Stopped",
            EndHow::Signal => "Signal",
            EndHow::Fault => "Fault",
            EndHow::Server => "Server",
        }
    }
}

/// The end of a launch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchEnd {
    pub launch: LaunchId,
    pub at: Time,
    pub how: EndHow,
    /// What the end came of, in the words it was given: the signal's name, the fault's words.
    pub why: String,
}

/// Keeps the launch, its settings text where no launch kept it before and its flows, and gives its number.
pub(crate) fn keep(db: &Connection, record: &LaunchRecord) -> Result<LaunchId, Fault> {
    let digest = record.settings.as_deref().map(work::digest);
    if let (Some(digest), Some(text)) = (&digest, &record.settings) {
        execute(
            db,
            "INSERT INTO settings_texts (digest, text) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            params![digest, text],
        )?;
    }
    execute(
        db,
        "INSERT INTO launches (time, program, settings) VALUES (?1, ?2, ?3)",
        params![record.at.0, record.program, digest],
    )?;
    let n = u64::try_from(db.last_insert_rowid()).map_err(|e| Fault::Value {
        table: "launches",
        message: e.to_string(),
    })?;
    for (name, version) in &record.flows {
        execute(
            db,
            "INSERT INTO launch_flows (launch, name, version) VALUES (?1, ?2, ?3)",
            params![n, name, version],
        )?;
    }
    Ok(LaunchId(n))
}

/// Keeps an application of the settings and its text where nothing kept it before, and gives its number.
pub(crate) fn keep_applied(db: &Connection, record: &AppliedRecord) -> Result<u64, Fault> {
    let digest = work::digest(&record.settings);
    execute(
        db,
        "INSERT INTO settings_texts (digest, text) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
        params![digest, record.settings],
    )?;
    execute(
        db,
        "INSERT INTO settings_applied (launch, time, settings) VALUES (?1, ?2, ?3)",
        params![record.launch.0, record.at.0, digest],
    )?;
    u64::try_from(db.last_insert_rowid()).map_err(|e| Fault::Value {
        table: "settings_applied",
        message: e.to_string(),
    })
}

/// Keeps the end of a launch; a launch that has its end kept already keeps the first.
pub(crate) fn keep_end(db: &Connection, end: &LaunchEnd) -> Result<(), Fault> {
    cached(
        db,
        "INSERT INTO launch_ends (launch, time, how, why) VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
    )?
    .execute(params![end.launch.0, end.at.0, end.how.name(), end.why])?;
    Ok(())
}
