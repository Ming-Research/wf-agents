//! A cell that gathers what runs it (decision a-cell-may-gather-what-runs-it): the engine records that its gathering is
//! long enough once the earliest version gathered has waited as long as the cell's file says, at the first thing taken
//! from then on, and the cell then runs; a version that brings the cell's count up runs it at once, with nothing
//! recorded.

use decide::{Decision, Waited};
use engine::gathered_until;

use super::*;

/// How long the writer of [`gathering`] gathers at most: ten minutes.
const WAIT: u64 = 600_000;

/// A work on the judged flow, its writer gathering what the outside writes of `main` until three versions are new or
/// the earliest has waited ten minutes.
fn gathering() -> W {
    let mut source = judged_source();
    let write = source.cells.get_mut("write").expect("the judged flow has a writer");
    write.push_str("\n[gathers]\ndata = [\"main\"]\nwait = \"10m\"\nversions = 3\n");
    W {
        flow: compile(&source, &has(&["main"])).expect("the definition compiles"),
        work: Work::default(),
        clock: START,
    }
}

/// The outside writes a new head of main.
fn main_moves() -> Event {
    wrote("main", Outsider::Outside, true, None)
}

// The write waits, and the engine says when it will have gathered long enough: the time of the write and ten minutes.
// A look before then runs nothing and records nothing; the look at that time records the finding once and begins the
// writer's round. Fails where the engine runs the writer at the write, never records the finding, or runs it early.
#[test]
fn the_engine_runs_a_gathering_cell_once_its_earliest_version_has_waited_as_long_as_its_file_says() {
    let mut w = gathering();
    let came = w.clock;
    let (effects, first) = w.on_and_place(main_moves());
    assert!(effects.is_empty(), "the write began something: {effects:?}");
    let waits = Decision::Wait {
        at: "write".into(),
        on: vec![Waited::Gathering {
            since: first,
            gathered: 1,
        }],
    };
    assert_eq!(w.decision(), waits);
    assert_eq!(gathered_until(&w.flow, &w.work), Some(Time(came + WAIT)));

    w.clock = came + WAIT - 1;
    let effects = w.on(Event::Look);
    assert!(
        effects.is_empty(),
        "a look before the time began something: {effects:?}"
    );
    assert!(w.work.records.gathered.is_empty());

    w.clock = came + WAIT;
    let effects = w.on(Event::Look);
    let (_, cell, number, _) = round(&effects);
    assert_eq!((cell.as_str(), number), ("write", 1));
    let found: Vec<&str> = w.work.records.gathered.iter().map(|g| g.cell.as_str()).collect();
    assert_eq!(found, vec!["write"]);
    assert_eq!(gathered_until(&w.flow, &w.work), None);
}

// The third version begins the writer's round in the step that takes it, and nothing is recorded of a gathering. Fails
// where the count is not read, or the engine records a finding it did not make.
#[test]
fn the_version_that_brings_the_count_up_begins_the_round_at_once_with_no_finding() {
    let mut w = gathering();
    assert!(w.on(main_moves()).is_empty());
    assert!(w.on(main_moves()).is_empty());
    let effects = w.on(main_moves());
    let (_, cell, ..) = round(&effects);
    assert_eq!(cell, "write");
    assert!(w.work.records.gathered.is_empty());
}

// A pause holds a run for what the cell gathers, as it holds every run but one for the owner's words to the cell
// (decision a-paused-work-holds-an-answer-and-answers-messages): a look after the gathering's time, while the work is
// paused, records no finding and begins nothing. Once the owner lets the work on, the step that takes it finds the
// gathering long enough, as its time has passed, and begins the writer's round there, with no look needed. Fails where
// the engine records a finding while paused, or loses the gathering's time over the pause.
#[test]
fn a_pause_over_the_gathering_s_time_holds_the_finding_and_letting_on_runs_the_cell() {
    let mut w = gathering();
    let came = w.clock;
    assert!(w.on(main_moves()).is_empty());
    let paused = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    assert!(w.on(paused).is_empty());

    w.clock = came + WAIT + 1_000;
    let effects = w.on(Event::Look);
    assert!(effects.is_empty(), "a look while paused began something: {effects:?}");
    assert!(
        w.work.records.gathered.is_empty(),
        "a finding was recorded while paused"
    );

    let effects = w.on(Event::Resumed);
    let (_, cell, number, _) = round(&effects);
    assert_eq!((cell.as_str(), number), ("write", 1));
    let found: Vec<&str> = w.work.records.gathered.iter().map(|g| g.cell.as_str()).collect();
    assert_eq!(found, vec!["write"]);
}
