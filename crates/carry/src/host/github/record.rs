//! The record of the runs a check judged the last commit of a lot by, which the engine makes on that commit once the
//! check passed it, where the project's declaration asks for it (`publish_runs` of `[ci.full]`): a check run of the
//! engine's GitHub App, whose text is the record. A project's own check on main, which runs when main moves to that
//! commit, reads it to learn which runs of the full workflows judged the commit, and so whether it must check again
//! (`docs/installing.md` says how it verifies each part).
//!
//! The text is compact JSON in this order: `version` (1), `manifest`, the lot manifest exactly as the runs were given it,
//! `sha256`, the manifest's digest, and `runs`, one `{workflow, run, attempt}` for each full workflow in the order the
//! declaration lists them. The check run is made on the commit and nowhere else, so it holds for that commit alone, and
//! GitHub records which App made it, so that a reader needs no rule to tell who published it.
//!
//! A check run of the same name and text that the App made on the commit already stands for the record: a check asked
//! again after a stop finds it and makes none. One of another text is another record of the same commit, which the
//! reader takes as a conflict.

use decide::run::Failure;
use flow::agents::{CheckRecord, fill};
use serde::Serialize;

use super::api::{Api, CheckRun, NewCheckRun};
use super::fast::Adopted;
use super::lot::LotInput;
use crate::host::{Failed, HttpFailure, HttpRequest};

/// One run in the record: the workflow's file, the run's number and the attempt of the run that was judged.
#[derive(Serialize)]
struct Run<'a> {
    workflow: &'a str,
    run: u64,
    attempt: u64,
}

/// The record's text for these runs, each with its attempt, of a lot whose manifest `input` carries.
pub(super) fn text(input: &LotInput<'_>, runs: &[(&Adopted, u64)]) -> Result<String, Failed> {
    let runs: Vec<Run<'_>> = (runs.iter())
        .map(|(adopted, attempt)| Run {
            workflow: &adopted.workflow,
            run: adopted.run,
            attempt: *attempt,
        })
        .collect();
    let runs = serde_json::to_string(&runs)
        .map_err(|why| Failed::refused(format!("the record of the runs could not be encoded: {why}")))?;
    Ok(format!(
        r#"{{"version":1,"manifest":{},"sha256":"{}","runs":{runs}}}"#,
        input.manifest(),
        input.sha256
    ))
}

/// Whether GitHub refused the creation for want of permission: its refusal, of the kind no wait mends, with the status
/// 403.
pub(super) fn forbidden(failed: &Failed) -> bool {
    failed.kind == Some(Failure::Other)
        && failed.http
            == Some(HttpFailure {
                status: 403,
                request: HttpRequest::CreateCheckRun,
            })
}

/// The runs the record is made of, each with its attempt, in the order of the workflows.
type Attempts<'a> = Vec<(&'a Adopted, u64)>;

/// Each run the record is made of with its attempt, in the order of the workflows; or why the record cannot name a run,
/// where GitHub gave no attempt for it.
fn attempts<'a>(words: &CheckRecord, commit: &str, runs: &'a [Adopted]) -> Result<Attempts<'a>, Failed> {
    (runs.iter())
        .map(|adopted| match adopted.attempt {
            Some(attempt) => Ok((adopted, attempt)),
            None => {
                let run = adopted.run.to_string();
                let slots = [
                    ("workflow", adopted.workflow.as_str()),
                    ("run", run.as_str()),
                    ("url", adopted.url.as_str()),
                    ("commit", commit),
                ];
                Err(Failed::refused(fill(&words.no_attempt, &slots)))
            }
        })
        .collect()
}

/// The lines of the check run's summary, one for each run, as `run_line` says it.
fn lines(words: &CheckRecord, named: &[(&Adopted, u64)]) -> Vec<String> {
    (named.iter())
        .map(|(adopted, attempt)| {
            let (run, number) = (adopted.run.to_string(), attempt.to_string());
            let slots = [
                ("workflow", adopted.workflow.as_str()),
                ("run", run.as_str()),
                ("attempt", number.as_str()),
                ("url", adopted.url.as_str()),
            ];
            fill(&words.run_line, &slots)
        })
        .collect()
}

/// Records on `commit`, the last of a lot whose check passed, the runs it was judged by, as a check run of the App of this
/// id; gives the check run, the one that was made or the one an earlier check of the commit made with the same text.
/// `input` is the lot manifest the full workflows were given, none where the declaration gave them none, which the record
/// cannot be without. A failure to list or to make the check run is GitHub's, as it said it: a refusal for want of
/// permission is said with what the App needs.
pub(super) async fn publish(
    api: &impl Api,
    words: &CheckRecord,
    app: u64,
    commit: &str,
    input: Option<&LotInput<'_>>,
    runs: &[Adopted],
) -> Result<CheckRun, Failed> {
    let made = prepare(words, commit, input, runs)?;
    publish_record(api, words, app, &made).await
}

pub(super) fn prepare(
    words: &CheckRecord,
    commit: &str,
    input: Option<&LotInput<'_>>,
    runs: &[Adopted],
) -> Result<NewCheckRun, Failed> {
    let Some(input) = input else {
        return Err(Failed::refused(words.no_manifest.clone()));
    };
    let named = attempts(words, commit, runs)?;
    let text = text(input, &named)?;
    let made = NewCheckRun {
        name: words.name.clone(),
        commit: commit.to_string(),
        title: words.title.clone(),
        summary: fill(&words.summary, &[("runs", &lines(words, &named).join("\n"))]),
        text,
    };
    Ok(made)
}

/// Version two is needed only when at least one workflow ran on the machine.
/// Keep the manifest bytes and their digest exactly as the hosted workflows saw them.
pub(super) fn batch(
    words: &CheckRecord,
    commit: &str,
    input: Option<&LotInput<'_>>,
    runs: &[Adopted],
    proof: Option<&super::direct::whole::Proof>,
    given: &super::Given,
) -> Result<NewCheckRun, Failed> {
    let mut made = prepare(words, commit, input, runs)?;
    let Some(proof) = proof else { return Ok(made) };
    let input = input.ok_or("Missing lot manifest")?;
    let mut records = Vec::new();
    for workflow in &given.ci.as_ref().ok_or("Missing workflows")?.full.workflows {
        if proof.workflows.contains(workflow) {
            records.push(serde_json::json!({"workflow":workflow,"machine":proof.machine,"call":proof.call}));
            made.summary
                .push_str(&format!("\n{workflow} passed on {}.", proof.machine));
        } else {
            let run = runs
                .iter()
                .find(|r| &r.workflow == workflow)
                .ok_or_else(|| Failed::refused(format!("No passing run of {workflow}")))?;
            records.push(serde_json::json!({"workflow":workflow,"run":run.run,"attempt":run.attempt}));
        }
    }
    let records = serde_json::Value::Array(records);
    made.text = format!(
        r#"{{"version":2,"manifest":{},"sha256":"{}","runs":{records}}}"#,
        input.manifest(),
        input.sha256
    );
    Ok(made)
}

pub(super) async fn publish_record(
    api: &impl Api,
    words: &CheckRecord,
    app: u64,
    made: &NewCheckRun,
) -> Result<CheckRun, Failed> {
    let commit = made.commit.as_str();
    // The caller has pushed the commit successfully before publishing its record.
    let before = api
        .check_runs(commit, &made.name, app)
        .await
        .map_err(|failed| failed.retry_known_read(true))?;
    if let Some(same) = before.into_iter().find(|record| made.text == record.text) {
        return Ok(same);
    }
    api.create_check_run(made)
        .await
        .map_err(|failed| match forbidden(&failed) {
            true => failed.said(|why| fill(&words.refused, &[("commit", commit), ("why", &why)])),
            false => failed,
        })
}
