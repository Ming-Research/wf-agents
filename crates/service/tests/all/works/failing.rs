//! A round that fails, and one that ends with its work to wait for the owner: the engine pauses the work with the
//! reason, which its records keep; a restart while it is paused hands nothing out; and once the owner lets it on, the
//! round is given again and the work goes on to its end.

use std::sync::Arc;

use decide::{Decision, End, Pauser};
use engine::{Came, Event};
use service::{Act, Acted, Carriers, Message, Round, RoundReply, Rounds, Script, Scripted, Service, TokioClock};
use store::Store;
use work::{Back, Halt, Handed, Spent, Time, Work};

use crate::works::{START, Trial, act_on, add_to, as_kept_by_time, new_item, trial_flow, trial_script_text};

const WHY: &str = "The agent's program could not start.";

const SAFETY_REFUSAL: &str = "codex exited with code 1: The command line's result is an error: This content was flagged for possible cybersecurity risk.";

/// A work that meets the earlier form of a provider refusal, with a reason and a generic failure kind.
pub(super) async fn safety_stopped() -> (Trial, store::WorkNumber) {
    let script = Script::read(&format!(
        "{}\n[[flows.trial.rounds]]\ncell = \"plan\"\nround = 4\nfails = \"{SAFETY_REFUSAL}\"\n",
        trial_script_text()
    ))
    .expect("the script reads");
    let mut trial = Trial::with(script);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).expect("the work is let on");
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    assert!(matches!(trial.step().await, Some(Event::Failed { .. })));
    (trial, work)
}

#[tokio::test(start_paused = true)]
async fn an_earlier_provider_refusal_stays_stopped_across_restart_and_resume() {
    let (mut trial, work) = safety_stopped().await;
    let rounds = trial.work(work).records.rounds.len();
    trial.restart();
    assert!(
        trial.act(work, Act::Resume { why: None }).is_err(),
        "the work stays held"
    );
    let kept = trial.work(work);
    assert!(decide::paused(&kept.records));
    assert_eq!(kept.records.rounds.len(), rounds);
    assert!(kept.sessions.is_empty());
    assert!(trial.step().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn the_owner_cancels_a_safety_stopped_work_only_with_a_reason_that_is_recorded() {
    reviewer_cancels_a_safety_stopped_work(service::Actor::Owner).await;
}

#[tokio::test(start_paused = true)]
async fn the_overseer_cancels_a_safety_stopped_work_only_with_a_reason_that_is_recorded() {
    reviewer_cancels_a_safety_stopped_work(service::Actor::Session(work::OVERSEER.to_string())).await;
}

/// A work the service's safety check stopped is cancelled by the owner or the overseer only with a reason that is not
/// blank, which is recorded with who gave it; another session is refused; and the item reopened is paused again and
/// takes no round. One test for each who cancels, so that each stays well inside the time one test may take.
async fn reviewer_cancels_a_safety_stopped_work(by: service::Actor) {
    let why = "Close this work after reviewing the service refusal.";
    let (mut trial, work) = safety_stopped().await;
    let ask_cancel = |trial: &mut Trial, by, why: Option<&str>| {
        let (reply, mut answer) = tokio::sync::oneshot::channel();
        trial.take(Message::Act {
            work,
            act: Act::Cancel {
                why: why.map(str::to_string),
            },
            by,
            reply,
        });
        answer.try_recv().expect("the loop answers")
    };
    for why in [None, Some(" ")] {
        assert!(
            ask_cancel(&mut trial, by.clone(), why).is_err(),
            "the cancellation needs a reason"
        );
        assert!(trial.work(work).records.cancelled().is_none());
    }
    assert!(ask_cancel(&mut trial, service::Actor::Session("helper".into()), Some(why)).is_err());
    ask_cancel(&mut trial, by.clone(), Some(why)).expect("the reviewer can cancel it");
    assert_eq!(trial.step().await, Some(Event::Released));
    trial.restart();
    let kept = trial.work(work);
    let at = kept.records.cancelled().expect("the work is cancelled");
    assert_eq!(kept.why_cancelled.get(&at).map(String::as_str), Some(why));
    assert_eq!(kept.acted_for(at).map(|acted| &acted.by), Some(&by));
    let rounds = kept.records.rounds.len();
    let item = trial.service.driver().work(work).unwrap().head.item;
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    trial.take(Message::Change {
        why: "Reopen the item for review.".into(),
        changes: vec![(item, driver::Asked::Reopen)],
        by,
        reply,
    });
    answer
        .try_recv()
        .expect("the loop answers")
        .expect("the item is reopened");
    assert!(trial.work(work).records.cancelled().is_none());
    assert!(trial.act(work, Act::Resume { why: None }).is_err());
    assert_eq!(trial.work(work).records.rounds.len(), rounds);
    assert!(trial.step().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn a_safety_review_cannot_cancel_a_work_that_is_the_only_open_parent() {
    let (mut trial, work) = safety_stopped().await;
    let parent = trial.service.driver().work(work).unwrap().head.item;
    let _ = trial.add_placed(driver::NewItem {
        under: vec![parent],
        ..new_item("A child of the stopped work", &[])
    });
    assert!(
        trial
            .act(
                work,
                Act::Cancel {
                    why: Some("Reviewed the refusal.".into())
                }
            )
            .is_err()
    );
    assert!(trial.work(work).records.cancelled().is_none());
    assert!(trial.act(work, Act::Resume { why: None }).is_err());
    assert!(trial.step().await.is_none());
}

/// The plan's run, which the owner let go on at its limit of returns.
fn answering(kept: &Work) -> decide::RunId {
    (kept.records.started.iter())
        .find(|s| s.cell.as_str() == "plan")
        .expect("the plan ran")
        .run
}

/// The trial's script, the plan's fourth round, the one after the owner let its run go on, failing.
fn failing() -> Script {
    let text = trial_script_text();
    let text = format!("{text}\n[[flows.trial.rounds]]\ncell = \"plan\"\nround = 4\nfails = \"{WHY}\"\n");
    let script = Script::read(&text).expect("the script reads");
    assert_eq!(script.check(&[trial_flow()]), Vec::<String>::new());
    script
}

/// The trial work with the failing script, let on, the owner letting the plan's run go on at its limit: the plan's
/// fourth round has its round under way.
async fn answered() -> (Trial, store::WorkNumber) {
    let mut trial = Trial::with(failing());
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    (trial, work)
}

#[tokio::test(start_paused = true)]
async fn a_round_that_fails_pauses_its_work_with_the_reason_and_hands_out_nothing_more() {
    let (mut trial, work) = answered().await;
    let event = trial.step().await.unwrap();
    assert!(matches!(&event, Event::Failed { why, .. } if why == WHY), "{event:?}");
    let kept = trial.work(work);
    let plan = answering(&kept);
    assert_eq!(
        kept.back.get(&(plan, 4)).map(|b| &**b),
        Some(&Back::Failed {
            why: WHY.to_string(),
            failure: decide::run::Failure::Other,
            resets: None,
            hindrance: None,
        })
    );
    let pause = decide::pause(&kept.records).expect("the work is paused");
    // A sentence of the files' words, with the failure's own words after a colon.
    let reason = format!("The round failed. The cause: {WHY}");
    assert_eq!(
        (pause.by, pause.why.as_deref()),
        (Pauser::Engine, Some(reason.as_str()))
    );
    // The plan's run is at rest, its next round held by the pause: nothing more comes.
    assert_eq!(
        trial.decision(work),
        Decision::GoOn {
            cell: "plan".into(),
            run: plan
        }
    );
    assert!(trial.step().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn a_restart_while_the_work_is_paused_hands_out_nothing_and_the_owners_resume_runs_it_again_to_its_end() {
    let (mut trial, work) = answered().await;
    trial.step().await.unwrap();
    let before = trial.work(work);
    trial.restart();
    assert_eq!(trial.service.driver().pending(), vec![]);
    assert!(
        trial.step().await.is_none(),
        "something was handed out after the restart"
    );
    assert_eq!(trial.work(work).records, before.records);

    trial.act(work, Act::Resume { why: None }).unwrap();
    let kept = trial.work(work);
    let plan = answering(&kept);
    // The round after the one that failed is given what that one was: the return sent back once more.
    assert_eq!(kept.given.get(&(plan, 5)), kept.given.get(&(plan, 4)));
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    assert_eq!(
        trial.finished(work),
        ["plan", "build", "review", "build", "review", "merge"]
    );
}

/// Everything kept of the work but when each thing happened, which a stop puts off, and so the time until which a
/// wait of the engine's is, told as a text that says the same whether or not the process stopped on the way
/// ([`as_kept_by_time`]).
fn kept_but_times(work: &Work) -> String {
    let halts = (work.halts.iter())
        .map(|(call, what)| {
            let what = match what {
                Halt::Wait { failed, .. } => Halt::Wait {
                    until: Time(0),
                    failed: *failed,
                },
                other => other.clone(),
            };
            (*call, what)
        })
        .collect();
    as_kept_by_time(&Work { halts, ..work.clone() })
}

/// The trial work with this script taken to its end, the owner letting it on whenever the engine paused it; where
/// `stopping`, the process is stopped and started again after every step, the owner letting on at once what the engine
/// paused as it started. Gives the work as it ended, but for its times, how many steps the loop took, and how many
/// stops were made.
async fn history_of(script: Script, stopping: bool) -> (String, usize, usize) {
    let mut trial = Trial::with(script);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    let mut stops = 0;
    loop {
        if stopping {
            trial.restart_and_lift();
            stops += 1;
        }
        if matches!(trial.decision(work), Decision::Ended(_)) {
            break;
        }
        let kept = trial.work(work);
        if decide::pause(&kept.records).is_some_and(|p| p.by == Pauser::Engine) {
            trial.act(work, Act::Resume { why: None }).unwrap();
        } else if trial.owners_call(work).is_some() {
            trial.let_go_on(work);
        } else {
            assert!(trial.step().await.is_some(), "the work comes to its end");
        }
    }
    assert_eq!(trial.decision(work), Decision::Ended(End::Merged));
    (kept_but_times(&trial.work(work)), trial.steps, stops)
}

/// The work taken to its end by this script, once with no stop and once with a stop after every step, ends alike; the
/// work with no stop holds what `holds` names.
async fn a_stop_after_every_step_changes_nothing(script: Script, holds: &str) {
    let (without, steps, _) = history_of(script.clone(), false).await;
    assert!(without.contains(holds), "the work holds no {holds}");
    let (with, _, stops) = history_of(script, true).await;
    assert_eq!(with, without, "stopped after every step");
    assert!(stops >= steps, "{stops} stops in a history of {steps} steps");
}

// A stop after any step of a work whose round fails, the engine pausing the work for it, changes nothing: the work is
// stopped and started again after every step and ends as it does with no stop (property `a-stop-changes-nothing`). Each
// stop comes after the stops before it.
#[tokio::test(start_paused = true)]
async fn a_stop_at_any_step_of_a_work_whose_round_fails_changes_nothing() {
    a_stop_after_every_step_changes_nothing(failing(), "Failed {").await;
}

/// The trial's script, the plan's fourth round, the one after the owner let its run go on, failing for a cause of this
/// kind; where `resets`, the usage limit resets that many milliseconds after the start.
pub(crate) fn failing_as(failure: &str, resets: Option<u64>) -> Script {
    let text = trial_script_text();
    let resets = resets.map_or(String::new(), |ms| format!("resets = {}\n", START.0 + ms));
    let text = format!(
        "{text}\n[[flows.trial.rounds]]\ncell = \"plan\"\nround = 4\nfails = \"{WHY}\"\nfailure = \"{failure}\"\n{resets}"
    );
    let script = Script::read(&text).expect("the script reads");
    assert_eq!(script.check(&[trial_flow()]), Vec::<String>::new());
    script
}

#[tokio::test(start_paused = true)]
async fn a_round_that_fails_in_passing_is_given_again_once_its_wait_is_over_and_the_work_is_never_paused() {
    let mut trial = Trial::with(failing_as("passing", None));
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    let event = trial.step().await.unwrap();
    assert!(matches!(&event, Event::Failed { .. }), "{event:?}");
    let kept = trial.work(work);
    assert!(!decide::paused(&kept.records), "a failure in passing pauses nothing");
    let plan = answering(&kept);
    let wait = kept.halts.values().find_map(|c| match c {
        Halt::Wait { until, failed } => Some((*until, *failed)),
        _ => None,
    });
    let failed_at = kept.moments.last().unwrap().at;
    assert_eq!(wait, Some((Time(failed_at.0 + decide::run::FIRST_WAIT), 1)));
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    let kept = trial.work(work);
    assert_eq!(kept.given.get(&(plan, 5)), kept.given.get(&(plan, 4)));
    let given_again = (kept.records.rounds.iter())
        .filter(|r| r.run == plan)
        .nth(4)
        .unwrap()
        .at;
    let again_at = kept.time_of(given_again).unwrap();
    assert!(
        again_at.0 >= failed_at.0 + decide::run::FIRST_WAIT,
        "given again before its wait was over"
    );
    assert!(kept.records.pauses.iter().all(|p| p.by == Pauser::Person));
}

// The engine's wait before such a round is tried again ends with the result the carriers' words give it, and only
// theirs.
#[tokio::test(start_paused = true)]
async fn the_wait_before_a_failed_round_is_tried_again_ends_with_the_result_the_carriers_words_give_it() {
    let halts = flow::agents::Halts {
        waited: "WAITED: another word".to_string(),
        ..Scripted::halts()
    };
    assert_ne!(halts.waited, Scripted::halts().waited);
    let mut trial = Trial::with_script_and_halts(failing_as("passing", None), halts.clone());
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    let event = trial.step().await.unwrap();
    assert!(matches!(&event, Event::Failed { .. }), "{event:?}");
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    let kept = trial.work(work);
    let wait = (kept.halts.iter())
        .find_map(|(id, call)| matches!(call, Halt::Wait { .. }).then_some(*id))
        .expect("the round's failure made a wait");
    assert_eq!(*kept.results[&wait], *halts.waited);
}

// A stop after any step of a work whose round fails in passing, the engine making a wait before it is tried again,
// changes nothing, as for a round that fails otherwise.
#[tokio::test(start_paused = true)]
async fn a_stop_at_any_step_of_a_work_whose_round_fails_in_passing_changes_nothing() {
    a_stop_after_every_step_changes_nothing(failing_as("passing", None), "Wait { until: Time(0)").await;
}

#[tokio::test(start_paused = true)]
async fn at_the_usage_limit_no_round_begins_until_it_resets_and_then_the_work_goes_on_unpaused() {
    let hour = 3_600_000;
    let mut trial = Trial::with(failing_as("usage_limit", Some(hour)));
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial.step().await.unwrap();
    let outage = trial.service.driver().outage().expect("the wait stands");
    assert_eq!(outage.resets, Some(Time(START.0 + hour)));
    assert!(!decide::paused(&trial.work(work).records));
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    let kept = trial.work(work);
    let plan = answering(&kept);
    let given_again = (kept.records.rounds.iter())
        .filter(|r| r.run == plan)
        .nth(4)
        .unwrap()
        .at;
    assert!(
        kept.time_of(given_again).unwrap().0 >= START.0 + hour,
        "a round began before the limit reset"
    );
    assert_eq!(trial.service.driver().outage(), None);
}

/// Agents that end the plan's first round handing in the plan, its work to wait for the owner: the work spent more
/// than it may. Every other round they leave to the script.
struct OverBudget {
    scripted: Scripted,
}

const OVER: &str = "The work spent more than it may.";

impl Rounds for OverBudget {
    fn give(&self, round: Round, reply: RoundReply) {
        if round.cell.id.as_str() == "plan" && round.number == 1 {
            let plan = Handed {
                block: "plan".into(),
                content: "Greet the user by name.".to_string(),
                matters: true,
                value: None,
            };
            reply.ended_and_paused(Came::hands_in(vec![plan]), Spent::NOTHING, OVER.to_string());
        } else {
            self.scripted.give(round, reply);
        }
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.scripted.stop(round, reply);
    }
}

#[tokio::test(start_paused = true)]
async fn a_round_that_ends_with_its_work_to_wait_is_taken_and_no_round_begins_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let scripted = Scripted::new(Script::default());
    let carriers = Carriers {
        agents: Arc::new(OverBudget {
            scripted: scripted.clone(),
        }),
        acts: Arc::new(scripted.clone()),
        tools: Arc::new(scripted.clone()),
        outside: Arc::new(scripted.clone()),
        host: Some(Arc::new(scripted)),
        slots: crate::works::slots(),
        engine_project: Scripted::ENGINE_PROJECT.to_string(),
        children: None,
        root_level: None,
        tokens: Arc::new(service::KeptTokens::new()),
        account_programs: Vec::new(),
        halts: service::Scripted::halts(),
        tests_tool: None,
        fork_tool: None,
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
    let decision = |service: &Service| service.driver().view(work).unwrap().decision;
    let records = |service: &Service| service.driver().work(work).unwrap().work.records.clone();

    // The pause comes first, while the round is still under way.
    let first = inbox.recv().await.unwrap();
    assert!(matches!(
        &first,
        Message::Happened {
            event: Event::Paused { by: Pauser::Engine, .. },
            ..
        }
    ));
    service.take(first).unwrap();
    assert!(matches!(decision(&service), Decision::Busy { cell, .. } if cell.as_str() == "plan"));
    assert!(decide::paused(&records(&service)));

    // Then the end, which is taken: the plan finishes, and the build does not begin.
    service.take(inbox.recv().await.unwrap()).unwrap();
    let kept = records(&service);
    assert_eq!(kept.finished.len(), 1);
    assert!(matches!(decision(&service), Decision::Paused { .. }));
    let pause = decide::pause(&kept).expect("the work is paused");
    assert_eq!((pause.by, pause.why.as_deref()), (Pauser::Engine, Some(OVER)));
    assert_eq!(service.driver().pending(), vec![]);
}
