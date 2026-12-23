//! The edges of the check of a test new to the project that took longer than the limit the project declares for one test
//! (`slow`): a time of exactly the line in the last reading, the same name in two units, two tests too slow where only one
//! is too slow on main's head, a test the results give no time for, and a test that failed. Each rests on what the item
//! says of the line (a reading over it is one longer than it, one equal to it is not), on the unit and name that tell a
//! test apart in the JUnit (the contract in `results.rs`), on the rule that a commit is held only where every test that
//! makes it fail is red on main as well, and on the rule that a test slow on main's head too is not the change's.

use super::slow::{Case, SLOW, asked, fast_in_turn, fast_on, full, junit_of, of_test, run_of};
use super::*;
use crate::host::NewTest;

/// The full workflows and two runs again of a new test that took 300 ms, 280 ms and then `third` ms: the verdict and how
/// many runs were asked for.
async fn with_a_third_reading_of(third: u64) -> (Verdict, usize) {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, third)]],
    );
    fast_in_turn(&hub, &main, &[&[("carry", "tools::tests::a", true, 10)]]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    (verdict, asked(&hub).len())
}

// The last of three readings takes exactly the line: it is not over it, so the test is not too slow and the commit passes,
// with the two runs again and none on main.
#[tokio::test]
async fn a_third_reading_of_the_line_is_not_over_it() {
    let (verdict, runs) = with_a_third_reading_of(200).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        runs, 3,
        "the full workflows and two runs again, and none on main's head"
    );
}

// One millisecond more than the line in the last reading is over it: the commit fails, and main's head is run too.
#[tokio::test]
async fn a_third_reading_one_millisecond_over_the_line_fails_the_commit() {
    let (verdict, runs) = with_a_third_reading_of(201).await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(verdict.held, None, "{verdict:?}");
    assert_eq!(runs, 4, "the full workflows, two runs again, and main's head");
}

// A test of another unit has the name of the new one and is known: it is not judged though it is slow in the run again, the
// new one is told from it by its unit, and only the new one's reading is marked.
#[tokio::test]
async fn a_known_test_of_the_name_of_a_new_one_in_another_unit_is_not_what_the_new_one_is_judged_by() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, &[("known", SLOW, true, 10), ("fresh", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("known", SLOW, true, 900), ("fresh", SLOW, true, 100)]],
    );
    let (verdict, readings) = hub.judged_with(&head, &[("known", SLOW)]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(asked(&hub).len(), 2, "the full workflows and one run again");
    let on_commit = fast_on(&readings, &head);
    assert_eq!(on_commit.len(), 1, "{readings:?}");
    assert_eq!(of_test(on_commit[0], "known", SLOW), Some((true, false)));
    assert_eq!(of_test(on_commit[0], "fresh", SLOW), Some((true, false)));
}

// Where the known test of the same name is the slow one in every reading and the new one is not, the new one is not too
// slow either: the unit tells them apart in all three readings.
#[tokio::test]
async fn a_slow_known_test_of_the_name_of_a_new_one_does_not_make_the_new_one_too_slow() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, &[("known", SLOW, true, 900), ("fresh", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[
            &[("known", SLOW, true, 900), ("fresh", SLOW, true, 280)],
            &[("known", SLOW, true, 900), ("fresh", SLOW, true, 150)],
        ],
    );
    let (verdict, _) = hub.judged_with(&head, &[("known", SLOW)]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
}

/// The full workflows and two runs again of the new test of `carry`, slow in every reading, beside a known test of the same
/// name in the unit `other` that passes, or fails where `failed` says so for that run again; main's head has no test of
/// the name.
async fn with_the_other_unit_failing_in(failed: usize) -> (Verdict, String) {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("other", SLOW, true, 10), ("carry", SLOW, true, 300)]);
    let turn = |n: usize, millis| [("other", SLOW, n != failed, 10), ("carry", SLOW, true, millis)];
    fast_in_turn(&hub, &head, &[&turn(1, 280), &turn(2, 250)]);
    fast_in_turn(&hub, &main, &[&[("carry", "tools::tests::a", true, 10)]]);
    let (verdict, _) = hub.judged_with(&head, &[("other", SLOW)]).await;
    (verdict, main)
}

// A test of the same name in another unit that fails in a run again is a failed test, and the new one is still judged by
// its own unit's readings: it is too slow. Fails where the failure of the name is taken for the new test's, which then
// is not said too slow.
#[tokio::test]
async fn a_failure_of_another_units_test_of_the_name_does_not_stand_for_the_new_ones_reading() {
    for failed in [1, 2] {
        let (verdict, _) = with_the_other_unit_failing_in(failed).await;
        let said = verdict.failed.as_ref().expect("the commit fails");
        assert!(
            said.contains(&format!("The test `{SLOW}` is new to the project")),
            "the other unit failed in run again {failed}: {said}"
        );
        match &verdict.part {
            Some(Part::Named { tests, new_tests, .. }) => {
                assert_eq!(tests, &[SLOW.to_string()], "failed in run again {failed}");
                assert_eq!(new_tests.len(), 1, "failed in run again {failed}: {new_tests:?}");
            }
            part => panic!("failed in run again {failed}: {part:?}"),
        }
    }
}

// On main's head the new test is slow in all three readings and another unit's test of its name fails: the test is slow
// on main already, not red there. Fails where the other unit's failure is taken for the new test's, which holds the
// commit.
#[tokio::test]
async fn another_units_failure_on_mains_head_does_not_change_what_the_new_test_came_to_there() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(&hub, &head, &[&[("carry", SLOW, true, 280)]]);
    fast_in_turn(
        &hub,
        &main,
        &[&[("other", SLOW, false, 10), ("carry", SLOW, true, 260)]],
    );
    let (verdict, _) = hub.judged_with(&head, &[("other", SLOW)]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert!(
        (verdict.notes.iter()).any(|note| note.contains("they were slow") && note.contains(SLOW)),
        "{verdict:?}"
    );
}

// Two new tests are too slow in all three readings and one of them is also too slow on main's head: the commit fails by
// the other alone, which is slow only here, and the one slow on main already is said in a note and not as too slow;
// main's head is run once for both, and the one slow there is read twice more.
#[tokio::test]
async fn two_too_slow_tests_of_which_one_is_too_slow_on_main_too_fail_the_commit_by_the_other_alone() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let (a, b) = ("tools::tests::slow_a", "tools::tests::slow_b");
    let both: &[Case] = &[("carry", a, true, 300), ("carry", b, true, 300)];
    full(&hub, &head, both);
    fast_in_turn(&hub, &head, &[both, both]);
    fast_in_turn(&hub, &main, &[&[("carry", a, true, 400)]]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.as_ref().expect("the commit fails");
    assert!(
        failed.contains(&format!(
            "These took longer than the limit on the commit, and not on the head of main: `{b}`."
        )),
        "{failed}"
    );
    assert!(
        failed.contains(&format!("The test `{b}` is new to the project")) && !failed.contains(&format!("`{a}`")),
        "{failed}"
    );
    assert!(
        (verdict.notes.iter()).any(
            |note| note.contains(&format!("{main}, as well: they were slow")) && note.ends_with(&format!("`{a}`."))
        ),
        "{verdict:?}"
    );
    assert_eq!(
        verdict.part,
        Some(Part::Named {
            tests: Vec::new(),
            checks: Vec::new(),
            new_tests: vec![NewTest {
                unit: "carry".to_string(),
                name: b.to_string(),
                millis: vec![300, 300, 300],
                limit: 200,
            }],
        }),
        "what a search of a lot judges is the test slow only here"
    );
    assert_eq!(
        asked(&hub)
            .into_iter()
            .filter(|(_, commit, _)| *commit == main)
            .collect::<Vec<_>>(),
        [
            run_of("fast.yml", &main, &format!("{a}\n{b}\n")),
            run_of("fast.yml", &main, &format!("{a}\n")),
            run_of("fast.yml", &main, &format!("{a}\n")),
        ],
        "main's head is run once for both, and again twice for the one that was over the line there"
    );
}

// A test the results give no time for took no time anyone knows: it is not over the line, and is not run again.
#[tokio::test]
async fn a_new_test_the_results_give_no_time_for_is_not_judged() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let mut junit = junit_of("test.xml", &[("carry", "tools::tests::a", true, 10)]);
    junit[0].1 = format!(r#"<testsuites><testsuite name="carry"><testcase name="{SLOW}"/></testsuite></testsuites>"#)
        .into_bytes();
    hub.github().of_workflow(
        "ci.yml",
        &head,
        super::slow::jobs_of(&[("carry", SLOW, true, 0)]),
        Some(("test-results", junit)),
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(asked(&hub), [run_of("ci.yml", &head, "")]);
}

// A new test that failed in the full workflows after it took long is judged as a failed test is, not as a slow one: it is run
// again by its name once, and where it passes there, however long it took, the commit passes with the test said to be maybe
// flaky and nothing said of its time.
#[tokio::test]
async fn a_new_test_that_failed_and_took_long_is_judged_as_a_failed_test_only() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, &[("carry", SLOW, false, 900)]);
    fast_in_turn(&hub, &head, &[&[("carry", SLOW, true, 900)]]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(verdict.observations.len(), 1, "one maybe flaky test: {verdict:?}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("{SLOW}\n"))
        ],
        "one run again, and none for the time it took"
    );
}

/// The full workflows of a commit whose job `test` says the machine `m`, where `tools::tests::a`, a test the project's
/// merged checks have, took 500 ms and the new test `SLOW` took 300 ms; the merged checks of `m` have `a` at 100 ms, so
/// that the commit is past 1.7 times their median.
fn on_the_machine_m(hub: &Hub, commit: &str) {
    let xml = r#"<testsuites><properties><property name="machine" value="m"/></properties><testsuite name="carry"><testcase name="tools::tests::a" time="0.500"/><testcase name="tools::tests::slow_one" time="0.300"/></testsuite></testsuites>"#;
    let files = vec![("test.xml".to_string(), xml.as_bytes().to_vec())];
    let jobs = vec![passed("lint"), passed("test")];
    hub.github()
        .of_workflow("ci.yml", commit, jobs, Some(("test-results", files)));
}

// The tests main already has took longer together than the history of their machine says, and a test new to the project
// took longer than the line in all three readings, and on main's head as well: the commit fails by the history alone,
// since its own change is what slowed the first, and the other test is said in a note as slow on main already.
#[tokio::test]
async fn a_commit_slower_than_its_machines_history_with_a_new_test_too_slow_on_main_too_fails_by_the_history_alone() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    on_the_machine_m(&hub, &head);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 250)]],
    );
    fast_in_turn(&hub, &main, &[&[("carry", SLOW, true, 260)]]);
    let suites = driver::timed::suites(&super::ends::history_of_m(20), 19);
    let known = [("carry", "tools::tests::a")];
    let (verdict, _) = hub.judged_by_history(&head, &known, suites).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    // What the new test came to does not narrow what a search judges: the time against the history is the whole check's.
    assert_eq!(verdict.part, Some(Part::Whole), "{verdict:?}");
    let failed = verdict.failed.as_ref().expect("the commit fails");
    assert!(
        failed.contains("The tests that ran on the machine m took longer than that machine's own history says"),
        "{failed}"
    );
    assert!(!failed.contains(SLOW), "{failed}");
    assert!(
        (verdict.notes.iter())
            .any(|note| note.contains(&format!("{main}, as well: they were slow")) && note.contains(SLOW)),
        "{verdict:?}"
    );
}

// The same commit, whose new test took the line or less the first time it was run again: the new test is not too slow,
// and the commit fails by the history of its machine alone, though the new test was read again to see.
#[tokio::test]
async fn a_commit_slower_than_its_machines_history_whose_new_test_is_not_too_slow_fails_by_the_history_alone() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    on_the_machine_m(&hub, &head);
    fast_in_turn(&hub, &head, &[&[("carry", SLOW, true, 100)]]);
    let suites = driver::timed::suites(&super::ends::history_of_m(20), 19);
    let known = [("carry", "tools::tests::a")];
    let (verdict, _) = hub.judged_by_history(&head, &known, suites).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.expect("the commit fails");
    assert!(
        failed.contains("The tests that ran on the machine m took longer than that machine's own history says"),
        "{failed}"
    );
    assert!(!failed.contains("too slow") && !failed.contains(SLOW), "{failed}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("{SLOW}\n"))
        ],
        "the full workflows are run again for the time of their tests, and the new test is read again though the commit \
         fails already"
    );
}
