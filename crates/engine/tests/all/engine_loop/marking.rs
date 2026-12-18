//! What the owner has read of an item's conversation, as the loop keeps it (decision
//! the-owners-reading-of-a-conversation-is-kept-message-by-message): a mark is an entry of its own, once, of a message
//! the work has, in an item that is followed; the owner's message to a line follows the item as their words to the
//! architect do; and nothing of it changes what the work is to do.

use decide::{FollowCause, Heard};
use engine::spoken::To;
use work::talk::Who as Side;

use super::questions::researching;
use super::*;

/// The owner or the architect says this in the talk, having read all of it.
fn says(w: &mut W, who: Side, text: &str) {
    let after = work::talk::latest(&w.work);
    w.on(Event::Talked {
        to: if who == work::talk::Who::Owner {
            work::talk::Who::Architect
        } else {
            work::talk::Who::Owner
        },
        who,
        after,
        text: text.to_string(),
    });
}

fn mark(of: Heard, read: bool) -> Event {
    Event::Marked { of, read }
}

// Reference: the owner's choice in #696 (background, point 3): a mark sets a message read or unread, and one that
// leaves the message as it stands is no entry. Fails where a mark of what stands adds an entry, where a mark changes
// what the work does, or where the entry is not kept with the message it names.
#[test]
fn a_mark_is_kept_once_and_a_mark_of_what_stands_adds_nothing_and_changes_nothing_the_work_does() {
    let (mut w, ..) = W::requested();
    says(&mut w, Side::Architect, "Which goes first?");
    w.on(Event::Followed { added: true, why: None });
    let talk = Heard::Talk { n: 1 };
    let decided = w.decision();
    // An item added followed has read nothing, so the message stands unread: marking it so adds nothing.
    let place = w.work.records.next_place();
    w.on(mark(talk.clone(), false));
    assert!(w.work.records.read_marks.is_empty());
    assert_eq!(w.work.records.next_place(), place);
    w.on(mark(talk.clone(), true));
    w.on(mark(talk.clone(), true));
    assert_eq!(w.decision(), decided, "a mark changed what the work does");
    let [kept] = w.work.records.read_marks.as_slice() else {
        panic!("one mark is kept: {:?}", w.work.records.read_marks);
    };
    assert_eq!((&kept.of, kept.read), (&talk, true));
    w.on(mark(talk.clone(), false));
    assert_eq!(w.work.records.read_marks.len(), 2, "the mark back to unread is another");
}

// Reference: the event's documentation: a mark of an item that is not followed, and a mark of a message the work does
// not have, are refused and keep nothing. Fails where either is kept, or is refused for the other's reason.
#[test]
fn a_mark_of_an_item_not_followed_and_one_of_a_message_there_is_not_are_refused_and_keep_nothing() {
    let (mut w, ..) = W::requested();
    says(&mut w, Side::Architect, "Which goes first?");
    assert_eq!(w.refused(mark(Heard::Talk { n: 1 }, true)), Refused::NotFollowed);
    says(&mut w, Side::Owner, "This one.");
    assert!(w.work.records.followed(), "the owner's word follows the item");
    // The owner's own message is no message to read, nor is a number past the talk, nor a reply of no block.
    for of in [
        Heard::Talk { n: 2 },
        Heard::Talk { n: 3 },
        Heard::Reply {
            block: "request".into(),
            at: Seq(1),
        },
    ] {
        assert_eq!(w.refused(mark(of, false)), Refused::NoSuchMessage);
    }
    assert!(w.work.records.read_marks.is_empty());
}

// Reference: the tree's decision an-items-conversation-holds-every-message-of-its-participants, that the conversation
// needs no running work: a work that has ended takes a mark. Fails where an ended work refuses it.
#[test]
fn a_work_that_has_ended_takes_a_mark() {
    let (mut w, ..) = W::requested();
    says(&mut w, Side::Architect, "Which goes first?");
    w.on(Event::Followed { added: true, why: None });
    w.on(Event::Cancelled { why: None });
    w.on(mark(Heard::Talk { n: 1 }, true));
    assert_eq!(w.work.records.read_marks.len(), 1);
    assert!(w.work.records.cancelled().is_some(), "the cancel still stands");
}

// Reference: the owner's choice in #696 (background, point 4, and the plan's follow on words): what the owner says to a
// cell, a message to its line in the item's talk, follows the item, from then on, as their words to the architect do;
// one followed already keeps the follow that stands. Fails where the message follows nothing, or moves the baseline of a
// follow that stands.
#[test]
fn the_owners_message_to_a_line_follows_the_item_from_then_on_and_one_followed_already_keeps_its_follow() {
    let (mut w, ..) = researching();
    assert!(w.work.records.follows.is_empty());
    w.on(Event::Said {
        to: To::Cell("research".into()),
        words: "Mind the cost.".to_string(),
    });
    // The owner's message is a message of the item's talk, which the engine then writes into the line's owner messages.
    let said = w.work.talked.last().expect("the owner's message is in the talk").at;
    let [follow] = w.work.records.follows.as_slice() else {
        panic!("one follow is kept: {:?}", w.work.records.follows);
    };
    assert!(follow.followed);
    assert_eq!(follow.cause, FollowCause::Talked);
    assert!(follow.at > said, "the follow comes after the message it follows from");
    assert_eq!(follow.baseline, Some(follow.at));
    w.on(Event::Said {
        to: To::Cell("research".into()),
        words: "And be quick.".to_string(),
    });
    assert_eq!(
        w.work.records.follows.len(),
        1,
        "the follow that stands is kept as it is"
    );
    // Followed by the owner's asking, the message keeps that follow.
    let (mut other, ..) = researching();
    other.on(Event::Followed {
        added: false,
        why: None,
    });
    other.on(Event::Said {
        to: To::Cell("research".into()),
        words: "Mind the cost.".to_string(),
    });
    let [asked] = other.work.records.follows.as_slice() else {
        panic!("one follow is kept: {:?}", other.work.records.follows);
    };
    assert_eq!(asked.cause, FollowCause::Asked { why: None });
}

// Reference: the owner's choice in #696 (background, point 4): a line's reply is a message of the item's talk that is
// unread until marked, and the owner's later message to the line reads it. Fails where a mark of a reply the work has
// is refused, or where a reply the owner's later message reads is marked again as if it stood unread.
#[test]
fn a_reply_of_a_line_is_marked_by_its_number_and_read_by_the_owners_later_message() {
    let (mut w, _) = researching();
    w.on(Event::Said {
        to: To::Cell("research".into()),
        words: "Mind the cost.".to_string(),
    });
    let after = work::talk::latest(&w.work);
    w.on(Event::Talked {
        who: Side::Line("main".into()),
        to: Side::Owner,
        after,
        text: "Minded.".to_string(),
    });
    let reply = Heard::Talk {
        n: work::talk::latest(&w.work),
    };
    assert!(!work::conversation::is_read(&w.work, &reply), "a new reply is unread");
    w.on(mark(reply.clone(), true));
    assert!(work::conversation::is_read(&w.work, &reply));
    w.on(mark(reply.clone(), false));
    assert!(!work::conversation::is_read(&w.work, &reply));
    // The owner's message to the line after the reply reads it, and a mark of unread after it stays.
    w.on(Event::Said {
        to: To::Cell("research".into()),
        words: "Thanks.".to_string(),
    });
    assert!(work::conversation::is_read(&w.work, &reply));
    let marks = w.work.records.read_marks.len();
    w.on(mark(reply.clone(), true));
    assert_eq!(
        w.work.records.read_marks.len(),
        marks,
        "a mark of what stands added an entry"
    );
    w.on(mark(reply.clone(), false));
    assert!(!work::conversation::is_read(&w.work, &reply));
}
