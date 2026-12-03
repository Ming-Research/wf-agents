//! The steps of the fast runs that became slower, judged by the history of the same step on the same machine: runs are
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
        settled_millis: None,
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
