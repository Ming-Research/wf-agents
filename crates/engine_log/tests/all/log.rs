//! The engine's log as a program that uses it sees it: the times it writes, and what a process of the engine says to its
//! standard error, read from outside as the owner reads `engine.log`.

use std::process::Command;
use std::thread;

use engine_log::{REMEMBERED, left_out, lines, say, utc};

/// Runs this test again in a process of its own, with `mode` in the variable `name`, and gives each line it wrote to its
/// standard error, as written.
fn written_by_a_run_of(test: &str, name: &str, mode: &str) -> Vec<String> {
    let out = Command::new(std::env::current_exe().expect("the test's own program"))
        .args(["--exact", test])
        .env(name, mode)
        .output()
        .expect("the test runs again");
    String::from_utf8(out.stderr)
        .expect("the log is text")
        .lines()
        .map(str::to_string)
        .collect()
}

/// A line of the log, as `(time, text)`; the time must have the shape `2026-12-03T08:15:43Z`.
fn parts(line: &str) -> (&str, &str) {
    let (time, text) = line.split_once(' ').unwrap_or((line, ""));
    let shape = "dddd-dd-ddTdd:dd:ddZ";
    let shaped = time.len() == shape.len()
        && time.chars().zip(shape.chars()).all(|(got, want)| match want {
            'd' => got.is_ascii_digit(),
            _ => got == want,
        });
    assert!(shaped, "a line without its time: {line:?}");
    (time, text)
}

// The time is the civil date and time in UTC of the milliseconds, the milliseconds cut off, as Python's
// `datetime.fromtimestamp(ms // 1000, timezone.utc)` gives them. The vectors are where a calendar goes wrong: the leap
// day of a year divisible by 400 (2000, 2400), the day a century that is no leap year skips (2100-02-28 and then
// 2100-03-01), the last second of a day and of a year, and the largest year of four digits.
#[test]
fn the_time_of_a_line_is_the_utc_time_of_the_milliseconds_where_the_calendar_is_hard() {
    let vectors: [(u64, &str); 14] = [
        (0, "1970-01-01T00:00:00Z"),
        (999, "1970-01-01T00:00:00Z"),
        (86_399_999, "1970-01-01T23:59:59Z"),
        (951_782_400_000, "2000-02-29T00:00:00Z"),
        (951_868_800_000, "2000-03-01T00:00:00Z"),
        (1_709_164_800_000, "2024-02-29T00:00:00Z"),
        (1_709_251_200_000, "2024-03-01T00:00:00Z"),
        (1_893_455_999_999, "2029-12-31T23:59:59Z"),
        (1_893_456_000_000, "2030-01-01T00:00:00Z"),
        (4_107_456_000_000, "2100-02-28T00:00:00Z"),
        (4_107_542_399_999, "2100-02-28T23:59:59Z"),
        (4_107_542_400_000, "2100-03-01T00:00:00Z"),
        (13_574_563_200_000, "2400-02-29T00:00:00Z"),
        (253_402_300_799_000, "9999-12-31T23:59:59Z"),
    ];
    for (ms, wanted) in vectors {
        assert_eq!(utc(ms), wanted, "{ms}");
    }
}

// A clock far past any date is still told as a time and never a panic: the engine writes its log from where a fault may
// already be, so that a line must not be a second fault. Fails where the conversion overflows.
#[test]
fn the_largest_time_is_told_without_a_panic() {
    let time = utc(u64::MAX);
    assert!(time.ends_with('Z') && time.contains('T'), "{time}");
}

// Each line of a text that has several is stamped, a blank line too, and the end of a line made of a carriage return and
// a line feed leaves no carriage return in the line. Fails where a line goes without its time or keeps a `\r`.
#[test]
fn each_line_of_a_text_with_blank_lines_and_carriage_returns_has_its_time() {
    assert_eq!(
        lines(1_796_285_743_000, "a\n\nb"),
        "2026-12-03T08:15:43Z a\n2026-12-03T08:15:43Z \n2026-12-03T08:15:43Z b\n"
    );
    assert_eq!(
        lines(1_796_285_743_000, "a\r\nb\r\n"),
        "2026-12-03T08:15:43Z a\n2026-12-03T08:15:43Z b\n"
    );
}

// Threads that say the same text at once write it once, and the lines left out are counted exactly: four threads of fifty
// say one text each, so that of the two hundred, one is written and one hundred and ninety-nine are counted. The test
// runs itself in a process of its own and reads what that wrote. Fails where two threads both find the text new, where a
// repeat is lost from the count, or where a line is written whole to one and in pieces with another's.
#[test]
fn threads_that_say_the_same_text_write_it_once_and_the_count_is_exact() {
    const CHILD: &str = "ENGINE_LOG_TEST_THREADS";
    if std::env::var_os(CHILD).is_some() {
        let threads: Vec<_> = (0..4)
            .map(|_| {
                thread::spawn(|| {
                    for _ in 0..50 {
                        say("the same fault");
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("a thread ends");
        }
        say("after the threads");
        left_out();
        return;
    }
    let log = written_by_a_run_of(
        "log::threads_that_say_the_same_text_write_it_once_and_the_count_is_exact",
        CHILD,
        "1",
    );
    let texts: Vec<&str> = log.iter().map(|line| parts(line).1).collect();
    assert_eq!(
        texts,
        [
            "the same fault",
            "after the threads",
            "lines left out as repeats and said in no line above: 199"
        ]
    );
}

// A text of several lines is one text: it is written whole once, each line with its time, and said again it is left out
// and counted as one. The test runs itself in a process of its own. Fails where its lines are told apart and counted
// each, or where a line of it goes without its time.
#[test]
fn a_text_of_several_lines_is_one_text_with_the_time_on_each_line() {
    const CHILD: &str = "ENGINE_LOG_TEST_SEVERAL_LINES";
    if std::env::var_os(CHILD).is_some() {
        say("first\nsecond");
        say("first\nsecond");
        left_out();
        return;
    }
    let log = written_by_a_run_of(
        "log::a_text_of_several_lines_is_one_text_with_the_time_on_each_line",
        CHILD,
        "1",
    );
    let texts: Vec<&str> = log.iter().map(|line| parts(line).1).collect();
    assert_eq!(
        texts,
        [
            "first",
            "second",
            "lines left out as repeats and said in no line above: 1"
        ]
    );
}

// A run that says more different texts than the log remembers has the log say once that it forgot, and a text said before
// is written again: what is let go is let go. The test runs itself in a process of its own and reads its standard error.
// Fails where the memory grows without bound (nothing is forgotten, so the first text is never written twice), where the
// log forgets without saying so, or where it says so more than once.
#[test]
fn a_run_that_says_more_texts_than_the_log_remembers_says_it_forgot_once_and_says_the_first_again() {
    const CHILD: &str = "ENGINE_LOG_TEST_FORGETS";
    if std::env::var_os(CHILD).is_some() {
        for n in 0..=REMEMBERED {
            say(format!("text {n}"));
        }
        say("text 0");
        say("text 0");
        left_out();
        return;
    }
    let log = written_by_a_run_of(
        "log::a_run_that_says_more_texts_than_the_log_remembers_says_it_forgot_once_and_says_the_first_again",
        CHILD,
        "1",
    );
    let texts: Vec<&str> = log.iter().map(|line| parts(line).1).collect();
    let forgot = |text: &&str| text.starts_with("the log said more than");
    assert_eq!(texts.iter().filter(|text| forgot(text)).count(), 1, "said once");
    let at = texts.iter().position(forgot).expect("it said it forgot");
    // It forgot as the text past what it remembers came, and said so before that text.
    assert_eq!(texts[at - 1], format!("text {}", REMEMBERED - 1));
    assert_eq!(texts[at + 1], format!("text {REMEMBERED}"));
    // The first text is written again, once, and its second saying is left out and counted.
    assert_eq!(texts.iter().filter(|text| **text == "text 0").count(), 2);
    assert_eq!(
        texts.last().copied(),
        Some("lines left out as repeats and said in no line above: 1")
    );
}

// What the log decides for each saying is judged against a plain model written here from the owner's rule (a text is
// written the first time; said again it is counted and left out until an hour has passed since it was last written; the
// next saying then writes it with the count), over a long run of sayings of five texts at times chosen to sit on each side
// of the hour: the same instant, a millisecond on, ten minutes on, an hour less a millisecond on, exactly an hour on, and
// two hours on. Nothing may be lost: the repeats counted in the lines written, and those `left_out` says at the end, are
// all the repeats there were. Fails where a decision differs from the model's, or a repeat is counted in no line or in two.
#[test]
fn the_decisions_of_a_long_run_agree_with_a_plain_model_and_no_repeat_is_lost_or_counted_twice() {
    use engine_log::{AN_HOUR, Say, Said};
    use std::collections::BTreeMap;

    let steps = [0, 1, 600_000, AN_HOUR - 1, AN_HOUR, 2 * AN_HOUR];
    let mut said = Said::new();
    // For each text: when it was last written and how many times it came again since.
    let mut model: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    let (mut now, mut seed, mut repeats, mut counted_in_lines) = (1_000_000u64, 12345u64, 0u64, 0u64);
    for n in 0..5000 {
        // A linear congruential generator, so that the run is the same each time.
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        now += steps[(seed >> 33) as usize % steps.len()];
        let text = (seed >> 41) % 5;
        let wanted = match model.get_mut(&text) {
            None => {
                model.insert(text, (now, 0));
                Say::It { again: 0 }
            }
            Some((at, again)) if now - *at < AN_HOUR => {
                *again += 1;
                repeats += 1;
                Say::NotAgain
            }
            Some((at, again)) => {
                let counted = std::mem::take(again);
                *at = now;
                counted_in_lines += counted;
                Say::It { again: counted }
            }
        };
        assert_eq!(said.take(now, &format!("fault {text}")), wanted, "saying {n} at {now}");
    }
    assert!(repeats > 100 && counted_in_lines > 0, "the run exercised both arms");
    assert_eq!(said.left_out(), repeats - counted_in_lines);
    assert_eq!(said.left_out(), 0, "what was said is counted once");
}

// What the log lets go of when it passes its bound it does not count as written: a text said again many times and then
// forgotten has those repeats in no line, so the end still says them. Fails where forgetting drops the count of the texts
// forgotten, so that a fault which repeated and then was forgotten is not counted anywhere.
#[test]
fn repeats_of_a_text_the_log_then_forgot_are_still_counted_at_the_end() {
    use engine_log::{Say, Said};

    let mut said = Said::new();
    assert_eq!(said.take(0, "the fault"), Say::It { again: 0 });
    for _ in 0..7 {
        assert_eq!(said.take(1, "the fault"), Say::NotAgain);
    }
    for n in 0..REMEMBERED {
        said.take(2, &format!("other {n}"));
    }
    assert_eq!(said.left_out(), 7);
}
