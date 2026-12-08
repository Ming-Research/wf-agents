//! The readings of a project's declaration the engine keeps: each launch's first reading of a project, the later ones that
//! differ, the text once for each digest, and the observation that says an unusable declaration once where the same launch
//! reads it again and not at all where another launch reads it as it starts.

use store::{DeclarationReading, LaunchRecord, NewObservation};
use work::LaunchId;

use super::*;

/// A launch of the engine, at this time.
fn launched(store: &mut Store, at: u64) -> LaunchId {
    store
        .keep_launch(&LaunchRecord {
            at: Time(at),
            program: format!("0.1.0 ({at:040x})"),
            settings: None,
            flows: Vec::new(),
        })
        .expect("the launch is kept")
}

/// A reading of the project `one` at this commit with this text; unusable for this reason where one is given.
fn reading(commit: &str, text: Option<&str>, unusable: Option<&str>, start: bool) -> DeclarationReading {
    DeclarationReading {
        project: "one".to_string(),
        commit: commit.to_string(),
        text: text.map(str::to_string),
        unusable: unusable.map(str::to_string),
        start,
    }
}

/// The observation the engine adds for a declaration it cannot use.
fn saying() -> NewObservation {
    NewObservation {
        text: "A declaration cannot be used.".to_string(),
        title: Some("The declaration of one cannot be used".to_string()),
        tags: Vec::new(),
        project: "engine".to_string(),
        reported_by: "one".to_string(),
        engine_work: None,
    }
}

/// What the store holds of the readings of the project `one`: the commit, the launch, whether the text was usable and the
/// observation that said it, each reading's.
fn held(store: &Store) -> Vec<(String, u64, bool, Option<u64>)> {
    (store
        .declaration_readings("one")
        .expect("the readings are read")
        .into_iter())
    .map(|row| (row.commit, row.launch.0, row.unusable.is_none(), row.observation))
    .collect()
}

// A launch keeps its first reading of a project whatever the reading before it was, and its later readings only where
// their text or their being usable differs from its own last; the text is kept once, however many readings hold it. Time:
// a few milliseconds.
#[test]
fn a_launch_keeps_its_first_reading_and_the_later_ones_that_differ_and_the_text_once() {
    let db = Db::new();
    let mut store = db.open();
    let first = launched(&mut store, 1);
    let a = Some("tree = \"design/\"\n");
    let b = Some("tree = \"docs/\"\n");
    assert_eq!(
        store.keep_declaration_reading(&reading("c1", a, None, true), first, Time(2), Some(&saying())),
        Ok(None)
    );
    // The same text and verdict is not kept again, whatever commit it was read at.
    assert_eq!(
        store.keep_declaration_reading(&reading("c2", a, None, false), first, Time(3), Some(&saying())),
        Ok(None)
    );
    assert_eq!(held(&store).len(), 1);
    // Another text is kept; and a return to the first text, since it differs from the last, is kept too.
    store
        .keep_declaration_reading(&reading("c3", b, None, false), first, Time(4), Some(&saying()))
        .unwrap();
    store
        .keep_declaration_reading(&reading("c4", a, None, false), first, Time(5), Some(&saying()))
        .unwrap();
    assert_eq!(
        held(&store).iter().map(|row| row.0.as_str()).collect::<Vec<_>>(),
        ["c1", "c3", "c4"]
    );
    // A second launch keeps its first reading of the project even where it says what the first launch's last did.
    let second = launched(&mut store, 6);
    store
        .keep_declaration_reading(&reading("c4", a, None, true), second, Time(7), Some(&saying()))
        .unwrap();
    assert_eq!(
        held(&store).last().map(|row| (row.0.as_str(), row.1)),
        Some(("c4", second.0))
    );
    // The text is kept once for each text, and each row reads it back.
    let rows = store.declaration_readings("one").unwrap();
    assert_eq!(rows.iter().filter(|row| row.text.as_deref() == a).count(), 3);
    let db = Connection::open(&db.path).expect("the database opens");
    let texts: i64 = db
        .query_row("SELECT count(*) FROM declaration_texts", [], |row| row.get(0))
        .unwrap();
    assert_eq!(texts, 2);
}

// A declaration the engine cannot use is said in one observation, in the transaction that keeps its reading, only where
// the reading is made after the start; the same text read again by the same launch is not kept and says nothing again;
// another launch reads it as it starts, which is kept and says nothing, the project being held and shown so; and the
// same text read after the start by a launch that went on with a usable one is a new reading, and is said.
#[test]
fn an_unusable_declaration_read_after_the_start_is_said_once_and_its_start_reading_says_none() {
    let db = Db::new();
    let mut store = db.open();
    let first = launched(&mut store, 1);
    let good = Some("tree = \"design/\"\n");
    let broken = Some("tree = \"design/\"\n[nonsense]\n");
    store
        .keep_declaration_reading(&reading("c1", good, None, true), first, Time(2), Some(&saying()))
        .unwrap();
    let said = store
        .keep_declaration_reading(
            &reading("c2", broken, Some("nonsense is unknown"), false),
            first,
            Time(3),
            Some(&saying()),
        )
        .unwrap();
    assert_eq!(said, Some(1));
    assert_eq!(
        store.engine_observations().expect("read").len(),
        1,
        "the engine's own observation"
    );
    // The same text and reason on another commit of the same launch adds no row.
    assert_eq!(
        store.keep_declaration_reading(
            &reading("c3", broken, Some("nonsense is unknown"), false),
            first,
            Time(4),
            Some(&saying())
        ),
        Ok(None)
    );
    // Another launch reads it as it starts: a row, no observation. Read again after the start, still none.
    let second = launched(&mut store, 5);
    let start = store
        .keep_declaration_reading(
            &reading("c3", broken, Some("nonsense is unknown"), true),
            second,
            Time(6),
            Some(&saying()),
        )
        .unwrap();
    assert_eq!(start, None);
    assert_eq!(
        store.keep_declaration_reading(&reading("c4", good, None, false), second, Time(7), Some(&saying())),
        Ok(None)
    );
    let again = store
        .keep_declaration_reading(
            &reading("c5", broken, Some("nonsense is unknown"), false),
            second,
            Time(8),
            Some(&saying()),
        )
        .unwrap();
    assert_eq!(
        again,
        Some(2),
        "the launch went on with a usable one and then read this one: a new reading, said"
    );
    // A launch of a newer program that judges the same text for another reason says it as well.
    let third = launched(&mut store, 10);
    store
        .keep_declaration_reading(&reading("c1", good, None, true), third, Time(11), Some(&saying()))
        .unwrap();
    let other = store
        .keep_declaration_reading(
            &reading("c6", broken, Some("another reason"), false),
            third,
            Time(12),
            Some(&saying()),
        )
        .unwrap();
    assert_eq!(other, Some(3));
    assert_eq!(store.engine_observations().expect("read").len(), 3);
    // Each launch's rows say what it read, in order, and whether the engine could use it.
    let of_second: Vec<(String, bool)> = held(&store)
        .into_iter()
        .filter(|row| row.1 == second.0)
        .map(|row| (row.0, row.2))
        .collect();
    assert_eq!(
        of_second,
        [
            ("c3".to_string(), false),
            ("c4".to_string(), true),
            ("c5".to_string(), false)
        ]
    );
}

// A reading of no file, which main did not hold, is kept with no text and the reason, and is the engine's observation
// where it comes after the start.
#[test]
fn a_reading_with_no_text_is_kept_with_its_reason() {
    let db = Db::new();
    let mut store = db.open();
    let launch = launched(&mut store, 1);
    store
        .keep_declaration_reading(
            &reading("c1", Some("a = 1\n"), None, true),
            launch,
            Time(2),
            Some(&saying()),
        )
        .unwrap();
    let said = store
        .keep_declaration_reading(
            &reading("c2", None, Some("it is not there"), false),
            launch,
            Time(3),
            Some(&saying()),
        )
        .unwrap();
    assert_eq!(said, Some(1));
    let rows = store.declaration_readings("one").unwrap();
    assert_eq!(rows[1].text, None);
    assert_eq!(rows[1].unusable.as_deref(), Some("it is not there"));
}

// An unusable reading after the start is kept with the observation that says it, and one given none is refused, so that
// no unusable declaration is kept that nothing said; a usable reading and the start's own, which holds the project
// instead, need none.
#[test]
fn an_unusable_reading_after_the_start_is_refused_where_it_is_given_no_observation_to_say_it() {
    let db = Db::new();
    let mut store = db.open();
    let first = launched(&mut store, 1);
    let usable = |commit, text, start| reading(commit, Some(text), None, start);
    assert_eq!(
        store.keep_declaration_reading(&usable("c1", "a = 1\n", true), first, Time(2), None),
        Ok(None)
    );
    assert_eq!(
        store.keep_declaration_reading(&usable("c2", "b = 1\n", false), first, Time(3), None),
        Ok(None)
    );
    let second = launched(&mut store, 4);
    let held_at_start = reading("c3", Some("c = 1\n"), Some("no c"), true);
    assert_eq!(
        store.keep_declaration_reading(&held_at_start, second, Time(5), None),
        Ok(None)
    );
    let refused = store
        .keep_declaration_reading(
            &reading("c4", Some("d = 1\n"), Some("no d"), false),
            second,
            Time(6),
            None,
        )
        .unwrap_err();
    assert!(
        matches!(&refused, store::Fault::Value { table: "declaration_readings", message } if message.contains("c4")),
        "{refused:?}"
    );
    assert_eq!(
        held(&store).into_iter().map(|(commit, ..)| commit).collect::<Vec<_>>(),
        ["c1", "c2", "c3"],
        "nothing of the refused reading is kept"
    );
}
