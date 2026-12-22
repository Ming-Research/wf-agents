//! The items, numbered by the store in the order they are added, each added depending only on items added before it,
//! and each added together with the work done for it and what is kept of that work from its start.

use decide::{Pause, Seq};
use store::{Change, Continues, Fault, First, Item, ItemChange, ItemNumber, Pin, WorkHead};

use super::opening::all_migrations;
use super::*;

fn item(number: u64, title: &str, added: u64, depends_on: &[u64]) -> Item {
    let first = First {
        title: title.to_string(),
        level: Some("2".to_string()),
        project: Some("one".to_string()),
        depends_on: depends_on.iter().map(|n| ItemNumber(*n)).collect(),
        tags: Vec::new(),
        continues: None,
    };
    Item::new(ItemNumber(number), Time(added), first, Vec::new())
}

fn head(number: u64, item: u64, flow: &str, added: u64) -> WorkHead {
    WorkHead {
        number: WorkNumber(number),
        item: ItemNumber(item),
        flow: flow.to_string(),
        added: Time(added),
    }
}

#[test]
fn items_and_their_works_are_numbered_from_one_in_the_order_they_are_added_with_what_they_depend_on() {
    let mut store = Store::in_memory().expect("the store opens");
    let nothing = Work::default();
    assert_eq!(store.items(), Ok(vec![]));
    assert_eq!(store.works(), Ok(vec![]));
    assert_eq!(
        store.add(
            &first("first", "2", &[]),
            "judged",
            Time(10),
            &nothing,
            Dependents::default()
        ),
        Ok((ItemNumber(1), WorkNumber(1)))
    );
    assert_eq!(
        store.add(
            &first("second", "2", &[ItemNumber(1)]),
            "other",
            Time(20),
            &nothing,
            Dependents::default()
        ),
        Ok((ItemNumber(2), WorkNumber(2)))
    );
    // What it depends on is kept in the order of the numbers, each once.
    let on = [ItemNumber(2), ItemNumber(1), ItemNumber(2)];
    assert_eq!(
        store.add(
            &first("third", "2", &on),
            "judged",
            Time(30),
            &nothing,
            Dependents::default()
        ),
        Ok((ItemNumber(3), WorkNumber(3)))
    );
    assert_eq!(
        store.items(),
        Ok(vec![
            item(1, "first", 10, &[]),
            item(2, "second", 20, &[1]),
            item(3, "third", 30, &[1, 2]),
        ])
    );
    assert_eq!(
        store.works(),
        Ok(vec![
            head(1, 1, "judged", 10),
            head(2, 2, "other", 20),
            head(3, 3, "judged", 30),
        ])
    );
}

// The works of a store are read, each with its flow, while a process has the store open and keeps what it wrote in its
// log, and the read changes neither the file nor the log. Fails where the read goes by the file and not the log, or
// where it changes either.
#[test]
fn the_works_of_a_store_a_process_has_open_are_read_with_their_flows_and_the_store_is_left_as_it_was() {
    let db = Db::new();
    let mut store = db.open();
    let nothing = Work::default();
    for (title, flow, at) in [("first", "judged", 10), ("second", "other", 20)] {
        store
            .add(&first(title, "2", &[]), flow, Time(at), &nothing, Dependents::default())
            .expect("the item is added");
    }
    let mut log = db.path.clone().into_os_string();
    log.push("-wal");
    assert!(
        std::fs::metadata(&log).is_ok_and(|log| log.len() > 0),
        "what was kept is in the log, not yet in the file"
    );
    let held = |path: &std::path::Path| std::fs::read(path).expect("the file reads");
    let (file_before, log_before) = (held(&db.path), held(std::path::Path::new(&log)));
    let scratch = tempfile::tempdir().expect("a directory for the copy");
    assert_eq!(
        Store::read_works(&db.path, scratch.path()),
        Ok(vec![head(1, 1, "judged", 10), head(2, 2, "other", 20)])
    );
    assert_eq!(held(&db.path), file_before, "the read changed the file");
    assert_eq!(held(std::path::Path::new(&log)), log_before, "the read changed the log");
    drop(store);
}

#[test]
fn each_item_keeps_the_level_it_was_added_at() {
    let mut store = Store::in_memory().expect("the store opens");
    let nothing = Work::default();
    store
        .add(
            &first("easy", "1", &[]),
            "judged",
            Time(10),
            &nothing,
            Dependents::default(),
        )
        .unwrap();
    store
        .add(
            &first("hard", "3", &[]),
            "judged",
            Time(20),
            &nothing,
            Dependents::default(),
        )
        .unwrap();
    let levels =
        |store: &Store| -> Vec<Option<String>> { store.items().unwrap().into_iter().map(|i| i.level).collect() };
    assert_eq!(levels(&store), [Some("1".to_string()), Some("3".to_string())]);
    // The owner puts an item at another level, and again: the latest holds, and each change is kept.
    let level = |item: u64, level: &str| [(ItemNumber(item), ItemChange::Level(level.into()))];
    store
        .change(Time(30), Some("easier"), &level(1, "2"), &[], None)
        .unwrap();
    store
        .change(Time(40), Some("harder"), &level(1, "3"), &[], None)
        .unwrap();
    assert_eq!(levels(&store), [Some("3".to_string()), Some("3".to_string())]);
    assert_eq!(
        store.change(Time(50), Some("x"), &level(5, "2"), &[], None),
        Err(Fault::NoSuchItem(ItemNumber(5)))
    );
}

#[test]
fn an_item_depending_on_one_the_store_does_not_have_is_refused_and_nothing_is_added() {
    let mut store = Store::in_memory().expect("the store opens");
    let nothing = Work::default();
    store
        .add(
            &first("first", "2", &[]),
            "judged",
            Time(10),
            &nothing,
            Dependents::default(),
        )
        .expect("the item is added");
    // Its own number: the item would depend on itself.
    assert_eq!(
        store.add(
            &first("second", "2", &[ItemNumber(1), ItemNumber(2)]),
            "judged",
            Time(20),
            &nothing,
            Dependents::default()
        ),
        Err(Fault::NoSuchDependency(ItemNumber(2)))
    );
    // A number no item has yet: one added later.
    assert_eq!(
        store.add(
            &first("second", "2", &[ItemNumber(3)]),
            "judged",
            Time(20),
            &nothing,
            Dependents::default()
        ),
        Err(Fault::NoSuchDependency(ItemNumber(3)))
    );
    assert_eq!(store.items(), Ok(vec![item(1, "first", 10, &[])]));
    assert_eq!(store.works(), Ok(vec![head(1, 1, "judged", 10)]));
    // The numbers of the next item and its work are not taken by those refused.
    assert_eq!(
        store.add(
            &first("second", "2", &[]),
            "judged",
            Time(30),
            &nothing,
            Dependents::default()
        ),
        Ok((ItemNumber(2), WorkNumber(2)))
    );
}

#[test]
fn what_is_kept_of_a_work_from_its_start_is_added_with_its_item() {
    let mut started = Driver::new();
    started.wrote("request", Outsider::Person, None);
    let db = Db::new();
    let work = {
        let mut store = db.open();
        let (_, work) = store
            .add(
                &first("the item", "2", &[]),
                "judged",
                Time(START),
                &started.work,
                Dependents::default(),
            )
            .expect("the item is added");
        work
    };
    // A store opened anew on the file holds the work as it was given.
    let mut store = db.open();
    assert_eq!(store.load(work), Ok(started.work.clone()));
    // What was added with the item is where the work begins: saving it again keeps nothing.
    let before = dump(&db.path);
    store.save(work, &started.work).expect("the work is saved");
    assert_eq!(dump(&db.path), before);
}

#[test]
fn an_item_whose_work_cannot_be_kept_is_not_added() {
    let db = Db::new();
    let mut store = db.open();
    let before = dump(&db.path);
    // Two entries at one place, which no table holds.
    let mut wrong = Work::default();
    wrong.records.extend_pauses([
        Pause {
            paused: true,
            at: Seq(1),
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
        Pause {
            paused: false,
            at: Seq(1),
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    ]);
    assert!(matches!(
        store.add(
            &first("the item", "2", &[]),
            "judged",
            Time(START),
            &wrong,
            Dependents::default()
        ),
        Err(Fault::Database(_))
    ));
    // Neither the item nor its work was kept.
    assert_eq!(dump(&db.path), before);
    assert_eq!(store.items(), Ok(vec![]));
    assert_eq!(store.works(), Ok(vec![]));
    // The numbers they would have had are given to the next.
    assert_eq!(
        store.add(
            &first("the item", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default()
        ),
        Ok((ItemNumber(1), WorkNumber(1)))
    );
}

// A number is written as what it numbers wherever the engine writes one in words, by one writer: an item with a `#`, a
// work with a `W`.
#[test]
fn an_item_number_is_written_with_a_hash_and_a_work_number_with_a_w() {
    assert_eq!(ItemNumber(79).to_string(), "#79");
    assert_eq!(WorkNumber(43).to_string(), "W43");
    assert_eq!(format!("{} of {}", WorkNumber(1), ItemNumber(2)), "W1 of #2");
}

// A work's number is read back as it is written, and no other text is one.
#[test]
fn a_work_number_is_read_back_as_it_is_written_and_no_other_text_is_one() {
    for number in [WorkNumber(1), WorkNumber(43), WorkNumber(u64::MAX)] {
        assert_eq!(WorkNumber::from_written(&number.to_string()), Some(number));
    }
    for other in [
        "",
        "W",
        "43",
        "#43",
        "w43",
        "W+43",
        "W-1",
        "W4 3",
        "W43 ",
        "WW43",
        "W18446744073709551616",
    ] {
        assert_eq!(WorkNumber::from_written(other), None, "{other:?}");
    }
}

// An item's number is read back as it is written, and no other text is one.
#[test]
fn an_item_number_is_read_back_as_it_is_written_and_no_other_text_is_one() {
    for number in [ItemNumber(1), ItemNumber(721), ItemNumber(u64::MAX)] {
        assert_eq!(ItemNumber::from_written(&number.to_string()), Some(number));
    }
    for other in [
        "",
        "#",
        "721",
        "W721",
        "#+721",
        "#-1",
        "#7 21",
        "#721 ",
        "##721",
        "#18446744073709551616",
    ] {
        assert_eq!(ItemNumber::from_written(other), None, "{other:?}");
    }
}

#[test]
fn an_item_is_added_continuing_a_branch_or_a_pull_request_and_read_back_with_it_as_it_was_added() {
    let mut store = Store::in_memory().expect("the store opens");
    let nothing = Work::default();
    let continuing = |what: Option<Continues>| First {
        continues: what,
        ..first("item", "2", &[])
    };
    for (at, what) in [
        (10, Some(Continues::Branch("work-226-0a1b2c3d".to_string()))),
        (20, Some(Continues::Pull(252))),
        (30, None),
    ] {
        store
            .add(&continuing(what), "judged", Time(at), &nothing, Dependents::default())
            .expect("the item is added");
    }
    let items = store.items().expect("the items are read");
    let read: Vec<Option<Continues>> = items.iter().map(|i| i.continues.clone()).collect();
    assert_eq!(
        read,
        [
            Some(Continues::Branch("work-226-0a1b2c3d".to_string())),
            Some(Continues::Pull(252)),
            None
        ]
    );
    let added: Vec<Option<Continues>> = items.iter().map(|i| i.first.continues.clone()).collect();
    assert_eq!(added, read);
}

#[test]
fn what_is_kept_of_what_an_item_continues_is_what_it_is_read_from() {
    for what in [
        Continues::Branch("feature/x".to_string()),
        Continues::Branch("a:b".to_string()),
        Continues::Pull(1),
    ] {
        assert_eq!(Continues::from_kept(&what.kept()), Some(what.clone()));
    }
    for kept in ["", "branch", "pull:x", "pull:", "tag:1", "pull:-1"] {
        assert_eq!(Continues::from_kept(kept), None, "{kept:?}");
    }
    assert_eq!(Continues::Branch("old".to_string()).said(), "the branch old");
    assert_eq!(Continues::Pull(226).said(), "pull request 226");
}

// An item added under others comes with their dependency on it: the item, its work and what each of those items depends
// on are kept together, as of the time it was added; the main dependency of each is the one the store gives a new item.
// Fails where an item under another is added and the other does not depend on it, or only one of two does, or what
// they depend on is kept at another time than the item's, or without the reason they were given.
#[test]
fn an_item_added_under_items_is_depended_on_by_them_as_it_is_added() {
    let mut store = Store::in_memory().expect("the store opens");
    let nothing = Work::default();
    store
        .add(
            &first("one", "2", &[]),
            "judged",
            Time(10),
            &nothing,
            Dependents::default(),
        )
        .expect("the first is added");
    store
        .add(
            &first("two", "2", &[]),
            "judged",
            Time(20),
            &nothing,
            Dependents::default(),
        )
        .expect("the second is added");
    let added = store
        .add(
            &first("under", "2", &[]),
            "judged",
            Time(30),
            &nothing,
            Dependents {
                items: &[ItemNumber(1), ItemNumber(2)],
                why: Some("Added under it."),
                by: None,
            },
        )
        .expect("the third is added under both");
    assert_eq!(added, (ItemNumber(3), WorkNumber(3)));
    let items = store.items().expect("the items are read");
    let depends: Vec<(ItemNumber, Vec<ItemNumber>)> = items.iter().map(|i| (i.number, i.depends_on.clone())).collect();
    assert_eq!(
        depends,
        [
            (ItemNumber(1), vec![ItemNumber(3)]),
            (ItemNumber(2), vec![ItemNumber(3)]),
            (ItemNumber(3), vec![])
        ]
    );
    // Each came to depend on it at the time it was added and for the reason given, and the item added has no change of
    // its own.
    for number in [1, 2] {
        let changes: Vec<(Time, ItemChange, Option<String>)> = (items[number - 1].changes().iter())
            .map(|c| (c.at, c.what.clone(), c.why.clone()))
            .collect();
        assert_eq!(
            changes,
            [(
                Time(30),
                ItemChange::DependsOn(ItemNumber(3)),
                Some("Added under it.".to_string())
            )]
        );
    }
    assert!(items[2].changes().is_empty());
    // The main dependency of the new item is the first item that depends on it, as for any dependency made.
    let mains = store.mains().expect("the mains are read");
    assert_eq!(mains.get(&ItemNumber(3)), Some(&ItemNumber(1)));
    // An item added under one the store has none of is refused, and nothing is kept of it.
    assert!(
        store
            .add(
                &first("lost", "2", &[]),
                "judged",
                Time(40),
                &nothing,
                Dependents {
                    items: &[ItemNumber(9)],
                    why: None,
                    by: None
                }
            )
            .is_err()
    );
    assert_eq!(store.items().expect("the items are read").len(), 3);
    assert_eq!(store.works().expect("the works are read").len(), 3);
}

// The account an item's work was pinned to at a time is the latest pin change made by then, a change of anything else
// and a time before the first change saying none. Fails where the pin is the item's latest at any time, or a change of
// another kind ends a pin.
#[test]
fn an_items_pin_at_a_time_is_the_latest_pin_change_made_by_then() {
    let pin = |account: &str| {
        ItemChange::Account(Some(Pin {
            account: account.to_string(),
            program: "claude".to_string(),
        }))
    };
    let change = |at: u64, what: ItemChange| Change {
        at: Time(at),
        what,
        why: None,
        by: None,
    };
    let first = First {
        title: "an item".to_string(),
        level: None,
        project: None,
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    };
    let changes = vec![
        change(10, pin("a")),
        change(15, ItemChange::Title("renamed".to_string())),
        change(20, ItemChange::Account(None)),
        change(30, pin("b")),
    ];
    let item = Item::new(ItemNumber(1), Time(1), first, changes);
    let at = |time: u64| item.pin_at(Time(time));
    assert_eq!(
        [at(5), at(10), at(19), at(20), at(29), at(30), at(99)],
        [None, Some("a"), Some("a"), None, None, Some("b"), Some("b")]
    );
}

const CURRENT_MIGRATION: &str = "202612221200";

/// Items whose dependencies were made and ended after each was added: the third, added on the first, came to depend on
/// the second, then not on the first and then on it again; the fourth no longer depends on the one it was added on; the
/// second came to depend on the fourth, added after it.
fn keep_items_whose_dependencies_changed(store: &mut Store) {
    for (title, on) in [("first", &[][..]), ("second", &[]), ("third", &[1]), ("fourth", &[1])] {
        let on: Vec<ItemNumber> = on.iter().map(|n| ItemNumber(*n)).collect();
        store
            .add(
                &first(title, "2", &on),
                "judged",
                Time(10),
                &Work::default(),
                Dependents::default(),
            )
            .expect("the item is added");
    }
    let changes = [
        (3, ItemChange::DependsOn(ItemNumber(2))),
        (3, ItemChange::NoLongerDependsOn(ItemNumber(1))),
        (3, ItemChange::DependsOn(ItemNumber(1))),
        (4, ItemChange::NoLongerDependsOn(ItemNumber(1))),
        (2, ItemChange::DependsOn(ItemNumber(4))),
    ];
    for (item, change) in changes {
        store
            .change(Time(20), Some("why"), &[(ItemNumber(item), change)], &[], None)
            .expect("the change is kept");
    }
}

/// The pairs a query of the file gives, of the columns `item` and `on_item` of this table or view.
fn pairs(path: &Path, from: &str) -> Vec<(u64, u64)> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare(&format!("SELECT item, on_item FROM {from} ORDER BY item, on_item"))
        .expect("the pairs are queried");
    query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("the pairs are read")
        .collect::<Result<_, _>>()
        .expect("the pairs are read")
}

/// The dependencies each item has now, as the store reads its items, which does not use the view.
fn current(store: &Store) -> Vec<(u64, u64)> {
    let items = store.items().expect("the items are read");
    (items.iter())
        .flat_map(|item| item.depends_on.iter().map(|on| (item.number.0, on.0)))
        .collect()
}

// Reference: the schema's own words (the comment of the view `depends`): it holds the dependencies that hold now. Fails
// where the view leaves out a dependency made after its item was added, keeps one that was ended, or loses one made
// again after it was ended.
#[test]
fn the_view_of_dependencies_gives_what_each_item_depends_on_now() {
    let db = Db::new();
    let mut store = db.open();
    keep_items_whose_dependencies_changed(&mut store);
    assert_eq!(current(&store), [(2, 4), (3, 1), (3, 2)]);
    assert_eq!(pairs(&db.path, "depends"), current(&store));
}

// Reference: the migration's own words (db/migrations/202612221200-name-the-dependencies-that-hold-now.sql): a file
// made before it holds every row of the table under its new name, and opened it gives the current dependencies under
// the old one. Fails where a row is lost or where the view is left out or gives other pairs.
#[test]
fn a_file_before_the_current_dependencies_were_a_view_is_migrated_with_what_it_held() {
    let db = Db::new();
    keep_items_whose_dependencies_changed(&mut db.open());
    let added = pairs(&db.path, "depends_when_added");
    assert_eq!(added, [(3, 1), (4, 1)]);
    let name = (all_migrations().into_iter())
        .find(|name| name.starts_with(CURRENT_MIGRATION))
        .expect("the migration is there");
    Connection::open(&db.path)
        .expect("the database opens")
        .execute_batch(&format!(
            "DROP VIEW depends; ALTER TABLE depends_when_added RENAME TO depends; \
             DELETE FROM migrations WHERE name = '{name}'"
        ))
        .expect("the migration is taken back");
    let store = db.open();
    assert_eq!(pairs(&db.path, "depends_when_added"), added);
    assert_eq!(pairs(&db.path, "depends"), current(&store));
}
