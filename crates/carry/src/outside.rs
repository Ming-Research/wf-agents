//! The check of the outside the agents' rounds need, which the engine takes by itself while they wait for it, with no
//! round and in no work's session, under the account in use: an account to run under; the network to their service,
//! by a look at its host; and, once both are well, one short request on the cheapest level's model, in a session that
//! is not kept, with the agents' program in use, as it makes the request ([`program::Program::check`]), its directory
//! and environment built as a round's is, with the account's credential, at each check. What is down is said by the
//! first of them that is, the short request's failure told apart as a round's is ([`failure`]). With no account in
//! use, the check is down with nothing run, in the words beside the flows (decision no-default-credential).
//!
//! Only the short request finds a token the service refuses, as a command line that cannot run. A token the keychain
//! cannot give is that too, in the keychain's words. A token not yet kept is checked the same way before it is kept
//! ([`Check::check_token`]). What the short request's stream says of the account's usage is heard with what was found.
//! Where the program reads the usage of an account of a login by a start of its own
//! ([`program::Program::usage_start`]), that start is made beside the short request, and what it says of the usage is
//! heard too, or why it cannot be read. The same start is made alone ([`Check::read_usage`]) once a call has been made under
//! such an account, by a try of a round or by a fork, where the usage was last heard of long enough ago. The owner's look at the accounts is
//! this check, under each account looked under. An account of a login directory is checked the same way before it is added ([`Check::check_login`]), its
//! directory made and the program found with no sign-in in it, or with what would change the rounds, as a command line
//! that cannot run.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use driver::{Found, ProgramRead, Said};
use service::{Account, Clock, Heard, Network, Outside, Swap, SystemClock, Token, Tokens};
use tokio::process::Command;
use work::Time;

use program::{CheckStart, Program, Start};

use crate::account::Credential;
use crate::programs::Purpose;
use crate::settings::{Agents, Settings};
use crate::{account, cli, failure, process};

/// How long the short request is given to be answered: the command line tries a service that does not answer again
/// itself, for a while, before it says so.
const REQUEST_WAIT: Duration = Duration::from_secs(120);

/// How long the program's own read of the account's usage is given to answer: one start of the program and one request
/// to the service, with no model's answer to wait for.
const USAGE_WAIT: Duration = Duration::from_secs(30);

/// How long `date` is given to say a time zone's distance from UTC: it ends at once, so one that has not ended in this
/// long is hung and is stopped.
const ZONE_WAIT: Duration = Duration::from_secs(10);

/// A time zone's distance from UTC in seconds, as `date` gives it there; the local one for none. Run by
/// [`process::output_blocking`], in a group of its own and with a limit, where a usage limit's reset is worked out.
pub(crate) fn zone_offset(zone: Option<&str>) -> Option<i64> {
    let mut c = crate::programs::command_std(Purpose::ZoneOffset);
    c.arg("+%z");
    if let Some(z) = zone {
        c.env("TZ", z);
    }
    // default: a `date` that cannot run or an offset that cannot be read gives none, which `resets_at` takes as the
    // reset not being known.
    let out = process::output_blocking(c, &[], ZONE_WAIT).ok()?;
    let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let (sign, digits) = match t.split_at_checked(1)? {
        ("-", d) => (-1, d),
        ("+", d) => (1, d),
        _ => return None,
    };
    // default: a `date` that cannot run or an offset that cannot be read gives none, which `resets_at` takes as the
    // reset not being known.
    let h: i64 = digits.get(..2)?.parse().ok()?;
    // default: a `date` that cannot run or an offset that cannot be read gives none, which `resets_at` takes as the
    // reset not being known.
    let m: i64 = digits.get(2..4)?.parse().ok()?;
    Some(sign * (h * 3600 + m * 60))
}

/// The check of the outside of the agents' rounds, as the installation's settings say how they run.
pub struct Check {
    /// The agents' program in use.
    program: Arc<dyn Program>,
    /// The command that starts it, as its table in the settings names it.
    command: String,
    /// How the agents are run, of which the environment is built at each check, as a round's is
    /// ([`cli::environment`]).
    agents: Agents,
    /// The engine's data directory, which holds the program's directory of settings and sessions and its home.
    data: PathBuf,
    /// The engine's own environment, of which the command line is given what a round is.
    engine: Vec<(String, String)>,
    /// The variables every agent's program has, beside the flows (`agents/refused.toml`).
    refused: BTreeMap<String, String>,
    /// What keeps the tokens of the accounts.
    tokens: Arc<dyn Tokens>,
    /// The model of the cheapest level.
    model: String,
    /// Where the short request runs: a directory no project owns, which holds no guide for the command line to read.
    dir: PathBuf,
    /// The look at the network to the agents' service.
    network: Arc<dyn Network>,
    /// The clock a usage limit's reset is read by, where the command line gives it as a time of day.
    clock: Arc<dyn Clock>,
    /// Why the short request failed where the command line ended with no result, in the words beside the flows.
    words: flow::agents::ProgramWords,
    /// What the check finds down where it says it itself, in the words beside the flows.
    said: flow::agents::CheckWords,
}

impl Check {
    /// The check the settings say: with the agents' command, the data directory, `data`, which holds the program's directory and home, and environment, the
    /// token of the account it is taken under as what keeps the tokens gives it, the short request on the cheapest
    /// level's model, and the network looked at on the service's host ([`failure::Look`]); what it finds down is said
    /// in the words beside the flows of a program's end and of the check's own, and with the variables every agent's
    /// program has beside the flows; all of the agents' program in use, `program`.
    pub fn of(
        settings: &Settings,
        beside: &flow::agents::Agents,
        tokens: Arc<dyn Tokens>,
        data: &Path,
        program: Arc<dyn Program>,
    ) -> Result<Check, String> {
        let levels = settings.levels()?;
        let cheapest =
            (levels.levels().first()).ok_or_else(|| "agents.levels: there is at least one level".to_string())?;
        let table = (settings.program_named(program.name())).ok_or_else(|| {
            format!(
                "agents.programs.{}: the settings give the program no table",
                program.name()
            )
        })?;
        let model = (table.models.get(&cheapest.name)).cloned().ok_or_else(|| {
            format!(
                "agents.programs.{}.models: level {:?} has no model",
                program.name(),
                cheapest.name
            )
        })?;
        Ok(Check {
            network: Arc::new(failure::Look {
                program: program.clone(),
                kept: settings.agents.env.clone(),
            }),
            program,
            command: table.command.clone(),
            agents: settings.agents.clone(),
            data: data.to_path_buf(),
            engine: crate::programs::engine().to_vec(),
            refused: beside.refused.environment.clone(),
            tokens,
            model,
            dir: std::env::temp_dir(),
            clock: Arc::new(SystemClock),
            words: beside.cost.program.clone(),
            said: beside.cost.check.clone(),
        })
    }

    /// This check, with the network looked at by this, in place of the agents' service's host.
    pub fn reaching(self, network: Arc<dyn Network>) -> Check {
        Check { network, ..self }
    }

    /// The agents' program's command line for this start of it, its environment, with the credential, and its
    /// directory.
    fn command(&self, start: &Start, credential: &Credential, purpose: Purpose<'_>) -> Command {
        let mut command = crate::programs::command(purpose);
        let env = cli::environment(
            &self.agents,
            self.program.as_ref(),
            &self.data,
            self.engine.iter().cloned(),
            // The program is run for no project's command, so no project's variables are given it.
            &BTreeMap::new(),
            &self.refused,
            credential,
        );
        command
            .args(self.program.address_arguments(&env))
            .args(&start.args)
            .env_clear()
            .envs(env)
            .current_dir(&self.dir);
        command
    }

    /// What is heard where the command line cannot be run, for this reason.
    fn cannot(why: String) -> Heard {
        Heard::from(Found::Down {
            failure: decide::run::Failure::CannotRun,
            why,
            resets: None,
        })
    }

    /// What is heard under the account: with none, that none is in use, nothing run; its credential not given, a command
    /// line that cannot run; else as [`Check::found`] finds it.
    async fn under(&self, account: Option<Account>) -> Heard {
        match account::credential_of(&self.tokens, account.as_ref(), &self.said.no_account).await {
            Ok(credential) => self.found(&credential).await,
            Err(why) => Check::cannot(why),
        }
    }

    /// What is heard under the login directory of an account not yet added: its directory made where it is not, then
    /// as [`Check::found`] finds it; why the directory cannot be made or run in, as a command line that cannot run.
    async fn under_login(&self, account: String) -> Heard {
        let (tokens, named, program) = (self.tokens.clone(), account.clone(), self.program.name().to_string());
        let entered = tokio::task::spawn_blocking(move || {
            tokens.prepare_login(&named, &program)?;
            tokens.enter_login_of(&named, &program)
        })
        .await;
        match entered {
            Ok(Ok(login)) => self.found(&Credential::Login(login)).await,
            Ok(Err(why)) => Check::cannot(format!("the login of the account {account} cannot be run in: {why}")),
            Err(e) => Check::cannot(format!("the login of the account {account} could not be read: {e}")),
        }
    }

    /// What is down, of the network and the service, in that order, under this credential, with what the service said
    /// of its usage; well where neither is.
    async fn found(&self, credential: &Credential) -> Heard {
        let network = self.network.clone();
        let down = |why: String| {
            Heard::from(Found::Down {
                failure: decide::run::Failure::Offline,
                why,
                resets: None,
            })
        };
        // A look that panicked says so, and is not taken for a network that does not reach the service.
        match tokio::task::spawn_blocking(move || network.reached()).await {
            Ok(true) => self.request(credential).await,
            Ok(false) => down(self.said.offline.clone()),
            Err(e) => down(format!("{} (the look at the network failed: {e})", self.said.offline)),
        }
    }

    /// What the short request heard, as [`Check::asked`] finds it, said for every caller alike: words of the program's
    /// that hold the token hold it no more, and a request that met the usage limit, where the service named no window,
    /// says the account is at its limit, with its reset where it was said. Where the program reads the usage of the
    /// account by a start of its own ([`program::Program::usage_start`]), the read is made beside the short request: it
    /// gives the usage the stream does not say, or why it could not be read. A request that met the usage limit, where
    /// what was read names no window the service refuses, says the account is at its limit, as the request did, and
    /// the check says that of itself in an observation.
    async fn request(&self, credential: &Credential) -> Heard {
        let request = async {
            let asked = self.asked(credential).await;
            (asked, self.clock.now())
        };
        let (asked, read) = match self.usage_start(credential) {
            Some(start) => {
                let (asked, read) = tokio::join!(request, self.read(credential, &start));
                (asked, Some(read))
            }
            None => (request.await, None),
        };
        let ((found, mut said, mut observations), asked_at) = asked;
        let found = match (found, credential.token()) {
            (Found::Down { failure, why, resets }, Some(token)) if !token.secret().is_empty() => Found::Down {
                failure,
                why: why.replace(token.secret(), "…"),
                resets,
            },
            (found, _) => found,
        };
        let mut not_read = None;
        match read {
            Some(Ok((at, read))) => {
                let read = cli::usage(read);
                observations.push((at, read.clone()));
                observations.sort_by_key(|(at, _)| *at);
                said = Some(read);
            }
            Some(Err(why)) => not_read = Some(why),
            None => {}
        }
        let usage = match (&found, said) {
            (
                Found::Down {
                    failure: decide::run::Failure::UsageLimit,
                    resets,
                    ..
                },
                said,
            ) => Some(match said {
                Some(said) if said.refusal().is_some() || said.windows().iter().any(|window| window.refused) => said,
                said => {
                    let refusal = Said::Limit { resets: *resets };
                    // default: without a clock reading there is no valid observation time for the refusal.
                    if let Ok(at) = asked_at {
                        observations.push((at, refusal.clone()));
                        observations.sort_by_key(|(at, _)| *at);
                    }
                    match said {
                        Some(said) => said.with_refusal(*resets),
                        None => refusal,
                    }
                }
            }),
            (_, Some(said)) => Some(said),
            (_, None) => None,
        };
        Heard {
            found,
            usage,
            observations: Some(observations),
            not_read,
        }
    }

    /// The short start that reads the usage of the account the credential is of, where the program has one for an
    /// account that signs in this way.
    fn usage_start(&self, credential: &Credential) -> Option<Start> {
        let sign = match credential {
            Credential::Token(_) => program::Sign::Token,
            Credential::Login(_) => program::Sign::Login,
        };
        if !self.program.reports_usage(sign) {
            return None;
        }
        self.program.usage_start()
    }

    /// What the program's own start says of the account's usage, read as the program reads it; or why it could not be
    /// read, in words that say what the program printed on its standard error where it answered nothing.
    async fn read(&self, credential: &Credential, start: &Start) -> Result<(Time, program::UsageSaid), String> {
        let command = self.command(start, credential, Purpose::OutsideUsage(&self.command));
        let answered = |line: &[u8]| self.program.usage_answered(line);
        let output = process::output_until(command, &start.stdin, USAGE_WAIT, &answered)
            .await
            .map_err(String::from)?;
        // What the program says of a time is held to the time now, so that where the clock cannot be read nothing of
        // the usage is taken for read.
        let now = self
            .clock
            .now()
            .map_err(|clock| format!("the usage was not read, as the clock cannot be read: {clock}"))?;
        self.program
            .usage_read(&output.stdout, now.0)
            .map(|said| (now, said))
            .map_err(|why| {
                let said = process::tail(String::from_utf8_lossy(&output.stderr).trim().as_bytes());
                match said.is_empty() {
                    true => why,
                    false => format!("{why}; the program said: {said}"),
                }
            })
    }

    /// What the short request found: well where the service answered it with a message that is no error, else what
    /// is down as its failure tells it; with what its stream said of the usage, where it said anything.
    async fn asked(&self, credential: &Credential) -> (Found, Option<Said>, Vec<(Time, Said)>) {
        let start = self.program.check(&CheckStart {
            model: &self.model,
            message: &self.said.request,
        });
        let command = self.command(&start, credential, Purpose::OutsideCheck(&self.command));
        let mut stream = cli::Stream::of(&self.program);
        let mut observations = Vec::new();
        let mut line = |line: &[u8]| {
            stream.line_with_usage(line, |said| {
                // default: without a clock reading there is no valid observation time for the ceiling.
                if let Ok(at) = self.clock.now() {
                    observations.push((at, said.clone()));
                }
            });
        };
        let output = match process::output_given_with_lines(command, &start.stdin, REQUEST_WAIT, &mut line).await {
            Ok(output) => output,
            Err(unrun) => {
                // One that did not end in time had no answer from the service; one that cannot be started is the
                // command line failing to run.
                let failure = match &unrun {
                    process::Unrun::Timeout(_) => decide::run::Failure::Unavailable,
                    process::Unrun::Cannot(why) => {
                        failure::of(why, &program::Fields::default(), None, self.program.as_ref())
                    }
                };
                let down = Found::Down {
                    failure,
                    why: unrun.into(),
                    resets: None,
                };
                return (down, None, Vec::new());
            }
        };
        let said = stream.usage().cloned();
        if stream.answered() {
            return (Found::Well, said, observations);
        }
        let had_result = stream.has_result();
        let no = match stream.read(&self.words) {
            Ok(_) => return (Found::Well, said, observations),
            Err(no) => no,
        };
        // What it said, as a round's failure says it: its result's error, or else the end of what it wrote of itself.
        let why = match (output.status.success(), had_result) {
            (true, _) => no.why,
            (false, true) => process::ended(&self.words, &self.command, output.status, &no.why),
            (false, false) => {
                let tail = process::tail(String::from_utf8_lossy(&output.stderr).trim().as_bytes());
                process::ended(&self.words, &self.command, output.status, &tail)
            }
        };
        let report = match (output.status.success(), had_result) {
            (true, _) | (false, true) => no.report,
            (false, false) => String::from_utf8_lossy(&output.stderr).trim().to_string(),
        };
        let failure = failure::of(&report, &no.said, no.spent.as_ref(), self.program.as_ref());
        // Where the clock cannot be read the reset is not known, and the words say so: a reset worked out from a time
        // that is not now is wrong, and one left out unsaid is taken for a limit that gives none.
        let mut why = why;
        let resets = match (failure == decide::run::Failure::UsageLimit).then(|| self.clock.now()) {
            Some(Ok(now)) => failure::resets(&report, &no.said, now.0, &zone_offset, self.program.as_ref()).map(Time),
            Some(Err(clock)) => {
                why = format!("{why} (when the limit resets is not known: the clock cannot be read: {clock})");
                None
            }
            None => None,
        };
        (Found::Down { failure, why, resets }, said, observations)
    }
}

/// The checks of the outside of every agents' program the settings name, by the program's name: a check under an
/// account is the check of the program the account was added for.
pub struct Checks {
    /// What is said where no account is in use, in the words beside the flows.
    no_account: String,
    /// The check of each program, which a change of the settings put in force while the engine runs replaces whole: a
    /// check takes the one of its program as it begins.
    by_program: Arc<Swap<BTreeMap<String, Arc<Check>>>>,
}

impl Checks {
    /// The check of each program, and the words that say no account is in use, with which a check under none is a
    /// command line that cannot run, nothing run.
    pub fn new(no_account: &str, by_program: BTreeMap<String, Check>) -> Checks {
        Checks {
            no_account: no_account.to_string(),
            by_program: Swap::new(
                by_program
                    .into_iter()
                    .map(|(name, check)| (name, Arc::new(check)))
                    .collect(),
            ),
        }
    }

    /// Replaces the check of each program: what a check that begins from now takes.
    pub fn replace(&self, by_program: BTreeMap<String, Check>) {
        self.by_program.set(
            by_program
                .into_iter()
                .map(|(name, check)| (name, Arc::new(check)))
                .collect(),
        );
    }

    /// The check of the program of this name; none where it has none.
    fn of(&self, program: &str) -> Option<Arc<Check>> {
        self.by_program.get().get(program).cloned()
    }

    /// What is heard where the settings give the program no table, so that no check is made under its account.
    fn no_table(program: &str) -> Pin<Box<dyn Future<Output = Heard> + Send + 'static>> {
        let program = program.to_string();
        Box::pin(async move {
            Check::cannot(format!(
                "the settings give the agents' program {program} no table, so no check is made under its account"
            ))
        })
    }
}

impl Outside for Checks {
    fn check(&self, account: Option<Account>) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        // The check of an account is its program's; where no account is in use, no program is, and nothing is run.
        let Some(account) = account else {
            let no_account = Check::cannot(self.no_account.clone());
            return Box::pin(async move { no_account });
        };
        match self.of(&account.program) {
            Some(check) => Box::pin(async move { check.check(Some(account)).await }),
            None => Checks::no_table(&account.program),
        }
    }

    fn check_token(&self, program: &str, token: Token) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        match self.of(program) {
            Some(check) => {
                let program = program.to_string();
                Box::pin(async move { check.check_token(&program, token).await })
            }
            None => Checks::no_table(program),
        }
    }

    fn check_login(&self, program: &str, account: String) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        match self.of(program) {
            Some(check) => {
                let program = program.to_string();
                Box::pin(async move { check.check_login(&program, account).await })
            }
            None => Checks::no_table(program),
        }
    }

    fn read_usage(&self, account: Account) -> Pin<Box<dyn Future<Output = ProgramRead> + Send + '_>> {
        match self.of(&account.program) {
            Some(check) => Box::pin(async move { check.read_usage(account).await }),
            None => Box::pin(async { None }),
        }
    }
}

impl Outside for Check {
    fn check(&self, account: Option<Account>) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        Box::pin(self.under(account))
    }

    fn check_token(&self, _: &str, token: Token) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        Box::pin(async move { self.found(&Credential::Token(token)).await })
    }

    fn check_login(&self, _: &str, account: String) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        Box::pin(self.under_login(account))
    }

    fn read_usage(&self, account: Account) -> Pin<Box<dyn Future<Output = ProgramRead> + Send + '_>> {
        Box::pin(async move {
            let credential = match account::credential_of(&self.tokens, Some(&account), &self.said.no_account).await {
                Ok(credential) => credential,
                Err(why) => return Some(Err(why)),
            };
            let start = self.usage_start(&credential)?;
            Some(self.read(&credential, &start).await.map(|(_, said)| cli::usage(said)))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use decide::run::Failure;
    use driver::Window;

    use super::*;

    /// The account of this name, whose credential is a token, as the carriers are handed it.
    fn token_account(name: &str) -> Account {
        Account {
            addition: None,
            name: name.to_string(),
            kind: store::AccountKind::Token,
            program: "claude".to_string(),
        }
    }

    /// A network that is reached, or not.
    struct Reached(bool);

    /// A clock that stands at this time: 2026-10-25 20:00 UTC, as the tests of a reset read it.
    struct At;

    impl Clock for At {
        fn now(&self) -> Result<Time, String> {
            Ok(Time(1_792_958_400_000))
        }
    }

    impl Network for Reached {
        fn reached(&self) -> bool {
            self.0
        }
    }

    /// A clock that cannot be read.
    struct Broken;

    impl Clock for Broken {
        fn now(&self) -> Result<Time, String> {
            Err("the clock is set before 1970".to_string())
        }
    }

    /// A network whose look panics.
    struct Panics;

    impl Network for Panics {
        fn reached(&self) -> bool {
            panic!("the look at the network broke");
        }
    }

    /// The check of a command line that is this shell script, which keeps each call's arguments in `calls`, one line
    /// a call, and the token and the directory it was given in `given`, with the network reached or not; the token of
    /// the account `work` kept.
    fn check(dir: &std::path::Path, script: &str, reached: bool) -> Check {
        let command = dir.join("claude");
        let body = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\necho \"$CLAUDE_CODE_OAUTH_TOKEN $CLAUDE_CONFIG_DIR\" >> '{}'\n\
             echo \"$GIT_ALLOW_PROTOCOL\" >> '{}'\necho \"$HOME\" >> '{}'\n{script}\n",
            dir.join("calls").display(),
            dir.join("given").display(),
            dir.join("protocol").display(),
            dir.join("home_given").display()
        );
        std::fs::write(&command, body).unwrap();
        std::fs::set_permissions(&command, std::fs::Permissions::from_mode(0o755)).unwrap();
        let programs = program::Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program");
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        let kept = service::KeptTokens::new();
        kept.keep("work", &Token::new("sk-ant-oat01-secret".to_string()))
            .unwrap();
        Check {
            program: Arc::new(claude::Claude),
            command: command.display().to_string(),
            agents: settings.agents,
            data: dir.to_path_buf(),
            engine: vec![("PATH".to_string(), std::env::var("PATH").unwrap_or_default())],
            refused: beside().refused.environment,
            tokens: Arc::new(kept),
            model: "claude-haiku-5-5".to_string(),
            dir: dir.to_path_buf(),
            network: Arc::new(Reached(reached)),
            clock: Arc::new(At),
            words: words().program,
            said: words().check,
        }
    }

    /// The check of a command line that is this shell script as Codex's, whose accounts are login directories under
    /// `dir`: it keeps each call's arguments in `calls`, and the directory and the key it was given in `given`, a line
    /// each, as `directory|key`; with the directories the check runs in, which hold no token.
    fn check_codex(dir: &std::path::Path, script: &str) -> (Check, Arc<crate::account::Logins>) {
        let command = dir.join("codex");
        let body = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\necho \"$CODEX_HOME|$CODEX_API_KEY\" >> '{}'\n{script}\n",
            dir.join("calls").display(),
            dir.join("given").display(),
        );
        std::fs::write(&command, body).unwrap();
        std::fs::set_permissions(&command, std::fs::Permissions::from_mode(0o755)).unwrap();
        let programs = program::Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program");
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        let program: Arc<dyn Program> = Arc::new(codex::Codex);
        let command = command.display().to_string();
        let logins = crate::account::Logins::new(dir, &program, &command).expect("codex has accounts of a login");
        let keychain = crate::keychain::Keychain::new(Path::new("/nowhere/security"), &uuid::Uuid::nil())
            .with_logins_of("codex", Some(logins.clone()));
        let check = Check {
            program,
            command,
            agents: settings.agents,
            data: dir.to_path_buf(),
            engine: vec![("PATH".to_string(), std::env::var("PATH").unwrap_or_default())],
            refused: beside().refused.environment,
            tokens: Arc::new(keychain),
            model: "gpt-6-luna".to_string(),
            dir: dir.to_path_buf(),
            network: Arc::new(Reached(true)),
            clock: Arc::new(At),
            words: words().program,
            said: words().check,
        };
        (check, logins)
    }

    /// What Codex's stream says where the service answered the short request with a message.
    const CODEX_ANSWERED: &str = r#"{"type":"thread.started","thread_id":"t"}
{"type":"item.completed","item":{"type":"agent_message","text":"ok"}}"#;

    /// The account of this name, whose credential is a login directory.
    fn login_account(name: &str) -> Account {
        Account {
            addition: None,
            name: name.to_string(),
            kind: store::AccountKind::Login,
            program: "codex".to_string(),
        }
    }

    /// What is written beside the repository's flows.
    fn beside() -> flow::agents::Agents {
        repo_flows::beside()
    }

    /// What is written beside the repository's flows of the agents' program and of the check.
    fn words() -> flow::agents::Cost {
        crate::acts::cost()
    }

    /// The lines a file the script wrote holds, a line each call.
    fn lines(dir: &std::path::Path, file: &str) -> Vec<String> {
        let calls = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        calls.lines().map(str::to_string).collect()
    }

    /// The arguments of each call the check made of the command line, a line each.
    fn calls(dir: &std::path::Path) -> Vec<String> {
        lines(dir, "calls")
    }

    /// What the command line answers to the short request: this stream.
    fn answering(stream: &str) -> String {
        format!("cat <<'STREAM'\n{stream}\nSTREAM")
    }

    const ANSWERED: &str = r#"{"type":"system","subtype":"init","claude_code_version":"2.1.323"}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"seven_day":{"utilization":0.04,"resetsAt":1795399200,"status":"allowed"}}}}
{"type":"assistant","parent_tool_use_id":null,"message":{"id":"m1","model":"claude-haiku-5-5","content":[{"type":"text","text":"ok"}],"usage":{"input_tokens":12,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":2}}}
{"type":"result","subtype":"success","is_error":false,"result":"ok","total_cost_usd":0.0001,"usage":{"input_tokens":12,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":2}}"#;

    const OVERLOADED: &str = r#"{"type":"system","subtype":"init","claude_code_version":"2.1.323"}
{"type":"assistant","parent_tool_use_id":null,"error":"overloaded","api_error_status":529,"message":{"content":[{"type":"text","text":"API Error: 529 Overloaded"}]}}
{"type":"result","subtype":"success","is_error":true,"result":"API Error: 529 Overloaded","api_error_status":529,"total_cost_usd":0,"usage":{"input_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":0}}"#;

    const LIMITED: &str = r#"{"type":"system","subtype":"init","claude_code_version":"2.1.323"}
{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1793394000,"rateLimitType":"seven_day"}}
{"type":"result","subtype":"success","is_error":true,"result":"You've hit your weekly limit","total_cost_usd":0,"usage":{"input_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":0}}"#;

    /// The week's window as [`ANSWERED`] names it.
    fn week() -> Window {
        Window {
            name: "seven_day".to_string(),
            utilization: Some(0.04),
            resets: Some(Time(1_795_399_200_000)),
            allowed: true,
            length: Some(604_800_000),
            lapses: true,
            refused: false,
        }
    }

    #[tokio::test]
    async fn one_check_keeps_ordered_observations_from_each_usage_event() {
        use std::sync::atomic::{AtomicU64, Ordering};

        struct EachLine(AtomicU64);
        impl Clock for EachLine {
            fn now(&self) -> Result<Time, String> {
                Ok(Time(self.0.fetch_add(1, Ordering::Relaxed)))
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let reading = |name, share, resets| {
            serde_json::json!({
                "type": "rate_limit_event", "rate_limit_info": {
                    "status": "allowed", "rateLimitType": name, "utilization": share, "resetsAt": resets,
                }
            })
        };
        let output = ANSWERED.replace(
            ANSWERED.lines().nth(1).unwrap(),
            &format!(
                "{}\n{}\n{}",
                reading("seven_day", 0.90, 1_798_019_659_u64),
                reading("seven_day", 0.91, 1_798_019_658_u64),
                reading("five_hour", 0.3, 1_797_431_200_u64),
            ),
        );
        let mut check = check(dir.path(), &answering(&output), true);
        let start = 1_797_416_116_000;
        check.clock = Arc::new(EachLine(AtomicU64::new(start)));
        let heard = check.check(Some(token_account("work"))).await;
        assert_eq!(heard.found, Found::Well);
        let observed = heard.observations.expect("the check stamped its usage");
        let windows: Vec<_> = observed
            .iter()
            .map(|(time, said)| {
                let [window] = said.windows() else {
                    panic!("one window per event: {said:?}")
                };
                (*time, window.name.as_str(), window.utilization, window.resets)
            })
            .collect();
        assert_eq!(
            windows,
            [
                (Time(start), "seven_day", Some(0.90), Some(Time(1_798_019_659_000))),
                (Time(start + 1), "seven_day", Some(0.91), Some(Time(1_798_019_658_000))),
                (Time(start + 2), "five_hour", Some(0.3), Some(Time(1_797_431_200_000))),
            ]
        );
    }

    // Each takes a few milliseconds: a shell script run once or twice.
    #[tokio::test]
    async fn a_check_finds_the_outside_well_where_the_network_and_a_short_request_are_and_hears_the_usage() {
        let dir = tempfile::tempdir().unwrap();
        let mut check = check(dir.path(), &answering(ANSWERED), true);
        // What it asks is the words' `request`, whatever they are.
        check.said.request = "Say pong.".to_string();
        let heard = check.check(Some(token_account("work"))).await;
        assert_eq!(heard.found, Found::Well);
        assert_eq!(
            heard.usage,
            Some(Said::Windows(vec![week()])),
            "the account's usage, as the request's stream names it"
        );
        let calls = calls(dir.path());
        assert_eq!(calls.len(), 1, "no sign-in is asked of: {calls:?}");
        // The short request is on the cheapest level's model, in a session not kept, and names no session of a work;
        // it is given the settings that keep the program's sessions.
        let request = &calls[0];
        assert!(request.ends_with("Say pong."), "{request}");
        for part in [
            "-p",
            "--model claude-haiku-5-5",
            "--no-session-persistence",
            "--max-turns 1",
            r#"--settings {"cleanupPeriodDays":365000}"#,
        ] {
            assert!(request.contains(part), "{part}: {request}");
        }
        for part in ["--resume", "--session-id", "auth"] {
            assert!(!request.contains(part), "{part}: {request}");
        }
        // Under the account's token, in the engine's directory.
        let profile = dir.path().join("profile").display().to_string();
        assert_eq!(lines(dir.path(), "given"), [format!("sk-ant-oat01-secret {profile}")]);
        // With the variable every agent's program has, which stops its git's transports: the short request is one more
        // start of the program, under the same rule.
        assert_eq!(lines(dir.path(), "protocol"), ["none"]);
        // And in the engine's own home, as a round is: the short request is one more start of the program.
        let home = dir.path().join("home").display().to_string();
        assert_eq!(lines(dir.path(), "home_given"), [home]);
    }

    // A few milliseconds: a shell script run three times. The order the check asks in, which keeps a request from
    // being spent where no account is in use or the network is down.
    #[tokio::test]
    async fn a_check_says_what_is_down_by_the_first_of_the_account_the_network_and_the_service_that_is() {
        let dir = tempfile::tempdir().unwrap();
        // No account in use: nothing is run, and the words beside the flows say so.
        let heard = check(dir.path(), &answering(ANSWERED), true).check(None).await;
        let Found::Down { failure, why, .. } = &heard.found else {
            panic!("{heard:?}");
        };
        assert_eq!(*failure, Failure::CannotRun);
        assert_eq!(why, &words().check.no_account);
        assert_eq!(why, "No account is in use: choose one on the Settings view.");
        assert!(calls(dir.path()).is_empty(), "nothing is run");
        // The network down: no request is made.
        let offline = check(dir.path(), &answering(ANSWERED), false)
            .check(Some(token_account("work")))
            .await;
        assert!(
            matches!(
                &offline.found,
                Found::Down {
                    failure: Failure::Offline,
                    why,
                    ..
                } if why == "The network does not reach the agents' service."
            ),
            "{offline:?}"
        );
        assert!(calls(dir.path()).is_empty());
        // The service overloaded, and the account at its usage limit, as the short request's failure tells them; the
        // limit is a window at its limit, as the service names it.
        let overloaded = check(dir.path(), &answering(OVERLOADED), true)
            .check(Some(token_account("work")))
            .await;
        assert!(
            matches!(
                overloaded.found,
                Found::Down {
                    failure: Failure::Unavailable,
                    ..
                }
            ),
            "{overloaded:?}"
        );
        let limited = check(dir.path(), &answering(LIMITED), true)
            .check(Some(token_account("work")))
            .await;
        assert_eq!(
            limited.found,
            Found::Down {
                failure: Failure::UsageLimit,
                why: "The command line's result is an error: You've hit your weekly limit".to_string(),
                resets: Some(Time(1_793_394_000_000)),
            }
        );
        assert_eq!(
            limited.usage,
            Some(Said::Windows(vec![Window {
                name: "seven_day".to_string(),
                utilization: None,
                resets: Some(Time(1_793_394_000_000)),
                allowed: false,
                length: Some(604_800_000),
                lapses: true,
                refused: true,
            }]))
        );
    }

    // A few milliseconds: a shell script run twice. Every caller of the check, the owner's look and the check of a
    // token among them, is given words that hold no token and a limit that names no window; tested once, here.
    // A look at the network that panics is said to have failed, with the panic, and is not read as a network that does
    // not reach the service; no request is made. Fails where a panic of the look is read as `false` alone.
    #[tokio::test]
    async fn a_look_at_the_network_that_panics_is_said_so_and_not_taken_for_a_network_that_is_down() {
        let dir = tempfile::tempdir().unwrap();
        let mut check = check(dir.path(), &answering(ANSWERED), true);
        check.network = Arc::new(Panics);
        let heard = check.check(Some(token_account("work"))).await;
        let Found::Down { failure, why, .. } = &heard.found else {
            panic!("{heard:?}");
        };
        assert_eq!(*failure, Failure::Offline);
        assert!(why.contains("the look at the network failed"), "{why}");
        assert!(why.contains("the look at the network broke"), "{why}");
        assert!(calls(dir.path()).is_empty(), "no request is made");
    }

    #[tokio::test]
    async fn the_check_says_the_program_s_words_without_the_token_and_a_limit_it_named_no_window_of() {
        let dir = tempfile::tempdir().unwrap();
        let said_back = "echo 'Invalid bearer token sk-ant-oat01-secret' >&2; exit 1";
        let heard = check(dir.path(), said_back, true)
            .check(Some(token_account("work")))
            .await;
        let Found::Down { failure, why, .. } = &heard.found else {
            panic!("{heard:?}");
        };
        assert_eq!(*failure, Failure::CannotRun);
        assert!(why.ends_with("Invalid bearer token …"), "{why}");
        assert!(!why.contains("sk-ant"), "{why}");
        // A limit met with no event, the result's words saying its reset: the account is at its limit.
        let words = r#"{"type":"system","subtype":"init","claude_code_version":"2.1.323"}
{"type":"result","subtype":"success","is_error":true,"result":"You've hit your limit · resets 9pm (UTC)","total_cost_usd":0,"usage":{"input_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":0}}"#;
        let dir = tempfile::tempdir().unwrap();
        let heard = check(dir.path(), &answering(words), true)
            .check(Some(token_account("work")))
            .await;
        let Found::Down {
            failure: Failure::UsageLimit,
            resets,
            ..
        } = heard.found
        else {
            panic!("{heard:?}");
        };
        assert!(resets.is_some(), "the reset its words say");
        assert_eq!(heard.usage, Some(Said::Limit { resets }));
    }

    // A zone's offset is what the system's `date` says of it, read from the program run by the entry that gives a
    // short command a limit: a zone named in the form that needs no tables of zones, whose name and offset a person
    // writes, gives its offset east of UTC in seconds, and the zone of no name gives the local one's. Fails where `date`
    // is not run with the zone, or its answer is read as another sign or unit. A few milliseconds.
    #[test]
    fn the_offset_of_a_time_zone_is_what_date_says_of_it() {
        assert_eq!(zone_offset(Some("UTC0")), Some(0));
        assert_eq!(zone_offset(Some("IST-5:30")), Some(5 * 3600 + 30 * 60));
        assert_eq!(zone_offset(Some("EST5")), Some(-5 * 3600));
        let local = zone_offset(None).expect("the local zone has an offset");
        assert!(local.abs() < 15 * 3600 && local % 900 == 0, "{local}");
    }

    // A limit whose reset is told as a time of day is worked out from the time now; where the clock cannot be read, the
    // reset is not known, and the words that say what is down say why, as no time is taken for now.
    #[tokio::test]
    async fn a_limit_whose_reset_is_a_time_of_day_has_no_reset_where_the_clock_cannot_be_read_and_the_words_say_so() {
        let words = r#"{"type":"system","subtype":"init","claude_code_version":"2.1.323"}
{"type":"result","subtype":"success","is_error":true,"result":"You've hit your limit · resets 9pm (UTC)","total_cost_usd":0,"usage":{"input_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":0}}"#;
        let dir = tempfile::tempdir().unwrap();
        let mut check = check(dir.path(), &answering(words), true);
        check.clock = Arc::new(Broken);
        let heard = check.check(Some(token_account("work"))).await;
        let Found::Down {
            failure: Failure::UsageLimit,
            why,
            resets,
        } = heard.found
        else {
            panic!("{heard:?}");
        };
        assert_eq!(resets, None, "no time is taken for now");
        assert!(why.contains("the clock cannot be read"), "{why}");
        assert!(why.contains("the clock is set before 1970"), "{why}");
        assert_eq!(heard.usage, Some(Said::Limit { resets: None }));
    }

    // The check of an account to add, or under an account added, is the check of the program the account is for, not the
    // program in use: with Claude in use, a login for Codex is made in Codex's directory and checked with Codex's command
    // line, a token for Claude with Claude's, an account added for Codex is looked under with Codex's, and a program the
    // settings give no table is a command line that cannot run, naming it. Fails where the program in use is run for
    // another program's account. A few milliseconds: a shell script run a few times.
    #[tokio::test]
    async fn the_check_of_an_account_is_that_of_the_program_it_is_for_and_none_is_run_where_no_account_is_in_use() {
        let (claude_dir, codex_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let claude = check(claude_dir.path(), &answering(ANSWERED), true);
        let (codex, logins) = check_codex(codex_dir.path(), &answering(CODEX_ANSWERED));
        let checks = Checks::new(
            "No account is in use.",
            BTreeMap::from([("claude".to_string(), claude), ("codex".to_string(), codex)]),
        );
        std::fs::create_dir_all(logins.dir("plan")).unwrap();
        std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
        // Each check of a login is two starts of Codex's command line: the short request and the read of the usage.
        assert_eq!(checks.check_login("codex", "plan".to_string()).await.found, Found::Well);
        assert_eq!((calls(codex_dir.path()).len(), calls(claude_dir.path()).len()), (2, 0));
        assert_eq!(checks.check(Some(login_account("plan"))).await.found, Found::Well);
        assert_eq!((calls(codex_dir.path()).len(), calls(claude_dir.path()).len()), (4, 0));
        let fresh = Token::new("sk-ant-oat01-fresh".to_string());
        assert_eq!(checks.check_token("claude", fresh).await.found, Found::Well);
        assert_eq!((calls(codex_dir.path()).len(), calls(claude_dir.path()).len()), (4, 1));
        let Found::Down { failure, why, .. } = checks.check_token("other", Token::new("x".to_string())).await.found
        else {
            panic!("a program with no table has no check");
        };
        assert_eq!(failure, Failure::CannotRun);
        assert!(why.contains("agents' program other no table"), "{why}");
    }

    // A token not yet kept is checked under itself, and an account whose token cannot be given is a command line that
    // cannot run, in the words of what keeps the tokens, and nothing is run for it. A few milliseconds: a shell script
    // run once.
    #[tokio::test]
    async fn a_token_is_checked_under_itself_and_an_account_whose_token_is_not_given_cannot_run() {
        let dir = tempfile::tempdir().unwrap();
        let check = check(dir.path(), &answering(ANSWERED), true);
        let fresh = Token::new("sk-ant-oat01-fresh".to_string());
        assert_eq!(check.check_token("claude", fresh).await.found, Found::Well);
        let given = lines(dir.path(), "given");
        assert_eq!(given.len(), 1);
        assert!(given[0].starts_with("sk-ant-oat01-fresh "), "{given:?}");
        let heard = check.check(Some(token_account("home"))).await;
        let Found::Down { failure, why, .. } = heard.found else {
            panic!("a token not given is no outside well");
        };
        assert_eq!(failure, Failure::CannotRun);
        assert!(
            why.starts_with("the token of the account home could not be read: "),
            "{why}"
        );
        assert_eq!(calls(dir.path()).len(), 1, "nothing is run for it");
    }

    // The kind of what is down where the short request did not end in time is the way it ended, a timeout, and no
    // word of the words beside the flows says it: with them changed to words of a usage limit, a command line that
    // does not answer is the same. The clock stands still, so that the request's time passes at once; the one call of
    // the script is `sleep`, which is killed with its check.
    #[tokio::test(start_paused = true)]
    async fn a_short_request_that_does_not_end_in_time_is_unavailable_whatever_the_words_beside_the_flows_say() {
        let limit = "You've hit your weekly limit. It resets Fri 5pm.".to_string();
        for changed in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let mut check = check(dir.path(), "exec sleep 1000", true);
            if changed {
                check.said = flow::agents::CheckWords {
                    no_account: limit.clone(),
                    offline: limit.clone(),
                    request: limit.clone(),
                };
                for text in [
                    &mut check.words.exited,
                    &mut check.words.signal,
                    &mut check.words.cut_off,
                    &mut check.words.no_stream_result,
                    &mut check.words.no_return,
                    &mut check.words.error,
                    &mut check.words.no_reason,
                ] {
                    *text = limit.clone();
                }
            }
            let heard = check.check(Some(token_account("work"))).await;
            let Found::Down { failure, resets, .. } = &heard.found else {
                panic!("{changed}: {heard:?}");
            };
            assert_eq!(*failure, Failure::Unavailable, "{changed}");
            assert_eq!(*resets, None, "{changed}");
        }
    }

    #[tokio::test]
    async fn a_command_line_that_cannot_be_started_cannot_run() {
        let dir = tempfile::tempdir().unwrap();
        let mut check = check(dir.path(), "", true);
        check.command = dir.path().join("missing").display().to_string();
        let heard = check.check(Some(token_account("work"))).await;
        assert!(
            matches!(
                heard.found,
                Found::Down {
                    failure: Failure::CannotRun,
                    ..
                }
            ),
            "{heard:?}"
        );
        // One whose request prints nothing but what it says of itself never began.
        let dir = tempfile::tempdir().unwrap();
        let heard = self::check(dir.path(), "echo 'what?' >&2; exit 1", true)
            .check(Some(token_account("work")))
            .await;
        let Found::Down { failure, why, .. } = &heard.found else {
            panic!("{heard:?}");
        };
        assert_eq!(*failure, Failure::CannotRun);
        assert!(why.ends_with("what?"), "{why}");
        assert_eq!(calls(dir.path()).len(), 1);
    }
    // Codex takes its service's address from a setting and reads no variable of it, so a start where the installation
    // keeps `OPENAI_BASE_URL` for the programs is given the setting before its command, and one where it does not is
    // given none. Fails where the address does not reach the program, or one not kept does. A few milliseconds: a shell
    // script run once a case.
    #[tokio::test]
    async fn codex_is_given_the_services_address_as_its_setting_where_the_variable_is_kept() {
        for kept in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let (mut check, logins) = check_codex(dir.path(), &answering(CODEX_ANSWERED));
            check
                .engine
                .push(("OPENAI_BASE_URL".to_string(), "http://127.0.0.1:1/v1".to_string()));
            if kept {
                check.agents.env.push("OPENAI_BASE_URL".to_string());
            }
            std::fs::create_dir_all(logins.dir("plan")).unwrap();
            std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
            assert_eq!(check.check(Some(login_account("plan"))).await.found, Found::Well);
            // A login is two starts: the short request and the read of the usage.
            let calls = calls(dir.path());
            assert_eq!(calls.len(), 2, "{calls:?}");
            for call in &calls {
                let given = call.starts_with("-c openai_base_url=\"http://127.0.0.1:1/v1\" ");
                assert_eq!(given, kept, "{call}");
                assert_eq!(call.contains("openai_base_url"), kept, "{call}");
            }
        }
    }

    // Each takes a few milliseconds: a shell script run once or twice. A login not yet added is checked in its own
    // directory, made for the owner to sign in in: where it holds no sign-in, or holds a guide the program would read,
    // nothing is run and the check says why as a command line that cannot run; signed in and with no guide, the program
    // is run with its directory variable the account's directory and no key, and the account added is checked so too,
    // by its kind. Fails where the directory is not the account's, a key is given, a missing sign-in or a guide is let
    // through, or the check is run where the login cannot be.
    #[tokio::test]
    async fn a_login_is_checked_in_its_own_directory_and_not_run_where_it_has_no_sign_in_or_holds_a_guide() {
        let dir = tempfile::tempdir().unwrap();
        let (check, logins) = check_codex(dir.path(), &answering(CODEX_ANSWERED));
        let cannot = |heard: Heard| match heard.found {
            Found::Down {
                failure: Failure::CannotRun,
                why,
                ..
            } => why,
            other => panic!("expected a command line that cannot run: {other:?}"),
        };
        let lacking = cannot(check.check_login("codex", "plan".to_string()).await);
        assert!(
            lacking.starts_with("the login of the account plan cannot be run in: "),
            "{lacking}"
        );
        assert!(lacking.contains("holds no sign-in (auth.json)"), "{lacking}");
        assert!(
            logins.dir("plan").is_dir(),
            "its directory was made for the owner to sign in in"
        );
        std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
        std::fs::write(logins.dir("plan").join("AGENTS.md"), "x").unwrap();
        let guide = cannot(check.check_login("codex", "plan".to_string()).await);
        assert!(guide.contains("AGENTS.md"), "{guide}");
        assert_eq!(calls(dir.path()), Vec::<String>::new(), "nothing was run");
        std::fs::remove_file(logins.dir("plan").join("AGENTS.md")).unwrap();
        assert_eq!(check.check_login("codex", "plan".to_string()).await.found, Found::Well);
        assert_eq!(check.check(Some(login_account("plan"))).await.found, Found::Well);
        let own = format!("{}|", logins.dir("plan").display());
        assert_eq!(
            lines(dir.path(), "given"),
            [own.clone(), own.clone(), own.clone(), own],
            "each run, the short request and the read of the usage of each check, was given the account's directory and no key"
        );
        assert_eq!(calls(dir.path()).len(), 4);
        // An account whose directory is gone is a login to sign in again, and nothing is run for it.
        logins.remove("plan").unwrap();
        let gone = cannot(check.check(Some(login_account("plan"))).await);
        assert!(gone.contains("the login directory of plan is gone"), "{gone}");
        assert_eq!(calls(dir.path()).len(), 4, "nothing was run");
    }

    // A few tens of milliseconds: a shell script that waits for a file, run twice. The login directory a check runs in is
    // held while it runs, so that the account cannot be removed under it, and let go of once it ends: by the check of a
    // login not yet added (`check_login`, which the add flow makes) and by the check under an account added (`check`,
    // which the engine makes in a wait). Fails where either lets the directory go before the program has ended.
    #[tokio::test]
    async fn the_login_directory_is_held_while_the_check_runs_in_it() {
        let dir = tempfile::tempdir().unwrap();
        let (started, go) = (dir.path().join("started"), dir.path().join("go"));
        let script = format!(
            "touch '{}'\nwhile [ ! -f '{}' ]; do sleep 0.01; done\n{}",
            started.display(),
            go.display(),
            answering(CODEX_ANSWERED)
        );
        let (check, logins) = check_codex(dir.path(), &script);
        for added in [false, true] {
            let way = if added {
                "the check under an account added"
            } else {
                "the check of a login to add"
            };
            let _ = std::fs::remove_file(&started);
            let _ = std::fs::remove_file(&go);
            logins.prepare("plan").unwrap();
            std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
            let checking = if added {
                check.check(Some(login_account("plan")))
            } else {
                check.check_login("codex", "plan".to_string())
            };
            let (heard, refused) = tokio::join!(checking, async {
                while !started.exists() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                let refused = logins.remove("plan");
                std::fs::write(&go, "").unwrap();
                refused
            });
            assert_eq!(
                refused,
                Err("the login directory of plan is in use by a round".to_string()),
                "{way}"
            );
            assert_eq!(heard.found, Found::Well, "{way}");
            assert_eq!(logins.remove("plan"), Ok(()), "{way}: let go of once the check ended");
        }
    }
    /// What Codex's app-server prints for the read of the usage of an account of a login whose two windows are not full.
    const APP_ANSWER: &str = r#"{"id":0,"result":{"userAgent":"codex"}}
{"id":1,"result":{"ordinaryUsageAllowed":true,"rateLimits":{"primary":{"usedPercent":23,"windowDurationMins":300,"resetsAt":1792968400},"secondary":{"usedPercent":4,"windowDurationMins":10080,"resetsAt":1793458400}}}}"#;

    /// What it prints where the weekly window is used up and the service says nothing of whether usage is let through.
    const APP_FULL: &str = r#"{"id":0,"result":{"userAgent":"codex"}}
{"id":1,"result":{"ordinaryUsageAllowed":null,"rateLimits":{"primary":{"usedPercent":23,"windowDurationMins":300,"resetsAt":1792968400},"secondary":{"usedPercent":100,"windowDurationMins":10080,"resetsAt":1793458400}}}}"#;

    /// What Codex's stream says where the service refused the short request at the account's usage limit.
    const CODEX_LIMITED: &str = r#"{"type":"thread.started","thread_id":"t"}
{"type":"turn.started"}
{"type":"error","message":"You've hit your usage limit. Try again later."}
{"type":"turn.failed","error":{"message":"You've hit your usage limit. Try again later."}}"#;

    /// A script that plays Codex's command line: this for `exec`, the short request, and that for `app-server`, the
    /// read of the usage.
    fn codex_script(exec: &str, app_server: &str) -> String {
        format!("case \"$1\" in\napp-server)\n{app_server}\n;;\n*)\n{exec}\n;;\nesac")
    }

    /// The check of Codex's command line, played by this script, under a login of the name `plan` that is signed in.
    fn check_plan(dir: &std::path::Path, script: &str) -> Check {
        let (check, logins) = check_codex(dir, script);
        logins.prepare("plan").unwrap();
        std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
        check
    }

    // A check under a login of a program that reads usage by a start of its own makes that start beside the short
    // request, and says the windows it read, each with its share and its reset in milliseconds, the weekly one as the
    // one a quota lapses at. Fails where the read is not made, the windows are not those it printed, seconds are taken for
    // milliseconds, or the start is not the program's own. A few milliseconds: a shell script run twice.
    #[tokio::test]
    async fn a_check_under_a_login_reads_its_usage_by_the_programs_own_start_beside_the_short_request() {
        let dir = tempfile::tempdir().unwrap();
        let script = codex_script(&answering(CODEX_ANSWERED), &answering(APP_ANSWER));
        let check = check_plan(dir.path(), &script);
        let heard = check.check(Some(login_account("plan"))).await;
        assert_eq!(heard.found, Found::Well);
        assert_eq!(heard.not_read, None);
        let window = |name: &str, used: f64, resets: u64, lapses: bool| Window {
            name: name.to_string(),
            utilization: Some(used),
            resets: Some(Time(resets)),
            allowed: true,
            // The windows of the script's answer are of 300 and 10080 minutes.
            length: Some(if lapses { 604_800_000 } else { 18_000_000 }),
            lapses,
            refused: false,
        };
        assert_eq!(
            heard.usage,
            Some(Said::Windows(vec![
                window("five_hour", 0.23, 1_792_968_400_000, false),
                window("seven_day", 0.04, 1_793_458_400_000, true),
            ]))
        );
        let mut made = calls(dir.path());
        made.sort();
        assert_eq!(made.len(), 2, "{made:?}");
        assert_eq!(made[0], "app-server");
        assert!(made[1].starts_with("exec "), "{made:?}");
    }

    // A check under an account of an API key, which has no usage windows, makes no read: only the short request is run.
    // Fails where the program is started a second time for an account whose usage it cannot read.
    #[tokio::test]
    async fn a_check_under_a_token_makes_no_read_of_usage_where_the_program_has_none_to_read() {
        let dir = tempfile::tempdir().unwrap();
        let script = codex_script(&answering(CODEX_ANSWERED), &answering(APP_ANSWER));
        let (check, _) = check_codex(dir.path(), &script);
        let heard = check.check_token("codex", Token::new("sk-proj-key".to_string())).await;
        assert_eq!(heard.found, Found::Well);
        assert_eq!((heard.usage, heard.not_read), (None, None));
        let made = calls(dir.path());
        assert_eq!(made.len(), 1, "{made:?}");
        assert!(made[0].starts_with("exec "), "{made:?}");
    }

    // The usage of an account of a login is read by the program's own start alone, with no short request: the windows it
    // printed, each with its share, its reset and the length of its cycle, and the program run once, as `app-server`; why
    // it could not be read where it printed no answer; and none where the program has no such read, with no program run.
    // Fails where the short request is made as well, a window or its length is wrong, a read that failed is taken for none,
    // or a program with no read is started. A few milliseconds: a shell script run once.
    #[tokio::test]
    async fn the_usage_of_a_login_is_read_by_the_programs_own_start_alone_and_a_program_with_no_such_read_is_started_not_at_all()
     {
        let dir = tempfile::tempdir().unwrap();
        let plan = check_plan(
            dir.path(),
            &codex_script(&answering(CODEX_ANSWERED), &answering(APP_ANSWER)),
        );
        let read = plan.read_usage(login_account("plan")).await;
        let window = |name: &str, used: f64, resets: u64, lapses: bool, length: u64| Window {
            name: name.to_string(),
            utilization: Some(used),
            resets: Some(Time(resets)),
            allowed: true,
            length: Some(length),
            lapses,
            refused: false,
        };
        assert_eq!(
            read,
            Some(Ok(Said::Windows(vec![
                window("five_hour", 0.23, 1_792_968_400_000, false, 18_000_000),
                window("seven_day", 0.04, 1_793_458_400_000, true, 604_800_000),
            ])))
        );
        assert_eq!(calls(dir.path()), ["app-server"], "no short request is made");
        let failing = tempfile::tempdir().unwrap();
        let app = "echo 'error: unrecognized subcommand app-server' >&2\nexit 2";
        let plan = check_plan(failing.path(), &codex_script(&answering(CODEX_ANSWERED), app));
        let Some(Err(why)) = plan.read_usage(login_account("plan")).await else {
            panic!("a read that failed says why");
        };
        assert!(why.contains("unrecognized subcommand"), "{why}");
        let claude = tempfile::tempdir().unwrap();
        let work = check(claude.path(), &answering(ANSWERED), true);
        assert_eq!(work.read_usage(token_account("work")).await, None);
        assert_eq!(calls(claude.path()), Vec::<String>::new(), "no program is started");
    }

    // The read is made beside the short request and not after it: each of two scripts waits for the other to have begun,
    // so that a check that made them one after the other would wait for ever. Fails (after twenty seconds) where they
    // are made one after the other.
    #[tokio::test]
    async fn the_read_of_the_usage_is_made_beside_the_short_request_and_not_after_it() {
        let dir = tempfile::tempdir().unwrap();
        let waits = |mine: &str, other: &str, said: &str| {
            format!(
                "touch '{}'\nwhile [ ! -f '{}' ]; do sleep 0.01; done\n{}",
                dir.path().join(mine).display(),
                dir.path().join(other).display(),
                answering(said)
            )
        };
        let script = codex_script(
            &waits("exec_began", "app_began", CODEX_ANSWERED),
            &waits("app_began", "exec_began", APP_ANSWER),
        );
        let check = check_plan(dir.path(), &script);
        let heard = tokio::time::timeout(Duration::from_secs(20), check.check(Some(login_account("plan"))))
            .await
            .expect("the two starts were made together");
        assert_eq!(heard.found, Found::Well);
        assert!(matches!(heard.usage, Some(Said::Windows(_))), "{heard:?}");
    }

    // Where the short request met the usage limit and the read names a window the service refuses, the check says the
    // windows, with the weekly window's reset, which the program's words of the failure do not give. Fails where the
    // windows are dropped for a limit with no reset, or the failure is lost.
    #[tokio::test]
    async fn a_usage_limit_the_short_request_met_is_said_with_the_windows_read_where_one_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let exec = format!("{}\nexit 1", answering(CODEX_LIMITED));
        let check = check_plan(dir.path(), &codex_script(&exec, &answering(APP_FULL)));
        let heard = check.check(Some(login_account("plan"))).await;
        assert!(
            matches!(
                &heard.found,
                Found::Down {
                    failure: Failure::UsageLimit,
                    ..
                }
            ),
            "{heard:?}"
        );
        let Some(Said::Windows(windows)) = &heard.usage else {
            panic!("{heard:?}");
        };
        let full: Vec<(&str, bool, Option<Time>)> =
            windows.iter().map(|w| (w.name.as_str(), w.refused, w.resets)).collect();
        assert_eq!(
            full,
            [
                ("five_hour", false, Some(Time(1_792_968_400_000))),
                ("seven_day", true, Some(Time(1_793_458_400_000)))
            ]
        );
        assert_eq!(heard.not_read, None);
    }

    // A refusal that the windows do not explain keeps both the refusal and the measurements.
    #[tokio::test]
    async fn a_usage_limit_the_windows_read_do_not_show_is_kept_with_them() {
        let dir = tempfile::tempdir().unwrap();
        let exec = format!("{}\nexit 1", answering(CODEX_LIMITED));
        let check = check_plan(dir.path(), &codex_script(&exec, &answering(APP_ANSWER)));
        let heard = check.check(Some(login_account("plan"))).await;
        assert!(
            matches!(
                &heard.found,
                Found::Down {
                    failure: Failure::UsageLimit,
                    ..
                }
            ),
            "{heard:?}"
        );
        let Some(Said::WindowsAndLimit { windows, resets: None }) = &heard.usage else {
            panic!("{heard:?}")
        };
        let observations = heard.observations.as_ref().expect("the timed measurement");
        assert_eq!(windows.len(), 2);
        assert_eq!(observations.len(), 2);
        assert!(observations.iter().any(|(_, said)| said.windows() == windows));
        assert!(
            observations
                .iter()
                .any(|(_, said)| *said == Said::Limit { resets: None })
        );
    }

    // What the program says of a time is held to the time now: an answer whose reset is in another unit than the one it
    // is read in gives no window and says why, and where the clock cannot be read nothing is taken for read; the check's
    // own finding stands in both. Fails where a reset of the wrong unit is shown as a time, or where the read goes on
    // with no time to hold it to.
    #[tokio::test]
    async fn a_reset_of_the_wrong_unit_and_a_clock_that_cannot_be_read_give_no_usage_and_say_why() {
        let dir = tempfile::tempdir().unwrap();
        let in_milliseconds = APP_ANSWER.replace("1792968400", "1792968400000");
        let check = check_plan(
            dir.path(),
            &codex_script(&answering(CODEX_ANSWERED), &answering(&in_milliseconds)),
        );
        let heard = check.check(Some(login_account("plan"))).await;
        assert_eq!((heard.found, heard.usage), (Found::Well, None));
        assert!(heard.not_read.is_some_and(|why| why.contains("resetsAt")));
        let dir = tempfile::tempdir().unwrap();
        let mut check = check_plan(
            dir.path(),
            &codex_script(&answering(CODEX_ANSWERED), &answering(APP_ANSWER)),
        );
        check.clock = Arc::new(Broken);
        let heard = check.check(Some(login_account("plan"))).await;
        assert_eq!((heard.found, heard.usage), (Found::Well, None));
        assert!(
            heard
                .not_read
                .is_some_and(|why| why.contains("the clock cannot be read"))
        );
    }

    // A read that cannot be made or read says why, with what the program said, and the check's own finding stands. Fails
    // where the check fails for it, or says nothing of it.
    #[tokio::test]
    async fn a_read_of_the_usage_that_fails_says_why_and_the_check_stands() {
        let dir = tempfile::tempdir().unwrap();
        let app = "echo 'error: unrecognized subcommand app-server' >&2\nexit 2";
        let check = check_plan(dir.path(), &codex_script(&answering(CODEX_ANSWERED), app));
        let heard = check.check(Some(login_account("plan"))).await;
        assert_eq!(heard.found, Found::Well);
        assert_eq!(heard.usage, None);
        let why = heard.not_read.expect("the read failed");
        assert!(why.contains("no answer"), "{why}");
        assert!(why.contains("unrecognized subcommand"), "{why}");
    }
}
