//! The real outside of an install: GitHub as the engine's own App, the programs the install runs, the engine on the
//! loopback address, and the files of the program.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use carry::building::{Build, Github, TAR};
use carry::programs::{Purpose, command_std};
use hyper::Method;
use tokio::runtime::Runtime;
use web::build::Built;
use web::view::Names;
use web::works::Engine;

use super::{Fetched, Outside, Started, bounded, swap};
use crate::talk;

/// What the build workflow's tar holds: the program.
const PROGRAM: &str = "wf-agents";

pub(super) struct Real {
    data: PathBuf,
    settings: PathBuf,
    /// The program that runs the command, which the install puts the new one in the place of.
    program: PathBuf,
    address: SocketAddr,
    runtime: Runtime,
    github: Github,
}

impl Real {
    /// The outside of an install of this installation: its settings read, GitHub reached as the App they name for the
    /// engine's own project. Why not, where the settings do not read or name no such project or App.
    pub(super) fn new(data: &Path, settings: &Path, program: &Path, port: u16) -> Result<Real, String> {
        // The new program has the last word on the settings, by its check. What this program reads of them is what it
        // needs to find the build: a key only the new program knows, or a value it refuses, is for that check to say, and
        // does not stop the install here. The settings are there whenever their file fits their shape.
        let reading = carry::Settings::load_reading(settings, &crate::programs());
        let Some(read) = reading.settings else {
            return Err(bounded(
                &reading.faults,
                "the settings are read as the new program reads them",
            ));
        };
        let github = Github::of_settings(&read, data, Arc::new(service::SystemClock))?;
        let runtime = (tokio::runtime::Builder::new_multi_thread().enable_all().build())
            .map_err(|e| format!("the command cannot start: {e}"))?;
        Ok(Real {
            data: data.to_path_buf(),
            settings: settings.to_path_buf(),
            program: program.to_path_buf(),
            address: SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            runtime,
            github,
        })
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

    fn check(&self, program: &Path, flows: &[String]) -> Result<(), Vec<String>> {
        check_with(program, &self.data, &self.settings, flows)
    }

    fn flows(&self) -> Result<Vec<String>, String> {
        let listed: Names =
            self.runtime
                .block_on(talk::send(self.address, Method::GET, "/api/v1/flows", None::<&()>))?;
        Ok(listed.flows.into_iter().map(|flow| flow.name).collect())
    }

    fn stop(&self) -> Result<String, String> {
        self.runtime.block_on(talk::stop(self.address, false, false))
    }

    fn rounds(&self) -> Result<Vec<String>, String> {
        self.runtime.block_on(talk::rounds_under_way(self.address))
    }

    fn put(&self, program: &Path) -> Result<PathBuf, String> {
        swap(&self.program, program, crate::COMMIT)
    }

    fn started(&self) -> Result<Started, String> {
        let built: Built = self.runtime.block_on(talk::send(
            self.address,
            Method::GET,
            "/api/v1/engine/build",
            None::<&()>,
        ))?;
        let engine: Engine =
            self.runtime
                .block_on(talk::send(self.address, Method::GET, "/api/v1/engine", None::<&()>))?;
        Ok(Started {
            commit: built.commit,
            paused: engine.paused_together.by_engine,
        })
    }
}

/// Unpacks the artifact's tar into this directory, which is new and empty and the download's own, with the system's
/// `tar` given the paths as arguments; gives the program it holds.
pub(super) fn unpack(tar: &[u8], into: &Path) -> Result<PathBuf, String> {
    let file = into.join(TAR);
    std::fs::write(&file, tar).map_err(|e| format!("{}: {e}", file.display()))?;
    let ran = command_std(Purpose::Unpack)
        .arg("-xf")
        .arg(&file)
        .arg("-C")
        .arg(into)
        .output()
        .map_err(|e| format!("`tar` cannot be run to unpack the artifact: {e}"))?;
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

/// What the program says to `--version`.
pub(super) fn version_of(program: &Path) -> Result<String, String> {
    let ran = (command_std(Purpose::Installed(program)).arg("--version").output())
        .map_err(|e| format!("{}: the program cannot be run: {e}", program.display()))?;
    if !ran.status.success() {
        return Err(format!(
            "{}: `--version` failed: {}",
            program.display(),
            said_by(&ran.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&ran.stdout).trim().to_string())
}

/// Has the program check the installation, as the engine reads it as it starts, for these flows. Where it found a
/// fault, the faults it said, each in a line; where it could not be run, why.
pub(super) fn check_with(program: &Path, data: &Path, settings: &Path, flows: &[String]) -> Result<(), Vec<String>> {
    let mut command = command_std(Purpose::Installed(program));
    command
        .args(["settings", "check", "--data"])
        .arg(data)
        .arg("--settings")
        .arg(settings);
    for flow in flows {
        command.arg("--program-flow").arg(flow);
    }
    match command.output() {
        Err(e) => Err(vec![format!("{}: the program cannot be run: {e}", program.display())]),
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
