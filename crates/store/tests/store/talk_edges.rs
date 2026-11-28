//! The talk between the owner and the architect at its edges: what the table itself refuses, a file of another version of
//! the schema, what is unanswered against a model that shares no code with the store, and messages said while the
//! engine's own connection writes.

use store::{Fault, ItemNumber, Talks, Unanswered, Who};

use super::*;

/// Says this to the item's talk, which must be kept; the message's number.
fn said(talks: &Talks, item: u64, who: Who, after: u64, text: &str, at: u64) -> u64 {
    talks
        .say(ItemNumber(item), who, after, text, Time(at))
        .expect("the talk is written")
        .expect("the message is kept")
}

// Reference: the table's definition in db/schema.sql, which is the specification of what a file may hold: a message is
// of the owner or the architect and of no one else, a number is used once in an item, and a message is of an item that
// there is. Fails where the file takes a message of another side, a repeated number, or a message of an item there is
// none of (with foreign keys on, as the store's connections have them).
#[test]
fn the_table_of_the_talk_refuses_a_side_that_is_neither_a_repeated_number_and_an_item_there_is_none_of() {
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    drop(store);
    let file = Connection::open(&db.path).expect("the file opens");
    file.pragma_update(None, "foreign_keys", "ON").expect("foreign keys on");
    let insert = |item: i64, n: i64, who: &str| {
        file.execute(
            "INSERT INTO item_talk (item, n, at, who, after, text) VALUES (?1, ?2, 1, ?3, 0, 'x')",
            rusqlite::params![item, n, who],
        )
    };
    assert_eq!(insert(1, 1, "Owner"), Ok(1));
    assert!(insert(1, 2, "Someone").is_err(), "a side that is neither was kept");
    assert!(insert(1, 2, "owner").is_err(), "the side was taken in another case");
    assert!(insert(1, 1, "Architect").is_err(), "a number was used twice");
    assert!(
        insert(9, 1, "Owner").is_err(),
        "a message of an item there is none of was kept"
    );
    assert_eq!(insert(1, 2, "Architect"), Ok(1));
}

// Reference: decision migrations-are-named-by-their-minute and the store's own rule that a file not at this version of the
// schema is refused (`Talks::open` says so): a file made at an earlier version is not given talks, and its fault names the
// version it found. Fails where the talks open on a file of another version, or fail without naming it.
#[test]
fn the_talks_are_refused_a_file_of_another_version_of_the_schema() {
    let db = Db::new();
    drop(db.open());
    {
        let file = Connection::open(&db.path).expect("the file opens");
        file.execute("UPDATE schema_version SET version = version - 1", [])
            .expect("the version is lowered");
    }
    match Talks::open(&db.path) {
        Err(Fault::Schema {
            found: Some(found),
            expected,
        }) => assert_eq!(found + 1, expected),
        other => panic!("a file of an earlier version was taken: {other:?}"),
    }
}

/// The next number of a generator of numbers that follow no order a reader could guess; the same on every run.
fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 33
}

// Reference: the documented meaning of `after` (crates/store/src/talks.rs, db/schema.sql): a message answers the other
// side's messages numbered `after` or lower, and every other message of the other side stays unanswered. A model that
// states it as written, for each message, whether some later message of the other side read up to it, is taken as the
// oracle: the store works it out as the furthest `after`, and a count, an oldest or a newest of it that differs shows
// in a talk it does not look for. 90 messages said by random sides and as having read random lengths, in three items.
// Fails where `whole` or `standing` says of a message, its count, its first or its last something other than the model.
#[test]
fn what_is_unanswered_is_what_a_model_that_asks_each_message_whether_the_other_side_read_it_says() {
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    for n in 2..=3u64 {
        store
            .add(&first("another", "2", &[]), "judged", Time(START + n), &Work::default())
            .expect("the item is added");
    }
    let talks = Talks::open(&db.path).expect("the talks open");
    // What each item's talk holds: who said each message and how far it had read.
    let mut model: [Vec<(Who, u64)>; 3] = Default::default();
    let mut times: [Vec<u64>; 3] = Default::default();
    let mut random = 7u64;
    for step in 0..90u64 {
        let item = (next(&mut random) % 3) as usize;
        let who = if next(&mut random).is_multiple_of(2) {
            Who::Owner
        } else {
            Who::Architect
        };
        let after = next(&mut random) % (model[item].len() as u64 + 1);
        let n = said(
            &talks,
            item as u64 + 1,
            who,
            after,
            &format!("message {step}"),
            100 + step,
        );
        assert_eq!(n, model[item].len() as u64 + 1);
        model[item].push((who, after));
        times[item].push(100 + step);
    }
    let answered = |talk: &[(Who, u64)], m: usize| -> bool {
        let (by, number) = (talk[m].0, m as u64 + 1);
        talk.iter().any(|(other, after)| *other != by && *after >= number)
    };
    let standing = talks.standing().expect("the standing is read");
    assert_eq!(standing.len(), 3, "an item of the 90 messages has none");
    for (item, talk) in model.iter().enumerate() {
        let talk = talk.as_slice();
        let whole = talks
            .whole(ItemNumber(item as u64 + 1))
            .expect("read")
            .expect("the item is there");
        let seen: Vec<bool> = whole.messages.iter().map(|m| m.answered).collect();
        let wanted: Vec<bool> = (0..talk.len()).map(|m| answered(talk, m)).collect();
        assert_eq!(seen, wanted, "item {}", item + 1);
        let of = |who: Who| -> Option<Unanswered> {
            let open: Vec<u64> = (0..talk.len())
                .filter(|m| talk[*m].0 == who && !answered(talk, *m))
                .map(|m| times[item][m])
                .collect();
            Some(Unanswered {
                count: open.len() as u64,
                first: Time(*open.iter().min()?),
                last: Time(*open.iter().max()?),
            })
        };
        let one = standing
            .iter()
            .find(|s| s.item == ItemNumber(item as u64 + 1))
            .expect("the item has a talk");
        assert_eq!(one.messages, talk.len() as u64);
        assert_eq!(
            (one.last_who, one.last_at),
            (talk[talk.len() - 1].0, Time(*times[item].last().unwrap()))
        );
        assert_eq!(one.owner, of(Who::Owner), "item {} owner", item + 1);
        assert_eq!(one.architect, of(Who::Architect), "item {} architect", item + 1);
    }
}

// Reference: decision tables-only-added-to and the engine's single writer: the engine writes through its own connection
// while the talks write through theirs, and neither is refused for the other's lock (SQLite's own meaning of a busy
// database: a writer waits for the lock rather than failing). Items are added through the store, as the engine adds
// them, while messages are said at once; every one of both is kept. Fails where a write of either is refused as busy.
#[test]
fn messages_said_while_the_store_adds_items_are_all_kept_and_so_are_the_items() {
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    let talks = Talks::open(&db.path).expect("the talks open");
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let adding = scope.spawn(|| {
            start.wait();
            for n in 0..40u64 {
                store
                    .add(
                        &first("more", "2", &[]),
                        "judged",
                        Time(START + 10 + n),
                        &Work::default(),
                    )
                    .expect("an item is added while messages are said");
            }
        });
        let saying = scope.spawn(|| {
            start.wait();
            for n in 0..80u64 {
                let who = if n.is_multiple_of(2) {
                    Who::Owner
                } else {
                    Who::Architect
                };
                said(&talks, 1, who, 0, &format!("{n}"), 10 + n);
            }
        });
        adding.join().expect("the items are added");
        saying.join().expect("the messages are said");
    });
    let whole = talks.whole(ItemNumber(1)).expect("read").expect("the item is there");
    assert_eq!(whole.messages.len(), 80);
    assert_eq!(talks.listed().expect("listed").len(), 1);
    assert!(
        talks.whole(ItemNumber(41)).expect("read").is_some(),
        "an item added while messages were said is not there"
    );
}
