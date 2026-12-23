//! A work whose item is out of the running scope, or that the engine paused, begins no round, and holds back nothing
//! else: a round under way ends, and the calls it asked are made.

use decide::{Decision, HaltId, Pauser, RunId, Seq};
use engine::Event;
use service::{Act, Actor, Message, ScopeAct};
use store::WorkNumber;
use tokio::sync::oneshot;
use work::Acted;

use crate::works::Trial;

#[tokio::test(start_paused = true)]
async fn a_close_lets_the_round_under_way_end_and_its_calls_be_made_and_holds_the_next() {
    let mut trial = Trial::open();
    let (item, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial
        .until(
            work,
            |d| matches!(d, Decision::Busy { cell, .. } if cell.as_str() == "build"),
        )
        .await;

    trial.scope(ScopeAct::Close(item));
    // The build's round ends while the work's item is out of the scope, and the CI it asks for is run.
    trial.step().await.unwrap();
    assert!(matches!(trial.decision(work), Decision::Wait { at, .. } if at.as_str() == "build"));
    trial.step().await.unwrap();
    // Entering it again for the result is held: nothing more comes.
    assert!(matches!(trial.decision(work), Decision::Stopped { .. }));
    assert!(trial.step().await.is_none());
    let runs = trial.work(work).records.started.len();

    trial.let_on(work);
    assert_eq!(trial.work(work).records.started.len(), runs + 1);
    assert!(matches!(trial.decision(work), Decision::Busy { cell, .. } if cell.as_str() == "build"));
}

#[tokio::test(start_paused = true)]
async fn a_work_out_of_the_running_scope_begins_no_run() {
    let mut trial = Trial::open();
    let (item, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial.scope(ScopeAct::Close(item));
    // The plan's run, let go on, has its round end and finishes; the build does not begin.
    trial.step().await.unwrap();
    assert_eq!(trial.finished(work), ["plan"]);
    assert!(matches!(trial.decision(work), Decision::Stopped { .. }));
    assert!(trial.step().await.is_none());
}

/// The engine pauses the work, as a carrier says it does where a round took the work over what it may spend.
pub(crate) fn engine_pauses(trial: &mut Trial, work: WorkNumber) {
    let event = Event::Paused {
        by: Pauser::Engine,
        why: Some("The round spent more than it may.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    trial.take(Message::Happened { work, event });
}

/// The place of the work's latest letting on.
fn latest_let_on(trial: &Trial, work: WorkNumber) -> Seq {
    let kept = trial.work(work);
    let pause = (kept.records.pauses.iter().rev())
        .find(|pause| !pause.paused)
        .expect("the work was let on");
    pause.at
}

// A letting on keeps the reason given for it with who let the work on, the architect of a project as well as a person,
// and the store gives both back the same once the engine starts again; the owner's own letting on from the page gives
// no reason and keeps none. Fails where the reason is dropped, where the architect reads back as another maker or
// without a part of itself, or where a letting on with no reason is refused or kept with one.
#[tokio::test(start_paused = true)]
async fn a_letting_on_keeps_its_reason_and_the_architect_who_let_the_work_on() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    engine_pauses(&mut trial, work);
    trial
        .act(work, Act::Resume { why: None })
        .expect("the owner lets it on");
    let owners = latest_let_on(&trial, work);
    assert_eq!(trial.work(work).acted_for(owners), Some(&Acted::by(Actor::Owner)));
    engine_pauses(&mut trial, work);

    let architect = Actor::Architect {
        project: "trial".to_string(),
        work: 1,
        run: RunId(4),
        call: HaltId(9),
    };
    let why = "The review it waited for is done.";
    let (reply, mut answer) = oneshot::channel();
    trial.take(Message::Act {
        work,
        act: Act::Resume {
            why: Some(why.to_string()),
        },
        by: architect.clone(),
        reply,
    });
    answer
        .try_recv()
        .expect("the loop answers at once")
        .expect("the architect lets it on");
    let architects = latest_let_on(&trial, work);
    let kept = Acted {
        by: architect,
        why: Some(why.to_string()),
    };
    assert_eq!(trial.work(work).acted_for(architects), Some(&kept));

    trial.restart();
    let read = trial.work(work);
    assert_eq!(read.acted_for(architects), Some(&kept), "as the store keeps it");
    assert_eq!(read.acted_for(owners), Some(&Acted::by(Actor::Owner)));
}
