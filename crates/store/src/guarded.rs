//! Read a committed SQLite snapshot without creating files beside the database.

use std::cell::RefCell;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use nibkeep_sqlite_vfs::{self as vfs, Error, FileKind, RawFile, SyncMode};
use rusqlite::{Connection, OpenFlags};
use tempfile::TempDir;

use crate::{Fault, Migration, migrate};

const VFS_NAME: &str = "store-guarded-read";
const IMAGE_NAME: &str = "store.sqlite";

struct Opening {
    source: PathBuf,
    copy: Option<(PathBuf, PathBuf)>,
    image: Option<Result<TempDir, Fault>>,
}

thread_local! {
    static OPENING: RefCell<Option<Opening>> = const { RefCell::new(None) };
}

// SQLite calls the VFS synchronously on the thread doing the read. The state belongs to this opening alone.
struct Handoff;

impl Handoff {
    fn start(source: PathBuf) -> Result<Self, Fault> {
        OPENING.with_borrow_mut(|slot| {
            if slot.is_some() {
                return Err(Fault::Database("a guarded store opening is already in progress".into()));
            }
            *slot = Some(Opening {
                source,
                copy: None,
                image: None,
            });
            Ok(Self)
        })
    }

    fn image(&self) -> Option<Result<TempDir, Fault>> {
        OPENING.with_borrow_mut(|slot| slot.as_mut().and_then(|opening| opening.image.take()))
    }
}

impl Drop for Handoff {
    fn drop(&mut self) {
        drop(OPENING.take());
    }
}

pub(super) struct Snapshot {
    // Close SQLite before removing any files of a private image.
    pub(super) db: Connection,
    pub(super) image: Option<TempDir>,
    pub(super) record: migrate::Record,
}

pub(super) enum ReadFault {
    Sqlite(rusqlite::Error),
    File(Fault),
}

impl From<rusqlite::Error> for ReadFault {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<Fault> for ReadFault {
    fn from(error: Fault) -> Self {
        Self::File(error)
    }
}

impl From<ReadFault> for Fault {
    fn from(error: ReadFault) -> Self {
        match error {
            ReadFault::Sqlite(error) => error.into(),
            ReadFault::File(fault) => fault,
        }
    }
}

fn file_fault(path: &Path, error: impl std::fmt::Display) -> Fault {
    Fault::Database(format!("{}: {error}", path.display()))
}

fn side_file(base: &Path, suffix: &str) -> PathBuf {
    let mut name = base.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn exists(path: &Path) -> Result<bool, Fault> {
    path.try_exists().map_err(|error| file_fault(path, error))
}

fn flags() -> OpenFlags {
    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX
}

pub(super) fn reader(path: &Path) -> Result<Connection, Fault> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| vfs::register(VFS_NAME, GuardedRead).map_err(|error| format!("{error:?}")))
        .as_ref()
        .map_err(|error| Fault::Database(error.clone()))?;
    Ok(Connection::open_with_flags_and_vfs(path, flags(), VFS_NAME)?)
}

pub(super) fn snapshot(path: &Path) -> Result<Snapshot, ReadFault> {
    let source = path.canonicalize().map_err(|error| file_fault(path, error))?;
    let handoff = Handoff::start(source.clone())?;
    let db = reader(&source)?;
    db.execute_batch("BEGIN DEFERRED")?;
    let record = migrate::record(&db);
    let image = handoff.image();
    drop(handoff);

    match (record, image) {
        (Ok(record), None) => Ok(Snapshot {
            db,
            image: None,
            record,
        }),
        (Err(rusqlite::Error::SqliteFailure(error, _)), Some(image))
            if error.extended_code == rusqlite::ffi::SQLITE_CANTOPEN =>
        {
            drop(db);
            let image = image?;
            let copy = Connection::open_with_flags(image.path().join(IMAGE_NAME), flags())?;
            copy.execute_batch("BEGIN DEFERRED")?;
            let record = migrate::record(&copy)?;
            Ok(Snapshot {
                db: copy,
                image: Some(image),
                record,
            })
        }
        (Err(error), _) => Err(error.into()),
        (Ok(_), Some(_)) => Err(file_fault(&source, "SQLite read past the refused WAL opening").into()),
    }
}

pub(super) fn migrations(path: &Path, writer: &Connection, known: &[Migration]) -> Result<Option<usize>, Fault> {
    match snapshot(path) {
        Ok(snapshot) => migrate::to_do(&snapshot.record, known),
        Err(ReadFault::Sqlite(rusqlite::Error::SqliteFailure(error, _)))
            if error.extended_code == rusqlite::ffi::SQLITE_READONLY_ROLLBACK =>
        {
            // The read-only connection has closed. Let SQLite recover the original and read its committed record.
            let tx = writer.unchecked_transaction()?;
            let record = migrate::record(&tx)?;
            tx.commit()?;
            migrate::to_do(&record, known)
        }
        Err(error) => Err(error.into()),
    }
}

fn copy_raw(path: &Path, destination: PathBuf) -> Result<(), Fault> {
    OPENING.with_borrow_mut(|slot| {
        let opening = slot.as_mut().expect("a capture belongs to an opening");
        opening.copy = Some((path.to_path_buf(), destination));
    });
    // Use a second SQLite file handle. Closing an independent OS descriptor can release this process's SQLite locks.
    let result = reader(path);
    let unused = OPENING.with_borrow_mut(|slot| slot.as_mut().expect("the capture is still active").copy.take());
    drop(result?);
    if unused.is_some() {
        return Err(file_fault(path, "SQLite did not open the file for capture"));
    }
    Ok(())
}

fn capture(source: &Path, wal: &Path, shared: &Path, had_wal: bool) -> Result<TempDir, Fault> {
    let image = tempfile::tempdir().map_err(|error| file_fault(source, error))?;
    let main = image.path().join(IMAGE_NAME);
    copy_raw(source, main.clone())?;
    if had_wal {
        if exists(shared)? {
            return Err(file_fault(source, "shared memory appeared during the WAL capture"));
        }
        copy_raw(wal, side_file(&main, "-wal"))?;
    }
    // The main-file lock prevents a concurrent SQLite connection from removing its WAL. A checkpoint can still
    // write main-file pages, so discard any capture where a writer made a WAL or began using a lone WAL.
    if exists(wal)? != had_wal || (had_wal && exists(shared)?) {
        return Err(file_fault(source, "the WAL changed during capture"));
    }
    Ok(image)
}

struct GuardedRead;
enum GuardedFile {
    Database { wal: PathBuf },
    Journal(File),
    Raw,
}

impl vfs::Vfs for GuardedRead {
    type File = GuardedFile;

    fn accepts(&self, wal: &Path, kind: FileKind) -> Result<(), Error> {
        if kind != FileKind::WriteAheadLog {
            return Ok(());
        }
        let source = OPENING.with_borrow(|slot| slot.as_ref().map(|opening| opening.source.clone()));
        let source = source.ok_or(Error::CannotOpen)?;
        if side_file(&source, "-wal") != wal {
            return Err(Error::CannotOpen);
        }
        let shared = side_file(&source, "-shm");
        // SQLite already holds its shared lock on the main file when it calls here.
        let result = (|| {
            let had_wal = exists(wal)?;
            if had_wal && exists(&shared)? {
                return Ok(None);
            }
            capture(&source, wal, &shared, had_wal).map(Some)
        })();
        let saved = match result {
            Ok(None) => return Ok(()),
            Ok(Some(image)) => Ok(image),
            Err(error) => Err(error),
        };
        OPENING.with_borrow_mut(|slot| {
            slot.as_mut().expect("the capture belongs to this opening").image = Some(saved);
        });
        Err(Error::CannotOpen)
    }

    fn open(&self, path: &Path, kind: FileKind, raw: Option<&mut RawFile>) -> Result<GuardedFile, Error> {
        match kind {
            FileKind::Database => {
                let destination = OPENING.with_borrow_mut(|slot| {
                    let opening = slot.as_mut()?;
                    if opening.copy.as_ref().is_some_and(|(source, _)| source == path) {
                        return opening.copy.take().map(|(_, destination)| destination);
                    }
                    None
                });
                if let Some(destination) = destination {
                    copy_contents(raw.ok_or(Error::Read)?, &destination)?;
                }
                Ok(GuardedFile::Database {
                    wal: side_file(path, "-wal"),
                })
            }
            FileKind::Journal => Ok(GuardedFile::Journal(File::open(path).map_err(|_| Error::CannotOpen)?)),
            _ => Ok(GuardedFile::Raw),
        }
    }
}

fn copy_contents(raw: &mut RawFile, destination: &Path) -> Result<(), Error> {
    let mut output = File::create_new(destination).map_err(|_| Error::Write)?;
    let mut buffer = vec![0; 64 * 1024];
    let size = raw.size()?;
    let mut offset = 0;
    while offset < size {
        let length = (size - offset).min(buffer.len() as u64) as usize;
        if !raw.read(offset, &mut buffer[..length])? {
            return Err(Error::Read);
        }
        output.write_all(&buffer[..length]).map_err(|_| Error::Write)?;
        offset += length as u64;
        #[cfg(test)]
        crate::tests::observe_store_capture(destination);
    }
    Ok(())
}

impl vfs::File for GuardedFile {
    fn read(&mut self, raw: Option<&mut RawFile>, offset: u64, buffer: &mut [u8]) -> Result<usize, Error> {
        if let Self::Journal(file) = self {
            file.seek(SeekFrom::Start(offset)).map_err(|_| Error::Read)?;
            let mut read = 0;
            while read < buffer.len() {
                let length = file.read(&mut buffer[read..]).map_err(|_| Error::Read)?;
                if length == 0 {
                    break;
                }
                read += length;
            }
            return Ok(read);
        }
        let raw = raw.ok_or(Error::Read)?;
        if raw.read(offset, buffer)? {
            Ok(buffer.len())
        } else {
            Ok(raw.size()?.saturating_sub(offset).min(buffer.len() as u64) as usize)
        }
    }

    fn size(&mut self, raw: Option<&mut RawFile>) -> Result<u64, Error> {
        if let Self::Journal(file) = self {
            return file.metadata().map(|metadata| metadata.len()).map_err(|_| Error::Size);
        }
        let size = raw.ok_or(Error::Size)?.size()?;
        if size == 0
            && let Self::Database { wal } = self
            && wal.try_exists().map_err(|_| Error::Size)?
        {
            // SQLite checks the main file's size before opening the WAL. It would remove the WAL if the file is empty.
            return Err(Error::NotADatabase);
        }
        Ok(size)
    }

    fn write(&mut self, _: Option<&mut RawFile>, _: u64, _: &[u8]) -> Result<(), Error> {
        Err(Error::Write)
    }

    fn truncate(&mut self, _: Option<&mut RawFile>, _: u64) -> Result<(), Error> {
        Err(Error::Truncate)
    }

    fn sync(&mut self, _: Option<&mut RawFile>, _: SyncMode) -> Result<(), Error> {
        Err(Error::Sync)
    }
}
