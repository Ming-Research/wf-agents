//! What the owner follows and has cleared in a work's item is kept by the driver as the work's records, and stays as it
//! is when the driver opens again on the same store: what is new, whether the item is followed, and each clear.

use decide::{BlockId, FollowCause, Outsider};
use driver::unread::{self, Region};
use engine::Event;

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
fn news(h: &H, work: WorkNumber) -> unread::News {
    let kept = h.d().work(work).expect("the work is there");
    unread::news(kept.work, &[BlockId::from("opinions")], &[])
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
    assert!(!before.followed && before.regions.is_empty(), "{before:?}");
    h.on(
        work,
        Event::Followed {
            added: false,
            why: Some("I want to watch it.".to_string()),
        },
    );
    assert!(
        news(&h, work).regions.is_empty(),
        "what stood before a follow asked for later is read"
    );
    h.on(work, opinion("two"));
    let followed = news(&h, work);
    assert_eq!(
        followed.regions,
        [Region::Section {
            block: BlockId::from("opinions")
        }]
    );
    h.reopen();
    assert_eq!(news(&h, work), followed, "a restart changed what is new");
    // Cleared up to what was seen, then written again: the one version written after is new, the same after a restart.
    h.on(work, Event::Cleared { upto: followed.seen });
    assert!(news(&h, work).regions.is_empty());
    h.on(work, opinion("three"));
    let again = news(&h, work);
    assert_eq!(again.regions.len(), 1, "{again:?}");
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
    assert!(!last.followed && last.regions.is_empty(), "{last:?}");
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
