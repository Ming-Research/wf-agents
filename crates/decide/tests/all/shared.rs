//! The structures the index kept with a work's records is built of ([`decide::shared`]): a list and a map that a copy
//! shares whole and a change copies only in part. Each reads as the vector or the map it stands for, a change of a copy
//! leaves the other as it was, and a change copies as much of a long one as of a short one, counted.

use std::collections::BTreeMap;

use decide::{
    BlockId, Cause, Ending, Finished, Outsider, Records, Returned, Round, RunId, Seq, SharedMap, SharedVec, Started,
    Write, Written, entries_copied,
};

/// How many entries a node of either structure holds at most, as the module keeps them.
const WIDTH: u64 = 32;

/// How many entries the change copied.
fn copied(change: impl FnOnce()) -> u64 {
    let before = entries_copied();
    change();
    entries_copied() - before
}

/// The numbers below `n` in a scrambled order: each step goes on by a number that shares no factor with `n`.
fn scrambled(n: u64) -> impl Iterator<Item = u64> {
    let step = (n / 3..).find(|step| gcd(*step, n) == 1).expect("a step");
    (0..n).map(move |k| (k * step) % n)
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The list against the vector of the same entries: its length, its entries forward and back, each part of it, its
/// entries by position and the point that halves it.
fn reads_as(list: &SharedVec<u64>, vector: &[u64]) {
    let n = vector.len();
    assert_eq!(list.len(), n);
    assert!(list.iter().eq(vector.iter()), "forward at {n}");
    assert!(list.iter().rev().eq(vector.iter().rev()), "back at {n}");
    assert_eq!(list.last(), vector.last());
    for k in [0, n / 3, n / 2, n.saturating_sub(1), n] {
        assert_eq!(list.get(k), vector.get(k), "entry {k} of {n}");
        let at = k as u64;
        assert_eq!(
            list.partition_point(|&entry| entry < at),
            vector.partition_point(|&entry| entry < at)
        );
    }
    for (from, to) in [
        (0, n / 2),
        (n / 3, n),
        (n / 2, n / 2),
        (1.min(n), n.saturating_sub(1).max(1.min(n))),
    ] {
        let part = list.all().skip(from).take(to - from);
        assert!(part.iter().eq(vector[from..to].iter()), "{from}..{to} of {n}");
        assert!(
            part.iter().rev().eq(vector[from..to].iter().rev()),
            "{from}..{to} of {n}, back"
        );
        assert_eq!(part.last(), vector[from..to].last());
    }
}

// A list grown past one chunk, past a tree of chunks under one node and past a tree of two levels reads as the vector of
// its entries at each length where its shape changes. Fails where a push puts an entry in another place than after
// every other, or a reading finds it elsewhere.
#[test]
fn a_shared_list_reads_as_the_vector_of_its_entries_at_every_length_its_shape_changes() {
    let (mut list, mut vector) = (SharedVec::new(), Vec::new());
    let mut lengths = vec![
        0, 1, 31, 32, 33, 64, 1_023, 1_024, 1_025, 1_056, 32_767, 32_768, 32_769, 33_825,
    ];
    lengths.reverse();
    for n in 0..=33_825u64 {
        if lengths.last() == Some(&(n as usize)) {
            lengths.pop();
            reads_as(&list, &vector);
        }
        list.push(n);
        vector.push(n);
    }
}

// Each push onto a copy of a list another copy shares leaves the other as it was, and copies at most a chunk and the
// nodes on its path, as many entries of a list of 40,000 as of one of 100, whether it fills the last chunk or begins
// the next. Fails where a push copies the list, or changes what the other copy reads.
#[test]
fn a_push_onto_a_shared_list_leaves_the_other_copy_and_copies_as_much_of_a_long_list_as_of_a_short_one() {
    for n in [100u64, 40_000] {
        let mut list: SharedVec<u64> = (0..n).collect();
        let mut most = 0;
        for k in n..n + 2 * WIDTH + 3 {
            let other = list.clone();
            most = most.max(copied(|| list.push(k)));
            assert_eq!((other.len(), other.last()), (k as usize, Some(&(k - 1))));
            assert_eq!(
                other.get(k as usize),
                None,
                "the other copy holds no entry pushed onto this one"
            );
        }
        reads_as(&list, &(0..n + 2 * WIDTH + 3).collect::<Vec<_>>());
        assert!(most > 0, "a push onto a list a copy shares copies its last chunk");
        assert!(most <= 4 * WIDTH, "a push onto a list of {n} copied {most} entries");
    }
}

/// The map against the map of the same keys and values: its length, its entries in order, and each key's value.
fn holds_as(map: &SharedMap<u64, u64>, model: &BTreeMap<u64, u64>) {
    assert_eq!(map.len(), model.len());
    assert!(map.iter().eq(model.iter()), "the entries in order");
    for (key, value) in model {
        assert_eq!(map.get(key), Some(value));
    }
}

// A map into which 3,000 keys are put in a scrambled order, a third of whose values are then changed and from which
// every key is then taken out in another order, holds at each step what a `BTreeMap` given the same holds, and none of a
// key taken out. Fails where a key is lost or found twice as the nodes split, join or share their entries out.
#[test]
fn a_shared_map_holds_what_a_map_given_the_same_keys_holds_as_keys_are_put_in_changed_and_taken_out() {
    let n = 3_000;
    let (mut map, mut model) = (SharedMap::new(), BTreeMap::new());
    for (k, key) in scrambled(n).enumerate() {
        assert!(map.insert(key, key * 10), "the key {key} is new");
        model.insert(key, key * 10);
        if k % 500 == 0 {
            holds_as(&map, &model);
        }
    }
    holds_as(&map, &model);
    assert!(!map.insert(7, 70), "a key held is not new");
    for key in (0..n).step_by(3) {
        *map.get_mut(&key).expect("a key held") += 1;
        *model.get_mut(&key).expect("a key held") += 1;
    }
    holds_as(&map, &model);
    assert_eq!(map.get_mut(&n), None);
    for (k, key) in scrambled(n)
        .filter(|key| key % 2 == 0)
        .chain(scrambled(n).filter(|key| key % 2 == 1))
        .enumerate()
    {
        assert!(map.remove(&key), "the key {key} was held");
        assert!(!map.remove(&key), "the key {key} was taken out");
        model.remove(&key);
        assert_eq!(map.get(&key), None);
        if k % 250 == 0 {
            holds_as(&map, &model);
        }
    }
    holds_as(&map, &model);
    assert!(map.is_empty());
}

// Each insert, change and removal on a copy of a map another copy shares leaves the other as it was, and copies at most
// the nodes on the path to the key, with the node beside each that a removal joins or takes from: as many entries of a
// map of 20,000 keys as of one of 100. A key it does not hold copies nothing. Fails where a change copies the map, or
// changes what the other copy holds.
#[test]
fn a_change_of_a_shared_map_leaves_the_other_copy_and_copies_as_much_of_a_large_map_as_of_a_small_one() {
    for n in [100u64, 20_000] {
        let mut map: SharedMap<u64, u64> = (0..n).map(|key| (key, key)).collect();
        let (mut most, mut count) = (0, n);
        for k in 0..60 {
            let other = map.clone();
            let key = (k * 7919) % n;
            let copies = match k % 3 {
                0 => copied(|| {
                    map.insert(n + k, 0);
                }),
                1 => copied(|| *map.get_mut(&key).expect("a key held") += 1),
                _ => copied(|| {
                    map.remove(&key);
                }),
            };
            most = most.max(copies);
            assert_eq!(other.len() as u64, count, "the other copy holds as many keys as before");
            assert_eq!(other.get(&(n + k)), None, "the other copy holds no key put in this one");
            count = map.len() as u64;
            assert_eq!(
                copied(|| assert!(!map.remove(&(10 * n)))),
                0,
                "a key not held copies nothing"
            );
            assert_eq!(copied(|| assert_eq!(map.get_mut(&(10 * n)), None)), 0);
        }
        assert!(most > 0, "a change of a map a copy shares copies its path");
        assert!(most <= 3 * 4 * WIDTH, "a change of a map of {n} copied {most} entries");
    }
}

/// Records of this many runs of one cell, each started from the latest version of `p` a person wrote, with one round
/// that came back, and finished writing `q`.
fn runs(n: u64) -> Records {
    let mut records = Records::default();
    for k in 1..=n {
        one_more_run(&mut records, k);
    }
    records
}

/// A version of `p` a person writes, and then the run of this name, started from it, with one round that came back,
/// finished writing `q`.
fn one_more_run(records: &mut Records, k: u64) {
    let (run, at) = (RunId(k), 5 * k);
    let p = BlockId::from("p");
    records.written.push(Written {
        block: p.clone(),
        by: Outsider::Person,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        at: Seq(at),
    });
    records.started.push(Started {
        run,
        cell: "a".into(),
        at: Seq(at + 1),
        because: vec![Cause::NoRecord],
        basis: [(p, Some(Seq(at)))].into(),
    });
    records.rounds.push(Round { run, at: Seq(at + 2) });
    records.returned.push(Returned {
        run,
        at: Seq(at + 3),
        ended: Ending::CameBack,
        calls_line: None,
    });
    records.finished.push(Finished {
        run,
        at: Seq(at + 4),
        writes: vec![Write {
            block: "q".into(),
            meaning_unchanged: false,
            empty: false,
            value: None,
        }],
        dealt_with: None,
        waits_for: None,
    });
}

/// How many entries bringing up the index kept with these records copies, once one more run is added after they were
/// read and while a copy of them, taken then, is held; and whether the copy reads afterwards as it read before.
fn copied_by_one_more_run(n: u64) -> (u64, bool) {
    let mut records = runs(n);
    let q = BlockId::from("q");
    let before = (records.rounds_of(RunId(n)), decide::version_places(&records, &q, None));
    let copy = records.clone();
    one_more_run(&mut records, n + 1);
    let copies = copied(|| {
        assert_eq!(records.rounds_of(RunId(n + 1)), (1, 1), "the run added is read");
    });
    let after = (copy.rounds_of(RunId(n)), decide::version_places(&copy, &q, None));
    let reads_alike = before == after && copy.rounds_of(RunId(n + 1)) == (0, 0);
    (copies, reads_alike)
}

// The index kept with a work's records, which a copy of them handed out shares, is brought up by one more run copying
// at most the paths the run changes, of a work of 2,000 runs as of one of 20, and the copy reads as it read before.
// Fails where bringing it up copies the index whole, as it did when the index was cloned for the copy that shared it.
#[test]
fn the_index_a_copy_shares_is_brought_up_by_one_more_run_copying_as_much_of_a_long_history_as_of_a_short_one() {
    let (short, short_alike) = copied_by_one_more_run(20);
    let (long, long_alike) = copied_by_one_more_run(2_000);
    assert!(short_alike && long_alike, "the copy reads as it read before");
    assert!(
        long > 0,
        "bringing up an index a copy shares copies the paths it changes"
    );
    assert!(
        short <= 20 * WIDTH && long <= 20 * WIDTH,
        "one more run copied {short} entries of 20 runs and {long} of 2,000"
    );
}
