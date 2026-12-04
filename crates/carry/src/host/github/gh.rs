//! GitHub asked with the `gh` command line: each question is one `gh api` call of GitHub's REST API, its answer read
//! with the status GitHub gave it.
//!
//! `gh` is given, of the engine's environment, only what git is given of it, with a directory of its own for its
//! configuration, so that no login or setting the owner keeps for their own use of `gh` is read; and each call is
//! given, as `GH_TOKEN`, the token its credential gives for it, the engine's GitHub App's (the module `app`). Where the
//! credential gives none, `gh` is not run, and the call fails saying why. The token is given in the environment alone,
//! never as an argument, and nothing `gh` is given is said where it fails.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;

use super::Credential;
use super::api::{
    Api, COMMITS, Check, File, Jobs, Latest, Layer, Listed, Merging, OPEN_PULLS, One, Outcome, Past, Pull, RateLimit,
    Run, Runner, Runners, State, WINDOW, Window,
};
use crate::acts::failing::told_by_its_words;
use crate::host::Failed;
use crate::programs::Purpose;
use decide::{Obstacle, Retry};

/// GitHub's REST API, through `gh`, in one repository.
#[derive(Clone)]
pub struct Gh {
    /// The `gh` command line: `gh`, or a path to it.
    command: String,
    /// The repository, as `owner/name`.
    repository: String,
    /// What `gh` is given of the engine's environment, and its own variables, the token apart.
    env: Vec<(String, String)>,
    /// What gives each call its token.
    credential: Credential,
    /// How long a call may take before it is given up.
    limit: Duration,
    /// Whether the repository's owner is an organisation, once GitHub has said: it is asked once, as the runners are
    /// first listed, and held by every clone for the engine's life. A repository moved between a person and an
    /// organisation is read anew only when the engine starts again: such a move is rare and is the owner's own act.
    /// Until then the runners of an organisation a repository moved to are not listed, and those of one it moved away
    /// from are asked of an owner that has none, which GitHub refuses and the layer says.
    organisation: Arc<tokio::sync::OnceCell<bool>>,
}

/// How long a call of `gh` may take before it is given up: GitHub answers in seconds, and a job's log of some
/// megabytes comes in well under this.
pub const LIMIT: Duration = Duration::from_secs(120);

impl std::fmt::Debug for Gh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The credential is not shown.
        f.debug_struct("Gh")
            .field("command", &self.command)
            .field("repository", &self.repository)
            .finish_non_exhaustive()
    }
}

/// What GitHub answered: the status, and the body; whether it says it limits the requests it takes, by its status (429),
/// its headers (none remaining of them, or a time given to try again after) or its words (a secondary limit gives
/// neither); when it may be asked again where its headers say (any answer may say it, a 503's `Retry-After` as well);
/// and the entity tag its headers give the answer, where they give one.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Answer {
    pub(super) status: u16,
    pub(super) body: String,
    limited: bool,
    retry: Option<Retry>,
    tag: Option<String>,
}

/// How long a limit is waited out when GitHub says nothing of when it may be asked again, in seconds: at least a
/// minute, as GitHub's guide to its limits says of a limit that gives neither `retry-after` nor a reset.
const LIMIT_WAIT: u64 = 60;

/// How many runs a page of GitHub's list of runs holds, at most.
pub(super) const PAGE: usize = 100;

/// How many pages GitHub gives of a list of runs it was asked to cut by a branch, an event or a time: the pages of the
/// first [`WINDOW`] runs, and the page after the last is empty whatever the list holds.
const PAGES: usize = WINDOW / PAGE;

impl Gh {
    /// `gh` as this command, in the repository `owner/name`, each call given the token this credential gives for it,
    /// keeping its configuration in this directory.
    pub fn new(command: &str, repository: &str, credential: Credential, config_dir: &Path) -> Gh {
        Gh {
            command: command.to_string(),
            repository: repository.to_string(),
            env: environment(crate::programs::engine().iter().cloned(), config_dir),
            credential,
            limit: LIMIT,
            organisation: Arc::default(),
        }
    }

    /// `gh` giving a call up after this long.
    #[cfg(test)]
    pub(crate) fn within(mut self, limit: Duration) -> Gh {
        self.limit = limit;
        self
    }

    /// Asks GitHub, with this body where one is given, and gives what it answered whatever its status; or why `gh`
    /// gave no answer, or why the credential gave no token, in which case `gh` is not run.
    async fn ask(&self, method: &str, path: &str, body: Option<Value>) -> Result<Answer, Failed> {
        self.ask_with(method, path, body, &[]).await
    }

    /// Asks GitHub as [`Gh::ask`] does, `gh` given these flags beside.
    async fn ask_with(&self, method: &str, path: &str, body: Option<Value>, flags: &[&str]) -> Result<Answer, Failed> {
        let token = self.credential.token().await?;
        let mut args = vec![
            "api",
            "--include",
            "--method",
            method,
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "X-GitHub-Api-Version: 2022-11-28",
            path,
        ];
        args.extend(flags);
        if body.is_some() {
            args.extend(["--input", "-"]);
        }
        let mut child = crate::programs::command(Purpose::GitHub(&self.command))
            .args(&args)
            .env_clear()
            .envs(self.env.iter().cloned())
            .env(GH_TOKEN, &token)
            .stdin(if body.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("{} cannot be started: {e}", self.command))?;
        if let (Some(body), Some(mut pipe)) = (body, child.stdin.take()) {
            let bytes = body.to_string().into_bytes();
            tokio::spawn(async move {
                // default: a failed write of the body to `gh` leaves `gh` with a cut or empty body, which it refuses
                // and the answer or the missing answer is returned as the error.
                let _ = pipe.write_all(&bytes).await;
            });
        }
        let waited = tokio::time::timeout(self.limit, child.wait_with_output()).await;
        // Given up, the child is dropped with the wait, and killed with it.
        let waited = waited.map_err(|_| {
            format!(
                "{} api {method} {path} did not end within {} seconds, and was stopped",
                self.command,
                self.limit.as_secs()
            )
        })?;
        let output = waited.map_err(|e| format!("{} could not be waited for: {e}", self.command))?;
        let out = String::from_utf8_lossy(&output.stdout);
        match included(&out) {
            Some(answer) => Ok(answer),
            None => Err(Failed::from(format!(
                "{} api {method} {path} gave no answer ({}): {}",
                self.command,
                output.status,
                String::from_utf8_lossy(&output.stderr).trim_end()
            ))),
        }
    }

    /// Runs `gh` with these arguments, other than `api`, given up as an ask is; says what it said where it failed.
    async fn run(&self, args: &[&str]) -> Result<(), Failed> {
        self.output(args, self.limit).await.map(|_| ())
    }

    /// Runs `gh` with these arguments, other than `api`, given up after `limit`; gives what it printed, or what it said
    /// where it failed, or why the credential gave no token, in which case `gh` is not run.
    async fn output(&self, args: &[&str], limit: Duration) -> Result<String, Failed> {
        let token = self.credential.token().await?;
        let child = crate::programs::command(Purpose::GitHub(&self.command))
            .args(args)
            .env_clear()
            .envs(self.env.iter().cloned())
            .env(GH_TOKEN, &token)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("{} cannot be started: {e}", self.command))?;
        let waited = tokio::time::timeout(limit, child.wait_with_output()).await;
        let output = (waited.map_err(|_| {
            format!(
                "{} {} did not end in time, and was stopped",
                self.command,
                args[..2].join(" ")
            )
        }))?
        .map_err(|e| format!("{} could not be waited for: {e}", self.command))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        Err(Failed::from(format!(
            "{} {} failed: {}",
            self.command,
            args[..2].join(" "),
            String::from_utf8_lossy(&output.stderr).trim_end()
        )))
    }

    /// Whether the repository's owner is an organisation, which has runners of its own to list: asked of GitHub the
    /// first time it is answered, and held after.
    async fn owner_is_an_organisation(&self) -> Result<bool, String> {
        let asked = self.organisation.get_or_try_init(|| async {
            let path = format!("repos/{}", self.repository);
            let repository = self
                .json("GET", &path, None, &[200])
                .await
                .map_err(|failed| failed.why)?;
            Ok::<_, String>(repository["owner"]["type"].as_str() == Some("Organization"))
        });
        asked.await.copied()
    }

    /// The runners one layer lists, each page of GitHub's list read; or GitHub's words for why it could not be read.
    async fn layer(&self, path: &str) -> Layer {
        let mut runners = Vec::new();
        for page in 1.. {
            let paged = format!("{path}?per_page=100&page={page}");
            let listed = self
                .json("GET", &paged, None, &[200])
                .await
                .map_err(|failed| failed.why)?;
            let listed = listed["runners"]
                .as_array()
                .ok_or_else(|| format!("GitHub's answer to GET {paged} has no `runners`"))?;
            runners.extend(listed.iter().map(runner));
            if listed.len() < 100 {
                break;
            }
        }
        Ok(runners)
    }

    /// Asks GitHub, and gives the body of an answer whose status is one of `ok`; or GitHub's words for why not.
    async fn want(&self, method: &str, path: &str, body: Option<Value>, ok: &[u16]) -> Result<String, Failed> {
        let answer = self.ask(method, path, body).await?;
        if ok.contains(&answer.status) {
            Ok(answer.body)
        } else {
            Err(refused(&answer))
        }
    }

    /// As [`Gh::want`], the body read as JSON.
    pub(super) async fn json(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        ok: &[u16],
    ) -> Result<Value, Failed> {
        let body = self.want(method, path, body, ok).await?;
        read_json(&body, |e| {
            format!("GitHub's answer to {method} {path} is not JSON: {e}")
        })
    }

    /// What a list GitHub answers holds under `key`, the pages after the first read as well: GitHub gives a page of at
    /// most `per_page` and says in `total_count` how many the list holds, so that a list longer than a page is not read
    /// as its first page. The first page's answer is `first`, to `path`, which names `per_page` as its page's size.
    async fn listed(&self, path: &str, key: &str, first: Value, per_page: usize) -> Result<Vec<Value>, Failed> {
        let missing = |what: &str| format!("GitHub's answer to GET {path} has no `{what}`");
        let mut all = first[key].as_array().ok_or_else(|| missing(key))?.clone();
        let total = first["total_count"].as_u64().ok_or_else(|| missing("total_count"))?;
        let mut page = 1;
        while (all.len() as u64) < total {
            page += 1;
            let paged = format!("{path}&page={page}");
            let more = self.json("GET", &paged, None, &[200]).await?;
            let more = more[key]
                .as_array()
                .ok_or_else(|| format!("GitHub's answer to GET {paged} has no `{key}`"))?;
            if more.is_empty() || more.len() > per_page {
                return Err(format!(
                    "GitHub's answer to GET {paged} holds {} {key}, where {} of {total} are read and a page holds {per_page}",
                    more.len(),
                    all.len()
                )
                .into());
            }
            all.extend(more.iter().cloned());
        }
        Ok(all)
    }
}

impl Api for Gh {
    async fn pull(&self, number: u64) -> Result<Option<Pull>, Failed> {
        let path = format!("repos/{}/pulls/{number}", self.repository);
        let answer = self.ask("GET", &path, None).await?;
        match answer.status {
            200 => {
                let value = read_json(&answer.body, |e| {
                    format!("GitHub's answer to GET {path} is not JSON: {e}")
                })?;
                Ok(Some(pull(&value)?))
            }
            404 => Ok(None),
            _ => Err(refused(&answer)),
        }
    }

    async fn pulls(&self, branch: &str) -> Result<Vec<Pull>, Failed> {
        // default: the first part of a split of the repository name always exists, so the default is never taken.
        let owner = self.repository.split('/').next().unwrap_or_default();
        let path = format!(
            "repos/{}/pulls?head={owner}:{branch}&state=all&per_page=100",
            self.repository
        );
        let listed = self.json("GET", &path, None, &[200]).await?;
        let pulls = listed
            .as_array()
            .ok_or("GitHub's list of pull requests is not a list")?;
        Ok(pulls.iter().map(pull).collect::<Result<_, String>>()?)
    }

    async fn open_pulls(&self) -> Result<Vec<Pull>, Failed> {
        let mut open = Vec::new();
        for page in 1.. {
            let path = format!("repos/{}/pulls?state=open&per_page=100&page={page}", self.repository);
            let listed = self.json("GET", &path, None, &[200]).await?;
            let listed = listed
                .as_array()
                .ok_or("GitHub's list of pull requests is not a list")?;
            open.extend(listed.iter().map(pull).collect::<Result<Vec<_>, String>>()?);
            if open.len() > OPEN_PULLS {
                return Err(format!("the repository holds more than {OPEN_PULLS} open pull requests").into());
            }
            if listed.len() < 100 {
                break;
            }
        }
        Ok(open)
    }

    async fn open(&self, branch: &str, base: &str, title: &str, body: &str) -> Result<Pull, Failed> {
        let (method, path, asked) = opening(&self.repository, branch, base, title, body);
        Ok(pull(&self.json(method, &path, Some(asked), &[201]).await?)?)
    }

    async fn merge(
        &self,
        number: u64,
        head: &str,
        method: &str,
        title: &str,
        message: &str,
    ) -> Result<Merging, Failed> {
        let (put, path, asked) = merging(&self.repository, number, head, method, title, message);
        let answer = self.ask(put, &path, Some(asked)).await?;
        merge_asked(&answer)
    }

    async fn merge_result(&self, number: u64, uuid: &str) -> Result<Merging, Failed> {
        let path = merge_resulting(&self.repository, number, uuid);
        let answer = self.ask("GET", &path, None).await?;
        merge_found(&answer)
    }

    async fn runs(&self, workflow: &str, branch: &str, tag: Option<&str>) -> Result<Listed, Failed> {
        let path = format!(
            "repos/{}/actions/workflows/{workflow}/runs?branch={branch}&event=workflow_dispatch&per_page=100",
            self.repository
        );
        // GitHub answers 304 to a request that names the entity tag of the answer it would give again, and does not
        // count it against the limit; `gh` exits with 1 on it, and its status line says what GitHub answered.
        let condition = tag.map(|tag| format!("If-None-Match: {tag}"));
        let flags: Vec<&str> = condition.iter().flat_map(|header| ["-H", header.as_str()]).collect();
        let answer = self.ask_with("GET", &path, None, &flags).await?;
        match answer.status {
            200 => {
                let listed = read_json(&answer.body, |e| {
                    format!("GitHub's answer to GET {path} is not JSON: {e}")
                })?;
                // The latest page alone is read, and each look asks for it anew: the list of every run is long, and
                // GitHub gives no more than the latest thousand of it, whatever its total. Whether the page is the
                // whole list, GitHub's total says.
                let runs = listed["workflow_runs"]
                    .as_array()
                    .ok_or_else(|| format!("GitHub's answer to GET {path} has no `workflow_runs`"))?;
                let total = (listed["total_count"].as_u64())
                    .ok_or_else(|| format!("GitHub's answer to GET {path} has no `total_count`"))?;
                Ok(Listed::Runs {
                    runs: read_all(&path, "workflow_runs", runs, run)?,
                    all: total <= runs.len() as u64,
                    tag: answer.tag,
                })
            }
            304 if tag.is_some() => Ok(Listed::Unchanged),
            304 => {
                Err(format!("GitHub answered GET {path} with 304, unchanged, though it was sent no entity tag").into())
            }
            _ => Err(refused(&answer)),
        }
    }

    async fn runs_since(&self, workflow: &str, branch: &str, since: u64) -> Result<Window, Failed> {
        // The `>` is encoded; the time is taken down to the second, which GitHub's condition reads to the second.
        let path = format!(
            "repos/{}/actions/workflows/{workflow}/runs?branch={branch}&event=workflow_dispatch\
             &created=%3E%3D{}&per_page={PAGE}",
            self.repository,
            stamp(since / 1000)
        );
        let mut runs: Vec<Run> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for page in 1..=PAGES {
            let paged = format!("{path}&page={page}");
            let listed = self.json("GET", &paged, None, &[200]).await?;
            let entries = listed["workflow_runs"]
                .as_array()
                .ok_or_else(|| format!("GitHub's answer to GET {paged} has no `workflow_runs`"))?;
            if entries.len() > PAGE {
                return Err(format!(
                    "GitHub's answer to GET {paged} holds {} `workflow_runs`, where a page holds {PAGE}",
                    entries.len()
                )
                .into());
            }
            // A run made while the pages are read moves the later ones back: the run that ends a page begins the next.
            // Each is kept once, and the count of a page, not the total GitHub says, tells where the list ends.
            let read = read_all(&paged, "workflow_runs", entries, run)?;
            runs.extend(read.into_iter().filter(|r| seen.insert(r.id)));
            if entries.len() < PAGE {
                return Ok(Window { runs, complete: true });
            }
        }
        Ok(Window { runs, complete: false })
    }

    async fn one_run(&self, id: u64, tag: Option<&str>) -> Result<One, Failed> {
        let path = format!("repos/{}/actions/runs/{id}", self.repository);
        let condition = tag.map(|tag| format!("If-None-Match: {tag}"));
        let flags: Vec<&str> = condition.iter().flat_map(|header| ["-H", header.as_str()]).collect();
        let answer = self.ask_with("GET", &path, None, &flags).await?;
        match answer.status {
            200 => {
                let value = read_json(&answer.body, |e| {
                    format!("GitHub's answer to GET {path} is not JSON: {e}")
                })?;
                let run = run(&value).ok_or_else(|| {
                    format!("GitHub's answer to GET {path} has no id, name, status, address or time to read the run by")
                })?;
                Ok(One::Run { run, tag: answer.tag })
            }
            304 if tag.is_some() => Ok(One::Unchanged),
            304 => {
                Err(format!("GitHub answered GET {path} with 304, unchanged, though it was sent no entity tag").into())
            }
            _ => Err(refused(&answer)),
        }
    }

    async fn latest_runs(&self, workflow: &str, branch: &str, tag: Option<&str>) -> Result<Latest, Failed> {
        let path = format!(
            "repos/{}/actions/workflows/{workflow}/runs?branch={branch}&exclude_pull_requests=true&per_page=50",
            self.repository
        );
        let condition = tag.map(|tag| format!("If-None-Match: {tag}"));
        let flags: Vec<&str> = condition.iter().flat_map(|header| ["-H", header.as_str()]).collect();
        let answer = self.ask_with("GET", &path, None, &flags).await?;
        match answer.status {
            200 => {
                let listed: Value = serde_json::from_str(&answer.body)
                    .map_err(|e| format!("GitHub's answer to GET {path} is not JSON: {e}"))?;
                let runs = (listed["workflow_runs"].as_array())
                    .ok_or_else(|| format!("GitHub's answer to GET {path} has no `workflow_runs`"))?;
                Ok(Latest::Runs {
                    runs: read_all(&path, "workflow_runs", runs, past)?,
                    tag: answer.tag,
                })
            }
            304 if tag.is_some() => Ok(Latest::Unchanged),
            304 => {
                Err(format!("GitHub answered GET {path} with 304, unchanged, though it was sent no entity tag").into())
            }
            _ => Err(refused(&answer)),
        }
    }

    async fn dispatch(&self, workflow: &str, branch: &str, inputs: &[(String, String)]) -> Result<(), Failed> {
        let path = format!("repos/{}/actions/workflows/{workflow}/dispatches", self.repository);
        let inputs: serde_json::Map<String, Value> = (inputs.iter())
            .map(|(name, value)| (name.clone(), Value::String(value.clone())))
            .collect();
        let asked = json!({ "ref": branch, "inputs": inputs });
        self.want("POST", &path, Some(asked), &[200, 204]).await.map(|_| ())
    }

    async fn cancel(&self, run: u64) -> Result<(), Failed> {
        let path = format!("repos/{}/actions/runs/{run}/cancel", self.repository);
        // A run that has completed already is answered 409, "Cannot cancel a workflow run that is completed".
        self.want("POST", &path, None, &[202, 409]).await.map(|_| ())
    }

    async fn jobs(&self, run: u64, tag: Option<&str>) -> Result<Jobs, Failed> {
        let path = format!("repos/{}/actions/runs/{run}/jobs?per_page=100", self.repository);
        // As the look at the runs of a workflow does, it names the entity tag of the answer it would give again.
        let condition = tag.map(|tag| format!("If-None-Match: {tag}"));
        let flags: Vec<&str> = condition.iter().flat_map(|header| ["-H", header.as_str()]).collect();
        let answer = self.ask_with("GET", &path, None, &flags).await?;
        match answer.status {
            200 => {
                let listed = read_json(&answer.body, |e| {
                    format!("GitHub's answer to GET {path} is not JSON: {e}")
                })?;
                let jobs = self.listed(&path, "jobs", listed, 100).await?;
                Ok(Jobs::Listed {
                    jobs: read_all(&path, "jobs", &jobs, job)?,
                    tag: answer.tag,
                })
            }
            304 if tag.is_some() => Ok(Jobs::Unchanged),
            304 => {
                Err(format!("GitHub answered GET {path} with 304, unchanged, though it was sent no entity tag").into())
            }
            _ => Err(refused(&answer)),
        }
    }

    async fn runners(&self) -> Runners {
        let repository = self.layer(&format!("repos/{}/actions/runners", self.repository)).await;
        // default: the first part of a split of the repository name always exists, and a layer that cannot be read is
        // carried as its error.
        let owner = self.repository.split('/').next().unwrap_or_default();
        // Only an organisation has runners of its own beside the repository's; a person's repository has the one layer.
        let organisation = match self.owner_is_an_organisation().await {
            Ok(false) => None,
            Ok(true) => Some(self.layer(&format!("orgs/{owner}/actions/runners")).await),
            Err(why) => Some(Err(why)),
        };
        Runners {
            repository,
            organisation,
        }
    }

    async fn branch_head(&self, branch: &str) -> Result<String, Failed> {
        let path = format!("repos/{}/commits/{branch}", self.repository);
        let found = self.json("GET", &path, None, &[200]).await?;
        let sha = found["sha"]
            .as_str()
            .ok_or_else(|| format!("GitHub's answer to GET {path} has no `sha`"))?;
        Ok(sha.to_string())
    }

    async fn rate_limit(&self) -> Result<RateLimit, Failed> {
        let listed = self.json("GET", "rate_limit", None, &[200]).await?;
        let core = &listed["resources"]["core"];
        let number = |key: &str| {
            core[key]
                .as_u64()
                .ok_or_else(|| format!("GitHub's answer to GET rate_limit has no `resources.core.{key}`"))
        };
        Ok(RateLimit {
            limit: number("limit")?,
            remaining: number("remaining")?,
            resets: number("reset")?.saturating_mul(1000),
        })
    }

    async fn artifact(&self, run: u64, name: &str) -> Result<Option<Vec<File>>, Failed> {
        let dir = std::env::temp_dir().join(format!("wf-agents-artifact-{}", uuid::Uuid::new_v4().simple()));
        let (run, dir_text) = (run.to_string(), dir.to_string_lossy().into_owned());
        // The artifact of this name and the artifacts the run's other jobs upload under it, `<name>-<job>`. Where the
        // download is of several, `gh` puts each in a directory of its own, named by the artifact, and where it is of
        // one, in the directory itself: [`artifact_files`] reads either.
        let more = format!("{name}-*");
        let args = [
            "run",
            "download",
            run.as_str(),
            "-R",
            self.repository.as_str(),
            "-p",
            name,
            "-p",
            more.as_str(),
            "-D",
            &dir_text,
        ];
        let ran = self.run(&args).await;
        let files = match ran {
            Ok(()) => artifact_files(&dir, name).map_err(Failed::from),
            Err(why) if why.why.contains("no artifact") || why.why.contains("no valid artifact") => Ok(Vec::new()),
            // The credential gave no token, and said of what kind its failure is.
            Err(why) if why.kind.is_some() => Err(why),
            Err(why) => Err(told_by_the_command(why.why)),
        };
        // default: the removal of the temporary download directory is a best-effort clean-up with nothing to say about
        // the run, and the download's own failure is returned.
        let _ = tokio::fs::remove_dir_all(&dir).await;
        let files = files?;
        Ok((!files.is_empty()).then_some(files))
    }

    async fn log(&self, job: u64) -> Result<String, Failed> {
        let path = format!("repos/{}/actions/jobs/{job}/logs", self.repository);
        // GitHub answers with a redirect to the log's text, which `gh` follows. The log holds the escapes that colour
        // what the job printed, and `gh` refuses an answer that holds any unless told to allow them: the reader of the
        // log takes them out.
        let answer = (self.ask_with("GET", &path, None, &["--allow-escape-sequences"])).await?;
        if answer.status == 200 {
            Ok(answer.body)
        } else {
            Err(refused(&answer))
        }
    }

    async fn delete(&self, branch: &str) -> Result<(), Failed> {
        let path = format!("repos/{}/git/refs/heads/{branch}", self.repository);
        // A branch that is not there is answered 422, "Reference does not exist".
        self.want("DELETE", &path, None, &[204, 404, 422]).await.map(|_| ())
    }

    async fn edit(&self, number: u64, title: &str, body: &str) -> Result<(), Failed> {
        let (method, path, asked) = editing(&self.repository, number, title, body);
        self.want(method, &path, Some(asked), &[200]).await.map(|_| ())
    }

    async fn commit_pulls(&self, base: &str, commits: &[String]) -> Result<BTreeMap<String, Vec<u64>>, Failed> {
        let (method, path, asked) = pulling(&self.repository, commits)?;
        let answer = self.json(method, &path, Some(asked), &[200]).await?;
        read_pulls(&answer, base, commits)
    }

    async fn ready(&self, node: &str) -> Result<(), Failed> {
        let (method, path, asked) = readying(node);
        let answer = self.json(method, &path, Some(asked), &[200]).await?;
        // GraphQL says what it refused with a status of 200.
        match answer["errors"].as_array() {
            Some(errors) if !errors.is_empty() => {
                let words: Vec<&str> = errors.iter().filter_map(|e| e["message"].as_str()).collect();
                Err(Failed::refused(format!(
                    "GitHub did not make the pull request ready: {}",
                    words.join("; ")
                )))
            }
            _ => Ok(()),
        }
    }

    async fn close(&self, number: u64, comment: &str) -> Result<(), Failed> {
        let [(method, path, said), (closing, at, closed)] = closing(&self.repository, number, comment);
        self.want(method, &path, Some(said), &[201]).await?;
        self.want(closing, &at, Some(closed), &[200]).await.map(|_| ())
    }

    async fn reopen(&self, number: u64) -> Result<(), Failed> {
        let (method, path, asked) = reopening(&self.repository, number);
        self.want(method, &path, Some(asked), &[200]).await.map(|_| ())
    }
}

/// The request that opens the closed pull request again.
pub(crate) fn reopening(repository: &str, number: u64) -> Request {
    let path = format!("repos/{repository}/pulls/{number}");
    ("PATCH", path, json!({ "state": "open" }))
}

/// A request of GitHub's API: its method, its path and its body.
type Request = (&'static str, String, Value);

/// The request that opens a pull request of the branch into the base, as a draft.
pub(crate) fn opening(repository: &str, branch: &str, base: &str, title: &str, body: &str) -> Request {
    let path = format!("repos/{repository}/pulls");
    let asked = json!({ "title": title, "body": body, "head": branch, "base": base, "draft": true });
    ("POST", path, asked)
}

/// The request that has GitHub merge the pull request in the background, directly and not through a merge queue, by the
/// method, provided its head is the commit, the commit the merge makes titled so and with this message under its
/// title: given no title or message, GitHub would take its own, which the repository's settings choose.
pub(crate) fn merging(repository: &str, number: u64, head: &str, method: &str, title: &str, message: &str) -> Request {
    let path = format!("repos/{repository}/pulls/{number}/merge-async");
    let asked = json!({
        "sha": head,
        "merge_method": method,
        "merge_action": "direct_merge",
        "commit_title": title,
        "commit_message": message,
    });
    ("PUT", path, asked)
}

/// The path that asks what became of the request to merge the pull request that GitHub named by this id.
pub(crate) fn merge_resulting(repository: &str, number: u64, uuid: &str) -> String {
    format!("repos/{repository}/pulls/{number}/merge-async/{uuid}")
}

/// What GitHub says of a merge request, as it states it in `status` and `details`; or why the body is not that.
fn merge_said(body: &str) -> Result<Merging, Failed> {
    let value = read_json(body, |e| format!("GitHub's answer about the merge is not JSON: {e}"))?;
    let status = (value["status"].as_str()).ok_or("GitHub's answer about the merge has no `status`")?;
    let detail = |key: &str| -> Result<String, Failed> {
        (value["details"][key].as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("GitHub's answer about the merge, `{status}`, has no `details.{key}`").into())
    };
    match status {
        "pending" => Ok(Merging::Pending {
            uuid: detail("uuid")?,
            head: detail("expected_head_sha")?,
        }),
        "merged" => Ok(Merging::Merged { commit: detail("sha")? }),
        "enqueued" => Ok(Merging::Enqueued),
        "failed" => Ok(Merging::Failed {
            why: detail("message")?,
        }),
        other => {
            Err(format!("GitHub's answer about the merge has the status `{other}`, which it does not give").into())
        }
    }
}

/// What GitHub answered the request to merge: it took it (202), another is pending (409), or the pull request is merged
/// or in a queue already (200). Any other answer is a refusal, as GitHub's words give it, and one that has a status
/// of the answers above and a body that does not say what that status does is not read as any of them.
pub(super) fn merge_asked(answer: &Answer) -> Result<Merging, Failed> {
    let said = |expected: &str| -> Result<Merging, Failed> {
        let merging = merge_said(&answer.body)?;
        let fits = matches!(
            (&merging, expected),
            (Merging::Pending { .. }, "pending") | (Merging::Merged { .. } | Merging::Enqueued, "merged")
        );
        if fits {
            Ok(merging)
        } else {
            Err(format!(
                "GitHub answered the request to merge with {}, and {merging:?}",
                answer.status
            )
            .into())
        }
    };
    match answer.status {
        202 => match said("pending")? {
            Merging::Pending { uuid, .. } => Ok(Merging::Accepted { uuid }),
            other => Ok(other),
        },
        // Another 409 is GitHub's refusal of a head that changed: it has no `status`.
        409 if serde_json::from_str::<Value>(&answer.body).is_ok_and(|v| v["status"].is_string()) => said("pending"),
        200 => said("merged"),
        _ => Err(refused(answer)),
    }
}

/// What GitHub answered the question what became of a merge request: it says so (200), or has no such request (404).
pub(super) fn merge_found(answer: &Answer) -> Result<Merging, Failed> {
    match answer.status {
        200 => merge_said(&answer.body),
        _ => Err(refused(answer)),
    }
}

/// The request that gives the pull request this title and body.
pub(crate) fn editing(repository: &str, number: u64, title: &str, body: &str) -> Request {
    let path = format!("repos/{repository}/pulls/{number}");
    ("PATCH", path, json!({ "title": title, "body": body }))
}

/// The request that makes the draft pull request of this id ready: the REST API cannot, GitHub's GraphQL API can.
pub(crate) fn readying(node: &str) -> Request {
    let query = "mutation($id: ID!) { markPullRequestReadyForReview(input: {pullRequestId: $id}) { pullRequest { \
                 isDraft } } }";
    (
        "POST",
        "graphql".to_string(),
        json!({ "query": query, "variables": { "id": node } }),
    )
}

/// The request that asks which pull requests each of these commits is part of: one aliased lookup of each, `c0`, `c1`
/// and so on, in the order given. The names of the commits go as variables, never in the text of the query. GitHub's
/// REST API answers for one commit a request, which a hundred commits would make a hundred.
pub(crate) fn pulling(repository: &str, commits: &[String]) -> Result<Request, Failed> {
    if commits.len() > COMMITS {
        return Err(Failed::from(format!(
            "{} commits are asked about at once, where {COMMITS} are the most",
            commits.len()
        )));
    }
    let (owner, name) = repository
        .split_once('/')
        .ok_or_else(|| format!("the repository {repository:?} is not `owner/name`"))?;
    let mut declared = String::from("$owner: String!, $name: String!");
    let mut lookups = String::new();
    let mut variables = serde_json::Map::new();
    variables.insert("owner".into(), json!(owner));
    variables.insert("name".into(), json!(name));
    for (i, commit) in commits.iter().enumerate() {
        declared.push_str(&format!(", $c{i}: GitObjectID!"));
        lookups.push_str(&format!(
            " c{i}: object(oid: $c{i}) {{ ... on Commit {{ associatedPullRequests(first: 10) {{ pageInfo {{ \
             hasNextPage }} nodes {{ number merged baseRefName }} }} }} }}"
        ));
        variables.insert(format!("c{i}"), json!(commit));
    }
    let query = format!("query({declared}) {{ repository(owner: $owner, name: $name) {{{lookups} }} }}");
    Ok((
        "POST",
        "graphql".to_string(),
        json!({ "query": query, "variables": Value::Object(variables) }),
    ))
}

/// What GitHub's answer to [`pulling`] says: for each commit asked about, the numbers of the pull requests that are
/// merged and into `base`, the smallest first. GraphQL says what it refused with a status of 200, in `errors`. An
/// answer that lacks something it should hold, a commit that is none or that GitHub has not, and a list of pull
/// requests GitHub cut short, are each a failure that says which: none is read as a commit with no pull request.
pub(crate) fn read_pulls(answer: &Value, base: &str, commits: &[String]) -> Result<BTreeMap<String, Vec<u64>>, Failed> {
    if let Some(errors) = answer["errors"].as_array()
        && !errors.is_empty()
    {
        let words: Vec<&str> = errors.iter().filter_map(|e| e["message"].as_str()).collect();
        return Err(Failed::refused(format!(
            "GitHub did not say which pull requests the commits are part of: {}",
            words.join("; ")
        )));
    }
    let lacks = |what: String| {
        Failed::from(format!(
            "GitHub's answer to the question of the commits' pull requests has no {what}"
        ))
    };
    let repository = &answer["data"]["repository"];
    if !repository.is_object() {
        return Err(lacks("`data.repository`".to_string()));
    }
    let mut read = BTreeMap::new();
    for (i, commit) in commits.iter().enumerate() {
        let one = &repository[format!("c{i}")];
        if one.is_null() {
            return Err(Failed::refused(format!("GitHub does not have the commit {commit}")));
        }
        let connection = &one["associatedPullRequests"];
        let nodes = (connection["nodes"].as_array())
            .ok_or_else(|| lacks(format!("pull requests of {commit}: it is perhaps no commit")))?;
        if connection["pageInfo"]["hasNextPage"].as_bool() != Some(false) {
            return Err(Failed::refused(format!(
                "GitHub gave only some of the pull requests {commit} is part of, or did not say whether it gave all"
            )));
        }
        let mut numbers = Vec::new();
        for node in nodes {
            let (Some(number), Some(merged), Some(into)) = (
                node["number"].as_u64(),
                node["merged"].as_bool(),
                node["baseRefName"].as_str(),
            ) else {
                return Err(lacks(format!(
                    "number, `merged` or `baseRefName` of a pull request of {commit}"
                )));
            };
            if merged && into == base {
                numbers.push(number);
            }
        }
        numbers.sort_unstable();
        numbers.dedup();
        read.insert(commit.clone(), numbers);
    }
    Ok(read)
}

/// The requests that say the comment on the pull request and then close it.
pub(crate) fn closing(repository: &str, number: u64, comment: &str) -> [Request; 2] {
    [
        (
            "POST",
            format!("repos/{repository}/issues/{number}/comments"),
            json!({ "body": comment }),
        ),
        (
            "PATCH",
            format!("repos/{repository}/pulls/{number}"),
            json!({ "state": "closed" }),
        ),
    ]
}

/// The variable `gh` takes its token from.
const GH_TOKEN: &str = "GH_TOKEN";

/// The environment `gh` is given beside the token of each call: of the engine's, what git is given of it; then a
/// directory of its own for its configuration, and no prompt, no notice of a newer version and no colour.
pub(crate) fn environment(
    engine: impl IntoIterator<Item = (String, String)>,
    config_dir: &Path,
) -> Vec<(String, String)> {
    let kept = |name: &str| crate::cli::KEPT.contains(&name) || name.starts_with("LC_");
    let mut env: Vec<(String, String)> = engine.into_iter().filter(|(name, _)| kept(name)).collect();
    env.sort();
    let dir: PathBuf = config_dir.to_path_buf();
    env.extend([
        ("GH_CONFIG_DIR".to_string(), dir.to_string_lossy().into_owned()),
        ("GH_PROMPT_DISABLED".to_string(), "1".to_string()),
        ("GH_NO_UPDATE_NOTIFIER".to_string(), "1".to_string()),
        ("NO_COLOR".to_string(), "1".to_string()),
    ]);
    env
}

/// What `gh api --include` printed, read as GitHub's answer: the status line, the headers, an empty line, the body.
/// `curl --include` prints an answer in the same form.
pub(super) fn included(out: &str) -> Option<Answer> {
    let (head, body) = (out.split_once("\r\n\r\n")).or_else(|| out.split_once("\n\n"))?;
    let mut lines = head.lines();
    // default: an answer whose status line cannot be read is none and the caller says it gave no answer, while a Retry-
    // After or reset time that is not a number is no wait named and `refused` then holds for the stated minute.
    let status: u16 = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;
    let headers: Vec<(String, &str)> = (lines.filter_map(|line| line.split_once(':')))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim()))
        .collect();
    let header = |wanted: &str| headers.iter().find(|(name, _)| name == wanted).map(|(_, value)| *value);
    let after = header("retry-after");
    let exhausted = header("x-ratelimit-remaining") == Some("0");
    // A secondary limit answers 403 or 429 and says so in its words, with neither header.
    let named = (status == 403 || status == 429) && body.to_ascii_lowercase().contains("rate limit");
    // default: an answer whose status line cannot be read is none and the caller says it gave no answer, while a Retry-
    // After or reset time that is not a number is no wait named and `refused` then holds for the stated minute.
    let retry = match (after.and_then(|seconds| seconds.parse().ok()), exhausted) {
        (Some(seconds), _) => Some(Retry::In(seconds)),
        (None, true) => header("x-ratelimit-reset")
            // default: an answer whose status line cannot be read is none and the caller says it gave no answer, while
            // a Retry-After or reset time that is not a number is no wait named and `refused` then holds for the stated
            // minute.
            .and_then(|epoch| epoch.parse().ok())
            .map(Retry::At),
        (None, false) => None,
    };
    let limited = status == 429 || after.is_some() || exhausted || named;
    let tag = (headers.iter())
        .find(|(name, value)| name == "etag" && !value.is_empty())
        .map(|(_, value)| value.to_string());
    Some(Answer {
        status,
        body: body.to_string(),
        limited,
        retry,
        tag,
    })
}

/// A body GitHub's answer gave, read as JSON, `say` giving the words of a failure to read it. A body that is not empty
/// and ends where a value is still open (`EOF while parsing`) was cut off as it came: the connection was lost with a
/// success status already given, and the same request is answered whole when it is asked again, so it is held as the
/// network's ([`Failed::held`]). An empty body, and a body that is not JSON for any other reason, is no answer of the
/// kind that passes by itself, and is said as it is.
pub(super) fn read_json(body: &str, say: impl FnOnce(&serde_json::Error) -> String) -> Result<Value, Failed> {
    serde_json::from_str(body).map_err(|e| {
        let why = say(&e);
        if e.is_eof() && !body.trim().is_empty() {
            Failed::held(why, Obstacle::Network, None)
        } else {
            Failed::from(why)
        }
    })
}

/// GitHub's refusal, of the kind its status tells: a fault of GitHub's own (5xx) or its limit on the requests it takes
/// (429, or another refusal that says it limits them) passes by itself, and only keeps what asked from being done for
/// now, with when it may be asked again where GitHub says; a limit that says nothing of when is not asked again for at
/// least a minute ([`LIMIT_WAIT`]); any other is a refusal no wait mends, whatever its words.
pub(super) fn refused(answer: &Answer) -> Failed {
    let why = refusal(answer);
    if answer.status >= 500 {
        Failed::held(why, Obstacle::Fault, answer.retry)
    } else if answer.limited {
        Failed::held(
            why,
            Obstacle::Limit,
            // default: a limit that names no time to wait is held for the minute `LIMIT_WAIT` names, which the doc
            // says.
            Some(answer.retry.unwrap_or(Retry::In(LIMIT_WAIT))),
        )
    } else {
        Failed::refused(why)
    }
}

/// A failure of a `gh` command other than `gh api`: it says what GitHub refused as `HTTP <status>: <words>` on its
/// standard error and gives no headers. A fault of GitHub's own (5xx) and its limit (429, or a 403 whose words name a
/// rate limit) are held as `refused` holds them, a limit for a minute as nothing of when is given; any other failure is
/// the network's where its words say so ([`told_by_its_words`]), and is otherwise as it is.
fn told_by_the_command(why: String) -> Failed {
    // default: a failure whose status is not one it knows keeps its own words as a refusal or the network's, and is not
    // made normal.
    let status = (why.find("HTTP ")).and_then(|at| why[at + "HTTP ".len()..].get(..3)?.parse::<u16>().ok());
    match status {
        Some(500..=599) => Failed::held(why, Obstacle::Fault, None),
        Some(429) => Failed::held(why, Obstacle::Limit, Some(Retry::In(LIMIT_WAIT))),
        Some(403) if why.to_ascii_lowercase().contains("rate limit") => {
            Failed::held(why, Obstacle::Limit, Some(Retry::In(LIMIT_WAIT)))
        }
        _ => told_by_its_words(why),
    }
}

/// GitHub's words for why it did not do what it was asked, with the status.
fn refusal(answer: &Answer) -> String {
    // default: a body that is not JSON gives no GitHub message and the trimmed body text is said in its place.
    let said: Value = serde_json::from_str(&answer.body).unwrap_or(Value::Null);
    let mut words: Vec<String> = said["message"].as_str().map(str::to_string).into_iter().collect();
    // The answer of a merge that cannot be made gives its words in `details`.
    words.extend(said["details"]["message"].as_str().map(str::to_string));
    for error in said["errors"].as_array().into_iter().flatten() {
        if let Some(message) = error["message"].as_str().or_else(|| error.as_str()) {
            words.push(message.to_string());
        }
    }
    if words.is_empty() {
        words.push(answer.body.trim().chars().take(300).collect());
    }
    format!("HTTP {}: {}", answer.status, words.join("; "))
}

/// A pull request, as GitHub's REST API gives it.
fn pull(value: &Value) -> Result<Pull, String> {
    let text = |at: &Value, what: &str| {
        at.as_str()
            .map(str::to_string)
            .ok_or(format!("a pull request has no {what}"))
    };
    let merged = value["merged_at"].is_string();
    let state = match (value["state"].as_str(), merged) {
        (_, true) => State::Merged,
        (Some("open"), false) => State::Open,
        (Some("closed"), false) => State::Closed,
        (other, _) => return Err(format!("a pull request is in a state GitHub does not give: {other:?}")),
    };
    Ok(Pull {
        number: value["number"].as_u64().ok_or("a pull request has no number")?,
        url: text(&value["html_url"], "link")?,
        state,
        head: text(&value["head"]["sha"], "head")?,
        base: text(&value["base"]["ref"], "base")?,
        // GitHub gives an open pull request's test merge here as well: only a merged one's counts.
        merge_commit: if merged {
            value["merge_commit_sha"].as_str().map(str::to_string)
        } else {
            None
        },
        title: text(&value["title"], "title")?,
        // A pull request that says nothing has a body of null.
        // default: a null body is an empty body, as GitHub gives it.
        body: value["body"].as_str().unwrap_or_default().to_string(),
        // default: a pull request with no `draft` is taken as ready, which GitHub's own refusal of a draft at the merge
        // says if it is wrong.
        draft: value["draft"].as_bool().unwrap_or(false),
        node: text(&value["node_id"], "id")?,
        updated: value["updated_at"]
            .as_str()
            .and_then(epoch)
            // default: a stamp that cannot be read gives no time, an unknown time and not a default one.
            .and_then(|seconds| u64::try_from(seconds).ok())
            .map(|seconds| seconds * 1000)
            .ok_or("a pull request has no time it was updated")?,
        branch: text(&value["head"]["ref"], "branch")?,
        // The head's repository is null where a fork was deleted.
        from_fork: value["head"]["repo"]["full_name"] != value["base"]["repo"]["full_name"],
    })
}

/// Reads each entry of a list GitHub gave under `key`: all of them, or why not, so that an entry that cannot be read is
/// not left out of what is read.
fn read_all<T>(path: &str, key: &str, entries: &[Value], read: fn(&Value) -> Option<T>) -> Result<Vec<T>, String> {
    let read: Vec<T> = entries.iter().filter_map(read).collect();
    match entries.len() - read.len() {
        0 => Ok(read),
        left => Err(format!(
            "GitHub's answer to GET {path} lists {left} of its {} `{key}` with no id, name, status, address or time to \
             read them by",
            entries.len()
        )),
    }
}

// external-format(conclusion): GitHub's REST API
/// A run of a workflow, as GitHub's REST API lists it; none for one with no number, title, status, address or time it
/// was made.
fn run(run: &Value) -> Option<Run> {
    let status = Some(run["status"].as_str()?);
    let completed = status == Some("completed");
    let cancelled = completed && run["conclusion"].as_str() == Some("cancelled");
    let took = match completed && !cancelled {
        true => (run["run_started_at"].as_str())
            .zip(run["updated_at"].as_str())
            .and_then(|(from, to)| seconds_between(from, to)),
        false => None,
    };
    Some(Run {
        id: run["id"].as_u64()?,
        title: run["display_title"].as_str()?.to_string(),
        started: matches!(status, Some("in_progress" | "completed")),
        completed,
        cancelled,
        url: run["html_url"].as_str()?.to_string(),
        took,
        created: millis(run["created_at"].as_str()?)?,
    })
}

// external-format(conclusion): GitHub's REST API
/// A run of a workflow, whatever started it, as GitHub's REST API lists it; none for one with no number, address,
/// commit or time it began, nor, where it has completed, time it ended.
fn past(run: &Value) -> Option<Past> {
    let completed = run["status"].as_str() == Some("completed");
    let at = |key: &str| run[key].as_str().and_then(millis);
    Some(Past {
        id: run["id"].as_u64()?,
        url: run["html_url"].as_str()?.to_string(),
        commit: run["head_sha"].as_str()?.to_string(),
        completed,
        conclusion: run["conclusion"].as_str().filter(|_| completed).map(str::to_string),
        // A run not yet begun has no start of its own: it began when it was made.
        started: at("run_started_at").or_else(|| at("created_at"))?,
        ended: if completed { Some(at("updated_at")?) } else { None },
    })
}

/// A self-hosted runner as GitHub's REST API lists it.
fn runner(runner: &Value) -> Runner {
    Runner {
        // default: a runner GitHub gives no name is named by nothing, and no job is taken to have run on it.
        name: runner["name"].as_str().unwrap_or_default().to_string(),
        online: runner["status"].as_str() == Some("online"),
        busy: runner["busy"].as_bool(),
        labels: (runner["labels"].as_array().into_iter().flatten())
            .filter_map(|label| label["name"].as_str().map(str::to_string))
            .collect(),
    }
}

// external-format(conclusion): GitHub's REST API
/// A job of a run as a check; none for a job that has no id or no name. A job that did not run is a check that was
/// skipped; one that no runner has taken is queued. A job GitHub gives a conclusion and a time it completed at has ended
/// by that conclusion, whatever its status says: GitHub has listed a job as `in_progress` for good with a `failure` and
/// the time it completed at.
fn job(job: &Value) -> Option<Check> {
    let status = match (job["conclusion"].as_str(), job["completed_at"].as_str()) {
        (Some(_), Some(_)) => Some("completed"),
        _ => job["status"].as_str(),
    };
    let outcome = match (status, job["conclusion"].as_str()) {
        (Some("completed"), Some("skipped")) => Outcome::Skipped,
        (Some("completed"), Some("success" | "neutral")) => Outcome::Passed,
        (Some("completed"), Some(how @ ("failure" | "timed_out"))) => Outcome::Failed(how.to_string()),
        (Some("completed"), Some(how)) => Outcome::Broken(how.to_string()),
        (Some("completed"), None) => Outcome::Broken("no conclusion".to_string()),
        (Some("in_progress"), _) => Outcome::Pending,
        // A job no runner has taken, whichever word GitHub has for waiting.
        (Some("queued" | "waiting" | "pending" | "requested"), _) => Outcome::Queued,
        (Some(other), _) => Outcome::Broken(format!("status {other}")),
        (None, _) => Outcome::Broken("no status".to_string()),
    };
    // Only a job that ran to a conclusion has a time to give; one cancelled or not complete did not finish.
    let took = match outcome {
        Outcome::Passed | Outcome::Failed(_) => job["started_at"]
            .as_str()
            .zip(job["completed_at"].as_str())
            .and_then(|(from, to)| seconds_between(from, to)),
        _ => None,
    };
    // A job that a runner took has waited from when GitHub created it to when it started; one that did not run, or has
    // not been taken, has not.
    let queued = match outcome {
        Outcome::Passed | Outcome::Failed(_) | Outcome::Pending | Outcome::Broken(_) => job["created_at"]
            .as_str()
            .zip(job["started_at"].as_str())
            .and_then(|(from, to)| seconds_between(from, to)),
        _ => None,
    };
    Some(Check {
        id: job["id"].as_u64()?,
        name: job["name"].as_str()?.to_string(),
        outcome,
        url: job["html_url"].as_str().map(str::to_string),
        took,
        queued,
        labels: (job["labels"].as_array().into_iter().flatten())
            .filter_map(|label| label.as_str().map(str::to_string))
            .collect(),
        // A runner that took a job names it; GitHub gives null before one has, and a name of nothing is none.
        runner: job["runner_name"]
            .as_str()
            .filter(|name| !name.is_empty())
            .map(str::to_string),
        created: job["created_at"].as_str().and_then(millis),
        unsettled: None,
    })
}

/// The whole seconds from one timestamp to a later one, each in the form GitHub gives, `YYYY-MM-DDTHH:MM:SSZ` in UTC;
/// none where either is in another form or the second is before the first.
fn seconds_between(from: &str, to: &str) -> Option<u64> {
    // default: a time that cannot be read or runs backward is none, an unknown time, and not zero.
    u64::try_from(epoch(to)? - epoch(from)?).ok()
}

/// The milliseconds from 1970 to a timestamp in the form GitHub gives; none for one in any other form, or before 1970.
fn millis(stamp: &str) -> Option<u64> {
    // default: a stamp that cannot be read gives no time, an unknown time and not a default one.
    u64::try_from(epoch(stamp)?).ok().map(|seconds| seconds * 1000)
}

/// The timestamp in the form GitHub gives, `YYYY-MM-DDTHH:MM:SSZ` in UTC, of a time in seconds since 1970; the
/// inverse of [`epoch`].
pub(super) fn stamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // The civil date of a day count, from 1970-01-01, counting the year from March so that a leap day ends it.
    let days = days as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The seconds from 1970-01-01T00:00:00Z to a timestamp in the form GitHub gives, `YYYY-MM-DDTHH:MM:SSZ`; none for a
/// timestamp in any other form or of a day that does not exist.
pub(super) fn epoch(stamp: &str) -> Option<i64> {
    let bytes = stamp.as_bytes();
    let shaped = bytes.len() == 20
        && [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':'), (19, b'Z')]
            .iter()
            .all(|&(at, sign)| bytes[at] == sign);
    if !shaped {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> {
        let digits = stamp.get(from..to)?;
        digits
            .bytes()
            .all(|b| b.is_ascii_digit())
            // default: a stamp in another form or of a day that is not is none, an unknown time, and not a default
            // time.
            .then(|| digits.parse().ok())
            .flatten()
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=days_in_month).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    // Days from the civil date to 1970-01-01, counting the year from March so that a leap day ends it.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// The files of the artifacts `gh run download` put in a directory, each as its path under its artifact, so that it reads as
/// it does in an artifact downloaded alone. Where the download is of several artifacts, `gh` puts each in a directory of
/// its own named by the artifact, `name` or `name-<job>`; where it is of one, it puts its files in the directory
/// itself, and what is in it is that artifact's.
fn artifact_files(dir: &Path, name: &str) -> Result<Vec<File>, String> {
    let mine = format!("{name}-");
    let mut artifacts = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let named = entry.file_name().to_string_lossy().into_owned();
        if entry.path().is_dir() && (named == name || named.starts_with(&mine)) {
            artifacts.push(entry.path());
        }
    }
    if artifacts.is_empty() {
        return files_under(dir, "");
    }
    artifacts.sort();
    let mut out = Vec::new();
    for artifact in artifacts {
        out.extend(files_under(&artifact, "")?);
    }
    Ok(out)
}

/// Every file under a directory, each as its path under it with `/` between its parts, after `prefix`, and its bytes.
fn files_under(dir: &Path, prefix: &str) -> Result<Vec<File>, String> {
    let mut out = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            out.extend(files_under(&entry.path(), &format!("{path}/"))?);
        } else {
            let bytes = std::fs::read(entry.path()).map_err(|e| format!("{path}: {e}"))?;
            out.push((path, bytes));
        }
    }
    Ok(out)
}

mod release;

pub use release::{GhOffsite, UPLOAD_RATE};

#[cfg(test)]
mod tests;
