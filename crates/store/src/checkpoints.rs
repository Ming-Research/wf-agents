//! The checkpoint of the store's log: the pages a commit wrote to the log are moved into the file on a connection of its
//! own, beside the engine's loop, which would otherwise stop to move them at the commit that takes the log past its
//! size. The checkpoint is passive: it moves what no one holds and waits for no one, so it holds up no writer.

use std::path::Path;

use rusqlite::Connection;

use crate::Fault;

/// A connection of its own that checkpoints the store's log.
#[derive(Debug)]
pub struct Checkpoints {
    db: Connection,
}

impl Checkpoints {
    /// Opens the store's file to checkpoint it. The file is the store's: one whose migrations done are not the program's
    /// is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<Checkpoints, Fault> {
        let db = crate::connect(path.as_ref())?;
        crate::migrate::check_current(&db)?;
        Ok(Checkpoints { db })
    }

    /// Moves what the log holds into the file, as far as no reader or writer holds it.
    pub fn run(&self) -> Result<(), Fault> {
        self.db.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()))?;
        Ok(())
    }
}
