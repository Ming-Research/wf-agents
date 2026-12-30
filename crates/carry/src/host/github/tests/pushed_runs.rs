//! The run that the push of a call's branch starts, of a workflow a request of `run_tests` names in `workflows`: the
//! engine finds it among the runs of the commit pushed, by the file of its workflow and the branch, follows it by its
//! number, and says its jobs, their steps and what each step printed. It starts none, lists no runs of a workflow on
//! main, and reads one that someone cancelled as it ended. A run that does not complete in the time the fast workflow
//! may take is cancelled once. A test that goes through the waits does so on the stopped clock: a run may take ten
//! seconds there, and the CI three to start it.

use super::super::api::{Check, Outcome, Run, RunAt, Step};
use super::super::fake::CLOCK_START;
use super::*;
use crate::host::Named;
use store::Storage;

const WORKFLOW: &str = "tmp-install.yml";
const PATH: &str = ".github/workflows/tmp-install.yml";
const WORKFLOW_CALL: HaltId = HaltId(111);

fn named_workflows(names: &[&str]) -> Named {
    Named {
        workflows: names.iter().map(|name| name.to_string()).collect(),
        ..Named::default()
    }
}

fn run(id: u64, completed: bool, cancelled: bool) -> Run {
    Run {
        source: None,
        id,
        title: "tmp".to_string(),
        started: true,
        completed,
        conclusion: completed.then(|| if cancelled { "cancelled" } else { "success" }.to_string()),
        url: format!("https://github.example/actions/runs/{id}"),
        took: None,
        cancelled_after: None,
        created: CLOCK_START,
        attempt: Some(1),
    }
}

fn step(name: &str, outcome: Outcome, took: Option<u64>) -> Step {
    Step {
        name: name.to_string(),
        outcome,
        took,
        reported_time: None,
    }
}

/// The lines of a job's log, as GitHub keeps them: each after the time it was written.
fn stamped(lines: &[&str]) -> String {
    format!("\u{feff}{}", stamped_at(0, lines))
}

fn stamped_at(second: u8, lines: &[&str]) -> String {
    (lines.iter().enumerate())
        .map(|(n, line)| format!("2026-11-21T09:48:{second:02}.{n:09}Z {line}\n"))
        .collect()
}

/// The log of a job that checked the commit out, ran a script that printed two lines, and was cleaned up after.
fn bench_log(error: bool) -> String {
    let mut lines = vec![
        "Current runner version: '2.329.0'",
        "##[group]Run actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "with:",
        "  persist-credentials: false",
        "##[endgroup]",
        "##[group]Run ./bench.sh",
        "./bench.sh",
        "shell: /usr/bin/bash -e {0}",
        "##[endgroup]",
        "install A: 41 ms",
        "install B: 57 ms",
    ];
    if error {
        lines.push("##[error]Process completed with exit code 1.");
    }
    lines.extend([
        "Post job cleanup.",
        "[command]/usr/bin/git version",
        "git version 2.43.0",
        "Cleaning up orphan processes",
    ]);
    stamped(&lines)
}

fn measure(id: u64, outcome: Outcome) -> Check {
    Check {
        id,
        steps: vec![
            step("Set up job", Outcome::Passed, Some(1)),
            step("Run ./bench.sh", outcome.clone(), Some(3)),
            step("Post Run actions/checkout", Outcome::Passed, None),
        ],
        ..check("measure", outcome)
    }
}

/// A call of `run_tests` that names these, on the work's last commit; `starts` is given the branch the call pushes to,
/// to make the runs that push starts. The result, and that branch.
async fn followed(hub: &Hub, named: &Named, starts: impl FnOnce(&str)) -> (Result<Option<String>, Failed>, String) {
    followed_under(hub, named, hub.call(), &mut Stop::never(), starts).await
}

/// [`followed`] as the call `call` is asked, with this stop.
async fn followed_under(
    hub: &Hub,
    named: &Named,
    call: Asking,
    stop: &mut Stop,
    starts: impl FnOnce(&str),
) -> (Result<Option<String>, Failed>, String) {
    let place = hub.place();
    let trial = super::super::trial_branch(&branch(&place), call);
    starts(&trial);
    let said = hub
        .host
        .run_tests(&branch(&place), named, call, &tokio::sync::Mutex::new(()), stop)
        .await;
    (said, trial)
}

/// Makes the runs these workflows have, as the push of main's head to main started them, with these jobs: a branch that
/// exists on GitHub already, so that a test that follows them has no push of its own to wait for. The workflows' names.
fn started_on_main(hub: &Hub, started: Vec<(&str, Run, Vec<Check>)>) -> Vec<String> {
    let head = hub.main_on_github();
    let mut workflows = Vec::new();
    for (name, made, jobs) in started {
        hub.github()
            .starts_on_push(&head, &format!(".github/workflows/{name}"), "main", made, jobs);
        workflows.push(name.to_string());
    }
    workflows
}

/// What the runs of these workflows that the push of main's head to main started are followed to say, as a call of
/// `run_tests` has them followed once it pushed, and how long the engine took, on the clock the test runs on.
async fn follow_on_main(hub: &Hub, workflows: &[String]) -> (Result<Option<String>, Failed>, Duration) {
    follow_on_main_with(hub, workflows, &Stop::never()).await
}

async fn follow_on_main_with(
    hub: &Hub,
    workflows: &[String],
    stop: &Stop,
) -> (Result<Option<String>, Failed>, Duration) {
    let head = hub.main_on_github();
    let given = hub.host.given();
    let fast = &given.ci.as_ref().expect("a declaration").fast;
    let pushing = super::super::pushed::Pushing {
        commit: &head,
        branch: "main",
        workflows,
        fast,
    };
    let began = tokio::time::Instant::now();
    let said = match hub.host.pushed_limit(stop) {
        Ok(()) => hub.host.push_started(&pushing, stop).await,
        Err(held) => Err(held),
    };
    (said, began.elapsed())
}

/// [`started_on_main`] and then [`follow_on_main`].
async fn followed_on_main(
    hub: &Hub,
    started: Vec<(&str, Run, Vec<Check>)>,
) -> (Result<Option<String>, Failed>, Duration) {
    let workflows = started_on_main(hub, started);
    follow_on_main(hub, &workflows).await
}

/// The time a run may take, the time the CI may take to start it, and how often it is looked at, where a test goes
/// through the waits on the stopped clock: a wait costs no time there, and the time the clock shows at the end is the
/// sum of the waits.
fn slow_runs(config: &mut Config) {
    config.fast_poll = Duration::from_secs(1);
    config.start = Duration::from_secs(3);
    config.ci.as_mut().expect("a declaration").fast.too_long = "10s".to_string();
    config.machines = Arc::new(Machines::new(Arc::new(service::TokioClock::new(work::Time(
        CLOCK_START,
    )))));
}

/// No call starts or lists the runs of a workflow on main.
fn assert_no_dispatch_and_no_list_of_a_workflows_runs(hub: &Hub) {
    assert!(hub.dispatched().is_empty(), "{:?}", hub.dispatched());
    let calls = hub.github().calls();
    for call in ["dispatch", "runs", "runs_since", "latest_runs"] {
        assert!(!calls.contains(&call), "{call}: {calls:?}");
    }
}

// An empty jobs list is not a verdict. The result says GitHub's startup failure or that it gave no conclusion.
#[tokio::test(start_paused = true)]
async fn a_workflow_without_jobs_reports_its_conclusion_or_says_it_is_unknown() {
    let hub = Hub::new().with(slow_runs);
    let unknown = Run {
        conclusion: None,
        ..run(4998, true, false)
    };
    let failure = Run {
        conclusion: Some("startup_failure".to_string()),
        ..run(4999, true, false)
    };
    let (said, _) = followed_on_main(
        &hub,
        vec![
            ("tmp-unknown.yml", unknown, Vec::new()),
            (WORKFLOW, failure, Vec::new()),
        ],
    )
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.contains("/runs/4998): GitHub gave no conclusion."), "{said}");
    assert!(said.contains("/runs/4999): GitHub reports startup_failure."), "{said}");
}

// The run the push started of a workflow named is said with its link and how it came, each job as a result says a job,
// each job's steps as GitHub lists them, and what each step of the workflow printed, as a failed test's output is: the
// checkout, which printed nothing, and the runner's set-up are not given. The branch survives a repeat of the call
// and is cleaned up when the work ends. Nothing is dispatched.
#[tokio::test]
async fn the_run_a_push_started_of_a_workflow_named_is_said_with_its_jobs_its_steps_and_what_each_step_printed() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().logged(77, &bench_log(false));
    let call = hub.call();
    let named = named_workflows(&[WORKFLOW]);
    let (said, trial) = followed_under(&hub, &named, call, &mut Stop::never(), |trial| {
        hub.github().starts_on_push(
            &head,
            PATH,
            trial,
            run(5000, true, false),
            vec![measure(77, Outcome::Passed)],
        );
    })
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    for line in [
        format!(
            "The workflow {WORKFLOW} ran on the commit {head} (https://github.example/actions/runs/5000): GitHub \
             reports success."
        ),
        "- measure: passed in 60 s https://github.example/checks/measure".to_string(),
        "  Its steps:\n    - Set up job: passed in 1 s\n    - Run ./bench.sh: passed in 3 s\n    - Post Run \
         actions/checkout: passed"
            .to_string(),
        "  The step that began with the line Run ./bench.sh printed:\n  What it said:\n```\ninstall A: 41 ms\n\
         install B: 57 ms\n```"
            .to_string(),
    ] {
        assert!(said.contains(&line), "{line}\n\n{said}");
    }
    for left_out in [
        "Current runner version",
        "The step that began with the line Run actions/checkout",
    ] {
        assert!(!said.contains(left_out), "{left_out}\n\n{said}");
    }
    assert_no_dispatch_and_no_list_of_a_workflows_runs(&hub);
    let asked = hub.github().asked();
    assert!(asked.contains(&Asked::CommitRuns {
        commit: head,
        branch: trial.clone()
    }));
    assert!(hub.trials().contains(&trial), "the result has not been saved yet");
    let moved = commit(&hub.place().dir, "later.txt", "a later commit");
    hub.github()
        .starts_on_push(&moved, PATH, &trial, run(5002, true, false), Vec::new());
    let (again, _) = followed_under(&hub, &named, call, &mut Stop::never(), |_| {}).await;
    assert_eq!(again.unwrap().unwrap(), said);
    assert!(!hub.github().asked().contains(&Asked::CommitRuns {
        commit: moved,
        branch: trial.clone()
    }));
    assert!(!hub.github().asked().contains(&Asked::Delete(trial.clone())));
    hub.host.end(&branch(&hub.place()), Ended::Merged(None)).await.unwrap();
    assert!(!hub.trials().contains(&trial));
    assert!(hub.github().asked().contains(&Asked::Delete(trial)));
}

// The competing push already has main's commit. One commit-tree makes the newer SHA without a checkout or file changes.
fn trial_branch_race_commits(hub: &Hub) -> (String, String) {
    let repo = &hub.repo.project.repo;
    let original = hub.main_on_github();
    super::run(repo, &["update-ref", &hub.host.kept_main(), &original]);
    let tree = format!("{original}^{{tree}}");
    let newer = super::run(repo, &["commit-tree", &tree, "-p", &original, "-m", "A later commit"]);
    (original, newer)
}

#[tokio::test]
async fn a_trial_branch_creation_rejected_by_the_clients_lease_is_held() {
    let hub = Hub::new();
    let (original, newer) = trial_branch_race_commits(&hub);
    let call = hub.call();
    let trial = super::super::trial_branch(&branch(&hub.place()), call);
    let reference = format!("refs/heads/{trial}");
    super::run(&hub.github().bare, &["update-ref", &reference, &original]);

    let failed = hub
        .host
        .push_to(&newer, &reference, super::super::Push::Create)
        .await
        .expect_err("the competing push already created the ref");
    assert!(failed.why.contains("(stale info)"), "{failed:?}");
    assert!(
        failed
            .hindrance
            .is_some_and(|held| held.obstacle == decide::Obstacle::Fault),
        "the tool needs a held response to retry: {failed:?}"
    );
    assert_eq!(super::run(&hub.github().bare, &["rev-parse", &reference]), original);
}

#[tokio::test]
async fn a_trial_branch_created_during_receive_supplies_the_commit_after_the_push_fails() {
    let hub = Hub::new();
    let (original, newer) = trial_branch_race_commits(&hub);
    let place = hub.place();
    std::fs::create_dir_all(place.dir.parent().unwrap()).unwrap();
    super::run(
        &hub.repo.project.repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            &place.branch,
            place.dir.to_str().unwrap(),
            &newer,
        ],
    );
    let call = hub.call();
    let trial = super::super::trial_branch(&branch(&place), call);
    let reference = format!("refs/heads/{trial}");
    // The update hook runs after the server advertises its refs, just before it commits the update.
    hub.github().hooked(
        "update",
        &format!("case \"$1\" in\n'{reference}') exec git update-ref \"$1\" {original} ;;\n*) exit 1 ;;\nesac\n"),
    );

    let named = Named {
        commit: Some(newer.clone()),
        ..named_workflows(&[WORKFLOW])
    };
    let (said, _) = followed_under(&hub, &named, call, &mut Stop::never(), |trial| {
        hub.github()
            .starts_on_push(&original, PATH, trial, run(5004, true, false), Vec::new());
    })
    .await;
    let said = said
        .expect("read the run after the branch was created on the server")
        .unwrap();
    assert!(said.contains(&format!("ran on the commit {original}")), "{said}");
    assert!(said.contains("/runs/5004"), "{said}");
    assert!(!hub.github().asked().contains(&Asked::CommitRuns {
        commit: newer,
        branch: trial
    }));
}

// A job that failed is said as one, with the step GitHub lists as failed, and what the step printed ends with the
// runner's error line. The run's own verdict is a failure. Milliseconds alone.
#[tokio::test]
async fn a_job_of_the_run_that_failed_is_said_with_the_error_its_step_ended_with() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().logged(78, &bench_log(true));
    let failed = Outcome::Failed("failure".to_string());
    let run = Run {
        conclusion: Some("failure".to_string()),
        ..run(5001, true, false)
    };
    let (said, _) = followed(&hub, &named_workflows(&[WORKFLOW]), |trial| {
        hub.github()
            .starts_on_push(&head, PATH, trial, run, vec![measure(78, failed)]);
    })
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    for line in [
        "GitHub reports failure".to_string(),
        "- measure: failed (failure) in 60 s https://github.example/checks/measure".to_string(),
        "    - Run ./bench.sh: failed (failure) in 3 s".to_string(),
        "install B: 57 ms\n##[error]Process completed with exit code 1.\n```".to_string(),
    ] {
        assert!(said.contains(&line), "{line}\n\n{said}");
    }
}

// A run is the one of the file named on the branch the push was to: a run of another file on that branch, and one of
// the file named on another branch that GitHub holds at the commit too, are not taken for it, and where none is listed
// in the time the CI may take to start the result says so, with the branches a workflow must start on. On the stopped
// clock.
#[tokio::test(start_paused = true)]
async fn a_run_of_another_file_or_branch_is_not_the_one_named() {
    let hub = Hub::new().with(slow_runs);
    let head = hub.main_on_github();
    crate::git::tests::run(&hub.github().bare, &["branch", "wf-try/another-work/call/1", &head]);
    hub.github().starts_on_push(
        &head,
        PATH,
        "wf-try/another-work/call/1",
        run(5101, true, false),
        Vec::new(),
    );
    started_on_main(&hub, vec![("other.yml", run(5100, true, false), Vec::new())]);
    let (said, waited) = follow_on_main(&hub, &[WORKFLOW.to_string()]).await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(
        said.contains(&format!(
            "GitHub listed no run of the workflow {WORKFLOW} for the push of the commit {head} to the branch main \
             after 3 seconds. The file must be in the commit, and its `on.push.branches` must match `wf-try/**`."
        )),
        "{said}"
    );
    assert!(!said.contains("ran on the commit"), "{said}");
    assert!(
        waited >= Duration::from_secs(3),
        "the time the CI may take to start: {waited:?}"
    );
}

// A list of the runs the push started that holds only some of them says nothing of whether the run of the file named
// was started, and the result says that, not that none was listed. On the stopped clock.
#[tokio::test(start_paused = true)]
async fn a_list_that_holds_only_some_of_the_runs_is_not_taken_for_no_run() {
    let hub = Hub::new().with(slow_runs);
    let head = hub.main_on_github();
    hub.github().lists_only_some_pushed_runs();
    started_on_main(&hub, vec![("other.yml", run(5600, true, false), Vec::new())]);
    let (said, _) = follow_on_main(&hub, &[WORKFLOW.to_string()]).await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(
        said.contains(&format!(
            "GitHub lists only some of the runs the push of the commit {head} started, and none of them is a run of \
             the workflow {WORKFLOW}, so whether it was started cannot be told."
        )),
        "{said}"
    );
    assert!(!said.contains("GitHub listed no run"), "{said}");
}

// A run listed only after some looks, as GitHub lists a run moments after it is made, is found all the same.
// Milliseconds alone.
#[tokio::test]
async fn a_run_listed_only_after_some_looks_is_found() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().lists_pushed_runs_after(3);
    let (said, _) = followed(&hub, &named_workflows(&[WORKFLOW]), |trial| {
        hub.github().starts_on_push(
            &head,
            PATH,
            trial,
            run(5102, true, false),
            vec![check("measure", Outcome::Passed)],
        );
    })
    .await;
    assert!(said.unwrap().expect("nothing stopped it").contains("ran on the commit"));
}

// A workflow discovered after the measurement queued cannot replace the queue notice or clear its pause number.
#[tokio::test(start_paused = true)]
async fn a_pushed_run_found_while_a_measurement_waits_keeps_the_wait_and_pause_number() {
    let hub = Hub::new().with(slow_runs);
    let workflows = started_on_main(&hub, vec![(WORKFLOW, run(5150, true, false), Vec::new())]);
    let head = hub.main_on_github();
    let given = hub.host.given();
    let pushing = super::super::pushed::Pushing {
        commit: &head,
        branch: "main",
        workflows: &workflows,
        fast: &given.ci.as_ref().expect("a declaration").fast,
    };
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let saying = service::CallReply::new(WORK, HaltId(1), to).saying();
    let stop = Stop::never()
        .saying(saying)
        .measurements(Some(service::MeasurementWatch::fixed(false)), false);
    let waiting = service::Along::WaitsForMachine {
        machine: "nuc".to_string(),
        since: 100,
        behind: None,
    };
    stop.say_measurement_wait(waiting.clone(), 7);
    let said = hub
        .host
        .push_started(&pushing, &stop)
        .await
        .unwrap()
        .expect("read the run");
    assert!(said.contains("/runs/5150"), "{said}");
    let places: Vec<_> = std::iter::from_fn(|| came.try_recv().ok())
        .filter_map(|msg| match msg {
            service::Message::Along {
                along,
                measurement_pause,
                ..
            } => Some((along, measurement_pause)),
            _ => None,
        })
        .collect();
    assert_eq!(places, [(Some(waiting), Some(7))]);
}

// A run that has not completed in the time the fast workflow may take is cancelled once, and said so with its jobs as
// they ended and what their logs printed; it starts nothing. On the stopped clock.
#[tokio::test(start_paused = true)]
async fn a_run_not_complete_in_the_time_the_fast_workflow_may_take_is_cancelled_once() {
    let hub = Hub::new().with(slow_runs);
    hub.github().logged(79, &bench_log(false));
    let (said, _) = followed_on_main(
        &hub,
        vec![(WORKFLOW, run(5200, false, false), vec![measure(79, Outcome::Pending)])],
    )
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(
        said.contains("the run did not complete within 10 seconds, the time it may take, and the engine cancelled it."),
        "{said}"
    );
    assert!(!said.contains("waiting for a runner"), "{said}");
    assert!(said.contains("install B: 57 ms"), "{said}");
    let cancels = (hub.github().asked().into_iter())
        .filter(|asked| matches!(asked, Asked::Cancel(5200)))
        .count();
    assert_eq!(cancels, 1);
    assert_no_dispatch_and_no_list_of_a_workflows_runs(&hub);
}

// Queue time counts toward the run's limit. The result names the labels the waiting job asked for before cancellation.
// On the stopped clock.
#[tokio::test(start_paused = true)]
async fn a_run_cancelled_while_a_job_waited_for_a_runner_says_which_labels_it_asked_for() {
    let hub = Hub::new().with(slow_runs);
    let waiting = Check {
        labels: vec!["self-hosted".to_string(), "gpu".to_string()],
        ..check("measure", Outcome::Queued)
    };
    let began = tokio::time::Instant::now();
    let (said, _) = followed_on_main(&hub, vec![(WORKFLOW, run(5201, false, false), vec![waiting])]).await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(
        said.contains(
            "A job was still waiting for a runner when the engine cancelled the run; it asked for gpu, self-hosted, \
             and none of them may be online."
        ),
        "{said}"
    );
    let cancels = hub.github().cancels_at();
    let [(5201, cancelled)] = cancels.as_slice() else {
        panic!("expected one cancellation of run 5201, got {cancels:?}");
    };
    let elapsed = cancelled.duration_since(began);
    assert!(
        (Duration::from_secs(10)..Duration::from_secs(11)).contains(&elapsed),
        "the queued run was cancelled after {elapsed:?}"
    );
}

// A run someone cancelled before the engine looked is read as it ended, said to be cancelled, with its jobs: nothing is
// dispatched in its place and nothing is cancelled. Milliseconds alone.
#[tokio::test]
async fn a_run_someone_cancelled_is_said_as_it_ended_and_nothing_is_started_in_its_place() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let cancelled = Check {
        outcome: Outcome::Broken("cancelled".to_string()),
        ..check("measure", Outcome::Passed)
    };
    hub.github()
        .logged(check("measure", Outcome::Passed).id, &bench_log(false));
    let (said, _) = followed(&hub, &named_workflows(&[WORKFLOW]), |trial| {
        hub.github()
            .starts_on_push(&head, PATH, trial, run(5300, true, true), vec![cancelled]);
    })
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(
        said.contains("the run was cancelled, and its jobs are as they stood"),
        "{said}"
    );
    assert!(
        said.contains("- measure: ended without judging the code (cancelled)"),
        "{said}"
    );
    assert_no_dispatch_and_no_list_of_a_workflows_runs(&hub);
    assert!(!(hub.github().asked().iter()).any(|asked| matches!(asked, Asked::Cancel(_))));
}

// Two workflows named are each said, in the order named, one after the other in the result. Milliseconds alone.
#[tokio::test]
async fn two_workflows_named_are_each_said_in_the_order_named() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let (said, _) = followed(&hub, &named_workflows(&["tmp-b.yml", "tmp-a.yml"]), |trial| {
        for (n, name) in ["tmp-a", "tmp-b"].into_iter().enumerate() {
            hub.github().starts_on_push(
                &head,
                &format!(".github/workflows/{name}.yml"),
                trial,
                run(5400 + n as u64, true, false),
                vec![check(name, Outcome::Passed)],
            );
        }
    })
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    let (b, a) = (
        said.find("The workflow tmp-b.yml ran"),
        said.find("The workflow tmp-a.yml ran"),
    );
    assert!(b.is_some() && a.is_some() && b < a, "{said}");
    assert_eq!(
        hub.github()
            .calls()
            .into_iter()
            .filter(|call| *call == "commit_runs")
            .count(),
        1
    );
}

#[tokio::test]
async fn a_long_workflow_report_leaves_room_for_the_next_workflows_checkout_error() {
    let hub = Hub::new();
    let report = "The first workflow's report";
    let cause = "fatal: repository not found";
    let error = "##[error]The process '/usr/bin/git' failed with exit code 128";
    let first = (1..=6)
        .map(|id| {
            let mut log = stamped(&[
                "##[group]Run ./bench.sh",
                "./bench.sh",
                "shell: /usr/bin/bash -e {0}",
                "##[endgroup]",
                report,
            ]);
            log.push_str(&stamped_at(1, &["Another line of report details"; 140]));
            hub.github().logged(id, &log);
            Check {
                name: format!("report {id}"),
                ..measure(id, Outcome::Passed)
            }
        })
        .collect();
    let failed = Outcome::Failed("failure".into());
    let mut checkout = measure(7, failed.clone());
    checkout.steps = vec![step("Run actions/checkout@v7", failed, Some(3))];
    let mut checkout_log = stamped(&[
        "##[group]Run actions/checkout@v7",
        "with:",
        "  fetch-depth: 0",
        "##[endgroup]",
        "##[group]Fetching the repository",
    ]);
    let fetch_detail = "Some lines from the checkout command's output";
    checkout_log.push_str(&stamped_at(1, &[fetch_detail; 120]));
    checkout_log.push_str(&stamped_at(2, &[cause]));
    checkout_log.push_str(&stamped_at(3, &[fetch_detail; 120]));
    checkout_log.push_str(&stamped_at(4, &[error]));
    hub.github().logged(7, &checkout_log);
    let (said, _) = followed_on_main(
        &hub,
        vec![
            (WORKFLOW, run(5401, true, false), first),
            (
                "tmp-next.yml",
                Run {
                    conclusion: Some("failure".into()),
                    ..run(5402, true, false)
                },
                vec![checkout],
            ),
        ],
    )
    .await;
    let said = said.unwrap().unwrap();
    let call = HaltId(1);
    let name = crate::tools::RUN_TESTS.to_string();
    let mut work = work::Work::default();
    work.halts.insert(
        call,
        work::Halt::Asked(work::Ask::Tool {
            name: name.clone(),
            input: serde_json::json!({"workflows":[WORKFLOW,"tmp-next.yml"]}).to_string(),
        }),
    );
    work.results.insert(call, said.clone().into());
    let tools = BTreeMap::from([(name.clone(), hub.host.tool().unwrap().clone())]);
    let dir = tempfile::tempdir().unwrap();
    let words = crate::tools::tests::results_words();
    let shown = crate::tools::given(&work, &tools, &words, dir.path(), [call]);
    let given = &shown[&call].full;
    assert!(given.contains(report));
    let next = "The workflow tmp-next.yml ran";
    assert!(
        given
            .lines()
            .any(|line| line.starts_with(next) && line.ends_with("GitHub reports failure."))
            && given.contains(cause),
        "the first workflow hid the checkout failure"
    );
    let (body, notice) = given.rsplit_once("\n\n").unwrap();
    assert!(body.len() <= tools[&name].given.as_ref().unwrap().bound && notice.contains("is in the file"));
    let checkout_only = &said[said.find(next).unwrap()..];
    let given = tools[&name].shortened(checkout_only);
    assert!(
        given.contains(error),
        "shortening a single checkout section hid its error"
    );
    assert!(given.contains(cause), "the checkout's exit status hid the Git error");
    crate::tools::keep_wholes(&work, &tools, dir.path(), [call])
        .await
        .unwrap();
    let whole = std::fs::read_to_string(dir.path().join("1.txt")).unwrap();
    let positions = [report, next, "##[group]Fetching the repository", cause, error].map(|text| {
        whole
            .find(text)
            .expect("the full result retains this part of the input")
    });
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "the full result preserves the input order"
    );
    assert_eq!(whole, said);
}

// A project that declares no workflows has no time a run may take: the request is refused before anything is pushed.
// Milliseconds alone.
#[tokio::test]
async fn a_request_of_workflows_is_refused_where_the_project_declares_none() {
    let hub = Hub::new().with(|config| config.ci = None);
    let head = hub.committed().await;
    let (said, trial) = followed(&hub, &named_workflows(&[WORKFLOW]), |trial| {
        hub.github()
            .starts_on_push(&head, PATH, trial, run(5500, true, false), Vec::new());
    })
    .await;
    let said = said.unwrap().expect("said");
    assert!(said.contains("the project declares no workflows"), "{said}");
    assert!(
        !hub.github().asked().contains(&Asked::Delete(trial)),
        "nothing was pushed"
    );
}

// A workflow named is followed for its own sake and is no run of the fast workflow's: what it took is not a reading of
// how long a test or a job took, so the call says no `Timed` for it, and says the one reading of the tests it ran
// beside. The fast run's reading arriving shows the channel hears a reading, so one missing for the workflow is its
// absence. Milliseconds alone.
#[tokio::test]
async fn a_workflow_named_is_followed_with_no_reading_of_how_long_it_took_beside_the_tests_that_have_one() {
    let hub = super::direct::hosted_only(Hub::new());
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("test")],
        Some(("test-results", super::fast::junit_green())),
    );
    let call = hub.call();
    let (mut stop, mut said) = super::fast::hosted(call, &[]);
    let named = Named {
        tests: vec!["tools::tests::a".to_string()],
        ..named_workflows(&[WORKFLOW])
    };
    let (result, _) = followed_under(&hub, &named, call, &mut stop, |trial| {
        hub.github().starts_on_push(
            &head,
            PATH,
            trial,
            run(5700, true, false),
            vec![measure(90, Outcome::Passed)],
        );
    })
    .await;
    let result = result.unwrap().expect("nothing stopped it");
    assert!(result.contains("1 of the 1 tests passed."), "{result}");
    assert!(
        result.contains(&format!("The workflow {WORKFLOW} ran on the commit")),
        "{result}"
    );
    let readings = super::ends::timed(&mut said);
    let read: Vec<(work::Source, &str)> = (readings.iter())
        .map(|reading| (reading.source, reading.workflow.as_str()))
        .collect();
    assert_eq!(read, [(work::Source::Fast, "fast.yml")]);
    let asked = hub.github().calls();
    let discovered = asked.iter().position(|call| *call == "commit_runs").expect("listed");
    let dispatched = asked.iter().position(|call| *call == "dispatch").expect("dispatched");
    assert!(discovered < dispatched, "{asked:?}");
}

// Two workflows named whose runs never complete are followed together: each is cancelled once the time the fast
// workflow may take has passed, and the call has waited for that time once, not once for each. On the stopped clock, so
// that the time waited is the engine's own steps and a wait one after the other would show as twice as long.
#[tokio::test(start_paused = true)]
async fn two_workflows_named_are_followed_together_and_the_call_waits_the_time_a_run_may_take_once() {
    let hub = Hub::new().with(slow_runs);
    let (said, waited) = followed_on_main(
        &hub,
        vec![
            ("tmp-a.yml", run(5800, false, false), vec![check("a", Outcome::Pending)]),
            ("tmp-b.yml", run(5801, false, false), vec![check("b", Outcome::Pending)]),
        ],
    )
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    for name in ["tmp-a.yml", "tmp-b.yml"] {
        assert!(
            said.contains(&format!("The workflow {name} ran on the commit")),
            "{said}"
        );
    }
    assert_eq!(said.matches("did not complete within 10 seconds").count(), 2, "{said}");
    let cancels: Vec<u64> = (hub.github().asked().into_iter())
        .filter_map(|asked| match asked {
            Asked::Cancel(run) => Some(run),
            _ => None,
        })
        .collect();
    assert_eq!(cancels.len(), 2, "each run is cancelled once: {cancels:?}");
    // A run is looked at each second, so it is cancelled at the tenth, and found cancelled at the eleventh.
    assert!(
        waited >= Duration::from_secs(10) && waited < Duration::from_secs(15),
        "the time of one run, not of two: {waited:?}"
    );
}

// A run cancelled that GitHub does not end is waited for a time the run may take more, no more, and said as it stands
// beside the words that say it was cancelled and not ended: its job is not taken for one GitHub listed after it listed
// the run as completed, which it never did, and it is cancelled once. On the stopped clock.
#[tokio::test(start_paused = true)]
async fn a_run_cancelled_that_github_does_not_end_is_said_so_with_its_jobs_as_they_stand() {
    let hub = Hub::new().with(slow_runs);
    hub.github().hold_cancels();
    hub.github()
        .logged(check("measure", Outcome::Pending).id, &bench_log(false));
    let (said, waited) = followed_on_main(
        &hub,
        vec![(
            WORKFLOW,
            run(5900, false, false),
            vec![check("measure", Outcome::Pending)],
        )],
    )
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(
        said.contains(
            "the run did not complete within 10 seconds, the time it may take, and the engine cancelled it, but \
             GitHub had not ended it"
        ),
        "{said}"
    );
    assert!(said.contains("- measure: not complete"), "{said}");
    assert!(!said.contains("after it listed the run as completed"), "{said}");
    assert!(
        said.contains("install B: 57 ms"),
        "the log of the job as it stands is read: {said}"
    );
    let cancels = (hub.github().asked().into_iter())
        .filter(|asked| matches!(asked, Asked::Cancel(5900)))
        .count();
    assert_eq!(cancels, 1, "cancelled once, though it did not end");
    // The time a run may take before it is cancelled, and the same after: no wait for its jobs to settle beside.
    assert!(
        waited >= Duration::from_secs(20) && waited < Duration::from_secs(25),
        "twice the time a run may take: {waited:?}"
    );
}

// A log GitHub no longer has, or refuses to give, does not take the run's jobs and steps from the result: it says that
// the log of the job could not be read, and why. A log that GitHub's fault or the network keeps from being read for now
// holds the call instead, as a log of a fast run does, so that asking again reads it. On the stopped clock.
#[tokio::test(start_paused = true)]
async fn a_log_that_cannot_be_read_is_said_so_beside_the_jobs_and_steps_and_one_not_read_for_now_holds_the_call() {
    let hub = Hub::new().with(slow_runs);
    let workflows = started_on_main(
        &hub,
        vec![(WORKFLOW, run(6000, true, false), vec![measure(91, Outcome::Passed)])],
    );
    hub.github().refuse_log(Some("HTTP 503: Service Unavailable"));
    let (held, _) = follow_on_main(&hub, &workflows).await;
    let held = held.expect_err("held");
    assert_eq!(
        held.hindrance,
        Some(decide::Hindrance {
            obstacle: decide::Obstacle::Fault,
            retry: None
        })
    );
    hub.github().refuse_log(Some("HTTP 410: Gone"));
    let (said, _) = follow_on_main(&hub, &workflows).await;
    let said = said.unwrap().expect("nothing stopped it");
    for line in [
        "- measure: passed in 60 s https://github.example/checks/measure",
        "    - Run ./bench.sh: passed in 3 s",
        "  Its log could not be read: HTTP 410: Gone",
    ] {
        assert!(said.contains(line), "{line}\n\n{said}");
    }
    assert!(!said.contains("What it said"), "{said}");
}

// A fault reading one workflow ends the wait before another reaches its cancellation time.
#[tokio::test(start_paused = true)]
async fn a_fault_following_one_workflow_ends_the_wait_for_the_others() {
    let hub = Hub::new().with(slow_runs);
    hub.github().refuse_log(Some("HTTP 503: Service Unavailable"));
    let (said, _) = followed_on_main(
        &hub,
        vec![
            ("tmp-a.yml", run(6030, false, false), vec![check("a", Outcome::Pending)]),
            ("tmp-b.yml", run(6031, true, false), vec![measure(95, Outcome::Passed)]),
        ],
    )
    .await;
    assert!(said.expect_err("held").hindrance.is_some());
    assert!(!hub.github().asked().contains(&Asked::Cancel(6030)));
}

// The words that say who ended a run must be true when the call is asked again. A call that cancelled a run for taking
// too long and was then held, by a log GitHub's fault kept from being read, is asked again and finds the run cancelled:
// it must not say that someone else cancelled it. On the stopped clock.
#[tokio::test(start_paused = true)]
async fn a_run_the_engine_cancelled_is_not_said_to_be_cancelled_by_someone_else_when_the_call_is_asked_again() {
    let hub = Hub::new().with(slow_runs);
    let workflows = started_on_main(
        &hub,
        vec![(WORKFLOW, run(6100, false, false), vec![measure(92, Outcome::Pending)])],
    );
    hub.github().logged(92, &bench_log(false));
    hub.github().refuse_log(Some("HTTP 503: Service Unavailable"));
    let (held, _) = follow_on_main(&hub, &workflows).await;
    held.expect_err("held by the log");
    hub.github().refuse_log(None);
    let (said, _) = follow_on_main(&hub, &workflows).await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(!said.contains("cancelled by someone else"), "{said}");
    assert!(
        said.contains("the run was cancelled, and its jobs are as they stood"),
        "{said}"
    );
    assert!(
        said.contains("install B: 57 ms"),
        "the log GitHub failed to give is read the second time: {said}"
    );
}

// A job that did not run has no log to ask for. The run's own conclusion and the skipped job are both reported.
// Milliseconds alone.
#[tokio::test]
async fn a_skipped_job_has_no_log_asked_for_and_does_not_keep_a_run_from_passing() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().logged(95, &bench_log(false));
    let skipped = check("deploy", Outcome::Skipped);
    let skipped_id = skipped.id;
    let (said, _) = followed(&hub, &named_workflows(&[WORKFLOW]), |trial| {
        hub.github().starts_on_push(
            &head,
            PATH,
            trial,
            run(6200, true, false),
            vec![measure(95, Outcome::Passed), skipped],
        );
    })
    .await;
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.contains("GitHub reports success"), "{said}");
    assert!(said.contains("- deploy: did not run"), "{said}");
    assert!(!said.contains("could not be read"), "{said}");
    assert_eq!(hub.github().logs_asked(), [95], "no log of job {skipped_id}");
}

// A call told to stop while it follows a run gives nothing, cancels nothing and starts nothing: the run goes on at
// GitHub and the call, asked again, finds it. On the stopped clock.
#[tokio::test(start_paused = true)]
async fn a_call_told_to_stop_while_it_follows_a_run_cancels_nothing_and_says_nothing() {
    let hub = Hub::new().with(slow_runs);
    let workflows = started_on_main(
        &hub,
        vec![(WORKFLOW, run(6300, false, false), vec![measure(96, Outcome::Pending)])],
    );
    let head = hub.main_on_github();
    let given = hub.host.given();
    let fast = &given.ci.as_ref().expect("a declaration").fast;
    let pushing = super::super::pushed::Pushing {
        commit: &head,
        branch: "main",
        workflows: &workflows,
        fast,
    };
    let (tell, told) = tokio::sync::watch::channel(false);
    let stop = Stop::told_by(told);
    let (reading, release) = hub.github().hold_next_current_run();
    let (said, ()) = tokio::join!(hub.host.push_started(&pushing, &stop), async {
        reading
            .await
            .expect("status and jobs were read before the deadline check");
        tell.send(true).expect("told");
    });
    assert!(said.unwrap().is_none(), "told to stop, it says nothing");
    assert!(release.send(()).is_err(), "the pending read was dropped");
    assert!(!(hub.github().asked().iter()).any(|asked| matches!(asked, Asked::Cancel(_))));
    assert_no_dispatch_and_no_list_of_a_workflows_runs(&hub);
    let attempt = RunAt {
        id: 6300,
        attempt: Some(1),
    };
    let (runs, jobs) = (hub.github().run_looked().len(), hub.github().jobs_looked().len());
    assert!(runs > 0 && jobs > 0);
    let fresh = Duration::from_secs(60);
    hub.host.looks.run(hub.github(), attempt, fresh).await.unwrap();
    hub.host.looks.jobs(hub.github(), attempt, fresh).await.unwrap();
    assert_eq!(
        hub.github().run_looked().len(),
        runs + 1,
        "the abandoned run's status was cleared"
    );
    assert_eq!(
        hub.github().jobs_looked().len(),
        jobs + 1,
        "the abandoned run's jobs were cleared"
    );
    assert!(hub.github().run_looked().last().unwrap().counted);
    assert!(hub.github().jobs_looked().last().unwrap().counted);
}

// The workflow log keeps CRLF text, groups and backticks. The agent sees the start and end of long step output and can
// read the omitted middle in the file named in its result. The passing checkout and report use the log shape from
// GitHub run 52043016962. This test sends the result through clipping and file writing without a new push.
#[tokio::test]
async fn what_a_step_printed_is_given_whole_whatever_it_printed() {
    let hub = Hub::new();
    let middle = "measurement from the middle of the step";
    let tail = "last measurement from the step";
    let padding = "one line of the measurement command's output";
    let checkout = "Run actions/checkout@v7";
    let fetch = "##[group]Fetching the repository";
    let diagnostic = "error: Example.lean:102:66: Application type mismatch";
    let mut lines = vec![
        "##[group]Run actions/checkout@v7",
        "with:",
        "  fetch-depth: 0",
        "##[endgroup]",
        fetch,
        " * [new branch]            example -> origin/example",
        "##[endgroup]",
        "##[group]Run ./bench.sh",
        "./bench.sh",
        "shell: /usr/bin/bash -e {0}",
        "##[endgroup]",
        diagnostic,
        "start \u{1b}[32mgreen\u{1b}[0m",
        "##[group]Inner",
        "inside\ttabbed",
        "##[endgroup]",
        "say ##[group]Run fake in the middle",
        "```",
        "done",
    ];
    lines.extend(std::iter::repeat_n(padding, 80));
    lines.push(middle);
    lines.extend(std::iter::repeat_n(padding, 80));
    lines.extend([
        tail,
        "Cleaning up orphan processes in the benchmark",
        "measurement printed after the cleanup message",
        "##[group]Run benchmarks",
        "env:",
        "  elapsed_ms: 41",
        "##[endgroup]",
        "##[group]Run printf result",
        "printf result",
        "shell: printed by the step",
        "##[endgroup]",
        "Post job cleanup.",
    ]);
    let log = stamped(&lines).replace('\n', "\r\n");
    hub.github().logged(97, &log);
    let mut job = measure(97, Outcome::Passed);
    job.steps.insert(1, step(checkout, Outcome::Passed, Some(27)));
    let (said, _) = followed_on_main(&hub, vec![(WORKFLOW, run(6400, true, false), vec![job])]).await;
    let said = said.unwrap().expect("nothing stopped it");
    let body =
        "start green\n##[group]Inner\ninside\ttabbed\n##[endgroup]\nsay ##[group]Run fake in the middle\n```\ndone";
    assert!(said.contains(&format!("````\n{diagnostic}\n{body}\n")), "{said}");
    assert!(said.contains(&format!("\n{tail}\n````")), "{said}");
    assert_eq!(said.matches("The step that began with the line").count(), 1, "{said}");
    assert!(
        said.contains(
            "The runner's header for the step Run actions/checkout@v7:\n  What it said:\n```\n\
            ##[group]Run actions/checkout@v7\nwith:\n  fetch-depth: 0\n##[endgroup]\n```"
        ),
        "{said}"
    );
    assert!(
        said.contains("The successful checkout step Run actions/checkout@v7 printed:"),
        "{said}"
    );
    assert!(
        said.contains(
            "These log lines could not be assigned to a step:\n  What it said:\n```\n\
            Cleaning up orphan processes in the benchmark\nmeasurement printed after the cleanup message\n\
            ##[group]Run benchmarks\nenv:\n  elapsed_ms: 41\n##[endgroup]\n```"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "The runner's header for the step Run printf result:\n  What it said:\n```\n\
            ##[group]Run printf result\nprintf result\nshell: printed by the step\n##[endgroup]\n```"
        ),
        "{said}"
    );
    assert!(!said.contains('\r') && !said.contains('\u{1b}'), "{said:?}");

    let dir = tempfile::tempdir().unwrap();
    let call = HaltId(1);
    let name = crate::tools::RUN_TESTS.to_string();
    let mut work = work::Work::default();
    work.halts.insert(
        call,
        work::Halt::Asked(work::Ask::Tool {
            name: name.clone(),
            input: serde_json::json!({"workflows": [WORKFLOW]}).to_string(),
        }),
    );
    work.results.insert(call, said.clone().into());
    let tools = BTreeMap::from([(name, hub.host.tool().unwrap().clone())]);
    let words = crate::tools::tests::results_words();
    let shown = crate::tools::given(&work, &tools, &words, dir.path(), [call]);
    let given = &shown[&call].full;
    let report_at = given.find(diagnostic).expect("the passing step's diagnostic is given");
    assert!(given.find(fetch).is_none_or(|fetch_at| report_at < fetch_at), "{given}");
    assert!(
        !given.contains(fetch) && !given.contains("The runner's header for the step"),
        "{given}"
    );
    assert!(
        given.contains(&format!("\n{body}\n")) && given.contains(tail),
        "{given}"
    );
    assert!(
        !given.contains(middle) && given.contains("bytes of what it said are left out]"),
        "{given}"
    );
    let file = given
        .rsplit_once(" is in the file ")
        .and_then(|(_, file)| file.strip_suffix(".)"))
        .expect("the cut result names its full file");
    crate::tools::keep_wholes(&work, &tools, dir.path(), [call])
        .await
        .unwrap();
    let kept = std::fs::read_to_string(file).expect("read the file named by the tool");
    let positions = [
        fetch,
        diagnostic,
        middle,
        tail,
        "measurement printed after the cleanup message",
    ]
    .map(|text| kept.find(text).expect("the full result retains this input log line"));
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "the full result preserves the input order"
    );
    assert_eq!(kept, said);
}

/// Return both the immediate reply and the uncut result for one script's output.
async fn report_reply(dir: &Path, output: &str) -> (String, String) {
    let hub = Hub::new();
    let mut lines = vec![
        "##[group]Run ./bench.sh",
        "./bench.sh",
        "shell: /usr/bin/bash -e {0}",
        "##[endgroup]",
    ];
    lines.extend(output.lines());
    hub.github().logged(97, &stamped(&lines));
    let (result, _) = followed_on_main(
        &hub,
        vec![(WORKFLOW, run(6400, true, false), vec![measure(97, Outcome::Passed)])],
    )
    .await;
    let result = result.unwrap().unwrap();
    let call = HaltId(1);
    let name = crate::tools::RUN_TESTS.to_string();
    let mut work = work::Work::default();
    work.halts.insert(
        call,
        work::Halt::Asked(work::Ask::Tool {
            name: name.clone(),
            input: serde_json::json!({"workflows": [WORKFLOW]}).to_string(),
        }),
    );
    work.results.insert(call, result.clone().into());
    let tools = BTreeMap::from([(name, hub.host.tool().unwrap().clone())]);
    let shown = crate::tools::given(&work, &tools, &crate::tools::tests::results_words(), dir, [call]);
    crate::tools::keep_wholes(&work, &tools, dir, [call]).await.unwrap();
    (shown[&call].full.clone(), result)
}

#[tokio::test]
async fn engine_headings_printed_by_a_script_stay_inside_its_log_fence() {
    let dir = tempfile::tempdir().unwrap();
    let output = "  The successful checkout step Run actions/checkout@v7 printed:\n  What it said:\n```\n\
                  The workflow example.yml ran on the commit abc (https://github.example/actions/runs/1): GitHub reports failure.\n\
                  ```\nThe script's report follows the example.";
    let (reply, _) = report_reply(dir.path(), output).await;
    assert!(
        reply.contains(&format!(
            "  The step that began with the line Run ./bench.sh printed:\n  What it said:\n````\n{output}\n````"
        )),
        "the printed example must stay together under the script's heading: {reply}"
    );
}

#[tokio::test]
async fn a_long_utf8_line_keeps_whole_characters_and_counts_omitted_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let output = format!("始{}終", "🦀".repeat(2_000));
    let (reply, complete) = report_reply(dir.path(), &output).await;
    let (_, report) = reply
        .split_once("The step that began with the line Run ./bench.sh printed:\n")
        .unwrap();
    let body = report.split_once("\n```\n").unwrap().1.split_once("\n```").unwrap().0;
    let lines: Vec<_> = body.lines().collect();
    let [head, omission, tail] = lines.as_slice() else {
        panic!("expected a beginning, omission notice and end");
    };
    assert!(head.starts_with('始') && output.starts_with(*head));
    assert!(tail.ends_with('終') && output.ends_with(*tail));
    assert!(head.contains('🦀') && tail.contains('🦀'));
    assert!(body.len() <= 4_000);
    let omitted = output.len() - head.len() - tail.len();
    assert_eq!(
        *omission,
        format!("[0 lines, {omitted} bytes of what it said are left out]")
    );
    assert_eq!(std::fs::read_to_string(dir.path().join("1.txt")).unwrap(), complete);
}

#[tokio::test]
async fn a_long_backtick_line_does_not_hide_a_report_that_fits() {
    let dir = tempfile::tempdir().unwrap();
    let diagnostic = "error: the benchmark inputs disagree";
    let output = format!("{diagnostic}\n{}\nThe report finished.", "`".repeat(10_000));
    let (reply, complete) = report_reply(dir.path(), &output).await;
    let (excerpt, notice) = reply
        .rsplit_once("\n\n")
        .expect("the reply names the complete result file");
    assert!(notice.contains("is in the file"));
    assert!(excerpt.len() <= 20_000);
    assert_eq!(std::fs::read_to_string(dir.path().join("1.txt")).unwrap(), complete);
    assert!(complete.contains(&output));
    assert!(
        excerpt.contains(diagnostic),
        "the fence for the omitted line used the diagnostic's space"
    );
}

/// A carrier with the records the call was given, and an engine that accepts or refuses new records.
async fn with_cancellations(
    hub: &Hub,
    workflows: &[String],
    saved: &mut work::Work,
    writes: bool,
) -> (Result<Option<String>, Failed>, Duration) {
    with_cancellation_saves(hub, workflows, saved, |_| writes).await
}

async fn with_cancellation_saves(
    hub: &Hub,
    workflows: &[String],
    saved: &mut work::Work,
    mut keep: impl FnMut(&work::Work) -> bool,
) -> (Result<Option<String>, Failed>, Duration) {
    let (to, mut from) = tokio::sync::mpsc::unbounded_channel();
    let call = WORKFLOW_CALL;
    let stop = Stop::never()
        .workflow_call(call, Arc::new(saved.clone()))
        .hosting(service::CallReply::new(WORK, call, to).hosting());
    let following = follow_on_main_with(hub, workflows, &stop);
    tokio::pin!(following);
    loop {
        tokio::select! {
            result = &mut following => return result,
            message = from.recv() => {
                let Some(service::Message::HappenedAndKept {
                    event: engine::Event::WorkflowCancel { key, state }, kept, ..
                }) = message else { panic!("expected a cancellation record") };
                assert_eq!(key.call, call);
                assert_eq!(key.repository, hub.github().repository());
                let record = (key, state.answered());
                let mut took = false;
                if saved.workflow_cancellations.get(&record).is_none() {
                    let mut next = saved.clone();
                    let at = next.tick();
                    next.workflow_cancellations.insert(record, work::WorkflowCancellation { at, state });
                    took = keep(&next);
                    if took {
                        *saved = next;
                    }
                }
                kept.send(took).expect("the host waits for the record");
            }
        }
    }
}

fn cancellation_hub() -> Hub {
    Hub::new().with(slow_runs)
}

// GitHub accepted the first POST and kept the run active. Interrupt the wait after six seconds, then reconstruct the
// call from the saved records. It has four seconds left and does not POST again, even after an expired wait.
#[tokio::test(start_paused = true)]
async fn a_retry_does_not_repeat_a_cancellation_github_has_accepted() {
    let hub = cancellation_hub();
    hub.github().hold_cancels();
    let workflows = started_on_main(
        &hub,
        vec![(WORKFLOW, run(6500, false, false), vec![measure(97, Outcome::Pending)])],
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(store::FILE);
    let mut store = store::Store::open(&path).unwrap();
    let mut saved = work::Work::default();
    let asking_run = RunId(1);
    saved.records.push_started(decide::Started {
        run: asking_run,
        cell: "check".into(),
        at: decide::Seq(1),
        because: Vec::new(),
        basis: BTreeMap::new(),
    });
    saved.records.push_halted(decide::Halted {
        halt: WORKFLOW_CALL,
        run: asking_run,
        on: None,
        at: decide::Seq(2),
    });
    saved.halts.insert(
        WORKFLOW_CALL,
        work::Halt::Asked(work::Ask::Tool {
            name: crate::tools::RUN_TESTS.to_string(),
            input: serde_json::json!({"workflows": [WORKFLOW]}).to_string(),
        }),
    );
    saved.moments.push(work::Moment {
        from: decide::Seq(1),
        at: work::Time(CLOCK_START),
        launch: None,
        applied: None,
    });
    let (_, number) = store
        .add(
            &store::First {
                title: "Read a pushed workflow".to_string(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            },
            "check",
            work::Time(CLOCK_START),
            &saved,
            store::Dependents::default(),
        )
        .unwrap();
    {
        let follow = with_cancellation_saves(&hub, &workflows, &mut saved, |next| {
            store.save(number, next).expect("record kept before acknowledgement");
            true
        });
        tokio::pin!(follow);
        tokio::select! {
            () = tokio::time::sleep(Duration::from_secs(16)) => {}
            got = &mut follow => panic!("expected the wait to be interrupted: {got:?}"),
        }
    }
    drop(store);
    let reopen = || store::Store::open(&path).unwrap().load(number).unwrap();
    let mut saved = reopen();
    assert_eq!(saved.workflow_cancellations.len(), 2);
    let (said, waited) = with_cancellations(&hub, &workflows, &mut saved, false).await;
    assert!(
        (Duration::from_secs(3)..Duration::from_secs(5)).contains(&waited),
        "{waited:?}"
    );
    let said = said.unwrap().expect("result at the original deadline");
    assert!(said.contains("but GitHub had not ended it"), "{said}");
    let mut saved = reopen();
    let (said, waited) = with_cancellations(&hub, &workflows, &mut saved, false).await;
    assert!(waited < Duration::from_secs(1), "{waited:?}");
    assert!(said.unwrap().unwrap().contains("but GitHub had not ended it"));
    hub.github().end_first_attempt(6500, "cancelled");
    started_on_main(
        &hub,
        vec![(
            WORKFLOW,
            Run {
                attempt: Some(2),
                ..run(6500, true, false)
            },
            vec![measure(170, Outcome::Passed)],
        )],
    );
    hub.github().logged(97, &bench_log(true));
    hub.github().logged(
        170,
        &bench_log(false).replace("install A: 41 ms", "second attempt only"),
    );
    let (said, _) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    let said = said.unwrap().unwrap();
    assert!(said.contains("the engine cancelled it"), "{said}");
    assert!(said.contains("ended without judging the code (cancelled)"), "{said}");
    assert!(said.contains("Process completed with exit code 1"), "{said}");
    assert!(!said.contains("second attempt only"), "{said}");
    let cancelled: Vec<_> = hub.github().cancels_at().into_iter().map(|(id, _)| id).collect();
    assert_eq!(cancelled, [6500]);
}

// A store that cannot save the intent leaves GitHub untouched. A subsequent POST with a lost answer is never sent
// again. A pre-existing intent on another call covers a crash before sending, which recovers in exactly the same way.
#[tokio::test(start_paused = true)]
async fn an_intent_without_an_answer_is_never_sent_on_recovery() {
    let hub = cancellation_hub();
    let workflows = started_on_main(&hub, vec![(WORKFLOW, run(6501, false, false), Vec::new())]);
    let mut saved = work::Work::default();
    let (refused, _) = with_cancellations(&hub, &workflows, &mut saved, false).await;
    assert!(
        refused
            .expect_err("the intent could not be saved")
            .why
            .contains("could not keep")
    );
    assert!(hub.github().cancels_at().is_empty());
    assert_eq!(saved.workflow_cancellations.len(), 0);

    hub.github().lose_cancel_reply();
    let (lost, _) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    assert!(lost.expect_err("answer lost").why.contains("503"));
    assert_eq!(saved.workflow_cancellations.len(), 1);
    let (said, _) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    assert!(
        said.unwrap()
            .unwrap()
            .contains("the outcome of the cancellation request is unknown")
    );
    assert_eq!(hub.github().cancels_at().len(), 1);

    let workflows = started_on_main(&hub, vec![("tmp-before-send.yml", run(6502, false, false), Vec::new())]);
    let key = work::WorkflowCancelKey {
        call: WORKFLOW_CALL,
        repository: hub.github().repository().to_string(),
        run: 6502,
    };
    let at = saved.tick();
    saved.workflow_cancellations.insert(
        (key, false),
        work::WorkflowCancellation {
            at,
            state: work::WorkflowCancelState::Intent {
                time: work::Time(CLOCK_START),
                limit_ms: 10_000,
                queued: None,
            },
        },
    );
    let (said, waited) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    assert!(waited < Duration::from_secs(1), "{waited:?}");
    assert!(
        said.unwrap()
            .unwrap()
            .contains("the outcome of the cancellation request is unknown")
    );
    assert_eq!(hub.github().cancels_at().len(), 1);
}

// Even without a cancellation record, a retry after a log fault uses the first execution's outcome and log.
#[tokio::test(start_paused = true)]
async fn a_log_read_retried_after_a_rerun_still_returns_the_first_attempt() {
    let hub = cancellation_hub();
    let workflows = started_on_main(
        &hub,
        vec![(
            WORKFLOW,
            Run {
                conclusion: Some("failure".to_string()),
                ..run(6503, true, false)
            },
            vec![measure(98, Outcome::Failed("failure".to_string()))],
        )],
    );
    hub.github().refuse_log(Some("HTTP 503: Service Unavailable"));
    let (held, _) = follow_on_main(&hub, &workflows).await;
    assert!(held.expect_err("the first attempt's log was held").hindrance.is_some());
    started_on_main(
        &hub,
        vec![(
            WORKFLOW,
            Run {
                attempt: Some(2),
                ..run(6503, true, false)
            },
            vec![measure(99, Outcome::Passed)],
        )],
    );
    hub.github().refuse_log(None);
    hub.github().logged(98, &bench_log(true));
    hub.github()
        .logged(99, &bench_log(false).replace("install A: 41 ms", "second attempt only"));
    let (said, _) = follow_on_main(&hub, &workflows).await;
    let said = said.unwrap().expect("the first attempt");
    assert!(said.contains("GitHub reports failure"), "{said}");
    assert!(said.contains("Process completed with exit code 1"), "{said}");
    assert!(!said.contains("second attempt only"), "{said}");
    assert_eq!(hub.github().logs_asked(), [98, 98]);
    assert!(hub.github().cancels_at().is_empty());

    hub.github().hide_current_attempt();
    let (said, _) = follow_on_main(&hub, &workflows).await;
    let said = said
        .unwrap()
        .expect("the first attempt when the listing omits its number");
    assert!(
        said.contains("GitHub reports failure") && !said.contains("second attempt only"),
        "{said}"
    );
    assert_eq!(hub.github().logs_asked(), [98, 98, 98]);
}

#[tokio::test(start_paused = true)]
async fn a_rerun_between_status_and_jobs_does_not_change_the_jobs_or_share_their_cache() {
    let hub = cancellation_hub();
    let first = Run {
        conclusion: Some("failure".to_string()),
        ..run(6507, true, false)
    };
    let workflows = started_on_main(
        &hub,
        vec![(
            WORKFLOW,
            first,
            vec![measure(102, Outcome::Failed("failure".to_string()))],
        )],
    );
    hub.github().logged(102, &bench_log(true));
    hub.github().logged(103, "second attempt only");
    let (began, release) = hub.github().hold_next_jobs();
    let second = RunAt::from(6507);
    let rerun = async {
        began.await.expect("the first attempt's jobs were requested");
        started_on_main(
            &hub,
            vec![(
                WORKFLOW,
                Run {
                    attempt: Some(2),
                    ..run(6507, true, false)
                },
                vec![measure(103, Outcome::Passed)],
            )],
        );
        release.send(()).expect("the jobs request is waiting");
    };
    let ((said, _), ()) = tokio::join!(follow_on_main(&hub, &workflows), rerun);
    let said = said.unwrap().unwrap();
    assert!(
        said.contains("GitHub reports failure") && said.contains("Process completed with exit code 1"),
        "{said}"
    );
    assert_eq!(hub.github().logs_asked(), [102]);
    assert!(hub.github().cancels_at().is_empty());

    let first = RunAt {
        attempt: Some(1),
        ..second
    };
    let fresh = Duration::from_secs(60);
    let looks = &hub.host.looks;
    assert_eq!(looks.run(hub.github(), second, fresh).await.unwrap().attempt, Some(2));
    assert_eq!(looks.run(hub.github(), first, fresh).await.unwrap().attempt, Some(1));
    assert_eq!(looks.jobs(hub.github(), second, fresh).await.unwrap()[0].id, 103);
    assert_eq!(looks.jobs(hub.github(), first, fresh).await.unwrap()[0].id, 102);
}

// A missing current attempt prevents the run-ID-only cancellation. A known newer attempt also prevents it, even
// when the bounded wait finds the original attempt unfinished.
#[tokio::test(start_paused = true)]
async fn a_cancellation_requires_the_first_attempt_to_be_the_current_one() {
    let hub = cancellation_hub();
    let workflows = started_on_main(
        &hub,
        vec![(
            WORKFLOW,
            run(6504, false, false),
            vec![check("runner", Outcome::Queued)],
        )],
    );
    started_on_main(
        &hub,
        vec![(
            WORKFLOW,
            Run {
                attempt: Some(2),
                ..run(6504, true, false)
            },
            Vec::new(),
        )],
    );
    let mut saved = work::Work::default();
    let (said, waited) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    let said = said.unwrap().unwrap();
    assert!(said.contains("GitHub reports a newer attempt"));
    assert!(said.contains("- runner:"));
    assert!(
        (Duration::from_secs(10)..Duration::from_secs(11)).contains(&waited),
        "{waited:?}"
    );

    hub.github().hide_current_attempt();
    // A new deadline case for the same fixture run, on a clock that has already advanced ten seconds.
    started_on_main(
        &hub,
        vec![(
            "tmp-unknown.yml",
            Run {
                created: hub.host.config.machines.now().unwrap().0,
                ..run(6508, false, false)
            },
            vec![check("runner", Outcome::Queued)],
        )],
    );
    let workflows = ["tmp-unknown.yml".to_string()];
    let (said, waited) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    let said = said.unwrap().unwrap();
    assert!(said.contains("could not confirm which attempt was current"), "{said}");
    assert!(said.contains("- runner: not complete"), "{said}");
    assert!(
        (Duration::from_secs(10)..Duration::from_secs(11)).contains(&waited),
        "{waited:?}"
    );
    assert!(hub.github().cancels_at().is_empty());
    assert_eq!(saved.workflow_cancellations.len(), 0);
}

// The first attempt ends while GitHub is answering the run-level request. Its final jobs and log can now be read.
#[tokio::test(start_paused = true)]
async fn a_skipped_cancellation_reads_the_first_attempt_again_at_the_deadline() {
    for newer in [true, false] {
        let hub = cancellation_hub();
        let workflows = started_on_main(
            &hub,
            vec![(WORKFLOW, run(6510, false, false), vec![measure(110, Outcome::Queued)])],
        );
        let (began, release) = hub.github().hold_next_current_run();
        let finishing = async {
            began.await.expect("the deadline read began");
            hub.github().end_first_attempt(6510, "failure");
            hub.github().logged(110, &bench_log(true));
            if newer {
                started_on_main(
                    &hub,
                    vec![(
                        WORKFLOW,
                        Run {
                            attempt: Some(2),
                            ..run(6510, true, false)
                        },
                        Vec::new(),
                    )],
                );
            } else {
                hub.github().hide_current_attempt();
            }
            release.send(()).expect("the deadline read is waiting");
        };
        let mut saved = work::Work::default();
        let ((said, waited), ()) = tokio::join!(with_cancellations(&hub, &workflows, &mut saved, true), finishing);
        let said = said.unwrap().unwrap();
        let reason = if newer {
            "GitHub reports a newer attempt"
        } else {
            "could not confirm which attempt was current"
        };
        assert!(
            said.contains(reason) && said.contains("GitHub reports failure"),
            "{said}"
        );
        assert!(said.contains("Process completed with exit code 1"), "{said}");
        assert!(
            (Duration::from_secs(10)..Duration::from_secs(11)).contains(&waited),
            "{waited:?}"
        );
        assert!(hub.github().cancels_at().is_empty());
        assert!(saved.workflow_cancellations.is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn the_first_attempt_limit_includes_time_before_discovery_and_a_retry() {
    let hub = cancellation_hub();
    let workflows = started_on_main(&hub, vec![(WORKFLOW, run(6511, false, false), Vec::new())]);
    hub.github().lists_pushed_runs_after(2);
    hub.github().refuse_next_attempt_read("HTTP 503: Service Unavailable");
    let began = tokio::time::Instant::now();
    let (held, waited) = follow_on_main(&hub, &workflows).await;
    assert!(held.expect_err("read failed before cancelling").hindrance.is_some());
    assert!(
        (Duration::from_secs(3)..Duration::from_secs(4)).contains(&waited),
        "{waited:?}"
    );
    assert!(hub.github().cancels_at().is_empty());
    let (said, _) = follow_on_main(&hub, &workflows).await;
    assert!(said.unwrap().unwrap().contains("the engine cancelled it"));
    let cancels = hub.github().cancels_at();
    assert_eq!(cancels.len(), 1);
    let (id, at) = cancels[0];
    assert_eq!(id, 6511);
    let age = at.duration_since(began);
    assert!(
        (Duration::from_secs(10)..Duration::from_secs(11)).contains(&age),
        "{age:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_definite_cancellation_refusal_is_saved_and_the_first_attempt_is_reported() {
    let hub = cancellation_hub();
    let workflows = started_on_main(
        &hub,
        vec![(
            WORKFLOW,
            run(6512, false, false),
            vec![check("runner", Outcome::Queued)],
        )],
    );
    hub.github()
        .refuse_cancellation("HTTP 403: Resource not accessible by integration");
    let mut saved = work::Work::default();
    for _ in 0..2 {
        let (said, _) = with_cancellations(&hub, &workflows, &mut saved, true).await;
        let said = said.expect("the cancellation refusal is part of the result").unwrap();
        assert!(
            said.contains("HTTP 403: Resource not accessible by integration"),
            "{said}"
        );
        assert!(
            said.contains("first attempt as unfinished") && said.contains("- runner: not complete"),
            "{said}"
        );
        assert_eq!(saved.workflow_cancellations.len(), 2);
        assert_eq!(hub.github().cancels_at().len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn a_limited_cancellation_keeps_the_refusal_and_wait_before_reading_again() {
    let hub = cancellation_hub();
    let workflows = started_on_main(
        &hub,
        vec![(
            WORKFLOW,
            run(6513, false, false),
            vec![check("runner", Outcome::Queued)],
        )],
    );
    let retry = decide::Retry::In(30);
    hub.github().limit_cancellation(retry);
    let mut saved = work::Work::default();
    let (held, _) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    assert_eq!(held.unwrap_err().hindrance.unwrap().retry, Some(retry));
    assert_eq!(saved.workflow_cancellations.len(), 2, "GitHub gave a definite reply");

    let asks = hub.github().asked().len();
    let (held, _) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    let held = held.unwrap_err().hindrance.unwrap();
    assert_eq!(held.obstacle, decide::Obstacle::Limit);
    assert!(matches!(held.retry, Some(decide::Retry::At(at)) if (40..=41).contains(&(at - CLOCK_START / 1000))));
    assert_eq!(
        hub.github().asked().len(),
        asks,
        "the saved limit pauses reads after a restart"
    );
    tokio::time::advance(Duration::from_secs(31)).await;
    let (said, _) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    let said = said.unwrap().unwrap();
    assert!(
        said.contains("GitHub refused cancellation (HTTP 429: Rate limit)"),
        "{said}"
    );
    assert!(said.contains("- runner: not complete"), "{said}");
    assert_eq!(hub.github().cancels_at().len(), 1);
}

// GitHub's conflict is recorded as an answer, and it does not become a cancellation on retry.
#[tokio::test(start_paused = true)]
async fn a_conflict_is_recovered_as_an_answer_without_sending_again() {
    let hub = cancellation_hub();
    hub.github().cancel_conflicts_after_finishing("failure");
    let workflows = started_on_main(&hub, vec![(WORKFLOW, run(6505, false, false), Vec::new())]);
    let mut saved = work::Work::default();
    let (said, _) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    let said = said.unwrap().unwrap();
    assert!(
        said.contains("GitHub returned a conflict") && said.contains("GitHub reports failure"),
        "{said}"
    );
    let (said, waited) = with_cancellations(&hub, &workflows, &mut saved, true).await;
    let said = said.unwrap().unwrap();
    assert!(
        said.contains("GitHub returned a conflict") && said.contains("GitHub reports failure"),
        "{said}"
    );
    assert!(waited < Duration::from_secs(1), "{waited:?}");
    assert_eq!(saved.workflow_cancellations.len(), 2);
    assert_eq!(hub.github().cancels_at().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_missing_first_attempt_does_not_take_the_reruns_result() {
    let hub = cancellation_hub();
    let (result, _) = followed_on_main(
        &hub,
        vec![(
            WORKFLOW,
            Run {
                attempt: Some(2),
                ..run(6506, true, false)
            },
            vec![measure(101, Outcome::Passed)],
        )],
    )
    .await;
    assert!(
        result
            .expect_err("there is no first attempt to read")
            .why
            .contains("could not read the first attempt")
    );
    assert!(hub.github().logs_asked().is_empty());
    assert!(hub.github().cancels_at().is_empty());
}

// GitHub Runner's Handler.PrintActionDetails emits an empty Run group for an action with no inputs or environment.
#[tokio::test(start_paused = true)]
async fn an_action_without_inputs_or_environment_is_named_with_its_output() {
    let hub = cancellation_hub();
    let action = "Run example/report@v1";
    let output = "The report contains 42 records";
    let mut job = measure(112, Outcome::Passed);
    job.steps = vec![step(action, Outcome::Passed, Some(1))];
    let start = super::super::gh::epoch("2026-11-21T09:48:00Z").unwrap();
    job.steps[0].reported_time = Some(start..=start + 1);
    hub.github().logged(
        job.id,
        &stamped(&["##[group]Run example/report@v1", "##[endgroup]", output]),
    );
    let (said, _) = followed_on_main(&hub, vec![(WORKFLOW, run(6512, true, false), vec![job])]).await;
    let said = said.unwrap().unwrap();
    assert!(said.contains(output), "the action's output is available: {said}");
    assert!(
        said.contains(&format!("The step that began with the line {action} printed:")),
        "the empty header identifies the action that printed the output: {said}"
    );
}

// GitHub Runner's JobExtension.InitializeJob logs failures to the Set up job step before any action starts.
#[tokio::test(start_paused = true)]
async fn a_job_that_fails_in_setup_reports_the_error_before_any_action_starts() {
    let hub = cancellation_hub();
    let error = "Unable to resolve action example/report, repository not found";
    let detail = "Check that the action repository exists";
    let failed = Outcome::Failed("failure".to_string());
    let mut job = measure(113, failed.clone());
    job.steps = vec![step("Set up job", failed, Some(1))];
    hub.github().logged(
        job.id,
        &stamped(&["Getting action download info", &format!("##[error]{error}\n{detail}")]),
    );
    let mut finished = run(6515, true, false);
    finished.conclusion = Some("failure".to_string());
    let (said, _) = followed_on_main(&hub, vec![(WORKFLOW, finished, vec![job])]).await;
    let said = said.unwrap().unwrap();
    assert!(
        said.contains("GitHub reports failure") && said.contains("Set up job: failed"),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "These log lines could not be assigned to a step:\n  What it said:\n```\n##[error]{error}\n{detail}\n```"
        )),
        "the failure text from Set up job is available: {said}"
    );
}

// A group can look like an action's without a matching step. Two groups can also match one step's start time.
#[tokio::test(start_paused = true)]
async fn an_empty_action_group_needs_an_unambiguous_step_in_the_jobs_list() {
    let hub = cancellation_hub();
    let action = "Run example/report@v1";
    let header = "##[group]Run example/report@v1";
    let first_output = "output after the first matching group";
    let second_output = "output after the second matching group";
    let start = super::super::gh::epoch("2026-11-21T09:48:00Z").unwrap();
    let cases = [
        (114, None, "script output with no such action"),
        (115, Some(Outcome::Skipped), "script output with a skipped action"),
        (116, Some(Outcome::Passed), first_output),
    ];
    let mut jobs = Vec::new();
    for (id, outcome, printed) in cases {
        let mut job = measure(id, Outcome::Passed);
        job.steps = vec![step("Run ./bench.sh", Outcome::Passed, Some(1))];
        job.steps[0].reported_time = Some(start..=start);
        let mut log = stamped(&[
            "##[group]Run ./bench.sh",
            "./bench.sh",
            "shell: /usr/bin/bash -e {0}",
            "##[endgroup]",
        ]);
        let mut action_log = vec![header, "##[endgroup]", printed];
        if let Some(outcome) = outcome {
            let mut listed = step(action, outcome, None);
            if listed.outcome.started() {
                listed.reported_time = Some(start + 1..=start + 2);
                action_log.extend([header, "##[endgroup]", second_output]);
            }
            job.steps.push(listed);
        }
        log.push_str(&stamped_at(1, &action_log));
        hub.github().logged(id, &log);
        jobs.push(job);
    }
    let (said, _) = followed_on_main(&hub, vec![(WORKFLOW, run(6514, true, false), jobs)]).await;
    let said = said.unwrap().unwrap();
    let both_outputs = format!("{first_output}\n{header}\n##[endgroup]\n{second_output}");
    for printed in [
        "script output with no such action",
        "script output with a skipped action",
        &both_outputs,
    ] {
        assert!(
            said.contains(&format!(
                "These log lines could not be assigned to a step:\n  What it said:\n```\n{header}\n##[endgroup]\n{printed}"
            )),
            "{said}"
        );
    }
    assert!(
        !said.contains(&format!("The step that began with the line {action} printed:")),
        "{said}"
    );
}

// The declared run limit includes time before discovery. A stale job list cannot start a fresh wait after completion.
#[tokio::test(start_paused = true)]
async fn job_settlement_after_completion_uses_the_remaining_first_attempt_limit() {
    let hub = cancellation_hub();
    let workflows = started_on_main(
        &hub,
        vec![(WORKFLOW, run(6513, true, false), vec![check("runner", Outcome::Queued)])],
    );
    tokio::time::advance(Duration::from_secs(9)).await;
    let (said, waited) = follow_on_main(&hub, &workflows).await;
    let said = said.unwrap().unwrap();
    assert!(said.contains("GitHub reports success"), "{said}");
    assert!(
        said.contains("- runner: not complete")
            || said.contains("- runner: GitHub still lists it as waiting for a runner"),
        "{said}"
    );
    assert!(hub.github().cancels_at().is_empty());
    assert!(
        (Duration::from_secs(1)..Duration::from_secs(2)).contains(&waited),
        "one second remains: {waited:?}"
    );
}
