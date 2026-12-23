//! The talk between the owner and the architect in each item: a message is an entry of its item's work, kept with it at
//! its place, numbered within its item and saying how far into the talk its speaker had read; what is unanswered is worked
//! out of that alone, and the talks read it from the store's file through a connection of their own.

use decide::FollowCause;
use serde_json::json;
use store::{Divergence, Entry, Fault, ItemChange, ItemNumber, TalkStanding, Talks, Unanswered, Who};
use work::{Acted, Actor};

use super::*;

/// A store with the one item and its work, and the talks of its file, where messages are said as the engine's loop says
/// them: as an entry of the item's work, which is then saved.
struct Talking {
    _db: Db,
    store: Store,
    flow: Compiled,
    talks: Talks,
}

impl Talking {
    fn new() -> Self {
        let db = Db::new();
        let mut store = db.open();
        first_work(&mut store);
        let talks = Talks::open(&db.path).expect("the talks open");
        Self {
            _db: db,
            store,
            flow: judged(),
            talks,
        }
    }

    /// Says this to the talk of the item, whose work has its number, as every item of these tests is added with its
    /// work in turn; the message must be kept, and its number is given.
    fn said(&mut self, item: u64, who: Who, after: u64, text: &str, at: u64) -> u64 {
        let number = WorkNumber(item);
        let mut work = self.store.load(number).expect("the work loads");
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
        handle(&self.flow, &mut work, Time(at).into(), event).expect("the message is taken");
        self.store.save(number, &work).expect("the message is kept");
        work.talked.last().expect("a message").n
    }

    /// What a talk of the item says of itself, as `standing` gives it.
    fn standing_of(&self, item: u64) -> Option<TalkStanding> {
        let all = self.talks.standing().expect("the standing is read");
        all.into_iter().find(|standing| standing.item == ItemNumber(item))
    }
}

#[test]
fn an_item_question_is_kept_at_its_original_talk_position() {
    let mut t = Talking::new();
    let number = WorkNumber(1);
    let mut work = t.store.load(number).expect("the work loads");
    let at = work.tick();
    let question = json!({
        "version": 1,
        "ask": "Which part should the follow-up cover?",
        "options": [
            {"does": "Cover one case", "follows": "The study can stay small."},
            {"does": "Cover both cases", "follows": "The study covers more."}
        ],
        "recommends": 1,
        "why": "One case remains open."
    });
    let message = serde_json::from_value(json!({
        "at": at, "n": 1, "who": "Architect", "to": "Owner", "after": 0, "text": "", "question": &question
    }))
    .expect("the question record reads");
    work::talk::keep_message(&mut work, message);
    work.moments.push(work::Moment {
        from: at,
        at: Time(10),
        launch: None,
        applied: None,
    });
    t.store.save(number, &work).expect("the question is kept");
    t.said(1, Who::Owner, 1, "Which case remains open?", 20);
    let stored = t.store.load(number).expect("the work reloads");
    let first = serde_json::to_value(&stored.talked[0]).unwrap();
    assert_eq!(first["question"], question);
    assert_eq!(first["n"], 1);
    assert_eq!(stored.talked[1].after, 1);
    let read = |talks: &Talks| talks.part(ItemNumber(1), Some(2), 1).unwrap().unwrap();
    let pending = read(&t.talks);
    assert_eq!(
        pending.messages[0].question.as_ref().unwrap().ask,
        question["ask"].as_str().unwrap()
    );
    assert!(!pending.messages[0].answered, "a follow-up answers no question");

    let mut stored = stored;
    let at = stored.tick();
    work::talk::keep_answer(
        &mut stored,
        work::talk::ItemAnswer {
            at,
            message: 1,
            version: 1,
            option: 2,
        },
    );
    stored.moments.push(work::Moment {
        from: at,
        at: Time(30),
        launch: None,
        applied: None,
    });
    t.store.save(number, &stored).expect("the answer is kept");
    let reopened = t._db.open();
    let restored = reopened.load(number).expect("the answer reloads");
    assert_eq!(restored.item_answers, stored.item_answers);
    let answered = read(&t.talks);
    assert_eq!(answered.latest, 2, "the answer adds no conversation message");
    assert_eq!(answered.messages[0].option, Some(2));
    assert!(answered.messages[0].answered);
}

// A withdrawal of an item question is kept: a reload has it, and the talk's page gives the question with its reason
// and no option chosen. Fails where the reason is lost at a reload, or the page shows the question as standing.
#[test]
fn a_withdrawn_item_question_is_kept_with_its_reason() {
    let mut t = Talking::new();
    let number = WorkNumber(1);
    let mut work = t.store.load(number).expect("the work loads");
    let at = work.tick();
    let message = serde_json::from_value(json!({
        "at": at, "n": 1, "who": "Architect", "to": "Owner", "after": 0, "text": "", "question": {
            "version": 1,
            "ask": "Which part should the follow-up cover?",
            "options": [
                {"does": "Cover one case", "follows": "The study can stay small."},
                {"does": "Cover both cases", "follows": "The study covers more."}
            ],
            "recommends": 1,
            "why": "One case remains open."
        }
    }))
    .expect("the question record reads");
    work::talk::keep_message(&mut work, message);
    let moment = |from, time| work::Moment {
        from,
        at: Time(time),
        launch: None,
        applied: None,
    };
    work.moments.push(moment(at, 10));
    let at = work.tick();
    work::talk::keep_withdrawal(
        &mut work,
        work::talk::ItemWithdrawal {
            at,
            message: 1,
            reason: "Another choice settled it.".to_string(),
        },
    );
    work.moments.push(moment(at, 20));
    t.store.save(number, &work).expect("the withdrawal is kept");
    let restored = t._db.open().load(number).expect("the work reloads");
    assert_eq!(restored.item_withdrawals, work.item_withdrawals);
    assert_eq!(work::talk::withdrawn(&restored, 1), Some("Another choice settled it."));
    assert!(work::talk::pending(&restored).next().is_none());
    let page = t.talks.part(ItemNumber(1), None, 1).unwrap().unwrap();
    assert_eq!(
        page.messages[0].withdrawn.as_deref(),
        Some("Another choice settled it.")
    );
    assert_eq!(page.messages[0].option, None);
    assert!(!page.messages[0].answered);
}

// An old message with no act at its moment has no author, even if the preceding moment has one.
// The side still reports the reply correctly.
#[test]
fn a_talk_reads_the_author_of_its_own_moment_and_lists_the_last_author() {
    let mut t = Talking::new();
    let item = ItemNumber(1);
    let number = WorkNumber(1);
    let architect = Actor::Architect {
        project: "trial".to_string(),
        work: 5,
        run: decide::RunId(7),
        call: decide::HaltId(9),
    };
    let mut work = t.store.load(number).expect("the work loads");
    for (n, side, actor) in [
        (1, Who::Owner, Some(Actor::Owner)),
        (2, Who::Architect, Some(Actor::Session("architect".into()))),
        (3, Who::Architect, Some(architect.clone())),
        (4, Who::Architect, None),
    ] {
        handle(
            &t.flow,
            &mut work,
            Time(n * 10).into(),
            Event::Talked {
                to: if side == work::talk::Who::Owner {
                    work::talk::Who::Architect
                } else {
                    work::talk::Who::Owner
                },
                who: side.clone(),
                after: if side == Who::Owner { 0 } else { 1 },
                text: format!("message {n}"),
            },
        )
        .expect("the message is taken");
        if let Some(by) = actor {
            let from = work.moments.last().expect("a moment").from;
            work.acted.insert(from, Acted::by(by));
        }
        t.store.save(number, &work).expect("the message is kept");
        let listed = t.talks.listed(&[(item, number)].into()).expect("the talk is listed");
        assert_eq!(
            listed[0].last_actor.as_ref(),
            work.acted_for(work.talked.last().unwrap().at).map(|act| &act.by)
        );
    }
    let read = |before| {
        t.talks
            .part(item, before, 2)
            .expect("the talk is read")
            .expect("an item")
            .messages
            .into_iter()
            .map(|m| (m.n, m.who, m.actor, m.answered))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        read(None),
        [
            (3, Who::Architect, Some(architect), false),
            (4, Who::Architect, None, false)
        ]
    );
    assert_eq!(
        read(Some(3)),
        [
            (1, Who::Owner, Some(Actor::Owner), true),
            (2, Who::Architect, Some(Actor::Session("architect".into())), false),
        ]
    );

    // A corrupt maker is a read fault. Only a missing act is read as having no author.
    let place = work.moments.iter().rev().nth(1).expect("the architect's moment").from;
    rusqlite::Connection::open(&t._db.path)
        .expect("the database opens")
        .execute(
            "UPDATE acted SET by = ?1 WHERE work = ?2 AND place = ?3",
            rusqlite::params![r#""NotAnActor""#, number.0, place.0],
        )
        .expect("the test leaves an unreadable actor");
    assert!(matches!(
        t.talks.part(item, None, 2),
        Err(Fault::Value { table: "acted", .. })
    ));
}

// Messages are numbered within the item from one in the order they are said; each side's unanswered messages are those
// the other's messages had not read; what the other had read answers them. The architect read up to the owner's second
// message, the owner said a third, and the architect answered with that reading: the first two are answered, the third
// stays unanswered though the architect spoke last. Fails where unanswered is taken as the last message being the
// other's, which counts the third as answered.
#[test]
fn a_message_said_after_reading_less_than_the_talk_holds_leaves_the_rest_unanswered() {
    let mut t = Talking::new();
    assert_eq!(t.said(1, Who::Owner, 0, "Why is it paused?", 10), 1);
    assert_eq!(t.said(1, Who::Owner, 0, "And the title?", 20), 2);
    assert_eq!(t.said(1, Who::Owner, 0, "One more thing.", 30), 3);
    let reply = t.said(1, Who::Architect, 2, "It waits for item 4. The title is right.", 40);
    assert_eq!(reply, 4);
    let talk = t
        .talks
        .part(ItemNumber(1), None, u64::MAX)
        .expect("read")
        .expect("the item has a talk");
    let answered: Vec<(u64, bool)> = talk.messages.iter().map(|m| (m.n, m.answered)).collect();
    assert_eq!(
        answered,
        [(1, true), (2, true), (3, false), (4, false)],
        "the owner's third message is unanswered, the architect's reply has not been read by the owner"
    );
    let standing = t.standing_of(1).expect("the item has a talk");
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
    t.said(1, Who::Architect, 4, "Understood.", 50);
    assert_eq!(t.standing_of(1).expect("a talk").owner, None);
    t.said(1, Who::Owner, 5, "Good.", 60);
    let standing = t.standing_of(1).expect("a talk");
    assert_eq!(standing.architect, None);
    assert_eq!(standing.owner.map(|u| u.count), Some(1));
}

// A talk is read a page at a time, the latest first: a page holds the latest messages numbered below the one asked
// for, at most as many as asked, in the order said, with how many the talk holds and how far each side's messages are
// answered, so that a page read earlier is marked by a later one. Thirty messages, the owner's odd and the architect's
// even, each having read the one before it: the latest page of 8 is 23 to 30, the page before 23 is 15 to 22, and a page
// of none says how many there are. Fails where a page is the earliest messages, comes newest first, or says how far
// they are answered only of the messages it holds.
#[test]
fn a_talk_is_read_a_page_at_a_time_from_the_latest_back() {
    let mut t = Talking::new();
    for n in 1..=30u64 {
        let who = if n % 2 == 1 { Who::Owner } else { Who::Architect };
        assert_eq!(t.said(1, who, n - 1, &format!("message {n}"), 10 * n), n);
    }
    let page = |before: Option<u64>, count: u64| {
        let talk = t
            .talks
            .part(ItemNumber(1), before, count)
            .expect("read")
            .expect("a talk");
        let numbers: Vec<u64> = talk.messages.iter().map(|m| m.n).collect();
        (numbers, talk.latest, talk.answered)
    };
    let (latest, of, answered) = page(None, 8);
    assert_eq!(latest, (23..=30).collect::<Vec<_>>());
    assert_eq!(of, 30);
    // The architect's last message read up to 29, the owner's up to 28.
    assert_eq!(
        answered,
        store::Answered {
            owner: 29,
            architect: 28
        }
    );
    assert_eq!(page(Some(23), 8).0, (15..=22).collect::<Vec<_>>());
    assert_eq!(page(Some(3), 8).0, [1, 2]);
    assert_eq!(page(Some(1), 8).0, Vec::<u64>::new());
    let (none, of, _) = page(None, 0);
    assert_eq!((none, of), (Vec::new(), 30));
    let marked: Vec<bool> = (t
        .talks
        .part(ItemNumber(1), None, 3)
        .expect("read")
        .expect("a talk")
        .messages)
        .iter()
        .map(|m| m.answered)
        .collect();
    assert_eq!(marked, [true, true, false], "28 and 29 are answered, 30 is not yet");
}

// Either side may speak first: the architect's first message is unanswered until the owner has read it and said
// something, and the owner's answer that read less than it leaves it unanswered. Fails where only the owner may open a
// talk, or where the owner's saying anything counts as answering what they had not read.
#[test]
fn the_architect_may_open_a_talk_and_it_is_answered_only_by_a_message_that_read_it() {
    let mut t = Talking::new();
    assert_eq!(t.said(1, Who::Architect, 0, "Which of the two shall go first?", 10), 1);
    let standing = t.standing_of(1).expect("a talk");
    assert_eq!((standing.owner, standing.architect.map(|u| u.count)), (None, Some(1)));
    t.said(1, Who::Owner, 0, "Something else first.", 20);
    assert_eq!(
        t.standing_of(1).expect("a talk").architect.map(|u| u.count),
        Some(1),
        "the owner had not read the architect's message"
    );
    t.said(1, Who::Owner, 1, "The first.", 30);
    assert_eq!(t.standing_of(1).expect("a talk").architect, None);
}

// Reference: the store's saving of a work (crate `store`, `Storage::save`) and the table of the talk in db/schema.sql: a
// message is kept with its work, at its place, said at the time of the thing that happened its place belongs to, and is
// loaded back with the work as it was; a message at a place no thing that happened holds has no time, and is refused
// with nothing of the work kept. Fails where a message loads back otherwise than it was said, is kept with a time the
// work does not give it, or is kept with no time at all.
#[test]
fn a_message_is_kept_with_its_work_at_its_place_and_one_with_no_time_is_refused_with_nothing_kept() {
    let mut t = Talking::new();
    t.said(1, Who::Architect, 0, "A question.", 10);
    let work = t.store.load(WorkNumber(1)).expect("the work loads");
    let [message] = work.talked.as_slice() else {
        panic!("one message is kept: {:?}", work.talked);
    };
    assert_eq!(
        (message.n, message.who.clone(), message.after, message.text.as_str()),
        (1, Who::Architect, 0, "A question.")
    );
    assert_eq!(work.time_of(message.at), Some(Time(10)));
    assert_eq!(
        work.tick(),
        Seq(message.at.0 + 1),
        "the message is the work's latest entry"
    );
    let talk = t
        .talks
        .part(ItemNumber(1), None, u64::MAX)
        .expect("read")
        .expect("the item has a talk");
    assert_eq!(talk.messages[0].at, Time(10));
    // A message of a work that holds no thing that happened has no time to be kept with.
    let mut fresh = Talking::new();
    let number = WorkNumber(1);
    let mut lone = fresh.store.load(number).expect("the work loads");
    lone.talked.push(work::Talked {
        at: Seq(1),
        n: 1,
        to: work::talk::Who::Architect,
        who: Who::Owner,
        after: 0,
        text: "No time.".to_string(),
        question: None,
    });
    match fresh.store.save(number, &lone) {
        Err(Fault::Value { table, .. }) => assert_eq!(table, "item_talk"),
        other => panic!("a message with no time was kept: {other:?}"),
    }
    assert_eq!(
        fresh.store.load(number),
        Ok(Work::default()),
        "something of the work was kept"
    );
    let whole = fresh
        .talks
        .part(ItemNumber(1), None, u64::MAX)
        .expect("read")
        .expect("the item is there");
    assert!(whole.messages.is_empty(), "{whole:?}");
}

// Reference: decision tables-only-added-to and the store's refusal of a work that is not what it holds with more added:
// a message kept that the work given says otherwise or lacks is refused as diverged at the talk's table, and nothing is
// kept. Fails where a kept message is written over or dropped.
#[test]
fn a_message_kept_that_the_work_given_changes_or_lacks_is_refused_and_nothing_is_kept() {
    let mut t = Talking::new();
    t.said(1, Who::Owner, 0, "A question.", 10);
    let kept = t.store.load(WorkNumber(1)).expect("the work loads");
    let at = kept.talked[0].at;
    let mut changed = kept.clone();
    changed.talked[0].text = "Another question.".to_string();
    assert_eq!(
        t.store.save(WorkNumber(1), &changed),
        Err(Fault::Diverged {
            table: "item_talk",
            entry: Entry::At(at),
            how: Divergence::Changed
        })
    );
    let mut lacking = kept.clone();
    lacking.talked.clear();
    assert_eq!(
        t.store.save(WorkNumber(1), &lacking),
        Err(Fault::Diverged {
            table: "item_talk",
            entry: Entry::At(at),
            how: Divergence::Missing
        })
    );
    assert_eq!(t.store.load(WorkNumber(1)), Ok(kept));
}

// Each item has its own talk, numbered from one, and the listing gives each item with a talk with its title and
// project as they stand, in the order of the numbers. Fails where messages of two items share a numbering.
#[test]
fn each_item_has_a_talk_of_its_own_and_the_listing_names_each_by_its_title_and_project() {
    let mut t = Talking::new();
    let works = (1..=2).map(|n| (ItemNumber(n), WorkNumber(n))).collect();
    t.store
        .add(
            &first("second", "2", &[]),
            "judged",
            Time(START + 1),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    t.said(1, Who::Owner, 0, "First item.", 10);
    assert_eq!(
        t.said(2, Who::Architect, 0, "Second item.", 20),
        1,
        "the second item's talk is numbered from one"
    );
    let listed = t.talks.listed(&works).expect("listed");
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
    t.store
        .add(
            &first("third", "2", &[]),
            "judged",
            Time(START + 2),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    t.store
        .change(
            Time(START + 3),
            Some("narrowed"),
            &[
                (ItemNumber(2), ItemChange::Title("second, narrowed".into())),
                (ItemNumber(3), ItemChange::Title("third, narrowed".into())),
            ],
            &[],
            None,
        )
        .expect("the changes are kept");
    let listed = t.talks.listed(&works).expect("listed");
    let titles: Vec<(u64, &str)> = listed.iter().map(|l| (l.standing.item.0, l.title.as_str())).collect();
    assert_eq!(titles, [(1, "the item"), (2, "second, narrowed")]);
    let whole = t
        .talks
        .part(ItemNumber(2), None, u64::MAX)
        .expect("read")
        .expect("the item has a talk");
    assert_eq!(
        (whole.title.as_str(), whole.project.as_deref()),
        ("second, narrowed", Some("one"))
    );
    let third = t
        .talks
        .part(ItemNumber(3), None, u64::MAX)
        .expect("read")
        .expect("the item is there");
    assert_eq!((third.title.as_str(), third.messages.len()), ("third, narrowed", 0));
    assert_eq!(t.talks.part(ItemNumber(9), None, u64::MAX), Ok(None));
    for past in [i64::MAX as u64 + 1, u64::MAX] {
        assert_eq!(t.talks.part(ItemNumber(past), None, u64::MAX), Ok(None));
    }
}

// A talk whose item the store does not hold cannot be listed by a title and a project, and is a fault naming the item,
// not a talk left out of the list. The rows are made to disagree by hand, since the engine never writes them so. Fails
// where the listing skips the talk.
#[test]
fn a_talk_of_an_item_the_store_does_not_hold_is_a_fault_in_the_listing_and_not_left_out() {
    let mut t = Talking::new();
    let works = (1..=1).map(|n| (ItemNumber(n), WorkNumber(n))).collect();
    t.said(1, Who::Owner, 0, "First item.", 10);
    assert_eq!(t.talks.listed(&works).expect("listed").len(), 1);
    let file = Connection::open(t._db.path.as_path()).expect("the database opens");
    file.pragma_update(None, "foreign_keys", "OFF")
        .expect("the foreign keys are let be");
    file.execute_batch("DELETE FROM items")
        .expect("the items are removed by hand");
    match t.talks.listed(&works) {
        Err(Fault::Value { table, message }) => {
            assert_eq!(table, "item_talk");
            assert_eq!(message, "the talk of item 1 is of an item the store does not hold");
        }
        other => panic!("not a fault of a value: {other:?}"),
    }
}

// A page of the talk of an item whose work the store does not hold is a fault naming the item, not an item with no talk
// and not the author of a message guessed. The rows are made to disagree by hand, since the engine adds an item with its
// work. Fails where the page is read with no work, or says there is no item.
#[test]
fn a_page_of_an_item_with_no_work_is_a_fault_and_not_an_empty_talk() {
    let mut t = Talking::new();
    t.said(1, Who::Owner, 0, "First item.", 10);
    assert_eq!(
        t.talks
            .part(ItemNumber(1), None, 8)
            .expect("read")
            .expect("the item")
            .latest,
        1
    );
    let file = Connection::open(t._db.path.as_path()).expect("the database opens");
    file.pragma_update(None, "foreign_keys", "OFF")
        .expect("the foreign keys are let be");
    file.execute_batch("DELETE FROM works")
        .expect("the works are removed by hand");
    match t.talks.part(ItemNumber(1), None, 8) {
        Err(Fault::Value { table, message }) => {
            assert_eq!(table, "works");
            assert_eq!(message, "the item #1 has no work");
        }
        other => panic!("not a fault of a value: {other:?}"),
    }
}

// Reference: the table of the follows in db/schema.sql, which keeps `talked` as a cause: the follow the owner's word
// makes is kept with that cause and its baseline, and loads back as it was. Fails where the store refuses the cause, or
// reads it back as another.
#[test]
fn the_follow_the_owners_word_makes_is_kept_with_its_cause() {
    let mut t = Talking::new();
    t.said(1, Who::Owner, 0, "Is it done?", 10);
    let work = t.store.load(WorkNumber(1)).expect("the work loads");
    let [follow] = work.records.follows.as_slice() else {
        panic!("one follow is kept: {:?}", work.records.follows);
    };
    assert_eq!(follow.cause, FollowCause::Talked);
    assert_eq!(follow.baseline, Some(follow.at));
    assert!(work.records.followed());
}
