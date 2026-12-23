//! What the walk reads to decide: as many entries of a work with a long history as of one with a short history that
//! ends the same, since it reads its records through their index and asks it only for what is not settled.

use decide::{
    Finished, Held, Obstacle, Outsider, Returned, Room, Round, RunId, Started, Write, Written, decide_and_count,
    told_and_count,
};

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

/// How many writes the short and the long history of the next tests hold.
const FEW: usize = 10;
const MANY: usize = 1_000;

/// What the walk reads to decide the work that `build` makes of this many writes: as many entries after [`MANY`] writes
/// as after [`FEW`], and the same kind of decision. It gives the decision of the long work. Each work is decided once
/// before it is counted, so that the entries the index kept with the records is brought up by are not counted.
fn reads_alike_after_writes(build: impl Fn(usize) -> World) -> Decision {
    let (few, many) = (build(FEW), build(MANY));
    let counted = |w: &World| {
        decide_and_count(&w.flow, &w.records, Room::FREE);
        decide_and_count(&w.flow, &w.records, Room::FREE)
    };
    let (short, read_short) = counted(&few);
    let (long, read_long) = counted(&many);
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
            w.records.push_written(Written {
                block: "request".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                said_to: None,
                exchange: None,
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

// The owner's words to a cell it has not run, under a pause: however many there are, deciding reads no more.
#[test]
fn words_written_a_thousand_times_to_a_first_cell_are_read_as_cheaply_as_ten() {
    let decision = reads_alike_after_writes(|writes| {
        let mut w = World::with_gate(vec![cell("plan", &["request"], &["plan"])]);
        w.words(&["request"]);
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
        w.records.push_started(Started {
            run,
            cell: cell.into(),
            at,
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        let at = w.tick();
        w.records.push_rounds(Round { run, at });
        let at = w.tick();
        w.records.push_returned(Returned {
            run,
            at,
            calls_line: None,
            ended: decide::Ending::CameBack,
            failed: None,
        });
        let at = w.tick();
        w.records.push_finished(Finished {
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
            waits_for_questions: None,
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

// A paused work whose cell ran and then had an ordinary block, one that is no word of the owner's,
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

/// A plan that the owner's `request` and the opinions run, and a review after it that writes the opinions. The plan's
/// run, told the request and the opinions, asks a question it waits for and deals with nothing; the opinions are written
/// by a person this many times before that run and this many times after it.
fn plan_held_by_its_question(before: usize, after: usize) -> World {
    let mut w = World::with_gate(vec![
        cell("plan", &["request", "opinions"], &["plan"]),
        cell("review", &["plan"], &["opinions"]),
    ]);
    w.person_writes("request");
    for _ in 0..before {
        w.person_writes("opinions");
    }
    w.start("plan");
    w.questions("plan", "scope", true);
    w.finish_dealing("plan", &[], &[]);
    for _ in 0..after {
        w.person_writes("opinions");
    }
    w
}

// A cell its question holds is found held after a thousand versions it was told of as cheaply as after ten, with nothing
// after what its run was told: no version is read to find that none came after.
#[test]
fn a_cell_held_by_its_question_is_found_held_after_a_thousand_versions_it_was_told_as_cheaply_as_after_ten() {
    let decision = reads_alike_after_writes(|writes| plan_held_by_its_question(writes, 0));
    assert!(
        matches!(&decision, Decision::Wait { at, on } if at.as_str() == "plan" && matches!(on[..], [Waited::Answer { .. }])),
        "{decision:?}"
    );
}

// A cell its question holds is entered for what a person wrote after its run was told, as cheaply after a thousand such
// versions as after ten: the newest of them is what says it came after.
#[test]
fn a_cell_held_by_its_question_is_entered_for_a_thousand_new_versions_as_cheaply_as_for_ten() {
    let decision = reads_alike_after_writes(|writes| plan_held_by_its_question(1, writes));
    assert!(
        matches!(&decision, Decision::Run { cell, .. } if cell.as_str() == "plan"),
        "{decision:?}"
    );
}

// A cell whose last three returns each left the same version is found held as cheaply after a thousand earlier runs as
// after ten: its row of returns is read back to the third that left the version, and no further.
#[test]
fn a_cell_held_for_leaving_a_version_is_found_held_after_a_thousand_earlier_runs_as_cheaply_as_after_ten() {
    let decision = reads_alike_after_writes(|earlier| {
        let mut w = World::unending(vec![cell("keep", &["waits"], &["kept"])]);
        runs_writing(&mut w, "keep", "kept", earlier);
        w.person_writes("waits");
        for _ in 0..3 {
            w.start("keep");
            w.finish_dealing("keep", &[], &[]);
        }
        w
    });
    assert!(
        matches!(&decision, Decision::Wait { on, .. } if matches!(on[..], [Waited::Left { runs: 3, .. }])),
        "{decision:?}"
    );
}

// The same where a thousand runs that asked for calls, each a request new to the cell, lie between the returns that left
// the version as where ten do: the row of returns is read along the runs that asked for no call.
#[test]
fn a_cell_held_for_leaving_a_version_is_found_held_through_a_thousand_runs_that_asked_for_calls_as_cheaply_as_through_ten()
 {
    let decision = reads_alike_after_writes(|asking| {
        let mut w = World::unending(vec![cell("keep", &["waits"], &[])]);
        w.person_writes("waits");
        w.start("keep");
        w.finish_dealing("keep", &[], &[]);
        runs_asking(&mut w, "keep", asking);
        for _ in 0..2 {
            w.start("keep");
            w.finish_dealing("keep", &[], &[]);
        }
        w
    });
    assert!(
        matches!(&decision, Decision::Wait { on, .. } if matches!(on[..], [Waited::Left { runs: 3, .. }])),
        "{decision:?}"
    );
}

/// Runs of this cell that start, take their return, ask for a call that is a request new to the cell, finish having
/// dealt with nothing and have the call's result, as many as `times`: written into the records directly, as
/// [`runs_writing`] writes its runs.
fn runs_asking(w: &mut World, cell: &str, times: usize) {
    // As the walk does, a run keeps the version of what it ran on.
    let waits: BlockId = "waits".into();
    let version = decide::latest_version(&w.records, &waits, None).expect("the owner wrote it");
    for _ in 0..times {
        let run = RunId(w.id());
        let at = w.tick();
        w.records.push_started(Started {
            run,
            cell: cell.into(),
            at,
            because: Vec::new(),
            basis: BTreeMap::from([(waits.clone(), Some(version))]),
        });
        let at = w.tick();
        w.records.push_rounds(Round { run, at });
        let at = w.tick();
        w.records.push_returned(Returned {
            run,
            at,
            calls_line: None,
            ended: decide::Ending::CameBack,
            failed: None,
        });
        let call = HaltId(w.id());
        let at = w.tick();
        w.records.push_halted(decide::Halted {
            halt: call,
            run,
            on: None,
            at,
        });
        let at = w.tick();
        w.records.push_call_progress(decide::records::CallProgress {
            at,
            evidence: decide::records::CallEvidence::NewRequests { run, halts: vec![call] },
        });
        let at = w.tick();
        w.records.push_finished(Finished {
            run,
            at,
            writes: Vec::new(),
            dealt_with: Some(Vec::new()),
            waits_for: None,
            waits_for_questions: None,
        });
        let at = w.tick();
        w.records.push_done(decide::Done { halt: call, at });
    }
}
