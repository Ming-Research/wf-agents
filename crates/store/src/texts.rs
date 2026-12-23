//! The long texts of works where the engine does not hold them: read from their rows over a connection of the source's
//! own, and, for the store, which of the texts it wrote or gave held it has yet to leave to their rows (decision
//! `a-long-text-is-held-only-until-it-is-saved`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use work::{Text, TextKey, TextSource};

use crate::{WAIT, tables};

/// Where stored texts are read from, as the works that leave them there hold it.
pub(crate) type TextsAt = Arc<dyn TextSource>;

/// The rows of a database, read over a connection that only reads, opened at the first read. A text is read by whoever
/// holds a copy of its work, on any thread, so that the connection is taken in turn. Of a file it sees what is committed,
/// and so reads no row that a scope of the store's has written and not yet committed: nothing is left to its row before
/// then.
struct Rows {
    at: PathBuf,
    db: Mutex<Option<Connection>>,
}

/// The source of the texts of the database at this path or `file:` URI, and what a store keeps to close it.
pub(crate) fn source(at: &Path) -> (TextsAt, Closes) {
    let rows = Arc::new(Rows {
        at: at.to_path_buf(),
        db: Mutex::new(None),
    });
    (rows.clone(), Closes(rows))
}

/// Closes the source's connection as it is dropped, which a store does before its own: copies of works hold the source
/// for as long as they live, and its connection, which only reads, must not be the database's last, since the last one
/// to close checkpoints the log and deletes it. A read after that opens a connection again.
pub(crate) struct Closes(Arc<Rows>);

impl Drop for Closes {
    fn drop(&mut self) {
        // default: a read that stopped left the connection as it was, as it only reads.
        *self.0.db.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl TextSource for Rows {
    fn read(&self, key: &TextKey) -> Result<Arc<str>, String> {
        // default: a read that stopped left the connection as it was, as it only reads.
        let mut db = self.db.lock().unwrap_or_else(PoisonError::into_inner);
        let db = match &mut *db {
            Some(db) => db,
            none => {
                let flags =
                    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI;
                let opened = Connection::open_with_flags(&self.at, flags).map_err(|e| e.to_string())?;
                opened.busy_timeout(WAIT).map_err(|e| e.to_string())?;
                // Of use to a store in memory alone, whose connections share a cache: a read then takes no lock on a
                // table that the store is writing. A file in write-ahead mode gives a reader what is committed.
                opened
                    .pragma_update(None, "read_uncommitted", true)
                    .map_err(|e| e.to_string())?;
                none.insert(opened)
            }
        };
        let text = match key {
            TextKey::Version { work, block, at } => one(
                db,
                "SELECT content FROM contents WHERE work = ?1 AND block = ?2 AND version = ?3",
                rusqlite::params![work, block.0, at.0],
            )?,
            TextKey::Result { work, call } => one(
                db,
                "SELECT result FROM results WHERE work = ?1 AND halt = ?2",
                rusqlite::params![work, call.0],
            )?,
            TextKey::Handed {
                work,
                run,
                round,
                index,
            } => {
                let back = one(
                    db,
                    "SELECT back FROM back WHERE work = ?1 AND run = ?2 AND round = ?3",
                    rusqlite::params![work, run.0, round],
                )?;
                let Some(back) = back else {
                    return Err(NO_ROW.to_string());
                };
                let back = tables::parse::<work::Back>("back", &back).map_err(|fault| fault.to_string())?;
                let text = back.texts().nth(*index).map(Text::read).transpose()?;
                return text.ok_or_else(|| "what came back holds no such text".to_string());
            }
        };
        text.map(Arc::from).ok_or_else(|| NO_ROW.to_string())
    }
}

const NO_ROW: &str = "the store has no row of it";

/// The one value the query gives, where it has a row.
fn one(db: &Connection, sql: &str, params: impl rusqlite::Params) -> Result<Option<String>, String> {
    let read = || {
        db.prepare_cached(sql)?
            .query_row(params, |row| row.get::<_, String>(0))
            .optional()
    };
    read().map_err(|e: rusqlite::Error| e.to_string())
}

/// Every long text the work holds, each under the key its row has, but the results the work holds for good, being short.
/// For a work read inside a scope, which holds what it read, so that it is left to its rows once the scope has committed.
pub(crate) fn of_work(work: u64, held: &work::Work) -> Vec<(TextKey, Text)> {
    let contents = held.contents.iter().map(|((block, at), text)| {
        let named = TextKey::Version {
            work,
            block: block.clone(),
            at: *at,
        };
        (named, text.clone())
    });
    let results = (held.results.iter())
        .filter(|(_, text)| text.len() > work::HELD_RESULT_BYTES)
        .map(|(call, text)| (TextKey::Result { work, call: *call }, text.clone()));
    let handed = held.back.iter().flat_map(|((run, round), back)| {
        back.texts().enumerate().map(move |(index, text)| {
            let named = TextKey::Handed {
                work,
                run: *run,
                round: *round,
                index,
            };
            (named, text.clone())
        })
    });
    contents.chain(results).chain(handed).collect()
}
