//! The local repository as the host: main is its own main branch, the verdict is the project's check command run on a
//! checkout of the commit to merge and of nothing else, taken away as the command ends, and the merge is made in the
//! repository's checkout. An agent's `run_tests` runs the same command on a checkout of the commit it names, or else of
//! the last commit of the work's branch, made and taken away as the verdict's is, and says what it said, whether it passed
//! or not.

use std::path::Path;

use flow::agents::{CommitWords, LocalWords, Tool, fill};
use store::Continues;
use tokio::sync::Mutex;

use super::{Asking, Branch, Failed, Host, Named, NotMerged, ToRun, Verdict, commit_to_run, continuing};
use crate::git;
use crate::held::Stop;
use crate::process::{self, Ran};
use crate::settings::Project;

/// The project's local repository, as its own host.
#[derive(Clone, Debug)]
pub struct Local {
    project: Project,
    /// The shell command whose exit with 0 means the work passes, from the project's declaration (`[local] check`).
    check: String,
    /// The variables of the engine's environment the check command is given beside those always given.
    env: Vec<String>,
    /// What `run_tests` says here, from the tool's file beside the flows.
    words: Option<LocalWords>,
    /// What `run_tests` says of the commit it runs, whichever the host.
    commit: Option<CommitWords>,
}

impl Local {
    pub fn new(project: Project, check: String) -> Local {
        Local {
            project,
            check,
            env: Vec::new(),
            words: None,
            commit: None,
        }
    }

    /// The host that says what `run_tests` says in the words of the tool's file.
    pub fn saying(mut self, tool: Option<&Tool>) -> Local {
        self.words = tool.and_then(|tool| tool.local.clone());
        self.commit = tool.and_then(|tool| tool.commit.clone());
        self
    }

    /// The host whose check command is given these variables of the engine's environment, as the agents are.
    pub fn giving(mut self, env: Vec<String>) -> Local {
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

    /// Runs the check command in the directory for what asks, and says whether it passed with what it said; none where
    /// it was told to stop. What the command left running in its group is said ([`Stop::left_behind`]).
    async fn run(&self, dir: &Path, asking: Asking, stop: &mut Stop) -> Result<Option<String>, String> {
        let words = self.words()?;
        let check = &self.check;
        let ran = process::run(process::shell(check, dir, &self.env), None, None, stop).await?;
        let Ran::Ended {
            status, stdout, left, ..
        } = ran
        else {
            return Ok(None);
        };
        stop.left_behind(asking, left);
        let outcome = if status.success() {
            words.passed.clone()
        } else {
            fill(&words.failed, &[("status", &status.to_string())])
        };
        let said = String::from_utf8_lossy(&stdout);
        Ok(Some(fill(
            &words.ran,
            &[("command", check), ("outcome", &outcome), ("said", &said)],
        )))
    }
}

impl Host for Local {
    async fn main(&self) -> Result<String, String> {
        git::git(&self.project.repo, &["rev-parse", "--verify", &self.kept_main()]).await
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

    /// The command runs on a checkout of the commit alone, which the verdict is on and which is what a merge would
    /// land: what the work's worktree holds besides it, a file left there and not committed or an ignored cache, is no
    /// part of what is judged. The checkout is taken away when the command ends, or is stopped. The checkout is made
    /// and taken away holding the repository, which registers and drops a worktree there as the acts' own do; the
    /// command runs without it.
    async fn verdict(
        &self,
        branch: &Branch<'_>,
        commit: &str,
        _: &str,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        let check = &self.check;
        let dir = {
            let _held = repository.lock().await;
            git::check_out(&self.project, branch.place, git::checking(branch.place), commit).await?
        };
        let ran = process::run(process::shell(check, &dir, &self.env), None, None, stop).await;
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
            Ran::Ended { status, stdout, .. } if !status.success() => Some(format!(
                "The check `{check}` failed ({status}). The end of what it said:\n{}",
                process::tail(&stdout)
            )),
            Ran::Ended { .. } => None,
            Ran::Stopped => {
                taken?;
                return Ok(None);
            }
        };
        taken?;
        Ok(Some(Verdict {
            failed,
            ..Verdict::default()
        }))
    }

    async fn merge(&self, branch: &Branch<'_>, checked: Option<&str>) -> Result<String, NotMerged> {
        git::merge(&self.project, branch.place, branch.title, branch.whose(), checked).await
    }

    fn kept_main(&self) -> String {
        kept_main(&self.project.main)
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
        let words = self.words()?;
        let commit_words = self.commit_words()?;
        // There is no host to leave a commit on.
        if named.publish {
            return Ok(Some(words.no_publish.clone()));
        }
        // The command runs the project's tests alone, so a measurement named is none that could be run.
        if !named.measure.is_empty() {
            return Ok(Some(words.no_measure.clone()));
        }
        let ToRun { commit, untracked } =
            match commit_to_run(&self.project, branch.place, named.commit.as_deref()).await? {
                Ok(to_run) => to_run,
                Err(refused) => return Ok(Some(refused.said(commit_words))),
            };
        // The command reads no JUnit: this host gives no time of any test, which the work's records say.
        stop.timed(work::Reading {
            asking: asking.name(),
            source: work::Source::Command,
            commit: commit.clone(),
            workflow: String::new(),
            jobs: Vec::new(),
            tests: Vec::new(),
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
        let check = &self.check;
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
    async fn end(&self, _: &Branch<'_>, _: bool) -> Result<(), String> {
        Ok(())
    }

    /// A local host holds nothing for a work but its branch, which the work keeps.
    async fn reopen(&self, _: &Branch<'_>) -> Result<(), String> {
        Ok(())
    }

    async fn open_pulls(&self) -> Result<Option<Vec<service::OpenPull>>, String> {
        Ok(None)
    }

    /// The local repository has no pull requests: a work merges in its checkout.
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
    use decide::CallId;
    use store::WorkNumber;

    const WORK: WorkNumber = WorkNumber(1);

    // A work merges in its checkout there: no pull request exists for the page to link.
    #[test]
    fn the_local_repository_has_no_pull_request_to_link() {
        let repo = Repo::new("true");
        assert_eq!(Local::new(repo.project.clone(), repo.check.clone()).pull_at(12), None);
    }

    /// The local host as the installation makes it, with the words of this repository's file of the tool.
    fn local(repo: &Repo) -> Local {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/run_tests.toml"
        ));
        let tool: Tool = toml::from_str(text).expect("the file of run_tests reads");
        Local::new(repo.project.clone(), repo.check.clone()).saying(Some(&tool))
    }

    fn branch(place: &Place) -> Branch<'_> {
        Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place,
            continues: None,
        }
    }

    /// What the host says of a call of this number that names this, run in the work's repository.
    async fn said(host: &Local, repo: &Repo, call: u64, named: &Named) -> String {
        let place = repo.place(WORK);
        (host.run_tests(
            &branch(&place),
            named,
            Asking::Call(CallId(call)),
            &Mutex::new(()),
            &mut Stop::never(),
        ))
        .await
        .expect("it runs")
        .expect("nothing stopped it")
    }

    // A file git does not track is in no commit: the command does not see it, and the result names it before it begins,
    // as the host on GitHub does. The command lists the files it is run among.
    #[tokio::test]
    async fn a_file_left_uncommitted_is_named_and_is_not_in_the_run() {
        let repo = Repo::new("ls");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
            .await
            .unwrap();
        commit(&started.place.dir, "first.txt", "One.\n");
        std::fs::write(started.place.dir.join("forgotten.txt"), "Left.\n").unwrap();
        let said = said(&local(&repo), &repo, 1, &Named::default()).await;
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
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
            .await
            .unwrap();
        commit(&started.place.dir, "first.txt", "One.\n");
        std::fs::write(started.place.dir.join("first.txt"), "Changed.\n").unwrap();
        let said = said(&local(&repo), &repo, 1, &Named::default()).await;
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

    // The calls of one work run together, each on a checkout of its own: two that run on two commits at once each see
    // their own commit, and neither takes away what the other runs on. The command lists its directory and waits, so
    // that the two overlap.
    #[tokio::test]
    async fn two_calls_of_one_work_run_together_on_two_commits_and_each_sees_its_own() {
        let repo = Repo::new("ls; sleep 0.5");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
            .await
            .unwrap();
        let first = commit(&started.place.dir, "first.txt", "One.\n");
        let second = commit(&started.place.dir, "second.txt", "Two.\n");
        let host = local(&repo);
        let on = |commit: &String| Named {
            commit: Some(commit.clone()),
            ..Named::default()
        };
        let (named_first, named_second) = (on(&first), on(&second));
        let (a, b) = tokio::join!(
            said(&host, &repo, 1, &named_first),
            said(&host, &repo, 2, &named_second)
        );
        assert!(a.contains("first.txt") && !a.contains("second.txt"), "{a}");
        assert!(b.contains("first.txt") && b.contains("second.txt"), "{b}");
        for call in ["call-1", "call-2"] {
            assert!(!git::checking_of(&started.place, call).exists(), "{call} is taken away");
        }
    }
}
