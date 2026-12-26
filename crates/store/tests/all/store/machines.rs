//! The machine each test of a run is kept with: read back as written, named once however many tests ran on it, and none
//! for a test a file of the version before kept.

use work::timed::{Job, Reading, Source, Test};

use super::opening::{all_migrations, done, done_before, kept_in, shape};
use super::*;

fn test(name: &str, machine: Option<&str>) -> Test {
    Test {
        test: work::timed::NamedTest::of("carry", name),
        passed: true,
        millis: Some(120),
        over_line: false,
        machine: machine.map(work::timed::MachineName::of),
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
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: vec![
            test("a", Some("14900k")),
            test("b", Some("14900k")),
            test("c", Some("AMD EPYC 7763, ubuntu-24.04 20261101.1")),
            test("d", None),
        ],
        measured_slice: None,
    }
    .normalised()
}

fn count(path: &std::path::Path, sql: &str) -> u64 {
    let db = Connection::open(path).expect("the database opens");
    db.query_row(sql, [], |row| row.get(0)).expect("the rows are counted")
}

#[test]
fn a_measurement_recovery_survives_reopening_until_its_own_check_clears() {
    let db = Db::new();
    let scope = |machine: &str| store::Recovery {
        work: WorkNumber(1),
        halt: HaltId(2),
        target: store::RecoveryTarget {
            project: "project".to_string(),
            branch: "main".to_string(),
            workflow: "measure.yml".to_string(),
            machine: machine.to_string(),
        },
        since: Some(Time(9)),
    };
    let (first, second) = (scope("nuc"), scope("other"));
    db.open()
        .keep_measurement_recoveries(&[first.clone(), second.clone()], false)
        .unwrap();
    db.open()
        .keep_measurement_recoveries(std::slice::from_ref(&first), true)
        .unwrap();
    assert_eq!(db.open().measurement_recoveries().unwrap(), [second]);
    db.open()
        .keep_measurement_recoveries(std::slice::from_ref(&first), false)
        .unwrap();
    assert_eq!(
        db.open().measurement_recoveries().unwrap().len(),
        2,
        "a later check can hold the machine again"
    );
}

// Reference: a test's name and a machine's are held once for the process: every row loaded of the same test points at
// the entry a name read from elsewhere gives, and a loaded list keeps no spare room for the engine to hold. Five rows,
// past the four a list first makes room for. Fails where the load keeps a list as it grew.
#[test]
fn the_tests_of_two_loaded_readings_share_their_names_and_their_lists_have_no_spare_room() {
    let db = Db::new();
    let mut d = Driver::new();
    let mut reading = run();
    reading.tests.push(test("e", Some("14900k")));
    d.on(Event::Timed {
        reading: reading.clone(),
    });
    d.on(Event::Timed {
        reading: Reading {
            asking: "run/2/round/1".to_string(),
            ..reading
        },
    });
    let mut store = db.open();
    let number = first_work(&mut store);
    store.save(number, &d.work).expect("the work is saved");
    let kept = db.open().load(number).expect("the work loads");
    let lists: Vec<&Vec<Test>> = kept.timed.iter().map(|t| &t.reading.tests).collect();
    assert_eq!(lists.len(), 2);
    let named = work::timed::NamedTest::of("carry", "a");
    let machine = work::timed::MachineName::of("14900k");
    for tests in lists {
        assert_eq!((tests.len(), tests.capacity()), (5, 5));
        assert!(std::ptr::eq(tests[0].test.name, named.name));
        assert!(std::ptr::eq(tests[0].test.unit, named.unit));
        assert!(std::ptr::eq(
            tests[0].machine.expect("a machine").name(),
            machine.name()
        ));
    }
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
        .map(|t| (t.test.name, t.machine.map(work::timed::MachineName::name)))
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

/// The turn of a measurement of the work 1 on the machine `14900k` that ended at `ended`.
fn turn(ended: u64) -> store::MachineHold {
    store::MachineHold {
        work: WorkNumber(1),
        asking: "call/1".to_string(),
        measure: "rust-build".to_string(),
        again: 0,
        slice: None,
        visit: 0,
        machine: "14900k".to_string(),
        asked: Time(1_000),
        began: Some(Time(1_200)),
        ended: Time(ended),
        cores: Some(1),
        how: store::HoldEnd::OverLimit,
        unseen: false,
        disturbed: false,
        runner_checks_complete: None,
    }
}

// Reference: the migration's own words (db/migrations/202612050900-keep-each-measurement-run-and-each-turn-it-asked-for-on-a-machine.sql):
// a file made before it has runs that name no measurement and the stretches of holds a machine had; opened, each run it
// held reads as it was with an empty measurement, the stretches are gone, and the file has the tables and the columns a
// new file has, so that a measurement's run and the turn it asked for are kept and read back as they were. Fails where
// the migration loses a run, keeps the old stretches as turns, or makes the table or the column otherwise.
#[test]
fn a_file_before_the_measurements_were_kept_is_migrated_and_then_keeps_a_measurement_run_and_its_turn() {
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let (old, new) = kept_in("202612050900", &d.work);
    assert_eq!(done(&old.path), done_before("202612050900"));
    {
        let file = rusqlite::Connection::open(&old.path).expect("the database opens");
        file.execute(
            "INSERT INTO machine_holds (machine, began, ended) VALUES ('14900k', 1000, 2000)",
            [],
        )
        .expect("a stretch of the kind kept before");
    }
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    assert_eq!(store.machine_holds(), Ok(Vec::new()), "a stretch is no turn of a work");
    // A measurement's run is kept beside the run kept before, and so is the turn it asked for.
    d.on(Event::Timed {
        reading: Reading {
            asking: "call/1".to_string(),
            source: Source::Measure,
            workflow: "measure.yml".to_string(),
            slice: 0,
            measure: "rust-build".to_string(),
            tests: Vec::new(),
            ..run()
        },
    });
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    store.keep_machine_hold(&turn(9_000)).expect("the turn is kept");
    let reopened = old.open();
    let kept = reopened.load(WorkNumber(1)).expect("the work loads");
    assert_eq!(kept, d.work);
    assert_eq!(
        kept.timed[0].reading.measure, "",
        "the run kept before names no measurement"
    );
    assert_eq!(kept.timed[1].reading.measure, "rust-build");
    assert_eq!(reopened.machine_holds(), Ok(vec![turn(9_000)]));
}

// Reference: the migration's own words (db/migrations/202612061100-keep-whether-a-job-ran-beside-a-measurement.sql): a
// file made before it holds turns that say nothing of a job beside the measurement, and load observations of the kinds
// `queue` and `hold`; opened, each turn reads as it was and not disturbed, each observation keeps its machine, kind and
// number, the kind `beside` is allowed beside them and no other kind is, and the file has the tables and columns a new
// file has, so that a turn that was disturbed is kept and read back as it was. Fails where the migration loses a turn
// or an observation, makes an old turn disturbed, refuses the kind `beside` or allows a kind that is none.
#[test]
fn a_file_before_the_jobs_beside_a_measurement_were_kept_is_migrated_and_then_keeps_a_disturbed_turn_and_a_beside_load()
{
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let (old, new) = kept_in("202612061100", &d.work);
    assert_eq!(done(&old.path), done_before("202612061100"));
    let insert = |sql: &str| {
        let file = rusqlite::Connection::open(&old.path).expect("the database opens");
        file.execute(sql, []).expect("a row of the kind kept before");
    };
    insert(
        "INSERT INTO machine_holds (work, asking, measure, again, machine, asked, began, ended, cores, how, unseen) \
         VALUES (1, 'call/1', 'rust-build', 0, '14900k', 1000, 1200, 9000, 1, 'finished', 0)",
    );
    for (number, kind) in [(1, "queue"), (2, "hold")] {
        insert(&format!(
            "INSERT INTO observations (number, text, project, reported_by, added_at, title) \
             VALUES ({number}, 'text', 'one', 'one', 1, 'title')"
        ));
        insert(&format!(
            "INSERT INTO reported_loads (machine, kind, observation) VALUES ('14900k', '{kind}', {number})"
        ));
    }
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    let before = store::MachineHold {
        how: store::HoldEnd::Finished,
        ..turn(9_000)
    };
    assert_eq!(
        store.machine_holds(),
        Ok(vec![before.clone()]),
        "an old turn is not disturbed"
    );
    let loads = "SELECT group_concat(machine || ' ' || kind || ' ' || observation, ', ') \
                 FROM (SELECT * FROM reported_loads ORDER BY observation)";
    let said: String = rusqlite::Connection::open(&old.path)
        .expect("the database opens")
        .query_row(loads, [], |row| row.get(0))
        .expect("the loads are read");
    assert_eq!(said, "14900k queue 1, 14900k hold 2");
    // A turn that was disturbed is kept and read back as it was, and a load of the kind `beside` is allowed.
    let disturbed = store::MachineHold {
        again: 1,
        disturbed: true,
        ..before.clone()
    };
    store.keep_machine_hold(&disturbed).expect("the turn is kept");
    assert_eq!(old.open().machine_holds(), Ok(vec![before, disturbed]));
    let file = rusqlite::Connection::open(&old.path).expect("the database opens");
    file.execute(
        "INSERT INTO observations (number, text, project, reported_by, added_at, title) \
         VALUES (3, 'text', 'one', 'one', 1, 'title')",
        [],
    )
    .expect("an observation");
    file.execute(
        "INSERT INTO reported_loads (machine, kind, observation) VALUES ('14900k', 'beside', 3)",
        [],
    )
    .expect("the kind `beside` is a kind of load");
    file.execute(
        "INSERT INTO observations (number, text, project, reported_by, added_at, title) \
         VALUES (4, 'text', 'one', 'one', 1, 'title')",
        [],
    )
    .expect("an observation");
    assert!(
        file.execute(
            "INSERT INTO reported_loads (machine, kind, observation) VALUES ('14900k', 'other', 4)",
            []
        )
        .is_err(),
        "a kind that is none is refused"
    );
}

// Reference: the migration's own words (db/migrations/202612060900-keep-which-slice-of-a-measurement-each-run-is.sql):
// a file made before it holds a measurement's one run; opened, the run reads as it was, as its measurement's first
// slice, and the file has the column a new file has, so that two slices of one measurement are kept as two runs, each
// with the turn it took, and read back as they were. Fails where the migration loses the run or makes the column
// otherwise, or where a second slice is kept as the first again, or is not kept.
#[test]
fn a_file_before_the_slices_were_kept_is_migrated_and_then_keeps_two_slices_of_one_measurement_as_two_runs() {
    let measured = |slice: u32| Reading {
        asking: "call/1".to_string(),
        source: Source::Measure,
        workflow: "measure.yml".to_string(),
        slice,
        measure: "rust-build".to_string(),
        tests: Vec::new(),
        ..run()
    };
    let mut d = Driver::new();
    d.on(Event::Timed { reading: measured(0) });
    let (old, new) = kept_in("202612060900", &d.work);
    assert_eq!(done(&old.path), done_before("202612060900"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    // The second slice is a run of its own, and so is the turn it took, asked for after the first's.
    d.on(Event::Timed { reading: measured(1) });
    assert_eq!(d.work.timed.len(), 2, "the second slice is not the first read again");
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    let second = store::MachineHold {
        asked: Time(10_000),
        began: Some(Time(10_100)),
        ..turn(19_000)
    };
    store.keep_machine_hold(&turn(9_000)).expect("the first turn is kept");
    store.keep_machine_hold(&second).expect("the second turn is kept");
    let reopened = old.open();
    let kept = reopened.load(WorkNumber(1)).expect("the work loads");
    assert_eq!(kept, d.work);
    let slices: Vec<u32> = kept.timed.iter().map(|t| t.reading.slice).collect();
    assert_eq!(slices, [0, 1]);
    assert_eq!(reopened.machine_holds(), Ok(vec![turn(9_000), second]));
    assert_eq!(
        count(&old.path, "SELECT count(*) FROM timed WHERE measure = 'rust-build'"),
        2
    );
}

// Reference: the migration's own words (db/migrations/202612061400-keep-the-number-github-gives-each-run.sql): a file
// made before it holds readings of runs with no number; opened, they read as they were, with none, and the file has the
// column a new file has, so that a reading with the number GitHub gave its run is kept and read back, beside the one
// with none. Fails where the migration loses a reading or makes the column otherwise, or where the number is not kept.
#[test]
fn a_file_before_the_numbers_of_runs_were_kept_is_migrated_and_then_keeps_the_number_of_a_run() {
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let (old, new) = kept_in("202612061400", &d.work);
    assert_eq!(done(&old.path), done_before("202612061400"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    d.on(Event::Timed {
        reading: Reading {
            asking: "run/1/round/2".to_string(),
            run: Some(47_698_709_896),
            ..run()
        },
    });
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    let kept = old.open().load(WorkNumber(1)).expect("the work loads");
    assert_eq!(kept, d.work);
    let numbers: Vec<Option<u64>> = kept.timed.iter().map(|t| t.reading.run).collect();
    assert_eq!(numbers, [None, Some(47_698_709_896)]);
}

// Reference: the migration's own words (db/migrations/202612070900-keep-the-step-a-job-failed-at-and-the-machine-faults-said.sql):
// a file made before it holds jobs that name no failed step; opened, each job reads as it was with no failed step, and
// the file has the column and the table a new file has, so that a job's failed step is kept and read back, and an
// observation of a machine's fault is kept with its machine, workflow, job and step. Fails where the migration loses a
// job, gives an old job a step, or leaves the file otherwise than a new one.
#[test]
fn a_file_before_the_failed_step_of_a_job_was_kept_is_migrated_and_then_keeps_a_failed_step_and_a_machine_fault() {
    let job = |name: &str, failed_step: Option<&str>| Job {
        name: name.to_string(),
        millis: Some(12_000),
        queued_millis: None,
        passed: Some(failed_step.is_none()),
        named_check: false,
        machine: Some("nuc".to_string()),
        runner: Some("nuc-2".to_string()),
        created_at: Some(1_700_000_000_000),
        failed_step: failed_step.map(str::to_string),
        cut_off: false,
        stopped_step: None,
    };
    let measured = |asking: &str, jobs: Vec<Job>| Reading {
        asking: asking.to_string(),
        source: Source::Measure,
        workflow: "measure.yml".to_string(),
        measure: "rust-build".to_string(),
        tests: Vec::new(),
        jobs,
        ..run()
    };
    let mut d = Driver::new();
    d.on(Event::Timed {
        reading: measured("call/1", vec![job("measure", None)]),
    });
    let (old, new) = kept_in("202612070900", &d.work);
    assert_eq!(done(&old.path), done_before("202612070900"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(
        store.load(WorkNumber(1)),
        Ok(d.work.clone()),
        "an old job names no failed step"
    );
    // A job that failed at a step is kept and read back as it was.
    d.on(Event::Timed {
        reading: measured("call/2", vec![job("measure", Some("Prepare the compiler"))]),
    });
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    let kept = old.open().load(WorkNumber(1)).expect("the work loads");
    assert_eq!(kept, d.work);
    assert_eq!(
        kept.timed[1].reading.jobs[0].failed_step.as_deref(),
        Some("Prepare the compiler")
    );
    // A fault said is kept by its machine, workflow, job and step.
    let said = store::NewObservation {
        text: "A step failed.".to_string(),
        title: None,
        tags: Vec::new(),
        project: "one".to_string(),
        reported_by: "one".to_string(),
        engine_work: None,
    };
    let key = store::MachineFaultKey {
        project: "one".to_string(),
        machine: "nuc".to_string(),
        workflow: "measure.yml".to_string(),
        job: "measure".to_string(),
        step: "Prepare the compiler".to_string(),
    };
    let number = store
        .add_machine_fault_observation(&said, Time(2_000_000_000_000), &key, 1_700_000_000_000)
        .expect("the store answers")
        .expect("said");
    assert_eq!(
        count(
            &old.path,
            &format!(
                "SELECT count(*) FROM reported_machine_faults WHERE observation = {number} AND machine = 'nuc' \
                 AND workflow = 'measure.yml' AND job = 'measure' AND step = 'Prepare the compiler'"
            )
        ),
        1
    );
}

// Reference: the migration's own words (db/migrations/202612071200-keep-an-observation-of-a-projects-slow-fast-requests-among-a-machines-loads.sql):
// a file made before it holds the observations of a machine's load of the kinds `queue`, `hold` and `beside`; opened,
// each reads as it was, and the file has the table a new file has, so that a load of the kind `requests` is kept, and a
// kind that is none is still refused. Fails where the migration loses a row, refuses the new kind, allows another kind
// or leaves the table otherwise than a new file's.
#[test]
fn a_file_before_the_kind_requests_of_a_machines_load_is_migrated_and_then_keeps_that_kind() {
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let (old, new) = kept_in("202612071200", &d.work);
    assert_eq!(done(&old.path), done_before("202612071200"));
    // An observation is added, and the load it said is kept with its kind: the kind is what the table checks.
    let load = |file: &rusqlite::Connection, number: u32, kind: &str| {
        file.execute(
            &format!(
                "INSERT OR IGNORE INTO observations (number, text, project, reported_by, added_at, title) \
                 VALUES ({number}, 'text', 'one', 'one', 1, 'title')"
            ),
            [],
        )
        .expect("an observation");
        file.execute(
            &format!("INSERT INTO reported_loads (machine, kind, observation) VALUES ('14900k', '{kind}', {number})"),
            [],
        )
    };
    {
        let file = rusqlite::Connection::open(&old.path).expect("the database opens");
        for (number, kind) in [(1, "queue"), (2, "hold"), (3, "beside")] {
            load(&file, number, kind).expect("a load of a kind kept before");
        }
        assert!(
            load(&file, 4, "requests").is_err(),
            "the file before the migration does not know the kind"
        );
    }
    drop(old.open());
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    let loads = "SELECT group_concat(machine || ' ' || kind || ' ' || observation, ', ') \
                 FROM (SELECT * FROM reported_loads ORDER BY observation)";
    let file = rusqlite::Connection::open(&old.path).expect("the database opens");
    let said: String = file.query_row(loads, [], |row| row.get(0)).expect("the loads are read");
    assert_eq!(said, "14900k queue 1, 14900k hold 2, 14900k beside 3");
    load(&file, 4, "requests").expect("the kind `requests` is a kind of load");
    assert!(load(&file, 5, "other").is_err(), "a kind that is none is refused");
}

// Reference: the migration's own words (db/migrations/202612260100-keep-what-was-said-of-fast-requests.sql): a file made
// before it holds the loads of the kind `requests` with their machine alone; opened, each still reads as it was, its
// observation stays the engine's own, and the file has the table a new file has, which keeps what a report of fast
// requests said. Fails where the migration loses a row or leaves the file otherwise than a new file's.
#[test]
fn a_file_before_what_was_said_of_fast_requests_is_migrated_and_keeps_its_observations_the_engines() {
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let (old, new) = kept_in("202612260100", &d.work);
    assert_eq!(done(&old.path), done_before("202612260100"));
    {
        let file = rusqlite::Connection::open(&old.path).expect("the database opens");
        file.execute(
            "INSERT INTO observations (number, text, project, reported_by, added_at, title) \
             VALUES (1, 'text', 'one', 'one', 1, 'title')",
            [],
        )
        .expect("an observation");
        file.execute(
            "INSERT INTO reported_loads (machine, kind, observation) VALUES ('14900k', 'requests', 1)",
            [],
        )
        .expect("a load kept before");
    }
    let store = old.open();
    let own = store.engine_observations().expect("read");
    assert_eq!(own.iter().map(|o| o.number).collect::<Vec<_>>(), [1]);
    let key = store::FastRequestKey {
        project: "one".to_string(),
        machine: "14900k".to_string(),
        judged: store::FastValue::Hour,
        checks: String::new(),
        job: "tests".to_string(),
    };
    assert_eq!(store.fast_request_said(&key), Ok(None));
    drop(store);
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
}

// Reference: the migration's own words (db/migrations/202612080300-keep-the-lists-of-a-machines-runners-an-observation-said-could-not-be-read.sql):
// a file made before it holds the observations of a machine's load as they were and has no table of the lists of runners
// an observation said could not be read; opened, each load reads as it was, and the file has the table a new file has,
// which keeps the kind and the name of a list and refuses a kind that is none. Fails where the migration loses a row of
// the loads, leaves the file otherwise than a new file's, or lets a list of a kind that is none be kept.
#[test]
fn a_file_before_the_lists_of_runners_not_read_is_migrated_and_then_keeps_them() {
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let (old, new) = kept_in("202612080300", &d.work);
    assert_eq!(done(&old.path), done_before("202612080300"));
    let observation = |file: &rusqlite::Connection, number: u32| {
        file.execute(
            &format!(
                "INSERT OR IGNORE INTO observations (number, text, project, reported_by, added_at, title) \
                 VALUES ({number}, 'text', 'one', 'one', 1, 'title')"
            ),
            [],
        )
        .expect("an observation");
    };
    {
        let file = rusqlite::Connection::open(&old.path).expect("the database opens");
        observation(&file, 1);
        file.execute(
            "INSERT INTO reported_loads (machine, kind, observation) VALUES ('14900k', 'queue', 1)",
            [],
        )
        .expect("a load kept before");
        assert!(
            file.execute("SELECT 1 FROM reported_runner_layers", []).is_err(),
            "the file before the migration has no such table"
        );
    }
    drop(old.open());
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    let file = rusqlite::Connection::open(&old.path).expect("the database opens");
    let loads: String = file
        .query_row(
            "SELECT group_concat(machine || ' ' || kind || ' ' || observation, ', ') FROM reported_loads",
            [],
            |row| row.get(0),
        )
        .expect("the loads are read");
    assert_eq!(loads, "14900k queue 1");
    observation(&file, 2);
    let layer = |kind: &str| {
        file.execute(
            &format!(
                "INSERT INTO reported_runner_layers (machine, layer, name, observation) \
                 VALUES ('14900k', '{kind}', 'acme', 2)"
            ),
            [],
        )
    };
    layer("organisation").expect("a list of the organisation's runners is kept");
    assert!(layer("other").is_err(), "a kind of list that is none is refused");
}

// Reference: the migration's own words (db/migrations/202612111600-keep-each-turn-a-measurement-took-when-it-took-it.sql):
// a file made before it keeps no turn as it is taken; opened, the work it holds reads as it was, no turn is without an end,
// and the file has the table a new file has, so that a turn taken is kept and read back. Fails where the migration loses
// the work, leaves the file otherwise than a new one, or the table does not keep a turn.
#[test]
fn a_file_before_the_turns_taken_were_kept_is_migrated_and_then_keeps_a_turn_taken() {
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let (old, new) = kept_in("202612111600", &d.work);
    assert_eq!(done(&old.path), done_before("202612111600"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    assert_eq!(store.turns_without_end(WorkNumber(1), "call/1"), Ok(Vec::new()));
    let turn = store::TurnTaken {
        work: WorkNumber(1),
        asking: "call/1".to_string(),
        measure: "rust-build".to_string(),
        again: 0,
        slice: None,
        visit: 0,
        machine: "14900k".to_string(),
        asked: Time(1_000),
        began: Time(1_200),
        cores: Some(32),
    };
    store.keep_turn_taken(&turn).expect("the turn is kept");
    assert_eq!(old.open().turns_without_end(WorkNumber(1), "call/1"), Ok(vec![turn]));
}

// Reference: the migration's own words (db/migrations/202612201400-keep-how-many-complete-runner-checks-a-measurement-turn-had.sql):
// a turn kept before it has no count of complete runner checks; opened, it reads as it was with none, the file has the
// columns a new file has, and a turn kept after it keeps its count, a count of none included, and reads back as it was.
// Fails where the migration gives an old turn a count, where the count is lost on keeping or reading, or where 0 and none
// are made one.
#[test]
fn a_file_before_the_complete_runner_checks_were_counted_is_migrated_and_then_keeps_a_turns_count() {
    let mut d = Driver::new();
    d.on(Event::Timed { reading: run() });
    let (old, new) = kept_in("202612201400", &d.work);
    assert_eq!(done(&old.path), done_before("202612201400"));
    {
        let file = rusqlite::Connection::open(&old.path).expect("the database opens");
        file.execute(
            "INSERT INTO machine_holds (work, asking, measure, again, machine, asked, began, ended, cores, how, unseen, \
             disturbed) VALUES (1, 'call/1', 'rust-build', 0, '14900k', 1000, 1200, 9000, 1, 'over_limit', 0, 0)",
            [],
        )
        .expect("a turn of the kind kept before");
    }
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.machine_holds(), Ok(vec![turn(9_000)]), "an old turn has no count");
    let counted = |again: u32, checks: Option<u32>| store::MachineHold {
        again,
        runner_checks_complete: checks,
        ..turn(9_000)
    };
    for hold in [counted(1, Some(0)), counted(2, Some(7)), counted(3, None)] {
        store.keep_machine_hold(&hold).expect("the turn is kept");
    }
    assert_eq!(
        old.open().machine_holds(),
        Ok(vec![
            turn(9_000),
            counted(1, Some(0)),
            counted(2, Some(7)),
            counted(3, None)
        ])
    );
    let file = rusqlite::Connection::open(&old.path).expect("the database opens");
    let refused = file.execute(
        "UPDATE machine_holds SET runner_checks_complete = -1 WHERE again = 2",
        [],
    );
    assert!(refused.is_err(), "a count below 0 is refused");
}

// Reference: `keep_tests`'s own words and the schema's (db/schema.sql, `timed_tests`): a run's rows are written in the
// order of the numbers of its tests, a name seen before keeps its number and a new one takes the next, and a test a run
// reports twice keeps its first reading. The engine hands the store no test twice, so this one is given to it directly.
// Fails where the rows are written in another order, a later reading of a test stands, or a test or its machine is lost.
#[test]
fn a_runs_tests_are_written_in_the_order_of_their_numbers_and_the_first_reading_of_one_twice_stands() {
    let db = Db::new();
    let mut d = Driver::new();
    let reading = |asking: &str, tests: Vec<Test>| Reading {
        asking: asking.to_string(),
        tests,
        ..run()
    };
    d.on(Event::Timed {
        reading: reading("run/1/round/1", vec![test("b", None), test("c", None)]),
    });
    d.on(Event::Timed {
        reading: reading("run/2/round/1", vec![test("x", None)]),
    });
    let at = d.work.timed.last().expect("the second reading").at;
    let slower = Test {
        millis: Some(900),
        ..test("b", Some("other"))
    };
    let tests = vec![
        test("a", Some("14900k")),
        test("b", Some("14900k")),
        test("c", None),
        slower,
    ];
    let first = d.work.timed[0].clone();
    d.work.timed = vec![
        first,
        work::Timed {
            at,
            reading: reading("run/2/round/1", tests),
        },
    ]
    .into();
    let mut store = db.open();
    let number = first_work(&mut store);
    store.save(number, &d.work).expect("the work is saved");

    let read = Connection::open(&db.path).expect("the database opens");
    let mut query = read
        .prepare(
            "SELECT e.name, t.millis FROM timed_tests t JOIN tests_ever_reported e USING (test) WHERE t.at = ?1 \
             ORDER BY t.rowid",
        )
        .expect("the query is made");
    let rows: Vec<(String, u64)> = query
        .query_map([at.0], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read");
    // `b` and `c` were named first, and `a` is new: numbers 1, 2 and 4, `x` having taken 3.
    assert_eq!(
        rows,
        [("b".to_string(), 120), ("c".to_string(), 120), ("a".to_string(), 120)]
    );
    let kept = db.open().load(number).expect("the work loads");
    let machines: Vec<(&str, Option<&str>)> = (kept.timed[1].reading.tests.iter())
        .map(|t| (t.test.name, t.machine.map(work::timed::MachineName::name)))
        .collect();
    assert_eq!(machines, [("a", Some("14900k")), ("b", Some("14900k")), ("c", None)]);
}
