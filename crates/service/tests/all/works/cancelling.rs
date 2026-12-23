//! A cancelled work: its round under way is stopped, and the calls it rests at are withdrawn, each answered once; then
//! what it held is let go.

use decide::{Decision, End, HaltId};
use engine::Event;
use service::{Act, Scripted};

use crate::works::Trial;

#[tokio::test(start_paused = true)]
async fn cancelling_in_a_round_stops_it() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.act(work, Act::Cancel { why: None }).unwrap();
    // The work has not ended while its round is being stopped.
    assert!(
        matches!(trial.decision(work), Decision::Busy { .. }),
        "{:?}",
        trial.decision(work)
    );
    // The round's end comes from its stop, and once.
    trial.step().await.unwrap();
    assert_eq!(trial.decision(work), Decision::Ended(End::Cancelled));
    let kept = trial.work(work);
    assert_eq!(kept.records.returned.len(), 1);
    assert!(kept.back.is_empty(), "what came back from a stopped round is dropped");
    assert_eq!(
        trial.step().await,
        Some(Event::Released),
        "what the work held is let go"
    );
    assert!(trial.step().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn cancelling_at_the_owners_call_withdraws_it() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.act(work, Act::Cancel { why: None }).unwrap();
    assert_eq!(trial.decision(work), Decision::Ended(End::Cancelled));
    assert_eq!(
        *trial.work(work).results[&HaltId(2)].read().expect("the text is held"),
        *Scripted::halts().withdrawn
    );
    assert_eq!(
        trial.step().await,
        Some(Event::Released),
        "what the work held is let go"
    );
    assert!(trial.step().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn cancelling_at_a_tool_withdraws_it() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial
        .until(
            work,
            |d| matches!(d, Decision::Wait { at, .. } if at.as_str() == "build"),
        )
        .await;
    trial.act(work, Act::Cancel { why: None }).unwrap();
    assert_eq!(trial.decision(work), Decision::Ended(End::Cancelled));
    trial.step().await.unwrap();
    assert_eq!(
        *trial.work(work).results[&HaltId(4)].read().expect("the text is held"),
        *Scripted::halts().withdrawn
    );
    assert_eq!(
        trial.step().await,
        Some(Event::Released),
        "what the work held is let go"
    );
    assert!(trial.step().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn a_stop_after_a_cancel_stops_the_round_again() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.act(work, Act::Cancel { why: None }).unwrap();
    // The process stops before the round's end is taken: the round is stopped again when it starts, and what the work
    // held is let go though the start closed the running scope, which holds back nothing of a work that ended.
    trial.restart();
    assert!(trial.held_by_its_start());
    trial.step().await.unwrap();
    assert_eq!(trial.work(work).records.returned.len(), 1);
    assert_eq!(
        trial.step().await,
        Some(Event::Released),
        "what the work held is let go"
    );
    assert!(trial.step().await.is_none());
}

// The result a call has where the engine ends it itself is the carriers' words, and only theirs: the call the owner
// is asked for is withdrawn with the words given for it, whatever the tools say of the calls they stop.
#[tokio::test(start_paused = true)]
async fn the_owners_call_withdrawn_has_the_result_the_carriers_words_give_it() {
    let halts = flow::agents::Halts {
        withdrawn: "WITHDRAWN: another word".to_string(),
        ..Scripted::halts()
    };
    assert_ne!(halts.withdrawn, Scripted::halts().withdrawn);
    let mut trial = Trial::with_halts(halts.clone());
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.act(work, Act::Cancel { why: None }).unwrap();
    assert_eq!(
        *trial.work(work).results[&HaltId(2)].read().expect("the text is held"),
        *halts.withdrawn
    );
}
