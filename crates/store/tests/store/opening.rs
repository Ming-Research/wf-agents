//! Opening a database: a new one is made with the schema, one made before is opened with what it holds, one made with
//! an earlier version of the schema is copied whole and then migrated to this one, and one of any other version is
//! refused.

use store::{Fault, ItemNumber, SCHEMA, SCHEMA_VERSION, before_migration};

use super::*;

/// The tables the schema makes, as it names them.
fn schema_tables() -> BTreeSet<String> {
    (SCHEMA.lines())
        .filter_map(|line| line.strip_prefix("CREATE TABLE "))
        .map(|rest| rest.split_whitespace().next().expect("a name").to_string())
        .collect()
}

#[test]
fn a_new_file_is_made_with_the_schema_its_version_and_a_write_ahead_log() {
    let db = Db::new();
    let store = db.open();
    assert_eq!(store.items(), Ok(vec![]));
    assert_eq!(store.works(), Ok(vec![]));
    let tables: BTreeSet<String> = dump(&db.path).into_keys().collect();
    assert_eq!(tables, schema_tables());
    assert_eq!(tables.len(), 72);
    let file = Connection::open(&db.path).expect("the database opens");
    let version: u32 = (file.query_row("SELECT version FROM schema_version", [], |row| row.get(0))).expect("a version");
    assert_eq!(version, SCHEMA_VERSION);
    let mode: String = (file.query_row("PRAGMA journal_mode", [], |row| row.get(0))).expect("a journal mode");
    assert_eq!(mode, "wal");
}

#[test]
fn a_file_made_before_is_opened_with_what_it_holds() {
    let mut d = Driver::new();
    history(&mut d);
    let db = Db::new();
    {
        let mut store = db.open();
        let work = first_work(&mut store);
        store
            .add(
                &first("second", "2", &[ItemNumber(1)]),
                "judged",
                Time(START + 1),
                &Work::default(),
            )
            .expect("the item is added");
        store.save(work, &d.work).expect("the work is saved");
    }
    let before = dump(&db.path);
    let store = db.open();
    assert_eq!(dump(&db.path), before, "opening changed the database");
    assert_eq!(store.items().expect("the items").len(), 2);
    assert_eq!(store.works().expect("the works").len(), 2);
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work));
}

#[test]
fn a_file_of_another_version_of_the_schema_is_refused() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute_batch(
        "CREATE TABLE schema_version (version INTEGER PRIMARY KEY); INSERT INTO schema_version VALUES (999);",
    )
    .expect("the database is made");
    drop(file);
    let found = Store::open(&db.path).err();
    let expected = SCHEMA_VERSION;
    assert_eq!(
        found,
        Some(Fault::Schema {
            found: Some(999),
            expected
        })
    );
}

#[test]
fn a_file_with_tables_and_no_version_is_refused() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute_batch("CREATE TABLE elsewhere (x INTEGER);")
        .expect("the database is made");
    drop(file);
    let expected = SCHEMA_VERSION;
    assert_eq!(
        Store::open(&db.path).err(),
        Some(Fault::Schema { found: None, expected })
    );
    // Nothing was made in it.
    let tables: BTreeSet<String> = dump(&db.path).into_keys().collect();
    assert_eq!(tables, ["elsewhere".to_string()].into());
}

/// Version 1 of the schema, as databases were made with it before a pause said who paused the work and why.
pub(crate) const SCHEMA_1: &str = include_str!("schema-1.sql");

/// The columns of each table of the database, with their types, whether they may be null, their defaults and their
/// places in the keys.
pub(crate) fn columns(path: &Path) -> BTreeMap<String, Vec<Vec<String>>> {
    let db = Connection::open(path).expect("the database opens");
    let mut out = BTreeMap::new();
    for table in dump(path).into_keys() {
        let mut query = db
            .prepare(&format!("PRAGMA table_info({table})"))
            .expect("the table is described");
        let rows: Vec<Vec<String>> = (query.query_map([], |row| {
            (1..6)
                .map(|i| row.get::<_, Value>(i).map(|v| format!("{v:?}")))
                .collect::<Result<Vec<_>, _>>()
        }))
        .expect("the table is described")
        .collect::<Result<_, _>>()
        .expect("the table is described");
        out.insert(table, rows);
    }
    out
}

/// Every row of the table of the schema's version.
pub(crate) fn versions(path: &Path) -> Vec<u32> {
    let file = Connection::open(path).expect("the database opens");
    let mut query = file
        .prepare("SELECT version FROM schema_version")
        .expect("the versions are read");
    let rows = query.query_map([], |row| row.get(0)).expect("the versions are read");
    rows.collect::<Result<_, _>>().expect("the versions are read")
}

/// A work as one kept before the engine paused works itself: the owner pauses it as it is added, and lets it on; the
/// writer hands in its text and the judge asks the owner a question.
fn kept_before() -> Work {
    let mut d = Driver::new();
    d.on(Event::Paused {
        by: Pauser::Owner,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    d.wrote("request", Outsider::Person, None);
    d.on(Event::Resumed);
    d.end(hands_in(&[("text", None)]));
    d.end_recording_a_question(Came::asks(vec![tool("search")]));
    // Its rounds were kept before a round said the context it ended with and how often it was compacted, and its
    // runs before a return said what it dealt with.
    for spent in d.work.spent.values_mut() {
        spent.context_tokens = None;
        spent.compactions = 0;
    }
    for finished in &mut d.work.records.finished {
        finished.dealt_with = None;
    }
    d.work
}

/// A work as a file made before version 32 of the schema holds it: its pauses wait for no item, which no table kept.
pub(crate) fn before_pauses_waited_for_items(work: &mut Work) {
    for pause in &mut work.records.pauses {
        pause.waits_for.clear();
    }
}

/// A work as a file made before version 34 of the schema holds it: no call is held until a wait of the engine's, which
/// no table kept. The wait itself is a call like any, and stays.
pub(crate) fn before_held_calls(work: &mut Work) {
    work.records.held.clear();
}

/// A work as a file made before version 36 of the schema holds it: the cost of every round, keep-warm ping and fork is
/// known, no table saying where it was not.
pub(crate) fn before_unpriced(work: &mut Work) {
    for spent in work.spent.values_mut() {
        spent.unpriced = false;
    }
    for ping in &mut work.pinged {
        ping.spent.unpriced = false;
    }
    for fork in &mut work.forked {
        fork.unpriced = false;
    }
}

/// A work as a file made before version 39 of the schema holds it: no job of a run of the CI says how long it waited for
/// a runner, which no column kept.
pub(crate) fn before_jobs_said_how_long_they_queued(work: &mut Work) {
    for timed in &mut work.timed {
        for job in &mut timed.reading.jobs {
            job.queued_millis = None;
        }
    }
}

/// A work as a file migrated from before version 41 holds it: such a file kept no follow or clear, whatever
/// the history the work was made from has, and the migration follows a work only for a reply the owner had not read,
/// which the flows of these works declare no cell's words block for.
pub(crate) fn before_follows_were_kept(mut work: Work) -> Work {
    work.records.follows.clear();
    work.records.clears.clear();
    work
}

/// The work as a file made with this earlier version of the schema holds it, and a file of this version that holds
/// it: the rows a store of this version keeps, each copied into the earlier file in the columns its table has there.
pub(crate) fn kept_in(version: u32, work: &Work) -> (Db, Db) {
    kept_in_works(version, &[work])
}

/// As [`kept_in`], of several works, the first of the first item and each after it of an item of its own.
fn kept_in_works(version: u32, works: &[&Work]) -> (Db, Db) {
    kept_in_flows(version, works, &[])
}

/// As [`kept_in_works`], with these versions of flows kept first, which the works may have been on.
pub(crate) fn kept_in_flows(version: u32, works: &[&Work], flows: &[store::KeptFlow]) -> (Db, Db) {
    let new = Db::new();
    {
        let mut store = new.open();
        for flow in flows {
            store.keep_flow(flow).expect("the flow is kept");
        }
        let number = first_work(&mut store);
        store.save(number, works[0]).expect("the work is saved");
        for (i, work) in works.iter().enumerate().skip(1) {
            let (_, number) = store
                .add(
                    &first("another item", "2", &[]),
                    "judged",
                    Time(START + i as u64),
                    &Work::default(),
                )
                .expect("the item is added");
            store.save(number, work).expect("the work is saved");
        }
    }
    let old = Db::new();
    {
        let file = Connection::open(&old.path).expect("the database opens");
        // The rows are copied table by table, in no order of what they name.
        file.pragma_update(None, "foreign_keys", "OFF")
            .expect("the foreign keys are let be");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        store::migrate(&file, 1, version).expect("the migrations run");
        let path = new.path.to_str().expect("the path is text");
        file.execute("ATTACH DATABASE ?1 AS new", [path])
            .expect("the new file is attached");
        for table in dump(&old.path).into_keys().filter(|t| t != "schema_version") {
            // A table a new file no longer has holds no row of it: `owner_read` of versions 37 to 40 is replaced by what
            // version 41 keeps, and a file made with it keeps no reads; `observations_read` is dropped by version 45,
            // which nothing ever wrote a row to; the tables of the three switches of versions before 46 are replaced
            // by `switches`, which a new file holds no row of either.
            let kept_in_new: bool = file
                .query_row(
                    "SELECT count(*) > 0 FROM new.sqlite_master WHERE type = 'table' AND name = ?1",
                    [&table],
                    |row| row.get(0),
                )
                .expect("the new file's tables are listed");
            if !kept_in_new {
                assert!(
                    [
                        "owner_read",
                        "observations_read",
                        "keep_warm",
                        "moving_on",
                        "everything_paused"
                    ]
                    .contains(&table.as_str()),
                    "a new file lacks the table {table}"
                );
                continue;
            }
            let mut query = file
                .prepare(&format!("PRAGMA main.table_info({table})"))
                .expect("the table is described");
            let names: Vec<String> = (query.query_map([], |row| row.get(1)).expect("its columns"))
                .collect::<Result<_, _>>()
                .expect("its columns");
            // The tokens sent and not read from the cache were named `input_tokens` in the tables of a round's, a ping's
            // and a fork's spend before version 31.
            let from: Vec<&str> = (names.iter())
                .map(|name| match (table.as_str(), name.as_str()) {
                    ("spent" | "pinged" | "forked", "input_tokens") => "uncached_tokens",
                    _ => name.as_str(),
                })
                .collect();
            let (names, from) = (names.join(", "), from.join(", "));
            file.execute(
                &format!("INSERT INTO main.{table} ({names}) SELECT {from} FROM new.{table}"),
                [],
            )
            .expect("the rows are copied");
        }
    }
    (old, new)
}

#[test]
fn a_file_made_with_the_first_version_of_the_schema_is_migrated_and_its_pauses_read_as_the_owners() {
    let work = kept_before();
    let (old, new) = kept_in(1, &work);
    let pauses: u64 = (Connection::open(&old.path).expect("the database opens"))
        .query_row("SELECT count(*) FROM pauses", [], |row| row.get(0))
        .expect("the pauses are counted");
    assert_eq!(pauses, 2, "the old file holds the pause and the letting on");

    let store = old.open();
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(work)));
    // The version's one row reads this version, as it does in a new file: code that reads the row finds no older one.
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    assert_eq!(versions(&new.path), [SCHEMA_VERSION]);
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    // Opened again, it is opened as it is.
    drop(store);
    let before = dump(&old.path);
    old.open();
    assert_eq!(dump(&old.path), before, "opening the migrated file again changed it");
}

// A file of version 43 is migrated: each try it kept ran with `claude`, the one agents' program there was, whatever a
// store of this version would say of it, and it keeps no session id a program said, whose table version 44 adds,
// empty. Fails where the migration names no program, names another, or leaves the table out. Milliseconds.
#[test]
fn a_file_of_version_43_is_migrated_and_each_of_its_tries_reads_as_run_with_claude() {
    let mut work = of_the_new_form();
    for ran in &mut work.ran {
        ran.on.program = "another program".to_string();
    }
    let at = work.tick();
    let ran = work.ran.last().expect("a try").clone();
    work.said_sessions.push(work::SaidSession {
        at,
        run: ran.run,
        round: ran.round,
        attempt: ran.attempt,
        id: "the program's own id".to_string(),
    });
    let (old, new) = kept_in(43, &work);
    let store = old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert!(!loaded.ran.is_empty(), "the work's tries are kept");
    assert!(
        loaded.ran.iter().all(|ran| ran.on.program == "claude"),
        "{:?}",
        loaded.ran
    );
    assert_eq!(loaded.said_sessions, []);
    let mut before = work;
    for ran in &mut before.ran {
        ran.on.program = "claude".to_string();
    }
    before.said_sessions.clear();
    assert_eq!(loaded, before, "the rest is read as it was kept");
}

// A file of version 46 is migrated: each pause it kept is carried as it was and names no batch, and the table of the
// batches is added, empty. Fails where the migration changes a pause, puts one in a batch, or leaves the table out.
// Milliseconds.
#[test]
fn a_file_of_version_46_is_migrated_keeping_each_pause_as_it_was_in_no_batch_and_with_a_table_for_batches() {
    let mut d = Driver::new();
    history(&mut d);
    let work = d.work;
    let (old, new) = kept_in(46, &work);
    let before = dump(&old.path);
    assert!(!before["pauses"].is_empty(), "the work was paused");
    assert!(
        !before.contains_key("pause_batches"),
        "a file of version 46 has no batches"
    );
    let store = old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    let after = dump(&old.path);
    let mut in_no_batch: Vec<Vec<String>> = (before["pauses"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            row
        })
        .collect();
    in_no_batch.sort();
    assert_eq!(after["pauses"], in_no_batch);
    assert_eq!(after["pause_batches"], Vec::<Vec<String>>::new());
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert!(loaded.records.pauses.iter().all(|pause| pause.batch.is_none()));
    assert_eq!(loaded, work, "the rest is read as it was kept");
}

#[test]
fn a_file_of_version_9_is_migrated_and_its_runs_read_as_dealing_with_everything_that_ran_them() {
    // A work of the engine as one kept at version 9 holds it: its runs say nothing of what they dealt with; one of its
    // versions was handed in as changing nothing in meaning.
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    for finished in &mut work.records.finished {
        finished.dealt_with = None;
    }
    work.records.finished[0].writes[0].meaning_unchanged = true;
    // Nor were its questions and answers entries of their own, and it kept no pull request.
    work.records.questions.clear();
    work.records.answers.clear();
    work.pulls.clear();
    before_pauses_waited_for_items(&mut work);
    before_held_calls(&mut work);
    before_unpriced(&mut work);
    // Nor how long the tests and jobs of a run of the CI took, which version 30 keeps.
    work.timed.clear();
    // Its tries recorded the directory of the program's settings as their account, which version 21 keeps apart.
    for ran in &mut work.ran {
        ran.on.account = None;
    }
    let mut kept = work.clone();
    for ran in &mut kept.ran {
        ran.on.account = ran.on.directory.take();
    }
    let (old, new) = kept_in(9, &kept);
    let mut store = old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    // Read as before: no run says what it dealt with, and what mattered and what did not is read as it was kept.
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert!(loaded.records.finished.iter().all(|f| f.dealt_with.is_none()));
    assert!(loaded.records.finished[0].writes[0].meaning_unchanged);
    let work = before_follows_were_kept(work);
    assert_eq!(loaded, work);
    // A work of the new form is kept in it beside, as in a file made at this version.
    let new = of_the_new_form();
    let (_, number) = store
        .add(&first("second", "2", &[]), "judged", Time(START), &Work::default())
        .expect("the item is added");
    store.save(number, &new).expect("the work is saved");
    let opened = old.open();
    assert_eq!(opened.load(number), Ok(new));
    assert_eq!(opened.load(WorkNumber(1)), Ok(work));
}

#[test]
fn a_file_of_version_10_is_migrated_with_the_observations_of_the_returns_its_runs_were_taken_on() {
    // A work as one kept at version 10 holds it: a return of the writer's sent back and the one taken, and the judge's
    // taken, each saying observations.
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: super::observations::observing(&["Said in a return sent back."]),
        ..wanting()
    });
    d.end(Came {
        said: super::observations::observing(&["The writer's first.", "The writer's second."]),
        ..hands_in(&[("text", None)])
    });
    d.end(Came {
        said: super::observations::observing(&["The judge's."]),
        ..hands_in(&[("opinions", None), ("verdict", Some("yes"))])
    });
    let (old, new) = kept_in(10, &d.work);
    old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    // Its observations are kept as the file of that version kept them: those of the returns taken, numbered in the
    // order the runs finished. A file of this version keeps the sent-back return's too, as its runs
    // finish; the past is read as it ran, and the migration does not change it.
    let migrated = super::observations::kept(&old.path);
    assert_eq!(super::observations::kept(&new.path).len(), 4);
    // The item was kept before items had projects, so its observations are of no project and reported by none, which
    // the new file's, of an item of a project, are not.
    assert!(
        migrated.iter().all(|o| o.project.is_none() && o.reported_by.is_none()),
        "a migrated observation names a project"
    );
    assert!(
        (super::observations::kept(&new.path).iter()).all(|o| o.project.as_deref() == Some("one")),
        "an observation of the new file lacks the project of its item"
    );
    let said: Vec<(u64, &str, &str)> = (migrated.iter())
        .map(|o| {
            (
                o.number,
                o.text.as_str(),
                o.round.as_ref().expect("a round").cell.as_str(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (3, "The judge's.", "judge"),
            (2, "The writer's second.", "write"),
            (1, "The writer's first.", "write")
        ]
    );
}

#[test]
fn a_file_of_version_28_keeps_its_observations_and_loses_the_table_of_their_readings_as_it_is_migrated() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: super::observations::observing(&["The first.", "The second."]),
        ..hands_in(&[("text", None)])
    });
    let (old, new) = kept_in(28, &d.work);
    // A reading of the first, in the file made before: the table that held it is dropped with it.
    (Connection::open(&old.path).expect("the database opens"))
        .execute("INSERT INTO observations_read (observation, at) VALUES (1, 5000)", [])
        .expect("the reading is kept");
    old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    let migrated = super::observations::kept(&old.path);
    let said: Vec<(u64, &str)> = (migrated.iter()).map(|o| (o.number, o.text.as_str())).collect();
    assert_eq!(
        said,
        [(2, "The second."), (1, "The first.")],
        "the observations were not kept"
    );
    for path in [&old.path, &new.path] {
        let tables: u64 = (Connection::open(path).expect("the database opens"))
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'observations_read'",
                [],
                |row| row.get(0),
            )
            .expect("the tables are counted");
        assert_eq!(tables, 0, "the table of the readings is still in {path:?}");
    }
    assert!(
        migrated
            .iter()
            .all(|o| o.round.is_some() && o.title.is_none() && o.tags.is_empty())
    );
    // The migrated file takes an observation an architect adds, numbered after those kept.
    let observations = store::Observations::open(&old.path).expect("the observations open");
    let added = store::NewObservation {
        text: "Added.".to_string(),
        title: None,
        tags: Vec::new(),
        project: "one".to_string(),
        reported_by: "one".to_string(),
        engine_work: None,
    };
    assert_eq!(observations.add(&added, Time(6000)), Ok(3));
}

#[test]
fn a_file_of_version_48_keeps_its_observations_none_of_them_the_engines_as_it_is_migrated() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: super::observations::observing(&["Kept before."]),
        ..hands_in(&[("text", None)])
    });
    let (old, new) = kept_in(48, &d.work);
    old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    let migrated = super::observations::kept(&old.path);
    assert_eq!(migrated.len(), 1);
    assert!(
        migrated.iter().all(|o| o.engine_work.is_none()),
        "an observation kept before is the engine's"
    );
}

/// The three columns of the line of calls of each return a file keeps, in the order the returns were taken.
fn lines_of_calls(path: &Path) -> Vec<(Option<i64>, Option<i64>, Option<i64>)> {
    let file = Connection::open(path).expect("the database opens");
    let mut query = file
        .prepare("SELECT calls_allowed, calls_samples, calls_whole_flow FROM returned ORDER BY at")
        .expect("the lines are read");
    let rows = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the lines are read");
    rows.collect::<Result<_, _>>().expect("the lines are read")
}

// A file of version 50 is migrated: each return it kept came with no line of calls, so its three columns hold nothing
// and it loads as it was kept, and a return written to the file afterwards with a line keeps the line. Fails where the
// migration leaves a column out, fills one in, or makes an old row fail the checks of the new columns, or where the
// line of a return is not written or read. Milliseconds.
#[test]
fn a_file_of_version_50_is_migrated_and_each_return_it_kept_reads_as_one_that_came_with_no_line_of_calls() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(hands_in(&[("text", None)]));
    d.end_recording_a_question(Came::asks(vec![tool("search")]));
    let work = d.work;
    let (old, new) = kept_in(50, &work);
    assert!(
        (Connection::open(&old.path).expect("the database opens"))
            .prepare("SELECT calls_allowed FROM returned")
            .is_err(),
        "a file of version 50 has no column for the line"
    );
    let mut store = old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    let mut loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert_eq!(loaded, work, "the work is read as it was kept");
    assert!(loaded.records.returned.len() >= 2, "the work kept more than one return");
    assert_eq!(
        lines_of_calls(&old.path),
        vec![(None, None, None); loaded.records.returned.len()],
        "an old return has no line"
    );
    // A return written afterwards keeps its line, and the old ones stay as they were.
    let line = decide::CallsLine {
        allowed: 3,
        samples: 20,
        whole_flow: false,
    };
    let run = loaded.records.returned.last().expect("a return").run;
    let at = loaded.records.next_place();
    loaded.records.returned.push(decide::Returned {
        run,
        at,
        calls_line: Some(line),
    });
    store.save(WorkNumber(1), &loaded).expect("the work is saved");
    assert_eq!(store.load(WorkNumber(1)), Ok(loaded.clone()));
    let lines = lines_of_calls(&old.path);
    assert_eq!(lines.len(), loaded.records.returned.len());
    assert_eq!(lines.last(), Some(&(Some(3), Some(20), Some(0))));
    assert!(lines[..lines.len() - 1].iter().all(|l| *l == (None, None, None)));
}

// The migrated file's foreign keys must name the tables as they are now, which a table made anew under another name and
// renamed can get wrong. The reference is SQLite's own `PRAGMA foreign_key_check` and its enforcement of the keys.
#[test]
fn a_migrated_file_has_sound_foreign_keys_and_takes_the_changes_of_each_kind_of_observation() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: super::observations::observing(&["Kept before."]),
        ..hands_in(&[("text", None)])
    });
    let (old, _new) = kept_in(28, &d.work);
    old.open();
    let file = Connection::open(&old.path).expect("the database opens");
    let broken: Vec<String> = {
        let mut query = file.prepare("PRAGMA foreign_key_check").expect("the keys are checked");
        let rows = query
            .query_map([], |row| row.get::<_, String>(0))
            .expect("the keys are checked");
        rows.collect::<Result<_, _>>().expect("the keys are checked")
    };
    assert_eq!(broken, Vec::<String>::new(), "rows that name nothing");
    let observations = store::Observations::open(&old.path).expect("the observations open");
    let added = store::NewObservation {
        text: "Added.".to_string(),
        title: Some("Named".to_string()),
        tags: vec!["flow".to_string()],
        project: "one".to_string(),
        reported_by: "one".to_string(),
        engine_work: None,
    };
    assert_eq!(observations.add(&added, Time(6000)), Ok(2));
    // Both are changed, in the migrated file, with the keys enforced.
    let changes = [
        (1, store::ObservationChange::Titled("Kept".to_string())),
        (1, store::ObservationChange::Tagged("tests".to_string())),
        (2, store::ObservationChange::Untagged("flow".to_string())),
    ];
    assert_eq!(
        observations.change("Sorting.", &changes, Time(8000)),
        Ok(Ok(vec![true, true, true]))
    );
    let all = observations.all().expect("read");
    let said: Vec<_> = (all.into_iter()).map(|o| (o.number, o.title, o.tags)).collect();
    assert_eq!(
        said,
        [
            (2, Some("Named".to_string()), Vec::new()),
            (1, Some("Kept".to_string()), vec!["tests".to_string()])
        ]
    );
    // A row of the migrated table that is neither a run's nor an architect's is refused by its check.
    assert!(
        file.execute("INSERT INTO observations (text) VALUES ('half')", [])
            .is_err(),
        "a row with a text and no project was taken"
    );
}

/// A work as one kept at version 17 holds it, in which a version is empty where `empty` says so and holds words
/// otherwise, and the same with `inverse` the other way round: the same places, blocks and writers, the two works
/// differing only in which version holds nothing. A request a person wrote, and the opinions a person wrote beside it
/// with words in both works, which run the writer where the request, holding nothing and written before any, says
/// nothing and runs no cell; the owner's main written by the outside as one that does not matter and said to a cell, a
/// choice the outside wrote with an empty content, and a run's writes, one of them changing nothing in meaning and one
/// with a value.
fn kept_at_17(inverse: bool) -> Work {
    // Whether the version of the pattern's `empty` holds nothing in this work.
    let nothing = |empty: bool| empty != inverse;
    let content = |empty: bool| if nothing(empty) { " \t\n" } else { "words" }.to_string();
    let mut d = Driver::new();
    d.on(Event::Wrote {
        block: "request".into(),
        by: Outsider::Person,
        content: content(true),
        matters: true,
        value: None,
    });
    d.on(Event::Wrote {
        block: "opinions".into(),
        by: Outsider::Person,
        content: "words".to_string(),
        matters: true,
        value: None,
    });
    d.on(Event::Wrote {
        block: "main".into(),
        by: Outsider::Outside,
        content: content(false),
        matters: false,
        value: None,
    });
    d.on(Event::Wrote {
        block: "checks".into(),
        by: Outsider::Outside,
        content: String::new(),
        matters: true,
        value: Some("pass".to_string()),
    });
    d.end(hands_in(&[("text", None)]));
    let mut work = d.work;
    for w in &mut work.records.written {
        w.empty = match w.block.as_str() {
            "request" => nothing(true),
            "main" => {
                w.said_to = Some(decide::CellId("write".into()));
                nothing(false)
            }
            _ => false,
        };
    }
    let finished = &mut work.records.finished[0];
    let at = finished.at;
    finished.writes[0].empty = nothing(false);
    finished.writes.push(Write {
        block: "request".into(),
        meaning_unchanged: true,
        value: None,
        empty: nothing(true),
    });
    finished.writes.push(Write {
        block: "verdict".into(),
        meaning_unchanged: false,
        value: Some("no".to_string()),
        empty: false,
    });
    work.contents.insert(("text".into(), at), content(false));
    work.contents.insert(("request".into(), at), content(true));
    work.contents.insert(("verdict".into(), at), String::new());
    work
}

#[test]
fn a_file_of_version_17_is_migrated_and_each_of_its_writes_reads_as_holding_what_its_content_does() {
    let (kept, other) = (kept_at_17(false), kept_at_17(true));
    let of = |w: &Work| -> Vec<bool> {
        (w.records.written.iter().map(|w| w.empty))
            .chain(w.records.finished[0].writes.iter().map(|w| w.empty))
            .collect()
    };
    assert_eq!(of(&kept), [true, false, false, false, false, true, false]);
    assert_eq!(of(&other), [false, false, true, false, true, false, false]);
    let (old, new) = kept_in_works(17, &[&kept, &other]);
    let store = old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    // The migrated file says of each version what a file of this version does, each row with all its columns.
    let new = new.open();
    assert_eq!(new.load(WorkNumber(1)), Ok(kept.clone()));
    assert_eq!(new.load(WorkNumber(2)), Ok(other.clone()));
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(kept)));
    assert_eq!(store.load(WorkNumber(2)), Ok(before_follows_were_kept(other)));
}

/// A file of version 17 that lacks something `make` takes out of it, given the places of the request written and of the
/// run's finish, and says what the refusal says: it is not opened, nothing of it is changed, and the copy taken before
/// holds it as it was.
fn lacking(make: impl Fn(&Connection, i64, i64) -> String) {
    let (old, _) = kept_in(17, &kept_at_17(false));
    let file = Connection::open(&old.path).expect("the database opens");
    let written: i64 =
        (file.query_row("SELECT at FROM written WHERE block = 'request'", [], |r| r.get(0))).expect("a place");
    let finished: i64 = (file.query_row("SELECT at FROM finished WHERE run = 1", [], |r| r.get(0))).expect("a place");
    let wanted = make(&file, written, finished);
    drop(file);
    let before = dump(&old.path);
    match Store::open(&old.path) {
        Err(Fault::Database(said)) => assert!(said.contains(&wanted), "{said:?} does not say {wanted:?}"),
        other => panic!("opened or failed otherwise: {:?}", other.map(|_| ())),
    }
    assert_eq!(dump(&old.path), before, "the file was changed");
    let copies = before_migration::copies(&before_migration::dir(&old.path)).expect("the copies are listed");
    assert_eq!(copies.len(), 1);
    assert_eq!(dump(&copies[0]), before, "the copy is not the file as it was");
}

#[test]
fn a_file_of_version_17_that_lacks_the_content_of_a_version_written_is_not_opened_and_is_left_as_it_was() {
    lacking(|file, written, _| {
        file.execute(
            "DELETE FROM contents WHERE block = 'request' AND version = ?1",
            [written],
        )
        .expect("the content is lacking");
        format!("the content of the version of request written at {written} of W1 is missing")
    });
}

#[test]
fn a_file_of_version_17_that_lacks_the_content_of_a_version_a_run_wrote_is_not_opened_and_is_left_as_it_was() {
    lacking(|file, _, finished| {
        file.execute(
            "DELETE FROM contents WHERE block = 'verdict' AND version = ?1",
            [finished],
        )
        .expect("the content is lacking");
        format!("the content of the version of verdict written by run 1 at {finished} of W1 is missing")
    });
}

#[test]
fn a_file_of_version_17_with_a_write_of_a_run_that_has_no_end_is_not_opened_and_is_left_as_it_was() {
    lacking(|file, _, _| {
        file.pragma_update(None, "foreign_keys", "OFF")
            .expect("the foreign keys are let be");
        file.execute("DELETE FROM finished WHERE run = 1", [])
            .expect("the run is lacking");
        "by run 1 of W1 has no finished run".to_string()
    });
}

#[test]
fn a_file_of_version_20_is_migrated_keeping_every_row_it_holds_its_tries_directories_moved_apart_and_no_account() {
    // A work as the engine keeps one, its tries' accounts none; and as a file of version 20 held it, where what a try
    // recorded as its account was the directory of the program's settings.
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    before_pauses_waited_for_items(&mut work);
    before_held_calls(&mut work);
    before_unpriced(&mut work);
    // A file of version 20 kept no times of the runs of the CI, which version 30 keeps.
    work.timed.clear();
    for ran in &mut work.ran {
        ran.on.account = None;
    }
    let mut at_20 = work.clone();
    for ran in &mut at_20.ran {
        ran.on.account = ran.on.directory.take();
    }
    assert!(
        at_20.ran.iter().any(|ran| ran.on.account.is_some()),
        "a try ran with a directory"
    );
    let (old, new) = kept_in(20, &at_20);
    let before = dump(&old.path);
    let store = old.open();
    assert_eq!(versions(&old.path), [SCHEMA_VERSION]);
    let after = dump(&old.path);
    let spends = ["spent", "pinged", "forked"];
    for (table, rows) in &before {
        if table == "schema_version"
            || table == "ran"
            || table == "items"
            || table == "pauses"
            || spends.contains(&table.as_str())
        {
            continue;
        }
        // Version 45 drops the table of the readings of the observations, which no row was ever written to.
        if table == "observations_read" {
            assert!(rows.is_empty(), "the file made before holds a reading");
            assert_eq!(after.get(table), None, "the table of the readings is still there");
            continue;
        }
        // The tables of the three switches are taken out at version 46 and their rows carried into `switches`, which
        // the test of a file of version 45 in `everything.rs` holds; this file holds no row of them.
        if ["keep_warm", "moving_on", "everything_paused"].contains(&table.as_str()) {
            assert!(rows.is_empty(), "the file holds rows of {table}");
            assert!(!after.contains_key(table), "the migrated file still has {table}");
            continue;
        }
        assert_eq!(after.get(table), Some(rows), "the rows of {table}");
    }
    // What a round, a ping and a fork took is carried whole, and none of it says how many tokens it wrote to the cache:
    // the column a later version added after the tokens not read from the cache holds none. A round says it only
    // where a try kept of it adds up to its own tokens, and none of this file's does.
    let file = Connection::open(&old.path).expect("the database opens");
    let adding_up: i64 = file
        .query_row(
            "SELECT count(*) FROM spent s JOIN measured m ON m.work = s.work AND m.run = s.run AND m.round = s.round \
             WHERE m.input_tokens + m.cache_written_tokens = s.uncached_tokens",
            [],
            |row| row.get(0),
        )
        .expect("the rounds are counted");
    assert_eq!(
        adding_up, 0,
        "no round of the file has a try whose tokens add up to its own"
    );
    assert!(!before["spent"].is_empty(), "the work has rounds that took something");
    // The file has no table of forks yet, which a later version makes empty. A later version also added, after the cost,
    // whether some of it is not known: none of it, as every cost was priced then.
    for (table, unpriced, written) in [("spent", 4, 6), ("pinged", 5, 7), ("forked", 5, 7)] {
        let mut told_apart: Vec<Vec<String>> = (before.get(table).into_iter().flatten())
            .map(|row| {
                let mut row = row.clone();
                row.insert(unpriced, "Integer(0)".to_string());
                row.insert(written, "Null".to_string());
                row
            })
            .collect();
        told_apart.sort();
        assert_eq!(after[table], told_apart, "the rows of {table}");
    }
    // Each pause's row is carried whole, and names no batch: the column a later version added to it holds none.
    assert!(!before["pauses"].is_empty(), "the work was paused");
    let mut in_no_batch: Vec<Vec<String>> = (before["pauses"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            row
        })
        .collect();
    in_no_batch.sort();
    assert_eq!(after["pauses"], in_no_batch);
    // Each item's row is carried whole, and continues nothing: the column a later version added to it holds none.
    assert!(!before["items"].is_empty(), "the work has an item");
    let mut continuing_nothing: Vec<Vec<String>> = (before["items"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            row
        })
        .collect();
    continuing_nothing.sort();
    assert_eq!(after["items"], continuing_nothing);
    // Each try's row is carried whole, what it held as its account its directory, its account none, and its program
    // the one every try ran on before tries recorded their program.
    let mut moved: Vec<Vec<String>> = (before["ran"].iter())
        .map(|row| {
            let mut row = row.clone();
            row.push("Null".to_string());
            row.push("Text(\"claude\")".to_string());
            row
        })
        .collect();
    moved.sort();
    assert_eq!(after["ran"], moved);
    assert_eq!(after.get("accounts"), Some(&Vec::new()));
    assert_eq!(
        columns(&old.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(work)));
    assert_eq!(store.accounts(), Ok(Vec::new()));
}

// An account taken before the engine could take one was the owner's, and no reset of a limit it left was said; the
// engine may not move to another account until it is switched on.
#[test]
fn a_file_of_version_24_is_migrated_keeping_its_accounts_as_the_owners_with_no_reset_and_moving_on_off() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        store::migrate(&file, 1, 24).expect("the migrations run");
        assert_eq!(versions(&db.path), [24]);
        for (name, what, time) in [("work", "Added", 1), ("home", "Added", 2), ("home", "Taken", 3)] {
            file.execute(
                "INSERT INTO accounts (name, what, time) VALUES (?1, ?2, ?3)",
                rusqlite::params![name, what, time],
            )
            .expect("an account is kept");
        }
    }
    let new = Db::new();
    new.open();
    let store = db.open();
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
    let records = store.accounts().expect("the accounts are read");
    assert_eq!(records.len(), 3);
    assert!(
        records
            .iter()
            .all(|r| r.taker == store::AccountTaker::Owner && r.left_resets.is_none()),
        "{records:?}"
    );
    assert_eq!(store.moving_on(), Ok(false));
    assert_eq!(
        columns(&db.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
}

#[test]
fn a_file_of_every_earlier_version_is_brought_to_this_one_as_it_is_opened() {
    let new = Db::new();
    new.open();
    for version in 1..SCHEMA_VERSION {
        let old = Db::new();
        {
            let file = Connection::open(&old.path).expect("the database opens");
            file.execute_batch(SCHEMA_1).expect("the first schema is made");
            file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
                .expect("its version is written");
            store::migrate(&file, 1, version).expect("the migrations run");
            assert_eq!(versions(&old.path), [version]);
        }
        old.open();
        assert_eq!(versions(&old.path), [SCHEMA_VERSION], "from version {version}");
        assert_eq!(columns(&old.path), columns(&new.path), "from version {version}");
        // The migrated file keeps the records of the copies like a new one.
        let backups = store::Backups::open(&old.path).expect("the records of the copies open");
        backups.taken("store-1.sqlite.gz", Time(1)).expect("a copy is recorded");
        assert_eq!(
            backups.records().expect("the records").copies.len(),
            1,
            "from version {version}"
        );
        // And it has no observation, as a new one has none.
        assert_eq!(
            super::observations::kept(&old.path),
            Vec::<store::Observation>::new(),
            "from version {version}"
        );
    }
}

#[test]
fn an_item_kept_before_items_had_levels_is_opened_at_none() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        store::migrate(&file, 1, 2).expect("the file is brought to version 2");
        file.execute("INSERT INTO items (title, added) VALUES ('kept before', 5)", [])
            .expect("an item is kept");
    }
    let mut store = db.open();
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
    let items = store.items().expect("the items are read");
    assert_eq!(items.len(), 1);
    assert_eq!(
        (items[0].title.as_str(), items[0].level.as_deref()),
        ("kept before", None)
    );
    // An item added now has its level.
    store
        .add(&first("added now", "1", &[]), "judged", Time(START), &Work::default())
        .expect("the item is added");
    assert_eq!(store.items().unwrap()[1].level.as_deref(), Some("1"));
}

// An item kept before items had projects belonged to the installation's one project, which had no name: it is opened
// with none, and an item added beside it has the project it is added to.
#[test]
fn an_item_kept_before_items_had_projects_is_opened_with_none() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        store::migrate(&file, 1, 11).expect("the migrations run");
        assert_eq!(versions(&db.path), [11]);
        file.execute(
            "INSERT INTO items (title, added, level) VALUES ('kept before', 5, '2')",
            [],
        )
        .expect("an item is kept");
    }
    let mut store = db.open();
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
    store
        .add(
            &store::First {
                project: Some("two".to_string()),
                ..first("added now", "1", &[ItemNumber(1)])
            },
            "judged",
            Time(START),
            &Work::default(),
        )
        .expect("the item is added, depending on the one kept before");
    let items = store.items().expect("the items are read");
    assert_eq!(items[0].project, None);
    assert_eq!(items[1].project.as_deref(), Some("two"));
    assert_eq!(items[1].first.project.as_deref(), Some("two"));
    assert_eq!(items[1].depends_on, [ItemNumber(1)]);
}

// An item kept before items could continue a branch or a pull request continues nothing: it is opened with none, and
// an item added beside it keeps what it continues.
#[test]
fn an_item_kept_before_items_could_continue_anything_is_opened_continuing_nothing() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        store::migrate(&file, 1, 22).expect("the migrations run");
        assert_eq!(versions(&db.path), [22]);
        file.execute(
            "INSERT INTO items (title, added, level, project) VALUES ('kept before', 5, '2', 'one')",
            [],
        )
        .expect("an item is kept");
    }
    let mut store = db.open();
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
    store
        .add(
            &store::First {
                continues: Some(store::Continues::Pull(226)),
                ..first("added now", "1", &[ItemNumber(1)])
            },
            "judged",
            Time(START),
            &Work::default(),
        )
        .expect("the item is added");
    let items = store.items().expect("the items are read");
    assert_eq!(items[0].continues, None);
    assert_eq!(items[0].first.continues, None);
    assert_eq!(items[1].continues, Some(store::Continues::Pull(226)));
}

#[test]
fn a_migration_that_fails_leaves_the_file_as_it_was() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("the database opens");
    // A file of version 1 whose table of pauses is not the one the migration remakes.
    file.execute_batch(
        "CREATE TABLE schema_version (version INTEGER PRIMARY KEY); INSERT INTO schema_version VALUES (1); \
         CREATE TABLE pauses (x INTEGER);",
    )
    .expect("the database is made");
    drop(file);
    let before = dump(&db.path);
    assert!(matches!(Store::open(&db.path), Err(Fault::Database(_))));
    assert_eq!(dump(&db.path), before);
    // The copy taken before it holds the file as it was too.
    let copies = before_migration::copies(&before_migration::dir(&db.path)).expect("the copies are listed");
    assert_eq!(copies.len(), 1);
    assert_eq!(dump(&copies[0]), before);
}

/// A file made with the first version of the schema, which holds one item.
fn made_with_the_first_version(path: &Path) {
    let file = Connection::open(path).expect("the database opens");
    file.execute_batch(SCHEMA_1).expect("the first schema is made");
    file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
        .expect("its version is written");
    file.execute("INSERT INTO items (number, title, added) VALUES (1, 'kept', 1)", [])
        .expect("an item is kept");
}

/// The names of these files.
fn names(files: &[PathBuf]) -> Vec<String> {
    (files.iter())
        .map(|f| f.file_name().expect("a file's name").to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_file_of_an_earlier_version_is_copied_whole_before_it_is_migrated() {
    let db = Db::new();
    made_with_the_first_version(&db.path);
    let before = dump(&db.path);
    let dir = before_migration::dir(&db.path);
    assert!(
        before_migration::copies(&dir)
            .expect("the copies are listed")
            .is_empty()
    );
    db.open();
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
    // The copy is the file as it stood, at the version it had, and its name says that version.
    let copies = before_migration::copies(&dir).expect("the copies are listed");
    assert_eq!(names(&copies), ["before-migration-000001-v1.sqlite"]);
    assert_eq!(dump(&copies[0]), before);
    assert_eq!(versions(&copies[0]), [1]);
    // Opened again, at this version, it is not copied again.
    db.open();
    assert_eq!(before_migration::copies(&dir).expect("the copies are listed").len(), 1);
}

#[test]
fn the_newest_copies_taken_before_a_migration_are_kept_and_no_other_file_is_removed() {
    let db = Db::new();
    made_with_the_first_version(&db.path);
    let dir = before_migration::dir(&db.path);
    std::fs::create_dir_all(&dir).expect("the directory of the copies is made");
    // Copies of earlier migrations, two more than are kept, and a daily copy, which is not one of them.
    let earlier = before_migration::KEEP as u64 + 2;
    for n in 1..=earlier {
        std::fs::write(dir.join(format!("before-migration-{n:06}-v1.sqlite")), b"").expect("a copy is put there");
    }
    let daily = dir.join("store-0000000000001.sqlite.gz");
    std::fs::write(&daily, b"").expect("a daily copy is put there");
    db.open();
    // The new copy is numbered after the last, and the oldest go until the newest are left.
    let kept = names(&before_migration::copies(&dir).expect("the copies are listed"));
    let oldest = earlier + 2 - before_migration::KEEP as u64;
    let expected: Vec<String> = (oldest..=earlier + 1)
        .map(|n| format!("before-migration-{n:06}-v1.sqlite"))
        .collect();
    assert_eq!(kept.len(), before_migration::KEEP);
    assert_eq!(kept, expected);
    assert!(daily.exists());
}

// The copies taken before a migration are numbered and pruned from the list of the directory, which a directory that
// cannot be listed gives wrongly as none: it is a fault naming the directory, and a path that is no directory is one.
// Fails where such a directory is taken as holding no copy.
#[test]
fn a_directory_of_copies_that_cannot_be_listed_is_a_fault_naming_it_and_not_a_directory_of_none() {
    let db = Db::new();
    let not_a_directory = db.path.with_file_name("a-file-where-the-copies-should-be");
    std::fs::write(&not_a_directory, b"").expect("a file is put there");
    match before_migration::copies(&not_a_directory) {
        Err(store::Fault::Database(why)) => assert!(
            why.starts_with("the copy before the migration, ") && why.contains("a-file-where-the-copies-should-be"),
            "{why}"
        ),
        other => panic!("not a fault of the database: {other:?}"),
    }
    let missing = db.path.with_file_name("no-such-directory");
    assert_eq!(before_migration::copies(&missing), Ok(Vec::new()));
}
