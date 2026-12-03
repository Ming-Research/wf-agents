//! How long after GitHub listed a run as completed its jobs were listed as ended, kept with the run's reading: read back
//! as written, none for a run that waited for none, and none for a run a file of the version before kept.

use work::timed::{Reading, Source};

use super::opening::{all_migrations, done, done_before, kept_in, shape};
use super::*;

/// A run of the full workflow of this asking, whose jobs were listed as ended this long after it was listed as completed.
fn run(asking: &str, settled_millis: Option<u64>) -> Reading {
    Reading {
        asking: asking.to_string(),
        source: Source::Full,
        commit: "0123abc".to_string(),
        workflow: "ci.yml".to_string(),
        again: 0,
        settled_millis,
        jobs: Vec::new(),
        tests: Vec::new(),
        base: None,
        steps: Vec::new(),
    }
    .normalised()
}

/// What each run's row of `timed` says of the wait, in the order of the runs.
fn kept_waits(path: &std::path::Path) -> Vec<Option<u64>> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare("SELECT settled_millis FROM timed ORDER BY at")
        .expect("the waits are read");
    let rows = query.query_map([], |row| row.get(0)).expect("the waits are read");
    rows.collect::<Result<_, _>>().expect("the waits are read")
}

// Reference: the schema's own words (db/schema.sql, `timed.settled_millis`): the wait is kept in milliseconds with the
// run it was waited in, nought where the first read found every job ended, and none where a run waited for none. Fails
// where a wait is lost, kept for another run, or a run with none is given one.
#[test]
fn the_time_the_jobs_of_a_run_took_to_be_listed_as_ended_is_kept_with_it_and_none_for_a_run_that_waited_for_none() {
    let db = Db::new();
    let mut d = Driver::new();
    for (asking, waited) in [
        ("run/1/round/1", Some(0)),
        ("run/2/round/1", Some(7_500)),
        ("run/3/round/1", None),
    ] {
        d.on(Event::Timed {
            reading: run(asking, waited),
        });
    }
    let mut store = db.open();
    let number = first_work(&mut store);
    store.save(number, &d.work).expect("the work is saved");
    let kept = db.open().load(number).expect("the work loads");
    let waits: Vec<Option<u64>> = kept.timed.iter().map(|t| t.reading.settled_millis).collect();
    assert_eq!(waits, [Some(0), Some(7_500), None]);
    assert_eq!(kept, d.work);
    assert_eq!(kept_waits(&db.path), [Some(0), Some(7_500), None]);
}

// Reference: the migration's own words (db/migrations/202612041000-keep-how-long-the-jobs-of-a-run-took-to-end-after-the-run.sql):
// a file made before it has no wait for any run; opened, it holds what it held, has the column a new file has, and a run
// kept after takes a wait. Fails where the migration loses a run, leaves the column out or makes it otherwise.
#[test]
fn a_file_before_the_wait_for_jobs_was_kept_is_migrated_with_none_for_its_runs_and_keeps_one_for_a_new_one() {
    let mut d = Driver::new();
    d.on(Event::Timed {
        reading: run("run/1/round/1", None),
    });
    let (old, new) = kept_in("202612041000", &d.work);
    assert_eq!(done(&old.path), done_before("202612041000"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    // A run read after the migration, whose jobs waited, is kept beside the one read before it.
    d.on(Event::Timed {
        reading: run("run/2/round/1", Some(5_000)),
    });
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    let kept = old.open().load(WorkNumber(1)).expect("the work loads");
    assert_eq!(kept, d.work);
    assert_eq!(kept_waits(&old.path), [None, Some(5_000)]);
}
