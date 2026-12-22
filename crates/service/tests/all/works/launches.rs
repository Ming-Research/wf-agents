//! How the launch the loop runs on ends, kept with how so that a launch is not read as one that ended without saying
//! how: by a signal the program was sent, and by the stop the owner asked for. A launch whose loop is not stopped has no
//! end. It also holds what the loop keeps and takes of the settings put in force while it runs.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use decide::{Decision, End, HaltId};
use rusqlite::Connection;
use service::{Message, Script, Scripted, Service, TokioClock};
use store::{EndHow, Observations, Recovery, RecoveryTarget};

use crate::works::{Forks, START, Trial, open, trial_flow, trial_script, trial_script_text};

/// The loop on a store in a directory, with what the test needs to read the store's file beside it.
fn opened() -> (tempfile::TempDir, Service, service::Inbox) {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let path = dir.path().join("store.sqlite");
    let (service, inbox) = open(
        &path,
        &trial_script(),
        &Arc::new(TokioClock::new(START)),
        &Arc::new(Mutex::new(BTreeSet::new())),
        (None, None, &Forks::default()),
        &Scripted::halts(),
    );
    (dir, service, inbox)
}

/// The launches the store holds with how each ended, in order: none where it has no end.
fn ends(dir: &tempfile::TempDir) -> Vec<(i64, Option<String>, Option<String>)> {
    let db = Connection::open(dir.path().join("store.sqlite")).expect("the database opens");
    let mut query = db
        .prepare("SELECT l.n, e.how, e.why FROM launches l LEFT JOIN launch_ends e ON e.launch = l.n ORDER BY l.n")
        .expect("the query is made");
    query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

// A signal the program was sent ends the loop at once, with the end kept as it was said and given as how the loop
// ended; the loop that is still going has no end kept. Fails where the loop ends without keeping how, says another end
// than the one it kept, or keeps an end for a loop that goes on.
#[tokio::test(start_paused = true)]
async fn a_signal_ends_the_loop_and_keeps_the_end_of_its_launch_as_a_signal() {
    let (dir, service, inbox) = opened();
    assert_eq!(ends(&dir), [(1, None, None)], "a launch that has not ended has no end");
    let handle = service.handle();
    let ran = tokio::spawn(service.run(inbox));
    handle.ending(EndHow::Signal, "the program was sent TERM".to_string());
    let how = ran
        .await
        .expect("the loop ends")
        .expect("the loop ends without a fault");
    assert_eq!(how, EndHow::Signal, "the loop says how it ended");
    assert_eq!(
        ends(&dir),
        [(
            1,
            Some("Signal".to_string()),
            Some("the program was sent TERM".to_string())
        )]
    );
}

// The stop the owner asked for ends the loop once nothing is under way, and the launch's end is kept and given as that
// stop, not as a signal. Fails where a stop ends the launch with no end, or as another kind.
#[tokio::test(start_paused = true)]
async fn the_stop_the_owner_asked_for_ends_the_loop_and_keeps_the_end_of_its_launch_as_stopped() {
    let (dir, service, inbox) = opened();
    let handle = service.handle();
    let ran = tokio::spawn(service.run(inbox));
    handle
        .stop(false, store::OnRestart::Held)
        .await
        .expect("the stop is taken");
    let how = ran
        .await
        .expect("the loop ends")
        .expect("the loop ends without a fault");
    assert_eq!(how, EndHow::Stopped, "the loop says how it ended");
    let ended = ends(&dir);
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(ended[0].1.as_deref(), Some("Stopped"), "{ended:?}");
    assert!(
        ended[0].2.as_deref().is_some_and(|why| why.contains("owner")),
        "{ended:?}"
    );
}

// A process that fails after the loop was opened and before it was run ends the launch as a fault by the loop it holds,
// as the loop does for its own fault. Fails where such a launch is left with no end, which reads as one that ended
// without saying how.
#[tokio::test(start_paused = true)]
async fn a_launch_the_process_fails_before_running_the_loop_ends_as_a_fault() {
    let (dir, mut service, _inbox) = opened();
    service.fail_launch("the talks of the items cannot be read".to_string());
    assert_eq!(
        ends(&dir),
        [(
            1,
            Some("Fault".to_string()),
            Some("the talks of the items cannot be read".to_string())
        )]
    );
}

/// The applications of settings the store holds, in order: each with its launch and the text of the settings it put in
/// force.
fn applications(dir: &tempfile::TempDir) -> Vec<(i64, i64, String)> {
    let db = Connection::open(dir.path().join("store.sqlite")).expect("the database opens");
    let mut query = db
        .prepare(
            "SELECT a.n, a.launch, t.text FROM settings_applied a JOIN settings_texts t ON t.digest = a.settings \
             ORDER BY a.n",
        )
        .expect("the query is made");
    query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

/// What the loop is given as the settings come in force: the engine's own project and no other.
fn settled(project: &str) -> service::Settled {
    service::Settled {
        policy: None,
        slots: std::collections::BTreeMap::new(),
        children: None,
        root_level: None,
        run_pages: Default::default(),
        engine_project: project.to_string(),
        host: None,
        levels: service::Levels::one("1", "the one level"),
    }
}

// Settings put in force while the loop runs are kept with the launch that put them in force and their text, one row
// for each time, whatever the text; settings the check refuses are put in force in no carrier and kept nowhere. Fails
// where the commit runs before the check passes, where a refusal leaves a row, or where the text is not kept.
#[tokio::test(start_paused = true)]
async fn settings_put_in_force_are_kept_with_their_launch_and_a_refusal_changes_nothing() {
    let (dir, service, inbox) = opened();
    let handle = service.handle();
    let ran = tokio::spawn(service.run(inbox));
    assert!(applications(&dir).is_empty(), "no settings were put in force yet");
    let committed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let apply = |text: &str, check: Result<(), String>| {
        let committed = committed.clone();
        service::Application {
            text: text.to_string(),
            check: Box::new(move |_| check),
            commit: Box::new(move || {
                committed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                settled("wf-agents")
            }),
        }
    };
    handle
        .apply_settings(apply("first = 1\n", Ok(())))
        .await
        .expect("the settings are put in force");
    let refused = handle
        .apply_settings(apply(
            "second = 2\n",
            Err("project `a` has unfinished work".to_string()),
        ))
        .await
        .expect_err("the check refuses");
    assert_eq!(
        refused.to_string(),
        "The settings were not put in force: project `a` has unfinished work."
    );
    assert_eq!(
        committed.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "only the first was committed"
    );
    handle
        .apply_settings(apply("first = 1\n", Ok(())))
        .await
        .expect("the same text is put in force again");
    assert_eq!(
        applications(&dir),
        [(1, 1, "first = 1\n".to_string()), (2, 1, "first = 1\n".to_string())]
    );
    let texts: i64 = Connection::open(dir.path().join("store.sqlite"))
        .expect("the database opens")
        .query_row(
            "SELECT count(*) FROM settings_texts WHERE digest = ?1",
            [work::digest("first = 1\n")],
            |row| row.get(0),
        )
        .expect("the texts are counted");
    assert_eq!(texts, 1, "a text is kept once, whichever applications hold it");
    handle
        .stop(false, store::OnRestart::Held)
        .await
        .expect("the stop is taken");
    ran.await.expect("the loop ends").expect("without a fault");
}

/// Settings put in force in a trial's loop, which the loop answers as it takes them.
async fn put_in_force(trial: &mut Trial, text: &str, settled: service::Settled) {
    let (reply, answer) = tokio::sync::oneshot::channel();
    trial.take(Message::Settings {
        application: Box::new(service::Application {
            text: text.to_string(),
            check: Box::new(|_| Ok(())),
            commit: Box::new(move || settled),
        }),
        reply,
    });
    answer
        .await
        .expect("the loop answers")
        .expect("the settings are put in force");
}

// The project the observations the engine adds of its own are of is the one the settings last put in force give: one
// the loop adds after an application is of the new project, one it added before stays of the first. Fails where the
// loop keeps the project it was given as it opened, which no other test reads, since each reads only what the commit
// hands over.
#[tokio::test(start_paused = true)]
async fn the_observations_the_loop_adds_of_its_own_are_of_the_engine_project_the_settings_last_gave() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    let failed = |why: &str| Message::MeasurementRecoveryFailed {
        recovery: Recovery {
            target: RecoveryTarget {
                project: "trial".to_string(),
                branch: "main".to_string(),
                workflow: "nightly.yml".to_string(),
                machine: "nuc".to_string(),
            },
            work,
            halt: HaltId(1),
            since: None,
        },
        why: why.to_string(),
    };
    trial.take(failed("first"));
    let settled = service::Settled {
        slots: crate::works::slots(),
        ..settled("another")
    };
    put_in_force(&mut trial, "engine = \"another\"\n", settled).await;
    trial.take(failed("second"));
    let kept = Observations::open(&trial.path)
        .expect("the store opens")
        .all()
        .expect("read");
    let mut found: Vec<_> = kept.iter().map(|o| (o.text.as_str(), o.project.as_deref())).collect();
    found.sort();
    assert_eq!(
        found,
        [("first", Some(Scripted::ENGINE_PROJECT)), ("second", Some("another"))]
    );
}

// A round the loop gave before settings were put in force is reported, when it returns after them, under the settings
// it was given: the first round's return reads as the launch's own settings, the next round the walk gave in the step
// that took it and that round's return read as the application. The loop notes each agents' round as it gives it. Fails
// where the loop does not note the round, which reads its return as the settings put in force after it was given.
#[tokio::test(start_paused = true)]
async fn a_round_given_before_settings_were_put_in_force_returns_under_the_settings_it_was_given() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let settled = service::Settled {
        slots: crate::works::slots(),
        ..settled("wf-agents")
    };
    put_in_force(&mut trial, "second = 1\n", settled).await;
    while trial.work(work).records.returned.len() < 2 {
        trial.step().await.expect("the rounds come back");
    }
    let kept = trial.work(work);
    let returned: Vec<_> = kept.records.returned.iter().take(2).map(|r| r.at).collect();
    assert_eq!(
        kept.applied_of(returned[0]),
        None,
        "the first round was given before the application"
    );
    let began: Vec<_> = kept.records.rounds.iter().take(2).map(|r| r.at).collect();
    assert_eq!(
        kept.applied_of(began[1]),
        Some(1),
        "the round the walk gave after the first round's return"
    );
    assert_eq!(
        kept.applied_of(returned[1]),
        Some(1),
        "the second round was given after the application"
    );
}

/// A look at the acts' host that says it is reached, and counts how often it was asked.
#[derive(Default)]
struct Counted(std::sync::atomic::AtomicUsize);

impl service::Network for Counted {
    fn reached(&self) -> bool {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        true
    }
}

// The look the loop takes at the acts' host while a round of an act waits for it is the look the settings last put in
// force give: the work's merge fails for the host not being reached after the settings gave another look, and the loop
// asks that one. Fails where the loop keeps the look it was given as it opened.
#[tokio::test(start_paused = true)]
async fn the_look_at_the_acts_host_is_the_one_the_settings_last_gave() {
    let text = trial_script_text();
    let merge = "cell = \"merge\"\ntook = { ms = 500 }";
    assert_eq!(
        text.matches(merge).count(),
        1,
        "the trial's script has one round of the merge"
    );
    let failing = format!("{merge}\nfails = \"The host cannot be reached.\"\nfailure = \"offline\"");
    let script = Script::read(&text.replace(merge, &failing)).expect("the script reads");
    assert_eq!(script.check(&[trial_flow()]), Vec::<String>::new());
    let mut trial = Trial::with(script);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    let looked = Arc::new(Counted::default());
    let settled = service::Settled {
        slots: crate::works::slots(),
        host: Some(looked.clone()),
        ..settled("wf-agents")
    };
    put_in_force(&mut trial, "host = 1\n", settled).await;
    assert_eq!(trial.drive(work).await, Decision::Ended(End::Merged));
    assert!(
        looked.0.load(std::sync::atomic::Ordering::SeqCst) > 0,
        "the loop looked at the host the settings gave"
    );
}
