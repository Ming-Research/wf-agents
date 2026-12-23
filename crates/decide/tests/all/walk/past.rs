//! What the walk, and the readings the driver takes beside it, give of a work's records as they stood before a place,
//! read through the index kept of them: the decision, whether the work keeps or comes to the turn, its pauses, where it
//! ended, what keeps a cell from running and a cell's line of calls, each at every place what the same reading of a copy of the records with
//! only the entries before it gives (`Records::before`). Records the index cannot read so, out of order or at fault,
//! are read through such a copy. The tests compare with the copy themselves, in every build.

use decide::{
    MergeSettled, Records, Room, TurnWait, calls_line, calls_line_before, comes_to_turn, comes_to_turn_before,
    decide_before, decide_in, ended_at, ended_at_before, engine_hold, engine_hold_before, entries_read, keeping,
    keeping_before, keeps_turn, keeps_turn_before, latest_pause, latest_pause_before, pause, pause_before,
};

use super::*;

/// Another work of the project holds the turn, and no slot is free.
const HELD: Room = Room {
    slot: false,
    turn: Some(TurnWait {
        holder: 2,
        since: 700,
        first: false,
    }),
    check: None,
};

/// The wait of a call held, where the place lies after the engine made it and at or before the holding the engine writes
/// next, in the same step: a place no step of the engine ends at, which the driver never reads a work before.
fn inside_a_holding(records: &Records, place: Seq) -> Option<HaltId> {
    (records.held.iter()).find_map(|held| {
        let wait = (records.halted.iter()).find(|call| call.halt == held.wait)?;
        (wait.at < place && place <= held.at).then_some(held.wait)
    })
}

/// Each reading before the place, of the records, and of a copy of them with only the entries before the place; false,
/// with nothing read, at a place inside a step that holds a call ([`inside_a_holding`]), where the copy is at fault for
/// the wait made after the run that asked ended, as the engine never leaves the records.
fn alike(flow: &Flow, records: &Records, before: Seq) -> bool {
    let copy = records.before(before);
    if let Some(wait) = inside_a_holding(records, before) {
        let copied = decide_in(flow, &copy, Room::FREE);
        if copied == Decision::Fault(RecordFault::HaltedAfterEnd(wait)) {
            return false;
        }
    }
    let (at, what) = (Some(before), format!("before {before:?}"));
    for room in [Room::FREE, HELD] {
        assert_eq!(
            decide_before(flow, records, room, at),
            decide_in(flow, &copy, room),
            "the decision in {room:?} {what}"
        );
    }
    assert_eq!(
        keeps_turn_before(flow, records, at),
        keeps_turn(flow, &copy),
        "whether it keeps the turn {what}"
    );
    // A flow with no cell that takes the turn comes to none, whatever is read, and it costs a decision on each side.
    if flow.cells().iter().any(|cell| cell.turn) {
        assert_eq!(
            comes_to_turn_before(flow, records, at),
            comes_to_turn(flow, &copy),
            "whether it comes to the turn {what}"
        );
    }
    assert_eq!(
        latest_pause_before(records, at),
        latest_pause(&copy),
        "the latest pause {what}"
    );
    assert_eq!(pause_before(records, at), pause(&copy), "the pause {what}");
    assert_eq!(
        engine_hold_before(records, at),
        engine_hold(&copy),
        "the engine's hold {what}"
    );
    for end in [End::Cancelled, End::MergedOutside, End::Merged] {
        assert_eq!(
            ended_at_before(end, records, at),
            ended_at(end, &copy),
            "where it ended as {end:?} {what}"
        );
    }
    for cell in flow.cells() {
        assert_eq!(
            calls_line_before(records, &cell.id, at),
            calls_line(&copy, &cell.id),
            "the calls line of {} {what}",
            cell.id
        );
        for key in cell.requires.iter().chain(&cell.applies) {
            assert_eq!(
                keeping_before(flow, records, &cell.id, key, at),
                keeping(flow, &copy, &cell.id, key),
                "what keeps {} by {key:?} {what}",
                cell.id
            );
        }
    }
    true
}

/// Each reading before every place of the records, and after the last, but inside a step that holds a call
/// ([`alike`]).
fn alike_at_every_place(flow: &Flow, records: &Records) {
    alike_at(flow, records, 0..=records.next_place().0);
}

/// Each reading before each of these places of the records, but inside a step that holds a call ([`alike`]).
fn alike_at(flow: &Flow, records: &Records, places: impl IntoIterator<Item = u64>) {
    for place in places {
        let read = alike(flow, records, Seq(place));
        assert!(read || inside_a_holding(records, Seq(place)).is_some());
    }
}

/// A work whose check and merge take the turn: its plan run, its check's round ending at a call the engine made, then
/// going on, paused and let on, and finishing; the check run again where main moved; the work cancelled and reopened;
/// and its merge, during which a merge request is answered as not landed and then a second as landed.
pub(super) fn turned() -> World {
    let mut w = super::turn::checking();
    w.run("plan", &[("plan", Matters)]);
    w.start("check");
    let call = w.calls("check", None);
    w.done(call);
    w.go_on("check");
    w.pause();
    w.resume();
    w.finish("check", &[("verdict", Matters)]);
    w.person_writes("main");
    w.start("check");
    w.finish("check", &[("verdict", Matters)]);
    w.cancel();
    let reopened = w.tick();
    w.records.push_reopens(reopened);
    w.start("land");
    let first = w.merge_is_sent(7);
    w.merge_is_settled(first, false);
    let second = w.merge_is_sent(8);
    w.merge_is_settled(second, true);
    w.finish("land", &[("landed", Matters)]);
    w
}

// A work that takes the turn, read before each of its places through the index kept of its records: fails where a
// reading before a place gives another answer than the same reading of a copy with only the entries before it, as a
// reading that reads an entry at the place or after it does.
#[test]
fn each_reading_before_a_place_of_a_work_that_takes_the_turn_is_the_reading_of_a_copy_before_it() {
    let w = turned();
    assert!(w.records.orderly(), "the work went on in order");
    alike_at_every_place(&w.flow, &w.records);
}

/// A work that went round twice, with every kind of entry the walk reads, and the third of the places read of it given
/// by its number, counted from none: of the places on both sides of the first round's end and before every place of
/// the second round, each with the whole first round before it (a question asked again with its first version
/// answered, a cell's row of runs counted again after it was let go on, cells holding a value from the first round and
/// a second partly risen). The places inside the first round, which hold entries with no history before them, the two
/// other works read. Read in thirds, each a test of its own: all of them in one took 109 ms on CI (run 48001840013), and
/// the later half 263 ms on a loaded runner (run 48003122787).
fn a_third_of_the_second_round(third: u64) -> (World, std::ops::RangeInclusive<u64>) {
    let mut w = super::bounded::work();
    super::bounded::time_round(&mut w);
    let first = w.records.next_place().0 - 2;
    super::bounded::time_round(&mut w);
    let last = w.records.next_place().0;
    let size = (last - first) / 3 + 1;
    let from = first + third * size;
    (w, from..=(from + size - 1).min(last))
}

// The same of the first third of those places of the work that went round twice ([`a_third_of_the_second_round`]).
#[test]
fn each_reading_before_a_place_of_the_first_third_of_a_second_round_is_the_reading_of_a_copy_before_it() {
    let (w, places) = a_third_of_the_second_round(0);
    alike_at(&w.flow, &w.records, places);
}

// The same of the second third.
#[test]
fn each_reading_before_a_place_of_the_second_third_of_a_second_round_is_the_reading_of_a_copy_before_it() {
    let (w, places) = a_third_of_the_second_round(1);
    alike_at(&w.flow, &w.records, places);
}

// The same of the last third.
#[test]
fn each_reading_before_a_place_of_the_last_third_of_a_second_round_is_the_reading_of_a_copy_before_it() {
    let (w, places) = a_third_of_the_second_round(2);
    alike_at(&w.flow, &w.records, places);
}

// The same of records with an entry of every kind each list can hold, the lists kept whole among them.
#[test]
fn each_reading_before_a_place_of_records_with_an_entry_of_every_kind_is_the_reading_of_a_copy_before_it() {
    let w = World::with_gate(vec![cell("a", &["p", "words"], &["q"]), cell("b", &[], &[])]);
    alike_at_every_place(&w.flow, &super::before::every_kind());
}

// The work that takes the turn with two answers to its merge requests out of order, which the index does not read
// before a place: each reading before a place is still the reading of a copy, read through one. Fails where the index
// takes the answers to merge requests for in order, or reads records out of order before a place through itself.
#[test]
fn records_with_answers_to_merge_requests_out_of_order_are_read_before_a_place_through_a_copy() {
    let mut w = turned();
    let sent = w.merge_is_sent(9);
    let (early, late) = (w.tick(), w.tick());
    w.records.push_merge_settled(MergeSettled {
        at: late,
        sent,
        landed: false,
    });
    w.records.push_merge_settled(MergeSettled {
        at: early,
        sent,
        landed: false,
    });
    assert!(!w.records.orderly(), "the answers are out of order");
    alike_at_every_place(&w.flow, &w.records);
}

/// How many entries deciding the work before its latest place reads, once the index of its records is kept, the work
/// having gone round this many times and then begun a round of its plan for a new request, which has come back.
fn read_to_decide_before_the_last(times: usize) -> (Decision, u64) {
    let mut w = super::bounded::work();
    for _ in 0..times {
        super::bounded::time_round(&mut w);
    }
    w.person_writes("request");
    w.start("plan");
    w.returns("plan");
    assert!(w.records.orderly(), "the index of the records is kept");
    let last = Seq(w.records.next_place().0 - 1);
    let before = entries_read();
    let decision = decide_before(&w.flow, &w.records, Room::FREE, Some(last));
    (decision, entries_read() - before)
}

// The decision before the latest place of a work that went round three times reads as many entries as that of a work
// that went round once, and decides alike: the index finds what the walk reads before the place, the lists it keeps
// whole among it, by halving them. Fails where a reading before a place reads the history before it, or reads a list
// whole.
#[test]
fn a_decision_before_a_recent_place_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let (short, read_short) = read_to_decide_before_the_last(1);
    let (long, read_long) = read_to_decide_before_the_last(3);
    assert_eq!(
        std::mem::discriminant(&short),
        std::mem::discriminant(&long),
        "{short:?} against {long:?}"
    );
    assert!(read_short > 0, "the walk read nothing");
    assert_eq!(
        read_long, read_short,
        "entries read after three times round and after one"
    );
}

/// How many entries deciding a work whose cell never ran reads, as its records stand and before its latest place, once
/// the index of its records is kept: a person wrote the block the cell watches this many times, each write followed by a
/// pause and its letting on.
fn read_as_they_stand_and_before(writes: u64) -> (u64, u64) {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    for _ in 0..writes {
        w.person_writes("p");
        w.pause();
        w.resume();
    }
    assert!(w.records.orderly(), "the index of the records is kept");
    let read = entries_read();
    decide_in(&w.flow, &w.records, Room::FREE);
    let stand = entries_read() - read;
    let last = Seq(w.records.next_place().0 - 1);
    let read = entries_read();
    decide_before(&w.flow, &w.records, Room::FREE, Some(last));
    (stand, entries_read() - read)
}

// Deciding a work whose cell never ran before its latest place reads what deciding it as its records stand reads, and
// as many entries more after a hundred writes as after ten: what grows with the work's history there is the walk's own,
// which reads as much with no place (51 entries as the records stand and 52 before the latest place after ten writes,
// 4,011 and 4,012 after a thousand, fast run 47998011985). Fails where a reading before a place reads more of a longer
// history than the reading of the records as they stand does.
#[test]
fn deciding_before_a_place_reads_what_deciding_as_the_records_stand_reads_and_no_more_of_a_longer_history() {
    let beyond = |writes: u64| {
        let (stand, before) = read_as_they_stand_and_before(writes);
        before as i64 - stand as i64
    };
    assert_eq!(
        beyond(100),
        beyond(10),
        "entries read before the latest place beyond those read as the records stand, after a hundred writes and after ten"
    );
}
