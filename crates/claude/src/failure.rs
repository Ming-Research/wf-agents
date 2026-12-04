//! What `claude` says of a round's failure: the fields of its stream it names the failure in, read into the fields
//! every program's failure is told apart by ([`Fields`]), the words of what it reports, and when a usage limit it
//! reports resets. The command line names the round's failure in fields of its stream, which are read first: the
//! service's typed kind of the error, its own kind of it, a rate limit event that refused, why the round ended, and the
//! status the service answered with. Its words change between its versions, and what is told by them misses each new
//! wording: the words of what it reported, each met in a real report, tell the kind only where the fields say nothing,
//! as when it crashed or is of a version that has none.

use program::{Failure, Fields};
use serde_json::Value;

/// The service's typed kinds of error (`api_error`) that tell a kind, each with it. The others say what running again
/// cannot mend and no kind says so; they are told by the status and the words. A cause that is one session's or one
/// model's is never one every work shares.
const API_ERRORS: &[(&str, Failure)] = &[
    // The account's own limit or a spend cap: the refusal says which, and when it resets.
    ("usage_limit_reached", Failure::UsageLimit),
    // The model this level runs on needs usage credits the account has not: its works pause, with why.
    ("model_requires_usage_credits", Failure::Other),
    // This session's context is past what the account may send without credits: its work pauses, with why.
    ("long_context_credits_required", Failure::PromptTooLong),
    ("safety_monitor_blocked", Failure::Flagged),
    ("connection_failed", Failure::Offline),
    // What only the owner mends: the sign-in, the credentials, the network's own refusal, the command line's version.
    ("stored_login_refused", Failure::CannotRun),
    ("provider_credentials", Failure::CannotRun),
    ("gateway_signin_required", Failure::CannotRun),
    ("gateway_session_expired", Failure::CannotRun),
    ("api_key_auth_disabled", Failure::CannotRun),
    ("org_disabled_credential", Failure::CannotRun),
    ("invalid_credential_header", Failure::CannotRun),
    ("tls_untrusted_ca", Failure::CannotRun),
    ("network_edge_blocked", Failure::CannotRun),
    ("claude_code_version_too_old", Failure::CannotRun),
    // The service did not answer: it holds every work's rounds until it serves again.
    ("no_response", Failure::Unavailable),
    ("stream_idle_timeout", Failure::Unavailable),
    // The round's own, or an answer with nothing to take: tried again.
    ("computer_slept", Failure::Passing),
    ("empty_completion", Failure::Passing),
    ("malformed_tool_use_exhausted", Failure::Passing),
    ("max_output_tokens", Failure::Passing),
];

/// The command line's kinds of error (`error`) that tell a kind, each with it. Its `rate_limit` is shared by the
/// account's usage limit and the service's throttles, which the typed kind, the rate limit event or else the words tell
/// apart, as within a rate limit's status ([`Class::Limit`]), and its `invalid_request` and `unknown` say nothing: the
/// status and the words tell those.
const ERRORS: &[(&str, Failure)] = &[
    ("authentication_failed", Failure::CannotRun),
    ("oauth_org_not_allowed", Failure::CannotRun),
    ("account_on_hold", Failure::CannotRun),
    ("verification_required", Failure::CannotRun),
    ("billing_error", Failure::CannotRun),
    ("cloud_credential_error", Failure::CannotRun),
    ("model_not_found", Failure::NoModel),
    ("overloaded", Failure::Unavailable),
    ("server_error", Failure::Unavailable),
    ("max_output_tokens", Failure::Passing),
];

/// The reasons a round ended in error (the result's `terminal_reason`, or its `subtype`) that tell a kind, each with
/// it. The others (`api_error`, `model_error`, `turn_setup_failed`) say only that it failed: the status and the words
/// tell those.
const ENDINGS: &[(&str, Failure)] = &[
    // The command line gave up on the return, having refused every attempt at it: what it last attempted is sent back.
    ("structured_output_retry_exhausted", Failure::Unreadable),
    ("error_max_structured_output_retries", Failure::Unreadable),
    // The session's context is past what the model takes, or fills again as fast as it is compacted: run again in the
    // same session, the round meets it again, and its work pauses, with why.
    ("prompt_too_long", Failure::PromptTooLong),
    ("blocking_limit", Failure::PromptTooLong),
    ("rapid_refill_breaker", Failure::PromptTooLong),
    // The model wrote a use of a tool that could not be read as many times as the command line tries: tried again.
    ("malformed_tool_use_exhausted", Failure::Passing),
    // The command line failed as it carried the round out, as a crash does: tried again.
    ("error_during_execution", Failure::Passing),
    // A bound the round was run with was reached: run again, it reaches it again.
    ("error_max_turns", Failure::Other),
    ("error_max_budget_usd", Failure::Other),
    ("budget_exhausted", Failure::Other),
];

/// Takes one line of the stream, read as JSON, into what its fields say: the error of the main loop's latest message,
/// where that message is one, with its kind (`error`), the service's typed kind (`api_error`), which the result
/// repeats, and the status the service answered with (`api_error_status`); whether the latest rate limit event refused
/// the account's requests (`rate_limit_event`), with when the limit resets, as that event or the refusal itself says
/// (`rate_limit_info`); whether it said it began, as its first line does once it has read its input (`system`,
/// `init`); and of the result, whether it was printed at all, and why the round ended (`terminal_reason`, and the
/// result's `subtype`). An event that refuses while the command line carries on, on its overage or in a grace, refuses
/// nothing, as the command line itself reads it.
pub fn line(fields: &mut Fields, line: &Value) {
    let of = |table: &[(&str, Failure)], name: &Value| {
        let name = name.as_str()?;
        table.iter().find(|(n, _)| *n == name).map(|(_, kind)| *kind)
    };
    // default: a status that does not fit a u16 is not known, and none says so.
    let status = |line: &Value| (line["api_error_status"].as_u64()).and_then(|s| u16::try_from(s).ok());
    match line["type"].as_str() {
        // Each message of the main loop says whether it is an error: one that is not ends what an earlier one said,
        // the command line having gone on past it.
        Some("assistant") if line["parent_tool_use_id"].is_null() => {
            fields.began = true;
            fields.error = of(ERRORS, &line["error"]);
            fields.limited = line["error"] == "rate_limit";
            fields.api_error = of(API_ERRORS, &line["api_error"]);
            fields.status = status(line);
            if let Some(at) = reset(&line["api_error_params"]["rate_limit_info"]) {
                fields.resets = Some(at);
            }
        }
        Some("rate_limit_event") => {
            let info = &line["rate_limit_info"];
            fields.refused = refuses(info);
            if fields.refused
                && let Some(at) = reset(info)
            {
                fields.resets = Some(at);
            }
        }
        Some("system") if line["subtype"] == "init" => fields.began = true,
        Some("result") => {
            fields.printed = true;
            if let Some(kind) = of(API_ERRORS, &line["api_error"]) {
                fields.api_error = Some(kind);
            }
            if let Some(status) = status(line) {
                fields.status = Some(status);
            }
            if line["is_error"] == true {
                fields.ending = of(ENDINGS, &line["terminal_reason"]).or_else(|| of(ENDINGS, &line["subtype"]));
            }
        }
        _ => {}
    }
}

/// Whether a rate limit event refuses the account's requests: it says so, and the command line does not carry on past
/// it, on the account's overage or in a grace.
fn refuses(info: &Value) -> bool {
    let set = |key: &str| info[key] == true;
    let overage = matches!(info["overageStatus"].as_str(), Some("allowed" | "allowed_warning"));
    info["status"] == "rejected"
        && !overage
        && !set("isUsingOverage")
        && !set("overageInUse")
        && !set("rateLimitGraceActive")
}

/// When a limit resets, in milliseconds since the start of 1970, from what the command line says of it
/// (`rate_limit_info`), which gives it in seconds.
fn reset(info: &Value) -> Option<u64> {
    let at = info["resetsAt"].as_u64()?;
    // A time in seconds has at most eleven digits until the year 5138.
    Some(if at < 100_000_000_000 { at * 1000 } else { at })
}

/// The words that tell each kind apart in what the command line reports, in the order they are looked for: the first
/// kind whose words the report holds, in any case, is the kind. They decide only what the fields leave open, as for a
/// version of the command line that has none of them, and within the class a status tells.
const KINDS: [(Failure, &[&str]); 6] = [
    // First, since what the command line reports of a return it gave up on may quote the return, which may hold any
    // words.
    (
        Failure::Unreadable,
        &["max_structured_output_retries", "structured output retries"],
    ),
    // The service's own words when its safety check stops a round or refuses its message.
    (
        Failure::Flagged,
        &["safeguards flagged", "stopped by a safety classifier"],
    ),
    (
        Failure::UsageLimit,
        &[
            "usage limit",
            "hit your limit",
            "limit reached",
            "limit will reset",
            "out of extra usage",
        ],
    ),
    (
        Failure::CannotRun,
        &[
            "not logged in",
            "/login",
            "invalid api key",
            "oauth token",
            "token has expired",
            "authentication_error",
            "authentication failed",
            "no such file or directory",
            "command not found",
        ],
    ),
    (
        Failure::PromptTooLong,
        &["prompt is too long", "prompt too long", "context length"],
    ),
    (
        Failure::Offline,
        &[
            "enotfound",
            "eai_again",
            "enetunreach",
            "econnrefused",
            "getaddrinfo",
            "network is unreachable",
            "connection error",
            "unable to connect",
            "could not resolve host",
        ],
    ),
];

/// Whether the command line gave up on the round's return, having refused every attempt at it: as why the round ended
/// says, or, for a version of the command line that does not say it, as the words of what it reported do.
pub fn gave_up(report: &str, fields: &Fields) -> bool {
    fields.ending == Some(Failure::Unreadable)
        || (fields.ending.is_none() && words(report) == Some(Failure::Unreadable))
}

/// The kind of cause of a failed round that the words of what the command line reported tell, where they tell one.
pub fn words(report: &str) -> Option<Failure> {
    let text = report.to_lowercase();
    (KINDS.iter())
        .find(|(kind, words)| {
            words.iter().any(|w| text.contains(w)) || (*kind == Failure::UsageLimit && hit_a_limit(&text))
        })
        .map(|(kind, _)| *kind)
}

/// Whether a report (in lower case) says the account hit a limit: "hit your", then within a few words a word that
/// begins "limit", as in "hit your weekly limit" or "hit your Opus 5-hour limit". The command line puts the limit's
/// kind or a model's name between them, and which words it puts there changes.
fn hit_a_limit(text: &str) -> bool {
    text.match_indices("hit your ").any(|(at, said)| {
        let after = &text[at + said.len()..];
        after.split_whitespace().take(4).any(|w| w.starts_with("limit"))
    })
}

/// How long after a time it said a reset is still taken as just passed: the time read and the clock it is read by may
/// be a little apart.
const JUST_PASSED: i64 = 60 * 60;

/// When a usage limit the command line reported resets, in milliseconds since the start of 1970: from the time it
/// gives, as seconds since then after a bar (`limit reached|1760000000`), or as a time after "resets", with or without
/// a day before it: `resets 5pm`, `resets 11:30am (Europe/Paris)`, `resets Fri 5pm`, `resets Nov 4 at 11pm`; the next
/// time the clock shows it there, but one passed within [`JUST_PASSED`] being now. `offset` gives a time zone's
/// distance from UTC in seconds, the local one for none, as it is now: a reset beyond a change of the clocks there is
/// read an hour off. None where the report gives no time it can read.
pub fn resets_at(report: &str, now: u64, offset: &dyn Fn(Option<&str>) -> Option<i64>) -> Option<u64> {
    if let Some((_, rest)) = report.split_once('|') {
        let digits: String = rest.trim().chars().take_while(char::is_ascii_digit).collect();
        // default: digits that read as no number, or are too few for a time, fall through to the words of the report
        // below, and no time is made up.
        if let Ok(n) = digits.parse::<u64>()
            && digits.len() >= 9
        {
            return Some(if digits.len() >= 13 { n } else { n * 1000 });
        }
    }
    let lower = report.to_lowercase();
    let after = &lower[lower.find("resets")? + "resets".len()..];
    let mut words = (after.split(|c: char| c.is_whitespace() || c == ','))
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != ':'))
        .filter(|w| !w.is_empty());
    let mut word = words.next()?;
    if word == "on" {
        word = words.next()?;
    }
    let weekday = weekday_of(word);
    if weekday.is_some() {
        word = words.next()?;
    }
    let mut date = None;
    if let Some(month) = month_of(word) {
        // default: a day that reads as no number gives no time, as the doc says for a report that cannot be read.
        let day: i64 = words.next()?.parse().ok()?;
        date = Some((month, day));
        word = words.next()?;
    }
    if word == "at" {
        word = words.next()?;
    }
    let (hour, minute) = clock_of(word)?;
    // A time zone named in brackets, as the command line names it, with its own case.
    let zone = (report.rfind('('))
        .and_then(|i| report[i + 1..].split_once(')').map(|(z, _)| z.trim()))
        .filter(|z| z.contains('/'));
    let off = offset(zone)?;
    // default: a clock that does not fit gives no time, as the doc says for a report that cannot be read.
    let local = i64::try_from(now / 1000).ok()? + off;
    let today = local.div_euclid(86_400);
    let time = hour * 3600 + minute * 60;
    // What is still to come, or just passed: the clock showing it this time, as against the next.
    let ahead = |at: i64| at > local - JUST_PASSED;
    let at = match (date, weekday) {
        // A date: this year's, or next year's where this year's has passed.
        (Some((month, day)), _) => {
            let (year, ..) = civil(today);
            let this = days(year, month, day)? * 86_400 + time;
            if ahead(this) {
                this
            } else {
                days(year + 1, month, day)? * 86_400 + time
            }
        }
        // A day of the week: this week's, or the next one's where this week's has passed.
        (None, Some(weekday)) => {
            let back = (weekday_of_day(today) - weekday).rem_euclid(7);
            let at = (today - back) * 86_400 + time;
            if ahead(at) { at } else { at + 7 * 86_400 }
        }
        // A time of day alone: today's, or tomorrow's where it has passed.
        (None, None) => {
            let at = today * 86_400 + time;
            if ahead(at) { at } else { at + 86_400 }
        }
    };
    // One just passed is now.
    let at = at.max(local);
    // default: a reset time out of range gives none, never a made-up time.
    u64::try_from((at - off) * 1000).ok()
}

/// The hour and minute a word gives as a time of day, with am or pm at its end where it has one: `5pm`, `11:30am`,
/// `12:30`, `17:00`.
fn clock_of(word: &str) -> Option<(i64, i64)> {
    let hour_text: String = word.chars().take_while(char::is_ascii_digit).collect();
    // default: a word that does not read as an hour gives no clock, so no reset time is made from it.
    let mut hour: i64 = hour_text.parse().ok()?;
    let rest = &word[hour_text.len()..];
    let (minute, rest) = match rest.strip_prefix(':') {
        Some(r) => {
            let m: String = r.chars().take_while(char::is_ascii_digit).collect();
            // default: a word that does not read as minutes gives no clock, so no reset time is made from it.
            (m.parse::<i64>().ok()?, &r[m.len()..])
        }
        None => (0, rest),
    };
    if rest.starts_with("pm") && hour < 12 {
        hour += 12;
    } else if rest.starts_with("am") && hour == 12 {
        hour = 0;
    }
    (hour <= 23 && minute <= 59).then_some((hour, minute))
}

/// The day of the week a word names, as English names it in full or by its first three letters, counted from Monday
/// as 0.
fn weekday_of(word: &str) -> Option<i64> {
    const DAYS: [&str; 7] = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    (word.len() >= 3)
        .then(|| DAYS.iter().position(|day| day.starts_with(word)))
        .flatten()
        .map(|i| i as i64)
}

/// The month a word names, as English names it in full or by its first three letters (and `sept`), from 1.
fn month_of(word: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    (word.len() >= 3)
        .then(|| MONTHS.iter().position(|month| month.starts_with(word)))
        .flatten()
        .map(|i| i as i64 + 1)
}

/// The day of the week of a day counted from the start of 1970, from Monday as 0: that day was a Thursday.
fn weekday_of_day(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// The days from the start of 1970 to a date, where the date is one (Howard Hinnant's `days_from_civil`).
fn days(year: i64, month: i64, day: i64) -> Option<i64> {
    let lengths = [31, 28 + i64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    // default: a month outside 1 to 12 gives no date, so no reset time is made from it.
    let length = *lengths.get(usize::try_from(month - 1).ok()?)?;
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

/// The date of a day counted from the start of 1970: its year, month and day (Howard Hinnant's `civil_from_days`).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// Whether a year has a 29th of February.
fn leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_a_report_tell_a_kind_where_they_hold_one() {
        // What the command line reports of a return it could not parse may quote any words of the return.
        assert_eq!(
            words(
                "the command line's result is an error (error_max_structured_output_retries): Failed to provide \
                 valid structured output after 3 attempts: please run /login"
            ),
            Some(Failure::Unreadable)
        );
        let limit = Some(Failure::UsageLimit);
        assert_eq!(words("Claude AI usage limit reached|1760000000"), limit);
        assert_eq!(words("You've hit your limit · resets 5pm"), limit);
        assert_eq!(words("You've hit your weekly limit · resets Nov 15 at 6pm"), limit);
        assert_eq!(words("You've hit your Opus 5-hour limit"), limit);
        // "Hit your" alone, or with a limit far off, is no usage limit.
        assert_eq!(
            words("API Error: 429 You hit your rate of requests, retry in a moment; the limit is per minute"),
            None
        );
        assert_eq!(words("Invalid API key · Please run /login"), Some(Failure::CannotRun));
        assert_eq!(words("Prompt is too long"), Some(Failure::PromptTooLong));
        assert_eq!(
            words("claude cannot be started: No such file or directory (os error 2)"),
            Some(Failure::CannotRun)
        );
        assert_eq!(
            words("API Error: Connection error. (getaddrinfo ENOTFOUND api.anthropic.com)"),
            Some(Failure::Offline)
        );
        assert_eq!(
            words("API Error: Opus 5.5's safeguards flagged this message (https://www.anthropic.com/legal/aup)."),
            Some(Failure::Flagged)
        );
        // Words it knows none of tell nothing: neither a passing error nor one never met before is told by them.
        assert_eq!(words("API Error: 529 Overloaded"), None);
        assert_eq!(words("claude exited with signal: 9 and no result"), None);
    }

    #[test]
    fn a_usage_limit_resets_when_the_command_line_says() {
        let utc = |_: Option<&str>| Some(0);
        // 2026-10-25 20:00 UTC.
        let now = 1_792_958_400_000;
        assert_eq!(
            resets_at("Claude AI usage limit reached|1792962000", now, &utc),
            Some(1_792_962_000_000)
        );
        assert_eq!(
            resets_at("You've hit your limit · resets 9pm", now, &utc),
            Some(now + 3_600_000)
        );
        // A time just passed is now; one passed longer ago, tomorrow's.
        assert_eq!(resets_at("5-hour limit reached ∙ resets 7:30pm", now, &utc), Some(now));
        assert_eq!(
            resets_at("5-hour limit reached ∙ resets 6:30pm", now, &utc),
            Some(now + 22 * 3_600_000 + 1_800_000)
        );
        // Am or pm is the time's own: a time without it is on the clock of twenty-four hours.
        let chicago = |z: Option<&str>| (z == Some("America/Chicago")).then_some(-5 * 3600);
        assert_eq!(
            resets_at("You've hit your limit · resets 12:30 (America/Chicago)", now, &chicago),
            Some(now + 21 * 3_600_000 + 1_800_000)
        );
        let paris = |z: Option<&str>| (z == Some("Europe/Paris")).then_some(3600);
        assert_eq!(
            resets_at("You've hit your limit · resets 11pm (Europe/Paris)", now, &paris),
            Some(now + 2 * 3_600_000)
        );
        assert_eq!(resets_at("usage limit reached", now, &utc), None);
    }

    // A weekly limit names its day: by the day of the week, the next one at the time, or by its date. 2026-10-25 is a
    // Sunday.
    #[test]
    fn a_usage_limit_that_names_its_day_resets_on_that_day() {
        let utc = |_: Option<&str>| Some(0);
        // 2026-10-25 20:00 UTC.
        let now = 1_792_958_400_000;
        let hours = |h: u64| now + h * 3_600_000;
        assert_eq!(
            resets_at("You've hit your weekly limit · resets Fri 5pm", now, &utc),
            Some(hours(4 * 24 + 21))
        );
        // Today's day at a time still to come is today; at one just passed, now; at one passed before, a week on.
        assert_eq!(resets_at("resets Sun 11pm", now, &utc), Some(hours(3)));
        assert_eq!(resets_at("resets Sun 7:30pm", now, &utc), Some(now));
        assert_eq!(resets_at("resets Sunday 5pm", now, &utc), Some(hours(7 * 24 - 3)));
        let la = |z: Option<&str>| (z == Some("America/Los_Angeles")).then_some(-7 * 3600);
        assert_eq!(
            resets_at(
                "You've hit your weekly limit · resets Nov 4 at 11pm (America/Los_Angeles)",
                now,
                &la
            ),
            Some(hours(10 * 24 + 10))
        );
        assert_eq!(
            resets_at("resets Oct 26, 7:30am", now, &utc),
            Some(hours(11) + 1_800_000)
        );
        // A date passed this year is next year's, and one just passed is now.
        assert_eq!(
            resets_at("resets Oct 25 at 12am", now, &utc),
            Some(hours(365 * 24 - 20))
        );
        assert_eq!(resets_at("resets Oct 25 at 7:30pm", now, &utc), Some(now));
        assert_eq!(resets_at("resets Feb 30 at 1am", now, &utc), None);
    }

    #[test]
    fn a_date_is_counted_in_days_from_the_start_of_1970_and_back() {
        assert_eq!(days(1970, 1, 1), Some(0));
        assert_eq!(days(2000, 2, 29), Some(11_016));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(days(2026, 10, 25), Some(20_751));
        assert_eq!(civil(20_751), (2026, 10, 25));
        assert_eq!(weekday_of_day(20_751), 6);
        assert_eq!(days(2025, 2, 29), None);
    }
}
