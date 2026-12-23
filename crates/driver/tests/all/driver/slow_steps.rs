//! The steps of the fast runs, and of the readings of main a nightly workflow made, that became slower, judged by the
//! history of the same step on the same machine: runs are grouped by the commit of main they stood on, a group's value
//! is the median of its runs, and a step is slower from the earliest group from which every group, two at least, is
//! past the line of the groups before it, drawn from their medians and from every run of them, whichever is larger. The
//! expectations come from that rule as the plan and the decision state it (19 groups before, the median of a group, the
//! fast runs alone, one name for a rise however it is looked at) and from the definition of a median, never from the
//! code's own output; the recorded runs are the engine's own, read from its store.

use driver::timed::{self, StepSlower};
use work::timed::{Base, Job, Reading, Source, Status, Step};

/// The job `test` of a run, which passed or not as `passed` says.
fn job(passed: Option<bool>) -> Job {
    Job {
        name: "test".to_string(),
        millis: None,
        queued_millis: None,
        passed,
        named_check: false,
        machine: None,
        runner: None,
        created_at: None,
        failed_step: None,
        cut_off: false,
        stopped_step: None,
    }
}

/// A run of `source` that stood on the commit `commit` of main, made at `time`, whose step `compiling` of the unit
/// `unit` took `millis` on the machine `m`, in the job `test`, which passed. A reading of a nightly run has no jobs of its
/// own, and its step says its job's result; the run of a workflow has the job, which says it.
fn run(source: Source, commit: &str, time: u64, unit: &str, millis: u64) -> Reading {
    let nightly = source == Source::Nightly;
    Reading {
        asking: "call/1".to_string(),
        source,
        commit: "c".to_string(),
        workflow: "fast.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: Some(Base {
            commit: commit.to_string(),
            time,
            work: Some(time),
        }),
        steps: vec![Step {
            command: "rust".to_string(),
            step: "compiling".to_string(),
            unit: unit.to_string(),
            machine: Some("m".to_string()),
            millis,
            job: Some("test".to_string()),
            job_passed: nightly.then_some(true),
            status: None,
        }],
        jobs: if nightly { Vec::new() } else { vec![job(Some(true))] },
        tests: Vec::new(),
        run: None,
        picked: None,
        measured_slice: None,
    }
}

/// `groups` commits `c000`, `c001`, ... of main, each made at its number, each with `runs` runs: the first `usual`
/// commits took `1000 + n % 3` milliseconds, the others `4000 + n % 3`.
fn series(source: Source, usual: u64, groups: u64, runs: usize) -> Vec<Reading> {
    let mut readings = Vec::new();
    for n in 0..groups {
        let took = if n < usual { 1_000 } else { 4_000 } + n % 3;
        for _ in 0..runs {
            readings.push(run(source, &format!("c{n:03}"), n, "carry", took));
        }
    }
    readings
}

fn slower(readings: &[Reading]) -> Vec<StepSlower> {
    timed::steps_slower(readings.iter().map(|r| (Some("p"), r)), None)
}

// A group stands for its commit by the median of its runs, so that one run slowed by a busy machine does not make a
// commit slow; the median of five runs where one is nine times the usual is the usual.
#[test]
fn one_slow_run_among_the_runs_of_a_commit_does_not_make_the_commit_slow() {
    let mut readings = series(Source::Fast, 40, 40, 5);
    // The first of the five runs of each of the last four commits is the slow one.
    for n in 36..40 {
        readings[n * 5].steps[0].millis = 9_000;
    }
    assert_eq!(slower(&readings), Vec::new());
}

// The fast runs alone are the history: the same step of a full run, or of a host's own command, is another measure that
// the plan leaves out. Full and command runs that rose from the 26th commit, four to a commit against the fast runs'
// two that did not, would put the median of the commits up if they were counted.
#[test]
fn the_runs_of_the_full_workflows_and_of_a_host_command_are_not_in_the_history() {
    let mut readings = series(Source::Fast, 40, 40, 2);
    for source in [Source::Full, Source::Command] {
        readings.extend(series(source, 25, 40, 4));
    }
    assert_eq!(slower(&readings), Vec::new());
}

// The run of the checks a project runs first, which a round of the check before a merge asks for beside its full
// workflows, is a run of the fast workflow, and its steps are those steps: a rise in such runs alone is named, as one in
// the runs `run_tests` asked for is. Fails where the history takes the requests of `run_tests` alone.
#[test]
fn the_runs_of_the_first_checks_are_in_the_history_of_the_fast_runs() {
    let named = slower(&series(Source::First, 25, 28, 3));
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].base, "c025");
}

// A rise is named the same however the runs are given: the commits are put in order by when they were made, and a
// group's median does not depend on the order of its runs.
#[test]
fn a_rise_is_named_at_the_same_commit_whatever_the_order_the_runs_are_given_in() {
    let mut readings = series(Source::Fast, 25, 28, 3);
    let forward = slower(&readings);
    assert_eq!(forward.len(), 1, "{forward:?}");
    assert_eq!(forward[0].base, "c025");
    readings.reverse();
    assert_eq!(slower(&readings), forward);
    readings.rotate_left(17);
    assert_eq!(slower(&readings), forward);
}

// The rise keeps its name while the runs after it come in, up to the history the judgment reads: the engine says each
// (commit, step) once, so a name that moved with every new commit would say the same rise again and again.
#[test]
fn a_rise_keeps_the_commit_it_is_named_at_as_the_commits_after_it_come_in() {
    for groups in [27, 28, 60, 120, 200] {
        let named = slower(&series(Source::Fast, 25, groups, 2));
        assert_eq!(named.len(), 1, "with {groups} commits: {named:?}");
        assert_eq!(named[0].base, "c025", "with {groups} commits");
        assert_eq!(named[0].before.round(), 1_001.0, "with {groups} commits");
    }
}

// A step that rose for two commits and went back is not slower: it is named only where every group from it on is past
// the line, which the groups that went back are not.
#[test]
fn a_rise_that_went_back_to_the_usual_is_not_named() {
    let mut readings = series(Source::Fast, 25, 27, 2);
    for n in 27..40u64 {
        for _ in 0..2 {
            readings.push(run(Source::Fast, &format!("c{n:03}"), n, "carry", 1_000 + n % 3));
        }
    }
    assert_eq!(slower(&readings), Vec::new());
}

// Each unit of a step is judged by its own history: a unit that rose is named, the unit beside it that did not is not,
// though its runs are in the same requests.
#[test]
fn only_the_unit_that_rose_is_named_where_two_units_are_in_the_same_runs() {
    let mut readings = series(Source::Fast, 25, 28, 2);
    for n in 0..28u64 {
        for _ in 0..2 {
            readings.push(run(Source::Fast, &format!("c{n:03}"), n, "low", 500 + n % 2));
        }
    }
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].unit, "carry");
}

/// A reading of main that a nightly workflow made at the commit `c<n>`, made at `n`: its step `compiling` of the unit
/// `carry`, of the command `whole-rebuild`, took `millis` on the machine `m`.
fn at_commit(n: u64, millis: u64) -> Reading {
    let mut reading = run(Source::Nightly, &format!("c{n:03}"), n, "carry", millis);
    reading.asking = "nightly/1".to_string();
    reading.commit = format!("c{n:03}");
    reading.workflow = "whole-rebuild.yml".to_string();
    reading.steps[0].command = "whole-rebuild".to_string();
    reading
}

/// The commits `c000` to `c<n - 1>` of main, a reading each: what each took is given by `took`.
fn readings_of_main(commits: u64, took: impl Fn(u64) -> u64) -> Vec<Reading> {
    (0..commits).map(|n| at_commit(n, took(n))).collect()
}

// A reading of main is a run like another: the same line, the same groups, the same run of two. A step that took 1,000
// to 1,010 milliseconds, as the reading of a commit swings by a hundredth, and took 1,100 from the commit `c040` on,
// ten times the swing, is slower from that commit, which is the earliest the rule can name; said when the second
// reading past the line is in. Fails where a nightly reading is left out of the history, or is judged on another line.
#[test]
fn a_jump_of_ten_times_the_swing_of_a_reading_of_main_is_named_at_its_commit() {
    let readings = readings_of_main(42, |n| {
        if n < 40 {
            1_000 + (n % 3) * 5
        } else {
            1_100 + (n % 3) * 5
        }
    });
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(
        (named[0].base.as_str(), named[0].command.as_str()),
        ("c040", "whole-rebuild")
    );
    assert_eq!(named[0].work, Some(40), "the work the commit's message names");
    // Said at the first reading past the line, and not before the second is in.
    assert_eq!(slower(&readings[..41]), Vec::new());
}

// A step that grows by a little at each commit after a steady stretch is named from the commit it began to grow at, once:
// the history before it gives a line that the first grown commit is past, and every one after it. Fails where the line
// is drawn from the commits after it as well, which would name the growth late or not at all.
#[test]
fn a_growth_that_begins_after_a_steady_stretch_of_readings_of_main_is_named_from_where_it_began() {
    let steady = 40;
    let readings = readings_of_main(60, |n| {
        if n < steady {
            1_000 + n % 3
        } else {
            (1_000.0 * 1.006f64.powi((n - steady + 1) as i32)) as u64
        }
    });
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].base, "c040");
}

// The rule judges a step by the history of that step: a growth that runs through the whole of the history is its own
// history, and is not named however far it has gone. This is how the rule is, and the plan says so: what shows it is
// the readings, which the engine keeps.
#[test]
fn a_growth_that_runs_through_the_whole_history_of_readings_of_main_is_not_named() {
    let readings = readings_of_main(60, |n| (1_000.0 * 1.02f64.powi(n as i32)) as u64);
    assert_eq!(slower(&readings), Vec::new());
}

// Readings of main and fast runs are judged together by their project, machine, command, step and unit: those of another
// command share no history. A rise in the whole rebuild is named though the fast runs of the compile of the same crate
// stayed where they were, and the fast runs are not named for what the nightly readings did.
#[test]
fn readings_of_main_and_fast_runs_of_other_commands_share_no_history() {
    let mut readings = series(Source::Fast, 60, 60, 1);
    readings.extend(readings_of_main(60, |n| {
        if n < 40 {
            1_000 + (n % 3) * 5
        } else {
            1_100 + (n % 3) * 5
        }
    }));
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(
        (named[0].command.as_str(), named[0].base.as_str()),
        ("whole-rebuild", "c040")
    );
}

#[test]
fn another_project_or_step_name_cannot_supply_a_steps_history() {
    let readings = series(Source::Fast, 19, 21, 1);
    let (before, after) = readings.split_at(19);
    let judged = |project, recent: &[Reading]| {
        timed::steps_slower(
            before
                .iter()
                .map(|reading| (Some("p"), reading))
                .chain(recent.iter().map(|reading| (Some(project), reading))),
            None,
        )
    };
    let same = judged("p", after);
    let [rise] = same.as_slice() else {
        panic!("the step rose at c019: {same:?}");
    };
    assert_eq!((rise.project.as_deref(), rise.base.as_str()), (Some("p"), "c019"));
    assert!(judged("q", after).is_empty());

    let mut other_step = after.to_vec();
    for reading in &mut other_step {
        reading.steps[0].step = "linking".to_string();
    }
    assert!(judged("p", &other_step).is_empty());
}

// What a run adds to the history can change only the steps it has: a reading of main is judged on its own steps, as a
// fast run is, so that a step of a unit it has none of is not named by it. Fails where every step of the history is
// judged each time.
#[test]
fn a_reading_of_main_is_judged_on_the_steps_it_has_alone() {
    let mut readings = readings_of_main(42, |n| {
        if n < 40 {
            1_000 + (n % 3) * 5
        } else {
            1_100 + (n % 3) * 5
        }
    });
    let mut other = at_commit(41, 1_000);
    other.steps[0].unit = "store".to_string();
    assert_eq!(
        timed::steps_slower(readings.iter().map(|r| (Some("p"), r)), Some((Some("p"), &other))),
        Vec::new(),
        "the steps of the unit store have no history"
    );
    readings.push(other);
    let own = at_commit(41, 1_100);
    assert_eq!(
        timed::steps_slower(readings.iter().map(|r| (Some("p"), r)), Some((Some("p"), &own))).len(),
        1
    );
}

/// `groups` commits `c000`, `c001`, ... of main, five runs each, whose runs swing as a busy machine's do: the usual
/// commits took 300, 700, 1,000, 1,400 and 1,800 milliseconds, the commits from `rises` on took the five of `then`, whose
/// middle one is the median of a commit's runs.
fn swinging(groups: u64, rises: u64, then: [u64; 5]) -> Vec<Reading> {
    let mut readings = Vec::new();
    for n in 0..groups {
        let runs = if n < rises {
            [300, 700, 1_000, 1_400, 1_800]
        } else {
            then
        };
        for took in runs {
            readings.push(run(Source::Fast, &format!("c{n:03}"), n, "carry", took + n % 3));
        }
    }
    readings
}

// A rise of the commits' medians that a single run reaches on the usual commits is no slower step: the median of the
// runs of a commit moved from 1,000 to 1,150 milliseconds, where runs of 1,800 went before. Fails where the line is
// drawn from the commits' medians alone, which stand within a few milliseconds of each other and put the line at 1,000.
#[test]
fn a_rise_of_the_medians_inside_the_swing_of_a_single_run_is_not_named() {
    assert_eq!(slower(&swinging(34, 30, [300, 700, 1_150, 1_400, 1_800])), Vec::new());
}

// A rise past the swing of a single run is named, at the commit it began at, with the line of the runs before it: the
// line is `2 * 1,800 - 1,000` there, past the median of the commits, so that it is not the commits' own. Fails where
// the line of the runs keeps a rise from being named whatever its size.
#[test]
fn a_rise_of_the_medians_past_the_swing_of_a_single_run_is_named_with_the_line_of_the_runs() {
    let named = slower(&swinging(34, 30, [2_600, 2_800, 3_000, 3_200, 3_400]));
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].base, "c030");
    assert_eq!(named[0].before.round(), 1_001.0);
    assert!(named[0].line > 2_500.0 && named[0].line < named[0].after, "{named:?}");
}

// A small rise inside the swing, which is no slower step, does not take the name of the jump after it: the jump is
// named at the commit it began at. Fails where the commits' medians alone draw the line: the small rise, past that
// line, is named in the jump's place, as every group after it is past the line too.
#[test]
fn a_jump_after_a_rise_inside_the_swing_is_named_at_the_jump() {
    let mut readings = swinging(40, 30, [300, 700, 1_150, 1_400, 1_800]);
    for n in 40..46u64 {
        for took in [2_600, 2_800, 3_000, 3_200, 3_400] {
            readings.push(run(Source::Fast, &format!("c{n:03}"), n, "carry", took + n % 3));
        }
    }
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].base, "c040");
}

/// The runs the engine recorded of two steps of one machine, each in the order it was kept: the step `format` of the
/// command `lint` and the step `linking` of the command `rust` for the unit `driver all`, each run with the commit of
/// main it stood on, the order the runs came in and the milliseconds it took, as the rows of
/// `slow_steps_recorded.csv`, in the order of the commits.
fn recorded(step: &str) -> Vec<(String, u64, u64)> {
    include_str!("slow_steps_recorded.csv")
        .lines()
        .skip(1)
        .filter_map(|row| {
            let mut cells = row.split(',');
            let (name, commit) = (cells.next()?, cells.next()?);
            let reading: u64 = cells.next()?.parse().ok()?;
            let millis: u64 = cells.next()?.parse().ok()?;
            (name == step).then(|| (commit.to_string(), reading, millis))
        })
        .collect()
}

// The steps of the engine's own records that it said were slower, three times in a day, on runs that swung from 25 to
// 2,897 milliseconds on one commit: the format of the lint, from `c56d4fd66` and from `643b205cf`, and the linking of
// `driver all`, from `9bda2ed16`, where the median of the commits went from 0.4 s to 0.4 s with a line at 0.4 s. Each
// run is given as the engine gets it, in the order the runs came, to be judged on its own steps, and none of the three is
// said. Fails where the commits' medians alone draw the line: it says each of them, at the figures of the three
// observations.
#[test]
fn the_steps_the_engine_said_slower_in_error_on_its_own_records_are_not_said() {
    for (step, command, unit) in [("format", "lint", ""), ("linking", "rust", "driver all")] {
        let runs = recorded(step);
        assert!(runs.len() > 100, "{step}: {} runs", runs.len());
        // The commits of main in the order of the file, as the time each was made at.
        let mut commits: Vec<&str> = Vec::new();
        for (commit, _, _) in &runs {
            if !commits.contains(&commit.as_str()) {
                commits.push(commit);
            }
        }
        let mut by_arrival: Vec<(u64, Reading)> = (runs.iter())
            .map(|(commit, reading, millis)| {
                let time = commits.iter().position(|c| c == commit).expect("a commit") as u64;
                let mut one = run(Source::Fast, commit, time, unit, *millis);
                one.steps[0].command = command.to_string();
                one.steps[0].step = step.to_string();
                (*reading, one)
            })
            .collect();
        by_arrival.sort_by_key(|(reading, _)| *reading);
        for at in 0..by_arrival.len() {
            let kept: Vec<&Reading> = by_arrival[..=at].iter().map(|(_, one)| one).collect();
            let named = timed::steps_slower(kept.iter().map(|r| (Some("p"), *r)), Some((Some("p"), kept[at])));
            assert_eq!(named, Vec::new(), "{step}: after the run {}", by_arrival[at].0);
        }
    }
}

// A step said slower is told to the architect in figures that show the difference: the median before, the median since
// and the line are given to the millisecond, so that 0.359, 0.424 and 0.413 do not all read 0.4. Fails where seconds
// are given to a tenth.
#[test]
fn a_step_said_slower_gives_its_seconds_to_the_millisecond() {
    let words = flow::agents::ObservedWords {
        slower_title: "slower {step}".to_string(),
        slower_text: "before {before}, after {after}, line {line}".to_string(),
        slower_text_unowned: "before {before}, after {after}, line {line}".to_string(),
        ..Default::default()
    };
    let slower = StepSlower {
        project: None,
        base: "c040".to_string(),
        work: None,
        command: "rust".to_string(),
        step: "linking".to_string(),
        unit: "driver all".to_string(),
        machine: "m".to_string(),
        before: 359.0,
        after: 424.0,
        line: 413.0,
        groups: 2,
        used_runs: 0,
        used: Vec::new(),
        left_out_runs: 0,
        left_out: Vec::new(),
    };
    let (_, text) = timed::say_slower(&words, &slower, None);
    assert_eq!(text, "before 0.359, after 0.424, line 0.413");
}

/// The step of a run, marked as the job that reported it passed or not, and what the project said of the step: on the
/// reading's job where it has one, and on the step where it has none, as a reading of main.
fn marked(mut reading: Reading, job_passed: Option<bool>, status: Option<Status>) -> Reading {
    match reading.jobs.first_mut() {
        Some(job) => job.passed = job_passed,
        None => reading.steps[0].job_passed = job_passed,
    }
    reading.steps[0].status = status;
    reading
}

/// A run on the commit `n` of main that is run number `run` of GitHub, whose step took `millis` and whose job `job`
/// passed or not as `job_passed` says.
fn counted(n: u64, run: u64, millis: u64, job_passed: Option<bool>) -> Reading {
    let mut reading = marked(
        self::run(Source::Fast, &format!("c{n:03}"), n, "carry", millis),
        job_passed,
        None,
    );
    reading.run = Some(run);
    reading
}

// What a step took in a run whose job failed is the time it took to stop, not what it takes: two commits whose every run
// of the step was in a job that failed, at four times the usual, are no rise. Fails where such seconds are judged.
#[test]
fn seconds_of_a_step_in_a_job_that_failed_are_no_rise() {
    let mut readings = series(Source::Fast, 25, 27, 2);
    for (at, reading) in readings.iter_mut().enumerate() {
        if at / 2 >= 25 {
            *reading = marked(reading.clone(), Some(false), None);
        }
    }
    assert_eq!(slower(&readings), Vec::new());
}

// The recorded runs of O5245: a step that took 3.4 to 3.8 s for 25 commits, then at a commit one run whose job failed in
// 6.569 s, and at the next one that passed in 4.832 s. The failed run says nothing of the step, so the one run left, of
// one commit, is not a rise that lasts two. Fails where the failed run is one of the two.
#[test]
fn a_failed_run_and_a_passed_run_after_a_commit_are_not_two_commits_slower() {
    let mut readings: Vec<Reading> = (0..25)
        .map(|n| counted(n, n, 3_400 + (n % 5) * 100, Some(true)))
        .collect();
    readings.push(counted(25, 100, 6_569, Some(false)));
    readings.push(counted(26, 101, 4_832, Some(true)));
    assert_eq!(slower(&readings), Vec::new());
    // The same two runs, both of passed jobs, are a rise: the figures are past the line of a history of 3.4 to 3.8 s.
    readings[25] = marked(readings[25].clone(), Some(true), None);
    assert_eq!(slower(&readings).len(), 1, "{:?}", slower(&readings));
}

// A run whose job failed is no part of the history that draws the line either: a step that took 1 s, with a failed job
// at 9 s among the runs of three of its commits, then 4 s for two commits, is a rise. Fails where the 9 s lift the line
// past 4 s.
#[test]
fn runs_of_failed_jobs_do_not_lift_the_line_a_rise_is_judged_by() {
    let mut readings = Vec::new();
    for n in 0..27u64 {
        readings.push(counted(
            n,
            n * 10,
            if n < 25 { 1_000 + n % 3 } else { 4_000 },
            Some(true),
        ));
        if [3, 8, 13].contains(&n) {
            readings.push(counted(n, n * 10 + 1, 9_000, Some(false)));
        }
    }
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].base, "c025");
}

// A step of a job whose result is not known, as one cancelled or skipped, or one the record kept before the result was,
// is not judged: two commits of it at four times the usual are no rise.
#[test]
fn seconds_of_a_step_whose_job_result_is_not_known_are_no_rise() {
    let mut readings = series(Source::Fast, 25, 27, 2);
    for (at, reading) in readings.iter_mut().enumerate() {
        if at / 2 >= 25 {
            *reading = marked(reading.clone(), None, None);
        }
    }
    assert_eq!(slower(&readings), Vec::new());
}

// A rise that runs of failed jobs are mixed in with is named, from the commit it began at, with the commits it has been
// slower at, the runs judged, and the runs left out, each with its job and its result: how many there are, and the newest
// of them, at most eight, the oldest first. Fails where a failed run is judged, a count is wrong or the words lack them.
#[test]
fn a_rise_with_failed_runs_among_its_runs_is_named_with_the_runs_it_stood_on_and_those_left_out() {
    let mut readings: Vec<Reading> = (0..25).map(|n| counted(n, n * 100, 1_000, Some(true))).collect();
    for n in 25..30u64 {
        readings.push(counted(n, n * 100 + 1, 4_000, Some(true)));
        readings.push(counted(n, n * 100 + 2, 4_000, Some(true)));
        readings.push(counted(n, n * 100 + 3, 7_000, Some(false)));
    }
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    let one = &named[0];
    assert_eq!((one.base.as_str(), one.groups), ("c025", 5));
    assert_eq!((one.used_runs, one.left_out_runs), (10, 5));
    let said = |runs: &[timed::StepRun]| -> Vec<String> { runs.iter().map(|run| run.run.clone()).collect() };
    assert_eq!(
        said(&one.used),
        ["2601", "2602", "2701", "2702", "2801", "2802", "2901", "2902"]
    );
    assert_eq!(said(&one.left_out), ["2503", "2603", "2703", "2803", "2903"]);
    let words = flow::agents::ObservedWords {
        slower_title: "slower {step}".to_string(),
        slower_text: "{groups} commits; {used} judged: {used_runs}; {failed} left out: {failed_runs}".to_string(),
        slower_text_unowned: String::new(),
        ..Default::default()
    };
    let (_, text) = timed::say_slower(&words, one, Some(store::WorkNumber(1)));
    assert_eq!(
        text,
        "5 commits; 10 judged: 2601 (test: passed), 2602 (test: passed), 2701 (test: passed), 2702 (test: passed), \
         2801 (test: passed), 2802 (test: passed), 2901 (test: passed), 2902 (test: passed); 5 left out: \
         2503 (test: failed), 2603 (test: failed), 2703 (test: failed), 2803 (test: failed), 2903 (test: failed)"
    );
}

// Where the project says a step ended well, its seconds are judged whatever its job came to: the steps that ran to their
// end in a test job that failed at a test are the step's own. Two commits of such steps at four times the usual are a
// rise. Fails where the job that failed leaves them out.
#[test]
fn a_step_the_project_says_ended_well_is_judged_though_its_job_failed() {
    let mut readings = series(Source::Fast, 25, 27, 2);
    for (at, reading) in readings.iter_mut().enumerate() {
        if at / 2 >= 25 {
            *reading = marked(reading.clone(), Some(false), Some(Status::Ok));
        }
    }
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].base, "c025");
}

// Where the project says a step stopped, its seconds are not judged though its job passed: a step that is marked failed
// in a job that continued past it took the time it took to stop. Fails where the job that passed counts it.
#[test]
fn a_step_the_project_says_stopped_is_not_judged_though_its_job_passed() {
    let mut readings = series(Source::Fast, 25, 27, 2);
    for (at, reading) in readings.iter_mut().enumerate() {
        if at / 2 >= 25 {
            *reading = marked(reading.clone(), Some(true), Some(Status::Failed));
        }
    }
    assert_eq!(slower(&readings), Vec::new());
}

// A night's run whose job failed because one commit could not be measured has the rows of the others, which the script
// says ended well: they are readings of main, each a group, and the commit the project says stopped is no group. The rise
// is named from its first commit, over the five commits that were judged of the six it stood on. Fails where the job that
// failed leaves the commits out.
#[test]
fn the_commits_a_night_measured_are_judged_though_its_job_failed_and_one_that_stopped_is_not() {
    let mut readings = series(Source::Nightly, 25, 31, 1);
    for (at, reading) in readings.iter_mut().enumerate().skip(25) {
        let status = if at == 27 { Status::Failed } else { Status::Ok };
        *reading = marked(reading.clone(), Some(false), Some(status));
    }
    let named = slower(&readings);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!((named[0].base.as_str(), named[0].groups), ("c025", 5));
    assert_eq!(named[0].left_out_runs, 1);
}

// A step whose job is not among the jobs of its reading is of a job that ended neither in a pass nor a failure, or was not
// kept: its seconds are not judged. Two commits of such steps at four times the usual are no rise. Fails where a step is
// taken as of a job that passed because the reading's jobs passed.
#[test]
fn seconds_of_a_step_whose_job_is_not_among_the_jobs_of_its_reading_are_no_rise() {
    let mut readings = series(Source::Fast, 25, 27, 2);
    for (at, reading) in readings.iter_mut().enumerate() {
        if at / 2 >= 25 {
            reading.steps[0].job = Some("lost".to_string());
        }
    }
    assert_eq!(slower(&readings), Vec::new());
}

// A step kept before its job was named is of a job that is not known: it is judged only where every job of its reading
// passed, as any of them may have reported it. Two commits of such steps at four times the usual are a rise where the
// reading's jobs passed, and none where one failed.
#[test]
fn a_step_kept_with_no_job_name_is_judged_only_where_every_job_of_its_reading_passed() {
    let unnamed = |failing: bool| {
        let mut readings = series(Source::Fast, 25, 27, 2);
        for (at, reading) in readings.iter_mut().enumerate() {
            if at / 2 >= 25 {
                reading.steps[0].job = None;
                if failing {
                    reading.jobs.push(Job {
                        name: "lint".to_string(),
                        ..job(Some(false))
                    });
                }
            }
        }
        slower(&readings)
    };
    let named = unnamed(false);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].base, "c025");
    assert_eq!(unnamed(true), Vec::new());
}
