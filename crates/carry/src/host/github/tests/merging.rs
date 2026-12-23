//! What the GitHub host tells the engine of the merge it lands on main by a push of its own: the request is kept before
//! it is sent, and only what main holds settles it, so that a push whose answer was lost is found landed by the next
//! round whatever GitHub shows of the pull request, and a request is said not to have landed only where GitHub refused
//! its push or the pull request was closed with nothing of it on main.

use std::path::PathBuf;

use super::super::api::State;
use super::*;

/// What a loop that keeps every request it is told of, or none, was told of the merge, in the order it was told.
type Told = Vec<engine::Event>;

/// The loop a round's stop tells: it answers each request it is asked to keep as `keeps` says, and gathers what it is
/// told, which it gives once every sender of its channel is gone. A request put to it must be asked while main in the
/// bare repository on GitHub is still `before`: a request is kept before it is sent.
fn loop_that(keeps: bool, bare: PathBuf, before: String) -> (service::RoundReply, tokio::task::JoinHandle<Told>) {
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let told = tokio::spawn(async move {
        let mut told = Vec::new();
        while let Some(message) = said.recv().await {
            match message {
                service::Message::HappenedAndKept { event, kept, .. } => {
                    let main = run(&bare, &["rev-parse", "main"]);
                    assert_eq!(main, before, "a request was sent before it was kept");
                    told.push(event);
                    // default: a stop that no longer waits has nothing to be told.
                    let _ = kept.send(keeps);
                }
                service::Message::Happened { event, .. } => told.push(event),
                _ => {}
            }
        }
        told
    });
    (reply, told)
}

/// Merges the commit the check passed, as a round of the engine's act does, its stop telling a loop that keeps every
/// request or none: what the merge came to, and what the loop was told.
async fn merged_told(hub: &Hub, checked: &str, keeps: bool) -> (Result<String, NotMerged>, Told) {
    let (reply, told) = loop_that(keeps, hub.github().bare.clone(), hub.main_on_github());
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let merged = hub.host.merge(&branch(&place), Some(checked), &mut stop).await;
    drop(stop);
    drop(reply);
    (merged, told.await.expect("the loop ends"))
}

/// A hub whose work was checked: its pull request open at the work's head, and the commit the check made to be landed
/// passed. Gives the hub, the work's head, the commit checked and the pull request.
async fn checked() -> (Hub, String, String, u64) {
    checked_on(Hub::new()).await
}

/// A hub as [`checked`] makes it, made from the hub given, which may be one whose host deletes the branch after a merge.
async fn checked_on(hub: Hub) -> (Hub, String, String, u64) {
    let head = hub.committed().await;
    let checked = hub.landing().await;
    hub.green(&checked);
    hub.verdict(&checked).await.unwrap().unwrap();
    let pull = hub.github().pull_requests()[0].number;
    (hub, head, checked, pull)
}

fn sent(pull: u64, checked: &str) -> engine::Event {
    engine::Event::MergeSent {
        pull,
        checked: checked.to_string(),
    }
}

fn settled(pull: u64, checked: &str, landed: bool) -> engine::Event {
    engine::Event::MergeSettled {
        pull,
        checked: checked.to_string(),
        landed,
    }
}

fn not_landed(pull: u64) -> engine::Event {
    engine::Event::MergesNotLanded { pull }
}

/// Who wrote and who committed the commit, in the bare repository on GitHub, as `<author>|<committer>`.
fn by(hub: &Hub, commit: &str) -> String {
    run(
        &hub.github().bare,
        &["log", "-1", "--format=%an <%ae>|%cn <%ce>", commit],
    )
}

/// The tree of the commit, in the bare repository on GitHub.
fn tree(hub: &Hub, commit: &str) -> String {
    run(&hub.github().bare, &["rev-parse", &format!("{commit}^{{tree}}")])
}

// The request is kept before it is sent, and the push that lands it settles it: the request is said landed, with every
// earlier one with no answer said not to have, in that order. What lands is the very commit the check made and judged,
// by the installation's identity whatever the repository is configured with since, main's head before its one parent
// and the work's head's tree its tree, main having not moved; the pull request's branch is moved to it in the same
// push. Fails where the merge makes a commit of its own, where the request is sent before it is kept, or where a
// success is not said.
#[tokio::test]
async fn a_merge_request_is_kept_before_it_is_sent_and_a_push_that_lands_the_checked_commit_settles_it_as_landed() {
    let (hub, head, checked, pull) = checked().await;
    let before = hub.main_on_github();
    // The repository is configured as someone else since the work's commits were made.
    let repo = &hub.repo.project.repo;
    run(repo, &["config", "user.name", "Someone"]);
    run(repo, &["config", "user.email", "someone@example.com"]);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert_eq!(merged, Ok(checked.clone()));
    assert_eq!(
        told,
        [sent(pull, &checked), settled(pull, &checked, true), not_landed(pull)]
    );
    assert_eq!(hub.main_on_github(), checked, "main is at the commit checked");
    let identity = hub.repo.project.identity.get().written();
    assert_eq!(by(&hub, &checked), format!("{identity}|{identity}"));
    let parents = run(&hub.github().bare, &["rev-parse", &format!("{checked}^@")]);
    assert_eq!(parents, before, "main's head before is its one parent");
    assert_eq!(tree(&hub, &checked), tree(&hub, &head), "the tree judged");
    let said = run(&hub.github().bare, &["log", "-1", "--format=%s", &checked]);
    assert_eq!(
        said,
        fill(
            &words().merged,
            &[("name", "Greet the user"), ("number", &pull.to_string())]
        )
    );
    assert!(said.contains(&format!("PR{pull}")), "{said}");
    assert_eq!(
        hub.pushed(),
        checked,
        "the pull request's branch is at the commit that landed"
    );
}

// A request the engine did not keep is not sent: a loop that keeps none, or that has ended, leaves main on GitHub as it
// was, and the round fails in passing. Fails where the push goes out whatever the loop answered.
#[tokio::test]
async fn a_merge_request_the_engine_did_not_keep_is_not_sent() {
    let (hub, _, checked, _) = checked().await;
    let before = hub.main_on_github();
    let (merged, _) = merged_told(&hub, &checked, false).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("it merged without keeping the request: {merged:?}");
    };
    assert_eq!(failed.kind, Some(Failure::Passing), "{failed:?}");
    assert_eq!(hub.main_on_github(), before, "the merge was pushed");
    // A loop that has ended keeps nothing.
    let (to, said) = tokio::sync::mpsc::unbounded_channel();
    drop(said);
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let merged = hub.host.merge(&branch(&place), Some(&checked), &mut stop).await;
    assert!(matches!(merged, Err(NotMerged::Failed(_))), "{merged:?}");
    assert_eq!(hub.main_on_github(), before, "the merge was pushed");
}

// A push GitHub refuses settles the request as not landed, the push being atomic; a fault of GitHub's own, and a push
// cut off before GitHub answered, say nothing of whether it landed and leave the request with no answer. Fails where
// either of those is settled, or where a refusal is not.
#[tokio::test]
async fn only_a_push_github_refuses_settles_the_request_as_not_landed() {
    let (hub, _, checked, pull) = checked().await;
    hub.github().refuse_pushes("At least 1 approving review is required");
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(merged.is_err());
    assert_eq!(
        told,
        [sent(pull, &checked), settled(pull, &checked, false)],
        "a refusal is an answer"
    );
    hub.github().refuse_pushes("error: unable to write file objects/ab/cd");
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(
        matches!(merged, Err(NotMerged::Failed(ref f)) if f.kind == Some(Failure::Held)),
        "{merged:?}"
    );
    assert_eq!(told, [sent(pull, &checked)], "a fault of GitHub's says nothing");
    hub.github().cut_next_push(false);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(
        matches!(merged, Err(NotMerged::Failed(ref f)) if f.kind == Some(Failure::Passing)),
        "{merged:?}"
    );
    assert_eq!(told, [sent(pull, &checked)], "a push cut off says nothing");
}

/// A push that landed and whose answer was lost, GitHub showing the pull request as `state` after it: the next round,
/// after main moved on by another commit, finds the commit checked on main's line of first parents and settles it as
/// landed with no second push. Gives the hub, the pull request and the commit that landed.
async fn landed_with_its_answer_lost(state: State) -> (Hub, u64, String) {
    let (hub, _, checked, pull) = checked().await;
    hub.github().reaches(state);
    hub.github().cut_next_push(true);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(
        matches!(merged, Err(NotMerged::Failed(ref f)) if f.kind == Some(Failure::Passing)),
        "{merged:?}"
    );
    assert_eq!(told, [sent(pull, &checked)], "a push cut off says nothing");
    assert_eq!(hub.main_on_github(), checked, "it landed");
    let moved = hub.github().moves_main();
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert_eq!(merged, Ok(checked.clone()));
    assert_eq!(told, [settled(pull, &checked, true), not_landed(pull)]);
    assert_eq!(hub.main_on_github(), moved, "it was pushed again");
    (hub, pull, checked)
}

// A push that landed and whose answer was lost is found by the next round on main and settled as landed, GitHub showing
// the pull request merged. Fails where the round pushes again, or where the merge is looked for at main's head and not
// on main's line of first parents.
#[tokio::test]
async fn a_push_that_landed_and_whose_answer_was_lost_is_settled_as_landed_from_main_with_the_pull_request_merged() {
    let (hub, _, _) = landed_with_its_answer_lost(State::Merged).await;
    assert_eq!(hub.github().closed_with(), Vec::new());
}

// As above, GitHub showing the pull request closed and not merged, which settles nothing while main holds the push.
// Fails where what the pull request reads settles the request.
#[tokio::test]
async fn a_push_that_landed_and_whose_answer_was_lost_is_settled_as_landed_from_main_with_the_pull_request_closed() {
    let (hub, _, _) = landed_with_its_answer_lost(State::Closed).await;
    assert_eq!(hub.github().closed_with(), Vec::new());
}

/// Lets go of what the host holds for the hub's work, which merged as `landed`.
async fn let_go(hub: &Hub, landed: &str) -> Result<(), String> {
    let ended = Ended::Merged(Some(landed.to_string()));
    hub.host.end(&branch(&hub.place()), ended).await
}

/// A hub whose work was checked, its project deleting the branch of a merge, and merged: GitHub shows the pull request
/// still open, and the merge tidied nothing of it. Gives the hub, the commit that landed and the pull request.
async fn merged_and_untidied() -> (Hub, String, u64) {
    let (hub, _, checked, pull) = checked_on(Hub::new().with(|config| config.delete_branch = true)).await;
    hub.github().reaches(State::Open);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert_eq!(merged, Ok(checked.clone()));
    assert_eq!(
        told,
        [sent(pull, &checked), settled(pull, &checked, true), not_landed(pull)]
    );
    assert_eq!(hub.github().closed_with(), Vec::new(), "the merge closes nothing");
    assert!(
        !hub.deleted().contains(&hub.place().branch),
        "the merge deletes no branch"
    );
    (hub, checked, pull)
}

// As above, GitHub showing the pull request still open, which is closed, saying the commit that landed, as the merged
// work lets go. Fails where an open pull request is left open, or settles the request.
#[tokio::test]
async fn a_push_that_landed_and_whose_answer_was_lost_is_settled_as_landed_from_main_and_its_open_pull_request_closed()
{
    let (hub, pull, landed) = landed_with_its_answer_lost(State::Open).await;
    let_go(&hub, &landed).await.expect("it lets go");
    let closed = vec![(pull, fill(&words().landed, &[("commit", &landed)]))];
    assert_eq!(hub.github().closed_with(), closed);
}

// The request landed and the branch cannot be deleted: the merge is given all the same, and letting go says why, to be
// asked again, when the branch is deleted. Fails where the deletion fails the merge, or its failure is not said.
#[tokio::test]
async fn a_branch_that_cannot_be_deleted_fails_letting_go_and_not_the_merge() {
    let (hub, landed, pull) = merged_and_untidied().await;
    hub.github().refuse_deletes("HTTP 500: Internal Server Error");
    let why = let_go(&hub, &landed).await.expect_err("the deletion fails");
    assert!(
        why.contains("did not delete the branch") && why.contains("HTTP 500"),
        "{why}"
    );
    hub.github().mends();
    let_go(&hub, &landed).await.expect("it lets go");
    assert!(hub.deleted().contains(&hub.place().branch));
    assert_eq!(hub.github().closed_with().first().map(|c| c.0), Some(pull));
}

// GitHub saw the work's head reach main between the read of the pull request and its close, and refused the close as
// the pull request was closed already (work 683: "HTTP 422 ... This issue was closed by another request"). The pull
// request, read again, is no longer open: there is nothing left to close, and the branch is deleted. Fails where that
// refusal fails letting go.
#[tokio::test]
async fn a_pull_request_github_closed_itself_between_the_read_and_the_close_is_tidied() {
    let (hub, landed, _) = merged_and_untidied().await;
    hub.github().refuse_closes(
        "HTTP 422: Validation Failed; This issue was closed by another request. Reload it and try again.",
        State::Merged,
    );
    let_go(&hub, &landed).await.expect("it lets go");
    let asked = hub.github().asked();
    assert!(
        (asked.iter()).any(|a| matches!(a, Asked::Close { .. })),
        "the close was asked"
    );
    assert!(hub.deleted().contains(&hub.place().branch), "the branch was deleted");
}

// A close that GitHub refuses of a pull request that still reads open fails letting go, saying why, and deletes no
// branch: only the refusal of a pull request that is no longer open is no fault. Fails where any refusal of the close
// is let pass.
#[tokio::test]
async fn a_close_github_refuses_of_a_pull_request_still_open_fails_letting_go() {
    let (hub, landed, _) = merged_and_untidied().await;
    hub.github().refuse_closes("HTTP 403: Forbidden", State::Open);
    let why = let_go(&hub, &landed).await.expect_err("the close fails");
    assert!(why.contains("HTTP 403: Forbidden"), "{why}");
    assert!(why.contains("did not close the pull request"), "{why}");
    assert!(
        !hub.deleted().contains(&hub.place().branch),
        "the branch of a pull request left open is not deleted"
    );
}

// A close GitHub refuses, followed by a read of the pull requests that fails, tells nothing of whether the pull request
// is still open: letting go fails with the close's words and deletes no branch, and asked again, once GitHub answers,
// finds it merged and deletes the branch. Fails where a read that fails reads the pull request as no longer open and
// lets a refusal pass.
#[tokio::test]
async fn a_close_github_refuses_followed_by_a_read_that_fails_fails_letting_go_with_the_closes_words() {
    let (hub, landed, _) = merged_and_untidied().await;
    hub.github().refuse_closes(
        "HTTP 422: Validation Failed; This issue was closed by another request. Reload it and try again.",
        State::Merged,
    );
    hub.github().refuse_reads_after_a_refused_close("HTTP 502: Bad Gateway");
    let why = let_go(&hub, &landed).await.expect_err("the close fails");
    assert!(why.contains("closed by another request"), "{why}");
    assert!(why.contains("did not close the pull request"), "{why}");
    assert!(
        !hub.deleted().contains(&hub.place().branch),
        "the branch of a pull request that may be open is not deleted"
    );
    hub.github().mends();
    let_go(&hub, &landed).await.expect("it lets go");
    assert!(hub.deleted().contains(&hub.place().branch));
}

// The pull request was closed on GitHub, as the owner does to keep a request in doubt from merging, and nothing of the
// work is on main: the next round reads it closed and not merged, so no request of it landed. Fails where a closed pull
// request settles nothing.
#[tokio::test]
async fn every_request_with_no_answer_is_settled_as_not_landed_by_the_next_round_that_finds_the_pull_request_closed() {
    let (hub, _, checked, pull) = checked().await;
    hub.github().cut_next_push(false);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(merged.is_err());
    assert_eq!(told, [sent(pull, &checked)]);
    hub.github().close(pull);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(merged.is_err(), "a closed pull request is not merged");
    assert_eq!(told, [not_landed(pull)]);
}

// A push cut off before GitHub took it leaves the request with no answer, and the next round finds nothing of it on
// main and lands its own, which says the earlier request did not land. Fails where the earlier request is left with no
// answer, or the round does not push.
#[tokio::test]
async fn a_push_lost_before_github_took_it_is_settled_as_not_landed_by_the_round_that_lands() {
    let (hub, _, checked, pull) = checked().await;
    let before = hub.main_on_github();
    hub.github().cut_next_push(false);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(merged.is_err());
    assert_eq!(told, [sent(pull, &checked)]);
    assert_eq!(hub.main_on_github(), before, "nothing landed");
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert_eq!(merged, Ok(checked.clone()));
    assert_eq!(hub.main_on_github(), checked);
    assert_eq!(
        told,
        [sent(pull, &checked), settled(pull, &checked, true), not_landed(pull)]
    );
}

// Main moved on GitHub after the round read it and before its push came: GitHub refuses the push, which moves nothing,
// the request is settled as not landed, and the round says main moved, found by its own read of main and not by
// GitHub's words, so that the work is checked again. Fails where the refusal is said in GitHub's words, where it settles
// nothing, or where the pull request's branch moved without main.
#[tokio::test]
async fn a_push_refused_as_main_moved_meanwhile_is_not_landed_and_says_main_moved() {
    let (hub, head, checked, pull) = checked().await;
    let moved = hub.github().moves_main_as_the_next_push_comes();
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert_eq!(
        merged,
        Err(NotMerged::Moved {
            main: moved.clone(),
            checked: checked.clone()
        })
    );
    assert_eq!(told, [sent(pull, &checked), settled(pull, &checked, false)]);
    assert_eq!(hub.main_on_github(), moved);
    assert_eq!(hub.pushed(), head, "the pull request's branch moved");
}

// The commit checked lands only where main's head is its first parent, and nothing is sent otherwise: main moved on
// GitHub since the check, or the commit is no commit made to be landed, as the branch's head with main merged in that a
// check of an earlier engine passed. Either is refused as a main that moved, so that the work is checked again, with
// main and the pull request's branch as they were. Fails where a commit main merely holds as an ancestor is pushed.
#[tokio::test]
async fn a_commit_whose_first_parent_is_not_mains_head_is_not_pushed_and_says_main_moved() {
    let (hub, head, checked, _) = checked().await;
    let moved = hub.github().moves_main();
    let (merged, told) = merged_told(&hub, &checked, true).await;
    let main_moved = NotMerged::Moved {
        main: moved.clone(),
        checked: checked.clone(),
    };
    assert_eq!(merged, Err(main_moved));
    assert!(told.is_empty(), "a request was sent: {told:?}");
    // The branch's head with main merged in, its first parent the work's own commit.
    let repo = &hub.repo.project.repo;
    let tree = run(repo, &["rev-parse", &format!("{checked}^{{tree}}")]);
    let message = "Merge main into the work's branch";
    let earlier = run(repo, &["commit-tree", &tree, "-p", &head, "-p", &moved, "-m", message]);
    let (merged, told) = merged_told(&hub, &earlier, true).await;
    let not_landed = NotMerged::Moved {
        main: moved.clone(),
        checked: earlier,
    };
    assert_eq!(merged, Err(not_landed));
    assert!(told.is_empty(), "a request was sent: {told:?}");
    assert_eq!(hub.main_on_github(), moved);
    assert_eq!(hub.pushed(), head, "the pull request's branch moved");
}

// A commit main holds only as the second parent of a merge of its own did not land: the merge an earlier engine landed
// by the method `merge` held the work's head it checked so. Its standing is a main that moved, and nothing is sent.
// Fails where any commit main holds is taken as landed.
#[tokio::test]
async fn a_commit_main_holds_only_as_a_later_parent_is_not_taken_as_landed() {
    let (hub, head, _, _) = checked().await;
    hub.github().reaches(State::Open);
    let before = hub.main_on_github();
    let repo = &hub.repo.project.repo;
    let tree = run(repo, &["rev-parse", &format!("{head}^{{tree}}")]);
    let earlier = run(
        repo,
        &["commit-tree", &tree, "-p", &before, "-p", &head, "-m", "Greet the user"],
    );
    let bare = hub.github().bare.display().to_string();
    run(repo, &["push", "-q", &bare, &format!("{earlier}:refs/heads/main")]);
    let (merged, told) = merged_told(&hub, &head, true).await;
    let not_landed = NotMerged::Moved {
        main: earlier.clone(),
        checked: head,
    };
    assert_eq!(merged, Err(not_landed));
    assert!(told.is_empty(), "a request was sent: {told:?}");
    assert_eq!(hub.main_on_github(), earlier);
}

// A pull request merged by a person at another head than the work's answers every request of the engine's as not
// landed, said before the round refuses it, as none put on main the commit it asked to land. Fails where the refusal
// comes before the answer, which leaves a request with no answer.
#[tokio::test]
async fn a_pull_request_merged_at_another_head_answers_the_requests_as_not_landed_before_the_round_refuses() {
    let (hub, _, checked, pull) = checked().await;
    hub.github().cut_next_push(false);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(merged.is_err());
    assert_eq!(told, [sent(pull, &checked)]);
    hub.github().merged_by_a_person(pull, "c0ffee");
    let (merged, told) = merged_told(&hub, &checked, true).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("{merged:?}");
    };
    assert!(failed.why.contains("was merged at c0ffee, not at"), "{failed:?}");
    assert_eq!(told, [not_landed(pull)]);
}

// A project that merges by merge lands the very commit the check made and judged, whose parents are main's head before
// and the work's head, with the tree judged, and leaves the pull request's branch where it was, as main then holds its
// head. Its push's answer lost and main moved on by another commit, the next round finds that commit on main's line of
// first parents and settles it as landed, pushing nothing. Fails where the merge makes a commit of its own, the commit
// has one parent, the branch is moved, or a second merge is pushed.
#[tokio::test]
async fn a_merge_by_the_merge_method_lands_the_checked_commit_of_two_parents_and_leaves_the_branch_where_it_was() {
    let hub = Hub::new().with(|config| config.merge_method = "merge".to_string());
    let (hub, head, checked, pull) = checked_on(hub).await;
    let before = hub.main_on_github();
    let parents = run(&hub.github().bare, &["rev-parse", &format!("{checked}^@")]);
    assert_eq!(parents, format!("{before}\n{head}"));
    hub.github().cut_next_push(true);
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert!(
        matches!(merged, Err(NotMerged::Failed(ref f)) if f.kind == Some(Failure::Passing)),
        "{merged:?}"
    );
    assert_eq!(told, [sent(pull, &checked)], "a push cut off says nothing");
    assert_eq!(hub.main_on_github(), checked);
    let identity = hub.repo.project.identity.get().written();
    assert_eq!(by(&hub, &checked), format!("{identity}|{identity}"));
    assert_eq!(hub.pushed(), head, "the pull request's branch moved");
    let moved = hub.github().moves_main();
    let (merged, told) = merged_told(&hub, &checked, true).await;
    assert_eq!(merged, Ok(checked.clone()));
    assert_eq!(told, [settled(pull, &checked, true), not_landed(pull)]);
    assert_eq!(hub.main_on_github(), moved, "a second merge was pushed");
}
