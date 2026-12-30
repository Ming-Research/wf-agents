//! One git push and one command through the same OpenSSH control socket. Only the program from main
//! and engine constants go into the remote shell command. The request travels on stdin as one line.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

use flow::agents::CiFast;
use serde_json::{Value, json};
use store::WorkNumber;
use tokio::time::Instant;

use super::fast::Request;
use super::{Api, Failed, GitHub, Named, results};
use crate::git::{self, With};
use crate::held::Stop;
use crate::process;
use crate::programs::{self, Git, Purpose};
use crate::settings::Direct;

pub(super) enum Answer {
    Done(String),
    Hosted(Option<String>),
}

pub(super) struct Reply {
    pub status: Option<i32>,
    pub stdout: Vec<u8>,
}

pub(super) type Pending<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub(super) trait Ssh: Send + Sync {
    fn push<'a>(&'a self, repo: &'a Path, destination: &'a str, target: &'a str, with: With) -> Pending<'a, bool>;
    fn command<'a>(&'a self, host: &'a str, command: &'a str, input: &'a [u8], limit: Duration) -> Pending<'a, Reply>;
}

pub(super) struct OpenSsh;

// The control socket lives in the owner's private ssh directory. The master outlives both clients.
// Use the same host and options for git and ssh. Git need not start an extra client to detect its variant.
const OPTIONS: &str = "-T -a -x -oBatchMode=yes -oStrictHostKeyChecking=yes -oClearAllForwardings=yes \
    -oControlMaster=auto -oControlPersist=10m -oControlPath=~/.ssh/wf-%C \
    -oConnectTimeout=5 -oServerAliveInterval=5 -oServerAliveCountMax=2";

impl OpenSsh {
    fn transport(with: &mut With) {
        with.env.push(("GIT_SSH_COMMAND".into(), format!("ssh {OPTIONS}")));
        with.env.push(("GIT_SSH_VARIANT".into(), "ssh".into()));
        with.env.push(("GIT_ALLOW_PROTOCOL".into(), "ssh".into()));
    }

    fn client(host: &str, command: &str) -> tokio::process::Command {
        let mut ssh = programs::command(Purpose::Direct);
        ssh.env_clear()
            .envs(programs::kept().iter().cloned())
            .args(OPTIONS.split_ascii_whitespace())
            .args(["--", host, command]);
        ssh
    }
}

impl Ssh for OpenSsh {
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
                Err(_) => Reply {
                    status: None,
                    stdout: Vec::new(),
                },
            }
        })
    }
}

pub(super) fn remote(program: &str, action: &str, limit: Duration) -> String {
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    format!(
        "exec python3 -I -c {} {} {action} {}",
        quote(include_str!("direct.py")),
        quote(program),
        limit.as_secs_f64()
    )
}

pub(super) struct Finished {
    pub machine: String,
    pub created: u64,
    pub queued: u64,
    pub millis: u64,
    pub status: Option<i32>,
    pub results: Result<results::Run, String>,
}

impl<A: Api> GitHub<A> {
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

    pub(super) async fn direct(
        &self,
        machine: &Direct,
        command: &str,
        fast: &CiFast,
        request: Request<'_>,
        named: &Named,
        stop: &Stop,
    ) -> Result<Answer, Failed> {
        let limit = flow::agents::span(&fast.too_long)?.min(Duration::from_secs(300));
        let budget = self
            .budget(request.given, request.asking)?
            .expect("only calls go direct")
            .min(limit.as_secs());
        let waiting = Instant::now();
        let Some((placed, asked)) = self.config.machines.direct(machine, stop).await? else {
            return Ok(Answer::Hosted(None));
        };
        let queued = waiting.elapsed().as_millis() as u64;
        let started = Instant::now();
        let away = || {
            Answer::Hosted(placed.answered(false).then(|| {
                "The direct machine could not be reached. This request goes to the hosted workflow.".to_string()
            }))
        };
        let commit = request.commit;
        self.refuses_not_by(commit).await?;
        let (with, base) = tokio::try_join!(Self::network_of(&self.project.repo, None), async {
            self.base_read(commit).await.map_err(Failed::from)
        })?;
        let mut input = self.work_input(request.work);
        let destination = format!(
            "{}:{}",
            machine.ssh,
            input["repository"].as_str().expect("repository path")
        );
        let target = format!(
            "+{commit}:refs/wf/{}/{}/{}",
            self.config.installation, request.work.0, commit
        );
        if !self.ssh.push(&self.project.repo, &destination, &target, with).await {
            return Ok(away());
        }
        input["commit"] = json!(commit);
        input["call"] = json!(self.call(request, &fast.workflow));
        input["base"] = json!(base.commit);
        input["tests"] = json!(named.tests.iter().map(|s| s.trim()).collect::<Vec<_>>());
        input["checks"] = json!(named.checks);
        input["seconds"] = json!(budget);
        input["test_seconds"] = json!(stop.test_seconds());
        let reply = self
            .ssh
            .command(
                &machine.ssh,
                &remote(command, "run", limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        let millis = started.elapsed().as_millis() as u64;
        let results = results::direct(reply.stdout);
        if matches!(reply.status, None | Some(255)) && results.is_err() {
            return Ok(away());
        }
        placed.answered(true);
        let finished = Finished {
            machine: placed.machine().into(),
            created: asked.0,
            queued,
            millis,
            status: reply.status,
            results,
        };
        drop(placed);
        self.direct_report(request, named, stop, base, budget, finished)
            .map(Answer::Done)
    }

    pub(super) async fn remove_direct(&self, work: WorkNumber) -> Result<(), String> {
        let given = self.given();
        let tuned = self.tuned();
        let (Some(command), Some(machine)) = (given.ci.as_ref().and_then(|ci| ci.fast.direct.as_ref()), &tuned.direct)
        else {
            return Ok(());
        };
        let _slot = self
            .config
            .machines
            .removal(machine)
            .await
            .map_err(|why| why.to_string())?;
        let limit = Duration::from_secs(60);
        let input = self.work_input(work);
        let reply = self
            .ssh
            .command(
                &machine.ssh,
                &remote(command, "remove", limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        if reply.status != Some(0) {
            return Err(format!(
                "the direct machine did not confirm removal of W{}'s directory",
                work.0
            ));
        }
        Ok(())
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
    }
}
