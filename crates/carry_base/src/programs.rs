//! The programs `wf-agents` starts as children, and what they are given of the engine's environment.
//!
//! Every program `wf-agents` starts is started here, for a purpose of [`Purpose`]: a start of a program costs
//! milliseconds, so each purpose says why its program must be started and why no cheaper way does. The standard
//! library's and tokio's `Command::new` are refused everywhere else by clippy (`disallowed-methods` of `clippy.toml`),
//! but in tests; so a change that starts a program another way fails the lint, and one that adds a purpose adds it to
//! this list, where its review reads it. How often each operation starts each purpose is held by the tests of `carry`'s
//! `git::tests::starts`, which the entry tells of each start it makes ([`tell`]).
//!
//! A child given an environment of its own and named without a path is started by `fork` and `exec`, since the
//! standard library must look the name up on the child's own `PATH`; on macOS each `fork` takes the allocator's locks in
//! every thread of the engine. So a program named without a path is started by the path its name has on the engine's
//! `PATH`, found once, which the children are given unchanged ([`cli::KEPT`]); the standard library then starts it with
//! `posix_spawn`. The child is given the name as its first argument. The engine's environment is read once, as it is
//! first asked for: nothing in the engine changes it.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use tokio::process::Command;

use crate::cli;

/// What every git command of the engine's is given before its own arguments: no file-system monitor, no hook, no
/// signing, and no automatic submodule operations. Completion checks a submodule's configuration before it reads
/// the submodule's checkout. A work's worktree shares its repository's configuration with the owner's checkout,
/// and an agent may write it; what else of it could run
/// a program is refused before each act, by `carry`'s `git::configuration`. No replacement reference (`git replace`)
/// stands in for an object either: an agent may write one in the repository its worktree shares, and a push sends the
/// objects as they are stored, so what the engine reads of a commit, such as who made it, is what leaves the machine.
pub const SAFE: [&str; 15] = [
    "--no-replace-objects",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "commit.gpgSign=false",
    "-c",
    "merge.verifySignatures=false",
    "-c",
    "submodule.recurse=false",
    "-c",
    "fetch.recurseSubmodules=false",
    "-c",
    "push.recurseSubmodules=no",
];

/// Why the engine starts a program; the purpose decides the program. Each says what is started and what the engine
/// gets from it, why a start of that program is needed for it, and why no cheaper way does: a read in the engine's
/// process, a call of the system, or a library. Whether one call could be folded into a start its operation already
/// makes is no purpose's to say: the tests that count each operation's starts, and the review of the change that adds
/// one, hold that.
#[derive(Clone, Copy, Debug)]
pub enum Purpose<'a> {
    /// Git, for one of the reasons [`Git`] names, given what every git command of the engine's is given ([`git`]).
    Git { why: Git },
    /// `gh`, by the name the host's settings give it: a call of GitHub's API, or one of `gh`'s commands, made as the
    /// engine's GitHub App with its installation's token (decision the-engine-acts-on-github-as-its-app). Each such
    /// call goes over the network to GitHub, which takes far longer than the start; a client of GitHub's API in the
    /// engine would save the start, and would be a second client of the API to keep beside `gh`.
    GitHub(&'a str),
    /// One ssh command after a direct push, or one to remove a work's directory. Git's receive process
    /// cannot run the check. OpenSSH shares the connection it made for Git, including the owner's host
    /// settings and key handling. A second ssh client in the engine would have to implement both.
    Direct,
    /// `curl`, by the name the host's settings give it: GitHub's answer to the request for a token of the App's
    /// installation, made before the token in use expires (decision the-engine-acts-on-github-as-its-app), about once
    /// an hour for each project. The request goes over the network, which takes far longer than the start.
    AppToken(&'a str),
    /// `openssl`: the signature, with the App's private key, of the request for a token of its installation, made
    /// each time a token is asked for ([`Purpose::AppToken`]), about once an hour for each project. A library that
    /// signs in the engine's process would save the start; it is made too rarely for that to be worth a dependency
    /// on a library of cryptography.
    AppSigning,
    /// The agents' program the installation names, for a round of an agent: a round is a run of its print mode
    /// (decision agents-run-by-their-programs-print-mode), which is a program of its own and lasts minutes.
    Round(&'a str),
    /// The agents' program the installation names, run against a stand-in for the model's service on this machine,
    /// asking no model, before each start of an isolated read of a session
    /// (decision isolated-forks-are-rehearsed-against-a-stand-in): what the installed program sends for this session
    /// cut at this message is told only by running it, and no cheaper way shows what a request holds. It runs before
    /// each start, not once a version, as the session and the cut differ and the program can change between starts.
    Rehearsal(&'a str),
    /// The agents' program the installation names, for the check of the outside the rounds need: one short request
    /// to the agents' service under the account in use, which only the program makes as a round makes it, with the
    /// account's credential. It is made while the rounds wait for the outside, and as an account is looked at or
    /// added.
    OutsideCheck(&'a str),
    /// The agents' program, for the read of an account's usage that its stream does not say: one short start of its
    /// own interface for a program with such a read ([`program::Program::usage_start`]), made beside the short request
    /// of [`Purpose::OutsideCheck`] under an account of a login, and alone, with no short request, once a call, of a try
    /// of a round or of a fork, was made under such an account and its usage was last heard of long enough ago
    /// ([`Outside::read_usage`]). It asks the service nothing the model answers and spends none of the account's usage.
    /// Only the program can ask it, with the account's credential: its stream and hooks say nothing of the usage, so no
    /// start already made carries it; and it is the one start more a check or a call makes, at the pace of the check or of
    /// the usage's spacing.
    OutsideUsage(&'a str),
    /// An agents' program, for the models it runs: one short start that asks it ([`program::Program::models_start`]),
    /// made as the owner opens the settings and the engine has not asked since it started, and as the owner presses
    /// Refresh models. The list is in the program itself, which names it nowhere a file could be read, so only a start
    /// of it can say it; it ends in under a second and asks no model anything.
    Models(&'a str),
    /// `sh`, running a command a project's declaration names, such as the local host's checks or a lock command: the
    /// command is the project's own text for a shell, which only a shell runs.
    Declared,
    /// `sh`, the group stopper, which stops a program's process group as the engine's process ends, however it ends
    /// (decision an-agent-ends-with-the-engine): no handler of the engine's sees a crash or a `kill -9`, so only a
    /// process outside the engine can stop the group then. One is started for each program the engine runs in a
    /// process group of its own.
    GroupStopper,
    /// The pace's lister, `ps` but in tests: the whole process table, listed once each pace while a program of that
    /// pace runs, and once as a running program is stopped, so that the process groups its descendants lead are noted
    /// and stopped with it. The system's own calls could list the table in the engine's process (`proc_listpids` and
    /// `proc_pidinfo` on macOS, `/proc` on Linux), and would save this start each pace; they are not used yet. How
    /// many starts of this purpose an operation sees depends on how long its programs ran, so the tests of the
    /// operations do not count it. The tests of `carry`'s `process` do: the test
    /// `one_listing_of_the_process_table_at_each_time_serves_every_program_that_runs` holds the listings to one each
    /// pace however many programs run, and `a_run_of_a_program_starts_the_programs_counted_and_no_more` counts the
    /// listing made as a program is stopped.
    ProcessTable(&'a str),
    /// The pace's lister, or `ps`: the processes of one group, or when one process started, where a program's process
    /// group is still there after the program ended, or where a group noted is to be stopped; most programs leave
    /// nothing, and the system's calls are asked first whether anything is left. The system's own calls could give
    /// it in the engine's process, as for [`Purpose::ProcessTable`]; they are not used yet.
    ProcessLook(&'a str),
    /// `lsof`: the directory a process works in, where the system has no `/proc` to read it from, so that a process
    /// group left by an earlier engine is told to be one of the engine's rounds; only for such a group whose first
    /// process has ended. The system's call `proc_pidinfo` could give it in the engine's process on macOS; it is
    /// not used yet.
    WorkingDirectory(&'a str),
    /// The keychain's program, `/usr/bin/security` but in tests: an account's token read in the login keychain as
    /// each round, ping or fork of an account of a token begins and as the outside check runs under it, beside a
    /// program that runs for seconds or minutes; a token kept as an account is added, and taken away as it is removed.
    /// The keychain is reached through the system's Security framework, which `security` calls; a binding of that
    /// framework in the engine would save the start, and is not used yet.
    Keychain(&'a Path),
    /// `date`: a time zone's distance from UTC, to read when an account's usage limit resets where the agents'
    /// program says that time in a zone's local time; only as a round or the outside check ends on the usage limit.
    /// A table of the time zones read in the engine's process would save the start, and is a dependency kept for a
    /// rare read.
    ZoneOffset,
    /// `tar`: the artifact of the build of main's head, a tar the build workflow makes, unpacked into the download's own
    /// directory as `wf-agents install` runs, once for each install. A library that reads tar in the program's process
    /// would save the start, and is a dependency kept for one start an install.
    Unpack,
    /// The program an install downloaded, by its path: asked its version, and to check the installation as the engine
    /// reads it as it starts, before it is put in the place of the running one, as `wf-agents install` runs. Only the
    /// new program's own code knows its version and how it reads the settings and the flows, so only a run of it can
    /// say them; twice for each install.
    Installed(&'a Path),
    /// `codesign`, `/usr/bin/codesign` but in tests: the signature, with the identity the settings name, of the build an
    /// install downloaded, and the check of that signature, before it is put in place, so that macOS keeps the
    /// permissions it gave the program from one build to the next. Only `codesign` signs with an identity of the
    /// keychain; twice for each install that names one.
    Signing(&'a Path),
}

/// Why the engine starts git. Every reason has the same ground: the repository is in git's own format, which the
/// agents' git and the owner's git write as well, and what the engine reads and writes of it must be what git itself
/// reads and writes: merges and their bases, diffs with the repository's attributes, worktrees, the index, and a
/// remote's transport with its credential. A library that reads and writes git's format in the engine's process, such
/// as gitoxide, would save each start, and would be a second implementation of git's behaviour to keep the same as
/// git's; it is not used. Each start is given what [`git`] gives every git command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Git {
    /// A read of the repository or of a worktree: references, objects, the commits' graph, diffs, what a worktree
    /// holds, the configuration, and a merge worked out by `git merge-tree`, whose objects nothing refers to.
    Read,
    /// A change of the repository or of a worktree: a worktree made or taken away, a worktree on no branch moved to
    /// another commit, a reference moved, a merge, a commit, the index, the commit-graph.
    Change,
    /// A fetch from or a push to the project's remote, or a look at what it holds, with the token the host gives.
    Remote,
    /// The settings page's keeping of the installation's file in git: what is committed of it read, and the owner's
    /// change of it added and committed.
    Settings,
}

/// The program of this purpose as a child, as [`command_std`] makes it, for a task to wait for.
pub fn command(purpose: Purpose<'_>) -> Command {
    Command::from(command_std(purpose))
}

/// The program of this purpose as a child: a program named without a path started by its path ([`path`]) and given
/// the name as its first argument; a program named by a path started by it. Git is given what every git command of
/// the engine's is given, as [`git`] says.
pub fn command_std(purpose: Purpose<'_>) -> std::process::Command {
    told(purpose, None, &[]);
    started(purpose)
}

/// Git as a child for this purpose, in the directory, given these settings before these arguments. Every git command
/// of the engine's is given, before its own, [`SAFE`], so that nothing the repository's configuration names is run by
/// those settings; of the engine's environment only what is [`kept`], `GIT_TERMINAL_PROMPT=0` and `LC_ALL=C`, so that
/// no `GIT_*` variable of the engine's reaches it, it asks nobody for a credential and it speaks English; and no input,
/// unless its caller gives one.
pub fn git(purpose: Git, dir: &Path, settings: &[String], args: &[&str]) -> std::process::Command {
    told(Purpose::Git { why: purpose }, Some(dir), args);
    let mut command = started(Purpose::Git { why: purpose });
    command
        .arg("-C")
        .arg(dir)
        .args(settings.iter().flat_map(|setting| ["-c", setting.as_str()]))
        .args(args);
    command
}

/// The one place the engine makes a command of a program: the program of the purpose, found as [`command_std`] says,
/// and for git what [`git`] says every git command is given.
#[expect(
    clippy::disallowed_methods,
    reason = "the one entry by which the engine starts a program, for a purpose of its list"
)]
fn started(purpose: Purpose<'_>) -> std::process::Command {
    let (program, name) = match purpose.program() {
        Program::Named(name) => (path(name), Some(name)),
        Program::At(at) => (at.to_path_buf(), None),
    };
    let mut command = std::process::Command::new(program);
    if let Some(name) = name {
        command.arg0(name);
    }
    if let Purpose::Git { .. } = purpose {
        command
            .args(SAFE)
            .env_clear()
            .envs(kept().iter().cloned())
            .env("GIT_TERMINAL_PROMPT", "0")
            // The engine reads what git says: in English, whatever the locale of the engine's environment.
            .env("LC_ALL", "C")
            .stdin(std::process::Stdio::null());
    }
    command
}

/// What the entry tells of a start: its purpose, the directory where its caller gives one, and its arguments.
pub type Told = fn(Purpose<'_>, Option<&Path>, &[&str]);

/// Who is told of each start the entry makes: the tests of `carry` that count each operation's starts set it as they
/// begin, and nothing else does, so a run of the program tells no one.
static TOLD: OnceLock<Told> = OnceLock::new();

/// Has the entry tell `told` of every start it makes from now on; where one was set already in this process, that one
/// goes on being told.
pub fn tell(told: Told) {
    TOLD.get_or_init(|| told);
}

/// Tells of a start whoever is set to be told ([`tell`]).
fn told(purpose: Purpose<'_>, dir: Option<&Path>, args: &[&str]) {
    if let Some(told) = TOLD.get() {
        told(purpose, dir, args);
    }
}

/// The program a purpose starts: one named, which is looked up on the engine's `PATH`, or one at a path.
enum Program<'a> {
    Named(&'a str),
    At(&'a Path),
}

impl<'a> Purpose<'a> {
    /// The program this purpose starts, as words say it: its name, or its path.
    pub fn name(self) -> String {
        match self.program() {
            Program::Named(name) => name.to_string(),
            Program::At(at) => at.display().to_string(),
        }
    }

    /// The program this purpose starts.
    fn program(self) -> Program<'a> {
        match self {
            Purpose::Git { .. } => Program::Named("git"),
            Purpose::GitHub(name)
            | Purpose::AppToken(name)
            | Purpose::Round(name)
            | Purpose::Rehearsal(name)
            | Purpose::OutsideCheck(name)
            | Purpose::OutsideUsage(name)
            | Purpose::Models(name)
            | Purpose::ProcessTable(name)
            | Purpose::ProcessLook(name)
            | Purpose::WorkingDirectory(name) => Program::Named(name),
            Purpose::Direct => Program::Named("ssh"),
            Purpose::AppSigning => Program::Named("openssl"),
            Purpose::Declared | Purpose::GroupStopper => Program::Named("sh"),
            Purpose::Keychain(at) | Purpose::Installed(at) | Purpose::Signing(at) => Program::At(at),
            Purpose::ZoneOffset => Program::Named("date"),
            Purpose::Unpack => Program::Named("tar"),
        }
    }
}

/// The engine's environment, read once.
pub fn engine() -> &'static [(String, String)] {
    static ENGINE: OnceLock<Vec<(String, String)>> = OnceLock::new();
    ENGINE.get_or_init(|| std::env::vars().collect())
}

/// What a child is given of the engine's environment where it is given no more: [`cli::KEPT`] and every `LC_*`.
pub fn kept() -> &'static [(String, String)] {
    static KEPT: OnceLock<Vec<(String, String)>> = OnceLock::new();
    KEPT.get_or_init(|| {
        (engine().iter())
            .filter(|(name, _)| cli::KEPT.contains(&name.as_str()) || name.starts_with("LC_"))
            .cloned()
            .collect()
    })
}

/// The paths found so far, by the names they were found for.
static FOUND: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());

/// The path the program of this name is started by: the name itself where it is a path; else the first file of the
/// name on the engine's `PATH` that may be run, found once; else the name, which the system looks up as it starts the
/// child, as where `PATH` names a directory by a relative path.
pub fn path(name: &str) -> PathBuf {
    // default: a poisoned lock of the table of found paths is recovered, as the table is only ever whole inserted
    // entries.
    let mut found = FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(path) = found.get(name) {
        return path.clone();
    }
    let on = engine().iter().find(|(variable, _)| variable == "PATH");
    match find(name, on.map(|(_, value)| value.as_str())) {
        Some(path) => {
            found.insert(name.to_string(), path.clone());
            path
        }
        None => PathBuf::from(name),
    }
}

/// The name a child's program was asked for by, to say in words: the name a path was found for ([`path`]), or the
/// program as it is.
pub fn named(program: &OsStr) -> String {
    // default: a poisoned lock is recovered and a program not found in the table is shown as it is.
    let found = FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    match found.iter().find(|(_, path)| path.as_os_str() == program) {
        Some((name, _)) => name.clone(),
        None => program.to_string_lossy().into_owned(),
    }
}

/// The first file of the name that may be run in the directories `path` names in turn, as the system looks a program
/// up; none where the name is a path, where none is found, or where a directory named by a relative path or by
/// nothing comes before it, which the system reads against the child's own directory.
fn find(name: &str, path: Option<&str>) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') {
        return None;
    }
    for dir in path?.split(':') {
        let dir = Path::new(dir);
        if !dir.is_absolute() {
            return None;
        }
        let file = dir.join(name);
        if runnable(&file) {
            return Some(file);
        }
    }
    None
}

/// Whether the path leads to a file someone may run.
fn runnable(file: &Path) -> bool {
    std::fs::metadata(file).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests;
