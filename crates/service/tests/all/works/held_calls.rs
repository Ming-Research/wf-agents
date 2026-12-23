//! A call of `run_tests` that a work held back asks for is not handed to the tools' carrier until the work goes on: the
//! engine paused the work, or its item is on hold or out of the running scope.

use decide::{BlockId, Decision, HaltId, Obstacle};
use engine::Event;
use service::{Act, Along, Message, ScopeAct, Script, Scripted, Under};
use store::{ItemNumber, WorkNumber};

use crate::works::Trial;
use crate::works::measured_turns::{calls_of, script_asking_two_tools, text_asking_two_tools};
use crate::works::pausing::engine_pauses;

/// A work whose build is under way as its item is closed, so that the calls it asks for are asked by a work held back,
/// with the loop left with nothing more to take.
async fn closed_while_building() -> (Trial, ItemNumber, WorkNumber) {
    building_then_closed(Trial::with_script_and_halts(
        script_asking_two_tools(),
        Scripted::halts(),
    ))
    .await
}

async fn building_then_closed(trial: Trial) -> (Trial, ItemNumber, WorkNumber) {
    let (mut trial, item, work) = building(trial).await;
    trial.scope(ScopeAct::Close(item));
    while trial.step().await.is_some() {}
    (trial, item, work)
}

/// A work whose build is under way.
async fn building(mut trial: Trial) -> (Trial, ItemNumber, WorkNumber) {
    let (item, work) = trial.add("Measure the change", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial
        .until(
            work,
            |d| matches!(d, Decision::Busy { cell, .. } if cell.as_str() == "build"),
        )
        .await;
    (trial, item, work)
}

fn waits_for_resume(trial: &Trial, work: WorkNumber) -> bool {
    (trial.service.driver().along_of(work).into_iter())
        .any(|(under, at)| matches!(under, Under::Call(_)) && *at == Along::WaitingForResume)
}

// Fails where the carrier is handed the call of a work held back, or is handed it twice once the work goes on; and where
// the call of another tool is kept too.
#[tokio::test(start_paused = true)]
async fn a_call_of_run_tests_of_a_work_held_back_is_carried_out_once_when_the_work_goes_on() {
    let (mut trial, _, work) = closed_while_building().await;
    assert!(calls_of(&trial, work, "run_tests").is_empty(), "the call is kept");
    assert_eq!(
        calls_of(&trial, work, "version").len(),
        1,
        "another tool's call is made"
    );
    assert!(waits_for_resume(&trial, work), "the call is said to wait");
    trial.let_on(work);
    assert_eq!(calls_of(&trial, work, "run_tests").len(), 1);
    assert!(!waits_for_resume(&trial, work));
}

// The engine's pause, the way most works are held back, and its letting on, which closes no item.
#[tokio::test(start_paused = true)]
async fn a_call_of_a_work_the_engine_paused_is_carried_out_once_when_it_is_let_on() {
    let trial = Trial::with_script_and_halts(script_asking_two_tools(), Scripted::halts());
    let (mut trial, _, work) = building(trial).await;
    engine_pauses(&mut trial, work);
    while trial.step().await.is_some() {}
    assert!(calls_of(&trial, work, "run_tests").is_empty(), "the call is kept");
    assert!(waits_for_resume(&trial, work));
    trial.let_on(work);
    assert_eq!(calls_of(&trial, work, "run_tests").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_call_kept_for_a_work_held_back_is_kept_again_after_a_restart() {
    let (mut trial, item, work) = closed_while_building().await;
    trial.restart();
    assert!(calls_of(&trial, work, "run_tests").is_empty());
    trial.open_what_the_start_closed();
    trial.scope(ScopeAct::Open(item));
    assert_eq!(calls_of(&trial, work, "run_tests").len(), 1);
}

// A call no runner takes is asked again after a wait; where the work is held back by then, it is kept like any other.
#[tokio::test(start_paused = true)]
async fn a_call_held_for_a_runner_is_not_asked_again_while_its_work_is_held_back() {
    let mut trial = Trial::with_script_and_halts(script_asking_two_tools(), Scripted::halts());
    let (item, work) = trial.add("Measure the change", &[]);
    trial.let_on(work);
    trial.until_asked(&[work]).await;
    let call = calls_of(&trial, work, "run_tests")[0].call;
    trial.scope(ScopeAct::Close(item));
    // The script's own answer of the call is dropped: the host says no runner takes it instead.
    while let Some(message) = trial.next_message().await {
        if matches!(&message, Message::Happened { event: Event::Done { halt, .. }, .. } if *halt == call) {
            break;
        }
        trial.taken(message);
    }
    trial.happened(
        work,
        Event::Held {
            halt: call,
            obstacle: Obstacle::NoRunner,
            retry: None,
        },
    );
    while trial.step().await.is_some() {}
    assert_eq!(calls_of(&trial, work, "run_tests").len(), 1, "it is not asked again");
    trial.let_on(work);
    assert_eq!(calls_of(&trial, work, "run_tests").len(), 2);
}

// The build's next run, which the owner's words start, replies with `conversation` and ends.
#[tokio::test(start_paused = true)]
async fn a_message_of_the_owner_is_replied_to_while_a_call_of_the_work_is_kept() {
    let replies = r#"
[[flows.trial.rounds]]
cell = "build"
run = 2
asks = [{ tool = "conversation", input = '{"to":"owner","text":"Half done."}' }]

[[flows.trial.rounds]]
cell = "build"
run = 2
round = 2
hands_in = []
dealt_with = ["engineer_owner_messages"]
"#;
    let script = Script::read(&(text_asking_two_tools() + replies)).expect("the script reads");
    let trial = Trial::with_owner_messages(script, Scripted::halts());
    let (mut trial, _, work) = building_then_closed(trial).await;
    let say = Act::Say {
        to: engine::spoken::To::Cell("build".into()),
        words: "How far is it?".to_string(),
    };
    trial.act(work, say).expect("the words are taken");
    let reply = trial.work(work).records.started.last().expect("a run").run;
    while trial.step().await.is_some() {}
    let kept = trial.work(work);
    assert!(
        kept.records.finished.iter().any(|finished| finished.run == reply),
        "the run for the words ends"
    );
    let messages = BlockId("engineer_owner_messages".to_string());
    assert!(
        engine::spoken::replied_through(&kept, &messages, "engineer").is_some(),
        "the line has replied"
    );
    assert!(calls_of(&trial, work, "run_tests").is_empty(), "the call is still kept");
}

// A work cancelled while its call is kept has the call withdrawn: reopened and let on, it is not carried out. Fails
// where the service keeps the withdrawn call, which the work going on again would then hand out.
#[tokio::test(start_paused = true)]
async fn a_call_withdrawn_while_it_is_kept_is_not_carried_out_when_the_work_is_reopened() {
    let (mut trial, _, work) = closed_while_building().await;
    let kept: Vec<HaltId> = (trial.service.driver().along_of(work).into_iter())
        .filter_map(|(under, _)| match under {
            Under::Call(halt) => Some(halt),
            _ => None,
        })
        .collect();
    let [halt] = kept[..] else {
        panic!("one call waits: {kept:?}")
    };
    trial
        .act(work, Act::Cancel { why: None })
        .expect("the work is cancelled");
    while trial.step().await.is_some() {}
    let why = "The item continues.".to_string();
    trial.happened(work, Event::Reopened { why });
    trial.let_on(work);
    assert!(
        calls_of(&trial, work, "run_tests").iter().all(|c| c.call != halt),
        "the withdrawn call is not carried out"
    );
}

// Two works are held back, each with a call kept: opening the item of one hands out its call alone, and the other's
// stays kept and said to wait.
#[tokio::test(start_paused = true)]
async fn a_work_that_goes_on_has_its_own_kept_call_carried_out_and_no_other() {
    let (trial, _, first) = closed_while_building().await;
    let (mut trial, item, second) = building_then_closed(trial).await;
    assert!(calls_of(&trial, first, "run_tests").is_empty());
    assert!(calls_of(&trial, second, "run_tests").is_empty());
    trial.scope(ScopeAct::Open(item));
    assert_eq!(calls_of(&trial, second, "run_tests").len(), 1);
    assert!(
        calls_of(&trial, first, "run_tests").is_empty(),
        "the other work is held still"
    );
    assert!(waits_for_resume(&trial, first));
    assert!(!waits_for_resume(&trial, second));
}
