//! A carrier that gives what a work cannot take: the engine pauses that work alone, as the engine, saying from where it
//! came and why, and the loop and every other work go on; where the work had ended, there is no pause to say it, and
//! the engine adds an observation of its own project instead. What is of no work there is, or of the store, still stops
//! the loop.

use std::sync::{Arc, Mutex};

use decide::{Decision, End, HaltId, Pauser, RunId};
use driver::Failed;
use engine::{Came, Event};
use service::{Act, Acted, Carriers, Fault, Message, Round, RoundReply, Rounds, Scripted, Service, TokioClock};
use store::{Observations, Store, WorkNumber};
use work::{Spent, Took};

use crate::works::{START, Trial, act_on, add_to, new_item, trial_flow};

/// Rounds that are ended twice: by the reply each was given with and by the one its stop is given with.
#[derive(Default)]
struct Twice {
    given: Mutex<Vec<RoundReply>>,
}

impl Rounds for Twice {
    fn give(&self, _: Round, reply: RoundReply) {
        self.given.lock().unwrap().push(reply);
    }

    fn stop(&self, _: Round, reply: RoundReply) {
        for given in self.given.lock().unwrap().drain(..) {
            given.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
        }
        reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
    }
}

/// Who paused the work, and the reason, where it is paused.
fn pause_of(t: &Trial, work: WorkNumber) -> Option<(Pauser, String)> {
    let kept = t.work(work);
    decide::pause(&kept.records).map(|pause| (pause.by, pause.why.clone().unwrap_or_default()))
}

// What a carrier says of a call the work never made cannot have happened to it: the work is paused, saying what came
// from where and why, and the other work goes on to its end beside it. Before, this ended the process.
#[tokio::test(start_paused = true)]
async fn a_carrier_that_answers_for_a_call_there_is_none_of_pauses_that_work_and_the_others_go_on() {
    let mut t = Trial::open();
    let (_, a) = t.add("Greet the user", &[]);
    let (_, b) = t.add("Greet the world", &[]);
    t.act(a, Act::Resume { why: None }).expect("the work is let on");
    t.act(b, Act::Resume { why: None }).expect("the work is let on");
    let late = Event::Done {
        halt: HaltId(99),
        result: "late".to_string(),
    };
    t.take(Message::Happened { work: a, event: late });
    assert_eq!(
        pause_of(&t, a),
        Some((
            Pauser::Engine,
            "What a carrier gave of the result of call 99 was refused by the work. The cause: the work has no halt 99."
                .to_string()
        ))
    );
    assert_eq!(pause_of(&t, b), None);
    // The other work goes on, to its end.
    assert_eq!(t.drive(b).await, Decision::Ended(End::Merged));
    assert!(pause_of(&t, a).is_some(), "the work that refused is paused still");
}

// A fork of a round that never began is refused its record, as O146 found: the work is paused, and the loop goes on.
#[tokio::test(start_paused = true)]
async fn the_record_of_a_fork_a_work_refuses_pauses_that_work_only() {
    let mut t = Trial::open();
    let (_, a) = t.add("Greet the user", &[]);
    let (_, b) = t.add("Greet the world", &[]);
    t.act(a, Act::Resume { why: None }).expect("the work is let on");
    t.act(b, Act::Resume { why: None }).expect("the work is let on");
    let forked = Event::Forked {
        run: RunId(1),
        round: 9,
        took: Took::NOTHING,
    };
    t.take(Message::Happened { work: a, event: forked });
    let (by, why) = pause_of(&t, a).expect("the work is paused");
    assert_eq!(by, Pauser::Engine);
    assert_eq!(
        why,
        "What a carrier gave of a fork of run 1, round 9 was refused by the work. The cause: run 1 has no round 9 that \
         began."
    );
    assert_eq!(pause_of(&t, b), None);
    assert_eq!(t.drive(b).await, Decision::Ended(End::Merged));
}

// A work the owner lets on again goes on from where it was, and is paused again by what it refuses again, so that
// nothing spends again and again unseen.
#[tokio::test(start_paused = true)]
async fn the_owner_lets_a_work_that_refused_go_on_and_it_is_paused_again_by_what_it_refuses_again() {
    let mut t = Trial::open();
    let (_, a) = t.add("Greet the user", &[]);
    t.act(a, Act::Resume { why: None }).expect("the work is let on");
    let late = || Event::Done {
        halt: HaltId(99),
        result: "late".to_string(),
    };
    t.take(Message::Happened { work: a, event: late() });
    assert_eq!(pause_of(&t, a).map(|(by, _)| by), Some(Pauser::Engine));
    t.act(a, Act::Resume { why: None }).expect("the work is let on again");
    assert_eq!(pause_of(&t, a), None);
    t.take(Message::Happened { work: a, event: late() });
    assert_eq!(pause_of(&t, a).map(|(by, _)| by), Some(Pauser::Engine));
}

// A carrier that ends a round after the work it was for ended gives what no pause can say: the engine goes on, and adds
// an observation of its own project, reported by the work's project, which names the work, the source and the cause.
#[tokio::test(start_paused = true)]
async fn a_carrier_that_answers_a_round_twice_for_a_work_that_ended_adds_an_observation_and_the_loop_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let store = Store::open(&path).unwrap();
    let twice = Arc::new(Twice::default());
    let carriers = Carriers {
        agents: twice.clone(),
        acts: twice,
        tools: Arc::new(Scripted::new(Default::default())),
        outside: Arc::new(Scripted::new(Default::default())),
        host: None,
        slots: crate::works::slots(),
        engine_project: Scripted::ENGINE_PROJECT.to_string(),
        children: None,
        root_level: None,
        tokens: Arc::new(service::KeptTokens::new()),
        account_programs: Vec::new(),
        halts: service::Scripted::halts(),
        tests_tool: None,
        fork_tool: None,
        conversation_tool: None,
        views: None,
        acting: None,
    };
    let clock = Arc::new(TokioClock::new(START));
    let (mut service, mut inbox) = Service::open(
        Box::new(store),
        vec![trial_flow(), repo_flows::home(), repo_flows::deliver()],
        carriers,
        clock,
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let (_, work) = add_to(&mut service, new_item("Greet the user", &[]));
    assert_eq!(
        act_on(&mut service, work, Act::Resume { why: None }),
        (Ok(Acted::default()), Ok(()))
    );
    assert_eq!(
        act_on(&mut service, work, Act::Cancel { why: None }),
        (Ok(Acted::default()), Ok(()))
    );
    let mut changes = service.handle().changes();
    // The first end of the round is taken; the second cannot have happened, and the loop takes it too.
    service.take(inbox.recv().await.unwrap()).unwrap();
    service.take(inbox.recv().await.unwrap()).unwrap();
    let observations = Observations::open(&path).unwrap().all().unwrap();
    assert_eq!(observations.len(), 1);
    let o = &observations[0];
    assert_eq!(o.engine_work, Some(work));
    assert_eq!(o.project.as_deref(), Some(Scripted::ENGINE_PROJECT));
    assert_eq!(o.reported_by.as_deref(), Some("trial"));
    assert_eq!(
        o.text,
        format!(
            "What a carrier gave of a round of run 1 was refused by the work {work}, which had ended, so that nothing \
             was paused. The cause: no round of run 1 is under way."
        )
    );
    // Whoever listens is told that the observations changed.
    let mut told = false;
    while let Ok(change) = changes.try_recv() {
        told |= change.observations;
    }
    assert!(told, "the observations changed");
}

// What a carrier says of a work the driver holds none of is no work's to be paused for, and the loop stops, as it did.
#[tokio::test(start_paused = true)]
async fn a_carrier_that_answers_for_a_work_there_is_none_of_stops_the_loop() {
    let mut t = Trial::open();
    let none = WorkNumber(99);
    assert_eq!(
        t.service.take(Message::Happened {
            work: none,
            event: Event::Look
        }),
        Err(Fault::Answer {
            work: none,
            failed: Failed::NoSuchWork(none)
        })
    );
}
