//! The merge of a work's pull request on GitHub: the engine makes the commit that lands on main itself, by the
//! installation's identity, and pushes it there, so that every commit on main is by that identity
//! (decision the-engine-makes-the-commit-that-lands-on-main). GitHub's own merge would write GitHub as its committer,
//! and its API takes no other.
//!
//! The commit has the tree of the commit the check judged. For a squash, its one parent is main's head as the check took
//! it in. For a merge, its parents are that head and the commit judged. It is pushed to main, never forced, so a main
//! that moved refuses it. For a squash it is pushed to the pull request's branch in the same atomic push, with the lease
//! that the branch is still at the commit judged, so that GitHub may show the pull request merged: its head is then on
//! main. The request is kept before it is sent.
//!
//! Only main settles a request. Each round first fetches main and looks there for the commit the merge lands, so that a
//! push whose answer was cut off is found landed by the next round, whatever the pull request reads. A squash is found
//! as the commit main's history has right after the head the check took in, holding the tree judged. A merge is found
//! as the commit on main's line whose second parent is the commit judged. The pull request is read to find it and to
//! tidy it: where it still reads open once the merge landed, it is closed, saying the commit that landed.

use super::api::{Api, Pull, State};
use super::{Branch, Failed, GitHub, Host, NotMerged, Stop, fill};
use crate::git::{self, With};
use crate::programs::Git;

/// How a work's merge lands on main: the methods of a project's declaration (`flow::agents::MERGE_METHODS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    /// One commit with the tree judged, whose one parent is main's head.
    Squash,
    /// One commit with the tree judged, whose parents are main's head and the commit judged.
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
    /// Merges the work's pull request, the commit `checked` being the commit the check passed: gives the commit the
    /// merge landed on main.
    pub(super) async fn merge_pull(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        let method = self.method()?;
        let (main, name) = (&self.project.main, &branch.place.branch);
        let pulls = self.api.pulls(name).await?;
        let now = self.main().await?;
        // Main is read before anything the pull request reads settles a request: a push that landed and whose answer
        // was cut off is found here, whatever GitHub shows of the pull request. A merge lands on top of the main the
        // commit judged holds, so main holds one only where it moved past that commit.
        let moved = self.moved_past(&now, checked).await?;
        if moved.is_some()
            && let Some(landed) = self.landed(method, &now, checked).await?
        {
            // The request that asked to merge `checked` landed, whatever the pull request now reads, and no other did.
            for pull in pulls.iter().filter(|p| p.base == *main) {
                stop.merge_settled(pull.number, checked, true);
                stop.merges_not_landed(pull.number);
            }
            self.tidied(branch, &landed).await?;
            return Ok(landed);
        }
        // Only a pull request into main can be the work's merge: one merged into another branch put nothing on main.
        // One merged into main whose merge is not found on main was merged by someone else, by GitHub's own merge.
        if let Some(merged) = pulls.iter().find(|p| p.state == State::Merged && p.base == *main) {
            return self.found_merged(merged, branch, checked, stop).await;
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
        if open.head != checked {
            return Err(NotMerged::refused(format!(
                "the pull request {} is at {}, not at {checked}, the commit the check passed: the work is checked \
                 again before it merges",
                open.url, open.head
            )));
        }
        if let Some(moved) = moved {
            return Err(moved);
        }
        (self.follow(open, branch).await).map_err(|failed| {
            failed.said(|why| format!("GitHub did not name the pull request {} as its merge: {why}", open.url))
        })?;
        if open.draft {
            (self.api.ready(&open.node).await).map_err(|failed| {
                failed.said(|why| format!("GitHub did not make the pull request {} ready: {why}", open.url))
            })?;
        }
        let landing = self.landing(method, open, branch, (&now, checked)).await?;
        // A commit not by the installation's identity is refused before the request is kept, as nothing is sent.
        self.refuses_not_by(&landing).await?;
        // The request is kept before it is sent: one the engine did not keep is not sent, so that a request in flight is
        // always known to be.
        if !stop.merge_sent(open.number, checked).await {
            return Err(NotMerged::Failed(Failed::passing(format!(
                "the engine did not keep the request to merge the pull request {}, so it was not sent",
                open.url
            ))));
        }
        match self.push_landing(method, branch, checked, &landing).await {
            Ok(Pushed::Landed) => {
                stop.merge_settled(open.number, checked, true);
                stop.merges_not_landed(open.number);
                self.tidied(branch, &landing).await?;
                Ok(landing)
            }
            Ok(Pushed::Refused(words)) => {
                stop.merge_settled(open.number, checked, false);
                let now = self.main().await?;
                if let Some(moved) = self.moved_past(&now, checked).await? {
                    return Err(moved);
                }
                Err(NotMerged::refused(format!(
                    "GitHub refused the push of {landing}, the merge of the pull request {}, to {main}: {words}",
                    open.url
                )))
            }
            // A push whose answer was lost, or that GitHub failed of its own, says nothing of whether it landed: the
            // next round reads main.
            Err(failed) => Err(NotMerged::Failed(failed.said(|why| {
                format!(
                    "the push of {landing}, the merge of the pull request {}: {why}",
                    open.url
                )
            }))),
        }
    }

    /// The method of the project's declaration, as the merge lands it; another is refused, as the declaration is.
    fn method(&self) -> Result<Method, NotMerged> {
        match self.given().merge_method.as_str() {
            "squash" => Ok(Method::Squash),
            "merge" => Ok(Method::Merge),
            other => Err(NotMerged::refused(format!(
                "pull_request.merge_method: {other:?} is no method the engine merges by: one of {}",
                flow::agents::MERGE_METHODS.join(", ")
            ))),
        }
    }

    /// The commit main holds as the merge of `checked`, main's head being `now` as GitHub last gave it, which `checked`
    /// does not hold; none where main holds none. For a squash, the commit right after the head the check took in
    /// (where main's history and `checked` meet) on main's line, where its one parent is that head and its tree the one
    /// judged. For a merge, the commit on main's line whose second parent is `checked`.
    async fn landed(&self, method: Method, now: &str, checked: &str) -> Result<Option<String>, NotMerged> {
        let repo = &self.project.repo;
        match method {
            Method::Squash => {
                let base = git::git(Git::Read, repo, &["merge-base", now, checked]).await?;
                let range = format!("{base}..{now}");
                let format = "--format=%H %T %P";
                let args = ["log", "--first-parent", "--reverse", format, "--end-of-options", &range];
                let line = git::git(Git::Read, repo, &args).await?;
                let tree = git::git(Git::Read, repo, &["rev-parse", &format!("{checked}^{{tree}}")]).await?;
                // Where main's line holds no commit after the head the check took in, none landed.
                let next = line.lines().next().map(|commit| commit.split(' ').collect::<Vec<_>>());
                Ok(match next.as_deref() {
                    Some([commit, landed_tree, parent]) if *parent == base && *landed_tree == tree => {
                        Some(commit.to_string())
                    }
                    _ => None,
                })
            }
            Method::Merge => {
                let range = format!("{checked}..{now}");
                let args = ["log", "--first-parent", "--format=%H %P", "--end-of-options", &range];
                let lines = git::git(Git::Read, repo, &args).await?;
                Ok((lines.lines())
                    .map(|line| line.split(' ').collect::<Vec<_>>())
                    .find(|commits| commits.get(2) == Some(&checked))
                    .map(|commits| commits[0].to_string()))
            }
        }
    }

    /// Makes the commit the merge lands, by the installation's identity, titled by the words of `merged` (the name of the
    /// work's merge and the pull request's number written `PR<n>`), whatever the method, and with the message under it
    /// ([`GitHub::message`]); `now` is main's head as GitHub last gave it, which `checked` holds.
    async fn landing(
        &self,
        method: Method,
        open: &Pull,
        branch: &Branch<'_>,
        (now, checked): (&str, &str),
    ) -> Result<String, NotMerged> {
        let number = open.number.to_string();
        let title = fill(
            &self.config.words.merged,
            &[("name", &self.title(branch)), ("number", &number)],
        );
        let message = self.message(branch, now, checked).await?;
        let tree = format!("{checked}^{{tree}}");
        let mut args = vec!["commit-tree", tree.as_str(), "-p", now];
        if method == Method::Merge {
            args.extend(["-p", checked]);
        }
        args.extend(["-m", title.as_str()]);
        if !message.is_empty() {
            args.extend(["-m", message.as_str()]);
        }
        let with = With::by(&self.project.identity);
        Ok(git::git_with(Git::Change, &self.project.repo, &with, &args).await?)
    }

    /// Pushes the commit the merge lands to main, never forcing it, and, for a squash, to the pull request's branch in
    /// the same atomic push, with the lease that the branch is at `checked`: both or neither. The answer is GitHub's
    /// refusal where it refused a reference, and a failure where the push did not say, or GitHub failed of its own.
    async fn push_landing(
        &self,
        method: Method,
        branch: &Branch<'_>,
        checked: &str,
        landing: &str,
    ) -> Result<Pushed, Failed> {
        let reference = branch.place.reference();
        let lease = format!("--force-with-lease={reference}:{checked}");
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
    /// person merged it with GitHub's own merge. The latest request that asked to merge that head landed, where one has
    /// no answer. Gives the commit it merged, once its branch is deleted, or why it is not the work's merge.
    async fn found_merged(
        &self,
        merged: &Pull,
        branch: &Branch<'_>,
        checked: &str,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        // Said before the head is judged, so that a request that landed is kept as it is where the round refuses. A pull
        // request merges once: no other request of it landed.
        stop.merge_settled(merged.number, &merged.head, true);
        stop.merges_not_landed(merged.number);
        if merged.head != checked {
            return Err(NotMerged::refused(format!(
                "the pull request {} was merged at {}, not at {checked}, the commit the check passed",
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

    /// Where main's head, `now`, as GitHub last gave it, is not held by the commit the check passed: main moved since the
    /// check took it in, and the merge would land what nothing checked.
    async fn moved_past(&self, now: &str, checked: &str) -> Result<Option<NotMerged>, NotMerged> {
        let holds = git::said(
            Git::Read,
            &self.project.repo,
            &["merge-base", "--is-ancestor", now, checked],
        )
        .await?;
        Ok((!holds.ok).then(|| NotMerged::Moved {
            main: now.to_string(),
            checked: checked.to_string(),
        }))
    }
}
