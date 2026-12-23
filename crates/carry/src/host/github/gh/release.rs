//! The copies of the database kept off the machine, as assets of a release of a private repository on GitHub, asked
//! with the same runner of `gh` as the host: the environment cleared, the token only as `GH_TOKEN`, a configuration
//! directory of its own, a call that does not end stopped and killed, and nothing secret in a failure's words. The token
//! is the engine's GitHub App's, as the host's is, got by an App of the copies' own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use backup::{Offsite, RELEASE};
use service::Clock;

use super::Gh;
use crate::git;
use crate::host::github::{App, Credential, network_with};
use crate::programs::Git;
use crate::settings;
use delivery::{Delivery, Spec, aside_of};

/// The lowest rate, in bytes a second, that an upload of a copy is expected to go at. The limit of an upload is the
/// runner's own limit, which fits an answer from GitHub, and the time the copy takes at this rate.
///
/// This is a judgment, not a measurement: nothing that implemented it could upload to GitHub. It is set low on purpose,
/// 64 KiB a second or about half a megabit, because the limit exists to end a call that hangs and not to judge the
/// owner's line. Too tight, a copy on a slow line would be killed on every hourly try, never be uploaded, and waste the
/// bandwidth each try used; too loose, a call that hangs costs only a later try. At this rate a copy of 200 MB is bounded
/// under an hour. It is no setting: there is no value the owner needs to tune under so loose a bound.
pub const UPLOAD_RATE: u64 = 64 * 1024;

/// The works of a project on GitHub, as they are kept off the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptWorks {
    /// The name the installation gives the project.
    project: String,
    /// Its clone.
    clone: PathBuf,
    /// The reference of the clone that holds main's head as GitHub last gave it.
    main: String,
}

impl KeptWorks {
    /// The works of this project, none for one on no host but the machine, whose works are sent nowhere.
    pub fn of(name: &str, project: &settings::Project) -> Option<KeptWorks> {
        project.github.as_ref()?;
        Some(KeptWorks {
            project: name.to_string(),
            clone: project.repo.clone(),
            main: crate::host::kept_main(project),
        })
    }
}

/// A release of a private repository on GitHub, reached with `gh` and the token it is given, and that repository's
/// refs under `refs/kept/`, where the works' branches of the projects are kept.
pub struct GhOffsite {
    gh: Gh,
    /// The works of each project on GitHub.
    works: Vec<KeptWorks>,
    /// The address git pushes the branches to.
    url: String,
}

/// A project's name as a part of a ref's name: every character that is not a letter, a digit, `-` or `_` as `=` and
/// its bytes in hexadecimal, so that any name is one and no two are the same.
fn in_ref(project: &str) -> String {
    project
        .chars()
        .map(|c| match c {
            c if c.is_alphanumeric() || c == '-' || c == '_' => c.to_string(),
            c => (c.to_string().bytes()).map(|b| format!("={b:02X}")).collect(),
        })
        .collect()
}

/// The most lines of one kind that why a push failed says: a push names every work's branch of a project, and why is
/// kept, logged and shown to the owner.
const MOST_LINES: usize = 10;

/// Why a push failed: the lines of the references refused and of what git said of it, the first of each and how many
/// more there were. The lines of the other references, which `--porcelain` lists too, those up to date among them, say
/// nothing of the failure.
fn why_not<'a>(refused: impl Iterator<Item = &'a str>, err: &'a str) -> String {
    let mut why = Vec::new();
    for lines in [refused.collect::<Vec<_>>(), err.lines().collect()] {
        why.extend(lines.iter().take(MOST_LINES).map(|line| line.to_string()));
        if lines.len() > MOST_LINES {
            why.push(format!("({} more lines left out)", lines.len() - MOST_LINES));
        }
    }
    why.join("\n")
}

/// The clone's works' branches and kept heads that its main, as GitHub last gave it, does not hold, the oldest commit
/// first, a line `<commit> <name>` each; all of them where the clone holds no such main.
async fn local_references(works: &KeptWorks) -> Result<String, String> {
    let not_merged = format!("--no-merged={}", works.main);
    let mut args = vec![
        "for-each-ref",
        "--sort=committerdate",
        "--format=%(objectname) %(refname)",
        &not_merged,
        "refs/heads/work-*",
        "refs/wf-agents",
    ];
    let listed = git::said(Git::Read, &works.clone, &args).await?;
    if listed.ok {
        return Ok(listed.out);
    }
    args.retain(|arg| *arg != not_merged);
    let listed = git::said(Git::Read, &works.clone, &args).await?;
    match listed.ok {
        true => Ok(listed.out),
        false => Err(listed.err),
    }
}

/// Each listed reference to be kept, as its commit and name: all but a kept head that holds what its branch holds.
fn to_keep(listed: &str) -> Vec<(&str, &str)> {
    let all: Vec<(&str, &str)> = listed.lines().filter_map(|line| line.split_once(' ')).collect();
    let branches: BTreeMap<&str, &str> = (all.iter())
        .filter_map(|(commit, name)| Some((name.strip_prefix("refs/heads/")?, *commit)))
        .collect();
    (all.into_iter())
        .filter(|(commit, name)| {
            (name.strip_prefix("refs/wf-agents/")).is_none_or(|branch| branches.get(branch) != Some(commit))
        })
        .collect()
}

impl GhOffsite {
    /// The release of the repository the settings of the copies name, reached with their command line as the engine's
    /// GitHub App the settings name, the command keeping its configuration in this directory, the App's tokens judged
    /// by the time this clock reads; or why not, where the App's private key cannot be read.
    pub fn new(
        backup: &settings::Backup,
        app: &settings::GitHubApp,
        works: Vec<KeptWorks>,
        config_dir: &Path,
        clock: Arc<dyn Clock>,
    ) -> Result<GhOffsite, String> {
        let app = App::new(app, clock)?;
        let credential = Credential::App(Arc::new(app));
        let mut place = GhOffsite::with(&backup.gh, &backup.repository, credential, config_dir);
        place.works = works;
        Ok(place)
    }

    /// The release of the repository `owner/name`, reached with this command line and the token this credential gives,
    /// keeping the command's configuration in this directory.
    pub(crate) fn with(command: &str, repository: &str, credential: Credential, config_dir: &Path) -> GhOffsite {
        GhOffsite {
            gh: Gh::new(command, repository, credential, config_dir),
            works: Vec::new(),
            url: format!("https://github.com/{repository}.git"),
        }
    }

    /// The same, keeping the branches of these projects at this address.
    #[cfg(test)]
    pub(crate) fn keeping(mut self, works: Vec<KeptWorks>, url: &str) -> GhOffsite {
        self.works = works;
        self.url = url.to_string();
        self
    }

    /// The same, giving any call up after this long, the floor of an upload's limit.
    #[cfg(test)]
    pub(crate) fn within(self, limit: Duration) -> GhOffsite {
        GhOffsite {
            gh: self.gh.within(limit),
            ..self
        }
    }

    /// How long an upload of a file of this many bytes may take before it is given up: the runner's limit, then the time
    /// the file takes at the lowest rate.
    pub(crate) fn upload_limit(floor: Duration, bytes: u64) -> Duration {
        floor + Duration::from_secs(bytes / UPLOAD_RATE)
    }

    fn repository(&self) -> &str {
        &self.gh.repository
    }

    /// Pushes under `refs/kept/<project>/` what the project's works' branches and kept heads hold that is not kept
    /// there and that its main does not hold, oldest first, a batch at a time. Nothing kept is lost there: a branch
    /// deleted here stays, and one that no longer holds what is kept of it, being made again under its name or
    /// rewritten, is pushed beside it, under `aside/`, by its commit. A batch of which nothing was kept is halved and
    /// tried again after the others.
    async fn keep_of(&self, works: &KeptWorks) -> Result<(), String> {
        let kept = format!("refs/kept/{}", in_ref(&works.project));
        let listed = local_references(works).await?;
        let with = self.access(&works.clone).await?;
        let pattern = format!("{kept}/*");
        let there = git::said_with(Git::Remote, &works.clone, &with, &["ls-remote", &self.url, &pattern]).await?;
        if !there.ok {
            return Err(why_not(std::iter::empty(), &there.err));
        }
        let there: BTreeMap<&str, &str> = (there.out.lines())
            .filter_map(|line| line.split_once('\t').map(|(commit, name)| (name, commit)))
            .collect();
        let wanted: Vec<Spec> = (to_keep(&listed).into_iter())
            .filter_map(|(commit, name)| {
                // default: every reference listed begins with `refs/`.
                let under = name.strip_prefix("refs/").unwrap_or(name);
                let to = format!("{kept}/{under}");
                let aside = aside_of(&kept, &to, commit);
                (there.get(to.as_str()) != Some(&commit) && !there.contains_key(aside.as_str())).then(|| Spec {
                    commit: commit.to_string(),
                    to,
                })
            })
            .collect();
        let mut delivery = Delivery::new(kept, wanted);
        while let Some(batch) = delivery.next() {
            // What keeps a push from being made at all ends the project here: a smaller batch would not mend it.
            let with = self.access(&works.clone).await?;
            let pushed = match self.push(&works.clone, &with, &batch).await {
                Ok(pushed) => pushed,
                Err(why) => git::Said {
                    ok: false,
                    code: None,
                    out: String::new(),
                    err: why,
                },
            };
            delivery.settle(&batch, pushed);
        }
        delivery.ended()
    }

    /// What a command of git that reaches the place is given, made anew before each: the check of the clone's
    /// configuration and a token that is still good.
    async fn access(&self, clone: &Path) -> Result<git::With, String> {
        network_with(clone, Some(&self.gh.credential))
            .await
            .map_err(|why| why.to_string())
    }

    /// Pushes these from the clone to the place the branches are kept, saying what came of each reference.
    async fn push(&self, clone: &Path, with: &git::With, batch: &[Spec]) -> Result<git::Said, String> {
        let refspecs: Vec<String> = (batch.iter())
            .map(|spec| format!("{}:{}", spec.commit, spec.to))
            .collect();
        let mut args = vec![
            "push",
            "--porcelain",
            "--no-verify",
            "--recurse-submodules=no",
            &self.url,
        ];
        args.extend(refspecs.iter().map(String::as_str));
        git::said_with(Git::Remote, clone, with, &args).await
    }

    /// Makes the release where it is not there, which is not the latest and holds the copies as assets. Where it can be
    /// neither seen nor made, that is the error.
    async fn ensure_release(&self) -> Result<(), String> {
        let view = [
            "release",
            "view",
            RELEASE,
            "--repo",
            self.repository(),
            "--json",
            "tagName",
        ];
        if self.gh.output(&view, self.gh.limit).await.is_ok() {
            return Ok(());
        }
        self.create().await
    }

    /// Makes the release, which is not the latest and holds the copies as assets; why where it cannot be made, as where
    /// it is there already.
    async fn create(&self) -> Result<(), String> {
        let create = [
            "release",
            "create",
            RELEASE,
            "--repo",
            self.repository(),
            "--title",
            "Database backups",
            "--notes",
            "Copies of the wf-agents database, compressed, the newest kept.",
            "--latest=false",
        ];
        self.gh.output(&create, self.gh.limit).await?;
        Ok(())
    }
}

mod delivery;
#[cfg(test)]
mod tests;

impl Offsite for GhOffsite {
    async fn private(&self) -> Result<bool, String> {
        let path = format!("repos/{}", self.repository());
        let found = self.gh.json("GET", &path, None, &[200]).await?;
        found["private"]
            .as_bool()
            .ok_or_else(|| "GitHub's answer about the repository does not say whether it is private".to_string())
    }

    async fn upload(&self, file: &Path) -> Result<(), String> {
        let size = (std::fs::metadata(file).map_err(|e| format!("{}: {e}", file.display()))?).len();
        self.ensure_release().await?;
        let file = file.to_string_lossy().into_owned();
        let args = [
            "release",
            "upload",
            RELEASE,
            file.as_str(),
            "--repo",
            self.repository(),
            "--clobber",
        ];
        let limit = GhOffsite::upload_limit(self.gh.limit, size);
        self.gh.output(&args, limit).await?;
        Ok(())
    }

    async fn list(&self) -> Result<Vec<String>, String> {
        let args = [
            "release",
            "view",
            RELEASE,
            "--repo",
            self.repository(),
            "--json",
            "assets",
            "--jq",
            ".assets[].name",
        ];
        // The listing is the look at whether the release is there. Where it cannot be listed, the release is made,
        // which holds nothing then: so a place with no release is an empty one, and a listing that fails for any other
        // reason fails to make a release that is there, or one where none can be reached, and is an error, never an
        // empty place.
        match self.gh.output(&args, self.gh.limit).await {
            Ok(listed) => Ok(listed.lines().map(str::to_string).collect()),
            Err(unlisted) => match self.create().await {
                Ok(()) => Ok(Vec::new()),
                Err(why) => Err(format!("{}; {why}", unlisted.why)),
            },
        }
    }

    async fn keep_works(&self) -> Result<(), String> {
        let (mut projects, mut failed) = (Vec::new(), Vec::new());
        for works in &self.works {
            if let Err(why) = self.keep_of(works).await {
                projects.push(works.project.as_str());
                failed.push(format!("the works of the project {}: {why}", works.project));
            }
        }
        match failed.is_empty() {
            true => Ok(()),
            false => Err(format!("not kept for: {}\n{}", projects.join(", "), failed.join("; "))),
        }
    }

    async fn remove(&self, name: &str) -> Result<(), String> {
        let args = [
            "release",
            "delete-asset",
            RELEASE,
            name,
            "--repo",
            self.repository(),
            "--yes",
        ];
        self.gh.output(&args, self.gh.limit).await?;
        Ok(())
    }
}
