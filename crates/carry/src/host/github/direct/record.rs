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
    pub targets: BTreeMap<String, Target>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Target {
    pub machine: Direct,
    pub command: String,
    pub repository: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub(in crate::host::github) struct Call {
    pub commit: String,
    pub hosted: Option<String>,
    /// Why the first reach attempt gave no verdict on this commit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unjudged: Option<String>,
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

    pub fn call(&mut self, asking: Asking, commit: &str) -> &mut Call {
        self.calls.entry(asking.call_name()).or_insert_with(|| Call {
            commit: commit.into(),
            hosted: None,
            unjudged: None,
        })
    }

    pub fn ending(&mut self, dir: &Path) -> Result<(), String> {
        self.calls.clear();
        self.whole = None;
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

    /// Save the first reason before dispatch, so a restart follows the same second attempt.
    pub(super) async fn retry_reach(
        &self,
        request: super::Request<'_>,
        workflow: &str,
        why: &str,
    ) -> Result<(), String> {
        let _writer = self.config.machines.writer(request.work).await;
        let dir = self.direct_dir(request.work);
        let mut record = Record::read(&dir)?;
        let call = record.call(request.asking, request.commit);
        call.hosted = Some(workflow.into());
        call.unjudged = Some(why.into());
        record.save(&dir)
    }

    pub(in crate::host::github) fn earlier_direct(
        &self,
        work: WorkNumber,
        asking: Asking,
    ) -> Result<Option<Call>, String> {
        Ok(Record::read(&self.direct_dir(work))?.calls.remove(&asking.call_name()))
    }
}
