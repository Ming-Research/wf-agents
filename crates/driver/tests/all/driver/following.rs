//! What the owner follows and has cleared in a work's item is kept by the driver as the work's records, and stays as it
//! is when the driver opens again on the same store: what is new, whether the item is followed, and each clear.

use decide::{BlockId, FollowCause, Heard, Outsider};
use driver::news::{self, Section};
use engine::Event;
use work::talk::Who as Side;

use super::*;

/// The owner's page or the command line writes the opinions, a block the card of this test shows.
fn opinion(content: &str) -> Event {
    Event::Wrote {
        block: "opinions".into(),
        by: Outsider::Person,
        content: content.to_string(),
        matters: true,
        value: None,
    }
}

/// What is new in the work's item, the card showing the opinions alone and no cell having words.
fn news(h: &H, work: WorkNumber) -> news::News {
    let kept = h.d().work(work).expect("the work is there");
    news::news(kept.work, &[flow::CardEntry::Datum(BlockId::from("opinions"))], &[])
}

// Reference: the records the engine keeps are the store's rows, which a driver opened anew reads whole (principle
// state-from-records). Following, clearing and unfollowing, with a restart after each, give the same news as the same
// steps without one, and what was written before a follow or up to a clear is not new again after the restart.
#[test]
fn a_follow_a_clear_and_an_unfollow_are_the_same_after_the_driver_opens_again() {
    let mut h = H::new();
    let (_, work) = h.add(new_item("a", &[], "judged"));
    h.on(work, opinion("one"));
    let before = news(&h, work);
    assert!(!before.followed && before.sections.is_empty(), "{before:?}");
    h.on(
        work,
        Event::Followed {
            added: false,
            why: Some("I want to watch it.".to_string()),
        },
    );
    assert!(
        news(&h, work).sections.is_empty(),
        "what stood before a follow asked for later is read"
    );
    h.on(work, opinion("two"));
    let followed = news(&h, work);
    assert_eq!(
        followed.sections,
        [Section {
            block: BlockId::from("opinions"),
            // The version written before the follow, at place 3, is the one read: the follow's baseline is the read point.
            read: Some(decide::Seq(3))
        }]
    );
    h.reopen();
    assert_eq!(news(&h, work), followed, "a restart changed what is new");
    // Cleared up to what was seen, then written again: the one version written after is new, the same after a restart.
    h.on(work, Event::Cleared { upto: followed.seen });
    assert!(news(&h, work).sections.is_empty());
    h.on(work, opinion("three"));
    let again = news(&h, work);
    assert_eq!(again.sections.len(), 1, "{again:?}");
    h.reopen();
    assert_eq!(news(&h, work), again, "a restart changed what is new after a clear");
    h.on(work, Event::Cleared { upto: again.seen });
    h.on(
        work,
        Event::Unfollowed {
            why: Some("Done with it.".to_string()),
        },
    );
    h.reopen();
    let last = news(&h, work);
    assert!(!last.followed && last.sections.is_empty(), "{last:?}");
    let kept = h.d().work(work).expect("the work is there");
    let records = &kept.work.records;
    assert_eq!(records.clears.len(), 2, "each clear is one entry");
    let causes: Vec<(bool, FollowCause)> = records.follows.iter().map(|f| (f.followed, f.cause.clone())).collect();
    assert_eq!(
        causes,
        [
            (
                true,
                FollowCause::Asked {
                    why: Some("I want to watch it.".to_string())
                }
            ),
            (
                false,
                FollowCause::Asked {
                    why: Some("Done with it.".to_string())
                }
            )
        ]
    );
}

/// The owner or the architect says this in the work's item's talk, as having read it up to this message.
fn says(who: Side, after: u64, text: &str) -> Event {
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

// Reference: #556 and #696 as the owner settled them, and principle state-from-records: the owner's word in an item's
// talk follows the item, the architect's answer is one unread message in it, the owner's mark reads it, and each stays
// so when the driver opens again on the same store, the messages with their numbers. Fails where the owner's word
// follows nothing or is unread to the owner, where the answer is not unread or stays unread after the mark, or where a
// restart changes any of it.
#[test]
fn the_owners_word_follows_the_item_and_the_architects_answer_is_unread_until_marked_across_a_restart() {
    let mut h = H::new();
    let (_, work) = h.add(new_item("a", &[], "judged"));
    h.on(work, says(Side::Owner, 0, "Why is it paused?"));
    let asked = news(&h, work);
    assert!(asked.followed, "the owner's word followed nothing");
    assert!(asked.unread.is_empty(), "the owner's own word is unread: {asked:?}");
    h.on(work, says(Side::Architect, 1, "It waits for item 4."));
    let answered = news(&h, work);
    assert_eq!(answered.unread, [Heard::Talk { n: 2 }]);
    h.reopen();
    assert_eq!(news(&h, work), answered, "a restart changed what is new");
    let kept = h.d().work(work).expect("the work is there");
    let talk: Vec<(u64, Side, u64, &str)> = (kept.work.talked.iter())
        .map(|t| (t.n, t.who.clone(), t.after, t.text.as_str()))
        .collect();
    assert_eq!(
        talk,
        [
            (1, Side::Owner, 0, "Why is it paused?"),
            (2, Side::Architect, 1, "It waits for item 4.")
        ]
    );
    h.on(
        work,
        Event::Marked {
            of: Heard::Talk { n: 2 },
            read: true,
        },
    );
    assert!(news(&h, work).unread.is_empty(), "the mark left the answer unread");
    h.reopen();
    assert!(
        news(&h, work).unread.is_empty(),
        "a restart made the answer unread again"
    );
    h.on(
        work,
        Event::Marked {
            of: Heard::Talk { n: 2 },
            read: false,
        },
    );
    h.reopen();
    assert_eq!(
        news(&h, work).unread,
        [Heard::Talk { n: 2 }],
        "a restart lost the mark of unread"
    );
    let kept = h.d().work(work).expect("the work is there");
    let causes: Vec<FollowCause> = kept.work.records.follows.iter().map(|f| f.cause.clone()).collect();
    assert_eq!(causes, [FollowCause::Talked]);
}
