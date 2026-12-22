//! The checkpoint of the store's log beside the engine's loop: what a commit leaves in the log is moved into the file
//! every so often, without anyone asking.

use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;
use service::checkpointing;
use store::{Checkpoints, Store};

fn length(path: &Path) -> u64 {
    std::fs::metadata(path).expect("the file is there").len()
}

/// Writes rows enough to take new pages, on a connection that leaves them in the log.
fn write(db: &Connection) {
    db.execute_batch("INSERT INTO checkpoint_trial (bytes) VALUES (zeroblob(1000000))")
        .expect("the row is written");
}

// Reference: SQLite's write-ahead log: a commit writes to the log, and the file takes the pages only at a checkpoint.
// The writer here checkpoints nothing, so what reaches the file reached it by the task: at its interval, again after the
// first, and not before the interval has passed. Fails where the task checkpoints nothing, stops after one, or runs
// without waiting.
#[tokio::test(start_paused = true)]
async fn the_log_is_checkpointed_at_its_interval_again_and_again() {
    let directory = tempfile::tempdir().expect("a directory for the store");
    let path = directory.path().join(store::FILE);
    let _store = Store::open(&path).expect("the store opens");
    let writer = Connection::open(&path).expect("the database opens");
    writer
        .execute_batch("PRAGMA wal_autocheckpoint = 0; CREATE TABLE checkpoint_trial (bytes BLOB)")
        .expect("the table is made");
    let checkpoints = Checkpoints::open(&path).expect("the checkpoint opens");
    tokio::spawn(checkpointing::run(checkpoints, Duration::from_secs(10)));
    // The first tick is at once, and takes what was there.
    tokio::time::sleep(Duration::from_secs(1)).await;

    let mut before = length(&path);
    for round in 1..=2 {
        write(&writer);
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(length(&path), before, "round {round}: nothing moves between two ticks");
        tokio::time::sleep(Duration::from_secs(5)).await;
        let after = length(&path);
        assert!(after > before + 900_000, "round {round}: {before} to {after}");
        before = after;
    }
}
