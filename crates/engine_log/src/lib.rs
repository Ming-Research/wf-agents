//! The engine's log, which is what the engine's process writes to its standard error: every line begins with its time,
//! in UTC, and a text said once is not said again in the same run, only counted, so that one fault repeated thousands of
//! times is one line and the count of what was left out is said as the engine ends.
//!
//! The engine's code writes here and never to standard error itself: the lint `clippy::print_stderr` refuses it in every
//! crate that runs in the engine's process.

#[cfg(test)]
#[macro_use]
extern crate test_support;

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many different texts the log remembers having said. Past it, what it remembers is let go and one line says so,
/// so that a text that changes at every line (a number in it) cannot make the log grow without end.
pub const REMEMBERED: usize = 4096;

/// What the log remembers of what it said: the hash of each text, and how many lines were left out since.
#[derive(Debug, Default)]
pub struct Said {
    texts: BTreeSet<u64>,
    /// How many lines were left out since the last [`Said::left_out`].
    left_out: u64,
}

/// What to do with a text the log was given.
#[derive(Debug, PartialEq, Eq)]
pub enum Say {
    /// Say it.
    It,
    /// Say it, after saying that what the log remembered was let go of, for the texts were more than it remembers.
    ItAfterForgetting,
    /// It was said already: leave it out.
    NotAgain,
}

impl Said {
    pub const fn new() -> Said {
        Said {
            texts: BTreeSet::new(),
            left_out: 0,
        }
    }

    /// Whether the text is to be said, and notes it as said.
    pub fn take(&mut self, text: &str) -> Say {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let key = hasher.finish();
        if self.texts.contains(&key) {
            self.left_out += 1;
            return Say::NotAgain;
        }
        let forgetting = self.texts.len() >= REMEMBERED;
        if forgetting {
            self.texts.clear();
        }
        self.texts.insert(key);
        if forgetting { Say::ItAfterForgetting } else { Say::It }
    }

    /// How many lines were left out since this was last asked, and none are counted again.
    pub fn left_out(&mut self) -> u64 {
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
    // The civil date of a day count from 1970-01-01, as Howard Hinnant's days_from_civil inverts it.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// What this run of the engine has said.
static SAID: Mutex<Said> = Mutex::new(Said::new());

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

/// Says the text, with its time, unless it was said already in this run, in which case it is only counted.
pub fn say(text: impl AsRef<str>) {
    let text = text.as_ref();
    // default: a panic while the log is held leaves what it remembers as it was, which is no worse than a lock that is gone.
    let taken = SAID.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take(text);
    match taken {
        Say::NotAgain => {}
        Say::It => write(text),
        Say::ItAfterForgetting => {
            write(&format!(
                "the log said more than {REMEMBERED} different lines and forgot which: lines said before may be said again"
            ));
            write(text);
        }
    }
}

/// Says how many lines were left out as repeats since this was last asked, where there were any. The engine asks it as it
/// ends.
pub fn left_out() {
    // default: as in `say`, a lock a panic left held is taken as it is.
    let count = SAID.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).left_out();
    if count > 0 {
        write(&format!("lines said before and left out as repeats: {count}"));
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

    // A text said is not said again, a different one is, and the repeats are counted until asked, then counted anew.
    // Fails where a repeat is said or a different text is taken for one.
    #[test]
    fn a_text_said_is_left_out_afterwards_and_counted() {
        let mut said = Said::new();
        assert_eq!(said.take("one"), Say::It);
        assert_eq!(said.take("one"), Say::NotAgain);
        assert_eq!(said.take("one"), Say::NotAgain);
        assert_eq!(said.take("two"), Say::It);
        assert_eq!(said.left_out(), 2);
        assert_eq!(said.left_out(), 0);
        assert_eq!(said.take("two"), Say::NotAgain);
        assert_eq!(said.left_out(), 1);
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

    // A text said twice is written once, and an orderly end says how many lines were left out, only where there were any.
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
            ["one", "two", "lines said before and left out as repeats: 1"]
        );
        assert_eq!(said("none"), ["one", "two"]);
    }

    // What the log remembers is bounded: past the number of texts it keeps it lets them go and says so, and a text said
    // before may then be said again. Fails where the memory grows with the texts.
    #[test]
    fn the_log_lets_go_of_what_it_remembers_past_its_bound() {
        let mut said = Said::new();
        for n in 0..REMEMBERED {
            assert_eq!(said.take(&format!("text {n}")), Say::It);
        }
        assert_eq!(said.take("text 0"), Say::NotAgain);
        assert_eq!(said.take("one more"), Say::ItAfterForgetting);
        assert_eq!(said.texts.len(), 1);
        assert_eq!(said.take("text 0"), Say::It);
    }
}
