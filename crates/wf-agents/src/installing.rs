//! `wf-agents install`: the build of main's head put in the place of the program that runs the command, and the engine
//! started on it, as one command (decision a-new-build-is-installed-by-one-command).
//!
//! The steps, each only if the one before it held; the first three leave the engine and the program as they were:
//!
//! 1. The latest run of the build workflow on main is the build of main's head; it is taken only where it succeeded.
//! 2. Its artifact is downloaded into a new directory of its own, and the program there says it is built from that
//!    commit.
//! 3. That program checks the installation's settings, the flows it carries, the works of the store and the
//!    declarations, as the engine reads them as it starts; the old engine runs on meanwhile.
//!    The new program is then copied beside this one and, where the settings name a signing identity, signed with it: a
//!    build that cannot be signed stops the install before the engine is asked to stop.
//! 4. Where an engine runs on the data directory, it is asked to stop, after the current rounds and queued merges
//!    finish. The command then waits for the lock the engine holds on the data directory, which is let go when its
//!    process has ended, however that came. It holds the lock from then until the new program is in place, so that an
//!    engine the system's restart starts at once is refused as one already running, and tries again.
//! 5. This program is linked as `<program>.before-<its commit>`, and the copy is renamed over the program: at every
//!    moment the program's path holds a whole program.
//! 6. The lock is let go, the system's restart starts the engine on the new program, and the command waits for the
//!    engine to answer and say it is built from the commit installed.
//!
//! Everything outside the command is reached through [`Outside`], so that each step is tried without GitHub, a program
//! to run or an engine (principle outside-behind-interfaces). The data directory's lock is the system's, and is tried
//! with the real one.

mod outside;

use std::fs::{self, File, TryLockError};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use carry::building::{Build, Standing};

use crate::running::lock_file;

/// What the command reaches outside itself: GitHub, the programs it runs, the engine and the files it changes.
pub(crate) trait Outside {
    /// The latest run of the build workflow on main; none where it has none.
    fn build(&self) -> Result<Option<Build>, String>;

    /// The program the run built, taken out into this directory, which is new and empty.
    fn fetch(&self, build: &Build, into: &Path) -> Result<Fetched, String>;

    /// What the program says to `--version`.
    fn version(&self, program: &Path) -> Result<String, String>;

    /// Has the program check the installation, for the flows it carries: every fault it found, said in lines, where it
    /// found any.
    fn check(&self, program: &Path) -> Result<(), Vec<String>>;

    /// Asks the engine to stop after the current rounds and queued merges finish, and says what it waits for.
    fn stop(&self) -> Result<String, String>;

    /// The rounds the engine has under way, each in a line that names it.
    fn rounds(&self) -> Result<Vec<String>, String>;

    /// Copies this program beside the one that runs the command, to be put in its place, and signs the copy where the
    /// settings name an identity.
    fn stage(&self, program: &Path) -> Result<Staged, String>;

    /// Puts the staged program in the place of the one that runs the command, and says where the one it replaced is
    /// kept.
    fn put(&self, staged: &Path) -> Result<PathBuf, String>;

    /// What the engine that answers says of itself.
    fn started(&self) -> Result<Started, String>;
}

/// The program a build was taken out as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fetched {
    pub(crate) program: PathBuf,
    /// How big the artifact was, in bytes.
    pub(crate) bytes: u64,
}

/// The copy of a new program beside the one that runs the command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Staged {
    pub(crate) program: PathBuf,
    /// The identity it is signed with; none where the settings name none.
    pub(crate) signed: Option<String>,
}

/// What an engine says of itself as it answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Started {
    /// The commit the program it runs as was built from.
    pub(crate) commit: String,
    /// Whether no item is open in the running scope, as after a start the stop did not choose to go on from: nothing
    /// runs until the owner opens something.
    pub(crate) stopped: bool,
}

/// How long and how often the command waits for what it asks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timing {
    /// How long a request to stop is asked again, where the engine that holds the data directory does not answer.
    pub(crate) ask_for: Duration,
    pub(crate) ask_every: Duration,
    /// How often the rounds under way are read while the engine's end is waited for.
    pub(crate) round_every: Duration,
    /// How long the engine is waited for to answer after the program is in place, and how often it is asked.
    pub(crate) start_for: Duration,
    pub(crate) start_every: Duration,
}

impl Timing {
    /// The times of a real install: the engine's own restart runs the program again within ten seconds, and starts in a
    /// few more.
    pub(crate) const REAL: Timing = Timing {
        ask_for: Duration::from_secs(30),
        ask_every: Duration::from_secs(2),
        round_every: Duration::from_secs(30),
        start_for: Duration::from_secs(120),
        start_every: Duration::from_secs(2),
    };
}

/// What an install is given.
pub(crate) struct Plan<'a> {
    /// The data directory the engine runs on.
    pub(crate) data: &'a Path,
    /// The commit this program was built from.
    pub(crate) own: &'a str,
    pub(crate) timing: Timing,
}

/// The command: installs, saying each step on the output, or fails saying why and what was changed.
pub fn run(data: &Path, settings: &Path, port: u16) -> ExitCode {
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(e) => {
            eprintln!("the program that runs this command cannot be found: {e}");
            return ExitCode::FAILURE;
        }
    };
    let outside = match outside::Real::new(data, settings, &program, port) {
        Ok(outside) => outside,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    let plan = Plan {
        data,
        own: crate::COMMIT,
        timing: Timing::REAL,
    };
    match install(&outside, &plan, &mut |line| println!("{line}")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Installs; each thing worth knowing is said as it is done.
pub(crate) fn install(outside: &dyn Outside, plan: &Plan, say: &mut dyn FnMut(String)) -> Result<(), String> {
    let build = outside.build()?.ok_or(
        "main's head has no run of the build workflow, so there is no build to install: one is made within seconds of a \
         push to main; install again in a moment",
    )?;
    let short = short(&build.commit);
    match &build.standing {
        Standing::Green => {}
        Standing::Going => {
            return Err(format!(
                "the build of main's head, {short}, is still going ({}): nothing was changed; install again once it \
                 has ended",
                build.url
            ));
        }
        // A run a later push cancels is no fault: the run of that push is made within seconds.
        Standing::Failed(how) if how == "cancelled" => {
            return Err(format!(
                "the build of main's head, {short}, was cancelled ({}), which a later push does while the run of its own \
                 is made: nothing was changed; install again in a moment",
                build.url
            ));
        }
        Standing::Failed(how) => {
            return Err(format!(
                "the build of main's head, {short}, ended {how} ({}): nothing was changed; an earlier build is not \
                 installed in its place, so the cause is to be mended first",
                build.url
            ));
        }
    }
    if build.commit == plan.own {
        say(format!(
            "this program is already the build of {short}: nothing to install; start the engine if none runs"
        ));
        return Ok(());
    }
    let temp = tempfile::tempdir().map_err(|e| format!("a directory for the download cannot be made: {e}"))?;
    let fetched = outside.fetch(&build, temp.path())?;
    say(format!(
        "build of {short}: run {} took {}, artifact {}",
        build.run,
        match build.took {
            Some(seconds) => took(seconds),
            None => "an unknown time".to_string(),
        },
        megabytes(fetched.bytes)
    ));
    let said = outside.version(&fetched.program)?;
    if commit_of(&said) != Some(build.commit.as_str()) {
        return Err(format!(
            "the program downloaded says `{said}`, which is not the build of {short} it was fetched for: nothing was \
             changed"
        ));
    }
    if let Err(faults) = outside.check(&fetched.program) {
        return Err(format!(
            "the new program found the installation wrong:\n{}\nnothing was stopped or changed",
            bounded(&faults, "mend these and install again for the rest")
        ));
    }
    say("the new program finds nothing wrong with the installation".to_string());
    let staged = outside
        .stage(&fetched.program)
        .map_err(|why| format!("{why}: nothing was stopped or changed"))?;
    say(match &staged.signed {
        Some(identity) => format!("the new program is signed as {identity}"),
        None => "the new program is not signed, as the settings name no [install] signing_identity: macOS asks again \
                 for the permissions it gave the program (docs/installing.md)"
            .to_string(),
    });
    let (held, stopped) = hold_the_data_directory(outside, plan, say).inspect_err(|_| {
        // default: a copy left beside the program is removed by the next install; why the engine was not stopped is
        // what is said.
        let _ = fs::remove_file(&staged.program);
    })?;
    let kept = outside.put(&staged.program).map_err(|why| {
        if stopped {
            format!(
                "{why}: the program is not replaced, and the engine was stopped; the system's restart starts it again \
                 on the program that is in place"
            )
        } else {
            why
        }
    })?;
    say(format!(
        "installed the build of {short}; the program it replaced is kept at {}",
        kept.display()
    ));
    drop(held);
    wait_for_the_engine(outside, plan, &build, say)
}

/// Holds the data directory's lock: at once where no engine holds it; else after asking the engine to stop and
/// waiting until its process has ended. With the lock, whether an engine was stopped for it.
fn hold_the_data_directory(
    outside: &dyn Outside,
    plan: &Plan,
    say: &mut dyn FnMut(String),
) -> Result<(File, bool), String> {
    let file = lock_file(plan.data)?;
    match file.try_lock() {
        Ok(()) => {
            say("no engine runs on the data directory".to_string());
            return Ok((file, false));
        }
        Err(TryLockError::WouldBlock) => {}
        Err(TryLockError::Error(e)) => return Err(cannot_hold(plan.data, &e)),
    }
    match stop_the_engine(outside, &file, plan.timing, plan.data)? {
        Stopping::Asked(said) => say(said),
        Stopping::Gone => {
            say("the engine has ended".to_string());
            return Ok((file, true));
        }
    }
    // Waits on the lock in a thread of its own, so that the rounds the engine still waits for are read meanwhile.
    let (to, from) = mpsc::channel();
    std::thread::spawn(move || {
        let taken = file.lock().map(|()| file);
        // default: the command that waited has given up already, and there is no one to give the lock to.
        let _ = to.send(taken);
    });
    let mut known: Vec<String> = Vec::new();
    // default: rounds that cannot be read leave none known; the wait is for the lock, and the rounds only tell what ended.
    if let Ok(now) = outside.rounds() {
        known = now;
    }
    loop {
        match from.recv_timeout(plan.timing.round_every) {
            Ok(Ok(file)) => {
                say("the engine has ended".to_string());
                return Ok((file, true));
            }
            Ok(Err(e)) => return Err(cannot_hold(plan.data, &e)),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Only a round that ended is said, so that the output grows with the rounds and not with the wait.
                // default: a look at the rounds that fails, as an engine ending does not answer, keeps what was known.
                if let Ok(now) = outside.rounds() {
                    for ended in known.iter().filter(|round| !now.contains(round)) {
                        say(format!("ended: {ended}; {} still under way", now.len()));
                    }
                    known = now;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("the wait for the engine to end gave no answer".to_string());
            }
        }
    }
}

fn cannot_hold(data: &Path, why: &std::io::Error) -> String {
    format!("{}: the data directory cannot be held: {why}", data.display())
}

/// What came of asking the engine to stop.
enum Stopping {
    /// The engine took the request; what it waits for.
    Asked(String),
    /// The directory was let go while the request was asked, so that the engine's process is gone, and the command holds
    /// it.
    Gone,
}

/// Asks the engine to stop, again for a short time where it does not answer, as an engine just starting or just ending
/// does not (one that has just been told to stop has closed its page and not yet ended), and looks at the lock each
/// time, so that a process that lets go of the directory meanwhile is found gone. Where it does not answer and still
/// holds the directory when the time is up, it is no engine that can be asked, and nothing is done.
fn stop_the_engine(outside: &dyn Outside, file: &File, timing: Timing, data: &Path) -> Result<Stopping, String> {
    let began = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Stopping::Gone),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(e)) => return Err(cannot_hold(data, &e)),
        }
        match outside.stop() {
            Ok(said) => return Ok(Stopping::Asked(said)),
            Err(why) if began.elapsed() >= timing.ask_for => {
                // The directory may have been let go since the look above.
                if file.try_lock().is_ok() {
                    return Ok(Stopping::Gone);
                }
                return Err(format!(
                    "a process holds the data directory and the engine does not answer a request to stop: {why}. \
                     Nothing was stopped or changed"
                ));
            }
            // default: the engine may be just starting or just ending; it is asked again until the time is up.
            Err(_) => std::thread::sleep(timing.ask_every),
        }
    }
}

/// Waits for the engine to answer after the program is in place, and says it is the program installed.
fn wait_for_the_engine(
    outside: &dyn Outside,
    plan: &Plan,
    build: &Build,
    say: &mut dyn FnMut(String),
) -> Result<(), String> {
    let began = Instant::now();
    loop {
        match outside.started() {
            Ok(started) if started.commit == build.commit => {
                say(format!("the engine answers as the build of {}", short(&started.commit)));
                if started.stopped {
                    say("nothing runs until the owner starts it: Start on the page, or `wf-agents open --all`".into());
                }
                return Ok(());
            }
            Ok(started) => {
                return Err(format!(
                    "an engine answers, but as the build of {}, not of {}: look at engine.log",
                    short(&started.commit),
                    short(&build.commit)
                ));
            }
            Err(why) if began.elapsed() >= plan.timing.start_for => {
                return Err(format!(
                    "the build of {} is installed, but no engine answers within {} seconds: {why}. The engine \
                     starts again by the system's own restart, within ten seconds after the program is in place; \
                     where none is set up, start it. The program it replaced is kept beside the installed one",
                    short(&build.commit),
                    plan.timing.start_for.as_secs()
                ));
            }
            // default: the engine is not up yet; it is asked again until the time is up.
            Err(_) => std::thread::sleep(plan.timing.start_every),
        }
    }
}

/// The directory and the name of the program's file.
fn placed(program: &Path) -> Result<(&Path, &str), String> {
    let parent = (program.parent()).ok_or_else(|| format!("{}: the program has no directory", program.display()))?;
    let name = (program.file_name().and_then(|name| name.to_str()))
        .ok_or_else(|| format!("{}: the program has no name", program.display()))?;
    Ok((parent, name))
}

fn failed(what: &str, path: &Path, e: std::io::Error) -> String {
    format!("{}: {what}: {e}", path.display())
}

/// Copies the program `new` to a file beside `program`, made executable, and gives the copy's path.
pub(crate) fn stage(program: &Path, new: &Path) -> Result<PathBuf, String> {
    let (parent, name) = placed(program)?;
    let next = parent.join(format!("{name}.new"));
    remove_if_there(&next).map_err(|e| failed("a leftover cannot be removed", &next, e))?;
    fs::copy(new, &next).map_err(|e| failed("the new program cannot be copied there", &next, e))?;
    fs::set_permissions(&next, fs::Permissions::from_mode(0o755))
        .inspect_err(|_| {
            // default: the leftover is only a file beside the program, removed by the next install.
            let _ = fs::remove_file(&next);
        })
        .map_err(|e| failed("the new program cannot be made executable", &next, e))?;
    Ok(next)
}

/// Puts the staged program `next` ([`stage`]) in the place of `program`, keeping `program` beside it as
/// `<program>.before-<own>`, and says where it is kept. The staged file is renamed over `program`, so that the path holds
/// a whole program at every moment, and holds a new file, never the old file overwritten, which macOS kills the program
/// of at its start. Any other kept program of the same name is removed before the rename, so that no step that can fail
/// comes after the program is replaced.
pub(crate) fn swap(program: &Path, next: &Path, own: &str) -> Result<PathBuf, String> {
    let (parent, name) = placed(program)?;
    let kept = parent.join(format!("{name}.before-{own}"));
    let prefix = format!("{name}.before-");
    let put = (|| -> Result<(), String> {
        remove_if_there(&kept).map_err(|e| failed("a program kept for this commit cannot be removed", &kept, e))?;
        fs::hard_link(program, &kept).map_err(|e| failed("the program cannot be kept", &kept, e))?;
        // The programs kept before are removed now, with this one kept and the old program still in place, so that
        // every step that can fail comes before the program is replaced, and the rename is the last.
        let entries = fs::read_dir(parent).map_err(|e| failed("the directory cannot be read", parent, e))?;
        for entry in entries {
            let path = entry
                .map_err(|e| failed("the directory cannot be read", parent, e))?
                .path();
            let older = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix));
            if older && path != kept {
                remove_if_there(&path).map_err(|e| failed("an older kept program cannot be removed", &path, e))?;
            }
        }
        fs::rename(next, program).map_err(|e| failed("the new program cannot be put in place", program, e))
    })();
    if let Err(why) = put {
        // default: the leftover is only a file beside the program; the failure to put the program in place is what is
        // said, and the next install removes the leftover first.
        let _ = fs::remove_file(next);
        return Err(why);
    }
    Ok(kept)
}

fn remove_if_there(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// The commit a `--version` line names: the text between the last parenthesis pair at its end.
pub(crate) fn commit_of(version: &str) -> Option<&str> {
    let inside = version.trim().strip_suffix(')')?;
    inside.rsplit_once('(').map(|(_, commit)| commit)
}

/// The most lines of a list that are said; the rest is counted.
const LISTED: usize = 20;

/// The first lines of a list, at most [`LISTED`], and where there are more, how many are left out and how to get them.
fn bounded<S: AsRef<str>>(lines: &[S], rest: &str) -> String {
    let mut said: Vec<&str> = lines.iter().take(LISTED).map(AsRef::as_ref).collect();
    let left = lines.len().saturating_sub(LISTED);
    let more = format!("and {left} more left out: {rest}");
    if left > 0 {
        said.push(&more);
    }
    said.join("\n")
}

fn short(commit: &str) -> &str {
    match commit.get(..9) {
        Some(short) => short,
        None => commit,
    }
}

fn took(seconds: u64) -> String {
    format!("{}m{:02}s", seconds / 60, seconds % 60)
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

#[cfg(test)]
mod tests;
