//! Whether an account's usage runs out before its window resets, at the pace the account itself has used it in that
//! cycle (principle `judged-by-own-history`: no share of the window is a line set by hand), and the account's windows
//! that are judged so now.
//!
//! Only the window an unused quota is lost at is judged ([`Window::lapses`]): the short windows of a busy account fill
//! many times a week and reset within hours, and the engine moves to another account where one is full. The pace is the
//! cycle's whole pace so far, the share used over the time since the cycle began, which is the reset less the cycle's
//! length: the service's own count of what the account has used, kept by nobody else, and no earlier reading is
//! needed. Whether the reading is still the latest the account has is the driver's to say
//! ([`crate::Driver::runouts`]); this judges one reading at the time it was said, reading no clock, database or network
//! (principle `decide-purely`). Nothing of it is kept: a cycle is told of once by the page, which keeps the cycles it has
//! seen.

use work::Time;

use crate::usage::Window;

/// How finely both programs say the share used, as a share of the window: whole percent. A reading may be up to this
/// much below what the account has used, so the pace is worked out from the share less one step, which keeps the first
/// percent of a cycle from standing for a pace of a hundred cycles' worth.
pub const RESOLUTION: f64 = 0.01;

/// A window that runs out before it resets, as one reading said it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunOut {
    /// When it runs out, at that pace from the reading on.
    pub at: Time,
    /// How much of it the reading said was used.
    pub used: f64,
}

/// Whether the window, as the service said it at `now`, runs out before it resets: it is the window a quota lapses at,
/// is not refused yet, and says its share used, its reset and the length of its cycle, which has begun and not ended.
/// It runs out where the share used, less the step the reading is told in, over the time the cycle has run, fills what
/// is left of the window before it resets. None where the window is not judged, or says too little to judge.
pub fn runs_out(window: &Window, now: Time) -> Option<RunOut> {
    if !window.lapses || window.refused {
        return None;
    }
    let (used, resets, length) = (window.utilization?, window.resets?, window.length?);
    if !(0.0..1.0).contains(&used) || resets <= now || length == 0 {
        return None;
    }
    let began = resets.0.checked_sub(length)?;
    let elapsed = now.0.checked_sub(began).filter(|elapsed| *elapsed > 0)?;
    let low = used - RESOLUTION;
    if low <= 0.0 {
        return None;
    }
    // One pace, the share used less a step over the time the cycle has run, fills what is left of the window at `left`
    // from now; it runs out where that is before the reset, and the time it runs out at is that one.
    let left = (1.0 - used) * (elapsed as f64) / low;
    if (now.0 as f64) + left >= (resets.0 as f64) {
        return None;
    }
    Some(RunOut {
        at: Time(now.0.saturating_add(left as u64)),
        used,
    })
}

/// A window that runs out before it resets, as the account's latest reading says it now ([`crate::Driver::runouts`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    pub account: String,
    pub window: String,
    /// How much of it the reading said was used.
    pub used: f64,
    /// When it runs out, at the pace of the cycle so far.
    pub runs_out: Time,
    /// When the cycle resets.
    pub resets: Time,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cycle of a million milliseconds that began at 0 and resets at its length.
    const LENGTH: u64 = 1_000_000;

    fn window(used: f64) -> Window {
        Window {
            name: "seven_day".to_string(),
            utilization: Some(used),
            resets: Some(Time(LENGTH)),
            allowed: true,
            refused: false,
            lapses: true,
            length: Some(LENGTH),
        }
    }

    // Microseconds, nothing run: a window at a pace that uses all of it before it resets runs out, at the time that pace
    // reaches all of it from the reading; one at a slower pace does not. Fails where the time is not worked out from the
    // pace of the cycle so far, or a slower pace is judged to run out.
    #[test]
    fn a_window_used_at_a_pace_that_reaches_all_of_it_before_its_reset_runs_out_where_that_pace_reaches_it() {
        // Half used at 40% of the cycle: 0.49 of it over 400 000 ms, so the remaining half takes 408 163 ms more.
        assert_eq!(
            runs_out(&window(0.5), Time(400_000)),
            Some(RunOut {
                at: Time(808_163),
                used: 0.5
            })
        );
        // The same share at 60% of the cycle is a pace of 0.49 over 600 000 ms: not all of it by the reset.
        assert_eq!(runs_out(&window(0.5), Time(600_000)), None);
        // A pace just past all of it by the reset runs out before the reset, never after.
        let near = runs_out(&window(0.42), Time(400_000)).expect("a pace past all the window");
        assert_eq!(near.at, Time(965_853));
        assert!(near.at.0 < LENGTH, "{near:?} is not before the reset");
        // Half way through the cycle, a share just over a half runs out just before the reset, and one just under it just
        // after: the judgment and the time are of the one pace, so no reading is said to run out and then at a time past
        // the reset, or to run out later than it says it does not.
        let over = runs_out(&window(0.506), Time(500_000)).expect("the time is before the reset");
        assert_eq!(over.at, Time(997_983));
        assert_eq!(
            runs_out(&window(0.504), Time(500_000)),
            None,
            "the time is past the reset"
        );
    }

    // Microseconds, nothing run: the first percent of a cycle is no pace, and a window whose share is zero, nothing, or
    // all of it, is not judged. Fails where one percent early in a cycle is carried over the whole of it.
    #[test]
    fn the_first_percent_of_a_cycle_and_a_window_with_none_or_all_used_run_out_of_nothing() {
        assert_eq!(
            runs_out(&window(0.01), Time(1_000)),
            None,
            "one percent is the step it is told in"
        );
        assert_eq!(runs_out(&window(0.0), Time(1_000)), None);
        assert_eq!(
            runs_out(&window(1.0), Time(500_000)),
            None,
            "all of it is used: that is a limit"
        );
        assert!(
            runs_out(&window(0.05), Time(1_000)).is_some(),
            "five percent in a thousandth of a cycle is a pace past the cycle"
        );
    }

    // Microseconds, nothing run: a window the service refuses, one that is not the window a quota lapses at, and one
    // that says no share, reset or length, or whose cycle has not begun or has ended, is not judged. Fails where any of
    // them is judged to run out.
    #[test]
    fn a_window_that_is_refused_is_not_the_lapsing_one_or_says_too_little_runs_out_of_nothing() {
        let judged = |change: &dyn Fn(&mut Window), now: u64| {
            let mut w = window(0.5);
            change(&mut w);
            runs_out(&w, Time(now))
        };
        assert!(judged(&|_| {}, 400_000).is_some());
        assert_eq!(judged(&|w| w.refused = true, 400_000), None, "refused");
        assert_eq!(judged(&|w| w.lapses = false, 400_000), None, "a short window");
        assert_eq!(judged(&|w| w.utilization = None, 400_000), None, "no share");
        assert_eq!(judged(&|w| w.resets = None, 400_000), None, "no reset");
        assert_eq!(judged(&|w| w.length = None, 400_000), None, "no length");
        assert_eq!(judged(&|w| w.length = Some(0), 400_000), None, "no length");
        assert_eq!(judged(&|_| {}, LENGTH), None, "the cycle ended");
        assert_eq!(
            judged(&|w| w.length = Some(2 * LENGTH), 400_000),
            None,
            "the cycle began before time"
        );
        assert_eq!(judged(&|_| {}, 0), None, "the cycle has not run");
    }
}
