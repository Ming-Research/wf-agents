//! The fast requests of a project, said in an observation of that project where a request ran past the line of the
//! project's earlier requests, and in another where the project's fast jobs took more of a machine in an hour than the
//! line of its earlier hours draws; each unless what was said of the same matter still stands. The expectations come from the rule the decisions state, never from the code's own
//! output: a line stands past the largest value left once the top one in twenty is set aside (at least one), by as much
//! as that is past the median, `2 x largest - median`, and a history gives one only from 19 values met in 19 separate
//! hours. A request's run time is how long its jobs ran, each counted from when it was created, its wait for a runner
//! not counted; an hour is judged by the seconds the jobs of the requests that began in it took, how many they were and
//! their median run time. Twenty earlier hours of one request of 10 s each draw the line 10 s for the seconds and the
//! median run, and 1 for the number of requests.

use std::collections::{BTreeMap, BTreeSet};

use driver::requests::{
    Again, AskedFor, BusyHour, Due, Request, State, Why, cause, counted, due, hour_ended, hours, judge_arrival,
    judge_request, left_standing, request_ended, requests_of, say_hour, states, usual, usual_by_checks,
};
use store::{FastRequestKept, FastRequestSaid, ObservationChange, Observations, Storage};
use work::Ask;
use work::timed::{Job, Reading, Test, asked_tests};

use super::test_times::{ENGINE, reading, timed};
use super::*;

const MACHINE: &str = "14900k";

/// A minute, in milliseconds.
const MINUTE: u64 = 60_000;

/// An hour, in milliseconds.
const HOUR: u64 = 60 * MINUTE;

/// A job of this name, created at this time, that waited and ran this long, on the machine.
fn job(name: &str, created: u64, queued: u64, millis: u64) -> Job {
    Job {
        name: name.to_string(),
        millis: Some(millis),
        queued_millis: Some(queued),
        passed: Some(true),
        named_check: false,
        machine: Some(MACHINE.to_string()),
        runner: None,
        created_at: Some(created),
        failed_step: None,
        cut_off: false,
        stopped_step: None,
    }
}

/// A test the results name, with no time, as a project whose results give none reports it.
fn test(name: &str, millis: Option<u64>) -> Test {
    Test {
        test: work::timed::NamedTest::of("u", name),
        passed: true,
        millis,
        over_line: false,
        machine: None,
    }
}

/// A run of the fast workflow of one job that was created at this time, waited 1 s and ran this long, the results of which
/// name these tests, with no time.
fn fast(n: u64, created: u64, millis: u64, tests: &[&str]) -> Reading {
    Reading {
        jobs: vec![job("tests", created, 1_000, millis)],
        tests: tests.iter().map(|name| test(name, None)).collect(),
        ..reading(&format!("call/{n}"))
    }
}

/// A run of the fast workflow of six jobs that were created at this time, waited 1 s and ran this long each, as a request
/// that took six times what it ran does.
fn wide(n: u64, created: u64, millis: u64) -> Reading {
    Reading {
        jobs: (0..6)
            .map(|job_number| job(&format!("tests{job_number}"), created, 1_000, millis))
            .collect(),
        tests: vec![test("base", None)],
        ..reading(&format!("call/{n}"))
    }
}

/// The requests of runs like these, each of the work with this number.
fn requests(readings: &[Reading]) -> Vec<Request> {
    (readings.iter().enumerate())
        .map(|(n, reading)| {
            Request::of(WorkNumber(n as u64 + 1), reading, None).expect("the run has jobs with their times")
        })
        .collect()
}

/// Twenty hours, each with one request of 10 s that began 1 s into it.
fn twenty_hours() -> Vec<Reading> {
    (0..20)
        .map(|hour| fast(hour, hour * HOUR + 1_000, 10_000, &["base"]))
        .collect()
}

/// A run's request with the earlier hours it is judged by: the requests of the readings, as references.
fn refs(all: &[Request]) -> Vec<&Request> {
    all.iter().collect()
}

// A request is the jobs of a run: it runs as long as its jobs run, each counted from when it was created, so the wait for
// a runner is not in it. Of two jobs, `lint` created at 1,000 ms that waited 4,000 ms and ran 3,000 (1,000 to 4,000 once
// its wait is left out) and `tests` created at 1,500 that waited 500 and ran 20,000 (1,500 to 21,500): the two runs overlap
// from 1,500 to 4,000 and count once, so the request began at 1,000, ran 20,500 ms, its longest wait was 4,000 and its jobs
// took 23,000 together, the longest first. The tests it names are those its call asked for, each once in order, and where
// none are given the ones its results name. A job that gave no wait is left out, and a run none of whose jobs gave one is
// no request. Fails where the wait is in the run time, where the run is from the first start to the last end (20,000 here),
// where a job is left out that gave all it should, or where the names are not those asked for.
#[test]
fn a_request_runs_as_long_as_its_jobs_run_each_from_when_it_was_created() {
    let mut lint = job("lint", 1_000, 4_000, 3_000);
    lint.machine = None;
    let mut run = fast(1, 0, 0, &["b", "a"]);
    run.jobs = vec![lint, job("tests", 1_500, 500, 20_000)];
    let request = Request::of(WorkNumber(3), &run, None).expect("a request");
    assert_eq!(request.work, WorkNumber(3));
    assert_eq!(request.asking, "call/1");
    assert_eq!(request.created, 1_000);
    assert_eq!(request.queued, 4_000);
    assert_eq!(request.ran, Some(20_500));
    assert_eq!(request.took, 23_000);
    assert_eq!(
        request.jobs,
        [("tests".to_string(), 20_000), ("lint".to_string(), 3_000)]
    );
    assert_eq!(
        request.machine.as_deref(),
        Some(MACHINE),
        "the first job that names a machine names it"
    );
    assert_eq!(request.names, ["a", "b"], "the results' names, once and in order");
    let asked = vec!["z".to_string(), "y".to_string(), "z".to_string()];
    let asked = AskedFor {
        tests: asked,
        checks: Default::default(),
    };
    let request = Request::of(WorkNumber(3), &run, Some(asked)).expect("a request");
    assert_eq!(
        request.names,
        ["y", "z"],
        "the tests the call asked for, once and in order"
    );
    run.jobs[1].queued_millis = None;
    run.jobs[0].created_at = None;
    assert_eq!(Request::of(WorkNumber(3), &run, None), None);
}

// A job that waited for a runner after another job ended, as `results` does after `tests`, is counted from when it was
// created, so its wait is not in the run. `tests` created at 0 that waited 2,000 and ran 197,000, then `results` created at
// 199,000, when `tests` ended, that waited 346,000 and ran 6,000: the request ran 197,000 + 6,000 = 203,000 ms, and its
// longest wait was 346,000. Fails where the run is from the first start to the last end (549,000 here), which counts the
// wait of `results`.
#[test]
fn a_job_that_waited_for_a_runner_after_another_ended_adds_only_its_own_run() {
    let mut run = fast(1, 0, 0, &[]);
    run.jobs = vec![job("tests", 0, 2_000, 197_000), job("results", 199_000, 346_000, 6_000)];
    let request = Request::of(WorkNumber(1), &run, None).expect("a request");
    assert_eq!(request.ran, Some(203_000));
    assert_eq!(request.queued, 346_000);
    assert_eq!(request.took, 203_000);
}

// Two jobs that ran at once are counted once: `lint` and `tests`, both created at 0 with no wait, ran 100,000 each. The
// request ran 100,000 ms, not their sum of 200,000, though it took 200,000 together. Fails where the runs of jobs are
// added together.
#[test]
fn jobs_that_ran_at_once_are_counted_once() {
    let mut run = fast(1, 0, 0, &[]);
    run.jobs = vec![job("lint", 0, 0, 100_000), job("tests", 0, 0, 100_000)];
    let request = Request::of(WorkNumber(1), &run, None).expect("a request");
    assert_eq!(request.ran, Some(100_000));
    assert_eq!(request.took, 200_000);
}

// A wait for a runner does not shorten a longer job that ran beside the waiting one: `tests` created at 0 that ran 500,000,
// and `lint` created at 0 that waited 400,000 and ran 10,000. The request ran 500,000 ms, the run of `tests`. Fails where
// the run is the span from the first start to the last end less the longest wait (100,000 here), which hides how long
// `tests` ran.
#[test]
fn a_wait_for_a_runner_does_not_shorten_a_longer_job_that_ran_beside_it() {
    let mut run = fast(1, 0, 0, &[]);
    run.jobs = vec![job("tests", 0, 0, 500_000), job("lint", 0, 400_000, 10_000)];
    let request = Request::of(WorkNumber(1), &run, None).expect("a request");
    assert_eq!(request.ran, Some(500_000));
    assert_eq!(request.queued, 400_000);
}

// Six jobs of a minute each, all created at 0, on two runners: they waited 0, 0, 1, 1, 2 and 2 minutes for a runner. The
// request ran 60,000 ms, as long as one of them ran, not the 180,000 ms from the first start to the last end. Fails where
// the wait of the later jobs is in the run.
#[test]
fn six_jobs_created_at_once_run_as_long_as_one_of_them() {
    let mut run = fast(1, 0, 0, &[]);
    run.jobs = (0..6u64)
        .map(|n| job(&format!("job{n}"), 0, (n / 2) * 60_000, 60_000))
        .collect();
    let request = Request::of(WorkNumber(1), &run, None).expect("a request");
    assert_eq!(request.ran, Some(60_000));
    assert_eq!(request.queued, 120_000);
    assert_eq!(request.took, 360_000);
}

// A run with a job cut off before it judged the code: how long it ran is not known, so it gives the history of run
// times nothing and is past no line, while every second its jobs ran still counts in the hour's seconds, also where it
// is the hour's only request, whose median run is then not known. Fails where the cut-off run's time is taken for a
// request's, or its seconds are left out.
#[test]
fn a_run_with_a_job_cut_off_has_no_run_time_and_its_seconds_count() {
    let mut cut = fast(20, 20 * HOUR + 1_000, 900_000, &["heavy"]);
    cut.jobs[0].cut_off = true;
    cut.jobs[0].passed = None;
    let request = Request::of(WorkNumber(21), &cut, None).expect("a request");
    assert_eq!((request.ran, request.took), (None, 900_000));
    let mut readings = twenty_hours();
    readings.push(cut);
    let all = requests(&readings);
    let by_hour = hours(&refs(&all));
    let said = states(&by_hour, 20).expect("the hour has a request");
    assert_eq!(
        (said.hour.took, said.hour.requests, said.hour.median),
        (900_000, 1, None)
    );
    assert_eq!(said.took, State::Past(10_000.0));
    assert_eq!(said.median, State::Young);
    let history = refs(&all);
    assert_eq!(usual(history.iter().copied()).median, Some(10_000.0));
    assert_eq!(judge_request(history[20], &history[..20]), None);
}

// An hour whose only request was cut off took 900 s of the machine, past the line of 10 s, with 1 request, not past the
// line of 1, and no median run: what is said of it says the median is not judged, and in the words of a flow kept before
// that sentence says only that a number is not known. Fails where the hour is said by the sentence of an hour whose
// number and median are both within their lines.
#[test]
fn an_hour_with_no_known_run_time_is_not_said_to_be_within_the_line_of_its_median() {
    let mut cut = fast(20, 20 * HOUR + 1_000, 900_000, &["heavy"]);
    cut.jobs[0].cut_off = true;
    cut.jobs[0].passed = None;
    let mut readings = twenty_hours();
    readings.push(cut);
    let all = requests(&readings);
    let states = states(&hours(&refs(&all)), 20).expect("the hour has a request");
    let mut words = flow::agents::ObservedWords {
        requests_hour: "{kind}".to_string(),
        requests_kind_neither: "both within".to_string(),
        requests_kind_unjudged: "{requests} within, {median} not judged".to_string(),
        unknown_number: "not known".to_string(),
        ..Default::default()
    };
    let said = |words: &flow::agents::ObservedWords| {
        let busy = BusyHour {
            project: "p",
            machine: MACHINE,
            now: Time(20 * HOUR + 30 * MINUTE),
            states: &states,
            jobs: &[],
            works: 1,
            again: None,
        };
        let text = say_hour(words, &busy).1;
        text.lines().next().unwrap_or_default().to_string()
    };
    assert_eq!(said(&words), "1 within, not known not judged");
    words.requests_kind_unjudged = String::new();
    assert_eq!(said(&words), "not known");
    // What a queue's observation says of the same hour.
    words.queue_cause = "{figures}".to_string();
    words.queue_cause_fast = "{median}, {median_state}".to_string();
    words.queue_state_young = "history too short".to_string();
    let fast = [("p".to_string(), refs(&all))];
    let now = Time(20 * HOUR + 30 * MINUTE);
    let cause = cause(&words, now, &fast, &BTreeMap::new(), &BTreeMap::new());
    assert_eq!(cause, "not known, not known");
}

// The tests a call asked for are the strings of the `tests` of its request, each as it is run, trimmed and no blank one;
// a request that is no such object names none. Fails where `checks` or another key is read as a test, a name is taken as
// written, or a request that cannot be read names a test.
#[test]
fn the_tests_a_request_of_run_tests_asks_for_are_those_of_its_tests() {
    assert_eq!(
        asked_tests(r#"{"tests":["a","b::c"],"checks":["lint"],"commit":"abc"}"#),
        ["a", "b::c"]
    );
    assert_eq!(asked_tests(r#"{"tests":[" a ",""]}"#), ["a"]);
    assert_eq!(asked_tests("{}"), Vec::<String>::new());
    assert_eq!(asked_tests(r#"{"checks":["lint"]}"#), Vec::<String>::new());
    assert_eq!(asked_tests("not a request"), Vec::<String>::new());
}

// Twenty earlier hours of one request each of 10 s draw the line 10 s for the seconds the jobs took and for the median
// run, and 1 for the number of requests (the median 10 s, the top one set aside, the largest left 10 s, and
// 2 x 10 - 10). An hour of five requests, three that ran 20 s and two that ran 10 s, took 80 s, which is past 10 s, had 5
// requests, past 1, and a median run of 20 s, past 10 s. Fails where the seconds or the numbers are judged by another
// line, where an hour is said of a project that began no request in it, or where eighteen earlier hours judge.
#[test]
fn an_hour_is_judged_by_the_seconds_the_number_and_the_median_run_of_the_earlier_hours() {
    let mut readings = twenty_hours();
    for n in 0..5 {
        let ran = if n < 3 { 20_000 } else { 10_000 };
        readings.push(fast(20 + n, 20 * HOUR + n * MINUTE, ran, &["heavy"]));
    }
    let all = requests(&readings);
    let by_hour = hours(&refs(&all));
    let said = states(&by_hour, 20).expect("the hour has requests");
    assert_eq!(said.hour.requests, 5);
    assert_eq!(said.hour.took, 80_000);
    assert_eq!(said.hour.median, Some(20_000.0));
    assert_eq!(said.took, State::Past(10_000.0));
    assert_eq!(said.requests, State::Past(1.0));
    assert_eq!(said.median, State::Past(10_000.0));
    assert!(said.past());
    assert_eq!(states(&by_hour, 21), None, "the project began no request in hour 21");
    // Eighteen earlier hours are too few to draw a line from.
    let few = requests(&readings[2..]);
    let said = states(&hours(&refs(&few)), 20).expect("the hour has requests");
    assert_eq!(
        (said.took, said.requests, said.median),
        (State::Young, State::Young, State::Young)
    );
    assert!(!said.past());
}

// One request of 60 s in the hour is more seconds than the line of 10 s, though the project began no more requests than
// the hours before (1, not past the line of 1): the run was heavier. Fails where a longer run alone is not told apart from
// more requests.
#[test]
fn an_hour_of_one_long_request_is_heavier_and_not_more() {
    let mut readings = twenty_hours();
    readings.push(fast(20, 20 * HOUR, 60_000, &["heavy"]));
    let all = requests(&readings);
    let said = states(&hours(&refs(&all)), 20).expect("the hour has a request");
    assert_eq!(said.took, State::Past(10_000.0));
    assert_eq!(said.requests, State::Within);
    assert_eq!(said.median, State::Past(10_000.0));
}

// A request is past the line of the project's earlier requests where it ran longer than that line: twenty requests of 10 s,
// each in an hour of its own, draw 10 s. A request of 40 s is past it, one of 10 s is not, and with eighteen earlier
// requests none is judged. Fails where the line is drawn from fewer than 19 separate hours or the request is judged by
// its wait.
#[test]
fn a_request_is_past_the_line_of_the_projects_earlier_requests_by_its_run_time() {
    let earlier = requests(&twenty_hours());
    let long = requests(&[fast(30, 25 * HOUR, 40_000, &["x"])]).remove(0);
    let usual_run = requests(&[fast(31, 26 * HOUR, 10_000, &["x"])]).remove(0);
    assert_eq!(judge_request(&long, &refs(&earlier)), Some(10_000.0));
    assert_eq!(judge_request(&usual_run, &refs(&earlier)), None);
    assert_eq!(judge_request(&long, &refs(&earlier[2..])), None);
    let mut slow_wait = fast(32, 27 * HOUR, 10_000, &["x"]);
    slow_wait.jobs[0].queued_millis = Some(600_000);
    let waited = requests(&[slow_wait]).remove(0);
    assert_eq!(waited.queued, 600_000);
    assert_eq!(
        judge_request(&waited, &refs(&earlier)),
        None,
        "a long wait is not a long run"
    );
}

// What the project's requests usually take: the line and the median of their run times, and for each test asked for how
// many requests asked for it and their median run. Twenty requests of 10 s that ask for `base` draw the line 10 s; a
// request of 50 s that asks for `big` and `base` is one more request for each. Fails where a name is counted once for each
// request that does not ask for it.
#[test]
fn what_the_requests_usually_take_is_their_line_and_median_and_what_the_tests_asked_for_took() {
    let mut readings = twenty_hours();
    readings.push(fast(20, 20 * HOUR, 50_000, &["big", "base"]));
    let usual = usual(requests(&readings).iter());
    assert_eq!(usual.median, Some(10_000.0));
    assert_eq!(usual.names["base"], (21, 10_000.0));
    assert_eq!(usual.names["big"], (1, 50_000.0));
    assert_eq!(usual.line, Some(10_000.0));
    assert_eq!(
        driver::requests::usual(requests(&readings[..18]).iter()).line,
        None,
        "eighteen requests draw none"
    );
}

/// What the engine said, as `wait` lists it: the texts, in the order they were added.
fn said(h: &H) -> Vec<(String, String)> {
    (h.reader
        .engine_observations()
        .expect("the observations are read")
        .into_iter())
    .map(|o| (o.title.unwrap_or_default(), o.text))
    .collect()
}

/// The observation of this number is handled: the architect deleted it.
fn handle(h: &mut H, number: u64) {
    let at = h.now();
    let observations = Observations::open(&h.db.path).expect("the observations open");
    let made = observations
        .change("The architect handled it.", &[(number, ObservationChange::Deleted)], at)
        .expect("the store answers")
        .expect("the change is made");
    assert_eq!(made, vec![true]);
}

/// Sets up what a test starts from without the harness's checks of the driver against its store after every step, which
/// cost most of a test's time: the steps the tests are of are checked.
fn unchecked(h: &mut H, set_up: impl FnOnce(&mut H)) {
    h.checking = false;
    set_up(h);
    h.checking = true;
}

/// A work of the flow that reads times, let on, which the twenty earlier hours were read for.
fn after_twenty_hours() -> (H, WorkNumber) {
    let mut h = H::with(vec![timed()]);
    let (_, a) = h.add_let_on(new_item("A", &[], "timed"));
    unchecked(&mut h, |h| {
        for reading in twenty_hours() {
            h.on(a, Event::Timed { reading });
        }
    });
    (h, a)
}

/// A run of the fast workflow of jobs of these names, all created at this time, that waited 1 s and ran this long each.
fn jobs(n: u64, created: u64, millis: u64, names: &[&str]) -> Reading {
    Reading {
        jobs: (names.iter()).map(|name| job(name, created, 1_000, millis)).collect(),
        tests: vec![test("base", None)],
        ..reading(&format!("call/{n}"))
    }
}

/// The reading comes of the work, and the engine says of it what it says `30 min` into this hour: how many observations.
fn comes(h: &mut H, work: WorkNumber, hour: u64, reading: Reading) -> usize {
    h.on(work, Event::Timed { reading });
    h.dm()
        .note_fast_load(Time(hour * HOUR + 30 * MINUTE), ENGINE, work)
        .expect("the store answers")
}

/// A request of one job `tests` in this hour that ran this long.
fn comes_of(h: &mut H, work: WorkNumber, hour: u64, millis: u64) -> usize {
    comes(h, work, hour, fast(100 + hour, hour * HOUR + 1_000, millis, &["x"]))
}

/// Every observation the engine has standing is handled.
fn handle_all(h: &mut H) {
    let numbers: Vec<u64> = (h.reader.engine_observations().expect("read").iter())
        .map(|observation| observation.number)
        .collect();
    for number in numbers {
        handle(h, number);
    }
}

// A request of 40 s after twenty hours of one request of 10 s is past the line of 10 s, and its hour took 40 s, past the
// line of 10 s: one observation of each, and the first report names no earlier one. Once they are handled, the same
// again adds nothing: the bound is what was left standing and as much as the line was past the median, 40 s + 10 s - 10 s.
// 41 s is past it and adds both, each naming the earlier observation, the 40 s it left standing and the bound. Fails
// where a handled report is said again by the same value, or a further one does not say what it follows.
#[test]
fn what_was_said_of_fast_requests_is_said_again_only_past_its_bound_and_names_the_earlier_report() {
    let (mut h, a) = after_twenty_hours();
    assert_eq!(comes_of(&mut h, a, 20, 40_000), 2);
    let first = h.reader.engine_observations().expect("read");
    for observation in &first {
        assert!(
            !observation.text.contains("reported this before"),
            "{}",
            observation.text
        );
    }
    handle_all(&mut h);
    assert_eq!(comes_of(&mut h, a, 21, 40_000), 0);
    assert_eq!(comes_of(&mut h, a, 22, 41_000), 2);
    let again = said(&h);
    for ((_, text), earlier) in again.iter().zip(&first) {
        for part in [
            format!("O{} reported this before and left 40 s standing", earlier.number),
            "it is past 40 s".to_string(),
        ] {
            assert!(text.contains(&part), "{part} is not in {text}");
        }
    }
}

// Another longest job is another matter: after the reports of `tests`, a request and an hour of 30 s whose job is `proof`,
// under their bound of 40 s, are said. Fails where the job is no part of what was said.
#[test]
fn another_job_is_said_though_under_the_bound_of_what_was_said() {
    let (mut h, a) = after_twenty_hours();
    assert_eq!(comes_of(&mut h, a, 20, 40_000), 2);
    assert_eq!(
        comes(&mut h, a, 21, jobs(121, 21 * HOUR + 1_000, 30_000, &["proof"])),
        2
    );
}

/// How many observations a request of this long adds in hour 21, after a report of 60 s in hour 20 made against eighteen
/// hours of one request of 10 s and two of 30 s: a line of 50 s over a median of 10 s.
fn after_uneven_hours(millis: u64) -> usize {
    let mut h = H::with(vec![timed()]);
    let (_, a) = h.add_let_on(new_item("A", &[], "timed"));
    unchecked(&mut h, |h| {
        for hour in 0..20u64 {
            let ran = if hour == 5 || hour == 12 { 30_000 } else { 10_000 };
            let reading = fast(hour, hour * HOUR + 1_000, ran, &["base"]);
            h.on(a, Event::Timed { reading });
        }
    });
    assert_eq!(comes_of(&mut h, a, 20, 60_000), 2);
    handle_all(&mut h);
    comes_of(&mut h, a, 21, millis)
}

// The bound is what was left standing and as much as the line was past the median, 60 s + 50 s - 10 s, for a request
// and for an hour: 100 s is within it, though past what was said and past the line, and 101 s is past it. Fails where the
// bound is the value said alone, the difference is taken the other way, or the line is kept for the median.
#[test]
fn a_further_report_waits_for_as_much_again_as_the_line_was_past_the_median() {
    assert_eq!(after_uneven_hours(100_000), 0);
    assert_eq!(after_uneven_hours(101_000), 2);
}

/// How many observations a request of 30 s adds, after a report of 40 s in hour 20 and this many hours of one request of
/// 10 s each.
fn after_quiet_hours(quiet: u64) -> usize {
    let (mut h, a) = after_twenty_hours();
    assert_eq!(comes_of(&mut h, a, 20, 40_000), 2);
    // The quiet hours are history: what they read is recorded, and nothing is judged until the request after them.
    unchecked(&mut h, |h| {
        for hour in 21..21 + quiet {
            let reading = fast(100 + hour, hour * HOUR + 1_000, 10_000, &["x"]);
            h.on(a, Event::Timed { reading });
        }
    });
    comes_of(&mut h, a, 21 + quiet, 30_000)
}

// A report ends after 19 hours with a request, in a row, none past the line it was judged by: 30 s, under the bound of
// 40 s, is not said after 18 such hours. Fails where the report ends earlier.
#[test]
fn a_report_of_fast_requests_stands_after_18_hours_without_a_value_past_its_line() {
    assert_eq!(after_quiet_hours(18), 0);
}

// The same after 19 such hours is said. Fails where the report ends later or never.
#[test]
fn a_report_of_fast_requests_ends_after_19_hours_without_a_value_past_its_line() {
    assert_eq!(after_quiet_hours(19), 2);
}

/// A kept report of 40 s in hour 20, judged by a line of 10 s and a median of 10 s.
fn said_in_hour_20() -> FastRequestSaid {
    FastRequestSaid {
        observation: 7,
        at: Time(20 * HOUR + 30 * MINUTE),
        kept: FastRequestKept {
            millis: 40_000,
            line: 10_000,
            usual: 10_000,
            more: false,
            heavier: false,
        },
    }
}

// Only the hours that had a request of the matter count: 19 of them, though every other hour is empty, end a report; one
// past the kept line among them starts the count again, unless its job is another; and requests that named other checks
// end nothing. Fails where the hours of the clock are counted, a value past the line is counted as quiet, or another
// job's value or other checks' requests are counted.
#[test]
fn the_end_of_a_report_counts_the_hours_of_its_population_in_a_row() {
    let said = said_in_hour_20();
    let none = BTreeSet::new();
    let every_other = |past_at: Option<u64>| {
        let readings: Vec<Reading> = (0..40)
            .map(|n| {
                let ran = if past_at == Some(n) { 15_000 } else { 10_000 };
                fast(n, (21 + 2 * n) * HOUR, ran, &["x"])
            })
            .collect();
        requests(&readings)
    };
    let all = every_other(None);
    // The 19th hour with a request is hour 57.
    assert!(!request_ended(&said, &refs(&all), &none, "tests", 57));
    assert!(request_ended(&said, &refs(&all), &none, "tests", 58));
    assert!(!hour_ended(&said, &refs(&all), "tests", 57));
    assert!(hour_ended(&said, &refs(&all), "tests", 58));
    // The eleventh of them, in hour 41, was past the line: the 19 after it end at hour 79.
    let past = every_other(Some(10));
    assert!(!request_ended(&said, &refs(&past), &none, "tests", 79));
    assert!(request_ended(&said, &refs(&past), &none, "tests", 80));
    assert!(!hour_ended(&said, &refs(&past), "tests", 79));
    assert!(hour_ended(&said, &refs(&past), "tests", 80));
    // The same value of another job is nothing of this matter.
    let mut other: Vec<Reading> = (0..40).map(|n| fast(n, (21 + 2 * n) * HOUR, 10_000, &["x"])).collect();
    other[10] = jobs(10, 41 * HOUR, 15_000, &["proof"]);
    let other = requests(&other);
    assert!(request_ended(&said, &refs(&other), &none, "tests", 58));
    assert!(hour_ended(&said, &refs(&other), "tests", 58));
    let lint: BTreeSet<String> = ["lint".to_string()].into();
    assert!(!request_ended(&said, &refs(&all), &lint, "tests", 100));
}

// What stands covers a value up to its bound, 40 s + 10 s - 10 s, and each line of the hour it said was passed. A line
// newly passed is said under the bound, and what it leaves standing keeps the larger value and every line, so two reasons
// do not take turns in being new. Nothing stands where nothing was said or it has ended. Fails where a lower value said
// for a line lowers the bound, or a line already said is said again.
#[test]
fn what_stands_covers_its_bound_and_the_lines_it_said() {
    let said = said_in_hour_20();
    let now = |millis, more, heavier| FastRequestKept {
        millis,
        more,
        heavier,
        ..said.kept
    };
    assert_eq!(due(None, &now(1, false, false), false), Due::First);
    assert_eq!(due(Some(&said), &now(1, false, false), true), Due::First);
    assert_eq!(due(Some(&said), &now(40_000, false, false), false), Due::Stands);
    let further = |why| {
        Due::Further(Again {
            observation: 7,
            level: 40_000,
            why,
        })
    };
    assert_eq!(
        due(Some(&said), &now(40_001, false, false), false),
        further(vec![Why::Past(40_000)])
    );
    let heavier = due(Some(&said), &now(20_000, false, true), false);
    assert_eq!(heavier, further(vec![Why::Heavier]));
    let kept = left_standing(Some(&said), &heavier, now(20_000, false, true));
    assert_eq!(kept, now(40_000, false, true));
    let later = FastRequestSaid { kept, ..said };
    assert_eq!(due(Some(&later), &now(20_000, false, true), false), Due::Stands);
    let more = due(Some(&later), &now(20_000, true, false), false);
    assert_eq!(more, further(vec![Why::More]));
    assert_eq!(
        left_standing(Some(&later), &more, now(20_000, true, false)),
        now(40_000, true, true)
    );
}

// Twenty hours of one request of 10 s, then an hour whose one request ran 10 s in two jobs: 20 s of the machine, past the
// line of 10 s, with neither the number of requests nor their median past its line. It is said once, under a title that
// says it took much of the machine. The same again adds nothing; two requests of 8 s, 16 s under the bound of 20 s, are
// past the line of 1 request and are said. Fails where such an hour is called slow, or a line newly passed is not said.
#[test]
fn an_hour_of_many_requests_of_the_usual_weight_is_said_to_take_much_of_the_machine() {
    let (mut h, a) = after_twenty_hours();
    assert_eq!(
        comes(&mut h, a, 20, jobs(120, 20 * HOUR, 10_000, &["tests", "tests (2)"])),
        1
    );
    let (title, text) = said(&h)[0].clone();
    assert!(title.contains("took much of the machine"), "{title}");
    assert!(!title.contains("slow") && !title.contains("ran long"), "{title}");
    assert!(text.contains("neither"), "{text}");
    handle_all(&mut h);
    assert_eq!(
        comes(&mut h, a, 21, jobs(121, 21 * HOUR, 10_000, &["tests", "tests (2)"])),
        0
    );
    assert_eq!(comes(&mut h, a, 22, fast(122, 22 * HOUR, 8_000, &["x"])), 0);
    assert_eq!(comes(&mut h, a, 22, fast(123, 22 * HOUR + MINUTE, 8_000, &["x"])), 1);
    let text = said(&h)[0].1.clone();
    for part in [
        "the number of requests is now past its line",
        "there were more requests, 2, past the line of 1 that the numbers of its earlier hours draw.",
    ] {
        assert!(text.contains(part), "{part} is not in {text}");
    }
}

// After such an hour, one of a single request of 15 s, under the hour's bound of 20 s, has a median past its line: the
// hour is said again for that, beside the request itself. Fails where the median newly past is covered by the report.
#[test]
fn a_median_newly_past_its_line_is_said_under_the_bound() {
    let (mut h, a) = after_twenty_hours();
    assert_eq!(
        comes(&mut h, a, 20, jobs(120, 20 * HOUR, 10_000, &["tests", "tests (2)"])),
        1
    );
    assert_eq!(comes_of(&mut h, a, 21, 15_000), 2);
    let again: Vec<(String, String)> = (said(&h).into_iter())
        .filter(|(_, text)| text.contains("the median run is now past its line"))
        .collect();
    assert_eq!(again.len(), 1, "{again:?}");
    let heavier = "the requests ran longer, a median run of 15 s, past the line of 10 s that the median runs";
    assert!(again[0].1.contains(heavier), "{again:?}");
}

/// A work of this project whose call of `run_tests` names these checks, and the call's number.
fn asking(h: &mut H, project: &str, checks: &str) -> (WorkNumber, u64) {
    asking_for(h, project, checks, format!(r#"{{"checks":["{checks}"]}}"#))
}

/// A work of this project, titled so, whose call of `run_tests` has this input, and the call's number.
fn asking_for(h: &mut H, project: &str, title: &str, input: String) -> (WorkNumber, u64) {
    let mut item = new_item(title, &[], "timed");
    item.project = project.to_string();
    let (_, work) = h.add_let_on(item);
    let ask = Ask::Tool {
        name: driver::timed::RUN_TESTS.to_string(),
        input,
    };
    h.returns(work, Came::asks(vec![ask]));
    let halts = &h.d().work(work).expect("the work").work.records.halted;
    let call = halts.last().expect("the call").halt.0;
    (work, call)
}

/// A request the call asked for, in this hour, that ran this long: each hour's is another run of the call's asking.
fn of_call(call: u64, hour: u32, offset: u64, millis: u64) -> Reading {
    Reading {
        again: hour,
        ..fast(call, u64::from(hour) * HOUR + offset, millis, &[])
    }
}

/// Twenty hours of one request of 10 s of the work, asked for by the call.
fn history(h: &mut H, work: WorkNumber, call: u64, offset: u64) {
    unchecked(h, |h| {
        for hour in 0..20 {
            let reading = of_call(call, hour, offset, 10_000);
            h.on(work, Event::Timed { reading });
        }
    });
}

// Requests that named other checks are another matter, though their longest job is the same: after a report of a request
// that named `lint`, one that named `all-rust-tests` and ran as long is said too, and neither's is replaced by the
// other's, so `lint` again adds nothing. The hour is one matter whatever the checks. Fails where the checks are no part
// of what was said. Each report says the checks its request named and the tests named by name, so that two matters of the
// same job are told apart; fails where a request that named checks reads as naming no test and nothing else.
#[test]
fn requests_that_named_other_checks_keep_their_own_reports() {
    let mut h = H::with(vec![timed()]);
    let (a, a_call) = asking(&mut h, PROJECT, "lint");
    let (b, b_call) = asking(&mut h, PROJECT, "all-rust-tests");
    history(&mut h, a, a_call, 1_000);
    history(&mut h, b, b_call, 2_000);
    let long = |call, hour| of_call(call, hour, 1_000, 40_000);
    // The request and the hour, past the line of the two works' 20 s an hour.
    assert_eq!(comes(&mut h, a, 20, long(a_call, 20)), 2);
    assert_eq!(comes(&mut h, b, 21, long(b_call, 21)), 1);
    assert_eq!(comes(&mut h, a, 22, long(a_call, 22)), 0);
    let texts: Vec<String> = said(&h).into_iter().map(|(_, text)| text).collect();
    for part in [
        "It named the check(s) lint, and besides what those run, 0 test(s) by name.",
        "It named the check(s) all-rust-tests, and besides what those run, 0 test(s) by name.",
    ] {
        assert!(
            texts.iter().any(|text| text.contains(part)),
            "{part} is not in {texts:?}"
        );
    }
}

// A request whose call named tests and no check is said so. Fails where it reads as having named checks, or as asked for
// by no call.
#[test]
fn a_report_of_a_request_that_named_no_check_says_so() {
    let mut h = H::with(vec![timed()]);
    let (a, a_call) = asking_for(&mut h, PROJECT, "none", r#"{"tests":["x"]}"#.to_string());
    history(&mut h, a, a_call, 1_000);
    assert_eq!(comes(&mut h, a, 20, of_call(a_call, 20, 1_000, 40_000)), 2);
    let part = "It named no check and 1 test(s) by name.";
    let texts: Vec<String> = said(&h).into_iter().map(|(_, text)| text).collect();
    assert!(texts.iter().any(|text| text.contains(part)), "{texts:?}");
}

// Each project is told of its own, in its own name, and one project's report holds back none of another's. Fails where
// the engine's own project is named, or what was said of one covers the other.
#[test]
fn each_project_is_told_of_its_own_fast_requests() {
    let mut h = H::with(vec![timed()]);
    let (a, a_call) = asking(&mut h, PROJECT, "lint");
    let (b, b_call) = asking(&mut h, "other", "lint");
    history(&mut h, a, a_call, 1_000);
    history(&mut h, b, b_call, 2_000);
    let long = |call| of_call(call, 20, 1_000, 40_000);
    assert_eq!(comes(&mut h, a, 20, long(a_call)), 2);
    assert_eq!(comes(&mut h, b, 20, long(b_call)), 2);
    let projects: Vec<(Option<String>, Option<String>)> = (h.reader.engine_observations().expect("read").into_iter())
        .map(|observation| (observation.project, observation.reported_by))
        .collect();
    let of = |project: &str| (Some(project.to_string()), Some(project.to_string()));
    // The newest first.
    assert_eq!(projects, [of("other"), of("other"), of(PROJECT), of(PROJECT)]);
}

// The jobs of a matrix, whose names differ only in a trailing ` (…)`, are one job: the hour's text gives the time of the
// two parts together, above `lint`, with how many jobs and works, and names no test; and another two parts, under the
// bound, add nothing. Fails where each part is a job of its own.
#[test]
fn the_hour_lists_the_time_by_job_with_the_parts_of_a_matrix_as_one() {
    assert_eq!(counted("Lean part (3)"), "Lean part");
    assert_eq!(counted("Lean part (a) (b)"), "Lean part (a)");
    assert_eq!(counted("lint"), "lint");
    assert_eq!(counted("(3)"), "(3)");
    let (mut h, a) = after_twenty_hours();
    let parts = jobs(120, 20 * HOUR, 10_000, &["Lean part (1)", "Lean part (2)", "lint"]);
    assert_eq!(comes(&mut h, a, 20, parts), 1);
    let text = said(&h)[0].1.clone();
    for part in [
        "took 30 s of the machine in 1 request(s) of 1 work(s)",
        "- Lean part: 20 s, 2 job(s) of 1 work(s)",
        "- lint: 10 s, 1 job(s) of 1 work(s)",
    ] {
        assert!(text.contains(part), "{part} is not in {text}");
    }
    assert!(text.find("- Lean part") < text.find("- lint"), "{text}");
    assert!(!text.contains("base"), "no test is named: {text}");
    let parts = jobs(121, 21 * HOUR, 10_000, &["Lean part (3)", "Lean part (4)", "lint"]);
    assert_eq!(comes(&mut h, a, 21, parts), 0);
    // A long request whose longest job is another part of the matrix is the same matter too.
    let (mut h, a) = after_twenty_hours();
    let part = jobs(120, 20 * HOUR, 40_000, &["Lean part (1)"]);
    assert_eq!(comes(&mut h, a, 20, part), 2);
    let part = jobs(121, 21 * HOUR, 40_000, &["Lean part (3)"]);
    assert_eq!(comes(&mut h, a, 21, part), 0);
}

// The hour is of all the project's requests, whatever checks they named: one work's request of 16 s that named
// `all-rust-tests` is an hour past the line of 10 s that twenty hours of one request of `lint` draw, its one run heavier.
// Another work's request of 40 s that named `lint` makes it 56 s in 2 requests of 2 works, more than 1 and a median of
// 28 s past 10 s. Fails where the hour counts only the requests of the same checks, or counts its works wrongly.
#[test]
fn the_hour_counts_the_requests_and_works_of_every_check() {
    let mut h = H::with(vec![timed()]);
    let (a, a_call) = asking(&mut h, PROJECT, "lint");
    let (b, b_call) = asking(&mut h, PROJECT, "all-rust-tests");
    history(&mut h, a, a_call, 1_000);
    assert_eq!(comes(&mut h, b, 20, of_call(b_call, 20, 1_000, 16_000)), 1);
    assert_eq!(comes(&mut h, a, 20, of_call(a_call, 20, 2_000, 40_000)), 2);
    let texts: Vec<String> = said(&h).into_iter().map(|(_, text)| text).collect();
    let of_both = (texts.iter())
        .find(|text| text.contains("2 request(s)"))
        .expect("the hour is said again");
    for part in [
        "took 56 s of the machine in 2 request(s) of 2 work(s)",
        "there were more requests, 2, past the line of 1, and they ran longer, a median run of 28 s, past the line of 10 s.",
        "- tests: 56 s, 2 job(s) of 2 work(s)",
    ] {
        assert!(of_both.contains(part), "{part} is not in {of_both}");
    }
}

// What is listed is bounded by the bound the datum of the tests' times lists by, 20: of 25 jobs of an hour 20 are listed
// and the text says 5 more are left out, with what they took and where to read all of them.
#[test]
fn the_jobs_listed_are_bounded_and_the_rest_are_counted() {
    let (mut h, a) = after_twenty_hours();
    let names: Vec<String> = (0..25u64).map(|n| format!("job_{n:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(comes(&mut h, a, 20, jobs(120, 20 * HOUR, 10_000, &names)), 1);
    let text = said(&h)[0].1.clone();
    assert_eq!(text.matches("job(s) of").count(), 20, "{text}");
    assert!(text.contains("5 more jobs, 50 s together, are not listed"), "{text}");
    assert!(text.contains("`query`"), "{text}");
}

// A request that ran past the line of the project's earlier requests is said though its hour is within its line: twenty
// earlier hours of one request of six jobs of 10 s (60 s of the machine an hour, and a line of 60 s, and a run of 10 s, and a
// line of 10 s) and one request of one job of 40 s in the hour after, which is 40 s of the machine, not past the line of 60 s,
// and 40 s is past the line of 10 s that the earlier requests draw. The text names the request, how long it ran, and the
// line, and not the hour. Fails where the request is judged only through its hour.
#[test]
fn a_request_past_the_line_of_the_earlier_requests_is_said_though_its_hour_is_within_its_line() {
    let mut h = H::with(vec![timed()]);
    let (_, a) = h.add_let_on(new_item("A", &[], "timed"));
    for hour in 0..20u64 {
        h.on(
            a,
            Event::Timed {
                reading: wide(hour, hour * HOUR + MINUTE, 10_000),
            },
        );
    }
    h.on(
        a,
        Event::Timed {
            reading: fast(900, 20 * HOUR, 40_000, &["big"]),
        },
    );
    let now = Time(20 * HOUR + 10 * MINUTE);
    assert_eq!(h.dm().note_fast_load(now, ENGINE, a), Ok(1));
    let text = said(&h)[0].1.clone();
    for part in [
        "call/900",
        "ran 40 s after it waited 1 s",
        "past the line of 10 s",
        "their median is 10 s",
        "No call of `run_tests` asked for it; its results list 1 test(s).",
        "- tests: 40 s",
    ] {
        assert!(text.contains(part), "{part} is not in {text}");
    }
    assert!(!text.contains("In the hour"), "{text}");
}

// Nothing is said of a request and an hour within their lines: a twenty-first hour like the twenty before, whose request
// ran 10 s. Fails where an ordinary hour is said.
#[test]
fn a_request_and_an_hour_within_their_lines_say_nothing() {
    let (mut h, a) = after_twenty_hours();
    h.on(
        a,
        Event::Timed {
            reading: fast(20, 20 * HOUR + 1_000, 10_000, &["base"]),
        },
    );
    assert_eq!(h.dm().note_fast_load(Time(20 * HOUR + 30 * MINUTE), ENGINE, a), Ok(0));
    assert_eq!(said(&h), []);
}

// The run of the checks a project runs first, which a round of the check before a merge asks for beside the full
// workflows, is a part of the check and no fast request: it is not in the history of the requests, and as the work's
// last reading it is not judged as one, however long it ran (40 s against the line of 10 s the twenty earlier hours draw,
// which a request of the same jobs is said past). Fails where the history or the judgment of one request takes it in.
#[test]
fn the_run_of_the_first_checks_is_no_fast_request() {
    let (mut h, a) = after_twenty_hours();
    let first = Reading {
        source: work::timed::Source::First,
        ..fast(900, 20 * HOUR, 40_000, &[])
    };
    h.on(a, Event::Timed { reading: first });
    assert_eq!(h.dm().note_fast_load(Time(20 * HOUR + 10 * MINUTE), ENGINE, a), Ok(0));
    assert_eq!(said(&h), []);
    let kept = h.d().work(a).expect("the work").work;
    let all = requests_of(std::iter::once((a, kept)));
    assert_eq!(all.len(), 20, "the twenty earlier requests alone");
    assert!(all.iter().all(|request| request.asking != "call/900"));
    // The same run asked for by a call is a request, said past the line: the run above is left out for its source alone.
    h.on(
        a,
        Event::Timed {
            reading: fast(901, 20 * HOUR, 40_000, &[]),
        },
    );
    assert_eq!(h.dm().note_fast_load(Time(20 * HOUR + 10 * MINUTE), ENGINE, a), Ok(2));
}

// Eighteen earlier hours are too few to draw a line from, however long the request is: nothing is said. Fails where a
// history of fewer than 19 hours judges.
#[test]
fn nothing_is_said_where_the_projects_history_is_too_young() {
    let mut h = H::with(vec![timed()]);
    let (_, a) = h.add_let_on(new_item("A", &[], "timed"));
    for reading in twenty_hours().into_iter().skip(2) {
        h.on(a, Event::Timed { reading });
    }
    let long = fast(20, 20 * HOUR, 900_000, &["x"]);
    h.on(a, Event::Timed { reading: long });
    assert_eq!(h.dm().note_fast_load(Time(20 * HOUR + MINUTE), ENGINE, a), Ok(0));
    assert_eq!(said(&h), []);
}

// A run with no job time, or of no machine, is no request to say, however long its jobs are said to have been. Fails where
// a run with no time of its jobs, or of no machine, is said.
#[test]
fn nothing_is_said_where_the_run_gave_no_times_or_no_machine() {
    let (mut h, a) = after_twenty_hours();
    let mut no_times = fast(20, 20 * HOUR, 900_000, &["x"]);
    no_times.jobs[0].millis = None;
    h.on(a, Event::Timed { reading: no_times });
    let mut no_machine = fast(21, 21 * HOUR, 900_000, &["x"]);
    no_machine.jobs[0].machine = None;
    h.on(a, Event::Timed { reading: no_machine });
    assert_eq!(h.dm().note_fast_load(Time(21 * HOUR + MINUTE), ENGINE, a), Ok(0));
    assert_eq!(said(&h), []);
}

// The tests a call of `run_tests` asked for are the names of its request in the work's records: a run read under the
// call's number names them even where its results name none, and a run no call asked for names those its results name.
// The checks its request named are read with them, and a call that names those checks is given what such requests took,
// apart from those that named none. Fails where the names of the results are taken in place of those the call asked
// for, where a call's request is not read, or where requests of other checks are compared together.
#[test]
fn the_tests_a_call_asked_for_name_the_request_of_its_run() {
    let mut h = H::with(vec![timed()]);
    let (_, a) = h.add_let_on(new_item("A", &[], "timed"));
    let input = r#"{"tests":["alpha","beta"],"checks":["all-rust-tests"]}"#;
    let ask = Ask::Tool {
        name: driver::timed::RUN_TESTS.to_string(),
        input: input.to_string(),
    };
    h.returns(a, Came::asks(vec![ask]));
    let call = h
        .d()
        .work(a)
        .expect("the work")
        .work
        .records
        .halted
        .last()
        .expect("the call")
        .halt;
    let named = fast(call.0, 5 * HOUR, 10_000, &[]);
    let by_run = fast(call.0 + 100, 6 * HOUR, 30_000, &["from_results"]);
    h.on(a, Event::Timed { reading: named });
    h.on(a, Event::Timed { reading: by_run });
    let kept = h.d().work(a).expect("the work").work;
    let all = requests_of(std::iter::once((a, kept)));
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].names, ["alpha", "beta"]);
    assert_eq!(all[1].names, ["from_results"]);
    assert_eq!(all[0].checks, ["all-rust-tests".to_string()].into());
    assert_eq!(all[1].checks, BTreeSet::new());
    assert_eq!(h.d().fast_usual(a, input).median, Some(10_000.0));
    assert_eq!(h.d().fast_usual(a, "{}").median, Some(30_000.0));
}

// `run_tests` takes each check a request names trimmed and once, and leaves a blank one out, so a request that names
// ` lint ` ran the check `lint`: it is of the same checks as one that names it without the spaces, and a blank name is
// no check. Fails where the checks of the call are read as written.
#[test]
fn the_checks_of_a_call_are_those_it_ran_each_trimmed_and_no_blank_one() {
    let mut h = H::with(vec![timed()]);
    let (_, a) = h.add_let_on(new_item("A", &[], "timed"));
    let input = r#"{"checks":[" lint ","lint",""]}"#;
    let ask = Ask::Tool {
        name: driver::timed::RUN_TESTS.to_string(),
        input: input.to_string(),
    };
    h.returns(a, Came::asks(vec![ask]));
    let call = h
        .d()
        .work(a)
        .expect("the work")
        .work
        .records
        .halted
        .last()
        .expect("the call")
        .halt;
    let reading = fast(call.0, 5 * HOUR, 10_000, &[]);
    h.on(a, Event::Timed { reading });
    let kept = h.d().work(a).expect("the work").work;
    let all = requests_of(std::iter::once((a, kept)));
    assert_eq!(all[0].checks, ["lint".to_string()].into());
    assert_eq!(h.d().fast_usual(a, r#"{"checks":["lint"]}"#).median, Some(10_000.0));
    assert_eq!(h.d().fast_usual(a, input).median, Some(10_000.0));
}

/// The fast requests of one project the engine recorded between 4 and 7 December 2026, as the rows of
/// `requests_recorded.csv` give them (created, ran, took and queued in seconds, and the machine, none where the jobs name
/// none), each the one request of a work of its own, the oldest first.
fn recorded() -> Vec<Request> {
    include_str!("requests_recorded.csv")
        .lines()
        .skip(1)
        .enumerate()
        .map(|(n, row)| {
            let cells: Vec<&str> = row.split(',').collect();
            let seconds = |cell: usize| 1_000 * cells[cell].parse::<u64>().expect("a number of seconds");
            Request {
                work: WorkNumber(n as u64 + 1),
                asking: "call/1".to_string(),
                machine: Some(cells[4]).filter(|machine| !machine.is_empty()).map(str::to_string),
                created: seconds(0),
                queued: seconds(3),
                ran: Some(seconds(1)),
                took: seconds(2),
                jobs: Vec::new(),
                names: Vec::new(),
                checks: Default::default(),
            }
        })
        .collect()
}

/// The requests that had come when this one's run ended: the engine reads a request when its run ends, so what it
/// judged then is what these give, the oldest first.
fn come_by(all: &[Request], request: &Request) -> Vec<Request> {
    let ended = |other: &Request| (other.created + other.queued + other.ran.expect("recorded"), other.work);
    let mut come: Vec<Request> = all
        .iter()
        .filter(|other| ended(other) <= ended(request))
        .cloned()
        .collect();
    come.sort_by_key(|request| (request.created, request.work));
    come
}

/// The requests of `recorded` that ran for 300 s or more on a machine, each with the line of the requests before it that
/// it ran past, in milliseconds, as an independent reading of the rule gave it from the same rows: the largest run time
/// left once the top twentieth is set aside, twice, less the median, from 19 hours of requests.
const PAST_THEIR_LINE: [(u64, u64, u64); 26] = [
    (1796594487, 626, 492000),
    (1796594489, 780, 528000),
    (1796594491, 778, 528000),
    (1796594493, 1048, 688000),
    (1796598481, 805, 721000),
    (1796598483, 879, 728500),
    (1796649454, 625, 499000),
    (1796654799, 673, 488000),
    (1796659380, 579, 500000),
    (1796659382, 600, 512000),
    (1796661071, 703, 554000),
    (1796661074, 1122, 562000),
    (1796661077, 941, 562000),
    (1796661079, 955, 562000),
    (1796665207, 737, 586000),
    (1796665211, 685, 586000),
    (1796683566, 688, 580000),
    (1796683569, 711, 584000),
    (1796683578, 716, 584000),
    (1796683578, 767, 594000),
    (1796683579, 775, 594000),
    (1796683583, 791, 596000),
    (1796683585, 817, 620000),
    (1796683590, 825, 628000),
    (1796683610, 661, 652000),
    (1796683922, 938, 656000),
];

// The recorded fast requests of a project that agents asked a long test of in one evening, judged as the engine judged
// each when its run ended: of the 87 that ran 300 s or more on a machine, 26 ran past the line of the requests before
// them, the first at 22:11 on 6 December (626 s against 492 s) after the first long ones of that evening, 446 s to 1,111 s
// at 20:59 and 21:38, which met a history of fewer than 19 hours; and the jobs of the project took more of the machine
// than the line of its earlier hours in one hour only, 22:00 on 7 December, where each earlier hour was within its line
// (the last request of each hour judged, the hour being whole then). Expected from the rule read independently of the
// code, over the same rows; fails where a request is judged by other requests than those that came before it, or an hour
// by another line.
#[test]
fn the_recorded_requests_of_a_busy_project_say_the_evening_before_and_one_hour_the_day_after() {
    let all = recorded();
    assert_eq!(all.len(), 1224);
    let mut past = Vec::new();
    let mut heavy = 0;
    for request in all.iter().filter(|request| request.ran >= Some(300_000)) {
        let Some(machine) = request.machine.as_deref() else {
            continue;
        };
        heavy += 1;
        let come = come_by(&all, request);
        if let Some(line) = judge_arrival(&come, request, machine).line {
            past.push((
                request.created / 1_000,
                request.ran.expect("recorded") / 1_000,
                line as u64,
            ));
        }
    }
    assert_eq!(heavy, 87);
    let wanted: Vec<(u64, u64, u64)> = PAST_THEIR_LINE
        .iter()
        .map(|(created, ran, line)| (*created, *ran, *line))
        .collect();
    assert_eq!(past, wanted);
    // The hours: the last request to come of each hour, judged with the requests that had come.
    let mut last: BTreeMap<u64, &Request> = BTreeMap::new();
    for request in all.iter().filter(|request| request.machine.is_some()) {
        let ends = |other: &Request| (other.created + other.queued + other.ran.expect("recorded"), other.work);
        let hour = request.created / HOUR;
        if last.get(&hour).is_none_or(|kept| ends(kept) < ends(request)) {
            last.insert(hour, request);
        }
    }
    assert_eq!(last.len(), 39);
    let said: Vec<u64> = (last.iter())
        .filter(|(_, request)| {
            let come = come_by(&all, request);
            let machine = request.machine.as_deref().expect("a machine");
            judge_arrival(&come, request, machine).hour.is_some()
        })
        .map(|(hour, _)| hour * HOUR / 1_000)
        .collect();
    // 22:00 on 7 December 2026, UTC.
    assert_eq!(said, [1_796_680_800]);
}

// A request that ran a check of every test takes far longer than a named one, so it is compared only with those that ran
// the same checks: one among the named ones leaves their line, their median and each test's figures as they were, is
// judged by none of them, and counts no test as asked. Fails where the figures are taken over every request.
#[test]
fn a_request_of_every_test_is_compared_only_with_requests_of_the_same_checks() {
    let named = requests(&twenty_hours());
    let mut all = named.clone();
    let run = fast(20, 20 * HOUR + 1_000, 600_000, &[]);
    let asked = AskedFor {
        tests: Vec::new(),
        checks: ["all-rust-tests".to_string()].into(),
    };
    let whole = Request::of(WorkNumber(21), &run, Some(asked)).expect("a request");
    all.push(whole.clone());
    assert_eq!(whole.names, Vec::<String>::new());
    let sets = usual_by_checks(&all);
    assert_eq!(sets[&BTreeSet::new()], usual(named.iter()));
    assert_eq!(sets[&whole.checks], usual([&whole].into_iter()));
    let judged = judge_arrival(&all, &whole, MACHINE);
    assert_eq!((judged.line, judged.median), (None, None));
    assert_eq!(judged.in_hour, [&whole]);
}
