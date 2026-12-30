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
    last: u64,
    calls: BTreeMap<String, Attempt>,
    pub targets: BTreeMap<String, Target>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Target {
    pub machine: Direct,
    pub command: String,
    pub repository: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub(in crate::host::github) struct Attempt {
    pub number: u64,
    pub commit: String,
    pub hosted: Option<String>,
}

impl Record {
    pub fn read(dir: &Path) -> Result<Self, String> {
        let file = dir.join("requests.json");
        match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        replace(
            dir,
            "requests.json",
            &serde_json::to_vec(self).map_err(|e| e.to_string())?,
        )
    }

    pub fn attempt(&mut self, asking: Asking, commit: &str) -> &mut Attempt {
        self.calls.entry(asking.call_name()).or_insert_with(|| {
            self.last += 1;
            Attempt {
                number: self.last,
                commit: commit.into(),
                hosted: None,
            }
        })
    }

    pub fn ending(&mut self) -> u64 {
        self.calls.clear();
        self.last += 1;
        self.last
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

    pub(in crate::host::github) fn earlier_direct(
        &self,
        work: WorkNumber,
        asking: Asking,
    ) -> Result<Option<Attempt>, String> {
        Ok(Record::read(&self.direct_dir(work))?.calls.remove(&asking.call_name()))
    }
}
