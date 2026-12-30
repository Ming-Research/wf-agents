//! The record of the runs a check judged the last commit of a lot by, which the host makes as a check run of the engine's
//! GitHub App once the check passed that commit, where the declaration asks for it (`publish_runs` of `[ci.full]`). Each
//! test here runs in well under a second alone, a repository on disk and GitHub in memory, and is the only one that holds
//! the check runs the host makes, with the order of that to the deletion of the check's branch.

use serde_json::{Value, json};

use super::super::api::CheckRun;
use super::super::fake::APP;
use super::super::fast::Adopted;
use super::super::lot::LotInput;
use super::super::record;
use super::*;
use crate::host::{LotEntry, Manifest};

/// The name the repository's words give the check run.
const NAME: &str = "wf-agents check";

fn red() -> Outcome {
    Outcome::Failed("failure".into())
}

/// A project that has the runs a check judged a commit by recorded on it, and names the input the full workflows are
/// given the lot manifest by, as its declaration must.
pub(super) fn publishing(config: &mut Config) {
    super::lots::with_manifest(config);
    config.ci.as_mut().expect("a declaration").full.publish_runs = true;
}

/// The JUnit of a run in which `tools::tests::b` passed or failed.
fn junit_b(passed: bool) -> Vec<(String, Vec<u8>)> {
    let outcome = if passed {
        ""
    } else {
        "<failure message=\"assertion failed\">thread 'tools::tests::b' panicked</failure>"
    };
    let xml = format!(
        r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b" time="0.3">{outcome}</testcase></testsuite></testsuites>"#
    );
    vec![("junit.xml".to_string(), xml.into_bytes())]
}

/// What the check run's text says, read as JSON.
fn record_of(made: &CheckRun) -> Value {
    serde_json::from_str(&made.text).expect("the record is JSON")
}

/// The commit's full workflows fail `tools::tests::b` and the commit fails it again when it is run again by name, so that
/// the check fails; on main's head the test passes, or fails too where `on_main` says so, which holds the commit.
fn fails_by_b(hub: &Hub, head: &str, on_main: bool) {
    let main = hub.main_on_github();
    (hub.github()).of_workflow(
        "ci.yml",
        head,
        vec![passed("lint"), check("test", red())],
        Some(("test-results", fast::junit())),
    );
    for (commit, passes) in [(head, false), (main.as_str(), !on_main)] {
        let test = if passes { passed("test") } else { check("test", red()) };
        (hub.github()).of_workflow(
            "fast.yml",
            commit,
            vec![passed("lint"), test],
            Some(("test-results", junit_b(passes))),
        );
    }
}

/// Nothing was asked of GitHub about the check runs of a commit, and none was made.
fn nothing_recorded(hub: &Hub) {
    let calls = hub.github().calls();
    assert!(hub.github().check_runs_made().is_empty(), "{calls:?}");
    assert!(
        !calls.contains(&"check_runs") && !calls.contains(&"create_check_run"),
        "{calls:?}"
    );
}

// The lot of one passes with its slow workflow run again for a job nothing explains, and that run again is attempt 2 of
// its run, as GitHub says one that a person ran again: exactly one check run of the engine's App is made on the commit,
// before the check's branch is deleted, and its text names the run again with attempt 2, the other workflow's first run,
// and the manifest and digest every run was dispatched with. A look for a check run of the engine's App, of its name,
// came first. Fails on main, where the host makes no check run; fails too where the first run of the slow workflow is
// named, where the runs are not in the declaration's order, or where the manifest is not the one the runs got.
#[tokio::test]
async fn a_passing_lot_of_one_gets_one_check_run_naming_the_runs_it_was_judged_by_before_its_branch_is_deleted() {
    let hub = Hub::new().with(super::again::two_full).with(publishing);
    let head = hub.committed().await;
    let green = Some(("test-results", fast::junit_green()));
    hub.github()
        .of_workflow("ci.yml", &head, vec![passed("lint"), passed("test")], green.clone());
    hub.github().of_workflow_in_turn(
        "slow.yml",
        &head,
        vec![
            (vec![check("proof", red())], green.clone()),
            (vec![passed("proof")], green),
        ],
    );
    hub.github().attempt_of("slow.yml", 1, Some(2));
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let made = hub.github().check_runs_made();
    assert_eq!(made.len(), 1, "{made:?}");
    let (on, made) = &made[0];
    assert_eq!(on, &head);
    assert_eq!((made.name.as_str(), made.app), (NAME, Some(APP)));
    assert!(
        verdict.notes.iter().any(|note| note.contains(&made.url)),
        "the note links the check run: {:?}",
        verdict.notes
    );
    // What the check run says is what the runs were dispatched with, and the runs that judged.
    let dispatched = super::lots::manifest_inputs(&hub, "review_manifest");
    assert_eq!(dispatched.len(), 3, "{dispatched:?}");
    let given: Value = serde_json::from_str(dispatched[0].2.as_deref().expect("a manifest")).unwrap();
    assert!(
        dispatched
            .iter()
            .all(|(_, _, input)| input.as_deref() == dispatched[0].2.as_deref()),
        "every run is given the same manifest"
    );
    let record = record_of(made);
    assert_eq!(record["version"], 1);
    assert_eq!(record["manifest"], given["manifest"]);
    assert_eq!(record["sha256"], given["sha256"]);
    assert_eq!(
        record["runs"],
        json!([
            {"workflow": "ci.yml", "run": hub.run_of("ci.yml"), "attempt": 1},
            {"workflow": "slow.yml", "run": 1002, "attempt": 2}
        ])
    );
    let asked = hub.github().check_runs_asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].commit, head);
    assert!(
        asked[0]
            .summary
            .contains("- slow.yml: run 1002, attempt 2: https://github.example/actions/runs/1002/attempts/2"),
        "{}",
        asked[0].summary
    );
    // The check run was made after it was looked for, with the engine's App and its name, and before the branch went.
    let calls = hub.github().asked();
    let at = |wanted: fn(&Asked) -> bool| calls.iter().position(wanted).expect("asked");
    let looked = at(|a| matches!(a, Asked::CheckRuns { app: APP, .. }));
    let recorded = at(|a| matches!(a, Asked::CheckRun { .. }));
    let deleted = at(|a| matches!(a, Asked::Delete(name) if name.starts_with("wf-check/")));
    assert!(looked < recorded && recorded < deleted, "{calls:?}");
    assert_eq!(
        calls[looked],
        Asked::CheckRuns {
            commit: head.clone(),
            name: NAME.to_string(),
            app: APP
        }
    );
}

// The record of two runs of a lot of two works, written for the synthetic lot of `research/lot-check-runs.md`, is the
// text Python's `json.dumps` with compact separators and `hashlib.sha256` make of the same: the manifest as the workflows
// are given it, its digest, and each run with its attempt, in this order. `docs/installing.md` gives the same example.
// Fails where a field is written in another order, a space is left in the text, or the manifest is not the one the
// digest is of.
#[test]
fn the_record_of_two_runs_of_a_lot_of_two_is_the_text_an_independent_encoder_makes() {
    let base = "a".repeat(40);
    let works = [(31, 71, "b", "1"), (12, 52, "c", "2")];
    let entries = works.map(|(work, item, head, commit)| LotEntry {
        work,
        item,
        head: head.repeat(40),
        commit: commit.repeat(40),
    });
    let input = LotInput::new("review_manifest", Manifest::new(&base, &entries).unwrap()).unwrap();
    let adopted = |workflow: &str, run: u64, attempt: u64| Adopted {
        workflow: workflow.to_string(),
        run,
        url: format!("https://github.example/actions/runs/{run}"),
        attempt: Some(attempt),
    };
    let (full, proof) = (adopted("full.yml", 7, 1), adopted("proof.yml", 8, 2));
    let text = record::text(&input, &[(&full, 1), (&proof, 2)]).unwrap();
    // Made by `json.dumps(..., separators=(",", ":"))` and `hashlib.sha256` of Python, not by this crate.
    let expected = concat!(
        r#"{"version":1,"manifest":{"version":1,"base":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","works":["#,
        r#"{"work":31,"item":71,"head":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","commit":"1111111111111111111111111111111111111111"},"#,
        r#"{"work":12,"item":52,"head":"cccccccccccccccccccccccccccccccccccccccc","commit":"2222222222222222222222222222222222222222"}],"#,
        r#""tail":"2222222222222222222222222222222222222222"},"#,
        r#""sha256":"99bc03033b2e830d5d43671290c759bdaed15e2566ebaf6d831de861d81f24ed","#,
        r#""runs":[{"workflow":"full.yml","run":7,"attempt":1},{"workflow":"proof.yml","run":8,"attempt":2}]}"#
    );
    assert_eq!(text, expected);
}

// A tail that failed, one that is held for what fails on main's head as well, and a project whose declaration does not ask
// for the record, which passes: none gets a check run, and GitHub is asked nothing of the check runs of the commit. Fails
// where the check records a verdict that is no pass, or where a project that did not ask for it is.
#[tokio::test]
async fn a_failed_tail_gets_no_check_run_and_no_call_about_one() {
    let hub = Hub::new().with(publishing);
    let head = hub.committed().await;
    fails_by_b(&hub, &head, false);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert!(verdict.failed.is_some(), "{verdict:?}");
    nothing_recorded(&hub);
}

#[tokio::test]
async fn a_held_tail_gets_no_check_run_and_no_call_about_one() {
    let hub = Hub::new().with(publishing);
    let head = hub.committed().await;
    fails_by_b(&hub, &head, true);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert!(verdict.held.is_some() && verdict.failed.is_none(), "{verdict:?}");
    nothing_recorded(&hub);
}

#[tokio::test]
async fn a_passing_tail_of_a_project_that_does_not_ask_for_the_record_gets_no_check_run_and_no_call_about_one() {
    let hub = Hub::new().with(super::lots::with_manifest);
    let head = hub.committed().await;
    hub.green(&head);
    let verdict = hub.verdict(&head).await.unwrap().expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    nothing_recorded(&hub);
}

// GitHub refuses the check run for want of the permission, `HTTP 403`: the round fails with GitHub's words and the words
// that name the permission the App needs, of the kind a refusal is, and the check's branch is left, as for any round with
// no verdict. Any other refusal is GitHub's words alone. Fails where the branch is deleted, where the permission is not
// named, or where it is named for a refusal that is no 403.
#[tokio::test]
async fn a_check_run_github_refuses_fails_the_round_with_its_words_and_leaves_the_branch() {
    let hub = Hub::new().with(publishing);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github()
        .refuse_check_run("HTTP 403: Resource not accessible by integration");
    let failed = hub.failing(&head).await.unwrap_err();
    assert!(
        failed.why.contains("HTTP 403: Resource not accessible by integration"),
        "{}",
        failed.why
    );
    assert!(failed.why.contains("Checks at read and write"), "{}", failed.why);
    assert_eq!(failed.kind, Some(Failure::Other));
    let left = run(
        &hub.github().bare,
        &["for-each-ref", "--format=%(refname)", "refs/heads/wf-check/"],
    );
    assert!(left.contains("refs/heads/wf-check/"), "the branch stays: {left:?}");
    hub.github().refuse_check_run("HTTP 422: Validation Failed");
    let failed = hub.failing(&head).await.unwrap_err();
    assert_eq!(failed.why, "HTTP 422: Validation Failed");
}

// GitHub gives no attempt for a run the check judged by: the record cannot name it, and the round fails saying which run,
// with no check run made. Fails where an attempt is made up, or where a record is made without it.
#[tokio::test]
async fn a_run_judged_by_with_no_attempt_fails_the_round_and_no_check_run_is_made() {
    let hub = Hub::new().with(publishing);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().attempt_of("ci.yml", 0, None);
    let failed = hub.failing(&head).await.unwrap_err();
    assert!(
        failed.why.contains("GitHub gave no attempt for the run 1000 of ci.yml"),
        "{}",
        failed.why
    );
    assert!(hub.github().check_runs_made().is_empty());
    assert!(!hub.github().calls().contains(&"create_check_run"));
}

// The declaration has the runs recorded but names no input to give the full workflows the lot manifest by. The engine
// refuses such a declaration when it reads it, so only a host given one so meets this: a tail that passed fails the round
// with the words `no_manifest` of the repository's check.toml, and the check's branch stays. No check run is made, and
// GitHub is asked nothing of the check runs of the commit. Fails where the record is skipped for want of the manifest, or
// where a manifest is made up for it.
#[tokio::test]
async fn a_passing_tail_to_be_recorded_with_no_manifest_input_fails_the_round_and_no_check_run_is_made() {
    let hub =
        Hub::new().with(|config: &mut Config| config.ci.as_mut().expect("a declaration").full.publish_runs = true);
    let head = hub.committed().await;
    hub.green(&head);
    let failed = hub.failing(&head).await.unwrap_err();
    assert_eq!(failed.why, crate::acts::words().check.record.no_manifest);
    nothing_recorded(&hub);
    let left = run(
        &hub.github().bare,
        &["for-each-ref", "--format=%(refname)", "refs/heads/wf-check/"],
    );
    assert!(left.contains("refs/heads/wf-check/"), "the branch stays: {left:?}");
}

#[tokio::test]
async fn batch_publication_waits_for_the_landing_and_replay_finds_the_same_record() {
    let hub = Hub::new().with(publishing);
    let head = hub.committed().await;
    let base = hub.main_on_github();
    let place = hub.place();
    let b = branch(&place);
    let entries = [LotEntry::new(&b, head.clone(), head.clone())];
    let record = std::sync::OnceLock::new();
    let mut manifest = Manifest::new(&base, &entries).unwrap();
    manifest.publication = Some(&record);
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", fast::junit_green())),
    );
    let verdict = hub
        .host
        .judge(
            &b,
            manifest,
            &hub.host.check_settings(),
            &crate::host::Part::Whole,
            hub.round(),
            &Mutex::new(()),
            &mut Stop::never(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!((verdict.failed, verdict.held), (None, None));
    nothing_recorded(&hub);
    let payload = record.get().unwrap();
    assert!(hub.host.publish_batch(&base, payload).await.is_err());
    for _ in 0..2 {
        hub.host.publish_batch(&head, payload).await.unwrap();
    }
    assert_eq!(hub.github().check_runs_made().len(), 1);
}
