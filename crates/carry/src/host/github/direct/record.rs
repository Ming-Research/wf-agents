//! The work's dispatch record lives in the engine's data directory, outside the worktree.
//! Only the holder of Machines::writer replaces it. A restart sees the old file or the new one.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Api, Direct, GitHub, WorkNumber};
use crate::host::Asking;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Record {
    calls: BTreeMap<String, Call>,
    #[serde(default)]
    pub whole: Option<super::whole::Saved>,
    /// The commit whose last whole check ran out of time and named no failure.
    #[serde(default)]
    pub timed_out: Option<String>,
    pub targets: BTreeMap<String, Target>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Target {
    pub machine: Direct,
    pub command: String,
    pub repository: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Call {
    pub commit: String,
    /// How many replies of the machine to this call had no verdict.
    #[serde(default)]
    pub unjudged: u32,
}

pub(super) fn read<T: serde::de::DeserializeOwned + Default>(file: &Path) -> Result<T, String> {
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

pub(super) fn save(dir: &Path, name: &str, value: &impl Serialize) -> Result<(), String> {
    replace(dir, name, &serde_json::to_vec(value).map_err(|e| e.to_string())?)
}

impl Record {
    pub fn read(dir: &Path) -> Result<Self, String> {
        read(&dir.join("requests.json"))
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        save(dir, "requests.json", self)
    }

    pub fn call(&mut self, asking: Asking, commit: &str) -> &mut Call {
        self.calls.entry(asking.call_name()).or_insert_with(|| Call {
            commit: commit.into(),
            unjudged: 0,
        })
    }

    pub fn ending(&mut self, dir: &Path) -> Result<(), String> {
        self.calls.clear();
        self.whole = None;
        self.timed_out = None;
        if !self.targets.is_empty() {
            return self.save(dir);
        }
        match fs::remove_dir_all(dir) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", dir.display())),
        }
    }
}

pub(super) fn replace(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(bytes)?;
        temp.persist(dir.join(name))?;
        Ok(())
    };
    write().map_err(|e| format!("{}: {e}", dir.join(name).display()))
}

impl<A: Api> GitHub<A> {
    pub(super) fn direct_dir(&self, work: WorkNumber) -> PathBuf {
        self.config.direct_dir.join(work.0.to_string())
    }

    /// The commit an earlier try of this call ran on.
    pub(in crate::host::github) fn earlier_direct(
        &self,
        work: WorkNumber,
        asking: Asking,
    ) -> Result<Option<String>, String> {
        let kept = Record::read(&self.direct_dir(work))?.calls.remove(&asking.call_name());
        Ok(kept.map(|call| call.commit))
    }
}
