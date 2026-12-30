//! One git push and one command through the same OpenSSH control socket. Only the program from main
//! and engine constants go into the remote shell command. The request travels on stdin as one line.

pub(crate) mod load;
mod record;
pub(super) mod whole;

use record::{Record, Target};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

use flow::agents::CiFast;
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

pub(super) enum Answer {
    Done(String, Option<bool>),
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
    -oConnectTimeout=5 -oServerAliveInterval=5 -oServerAliveCountMax=6";

/// The status by which the command gives a request over to the hosted workflow: `EX_TEMPFAIL` of sysexits.h.
const HANDED_OVER: i32 = 75;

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
    Reach,
    Whole,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Reach => "reach",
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

impl super::Asking {
    fn fast_kind(self) -> Kind {
        match self {
            Self::Call(_) => Kind::Run,
            Self::Round(..) => Kind::Reach,
        }
    }
}

impl<A: Api> GitHub<A> {
    fn direct_call(&self, work: WorkNumber, asking: super::Asking, commit: &str) -> String {
        let name = format!("direct/{}/{}/{commit}", work.0, asking.call_name());
        uuid::Uuid::new_v5(&self.config.installation, name.as_bytes())
            .simple()
            .to_string()
    }

    /// The tool answer can be lost after the reading was saved. Use the answer saved before that
    /// reading. Even an old reading without its answer takes precedence over a second run.
    pub(super) fn recorded_answer(
        &self,
        work: WorkNumber,
        asking: Asking,
        stop: &Stop,
    ) -> Option<(String, Option<bool>)> {
        let read = stop.direct_reading(asking)?;
        let passed = read
            .jobs
            .iter()
            .find(|job| job.name == asking.fast_kind().job())?
            .passed;
        let call = self.direct_call(work, asking, &read.commit);
        let path = self.direct_dir(work).join("answers").join(call);
        // default: without the saved words the recorded verdict is given with the reason they cannot be read.
        let answer = std::fs::read_to_string(path).unwrap_or_else(|why| {
            let verdict = match passed {
                Some(true) => "passed",
                Some(false) => "failed",
                None => "had no verdict",
            };
            format!(
                "The recorded direct check of {} {verdict}. Its full answer is unavailable: {why}",
                read.commit
            )
        });
        Some((answer, passed))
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

    pub(super) async fn direct(
        &self,
        destination: (Option<&Direct>, &CiFast),
        workflow: Option<&str>,
        request: Request<'_>,
        named: &Named,
        stop: &Stop,
        tell: impl FnOnce(Vec<String>) -> String,
    ) -> Result<Answer, Failed> {
        let (machine, fast) = destination;
        let (limit, budget) = match self.budget(request.given, request.asking)? {
            Some(budget) => {
                let limit = flow::agents::span(&fast.too_long)?.min(Duration::from_secs(300));
                (limit, budget.min(limit.as_secs()))
            }
            None => {
                let reach = fast.reach.as_ref().ok_or("no reach check declared")?;
                let limit = flow::agents::span(&reach.too_long)?;
                (limit, limit.as_secs())
            }
        };
        let kind = request.asking.fast_kind();
        let waiting = Instant::now();
        let created = self.config.machines.now()?.0;
        let _writer = self.config.machines.writer(request.work).await;
        let dir = self.direct_dir(request.work);
        let mut record = Record::read(&dir)?;
        let hosted = |mut record: Record, say: bool, queued: Option<u64>| -> Result<Answer, Failed> {
            // A hold for a missing runner dispatches nothing. The next try may use the builder.
            let Some(workflow) = workflow else {
                return Ok(Answer::Hosted(None));
            };
            let elapsed = waiting.elapsed().as_millis() as u64;
            record.call(request.asking, request.commit).hosted = Some(workflow.to_owned());
            record.save(&dir)?;
            if let Some(machine) = machine {
                // default: without a placement the entire wait was in the queue.
                let waited = queued.unwrap_or(elapsed);
                self.config.machines.history.check(
                    &machine.ssh,
                    service::machine::Check {
                        work: request.work.0,
                        kind: if kind == Kind::Run { "fast" } else { "reach" },
                        asked: created,
                        waited,
                        ran: elapsed.saturating_sub(waited),
                        hosted: true,
                    },
                );
            }
            Ok(Answer::Hosted(say.then(|| {
                "The direct machine could not be reached. This request goes to the hosted workflow.".to_string()
            })))
        };
        let (Some(command), Some(machine)) = (fast.direct.as_deref(), machine) else {
            return hosted(record, false, None);
        };
        let machines = &self.config.machines;
        let placed = match request.asking {
            super::Asking::Round(..) => machines.reach(machine),
            super::Asking::Call(_) => machines.direct(machine, stop).await?.map(|(placed, _)| placed),
        };
        let Some(placed) = placed else {
            return hosted(record, false, None);
        };
        let queued = waiting.elapsed().as_millis() as u64;
        let started = Instant::now();
        let running = (kind == Kind::Reach).then(|| {
            machines
                .history
                .running(&machine.ssh, "reach", request.work, created, queued)
        });
        let commit = request.commit;
        self.refuses_not_by(commit).await?;
        let (with, base) = tokio::try_join!(Self::network_of(&self.project.repo, None), async {
            self.base_read(commit).await.map_err(Failed::from)
        })?;
        let mut input = self.work_input(request.work);
        record.call(request.asking, commit).hosted = None;
        let call = self.direct_call(request.work, request.asking, commit);
        if !self
            .send_build(machine, command, request, &mut record, &input, with)
            .await?
        {
            return hosted(record, placed.answered(false), Some(queued));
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
                &remote(command, kind.word(), limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        let millis = started.elapsed().as_millis() as u64;
        let results = results::direct(reply.stdout, &call, commit);
        if matches!(reply.status, None | Some(255)) && results.is_err() {
            return hosted(record, placed.answered(false), Some(queued));
        }
        placed.answered(true);
        if reply.status == Some(HANDED_OVER) {
            return hosted(record, false, Some(queued));
        }
        let finished = Finished {
            kind,
            machine: placed.machine().into(),
            created,
            queued,
            millis,
            status: reply.status,
            results,
        };
        drop(placed);
        let (answer, reading) = self.direct_report(request, named, stop, base, budget, finished)?;
        let answer = tell(vec![answer]);
        let complete = named.with_lock(answer.clone());
        record::replace(&dir.join("answers"), &call, complete.as_bytes())?;
        let passed = reading.jobs[0].passed;
        drop(running);
        machines.history.answer(request.work, &reading);
        stop.timed(reading);
        Ok(Answer::Done(answer, passed))
    }

    /// The work's recorded head is the input on both routes. No trial merge or agent selection.
    pub(super) async fn check_reach(
        &self,
        branch: &Branch<'_>,
        commit: &str,
        fast: &CiFast,
        asking: Asking,
        stop: &Stop,
    ) -> Result<Option<Verdict>, Failed> {
        let work = branch.work;
        let reach = fast.reach.as_ref().ok_or("no reach check declared")?;
        let verdict = |said: String, passed: bool| {
            Ok(Some(Verdict {
                failed: (!passed).then_some(said),
                ..Verdict::default()
            }))
        };
        let replay = self.recorded_answer(work, asking, stop);
        if let Some((said, Some(passed))) = replay {
            return verdict(said, passed);
        }
        git::configuration(&self.project, branch.place).await?;
        let given = self.given();
        let mut request = Request {
            work,
            commit,
            asking,
            again: 0,
            runs: fast::Runs::Own,
            given: &given,
            lot_input: None,
            reads: None,
        };
        let missing = self.runner_missing(&fast.runners)?;
        let mut hosted = fast.clone();
        hosted.too_long.clone_from(&reach.too_long);
        let checks = Named {
            checks: reach.checks.clone(),
            ..Named::default()
        };
        let previous = self.earlier_direct(work, asking)?.filter(|call| call.commit == commit);
        let mut first = None;
        let mut listed = None;
        let mut try_direct = true;
        if let Some(call) = previous {
            first = call.unjudged;
            if first.is_some() {
                request.again = stop.reach_retry();
            }
            if let Some(workflow) = call.hosted {
                hosted.workflow = workflow;
                try_direct = false;
                // Only a confirmed cancellation gives the original request back to the builder.
                if first.is_none() && missing.is_none() {
                    let Some(runs) = self.fast_runs(&hosted, request, &checks, stop).await? else {
                        return Ok(None);
                    };
                    try_direct = runs.all_cancelled(&hosted.workflow, stop);
                    listed = Some(runs);
                }
            }
        }
        first = first.or_else(|| replay.map(|(said, _)| said));
        if first.is_none() && try_direct {
            let tuned = self.tuned();
            let named = Named::default();
            let direct = self.direct(
                (tuned.direct.as_ref(), fast),
                missing.is_none().then_some(hosted.workflow.as_str()),
                request,
                &named,
                stop,
                |lines| lines.join("\n\n"),
            );
            let answer = tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                answer = direct => answer?,
            };
            match answer {
                Answer::Done(said, Some(passed)) => return verdict(said, passed),
                Answer::Done(said, None) => first = Some(said),
                Answer::Hosted(Some(note)) => engine_log::say!("{work}: {note}"),
                Answer::Hosted(None) => {}
            }
        }
        let trying = trial_branch(branch, asking);
        let mut pushed = false;
        let result = loop {
            if let Some(why) = &first
                && request.again == 0
            {
                self.retry_reach(request, &hosted.workflow, why).await?;
                request.again = 1;
                listed = None;
            }
            if let Some(why) = missing {
                return Err(Failed::held(why, decide::Obstacle::NoRunner, None));
            }
            if !pushed {
                self.push_to(commit, &format!("refs/heads/{trying}"), Push::Advance)
                    .await?;
                pushed = true;
            }
            let Some((said, passed)) = self
                .hosted_reach(&hosted, request, &checks, listed.take(), stop)
                .await?
            else {
                return Ok(None);
            };
            if let Some(passed) = passed {
                break verdict(said, passed);
            }
            if let Some(why) = first {
                break Err(Failed::refused(format!(
                    "The reach check gave no verdict twice on {commit}.\n\nFirst attempt\n{why}\n\nHosted retry\n{said}"
                )));
            }
            first = Some(said);
        };
        // default: the work sweeps any trial branch left behind when it ends.
        let _ = self.api.delete(&trying).await;
        result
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
