//! One send per project. Promotion replaces the request. The watch of main alone writes its answer.
//! Neither the machine's work lock nor the repository lock is held across a transfer.
use super::super::api::{Artifact, Listed};
use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

const PART: u64 = 1_900_000_000;
const POLL: Duration = Duration::from_secs(30);

#[derive(Serialize, Deserialize)]
struct SendBuild {
    host: String,
    command: String,
    workflow: String,
    input: Value,
}

#[derive(Serialize, Deserialize)]
struct Attempt {
    call: String,
    /// None after a failed run has been reported and before a retry is dispatched.
    at: Option<u64>,
    previous: Option<u64>,
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn save(dir: &Path, name: &str, value: &impl Serialize) -> Result<(), String> {
    record::replace(dir, name, &serde_json::to_vec(value).map_err(|e| e.to_string())?)
}

impl<A: Api> GitHub<A> {
    fn sends(&self) -> PathBuf {
        let id = uuid::Uuid::new_v5(&self.config.installation, self.api.repository().as_bytes());
        self.config.direct_dir.join(format!("build-{id}"))
    }

    pub(super) fn offer_build(&self, target: &Target, workflow: &str, input: Value) -> Result<(), String> {
        let request = SendBuild {
            host: target.machine.ssh.clone(),
            command: target.command.clone(),
            workflow: workflow.into(),
            input,
        };
        save(&self.sends(), "request", &request)?;
        self.promoted.notify_one();
        Ok(())
    }

    pub(in crate::host::github) async fn follow_builds(&self) {
        let mut delay = 60;
        loop {
            let wait = tokio::select! {
                biased;
                () = self.promoted.notified() => { delay = 60; continue; }
                result = self.send_latest() => match result {
                    Ok(None) => { self.promoted.notified().await; delay = 60; continue; }
                    Ok(Some(wait)) => wait,
                    Err(why) => {
                        engine_log::say!("Sending the build of {} failed: {why}. Trying again in {delay} seconds.", self.api.repository());
                        let wait = Duration::from_secs(delay);
                        delay = (delay * 2).min(3600);
                        wait
                    }
                }
            };
            tokio::select! {
                () = self.promoted.notified() => delay = 60,
                () = tokio::time::sleep(wait) => {},
            }
        }
    }

    /// Read GitHub before sending. A stop can lose the dispatch reply, or the receiver can have
    /// finished and deleted its draft before the watch sees the run.
    pub(in crate::host::github) async fn send_latest(&self) -> Result<Option<Duration>, String> {
        let dir = self.sends();
        let Some(request) = read::<SendBuild>(&dir.join("request"))? else {
            return Ok(None);
        };
        // Cancellation or a crash during an upload can leave the numbered part on disk.
        let parts = dir.join("parts");
        if parts.try_exists().map_err(|e| e.to_string())? {
            fs::remove_dir_all(&parts).map_err(|e| e.to_string())?;
        }
        let commit = request.input["commit"].as_str().ok_or("Missing build commit")?;
        if read::<String>(&dir.join("done"))?.as_deref() == Some(commit) {
            return Ok(None);
        }
        let prefix = format!("wf-build-{}-", self.config.installation.simple());
        let id = self.call_id(&format!("send/{}/{commit}", self.api.repository()), 0);
        let tag = format!("{prefix}{id}");
        let call = format!("{}-{id}", self.config.installation.simple());
        let main = &self.project.main;
        let done = || save(&dir, "done", &commit).map(|()| None);
        if self.api.branch_head(main).await? != commit {
            self.api.clear_builds(&prefix).await?;
            return done();
        }
        let Listed::Runs { runs, .. } = self.api.runs(&request.workflow, main, None).await? else {
            return Err("Missing list of runs".into());
        };
        let last = runs
            .iter()
            .find(|r| r.source.as_deref() == Some(commit) && r.title.split_whitespace().any(|word| word == call));
        if let Some(run) = last {
            if !run.completed {
                return Ok(Some(POLL));
            }
            if run.conclusion.as_deref() == Some("success") {
                self.api.clear_builds(&prefix).await?;
                return done();
            }
        }
        let previous = last.map(|r| r.id);
        if let Some(asked) = read::<Attempt>(&dir.join("dispatch"))?
            && asked.call == call
        {
            if let Some(run) = last
                && previous != asked.previous
            {
                self.api.clear_builds(&prefix).await?;
                save(
                    &dir,
                    "dispatch",
                    &Attempt {
                        call,
                        previous,
                        at: None,
                    },
                )?;
                return Err(format!("The receiver did not succeed: {}", run.url));
            }
            if let Some(at) = asked.at
                && self.config.machines.now()?.0.saturating_sub(at) < self.tuned().start.as_millis() as u64
            {
                return Ok(Some(POLL));
            }
        }
        self.api.clear_builds(&prefix).await?;
        let Some(file) = self.pack(&request, &dir).await? else {
            return done();
        };
        if self.api.branch_head(main).await? != commit {
            return done();
        }
        fs::create_dir(&parts).map_err(|e| e.to_string())?;
        let release = self.api.draft_build(&tag, commit).await?;
        let digest = match self.upload_parts(file, &parts, &tag, PART).await {
            Ok(digest) => digest,
            Err(why) => {
                self.api.clear_builds(&prefix).await?;
                return Err(why);
            }
        };
        if self.api.branch_head(main).await? != commit {
            self.api.clear_builds(&prefix).await?;
            return done();
        }
        let inputs = [
            ("call".into(), call.clone()),
            ("commit".into(), commit.into()),
            ("release".into(), release.to_string()),
            ("sha256".into(), digest),
        ];
        save(
            &dir,
            "dispatch",
            &Attempt {
                call,
                previous,
                at: Some(self.config.machines.now()?.0),
            },
        )?;
        if let Err(failed) = self.api.dispatch(&request.workflow, main, &inputs).await {
            // A lost reply can mean the run is already using the draft.
            if failed.http.is_some_and(|http| (400..500).contains(&http.status)) {
                self.api.clear_builds(&prefix).await?;
            }
            return Err(failed.why);
        }
        Ok(Some(POLL))
    }

    async fn pack(&self, request: &SendBuild, dir: &Path) -> Result<Option<fs::File>, String> {
        let mut input = request.input.clone();
        input["caches"] = json!(self.api.cache_keys(&self.project.main).await?);
        let limit = Duration::from_secs(60);
        let reply = self
            .ssh
            .command(
                &request.host,
                &remote(&request.command, "index", limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        if reply.status != Some(0) {
            return Err(format!("Cannot choose the build on {}", request.host));
        }
        let choice: Value = serde_json::from_slice(&reply.stdout).map_err(|e| e.to_string())?;
        if choice["skip"] == true {
            return Ok(None);
        }
        let mut input = request.input.clone();
        input["index"] = Value::Null;
        if let (Some(run), Some(name)) = (choice["run"].as_u64(), choice["artifact"].as_str()) {
            input["artifact"] = json!(name);
            match self.api.artifact(run, name).await {
                Ok(Some(artifacts)) => input["index"] = json!(index(artifacts, name)?),
                // A deleted run or expired artifact leaves no index. Ask for a whole build.
                Ok(None) => {}
                Err(e) if e.http.is_some_and(|http| matches!(http.status, 404 | 410)) => {}
                Err(e) => return Err(e.why),
            }
        } else if choice != json!({}) {
            return Err("Invalid build index request".into());
        }
        let file = tempfile::tempfile_in(dir).map_err(|e| e.to_string())?;
        let limit = Duration::from_secs(600);
        self.ssh
            .pack(
                &request.host,
                &remote(&request.command, "pack", limit),
                format!("{input}\n").as_bytes(),
                file.try_clone().map_err(|e| e.to_string())?,
                limit,
            )
            .await?;
        Ok(Some(file))
    }

    async fn upload_parts(&self, file: fs::File, dir: &Path, tag: &str, limit: u64) -> Result<String, String> {
        let mut file = tokio::fs::File::from_std(file);
        file.rewind().await.map_err(|e| e.to_string())?;
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 1024 * 1024];
        let mut left = file.metadata().await.map_err(|e| e.to_string())?.len();
        if left == 0 {
            return Err("Empty build".into());
        }
        let mut number = 0;
        while left > 0 {
            let path = dir.join(format!("part-{number:06}"));
            let mut part = tokio::fs::File::create(&path).await.map_err(|e| e.to_string())?;
            let mut bytes = left.min(limit);
            left -= bytes;
            while bytes > 0 {
                let n = bytes.min(buffer.len() as u64) as usize;
                file.read_exact(&mut buffer[..n]).await.map_err(|e| e.to_string())?;
                hash.update(&buffer[..n]);
                part.write_all(&buffer[..n]).await.map_err(|e| e.to_string())?;
                bytes -= n as u64;
            }
            part.flush().await.map_err(|e| e.to_string())?;
            let result = self.api.upload_build(tag, &path).await;
            fs::remove_file(&path).map_err(|e| e.to_string())?;
            result?;
            number += 1;
        }
        Ok(format!("{:x}", hash.finalize()))
    }
}

fn index(artifacts: Vec<Artifact>, name: &str) -> Result<String, String> {
    let mut matching = artifacts.into_iter().filter(|a| a.name == name);
    let mut artifact = matching.next().ok_or("Missing index artifact")?;
    if artifact.taken.copies != 1 || matching.next().is_some() || artifact.files.len() != 1 {
        return Err("Ambiguous build index".into());
    }
    String::from_utf8(artifact.files.remove(0).1).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::github::tests::Hub;
    use std::io::Write;

    #[tokio::test]
    async fn each_part_fits_and_the_digest_covers_the_join() {
        let hub = Hub::new();
        let dir = tempfile::tempdir().unwrap();
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"abcde").unwrap();
        hub.github().draft_build("draft", &hub.main_on_github()).await.unwrap();
        let hash = hub.host.upload_parts(file, dir.path(), "draft", 2).await.unwrap();
        assert_eq!(hash, format!("{:x}", Sha256::digest(b"abcde")));
        assert_eq!(
            hub.github().build_parts(),
            vec![b"ab".to_vec(), b"cd".to_vec(), b"e".to_vec()]
        );
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }
}
