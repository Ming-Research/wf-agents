//! What keeping a full run of 9,360 tests costs through the store's own save at the installed store's size: run as an
//! example of the crate `store` (`research/engine-loop-stalls-measured.md`). The lines from `// beside begins` to
//! `// beside ends` run the checkpoint beside the saves; they are removed to run the program against a store that has
//! none.
use std::path::Path;
use std::time::{Duration, Instant};

use decide::Seq;
use rusqlite::{Connection, params};
use store::{Dependents, First, Storage, Store};
use work::timed::{Reading, Source, Test};
use work::{Time, Timed, Work};

const NAMES: usize = 22_792;
const RUNS: usize = 655;
const TESTS: usize = 9_360;

fn name(i: usize) -> (String, String) {
    (
        format!("unit-number-{:03}", i % 60),
        format!(
            "module_{:02}::tests::{:0>60}_{:05}",
            i % 97,
            "what_the_test_shows_in_words_as_long_as_ours",
            i
        ),
    )
}

/// The tests a run of this number runs, in an order that is not theirs: names drawn from a window that moves as the runs
/// go on.
fn of_run(run: usize, random: &mut u64) -> Vec<usize> {
    let low = (NAMES - TESTS - 1_500) * run.min(RUNS) / RUNS;
    let mut window: Vec<usize> = (low..low + TESTS + 1_500).collect();
    for i in 0..TESTS {
        *random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let at = i + (*random >> 33) as usize % (window.len() - i);
        window.swap(i, at);
    }
    window.truncate(TESTS);
    window
}

fn add(store: &mut Store) -> store::WorkNumber {
    let item = First {
        title: "the item".to_string(),
        level: Some("2".to_string()),
        project: Some("one".to_string()),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    };
    let (_, work) = store
        .add(&item, "judged", Time(1), &Work::default(), Dependents::default())
        .expect("the item is added");
    work
}

/// Writes the rows of the runs the store holds already, the index by test made once they are all in.
fn seed(path: &Path, work: store::WorkNumber, random: &mut u64) {
    let mut db = Connection::open(path).expect("the database opens");
    let tx = db.transaction().expect("a transaction");
    tx.execute_batch("DROP INDEX timed_tests_by_test; INSERT INTO machines (name) VALUES ('github');")
        .expect("the store is made ready");
    let mut numbers: Vec<usize> = (0..NAMES).collect();
    for i in 0..NAMES {
        *random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        numbers.swap(i, i + (*random >> 33) as usize % (NAMES - i));
    }
    let mut number = vec![0; NAMES];
    for (at, i) in numbers.into_iter().enumerate() {
        let (unit, name) = name(i);
        tx.execute(
            "INSERT INTO tests_ever_reported (test, unit, name) VALUES (?1, ?2, ?3)",
            params![at + 1, unit, name],
        )
        .expect("a test is kept");
        number[i] = at + 1;
    }
    for run in 1..=RUNS {
        tx.execute(
            "INSERT INTO timed (work, at, asking, source, commit_id, workflow) VALUES (?1, ?2, ?3, 'full', 'c', 'ci.yml')",
            params![work.0, run, format!("run/{run}/round/1")],
        )
        .expect("a run is kept");
        let mut row = tx
            .prepare_cached(
                "INSERT INTO timed_tests (work, at, test, passed, millis, machine) VALUES (?1, ?2, ?3, 1, 5, 1)",
            )
            .expect("the statement is made");
        for i in of_run(run, random) {
            row.execute(params![work.0, run, number[i]]).expect("a row is kept");
        }
    }
    tx.execute_batch("CREATE INDEX timed_tests_by_test ON timed_tests (test, work, at);")
        .expect("the index is made");
    tx.commit().expect("the rows are kept");
    db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .expect("the log is taken in");
}

fn run_of(n: usize, random: &mut u64) -> Work {
    let tests = of_run(RUNS, random)
        .into_iter()
        .map(|i| {
            let (unit, name) = name(i);
            Test {
                unit,
                name,
                passed: true,
                millis: Some(5),
                over_line: false,
                machine: Some("github".to_string()),
            }
        })
        .collect();
    let mut work = Work::default();
    work.timed.push(Timed {
        at: Seq(1),
        reading: Reading {
            asking: format!("run/{n}/round/2"),
            source: Source::Full,
            commit: format!("{n:040x}"),
            workflow: "ci.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs: Vec::new(),
            tests,
        },
    });
    work
}

fn main() {
    let path = Path::new("save_cost.db");
    let mut random = 1;
    let mut store = Store::open(path).expect("the store opens");
    let seeded = add(&mut store);
    seed(path, seeded, &mut random);
    let rows: u64 = Connection::open(path)
        .expect("the database opens")
        .query_row("SELECT count(*) FROM timed_tests", [], |row| row.get(0))
        .expect("the rows are counted");
    println!("ROWS {rows}");
    drop(store);
    let mut store = Store::open(path).expect("the store opens");
    // beside begins
    let checkpoints = store::Checkpoints::open(path).expect("the checkpoint opens");
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            checkpoints.run().expect("a checkpoint");
        }
    });
    // beside ends
    for turn in 1..=2 {
        let mut took = Vec::new();
        for n in 0..7 {
            let work = add(&mut store);
            let given = run_of(turn * 100 + n, &mut random);
            // The saves of the engine are minutes apart: the checkpoint beside has time to run between them.
            std::thread::sleep(Duration::from_millis(1_500));
            let began = Instant::now();
            store.save(work, &given).expect("the run is kept");
            took.push(began.elapsed().as_secs_f64() * 1e3);
        }
        took.sort_by(f64::total_cmp);
        println!(
            "SAVE turn {turn}: median {:.0} ms (least {:.0}, most {:.0})",
            took[3], took[0], took[6]
        );
    }
}
