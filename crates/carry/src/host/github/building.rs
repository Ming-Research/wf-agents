//! What installing a new build of the engine reads of GitHub: the run of the workflow that builds the program for the
//! commit the engine's own project's main branch is at, and the program that run uploaded. The workflow is `build.yml`,
//! which runs on each push to main and leaves the program as one artifact. Nothing here changes anything on GitHub.

use std::path::Path;
use std::sync::Arc;

use super::api::{Api, Latest, Past};
use super::{App, Credential, Gh};
use crate::settings::InstallNeeds;

/// The workflow that builds the program, by the name of its file in `.github/workflows/`.
pub const WORKFLOW: &str = "build.yml";

/// The name of the artifact the workflow uploads, before the commit it was built from: `<ARTIFACT>-<commit>`.
pub const ARTIFACT: &str = "wf-agents-macos-arm64";

/// The file the artifact holds: a tar, which keeps the program's executable mark.
pub const TAR: &str = "wf-agents-macos-arm64.tar";

/// Where a run of the build workflow stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It completed and succeeded: its artifact is there to install.
    Green,
    /// It has not completed.
    Going,
    /// It completed without succeeding, as GitHub says it ended: `failure`, `cancelled`, `timed_out` and the like.
    Failed(String),
}

/// A run of the build workflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    /// The run's number.
    pub run: u64,
    /// The commit it built.
    pub commit: String,
    /// Where a person sees it.
    pub url: String,
    pub standing: Standing,
    /// How long it took, in whole seconds, from its start to its end as GitHub records them; none where it has not
    /// completed.
    pub took: Option<u64>,
}

impl Build {
    fn of(past: &Past) -> Build {
        let standing = match (past.completed, past.conclusion.as_deref()) {
            (true, Some("success")) => Standing::Green,
            (true, Some(other)) => Standing::Failed(other.to_string()),
            (true, None) => Standing::Failed("no conclusion".to_string()),
            (false, _) => Standing::Going,
        };
        let took = past
            .ended
            .filter(|_| past.completed)
            .map(|ended| ended.saturating_sub(past.started) / 1000);
        Build {
            run: past.id,
            commit: past.commit.clone(),
            url: past.url.clone(),
            standing,
            took,
        }
    }
}

/// The reads of the build workflow in one repository, on its main branch, through the API given.
pub struct Building<A> {
    api: A,
    branch: String,
}

impl Building<Gh> {
    /// The reads of the engine's own project, as the installation's settings name it, reached with `gh` as the engine's
    /// GitHub App, as every other call of the engine to GitHub is; `gh` keeps its configuration in the data
    /// directory's `gh/`, where the engine keeps it. Why not, where the settings give no such project, repository or
    /// App, or the App's private key cannot be read.
    pub fn of_settings(
        settings: &InstallNeeds,
        data: &Path,
        clock: Arc<dyn service::Clock>,
    ) -> Result<Building<Gh>, String> {
        let name = &settings.engine.project;
        let project = (settings.projects.get(name))
            .ok_or_else(|| format!("engine.project: {name} is no project of the settings"))?;
        let github = (project.github.as_ref()).ok_or_else(|| {
            format!("projects.{name}: the engine's own project is not on GitHub, so there is no build there to install")
        })?;
        let app = (settings.github_app.as_ref())
            .ok_or("github_app: the settings name no GitHub App, which the engine reads GitHub as")?;
        let app = App::new(app, clock)?;
        let gh_dir = data.join("gh");
        std::fs::create_dir_all(&gh_dir).map_err(|e| format!("{}: {e}", gh_dir.display()))?;
        let gh = Gh::new(&github.gh, &github.repository, Credential::App(Arc::new(app)), &gh_dir);
        Ok(Building::new(gh, &project.main))
    }
}

/// The reads of the real GitHub, which a program that installs a build names.
pub type Github = Building<Gh>;

impl<A: Api> Building<A> {
    /// The reads of the build workflow's runs on this branch through this API.
    pub fn new(api: A, branch: &str) -> Building<A> {
        Building {
            api,
            branch: branch.to_string(),
        }
    }

    /// The run of the workflow that built the commit the branch is at, among the latest runs; none where the head has no
    /// run yet, as in the seconds between a push and the run it starts, or when its run is not among the latest.
    pub async fn latest(&self) -> Result<Option<Build>, String> {
        let head = (self.api.branch_head(&self.branch).await).map_err(|e| e.to_string())?;
        match (self.api.latest_runs(WORKFLOW, &self.branch, None).await).map_err(|e| e.to_string())? {
            Latest::Runs { runs, .. } => Ok(runs.iter().find(|run| run.commit == head).map(Build::of)),
            Latest::Unchanged => Err("GitHub answered `unchanged` to a read that sent no entity tag".to_string()),
        }
    }

    /// The tar of the program the run uploaded, or why there is none.
    pub async fn program(&self, build: &Build) -> Result<Vec<u8>, String> {
        let name = format!("{ARTIFACT}-{}", build.commit);
        let files = (self.api.artifact(build.run, &name).await)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("run {} uploaded no artifact named {name}, or it has expired", build.run))?;
        (files
            .into_iter()
            .flat_map(|artifact| artifact.files)
            .find(|(path, _)| path == TAR))
        .map(|(_, bytes)| bytes)
        .ok_or_else(|| format!("the artifact {name} of run {} holds no file {TAR}", build.run))
    }
}
