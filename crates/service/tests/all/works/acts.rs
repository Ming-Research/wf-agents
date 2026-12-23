//! What the owner does that the loop refuses.

use std::collections::BTreeSet;

use decide::{Decision, End, HaltId, Outsider, Waited};
use driver::{Failed, FirstWrite, NewItem};
use engine::Refused;
use service::{Act, GO_ON, Message, Refusal, ScopeAct, Script};
use store::WorkNumber;
use tokio::sync::oneshot;

use crate::works::{Trial, trial_flow, trial_script};

/// A refusal of what happened to a work, as the words beside the trial flow say why: what the owner's page and the
/// command line tell a person whose request the work refused.
fn refusal(refused: Refused, said: &str) -> Refusal {
    Refusal::Failed(Failed::Refused {
        refused,
        said: said.to_string(),
    })
}

#[tokio::test(start_paused = true)]
async fn a_write_of_a_block_people_do_not_write_is_refused() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    let write = Act::Write {
        block: "plan".into(),
        content: "A plan of my own.".to_string(),
        value: None,
        why: Some("My own plan.".to_string()),
    };
    let refused = Refused::NotTheirs {
        block: "plan".into(),
        by: Outsider::Person,
    };
    assert_eq!(
        trial.act(work, write),
        Err(refusal(refused, "people do not write the block `plan`"))
    );
    assert_eq!(
        trial.act(WorkNumber(9), Act::Cancel { why: None }),
        Err(Refusal::Failed(Failed::NoSuchWork(WorkNumber(9))))
    );
}

#[tokio::test(start_paused = true)]
async fn an_item_on_a_flow_there_is_none_of_is_refused() {
    let mut trial = Trial::open();
    let item = NewItem {
        title: "Greet the user".to_string(),
        level: Some("1".to_string()),
        default_level: "1".to_string(),
        project: "trial".to_string(),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
        flow: "other".to_string(),
        writes: vec![FirstWrite {
            block: "request".into(),
            content: "Greet the user, please.".to_string(),
            value: None,
        }],
        follow: false,
        under: Vec::new(),
        root: false,
    };
    let (reply, mut answer) = oneshot::channel();
    trial.take(Message::Add {
        item,
        by: service::Actor::Owner,
        reply,
    });
    assert_eq!(
        answer.try_recv().unwrap(),
        Err(Refusal::Failed(Failed::NoSuchFlow("other".to_string())))
    );
}

/// The work of a trial whose plan reached its limit of returns, and the owner's call at that limit.
async fn at_its_limit() -> (Trial, store::WorkNumber, HaltId) {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let call = trial.until_the_owners_call(work).await;
    assert!(matches!(
        trial.work(work).halts.get(&call),
        Some(work::Halt::AtLimit(_))
    ));
    (trial, work, call)
}

#[tokio::test(start_paused = true)]
async fn a_run_at_its_limit_is_let_go_on_with_the_engines_own_result() {
    let (mut trial, work, call) = at_its_limit().await;
    trial.act(work, Act::GoOn { halt: call }).unwrap();
    assert_eq!(
        *trial.work(work).results[&call].read().expect("the text is held"),
        *GO_ON
    );
    // Let go on, its next round begins.
    assert!(matches!(trial.decision(work), Decision::Busy { .. }));
}

#[tokio::test(start_paused = true)]
async fn only_a_run_at_its_limit_is_let_go_on_by_its_call() {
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
    // The build's call of the CI is a call too, but the tool's, and it is no run at a limit.
    let ci = HaltId(4);
    assert_eq!(trial.act(work, Act::GoOn { halt: ci }), Err(Refusal::NotAtItsLimit(ci)));
    assert!(!trial.work(work).results.contains_key(&ci));
    // A work there is none of is refused as every act on it is.
    assert_eq!(
        trial.act(WorkNumber(9), Act::GoOn { halt: ci }),
        Err(Refusal::Failed(Failed::NoSuchWork(WorkNumber(9))))
    );
}

/// A call has its result once, and only a call at its limit is let go on: a second let-go of the same call, and one of a
/// call there is none of, add no result and no `done` to the records.
#[tokio::test(start_paused = true)]
async fn a_run_let_go_on_is_not_let_go_on_a_second_time_and_a_call_there_is_none_of_is_refused() {
    let (mut trial, work, call) = at_its_limit().await;
    trial.act(work, Act::GoOn { halt: call }).unwrap();
    let done = trial.work(work).records.done.len();
    assert_eq!(
        trial.act(work, Act::GoOn { halt: call }),
        Err(refusal(
            Refused::AlreadyDone(call),
            &format!("halt {} has its result already", call.0)
        ))
    );
    let nowhere = HaltId(9999);
    assert_eq!(
        trial.act(work, Act::GoOn { halt: nowhere }),
        Err(Refusal::NotAtItsLimit(nowhere))
    );
    assert_eq!(trial.work(work).records.done.len(), done);
    assert_eq!(
        *trial.work(work).results[&call].read().expect("the text is held"),
        *GO_ON
    );
}

/// The trial's script with the review objecting to each of the first three builds: the build goes round twice, and the
/// review's third objection in a row is its limit, so that the work waits at the build for the owner.
pub(super) fn objecting() -> Script {
    let mut script = trial_script();
    let rounds = &mut script.flows.get_mut("trial").expect("the trial flow has rounds").rounds;
    let objects = (rounds.iter())
        .find(|r| r.cell == "review" && r.run == 1)
        .expect("the review objects to the first build")
        .clone();
    rounds.retain(|r| r.cell != "review" || r.run == 1);
    for run in 2..=3 {
        let mut again = objects.clone();
        again.run = run;
        for hand_in in again.hands_in.iter_mut().flatten() {
            if hand_in.block == "opinions" {
                hand_in.content = Some(format!("Not yet, as review {run} finds."));
            }
        }
        rounds.push(again);
    }
    assert_eq!(script.check(&[trial_flow()]), Vec::<String>::new());
    script
}

/// A let-go names a cell the work waits at past its limit, and is refused anywhere else, with nothing kept of it: before
/// anything has run, and, as the work waits at the build at its limit, of the review. The build is let go on, and the
/// work goes on to its merge.
#[tokio::test(start_paused = true)]
async fn a_cell_is_let_go_on_only_where_the_work_waits_at_it_past_its_limit() {
    let mut trial = Trial::with(objecting());
    let (_, work) = trial.add("Greet the user", &[]);
    let not_at_its_limit = |cell: &str| {
        refusal(
            Refused::NotAtItsLimit(cell.into()),
            &format!(
                "the cell `{cell}` is not at its limit: a cell is let go on only where the work waits at it for the \
                 owner past its limit"
            ),
        )
    };
    assert_eq!(
        trial.act(work, Act::LetGo { cell: "build".into() }).unwrap_err(),
        not_at_its_limit("build")
    );
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial
        .until(work, |d| {
            matches!(d, Decision::Wait { at, on } if at.as_str() == "build" && on.contains(&Waited::Limit { runs: 3, by: "review".into() }))
        })
        .await;
    assert_eq!(
        trial.act(work, Act::LetGo { cell: "review".into() }).unwrap_err(),
        not_at_its_limit("review")
    );
    assert_eq!(trial.work(work).records.let_go, vec![]);
    trial.act(work, Act::LetGo { cell: "build".into() }).unwrap();
    assert!(matches!(trial.decision(work), Decision::Busy { cell, .. } if cell.as_str() == "build"));
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    let kept = trial.work(work);
    let let_go: Vec<&str> = kept.records.let_go.iter().map(|l| l.cell.as_str()).collect();
    assert_eq!(let_go, ["build"]);
}

#[tokio::test(start_paused = true)]
async fn a_letting_on_of_a_work_no_pause_holds_is_refused_and_keeps_nothing() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let records = trial.work(work).records.clone();
    assert_eq!(
        trial.act(work, Act::Resume { why: None }),
        Err(refusal(
            Refused::NotPaused,
            "the work is not paused, so letting it on changes nothing"
        ))
    );
    assert_eq!(trial.work(work).records, records, "a refused letting on keeps nothing");
}

// The owner opens a work's item in the running scope and closes it again through the loop: added, the work stands
// outside the scope and begins nothing; opened, it runs; closed, the engine writes that its item is out of the scope
// again. Opening or closing it again changes nothing, and nothing more is kept. Fails where the loop drops a change of
// the scope, or keeps one that changes nothing.
#[tokio::test(start_paused = true)]
async fn the_owner_opens_and_closes_a_works_item_in_the_running_scope() {
    let mut trial = Trial::open();
    let (item, work) = trial.add("Greet the user", &[]);
    let running = |trial: &Trial| {
        let kept = trial.service.driver().work(work).expect("the driver has the work");
        decide::stop_value(&kept.flow.flow, &kept.work.records)
    };
    assert_eq!(
        running(&trial).as_deref(),
        Some("out"),
        "added, the work stands outside the scope"
    );
    assert!(matches!(trial.decision(work), Decision::Stopped { .. }));
    trial.scope(ScopeAct::Open(item));
    trial.scope(ScopeAct::Open(item));
    assert_eq!(trial.service.driver().scope(), &BTreeSet::from([item]));
    assert_eq!(running(&trial), None, "opened, its item runs");
    assert!(matches!(trial.decision(work), Decision::Busy { .. }));
    let versions = trial.work(work).records.clone();
    trial.scope(ScopeAct::Close(item));
    assert!(trial.service.driver().scope().is_empty());
    assert_eq!(
        running(&trial).as_deref(),
        Some("out"),
        "closed, its item is out of the scope again"
    );
    let closed = trial.work(work).records.clone();
    assert_ne!(closed, versions);
    trial.scope(ScopeAct::Close(item));
    assert_eq!(trial.work(work).records, closed, "closing it again keeps nothing");
}

#[tokio::test(start_paused = true)]
async fn a_letting_on_of_a_cancelled_work_is_refused_and_keeps_nothing() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Cancel { why: None }).unwrap();
    assert_eq!(trial.decision(work), Decision::Ended(End::Cancelled));
    let records = trial.work(work).records.clone();
    assert_eq!(
        trial.act(work, Act::Resume { why: None }),
        Err(refusal(
            Refused::HasEnded(End::Cancelled),
            "the work is cancelled, so letting it on changes nothing: reopen it to run it again",
        ))
    );
    assert_eq!(trial.work(work).records, records);
}
