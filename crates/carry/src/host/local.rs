//! The local repository as the host: main is its own main branch, the commit a merge lands merges the work's head into
//! main by the words of the engine's merge, the verdict is the project's check command run on a checkout of that commit
//! and of nothing else, taken away as the command ends, and the merge moves main on to it in the repository's checkout.
//! An agent's `run_tests` runs the same command on a checkout of the commit it names, or else of
//! the last commit of the work's branch, made and taken away as the verdict's is, and says what it said, whether it passed
//! or not.

use std::path::Path;
use std::sync::Arc;

use flow::agents::{CommitWords, LocalWords, Tool, fill};
use store::Continues;
use tokio::sync::Mutex;

use super::{
    Asking, Branch, Completion, Ended, Failed, Found, Host, Landing, Manifest, Named, NotMerged, Part, Pushed, Readied,
    Ready, ToRun, Verdict, commit_to_run, completed_by_the_step, continuing, output,
};
use crate::git;
use crate::held::Stop;
use crate::process::{self, Ran};
use crate::programs::Git;
use crate::settings::Project;
use service::Swap;

/// The project's local repository, as its own host.
#[derive(Clone, Debug)]
pub struct Local {
    project: Project,
    /// The shell command whose exit with 0 means the work passes, from the project's declaration (`[local] check`),
    /// which a refresh of the declaration replaces.
    check: Arc<Swap<String>>,
    /// The variables of the engine's environment the check command is given beside those always given, as the settings
    /// give them now: a change of the settings put in force while the engine runs replaces them.
    env: Arc<Swap<Vec<String>>>,
    /// What `run_tests` says here, from the tool's file beside the flows.
    words: Option<LocalWords>,
    /// The words that say what a check or a test printed (`[result] output` of the tool's file), which the command's
    /// output is said in as a failed test's is.
    output: Option<String>,
    /// What `run_tests` says of the commit it runs, whichever the host.
    commit: Option<CommitWords>,
}

impl Local {
    pub fn new(project: Project, check: String) -> Local {
        Local {
            project,
            check: Swap::new(check),
            env: Swap::new(Vec::new()),
            words: None,
            output: None,
            commit: None,
        }
    }

    /// The host whose check command is what the cell holds, which a refresh of the project's declaration replaces.
    pub fn checking(mut self, check: Arc<Swap<String>>) -> Local {
        self.check = check;
        self
    }

    /// The host that says what `run_tests` says in the words of the tool's file.
    pub fn saying(mut self, tool: Option<&Tool>) -> Local {
        self.words = tool.and_then(|tool| tool.local.clone());
        self.output = tool.and_then(|tool| tool.result.as_ref().map(|result| result.output.clone()));
        self.commit = tool.and_then(|tool| tool.commit.clone());
        self
    }

    /// The host whose check command is given the variables of the engine's environment that the cell holds, as the agents
    /// are.
    pub fn giving(mut self, env: Arc<Swap<Vec<String>>>) -> Local {
        self.env = env;
        self
    }

    /// What `run_tests` says here, or why there are no words.
    fn words(&self) -> Result<&LocalWords, String> {
        (self.words.as_ref())
            .ok_or_else(|| "the words of run_tests (agents/tools/run_tests.toml) have no [local]".to_string())
    }

    /// What `run_tests` says of the commit it runs, or why there are no words.
    fn commit_words(&self) -> Result<&CommitWords, String> {
        (self.commit.as_ref())
            .ok_or_else(|| "the words of run_tests (agents/tools/run_tests.toml) have no [commit]".to_string())
    }

    /// Whether the words the host says a check in are all there, which is asked before a command is run: `[local]` and
    /// `[result] output` of the tool's file.
    fn needs_words(&self) -> Result<(), String> {
        self.words()?;
        self.output_words().map(|_| ())
    }

    /// What the words of `[result] output` say, or why there are none.
    fn output_words(&self) -> Result<&str, String> {
        (self.output.as_deref())
            .ok_or_else(|| "the words of run_tests (agents/tools/run_tests.toml) have no [result]".to_string())
    }

    /// What the check command said of itself, as the words `[local] ran` say it: the command, how it ended, and the
    /// whole of what it printed, said as what a failed test printed is, so that a round is given it cut as that is.
    fn said(&self, check: &str, outcome: &str, printed: &[u8]) -> Result<String, String> {
        let words = self.words()?;
        let printed = output::said(self.output_words()?, &String::from_utf8_lossy(printed));
        Ok(fill(
            &words.ran,
            &[("command", check), ("outcome", outcome), ("said", &printed)],
        ))
    }

    /// How the command ended, in the words of `[local]`.
    fn outcome(&self, status: std::process::ExitStatus) -> Result<String, String> {
        let words = self.words()?;
        Ok(match status.success() {
            true => words.passed.clone(),
            false => fill(&words.failed, &[("status", &status.to_string())]),
        })
    }

    /// Runs the check command in the directory for what asks, and says whether it passed with the whole of what it
    /// said ([`Local::said`]); none where it was told to stop. What the command left running in its group is said
    /// ([`Stop::left_behind`]).
    async fn run(&self, dir: &Path, asking: Asking, stop: &mut Stop) -> Result<Option<String>, String> {
        self.needs_words()?;
        let check = self.check.get();
        let check = check.as_str();
        let ran = process::run(process::shell(check, dir, &self.env.get()), None, None, stop).await?;
        let Ran::Ended {
            status, stdout, left, ..
        } = ran
        else {
            return Ok(None);
        };
        stop.left_behind(asking, left);
        Ok(Some(self.said(check, &self.outcome(status)?, &stdout)?))
    }
}

impl Host for Local {
    type CheckSettings = ();

    async fn complete(
        &self,
        _: &Branch<'_>,
        _: Manifest<'_>,
        _: &Self::CheckSettings,
        found: Found<'_>,
        _: Asking,
        _: &Mutex<()>,
        _: &mut Stop,
    ) -> Result<Completion, Failed> {
        Ok(completed_by_the_step(found))
    }

    fn check_settings(&self) -> Self::CheckSettings {}

    async fn main(&self) -> Result<String, String> {
        git::git(
            Git::Read,
            &self.project.repo,
            &["rev-parse", "--verify", &self.kept_main()],
        )
        .await
    }

    /// The branch's head in the repository. The local repository has no pull requests.
    async fn continued(&self, what: &Continues) -> Result<String, Failed> {
        let Continues::Branch(name) = what else {
            return Err(Failed::refused(
                "the local repository has no pull requests: have the item continue a branch, or none".to_string(),
            ));
        };
        let found = continuing::local_head(&self.project.repo, name).await?;
        found.ok_or_else(|| Failed::refused(format!("the local repository has no branch {name}")))
    }

    /// The commit merges the work's head into main, as a merge made in the checkout would: its two parents, and the
    /// words of the engine's merge, named by the branch's title and ending with the lines that name the item and the
    /// work.
    async fn landing(&self, branch: &Branch<'_>, _: &str, _: &str, _: &mut Stop) -> Result<Landing, Failed> {
        let commits = &self.project.commits;
        let words = fill(
            &commits.merge,
            &[("branch", &branch.place.branch), ("name", branch.title)],
        );
        Ok(Landing {
            message: branch.whose().ending(commits, &words),
            merges: true,
        })
    }

    // It judges one commit of a search at a time and leaves nothing to let go.
    async fn let_go(&self, _: &Branch<'_>, _: usize, _: Asking, _: &Stop) {}

    /// The command runs on a checkout of the commit alone, which the verdict is on and which is what a merge would
    /// land: what the work's worktree holds besides it, a file left there and not committed or an ignored cache, is no
    /// part of what is judged. The checkout is taken away when the command ends, or is stopped. The checkout is made
    /// and taken away holding the repository, which registers and drops a worktree there as the acts' own do; the
    /// command runs without it. The command is the one check of the local host and cannot run a part of itself, so
    /// every part asked for is judged by the whole command, and a failure is of the whole ([`Part::Whole`]). What a
    /// failed check printed is said whole, as `run_tests` says it ([`Local::said`]), so that a round is given it cut as
    /// a failed test's output is.
    async fn judge(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        _: &Self::CheckSettings,
        _: &Part,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        // The words are asked for before anything runs, as `run_tests` and the check on GitHub do: a host with none
        // says so at every check and not only at one that fails.
        self.needs_words()?;
        let held = self.check.get();
        let check = held.as_str();
        let dir = {
            let _held = repository.lock().await;
            git::check_out(
                &self.project,
                branch.place,
                git::checking(branch.place),
                manifest.tail(),
            )
            .await?
        };
        let ran = process::run(process::shell(check, &dir, &self.env.get()), None, None, stop).await;
        let taken = {
            let _held = repository.lock().await;
            git::take_away_check(&self.project, &dir).await
        }
        .map_err(|why| format!("the checkout the check ran on could not be taken away: {why}"));
        let ran = ran?;
        if let Ran::Ended { left, .. } = &ran {
            stop.left_behind(asking, *left);
        }
        let failed = match ran {
            Ran::Ended { status, stdout, .. } if !status.success() => {
                Some(self.said(check, &self.outcome(status)?, &stdout)?)
            }
            Ran::Ended { .. } => None,
            Ran::Stopped => {
                taken?;
                return Ok(None);
            }
        };
        taken?;
        let part = failed.as_ref().map(|_| Part::Whole);
        Ok(Some(Verdict {
            failed,
            part,
            ..Verdict::default()
        }))
    }

    async fn merge(&self, branch: &Branch<'_>, checked: Option<&str>, _: &mut Stop) -> Result<String, NotMerged> {
        git::merge(&self.project, branch.place, branch.title, branch.whose(), checked).await
    }

    /// The repository's checkout must be on main, as for a merge; the commit is ready where main's head is the one the
    /// lot's first commit was made on, and landed where main holds it.
    async fn ready(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        beneath: usize,
        _: &mut Stop,
    ) -> Result<Readied, NotMerged> {
        let now = git::main_checkout(&self.project, branch.place).await?;
        let repo = &self.project.repo;
        match git::standing_on(repo, &now, checked, beneath).await? {
            git::Standing::Landed => Ok(Readied::Landed(checked.to_string())),
            git::Standing::Apart => Err(NotMerged::Moved {
                main: now,
                checked: checked.to_string(),
            }),
            git::Standing::Next => {
                git::refuses_not_by(repo, "HEAD", checked, &self.project.identity.get()).await?;
                let head = git::git(Git::Read, repo, &["rev-parse", &branch.place.reference()]).await?;
                Ok(Readied::Ready(Ready {
                    checked: checked.to_string(),
                    head,
                    reference: branch.place.reference(),
                    pull: None,
                }))
            }
        }
    }

    /// Main moves on to the lot's last commit by one fast-forward, where its head is still the one the lot's first commit
    /// was made on; refused otherwise, with nothing moved.
    async fn land(&self, lot: &[Ready]) -> Result<Pushed, Failed> {
        let Some(last) = lot.last() else {
            return Err(Failed::refused("a lot of no merge has nothing to land"));
        };
        let repo = &self.project.repo;
        let now = git::git(Git::Read, repo, &["rev-parse", "HEAD"]).await?;
        if git::standing_on(repo, &now, &last.checked, lot.len() - 1).await? != git::Standing::Next {
            return Ok(Pushed::Refused(format!(
                "{} is at {now}, which the lot's first commit was not made on",
                self.project.main
            )));
        }
        match git::advance_main(&self.project, repo, &now, &last.checked).await {
            Ok(()) => Ok(Pushed::Landed),
            Err(git::Unmoved::Refused(why)) => Ok(Pushed::Refused(why)),
            // The update left what the owner is to look at, which is said whole and is not made again by a retry.
            Err(git::Unmoved::Uncertain(why)) => Err(Failed::refused(why)),
        }
    }

    async fn land_batch(&self, branch: &Branch<'_>, base: &str, tip: &str) -> Result<Pushed, Failed> {
        let refused = |failed: NotMerged| match failed {
            NotMerged::Failed(failed) => failed,
            NotMerged::Moved { main, .. } => Failed::refused(format!("{} is at {main}", self.project.main)),
        };
        let now = git::main_checkout(&self.project, branch.place).await.map_err(refused)?;
        if now != base {
            return Ok(Pushed::Refused(format!("{} moved to {now}", self.project.main)));
        }
        match git::advance_main(&self.project, &self.project.repo, base, tip).await {
            Ok(()) => Ok(Pushed::Landed),
            Err(git::Unmoved::Refused(why)) => Ok(Pushed::Refused(why)),
            Err(git::Unmoved::Uncertain(why)) => Err(Failed::refused(why)),
        }
    }

    async fn settle(
        &self,
        _: &Branch<'_>,
        ready: &Ready,
        beneath: usize,
        pushed: &Pushed,
        _: &mut Stop,
    ) -> Result<String, NotMerged> {
        let Pushed::Refused(words) = pushed else {
            return Ok(ready.checked.clone());
        };
        let repo = &self.project.repo;
        let now = git::git(Git::Read, repo, &["rev-parse", "HEAD"]).await?;
        if git::standing_on(repo, &now, &ready.checked, beneath).await? == git::Standing::Apart {
            return Err(NotMerged::Moved {
                main: now,
                checked: ready.checked.clone(),
            });
        }
        Err(NotMerged::refused(words.clone()))
    }

    fn kept_main(&self) -> String {
        kept_main(&self.project.main)
    }

    fn refuse_tests(&self, named: &Named) -> Result<Option<String>, String> {
        if !named.measure.is_empty() {
            return Ok(Some(self.words()?.no_measure.clone()));
        }
        if !named.workflows.is_empty() {
            return Ok(Some(self.words()?.no_workflow.clone()));
        }
        if !named.log.is_empty() {
            return Ok(Some(self.words()?.no_log.clone()));
        }
        Ok(None)
    }

    /// The command runs on a checkout of the commit alone, as the verdict's does, which a call of its own makes at a
    /// place of its own and takes away as the command ends, so that the calls of one work that run together do not take
    /// each other's away. A file left uncommitted is not in what the command sees, and is named; a change to a tracked
    /// file that is not committed refuses the call, where no commit is named.
    async fn run_tests(
        &self,
        branch: &Branch<'_>,
        named: &Named,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<String>, Failed> {
        if let Some(refused) = self.refuse_tests(named)? {
            return Ok(Some(refused));
        }
        let words = self.words()?;
        let commit_words = self.commit_words()?;
        // What the worktree holds uncommitted is looked at first, which runs the filters the configuration names on a
        // file whose time changed: the configuration is refused before it.
        git::configuration(&self.project, branch.place).await?;
        let ToRun { commit, untracked } = match commit_to_run(&self.project, branch.place, named.revision()).await? {
            Ok(to_run) => to_run,
            Err(refused) => return Ok(Some(refused.said(commit_words))),
        };
        // The command reads no JUnit: this host gives no time of any test, which the work's records say.
        stop.timed(work::Reading {
            asking: asking.name(),
            source: work::Source::Command,
            commit: commit.clone(),
            workflow: String::new(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs: Vec::new(),
            tests: Vec::new(),
            measured_slice: None,
        });
        let place = git::checking_of(branch.place, &asking.name().replace('/', "-"));
        let dir = {
            let _held = repository.lock().await;
            git::check_out(&self.project, branch.place, place, &commit).await?
        };
        let ran = self.run(&dir, asking, stop).await;
        {
            let _held = repository.lock().await;
            (git::take_away_check(&self.project, &dir).await)
                .map_err(|why| format!("the checkout the check ran on could not be taken away: {why}"))?;
        }
        // What could not be run is said with the command, as what ran is.
        let held = self.check.get();
        let check = held.as_str();
        // default: a check that could not be run is turned into the said words with the command and the reason, not
        // into a pass.
        let said = ran.unwrap_or_else(|why| Some(fill(&words.could_not, &[("command", check), ("why", &why)])));
        // The tests and checks named are not run apart: the whole command runs.
        let said = said.map(|said| {
            if named.is_empty() {
                said
            } else {
                format!("{}\n\n{said}", words.not_apart)
            }
        });
        // What git does not track is in no commit, so it is not in the run: it is said with the result, where a test an
        // agent forgot to commit would otherwise be missing from it unseen.
        let untracked = (!untracked.is_empty()).then(|| fill(&commit_words.untracked, &[("files", &untracked)]));
        Ok(said.map(|said| match untracked {
            Some(untracked) => format!("{untracked}\n\n{said}"),
            None => said,
        }))
    }

    /// The local repository holds nothing for a work beside its branch and its worktrees, which the acts let go.
    async fn end(&self, _: &Branch<'_>, _: Ended) -> Result<(), String> {
        Ok(())
    }

    /// A local host holds nothing for a work but its branch, which the work keeps.
    async fn reopen(&self, _: &Branch<'_>) -> Result<(), String> {
        Ok(())
    }

    async fn open_pulls(&self) -> Result<Option<Vec<service::OpenPull>>, String> {
        Ok(None)
    }

    /// The local repository is the host: it keeps no branches apart from itself.
    async fn branches(&self) -> Result<Option<Vec<(String, String)>>, String> {
        Ok(None)
    }

    /// The local repository has no pull requests: a work merges in its checkout.
    async fn close_pull(&self, _: u64, _: &str) -> service::PullClosedSaid {
        Ok(service::PullClosed::NoPulls)
    }

    /// The local repository has no pull requests: none of any number is merged.
    async fn pull_merged(&self, number: u64) -> Result<service::PullMerged, Failed> {
        Ok(service::PullMerged::NotMerged(format!(
            "the project's repository is local and has no pull request {number}"
        )))
    }

    /// The local repository has no pull requests: it cannot say by which a commit of main came in.
    async fn main_pulls(&self, _: &[String]) -> Result<Option<std::collections::BTreeMap<String, Vec<u64>>>, String> {
        Ok(None)
    }

    /// The local repository has no pull requests: a work merges in its checkout.
    fn checkout_left(&self) -> Option<store::CheckoutLeft> {
        None
    }

    fn pull_at(&self, _: u64) -> Option<String> {
        None
    }
}

/// The reference that holds main's head as the local repository gives it, main of this name: the branch itself.
pub(crate) fn kept_main(main: &str) -> String {
    format!("refs/heads/{main}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::Place;
    use crate::git::tests::{Repo, commit};
    use decide::HaltId;
    use store::WorkNumber;

    const WORK: WorkNumber = WorkNumber(1);

    // A work merges in its checkout there: no pull request exists for the page to link.
    #[test]
    fn the_local_repository_has_no_pull_request_to_link() {
        let repo = Repo::new("true");
        assert_eq!(repo.local().pull_at(12), None);
    }

    // The local repository has no pull requests, so it cannot say by which a commit of main came in: it says so, and not
    // that no commit came in by one.
    #[tokio::test]
    async fn the_local_repository_cannot_say_which_pull_request_a_commit_of_main_came_in_by() {
        let repo = Repo::new("true");
        let said = repo.local().main_pulls(&["a".repeat(40)]).await;
        assert_eq!(said, Ok(None));
    }

    // The local repository has no pull requests, so none of any number is merged: it says so in words, which the engine
    // gives for a pull request named to end an item as merged outside it.
    #[tokio::test]
    async fn the_local_repository_says_no_pull_request_is_merged() {
        let repo = Repo::new("true");
        let said = repo.local().pull_merged(12).await;
        assert_eq!(
            said,
            Ok(service::PullMerged::NotMerged(
                "the project's repository is local and has no pull request 12".to_string()
            ))
        );
    }

    fn branch(place: &Place) -> Branch<'_> {
        Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place,
            continues: None,
            batch: false,
        }
    }

    /// What the host says of a call of this number that names this, run in the work's repository, the acts holding
    /// none of it.
    async fn said(host: &Local, repo: &Repo, call: u64, named: &Named) -> String {
        said_under(host, repo, call, named, &Mutex::new(())).await
    }

    /// What the host says of a call of this number that names this, run in the work's repository, where this lock of it
    /// is held by the acts and by the calls that work there.
    async fn said_under(host: &Local, repo: &Repo, call: u64, named: &Named, repository: &Mutex<()>) -> String {
        let place = repo.place(WORK);
        (host.run_tests(
            &branch(&place),
            named,
            Asking::Call(HaltId(call)),
            repository,
            &mut Stop::never(),
        ))
        .await
        .expect("it runs")
        .expect("nothing stopped it")
    }

    // The check command is read from the cell the host is given each time it runs, so that a command a later reading of the
    // declaration gives is the one run from then on, and one already run is not told again. Fails where the host keeps the
    // command it was made with.
    #[tokio::test]
    async fn the_check_command_a_later_declaration_gives_is_the_one_run_from_then_on() {
        let repo = Repo::new("echo the first command ran");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        commit(&started.place.dir, "first.txt", "One.\n");
        let cell = Swap::new(repo.check.clone());
        let host = repo.local().checking(cell.clone());
        let before = said(&host, &repo, 1, &Named::default()).await;
        assert!(before.contains("the first command ran"), "{before}");
        cell.set("echo the second command ran".to_string());
        let after = said(&host, &repo, 2, &Named::default()).await;
        assert!(
            after.contains("the second command ran") && !after.contains("the first"),
            "{after}"
        );
    }

    // A file git does not track is in no commit: the command does not see it, and the result names it before it begins,
    // as the host on GitHub does. The command lists the files it is run among.
    #[tokio::test]
    async fn a_file_left_uncommitted_is_named_and_is_not_in_the_run() {
        let repo = Repo::new("ls");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        commit(&started.place.dir, "first.txt", "One.\n");
        std::fs::write(started.place.dir.join("forgotten.txt"), "Left.\n").unwrap();
        let said = said(&repo.local(), &repo, 1, &Named::default()).await;
        let (untracked, result) = said.split_once("\n\n").expect(&said);
        assert!(untracked.starts_with("These files are not tracked by git"), "{said}");
        assert!(untracked.ends_with("forgotten.txt"), "{said}");
        assert!(
            result.contains("first.txt") && !result.contains("forgotten.txt"),
            "{said}"
        );
    }

    // What the worktree holds of a tracked file that is not committed is neither in the run nor to be told apart from it:
    // the call is refused, as the host on GitHub refuses it, and the command is not run.
    #[tokio::test]
    async fn a_change_to_a_tracked_file_that_is_not_committed_refuses_the_call_and_runs_nothing() {
        let repo = Repo::new("echo the command ran");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        commit(&started.place.dir, "first.txt", "One.\n");
        std::fs::write(started.place.dir.join("first.txt"), "Changed.\n").unwrap();
        let said = said(&repo.local(), &repo, 1, &Named::default()).await;
        assert!(
            said.starts_with("The worktree has changes to tracked files that are not committed"),
            "{said}"
        );
        assert!(
            said.contains("first.txt") && !said.contains("the command ran"),
            "{said}"
        );
        assert!(!said.contains("Nothing was pushed"), "{said}");
        assert!(!git::checking_of(&started.place, "call-1").exists());
    }

    // The calls of one work run together, each on a checkout of its own: two that run on two commits at once, under one
    // lock of the repository, each see their own commit, and neither takes away what the other runs on. Each command
    // says it runs and waits until the other says it does, looking every millisecond for ten seconds at most, so that it
    // ends well only where the two run at the same time: held by a call while its command runs, the lock would keep the
    // other from beginning, and the first would wait to its limit and fail.
    #[tokio::test]
    async fn two_calls_of_one_work_run_together_on_two_commits_and_each_sees_its_own() {
        let marks = tempfile::tempdir().unwrap();
        let m = marks.path().display();
        let repo = Repo::new(&format!(
            "touch {m}/in.$$; i=0; while set -- {m}/in.*; [ $# -lt 2 ] && [ $i -lt 10000 ]; do sleep 0.001; i=$((i+1)); done; \
             ls; [ $# -ge 2 ]"
        ));
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let first = commit(&started.place.dir, "first.txt", "One.\n");
        let second = commit(&started.place.dir, "second.txt", "Two.\n");
        let host = repo.local();
        let on = |commit: &String| Named {
            commit: Some(commit.clone()),
            ..Named::default()
        };
        let (named_first, named_second) = (on(&first), on(&second));
        let repository = Mutex::new(());
        let (a, b) = tokio::join!(
            said_under(&host, &repo, 1, &named_first, &repository),
            said_under(&host, &repo, 2, &named_second, &repository)
        );
        for said in [&a, &b] {
            assert!(said.contains("passed"), "{said}");
        }
        assert!(a.contains("first.txt") && !a.contains("second.txt"), "{a}");
        assert!(b.contains("first.txt") && b.contains("second.txt"), "{b}");
        for call in ["call-1", "call-2"] {
            assert!(!git::checking_of(&started.place, call).exists(), "{call} is taken away");
        }
    }

    // The lock of the repository, which the acts hold while they work in it, is held by a call to make its checkout and
    // to take it away, and not while its command runs. The test holds it, as an act does: a first call, begun before,
    // runs its command, which the test finds the lock free for; the command ends, and the call waits for the lock to
    // take its checkout away, which it has not done; then a second call, begun while the test holds the lock again,
    // waits for it to make its own, which it has not made. Each goes on once the test lets the lock go to it. The
    // command says where it is by files in a directory the check names, and the command and the test look for those
    // files every millisecond.
    #[tokio::test]
    async fn the_lock_of_the_repository_is_held_to_make_a_checkout_and_to_take_it_away_and_not_while_the_command_runs()
    {
        use std::time::Duration;
        let marks = tempfile::tempdir().unwrap();
        let m = marks.path();
        let repo = Repo::new(&format!(
            "touch {m}/ran; i=0; while [ ! -e {m}/go ] && [ $i -lt 10000 ]; do sleep 0.001; i=$((i+1)); done; ls",
            m = m.display()
        ));
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        commit(&started.place.dir, "first.txt", "One.\n");
        let host = repo.local();
        let named = Named::default();
        let repository = Mutex::new(());
        let mut first = Box::pin(said_under(&host, &repo, 1, &named, &repository));
        // The first call makes its checkout, and its command says it runs and waits to be told to go on.
        tokio::time::timeout(Duration::from_secs(10), async {
            while !m.join("ran").exists() {
                tokio::select! {
                    said = &mut first => panic!("the first call ended before its command was told to go on: {said}"),
                    () = tokio::time::sleep(Duration::from_millis(1)) => {}
                }
            }
        })
        .await
        .expect("the command of the first call runs");
        let held = tokio::time::timeout(Duration::from_secs(2), repository.lock())
            .await
            .expect("the lock is free while the command of a call runs");
        std::fs::write(m.join("go"), "").unwrap();
        // The command ends, and the first call waits for the lock to take its checkout away.
        let waits = crate::git::tests::held_until_waited_for(&repository, held, || {
            assert!(
                git::checking_of(&started.place, "call-1").exists(),
                "the checkout of the first call is taken away while the lock is held"
            );
        });
        tokio::select! {
            said = &mut first => panic!("the first call went on while the lock was held: {said}"),
            () = waits => {}
        }
        let (a, held) = tokio::time::timeout(Duration::from_secs(20), async {
            tokio::join!(first, repository.lock())
        })
        .await
        .expect("the first call goes on once the lock is free");
        assert!(
            !git::checking_of(&started.place, "call-1").exists(),
            "call-1 is taken away"
        );
        // A second call begun while the lock is held waits for it to make its checkout.
        let mut second = Box::pin(said_under(&host, &repo, 2, &named, &repository));
        let waits = crate::git::tests::held_until_waited_for(&repository, held, || {
            assert!(
                !git::checking_of(&started.place, "call-2").exists(),
                "the second call makes its checkout while the lock is held"
            );
        });
        tokio::select! {
            said = &mut second => panic!("the second call went on while the lock was held: {said}"),
            () = waits => {}
        }
        let b = tokio::time::timeout(Duration::from_secs(20), second)
            .await
            .expect("the second call goes on once the lock is free");
        for said in [&a, &b] {
            assert!(said.contains("passed"), "{said}");
        }
        for call in ["call-1", "call-2"] {
            assert!(!git::checking_of(&started.place, call).exists(), "{call} is taken away");
        }
    }

    /// The verdict of the host on the last commit of the work's branch, the work started in `repo` with a commit of its
    /// own, against main's head.
    async fn verdict_of(host: &Local, repo: &Repo) -> Result<Option<Verdict>, Failed> {
        let place = repo.place(WORK);
        let started = git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
        commit(&started.place.dir, "first.txt", "One.\n");
        let head = crate::git::tests::run(&repo.project.repo, &["rev-parse", &place.reference()]);
        let main = crate::git::tests::run(&repo.project.repo, &["rev-parse", "main"]);
        host.verdict_at(
            &branch(&place),
            &head,
            &main,
            Asking::Round(decide::RunId(1), 1),
            &Mutex::new(()),
            &mut Stop::never(),
        )
        .await
    }

    // A check that fails is said by all that it printed, as what a failed test printed is said, so that a round is given
    // it cut as that is and its file holds the whole: the old end of 4,000 bytes cut off a long list of errors, which
    // had then to be read by running the check again.
    #[tokio::test]
    async fn a_check_that_fails_is_said_by_the_whole_of_what_it_printed_as_what_a_failed_test_printed_is() {
        let repo = Repo::new("seq 1 3000; echo 'error: the last line'; exit 3");
        let verdict = verdict_of(&repo.local(), &repo)
            .await
            .expect("the check runs")
            .expect("it is not stopped");
        let failed = verdict.failed.expect("the check failed");
        assert!(
            failed.starts_with("The check `seq 1 3000; echo 'error: the last line'; exit 3` failed ("),
            "{failed}"
        );
        let whole: String = (1..=3000).map(|n| format!("{n}\n")).collect();
        assert!(
            failed.ends_with(&format!("\n  What it said:\n```\n{whole}error: the last line\n```")),
            "{} bytes: {failed}",
            failed.len()
        );
        assert!(whole.len() > 3 * process::TAIL, "more than the old end kept of it");
        assert_eq!(verdict.part, Some(Part::Whole));
    }

    // A check that passes has no failure to say.
    #[tokio::test]
    async fn a_check_that_passes_says_no_failure() {
        let repo = Repo::new("seq 1 3000");
        let verdict = verdict_of(&repo.local(), &repo)
            .await
            .expect("the check runs")
            .expect("it is not stopped");
        assert_eq!((verdict.failed, verdict.part), (None, None));
    }

    // A host with none of the words of the tool's file says so before it runs the command, at every check and not only
    // at one that fails: the command here leaves a file where it runs, and the file is not there.
    #[tokio::test]
    async fn a_host_with_no_words_says_so_and_runs_no_check() {
        let mut repo = Repo::new("true");
        let left = repo.data.join("ran");
        repo.check = format!("touch '{}'", left.display());
        let host = Local::new(repo.project.clone(), repo.check.clone());
        let refused = verdict_of(&host, &repo).await.expect_err("the check is refused");
        assert!(refused.why.contains("have no [local]"), "{}", refused.why);
        assert!(!left.exists(), "the command was run");
    }
}
