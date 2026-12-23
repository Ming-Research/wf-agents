//! The kind of cause of a round of the agents' program that failed, and, at the account's usage limit, when the limit
//! resets, the same for every program. The program's reader names the round's failure in fields of the stream
//! ([`Fields`]), which are read first: the service's typed kind of the error, the program's own kind of it, a refusal
//! of the account's requests, why the round ended, and the status the service answered with. The words of what it
//! reported, which the program tells the kind of ([`Program::words`]), tell the kind only where the fields say nothing,
//! as when it crashed, and within the class a status tells. An error nothing tells the kind of is not taken as passing.
//!
//! A cause outside every work and the same for all of them (the sign-in, the account's usage limit, the network, the
//! service down or overloaded, the program itself failing to run) holds every work's rounds, and the engine then
//! checks the outside by itself (`carry::outside`); what is one round's own, as a crash after it reached the service
//! or a cut answer, is tried again in passing.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use decide::run::Failure;
use program::{Fields, Program};

/// How long a look at the network waits for the service's host to take a connection.
const LOOK_WAIT: Duration = Duration::from_secs(5);

/// The look at the network to the agents' service, which the check of the outside takes while the agents' rounds wait
/// for it (`carry::outside`): whether the service's host, as the program names it from the variables it is given of the
/// engine's environment, resolves and takes a connection within a few seconds. Looking costs no round and writes nothing
/// in a session.
#[derive(Clone)]
pub struct Look {
    pub program: Arc<dyn Program>,
    /// The names of the engine's variables the settings keep for the programs (`agents.env`): one the program is not
    /// given names no host it calls.
    pub kept: Vec<String>,
}

impl Look {
    /// The `host:port` to look at, the engine's environment being `env`.
    fn at(&self, env: &dyn Fn(&str) -> Option<String>) -> String {
        let given = |name: &str| self.kept.iter().any(|kept| kept == name).then(|| env(name)).flatten();
        self.program.service(&given)
    }
}

impl service::Network for Look {
    fn reached(&self) -> bool {
        // default: an unset or non-text environment variable is a setting that is not given, as the program's `service`
        // takes it.
        reaches(&self.at(&|name| std::env::var(name).ok()))
    }
}

/// The look at the network to a host of the engine's acts, by its `host:port`: whether it resolves and takes a
/// connection within a few seconds.
#[derive(Clone, Debug)]
pub struct LookAt(pub String);

impl service::Network for LookAt {
    fn reached(&self) -> bool {
        reaches(&self.0)
    }
}

/// Whether the `host:port` resolves and takes a connection within a few seconds.
fn reaches(at: &str) -> bool {
    // default: the function answers whether the host resolves and takes a connection, so a failure to resolve or
    // connect is the answer "no".
    (at.to_socket_addrs().ok().and_then(|mut a| a.next()))
        .is_some_and(|a| TcpStream::connect_timeout(&a, LOOK_WAIT).is_ok())
}

/// What a status the service answered with says of the failure: the class of cause it is of, which the words of the
/// report tell apart within it where it holds more than one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    /// The service failed, was overloaded or took too long (408, 500 to 599, 529): it is unavailable, whatever the
    /// words.
    Unavailable,
    /// The service refused the sign-in (401, 403), as the command line itself reads it: the command line cannot run.
    CannotRun,
    /// A rate limit (429): the account's usage limit where the words say so, else a throttle of the account's
    /// requests, which makes the service unavailable to every work alike.
    Limit,
    /// The service refused the request (any other 4xx): run again, it is refused again. The words may tell the kind of
    /// the refusal, as a context too long, a flagged message or the usage limit; else its work pauses, with why.
    Refused,
}

impl Class {
    /// The class of the status, where it has one.
    fn of(status: u16) -> Option<Class> {
        match status {
            408 | 500..=599 => Some(Class::Unavailable),
            401 | 403 => Some(Class::CannotRun),
            429 => Some(Class::Limit),
            400..=499 => Some(Class::Refused),
            _ => None,
        }
    }

    /// The kind of a failure of this class, the words of its report telling this kind where they tell one.
    fn kind(self, words: Option<Failure>) -> Failure {
        match self {
            Class::Unavailable => Failure::Unavailable,
            Class::CannotRun => Failure::CannotRun,
            Class::Limit if words == Some(Failure::UsageLimit) => Failure::UsageLimit,
            Class::Limit => Failure::Unavailable,
            Class::Refused => (words)
                .filter(|kind| !matches!(kind, Failure::Passing | Failure::Offline))
                // default: a refusal whose words tell no kind is `Other`, which pauses the work with why, not
                // `Passing`.
                .unwrap_or(Failure::Other),
        }
    }
}

/// The kind of cause of a failed round. A return the program gave up on is sent back. Then the fields its stream
/// named the failure in tell the kind ([`Fields::kind`]); then the status the service answered with tells its class,
/// the words telling the kind within it ([`Class`]); then, where neither says anything, the words of what it reported
/// ([`Program::words`]) and what the round took. Where nothing tells the kind, a round whose program printed an error
/// is no failure in passing: run again, it would meet again what nobody has told apart, unseen, and its work is paused,
/// with what it said. A round that printed no result, as when the program crashed or was killed, fails in passing
/// unless its words say otherwise, where it reached the service or said it began: it is tried again, what it spent
/// counted, and the bound on tries in a row pauses its work. One that did neither is the program itself failing to
/// run, which no work's round runs past.
pub fn of(report: &str, said: &Fields, spent: Option<&work::Spent>, program: &dyn Program) -> Failure {
    classified(report, said, spent, program).1
}

/// The cause the program's output identifies, where it identifies one, and the kind used to decide what to do.
/// Retry policy can infer a kind from the lack of output or from spend, which does not establish a cause.
pub fn classified(
    report: &str,
    said: &Fields,
    spent: Option<&work::Spent>,
    program: &dyn Program,
) -> (Option<Failure>, Failure) {
    let words = program.words(report);
    // A return the program gave up on is sent back, whatever the service said of the calls before it.
    if program.gave_up(report, said) {
        return (Some(Failure::Unreadable), Failure::Unreadable);
    }
    let reached = spent.is_some_and(|s| s.took.uncached_tokens + s.took.cached_tokens + s.took.output_tokens > 0);
    let class = (said.status.and_then(Class::of)).or_else(|| said.limited.then_some(Class::Limit));
    let typed = said.kind();
    let status = class.map(|class| class.kind(words));
    let told = typed.or(status);
    let kind = match (told, words) {
        // A connection that failed after the round had spent tokens is that round's own, cut or ended early, and no
        // sign the network has gone.
        (Some(Failure::Offline), _) if reached => Failure::Passing,
        (Some(kind), _) => kind,
        // A round that spent tokens reached the service: whatever words it quotes, its command line runs and its
        // network is there.
        (None, Some(Failure::CannotRun | Failure::Offline)) if reached => Failure::Passing,
        (None, Some(kind)) => kind,
        (None, None) if said.printed => Failure::Other,
        // It ended before it began and reached nothing: the command line itself fails to run.
        (None, None) if !reached && !said.began => Failure::CannotRun,
        (None, None) => Failure::Passing,
    };
    // A broad policy kind such as "try again" can mask a status or a more specific error in the report.
    let specific = |kind: &Failure| !matches!(kind, Failure::Passing | Failure::Other | Failure::CannotRun);
    let reported = typed
        .filter(specific)
        // Only an explicit authentication status makes `CannotRun` a specific reported cause.
        .or((said.status == Some(401)).then_some(Failure::CannotRun))
        .or(status.filter(specific))
        .or(words.filter(specific));
    (reported, kind)
}

/// How long after a time it said a reset is still taken as just passed, and so as now: the time read and the clock
/// it is read by may be a little apart.
const JUST_PASSED: i64 = 60 * 60;

/// The furthest ahead a reset is taken: past it, it is read as said by mistake, and is not known. The longest limit
/// is a week's.
const FURTHEST: u64 = 8 * 24 * 60 * 60 * 1000;

/// When a usage limit resets, in milliseconds since the start of 1970: as the program's stream said it ([`Fields`]),
/// and where it did not, as the words of its report say ([`Program::resets_at`]); one just passed is now, and one
/// further ahead than a reset can be is not known.
pub fn resets(
    report: &str,
    said: &Fields,
    now: u64,
    offset: &dyn Fn(Option<&str>) -> Option<i64>,
    program: &dyn Program,
) -> Option<u64> {
    let at = said.resets.or_else(|| program.resets_at(report, now, offset))?;
    let passed = now.saturating_sub(at);
    if passed > 0 {
        return (passed <= JUST_PASSED as u64 * 1000).then_some(now);
    }
    (at - now <= FURTHEST).then_some(at)
}

#[cfg(test)]
mod tests {
    use program::Program;
    use serde_json::Value;

    use super::*;

    // The host looked at is the one the program calls: a variable of the engine's environment names it only where the
    // settings keep it for the programs. Fails where a variable the program is not given moves the look, or one it is
    // given does not. Microseconds, nothing reached.
    #[test]
    fn the_look_reads_an_address_variable_only_where_the_settings_keep_it() {
        let env = |name: &str| name.ends_with("_BASE_URL").then(|| "http://127.0.0.1:9".to_string());
        let programs: [(Arc<dyn Program>, &str, &str); 2] = [
            (Arc::new(claude()), "ANTHROPIC_BASE_URL", "api.anthropic.com:443"),
            (Arc::new(codex::Codex), "OPENAI_BASE_URL", "api.openai.com:443"),
        ];
        for (program, variable, own) in programs {
            let look = |kept: &[&str]| Look {
                program: program.clone(),
                kept: kept.iter().map(|name| name.to_string()).collect(),
            };
            assert_eq!(look(&[]).at(&env), own, "{variable}");
            assert_eq!(look(&[variable]).at(&env), "127.0.0.1:9", "{variable}");
        }
    }

    /// The program the tests' streams are of.
    fn claude() -> claude::Claude {
        claude::Claude
    }

    /// The kind of cause, as [`super::of`] tells it of `claude`'s report.
    fn of(report: &str, said: &Fields, spent: Option<&work::Spent>) -> Failure {
        super::of(report, said, spent, &claude())
    }

    /// When a usage limit resets, as [`super::resets`] tells it of `claude`'s report.
    fn resets(report: &str, said: &Fields, now: u64, offset: &dyn Fn(Option<&str>) -> Option<i64>) -> Option<u64> {
        super::resets(report, said, now, offset, &claude())
    }

    /// What the stream says of a round that printed its result as an error, with these fields of the result besides.
    fn printed(fields: Value) -> Fields {
        let mut result = serde_json::json!({ "type": "result", "subtype": "success", "is_error": true });
        for (key, value) in fields.as_object().into_iter().flatten() {
            result[key] = value.clone();
        }
        said(&[result])
    }

    // An error the command line printed whose kind neither its fields, the status the service answered with, nor its
    // words tell is no failure in passing: its work is paused, with what it said. A round that printed no result
    // crashed, and is tried again.
    #[test]
    fn an_error_nothing_tells_the_kind_of_is_not_taken_as_passing() {
        let none = Some(&work::Spent::NOTHING);
        let unknown = "the command line's result is an error: Something no version said before";
        assert_eq!(of(unknown, &printed(serde_json::json!({})), none), Failure::Other);
        let typed_unknown =
            printed(serde_json::json!({ "api_error": "dlp_request_denied", "terminal_reason": "api_error" }));
        assert_eq!(of(unknown, &typed_unknown, none), Failure::Other);
        assert_eq!(of(unknown, &began(), None), Failure::Passing);
        // A result that is no error and holds no return is not taken as passing either.
        let bare = said(&[serde_json::json!({ "type": "result", "subtype": "success", "is_error": false })]);
        let empty = "the command line's result holds no structured return";
        assert_eq!(of(empty, &bare, none), Failure::Other);
    }

    // The status the service answered with tells the class of the failure, whatever the words; within a refusal and a
    // rate limit, the words tell the kind.
    #[test]
    fn the_status_the_service_answered_with_tells_the_class_and_the_words_the_kind_within_it() {
        let none = Some(&work::Spent::NOTHING);
        let at = |status: u16| printed(serde_json::json!({ "api_error_status": status }));
        let api = "the command line's result is an error: API Error";
        for status in [408, 500, 502, 503, 504, 529] {
            assert_eq!(of(api, &at(status), none), Failure::Unavailable, "{status}");
            // Whatever words it quotes, a server's fault is the service's, and every work's.
            assert_eq!(
                of("Prompt is too long", &at(status), none),
                Failure::Unavailable,
                "{status}"
            );
        }
        assert_eq!(of(api, &at(401), none), Failure::CannotRun);
        assert_eq!(of(api, &at(403), none), Failure::CannotRun);
        // A rate limit is the account's usage limit where the words say so, else a throttle of every work's requests.
        assert_eq!(of("API Error: 429 slow down", &at(429), none), Failure::Unavailable);
        assert_eq!(
            of("You've hit your weekly limit · resets Nov 15 at 6pm", &at(429), none),
            Failure::UsageLimit
        );
        // A refused request is refused again: it pauses its work, as the kind its words tell or as one no kind tells.
        assert_eq!(of(api, &at(400), none), Failure::Other);
        assert_eq!(of(api, &at(422), none), Failure::Other);
        assert_eq!(
            of("API Error: 400 Prompt is too long", &at(400), none),
            Failure::PromptTooLong
        );
        assert_eq!(of("API Error: 400 Connection error.", &at(400), none), Failure::Other);
        // The fields come before the status.
        let unanswered = printed(serde_json::json!({ "api_error_status": 400, "api_error": "no_response" }));
        assert_eq!(of(api, &unanswered, none), Failure::Unavailable);
        let slept = printed(serde_json::json!({ "api_error_status": 529, "api_error": "computer_slept" }));
        assert_eq!(of(api, &slept, none), Failure::Passing);
    }

    // Why the round ended tells the kind where it says one: the return given up on, a context past the model's, a
    // crash of the command line as it ran, a bound reached.
    #[test]
    fn why_the_round_ended_tells_its_kind() {
        let none = Some(&work::Spent::NOTHING);
        let ended = |reason: &str| printed(serde_json::json!({ "terminal_reason": reason }));
        let api = "the command line's result is an error: API Error";
        // Given up on, the return is sent back whatever the words, and the words of another kind are not taken.
        assert_eq!(
            of(api, &ended("structured_output_retry_exhausted"), none),
            Failure::Unreadable
        );
        let gave_up = printed(serde_json::json!({ "subtype": "error_max_structured_output_retries" }));
        assert_eq!(of(api, &gave_up, none), Failure::Unreadable);
        assert_eq!(of(api, &ended("prompt_too_long"), none), Failure::PromptTooLong);
        assert_eq!(of(api, &ended("blocking_limit"), none), Failure::PromptTooLong);
        assert_eq!(of(api, &ended("malformed_tool_use_exhausted"), none), Failure::Passing);
        let crashed = printed(serde_json::json!({ "subtype": "error_during_execution" }));
        assert_eq!(of(api, &crashed, none), Failure::Passing);
        let bound = printed(serde_json::json!({ "subtype": "error_max_turns", "terminal_reason": "max_turns" }));
        assert_eq!(of(api, &bound, none), Failure::Other);
        // A reason that says only that it failed leaves the kind to the status.
        let failed = printed(serde_json::json!({ "terminal_reason": "api_error", "api_error_status": 529 }));
        assert_eq!(of(api, &failed, none), Failure::Unavailable);
        // A result that is no error says nothing of how a round ended.
        let fine =
            said(&[serde_json::json!({ "type": "result", "is_error": false, "subtype": "error_during_execution" })]);
        assert_eq!(fine.kind(), None);
    }

    #[test]
    fn a_round_that_reached_the_service_neither_cannot_run_nor_is_offline() {
        let spent = work::Spent {
            took: work::Took {
                usd_micros: 1000,
                uncached_tokens: 10,
                cached_tokens: 0,
                output_tokens: 5,
                ..work::Took::NOTHING
            },
            ..work::Spent::NOTHING
        };
        let none = Fields::default();
        let report = "the command line's result is an error: grep: notes.md: No such file or directory";
        assert_eq!(of(report, &none, Some(&spent)), Failure::Passing);
        assert_eq!(
            of("API Error: Connection error.", &none, Some(&spent)),
            Failure::Passing
        );
        // A result that spent nothing may say either.
        assert_eq!(of(report, &none, Some(&work::Spent::NOTHING)), Failure::CannotRun);
        assert_eq!(of("You've hit your limit", &none, Some(&spent)), Failure::UsageLimit);
    }

    // A command line that crashed once it began is tried again, as most of its crashes pass: the bound on failures in
    // passing in a row pauses its work where it goes on crashing. One that ended before it began, having reached
    // nothing, is the command line itself failing to run, whatever its words, as a program that cannot be started is.
    #[test]
    fn a_round_that_printed_no_result_fails_in_passing_where_it_began_unless_its_words_say_otherwise() {
        let began = began();
        assert_eq!(of("claude exited with signal: 9", &began, None), Failure::Passing);
        assert_eq!(of("API Error: 529 Overloaded", &began, None), Failure::Passing);
        assert_eq!(of("claude: command not found", &began, None), Failure::CannotRun);
        assert_eq!(
            of("getaddrinfo ENOTFOUND api.anthropic.com", &began, None),
            Failure::Offline
        );
        assert_eq!(of("Prompt is too long", &began, None), Failure::PromptTooLong);
        let spent = work::Spent {
            took: work::Took {
                uncached_tokens: 10,
                ..work::Took::NOTHING
            },
            ..work::Spent::NOTHING
        };
        let none = Fields::default();
        assert_eq!(
            of("claude exited with signal: 9", &none, Some(&spent)),
            Failure::Passing
        );
        assert_eq!(of("claude exited with signal: 9", &none, None), Failure::CannotRun);
        assert_eq!(
            of("claude cannot be started: Permission denied (os error 13)", &none, None),
            Failure::CannotRun
        );
        assert_eq!(
            of("getaddrinfo ENOTFOUND api.anthropic.com", &none, None),
            Failure::Offline
        );
    }

    /// What the stream says of a round whose command line said it began, and printed nothing more.
    fn began() -> Fields {
        said(&[serde_json::json!({ "type": "system", "subtype": "init", "claude_code_version": "2.1.323" })])
    }

    /// What the stream's lines say, read one after the other.
    fn said(lines: &[Value]) -> Fields {
        let mut reader = claude().reader();
        for line in lines {
            reader.line(line.to_string().as_bytes());
        }
        reader.fields()
    }

    /// The message the command line gives a refusal of the service in, as version 2.1.323 writes it.
    fn refusal(error: &str, api_error: Option<&str>, info: Value) -> Value {
        let mut line = serde_json::json!({ "type": "assistant", "parent_tool_use_id": null, "error": error,
            "message": { "content": [{ "type": "text", "text": "API Error" }] } });
        if let Some(api) = api_error {
            line["api_error"] = api.into();
            line["api_error_params"] = serde_json::json!({ "rate_limit_info": info });
        }
        line
    }

    // The fields of the stream tell the kind whatever the words say: a weekly limit in words never met before is the
    // usage limit, a throttle that shares its error makes the service unavailable, and an expired sign-in cannot run.
    #[test]
    fn the_fields_the_command_line_names_an_error_in_tell_its_kind_before_its_words() {
        let none = Some(&work::Spent::NOTHING);
        let info =
            serde_json::json!({ "status": "rejected", "resetsAt": 1_793_394_000_u64, "rateLimitType": "seven_day" });
        let limit = said(&[refusal("rate_limit", Some("usage_limit_reached"), info)]);
        assert_eq!(
            of("Your quota of this week is used up", &limit, none),
            Failure::UsageLimit
        );
        assert_eq!(limit.resets, Some(1_793_394_000_000));
        let throttled = said(&[refusal("rate_limit", None, Value::Null)]);
        assert_eq!(of("API Error: 429 slow down", &throttled, none), Failure::Unavailable);
        // The words still tell a limit the fields leave open.
        assert_eq!(
            of("You've hit your limit · resets 5pm", &throttled, none),
            Failure::UsageLimit
        );
        let overloaded = said(&[refusal("overloaded", None, Value::Null)]);
        assert_eq!(of("Invalid API key", &overloaded, none), Failure::Unavailable);
        let signed_out = said(&[refusal("authentication_failed", None, Value::Null)]);
        assert_eq!(of("API Error: 401", &signed_out, none), Failure::CannotRun);
        let offline = serde_json::json!({ "type": "result", "is_error": true, "api_error": "connection_failed" });
        assert_eq!(of("API Error", &said(&[offline]), None), Failure::Offline);
        // A rate limit event that refused the account's requests says the limit and its reset.
        let event = serde_json::json!({ "type": "rate_limit_event",
            "rate_limit_info": { "status": "rejected", "resetsAt": 1_792_976_400_u64, "rateLimitType": "five_hour" } });
        let refused = said(&[event]);
        assert_eq!(of("API Error", &refused, none), Failure::UsageLimit);
        assert_eq!(refused.resets, Some(1_792_976_400_000));
        // What the command line gave up on is sent back, whatever the service said before it.
        let gave_up = "the command line's result is an error (error_max_structured_output_retries): no return";
        assert_eq!(of(gave_up, &limit, none), Failure::Unreadable);
    }

    // A refusing event the command line carries on past, on the account's overage, refuses nothing; and the round's
    // own error, read after it, tells the kind.
    #[test]
    fn a_rate_limit_event_the_command_line_carries_on_past_refuses_nothing() {
        let rejected = |extra: Value| {
            let mut info = serde_json::json!({ "status": "rejected", "resetsAt": 1_792_976_400_u64 });
            for (key, value) in extra.as_object().into_iter().flatten() {
                info[key] = value.clone();
            }
            serde_json::json!({ "type": "rate_limit_event", "rate_limit_info": info })
        };
        let none = Some(&work::Spent::NOTHING);
        for carried in [
            serde_json::json!({ "overageStatus": "allowed" }),
            serde_json::json!({ "overageStatus": "allowed_warning" }),
            serde_json::json!({ "isUsingOverage": true }),
            serde_json::json!({ "overageInUse": true }),
            serde_json::json!({ "rateLimitGraceActive": true }),
        ] {
            let on = rejected(carried.clone());
            assert!(!said(std::slice::from_ref(&on)).refused, "{carried}");
            let overloaded = said(&[on, refusal("overloaded", None, Value::Null)]);
            assert_eq!(
                of("API Error: 529", &overloaded, none),
                Failure::Unavailable,
                "{carried}"
            );
        }
        // A refusing event comes after the round's own error.
        let refused = rejected(serde_json::json!({ "overageStatus": "rejected" }));
        let overloaded = said(&[refused.clone(), refusal("overloaded", None, Value::Null)]);
        assert_eq!(of("API Error: 529", &overloaded, none), Failure::Unavailable);
        assert_eq!(of("API Error", &said(&[refused]), none), Failure::UsageLimit);
    }

    // A connection that failed once the round had spent tokens is the round's own; before any spend, the network's.
    #[test]
    fn a_connection_that_failed_after_the_round_spent_is_in_passing() {
        let failed = serde_json::json!({ "type": "result", "is_error": true, "api_error": "connection_failed" });
        let said = said(&[failed]);
        let spent = work::Spent {
            took: work::Took {
                uncached_tokens: 10,
                output_tokens: 5,
                ..work::Took::NOTHING
            },
            ..work::Spent::NOTHING
        };
        assert_eq!(
            of("API Error: Connection error.", &said, Some(&spent)),
            Failure::Passing
        );
        assert_eq!(
            of("API Error: Connection error.", &said, Some(&work::Spent::NOTHING)),
            Failure::Offline
        );
    }

    // What is one session's or one model's holds no other work: its work pauses, saying why.
    #[test]
    fn a_cause_of_one_session_or_one_model_is_no_wait_every_work_shares() {
        let none = Some(&work::Spent::NOTHING);
        let long = said(&[refusal(
            "rate_limit",
            Some("long_context_credits_required"),
            Value::Null,
        )]);
        assert_eq!(of("API Error", &long, none), Failure::PromptTooLong);
        let credits = said(&[refusal("rate_limit", Some("model_requires_usage_credits"), Value::Null)]);
        assert_eq!(of("API Error", &credits, none), Failure::Other);
        let missing = said(&[refusal("model_not_found", None, Value::Null)]);
        assert_eq!(
            of("There's an issue with the selected model", &missing, none),
            Failure::NoModel
        );
        for kind in [Failure::PromptTooLong, Failure::NoModel, Failure::Other] {
            assert!(!kind.shared());
        }
    }

    // A message of the main loop that is no error ends what an earlier one said, and a subagent's error is not the
    // round's.
    #[test]
    fn an_error_the_command_line_went_on_past_tells_nothing() {
        let error = refusal("authentication_failed", None, Value::Null);
        let went_on = serde_json::json!({ "type": "assistant", "parent_tool_use_id": null, "message": {} });
        assert_eq!(said(&[error.clone(), went_on]).kind(), None);
        let mut subagents = error;
        subagents["parent_tool_use_id"] = "toolu_1".into();
        assert_eq!(said(&[subagents]).kind(), None);
        let allowed = serde_json::json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "allowed" } });
        assert_eq!(said(&[allowed]).kind(), None);
    }

    // When the stream says when a limit resets, that is when; else when its words say. A reset further ahead than a
    // week's limit can be is not known; one just passed is now, and one long passed is not known.
    #[test]
    fn a_usage_limit_resets_when_the_stream_says_and_else_when_its_words_say() {
        let utc = |_: Option<&str>| Some(0);
        // 2026-10-25 20:00 UTC.
        let now = 1_792_958_400_000;
        let hours = |h: u64| now + h * 3_600_000;
        // When the stream says, that is when.
        let said = Fields {
            resets: Some(hours(2)),
            ..Fields::default()
        };
        assert_eq!(resets("resets Fri 5pm", &said, now, &utc), Some(hours(2)));
        assert_eq!(
            resets("resets Fri 5pm", &Fields::default(), now, &utc),
            Some(hours(4 * 24 + 21))
        );
        // A reset further ahead than a week's limit can be is not known; one just passed is now, and one long passed
        // is not known.
        assert_eq!(resets("resets Oct 25 at 12am", &Fields::default(), now, &utc), None);
        let at = |ms: u64| Fields {
            resets: Some(ms),
            ..Fields::default()
        };
        assert_eq!(resets("", &at(now - 600_000), now, &utc), Some(now));
        assert_eq!(resets("", &at(now - 2 * 3_600_000), now, &utc), None);
        assert_eq!(resets("", &at(hours(9 * 24)), now, &utc), None);
    }
}
