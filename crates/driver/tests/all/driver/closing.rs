//! What closing the driver leaves beside its store.

use std::ffi::OsString;

use store::Store;

use super::*;

// SQLite's write-ahead log (https://sqlite.org/wal.html): the last connection to a database to close checkpoints the
// log into the file and deletes it; the store lets SQLite do so as it closes (`Store::open`). A driver that has read
// its works and is closed leaves no log, so that the file alone holds everything kept. Fails where a connection the
// driver opened beside its store's own outlives it.
#[test]
fn a_driver_closed_leaves_no_log_beside_its_store() {
    let mut h = H::new();
    let (_, work) = h.add(new_item("the item", &[], "plain"));
    h.open_all();
    h.on(work, wrote("request", Outsider::Person, None));
    h.driver = None;
    // The harness's own connection would keep the log: it reads another database from here on.
    h.reader = Store::in_memory().expect("a store in memory");
    let (driver, _) = Driver::open(
        Box::new(h.db.open()),
        with_homes(flows()),
        slots_of(SLOTS),
        None,
        Time(h.clock + 1000),
        driver::Launch::new("test", &["claude", "codex"]),
    )
    .expect("the driver opens");
    drop(driver);
    let mut log: OsString = h.db.path.clone().into_os_string();
    log.push("-wal");
    assert!(!std::path::Path::new(&log).exists(), "the log is left beside the store");
}
