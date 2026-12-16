//! Pause all and Start all, which are a pause of each work and its letting on: Pause all writes one batch and, for each
//! work going on, its own pause in it; Start all lets on each work whose latest pause is a batch's; and how many works
//! stand paused in a batch, by who pressed it, is what the owner's one wait and the time bar read.

use decide::Holder;
use driver::owner::Ends;
use store::Storage;

use super::*;

/// The engine's pause of a work for a failed round, which belongs to no batch.
fn failed_pause() -> Event {
    Event::Paused {
        by: Pauser::Engine,
        why: Some("a round of it failed".to_string()),
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    }
}

/// The owner's pause of a work alone.
fn owners_pause() -> Event {
    Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    }
}

#[test]
fn pause_all_writes_one_batch_and_a_pause_of_each_work_going_on_and_leaves_the_others_as_they_are() {
    let mut h = H::with_slots(flows(), 8);
    let (_, one) = h.add_let_on(new_item("one", &[], "judged"));
    let (_, two) = h.add_let_on(new_item("two", &[], "plain"));
    let (_, by_hand) = h.add_let_on(new_item("by hand", &[], "plain"));
    h.on(by_hand, owners_pause());
    let (_, merged) = h.add_let_on(new_item("merged", &[], "plain"));
    h.through(merged);
    let (_, never) = h.add(new_item("never let on", &[], "plain"));
    let hand_pause = pause_of(&h, by_hand);
    let never_pause = pause_of(&h, never);
    let rounds_before = h.d().pending();

    assert_eq!(h.pause_all(), [], "no round is given or taken back by it");
    let batches = h.reader.pause_batches().expect("the batches are read");
    assert_eq!(batches.len(), 1, "one batch for one press");
    assert_eq!(batches[0].time, Time(h.clock));
    assert_eq!(pause_of(&h, one), Some((Pauser::Person, Some(1))));
    assert_eq!(pause_of(&h, two), Some((Pauser::Person, Some(1))));
    assert_eq!(
        pause_of(&h, by_hand),
        hand_pause,
        "paused by hand already, it is left as it was"
    );
    assert_eq!(pause_of(&h, never), never_pause, "never let on, it is paused already");
    assert_eq!(pause_of(&h, merged), None, "an ended work is not paused");
    assert_eq!(h.d().paused_together().by_owner, 2);
    // Each pause says who pressed it and which batch, in the words beside the flow.
    let why = (h.d().work(one).expect("the work").work.records.pauses.iter())
        .find(|pause| pause.paused && pause.batch.is_some())
        .and_then(|pause| pause.why.clone())
        .expect("the pause says why");
    assert!(why.contains("batch 1"), "{why}");
    // The rounds under way go on: what they hand in is taken, and no round begins after it.
    assert_eq!(h.d().pending().len(), rounds_before.len());
    assert_eq!(rounds(&h.hands_in(one, &[("text", None)])), []);
    assert_eq!(h.d().held(one), Some(Holder::Pause));
}

#[test]
fn pause_all_with_no_work_going_on_writes_no_batch() {
    let mut h = H::new();
    assert_eq!(h.pause_all(), []);
    let (_, by_hand) = h.add_let_on(new_item("by hand", &[], "plain"));
    h.on(by_hand, owners_pause());
    let (_, merged) = h.add_let_on(new_item("merged", &[], "plain"));
    h.through(merged);
    h.arm(Plan::Never);
    assert_eq!(h.pause_all(), []);
    assert_eq!(h.ops(), [], "nothing is written where no work is going on");
    assert_eq!(h.reader.pause_batches().expect("the batches are read"), []);
    assert_eq!(h.d().paused_together(), driver::PausedTogether::default());
}

#[test]
fn start_all_lets_on_the_works_standing_in_any_batch_and_no_other() {
    let mut h = H::with_slots(flows(), 8);
    let numbers: Vec<WorkNumber> = (0..5)
        .map(|n| h.add_let_on(new_item(&format!("{n}"), &[], "judged")).1)
        .collect();
    let &[first, third, let_on_then_paused, let_on, ended] = numbers.as_slice() else {
        panic!("five works were added");
    };
    h.on(ended, Event::Cancelled { why: None });
    h.stops(ended);
    assert_eq!(h.pause_all(), []);
    // One is let on by hand and paused by hand again, one is let on and goes on: neither is a batch's now.
    h.let_on(let_on_then_paused);
    h.on(let_on_then_paused, owners_pause());
    h.let_on(let_on);
    // Pressed again, Pause all pauses the work let on, in a batch of its own.
    h.now();
    assert_eq!(h.pause_all(), []);
    assert_eq!(pause_of(&h, let_on), Some((Pauser::Person, Some(2))));
    // The first batch still holds the works it paused and nothing let them on, whatever came after.
    assert_eq!(pause_of(&h, first), Some((Pauser::Person, Some(1))));
    assert_eq!(pause_of(&h, third), Some((Pauser::Person, Some(1))));
    assert_eq!(h.d().paused_together().by_owner, 3);

    h.start_all();
    assert_eq!(pause_of(&h, first), None);
    assert_eq!(pause_of(&h, third), None);
    assert_eq!(pause_of(&h, let_on), None, "a later batch's work is let on too");
    assert_eq!(
        pause_of(&h, let_on_then_paused),
        Some((Pauser::Person, None)),
        "a work paused by hand since is none of the batch's"
    );
    assert_eq!(h.d().paused_together(), driver::PausedTogether::default());
    assert_eq!(h.decision(ended), Decision::Ended(End::Cancelled));
}

#[test]
fn start_all_with_no_work_standing_in_a_batch_writes_nothing() {
    let mut h = H::new();
    let (_, work) = h.add_let_on(new_item("work", &[], "plain"));
    h.on(work, owners_pause());
    h.arm(Plan::Never);
    assert_eq!(h.start_all(), []);
    assert_eq!(h.ops(), []);
    assert_eq!(pause_of(&h, work), Some((Pauser::Person, None)));
}

#[test]
fn letting_on_one_work_starts_it_alone_and_pause_all_pressed_again_pauses_it_in_a_new_batch() {
    let mut h = H::with_slots(flows(), 8);
    let (_, a) = h.add_let_on(new_item("a", &[], "plain"));
    let (_, b) = h.add_let_on(new_item("b", &[], "plain"));
    h.pause_all();
    h.let_on(a);
    assert_eq!(pause_of(&h, a), None);
    assert_eq!(
        pause_of(&h, b),
        Some((Pauser::Person, Some(1))),
        "no other work is let on"
    );
    assert_eq!(h.d().paused_together().by_owner, 1);
    h.pause_all();
    assert_eq!(pause_of(&h, a), Some((Pauser::Person, Some(2))));
    assert_eq!(pause_of(&h, b), Some((Pauser::Person, Some(1))));
    assert_eq!(h.reader.pause_batches().expect("the batches are read").len(), 2);
}

/// What the installation waits on the owner for now: how many works the one wait says stand paused, and since when.
fn installation_wait(h: &H) -> Option<(String, Time)> {
    let d = h.d();
    let waits = d.installation_waits(&d.at_once());
    assert!(waits.len() <= 1, "{waits:?}");
    waits.into_iter().next().map(|wait| {
        assert_eq!(wait.waiting.key, "batch");
        assert_eq!(wait.waiting.ends, Ends::Resume);
        (wait.waiting.why, wait.since)
    })
}

#[test]
fn the_engines_batch_is_one_wait_of_the_installation_that_falls_as_works_are_let_on_and_the_owners_is_none() {
    let mut h = H::with_slots(flows(), 8);
    let numbers: Vec<WorkNumber> = (0..3)
        .map(|n| h.add_let_on(new_item(&format!("{n}"), &[], "plain")).1)
        .collect();
    assert_eq!(installation_wait(&h), None, "nothing is paused together");
    h.reopen();
    let opened = Time(h.clock);
    let (why, since) = installation_wait(&h).expect("the engine's batch is one wait");
    assert!(why.ends_with("3."), "{why}");
    assert_eq!(since, opened);
    // No work waits on the owner for its own pause of the batch: the one wait says them all.
    let d = h.d();
    let at_once = d.at_once();
    for number in &numbers {
        let view = d.view_at(*number, &at_once).expect("the work is shown");
        let held = d.held_at(*number, &at_once);
        assert_eq!(d.waits_on_owner_at(*number, &view, held, &at_once), []);
    }
    // One work let on, one fewer stands; the last, none.
    h.let_on(numbers[0]);
    assert!(installation_wait(&h).expect("two stand").0.ends_with("2."));
    h.let_on(numbers[1]);
    h.let_on(numbers[2]);
    assert_eq!(installation_wait(&h), None);
    // The owner's batch is the owner's own: none.
    h.pause_all();
    assert_eq!(h.d().paused_together().by_owner, 3);
    assert_eq!(installation_wait(&h), None);
}

#[test]
fn the_counts_by_who_pressed_stay_right_while_both_batches_stand_and_a_pause_by_hand_is_its_works_own_wait() {
    let mut h = H::with_slots(flows(), 8);
    let numbers: Vec<WorkNumber> = (0..3)
        .map(|n| h.add_let_on(new_item(&format!("{n}"), &[], "plain")).1)
        .collect();
    // A work never let on, which the engine paused for a failed round and which rests so.
    let (_, failed) = h.add(new_item("failed", &[], "plain"));
    h.reopen();
    // The owner lets one work on and presses Pause all: that work is the owner's batch, the other two the engine's.
    h.now();
    h.let_on(numbers[0]);
    h.now();
    h.pause_all();
    let together = h.d().paused_together();
    assert_eq!((together.by_owner, together.by_engine), (1, 2));
    let (why, _) = installation_wait(&h).expect("the engine's batch stands");
    assert!(why.ends_with("2."), "{why}");
    // The engine's pause of one work for its failed round, no batch's, is that work's own wait, whatever batches stand.
    h.on(failed, failed_pause());
    let d = h.d();
    let at_once = d.at_once();
    let view = d.view_at(failed, &at_once).expect("the work is shown");
    let held = d.held_at(failed, &at_once);
    let waits = d.waits_on_owner_at(failed, &view, held, &at_once);
    assert_eq!(waits.len(), 1, "{waits:?}");
    assert_eq!(waits[0].key, "pause");
    // One work of the engine's batch let on, one stands.
    h.let_on(numbers[1]);
    let (why, _) = installation_wait(&h).expect("one work of the engine's batch stands");
    assert!(why.ends_with("1."), "{why}");
}

#[test]
fn a_work_paused_in_a_batch_is_drawn_paused_from_the_time_its_next_round_was_held_to_the_time_it_began() {
    let mut h = H::with_slots(flows(), 2);
    let (_, work) = h.add_let_on(new_item("work", &[], "judged"));
    h.pause_all();
    h.hands_in(work, &[("text", None)]);
    let held = Time(h.clock);
    h.now();
    h.start_all();
    let began = Time(h.clock);
    let d = h.d();
    let kept = d.work(work).expect("the work is there");
    let stretches = driver::time::stretches(
        &kept,
        d.retired_spans(),
        d.stop_spans(),
        &d.outside_spans(),
        Vec::new(),
        Time(h.clock),
    );
    let paused: Vec<(Time, Time)> = (stretches.iter())
        .filter(|s| s.went == work::Went::Paused)
        .map(|s| (s.from, s.until))
        .collect();
    assert_eq!(paused, [(held, began)]);
}

// Start all under a stop of the engine lets the works on and begins no round, as the stop holds every work (the
// comment of the table `stops` in db/schema.sql: while a stop stands no new agent round begins). The work let on
// before the stop is asked for begins its round, which shows that these works would begin theirs but for the stop.
#[test]
fn start_all_under_a_stop_of_the_engine_lets_the_works_on_and_begins_no_round() {
    let mut h = H::with_slots(flows(), 8);
    let (_, a) = h.add_let_on(new_item("a", &[], "plain"));
    let (_, b) = h.add_let_on(new_item("b", &[], "plain"));
    let (_, c) = h.add_let_on(new_item("c", &[], "plain"));
    h.pause_all();
    for work in [a, b, c] {
        assert_eq!(
            rounds(&h.hands_in(work, &[("text", None)])),
            [],
            "paused, no round follows"
        );
    }
    assert_eq!(
        rounds(&h.let_on(c)).len(),
        1,
        "a work let on with no stop standing begins its round"
    );
    let now = h.now();
    h.dm()
        .ask_to_stop(now, false, store::OnRestart::Held)
        .expect("the stop is kept");
    assert_eq!(rounds(&h.start_all()), [], "no round begins under the stop");
    assert_eq!(pause_of(&h, a), None);
    assert_eq!(pause_of(&h, b), None);
    assert_eq!(h.d().paused_together(), driver::PausedTogether::default());
    assert!(matches!(h.decision(a), Decision::Run { .. }), "{:?}", h.decision(a));
}

// A restart leaves what the owner paused together as the owner's: it writes a batch of the engine's only for the works
// going on, those let on since, and pauses nothing already paused (the decision pause-all-is-a-pause-of-each-work and
// the owner's wait, which is the engine's batch only).
#[test]
fn a_restart_leaves_the_owners_batch_the_owners_and_the_engines_batch_holds_only_the_works_let_on_since() {
    let mut h = H::with_slots(flows(), 8);
    let numbers: Vec<WorkNumber> = (0..3)
        .map(|n| h.add_let_on(new_item(&format!("{n}"), &[], "plain")).1)
        .collect();
    h.pause_all();
    h.reopen();
    assert_eq!(
        h.reader.pause_batches().expect("the batches are read").len(),
        1,
        "none went on: no batch"
    );
    let together = h.d().paused_together();
    assert_eq!((together.by_owner, together.by_engine), (3, 0));
    assert_eq!(installation_wait(&h), None, "the owner's batch is no wait");
    h.let_on(numbers[0]);
    h.reopen();
    assert_eq!(pause_of(&h, numbers[0]), Some((Pauser::Engine, Some(2))));
    assert_eq!(pause_of(&h, numbers[1]), Some((Pauser::Person, Some(1))));
    assert_eq!(pause_of(&h, numbers[2]), Some((Pauser::Person, Some(1))));
    let together = h.d().paused_together();
    assert_eq!((together.by_owner, together.by_engine), (2, 1));
    assert!(
        installation_wait(&h)
            .expect("the engine's batch stands")
            .0
            .ends_with("1.")
    );
}

// Two restarts with works let on between them: the engine's wait says how many stand in both batches and since the
// earlier batch, which the owner has not yet looked after.
#[test]
fn the_engines_wait_counts_the_works_of_both_batches_since_the_earlier_one() {
    let mut h = H::with_slots(flows(), 8);
    let numbers: Vec<WorkNumber> = (0..3)
        .map(|n| h.add_let_on(new_item(&format!("{n}"), &[], "plain")).1)
        .collect();
    h.reopen();
    let first = Time(h.clock);
    h.now();
    h.let_on(numbers[0]);
    h.now();
    h.reopen();
    assert_eq!(pause_of(&h, numbers[0]), Some((Pauser::Engine, Some(2))));
    assert_eq!(pause_of(&h, numbers[1]), Some((Pauser::Engine, Some(1))));
    let (why, since) = installation_wait(&h).expect("both batches stand");
    assert!(why.ends_with("3."), "{why}");
    assert_eq!(since, first, "since the earlier batch");
    let together = h.d().paused_together();
    assert_eq!((together.by_owner, together.by_engine), (0, 3));
    assert_eq!(together.engine_since, Some(first));
}

// A work that ends while it stands paused in the engine's batch leaves the count and the wait, and Start all does not
// touch it (acceptance: an ended work is none of the batch's).
#[test]
fn a_work_cancelled_while_paused_in_a_batch_leaves_the_count_and_the_wait() {
    let mut h = H::with_slots(flows(), 8);
    let numbers: Vec<WorkNumber> = (0..3)
        .map(|n| h.add_let_on(new_item(&format!("{n}"), &[], "plain")).1)
        .collect();
    h.reopen();
    assert!(installation_wait(&h).expect("three stand").0.ends_with("3."));
    h.on(numbers[0], Event::Cancelled { why: None });
    // It has not ended while the round it is stopped of has not, and stands in the batch till then.
    assert_eq!(h.d().paused_together().by_engine, 3);
    h.stops(numbers[0]);
    assert_eq!(h.d().paused_together().by_engine, 2);
    assert!(installation_wait(&h).expect("two stand").0.ends_with("2."));
    h.start_all();
    assert_eq!(h.decision(numbers[0]), Decision::Ended(End::Cancelled));
    assert_eq!(pause_of(&h, numbers[1]), None);
    assert_eq!(pause_of(&h, numbers[2]), None);
    assert_eq!(installation_wait(&h), None);
}

// The engine's pause of a work for a failed round, laid over its pause in a batch, is a pause for the work alone: Start
// all lets on the works of the batch and leaves this one for the owner, who is told by the work's own wait.
#[test]
fn start_all_leaves_a_work_the_engine_paused_for_a_failure_over_its_pause_in_a_batch() {
    let mut h = H::with_slots(flows(), 8);
    let (_, failed) = h.add_let_on(new_item("failed", &[], "plain"));
    let (_, other) = h.add_let_on(new_item("other", &[], "plain"));
    h.pause_all();
    // Its round under way ends first, as the round whose failure the pause is for does.
    assert_eq!(rounds(&h.hands_in(failed, &[("text", None)])), []);
    h.on(failed, failed_pause());
    assert_eq!(
        h.d().paused_together().by_owner,
        1,
        "the failed work is no longer a batch's"
    );
    h.start_all();
    assert_eq!(pause_of(&h, other), None);
    assert_eq!(pause_of(&h, failed), Some((Pauser::Engine, None)));
    let d = h.d();
    let at_once = d.at_once();
    let view = d.view_at(failed, &at_once).expect("the work is shown");
    let held = d.held_at(failed, &at_once);
    assert_eq!(d.waits_on_owner_at(failed, &view, held, &at_once).len(), 1);
}

// A work added paused and never let on is paused by no batch, and Start all lets on none of the sort (decision
// a-work-is-added-paused: such a work starts nothing until the owner lets it go on).
#[test]
fn start_all_does_not_start_a_work_that_was_added_paused_and_never_let_on() {
    let mut h = H::with_slots(flows(), 8);
    let (_, never) = h.add(new_item("never", &[], "plain"));
    let (_, a) = h.add_let_on(new_item("a", &[], "plain"));
    let before = pause_of(&h, never);
    h.pause_all();
    h.reopen();
    assert_eq!(pause_of(&h, never), before);
    assert_eq!(rounds(&h.start_all()), []);
    assert_eq!(pause_of(&h, never), before);
    assert_eq!(pause_of(&h, a), None);
}
