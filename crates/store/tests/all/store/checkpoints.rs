//! The log of the store's writes and its checkpoint beside the engine's loop: a commit of the store's own connection
//! leaves its pages in the log, and [`store::Checkpoints`] moves them into the file.

use store::Checkpoints;
use work::timed::{Reading, Source, Test};

use super::*;

/// A full run whose one test has a name of this many bytes, so that a save of it writes pages enough to pass SQLite's
/// own size for a checkpoint, 1,000 pages.
fn large(asking: &str, bytes: usize) -> Reading {
    Reading {
        asking: asking.to_string(),
        source: Source::Full,
        commit: "0123abc".to_string(),
        workflow: "ci.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: vec![Test {
            unit: "carry".to_string(),
            name: format!("{asking}{}", "x".repeat(bytes)),
            passed: true,
            millis: Some(1),
            over_line: false,
            machine: None,
        }],
        measured_slice: None,
    }
}

fn length(path: &std::path::Path) -> u64 {
    std::fs::metadata(path).expect("the file is there").len()
}

// Reference: SQLite's write-ahead log: a commit writes to the log, and the file takes the pages at a checkpoint. The
// store's own commit passes SQLite's default size of 1,000 pages without one, and the checkpoint beside it brings the
// rows into the file. Fails where the commit that passes the size moves the pages itself, or the checkpoint does not.
#[test]
fn a_large_save_is_left_in_the_log_until_the_checkpoint_beside_it_runs() {
    let db = Db::new();
    let mut store = db.open();
    let number = first_work(&mut store);
    let checkpoints = Checkpoints::open(&db.path).expect("the checkpoint opens");
    checkpoints.run().expect("the file takes what the opening wrote");
    let before = length(&db.path);
    let mut d = Driver::new();
    // The name is kept twice, in its table and in the index of the names, so that the save passes 1,000 pages.
    d.on(Event::Timed {
        reading: large("run/1/round/1", 2_500_000),
    });
    store.save(number, &d.work).expect("the work is saved");
    assert_eq!(length(&db.path), before, "the commit moved no page into the file");
    checkpoints.run().expect("the checkpoint runs");
    assert!(length(&db.path) > before + 4_500_000, "the file holds the rows");

    // A reader that holds the log stops the checkpoint from moving what came after it, and neither it nor the next save
    // waits for the reader or fails.
    let reader = Connection::open(&db.path).expect("the database opens");
    reader.execute_batch("BEGIN").expect("a read begins");
    let held: u64 = (reader.query_row("SELECT count(*) FROM timed", [], |row| row.get(0))).expect("the rows are read");
    d.on(Event::Timed {
        reading: large("run/2/round/1", 100),
    });
    store.save(number, &d.work).expect("the work is saved");
    checkpoints.run().expect("the checkpoint returns");
    d.on(Event::Timed {
        reading: large("run/3/round/1", 100),
    });
    store.save(number, &d.work).expect("the next save is kept");
    let still: u64 = (reader.query_row("SELECT count(*) FROM timed", [], |row| row.get(0))).expect("the rows are read");
    assert_eq!(held, still, "the reader still reads what it began with");
    assert_eq!(db.open().load(number), Ok(d.work.clone()));
}
