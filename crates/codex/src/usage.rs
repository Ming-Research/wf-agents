//! The usage of the account `codex` runs under, as the program's app-server says it. The program's stream and hooks
//! say none of it, so the engine starts the app-server for it, gives it three lines of JSON on its standard input and
//! reads the answer to the third. The messages and the answer are those of `codex-rs/app-server-protocol` at
//! `rust-v0.172.0`: `initialize` with the client's name and version, the notification `initialized`, and the request
//! `account/rateLimits/read`, answered with `rateLimits`, whose `primary` and `secondary` windows each hold
//! `usedPercent` (a whole number), `windowDurationMins` and `resetsAt` (Unix seconds), and with
//! `ordinaryUsageAllowed`, the service's own word on whether the account's ordinary usage is let through. What is read
//! is held to what a window can be, since the shapes come from the protocol's definition and no real answer has
//! checked their units: a share outside 0 to 100, a window with no length, or a reset that is not within the window's
//! length from now (seconds taken for milliseconds, or milliseconds for seconds) is no usage, and the read says why.

use program::{Start, UsageSaid, Window};
use serde_json::{Value, json};

/// The id of the request `initialize`.
const INITIALIZE: u64 = 0;

/// The id of the request made after `initialize`, whose answer is what the start waits for.
const READ: u64 = 1;

/// The length of the service's shorter window, in minutes.
const FIVE_HOURS: i64 = 300;

/// The length of the service's longer window, in minutes: the weekly one, which an unused quota is lost at.
const WEEK: i64 = 7 * 24 * 60;

/// How far a reset may lie outside what the window's length allows, in milliseconds: the service's clock and the
/// engine's are not the same.
const SLACK_MS: i64 = 60_000;

/// The start that asks the app-server for the usage of the account it runs under: the arguments of the program, and
/// the three messages on its standard input, each a line.
pub fn start() -> Start {
    asking("account/rateLimits/read", Value::Null)
}

/// The start that gives the app-server one request, of this method with these parameters, none where they are null.
pub(crate) fn asking(method: &str, params: Value) -> Start {
    let mut request = json!({ "id": READ, "method": method });
    if !params.is_null() {
        request["params"] = params;
    }
    let messages = [
        json!({
            "id": INITIALIZE,
            "method": "initialize",
            "params": { "clientInfo": { "name": "wf-agents", "title": "wf-agents", "version": env!("CARGO_PKG_VERSION") } },
        }),
        json!({ "method": "initialized", "params": {} }),
        request,
    ];
    let mut stdin = messages
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes();
    stdin.push(b'\n');
    Start {
        args: vec!["app-server".to_string()],
        stdin,
        files: Vec::new(),
        messages: 0,
    }
}

/// Whether this message is the response to the request made, whether it holds a result or an error: of
/// the id of the request, with a `result` or an `error` and no `method`, which a request of the server's own with the
/// same id holds.
fn is_answer(value: &Value) -> bool {
    value["id"] == READ
        && value.get("method").is_none()
        && (value.get("result").is_some() || value.get("error").is_some())
}

/// Whether this line is the answer to the request made, whether it holds a result or an error.
pub fn answered(line: &[u8]) -> bool {
    // default: a line that is no JSON is not the answer, and what is read of the output says so where none came.
    serde_json::from_slice::<Value>(line).is_ok_and(|value| is_answer(&value))
}

/// The result the app-server answered the request with; or why it gave none, the request being one for `what`.
pub(crate) fn result(output: &[u8], what: &str) -> Result<Value, String> {
    let text = String::from_utf8_lossy(output);
    let mut answer = (text.lines())
        // default: a line that is no JSON is not the answer, which is looked for among the lines that are.
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(is_answer)
        .ok_or_else(|| format!("the app-server gave no answer to the request for {what}"))?;
    if let Some(error) = answer.get("error") {
        // default: an error that gives no message is said to give no reason.
        let said = error["message"].as_str().unwrap_or("it gave no reason");
        return Err(format!("the app-server refused the request for {what}: {said}"));
    }
    Ok(answer["result"].take())
}

/// What all that the app-server printed says of the account's usage: each window `rateLimits` names, by the length it
/// is of; or that the account is at its limit with no window named, where the service says its ordinary usage is not
/// let through and no window is full; or why it says none. `now` is the time of the read, in milliseconds since 1970,
/// which a window's reset is held to.
pub fn read(output: &[u8], now: u64) -> Result<UsageSaid, String> {
    let now = i64::try_from(now).map_err(|_| "the time now is out of the range the read can check".to_string())?;
    let answered = result(output, "the account's usage")?;
    let limits = &answered["rateLimits"];
    if !limits.is_object() {
        return Err("the app-server's answer holds no rateLimits".to_string());
    }
    // The service's word, where it gives one, that the account's ordinary usage is let through or not.
    let permitted = answered["ordinaryUsageAllowed"].as_bool();
    let mut windows = Vec::new();
    for role in ["primary", "secondary"] {
        let window = &limits[role];
        if window.is_null() {
            continue;
        }
        let used = (window["usedPercent"].as_i64())
            .ok_or_else(|| format!("the app-server's {role} window holds no usedPercent as a whole number"))?;
        if !(0..=100).contains(&used) {
            return Err(format!(
                "the app-server's {role} window holds a usedPercent of {used}, which is outside 0 to 100"
            ));
        }
        let minutes = (window["windowDurationMins"].as_i64())
            .filter(|minutes| *minutes > 0)
            .ok_or_else(|| format!("the app-server's {role} window holds no windowDurationMins above zero"))?;
        let resets = match &window["resetsAt"] {
            Value::Null => None,
            at => {
                let at = (at.as_i64()).and_then(|at| at.checked_mul(1000)).ok_or_else(|| {
                    format!("the app-server's {role} window holds no resetsAt as a whole number of seconds")
                })?;
                let last = now
                    .saturating_add(minutes.saturating_mul(60_000))
                    .saturating_add(SLACK_MS);
                if at < now.saturating_sub(SLACK_MS) || at > last {
                    return Err(format!(
                        "the app-server's {role} window resets at {at} ms since 1970, which is not within its {minutes} minutes from now: the unit of resetsAt is not the seconds it is read as"
                    ));
                }
                Some(u64::try_from(at).map_err(|_| format!("the app-server's {role} window resets before 1970"))?)
            }
        };
        let full = used >= 100 && permitted != Some(true);
        windows.push((
            minutes,
            Window {
                name: named(minutes),
                utilization: Some(used as f64 / 100.0),
                resets,
                allowed: !full,
                refused: full,
                lapses: false,
                length: Some(minutes.unsigned_abs().saturating_mul(60_000)),
            },
        ));
    }
    if windows.is_empty() {
        return Err("the app-server's answer names no window of the account's usage".to_string());
    }
    // The longest window is the one an unused quota is lost at.
    let longest = (windows.iter().enumerate())
        .max_by_key(|(at, (minutes, _))| (*minutes, *at))
        .map(|(at, _)| at);
    let mut named: Vec<Window> = windows.into_iter().map(|(_, window)| window).collect();
    if let Some(at) = longest {
        named[at].lapses = true;
    }
    named.sort_by(|a, b| a.name.cmp(&b.name));
    if permitted == Some(false) && !named.iter().any(|window| window.refused) {
        return Ok(UsageSaid::WindowsAndLimit {
            windows: named,
            resets: None,
        });
    }
    Ok(UsageSaid::Windows(named))
}

/// A window's name, as the claude program's are named for the same lengths: by its length where it is one of the two
/// the service has, else by its length in minutes.
fn named(minutes: i64) -> String {
    match minutes {
        FIVE_HOURS => "five_hour".to_string(),
        WEEK => "seven_day".to_string(),
        minutes => format!("{minutes}_minute"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the app-server printed, as the schema of `rust-v0.172.0` gives its answers: the answer to `initialize`,
    /// then the answer to the usage request with the windows given.
    fn printed(result: &str) -> Vec<u8> {
        format!(
            "{}\n{{\"id\":1,\"result\":{result}}}\n",
            r#"{"id":0,"result":{"userAgent":"codex/0.172.0"}}"#
        )
        .into_bytes()
    }

    /// The time of the read in the tests: 10 000 seconds before the five-hour window of `BOTH` resets.
    const NOW: u64 = 1_796_990_000_000;

    const BOTH: &str = r#"{"ordinaryUsageAllowed":true,"rateLimits":{"limitId":"codex","primary":{"usedPercent":23,"windowDurationMins":300,"resetsAt":1797000000},"secondary":{"usedPercent":4,"windowDurationMins":10080,"resetsAt":1797500000},"credits":null,"planType":"pro"},"rateLimitsByLimitId":null}"#;

    fn windows(said: UsageSaid) -> Vec<Window> {
        match said {
            UsageSaid::Windows(windows) => windows,
            other => panic!("not windows: {other:?}"),
        }
    }

    // The start gives the program its three messages, in the order the protocol takes them, each a line, and the answer
    // is the line of the third. Fails where the order, the ids or the method names are not the protocol's.
    #[test]
    fn the_start_gives_the_handshake_and_the_request_and_the_answer_is_the_requests() {
        let start = start();
        assert_eq!(start.args, ["app-server"]);
        let text = String::from_utf8(start.stdin).unwrap();
        let lines: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert_eq!(
            (lines[0]["method"].as_str(), lines[0]["id"].as_u64()),
            (Some("initialize"), Some(0))
        );
        assert_eq!(lines[0]["params"]["clientInfo"]["name"], "wf-agents");
        assert!(lines[0]["params"]["clientInfo"]["version"].is_string());
        assert_eq!(
            (lines[1]["method"].as_str(), lines[1].get("id")),
            (Some("initialized"), None)
        );
        assert_eq!(
            (lines[2]["method"].as_str(), lines[2]["id"].as_u64()),
            (Some("account/rateLimits/read"), Some(1))
        );
        assert!(!answered(br#"{"id":0,"result":{}}"#));
        assert!(answered(br#"{"id":1,"result":{}}"#));
        assert!(answered(br#"{"id":1,"error":{"code":-32600,"message":"x"}}"#));
        assert!(!answered(b"not json"));
    }

    // Both windows are read, each by its length, with the share used, the reset in milliseconds, the length of a cycle in
    // milliseconds and the weekly window marked as the one a quota lapses at. Fails where seconds are read as
    // milliseconds, the names, the shares or the lengths differ, or the wrong window lapses.
    #[test]
    fn both_windows_are_read_by_their_length_with_the_weekly_one_lapsing() {
        let read = windows(read(&printed(BOTH), NOW).unwrap());
        assert_eq!(
            read,
            vec![
                Window {
                    name: "five_hour".to_string(),
                    utilization: Some(0.23),
                    resets: Some(1_797_000_000_000),
                    allowed: true,
                    refused: false,
                    lapses: false,
                    length: Some(18_000_000),
                },
                Window {
                    name: "seven_day".to_string(),
                    utilization: Some(0.04),
                    resets: Some(1_797_500_000_000),
                    allowed: true,
                    refused: false,
                    lapses: true,
                    length: Some(604_800_000),
                },
            ]
        );
    }

    // A full window is refused unless the service says the usage is let through. Fails where a full window is allowed,
    // or the service's word that it is let through is not taken.
    #[test]
    fn a_full_window_is_refused_unless_the_service_says_the_usage_is_let_through() {
        let through = BOTH.replace("\"usedPercent\":4,", "\"usedPercent\":100,");
        let kept = windows(read(&printed(&through), NOW).unwrap());
        assert_eq!(kept.iter().map(|w| w.refused).collect::<Vec<_>>(), [false, false]);
        let unsaid_word = through.replace("\"ordinaryUsageAllowed\":true", "\"ordinaryUsageAllowed\":null");
        let refused = windows(read(&printed(&unsaid_word), NOW).unwrap());
        assert_eq!(refused.iter().map(|w| w.refused).collect::<Vec<_>>(), [false, true]);
        assert!(!refused[1].allowed);
    }

    // A whole-account refusal and the measured windows both reach the engine when no window accounts for the refusal.
    #[test]
    fn usage_not_let_through_with_no_full_window_is_the_account_at_its_limit() {
        let denied = BOTH.replace("\"ordinaryUsageAllowed\":true", "\"ordinaryUsageAllowed\":false");
        let expected = windows(read(&printed(BOTH), NOW).unwrap());
        assert_eq!(
            read(&printed(&denied), NOW).unwrap(),
            UsageSaid::WindowsAndLimit {
                windows: expected,
                resets: None
            }
        );
    }

    // What the answer cannot give says why, and is no usage of nothing: no answer, an error, no rateLimits, no window,
    // and a window with no whole number used. Fails where any of them reads as a window or as no fault.
    #[test]
    fn an_answer_that_gives_no_usage_says_why() {
        let why = |output: &[u8]| read(output, NOW).unwrap_err();
        assert!(why(b"").contains("no answer"));
        assert!(why(br#"{"id":0,"result":{}}"#).contains("no answer"));
        let error = br#"{"id":1,"error":{"code":-32600,"message":"Not initialized"}}"#;
        assert!(why(error).contains("Not initialized"));
        assert!(why(&printed("{}")).contains("no rateLimits"));
        assert!(why(&printed(r#"{"rateLimits":{"primary":null,"secondary":null}}"#)).contains("no window"));
        assert!(why(&printed(r#"{"rateLimits":{"primary":{"usedPercent":"a"}}}"#)).contains("usedPercent"));
    }

    // What a window cannot be is no usage, and says why, so that a unit the protocol's definition did not give is not
    // shown as a wrong reset or share: a reset in milliseconds taken for seconds, a reset that is a small number, a
    // reset already long past, a share below 0 or above 100, and a window with no length or a length of none. Fails where
    // any of them is read as a window; the window of a reset the answer leaves out is read, its reset not known.
    #[test]
    fn a_reset_or_a_share_that_a_window_cannot_have_is_no_usage_and_says_why() {
        let with = |from: &str, to: &str| {
            let answer = BOTH.replacen(from, to, 1);
            assert_ne!(answer, BOTH, "{from}");
            read(&printed(&answer), NOW).unwrap_err()
        };
        assert!(
            with("1797000000", "1797000000000").contains("resetsAt"),
            "milliseconds taken for seconds"
        );
        assert!(with("1797000000", "1797000").contains("resetsAt"), "a small number");
        assert!(with("1797000000", "1796000000").contains("resetsAt"), "long past");
        assert!(
            with("1797000000", "1797100000").contains("resetsAt"),
            "after the window's length from now"
        );
        assert!(with("1797000000", "\"soon\"").contains("resetsAt"), "no number");
        assert!(with("\"usedPercent\":23", "\"usedPercent\":101").contains("outside 0 to 100"));
        assert!(with("\"usedPercent\":23", "\"usedPercent\":-1").contains("outside 0 to 100"));
        assert!(with("\"windowDurationMins\":300,", "").contains("windowDurationMins"));
        assert!(with("\"windowDurationMins\":300", "\"windowDurationMins\":0").contains("windowDurationMins"));
        let unknown = BOTH.replacen("1797000000", "null", 1);
        let unknown_reset = windows(read(&printed(&unknown), NOW).unwrap());
        assert_eq!(unknown_reset[0].resets, None);
        let early = BOTH.replacen("1797000000", &(1_796_990_000 - 30).to_string(), 1);
        assert!(
            read(&printed(&early), NOW).is_ok(),
            "a clock a little apart is no fault"
        );
    }
}
