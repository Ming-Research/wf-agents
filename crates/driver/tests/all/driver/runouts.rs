//! An account's usage window running out before it resets, as the driver says it from what the service says of the
//! usage: a window the quota lapses at that runs out at the account's own pace in its cycle is given while the account's
//! latest reading says so, and never otherwise. The reference is decision
//! `an-accounts-usage-running-out-is-told-once-from-its-own-pace`.

use driver::{Said, Window};

use super::*;

const DAY: u64 = 86_400_000;

/// What the service says of the usage of an account: its weekly window, the one a quota lapses at, with this much used,
/// resetting at this time, and a five-hour window almost full, which a quota does not lapse at.
fn week(used: f64, resets: Time, refused: bool) -> Said {
    Said::Windows(vec![
        Window {
            name: "five_hour".to_string(),
            utilization: Some(0.99),
            resets: Some(Time(resets.0 - 6 * DAY)),
            allowed: true,
            refused: false,
            lapses: false,
            length: Some(5 * 3_600_000),
        },
        Window {
            name: "seven_day".to_string(),
            utilization: Some(used),
            resets: Some(resets),
            allowed: !refused,
            refused,
            lapses: true,
            length: Some(7 * DAY),
        },
    ])
}

// A window at a pace that runs it out before it resets is given with the time it runs out at that pace, while the
// account's latest reading says so: after a reading at a pace that no longer runs out, a window the service refuses, a
// cycle that ended, and an account removed, nothing is given, and a faster pace moves the time. Fails where a slow pace
// is given, where what is given outlives what the latest reading says, or where the time is not the latest reading's.
#[test]
fn a_window_on_pace_to_run_out_is_given_while_its_latest_reading_says_so() {
    let mut h = H::new();
    h.add_account("work");
    let began = Time(h.clock);
    let resets = Time(began.0 + 7 * DAY);
    let at = |days: u64| Time(began.0 + days * DAY);
    let shown = |h: &H, now: Time| h.d().runouts(now);

    h.dm().heard_usage(at(3), "work", week(0.1, resets, false));
    assert_eq!(shown(&h, at(3)), vec![], "a slow pace runs out of nothing");

    assert!(
        h.dm().heard_usage(at(3), "work", week(0.5, resets, false)),
        "a reading is news"
    );
    let standing = shown(&h, at(3));
    let [one] = standing.as_slice() else {
        panic!("one window runs out: {standing:?}")
    };
    assert_eq!((one.account.as_str(), one.window.as_str()), ("work", "seven_day"));
    assert_eq!((one.used, one.resets), (0.5, resets));
    assert!(
        at(3) < one.runs_out && one.runs_out < resets,
        "it runs out before it resets: {one:?}"
    );
    let first = one.runs_out;

    h.dm().heard_usage(at(4), "work", week(0.5, resets, false));
    assert_eq!(
        shown(&h, at(4)),
        vec![],
        "a pace that slowed no longer runs the week out: nothing is given"
    );
    h.dm().heard_usage(at(5), "work", week(0.9, resets, false));
    let again = shown(&h, at(5));
    assert_eq!(again.len(), 1, "it came back: given again");
    assert!(
        again[0].runs_out < first,
        "a faster pace runs out sooner than the first reading said: {again:?}"
    );

    h.dm().heard_usage(at(6), "work", week(1.0, resets, true));
    assert_eq!(
        shown(&h, at(6)),
        vec![],
        "a window the service refuses is at its limit, which is shown elsewhere"
    );

    let next = Time(resets.0 + 7 * DAY);
    h.dm().heard_usage(at(10), "work", week(0.6, next, false));
    assert_eq!(shown(&h, resets).len(), 1, "the reading of the next cycle is given");
    assert_eq!(shown(&h, next), vec![], "a cycle that ended is given no more");

    h.remove_account("work");
    assert_eq!(shown(&h, at(10)), vec![], "an account no longer added is given no more");
}

// The five-hour window of an account is not judged, however full and however fast: only the window a quota lapses at is.
// Fails where a window that is not the lapsing one is given.
#[test]
fn a_window_a_quota_does_not_lapse_at_is_not_judged() {
    let mut h = H::new();
    h.add_account("work");
    let began = Time(h.clock);
    let now = Time(began.0 + 3 * DAY);
    let hour = 3_600_000;
    h.dm().heard_usage(
        now,
        "work",
        Said::Windows(vec![Window {
            name: "five_hour".to_string(),
            // Four hours into its cycle with nearly all of it used: a pace that runs it out within the hour.
            utilization: Some(0.98),
            resets: Some(Time(now.0 + hour)),
            allowed: true,
            refused: false,
            lapses: false,
            length: Some(5 * hour),
        }]),
    );
    assert_eq!(h.d().runouts(now), vec![]);
}
