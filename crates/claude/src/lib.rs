//! The agents' program `claude`, Claude Code's command line, behind the interface of the crate `program`: each start of
//! it ([`start`]), its stream read into facts ([`read`]) and read back for the page ([`shown`]), what it says of a
//! failure ([`failure`]) and of the account it runs under ([`account`]), and what the agents may do as its flags say it
//! ([`permissions`]).
//!
//! An agent's round is one run of its print mode, `claude -p` (decision agents-run-by-their-programs-print-mode), in a
//! session the engine names: begun under the id the engine works out for it (`--session-id`) and gone on in under it
//! (`--resume`).

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

use std::path::Path;

use program::{
    Begin, CheckStart, CutSession, Done, Ending, Failure, Fields, Naming, PriceShape, Reader, Rehearsal, RoundStart,
    SentRequest, Shown, StandInAnswer, Start,
};

pub mod account;
pub mod failure;
pub mod models;
pub mod permissions;
pub mod read;
pub mod rehearsal;
pub mod shown;
pub mod start;

/// The name the installation's settings and the records give the program.
pub const NAME: &str = "claude";

/// The aliases the command line takes, each for its family's latest model.
const ALIASES: [&str; 5] = ["haiku", "sonnet", "opus", "fable", "mythos"];

/// What the program writes after a model's name to run it with its larger context window.
const WINDOW: &str = "[1m]";

/// How long the program keeps a session in its prompt cache after its last call: an hour, as its usage says each write
/// to the cache is kept.
const CACHE_MS: u64 = 60 * 60 * 1000;

/// The least and the most context, in tokens, the program takes as where it compacts a session (`--autocompact`).
const COMPACT_RANGE: (u64, u64) = (100_000, 1_000_000);

/// Claude Code's command line.
#[derive(Clone, Copy, Debug, Default)]
pub struct Claude;

/// Whether the command line takes a model by this name, in the forms its `--model` takes: the alias of a family's
/// latest model (`opus`) or a model's full name (`claude-opus-5-5`, `claude-3-5-sonnet-20241022`), each with `[1m]`
/// after it or not; a name in no such form it does not take. A full name's family is any one word, so that a model of a
/// new family, which the program says it runs ([`models`]), needs no change here.
pub fn knows_model(model: &str) -> bool {
    // default: a name without the `[1m]` suffix is the usual case and is checked as it stands.
    let name = model.strip_suffix(WINDOW).unwrap_or(model);
    if ALIASES.contains(&name) {
        return true;
    }
    let Some(rest) = name.strip_prefix("claude-") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('-').collect();
    let numbers = (parts.iter())
        .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        .count();
    let families = (parts.iter())
        .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase()))
        .count();
    families == 1 && numbers > 0 && numbers + 1 == parts.len()
}

/// The host and port a look at the network connects to, from the service's address where one is given: the host of
/// `ANTHROPIC_BASE_URL`, or else Anthropic's API.
pub fn host(base: Option<&str>) -> String {
    let named = base.and_then(|url| {
        // default: an address with no `://` is taken as the host part as it is written.
        let rest = url.split_once("://").map_or(url, |(_, r)| r);
        rest.split('/').next().filter(|h| !h.is_empty()).map(str::to_string)
    });
    // default: with no `ANTHROPIC_BASE_URL` (or an address with no host) the look at the network goes to Anthropic's
    // own API, the program's default that the doc of `Program::service` names.
    let host = named.unwrap_or_else(|| "api.anthropic.com".to_string());
    if host.contains(':') {
        host
    } else {
        format!("{host}:443")
    }
}

impl program::Program for Claude {
    fn name(&self) -> &str {
        NAME
    }

    fn naming(&self) -> Naming {
        Naming::Engine
    }

    fn forks_at_earlier_round(&self) -> bool {
        true
    }

    // Its first message and its question, each a message of the stream it is given.
    fn fork_messages(&self) -> usize {
        2
    }

    fn round(&self, round: &RoundStart) -> Start {
        Start {
            args: start::arguments(round),
            stdin: start::stdin(round.message),
            files: Vec::new(),
            messages: 1,
        }
    }

    fn fork(&self, round: &RoundStart, begins: Option<&str>, first: Option<&str>, question: &str) -> Start {
        let resumed = RoundStart {
            begin: Begin::Resume,
            ..round.clone()
        };
        Start {
            args: start::forked(start::arguments(&resumed), begins),
            // default: a fork with no first message is given the question alone.
            stdin: first.map_or_else(|| start::stdin(question), |first| start::fork_stdin(first, question)),
            files: Vec::new(),
            // Its first message, where it has one, and its question, each a message of the stream it is given.
            messages: if first.is_some() { 2 } else { 1 },
        }
    }

    fn isolated_fork(&self, round: &RoundStart, message: &str, opening: &str) -> Option<Start> {
        Some(Start {
            args: start::isolated(round, message),
            stdin: start::stdin(opening),
            files: Vec::new(),
            messages: 1,
        })
    }

    // Mentions of files attach their text; tool search lists a placeholder tool beside the return to keep tools
    // deferred (`research/fork-design-reads.md`). An isolated fork has neither.
    fn isolated_environment(&self) -> Vec<(String, String)> {
        vec![
            ("CLAUDE_CODE_DISABLE_FILE_MENTIONS".into(), "1".into()),
            ("ENABLE_TOOL_SEARCH".into(), "false".into()),
        ]
    }

    fn fork_message(&self, text: &str) -> Option<Vec<u8>> {
        Some(start::stdin(text))
    }

    fn fork_exchange(&self, line: &[u8]) -> Option<program::ForkExchange> {
        read::fork_exchange(line)
    }

    fn rehearsal(&self, root: &Path, url: &str) -> Option<Rehearsal> {
        Some(rehearsal::of(root, url))
    }

    fn kept_from_rehearsal(&self, variable: &str) -> bool {
        rehearsal::kept_from(variable)
    }

    fn session_file(&self, directory: &Path, session: &str) -> Result<std::path::PathBuf, String> {
        rehearsal::session_file(directory, session)
    }

    fn cut_session(&self, session: &[u8], message: &str, after: &str) -> Result<CutSession, String> {
        rehearsal::cut(session, message, after)
    }

    fn stand_in(&self, path: &str) -> StandInAnswer {
        rehearsal::stand_in(path)
    }

    fn rehearsed_tools(&self) -> &'static [&'static str] {
        &[read::STRUCTURED_OUTPUT]
    }

    fn sent_request(&self, body: &[u8]) -> Option<SentRequest> {
        rehearsal::sent(body)
    }

    fn ping(&self, round: &RoundStart) -> Start {
        Start {
            args: start::refusing(start::arguments(round)),
            stdin: start::stdin(round.message),
            files: Vec::new(),
            messages: 1,
        }
    }

    fn check(&self, check: &CheckStart) -> Start {
        start::check(check)
    }

    fn reader(&self) -> Box<dyn Reader> {
        Box::new(read::Read::default())
    }

    fn last_message(&self, stream: &[u8]) -> Result<Option<String>, String> {
        read::last_message(stream)
    }

    fn last_isolated_message(&self, stream: &[u8]) -> Result<Option<String>, String> {
        read::message_boundary(stream, true)
    }

    fn ending(&self, line: &[u8]) -> Ending {
        shown::ending(line)
    }

    fn shown(&self, result: &[u8]) -> Result<Shown, String> {
        shown::shown(result)
    }

    fn done(&self, line: &[u8]) -> Vec<Done> {
        shown::done(line)
    }

    fn refuses(&self, begin: Begin, said: &str) -> bool {
        read::refuses(begin, said)
    }

    fn words(&self, report: &str) -> Option<Failure> {
        failure::words(report)
    }

    fn gave_up(&self, report: &str, fields: &Fields) -> bool {
        failure::gave_up(report, fields)
    }

    fn resets_at(&self, report: &str, now: u64, offset: &dyn Fn(Option<&str>) -> Option<i64>) -> Option<u64> {
        failure::resets_at(report, now, offset)
    }

    fn words_given(&self, context: &str) -> String {
        start::words_given(context)
    }

    fn words_of(&self, given: &str) -> Option<String> {
        start::words_of(given)
    }

    fn variables(&self) -> Vec<(String, String)> {
        start::environment()
    }

    fn directory(&self) -> Option<&str> {
        Some(account::VARIABLE)
    }

    fn token(&self) -> &str {
        account::TOKEN
    }

    fn owns(&self, variable: &str) -> bool {
        start::PROGRAM.iter().any(|prefix| variable.starts_with(prefix))
    }

    fn credential(&self, variable: &str) -> bool {
        account::ABOVE_TOKEN.contains(&variable)
    }

    fn directory_faults(&self, directory: &Path) -> Vec<String> {
        account::settings_file_faults(directory)
    }

    fn prepare_directory(&self, directory: &Path) -> Result<(), String> {
        account::forget_address(directory)
    }

    fn adding(&self, command: &str) -> String {
        format!(
            "Run `{command} {}` while the browser is signed in to that account, and paste the token it prints.",
            account::MAKE_TOKEN
        )
    }

    fn token_life_ms(&self) -> Option<u64> {
        Some(account::LIFE_MS)
    }

    fn service(&self, env: &dyn Fn(&str) -> Option<String>) -> String {
        host(env("ANTHROPIC_BASE_URL").as_deref())
    }

    fn models_start(&self) -> Start {
        models::start()
    }

    fn models_answered(&self, line: &[u8]) -> bool {
        models::answered(line)
    }

    fn models_read(&self, output: &[u8]) -> Result<Vec<program::Model>, String> {
        models::read(output)
    }

    fn knows_model(&self, model: &str) -> bool {
        knows_model(model)
    }

    fn model_of<'a>(&self, name: &'a str) -> &'a str {
        // default: `split` always gives a first piece, so the `unwrap_or` is never taken.
        name.split('[').next().unwrap_or(name)
    }

    fn cache_ms(&self) -> Option<u64> {
        Some(CACHE_MS)
    }

    fn compact_range(&self) -> (u64, u64) {
        COMPACT_RANGE
    }

    fn price_shape(&self) -> PriceShape {
        PriceShape {
            written_short: 1.25,
            written_long: 2.0,
            output: Some(5.0),
            read_most: 0.1,
            long: None,
        }
    }

    fn reports_cost(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_network_is_looked_at_on_the_services_host() {
        assert_eq!(host(None), "api.anthropic.com:443");
        assert_eq!(host(Some("https://proxy.example:8443/v1")), "proxy.example:8443");
        assert_eq!(host(Some("http://gateway.example")), "gateway.example:443");
    }

    // A model run with its larger context window is the model, by its prices and its history: the name is read
    // without what the command line writes after it. Moved from the driver, which names no program's models.
    #[test]
    fn a_models_name_is_read_without_its_context_window() {
        use program::Program as _;
        assert_eq!(Claude.model_of("claude-opus-5-5[1m]"), "claude-opus-5-5");
        assert_eq!(Claude.model_of("claude-next-9"), "claude-next-9");
    }

    #[test]
    fn the_models_the_command_line_takes_are_known_and_others_are_not() {
        for model in [
            "opus",
            "fable",
            "claude-opus-5-5",
            "claude-haiku-5-5[1m]",
            "claude-3-5-sonnet-20241022",
            "claude-poem-5",
        ] {
            assert!(knows_model(model), "{model}");
        }
        for model in [
            "gpt-5",
            "claude-opus",
            "poem",
            "claude-5",
            "claude-Poem-5",
            "Opus",
            "claude-opus-sonnet-5",
            "",
        ] {
            assert!(!knows_model(model), "{model}");
        }
    }
}
