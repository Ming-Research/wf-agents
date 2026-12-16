//! A clock set back: what a work takes at a time earlier than the latest time it holds is taken at that latest time, so
//! that the work's moments keep the order of their times and the work stays one that is read from a time on, as the
//! time bar and the usage page read the work of a flow that never ends.

use super::outage::two;
use super::*;

/// An hour, in milliseconds.
const HOUR: u64 = 3_600_000;

/// The moments of the work, each with its time, in the order of their places.
fn times(h: &H, work: WorkNumber) -> Vec<Time> {
    let kept = h.d().work(work).expect("the work is there");
    kept.work.moments.iter().map(|m| m.at).collect()
}

/// Whether what the driver keeps of the work says it is read from a time on.
fn ordered(h: &H, work: WorkNumber) -> bool {
    h.d().tally(work).expect("the work has a tally").ordered()
}

// What happens to a work at a time an hour before what it was last taken at leaves its moments in the order of their
// times and the work read from a time on, whatever the clock the time came from did. Fails where a moment is kept at
// the time the driver was given, which puts a moment before the one that came before it and ends the work's reading
// from a time on for the rest of its life.
#[test]
fn a_work_taken_at_a_time_set_back_stays_one_that_is_read_from_a_time_on() {
    let (mut h, a, _) = two();
    assert!(ordered(&h, a));
    let last = *times(&h, a).last().expect("the work has a moment");
    let back = Time(last.0 - HOUR);
    let pause = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    assert!(matches!(h.try_on(back, a, pause), Outcome::Done(_)));
    assert!(matches!(
        h.try_on(Time(back.0 + 1), a, Event::Resumed),
        Outcome::Done(_)
    ));
    let moments = times(&h, a);
    assert!(moments.windows(2).all(|pair| pair[0] <= pair[1]), "{moments:?}");
    assert_eq!(moments.last(), Some(&last));
    assert!(ordered(&h, a));
}

// The time a work's time is kept at, as it ends, is taken as any other thing: a work that ends at a time earlier than
// the latest it holds keeps its time at that latest time, and the moment it keeps for it follows the moments before.
// The work ends through the return of the round that was being stopped, so that the thing taken and the keeping of the
// work's time each have the time given. Fails where the keeping takes the time given, a moment before the one that
// came before it.
#[test]
fn a_work_that_ends_at_a_time_set_back_keeps_its_time_after_the_moments_before_it() {
    let (mut h, a, _) = two();
    h.on(a, Event::Cancelled { why: None });
    let run = (h.d().pending().into_iter())
        .find_map(|todo| match todo.effect {
            Effect::Stop { run } if todo.work == a => Some(run),
            _ => None,
        })
        .expect("a round of the work is being stopped");
    let last = *times(&h, a).last().expect("the work has a moment");
    let spent = h.spent();
    let returned = Event::Returned {
        run,
        came: Came::asks(vec![]),
        spent,
    };
    assert!(matches!(h.try_on(Time(last.0 - HOUR), a, returned), Outcome::Done(_)));
    let kept = h.d().work(a).expect("the work is there").work.kept_time.clone();
    assert_eq!(kept.len(), 1, "the work kept its time as it ended");
    let moments = times(&h, a);
    assert!(moments.windows(2).all(|pair| pair[0] <= pair[1]), "{moments:?}");
    assert!(ordered(&h, a));
}
