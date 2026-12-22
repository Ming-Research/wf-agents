//! The engine's log, which is what the engine's process writes to its standard error: every line begins with its time,
//! in UTC, and a text said again is written at most once an hour, with how many times it came in between, so that one
//! fault repeated thousands of times is a line an hour, and what was left out and not yet counted in a line is said as
//! the engine ends.
//!
//! The engine's code writes here and never to standard error itself: the lint `clippy::print_stderr` refuses it in every
//! crate that runs in the engine's process.

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many different texts the log remembers having said. Past it, what it remembers is let go and one line says so,
/// so that a text that changes at every line (a number in it) cannot make the log grow without end.
pub const REMEMBERED: usize = 4096;

/// How long a text that was written is left out when it is said again, in milliseconds: an hour. It is the same on every
/// machine, so it is no setting.
pub const AN_HOUR: u64 = 3_600_000;

/// What the log remembers of a text it wrote.
#[derive(Debug)]
struct Written {
    /// When it was last written, in milliseconds since the start of 1970.
    at: u64,
    /// How many times it was said again since, and left out.
    again: u64,
}

/// What the log remembers of what it said: the hash of each text, when it was last written and how many times it came
/// again since.
#[derive(Debug, Default)]
pub struct Said {
    texts: BTreeMap<u64, Written>,
    /// How many lines were left out as repeats and are in no line written yet, since the last [`Said::left_out`].
    left_out: u64,
}

/// What to do with a text the log was given.
#[derive(Debug, PartialEq, Eq)]
pub enum Say {
    /// Say it: `again` is how many times it came again since it was last written, none where it is new.
    It { again: u64 },
    /// Say it, after saying that what the log remembered was let go of, for the texts were more than it remembers.
    ItAfterForgetting,
    /// It was written less than an hour ago: leave it out, counted.
    NotAgain,
}

impl Said {
    pub const fn new() -> Said {
        Said {
            texts: BTreeMap::new(),
            left_out: 0,
        }
    }

    /// Whether the text, given at `now_ms`, is to be written, and notes it as said. A text written is written again only
    /// once an hour has passed since it was last written, and then with the number of times it came in between.
    pub fn take(&mut self, now_ms: u64, text: &str) -> Say {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let key = hasher.finish();
        if let Some(written) = self.texts.get_mut(&key) {
            if now_ms.saturating_sub(written.at) < AN_HOUR {
                written.again += 1;
                self.left_out += 1;
                return Say::NotAgain;
            }
            let again = std::mem::take(&mut written.again);
            written.at = now_ms;
            self.left_out = self.left_out.saturating_sub(again);
            return Say::It { again };
        }
        let forgetting = self.texts.len() >= REMEMBERED;
        if forgetting {
            self.texts.clear();
        }
        self.texts.insert(key, Written { at: now_ms, again: 0 });
        if forgetting {
            Say::ItAfterForgetting
        } else {
            Say::It { again: 0 }
        }
    }

    /// How many lines were left out as repeats and are in no line written, since this was last asked, and none are
    /// counted again.
    pub fn left_out(&mut self) -> u64 {
        for written in self.texts.values_mut() {
            written.again = 0;
        }
        std::mem::take(&mut self.left_out)
    }
}

/// The text as lines of the log: each of its lines begins with the time, as it is written, in UTC to the second.
pub fn lines(at_ms: u64, text: &str) -> String {
    let time = utc(at_ms);
    let mut out = String::new();
    for line in text.lines() {
        out.push_str(&time);
        out.push(' ');
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// A time in milliseconds since the start of 1970 as `2026-12-03T08:15:43Z`.
pub fn utc(ms: u64) -> String {
    // Under 2^54 seconds, whatever the milliseconds, so it fits.
    let secs = (ms / 1000) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_date(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The days from the start of 1970 to a date, in the proleptic Gregorian calendar (Howard Hinnant's
/// `days_from_civil`), counting the year from March so that a leap day ends it; none where the date is not one.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> Option<i64> {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let length = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + i64::from(leap),
        // default: a month outside 1 to 12 is no date.
        _ => return None,
    };
    if !(1..=length).contains(&day) {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// The civil date (year, month, day) of a day count from 1970-01-01, in the proleptic Gregorian calendar, as Howard
/// Hinnant's days_from_civil inverts it. Shared by the log's times, the talk's times and the schedules the engine
/// reads, so that the date of a time is one calculation.
pub fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// What this run of the engine has said.
static SAID: Mutex<Said> = Mutex::new(Said::new());

/// What this run has said, held for the one who asks.
fn said() -> std::sync::MutexGuard<'static, Said> {
    // default: a panic while the log is held leaves what it remembers as it was, which is no worse than a lock that is gone.
    SAID.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The time now, in milliseconds since the start of 1970; where the clock is before it, 0.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        // default: a clock before 1970 gives 0 and one past what a u64 of milliseconds holds gives its largest, each
        // plainly wrong in a line, and no line is lost for it.
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// Writes the lines to standard error, which the engine's start script keeps as the engine's log.
fn write(text: &str) {
    let lines = lines(now(), text);
    // default: where standard error cannot be written to there is nowhere left to say that it cannot.
    let _ = std::io::stderr().lock().write_all(lines.as_bytes());
}

/// A text written again, followed by the line that says how many times it came again since it was last written.
fn with_count(text: &str, again: u64) -> String {
    format!("{text}\n(the text above came {again} more since it was last written)")
}

/// What is to be written for the text said at `now_ms`, none where it is left out: the text as it is, the text with the
/// number of times it came again where an hour has passed since it was written, or, where the log let go of what it
/// remembered, the line that says so before the text.
fn to_write(said: &mut Said, now_ms: u64, text: &str) -> Option<String> {
    match said.take(now_ms, text) {
        Say::NotAgain => None,
        Say::It { again: 0 } => Some(text.to_string()),
        Say::It { again } => Some(with_count(text, again)),
        Say::ItAfterForgetting => Some(format!(
            "the log said more than {REMEMBERED} different lines and forgot which: lines said before may be said again\n{text}"
        )),
    }
}

/// Says the text, with its time. A text said before is left out and counted until an hour has passed since it was last
/// written; the first saying after that writes it again, with how many times it came in between.
pub fn say(text: impl AsRef<str>) {
    let text = text.as_ref();
    let written = to_write(&mut said(), now(), text);
    if let Some(lines) = written {
        write(&lines);
    }
}

/// Says how many lines were left out as repeats and are in no line written, since this was last asked, where there were
/// any. The engine asks it as it ends in order, so that a fault that came again and stopped before its hour was up is
/// counted.
pub fn left_out() {
    let count = said().left_out();
    if count > 0 {
        write(&format!("lines left out as repeats and said in no line above: {count}"));
    }
}

/// Says what the format makes, as [`say`] says a text: `engine_log::say!("{fault} at {place}")`.
#[macro_export]
macro_rules! say {
    ($($arg:tt)*) => {
        $crate::say(::std::format!($($arg)*))
    };
}

/// Has a panic of any thread said through the log, with its time, as the standard library's own hook does not: it writes
/// without one. The stack of the panic follows where the environment asks for it (`RUST_BACKTRACE`), as the standard
/// library's hook gives it, since where the engine panicked is what says why it did.
pub fn say_panics() {
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let backtrace = std::backtrace::Backtrace::capture();
        // default: a thread with no name is said as one, which is what it is.
        let mut text = format!("thread '{}' {info}", thread.name().unwrap_or("<unnamed>"));
        if backtrace.status() == std::backtrace::BacktraceStatus::Captured {
            text = format!("{text}\nstack backtrace:\n{backtrace}");
        }
        say(text);
    }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_date_is_counted_in_days_from_the_start_of_1970_and_back() {
        for (date, days) in [((1970, 1, 1), 0), ((2000, 2, 29), 11_016), ((2026, 10, 25), 20_751)] {
            assert_eq!(days_from_civil(date.0, date.1, date.2), Some(days));
            let (year, month, day) = civil_date(days);
            assert_eq!((year, i64::from(month), i64::from(day)), date);
        }
        for (year, month, day) in [(2025, 2, 29), (1900, 2, 29), (2026, 4, 31), (2026, 13, 1), (2026, 1, 0)] {
            assert_eq!(days_from_civil(year, month, day), None, "{year}-{month}-{day}");
        }
    }

    use super::*;

    // The format is the time to the second in UTC, a space, and the line; each line of a text has it. Fails where the
    // date is read wrong (the day counts of 2026-12-03 and of a leap day), a line goes without its time, or the end of
    // the text gets a line of its own.
    #[test]
    fn each_line_of_a_text_begins_with_its_time_in_utc() {
        assert_eq!(utc(1_796_285_743_000), "2026-12-03T08:15:43Z");
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_400_000), "2000-02-29T00:00:00Z");
        assert_eq!(
            lines(1_796_285_743_000, "one\ntwo\n"),
            "2026-12-03T08:15:43Z one\n2026-12-03T08:15:43Z two\n"
        );
    }

    // A text said again is left out, counted, until an hour has passed since it was last written, then written with how many
    // came between; the hour counts from that write and not from the first, and two texts are counted apart. The time is
    // given, so that the test does not wait. Fails where a repeat inside the hour is written (the hour is less), a repeat is
    // not written at the hour (the text is never said again), the count is lost or goes to the other text, or the hour is
    // counted from the first writing.
    #[test]
    fn a_text_said_again_is_written_at_the_hour_with_how_many_came_between() {
        let mut said = Said::new();
        assert_eq!(said.take(0, "one"), Say::It { again: 0 });
        assert_eq!(said.take(1, "two"), Say::It { again: 0 });
        assert_eq!(said.take(10, "one"), Say::NotAgain);
        assert_eq!(said.take(20, "one"), Say::NotAgain);
        assert_eq!(said.take(30, "two"), Say::NotAgain);
        assert_eq!(said.take(AN_HOUR - 1, "one"), Say::NotAgain);
        assert_eq!(said.take(AN_HOUR, "one"), Say::It { again: 3 });
        assert_eq!(said.take(AN_HOUR + 1, "one"), Say::NotAgain);
        // From the write at the hour, not from the first: one more hour less a millisecond is not enough.
        assert_eq!(said.take(2 * AN_HOUR - 1, "one"), Say::NotAgain);
        assert_eq!(said.take(2 * AN_HOUR, "one"), Say::It { again: 2 });
        // The other text was never written again, and kept its own count.
        assert_eq!(said.take(2 * AN_HOUR, "two"), Say::It { again: 1 });
        // A clock set back to before the last write is no hour that passed: the saying is left out and counted, and the
        // hour is judged from the last write once the clock is past it again.
        assert_eq!(said.take(AN_HOUR, "one"), Say::NotAgain);
        assert_eq!(said.take(3 * AN_HOUR, "one"), Say::It { again: 1 });
    }

    // What is written for a saying, as `say` writes it: the text the first time, nothing for a repeat within the hour, the
    // text and the line with the count once the hour has passed, and, past the bound of what is remembered, the line that
    // says what was let go of before the text. Fails where the count is dropped from the text written at the hour, a
    // repeat inside the hour is written, or the arms are exchanged.
    #[test]
    fn what_a_saying_writes_is_the_text_then_nothing_within_the_hour_then_the_text_with_its_count() {
        let mut said = Said::new();
        assert_eq!(
            to_write(&mut said, 0, "first\nsecond").as_deref(),
            Some("first\nsecond")
        );
        assert_eq!(to_write(&mut said, 5, "first\nsecond"), None);
        assert_eq!(to_write(&mut said, AN_HOUR - 1, "first\nsecond"), None);
        assert_eq!(
            to_write(&mut said, AN_HOUR, "first\nsecond").as_deref(),
            Some("first\nsecond\n(the text above came 2 more since it was last written)")
        );
        assert_eq!(to_write(&mut said, AN_HOUR + 1, "first\nsecond"), None);
        let mut said = Said::new();
        for n in 0..REMEMBERED {
            to_write(&mut said, 0, &format!("text {n}"));
        }
        let forgot = to_write(&mut said, 1, "one more").expect("the text is written");
        assert!(forgot.starts_with("the log said more than"), "{forgot}");
        assert!(forgot.ends_with("\none more"), "{forgot}");
    }

    // A text written again says, in a line of its own after it, how many times it came again, and each line of both has its
    // time, a text of several lines too. Fails where the count is on no line, is another's, or a line has no time.
    #[test]
    fn a_text_written_again_is_followed_by_how_many_times_it_came_in_a_line_of_its_own() {
        assert_eq!(
            lines(1_796_285_743_000, &with_count("first\nsecond", 3)),
            "2026-12-03T08:15:43Z first\n2026-12-03T08:15:43Z second\n2026-12-03T08:15:43Z (the text above came 3 more since it was last written)\n"
        );
    }

    // What is counted and in no line written is what the end says, and it is counted anew once asked. Fails where a repeat
    // that was written in a line is counted again at the end, or one not written is lost.
    #[test]
    fn the_end_counts_the_repeats_that_are_in_no_line() {
        let mut said = Said::new();
        said.take(0, "one");
        said.take(1, "one");
        said.take(2, "one");
        said.take(3, "two");
        said.take(4, "two");
        // Two of "one" and one of "two" are left out so far.
        // Written at the hour, "one" takes its two into its line: only the one of "two" stays in no line.
        assert_eq!(said.take(AN_HOUR, "one"), Say::It { again: 2 });
        said.take(AN_HOUR + 1, "one");
        assert_eq!(said.left_out(), 2);
        assert_eq!(said.left_out(), 0);
    }

    // A panic is said through the log, so that each line of it has its time, as the standard library's own hook writes
    // none, and its stack follows where the environment asks for it, each line with its time too. The test runs itself
    // again in a process of its own, where the hook is set and the panic made, and reads what that process wrote to its
    // standard error. Fails where a line of the panic has no time, the panic is not said, or the stack the environment
    // asked for is not.
    #[test]
    fn a_panic_is_said_with_its_time_on_each_line() {
        const CHILD: &str = "ENGINE_LOG_TEST_PANICS";
        if std::env::var_os(CHILD).is_some() {
            say_panics();
            panic!("the panic of the test");
        }
        let out = std::process::Command::new(std::env::current_exe().expect("the test's own program"))
            .args(["--exact", "tests::a_panic_is_said_with_its_time_on_each_line"])
            .env(CHILD, "1")
            .env("RUST_BACKTRACE", "1")
            .output()
            .expect("the test runs again");
        let said = String::from_utf8(out.stderr).expect("the log is text");
        assert!(said.contains("the panic of the test"), "{said:?}");
        // The stack is said whether or not the build kept the names of its frames: a frame is a line numbered from 0.
        let framed = said.lines().any(|line| {
            let (_, rest) = line.split_once(' ').unwrap_or((line, ""));
            rest.trim_start().starts_with("0:")
        });
        assert!(
            said.contains("stack backtrace:") && framed,
            "the stack the environment asked for is not said: {said:?}"
        );
        for line in said.lines() {
            let (time, _) = line.split_once(' ').unwrap_or((line, ""));
            let digits = time.bytes().enumerate().all(|(at, b)| match at {
                4 | 7 => b == b'-',
                10 => b == b'T',
                13 | 16 => b == b':',
                19 => b == b'Z',
                _ => b.is_ascii_digit(),
            });
            assert!(
                time.len() == 20 && digits,
                "a line without its time: {line:?} in {said:?}"
            );
        }
    }

    // A text said twice within the hour is written once, and an orderly end says how many lines were left out, only where
    // there were any.
    // The test runs itself again in a process of its own, as the engine's process says things and ends, and reads what
    // that process wrote to its standard error. Fails where a repeat is written, a text said once is not, the end does not
    // say the count, or says one where none was left out.
    #[test]
    fn a_text_said_twice_is_written_once_and_the_end_says_how_many_were_left_out() {
        const CHILD: &str = "ENGINE_LOG_TEST_REPEATS";
        if let Ok(mode) = std::env::var(CHILD) {
            say("one");
            if mode == "repeats" {
                say("one");
            }
            say("two");
            left_out();
            return;
        }
        let said = |mode: &str| -> Vec<String> {
            let out = std::process::Command::new(std::env::current_exe().expect("the test's own program"))
                .args([
                    "--exact",
                    "tests::a_text_said_twice_is_written_once_and_the_end_says_how_many_were_left_out",
                ])
                .env(CHILD, mode)
                .output()
                .expect("the test runs again");
            let log = String::from_utf8(out.stderr).expect("the log is text");
            log.lines()
                .map(|line| line.split_once(' ').map_or(line, |(_, rest)| rest).to_string())
                .collect()
        };
        assert_eq!(
            said("repeats"),
            ["one", "two", "lines left out as repeats and said in no line above: 1"]
        );
        assert_eq!(said("none"), ["one", "two"]);
    }

    // What the log remembers is bounded: past the number of texts it keeps it lets them go and says so, and a text said
    // before may then be said again. Fails where the memory grows with the texts.
    #[test]
    fn the_log_lets_go_of_what_it_remembers_past_its_bound() {
        let mut said = Said::new();
        for n in 0..REMEMBERED {
            assert_eq!(said.take(0, &format!("text {n}")), Say::It { again: 0 });
        }
        assert_eq!(said.take(1, "text 0"), Say::NotAgain);
        assert_eq!(said.take(2, "one more"), Say::ItAfterForgetting);
        assert_eq!(said.texts.len(), 1);
        assert_eq!(said.take(3, "text 0"), Say::It { again: 0 });
    }
}
