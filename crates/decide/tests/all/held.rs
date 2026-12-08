//! Records that hold their lists from a place on (`Records::hold_from`): a position stays counted from each list's first
//! entry, so that the index kept of the records reads on from where it read, each list holds its last entry, and a
//! reading that reaches before what is held is refused.

use decide::{Ending, Finished, Records, Returned, Round, RunId, Seq, Started};

/// Adds a run of the cell `write` named `n`, started, its one round begun and ended, and finished where `finished`
/// holds, at the places from `at` on, one each; the place after its last entry.
fn run(records: &mut Records, n: u64, at: u64, finished: bool) -> u64 {
    let run = RunId(n);
    records.push_started(Started {
        run,
        cell: "write".into(),
        at: Seq(at),
        because: Vec::new(),
        basis: Default::default(),
    });
    records.push_rounds(Round { run, at: Seq(at + 1) });
    records.push_returned(Returned {
        run,
        at: Seq(at + 2),
        ended: Ending::CameBack,
        calls_line: None,
    });
    if !finished {
        return at + 3;
    }
    records.push_finished(Finished {
        run,
        at: Seq(at + 3),
        writes: Vec::new(),
        dealt_with: Some(Vec::new()),
        waits_for: None,
    });
    at + 4
}

/// Records of three runs that finished, read through their index and checked, held from the third run's start on.
fn held() -> Records {
    let mut records = Records::default();
    let mut at = 0;
    for n in 1..=3 {
        at = run(&mut records, n, at, true);
    }
    assert!(
        records.started_of(RunId(1)).is_some(),
        "the records are read and checked"
    );
    records.hold_from(Seq(8));
    records
}

// Records held from a place keep each list's positions counted from its first entry, and the index kept of them reads
// the entries added after those it read: a run started after the hold is open, its round is counted, and its start is
// found. Fails where a position moves as entries are dropped, which would send the index to the wrong entry, or where
// the index is built anew from the records, which no longer hold every entry.
#[test]
fn records_held_from_a_place_are_read_on_through_the_index_kept_of_them() {
    let mut records = held();
    assert_eq!((records.started.len(), records.started.held_from()), (3, 2));
    assert!(!records.holds_every_entry());
    run(&mut records, 4, 12, false);
    assert_eq!(records.open_runs(), [RunId(4)]);
    assert_eq!(records.rounds_of(RunId(4)), (1, 1));
    assert_eq!(records.started_of(RunId(4)).map(|s| s.at), Some(Seq(12)));
    assert_eq!(records.started.last().map(|s| s.run), Some(RunId(4)));
}

// A list held from a place past its every entry holds its last entry still, which the next place and the next name of a
// work are read from. Fails where a list is left with none, so that a place or a name is given twice.
#[test]
fn a_list_held_from_a_place_past_its_entries_holds_its_last() {
    let mut records = held();
    records.hold_from(Seq(1_000));
    assert_eq!(records.started.held_from(), 2);
    assert_eq!(records.finished.last().map(|f| f.at), Some(Seq(11)));
}

// A reading of a whole list of records held from a place is refused. Fails where it is given the part held as the whole.
#[test]
#[should_panic(expected = "reaches before the first entry the list holds")]
fn a_whole_list_of_records_held_from_a_place_is_refused() {
    held().started.iter().count();
}

// Records held from a place while the index kept of them has not read every entry dropped are brought up first: the
// index read five runs, five more started, and the records are held from the eighth on; the runs between are read all
// the same, and those still open are found. Fails where the hold drops entries the index never read, which would leave
// runs it does not know.
#[test]
fn records_held_while_the_index_lags_are_read_up_to_every_entry_first() {
    let mut records = Records::default();
    let mut at = 0;
    for n in 1..=5 {
        at = run(&mut records, n, at, true);
    }
    assert!(
        records.open_runs().is_empty(),
        "the index read the five runs that finished"
    );
    // Each of these runs takes three places: the eighth starts two runs after the sixth.
    let eighth = at + 2 * 3;
    for n in 6..=10 {
        at = run(&mut records, n, at, false);
    }
    records.hold_from(Seq(eighth));
    assert_eq!(records.started.held_from(), 7);
    let open: Vec<RunId> = (6..=10).map(RunId).collect();
    assert_eq!(records.open_runs(), open);
    assert_eq!(
        records.started_of(RunId(6)).map(|s| s.run),
        None,
        "the sixth run's start is not held"
    );
}
