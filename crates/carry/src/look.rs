//! What the check of the settings reads of the outside, with the build that would carry the works out, before it is
//! installed: of each project on GitHub that is not held, the reads the engine makes of GitHub, which no test with a
//! stand-in for GitHub has made with this build; how many requests the engine's GitHub App may still make; and whether
//! the agents' program starts and its service answers under an account, the check the engine takes of the outside, with
//! what the service says of the account's usage. Nothing is written: not to a project, not to GitHub, and not to the
//! data directory, whose installation id and the agents' program's directory (and the login directory of the account,
//! where its credential is one) are read, the program run in a temporary data directory of its own that holds a copy of
//! them. What reaches the outside of the agents' program, the
//! keychain that keeps the tokens and the look at the network, is given to the look ([`Under`]), so that a test gives
//! its own.
//!
//! The one thing here that is not a read is what the engine does before each read as well: the App gets a token of its
//! installation, and the agents' service answers one short request, which a little of the account's usage pays for.

use std::path::Path;
use std::sync::Arc;

use driver::Found;
use service::{Clock, Heard, Network, Outside, SystemClock, Tokens};
use uuid::Uuid;
use work::Time;

use crate::host::github::{Looked as Read, Machines, look_together};
use crate::settings::Settings;
use crate::{Registry, outside, projects, session};

/// What the look found: what it read, each in a line, and what it could not, each in a line with why.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Looked {
    pub found: Vec<String>,
    pub faults: Vec<String>,
}

impl Looked {
    /// What was read, said with where it was read, as what was found or as a fault by what it came to.
    fn said(&mut self, at: &str, read: Read) {
        match read.said {
            Ok(said) => self.found.push(format!("{at}: {}: {said}", read.what)),
            Err(why) => self.faults.push(format!("{at}: {}: {why}", read.what)),
        }
    }

    fn join(&mut self, other: Looked) {
        self.found.extend(other.found);
        self.faults.extend(other.faults);
    }
}

/// What a look reads against: the settings and what they name, the data directory, and when it is.
struct Against<'a> {
    settings: &'a Settings,
    programs: &'a Registry,
    data: &'a Path,
    beside: &'a flow::agents::Agents,
    /// The installation's id, where the data directory holds one.
    installation: Option<Uuid>,
    /// A directory that is there, for what the reads must keep.
    temp: &'a Path,
    /// What keeps the tokens of the accounts, where it is not the login keychain.
    tokens: Option<&'a Arc<dyn Tokens>>,
    /// The look at the network to the agents' service, where it is not the real one.
    network: Option<&'a Arc<dyn Network>>,
    now: Time,
}

/// The account the agents' program is asked under.
pub enum Account {
    /// This one, with what its credential is: the owner named it, or the store says it is in use.
    Named(service::Account),
    /// None is in use, which the check of the agents' program says, and it makes no request.
    NoneInUse,
    /// The accounts could not be read, which is said where they were read, with how to name one: nothing is asked of
    /// the agents' service.
    Unreadable,
}

/// What the look is made under: the account the agents' program is asked under; a directory that is there, in which
/// what the reads must keep is made, and which is the caller's to remove; and what reaches the outside of the agents'
/// program, which is the real one where it is not given: the login keychain, which keeps the tokens under the
/// installation's id, and the look at the network to the service's host.
pub struct Under<'a> {
    pub account: Account,
    pub temp: &'a Path,
    pub tokens: Option<Arc<dyn Tokens>>,
    pub network: Option<Arc<dyn Network>>,
}

/// What the engine reads of the outside, read once, as the settings and the declarations say, under `under`.
pub async fn look(
    settings: &Settings,
    programs: &Registry,
    data: &Path,
    beside: &flow::agents::Agents,
    flows: &[flow::Compiled],
    under: Under<'_>,
) -> Looked {
    let mut looked = Looked::default();
    let installation = match session::installation_made(data) {
        Ok(installation) => installation,
        Err(why) => {
            looked.faults.push(why);
            None
        }
    };
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let now = match clock.now() {
        Ok(now) => now,
        Err(why) => {
            looked.faults.push(format!("the clock cannot be read: {why}"));
            return looked;
        }
    };
    let against = Against {
        settings,
        programs,
        data,
        beside,
        installation,
        temp: under.temp,
        tokens: under.tokens.as_ref(),
        network: under.network.as_ref(),
        now,
    };
    let (github, agents) = tokio::join!(
        on_github(&against, flows, clock),
        of_the_agents(&against, under.account)
    );
    looked.join(github);
    looked.join(agents);
    looked
}

/// What is read of GitHub for each project that is on it and not held. The projects' reads are made together, and the
/// App's requests, which they all share, are said once.
async fn on_github(against: &Against<'_>, flows: &[flow::Compiled], clock: Arc<dyn Clock>) -> Looked {
    let Against {
        settings,
        programs,
        data,
        beside,
        installation,
        temp,
        now,
        ..
    } = *against;
    let mut looked = Looked::default();
    let data = match std::path::absolute(data) {
        Ok(data) => data,
        Err(e) => {
            looked.faults.push(format!("{}: {e}", data.display()));
            return looked;
        }
    };
    let gh_dir = temp.join("gh");
    let machines = Arc::new(Machines::new(clock.clone()).engine_only(settings.machines.engine_only.clone()));
    // What is wrong with the declarations is said by the settings' own check, and a held project's, with it.
    let (declared, _) = projects::declared(settings, programs, beside, flows);
    // Where there is an App, it is the one every project is read as, so that its installation's token is got once, as
    // the engine does.
    let made = crate::shared_app(&mut None, settings.github_app.as_ref(), &clock);
    // default: that the settings name no App, or that its key cannot be read, is said once by the settings' own check,
    // and no project on GitHub can be read for it.
    let app = made.ok().flatten();
    let mut hosts = Vec::new();
    for (name, declared) in declared {
        // default: a project held for its declaration is said by the settings' own check, and none of it is read.
        let Ok(declared) = declared else { continue };
        let at = format!("projects.{name}");
        let Some(github) = declared.settings.github.clone() else {
            looked.found.push(format!(
                "{at}: its host is its own repository, so nothing of it is read outside this machine"
            ));
            continue;
        };
        // default: the settings' own check says why there is no App to read as, once and not for each project.
        let Some(app) = app.clone() else { continue };
        // default: a data directory with no installation id has started no round, so no run was made by one for a
        // value to find, and the id only names the space that search is made in, which these reads make none in.
        let id = installation.unwrap_or_else(Uuid::nil);
        let ids = (id, machines.clone());
        let project = (&declared.settings, &declared.declaration, &declared.beside);
        match crate::github_host(
            &name,
            (&github, Some(app)),
            project,
            &beside.acts.check,
            (&data, &gh_dir),
            ids,
        ) {
            Ok(host) => hosts.push((at, host)),
            Err(why) => looked.faults.push(why),
        }
    }
    let (reads, rate) = look_together(hosts.iter().map(|(_, host)| host), now).await;
    for ((at, _), reads) in hosts.iter().zip(reads) {
        for read in reads {
            looked.said(at, read);
        }
    }
    if let Some(rate) = rate {
        looked.said("github", rate);
    }
    looked
}

/// What the agents' program says of the outside under the account: that it starts, that the network reaches its
/// service and that the service answers a short request, or which of them does not, and what the service says of the
/// account's usage. The program is the one the account was added for; where no account is in use, none is known and
/// nothing is run.
async fn of_the_agents(against: &Against<'_>, account: Account) -> Looked {
    let Against {
        settings,
        programs,
        data,
        beside,
        installation,
        temp,
        tokens,
        network,
        now,
    } = *against;
    let mut looked = Looked::default();
    let which = match &account {
        Account::Named(named) => named.program.as_str(),
        Account::NoneInUse => {
            looked
                .faults
                .push(format!("agents: under no account: {}", beside.cost.check.no_account));
            return looked;
        }
        // The accounts were not read, which was said where it was tried, with how to name one: no request is made.
        Account::Unreadable => return looked,
    };
    let (Some(program), true) = (
        programs.get(which).cloned(),
        settings.agents.programs.contains_key(which),
    ) else {
        // That of an account is said here, as nothing else says it.
        if let Account::Named(named) = &account {
            looked.faults.push(format!(
                "agents: the account {} was added for the program {which}, which the settings give no table of or \
                 this program does not register, so nothing is asked of its service",
                named.name
            ));
        }
        return looked;
    };
    // The program is run in a data directory of the check's own, in the temporary directory: its directory of settings
    // is a copy of the data directory's files there, and so is the login directory of the account where its credential
    // is one, so that what the program writes is not written in the data directory, and its home is empty.
    let shown = temp.join("data");
    let profile = crate::account::profile(&shown);
    match copy_files(&crate::account::profile(data), &profile) {
        Ok(0) => {}
        Ok(n) => looked.found.push(format!(
            "agents: the program ran with its directory of settings as it is in the data directory, {n} files of it"
        )),
        Err(why) => {
            looked.faults.push(format!(
                "agents: the program's directory of settings cannot be copied: {why}"
            ));
            return looked;
        }
    }
    if let Account::Named(named) = &account
        && named.kind == store::AccountKind::Login
    {
        let (from, to) = (
            data.join(crate::account::LOGINS).join(&named.name),
            shown.join(crate::account::LOGINS).join(&named.name),
        );
        // The name is a part of a path here, and the directory of a name that goes elsewhere is none of the data
        // directory's.
        if let Some(why) = driver::accounts::name_fault(&named.name) {
            looked.faults.push(format!("agents: the account {}: {why}", named.name));
            return looked;
        }
        // A login directory that is not there is not made in the copy: it is gone, as the program is told.
        if from.is_dir() {
            match copy_files(&from, &to) {
                Ok(n) => looked.found.push(format!(
                    "agents: the program ran in the login directory of the account {} as it is in the data directory, \
                     {n} files of it",
                    named.name
                )),
                Err(why) => {
                    looked.faults.push(format!(
                        "agents: the login directory of the account {} cannot be copied: {why}",
                        named.name
                    ));
                    return looked;
                }
            }
        }
    }
    // What keeps the credentials of the accounts: the one given, or the login keychain under the installation's id,
    // which is read and never made, so that a data directory that holds none has no account's token to give, with the
    // login directories in the check's own data directory.
    let tokens: Arc<dyn Tokens> = match tokens {
        Some(tokens) => tokens.clone(),
        None => {
            let Some(installation) = installation else {
                looked.faults.push(format!(
                    "agents: the data directory holds no installation id, {}, so no account's token is kept for this \
                     installation and nothing is asked of the agents' service",
                    session::INSTALLATION
                ));
                return looked;
            };
            crate::login_keychain(&installation, &shown, &crate::named_programs(settings, programs))
        }
    };
    if let Err(e) = std::fs::create_dir_all(crate::account::home(&shown)) {
        looked
            .faults
            .push(format!("agents: the program's home cannot be made: {e}"));
        return looked;
    }
    let check = match outside::Check::of(settings, beside, tokens, &shown, program) {
        Ok(check) => match network {
            Some(network) => check.reaching(network.clone()),
            None => check,
        },
        Err(why) => {
            looked.faults.push(format!("agents: {why}"));
            return looked;
        }
    };
    let (account, under) = match account {
        Account::Named(account) => {
            let under = format!("the account {}", account.name);
            (Some(account), under)
        }
        Account::NoneInUse | Account::Unreadable => return looked,
    };
    let heard = check.check(account).await;
    looked.join(heard_said(heard, &under, now));
    looked
}

/// What the check of the outside heard, said: that the program started and its service answered, or what is down; and
/// what the service said of the account's usage, each window with how much of it is used and when it resets.
fn heard_said(heard: Heard, under: &str, now: Time) -> Looked {
    let mut looked = Looked::default();
    match heard.found {
        Found::Well => looked.found.push(format!(
            "agents: the program started under {under}, the network reached its service and the service answered a \
             short request"
        )),
        Found::Down { why, resets, .. } => {
            let resets = match resets {
                Some(resets) => format!(" (its limit resets in {})", minutes(resets, now)),
                None => String::new(),
            };
            looked.faults.push(format!("agents: under {under}: {why}{resets}"));
        }
    }
    if let Some(said) = heard.usage {
        for window in said.windows() {
            let used = window.utilization.map(|share| format!("{:.0}% used", share * 100.0));
            let resets = window
                .resets
                .map(|resets| format!("resets in {}", minutes(resets, now)));
            let warned = (!window.allowed).then(|| "the service warns of its limit".to_string());
            let said: Vec<String> = [used, resets, warned].into_iter().flatten().collect();
            looked.found.push(format!(
                "agents: under {under}: the usage window {}: {}",
                window.name,
                said.join(", ")
            ));
        }
        if let Some(resets) = said.refusal() {
            let resets = match resets {
                Some(resets) => format!(", which resets in {}", minutes(resets, now)),
                None => String::new(),
            };
            looked
                .faults
                .push(format!("agents: under {under}: the account is at its limit{resets}"));
        }
    }
    if let Some(why) = heard.not_read {
        looked.faults.push(format!(
            "agents: under {under}: the usage of the account could not be read: {why}"
        ));
    }
    looked
}

/// How long from `now` to a time, in minutes, as the words say it.
fn minutes(at: Time, now: Time) -> String {
    match at.0.saturating_sub(now.0).div_ceil(60_000) {
        1 => "1 minute".to_string(),
        n => format!("{n} minutes"),
    }
}

/// Copies the files directly in `from`, not what is in its directories, into `to`, which is made; how many were copied.
/// A directory that is not there holds none.
fn copy_files(from: &Path, to: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let entries = match std::fs::read_dir(from) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e.to_string()),
    };
    let mut copied = 0;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_type().map_err(|e| e.to_string())?.is_file() {
            std::fs::copy(entry.path(), to.join(entry.file_name()))
                .map_err(|e| format!("{}: {e}", entry.file_name().to_string_lossy()))?;
            copied += 1;
        }
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use decide::run::Failure;
    use driver::{Said, Window};

    use super::*;

    const NOW: Time = Time(1_795_000_000_000);

    // What the check of the outside heard is said as what it is: well, with each window of usage and when it resets; or
    // down, with the words of what is, and a limit that is reached with when it resets. Fails where a window is left
    // out, where a limit is said as well, or where a fault is said as found.
    #[test]
    fn what_the_check_of_the_outside_heard_is_said_as_found_or_as_a_fault() {
        let week = Window {
            name: "seven_day".to_string(),
            utilization: Some(0.04),
            resets: Some(Time(NOW.0 + 7_200_000)),
            allowed: true,
            length: None,
            lapses: true,
            refused: false,
        };
        let warned = Window {
            name: "five_hour".to_string(),
            utilization: Some(0.9),
            resets: None,
            allowed: false,
            length: None,
            lapses: false,
            refused: false,
        };
        let well = Heard {
            observations: None,
            found: Found::Well,
            usage: Some(Said::Windows(vec![week, warned])),
            not_read: None,
        };
        let said = heard_said(well, "the account work", NOW);
        assert_eq!(said.faults, Vec::<String>::new());
        assert_eq!(
            said.found,
            [
                "agents: the program started under the account work, the network reached its service and the service \
                 answered a short request",
                "agents: under the account work: the usage window seven_day: 4% used, resets in 120 minutes",
                "agents: under the account work: the usage window five_hour: 90% used, the service warns of its limit",
            ]
        );
        let down = Heard {
            observations: None,
            found: Found::Down {
                failure: Failure::Offline,
                why: "The network does not reach the agents' service.".to_string(),
                resets: None,
            },
            usage: None,
            not_read: None,
        };
        let said = heard_said(down, "no account", NOW);
        assert_eq!(said.found, Vec::<String>::new());
        assert_eq!(
            said.faults,
            ["agents: under no account: The network does not reach the agents' service."]
        );
        let limited = Heard {
            observations: None,
            found: Found::Down {
                failure: Failure::UsageLimit,
                why: "You've hit your weekly limit".to_string(),
                resets: Some(Time(NOW.0 + 60_000)),
            },
            usage: Some(Said::Limit {
                resets: Some(Time(NOW.0 + 60_000)),
            }),
            not_read: None,
        };
        let said = heard_said(limited, "the account work", NOW);
        assert_eq!(said.found, Vec::<String>::new());
        assert_eq!(
            said.faults,
            [
                "agents: under the account work: You've hit your weekly limit (its limit resets in 1 minute)",
                "agents: under the account work: the account is at its limit, which resets in 1 minute",
            ]
        );
        let unreadable = Heard {
            observations: None,
            found: Found::Well,
            usage: None,
            not_read: Some("the app-server gave no answer".to_string()),
        };
        let said = heard_said(unreadable, "the account plan", NOW);
        assert_eq!(
            said.faults,
            [
                "agents: under the account plan: the usage of the account could not be read: the app-server gave no answer"
            ]
        );
    }

    // With no account in use the agents' check says so, and nothing is run: no program is known, so none is started and
    // the data directory is left as it was. Fails where something is made or changed in the data directory, where a
    // program is started or its directory copied, or where a look with no account is said as found.
    #[tokio::test]
    async fn with_no_account_in_use_the_agents_check_says_so_and_the_data_directory_is_left_as_it_was() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = dir.path().join("data");
        let profile = crate::account::profile(&data);
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(profile.join("settings.json"), "{}").unwrap();
        std::fs::write(
            data.join(session::INSTALLATION),
            "6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43\n",
        )
        .unwrap();
        let programs = Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program");
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        let beside = repo_flows::beside();
        let listing = |dir: &Path| -> Vec<(String, u64)> {
            let mut files: Vec<(String, u64)> = walk(dir);
            files.sort();
            files
        };
        let before = listing(&data);
        let temp = tempfile::tempdir().expect("a directory");
        let under = Under {
            account: Account::NoneInUse,
            temp: temp.path(),
            tokens: None,
            network: None,
        };
        let looked = look(&settings, &programs, &data, &beside, &[], under).await;
        assert_eq!(listing(&data), before, "the look changed the data directory");
        assert_eq!(looked.faults.len(), 1, "{:?}", looked.faults);
        assert!(
            looked.faults[0].starts_with("agents: under no account: "),
            "{:?}",
            looked.faults
        );
        assert!(looked.found.is_empty(), "{:?}", looked.found);
        assert!(
            !temp.path().join("data").exists(),
            "no copy of the program's directory is made where no program is run"
        );
    }

    // An account in a data directory that holds no installation id has nothing asked of its service, and the check says
    // why: no token is kept for an installation that has no id, so the account's could not be given. Nothing is made in
    // the data directory. Fails where the check goes on, says nothing, or makes something in the data directory.
    #[tokio::test]
    async fn an_account_in_a_data_directory_with_no_installation_id_has_nothing_asked_of_its_service() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = dir.path().join("data");
        std::fs::create_dir_all(crate::account::profile(&data)).unwrap();
        let programs = Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program");
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        let beside = repo_flows::beside();
        let listing = |dir: &Path| -> Vec<(String, u64)> {
            let mut files = walk(dir);
            files.sort();
            files
        };
        let before = listing(&data);
        let temp = tempfile::tempdir().expect("a directory");
        let under = Under {
            account: Account::Named(token_account("work")),
            temp: temp.path(),
            tokens: None,
            network: None,
        };
        let looked = look(&settings, &programs, &data, &beside, &[], under).await;
        assert_eq!(listing(&data), before, "the look changed the data directory");
        assert_eq!(looked.faults.len(), 1, "{:?}", looked.faults);
        assert!(
            looked.faults[0].starts_with("agents: the data directory holds no installation id"),
            "{:?}",
            looked.faults
        );
        assert!(
            looked.found.iter().all(|line| !line.contains("answered")),
            "{:?}",
            looked.found
        );
    }

    /// The account of this name, whose credential is a token.
    fn token_account(name: &str) -> service::Account {
        service::Account {
            addition: None,
            name: name.to_string(),
            kind: store::AccountKind::Token,
            program: "claude".to_string(),
        }
    }

    /// A network that is reached.
    struct Reached;

    impl Network for Reached {
        fn reached(&self) -> bool {
            true
        }
    }

    /// What the agents' program answers to the short request: the week's window as it is told, and a result.
    const ANSWERED: &str = r#"{"type":"system","subtype":"init","claude_code_version":"2.1.323"}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"seven_day":{"utilization":0.04,"resetsAt":1795399200,"status":"allowed"}}}}
{"type":"assistant","parent_tool_use_id":null,"message":{"id":"m1","model":"claude-haiku-5-5","content":[{"type":"text","text":"ok"}],"usage":{"input_tokens":12,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":2}}}
{"type":"result","subtype":"success","is_error":false,"result":"ok","total_cost_usd":0.0001,"usage":{"input_tokens":12,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":2}}"#;

    /// The settings of the sample whose agents' program is this command, a data directory in `dir` that holds a copy of the
    /// program's settings, and the tokens of an account `work`.
    fn installed(dir: &Path, command: &Path) -> (Settings, Registry, std::path::PathBuf, Arc<dyn Tokens>) {
        let data = dir.join("data");
        let profile = crate::account::profile(&data);
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(profile.join("settings.json"), "{}").unwrap();
        let programs = Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program");
        let mut settings = Settings::read(include_str!("../install.sample.toml"), &programs).expect("the sample reads");
        settings.agents.programs.get_mut("claude").expect("its table").command = command.display().to_string();
        let kept = service::KeptTokens::new();
        kept.keep("work", &service::Token::new("sk-ant-oat01-secret".to_string()))
            .unwrap();
        (settings, programs, data, Arc::new(kept))
    }

    /// A shell script that is the agents' program: it writes the directory it was given for its settings into `seen`, a
    /// file there, and answers the short request with this stream.
    fn program(dir: &Path, stream: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let command = dir.join("claude");
        let body = format!(
            "#!/bin/sh\necho \"$CLAUDE_CONFIG_DIR\" >> '{seen}'\ntouch \"$CLAUDE_CONFIG_DIR/written\"\ncat <<'STREAM'\n{stream}\nSTREAM\n",
            seen = dir.join("seen").display()
        );
        std::fs::write(&command, body).unwrap();
        std::fs::set_permissions(&command, std::fs::Permissions::from_mode(0o755)).unwrap();
        command
    }

    async fn looked_under(
        (settings, programs, data, tokens): (Settings, Registry, std::path::PathBuf, Arc<dyn Tokens>),
        account: Account,
        temp: &Path,
    ) -> Looked {
        let beside = repo_flows::beside();
        let under = Under {
            account,
            temp,
            tokens: Some(tokens),
            network: Some(Arc::new(Reached)),
        };
        look(&settings, &programs, &data, &beside, &[], under).await
    }

    // The agents' program is run in the check's own data directory, whose directory of settings is a copy: what the program
    // writes there stays there, and the data directory is as it was. The look says that the program started and the service
    // answered under the account, and what the service said of the week. Fails where the program is given the data
    // directory's own directory, where the copy is not made, or where the usage is left out.
    #[tokio::test]
    async fn the_program_runs_in_a_copy_of_its_directory_and_the_look_says_it_answered_with_the_usage() {
        let dir = tempfile::tempdir().expect("a directory");
        let command = program(dir.path(), ANSWERED);
        let installed = installed(dir.path(), &command);
        let data = installed.2.clone();
        let before = walk(&data);
        let temp = tempfile::tempdir().expect("a directory");
        let looked = looked_under(installed, Account::Named(token_account("work")), temp.path()).await;
        assert_eq!(looked.faults, Vec::<String>::new());
        assert!(
            looked
                .found
                .iter()
                .any(|line| line.contains("the program started under the account work")),
            "{:?}",
            looked.found
        );
        assert!(
            looked
                .found
                .iter()
                .any(|line| line.contains("the usage window seven_day: 4% used")),
            "{:?}",
            looked.found
        );
        let seen = std::fs::read_to_string(dir.path().join("seen")).unwrap();
        assert_eq!(
            Path::new(seen.trim()),
            crate::account::profile(&temp.path().join("data"))
        );
        assert!(
            crate::account::profile(&temp.path().join("data"))
                .join("written")
                .exists()
        );
        assert!(
            crate::account::profile(&temp.path().join("data"))
                .join("settings.json")
                .exists()
        );
        assert_eq!(walk(&data), before, "the program wrote in the data directory");
    }

    // A program that cannot be started, and an account whose token is not kept, are each a fault said with the account and
    // the words of what is wrong, and no request is made for the second. Fails where either is passed for well.
    #[tokio::test]
    async fn a_program_that_cannot_start_and_a_token_that_is_not_kept_are_faults_under_the_account() {
        let dir = tempfile::tempdir().expect("a directory");
        let command = dir.path().join("none");
        let temp = tempfile::tempdir().expect("a directory");
        let looked = looked_under(
            installed(dir.path(), &command),
            Account::Named(token_account("work")),
            temp.path(),
        )
        .await;
        assert_eq!(looked.faults.len(), 1, "{:?}", looked.faults);
        assert!(
            looked.faults[0].starts_with("agents: under the account work: "),
            "{:?}",
            looked.faults
        );
        assert!(
            !looked.found.iter().any(|line| line.contains("started")),
            "{:?}",
            looked.found
        );
        let running = program(dir.path(), ANSWERED);
        let (settings, programs, data, _) = installed(dir.path(), &running);
        let empty: Arc<dyn Tokens> = Arc::new(service::KeptTokens::new());
        let temp = tempfile::tempdir().expect("a directory");
        let looked = looked_under(
            (settings, programs, data, empty),
            Account::Named(token_account("work")),
            temp.path(),
        )
        .await;
        assert_eq!(looked.faults.len(), 1, "{:?}", looked.faults);
        assert!(
            looked.faults[0].starts_with("agents: under the account work: "),
            "{:?}",
            looked.faults
        );
        assert!(!dir.path().join("seen").exists(), "the program was run without a token");
    }

    // An account named for a path, which a look under a login would copy the directory of, is a fault that names the
    // account, and the program is not run and nothing of the data directory is copied. A few milliseconds. Fails where a
    // name that goes elsewhere is put in a path, or the program is run.
    #[tokio::test]
    async fn a_login_whose_name_is_no_account_name_is_a_fault_and_nothing_is_copied_or_run() {
        let dir = tempfile::tempdir().expect("a directory");
        let command = program(dir.path(), ANSWERED);
        let installed = installed(dir.path(), &command);
        let data = installed.2.clone();
        let before = walk(&data);
        let temp = tempfile::tempdir().expect("a directory");
        let login = service::Account {
            addition: None,
            name: "../outside".to_string(),
            kind: store::AccountKind::Login,
            program: "claude".to_string(),
        };
        let looked = looked_under(installed, Account::Named(login), temp.path()).await;
        assert_eq!(looked.faults.len(), 1, "{:?}", looked.faults);
        assert!(
            looked.faults[0].starts_with("agents: the account ../outside: ")
                && looked.faults[0].contains("is no account's name"),
            "{:?}",
            looked.faults
        );
        assert!(!dir.path().join("seen").exists(), "the program was run");
        assert_eq!(walk(&data), before);
    }

    // A few milliseconds: nothing is run. An account added for a program that the settings give no table of, or that
    // this program does not register, is one fault, said with the account and the program, and nothing is asked of the
    // program the settings run under an account that is not its own. Fails where that program is run under the account
    // or the look says nothing.
    #[tokio::test]
    async fn an_account_of_a_program_with_no_table_is_a_fault_and_the_program_the_settings_run_is_not_run() {
        let dir = tempfile::tempdir().expect("a directory");
        let command = program(dir.path(), ANSWERED);
        let installed = installed(dir.path(), &command);
        let temp = tempfile::tempdir().expect("a directory");
        let account = service::Account {
            addition: None,
            name: "work".to_string(),
            kind: store::AccountKind::Token,
            program: "codex".to_string(),
        };
        let looked = looked_under(installed, Account::Named(account), temp.path()).await;
        assert_eq!(looked.faults.len(), 1, "{:?}", looked.faults);
        assert!(
            looked.faults[0].starts_with("agents: the account work was added for the program codex"),
            "{:?}",
            looked.faults
        );
        assert!(
            !dir.path().join("seen").exists(),
            "the program the settings run was run"
        );
    }

    /// What Codex's stream says where the service answered the short request with a message.
    const CODEX_ANSWERED: &str = r#"{"type":"thread.started","thread_id":"t"}
{"type":"item.completed","item":{"type":"agent_message","text":"ok"}}"#;

    /// What Codex's app-server prints, as a shell command, for the usage a check under a login reads: the answer to the
    /// request for it, with one window that resets an hour from now.
    const APP_SERVER: &str = r#"printf '{"id":1,"result":{"rateLimits":{"primary":{"usedPercent":23,"windowDurationMins":300,"resetsAt":%s}}}}\n' $(( $(date +%s) + 3600 ))"#;

    // A few tens of milliseconds: a shell script run twice. An account whose credential is a login directory is run in a
    // copy of its files made in the check's own data directory, with the program's variable naming the copy: what the
    // program writes in it, and the link of its sessions the engine makes in a login directory it enters, are made there,
    // and the data directory, whose login directory is read, is as it was. The program run is Codex's, the one the
    // account was added for, though the settings run Claude. Fails where the program is run in the data directory's
    // login directory, where the data directory is changed, where the account is not looked under as a login, or where
    // it is looked under the program the settings run.
    #[tokio::test]
    async fn a_login_is_run_in_a_copy_of_its_directory_and_the_data_directory_is_left_as_it_was() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("a directory");
        let command = dir.path().join("codex");
        // The program is started twice under a login of a program that reads its usage by a start of its own: for the short
        // request, which `exec` runs, and for the read, which `app-server` runs and answers a reset an hour from now.
        let body = format!(
            "#!/bin/sh\necho \"$CODEX_HOME|$CODEX_API_KEY\" >> '{seen}'\ntouch \"$CODEX_HOME/written\"\n\
             case \"$1\" in\napp-server)\n{APP_SERVER}\n;;\n*)\ncat <<'STREAM'\n{CODEX_ANSWERED}\nSTREAM\n;;\nesac\n",
            seen = dir.path().join("seen").display()
        );
        std::fs::write(&command, body).unwrap();
        std::fs::set_permissions(&command, std::fs::Permissions::from_mode(0o755)).unwrap();
        let sample = include_str!("../install.sample.toml");
        let start = sample
            .find("# [agents.programs.codex]\n")
            .expect("the sample has a Codex table");
        let end = start + sample[start..].find("\n\n").expect("the table ends");
        let table: Vec<String> = (sample[start..end].lines())
            .map(|line| {
                line.strip_prefix('#')
                    .expect("a commented line")
                    .replace("<dollars>", "1.25")
            })
            .collect();
        let text = format!("{}{}{}", &sample[..start], table.join("\n"), &sample[end..]).replacen(
            " command = \"codex\"",
            &format!("command = {:?}", command.display().to_string()),
            1,
        );
        let programs = Registry::new(vec![Arc::new(claude::Claude), Arc::new(codex::Codex)], "claude").expect("two");
        let settings = Settings::read(&text, &programs).unwrap_or_else(|why| panic!("{why}"));
        let data = dir.path().join("data");
        let login = data.join(crate::account::LOGINS).join("plan");
        std::fs::create_dir_all(&login).unwrap();
        std::fs::write(login.join("auth.json"), "{}").unwrap();
        std::fs::create_dir_all(crate::account::profile(&data)).unwrap();
        std::fs::write(
            data.join(session::INSTALLATION),
            "6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43\n",
        )
        .unwrap();
        let before = walk(&data);
        let beside = repo_flows::beside();
        let temp = tempfile::tempdir().expect("a directory");
        let under = Under {
            account: Account::Named(service::Account {
                addition: None,
                name: "plan".to_string(),
                kind: store::AccountKind::Login,
                program: "codex".to_string(),
            }),
            temp: temp.path(),
            // The real keychain, which keeps no token of a login and is not asked for one.
            tokens: None,
            network: Some(Arc::new(Reached)),
        };
        let looked = look(&settings, &programs, &data, &beside, &[], under).await;
        assert_eq!(looked.faults, Vec::<String>::new());
        assert!(
            looked
                .found
                .iter()
                .any(|line| line.contains("the program started under the account plan")),
            "{:?}",
            looked.found
        );
        let copy = temp.path().join("data").join(crate::account::LOGINS).join("plan");
        let seen = std::fs::read_to_string(dir.path().join("seen")).unwrap();
        let given = format!("{}|", copy.display());
        assert_eq!(
            seen.lines().collect::<Vec<_>>(),
            [given.as_str(), given.as_str()],
            "each start of the program was given the copy of the login directory and no key"
        );
        assert!(copy.join("written").exists(), "what the program wrote is in the copy");
        assert_eq!(walk(&data), before, "the data directory was changed");
    }

    /// Every file under `dir`, by its path from `dir` with its size.
    fn walk(dir: &Path) -> Vec<(String, u64)> {
        let mut files = Vec::new();
        let mut open = vec![dir.to_path_buf()];
        while let Some(at) = open.pop() {
            for entry in std::fs::read_dir(&at).unwrap() {
                let path = entry.unwrap().path();
                let meta = std::fs::metadata(&path).unwrap();
                if meta.is_dir() {
                    open.push(path.clone());
                }
                files.push((path.strip_prefix(dir).unwrap().display().to_string(), meta.len()));
            }
        }
        files
    }

    // The program's directory is copied for the short request, files only and none of what is in a directory of it, so
    // that what the program writes there is not written in the data directory's; and a directory that is not there is
    // copied as none.
    #[test]
    fn the_programs_directory_is_copied_by_its_files_and_a_missing_one_is_none() {
        let dir = tempfile::tempdir().expect("a directory");
        let from = dir.path().join("profile");
        std::fs::create_dir_all(from.join("sessions")).unwrap();
        std::fs::write(from.join("settings.json"), "{}").unwrap();
        std::fs::write(from.join("sessions").join("one"), "kept").unwrap();
        let to = dir.path().join("copy");
        assert_eq!(copy_files(&from, &to), Ok(1));
        assert_eq!(std::fs::read_to_string(to.join("settings.json")).unwrap(), "{}");
        assert!(!to.join("sessions").exists());
        let none = dir.path().join("none");
        assert_eq!(copy_files(&dir.path().join("absent"), &none), Ok(0));
        assert!(none.is_dir(), "the directory the program is given is there");
    }
}
