//! The time a thing is taken at, as the work's moments keep it.

use decide::Seq;
use work::{LaunchId, Moment, Taken, Time, Work};

/// A work whose latest moment is at this time.
fn taken_at(time: u64) -> Work {
    Work {
        moments: vec![Moment {
            from: Seq(1),
            at: Time(time),
            launch: Some(LaunchId(1)),
            applied: None,
        }]
        .into(),
        ..Work::default()
    }
}

// A time not after the work's latest moment is raised to it, a later time is kept, and a work with no moment takes the
// time given; each keeps the launch it is given. Fails where a time before the latest moment is kept, where a later one
// is lowered, where the launch is lost, or where a work with no moment refuses a time.
#[test]
fn a_time_is_not_before_the_latest_moment_the_work_keeps() {
    let work = taken_at(100);
    let launch = Some(LaunchId(2));
    let given = |at: u64| Taken {
        at: Time(at),
        launch,
        applied: None,
        round: None,
    };
    assert_eq!(work.not_before_last(given(50)), given(100));
    assert_eq!(work.not_before_last(given(100)), given(100));
    assert_eq!(work.not_before_last(given(150)), given(150));
    assert_eq!(Work::default().not_before_last(given(50)), given(50));
    assert_eq!(Work::default().not_before_last(Time(50).into()), Time(50).into());
}

// What the work keeps of itself is read through the same time as it was taken at: a work that holds only its latest
// moments, as a work does that the driver reads a part of, raises a time to the latest as one that holds every moment.
// Fails where the latest moment is read from the first of the moments held.
#[test]
fn a_work_that_holds_only_its_latest_moments_raises_a_time_to_the_latest_all_the_same() {
    let mut work = taken_at(100);
    for (place, time) in [(5, 150), (9, 300)] {
        work.moments.push(Moment {
            from: Seq(place),
            at: Time(time),
            launch: None,
            applied: None,
        });
    }
    work.moments.hold_from(2);
    assert_eq!(work.not_before_last(Time(200).into()), Time(300).into());
}

// Putting the work on a version of its flow keeps a moment as any other thing taken does: at a time not before the latest
// moment, here with the clock set back an hour. Fails where the moment of the move is at the time given, before the
// moment the work already keeps.
#[test]
fn a_work_put_on_a_version_of_its_flow_at_a_time_set_back_keeps_the_moments_in_order() {
    let mut work = taken_at(7_200_000);
    let launch = Some(LaunchId(2));
    let back = Taken {
        at: Time(3_600_000),
        launch,
        applied: None,
        round: None,
    };
    work.onto(back, Some("v2".to_string()), decide::Reading::default());
    let moments: Vec<(Time, Option<LaunchId>)> = work.moments.iter().map(|m| (m.at, m.launch)).collect();
    assert_eq!(
        moments,
        [(Time(7_200_000), Some(LaunchId(1))), (Time(7_200_000), launch)]
    );
}

// The settings the engine ran with as it took an entry are those its moment names, found by the entry's place as the
// launch is, whatever times the moments were taken at: a moment that names none is the launch's own settings, and a place
// before the first moment has none. Fails where the application is read by a time, or from a moment after the place.
#[test]
fn the_application_of_settings_an_entry_was_taken_on_is_found_by_its_place_and_not_its_time() {
    let mut work = Work::default();
    // The clock is set back at the third moment: its time is before the second's.
    for (place, time, applied) in [(2, 500, None), (6, 900, Some(1)), (9, 100, Some(2)), (12, 950, None)] {
        work.moments.push(Moment {
            from: Seq(place),
            at: Time(time),
            launch: Some(LaunchId(1)),
            applied,
        });
    }
    let found: Vec<Option<u64>> = [0, 2, 5, 6, 8, 9, 11, 12, 40]
        .into_iter()
        .map(|place| work.applied_of(Seq(place)))
        .collect();
    assert_eq!(
        found,
        [None, None, None, Some(1), Some(1), Some(2), Some(2), None, None]
    );
}
