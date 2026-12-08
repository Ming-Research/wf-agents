//! The process stopped and started again: at every step of a work, the work ends as it would have without the stop
//! (property `a-stop-changes-nothing`), with what was under way given again and answered again by the script, once the
//! owner has let on the work the engine pauses as it starts again with the work going on. Until then, nothing begins a
//! round but what was under way when it stopped.

use decide::{Decision, End};
use service::Act;
use store::WorkNumber;

use crate::works::{Trial, as_kept_by_time};

/// Stops the process and starts it again; the engine pauses the work where it was going on, which it was exactly when
/// it had been let on and had not ended, and the owner lets it on at once.
fn restart(trial: &mut Trial, work: WorkNumber) {
    let going_on = trial.work(work).records.pauses.last().is_some_and(|p| !p.paused)
        && !matches!(trial.decision(work), Decision::Ended(_));
    trial.restart();
    assert_eq!(
        trial.held_by_its_start(),
        going_on,
        "started again, the engine paused the work or not"
    );
    if going_on {
        trial.together(false);
    }
}

/// The trial work taken to its end; where `stopping`, the process is stopped and started again after every step. Gives
/// the work as it ended, how many steps the loop took, and how many stops were made.
async fn history(stopping: bool) -> (String, usize, usize) {
    let mut trial = Trial::open();
    let mut stops = 0;
    let mut stop = |trial: &mut Trial, work: WorkNumber| {
        if stopping {
            restart(trial, work);
            stops += 1;
        }
    };
    let (_, work) = trial.add("Greet the user", &[]);
    stop(&mut trial, work);
    trial.act(work, Act::Resume { why: None }).unwrap();
    stop(&mut trial, work);
    loop {
        if matches!(trial.decision(work), Decision::Ended(_)) {
            break;
        }
        if trial.owners_call(work).is_some() {
            trial.let_go_on(work);
        } else {
            assert!(trial.step().await.is_some(), "the work comes to its end");
        }
        stop(&mut trial, work);
    }
    assert_eq!(trial.decision(work), Decision::Ended(End::Merged));
    (as_kept_by_time(&trial.work(work)), trial.steps, stops)
}

// The work stopped and started again after every step, each stop after the stops before it, ends as it does with no
// stop.
#[tokio::test(start_paused = true)]
async fn a_stop_at_any_step_changes_nothing() {
    let (without, steps, _) = history(false).await;
    let (with, _, stops) = history(true).await;
    assert_eq!(with, without, "stopped after every step");
    assert!(stops > steps, "{stops} stops in a history of {steps} steps");
}

#[tokio::test(start_paused = true)]
async fn started_again_with_a_work_going_on_it_gives_the_round_under_way_and_begins_nothing_more_until_lifted() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    assert!(matches!(trial.decision(work), Decision::Busy { .. }));
    let rounds = trial.work(work).records.rounds.len();
    trial.restart();
    assert!(trial.held_by_its_start());
    // The round under way at the stop is given again, and ends, sent back; the next round is held.
    assert!(trial.step().await.is_some());
    assert!(trial.step().await.is_none());
    assert_eq!(trial.work(work).records.rounds.len(), rounds);
    trial.together(false);
    assert_eq!(trial.work(work).records.rounds.len(), rounds + 1);
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
}
