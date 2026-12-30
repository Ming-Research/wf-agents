//! GitHub asked with the `gh` command line: each question is one `gh api` call of GitHub's REST API, its answer read
//! with the status GitHub gave it.
//!
//! `gh` is given, of the engine's environment, only what git is given of it, with a directory of its own for its
//! configuration, so that no login or setting the owner keeps for their own use of `gh` is read; and each call is
//! given, as `GH_TOKEN`, the token its credential gives for it, the engine's GitHub App's (the module `app`). Where the
//! credential gives none, `gh` is not run, and the call fails saying why. The token is given in the environment alone,
//! never as an argument, and nothing `gh` is given is said where it fails.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::Credential;
use super::api::{
    Api, Artifact, COMMITS, CancelReply, Check, CheckRun, DispatchReceipt, File, Jobs, Latest, Layer, Listed,
    NewCheckRun, OPEN_PULLS, One, Outcome, Past, Pull, Pushed, RateLimit, Run, RunAt, Runner, Runners, State, Step,
    Taken, WINDOW, Window,
};
use crate::acts::failing::told_by_its_words;
use crate::host::{Failed, HttpRequest};
use crate::process::Unrun;
use crate::programs::Purpose;
use decide::{Obstacle, Retry};

/// GitHub's REST API, through `gh`, in one repository.
#[derive(Clone)]
pub struct Gh {
    /// The `gh` command line: `gh`, or a path to it, as the settings give it now: a change of the settings put in force
    /// while the engine runs replaces it ([`Gh::command_cell`]), and a call takes it as it begins.
    command: Arc<service::Swap<String>>,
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
            .field("command", &self.command.get())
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

impl Answer {
    pub(super) fn json(&self, method: &str, path: &str) -> Result<Value, Failed> {
        read_json(&self.body, |error| format!("GitHub's answer is not JSON: {error}"))
            .map_err(|failed| invalid_response(self.status, method, path, failed))
    }
}

pub(super) fn invalid_response(status: u16, method: &str, path: &str, failed: impl Into<Failed>) -> Failed {
    failed
        .into()
        .said(|why| format!("HTTP {status} ({method} {}): {why}", safe_route(path)))
        .with_http(status, method)
}

fn missing_field(path: &str, field: &str) -> Failed {
    invalid_response(200, "GET", path, format!("GitHub's answer has no `{field}`"))
}

/// How long a limit is waited out when GitHub says nothing of when it may be asked again, in seconds: at least a
/// minute, as GitHub's guide to its limits says of a limit that gives neither `retry-after` nor a reset.
const LIMIT_WAIT: u64 = 60;

/// How many runs a page of GitHub's list of runs holds, at most.
pub(super) const PAGE: usize = 100;

/// How many pages GitHub gives of a list of runs it was asked to cut by a branch, an event or a time: the pages of the
/// first [`WINDOW`] runs, and the page after the last is empty whatever the list holds.
const PAGES: usize = WINDOW / PAGE;

/// How a list short of its total fails when the page after its last is empty.
#[derive(Clone, Copy)]
enum Short {
    /// A fault that passes by itself: the list is read again after a wait, and the work is paused once the reads in a
    /// row have failed.
    Passing,
    /// A failure with no kind of its own, which pauses the work at once.
    Refused,
}

impl Short {
    fn failed(self, why: String) -> Failed {
        match self {
            Short::Passing => Failed::passing(why),
            Short::Refused => Failed::from(why),
        }
    }
}

impl Gh {
    /// `gh` as this command, in the repository `owner/name`, each call given the token this credential gives for it,
    /// keeping its configuration in this directory.
    pub fn new(command: &str, repository: &str, credential: Credential, config_dir: &Path) -> Gh {
        Gh {
            command: service::Swap::new(command.to_string()),
            repository: repository.to_string(),
            env: environment(crate::programs::engine().iter().cloned(), config_dir),
            credential,
            limit: LIMIT,
            organisation: Arc::default(),
        }
    }

    /// The cell that holds the `gh` command line, which a change of the settings replaces.
    pub fn command_cell(&self) -> Arc<service::Swap<String>> {
        self.command.clone()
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
        let request = format!("GitHub {method} {}", safe_route(path));
        let gh = self.command.get();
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
        let mut command = crate::programs::command(Purpose::GitHub(&gh));
        command
            .args(&args)
            .env_clear()
            .envs(self.env.iter().cloned())
            .env(GH_TOKEN, &token);
        let input = match &body {
            Some(body) => body.to_string().into_bytes(),
            None => Vec::new(),
        };
        let output = crate::process::output_given(command, &input, self.limit)
            .await
            .map_err(|unrun| match unrun {
                Unrun::Timeout(_) => timed_out(&request, self.limit),
                Unrun::Cannot(_) => format!("{request} could not start the GitHub CLI"),
            })?;
        let out = String::from_utf8_lossy(&output.stdout);
        match included(&out) {
            Some(answer) => Ok(answer),
            None => Err(no_answer(
                &request,
                output.status,
                &String::from_utf8_lossy(&output.stderr),
            )),
        }
    }

    /// Runs `gh` with these arguments, given up after `limit`; gives what it printed, or what it said where it failed,
    /// or why the credential gave no token, in which case `gh` is not run.
    async fn output(&self, args: &[&str], limit: Duration) -> Result<String, Failed> {
        let request = format!("GitHub CLI {} {}", args[0], args[1]);
        let bytes = self.output_bytes(args, "", &request, limit).await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// As [`Gh::output`], what it printed given as the bytes it is, as the zip of an artifact is.
    async fn output_bytes(
        &self,
        args: &[&str],
        method: &str,
        request: &str,
        limit: Duration,
    ) -> Result<Vec<u8>, Failed> {
        let token = self.credential.token().await?;
        let gh = self.command.get();
        let mut command = crate::programs::command(Purpose::GitHub(&gh));
        command
            .args(args)
            .env_clear()
            .envs(self.env.iter().cloned())
            .env(GH_TOKEN, &token);
        let output = crate::process::output(command, limit)
            .await
            .map_err(|unrun| match unrun {
                Unrun::Timeout(_) => told_by_its_words(timed_out(request, limit)),
                Unrun::Cannot(_) => Failed::from(format!("{request} could not start the GitHub CLI")),
            })?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        Err(command_failure(
            method,
            request,
            output.status,
            &String::from_utf8_lossy(&output.stderr),
        ))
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
                .ok_or_else(|| missing_field(path, "runners").why)?;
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
            Err(refused(&answer, method, path))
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
        let answer = self.ask(method, path, body).await?;
        if ok.contains(&answer.status) {
            answer.json(method, path)
        } else {
            Err(refused(&answer, method, path))
        }
    }

    /// What a list GitHub answers holds under `key`, the pages after the first read as well: GitHub gives a page of at
    /// most `per_page` and says in `total_count` how many the list holds, so that a list longer than a page is not read
    /// as its first page. The first page's answer is `first`, to `path`, which names `per_page` as its page's size. A
    /// page after the first that is empty while the total says more is a list short of its total, failed as `short`
    /// says: the job list fails in passing and is read again; the artifact and check-run lists are refused at once.
    /// A page longer than `per_page` is refused for every list.
    async fn listed(
        &self,
        path: &str,
        key: &str,
        first: Value,
        per_page: usize,
        short: Short,
    ) -> Result<Vec<Value>, Failed> {
        let mut all = first[key].as_array().ok_or_else(|| missing_field(path, key))?.clone();
        let total = first["total_count"]
            .as_u64()
            .ok_or_else(|| missing_field(path, "total_count"))?;
        let mut page = 1;
        while (all.len() as u64) < total {
            page += 1;
            let paged = format!("{path}&page={page}");
            let more = self.json("GET", &paged, None, &[200]).await?;
            let more = more[key].as_array().ok_or_else(|| missing_field(&paged, key))?;
            if more.is_empty() || more.len() > per_page {
                let why = format!(
                    "GitHub's answer holds {} {key} on page {page}, where {} of {total} are read and a page holds {per_page}",
                    more.len(),
                    all.len(),
                );
                let failed = match more.is_empty() {
                    true => short.failed(why),
                    false => Failed::from(why),
                };
                return Err(invalid_response(200, "GET", &paged, failed));
            }
            all.extend(more.iter().cloned());
        }
        Ok(all)
    }
}

impl Gh {
    async fn list_open_pulls(&self, filters: &str) -> Result<Vec<Pull>, Failed> {
        let mut open = Vec::new();
        for page in 1.. {
            let path = format!(
                "repos/{}/pulls?state=open&per_page=100&page={page}{filters}",
                self.repository
            );
            let listed = self.json("GET", &path, None, &[200]).await?;
            let listed = listed
                .as_array()
                .ok_or_else(|| invalid_response(200, "GET", &path, "GitHub's list of pull requests is not a list"))?;
            let pulls = listed
                .iter()
                .map(pull)
                .collect::<Result<Vec<_>, String>>()
                .map_err(|failed| invalid_response(200, "GET", &path, failed))?;
            open.extend(pulls);
            if open.len() > OPEN_PULLS {
                return Err(format!("the repository holds more than {OPEN_PULLS} open pull requests").into());
            }
            if listed.len() < 100 {
                break;
            }
        }
        Ok(open)
    }
}

const ACTIVE_RUNS: [&str; 5] = ["queued", "in_progress", "waiting", "pending", "requested"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum QueueJob {
    SelfHosted,
    Other,
    NoLabels,
    Completed,
    InProgress,
    Waiting,
    Pending,
    Requested,
}

impl QueueJob {
    fn read(job: &Value) -> Option<Self> {
        match job["status"].as_str()? {
            "queued" => {
                let labels = job["labels"].as_array();
                Some(match labels {
                    Some(labels) if labels.iter().any(|label| label.as_str() == Some("self-hosted")) => {
                        Self::SelfHosted
                    }
                    Some(labels)
                        if labels
                            .iter()
                            .any(|label| label.as_str().is_some_and(|label| !label.is_empty())) =>
                    {
                        Self::Other
                    }
                    _ => Self::NoLabels,
                })
            }
            "completed" => Some(Self::Completed),
            "in_progress" => Some(Self::InProgress),
            "waiting" => Some(Self::Waiting),
            "pending" => Some(Self::Pending),
            "requested" => Some(Self::Requested),
            _ => None,
        }
    }
}

impl Gh {
    // Keep each advertised total attached to its own list. A repeated ID cannot stand in for a missing row.
    async fn queue_list<T: Copy + Eq>(
        &self,
        path: &str,
        key: &str,
        remaining: &mut usize,
        read: impl Fn(&Value) -> Option<T> + Send,
    ) -> (BTreeMap<u64, T>, Option<String>) {
        let mut seen = BTreeMap::new();
        let mut expected = None;
        let mut gap = None;
        for page in 1..=PAGES {
            let Some(left) = remaining.checked_sub(1) else {
                return (seen, Some("the request limit was reached".to_string()));
            };
            *remaining = left;
            let path = format!("{path}&per_page={PAGE}&page={page}");
            let answer = match self.json("GET", &path, None, &[200]).await {
                Ok(answer) => answer,
                Err(why) => {
                    let reason = match why.http.map(|http| http.status) {
                        Some(401 | 403 | 404) => "GitHub refused access or could not find the list".to_string(),
                        Some(status) => format!("GitHub refused the list with HTTP {status}"),
                        None => "GitHub did not return a readable list".to_string(),
                    };
                    return (seen, Some(reason));
                }
            };
            let Some(rows) = answer[key].as_array() else {
                return (seen, Some("GitHub did not give a usable list".to_string()));
            };
            let total = answer["total_count"].as_u64();
            match total {
                Some(total) if *expected.get_or_insert(total) != total => {
                    gap.get_or_insert_with(|| "GitHub changed the list total during the read".to_string());
                }
                None => {
                    gap.get_or_insert_with(|| "GitHub did not give a usable list total".to_string());
                }
                Some(_) => {}
            }
            if rows.len() > PAGE {
                gap.get_or_insert_with(|| "GitHub exceeded the requested page size".to_string());
            }
            for row in rows {
                let (Some(id), Some(value)) = (row["id"].as_u64(), read(row)) else {
                    gap.get_or_insert_with(|| "a listed entry has no readable ID or status".to_string());
                    continue;
                };
                match seen.entry(id) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(value);
                    }
                    std::collections::btree_map::Entry::Occupied(entry) if *entry.get() != value => {
                        gap.get_or_insert_with(|| "GitHub gave conflicting states for an entry".to_string());
                    }
                    std::collections::btree_map::Entry::Occupied(_) => {}
                }
            }
            if rows.len() != PAGE || expected.is_none_or(|total| (page * PAGE) as u64 >= total) {
                if page == PAGES && rows.len() == PAGE {
                    gap.get_or_insert_with(|| "the list reached the page limit".to_string());
                }
                if expected.is_some_and(|total| seen.len() as u64 != total) {
                    gap.get_or_insert_with(|| "the distinct entries do not match GitHub's list total".to_string());
                }
                return (seen, gap);
            }
        }
        (seen, Some("the list page limit was reached".to_string()))
    }
}

impl Api for Gh {
    async fn queue(&self, remaining: &mut usize) -> service::QueueCounts {
        let mut runs = std::collections::BTreeSet::new();
        let mut gaps = std::collections::BTreeSet::new();
        for status in ACTIVE_RUNS {
            let path = format!("repos/{}/actions/runs?status={status}", self.repository);
            let (listed, gap) = self
                .queue_list(&path, "workflow_runs", remaining, |run| {
                    ACTIVE_RUNS.contains(&run["status"].as_str()?).then_some(())
                })
                .await;
            runs.extend(listed.into_keys());
            if let Some(gap) = gap {
                gaps.insert(format!("Reading {status} workflow runs: {gap}"));
            }
        }
        let mut jobs = BTreeMap::new();
        let mut observed = false;
        for run in runs {
            if *remaining == 0 {
                gaps.insert("The request limit left some job lists unread".to_string());
                break;
            }
            let path = format!("repos/{}/actions/runs/{run}/jobs?filter=latest", self.repository);
            let (listed, gap) = self.queue_list(&path, "jobs", remaining, QueueJob::read).await;
            observed |= gap.is_none() || !listed.is_empty();
            if let Some(gap) = gap {
                gaps.insert(format!("Reading latest jobs: {gap}"));
            }
            for (id, job) in listed {
                match jobs.entry(id) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(job);
                    }
                    std::collections::btree_map::Entry::Occupied(entry) if *entry.get() != job => {
                        gaps.insert("GitHub gave conflicting job states".to_string());
                    }
                    std::collections::btree_map::Entry::Occupied(_) => {}
                }
            }
        }
        let mut counts = service::QueueCounts {
            observed: observed || gaps.is_empty(),
            ..service::QueueCounts::default()
        };
        for job in jobs.into_values() {
            match job {
                QueueJob::SelfHosted => counts.self_hosted += 1,
                QueueJob::Other => counts.other += 1,
                QueueJob::NoLabels => counts.no_labels += 1,
                QueueJob::Completed
                | QueueJob::InProgress
                | QueueJob::Waiting
                | QueueJob::Pending
                | QueueJob::Requested => {}
            }
        }
        if !gaps.is_empty() {
            counts.gap = Some(gaps.into_iter().collect::<Vec<_>>().join(". "));
        }
        counts
    }

    fn repository(&self) -> &str {
        &self.repository
    }

    async fn pull(&self, number: u64) -> Result<Option<Pull>, Failed> {
        let path = format!("repos/{}/pulls/{number}", self.repository);
        let answer = self.ask("GET", &path, None).await?;
        match answer.status {
            200 => {
                let value = answer.json("GET", &path)?;
                pull(&value)
                    .map(Some)
                    .map_err(|failed| invalid_response(200, "GET", &path, failed))
            }
            404 => Ok(None),
            _ => Err(refused(&answer, "GET", &path)),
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
            .ok_or_else(|| invalid_response(200, "GET", &path, "GitHub's list of pull requests is not a list"))?;
        pulls
            .iter()
            .map(pull)
            .collect::<Result<_, String>>()
            .map_err(|failed| invalid_response(200, "GET", &path, failed))
    }

    async fn open_pulls(&self) -> Result<Vec<Pull>, Failed> {
        self.list_open_pulls("").await
    }

    async fn open_branch_pulls(&self, branch: &str, base: &str) -> Result<Vec<Pull>, Failed> {
        // default: a split always yields the first part of the repository name.
        let owner = self.repository.split('/').next().unwrap_or_default();
        let mut target = String::new();
        for byte in base.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                target.push(char::from(byte));
            } else {
                use std::fmt::Write as _;
                write!(target, "%{byte:02X}").expect("writing to a string cannot fail");
            }
        }
        let filters = format!("&head={owner}:{branch}&base={target}");
        self.list_open_pulls(&filters).await
    }

    async fn open(&self, branch: &str, base: &str, title: &str, body: &str) -> Result<Pull, Failed> {
        let (method, path, asked) = opening(&self.repository, branch, base, title, body);
        pull(&self.json(method, &path, Some(asked), &[201]).await?)
            .map_err(|failed| invalid_response(201, method, &path, failed))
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
                let listed = answer.json("GET", &path)?;
                // The latest page alone is read, and each look asks for it anew: the list of every run is long, and
                // GitHub gives no more than the latest thousand of it, whatever its total. Whether the page is the
                // whole list, GitHub's total says.
                let runs = listed["workflow_runs"]
                    .as_array()
                    .ok_or_else(|| missing_field(&path, "workflow_runs"))?;
                let total = (listed["total_count"].as_u64()).ok_or_else(|| missing_field(&path, "total_count"))?;
                Ok(Listed::Runs {
                    runs: read_all(&path, "workflow_runs", runs, run)?,
                    all: total <= runs.len() as u64,
                    tag: answer.tag,
                })
            }
            304 if tag.is_some() => Ok(Listed::Unchanged),
            304 => Err(invalid_response(
                304,
                "GET",
                &path,
                "GitHub answered unchanged though it was sent no entity tag",
            )),
            _ => Err(refused(&answer, "GET", &path)),
        }
    }

    async fn runs_since(&self, workflow: &str, branch: &str, since: u64) -> Result<Window, Failed> {
        // The `>` is encoded; the time is taken down to the second, which GitHub's condition reads to the second.
        let path = format!(
            "repos/{}/actions/workflows/{workflow}/runs?branch={branch}&event=workflow_dispatch\
             &created=%3E%3D{}&per_page={PAGE}",
            self.repository,
            engine_log::utc(since)
        );
        let mut runs: Vec<Run> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut reported = 0;
        for page in 1..=PAGES {
            let paged = format!("{path}&page={page}");
            let listed = self.json("GET", &paged, None, &[200]).await?;
            let entries = listed["workflow_runs"]
                .as_array()
                .ok_or_else(|| missing_field(&paged, "workflow_runs"))?;
            let total = listed["total_count"]
                .as_u64()
                .ok_or_else(|| missing_field(&paged, "total_count"))?;
            reported = reported.max(total);
            if entries.len() > PAGE {
                return Err(format!(
                    "GitHub's answer to GET {paged} holds {} `workflow_runs`, where a page holds {PAGE}",
                    entries.len(),
                    paged = safe_route(&paged)
                )
                .into());
            }
            // A run made while the pages are read moves the later ones back: the run that ends a page begins the next.
            // Keep each once. A short page ends the read, but the total can show that it ended with runs missing.
            let read = read_all(&paged, "workflow_runs", entries, run)?;
            runs.extend(read.into_iter().filter(|r| seen.insert(r.id)));
            if entries.len() < PAGE {
                let complete = runs.len() as u64 == reported;
                return Ok(Window {
                    runs,
                    pages: page,
                    page_limit: false,
                    complete,
                });
            }
        }
        Ok(Window {
            runs,
            pages: PAGES,
            page_limit: true,
            complete: false,
        })
    }

    async fn nonterminal_runs(&self, workflow: &str, branch: &str) -> Result<Window, Failed> {
        let mut runs = std::collections::BTreeMap::new();
        let mut complete = true;
        let statuses = ["queued", "in_progress", "waiting", "pending", "requested"];
        for status in statuses {
            let path = format!(
                "repos/{}/actions/workflows/{workflow}/runs?branch={branch}&event=workflow_dispatch&status={status}&per_page={PAGE}",
                self.repository
            );
            let listed = self.json("GET", &path, None, &[200]).await?;
            let entries = listed["workflow_runs"]
                .as_array()
                .ok_or_else(|| missing_field(&path, "workflow_runs"))?;
            let total = listed["total_count"]
                .as_u64()
                .ok_or_else(|| missing_field(&path, "total_count"))?;
            complete &= total == entries.len() as u64 && entries.len() <= PAGE;
            for run in read_all(&path, "workflow_runs", entries, run)? {
                if !run.completed {
                    runs.insert(run.id, run);
                }
            }
        }
        Ok(Window {
            runs: runs.into_values().collect(),
            pages: statuses.len(),
            page_limit: false,
            complete,
        })
    }

    async fn one_run(&self, id: RunAt, tag: Option<&str>) -> Result<One, Failed> {
        let path = run_path(&self.repository, id);
        let condition = tag.map(|tag| format!("If-None-Match: {tag}"));
        let flags: Vec<&str> = condition.iter().flat_map(|header| ["-H", header.as_str()]).collect();
        let answer = self.ask_with("GET", &path, None, &flags).await?;
        match answer.status {
            200 => {
                let value = answer.json("GET", &path)?;
                if let Some(repository) = value["repository"]["full_name"].as_str()
                    && !repository.eq_ignore_ascii_case(&self.repository)
                {
                    return Err(invalid_response(
                        200,
                        "GET",
                        &path,
                        Failed::passing("GitHub's answer names a different repository than expected"),
                    ));
                }
                // A run just made may not be filled in yet: the failure is one in passing, as [`read_all`] gives.
                let run = run(&value).ok_or_else(|| {
                    invalid_response(
                        200,
                        "GET",
                        &path,
                        Failed::passing("GitHub's answer has no id, name, status, address or time to read the run by"),
                    )
                })?;
                Ok(One::Run { run, tag: answer.tag })
            }
            304 if tag.is_some() => Ok(One::Unchanged),
            304 => Err(invalid_response(
                304,
                "GET",
                &path,
                "GitHub answered unchanged though it was sent no entity tag",
            )),
            _ => Err(refused(&answer, "GET", &path)),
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
                // A malformed listing is a failed reading even if its JSON ends mid-value.
                let listed: Value = serde_json::from_str(&answer.body).map_err(|error| {
                    invalid_response(
                        answer.status,
                        "GET",
                        &path,
                        format!("GitHub's answer is not JSON: {error}"),
                    )
                })?;
                let runs = (listed["workflow_runs"].as_array()).ok_or_else(|| missing_field(&path, "workflow_runs"))?;
                Ok(Latest::Runs {
                    runs: read_all(&path, "workflow_runs", runs, past)?,
                    tag: answer.tag,
                })
            }
            304 if tag.is_some() => Ok(Latest::Unchanged),
            304 => Err(invalid_response(
                304,
                "GET",
                &path,
                "GitHub answered unchanged though it was sent no entity tag",
            )),
            _ => Err(refused(&answer, "GET", &path)),
        }
    }

    async fn commit_runs(&self, commit: &str, branch: &str) -> Result<(Vec<Pushed>, bool), Failed> {
        let path = format!(
            "repos/{}/actions/runs?head_sha={commit}&branch={}&event=push&exclude_pull_requests=true&per_page=100",
            self.repository,
            query_value(branch),
        );
        let answer = self.json("GET", &path, None, &[200]).await?;
        let runs = (answer["workflow_runs"].as_array()).ok_or_else(|| missing_field(&path, "workflow_runs"))?;
        let total = (answer["total_count"].as_u64()).ok_or_else(|| missing_field(&path, "total_count"))?;
        let pushed = read_all(&path, "workflow_runs", runs, pushed)?;
        Ok((pushed, total <= runs.len() as u64))
    }

    async fn state(&self, workflow: &str) -> Result<String, Failed> {
        let path = format!("repos/{}/actions/workflows/{workflow}", self.repository);
        let answer = self.json("GET", &path, None, &[200]).await?;
        match answer["state"].as_str() {
            Some(state) => Ok(state.to_string()),
            None => Err(missing_field(&path, "state")),
        }
    }

    async fn dispatch_request(
        &self,
        workflow: &str,
        branch: &str,
        inputs: &[(String, String)],
        return_details: bool,
    ) -> Result<DispatchReceipt, Failed> {
        let path = format!("repos/{}/actions/workflows/{workflow}/dispatches", self.repository);
        let inputs: serde_json::Map<String, Value> = (inputs.iter())
            .map(|(name, value)| (name.clone(), Value::String(value.clone())))
            .collect();
        let mut asked = json!({ "ref": branch, "inputs": inputs });
        if return_details {
            asked["return_run_details"] = Value::Bool(true);
        }
        let answer = self.ask("POST", &path, Some(asked)).await?;
        match answer.status {
            200 if return_details => {
                let body = match serde_json::from_str::<Value>(&answer.body) {
                    Ok(body) => body,
                    // default: GitHub accepted the dispatch even though it did not provide readable details.
                    Err(_) => return Ok(DispatchReceipt::InvalidDetails),
                };
                Ok(match body["workflow_run_id"].as_u64() {
                    Some(id) if id != 0 => DispatchReceipt::Run(id),
                    _ => DispatchReceipt::InvalidDetails,
                })
            }
            200 | 204 => Ok(DispatchReceipt::NoDetails),
            _ => Err(refused(&answer, "POST", &path)),
        }
    }

    async fn cancel(&self, run: u64) -> Result<CancelReply, Failed> {
        let path = format!("repos/{}/actions/runs/{run}/cancel", self.repository);
        let answer = self.ask("POST", &path, None).await?;
        match answer.status {
            202 => Ok(CancelReply::Accepted),
            409 => Ok(CancelReply::Conflict),
            408 => Ok(CancelReply::TimedOut(refused(&answer, "POST", &path))),
            400..=499 if answer.limited => Ok(CancelReply::Limited {
                failed: refused(&answer, "POST", &path),
                retry: limit_retry(&answer),
            }),
            400..=499 => Ok(CancelReply::Refused(refused(&answer, "POST", &path))),
            _ => Err(refused(&answer, "POST", &path)),
        }
    }

    async fn rerun_job(&self, job: u64) -> Result<(), Failed> {
        let path = format!("repos/{}/actions/jobs/{job}/rerun", self.repository);
        // GitHub answers 201 where it takes the job again; any other answer is its refusal.
        self.want("POST", &path, None, &[201]).await.map(|_| ())
    }

    async fn jobs(&self, run: RunAt, tag: Option<&str>) -> Result<Jobs, Failed> {
        let path = format!("{}/jobs?per_page=100", run_path(&self.repository, run));
        // As the look at the runs of a workflow does, it names the entity tag of the answer it would give again.
        let condition = tag.map(|tag| format!("If-None-Match: {tag}"));
        let flags: Vec<&str> = condition.iter().flat_map(|header| ["-H", header.as_str()]).collect();
        let answer = self.ask_with("GET", &path, None, &flags).await?;
        match answer.status {
            200 => {
                let listed = answer.json("GET", &path)?;
                let jobs = self.listed(&path, "jobs", listed, 100, Short::Passing).await?;
                Ok(Jobs::Listed {
                    jobs: read_all(&path, "jobs", &jobs, job)?,
                    tag: answer.tag,
                })
            }
            304 if tag.is_some() => Ok(Jobs::Unchanged),
            304 => Err(invalid_response(
                304,
                "GET",
                &path,
                "GitHub answered unchanged though it was sent no entity tag",
            )),
            _ => Err(refused(&answer, "GET", &path)),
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
            named: self.repository.clone(),
            repository,
            organisation,
        }
    }

    async fn branch_head(&self, branch: &str) -> Result<String, Failed> {
        let path = format!("repos/{}/commits/{branch}", self.repository);
        let found = self.json("GET", &path, None, &[200]).await?;
        let sha = found["sha"].as_str().ok_or_else(|| missing_field(&path, "sha"))?;
        Ok(sha.to_string())
    }

    async fn rate_limit(&self) -> Result<RateLimit, Failed> {
        let listed = self.json("GET", "rate_limit", None, &[200]).await?;
        let core = &listed["resources"]["core"];
        let number = |key: &str| {
            core[key]
                .as_u64()
                .ok_or_else(|| missing_field("rate_limit", &format!("resources.core.{key}")))
        };
        Ok(RateLimit {
            limit: number("limit")?,
            remaining: number("remaining")?,
            resets: number("reset")?.saturating_mul(1000),
        })
    }

    async fn artifact(&self, run: u64, name: &str) -> Result<Option<Vec<Artifact>>, Failed> {
        let path = format!("repos/{}/actions/runs/{run}/artifacts?per_page=100", self.repository);
        let first = self.json("GET", &path, None, &[200]).await?;
        let listed = self.listed(&path, "artifacts", first, 100, Short::Refused).await?;
        let mut artifacts = Vec::new();
        let artifacts_by_name =
            newest_of_each_name(&listed, name).map_err(|failed| invalid_response(200, "GET", &path, failed))?;
        for (name, taken) in artifacts_by_name {
            let zip = format!("repos/{}/actions/artifacts/{}/zip", self.repository, taken.id);
            // The bytes of a zip hold escape sequences as any others, which `gh` refuses unless told to allow them.
            let args = ["api", zip.as_str(), "--allow-escape-sequences"];
            let request = format!("GitHub GET {}", safe_route(&zip));
            let bytes = self.output_bytes(&args, "GET", &request, self.limit).await?;
            let files =
                unzipped(&bytes).map_err(|_| format!("{request}: the artifact archive could not be unpacked"))?;
            artifacts.push(Artifact { name, files, taken });
        }
        Ok(artifacts
            .iter()
            .any(|artifact| !artifact.files.is_empty())
            .then_some(artifacts))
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
            Err(refused(&answer, "GET", &path))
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
        read_pulls(&answer, base, commits).map_err(|failed| {
            // An explicit GraphQL refusal already names its response. Add it to failures that read the data.
            if failed.http.is_some() {
                failed
            } else {
                invalid_response(200, method, &path, failed)
            }
        })
    }

    async fn ready(&self, node: &str) -> Result<(), Failed> {
        let (method, path, asked) = readying(node);
        let answer = self.json(method, &path, Some(asked), &[200]).await?;
        // GraphQL says what it refused with a status of 200.
        match answer["errors"].as_array() {
            Some(errors) if !errors.is_empty() => Err(graphql_refusal("did not make the pull request ready", errors)),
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

    async fn check_runs(&self, commit: &str, name: &str, app: u64) -> Result<Vec<CheckRun>, Failed> {
        let path = format!(
            "repos/{}/commits/{commit}/check-runs?check_name={}&app_id={app}&filter=all&per_page={CHECK_RUNS_PAGE}",
            self.repository,
            query_value(name)
        );
        let first = self.json("GET", &path, None, &[200]).await?;
        let listed = self
            .listed(&path, "check_runs", first, CHECK_RUNS_PAGE, Short::Refused)
            .await?;
        listed
            .iter()
            .map(check_run)
            .collect::<Result<_, String>>()
            .map_err(|failed| invalid_response(200, "GET", &path, failed))
    }

    async fn create_check_run(&self, made: &NewCheckRun) -> Result<CheckRun, Failed> {
        let (method, path, asked) = recording(&self.repository, made);
        let answer = self.ask(method, &path, Some(asked)).await?;
        if answer.status != 201 {
            return Err(refused(&answer, method, &path).with_http(answer.status, HttpRequest::CreateCheckRun));
        }
        check_run(&answer.json(method, &path)?).map_err(|failed| invalid_response(answer.status, method, &path, failed))
    }
}

/// How many check runs a page of GitHub's list of a commit's holds, at most.
const CHECK_RUNS_PAGE: usize = 100;

/// The text as a value of a query's parameter: its letters, digits and `-._~` as they are, every other byte as `%` and
/// its two hexadecimal digits.
fn query_value(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => encoded.push(char::from(byte)),
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }
    encoded
}

// external-format(conclusion): GitHub's REST API
/// The request that records a check run on a commit as a completed one that succeeded: `GET` of it lists it on the
/// commit, with the App that made it, which GitHub sets and nobody else can.
pub(crate) fn recording(repository: &str, made: &NewCheckRun) -> Request {
    let path = format!("repos/{repository}/check-runs");
    let asked = json!({
        "name": made.name,
        "head_sha": made.commit,
        "status": "completed",
        "conclusion": "success",
        "output": { "title": made.title, "summary": made.summary, "text": made.text },
    });
    ("POST", path, asked)
}

/// A check run, as GitHub's REST API gives it; why not where it has no name or address.
fn check_run(value: &Value) -> Result<CheckRun, String> {
    let text = |at: &Value, what: &str| {
        at.as_str()
            .map(str::to_string)
            .ok_or(format!("a check run has no {what}"))
    };
    Ok(CheckRun {
        name: text(&value["name"], "name")?,
        app: value["app"]["id"].as_u64(),
        url: text(&value["html_url"], "address")?,
        // default: a check run with no text says nothing, as GitHub gives a null `text`.
        text: value["output"]["text"].as_str().unwrap_or_default().to_string(),
    })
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
        return Err(graphql_refusal(
            "did not say which pull requests the commits are part of",
            errors,
        ));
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
    let mut status_line = lines.next()?.split_whitespace();
    status_line.next()?.strip_prefix("HTTP/")?;
    // default: a malformed HTTP status leaves no answer to classify, and the caller reports it.
    let status: u16 = status_line.next()?.parse().ok()?;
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
pub(super) fn refused(answer: &Answer, method: &str, path: &str) -> Failed {
    let why = refusal_at(answer, method, path);
    let failed = if answer.status >= 500 {
        Failed::held(why, Obstacle::Fault, answer.retry)
    } else if answer.limited {
        Failed::held(why, Obstacle::Limit, Some(limit_retry(answer)))
    } else {
        Failed::refused(why)
    };
    failed.with_http(answer.status, method)
}

fn limit_retry(answer: &Answer) -> Retry {
    // default: GitHub asks for at least a minute where it gives no wait.
    answer.retry.unwrap_or(Retry::In(LIMIT_WAIT))
}

/// Only the method and repository-relative route identify a request in diagnostics.
pub(super) fn safe_route(path: &str) -> &str {
    // default: a path without a query or fragment is reported as it stands if it is a safe relative route.
    let route = path.split(['?', '#']).next().unwrap_or(path);
    if !route.starts_with('/')
        && !route.contains("//")
        && route
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte))
    {
        route
    } else {
        "[request path withheld]"
    }
}

pub(super) fn no_answer(request: &str, status: std::process::ExitStatus, stderr: &str) -> Failed {
    let failed = told_by_its_words(stderr.to_owned());
    let why = if failed.hindrance.is_some() {
        format!("{request} gave no answer because the connection failed ({status})")
    } else if let Some(reason) = safe_reason(stderr.trim()) {
        format!("{request}: {reason}")
    } else {
        format!("{request} gave no answer ({status}, cause unknown)")
    };
    failed.said(|_| why)
}

/// The CLI's diagnostic for an HTTP response when it reads binary data without headers.
fn command_status(stderr: &str) -> Option<u16> {
    let line = stderr.lines().next()?.trim();
    let digits = if let Some((status, _)) = line.strip_prefix("HTTP ").and_then(|line| line.split_once(": ")) {
        status
    } else if let Some(status) = line.strip_prefix("gh: HTTP ").filter(|status| status.len() == 3) {
        status
    } else {
        let (_, status) = line.strip_prefix("gh: ")?.rsplit_once(" (HTTP ")?;
        status.strip_suffix(')')?
    };
    // default: if the command did not report a numeric HTTP status, classify the failure as no answer.
    let status = digits.parse::<u16>().ok()?;
    (digits.len() == 3 && (100..=599).contains(&status)).then_some(status)
}

fn command_failure(method: &str, request: &str, status: std::process::ExitStatus, stderr: &str) -> Failed {
    let Some(http) = command_status(stderr) else {
        return no_answer(request, status, stderr);
    };
    let why = format!(
        "HTTP {http}: {} ({request}, further cause unknown)",
        status_reason(http)
    );
    let failed = match http {
        500..=599 => Failed::held(why, Obstacle::Fault, None),
        429 => Failed::held(why, Obstacle::Limit, Some(Retry::In(LIMIT_WAIT))),
        403 if stderr.to_ascii_lowercase().contains("rate limit") => {
            Failed::held(why, Obstacle::Limit, Some(Retry::In(LIMIT_WAIT)))
        }
        _ => Failed::refused(why),
    };
    failed.with_http(http, method)
}

fn status_reason(status: u16) -> &'static str {
    match status {
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        408 => "Request Timeout",
        409 => "Conflict",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500..=599 => "GitHub server error",
        _ => "Unexpected response",
    }
}

fn refusal_at(answer: &Answer, method: &str, path: &str) -> String {
    format!("{} ({method} {})", refusal(answer), safe_route(path))
}

/// A response may echo request values. Say only recognized reasons, independent of the wording of other messages.
fn refusal(answer: &Answer) -> String {
    // default: a body that is not JSON supplies no reason beyond the status.
    let said: Value = serde_json::from_str(&answer.body).unwrap_or(Value::Null);
    let mut messages = Vec::new();
    messages.extend(said["message"].as_str());
    // The answer of a merge that cannot be made gives its words in `details`.
    messages.extend(said["details"]["message"].as_str());
    for error in said["errors"].as_array().into_iter().flatten() {
        if let Some(message) = error["message"].as_str().or_else(|| error.as_str()) {
            messages.push(message);
        }
    }
    let reasons: Vec<&str> = messages.into_iter().filter_map(safe_reason).collect();
    if reasons.is_empty() {
        return format!(
            "HTTP {}: {} (further cause unknown)",
            answer.status,
            status_reason(answer.status)
        );
    }
    format!("HTTP {}: {}", answer.status, reasons.join("; "))
}

fn graphql_refusal(action: &str, errors: &[Value]) -> Failed {
    let mut why = format!("HTTP 200 (POST graphql): GitHub {action}");
    let mut reasons = errors
        .iter()
        .filter_map(|error| safe_reason(error["message"].as_str()?))
        .peekable();
    if reasons.peek().is_none() {
        why.push_str(" (cause unknown)");
    }
    for reason in reasons {
        why.push_str(". ");
        why.push_str(reason);
    }
    Failed::refused(why).with_http(200, "POST")
}

fn safe_reason(message: &str) -> Option<&'static str> {
    const REASONS: &[&str] = &[
        "Not Found",
        "Bad credentials",
        "Forbidden",
        "A JSON web token could not be decoded",
        "Resource not accessible by integration",
        "Resource not accessible by personal access token",
        "Head branch was modified. Review and try the merge again.",
        "Validation Failed",
        "A pull request already exists",
        "No ref found",
        "Could not resolve to a Repository",
        "You have exceeded a secondary rate limit",
        "could not view the release",
        "a release with the same tag name already exists",
    ];
    REASONS.iter().copied().find(|reason| *reason == message)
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
        _ => return Err("GitHub did not give a recognized pull request state".to_string()),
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
/// not left out of what is read. An entry GitHub has made and not yet filled in, as a job just begun, is read whole a
/// moment later, so the failure is one in passing: the round is tried again after a wait, and pauses the work only where
/// the list stays unreadable through every try.
fn read_all<T>(path: &str, key: &str, entries: &[Value], read: fn(&Value) -> Option<T>) -> Result<Vec<T>, Failed> {
    let read: Vec<T> = entries.iter().filter_map(read).collect();
    match entries.len() - read.len() {
        0 => Ok(read),
        left => Err(Failed::passing(format!(
            "GitHub's answer to GET {path} lists {left} of its {} `{key}` with no id, name, status, address or time to \
             read them by",
            entries.len(),
            path = safe_route(path)
        ))),
    }
}

fn run_path(repository: &str, run: RunAt) -> String {
    let path = format!("repos/{repository}/actions/runs/{}", run.id);
    match run.attempt {
        Some(attempt) => format!("{path}/attempts/{attempt}"),
        None => path,
    }
}

// external-format(conclusion): GitHub's REST API
/// A run of a workflow, as GitHub's REST API lists it; none for one with no number, title, status, address or time it
/// was made.
fn run(run: &Value) -> Option<Run> {
    let status = run["status"].as_str()?;
    if !matches!(
        status,
        "queued" | "in_progress" | "waiting" | "pending" | "requested" | "completed"
    ) {
        return None;
    }
    let completed = status == "completed";
    let conclusion = run["conclusion"].as_str().filter(|_| completed);
    let lasted = (run["run_started_at"].as_str())
        .zip(run["updated_at"].as_str())
        .and_then(|(from, to)| seconds_between(from, to))
        .filter(|_| completed);
    let (took, cancelled_after) = match conclusion {
        Some("cancelled") => (None, lasted),
        _ => (lasted, None),
    };
    Some(Run {
        id: run["id"].as_u64()?,
        title: run["display_title"].as_str()?.to_string(),
        started: matches!(status, "in_progress" | "completed"),
        completed,
        conclusion: conclusion.map(str::to_string),
        url: run["html_url"].as_str()?.to_string(),
        took,
        cancelled_after,
        created: millis(run["created_at"].as_str()?)?,
        attempt: run["run_attempt"].as_u64(),
    })
}

/// A run that a push started, as GitHub's REST API lists it, with the file of its workflow, which `path` gives as
/// `.github/workflows/<name>`, or as that with `@<ref>` after it, and the branch it ran on; none for one that is no run
/// ([`run`]) or has no `path` or `head_branch`.
fn pushed(entry: &Value) -> Option<Pushed> {
    let path = entry["path"].as_str()?;
    // default: a `path` with no `@<ref>` after it is the file itself.
    let path = path.split_once('@').map_or(path, |(file, _)| file);
    Some(Pushed {
        path: path.to_string(),
        branch: entry["head_branch"].as_str()?.to_string(),
        run: run(entry)?,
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
    let outcome = outcome(job);
    // Only a job that ran to a conclusion has a time to give; one cancelled or not complete did not finish.
    let took = took(job, &outcome);
    // A runner that took a job names it; GitHub gives null before one has, and a name of nothing is none.
    let runner = job["runner_name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .map(str::to_string);
    let cut_after = match outcome {
        Outcome::Broken(_) if runner.is_some() => ran_for(job),
        _ => None,
    };
    // A job that a runner took has waited from when GitHub created it to when it started; one that did not run, or has
    // not been taken, has not.
    let queued = match outcome {
        // A job cut off before a runner took it waited for none, so it says nothing of how long one is waited for.
        Outcome::Broken(_) if runner.is_none() => None,
        Outcome::Passed | Outcome::Failed(_) | Outcome::Pending | Outcome::Broken(_) | Outcome::Unknown(_) => {
            job["created_at"]
                .as_str()
                .zip(job["started_at"].as_str())
                .and_then(|(from, to)| seconds_between(from, to))
        }
        _ => None,
    };
    Some(Check {
        id: job["id"].as_u64()?,
        name: job["name"].as_str()?.to_string(),
        outcome,
        url: job["html_url"].as_str().map(str::to_string),
        took,
        cut_after,
        queued,
        labels: (job["labels"].as_array().into_iter().flatten())
            .filter_map(|label| label.as_str().map(str::to_string))
            .collect(),
        runner,
        created: job["created_at"].as_str().and_then(millis),
        failed_step: (job["steps"].as_array().into_iter().flatten())
            .find(|step| step["conclusion"].as_str() == Some("failure"))
            .and_then(|step| step["name"].as_str())
            .map(str::to_string),
        unsettled: None,
        steps: job_steps(job),
    })
}

// external-format(conclusion): GitHub's REST API
/// What became of a job or of a step, by the words GitHub gives both: a job or step GitHub gives a conclusion and a
/// time it completed at has ended by that conclusion, whatever its status says; one that did not run is skipped; one no
/// runner has taken is queued.
fn outcome(entry: &Value) -> Outcome {
    let status = match (entry["conclusion"].as_str(), entry["completed_at"].as_str()) {
        (Some(_), Some(_)) => Some("completed"),
        _ => entry["status"].as_str(),
    };
    match (status, entry["conclusion"].as_str()) {
        (Some("completed"), Some("skipped")) => Outcome::Skipped,
        (Some("completed"), Some("success" | "neutral")) => Outcome::Passed,
        (Some("completed"), Some(how @ ("failure" | "timed_out"))) => Outcome::Failed(how.to_string()),
        (Some("completed"), Some(how)) => Outcome::Broken(how.to_string()),
        (Some("completed"), None) => Outcome::Broken("no conclusion".to_string()),
        (Some("in_progress"), _) => Outcome::Pending,
        // A job no runner has taken, whichever word GitHub has for waiting.
        (Some("queued" | "waiting" | "pending" | "requested"), _) => Outcome::Queued,
        (status, _) => Outcome::Unknown(status.map(str::to_string)),
    }
}

/// How long a job or a step took, in whole seconds, from its start to its end as GitHub records them: only for one that
/// ran to a conclusion of passed or failed, and none where GitHub gives no usable start or end.
fn took(entry: &Value, outcome: &Outcome) -> Option<u64> {
    match outcome {
        Outcome::Passed | Outcome::Failed(_) => ran_for(entry),
        _ => None,
    }
}

/// The whole seconds from the start of a job or a step to its end, where GitHub gives both.
fn ran_for(entry: &Value) -> Option<u64> {
    (entry["started_at"].as_str().zip(entry["completed_at"].as_str())).and_then(|(from, to)| seconds_between(from, to))
}

/// The steps of a job as GitHub's REST API lists them, in the order it lists them, those with a name.
fn job_steps(job: &Value) -> Vec<Step> {
    (job["steps"].as_array().into_iter().flatten())
        .filter_map(step)
        .collect()
}

/// A step of a job as GitHub's REST API lists it; none for one with no name.
fn step(step: &Value) -> Option<Step> {
    let outcome = outcome(step);
    let reported_time = step["started_at"]
        .as_str()
        .and_then(timestamp_second)
        .zip(step["completed_at"].as_str().and_then(timestamp_second))
        .filter(|(start, finish)| start <= finish)
        .map(|(start, finish)| start..=finish);
    Some(Step {
        name: step["name"].as_str()?.to_string(),
        took: took(step, &outcome),
        outcome,
        reported_time,
    })
}

/// UTC second of a GitHub timestamp, which can include fractional seconds and a numeric offset.
pub(super) fn timestamp_second(stamp: &str) -> Option<i64> {
    let (whole, tail) = stamp.split_at_checked(19)?;
    let (fraction, zone) = tail.split_at(tail.find(['Z', '+', '-'])?);
    if !fraction.is_empty()
        && !fraction
            .strip_prefix('.')
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit()))
    {
        return None;
    }
    let seconds = epoch(&format!("{whole}Z"))?;
    match zone.as_bytes() {
        b"Z" => Some(seconds),
        [
            sign @ (b'+' | b'-'),
            h1 @ b'0'..=b'9',
            h2 @ b'0'..=b'9',
            b':',
            m1 @ b'0'..=b'9',
            m2 @ b'0'..=b'9',
        ] => {
            let pair = |one: &u8, two: &u8| i64::from((one - b'0') * 10 + (two - b'0'));
            let hour = pair(h1, h2);
            let minute = pair(m1, m2);
            let offset = (hour * 60 + minute) * 60;
            (hour <= 23 && minute <= 59).then_some(if *sign == b'+' {
                seconds - offset
            } else {
                seconds + offset
            })
        }
        _ => None,
    }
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
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = engine_log::days_from_civil(year, month, day)?;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// What the engine says of a `gh` it stopped at its limit, in the words the connection's failures are told by
/// ([`crate::acts::failing`]).
fn timed_out(what: &str, limit: Duration) -> String {
    format!("{what} did not end within {} seconds, and was stopped", limit.as_secs())
}

/// Of the artifacts GitHub lists for a run, those of this name or named for jobs under it, one for each name: the one
/// made last, then of the highest id. GitHub's ids do not follow the time an artifact was made
/// (research/rerun-in-the-same-run-read.md), and a job run again in its run leaves an artifact of its name beside the
/// one of the attempt before; an expired one is not there to read. A workflow that merges its jobs' artifacts into one
/// can still put an earlier attempt's results into the newest merged one, as the merge takes the highest id; the engine's
/// own run again of the job that sums up the others is not touched, each other job's artifact having one copy.
fn newest_of_each_name(listed: &[Value], name: &str) -> Result<BTreeMap<String, Taken>, String> {
    let mine = format!("{name}-");
    let mut newest: BTreeMap<String, Taken> = BTreeMap::new();
    for entry in listed {
        let missing = |what: &str| format!("an artifact GitHub lists has no `{what}`");
        let named = entry["name"].as_str().ok_or_else(|| missing("name"))?;
        if !(named == name || named.starts_with(&mine)) {
            continue;
        }
        if entry["expired"].as_bool().ok_or_else(|| missing("expired"))? {
            continue;
        }
        let id = entry["id"].as_u64().ok_or_else(|| missing("id"))?;
        let created = entry["created_at"].as_str().ok_or_else(|| missing("created_at"))?;
        let held = newest.entry(named.to_string()).or_insert_with(|| Taken {
            id,
            created: created.to_string(),
            copies: 0,
        });
        held.copies += 1;
        // GitHub words each time alike, `2026-12-16T13:27:45Z`, so that the texts order as the times do.
        if (created, id) > (held.created.as_str(), held.id) {
            (held.id, held.created) = (id, created.to_string());
        }
    }
    Ok(newest)
}

/// The files of a zip, each by its path in it.
fn unzipped(bytes: &[u8]) -> Result<Vec<File>, String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for at in 0..archive.len() {
        let mut entry = archive.by_index(at).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let path = entry.name().map_err(|e| e.to_string())?.into_owned();
        let mut held = Vec::new();
        entry.read_to_end(&mut held).map_err(|e| format!("{path}: {e}"))?;
        files.push((path, held));
    }
    Ok(files)
}

mod release;

pub use release::{GhOffsite, KeptWorks, UPLOAD_RATE};

#[cfg(test)]
mod tests;
