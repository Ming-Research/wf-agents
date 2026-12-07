//! A run of a work that never ends whose round the run guard stopped twice is abandoned, unconsumed, so that its cell
//! runs again in a new session and the work goes on; the third such run of its cell in a row is not, and its work
//! pauses as any work whose round the guard stopped twice does (decision
//! a-never-ending-works-run-the-guard-stops-twice-is-abandoned).

use decide::{Room, decide_and_count, guard_abandons};

use super::*;

/// The round of the cell's open run that is under way ends, the run guard having stopped it.
fn stopped(w: &mut World, cell: &str) {
    w.returns(cell);
    w.records.returned.last_mut().expect("a round ended").guarded = true;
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

/// How many entries the walk reads to decide a work that never ends whose cell ran this many runs, each finished, and
/// then one run whose round the guard stopped twice.
fn read_to_abandon(finished: usize) -> u64 {
    let mut w = World::unending(vec![cell("a", &["p"], &["q"])]);
    for _ in 0..finished {
        w.person_writes("p");
        w.start("a");
        w.finish("a", &[("q", Matters)]);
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

// Whether a run is abandoned for the guard reads the run's last two returns, the pauses back to the latest letting on
// and the cell's runs back to the first not so abandoned: as many entries of a long history as of a short one. Fails
// where the rule reads every return, pause or run of the work.
#[test]
fn abandoning_a_run_for_the_guard_reads_as_much_of_a_long_history_as_of_a_short_one() {
    assert_eq!(read_to_abandon(3), read_to_abandon(30));
}
