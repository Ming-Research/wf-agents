//! When a nightly workflow's schedule first runs after a time: the five fields of each of its cron lines, read as GitHub
//! reads them, in UTC. Pure: it reads nothing and knows no clock; the caller gives the times.

const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// How many days after the time the search goes: a schedule that names no time in that many has no first run, and is
/// said so.
const SEARCH_DAYS: u64 = 5 * 366;

/// The times one cron line names: each field as the bits of the values it allows, where a bit is set for each value.
#[derive(Debug, PartialEq, Eq)]
struct Cron {
    minutes: u64,
    hours: u32,
    days_of_month: u32,
    months: u16,
    /// Sunday is 0, and 7 is read as 0.
    days_of_week: u8,
    /// Whether both the day of the month and the day of the week are named (not `*`): where both are, a day that
    /// matches either runs, as cron does.
    both_days_named: bool,
}

/// The cron line's five fields, minute, hour, day of the month, month and day of the week, as GitHub writes them.
fn parse(line: &str) -> Result<Cron, String> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let &[minute, hour, dom, month, dow] = fields.as_slice() else {
        return Err(format!(
            "{line:?} has {} fields, where a cron line has five",
            fields.len()
        ));
    };
    let (minutes, _) = field(minute, 0, 59, line)?;
    let (hours, _) = field(hour, 0, 23, line)?;
    let (days_of_month, dom_named) = field(dom, 1, 31, line)?;
    let (months, _) = field(month, 1, 12, line)?;
    let (mut days_of_week, dow_named) = field(dow, 0, 7, line)?;
    // Sunday may be written as 7: both are bit 0.
    if days_of_week & (1 << 7) != 0 {
        days_of_week |= 1;
    }
    let days_of_week = (days_of_week & 0x7f) as u8;
    Ok(Cron {
        minutes,
        hours: hours as u32,
        days_of_month: days_of_month as u32,
        months: months as u16,
        days_of_week,
        both_days_named: dom_named && dow_named,
    })
}

/// One field's values as bits, and whether it names its values (it does not where it starts with `*`). A list is comma
/// separated; an item is `*`, a value, or a range `a-b`, each with an optional `/step`.
fn field(text: &str, low: u32, high: u32, line: &str) -> Result<(u64, bool), String> {
    let refused = |why: &str| format!("{text:?} in {line:?} is not read: {why}");
    let named = !text.starts_with('*');
    let mut bits = 0u64;
    for item in text.split(',') {
        let (range, step) = match item.split_once('/') {
            Some((range, step)) => {
                let step: u32 = step.parse().map_err(|_| refused("its step is not a number"))?;
                if step == 0 {
                    return Err(refused("its step is zero"));
                }
                (range, Some(step))
            }
            None => (item, None),
        };
        let (from, to) = if range == "*" {
            (low, high)
        } else if let Some((a, b)) = range.split_once('-') {
            (
                value(a, low, high).map_err(|why| refused(&why))?,
                value(b, low, high).map_err(|why| refused(&why))?,
            )
        } else {
            let from = value(range, low, high).map_err(|why| refused(&why))?;
            // A value with a step, whatever the step, runs from it to the field's last value, as cron does.
            (from, if step.is_some() { high } else { from })
        };
        // default: a field with no step runs each value of its range, as a step of one does.
        let step = step.unwrap_or(1);
        if from > to {
            return Err(refused("a range runs backwards"));
        }
        // default: a step past the field's last value ends the loop; a step as big as a u32 must not overflow the value.
        let mut at = u64::from(from);
        while at <= u64::from(to) {
            bits |= 1 << at;
            at = at.saturating_add(u64::from(step));
        }
    }
    Ok((bits, named))
}

fn value(text: &str, low: u32, high: u32) -> Result<u32, String> {
    let n: u32 = text.parse().map_err(|_| format!("{text:?} is not a number"))?;
    if n < low || n > high {
        return Err(format!("{n} is out of {low}-{high}"));
    }
    Ok(n)
}

/// Whether a day, given as its civil date and its weekday (Sunday 0), is one the cron line names.
fn day_matches(cron: &Cron, month: u32, day: u32, weekday: u32) -> bool {
    let month_named = cron.months >> month & 1 == 1;
    let dom = cron.days_of_month >> day & 1 == 1;
    let dow = cron.days_of_week >> weekday & 1 == 1;
    let day_named = if cron.both_days_named { dom || dow } else { dom && dow };
    month_named && day_named
}

/// The first instant, in milliseconds since 1970, at or after `from` (rounded up to the minute) that one of the cron
/// lines runs at, in UTC. None where none does in the next five years, which a schedule that names a day that never
/// comes does. An error where a line cannot be read.
pub(super) fn first_at_or_after(crons: &[String], from: u64) -> Result<Option<u64>, String> {
    let crons: Vec<Cron> = crons.iter().map(|line| parse(line)).collect::<Result<_, _>>()?;
    let start = from.div_ceil(MINUTE) * MINUTE;
    let first_day = start / DAY;
    for day in first_day..first_day + SEARCH_DAYS {
        let (_, month, date) = engine_log::civil_date(day as i64);
        // 1970-01-01 was a Thursday, which is 4 counting Sunday as 0.
        let weekday = ((day + 4) % 7) as u32;
        let mut earliest: Option<u64> = None;
        for cron in &crons {
            if !day_matches(cron, month, date, weekday) {
                continue;
            }
            for hour in 0..24u64 {
                if cron.hours >> hour & 1 == 0 {
                    continue;
                }
                for minute in 0..60u64 {
                    if cron.minutes >> minute & 1 == 0 {
                        continue;
                    }
                    let at = day * DAY + hour * HOUR + minute * MINUTE;
                    if at >= start && earliest.is_none_or(|e| at < e) {
                        earliest = Some(at);
                    }
                }
            }
        }
        // A later day is a later time, so the first day with a run gives the first run.
        if earliest.is_some() {
            return Ok(earliest);
        }
    }
    Ok(None)
}

/// A time in milliseconds since 1970 as `2026-12-04 16:41 UTC`, to the minute: the log's own UTC time, cut to the minute.
pub(super) fn utc_minute(at: u64) -> String {
    let time = engine_log::utc(at);
    format!("{} {} UTC", &time[..10], &time[11..16])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::github::tests::seeded::Seeded;

    fn crons(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| line.to_string()).collect()
    }

    // The schedule of the whole rebuild runs at 16:41 UTC every day: from 06:18:12 UTC on Friday 4 December 2026 the
    // first run is at 16:41 that day, and from 16:41 exactly it is that minute itself.
    #[test]
    fn a_daily_time_is_the_next_one_after_the_time_given() {
        let friday = 1_796_365_092_000;
        assert_eq!(
            first_at_or_after(&crons(&["41 16 * * *"]), friday),
            Ok(Some(1_796_402_460_000))
        );
        assert_eq!(
            first_at_or_after(&crons(&["41 16 * * *"]), 1_796_402_460_000),
            Ok(Some(1_796_402_460_000))
        );
        assert_eq!(
            first_at_or_after(&crons(&["41 16 * * *"]), 1_796_402_460_001),
            Ok(Some(1_796_488_860_000))
        );
    }

    // A time not on the minute is rounded up to the minute, so a run at the minute it names counts as not yet passed.
    #[test]
    fn a_time_inside_a_minute_is_rounded_up_to_the_minute() {
        assert_eq!(
            first_at_or_after(&crons(&["41 16 * * *"]), 1_796_402_459_999),
            Ok(Some(1_796_402_460_000))
        );
    }

    // Lists, ranges and steps: 09:00 is itself a run of `0,30 9-10`; from 09:01 the next is 09:30; `*/20` runs at 10:20
    // after 10:01. Monday 7 December 2026 at 09:00 UTC is 1796634000.
    #[test]
    fn lists_ranges_and_steps_name_their_times() {
        let monday = 1_796_634_000_000;
        assert_eq!(
            first_at_or_after(&crons(&["0,30 9-10 * * *"]), monday),
            Ok(Some(monday))
        );
        assert_eq!(
            first_at_or_after(&crons(&["0,30 9-10 * * *"]), monday + MINUTE),
            Ok(Some(monday + 30 * MINUTE))
        );
        assert_eq!(
            first_at_or_after(&crons(&["*/20 * * * *"]), monday + 61 * MINUTE),
            Ok(Some(monday + 80 * MINUTE))
        );
        // A step as big as a u32 names only the value it starts from: 09:59 is the one run after 09:00.
        assert_eq!(
            first_at_or_after(&crons(&["59/4294967295 * * * *"]), monday),
            Ok(Some(monday + 59 * MINUTE))
        );
    }

    // A step of one written on a single value is still a step: `9/1` in the minutes runs at 9 and at every minute after it,
    // so from 09:10 on Monday 7 December 2026 the next run is 09:10 itself, not an hour later at 10:09.
    #[test]
    fn a_step_of_one_on_a_single_value_runs_to_the_last_value() {
        let monday = 1_796_634_000_000;
        assert_eq!(
            first_at_or_after(&crons(&["9/1 * * * *"]), monday + 10 * MINUTE),
            Ok(Some(monday + 10 * MINUTE))
        );
        assert_eq!(
            first_at_or_after(&crons(&["9 * * * *"]), monday + 10 * MINUTE),
            Ok(Some(monday + 60 * MINUTE + 9 * MINUTE))
        );
    }

    // Sunday is 0 and 7 alike: from Monday 7 December 2026 at 09:00, `0 12 * * 7` runs at 12:00 on Sunday 13 December.
    #[test]
    fn weekday_seven_is_sunday_too() {
        let monday = 1_796_634_000_000;
        let sunday_noon = 1_797_163_200_000;
        assert_eq!(
            first_at_or_after(&crons(&["0 12 * * 7"]), monday),
            Ok(Some(sunday_noon))
        );
        assert_eq!(
            first_at_or_after(&crons(&["0 12 * * 0"]), monday),
            Ok(Some(sunday_noon))
        );
    }

    // Where both the day of the month and the day of the week are named, a day matching either runs: `0 0 13 * 5` runs
    // on the 13th and on every Friday, so from Monday 7 December 2026 the first run is Friday 11 December at midnight.
    #[test]
    fn a_named_day_of_the_month_and_a_named_day_of_the_week_are_either() {
        let monday = 1_796_634_000_000;
        let friday_midnight = 1_796_947_200_000;
        assert_eq!(
            first_at_or_after(&crons(&["0 0 13 * 5"]), monday),
            Ok(Some(friday_midnight))
        );
    }

    // A line that cannot be read is an error that says which, whatever else is right in it.
    #[test]
    fn a_line_that_cannot_be_read_is_an_error() {
        for line in [
            "61 * * * *",
            "* * *",
            "x * * * *",
            "*/0 * * * *",
            "5-2 * * * *",
            "0 0 0 * *",
            "0 0 * 13 *",
            "*/x * * * *",
            "1-5/y * * * *",
        ] {
            assert!(first_at_or_after(&crons(&[line]), 0).is_err(), "{line:?} is refused");
        }
    }

    // A schedule that names a day that never comes, such as 30 February, has no first run in the search.
    #[test]
    fn a_schedule_that_names_no_time_in_five_years_has_no_first_run() {
        assert_eq!(first_at_or_after(&crons(&["0 0 30 2 *"]), 0), Ok(None));
    }

    // The first run is found among several lines, the earliest of them.
    #[test]
    fn the_earliest_of_several_lines_is_the_first_run() {
        let monday = 1_796_634_000_000;
        assert_eq!(
            first_at_or_after(&crons(&["0 20 * * *", "0 10 * * *"]), monday),
            Ok(Some(monday + HOUR))
        );
    }

    #[test]
    fn a_time_is_written_as_utc_to_the_minute() {
        assert_eq!(utc_minute(1_796_402_460_000), "2026-12-04 16:41 UTC");
        assert_eq!(utc_minute(0), "1970-01-01 00:00 UTC");
    }

    /// The cases each seeded property checks: enough to meet each form of field and each day rule many times, few enough
    /// to finish in a fraction of a second.
    const CASES: u64 = 1_000;

    /// The day of 1 January 2026 counted in days from 1 January 1970: the first day a generated start falls on.
    const FIRST_START_DAY: u64 = 20_454;

    /// Starts on the edges the day rules turn on: the turn of a week (Saturday night into Sunday), the turn of a year, and
    /// the end of February in a leap year, with the last minute of a day. Every tenth case starts on one of these.
    const EDGE_STARTS: [u64; 6] = [
        20_792 * DAY + 23 * HOUR + 59 * MINUTE + 30_000,
        20_793 * DAY,
        20_818 * DAY + 23 * HOUR + 59 * MINUTE + 59_000,
        20_819 * DAY,
        21_242 * DAY + 23 * HOUR + 59 * MINUTE,
        21_243 * DAY,
    ];

    /// One field of a cron line as the generator writes it: a list of one to three items, each `*`, a value, a range, or
    /// one of these with a step. Its values lie between `low` and `high`.
    fn cron_field(rng: &mut Seeded, low: u64, high: u64) -> String {
        (0..rng.between(1, 3))
            .map(|_| {
                let a = rng.between(low, high);
                let b = rng.between(a, high);
                let step = rng.between(1, high - low + 1);
                match rng.between(0, 5) {
                    0 => "*".to_string(),
                    1 => a.to_string(),
                    2 => format!("{a}-{b}"),
                    3 => format!("*/{step}"),
                    4 => format!("{a}/{step}"),
                    _ => format!("{a}-{b}/{step}"),
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    /// The five fields of a cron line, minute to weekday, each with its own range.
    fn cron_fields(rng: &mut Seeded) -> [String; 5] {
        [
            cron_field(rng, 0, 59),
            cron_field(rng, 0, 23),
            cron_field(rng, 1, 31),
            cron_field(rng, 1, 12),
            cron_field(rng, 0, 7),
        ]
    }

    /// Whether one field, as text, holds the value `v` of the range `low` to `high`. An item is `*`, a value, or a range
    /// `a-b`; a `/step` takes every step-th value from the item's first, where the item is `*` from the lowest value, and
    /// where it is a single value it runs to the highest. Read from the text, not from the bits `parse` makes.
    fn holds(text: &str, v: u64, low: u64, high: u64) -> bool {
        text.split(',').any(|item| {
            let (range, step) = match item.split_once('/') {
                Some((range, step)) => (range, step.parse::<u64>().unwrap()),
                None => (item, 1),
            };
            let (from, to) = if range == "*" {
                (low, high)
            } else if let Some((a, b)) = range.split_once('-') {
                (a.parse().unwrap(), b.parse().unwrap())
            } else {
                let a: u64 = range.parse().unwrap();
                (a, if item.contains('/') { high } else { a })
            };
            v >= from && v <= to && (v - from).is_multiple_of(step)
        })
    }

    /// The values each field of a cron line names, read from its text by `holds` and indexed by the value: minutes 0 to
    /// 59, hours 0 to 23, dates 1 to 31, months 1 to 12 and weekdays 0 to 7.
    struct Named {
        minutes: [bool; 60],
        hours: [bool; 24],
        dates: [bool; 32],
        months: [bool; 13],
        weekdays: [bool; 8],
        both_named: bool,
    }

    fn named_values(line: &str) -> Named {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [minute, hour, dom, month, dow] = fields.as_slice() else {
            panic!("{line:?} is not a cron line");
        };
        Named {
            minutes: std::array::from_fn(|v| holds(minute, v as u64, 0, 59)),
            hours: std::array::from_fn(|v| holds(hour, v as u64, 0, 23)),
            dates: std::array::from_fn(|v| holds(dom, v as u64, 1, 31)),
            months: std::array::from_fn(|v| holds(month, v as u64, 1, 12)),
            weekdays: std::array::from_fn(|v| holds(dow, v as u64, 0, 7)),
            both_named: !dom.starts_with('*') && !dow.starts_with('*'),
        }
    }

    /// Whether a day is one the cron line names: its month, and its date or its weekday (Sunday 0, and 7 too). Where the
    /// date and the weekday are both named, a day matching either runs, as cron does; otherwise the day must match both.
    fn day_holds(line: &Named, date: u64, month: u64, weekday: u64) -> bool {
        let date_holds = line.dates[date as usize];
        let weekday_holds = line.weekdays[weekday as usize] || (weekday == 0 && line.weekdays[7]);
        let days = if line.both_named {
            date_holds || weekday_holds
        } else {
            date_holds && weekday_holds
        };
        line.months[month as usize] && days
    }

    /// A civil date counted one day at a time: the test's own calendar, not the one the module uses.
    struct Civil {
        year: u64,
        month: u64,
        date: u64,
    }

    impl Civil {
        fn next_day(&mut self) {
            let leap = self.year.is_multiple_of(4) && (!self.year.is_multiple_of(100) || self.year.is_multiple_of(400));
            let length = match self.month {
                2 if leap => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            if self.date < length {
                self.date += 1;
            } else {
                self.date = 1;
                if self.month == 12 {
                    self.year += 1;
                    self.month = 1;
                } else {
                    self.month += 1;
                }
            }
        }
    }

    /// The first run at or after `from` by a scan: each day of the search in order, and within a day that the day rule
    /// names, each minute in order where the line's hour and minute name it. The earliest over the lines is the run.
    fn scanned_first(lines: &[String], from: u64) -> Option<u64> {
        let values: Vec<Named> = lines.iter().map(|line| named_values(line)).collect();
        let start = from.div_ceil(MINUTE) * MINUTE;
        let first = start / DAY;
        assert!(first >= FIRST_START_DAY, "the starts are from 2026 on");
        let mut civil = Civil {
            year: 2026,
            month: 1,
            date: 1,
        };
        for _ in FIRST_START_DAY..first {
            civil.next_day();
        }
        for day in first..first + WINDOW_DAYS {
            let weekday = (day + 4) % 7;
            let mut earliest: Option<u64> = None;
            for line in &values {
                if !day_holds(line, civil.date, civil.month, weekday) {
                    continue;
                }
                for h in 0..24 {
                    for m in 0..60 {
                        if line.hours[h] && line.minutes[m] {
                            let at = day * DAY + h as u64 * HOUR + m as u64 * MINUTE;
                            if at >= start {
                                earliest = Some(earliest.map_or(at, |e| e.min(at)));
                            }
                        }
                    }
                }
            }
            if earliest.is_some() {
                return earliest;
            }
            civil.next_day();
        }
        None
    }

    // The first run of seeded cron lines, from seeded starts, is the one a scan of the minutes finds, read from the field
    // text: the values of each field, its ranges and steps, weekday 7, the day rule where the date and the weekday are
    // both named, a start rounded up to the minute, and the earliest of several lines. The random starts fall in 2026 to
    // 2030, and every tenth start is on an edge of EDGE_STARTS. A line with one value out of its field is refused.
    #[test]
    fn first_at_or_after_agrees_with_a_minute_scan_of_seeded_cron_lines() {
        let mut rng = Seeded::new(981);
        let mut with_a_run = 0u64;
        for case in 0..CASES {
            let lines: Vec<String> = (0..rng.between(1, 3))
                .map(|_| cron_fields(&mut rng).join(" "))
                .collect();
            let from = if case % 10 == 0 {
                EDGE_STARTS[(case / 10) as usize % EDGE_STARTS.len()]
            } else {
                (FIRST_START_DAY + rng.between(0, 5 * 365)) * DAY + rng.between(0, DAY - 1)
            };
            let expected = scanned_first(&lines, from);
            assert_eq!(
                first_at_or_after(&lines, from),
                Ok(expected),
                "case {case}: {lines:?} from {from}"
            );
            with_a_run += u64::from(expected.is_some());
        }
        assert!(
            with_a_run > CASES / 2,
            "most cases hold a run to compare: {with_a_run} of {CASES}"
        );
        for case in 0..CASES {
            let mut fields = cron_fields(&mut rng);
            let at = rng.between(0, 4) as usize;
            let high = [59, 23, 31, 12, 7][at];
            fields[at] = (high + 1).to_string();
            let line = fields.join(" ");
            assert!(
                first_at_or_after(std::slice::from_ref(&line), 0).is_err(),
                "case {case}: {line:?} is refused"
            );
        }
    }

    /// The search window the reference scans, written out here as five years of 366 days. It is not read
    /// from the module, so a change to the module's window is seen by the property and by the window tests below.
    const WINDOW_DAYS: u64 = 5 * 366;

    // A leap day two years away is found from the first of March: 29 February 2028 at midnight UTC is 21243 days after
    // 1970-01-01, which is 1835395200000 ms. A window of one year would not reach it.
    #[test]
    fn a_leap_day_two_years_away_is_found_from_the_first_of_march() {
        // 1 March 2026 is day 20513.
        assert_eq!(
            first_at_or_after(&crons(&["0 0 29 2 *"]), 20_513 * DAY),
            Ok(Some(21_243 * DAY))
        );
    }

    // From 1 March 2028 the next leap day is 29 February 2032, day 22704, 1460 days on. A window of one year does not
    // reach it.
    #[test]
    fn a_leap_day_four_years_away_is_found_from_the_first_of_march_after_one() {
        // 1 March 2028 is day 21244.
        assert_eq!(
            first_at_or_after(&crons(&["0 0 29 2 *"]), 21_244 * DAY),
            Ok(Some(22_704 * DAY))
        );
    }

    // A run beyond the window is not found: from 1 March 2097 (day 46446) the next 29 February is in 2104, day 49001,
    // 2555 days on, since 2100 is not a leap year. The window is WINDOW_DAYS, 1830 days, so the search
    // does not reach it.
    #[test]
    fn a_run_beyond_five_years_is_not_found() {
        assert_eq!(first_at_or_after(&crons(&["0 0 29 2 *"]), 46_446 * DAY), Ok(None));
    }

    // The search covers the day it starts on and the 1829 days after it. From 24 February 2099 the next run, 29 February
    // 2104, is 1830 days on, one day past the search; from 25 February it is 1829 days on, the search's last day.
    #[test]
    fn the_window_is_five_years_of_366_days_to_the_day() {
        assert_eq!(first_at_or_after(&crons(&["0 0 29 2 *"]), 47_171 * DAY), Ok(None));
        assert_eq!(
            first_at_or_after(&crons(&["0 0 29 2 *"]), 47_172 * DAY),
            Ok(Some(49_001 * DAY))
        );
    }
}
