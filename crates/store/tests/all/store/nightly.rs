//! What the store keeps of the nightly workflows of the projects: each reading, in the order it was kept, with the run it
//! rests on and why the run failed, across an opening; and what a reading says apart from when it was read.

use store::{
    NightlyFound, NightlyJob, NightlyRead, NightlyRun, NightlyState, NightlyTest, NightlyTests, NightlyUnbuilt,
};

use super::opening::{SCHEMA_1, all_migrations, done, migrate_before};
use super::*;

fn read(project: &str, workflow: &str, at: u64, state: NightlyState) -> NightlyRead {
    NightlyRead {
        project: project.to_string(),
        workflow: workflow.to_string(),
        read_at: Time(START + at),
        state,
        run: None,
        why: None,
        held: false,
        found: None,
    }
}

fn run(id: u64, at: u64) -> NightlyRun {
    NightlyRun {
        id,
        url: format!("https://github.example/runs/{id}"),
        commit: format!("{id:040x}"),
        at: Time(START + at),
    }
}

// Each reading is given back as it was kept, in the order kept, across an opening: a failed run with its jobs and tests,
// a workflow that never ran, one that could not be read and why, and a passed one; a store that never kept one gives
// none. Well under a second alone; no other test reads the nightly readings back.
#[test]
fn every_reading_of_a_nightly_workflow_is_given_back_in_order_with_what_it_rests_on_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.nightly_reads(), Ok(Vec::new()), "none in a new store");
    let mut failed = read("wf", "nightly.yml", 0, NightlyState::Failed);
    failed.run = Some(run(7, 100));
    failed.found = Some(NightlyFound {
        jobs_unreadable: None,
        jobs: vec![
            NightlyJob {
                name: "sanitizers".to_string(),
                url: Some("https://github.example/jobs/1".to_string()),
                tail: Some("error: leak detected".to_string()),
            },
            NightlyJob {
                name: "io-hosts".to_string(),
                url: None,
                tail: None,
            },
        ],
        tests: NightlyTests::Read {
            failed: vec![NightlyTest {
                unit: "io".to_string(),
                name: "reads::a_file".to_string(),
            }],
            unbuilt: vec![NightlyUnbuilt {
                unit: "soak".to_string(),
                why: "error[E0432]: unresolved import".to_string(),
            }],
            more: 3,
        },
    });
    let mut never = read("wf", "io-hosts.yml", 1000, NightlyState::NotRun);
    never.why = Some("it never ran on main".to_string());
    let mut unreadable = read("other", "nightly.yml", 2000, NightlyState::Unreadable);
    unreadable.why = Some("HTTP 404: Not Found".to_string());
    let mut passed = read("wf", "nightly.yml", 3000, NightlyState::Passed);
    passed.run = Some(run(8, 2900));
    let mut unreadable_tests = read("wf", "other.yml", 4000, NightlyState::Failed);
    unreadable_tests.run = Some(run(9, 3900));
    unreadable_tests.found = Some(NightlyFound {
        jobs: Vec::new(),
        jobs_unreadable: Some("HTTP 404: Not Found".to_string()),
        tests: NightlyTests::Unreadable("it holds no JUnit file".to_string()),
    });
    let kept = vec![failed, never, unreadable, passed, unreadable_tests];
    for reading in &kept {
        store.keep_nightly(reading).expect("it is kept");
    }
    assert_eq!(store.nightly_reads(), Ok(kept.clone()));
    drop(store);
    assert_eq!(db.open().nightly_reads(), Ok(kept));
}

// What a reading found, kept before the words for what could not be read were named `unreadable` (a run's jobs under the
// key `jobs_unread`, its tests as `Unread`), reads as the same finding, and the engine writes the new words (records are
// only added to, so those of before are read all the same).
#[test]
fn a_finding_kept_with_what_it_could_not_read_under_the_names_unread_reads_as_unreadable_and_is_written_as_unreadable()
{
    let before: NightlyFound = serde_json::from_str(
        r#"{"jobs":[],"jobs_unread":"HTTP 404: Not Found","tests":{"Unread":"it holds no JUnit file"}}"#,
    )
    .expect("a finding kept before");
    let now = NightlyFound {
        jobs: Vec::new(),
        jobs_unreadable: Some("HTTP 404: Not Found".to_string()),
        tests: NightlyTests::Unreadable("it holds no JUnit file".to_string()),
    };
    assert_eq!(before, now);
    let kept = serde_json::to_string(&now).expect("it is JSON");
    assert_eq!(
        kept,
        r#"{"jobs":[],"jobs_unreadable":"HTTP 404: Not Found","tests":{"Unreadable":"it holds no JUnit file"}}"#
    );
    assert_eq!(serde_json::from_str::<NightlyFound>(&kept).expect("it reads"), now);
}

// Two readings say the same where only when they were read differs, and not where the run, the commit or the words do;
// so a workflow read every hour keeps a row each time its reading changes, not each time it is read.
#[test]
fn a_reading_says_no_more_than_the_one_before_it_where_only_the_time_it_was_read_differs() {
    let mut before = read("wf", "nightly.yml", 0, NightlyState::Passed);
    before.run = Some(run(8, 0));
    let mut later = before.clone();
    later.read_at = Time(START + 3_600_000);
    assert!(later.same_as(&before));
    let mut other_run = later.clone();
    other_run.run = Some(run(9, 0));
    assert!(!other_run.same_as(&before), "another run is another reading");
    let mut worse = later.clone();
    worse.state = NightlyState::Failed;
    assert!(!worse.same_as(&before));
    let mut worded = later.clone();
    worded.why = Some("late".to_string());
    assert!(!worded.same_as(&before));
    let mut held = later;
    held.held = true;
    assert!(!held.same_as(&before));
}

// A file made with the version before the table was kept opens with it, empty, and the migration is the only change.
#[test]
fn a_file_of_the_version_before_the_nightly_readings_opens_with_none_and_keeps_new_ones() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(&file, "202611301400");
        let has: bool = file
            .query_row(
                "SELECT count(*) > 0 FROM sqlite_master WHERE name = 'nightly_reads'",
                [],
                |row| row.get(0),
            )
            .expect("the tables are listed");
        assert!(!has, "the table is not there before its version");
    }
    let mut store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    assert_eq!(store.nightly_reads(), Ok(Vec::new()));
    let reading = read("wf", "nightly.yml", 0, NightlyState::NotRun);
    store.keep_nightly(&reading).expect("it is kept");
    assert_eq!(store.nightly_reads(), Ok(vec![reading]));
}

// A reading that a workflow is turned off by hand, and one that a workflow is not yet due, are kept and given back across
// an opening as the other states are. Before the table's name check allowed their names, keeping either was refused.
#[test]
fn a_reading_that_a_workflow_is_off_or_not_yet_due_is_kept_and_given_back_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    let off = read("wf", "whole-rebuild.yml", 1000, NightlyState::Off);
    let mut not_due = read("wf", "nightly.yml", 2000, NightlyState::NotDue);
    not_due.why = Some("its first scheduled run is due at 2026-12-04 16:41 UTC".to_string());
    let kept = vec![off, not_due];
    for reading in &kept {
        store.keep_nightly(reading).expect("it is kept");
    }
    assert_eq!(store.nightly_reads(), Ok(kept.clone()));
    drop(store);
    assert_eq!(db.open().nightly_reads(), Ok(kept));
}

// A file made with the version before the readings could say a workflow is off or not yet due keeps the readings it holds,
// each as it was, and keeps both states after the migration: the migration rebuilds the table and carries each row across.
#[test]
fn a_file_of_the_version_before_off_and_not_due_keeps_its_readings_and_keeps_both_states_after() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(
            &file,
            "202612120830-keep-a-nightly-reading-that-the-workflow-is-off-or-not-yet-due",
        );
        file.execute(
            &format!(
                "INSERT INTO nightly_reads (project, workflow, read_at, state, run, url, head, at, why, held, found) \
                 VALUES ('wf', 'nightly.yml', {}, 'Unreadable', NULL, NULL, NULL, NULL, 'HTTP 404: Not Found', 0, NULL)",
                START + 1000
            ),
            [],
        )
        .expect("a reading is kept by the version before");
    }
    let mut store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    let mut before = read("wf", "nightly.yml", 1000, NightlyState::Unreadable);
    before.why = Some("HTTP 404: Not Found".to_string());
    let off = read("wf", "whole-rebuild.yml", 2000, NightlyState::Off);
    store.keep_nightly(&off).expect("it is kept");
    assert_eq!(store.nightly_reads(), Ok(vec![before, off]));
}

// A file made with the version before the readings could say a workflow is off or not yet due keeps a not-due reading kept
// after the migration, as it keeps an off one: the name check of the table takes `NotDue` once the migration has run, and
// the reading comes back as it was kept. The reference is the reading kept and read back, with its why.
#[test]
fn a_file_of_the_version_before_keeps_a_not_due_reading_after_the_migration() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(
            &file,
            "202612120830-keep-a-nightly-reading-that-the-workflow-is-off-or-not-yet-due",
        );
    }
    let mut store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    let mut not_due = read("wf", "nightly.yml", 2000, NightlyState::NotDue);
    not_due.why = Some("its first scheduled run is due at 2026-12-04 16:41 UTC".to_string());
    store.keep_nightly(&not_due).expect("it is kept");
    assert_eq!(store.nightly_reads(), Ok(vec![not_due.clone()]));
    drop(store);
    assert_eq!(db.open().nightly_reads(), Ok(vec![not_due]));
}
