//! The index kept with the records between readings: a reading through it gives what the same reading through an
//! index built anew gives, at every place of a work, of works that went on in order and of records at fault, and after
//! a reading that renames entries in place. Built with debug assertions, as the tests are, every reading that catches
//! the index kept up by the entries added also holds it to the one built anew, and its check to the whole check.

use decide::questions::{Standing, asked_alike_since, questions_before};
use decide::records::{CallEvidence, CallProgress, HaltId, WaitDisposition};
use decide::{
    Answered, CellId, Finished, Halted, Lists, Pause, Questioned, Reading, Records, Room, Started, Writer, decide_in,
    entries_read, indexes_built, latest_by_cell, latest_letting_on, latest_ruled, latest_version, lettings_on, runs_on,
    seen_by, streaks, told, told_before, version_from_end, version_places, versions, versions_from, view,
};

use super::*;

/// Every entry of the records, as the number of its list, its position there and its place, in the order of their
/// places; at one place, in the order of the lists.
fn entries(r: &Records) -> Vec<(usize, usize, Seq)> {
    let lists: [Vec<Seq>; 25] = [
        r.started.iter().map(|e| e.at).collect(),
        r.rounds.iter().map(|e| e.at).collect(),
        r.returned.iter().map(|e| e.at).collect(),
        r.halted.iter().map(|e| e.at).collect(),
        r.done.iter().map(|e| e.at).collect(),
        r.held.iter().map(|e| e.at).collect(),
        r.finished.iter().map(|e| e.at).collect(),
        r.abandoned.iter().map(|e| e.at).collect(),
        r.put_in.iter().map(|e| e.at).collect(),
        r.hurried.iter().map(|e| e.at).collect(),
        r.written.iter().map(|e| e.at).collect(),
        r.questions.iter().map(|e| e.at).collect(),
        r.answers.iter().map(|e| e.at).collect(),
        r.let_go.iter().map(|e| e.at).collect(),
        r.pauses.iter().map(|e| e.at).collect(),
        r.follows.iter().map(|e| e.at).collect(),
        r.clears.iter().map(|e| e.at).collect(),
        r.read_marks.iter().map(|e| e.at).collect(),
        r.merge_sent.iter().map(|e| e.at).collect(),
        r.merge_settled.iter().map(|e| e.at).collect(),
        r.cancels.to_vec(),
        r.reopens.to_vec(),
        r.outside_merges.iter().map(|e| e.at).collect(),
        r.releases.to_vec(),
        r.gathered.iter().map(|e| e.at).collect(),
    ];
    let mut all: Vec<(usize, usize, Seq)> = Vec::new();
    for (list, places) in lists.iter().enumerate() {
        all.extend(places.iter().enumerate().map(|(i, at)| (list, i, *at)));
    }
    all.sort_by_key(|&(_, _, at)| at);
    all
}

/// Adds to `grown` the entry of `full` at this position of the list of this number ([`entries`]).
fn add(grown: &mut Records, full: &Records, list: usize, i: usize) {
    match list {
        0 => grown.push_started(full.started[i].clone()),
        1 => grown.push_rounds(full.rounds[i].clone()),
        2 => grown.push_returned(full.returned[i].clone()),
        3 => grown.push_halted(full.halted[i].clone()),
        4 => grown.push_done(full.done[i].clone()),
        5 => grown.push_held(full.held[i].clone()),
        6 => grown.push_finished(full.finished[i].clone()),
        7 => grown.push_abandoned(full.abandoned[i].clone()),
        8 => grown.push_put_in(full.put_in[i].clone()),
        9 => grown.push_hurried(full.hurried[i].clone()),
        10 => grown.push_written(full.written[i].clone()),
        11 => grown.push_questions(full.questions[i].clone()),
        12 => grown.push_answers(full.answers[i].clone()),
        13 => grown.push_let_go(full.let_go[i].clone()),
        14 => grown.push_pauses(full.pauses[i].clone()),
        15 => grown.push_follows(full.follows[i].clone()),
        16 => grown.push_clears(full.clears[i].clone()),
        17 => grown.push_read_marks(full.read_marks[i].clone()),
        18 => grown.push_merge_sent(full.merge_sent[i].clone()),
        19 => grown.push_merge_settled(full.merge_settled[i].clone()),
        20 => grown.push_cancels(full.cancels[i]),
        21 => grown.push_reopens(full.reopens[i]),
        22 => grown.push_outside_merges(full.outside_merges[i].clone()),
        23 => grown.push_releases(full.releases[i]),
        24 => grown.push_gathered(full.gathered[i].clone()),
        _ => unreachable!("the records hold 25 lists"),
    }
}

/// Builds the records up entry by entry in the order of their places, reading them through their kept index after
/// each entry, and holds each reading to the same reading through an index built anew: the decision, the view, the rows
/// of runs that only ask for calls, and of each run what it was told, its rounds and whether it is open.
fn grows_alike(flow: &Flow, full: &Records) {
    let mut grown = Records::default();
    for (list, i, at) in entries(full) {
        add(&mut grown, full, list, i);
        let mut anew = grown.clone();
        anew.forget_index();
        let what = format!("with the entry at {at:?}");
        assert_eq!(
            decide_in(flow, &grown, Room::FREE),
            decide_in(flow, &anew, Room::FREE),
            "the decision {what}"
        );
        assert_eq!(view(flow, &grown), view(flow, &anew), "the view {what}");
        assert_eq!(streaks(&grown), streaks(&anew), "the rows of runs {what}");
        for run in grown.started.iter().map(|s| s.run).collect::<Vec<_>>() {
            assert_eq!(
                told(flow, &grown, run),
                told(flow, &anew, run),
                "what {run:?} was told {what}"
            );
            assert_eq!(
                grown.rounds_of(run),
                anew.rounds_of(run),
                "the rounds of {run:?} {what}"
            );
            assert_eq!(
                grown.run_open(run),
                anew.run_open(run),
                "whether {run:?} is open {what}"
            );
        }
    }
}

/// Holds the readings an entry of a round reads the versions of a datum by, as the records stood before the place, to
/// what the walk reads of the whole of each block's versions then (`seen`): the blocks that run the cell; each block's
/// versions from its middle version on; the latest a run of the cell wrote; the latest point the owner ruled on; and
/// the one two from the latest.
fn read_from_alike(flow: &Flow, full: &Records, cell: &CellId, seen: &decide::Seen, before: Seq, what: &str) {
    assert_eq!(
        runs_on(flow, full, cell, Some(before)),
        seen.runs_on,
        "the blocks that run the cell {what}"
    );
    let middle = |versions: &[decide::VersionView]| versions.get(versions.len() / 2).map(|v| v.at);
    let from: Vec<(&BlockId, Option<Seq>)> = (seen.blocks.iter()).map(|(block, all)| (block, middle(all))).collect();
    let tails: std::collections::BTreeMap<BlockId, Vec<decide::VersionView>> = (from.iter())
        .map(|(block, from)| {
            let all = &seen.blocks[*block];
            let tail = all
                .iter()
                .filter(|v| from.is_none_or(|from| v.at >= from))
                .cloned()
                .collect();
            ((*block).clone(), tail)
        })
        .collect();
    assert_eq!(
        versions_from(flow, full, &from, Some(before)),
        tails,
        "the versions from a place {what}"
    );
    for (block, all) in &seen.blocks {
        let by_cell = |run: RunId| full.started_of(run).is_some_and(|s| &s.cell == cell);
        let of_cell = |v: &&decide::VersionView| matches!(v.by, Writer::Run(run) if by_cell(run));
        assert_eq!(
            latest_by_cell(flow, full, block, cell, Some(before)),
            all.iter().rev().find(of_cell).map(|v| v.at),
            "the latest of {block} the cell wrote {what}"
        );
        assert_eq!(
            latest_ruled(flow, full, block, Some(before)),
            all.iter().rev().find(|v| v.ruled).map(|v| v.at),
            "the latest point of {block} ruled on {what}"
        );
        assert_eq!(
            version_from_end(flow, full, block, 2, Some(before)),
            all.len().checked_sub(2).map(|k| all[k].at),
            "the version of {block} two from the latest {what}"
        );
    }
}

/// Reads the records as they stood before each of these places through their index: what each run open then was told,
/// and what the walk reads of its cell and of the blocks the cell runs on or writes; and, before the last of them, the
/// places of each block's versions. Built with debug assertions, as the tests are, each of these readings holds itself
/// to the same reading of a copy of the records with only the entries before the place ([`told_before`], [`seen_by`],
/// [`version_places`]), so that each place is read once here; built without, the test holds each to the copy itself.
/// With `from`, what the walk reads of each block is held to the readings an entry of a round reads versions by too
/// ([`read_from_alike`]): of the records with an entry of every kind alone, as each place's every reading costs time.
fn read_before_alike(flow: &Flow, full: &Records, places: impl IntoIterator<Item = Seq>, from: bool) {
    let mut last = None;
    for before in places {
        let copy = (!cfg!(debug_assertions)).then(|| full.before(before));
        let ended = |run: RunId| {
            (full.finished.iter()).any(|f| f.run == run && f.at < before)
                || (full.abandoned.iter()).any(|a| a.run == run && a.at < before)
        };
        let open = (full.started.iter()).filter(|s| s.at < before && !ended(s.run));
        for started in open {
            let what = format!("before {before:?}, of {:?}", started.run);
            let read = told_before(flow, full, started.run, before);
            if let Some(copy) = &copy {
                assert_eq!(read, told(flow, copy, started.run), "what the run was told {what}");
            }
            let cell = (flow.cells().iter()).find(|c| c.id == started.cell);
            let blocks: Vec<&BlockId> = cell
                .into_iter()
                .flat_map(|c| c.runs_on.iter().chain(&c.outputs))
                .collect();
            let seen = seen_by(flow, full, &started.cell, &blocks, Some(before));
            if let Some(copy) = &copy {
                assert_eq!(
                    seen,
                    seen_by(flow, copy, &started.cell, &blocks, None),
                    "what the walk reads {what}"
                );
            }
            if from {
                read_from_alike(flow, full, &started.cell, &seen, before, &what);
            }
        }
        last = Some(before);
    }
    let copy = last.filter(|_| !cfg!(debug_assertions)).map(|last| full.before(last));
    for block in versions(full).keys() {
        let places = version_places(full, block, last);
        if let Some(copy) = &copy {
            assert_eq!(
                places,
                version_places(copy, block, None),
                "the places of {block}'s versions"
            );
        }
    }
}

// The latest version of each block before each place of a work's second time round, and of records with an entry of
// every kind, is that of a copy of the records made at the place: read twice, so that the second reading's debug check
// reads the copy kept with the index for the place, and at a place past the next one, where the check makes a copy
// anew. Fails where a copy kept with the index for a place holds other entries than the records before it.
#[test]
fn the_latest_version_before_each_place_is_that_of_a_copy_made_at_the_place() {
    let mut w = super::bounded::work();
    super::bounded::time_round(&mut w);
    super::bounded::time_round(&mut w);
    let every = super::before::every_kind();
    for full in [&w.records, &every] {
        for before in (0..=full.next_place().0 + 1).map(Seq) {
            let copy = full.before(before);
            for block in versions(full).keys() {
                let latest = latest_version(&copy, block, None);
                let what = format!("of {block} before {before:?}");
                assert_eq!(latest_version(full, block, Some(before)), latest, "{what}");
                assert_eq!(latest_version(full, block, Some(before)), latest, "{what}, read again");
            }
        }
    }
}

// A work's second time round, and records with an entry of every kind, read as they stood before each of their places:
// fails where a reading through the index of the whole records gives another answer than a copy of them.
#[test]
fn records_read_before_a_place_read_as_a_copy_of_them_with_only_the_entries_before_it() {
    let mut w = super::bounded::work();
    super::bounded::time_round(&mut w);
    let second = w.records.next_place();
    super::bounded::time_round(&mut w);
    read_before_alike(
        &w.flow,
        &w.records,
        (second.0..=w.records.next_place().0).map(Seq),
        false,
    );
    let w = World::with_gate(vec![cell("a", &["p", "words"], &["q"]), cell("b", &[], &[])]);
    let every = super::before::every_kind();
    read_before_alike(&w.flow, &every, (0..=every.next_place().0).map(Seq), true);
}

#[test]
fn records_with_their_kept_index_can_be_read_from_any_thread() {
    fn read_anywhere<T: Send + Sync>() {}
    read_anywhere::<Records>();
}

#[test]
fn a_waits_latest_disposition_is_read_without_scanning_unrelated_progress() {
    let wait = WaitDisposition {
        work: 1,
        reference: "#1/question/1".into(),
    };
    let mut records = Records::default();
    let mut keep = |at, evidence| {
        records.push_call_progress(CallProgress {
            at: Seq(at),
            evidence: CallEvidence::Disposed {
                halt: HaltId(at),
                waits: vec![evidence],
            },
        });
    };
    keep(1, wait.clone());
    for at in 2..1000 {
        keep(
            at,
            WaitDisposition {
                work: at,
                reference: wait.reference.clone(),
            },
        );
    }
    assert!(records.wait_disposed_after(&wait, Seq(0)));
    let before = entries_read();
    assert!(!records.wait_disposed_after(&wait, Seq(1)));
    assert!(records.wait_disposed_after(&wait, Seq(0)));
    assert!(entries_read() - before <= 2);
    records.push_call_progress(CallProgress {
        at: Seq(1000),
        evidence: CallEvidence::Disposed {
            halt: HaltId(1000),
            waits: vec![wait.clone()],
        },
    });
    assert!(records.wait_disposed_after(&wait, Seq(999)));
    assert!(!records.wait_disposed_after(&wait, Seq(1000)));
}

// Records with no index kept, read once, build their whole index once, built with debug assertions too: the index built
// anew in the reading is not built a second time to be held to itself. Read again with nothing added, they build none
// in either build: no entry can have changed in place behind the index kept. Once an entry is added, the reading catches
// the index up by that entry alone, and builds it once more built with debug assertions, to hold the index caught up to
// it, and not at all without. Fails where a reading of records with no index kept builds the index twice, a reading with
// nothing added builds one, or an index caught up is no longer held to one built anew.
#[test]
fn records_with_no_index_kept_are_indexed_once_and_their_kept_index_held_to_a_new_one_after() {
    let mut w = super::bounded::work();
    super::bounded::time_round(&mut w);
    let full = &w.records;
    let all = entries(full);
    let ((last_list, last_i, _), before_last) = all.split_last().expect("the work has entries");
    let mut records = Records::default();
    for &(list, i, _) in before_last {
        add(&mut records, full, list, i);
    }
    let open_at_the_end = full.open_runs();
    let held = u64::from(cfg!(debug_assertions));
    let built = indexes_built();
    let open = records.open_runs();
    assert_eq!(indexes_built() - built, 1, "the indexes the first reading built");
    let built = indexes_built();
    assert_eq!(records.open_runs(), open);
    assert_eq!(
        indexes_built() - built,
        0,
        "the indexes a reading with nothing added built"
    );
    add(&mut records, full, *last_list, *last_i);
    let (built, read) = (indexes_built(), entries_read());
    assert_eq!(records.open_runs(), open_at_the_end);
    assert_eq!(
        entries_read() - read,
        1,
        "the entries a reading after one more entry caught the index up by"
    );
    assert_eq!(
        indexes_built() - built,
        held,
        "the indexes a reading after one more entry built"
    );
}

// Records caught up by one entry at a time after their index was built anew hold the index caught up to one built anew
// at the first catch-up and at every third after it, built with debug assertions, and at no other: catch-ups 1, 4 and
// 7 of eight. A copy made after the second catch-up shares the count and goes on to hold the same ones. Fails where
// the check holds another catch-up, skips the first after a build anew, or a copy skips or doubles a turn.
#[test]
fn a_kept_index_is_held_to_one_built_anew_at_its_first_catch_up_and_every_third_after() {
    let mut w = super::bounded::work();
    super::bounded::time_round(&mut w);
    let full = &w.records;
    let all = entries(full);
    assert!(all.len() > 9, "the work has entries enough");
    let mut records = Records::default();
    add(&mut records, full, all[0].0, all[0].1);
    records.open_runs();
    // Adds the next entry to the records and reads them, and says whether the reading built an index, having caught
    // the index up by that entry alone.
    let catch_up = |records: &mut Records, (list, i, at): (usize, usize, Seq)| {
        add(records, full, list, i);
        let (built, read) = (indexes_built(), entries_read());
        records.open_runs();
        assert_eq!(
            entries_read() - read,
            1,
            "the reading caught the index up by the entry at {at:?}"
        );
        indexes_built() > built
    };
    let mut held = Vec::new();
    let mut copy = None;
    for (n, &entry) in all[1..9].iter().enumerate() {
        if catch_up(&mut records, entry) {
            held.push(n + 1);
        }
        if n + 1 == 2 {
            copy = Some(records.clone());
        }
    }
    let expected: Vec<usize> = if cfg!(debug_assertions) {
        vec![1, 4, 7]
    } else {
        Vec::new()
    };
    assert_eq!(held, expected, "the catch-ups held");
    let mut copy = copy.expect("a copy was made");
    let mut copy_held = Vec::new();
    for (n, &entry) in all[3..9].iter().enumerate() {
        if catch_up(&mut copy, entry) {
            copy_held.push(n + 3);
        }
    }
    let expected: Vec<usize> = if cfg!(debug_assertions) { vec![4, 7] } else { Vec::new() };
    assert_eq!(copy_held, expected, "the catch-ups of the copy held");
}

// Records read, and then changed in place through the one way to change an entry once added, are read next as records
// with no index kept: the reading builds the whole index once, built with debug assertions too, and reads every entry,
// and it gives what the changed records give. Fails where a change in place leaves the index kept of the records before
// it, which the next reading would take again as it is, with nothing added.
#[test]
fn records_changed_in_place_are_read_next_as_records_with_no_index_kept() {
    let (w, run) = ran_once();
    let mut records = w.records.clone();
    assert!(records.open_runs().is_empty(), "the run finished");
    records.change_in_place(|lists| lists.finished.pop());
    let (built, read) = (indexes_built(), entries_read());
    assert_eq!(records.open_runs(), [run], "the run's finish was taken out");
    assert_eq!(
        indexes_built() - built,
        1,
        "the indexes the reading after the change built"
    );
    assert_eq!(
        entries_read() - read,
        entries(&records).len() as u64,
        "the entries the reading after the change read"
    );
}

// A work that went round twice, holding every kind of entry the walk reads, read after each of its entries: fails
// where bringing the index up by an entry gives another index than building it anew. It runs in the nightly group
// `decide-every-place` (`.config/nightly.toml`), and before every merge that changes what it is built from.
#[test]
fn the_kept_index_reads_as_one_built_anew_at_every_place_of_a_work_that_went_round_twice() {
    let mut w = super::bounded::work();
    super::bounded::time_round(&mut w);
    super::bounded::time_round(&mut w);
    grows_alike(&w.flow, &w.records);
}

// Records with an entry of every kind each list can hold, read after each of their entries: fails where bringing the
// index up by an entry of some kind gives another index than building it anew.
#[test]
fn the_kept_index_reads_as_one_built_anew_at_every_place_of_records_with_every_kind_of_entry() {
    let w = World::with_gate(vec![cell("a", &["p", "words"], &["q"]), cell("b", &[], &[])]);
    grows_alike(&w.flow, &super::before::every_kind());
}

// The latest place of the records, read through their kept index and the entries added since, is the latest of every
// entry, after each entry of a work that went round twice and of records with an entry of every kind: with the index
// kept as the entry is added, kept from up to two entries back, and with none kept; and of records given an entry out of
// order after their index was kept. Fails where the latest place misses an entry added since the index was read, or
// reads the kept index past entries that do not go on in order from it.
#[test]
fn the_latest_place_read_through_the_kept_index_is_the_latest_of_every_entry() {
    let next = |records: &Records| records.latest_place().map_or(Seq(0), |latest| Seq(latest.0 + 1));
    let mut w = super::bounded::work();
    super::bounded::time_round(&mut w);
    super::bounded::time_round(&mut w);
    let every = super::before::every_kind();
    for full in [&w.records, &every] {
        let mut grown = Records::default();
        for (n, (list, i, at)) in entries(full).into_iter().enumerate() {
            add(&mut grown, full, list, i);
            // The index is kept as every third entry is added, and is behind by one or two entries between.
            if n % 3 == 0 {
                grown.open_runs();
            }
            assert_eq!(next(&grown), grown.next_place(), "with the entry at {at:?}");
            let mut none = grown.clone();
            none.forget_index();
            assert_eq!(next(&none), grown.next_place(), "with no index kept, at {at:?}");
        }
    }
    let mut records = every.clone();
    records.open_runs();
    records.push_cancels(Seq(0));
    assert_eq!(next(&records), every.next_place(), "with an entry out of order");
}

// Two indexes' cells are held alike where they differ only in cells with nothing kept of them, and not where one has a
// cell with something kept that the other lacks, or the same cell with another value: what the comparison of a kept
// index with one built anew holds its cells to. Fails where an empty cell makes two indexes differ, or where a cell
// with something kept goes unseen.
#[test]
fn cells_are_alike_but_for_cells_with_nothing_kept() {
    use std::collections::BTreeMap;
    let alike = |a: &[(u32, &str)], b: &[(u32, &str)]| {
        let map = |entries: &[(u32, &str)]| {
            entries
                .iter()
                .map(|&(k, v)| (k, v.to_owned()))
                .collect::<BTreeMap<_, _>>()
        };
        decide::alike_but_nothing(&map(a), &map(b), &String::new())
    };
    assert!(
        alike(&[(1, "x"), (2, "")], &[(1, "x"), (3, "")]),
        "differing only in empty cells"
    );
    assert!(alike(&[(1, "x")], &[(1, "x"), (2, "")]), "one empty cell more");
    assert!(
        !alike(&[(1, "x")], &[(1, "x"), (2, "y")]),
        "a cell with something kept more"
    );
    assert!(
        !alike(&[(1, "x"), (2, "y")], &[(1, "x")]),
        "a cell with something kept fewer"
    );
    assert!(!alike(&[(1, "x")], &[(1, "z")]), "a cell with another value");
    assert!(!alike(&[(1, "x")], &[(2, "x")]), "the same value under another cell");
}

/// A work whose cell `a` ran once, its round having come back and its run finished writing `q`: the run and the place
/// of its finish.
fn ran_once() -> (World, RunId) {
    let mut w = World::with_gate(vec![cell("a", &["p"], &["q"])]);
    w.person_writes("p");
    let run = w.start("a");
    w.returns("a");
    w.finish("a", &[("q", Matters)]);
    (w, run)
}

/// Adds an entry at fault to a work, given the run of it that finished.
type AddFault = fn(&mut World, RunId);

// Records whose last entry is at fault, of each kind the check of the entries added looks for, read after each entry:
// fails where the check of the entries added misses a fault or names another than the whole check.
#[test]
fn the_check_of_the_entries_added_finds_what_the_whole_check_finds_at_every_place() {
    let faults: Vec<(&str, AddFault)> = vec![
        ("a round of a run that never started", |w, _| {
            let at = w.tick();
            w.records.push_rounds(Round { run: RunId(99), at });
        }),
        ("a return with no round", |w, run| {
            let at = w.tick();
            w.records.push_returned(Returned {
                run,
                at,
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
        }),
        ("a run started twice", |w, _| {
            let mut again = w.records.started[0].clone();
            again.at = w.tick();
            w.records.push_started(again);
        }),
        ("a run finished twice", |w, run| {
            let at = w.tick();
            w.records.push_finished(Finished {
                run,
                at,
                writes: Vec::new(),
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
        }),
        ("a run finished and abandoned", |w, run| {
            let at = w.tick();
            w.records.push_abandoned(Abandoned {
                run,
                at,
                guarded: false,
                why: None,
            });
        }),
        ("the result of a call never made", |w, _| {
            let at = w.tick();
            w.records.push_done(Done { halt: HaltId(77), at });
        }),
        ("a call made after its run finished", |w, run| {
            let at = w.tick();
            w.records.push_halted(Halted {
                halt: HaltId(78),
                run,
                on: None,
                at,
            });
        }),
        ("a version put in that is no version", |w, run| {
            let at = w.tick();
            w.records.push_put_in(PutIn {
                adopted_main: false,
                run,
                block: "p".into(),
                version: Seq(999),
                at,
            });
        }),
        ("an answer to no question", |w, _| {
            let at = w.tick();
            w.records.push_answers(Answered {
                question: "none".to_string(),
                version: Seq(1),
                option: 1,
                why: None,
                at,
            });
        }),
        ("a reopen with no cancel", |w, _| {
            let at = w.tick();
            w.records.push_reopens(at);
        }),
        ("two entries at one place", |w, _| {
            let at = w.records.started[0].at;
            w.records.push_cancels(at);
        }),
        ("a finish writing one block twice", |w, _| {
            w.person_writes("p");
            let again = w.start("a");
            let write = Write {
                block: "q".into(),
                meaning_unchanged: false,
                value: None,
                empty: false,
            };
            let at = w.tick();
            w.records.push_finished(Finished {
                run: again,
                at,
                writes: vec![write.clone(), write],
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
        }),
        ("a finish dealing with a block it was never given", |w, _| {
            w.person_writes("p");
            let again = w.start("a");
            let at = w.tick();
            w.records.push_finished(Finished {
                run: again,
                at,
                writes: Vec::new(),
                dealt_with: Some(vec!["r".into()]),
                waits_for: None,
                waits_for_questions: None,
            });
        }),
    ];
    for (what, fault) in faults {
        let (mut w, run) = ran_once();
        fault(&mut w, run);
        assert!(
            matches!(decide_in(&w.flow, &w.records, Room::FREE), Decision::Fault(_)),
            "{what} is a fault"
        );
        grows_alike(&w.flow, &w.records);
    }
}

// Records read, then read through a reading that renames one of their cells in place, as a work's records are when it
// is put on a later version of its flow: fails where the kept index still names the cell as it was.
#[test]
fn records_read_through_a_reading_that_renames_a_cell_decide_as_records_read_anew() {
    let (mut w, _) = ran_once();
    w.person_writes("p");
    assert!(matches!(w.decide(), Decision::Run { .. }), "{:?}", w.decide());
    let renamed = World::with_gate(vec![cell("b", &["p"], &["q"])]);
    let reading = Reading {
        cells: [("a".into(), "b".into())].into(),
        blocks: Default::default(),
    };
    let at = w.tick();
    reading.read(&mut w.records, at);
    let mut anew = w.records.clone();
    anew.forget_index();
    assert_eq!(
        decide_in(&renamed.flow, &w.records, Room::FREE),
        decide_in(&renamed.flow, &anew, Room::FREE)
    );
    assert_eq!(view(&renamed.flow, &w.records), view(&renamed.flow, &anew));
}

/// The places the versions of the block were written at, read entry by entry from the lists of the records: each
/// write of it by a person or from outside, and each finish of a run that wrote it, each place once, in order.
fn places_read(records: &Records, datum: &BlockId) -> Vec<Seq> {
    let of = |block: &BlockId| block == datum;
    let people = (records.written.iter()).filter(|w| of(&w.block)).map(|w| w.at);
    let runs = (records.finished.iter())
        .filter(|f| f.writes.iter().any(|w| of(&w.block)))
        .map(|f| f.at);
    let mut places: Vec<Seq> = people.chain(runs).collect();
    places.sort();
    places.dedup();
    places
}

/// The work's own lettings on, read entry by entry from the pauses sorted by their places: each letting on that lifts
/// a pause written in no batch, or that lifts none.
fn lettings_on_read(records: &Records) -> Vec<&Pause> {
    let mut all: Vec<&Pause> = records.pauses.iter().collect();
    all.sort_by_key(|p| p.at);
    let mut lifted: Option<&Pause> = None;
    let mut own = Vec::new();
    for pause in all {
        if pause.paused {
            lifted = Some(pause);
        } else {
            if lifted.is_none_or(|lifted| lifted.batch.is_none()) {
                own.push(pause);
            }
            lifted = None;
        }
    }
    own
}

// Records with an entry of every kind, built up entry by entry and read through their index after each: each block's
// versions, numbered, placed and counted as the lists give them read entry by entry; the questions as they stood before
// the latest entry, as a copy of the records gives them (built with debug assertions, as the tests are, the reading
// holds itself to the copy); and the work's own lettings on, and the latest of them, as the pauses give them sorted.
// Fails where a reading through the index gives another answer than the records read entry by entry.
#[test]
fn versions_questions_and_lettings_on_read_through_the_index_read_as_the_records_entry_by_entry() {
    let full = super::before::every_kind();
    let mut grown = Records::default();
    for (list, i, at) in entries(&full) {
        add(&mut grown, &full, list, i);
        let what = format!("with the entry at {at:?}");
        let blocks: Vec<BlockId> = versions(&grown).into_keys().collect();
        for datum in &blocks {
            let places = places_read(&grown, datum);
            assert_eq!(grown.next_number(datum), places.len() as u64 + 1, "{datum:?} {what}");
            for (k, place) in [(0, places.first()), (places.len().saturating_sub(1), places.last())] {
                let Some(place) = place else { continue };
                assert_eq!(grown.number(datum, *place), Some(k as u64 + 1), "{datum:?} {what}");
                assert_eq!(grown.place(datum, k as u64 + 1), Some(*place), "{datum:?} {what}");
            }
            assert_eq!(grown.number(datum, Seq(0)), None, "{datum:?} {what}");
            assert_eq!(grown.place(datum, places.len() as u64 + 1), None, "{datum:?} {what}");
        }
        decide::questions::questions_before(&grown, at);
        assert_eq!(lettings_on(&grown), lettings_on_read(&grown), "the lettings on {what}");
        assert_eq!(
            latest_letting_on(&grown),
            lettings_on_read(&grown).last().copied(),
            "the latest letting on {what}"
        );
    }
}

/// Records of this many versions of one block written by a person, and as many pauses each lifted, every second one
/// written in a batch.
fn written_and_paused(versions: u64) -> Records {
    let mut records = Records::default();
    for n in 0..versions {
        records.push_written(Written {
            block: "p".into(),
            by: decide::Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(3 * n + 1),
        });
        for (paused, at) in [(true, 3 * n + 2), (false, 3 * n + 3)] {
            records.push_pauses(Pause {
                paused,
                at: Seq(at),
                by: Pauser::Person,
                why: None,
                waits_for: Vec::new(),
                batch: (paused && n % 2 == 1).then_some(n),
                waits_on_owner: false,
            });
        }
    }
    records
}

/// How many entries each reading read through the index, once one more version of `p` is written after these records
/// were read: bringing the index up to it, with the next number; the version's number and its place; and the latest
/// letting on.
fn read_for_one_more(mut records: Records) -> [u64; 3] {
    let block = BlockId::from("p");
    records.next_number(&block);
    let at = records.next_place();
    records.push_written(Written {
        block: block.clone(),
        by: decide::Outsider::Person,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        exchange: None,
        at,
    });
    let before = decide::entries_read();
    let count = records.next_number(&block) - 1;
    let caught = decide::entries_read() - before;
    let before = decide::entries_read();
    assert_eq!(records.number(&block, at), Some(count));
    assert_eq!(records.place(&block, count), Some(at));
    let numbered = decide::entries_read() - before;
    let before = decide::entries_read();
    assert!(latest_letting_on(&records).is_some(), "a letting on of the work's own");
    [caught, numbered, decide::entries_read() - before]
}

// One more version of a block read for its number, its place and the next number, and the latest letting on read beside
// them, read as many entries of records of a thousand versions and pauses as of ten: the version brought into the
// index, the version found by its place and by its number, and the latest letting on of the work's own as the index
// keeps it, past the lettings on of batches after it, and nothing of the earlier ones. Each reading counts what it
// reads, so that one that reads the writes or the pauses one by one reads more of the longer records, and one that
// reads them without counting reads none. Fails where a reading goes through the writes or the pauses one by one, or
// reads what it does not count.
#[test]
fn one_more_version_is_numbered_reading_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let (short, long) = (
        read_for_one_more(written_and_paused(10)),
        read_for_one_more(written_and_paused(1_000)),
    );
    assert_eq!(short[0], 1, "the version written is brought into the index");
    assert_eq!(
        short[1], 2,
        "the version is read once for its number and once for its place"
    );
    assert_eq!(
        short[2], 1,
        "the latest letting on of the work's own, as the index keeps it"
    );
    assert_eq!(long, short);
}

/// The latest question before the place, and the place of the latest answer before it, read entry by entry.
fn asked_and_answered_read(records: &Records, at: Seq) -> (Option<&Questioned>, Option<Seq>) {
    let asked = (records.questions.iter()).filter(|q| q.at < at).max_by_key(|q| q.at);
    let answered = (records.answers.iter()).filter(|a| a.at < at).map(|a| a.at).max();
    (asked, answered)
}

/// Run 1 of cell `a` asks question `q<n>`, the engine asking every third, and the owner answers it, the answer written
/// as a version of the block of answers from outside: the version's place.
fn ask_and_answer(records: &mut Records, n: u64) -> Seq {
    let asked = Seq(3 * n + 1);
    records.push_questions(Questioned {
        name: format!("q{n}"),
        cell: "a".into(),
        run: RunId(1),
        engine: n % 3 == 2,
        waits: true,
        withdrawn: false,
        at: asked,
    });
    records.push_answers(Answered {
        question: format!("q{n}"),
        version: asked,
        option: 1,
        why: None,
        at: Seq(asked.0 + 1),
    });
    let written = Seq(asked.0 + 2);
    records.push_written(Written {
        block: "answers".into(),
        by: decide::Outsider::Outside,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        exchange: None,
        at: written,
    });
    written
}

/// Records of run 1 of cell `a`, started first, that asked this many questions, each answered ([`ask_and_answer`]).
fn asked_and_answered(questions: u64) -> Records {
    let mut records = Records::from(Lists {
        started: vec![Started {
            run: RunId(1),
            cell: "a".into(),
            at: Seq(0),
            because: vec![Cause::NoRecord],
            basis: BTreeMap::new(),
        }]
        .into(),
        ..Lists::default()
    });
    for n in 0..questions {
        ask_and_answer(&mut records, n);
    }
    records
}

// The latest question before each place, and the latest answer's place before it, read by halving the questions and
// the answers where both are in order, are those the records read entry by entry give: of records in order, and of
// records whose cancels alone are out of order, which are halved all the same; and so are they of records whose
// questions and answers are out of order, which are read whole. Fails where the halving gives another question or
// answer than the whole reading, halves lists that are not in order, or reads whole questions and answers in order
// because another list is not.
#[test]
fn the_question_and_answer_before_a_place_read_as_the_records_entry_by_entry_in_order_or_not() {
    let in_order = asked_and_answered(4);
    assert!(in_order.orderly());
    // Each built anew, so that no index was read of them in order.
    let mut cancels_out_of_order = asked_and_answered(4);
    cancels_out_of_order.extend_cancels([Seq(14), Seq(13)]);
    assert!(!cancels_out_of_order.orderly());
    let mut out_of_order = asked_and_answered(4);
    out_of_order.change_in_place(|lists| {
        lists.questions.reverse();
        lists.answers.reverse();
    });
    assert!(!out_of_order.orderly());
    for (records, halved) in [(&in_order, true), (&cancels_out_of_order, true), (&out_of_order, false)] {
        for at in 0..=14 {
            let before = decide::entries_read();
            let read = records.asked_and_answered_before(Seq(at));
            let counted = decide::entries_read() - before;
            assert_eq!(read, asked_and_answered_read(records, Seq(at)), "before {at}");
            // Halved, the question and the answer found are what is read, besides the index built at the first reading.
            if halved && at > 0 {
                assert!(counted <= 2, "{counted} read before {at}");
            }
        }
    }
}

/// How many entries reading the question and answer before one more version of answers read, once that version and
/// its question and answer are added after these records were read: the three brought into the index, and the question
/// and answer found.
fn read_for_one_more_answer(mut records: Records, questions: u64) -> u64 {
    assert!(records.orderly(), "the records' index is built");
    let at = ask_and_answer(&mut records, questions);
    let before = decide::entries_read();
    let (asked, answered) = records.asked_and_answered_before(at);
    let read = decide::entries_read() - before;
    assert_eq!(asked.map(|q| q.name.clone()), Some(format!("q{questions}")));
    assert_eq!(answered, Some(Seq(at.0 - 1)));
    read
}

// One more version of answers is read for who wrote it reading as many entries of records of a thousand questions and
// answers as of ten: the entries added, brought into the index, and the question and the answer found by halving.
// Fails where the reading goes through the questions or the answers one by one.
#[test]
fn one_more_version_of_answers_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let short = read_for_one_more_answer(asked_and_answered(10), 10);
    let long = read_for_one_more_answer(asked_and_answered(1_000), 1_000);
    assert_eq!(
        short, 5,
        "the three entries added, and the question and the answer found"
    );
    assert_eq!(long, short);
}

// Records at fault, a run having written a block twice at its finish, number the block's versions as the records read
// entry by entry do: the run's place once. Fails where the versions the index keeps of the block, the run's twice, are
// numbered as they stand.
#[test]
fn a_block_a_run_wrote_twice_is_numbered_with_the_runs_place_once() {
    let block = BlockId::from("p");
    let write = Write {
        block: block.clone(),
        meaning_unchanged: true,
        empty: false,
        value: None,
    };
    let records = Records::from(Lists {
        written: vec![Written {
            block: block.clone(),
            by: decide::Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(1),
        }]
        .into(),
        started: vec![Started {
            run: RunId(1),
            cell: "a".into(),
            at: Seq(2),
            because: vec![Cause::NoRecord],
            basis: [(block.clone(), Some(Seq(1)))].into(),
        }]
        .into(),
        finished: vec![Finished {
            run: RunId(1),
            at: Seq(3),
            writes: vec![write.clone(), write],
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        }]
        .into(),
        ..Lists::default()
    });
    assert_eq!(places_read(&records, &block), [Seq(1), Seq(3)]);
    assert_eq!(records.next_number(&block), 3);
    assert_eq!(records.number(&block, Seq(3)), Some(2));
    assert_eq!(records.place(&block, 2), Some(Seq(3)));
    assert_eq!(records.place(&block, 3), None);
}

// A question asked, answered, asked again, answered in its earlier version, withdrawn, and asked and answered once
// more, beside a question asked once, read as it stood before each place: its latest version before the place, and the
// last answer to that version before it, where one is. An answer to an earlier version answers the later one no more,
// and a version withdrawn stands no more. Built with debug assertions, as the tests are, each reading is also held to
// a copy of the records with only the entries before the place. Fails where a reading through the index takes an
// answer to an earlier version, or a version or an answer at or after the place.
#[test]
fn a_question_asked_again_answered_in_an_earlier_version_and_withdrawn_reads_as_it_stood_before_each_place() {
    let run = RunId(1);
    let asked = |name: &str, at: u64, withdrawn: bool| Questioned {
        name: name.to_string(),
        cell: "a".into(),
        run,
        engine: false,
        waits: true,
        withdrawn,
        at: Seq(at),
    };
    let answer = |version: u64, at: u64| Answered {
        question: "way".to_string(),
        version: Seq(version),
        option: 1,
        why: None,
        at: Seq(at),
    };
    let records = Records::from(Lists {
        started: vec![Started {
            run,
            cell: "a".into(),
            at: Seq(1),
            because: vec![Cause::NoRecord],
            basis: BTreeMap::new(),
        }]
        .into(),
        questions: vec![
            asked("way", 2, false),
            asked("other", 3, false),
            asked("way", 5, false),
            asked("way", 7, true),
            asked("way", 8, false),
        ]
        .into(),
        // The first answers the first version; the second, given after the second version, the first version again;
        // the third the last version.
        answers: vec![answer(2, 4), answer(2, 6), answer(8, 9)].into(),
        ..Lists::default()
    });
    let way = |before: u64| -> Option<(u64, bool, Option<u64>)> {
        let standing: Option<Standing<'_>> = questions_before(&records, Seq(before)).get("way").copied();
        standing.map(|s| (s.latest.at.0, s.stands(), s.answer.map(|a| a.at.0)))
    };
    assert_eq!(way(2), None, "not asked yet");
    assert_eq!(way(3), Some((2, true, None)));
    assert_eq!(way(5), Some((2, true, Some(4))), "answered");
    assert_eq!(
        way(6),
        Some((5, true, None)),
        "asked again: the answer was to the earlier version"
    );
    assert_eq!(
        way(7),
        Some((5, true, None)),
        "an answer to the earlier version answers this one no more"
    );
    assert_eq!(way(8), Some((7, false, None)), "withdrawn");
    assert_eq!(way(9), Some((8, true, None)), "asked again after it was withdrawn");
    assert_eq!(way(10), Some((8, true, Some(9))));
    let other = questions_before(&records, Seq(10)).get("other").map(|s| s.latest.at);
    assert_eq!(other, Some(Seq(3)), "the question asked once beside it");
}

// The version from which a question has asked what it asks now is found back from its latest version, through the
// versions before it that ask as the one after each does and were neither answered nor withdrawn: a question asked
// again in the same words was first asked so at the first of them, and one asked after another wording, an answer or a
// withdrawal, at the version after that. Fails where the walk passes a version that asks otherwise, one answered or one
// withdrawn, or stops short of one that asks alike.
#[test]
fn a_question_was_first_asked_as_it_is_asked_now_at_the_earliest_version_alike_with_no_answer_or_withdrawal_since() {
    let run = RunId(1);
    let asked = |at: u64, withdrawn: bool| Questioned {
        name: "way".to_string(),
        cell: "a".into(),
        run,
        engine: false,
        waits: true,
        withdrawn,
        at: Seq(at),
    };
    // What each version asks, by its place: the version at 3 alone asks in other words.
    let words = |at: Seq| if at == Seq(3) { "Which way now?" } else { "Which way?" };
    let first = |questions: Vec<Questioned>, answered: &[u64]| {
        let records = Records::from(Lists {
            started: vec![Started {
                run,
                cell: "a".into(),
                at: Seq(1),
                because: vec![Cause::NoRecord],
                basis: BTreeMap::new(),
            }]
            .into(),
            questions: questions.into(),
            answers: (answered.iter())
                .map(|version| Answered {
                    question: "way".to_string(),
                    version: Seq(*version),
                    option: 1,
                    why: None,
                    at: Seq(version + 1),
                })
                .collect::<Vec<_>>()
                .into(),
            ..Lists::default()
        });
        let since = asked_alike_since(&records, "way", |one, other| words(one.at) == words(other.at));
        let none = asked_alike_since(&records, "other", |_, _| true);
        assert_eq!(none, None, "a question never asked");
        since.map(|version| version.at.0)
    };
    assert_eq!(first(vec![asked(2, false)], &[]), Some(2), "asked once");
    let alike = vec![asked(2, false), asked(4, false), asked(6, false)];
    assert_eq!(first(alike, &[]), Some(2), "asked thrice alike");
    let reworded = vec![asked(2, false), asked(3, false), asked(4, false)];
    assert_eq!(first(reworded, &[]), Some(4), "asked otherwise between");
    assert_eq!(
        first(vec![asked(2, false), asked(4, false)], &[2]),
        Some(4),
        "answered between"
    );
    let withdrawn = vec![asked(2, false), asked(5, true), asked(6, false)];
    assert_eq!(first(withdrawn, &[]), Some(6), "withdrawn between");
}
