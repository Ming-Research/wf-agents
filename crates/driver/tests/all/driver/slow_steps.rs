//! The steps of the fast runs, and of the readings of main a nightly workflow made, that became slower, judged by the history of the same step on the same machine: runs are
//! grouped by the commit of main they stood on, a group's value is the median of its runs, and a step is slower from
//! the earliest group from which every group, two at least, is past the line of the groups before it. The expectations
//! come from that rule as the plan and the decision state it (19 groups before, the median of a group, the fast runs
//! alone, one name for a rise however it is looked at) and from the definition of a median, never from the code's own
//! output.

use driver::timed::{self, StepSlower};
use work::timed::{Base, Reading, Source, Step};

/// A run of `source` that stood on the commit `commit` of main, made at `time`, whose step `compiling` of the unit
/// `unit` took `millis` on the machine `m`.
fn run(source: Source, commit: &str, time: u64, unit: &str, millis: u64) -> Reading {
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
        }],
        jobs: Vec::new(),
        tests: Vec::new(),
        picked: None,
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
