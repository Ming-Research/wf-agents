//! What says whether, how and where a work ended, read as its records stand: whether a cancel or a merge outside the
//! engine stands, where its merge landed, whether what it held was let go, where it ended and whether it is being
//! stopped. Of records in the order of their places each is read through the index kept of them, of each list its last
//! entries and the first landing the index keeps; of others, of every entry. So each reads what the same entries listed
//! in the other order read, and as many entries of a long history as of a short one.

use decide::{Records, Started, ended_at, entries_read, stopping};

use super::*;

/// Every reading of the end of the work on these records: the cancel that stands, the merge outside the engine, where
/// the merge landed, the release since the latest reopen, where a person stopped the work, where it ended as each end
/// says, and how it ends once a round under way comes back.
#[derive(Debug, PartialEq)]
struct Ends {
    cancelled: Option<Seq>,
    merged_outside: Option<Seq>,
    merge_landed: Option<Seq>,
    released: Option<Seq>,
    stopped: Option<Seq>,
    ended_at: [Option<Seq>; 3],
    stopping: Option<End>,
}

fn ends(r: &Records) -> Ends {
    Ends {
        cancelled: r.cancelled(),
        merged_outside: r.merged_outside().map(|outside| outside.at),
        merge_landed: r.merge_landed(),
        released: r.released(),
        stopped: r.stopped(),
        ended_at: [End::Cancelled, End::MergedOutside, End::Merged].map(|end| ended_at(end, r)),
        stopping: stopping(r),
    }
}

/// A work that takes the turn ([`super::past::turned`]): cancelled and reopened, its merge request answered as not
/// landed and a second as landed, and its merge finished; then let go, and reopened, a run of its merge started with a
/// round under way, an answer to a third request that it landed too, as a request for a pull request merged already may
/// be answered, a second cancel and a second release, and the end of its item as merged outside the engine, both while
/// the round is under way.
fn ended_twice() -> World {
    let mut w = super::past::turned();
    let released = w.tick();
    w.records.push_releases(released);
    let reopened = w.tick();
    w.records.push_reopens(reopened);
    let (run, at) = (RunId(w.id()), w.tick());
    w.records.push_started(Started {
        run,
        cell: "land".into(),
        at,
        because: vec![Cause::NoRecord],
        basis: BTreeMap::new(),
    });
    let at = w.tick();
    w.records.push_rounds(Round { run, at });
    let sent = w.merge_is_sent(9);
    w.merge_is_settled(sent, true);
    w.cancel();
    let released = w.tick();
    w.records.push_releases(released);
    w.merge_outside(9);
    w
}

/// Holds each reading of the end of the records as they stood before each of their places, and after the last, to the
/// same reading of the same entries listed in the other order, which are not in the order of their places once a list
/// holds two entries, and are read of every entry.
fn read_alike_at_every_place(full: &Records) {
    assert!(full.orderly(), "the records went on in order");
    assert!(
        !super::before::reversed(full).orderly(),
        "listed in the other order, they are read whole"
    );
    for place in 0..=full.next_place().0 {
        let r = full.before(Seq(place));
        assert_eq!(
            ends(&r),
            ends(&super::before::reversed(&r)),
            "the end before place {place}"
        );
    }
}

// Records with an entry of every kind, and a work cancelled, let go and reopened twice, whose merge landed and which
// was ended outside the engine, each read as they stood before each place. Fails where a reading of the last entries of
// the lists gives another end than the reading of every entry: a cancel read as standing after a reopen, a release
// before the latest reopen read as standing, or a later answer that a merge landed read for the first.
#[test]
fn each_reading_of_the_end_through_the_last_entries_is_the_reading_of_every_entry_at_every_place() {
    read_alike_at_every_place(&super::before::every_kind());
    let w = ended_twice();
    let landed = (w.records.merge_settled.iter())
        .filter(|s| s.landed)
        .map(|s| s.at)
        .collect::<Vec<_>>();
    assert_eq!(
        w.records.merge_landed(),
        landed.first().copied(),
        "the first of {landed:?}"
    );
    assert!(landed.len() == 2 && w.records.released().is_some());
    assert_eq!(stopping(&w.records), Some(End::MergedOutside), "the round is under way");
    read_alike_at_every_place(&w.records);
}

/// How many entries each reading of the end reads of a work that went round this many times, each round a person's
/// write, a run of the cell it runs, and the owner's pause and letting on, and then was cancelled, reopened, answered
/// twice on its merge requests, the second landed, let go and ended outside the engine; once the index kept of its
/// records has been brought up to them.
fn read_of_the_end(rounds: usize) -> (Ends, u64) {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    for _ in 0..rounds {
        w.person_writes("p");
        w.run("a", &[("q", Matters)]);
        w.pause();
        w.resume();
    }
    w.cancel();
    let reopened = w.tick();
    w.records.push_reopens(reopened);
    let first = w.merge_is_sent(7);
    w.merge_is_settled(first, false);
    let second = w.merge_is_sent(8);
    w.merge_is_settled(second, true);
    let released = w.tick();
    w.records.push_releases(released);
    w.merge_outside(8);
    assert!(w.records.orderly(), "the index of the records is kept");
    ends(&w.records);
    let before = entries_read();
    let read = ends(&w.records);
    (read, entries_read() - before)
}

// Each reading of the end of a work that went round twenty times reads as many entries as of one that went round ten
// times. Fails where any of them reads a whole list: the finishes, the returns, the cancels, the reopens, the answers
// to merge requests, the releases or the rounds.
#[test]
fn each_reading_of_the_end_reads_as_many_entries_after_twenty_rounds_as_after_ten() {
    let (short, read_short) = read_of_the_end(10);
    let (long, read_long) = read_of_the_end(20);
    assert!(
        short.merge_landed.is_some() && long.merge_landed.is_some(),
        "{short:?} and {long:?}"
    );
    assert!(read_short > 0, "the readings read nothing");
    assert_eq!(read_long, read_short, "entries read after twenty rounds and after ten");
}
