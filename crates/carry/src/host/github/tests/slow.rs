//! The check before a merge on the GitHub host where a test new to the project passed in the full workflows and took
//! longer than the limit the project declares for one test (`test_too_long`, 200 ms here): it is run again by the fast
//! workflow on the commit by its name, and once more where it took longer again; one that took longer in all three runs
//! fails the commit, unless it takes longer on the head of main as well, which holds the commit. A test the project's
//! merged checks have by its unit and its name, or one the full workflows list as run every night, is not judged. Each
//! test here runs in well under a second alone, a repository on disk and GitHub in memory, and is the only one that
//! holds the verdict to the time a test took.

use std::collections::BTreeSet;

use super::red::runs;
use super::*;

/// A test of a run: its unit, its name, whether it passed and the milliseconds it took.
type Case = (&'static str, &'static str, bool, u64);

/// The test the tests below are about, new to the project, in the unit `carry`.
const SLOW: &str = "tools::tests::slow_one";

/// The JUnit of a run, in the file named, each test in a unit of its own.
fn junit_of(file: &str, tests: &[Case]) -> Vec<(String, Vec<u8>)> {
    let suites: String = (tests.iter())
        .map(|(unit, name, passed, millis)| {
            let failure = if *passed {
                String::new()
            } else {
                format!("<failure message=\"assertion failed\">thread '{name}' panicked</failure>")
            };
            let time = *millis as f64 / 1000.0;
            format!(
                r#"<testsuite name="{unit}"><testcase name="{name}" time="{time:.3}">{failure}</testcase></testsuite>"#
            )
        })
        .collect();
    vec![(
        file.to_string(),
        format!("<testsuites>{suites}</testsuites>").into_bytes(),
    )]
}

/// The jobs of a run whose tests are these: the lint passed, and the tests' job passed where each test did.
fn jobs_of(tests: &[Case]) -> Vec<Check> {
    let test = if tests.iter().all(|t| t.2) {
        passed("test")
    } else {
        check("test", Outcome::Failed("failure".into()))
    };
    vec![passed("lint"), test]
}

/// Where a test of the full workflows' file of the job `test` came to.
fn full(hub: &Hub, commit: &str, tests: &[Case]) {
    hub.github().of_workflow(
        "ci.yml",
        commit,
        jobs_of(tests),
        Some(("test-results", junit_of("test.xml", tests))),
    );
}

/// What each run of the fast workflow on the commit, in the order they are asked for, comes to; the last for any more.
fn fast_in_turn(hub: &Hub, commit: &str, turns: &[&[Case]]) {
    let turns = (turns.iter())
        .map(|tests| (jobs_of(tests), Some(("test-results", junit_of("junit.xml", tests)))))
        .collect();
    hub.github().of_workflow_in_turn("fast.yml", commit, turns);
}

impl Hub {
    /// A host whose project declares 200 milliseconds as the longest one test may take.
    fn limited() -> Hub {
        Hub::new().with(|config| {
            let ci = config.ci.as_mut().expect("the project declares workflows");
            ci.test_too_long = Some("200ms".to_string());
        })
    }

    /// The verdict of the check on the commit, given the tests the project's merged checks have, and the readings of how
    /// long the runs took that the check said, in the order it said them.
    async fn judged_with(&self, commit: &str, known: &[(&str, &str)]) -> (Verdict, Vec<work::Reading>) {
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::RoundReply::new(WORK, RunId(1), to);
        let known: BTreeSet<(String, String)> = (known.iter())
            .map(|(unit, name)| (unit.to_string(), name.to_string()))
            .collect();
        let mut stop = Stop::never().hosting(reply.hosting()).known_tests(Arc::new(known));
        let (place, main) = (self.place(), self.main_on_github());
        let verdict = (self.host)
            .verdict(&branch(&place), commit, &main, self.round(), &Mutex::new(()), &mut stop)
            .await
            .expect("the check judges")
            .expect("it was not told to stop");
        (verdict, super::ends::timed(&mut said))
    }
}

/// The runs GitHub was asked for, each as its workflow, the commit and the tests it names, without the checks.
fn asked(hub: &Hub) -> Vec<(String, String, String)> {
    (runs(hub).into_iter())
        .map(|(workflow, commit, tests, _)| (workflow, commit, tests))
        .collect()
}

fn run_of(workflow: &str, commit: &str, tests: &str) -> (String, String, String) {
    (workflow.to_string(), commit.to_string(), tests.to_string())
}

/// What a reading says of a test: whether it passed and took longer than the line as the check judged, none where the
/// reading has no such test.
fn of_test(reading: &work::Reading, unit: &str, name: &str) -> Option<(bool, bool)> {
    (reading.tests.iter())
        .find(|t| t.unit == unit && t.name == name)
        .map(|t| (t.passed, t.over_line))
}

/// The readings of the fast workflow's runs on this commit, in the order they were said.
fn fast_on<'a>(readings: &'a [work::Reading], commit: &str) -> Vec<&'a work::Reading> {
    (readings.iter())
        .filter(|r| r.source == work::Source::Fast && r.commit == commit)
        .collect()
}

// A test new to the project that took longer than the line in the full workflows and the line or less when the fast
// workflow ran it again passes the commit: nothing is said of it, no second reading is made and nothing is run on main.
// The test took exactly the line the second time, which is not over it.
#[tokio::test]
async fn a_new_test_over_the_line_that_takes_the_line_or_less_when_run_again_passes_the_commit() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(
        &hub,
        &head,
        &[("carry", SLOW, true, 300), ("carry", "tools::tests::a", true, 10)],
    );
    fast_in_turn(&hub, &head, &[&[("carry", SLOW, true, 200)]]);
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert!(verdict.observations.is_empty(), "{verdict:?}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("{SLOW}\n"))
        ],
        "the test alone is run again, once"
    );
    let on_commit = fast_on(&readings, &head);
    assert_eq!(on_commit.len(), 1, "{readings:?}");
    assert_eq!(
        of_test(on_commit[0], "carry", SLOW),
        Some((true, false)),
        "the line is not over"
    );
}

// A test that took the line in the full workflows is not over it, and one that took one millisecond more is: the first
// is not run again, the second is.
#[tokio::test]
async fn a_time_of_the_line_is_not_over_it_and_one_more_millisecond_is() {
    for (millis, again) in [(200, false), (201, true)] {
        let hub = Hub::limited();
        let head = hub.committed().await;
        full(&hub, &head, &[("carry", SLOW, true, millis)]);
        fast_in_turn(&hub, &head, &[&[("carry", SLOW, true, 100)]]);
        let (verdict, _) = hub.judged_with(&head, &[]).await;
        assert_eq!(
            (&verdict.failed, &verdict.held),
            (&None, &None),
            "{millis}: {verdict:?}"
        );
        assert_eq!(
            asked(&hub).len(),
            if again { 2 } else { 1 },
            "{millis} ms: {:?}",
            asked(&hub)
        );
    }
}

// The test took longer than the line the first time it was run again and the line or less the second: the commit passes,
// after exactly three runs of the workflows and none on main.
#[tokio::test]
async fn a_second_reading_is_made_only_where_the_first_is_over_the_line_and_one_under_it_passes_the_commit() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 150)]],
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("{SLOW}\n")),
            run_of("fast.yml", &head, &format!("{SLOW}\n")),
        ]
    );
}

// The test took longer than the line in the full workflows and in both runs again: the commit fails, saying what the test
// took each time and the line, and the test is run on main's head, which has no test of its name, so that the commit's
// change is what makes it slow. The two runs again on the commit are runs of their own: the second is given again as the
// first is not, and their readings are two, `again` 0 and 1, with the test marked over the line in each, as in the one on
// main; the full workflows' reading is not marked, as nothing judged it.
#[tokio::test]
async fn a_new_test_over_the_line_in_all_three_readings_fails_the_commit_saying_each_time() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 250)]],
    );
    fast_in_turn(&hub, &main, &[&[("carry", "tools::tests::a", true, 10)]]);
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.expect("the commit fails");
    let too_slow = format!(
        "The test `{SLOW}` is new to the project and took 0.3, 0.28, 0.25 seconds in the three runs of it the check made, \
         the full workflows and the fast workflow twice, each over the 0.2 seconds one test may take."
    );
    assert!(failed.contains(&too_slow), "{failed}");
    assert!(
        failed.ends_with(&format!(
            "These took longer than the limit on the commit, and not on the head of main: `{SLOW}`."
        )),
        "{failed}"
    );
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("{SLOW}\n")),
            run_of("fast.yml", &head, &format!("{SLOW}\n")),
            run_of("fast.yml", &main, &format!("{SLOW}\n")),
        ]
    );
    let again: Vec<u32> = fast_on(&readings, &head).iter().map(|r| r.again).collect();
    assert_eq!(again, [0, 1], "{readings:?}");
    for reading in fast_on(&readings, &head) {
        assert_eq!(of_test(reading, "carry", SLOW), Some((true, true)), "{reading:?}");
    }
    let full_reading = (readings.iter())
        .find(|r| r.source == work::Source::Full)
        .expect("the full run is read");
    assert_eq!(
        of_test(full_reading, "carry", SLOW),
        Some((true, false)),
        "{full_reading:?}"
    );
    assert_eq!(fast_on(&readings, &main).len(), 1, "{readings:?}");
}

// The test is on main's head and took longer than the line there too, as a test a pull request opened by hand added
// does: the commit is held, not failed, since its change is not what makes the test slow, and the reading of main's run
// keeps the test as it passed and marks it over the line, which the engine reads as red on main. Where it took the line
// or less there, the commit fails.
#[tokio::test]
async fn a_new_test_over_the_line_on_mains_head_too_holds_the_commit_and_one_under_it_there_fails_it() {
    for (on_main, held) in [(260, true), (200, false)] {
        let hub = Hub::limited();
        let head = hub.committed().await;
        let main = hub.main_on_github();
        full(&hub, &head, &[("carry", SLOW, true, 300)]);
        fast_in_turn(
            &hub,
            &head,
            &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 250)]],
        );
        fast_in_turn(&hub, &main, &[&[("carry", SLOW, true, on_main)]]);
        let (verdict, readings) = hub.judged_with(&head, &[]).await;
        let says = format!(
            "These took longer than the limit on the commit, and on the head of main, {main}, as well: `{SLOW}`."
        );
        if held {
            assert_eq!(verdict.failed, None, "{verdict:?}");
            let held = verdict.held.expect("the commit is held");
            assert!(held.starts_with(&says), "{held}");
            assert!(held.contains("took 0.3, 0.28, 0.25 seconds"), "{held}");
        } else {
            assert_eq!(verdict.held, None, "{verdict:?}");
            let failed = verdict.failed.expect("the commit fails");
            assert!(
                !failed.contains(&says) && failed.contains("and not on the head of main"),
                "{failed}"
            );
        }
        let on_main_reading = fast_on(&readings, &main);
        assert_eq!(on_main_reading.len(), 1, "{readings:?}");
        assert_eq!(
            of_test(on_main_reading[0], "carry", SLOW),
            Some((true, held)),
            "it passed there, over the line where it took longer than it"
        );
    }
}

// A test the project's merged checks have, by its unit and its name, is not judged however long it took, and is not run
// again; one with a name they have in another unit, and one with a name of its own, are new. With every one known, the
// verdict needs nothing but the full workflows.
#[tokio::test]
async fn a_test_the_merged_checks_have_is_not_judged_and_a_renamed_one_and_one_in_another_unit_are_new() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let tests: &[Case] = &[
        ("carry", "tools::tests::known", true, 900),
        ("carry", "tools::tests::renamed", true, 900),
        ("other", "tools::tests::known", true, 900),
    ];
    full(&hub, &head, tests);
    fast_in_turn(
        &hub,
        &head,
        &[&[
            ("carry", "tools::tests::renamed", true, 90),
            ("other", "tools::tests::known", true, 90),
        ]],
    );
    let (verdict, _) = hub.judged_with(&head, &[("carry", "tools::tests::known")]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, "tools::tests::renamed\ntools::tests::known\n"),
        ],
        "the renamed test and the one that moved are run again, the one the checks have is not"
    );
    let all_known = Hub::limited();
    let head = all_known.committed().await;
    full(&all_known, &head, tests);
    let known = [
        ("carry", "tools::tests::known"),
        ("carry", "tools::tests::renamed"),
        ("other", "tools::tests::known"),
    ];
    let (verdict, _) = all_known.judged_with(&head, &known).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(asked(&all_known), [run_of("ci.yml", &head, "")], "nothing is run again");
}

// A project that declares no limit has none judged: what the full workflows found is the verdict, whatever a new test took.
#[tokio::test]
async fn a_project_that_declares_no_limit_judges_no_time() {
    let hub = Hub::new();
    let head = hub.committed().await;
    full(&hub, &head, &[("carry", SLOW, true, 90_000)]);
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(asked(&hub), [run_of("ci.yml", &head, "")]);
    assert!(
        readings.iter().all(|r| r.tests.iter().all(|t| !t.over_line)),
        "{readings:?}"
    );
}

// A test the artifact lists as run every night, by itself or as every test of its unit, is not judged: a change that
// adds one to a group runs it in that merge, and the group is what keeps its time.
#[tokio::test]
async fn a_test_the_full_workflows_list_as_run_every_night_is_not_judged() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let tests: &[Case] = &[
        ("carry", SLOW, true, 900),
        ("src/console/a.browser.test.tsx", "a page > shows it", true, 900),
        ("carry", "tools::tests::judged", true, 900),
    ];
    let mut files = junit_of("test.xml", tests);
    files.push((
        "rust-nightly-tests.txt".to_string(),
        format!("carry\t{SLOW}\n").into_bytes(),
    ));
    files.push((
        "page-nightly-tests.txt".to_string(),
        "src/console/a.browser.test.tsx\n".to_string().into_bytes(),
    ));
    hub.github()
        .of_workflow("ci.yml", &head, jobs_of(tests), Some(("test-results", files)));
    fast_in_turn(&hub, &head, &[&[("carry", "tools::tests::judged", true, 50)]]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, "tools::tests::judged\n")
        ],
        "only the test no list names is run again"
    );
}

// The test the full workflows failed and a new one that took longer than the line are run again together, in one run. The
// one that failed and passed is said maybe flaky and observed; the new one is not, as it did not fail.
#[tokio::test]
async fn a_failed_test_and_a_slow_new_one_are_run_again_together_and_only_the_failed_one_is_flaky() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let tests: &[Case] = &[("carry", "tools::tests::b", false, 30), ("carry", SLOW, true, 300)];
    full(&hub, &head, tests);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", "tools::tests::b", true, 30), ("carry", SLOW, true, 120)]],
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(verdict.observations.len(), 1, "{verdict:?}");
    assert!(verdict.observations[0].contains("`tools::tests::b`"), "{verdict:?}");
    assert!(
        !verdict.notes.iter().any(|note| note.contains("slow_one")),
        "{verdict:?}"
    );
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("tools::tests::b\n{SLOW}\n"))
        ],
        "one run again for both, the test that failed first"
    );
}

// A new test that took longer than the line and then fails when it is run again is a test the check found failing: as one
// the full workflows failed, it is run on main's head, and is not a maybe flaky one. Held where it fails there too,
// failed where it passes.
#[tokio::test]
async fn a_slow_new_test_that_fails_when_run_again_is_judged_as_a_failed_test_is() {
    for (passes_on_main, held) in [(false, true), (true, false)] {
        let hub = Hub::limited();
        let head = hub.committed().await;
        let main = hub.main_on_github();
        full(&hub, &head, &[("carry", SLOW, true, 300)]);
        fast_in_turn(&hub, &head, &[&[("carry", SLOW, false, 50)]]);
        fast_in_turn(&hub, &main, &[&[("carry", SLOW, passes_on_main, 50)]]);
        let (verdict, _) = hub.judged_with(&head, &[]).await;
        assert!(verdict.observations.is_empty(), "it is no flaky test: {verdict:?}");
        if held {
            assert_eq!(verdict.failed, None, "{verdict:?}");
            let held = verdict.held.as_ref().expect("held");
            assert!(
                held.contains(&format!("also failed on the head of main, {main}: `{SLOW}`.")),
                "{verdict:?}"
            );
        } else {
            assert_eq!(verdict.held, None, "{verdict:?}");
            let failed = verdict.failed.expect("failed");
            assert!(
                failed.ends_with(&format!(
                    "These failed again on the commit, but not on the head of main: `{SLOW}`."
                )),
                "{failed}"
            );
        }
        assert_eq!(
            asked(&hub).len(),
            3,
            "the full workflows, the run again and the run on main"
        );
    }
}

// Where the commit fails before the tests that took long are run again, because the full workflows found something else
// red or the checks the fast workflow runs by name are red beside a failed test, each such test is listed with what it
// took and the line, said to be read once and not judged. The first has no run again; the second, which the lint of the
// run again fails, has one.
#[tokio::test]
async fn a_commit_that_fails_before_the_slow_tests_are_run_again_lists_each_as_not_judged_yet() {
    let said = format!(
        "The test `{SLOW}` is new to the project and took 0.3 seconds in the full workflows, over the 0.2 seconds one \
         test may take. That is one reading and is not judged: it is run again once nothing else fails the commit."
    );
    // The lint of the full workflows is red, and no test failed: the commit fails with it, nothing is run again.
    let hub = Hub::limited();
    let head = hub.committed().await;
    let jobs = vec![check("lint", Outcome::Failed("failure".into())), passed("test")];
    let tests: &[Case] = &[("carry", SLOW, true, 300)];
    hub.github().of_workflow(
        "ci.yml",
        &head,
        jobs,
        Some(("test-results", junit_of("test.xml", tests))),
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert!(verdict.notes.contains(&said), "{verdict:?}");
    assert_eq!(asked(&hub).len(), 1, "nothing is run again");
    // A test failed beside it, so that the checks are run again too, and the lint of the run again is red.
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(
        &hub,
        &head,
        &[("carry", "tools::tests::b", false, 30), ("carry", SLOW, true, 300)],
    );
    let again: &[Case] = &[("carry", "tools::tests::b", true, 30), ("carry", SLOW, true, 280)];
    hub.github().of_workflow(
        "fast.yml",
        &head,
        vec![check("lint", Outcome::Failed("failure".into())), passed("test")],
        Some(("test-results", junit_of("junit.xml", again))),
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert!(verdict.notes.contains(&said), "{verdict:?}");
    assert_eq!(asked(&hub).len(), 2, "the run again, and nothing on main");
}

// Where no test failed and only a test that took long is run again, the checks the fast workflow runs by name are not
// run beside it: the full workflows have passed them, and a lint that is red in the run again would fail the commit for
// nothing that has to do with the time. Where a test failed too, they are run again beside both.
#[tokio::test]
async fn the_checks_the_fast_workflow_runs_by_name_are_run_again_only_beside_a_failed_test() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    hub.github().of_workflow(
        "fast.yml",
        &head,
        vec![check("lint", Outcome::Failed("failure".into())), passed("test")],
        Some(("test-results", junit_of("junit.xml", &[("carry", SLOW, true, 100)]))),
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let ran: Vec<_> = (runs(&hub).into_iter()).map(|(w, _, t, k)| (w, t, k)).collect();
    assert_eq!(
        ran,
        [
            ("ci.yml".to_string(), String::new(), String::new()),
            ("fast.yml".to_string(), format!("{SLOW}\n"), String::new()),
        ],
        "the run again names no check"
    );
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(
        &hub,
        &head,
        &[("carry", "tools::tests::b", false, 30), ("carry", SLOW, true, 300)],
    );
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", "tools::tests::b", true, 30), ("carry", SLOW, true, 100)]],
    );
    hub.judged_with(&head, &[]).await;
    let checks: Vec<_> = (runs(&hub).into_iter()).map(|(_, _, _, k)| k).collect();
    assert_eq!(
        checks,
        ["", "[\"lint\"]"],
        "the run again beside a failed test names the check"
    );
}

// A result of `run_tests` says the line after the time of a test that passed and took longer than it, and says the time of
// every other test, and of every test where the project declares no line, as it always has: the time as the results
// write it.
#[tokio::test]
async fn a_test_that_passed_over_the_line_is_said_with_it_in_a_result_of_run_tests_and_no_other_is() {
    let tests: &[Case] = &[
        ("carry", "tools::tests::over", true, 300),
        ("carry", "tools::tests::at", true, 200),
        ("carry", "tools::tests::under", true, 120),
        ("carry", "tools::tests::failed_over", false, 900),
    ];
    for limit in [true, false] {
        let hub = if limit { Hub::limited() } else { Hub::new() };
        let head = hub.committed().await;
        hub.github().fast(
            &head,
            jobs_of(tests),
            Some(("test-results", junit_of("junit.xml", tests))),
        );
        let named = fast::named(
            &[
                "tools::tests::over",
                "tools::tests::at",
                "tools::tests::under",
                "tools::tests::failed_over",
            ],
            &[],
        );
        let said = hub.named_check(&named).await.unwrap().expect("nothing stopped it");
        let over = "- tools::tests::over: passed in 0.300 s";
        let over_said = format!("{over}, over the 0.2 s one test may take");
        assert_eq!(said.contains(&over_said), limit, "{said}");
        assert_eq!(
            said.contains(&format!("{over}\n")) || said.ends_with(over),
            !limit,
            "{said}"
        );
        for line in [
            "- tools::tests::at: passed in 0.200 s",
            "- tools::tests::under: passed in 0.120 s",
            "- tools::tests::failed_over: failed in 0.900 s",
        ] {
            assert!(said.contains(line), "{line}\n{said}");
        }
        assert!(
            !said.contains("0.200 s, over"),
            "a test of the line's time is not over it: {said}"
        );
        assert!(
            !said.contains("0.900 s, over"),
            "a test that failed is not said over it: {said}"
        );
    }
}
