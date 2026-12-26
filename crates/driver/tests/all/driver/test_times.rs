//! The datum of the tests' times: the engine writes it as it keeps a reading of a run, from what the work's runs of the
//! CI said of how long their tests took, and writes no new version where what it says is the same.

use decide::BlockId;
use driver::attention::Heed;
use engine::Ask;
use flow::{Compiled, Has, Source, compile};
use store::Storage;
use work::timed::{Reading, Test};

use super::*;

/// The engine's own project, as the service names it.
pub(super) const ENGINE: &str = "engine";

/// A flow of a cell that asks for the tests and reads the datum of their times, and the merge after it: a run that asks
/// for a call finishes, and a flow whose last cell finished has ended.
pub(super) fn timed() -> Compiled {
    let flow = r#"
        name = "timed"
        order = ["write", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let waits = flow::waits_file();
    let merge_act = flow::act_file("merge");
    let parts = [
        (waits.as_str(), include_str!("../../../../../flow/agents/waits.toml")),
        (
            merge_act.as_str(),
            include_str!("../../../../../flow/agents/acts/merge.toml"),
        ),
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        (
            "blocks/times.toml",
            "from = \"test_times\"\n\n[writes]\n\
             no_times = \"No time is given.\"\n\
             none_read = \"None read.\"\n\
             basis = \"Basis {checks}.\"\n\
             not_compared = \"Not compared: {checks} of {needed}.\"\n\
             covers = \"Covers only what ran.\"\n\
             new_title = \"New:\"\n\
             all_title = \"All:\"\n\
             test = \"- {name} ({unit}): {millis} ms in {readings} on {commit}.\"\n\
             more = \"More {left}.\"\n",
        ),
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text, running the tests."
        watches = ["start"]
        reads = ["times"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        times = "latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["text"]
        outputs = ["merged"]
    "#;
    let source = Source {
        flow: flow.to_string(),
        cells: [
            ("write".to_string(), write.to_string()),
            ("merge".to_string(), merge.to_string()),
        ]
        .into(),
        files: test_support::texts(&parts),
    };
    let has = Has {
        sources: [driver::START.to_string(), driver::timed::TEST_TIMES.to_string()].into(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has).expect("the flow compiles")
}

/// What a run of the fast workflow said of one test that passed in 120 ms.
pub(super) fn reading(asking: &str) -> Reading {
    Reading {
        asking: asking.to_string(),
        source: work::Source::Fast,
        commit: "c0ffee".to_string(),
        workflow: "fast.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: vec![Test {
            test: work::timed::NamedTest::of("carry", "a"),
            passed: true,
            millis: Some(120),
            over_line: false,
            machine: None,
        }],
        measured_slice: None,
    }
}

/// The versions of the datum, as their content.
fn versions(h: &H, work: WorkNumber) -> Vec<String> {
    let kept = h.d().work(work).expect("the work").work;
    let block = BlockId::from("times");
    (kept.records.written.iter())
        .filter(|w| w.block == block)
        .map(|w| {
            kept.contents[&(block.clone(), w.at)]
                .read()
                .expect("the text is held")
                .to_string()
        })
        .collect()
}

/// The run of the work asks for the tests, and has the result.
fn runs_tests(h: &mut H, work: WorkNumber) {
    let call = asks_for_tests(h, work);
    h.answer(work, call);
}

/// The run of the work asks for the tests: the call.
fn asks_for_tests(h: &mut H, work: WorkNumber) -> decide::HaltId {
    let ask = Ask::Tool {
        name: driver::timed::RUN_TESTS.to_string(),
        input: "{}".to_string(),
    };
    h.returns(work, Came::asks(vec![ask]));
    h.d()
        .work(work)
        .expect("the work")
        .work
        .records
        .halted
        .last()
        .expect("the call")
        .halt
}

// The host says a run's reading before the result of its call, and the run that goes on with the result is given the
// datum with that reading: the datum is written before that run begins. Fails where it is written as the call ends,
// after the step that began the run, so that the round is given the version from before the call.
#[test]
fn the_run_that_goes_on_with_a_calls_result_begins_after_the_datum_has_its_readings() {
    let mut h = H::with(vec![timed()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "timed"));
    let call = asks_for_tests(&mut h, work);
    h.on(
        work,
        Event::Timed {
            reading: reading("call/1"),
        },
    );
    h.answer(work, call);
    let kept = h.d().work(work).expect("the work").work;
    let block = BlockId::from("times");
    let datum = (kept.records.written.iter().rev())
        .find(|w| w.block == block)
        .expect("the datum is written")
        .at;
    let goes_on = kept.records.started.last().expect("the run that goes on").at;
    assert!(datum < goes_on, "the datum at {datum:?}, the run at {goes_on:?}");
}

// A reading the host gave is told to the cells as it is kept: in the words the flow's file gives, with the tests the
// work's runs reported. The same run read again says nothing new, and a run that read another time of the same test
// does.
#[test]
fn the_datum_is_written_as_a_reading_is_kept_and_again_only_where_it_says_something_new() {
    let mut h = H::with(vec![timed()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "timed"));
    assert_eq!(
        versions(&h, work),
        Vec::<String>::new(),
        "nothing is said before a run reports"
    );
    h.on(
        work,
        Event::Timed {
            reading: reading("call/1"),
        },
    );
    runs_tests(&mut h, work);
    let first = "Basis 0.\nNot compared: 0 of 0.\nCovers only what ran.\nAll:\n- a (carry): 120 ms in 1 on c0ffee.";
    assert_eq!(versions(&h, work), [first]);
    // The same run read again, as after the engine started again, is kept once and says nothing new.
    h.on(
        work,
        Event::Timed {
            reading: reading("call/1"),
        },
    );
    runs_tests(&mut h, work);
    assert_eq!(versions(&h, work), [first]);
    // Another run of the same test is another reading of it.
    h.on(
        work,
        Event::Timed {
            reading: reading("call/2"),
        },
    );
    runs_tests(&mut h, work);
    let second = first.replace("120 ms in 1 on", "120 ms in 2 on");
    assert_eq!(versions(&h, work), [first.to_string(), second]);
}

// A round of the check whose checks run first failed keeps every run it read, each told apart: the run of those checks
// on the commit, the fast workflow's run again of what failed on the same commit (the same asking, workflow, commit and
// run again), and each full workflow's run cancelled beside them; and each read again, as a round tried again reads
// them, is kept once. Fails where the run of the checks run first and the run again on the commit are one run, as they
// are but for their source, so that the records drop one.
#[test]
fn a_round_whose_first_checks_failed_keeps_each_run_it_read_once() {
    let mut h = H::with(vec![timed()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "timed"));
    let round = |source: work::Source, workflow: &str| Reading {
        source,
        workflow: workflow.to_string(),
        ..reading("run/1/round/1")
    };
    let runs = [
        round(work::Source::First, "fast.yml"),
        round(work::Source::Fast, "fast.yml"),
        round(work::Source::Full, "ci.yml"),
        round(work::Source::Full, "proofs.yml"),
    ];
    for _ in 0..2 {
        for reading in &runs {
            h.on(
                work,
                Event::Timed {
                    reading: reading.clone(),
                },
            );
        }
    }
    let kept = h.d().work(work).expect("the work").work;
    let sources: Vec<(work::Source, &str)> = (kept.timed.iter())
        .map(|timed| (timed.reading.source, timed.reading.workflow.as_str()))
        .collect();
    assert_eq!(
        sources,
        [
            (work::Source::First, "fast.yml"),
            (work::Source::Fast, "fast.yml"),
            (work::Source::Full, "ci.yml"),
            (work::Source::Full, "proofs.yml"),
        ]
    );
}

// A work whose runs reported nothing and whose host gives no time of any test is told apart from one whose runs
// reported none yet. A call that read no run says nothing: the block is as before any call.
#[test]
fn a_host_that_gives_no_time_is_said_so_and_a_run_that_read_no_test_says_none_read() {
    let mut h = H::with(vec![timed()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "timed"));
    runs_tests(&mut h, work);
    assert_eq!(versions(&h, work), Vec::<String>::new());
    let empty = Reading {
        tests: Vec::new(),
        ..reading("call/1")
    };
    h.on(work, Event::Timed { reading: empty });
    runs_tests(&mut h, work);
    assert_eq!(versions(&h, work), ["None read."]);
    let none = Reading {
        asking: "call/2".to_string(),
        source: work::Source::Command,
        commit: String::new(),
        workflow: String::new(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: Vec::new(),
        measured_slice: None,
    };
    h.on(work, Event::Timed { reading: none });
    runs_tests(&mut h, work);
    assert_eq!(versions(&h, work), ["None read.", "No time is given."]);
}

/// A run of the fast workflow that stood on the commit `c<n>` of main, made at `n` and merged by the work `merged`, whose
/// steps took these milliseconds, the crate each compiled named, on the machine `m`.
fn stepped(asking: &str, n: u64, merged: Option<u64>, steps: &[(&str, u64)]) -> Reading {
    Reading {
        base: Some(work::timed::Base {
            commit: format!("c{n:03}"),
            time: n,
            work: merged,
        }),
        steps: (steps.iter())
            .map(|(unit, millis)| work::timed::Step {
                command: "rust".to_string(),
                step: "compiling".to_string(),
                unit: unit.to_string(),
                machine: Some("m".to_string()),
                millis: *millis,
                job: Some("job".to_string()),
                job_passed: Some(true),
                status: None,
            })
            .collect(),
        tests: Vec::new(),
        run: Some(1_000 + n),
        ..reading(asking)
    }
}

/// Gives the work `groups` more commits of main, a fast run on each, whose steps took these milliseconds; the first of
/// them is merged by the work `merged`. `n` is the number of the next commit.
fn give_groups(h: &mut H, work: WorkNumber, n: &mut u64, groups: u64, merged: Option<u64>, steps: &[(&str, u64)]) {
    for group in 0..groups {
        let merged = merged.filter(|_| group == 0);
        h.on(
            work,
            Event::Timed {
                reading: stepped(&format!("call/{n}"), *n, merged, steps),
            },
        );
        *n += 1;
    }
}

// A step of the fast runs that became slower from a commit of main is said once, to the project whose runs were slower,
// as an observation of the work whose merge made the commit, and said no more as more runs come. Fails where the history is
// read as fewer values than it holds, where the step is said twice, or where the observation is of the work whose run was
// read last.
#[test]
fn a_step_that_became_slower_is_said_once_in_an_observation_of_the_work_that_merged_the_commit() {
    let mut h = H::with(vec![timed()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "timed"));
    let (_, merged) = h.add_let_on(new_item("Merged", &[], "timed"));
    let mut n = 0;
    give_groups(&mut h, work, &mut n, 24, None, &[("carry", 1_000)]);
    let now = h.now();
    assert_eq!(
        h.dm().note_slow_steps(now, ENGINE, work),
        Ok(0),
        "nothing is slower yet"
    );
    // The commit that made the step slower names the work `merged`; the runs of the work `work` that stand on it and
    // after it were read last.
    give_groups(&mut h, work, &mut n, 1, Some(merged.0), &[("carry", 4_000)]);
    give_groups(&mut h, work, &mut n, 2, None, &[("carry", 4_000)]);
    let now = h.now();
    let pages = [(PROJECT.to_string(), "https://github.example/runs/".to_string())];
    h.dm().hold_run_pages(pages.into());
    assert_eq!(h.dm().note_slow_steps(now, ENGINE, work), Ok(1));
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 1);
    let o = &kept[0];
    assert_eq!(o.engine_work, Some(merged));
    // It is of the project whose runs were slower.
    assert_eq!(o.project.as_deref(), Some(PROJECT));
    assert!(
        o.text.contains("c024") && o.text.contains("compiling") && o.text.contains("carry"),
        "{}",
        o.text
    );
    // The runs it was read from are named by their addresses, the project having one.
    assert!(o.text.contains("https://github.example/runs/1026"), "{}", o.text);
    // More runs on the slow commits say it no more.
    give_groups(&mut h, work, &mut n, 2, None, &[("carry", 4_000)]);
    let now = h.now();
    assert_eq!(h.dm().note_slow_steps(now, ENGINE, work), Ok(0));
    assert_eq!(h.reader.engine_observations().expect("read").len(), 1);
}

// A step that became slower from a commit whose message names no work, or a work the engine has none of, is said with no
// work of its own, in an observation that `wait` lists all the same; and the engine's starting again,
// which loads the runs from the store, says nothing of either again. Fails where a commit with no work is given the work
// of the run read last, where a work the engine does not hold is named all the same, or where a step said before the
// engine started again is said again.
#[test]
fn a_step_slower_from_a_commit_of_no_known_work_is_said_with_none_and_no_step_is_said_again_after_a_restart() {
    let mut h = H::with(vec![timed()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "timed"));
    let mut n = 0;
    let usual = [("store", 1_000), ("carry", 1_000)];
    give_groups(&mut h, work, &mut n, 24, None, &usual);
    // The store's crate is slower from the commit `c024`, whose message names no work; the carry's from `c027`, whose
    // message names the work 9999, which the engine has not.
    let (store, carry) = (
        [("store", 4_000), ("carry", 1_000)],
        [("store", 4_000), ("carry", 4_000)],
    );
    give_groups(&mut h, work, &mut n, 3, None, &store);
    give_groups(&mut h, work, &mut n, 1, Some(9_999), &carry);
    give_groups(&mut h, work, &mut n, 2, None, &carry);
    let now = h.now();
    assert_eq!(h.dm().note_slow_steps(now, ENGINE, work), Ok(2));
    let said = h.reader.slow_steps_said().expect("the steps said are read");
    let said: Vec<(&str, &str)> = said.keys().map(|s| (s.base.as_str(), s.unit.as_str())).collect();
    assert_eq!(said, [("c024", "store"), ("c027", "carry")]);
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(
        kept.iter().map(|o| o.engine_work).collect::<Vec<_>>(),
        [None, None],
        "neither is of a work the engine holds, and the engine reads both as its own"
    );
    assert_eq!(
        observed_works(&h),
        [None, None],
        "`wait` lists each of them, with no work"
    );
    // The engine starts again: the runs it loads show the same, and nothing is said of it again.
    h.restart();
    let now = h.now();
    assert_eq!(h.dm().note_slow_steps(now, ENGINE, work), Ok(0));
    assert_eq!(h.reader.slow_steps_said().expect("read").len(), 2);
}

// A step that became slower is one thing said once, however many processors it is read on, to the project whose runs
// were slower, whether its observation is still open, was deleted or was taken in by an item, and after the engine
// starts again (#1966). Three steps rise by three times on one machine, one observation is handled each way, and then
// each rises as much on a second. Fails where each machine is said on its own, where what was said is forgotten with
// the observation that said it, or where it is said to the engine's project.
#[test]
fn a_rise_said_is_not_said_again_on_another_processor_however_its_observation_was_handled() {
    let mut h = H::with(vec![timed()]);
    let (taker, _) = h.add_let_on(new_item("Taker", &[], "timed"));
    let units = ["open", "deleted", "taken"];
    // A nightly run of `count` commits on `machine` from `c<from>`: each kept at once, so that a history costs one
    // write. 19 commits and then two three times as long are the fewest that show a rise.
    let on = |machine: &str, run: u64, from: u64, count: u64, millis: u64| {
        let steps: Vec<(&str, u64)> = units.iter().map(|unit| (*unit, millis)).collect();
        let mut of = nightly(run, from, count, None, &steps);
        for step in of.readings.iter_mut().flat_map(|reading| &mut reading.steps) {
            step.machine = Some(machine.to_string());
        }
        of
    };
    let now = h.now();
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, on("m", 1, 0, 19, 1_000)), Ok(0));
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, on("m", 2, 19, 2, 3_000)), Ok(3));
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(
        kept.iter().map(|o| o.project.as_deref()).collect::<Vec<_>>(),
        [Some(PROJECT); 3]
    );
    let changes = [
        (kept[0].number, store::ObservationChange::Deleted),
        (kept[1].number, store::ObservationChange::TakenIn(taker)),
    ];
    let at = h.now();
    store::Observations::open(&h.db.path)
        .expect("the observations open")
        .change("The architect handled them.", &changes, at)
        .expect("the store answers")
        .expect("the changes are made");
    h.restart();
    let now = h.now();
    assert_eq!(
        h.dm().keep_main_readings(now, ENGINE, on("other", 3, 0, 19, 1_500)),
        Ok(0)
    );
    assert_eq!(
        h.dm().keep_main_readings(now, ENGINE, on("other", 4, 19, 2, 4_500)),
        Ok(0)
    );
}

// A step said slower that becomes slower still is said again, in words that give the level said before and the
// observation that said it, and the work that merged the commit of the further rise. Fails where the further rise is
// not said, or where it is told as a first one, against a history of earlier runs that never was.
#[test]
fn a_further_rise_past_what_was_said_is_said_again_with_the_observation_that_said_it() {
    let mut h = H::with(vec![timed()]);
    let (_, merged) = h.add_let_on(new_item("Merged", &[], "timed"));
    let now = h.now();
    let usual = nightly(1, 0, 19, None, &[("carry", 1_000)]);
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, usual), Ok(0));
    let slow = nightly(2, 19, 2, None, &[("carry", 3_000)]);
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, slow), Ok(1));
    let first = h.reader.engine_observations().expect("read")[0].number;
    let slower = nightly(3, 21, 2, Some(merged.0), &[("carry", 6_000)]);
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, slower), Ok(1));
    let kept = h.reader.engine_observations().expect("read");
    let further = kept.iter().find(|o| o.number != first).expect("the further rise");
    assert_eq!(further.project.as_deref(), Some(PROJECT));
    assert_eq!(further.engine_work, Some(merged));
    let title = further.title.as_deref().unwrap_or_default();
    assert!(title.contains("slower again"), "{title}");
    // The level said before, three seconds, the level before that rise, one second, and the level now.
    let text = &further.text;
    assert!(text.contains(&format!("O{first}")), "{text}");
    assert!(text.contains(&format!("the work {merged} merged")), "{text}");
    for figure in ["3.000 s", "1.000 s", "6.000 s", "c021"] {
        assert!(text.contains(figure), "{figure}: {text}");
    }
}

// The readings of one nightly run that find one step slower on two processors say it once, and to the project measured;
// where the second processor measured a further rise past the first's, that is said too, with the number of the
// observation just added for the first. Fails where each processor is said on its own, where the one judged second does
// not heed the first, or where it cannot name it.
#[test]
fn a_nightly_run_that_measures_one_rise_on_two_processors_says_it_once() {
    for (on_other, added) in [(4_000, 1), (8_000, 2)] {
        let mut h = H::with(vec![timed()]);
        let (_, _greet) = h.add_let_on(new_item("Greet", &[], "timed"));
        let two = |mut run: store::MainReadings, millis: u64| {
            for reading in &mut run.readings {
                let mut other = reading.steps[0].clone();
                other.machine = Some("other".to_string());
                other.millis = millis;
                reading.steps.push(other);
            }
            run
        };
        let now = h.now();
        let usual = two(nightly(1, 0, 24, None, &[("carry", 1_000)]), 1_000);
        assert_eq!(h.dm().keep_main_readings(now, ENGINE, usual), Ok(0));
        let slow = two(nightly(2, 24, 3, None, &[("carry", 4_000)]), on_other);
        assert_eq!(h.dm().keep_main_readings(now, ENGINE, slow), Ok(added));
        let mut kept = h.reader.engine_observations().expect("the observations are read");
        kept.sort_by_key(|o| o.number);
        assert!(kept.iter().all(|o| o.project.as_deref() == Some(PROJECT)));
        if let [first, further] = kept.as_slice() {
            let number = format!("O{} ", first.number);
            assert!(further.text.contains(&number), "{}", further.text);
        }
    }
}

/// The work of each observation the engine added that `wait` lists, in the order it lists them.
pub(super) fn observed_works(h: &H) -> Vec<Option<WorkNumber>> {
    (h.d().attention().expect("the driver answers").into_iter())
        .filter_map(|line| match line.heed {
            Heed::Observed { work, .. } => Some(work),
            _ => None,
        })
        .collect()
}

/// A run of a nightly workflow that measured the commits `c<from>` and the `groups - 1` after it, in the order of their
/// numbers, at the cost of these milliseconds for each unit named; the first is merged by the work `merged`. `run` is
/// the number of the run.
fn nightly(run: u64, from: u64, groups: u64, merged: Option<u64>, steps: &[(&str, u64)]) -> store::MainReadings {
    let reading = |n: u64| Reading {
        asking: format!("nightly/{run}"),
        source: work::Source::Nightly,
        commit: format!("c{n:03}"),
        workflow: "whole-rebuild.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: Some(work::timed::Base {
            commit: format!("c{n:03}"),
            time: n,
            work: merged.filter(|_| n == from),
        }),
        steps: (steps.iter())
            .map(|(unit, millis)| work::timed::Step {
                command: "whole-rebuild".to_string(),
                step: "compiling".to_string(),
                unit: unit.to_string(),
                machine: Some("m".to_string()),
                millis: *millis,
                job: Some("job".to_string()),
                job_passed: Some(true),
                status: None,
            })
            .collect(),
        jobs: Vec::new(),
        tests: Vec::new(),
        run: None,
        picked: None,
        measured_slice: None,
    };
    store::MainReadings {
        project: PROJECT.to_string(),
        workflow: "whole-rebuild.yml".to_string(),
        run,
        readings: (from..from + groups).map(reading).collect(),
    }
}

// The steps a nightly workflow measured at commits of main are kept, judged by the history of the same step as the steps of
// a fast run are, and a step that became slower from a commit is said once, in an observation of the work whose merge made
// the commit: more readings after it, and the same run read again, say it no more. Fails where the readings are not
// judged, where the step is said twice, or where the observation is of a work other than the one that merged the commit.
#[test]
fn a_step_a_nightly_run_measured_slower_from_a_commit_is_said_once_for_the_work_that_merged_it() {
    let mut h = H::with(vec![timed()]);
    let (_, _greet) = h.add_let_on(new_item("Greet", &[], "timed"));
    let (_, merged) = h.add_let_on(new_item("Merged", &[], "timed"));
    let now = h.now();
    let usual = nightly(1, 0, 24, None, &[("carry", 1_000)]);
    assert_eq!(
        h.dm().keep_main_readings(now, ENGINE, usual),
        Ok(0),
        "nothing is slower yet"
    );
    let slow = nightly(2, 24, 3, Some(merged.0), &[("carry", 4_000)]);
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, slow.clone()), Ok(1));
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].engine_work, Some(merged));
    assert!(
        kept[0].text.contains("c024") && kept[0].text.contains("whole-rebuild") && kept[0].text.contains("carry"),
        "{}",
        kept[0].text
    );
    // The same run read again keeps nothing and says nothing; more readings on the slow commits say it no more.
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, slow), Ok(0));
    let more = nightly(3, 27, 2, None, &[("carry", 4_000)]);
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, more), Ok(0));
    assert_eq!(h.reader.engine_observations().expect("read").len(), 1);
}

// The readings of main the store holds are loaded as the engine starts, and are the history of what a run read after it
// adds: a step that was steady in the readings kept before the engine started again, and rose in a run read after, is
// said. Fails where the readings are not loaded, as one run of three commits is no history to judge by.
#[test]
fn the_readings_of_main_kept_before_the_engine_started_again_are_the_history_of_the_next_run() {
    let mut h = H::with(vec![timed()]);
    let (_, _greet) = h.add_let_on(new_item("Greet", &[], "timed"));
    let now = h.now();
    let usual = nightly(1, 0, 24, None, &[("carry", 1_000)]);
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, usual), Ok(0));
    h.restart();
    let now = h.now();
    let slow = nightly(2, 24, 3, None, &[("carry", 4_000)]);
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, slow.clone()), Ok(1));
    // And the step said before it started again is not said after another start.
    h.restart();
    let now = h.now();
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, slow), Ok(0));
    assert_eq!(h.reader.engine_observations().expect("read").len(), 1);
}

// A step slower from a commit no work merged is said with no work, and `wait` lists it all the same: the observation says
// a step became slower, and is the engine's though it names no work. Fails where `wait` lists only the observations that
// name a work.
#[test]
fn a_step_a_nightly_run_measured_slower_from_a_commit_no_work_merged_is_listed_by_wait_with_no_work() {
    let mut h = H::with(vec![timed()]);
    let (_, _greet) = h.add_let_on(new_item("Greet", &[], "timed"));
    let now = h.now();
    assert_eq!(
        h.dm()
            .keep_main_readings(now, ENGINE, nightly(1, 0, 24, None, &[("carry", 1_000)])),
        Ok(0)
    );
    assert_eq!(observed_works(&h), Vec::<Option<WorkNumber>>::new());
    let slow = nightly(2, 24, 3, None, &[("carry", 4_000)]);
    assert_eq!(h.dm().keep_main_readings(now, ENGINE, slow), Ok(1));
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept[0].engine_work, None);
    assert_eq!(observed_works(&h), [None]);
}

// Reference: the schema's words (db/schema.sql, `nightly_lists`): the list of the tests a whole nightly run ran, said to the
// driver, is kept in the store once however often it is said, and the run is known as kept to an engine that starts
// again. Fails where the driver does not hand the list to the store, or where the run is kept twice or under another
// project or workflow.
#[test]
fn the_list_of_the_tests_a_nightly_run_ran_is_kept_once_however_often_it_is_said() {
    let mut h = H::with(vec![timed()]);
    let list = store::NightlyList {
        project: PROJECT.to_string(),
        workflow: "nightly.yml".to_string(),
        run: 7,
        head: "a".repeat(40),
        run_at: Some(1_000),
        tests: vec![store::Listed {
            unit: "carry::all".to_string(),
            name: "a_test".to_string(),
            outcome: store::ListedOutcome::Passed,
            millis: Some(5),
            machine: None,
        }],
    };
    assert_eq!(h.dm().keep_nightly_list(list.clone()), Ok(()));
    assert_eq!(h.dm().keep_nightly_list(list), Ok(()));
    let kept = h.reader.nightly_runs_listed().expect("the runs are read");
    assert_eq!(
        kept,
        std::collections::BTreeMap::from([(
            (PROJECT.to_string(), "nightly.yml".to_string()),
            std::collections::BTreeSet::from([7u64])
        )])
    );
}

/// The policy where a history of this many values gives a line.
fn judging_by<const SAMPLES: usize>() -> driver::Policy {
    driver::Policy {
        samples: SAMPLES,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some("opus".to_string())),
        changed: None,
        warm: Default::default(),
    }
}

// The number of values the installation judges by can change while the engine runs, and what is kept of the merged
// checks was built for the old one: once settings with another number are put in force, what the driver gives follows
// the new number. Reference: the line of the latest slowest tests, as `driver::history::line` draws it from the times
// given here, and the number of checks a suite and a standing take. Fails where the checks, their suites or what they
// say stay as they were made for the number before.
#[test]
fn a_changed_number_of_values_judges_the_kept_checks_by_the_new_one() {
    let mut h = H::with_policy(vec![timed()], SLOTS, Some(judging_by::<2>));
    let mut latest_first = Vec::new();
    for n in 1..=3u64 {
        let (_, work) = h.add_let_on(new_item(&format!("Merged {n}"), &[], "timed"));
        let mut full = reading(&format!("run/{n}"));
        full.source = work::Source::Full;
        full.tests[0].millis = Some(100 * n);
        full.tests[0].machine = Some(work::timed::MachineName::of("m"));
        h.on(work, Event::Timed { reading: full });
        h.hands_in(work, &[("text", None)]);
        h.hands_in(work, &[("merged", None)]);
        latest_first.insert(0, (100 * n) as f64);
    }
    let (_, going) = h.add_let_on(new_item("Going", &[], "timed"));
    let pick: [fn() -> driver::Policy; 6] = [
        judging_by::<2>,
        judging_by::<3>,
        judging_by::<1>,
        judging_by::<4>,
        judging_by::<0>,
        judging_by::<2>,
    ];
    for policy in pick {
        let samples = policy().samples;
        let now = h.now();
        let applied = driver::Applied {
            text: format!("samples = {samples}"),
            policy: Some(policy()),
            slots: slots_of(SLOTS),
            children: None,
            root_level: None,
            run_pages: Default::default(),
        };
        h.dm()
            .apply_settings(now, applied)
            .expect("the settings are put in force");

        let line = (samples > 0 && samples <= latest_first.len())
            .then(|| driver::history::line(&latest_first[..samples]))
            .flatten();
        assert_eq!(h.d().test_time(going), line, "judged by {samples}");
        let suites = h.d().suites(going);
        assert_eq!(suites.samples, samples, "judged by {samples}");
        assert_eq!(
            suites.of.iter().map(|suite| suite.checks).collect::<Vec<_>>(),
            // The latest samples + 1 of the three, and no suite where no number is asked for.
            (samples > 0)
                .then(|| latest_first.len().min(samples + 1))
                .into_iter()
                .collect::<Vec<_>>(),
            "judged by {samples}"
        );
        let standing = h.d().tested()[0].machines[0].standing.clone();
        assert_eq!(
            standing != driver::timed::LatestStanding::TooFew,
            // The latest check is judged against those before it, of which there are two.
            samples > 0 && samples <= 2,
            "judged by {samples}: {standing:?}"
        );
    }
}
