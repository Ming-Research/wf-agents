//! One git push and one command through the same OpenSSH control socket. Only the program from main
//! and engine constants go into the remote shell command. The request travels on stdin as one line.

pub(crate) mod load;
mod record;
mod send;
pub(super) mod whole;

use record::{Record, Target};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

use serde_json::{Value, json};
use store::WorkNumber;
use tokio::time::Instant;

use super::fast::Request;
use super::{Api, Asking, Branch, Failed, GitHub, Named, Push, Verdict, fast, results, trial_branch};
use crate::git::{self, With};
use crate::held::Stop;
use crate::process;
use crate::programs::{self, Git, Purpose};
use crate::settings::Direct;

pub(super) struct Reply {
    pub status: Option<i32>,
    pub stdout: Vec<u8>,
}

pub(super) type Pending<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub(super) trait Ssh: Send + Sync {
    fn pack<'a>(
        &'a self,
        host: &'a str,
        command: &'a str,
        input: &'a [u8],
        file: std::fs::File,
        limit: Duration,
    ) -> Pending<'a, Result<(), String>>;
    fn push<'a>(&'a self, repo: &'a Path, destination: &'a str, target: &'a str, with: With) -> Pending<'a, bool>;
    fn command<'a>(&'a self, host: &'a str, command: &'a str, input: &'a [u8], limit: Duration) -> Pending<'a, Reply>;
}

pub(super) struct OpenSsh;

// The control socket lives in the owner's private ssh directory. The master outlives both clients.
// Use the same host and options for git and ssh. Git need not start an extra client to detect its variant.
const OPTIONS: &str = "-T -a -x -oBatchMode=yes -oStrictHostKeyChecking=yes -oClearAllForwardings=yes \
    -oControlMaster=auto -oControlPersist=10m -oControlPath=~/.ssh/wf-%C \
    -oConnectTimeout=5 -oServerAliveInterval=5 -oServerAliveCountMax=6";

impl OpenSsh {
    /// Where the owner's ssh agent answers. A host may take only a key the agent holds.
    fn agent() -> Option<(String, String)> {
        (programs::engine().iter())
            .find(|(name, _)| name == "SSH_AUTH_SOCK")
            .cloned()
    }

    fn transport(with: &mut With) {
        with.env.extend(Self::agent());
        with.env.push(("GIT_SSH_COMMAND".into(), format!("ssh {OPTIONS}")));
        with.env.push(("GIT_SSH_VARIANT".into(), "ssh".into()));
        with.env.push(("GIT_ALLOW_PROTOCOL".into(), "ssh".into()));
    }

    fn client(host: &str, command: &str) -> tokio::process::Command {
        let mut ssh = programs::command(Purpose::Direct);
        ssh.env_clear()
            .envs(programs::kept().iter().cloned())
            .envs(Self::agent())
            .args(OPTIONS.split_ascii_whitespace())
            .args(["--", host, command]);
        ssh
    }
}

impl Ssh for OpenSsh {
    fn pack<'a>(
        &'a self,
        host: &'a str,
        command: &'a str,
        input: &'a [u8],
        file: std::fs::File,
        limit: Duration,
    ) -> Pending<'a, Result<(), String>> {
        Box::pin(async move {
            let output = process::output_open_file(
                Self::client(host, command),
                input,
                file,
                limit + Duration::from_secs(15),
            )
            .await?;
            if !output.status.success() {
                return Err(format!("Packing on {host} failed: {}", process::tail(&output.stderr)));
            }
            Ok(())
        })
    }

    fn push<'a>(&'a self, repo: &'a Path, destination: &'a str, target: &'a str, mut with: With) -> Pending<'a, bool> {
        Box::pin(async move {
            Self::transport(&mut with);
            git::said_with(
                Git::Remote,
                repo,
                &with,
                &[
                    "push",
                    "--quiet",
                    "--no-verify",
                    "--no-follow-tags",
                    "--recurse-submodules=no",
                    destination,
                    target,
                ],
            )
            .await
            .is_ok_and(|said| said.ok)
        })
    }

    fn command<'a>(&'a self, host: &'a str, command: &'a str, input: &'a [u8], limit: Duration) -> Pending<'a, Reply> {
        Box::pin(async move {
            let ssh = Self::client(host, command);
            // The builder enforces the command limit. Allow for connection setup and the final reply.
            match process::output_open(ssh, input, limit.saturating_add(Duration::from_secs(15))).await {
                Ok(output) => Reply {
                    status: output.status.code(),
                    stdout: output.stdout,
                },
                // default: a result that never arrived is said by a status of none, which is read as unknown.
                Err(_) => Reply {
                    status: None,
                    stdout: Vec::new(),
                },
            }
        })
    }
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub(super) fn remote(program: &str, action: &str, limit: Duration) -> String {
    format!(
        "exec python3 -I -c {} {} {action} {}",
        quote(include_str!("direct.py")),
        quote(program),
        limit.as_secs_f64()
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Run,
    Whole,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Whole => "whole",
        }
    }

    pub(super) fn job(self) -> &'static str {
        if self == Self::Run { "direct" } else { self.word() }
    }
}

pub(super) struct Finished {
    pub kind: Kind,
    pub machine: String,
    pub created: u64,
    pub queued: u64,
    pub millis: u64,
    pub status: Option<i32>,
    pub results: Result<results::Run, String>,
}

/// The check waits for this machine, and is asked for again after a wait that grows. It never goes hosted: a repair
/// tried in one place and judged in another fails again.
fn waits(machine: &Direct, why: &str) -> Failed {
    let why = format!("The build machine {} {why} The check waits for it.", machine.ssh);
    // The records of a call that is held keep what kind of cause held it, and not these words.
    engine_log::say!("{why}");
    Failed::held(why, decide::Obstacle::NoRunner, None)
}

fn away(machine: &Direct) -> Failed {
    waits(machine, "could not be reached.")
}

impl<A: Api> GitHub<A> {
    /// The call the machine keeps its reply under. A reply without a verdict must not be read again, so the next try
    /// has another.
    fn call_id(&self, key: &str, unjudged: u32) -> String {
        uuid::Uuid::new_v5(&self.config.installation, format!("{key}/{unjudged}").as_bytes())
            .simple()
            .to_string()
    }

    /// The machine answered without a verdict, for a fault of its own.
    fn unjudged<T>(&self, machine: &Direct, request: Request<'_>, record: &mut Record, why: &str) -> Result<T, Failed> {
        record.call(request.asking, request.commit).unjudged += 1;
        record.save(&self.direct_dir(request.work))?;
        Err(waits(machine, why))
    }

    fn direct_call(&self, work: WorkNumber, asking: super::Asking, commit: &str) -> String {
        let name = format!("direct/{}/{}/{commit}", work.0, asking.call_name());
        uuid::Uuid::new_v5(&self.config.installation, name.as_bytes())
            .simple()
            .to_string()
    }

    /// The tool answer can be lost after the reading was saved. Use the answer saved before that
    /// reading. Even an old reading without its answer takes precedence over a second run.
    pub(super) fn recorded_answer(&self, work: WorkNumber, asking: Asking, stop: &Stop) -> Option<String> {
        let read = stop.direct_reading(asking)?;
        let passed = read.jobs.iter().find(|job| job.name == Kind::Run.job())?.passed;
        let call = self.direct_call(work, asking, &read.commit);
        let path = self.direct_dir(work).join("answers").join(call);
        // default: without the saved words the recorded verdict is given with the reason they cannot be read.
        Some(std::fs::read_to_string(path).unwrap_or_else(|why| {
            let verdict = match passed {
                Some(true) => "passed",
                Some(false) => "failed",
                None => "had no verdict",
            };
            format!(
                "The recorded direct check of {} {verdict}. Its full answer is unavailable: {why}",
                read.commit
            )
        }))
    }

    fn work_input(&self, work: WorkNumber) -> Value {
        let repository = &self
            .project
            .github
            .as_ref()
            .expect("a direct machine belongs to a GitHub project")
            .repository;
        json!({
            "repository": format!("wf-checks/{repository}.git"),
            "installation": self.config.installation.to_string(),
            "work": work.0,
        })
    }

    /// Save the destination before pushing so cleanup survives a lost reply.
    async fn send_build(
        &self,
        machine: &Direct,
        command: &str,
        request: Request<'_>,
        record: &mut Record,
        input: &Value,
        with: With,
    ) -> Result<bool, Failed> {
        let repository = input["repository"].as_str().expect("repository path");
        let destination = format!("{}:{repository}", machine.ssh);
        record.targets.insert(
            destination.clone(),
            Target {
                machine: machine.clone(),
                command: command.into(),
                repository: repository.into(),
            },
        );
        record.save(&self.direct_dir(request.work))?;
        let commit = request.commit;
        let target = format!(
            "+{commit}:refs/wf/{}/{}/{}",
            self.config.installation, request.work.0, commit
        );
        Ok(self.ssh.push(&self.project.repo, &destination, &target, with).await)
    }

    /// What a batch's agent names, on the machine alone.
    pub(super) async fn direct(
        &self,
        machine: &Direct,
        request: Request<'_>,
        named: &Named,
        stop: &Stop,
        tell: impl FnOnce(Vec<String>) -> String,
    ) -> Result<String, Failed> {
        let ci = request.given.ci.as_ref().ok_or("Missing direct command")?;
        let command = ci.fast.direct.as_deref().ok_or("Missing direct command")?;
        // What it names may take as long as the batch's whole check.
        let whole = ci.full.whole.as_ref().ok_or("Missing whole workflows")?;
        let limit = flow::agents::span(&whole.too_long)?;
        let budget = limit.as_secs();
        let waiting = Instant::now();
        let created = self.config.machines.now()?.0;
        let _writer = self.config.machines.writer(request.work).await;
        let dir = self.direct_dir(request.work);
        let mut record = Record::read(&dir)?;
        let Some((placed, _)) = self.config.machines.direct(machine, stop).await? else {
            return Err(away(machine));
        };
        let queued = waiting.elapsed().as_millis() as u64;
        let started = Instant::now();
        let running = self.config.machines.monitor.running(
            &machine.ssh,
            service::machine::Kind::Named,
            request.work,
            created,
            queued,
        );
        let commit = request.commit;
        self.refuses_not_by(commit).await?;
        let (with, base) = tokio::try_join!(Self::network_of(&self.project.repo, None), async {
            self.base_read(commit).await.map_err(Failed::from)
        })?;
        let mut input = self.work_input(request.work);
        let answer = self.direct_call(request.work, request.asking, commit);
        let call = self.call_id(&answer, record.call(request.asking, commit).unjudged);
        if !self
            .send_build(machine, command, request, &mut record, &input, with)
            .await?
        {
            placed.answered(false);
            return Err(away(machine));
        }
        input["commit"] = json!(commit);
        input["call"] = json!(call);
        input["base"] = json!(base.commit);
        input["tests"] = json!(named.tests.iter().map(|s| s.trim()).collect::<Vec<_>>());
        input["checks"] = json!(named.checks);
        input["seconds"] = json!(budget);
        input["test_seconds"] = json!(stop.test_seconds());
        let reply = self
            .ssh
            .command(
                &machine.ssh,
                &remote(command, Kind::Run.word(), limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        let millis = started.elapsed().as_millis() as u64;
        let results = results::direct(reply.stdout, &call, commit);
        let reached = !matches!(reply.status, None | Some(255)) || results.is_ok();
        placed.answered(reached);
        if !reached {
            return Err(away(machine));
        }
        // The time limit is the command's answer, whatever it printed.
        if let Err(why) = &results
            && reply.status != Some(124)
        {
            let why = format!("gave no readable answer. {why}");
            return self.unjudged(machine, request, &mut record, &why);
        }
        let finished = Finished {
            kind: Kind::Run,
            machine: placed.machine().into(),
            created,
            queued,
            millis,
            status: reply.status,
            results,
        };
        drop(placed);
        let (said, reading) = self.direct_report(request, named, stop, base, budget, finished)?;
        let said = tell(vec![said]);
        record::replace(&dir.join("answers"), &answer, named.with_lock(said.clone()).as_bytes())?;
        drop(running);
        stop.timed(reading);
        Ok(said)
    }

    /// The full workflows on the work's own commit, against its own base. Each picks what it checks by the paths the work
    /// changed. What fails on the base as well is not the work's, and the batch checks it again on the newest main.
    pub(super) async fn check_reach(
        &self,
        branch: &Branch<'_>,
        commit: &str,
        workflows: &[String],
        asking: Asking,
        stop: &Stop,
    ) -> Result<Option<Verdict>, Failed> {
        git::configuration(&self.project, branch.place).await?;
        let given = self.given();
        let base = self.base_read(commit).await?;
        let request = Request {
            work: branch.work,
            commit,
            asking,
            again: 0,
            runs: fast::Runs::Precheck,
            given: &given,
            lot_input: None,
            reads: None,
        };
        let trying = trial_branch(branch, asking);
        self.push_to(commit, &format!("refs/heads/{trying}"), Push::Advance)
            .await?;
        let judged = self.judge_to_the_end(workflows.to_vec(), request, &base.commit, stop);
        let Some(judged) = judged.await? else { return Ok(None) };
        // default: the work sweeps any trial branch left behind when it ends.
        let _ = self.api.delete(&trying).await;
        Ok(Some(judged.verdict))
    }

    pub(super) async fn remove_direct(&self, work: WorkNumber) -> Result<(), String> {
        let limit = Duration::from_secs(60);
        tokio::time::timeout(limit, self.remove_targets(work, limit))
            .await
            .map_err(|_| format!("removing {work}'s direct builds took over a minute"))?
    }

    async fn remove_targets(&self, work: WorkNumber, limit: Duration) -> Result<(), String> {
        let _writer = self.config.machines.writer(work).await;
        let dir = self.direct_dir(work);
        let mut record = Record::read(&dir)?;
        record.ending(&dir)?;
        if record.targets.is_empty() {
            return Ok(());
        }
        let answers = dir.join("answers");
        if let Err(why) = std::fs::remove_dir_all(&answers)
            && why.kind() != std::io::ErrorKind::NotFound
        {
            engine_log::say!("could not remove {}: {why}", answers.display());
        }
        let removals = record.targets.iter().map(|(key, target)| async move {
            let _slot = self
                .config
                .machines
                .removal(&target.machine)
                .await
                .map_err(|why| why.to_string())?;
            let input = json!({
                "repository": target.repository,
                "installation": self.config.installation.to_string(),
                "work": work.0,
            });
            let reply = self
                .ssh
                .command(
                    &target.machine.ssh,
                    &remote(&target.command, "remove", limit),
                    format!("{input}\n").as_bytes(),
                    limit,
                )
                .await;
            Ok::<_, String>((key.clone(), reply.status == Some(0)))
        });
        for reply in futures_util::future::join_all(removals).await {
            let (key, removed) = reply?;
            if removed {
                record.targets.remove(&key);
            }
        }
        record.ending(&dir)?;
        if record.targets.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "removal of {work} was not confirmed by {:?}",
                record.targets.keys()
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_and_the_command_share_one_persistent_ssh_socket() {
        let mut with = With::default();
        OpenSsh::transport(&mut with);
        let ssh = OpenSsh::client("builder", "one command");
        let args: Vec<_> = ssh.as_std().get_args().map(|s| s.to_str().unwrap()).collect();
        let (options, command) = args.split_at(args.len() - 3);
        assert_eq!(command, ["--", "builder", "one command"]);
        assert!(options.contains(&"-oControlMaster=auto"));
        assert!(options.contains(&"-oControlPersist=10m"));
        assert!(options.contains(&"-oControlPath=~/.ssh/wf-%C"));
        assert!(
            with.env
                .contains(&("GIT_SSH_COMMAND".into(), format!("ssh {}", options.join(" "))))
        );
        assert!(with.env.contains(&("GIT_SSH_VARIANT".into(), "ssh".into())));
        // Both reach the agent the engine was started with, if any.
        let agent = OpenSsh::agent();
        let given = (ssh.as_std().get_envs()).find(|(name, _)| *name == "SSH_AUTH_SOCK");
        assert_eq!(
            given.and_then(|(_, value)| value?.to_str()),
            agent.as_ref().map(|(_, value)| value.as_str())
        );
        assert_eq!(
            with.env.iter().find(|(name, _)| name == "SSH_AUTH_SOCK"),
            agent.as_ref()
        );
    }
}
