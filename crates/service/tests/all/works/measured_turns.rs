//! The turns that measurements of a call of `run_tests` took, and no end was kept for, reach the tools' carrier with the
//! call: the loop reads them from the store for that call alone and gives them to no other call, so that the host, given
//! the call again after the engine stopped, takes the turn of a slice whose run it finds on a machine already from them.

use service::{Act, Message, Script, Scripted};
use store::{TurnTaken, WorkNumber};
use work::Time;

use crate::works::{Called, Trial, trial_script_text};

/// The trial's script, the build asking `run_tests` and then `version` where it asks the CI.
fn script_asking_two_tools() -> Script {
    let ci = r#"asks = [{ tool = "ci", input = "the work's branch" }]"#;
    let text = trial_script_text();
    assert!(text.contains(ci), "the trial's build asks the CI");
    let asks = r#"asks = [{ tool = "run_tests", input = "the tests" }, { tool = "version", input = "the block" }]"#;
    Script::read(&text.replace(ci, asks)).expect("the script reads")
}

/// The turn the work's call took, as the loop is told it as it is taken.
fn turn(work: WorkNumber, call: u64) -> TurnTaken {
    TurnTaken {
        work,
        asking: format!("call/{call}"),
        measure: "rebuild".to_string(),
        again: 0,
        machine: "14900k".to_string(),
        asked: Time(1_000 + call),
        began: Time(1_500 + call),
        cores: Some(1),
    }
}

/// The calls of the work the tool was asked by, in the order given.
fn calls_of(trial: &Trial, work: WorkNumber, tool: &str) -> Vec<Called> {
    let called = trial.forks.called.lock().expect("the calls given").clone();
    (called.into_iter())
        .filter(|call| call.work == work && call.tool == tool)
        .collect()
}

impl Trial {
    /// Takes what comes, letting the works' runs go on at their limits, until each of the works has asked for the tests and
    /// for the version: the build's first round, which is as far as the calls are made.
    async fn until_asked(&mut self, works: &[WorkNumber]) {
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
#[tokio::test(start_paused = true)]
async fn a_call_of_run_tests_is_given_the_turns_of_its_own_measurements_and_no_other_call_is_given_any() {
    let mut trial = Trial::with_script_and_halts(script_asking_two_tools(), Scripted::halts());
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
    for work in [first, second] {
        trial.act(work, Act::Resume { why: None }).unwrap();
    }
    trial.until_asked(&[first, second]).await;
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
