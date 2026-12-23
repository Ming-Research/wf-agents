//! The agents' program `codex`, Codex's command line, behind the interface of the crate `program`: each start of it
//! ([`start`]), its stream read into facts ([`read`]) and read back for the page ([`shown`]), the form of return as its
//! service takes it ([`strict`]), what it says of a failure ([`failure`]) and of the account it runs under
//! ([`account`]) and of the usage of its account ([`usage`]).
//!
//! An agent's round is one run of `codex exec` (decision agents-run-by-their-programs-print-mode), in a session the
//! program names: begun with no id, the program saying the one it gave it, and gone on in under that id
//! (`exec resume`). The program reports no cost: its calls are priced at what the installation's settings give its
//! models ([`program::Program::reports_cost`]).

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

use std::path::Path;

use program::{
    Begin, CheckStart, Done, Ending, Failure, Fields, LongContext, Naming, PriceShape, Reader, RoundStart, Shown, Start,
};

pub mod account;
pub mod failure;
pub mod models;
pub mod read;
pub mod shown;
pub mod start;
pub mod strict;
pub mod usage;

/// The name the installation's settings and the records give the program.
pub const NAME: &str = "codex";

/// The bounds of a requested limit. Codex may compact earlier according to the model's own window.
const COMPACT_RANGE: (u64, u64) = (50_000, 1_000_000);

/// Codex's command line.
#[derive(Clone, Copy, Debug, Default)]
pub struct Codex;

/// Whether the command line takes a model by this name, as OpenAI names its models for it: `gpt-` and a version of
/// digits and dots, then a word of the model's own where it has one (`gpt-6.2-sol`, `gpt-6-luna`, `gpt-5`); a name in
/// no such form it does not take.
pub fn knows_model(model: &str) -> bool {
    let Some(rest) = model.strip_prefix("gpt-") else {
        return false;
    };
    let mut parts = rest.split('-');
    // default: `split` gives at least its first part, empty where the name is `gpt-` alone, which is refused below.
    let version = parts.next().unwrap_or_default();
    let numbered = !version.is_empty()
        && version
            .split('.')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    numbered && parts.all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

/// The variable that names the service's address where the installation keeps it for the programs. The program reads no
/// variable of it, so a start is given it as the program's setting ([`start::address_arguments`]).
pub const ADDRESS: &str = "OPENAI_BASE_URL";

/// The host and port a look at the network connects to: the host of [`ADDRESS`] where it is given, or else OpenAI's
/// API.
pub fn host(base: Option<&str>) -> String {
    let named = base.and_then(|url| {
        // default: an address with no `://` is taken as the host part as it is written.
        let rest = url.split_once("://").map_or(url, |(_, r)| r);
        rest.split('/').next().filter(|h| !h.is_empty()).map(str::to_string)
    });
    // default: with no `OPENAI_BASE_URL` (or an address with no host) the look at the network goes to OpenAI's own API,
    // the program's default that the doc of `Program::service` names.
    let host = named.unwrap_or_else(|| "api.openai.com".to_string());
    if host.contains(':') {
        host
    } else {
        format!("{host}:443")
    }
}

impl program::Program for Codex {
    fn name(&self) -> &str {
        NAME
    }

    fn naming(&self) -> Naming {
        Naming::Program
    }

    fn forks_at_earlier_round(&self) -> bool {
        false
    }

    fn fork_messages(&self) -> usize {
        1
    }

    fn round(&self, round: &RoundStart) -> Start {
        start::round(round)
    }

    fn fork(&self, round: &RoundStart, _: Option<&str>, _first: Option<&str>, question: &str) -> Start {
        start::fork(round, question)
    }

    fn ping(&self, round: &RoundStart) -> Start {
        start::ping(round)
    }

    fn check(&self, check: &CheckStart) -> Start {
        start::check(check)
    }

    fn reader(&self) -> Box<dyn Reader> {
        Box::new(read::Read::default())
    }

    fn last_message(&self, _: &[u8]) -> Result<Option<String>, String> {
        // The program forks a session only at its end, and its stream names no message to fork at.
        Ok(None)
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
        failure::refuses(begin, said)
    }

    fn words(&self, report: &str) -> Option<Failure> {
        failure::words(report)
    }

    fn gave_up(&self, _: &str, _: &Fields) -> bool {
        false
    }

    fn resets_at(&self, _: &str, _: u64, _: &dyn Fn(Option<&str>) -> Option<i64>) -> Option<u64> {
        None
    }

    fn words_given(&self, context: &str) -> String {
        start::words_given(context)
    }

    fn words_of(&self, given: &str) -> Option<String> {
        start::words_of(given)
    }

    fn variables(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn directory(&self) -> Option<&str> {
        Some(account::VARIABLE)
    }

    fn token(&self) -> &str {
        account::TOKEN
    }

    fn owns(&self, variable: &str) -> bool {
        account::OWN.iter().any(|prefix| variable.starts_with(prefix))
    }

    fn credential(&self, variable: &str) -> bool {
        account::CREDENTIALS.contains(&variable)
    }

    fn directory_faults(&self, directory: &Path) -> Vec<String> {
        account::directory_faults(directory)
    }

    fn adding(&self, _: &str) -> String {
        account::ADDING.to_string()
    }

    fn logins(&self, command: &str) -> Option<program::LoginWay> {
        Some(program::LoginWay {
            command: format!("{command} login"),
            file: account::LOGIN_FILE,
        })
    }

    fn login_faults(&self, directory: &Path) -> Vec<String> {
        account::login_faults(directory)
    }

    fn reports_usage(&self, sign: program::Sign) -> bool {
        // Only a ChatGPT plan has usage windows, and an account of a login is one: an API key has none.
        sign == program::Sign::Login
    }

    fn usage_start(&self) -> Option<Start> {
        Some(usage::start())
    }

    fn usage_answered(&self, line: &[u8]) -> bool {
        usage::answered(line)
    }

    fn usage_read(&self, output: &[u8], now: u64) -> Result<program::UsageSaid, String> {
        usage::read(output, now)
    }

    fn token_life_ms(&self) -> Option<u64> {
        None
    }

    fn address_arguments(&self, env: &[(String, String)]) -> Vec<String> {
        start::address_arguments(env)
    }

    fn service(&self, env: &dyn Fn(&str) -> Option<String>) -> String {
        host(env(ADDRESS).as_deref())
    }

    fn models_start(&self) -> Start {
        models::start()
    }

    fn models_answered(&self, line: &[u8]) -> bool {
        usage::answered(line)
    }

    fn models_read(&self, output: &[u8]) -> Result<Vec<program::Model>, String> {
        models::read(output)
    }

    fn knows_model(&self, model: &str) -> bool {
        knows_model(model)
    }

    fn model_of<'a>(&self, name: &'a str) -> &'a str {
        name
    }

    fn cache_ms(&self) -> Option<u64> {
        // The records give no one lifetime of a session in the service's cache: past half an hour one model reads little of
        // it and another all of it (research/usage-report-readings.md), against the half hour OpenAI's guide says. Taken
        // as none, no wait is kept warm and no round is judged a miss of a cache that may have let it go.
        None
    }

    fn compact_range(&self) -> (u64, u64) {
        COMPACT_RANGE
    }

    fn deferred_compaction(&self) -> Option<u64> {
        None
    }

    fn price_shape(&self) -> PriceShape {
        // As OpenAI's guide prices a write to the prompt cache of the 30-minute lifetime, which a request that asks
        // for none gets: a quarter more than a token sent fresh. Its price page's 12-hour write costs twice as much,
        // and `codex exec` sends no lifetime (its source at `rust-v0.172.0`), so both lengths take this one. A read at a
        // tenth of a fresh token at the dearest, and what comes back at each model's own price. The price page gives
        // gpt-6's models (gpt-6.2-sol, gpt-6.3-astra, gpt-6-luna, gpt-6-astra) long rates above 272,000 input tokens,
        // twice for what is sent and half as much again for what comes back; some earlier models, such as gpt-5.2 and
        // gpt-4.1, have one rate and would be priced too high above the line.
        PriceShape {
            written_short: 1.25,
            written_long: 1.25,
            output: None,
            read_most: 0.1,
            long: Some(LongContext {
                above: 272_000,
                input_times: 2.0,
                output_times: 1.5,
            }),
        }
    }

    fn reports_cost(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use program::Program;

    use super::*;

    // The settings are told which variables are a credential above an account's key and which the program reads itself:
    // an API key and an access token of its own, and every variable of its two prefixes. Fails where a settings file
    // could give the program a credential of no account's.
    // Isolated reading is offered only to a program that can begin at a proved message, which this one cannot.
    #[test]
    fn codex_offers_no_isolated_fork() {
        assert!(!Codex.forks_at_earlier_round());
        assert!(Codex.last_isolated_message(b"{}\n").is_err());
    }

    #[test]
    fn the_credentials_above_an_accounts_key_and_the_variables_it_reads_are_told_to_the_settings() {
        for name in ["OPENAI_API_KEY", "CODEX_ACCESS_TOKEN"] {
            assert!(Codex.credential(name), "{name}");
        }
        for name in ["CODEX_HOME", "OPENAI_BASE_URL", "PATH", ""] {
            assert!(!Codex.credential(name), "{name}");
        }
        for name in ["CODEX_HOME", "OPENAI_BASE_URL", "OPENAI_API_KEY"] {
            assert!(Codex.owns(name), "{name}");
        }
        for name in ["PATH", "HOME", "ANTHROPIC_API_KEY"] {
            assert!(!Codex.owns(name), "{name}");
        }
    }

    #[test]
    fn the_models_the_command_line_takes_are_known_and_others_are_not() {
        for model in [
            "gpt-6-luna",
            "gpt-6.1-terra",
            "gpt-6.2-sol",
            "gpt-6.2-astra",
            "gpt-5",
            "gpt-5.1-codex",
        ] {
            assert!(knows_model(model), "{model}");
        }
        for model in [
            "claude-opus-5-5",
            "gpt-",
            "gpt-x",
            "gpt-6..2",
            "gpt-6.2-",
            "GPT-6",
            "gpt-6.2-Sol",
            "",
        ] {
            assert!(!knows_model(model), "{model}");
        }
    }

    #[test]
    fn the_network_is_looked_at_on_the_services_host() {
        assert_eq!(host(None), "api.openai.com:443");
        assert_eq!(host(Some("https://proxy.example:8443/v1")), "proxy.example:8443");
    }
}
