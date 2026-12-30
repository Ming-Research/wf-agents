//! The check before a merge on the GitHub host where the project runs some checks first (`first_checks` of
//! `[ci.full]`): the fast workflow runs them by name on the commit beside the full workflows, and once one of them fails
//! the full runs that go on are cancelled, and what failed is run again on the commit and on main's head, as the full
//! workflows' failed checks are. Where they pass, or come to no verdict, or cannot be run, the full workflows judge the
//! commit as they do alone. Each test here runs a repository on disk and GitHub in memory, and is the only one that holds
//! its outcome to the runs.

use super::super::api::Outcome;
use super::again::{asked_for, two_full};
use super::red::runs;
use super::*;

/// The project runs its lint first, beside the full workflows.
fn lint_first(config: &mut Config) {
    let ci = config.ci.as_mut().expect("a declaration");
    ci.full.first_checks = vec!["lint".to_string()];
}

fn red() -> Outcome {
    Outcome::Failed("failure".into())
}

/// The link of the run of this number.
fn link(run: u64) -> String {
    format!("https://github.example/actions/runs/{run}")
}

/// The number of each run of the workflow GitHub was asked for, in order: runs are numbered from 1000 in the order they
/// were asked for.
fn numbers_of(hub: &Hub, workflow: &str) -> Vec<u64> {
    (hub.dispatched().into_iter().enumerate())
        .filter(|(_, asked)| matches!(asked, Asked::Dispatch { workflow: w, .. } if w == workflow))
        .map(|(place, _)| 1000 + place as u64)
        .collect()
}

/// The value each run of the workflow GitHub was asked for holds, in order.
fn calls_of(hub: &Hub, workflow: &str) -> Vec<String> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch {
                workflow: w, inputs, ..
            } if w == workflow => inputs
                .into_iter()
                .find(|(name, _)| name == "call")
                .map(|(_, call)| call),
            _ => None,
        })
        .collect()
}

/// How many runs of the workflow GitHub was asked for, those it refused included.
fn asked_of(hub: &Hub, workflow: &str) -> usize {
    (hub.dispatched().into_iter())
        .filter(|asked| matches!(asked, Asked::Dispatch { workflow: w, .. } if w == workflow))
        .count()
}

/// The source, workflow and commit of each reading, sorted.
fn kinds(readings: &[work::Reading]) -> Vec<(String, String, String)> {
    let mut kinds: Vec<(String, String, String)> = (readings.iter())
        .map(|r| (r.source.as_str().to_string(), r.workflow.clone(), r.commit.clone()))
        .collect();
    kinds.sort();
    kinds
}

impl Hub {
    /// The commit's full workflow passes; the fast workflow's runs on the commit give these jobs in turn, the first the
    /// run of the checks run first, and its runs on main's head these.
    fn first_on(&self, commit: &str, turns: Vec<Vec<Check>>, on_main: Vec<Check>) {
        let green = Some(("test-results", fast::junit_green()));
        (self.github()).of_workflow("ci.yml", commit, vec![passed("lint"), passed("test")], green);
        let turns = turns.into_iter().map(|jobs| (jobs, None)).collect();
        self.github().of_workflow_in_turn("fast.yml", commit, turns);
        self.github()
            .of_workflow("fast.yml", &self.main_on_github(), on_main, None);
    }

    /// The verdict of a round of the check on the commit, with the readings it said, while the fast workflow's runs that
    /// go on are finished as soon as the full run is cancelled, and not before; and the runs GitHub was asked for then.
    async fn red_first(&self, commit: &str) -> (Verdict, Vec<work::Reading>, Vec<(String, String, String, String)>) {
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::RoundReply::new(WORK, RunId(1), to);
        let mut stop = Stop::never().hosting(reply.hosting());
        let (place, main, repository) = (self.place(), self.main_on_github(), Mutex::new(()));
        let on_branch = branch(&place);
        let mut at_cancel = Vec::new();
        let finishing = async {
            until("the full run is cancelled", || !cancelled(self).is_empty()).await;
            at_cancel = runs(self);
            loop {
                self.github().finish_workflow("fast.yml");
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        };
        let verdict = tokio::select! {
            verdict = self.host.verdict_at(&on_branch, commit, &main, self.round(), &repository, &mut stop) => verdict,
            _ = finishing => unreachable!("the finishing never ends"),
        };
        let verdict = verdict.expect("checked").expect("nothing stopped it");
        (verdict, super::ends::timed(&mut said), at_cancel)
    }
}

// The lint, run first, fails while its run goes on: the full run is cancelled at once, while the run of the lint has not
// ended and before anything is run again, the two having been asked for together. The lint fails again on the commit,
// in a run of its own, and passes on main's head: the commit fails, saying the lint failed first and the full workflow
// was cancelled. The round keeps the run of the lint, the cancelled full run, the run again on the commit and the run on
// main's head, each told apart. Fails where the full run is waited for to its end, where a run is cancelled only once the
// lint's run has ended, or where the run of the lint is taken for the run again on the commit.
#[tokio::test]
async fn a_first_check_that_fails_cancels_the_full_run_before_its_own_run_ends_and_fails_the_commit_main_passes() {
    let hub = Hub::new().with(lint_first).with(names_kind);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    hub.first_on(
        &head,
        vec![vec![check("lint", red())], vec![check("lint", red())]],
        vec![passed("lint")],
    );
    hub.github().runs_go_on();
    let (verdict, readings, at_cancel) = hub.red_first(&head).await;
    let one = |workflow: &str, commit: &str, checks: &str| {
        (
            workflow.to_string(),
            commit.to_string(),
            String::new(),
            checks.to_string(),
        )
    };
    let (full, first) = (one("ci.yml", &head, ""), one("fast.yml", &head, "[\"lint\"]"));
    assert!(
        at_cancel == [full.clone(), first.clone()] || at_cancel == [first.clone(), full.clone()],
        "the full workflow and the lint were asked for, and nothing else, as the full run was cancelled: {at_cancel:?}"
    );
    assert_eq!(cancelled(&hub), numbers_of(&hub, "ci.yml"));
    let asked = runs(&hub);
    assert_eq!(asked.len(), 4, "{asked:?}");
    assert_eq!(asked[2..], [first.clone(), one("fast.yml", &main, "[\"lint\"]")]);
    let calls = calls_of(&hub, "fast.yml");
    assert!(
        calls[0] != calls[1],
        "the run of the lint and the run again on the commit are two runs: {calls:?}"
    );
    assert_eq!(verdict.held, None);
    let failed = verdict.failed.expect("failed");
    let opening = format!(
        "The checks the project runs first, `lint`, did not pass on the commit {head}, and the full workflows still \
         running beside them were cancelled:\n\nThe fast workflow ran on the commit {head}"
    );
    assert!(failed.starts_with(&opening), "{failed}");
    assert!(
        failed.ends_with("These failed on the commit, but not on the head of main: `lint`."),
        "{failed}"
    );
    let fast = |commit: &str| ("fast".to_string(), "fast.yml".to_string(), commit.to_string());
    let mut expected = vec![
        ("first".to_string(), "fast.yml".to_string(), head.clone()),
        fast(&head),
        fast(&main),
        ("full".to_string(), "ci.yml".to_string(), head.clone()),
    ];
    expected.sort();
    assert_eq!(kinds(&readings), expected);
    // Where the project names the kind input, the runs of the lint, on the commit and on main's head, carry no kind, as no
    // fast run does, and the full run carries a formal check's.
    let fast_kinds = kinds_of(&hub, "fast.yml");
    assert!(
        !fast_kinds.is_empty() && fast_kinds.iter().all(Option::is_none),
        "{fast_kinds:?}"
    );
    assert_eq!(kinds_of(&hub, "ci.yml"), [Some("check".to_string())]);
}

#[tokio::test]
async fn stopping_the_check_does_not_repeat_the_cancellation_sent_for_a_red_first_check() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    hub.first_on(&head, vec![vec![check("lint", red())]], vec![passed("lint")]);
    hub.github().runs_go_on();
    hub.github().hold_cancels();
    let (tell, told) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(told);
    let place = hub.place();
    let on_branch = branch(&place);
    let main = hub.main_on_github();
    let repository = Mutex::new(());
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop),
        async {
            until("the full run's cancellation request", || !cancelled(&hub).is_empty()).await;
            tell.send(true).expect("the round listens");
        }
    );
    assert!(verdict.expect("no failure").is_none());
    let full = numbers_of(&hub, "ci.yml");
    assert_eq!(cancelled(&hub), full);
    assert!(hub.github().going_on(&head).iter().any(|id| full.contains(id)));
    crate::host::cancel_tracked(&hub.host, &stop)
        .await
        .expect("the cancellation already stands");
    for run in full {
        assert_eq!(cancelled(&hub).iter().filter(|id| **id == run).count(), 1);
    }
}

// The lint, run first, fails, fails again on the commit, and fails on main's head as well: the commit is held, not
// failed, the full run cancelled. Fails where a red first check fails the commit whatever main's head says.
#[tokio::test]
async fn a_first_check_that_fails_on_mains_head_as_well_holds_the_commit_and_cancels_the_full_run() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let lint_red = || vec![check("lint", red())];
    hub.first_on(&head, vec![lint_red(), lint_red()], lint_red());
    hub.github().runs_go_on();
    let (verdict, _, _) = hub.red_first(&head).await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    let held = verdict.held.expect("held");
    let says = format!(
        "These failed on the commit, and also failed on the head of main, \
         {main}: `lint`.\n\nThe checks the project runs first, `lint`, did not pass on the commit {head}"
    );
    assert!(held.starts_with(&says), "{held}");
    assert_eq!(cancelled(&hub), numbers_of(&hub, "ci.yml"));
}

// The lint, run first, passes, beside the full workflow, which were asked for together before either ended: the verdict
// is the one the full workflow gives with no check run first, but for the link of the run that judged it. Fails where a
// passing first check changes what the check says, or where the two are asked for one after the other.
#[tokio::test]
async fn first_checks_that_pass_leave_the_verdict_the_full_workflows_give_alone() {
    let hub = super::direct::hosted_only(Hub::new().with(super::lots::with_manifest));
    let head = hub.committed().await;
    hub.first_on(&head, vec![vec![passed("lint")]], vec![passed("lint")]);
    let alone = hub.verdict_of(&head, hub.round()).await.expect("judged");
    assert!(
        numbers_of(&hub, "fast.yml").is_empty(),
        "no check is run first where none is declared"
    );
    let mut given = (*hub.host.given.get()).clone();
    lint_first_in(&mut given);
    hub.host.given.set(given);
    hub.github().runs_go_on();
    let finishing = async {
        asked_for(&hub, 3).await;
        hub.github().finish_runs();
    };
    let (beside, ()) = tokio::join!(hub.verdict_of(&head, hub.round()), finishing);
    let beside = beside.expect("judged");
    assert_eq!(numbers_of(&hub, "fast.yml").len(), 1, "the lint was run first");
    let by = format!(
        "the full workflows of the commit ({})",
        link(numbers_of(&hub, "ci.yml")[1])
    );
    assert_eq!(beside.by.as_deref(), Some(by.as_str()));
    assert_eq!(Verdict { by: None, ..beside }, Verdict { by: None, ..alone });
    super::lots::assert_manifest_inputs(&hub, std::slice::from_ref(&head));
}

#[tokio::test]
async fn a_passing_first_check_says_why_its_timed_steps_have_no_machine() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("test")],
        Some(("test-results", fast::junit_green())),
    );
    hub.github().of_workflow(
        "fast.yml",
        &head,
        vec![passed("lint")],
        Some((
            "test-results",
            vec![(
                "lint/lint.seconds.csv".to_string(),
                b"command,step,unit,seconds\nlint,clippy,,1\n".to_vec(),
            )],
        )),
    );
    let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
    assert!(verdict.failed.is_none() && verdict.held.is_none(), "{verdict:?}");
    assert_eq!(
        verdict
            .notes
            .iter()
            .filter(|note| note.contains(
                "Steps of job \"lint\" with an unknown machine are excluded from timing comparisons because no machine.csv was uploaded"
            ))
            .count(),
        1,
        "{verdict:?}"
    );
}

/// The lint run first, in a declaration given anew.
fn lint_first_in(given: &mut Given) {
    let ci = given.ci.as_mut().expect("a declaration");
    ci.full.first_checks = vec!["lint".to_string()];
}

// The lint, run first, fails while the full run goes on, which is cancelled, and passes when run again on the commit: it
// may be flaky, and the full workflow is asked for anew under a call no run of the round had, and judges the commit,
// which passes. The verdict says the lint may be flaky, naming the run of the checks run first, and so does its
// observation. The full run takes over the progress shown for the finished lint rerun.
#[tokio::test]
async fn a_first_check_that_passes_when_run_again_has_the_cancelled_full_run_asked_for_anew_and_is_observed() {
    let hub = Hub::new().with(lint_first).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.checks.push("proof".to_string());
        ci.full.first_checks.push("proof".to_string());
    });
    let head = hub.committed().await;
    hub.first_on(
        &head,
        vec![vec![check("lint", red()), passed("proof")], vec![passed("lint")]],
        vec![passed("lint")],
    );
    hub.github().runs_go_on();
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().saying(reply.saying(1));
    let (place, main, repository) = (hub.place(), hub.main_on_github(), Mutex::new(()));
    let on_branch = branch(&place);
    let finishing = async {
        until("the full run is cancelled", || !cancelled(&hub).is_empty()).await;
        loop {
            hub.github().finish_runs();
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.host.verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop) =>
            verdict.expect("checked").expect("judged"),
        () = finishing => unreachable!("the finishing never ends"),
    };
    let checks: Vec<_> = runs(&hub)
        .into_iter()
        .filter(|(workflow, ..)| workflow == "fast.yml")
        .map(|(_, _, _, checks)| checks)
        .collect();
    assert_eq!(checks, ["[\"lint\",\"proof\"]", "[\"lint\"]"]);
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(cancelled(&hub), [numbers_of(&hub, "ci.yml")[0]]);
    let full = calls_of(&hub, "ci.yml");
    assert_eq!(
        full.len(),
        2,
        "the full workflow was asked for again: {:?}",
        hub.dispatched()
    );
    let fast = calls_of(&hub, "fast.yml");
    assert!(!fast.contains(&full[1]) && full[0] != full[1], "{full:?} {fast:?}");
    let [first, again] = numbers_of(&hub, "fast.yml")[..] else {
        panic!("the lint run first and run again: {:?}", hub.dispatched())
    };
    let flaky = format!(
        "The check `lint` failed on the commit {head} when the checks the project runs first were run ({}), and passed \
         when the fast workflow ran it again on that commit ({}): it may be flaky.",
        link(first),
        link(again)
    );
    assert_eq!(verdict.notes.last(), Some(&flaky));
    assert_eq!(verdict.observations, [flaky]);
    let full_again = link(numbers_of(&hub, "ci.yml")[1]);
    let by = format!("the full workflows of the commit ({full_again})");
    assert_eq!(
        verdict.by.as_deref(),
        Some(by.as_str()),
        "the full workflow asked for anew judged it"
    );
    let mut links = Vec::new();
    while let Ok(message) = came.try_recv() {
        if let service::Message::Along {
            along: Some(service::Along::Runs { at, .. }),
            ..
        } = message
        {
            links.push(at);
        }
    }
    assert!(links.ends_with(&[link(again), full_again]), "{links:?}");
}

// The engine stopped while the round ran: the full workflow `ci.yml` and the lint were asked for, and `slow.yml` was
// refused. The round tried again finds the lint failed in the run the round before asked for: it asks for no full
// workflow, `slow.yml` included, cancels the run of `ci.yml` that goes on, and keeps it as a reading of the full
// workflows under its own asking, beside the run of the lint. The lint fails on main's head as well, so the commit is
// held. Fails where the round tried again asks for a full workflow before it reads the lint, or waits for the full run.
#[tokio::test]
async fn a_round_tried_again_after_a_first_check_failed_asks_for_no_full_workflow_and_cancels_the_full_run_going() {
    let hub = Hub::new().with(lint_first).with(two_full);
    let head = hub.committed().await;
    let green = Some(("test-results", fast::junit_green()));
    (hub.github()).of_workflow("ci.yml", &head, vec![passed("test")], green);
    hub.github().runs_go_on();
    hub.github()
        .refuse_dispatch_of("slow.yml", "HTTP 503: GitHub is down for slow.yml");
    let round = hub.round();
    tokio::select! {
        _ = hub.verdict_of(&head, round) => panic!("it waits for the runs it asked for"),
        () = asked_for(&hub, 3) => {}
    }
    assert_eq!((asked_of(&hub, "ci.yml"), asked_of(&hub, "slow.yml")), (1, 1));
    assert!(cancelled(&hub).is_empty(), "the round before saw no check fail");
    hub.github().allow_dispatch_of("slow.yml");
    let lint_red = || vec![check("lint", red())];
    (hub.github()).of_workflow_in_turn("fast.yml", &head, vec![(lint_red(), None), (lint_red(), None)]);
    (hub.github()).of_workflow("fast.yml", &hub.main_on_github(), lint_red(), None);
    let Asking::Round(run, number) = round else {
        panic!("{round:?} is a round of the check")
    };
    let again = Asking::Round(run, number + 1);
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let (place, main, repository) = (hub.place(), hub.main_on_github(), Mutex::new(()));
    let on_branch = branch(&place);
    let finishing = async {
        loop {
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.host.verdict_at(&on_branch, &head, &main, again, &repository, &mut stop) => verdict,
        _ = finishing => unreachable!("the finishing never ends"),
    };
    let verdict = verdict.expect("checked").expect("nothing stopped it");
    assert!(verdict.held.is_some(), "{verdict:?}");
    assert_eq!(
        (asked_of(&hub, "ci.yml"), asked_of(&hub, "slow.yml")),
        (1, 1),
        "no full workflow was asked for again"
    );
    assert_eq!(cancelled(&hub), numbers_of(&hub, "ci.yml"));
    let readings = super::ends::timed(&mut said);
    let full: Vec<&work::Reading> = (readings.iter()).filter(|r| r.source == work::Source::Full).collect();
    assert_eq!(full.len(), 1, "{readings:?}");
    assert_eq!(
        (full[0].workflow.as_str(), full[0].run, full[0].asking.as_str()),
        (
            "ci.yml",
            numbers_of(&hub, "ci.yml").first().copied(),
            again.name().as_str()
        )
    );
    let first = (readings.iter()).filter(|r| r.source == work::Source::First && r.commit == head);
    assert_eq!(first.count(), 1, "{readings:?}");
}

// The lint, run first, comes to no verdict, skipped: no full run is cancelled, and the full workflow judges the commit
// alone, a note saying the lint came to none. Fails where a first check that did not fail cancels the full runs, or
// where nothing says it judged nothing.
#[tokio::test]
async fn a_first_check_that_comes_to_no_verdict_leaves_the_full_workflows_to_judge_and_says_so() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    hub.first_on(&head, vec![vec![check("lint", Outcome::Skipped)]], vec![passed("lint")]);
    let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert!(cancelled(&hub).is_empty(), "{:?}", cancelled(&hub));
    let [first] = numbers_of(&hub, "fast.yml")[..] else {
        panic!("the lint was run once: {:?}", hub.dispatched())
    };
    let note = format!(
        "The checks the project runs first, `lint`, came to no verdict on the commit {head} ({}), so the full \
         workflows ran to their end and judged it alone.",
        link(first)
    );
    assert_eq!(verdict.notes.last(), Some(&note));
}

// The fast workflow runs on a machine the installation does not have: the lint is not run first, the full workflow
// alone judges the commit, and a note says why. Fails where the check is refused, or says nothing of the lint.
#[tokio::test]
async fn first_checks_the_fast_workflow_cannot_run_leave_the_full_workflows_to_judge_and_say_why() {
    let hub = Hub::new().with(|config| {
        lint_first(config);
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec!["nuc".to_string()];
    });
    let head = hub.committed().await;
    hub.first_on(&head, vec![vec![passed("lint")]], vec![passed("lint")]);
    let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(asked_of(&hub, "fast.yml"), 0, "{:?}", hub.dispatched());
    assert_eq!(asked_of(&hub, "ci.yml"), 1);
    let note = "The checks the project runs first were not run beside the full workflows, which alone judged the \
                commit: Nothing was run: the workflow runs on nuc, and this installation has only github.";
    assert_eq!(verdict.notes.last().map(String::as_str), Some(note));
}

// While the lint run first and the full workflow go on together, the page is told the full run, which the round mostly
// waits for; once it has ended, the run of the lint, which goes on. Fails where the run of the checks run first takes
// the place of the full run while both go on, or is never said.
#[tokio::test]
async fn the_page_is_told_the_full_run_while_both_go_on_and_the_run_of_the_first_checks_after() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    hub.first_on(&head, vec![vec![passed("lint")]], vec![passed("lint")]);
    hub.github().runs_go_on();
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().saying(reply.saying(1));
    let (place, main, repository) = (hub.place(), hub.main_on_github(), Mutex::new(()));
    let on_branch = branch(&place);
    let going = async {
        asked_for(&hub, 2).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("ci.yml");
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("fast.yml");
    };
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop),
        going
    );
    verdict.expect("checked").expect("nothing stopped it");
    let mut links = Vec::new();
    while let Ok(message) = came.try_recv() {
        if let service::Message::Along {
            along: Some(service::Along::Runs { at, .. }),
            ..
        } = message
        {
            links.push(at);
        }
    }
    let (full, first) = (link(hub.run_of("ci.yml")), link(hub.run_of("fast.yml")));
    // The run of the lint may be said before the full run has been found, once.
    let expected = [vec![full.clone(), first.clone()], vec![first.clone(), full, first]];
    assert!(expected.contains(&links), "{links:?}");
}

// The fast workflow's one machine is held by a measurement, so the lint run first waits for it while the full run goes
// on: the page is told the full run, and a machine that changes meanwhile, which has the wait look at the machines
// again, does not take its place. Once the full run has ended, the page is told the wait, and then the run of the lint.
// Fails where the wait for the machine is said in place of the full run while that goes on.
#[tokio::test]
async fn the_page_is_told_the_full_run_while_the_first_checks_wait_for_their_machine() {
    let machines = super::picks::nuc_engine_only();
    let hub = Hub::new().with(lint_first).with(|config| {
        config.machines = machines.clone();
        config.runners = ["github", "nuc"].map(str::to_string).to_vec();
        config.ci.as_mut().expect("a declaration").fast.runners = vec!["nuc".to_string()];
    });
    let head = hub.committed().await;
    hub.first_on(&head, vec![vec![passed("lint")]], vec![passed("lint")]);
    hub.github().runs_go_on();
    let measuring = Stop::never();
    let mut hold = (machines.hold(&measuring, super::picks::measuring_on("nuc"))).expect("asked");
    let turn = (machines.turn_held(&mut hold, Duration::from_millis(5)).await)
        .expect("no fault")
        .expect("the turn");
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().saying(reply.saying(1));
    let (place, main, repository) = (hub.place(), hub.main_on_github(), Mutex::new(()));
    let on_branch = branch(&place);
    let mut said: Vec<service::Along> = Vec::new();
    let is_run = |along: &service::Along, url: &str| matches!(along, service::Along::Runs { at, .. } if at == url);
    let going = async {
        asked_for(&hub, 1).await;
        let full = link(hub.run_of("ci.yml"));
        while !said.iter().any(|along| is_run(along, &full)) {
            match came.recv().await {
                Some(service::Message::Along { along: Some(along), .. }) => said.push(along),
                Some(_) => {}
                None => panic!("the round said nothing more"),
            }
        }
        drop(machines.place_found("14900k"));
        passed_and_looked_again(&hub, Duration::ZERO).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("ci.yml");
        until("the full run is read", || hub.github().calls().contains(&"artifact")).await;
        drop(turn);
        drop(hold);
        loop {
            hub.github().finish_runs();
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.host.verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop) => verdict,
        () = going => unreachable!("the finishing never ends"),
    };
    verdict.expect("checked").expect("nothing stopped it");
    while let Ok(message) = came.try_recv() {
        if let service::Message::Along { along: Some(along), .. } = message {
            said.push(along);
        }
    }
    let (full, first) = (link(hub.run_of("ci.yml")), link(hub.run_of("fast.yml")));
    let waits =
        |along: &service::Along| matches!(along, service::Along::WaitsForMachine { machine, .. } if machine == "nuc");
    let from = said
        .iter()
        .position(|along| is_run(along, &full))
        .expect("the full run was said");
    let to = said
        .iter()
        .rposition(|along| is_run(along, &full))
        .expect("the full run was said");
    assert!(
        !said[from..to].iter().any(waits),
        "nothing took the full run's place while it went on: {said:?}"
    );
    let after = &said[to + 1..];
    assert!(
        after.first().is_some_and(waits) && after.last().is_some_and(|along| is_run(along, &first)),
        "once the full run had ended, the wait for the machine and then the run of the lint were said: {said:?}"
    );
}

/// The jobs of the full workflow `ci.yml` as main's file `CI` names them, each passed but those `not_passed` gives in its
/// place, with results that explain no red job.
fn ci_turn(not_passed: Vec<Check>) -> super::fake::Turn<'static> {
    let jobs = (["lint", "page", "test", "docs", "check"].into_iter())
        .map(|name| {
            (not_passed.iter())
                .find(|job| job.name == name)
                .cloned()
                .unwrap_or_else(|| passed(name))
        })
        .collect();
    (jobs, Some(("test-results", fast::junit_green())))
}

// Of two full workflows that go on beside the lint run first, both are cancelled once the lint fails, while the run of the
// lint has not ended, and neither is asked for again; the commit fails by the lint. Reference: acceptance condition 3
// ("every full run of the round cancelled while the first run is still under way") and decision
// the-check-before-the-merge-is-the-full-workflows-once ("a first check red cancels them"). Fails where only the first
// workflow's run, or only the run that looks first, is cancelled: the run of the lint is finished only once both are.
#[tokio::test]
async fn a_first_check_that_fails_cancels_every_full_workflows_run_that_goes_on() {
    let hub = Hub::new().with(lint_first).with(super::again::two_full);
    let head = hub.committed().await;
    let green = || Some(("test-results", fast::junit_green()));
    (hub.github()).of_workflow("ci.yml", &head, vec![passed("lint"), passed("test")], green());
    (hub.github()).of_workflow("slow.yml", &head, vec![passed("test")], green());
    let lint_red = || vec![check("lint", red())];
    (hub.github()).of_workflow_in_turn("fast.yml", &head, vec![(lint_red(), None), (lint_red(), None)]);
    (hub.github()).of_workflow("fast.yml", &hub.main_on_github(), vec![passed("lint")], None);
    hub.github().runs_go_on();
    let finishing = async {
        until("both full runs are cancelled", || cancelled(&hub).len() >= 2).await;
        loop {
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.verdict_of(&head, hub.round()) => verdict.expect("judged"),
        () = finishing => unreachable!("the finishing never ends"),
    };
    let mut full: Vec<u64> = [numbers_of(&hub, "ci.yml"), numbers_of(&hub, "slow.yml")].concat();
    full.sort();
    let mut cancels = cancelled(&hub);
    cancels.sort();
    assert_eq!(
        cancels,
        full,
        "each full run was cancelled once: {:?}",
        hub.dispatched()
    );
    assert_eq!((asked_of(&hub, "ci.yml"), asked_of(&hub, "slow.yml")), (1, 1));
    let failed = verdict.failed.expect("the lint fails the commit");
    assert!(
        failed.starts_with("The checks the project runs first, `lint`, did not pass"),
        "{failed}"
    );
}

/// The lint run first, and the full workflow `ci.yml` passing on the commit; the runs stay queued until the full run has
/// ended and been read, and only then does the run of the lint start, failing the lint; the lint run again on the commit
/// gives `again`, and on main's head it passes. The verdict of a round, with no full run cancelled.
async fn red_after_the_full_run(hub: &Hub, head: &str, again: Vec<Check>) -> Verdict {
    let green = Some(("test-results", fast::junit_green()));
    (hub.github()).of_workflow("ci.yml", head, vec![passed("lint"), passed("test")], green);
    let turns = vec![(vec![check("lint", red())], None), (again, None)];
    (hub.github()).of_workflow_in_turn("fast.yml", head, turns);
    (hub.github()).of_workflow("fast.yml", &hub.main_on_github(), vec![passed("lint")], None);
    hub.github().queue_runs();
    let going = async {
        asked_for(hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        until("the full run's results are read", || {
            hub.github().calls().contains(&"artifact")
        })
        .await;
        hub.github().start_runs();
    };
    let (verdict, ()) = tokio::join!(hub.verdict_of(head, hub.round()), going);
    let verdict = verdict.expect("judged");
    assert!(
        cancelled(hub).is_empty(),
        "nothing was going to cancel: {:?}",
        cancelled(hub)
    );
    verdict
}

// The full workflow ends, passing, before the lint run first has started; the lint then fails, fails again on the commit
// and passes on main's head: the commit fails by the lint, though the full workflow passed it. Reference: plan_agent v7,
// "A first check red: once the first run has ended, call `again`", and the owner's answer to `first-checks-order`, by
// which the first checks are part of the check before the merge, whenever they fail. Fails where the full workflows'
// pass is taken as the verdict once they end before the first checks do.
#[tokio::test]
async fn a_first_check_that_fails_after_the_full_workflows_passed_still_fails_the_commit() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    let verdict = red_after_the_full_run(&hub, &head, vec![check("lint", red())]).await;
    let failed = verdict.failed.expect("the lint fails the commit");
    assert!(
        failed.starts_with(&format!(
            "The checks the project runs first, `lint`, did not pass on the commit {head}"
        )),
        "{failed}"
    );
    assert!(
        failed.ends_with("These failed on the commit, but not on the head of main: `lint`."),
        "{failed}"
    );
}

// The full workflow ends, passing, before the lint run first has started; the lint then fails, and passes when run again
// on the commit: it may be flaky. The full run was not cancelled and judged the commit to its end, so it stands, and the
// full workflow is not asked for again. Reference: principle keep-what-was-paid-for ("a stop, a restart, a fault or a new
// flow redoes only what must be redone"); a full run asked for again costs the project the full workflows' time, a mean
// of 448 s on Whitefoot (research/premerge-first-checks-measured.md). Fails where every full workflow is asked for again
// once a first check proves flaky, cancelled beside it or not.
#[tokio::test]
async fn a_flaky_first_check_leaves_a_full_run_that_ended_uncancelled_to_judge_the_commit() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    let verdict = red_after_the_full_run(&hub, &head, vec![passed("lint")]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        asked_of(&hub, "ci.yml"),
        1,
        "the full run that ended uncancelled judges the commit: {:?}",
        hub.dispatched()
    );
    let by = format!(
        "the full workflows of the commit ({})",
        link(numbers_of(&hub, "ci.yml")[0])
    );
    assert_eq!(verdict.by.as_deref(), Some(by.as_str()));
}

// The full workflow's run ends with a job red that nothing explains, so the check asks for it again on the commit (its
// call the round's with `again` 1); before that run ends, the lint run first fails, and the run again is cancelled. The
// lint then passes when run again on the commit, and the full workflow is asked for anew: under a call no run of the
// round had. Reference: acceptance condition 6 ("dispatched again under calls no earlier run of the round used") and
// decision a-round-tried-again-reads-the-runs-the-round-before-asked-for, by which a call names one run. Fails where the
// full workflow asked for anew takes the call of the run again that was cancelled.
#[tokio::test]
async fn a_full_workflow_asked_for_anew_after_a_flaky_first_check_takes_a_call_no_run_again_of_the_round_had() {
    let hub = Hub::new().with(lint_first);
    hub.with_workflow(super::red::CI);
    let head = hub.committed().await;
    let page = Check {
        failed_step: Some("Build the page".to_string()),
        ..check("page", red())
    };
    let turns = vec![
        ci_turn(vec![page, check("check", red())]),
        ci_turn(Vec::new()),
        ci_turn(Vec::new()),
    ];
    hub.github().of_workflow_in_turn("ci.yml", &head, turns);
    let turns = vec![(vec![check("lint", red())], None), (vec![passed("lint")], None)];
    (hub.github()).of_workflow_in_turn("fast.yml", &head, turns);
    (hub.github()).of_workflow("fast.yml", &hub.main_on_github(), vec![passed("lint")], None);
    hub.github().queue_runs();
    hub.github().runs_go_on();
    let going = async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        until("the full workflow is asked for again", || asked_of(&hub, "ci.yml") >= 2).await;
        hub.github().start_runs();
        until("the run again is cancelled", || !cancelled(&hub).is_empty()).await;
        loop {
            hub.github().finish_runs();
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.verdict_of(&head, hub.round()) => verdict.expect("judged"),
        () = going => unreachable!("the finishing never ends"),
    };
    assert_eq!(
        cancelled(&hub),
        [numbers_of(&hub, "ci.yml")[1]],
        "the run again was cancelled"
    );
    let calls = calls_of(&hub, "ci.yml");
    assert_eq!(calls.len(), 3, "{:?}", hub.dispatched());
    let distinct: std::collections::BTreeSet<&String> = calls.iter().collect();
    assert_eq!(
        distinct.len(),
        3,
        "each run of the full workflow has a call of its own: {calls:?}; {verdict:?}"
    );
}

// The engine stops after the lint run first failed, the full run was cancelled beside it, the lint passed when run again,
// and the full workflow was asked for anew. The round tried again reads the lint failed, asks for no full workflow under
// the round's first calls, finds the lint's run again passed, and follows the full run asked for anew: GitHub is asked for
// no run at all, and that run judges the commit. Reference: decision
// a-round-tried-again-reads-the-runs-the-round-before-asked-for ("A round tried again reads the runs earlier rounds asked
// for, asks for workflows with none") and principle keep-what-was-paid-for. Fails where the round tried again asks for
// the full workflow, or the lint, once more.
#[tokio::test]
async fn a_round_tried_again_after_a_flaky_first_check_follows_the_full_run_asked_for_anew_and_asks_for_none() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    hub.first_on(
        &head,
        vec![vec![check("lint", red())], vec![passed("lint")]],
        vec![passed("lint")],
    );
    hub.github().runs_go_on();
    let round = hub.round();
    let cut = async {
        until("the full run is cancelled", || !cancelled(&hub).is_empty()).await;
        let anew = async {
            until("the full workflow is asked for anew", || asked_of(&hub, "ci.yml") >= 2).await;
        };
        let finishing = async {
            loop {
                hub.github().finish_workflow("fast.yml");
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        };
        tokio::select! {
            () = anew => {}
            () = finishing => unreachable!("the finishing never ends"),
        }
    };
    tokio::select! {
        _ = hub.verdict_of(&head, round) => panic!("the round waits for the full run asked for anew"),
        () = cut => {}
    }
    let before = hub.dispatched().len();
    assert_eq!((asked_of(&hub, "ci.yml"), asked_of(&hub, "fast.yml")), (2, 2));
    let Asking::Round(run, number) = round else {
        panic!("{round:?} is a round of the check")
    };
    let finishing = async {
        loop {
            hub.github().finish_runs();
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.verdict_of(&head, Asking::Round(run, number + 1)) => verdict.expect("judged"),
        () = finishing => unreachable!("the finishing never ends"),
    };
    assert_eq!(
        hub.dispatched().len(),
        before,
        "no run was asked for: {:?}",
        hub.dispatched()
    );
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let by = format!(
        "the full workflows of the commit ({})",
        link(numbers_of(&hub, "ci.yml")[1])
    );
    assert_eq!(verdict.by.as_deref(), Some(by.as_str()));
}

// The full workflow's run ends with a job red that nothing explains, and the engine stops once the check has asked for it
// again, before the lint run first has started. The round tried again finds the lint failed, reads the full run, and
// finds the run again the round before asked for by its call: it cancels it while it goes on, and asks for no full
// workflow. The lint fails again on the commit and passes on main's head, so the commit fails. Fails where the run again
// of the round before is left going, or asked for once more.
#[tokio::test]
async fn a_round_tried_again_after_a_first_check_failed_cancels_the_run_again_the_round_before_asked_for() {
    let hub = Hub::new().with(lint_first);
    hub.with_workflow(super::red::CI);
    let head = hub.committed().await;
    let page = Check {
        failed_step: Some("Build the page".to_string()),
        ..check("page", red())
    };
    let turns = vec![ci_turn(vec![page, check("check", red())]), ci_turn(Vec::new())];
    hub.github().of_workflow_in_turn("ci.yml", &head, turns);
    let lint_red = || vec![check("lint", red())];
    (hub.github()).of_workflow_in_turn("fast.yml", &head, vec![(lint_red(), None), (lint_red(), None)]);
    (hub.github()).of_workflow("fast.yml", &hub.main_on_github(), vec![passed("lint")], None);
    hub.github().queue_runs();
    hub.github().runs_go_on();
    let round = hub.round();
    let cut = async {
        asked_for(&hub, 2).await;
        hub.github().finish_workflow("ci.yml");
        until("the full workflow is asked for again", || asked_of(&hub, "ci.yml") >= 2).await;
    };
    tokio::select! {
        _ = hub.verdict_of(&head, round) => panic!("the round waits for the runs it asked for"),
        () = cut => {}
    }
    hub.github().start_runs();
    let Asking::Round(run, number) = round else {
        panic!("{round:?} is a round of the check")
    };
    let finishing = async {
        loop {
            hub.github().finish_workflow("fast.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.verdict_of(&head, Asking::Round(run, number + 1)) => verdict.expect("judged"),
        () = finishing => unreachable!("the finishing never ends"),
    };
    assert_eq!(
        cancelled(&hub),
        [numbers_of(&hub, "ci.yml")[1]],
        "the run again of the round before was cancelled: {:?}",
        hub.dispatched()
    );
    assert_eq!(asked_of(&hub, "ci.yml"), 2, "no full workflow was asked for once more");
    assert!(verdict.failed.is_some(), "{verdict:?}");
}

// Of two full workflows, `ci.yml` ends passing by itself before the lint run first starts, and `slow.yml` goes on and
// is cancelled as the lint fails; the lint passes when run again on the commit. Only `slow.yml` is asked for anew, under a
// call no run of the round had; the run of `ci.yml` stands, is asked for once and kept in the records once. Reference:
// acceptance condition 6 ("each full run cancelled beside it ... dispatched again under calls no earlier run of the round
// used; a full run that ended by itself is kept"), and acceptance condition 13, by which each run is one reading. Fails
// where one workflow's run that ended has every workflow asked for anew, or where the run kept is read into the records
// twice.
#[tokio::test]
async fn a_flaky_first_check_asks_anew_only_for_the_full_workflow_cancelled_beside_it() {
    let hub = Hub::new().with(lint_first).with(two_full);
    let head = hub.committed().await;
    let green = || Some(("test-results", fast::junit_green()));
    (hub.github()).of_workflow("ci.yml", &head, vec![passed("lint"), passed("test")], green());
    (hub.github()).of_workflow("slow.yml", &head, vec![passed("test")], green());
    let turns = vec![(vec![check("lint", red())], None), (vec![passed("lint")], None)];
    (hub.github()).of_workflow_in_turn("fast.yml", &head, turns);
    (hub.github()).of_workflow("fast.yml", &hub.main_on_github(), vec![passed("lint")], None);
    hub.github().queue_runs();
    hub.github().runs_go_on();
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let (place, main, repository) = (hub.place(), hub.main_on_github(), Mutex::new(()));
    let on_branch = branch(&place);
    let going = async {
        asked_for(&hub, 3).await;
        hub.github().finish_workflow("ci.yml");
        until("the run of ci.yml is read", || {
            hub.github().calls().contains(&"artifact")
        })
        .await;
        hub.github().start_runs();
        until("the run of slow.yml is cancelled", || !cancelled(&hub).is_empty()).await;
        loop {
            hub.github().finish_workflow("fast.yml");
            hub.github().finish_workflow("slow.yml");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let verdict = tokio::select! {
        verdict = hub.host.verdict_at(&on_branch, &head, &main, hub.round(), &repository, &mut stop) => verdict,
        () = going => unreachable!("the finishing never ends"),
    };
    let verdict = verdict.expect("checked").expect("nothing stopped it");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        cancelled(&hub),
        numbers_of(&hub, "slow.yml")[..1],
        "{:?}",
        hub.dispatched()
    );
    assert_eq!(
        (asked_of(&hub, "ci.yml"), asked_of(&hub, "slow.yml")),
        (1, 2),
        "only the workflow cancelled is asked for anew: {:?}",
        hub.dispatched()
    );
    let slow = calls_of(&hub, "slow.yml");
    assert_ne!(slow[0], slow[1], "the run asked for anew has a call of its own");
    let readings = super::ends::timed(&mut said);
    let ci = (readings.iter()).filter(|r| r.source == work::Source::Full && r.workflow == "ci.yml");
    assert_eq!(ci.count(), 1, "the run of ci.yml is kept once: {readings:?}");
    let by = verdict.by.expect("the runs judged are said");
    let (ci_run, slow_anew) = (
        link(numbers_of(&hub, "ci.yml")[0]),
        link(numbers_of(&hub, "slow.yml")[1]),
    );
    assert!(by.contains(&ci_run) && by.contains(&slow_anew), "{by}");
}

// A first check whose results mark its failure `type="recurs"` is not run again on the commit: the run that found it
// stands as the run on the commit, and main's head is still read, so that a lint main fails as well holds the commit.
#[tokio::test]
async fn a_first_check_that_recurs_is_not_run_again_on_the_commit_and_holds_where_main_fails_it() {
    let hub = Hub::new().with(lint_first);
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let xml =
        r#"<testsuites><testsuite name="lint"><error type="recurs">Type mismatch</error></testsuite></testsuites>"#;
    let marked = vec![("lint.xml".to_string(), xml.as_bytes().to_vec())];
    let green = Some(("test-results", fast::junit_green()));
    hub.github()
        .of_workflow("ci.yml", &head, vec![passed("lint"), passed("test")], green);
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &head,
        vec![(vec![check("lint", red())], Some(("test-results", marked)))],
    );
    hub.github()
        .of_workflow("fast.yml", &main, vec![check("lint", red())], None);
    hub.github().runs_go_on();
    let (verdict, _, _) = hub.red_first(&head).await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    assert!(verdict.held.is_some(), "{verdict:?}");
    let on_commit = (runs(&hub).iter())
        .filter(|(workflow, commit, ..)| workflow == "fast.yml" && *commit == head)
        .count();
    assert_eq!(on_commit, 1, "{:?}", runs(&hub));
}

// Of two first checks that fail, only the one whose results mark its failure `type="recurs"` is not run again: the other
// is run again on the commit, where it passes and is said flaky, and main failing the marked one holds the commit.
#[tokio::test]
async fn a_first_check_that_does_not_recur_is_run_again_beside_one_that_does() {
    let hub = Hub::new().with(lint_first).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.checks.push("proof".to_string());
        ci.full.first_checks.push("proof".to_string());
    });
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let xml =
        r#"<testsuites><testsuite name="proof"><error type="recurs">Type mismatch</error></testsuite></testsuites>"#;
    let marked = vec![("proof.xml".to_string(), xml.as_bytes().to_vec())];
    let green = Some(("test-results", fast::junit_green()));
    hub.github()
        .of_workflow("ci.yml", &head, vec![passed("lint"), passed("test")], green);
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &head,
        vec![
            (
                vec![check("lint", red()), check("proof", red())],
                Some(("test-results", marked)),
            ),
            (vec![passed("lint")], None),
        ],
    );
    hub.github()
        .of_workflow("fast.yml", &main, vec![check("proof", red())], None);
    hub.github().runs_go_on();
    let (verdict, _, _) = hub.red_first(&head).await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    assert!(verdict.held.is_some(), "{verdict:?}");
    let on_commit: Vec<String> = (runs(&hub).into_iter())
        .filter(|(workflow, commit, ..)| workflow == "fast.yml" && *commit == head)
        .map(|(.., checks)| checks)
        .collect();
    assert_eq!(on_commit, ["[\"lint\",\"proof\"]", "[\"lint\"]"]);
    assert!(
        (verdict.observations.iter()).any(|said| said.contains("The check `lint`")),
        "{verdict:?}"
    );
}
