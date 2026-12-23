//! The turns that measurements of a call of `run_tests` took, and no end was kept for, reach the tools' carrier with the
//! call: the loop reads them from the store for that call alone and gives them to no other call, so that the host, given
//! the call again after the engine stopped, takes the turn of a slice whose run it finds on a machine already from them.

use driver::{Asked, NewItem};
use service::{Message, Script, Scripted};
use store::{ItemChange, ItemNumber, NightlyRead, NightlyRun, NightlyState, Storage, Store, TurnTaken, WorkNumber};
use tokio::sync::oneshot;
use work::Time;

use crate::works::{Called, Trial, add_home, new_item, slots, trial_script_text};

/// The trial's script, the build asking `run_tests` and then `version` where it asks the CI.
pub(crate) fn script_asking_two_tools() -> Script {
    Script::read(&text_asking_two_tools()).expect("the script reads")
}

/// The text of [`script_asking_two_tools`], for a test that says more rounds.
pub(crate) fn text_asking_two_tools() -> String {
    let ci = r#"asks = [{ tool = "ci", input = "the work's branch" }]"#;
    let text = trial_script_text();
    assert!(text.contains(ci), "the trial's build asks the CI");
    let asks = r#"asks = [{ tool = "run_tests", input = "the tests" }, { tool = "version", input = "the block" }]"#;
    text.replace(ci, asks)
}

/// Settings that judge a test's time by the latest one merged check.
fn judge_by_one_check(trial: &mut Trial) {
    let settled = service::Settled {
        policy: Some(driver::Policy {
            samples: 1,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| None),
            model: Box::new(|_, _, _| Some("the model".to_string())),
            changed: None,
            warm: Default::default(),
        }),
        slots: slots(),
        children: None,
        root_level: None,
        run_pages: Default::default(),
        engine_project: Scripted::ENGINE_PROJECT.to_string(),
        host: None,
        levels: service::Levels::one("1", "the one level"),
    };
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    trial.take(Message::Settings {
        application: Box::new(service::Application {
            text: "samples = 1".to_string(),
            check: Box::new(|_| Ok(())),
            commit: Box::new(move || settled),
        }),
        reply,
    });
    (answer.try_recv())
        .expect("the loop answers at once")
        .expect("the settings are put in force");
}

/// What a run of this workflow on this commit said: the test `passes` passing in this long, and, where `red`, the test
/// `breaks` and the check `lint` the fast workflow runs by name failing.
fn ci_run(source: work::Source, commit: &str, millis: u64, red: bool) -> engine::Event {
    let test = |name: &str, passed: bool, millis: u64| work::timed::Test {
        test: work::timed::NamedTest::of("unit", name),
        passed,
        millis: Some(millis),
        over_line: false,
        machine: None,
    };
    let mut tests = vec![test("passes", true, millis)];
    if red {
        tests.push(test("breaks", false, 1));
    }
    let lint = work::timed::Job {
        name: "lint".to_string(),
        millis: Some(10),
        queued_millis: None,
        passed: Some(false),
        named_check: true,
        machine: None,
        runner: None,
        created_at: None,
        failed_step: None,
        cut_off: false,
        stopped_step: None,
    };
    engine::Event::Timed {
        reading: work::timed::Reading {
            asking: "run/1/round/1".to_string(),
            source,
            commit: commit.to_string(),
            workflow: "ci.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs: if red { vec![lint] } else { Vec::new() },
            tests,
            measured_slice: None,
        },
    }
}

/// The turn the work's call took, as the loop is told it as it is taken.
fn turn(work: WorkNumber, call: u64) -> TurnTaken {
    TurnTaken {
        work,
        asking: format!("call/{call}"),
        measure: "rebuild".to_string(),
        again: 0,
        slice: Some(0),
        visit: 0,
        machine: "14900k".to_string(),
        asked: Time(1_000 + call),
        began: Time(1_500 + call),
        cores: Some(1),
    }
}

/// The calls of the work the tool was asked by, in the order given.
pub(crate) fn calls_of(trial: &Trial, work: WorkNumber, tool: &str) -> Vec<Called> {
    let called = trial.forks.called.lock().expect("the calls given").clone();
    (called.into_iter())
        .filter(|call| call.work == work && call.tool == tool)
        .collect()
}

impl Trial {
    /// Takes what comes, letting the works' runs go on at their limits, until each of the works has asked for the tests and
    /// for the version: the build's first round, which is as far as the calls are made.
    pub(crate) async fn until_asked(&mut self, works: &[WorkNumber]) {
        let waiting = |trial: &Trial, work: &WorkNumber| {
            ["run_tests", "version"]
                .iter()
                .any(|tool| calls_of(trial, *work, tool).is_empty())
        };
        while works.iter().any(|work| waiting(self, work)) {
            if let Some(work) = works.iter().find(|work| self.owners_call(**work).is_some()) {
                self.let_go_on(*work);
                continue;
            }
            self.step().await.expect("what the works do goes on");
        }
    }
}

// Each of two works has kept a turn for each of the first ten calls it may make, as a stop of the engine leaves them,
// and neither has a turn that ended. The call of `run_tests` each makes is given its own turn and no other: not the
// turns of its other calls, which the work kept, and not those of the other work, whose calls have the same numbers; and
// a call of another tool, whose number has a turn too, is given none. Fails where the turns are not read for the call,
// are read for the work's other calls or another work's, or are given to a call of another tool.
// The second work's call is also given what the engine read of the project's CI by then: the line a test's time is
// judged by, the medians of the tests in the fast runs, and the tests and checks red on main. Fails where the loop
// leaves any of the four out of what it gives the tool, which no other test reads, since the tool's tests are given
// them.
#[tokio::test(start_paused = true)]
async fn a_call_of_run_tests_is_given_the_turns_of_its_own_measurements_and_no_other_call_is_given_any() {
    let mut trial = Trial::with_main(script_asking_two_tools(), Scripted::halts());
    judge_by_one_check(&mut trial);
    let (_, first) = trial.add("Greet the user", &[]);
    let (_, second) = trial.add("Greet the user again", &[]);
    for work in [first, second] {
        for call in 1..=10 {
            trial.take(Message::Machine {
                work,
                machine: "14900k".to_string(),
                seen: driver::load::Seen::Taken(turn(work, call)),
            });
        }
    }
    trial.let_on(first);
    trial.until_asked(&[first]).await;
    trial.take(Message::Outside {
        project: "trial".to_string(),
        source: driver::MAIN.to_string(),
        content: "Main is at m1.".to_string(),
    });
    for event in [
        ci_run(work::Source::Fast, "m1", 40, true),
        ci_run(work::Source::Full, "own", 30, false),
        engine::Event::Merged {
            checked: "own".to_string(),
            commit: "m1".to_string(),
        },
    ] {
        (trial.service)
            .take(Message::Happened { work: first, event })
            .expect("the loop takes it");
    }
    trial.let_on(second);
    trial.until_asked(&[second]).await;
    let ci = &calls_of(&trial, second, "run_tests")[0].ci;
    assert_eq!(ci.test_time, Some(30.0), "{ci:?}");
    assert_eq!(ci.fast_medians.get("passes"), Some(&40.0), "{ci:?}");
    let red: Vec<&str> = ci.red_on_main.iter().map(|red| red.name.as_str()).collect();
    assert_eq!(red, ["breaks"], "{ci:?}");
    let red: Vec<&str> = ci.red_checks_on_main.iter().map(|red| red.name.as_str()).collect();
    assert_eq!(red, ["lint"], "{ci:?}");
    for work in [first, second] {
        let tests = calls_of(&trial, work, "run_tests");
        let [tests] = &tests[..] else {
            panic!("the work asked once for the tests: {tests:?}")
        };
        assert_eq!(
            tests.turns_without_end,
            [turn(work, tests.call.0)],
            "the call is given its own turn of its own work"
        );
        let version = calls_of(&trial, work, "version");
        let [version] = &version[..] else {
            panic!("the work asked once for the version: {version:?}")
        };
        assert!(
            version.turns_without_end.is_empty(),
            "a call of another tool is given no turn: {version:?}"
        );
    }
}

// A work's item closed in the running scope clears a live queue visit of its measurement at once. A later message of
// that visit cannot revive it, even when the work goes on again in the same clock tick. A newly queued slice and a slice
// already submitted to CI still report progress.
#[tokio::test(start_paused = true)]
async fn a_measurement_held_back_clears_its_live_wait_and_cannot_report_a_previous_visit() {
    use service::{Along, ScopeAct, Under};

    let mut trial = Trial::with_script_and_halts(script_asking_two_tools(), Scripted::halts());
    let (item, work) = trial.add("Measure the change", &[]);
    trial.let_on(work);
    trial.until_asked(&[work]).await;
    let calls = calls_of(&trial, work, "run_tests");
    let call = &calls[0];
    let status = &call
        .measurement
        .as_ref()
        .expect("live status for measurements")
        .receiver;
    let under = Under::Call(call.call);
    let wait = |since| Along::WaitsForMachine {
        machine: "14900k".to_string(),
        since,
        behind: None,
    };
    let send = |trial: &mut Trial, along, measurement_pause| {
        trial.take(Message::Along {
            work,
            under,
            along: Some(along),
            measurement_pause,
        })
    };
    let stands = |trial: &Trial| {
        trial
            .service
            .driver()
            .along_of(work)
            .into_iter()
            .find(|(of, _)| *of == under)
            .map(|(_, at)| at.clone())
    };
    let started = status.borrow().pause;
    send(&mut trial, wait(10), Some(started));
    assert_eq!(stands(&trial), Some(wait(10)));
    trial.scope(ScopeAct::Close(item));
    assert_eq!(
        stands(&trial),
        None,
        "the close clears the wait before another carrier message"
    );
    trial.let_on(work);
    send(&mut trial, wait(10), Some(started));
    assert_eq!(stands(&trial), None, "a delayed message of the old visit is ignored");
    send(&mut trial, wait(20), Some(status.borrow().pause));
    assert_eq!(stands(&trial), Some(wait(20)));
    let running = Along::Runs {
        at: "https://github.example/actions/runs/42".to_string(),
        queued_for: None,
    };
    send(&mut trial, running.clone(), None);
    trial.scope(ScopeAct::Close(item));
    assert_eq!(
        stands(&trial),
        Some(running),
        "the submitted run still reports progress"
    );
}

/// What the engine read of the nightly workflow of the project `trial`: the run `id` of that state.
fn nightly_reading(id: u64, state: NightlyState) -> Message {
    Message::Nightly {
        read: NightlyRead {
            project: "trial".to_string(),
            workflow: "nightly.yml".to_string(),
            read_at: Time(10_000 + id),
            state,
            run: Some(NightlyRun {
                id,
                url: format!("https://example.test/actions/runs/{id}"),
                commit: "head".to_string(),
                at: Time(10_000 + id),
            }),
            why: None,
            held: false,
            found: None,
        },
    }
}

/// Links the item to the failure of main of that ID, or takes the link off, as the owner does.
fn link(trial: &mut Trial, item: ItemNumber, failure: Option<&str>) {
    let (reply, mut answer) = oneshot::channel();
    trial.take(Message::Change {
        why: "Which failure the item repairs.".to_string(),
        changes: vec![(item, Asked::Item(ItemChange::RepairsMain(failure.map(str::to_string))))],
        by: service::Actor::Owner,
        reply,
    });
    assert!(answer.try_recv().expect("the loop answers at once").is_ok());
}

// A measurement's status says its work repairs main only while the engine confirms the failure the work is linked to,
// as its project's main stands now, each time the saved changes are published: where the failure ends by a pass, and a
// fresh failure of the same workflow has an ID of its own, the link of the old one gives no priority; where the link is
// made anew to the fresh failure it does; where the workflow is no longer declared the failure is not confirmed, and
// where it is declared again the same failure is, and the priority comes back by itself; and where the link is taken
// off it ends. A work of another project that is linked to the first project's failure never has it. Fails where a
// change of the failures, or of the declared workflows, or of a link is not published, or where the link is matched
// with any failure, or with one of another project.
#[tokio::test(start_paused = true)]
async fn a_measurements_priority_follows_the_failure_its_work_is_linked_to_as_the_engine_confirms_it() {
    let mut trial = Trial::with_script_and_halts(script_asking_two_tools(), Scripted::halts());
    let (repair_item, repair) = trial.add("Repair the nightly", &[]);
    let two = add_home(&mut trial.service, "two");
    let (other_item, other) = trial.add_placed(NewItem {
        project: "two".to_string(),
        under: vec![two],
        ..new_item("Measure beside it", &[])
    });
    trial.take(Message::NightlyDeclared {
        project: "trial".to_string(),
        workflows: vec!["nightly.yml".to_string()],
    });
    trial.take(nightly_reading(1, NightlyState::Failed));
    let current = |trial: &Trial| {
        let ids: Vec<String> = trial.service.driver().main_failure_ids("trial").into_iter().collect();
        let [id] = &ids[..] else {
            panic!("one failure of main: {ids:?}");
        };
        id.clone()
    };
    let failure = current(&trial);
    link(&mut trial, repair_item, Some(&failure));
    link(&mut trial, other_item, Some(&failure));
    for work in [repair, other] {
        trial.let_on(work);
    }
    trial.until_asked(&[repair, other]).await;
    let status_of = |trial: &Trial, work| {
        let calls = calls_of(trial, work, "run_tests");
        calls[0]
            .measurement
            .as_ref()
            .expect("live status for measurements")
            .receiver
            .clone()
    };
    let (repairing, beside) = (status_of(&trial, repair), status_of(&trial, other));
    let priority = |status: &tokio::sync::watch::Receiver<service::MeasurementStatus>| status.borrow().repairs_main;
    assert!(
        priority(&repairing),
        "a call asked while the failure stands begins with its priority"
    );
    assert!(
        !priority(&beside),
        "a failure of another project's main gives no priority"
    );

    trial.take(nightly_reading(2, NightlyState::Passed));
    assert!(!priority(&repairing), "the failure ended by a pass");
    trial.take(nightly_reading(3, NightlyState::Failed));
    let fresh = current(&trial);
    assert_ne!(fresh, failure, "the fresh failure has an ID of its own");
    assert!(
        !priority(&repairing),
        "the link of the old failure gives the fresh one no priority"
    );

    link(&mut trial, repair_item, Some(&fresh));
    assert!(
        priority(&repairing),
        "the link made anew to the failure now confirmed gives it"
    );
    trial.take(Message::NightlyDeclared {
        project: "trial".to_string(),
        workflows: Vec::new(),
    });
    assert!(
        !priority(&repairing),
        "a failure the engine no longer confirms gives no priority"
    );
    trial.take(Message::NightlyDeclared {
        project: "trial".to_string(),
        workflows: vec!["nightly.yml".to_string()],
    });
    assert_eq!(current(&trial), fresh, "the same failure is confirmed again");
    assert!(
        priority(&repairing),
        "the priority of the link to that same failure comes back"
    );

    link(&mut trial, repair_item, None);
    assert!(!priority(&repairing), "taking the link off ends it");
    assert!(!priority(&beside), "the work of the other project had none throughout");
}

#[tokio::test(start_paused = true)]
async fn startup_registers_recovery_before_replaying_a_call_and_keeps_it_after_the_call_ends() {
    let mut trial = Trial::with_script_and_halts(script_asking_two_tools(), Scripted::halts());
    let (_, work) = trial.add("Measure after a restart", &[]);
    trial.let_on(work);
    trial.until_asked(&[work]).await;
    let call = calls_of(&trial, work, "run_tests")[0].call;
    let already_given = trial.forks.called.lock().unwrap().len();
    let starts = crate::works::RecoveryStarts::default();
    trial.forks.recoveries = Some(starts.clone());
    trial.restart();

    let scope = {
        let attempts = starts.lock().unwrap();
        let [(when, scopes)] = attempts.as_slice() else {
            panic!("one recovery is registered")
        };
        assert_eq!(*when, already_given, "the registration comes before calls are replayed");
        assert_eq!(scopes.len(), 1);
        assert_eq!((scopes[0].work, scopes[0].halt), (work, call));
        scopes[0].clone()
    };
    trial.take(Message::MeasurementRecoveryFailed {
        recovery: scope.clone(),
        why: "Restore GitHub access and restart the engine".to_string(),
    });
    let saved = Store::open(&trial.path).unwrap();
    assert_eq!(saved.engine_observations().unwrap()[0].engine_work, Some(work));
    assert_eq!(saved.measurement_recoveries().unwrap(), std::slice::from_ref(&scope));
    trial.happened(
        work,
        engine::Event::Done {
            halt: call,
            result: "History unavailable".into(),
        },
    );
    trial.restart();
    assert_eq!(starts.lock().unwrap()[1].1, std::slice::from_ref(&scope));
    trial.take(Message::MeasurementsRecovered(vec![scope]));
    trial.restart();
    assert_eq!(starts.lock().unwrap().len(), 2, "the saved clearance ends recovery");
    assert!(saved.measurement_recoveries().unwrap().is_empty());
}
