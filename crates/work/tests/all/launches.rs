//! The launch that took each entry of a work, found from the moments the work keeps.

use decide::Seq;
use work::{LaunchId, Moment, Taken, Time, Work};

/// A work whose moments begin at these places, each taken by this launch.
fn taken_at(moments: &[(u64, Option<u64>)]) -> Work {
    Work {
        moments: moments
            .iter()
            .enumerate()
            .map(|(n, (from, launch))| Moment {
                from: Seq(*from),
                at: Time(1000 + n as u64),
                launch: launch.map(LaunchId),
                applied: None,
            })
            .collect(),
        ..Work::default()
    }
}

// The launch of an entry is that of the latest moment whose entries begin at or before its place, which is what a reader
// asked for and no code of the crate shows twice: here it is judged against a plain scan from the end, over moments of
// launches one, none (kept before launches were), none again and two, at every place from before the first moment to
// past the last. Fails where a place that begins a moment takes the moment before it, a moment with no launch lends the
// one before it its launch, or a place past the last moment is taken for none.
#[test]
fn the_launch_of_a_place_is_that_of_the_latest_moment_at_or_before_it() {
    let moments = [(3, Some(1)), (5, Some(1)), (9, None), (12, None), (20, Some(2))];
    let work = taken_at(&moments);
    for place in 0..30 {
        let wanted = moments
            .iter()
            .rev()
            .find(|(from, _)| *from <= place)
            .and_then(|(_, launch)| launch.map(LaunchId));
        assert_eq!(work.launch_of(Seq(place)), wanted, "place {place}");
    }
    // The ends, said once without the loop.
    assert_eq!(work.launch_of(Seq(2)), None);
    assert_eq!(work.launch_of(Seq(3)), Some(LaunchId(1)));
    assert_eq!(work.launch_of(Seq(8)), Some(LaunchId(1)));
    assert_eq!(work.launch_of(Seq(9)), None);
    assert_eq!(work.launch_of(Seq(19)), None);
    assert_eq!(work.launch_of(Seq(20)), Some(LaunchId(2)));
    assert_eq!(work.launch_of(Seq(u64::MAX)), Some(LaunchId(2)));
}

// A work that has taken nothing has no launch of any place, and the launch of a place is found where the time of the same
// place is: the two readers agree on which moment an entry belongs to. Fails where `launch_of` and `time_of` choose
// different moments for a place.
#[test]
fn a_place_has_the_launch_and_the_time_of_the_same_moment() {
    assert_eq!(Work::default().launch_of(Seq(7)), None);
    assert_eq!(Work::default().time_of(Seq(7)), None);
    let work = taken_at(&[(3, Some(1)), (5, Some(2)), (9, Some(3))]);
    for place in 0..15 {
        let launch = work.launch_of(Seq(place));
        let time = work.time_of(Seq(place));
        // The launch of the moment the time is of: the time is 1000 plus the moment's place in the list.
        let wanted = time.map(|Time(t)| LaunchId(t - 1000 + 1));
        assert_eq!(launch, wanted, "place {place}");
    }
}

// A moment kept before launches were, which says no launch, is the same moment as one made from a time alone: the time a
// test or a simulation gives is taken by no launch and no application of settings, and a moment made from it says so.
// Fails where a time that is converted gets a launch or an application, or where a moment loses the launch or the
// application it was made with.
#[test]
fn a_moment_is_made_with_the_launch_it_is_given_and_none_for_a_bare_time() {
    let bare = Moment::of(Seq(4), Taken::from(Time(50)));
    assert_eq!(
        (bare.from, bare.at, bare.launch, bare.applied),
        (Seq(4), Time(50), None, None)
    );
    let given = Moment::of(
        Seq(4),
        Taken {
            at: Time(50),
            launch: Some(LaunchId(7)),
            applied: Some(3),
            round: None,
        },
    );
    assert_eq!(
        (given.from, given.at, given.launch, given.applied),
        (Seq(4), Time(50), Some(LaunchId(7)), Some(3))
    );
}

// A moment kept as the store kept it before launches were, in JSON with no `launch`, reads as a moment of no launch, and
// one with a launch reads back with it. Fails where the old form no longer reads (an old record would be refused) or the
// launch is dropped by the round trip.
#[test]
fn a_moment_written_before_launches_were_kept_reads_back_with_none() {
    let old: Moment = serde_json::from_str(r#"{"from":4,"at":50}"#).expect("the old form reads");
    assert_eq!((old.launch, old.applied), (None, None));
    let new: Moment = serde_json::from_str(r#"{"from":4,"at":50,"launch":7,"applied":2}"#).expect("the new form reads");
    assert_eq!((new.launch, new.applied), (Some(LaunchId(7)), Some(2)));
    let again: Moment = serde_json::from_str(&serde_json::to_string(&new).expect("it writes")).expect("it reads");
    assert_eq!(again, new);
}
