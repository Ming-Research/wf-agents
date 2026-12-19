//! Who did each thing a person did to an item or its work, kept with it: for a work, by the moment the thing happened
//! in; for an item, with each change made to it. What was kept before who did it was kept is read as not known, and the
//! migration that adds it changes no row.

use rusqlite::params;
use store::{ItemChange, ItemNumber};
use work::{Acted, Actor};

use super::opening::{done, done_before, migrate_before};
use super::*;

/// The actor of a session, as the command line names it.
fn session(name: &str) -> Actor {
    Actor::Session(name.to_string())
}

// What a person did to a work is read back with who did it and the reason of a text; what the engine did, and the
// moments of what no one is kept for, read with none; and an act kept is never changed by a later save. Fails where an
// act is read back with another maker or none, where the engine's pause reads as a person's, or where a saved act is
// overwritten.
#[test]
fn what_a_person_did_to_a_work_is_read_back_with_who_did_it_and_what_the_engine_did_has_none() {
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    let mut d = Driver::new();
    let person = Event::Paused {
        by: Pauser::Person,
        why: Some("Wait for the review.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    d.take(person);
    let paused = d.work.moments.last().expect("the pause has a moment").from;
    d.take(Event::Wrote {
        block: "request".into(),
        by: Outsider::Person,
        content: "Greet the user.".to_string(),
        matters: true,
        value: None,
    });
    let wrote = d.work.moments.last().expect("the write has a moment").from;
    d.take(Event::Paused {
        by: Pauser::Engine,
        why: Some("A round failed.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    let engine = d.work.moments.last().expect("the engine's pause has a moment").from;
    d.take(Event::Resumed);
    let resumed = d.work.moments.last().expect("the let-on has a moment").from;
    d.work.acted.insert(paused, Acted::by(session("assistant")));
    d.work.acted.insert(
        wrote,
        Acted {
            by: session("architect"),
            why: Some("The request left out the language.".to_string()),
        },
    );
    store.save(work, &d.work).expect("the work is saved");

    let loaded = db.open().load(work).expect("the work loads");
    assert_eq!(loaded, d.work);
    let at = |place: Seq| loaded.acted_for(place).cloned();
    assert_eq!(at(paused), Some(Acted::by(session("assistant"))));
    assert_eq!(
        at(wrote),
        Some(Acted {
            by: session("architect"),
            why: Some("The request left out the language.".to_string()),
        })
    );
    // The let-on of the engine's pause, which no one is kept for, and the engine's pause have no maker.
    assert_eq!(at(resumed), None);
    assert_eq!(at(engine), None);
    let pauser = |place: Seq| {
        loaded
            .records
            .pauses
            .iter()
            .find(|pause| pause.at == place)
            .map(|pause| pause.by)
    };
    assert_eq!(
        (pauser(paused), pauser(engine)),
        (Some(Pauser::Person), Some(Pauser::Engine))
    );

    // A thing kept with its maker is kept so: another maker for the latest is not what the store holds.
    let mut other = d.work.clone();
    other.acted.insert(wrote, Acted::by(Actor::Owner));
    assert!(matches!(
        store.save(work, &other),
        Err(store::Fault::Diverged { table: "acted", .. })
    ));
}

// A pause kept as waiting on the owner, from before the item's hold took the place of such pauses, is read back as
// one, and a pause that does not as none, each with its reason: the work saved is the work loaded. Fails where whether
// a pause waited on the owner is left unkept, which the history of an older work would then lose.
#[test]
fn a_pause_that_waited_on_the_owner_is_read_back_as_one_and_one_that_did_not_as_none() {
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    let mut w = Work::default();
    for (paused, waits_on_owner) in [(true, true), (false, false), (true, false), (false, false)] {
        let at = w.tick();
        w.records.push_pauses(decide::Pause {
            paused,
            at,
            by: Pauser::Person,
            why: paused.then(|| "Release it after the review?".to_string()),
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner,
        });
        w.acted.insert(at, Acted::by(Actor::Owner));
        w.moments.push(work::Moment {
            from: at,
            at: Time(10 * at.0),
            launch: None,
            applied: None,
        });
    }
    store.save(work, &w).expect("the work is saved");

    let loaded = db.open().load(work).expect("the work loads");
    let pauses: Vec<(bool, bool)> = (loaded.records.pauses.iter())
        .map(|pause| (pause.paused, pause.waits_on_owner))
        .collect();
    assert_eq!(pauses, [(true, true), (false, false), (true, false), (false, false)]);
    assert_eq!(loaded, w);
}

// Each change of an item is kept with who made it, one maker for the changes made together, and the item is read with
// it; an item added under others makes them depend on it by the maker of the add; a change with no maker known reads
// with none. Fails where a change reads with another maker or one is made up.
#[test]
fn each_change_of_an_item_is_read_back_with_who_made_it() {
    let mut store = Store::in_memory().expect("the store opens");
    let nothing = Work::default();
    for (title, at) in [("first", 10), ("second", 20)] {
        store
            .add(
                &first(title, "2", &[]),
                "judged",
                Time(at),
                &nothing,
                Dependents::default(),
            )
            .expect("the item is added");
    }
    let architect = session("architect");
    let assistant = session("assistant");
    store
        .change(
            Time(30),
            Some("It needs the first."),
            &[(ItemNumber(2), ItemChange::DependsOn(ItemNumber(1)))],
            &[],
            Some(&architect),
        )
        .expect("the change is kept");
    store
        .change(
            Time(40),
            Some("The owner asked."),
            &[(ItemNumber(2), ItemChange::Title("The second.".into()))],
            &[],
            Some(&Actor::Owner),
        )
        .expect("the change is kept");
    store
        .change(
            Time(50),
            Some("Nobody is kept for it."),
            &[(ItemNumber(1), ItemChange::Tagged("page".into()))],
            &[],
            None,
        )
        .expect("the change is kept");
    store
        .add(
            &first("third", "2", &[]),
            "judged",
            Time(60),
            &nothing,
            Dependents {
                items: &[ItemNumber(1)],
                why: Some("It was added under this item."),
                by: Some(&assistant),
            },
        )
        .expect("the item is added");
    let items = store.items().expect("the items are read");
    let made = |item: usize| -> Vec<(u64, Option<Actor>)> {
        (items[item].changes().iter())
            .map(|change| (change.at.0, change.by.clone()))
            .collect()
    };
    assert_eq!(made(1), [(30, Some(architect)), (40, Some(Actor::Owner))]);
    assert_eq!(made(0), [(50, None), (60, Some(assistant))]);
}

// The migration that keeps who did each thing adds a table and a column and changes no row: what was kept before reads
// as not known, an old pause of `Owner` reads as a person's pause with no one named, and nothing is made up for it.
// Fails where a row of the file changes, an old change reads with a maker, or an old pause reads as the owner's act.
#[test]
fn a_file_before_who_did_each_thing_was_kept_reads_every_old_act_as_not_known_and_is_changed_in_no_row() {
    let db = Db::new();
    let minute = "202612041210";
    let before = {
        let file = Connection::open(&db.path).expect("the database opens");
        super::opening::first_schema_in(&file);
        migrate_before(&file, minute);
        assert_eq!(done(&db.path), done_before(minute));
        file.execute("INSERT INTO items (title, added, level) VALUES ('kept', 5, '1')", [])
            .expect("an item is kept");
        file.execute(
            "INSERT INTO item_changes (item, n, at, change, why) VALUES (1, 1, 6, ?1, 'It was too big.')",
            params![serde_json::to_string(&ItemChange::Title("Kept.".into())).unwrap()],
        )
        .expect("a change is kept");
        file.execute("INSERT INTO works (item, flow, added) VALUES (1, 'judged', 5)", [])
            .expect("its work is kept");
        file.execute("INSERT INTO moments (work, place, time) VALUES (1, 1, 7)", [])
            .expect("the moment of its pause is kept");
        file.execute(
            "INSERT INTO pauses (work, at, paused, pauser, why) VALUES (1, 1, 1, 'Owner', 'Wait.')",
            [],
        )
        .expect("its pause is kept");
        dump(&db.path)
    };
    let store = db.open();
    assert_eq!(done(&db.path), super::opening::all_migrations());
    // Every row that was there is there as it was, and the new table holds none.
    let after = dump(&db.path);
    for (table, rows) in before
        .iter()
        .filter(|(table, rows)| *table != "migrations" && !rows.is_empty())
    {
        // A table that gained a column keeps the columns it had, and the new one holds nothing.
        let kept: Vec<Vec<String>> = (after[table].iter()).map(|row| row[..rows[0].len()].to_vec()).collect();
        assert_eq!(&kept, rows, "the rows of {table} changed");
    }
    assert_eq!(
        after["item_changes"]
            .iter()
            .map(|row| row.last().cloned())
            .collect::<Vec<_>>(),
        [Some("Null".to_string())],
        "an old change holds no maker"
    );
    assert_eq!(after["acted"], Vec::<Vec<String>>::new());
    let items = store.items().expect("the items are read");
    assert_eq!(items[0].changes().len(), 1);
    assert_eq!(items[0].changes()[0].by, None, "an old change names no maker");
    let loaded = store.load(WorkNumber(1)).expect("the work loads");
    assert_eq!(loaded.records.pauses.len(), 1);
    assert_eq!(
        loaded.records.pauses[0].by,
        Pauser::Person,
        "an old `Owner` is a person's pause"
    );
    assert!(
        !loaded.records.pauses[0].waits_on_owner,
        "an old pause waits on no one in the way a pause for the owner does"
    );
    assert_eq!(
        loaded.acted_for(loaded.records.pauses[0].at),
        None,
        "who paused it was not kept"
    );
}
