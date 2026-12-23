//! The copies of the database kept off the machine, as assets of a release of a private repository on GitHub, asked
//! with the same runner of `gh` as the host: the environment cleared, the token only as `GH_TOKEN`, a configuration
//! directory of its own, a call that does not end stopped and killed, and nothing secret in a failure's words. The token
//! is the engine's GitHub App's, as the host's is, got by an App of the copies' own.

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

/// The lowest rate, in bytes a second, that an upload of a copy is expected to go at. The limit of an upload is the
/// runner's own limit, which fits an answer from GitHub, and the time the copy takes at this rate.
///
/// This is a judgment, not a measurement: nothing that implemented it could upload to GitHub. It is set low on purpose,
/// 64 KiB a second or about half a megabit, because the limit exists to end a call that hangs and not to judge the
/// owner's line. Too tight, a copy on a slow line would be killed on every hourly try, never be uploaded, and waste the
/// bandwidth each try used; too loose, a call that hangs costs only a later try. At this rate a copy of 200 MB is bounded
/// under an hour. It is no setting: there is no value the owner needs to tune under so loose a bound.
pub const UPLOAD_RATE: u64 = 64 * 1024;

/// A release of a private repository on GitHub, reached with `gh` and the token it is given, and that repository's
/// refs under `refs/kept/`, where the works' branches of the projects are kept.
pub struct GhOffsite {
    gh: Gh,
    /// Each project on GitHub, by the name the installation gives it, with its clone, whose works' branches are kept.
    works: Vec<(String, PathBuf)>,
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

/// The lines of what `--porcelain` says that are of references refused.
fn refusals(said: &str) -> impl Iterator<Item = &str> {
    said.lines().filter(|line| line.starts_with('!'))
}

impl GhOffsite {
    /// The release of the repository the settings of the copies name, reached with their command line as the engine's
    /// GitHub App the settings name, the command keeping its configuration in this directory, the App's tokens judged
    /// by the time this clock reads; or why not, where the App's private key cannot be read.
    pub fn new(
        backup: &settings::Backup,
        app: &settings::GitHubApp,
        works: Vec<(String, PathBuf)>,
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
    pub(crate) fn keeping(mut self, works: Vec<(String, PathBuf)>, url: &str) -> GhOffsite {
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

    /// Pushes the works' branches and kept heads of the project's clone under `refs/kept/<project>/`. Nothing kept is
    /// lost there: a branch deleted here stays, and one that no longer holds what is kept of it, being made again under
    /// its name or rewritten, is pushed beside it, under `aside/`, by its commit.
    async fn keep_of(&self, project: &str, clone: &Path) -> Result<(), String> {
        let with = network_with(clone, Some(&self.gh.credential))
            .await
            .map_err(|why| why.to_string())?;
        let kept = format!("refs/kept/{}", in_ref(project));
        let branches = format!("refs/heads/work-*:{kept}/heads/work-*");
        let heads = format!("refs/wf-agents/*:{kept}/wf-agents/*");
        let pushed = self.push(clone, &with, &[&branches, &heads]).await?;
        if pushed.ok {
            return Ok(());
        }
        // With `--porcelain`, git says on its output why it refused each reference.
        // The references git itself did not push, as they do not hold what is kept of them, are pushed beside what is
        // kept. Any other refusal, or a failure that names no reference, is the push's failure, said after that.
        let refused: Vec<&str> = refusals(&pushed.out).collect();
        let diverged: Vec<(&str, &str)> = (refused.iter())
            .filter(|line| line.contains("\t[rejected]"))
            .filter_map(|line| line.split('\t').nth(1)?.split_once(':'))
            .collect();
        let only_diverged = !refused.is_empty() && diverged.len() == refused.len();
        let why = why_not(
            (refused.iter().copied()).filter(|line| !line.contains("\t[rejected]")),
            &pushed.err,
        );
        if diverged.is_empty() {
            return Err(why);
        }
        let mut aside = Vec::new();
        for (from, to) in diverged {
            let read = git::said(Git::Read, clone, &["rev-parse", "--verify", from]).await?;
            if !read.ok {
                return Err(read.err);
            }
            // default: every reference refused was pushed under the kept ones, which its name begins with.
            let name = to.strip_prefix(&kept).unwrap_or(to);
            aside.push(format!("{commit}:{kept}/aside{name}/{commit}", commit = read.out));
        }
        let aside: Vec<&str> = aside.iter().map(String::as_str).collect();
        let pushed = self.push(clone, &with, &aside).await?;
        match (pushed.ok, only_diverged) {
            (true, true) => Ok(()),
            (true, false) => Err(why),
            (false, _) => Err(why_not(refusals(&pushed.out), &pushed.err)),
        }
    }

    /// Pushes these refspecs from the clone to the place the branches are kept, saying what came of each reference.
    async fn push(&self, clone: &Path, with: &git::With, refspecs: &[&str]) -> Result<git::Said, String> {
        let mut args = vec![
            "push",
            "--porcelain",
            "--no-verify",
            "--recurse-submodules=no",
            &self.url,
        ];
        args.extend(refspecs);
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
        let mut failed = Vec::new();
        for (project, clone) in &self.works {
            if let Err(why) = self.keep_of(project, clone).await {
                failed.push(format!("the works of the project {project}: {why}"));
            }
        }
        match failed.is_empty() {
            true => Ok(()),
            false => Err(failed.join("; ")),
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
