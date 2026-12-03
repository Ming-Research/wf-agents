//! The machine each test of a run is kept with: read back as written, named once however many tests ran on it, and none
//! for a test a file of the version before kept.

use work::timed::{Reading, Source, Test};

use super::opening::{all_migrations, done, done_before, kept_in, shape};
use super::*;

fn test(name: &str, machine: Option<&str>) -> Test {
    Test {
        unit: "carry".to_string(),
        name: name.to_string(),
        passed: true,
        millis: Some(120),
        over_line: false,
        machine: machine.map(str::to_string),
    }
}

/// A full run whose tests ran on two machines and on none the run named.
fn run() -> Reading {
    Reading {
        asking: "run/1/round/1".to_string(),
        source: Source::Full,
        commit: "0123abc".to_string(),
        workflow: "ci.yml".to_string(),
        again: 0,
        settled_millis: None,
        base: None,
        steps: Vec::new(),
        jobs: Vec::new(),
        tests: vec![
            test("a", Some("14900k")),
            test("b", Some("14900k")),
            test("c", Some("AMD EPYC 7763, ubuntu-24.04 20261101.1")),
            test("d", None),
        ],
    }
    .normalised()
}

fn count(path: &std::path::Path, sql: &str) -> u64 {
    let db = Connection::open(path).expect("the database opens");
    db.query_row(sql, [], |row| row.get(0)).expect("the rows are counted")
}

// Reference: the schema's own words (db/schema.sql, `machines` and `timed_tests.machine`): a test is kept with the
// machine it ran on, a machine once by name however many tests ran on it, and none for a test that named none. Fails
// where a machine is lost or kept for every test, or a test with none is given one.
#[test]
fn the_machine_a_test_ran_on_is_kept_with_it_and_each_machine_once() {
    let db = Db::new();
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let mut store = db.open();
    let number = first_work(&mut store);
    store.save(number, &d.work).expect("the work is saved");
    let kept = db.open().load(number).expect("the work loads");
    let machines: Vec<(&str, Option<&str>)> = (kept.timed[0].reading.tests.iter())
        .map(|t| (t.name.as_str(), t.machine.as_deref()))
        .collect();
    assert_eq!(
        machines,
        [
            ("a", Some("14900k")),
            ("b", Some("14900k")),
            ("c", Some("AMD EPYC 7763, ubuntu-24.04 20261101.1")),
            ("d", None)
        ]
    );
    assert_eq!(kept, d.work);
    assert_eq!(count(&db.path, "SELECT count(*) FROM machines"), 2, "each machine once");
}

// Reference: the migration's own words (db/migrations/202611302000-keep-the-machine-each-test-ran-on.sql): a file of
// file made before it has no machine for any test; opened, it holds what it held, has the table and the column a new
// file has, and a test kept after takes a machine. Fails where the migration loses a test, leaves the column out or
// makes it otherwise.
#[test]
fn a_file_before_the_machines_were_kept_is_migrated_with_no_machine_for_its_tests_and_keeps_one_for_a_new_one() {
    let mut d = Driver::new();
    let mut reading = run();
    for test in &mut reading.tests {
        test.machine = None;
    }
    d.on(Event::Timed { reading });
    let (old, new) = kept_in("202611302000", &d.work);
    assert_eq!(done(&old.path), done_before("202611302000"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    // A run read after the migration, whose tests name their machines, is kept beside the one read before it.
    d.on(Event::Timed {
        reading: Reading {
            asking: "run/2/round/1".to_string(),
            ..run()
        },
    });
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    let kept = old.open().load(WorkNumber(1)).expect("the work loads");
    assert_eq!(kept, d.work);
    assert_eq!(kept.timed.len(), 2);
    assert!(
        kept.timed[0].reading.tests.iter().all(|t| t.machine.is_none()),
        "the run kept before has none"
    );
    assert!(
        kept.timed[1].reading.tests.iter().any(|t| t.machine.is_some()),
        "the run kept after has them"
    );
    assert_eq!(count(&old.path, "SELECT count(*) FROM machines"), 2);
}
