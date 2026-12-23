//! The real outside of an install: GitHub as the engine's own App, the programs the install runs, the engine on the
//! loopback address, and the files of the program.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use carry::Unrun;
use carry::building::{Build, Github, TAR};
use carry::programs::{Purpose, command_std};
use hyper::Method;
use tokio::runtime::Runtime;

use super::{Fetched, Outside, Staged, Started, bounded, stage, swap};
use crate::talk;

/// What the build workflow's tar holds: the program.
const PROGRAM: &str = "wf-agents";

/// The system's program that signs, and the identifier every build is signed with, which macOS knows the program by.
const CODESIGN: &str = "/usr/bin/codesign";
const IDENTIFIER: &str = "org.ming-research.wf-agents";

/// How long `codesign` is given to sign or to check a program of some tens of megabytes: it ends in seconds, and one
/// that waits on the keychain's dialog is left for the owner to answer, which this is long enough for.
const SIGN_WAIT: Duration = Duration::from_secs(300);

/// What is added where the signing did not end: it was not seen to wait at the dialog, so it is said as most likely.
const KEYCHAIN_WAITS: &str = "; it was most likely waiting for someone to allow the use of the signing key: with this \
    machine's screen unlocked, run the install again and choose Always Allow in the keychain's dialog, which asks for \
    the login keychain's password (docs/installing.md, Signing the installed program)";

/// How long `tar` is given to unpack the artifact, a program of some megabytes: it ends in a second or two, so one that
/// has not ended in this long is hung and is stopped.
const UNPACK_WAIT: Duration = Duration::from_secs(120);

/// How long the new program is given to say its version: it ends at once.
const VERSION_WAIT: Duration = Duration::from_secs(30);

/// How long the new program is given to check the installation: it reads the settings and the flows it carries, which
/// takes seconds, and starts nothing that waits on the network.
const CHECK_WAIT: Duration = Duration::from_secs(120);

pub(super) struct Real {
    data: PathBuf,
    settings: PathBuf,
    /// The program that runs the command, which the install puts the new one in the place of.
    program: PathBuf,
    address: SocketAddr,
    runtime: Runtime,
    github: Github,
    /// The identity the builds are signed with, as the settings name it.
    identity: Option<String>,
    /// The program that signs.
    codesign: PathBuf,
}

impl Real {
    /// The outside of an install of this installation: its settings read, GitHub reached as the App they name for the
    /// engine's own project. Why not, where the settings do not read or name no such project or App.
    pub(super) fn new(data: &Path, settings: &Path, program: &Path, port: u16) -> Result<Real, String> {
        // The new program has the last word on the settings, by its check. What this program reads of them is what it
        // needs to find the build: a key only the new program knows, a key it has dropped, or a value it refuses is for
        // that check to say, and does not stop the install here.
        let needs = carry::InstallNeeds::load(settings)?;
        let github = Github::of_settings(&needs, data, Arc::new(service::SystemClock))?;
        let runtime = (tokio::runtime::Builder::new_multi_thread().enable_all().build())
            .map_err(|e| format!("the command cannot start: {e}"))?;
        Ok(Real {
            data: data.to_path_buf(),
            settings: settings.to_path_buf(),
            program: program.to_path_buf(),
            address: SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            runtime,
            github,
            identity: needs.install.signing_identity,
            codesign: PathBuf::from(CODESIGN),
        })
    }
}

#[cfg(test)]
impl Real {
    /// The same, signing with the program at this path.
    pub(super) fn signing_with(mut self, codesign: &Path) -> Real {
        self.codesign = codesign.to_path_buf();
        self
    }
}

impl Outside for Real {
    fn build(&self) -> Result<Option<Build>, String> {
        self.runtime.block_on(self.github.latest())
    }

    fn fetch(&self, build: &Build, into: &Path) -> Result<Fetched, String> {
        let tar = self.runtime.block_on(self.github.program(build))?;
        let program = unpack(&tar, into)?;
        Ok(Fetched {
            program,
            bytes: tar.len() as u64,
        })
    }

    fn version(&self, program: &Path) -> Result<String, String> {
        version_of(program)
    }

    fn check(&self, program: &Path) -> Result<(), Vec<String>> {
        check_with(program, &self.data, &self.settings)
    }

    fn stop(&self) -> Result<String, String> {
        self.runtime.block_on(talk::stop(self.address, false, false))
    }

    fn rounds(&self) -> Result<Vec<String>, String> {
        self.runtime.block_on(talk::rounds_under_way(self.address))
    }

    fn stage(&self, program: &Path) -> Result<Staged, String> {
        let staged = stage(&self.program, program)?;
        if let Some(identity) = &self.identity {
            sign(&self.codesign, identity, &staged, SIGN_WAIT).inspect_err(|_| {
                // default: the leftover is only a file beside the program, removed by the next install.
                let _ = std::fs::remove_file(&staged);
            })?;
        }
        Ok(Staged {
            program: staged,
            signed: self.identity.clone(),
        })
    }

    fn put(&self, staged: &Path) -> Result<PathBuf, String> {
        swap(&self.program, staged, crate::COMMIT)
    }

    fn started(&self) -> Result<Started, String> {
        let built: BuiltCommit = self.runtime.block_on(talk::send(
            self.address,
            Method::GET,
            "/api/v1/engine/build",
            None::<&()>,
        ))?;
        let engine: RunningScope =
            self.runtime
                .block_on(talk::send(self.address, Method::GET, "/api/v1/engine", None::<&()>))?;
        Ok(Started {
            commit: built.commit,
            stopped: engine.scope.open.is_empty(),
        })
    }
}

/// What this program reads of a started engine's answers: the engine installed may be newer than it and say more, or
/// say what it reads in another shape around them, so it reads nothing else.
#[derive(serde::Deserialize)]
pub(super) struct BuiltCommit {
    pub(super) commit: String,
}

#[derive(serde::Deserialize)]
pub(super) struct RunningScope {
    #[serde(default)]
    pub(super) scope: OpenScope,
}

#[derive(Default, serde::Deserialize)]
pub(super) struct OpenScope {
    #[serde(default)]
    pub(super) open: Vec<serde::de::IgnoredAny>,
}

/// Unpacks the artifact's tar into this directory, which is new and empty and the download's own, with the system's
/// `tar` given the paths as arguments; gives the program it holds.
pub(super) fn unpack(tar: &[u8], into: &Path) -> Result<PathBuf, String> {
    let file = into.join(TAR);
    std::fs::write(&file, tar).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut command = command_std(Purpose::Unpack);
    command.arg("-xf").arg(&file).arg("-C").arg(into);
    let ran = carry::output_blocking(command, &[], UNPACK_WAIT)
        .map_err(|e| format!("the artifact cannot be unpacked: {}", String::from(e)))?;
    if !ran.status.success() {
        return Err(format!("the artifact cannot be unpacked: {}", said_by(&ran.stderr)));
    }
    let program = into.join(PROGRAM);
    if program.is_file() {
        Ok(program)
    } else {
        Err(format!("the artifact's tar holds no file {PROGRAM}"))
    }
}

/// Signs the program with this identity of the keychain and the program's identifier, with `codesign` at this path, and
/// checks the signature; each run of it is given this long. A signing that does not end is said to be waiting, most
/// likely, at the keychain's dialog, and where to answer it: the check that follows uses no key.
pub(super) fn sign(codesign: &Path, identity: &str, program: &Path, limit: Duration) -> Result<(), String> {
    let run = |args: &[&str], unended: &str| -> Result<(), String> {
        let mut command = command_std(Purpose::Signing(codesign));
        command.args(args).arg(program);
        let why = |said: String| format!("the new program cannot be signed as {identity}: {said}");
        let ran = carry::output_blocking(command, &[], limit).map_err(|unrun| match unrun {
            Unrun::Timeout(said) => why(format!("{said}{unended}")),
            Unrun::Cannot(said) => why(said),
        })?;
        match ran.status.success() {
            true => Ok(()),
            false => Err(why(said_by(&ran.stderr))),
        }
    };
    run(
        &["--force", "--sign", identity, "--identifier", IDENTIFIER],
        KEYCHAIN_WAITS,
    )?;
    run(&["--verify", "--strict"], "")
}

/// What the program says to `--version`.
pub(super) fn version_of(program: &Path) -> Result<String, String> {
    let mut command = command_std(Purpose::Installed(program));
    command.arg("--version");
    let ran = carry::output_blocking(command, &[], VERSION_WAIT)
        .map_err(|e| format!("{}: the program cannot be run: {}", program.display(), String::from(e)))?;
    if !ran.status.success() {
        return Err(format!(
            "{}: `--version` failed: {}",
            program.display(),
            said_by(&ran.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&ran.stdout).trim().to_string())
}

/// Has the program check the installation, as the engine reads it as it starts, for the flows it carries. Where it
/// found a fault, the faults it said, each in a line; where it could not be run, why.
pub(super) fn check_with(program: &Path, data: &Path, settings: &Path) -> Result<(), Vec<String>> {
    let mut command = command_std(Purpose::Installed(program));
    command
        .args(["settings", "check", "--data"])
        .arg(data)
        .arg("--settings")
        .arg(settings);
    match carry::output_blocking(command, &[], CHECK_WAIT) {
        Err(e) => Err(vec![format!(
            "{}: the program cannot be run: {}",
            program.display(),
            String::from(e)
        )]),
        Ok(ran) if ran.status.success() => Ok(()),
        Ok(ran) => {
            let said = |bytes: &[u8]| -> Vec<String> {
                String::from_utf8_lossy(bytes)
                    .lines()
                    .map(str::to_string)
                    .filter(|line| !line.trim().is_empty())
                    .collect()
            };
            // The faults are on the error stream; a program that failed and said nothing there is said to have said none.
            let faults = said(&ran.stderr);
            if faults.is_empty() {
                Err(vec![format!("the check failed ({}) and said nothing", ran.status)])
            } else {
                Err(faults)
            }
        }
    }
}

/// What a program said on its error stream, as a bounded list of its lines.
fn said_by(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().collect();
    bounded(&lines, "run the program by hand to read the rest")
}

#[cfg(test)]
mod answer_tests {
    use super::*;

    #[test]
    fn a_started_engines_answers_are_read_where_they_lack_or_add_fields() {
        let built: BuiltCommit = serde_json::from_str(r#"{"commit":"8b0162944","more":1}"#).unwrap();
        assert_eq!(built.commit, "8b0162944");
        let engine: RunningScope = serde_json::from_str(r#"{"scope":{"open":[1],"held":2}}"#).unwrap();
        assert_eq!(engine.scope.open.len(), 1);
        let engine: RunningScope = serde_json::from_str("{}").unwrap();
        assert!(engine.scope.open.is_empty());
    }
}
