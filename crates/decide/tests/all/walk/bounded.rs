//! What the walk reads to decide: as many entries of a work with a long history as of one with a short history that
//! ends the same, since it reads its records through their index and asks it only for what is not settled.

use decide::{Held, Obstacle, Room, decide_and_count, told_and_count};

use super::*;

/// The work the test lives through: a plan, a build and its review, with a limit of two sends back, a side cell that runs
/// only while a person says so, and the merge.
pub(super) fn work() -> World {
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
pub(super) fn time_round(w: &mut World) {
    w.person_writes("request");
    w.start("plan");
    w.fails("plan", "the round failed");
    w.resume();
    w.go_on("plan");
    let call = w.asks("plan", None);
    let asker = w.records.halted.last().expect("the call was made").run;
    let wait = HaltId(w.id());
    let at = w.tick();
    w.records.push_halted(decide::Halted {
        halt: wait,
        run: asker,
        on: None,
        at,
    });
    let at = w.tick();
    w.records.push_held(Held {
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

/// What the work decides after these last steps, and how many entries were read to decide it: those the index kept
/// with the records was brought up by, and those the walk read through it.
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

/// Whether the run that started last was told anything after these last steps, and how many entries were read to say
/// what it was told: those the index kept with the records was brought up by, and those read through it, as the records
/// stand and as they stood when the run began.
fn told_after(w: &World, last: fn(&mut World)) -> (bool, u64) {
    let mut w = w.clone();
    last(&mut w);
    let run = w.records.started.last().expect("a run started").run;
    let (told, read) = told_and_count(&w.flow, &w.records, run, None);
    (told.is_some(), read)
}

/// How many times round the long history of what a run was told goes, against two for the short: twice as many, so that
/// a read of a whole list reads more after it than after the short one, as for [`TIMES`]. Each of the five cases of the
/// test reads both histories, and building them takes time in the square of the times round, so this test goes round
/// fewer times than [`TIMES`] says.
const TOLD_TIMES: usize = 4;

/// The same last steps after two times round and after [`TOLD_TIMES`]: what the run that started last was told is read
/// of as many entries for both, with no copy of the records as they stood when it began, which would read every entry
/// before it.
fn told_alike(short: &World, long: &World, last: fn(&mut World)) {
    let (short, read_short) = told_after(short, last);
    let (long, read_long) = told_after(long, last);
    assert!(short && long, "the run was told something");
    assert!(read_short > 0, "nothing was read");
    assert_eq!(
        read_long, read_short,
        "entries read to say what the run was told after {TOLD_TIMES} times round and after two"
    );
}

#[test]
fn what_a_run_was_told_is_read_of_as_many_entries_of_a_long_history_as_of_a_short_one() {
    // Two times round, so that the latest version of each block the run may write has one before it, as in the long
    // history: after one, it is the block's first, and whether it gives the block a meaning is read with no version
    // before it, one entry fewer.
    let mut short = work();
    time_round(&mut short);
    time_round(&mut short);
    let mut long = work();
    for _ in 0..TOLD_TIMES {
        time_round(&mut long);
    }
    let (short, long) = (&short, &long);
    // A run at rest.
    told_alike(short, long, |w| {
        w.person_writes("request");
        w.start("plan");
        w.returns("plan");
    });
    // A run that asked for a call, whose cell is owed its result.
    told_alike(short, long, |w| {
        w.person_writes("request");
        w.start("plan");
        w.asks("plan", None);
    });
    // A run that asked a question its cell waits for, and the owner's answer.
    told_alike(short, long, |w| {
        w.person_writes("request");
        w.start("plan");
        let asked = w.questions("plan", "scope", true);
        w.answers("scope", asked, 1);
    });
    // A run of the second cell, after the first finished.
    told_alike(short, long, |w| {
        w.person_writes("request");
        w.run("plan", &[("plan", Matters)]);
        w.start("build");
    });
    // A run open across a long stretch: rounds, questions asked, answered and withdrawn, and calls made and given, each
    // read again as the run's start is read back to, which costs what happened since the run began and no more.
    told_alike(short, long, |w| {
        w.person_writes("request");
        w.start("plan");
        for _ in 0..3 {
            let asked = w.questions("plan", "scope", false);
            w.answers("scope", asked, 1);
            w.questions("plan", "aside", false);
            w.withdraws("plan", "aside");
            let call = w.calls("plan", None);
            w.done(call);
            w.go_on("plan");
        }
    });
}

/// A work of one cell, `plan`, run by the owner's `request`, whose runs have each asked a question of a name of its
/// own, which the owner answered, as many times as given.
fn asked_each_time(times: usize) -> World {
    let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
    for n in 0..times {
        w.person_writes("request");
        w.start("plan");
        let name = format!("question {n}");
        let asked = w.questions("plan", &name, false);
        w.answers(&name, asked, 1);
        w.finish("plan", &[("plan", Matters)]);
    }
    w
}

/// How many entries reading the questions not answered, the question of a name, and those open or answered since the
/// given place reads of the records, each read once before, so that what the index kept is brought up by is not
/// counted.
fn questions_read(w: &World, since: Seq) -> [u64; 3] {
    let read = |reading: &dyn Fn()| {
        reading();
        let before = decide::entries_read();
        reading();
        decide::entries_read() - before
    };
    let next = w.records.next_place();
    [
        read(&|| {
            decide::questions::unanswered(&w.records, None);
        }),
        read(&|| {
            decide::questions::question(&w.records, "question 0", Some(next));
        }),
        read(&|| {
            decide::questions::open_or_answered_since(&w.records, next, Some(since));
        }),
    ]
}

// What a run was told of the questions holds those that stand unanswered alone, so that it is read of as many entries
// after eight runs that each asked a question of a name of its own, answered, as after two; and so are the questions
// not answered, a question looked up by its name, and those open or answered since a place. Fails where every question
// the work asked is read, as what a run was told of them was.
#[test]
fn the_questions_not_answered_are_read_of_as_many_entries_after_many_questions_answered_as_after_few() {
    let (short, long) = (asked_each_time(2), asked_each_time(TIMES));
    told_alike(&short, &long, |w| {
        w.person_writes("request");
        w.start("plan");
        w.questions("plan", "open", true);
    });
    let asked = |w: &World| {
        let mut w = w.clone();
        w.person_writes("request");
        w.start("plan");
        let since = w.questions("plan", "open", true);
        let unanswered = decide::questions::unanswered(&w.records, None);
        assert_eq!(unanswered.keys().copied().collect::<Vec<_>>(), ["open"]);
        let answered = decide::questions::question(&w.records, "question 0", None).expect("asked");
        assert!(
            answered.stands() && !answered.unanswered(),
            "the first question is answered"
        );
        questions_read(&w, since)
    };
    assert_eq!(
        asked(&long),
        asked(&short),
        "entries read after {TIMES} questions answered and after two"
    );
}
