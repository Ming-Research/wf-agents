//! The talk between the owner and the architect in each item: a message is numbered within its item and says how far
//! into the talk its speaker had read, what is unanswered is worked out of that alone, and a message that cannot be
//! kept is refused with nothing kept.

use store::{ItemChange, ItemNumber, TalkRefusal, TalkStanding, Talks, Unanswered, Who};

use super::*;

/// A store with the one item and its work, and the talks of its file.
fn with_an_item() -> (Db, Store, Talks) {
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    let talks = Talks::open(&db.path).expect("the talks open");
    (db, store, talks)
}

/// What a talk of the item says of itself, as `standing` gives it.
fn standing_of(talks: &Talks, item: u64) -> Option<TalkStanding> {
    let all = talks.standing().expect("the standing is read");
    all.into_iter().find(|standing| standing.item == ItemNumber(item))
}

/// Says this to the item's talk, which must be kept; the message's number.
fn said(talks: &Talks, who: Who, after: u64, text: &str, at: u64) -> u64 {
    talks
        .say(ItemNumber(1), who, after, text, Time(at))
        .expect("the talk is written")
        .expect("the message is kept")
}

// Messages are numbered within the item from one in the order they are said; each side's unanswered messages are those
// the other's messages had not read; what the other had read answers them. The architect read up to the owner's second
// message, the owner said a third, and the architect answered with that reading: the first two are answered, the third
// stays unanswered though the architect spoke last. Fails where unanswered is taken as the last message being the
// other's, which counts the third as answered.
#[test]
fn a_message_said_after_reading_less_than_the_talk_holds_leaves_the_rest_unanswered() {
    let (_db, _store, talks) = with_an_item();
    assert_eq!(said(&talks, Who::Owner, 0, "Why is it paused?", 10), 1);
    assert_eq!(said(&talks, Who::Owner, 0, "And the title?", 20), 2);
    assert_eq!(said(&talks, Who::Owner, 0, "One more thing.", 30), 3);
    let reply = said(
        &talks,
        Who::Architect,
        2,
        "It waits for item 4. The title is right.",
        40,
    );
    assert_eq!(reply, 4);
    let talk = talks.whole(ItemNumber(1)).expect("read").expect("the item has a talk");
    let answered: Vec<(u64, bool)> = talk.messages.iter().map(|m| (m.n, m.answered)).collect();
    assert_eq!(
        answered,
        [(1, true), (2, true), (3, false), (4, false)],
        "the owner's third message is unanswered, the architect's reply has not been read by the owner"
    );
    let standing = standing_of(&talks, 1).expect("the item has a talk");
    assert_eq!(standing.messages, 4);
    assert_eq!((standing.last_who, standing.last_at), (Who::Architect, Time(40)));
    assert_eq!(
        standing.owner,
        Some(Unanswered {
            count: 1,
            first: Time(30),
            last: Time(30)
        })
    );
    assert_eq!(
        standing.architect,
        Some(Unanswered {
            count: 1,
            first: Time(40),
            last: Time(40)
        })
    );
    // The architect reads it all and answers: nothing of the owner's stays unanswered. The owner then reads the
    // architect's messages and answers them.
    said(&talks, Who::Architect, 4, "Understood.", 50);
    assert_eq!(standing_of(&talks, 1).expect("a talk").owner, None);
    said(&talks, Who::Owner, 5, "Good.", 60);
    let standing = standing_of(&talks, 1).expect("a talk");
    assert_eq!(standing.architect, None);
    assert_eq!(standing.owner.map(|u| u.count), Some(1));
}

// Either side may speak first: the architect's first message is unanswered until the owner has read it and said
// something, and the owner's answer that read less than it leaves it unanswered. Fails where only the owner may open a
// talk, or where the owner's saying anything counts as answering what they had not read.
#[test]
fn the_architect_may_open_a_talk_and_it_is_answered_only_by_a_message_that_read_it() {
    let (_db, _store, talks) = with_an_item();
    assert_eq!(
        said(&talks, Who::Architect, 0, "Which of the two shall go first?", 10),
        1
    );
    let standing = standing_of(&talks, 1).expect("a talk");
    assert_eq!((standing.owner, standing.architect.map(|u| u.count)), (None, Some(1)));
    said(&talks, Who::Owner, 0, "Something else first.", 20);
    assert_eq!(
        standing_of(&talks, 1).expect("a talk").architect.map(|u| u.count),
        Some(1),
        "the owner had not read the architect's message"
    );
    said(&talks, Who::Owner, 1, "The first.", 30);
    assert_eq!(standing_of(&talks, 1).expect("a talk").architect, None);
}

// A message that says nothing, one for an item there is none of, and one that says it read more than the talk holds are
// refused, and the talk is as it was. Fails where one of them is kept.
#[test]
fn a_message_that_says_nothing_or_is_for_no_item_or_reads_too_far_is_refused_and_nothing_is_kept() {
    let (_db, _store, talks) = with_an_item();
    assert_eq!(
        talks.say(ItemNumber(1), Who::Owner, 0, "  \n ", Time(1)),
        Ok(Err(TalkRefusal::Blank))
    );
    assert_eq!(
        talks.say(ItemNumber(9), Who::Owner, 0, "Hello.", Time(1)),
        Ok(Err(TalkRefusal::NoSuchItem(ItemNumber(9))))
    );
    for past in [i64::MAX as u64 + 1, u64::MAX] {
        assert_eq!(
            talks.say(ItemNumber(past), Who::Owner, 0, "Hello.", Time(1)),
            Ok(Err(TalkRefusal::NoSuchItem(ItemNumber(past))))
        );
        assert_eq!(talks.whole(ItemNumber(past)), Ok(None));
    }
    assert_eq!(
        talks.say(ItemNumber(1), Who::Owner, 3, "Hello.", Time(1)),
        Ok(Err(TalkRefusal::ReadTooFar { after: 3, latest: 0 }))
    );
    assert_eq!(talks.standing().expect("read"), Vec::new());
    assert_eq!(talks.whole(ItemNumber(9)), Ok(None));
    assert_eq!(
        talks.whole(ItemNumber(1)).expect("read").map(|t| t.messages.len()),
        Some(0)
    );
}

// Each item has its own talk, numbered from one, and the listing gives each item with a talk with its title and
// project as they stand, in the order of the numbers. Fails where messages of two items share a numbering.
#[test]
fn each_item_has_a_talk_of_its_own_and_the_listing_names_each_by_its_title_and_project() {
    let (_db, mut store, talks) = with_an_item();
    store
        .add(&first("second", "2", &[]), "judged", Time(START + 1), &Work::default())
        .expect("the item is added");
    said(&talks, Who::Owner, 0, "First item.", 10);
    assert_eq!(
        talks
            .say(ItemNumber(2), Who::Architect, 0, "Second item.", Time(20))
            .expect("written"),
        Ok(1),
        "the second item's talk is numbered from one"
    );
    let listed = talks.listed().expect("listed");
    let seen: Vec<(u64, &str, Option<&str>, u64)> = listed
        .iter()
        .map(|l| {
            (
                l.standing.item.0,
                l.title.as_str(),
                l.project.as_deref(),
                l.standing.messages,
            )
        })
        .collect();
    assert_eq!(seen, [(1, "the item", Some("one"), 1), (2, "second", Some("one"), 1)]);
    // The title it is listed by and read whole by is the one it has after its changes; an item with no talk, changed too,
    // is listed by none.
    store
        .add(&first("third", "2", &[]), "judged", Time(START + 2), &Work::default())
        .expect("the item is added");
    store
        .change(
            Time(START + 3),
            Some("narrowed"),
            &[
                (ItemNumber(2), ItemChange::Title("second, narrowed".into())),
                (ItemNumber(3), ItemChange::Title("third, narrowed".into())),
            ],
            &[],
        )
        .expect("the changes are kept");
    let listed = talks.listed().expect("listed");
    let titles: Vec<(u64, &str)> = listed.iter().map(|l| (l.standing.item.0, l.title.as_str())).collect();
    assert_eq!(titles, [(1, "the item"), (2, "second, narrowed")]);
    let whole = talks.whole(ItemNumber(2)).expect("read").expect("the item has a talk");
    assert_eq!(
        (whole.title.as_str(), whole.project.as_deref()),
        ("second, narrowed", Some("one"))
    );
    let third = talks.whole(ItemNumber(3)).expect("read").expect("the item is there");
    assert_eq!((third.title.as_str(), third.messages.len()), ("third, narrowed", 0));
}

// Messages said at once, through connections of their own, to one item's talk are each kept and numbered from one with
// no number twice and none missing. Fails where the number is read and the message written in separate steps, or in a
// transaction that does not take the write at its start, so that two take the same number or one is refused.
#[test]
fn messages_said_at_once_to_one_talk_are_numbered_without_a_repeat_or_a_gap() {
    let (_db, _store, talks) = with_an_item();
    let (threads, each) = (4u64, 8u64);
    let start = std::sync::Barrier::new(threads as usize);
    let mut numbers: Vec<u64> = std::thread::scope(|scope| {
        let said: Vec<_> = (0..threads)
            .map(|thread| {
                let (talks, start) = (&talks, &start);
                scope.spawn(move || {
                    start.wait();
                    let who = if thread % 2 == 0 { Who::Owner } else { Who::Architect };
                    (0..each)
                        .map(|n| said(talks, who, 0, &format!("{thread}.{n}"), 10 + thread * 100 + n))
                        .collect::<Vec<u64>>()
                })
            })
            .collect();
        said.into_iter()
            .flat_map(|thread| thread.join().expect("the thread ends"))
            .collect()
    });
    numbers.sort();
    let all: Vec<u64> = (1..=threads * each).collect();
    assert_eq!(numbers, all);
    let talk = talks.whole(ItemNumber(1)).expect("read").expect("the item has a talk");
    assert_eq!(talk.messages.iter().map(|m| m.n).collect::<Vec<_>>(), all);
}
