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
            "SELECT count(*) FROM nightly_tests t JOIN tests_ever_reported n ON n.test = t.test \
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
        count(&db.path, "SELECT count(*) FROM tests_ever_reported"),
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

// Reference: the schema's own words (db/schema.sql, `tests_ever_reported` and `timed_tests`): the times of a test are looked for by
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

/// Whether the plan has a line that scans the table (or its alias) whole: such a line is `SCAN` and the name.
fn scans(plan: &str, table: &str) -> bool {
    plan.lines()
        .any(|line| line.trim() == format!("SCAN {table}") || line.trim().starts_with(&format!("SCAN {table} ")))
}

// Reference: the schema's own words (the comment of the view `tests_on_main` and of `tests_ever_reported`): the view is
// read by the tests of the lists and of the merged works' runs, which are looked for by their keys, so that no table
// that grows with every run (the times of the tests, the names) is read whole to answer it. Fails where the view reads
// the times of the tests or the names by a scan, as a join that the keys of the tables do not serve does; the scan of
// `timed_tests` with no key to serve it is the control that the check sees such a scan.
#[test]
fn the_view_of_the_tests_main_has_reads_the_times_and_the_names_by_their_keys() {
    let db = Db::new();
    drop(db.open());
    let control = plan(&db.path, "SELECT work FROM timed_tests WHERE passed = 0");
    assert!(
        scans(&control, "timed_tests"),
        "the check does not see a scan: {control}"
    );
    let said = plan(
        &db.path,
        "SELECT unit, name FROM tests_on_main WHERE project = 'one' AND workflow = 'nightly.yml'",
    );
    for alias in ["tt", "n", "t"] {
        assert!(!scans(&said, alias), "the view scans {alias}: {said}");
    }
    assert!(
        !scans(&said, "timed_tests") && !scans(&said, "tests_ever_reported"),
        "{said}"
    );
}

/// The tests the view `tests_on_main` gives for a project's workflow, as their units and names.
fn names(path: &std::path::Path, project: &str, workflow: &str) -> Vec<String> {
    let db = Connection::open(path).expect("the database opens");
    let mut statement = db
        .prepare("SELECT unit, name FROM tests_on_main WHERE project = ?1 AND workflow = ?2")
        .expect("the view is read");
    let mut names: Vec<String> = (statement.query_map([project, workflow], |row| {
        Ok(format!("{} {}", row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    }))
    .expect("the view is read")
    .collect::<Result<_, _>>()
    .expect("the view is read");
    names.sort();
    names
}

/// Fills a store with the lists of nightly runs and the runs of works that tell the tests main has now, and checks what
/// the view `tests_on_main` gives of them. The works are numbered from 11, so that the store may hold others.
fn the_view_gives_the_names_main_has_now(db: &Db) {
    let mut store = db.open();
    // Lists of the project `one`: an older one of the workflow (`gone` is only in it), the latest, and a newer one of
    // another workflow. The project `two` has a list of its own, older than the latest of `one`.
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
    let second = list("two", "nightly.yml", 50, vec![test("two-kept", None, None)]);
    for kept in [&older, &latest, &other, &second] {
        store.keep_nightly_list(kept).expect("the list is kept");
    }
    let tests = |name: &str| -> i64 {
        count(
            &db.path,
            &format!("SELECT test FROM tests_ever_reported WHERE name = '{name}'"),
        ) as i64
    };
    // Full runs of works, with the run's number on GitHub: 150 is before the latest list of `one`, 250 and 260 after it.
    // The work of 260 was merged, the work of 250 was not, and the work of 150 was.
    let raw = Connection::open(&db.path).expect("the database opens");
    // The works the runs are of are not all made: the view reads the rows, not what they refer to.
    raw.execute_batch("PRAGMA foreign_keys = OFF")
        .expect("the keys are not checked");
    let mut next = 1_000;
    for (work, at, run_id, test_name, source) in [
        (11, 1, 150, "before-the-list", "full"),
        (12, 1, 250, "unmerged-work", "full"),
        (13, 1, 260, "merged-since", "full"),
        (13, 2, 261, "fast-run-since", "fast"),
        (14, 1, 270, "of-another-project", "full"),
    ] {
        raw.execute(
            "INSERT OR IGNORE INTO tests_ever_reported (unit, name) VALUES ('carry::all', ?1)",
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
    for work in [11, 13, 14] {
        raw.execute(
            "INSERT INTO merges (work, at, checked, commit_id) VALUES (?1, 9, 'abc', 'abc')",
            [work],
        )
        .expect("the merge is kept");
    }
    // The works 11 to 13 are of the project `one`, and the work 14, merged as the others, of the project `two`: GitHub's
    // numbers of the runs of two repositories are not to be compared.
    for (work, project) in [(11, "one"), (12, "one"), (13, "one"), (14, "two")] {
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
        names(&db.path, "one", "nightly.yml"),
        ["carry::all kept", "carry::all merged-since", "carry::all slow-group"],
        "the latest list, and the full run since of the project's work that was merged"
    );
    assert_eq!(
        names(&db.path, "one", "whole.yml"),
        ["carry::all not-a-test"],
        "the list of a workflow is its own"
    );
    assert_eq!(
        names(&db.path, "two", "nightly.yml"),
        ["carry::all of-another-project", "carry::all two-kept"],
        "the list of a project is its own, and its work's run is taken after it"
    );
}

/// The migration that renames the table of every name and makes the view of the tests main has now.
const NAMES_MIGRATION: &str = "202612152000";

/// A file as it was before that migration: a new file with the migration taken back (the view dropped, the table under its
/// old name, the migration unrecorded). A file made by the chain of migrations from the first schema takes about 0.4 s,
/// and a new file's own schema is what that chain comes to (the test of the migrated files holds them to it), so that
/// this takes back the one migration and costs about 0.03 s. It holds while no later migration changes what this one makes.
fn kept_before_the_names_were_renamed() -> Db {
    let db = Db::new();
    drop(db.open());
    let name = (all_migrations().into_iter())
        .find(|name| name.starts_with(NAMES_MIGRATION))
        .expect("the migration is there");
    Connection::open(&db.path)
        .expect("the database opens")
        .execute_batch(&format!(
            "DROP VIEW tests_on_main; ALTER TABLE tests_ever_reported RENAME TO test_names; \
             DELETE FROM migrations WHERE name = '{name}'"
        ))
        .expect("the migration is taken back");
    db
}

// Reference: the schema's own words (the comment of the view `tests_on_main`): the tests main has now are those of the
// latest list of each project's workflow and those of the full workflows' runs, made after it, of the project's works
// merged since; a name only an earlier list or a run before the latest list has is not, a run of another workflow is no
// list of this one, a full run of a work that was not merged, or a fast run, is not main's, and a work of another
// project is not the project's. Fails where the view gives a name of an older list, leaves out a name of the latest list
// or of a merged work's full run since, or takes another workflow's list or another project's work as its own.
#[test]
fn the_view_of_the_tests_main_has_gives_them_in_a_new_file() {
    the_view_gives_the_names_main_has_now(&Db::new());
}

// Reference: the same words and the migration's (db/migrations/202612152000-name-the-tests-main-has-now.sql): a file
// made before the migration has the view as a new file does, and the view gives the same. Fails where the migration's
// view differs from the schema's in what it gives.
#[test]
fn the_view_of_the_tests_main_has_gives_them_in_a_migrated_file() {
    let old = kept_before_the_names_were_renamed();
    drop(old.open());
    the_view_gives_the_names_main_has_now(&old);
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
    assert_eq!(after["tests_ever_reported"], before["test_names"], "no name lost");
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

// Reference: the migration's own words (db/migrations/202612152000-name-the-tests-main-has-now.sql): a file made before
// it holds every name, and the times and the lists that name a test, under the table's new name, with no table left
// under the old; the keys of the times and the lists name the table by its new name, and opened it has the view a new
// file has. Fails where a name, a time or a list row is lost, where the old table is left, where a key still names the
// old table, or where the view is left out.
#[test]
fn a_file_before_the_table_of_every_name_was_renamed_is_migrated_with_what_it_held_and_has_the_view() {
    let old = kept_before_the_names_were_renamed();
    let new = Db::new();
    drop(new.open());
    assert_eq!(done(&old.path).len() + 1, all_migrations().len());
    {
        let file = Connection::open(&old.path).expect("the database opens");
        file.execute_batch(
            "PRAGMA foreign_keys = OFF; \
             INSERT INTO test_names (unit, name) VALUES ('carry::all', 'a'), ('carry::all', 'b'); \
             INSERT INTO nightly_lists (project, workflow, run, head) VALUES ('one', 'nightly.yml', 5, 'abc'); \
             INSERT INTO nightly_tests (listing, test, outcome) VALUES (1, 1, 'passed'); \
             INSERT INTO timed_tests (work, at, test, passed) VALUES (1, 1, 2, 1);",
        )
        .expect("the names, a list and a time are kept as they were");
    }
    let before = dump(&old.path);
    drop(old.open());
    assert_eq!(done(&old.path), all_migrations());
    let after = dump(&old.path);
    assert_eq!(
        after["tests_ever_reported"], before["test_names"],
        "the names are kept as they were"
    );
    assert_eq!(after["nightly_tests"], before["nightly_tests"], "no list row lost");
    assert_eq!(after["timed_tests"], before["timed_tests"], "no time lost");
    assert!(!after.contains_key("test_names"), "the old table is left");
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables, keys or indexes than a new one"
    );
    for table in ["timed_tests", "nightly_tests"] {
        let file = Connection::open(&old.path).expect("the database opens");
        let named: Vec<String> = file
            .prepare(&format!("PRAGMA foreign_key_list({table})"))
            .expect("the keys are listed")
            .query_map([], |row| row.get::<_, String>(2))
            .expect("the keys are listed")
            .collect::<Result<_, _>>()
            .expect("the keys are listed");
        assert!(
            named.iter().any(|t| t == "tests_ever_reported") && !named.iter().any(|t| t == "test_names"),
            "a key of {table} names {named:?}"
        );
    }
    for path in [&old.path, &new.path] {
        assert_eq!(
            count(
                path,
                "SELECT count(*) FROM sqlite_master WHERE type = 'view' AND name = 'tests_on_main'"
            ),
            1,
            "the view is in the file"
        );
    }
    assert_eq!(
        names(&old.path, "one", "nightly.yml"),
        ["carry::all a"],
        "the view gives the test of the list kept before the migration"
    );
}
