//! What the GitHub host does around a work's pull request, its check and its end: the pull request is a draft named as
//! the work's merge is, whose body says what the work wrote of itself, both following the work, made ready as it
//! merges; a failure read is read as it is, and a work that ended without merging has its pull request closed.

use super::super::api::{Check, Outcome};
use super::*;
use work::timed::{MachineName, NamedTest};

/// A check of a GitHub Actions job of this id, at its own link.
fn job(name: &str, id: u64, outcome: Outcome) -> Check {
    Check {
        id,
        url: Some(format!("https://github.example/actions/runs/1/job/{id}")),
        ..check(name, outcome)
    }
}

fn red() -> Outcome {
    Outcome::Failed("failure".into())
}

/// The work's branch, saying this of itself.
fn about<'a>(place: &'a Place, about: &'a str) -> Branch<'a> {
    Branch { about, ..branch(place) }
}

#[tokio::test]
async fn the_pull_request_is_opened_a_draft_saying_what_the_work_wrote_and_follows_it() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let pulls = hub.github().pull_requests();
    assert_eq!(pulls.len(), 1);
    assert!(pulls[0].draft, "it is opened as a draft");
    assert_eq!(pulls[0].title, "Greet the user");
    let body = &pulls[0].body;
    assert!(body.contains("\n```text\nGreets the user by name.\n```\n"), "{body}");
    assert!(body.contains("\n---\n\nThis pull request carries work W1"), "{body}");
    let edits = |hub: &Hub| {
        (hub.github().asked().into_iter())
            .filter(|a| matches!(a, Asked::Edit { .. }))
            .count()
    };
    // Checked again with nothing new said, nothing is edited.
    hub.verdict(&head).await.unwrap().unwrap();
    assert_eq!(edits(&hub), 0);
    // The work wrote of itself anew: the pull request says it.
    let place = hub.place();
    let branch = about(&place, "Greets the user by name, and by title where one is known.");
    hub.landing_said(&branch, &mut Stop::never()).await;
    assert_eq!(edits(&hub), 1);
    let body = &hub.github().pull_requests()[0].body;
    assert!(
        body.contains("```text\nGreets the user by name, and by title"),
        "{body}"
    );
}

/// What was said to the loop through the channel, as it was said: the events of the work.
pub(super) fn heard(heard: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<engine::Event> {
    let mut events = Vec::new();
    while let Ok(message) = heard.try_recv() {
        if let service::Message::Happened { event, .. } = message {
            events.push(event);
        }
    }
    events
}

/// The pull requests among what was said through the channel, as they were said.
pub(super) fn pulls(said: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<engine::Event> {
    let pulled = |event: &engine::Event| matches!(event, engine::Event::Pulled { .. });
    heard(said).into_iter().filter(pulled).collect()
}

/// The readings of how long a run took among what was said through the channel, as they were said.
pub(super) fn timed(said: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<work::Reading> {
    (heard(said).into_iter())
        .filter_map(|event| match event {
            engine::Event::Timed { reading } => Some(reading),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn each_check_says_the_pull_request_it_checks_the_work_through_for_the_work_to_keep() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    // Opened by the first check and found again by the second, it is said by each: the loop keeps it once.
    for _ in 0..2 {
        hub.landing_said(&branch(&place), &mut stop).await;
    }
    let pull = hub.github().pull_requests()[0].clone();
    let pulled = engine::Event::Pulled {
        number: pull.number,
        url: pull.url,
    };
    assert_eq!(pulls(&mut said), [pulled.clone(), pulled]);
}

// The check says how long the jobs and the tests of its run took, as a run of the full workflows asked for by the round
// that checks: each job by its wall time and each test by its own, in the order of their names.
#[tokio::test]
async fn the_check_says_how_long_the_jobs_and_tests_of_its_run_took_as_the_full_workflows() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let main = hub.main_on_github();
    (hub.host
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await)
        .expect("checked")
        .expect("nothing stopped it");
    // `lint` is a check the fast workflow runs by name, and `test` is no check.
    let job = |name: &str| work::timed::Job {
        name: name.to_string(),
        millis: Some(60_000),
        queued_millis: Some(5_000),
        passed: Some(true),
        named_check: name == "lint",
        machine: Some("github".to_string()),
        runner: None,
        created_at: None,
        failed_step: None,
        cut_off: false,
        stopped_step: None,
    };
    assert_eq!(
        timed(&mut said),
        [work::Reading {
            asking: "run/1/round/1".to_string(),
            source: work::Source::Full,
            commit: head,
            workflow: "ci.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            // The fake numbers the runs from 1000, and this is the first it made.
            run: Some(1000),
            // The tests' project runs its workflows on GitHub's own machines, the one machine its declaration names.
            picked: Some(work::timed::Picked {
                machine: "github".to_string(),
                why: "only".to_string(),
            }),
            jobs: vec![job("lint"), job("test")],
            tests: vec![work::timed::Test {
                test: NamedTest::of("carry", "tools::tests::a"),
                passed: true,
                millis: Some(120),
                over_line: false,
                machine: None,
            }],
            measured_slice: None,
        }]
    );
}

/// The merged checks of a machine `m`, each with the one test the full workflows of the tests' project report, which took
/// 100 ms in each.
pub(super) fn history_of_m(checks: u64) -> Vec<driver::timed::Merge> {
    let key = NamedTest::of("carry", "tools::tests::a");
    (1..=checks)
        .map(|n| driver::timed::Merge {
            work: store::WorkNumber(n),
            time: None,
            jobs: std::collections::BTreeMap::new(),
            workflows: Default::default(),
            tests: std::collections::BTreeMap::from([(key, 100)]),
            machines: std::collections::BTreeMap::from([(key, MachineName::of("m"))]),
        })
        .collect()
}

/// The merged checks of the machine `m`, `history_of_m`, as the suites the check judges by, from `checks` of them.
pub(super) fn history_of_m_suites(checks: u64) -> driver::timed::Suites {
    driver::timed::suites(&history_of_m(checks), 19)
}

/// The JUnit of a run whose one test took half a second, in the file of the job `test`, which says its machine is `m`.
fn on_m() -> Vec<(String, Vec<u8>)> {
    let xml = r#"<testsuites><properties><property name="machine" value="m"/></properties><testsuite name="carry"><testcase name="tools::tests::a" time="0.5"/></testsuite></testsuites>"#;
    vec![("test.xml".to_string(), xml.as_bytes().to_vec())]
}

// Reference: the words of the check (flow/agents/acts/check.toml, `slower`) and the rule of `driver::timed::slower`: a
// check whose tests all passed fails where the tests it shares with the last merged checks of their machine took more
// than 1.7 times their median together, and says the tests furthest above their own median; one past it by no more
// passes. Fails where the check passes a slow machine's tests, fails a fast one's, or says none of the tests.
#[tokio::test]
async fn the_check_fails_where_the_tests_that_passed_took_longer_than_their_machines_own_history_says() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", on_m())),
    );
    let place = hub.place();
    let main = hub.main_on_github();
    let suites = driver::timed::suites(&history_of_m(20), 19);
    let mut stop = Stop::never().suites(suites);
    let verdict = (hub.host)
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect("checked")
        .expect("nothing stopped it");
    // The time of the tests main has is judged on the whole check alone, so a search judges the whole check.
    assert_eq!(verdict.part, Some(Part::Whole), "{verdict:?}");
    let failed = verdict
        .failed
        .expect("the check fails: 500 ms is past 1.7 times 100 ms");
    assert!(
        failed.contains("The tests that ran on the machine m took longer than that machine's own history says"),
        "{failed}"
    );
    assert!(
        failed.contains("The 1 tests this commit shares with each of the machine's last 20 merged checks took 500 ms together here, and 100 ms at the median in those checks: past the line of 170 ms."),
        "{failed}"
    );
    assert!(
        failed.contains("`tools::tests::a` (carry) took 500 ms, against a median of 100 ms"),
        "{failed}"
    );
    // The same run on a machine whose history it is no more than 1.7 times of passes.
    let steady: Vec<driver::timed::Merge> = (history_of_m(20).into_iter())
        .map(|mut check| {
            for millis in check.tests.values_mut() {
                *millis = 400;
            }
            check
        })
        .collect();
    let mut stop = Stop::never().suites(driver::timed::suites(&steady, 19));
    let verdict = (hub.host)
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect("checked")
        .expect("nothing stopped it");
    assert_eq!(verdict.failed, None, "500 ms is under 1.7 times 400 ms");
    assert!(
        verdict.notes.iter().all(|note| !note.contains("not judged")),
        "{:?}",
        verdict.notes
    );
}

// Reference: the same words, `not_judged` and `unnamed`: a machine with fewer merged checks than the judgement needs is
// not judged however slow its tests, and the check says so among its notes with how many it has, as it says how many of
// its tests named no machine. Fails where the check passes without saying either.
#[tokio::test]
async fn the_check_says_which_machine_it_did_not_judge_and_how_many_tests_named_none() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let xml = r#"<testsuites><properties><property name="machine" value="m"/></properties><testsuite name="carry"><testcase name="tools::tests::a" time="0.5"/></testsuite></testsuites>"#;
    let other =
        r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b" time="0.5"/></testsuite></testsuites>"#;
    let files = vec![
        ("test.xml".to_string(), xml.as_bytes().to_vec()),
        ("lint.xml".to_string(), other.as_bytes().to_vec()),
    ];
    hub.github().fast(
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", files)),
    );
    let place = hub.place();
    let main = hub.main_on_github();
    let mut stop = Stop::never().suites(driver::timed::suites(&history_of_m(10), 19));
    let verdict = (hub.host)
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect("checked")
        .expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    assert!(
        verdict.notes.iter().any(|note| note.contains(
            "The tests that ran on the machine m are not judged by how long they took: it has 10 merged checks of its own, and a judgement needs 19."
        )),
        "{:?}",
        verdict.notes
    );
    assert!(
        verdict
            .notes
            .iter()
            .any(|note| note.starts_with("1 tests did not say what machine they ran on")),
        "{:?}",
        verdict.notes
    );
}

// Reference: the words `unshared`: a machine with merged checks enough to judge, none of whose tests in the commit is in
// each of its last merged checks, has nothing compared, however slow the commit's tests are, and the check says so among
// its notes with how many checks it was to be compared with. Fails where the check passes without saying it, or says
// that the machine has too few checks.
#[tokio::test]
async fn the_check_says_where_a_machines_checks_share_no_test_with_the_commit() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", on_m())),
    );
    let place = hub.place();
    let main = hub.main_on_github();
    let key = NamedTest::of("carry", "tools::tests::renamed");
    let history: Vec<driver::timed::Merge> = history_of_m(20)
        .into_iter()
        .map(|mut merge| {
            merge.tests = std::collections::BTreeMap::from([(key, 100)]);
            merge.machines = std::collections::BTreeMap::from([(key, MachineName::of("m"))]);
            merge
        })
        .collect();
    let mut stop = Stop::never().suites(driver::timed::suites(&history, 19));
    let verdict = (hub.host)
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect("checked")
        .expect("nothing stopped it");
    assert_eq!(verdict.failed, None);
    assert!(
        verdict.notes.iter().any(|note| note
            == "The tests that ran on the machine m are not judged by how long they took: none of them is in each of its last 20 merged checks."),
        "{:?}",
        verdict.notes
    );
    assert!(
        verdict
            .notes
            .iter()
            .all(|note| !note.contains("merged checks of its own")),
        "the machine has checks enough: {:?}",
        verdict.notes
    );
}

// A project that declares two full workflows has the check run both, under one asking and on one commit: each run is
// said as a reading of its own, told apart by its workflow, so that what the check took is what both took.
#[tokio::test]
async fn the_check_says_each_full_workflow_s_run_apart_where_the_project_has_two() {
    let hub = Hub::new().with(|config| {
        if let Some(ci) = config.ci.as_mut() {
            ci.full.workflows.push("slow.yml".to_string());
        }
    });
    let head = hub.committed().await;
    hub.green(&head);
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = hub.place();
    let main = hub.main_on_github();
    (hub.host
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await)
        .expect("checked")
        .expect("nothing stopped it");
    let readings = timed(&mut said);
    let of: Vec<(&str, &str, work::Source)> = (readings.iter())
        .map(|r| (r.workflow.as_str(), r.asking.as_str(), r.source))
        .collect();
    assert_eq!(
        of,
        [
            ("ci.yml", "run/1/round/1", work::Source::Full),
            ("slow.yml", "run/1/round/1", work::Source::Full)
        ]
    );
    assert!(
        !readings[0].same_run(&readings[1]),
        "two workflows of one check are two runs, none of them dropped as read again"
    );
}

// A job that failed in each of two full workflows is said, those of the first workflow before those of the second, as
// the workflows are declared.
#[tokio::test]
async fn the_failed_jobs_of_several_full_workflows_are_all_said_in_the_order_the_workflows_are_declared() {
    let hub = Hub::new().with(super::again::two_full);
    let head = hub.committed().await;
    let green = Some(("test-results", super::fast::junit_green()));
    hub.github()
        .of_workflow("ci.yml", &head, vec![check("lint", red())], green.clone());
    hub.github()
        .of_workflow("slow.yml", &head, vec![check("proof", red())], green);
    let failed = hub.verdict(&head).await.unwrap().unwrap().failed.expect("it failed");
    let (lint, proof) = (failed.find("lint"), failed.find("proof"));
    assert!(lint.is_some() && proof.is_some() && lint < proof, "{failed}");
}

// A run refused for a full workflow does not keep the others from being waited for and read: the check fails with the
// refusal of the first workflow, as the workflows are declared, and the run of the workflow that was not refused is read
// and its time said.
#[tokio::test]
async fn a_full_workflow_refused_leaves_the_others_read_and_the_check_failing_with_its_refusal() {
    let hub = Hub::new().with(|config| {
        super::again::two_full(config);
        if let Some(ci) = config.ci.as_mut() {
            ci.full.workflows.push("proof.yml".to_string());
        }
    });
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().refuse_dispatch_of("ci.yml", "HTTP 422: ci.yml is refused");
    hub.github()
        .refuse_dispatch_of("proof.yml", "HTTP 422: proof.yml is refused");
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let (place, main) = (hub.place(), hub.main_on_github());
    let failed = (hub.host)
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect_err("the refusal fails the check");
    assert!(failed.why.contains("ci.yml is refused"), "{}", failed.why);
    assert!(!failed.why.contains("proof.yml"), "{}", failed.why);
    let readings = timed(&mut said);
    let of: Vec<&str> = readings.iter().map(|r| r.workflow.as_str()).collect();
    assert_eq!(of, ["slow.yml"], "the run that was asked for is read");
}

// The full workflows are said in the order they are declared, not the order their runs end: where the second ends first,
// the failed jobs, the links of the verdict and the readings of time are still the first's, then the second's. Reference:
// the decision `the-check-before-the-merge-is-the-full-workflows-once`, which says the check judges them all and the
// order of the declaration; the same runs one after the other gave this order. A check that gathers what each run came
// to as it ends would say the second's first.
#[tokio::test]
async fn the_full_workflows_are_said_in_the_order_they_are_declared_though_the_second_ends_first() {
    let hub = Hub::new().with(super::again::two_full);
    let head = hub.committed().await;
    let green = Some(("test-results", super::fast::junit_green()));
    hub.github()
        .of_workflow("ci.yml", &head, vec![check("lint", red())], green.clone());
    hub.github()
        .of_workflow("slow.yml", &head, vec![check("proof", red())], green);
    hub.github().runs_go_on();
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let (place, main, repository, round) = (hub.place(), hub.main_on_github(), Mutex::new(()), hub.round());
    let on_branch = branch(&place);
    let finishing = async {
        super::again::asked_for(&hub, 2).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        // The job `proof` is red with no failed test of its own, so slow.yml is run again at once, which ends last.
        hub.github().finish_workflow("slow.yml");
        super::again::asked_for(&hub, 3).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("ci.yml");
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("slow.yml");
        // Red again with nothing of its own to explain it, slow.yml is run on main's head, where it judges nothing here.
        super::again::asked_for(&hub, 4).await;
        hub.github().finish_workflow("slow.yml");
    };
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop),
        finishing
    );
    let verdict = verdict.expect("checked").expect("nothing stopped it");
    let failed = verdict.failed.expect("it failed");
    let (lint, proof) = (failed.find("lint"), failed.find("proof"));
    assert!(lint.is_some() && proof.is_some() && lint < proof, "{failed}");
    let by = verdict.by.expect("the runs are said");
    // The run again of slow.yml, the third asked for, is the run it is judged by.
    let run = |id: u64| by.find(&format!("runs/{id}"));
    let (first, second) = (run(hub.run_of("ci.yml")), run(1002));
    assert!(first.is_some() && second.is_some() && first < second, "{by}");
    let readings = timed(&mut said);
    let on_commit = readings.iter().filter(|r| r.commit == head);
    let of: Vec<&str> = on_commit.map(|r| r.workflow.as_str()).collect();
    assert_eq!(of, ["ci.yml", "slow.yml", "slow.yml"]);
}

// A refusal keeps its kind through the check, and the first refused workflow, as they are declared, gives it: where the
// first is refused for good and the second is a fault of GitHub's, the check fails for good; where the first is a fault of
// GitHub's and the second is refused for good, the check is held. Reference: a fault of GitHub's holds, a refusal does
// not; and the plan's rule that the first error in the order of the declaration is the one returned. A check that
// returned the last error, or one that said a held one wherever one workflow's was, would give the other kind.
#[tokio::test]
async fn the_kind_of_the_first_refusal_in_declared_order_is_the_kind_the_check_fails_with() {
    let refused = "HTTP 422: refused for good";
    let fault = "HTTP 503: Service Unavailable";
    for (first, second, held) in [(refused, fault, false), (fault, refused, true)] {
        let hub = Hub::new().with(super::again::two_full);
        let head = hub.committed().await;
        hub.green(&head);
        hub.github().refuse_dispatch_of("ci.yml", first);
        hub.github().refuse_dispatch_of("slow.yml", second);
        let failed = hub.failing(&head).await.expect_err("the check fails");
        assert!(failed.why.contains(first), "{} for {first}", failed.why);
        assert_eq!(failed.hindrance.is_some(), held, "{failed:?}");
    }
}

// The owner's page is told the link of the first full workflow, as they are declared, whose run is not over: it says the
// run of the first while it goes on, whichever of the two runs the wait found first, and the second's once the first is
// over, and no other link in between.
#[tokio::test]
async fn the_page_is_told_the_first_full_run_not_over_and_the_next_as_it_ends() {
    let hub = Hub::new().with(super::again::two_full);
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().runs_go_on();
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().saying(reply.saying(1));
    let (place, main, repository, round) = (hub.place(), hub.main_on_github(), Mutex::new(()), hub.round());
    let on_branch = branch(&place);
    let going = async {
        super::again::asked_for(&hub, 2).await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("ci.yml");
        passed_and_looked_again(&hub, Duration::ZERO).await;
        hub.github().finish_workflow("slow.yml");
    };
    let (verdict, ()) = tokio::join!(
        hub.host
            .verdict_at(&on_branch, &head, &main, round, &repository, &mut stop),
        going
    );
    verdict.expect("checked").expect("nothing stopped it");
    // A run's number is the place of its workflow among those asked for, from 1000.
    let url = |workflow: &str| {
        let place = (hub.dispatched().into_iter())
            .position(|asked| matches!(asked, Asked::Dispatch { workflow: w, .. } if w == workflow))
            .expect("asked for");
        format!("https://github.example/actions/runs/{}", 1000 + place)
    };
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
    let (first, second) = (url("ci.yml"), url("slow.yml"));
    // The second's wait may say its run before the first's has been found, once.
    let expected = [vec![first.clone(), second.clone()], vec![second.clone(), first, second]];
    assert!(expected.contains(&links), "{links:?}");
}

/// The work's branch, its merge named so.
fn named<'a>(place: &'a Place, title: &'a str) -> Branch<'a> {
    Branch { title, ..branch(place) }
}

// The pull request is named as the work's merge is, checked before the work wrote that name and then after, and follows
// it when it is named anew after its check. The commit that lands is named as the merge was as the check made it.
#[tokio::test]
async fn the_pull_request_is_named_as_the_works_merge_is_and_the_commit_that_lands_as_it_was_at_the_check() {
    let hub = Hub::new();
    hub.committed().await;
    // Checked before the work wrote the name of its merge, then after.
    for name in ["Work W1", "Greet the user by name"] {
        assert_eq!(titled(&hub, name).await, name);
    }
    let place = hub.place();
    let checked = hub.landing_of(&named(&place, "Greet the user by name")).await;
    // Named anew after its check, its pull request takes the name it has now.
    let name = "Greet the user by name, and by title where one is known";
    (hub.host
        .merge(&named(&place, name), Some(&checked), &mut Stop::never())
        .await)
        .expect("it merges");
    assert_eq!(hub.github().pull_requests()[0].title, name);
    assert_eq!(
        run(&hub.github().bare, &["log", "-1", "--format=%s", "main"]),
        "Greet the user by name (PR1)",
        "the commit that lands is named as the merge was at the check"
    );
    let titles: Vec<String> = (hub.github().asked().into_iter())
        .filter_map(|asked| match asked {
            Asked::Open { title, .. } | Asked::Edit { title, .. } => Some(title),
            _ => None,
        })
        .collect();
    assert_eq!(
        titles,
        [
            "Work W1".to_string(),
            "Greet the user by name".to_string(),
            name.to_string(),
        ]
    );
}

#[tokio::test]
async fn the_name_of_a_merge_is_published_with_no_mention_reference_or_closing_word_and_cut_to_a_bound() {
    let hub = Hub::new();
    hub.committed().await;
    let z = '\u{200B}';
    assert_eq!(
        titled(&hub, "Fixes #12 for @octocat").await,
        format!("F{z}ixes #{z}12 for @{z}octocat")
    );
    let title = titled(&hub, &"word ".repeat(100)).await;
    assert_eq!(title.chars().count(), 200, "{title}");
    assert!(title.ends_with('…'), "{title}");
}

/// The title of the work's pull request once the check of the work, its merge named so, asked what the commit to land
/// is made with.
async fn titled(hub: &Hub, name: &str) -> String {
    let place = hub.place();
    hub.landing_said(&named(&place, name), &mut Stop::never()).await;
    hub.github().pull_requests()[0].title.clone()
}

#[tokio::test]
async fn what_the_work_wrote_is_published_with_no_mention_reference_closing_word_or_path_of_this_machine() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    let data = hub.repo.data.display().to_string();
    let repo = hub.repo.project.repo.display().to_string();
    let wrote = format!(
        "@octocat fixes #12, Closes https://github.com/o/r/issues/3, resolved o/r#4.\nSee {data}/worktrees/1-x and \
         {repo}/src.\n```\nA fence of its own.\n```"
    );
    let place = hub.place();
    hub.landing_said(&about(&place, &wrote), &mut Stop::never()).await;
    let body = &hub.github().pull_requests()[0].body;
    let z = '\u{200B}';
    for kept_from_acting in [
        format!("@{z}octocat"),
        format!("f{z}ixes #{z}12"),
        format!("C{z}loses https://github.com/o/r/issues/3"),
        format!("r{z}esolved o/r#{z}4"),
    ] {
        assert!(body.contains(&kept_from_acting), "{kept_from_acting:?} in {body}");
    }
    assert!(
        !body.contains(&data) && !body.contains(&repo),
        "a path of this machine: {body}"
    );
    assert!(
        body.contains("<the data directory>/worktrees/1-x and <the repository>/src."),
        "{body}"
    );
    // Its own fence does not end the block it is published in.
    assert!(body.contains("\n````text\n") && body.contains("\n````\n"), "{body}");
    // A long text is cut, saying so.
    let long = "word ".repeat(10_000);
    hub.landing_said(&about(&place, &long), &mut Stop::never()).await;
    let body = &hub.github().pull_requests()[0].body;
    assert!(body.chars().count() < 25_000, "{} characters", body.chars().count());
    assert!(body.contains("(cut: the whole is on the engine's page)"), "{body}");
}

#[tokio::test]
async fn the_draft_is_made_ready_as_it_merges() {
    let hub = Hub::new();
    let checked = hub.committed().await;
    hub.green(&checked);
    hub.verdict(&checked).await.unwrap().unwrap();
    let merged = hub.merge(&checked).await.expect("it merges");
    let asked: Vec<Asked> = (hub.github().asked().into_iter())
        .filter(|a| matches!(a, Asked::Ready(_)))
        .collect();
    assert!(matches!(asked.as_slice(), [Asked::Ready(_)]), "{asked:?}");
    assert!(!hub.github().pull_requests()[0].draft);
    assert_eq!(hub.main_on_github(), merged);
}

#[tokio::test]
async fn a_failure_is_said_as_it_is_each_time_the_commit_is_judged() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let jobs = vec![passed("lint"), job("test", 7, red())];
    hub.github().fast(&head, jobs, Some(("test-results", fast::junit())));
    let first = hub.verdict(&head).await.unwrap().unwrap();
    assert!(first.failed.is_some());
    let again = hub.verdict(&head).await.unwrap().unwrap();
    // Each judging has runs of its own, whose numbers alone differ.
    let same = |text: Option<String>| {
        text.map(|t| {
            let parts: Vec<&str> = t.split("actions/runs/").collect();
            let unnumbered = (parts[1..].iter()).map(|part| part.trim_start_matches(|c: char| c.is_ascii_digit()));
            [parts[0].to_string()]
                .into_iter()
                .chain(unnumbered.map(|rest| format!("actions/runs/N{rest}")))
                .collect::<String>()
        })
    };
    assert_eq!(
        same(again.failed),
        same(first.failed),
        "a failed run is a failed check, each time it is judged"
    );
}

#[tokio::test]
async fn a_work_that_ended_without_merging_has_its_pull_request_closed_saying_so_once() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let place = hub.place();
    hub.host.end(&branch(&place), Ended::Unmerged).await.expect("it closes");
    assert_eq!(hub.github().pull_requests()[0].state, State::Closed);
    // Given again, as after the engine started again, there is nothing open to close.
    hub.host
        .end(&branch(&place), Ended::Unmerged)
        .await
        .expect("nothing to close");
    let closed: Vec<Asked> = (hub.github().asked().into_iter())
        .filter(|a| matches!(a, Asked::Close { .. }))
        .collect();
    assert_eq!(
        closed,
        [Asked::Close {
            number: 1,
            comment: "Its work ended without merging.".to_string()
        }]
    );
    assert_eq!(
        run(&hub.github().bare, &["rev-parse", &place.reference()]),
        head,
        "the branch stays"
    );
}

// Two rounds of the check asked for at once go through one pull request: the one that read the list of them before the
// other's was opened finds the other's where its own is refused.
#[tokio::test]
async fn two_rounds_of_the_check_at_once_go_through_one_pull_request() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().expect("checked");
    hub.github().hide_pulls_once();
    hub.verdict(&head)
        .await
        .expect("checked through the one opened")
        .expect("nothing stopped it");
    assert_eq!(hub.opened(), 1);
}

// The work's branches on GitHub under `wf-try/` and `wf-check/` go when the work ends, merged or not, whatever other
// works have left: the branch a call of `run_tests` that the engine stopped before it read the result left, and the
// branch a run of the check left that way. Fails where either is left behind, or another work's is deleted.
#[tokio::test]
async fn a_work_that_ended_has_the_branches_it_left_on_github_deleted_merged_or_not() {
    for merged in [true, false] {
        let hub = Hub::new();
        let head = hub.committed().await;
        let place = hub.place();
        let bare = hub.github().bare.display().to_string();
        let left = format!("wf-try/{}/call/9", place.branch);
        let checking = format!("wf-check/{}/run/3", place.branch);
        let others = ["wf-try/another-work/call/1", "wf-check/another-work/run/1"];
        for name in [left.as_str(), checking.as_str()].into_iter().chain(others) {
            run(
                &hub.repo.project.repo,
                &["push", "-q", &bare, &format!("{head}:refs/heads/{name}")],
            );
        }
        let ended = if merged { Ended::Merged(None) } else { Ended::Unmerged };
        hub.host.end(&branch(&place), ended).await.expect("it ends");
        let mut deleted = hub.deleted();
        deleted.sort();
        assert_eq!(deleted, [checking, left], "merged: {merged}");
        assert_eq!(hub.trials(), ["wf-try/another-work/call/1"], "merged: {merged}");
        assert_eq!(hub.checks(), ["wf-check/another-work/run/1"], "merged: {merged}");
    }
}

// The branches a call left are harmless beside the pull request: where they cannot be listed, the work's pull request is
// closed all the same, and the failure is said.
#[tokio::test]
async fn a_work_whose_left_branches_cannot_be_listed_has_its_pull_request_closed_all_the_same_and_it_is_said() {
    let mut hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let place = hub.place();
    let url = hub.repo.data.join("no-such-repository.git").display().to_string();
    hub.config_mut().url = url;
    let why = hub
        .host
        .end(&branch(&place), Ended::Unmerged)
        .await
        .expect_err("the listing fails");
    assert!(why.contains("could not be listed on GitHub"), "{why}");
    assert_eq!(hub.github().pull_requests()[0].state, State::Closed);
}

#[tokio::test]
async fn a_reopened_work_has_the_pull_request_its_cancel_closed_opened_again_once_however_often_it_starts() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let place = hub.place();
    // Nothing was closed: nothing is opened.
    hub.host.reopen(&branch(&place)).await.expect("nothing to open");
    hub.host.end(&branch(&place), Ended::Unmerged).await.expect("it closes");
    hub.host.reopen(&branch(&place)).await.expect("it opens again");
    assert_eq!(hub.github().pull_requests()[0].state, State::Open);
    // Asked again, as at a start given again, the open one is left as it is.
    hub.host.reopen(&branch(&place)).await.expect("nothing to open");
    let reopened: Vec<Asked> = (hub.github().asked().into_iter())
        .filter(|a| matches!(a, Asked::Reopen(_)))
        .collect();
    assert_eq!(reopened, [Asked::Reopen(1)]);
    // One merged is never opened again.
    hub.github().merged_by_a_person(1, &head);
    hub.host.reopen(&branch(&place)).await.expect("nothing to open");
    assert_eq!(hub.github().pull_requests()[0].state, State::Merged);
}

#[tokio::test]
async fn only_the_works_pull_request_into_main_is_closed() {
    let hub = Hub::new();
    let checked = hub.pushed_and_checked_after(hub.committed().await).await;
    hub.github().set_base(1, "elsewhere");
    let place = hub.place();
    hub.host
        .end(&branch(&place), Ended::Unmerged)
        .await
        .expect("nothing of the work's to close");
    assert!(!hub.github().asked().iter().any(|a| matches!(a, Asked::Close { .. })));
    assert_eq!(hub.github().pull_requests()[0].state, State::Open, "{checked}");
}

// A work merged with no merge kept, as one merged by hand whose merge has another tree, where the project deletes the
// branch of a merge: there is no commit to say on a pull request, so none is read as open or closed, and the branch is
// deleted. Fails where the branch is left, or a pull request is closed.
#[tokio::test]
async fn a_merged_work_with_no_commit_kept_has_its_branch_deleted_and_no_pull_request_closed() {
    let hub = Hub::new().with(|config| config.delete_branch = true);
    hub.pushed_and_checked_after(hub.committed().await).await;
    let place = hub.place();
    hub.host
        .end(&branch(&place), Ended::Merged(None))
        .await
        .expect("it lets go");
    assert!(hub.deleted().contains(&place.branch), "{:?}", hub.deleted());
    assert_eq!(hub.github().closed_with(), Vec::new());
}

// A work that ended with no pull request, as one that delivers or concludes, where the project deletes the branch of a
// merge: GitHub is asked to delete no branch of it. Fails where it is let go as a merged pull request's work.
#[tokio::test]
async fn a_work_with_no_pull_request_has_no_branch_of_its_own_deleted() {
    let hub = Hub::new().with(|config| config.delete_branch = true);
    let place = hub.place();
    hub.host.end(&branch(&place), Ended::NoPull).await.expect("it lets go");
    assert_eq!(hub.deleted(), Vec::<String>::new());
}

#[tokio::test]
async fn a_pull_request_merged_or_none_at_all_is_not_closed() {
    let hub = Hub::new();
    let place = hub.place();
    hub.committed().await;
    hub.host
        .end(&branch(&place), Ended::Unmerged)
        .await
        .expect("nothing to close");
    let checked = hub.pushed_and_checked().await;
    hub.github().merged_by_a_person(1, &checked);
    hub.host
        .end(&branch(&place), Ended::Unmerged)
        .await
        .expect("nothing to close");
    assert!(!hub.github().asked().iter().any(|a| matches!(a, Asked::Close { .. })));
    assert_eq!(hub.github().pull_requests()[0].state, State::Merged);
}

/// A host whose words for what it writes on a pull request are not those of the repository's files: every part of them
/// is marked, so that what the host writes is told from what it has no words for.
fn hub_with_other_words() -> Hub {
    let mut hub = Hub::new();
    hub.config_mut().words = flow::agents::PullRequest {
        about: "ABOUT\n{about}\nEND\n".to_string(),
        body: "BODY {work}.".to_string(),
        cut: "CUT".to_string(),
        merged: "MERGED {name} no.{number}".to_string(),
        closed: "CLOSED".to_string(),
        landed: "LANDED AS {commit}".to_string(),
        superseded: "SUPERSEDED BY {url}".to_string(),
        withheld: flow::agents::Withheld {
            data: "<D>".to_string(),
            repository: "<R>".to_string(),
            home: "<H>".to_string(),
        },
    };
    let words = hub.host.config.words.withheld.clone();
    let kept = withheld(&hub.repo.data, &hub.repo.project.repo, None, &words);
    hub.config_mut().withheld = kept;
    hub
}

// What the engine writes on the pull request is the words of its file, and nothing else: with other words, the body,
// the mark of a cut, what stands for a path of this machine, the title the merge makes and the comment a closed one
// has are those, with the work's number written as a work's is.
#[tokio::test]
async fn what_the_engine_writes_on_the_pull_request_is_the_words_of_its_file_and_nothing_else() {
    let hub = hub_with_other_words();
    let head = hub.committed().await;
    hub.green(&head);
    let data = hub.repo.data.display().to_string();
    let place = hub.place();
    let long = format!("See {data}/x. {}", "word ".repeat(10_000));
    let described = Branch {
        title: "Greet",
        ..about(&place, &long)
    };
    let checked = hub.landing_of(&described).await;
    let body = &hub.github().pull_requests()[0].body;
    assert!(body.starts_with("ABOUT\n```text\nSee <D>/x. word"), "{body}");
    assert!(body.ends_with("\nCUT\n```\nEND\nBODY W1."), "{body}");
    assert!(!body.contains(&data), "{body}");
    (hub.host
        .merge(&named(&place, "Greet"), Some(&checked), &mut Stop::never())
        .await)
        .expect("it merges");
    assert_eq!(
        run(&hub.github().bare, &["log", "-1", "--format=%s", "main"]),
        "MERGED Greet no.1"
    );

    let hub = hub_with_other_words();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    hub.host
        .end(&branch(&hub.place()), Ended::Unmerged)
        .await
        .expect("it closes");
    let closed: Vec<Asked> = (hub.github().asked().into_iter())
        .filter(|a| matches!(a, Asked::Close { .. }))
        .collect();
    assert_eq!(
        closed,
        [Asked::Close {
            number: 1,
            comment: "CLOSED".to_string()
        }]
    );
}

// Each path of this machine is said by its own words, the data directory, the project's repository and the home
// directory, whichever of them lies inside another: the longest is said first, so that a path inside another is said as
// the one it is. Reference: the file `flow/agents/pull_request.toml`, whose `[withheld]` names the three.
#[test]
fn each_path_of_this_machine_is_said_by_its_own_words_and_the_longest_first() {
    use crate::host::github::{neutral, withheld};
    let said = flow::agents::Withheld {
        data: "<D>".to_string(),
        repository: "<R>".to_string(),
        home: "<H>".to_string(),
    };
    let (data, repo, home) = ("/h/me/wf/data", "/h/me/code/project", "/h/me");
    let paths = withheld(
        std::path::Path::new(data),
        std::path::Path::new(repo),
        Some(home.to_string()),
        &said,
    );
    let text = format!("a {data}/w b {repo}/src c {home}/.config d {home}");
    assert_eq!(
        neutral(&text, &paths, "CUT"),
        "a <D>/w b <R>/src c <H>/.config d <H>",
        "each path by its words"
    );
    // A home directory that is the root says nothing of the machine, and is not withheld.
    let paths = withheld(
        std::path::Path::new(data),
        std::path::Path::new(repo),
        Some("/".to_string()),
        &said,
    );
    assert_eq!(neutral("/h/me/wf/data/x /etc", &paths, "CUT"), "<D>/x /etc");
}

// A work that wrote nothing of itself has a body of what the pull request is alone: the words that frame what a work
// wrote are not written round nothing. Reference: the file `flow/agents/pull_request.toml`, where `about` is said
// "where the work wrote of itself, then `body`".
#[tokio::test]
async fn a_work_that_wrote_nothing_of_itself_has_a_pull_request_body_of_its_own_words_alone() {
    let hub = hub_with_other_words();
    let head = hub.committed().await;
    hub.green(&head);
    let place = hub.place();
    for wrote in ["", "  \n\t "] {
        hub.landing_said(&about(&place, wrote), &mut Stop::never()).await;
        assert_eq!(hub.github().pull_requests()[0].body, "BODY W1.", "{wrote:?}");
    }
}

// Reference: the words of the check (`slower`) and the rule of `driver::timed::slower`: each machine is judged by its own
// history, so a check whose tests ran on two machines, both slower than their own checks, fails once for each and names
// both machines; a machine whose tests are not slower is not named.
#[tokio::test]
async fn the_check_names_each_machine_whose_tests_took_longer_than_its_own_history_says() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let on = |machine: &str, test: &str| {
        format!(
            r#"<testsuites><properties><property name="machine" value="{machine}"/></properties><testsuite name="carry"><testcase name="{test}" time="0.5"/></testsuite></testsuites>"#
        )
    };
    let files = vec![
        ("test.xml".to_string(), on("m", "tools::tests::a").into_bytes()),
        ("lint.xml".to_string(), on("n", "tools::tests::b").into_bytes()),
        ("page.xml".to_string(), on("o", "tools::tests::c").into_bytes()),
    ];
    hub.github().fast(
        &head,
        vec![passed("lint"), passed("test"), passed("page")],
        Some(("test-results", files)),
    );
    let place = hub.place();
    let main = hub.main_on_github();
    let history: Vec<driver::timed::Merge> = (1..=20)
        .map(|n| {
            let rows = [("a", "m", 100), ("b", "n", 100), ("c", "o", 400)];
            let mut check = driver::timed::Merge {
                work: store::WorkNumber(n),
                time: None,
                jobs: std::collections::BTreeMap::new(),
                workflows: Default::default(),
                tests: std::collections::BTreeMap::new(),
                machines: std::collections::BTreeMap::new(),
            };
            for (test, machine, millis) in rows {
                let key = NamedTest::of("carry", &format!("tools::tests::{test}"));
                check.tests.insert(key, millis);
                check.machines.insert(key, MachineName::of(machine));
            }
            check
        })
        .collect();
    let mut stop = Stop::never().suites(driver::timed::suites(&history, 19));
    let verdict = (hub.host)
        .verdict_at(&branch(&place), &head, &main, hub.round(), &Mutex::new(()), &mut stop)
        .await
        .expect("checked")
        .expect("nothing stopped it");
    let failed = verdict.failed.expect("500 ms is past 1.7 times 100 ms on two machines");
    assert!(failed.contains("on the machine m took longer"), "{failed}");
    assert!(failed.contains("on the machine n took longer"), "{failed}");
    assert!(
        !failed.contains("machine o"),
        "500 ms is under 1.7 times 400 ms on o: {failed}"
    );
}

// Reference: the convention in results.rs's header: the machine a file says is the value of the property `machine` in
// the properties of its root element, whichever root it has, and every test of the file is of it; a property inside a test
// is not the root's and says no machine of the file.
#[test]
fn the_machine_of_a_file_is_read_from_the_properties_of_its_root_and_not_from_a_test_in_it() {
    let suite_root = r#"<testsuite name="u"><properties><property name="machine" value="x"/></properties><testcase name="a" time="0.1"/></testsuite>"#;
    let in_a_test = r#"<testsuites><testsuite name="u"><testcase name="b" time="0.1"><properties><property name="machine" value="evil"/></properties></testcase></testsuite></testsuites>"#;
    let run = super::super::results::read(&[
        ("rooted.xml".to_string(), suite_root.as_bytes().to_vec()),
        ("inside.xml".to_string(), in_a_test.as_bytes().to_vec()),
    ])
    .expect("both are JUnit");
    let got: Vec<(&str, Option<&str>)> = (run.cases.iter())
        .map(|c| (c.test.name.as_str(), c.machine.as_deref()))
        .collect();
    assert_eq!(got, [("a", Some("x")), ("b", None)]);
}

// A check of a work whose pull request someone closed refuses it, saying that another pull request of the branch lets the
// work go on as well as reopening this one. Fails where the refusal names reopening alone.
#[tokio::test]
async fn a_check_of_a_closed_pull_request_says_another_of_the_branch_also_lets_the_work_go_on() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.green(&head);
    hub.verdict(&head).await.unwrap().unwrap();
    let pull = hub.github().pull_requests()[0].number;
    hub.github().close(pull);
    let said = format!("{:?}", hub.verdict(&head).await);
    assert!(
        said.contains("was closed on GitHub: reopen it, or open another pull request of the branch into main"),
        "{said}"
    );
}
