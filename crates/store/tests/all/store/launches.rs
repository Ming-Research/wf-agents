//! What the store keeps of the launches of the engine: each launch with its program, the text of the settings it read
//! and the versions of its flows, how it ended where it said so, and the launch that took each thing that happened to a
//! work, across an opening and across the migration that brought the tables.

use std::collections::BTreeMap;

use store::{EndHow, KeptFlow, LaunchEnd, LaunchRecord};
use work::LaunchId;

use super::opening::{all_migrations, done, first_schema_in, migrate_before};
use super::*;

/// A launch at this time, with this settings text, of the flows named by name and version.
fn launch(at: u64, settings: Option<&str>, flows: &[(&str, &str)]) -> LaunchRecord {
    LaunchRecord {
        at: Time(START + at),
        program: format!("0.1.0 ({at:040x})"),
        settings: settings.map(str::to_string),
        flows: (flows.iter())
            .map(|(name, version)| (name.to_string(), version.to_string()))
            .collect(),
    }
}

/// A version of a flow the store keeps, which a launch may name.
fn flow_version(store: &mut Store, name: &str, version: &str) {
    store
        .keep_flow(&KeptFlow {
            version: version.to_string(),
            name: name.to_string(),
            files: BTreeMap::new(),
            outline: "{}".to_string(),
        })
        .expect("the version is kept");
}

/// The rows of a query of the file, each as the text of its values.
fn rows(path: &Path, sql: &str) -> Vec<Vec<String>> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db.prepare(sql).expect("the query is made");
    let columns = query.column_count();
    let read = query.query_map([], |row| {
        (0..columns)
            .map(|i| row.get::<_, Value>(i).map(|v| format!("{v:?}")))
            .collect::<Result<Vec<_>, _>>()
    });
    read.expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

// Each launch is numbered from one in the order kept, with its program and the digest of its settings text, and its
// flows' versions; a text read by two launches is kept once, and a launch that read none (a script) names none.
// Well under a second alone, a store on disk; no other test reads these tables.
#[test]
fn each_launch_is_kept_with_its_program_its_settings_text_once_and_its_flow_versions() {
    let db = Db::new();
    let mut store = db.open();
    flow_version(&mut store, "engineer", "e1");
    flow_version(&mut store, "deliver", "d1");
    let text = "[projects.wf]\nslots = 6\n";
    let first = launch(1, Some(text), &[("engineer", "e1"), ("deliver", "d1")]);
    assert_eq!(store.keep_launch(&first), Ok(LaunchId(1)));
    assert_eq!(
        store.keep_launch(&launch(2, Some(text), &[("deliver", "d1")])),
        Ok(LaunchId(2))
    );
    let changed = "[projects.wf]\nslots = 16\n";
    assert_eq!(store.keep_launch(&launch(3, Some(changed), &[])), Ok(LaunchId(3)));
    assert_eq!(store.keep_launch(&launch(4, None, &[])), Ok(LaunchId(4)));
    drop(store);
    let digest = |text: &str| format!("Text(\"{}\")", work::digest(text));
    assert_eq!(
        rows(&db.path, "SELECT n, time, program, settings FROM launches ORDER BY n"),
        [
            vec![
                "Integer(1)".to_string(),
                format!("Integer({})", START + 1),
                format!("Text(\"{}\")", first.program),
                digest(text)
            ],
            vec![
                "Integer(2)".to_string(),
                format!("Integer({})", START + 2),
                format!("Text(\"{}\")", launch(2, None, &[]).program),
                digest(text)
            ],
            vec![
                "Integer(3)".to_string(),
                format!("Integer({})", START + 3),
                format!("Text(\"{}\")", launch(3, None, &[]).program),
                digest(changed)
            ],
            vec![
                "Integer(4)".to_string(),
                format!("Integer({})", START + 4),
                format!("Text(\"{}\")", launch(4, None, &[]).program),
                "Null".to_string()
            ],
        ]
    );
    let mut texts = rows(&db.path, "SELECT digest, text FROM settings_texts");
    texts.sort();
    let mut wanted = vec![
        vec![digest(text), format!("Text({text:?})")],
        vec![digest(changed), format!("Text({changed:?})")],
    ];
    wanted.sort();
    assert_eq!(texts, wanted, "each text once, whole");
    assert_eq!(
        rows(
            &db.path,
            "SELECT launch, name, version FROM launch_flows ORDER BY launch, name"
        ),
        [
            ["Integer(1)", "Text(\"deliver\")", "Text(\"d1\")"],
            ["Integer(1)", "Text(\"engineer\")", "Text(\"e1\")"],
            ["Integer(2)", "Text(\"deliver\")", "Text(\"d1\")"],
        ]
        .map(|row| row.map(str::to_string).to_vec())
    );
}

// A launch names only a version of a flow the store keeps, and a launch that fails to be kept leaves none of it: its
// settings text is not kept alone. Fails where the rows are written outside one transaction or the foreign keys are off.
#[test]
fn a_launch_naming_a_flow_version_not_kept_is_refused_and_leaves_nothing() {
    let db = Db::new();
    let mut store = db.open();
    let refused = store.keep_launch(&launch(1, Some("slots = 1\n"), &[("engineer", "not kept")]));
    assert!(refused.is_err(), "{refused:?}");
    drop(store);
    for table in ["launches", "launch_flows", "settings_texts"] {
        assert_eq!(
            rows(&db.path, &format!("SELECT * FROM {table}")),
            Vec::<Vec<String>>::new(),
            "{table}"
        );
    }
}

// An end the table refuses is an error, not a row left out: only one kept already is let be. The table is remade with a
// narrower check, which stands for any constraint a row can break. Fails where the write is skipped and reports success.
#[test]
fn an_end_of_a_launch_the_table_refuses_is_an_error() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.keep_launch(&launch(1, None, &[])), Ok(LaunchId(1)));
    {
        let file = rusqlite::Connection::open(&db.path).expect("the database opens");
        file.execute_batch(
            "DROP TABLE launch_ends; CREATE TABLE launch_ends (launch INTEGER PRIMARY KEY, time INTEGER NOT NULL, \
             how TEXT NOT NULL CHECK (how IN ('Stopped')), why TEXT NOT NULL);",
        )
        .expect("the table is remade");
    }
    let refused = store.keep_launch_end(&LaunchEnd {
        launch: LaunchId(1),
        at: Time(START + 10),
        how: EndHow::Signal,
        why: "the program was sent TERM".to_string(),
    });
    assert!(refused.is_err(), "{refused:?}");
}

// How a launch ended is kept once: the first end told is the one it has, and an end of a launch not kept is refused.
// Fails where a second end replaces the first or a row is written for no launch.
#[test]
fn the_end_of_a_launch_is_kept_once_and_only_for_a_launch_kept() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.keep_launch(&launch(1, None, &[])), Ok(LaunchId(1)));
    let end = |how, why: &str, at| LaunchEnd {
        launch: LaunchId(1),
        at: Time(START + at),
        how,
        why: why.to_string(),
    };
    store
        .keep_launch_end(&end(EndHow::Signal, "the program was sent TERM", 10))
        .expect("it is kept");
    store
        .keep_launch_end(&end(EndHow::Fault, "later", 20))
        .expect("a second is let be");
    let unknown = LaunchEnd {
        launch: LaunchId(2),
        ..end(EndHow::Stopped, "no launch", 30)
    };
    assert!(store.keep_launch_end(&unknown).is_err());
    drop(store);
    assert_eq!(
        rows(&db.path, "SELECT launch, time, how, why FROM launch_ends"),
        [[
            "Integer(1)".to_string(),
            format!("Integer({})", START + 10),
            "Text(\"Signal\")".to_string(),
            "Text(\"the program was sent TERM\")".to_string()
        ]]
    );
}

// What happens to a work is kept with the launch that took it, and loads back with it; what was taken before any launch
// is kept says none. Fails where the column is not written or not read.
#[test]
fn a_moment_keeps_the_launch_that_took_it_and_loads_back_with_it() {
    let mut d = Driver::saved();
    d.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    let id = {
        let saving = d.saving.as_mut().expect("the work is saved");
        saving
            .store
            .keep_launch(&launch(5, None, &[]))
            .expect("the launch is kept")
    };
    d.launch = Some(id);
    d.on(Event::Resumed);
    let moments = &d.work.moments;
    let [.., before, last] = moments.as_slice() else {
        panic!("the work has moments: {moments:?}");
    };
    assert_eq!(before.launch, None);
    assert_eq!(last.launch, Some(id));
    // The launch that took an entry is read by its place, as its time is.
    assert_eq!(d.work.launch_of(before.from), None);
    assert_eq!(d.work.launch_of(last.from), Some(id));
}

// A file made before launches were kept is brought to the schema with the tables empty and the moments' launch and
// application columns there: a moment kept before says no launch and no application of the settings. Fails where the
// migration lacks a table or a column.
#[test]
fn a_file_made_before_launches_were_kept_gets_the_tables_and_the_moments_column() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        first_schema_in(&file);
        migrate_before(&file, "202612040000");
        let has: bool = file
            .query_row(
                "SELECT count(*) > 0 FROM sqlite_master WHERE name = 'launches'",
                [],
                |row| row.get(0),
            )
            .expect("the tables are listed");
        assert!(!has, "the table is not there before its version");
    }
    let mut store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    for table in ["launches", "launch_flows", "launch_ends", "settings_texts"] {
        assert_eq!(
            rows(&db.path, &format!("SELECT * FROM {table}")),
            Vec::<Vec<String>>::new(),
            "{table}"
        );
    }
    let columns = rows(&db.path, "SELECT name FROM pragma_table_info('moments') ORDER BY cid");
    assert_eq!(
        columns.last_chunk::<2>(),
        Some(&[
            vec!["Text(\"launch\")".to_string()],
            vec!["Text(\"applied\")".to_string()]
        ]),
        "{columns:?}"
    );
    assert_eq!(store.keep_launch(&launch(1, None, &[])), Ok(LaunchId(1)));
}

// The digest a settings text is kept by is the SHA-1 of its bytes in hexadecimal, as `shasum -a 1` gives it (FIPS 180-4;
// the vectors are the empty text, an ASCII line and a line of UTF-8 that holds a path), so that the owner can find the
// text of a launch from the file's own bytes. Fails where the digest is of another hash, of something else than the
// bytes, or the empty text is taken for none.
#[test]
fn a_settings_text_is_kept_by_the_sha1_of_its_bytes() {
    let db = Db::new();
    let mut store = db.open();
    let texts = [
        ("", "da39a3ee5e6b4b0d3255bfef95601890afd80709"),
        ("slots = 1\n", "08da9ea1c9c4897e8a6a7334869c3d11c9a04497"),
        (
            "path = \"/Users/甲/密钥.pem\"\n",
            "23f090d2bb5cea638b2fa1402f2a277ecf66419c",
        ),
    ];
    for (n, (text, _)) in texts.iter().enumerate() {
        assert_eq!(
            store.keep_launch(&launch(n as u64 + 1, Some(*text), &[])),
            Ok(LaunchId(n as u64 + 1))
        );
    }
    drop(store);
    for (n, (text, digest)) in texts.iter().enumerate() {
        assert_eq!(
            rows(&db.path, &format!("SELECT settings FROM launches WHERE n = {}", n + 1)),
            [[format!("Text({digest:?})")]],
            "{text:?}"
        );
        assert_eq!(
            rows(
                &db.path,
                &format!("SELECT text FROM settings_texts WHERE digest = '{digest}'")
            ),
            [[format!("Text({text:?})")]],
            "{text:?}"
        );
    }
}

// A moment names a launch the store holds: a work whose moment names a launch that a row of `launches` has is kept, and
// one whose moment names a launch no row has is refused for the reference, and the work loads back as it was last saved.
// Fails where the column's reference is not enforced, so that the store keeps a moment of a launch it cannot say anything
// of; where the launch the store holds is refused (so that the refusal is not for the reference); or where the refused
// save leaves part of itself.
#[test]
fn a_moment_naming_a_launch_the_store_does_not_hold_is_refused_and_the_work_stays_as_it_was() {
    let mut d = Driver::saved();
    let held = d
        .saving
        .as_mut()
        .expect("the work is saved")
        .store
        .keep_launch(&launch(1, None, &[]));
    assert_eq!(held, Ok(LaunchId(1)));
    // A launch the store holds: the moment is kept, and the work loads back as it is.
    d.launch = Some(LaunchId(1));
    d.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    let before = d.work.clone();
    // A launch the store does not hold.
    d.launch = Some(LaunchId(99));
    d.take(Event::Resumed);
    let saving = d.saving.as_mut().expect("the work is saved");
    let refused = saving.store.save(saving.work, &d.work);
    assert!(
        matches!(&refused, Err(store::Fault::Database(why)) if why.contains("FOREIGN KEY constraint failed")),
        "the store kept a moment of launch 99, or refused it for another reason: {refused:?}"
    );
    let loaded = saving.db.open().load(saving.work).expect("the work loads");
    assert_eq!(loaded, before);
}
