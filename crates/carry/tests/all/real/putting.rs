//! Settings put in force while the engine runs, through the real carriers, the real loop and the fake of the agents'
//! command line: what a round given after it is run on is what the settings give.

use std::os::unix::fs::PermissionsExt;

use crate::real::{Call, Fake, Real};

/// The model the call was told to run on. Where the call names none, the failure shows its record in the order the fake
/// wrote it, so that a record read before it was whole can be told from one that was not written.
fn model_of<'a>(real: &Real, call: &'a Call) -> &'a str {
    let Some(at) = call.args.iter().position(|arg| arg == "--model") else {
        panic!(
            "a model is named, and call {} names none; its record, in the order written: {}",
            call.n,
            real.record_order(call.n)
        );
    };
    &call.args[at + 1]
}

// The plan's first round is under way when the settings put in force give another model for the level and another
// command for the program: it goes on as it began, and the round the loop gives after it, the build's, is run by the new
// command on the new model. This is the one test that goes from the carriers through the loop and the driver to the
// command line that is started; each part has a test of its own. Fails where the loop leaves the driver the policy it
// had (the build would go on in the plan's session, which ran on the other model), or the agents go on with the command
// or the settings they had.
#[tokio::test]
async fn a_round_given_after_settings_are_put_in_force_runs_on_the_model_and_the_command_they_give() {
    let fake = Fake {
        plan_holds_once_returned: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| {
        (real.service.driver().rounds_come_to().iter())
            .any(|(_, _, _, going)| going.cost.is_some_and(|cost| cost.value > 0.0))
    })
    .await;
    assert_eq!(real.calls().len(), 1, "only the plan's round has begun");
    assert_eq!(model_of(&real, &real.calls()[0]), "claude-haiku-5-5");
    let first = real.settings.agents.programs[claude::NAME].command.clone();
    let marker = real.calls_dir().join("second-command-ran");
    let second = real.calls_dir().with_file_name("second-command");
    std::fs::write(
        &second,
        format!("#!/bin/sh\ntouch '{}'\nexec '{first}' \"$@\"\n", marker.display()),
    )
    .expect("the second command is written");
    std::fs::set_permissions(&second, std::fs::Permissions::from_mode(0o755)).expect("it can be run");
    real.put_in_force(|settings| {
        let table = (settings.agents.programs.get_mut(claude::NAME)).expect("the table of the program");
        table.command = second.display().to_string();
        table.models.insert("1".to_string(), "claude-sonnet-5-5".to_string());
    });
    assert!(!marker.exists(), "the round under way is not started again");
    real.let_the_plan_go();
    real.until(|real| real.calls().len() >= 2).await;
    let calls = real.calls();
    assert!(
        marker.exists(),
        "the next round is started by the command the settings give"
    );
    assert_eq!(
        model_of(&real, &calls[0]),
        "claude-haiku-5-5",
        "the round under way kept its model"
    );
    assert_eq!(
        model_of(&real, &calls[1]),
        "claude-sonnet-5-5",
        "the next round runs on the model they give"
    );
    assert_eq!(
        calls[1].session().0,
        "--session-id",
        "the build begins a session of its own, as the plan's ran on another model"
    );
}
