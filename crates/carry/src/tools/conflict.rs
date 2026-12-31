//! In lot mode, what the agents' tool `run_tests` answers at once, pushing nothing and waiting for no verdict, where a request names
//! no commit and the last commit of the work's branch does not merge into main's head as the host last gave it: the work
//! could not merge anyway, and the agent is told what is in conflict before it spends a run on it.

use crate::git::{self, Place};
use crate::settings::Project;

/// What the agent is told where the work's branch, at its last commit, does not merge into main's head at `main`, the
/// reference that holds it as the host last gave it; none where it merges cleanly, or where what stands in the way of
/// looking is for the host's check to say: the work has no worktree, or a merge is under way in it. Refused, as every
/// act is, where the repository's configuration names a program git could run.
pub(super) async fn found(project: &Project, place: &Place, main: &str) -> Result<Option<String>, String> {
    // default: a work with no worktree gives none by the doc, since the host's check says what stands in the way, and
    // every other failure is returned.
    let Ok(dir) = git::worktree(place) else {
        return Ok(None);
    };
    if git::merging(&dir).await? {
        return Ok(None);
    }
    git::configuration(project, place).await?;
    let repo = &project.repo;
    // The branch's head and main's, read in one start of git.
    let (head, main) = git::two(repo, &place.reference(), main).await?;
    let Some(git::Conflict { files, .. }) = git::conflicts(project, &main, &head).await? else {
        return Ok(None);
    };
    let name = &project.main;
    Ok(Some(format!(
        "The work's branch does not merge into {name} at {main} without a conflict, so nothing was checked: the work \
         could not merge. The files in conflict:\n{files}\nTake {name} in \
         with `git merge {main}`, resolve the conflicts, commit the merge, and ask for the check again."
    )))
}

#[cfg(test)]
mod tests {
    use decide::HaltId;
    use store::WorkNumber;

    use super::super::{Answer, Call, RUN_TESTS, Told, answer};
    use crate::git::tests::{Repo, commit, run};
    use crate::held::Stop;
    use crate::host::fake::{Asked, Fake, NO_TOOLS};
    use crate::host::{Branch, Named};

    const WORK: WorkNumber = WorkNumber(1);

    /// A started work whose last commit rewrote the line of `greeting.txt`, with main given a commit of `file` after
    /// it started; gives the repository and main's new head.
    async fn moved(file: &str) -> (Repo, String) {
        let repo = Repo::new("true");
        let started = crate::git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        commit(&started.place.dir, "greeting.txt", "Hello, you.\n");
        let main = commit(&repo.project.repo, file, "Good day.\n");
        (repo, main)
    }

    /// The check's answer on the fake host, with what the host was asked.
    async fn checked(repo: &Repo) -> (String, Vec<Asked>) {
        checked_with(repo, "").await
    }

    /// The check's answer to this input on the fake host, with what the host was asked.
    async fn checked_with(repo: &Repo, input: &str) -> (String, Vec<Asked>) {
        checked_in(repo, input, false).await
    }

    #[tokio::test]
    async fn a_batch_branch_in_conflict_is_checked() {
        let (repo, _) = moved("greeting.txt").await;
        let (_, asked) = checked_in(&repo, "", true).await;
        assert!(matches!(&asked[..], [Asked::RunTests(_)]));
    }

    async fn checked_in(repo: &Repo, input: &str, batches: bool) -> (String, Vec<Asked>) {
        let host = Fake::new("unused");
        let place = repo.place(WORK);
        let branch = Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place: &place,
            continues: None,
            batch: false,
        };
        let said = super::super::tests::said();
        let told = Told {
            said: &said,
            tools: &[],
        };
        let locking = super::super::Locking::none();
        let call = Call {
            id: HaltId(1),
            name: RUN_TESTS,
            input,
            locking: &locking,
            may_change: true,
            batches,
            kept: &work::Work::default(),
        };
        match answer(
            &host,
            &repo.project,
            &branch,
            &told,
            &call,
            &tokio::sync::Mutex::new(()),
            &mut Stop::never(),
        )
        .await
        {
            Answer::Result(said) => (said, host.asked()),
            Answer::Withdrawn => panic!("nothing withdrew it"),
            Answer::Held(_) => panic!("nothing held it"),
        }
    }

    // How often a call of run_tests starts git before the host is asked to run anything, where the branch merges into
    // main: the look at whether it merges, which the fake host's run starts git for no more.
    #[tokio::test]
    async fn a_call_of_run_tests_on_a_branch_that_merges_starts_git_this_often_before_the_host_runs_it() {
        let (repo, _) = moved("weather.txt").await;
        let (_, starts) = crate::git::tests::starts::counted(&repo, checked(&repo)).await;
        crate::git::tests::starts::made(&starts, &[("git read", 5)]);
    }

    #[tokio::test]
    async fn a_branch_in_conflict_with_main_is_told_its_files_and_nothing_is_checked() {
        let (repo, main) = moved("greeting.txt").await;
        let (said, asked) = checked(&repo).await;
        assert!(
            said.starts_with(&format!(
                "The work's branch does not merge into main at {main} without a conflict"
            )),
            "{said}"
        );
        assert!(said.contains("\ngreeting.txt\n"), "{said}");
        assert!(said.contains(&format!("git merge {main}")), "{said}");
        assert!(asked.is_empty(), "no check was asked of the host: {asked:?}");
    }

    #[tokio::test]
    async fn a_branch_in_conflict_asks_for_no_fast_run_of_the_tests_it_names() {
        let (repo, main) = moved("greeting.txt").await;
        let (said, asked) = checked_with(&repo, r#"{"tests": ["greets the user"], "checks": ["lint"]}"#).await;
        assert!(
            said.starts_with(&format!(
                "The work's branch does not merge into main at {main} without a conflict"
            )),
            "{said}"
        );
        assert!(asked.is_empty(), "no run of the named tests was asked: {asked:?}");
    }

    /// What the host is asked for a request that names the check `lint` on this commit.
    fn lint_on(commit: &str) -> Asked {
        Asked::RunTests(Named {
            checks: vec!["lint".to_string()],
            commit: Some(commit.to_string()),
            ..Named::default()
        })
    }

    #[tokio::test]
    async fn a_named_commit_that_holds_main_is_checked_while_the_branch_is_in_conflict() {
        let (repo, main) = moved("greeting.txt").await;
        // A commit on no branch that merges main into the work's last commit, the conflict taken main's way.
        let tree = format!("{main}^{{tree}}");
        let resolved = run(
            &repo.place(WORK).dir,
            &["commit-tree", &tree, "-p", "HEAD", "-p", &main, "-m", "Resolved"],
        );
        let input = format!(r#"{{"checks": ["lint"], "commit": "{resolved}"}}"#);
        let (_, asked) = checked_with(&repo, &input).await;
        assert_eq!(asked, [lint_on(&resolved)]);
    }

    #[tokio::test]
    async fn a_named_commit_in_conflict_with_main_is_checked_by_the_host() {
        let (repo, _) = moved("greeting.txt").await;
        let (_, asked) = checked_with(&repo, r#"{"checks": ["lint"], "commit": "HEAD"}"#).await;
        assert_eq!(asked, [lint_on("HEAD")]);
    }

    #[tokio::test]
    async fn a_branch_that_merges_cleanly_is_checked_by_the_host_as_before() {
        let (repo, _) = moved("other.txt").await;
        let (said, asked) = checked(&repo).await;
        assert_eq!(said, format!("No check ran ({NO_TOOLS})."));
        assert_eq!(asked, [Asked::RunTests(Named::default())]);
    }

    #[tokio::test]
    async fn a_merge_under_way_in_the_worktree_is_left_for_the_hosts_check_to_say() {
        let (repo, main) = moved("greeting.txt").await;
        let dir = repo.place(WORK).dir;
        // The agent took main in and is resolving the conflict.
        let merging = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["merge", "--no-edit", &main])
            .output()
            .expect("git runs");
        assert!(!merging.status.success(), "the merge meets the conflict");
        run(&dir, &["rev-parse", "--verify", "MERGE_HEAD"]);
        let (_, asked) = checked(&repo).await;
        assert_eq!(asked, [Asked::RunTests(Named::default())]);
    }
}
