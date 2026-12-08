//! A list held from a position on (`List::hold_from`): positions stay counted from its first entry, it holds its last
//! entry whatever it drops, and every reading or change that reaches before what it holds is refused. And a map held
//! from a key on (`Map::hold_from`), which refuses every reading or change below it.

use decide::{List, Map, Seq};

/// A list of ten entries, each its own position, held from the seventh.
fn held() -> List<usize> {
    let mut list: List<usize> = (0..10).collect();
    list.hold_from(6);
    list
}

// A list held from a position counts its positions from its first entry, reads the entries it holds by them, and
// holds its last entry whatever it drops. Fails where a position moves as entries are dropped, or the last entry
// goes, which the next place and the next name of a work are read from.
#[test]
fn a_list_held_from_a_position_reads_by_the_same_positions_and_holds_its_last_entry() {
    let list = held();
    assert_eq!((list.len(), list.held_from()), (10, 6));
    assert_eq!((list.get(7), list[9], list.last()), (Some(&7), 9, Some(&9)));
    assert_eq!((list.after(8), &list[6..8]), (&[8, 9][..], &[6, 7][..]));
    assert_eq!(list.since(Seq(7), |&i| Seq(i as u64)), &[7, 8, 9]);
    assert_eq!(list.partition_point(|&i| i < 8), 8);
    assert_eq!(list.back().take(2).collect::<Vec<_>>(), [&9, &8]);
    let mut short: List<usize> = (0..3).collect();
    short.hold_from(10);
    assert_eq!((short.len(), short.held_from(), short.last()), (3, 2, Some(&2)));
}

// A read that reaches before the first entry held is refused: of the whole list, by a position before it, and from
// the end back past it. Fails where a reader is given the part held for the whole list.
#[test]
#[should_panic(expected = "reaches before the first entry the list holds")]
fn a_read_of_a_list_held_from_a_position_taken_whole_is_refused() {
    held().iter().count();
}

#[test]
#[should_panic(expected = "reaches before the first entry the list holds")]
fn a_read_by_a_position_before_the_first_entry_held_is_refused() {
    held().get(3);
}

#[test]
#[should_panic(expected = "reaches before the first entry the list holds")]
fn a_read_from_the_end_back_past_the_first_entry_held_is_refused() {
    held().back().count();
}

// Each other reading that reaches before the first entry held is refused too: a search by halving that ends there,
// a read from a place before it, one from the end back that finds nothing held, and the list taken whole. And a
// change that would leave none held of a list that dropped entries is refused. Fails where any of them gives the
// part held as the whole, or a list is left with no last entry.
#[test]
fn every_other_reading_that_reaches_before_the_first_entry_held_is_refused() {
    let refused = |read: fn(List<usize>)| std::panic::catch_unwind(|| read(held())).is_err();
    assert!(refused(|list| {
        list.partition_point(|&i| i < 3);
    }));
    assert!(refused(|list| {
        list.since(Seq(2), |&i| Seq(i as u64));
    }));
    assert!(refused(|list| {
        list.back_to(|&i| i == 3);
    }));
    assert!(refused(|list| {
        list.into_vec();
    }));
    assert!(refused(|mut list| {
        list.truncate(6);
    }));
    let mut last: List<usize> = (0..3).collect();
    last.hold_from(2);
    assert!(
        std::panic::catch_unwind(move || last.pop()).is_err(),
        "the last entry held is kept"
    );
}

/// A map of ten entries, each keyed by its own place, held from the place 6.
fn held_map() -> Map<Seq, usize> {
    let mut map: Map<Seq, usize> = (0..10).map(|i| (Seq(i as u64), i)).collect();
    map.hold_from(Seq(6));
    map
}

// A map held from a key reads and writes the entries it holds by their keys, counts those it dropped, and stays held
// from that key when asked to hold from a lower one. Fails where a key held is not found, the count forgets what was
// dropped, or a reading below what is held is let through as one of keys the map never had.
#[test]
fn a_map_held_from_a_key_reads_and_writes_by_the_keys_it_holds() {
    let mut map = held_map();
    assert_eq!((map.len(), map.held_from()), (10, Some(&Seq(6))));
    assert_eq!(
        (map.get(&Seq(7)), map.last_key_value()),
        (Some(&7), Some((&Seq(9), &9)))
    );
    assert_eq!(map.range(Seq(8)..).count(), 2);
    map.insert(Seq(10), 10);
    assert_eq!(map.len(), 11);
    map.hold_from(Seq(2));
    assert_eq!(
        map.held_from(),
        Some(&Seq(6)),
        "a map is not held from a lower key after"
    );
}

// A read or a write of a key below the lowest a map holds, and a read of the whole map, are refused. Fails where a
// reader takes the part held for the whole map, or an entry is written where the map holds none.
#[test]
#[should_panic(expected = "reaches below the lowest key the map holds")]
fn a_read_of_a_key_below_the_lowest_held_is_refused() {
    held_map().get(&Seq(3));
}

#[test]
#[should_panic(expected = "reaches below the lowest key the map holds")]
fn a_map_held_from_a_key_read_whole_is_refused() {
    held_map().iter().count();
}
