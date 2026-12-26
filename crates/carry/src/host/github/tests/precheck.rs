//! The verdict on a waiting work's commit before its turn ([`Part::BeforeTurn`], decision
//! a-waiting-work-is-checked-on-top-of-the-lot-being-checked): it runs the workflows of `ci.full.precheck` alone, keeps
//! their runs as the runs of no check, and cancels them where it is told to stop. Each test here runs a repository on
//! disk and GitHub in memory.

use super::super::api::Outcome;
use super::again::two_full;
use super::ends::timed;
use super::*;
use crate::host::{Asking, LotEntry, Manifest, Part};

/// The project runs `slow.yml` on waiting works, beside `ci.yml` in the whole check.
fn slow_before(config: &mut Config) {
    two_full(config);
    let ci = config.ci.as_mut().expect("a declaration");
    ci.full.precheck = vec!["slow.yml".to_string()];
    ci.full.precheck_most = Some(1);
}

/// The verdict before the turn on the head of the work, as a round of the engine's act asks it.
async fn judged_before(hub: &Hub, head: &str, stop: &mut Stop) -> Option<Verdict> {
    judged_by(hub, head, hub.round(), stop).await
}

/// As [`judged_before`], asked by this round.
async fn judged_by(hub: &Hub, head: &str, asking: Asking, stop: &mut Stop) -> Option<Verdict> {
    let (place, repository, main) = (hub.place(), Mutex::new(()), hub.main_on_github());
    let entries = [LotEntry {
        work: WORK.0,
        item: 1,
        head: head.to_string(),
        commit: head.to_string(),
    }];
    let manifest = Manifest::new(&main, &entries).expect("one commit");
    let settings = hub.host.check_settings();
    let on_branch = branch(&place);
    let judged = hub.host.judge(
        &on_branch,
        manifest,
        &settings,
        &Part::BeforeTurn,
        asking,
        &repository,
        stop,
    );
    judged.await.expect("judged or stopped")
}

fn workflows_asked(hub: &Hub) -> Vec<String> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { workflow, .. } => Some(workflow),
            _ => None,
        })
        .collect()
}

// Only the workflow declared for waiting works is run, and its run is a reading of no check and not of main. Fails where
// the whole check's workflows are run, or the run is kept as the check's. Where the project names the kind input, that
// run is sent the kind precheck, not the kind of a formal check. Fails where it is sent no kind, or check.
#[tokio::test]
async fn a_verdict_before_the_turn_runs_the_declared_workflows_alone() {
    let hub = Hub::new().with(slow_before).with(names_kind);
    let head = hub.committed().await;
    hub.green(&head);
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let verdict = judged_before(&hub, &head, &mut stop).await.expect("judged");
    assert_eq!(verdict.failed, None);
    assert_eq!(workflows_asked(&hub), ["slow.yml"]);
    assert_eq!(kinds_of(&hub, "slow.yml"), [Some("precheck".to_string())]);
    let sources: Vec<(&str, String)> = (timed(&mut said).into_iter())
        .map(|reading| (reading.source.as_str(), reading.workflow))
        .collect();
    assert_eq!(sources, [("precheck", "slow.yml".to_string())]);
}

// The same round asked again, as after a restart of the engine, reads the run it asked for. Fails where another run is
// asked for.
#[tokio::test]
async fn a_round_asked_again_reads_the_run_before_the_turn() {
    let hub = Hub::new().with(slow_before);
    let head = hub.committed().await;
    hub.green(&head);
    let asking = hub.round();
    for _ in 0..2 {
        let verdict = judged_by(&hub, &head, asking, &mut Stop::never()).await;
        assert_eq!(verdict.and_then(|verdict| verdict.failed), None);
    }
    assert_eq!(workflows_asked(&hub), ["slow.yml"]);
}

// Told to stop, it gives no verdict and cancels the run it asked for. Fails where the run goes on.
#[tokio::test]
async fn a_verdict_before_the_turn_told_to_stop_cancels_its_runs() {
    let hub = Hub::new().with(slow_before);
    let head = hub.committed().await;
    hub.github().runs_go_on();
    let (told, stopped) = tokio::sync::watch::channel(false);
    hub.github().on_dispatch(move || {
        told.send_replace(true);
    });
    let mut stop = Stop::told_by(stopped);
    assert_eq!(judged_before(&hub, &head, &mut stop).await, None);
    assert_eq!(cancelled(&hub), [1000]);
}

// The declared workflow fails a test, which is run again by the fast workflow: told to stop while that run goes on, it is
// cancelled too. Fails where a run the judgment asked for beside the declared workflows goes on.
#[tokio::test]
async fn a_verdict_before_the_turn_told_to_stop_cancels_the_run_of_a_failed_test_again() {
    let hub = Hub::new().with(slow_before).with(names_kind);
    let head = hub.committed().await;
    hub.green(&head);
    let failed = vec![check("test", Outcome::Failed("failure".into()))];
    let results = Some(("test-results", fast::junit()));
    hub.github().of_workflow("slow.yml", &head, failed, results);
    hub.github().runs_go_on_after(1);
    let (told, stopped) = tokio::sync::watch::channel(false);
    let asked = std::sync::atomic::AtomicUsize::new(0);
    hub.github().on_dispatch(move || {
        if asked.fetch_add(1, Ordering::Relaxed) == 1 {
            told.send_replace(true);
        }
    });
    let mut stop = Stop::told_by(stopped);
    assert_eq!(judged_before(&hub, &head, &mut stop).await, None);
    assert_eq!(workflows_asked(&hub), ["slow.yml", "fast.yml"]);
    // Where the project names the kind input, the declared workflow's run is sent precheck, and the fast run that runs the
    // failed test again is sent no kind, as no fast run is.
    assert_eq!(kinds_of(&hub, "slow.yml"), [Some("precheck".to_string())]);
    let fast_kinds = kinds_of(&hub, "fast.yml");
    assert!(
        !fast_kinds.is_empty() && fast_kinds.iter().all(Option::is_none),
        "{fast_kinds:?}"
    );
    assert_eq!(cancelled(&hub), [1001]);
}

// The check of the work follows the run its check before the turn asked for: it reads that run and asks for none, and
// where no run was asked for it asks for none either and gives no verdict. Fails where a run is asked for anew.
#[tokio::test]
async fn a_following_stop_reads_the_run_asked_for_and_asks_for_none() {
    let hub = Hub::new().with(slow_before);
    let head = hub.committed().await;
    hub.green(&head);
    let (_kept, dropped) = tokio::sync::watch::channel(false);
    let asking = hub.round();
    let none = judged_by(&hub, &head, asking, &mut Stop::never().following(dropped.clone())).await;
    assert_eq!((none, workflows_asked(&hub)), (None, Vec::<String>::new()));
    judged_by(&hub, &head, asking, &mut Stop::never())
        .await
        .expect("judged");
    let followed = judged_by(&hub, &head, asking, &mut Stop::never().following(dropped)).await;
    assert_eq!(followed.expect("judged").failed, None);
    assert_eq!(workflows_asked(&hub), ["slow.yml"]);
}

// Told to stop for the work's check to follow its run, the run of the round goes on. Fails where it is cancelled.
#[tokio::test]
async fn a_verdict_before_the_turn_told_to_stop_keeps_the_runs_that_are_followed() {
    let hub = Hub::new().with(slow_before);
    let head = hub.committed().await;
    hub.github().runs_go_on();
    let (told, stopped) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(stopped);
    let keeps = stop.keeper();
    hub.github().on_dispatch(move || {
        keeps.store(true, std::sync::atomic::Ordering::SeqCst);
        told.send_replace(true);
    });
    assert_eq!(judged_before(&hub, &head, &mut stop).await, None);
    assert_eq!(cancelled(&hub), Vec::<u64>::new());
}
