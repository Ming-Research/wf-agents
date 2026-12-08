//! What the walk reads to decide: as many entries of a work with a long history as of one with a short history that
//! ends the same, since it reads its records through their index and asks it only for what is not settled.

use decide::{
    Finished, Held, Obstacle, Outsider, Returned, Room, Round, RunId, Started, Write, Written, decide_and_count,
};

use super::*;

/// The work the test lives through: a plan, a build and its review, with a limit of two sends back, a side cell that runs
/// only while a person says so, and the merge.
fn work() -> World {
    World::with_gate(vec![
        cell("plan", &["request"], &["plan"]),
        with_limit(2, cell("build", &["plan", "opinions"], &["code"])),
        cell("review", &["code"], &["opinions"]),
        when("mode", "on", cell("side", &["code"], &[])),
    ])
}

/// One time round, from the work resting at the merge back to it, holding every kind of entry the walk reads: a round
/// that failed and went on after the engine paused the work and the owner let it on; a call asked, held by the host
/// and given; questions asked, answered and withdrawn; a version put in; a cell sent back to its limit and let go on;
/// a version handed in as changing nothing; and a run abandoned when its cell stopped applying. Every cell that a block
/// runs deals with it before the work rests again.
fn time_round(w: &mut World) {
    w.person_writes("request");
    w.start("plan");
    w.fails("plan", "the round failed");
    w.resume();
    w.go_on("plan");
    let call = w.asks("plan", None);
    let asker = w.records.halted.last().expect("the call was made").run;
    let wait = HaltId(w.id());
    let at = w.tick();
    w.records.halted.push(decide::Halted {
        halt: wait,
        run: asker,
        on: None,
        at,
    });
    let at = w.tick();
    w.records.held.push(Held {
        halt: call,
        wait,
        at,
        obstacle: Obstacle::Limit,
    });
    w.done(wait);
    w.done(call);
    w.start("plan");
    let asked = w.questions("plan", "scope", false);
    w.answers("scope", asked, 1);
    w.questions("plan", "aside", false);
    w.withdraws("plan", "aside");
    let plan = w.finish("plan", &[("plan", Matters)]);
    w.start("build");
    w.given_the_hurry("build", "plan", plan);
    w.finish("build", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("build", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    assert!(
        matches!(w.decide(), Decision::Wait { ref on, .. } if matches!(on[..], [Waited::Limit { runs: 2, .. }])),
        "the build is at its limit: {:?}",
        w.decide()
    );
    w.let_go("build");
    w.run("build", &[("code", Matters)]);
    w.run("review", &[("opinions", DoesNotMatter)]);
    w.person_sets("mode", "on");
    w.start("side");
    w.returns("side");
    w.person_sets("mode", "off");
    assert_eq!(w.abandon(), Abandoning::NoLongerApplies);
    w.person_sets("mode", "on");
    w.run("side", &[]);
    w.person_sets("mode", "off");
    assert_eq!(w.decide(), resting());
}

/// How many times round the long history goes, against one for the short. The two counts must be equal exactly, and
/// every list the walk reads gains entries each time round, so a read of a whole list reads more after two times round
/// than after one. Eight give a margin over that. More would add only time: every step of the history decides on the
/// whole history so far, so building it takes time in the square of the times round (50 took about a second).
const TIMES: usize = 8;

/// What the work decides after these last steps, and how many entries the walk read to decide it.
fn decided_after(w: &World, last: fn(&mut World)) -> (Decision, u64) {
    let mut w = w.clone();
    last(&mut w);
    decide_and_count(&w.flow, &w.records, Room::FREE)
}

/// The same last steps after one time round and after [`TIMES`], which give that many times the history: the walk reads
/// as many entries for both, and decides alike.
fn reads_alike(short: &World, long: &World, last: fn(&mut World)) -> Decision {
    let (short, read_short) = decided_after(short, last);
    let (long, read_long) = decided_after(long, last);
    assert_eq!(
        std::mem::discriminant(&short),
        std::mem::discriminant(&long),
        "{short:?} against {long:?}"
    );
    assert!(read_short > 0, "the walk read nothing");
    assert_eq!(
        read_long, read_short,
        "entries read after {TIMES} times round and after one"
    );
    long
}

#[test]
fn the_walk_reads_as_many_entries_of_a_long_history_as_of_a_short_one_that_ends_alike() {
    let mut short = work();
    time_round(&mut short);
    let mut long = work();
    for _ in 0..TIMES {
        time_round(&mut long);
    }
    let (short, long) = (&short, &long);
    // Resting at the merge.
    assert_eq!(reads_alike(short, long, |_| {}), resting());
    // A new version for the first cell.
    let new = reads_alike(short, long, |w| {
        w.person_writes("request");
    });
    assert!(
        matches!(new, Decision::Run { ref cell, .. } if cell.as_str() == "plan"),
        "{new:?}"
    );
    // A run at rest.
    let at_rest = reads_alike(short, long, |w| {
        w.person_writes("request");
        w.start("plan");
        w.returns("plan");
    });
    assert!(
        matches!(at_rest, Decision::GoOn { ref cell, .. } if cell.as_str() == "plan"),
        "{at_rest:?}"
    );
    // A cell owed the result of a call.
    let owed = reads_alike(short, long, |w| {
        w.person_writes("request");
        w.start("plan");
        w.asks("plan", None);
    });
    assert!(
        matches!(owed, Decision::Wait { ref at, ref on } if at.as_str() == "plan" && matches!(on[..], [Waited::Halt { .. }])),
        "{owed:?}"
    );
    // A cell at its limit.
    let limit = reads_alike(short, long, |w| {
        w.person_writes("request");
        w.run("plan", &[("plan", Matters)]);
        w.run("build", &[("code", Matters)]);
        w.run("review", &[("opinions", Matters)]);
        w.run("build", &[("code", Matters)]);
        w.run("review", &[("opinions", Matters)]);
    });
    assert!(
        matches!(limit, Decision::Wait { ref at, ref on } if at.as_str() == "build" && matches!(on[..], [Waited::Limit { runs: 2, .. }])),
        "{limit:?}"
    );
    // A work paused.
    let paused = reads_alike(short, long, |w| {
        w.person_writes("request");
        w.pause();
    });
    assert!(
        matches!(paused, Decision::Paused { ref cell } if cell.as_str() == "plan"),
        "{paused:?}"
    );
}

/// How many writes the short and the long history of the next tests hold.
const FEW: usize = 10;
const MANY: usize = 1_000;

/// What the walk reads to decide the work that `build` makes of this many writes: as many entries after [`MANY`] writes
/// as after [`FEW`], and the same kind of decision. It gives the decision of the long work.
fn reads_alike_after_writes(build: impl Fn(usize) -> World) -> Decision {
    let (few, many) = (build(FEW), build(MANY));
    let (short, read_short) = decide_and_count(&few.flow, &few.records, Room::FREE);
    let (long, read_long) = decide_and_count(&many.flow, &many.records, Room::FREE);
    assert_eq!(
        std::mem::discriminant(&short),
        std::mem::discriminant(&long),
        "{short:?} against {long:?}"
    );
    assert!(read_short > 0, "the walk read nothing");
    assert_eq!(
        read_long, read_short,
        "entries read after {MANY} writes and after {FEW}"
    );
    long
}

/// A work whose first cell, which runs on `request`, no one has run, with this many writes of `request` by a person,
/// each followed by a pause and its letting on.
fn first_cell_never_run(writes: usize) -> World {
    let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
    for _ in 0..writes {
        w.person_writes("request");
        w.pause();
        w.resume();
    }
    w
}

// Deciding a work whose first cell has not run, while its block is written again and again and the work is paused and
// let on, reads as many entries after a thousand writes as after ten.
#[test]
fn a_decision_on_a_first_cell_never_run_reads_as_many_entries_after_a_thousand_writes_as_after_ten() {
    let decision = reads_alike_after_writes(first_cell_never_run);
    assert!(
        matches!(decision, Decision::Run { ref cell, .. } if cell.as_str() == "plan"),
        "{decision:?}"
    );
}

#[test]
fn a_decision_on_a_paused_first_cell_never_run_reads_as_many_entries_after_a_thousand_writes_as_after_ten() {
    let decision = reads_alike_after_writes(|writes| {
        let mut w = first_cell_never_run(writes);
        w.pause();
        w
    });
    assert!(
        matches!(decision, Decision::Paused { ref cell } if cell.as_str() == "plan"),
        "{decision:?}"
    );
}

// A choice a person sets to the same value again and again gives its readers no new meaning after the first.
#[test]
fn a_choice_set_to_one_value_a_thousand_times_is_read_as_cheaply_as_ten() {
    let decision = reads_alike_after_writes(|writes| {
        let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
        for _ in 0..writes {
            w.person_sets("request", "yes");
        }
        w
    });
    assert!(
        matches!(decision, Decision::Run { ref cell, .. } if cell.as_str() == "plan"),
        "{decision:?}"
    );
}

// An empty text over an empty one says nothing, so a thousand of them after a text change its meaning only once.
#[test]
fn an_empty_text_written_a_thousand_times_is_read_as_cheaply_as_ten() {
    let decision = reads_alike_after_writes(|writes| {
        let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
        w.person_writes("request");
        for _ in 0..writes {
            let at = w.tick();
            w.records.written.push(Written {
                block: "request".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                said_to: None,
                empty: true,
                at,
            });
        }
        w
    });
    assert!(
        matches!(decision, Decision::Run { ref cell, .. } if cell.as_str() == "plan"),
        "{decision:?}"
    );
}

// What the outside writes as changing nothing for the works under way never changes a block's meaning.
#[test]
fn what_the_outside_writes_as_changing_nothing_a_thousand_times_is_read_as_cheaply_as_ten() {
    let decision = reads_alike_after_writes(|writes| {
        let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
        for _ in 0..writes {
            w.outside_writes_not_mattering("request");
        }
        w
    });
    assert_eq!(decision, resting());
}

// A note a person writes to a cell it has not run is the owner's word to it, and a paused work still answers it.
#[test]
fn a_note_written_a_thousand_times_to_a_first_cell_is_read_as_cheaply_as_ten() {
    let decision = reads_alike_after_writes(|writes| {
        let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
        w.notes(&["request"]);
        for _ in 0..writes {
            w.person_writes("request");
        }
        w.pause();
        w
    });
    assert!(
        matches!(decision, Decision::Paused { ref cell } if cell.as_str() == "plan"),
        "{decision:?}"
    );
}

/// Runs of this cell that start, take their return and finish, each writing the block as a change that matters, as
/// many as `times`: written into the records directly, since a run started through the helper decides the work whole.
fn runs_writing(w: &mut World, cell: &str, block: &str, times: usize) {
    for _ in 0..times {
        let run = RunId(w.id());
        let at = w.tick();
        w.records.started.push(Started {
            run,
            cell: cell.into(),
            at,
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        let at = w.tick();
        w.records.rounds.push(Round { run, at });
        let at = w.tick();
        w.records.returned.push(Returned {
            run,
            at,
            calls_line: None,
        });
        let at = w.tick();
        w.records.finished.push(Finished {
            run,
            at,
            writes: vec![Write {
                block: block.into(),
                meaning_unchanged: false,
                value: None,
                empty: false,
            }],
            dealt_with: Some(Vec::new()),
            waits_for: None,
        });
    }
}

// A cell the work reaches only once its condition holds, which no run of it has dealt with the block that others wrote
// a thousand times, is read as cheaply as one of ten: what it wrote itself and what the owner ruled on are found
// where its runs wrote, not among every version of the block.
#[test]
fn a_cell_whose_condition_holds_late_reads_the_block_others_wrote_a_thousand_times_as_cheaply_as_ten() {
    let decision = reads_alike_after_writes(|writes| {
        let mut w = World::with_gate(vec![
            cell("make", &["start"], &["code"]),
            when("mode", "on", cell("side", &["code"], &[])),
        ]);
        runs_writing(&mut w, "make", "code", writes);
        w.person_sets("mode", "on");
        w
    });
    assert!(
        matches!(decision, Decision::Run { ref cell, .. } if cell.as_str() == "side"),
        "{decision:?}"
    );
}

// A paused work whose cell ran and then had an ordinary block, one that is neither a note nor the owner's words,
// written a thousand times, decides whether those writes are the owner's words to the cell without reading them.
#[test]
fn a_paused_cell_that_ran_before_a_thousand_writes_of_an_ordinary_block_is_read_as_cheaply_as_after_ten() {
    let decision = reads_alike_after_writes(|writes| {
        let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
        w.person_writes("request");
        w.run("plan", &[("plan", Matters)]);
        for _ in 0..writes {
            w.person_writes("request");
        }
        w.pause();
        w
    });
    assert!(
        matches!(decision, Decision::Paused { ref cell } if cell.as_str() == "plan"),
        "{decision:?}"
    );
}
