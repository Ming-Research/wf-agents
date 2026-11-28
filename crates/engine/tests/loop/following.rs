//! Whether the owner follows the work's item, and what they have cleared of it, are kept in the records (decisions
//! an-item-is-followed-until-the-owner-says-not and the-engine-keeps-what-the-owner-cleared): each is an entry of its own,
//! once, and changes nothing the work is to do. Which channel a request came by is kept beside the entry it made.

use decide::{Channel, FollowCause};

use super::*;

#[test]
fn a_follow_is_kept_once_with_its_baseline_and_changes_nothing_the_work_does() {
    let (mut w, ..) = W::requested();
    let decided = w.decision();
    w.on(Event::Followed {
        added: false,
        why: Some("It is the owner's to watch.".into()),
    });
    assert_eq!(w.decision(), decided, "following changed what the work does");
    let [follow] = w.work.records.follows.as_slice() else {
        panic!("one follow is kept: {:?}", w.work.records.follows);
    };
    assert!(follow.followed);
    assert_eq!(
        follow.cause,
        FollowCause::Asked {
            why: Some("It is the owner's to watch.".into())
        }
    );
    assert_eq!(
        follow.baseline,
        Some(follow.at),
        "what is new begins where the follow does"
    );
    // Followed again, it is kept no more: the entry that stands keeps its baseline.
    let place = w.work.records.next_place();
    w.on(Event::Followed {
        added: false,
        why: None,
    });
    assert_eq!(w.work.records.follows.len(), 1);
    assert_eq!(
        w.work.records.next_place(),
        place,
        "a follow of what is followed took a place"
    );
}

#[test]
fn an_item_added_followed_has_no_baseline_so_that_all_its_text_is_new() {
    let mut w = W::new();
    w.on(Event::Followed { added: true, why: None });
    let [follow] = w.work.records.follows.as_slice() else {
        panic!("one follow is kept");
    };
    assert_eq!(follow.cause, FollowCause::Added);
    assert_eq!(follow.baseline, None);
    assert_eq!(w.work.records.baseline(), None, "nothing is read");
}

#[test]
fn an_unfollow_is_kept_once_and_what_is_not_followed_is_not_unfollowed() {
    let (mut w, ..) = W::requested();
    let place = w.work.records.next_place();
    w.on(Event::Unfollowed { why: None });
    assert!(
        w.work.records.follows.is_empty(),
        "an unfollow of what is not followed was kept"
    );
    assert_eq!(w.work.records.next_place(), place);
    w.on(Event::Followed {
        added: false,
        why: None,
    });
    assert!(w.work.records.followed());
    w.on(Event::Unfollowed {
        why: Some("Done with it.".into()),
    });
    w.on(Event::Unfollowed { why: None });
    assert!(!w.work.records.followed());
    assert_eq!(w.work.records.follows.len(), 2);
    // Followed anew it begins from where it is followed again.
    w.on(Event::Followed {
        added: false,
        why: None,
    });
    let latest = w.work.records.follow().expect("a follow stands");
    assert_eq!(latest.baseline, Some(latest.at));
}

#[test]
fn a_clear_is_kept_by_the_place_it_clears_up_to_and_a_clear_of_what_is_cleared_adds_nothing() {
    let (mut w, write, _) = W::requested();
    w.returns(write, hands_in(&[("text", None)]));
    let wrote = w.last_finished();
    let decided = w.decision();
    w.on(Event::Cleared { upto: wrote });
    assert_eq!(w.decision(), decided, "clearing changed what the work does");
    let [cleared] = w.work.records.clears.as_slice() else {
        panic!("one clear is kept: {:?}", w.work.records.clears);
    };
    assert_eq!(cleared.upto, wrote);
    assert!(
        cleared.at > wrote,
        "the clear is an entry of its own, after what it cleared"
    );
    assert_eq!(w.work.records.baseline(), Some(wrote));
    let place = w.work.records.next_place();
    for upto in [wrote, Seq(wrote.0 - 1)] {
        w.on(Event::Cleared { upto });
    }
    assert_eq!(w.work.records.clears.len(), 1, "what was cleared was cleared again");
    assert_eq!(w.work.records.next_place(), place);
    // A later clear is another, and the baseline is the latest place cleared.
    let (_, written) = w.person_writes("request");
    w.on(Event::Cleared { upto: written });
    assert_eq!(w.work.records.clears.len(), 2);
    assert_eq!(w.work.records.baseline(), Some(written));
}

#[test]
fn a_clear_of_a_place_the_work_has_not_reached_is_refused_and_keeps_nothing() {
    let (mut w, write, _) = W::requested();
    w.returns(write, hands_in(&[("text", None)]));
    let next = w.work.records.next_place();
    for upto in [next, Seq(next.0 + 5)] {
        let why = w.refused(Event::Cleared { upto });
        assert_eq!(why, Refused::NoSuchPlace { upto: upto.0 });
    }
    assert!(w.work.records.clears.is_empty());
}

#[test]
fn the_owner_follows_unfollows_and_clears_a_work_that_has_ended_too() {
    let (mut w, write, _) = W::requested();
    w.returns(write, hands_in(&[("text", None)]));
    w.on(Event::Cancelled {
        why: None,
        channel: None,
    });
    assert!(w.work.records.cancelled().is_some());
    w.on(Event::Followed {
        added: false,
        why: None,
    });
    let wrote = w.last_finished();
    w.on(Event::Cleared { upto: wrote });
    w.on(Event::Unfollowed { why: None });
    assert_eq!(w.work.records.follows.len(), 2);
    assert_eq!(w.work.records.clears.len(), 1);
    assert!(w.work.records.cancelled().is_some(), "the cancel still stands");
}

#[test]
fn ending_a_work_does_not_unfollow_it() {
    let (mut w, ..) = W::requested();
    w.on(Event::Followed {
        added: false,
        why: None,
    });
    w.on(Event::Cancelled {
        why: None,
        channel: None,
    });
    assert!(w.work.records.followed());
}

#[test]
fn the_channel_a_request_came_by_is_kept_with_the_entry_it_made_and_with_no_entry_where_it_names_none() {
    let (mut w, ..) = W::requested();
    let from_the_page = wrote_by("request", Some(Channel::Page));
    w.on(from_the_page);
    let page = w.last_written();
    w.on(wrote_by("request", Some(Channel::CommandLine)));
    let command = w.last_written();
    w.on(wrote_by("request", None));
    let unknown = w.last_written();
    assert_eq!(w.work.channels.get(&page), Some(&Channel::Page));
    assert_eq!(w.work.channels.get(&command), Some(&Channel::CommandLine));
    assert_eq!(w.work.channels.get(&unknown), None, "a write with no channel kept one");
    w.on(Event::Cancelled {
        why: None,
        channel: Some(Channel::Page),
    });
    let cancel = w.work.records.cancelled().expect("a cancel stands");
    assert_eq!(w.work.channels.get(&cancel), Some(&Channel::Page));
    w.on(Event::Reopened {
        why: "Wanted again.".into(),
        channel: Some(Channel::CommandLine),
    });
    let reopen = *w.work.records.reopens.last().expect("a reopen");
    assert_eq!(w.work.channels.get(&reopen), Some(&Channel::CommandLine));
}

/// A person's write of a block, which came by this channel.
fn wrote_by(block: &str, channel: Option<Channel>) -> Event {
    Event::Wrote {
        channel,
        block: block.into(),
        by: Outsider::Person,
        content: "Another request.".into(),
        matters: true,
        value: None,
    }
}
