//! The pause that waits on the owner, which holds a work for them beneath any pause made after it, as the engine's pause
//! does (decision a-pause-may-say-it-waits-on-the-owner): the latest of the pauses since the work was last let on that
//! says it waits on the owner, read through the index kept of the records at every place as a copy of the records
//! before it is.

use decide::{Seq, owner_hold, owner_hold_before};

use super::*;

fn ran() -> World {
    let mut w = World::with_gate(vec![cell("work", &["plan"], &["code"])]);
    w.person_writes("plan");
    w.run("work", &[("code", Matters)]);
    w
}

#[test]
fn a_pause_that_waits_on_the_owner_holds_the_work_with_its_reason_until_the_work_is_let_on() {
    let mut w = ran();
    assert!(owner_hold(&w.records).is_none(), "nothing pauses the work");
    let at = w.pause_for_owner("The owner decides which model runs the check.");
    let held = owner_hold(&w.records).expect("the pause waits on the owner");
    assert_eq!(held.at, at);
    assert_eq!(
        held.why.as_deref(),
        Some("The owner decides which model runs the check.")
    );
    w.resume();
    assert!(owner_hold(&w.records).is_none(), "a letting on lifts it");
}

#[test]
fn a_pause_that_does_not_say_it_waits_on_the_owner_is_none() {
    let mut w = ran();
    w.pause();
    assert!(
        owner_hold(&w.records).is_none(),
        "a person's pause says nothing of the owner"
    );
    w.engine_pauses("The round failed.");
    assert!(
        owner_hold(&w.records).is_none(),
        "the engine's pause waits on no one in this way"
    );
}

#[test]
fn a_pause_made_over_one_that_waits_on_the_owner_leaves_it_in_force() {
    let mut w = ran();
    let at = w.pause_for_owner("The owner decides.");
    w.pause();
    w.engine_pauses("The round failed.");
    let held = owner_hold(&w.records).expect("a pause over it does not lift it");
    assert_eq!(held.at, at);
}

#[test]
fn only_a_pause_since_the_last_letting_on_holds_and_the_latest_of_them_is_read() {
    let mut w = ran();
    w.pause_for_owner("First.");
    w.resume();
    let second = w.pause_for_owner("Second.");
    let third = w.pause_for_owner("Third.");
    assert!(second < third);
    assert_eq!(owner_hold(&w.records).map(|pause| pause.at), Some(third));
    assert_eq!(
        owner_hold(&w.records).and_then(|pause| pause.why.as_deref()),
        Some("Third.")
    );
}

#[test]
fn the_pause_read_before_a_place_is_what_a_copy_of_the_records_before_it_gives() {
    let mut w = ran();
    w.pause_for_owner("First.");
    w.engine_pauses("The round failed.");
    w.resume();
    w.pause();
    w.pause_for_owner("Second.");
    for place in 0..=w.records.next_place().0 {
        let before = Seq(place);
        let copy = w.records.before(before);
        assert_eq!(
            owner_hold_before(&w.records, Some(before)),
            owner_hold(&copy),
            "the hold before {before:?}"
        );
    }
}

#[test]
fn reading_an_owner_hold_does_not_walk_the_ordinary_pauses_above_it() {
    let mut w = ran();
    let mark = w.pause_for_owner("Choose a design.");
    for _ in 0..1024 {
        w.pause();
    }
    w.resume();
    let before = Seq(w.records.next_place().0 - 1);
    let _ = owner_hold(&w.records); // Build the index once, as it is kept across reads.
    let baseline = decide::entries_read();
    let held = owner_hold_before(&w.records, Some(before));
    let read = decide::entries_read() - baseline;
    assert_eq!(held.unwrap().at, mark);
    assert!(read <= 16, "read {read} entries for one owner hold");
    assert!(owner_hold(&w.records).is_none());
}
