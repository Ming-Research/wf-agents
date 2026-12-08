//! The merge of a work's pull request on GitHub: the engine lands on main the very commit the check made to be landed and
//! judged, by the installation's identity, and pushes it there itself, so that every commit on main is by that identity
//! and is the one the check judged (decision the-engine-makes-the-commit-that-lands-on-main). GitHub's own merge would
//! write GitHub as its committer, and its API takes no other.
//!
//! That commit has main's head, as the check read it, as its first parent, and for the method `merge` the work's head
//! as its second ([`Host::landing`]). It is pushed to main only where main's head is still its first parent, never
//! forced, so a main that moved refuses it. For a squash it is pushed to the pull request's branch in the same atomic
//! push, with the lease that the branch is still at the work's head, so that GitHub may show the pull request merged:
//! its head is then on main. The request is kept before it is sent.
//!
//! Only main settles a request. Each round first fetches main and looks there for the commit, so that a push whose
//! answer was cut off is found landed by the next round, whatever the pull request reads: it landed where main's line of
//! first parents holds it ([`git::standing`]). The pull request is read to find it and to tidy it: where it still reads
//! open once the merge landed, it is closed, saying the commit that landed.

use super::api::{Api, Pull, State};
use super::{Branch, Failed, GitHub, Host, NotMerged, Stop, fill};
use crate::git::{self, Standing};
use crate::programs::Git;

/// How a work's merge lands on main: the methods of a project's declaration (`flow::agents::MERGE_METHODS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Method {
    /// One commit with the tree judged, whose one parent is main's head.
    Squash,
    /// One commit with the tree judged, whose parents are main's head and the work's head.
    Merge,
}

/// What GitHub answered the push that lands the merge.
enum Pushed {
    /// It took every reference: the merge landed.
    Landed,
    /// It refused, in these words, and took no reference: the push is atomic.
    Refused(String),
}

impl<A: Api> GitHub<A> {
    /// Merges the work's pull request, the commit `checked` being the commit the check made to be landed and passed:
    /// lands it on main, and gives it.
    pub(super) async fn merge_pull(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        let method = self.method()?;
        let (main, name) = (&self.project.main, &branch.place.branch);
        let repo = &self.project.repo;
        // The work's head, which the check judged merged into main: the merge act refuses a head that moved since.
        let head = git::git(Git::Read, repo, &["rev-parse", &branch.place.reference()]).await?;
        let pulls = self.api.pulls(name).await?;
        let now = self.main().await?;
        // Main is read before anything the pull request reads settles a request: a push that landed and whose answer
        // was cut off is found here, whatever GitHub shows of the pull request.
        let standing = git::standing(repo, &now, checked).await?;
        if standing == Standing::Landed {
            // The request that asked to merge `checked` landed, whatever the pull request now reads, and no other did.
            for pull in pulls.iter().filter(|p| p.base == *main) {
                stop.merge_settled(pull.number, checked, true);
                stop.merges_not_landed(pull.number);
            }
            self.tidied(branch, checked).await?;
            return Ok(checked.to_string());
        }
        // Only a pull request into main can be the work's merge: one merged into another branch put nothing on main.
        // One merged into main whose merge is not found on main was merged by someone else, by GitHub's own merge.
        if let Some(merged) = pulls.iter().find(|p| p.state == State::Merged && p.base == *main) {
            return self.found_merged(merged, branch, &head, stop).await;
        }
        let Some(open) = pulls.iter().find(|p| p.state == State::Open) else {
            // A pull request that is closed and not merged, with nothing of it on main, is merged by no request sent
            // before.
            for closed in pulls.iter().filter(|p| p.state == State::Closed) {
                stop.merges_not_landed(closed.number);
            }
            return Err(NotMerged::refused(format!(
                "the branch {name} has no open pull request on GitHub: the check opens it, and the merge merges it"
            )));
        };
        if open.base != *main {
            return Err(NotMerged::refused(format!(
                "the pull request {} goes into {}, not into {main}",
                open.url, open.base
            )));
        }
        if open.head != head {
            return Err(NotMerged::refused(format!(
                "the pull request {} is at {}, not at {head}, the work's head the check judged: the work is checked \
                 again before it merges",
                open.url, open.head
            )));
        }
        if standing == Standing::Apart {
            return Err(moved(&now, checked));
        }
        (self.follow(open, branch).await).map_err(|failed| {
            failed.said(|why| format!("GitHub did not name the pull request {} as its merge: {why}", open.url))
        })?;
        if open.draft {
            (self.api.ready(&open.node).await).map_err(|failed| {
                failed.said(|why| format!("GitHub did not make the pull request {} ready: {why}", open.url))
            })?;
        }
        // A commit not by the installation's identity is refused before the request is kept, as nothing is sent.
        self.refuses_not_by(checked).await?;
        // The request is kept before it is sent: one the engine did not keep is not sent, so that a request in flight is
        // always known to be.
        if !stop.merge_sent(open.number, checked).await {
            return Err(NotMerged::Failed(Failed::passing(format!(
                "the engine did not keep the request to merge the pull request {}, so it was not sent",
                open.url
            ))));
        }
        match self.push_landing(method, branch, &head, checked).await {
            Ok(Pushed::Landed) => {
                stop.merge_settled(open.number, checked, true);
                stop.merges_not_landed(open.number);
                self.tidied(branch, checked).await?;
                Ok(checked.to_string())
            }
            Ok(Pushed::Refused(words)) => {
                stop.merge_settled(open.number, checked, false);
                let now = self.main().await?;
                if git::standing(repo, &now, checked).await? == Standing::Apart {
                    return Err(moved(&now, checked));
                }
                Err(NotMerged::refused(format!(
                    "GitHub refused the push of {checked}, the merge of the pull request {}, to {main}: {words}",
                    open.url
                )))
            }
            // A push whose answer was lost, or that GitHub failed of its own, says nothing of whether it landed: the
            // next round reads main.
            Err(failed) => Err(NotMerged::Failed(failed.said(|why| {
                format!(
                    "the push of {checked}, the merge of the pull request {}: {why}",
                    open.url
                )
            }))),
        }
    }

    /// The method of the project's declaration, as the merge lands it; another is refused, as the declaration is.
    pub(super) fn method(&self) -> Result<Method, Failed> {
        match self.given().merge_method.as_str() {
            "squash" => Ok(Method::Squash),
            "merge" => Ok(Method::Merge),
            other => Err(Failed::refused(format!(
                "pull_request.merge_method: {other:?} is no method the engine merges by: one of {}",
                flow::agents::MERGE_METHODS.join(", ")
            ))),
        }
    }

    /// Pushes the commit the merge lands to main, never forcing it, and, for a squash, to the pull request's branch in
    /// the same atomic push, with the lease that the branch is at the work's head `head`: both or neither. The answer is
    /// GitHub's refusal where it refused a reference, and a failure where the push did not say, or GitHub failed of its
    /// own.
    async fn push_landing(
        &self,
        method: Method,
        branch: &Branch<'_>,
        head: &str,
        landing: &str,
    ) -> Result<Pushed, Failed> {
        let reference = branch.place.reference();
        let lease = format!("--force-with-lease={reference}:{head}");
        let to_main = format!("{landing}:refs/heads/{}", self.project.main);
        let to_branch = format!("{landing}:{reference}");
        let mut args = vec![
            "push",
            "--porcelain",
            "--atomic",
            "--no-verify",
            "--recurse-submodules=no",
        ];
        if method == Method::Squash {
            args.push(&lease);
        }
        args.push(&self.config.url);
        args.push(&to_main);
        if method == Method::Squash {
            args.push(&to_branch);
        }
        let pushed = git::said_with(Git::Remote, &self.project.repo, &self.network().await?, &args).await?;
        if pushed.ok {
            return Ok(Pushed::Landed);
        }
        let words = format!("{}\n{}", pushed.out, pushed.err).trim().to_string();
        // `--porcelain` gives each reference a line that begins with a flag, `!` for one refused, and for one whose
        // answer the remote never gave, `[remote failure]`, which says nothing of whether it landed.
        let refused = (pushed.out.lines()).any(|line| line.starts_with('!') && !line.contains("[remote failure]"));
        match (refused, super::push_fault(&words)) {
            (true, None) => Ok(Pushed::Refused(words)),
            (_, Some(obstacle)) => Err(Failed::held(words, obstacle, None)),
            (false, None) => Err(Failed::passing(words)),
        }
    }

    /// Tidies the work's pull request once its merge landed as `landed`: one that still reads open is closed, saying
    /// the commit, as GitHub shows a pull request merged only where it saw its head reach main; then the work's branch
    /// is deleted where the project says so. GitHub may see the head reach main between the read of the pull request
    /// and its close, and then refuses the close, the pull request being closed already: one that reads open no longer
    /// is tidied, and only a refusal of a pull request that still reads open fails.
    async fn tidied(&self, branch: &Branch<'_>, landed: &str) -> Result<(), NotMerged> {
        let pulls = self.api.pulls(&branch.place.branch).await?;
        let main = &self.project.main;
        if let Some(open) = pulls.iter().find(|p| p.state == State::Open && p.base == *main) {
            let comment = fill(&self.config.words.landed, &[("commit", landed)]);
            if let Err(failed) = self.api.close(open.number, &comment).await {
                let now = self.api.pulls(&branch.place.branch).await;
                let still_open = match &now {
                    Ok(pulls) => pulls.iter().any(|p| p.number == open.number && p.state == State::Open),
                    // default: a read that fails says nothing of the pull request, so it counts as still open and the close's
                    // own failure is the one given, which fails the round rather than tidying one that may be open.
                    Err(_) => true,
                };
                if still_open {
                    return Err(failed
                        .said(|why| format!("GitHub did not close the pull request {}: {why}", open.url))
                        .into());
                }
            }
        }
        self.delete(branch).await?;
        Ok(())
    }

    /// A pull request into main read merged, at a head, whose merge is not found on main as the engine lands one: a
    /// person merged it with GitHub's own merge, and no request of the engine's, which each ask to land a commit the
    /// check made, landed. Gives the commit it merged, once its branch is deleted, or why it is not the work's merge: it
    /// merged another head than the work's head `head`, which the check judged.
    async fn found_merged(
        &self,
        merged: &Pull,
        branch: &Branch<'_>,
        head: &str,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        // Said before the head is judged, so that the requests are answered where the round refuses. A pull request
        // merges once, and this merge put on main no commit a request asked to land.
        stop.merges_not_landed(merged.number);
        if merged.head != head {
            return Err(NotMerged::refused(format!(
                "the pull request {} was merged at {}, not at {head}, the work's head the check judged",
                merged.url, merged.head
            )));
        }
        let commit = (merged.merge_commit.clone()).ok_or_else(|| {
            format!(
                "GitHub says the pull request {} is merged, and by no commit",
                merged.url
            )
        })?;
        self.delete(branch).await?;
        Ok(commit)
    }
}

/// Main's head is `now`, which is not the first parent of the commit the check passed and does not hold it: main moved
/// since the check, or the commit is no commit made to be landed ([`Standing::Apart`]).
fn moved(now: &str, checked: &str) -> NotMerged {
    NotMerged::Moved {
        main: now.to_string(),
        checked: checked.to_string(),
    }
}
