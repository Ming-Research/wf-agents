//! GitHub as the host: main is the repository's main branch on GitHub, fetched into the local repository; the commit a
//! work's merge lands is titled by the name of the work's merge and the number of its pull request, which the check
//! pushes the work's head to and opens where the branch has none, as a draft whose title it keeps to that name and whose
//! body to what the work says of itself; the verdict on that commit, which is pushed to a branch of the engine's own for
//! the check and never to the work's, is the project's full workflows run by hand on it, each once, or twice where a job
//! of its run did not pass with no failed test of its own to explain it (the run again is judged in place of the
//! first; where only the job that sums up the others did not pass, that job alone is run again, in its own run, and the
//! run at its next attempt is judged), and judged by the JUnit they upload and by their jobs' conclusions, never by the pull request's checks or a
//! log, where only tests failed the fast workflow running them again, on the commit and on main's head, and where a
//! workflow failed again with nothing of its own to explain it that workflow running on main's head; a step of the
//! search for the first commit of a lot that fails runs on its commit what failed the lot's last, by the fast workflow
//! (with the guards of defaults it runs beside a test it names) or by those full workflows, and is stopped, its runs
//! cancelled, where the search has its answer without it; and the merge pushes that
//! very commit to main itself (`merging`). A work that has ended has, where it did not merge, its pull request closed.
//!
//! What it does is found again on GitHub, never by what the engine kept: the pull request by the work's branch, and a
//! run of a workflow by the value its name holds, worked out from what asked for it. A check given again after the
//! engine started again pushes nothing GitHub has, finds the pull request it opened, and waits for the runs it asked
//! for on the same commit, or reads them where they have ended; a merge given again finds its commit on main. The
//! pull request each check finds is said, through what it was given to say it with, so that the work keeps its number
//! and address for its page.
//!
//! An agent's `run_tests` runs on the commit it names or the last commit of its work's branch. With both settings
//! it can send named tests and checks over ssh (`direct`). A lost connection or a mixed request takes the hosted
//! route (`fast`), which pushes the commit to a branch of its own for the call and deletes it once the result is
//! read. The work's own branch and its pull request are the check's. Where no commit is named,
//! what the worktree holds that is not committed is said, and nothing is pushed. Each measurement it names is run by
//! the workflow the project declares for it, on that commit, with the one the work's change began from among its inputs
//! where the declaration puts it, one after the other and after the fast workflow where tests or checks are named too,
//! each in slices; on a machine of the project's own each slice waits for its turn, one slice at a time there across
//! the projects (`machines`). A workflow the project cannot run, or a measurement it does not declare as named, is
//! refused before anything is pushed. The host also reads named workflows that the push started, alongside the fast
//! workflow and measurements. A request with none of these runs nothing.
//!
//! - `app`: the engine's GitHub App, as which every call of GitHub is made, pushes and fetches as well.
//! - `api`: what is asked of GitHub besides pushing and fetching, and `gh`, which asks it with the `gh` command line.
//! - `building`: the build of the program the engine's own project's main made, which installing a new build reads.
//! - `output`: what a test said, as a reader wants it.
//! - `record`: the check run the engine's App makes on the last commit of a lot whose check passed, which names the full
//!   workflows' runs it was judged by, where the project's declaration asks for it.
//! - `recovery`: the check at the engine's start of the measurement runs that a machine may still hold from before it
//!   stopped, which keeps the machine closed until each run found is followed to its end.
//! - `log`: what a job's log says of the step that failed it, which is said of a job that failed with no failed test
//!   of its own to say why.
//! - `looks`: the looks at a workflow's runs, which every wait for a run of that workflow shares.
//! - `looking`: what the check of the settings reads of GitHub for a project, by the reads the engine makes.
//! - `machines`: the turns on the machines measurements run on, which every project's host shares.
//! - `metrics`: what a slice of a measurement measured, its CSV file read by the measurement's contract.
//! - `nightly`: the workflows a clock runs on main, the project's schedule or the engine's own, whose latest results the
//!   engine reads, and which it starts itself where the declaration names a time for it.
//! - `fake`: GitHub for the tests, with a bare repository on disk to push to.

mod api;
mod app;
pub mod building;
mod direct;
mod fast;
#[cfg(test)]
pub(crate) use fast::test_recovery_digests;
mod gh;
mod log;
mod looking;
mod looks;
mod lot;
pub mod machines;
mod merging;
mod metrics;
mod nightly;
mod pushed;
mod record;
mod recovery;
mod results;
mod schedule;
mod workflow;

#[cfg(test)]
#[path = "github/tests/fake.rs"]
mod fake;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Weak};

use flow::agents::fill;
use std::time::Duration;
use store::Continues;
use uuid::Uuid;

pub use api::{Api, Pull, State};
pub use app::{App, Credential, Named as AppNamed};
pub use gh::{Gh, GhOffsite, KeptWorks, UPLOAD_RATE};
pub use looking::{Looked, look_together};
pub use machines::Machines;
pub use nightly::{Keeping, NIGHTLY_EVERY, Nightly, Starts};

use super::{
    Asking, Branch, Completion, Ended, Failed, Found, Host, Landing, Named, NotMerged, Part, Pushed, Readied, Ready,
    ToRun, Verdict, commit_to_run, continuing,
};
use crate::git::{self, With};
use crate::held::Stop;
use crate::programs::Git;
use crate::settings::{self, Project};
use service::Swap;

/// How a push may change its destination.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Push {
    Advance,
    Replace,
    Create,
}

/// How often GitHub is asked how the runs of a workflow go near the time a run is expected to end, and throughout where
/// the workflow has no usual time (the module `fast`): a run takes from half a minute to some minutes, and is waited
/// for while an agent or the check before a merge waits, so it is seen done within a few seconds. A run waited for more
/// than five minutes is looked at less often (`fast::waited_poll`). One look serves every wait on the workflow, and
/// costs GitHub's limit on requests nothing where nothing changed (the module `looks`).
pub const FAST_POLL: Duration = Duration::from_secs(5);

/// How often GitHub is asked how a run goes before it is near the time it is expected to end, which is half the time
/// the workflow's runs usually take; from then on, every [`FAST_POLL`]. Few runs end so early: of the last fifty runs
/// of each of six of the projects' workflows, at most 2 in a hundred of a full workflow's and from 12 to 42 of a fast
/// one's, each seen up to this much later. On those runs the waits asked GitHub about a quarter fewer times than
/// looking every [`FAST_POLL`] from the start, and saw a run end 0.8 seconds later on average.
pub const SLOW_POLL: Duration = Duration::from_secs(15);

/// What the settings are told where a project is on GitHub and they name no App for the engine to act as there.
const NO_APP: &str = "github_app: the engine acts on GitHub as its GitHub App, and the settings name none: add a \
     table [github_app] with app_id, installation_id and private_key, as install.sample.toml shows";

/// Where a look at the network to GitHub connects: whether it resolves and takes a connection tells whether the acts'
/// host can be reached.
pub const LOOK: &str = "github.com:443";

/// How the GitHub host reaches the repository and judges its CI.
#[derive(Clone)]
pub struct Config {
    /// Records kept across restarts for unfinished works, outside all checkouts.
    pub direct_dir: std::path::PathBuf,
    /// Where git pushes the works' branches and fetches main from: the repository's address on GitHub. It is given
    /// here, never read from the local repository's configuration, which an agent can write.
    pub url: String,
    /// The local repository's name for the repository on GitHub: main's head is fetched to
    /// `refs/remotes/<remote>/<main>`. Taken into [`Tuned`] as it is made.
    pub remote: String,
    /// How long a workflow's run may be unlisted or queued before the CI is taken never to have started. Taken into
    /// [`Tuned`] as it is made.
    pub start: Duration,
    /// How a pull request is merged: `squash` or `merge` (`flow::agents::MERGE_METHODS`). The host takes it, with the
    /// two below, into what the declaration gives it ([`Given`]) as it is made, and leaves it empty.
    pub merge_method: String,
    /// Whether the work's branch on GitHub is deleted once it is merged.
    pub delete_branch: bool,
    /// The project's workflows, as its declaration gives them; none where it declares none.
    pub ci: Option<flow::agents::Ci>,
    /// The runners this installation has, by the name a workflow of the project's declaration gives them. Taken into
    /// [`Tuned`] as it is made.
    pub runners: Vec<String>,
    /// The words of the tool `run_tests`, from its file beside the flows.
    pub tool: Option<flow::agents::Tool>,
    /// The words of the check before a merge, from its file beside the flows, which say what it ran again.
    pub check: Option<flow::agents::Check>,
    /// How often GitHub is asked how the runs of a workflow go, by a look every wait on the workflow shares, near the
    /// time a run is expected to end.
    pub fast_poll: Duration,
    /// How often GitHub is asked how a run goes before that.
    pub slow_poll: Duration,
    /// What gives the token that git's pushes and fetches are given in their environment, the engine's GitHub App's;
    /// none where the address needs none, as a repository on disk does. Taken into [`Tuned`] as it is made.
    pub credential: Option<Credential>,
    /// The id of the GitHub App the engine acts as, by which a check run it made is told from another App's. Taken into
    /// [`Tuned`] as it is made.
    pub app_id: u64,
    /// The paths of this machine that nothing the engine publishes on GitHub names: the data directory, the project's
    /// local repository and the home directory, each said by what it is instead.
    pub withheld: Vec<(String, String)>,
    /// What the engine writes on a work's pull request, from its file beside the flows.
    pub words: flow::agents::PullRequest,
    /// The installation's id, in whose namespace the value that finds a run of a workflow is worked out.
    pub installation: Uuid,
    /// The machines the installation's measurements run on, which every project's host shares.
    pub machines: Arc<Machines>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The token is not shown.
        f.debug_struct("Config")
            .field("url", &self.url)
            .field("remote", &self.remote)
            .field("start", &self.start)
            .field("merge_method", &self.merge_method)
            .field("delete_branch", &self.delete_branch)
            .field("ci", &self.ci)
            .field("runners", &self.runners)
            .field("fast_poll", &self.fast_poll)
            .field("slow_poll", &self.slow_poll)
            .field("credential", &self.credential)
            .field("app_id", &self.app_id)
            .field("withheld", &self.withheld)
            .field("words", &self.words)
            .field("installation", &self.installation)
            .field("machines", &self.machines)
            .finish()
    }
}

/// What the project's declaration gives the host: its workflows, how its pull requests are merged, and which reading of
/// the declaration these are of. A refresh of the declaration replaces it whole, and a use of the host takes it once.
#[derive(Clone, Debug, Default)]
pub struct Given {
    /// The project's workflows, as its declaration gives them; none where it declares none.
    pub ci: Option<flow::agents::Ci>,
    /// How a pull request is merged: `squash` or `merge` (`flow::agents::MERGE_METHODS`).
    pub merge_method: String,
    /// Whether the work's branch on GitHub is deleted once it is merged.
    pub delete_branch: bool,
    /// Which reading of the declaration the engine goes on with, and the newer one it could not use; none where the
    /// host was made with no reading, as in a test.
    pub read: Option<Read>,
}

/// What the settings give the host that a change of them replaces while the engine runs: the local repository's name for
/// the repository on GitHub, how long a run may be unlisted, the runners the installation has, and what gives the calls
/// their token. A use of the host takes it once, as it
/// begins, and keeps it to its end.
#[derive(Clone, Debug, Default)]
pub struct Tuned {
    pub direct: Option<settings::Direct>,
    /// The local repository's name for the repository on GitHub: main's head is fetched to
    /// `refs/remotes/<remote>/<main>`.
    pub remote: String,
    /// How long a workflow's run may be unlisted or queued before the CI is taken never to have started.
    pub start: Duration,
    /// The runners this installation has.
    pub runners: Vec<String>,
    /// What gives the token that git's pushes and fetches are given.
    pub credential: Option<Credential>,
    /// The id of the GitHub App the engine acts as.
    pub app_id: u64,
}

/// What the settings give the host of a project on GitHub that a change of them replaces while the engine runs, made
/// before it is put in force so that settings that cannot be used are found first ([`GitHub::tune`]).
#[derive(Clone, Debug)]
pub struct Tune {
    tuned: Tuned,
    /// The `gh` command line.
    command: String,
}

impl Tune {
    /// What the settings of the project's repository on GitHub give, the engine acting as this App with this id (the
    /// id the settings now name, which the App takes as it is put in force); why not, where the settings name no App.
    pub fn of(github: &settings::GitHub, app: Option<(Arc<App>, u64)>) -> Result<Tune, String> {
        let (app, app_id) = app.ok_or(NO_APP)?;
        Ok(Tune {
            tuned: Tuned {
                direct: github.direct.clone(),
                remote: github.remote.clone(),
                start: Duration::from_secs(github.start_minutes * 60),
                runners: github.runners.clone(),
                credential: Some(Credential::App(app)),
                app_id,
            },
            command: github.gh.clone(),
        })
    }
}

/// The reading of the declaration the engine goes on with: the commit of main it was read at and when, and where main
/// holds a newer one the engine cannot use, which.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub commit: String,
    pub at: String,
    pub behind: Option<Behind>,
}

/// A declaration of main the engine cannot use: the commit it is at and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behind {
    pub commit: String,
    pub why: String,
}

/// GitHub, reached through the API given.
pub struct GitHub<A> {
    ssh: Arc<dyn direct::Ssh>,
    api: A,
    project: Project,
    config: Config,
    /// What the project's declaration gives the host now.
    given: Arc<Swap<Given>>,
    /// What the settings give the host now.
    tuned: Arc<Swap<Tuned>>,
    /// The last look at the runs of each workflow, which every wait for a run shares.
    looks: looks::Looks,
    /// What this process read on each head of main of the tests and checks that failed a check, which the checks that
    /// wait on the same head share, so that the head is read once.
    flights: fast::Flights,
    /// Held over a read of main, its fetch and the follow of the local main, so that reads take turns at the one
    /// checkout: every caller of [`Host::main`] comes through it, and not all of them hold the project's repository
    /// lock. The fetch is under it too, or an older fetch that follows after a newer one would read the local main as
    /// holding a commit the fetched main does not. Nothing under it takes the repository lock.
    following: tokio::sync::Mutex<()>,
    /// What the last follow of the local main could not do ([`Host::checkout_left`]).
    left: std::sync::Mutex<Option<store::CheckoutLeft>>,
}

impl<A: Api> GitHub<A> {
    fn open_pull_views(&self, pulls: Vec<Pull>) -> Vec<service::OpenPull> {
        pulls
            .into_iter()
            .map(|pull| service::OpenPull {
                number: pull.number,
                title: pull.title,
                url: pull.url,
                branch: pull.branch,
                draft: pull.draft,
                updated: pull.updated,
                own_main: !pull.from_fork && pull.base == self.project.main,
                branch_work: None,
            })
            .collect()
    }

    /// Fetches main from GitHub and moves the local main on to it ([`git::follow_main`]), keeping what that could not do
    /// for [`Host::checkout_left`]; gives main's head and what the move came to. Why where main could not be fetched.
    async fn read_main(&self) -> Result<(String, Result<git::Followed, String>), String> {
        let _turn = self.following.lock().await;
        let main = &self.project.main;
        let tracking = self.kept_main();
        let spec = format!("+refs/heads/{main}:{tracking}");
        let args = [
            "fetch",
            // `--verbose`: the line of a reference already up to date is printed only with it.
            "--porcelain",
            "--verbose",
            "--no-tags",
            "--no-recurse-submodules",
            &self.config.url,
            &spec,
        ];
        let fetched = git::said_with(Git::Remote, &self.project.repo, &self.network().await?, &args).await?;
        if !fetched.ok {
            return Err(format!(
                "{main} could not be fetched from GitHub: {}",
                fetch_failed(fetched)
            ));
        }
        let head = fetched_into(&fetched.out, &tracking)?;
        // What a work's worktree reads by the name `main` is the local main branch, which the fetch above does not move.
        // Where it cannot be moved the main the host fetched is still the answer, and the log says why it stays.
        let followed = git::follow_main(&self.project, &head).await;
        let left = match &followed {
            Ok(git::Followed::Unfinished(update)) => Some(store::CheckoutLeft::Unfinished(update.clone())),
            Ok(git::Followed::Left(behind)) => Some(store::CheckoutLeft::Behind(behind.clone())),
            // default: the other outcomes leave nothing to be said but in the log.
            _ => None,
        };
        // default: a poisoned lock over one value is taken over.
        *(self.left.lock()).unwrap_or_else(std::sync::PoisonError::into_inner) = left;
        Ok((head, followed))
    }
}

/// The variable of a git command's environment that holds the token for its credential helper.
const TOKEN: &str = "WF_AGENTS_GITHUB_TOKEN";

/// The only host the credential helper gives the token for.
const GITHUB: &str = "github.com";

/// What git is given to push to and fetch from GitHub, once the local repository's configuration, with what it
/// includes, is found to send nothing elsewhere: a key of its own that rewrites an address (`url.*`), sets how HTTP
/// goes (`http.*`: a proxy, the checking of certificates), or is set for an address itself (`remote.<address>.*`:
/// another address, a program to run for the transfer) could send the token to another server or run a program with it,
/// and is refused. The token is the one the credential gives now; where it gives none, git is not run, and why is said.
/// The configuration is read at each use of the token, and not taken from an act's own read of it: this is the check
/// nearest to the token.
pub(crate) async fn network_with(repo: &Path, credential: Option<&Credential>) -> Result<With, Failed> {
    GitHub::<Gh>::network_of(repo, credential).await
}

impl GitHub<Gh> {
    /// GitHub as the installation's settings and the project's declaration say (its workflows `ci` and how its pull
    /// requests are merged, `merging`), for the installation of this id, reached with `gh` and git as the engine's
    /// GitHub App (`app`), the one App every project on GitHub shares, made from the settings, so that its
    /// installation's token is got once for all of them. `env` gives the engine's environment, of which the home
    /// directory is read. `gh` keeps its configuration in `gh_dir`, which is made where it is not there; the data
    /// directory `data` is an absolute path. Says why where the settings name no App.
    pub fn from_settings(
        (github, app): (&settings::GitHub, Option<Arc<App>>),
        project: &Project,
        (data, gh_dir): (&Path, &Path),
        (installation, machines): (Uuid, Arc<Machines>),
        env: impl Fn(&str) -> Option<String>,
        (ci, merging): (Option<flow::agents::Ci>, &flow::agents::Merging),
        (tool, check, words): (
            Option<flow::agents::Tool>,
            Option<flow::agents::Check>,
            flow::agents::PullRequest,
        ),
    ) -> Result<GitHub<Gh>, String> {
        let app = app.map(|app| {
            let id = app.id();
            (app, id)
        });
        let Tune { tuned, command } = Tune::of(github, app)?;
        std::fs::create_dir_all(gh_dir).map_err(|e| format!("{}: {e}", gh_dir.display()))?;
        let credential = tuned.credential.clone().ok_or(NO_APP)?;
        let config = Config {
            direct_dir: data.join("direct").join(installation.to_string()),
            url: github.url(),
            remote: github.remote.clone(),
            start: tuned.start,
            merge_method: merging.merge_method.clone(),
            delete_branch: merging.delete_branch,
            ci,
            runners: tuned.runners,
            tool,
            check,
            fast_poll: FAST_POLL,
            slow_poll: SLOW_POLL,
            credential: Some(credential.clone()),
            app_id: tuned.app_id,
            withheld: withheld(data, &project.repo, env("HOME"), &words.withheld),
            words,
            installation,
            machines,
        };
        let gh = Gh::new(&command, &github.repository, credential, gh_dir);
        Ok(GitHub::new(gh, project.clone(), config))
    }
}

impl GitHub<Gh> {
    /// Puts what the settings now give the host in force: its calls that begin from now take it, those under way
    /// go on with what they took.
    pub fn tune(&self, tune: Tune) {
        self.take(tune.tuned);
        self.api.command_cell().set(tune.command);
    }
}

impl<A: Api> GitHub<A> {
    /// Puts what the settings now give the host, besides the `gh` command line, in force in this host, which is the
    /// same host after as before, with its repository lock and its runs under way.
    pub(crate) fn take(&self, tuned: Tuned) {
        if let Some(machine) = &tuned.direct {
            self.config.machines.set_direct(machine);
        }
        self.tuned.set(tuned);
    }

    pub fn new(api: A, project: Project, mut config: Config) -> GitHub<A> {
        let given = Swap::new(Given {
            ci: config.ci.take(),
            merge_method: std::mem::take(&mut config.merge_method),
            delete_branch: std::mem::take(&mut config.delete_branch),
            read: None,
        });
        let tuned = Swap::new(Tuned {
            direct: project.github.as_ref().and_then(|github| github.direct.clone()),
            remote: std::mem::take(&mut config.remote),
            start: std::mem::take(&mut config.start),
            runners: std::mem::take(&mut config.runners),
            credential: config.credential.take(),
            app_id: std::mem::take(&mut config.app_id),
        });
        GitHub {
            ssh: Arc::new(direct::OpenSsh),
            api,
            project,
            config,
            given,
            tuned,
            looks: looks::Looks::default(),
            flights: fast::Flights::default(),
            following: Default::default(),
            left: Default::default(),
        }
    }

    /// What the project's declaration gives the host now, which a use of the host takes once and keeps to its end.
    pub(crate) fn given(&self) -> Arc<Given> {
        self.given.get()
    }

    /// The cell that holds what the declaration gives the host, which a refresh of the declaration replaces.
    pub fn given_cell(&self) -> Arc<Swap<Given>> {
        self.given.clone()
    }

    /// What the settings give the host now, which a use of the host takes once and keeps to its end.
    pub(crate) fn tuned(&self) -> Arc<Tuned> {
        self.tuned.get()
    }

    /// Only startup and the commit of prepared settings may publish this host's limits.
    pub(crate) fn activate(host: &Arc<Self>) {
        if let Some(machine) = &host.tuned().direct {
            host.config.machines.set_direct(machine);
        }
        Self::share_machines(host);
    }

    /// Tells the machines this project's workflows may run on that it runs there, so that the measurement whose turn it
    /// is on such a machine waits while a run of this project's is not complete there, as of any project.
    pub fn share_machines(host: &Arc<GitHub<A>>) {
        for machine in host.declared_machines() {
            let weak: Weak<GitHub<A>> = Arc::downgrade(host);
            let busy: Weak<dyn machines::Busy> = weak;
            host.config.machines.share(&machine, busy);
        }
    }

    /// What is done once a reading of the project's declaration has replaced what the host goes on with: the machines the
    /// declaration now names are told that this project measures there ([`GitHub::share_machines`]).
    pub fn resharing(host: &Arc<GitHub<A>>) -> Box<dyn Fn() + Send + Sync> {
        let host = host.clone();
        Box::new(move || GitHub::share_machines(&host))
    }

    /// What git is given to push and fetch: neither the user's nor the system's configuration, no credential helper of
    /// the owner's, a connection that stalls given up, and, with a token, a helper that gives it for GitHub alone over
    /// HTTPS, from the command's environment.
    fn credentials(token: Option<&str>) -> With {
        // A connection slower than a kilobyte a second for a minute is given up, as a stalled one.
        let settings = ["credential.helper=", "http.lowSpeedLimit=1000", "http.lowSpeedTime=60"];
        let mut with = With {
            settings: settings.map(str::to_string).to_vec(),
            env: vec![
                ("GIT_CONFIG_GLOBAL".to_string(), "/dev/null".to_string()),
                ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
            ],
            ..With::default()
        };
        if let Some(token) = token {
            with.settings.push(format!(
                "credential.helper=!f() {{ test \"$1\" = get || exit 0; host=; https=; while IFS= read -r line && test \
                 -n \"$line\"; do case \"$line\" in host={GITHUB}) host=1 ;; protocol=https) https=1 ;; esac; done; if \
                 test -n \"$host\" && test -n \"$https\"; then printf 'username=x-access-token\\npassword=%s\\n' \
                 \"${TOKEN}\"; fi; }}; f"
            ));
            with.env.push((TOKEN.to_string(), token.to_string()));
        }
        with
    }

    /// What git is given to push to and fetch from GitHub with the token the credential gives now ([`network_with`]).
    async fn network(&self) -> Result<With, Failed> {
        let credential = self.tuned().credential.clone();
        network_with(&self.project.repo, credential.as_ref()).await
    }

    /// The same, of this clone and this credential.
    async fn network_of(repo: &Path, credential: Option<&Credential>) -> Result<With, Failed> {
        let listed = git::git(Git::Read, repo, &["config", "--list", "--show-scope", "--includes"]).await?;
        let found: Vec<String> = (listed.lines())
            .filter_map(|line| line.split_once('\t'))
            .filter(|(scope, _)| *scope == "local" || *scope == "worktree")
            .map(|(scope, entry)| {
                // default: lines of `config --list --show-scope` with no tab are the continuation of a value, not a
                // key, and any key that could send the token elsewhere refuses.
                let key = entry.split_once('=').map_or(entry, |(key, _)| key).to_ascii_lowercase();
                (scope, key)
            })
            .filter(|(_, key)| key.starts_with("url.") || key.starts_with("http.") || for_an_address(key))
            .map(|(scope, key)| format!("{key} ({scope})"))
            .collect();
        if !found.is_empty() {
            return Err(Failed::from(format!(
                "the configuration of {} says where git's connections to GitHub go, which could send the engine's \
                 token elsewhere: {}. Take each out",
                repo.display(),
                found.join(", ")
            )));
        }
        let token = match credential {
            Some(credential) => Some(credential.token().await?),
            None => None,
        };
        Ok(Self::credentials(token.as_deref()))
    }

    /// Refuses a commit that holds a commit main does not, as GitHub last gave it, whose author or committer is not the
    /// installation's identity: no such commit leaves the machine (decision
    /// every-commit-is-by-the-installations-identity). The look nearest to the push, as the round's own look is not:
    /// an agent may name any commit for `run_tests`, and a commit may be made between rounds.
    async fn refuses_not_by(&self, commit: &str) -> Result<(), Failed> {
        let identity = self.project.identity.get();
        let found = git::not_by(&self.project.repo, &self.kept_main(), commit, &identity).await?;
        match git::refused_not_by(&format!("the commit {commit}"), &found, &identity) {
            Some(why) => Err(Failed::refused(why)),
            None => Ok(()),
        }
    }

    /// Pushes the commit to the work's branch on GitHub, never forcing it: a branch there that holds a commit this one
    /// does not is refused. A commit the branch is at already is pushed as nothing.
    async fn push(&self, branch: &Branch<'_>, commit: &str) -> Result<(), Failed> {
        self.push_to(commit, &branch.place.reference(), Push::Advance).await
    }

    /// Pushes a commit to the branch on GitHub. Creating a trial branch requires the destination to be absent even
    /// if the proposed commit could fast-forward it. The commit must pass [`GitHub::refuses_not_by`] before pushing.
    async fn push_to(&self, commit: &str, reference: &str, how: Push) -> Result<(), Failed> {
        if !commit.is_empty() {
            self.refuses_not_by(commit).await?;
        }
        let target = format!("{}{commit}:{reference}", if how == Push::Replace { "+" } else { "" });
        let mut args = vec!["push", "--quiet", "--no-verify", "--recurse-submodules=no"];
        let lease;
        if how == Push::Create {
            lease = format!("--force-with-lease={reference}:");
            args.push(&lease);
        }
        args.extend([self.config.url.as_str(), &target]);
        let pushed = git::said_with(Git::Remote, &self.project.repo, &self.network().await?, &args).await?;
        if pushed.ok {
            return Ok(());
        }
        // default: `unwrap_or(reference)` only shortens the name shown in the message of a push that was refused.
        let name = reference.strip_prefix("refs/heads/").unwrap_or(reference);
        let what = if commit.is_empty() {
            format!("the deletion of the branch {name}")
        } else {
            format!("the push of {commit} to the branch {name}")
        };
        let words = if pushed.err.is_empty() { pushed.out } else { pushed.err };
        let why = format!("{what} on GitHub was refused: {words}");
        if how == Push::Create
            && words.lines().any(|line| {
                let line = line.trim();
                line.starts_with("! [rejected]") && line.ends_with("(stale info)")
            })
        {
            // Another push created the branch after the read. Hold the call so its retry reads that ref.
            return Err(Failed::held(why, decide::Obstacle::Fault, None));
        }
        Err(match push_fault(&words) {
            Some(obstacle) => Failed::held(why, obstacle, None),
            None => Failed::from(why),
        })
    }

    /// Pushes each commit to its branch, forced, by one push. `tip` is the commit that holds all the others, so that
    /// what [`GitHub::refuses_not_by`] reads of it covers each.
    async fn push_stacked(&self, tip: &str, targets: &[(&str, String)]) -> Result<(), Failed> {
        self.refuses_not_by(tip).await?;
        let targets: Vec<String> = (targets.iter())
            .map(|(commit, branch)| format!("+{commit}:refs/heads/{branch}"))
            .collect();
        let mut args = vec![
            "push",
            "--quiet",
            "--no-verify",
            "--recurse-submodules=no",
            &self.config.url,
        ];
        args.extend(targets.iter().map(String::as_str));
        let pushed = git::said_with(Git::Remote, &self.project.repo, &self.network().await?, &args).await?;
        if pushed.ok {
            return Ok(());
        }
        let words = if pushed.err.is_empty() { pushed.out } else { pushed.err };
        Err(format!("the push of the lot's earlier commits to GitHub was refused: {words}").into())
    }

    /// The commit the call pushed before a retry. The remote branch keeps that choice after a restart.
    async fn trial_head(&self, reference: &str) -> Result<Option<String>, Failed> {
        let args = ["ls-remote", "--heads", &self.config.url, reference];
        let listed = git::said_with(Git::Remote, &self.project.repo, &self.network().await?, &args).await?;
        if !listed.ok {
            let why = if listed.err.is_empty() { listed.out } else { listed.err };
            return Err(format!("could not read the trial branch {reference}: {why}").into());
        }
        if listed.out.is_empty() {
            return Ok(None);
        }
        match listed.out.split_once('\t') {
            Some((commit, found))
                if found == reference
                    && matches!(commit.len(), 40 | 64)
                    && commit.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
            {
                Ok(Some(commit.to_string()))
            }
            _ => Err(format!("GitHub gave an invalid ref listing for {reference}").into()),
        }
    }

    /// Creates the ref, or takes the commit already pushed there if Git refused the creation.
    async fn create_trial(&self, reference: &str, chosen: ToRun) -> Result<ToRun, Failed> {
        let refused = match self.push_to(&chosen.commit, reference, Push::Create).await {
            Ok(()) => return Ok(chosen),
            Err(refused) => refused,
        };
        trial_after_refusal(refused, self.trial_head(reference).await)
    }

    /// The work's open pull request into main, opened where the branch has none; or why the work cannot be checked
    /// through one: its pull request was closed or merged by someone, or goes into another branch.
    async fn pull_request(&self, branch: &Branch<'_>) -> Result<Pull, Failed> {
        let main = &self.project.main;
        let name = &branch.place.branch;
        let pulls = self.api.pulls(name).await?;
        if let Some(open) = pulls.iter().find(|p| p.state == State::Open) {
            if open.base != *main {
                return Err(Failed::refused(format!(
                    "the pull request {} of the branch {name} goes into {}, not into {main}",
                    open.url, open.base
                )));
            }
            self.follow(open, branch).await?;
            return Ok(open.clone());
        }
        if let Some(ended) = pulls.first() {
            // Any open pull request of the branch into main is taken above, so another one lets the work go on too. A
            // merged one cannot be opened again.
            let (how, reopen) = if ended.state == State::Merged {
                ("merged", "")
            } else {
                ("closed", "reopen it, or ")
            };
            return Err(Failed::refused(format!(
                "the pull request {} of the branch {name} was {how} on GitHub: {reopen}open another pull request of \
                 the branch into {main}, then resume the work; or cancel the work",
                ended.url
            )));
        }
        let (title, body) = (self.title(branch), self.body(branch));
        match self.api.open(name, main, &title, &body).await {
            Ok(opened) => Ok(opened),
            // Another check of the work, which found none either, opened it meanwhile: that one is the work's.
            Err(why) => {
                let pulls = self.api.pulls(name).await?;
                let open = pulls.into_iter().find(|p| p.state == State::Open && p.base == *main);
                open.ok_or(why)
            }
        }
    }

    /// The head GitHub holds at this reference (`refs/heads/<branch>` or `refs/pull/<number>/head`), fetched into the
    /// local repository; none where GitHub has no such reference, which is told from a failure to reach it by the
    /// answer `ls-remote --exit-code` gives for none (2).
    async fn fetched(&self, reference: &str) -> Result<Option<String>, Failed> {
        let repo = &self.project.repo;
        let with = self.network().await?;
        let url = &self.config.url;
        let listed = git::said_with(Git::Remote, repo, &with, &["ls-remote", "--exit-code", url, reference]).await?;
        match listed.code {
            Some(2) => return Ok(None),
            Some(0) => {}
            _ => {
                let words = if listed.err.is_empty() { listed.out } else { listed.err };
                return Err(format!("{reference} could not be looked up on GitHub: {words}").into());
            }
        }
        let args = [
            "fetch",
            // `--verbose`: the line of a reference already up to date is printed only with it.
            "--porcelain",
            "--verbose",
            "--no-tags",
            "--no-recurse-submodules",
            url,
            reference,
        ];
        let fetched = git::said_with(Git::Remote, repo, &with, &args).await?;
        if !fetched.ok {
            return Err(format!(
                "{reference} could not be fetched from GitHub: {}",
                fetch_failed(fetched)
            )
            .into());
        }
        // What was fetched is the commit the reference holds: git writes no other object to a branch, and a pull
        // request's head is a branch's.
        Ok(Some(fetched_into(&fetched.out, "FETCH_HEAD")?))
    }

    /// The head of the branch for a work that continues it: what the local repository and GitHub hold of it, as
    /// [`continuing::newer`] picks. Where neither holds it and the branch is a pull request's, the head GitHub keeps
    /// of that pull request.
    async fn branch_head(&self, name: &str, pull: Option<u64>) -> Result<String, Failed> {
        let repo = &self.project.repo;
        let local = continuing::local_head(repo, name).await?;
        let hosted = self.fetched(&format!("refs/heads/{name}")).await?;
        match (local, hosted) {
            (Some(local), Some(hosted)) => continuing::newer(repo, name, &local, &hosted, "GitHub").await,
            (Some(only), None) | (None, Some(only)) => Ok(only),
            (None, None) => match pull {
                Some(number) => {
                    let kept = self.fetched(&format!("refs/pull/{number}/head")).await?;
                    kept.ok_or_else(|| {
                        Failed::refused(format!(
                            "the branch {name} of pull request {number} is gone from the local repository and from \
                             GitHub, and GitHub holds no head of the pull request"
                        ))
                    })
                }
                None => Err(Failed::refused(format!(
                    "neither the local repository nor GitHub has the branch {name}"
                ))),
            },
        }
    }

    /// Closes the open pull request into main that the work continued, now that its own is open, saying the address of
    /// its own (`superseded` of `agents/pull_request.toml`). A pull request that is closed or merged, goes into another
    /// branch, or is a work's own (its branch is named as a work's is) is left as it is. Done at every check while the
    /// old one is open, so that a stop between opening the new one and closing the old is finished by the next.
    async fn supersede(&self, branch: &Branch<'_>, own: &Pull) -> Result<(), Failed> {
        let Some(continues) = branch.continues else {
            return Ok(());
        };
        let before: Vec<Pull> = match continues {
            Continues::Pull(number) => self.api.pull(*number).await?.into_iter().collect(),
            Continues::Branch(name) => self.api.pulls(name).await?,
        };
        let comment = fill(&self.config.words.superseded, &[("url", &own.url)]);
        for old in before.iter().filter(|p| {
            p.state == State::Open
                && p.base == self.project.main
                && p.number != own.number
                && !git::is_a_works_branch(&p.branch)
        }) {
            let closed = self.api.close(old.number, &comment).await;
            closed
                .map_err(|why| why.said(|why| format!("GitHub did not close the pull request {}: {why}", old.url)))?;
        }
        Ok(())
    }

    /// Gives the work's open pull request the title and the body the work's branch has it say now, where it says
    /// other.
    async fn follow(&self, open: &Pull, branch: &Branch<'_>) -> Result<(), Failed> {
        let (title, body) = (self.title(branch), self.body(branch));
        if open.title != title || open.body != body {
            self.api.edit(open.number, &title, &body).await?;
        }
        Ok(())
    }

    /// The branches on GitHub that calls of `run_tests` and runs of the check of the work pushed commits to, as their
    /// names there; the branches a call or a run deleted already are not among them.
    async fn trials(&self, branch: &Branch<'_>) -> Result<Vec<String>, String> {
        let (trials, checks) = (trial_pattern(branch), check_pattern(branch));
        let (trials, checks) = (format!("refs/heads/{trials}"), format!("refs/heads/{checks}"));
        let args = ["ls-remote", "--heads", &self.config.url, &trials, &checks];
        let listed = git::said_with(Git::Remote, &self.project.repo, &self.network().await?, &args).await?;
        if !listed.ok {
            return Err(format!(
                "the branches of the work's calls of run_tests and runs of the check could not be listed on GitHub: {}",
                if listed.err.is_empty() { listed.out } else { listed.err }
            ));
        }
        Ok(heads(&listed.out).into_iter().map(|(name, _)| name).collect())
    }

    /// Every branch on GitHub, each by its name with the commit it is at, as one `git ls-remote --heads` lists them.
    ///
    /// It starts git once, for one request to GitHub that lists every branch in one answer. The list of the open pull
    /// requests (`Api::open_pulls`) names only the branches that have one, so it cannot give those that have none;
    /// GitHub's list of branches (`GET repos/{repository}/branches`) gives a hundred to a page, each page a start of
    /// `gh` and a request counted against the App's limit that every project shares, where this counts against none.
    async fn listed_branches(&self) -> Result<Vec<(String, String)>, String> {
        let args = ["ls-remote", "--heads", &self.config.url];
        let listed = git::said_with(Git::Remote, &self.project.repo, &self.network().await?, &args).await?;
        if !listed.ok {
            return Err(format!(
                "the branches could not be listed on GitHub: {}",
                if listed.err.is_empty() { listed.out } else { listed.err }
            ));
        }
        Ok(heads(&listed.out))
    }

    /// Closes the work's open pull request into main, saying its work ended. Only that one is the work's: one into
    /// another branch is a person's.
    async fn close_pulls(&self, branch: &Branch<'_>) -> Result<(), String> {
        let pulls = self.api.pulls(&branch.place.branch).await?;
        for open in (pulls.iter()).filter(|p| p.state == State::Open && p.base == self.project.main) {
            (self.api.close(open.number, &self.config.words.closed).await)
                .map_err(|why| format!("GitHub did not close the pull request {}: {why}", open.url))?;
        }
        Ok(())
    }

    /// Deletes the trial and check branches the work left on GitHub, whether or not the work merged.
    async fn sweep_trials(&self, branch: &Branch<'_>) -> Result<(), String> {
        for left in self.trials(branch).await? {
            (self.api.delete(&left).await).map_err(|why| format!("GitHub did not delete the branch {left}: {why}"))?;
        }
        Ok(())
    }

    /// Deletes the work's branch on GitHub, where the settings say to.
    async fn delete(&self, branch: &Branch<'_>) -> Result<(), Failed> {
        if self.given().delete_branch {
            self.api.delete(&branch.place.branch).await?;
        }
        Ok(())
    }
}

impl<A: Api> GitHub<A> {
    /// The verdict on the last commit of `manifest`, judged on a branch of the engine's own, as [`Host::judge`] says.
    /// `tail` says it is the whole check on the lot's last commit ([`Host::verdict`]), as against a step of the search
    /// for the first commit that fails. Where it passed, neither failed nor held, and the declaration has the runs
    /// recorded (`publish_runs` of `[ci.full]`), they are recorded on the commit before the check's branch is deleted,
    /// so that the record exists once the commit can land and is made only for a commit the check passed. A record that
    /// cannot be made fails the round, and the branch stays, as it does for any round with no verdict: the round tried
    /// again reads the runs the round before asked for, judges as it did, and finds a record that was made already.
    #[allow(clippy::too_many_arguments)]
    async fn judged(
        &self,
        branch: &Branch<'_>,
        manifest: super::Manifest<'_>,
        given: &Arc<Given>,
        part: &Part,
        asking: Asking,
        tail: bool,
        reads: Option<fast::SearchRuns<'_>>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        let commit = manifest.tail();
        let lot_input = given
            .ci
            .as_ref()
            .and_then(|ci| ci.lot_input.as_deref())
            .map(|name| lot::LotInput::new(name, manifest))
            .transpose()?;
        let mut checking = check_branch(branch, asking);
        if !tail {
            checking = step_branch(branch, asking, manifest.works.len().saturating_sub(1));
        }
        self.push_to(commit, &format!("refs/heads/{checking}"), Push::Replace)
            .await?;
        let request = fast::Request {
            work: branch.work,
            commit,
            asking,
            again: 0,
            runs: fast::Runs::Own,
            given,
            lot_input: lot_input.as_ref(),
            reads,
        };
        let judgment = if manifest.publication.is_some() && matches!(part, Part::Whole) {
            let batch: direct::Pending<'_, _> = Box::pin(self.batch_check(request, manifest.base, stop));
            batch.await
        } else {
            self.judge_part(request, manifest.base, part, stop)
                .await
                .map(|j| j.map(|j| (j, None)))
        };
        // A step the search stopped, having its answer without it. One that failed, the search lets go
        // ([`Host::let_go`]).
        if stop.search_settled() && matches!(judgment, Ok(None)) {
            self.let_go_step(branch, &checking, stop).await;
        }
        let Some((fast::Judgment { mut verdict, runs }, proof)) = judgment? else {
            return Ok(None);
        };
        verdict.notes.extend(stop.take_read_notes());
        let recording = given.ci.as_ref().is_some_and(|ci| ci.full.publish_runs);
        if (tail && recording || manifest.publication.is_some()) && verdict.failed.is_none() && verdict.held.is_none() {
            let words = &(self.config.check.as_ref())
                .ok_or("the words of the check before a merge (agents/acts/check.toml) are not given")?
                .record;
            if let Some(save) = manifest.publication {
                let made = record::batch(words, commit, lot_input.as_ref(), &runs, proof.as_ref(), given)?;
                save.set(serde_json::to_string(&made).map_err(|e| Failed::refused(e.to_string()))?)
                    .map_err(|_| Failed::refused("Two records for one check"))?;
            } else {
                let made =
                    record::publish(&self.api, words, self.tuned().app_id, commit, lot_input.as_ref(), &runs).await?;
                verdict
                    .notes
                    .push(fill(&words.published, &[("commit", commit), ("url", &made.url)]));
            }
        }
        if !stop.prefixes().is_some_and(|prefixes| prefixes.holds_branch(&checking)) {
            // default: a check branch that could not be deleted is deleted as the work ends, as the doc says.
            let _ = self.api.delete(&checking).await;
        }
        Ok(Some(verdict))
    }

    /// What [`Host::run_earlier`] does here, told in `started`; an error where nothing more could be asked for.
    async fn start_earlier(
        &self,
        branch: &Branch<'_>,
        commits: &[super::Manifest<'_>],
        given: &Given,
        asking: Asking,
        started: &mut super::EarlierStart,
        stop: &Stop,
    ) -> Result<(), Failed> {
        let declared = given.ci.as_ref().map(|ci| ci.full.earlier_commits.as_slice());
        let (Some(workflows @ [_, ..]), [.., tip]) = (declared, commits) else {
            return Ok(());
        };
        // default: a declaration the full workflows cannot be run by is refused by the check of the last commit.
        let Ok(full) = self.full_role(given.ci.as_ref())? else {
            return Ok(());
        };
        let name = given.ci.as_ref().and_then(|ci| ci.lot_input.as_deref());
        let inputs = (commits.iter())
            .map(|manifest| name.map(|name| lot::LotInput::new(name, *manifest)).transpose())
            .collect::<Result<Vec<_>, Failed>>()?;
        if stop.was_told() {
            return Ok(());
        }
        let targets: Vec<(&str, String)> = (commits.iter().enumerate())
            .map(|(place, manifest)| (manifest.tail(), step_branch(branch, asking, place)))
            .collect();
        // Said before the push ends: one that fails may have taken some of the branches.
        started.pushed = true;
        self.push_stacked(tip.tail(), &targets).await?;
        let mut wanted = Vec::new();
        for (manifest, lot_input) in commits.iter().zip(&inputs) {
            let request = fast::Request {
                work: branch.work,
                commit: manifest.tail(),
                asking,
                again: 0,
                runs: fast::Runs::Search,
                given,
                lot_input: lot_input.as_ref(),
                reads: None,
            };
            wanted.extend(workflows.iter().map(|workflow| (request, workflow.as_str())));
        }
        if let Some(prefixes) = stop.prefixes() {
            let mut calls = BTreeMap::<String, Vec<String>>::new();
            for &(request, workflow) in &wanted {
                calls
                    .entry(workflow.to_owned())
                    .or_default()
                    .push(self.call(request, workflow));
            }
            prefixes.expect(calls, targets.into_iter().map(|(_, branch)| branch).collect());
        }
        self.start_searched(full, &wanted, &mut started.failed, stop).await
    }

    /// Lets go of what a step of a lot's search left that the search has its answer without: nothing reads the runs it
    /// asked for, those it ran again and those on main's head included. The step releases its branch unless early
    /// completion reserved it. A run asked for and not listed yet is waited for, to cancel it.
    async fn let_go_step(&self, branch: &Branch<'_>, checking: &str, stop: &Stop) {
        let cleanup = stop.cleanup();
        for run in stop.ran() {
            let awaited = stop.awaits_listing(&run);
            if let Err(why) = self.cancel_early(std::slice::from_ref(&run), awaited, &cleanup).await {
                engine_log::say!("a run of a step of {}'s search was not cancelled: {why}", branch.work);
            }
        }
        if !stop.prefixes().is_some_and(|prefixes| prefixes.holds_branch(checking)) {
            // default: a check branch that could not be deleted is deleted as the work ends.
            let _ = self.api.delete(checking).await;
        }
    }
}

/// Whether the search ran each full workflow that failed the last commit (`red`) on the step's commit, and each other
/// declared one takes less than the longest of those took on the step: what it took on the last commit, or, where it
/// came to no result there, as one cancelled, the longer of what it usually takes (`usual`) and what a run of it had
/// run there. One with neither a result nor a usual time is not known to be shorter.
fn rest_is_shorter(
    declared: &[String],
    red: &[String],
    last: &Verdict,
    before: &Verdict,
    usual: &BTreeMap<String, u64>,
) -> bool {
    let takes = |workflow: &String| {
        last.took.get(workflow).copied().or_else(|| {
            let usual = *usual.get(workflow)?;
            (last.ran_at_least.get(workflow).copied().into_iter())
                .chain([usual])
                .max()
        })
    };
    // What the step took and not what the last commit did, where a job that failed it may have been run again, so that
    // its time runs from the first attempt's start to the last's end.
    let longest = red.iter().filter_map(|workflow| before.took.get(workflow)).max();
    red.iter().all(|workflow| before.took.contains_key(workflow))
        && (declared.iter())
            .filter(|workflow| !red.contains(workflow))
            .all(|workflow| takes(workflow).is_some_and(|takes| Some(&takes) < longest))
}

impl<A: Api> Host for GitHub<A> {
    type CheckSettings = Arc<Given>;

    fn check_settings(&self) -> Self::CheckSettings {
        self.given()
    }

    fn recovers_check_dispatches(&self) -> bool {
        true
    }

    fn merges_head(&self) -> Result<bool, Failed> {
        Ok(match self.method()? {
            merging::Method::Squash => false,
            merging::Method::Merge => true,
        })
    }

    /// The last commit is pushed, forced, to `wf-check/<the work's branch>/ahead`, which goes as the work's other
    /// branches of its check do, and the workflows are asked for with the inputs of the check's full runs.
    async fn run_ahead(
        &self,
        branch: &Branch<'_>,
        manifest: super::Manifest<'_>,
        given: &Self::CheckSettings,
        stop: &Stop,
    ) -> Result<super::EarlyStart, Failed> {
        let lot_input = given
            .ci
            .as_ref()
            .and_then(|ci| ci.lot_input.as_deref())
            .map(|name| lot::LotInput::new(name, manifest))
            .transpose()?;
        let commit = manifest.tail();
        self.push_to(
            commit,
            &format!("refs/heads/wf-check/{}/ahead", branch.place.branch),
            Push::Replace,
        )
        .await?;
        self.start_ahead(branch.work, commit, lot_input.as_ref(), given, stop)
            .await
    }

    /// Each commit is pushed, forced, to the branch its step of the search judges it on, all by one push, and the
    /// runs are asked for by the calls and with the inputs of that step's.
    async fn run_earlier(
        &self,
        branch: &Branch<'_>,
        commits: &[super::Manifest<'_>],
        given: &Self::CheckSettings,
        asking: Asking,
        stop: &Stop,
    ) -> super::EarlierStart {
        let mut started = super::EarlierStart::default();
        let asked = self.start_earlier(branch, commits, given, asking, &mut started, stop);
        if let Err(why) = asked.await {
            started.failed.push(why.why);
        }
        started
    }

    async fn start_prefix_completion(
        &self,
        branch: &Branch<'_>,
        manifest: super::Manifest<'_>,
        asking: Asking,
        lot: &work::PrefixCompletion,
        stop: &Stop,
    ) -> Vec<String> {
        let given = self.given();
        let mut notes = Vec::new();
        let result = async {
            let full = match self.full_role(given.ci.as_ref())? {
                Ok(full) => full,
                Err(fast::Unrunnable::Why(why) | fast::Unrunnable::NoRunner(why)) => return Err(Failed::refused(why)),
            };
            let lot_input = given
                .ci
                .as_ref()
                .and_then(|ci| ci.lot_input.as_deref())
                .map(|name| lot::LotInput::new(name, manifest))
                .transpose()?;
            let request = fast::Request {
                work: branch.work,
                commit: manifest.tail(),
                asking,
                again: 0,
                runs: fast::Runs::Own,
                given: &given,
                lot_input: lot_input.as_ref(),
                reads: None,
            };
            self.start_prefix_checks(full, request, lot, &mut notes, stop).await
        }
        .await;
        if let Err(why) = result {
            notes.push(why.why);
        }
        notes
    }

    async fn drop_prefix_branch(&self, branch: &str) {
        // default: a check branch that could not be deleted is deleted as the tail work ends.
        let _ = self.api.delete(branch).await;
    }

    async fn cancel_ahead(&self, runs: &[super::EarlyRun], just_asked: bool, stop: &Stop) -> Result<(), Failed> {
        self.cancel_early(runs, just_asked, stop).await
    }

    /// Each step of a search waits on runs GitHub carries out, which go on at the same time.
    fn judges_together(&self) -> bool {
        true
    }

    /// The runs of an earlier verdict are found on GitHub by what asked for them.
    fn follows_runs(&self) -> bool {
        true
    }

    async fn continued(&self, what: &Continues) -> Result<String, Failed> {
        match what {
            Continues::Branch(name) => self.branch_head(name, None).await,
            Continues::Pull(number) => {
                let Some(pull) = self.api.pull(*number).await? else {
                    return Err(Failed::refused(format!("GitHub has no pull request {number}")));
                };
                if pull.from_fork {
                    let head = self.fetched(&format!("refs/pull/{number}/head")).await?;
                    return head
                        .ok_or_else(|| Failed::refused(format!("GitHub holds no head of pull request {number}")));
                }
                self.branch_head(&pull.branch, Some(*number)).await
            }
        }
    }

    async fn main(&self) -> Result<String, String> {
        let (head, followed) = self.read_main().await?;
        let main = &self.project.main;
        match followed {
            Ok(git::Followed::Left(left)) => {
                engine_log::say!("the local {main} was not moved to {head}, GitHub's: {}", left.why);
            }
            Err(why) => {
                engine_log::say!("the local {main} was not moved to {head}, GitHub's: {why}");
            }
            Ok(git::Followed::Unfinished(update)) => {
                engine_log::say!(
                    "the update of the checkout that holds the local {main} to {head}, GitHub's, stopped where it \
                     cannot tell what it did, and what it holds is left: {}",
                    update.why
                );
            }
            Ok(git::Followed::Absent | git::Followed::Same | git::Followed::Moved) => {}
        }
        Ok(head)
    }

    /// The work's head is pushed to its branch, never forcing it, and its pull request opened where it has none, so that
    /// the commit is titled by the name of the work's merge and the pull request's number written `PR<n>`; under the
    /// title, [`GitHub::message`]. For the merge method `merge`, the work's head is its second parent, so that GitHub
    /// sees the pull request's head reach main; for a squash it has main's head alone.
    async fn landing(&self, branch: &Branch<'_>, main: &str, head: &str, stop: &mut Stop) -> Result<Landing, Failed> {
        let merges = match self.method()? {
            merging::Method::Squash => false,
            merging::Method::Merge => true,
        };
        self.push(branch, head).await?;
        let pull = self.pull_request(branch).await?;
        self.supersede(branch, &pull).await?;
        stop.pulled(pull.number, &pull.url);
        let number = pull.number.to_string();
        let title = fill(
            &self.config.words.merged,
            &[("name", &self.title(branch)), ("number", &number)],
        );
        let message = self.message(branch, main, head).await?;
        let message = match message.is_empty() {
            true => title,
            false => format!("{title}\n\n{message}"),
        };
        Ok(Landing { message, merges })
    }

    async fn let_go(&self, branch: &Branch<'_>, place: usize, asking: Asking, stop: &Stop) {
        self.let_go_step(branch, &step_branch(branch, asking, place), stop)
            .await;
    }

    /// The commit is pushed, forced, to a branch of the engine's own for the run of the check
    /// (`wf-check/<the work's branch>/run/<run>`), never to the work's branch, and judged there. Forced, as a later
    /// round of the same run may make another commit, main having moved meanwhile. The branch is deleted once a verdict
    /// is read. A stopped or failed round keeps it for the next round or the end of the work ([`Host::end`]) because its
    /// runs may still need to check out the commit. Each search step judges only the named part on its own branch
    /// (`.../run/<run>-<its place in the lot>`). If early completion reserved it, the owning prefix round releases
    /// the branch after it finishes and cleans up, or during that owner's cleanup on relist ([`GitHub::judged`]).
    async fn judge(
        &self,
        branch: &Branch<'_>,
        manifest: super::Manifest<'_>,
        given: &Self::CheckSettings,
        part: &Part,
        asking: Asking,
        _: &tokio::sync::Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        self.judged(branch, manifest, given, part, asking, false, None, stop)
            .await
    }

    /// The whole check on the last commit of a lot, which a merge of the lot lands ([`GitHub::judged`]), and where the
    /// verdict is a pass, the runs it was judged by recorded on the commit where the declaration says so.
    async fn verdict(
        &self,
        branch: &Branch<'_>,
        manifest: super::Manifest<'_>,
        given: &Self::CheckSettings,
        asking: Asking,
        _: &tokio::sync::Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        self.judged(branch, manifest, given, &Part::Whole, asking, true, None, stop)
            .await
    }

    /// Where full workflows alone failed the lot's last commit, the search ran them whole on the commit before the first
    /// failing one, so the whole check of that commit needs only the others: it is judged as a lot's last commit is,
    /// reading the search's runs, where each of the others takes less ([`rest_is_shorter`]) than the longest of those
    /// that failed it took on the step, which is about what checking the works again would take. Where only
    /// tests and checks run by name failed, no full workflow is known to have passed on the commit; and where the whole
    /// check failed, as by the time its tests took, nothing of it is left out: neither is judged here.
    async fn complete(
        &self,
        branch: &Branch<'_>,
        manifest: super::Manifest<'_>,
        given: &Self::CheckSettings,
        found: Found<'_>,
        asking: Asking,
        _: &tokio::sync::Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Completion, Failed> {
        let Some(Part::Workflows(red)) = &found.last.part else {
            return Ok(Completion::Unrun);
        };
        // default: where no full workflow can run, the works before are not judged, and are checked again, which says why.
        let Ok(full) = self.full_role(given.ci.as_ref())? else {
            return Ok(Completion::Unrun);
        };
        let usual = stop.usual_workflow_times();
        if !rest_is_shorter(&full.workflows, red, found.last, found.before, usual) {
            return Ok(Completion::Unrun);
        }
        let (work, searched) = found.searched;
        let reads = fast::SearchRuns {
            work,
            asking: searched,
            workflows: red,
        };
        let judged = self.judged(branch, manifest, given, &Part::Whole, asking, true, Some(reads), stop);
        Ok(match judged.await? {
            Some(verdict) => Completion::Judged(Box::new(verdict)),
            None => Completion::Stopped,
        })
    }

    async fn merge(&self, branch: &Branch<'_>, checked: Option<&str>, stop: &mut Stop) -> Result<String, NotMerged> {
        let Some(checked) = checked else {
            return Err(NotMerged::refused(
                "the flow has no check before its merge: on GitHub, what is merged is the pull request the check opens"
                    .to_string(),
            ));
        };
        self.merge_pull(branch, checked, stop).await
    }

    async fn ready(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        beneath: usize,
        stop: &mut Stop,
    ) -> Result<Readied, NotMerged> {
        self.ready_pull(branch, checked, beneath, stop).await
    }

    async fn promote_batch(&self, work: store::WorkNumber, tip: &str, publication: &str) -> Result<(), String> {
        tokio::time::timeout(Duration::from_secs(60), self.promote(work, tip, publication))
            .await
            .map_err(|_| "Promoting the build took over a minute.".to_owned())?
    }

    async fn publish_batch(&self, tip: &str, record: &str) -> Result<(), Failed> {
        let made: api::NewCheckRun = serde_json::from_str(record).map_err(|e| Failed::refused(e.to_string()))?;
        if made.commit != tip {
            return Err(Failed::refused("The check was for another commit."));
        }
        let words = &self.config.check.as_ref().ok_or("Missing check words")?.record;
        record::publish_record(&self.api, words, self.tuned().app_id, &made).await?;
        Ok(())
    }
    async fn land_batch(&self, _: &Branch<'_>, base: &str, tip: &str) -> Result<Pushed, Failed> {
        // The branch lands as it was checked, by its merges, whatever the project's way of merging one work is. GitHub
        // shows each work's pull request merged, as main then holds its head.
        self.push_landing(merging::Method::Merge, &[], tip, Some(base)).await
    }
    async fn land(&self, lot: &[Ready]) -> Result<Pushed, Failed> {
        self.land_lot(lot).await
    }

    async fn settle(
        &self,
        _: &Branch<'_>,
        ready: &Ready,
        beneath: usize,
        pushed: &Pushed,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        self.settle_pull(ready, beneath, pushed, stop).await
    }

    fn kept_main(&self) -> String {
        kept_main(&self.tuned().remote, &self.project.main)
    }

    fn measurement_recovery(&self, call: &service::RecoveryCall<'_>, named: &Named) -> Vec<store::Recovery> {
        self.recovery_targets(call, named)
    }

    async fn read_measurement_recovery(&self, recoveries: &[store::Recovery]) -> Result<service::RecoveryRead, Failed> {
        self.recover_workflow(recoveries).await
    }

    async fn follow_measurement_recovery(&self, run: u64) -> Result<(), Failed> {
        self.recover_run(run).await
    }

    async fn reach(
        &self,
        branch: &Branch<'_>,
        commit: &str,
        workflows: &[String],
        asking: Asking,
        stop: &Stop,
    ) -> Result<Option<Verdict>, Failed> {
        self.check_reach(branch, commit, workflows, asking, stop)
            .await
            .map_err(crate::acts::failing::told)
    }

    async fn run_tests(
        &self,
        branch: &Branch<'_>,
        named: &Named,
        asking: Asking,
        _: &tokio::sync::Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<String>, Failed> {
        // A failure no kind is told of, as `gh` or git gave it, is the network's where its words say so.
        (self.tests(branch, named, asking, stop).await).map_err(crate::acts::failing::told)
    }

    async fn remove_builds(&self, work: store::WorkNumber) {
        if let Err(why) = self.remove_direct(work).await {
            engine_log::say!("{why}");
        }
    }

    async fn end(&self, branch: &Branch<'_>, ended: Ended) -> Result<(), String> {
        // The pull request is closed first, and the branches the calls left are swept whether or not that went well: they are harmless leftovers, and what fails is said, not hidden by what comes before it.
        let closed = match ended {
            Ended::Merged(landed) => (self.tidied(branch, landed.as_deref()).await).map_err(|why| why.to_string()),
            Ended::Unmerged => self.close_pulls(branch).await,
            Ended::NoPull => Ok(()),
        };
        let swept = self.sweep_trials(branch).await;
        match (closed, swept) {
            (Err(closing), Err(sweeping)) => Err(format!("{closing}; {sweeping}")),
            (Err(why), Ok(())) | (Ok(()), Err(why)) => Err(why),
            (Ok(()), Ok(())) => Ok(()),
        }
    }

    fn checkout_left(&self) -> Option<store::CheckoutLeft> {
        (self.left.lock())
            // default: a poisoned lock over one value is taken over.
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn pull_at(&self, number: u64) -> Option<String> {
        (self.project.github.as_ref()).map(|github| github.pull_at(number))
    }

    async fn open_pulls(&self) -> Result<Option<Vec<service::OpenPull>>, String> {
        Ok(Some(self.open_pull_views(self.api.open_pulls().await?)))
    }

    async fn open_branch_pulls(&self, branch: &str) -> Result<Option<Vec<service::OpenPull>>, String> {
        let mut pulls = self.api.open_branch_pulls(branch, &self.project.main).await?;
        pulls.retain(|pull| {
            pull.state == State::Open && pull.branch == branch && !pull.from_fork && pull.base == self.project.main
        });
        Ok(Some(self.open_pull_views(pulls)))
    }

    /// Lists GitHub branches, excluding main and the trial branches of `run_tests` ([`trial_branch`]).
    async fn branches(&self) -> Result<Option<Vec<(String, String)>>, String> {
        let listed = self.listed_branches().await?;
        let main = &self.project.main;
        Ok(Some(
            (listed.into_iter())
                .filter(|(name, _)| name != main && !name.starts_with(TRIALS))
                .collect(),
        ))
    }

    /// One read of the pull request, so that one merged or closed already is left as it is and a close asked again
    /// after a stop says nothing twice; then the words said on it and the close, as a work's own pull request is closed
    /// ([`Api::close`]). What the architect wrote is published so that GitHub acts on nothing in it.
    async fn close_pull(&self, number: u64, said: &str) -> service::PullClosedSaid {
        let Some(pull) = self.api.pull(number).await? else {
            return Ok(service::PullClosed::NoSuch);
        };
        match pull.state {
            State::Merged => return Ok(service::PullClosed::Merged),
            State::Closed => return Ok(service::PullClosed::Closed),
            State::Open => {}
        }
        let said = neutral(said, &self.config.withheld, &self.config.words.cut);
        (self.api.close(number, &said).await)
            .map_err(|why| format!("GitHub did not close the pull request {}: {why}", pull.url))?;
        Ok(service::PullClosed::Closed)
    }

    async fn pull_merged(&self, number: u64) -> Result<service::PullMerged, Failed> {
        use service::PullMerged::{Merged, NotMerged};
        let main = &self.project.main;
        let Some(pull) = self.api.pull(number).await? else {
            return Ok(NotMerged(format!(
                "GitHub has no pull request {number} in the repository"
            )));
        };
        Ok(match pull.state {
            State::Merged if pull.base == *main => Merged,
            State::Merged => NotMerged(format!(
                "pull request {number} merged into {}, not into {main}",
                pull.base
            )),
            State::Open => NotMerged(format!("pull request {number} is still open")),
            State::Closed => NotMerged(format!("pull request {number} was closed without a merge")),
        })
    }

    async fn main_pulls(&self, commits: &[String]) -> Result<Option<BTreeMap<String, Vec<u64>>>, String> {
        let mut said = BTreeMap::new();
        for some in commits.chunks(api::COMMITS) {
            said.extend(self.api.commit_pulls(&self.project.main, some).await?);
        }
        Ok(Some(said))
    }

    async fn reopen(&self, branch: &Branch<'_>) -> Result<(), String> {
        let pulls = self.api.pulls(&branch.place.branch).await?;
        if pulls.iter().any(|p| p.state == State::Open) {
            return Ok(());
        }
        // The newest of the work's pull requests into main, as GitHub lists them, the newest first.
        let latest = (pulls.iter()).find(|p| p.base == self.project.main);
        match latest {
            Some(closed) if closed.state == State::Closed => (self.api.reopen(closed.number).await)
                .map_err(|why| format!("GitHub did not open the pull request {} again: {why}", closed.url)),
            _ => Ok(()),
        }
    }
}

impl<A: Api> machines::Busy for GitHub<A> {
    fn going<'a>(
        &'a self,
        machine: &'a str,
        engine_only: bool,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
        Box::pin(self.running_on(machine, engine_only))
    }

    fn busy_runners<'a>(
        &'a self,
        machine: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, Failed>> + Send + 'a>> {
        Box::pin(self.busy_on(machine))
    }
}

/// The pattern of git's that takes the name of every branch a call of `run_tests` of the work pushes a commit to, a place
/// no work's own branch is in: `wf-try/<the work's branch>/` and anything after it, the branches of its calls.
fn trial_pattern(branch: &Branch<'_>) -> String {
    format!("{TRIALS}{}/*", branch.place.branch)
}

/// What the name of every branch a call of `run_tests` pushes to begins with ([`trial_branch`]).
const TRIALS: &str = "wf-try/";

/// The branches `git ls-remote --heads` listed, one to a line as `<commit>\t<reference>`: each by its name with the
/// whole name of its commit, in the order listed, which is that of their names.
fn heads(listed: &str) -> Vec<(String, String)> {
    (listed.lines())
        .filter_map(|line| line.split_once('\t'))
        .filter_map(|(commit, reference)| Some((reference.strip_prefix("refs/heads/")?, commit)))
        .map(|(name, commit)| (name.to_string(), commit.to_string()))
        .collect()
}

/// One branch for each tool call or reach run. A retried round uses the same branch.
fn trial_branch(branch: &Branch<'_>, asking: Asking) -> String {
    format!("{TRIALS}{}/{}", branch.place.branch, asking.call_name())
}

/// The pattern of git's that takes the name of every branch the check of the work pushes a commit to, a place no work's
/// own branch is in: `wf-check/<the work's branch>/` and anything after it.
fn check_pattern(branch: &Branch<'_>) -> String {
    format!("wf-check/{}/*", branch.place.branch)
}

/// The branch on GitHub that the commit a run of the check judges is pushed to, which its workflows check out: one for
/// each run of the check, which every round of the run pushes to, `wf-check/<the work's branch>/run/<run>`; the steps of
/// a search of a lot push beside it ([`GitHub::judged`]).
fn check_branch(branch: &Branch<'_>, asking: Asking) -> String {
    format!("wf-check/{}/{}", branch.place.branch, asking.call_name())
}

/// The branch of the step of a lot's search on the commit at `place`: beside the run's, one for each place, as the
/// steps go on together and git keeps no branch under another.
fn step_branch(branch: &Branch<'_>, asking: Asking, place: usize) -> String {
    search_branch(&branch.place.branch, asking, place)
}

pub(crate) fn search_branch(branch: &str, asking: Asking, place: usize) -> String {
    format!("wf-check/{branch}/{}-{place}", asking.call_name())
}

/// Whether what git said of a push GitHub refused is GitHub failing on its own, which passes: the push is asked again
/// after a wait, as a request GitHub answers with a 5xx is. It is, as the engine's records of 86 refused pushes show
/// (`research/transient-github-failures.md`), where a line that says `[remote rejected]` gives as its reason exactly
/// `failed` (what GitHub says where it gives none) or `Internal Server Error`, or a line GitHub's own server prints
/// (`remote:`) says it could not write a file. A reason GitHub names (a permission, a protected branch, a missing
/// scope, a hook that declined, a branch that is not a fast forward), one no push was seen to pass after, and words not
/// known, are a refusal as it was, since a wait would hide what is wrong behind what is expected.
fn push_fault(words: &str) -> Option<decide::Obstacle> {
    let fails = words.lines().any(|line| {
        let line = line.trim();
        (line.contains("[remote rejected]")
            && (line.ends_with("(failed)") || line.ends_with("(Internal Server Error)")))
            || (line.starts_with("remote:") && line.contains("unable to write file"))
    });
    fails.then_some(decide::Obstacle::Fault)
}

/// What the exact lookup tells after a trial branch could not be created.
fn trial_after_refusal(refused: Failed, read: Result<Option<String>, Failed>) -> Result<ToRun, Failed> {
    match read {
        Ok(Some(commit)) => Ok(ToRun {
            commit,
            untracked: String::new(),
        }),
        Ok(None) => Err(refused),
        Err(read) if read.hindrance.is_some() => Err(read.said(|why| format!("{}\n{why}", refused.why))),
        Err(read) => Err(refused.said(|why| format!("{why}\n{}", read.why))),
    }
}

/// The reference that holds main's head as GitHub last gave it, fetched there from the remote of this name, main of
/// this name.
pub(crate) fn kept_main(remote: &str, main: &str) -> String {
    format!("refs/remotes/{remote}/{main}")
}

/// The commit a fetch run with `--porcelain --verbose` left at `reference`, the local reference or `FETCH_HEAD` it
/// wrote, as the line it printed for it says: `<flag> <old> <new> <reference>`, the new commit the third word. Why where
/// it printed no such line, with what it printed.
fn fetched_into(out: &str, reference: &str) -> Result<String, String> {
    // The flag is one character, a space for a fast-forward, and a space follows it.
    let written = out.lines().find_map(|line| {
        let (flag, rest) = (line.get(..1)?, line.get(1..)?.strip_prefix(' ')?);
        let mut words = rest.split(' ');
        let (_, new, at) = (words.next()?, words.next()?, words.next()?);
        (at == reference && flag != "!" && flag != "-").then_some(new)
    });
    match written {
        Some(new) if !new.is_empty() => Ok(new.to_string()),
        _ => Err(format!(
            "the fetch printed no line that says what it wrote at {reference}; it printed: {out:?}"
        )),
    }
}

/// What a fetch that failed said, saying where git did not know an option the fetch is given, as a git older than
/// 2.41, which has no `--porcelain`, exits with 129 and says.
fn fetch_failed(fetched: git::Said) -> String {
    let words = if fetched.err.is_empty() {
        fetched.out
    } else {
        fetched.err
    };
    match fetched.code == Some(129) && words.contains("unknown option") {
        true => format!("{words} (the fetch is run with --porcelain, which needs git 2.41 or newer)"),
        false => words,
    }
}

/// Whether the key is one of a remote named by an address rather than a name, `remote.<address>.<name>`, which git
/// applies to every push and fetch given that address: a path, or what has a scheme or a host before a colon.
fn for_an_address(key: &str) -> bool {
    let Some(rest) = key.strip_prefix("remote.") else {
        return false;
    };
    let Some((sub, _)) = rest.rsplit_once('.') else {
        return false;
    };
    sub.contains(':') || sub.starts_with('/') || sub.starts_with('.') || sub.starts_with('~')
}

/// How much of what the work wrote of itself its pull request shows, in characters; the rest is on the engine's page.
/// GitHub keeps a body of 65,536 characters, and a reader of the pull request needs far less than that.
const ABOUT: usize = 16_000;

/// The words that close an issue a pull request names once it merges, as GitHub reads them.
const CLOSING: [&str; 9] = [
    "close", "closes", "closed", "fix", "fixes", "fixed", "resolve", "resolves", "resolved",
];

/// What breaks a mention, a reference or a closing word as GitHub reads them, and shows as nothing.
const UNSEEN: char = '\u{200B}';

/// What an agent wrote, as it may be published on the repository: no mention notifies anyone, no reference names an
/// issue or a pull request, and no closing word closes one, each broken by an unseen space after its first character
/// (`@`, `#`, the word's first letter); every path withheld is said as what it is; and the text is cut to [`ABOUT`]
/// characters, saying so. GitHub's own reading of a fenced block is not relied on for any of it.
pub(crate) fn neutral(text: &str, withheld: &[(String, String)], cut: &str) -> String {
    let mut text = text.to_string();
    for (path, said) in withheld {
        text = text.replace(path.as_str(), said.as_str());
    }
    if text.chars().count() > ABOUT {
        text = text.chars().take(ABOUT).collect();
        text.push('\n');
        text.push_str(cut);
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if CLOSING.contains(&word.to_ascii_lowercase().as_str()) {
            let mut chars = word.chars();
            out.extend(chars.next());
            out.push(UNSEEN);
            out.extend(chars);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        flush(&mut word, &mut out);
        out.push(c);
        if c == '@' || c == '#' {
            out.push(UNSEEN);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// A fence of backticks longer than any run of them in the text, so that the text cannot end the block it is in.
fn fence(text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    "`".repeat((longest + 1).max(3))
}

/// How many characters of the name of a work's merge its pull request and its merge's commit take: GitHub refuses a
/// title of more than 256, and the name is one line.
const TITLE: usize = 200;

impl<A: Api> GitHub<A> {
    /// What `run_tests` finds of the work, as [`Host::run_tests`] says; a failure is of the kind the host's answer
    /// tells.
    async fn tests(
        &self,
        branch: &Branch<'_>,
        named: &Named,
        asking: Asking,
        stop: &mut Stop,
    ) -> Result<Option<String>, Failed> {
        if let Some(answer) = self.recorded_answer(branch.work, asking, stop) {
            return Ok(Some(answer));
        }
        // What the check before the merge refuses, this refuses the same way: the repository's configuration and a
        // worktree off the work's branch.
        let place = branch.place;
        let words = (self.config.tool.as_ref())
            .and_then(|tool| tool.github.as_ref())
            .ok_or("the words of run_tests (agents/tools/run_tests.toml) have no [github]")?;
        git::worktree(place)?;
        git::configuration(&self.project, place).await?;
        if let Some(off) = git::on_branch(place).await? {
            return Ok(Some(fill(&words.not_on_branch, &off.slots())));
        }
        // Only what is named is run: a request that names nothing is the agent's to ask again, and the full workflows
        // are the check before the merge's.
        let given = self.given();
        if named.is_empty() {
            let measure = (self.config.tool.as_ref())
                .and_then(|tool| crate::system::measure_words(tool, given.ci.as_ref()))
                .ok_or("the words of run_tests (agents/tools/run_tests.toml) have no [places.measure]")?;
            return Ok(Some(fill(&words.none_named, &[("measure", &measure)])));
        }
        let eligible = branch.batch
            && matches!(asking, Asking::Call(_))
            && named.measure.is_empty()
            && named.workflows.is_empty()
            && named.log.is_empty();
        let previous = if eligible {
            self.earlier_direct(branch.work, asking)?
        } else {
            None
        };
        // Each workflow the request needs is asked for before anything is pushed, so that one the project cannot run
        // keeps the others from being run either: the fast workflow for the tests and checks named, the measure
        // workflow for the measurements.
        let ci = given.ci.as_ref();
        // A machine this installation lacks holds the request, but only where nothing else refuses it.
        let mut missing = Vec::new();
        // The machine runs a batch's named workflows whole beside its checks. Hosted, each is a run of its own.
        let whole = (ci.and_then(|ci| ci.full.whole.as_ref())).filter(|_| eligible);
        let (workflows, checks): (Vec<_>, Vec<_>) = (named.checks.iter().cloned())
            .partition(|check| whole.is_some_and(|whole| whole.workflows.contains(check)));
        let fast_named = Named {
            checks,
            ..named.clone()
        };
        let fast = match named.tests.is_empty() && fast_named.checks.is_empty() {
            true => None,
            false => match self.fast_role(ci, &fast_named)? {
                Ok(fast) => Some(fast),
                Err(fast::Unrunnable::Why(refused)) => return Ok(Some(self.says_which_reading(refused, &given)?)),
                Err(fast::Unrunnable::NoRunner(why)) => {
                    missing.push(why);
                    None
                }
            },
        };
        let measure = match named.measure.is_empty() {
            true => Vec::new(),
            false => match self.measurements(ci, &named.measure, stop.refused_machines())? {
                Ok(measure) => measure,
                Err(fast::Unrunnable::Why(refused)) => return Ok(Some(self.says_which_reading(refused, &given)?)),
                Err(fast::Unrunnable::NoRunner(why)) => {
                    missing.push(why);
                    Vec::new()
                }
            },
        };
        // The workflows a request names are followed for as long as the fast workflow may take, which the project's
        // declaration gives: a project that declares no workflows has no such time, and the request is refused before
        // anything is pushed.
        let pushed_by = match (named.workflows.is_empty(), ci) {
            (true, _) => None,
            (false, Some(ci)) => Some(&ci.fast),
            (false, None) => return Ok(Some(words.no_fast.clone())),
        };
        if pushed_by.is_some() {
            self.pushed_limit(stop)?;
        }
        // Tests known by the project's earlier fast runs to take longer than the budget refuse the whole request
        // before anything is pushed or run, measurements included.
        if fast.is_some()
            && !eligible
            && let Some(refused) = self.refused_for_time(&given, named, asking, stop)?
        {
            return Ok(Some(refused));
        }
        let commit_words = (self.config.tool.as_ref())
            .and_then(|tool| tool.commit.as_ref())
            .ok_or("the words of run_tests (agents/tools/run_tests.toml) have no [commit]")?;
        let trying = trial_branch(branch, asking);
        let reference = format!("refs/heads/{trying}");
        let kept = if pushed_by.is_some() {
            self.trial_head(&reference).await?
        } else {
            previous.as_ref().map(|call| call.commit.clone())
        };
        if let (Some(kept), Some(selected)) = (&kept, &named.lock_commit)
            && kept != selected
        {
            return Err(format!("the test branch holds {kept}, but the lock step selected {selected}").into());
        }
        let kept_is_none = kept.is_none();
        let to_run = match kept {
            Some(commit) => ToRun {
                commit,
                untracked: String::new(),
            },
            None => match commit_to_run(&self.project, place, named.revision()).await? {
                Ok(to_run) => to_run,
                Err(refused) => {
                    return Ok(Some(format!(
                        "{}\n{}",
                        refused.said(commit_words),
                        words.nothing_pushed
                    )));
                }
            },
        };
        let ToRun { commit, untracked } = match missing.is_empty() && kept_is_none && pushed_by.is_some() {
            true => self.create_trial(&reference, to_run).await?,
            false => to_run,
        };
        let tell = |mut said: Vec<String>| {
            if !untracked.is_empty() {
                said.insert(0, fill(&commit_words.untracked, &[("files", &untracked)]));
            }
            said.join("\n\n")
        };
        let request = fast::Request {
            work: branch.work,
            commit: &commit,
            asking,
            again: 0,
            runs: fast::Runs::Own,
            given: &given,
            lot_input: None,
            reads: None,
        };
        let mut said = Vec::new();

        let resumed = previous.and_then(|call| call.hosted);
        let mut fast = fast.cloned();
        // A cancellation request alone does not mean the run ended. Reuse the hosted lookup
        // below unless GitHub confirms that every run of this call was cancelled.
        let mut listed = None;
        let try_direct = match (resumed, &mut fast) {
            (None, _) => eligible,
            (Some(_), None) => false,
            (Some(workflow), Some(fast)) => {
                fast.workflow = workflow;
                let Some(runs) = self.fast_runs(fast, request, &fast_named, stop).await? else {
                    return Ok(None);
                };
                let cancelled = runs.all_cancelled(&fast.workflow, stop);
                listed = Some(runs);
                cancelled
            }
        };
        if try_direct
            && let Some(ci) = ci
            && ci.fast.direct.is_some()
            && let Some(machine) = &self.tuned().direct
        {
            let workflow = missing.is_empty().then_some(ci.fast.workflow.as_str());
            let direct = self.direct((Some(machine), &ci.fast), workflow, request, named, stop, tell);
            let answer = tokio::select! {
                biased;
                () = stop.told() => return Ok(None),
                answer = direct => answer?,
            };
            match answer {
                direct::Answer::Done(result) => return Ok(Some(result)),
                direct::Answer::Hosted(Some(note)) => said.push(note),
                direct::Answer::Hosted(None) => {}
            }
        }
        // Every refusal has been made by now: what only a runner stands in the way of is held, with nothing pushed.
        if !missing.is_empty() {
            missing.dedup();
            missing.extend(said);
            let why = self.says_which_reading(missing.join("\n"), &given)?;
            return Err(Failed::held(why, decide::Obstacle::NoRunner, None));
        }
        let fast = fast.as_ref();
        if fast.is_some() || !workflows.is_empty() || !measure.is_empty() || pushed_by.is_some() {
            // The commit is pushed to a branch of its own for this call, never to the work's branch, which the check
            // before the merge pushes: a commit named only to be run, such as one that shows a new test red on the code
            // before the change, must not land on the work's branch.
            let pushed = tokio::sync::Notify::new();
            let stop = &*stop;
            let followed = async {
                if pushed_by.is_none() {
                    self.push_to(&commit, &reference, Push::Advance)
                        .await
                        .map_err(crate::acts::failing::told)?;
                }
                pushed.notify_one();
                let Some(fast) = pushed_by else {
                    return Ok::<_, Failed>(Some(Vec::new()));
                };
                let pushing = pushed::Pushing {
                    commit: &commit,
                    branch: &trying,
                    workflows: &named.workflows,
                    fast,
                };
                self.push_started(&pushing, stop)
                    .await
                    .map(|one| one.map(|one| vec![one]))
            };
            let checked = async {
                let mut said = Vec::new();
                if fast.is_none() {
                    // Jobs are read from the fast run alone, and this request has none.
                    let words = self.tool()?.result.as_ref();
                    let words = words.ok_or("the words of run_tests have no [result]")?;
                    said.extend(named.log.iter().map(|job| fill(&words.no_job, &[("job", job)])));
                }
                if fast.is_none() && workflows.is_empty() && measure.is_empty() {
                    return Ok(Some(said));
                }
                // Ordinary checks can read the base and earlier fast runs while the push is in flight. A request
                // with a named push workflow has already checked which commit reached its trial branch.
                let ((), base, earlier) = tokio::join!(pushed.notified(), self.base_read(&commit), async {
                    match (listed, fast) {
                        (Some(runs), _) => Ok(Some(runs)),
                        (None, Some(fast)) => self.fast_runs(fast, request, &fast_named, stop).await,
                        (None, None) => Ok(None),
                    }
                });
                let base = match measure.is_empty() {
                    // default: fast runs that stand on no known commit of main are kept with no base and are not
                    // judged by that base. Measurements require it.
                    true => base.ok(),
                    false => Some(base?),
                };
                if let Some(fast) = fast {
                    let Some(runs) = earlier? else { return Ok(None) };
                    let one = self.run_role(fast, request, &fast_named, base.clone(), runs, stop);
                    let Some(one) = one.await? else {
                        return Ok(None);
                    };
                    said.push(one);
                }
                if !workflows.is_empty() {
                    let base = base.as_ref().ok_or("the branch stands on no known commit of main")?;
                    let Some(one) = self.run_whole(request, &base.commit, workflows, stop).await? else {
                        return Ok(None);
                    };
                    said.push(one);
                }
                if let Some(base) = base.as_ref() {
                    for measuring in &measure {
                        let Some(one) = self.run_measurement(measuring, base, request, stop).await? else {
                            return Ok(None);
                        };
                        said.push(one);
                    }
                }
                Ok::<_, Failed>(Some(said))
            };
            let (Some(followed), Some(checked)) = tokio::try_join!(biased; followed, checked)? else {
                return Ok(None);
            };
            said.extend(checked);
            said.extend(followed);
            // Keep a branch with named push runs until the work ends so that a retry can read its original commit.
            if pushed_by.is_none() {
                // default: a trial branch that could not be deleted is swept as the work ends.
                let _ = self.api.delete(&trying).await;
            }
        }
        Ok(Some(tell(said)))
    }

    /// The title of the work's pull request: the name of its merge, made [`neutral`] as what the work writes is, cut
    /// to [`TITLE`] characters, saying so.
    fn title(&self, branch: &Branch<'_>) -> String {
        let title = neutral(branch.title.trim(), &self.config.withheld, &self.config.words.cut);
        if title.chars().count() <= TITLE {
            return title;
        }
        let mut cut: String = title.chars().take(TITLE - 1).collect();
        cut.push('…');
        cut
    }

    /// The message under the title of the work's merge: what the work wrote of itself, as the pull request's body has
    /// it, made [`neutral`] as what the work writes is; the co-authors its commits name, which are read from the commits'
    /// messages alone; and the lines that name its item and its work ([`crate::commit_lines::squashed`]). It is given,
    /// for the repository's settings not to choose it, which would leave the lines out. What the commits say is not in
    /// it, so a commit that was a scratch, a revert or work in progress leaves nothing there. The work's commits are
    /// those its head `head` holds and main's head `main` does not.
    async fn message(&self, branch: &Branch<'_>, main: &str, head: &str) -> Result<String, String> {
        let messages = git::work_messages(&self.project.repo, main, head).await?;
        let tidy = |text: &str| neutral(text, &self.config.withheld, &self.config.words.cut);
        Ok(crate::commit_lines::squashed(
            &self.project.commits,
            branch.whose(),
            branch.about,
            &messages,
            &tidy,
        ))
    }

    /// What the pull request of the work says of itself: what the work wrote of itself, as a block of plain text made
    /// [`neutral`], then what the pull request is. A person's edit of the body is written over at the next check.
    fn body(&self, branch: &Branch<'_>) -> String {
        let words = &self.config.words;
        let about = neutral(branch.about.trim(), &self.config.withheld, &words.cut);
        let work = branch.work.to_string();
        let what = fill(&words.body, &[("work", &work)]);
        if about.is_empty() {
            return what;
        }
        let fence = fence(&about);
        let block = format!("{fence}text\n{about}\n{fence}");
        format!("{}{what}", fill(&words.about, &[("about", &block)]))
    }
}

/// The paths nothing published names, each with what is said in its place: the longest first, so that one inside
/// another is said as the one it is in.
pub(crate) fn withheld(
    data: &Path,
    repo: &Path,
    home: Option<String>,
    said: &flow::agents::Withheld,
) -> Vec<(String, String)> {
    let mut withheld = vec![
        (data.display().to_string(), said.data.clone()),
        (repo.display().to_string(), said.repository.clone()),
    ];
    withheld.extend(home.filter(|home| home.len() > 1).map(|home| (home, said.home.clone())));
    withheld.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
    withheld
}

/// A length of time in words: whole minutes from two minutes on, seconds below.
fn span(time: Duration) -> String {
    let seconds = time.as_secs();
    if seconds >= 120 && seconds.is_multiple_of(60) {
        format!("{} minutes", seconds / 60)
    } else if seconds == 1 {
        "1 second".to_string()
    } else {
        format!("{seconds} seconds")
    }
}
