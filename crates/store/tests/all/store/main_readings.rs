//! The readings of main: the seconds of steps a nightly workflow measured at the commits of a project's main branch,
//! which no work asked for. They are kept once, read back whole, bounded to the newest commits of each project, left out
//! of every work's records, and kept in a file of the version before they were by a migration that loses no run.

use rusqlite::params;
use store::MainReadings;
use work::timed::{Base, Reading, Source, Step};

use super::opening::{all_migrations, done, done_before, kept_in, shape};
use super::*;

fn step(name: &str, millis: u64, machine: Option<&str>) -> Step {
    Step {
        command: "whole-rebuild".to_string(),
        step: name.to_string(),
        unit: "carry".to_string(),
        machine: machine.map(str::to_string),
        millis,
        job: None,
        job_passed: None,
        status: None,
    }
}

/// A reading of main: the steps `steps` of the run `run` of the workflow `whole-rebuild.yml`, at the commit named by `n`,
/// made `n` seconds after the start of 1970.
fn reading(run: u64, n: u64, steps: Vec<Step>) -> Reading {
    let commit = format!("{n:040x}");
    Reading {
        asking: format!("nightly/{run}"),
        source: Source::Nightly,
        commit: commit.clone(),
        workflow: "whole-rebuild.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        jobs: Vec::new(),
        tests: Vec::new(),
        base: Some(Base {
            commit,
            time: n * 1000,
            work: Some(n),
        }),
        steps,
        run: None,
        picked: None,
        measured_slice: None,
    }
    .normalised()
}

fn run(project: &str, run: u64, readings: Vec<Reading>) -> MainReadings {
    MainReadings {
        project: project.to_string(),
        workflow: "whole-rebuild.yml".to_string(),
        run,
        readings,
    }
}

fn two_steps(n: u64) -> Vec<Step> {
    // A reading of main has no jobs of its own, so that its steps keep the job that reported them and its result, and what
    // the project said of how each ended.
    vec![
        Step {
            job: Some("whole-rebuild".to_string()),
            job_passed: Some(true),
            status: Some(work::timed::Status::Ok),
            ..step("compile", 4_000 + n, Some("14900k"))
        },
        Step {
            job: Some("whole-rebuild".to_string()),
            job_passed: Some(false),
            status: Some(work::timed::Status::Failed),
            ..step("link", 900 + n, Some("14900k"))
        },
    ]
}

fn count(path: &std::path::Path, sql: &str) -> u64 {
    let db = Connection::open(path).expect("the database opens");
    db.query_row(sql, [], |row| row.get(0)).expect("the rows are counted")
}

// Reference: the schema's own words (db/schema.sql, `timed`): a reading of main is kept with its steps and the machine
// each ran on, once for each project, workflow, run and commit however often it is given. Fails where a step, a time or
// a machine is lost, where a reading given again is kept twice or given back as newly kept, or where a reading kept
// beside a known one is lost.
#[test]
fn a_reading_of_main_is_kept_with_its_steps_and_once_however_often_it_is_given() {
    let db = Db::new();
    let mut store = db.open();
    let first = reading(7, 1, two_steps(1));
    let second = reading(7, 2, two_steps(2));
    let kept = store
        .keep_main_readings(&run("one", 7, vec![first.clone(), second.clone()]))
        .expect("the readings are kept");
    assert_eq!(kept, vec![first.clone(), second.clone()], "both are new");
    assert_eq!(
        store.main_readings(200),
        Ok(vec![
            ("one".to_string(), first.clone()),
            ("one".to_string(), second.clone())
        ])
    );
    // The run is read again, and a third commit measured by it comes with it.
    let third = reading(7, 3, two_steps(3));
    let kept = store
        .keep_main_readings(&run("one", 7, vec![first.clone(), second.clone(), third.clone()]))
        .expect("the readings are kept");
    assert_eq!(kept, vec![third.clone()], "only the one not kept is new");
    let all = store.main_readings(200).expect("the readings are read");
    assert_eq!(all.len(), 3);
    assert_eq!(all[2], ("one".to_string(), third));
    assert_eq!(count(&db.path, "SELECT count(*) FROM timed"), 3);
    assert_eq!(count(&db.path, "SELECT count(*) FROM timed_steps"), 6);
    assert_eq!(
        count(&db.path, "SELECT count(*) FROM machines"),
        1,
        "a machine is kept once"
    );
    // A new store on the file reads the same.
    assert_eq!(db.open().main_readings(200), Ok(all));
}

// Reference: the same words: the readings of a project are bounded to its newest commits by the time of the commit,
// not by when the reading was kept, and each project is bounded alone. Fails where the bound takes the first kept, where
// a project's commits push out another's, or where a commit is cut in two.
#[test]
fn the_readings_read_back_are_those_of_the_newest_commits_of_each_project() {
    let db = Db::new();
    let mut store = db.open();
    // The commits are kept out of the order of their times: the newest was kept first.
    for n in [5, 3, 4, 1, 2] {
        store
            .keep_main_readings(&run("one", 10 + n, vec![reading(10 + n, n, two_steps(n))]))
            .expect("the readings are kept");
    }
    store
        .keep_main_readings(&run("two", 20, vec![reading(20, 1, two_steps(1))]))
        .expect("the readings are kept");
    let read = store.main_readings(2).expect("the readings are read");
    let commits: Vec<(&str, u64)> = (read.iter())
        .map(|(project, reading)| {
            (
                project.as_str(),
                reading.base.as_ref().map_or(0, |base| base.time / 1000),
            )
        })
        .collect();
    assert_eq!(
        commits,
        [("one", 5), ("one", 4), ("two", 1)].to_vec(),
        "the newest two of one, the one of two"
    );
    assert!(
        read.iter().all(|(_, reading)| reading.steps.len() == 2),
        "each reading is read with all its steps"
    );
    assert_eq!(store.main_readings(0), Ok(Vec::new()));
}

// Reference: the same words, and the check on `timed`: a reading is of main only where its source is nightly, it stands
// on the commit it was measured at, and it is of the workflow its run is of; what is not is refused and nothing of its
// run is kept, not the readings before it. Fails where a reading of a work's kind is kept as main's, or where the good
// readings of a run with a bad one are kept.
#[test]
fn a_reading_that_is_no_reading_of_main_is_refused_and_nothing_of_its_run_is_kept() {
    let db = Db::new();
    let mut store = db.open();
    let good = reading(7, 1, two_steps(1));
    let bad: [(&str, Reading); 4] = [
        (
            "a source of a work's run",
            Reading {
                source: Source::Fast,
                ..reading(7, 2, two_steps(2))
            },
        ),
        (
            "no base",
            Reading {
                base: None,
                ..reading(7, 2, two_steps(2))
            },
        ),
        (
            "a base on another commit",
            Reading {
                base: Some(Base {
                    commit: format!("{:040x}", 9),
                    time: 2000,
                    work: None,
                }),
                ..reading(7, 2, two_steps(2))
            },
        ),
        (
            "another workflow",
            Reading {
                workflow: "nightly.yml".to_string(),
                ..reading(7, 2, two_steps(2))
            },
        ),
    ];
    for (what, bad) in bad {
        let refused = store.keep_main_readings(&run("one", 7, vec![good.clone(), bad]));
        assert!(
            matches!(refused, Err(store::Fault::Value { table: "timed", .. })),
            "{what}: {refused:?}"
        );
        assert_eq!(
            count(&db.path, "SELECT count(*) FROM timed"),
            0,
            "{what}: nothing is kept"
        );
    }
    assert_eq!(store.main_readings(200), Ok(Vec::new()));
}

// Reference: the same words: a run of the table is a work's run or a reading of main and no third kind, and a reading of
// main is kept once for each project, workflow, run and commit. Fails where the table takes a row of neither shape, or
// lets one reading be kept twice.
#[test]
fn the_table_of_runs_refuses_a_row_that_is_neither_a_works_run_nor_a_reading_of_main() {
    let db = Db::new();
    let mut store = db.open();
    let number = first_work(&mut store);
    store
        .keep_main_readings(&run("one", 7, vec![reading(7, 1, two_steps(1))]))
        .expect("the reading is kept");
    let file = Connection::open(&db.path).expect("the database opens");
    file.pragma_update(None, "foreign_keys", true)
        .expect("keys are checked");
    let commit = format!("{:040x}", 1);
    let insert = |work: Option<i64>, at: Option<i64>, project: Option<&str>, source: &str, base: &str, asking: &str| {
        file.execute(
            "INSERT INTO timed (work, at, project, asking, source, commit_id, workflow, again, base_commit, base_time) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'whole-rebuild.yml', 0, ?7, 1000)",
            params![work, at, project, asking, source, commit, base],
        )
    };
    let work = Some(number.0 as i64);
    // The shapes that are allowed.
    assert!(
        insert(None, None, Some("one"), "nightly", &commit, "nightly/8").is_ok(),
        "a reading of main"
    );
    assert!(
        insert(work, Some(1), None, "fast", &commit, "call/1").is_ok(),
        "a work's run"
    );
    // The shapes that are not.
    for (what, refused) in [
        (
            "neither a work nor a project",
            insert(None, None, None, "nightly", &commit, "nightly/9"),
        ),
        (
            "both a work and a project",
            insert(work, Some(2), Some("one"), "fast", &commit, "call/2"),
        ),
        (
            "a work's run of the source nightly",
            insert(work, Some(3), None, "nightly", &commit, "call/3"),
        ),
        (
            "a reading of main of another source",
            insert(None, None, Some("one"), "fast", &commit, "nightly/10"),
        ),
        (
            "a reading of main on another commit",
            insert(None, None, Some("one"), "nightly", "f00d", "nightly/11"),
        ),
        (
            "the same reading again",
            insert(None, None, Some("one"), "nightly", &commit, "nightly/7"),
        ),
    ] {
        assert!(refused.is_err(), "{what} is refused");
    }
}

// Reference: the same words: what a work keeps is the work's alone. Fails where a reading of main is read as a run of a
// work, or where saving and loading a work loses the readings of main kept beside it.
#[test]
fn a_reading_of_main_is_no_run_of_any_work() {
    let db = Db::new();
    let mut d = Driver::new();
    history(&mut d);
    let mut store = db.open();
    let number = first_work(&mut store);
    store
        .keep_main_readings(&run("one", 7, vec![reading(7, 1, two_steps(1))]))
        .expect("the reading is kept");
    store.save(number, &d.work).expect("the work is saved");
    assert_eq!(store.load(number), Ok(d.work.clone()), "the work reads as it was saved");
    store.save(number, &d.work).expect("the work is saved again");
    assert_eq!(
        count(&db.path, "SELECT count(*) FROM timed WHERE project IS NOT NULL"),
        1
    );
    assert_eq!(store.main_readings(200).map(|read| read.len()), Ok(1));
}

// Reference: the same words: the runs of each workflow kept are the ones the carry reader does not read. Fails where a
// run is taken by its place in the text instead of its number, where a run kept is left out or told twice, or where a
// workflow or a project takes another's.
#[test]
fn the_runs_kept_of_each_workflow_of_each_project_are_known() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.main_runs_kept(), Ok(Default::default()));
    store
        .keep_main_readings(&run("one", 9, vec![reading(9, 1, two_steps(1))]))
        .expect("kept");
    store
        .keep_main_readings(&run(
            "one",
            10,
            vec![reading(10, 2, two_steps(2)), reading(10, 5, two_steps(5))],
        ))
        .expect("kept");
    store
        .keep_main_readings(&run("two", 3, vec![reading(3, 1, two_steps(1))]))
        .expect("kept");
    let mut other = reading(4, 3, two_steps(3));
    other.workflow = "other.yml".to_string();
    store
        .keep_main_readings(&MainReadings {
            workflow: "other.yml".to_string(),
            ..run("one", 4, vec![other])
        })
        .expect("kept");
    let runs = store.main_runs_kept().expect("the runs are read");
    let kept: Vec<((&str, &str), Vec<u64>)> = (runs.iter())
        .map(|((project, workflow), runs)| ((project.as_str(), workflow.as_str()), runs.iter().copied().collect()))
        .collect();
    assert_eq!(
        kept,
        [
            (("one", "other.yml"), vec![4]),
            (("one", "whole-rebuild.yml"), vec![9, 10]),
            (("two", "whole-rebuild.yml"), vec![3])
        ],
        "10 is after 9, though '9' is greater as text, and each run is there once"
    );
}

// Reference: the migrations' own words (db/migrations/202612040900-keep-the-seconds-of-steps-measured-at-commits-of-main.sql
// and db/migrations/202612201300-keep-the-job-that-ran-each-step-and-its-status.sql): a file made before the first
// holds the runs of works only; opened, each run, job, test and step it held is kept, each step named by the run it
// belongs to, the steps have the columns of their job, job result and status and none of them is filled, and the file
// has the tables and the checks a new file has, so that a reading of main is kept in it. Fails where a migration loses
// a run or moves a step to another run, leaves a key or a column out, gives a step a value the file never held, or
// makes the checks otherwise.
#[test]
fn a_file_before_the_readings_of_main_were_kept_is_migrated_keeping_each_run_with_its_jobs_tests_and_steps() {
    let mut d = Driver::new();
    history_before_reaches(&mut d);
    for n in 1..=2u64 {
        d.on(Event::Timed {
            reading: Reading {
                asking: format!("call/{n}"),
                source: Source::Fast,
                commit: format!("{n:07x}"),
                workflow: "ci.yml".to_string(),
                again: 0,
                slice: 0,
                measure: String::new(),
                jobs: Vec::new(),
                tests: Vec::new(),
                base: Some(Base {
                    commit: format!("{:040x}", n),
                    time: n * 1000,
                    work: None,
                }),
                // As a file before the job and status of steps were kept holds them: with none.
                steps: vec![
                    step("compile", 4_000 + n, Some("14900k")),
                    step("link", 900 + n, Some("14900k")),
                ],
                run: None,
                picked: None,
                measured_slice: None,
            }
            .normalised(),
        });
    }
    let work = d.work;
    assert!(
        work.timed
            .iter()
            .any(|t| !t.reading.jobs.is_empty() && !t.reading.tests.is_empty()),
        "the history has no run with jobs and tests"
    );
    assert!(
        work.timed.iter().filter(|t| !t.reading.steps.is_empty()).count() == 2,
        "two runs have steps"
    );
    let (old, new) = kept_in("202612040900", &work);
    let before = dump(&old.path);
    assert!(
        before["timed_steps"].iter().all(|row| row[0].starts_with("Integer(")),
        "the steps are named by a work"
    );
    assert_eq!(done(&old.path), done_before("202612040900"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    let after = dump(&old.path);
    assert_eq!(after["timed"].len(), before["timed"].len(), "no run lost");
    assert_eq!(after["timed_jobs"].len(), before["timed_jobs"].len(), "no job lost");
    assert_eq!(after["timed_tests"].len(), before["timed_tests"].len(), "no test lost");
    assert_eq!(after["timed_steps"].len(), before["timed_steps"].len(), "no step lost");
    let columns = "SELECT count(*) FROM pragma_table_info('timed_steps') WHERE name IN ('job', 'job_passed', 'status')";
    assert_eq!(count(&old.path, columns), 3, "the three columns are made");
    let filled =
        "SELECT count(*) FROM timed_steps WHERE job IS NOT NULL OR job_passed IS NOT NULL OR status IS NOT NULL";
    assert_eq!(
        count(&old.path, filled),
        0,
        "no step is given a job, a result or a status"
    );
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    let work = super::opening::before_calls_were_judged(work);
    assert_eq!(
        store.load(WorkNumber(1)),
        Ok(work.clone()),
        "the work reads as it was kept"
    );
    // The file keeps a reading of main now, and the work still reads as it did.
    store
        .keep_main_readings(&run("one", 7, vec![reading(7, 1, two_steps(1))]))
        .expect("the reading is kept");
    assert_eq!(store.load(WorkNumber(1)), Ok(work));
    assert_eq!(store.main_readings(200).map(|read| read.len()), Ok(1));
}
