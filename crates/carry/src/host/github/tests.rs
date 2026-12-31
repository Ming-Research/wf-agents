//! The GitHub host against a fake of GitHub: a bare repository on disk and pull requests and checks in memory.
//!
//! - `building`: the latest run of the build workflow on main and the program it uploaded, as installing a build reads them.
//! - `continued`: where a work that continues a branch or a pull request starts, and the pull request it takes the
//!   place of.
//! - `ends`: the pull request's text and draft, the checks that hold no work, main red, and the end of a work.
//! - `again`: a check or a call of `run_tests` given again after the engine started again, which finds the runs it
//!   asked for.
//! - `budgets`: a check whose full workflows ran steps the project gave a budget: the files of the run reach the
//!   verdict's steps over their budget and budgets that match none.
//! - `red`: a check whose full workflows failed tests alone, which are run again on the commit and on main's head.
//! - `first`: a check whose project runs some checks first, beside the full workflows, whose runs are cancelled as soon
//!   as one of those checks fails.
//! - `reran`: a check whose full workflow ended with a job red that no failed test of its own explains, which is run
//!   again once on the commit, as soon as its run has ended.
//! - `slow`: a check where a test new to the project passed and took longer than the limit the project declares for one
//!   test, which is run again twice and fails the commit where it takes longer each time.
//! - `slow_edges`: the same check at its edges: a reading of exactly the line, one name in two units, and tests that
//!   are not judged for their time.
//! - `time_again`: a check whose tests that passed took longer than their machine's own history says, which runs the
//!   full workflows again once on the same commit and machine and fails the commit only where they took longer again.
//! - `failures`: what a failed test says and the kind of its failure, as the results of a run write them.
//! - `found`: a call's run found however many runs were made after it, by its number or in the runs made since the
//!   call began, and said not to be found where GitHub's list cannot show it.
//! - `interleaved`: the engine's account of an engine-only machine under runs placed on several threads while
//!   measurements ask for it, and the pick over every combination of what it is given.
//! - `looking`: what the check of the settings reads of GitHub for a project, which changes nothing there.
//! - `looks`: what the waits for runs of a workflow cost GitHub's limit on requests.
//! - `measured`: the file this repository's measure workflow writes, read as the engine reads a measurement's file.
//! - `sliced`: a measurement run in slices: the rounds and pieces of the next, the time it may take, the turn it asks
//!   for anew, a slice that fails, a request given again, and the resolution the result says.
//! - `merging`: the merge the host lands on main by a push of its own, which the engine keeps before it is sent and
//!   settles by what main holds.
//! - `nightly`: the nightly workflows of the project, whose latest runs on main the engine reads.
//! - `schedule_forms`: the forms of a workflow file's schedule the reader takes, as YAML reads them: a byte order mark, line
//!   endings, a document marker, and a `schedule` key that is no trigger.
//! - `nightly_steps`: the steps the runs of a nightly workflow measured at commits of main, which the watch reads from
//!   each run's artifact, once for each run.
//! - `nightly_lists`: the tests the runs of a nightly workflow that lists the project's tests ran, which the watch reads
//!   from each run's artifact: the newest ended run once, and only where its list is whole.
//! - `loads`: what a wait for a runner, or a measurement that holds a machine, says of the machine's load to the work's
//!   loop, which the engine judges the machine by; it asks GitHub for nothing the wait did not.
//! - `queued`: a run that waits for a runner, which waits on while one is online and is cancelled where none is.
//! - `pushed`: a push GitHub refuses, which only holds what asked where GitHub fails on its own.
//! - `closing`: a pull request the architect of the project closes, with its reason said on it.

mod again;
mod ahead;
mod budgets;
mod building;
mod closing;
mod continued;
mod earlier;
mod early;
mod ended;
mod ends;
mod failures;
mod first;
mod found;
mod interleaved;
mod loads;
mod looking;
mod looks;
mod lots;
mod measured;
mod merging;
mod nightly;
mod nightly_edges;
mod nightly_lists;
mod nightly_starts;
mod nightly_steps;
mod picks;
mod precheck;
mod pushed;
mod pushed_runs;
mod queued;
mod record;
mod red;
mod released;
mod reran;
mod schedule_forms;
pub(super) mod seeded;
mod sliced;
mod slow;
mod slow_edges;
mod starts;
mod time_again;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use decide::run::Failure;
use decide::{HaltId, RunId};
use store::WorkNumber;
use tokio::sync::Mutex;

use super::api::{Check, Outcome};
use super::app::stand_in;
use super::fake::{Asked, Fake};
use super::*;
use crate::git::Place;
use crate::git::tests::{Repo, commit, history, no_maintenance, run};
use crate::held::Held;

mod agents;
mod direct;
mod fast;

const WORK: WorkNumber = WorkNumber(1);

/// A local repository, its bare repository on GitHub holding its main branch, and the GitHub host over both; and how
/// many calls and rounds have asked it for runs, each asking anew.
pub(crate) struct Hub {
    pub(crate) repo: Repo,
    pub(crate) host: Arc<GitHub<Fake>>,
    asked: AtomicU64,
}

/// The installation the tests' host is of.
const INSTALLATION: Uuid = Uuid::from_u128(1);

/// The words of `run_tests`, as this repository's file beside the flows gives them, but for what it says of a run that
/// cannot be had (`[run]`), which is in words that are the file's own in no place but the ones they fill, so that a
/// result in them is read from the words the host is given.
fn tool() -> flow::agents::Tool {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../flow/agents/tools/run_tests.toml"
    ));
    let mut tool: flow::agents::Tool = toml::from_str(text).expect("the file of run_tests reads");
    tool.run = Some(run_said());
    tool
}

/// Puts the file of each nightly workflow the hub's project declares on main of GitHub, with no schedule of its own, and
/// gives the engine's clone that main, so that a reading of a workflow that passed reads its file there.
fn on_main_without_schedule(hub: &Hub) {
    let given = hub.host.given_cell().get();
    let Some(nightly) = given.ci.as_ref().and_then(|ci| ci.nightly.as_ref()) else {
        return;
    };
    let dir = hub.repo.data.join("nightly-files");
    if dir.exists() {
        return;
    }
    let bare = hub.github().bare.to_str().expect("a path in UTF-8").to_string();
    run(&hub.repo.data, &["clone", "-q", &bare, "nightly-files"]);
    std::fs::create_dir_all(dir.join(".github/workflows")).expect("the directory is made");
    for workflow in &nightly.workflows {
        let text = "name: nightly\non: workflow_dispatch\njobs:\n  check:\n    runs-on: x\n";
        std::fs::write(dir.join(".github/workflows").join(workflow), text).expect("the file is written");
    }
    run(&dir, &["add", "."]);
    let identity = ["-c", "user.name=Tester", "-c", "user.email=tester@example.com"];
    run(
        &dir,
        &[&identity[..], &["commit", "-q", "-m", "Add the nightly workflows"]].concat(),
    );
    run(&dir, &["push", "-q", "origin", "HEAD:main"]);
    run(
        &hub.repo.project.repo,
        &["fetch", "-q", &bare, "+main:refs/remotes/origin/main"],
    );
}

/// Runs `watch` with the paused clock of a test held from passing by itself. A reading of a nightly workflow runs git,
/// whose time limit such a clock would reach while nothing else runs.
fn holding_the_clock<F: std::future::Future>(watch: F) -> impl std::future::Future<Output = F::Output> {
    let (held, dropped) = std::sync::mpsc::channel::<()>();
    tokio::task::spawn_blocking(move || dropped.recv());
    async move {
        let _held = held;
        watch.await
    }
}

/// What the tests' host says of a run that cannot be had, each with the places its key's doc names.
fn run_said() -> flow::agents::RunWords {
    let words = |text: &str| text.to_string();
    flow::agents::RunWords {
        dispatch_refused: words("RUN-DISPATCH-REFUSED {workflow} {main} {commit}: {why}"),
        not_listed: words("RUN-NOT-LISTED {workflow} {commit} after {waited}"),
        no_runner: words("RUN-NO-RUNNER {workflow} {commit} after {waited} ({url}) {runner}"),
        runner_unknown: words("RUN-RUNNER-UNKNOWN {workflow} {commit} after {waited} ({url}) {runner} ({why})"),
        no_runner_yet: words("RUN-NO-RUNNER-YET {workflow} {commit} {runner}"),
        runs_unknown_began: words("RUN-UNKNOWN-BEGAN {workflow}"),
        runs_window_passed: words("RUN-WINDOW-PASSED {workflow} {most} {since}"),
        artifact_unreadable: words("RUN-ARTIFACT-UNREADABLE {name}: {why}"),
        artifact_missing: words("RUN-ARTIFACT-MISSING {name}"),
        artifact_not_fetched: words("RUN-ARTIFACT-NOT-FETCHED {name}: {why}"),
    }
}

/// The project's two workflows as the tests' project declares them: `fast.yml`, which runs the lint by name, and
/// `ci.yml`, the full one, both reporting in `test-results`.
fn ci() -> flow::agents::Ci {
    use flow::agents::{Ci, CiFast, CiFull};
    Ci {
        fast: CiFast {
            reach: None,
            direct: None,
            workflow: "fast.yml".to_string(),
            runners: vec!["github".to_string()],
            runner_input: "runner".to_string(),
            commit_input: "commit".to_string(),
            call_input: "call".to_string(),
            tests_input: "tests".to_string(),
            checks_input: "checks".to_string(),
            test_stop_input: "test_stop".to_string(),
            budget_input: String::new(),
            work_input: String::new(),
            budget: None,
            checks: vec!["lint".to_string()],
            results: "test-results".to_string(),
            too_long: "1m".to_string(),
        },
        full: CiFull {
            workflows: vec!["ci.yml".to_string()],
            runners: vec!["github".to_string()],
            runner_input: "runner".to_string(),
            too_long: "1m".to_string(),
            commit_input: "commit".to_string(),
            call_input: "call".to_string(),
            test_stop_input: "test_stop".to_string(),
            work_input: String::new(),
            kind_input: String::new(),
            results: "test-results".to_string(),
            whole: None,
            first_checks: Vec::new(),
            publish_runs: false,
            ahead: Vec::new(),
            earlier_commits: Vec::new(),
            precheck: Vec::new(),
            precheck_most: None,
        },
        measure: std::collections::BTreeMap::new(),
        lot_input: None,
        nightly: None,
        test_too_long: None,
    }
}

/// How the tests' project merges a pull request: not as the host's tests do, so that what reaches the host is seen to
/// come from the declaration.
fn merging() -> flow::agents::Merging {
    flow::agents::Merging {
        merge_method: "merge".to_string(),
        delete_branch: true,
        lot_most: 1,
        batches: false,
    }
}

/// What the engine writes on a pull request, as the files of this repository's flows say it.
/// What a declaration that gives nothing gives, for a test of what a request does that reads nothing of it.
pub(super) fn no_given() -> &'static Given {
    static NONE: std::sync::OnceLock<Given> = std::sync::OnceLock::new();
    NONE.get_or_init(Given::default)
}

fn words() -> flow::agents::PullRequest {
    crate::acts::pull_request()
}

/// How the tests' host judges the CI: the checks `lint` and `test`, and a look at the runs every millisecond, as the
/// host may run git between its looks and the clock cannot be stopped for it. The time a run may take and the window a
/// run may wait to be taken are long, a minute each: a test that goes through one of them sets its own short, and every
/// other test is not cut by a machine that is slow for a moment.
fn config(bare: &std::path::Path) -> Config {
    Config {
        direct_dir: bare.with_extension("direct"),
        url: bare.display().to_string(),
        remote: "origin".to_string(),
        start: Duration::from_secs(60),
        merge_method: "squash".to_string(),
        delete_branch: false,
        ci: Some(ci()),
        runners: vec!["github".to_string()],
        tool: Some(tool()),
        check: Some(crate::acts::words().check),
        fast_poll: Duration::from_millis(1),
        slow_poll: Duration::from_millis(1),
        credential: None,
        app_id: super::fake::APP,
        withheld: Vec::new(),
        words: words(),
        installation: INSTALLATION,
        machines: machines(),
    }
}

/// Puts what the settings give a host back in a configuration, from which a host takes it as it is made.
fn put_back(config: &mut Config, tuned: &Tuned) {
    let Tuned {
        remote,
        start,
        runners,
        credential,
        app_id,
        direct: _,
    } = tuned.clone();
    (config.remote, config.start, config.runners) = (remote, start, runners);
    (config.credential, config.app_id) = (credential, app_id);
}

/// What a host takes of a configuration as it is made, and leaves empty there.
fn taken_from(config: &mut Config) -> Tuned {
    Tuned {
        remote: std::mem::take(&mut config.remote),
        start: std::mem::take(&mut config.start),
        runners: std::mem::take(&mut config.runners),
        credential: config.credential.take(),
        app_id: std::mem::take(&mut config.app_id),
        direct: None,
    }
}

/// The machines of an installation of its own, which no other host shares.
fn machines() -> Arc<Machines> {
    Arc::new(Machines::new(Arc::new(service::SystemClock)))
}

/// The project names `kind` as the input its full workflows take the kind of each run by.
fn names_kind(config: &mut Config) {
    config.ci.as_mut().expect("a declaration").full.kind_input = "kind".to_string();
}

/// The values the kind input takes in the dispatches of `workflow`, in the order GitHub was asked; none for a dispatch
/// that carries no kind.
fn kinds_of(hub: &Hub, workflow: &str) -> Vec<Option<String>> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch {
                workflow: w, inputs, ..
            } if w == workflow => Some(
                inputs
                    .iter()
                    .find(|(name, _)| name == "kind")
                    .map(|(_, value)| value.clone()),
            ),
            _ => None,
        })
        .collect()
}

/// Every value each dispatch of `workflow` gives the input `name`, in the order GitHub was asked: one list for each
/// dispatch, empty where it gives no such input, and with two entries where it gives the input twice.
fn values_named(hub: &Hub, workflow: &str, name: &str) -> Vec<Vec<String>> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch {
                workflow: w, inputs, ..
            } if w == workflow => Some(
                inputs
                    .iter()
                    .filter(|(input, _)| input == name)
                    .map(|(_, value)| value.clone())
                    .collect(),
            ),
            _ => None,
        })
        .collect()
}

impl Hub {
    /// A hub whose repository and bare repository on GitHub are copies of the ones made once for their content
    /// ([`Repo::made_once`]): the bare repository holds the repository's main branch, and runs no maintenance of
    /// git's own after a push.
    pub(crate) fn new() -> Hub {
        let repo = Repo::made_once("false", "hub", include_str!("tests.rs"), |made| {
            let data = made.join("data");
            run(&data, &["init", "-q", "--bare", "-b", "main", "github.git"]);
            no_maintenance(&data.join("github.git"));
            let bare = data.join("github.git").display().to_string();
            run(&made.join("repo"), &["push", "-q", &bare, "main"]);
        });
        let bare = repo.data.join("github.git");
        let mut config = config(&bare);
        config.withheld = withheld(&repo.data, &repo.project.repo, None, &config.words.withheld);
        let host = Arc::new(GitHub::new(Fake::new(bare.clone()), repo.project.clone(), config));
        Hub {
            repo,
            host,
            asked: AtomicU64::new(0),
        }
    }

    /// A round of the check that has not asked for a verdict before.
    fn round(&self) -> Asking {
        Asking::Round(RunId(self.asked.fetch_add(1, Ordering::Relaxed) + 1), 1)
    }

    /// A call of `run_tests` that has not asked for its tests to be run before.
    fn call(&self) -> Asking {
        Asking::Call(HaltId(self.asked.fetch_add(1, Ordering::Relaxed) + 1))
    }

    /// Changes the host's configuration, with what its declaration gives it (the workflows, how a pull request is merged,
    /// whether its branch is deleted) and what the settings give it (the remote's name, how long a run may be unlisted,
    /// the runners, the credential, the App's id) put back in it for the change to read and set, as a test writes it.
    pub(super) fn with(mut self, change: impl FnOnce(&mut Config)) -> Hub {
        let host = Arc::get_mut(&mut self.host).expect("the host is changed before its machines know of it");
        let given = host.given.get();
        host.config.ci.clone_from(&given.ci);
        host.config.merge_method.clone_from(&given.merge_method);
        host.config.delete_branch = given.delete_branch;
        put_back(&mut host.config, &host.tuned.get());
        change(&mut host.config);
        host.given.set(Given {
            ci: host.config.ci.take(),
            merge_method: std::mem::take(&mut host.config.merge_method),
            delete_branch: std::mem::take(&mut host.config.delete_branch),
            read: given.read.clone(),
        });
        let tuned = taken_from(&mut host.config);
        host.take(tuned);
        self
    }

    /// A copy of the host's configuration with what its declaration and the settings give it put back, to make another
    /// host of the same project.
    fn config_with_given(&self) -> Config {
        let given = self.host.given();
        let mut config = Config {
            ci: given.ci.clone(),
            merge_method: given.merge_method.clone(),
            delete_branch: given.delete_branch,
            ..self.host.config.clone()
        };
        put_back(&mut config, &self.host.tuned());
        config
    }

    /// The host's configuration, to change before its machines know of it.
    fn config_mut(&mut self) -> &mut Config {
        let host = Arc::get_mut(&mut self.host).expect("the host is changed before its machines know of it");
        &mut host.config
    }

    /// The host, as the engine makes it, tells the machines its measurements run on that it measures there.
    fn sharing(self) -> Hub {
        GitHub::share_machines(&self.host);
        self
    }

    fn place(&self) -> Place {
        self.repo.place(WORK)
    }

    pub(crate) fn github(&self) -> &Fake {
        &self.host.api
    }

    /// Starts the work and commits a file on its branch, giving the commit.
    async fn committed(&self) -> String {
        let place = self.place();
        let started = crate::acts::start(
            &self.repo.project,
            &self.host,
            &branch(&place),
            &Mutex::new(()),
            &crate::held::Stop::never(),
        )
        .await
        .expect("the work starts");
        commit(&started.place.dir, "farewell.txt", "Bye.\n")
    }

    async fn verdict(&self, commit: &str) -> Result<Option<Verdict>, String> {
        self.failing(commit).await.map_err(String::from)
    }

    /// The verdict on the commit, which holds main's head on GitHub, or why there is none, of the kind the host told;
    /// asked as the check asks it, after the host was asked what the commit a merge lands is made with, which pushes the
    /// work's head to its branch and opens its pull request.
    async fn failing(&self, commit: &str) -> Result<Option<Verdict>, Failed> {
        self.failing_at(commit, self.round()).await
    }

    /// As [`Hub::failing`], asked by this round: the same round asking again is the check given again.
    async fn failing_at(&self, commit: &str, round: Asking) -> Result<Option<Verdict>, Failed> {
        let place = self.place();
        let main = self.main_on_github();
        let head = run(&self.repo.project.repo, &["rev-parse", &place.reference()]);
        let mut stop = Stop::never();
        self.host.landing(&branch(&place), &main, &head, &mut stop).await?;
        (self.host)
            .verdict_at(&branch(&place), commit, &main, round, &Mutex::new(()), &mut stop)
            .await
    }

    /// The commit the check makes for the work's merge to land, as it makes it: main's head on GitHub, fetched, and the
    /// work's head merged, in the words the host gives, which pushes the work's head to its branch and opens its pull
    /// request.
    async fn landing(&self) -> String {
        let place = self.place();
        self.landing_of(&branch(&place)).await
    }

    /// As [`Hub::landing`], of the work's branch given so.
    async fn landing_of(&self, branch: &Branch<'_>) -> String {
        let main = self.host.main().await.expect("main is read");
        let head = run(&self.repo.project.repo, &["rev-parse", &branch.place.reference()]);
        let landing = self.landing_said(branch, &mut Stop::never()).await;
        let project = &self.repo.project;
        let git::Merged::Clean(tree) = git::merge_of(project, &main, &head).await.unwrap() else {
            panic!("the work merges into main");
        };
        let at = work::Time(1_765_000_000_000);
        git::land(project, branch.place, (&main, &head, &tree), &landing, at)
            .await
            .unwrap()
    }

    /// What the host says the commit a merge of the work's branch, given so, lands is made with, as the check asks it
    /// before it judges, the stop given: the work's head is pushed to its branch, and its pull request opened or brought
    /// up to the branch's title and to what the work wrote of itself.
    async fn landing_said(&self, branch: &Branch<'_>, stop: &mut Stop) -> Landing {
        let main = self.main_on_github();
        let head = run(&self.repo.project.repo, &["rev-parse", &branch.place.reference()]);
        (self.host.landing(branch, &main, &head, stop).await).expect("the host says it")
    }

    /// The head of main on GitHub.
    pub(crate) fn main_on_github(&self) -> String {
        run(&self.github().bare, &["rev-parse", "main"])
    }

    /// Merges the commit the check passed; a refusal but for a moved main in the host's words.
    async fn merge(&self, checked: &str) -> Result<String, String> {
        self.merging(checked).await.map_err(|not| match not {
            NotMerged::Failed(failed) => failed.why,
            moved => panic!("refused otherwise: {moved:?}"),
        })
    }

    /// Merges the commit the check passed.
    async fn merging(&self, checked: &str) -> Result<String, NotMerged> {
        let place = self.place();
        self.host
            .merge(&branch(&place), Some(checked), &mut Stop::never())
            .await
    }

    /// The commit the branch is at on GitHub.
    fn pushed(&self) -> String {
        let reference = self.place().reference();
        run(&self.github().bare, &["rev-parse", &reference])
    }

    /// The commit's full workflows pass: every job green, and the one test it reports passed.
    pub(super) fn green(&self, commit: &str) {
        let jobs = vec![passed("lint"), passed("test")];
        self.github()
            .fast(commit, jobs, Some(("test-results", fast::junit_green())));
    }

    /// The work's head, checked once, its pull request open.
    async fn pushed_and_checked(&self) -> String {
        let head = run(&self.place().dir, &["rev-parse", "HEAD"]);
        self.green(&head);
        self.verdict(&head).await.unwrap().unwrap();
        head
    }

    /// The commit, checked once, its pull request open.
    async fn pushed_and_checked_after(&self, commit: String) -> String {
        self.green(&commit);
        self.verdict(&commit).await.unwrap().unwrap();
        commit
    }

    /// The branches of calls of `run_tests` that GitHub holds commits on, by name.
    fn trials(&self) -> Vec<String> {
        let found = run(
            &self.github().bare,
            &["for-each-ref", "--format=%(refname:short)", "refs/heads/wf-try"],
        );
        found.lines().map(str::to_string).collect()
    }

    /// The branches the runs of the check hold the commits they judge on, on GitHub, by name.
    fn checks(&self) -> Vec<String> {
        let found = run(
            &self.github().bare,
            &["for-each-ref", "--format=%(refname:short)", "refs/heads/wf-check"],
        );
        found.lines().map(str::to_string).collect()
    }

    /// How many pull requests were opened.
    fn opened(&self) -> usize {
        (self.github().asked().iter())
            .filter(|a| matches!(a, Asked::Open { .. }))
            .count()
    }
}

fn branch(place: &Place) -> Branch<'_> {
    Branch {
        work: WORK,
        item: store::ItemNumber(36),
        title: "Greet the user",
        about: "Greets the user by name.",
        place,
        continues: None,
        batch: false,
    }
}

/// A check, at its own link, with an id made of its name, so that jobs of two names never share one; one that ran to a
/// conclusion took a minute and waited five seconds for a runner, as GitHub's job would say, and any other has no time.
pub(super) fn check(name: &str, outcome: Outcome) -> Check {
    let took = matches!(outcome, Outcome::Passed | Outcome::Failed(_)).then_some(60);
    let queued = took.map(|_| 5);
    let id = (name.bytes()).fold(0u64, |id, b| id.wrapping_mul(257).wrapping_add(u64::from(b)));
    Check {
        id,
        name: name.to_string(),
        outcome,
        url: Some(format!("https://github.example/checks/{name}")),
        took,
        queued,
        labels: Vec::new(),
        runner: None,
        created: None,
        failed_step: None,
        unsettled: None,
        steps: Vec::new(),
        cut_after: None,
    }
}

fn passed(name: &str) -> Check {
    check(name, Outcome::Passed)
}

/// Moves main on GitHub by a commit of `weather.txt` written to its bare repository by one start of git, as a push of
/// another's would leave it, and gives the commit.
fn moved_on_github(hub: &Hub) -> String {
    history(&hub.github().bare, &[(1_900_000_000, "weather.txt", Some("Sunny.\n"))]).remove(0)
}

// Main moves on GitHub and not in the local repository: the fetch gives main's new head, keeps it where the host keeps
// main, and moves the local main branch and the repository's clean checkout on to it.
#[tokio::test]
async fn main_is_fetched_from_github_and_the_local_main_follows_it() {
    let hub = Hub::new();
    let moved = moved_on_github(&hub);
    assert_eq!(hub.host.main().await, Ok(moved.clone()));
    let repo = &hub.repo.project.repo;
    assert_eq!(run(repo, &["rev-parse", "refs/remotes/origin/main"]), moved);
    assert_eq!(run(repo, &["rev-parse", "main"]), moved, "the local main follows");
    assert_eq!(
        std::fs::read_to_string(repo.join("weather.txt")).unwrap(),
        "Sunny.\n",
        "the checkout moves with it"
    );
}

// The clone's name for the repository on GitHub is what the settings last gave the host: after it is replaced, main is
// fetched to the reference under the new name, and the host names that reference as where works branch from. Fails
// where the host keeps reading the name it was made with.
#[tokio::test]
async fn main_is_kept_under_the_name_the_settings_last_gave_the_clone_for_the_repository_on_github() {
    let hub = Hub::new();
    let moved = moved_on_github(&hub);
    assert_eq!(hub.host.kept_main(), "refs/remotes/origin/main");
    assert_eq!(hub.host.main().await, Ok(moved.clone()));
    let repo = &hub.repo.project.repo;
    assert_eq!(run(repo, &["rev-parse", "refs/remotes/origin/main"]), moved);
    hub.host.tuned.set(Tuned {
        remote: "upstream".to_string(),
        ..(*hub.host.tuned()).clone()
    });
    assert_eq!(hub.host.kept_main(), "refs/remotes/upstream/main");
    assert_eq!(hub.host.main().await, Ok(moved.clone()));
    assert_eq!(run(repo, &["rev-parse", "refs/remotes/upstream/main"]), moved);
}

// What the settings give the host of a project on GitHub that a change of them replaces is what `Tune::of` holds: the
// clone's name for the repository, how long a run may be unlisted, the runners, the id of the App the engine acts as, the
// credential and the `gh` command line. Fails where one of them is not taken from the settings.
#[test]
fn what_the_settings_give_the_host_is_what_a_tune_holds() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("app.pem");
    std::fs::write(&key, "a key").unwrap();
    let named = crate::settings::GitHubApp {
        app_id: 7,
        installation_id: 8,
        private_key: key,
    };
    let app = Arc::new(super::App::new(&named, Arc::new(service::SystemClock)).expect("an App"));
    let github = crate::settings::GitHub {
        repository: "owner/name".to_string(),
        remote: "upstream".to_string(),
        direct: None,
        start_minutes: 3,
        gh: "another-gh".to_string(),
        runners: vec!["github".to_string(), "nuc".to_string()],
    };
    let tune = super::Tune::of(&github, Some((app, 7))).expect("a tune");
    assert_eq!(tune.tuned.remote, "upstream");
    assert_eq!(tune.tuned.start, Duration::from_secs(180));
    assert_eq!(tune.tuned.runners, ["github", "nuc"]);
    assert_eq!(tune.tuned.app_id, 7);
    assert!(tune.tuned.credential.is_some());
    assert_eq!(tune.command, "another-gh");
    assert!(super::Tune::of(&github, None).is_err(), "no App, no tune");
}

// What says main's reference for the rounds of a project, made of its host, gives the reference under the name the
// host now has for the clone's remote. Fails where it keeps the name it was made with.
#[tokio::test]
async fn what_says_main_s_reference_to_the_rounds_follows_the_name_the_host_has_now() {
    let hub = Hub::new();
    let main = crate::main_of(&hub.host);
    assert_eq!(main(), "refs/remotes/origin/main");
    hub.host.tuned.set(Tuned {
        remote: "upstream".to_string(),
        ..(*hub.host.tuned()).clone()
    });
    assert_eq!(main(), "refs/remotes/upstream/main");
}

// A work that took main in, once main moved again on GitHub and the host read it, is read by `main...HEAD` in its
// worktree as what the work itself changed, as agents read it; with the local main left old, that range holds all that
// main gained meanwhile.
#[tokio::test]
async fn a_works_range_from_the_local_main_is_the_works_own_after_main_moved() {
    let hub = Hub::new();
    hub.committed().await;
    let dir = hub.place().dir;
    // The repository's checkout is on another branch, as where no directory holds main.
    run(&hub.repo.project.repo, &["switch", "-q", "--detach"]);
    let moved = moved_on_github(&hub);
    assert_eq!(hub.host.main().await, Ok(moved));
    // The engine takes main into the work's branch as a run starts.
    run(
        &dir,
        &[
            "-c",
            "user.name=Engine",
            "-c",
            "user.email=engine@example.com",
            "merge",
            "-q",
            "--no-edit",
            "refs/remotes/origin/main",
        ],
    );
    assert_eq!(run(&dir, &["diff", "--name-only", "main...HEAD"]), "farewell.txt");
}

// Where the update of the checkout that holds the local main stops where the engine cannot tell what it did (a file the
// write leaves differs from the head), the read of main still gives the head GitHub holds, and the reservation of the
// checkout's index and the local main are left as they were for the owner. Fails where the stop makes the read fail.
#[tokio::test]
async fn a_stopped_update_of_the_checkout_keeps_what_it_holds_where_the_host_reads_main() {
    let hub = Hub::new();
    hub.host.project.allowed.set(vec!["filter.*".into()]);
    let repo = hub.repo.project.repo.clone();
    let was = run(&repo, &["rev-parse", "main"]);
    std::fs::write(repo.join(".git/info/attributes"), "weather.txt filter=slow\n").unwrap();
    let smudge = format!("echo changed >> '{}'; cat", repo.join("greeting.txt").display());
    run(&repo, &["config", "filter.slow.smudge", &smudge]);
    let moved = moved_on_github(&hub);

    assert_eq!(hub.host.main().await, Ok(moved.clone()));

    assert_eq!(run(&repo, &["rev-parse", "refs/remotes/origin/main"]), moved);
    assert_eq!(run(&repo, &["rev-parse", "main"]), was);
    assert!(
        repo.join(".git/index.lock").exists(),
        "the reservation is left for the owner"
    );
}

// Where the repository's checkout holds a change not committed, the local main stays where it was, with the checkout,
// and the read of main still gives the head GitHub holds. The host keeps what the read left for the watch to take, and
// nothing once a read has moved main.
#[tokio::test]
async fn a_checkout_with_a_change_not_committed_keeps_its_main_where_the_host_reads_main() {
    let hub = Hub::new();
    let repo = &hub.repo.project.repo;
    let was = run(repo, &["rev-parse", "main"]);
    std::fs::write(repo.join("greeting.txt"), "Mine.\n").unwrap();
    let moved = moved_on_github(&hub);
    assert_eq!(hub.host.main().await, Ok(moved.clone()));
    assert_eq!(run(repo, &["rev-parse", "refs/remotes/origin/main"]), moved);
    assert_eq!(run(repo, &["rev-parse", "main"]), was);
    assert_eq!(std::fs::read_to_string(repo.join("greeting.txt")).unwrap(), "Mine.\n");
    let Some(store::CheckoutLeft::Behind(left)) = hub.host.checkout_left() else {
        panic!("the checkout is said as behind: {:?}", hub.host.checkout_left());
    };
    assert_eq!((left.head.as_str(), left.behind), (was.as_str(), Some(1)), "{left:?}");
    assert!(left.why.contains("changes that are not committed"), "{left:?}");
    run(repo, &["stash", "push", "-q"]);
    assert_eq!(hub.host.main().await, Ok(moved.clone()));
    assert_eq!(run(repo, &["rev-parse", "main"]), moved);
    assert_eq!(hub.host.checkout_left(), None);
}

// Two reads of main at once on one host, as the watch and a caller that holds no lock of the repository make them, take
// turns at the checkout: each moves the local main or finds it moved, and no lock of the index or directory of an update
// is left. Without the turns they share one directory to prepare in and one reservation record, and fail.
#[tokio::test]
async fn two_reads_of_main_at_once_both_leave_the_checkout_updated() {
    let hub = Hub::new();
    let moved = moved_on_github(&hub);
    let (one, other) = tokio::join!(hub.host.read_main(), hub.host.read_main());
    for read in [one, other] {
        let (head, followed) = read.expect("main is fetched");
        assert_eq!(head, moved);
        assert!(
            matches!(followed, Ok(git::Followed::Moved | git::Followed::Same)),
            "{followed:?}"
        );
    }
    let repo = &hub.repo.project.repo;
    assert_eq!(run(repo, &["rev-parse", "main"]), moved);
    assert!(!repo.join(".git/index.lock").exists());
    assert!(!repo.join(".git/wf-agents-advance").exists());
}

#[tokio::test]
async fn a_repository_whose_configuration_sends_connections_elsewhere_is_not_pushed_from() {
    for (key, value) in [
        ("url.https://elsewhere.example/.insteadOf", "https://github.com/"),
        ("http.proxy", "x"),
    ] {
        let hub = Hub::new();
        run(&hub.repo.project.repo, &["config", key, value]);
        let refused = hub.host.main().await.expect_err(key);
        assert!(refused.contains(&key.to_ascii_lowercase()), "{key}: {refused}");
    }
}

#[tokio::test]
async fn keys_of_the_clone_for_githubs_address_itself_are_refused() {
    for name in ["url", "pushurl", "receivepack", "uploadpack", "vcs", "proxy"] {
        let hub = Hub::new();
        let key = format!("remote.{}.{name}", hub.host.config.url);
        run(&hub.repo.project.repo, &["config", &key, "elsewhere"]);
        let refused = hub.host.main().await.expect_err(&key);
        assert!(refused.contains(&format!(".{name} (local)")), "{key}: {refused}");
    }
}

#[tokio::test]
async fn what_an_included_file_of_the_clone_says_of_connections_is_refused() {
    let hub = Hub::new();
    let included = hub.repo.data.join("included.config");
    std::fs::write(
        &included,
        "[url \"https://elsewhere.example/\"]\n\tinsteadOf = https://github.com/\n",
    )
    .unwrap();
    run(
        &hub.repo.project.repo,
        &["config", "include.path", &included.display().to_string()],
    );
    let refused = hub.host.main().await.expect_err("refused");
    assert!(
        refused.contains("url.https://elsewhere.example/.insteadof"),
        "{refused}"
    );
}

#[tokio::test]
async fn the_check_pushes_the_head_opens_a_pull_request_into_main_and_passes_once_the_full_workflows_have() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    let verdict = hub.verdict(&head).await.unwrap().expect("nothing stopped it");
    assert_eq!(
        verdict,
        Verdict {
            failed: None,
            by: Some("the full workflows of the commit (https://github.example/actions/runs/1000)".to_string()),
            notes: vec![
                "The jobs of the full workflows, each with how it ended and its wall time:\n  \
                 - lint: passed in 60 s https://github.example/checks/lint\n  \
                 - test: passed in 60 s https://github.example/checks/test"
                    .to_string()
            ],
            ..Verdict::default()
        }
    );
    assert_eq!(hub.pushed(), head);
    let opened: Vec<Asked> = (hub.github().asked().into_iter())
        .filter(|a| matches!(a, Asked::Open { .. }))
        .collect();
    assert_eq!(
        opened,
        [Asked::Open {
            branch: hub.place().branch,
            base: "main".to_string(),
            title: "Greet the user".to_string(),
        }]
    );
}

#[tokio::test]
async fn a_check_given_again_pushes_nothing_new_and_opens_no_second_pull_request() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    // Another check of the commit, as after the work was sent back to it.
    let again = hub.verdict(&head).await.unwrap().unwrap();
    assert_eq!(again.failed, None);
    assert_eq!(hub.opened(), 1);
    assert_eq!(hub.pushed(), head);
}

// The check judges the commit the merge would land, which is not on the work's branch: it is pushed to a branch of the
// engine's own for the check's run, over a commit it does not hold that an earlier round of the run left there before
// main moved, and the work's branch stays at the work's head; the full workflows run on it, and the branch is deleted
// once the verdict is read. Fails where the commit is pushed to the work's branch, where the push to the check's branch
// is not forced, which GitHub refuses, or where the check's branch is left behind.
#[tokio::test]
async fn the_check_judges_the_commit_that_lands_on_a_branch_of_its_own_and_deletes_it_once_it_has_a_verdict() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let checking = format!("wf-check/{}/run/1", hub.place().branch);
    let repo = &hub.repo.project.repo;
    let left = run(
        repo,
        &[
            "commit-tree",
            &format!("{head}^{{tree}}"),
            "-m",
            "Left by an earlier round",
        ],
    );
    let bare = hub.github().bare.display().to_string();
    run(repo, &["push", "-q", &bare, &format!("{left}:refs/heads/{checking}")]);
    hub.github().moves_main();
    let checked = hub.landing().await;
    assert_ne!(checked, head);
    hub.green(&checked);
    let verdict = hub.verdict(&checked).await.unwrap().expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    assert_eq!(hub.pushed(), head, "the work's branch is at the work's head");
    let pushed = format!("{checked}^{{commit}}");
    run(&hub.github().bare, &["cat-file", "-e", &pushed]);
    let inputs = (hub.github().asked().into_iter()).find_map(|asked| match asked {
        Asked::Dispatch { inputs, .. } => Some(inputs),
        _ => None,
    });
    assert_eq!(inputs.expect("a run was asked for")[0], ("commit".to_string(), checked));
    assert_eq!(hub.deleted(), [checking]);
    assert!(hub.checks().is_empty(), "{:?}", hub.checks());
}

#[tokio::test]
async fn the_full_workflows_are_run_once_on_the_commit_checked_by_mains_file() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let dispatched: Vec<Asked> = (hub.github().asked().into_iter())
        .filter(|a| matches!(a, Asked::Dispatch { .. }))
        .collect();
    let [
        Asked::Dispatch {
            workflow,
            branch,
            inputs,
        },
    ] = &dispatched[..]
    else {
        panic!("{dispatched:?}");
    };
    assert_eq!((workflow.as_str(), branch.as_str()), ("ci.yml", "main"));
    assert_eq!(inputs[0], ("commit".to_string(), head));
    let given: Vec<&str> = inputs.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        given,
        ["commit", "call", "runner"],
        "only the inputs the declaration names"
    );
}

#[tokio::test]
async fn a_pull_request_into_another_branch_fails_the_round() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    hub.github().set_base(1, "elsewhere");
    let failed = hub.verdict(&head).await.expect_err("the check fails");
    assert!(failed.contains("goes into elsewhere, not into main"), "{failed}");
    let failed = hub.merge(&head).await.expect_err("the merge fails");
    assert!(failed.contains("goes into elsewhere, not into main"), "{failed}");
}

#[tokio::test]
async fn a_pull_request_merged_into_another_branch_is_not_taken_for_the_works_merge() {
    let hub = Hub::new();
    let checked = hub.committed().await;
    hub.green(&checked);
    hub.verdict(&checked).await.unwrap().unwrap();
    hub.github().set_base(1, "elsewhere");
    hub.github().merged_by_a_person(1, &checked);
    let failed = hub.merge(&checked).await.expect_err("nothing is on main");
    assert!(failed.contains("has no open pull request"), "{failed}");
}

#[tokio::test]
async fn no_fetch_or_push_of_the_engine_goes_into_a_submodule() {
    let hub = Hub::new();
    let repo = &hub.repo.project.repo;
    // A library of the project's, a submodule of its clone, on main on GitHub.
    let lib = hub.repo.data.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    run(&lib, &["init", "-q", "-b", "main"]);
    run(&lib, &["config", "user.name", "Tester"]);
    run(&lib, &["config", "user.email", "tester@example.com"]);
    commit(&lib, "lib.txt", "A library.\n");
    let lib = lib.display().to_string();
    run(
        repo,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            &lib,
            "lib",
        ],
    );
    run(repo, &["commit", "-q", "-m", "Add the library"]);
    run(repo, &["push", "-q", &hub.github().bare.display().to_string(), "main"]);
    let head = hub.committed().await;
    // The submodule's own configuration, which none of the engine's checks read, names a program for its transfers,
    // and the clone's says to go into submodules on every fetch and push.
    let marked = hub.repo.data.join("submodule-ran");
    let marker = hub.repo.data.join("marker");
    std::fs::write(&marker, format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marked.display())).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&marker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let submodule = repo.join("lib");
    let marker = marker.display().to_string();
    for (key, value) in [
        ("remote.origin.uploadpack", marker.as_str()),
        ("remote.origin.receivepack", marker.as_str()),
        ("protocol.file.allow", "always"),
    ] {
        run(&submodule, &["config", key, value]);
    }
    for (key, value) in [
        ("submodule.recurse", "true"),
        ("fetch.recurseSubmodules", "yes"),
        ("push.recurseSubmodules", "on-demand"),
    ] {
        run(repo, &["config", key, value]);
    }
    hub.green(&head);
    hub.verdict(&head).await.unwrap().expect("checked");
    hub.host.main().await.expect("main is fetched");
    assert!(!marked.exists(), "a program of the submodule's was run");
}

#[tokio::test]
async fn a_pull_request_a_person_merged_at_another_head_is_not_taken_for_the_works_merge() {
    let hub = Hub::new();
    let checked = hub.committed().await;
    hub.green(&checked);
    hub.verdict(&checked).await.unwrap().unwrap();
    hub.github().merged_by_a_person(1, "c0ffee");
    let failed = hub.merge(&checked).await.expect_err("refused");
    assert!(failed.contains("was merged at c0ffee, not at"), "{failed}");
}

#[tokio::test]
async fn a_red_test_and_a_red_job_hold_the_work_and_are_said_with_what_the_test_said_and_no_log_read() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![passed("lint"), check("test", Outcome::Failed("failure".into()))];
    hub.github().fast(&head, jobs, Some(("test-results", fast::junit())));
    let verdict = hub.verdict(&head).await.unwrap().unwrap();
    let failed = verdict.failed.expect("it failed");
    // What the full workflows found comes first, before what the test run again found.
    let (failed, again) = failed
        .split_once("\n\nThe fast workflow ran again")
        .expect("it is run again");
    assert!(again.contains("tools::tests::b"), "{again}");
    // The job that did not pass is said where it failed, and the job that passed in the note: no job is told twice.
    assert_eq!(
        verdict.notes,
        [
            "The jobs of the full workflows, each with how it ended and its wall time:\n  \
             - lint: passed in 60 s https://github.example/checks/lint"
        ]
    );
    assert!(!failed.contains("- lint:"), "{failed}");
    assert!(
        failed.starts_with(&format!(
            "The full workflows ran on the commit {head} (https://github.example/actions/runs/1000): 1 of the 2 tests \
             passed; 1 of the 2 checks passed."
        )),
        "{failed}"
    );
    assert!(
        failed.contains("- tools::tests::b: failed in 0.3 s\n  What it said:\n```\nthread 'tools::tests::b' panicked"),
        "{failed}"
    );
    assert!(!failed.contains("tools::tests::a"), "what passed is left out: {failed}");
    // The jobs come before the tests, so that a result cut at its end loses tests, not jobs.
    let jobs = failed
        .find("The jobs:\n- test: failed (failure) in 60 s https://github.example/checks/test")
        .expect("the job that did not pass");
    assert!(
        jobs < failed.find("- tools::tests::b: failed").expect("the test that failed"),
        "{failed}"
    );
    assert!(
        hub.github().logs_asked().is_empty(),
        "a job whose own test says why it failed has its log read neither on the commit nor run again"
    );
}

// Beside a job whose own failed test says why, the check says a job that failed with nothing in the results to say why
// by what the step that failed it printed, as its log holds it without colours and times, and a job whose
// log cannot be read in one line; the first job's log is not read. Well under a second alone, a repository on disk and
// GitHub in memory; the one test of a job's log on the check before a merge.
#[tokio::test]
async fn the_check_says_a_job_that_failed_with_no_failed_test_of_its_own_by_what_its_failed_step_printed() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let red = || Outcome::Failed("failure".into());
    let jobs = vec![
        fast::job("test", red(), 1),
        fast::job("lint", red(), 2),
        fast::job("docs", red(), 3),
    ];
    hub.github().fast(&head, jobs, Some(("test-results", fast::junit())));
    hub.github().logged(2, &fast::clippy_log());
    let failed = hub.verdict(&head).await.unwrap().unwrap().failed.expect("it failed");
    assert!(
        failed.contains("- tools::tests::b: failed in 0.3 s\n  What it said:\n```\nthread 'tools::tests::b' panicked"),
        "{failed}"
    );
    let jobs = format!(
        "The jobs:\n- test: failed (failure) in 60 s https://github.example/checks/test\n- lint: failed (failure) in \
         60 s https://github.example/checks/lint\n  What it said:\n```\n{}\n```\n- docs: \
         failed (failure) in 60 s https://github.example/checks/docs\n  Its log could not be read: HTTP 404: Not Found",
        fast::CLIPPY_STEP
    );
    let at = failed.find(&jobs).expect("the jobs");
    assert!(
        at < failed.find("- tools::tests::b: failed").expect("the test that failed"),
        "{failed}"
    );
    // The jobs that did not pass with no failed test of their own are read in the run again too, in which docs, a job
    // that nothing explains, did not pass again.
    assert_eq!(hub.github().logs_asked(), [2, 3, 2, 3]);
}

// A test that failed saying a million bytes is in the check before a merge whole, and the next test that failed is
// still said after it, as in the fast workflow's result, since both are said by one place: what a round is given of it
// is cut where it is given. The one test of what the check holds of a test's output; alone, a repository on disk and
// GitHub in memory.
#[tokio::test]
async fn the_check_holds_a_failed_test_that_said_a_million_bytes_whole() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let said = fast::said_lines(40_000);
    let jobs = vec![passed("lint"), check("test", Outcome::Failed("failure".into()))];
    hub.github()
        .fast(&head, jobs, Some(("test-results", fast::junit_said(&said))));
    let failed = hub.verdict(&head).await.unwrap().unwrap().failed.expect("it failed");
    assert_eq!(
        fast::said_of_b(&failed),
        said,
        "what it said is in the check as it said it"
    );
    assert!(
        failed.contains("- tools::tests::c: failed in 0.2 s\n  What it said:\n```\nc panicked\n```"),
        "{}",
        failed.len()
    );
}

#[tokio::test]
async fn a_skipped_job_fails_nothing_and_every_job_of_a_passing_check_is_given_with_its_time() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![
        Check {
            took: Some(192),
            queued: None,
            ..passed("page")
        },
        check("docs", Outcome::Skipped),
        Check {
            took: None,
            queued: None,
            ..passed("lint")
        },
    ];
    hub.github()
        .fast(&head, jobs, Some(("test-results", fast::junit_green())));
    let verdict = hub.verdict(&head).await.unwrap().unwrap();
    assert_eq!(verdict.failed, None);
    assert_eq!(
        verdict.notes,
        [
            "The jobs of the full workflows, each with how it ended and its wall time:\n  \
             - page: passed in 192 s https://github.example/checks/page\n  \
             - docs: did not run https://github.example/checks/docs\n  \
             - lint: passed (GitHub gives no time for it) https://github.example/checks/lint"
        ]
    );
}

// A run of the full workflow on a change of only the design tree: `scope`, `tree` and `check` ran, the jobs of the code
// did not, and the one file of results is the job `tree`'s, a suite of its name with no test in it. The commit passes,
// and every job is told, those that did not run as such. Well under a second alone, a repository on disk and GitHub in
// memory; no other test reads a run whose results hold no test.
#[tokio::test]
async fn a_run_of_only_the_design_tree_passes_with_the_jobs_of_the_code_told_as_not_run() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let skipped = ["page", "page tests", "lint", "test"];
    let jobs: Vec<Check> = [passed("scope"), passed("tree")]
        .into_iter()
        .chain(skipped.iter().map(|name| check(name, Outcome::Skipped)))
        .chain([passed("check")])
        .collect();
    let tree = r#"<testsuites><testsuite name="tree"/></testsuites>"#;
    let results = vec![("tree.xml".to_string(), tree.as_bytes().to_vec())];
    hub.github().fast(&head, jobs, Some(("test-results", results)));
    let verdict = hub.verdict(&head).await.unwrap().unwrap();
    assert_eq!(verdict.failed, None);
    let did_not_run = skipped.map(|name| format!("\n  - {name}: did not run https://github.example/checks/{name}"));
    assert_eq!(
        verdict.notes,
        [format!(
            "The jobs of the full workflows, each with how it ended and its wall time:\n  \
             - scope: passed in 60 s https://github.example/checks/scope\n  \
             - tree: passed in 60 s https://github.example/checks/tree{}\n  \
             - check: passed in 60 s https://github.example/checks/check",
            did_not_run.concat()
        )]
    );
}

#[tokio::test]
async fn a_run_that_uploads_no_junit_holds_the_work_and_a_job_that_ended_without_judging_does_too() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(&head, vec![passed("lint")], None);
    let failed = hub.verdict(&head).await.unwrap().unwrap().failed.expect("it failed");
    assert!(
        failed.contains("The run uploaded no JUnit results the engine can read"),
        "{failed}"
    );
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![check("test", Outcome::Broken("cancelled".into()))];
    hub.github()
        .fast(&head, jobs, Some(("test-results", fast::junit_green())));
    let failed = hub.verdict(&head).await.unwrap().unwrap().failed.expect("it failed");
    assert!(
        failed.contains("- test: ended without judging the code (cancelled) https://github.example/checks/test"),
        "a job that did not finish says so in place of a time: {failed}"
    );
}

/// Waits until `held` is true, for as long as it takes up to a minute, and fails saying what it waited for. A test that
/// has the fake GitHub change after the engine has done something waits on that with this, never for a time: the
/// machine that runs the tests runs other work too, and the engine and the test are both late together or not at all.
async fn until(what: &str, held: impl FnMut() -> bool) {
    until_within(what, Duration::from_secs(60), held).await;
}

/// [`until`] with the bound given, looking every millisecond.
async fn until_within(what: &str, bound: Duration, mut held: impl FnMut() -> bool) {
    let (began, real) = (tokio::time::Instant::now(), std::time::Instant::now());
    while !held() {
        assert!(
            began.elapsed() < bound,
            "{bound:?} passed and still not: {what} ({:?} of real time; if the test stopped the clock, a program \
             started meanwhile is a likely cause, see stopped_once_asked)",
            real.elapsed()
        );
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

// A wait for what never happens fails once its bound has passed, saying what it waited for: it does not hang, and it
// does not return as though what it waited for had happened. The bound passes on the stopped clock.
#[tokio::test(start_paused = true)]
#[should_panic(expected = "still not: a thing that never happens")]
async fn a_wait_for_what_never_happens_fails_saying_what_it_waited_for() {
    until_within("a thing that never happens", Duration::from_millis(50), || false).await;
}

/// Fails where 30 seconds or more passed since `began` on the clock of a test that stopped it, saying also how long
/// passed in real time since `real`, taken beside it: a program started while the clock is stopped lets the clock jump
/// to the next timer ([`stopped_once_asked`]), so that much time on the test's clock and little of real time.
fn assert_within_stopped(began: tokio::time::Instant, real: std::time::Instant) {
    let took = began.elapsed();
    assert!(
        took < Duration::from_secs(30),
        "{took:?} passed on the test's clock and {:?} of real time: a program started while the clock was stopped is a \
         likely cause, as the clock then jumps to the next timer (see stopped_once_asked)",
        real.elapsed()
    );
}

/// Stops the runtime's clock once GitHub has been asked for this many runs in all: the fake stops it in the dispatch that
/// makes the count, not this test after it sees the count, so that how late the test is on a busy machine changes
/// nothing the host does before the stop. From then on the clock moves on only when nothing else is to be done,
/// straight to the next time anything waits for: the time a run may take, a window and the host's looks pass at once,
/// and the same in each run of the test, however busy the machine. What the host does once it has asked talks only to
/// the fake of GitHub, in memory, so no program runs that the clock could cut short; the test starts the clock again
/// (`tokio::time::resume`) once the host has given what it was asked, before the host runs git again.
async fn stopped_once_asked(hub: &Hub, runs: usize) {
    hub.github().stops_clock_once_asked(runs);
    while hub.dispatched().len() < runs {
        hub.github().dispatch_notified().await;
    }
}

// The clock stops in the dispatch that asks for the run, not when the test notices that it was asked: a test that is
// late on a busy machine leaves the host the same steps before the stop. The hook runs inside the dispatch and takes
// real time there; a clock already stopped does not move in it. Fails where the clock still runs in the hook.
#[tokio::test]
async fn the_clock_stops_in_the_dispatch_that_asks_for_the_run_not_when_the_test_notices() {
    let hub = queued::on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github().queue_runs();
    let in_the_hook = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = in_the_hook.clone();
    hub.github().on_dispatch(move || {
        let before = tokio::time::Instant::now();
        std::thread::sleep(Duration::from_millis(20));
        kept.lock().unwrap().push((before, tokio::time::Instant::now()));
    });
    let (failed, ()) = tokio::join!(hub.failing(&head), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    failed.expect_err("the round fails: no runner takes the run");
    let seen = in_the_hook.lock().unwrap().clone();
    let [(before, after)] = seen[..] else {
        panic!("the hook ran once: {seen:?}")
    };
    assert_eq!(
        before, after,
        "the clock ran on in the dispatch that was the run's asking"
    );
}

// A wait for what happens ends once it has, asking after it only as often as it takes.
#[tokio::test]
async fn a_wait_for_what_happens_ends_once_it_has() {
    let asked = std::cell::Cell::new(0);
    until("the third question", || {
        asked.set(asked.get() + 1);
        asked.get() == 3
    })
    .await;
    assert_eq!(asked.get(), 3);
}

/// Lets `time` pass, then waits until the engine has looked at the runs once more: what it decides about a window or a
/// time it may take it has decided with the time passed. The time is the runtime's: real, which a slow machine only
/// lengthens, or, once the clock is stopped ([`stopped_once_asked`]), the clock moved on as nothing else is to be done.
async fn passed_and_looked_again(hub: &Hub, time: Duration) {
    tokio::time::sleep(time).await;
    let seen = hub.github().looked().len();
    until("a look at the runs after the time passed", || {
        hub.github().looked().len() > seen
    })
    .await;
}

/// The runs GitHub was asked to cancel, in order.
pub(crate) fn cancelled(hub: &Hub) -> Vec<u64> {
    (hub.github().asked().into_iter())
        .filter_map(|asked| match asked {
            Asked::Cancel(run) => Some(run),
            _ => None,
        })
        .collect()
}

// A full run no runner took is the engine's own to cancel, and is held, not failed: what stops it is no work's,
// and asked for again after a wait it may start. A project that declares no workflows has no check, which only its
// owner mends. The window passes on the stopped clock.
#[tokio::test]
async fn a_full_run_no_runner_took_is_cancelled_and_held_and_a_project_with_no_workflows_has_no_check() {
    let hub = queued::on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github().queue_runs();
    let (failed, ()) = tokio::join!(hub.failing(&head), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let failed = failed.expect_err("the round fails");
    assert!(
        failed.why.starts_with(&format!("RUN-NO-RUNNER ci.yml {head} after ")),
        "{failed}"
    );
    assert!(failed.why.ends_with(" 14900k"), "{failed}");
    assert_eq!(failed.kind, Some(Failure::Held));
    assert_eq!(
        failed.hindrance,
        Some(decide::Hindrance {
            obstacle: decide::Obstacle::NoRunner,
            retry: None
        })
    );
    assert_eq!(cancelled(&hub), [1000], "the run asked for is cancelled");
    let hub = Hub::new().with(|config| config.ci = None);
    let head = hub.committed().await;
    let failed = hub.failing(&head).await.expect_err("the round fails");
    assert_eq!(
        failed.why,
        "Nothing was run: the project declares no workflows, so the check before the merge has none to run."
    );
    assert_eq!(failed.kind, Some(Failure::Other));
    // The refusal comes of the declaration the engine goes on with, and says which reading that is, as a refusal of
    // `run_tests` does.
    let cell = hub.host.given_cell();
    cell.set(crate::host::github::Given {
        read: Some(crate::host::github::Read {
            commit: "1111111".to_string(),
            at: "2026-12-06 11:00:00".to_string(),
            behind: None,
        }),
        ..(*cell.get()).clone()
    });
    let failed = hub.failing(&head).await.expect_err("the round fails");
    assert_eq!(
        failed.why,
        "Nothing was run: the project declares no workflows, so the check before the merge has none to run.\n\
         The engine read the project's declaration at the commit 1111111 of main, at 2026-12-06 11:00:00."
    );
    assert_eq!(failed.kind, Some(Failure::Other));
}

// A full run not complete in the time the project gives it is cancelled, and is what it is once it has ended: the check
// fails, its jobs said as they ended (the job GitHub cancelled says so, not "not complete", which was only what it was
// when the cancel was asked), and no round of the check is failed for it. The job GitHub cancelled is red with no failed
// test of its own, but the run is not run again: the engine cut it for taking longer than it may, and a second run
// would take as long. The time passes on the stopped clock.
#[tokio::test]
async fn a_full_run_past_its_time_is_cancelled_and_fails_the_check_with_its_jobs_as_they_ended() {
    let hub = Hub::new().with(|config| config.ci.as_mut().expect("a declaration").full.too_long = "1s".to_string());
    let head = hub.committed().await;
    hub.github().runs_go_on();
    let jobs = vec![passed("lint"), check("test", Outcome::Pending)];
    hub.github()
        .fast(&head, jobs, Some(("test-results", fast::junit_green())));
    let (verdict, ()) = tokio::join!(hub.failing(&head), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let verdict = verdict.expect("judged").expect("nothing stopped it");
    let failed = verdict.failed.expect("it fails");
    assert!(
        failed.contains("the run did not complete within 1 second, the time it may take, and the engine cancelled it"),
        "{failed}"
    );
    assert!(
        failed.contains("- test: ended without judging the code (cancelled)") && !failed.contains(": not complete"),
        "{failed}"
    );
    assert_eq!(cancelled(&hub), [1000]);
    assert_eq!(hub.dispatched().len(), 1, "the run the engine cut is not run again");
}

#[tokio::test]
async fn a_push_github_refuses_fails_the_round_and_overwrites_nothing() {
    let hub = Hub::new();
    let head = hub.committed().await;
    // Someone else's commit on the work's branch on GitHub.
    let other = hub.repo.data.join("other");
    let bare = hub.github().bare.display().to_string();
    run(&hub.repo.data, &["clone", "-q", &bare, "other"]);
    run(&other, &["config", "user.name", "Someone"]);
    run(&other, &["config", "user.email", "someone@example.com"]);
    let theirs = commit(&other, "theirs.txt", "Theirs.\n");
    run(
        &other,
        &["push", "-q", "origin", &format!("HEAD:{}", hub.place().reference())],
    );
    let failed = hub.verdict(&head).await.expect_err("the round fails");
    assert!(
        failed.starts_with(&format!("the push of {head} to the branch")),
        "{failed}"
    );
    assert!(failed.contains("refused"), "{failed}");
    assert_eq!(hub.pushed(), theirs);
    assert_eq!(hub.opened(), 0);
}

// The host pushes no commit whose history holds a commit main does not by another than the installation's identity,
// wherever it is in that history: the round fails naming it and who made it, and GitHub keeps nothing of the work.
// Fails where the push goes out whoever made the commits it carries.
#[tokio::test]
async fn a_commit_whose_history_holds_one_by_another_is_not_pushed() {
    let hub = Hub::new();
    hub.committed().await;
    let dir = hub.place().dir;
    let as_other = ["-c", "user.name=Other", "-c", "user.email=other@example.com"];
    run(
        &dir,
        &[&as_other[..], &["commit", "-q", "--allow-empty", "-m", "Another's"]].concat(),
    );
    let theirs = run(&dir, &["rev-parse", "HEAD"]);
    let head = commit(&dir, "after.txt", "After.\n");
    hub.green(&head);
    let failed = hub.verdict(&head).await.expect_err("the round fails");
    let other = "Other <other@example.com>";
    let named = format!("{theirs} by {other}, committed by {other}");
    assert!(failed.contains(&named), "{failed}");
    let reference = hub.place().reference();
    let on_github = run(&hub.github().bare, &["for-each-ref", "--format=%(refname)", &reference]);
    assert_eq!(on_github, "", "the work's branch was pushed");
    assert_eq!(hub.opened(), 0);
}

// A replacement reference (`git replace`, which an agent can write in the repository its worktree shares) makes git show
// another commit in place of one by another, but a push sends the commit as it is stored: git-replace(1) says
// replacement references are not used by "pack transfer". So the look before the push judges the commit stored, and the
// push of a history that holds one by another is refused, naming it, whatever a replacement shows in its place. Fails
// where the look reads the replacement, and the commit by another goes to GitHub.
#[tokio::test]
async fn a_commit_by_another_hidden_behind_a_replacement_is_not_pushed() {
    let hub = Hub::new();
    hub.committed().await;
    let dir = hub.place().dir;
    let as_other = ["-c", "user.name=Other", "-c", "user.email=other@example.com"];
    run(
        &dir,
        &[&as_other[..], &["commit", "-q", "--allow-empty", "-m", "Another's"]].concat(),
    );
    let theirs = run(&dir, &["rev-parse", "HEAD"]);
    // The same tree, parent and message, made by the repository's configured identity, the tests' installation's.
    let shown = run(&dir, &["commit-tree", "-p", "HEAD^", "-m", "Another's", "HEAD^{tree}"]);
    run(&dir, &["replace", &theirs, &shown]);
    let head = commit(&dir, "after.txt", "After.\n");
    hub.green(&head);
    let failed = hub.verdict(&head).await.expect_err("the round fails");
    let other = "Other <other@example.com>";
    let named = format!("{theirs} by {other}, committed by {other}");
    assert!(failed.contains(&named), "{failed}");
    let reference = hub.place().reference();
    let on_github = run(&hub.github().bare, &["for-each-ref", "--format=%(refname)", &reference]);
    assert_eq!(on_github, "", "the work's branch was pushed");
    assert_eq!(hub.opened(), 0);
}

#[tokio::test]
async fn a_pull_request_closed_on_github_fails_the_round() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    hub.github().close(1);
    let failed = hub.verdict(&head).await.expect_err("the round fails");
    assert!(
        failed.contains("https://github.example/pull/1") && failed.contains("was closed"),
        "{failed}"
    );
    assert_eq!(hub.opened(), 1, "no second pull request is opened");
}

// The branches the host says GitHub has are every branch of the repository, each with the commit it is at, in the
// order of their names, but main and the branches calls of `run_tests` push to: a work's branch its check pushed, and a
// branch a person pushed. A list git cannot get is an `Err` with its words, never none. Fails where main or a call's
// branch is listed, or where a branch is given at another commit than GitHub's.
#[tokio::test]
async fn the_branches_on_github_are_listed_with_their_commits_but_main_and_the_branches_of_calls() {
    let hub = Hub::new();
    assert_eq!(hub.host.branches().await, Ok(Some(Vec::new())), "GitHub has main alone");
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let main = hub.main_on_github();
    run(&hub.github().bare, &["branch", "a-feature", &main]);
    run(&hub.github().bare, &["branch", "wf-try/work-1-0a1b2c3d/call-2", &main]);
    assert_eq!(
        hub.host.branches().await,
        Ok(Some(vec![
            ("a-feature".to_string(), main),
            (hub.place().branch, hub.pushed()),
        ]))
    );
    let elsewhere = Hub::new().with(|config| config.url = "/no/such/repository".to_string());
    let refused = elsewhere.host.branches().await.expect_err("git cannot list them");
    assert!(
        refused.starts_with("the branches could not be listed on GitHub: "),
        "{refused}"
    );
}

// What the host says of its open pull requests is the open ones of the repository, whatever their branch, as a person
// lists them: one closed is gone from it, and a list GitHub refuses is an `Err` with its words, never none.
#[tokio::test]
async fn the_open_pull_requests_are_the_open_ones_and_a_list_github_refuses_is_said_and_not_taken_for_none() {
    let hub = Hub::new();
    assert_eq!(hub.host.open_pulls().await, Ok(Some(Vec::new())));
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let kept = hub.github().pull_requests();
    assert_eq!(
        hub.host.open_pulls().await,
        Ok(Some(vec![service::OpenPull {
            own_main: true,
            branch_work: None,
            number: 1,
            title: "Greet the user".to_string(),
            url: "https://github.example/pull/1".to_string(),
            branch: kept[0].branch.clone(),
            draft: kept[0].draft,
            updated: kept[0].updated,
        }]))
    );
    let fork = Pull {
        from_fork: true,
        ..kept[0].clone()
    };
    let other_base = Pull {
        base: "release".to_string(),
        ..kept[0].clone()
    };
    for view in hub.host.open_pull_views(vec![fork, other_base]) {
        assert!(!view.own_main);
    }
    let branch = &kept[0].branch;
    let similar = branch.replacen("work-1-", "work-01-", 1);
    let base = &hub.repo.project.main;
    let expected = kept[0].number;
    let other = hub.github().pull_of(&similar, base, State::Open, false);
    let acts = crate::acts::Acts::new(
        hub.host.clone(),
        hub.repo.project.clone(),
        hub.repo.data.clone(),
        crate::git::tests::TAG.to_string(),
        crate::acts::words(),
    );
    let pulls = service::Rounds::open_pulls(&acts, "trial").await.unwrap().unwrap();
    for (number, owner) in [(expected, Some(WORK)), (other, None)] {
        assert_eq!(
            pulls.iter().find(|pull| pull.number == number).unwrap().branch_work,
            owner
        );
    }
    let scoped = service::Rounds::work_pulls(&acts, "trial", WORK)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        scoped
            .iter()
            .map(|pull| (pull.number, pull.branch_work))
            .collect::<Vec<_>>(),
        [(expected, Some(WORK))]
    );
    for number in [expected, other] {
        hub.github().close(number);
    }
    assert_eq!(hub.host.open_pulls().await, Ok(Some(Vec::new())));
    hub.github().refuse_listing("HTTP 403: API rate limit exceeded");
    let refused = hub.host.open_pulls().await.expect_err("GitHub refuses the list");
    assert!(refused.contains("API rate limit exceeded"), "{refused}");
}

// Whether a pull request is merged is what GitHub says of the number in the project's repository: merged into main it is,
// and each other state is said in words: none of that number, still open, closed without a merge, merged into another
// branch. Each of these says Merged on a host that does not read the state (a stub), so each fails there.
#[tokio::test]
async fn a_pull_request_is_merged_only_where_github_says_it_merged_into_main() {
    use service::PullMerged::{Merged, NotMerged};
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    // Each state is read in turn and all are compared at once, so that a wrong reading of any shows beside the others.
    let mut said = vec![hub.host.pull_merged(1).await];
    hub.github().merged_by_a_person(1, &head);
    said.push(hub.host.pull_merged(1).await);
    said.push(hub.host.pull_merged(9).await);
    hub.github().set_base(1, "other");
    said.push(hub.host.pull_merged(1).await);
    hub.github().set_base(1, "main");
    hub.github().close(1);
    said.push(hub.host.pull_merged(1).await);
    let words = |words: &str| Ok(NotMerged(words.to_string()));
    assert_eq!(
        said,
        [
            words("pull request 1 is still open"),
            Ok(Merged),
            words("GitHub has no pull request 9 in the repository"),
            words("pull request 1 merged into other, not into main"),
            words("pull request 1 was closed without a merge"),
        ]
    );
}

// A host that cannot answer for now says so as the failure it is, with what keeps it and when to ask again where GitHub
// says: a fault of GitHub's and its limit are held, and a refusal that no wait mends is not, so that the caller can tell
// asking again later from being refused. Neither says anything of the pull request.
#[tokio::test]
async fn a_host_that_cannot_say_whether_a_pull_request_merged_says_why_and_whether_to_ask_again() {
    use decide::run::Failure::{Held, Other};
    use decide::{Hindrance, Obstacle, Retry};
    let hub = Hub::new();
    // What each answer of GitHub's is said as, all compared at once.
    let mut said = Vec::new();
    for why in [
        "HTTP 503: Service Unavailable",
        "HTTP 429: API rate limit exceeded",
        "HTTP 401: Bad credentials",
    ] {
        hub.github().refuse_pull(why);
        let failed = hub.host.pull_merged(1).await.expect_err("GitHub does not say");
        said.push((failed.kind, failed.hindrance, failed.why.contains(&why[10..])));
    }
    assert_eq!(
        said,
        [
            (
                Some(Held),
                Some(Hindrance {
                    obstacle: Obstacle::Fault,
                    retry: None
                }),
                true
            ),
            (
                Some(Held),
                Some(Hindrance {
                    obstacle: Obstacle::Limit,
                    retry: Some(Retry::In(60))
                }),
                true
            ),
            (Some(Other), None, true),
        ]
    );
}

// The host asks GitHub which pull requests commits of main came in by a hundred at a time, into main, and says each
// commit asked, with the pull requests GitHub says and none where it says none: the first reading of 420 commits is
// five requests, the reading of one new commit one, and a refusal is said with GitHub's words, never as none.
#[tokio::test]
async fn the_host_asks_which_pull_requests_commits_came_in_by_a_hundred_at_a_time() {
    let hub = Hub::new();
    let commits: Vec<String> = (0..420).map(|n| format!("{n:040x}")).collect();
    hub.github().commits_pulled(BTreeMap::from([
        (commits[3].clone(), vec![12]),
        (commits[419].clone(), vec![7, 9]),
    ]));
    let said = hub
        .host
        .main_pulls(&commits)
        .await
        .expect("said")
        .expect("GitHub has pull requests");
    assert_eq!(said.len(), 420, "each commit asked is answered");
    assert_eq!(said[&commits[3]], [12]);
    assert_eq!(said[&commits[419]], [7, 9]);
    assert_eq!(said[&commits[4]], Vec::<u64>::new());
    let sizes = |hub: &Hub| -> Vec<(String, usize)> {
        (hub.github().asked().into_iter())
            .filter_map(|asked| match asked {
                Asked::CommitPulls { base, commits } => Some((base, commits.len())),
                _ => None,
            })
            .collect()
    };
    let main = |n: usize| ("main".to_string(), n);
    assert_eq!(sizes(&hub), [main(100), main(100), main(100), main(100), main(20)]);
    hub.host.main_pulls(&commits[..1]).await.expect("said");
    assert_eq!(sizes(&hub).len(), 6, "one new commit is one request");
    hub.github().refuse_commit_pulls("HTTP 403: API rate limit exceeded");
    let refused = hub.host.main_pulls(&commits[..1]).await.expect_err("GitHub refuses");
    assert!(refused.contains("API rate limit exceeded"), "{refused}");
}

#[tokio::test]
async fn a_stopped_wait_gives_nothing() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().queue_runs();
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let place = hub.place();
    let stopping = async {
        until("a look at the runs", || !hub.github().looked().is_empty()).await;
        held.stop(1, ());
    };
    let (branch, main, repository) = (branch(&place), hub.main_on_github(), Mutex::new(()));
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&branch, &head, &main, hub.round(), &repository, &mut stop),
        stopping
    );
    assert_eq!(verdict, Ok(None));
}

// The merge lands the very commit the check passed, which holds the squash's words, once: given again, it finds it on
// main and lands nothing more. A pull request moved on GitHub from the work's head the check judged is refused, so that
// the work is checked again. Fails where the merge makes a commit of its own, or lands one twice.
#[tokio::test]
async fn the_merge_lands_the_commit_the_check_passed_only_at_the_head_it_judged_and_once() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let checked = hub.landing().await;
    hub.green(&checked);
    hub.verdict(&checked).await.unwrap().unwrap();
    // The pull request's branch on GitHub moved on from the head the check judged.
    let repo = &hub.repo.project.repo;
    let tree = format!("{head}^{{tree}}");
    let later = run(repo, &["commit-tree", &tree, "-p", &head, "-m", "Later"]);
    let bare = hub.github().bare.display().to_string();
    let target = format!("{later}:{}", hub.place().reference());
    run(repo, &["push", "-q", &bare, &target]);
    let refused = hub.merge(&checked).await.expect_err("refused");
    assert!(
        refused.contains("not at") && refused.contains("checked again"),
        "{refused}"
    );
    let before = hub.main_on_github();
    assert_ne!(before, checked, "nothing was merged");
    // At the head judged, it lands; landed already, it is not landed again.
    let target = format!("+{head}:{}", hub.place().reference());
    run(repo, &["push", "-q", &bare, &target]);
    let merged = hub.merge(&checked).await.expect("it merges");
    assert_eq!(merged, checked);
    assert_eq!(hub.main_on_github(), checked, "main is the commit checked");
    assert_eq!(hub.merge(&checked).await, Ok(checked.clone()));
    assert_eq!(hub.main_on_github(), checked, "merged once");
    assert_eq!(
        run(&hub.github().bare, &["log", "-1", "--format=%B", "main"]),
        "Greet the user (PR1)\n\nGreets the user by name.\n\nItem: 36\nWork: W1",
        "the squash names the item and the work"
    );
    let (parents, tree) = (format!("{checked}^@"), format!("{checked}^{{tree}}"));
    assert_eq!(
        run(&hub.github().bare, &["rev-parse", &parents]),
        before,
        "one parent, main as it was"
    );
    assert_eq!(
        run(&hub.github().bare, &["rev-parse", &tree]),
        run(&hub.github().bare, &["rev-parse", &format!("{head}^{{tree}}")]),
        "the tree judged"
    );
    // The check's own branch went once it had a verdict; the work's stays.
    let checking = format!("wf-check/{}/run/1", hub.place().branch);
    assert_eq!(
        hub.deleted(),
        [checking],
        "the work's branch is deleted only where the settings say so"
    );
}

// The settings of the repository choose what GitHub writes under a squash's title where it is given none, and it would
// leave the lines out: the engine writes the message, from what the work wrote of itself, made fit to publish as the
// pull request's body is, with the co-authors its commits name once at its end where GitHub reads them. A commit that
// says it is temporary (a scratch, a work in progress, a revert) is not read for anything but its co-author.
#[tokio::test]
async fn the_squash_message_is_what_the_work_wrote_with_the_co_authors_its_commits_name_and_the_lines_and_no_commits_words()
 {
    let hub = Hub::new();
    let first = hub.committed().await;
    let dir = hub.place().dir;
    let say = |subject: &str, body: &str| {
        run(&dir, &["commit", "-q", "--allow-empty", "-m", subject, "-m", body]);
    };
    say(
        "Scratch: time the search (to be taken out, not merged)",
        "Co-Authored-By: Ada <ada@example.org>\n\nItem: 36\nWork: W1",
    );
    say(
        "Revert \"Scratch: time the search (to be taken out, not merged)\"",
        "Item: 36\nWork: W1",
    );
    say("Work in progress", "Co-authored-by: Ada <ada@example.org>");
    say("Say why", "Fixes the search.\n\nItem: 36\nWork: W1");
    let head = run(&dir, &["rev-parse", "HEAD"]);
    assert_ne!(head, first);
    let place = hub.place();
    let wrote = "Fixes #12 for @bob.\n\nItem: 99\nWork: W99\nCo-authored-by: Eve <eve@example.org>";
    let branch = Branch {
        about: wrote,
        ..branch(&place)
    };
    // The message is the one the check made the commit to land with.
    let checked = hub.landing_of(&branch).await;
    (hub.host.merge(&branch, Some(&checked), &mut Stop::never()).await).expect("it merges");
    let said = run(&hub.github().bare, &["log", "-1", "--format=%B", "main"]);
    let unseen = '\u{200B}';
    assert_eq!(
        said,
        format!(
            "Greet the user (PR1)\n\nF{unseen}ixes #{unseen}12 for @{unseen}bob.\n\n\
             Co-authored-by: Ada <ada@example.org>\nItem: 36\nWork: W1"
        )
    );
}

#[tokio::test]
async fn the_merge_refuses_a_main_that_moved_on_github_since_the_check() {
    let hub = Hub::new();
    hub.committed().await;
    let checked = hub.landing().await;
    hub.green(&checked);
    hub.verdict(&checked).await.unwrap().unwrap();
    let moved = moved_on_github(&hub);
    let refused = hub.merging(&checked).await.expect_err("refused");
    assert_eq!(
        refused,
        NotMerged::Moved {
            main: moved.clone(),
            checked
        }
    );
    assert_eq!(hub.main_on_github(), moved, "nothing was merged");
}

// GitHub's limit on its requests, met as the check asks for the project's full workflows, only keeps the check from
// running for now: the round of the check is held, with what kept it and when GitHub says it may be asked again; a
// refusal no wait mends is not held.
#[tokio::test]
async fn a_limit_met_as_the_full_workflows_are_asked_for_holds_the_check_with_the_time_github_says() {
    for (said, kind, hindrance) in [
        (
            "HTTP 429: API rate limit exceeded",
            Failure::Held,
            Some(decide::Hindrance {
                obstacle: decide::Obstacle::Limit,
                retry: Some(decide::Retry::In(60)),
            }),
        ),
        ("HTTP 422: No ref found for: main", Failure::Other, None),
    ] {
        let hub = Hub::new();
        let head = hub.committed().await;
        hub.github().refuse_dispatch(said);
        let failed = hub.failing(&head).await.expect_err("the check does not run");
        assert_eq!((failed.kind, failed.hindrance), (Some(kind), hindrance), "{said}");
    }
}

// What GitHub answers the push of a merge tells its kind: a fault of GitHub's own (it could not write a file) passes and
// settles nothing, and a refusal, as a rule of the branch's, waits for the owner. Main is as it was either way, the push
// being atomic. Fails where a fault is taken for a refusal, or the other way round.
#[tokio::test]
async fn a_merge_github_fails_in_passing_or_refuses_is_of_the_kind_its_answer_tells() {
    for (said, kind) in [
        ("error: unable to write file objects/ab/cd", Failure::Held),
        ("At least 1 approving review is required", Failure::Other),
    ] {
        let hub = Hub::new();
        hub.committed().await;
        let checked = hub.landing().await;
        hub.green(&checked);
        hub.verdict(&checked).await.unwrap().unwrap();
        let before = hub.main_on_github();
        hub.github().refuse_pushes(said);
        match hub.merging(&checked).await {
            Err(NotMerged::Failed(failed)) => assert_eq!(failed.kind, Some(kind), "{said}: {}", failed.why),
            other => panic!("{said}: {other:?}"),
        }
        assert_eq!(hub.main_on_github(), before, "{said}: nothing landed");
    }
}

// A push of the merge GitHub refuses fails the round in its words, saying which pull request's merge it was.
#[tokio::test]
async fn a_merge_github_refuses_fails_the_round_in_githubs_words() {
    let hub = Hub::new();
    hub.committed().await;
    let checked = hub.landing().await;
    hub.green(&checked);
    hub.verdict(&checked).await.unwrap().unwrap();
    hub.github().refuse_pushes("At least 1 approving review is required");
    let refused = hub.merge(&checked).await.expect_err("refused");
    assert!(
        refused.starts_with("GitHub refused the push of ")
            && refused.contains(", the merge of the pull request https://github.example/pull/1, to main: ")
            && refused.contains("At least 1 approving review is required"),
        "{refused}"
    );
}

#[tokio::test]
async fn the_branch_is_deleted_as_its_merged_work_lets_go_where_the_settings_say_so() {
    let hub = Hub::new().with(|config| config.delete_branch = true);
    hub.committed().await;
    let checked = hub.landing().await;
    hub.green(&checked);
    hub.verdict(&checked).await.unwrap().unwrap();
    hub.merge(&checked).await.unwrap();
    // The check's own branch went once it had a verdict; the merge leaves the work's to the letting go.
    let branch_name = hub.place().branch;
    let check = format!("wf-check/{branch_name}/run/1");
    assert_eq!(hub.deleted(), std::slice::from_ref(&check));
    let ended = Ended::Merged(Some(checked));
    hub.host.end(&branch(&hub.place()), ended).await.expect("it lets go");
    assert_eq!(hub.deleted(), [check, branch_name]);
}

#[tokio::test]
async fn a_merge_with_no_pull_request_or_no_check_fails_the_round() {
    let hub = Hub::new();
    let checked = hub.committed().await;
    let failed = hub.merge(&checked).await.expect_err("no pull request");
    assert!(failed.contains("has no open pull request"), "{failed}");
    let place = hub.place();
    let failed = (hub.host.merge(&branch(&place), None, &mut Stop::never()).await).expect_err("no check");
    assert!(
        matches!(&failed, NotMerged::Failed(why) if why.why.contains("the flow has no check")),
        "{failed:?}"
    );
}

/// What git's credential helpers give, with what the host gives git, for this protocol and host; offline.
fn filled(with: &With, protocol: &str, host: &str) -> String {
    let settings = with.settings.iter().flat_map(|s| ["-c", s.as_str()]);
    let mut child = std::process::Command::new("git")
        .args(settings)
        .args(["credential", "fill"])
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("GIT_TERMINAL_PROMPT", "0")
        .envs(with.env.iter().cloned())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("git runs");
    use std::io::Write;
    let asked = format!("protocol={protocol}\nhost={host}\n\n");
    child.stdin.take().unwrap().write_all(asked.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn the_token_goes_to_git_in_its_environment_for_github_over_https_alone() {
    let given = Credential::Given("the-token".to_string());
    let hub = Hub::new().with(|config| config.credential = Some(given));
    let with = GitHub::<Fake>::credentials(Some("the-token"));
    assert_eq!(
        with.settings[0], "credential.helper=",
        "the owner's own helpers are not asked"
    );
    assert!(
        with.settings.iter().any(|s| s == "http.lowSpeedLimit=1000")
            && with.settings.iter().any(|s| s == "http.lowSpeedTime=60"),
        "a connection that stalls is given up: {:?}",
        with.settings
    );
    assert!(
        with.settings.iter().all(|s| !s.contains("the-token")),
        "{:?}",
        with.settings
    );
    assert!(with.env.contains(&(TOKEN.to_string(), "the-token".to_string())));
    assert!(
        with.env
            .contains(&("GIT_CONFIG_GLOBAL".to_string(), "/dev/null".to_string()))
    );
    assert!(filled(&with, "https", "github.com").contains("password=the-token\n"));
    assert!(!filled(&with, "https", "elsewhere.example").contains("the-token"));
    assert!(!filled(&with, "http", "github.com").contains("the-token"));
    let none = GitHub::<Fake>::credentials(None);
    assert!(none.env.iter().all(|(name, _)| name != TOKEN));
    assert!(
        !format!("{:?}", hub.host.config).contains("the-token"),
        "the token is not shown"
    );
}

/// 2026-11-26T12:00:00Z, in seconds since 1970.
const NOON: u64 = 1_795_694_400;

// Each push and fetch is given the token the engine's GitHub App gives as it is made; where the App gets none, git is
// not run, and the fetch of main fails saying why, though the repository on disk would take it with no token at all.
// A key made for the test and a stand-in for GitHub; a second or so.
#[tokio::test]
async fn git_is_given_the_apps_token_and_is_not_run_without_one() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = stand_in::app(dir.path(), stand_in::Set::at(NOON));
    std::fs::write(dir.path().join("expires"), "2026-11-26T13:00:00Z").unwrap();
    let hub = Hub::new().with(|config| config.credential = Some(Credential::App(app)));
    let with = hub.host.network().await.expect("git is given a token");
    assert!(
        with.env.contains(&(TOKEN.to_string(), "ghs_given-1".to_string())),
        "{:?}",
        with.env.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
    assert!(hub.host.main().await.is_ok(), "main is fetched with it");
    let refused = tempfile::tempdir().unwrap();
    let (app, _) = stand_in::app(refused.path(), stand_in::Set::at(NOON));
    std::fs::write(refused.path().join("refuse"), "401 Unauthorized").unwrap();
    let hub = Hub::new().with(|config| config.credential = Some(Credential::App(app)));
    let failed = hub.host.main().await.expect_err("no token, no fetch");
    assert!(
        failed.starts_with("GitHub gave the engine's GitHub App") && failed.contains("HTTP 401"),
        "{failed}"
    );
}

#[test]
fn a_length_of_time_is_said_in_minutes_or_seconds() {
    assert_eq!(span(Duration::from_secs(600)), "10 minutes");
    assert_eq!(span(Duration::from_secs(1)), "1 second");
    assert_eq!(span(Duration::from_millis(300)), "0 seconds");
}

// GitHub as the settings say is reached as the engine's GitHub App it is given, and is not made where the settings name
// none: there is no other way to reach it. The App is the one given, which every project's host shares, and no App of
// its own. A key made for the test; a second or so.
#[test]
fn github_as_the_settings_say_needs_the_engines_app() {
    let repo = Repo::new("true");
    let text = "repository = \"owner/name\"\n";
    let github: settings::GitHub = toml::from_str(text).unwrap();
    let clock: Arc<dyn service::Clock> = stand_in::Set::at(NOON);
    let made = |app: Option<Arc<App>>, ci: Option<flow::agents::Ci>| {
        GitHub::from_settings(
            (&github, app),
            &repo.project,
            (&repo.data, &repo.data.join("gh")),
            (INSTALLATION, machines()),
            |_| None,
            (ci, &merging()),
            (None, None, words()),
        )
    };
    let refused = made(None, None).err().expect("refused");
    assert!(
        refused.starts_with("github_app: the engine acts on GitHub as its GitHub App"),
        "{refused}"
    );
    let keys = tempfile::tempdir().unwrap();
    let (key, _) = stand_in::key(keys.path());
    let app = Arc::new(App::new(&stand_in::settings(&key), clock.clone()).expect("the App is made"));
    let host = made(Some(app.clone()), Some(ci()));
    let host = host.expect("made");
    let config = &host.config;
    let given = host.given();
    let tuned = host.tuned();
    assert_eq!(config.url, "https://github.com/owner/name.git");
    assert_eq!(tuned.start, Duration::from_secs(600));
    assert_eq!(
        (given.merge_method.as_str(), given.delete_branch),
        ("merge", true),
        "how a pull request is merged is the project's declaration"
    );
    assert_eq!(
        tuned.runners,
        ["github"],
        "an installation has GitHub's own machines unless it says otherwise"
    );
    assert_eq!(
        given.ci,
        Some(ci()),
        "the project's workflows are the project's declaration"
    );
    assert!(
        matches!(&tuned.credential, Some(Credential::App(given)) if Arc::ptr_eq(given, &app)),
        "{:?}",
        tuned.credential
    );
    assert_eq!(config.installation, INSTALLATION);
    assert!(
        repo.data.join("gh").is_dir(),
        "gh keeps its configuration in the data directory"
    );
}

// What a fetch run with `--porcelain --verbose` wrote is read from the line it printed for the reference: a new, an
// updated, a forced, a tag's or an unchanged reference gives its new commit, and one it rejected or pruned, or none
// printed for it, is an error that says what it printed, and no head is read in its place.
#[test]
fn the_head_a_fetch_wrote_is_read_from_its_porcelain_line() {
    let (old, new) = ("a".repeat(40), "b".repeat(40));
    let at = "refs/remotes/origin/main";
    for flag in ["*", " ", "+", "t", "="] {
        let out = format!("{flag} {old} {new} {at}");
        assert_eq!(fetched_into(&out, at), Ok(new.clone()), "{flag:?}");
    }
    let other = format!("* {old} {new} refs/remotes/origin/other");
    for out in [
        format!("! {old} {new} {at}"),
        format!("- {old} {new} {at}"),
        other,
        String::new(),
    ] {
        let refused = fetched_into(&out, at).expect_err(&out);
        assert!(
            refused.contains("printed no line") && refused.contains(&format!("{out:?}")),
            "{refused}"
        );
    }
}

// A git older than 2.41 does not know `--porcelain`: it exits with 129 and says the option is unknown, and the failure
// says which git is needed. Any other failure is said as git said it.
#[test]
fn a_fetch_that_fails_says_which_git_is_needed_only_where_git_did_not_know_the_option() {
    let said = |code: i32, err: &str| git::Said {
        ok: false,
        code: Some(code),
        out: String::new(),
        err: err.to_string(),
    };
    let old = fetch_failed(said(129, "error: unknown option `porcelain'"));
    assert!(old.contains("needs git 2.41 or newer"), "{old}");
    let other = "fatal: could not read from remote repository; the porcelain is fine";
    assert_eq!(fetch_failed(said(128, other)), other);
}
