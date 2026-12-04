//! What the GitHub host tells the engine of the merge request it sends: it is kept before it is sent, and what comes of
//! it is said once the host knows for certain, so that a work whose request has no sure answer is known to be in doubt.
//! A request is merged in the background and followed to the end GitHub gives it; a pull request read open settles no
//! request, and a request whose answer was cut off is found by the next, which GitHub answers with the pending one.

use super::super::fake::{Fate, Put};
use super::*;

/// What a loop that keeps every request it is told of, or none, was told of the merge, in the order it was told.
type Told = Vec<engine::Event>;

/// The loop a round's stop tells: it answers each request it is asked to keep as `keeps` says, and gathers what it is
/// told, which it gives once every sender of its channel is gone. A request put to it must be asked before the host
/// has been asked to merge more than once for each request kept before it, besides the `asked_before` it had: a request
/// is kept before it is sent.
fn loop_that(
    keeps: bool,
    host: Arc<GitHub<Fake>>,
    asked_before: usize,
) -> (service::RoundReply, tokio::task::JoinHandle<Told>) {
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let told = tokio::spawn(async move {
        let mut told = Vec::new();
        let mut kept_before = 0;
        while let Some(message) = said.recv().await {
            match message {
                service::Message::HappenedAndKept { event, kept, .. } => {
                    assert_eq!(
                        merges_asked_of(&host),
                        asked_before + kept_before,
                        "a request was sent before it was kept"
                    );
                    kept_before += usize::from(keeps);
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
    let (reply, told) = loop_that(keeps, hub.host.clone(), merges_asked(hub));
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let merged = hub.host.merge(&branch(&place), Some(checked), &mut stop).await;
    drop(stop);
    drop(reply);
    (merged, told.await.expect("the loop ends"))
}

/// A hub whose work was checked, so that its pull request is open at the commit checked.
async fn checked() -> (Hub, String, u64) {
    checked_on(Hub::new()).await
}

/// A hub as [`checked`] makes it, made from the hub given, which may be one whose host deletes the branch after a merge.
async fn checked_on(hub: Hub) -> (Hub, String, u64) {
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let pull = hub.github().pull_requests()[0].number;
    (hub, head, pull)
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

fn merges_asked(hub: &Hub) -> usize {
    merges_asked_of(&hub.host)
}

fn merges_asked_of(host: &GitHub<Fake>) -> usize {
    (host.api.asked().into_iter())
        .filter(|a| matches!(a, Asked::Merge { .. }))
        .count()
}

// The request is kept before it is sent, and what GitHub says of it settles it: the pull request read open settles
// nothing, the request is kept, and the request that merged is said landed, with every earlier one with no answer said
// not to have, in that order. Fails where the request is sent without being kept, where the pull request read open
// settles a request, or where a success is not said.
#[tokio::test]
async fn a_merge_request_is_kept_before_it_is_sent_and_a_success_settles_it_as_landed() {
    let (hub, head, pull) = checked().await;
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("it merges");
    assert_eq!(told, [sent(pull, &head), settled(pull, &head, true), not_landed(pull)]);
}

// A request the engine did not keep is not sent: a loop that keeps none, or that has ended, leaves the host asked to
// merge nothing, and the round fails in passing. Fails where the request goes out whatever the loop answered.
#[tokio::test]
async fn a_merge_request_the_engine_did_not_keep_is_not_sent() {
    let (hub, head, _) = checked().await;
    let (merged, _) = merged_told(&hub, &head, false).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("it merged without keeping the request: {merged:?}");
    };
    assert_eq!(failed.kind, Some(Failure::Passing), "{failed:?}");
    assert_eq!(merges_asked(&hub), 0, "the host was asked to merge");
    // A loop that has ended keeps nothing.
    let (to, said) = tokio::sync::mpsc::unbounded_channel();
    drop(said);
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let merged = hub.host.merge(&branch(&place), Some(&head), &mut stop).await;
    assert!(matches!(merged, Err(NotMerged::Failed(_))), "{merged:?}");
    assert_eq!(merges_asked(&hub), 0, "the host was asked to merge");
}

// An answer that says it did not merge settles the request as not landed; an answer cut off, a fault of the host's own
// and a command that did not end say nothing of it, and leave it with no answer. Fails where any of the three is
// settled either way, or where a refusal is not.
#[tokio::test]
async fn only_an_answer_that_says_it_did_not_merge_settles_the_request_as_not_landed() {
    let (hub, head, pull) = checked().await;
    hub.github().refuse_merges("HTTP 422: Validation Failed");
    let (merged, told) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err());
    assert_eq!(
        told,
        [sent(pull, &head), settled(pull, &head, false)],
        "a refusal is an answer"
    );
    for words in [
        "HTTP 502: Bad Gateway",
        "gh api PUT repos/o/r/pulls/1/merge-async did not end within 120 seconds, and was stopped",
    ] {
        hub.github().refuse_merges(words);
        let (merged, told) = merged_told(&hub, &head, true).await;
        assert!(merged.is_err());
        assert_eq!(
            told,
            [sent(pull, &head)],
            "{words}: it says nothing of whether it merged"
        );
    }
}

// A request that was sent and has no answer is settled by the next round's read of the pull request: found merged, the
// request landed, though the round that sent it never heard, and no other request of the pull request did. Fails where
// the next round finds the merge made and settles nothing.
#[tokio::test]
async fn a_request_with_no_answer_is_settled_as_landed_by_the_next_round_that_finds_the_pull_request_merged() {
    let (hub, head, pull) = checked().await;
    hub.github().refuse_merges("HTTP 502: Bad Gateway");
    let (merged, _) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err());
    // It landed all the same, and the next round finds it.
    hub.github().merged_by_a_person(pull, &head);
    hub.github().refuse_merges("not asked again");
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("the merge is found made");
    assert_eq!(told, [settled(pull, &head, true), not_landed(pull)]);
}

// The request landed and the branch could not be deleted after it: the round fails, and the request is settled as
// landed before the failure, so that a cancel meeting the run left open is refused. Fails where the answer is said only
// once the branch is deleted, which leaves the request with no answer, or as not landed.
#[tokio::test]
async fn a_request_that_landed_is_settled_as_landed_before_the_branch_is_deleted_and_the_deletion_fails() {
    let (hub, head, pull) = checked_on(Hub::new().with(|config| config.delete_branch = true)).await;
    hub.github().refuse_deletes("HTTP 500: Internal Server Error");
    let (merged, told) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err(), "the deletion failed the round");
    assert!(
        (hub.github().asked().iter()).any(|a| matches!(a, Asked::Delete(_))),
        "the deletion was asked"
    );
    assert_eq!(told, [sent(pull, &head), settled(pull, &head, true), not_landed(pull)]);
}

// A request that is sent and never answered is left as it is when the round is stopped, as a round stopped at its line
// is: the request is kept and nothing settles it, so that a cancel is refused until a later round learns from GitHub
// what became of it. Fails where a stopped request is settled either way.
#[tokio::test]
async fn a_merge_request_never_answered_is_kept_and_left_with_no_answer_where_the_round_is_dropped() {
    let (hub, head, pull) = checked().await;
    hub.github().hang_merges();
    let (reply, told) = loop_that(true, hub.host.clone(), merges_asked(&hub));
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let branch = branch(&place);
    // The round is dropped once the request is asked, as the limit of its act drops it.
    tokio::select! {
        _ = hub.host.merge(&branch, Some(&head), &mut stop) => panic!("a request left unanswered ended"),
        () = async {
            while merges_asked(&hub) == 0 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        } => {}
    }
    drop(stop);
    drop(reply);
    let told = told.await.expect("the loop ends");
    assert_eq!(told, [sent(pull, &head)]);
}

// The pull request was closed on GitHub, as the owner does to keep a request in doubt from merging: the next round
// reads it closed and not merged, so no request of it landed. Fails where a closed pull request settles nothing.
#[tokio::test]
async fn every_request_with_no_answer_is_settled_as_not_landed_by_the_next_round_that_finds_the_pull_request_closed() {
    let (hub, head, pull) = checked().await;
    hub.github().refuse_merges("HTTP 502: Bad Gateway");
    let (merged, _) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err());
    hub.github().close(pull);
    let (merged, told) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err(), "a closed pull request is not merged");
    assert_eq!(told, [not_landed(pull)]);
}

// A request GitHub took whose answer was cut off is found by the next round's request: GitHub answers it with the
// request still pending, which is followed and ends merged. The new request is settled as not taken, and the one
// that merged as landed; the pull request read open before the request settled nothing. Fails where the open read
// settles the first request as not landed, or where the second is not settled.
#[tokio::test]
async fn a_cut_request_that_lands_is_found_by_the_next_request_which_github_answers_with_the_pending_one() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Cut(Fate::LandsAfter(2)));
    let (merged, told) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err(), "the answer was cut off");
    assert_eq!(told, [sent(pull, &head)], "a cut answer settles nothing");
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("the pending request merged the pull request");
    assert_eq!(
        told,
        [
            sent(pull, &head),
            settled(pull, &head, false),
            settled(pull, &head, true),
            not_landed(pull)
        ],
        "the pull request read open settles nothing; the new request is not taken, the pending one merged"
    );
    assert_eq!(merges_asked(&hub), 2);
}

// As above, but the pending request ends as failed, and the pull request reads not merged: every request with no answer
// is settled as not landed, and the round sends a request of its own, which GitHub takes and merges. Fails where the
// round gives up at the failed request, or does not say the earlier request did not land.
#[tokio::test]
async fn a_pending_request_that_fails_leaves_no_request_in_doubt_and_the_round_sends_its_own() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Cut(Fate::Fails("Merge conflict".to_string())));
    let (merged, _) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err(), "the answer was cut off");
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("the round's own request merges");
    assert_eq!(
        told,
        [
            sent(pull, &head),
            settled(pull, &head, false),
            settled(pull, &head, false),
            not_landed(pull),
            sent(pull, &head),
            settled(pull, &head, true),
            not_landed(pull)
        ]
    );
    assert_eq!(
        merges_asked(&hub),
        3,
        "the first, the one GitHub refused for the pending one, and the own"
    );
}

// A request lost before it reached GitHub leaves nothing pending: the next round's request is taken and merges, and
// it says the earlier request did not land. Fails where the earlier request is left with no answer.
#[tokio::test]
async fn a_request_lost_before_github_is_settled_as_not_landed_by_the_request_that_merges() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Refuses("HTTP 502: Bad Gateway".to_string()));
    let (merged, told) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err());
    assert_eq!(told, [sent(pull, &head)]);
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("it merges");
    assert_eq!(told, [sent(pull, &head), settled(pull, &head, true), not_landed(pull)]);
}

// A request GitHub took and that has not ended when the round gives it up, at the limit of following it, is kept with
// no answer, and the round fails in passing; the next round finds it by GitHub's answer. Fails where a request followed
// past the limit is settled, or where the round does not end.
#[tokio::test]
async fn a_request_followed_past_the_limit_is_left_with_no_answer_and_the_round_fails_in_passing() {
    let hub = Hub::new().with(|config| config.merge_follow_limit = Duration::from_millis(30));
    let (hub, head, pull) = checked_on(hub).await;
    hub.github().put(Put::Takes(Fate::Stays));
    let (merged, told) = merged_told(&hub, &head, true).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("{merged:?}");
    };
    assert_eq!(failed.kind, Some(Failure::Passing), "{failed:?}");
    assert_eq!(told, [sent(pull, &head)]);
    // The next round finds the request pending, follows it, and gives it up the same way.
    let (merged, told) = merged_told(&hub, &head, true).await;
    assert!(matches!(merged, Err(NotMerged::Failed(f)) if f.kind == Some(Failure::Passing)));
    assert_eq!(told, [sent(pull, &head), settled(pull, &head, false)]);
}

// A request that takes several looks to end is followed look by look until it merges. Fails where the round gives up
// at the first look, which finds the request pending.
#[tokio::test]
async fn a_request_pending_at_the_first_looks_is_followed_until_it_merges() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Takes(Fate::LandsAfter(3)));
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("it merges once GitHub has done it");
    assert_eq!(told, [sent(pull, &head), settled(pull, &head, true), not_landed(pull)]);
}

// A request GitHub took ends as failed while the pull request is shown merged only now, as an earlier request whose
// answer was cut off merged it: the round reads the pull request again before it says any request did not land, finds
// it merged, and says the earlier request landed. Fails where the earlier request is said not to have landed.
#[tokio::test]
async fn a_request_that_fails_where_an_earlier_one_landed_is_not_taken_for_the_merge_that_failed() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Cut(Fate::Stays));
    let (merged, _) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err());
    // The first request landed after its answer was cut, and GitHub shows the pull request merged only later.
    hub.github().lands_unseen(pull);
    hub.github()
        .put(Put::Takes(Fate::Fails("Pull request is already merged".to_string())));
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("the pull request is found merged");
    assert_eq!(
        told,
        [
            sent(pull, &head),
            settled(pull, &head, false),
            settled(pull, &head, true),
            not_landed(pull)
        ],
        "the failed request is not landed by its own end; the earlier one landed by the read"
    );
    assert!(
        !told
            .iter()
            .take(3)
            .any(|e| matches!(e, engine::Event::MergesNotLanded { .. })),
        "no request is said not to have landed before the read"
    );
}

// A pull request merged between the host's read of it and its request is answered as merged already: the request
// merged nothing, the pull request is read again and found merged, and the round ends with its commit. Fails where the
// request is said to have landed, or the read is not made.
#[tokio::test]
async fn a_request_answered_as_merged_already_is_not_landed_and_the_pull_request_is_read_again() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::MergedMeanwhile);
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("the merge is found made");
    assert_eq!(
        told,
        [
            sent(pull, &head),
            settled(pull, &head, false),
            settled(pull, &head, true),
            not_landed(pull)
        ]
    );
}

// GitHub says the pull request is merged and it still reads open: no request is sent after that answer, the one request
// is settled as not landed, and the round fails in passing so that the next round reads it again. Fails where the round
// goes back to send, or settles the request as landed.
#[tokio::test]
async fn a_round_sends_no_request_after_github_says_the_pull_request_is_merged() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::MergedWhileOpen);
    let (merged, told) = merged_told(&hub, &head, true).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("{merged:?}");
    };
    assert_eq!(failed.kind, Some(Failure::Passing), "{failed:?}");
    assert_eq!(told, [sent(pull, &head), settled(pull, &head, false)]);
    assert_eq!(merges_asked(&hub), 1);
}

// A pending request GitHub names ends as failed, the pull request is not merged, and the round sends again: GitHub names
// another pending request. The round follows no second request and sends no third: it fails in passing. Fails where it
// follows the second request (GitHub is asked what became of more than the one request it named first) or sends a
// third request.
#[tokio::test]
async fn a_round_follows_at_most_one_request_github_names_and_sends_at_most_two() {
    // A short limit, so that a round that follows the second request ends at the limit and not at the test's.
    let hub = Hub::new().with(|config| config.merge_follow_limit = Duration::from_millis(30));
    let (hub, head, pull) = checked_on(hub).await;
    hub.github().put(Put::Cut(Fate::Fails("Merge conflict".to_string())));
    hub.github().rivalled();
    let (merged, _) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err(), "the answer was cut off");
    let before = merges_asked(&hub);
    let (merged, told) = merged_told(&hub, &head, true).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("{merged:?}");
    };
    assert_eq!(failed.kind, Some(Failure::Passing), "{failed:?}");
    assert_eq!(merges_asked(&hub) - before, 2, "at most two requests");
    let looks = hub
        .github()
        .calls()
        .into_iter()
        .filter(|c| *c == "merge_result")
        .count();
    assert_eq!(
        looks, 1,
        "GitHub was asked what became of the one request it named, and no other"
    );
    assert_eq!(
        told,
        [
            sent(pull, &head),
            settled(pull, &head, false),
            settled(pull, &head, false),
            not_landed(pull),
            sent(pull, &head),
            settled(pull, &head, false),
        ]
    );
}

// A request GitHub took and that is still pending when the round is dropped, as the limit of its act drops it, is kept
// with no answer: nothing settles it, so that a cancel is refused until a later round learns what became of it. Fails
// where a dropped round settles the request either way.
#[tokio::test]
async fn a_request_taken_and_still_pending_when_the_round_is_dropped_is_kept_with_no_answer() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Takes(Fate::Stays));
    let (reply, told) = loop_that(true, hub.host.clone(), merges_asked(&hub));
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let branch = branch(&place);
    // The round is dropped once GitHub has been asked what became of the request.
    tokio::select! {
        _ = hub.host.merge(&branch, Some(&head), &mut stop) => panic!("a request left pending ended"),
        () = async {
            while !hub.github().calls().contains(&"merge_result") {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        } => {}
    }
    drop(stop);
    drop(reply);
    let told = told.await.expect("the loop ends");
    assert_eq!(told, [sent(pull, &head)]);
}

// A request that ends in a merge queue after it was followed is not the engine's merge: the round refuses, and says
// nothing of the request, which the queue may land. Fails where the request is settled either way.
#[tokio::test]
async fn a_request_that_ends_in_a_merge_queue_after_it_was_followed_settles_nothing_and_is_refused() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Takes(Fate::Queues));
    let (merged, told) = merged_told(&hub, &head, true).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("{merged:?}");
    };
    assert_eq!(failed.kind, Some(Failure::Other), "{failed:?}");
    assert!(failed.why.contains("merge queue"), "{failed:?}");
    assert_eq!(told, [sent(pull, &head)]);
}

// A look at a followed request that GitHub refuses or that fails with a fault of its own fails the round by that kind
// and settles nothing: the request is left with no answer. Fails where a failed look settles the request, or fails the
// round by another kind.
#[tokio::test]
async fn a_look_at_a_followed_request_that_fails_fails_the_round_by_its_kind_and_settles_nothing() {
    for (said, kind) in [
        ("HTTP 502: Bad Gateway", Failure::Held),
        ("HTTP 404: Not Found", Failure::Other),
    ] {
        let (hub, head, pull) = checked().await;
        hub.github().put(Put::Takes(Fate::Stays));
        hub.github().refuse_results(said);
        let (merged, told) = merged_told(&hub, &head, true).await;
        let Err(NotMerged::Failed(failed)) = merged else {
            panic!("{said}: {merged:?}");
        };
        assert_eq!(failed.kind, Some(kind), "{said}: {failed:?}");
        assert_eq!(told, [sent(pull, &head)], "{said}");
    }
}

// The pull request is in a merge queue, which the engine did not ask for: the round refuses, and no request is said to
// have landed. Fails where the answer is taken for a merge.
#[tokio::test]
async fn a_pull_request_in_a_merge_queue_is_refused_and_no_request_landed() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Queued);
    let (merged, told) = merged_told(&hub, &head, true).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("{merged:?}");
    };
    assert_eq!(failed.kind, Some(Failure::Other), "{failed:?}");
    assert!(failed.why.contains("merge queue"), "{failed:?}");
    assert_eq!(told, [sent(pull, &head), settled(pull, &head, false)]);
}

// A request that fails while main moved on GitHub is a moved main, found by the engine's own look at main and not by
// GitHub's words; while main is as it was, it is a refusal in GitHub's words. Fails where GitHub's words decide it.
#[tokio::test]
async fn a_request_that_fails_is_a_moved_main_where_main_moved_and_a_refusal_in_githubs_words_where_not() {
    let (hub, head, _) = checked().await;
    hub.github()
        .put(Put::Takes(Fate::Fails("Base branch was modified".to_string())));
    let (merged, _) = merged_told(&hub, &head, true).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("a refusal where main did not move: {merged:?}");
    };
    assert!(
        failed.why.ends_with("Base branch was modified") && failed.kind == Some(Failure::Other),
        "{failed:?}"
    );
    hub.github()
        .put(Put::Takes(Fate::FailsAfterMainMoved("Merge conflict".to_string())));
    let (merged, _) = merged_told(&hub, &head, true).await;
    let main = run(&hub.repo.project.repo, &["rev-parse", &hub.host.kept_main()]);
    assert_eq!(
        merged,
        Err(NotMerged::Moved {
            main,
            checked: head.clone()
        })
    );
}

// A pull request merged at another head than the commit the check passed answers the request that asked to merge that
// head, said before the round refuses it, and no other request of the pull request landed. Fails where the refusal
// comes before what the merge said, which leaves a request that landed with no answer.
#[tokio::test]
async fn a_pull_request_merged_at_another_head_settles_the_request_for_that_head_before_the_round_refuses() {
    let (hub, head, pull) = checked().await;
    hub.github().merged_by_a_person(pull, "c0ffee");
    let (merged, told) = merged_told(&hub, &head, true).await;
    let Err(NotMerged::Failed(failed)) = merged else {
        panic!("{merged:?}");
    };
    assert!(failed.why.contains("was merged at c0ffee, not at"), "{failed:?}");
    assert_eq!(told, [settled(pull, "c0ffee", true), not_landed(pull)]);
}

// A request that GitHub took at one head is still pending when the work has been checked again at another: GitHub's
// answer to the new request names it with the head it was made for. That request ends as failed, and the pull request is
// not merged: the request that failed is settled at the head GitHub named, the new request that GitHub refused at its
// own, and every other request with no answer is settled as not landed, before the round sends its own. Reference:
// GitHub's description of `PUT .../merge-async`, whose 409 gives `expected_head_sha` of the pending request, and the
// plan's rule that the followed request is the one settled at the head GitHub gave it. Fails where the failed request
// is settled at the commit the round checked, which answers no request.
#[tokio::test]
async fn a_pending_request_made_for_an_earlier_head_that_fails_is_settled_at_that_head() {
    let (hub, first, pull) = checked().await;
    hub.github()
        .put(Put::Cut(Fate::Fails("Head branch was modified".to_string())));
    let (merged, told) = merged_told(&hub, &first, true).await;
    assert!(merged.is_err(), "the answer was cut off");
    assert_eq!(told, [sent(pull, &first)]);
    // The work is checked again at a new head, while the first request is still pending at GitHub.
    let second = commit(&hub.place().dir, "again.txt", "Again.\n");
    hub.green(&second);
    hub.verdict(&second).await.unwrap().unwrap();
    let (merged, told) = merged_told(&hub, &second, true).await;
    merged.expect("the round's own request merges");
    assert_eq!(
        told,
        [
            sent(pull, &second),
            settled(pull, &second, false),
            settled(pull, &first, false),
            not_landed(pull),
            sent(pull, &second),
            settled(pull, &second, true),
            not_landed(pull)
        ]
    );
}

// A request whose answer was cut off lands, GitHub says the pull request is merged to the next request while it still
// shows it open, and the round after that finds it merged: the third round says the first request landed, and no round
// said a request did not land that did. Reference: the plan's rule that nothing is said not to have landed on a read
// that GitHub's lag may belie, and acceptance 19, that no request is sent after GitHub says it is merged. Fails where
// the round that was told "merged" and read the pull request open says the earlier request did not land, or sends one
// more.
#[tokio::test]
async fn a_request_that_landed_unseen_is_said_landed_by_the_round_that_finds_the_pull_request_merged_at_last() {
    let (hub, head, pull) = checked().await;
    hub.github().put(Put::Cut(Fate::Stays));
    let (merged, told) = merged_told(&hub, &head, true).await;
    assert!(merged.is_err());
    assert_eq!(told, [sent(pull, &head)]);
    hub.github().lands_unseen(pull);
    hub.github().put(Put::MergedWhileOpen);
    let (merged, told) = merged_told(&hub, &head, true).await;
    assert!(
        matches!(merged, Err(NotMerged::Failed(ref f)) if f.kind == Some(Failure::Passing)),
        "{merged:?}"
    );
    assert_eq!(told, [sent(pull, &head), settled(pull, &head, false)]);
    assert_eq!(
        merges_asked(&hub),
        2,
        "the round sent nothing after the answer that said merged"
    );
    // GitHub shows the merge at last.
    hub.github().merged_by_a_person(pull, &head);
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("the pull request is found merged");
    assert_eq!(told, [settled(pull, &head, true), not_landed(pull)]);
    assert_eq!(
        merges_asked(&hub),
        2,
        "no request is sent where the pull request is merged"
    );
}
