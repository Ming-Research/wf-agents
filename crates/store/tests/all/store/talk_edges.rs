//! The talk between the owner and the architect at its edges: what the table itself refuses, a file that lacks a
//! migration, what is unanswered against a model that shares no code with the store, the talks read while the engine's
//! own connection writes, and a file made before messages had places, migrated.

use std::collections::BTreeMap;

use store::{Fault, ItemNumber, Talks, Unanswered, Who};

use super::*;

/// Says this to the talk of the item, whose work has its number, as the engine's loop says it, at this time; the message
/// must be kept, and its number is given.
fn said(store: &mut Store, flow: &Compiled, item: u64, who: Who, after: u64, text: &str, at: u64) -> u64 {
    let number = WorkNumber(item);
    let mut work = store.load(number).expect("the work loads");
    let event = Event::Talked {
        to: if who == work::talk::Who::Owner {
            work::talk::Who::Architect
        } else {
            work::talk::Who::Owner
        },
        who,
        after,
        text: text.to_string(),
    };
    handle(flow, &mut work, Time(at).into(), event).expect("the message is taken");
    store.save(number, &work).expect("the message is kept");
    work.talked.last().expect("a message").n
}

/// The owner or the architect says this in the talk, as having read it up to this message.
fn talk(who: Who, after: u64, text: &str) -> Event {
    Event::Talked {
        to: if who == work::talk::Who::Owner {
            work::talk::Who::Architect
        } else {
            work::talk::Who::Owner
        },
        who,
        after,
        text: text.to_string(),
    }
}

// Reference: the table's definition in db/schema.sql, which is the specification of what a file may hold: a message
// has a known sender and recipient, a number is used once in an item, a place in the order of its item's
// work once, a message has a place, and it is of an item that there is. Fails where the file takes a message of another
// side, a repeated number or place, one with no place, or a message of an item there is none of (with foreign keys on,
// as the store's connections have them).
#[test]
fn the_table_of_the_talk_refuses_a_side_that_is_neither_a_repeated_number_or_place_and_an_item_there_is_none_of() {
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    drop(store);
    let file = Connection::open(&db.path).expect("the file opens");
    file.pragma_update(None, "foreign_keys", "ON").expect("foreign keys on");
    let insert = |item: i64, n: i64, who: &str, place: Option<i64>| {
        file.execute(
            "INSERT INTO item_talk (item, n, at, who, after, text, place, recipient) VALUES (?1, ?2, 1, ?3, 0, 'x', ?4, CASE ?3 WHEN 'Owner' THEN 'Architect' ELSE 'Owner' END)",
            rusqlite::params![item, n, who, place],
        )
    };
    assert_eq!(insert(1, 1, "Owner", Some(1)), Ok(1));
    assert!(
        insert(1, 2, "Someone", Some(2)).is_err(),
        "a side that is neither was kept"
    );
    assert!(
        insert(1, 2, "owner", Some(2)).is_err(),
        "the side was taken in another case"
    );
    assert!(insert(1, 1, "Architect", Some(2)).is_err(), "a number was used twice");
    assert!(insert(1, 2, "Architect", Some(1)).is_err(), "a place was used twice");
    assert!(
        insert(1, 2, "Architect", None).is_err(),
        "a message with no place was kept"
    );
    assert!(
        insert(9, 1, "Owner", Some(1)).is_err(),
        "a message of an item there is none of was kept"
    );
    assert_eq!(insert(1, 2, "Architect", Some(2)), Ok(1));
}

// Reference: the store's own rule that a file whose migrations are not the program's is refused (`Talks::open` says so):
// a file that lacks a migration is not given talks, and its fault names it. Fails where the talks open on such a file,
// or fail without naming it.
#[test]
fn the_talks_are_refused_a_file_that_lacks_a_migration() {
    let db = Db::new();
    drop(db.open());
    {
        let file = Connection::open(&db.path).expect("the file opens");
        file.execute(
            "DELETE FROM migrations WHERE name = (SELECT max(name) FROM migrations)",
            [],
        )
        .expect("the last migration is taken out of the record");
    }
    let last = store::migration_names().pop().expect("a migration").to_string();
    match Talks::open(&db.path) {
        Err(Fault::MigrationsNotDone(lacking)) => assert_eq!(lacking, [last]),
        other => panic!("a file that lacks a migration was taken: {other:?}"),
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
// Fails where a page of the whole talk (`part`) or `standing` says of a message, its count, its first or its last
// something other than the model.
#[test]
fn what_is_unanswered_is_what_a_model_that_asks_each_message_whether_the_other_side_read_it_says() {
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    for n in 2..=3u64 {
        store
            .add(
                &first("another", "2", &[]),
                "judged",
                Time(START + n),
                &Work::default(),
                Dependents::default(),
            )
            .expect("the item is added");
    }
    let talks = Talks::open(&db.path).expect("the talks open");
    let flow = judged();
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
            &mut store,
            &flow,
            item as u64 + 1,
            who.clone(),
            after,
            &format!("message {step}"),
            100 + step,
        );
        assert_eq!(n, model[item].len() as u64 + 1);
        model[item].push((who, after));
        times[item].push(100 + step);
    }
    let answered = |talk: &[(Who, u64)], m: usize| -> bool {
        let (by, number) = (&talk[m].0, m as u64 + 1);
        talk.iter().any(|(other, after)| other != by && *after >= number)
    };
    let standing = talks.standing().expect("the standing is read");
    assert_eq!(standing.len(), 3, "an item of the 90 messages has none");
    for (item, talk) in model.iter().enumerate() {
        let talk = talk.as_slice();
        let whole = talks
            .part(ItemNumber(item as u64 + 1), None, u64::MAX)
            .expect("read")
            .expect("the item is there");
        let seen: Vec<bool> = whole.messages.iter().map(|m| m.answered).collect();
        let wanted: Vec<bool> = (0..talk.len()).map(|m| answered(talk, m)).collect();
        assert_eq!(seen, wanted, "item {}", item + 1);
        // Read a page of 8 at a time from the latest back, the talk is the same, each page marked as the whole is.
        let mut paged = Vec::new();
        let mut before = None;
        loop {
            let page = talks
                .part(ItemNumber(item as u64 + 1), before, 8)
                .expect("read")
                .expect("the item is there");
            assert_eq!(page.latest, talk.len() as u64, "item {}", item + 1);
            assert!(page.messages.len() <= 8);
            let Some(first) = page.messages.first() else {
                break;
            };
            before = Some(first.n);
            let mut earlier = page.messages;
            earlier.extend(paged);
            paged = earlier;
        }
        assert_eq!(paged, whole.messages, "item {}", item + 1);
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
            (&one.last_who, one.last_at),
            (&talk[talk.len() - 1].0, Time(*times[item].last().unwrap()))
        );
        assert_eq!(one.owner, of(Who::Owner), "item {} owner", item + 1);
        assert_eq!(one.architect, of(Who::Architect), "item {} architect", item + 1);
    }
}

// Reference: decision tables-only-added-to and the engine's single writer: the engine writes through its own connection
// while the talks are read through theirs, and a read is not refused for the writer's lock (SQLite's own meaning of a
// write-ahead log: a reader reads what was last committed while a writer writes). Items are added and messages kept
// through the store, as the engine adds and keeps them, while the talks are read again and again; every read gives an
// answer, and every item and message is kept. Fails where a read is refused as busy, or a write for the reads.
#[test]
fn the_talks_are_read_while_the_store_adds_items_and_keeps_messages() {
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    let talks = Talks::open(&db.path).expect("the talks open");
    let flow = judged();
    let start = std::sync::Barrier::new(2);
    let works = BTreeMap::from([(ItemNumber(1), WorkNumber(1))]);
    std::thread::scope(|scope| {
        let writing = scope.spawn(|| {
            start.wait();
            for n in 0..20u64 {
                store
                    .add(
                        &first("more", "2", &[]),
                        "judged",
                        Time(START + 10 + n),
                        &Work::default(),
                        Dependents::default(),
                    )
                    .expect("an item is added while the talks are read");
                let who = if n.is_multiple_of(2) {
                    Who::Owner
                } else {
                    Who::Architect
                };
                said(&mut store, &flow, 1, who, 0, &format!("{n}"), START + 10 + n);
            }
        });
        let reading = scope.spawn(|| {
            start.wait();
            for _ in 0..40 {
                talks.standing().expect("the talks are read while the store writes");
                talks
                    .listed(&works)
                    .expect("the talks are listed while the store writes");
            }
        });
        writing.join().expect("the items and messages are kept");
        reading.join().expect("the talks are read");
    });
    let whole = talks
        .part(ItemNumber(1), None, u64::MAX)
        .expect("read")
        .expect("the item is there");
    assert_eq!(whole.messages.len(), 20);
    assert_eq!(talks.listed(&works).expect("listed").len(), 1);
    assert!(
        talks.part(ItemNumber(21), None, u64::MAX).expect("read").is_some(),
        "an item added while the talks were read is not there"
    );
}

// Reference: the migration that places each message of a talk, as its file and its step say (db/migrations/202611281510-place-each-message-of-a-talk-in-the-
// order-of-its-items-work.sql and `tables::place_the_talks_messages`): each message of a file made before it is carried
// across with its number, its time, its text and who said it as they were, placed after the latest entry of its item's
// work, a merge outside the engine among them, one after another in the order of the numbers; the follows are carried
// whole, and the migrated file holds what a new one does. A file made before the migration that keeps what merged outside the engine goes through that first and is
// migrated the same. Fails where a message is lost or changed, is placed among the work's entries or out of the order
// of its number, or where a follow is lost.
#[test]
fn a_file_before_the_merges_outside_or_the_places_of_messages_is_migrated_with_each_message_placed_after_its_works_latest_entry()
 {
    for minute in ["202611281400", "202611281510"] {
        // The first work's messages are its last entries, so that placed after the rest they stand where they stood.
        let mut first = Driver::new();
        history_before_reaches(&mut first);
        first.on(talk(Who::Owner, 0, "为什么取消了？"));
        first.on(talk(Who::Architect, 1, "Joined into another."));
        // The second's message stands before a pause, so that it is placed after the pause.
        let mut second = Driver::new();
        second.on(Event::Followed {
            added: false,
            why: None,
        });
        second.on(talk(Who::Architect, 0, "A question."));
        second.on(Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
        });
        let mut works = vec![&first.work, &second.work];
        // Of a file that keeps merges outside the engine, a third's message stands before the merge that ended it, so
        // that it is placed after that merge; a file made before them keeps none.
        let mut third = Driver::new();
        third.on(talk(Who::Architect, 0, "Was it merged?"));
        third.on(Event::MergedOutside {
            pull: 559,
            why: Some("Done in a session.".to_string()),
        });
        if minute == "202611281510" {
            works.push(&third.work);
        }
        let (old, new) = super::opening::kept_in_flows(minute, &works, &[]);
        let store = old.open();
        assert_eq!(super::opening::done(&old.path), super::opening::all_migrations());
        assert_eq!(
            super::opening::shape(&old.path),
            super::opening::shape(&new.path),
            "the migrated file made before {minute} has other tables than a new one"
        );
        let read = super::opening::before_calls_were_judged(first.work.clone());
        assert_eq!(store.load(WorkNumber(1)), Ok(read), "before {minute}");
        let pause = second.work.records.pauses.last().expect("the pause").at;
        let mut placed = second.work.clone();
        placed.talked[0].at = Seq(pause.0 + 1);
        assert_eq!(store.load(WorkNumber(2)), Ok(placed), "before {minute}");
        if minute == "202611281510" {
            let merged = third.work.records.merged_outside().expect("the merge").at;
            let mut placed = third.work.clone();
            placed.talked[0].at = Seq(merged.0 + 1);
            assert_eq!(store.load(WorkNumber(3)), Ok(placed));
        }
        let talks = Talks::open(&old.path).expect("the talks open");
        let whole = talks
            .part(ItemNumber(1), None, u64::MAX)
            .expect("read")
            .expect("the item is there");
        let said: Vec<(u64, Who, &str)> = (whole.messages.iter())
            .map(|m| (m.n, m.who.clone(), m.text.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                (1, Who::Owner, "为什么取消了？"),
                (2, Who::Architect, "Joined into another.")
            ]
        );
        let times: Vec<Time> = whole.messages.iter().map(|m| m.at).collect();
        let kept: Vec<Time> = (first.work.talked.iter())
            .map(|t| first.work.time_of(t.at).expect("a time"))
            .collect();
        assert_eq!(times, kept, "a message's time was changed");
        // These messages predate recipient and actor records. The two roles still survive a paged read.
        let latest = talks.part(ItemNumber(1), None, 1).unwrap().unwrap();
        let reply = &latest.messages[0];
        assert_eq!((reply.n, &reply.who, &reply.to), (2, &Who::Architect, &Who::Owner));
        assert_eq!(reply.actor, None);
        let earlier = talks.part(ItemNumber(1), Some(reply.n), 1).unwrap().unwrap();
        let question = &earlier.messages[0];
        assert_eq!(
            (question.n, &question.who, &question.to),
            (1, &Who::Owner, &Who::Architect)
        );
        assert_eq!(question.actor, None);

        if minute == "202611281510" {
            let ended = talks.part(ItemNumber(3), None, 1).unwrap().unwrap();
            let message = &ended.messages[0];
            assert_eq!(
                (message.n, &message.who, &message.to),
                (1, &Who::Architect, &Who::Owner)
            );
            assert_eq!(message.actor, None);
            let directory = store
                .message_page(
                    "one",
                    store::MessageCursor {
                        item: ItemNumber(3),
                        after: 0,
                    },
                    &store::MessageFilter {
                        sender: Some(Who::Architect),
                        recipient: Some(Who::Owner),
                        since: None,
                        before: None,
                    },
                )
                .unwrap();
            assert_eq!(
                directory.messages,
                [store::MessageAddress {
                    cursor: store::MessageCursor {
                        item: ItemNumber(3),
                        after: 1
                    },
                    at: message.at,
                    from: Who::Architect,
                    to: Who::Owner,
                }]
            );
            assert_eq!(directory.next, None);
        }
    }
}

// Only the addressed role can answer. In particular, forwarding to the engineer cannot
// clear the architect's debt, and the owner's follow-up to the engineer cannot read the architect's message.
#[test]
fn a_talk_keeps_both_roles_and_only_an_answer_in_the_reverse_direction_counts() {
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    let file = Connection::open(&db.path).unwrap();
    let talks = Talks::open(&db.path).unwrap();
    let send = |n: i64, who: &str, recipient: &str, after: i64| {
        file.execute(
            "INSERT INTO item_talk (item,n,at,who,recipient,after,text,place) VALUES (1,?1,?1,?2,?3,?4,'check',?1)",
            rusqlite::params![n, who, recipient, after],
        )
    };
    let read = || talks.part(ItemNumber(1), None, 8).unwrap().unwrap();
    let pending = || talks.standing().unwrap()[0].owner.as_ref().map(|o| o.count);
    send(1, "Owner", "Architect", 0).unwrap();
    send(2, "Owner", "Line:engineer", 1).unwrap();
    send(3, "Architect", "Line:engineer", 2).unwrap();
    assert_eq!(pending(), Some(1));
    assert!(!read().messages[0].answered);
    send(4, "Line:engineer", "Owner", 2).unwrap();
    send(5, "Architect", "Owner", 1).unwrap();
    send(6, "Owner", "Line:engineer", 5).unwrap();
    assert_eq!(pending(), None);
    let answers = read().messages.into_iter().map(|m| m.answered).collect::<Vec<_>>();
    assert_eq!(answers, [true, true, false, true, false, false]);
    for (who, recipient) in [
        ("Owner", "Owner"),
        ("Architect", "Line:"),
        ("Line:tester", "Line:tester"),
        ("Owner", "Unknown"),
    ] {
        assert!(send(7, who, recipient, 0).is_err());
    }
    // Each accepted message is an event of the work. Give it its own enclosing moment, as the loop does.
    file.execute(
        "INSERT INTO moments (work, place, time) SELECT 1, place, at FROM item_talk WHERE item = 1",
        [],
    )
    .unwrap();
    let kept = store.load(WorkNumber(1)).expect("the store reads line roles");
    assert_eq!(kept.talked.len(), 6);
    assert_eq!(kept.talked[3].text, "check");
}
