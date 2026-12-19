//! The check before a merge on the GitHub host where a test new to the project passed in the full workflows and took
//! longer than the limit the project declares for one test (`test_too_long`, 200 ms here): it is run again by the fast
//! workflow on the commit by its name, and once more where it took longer again; one that took longer in all three runs
//! fails the commit, unless it takes longer on the head of main as well, read there as on the commit, in three readings:
//! it was slow on main already, and it neither fails nor holds the commit. A test the project's merged checks have by
//! its unit and its name, one whose latest reading on the head of main was over the limit already, or one the full
//! workflows list as run in the whole check on main, is not judged. Each test here runs in well under a second alone, a
//! repository on disk and GitHub in memory, and is the only one that holds the verdict to the time a test took.

use std::collections::BTreeSet;

use super::red::runs;
use super::*;

/// A test of a run: its unit, its name, whether it passed and the milliseconds it took.
pub(super) type Case = (&'static str, &'static str, bool, u64);

/// The test the tests below are about, new to the project, in the unit `carry`.
pub(super) const SLOW: &str = "tools::tests::slow_one";

/// The JUnit of a run, in the file named, each test in a unit of its own.
pub(super) fn junit_of(file: &str, tests: &[Case]) -> Vec<(String, Vec<u8>)> {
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
pub(super) fn jobs_of(tests: &[Case]) -> Vec<Check> {
    let test = if tests.iter().all(|t| t.2) {
        passed("test")
    } else {
        check("test", Outcome::Failed("failure".into()))
    };
    vec![passed("lint"), test]
}

/// Where a test of the full workflows' file of the job `test` came to.
pub(super) fn full(hub: &Hub, commit: &str, tests: &[Case]) {
    hub.github().of_workflow(
        "ci.yml",
        commit,
        jobs_of(tests),
        Some(("test-results", junit_of("test.xml", tests))),
    );
}

/// What each run of the fast workflow on the commit, in the order they are asked for, comes to; the last for any more.
pub(super) fn fast_in_turn(hub: &Hub, commit: &str, turns: &[&[Case]]) {
    let turns = (turns.iter())
        .map(|tests| (jobs_of(tests), Some(("test-results", junit_of("junit.xml", tests)))))
        .collect();
    hub.github().of_workflow_in_turn("fast.yml", commit, turns);
}

impl Hub {
    /// A host whose project declares 200 milliseconds as the longest one test may take.
    pub(super) fn limited() -> Hub {
        Hub::new().with(|config| {
            let ci = config.ci.as_mut().expect("the project declares workflows");
            ci.test_too_long = Some("200ms".to_string());
        })
    }

    /// The verdict of the check on the commit, given the tests the project's merged checks have, and the readings of how
    /// long the runs took that the check said, in the order it said them.
    pub(super) async fn judged_with(&self, commit: &str, known: &[(&str, &str)]) -> (Verdict, Vec<work::Reading>) {
        self.judged_by_history(commit, known, driver::timed::Suites::default())
            .await
    }

    /// As [`Hub::judged_with`], with the merged checks of each machine that the tests' time is judged by.
    pub(super) async fn judged_by_history(
        &self,
        commit: &str,
        known: &[(&str, &str)],
        suites: driver::timed::Suites,
    ) -> (Verdict, Vec<work::Reading>) {
        self.judged_knowing(commit, known, suites, Vec::new()).await
    }

    /// As [`Hub::judged_by_history`], with what the records say of the readings on the heads of main.
    pub(super) async fn judged_knowing(
        &self,
        commit: &str,
        known: &[(&str, &str)],
        suites: driver::timed::Suites,
        on_main: Vec<driver::red_main::Known>,
    ) -> (Verdict, Vec<work::Reading>) {
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::RoundReply::new(WORK, RunId(1), to);
        let known: BTreeSet<(String, String)> = (known.iter())
            .map(|(unit, name)| (unit.to_string(), name.to_string()))
            .collect();
        let mut stop = Stop::never()
            .hosting(reply.hosting())
            .known_tests(Arc::new(known))
            .known_on_main(on_main)
            .suites(suites);
        let (place, main) = (self.place(), self.main_on_github());
        let verdict = (self.host)
            .verdict_at(&branch(&place), commit, &main, self.round(), &Mutex::new(()), &mut stop)
            .await
            .expect("the check judges")
            .expect("it was not told to stop");
        (verdict, super::ends::timed(&mut said))
    }
}

/// The runs GitHub was asked for, each as its workflow, the commit and the tests it names, without the checks.
pub(super) fn asked(hub: &Hub) -> Vec<(String, String, String)> {
    (runs(hub).into_iter())
        .map(|(workflow, commit, tests, _)| (workflow, commit, tests))
        .collect()
}

pub(super) fn run_of(workflow: &str, commit: &str, tests: &str) -> (String, String, String) {
    (workflow.to_string(), commit.to_string(), tests.to_string())
}

/// What a reading says of a test: whether it passed and took longer than the line as the check judged, none where the
/// reading has no such test.
pub(super) fn of_test(reading: &work::Reading, unit: &str, name: &str) -> Option<(bool, bool)> {
    (reading.tests.iter())
        .find(|t| t.unit == unit && t.name == name)
        .map(|t| (t.passed, t.over_line))
}

/// The readings of the fast workflow's runs on this commit, in the order they were said.
pub(super) fn fast_on<'a>(readings: &'a [work::Reading], commit: &str) -> Vec<&'a work::Reading> {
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

// A test the fast workflow ran beside the one named, which failed, is no part of the verdict: the test named and run
// again passes the commit as it does with nothing beside it, and nothing is held or failed by the other.
#[tokio::test]
async fn a_test_that_failed_beside_the_one_run_again_does_not_change_the_verdict() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(
        &hub,
        &head,
        &[("carry", SLOW, true, 300), ("carry", "tools::tests::a", true, 10)],
    );
    fast_in_turn(
        &hub,
        &head,
        &[&[
            ("carry", SLOW, true, 200),
            ("repo_rules", "silent::tests::beside", false, 1000),
        ]],
    );
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert!(verdict.observations.is_empty(), "{verdict:?}");
    assert_eq!(fast_on(&readings, &head).len(), 1, "{readings:?}");
}

/// Runs the check of a test new to the project that took this many milliseconds in the full workflows and 100 in the run
/// again, which passes the commit, and gives the runs GitHub was asked for.
async fn after_a_reading_of(millis: u64) -> usize {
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
    asked(&hub).len()
}

// A test that took the line in the full workflows is not over it: it is not run again.
#[tokio::test]
async fn a_time_of_the_line_is_not_over_it() {
    assert_eq!(after_a_reading_of(200).await, 1);
}

// A test that took one millisecond more than the line is over it: it is run again.
#[tokio::test]
async fn one_millisecond_more_than_the_line_is_over_it() {
    assert_eq!(after_a_reading_of(201).await, 2);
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
// first is not, and their readings are two, `again` 0 and 1. Only the second is marked over the line, as it completes the
// three readings over it; the first and the full workflows' reading are not marked, as nothing judged them.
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
    for (reading, marked) in fast_on(&readings, &head).into_iter().zip([false, true]) {
        assert_eq!(of_test(reading, "carry", SLOW), Some((true, marked)), "{reading:?}");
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

/// The check of a test that took longer than the line in all three readings on the commit, which passed on main's head in
/// each of these times in turn, the last for any more: the verdict, the readings and main's head.
async fn over_in_three_readings_and_on_main_in(on_main: &[u64]) -> (Verdict, Vec<work::Reading>, String) {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 250)]],
    );
    let turns: Vec<Vec<Case>> = on_main
        .iter()
        .map(|millis| vec![("carry", SLOW, true, *millis)])
        .collect();
    let turns: Vec<&[Case]> = turns.iter().map(Vec::as_slice).collect();
    fast_in_turn(&hub, &main, &turns);
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    (verdict, readings, main)
}

/// What the check says of the test `SLOW` that took longer than the line in the three readings on the commit and on main's
/// head `main` too.
fn slow_on_main_too(main: &str) -> String {
    format!(
        "These took longer than the limit on the commit, and on the head of main, {main}, as well: they were slow on main \
         already, so the change did not make them slow, and they neither fail nor hold the commit: `{SLOW}`."
    )
}

/// What of the test `SLOW` the readings on main's head `main` say, in the order they were made: whether it passed and
/// whether it is marked over the line.
fn on_main_head(readings: &[work::Reading], main: &str) -> Vec<Option<(bool, bool)>> {
    (fast_on(readings, main).into_iter())
        .map(|reading| of_test(reading, "carry", SLOW))
        .collect()
}

/// The runs GitHub was asked for on main's head `main`, as the tests they name.
fn asked_on(hub_asked: Vec<(String, String, String)>, main: &str) -> Vec<String> {
    (hub_asked.into_iter())
        .filter(|(_, commit, _)| commit == main)
        .map(|(_, _, tests)| tests)
        .collect()
}

// The test took longer than the line on main's head in three readings too, as a test a pull request merged outside the
// engine adds may, which no merged check has: it was slow on main already, so it neither fails nor holds the commit, and a
// note says so, not that it is too slow. It is read there as on the commit: the first reading, and again twice, each by its
// name alone, and the third, which completes the three readings over the line, is the one marked over the line, which the
// engine reads as red on main; the first two are not. Fails where main's head is read once, or a reading that completes
// no judgment is marked, or a test already slow on main's head holds or fails a work that did not make it slow.
#[tokio::test]
async fn a_new_test_over_the_line_on_mains_head_in_three_readings_neither_fails_nor_holds_the_commit() {
    let (verdict, readings, main) = over_in_three_readings_and_on_main_in(&[260]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert!(verdict.notes.contains(&slow_on_main_too(&main)), "{verdict:?}");
    assert!(
        !verdict.notes.iter().any(|note| note.contains("is new to the project")),
        "it is not said to be too slow: {verdict:?}"
    );
    assert_eq!(
        on_main_head(&readings, &main),
        [Some((true, false)), Some((true, false)), Some((true, true))],
        "three readings there, passed in each, and the third marked over the line"
    );
    let again: Vec<u32> = fast_on(&readings, &main).iter().map(|r| r.again).collect();
    assert_eq!(again, [0, 1, 2], "{readings:?}");
}

// The three readings on main's head are three runs of the test by its name alone: the first with whatever else is run
// there, the second and the third with the test that is still over the line, and nothing run on main's head is asked for
// beyond them.
#[tokio::test]
async fn mains_head_is_read_again_by_the_name_of_the_test_alone_while_it_is_over_the_line() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 250)]],
    );
    fast_in_turn(&hub, &main, &[&[("carry", SLOW, true, 260)]]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        asked_on(asked(&hub), &main),
        [format!("{SLOW}\n"), format!("{SLOW}\n"), format!("{SLOW}\n")]
    );
}

// The test took longer than the line the first time main's head ran it and within it the second: the change is what makes
// it slow there, as where the first reading was within it, and the commit fails. No reading is marked over the line, so
// main is not red by it, and a third reading is not made.
#[tokio::test]
async fn a_test_over_the_line_on_mains_head_once_and_within_it_the_second_time_fails_the_commit() {
    let (verdict, readings, main) = over_in_three_readings_and_on_main_in(&[260, 190]).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.as_ref().expect("the commit fails");
    assert!(
        !failed.contains("as well:") && failed.contains("and not on the head of main"),
        "{failed}"
    );
    assert!(
        !verdict.notes.iter().any(|note| note.contains("slow on main already")),
        "{verdict:?}"
    );
    assert_eq!(
        on_main_head(&readings, &main),
        [Some((true, false)), Some((true, false))],
        "two readings there, none marked over the line"
    );
}

// The test took longer than the line in two readings on main's head and the line or less in the third: the same, the
// commit fails and none of the three readings is marked.
#[tokio::test]
async fn a_test_over_the_line_on_mains_head_twice_and_within_it_the_third_time_fails_the_commit() {
    let (verdict, readings, main) = over_in_three_readings_and_on_main_in(&[260, 260, 200]).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(
        on_main_head(&readings, &main),
        [Some((true, false)), Some((true, false)), Some((true, false))],
        "three readings there, the line is not over it, and none is marked"
    );
}

// The test took longer than the line the first time on main's head and failed the second: it is red on main, which holds
// the commit, as where it failed in the first reading. Fails where only the first reading on main's head is read.
#[tokio::test]
async fn a_test_over_the_line_on_mains_head_once_and_failing_the_second_time_holds_the_commit() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 250)]],
    );
    fast_in_turn(
        &hub,
        &main,
        &[&[("carry", SLOW, true, 260)], &[("carry", SLOW, false, 50)]],
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    let held = verdict.held.as_ref().expect("the commit is held");
    assert!(
        held.starts_with(&format!(
            "These took longer than the limit on the commit, and failed on the head of main, {main}: `{SLOW}`."
        )),
        "{held}"
    );
}

/// The check of a test over the line in all three readings on the commit and over it in the first on main's head, where
/// the run of main's head that is its reading number `broken_at` (1 the second reading, 2 the third) judged nothing: its
/// test job was cancelled, though the results it uploaded read over the line. The verdict, the readings, main's head and
/// the runs asked for on it.
async fn judged_nothing_on_mains_head_at(broken_at: usize) -> (Verdict, Vec<work::Reading>, String, Vec<String>) {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 250)]],
    );
    let over: &[Case] = &[("carry", SLOW, true, 260)];
    let ran = || (jobs_of(over), Some(("test-results", junit_of("junit.xml", over))));
    let broken = || {
        let jobs = vec![passed("lint"), check("test", Outcome::Broken("cancelled".into()))];
        (jobs, Some(("test-results", junit_of("junit.xml", over))))
    };
    let turns = (0..3).map(|n| if n == broken_at { broken() } else { ran() }).collect();
    hub.github().of_workflow_in_turn("fast.yml", &main, turns);
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    let on_main = asked_on(asked(&hub), &main);
    (verdict, readings, main, on_main)
}

/// What the commit must come to where a run of main's head judged nothing: it fails and is never held, said as the run
/// found it and as too slow, the test is not said to be slow on main already, no more is run on main's head than up to
/// that run, and no reading there is marked over the line.
fn assert_failed_by_a_run_that_judged_nothing(
    (verdict, readings, main, on_main): (Verdict, Vec<work::Reading>, String, Vec<String>),
    runs: usize,
) {
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.as_ref().expect("the commit fails");
    assert!(
        failed.contains("ended without judging the code (cancelled)") && failed.contains("is new to the project"),
        "{failed}"
    );
    assert!(
        !verdict.notes.iter().any(|note| note.contains("slow on main already")),
        "{verdict:?}"
    );
    assert_eq!(
        on_main,
        vec![format!("{SLOW}\n"); runs],
        "main's head is not run after the run that judged nothing"
    );
    assert!(
        !on_main_head(&readings, &main).contains(&Some((true, true))),
        "no reading on main's head is marked over the line: {readings:?}"
    );
}

// The second reading on main's head judged nothing: the commit fails as the first reading there would have it fail, and
// the test is not taken for slow on main already. Fails where a reading that judged nothing counts as over the line,
// which says the test slow on main though only the first reading there was made.
#[tokio::test]
async fn a_second_reading_on_mains_head_that_judged_nothing_fails_the_commit_and_is_not_taken_for_slow_on_main() {
    assert_failed_by_a_run_that_judged_nothing(judged_nothing_on_mains_head_at(1).await, 2);
}

// The third reading on main's head judged nothing: the same, and the reading is not marked over the line though the
// results it uploaded read over it, which would make main red for its time on a reading that judged nothing. Fails where
// the reading is marked, or counts as over the line.
#[tokio::test]
async fn a_third_reading_on_mains_head_that_judged_nothing_fails_the_commit_and_is_not_marked_over_the_line() {
    assert_failed_by_a_run_that_judged_nothing(judged_nothing_on_mains_head_at(2).await, 3);
}

// Two new tests took longer than the line in the three readings on the commit and in the first on main's head. In the
// second reading there one takes the line or less and the other is over it again: the first is slow only here and fails
// the commit, the second was slow on main already, and the third reading names the second alone and marks it alone.
// Fails where the one within the line stays in the list of those over it, so that the third reading names it, or where the
// one still over it is dropped from the list.
#[tokio::test]
async fn two_tests_over_the_line_on_mains_head_once_and_apart_in_the_second_reading_are_read_apart_in_the_third() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    let (a, b) = ("tools::tests::slow_a", "tools::tests::slow_b");
    let both: &[Case] = &[("carry", a, true, 300), ("carry", b, true, 300)];
    full(&hub, &head, both);
    fast_in_turn(&hub, &head, &[both, both]);
    fast_in_turn(
        &hub,
        &main,
        &[
            &[("carry", a, true, 260), ("carry", b, true, 260)],
            &[("carry", a, true, 190), ("carry", b, true, 260)],
            &[("carry", b, true, 260)],
        ],
    );
    let (verdict, readings) = hub.judged_with(&head, &[]).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.as_ref().expect("the commit fails");
    assert!(
        failed.contains(&format!(
            "These took longer than the limit on the commit, and not on the head of main: `{a}`."
        )),
        "{failed}"
    );
    assert!(
        failed.contains(&format!("The test `{a}` is new to the project")) && !failed.contains(&format!("`{b}`")),
        "{failed}"
    );
    assert!(
        (verdict.notes.iter()).any(
            |note| note.contains(&format!("{main}, as well: they were slow")) && note.ends_with(&format!("`{b}`."))
        ),
        "{verdict:?}"
    );
    assert_eq!(
        asked_on(asked(&hub), &main),
        [format!("{a}\n{b}\n"), format!("{a}\n{b}\n"), format!("{b}\n")],
        "the second reading names both, the third the one still over the line"
    );
    let marked: Vec<Vec<(&str, bool)>> = fast_on(&readings, &main)
        .into_iter()
        .map(|reading| {
            [a, b]
                .iter()
                .filter_map(|name| of_test(reading, "carry", name).map(|(_, marked)| (*name, marked)))
                .collect()
        })
        .collect();
    assert_eq!(
        marked,
        [
            vec![(a, false), (b, false)],
            vec![(a, false), (b, false)],
            vec![(b, true)],
        ],
        "only the third reading is marked, and it is of the test still over the line alone"
    );
}

// The test took the line or less on main's head: the change is what makes it slow, and the commit fails; main's head is
// read once and no more.
#[tokio::test]
async fn a_new_test_over_the_line_that_takes_the_line_or_less_on_mains_head_fails_the_commit() {
    let (verdict, readings, main) = over_in_three_readings_and_on_main_in(&[200]).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.expect("the commit fails");
    assert!(
        !failed.contains("as well:") && failed.contains("and not on the head of main"),
        "{failed}"
    );
    assert_eq!(
        on_main_head(&readings, &main),
        [Some((true, false))],
        "one reading there, not over the line"
    );
}

// The test took longer than the line in the three readings on the commit and failed on main's head: it is red on main,
// which holds the commit, as a test that failed again and fails on main does, and the held words say how it came to it.
// Fails where a slow test that fails on main's head is said to be slow on main, or fails the commit.
#[tokio::test]
async fn a_new_test_over_the_line_that_fails_on_mains_head_holds_the_commit() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, true, 250)]],
    );
    fast_in_turn(&hub, &main, &[&[("carry", SLOW, false, 50)]]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    let held = verdict.held.as_ref().expect("the commit is held");
    assert!(
        held.starts_with(&format!(
            "These took longer than the limit on the commit, and failed on the head of main, {main}: `{SLOW}`."
        )),
        "{held}"
    );
    assert!(
        verdict.notes.iter().all(|note| !note.contains("slow on main already")),
        "{verdict:?}"
    );
}

/// What the records say of the readings on `head`: the latest reading there of `SLOW` passed, over the line where `over`,
/// as the check of an earlier work on that head read it.
fn read_on(head: &str, over: bool) -> driver::red_main::Known {
    let over_limit = match over {
        true => [("carry".to_string(), SLOW.to_string())].into(),
        false => Default::default(),
    };
    driver::red_main::Known {
        head: head.to_string(),
        tests: [(SLOW.to_string(), !over)].into(),
        over_limit,
        ..driver::red_main::Known::default()
    }
}

// A test merged outside the engine is on main's head, and the check of an earlier work found it over the line there; a
// check of another work, which the full workflows read over the line, finds that in the records the round was given: the
// test is slow on main already, so it is not run again and the commit passes with nothing but the full workflows. Fails
// where a test already slow on main's head, which no merged check has, holds another work's merge or is run again for it.
#[tokio::test]
async fn a_test_merged_outside_the_engine_and_already_slow_on_mains_head_does_not_hold_another_works_merge() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(
        &hub,
        &head,
        &[("carry", SLOW, true, 535), ("carry", "tools::tests::a", true, 10)],
    );
    let suites = driver::timed::Suites::default();
    let (verdict, _) = hub.judged_knowing(&head, &[], suites, vec![read_on(&main, true)]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(asked(&hub), [run_of("ci.yml", &head, "")], "nothing is run again");
}

// The same test read within the line on main's head is judged by the limit all the same: a work that makes it slow is to
// fail, so it is run again. Fails where a test main's head has within the limit is let through unjudged.
#[tokio::test]
async fn a_test_mains_head_ran_within_the_line_is_still_judged() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 535)]);
    fast_in_turn(&hub, &head, &[&[("carry", SLOW, true, 100)]]);
    let suites = driver::timed::Suites::default();
    let (verdict, _) = hub
        .judged_knowing(&head, &[], suites, vec![read_on(&main, false)])
        .await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("{SLOW}\n"))
        ],
        "the test is judged, and run again"
    );
}

/// Three tests of the full workflows that each took 900 ms: `known` in `carry`, the same name in another unit, and one of
/// another name.
const THREE: &[Case] = &[
    ("carry", "tools::tests::known", true, 900),
    ("carry", "tools::tests::renamed", true, 900),
    ("other", "tools::tests::known", true, 900),
];

// A test the project's merged checks have, by its unit and its name, is not judged however long it took, and is not run
// again; one with a name they have in another unit, and one with a name of its own, are new.
#[tokio::test]
async fn a_test_the_merged_checks_have_is_not_judged_and_a_renamed_one_and_one_in_another_unit_are_new() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, THREE);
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
}

// With every test of the full workflows known to the merged checks, the verdict needs nothing but the full workflows.
#[tokio::test]
async fn where_the_merged_checks_have_every_test_nothing_is_run_again() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, THREE);
    let known = [
        ("carry", "tools::tests::known"),
        ("carry", "tools::tests::renamed"),
        ("other", "tools::tests::known"),
    ];
    let (verdict, _) = hub.judged_with(&head, &known).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(asked(&hub), [run_of("ci.yml", &head, "")], "nothing is run again");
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

// A test the artifact lists as run in the whole check on main, by itself or as every test of its unit, is not judged: a change that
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

/// The check of a test new to the project that took 300 ms in the full workflows and fails when it is run again, and
/// passes or fails on main's head: the verdict and main's head. It is no flaky test, and three runs were asked for: the
/// full workflows, the run again and the run on main.
async fn failing_when_run_again_and_on_main(passes_on_main: bool) -> (Verdict, String) {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(&hub, &head, &[&[("carry", SLOW, false, 50)]]);
    fast_in_turn(&hub, &main, &[&[("carry", SLOW, passes_on_main, 50)]]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert!(verdict.observations.is_empty(), "it is no flaky test: {verdict:?}");
    assert_eq!(
        asked(&hub).len(),
        3,
        "the full workflows, the run again and the run on main"
    );
    (verdict, main)
}

// A new test that took longer than the line and then fails when it is run again is a test the check found failing: as one
// the full workflows failed, it is run on main's head, and the commit is held where it fails there too.
#[tokio::test]
async fn a_slow_new_test_that_fails_when_run_again_and_on_mains_head_holds_the_commit() {
    let (verdict, main) = failing_when_run_again_and_on_main(false).await;
    assert_eq!(verdict.failed, None, "{verdict:?}");
    let held = verdict.held.as_ref().expect("held");
    assert!(
        held.contains(&format!("also failed on the head of main, {main}: `{SLOW}`.")),
        "{verdict:?}"
    );
}

// The same test that passes on main's head fails the commit, as a test that failed again and passes there does.
#[tokio::test]
async fn a_slow_new_test_that_fails_when_run_again_and_passes_on_mains_head_fails_the_commit() {
    let (verdict, _) = failing_when_run_again_and_on_main(true).await;
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.expect("failed");
    assert!(
        failed.ends_with(&format!(
            "These failed again on the commit, but not on the head of main: `{SLOW}`."
        )),
        "{failed}"
    );
}

/// What the check says of the test `SLOW` that took 300 ms in the full workflows where the commit fails before it is run
/// again: it is new to the project, read once, and not judged.
fn not_judged_yet() -> String {
    format!(
        "The test `{SLOW}` is new to the project and took 0.3 seconds in the full workflows, over the 0.2 seconds one \
         test may take. That is one reading and is not judged: it is run again once nothing else fails the commit."
    )
}

// Where a job of the full workflows that is neither a test nor a check run by name is red, the commit fails with it and
// nothing is run again by name: the full workflows are run again once as the job is red with no failed test to explain
// it, and once on main's head, where the run judges nothing here, and the test that took long is listed with what it
// took and the line, said to be read once and not judged.
#[tokio::test]
async fn a_commit_the_full_workflows_failed_by_a_job_run_again_by_none_lists_each_slow_test_as_not_judged_yet() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let jobs = vec![check("docs", Outcome::Failed("failure".into())), passed("test")];
    hub.github().of_workflow(
        "ci.yml",
        &head,
        jobs,
        Some(("test-results", junit_of("test.xml", &[("carry", SLOW, true, 300)]))),
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert!(verdict.notes.contains(&not_judged_yet()), "{verdict:?}");
    let main = hub.main_on_github();
    let ran = [
        run_of("ci.yml", &head, ""),
        run_of("ci.yml", &head, ""),
        run_of("ci.yml", &main, ""),
    ];
    assert_eq!(
        asked(&hub),
        ran,
        "the full workflow run again once, then on main, and nothing by name"
    );
}

// A check and a test failed beside the slow test. The retry lacks the failed check, so it cannot judge the commit
// or the time of the slow test.
#[tokio::test]
async fn a_check_the_run_again_did_not_run_beside_a_failed_test_lists_each_slow_test_as_not_judged_yet() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let original: &[Case] = &[("carry", "tools::tests::b", false, 30), ("carry", SLOW, true, 300)];
    let failed = Outcome::Failed("failure".into());
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![check("lint", failed.clone()), check("test", failed)],
        Some(("test-results", junit_of("test.xml", original))),
    );
    let again: &[Case] = &[("carry", "tools::tests::b", true, 30), ("carry", SLOW, true, 280)];
    hub.github().of_workflow(
        "fast.yml",
        &head,
        vec![passed("test")],
        Some(("test-results", junit_of("junit.xml", again))),
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert!(verdict.notes.contains(&not_judged_yet()), "{verdict:?}");
    assert_eq!(asked(&hub).len(), 2, "the run again, and nothing on main");
}

// Where no test failed and only a test that took long is run again, the checks the fast workflow runs by name are not
// run beside it: the full workflows have passed them, and a lint that is red in the run again would fail the commit for
// nothing that has to do with the time.
#[tokio::test]
async fn a_slow_test_run_again_alone_is_run_with_no_check_and_a_red_lint_there_does_not_fail_the_commit() {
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
}

// Where a test failed too, the retry names both tests and leaves the passed check alone.
#[tokio::test]
async fn a_slow_test_run_again_beside_a_failed_test_leaves_the_passed_check_alone() {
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
        ["", ""],
        "the run again beside a failed test does not name the passed check"
    );
}

/// The result of a call of `run_tests` that names four tests of a run, whose project declares the line or none.
async fn said_of_four_tests(limit: bool) -> String {
    let tests: &[Case] = &[
        ("carry", "tools::tests::over", true, 300),
        ("carry", "tools::tests::at", true, 200),
        ("carry", "tools::tests::under", true, 120),
        ("carry", "tools::tests::failed_over", false, 900),
    ];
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
    said
}

// A result of `run_tests` says the line after the time of a test that passed and took longer than it, and says the time of
// every other test as it always has: the time as the results write it.
#[tokio::test]
async fn a_test_that_passed_over_the_line_is_said_with_it_in_a_result_of_run_tests_and_no_other_is() {
    let said = said_of_four_tests(true).await;
    assert!(
        said.contains("- tools::tests::over: passed in 0.300 s, over the 0.2 s one test may take"),
        "{said}"
    );
}

// Where the project declares no line, every test is said as it always has been.
#[tokio::test]
async fn a_result_of_run_tests_says_no_line_where_the_project_declares_none() {
    let said = said_of_four_tests(false).await;
    assert!(
        (said.contains("- tools::tests::over: passed in 0.300 s\n")
            || said.ends_with("- tools::tests::over: passed in 0.300 s"))
            && !said.contains("one test may take"),
        "{said}"
    );
}

// A new test that took longer than the line, then took longer than it when run again and failed the second time, is a
// test the check found failing: it is run on main's head as one the full workflows failed, and is no flaky one. It was read
// three times and failed once, so it is not too slow.
#[tokio::test]
async fn a_slow_new_test_that_fails_in_the_second_reading_is_judged_as_a_failed_test_is() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let main = hub.main_on_github();
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[&[("carry", SLOW, true, 280)], &[("carry", SLOW, false, 50)]],
    );
    fast_in_turn(&hub, &main, &[&[("carry", SLOW, true, 50)]]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert!(verdict.observations.is_empty(), "it is no flaky test: {verdict:?}");
    assert_eq!(verdict.held, None, "{verdict:?}");
    let failed = verdict.failed.expect("failed");
    assert!(
        failed.ends_with(&format!(
            "These failed again on the commit, but not on the head of main: `{SLOW}`."
        )),
        "{failed}"
    );
    assert!(
        !failed.contains("is new to the project and took"),
        "it was not too slow: {failed}"
    );
    assert_eq!(
        asked(&hub).len(),
        4,
        "the full workflows, both runs again and the run on main"
    );
}

/// The check of a test of the unit `other` that took 300 ms in the full workflows, whose run again gives these tests: the
/// verdict. A reading of it in its own unit is not among them, so that it is not judged.
async fn not_read_again_in_its_unit(again: &[Case]) -> Verdict {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, &[("other", SLOW, true, 300)]);
    fast_in_turn(&hub, &head, &[again]);
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!(asked(&hub).len(), 2, "the run again, and nothing on main");
    verdict
}

// A test the run again gave no passed reading of in its own unit, though a test of its name in another unit passed, is not
// judged: the commit fails, listing it as not judged, and the test of another unit is not taken for it.
#[tokio::test]
async fn a_test_the_run_again_read_in_another_unit_only_is_not_judged_and_fails_the_commit() {
    let verdict = not_read_again_in_its_unit(&[("carry", SLOW, true, 50)]).await;
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert!(
        verdict
            .notes
            .iter()
            .any(|note| note.contains(&format!("The test `{SLOW}` is new to the project and took 0.3 seconds"))),
        "{verdict:?}"
    );
}

// A test the run again did not run at all is not judged either.
#[tokio::test]
async fn a_test_the_run_again_did_not_run_is_not_judged_and_fails_the_commit() {
    let verdict = not_read_again_in_its_unit(&[("other", "tools::tests::a", true, 10)]).await;
    let failed = verdict.failed.as_ref().expect("the commit fails");
    assert!(failed.contains("not run: no test in the run has this name"), "{failed}");
    assert!(
        verdict
            .notes
            .iter()
            .any(|note| note.contains(&format!("The test `{SLOW}` is new to the project and took 0.3 seconds"))),
        "{verdict:?}"
    );
}

// Two tests took longer than the line, and the first took the line or less when run again: the second reading is of the
// one that is still over, and of it alone.
#[tokio::test]
async fn the_second_reading_is_of_the_tests_still_over_the_line_and_of_those_alone() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    let (a, b) = ("tools::tests::slow_a", "tools::tests::slow_b");
    full(&hub, &head, &[("carry", a, true, 300), ("carry", b, true, 300)]);
    fast_in_turn(
        &hub,
        &head,
        &[
            &[("carry", a, true, 100), ("carry", b, true, 280)],
            &[("carry", b, true, 100)],
        ],
    );
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("{a}\n{b}\n")),
            run_of("fast.yml", &head, &format!("{b}\n")),
        ]
    );
}

impl Hub {
    /// Has the limit the project declares for one test given up (`test_too_long` taken out) or changed to this, each time
    /// GitHub is asked for a run by hand: a refresh of the project's declaration while a request runs.
    pub(super) fn refresh_on_dispatch(&self, limit: Option<&'static str>) {
        let cell = self.host.given_cell();
        self.github().on_dispatch(move || {
            let mut given = (*cell.get()).clone();
            given.ci.as_mut().expect("the project declares workflows").test_too_long = limit.map(str::to_string);
            cell.set(given);
        });
    }
}

// A call of `run_tests` says the time of its tests as the declaration it began with gives the line, whatever a refresh of
// the declaration gives while its run is waited for: a test over the line it began with is still said over it. Fails where
// the line is read again after the run.
#[tokio::test]
async fn a_call_of_run_tests_judges_the_time_of_its_tests_by_the_declaration_it_began_with() {
    let tests: &[Case] = &[("carry", "tools::tests::over", true, 300)];
    let hub = Hub::limited();
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        jobs_of(tests),
        Some(("test-results", junit_of("junit.xml", tests))),
    );
    hub.refresh_on_dispatch(None);
    let said = hub
        .named_check(&fast::named(&["tools::tests::over"], &[]))
        .await
        .unwrap()
        .expect("nothing stopped it");
    assert!(
        said.contains("- tools::tests::over: passed in 0.300 s, over the 0.2 s one test may take"),
        "{said}"
    );
    assert_eq!(
        hub.host.given().ci.as_ref().expect("workflows").test_too_long,
        None,
        "the refresh was made"
    );
}

// The check before a merge judges the time of the tests new to the project by the line its declaration gave as it began,
// whatever a refresh gives while the full workflows run: a test over that line is run again, though the declaration now
// gives a longer one. Fails where the line is read again after the full workflows ran.
#[tokio::test]
async fn the_check_judges_the_time_of_new_tests_by_the_declaration_it_began_with() {
    let hub = Hub::limited();
    let head = hub.committed().await;
    full(&hub, &head, &[("carry", SLOW, true, 300)]);
    fast_in_turn(&hub, &head, &[&[("carry", SLOW, true, 100)]]);
    hub.refresh_on_dispatch(Some("1s"));
    let (verdict, _) = hub.judged_with(&head, &[]).await;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        asked(&hub),
        [
            run_of("ci.yml", &head, ""),
            run_of("fast.yml", &head, &format!("{SLOW}\n"))
        ],
        "the test over the line the check began with is run again"
    );
    let given = hub.host.given();
    let limit = given.ci.as_ref().expect("workflows").test_too_long.as_deref();
    assert_eq!(limit, Some("1s"), "the refresh was made");
}
