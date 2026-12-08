//! A run of a work that never ends whose round the run guard stopped twice is abandoned, unconsumed, so that its cell
//! runs again in a new session and the work goes on; the third such run of its cell in a row is not, and its work
//! pauses as any work whose round the guard stopped twice does (decision
//! a-never-ending-works-run-the-guard-stops-twice-is-abandoned).

use decide::{Ending, Room, decide_and_count, guard_abandons};

use super::*;

/// The round of the cell's open run that is under way ends as this says.
fn ends(w: &mut World, cell: &str, ended: Ending) {
    w.returns(cell);
    w.records
        .change_in_place(|r| r.returned.last_mut().expect("a round ended").ended = ended);
}

/// The round of the cell's open run that is under way ends, the run guard having stopped it.
fn stopped(w: &mut World, cell: &str) {
    ends(w, cell, Ending::Guarded);
}

/// The cell's next run, as the walk starts it, whose first round and the round after it the run guard stops: the run.
fn stopped_twice(w: &mut World, cell: &str) -> RunId {
    let run = w.start(cell);
    stopped(w, cell);
    w.go_on(cell);
    stopped(w, cell);
    run
}

// The first and second runs of a cell of a work that never ends, each stopped twice by the run guard, are abandoned for
// it, and the cell runs again from the same version, new to it; the third in a row is not, and pauses the work as any
// does. A run the guard stopped once is not abandoned. Fails where a run stopped twice is kept, paused, or where the
// third in a row goes round without end.
#[test]
fn a_never_ending_works_run_the_guard_stops_twice_is_abandoned_until_the_third_in_a_row() {
    let mut w = World::unending(vec![cell("a", &["p"], &["q"])]);
    let p = w.person_writes("p");
    let once = w.start("a");
    stopped(&mut w, "a");
    assert!(!guard_abandons(&w.flow, &w.records, once), "stopped once");
    w.go_on("a");
    stopped(&mut w, "a");
    assert!(guard_abandons(&w.flow, &w.records, once));
    assert_eq!(w.abandon(), Abandoning::Guarded);
    let second = stopped_twice(&mut w, "a");
    let started = (w.records.started.iter()).find(|s| s.run == second).expect("started");
    assert_eq!(
        started.basis.get(&BlockId::from("p")),
        Some(&Some(p)),
        "the same version, new to the cell"
    );
    assert_eq!(w.abandon(), Abandoning::Guarded);
    let third = stopped_twice(&mut w, "a");
    assert!(!guard_abandons(&w.flow, &w.records, third), "the third in a row");
    assert!(
        !matches!(w.decide(), Decision::Abandon { .. }),
        "the third run in a row is kept: {:?}",
        w.decide()
    );
}

// A run of the cell that finished, or a letting on of the work, between two runs abandoned for the guard starts the
// count anew; and a letting on after a run's two stops lets that run go on. Fails where the count goes on past either.
#[test]
fn a_finished_run_or_a_letting_on_starts_the_count_of_runs_abandoned_for_the_guard_anew() {
    let mut w = World::unending(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    stopped_twice(&mut w, "a");
    w.abandon();
    w.start("a");
    w.finish("a", &[("q", Matters)]);
    w.person_writes("p");
    stopped_twice(&mut w, "a");
    w.abandon();
    let after_finish = stopped_twice(&mut w, "a");
    assert!(
        guard_abandons(&w.flow, &w.records, after_finish),
        "two in a row since the finish"
    );
    w.abandon();
    w.pause();
    w.resume();
    let after_letting_on = stopped_twice(&mut w, "a");
    assert!(
        guard_abandons(&w.flow, &w.records, after_letting_on),
        "none in a row since the letting on"
    );
    w.abandon();
    let run = w.start("a");
    stopped(&mut w, "a");
    w.go_on("a");
    stopped(&mut w, "a");
    w.pause();
    w.resume();
    assert!(!guard_abandons(&w.flow, &w.records, run), "let on after its stops");
}

// A work whose flow ends is never abandoned for the guard: its run stopped twice stays, for the engine to pause it.
#[test]
fn a_run_of_a_work_that_ends_is_not_abandoned_for_the_guard() {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = stopped_twice(&mut w, "a");
    assert!(!guard_abandons(&w.flow, &w.records, run));
    assert!(!matches!(w.decide(), Decision::Abandon { .. }), "{:?}", w.decide());
}

/// How many entries the walk reads to decide a work that never ends whose cell ran this many runs, each finished and
/// each followed by a stop of every work as the engine starts again and Start all after it, and then one run whose round
/// the guard stopped twice.
fn read_to_abandon(finished: usize) -> u64 {
    let mut w = World::unending(vec![cell("a", &["p"], &["q"])]);
    for n in 0..finished {
        w.person_writes("p");
        w.start("a");
        w.finish("a", &[("q", Matters)]);
        w.engine_pauses_in_batch("the engine started again", n as u64);
        w.resume();
    }
    w.person_writes("p");
    stopped_twice(&mut w, "a");
    let (decision, read) = decide_and_count(&w.flow, &w.records, Room::FREE);
    assert!(
        matches!(
            decision,
            Decision::Abandon {
                because: Abandoning::Guarded,
                ..
            }
        ),
        "{decision:?}"
    );
    read
}

// Whether a run is abandoned for the guard reads the run's latest return, the latest own letting on as the index keeps
// it, the run's row of failed rounds and the cell's runs back to the first not so abandoned: as many entries of a long
// history, with a stop of every work and Start all after each run, as of a short one. Fails where the rule reads every
// return, pause or run of the work, or the lettings on of batches back to the work's own.
#[test]
fn abandoning_a_run_for_the_guard_reads_as_much_of_a_long_history_as_of_a_short_one() {
    assert_eq!(read_to_abandon(3), read_to_abandon(30));
}

// The guard's second stop of a run is counted in the row of failed rounds, as the engine's pause counts it: a round that
// failed otherwise between the two stops leaves the run to be abandoned, and one that came back ends the row, so that
// the run goes on. Fails where only two stops one after the other abandon the run, or where a round that came back
// between them is passed over.
#[test]
fn a_run_is_abandoned_for_the_guard_where_its_row_of_failed_rounds_holds_two_stops_whatever_failed_between() {
    let mut w = World::unending(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    stopped(&mut w, "a");
    w.go_on("a");
    ends(&mut w, "a", Ending::Failed);
    w.go_on("a");
    stopped(&mut w, "a");
    assert!(guard_abandons(&w.flow, &w.records, run), "a failure between the stops");
    assert_eq!(w.abandon(), Abandoning::Guarded);
    let run = w.start("a");
    stopped(&mut w, "a");
    w.go_on("a");
    ends(&mut w, "a", Ending::CameBack);
    w.go_on("a");
    stopped(&mut w, "a");
    assert!(
        !guard_abandons(&w.flow, &w.records, run),
        "a round came back between the stops"
    );
    assert!(
        !matches!(w.decide(), Decision::Abandon { .. }),
        "the run goes on: {:?}",
        w.decide()
    );
}

// A stop of every work as the engine starts again, and Start all after it, between a run's two stops or between two runs
// abandoned for the guard, is no letting on of the work: it starts neither count anew. Fails where the letting on of a
// pause in a batch is read as the work's own.
#[test]
fn a_start_all_between_the_stops_starts_no_count_anew() {
    let mut w = World::unending(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let first = w.start("a");
    stopped(&mut w, "a");
    w.engine_pauses_in_batch("the engine started again", 1);
    w.resume();
    w.go_on("a");
    stopped(&mut w, "a");
    assert!(
        guard_abandons(&w.flow, &w.records, first),
        "the stops are counted across Start all"
    );
    w.abandon();
    stopped_twice(&mut w, "a");
    w.abandon();
    w.engine_pauses_in_batch("the engine started again", 2);
    w.resume();
    let third = stopped_twice(&mut w, "a");
    assert!(
        !guard_abandons(&w.flow, &w.records, third),
        "the third in a row across Start all"
    );
}

// Only a run abandoned for the guard counts toward the row: one abandoned otherwise, whose last two rounds the guard had
// stopped, ends it. Fails where every run abandoned with two stops is counted.
#[test]
fn a_run_abandoned_otherwise_ends_the_row_of_runs_abandoned_for_the_guard() {
    let mut w = World::unending(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    stopped_twice(&mut w, "a");
    w.abandon();
    stopped_twice(&mut w, "a");
    w.abandon();
    w.records
        .change_in_place(|r| (r.abandoned.last_mut().expect("an abandoned run")).guarded = false);
    let third = stopped_twice(&mut w, "a");
    assert!(
        guard_abandons(&w.flow, &w.records, third),
        "one run before it abandoned for the guard, and one abandoned otherwise"
    );
}
