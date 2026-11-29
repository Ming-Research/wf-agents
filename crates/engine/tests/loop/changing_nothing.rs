//! What the owner asks that would change nothing of the work is refused, and leaves the work exactly as it was
//! (principle nothing-passes-for-normal): a letting on of a work no pause holds, a pause of a work that has ended, and
//! a person's block written to a work that merged. What changes something stays taken: the letting on that tries again
//! to let go of what an ended work holds, and a block written to a cancelled work, which is read once it is reopened.

use decide::{End, Pause, Room};
use engine::handle_in;

use super::*;

const MERGED: Effect = Effect::Release { end: End::Merged };

/// The owner pauses the work.
fn pause() -> Event {
    Event::Paused {
        by: Pauser::Owner,
        why: None,
        waits_for: Vec::new(),
    }
}

/// The engine pauses the work, for this reason.
fn engine_pauses() -> Event {
    Event::Paused {
        by: Pauser::Engine,
        why: Some("A round failed.".to_string()),
        waits_for: Vec::new(),
    }
}

/// A work that merged: its last cell has finished.
fn merged() -> W {
    let (mut w, write, _) = W::requested();
    w.lets_merge();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let merge = round(&w.returns(judge, hands_in(&[("verdict", Some("yes"))]))).0;
    assert_eq!(w.returns(merge, hands_in(&[("merged", None)])), vec![MERGED]);
    w
}

/// A work whose pull request was merged outside the engine.
fn merged_outside() -> W {
    let (mut w, ..) = W::requested();
    w.on(Event::MergedOutside { pull: 7, why: None });
    w
}

/// A work that was cancelled.
fn cancelled() -> W {
    let (mut w, ..) = W::requested();
    w.on(Event::Cancelled { why: None });
    w
}

#[test]
fn letting_on_a_work_no_pause_holds_is_refused_and_says_so() {
    let mut w = W::new();
    assert_eq!(w.refused(Event::Resumed), Refused::NotPaused { everything: false });
    // Paused and let on, it is let on no more: the second letting on is the one that was refused before.
    w.on(pause());
    w.on(Event::Resumed);
    assert_eq!(w.refused(Event::Resumed), Refused::NotPaused { everything: false });
    assert_eq!(w.work.records.pauses.len(), 2, "the refused letting on is not kept");
}

#[test]
fn letting_on_a_work_only_the_pause_of_everything_holds_is_refused_naming_that_pause() {
    let mut w = W::new();
    let paused = Room {
        paused: true,
        slot: true,
        turn: None,
    };
    let before = w.work.clone();
    let now = w.tick();
    let why = handle_in(&w.flow, &mut w.work, now, Event::Resumed, paused).expect_err("it is refused");
    assert_eq!(why, Refused::NotPaused { everything: true });
    assert_eq!(w.work, before);
}

#[test]
fn letting_on_a_paused_work_still_lifts_its_pause() {
    let mut w = W::new();
    w.on(pause());
    w.person_writes("request");
    let effects = w.on(Event::Resumed);
    assert_eq!(round(&effects).1, "write");
    assert!(decide::pause(&w.work.records).is_none());
}

#[test]
fn the_owner_s_pause_of_a_work_that_has_ended_is_refused_whichever_way_it_ended() {
    for (mut w, end) in [
        (cancelled(), End::Cancelled),
        (merged_outside(), End::MergedOutside),
        (merged(), End::Merged),
    ] {
        assert_eq!(w.refused(pause()), Refused::HasEnded(end));
        // The engine's own pause of a work that has ended, which a carrier may ask for, adds nothing and is no refusal.
        w.on(engine_pauses());
        assert!(w.work.records.pauses.is_empty());
    }
}

#[test]
fn the_owner_s_pause_of_a_work_that_goes_on_is_taken() {
    let mut w = W::new();
    w.on(pause());
    assert_eq!(decide::pause(&w.work.records).map(|p| p.by), Some(Pauser::Owner));
}

#[test]
fn letting_on_an_ended_work_is_refused_where_it_lets_go_of_nothing_again() {
    // The owner's pause, which stood as the work was cancelled, holds nothing back of it.
    let (mut w, ..) = W::requested();
    w.on(pause());
    w.on(Event::Cancelled { why: None });
    assert_eq!(w.refused(Event::Resumed), Refused::HasEnded(End::Cancelled));
    // The engine paused it before it was cancelled, not after: letting go did not fail.
    let (mut w, ..) = W::requested();
    w.on(engine_pauses());
    w.on(Event::Cancelled { why: None });
    assert_eq!(w.refused(Event::Resumed), Refused::HasEnded(End::Cancelled));
}

#[test]
fn letting_on_an_ended_work_whose_letting_go_failed_tries_again_even_with_the_owner_s_pause_on_top() {
    for mut w in [merged(), merged_outside_after_its_round()] {
        let why = "the worktree is locked".to_string();
        w.on(Event::NotReleased { why });
        // A work paused by the owner after that, as old records hold: the pause on top does not stop the retry.
        let at = w.work.tick();
        w.work.records.pauses.push(Pause {
            paused: true,
            at,
            by: Pauser::Owner,
            why: None,
            waits_for: Vec::new(),
        });
        let effects = w.on(Event::Resumed);
        assert_eq!(effects.len(), 1, "letting go is tried again: {effects:?}");
        assert!(matches!(effects[0], Effect::Release { .. }));
    }
}

/// A work merged outside the engine whose round under way ended, so that letting go of what it holds is to be done.
fn merged_outside_after_its_round() -> W {
    let (mut w, write, _) = W::requested();
    w.on(Event::MergedOutside { pull: 7, why: None });
    w.returns(write, hands_in(&[("text", None)]));
    w
}

#[test]
fn a_person_s_block_written_to_a_work_that_merged_is_refused_and_the_outside_still_writes() {
    for (mut w, end) in [(merged(), End::Merged), (merged_outside(), End::MergedOutside)] {
        assert_eq!(
            w.refused(wrote("request", Outsider::Person, true, None)),
            Refused::HasEnded(end)
        );
        assert_eq!(w.on(wrote("main", Outsider::Outside, true, None)), vec![]);
        assert_eq!(w.work.records.written.last().map(|w| w.block.as_str()), Some("main"));
    }
}

#[test]
fn a_person_s_block_written_to_a_cancelled_work_is_taken_and_is_what_the_reopened_work_starts_from() {
    let (mut w, write, _) = W::requested();
    w.on(Event::Cancelled { why: None });
    w.returns(write, hands_in(&[("text", None)]));
    let (effects, request) = w.person_writes("request");
    assert_eq!(effects, vec![]);
    w.on(Event::Reopened {
        why: "It was wanted after all.".to_string(),
    });
    let effects = w.on(Event::Resumed);
    let (run, cell, ..) = round(&effects);
    assert_eq!(cell, "write");
    assert_eq!(start_of(&w, run).1[&BlockId::from("request")], Some(request));
}
