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
//! first parents holds it ([`git::standing`]). Nothing is tidied as the merge lands, so that nothing after the landing
//! can fail the merge but the read of main: a pull request that still reads open, and the work's branch, are seen to as
//! the ended work lets go ([`Host::end`], `tidied`), where what fails is said and tried again.

use super::api::{Api, Pull, State};
use super::{Branch, Failed, GitHub, Host, NotMerged, Stop, fill};
use crate::git::{self, Standing};
use crate::host::{Pushed, Readied, Ready};
use crate::programs::Git;

/// How a work's merge lands on main: the methods of a project's declaration (`flow::agents::MERGE_METHODS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Method {
    /// One commit with the tree judged, whose one parent is main's head.
    Squash,
    /// One commit with the tree judged, whose parents are main's head and the work's head.
    Merge,
}

impl<A: Api> GitHub<A> {
    /// Merges the work's pull request, the commit `checked` being the commit the check made to be landed and passed:
    /// lands it on main, and gives it. It is a lot of one, made ready, its request kept, pushed and settled.
    pub(super) async fn merge_pull(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        let ready = match self.ready_pull(branch, checked, 0, stop).await? {
            Readied::Landed(commit) => return Ok(commit),
            Readied::Ready(ready) => ready,
        };
        // default: a pull request is what a ready merge on GitHub always has; with none there is no request to keep.
        if let Some((number, url)) = &ready.pull
            && !stop.merge_sent(*number, checked).await
        {
            return Err(NotMerged::Failed(Failed::passing(format!(
                "the engine did not keep the request to merge the pull request {url}, so it was not sent"
            ))));
        }
        // A push whose answer was lost, or that GitHub failed of its own, says nothing of whether it landed: the next
        // round reads main.
        match self.land_lot(std::slice::from_ref(&ready)).await {
            Ok(pushed) => self.settle_pull(&ready, 0, &pushed, stop).await,
            Err(failed) => Err(NotMerged::Failed(failed.said(|why| {
                // default: a merge GitHub made ready always has its pull request; with none, none is named.
                let url = ready.pull.as_ref().map_or("", |(_, url)| url.as_str());
                format!("the push of {checked}, the merge of the pull request {url}: {why}")
            }))),
        }
    }

    /// Makes the merge of the work's pull request ready, `checked` being the commit the check made and passed, on
    /// `beneath` commits of the works before it in its lot: what is read and refused before the request is kept. Main is
    /// read before anything the pull request reads settles a request: a push that landed and whose answer was cut off is
    /// found here, whatever GitHub shows of the pull request.
    pub(super) async fn ready_pull(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        beneath: usize,
        stop: &mut Stop,
    ) -> Result<Readied, NotMerged> {
        self.method()?;
        let (main, name) = (&self.project.main, &branch.place.branch);
        let repo = &self.project.repo;
        // The work's head, which the check judged merged into main: the merge act refuses a head that moved since.
        let head = git::git(Git::Read, repo, &["rev-parse", &branch.place.reference()]).await?;
        let pulls = self.api.pulls(name).await?;
        let now = self.main().await?;
        let standing = git::standing_on(repo, &now, checked, beneath).await?;
        if standing == Standing::Landed {
            // The request that asked to merge `checked` landed, whatever the pull request now reads, and no other did.
            for pull in pulls.iter().filter(|p| p.base == *main) {
                stop.merge_settled(pull.number, checked, true);
                stop.merges_not_landed(pull.number);
            }
            return Ok(Readied::Landed(checked.to_string()));
        }
        // Only a pull request into main can be the work's merge: one merged into another branch put nothing on main.
        // One merged into main whose merge is not found on main was merged by someone else, by GitHub's own merge.
        if let Some(merged) = pulls.iter().find(|p| p.state == State::Merged && p.base == *main) {
            return self.found_merged(merged, &head, stop).map(Readied::Landed);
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
        Ok(Readied::Ready(Ready {
            checked: checked.to_string(),
            head,
            reference: branch.place.reference(),
            pull: Some((open.number, open.url.clone())),
        }))
    }

    /// Settles the merge of the work's pull request once the push of its lot answered: the request is answered; where
    /// it was refused, main is read, and a main that moved fails the merge as moved, which runs the check again.
    pub(super) async fn settle_pull(
        &self,
        ready: &Ready,
        beneath: usize,
        pushed: &Pushed,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        let checked = ready.checked.as_str();
        let (number, url) = match &ready.pull {
            Some((number, url)) => (Some(*number), url.as_str()),
            None => (None, ""),
        };
        let Pushed::Refused(words) = pushed else {
            if let Some(number) = number {
                stop.merge_settled(number, checked, true);
                stop.merges_not_landed(number);
            }
            return Ok(checked.to_string());
        };
        if let Some(number) = number {
            stop.merge_settled(number, checked, false);
        }
        let now = self.main().await?;
        if git::standing_on(&self.project.repo, &now, checked, beneath).await? == Standing::Apart {
            return Err(moved(&now, checked));
        }
        Err(NotMerged::refused(format!(
            "GitHub refused the push of {checked}, the merge of the pull request {url}, to {}: {words}",
            self.project.main
        )))
    }

    /// Lands a lot's merges by one atomic push, never forced: main to the last of them, and, for a squash, each pull
    /// request's branch to its own commit, with the lease that the branch is still at the work's head, so that GitHub
    /// may show each pull request merged, its branch's head then on main. All or none. Gives what GitHub answered; a
    /// failure where the push did not say, or GitHub failed of its own.
    pub(super) async fn land_lot(&self, lot: &[Ready]) -> Result<Pushed, Failed> {
        let method = self.method()?;
        let Some(last) = lot.last() else {
            return Err(Failed::refused("a lot of no merge has nothing to land"));
        };
        self.push_landing(method, lot, &last.checked, None).await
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

    /// Pushes `landing`, the last commit of a lot, to main, never forcing it, and, for a squash, each merge's commit to
    /// its pull request's branch in the same atomic push, with the lease that the branch is at the work's head: all or
    /// none. The answer is GitHub's refusal where it refused a reference, and a failure where the push did not say, or
    /// GitHub failed of its own.
    pub(super) async fn push_landing(
        &self,
        method: Method,
        lot: &[Ready],
        landing: &str,
        base: Option<&str>,
    ) -> Result<Pushed, Failed> {
        let leases: Vec<String> = (lot.iter())
            .map(|ready| format!("--force-with-lease={}:{}", ready.reference, ready.head))
            .collect();
        let to_main = format!("{landing}:refs/heads/{}", self.project.main);
        let to_branches: Vec<String> = (lot.iter())
            .map(|ready| format!("{}:{}", ready.checked, ready.reference))
            .collect();
        let mut args = vec![
            "push",
            "--porcelain",
            "--atomic",
            "--no-verify",
            "--recurse-submodules=no",
        ];
        if method == Method::Squash {
            args.extend(leases.iter().map(String::as_str));
        }
        let expected;
        if let Some(base) = base {
            let beneath = lot.len() - usize::from(lot.last().is_some_and(|r| r.checked == landing));
            if git::standing_on(&self.project.repo, base, landing, beneath).await? != Standing::Next {
                return Err(Failed::refused("The batch does not start on its recorded base."));
            }
            expected = format!("--force-with-lease=refs/heads/{}:{base}", self.project.main);
            args.push(&expected);
        }
        args.push(&self.config.url);
        args.push(&to_main);
        if method == Method::Squash {
            args.extend(to_branches.iter().map(String::as_str));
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

    /// Tidies what the host holds of a work that merged: a pull request that still reads open is closed, saying the
    /// commit `landed`, as GitHub shows a pull request merged only where it saw its head reach main; then the work's
    /// branch is deleted where the project says so. GitHub may see the head reach main between the read of the pull
    /// request and its close, and then refuses the close, the pull request being closed already: one that reads open no
    /// longer is tidied, and only a refusal of a pull request that still reads open fails. With no commit kept, there is
    /// none to say, and the branch alone is deleted.
    pub(super) async fn tidied(&self, branch: &Branch<'_>, landed: Option<&str>) -> Result<(), Failed> {
        if let Some(landed) = landed {
            let pulls = self.api.pulls(&branch.place.branch).await?;
            let main = &self.project.main;
            if let Some(open) = pulls.iter().find(|p| p.state == State::Open && p.base == *main) {
                let comment = fill(&self.config.words.landed, &[("commit", landed)]);
                if let Err(failed) = self.api.close(open.number, &comment).await {
                    let now = self.api.pulls(&branch.place.branch).await;
                    let still_open = match &now {
                        Ok(pulls) => pulls.iter().any(|p| p.number == open.number && p.state == State::Open),
                        // default: a read that fails says nothing of the pull request, so it counts as still open and
                        // the close's own failure is the one given, rather than tidying one that may be open.
                        Err(_) => true,
                    };
                    if still_open {
                        return Err(
                            failed.said(|why| format!("GitHub did not close the pull request {}: {why}", open.url))
                        );
                    }
                }
            }
        }
        (self.delete(branch).await).map_err(|failed| {
            failed.said(|why| format!("GitHub did not delete the branch {}: {why}", branch.place.branch))
        })
    }

    /// A pull request into main read merged, at a head, whose merge is not found on main as the engine lands one: a
    /// person merged it with GitHub's own merge, and no request of the engine's, which each ask to land a commit the
    /// check made, landed. Gives the commit it merged, or why it is not the work's merge: it merged another head than
    /// the work's head `head`, which the check judged.
    fn found_merged(&self, merged: &Pull, head: &str, stop: &mut Stop) -> Result<String, NotMerged> {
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
