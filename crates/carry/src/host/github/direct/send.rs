//! One send per project. Promotion replaces the request. The watch of main alone writes its answer.
//! Neither the machine's work lock nor the repository lock is held across a transfer.
use super::super::api::{Artifact, DispatchInputs, DispatchReceipt, Jobs, One, Outcome, Run, RunAt};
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
enum End {
    Kept,
    Refused,
    Skipped,
    Superseded,
    Unresolved(String),
}

#[derive(Default, Serialize, Deserialize)]
struct Transfer {
    call: String,
    commit: String,
    work: u64,
    creating: Option<u64>,
    release: Option<u64>,
    digest: Option<String>,
    asked: Option<u64>,
    run: Option<u64>,
    failures: u32,
    end: Option<End>,
}

impl Transfer {
    fn tag(&self) -> String {
        format!("wf-build-{}", self.call)
    }

    fn matches(&self, run: &Run, release: &str) -> bool {
        run.source.as_deref() == Some(self.commit.as_str())
            && run.title.split_whitespace().any(|word| word == self.call)
            && run.title.split_whitespace().any(|word| word == release)
    }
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
    pub(in crate::host::github) fn sends(&self) -> PathBuf {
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

    pub(in crate::host::github) async fn follow_builds(&self, observe: crate::host::Observe) {
        loop {
            let delay = tokio::select! {
                biased;
                () = self.promoted.notified() => continue,
                result = self.send_latest(&observe) => match result {
                    Ok(None) => { self.promoted.notified().await; continue; }
                    Ok(Some(wait)) => wait,
                    Err(why) => {
                        // No outside call can proceed without its record.
                        engine_log::say!("Cannot keep the build transfer of {}: {why}", self.api.repository());
                        Duration::from_millis(decide::run::LONGEST_WAIT)
                    }
                }
            };
            tokio::select! {
                () = self.promoted.notified() => {},
                () = tokio::time::sleep(delay) => {},
            }
        }
    }

    pub(in crate::host::github) async fn send_latest(
        &self,
        observe: &(dyn Fn(WorkNumber, String, String) + Send + Sync),
    ) -> Result<Option<Duration>, String> {
        let dir = self.sends();
        let Some(request) = read::<SendBuild>(&dir.join("request"))? else {
            return Ok(None);
        };
        let commit = request.input["commit"].as_str().ok_or("Missing build commit")?;
        let work = request.input["work"].as_u64().ok_or("Missing batch work")?;
        let call = request.input["call"].as_str().ok_or("Missing machine call")?;
        let mut effect = read::<Transfer>(&dir.join("transfer"))?.unwrap_or_default();
        let superseded = effect.call != call && !effect.call.is_empty() && effect.end.is_none();
        if effect.call != call && !superseded {
            effect = Transfer {
                call: call.to_string(),
                commit: commit.to_string(),
                work,
                ..Transfer::default()
            };
            save(&dir, "transfer", &effect)?;
        }
        if effect.end.is_some() {
            return Ok(None);
        }
        let step = if superseded {
            self.discard(&mut effect, &dir)
                .await
                .map(|gone| gone.then_some(End::Superseded))
        } else {
            self.advance(&request, &dir, &mut effect).await
        };
        let delay = match step {
            Ok(Some(end)) => {
                effect.end = Some(end);
                None
            }
            // The calls that change a draft or a run already saved their numbers.
            Ok(None) => return Ok(Some(POLL)),
            Err(why) => {
                effect.failures += 1;
                engine_log::say!(
                    "Sending the build of {} at {} failed: {why}",
                    self.api.repository(),
                    effect.commit
                );
                if effect.failures > decide::run::PASSING {
                    let mut text = format!(
                        "The build of {} remains undelivered after {} failures. {why}",
                        effect.commit, effect.failures
                    );
                    match self.discard(&mut effect, &dir).await {
                        Ok(true) => {}
                        Ok(false) => text.push_str(" Draft creation is still uncertain."),
                        Err(e) => text.push_str(&format!(" Draft cleanup failed: {e}")),
                    }
                    observe(
                        WorkNumber(effect.work),
                        "Could not deliver the batch build".into(),
                        text.clone(),
                    );
                    effect.end = Some(End::Unresolved(text));
                    None
                } else {
                    Some(Duration::from_millis(decide::run::wait(effect.failures)))
                }
            }
        };
        save(&dir, "transfer", &effect)?;
        Ok(if superseded && delay.is_none() {
            Some(Duration::ZERO)
        } else {
            delay
        })
    }

    // A lost POST may still create the draft. Give it the same visibility
    // interval as a dispatch. Only recover this exact tag and App.
    async fn recover_draft(&self, effect: &mut Transfer, dir: &Path) -> Result<bool, String> {
        let tag = effect.tag();
        if let Some(at) = effect.creating {
            effect.release = self.api.find_build(&tag, &effect.commit, self.tuned().app_id).await?;
            if effect.release.is_none() && self.wait_for_listing(at)? {
                return Ok(false);
            }
            effect.creating = None;
            save(dir, "transfer", effect)?;
        }
        Ok(true)
    }

    async fn discard(&self, effect: &mut Transfer, dir: &Path) -> Result<bool, String> {
        remove_parts(dir)?;
        if !self.recover_draft(effect, dir).await? {
            return Ok(false);
        }
        if let Some(id) = effect.release {
            self.api.clear_build(&effect.tag(), id).await?;
        }
        Ok(true)
    }

    fn wait_for_listing(&self, at: u64) -> Result<bool, String> {
        Ok(self.config.machines.now()?.0.saturating_sub(at) < self.tuned().start.as_millis() as u64)
    }

    async fn advance(&self, request: &SendBuild, dir: &Path, effect: &mut Transfer) -> Result<Option<End>, String> {
        let main = &self.project.main;
        let parts = dir.join("parts");
        if self.api.branch_head(main).await? != effect.commit {
            return Ok(self.discard(effect, dir).await?.then_some(End::Superseded));
        }
        if effect.digest.is_none() {
            if effect.run.is_some() {
                // A failed receiver may already have deleted its draft.
                if !self.discard(effect, dir).await? {
                    return Ok(None);
                }
                effect.release = None;
                effect.run = None;
                effect.asked = None;
            }
            if !self.recover_draft(effect, dir).await? {
                return Ok(None);
            }
            let tag = effect.tag();
            let (file, sent) = if let Some(id) = effect.release {
                // A stop can lose even the reply to the last part. The receiver
                // checks the digest over the joined bytes before using them.
                let sent = self.api.uploaded_parts(&tag, id).await?;
                let file = fs::File::open(parts.join("pack")).map_err(|e| e.to_string())?;
                (file, sent)
            } else {
                remove_parts(dir)?;
                fs::create_dir(&parts).map_err(|e| e.to_string())?;
                let Some(file) = self.pack(request, &parts).await? else {
                    remove_parts(dir)?;
                    return Ok(Some(End::Skipped));
                };
                if self.api.branch_head(main).await? != effect.commit {
                    remove_parts(dir)?;
                    return Ok(Some(End::Superseded));
                }
                effect.creating = Some(self.config.machines.now()?.0);
                save(dir, "transfer", effect)?;
                effect.release = Some(self.api.draft_build(&tag, &effect.commit).await?);
                effect.creating = None;
                save(dir, "transfer", effect)?;
                (file, Vec::new())
            };
            effect.digest = Some(self.upload_parts(file, &parts, &tag, PART, &sent).await?);
            save(dir, "transfer", effect)?;
        }
        if effect.asked.is_none() {
            remove_parts(dir)?;
            if self.api.branch_head(main).await? != effect.commit {
                return Ok(self.discard(effect, dir).await?.then_some(End::Superseded));
            }
        }
        let release = effect.release.ok_or("Missing build draft")?.to_string();
        if effect.run.is_none()
            && let Some(at) = effect.asked
        {
            let window = self
                .api
                .runs_since(&request.workflow, main, at.saturating_sub(60_000))
                .await?;
            if let Some(run) = window.runs.iter().find(|r| effect.matches(r, &release)) {
                effect.run = Some(run.id);
                save(dir, "transfer", effect)?;
            } else if !window.complete {
                return Err("The list of possible receivers is incomplete".into());
            } else if self.wait_for_listing(at)? {
                return Ok(None);
            } else {
                effect.asked = None;
                return Err("GitHub did not list the receiver".into());
            }
        }
        if let Some(id) = effect.run {
            let One::Run { run, .. } = self.api.one_run(id.into(), None).await? else {
                return Err("Missing receiver run".into());
            };
            if !effect.matches(&run, &release) {
                return Err("The recorded receiver does not match the transfer".into());
            }
            if !run.completed {
                return Ok(None);
            }
            if run.conclusion.as_deref() != Some("success") {
                effect.digest = None;
                return Err(format!("The receiver did not succeed: {}", run.url));
            }
            let at = RunAt {
                id,
                attempt: run.attempt,
            };
            let Jobs::Listed { jobs, .. } = self.api.jobs(at, None).await? else {
                return Err("Missing receiver jobs".into());
            };
            let mut results = jobs
                .iter()
                .flat_map(|job| &job.steps)
                .filter(|s| s.outcome == Outcome::Passed)
                .filter_map(|s| match s.name.as_str() {
                    "Build kept" => Some(End::Kept),
                    "Build refused" => Some(End::Refused),
                    _ => None,
                });
            let end = results.next().ok_or("The receiver gave no result")?;
            if results.next().is_some() {
                return Err("The receiver gave conflicting results".into());
            }
            return Ok(Some(end));
        }
        let inputs = [
            ("call".into(), effect.call.clone()),
            ("commit".into(), effect.commit.clone()),
            ("release".into(), release),
            ("sha256".into(), effect.digest.clone().ok_or("Missing build digest")?),
        ];
        effect.asked = Some(self.config.machines.now()?.0);
        save(dir, "transfer", effect)?;
        match self
            .api
            .dispatch_request(&request.workflow, main, DispatchInputs::new(&inputs), true)
            .await
        {
            Ok(DispatchReceipt::Run(id)) => {
                effect.run = Some(id);
                save(dir, "transfer", effect)?;
            }
            Ok(DispatchReceipt::NoDetails | DispatchReceipt::InvalidDetails) => {}
            Err(failed) => {
                if failed.http.is_some_and(|http| (400..500).contains(&http.status)) {
                    effect.asked = None;
                }
                return Err(failed.why);
            }
        }
        Ok(None)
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
        let file = fs::File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(dir.join("pack"))
            .map_err(|e| e.to_string())?;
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

    async fn upload_parts(
        &self,
        file: fs::File,
        dir: &Path,
        tag: &str,
        limit: u64,
        sent: &[String],
    ) -> Result<String, String> {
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
            let name = format!("part-{number:06}");
            let path = dir.join(&name);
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
            let result = if sent.contains(&name) {
                Ok(())
            } else {
                self.api.upload_build(tag, &path).await
            };
            fs::remove_file(&path).map_err(|e| e.to_string())?;
            result?;
            number += 1;
        }
        Ok(format!("{:x}", hash.finalize()))
    }
}

fn remove_parts(dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir.join("parts")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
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
        let first = dir.path().join("part-000000");
        fs::write(&first, b"ab").unwrap();
        hub.github().upload_build("draft", &first).await.unwrap();
        let sent = hub.github().uploaded_parts("draft", 21).await.unwrap();
        let hash = hub
            .host
            .upload_parts(file, dir.path(), "draft", 2, &sent)
            .await
            .unwrap();
        assert_eq!(hash, format!("{:x}", Sha256::digest(b"abcde")));
        assert_eq!(
            hub.github().build_parts(),
            vec![b"ab".to_vec(), b"cd".to_vec(), b"e".to_vec()]
        );
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }
}
