//! A step of a job that fails on a machine for several works, said to the architect once in an observation of the
//! works' project and refused to the measurements that failed there until the observation is handled. The
//! expectations come from the decision that states the rule: two different works failing at one step of one job on one
//! machine, with no job of the workflow passing there since, are a fault of the place; one work failing again and again
//! is not; a measurement whose latest job there passed is let go; and a fault is said again only for a failure after its
//! observation was handled. Never from the code's own output.

use std::collections::{BTreeMap, BTreeSet};

use driver::machine_fault::{self, NotPlaced};
use store::{ObservationChange, Observations, Storage};
use work::Work;
use work::timed::{Job, Reading, Source, Timed};

use super::test_times::{ENGINE, reading, timed};
use super::*;

const MACHINE: &str = "nuc";

/// The step the fault is at.
const STEP: &str = "Prepare the compiler";

/// A second in milliseconds, which GitHub's times are in whole of.
const SECOND: u64 = 1_000;

/// A slice of this measurement of a commit, of which the job `measure` on the machine `nuc` was created at this time
/// and came to this: passed, or failed at this step (`None` where GitHub named no step).
fn slice(measure: &str, commit: &str, run: u64, created: u64, came: Result<(), Option<&str>>) -> Reading {
    Reading {
        source: Source::Measure,
        commit: commit.to_string(),
        workflow: "measure.yml".to_string(),
        measure: measure.to_string(),
        run: Some(run),
        tests: Vec::new(),
        jobs: vec![Job {
            name: "measure".to_string(),
            millis: Some(12_000),
            queued_millis: Some(1_000),
            passed: Some(came.is_ok()),
            named_check: false,
            machine: Some(MACHINE.to_string()),
            runner: Some("nuc-2".to_string()),
            created_at: Some(created),
            failed_step: came.err().flatten().map(str::to_string),
            cut_off: false,
            stopped_step: None,
        }],
        ..reading(&format!("call/{run}/{measure}"))
    }
}

/// A work that holds only these readings, kept at places in the order they are given.
fn works_with(readings: Vec<(u64, Vec<Reading>)>) -> Vec<(WorkNumber, Work)> {
    (readings.into_iter())
        .map(|(number, readings)| {
            let work = Work {
                timed: (readings.into_iter().enumerate())
                    .map(|(at, reading)| Timed {
                        at: decide::Seq(at as u64 + 1),
                        reading,
                    })
                    .collect(),
                ..Work::default()
            };
            (WorkNumber(number), work)
        })
        .collect()
}

fn judged(works: &[(WorkNumber, Work)]) -> Vec<machine_fault::MachineFault> {
    let readings = (works.iter()).flat_map(|(number, work)| work.timed.iter().map(|timed| (*number, &timed.reading)));
    machine_fault::judge(PROJECT, readings, &[])
}

// Two different works failing at one step of one job of one workflow on one machine are a fault of that place, whichever
// measurement ran, and it stands for each measurement whose latest job there failed there. Fails where one work failing
// again and again is a fault (its own fault is no machine's), where the two works must have run the same measurement,
// or where the fault does not name each failed job's work, commit and run.
#[test]
fn two_works_failing_at_one_step_of_a_machine_are_a_fault_and_one_work_failing_twice_is_not() {
    let once = works_with(vec![(
        1,
        vec![
            slice("compiler-compare", "aaaa", 11, 100 * SECOND, Err(Some(STEP))),
            slice("compiler-compare", "bbbb", 12, 200 * SECOND, Err(Some(STEP))),
            slice("compute-regression", "bbbb", 13, 300 * SECOND, Err(Some(STEP))),
        ],
    )]);
    assert_eq!(judged(&once), []);

    let two = works_with(vec![
        (
            1,
            vec![slice("compiler-compare", "aaaa", 11, 100 * SECOND, Err(Some(STEP)))],
        ),
        (
            2,
            vec![slice("compute-regression", "bbbb", 12, 200 * SECOND, Err(Some(STEP)))],
        ),
    ]);
    let found = judged(&two);
    let [fault] = found.as_slice() else {
        panic!("one fault, found {found:?}");
    };
    assert_eq!(
        (&fault.key.machine, &fault.key.workflow, &fault.key.job, &fault.key.step),
        (
            &MACHINE.to_string(),
            &"measure.yml".to_string(),
            &"measure".to_string(),
            &STEP.to_string()
        )
    );
    let measures: Vec<&str> = fault.measures.iter().map(String::as_str).collect();
    assert_eq!(measures, ["compiler-compare", "compute-regression"]);
    let failed: Vec<(u64, &str, Option<u64>)> = (fault.failures.iter())
        .map(|f| (f.work.0, f.commit.as_str(), f.run))
        .collect();
    assert_eq!(failed, [(1, "aaaa", Some(11)), (2, "bbbb", Some(12))]);
    assert_eq!(fault.newest(), 200 * SECOND);
}

// A measurement whose latest job on the machine passed is let go while the others stay under the fault, and once every
// one has passed there is no fault. A pass before the failures lets nothing go. Fails where a later pass leaves the name
// under the fault, where it frees the others, or where a pass that came first lets a name go.
#[test]
fn a_later_pass_lets_its_measurement_go_and_leaves_the_others_under_the_fault() {
    let failed = |measure: &str, at: u64| slice(measure, "cccc", at, at * SECOND, Err(Some(STEP)));
    let passed = |measure: &str, at: u64| slice(measure, "dddd", at, at * SECOND, Ok(()));
    let works = works_with(vec![
        (1, vec![failed("compiler-compare", 100)]),
        (2, vec![failed("compute-regression", 200)]),
        (3, vec![passed("compiler-compare", 300)]),
    ]);
    let found = judged(&works);
    let [fault] = found.as_slice() else {
        panic!("one fault, found {found:?}");
    };
    let measures: Vec<&str> = fault.measures.iter().map(String::as_str).collect();
    assert_eq!(
        measures,
        ["compute-regression"],
        "the name that passed is let go, the other stays"
    );
    assert_eq!(fault.failures.len(), 2, "what failed there stays the fault's");

    // The other name passes too: no fault stands.
    let both = works_with(vec![
        (1, vec![failed("compiler-compare", 100)]),
        (2, vec![failed("compute-regression", 200)]),
        (
            3,
            vec![passed("compiler-compare", 300), passed("compute-regression", 400)],
        ),
    ]);
    assert_eq!(judged(&both), []);

    // A pass before the failures does not let a name go.
    let before = works_with(vec![
        (3, vec![passed("compiler-compare", 50)]),
        (1, vec![failed("compiler-compare", 100)]),
        (2, vec![failed("compiler-compare", 200)]),
    ]);
    assert_eq!(judged(&before).len(), 1);
}

// Each step of a job is a place of its own, and a failure the host named no step of says where it failed nowhere, so that
// two works failing with no step are no fault; a reading of any other source is none of this. Fails where two works
// failing at two different steps are one fault, where failures with no step are taken for one step, or where a fast
// run's failures are a fault of a measurement.
#[test]
fn the_place_is_the_machine_the_workflow_the_job_and_the_step_and_a_failure_with_no_step_is_no_fault() {
    let works = works_with(vec![
        (
            1,
            vec![slice(
                "compiler-compare",
                "aaaa",
                11,
                100 * SECOND,
                Err(Some("Install clang")),
            )],
        ),
        (
            2,
            vec![slice("compiler-compare", "bbbb", 12, 200 * SECOND, Err(Some("Link")))],
        ),
        (3, vec![slice("compiler-compare", "cccc", 13, 300 * SECOND, Err(None))]),
        (4, vec![slice("compiler-compare", "dddd", 14, 400 * SECOND, Err(None))]),
    ]);
    assert_eq!(
        judged(&works),
        [],
        "two failures that name no step are no step failing for two works"
    );

    let mut fast = slice("compiler-compare", "aaaa", 21, 100 * SECOND, Err(Some(STEP)));
    fast.source = Source::Fast;
    let other = works_with(vec![(1, vec![fast.clone()]), (2, vec![fast])]);
    assert_eq!(judged(&other), [], "a fast run is no measurement");
}

/// The work's flow of the engine's tests, the engine's own project, the two works let on.
fn two_works() -> (H, WorkNumber, WorkNumber) {
    let mut h = H::with(vec![timed()]);
    let (_, a) = h.add_let_on(new_item("A", &[], "timed"));
    let (_, b) = h.add_let_on(new_item("B", &[], "timed"));
    (h, a, b)
}

/// What the engine said, as `wait` lists it: each title and text, in the order they were added.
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

// The whole chain from the readings the works leave: one work's failure says nothing and refuses nothing; a second
// work's failure at the same step is said once, in one observation of the works' project that lists each failed job
// by its work, commit and run, and the measurements that failed there are refused the machine with that observation's
// number; the same readings say nothing again; a measurement of another name that failed there before the observation
// was handled joins the fault under the same observation; handling the observation lets the next request through, that
// failure being no probe of it; and a failure created after that, which the probe it let through gives, is said again
// and refuses again. Fails where the first failure is said, where the second is said twice, where a handled observation
// still refuses, where the failure that came before the handling is said again at once, where one work's failure after
// it is joined with the older ones, or where two works' failures after it are not said.
#[test]
fn a_fault_is_said_once_refused_until_handled_and_said_again_for_a_failure_after_it() {
    let (mut h, a, b) = two_works();
    let measure = |name: &str, commit: &str, run: u64, created: u64| slice(name, commit, run, created, Err(Some(STEP)));
    // The first jobs were created in the past of the clock the harness gives, so that the observation is after them.
    let long_ago = SECOND;
    h.on(
        a,
        Event::Timed {
            reading: measure("compiler-compare", "aaaa1111aaaa", 47_726_165_090, long_ago),
        },
    );
    let now = h.now();
    assert_eq!(h.dm().note_machine_faults(now, ENGINE, a), Ok(0));
    assert_eq!(said(&h), []);
    assert_eq!(
        h.dm().machine_faults(ENGINE, a),
        Ok(Vec::new()),
        "one work's failure refuses nothing"
    );

    h.on(
        b,
        Event::Timed {
            reading: measure("compute-regression", "bbbb2222bbbb", 47_726_165_091, long_ago + SECOND),
        },
    );
    let now = h.now();
    let pages = [(PROJECT.to_string(), "https://github.example/runs/".to_string())];
    h.dm().hold_run_pages(pages.into());
    assert_eq!(h.dm().note_machine_faults(now, ENGINE, b), Ok(1));
    let told = said(&h);
    let [(title, text)] = told.as_slice() else {
        panic!("one observation, found {told:?}");
    };
    assert!(title.contains(MACHINE) && title.contains(STEP), "{title}");
    for part in [
        MACHINE,
        "measure.yml",
        STEP,
        &format!("W{}", a.0),
        &format!("W{}", b.0),
        "aaaa1111aa",
        "bbbb2222bb",
        "https://github.example/runs/47726165090",
        "https://github.example/runs/47726165091",
        "compiler-compare",
        "compute-regression",
    ] {
        assert!(text.contains(part), "{part} is not in: {text}");
    }
    let observation = h.reader.engine_observations().expect("read").remove(0);
    assert_eq!(
        observation.project.as_deref(),
        Some(PROJECT),
        "the works' project, whose architect takes it in"
    );
    let number = observation.number;
    let refuses = |h: &mut H| h.dm().machine_faults(ENGINE, a).expect("the store answers");
    let refused = refuses(&mut h);
    let names: Vec<(&str, u64)> = refused.iter().map(|r| (r.measure.as_str(), r.observation)).collect();
    assert_eq!(names, [("compiler-compare", number), ("compute-regression", number)]);
    let blocked = h.d().blocked_measurements(ENGINE).expect("the store answers");
    assert_eq!(
        blocked,
        refused
            .iter()
            .map(|r| (PROJECT.to_string(), r.clone()))
            .collect::<Vec<_>>(),
        "every measurement kept is listed with its project"
    );
    assert!(
        refused
            .iter()
            .all(|r: &NotPlaced| r.machine == MACHINE && r.step == STEP && r.job == "measure")
    );

    // The same readings say nothing again, whoever asks.
    let now = h.now();
    assert_eq!(h.dm().note_machine_faults(now, ENGINE, a), Ok(0));
    assert_eq!(said(&h).len(), 1);

    // A measurement of another name, placed there before the observation was handled, fails at the step too: it joins
    // the fault, still one observation, which refuses it as well.
    let meanwhile = h.now().0;
    h.on(
        a,
        Event::Timed {
            reading: measure("interpreter-compare", "cccc3333cccc", 47_726_165_095, meanwhile),
        },
    );
    let now = h.now();
    assert_eq!(h.dm().note_machine_faults(now, ENGINE, a), Ok(0));
    let names: Vec<String> = refuses(&mut h).into_iter().map(|r| r.measure).collect();
    assert_eq!(names, ["compiler-compare", "compute-regression", "interpreter-compare"]);

    // Handled, it refuses nothing, and nothing is said while no job has failed after it: the failure that came while it
    // stood is no probe of the fault the handling meant to end.
    handle(&mut h, number);
    assert_eq!(refuses(&mut h), []);
    let now = h.now();
    assert_eq!(h.dm().note_machine_faults(now, ENGINE, b), Ok(0));
    assert_eq!(
        said(&h).len(),
        0,
        "the observation was deleted and none is said in its place"
    );

    // The probe it let through failed at the step again, created after the handling. It is one work's failure since the
    // fault was taken in, so nothing is said of it: the failures before are not joined with it.
    let after = h.now().0 + 10 * SECOND;
    h.on(
        a,
        Event::Timed {
            reading: measure("compiler-compare", "eeee5555eeee", 47_726_165_099, after),
        },
    );
    let now = h.now();
    assert_eq!(h.dm().note_machine_faults(now, ENGINE, a), Ok(0));
    assert_eq!(said(&h).len(), 0, "one work's failure since the handling is no fault");
    assert_eq!(refuses(&mut h), []);

    // Another work fails there too: said again, listing only what failed since, and refused again.
    h.on(
        b,
        Event::Timed {
            reading: measure("compute-regression", "ffff6666ffff", 47_726_165_100, after + SECOND),
        },
    );
    let now = h.now();
    assert_eq!(h.dm().note_machine_faults(now, ENGINE, b), Ok(1));
    let [(_, text)] = &said(&h)[..] else {
        panic!("one observation is listed: {:?}", said(&h));
    };
    assert!(text.contains("eeee5555ee") && text.contains("ffff6666ff"), "{text}");
    assert!(!text.contains("aaaa1111aa"), "{text}");
    // The first observation was deleted, which the list no longer holds: the one it lists is the new one.
    let listed = h.reader.engine_observations().expect("read");
    assert_eq!(listed.len(), 1);
    assert!(listed[0].number > number);
    let again = refuses(&mut h);
    assert_eq!(again.len(), 2);
    assert!(again.iter().all(|r| r.observation == listed[0].number));
}

// A failure that a later job of the same measurement on the machine passed after is no part of a fault of a failure that
// came later still: the module's own rule says two works failed at one place "and no job of that workflow has passed on
// the machine since", and the comment on `reported_machine_faults` in `db/schema.sql` says "with no run of the job passing
// after". Reference: those two texts. Fails where one failure after a pass is joined with the failure of another work
// that the pass came after, so that a work's own fault, after the machine was mended, refuses the measurement on its only
// machine.
#[test]
fn a_failure_that_a_pass_came_after_does_not_join_a_later_failure_into_a_fault() {
    let failed = |work: u64, at: u64| {
        (
            work,
            vec![slice("compiler-compare", "cccc", at, at * SECOND, Err(Some(STEP)))],
        )
    };
    let passed = |work: u64, at: u64| (work, vec![slice("compiler-compare", "dddd", at, at * SECOND, Ok(()))]);
    // Work 1 failed, the machine was mended and a job passed, then work 3 failed on its own.
    let mended = works_with(vec![failed(1, 100), passed(2, 200), failed(3, 300)]);
    assert_eq!(judged(&mended), [], "a single failure after the pass is one work's");

    // Two works failed together, a job passed, and one failed after: still one work failing since.
    let two_then_one = works_with(vec![failed(1, 100), failed(2, 150), passed(3, 200), failed(4, 300)]);
    assert_eq!(judged(&two_then_one), []);

    // Two works failing after the pass are a fault again, whatever came before it.
    let again = works_with(vec![failed(1, 100), passed(2, 200), failed(3, 300), failed(4, 400)]);
    let found = judged(&again);
    let [fault] = found.as_slice() else {
        panic!("one fault, found {found:?}");
    };
    let works: Vec<u64> = fault.failures.iter().map(|failure| failure.work.0).collect();
    assert_eq!(works, [3, 4], "the failure the pass came after is not part of it");
}

// A measurement that failed at one step for two works and later at another for two others stands under the later step
// only: its latest job there is where it is kept from the machine. Reference: the module's rule that what is refused is
// the names whose latest job on the machine failed at the place. Fails where the earlier step still refuses the name, so
// that two observations name one measurement, or where the later one does not.
#[test]
fn a_measurement_that_failed_at_a_second_step_is_under_the_second_only() {
    let at = |work: u64, created: u64, step: &str| {
        (
            work,
            vec![slice(
                "compiler-compare",
                "cccc",
                created,
                created * SECOND,
                Err(Some(step)),
            )],
        )
    };
    let works = works_with(vec![
        at(1, 100, "Install clang"),
        at(2, 200, "Install clang"),
        at(3, 300, "Link"),
        at(4, 400, "Link"),
    ]);
    let found = judged(&works);
    let [fault] = found.as_slice() else {
        panic!("one fault, found {found:?}");
    };
    assert_eq!(fault.key.step, "Link");
    let works: Vec<u64> = fault.failures.iter().map(|failure| failure.work.0).collect();
    assert_eq!(works, [3, 4]);
}

// Two jobs of one measurement on a machine created in the same second, failing at different steps, are judged the same
// whichever order the works come in: the latest job of the name is not chosen by the order of the input. Reference: the
// order of the input as the metamorphic reference, the choice between the two steps being the rule's own. Fails where the
// two orders judge differently.
#[test]
fn a_tie_between_two_jobs_of_a_name_is_judged_the_same_whichever_order_the_works_come_in() {
    let at = |work: u64, created: u64, step: &str| {
        (
            work,
            vec![slice(
                "compiler-compare",
                "cccc",
                work,
                created * SECOND,
                Err(Some(step)),
            )],
        )
    };
    let given = vec![at(1, 100, "Link"), at(2, 101, "Link"), at(3, 101, "Install clang")];
    let mut reversed = given.clone();
    reversed.reverse();
    assert_eq!(judged(&works_with(given)), judged(&works_with(reversed)));
}

// Two jobs of one work and one measurement on a machine, created in the same second and failing at the same step, differ
// only in their run: the fault lists them in one order whichever order the readings are given in. Reference: the order of
// the input as the metamorphic reference. Fails where the order of the list is the order of the readings.
#[test]
fn failures_that_differ_only_in_their_run_are_listed_in_one_order_whichever_order_they_are_given() {
    let tied = |run: u64| slice("compiler-compare", "cccc", run, 100 * SECOND, Err(Some(STEP)));
    let other = slice("compute-regression", "dddd", 13, 200 * SECOND, Err(Some(STEP)));
    let forward = judged(&works_with(vec![
        (1, vec![tied(11), tied(12)]),
        (2, vec![other.clone()]),
    ]));
    let backward = judged(&works_with(vec![(1, vec![tied(12), tied(11)]), (2, vec![other])]));
    let [fault] = forward.as_slice() else {
        panic!("one fault, found {forward:?}");
    };
    let runs: Vec<Option<u64>> = fault.failures.iter().map(|failure| failure.run).collect();
    assert_eq!(runs, [Some(11), Some(12), Some(13)]);
    assert_eq!(forward, backward);
}

/// A job of a made history: the work, the measurement, the machine, when it was created in seconds, and the step it failed
/// at, none where it passed.
type Made<'a> = (u64, &'a str, &'a str, u64, Option<&'a str>);

/// What the judge says of a fault, as it is compared: the machine, the step, each failure as its time in milliseconds,
/// work, measurement and run, and the measurements under it.
type Said = (String, String, Vec<(u64, u64, String, u64)>, Vec<String>);

/// The faults of a history as the module's rule words them, worked out from the flat list of its jobs and not from the
/// judge's tables. For each machine and step some job failed at: the failures there that no job of the same measurement
/// passed after on the machine, up to the newest failure there, are the ones that count; where they are of two works, and
/// some measurement that has one is under it (its latest job on the machine failed at the step), it is a fault. The latest
/// job of a measurement is the latest created, a failure before a pass of the same second, and of two failures of the
/// same second the one of the later step. A job's run is `1000` and its place in the list.
fn by_the_rule(jobs: &[Made<'_>]) -> Vec<Said> {
    let places: BTreeSet<(&str, &str)> = (jobs.iter())
        .filter_map(|&(_, _, machine, _, step)| step.map(|step| (machine, step)))
        .collect();
    let mut faults = Vec::new();
    for (machine, step) in places {
        let failed: Vec<usize> = (0..jobs.len())
            .filter(|&i| jobs[i].2 == machine && jobs[i].4 == Some(step))
            .collect();
        let newest = failed.iter().map(|&i| jobs[i].3).max().expect("a failure");
        let counted: Vec<usize> = (failed.iter().copied())
            .filter(|&i| {
                !(jobs.iter()).any(|&(_, name, there, created, came)| {
                    name == jobs[i].1 && there == machine && came.is_none() && jobs[i].3 < created && created <= newest
                })
            })
            .collect();
        let works: BTreeSet<u64> = counted.iter().map(|&i| jobs[i].0).collect();
        if works.len() < 2 {
            continue;
        }
        let measures: BTreeSet<String> = (counted.iter())
            .map(|&i| jobs[i].1)
            .filter(|name| {
                let latest = (jobs.iter())
                    .filter(|job| job.1 == *name && job.2 == machine)
                    .map(|job| (job.3, job.4.is_some(), job.4))
                    .max()
                    .expect("the name ran on the machine");
                latest.2 == Some(step)
            })
            .map(str::to_string)
            .collect();
        if measures.is_empty() {
            continue;
        }
        let mut failures: Vec<(u64, u64, String, u64)> = (counted.iter())
            .map(|&i| (jobs[i].3 * SECOND, jobs[i].0, jobs[i].1.to_string(), 1000 + i as u64))
            .collect();
        failures.sort();
        faults.push((
            machine.to_string(),
            step.to_string(),
            failures,
            measures.into_iter().collect(),
        ));
    }
    faults
}

// What a history of jobs is judged to is what the rule says of it, and is no matter of the order the works and their
// readings are given in: random histories of jobs of several works and measurements on two machines, passes between
// failures and, in every other one, several jobs created in the same second, compared with `by_the_rule`, which words the
// module's rule over the flat list of the jobs, and with the same history given in the other order, which is the
// metamorphic reference. Fails where a failure a pass came after counts, where a name is under a fault its latest job is
// not a failure at, where a tie is decided by the order of the readings, or where no history gave a fault.
#[test]
fn the_faults_of_a_history_are_what_the_rule_says_of_its_jobs_in_whatever_order_they_are_given() {
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move |most: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % most
    };
    let names = ["compiler-compare", "compute-regression", "interpreter-compare"];
    let steps = ["Install clang", "Link", "Prepare"];
    let machines = ["nuc", "14900k"];
    let mut found = 0;
    for round in 0..60 {
        let mut jobs: Vec<Made<'_>> = Vec::new();
        let count = 4 + next(10);
        for n in 0..count {
            let step = (next(3) != 0).then(|| steps[next(3) as usize]);
            // Every job at a time of its own, or, in every other history, at one of few.
            let created = if round % 2 == 0 {
                (n + 1) * 7 + 1
            } else {
                1 + next(count / 2)
            };
            jobs.push((
                1 + next(4),
                names[next(3) as usize],
                machines[next(2) as usize],
                created,
                step,
            ));
        }
        let build = |order: &[usize]| {
            let mut readings: BTreeMap<u64, Vec<Reading>> = BTreeMap::new();
            for &i in order {
                let (work, measure, machine, created, step) = jobs[i];
                let mut one = slice(measure, "cccc", 1000 + i as u64, created * SECOND, Ok(()));
                one.jobs[0].machine = Some(machine.to_string());
                one.jobs[0].passed = Some(step.is_none());
                one.jobs[0].failed_step = step.map(str::to_string);
                readings.entry(work).or_default().push(one);
            }
            works_with(readings.into_iter().collect())
        };
        let said = |faults: &[machine_fault::MachineFault]| -> Vec<Said> {
            (faults.iter())
                .map(|fault| {
                    let failures = (fault.failures.iter())
                        .map(|f| (f.created, f.work.0, f.measure.clone(), f.run.expect("a run")))
                        .collect();
                    (
                        fault.key.machine.clone(),
                        fault.key.step.clone(),
                        failures,
                        fault.measures.iter().cloned().collect(),
                    )
                })
                .collect()
        };
        let forward: Vec<usize> = (0..jobs.len()).collect();
        let backward: Vec<usize> = forward.iter().rev().copied().collect();
        let one = judged(&build(&forward));
        let mut turned = build(&backward);
        turned.reverse();
        let other = judged(&turned);
        assert_eq!(one, other, "the order of the readings changed the judgment of {jobs:?}");
        assert_eq!(
            said(&one),
            by_the_rule(&jobs),
            "the judgment differs from the rule's in {jobs:?}"
        );
        found += one.len();
    }
    assert!(found > 0, "no history made a fault, so nothing was compared");
}

// An update of a checkout the engine left unfinished is said once, in an observation of the engine's own project that
// names the checkout and what stopped it: not again for the same checkout and commit, though the engine found it again,
// after the observation was handled or after a restart; an update that stopped on another commit is another one.
// Expectations from the decision of the engine's observations. Fails where it is said again, or not at all.
#[test]
fn an_update_left_unfinished_is_said_once_for_each_commit() {
    let (mut h, _, _) = two_works();
    let update = |commit: &str| store::UnfinishedUpdate {
        checkout: "/checkouts/main".to_string(),
        commit: Some(commit.to_string()),
        why: "the files could not be written".to_string(),
    };
    let note = |h: &mut H, commit: &str| {
        let now = h.now();
        h.dm().note_unfinished_update(now, ENGINE, PROJECT, &update(commit))
    };

    assert_eq!(note(&mut h, "aaaa1111"), Ok(1));
    let told = said(&h);
    let [(title, text)] = told.as_slice() else {
        panic!("one observation, found {told:?}");
    };
    assert!(title.contains("/checkouts/main"), "{title}");
    assert!(text.contains("the files could not be written"), "{text}");
    assert_eq!(note(&mut h, "aaaa1111"), Ok(0));

    let number = h.reader.engine_observations().expect("read")[0].number;
    handle(&mut h, number);
    assert_eq!(note(&mut h, "aaaa1111"), Ok(0));
    h.restart();
    assert_eq!(note(&mut h, "aaaa1111"), Ok(0));
    assert_eq!(said(&h), []);

    assert_eq!(note(&mut h, "bbbb2222"), Ok(1));
}

// A checkout whose local main stays behind is said once, in an engine observation, which `wait` reads, that names the
// checkout, how far behind it is, why and how to clear it: not again for the same checkout and head, after it was
// handled or after a restart; a local main stuck at another head is another one. Fails where it is said again, or not at
// all.
#[test]
fn a_checkout_that_stays_behind_is_said_once_for_each_head() {
    let (mut h, _, _) = two_works();
    let behind = |head: &str| store::BehindCheckout {
        checkout: "/checkouts/main".to_string(),
        main: "main".to_string(),
        head: head.to_string(),
        behind: Some(7),
        why: "the index is locked".to_string(),
    };
    let note = |h: &mut H, head: &str| {
        let now = h.now();
        h.dm().note_behind_checkout(now, ENGINE, PROJECT, &behind(head))
    };

    assert_eq!(note(&mut h, "aaaa1111"), Ok(1));
    let told = said(&h);
    let [(title, text)] = told.as_slice() else {
        panic!("one observation, found {told:?}");
    };
    assert!(title.contains("/checkouts/main"), "{title}");
    for part in ["7 commits behind", "the index is locked", "stash", "remove a lock file"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert_eq!(note(&mut h, "aaaa1111"), Ok(0));

    let number = h.reader.engine_observations().expect("read")[0].number;
    handle(&mut h, number);
    assert_eq!(note(&mut h, "aaaa1111"), Ok(0));
    h.restart();
    assert_eq!(note(&mut h, "aaaa1111"), Ok(0));
    assert_eq!(said(&h), []);

    assert_eq!(note(&mut h, "bbbb2222"), Ok(1));
}
