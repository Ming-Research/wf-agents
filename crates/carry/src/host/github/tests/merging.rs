//! What the GitHub host tells the engine of the merge request it sends: it is kept before it is sent, and what comes of
//! it is said once the host knows for certain, so that a work whose request has no sure answer is known to be in doubt.

use super::*;

/// What a loop that keeps every request it is told of, or none, was told of the merge, in the order it was told.
type Told = Vec<engine::Event>;

/// The loop a round's stop tells: it answers each request it is asked to keep as `keeps` says, and gathers what it is
/// told, which it gives once every sender of its channel is gone. A request put to it must be asked before the host
/// has been asked to merge more than `asked_before` times: a request is kept before it is sent.
fn loop_that(
    keeps: bool,
    host: Arc<GitHub<Fake>>,
    asked_before: usize,
) -> (service::RoundReply, tokio::task::JoinHandle<Told>) {
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let told = tokio::spawn(async move {
        let mut told = Vec::new();
        while let Some(message) = said.recv().await {
            match message {
                service::Message::HappenedAndKept { event, kept, .. } => {
                    assert_eq!(
                        merges_asked_of(&host),
                        asked_before,
                        "a request was sent before it was kept"
                    );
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
    let hub = Hub::new();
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

fn settled(pull: u64, checked: Option<&str>, landed: bool) -> engine::Event {
    engine::Event::MergeSettled {
        pull,
        checked: checked.map(str::to_string),
        landed,
    }
}

fn merges_asked(hub: &Hub) -> usize {
    merges_asked_of(&hub.host)
}

fn merges_asked_of(host: &GitHub<Fake>) -> usize {
    (host.api.asked().into_iter())
        .filter(|a| matches!(a, Asked::Merge { .. }))
        .count()
}

// The request is kept before it is sent, and the host's success settles it as landed: the pull request read open says
// no earlier request landed, the request is kept, and then the answer is said, in that order. Fails where the request
// is sent without being kept, or where a success is not said.
#[tokio::test]
async fn a_merge_request_is_kept_before_it_is_sent_and_a_success_settles_it_as_landed() {
    let (hub, head, pull) = checked().await;
    let (merged, told) = merged_told(&hub, &head, true).await;
    merged.expect("it merges");
    assert_eq!(
        told,
        [
            settled(pull, None, false),
            sent(pull, &head),
            settled(pull, Some(&head), true)
        ]
    );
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
        [
            settled(pull, None, false),
            sent(pull, &head),
            settled(pull, Some(&head), false)
        ],
        "a refusal is an answer"
    );
    for words in [
        "HTTP 502: Bad Gateway",
        "gh api PUT repos/o/r/pulls/1/merge did not end within 120 seconds, and was stopped",
    ] {
        hub.github().refuse_merges(words);
        let (merged, told) = merged_told(&hub, &head, true).await;
        assert!(merged.is_err());
        assert_eq!(
            told,
            [settled(pull, None, false), sent(pull, &head)],
            "{words}: it says nothing of whether it merged"
        );
    }
}

// A request that was sent and has no answer is settled by the next round's read of the pull request: found merged, the
// request landed, though the round that sent it never heard. Fails where the next round finds the merge made and
// settles nothing.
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
    assert_eq!(told, [settled(pull, Some(&head), true)]);
}
