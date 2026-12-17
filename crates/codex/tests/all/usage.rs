//! The read of the usage of an account from what the program's app-server prints (`codex::usage`), tried on the edges
//! of what it prints and of what a window can be.
//!
//! The reference is the JSON-RPC 2.0 specification for what is a response to a request (a response holds `result` or
//! `error`, never `method`, and carries the id of the request, whose type it keeps), and the shape of the app-server's
//! answer to `account/rateLimits/read` as `codex-rs/app-server-protocol` gives it: `rateLimits` with `primary` and
//! `secondary` windows of `usedPercent` (an integer), `windowDurationMins` and `resetsAt` (Unix seconds), each of
//! which may be null. The answers are fixtures, some using values the engine observed.

use codex::usage::{answered, read};
use program::{UsageSaid, Window};

/// The time of the read: 10 000 seconds before the first reset below.
const NOW: u64 = 1_796_990_000_000;

/// An answer of the usage request with these two windows as the protocol gives each of them (a JSON object or `null`).
fn answer(primary: &str, secondary: &str, allowed: &str) -> String {
    format!(
        r#"{{"id":1,"result":{{"ordinaryUsageAllowed":{allowed},"rateLimits":{{"limitId":"codex","primary":{primary},"secondary":{secondary},"credits":null,"planType":"pro"}},"rateLimitsByLimitId":null}}}}"#
    )
}

const FIVE_HOURS: &str = r#"{"usedPercent":23,"windowDurationMins":300,"resetsAt":1797000000}"#;
const WEEK: &str = r#"{"usedPercent":4,"windowDurationMins":10080,"resetsAt":1797500000}"#;

fn windows(said: Result<UsageSaid, String>) -> Vec<Window> {
    match said {
        Ok(UsageSaid::Windows(windows)) => windows,
        other => panic!("not windows: {other:?}"),
    }
}

// A window is told by its length and not by whether the service lists it first or second: the weekly window named
// first, the five-hour window second, reads as the same two windows, the weekly one the one that lapses. Fails where a
// window is named or marked by its place.
#[test]
fn a_window_is_told_by_its_length_and_not_by_its_place() {
    let text = answer(WEEK, FIVE_HOURS, "true");
    let read = windows(read(text.as_bytes(), NOW));
    let by_name: Vec<(&str, bool, Option<u64>)> = read.iter().map(|w| (w.name.as_str(), w.lapses, w.resets)).collect();
    assert_eq!(
        by_name,
        [
            ("five_hour", false, Some(1_797_000_000_000)),
            ("seven_day", true, Some(1_797_500_000_000)),
        ]
    );
}

// An account whose service names one window only is read, that one the one a quota lapses at, and a window that is
// neither of the service's two lengths is named by its minutes. Fails where a missing window is a fault, or the
// length is not in the name.
#[test]
fn one_window_alone_is_read_and_a_length_of_neither_kind_is_named_by_its_minutes() {
    let only_week = windows(read(answer("null", WEEK, "true").as_bytes(), NOW));
    assert_eq!(only_week.len(), 1);
    assert_eq!((only_week[0].name.as_str(), only_week[0].lapses), ("seven_day", true));
    let odd = r#"{"usedPercent":50,"windowDurationMins":60,"resetsAt":1796991800}"#;
    let odd = windows(read(answer(odd, "null", "true").as_bytes(), NOW));
    assert_eq!(odd[0].name, "60_minute");
    assert_eq!(odd[0].utilization, Some(0.5));
    assert_eq!(
        odd[0].length,
        Some(3_600_000),
        "a cycle is as long as the window's minutes say"
    );
}

// What a window says of what it uses is exact at the ends: 0 and 100 are read, 100 is full and refused where the
// service does not say the usage is let through, and 0 is not. Fails where an end is taken for outside the range, or
// where 99 is taken for full.
#[test]
fn a_share_of_none_and_of_all_is_read_and_only_all_is_full() {
    let with = |used: u32| {
        let window = format!(r#"{{"usedPercent":{used},"windowDurationMins":300,"resetsAt":1797000000}}"#);
        windows(read(answer(&window, "null", "null").as_bytes(), NOW))
    };
    let (none, nearly, all) = (with(0), with(99), with(100));
    assert_eq!(
        (none[0].utilization, none[0].refused, none[0].allowed),
        (Some(0.0), false, true)
    );
    assert_eq!((nearly[0].utilization, nearly[0].refused), (Some(0.99), false));
    assert_eq!(
        (all[0].utilization, all[0].refused, all[0].allowed),
        (Some(1.0), true, false)
    );
}

// The service's word that the usage is not let through does not hide a window it names as full: the windows are given,
// the full one refused, not the bare limit. Fails where the limit with no window is given in its place, which loses
// the reset of the window.
#[test]
fn a_full_window_is_given_with_its_reset_even_where_the_service_says_the_usage_is_not_let_through() {
    let full = r#"{"usedPercent":100,"windowDurationMins":10080,"resetsAt":1797500000}"#;
    let read = windows(read(answer(FIVE_HOURS, full, "false").as_bytes(), NOW));
    let refused: Vec<(&str, bool, Option<u64>)> = read.iter().map(|w| (w.name.as_str(), w.refused, w.resets)).collect();
    assert_eq!(
        refused,
        [
            ("five_hour", false, Some(1_797_000_000_000)),
            ("seven_day", true, Some(1_797_500_000_000))
        ]
    );
}

// A reset is held to the window's length from now at its two edges, with one minute for the two clocks: a reset exactly
// that far is read, one a millisecond past it is not, and so on its early side. Fails where the check is looser or
// tighter than a minute and the window's length.
#[test]
fn a_reset_at_the_edge_of_what_a_window_allows_is_read_and_one_past_it_is_not() {
    let reset = |at_ms: i64| {
        // Whole seconds only: the answer's unit is the second.
        let at = at_ms.div_euclid(1000);
        let window = format!(r#"{{"usedPercent":10,"windowDurationMins":300,"resetsAt":{at}}}"#);
        read(answer(&window, "null", "true").as_bytes(), NOW)
    };
    let now = NOW as i64;
    let last = now + 300 * 60_000 + 60_000;
    let first = now - 60_000;
    assert!(reset(last).is_ok(), "{:?}", reset(last));
    assert!(reset(first).is_ok(), "{:?}", reset(first));
    let late = reset(last + 1000).unwrap_err();
    assert!(late.contains("resetsAt"), "{late}");
    let early = reset(first - 1000).unwrap_err();
    assert!(early.contains("resetsAt"), "{early}");
}

#[test]
fn two_weekly_readings_keep_their_shares_and_resets_a_second_apart() {
    // Values observed in the same weekly window. Build the JSON-RPC answers from those values.
    let samples = [
        (1_797_416_116_000, 7, 1_798_019_658_000, 0.07),
        (1_797_416_713_000, 10, 1_798_019_659_000, 0.10),
    ];
    for (observed_at, used, resets, share) in samples {
        let seconds = resets / 1000;
        let window = format!(r#"{{"usedPercent":{used},"windowDurationMins":10080,"resetsAt":{seconds}}}"#);
        let readings = windows(read(answer("null", &window, "true").as_bytes(), observed_at));
        let [week] = readings.as_slice() else {
            panic!("expected one weekly window, got {readings:?}");
        };
        assert_eq!(week.name, "seven_day");
        assert_eq!(week.utilization, Some(share));
        assert_eq!(week.resets, Some(resets));
    }
}

// A reset the answer leaves out altogether, not as null, is a reset not known, as a null one is; one with a fraction
// is no whole number of seconds and one too large to be milliseconds is no number the read can use, and neither
// panics. Fails where a missing key is a fault, or a number out of range is a panic or is read.
#[test]
fn a_reset_that_is_left_out_is_not_known_and_one_that_is_not_a_second_is_said_so_without_a_panic() {
    let without = r#"{"usedPercent":10,"windowDurationMins":300}"#;
    let read_without = windows(read(answer(without, "null", "true").as_bytes(), NOW));
    assert_eq!(read_without[0].resets, None);
    for bad in [
        "1797000000.5",
        "9223372036854775807",
        "-9223372036854775808",
        "1e10",
        "true",
        "[]",
    ] {
        let window = format!(r#"{{"usedPercent":10,"windowDurationMins":300,"resetsAt":{bad}}}"#);
        let why = read(answer(&window, "null", "true").as_bytes(), NOW).unwrap_err();
        assert!(why.contains("resetsAt"), "{bad}: {why}");
    }
}

// A window as long as a number can be is read without overflow. Fails (as a panic or a wrong refusal) where the
// window's length in milliseconds overflows.
#[test]
fn a_window_of_the_longest_length_a_number_holds_does_not_overflow() {
    let window = r#"{"usedPercent":10,"windowDurationMins":9223372036854775807,"resetsAt":1797000000}"#;
    let read = windows(read(answer(window, "null", "true").as_bytes(), NOW));
    assert_eq!(read[0].name, "9223372036854775807_minute");
}

// A time of the read that is no time a signed number holds is no read, and says why, and does not panic. A time of the
// beginning of 1970 holds nothing within a minute of any reset, so it is no read either.
#[test]
fn a_time_of_the_read_out_of_range_is_no_usage_and_says_why() {
    let text = answer(FIVE_HOURS, WEEK, "true");
    let why = read(text.as_bytes(), u64::MAX).unwrap_err();
    assert!(why.contains("time"), "{why}");
    let early = read(text.as_bytes(), 0).unwrap_err();
    assert!(early.contains("resetsAt"), "{early}");
}

// What the program prints round the answer does not change what is read: lines that are not JSON, a notification
// without an id, the answer to `initialize`, text that is no UTF-8, carriage returns, and an answer with no newline at
// its end. Fails where any of them is taken for the answer or hides it.
#[test]
fn the_answer_is_found_among_what_else_the_program_prints() {
    let mut output: Vec<u8> = Vec::new();
    output.extend_from_slice(b"starting up\n\xff\xfe not utf-8\n");
    output.extend_from_slice(b"{\"method\":\"account/rateLimits/updated\",\"params\":{}}\r\n");
    output.extend_from_slice(b"{\"id\":0,\"result\":{\"userAgent\":\"codex/0.172.0\"}}\r\n");
    output.extend_from_slice(answer(FIVE_HOURS, WEEK, "true").as_bytes());
    let read = windows(read(&output, NOW));
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].name, "five_hour");
}

// The first answer to the request is the answer: a second line with the same id, which no program should print, does not
// change what was read. Fails where the last line wins.
#[test]
fn the_first_answer_to_the_request_is_the_answer() {
    let first = answer(FIVE_HOURS, "null", "true");
    let second = answer(WEEK, "null", "true");
    let read = windows(read(format!("{first}\n{second}\n").as_bytes(), NOW));
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].name, "five_hour");
}

// An id that is the text "1" is no answer to the request of id 1: JSON-RPC keeps the type of the id in the response.
// Fails where a response is matched to the request by its text.
#[test]
fn a_response_with_the_id_as_text_is_not_the_answer_to_the_request() {
    let text = answer(FIVE_HOURS, "null", "true").replacen(r#""id":1"#, r#""id":"1""#, 1);
    assert!(!answered(text.as_bytes()));
    let why = read(text.as_bytes(), NOW).unwrap_err();
    assert!(why.contains("no answer"), "{why}");
}

// A line the app-server sends as a request of its own, with the id 1, is no response to the request of the engine: a
// JSON-RPC response holds `result` or `error` and no `method`. If it were taken for the answer, the program would be
// stopped before the usage came and the read would fail as having no rateLimits. Fails where a line of a method with
// the id 1 is taken for the answer.
#[test]
fn a_request_of_the_servers_own_with_the_id_one_is_not_the_answer() {
    let request = br#"{"id":1,"method":"item/tool/requestUserInput","params":{}}"#;
    assert!(!answered(request));
    // A line that holds neither a result nor an error is no response either.
    assert!(!answered(br#"{"id":1}"#));
}

// An error the app-server answers with is said with its message, and an error with no message says so; an answer that
// has neither a result nor an error is no usage and does not read as an empty one. Fails where any of them gives a
// window or no reason.
#[test]
fn an_error_is_said_with_its_message_and_an_answer_with_neither_result_nor_error_is_no_usage() {
    let with_message = br#"{"id":1,"error":{"code":-32601,"message":"Method not found"}}"#;
    assert!(read(with_message, NOW).unwrap_err().contains("Method not found"));
    let no_message = br#"{"id":1,"error":{"code":-32603}}"#;
    assert!(read(no_message, NOW).unwrap_err().contains("no reason"));
    let neither = br#"{"id":1}"#;
    assert!(read(neither, NOW).is_err());
    let null_result = br#"{"id":1,"result":null}"#;
    assert!(read(null_result, NOW).unwrap_err().contains("rateLimits"));
}

// A window that is no object, or whose share is a number with a fraction, is a read that failed and says which window,
// and not a share rounded off. Fails where a share of 23.5 is read as a share, or a window of the wrong type is
// skipped.
#[test]
fn a_window_of_the_wrong_shape_is_no_usage_and_names_the_window() {
    let fraction = r#"{"usedPercent":23.5,"windowDurationMins":300,"resetsAt":1797000000}"#;
    let why = read(answer(fraction, "null", "true").as_bytes(), NOW).unwrap_err();
    assert!(why.contains("primary") && why.contains("usedPercent"), "{why}");
    let why = read(answer("null", "5", "true").as_bytes(), NOW).unwrap_err();
    assert!(why.contains("secondary"), "{why}");
    let why = read(answer(r#""full""#, "null", "true").as_bytes(), NOW).unwrap_err();
    assert!(why.contains("primary"), "{why}");
}

// A window that is wrong makes the whole read wrong, even where the other is good: an answer with one good window and
// one not is not given as the good window alone, which would show the account as freer than the service says. Fails where
// the bad window is left out and the good one given.
#[test]
fn one_wrong_window_makes_the_whole_read_wrong() {
    let broken = r#"{"usedPercent":150,"windowDurationMins":10080,"resetsAt":1797500000}"#;
    let why = read(answer(FIVE_HOURS, broken, "true").as_bytes(), NOW).unwrap_err();
    assert!(why.contains("secondary") && why.contains("outside 0 to 100"), "{why}");
}
