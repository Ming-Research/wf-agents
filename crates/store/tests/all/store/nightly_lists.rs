//! The lists of tests of the nightly runs: kept once for each run with every test's result, seconds and machine, read
//! back as the runs kept, found by test through an index, told by the query the schema's comments give, and kept in a
//! file of the version before them by a migration that loses nothing.

use store::{Listed, ListedOutcome, NightlyList};

use super::opening::{all_migrations, done, done_before, kept_in, shape};
use super::*;

fn test(name: &str, millis: Option<u64>, machine: Option<&str>) -> Listed {
    Listed {
        unit: "carry::all".to_string(),
        name: name.to_string(),
        outcome: ListedOutcome::Passed,
        millis,
        machine: machine.map(str::to_string),
    }
}

fn list(project: &str, workflow: &str, run: u64, tests: Vec<Listed>) -> NightlyList {
    NightlyList {
        project: project.to_string(),
        workflow: workflow.to_string(),
        run,
        head: format!("{run:040x}"),
        run_at: Some(run * 1000),
        tests,
    }
}

fn count(path: &std::path::Path, sql: &str) -> u64 {
    let db = Connection::open(path).expect("the database opens");
    db.query_row(sql, [], |row| row.get(0)).expect("the rows are counted")
}

// Reference: the schema's own words (db/schema.sql, `nightly_lists` and `nightly_tests`): a run's list is kept once with
// the run's own words in a row of its own and each test in a row that names the list, with its result, its seconds and
// its machine; the run is kept once however often it is given, and a test name once however many runs name it. Fails
// where a test, a time or a machine is lost, where a run given again is kept twice or said newly kept, where the run's
// project, workflow or commit is stored for each test, or where a name is kept twice.
#[test]
fn the_tests_of_a_run_are_kept_once_with_their_results_seconds_and_machines() {
    let db = Db::new();
    let mut store = db.open();
    let first = list(
        "one",
        "nightly.yml",
        7,
        vec![
            test("a", Some(500), Some("14900k")),
            test("b", None, None),
            Listed {
                outcome: ListedOutcome::Failed,
                ..test("c", Some(2_000), Some("nuc"))
            },
            Listed {
                outcome: ListedOutcome::Skipped,
                ..test("d", None, None)
            },
        ],
    );
    assert_eq!(store.keep_nightly_list(&first), Ok(true), "a new run is kept");
    assert_eq!(
        store.keep_nightly_list(&first),
        Ok(false),
        "the run given again is not kept again"
    );
    assert_eq!(count(&db.path, "SELECT count(*) FROM nightly_lists"), 1);
    assert_eq!(count(&db.path, "SELECT count(*) FROM nightly_tests"), 4);
    assert_eq!(
        count(
            &db.path,
            "SELECT count(*) FROM nightly_lists WHERE project = 'one' AND workflow = 'nightly.yml' AND run = 7 \
             AND head = '0000000000000000000000000000000000000007' AND run_at = 7000"
        ),
        1,
        "the run's words are kept in its row"
    );
    assert_eq!(
        count(
            &db.path,
            "SELECT count(*) FROM nightly_tests t JOIN test_names n ON n.test = t.test \
             LEFT JOIN machines m ON m.machine = t.machine \
             WHERE (n.name = 'a' AND t.outcome = 'passed' AND t.millis = 500 AND m.name = '14900k') \
                OR (n.name = 'b' AND t.outcome = 'passed' AND t.millis IS NULL AND m.name IS NULL) \
                OR (n.name = 'c' AND t.outcome = 'failed' AND t.millis = 2000 AND m.name = 'nuc') \
                OR (n.name = 'd' AND t.outcome = 'skipped' AND t.millis IS NULL AND m.name IS NULL)"
        ),
        4,
        "each test is kept with its result, seconds and machine"
    );
    // Another run of the same workflow names the same tests, and a run of another workflow the same run number.
    let second = list("one", "nightly.yml", 8, vec![test("a", Some(400), Some("14900k"))]);
    let other = list("one", "other.yml", 7, vec![test("a", Some(900), None)]);
    assert_eq!(store.keep_nightly_list(&second), Ok(true));
    assert_eq!(
        store.keep_nightly_list(&other),
        Ok(true),
        "a run number is of its workflow"
    );
    assert_eq!(
        count(&db.path, "SELECT count(*) FROM test_names"),
        4,
        "a name is kept once"
    );
    assert_eq!(
        count(&db.path, "SELECT count(*) FROM timed_tests"),
        0,
        "nightly seconds are kept apart from the times the merge check's lines are drawn from"
    );
    assert_eq!(count(&db.path, "SELECT count(*) FROM nightly_tests"), 6);
    // A test a list names twice is kept once.
    let twice = list(
        "one",
        "nightly.yml",
        9,
        vec![test("a", Some(1), None), test("a", Some(2), None)],
    );
    assert_eq!(store.keep_nightly_list(&twice), Ok(true));
    assert_eq!(
        count(&db.path, "SELECT count(*) FROM nightly_tests WHERE millis IN (1, 2)"),
        1
    );
    // What is kept is there for a store opened anew on the file.
    assert_eq!(db.open().keep_nightly_list(&first), Ok(false));
}

// Reference: the same words: the runs whose lists are kept are those the engine does not read as it starts, each by its
// number and its workflow and project, and are read from the lists' rows, not from their tests. Fails where a run is
// taken by its place in the text instead of its number, where a run kept is left out or told twice, where a list with no
// test is left out, or where a workflow or a project takes another's.
#[test]
fn the_runs_whose_lists_are_kept_are_known_by_project_and_workflow() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.nightly_runs_listed(), Ok(Default::default()));
    for (project, workflow, run) in [
        ("one", "nightly.yml", 9),
        ("one", "nightly.yml", 10),
        ("one", "other.yml", 4),
        ("two", "nightly.yml", 3),
    ] {
        store
            .keep_nightly_list(&list(project, workflow, run, vec![test("a", None, None)]))
            .expect("the list is kept");
    }
    // A list that names no test is kept all the same: its run is known as kept, or the engine would read it again at each
    // start.
    store
        .keep_nightly_list(&list("one", "nightly.yml", 11, Vec::new()))
        .expect("the empty list is kept");
    let runs = store.nightly_runs_listed().expect("the runs are read");
    let kept: Vec<((&str, &str), Vec<u64>)> = (runs.iter())
        .map(|((project, workflow), runs)| ((project.as_str(), workflow.as_str()), runs.iter().copied().collect()))
        .collect();
    assert_eq!(
        kept,
        [
            (("one", "nightly.yml"), vec![9, 10, 11]),
            (("one", "other.yml"), vec![4]),
            (("two", "nightly.yml"), vec![3])
        ],
        "10 is after 9, though '9' is greater as text, and each run is there once"
    );
}

/// What SQLite says it does to answer the query: the lines of its plan.
fn plan(path: &std::path::Path, query: &str) -> String {
    let db = Connection::open(path).expect("the database opens");
    let mut plan = db
        .prepare(&format!("EXPLAIN QUERY PLAN {query}"))
        .expect("the plan is asked");
    let lines: Vec<String> = (plan.query_map([], |row| row.get::<_, String>(3)))
        .expect("the plan is read")
        .collect::<Result<_, _>>()
        .expect("the plan is read");
    lines.join("\n")
}

// Reference: the schema's own words (db/schema.sql, `test_names` and `timed_tests`): the times of a test are looked for by
// its number through an index, not by reading every time of every run. Fails where a lookup by test is a scan of the table,
// as the table's key, which begins with the work, cannot answer it.
#[test]
fn the_times_of_a_test_are_found_by_its_number_through_an_index() {
    let db = Db::new();
    drop(db.open());
    for (query, index, table) in [
        (
            "SELECT work, at FROM timed_tests WHERE test = 5",
            "timed_tests_by_test",
            "timed_tests",
        ),
        (
            "SELECT listing FROM nightly_tests WHERE test = 5",
            "nightly_tests_by_test",
            "nightly_tests",
        ),
    ] {
        let said = plan(&db.path, query);
        assert!(said.contains(index), "{query} is answered without {index}: {said}");
        assert!(
            !said.contains(&format!("SCAN {table}")),
            "{query} scans {table}: {said}"
        );
    }
}

/// The query the schema's comments write under `nightly_lists`, as the agents read it, with this project and workflow.
fn recipe(project: &str, workflow: &str) -> String {
    let schema = include_str!("../../../../../db/schema.sql");
    let at = schema
        .find("CREATE TABLE nightly_lists")
        .expect("the table is in the schema");
    let comment: Vec<&str> = (schema[..at].lines().rev())
        .take_while(|line| line.starts_with("--"))
        .collect();
    let query: Vec<&str> = (comment.iter().rev())
        .filter_map(|line| line.strip_prefix("--   "))
        .collect();
    assert!(!query.is_empty(), "the comment holds no query");
    query
        .join("\n")
        .replace("PROJECT", project)
        .replace("WORKFLOW", workflow)
}

fn names(path: &std::path::Path, query: &str) -> Vec<String> {
    let db = Connection::open(path).expect("the database opens");
    let mut statement = db.prepare(query).expect("the query of the schema's comment is SQL");
    let mut names: Vec<String> = (statement.query_map([], |row| row.get::<_, String>(1)))
        .expect("the query runs")
        .collect::<Result<_, _>>()
        .expect("the query runs");
    names.sort();
    names
}

// Reference: the schema's own words (the comment under `nightly_lists`): the names main has now are those of the latest
// list of the project's workflow and those of the full workflows of the works merged since it; a name only an earlier
// list or a run before the latest list has is not, a run of another workflow is no list of this one, and a full run of a
// work that was not merged is not main's. Fails where the query of the comment gives a name of an older list, leaves out a
// name of the latest list or of a merged work's full run since, or takes another workflow's list as the latest.
#[test]
fn the_query_in_the_schemas_comment_gives_the_names_main_has_now() {
    let db = Db::new();
    let mut store = db.open();
    // Lists: an older one of the workflow (`gone` is only in it), the latest, and a newer one of another workflow.
    let older = list(
        "one",
        "nightly.yml",
        100,
        vec![test("kept", None, None), test("gone", None, None)],
    );
    let latest = list(
        "one",
        "nightly.yml",
        200,
        vec![test("kept", None, None), test("slow-group", None, None)],
    );
    let other = list("one", "whole.yml", 300, vec![test("not-a-test", None, None)]);
    for kept in [&older, &latest, &other] {
        store.keep_nightly_list(kept).expect("the list is kept");
    }
    let tests =
        |name: &str| -> i64 { count(&db.path, &format!("SELECT test FROM test_names WHERE name = '{name}'")) as i64 };
    // Full runs of works, with the run's number on GitHub: 150 is before the latest list, 250 and 260 after it. The work
    // of 260 was merged, the work of 250 was not, and the work of 150 was.
    let raw = Connection::open(&db.path).expect("the database opens");
    // The works the runs are of are not made: the query reads the rows, not what they refer to.
    raw.execute_batch("PRAGMA foreign_keys = OFF")
        .expect("the keys are not checked");
    let mut next = 1_000;
    for (work, at, run_id, test_name, source) in [
        (1, 1, 150, "before-the-list", "full"),
        (2, 1, 250, "unmerged-work", "full"),
        (3, 1, 260, "merged-since", "full"),
        (3, 2, 261, "fast-run-since", "fast"),
        (4, 1, 270, "of-another-project", "full"),
    ] {
        raw.execute(
            "INSERT OR IGNORE INTO test_names (unit, name) VALUES ('carry::all', ?1)",
            [test_name],
        )
        .expect("the name is kept");
        let test = tests(test_name);
        next += 1;
        raw.execute(
            "INSERT INTO timed (reading, work, at, asking, source, commit_id, workflow, run_id) \
             VALUES (?1, ?2, ?3, 'call/1', ?4, 'abc', 'ci.yml', ?5)",
            rusqlite::params![next, work, at, source, run_id],
        )
        .expect("the run is kept");
        raw.execute(
            "INSERT INTO timed_tests (work, at, test, passed, millis) VALUES (?1, ?2, ?3, 1, 1)",
            rusqlite::params![work, at, test],
        )
        .expect("the test is kept");
    }
    for work in [1, 3, 4] {
        raw.execute(
            "INSERT INTO merges (work, at, checked, commit_id) VALUES (?1, 9, 'abc', 'abc')",
            [work],
        )
        .expect("the merge is kept");
    }
    // The works 1 to 3 are of the project `one`, and the work 4, merged as the others, of the project `two`: GitHub's
    // numbers of the runs of two repositories are not to be compared.
    for (work, project) in [(1, "one"), (2, "one"), (3, "one"), (4, "two")] {
        raw.execute(
            "INSERT INTO items (number, title, added, project) VALUES (?1, 'an item', 1, ?2)",
            rusqlite::params![work, project],
        )
        .expect("the item is kept");
        raw.execute(
            "INSERT INTO works (number, item, flow, added) VALUES (?1, ?1, 'judged', 1)",
            [work],
        )
        .expect("the work is kept");
    }
    assert_eq!(
        names(&db.path, &recipe("one", "nightly.yml")),
        ["kept", "merged-since", "slow-group"],
        "the latest list, and the full run since of the project's work that was merged"
    );
    assert_eq!(
        names(&db.path, &recipe("one", "whole.yml")),
        ["not-a-test"],
        "the list of a workflow is its own"
    );
}

// Reference: the migration's own words (db/migrations/202612121400-keep-the-tests-each-nightly-run-listed.sql): a file
// made before it holds the times of the tests of the works as before, and opened it has the index on them and the tables
// of the lists a new file has, so that a list is kept in it. Fails where the migration leaves out a table, an index or a
// key, or loses a test's time.
#[test]
fn a_file_before_the_lists_of_the_nightly_tests_were_kept_is_migrated_with_what_it_held_and_keeps_a_list() {
    let (old, new) = kept_in("202612121400", &Work::default());
    assert_eq!(done(&old.path), done_before("202612121400"));
    let before = dump(&old.path);
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    let after = dump(&old.path);
    assert_eq!(after["timed_tests"], before["timed_tests"], "no time lost");
    assert_eq!(after["test_names"], before["test_names"], "no name lost");
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables, keys or indexes than a new one"
    );
    assert_eq!(
        store.keep_nightly_list(&list("one", "nightly.yml", 1, vec![test("a", Some(1), None)])),
        Ok(true)
    );
}
