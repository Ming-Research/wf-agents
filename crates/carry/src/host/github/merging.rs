//! The merge of a work's pull request on GitHub: a request to merge it in the background, kept before it is sent and
//! followed to the end GitHub gives it. Only what GitHub says of a request settles it: a pull request read open says no
//! more than that nothing had landed when it was read, which is no answer for a request whose answer was cut off and
//! that GitHub may still land. A new request is the question that finds out: GitHub names the request still pending,
//! says the pull request is merged, or takes the new one, and then no earlier request is pending.

use tokio::time::Instant;

use super::api::{Api, Merging, Pull, State};
use super::{Branch, Failed, GitHub, Host, NotMerged, Stop, answered_not_merged, fill};
use crate::git;
use crate::programs::Git;

/// How often a merge request GitHub took is asked about until it has ended. The merge holds its project's turn while
/// it is followed, GitHub gives no time a merge in the background takes, and each look costs a request of the App's
/// limit: a merge GitHub made in the seconds a round of the merge took before is seen done within two.
pub const MERGE_POLL: std::time::Duration = std::time::Duration::from_secs(2);

/// What a round does where the request it followed ended without merging and the pull request is not merged.
#[derive(Clone, Copy)]
enum Then {
    /// Refuses, in GitHub's words: the request was the round's own.
    Refuse,
    /// Goes back and sends a request of its own: the request was another that GitHub named.
    Send,
}

/// Where a round of the merge stands, which bounds it: it sends at most two requests, and follows at most one that
/// GitHub named, so that it ends even where its cell has no line of its history to stop it at.
#[derive(Default)]
struct Round {
    /// Whether the round followed a request that GitHub named in refusing a new one.
    followed_named: bool,
}

impl<A: Api> GitHub<A> {
    /// Merges the work's pull request, the commit `checked` being the commit the check passed: gives the commit the
    /// merge made on main.
    pub(super) async fn merge_pull(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        let mut round = Round::default();
        loop {
            if let Some(commit) = self.merge_round(branch, checked, stop, &mut round).await? {
                return Ok(commit);
            }
        }
    }

    /// One reading of the work's pull requests and, where one is open, one request to merge it: the commit the merge
    /// made, or none where a request that GitHub named ended without merging and the round goes back to send its own.
    async fn merge_round(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        stop: &mut Stop,
        round: &mut Round,
    ) -> Result<Option<String>, NotMerged> {
        let (main, name) = (&self.project.main, &branch.place.branch);
        let pulls = self.api.pulls(name).await?;
        // Only a pull request into main can be the work's merge: one merged into another branch put nothing on main.
        if let Some(merged) = pulls.iter().find(|p| p.state == State::Merged && p.base == *main) {
            return self.found_merged(merged, branch, checked, stop).await.map(Some);
        }
        let Some(open) = pulls.iter().find(|p| p.state == State::Open) else {
            // A pull request that is closed and not merged is merged by no request sent before.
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
        let now = self.main().await?;
        if let Some(moved) = self.moved_past(&now, checked).await? {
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
        // Titled as GitHub titles a squash by default, with the pull request's number, whatever the method.
        let number = open.number.to_string();
        let title = fill(
            &self.config.words.merged,
            &[("name", &self.title(branch)), ("number", &number)],
        );
        let method = &self.config.merge_method;
        let message = self.message(branch, &now, checked).await?;
        // The request is kept before it is sent: one the engine did not keep is not sent, so that a request in flight is
        // always known to be.
        if !stop.merge_sent(open.number, checked).await {
            return Err(NotMerged::Failed(Failed::passing(format!(
                "the engine did not keep the request to merge the pull request {}, so it was not sent",
                open.url
            ))));
        }
        let asked = self.api.merge(open.number, checked, method, &title, &message).await;
        let said = match asked {
            Ok(said) => said,
            Err(failed) => {
                // An answer that is cut off, a fault of the host's own or a command that did not end says nothing of
                // whether it merged, so it settles nothing: a later request finds out.
                if answered_not_merged(&failed) {
                    stop.merge_settled(open.number, checked, false);
                }
                let failed = failed.said(|why| format!("GitHub did not merge the pull request {}: {why}", open.url));
                return Err(NotMerged::Failed(failed));
            }
        };
        let place = (open, branch, checked);
        match said {
            Merging::Accepted { uuid } => match self.followed(open, &uuid).await? {
                Merging::Merged { commit } => {
                    // A pull request merges once, and this request merged it: no earlier request did.
                    stop.merge_settled(open.number, checked, true);
                    stop.merges_not_landed(open.number);
                    self.delete(branch).await?;
                    Ok(Some(commit))
                }
                ended => {
                    self.ended_without_merge(ended, checked, place, (stop, Then::Refuse))
                        .await
                }
            },
            Merging::Pending { uuid, head } => {
                // GitHub did not take this request: another of the pull request is pending.
                stop.merge_settled(open.number, checked, false);
                if round.followed_named {
                    return Err(NotMerged::Failed(Failed::passing(format!(
                        "GitHub names a pending request to merge the pull request {} again, after the one it named \
                         ended: the next round follows it",
                        open.url
                    ))));
                }
                round.followed_named = true;
                match self.followed(open, &uuid).await? {
                    // What merged the pull request is the request GitHub named, at its head: the pull request is read
                    // again for the head it was merged at.
                    Merging::Merged { .. } => self.reread_merged(open, (branch, checked), stop).await.map(Some),
                    ended => self.ended_without_merge(ended, &head, place, (stop, Then::Send)).await,
                }
            }
            Merging::Merged { .. } => {
                // GitHub says the pull request was merged before this request: this request merged nothing, and the one
                // that did is the pull request's, as it reads.
                stop.merge_settled(open.number, checked, false);
                self.reread_merged(open, (branch, checked), stop).await.map(Some)
            }
            Merging::Enqueued => {
                stop.merge_settled(open.number, checked, false);
                Err(NotMerged::refused(queued(open)))
            }
            Merging::Failed { why } => {
                stop.merge_settled(open.number, checked, false);
                Err(NotMerged::refused(format!(
                    "GitHub did not merge the pull request {}: {why}",
                    open.url
                )))
            }
        }
    }

    /// A pull request into main read merged, at a head: the latest request that asked to merge that head landed, where
    /// one has no answer. Gives the commit it merged, once its branch is deleted, or why it is not the work's merge.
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

    /// GitHub said the pull request is merged: reads it once more, and finds it merged, as [`GitHub::found_merged`]
    /// takes it, or fails in passing where it still reads open, so that the next round reads it again. It sends no
    /// request after that answer.
    async fn reread_merged(
        &self,
        open: &Pull,
        (branch, checked): (&Branch<'_>, &str),
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        let main = &self.project.main;
        let pulls = self.api.pulls(&branch.place.branch).await?;
        match pulls.iter().find(|p| p.state == State::Merged && p.base == *main) {
            Some(merged) => self.found_merged(merged, branch, checked, stop).await,
            None => Err(NotMerged::Failed(Failed::passing(format!(
                "GitHub says the pull request {} is merged, and it reads open: the next round reads it again",
                open.url
            )))),
        }
    }

    /// The request that was followed, the one that asked to merge `head`, ended and not as merged. Where GitHub says it
    /// failed, that request is answered as not landed, and the pull request is read again before any other request with
    /// no answer is said not to have landed, as an earlier request whose answer was cut off may have landed and be shown
    /// merged only now. A pull request found merged is merged, and its commit is given. One not merged leaves no
    /// request pending: where main moved, the check is to be taken again; else the round refuses in GitHub's words
    /// ([`Then::Refuse`]) or gives none, to go back and send a request of its own ([`Then::Send`]). An end in a queue
    /// says nothing of the request.
    async fn ended_without_merge(
        &self,
        ended: Merging,
        head: &str,
        (open, branch, checked): (&Pull, &Branch<'_>, &str),
        (stop, then): (&mut Stop, Then),
    ) -> Result<Option<String>, NotMerged> {
        let Merging::Failed { why } = ended else {
            return Err(NotMerged::refused(queued(open)));
        };
        // GitHub's own word on the request it followed.
        stop.merge_settled(open.number, head, false);
        let main = &self.project.main;
        let pulls = self.api.pulls(&branch.place.branch).await?;
        if let Some(merged) = pulls.iter().find(|p| p.state == State::Merged && p.base == *main) {
            return self.found_merged(merged, branch, checked, stop).await.map(Some);
        }
        stop.merges_not_landed(open.number);
        let now = self.main().await?;
        if let Some(moved) = self.moved_past(&now, checked).await? {
            return Err(moved);
        }
        match then {
            Then::Send => Ok(None),
            Then::Refuse => Err(NotMerged::refused(format!(
                "GitHub did not merge the pull request {}: {why}",
                open.url
            ))),
        }
    }

    /// Follows a request GitHub took, looking at it every [`Config::merge_poll`](super::Config::merge_poll), to the end
    /// GitHub gives it: merged, in a queue or failed. Fails in passing where it has not ended in
    /// [`Config::merge_follow_limit`](super::Config::merge_follow_limit): the request is left as it is, and the next
    /// round finds it pending.
    async fn followed(&self, open: &Pull, uuid: &str) -> Result<Merging, NotMerged> {
        let (poll, limit) = (self.config.merge_poll, self.config.merge_follow_limit);
        let began = Instant::now();
        loop {
            tokio::time::sleep(poll).await;
            match self.api.merge_result(open.number, uuid).await? {
                Merging::Pending { .. } | Merging::Accepted { .. } => {}
                ended => return Ok(ended),
            }
            if began.elapsed() >= limit {
                return Err(NotMerged::Failed(Failed::passing(format!(
                    "GitHub has not ended the request to merge the pull request {} in {} seconds: the next round \
                     follows it",
                    open.url,
                    limit.as_secs()
                ))));
            }
        }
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

/// Why the engine does not take a pull request GitHub put in a merge queue as its merge.
fn queued(open: &Pull) -> String {
    format!(
        "the pull request {} is in a merge queue, which the engine did not ask for: it merges the pull request directly",
        open.url
    )
}
