//! The conversation in the work's item, as the loop keeps it (decision
//! an-items-conversation-holds-every-message-of-its-participants): each message is an entry of its own, at a place in
//! the order of what happened to the work, numbered within the talk; the owner's word follows the item; and nothing of
//! it changes what the work is to do.

use decide::FollowCause;
use work::talk::Who as Side;

use super::*;

/// What the side says, as having read the talk up to this message.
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

// Reference: the meaning of a message in db/schema.sql and crate `work`, module `talk`: messages are numbered within the
// talk from one, each at a place of its own that the next entry follows, and say who said them and how far into the talk
// they had read. Fails where a message takes no place, shares one, or is numbered otherwise, or where it changes what the
// deciding code decides.
#[test]
fn each_message_is_numbered_in_the_talk_at_a_place_of_its_own_and_changes_nothing_the_work_does() {
    let (mut w, ..) = W::requested();
    let decided = w.decision();
    let before = w.work.tick();
    w.on(says(Side::Architect, 0, "Which goes first?"));
    w.on(says(Side::Architect, 0, "And the title?"));
    assert_eq!(w.decision(), decided, "a message changed what the work does");
    let kept: Vec<(u64, Side, u64, &str)> = (w.work.talked.iter())
        .map(|t| (t.n, t.who.clone(), t.after, t.text.as_str()))
        .collect();
    assert_eq!(
        kept,
        [
            (1, Side::Architect, 0, "Which goes first?"),
            (2, Side::Architect, 0, "And the title?")
        ]
    );
    let places: Vec<Seq> = w.work.talked.iter().map(|t| t.at).collect();
    assert_eq!(places, [before, Seq(before.0 + 1)], "each message takes the next place");
    assert_eq!(w.work.tick(), Seq(before.0 + 2));
    // Each is a thing that happened, at the time the clock gave it.
    let times: Vec<Option<Time>> = places.iter().map(|at| w.work.time_of(*at)).collect();
    assert_eq!(times, [Some(Time(START + 1000)), Some(Time(START + 2000))]);
}

// Reference: #556 as the owner settled it: when the owner says something in an item's talk, the item becomes followed,
// from then on, so that what the architect answers is new; one followed already keeps the follow that stands, and the
// architect's words follow nothing. Fails where the architect's message follows the item, where the owner's does not,
// or where it moves the baseline of a follow that stands.
#[test]
fn the_owners_word_follows_the_item_from_then_on_and_the_architects_follows_nothing() {
    let (mut w, ..) = W::requested();
    w.on(says(Side::Architect, 0, "A question first."));
    assert!(
        w.work.records.follows.is_empty(),
        "the architect's word followed the item"
    );
    w.on(says(Side::Owner, 1, "The answer."));
    let [follow] = w.work.records.follows.as_slice() else {
        panic!("one follow is kept: {:?}", w.work.records.follows);
    };
    let said = w.work.talked.last().expect("the owner's message").at;
    assert!(follow.followed);
    assert_eq!(follow.cause, FollowCause::Talked);
    assert!(follow.at > said, "the follow comes after the words it follows from");
    assert_eq!(
        follow.baseline,
        Some(follow.at),
        "what is new begins where the follow does"
    );
    // Said again, the follow that stands is kept as it is.
    w.on(says(Side::Owner, 1, "One more thing."));
    assert_eq!(w.work.records.follows.len(), 1);
    // Unfollowed, the owner's next word follows it anew, from there.
    w.on(Event::Unfollowed { why: None });
    w.on(says(Side::Owner, 1, "Back to it."));
    let latest = w.work.records.follow().expect("a follow stands");
    assert!(latest.followed);
    assert_eq!(latest.cause, FollowCause::Talked);
    assert_eq!(latest.baseline, Some(latest.at));
    assert_eq!(w.work.records.follows.len(), 3);
}

// Reference: the refusals of a message as the event documents them: one that says nothing, and one said as having read
// more than the talk holds, are refused, and the work is as it was. Fails where either is kept, takes a place or follows
// the item.
#[test]
fn a_message_that_says_nothing_or_reads_past_the_talk_is_refused_and_keeps_nothing() {
    let (mut w, ..) = W::requested();
    assert_eq!(w.refused(says(Side::Owner, 0, "  \n ")), Refused::SaysNothing);
    assert_eq!(
        w.refused(says(Side::Owner, 1, "Hello.")),
        Refused::ReadTooFar { after: 1, latest: 0 }
    );
    w.on(says(Side::Architect, 0, "Hello."));
    assert_eq!(
        w.refused(says(Side::Owner, 2, "Hello.")),
        Refused::ReadTooFar { after: 2, latest: 1 }
    );
    w.on(says(Side::Owner, 1, "Hello back."));
    assert_eq!(w.work.talked.len(), 2);
}

#[test]
fn a_talk_answer_keeps_its_exact_question_and_leaves_the_work_as_it_stood() {
    let (mut w, ..) = W::requested();
    let decision = w.decision();
    let ask = |name: &str| Event::AskedInTalk {
        question: work::talk::ItemQuestion {
            version: 1,
            ask: format!("Which approach should {name} use?"),
            options: vec![
                work::Way {
                    does: "Use one case".into(),
                    follows: "The follow-up covers one case.".into(),
                }
                .into(),
                work::Way {
                    does: "Use two cases".into(),
                    follows: "The follow-up covers both cases.".into(),
                }
                .into(),
            ],
            recommends: 1,
            why: "One case is still open.".into(),
            pause: None,
        },
    };
    w.on(ask("the first item"));
    w.on(ask("the second item"));
    w.on(says(Side::Owner, 2, "Which case is open?"));
    assert!(w.work.item_answers.is_empty());
    let choose = |version, option| Event::AnsweredInTalk {
        message: 1,
        version,
        option,
    };
    assert_eq!(
        w.refused(choose(2, 1)),
        Refused::NotTheLatest {
            question: "1".into(),
            version: 2,
            latest: Some(1)
        }
    );
    assert_eq!(
        w.refused(choose(1, 0)),
        Refused::NotAnOption {
            question: "1".into(),
            option: 0
        }
    );
    w.on(choose(1, 1));
    w.on(choose(1, 1));
    assert_eq!(w.work.item_answers.len(), 1);
    assert_eq!(work::talk::answer(&w.work, 1, 1).unwrap().option, 1);
    assert!(work::talk::answer(&w.work, 2, 1).is_none());
    assert_eq!(w.decision(), decision);
}

#[test]
fn a_direction_question_replacing_a_mark_cannot_answer_a_later_paused_interval() {
    let (mut w, ..) = W::requested();
    let pause = |waits_on_owner| Event::Paused {
        by: decide::Pauser::Person,
        why: Some("Waiting for a direction.".to_string()),
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner,
    };
    w.on(pause(true));
    let first = decide::owner_hold(&w.work.records).unwrap().at;
    let question = work::talk::ItemQuestion {
        version: 1,
        ask: "Which direction should the study take?".to_string(),
        options: vec![
            work::Way {
                does: "Study one".to_string(),
                follows: "One case is covered.".to_string(),
            }
            .into(),
            work::Way {
                does: "Study both".to_string(),
                follows: "Both cases are covered.".to_string(),
            }
            .into(),
        ],
        recommends: 1,
        why: "One case is open.".to_string(),
        pause: None,
    };
    w.on(Event::AskedAtPause {
        question: question.clone(),
        replaces: Some(first),
        by: work::Actor::Owner,
    });
    assert!(decide::owner_wait_before(&w.work.records, None).is_none());
    w.on(Event::Resumed);
    w.on(pause(true));
    let second = decide::owner_wait_before(&w.work.records, None).unwrap().at;
    assert!(second > first);
    assert_eq!(
        w.refused(Event::AskedAtPause {
            question,
            replaces: Some(first),
            by: work::Actor::Owner
        }),
        Refused::OwnerWaitChanged
    );
    assert_eq!(
        w.refused(Event::AnsweredInTalk {
            message: 1,
            version: 1,
            option: 1
        }),
        Refused::OwnerWaitChanged
    );
    assert_eq!(decide::owner_wait_before(&w.work.records, None).unwrap().at, second);
    assert!(w.work.item_answers.is_empty());
}

// Reference: the conversation needs no running work (decision
// an-items-conversation-holds-every-message-of-its-participants): a work that has ended takes a message, and the
// owner's word follows its item as it would one going on. Fails where an ended work refuses a message or keeps no
// follow for the owner's.
#[test]
fn a_work_that_has_ended_takes_a_message_and_the_owners_word_follows_its_item() {
    let (mut w, ..) = W::requested();
    w.on(Event::Cancelled { why: None });
    assert!(w.work.records.cancelled().is_some());
    w.on(says(Side::Owner, 0, "Why was it cancelled?"));
    assert_eq!(w.work.talked.len(), 1);
    assert!(w.work.records.followed());
    assert!(w.work.records.cancelled().is_some(), "the cancel still stands");
}
