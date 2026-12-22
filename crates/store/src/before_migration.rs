//! The copy of the database taken before it is migrated, so that a migration that goes wrong loses nothing. Each is
//! the whole database as it stood, read as one snapshot (SQLite's `VACUUM INTO`), kept beside it under `backups/`,
//! where the daily copies are kept too. Its name says how many migrations had been done to it, after a number one more
//! than the last such copy's, so that the copies are told oldest first without a clock. The newest [`KEEP`] are kept.
//! A copy taken before the migrations had names says the version of the old numbering, as `-v` and the number, in
//! its stead; it takes part in the numbering and in what is kept as the others do, until it is the oldest and goes.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::Fault;

/// What the name of a copy taken before a migration begins with.
pub const BEFORE_MIGRATION: &str = "before-migration-";

/// How many copies taken before a migration are kept, the newest.
pub const KEEP: usize = 7;

/// The directory a database's copies are kept in: `backups/` beside it.
pub fn dir(database: &Path) -> PathBuf {
    // default: a database path with no parent is the current directory, where `backups/` is then made.
    database.parent().unwrap_or_else(|| Path::new(".")).join("backups")
}

/// The copies taken before a migration that `dir` holds, oldest first; none where there is no such directory. A file
/// of any other name is not one of them. A directory or an entry that cannot be read is a fault, so that no copy is
/// numbered or pruned from a partial list.
pub fn copies(dir: &Path) -> Result<Vec<PathBuf>, Fault> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(failed(dir, &e)),
    };
    let mut found: Vec<(u64, PathBuf)> = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| failed(dir, &e))?.path();
        if let Some(number) = number(&path) {
            found.push((number, path));
        }
    }
    found.sort();
    Ok(found.into_iter().map(|(_, p)| p).collect())
}

/// The number in the name of a copy taken before a migration, whether it says the migrations done (`-done`) or the
/// version of the old numbering (`-v`); none for any other name.
fn number(copy: &Path) -> Option<u64> {
    let name = copy.file_name()?.to_str()?;
    let (number, mark) = (name.strip_prefix(BEFORE_MIGRATION)?.strip_suffix(".sqlite")?).split_once('-')?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let after = mark.strip_prefix("done").or_else(|| mark.strip_prefix('v'))?;
    if !digits(number) || !digits(after) {
        return None;
    }
    // default: a name that is not a copy's, or whose digits do not fit, gives none, which `copies` documents as not
    // being a copy.
    number.parse().ok()
}

/// How often the copy is tried, each time under the name after the last, where the name it chose was taken meanwhile.
const TRIES: u32 = 3;

/// Copies the database `db` has open, to which `done` migrations were done, before it is migrated, and keeps the newest
/// such copies; nothing for a database with no file, such as one in memory.
pub(crate) fn copy(db: &Connection, done: usize) -> Result<(), Fault> {
    let Some(database) = db.path().filter(|p| !p.is_empty()).map(PathBuf::from) else {
        return Ok(());
    };
    let dir = dir(&database);
    std::fs::create_dir_all(&dir).map_err(|e| failed(&dir, &e))?;
    let mut tries = 0;
    let to = loop {
        // default: with no copy kept yet the next number is 1; a database with no file takes no copy, as said in its
        // doc.
        let next = copies(&dir)?.last().and_then(|last| number(last)).map_or(1, |n| n + 1);
        let to = dir.join(format!("{BEFORE_MIGRATION}{next:06}-done{done}.sqlite"));
        let Err(refused) = db.execute("VACUUM INTO ?1", [to.to_string_lossy()]) else {
            break to;
        };
        // Another process that opens the same database may have migrated it meanwhile, and then no copy is needed; or
        // it took this name for its own copy, which SQLite does not write over, and the name after it is tried.
        tries += 1;
        if crate::migrate::done_count(db)? != Some(done) {
            return Ok(());
        }
        if tries == TRIES || !to.exists() {
            return Err(refused.into());
        }
    };
    // Another process may have migrated the database between the count and the copy: the copy then holds what the name
    // does not say, and is not one of before the migrations, so it is taken away and takes no place among those kept.
    let kept = Connection::open_with_flags(&to, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let holds = crate::migrate::done_count(&kept)?;
    drop(kept);
    if holds != Some(done) {
        std::fs::remove_file(&to).map_err(|e| failed(&to, &e))?;
        return Ok(());
    }
    let all = copies(&dir)?;
    for old in &all[..all.len().saturating_sub(KEEP)] {
        std::fs::remove_file(old).map_err(|e| failed(old, &e))?;
    }
    Ok(())
}

fn failed(at: &Path, e: &std::io::Error) -> Fault {
    Fault::Database(format!("the copy before the migration, {}: {e}", at.display()))
}
