//! Records that cannot be those of a work.

use super::*;

/// A work on these cells and the merge, the brief that runs them written.
fn briefed(cells: Vec<Cell>) -> World {
    let mut w = World::with_gate(cells);
    w.person_writes("brief");
    w
}

#[test]
fn two_runs_started_with_one_name_are_a_fault() {
    let mut w = briefed(vec![cell("a", &["brief"], &[])]);
    let run = w.start("a");
    let mut again = w.records.started[0].clone();
    again.at = w.tick();
    w.records.started.push(again);
    assert_eq!(w.decide(), Decision::Fault(RecordFault::RunTwice(run)));
}

#[test]
fn an_entry_naming_a_run_that_never_started_is_a_fault() {
    let mut w = briefed(vec![cell("a", &["brief"], &[])]);
    let at = w.tick();
    w.records.rounds.push(Round { run: RunId(99), at });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::UnknownRun(RunId(99))));
}

#[test]
fn a_result_of_a_call_never_made_is_a_fault() {
    let mut w = briefed(vec![cell("a", &["brief"], &[])]);
    let at = w.tick();
    w.records.done.push(Done { halt: HaltId(99), at });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::UnknownHalt(HaltId(99))));
}

#[test]
fn a_call_with_two_results_is_a_fault() {
    let mut w = briefed(vec![cell("a", &["brief"], &[])]);
    w.start("a");
    let call = w.calls("a", None);
    w.done(call);
    w.done(call);
    assert_eq!(w.decide(), Decision::Fault(RecordFault::DoneTwice(call)));
}

#[test]
fn a_run_finished_twice_is_a_fault() {
    let mut w = briefed(vec![cell("a", &["brief"], &[])]);
    w.run("a", &[]);
    let mut again = w.records.finished[0].clone();
    again.at = w.tick();
    let run = again.run;
    w.records.finished.push(again);
    assert_eq!(w.decide(), Decision::Fault(RecordFault::FinishedTwice(run)));
}

#[test]
fn a_block_written_twice_by_one_run_is_a_fault() {
    let mut w = briefed(vec![cell("a", &["brief"], &["p"])]);
    w.run("a", &[("p", Matters)]);
    let write = Write {
        block: "p".into(),
        meaning_unchanged: false,
        empty: false,
        value: None,
    };
    w.records.finished[0].writes.push(write);
    let run = w.records.finished[0].run;
    assert_eq!(w.decide(), Decision::Fault(RecordFault::WroteTwice(run)));
}

#[test]
fn a_run_both_finished_and_abandoned_is_a_fault() {
    let mut w = briefed(vec![cell("a", &["brief"], &[])]);
    w.run("a", &[]);
    let run = w.records.finished[0].run;
    let at = w.tick();
    w.records.abandoned.push(Abandoned {
        run,
        at,
        guarded: false,
    });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::FinishedAndAbandoned(run)));
}

#[test]
fn more_rounds_ended_than_began_is_a_fault() {
    let mut w = briefed(vec![cell("a", &["brief"], &[])]);
    let run = w.start("a");
    w.returns("a");
    let at = w.tick();
    w.records.returned.push(Returned {
        run,
        at,
        ended: decide::Ending::CameBack,
        calls_line: None,
    });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::ReturnedWithoutRound(run)));
}

#[test]
fn two_entries_at_one_place_are_a_fault() {
    let mut w = World::with_gate(vec![cell("a", &["p"], &[])]);
    let at = w.person_writes("p");
    w.records.written.push(Written {
        block: "p".into(),
        by: decide::Outsider::Person,
        matters: true,
        value: None,
        said_to: None,
        empty: false,
        at,
    });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PlaceTwice(at)));
}

// What the owner cleared and whether they follow take a place of their own like every other entry of the records.
#[test]
fn a_clear_or_a_follow_at_the_place_of_another_entry_or_of_another_clear_is_a_fault() {
    let mut w = World::with_gate(vec![cell("a", &["p"], &[])]);
    let at = w.person_writes("p");
    w.records.clears.push(decide::Cleared {
        at,
        upto: at,
        reach: decide::Reach::Everything,
    });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PlaceTwice(at)));
    let moved = w.tick();
    w.records.clears[0].at = moved;
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    let again = w.records.clears[0].clone();
    w.records.clears.push(again);
    let twice = w.records.clears[0].at;
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PlaceTwice(twice)));
    w.records.clears.truncate(1);
    w.records.follows.push(decide::Follow {
        at: moved,
        followed: true,
        cause: decide::FollowCause::Added,
        baseline: None,
    });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PlaceTwice(moved)));
}

#[test]
fn the_place_after_the_last_clear_is_the_next_place() {
    let mut w = World::with_gate(vec![cell("a", &["p"], &[])]);
    let version = w.person_writes("p");
    let at = w.tick();
    w.records.clears.push(decide::Cleared {
        at,
        upto: version,
        reach: decide::Reach::Everything,
    });
    assert_eq!(w.records.next_place(), Seq(at.0 + 1));
}

/// A version of `p` put into the round of `a` under way: `a` reads `p`, a person writes it while the round is under
/// way, and it is put in after. The records hold no fault.
fn put_in_while_under_way() -> (World, RunId, Seq) {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    let version = w.person_writes("p");
    let at = w.tick();
    w.records.put_in.push(PutIn {
        run,
        block: "p".into(),
        version,
        at,
    });
    assert!(!matches!(w.decide(), Decision::Fault(_)), "{:?}", w.decide());
    (w, run, at)
}

#[test]
fn a_version_put_in_to_a_run_that_never_started_is_a_fault() {
    let (mut w, _, _) = put_in_while_under_way();
    w.records.put_in[0].run = RunId(99);
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    assert_eq!(w.decide(), Decision::Fault(RecordFault::UnknownRun(RunId(99))));
}

#[test]
fn a_version_put_in_at_the_place_of_another_entry_is_a_fault() {
    let (mut w, _, _) = put_in_while_under_way();
    let at = w.records.written[1].at;
    w.records.put_in[0].at = at;
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PlaceTwice(at)));
}

#[test]
fn what_is_put_in_and_is_no_version_of_its_block_is_a_fault() {
    // No entry writes anything at the place named.
    let (mut w, _, at) = put_in_while_under_way();
    w.records.put_in[0].version = Seq(50);
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PutInNoVersion(at)));
    // Nor is a version of another block one of `p`'s.
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    let other = w.person_writes("r");
    let at = w.tick();
    w.records.put_in.push(PutIn {
        run,
        block: "p".into(),
        version: other,
        at,
    });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PutInNoVersion(at)));
}

#[test]
fn a_version_put_in_before_it_was_written_is_a_fault() {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    let at = w.tick();
    let version = w.person_writes("p");
    w.records.put_in.push(PutIn {
        run,
        block: "p".into(),
        version,
        at,
    });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PutInBeforeWritten(at)));
}

/// A run of `a` whose round has begun, and a version of `p` a person wrote after.
fn begun() -> (World, RunId, Seq) {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    let version = w.person_writes("p");
    (w, run, version)
}

/// The version of `p` is put into the run here.
fn put(w: &mut World, run: RunId, version: Seq) -> Seq {
    let at = w.tick();
    w.records.put_in.push(PutIn {
        run,
        block: "p".into(),
        version,
        at,
    });
    at
}

#[test]
fn a_version_put_in_while_its_run_has_no_round_under_way_is_a_fault() {
    // After its round ended.
    let (mut w, run, version) = begun();
    w.returns("a");
    let at = put(&mut w, run, version);
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PutInNoRound(at)));
    // After the run was abandoned and its round ended.
    let (mut w, run, version) = begun();
    let gone = w.tick();
    w.records.abandoned.push(Abandoned {
        run,
        at: gone,
        guarded: false,
    });
    w.stopped(run);
    let at = put(&mut w, run, version);
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PutInNoRound(at)));
    // Before its next round began, the round before having ended.
    let (mut w, run, version) = begun();
    w.returns("a");
    let at = put(&mut w, run, version);
    let next = w.tick();
    w.records.rounds.push(Round { run, at: next });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PutInNoRound(at)));
}

#[test]
fn a_version_put_into_the_round_of_a_run_abandoned_while_it_is_still_under_way_is_no_fault() {
    // What its hook gave the round before it was stopped: its session holds it.
    let (mut w, run, version) = begun();
    let gone = w.tick();
    w.records.abandoned.push(Abandoned {
        run,
        at: gone,
        guarded: false,
    });
    put(&mut w, run, version);
    assert!(!matches!(w.decide(), Decision::Fault(_)), "{:?}", w.decide());
}

#[test]
fn a_return_dealing_with_what_it_began_from_and_what_was_put_in_to_it_is_no_fault() {
    let (mut w, _, _) = put_in_while_under_way();
    w.finish("a", &[("q", Matters)]);
    w.records.finished[0].dealt_with = Some(vec!["p".into(), "q".into()]);
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    assert!(!matches!(w.decide(), Decision::Fault(_)), "{:?}", w.decide());
    // A block only put in to it may be named too.
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    let version = w.person_writes("r");
    let at = w.tick();
    w.records.put_in.push(PutIn {
        run,
        block: "r".into(),
        version,
        at,
    });
    w.finish("a", &[("q", Matters)]);
    w.records.finished[0].dealt_with = Some(vec!["r".into()]);
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    assert!(!matches!(w.decide(), Decision::Fault(_)), "{:?}", w.decide());
}

#[test]
fn a_return_dealing_with_a_block_that_neither_ran_it_nor_was_put_in_to_it_is_a_fault() {
    let (mut w, run, _) = put_in_while_under_way();
    w.finish("a", &[("q", Matters)]);
    w.records.finished[0].dealt_with = Some(vec!["p".into(), "r".into()]);
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    assert_eq!(w.decide(), Decision::Fault(RecordFault::DealtWithUnknown(run)));
}

#[test]
fn a_return_dealing_with_one_block_twice_is_a_fault() {
    let (mut w, run, _) = put_in_while_under_way();
    w.finish("a", &[("q", Matters)]);
    w.records.finished[0].dealt_with = Some(vec!["p".into(), "p".into()]);
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    assert_eq!(w.decide(), Decision::Fault(RecordFault::DealtWithTwice(run)));
}

/// A call of the run, made here.
fn called(w: &mut World, run: RunId) {
    let at = w.tick();
    w.records.halted.push(decide::Halted {
        halt: HaltId(99),
        run,
        on: None,
        at,
    });
}

#[test]
fn a_call_made_after_its_run_ended_is_a_fault() {
    // After it finished.
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    w.finish("a", &[("q", Matters)]);
    called(&mut w, run);
    assert_eq!(w.decide(), Decision::Fault(RecordFault::HaltedAfterEnd(HaltId(99))));
    // After it was abandoned.
    let (mut w, run, _) = begun();
    let gone = w.tick();
    w.records.abandoned.push(Abandoned {
        run,
        at: gone,
        guarded: false,
    });
    called(&mut w, run);
    assert_eq!(w.decide(), Decision::Fault(RecordFault::HaltedAfterEnd(HaltId(99))));
    // A call made as the return is taken, before the run's finish, is none.
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    w.returns("a");
    called(&mut w, run);
    w.finish("a", &[]);
    assert!(!matches!(w.decide(), Decision::Fault(_)), "{:?}", w.decide());
}

#[test]
fn a_call_held_until_a_wait_or_a_wait_for_a_call_never_made_is_a_fault() {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    called(&mut w, run);
    let at = w.tick();
    w.records.held.push(decide::Held {
        halt: HaltId(99),
        wait: HaltId(100),
        at,
        obstacle: decide::Obstacle::Fault,
    });
    // The wait was never made.
    assert_eq!(w.decide(), Decision::Fault(RecordFault::UnknownHalt(HaltId(100))));
    // The call held was never made.
    w.records.held[0].halt = HaltId(98);
    w.records.held[0].wait = HaltId(99);
    // The entry is changed in place, which the index kept of the records cannot see: it is read anew.
    w.records.index = decide::KeptIndex::default();
    assert_eq!(w.decide(), Decision::Fault(RecordFault::UnknownHalt(HaltId(98))));
}

#[test]
fn the_engines_wait_for_a_call_held_is_made_after_its_run_finished_and_no_other_call_is() {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    w.returns("a");
    called(&mut w, run);
    w.finish("a", &[]);
    // The call is held until a wait of the engine's, which is made after the run's finish.
    let at = w.tick();
    w.records.halted.push(decide::Halted {
        halt: HaltId(100),
        run,
        on: None,
        at,
    });
    assert_eq!(w.decide(), Decision::Fault(RecordFault::HaltedAfterEnd(HaltId(100))));
    let at = w.tick();
    w.records.held.push(decide::Held {
        halt: HaltId(99),
        wait: HaltId(100),
        at,
        obstacle: decide::Obstacle::Fault,
    });
    assert!(!matches!(w.decide(), Decision::Fault(_)), "{:?}", w.decide());
}

/// A work whose run asked for a call as its return was taken and then finished, and the engine's wait for that call held,
/// made after the finish: the wait's call is the last entry of the records, and the place it took is given.
fn with_the_wait_for_a_call_held() -> (World, Seq) {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    w.returns("a");
    called(&mut w, run);
    w.finish("a", &[]);
    let at = w.tick();
    w.records.halted.push(decide::Halted {
        halt: HaltId(100),
        run,
        on: None,
        at,
    });
    (w, at)
}

fn held_at(at: Seq) -> decide::Held {
    decide::Held {
        halt: HaltId(99),
        wait: HaltId(100),
        at,
        obstacle: decide::Obstacle::Fault,
    }
}

// A call held takes a place of its own like every other entry of the records.
#[test]
fn a_call_held_at_the_place_of_another_entry_is_a_fault() {
    let (mut w, at) = with_the_wait_for_a_call_held();
    w.records.held.push(held_at(at));
    assert_eq!(w.decide(), Decision::Fault(RecordFault::PlaceTwice(at)));
}

// The place the next entry would take is after every entry's, a call held's among them: what is added to the records at
// that place, as the check of a return does with a finish, shares the place of none.
#[test]
fn the_place_the_next_entry_would_take_is_after_that_of_a_call_held() {
    let (mut w, _) = with_the_wait_for_a_call_held();
    let at = w.tick();
    w.records.held.push(held_at(at));
    assert!(w.records.next_place() > at);
}
