//! The limit of an exchange of agent messages: what counts as going back and forth, and what is one backlog delivered
//! over several rounds.

use std::num::NonZeroU32;

use super::*;

/// The research, taking the messages of other agents to its line, so many a round, with this limit of its exchanges,
/// its first run done.
fn hearing_with(most: u32, limit: u32) -> World {
    let mut research = cell("research", &["brief", "messages"], &["plan"]);
    research.told_at_most = [("messages".into(), NonZeroU32::new(most).expect("at least one"))].into();
    research.limit = limit;
    // Rounds that only ask for calls have a limit of their own, kept out of the way here.
    research.calls = 10;
    let mut w = World::with_gate(vec![research]);
    w.written_outside("messages", "conversation");
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    w
}

/// [`hearing_with`] one a round and a limit of three.
fn hearing() -> World {
    hearing_with(1, 3)
}

/// Runs the research for the message waiting for it, which it deals with.
fn hear(w: &mut World) {
    w.start("research");
    w.finish_dealing("research", &["messages"], &[]);
}

fn assert_waits_for_the_exchange(w: &World) {
    let waits = w.decide();
    assert!(
        matches!(
            &waits,
            Decision::Wait { on, .. } if matches!(on.as_slice(), [Waited::Exchange { runs: 3, .. }])
        ),
        "{waits:?}"
    );
}

// Decision every-way-round-has-a-limit: the limit stops agents writing back and forth. Messages all written before the
// line was given the first of them answer nothing it did, however many rounds deliver them. Fails where each round of
// the backlog counts, and the fourth message waits for a person.
#[test]
fn a_backlog_delivered_over_more_rounds_than_the_limit_waits_for_nobody() {
    let mut w = hearing();
    for _ in 0..5 {
        w.architect_says("messages");
    }
    for _ in 0..5 {
        hear(&mut w);
    }
    assert_eq!(w.decide(), resting());
}

// The same limit, of a sender that writes back each time the line is given a message, its replies queued behind an
// older message: each reply answers what the line was given two rounds before, so six rounds hold three exchanges.
// Fails where the backlog's rounds count, stopping the work early, or hide the replies, never stopping it.
#[test]
fn replies_behind_a_backlog_still_reach_the_limit() {
    let mut w = hearing();
    w.architect_says("messages");
    w.architect_says("messages");
    for _ in 0..6 {
        w.start("research");
        w.architect_says("messages");
        w.finish_dealing("research", &["messages"], &[]);
    }
    assert_waits_for_the_exchange(&w);
}

// A reply written after the line was first given a message, but before the run that deals with that message began, as
// one sent while a tool ran. Fails where only what is written after the dealing run began counts.
#[test]
fn a_reply_written_between_a_messages_first_round_and_the_round_that_deals_with_it_counts() {
    let mut w = hearing();
    w.architect_says("messages");
    for _ in 0..3 {
        w.start("research");
        w.architect_says("messages");
        w.finish_dealing("research", &[], &[]);
        hear(&mut w);
    }
    assert_waits_for_the_exchange(&w);
}

// One batch handled over several rounds that ask for tools, a message written during each: it was handled once. Fails
// where each round that was given the batch and dealt with nothing counts, and the next message waits for a person.
#[test]
fn a_batch_handled_over_rounds_that_ask_for_tools_counts_once() {
    let mut w = hearing_with(3, 3);
    w.architect_says("messages");
    for _ in 0..3 {
        w.start("research");
        let call = w.asks("research", None);
        w.architect_says("messages");
        w.done(call);
    }
    hear(&mut w);
    hear(&mut w);
    assert_eq!(w.decide(), resting());
}

// A message put into a round that only asked for a tool was given to the line there, so a reply written after it counts,
// though the run that deals with the message began after the reply. Fails where only what a run starts with is taken to
// be given, and the two go back and forth for ever.
#[test]
fn a_reply_to_a_message_put_into_a_round_that_did_not_deal_with_it_counts() {
    let mut w = hearing_with(1, 1);
    w.person_writes("brief");
    w.start("research");
    let message = w.architect_says("messages");
    w.put_in("research", "messages", message);
    let call = w.asks_dealing("research", &["brief"], None);
    w.architect_says("messages");
    w.done(call);
    hear(&mut w);
    let waits = w.decide();
    assert!(
        matches!(&waits, Decision::Wait { on, .. } if matches!(on.as_slice(), [Waited::Exchange { runs: 1, .. }])),
        "{waits:?}"
    );
}

// A message put into a round of other work, with the one behind it written before it was put in: the two are one
// backlog. Fails where the put-in counts whatever was written when.
#[test]
fn a_message_put_into_a_round_of_other_work_ahead_of_an_older_one_counts_for_nothing() {
    let mut w = hearing_with(1, 1);
    w.person_writes("brief");
    w.start("research");
    let message = w.architect_says("messages");
    w.architect_says("messages");
    w.put_in("research", "messages", message);
    w.finish_dealing("research", &["brief", "messages"], &[]);
    hear(&mut w);
    assert_eq!(w.decide(), resting());
}

// Messages written while the line's first batch was held over rounds that ask for tools, then delivered three a round:
// they answer at most that first batch, so they are one exchange, however many rounds deliver them. Fails where the
// delivering rounds each count, and the tenth message waits for a person.
#[test]
fn messages_written_during_rounds_that_ask_for_tools_and_delivered_three_a_round_wait_for_nobody() {
    let mut w = hearing_with(3, 3);
    w.architect_says("messages");
    for _ in 0..3 {
        w.start("research");
        let call = w.asks("research", None);
        for _ in 0..3 {
            w.architect_says("messages");
        }
        w.done(call);
    }
    for _ in 0..4 {
        hear(&mut w);
    }
    assert_eq!(w.decide(), resting());
}

// A sender that writes twice for each message the line is given: the queue only grows, and each message waits longer
// behind it. The first is answered by the second and third, the second by the fourth and fifth, the fourth by the eighth,
// which is the third reply of its chain: the seven before it are delivered and it waits. Fails where rounds are counted
// whatever answers what, stopping sooner, or only a reply to the latest delivery counts, never stopping.
#[test]
fn a_sender_writing_twice_for_each_delivery_stops_at_the_third_reply_of_a_chain() {
    let mut w = hearing();
    w.architect_says("messages");
    for _ in 0..7 {
        w.start("research");
        w.architect_says("messages");
        w.architect_says("messages");
        w.finish_dealing("research", &["messages"], &[]);
    }
    assert_waits_for_the_exchange(&w);
}
