//! The models an agents' program runs, as the program says them itself ([`program::Program::models_start`]): what the
//! Settings view offers for a level. The program is started under no account and in a home and a directory of settings
//! of its own, made for the one start and taken away after it, so that it reads nothing of the owner's and nothing of
//! an account.

use std::time::Duration;

use program::{Model, Program};
use service::{Clock, SystemClock};
use work::Time;

use crate::programs::Purpose;
use crate::{cli, process};

/// How long the program is given to say its models: it answers in under a second, with nothing to wait for.
const WAIT: Duration = Duration::from_secs(20);

/// Asks the program, started by this command, which models it runs: when it answered, and the models; or why it could
/// not be asked or its answer not read, with what it wrote on its standard error where it wrote anything.
pub async fn ask(program: &dyn Program, command: &str) -> Result<(Time, Vec<Model>), String> {
    let home = tempfile::tempdir().map_err(|e| format!("a directory to run {command} in cannot be made: {e}"))?;
    let start = program.models_start();
    let mut child = crate::programs::command(Purpose::Models(command));
    child
        .args(&start.args)
        .env_clear()
        .envs(crate::programs::kept().iter().cloned())
        .envs(program.variables())
        .env(cli::HOME, home.path())
        .current_dir(home.path());
    if let Some(directory) = program.directory() {
        child.env(directory, home.path());
    }
    let answered = |line: &[u8]| program.models_answered(line);
    let output = process::output_until(child, &start.stdin, WAIT, &answered)
        .await
        .map_err(String::from)?;
    let models = program.models_read(&output.stdout).map_err(|why| {
        let said = process::tail(String::from_utf8_lossy(&output.stderr).trim().as_bytes());
        match said.is_empty() {
            true => why,
            false => format!("{why}; the program said: {said}"),
        }
    })?;
    let now = SystemClock
        .now()
        .map_err(|clock| format!("when {command} said its models cannot be read: {clock}"))?;
    Ok((now, models))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A program in this directory that runs these lines of `sh`, by its path.
    fn stand_in(dir: &std::path::Path, lines: &str) -> String {
        let at = dir.join("claude");
        std::fs::write(&at, format!("#!/bin/sh\n{lines}\n")).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        at.display().to_string()
    }

    // The program is asked in a home of its own, and is ended at its answer though it would run on: its answer here
    // holds the home it was given, and it then sleeps past the wait. Fails where the engine's own home is given it, or
    // where the start waits for the program to end.
    #[tokio::test]
    async fn a_program_is_asked_its_models_in_a_home_of_its_own_and_ended_at_its_answer() {
        let dir = tempfile::tempdir().unwrap();
        let command = stand_in(
            dir.path(),
            r#"read asked
printf '{"type":"control_response","response":{"request_id":"models","response":{"models":[{"resolvedModel":"%s","supportedEffortLevels":["high"]}]}}}\n' "$HOME"
sleep 60"#,
        );
        let (_, models) = ask(&claude::Claude, &command).await.expect("the program answers");
        let [model] = &models[..] else { panic!("{models:?}") };
        assert_eq!(model.efforts, [program::Effort::High]);
        let own = std::env::var("HOME").unwrap();
        assert_ne!(model.name, own, "the home is not the engine's");
        assert!(!std::path::Path::new(&model.name).exists(), "the home is taken away");
    }

    // Fails where a program that ends with no answer is taken for one that runs no model, or its own words are lost.
    #[tokio::test]
    async fn a_program_that_gives_no_answer_is_said_with_its_own_words() {
        let dir = tempfile::tempdir().unwrap();
        let command = stand_in(dir.path(), "echo 'unknown option' >&2; exit 1");
        assert_eq!(
            ask(&claude::Claude, &command).await,
            Err("claude gave no answer to the request for its models; the program said: unknown option".to_string())
        );
    }
}
